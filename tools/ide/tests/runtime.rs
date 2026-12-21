//! Tests of the Lisp runtime list (src/rt.rs): which functions are found in
//! tools/lispc/rt/, how a `;!` line is read, and that a program built with a
//! runtime file runs. What `rt.make_vector` does is checked by
//! tools/lispc/tests/e2e.rs; these check what the IDE reads from the files.

use ide::rt::{self, Func};
use serde_json::{Value, json};

fn call(req: Value) -> Value {
    let answer: Value = serde_json::from_str(&ide::handle(&req.to_string())).unwrap();
    assert!(answer.get("error").is_none(), "{req} -> {answer}");
    answer
}

/// `make_vector.asm` is found, with the `extern` its `;!` line gives.
#[test]
fn make_vector_is_listed() {
    let f = rt::funcs()
        .into_iter()
        .find(|f| f.label == "rt.make_vector")
        .expect("rt.make_vector not found");
    assert_eq!(
        f,
        Func {
            name: "make-vector".into(),
            params: vec!["n".into(), "x".into()],
            label: "rt.make_vector".into(),
            file: "rt/make_vector.asm".into(),
            decl: "(extern (make-vector n x) rt.make_vector)".into(),
        }
    );
}

/// Every listed function is in a file that is listed too, and every runtime
/// file assembles on its own.
#[test]
fn every_file_assembles() {
    let names: Vec<_> = rt::files().iter().map(|(n, _)| *n).collect();
    for f in rt::funcs() {
        assert!(
            names.contains(&f.file.as_str()),
            "{} not in {names:?}",
            f.file
        );
    }
    for (name, text) in rt::files() {
        let r = call(json!({ "cmd": "assemble", "files": [{ "name": name, "text": text }] }));
        assert_eq!(r["ok"], true, "{name}: {r}");
    }
}

/// The `runtime` request gives the same list the page uses.
#[test]
fn runtime_request() {
    let r = call(json!({ "cmd": "runtime" }));
    assert_eq!(r["files"].as_array().unwrap().len(), rt::files().len());
    assert!(
        r["funcs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["decl"] == "(extern (make-vector n x) rt.make_vector)")
    );
}

/// Several spaces, more than one function in a file, no parameters.
#[test]
fn reads_each_decl_line() {
    let text = "\
;!   (extern  (f a  b)  rt.f)
rt.f:
        ret
;! (extern (g) rt.g)
rt.g:
        ret
";
    let got = rt::funcs_in("rt/x.asm", text);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].decl, "(extern (f a b) rt.f)");
    assert_eq!(got[1].params, Vec::<String>::new());
    assert_eq!(got[1].decl, "(extern (g) rt.g)");
}

/// Lines that are skipped: a label the file does not define, a label without
/// `rt.`, a local label (`rt.f.loop`), a plain `;` comment, a label that only
/// starts the same (`rt.fx:` is not `rt.f:`).
#[test]
fn skips_bad_decl_lines() {
    let text = "\
;! (extern (a) rt.missing)
;! (extern (b) io.b)
;! (extern (c) rt.f.loop)
; (extern (d) rt.fx)
;! (extern (e) rt.f)
rt.fx:
rt.f.loop:
io.b:
        ret
";
    assert_eq!(rt::funcs_in("rt/x.asm", text), vec![]);
}

/// A Lisp file that declares `make-vector` and is built with the runtime
/// file runs: (vector-length (make-vector 5 7)) is 5.
#[test]
fn lisp_with_runtime_file_runs() {
    let (name, text) = rt::files()
        .iter()
        .find(|(n, _)| *n == "rt/make_vector.asm")
        .unwrap();
    let src = "(extern (make-vector n x) rt.make_vector)\n\
               (define (main) (+ 0 (vector-length (make-vector 5 7))))";
    let built = call(json!({ "cmd": "build", "files": [
        { "name": "v.lisp", "text": src },
        { "name": name, "text": text },
    ]}));
    assert_eq!(built["ok"], true, "{built}");
    call(json!({
        "cmd": "load", "words": built["words"], "labels": built["labels"], "min": false,
        "regs": { "hp": 0x1_4000, "hl": 0x1_8000, "env": 0 },
    }));
    let r = call(json!({ "cmd": "run", "max": 200_000, "until": null }));
    assert_eq!(r["state"]["stopped"]["kind"], "halt", "{}", r["state"]);
    assert_eq!(r["state"]["top"]["desc"], "fix 5");
}

const MV_SRC: &str = "(extern (make-vector n x) rt.make_vector)\n\
                      (define (main) (+ 0 (vector-length (make-vector 5 7))))";

/// The runtime files `generated` lists as added by the build because the
/// program calls them (the trap table, added to every Lisp build, left out).
fn added(built: &Value) -> Vec<String> {
    built["generated"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["runtime"] == true && g["trap_table"] != true)
        .map(|g| g["name"].as_str().unwrap().to_string())
        .collect()
}

/// A .lisp file that calls rt.make_vector gets the file without sending
/// it, and runs: (vector-length (make-vector 5 7)) is 5.
#[test]
fn lisp_gets_the_runtime_file_added() {
    let built = call(json!({ "cmd": "build", "files": [{ "name": "v.lisp", "text": MV_SRC }] }));
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(added(&built), vec!["rt/make_vector.asm"]);
    call(json!({
        "cmd": "load", "words": built["words"], "labels": built["labels"], "min": false,
        "regs": { "hp": 0x1_4000, "hl": 0x1_8000, "env": 0 },
    }));
    let r = call(json!({ "cmd": "run", "max": 200_000, "until": null }));
    assert_eq!(r["state"]["stopped"]["kind"], "halt", "{}", r["state"]);
    assert_eq!(r["state"]["top"]["desc"], "fix 5");
}

/// A file that already defines rt.make_vector (any name): nothing added,
/// so no duplicate label.
#[test]
fn own_copy_is_not_added_again() {
    let own = "; my copy\n  rt.make_vector:\n        ldarg 0\n        ret\n";
    let built = call(json!({ "cmd": "build", "files": [
        { "name": "v.lisp", "text": MV_SRC },
        { "name": "mine.asm", "text": own },
    ]}));
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(added(&built), Vec::<String>::new());
}

/// No call, nothing added: an `extern` that is never called, a Lisp name
/// that only looks like the label, and an assembly-only build.
#[test]
fn nothing_added_without_a_call() {
    let unused = "(extern (make-vector n x) rt.make_vector)\n(define (main) 1)";
    let built = call(json!({ "cmd": "build", "files": [{ "name": "u.lisp", "text": unused }] }));
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(added(&built), Vec::<String>::new());

    let asm = "        pushi 1\n        halt\n";
    let built = call(json!({ "cmd": "build", "files": [{ "name": "a.asm", "text": asm }] }));
    assert_eq!(added(&built), Vec::<String>::new());
}

/// Which labels count: `rt.<name>:` only, not `rt.<name>.loop:`; a call
/// counts, a comment or a longer label does not.
#[test]
fn needed_reads_calls_not_comments() {
    let (_, text) = rt::files()
        .iter()
        .find(|(n, _)| *n == "rt/make_vector.asm")
        .unwrap();
    assert_eq!(rt::labels_in(text), vec!["rt.make_vector"]);
    let names = |compiled: &str| -> Vec<&str> {
        rt::needed(compiled, &[])
            .into_iter()
            .map(|(n, _)| n)
            .collect()
    };
    assert_eq!(
        names("        call rt.make_vector, 2\n"),
        vec!["rt/make_vector.asm"]
    );
    assert_eq!(
        names("        tailcall rt.make_vector, 2\n"),
        vec!["rt/make_vector.asm"]
    );
    assert_eq!(
        names("        pushi 1 ; call rt.make_vector, 2\n"),
        Vec::<&str>::new()
    );
    assert_eq!(
        names("        call rt.make_vectorx, 2\n"),
        Vec::<&str>::new()
    );
}

// ===== the trap table: rt/handlers.asm first in every Lisp build =====

/// The page's `load` and `run` with a heap; gives the `run` answer's state.
fn run_built(built: &Value) -> Value {
    call(json!({
        "cmd": "load", "words": built["words"], "labels": built["labels"], "min": false,
        "regs": { "hp": 0x1_4000, "hl": 0x1_8000, "env": 0 },
    }));
    call(json!({ "cmd": "run", "max": 200_000, "until": null }))["state"].clone()
}

/// Whether `generated` lists the runtime's handlers.asm as the trap table.
fn has_trap_table(built: &Value) -> bool {
    built["generated"]
        .as_array()
        .unwrap()
        .iter()
        .any(|g| g["trap_table"] == true && g["name"] == rt::HANDLERS)
}

/// handlers.asm is in the runtime, and is the only file that defines
/// rt.dispatch.
#[test]
fn handlers_file_is_found() {
    let (_, text) = rt::handlers().expect("rt/handlers.asm not found");
    assert!(rt::defines(text, rt::HANDLERS_LABEL));
    for (name, text) in rt::files() {
        if *name != rt::HANDLERS {
            assert!(!rt::defines(text, rt::HANDLERS_LABEL), "{name}");
        }
    }
}

/// A Lisp build gets handlers.asm first, without sending it: the 129-entry
/// trap table fills 0..515, rt.dispatch is at 516, and lispc's output starts
/// where handlers.asm ends (`lisp.start`). It still runs to main's result.
#[test]
fn lisp_build_starts_with_handlers() {
    let built = call(
        json!({ "cmd": "build", "files": [{ "name": "v.lisp", "text": "(define (main) 5)" }] }),
    );
    assert_eq!(built["ok"], true, "{built}");
    assert!(has_trap_table(&built), "{built}");
    assert_eq!(built["labels"]["rt.dispatch"], 516);
    assert_eq!(built["labels"]["lisp.start"], built["labels"]["v.start"]);
    // generated[0] is still lispc's output (the page shows it first).
    assert_eq!(built["generated"][0]["name"], "v.lisp.s");
    let st = run_built(&built);
    assert_eq!(st["stopped"]["kind"], "halt", "{st}");
    assert_eq!(st["status"]["in_trap"], false, "{st}");
    assert_eq!(st["top"]["desc"], "fix 5");
}

/// A trap with no handler goes through the table to rt.dispatch and halts
/// at rt.trap.halt, with in_trap still 1 and CAUSE 1 (TYPE_ERROR).
#[test]
fn lisp_trap_halts_in_rt_trap_halt() {
    let built = call(
        json!({ "cmd": "build", "files": [{ "name": "v.lisp", "text": "(define (main) (+ 1 #nil))" }] }),
    );
    assert_eq!(built["ok"], true, "{built}");
    let st = run_built(&built);
    assert_eq!(st["stopped"]["kind"], "halt", "{st}");
    assert_eq!(st["stopped"]["pc"], built["labels"]["rt.trap.halt"], "{st}");
    assert_eq!(st["status"]["in_trap"], true, "{st}");
    assert_eq!(st["cause_name"], "type_error", "{st}");
}

/// A program that calls set-trap-handler (a label in handlers.asm) does not
/// get handlers.asm a second time: no duplicate label. What the handler
/// does is tested in tools/lispc/tests/rt_handlers.rs.
#[test]
fn set_trap_handler_does_not_add_handlers_twice() {
    let src = "(extern (set-trap-handler cause handler) rt.set_trap_handler)\n\
               (define (h c e) 1)\n\
               (define (main) (let ((old (set-trap-handler 3 h))) 0))";
    let built = call(json!({ "cmd": "build", "files": [{ "name": "v.lisp", "text": src }] }));
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(added(&built), Vec::<String>::new());
    assert!(has_trap_table(&built));
    let st = run_built(&built);
    assert_eq!(st["stopped"]["kind"], "halt", "{st}");
    assert_eq!(st["top"]["desc"], "fix 0");
}

/// The person's own copy of handlers.asm (a file that defines rt.dispatch,
/// here listed after the Lisp file) goes first in its place; the runtime's
/// copy is not added.
#[test]
fn own_handlers_copy_goes_first() {
    let (_, text) = rt::handlers().unwrap();
    let built = call(json!({ "cmd": "build", "files": [
        { "name": "v.lisp", "text": "(define (main) 5)" },
        { "name": "my_handlers.asm", "text": text },
    ]}));
    assert_eq!(built["ok"], true, "{built}");
    assert!(!has_trap_table(&built), "{built}");
    assert_eq!(built["labels"]["rt.dispatch"], 516);
    assert_eq!(built["labels"]["lisp.start"], built["labels"]["v.start"]);
    assert_eq!(run_built(&built)["top"]["desc"], "fix 5");
}

/// An assembly-only build gets no handlers.asm: it writes its own table.
#[test]
fn asm_build_gets_no_handlers() {
    let built =
        call(json!({ "cmd": "build", "files": [{ "name": "a.asm", "text": "        halt\n" }] }));
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(built["generated"], json!([]));
    assert!(built["labels"].get("rt.dispatch").is_none());
}
