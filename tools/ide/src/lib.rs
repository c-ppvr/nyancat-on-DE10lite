//! The Rust half of the SLM32 IDE, built to WebAssembly for web/ide.js.
//!
//! The page sends one JSON request at a time (`{"cmd": "...", ...}`) and
//! gets one JSON answer back; `handle` does the work, so the same code runs
//! in tests on the computer. Frame buffer pixels go through a separate buffer
//! (`ide_frame`), because 76,800 bytes a frame are too many for JSON.
//!
//! The Lisp compiler, the assembler and the emulator are used as libraries:
//! `lispc::compile`, `asm::assemble` and `emu::run::step`. Nothing here
//! decides how Lisp compiles or what an instruction does.

pub mod disasm;
pub mod lisp;
pub mod rt;
pub mod session;
pub mod value;

use std::cell::RefCell;

use isa::{Cause, Sysreg};
use serde_json::{Value, json};

use disasm::LabelsAt;
use session::{Pause, Region, STACK_BASE, Session, Stopped, Until};

/// Most stack words the state sends; deeper ones are cut off at the bottom.
const STACK_VIEW_LEN: u32 = 256;
/// The OS stack, `[start, end)` (docs/os.md, questions 2c and 9a): rt.dispatch
/// in handlers.asm moves SP here before it calls a handler, so handlers and
/// the halt in rt.trap.halt run on it.
const OS_STACK: (u32, u32) = (0xF800, 0xFC00);
/// Most `out` values the state sends (the newest ones).
const OUT_VIEW_LEN: usize = 500;
/// Most history entries the state sends (the newest ones).
const HISTORY_VIEW_LEN: usize = 64;

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

/// Answers one request. Errors in the request come back as `{"error": ...}`.
pub fn handle(request: &str) -> String {
    let req: Value = match serde_json::from_str(request) {
        Ok(v) => v,
        Err(e) => return json!({ "error": format!("bad request: {e}") }).to_string(),
    };
    let answer = SESSION.with_borrow_mut(|session| match req["cmd"].as_str() {
        Some("assemble") => assemble(&req),
        Some("build") => build(&req),
        Some("runtime") => Ok(rt::answer()),
        Some("load") => load(&req, session),
        Some("run") => with_session(session, |s| run(&req, s)),
        Some("state") => with_session(session, |s| Ok(state(s))),
        Some("mem") => with_session(session, |s| mem(&req, s)),
        Some("inspect") => with_session(session, |s| inspect(&req, s)),
        Some("breakpoints") => with_session(session, |s| breakpoints(&req, s)),
        Some("switch") => with_session(session, |s| switch(&req, s)),
        Some(other) => Err(format!("unknown command {other:?}")),
        None => Err("no cmd".to_string()),
    });
    match answer {
        Ok(v) => v.to_string(),
        Err(e) => json!({ "error": e }).to_string(),
    }
}

fn with_session(
    session: &mut Option<Session>,
    f: impl FnOnce(&mut Session) -> Result<Value, String>,
) -> Result<Value, String> {
    match session {
        Some(s) => f(s),
        None => Err("no program loaded".to_string()),
    }
}

fn u32_field(req: &Value, key: &str) -> Result<u32, String> {
    req[key]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| format!("{key} must be a 32-bit number"))
}

// ===== assemble =====

/// `{"cmd":"assemble","files":[{"name":..,"text":..}]}` →
/// `{"ok":true,"hex":..,"words":[..],"labels":{name: addr}}` or
/// `{"ok":false,"diagnostics":[{"text":..,"file":..,"line":..,"col":..}]}`.
fn assemble(req: &Value) -> Result<Value, String> {
    let files = req["files"].as_array().ok_or("files must be a list")?;
    let sources: Vec<(String, String)> = files
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap_or("untitled.asm").to_string(),
                f["text"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();

    assemble_sources(&sources)
}

/// `asm::assemble` on `sources`, as the `assemble` answer.
fn assemble_sources(sources: &[(String, String)]) -> Result<Value, String> {
    match asm::assemble(sources) {
        Ok(out) => {
            let words = parse_hex(&out.hex)?;
            // Only the first place of a label is valid (asm::Assembled).
            let labels: serde_json::Map<String, Value> = out
                .labels
                .iter()
                .filter_map(|(name, places)| Some((name.clone(), json!(places.first()?.1))))
                .collect();
            Ok(json!({ "ok": true, "hex": out.hex, "words": words, "labels": labels }))
        }
        Err(diagnostics) => {
            let list: Vec<Value> = diagnostics
                .into_iter()
                .map(|d| match d {
                    asm::Diagnostic::Report(text) => {
                        let text = strip_ansi(&text);
                        let (file, line, col) = report_place(&text);
                        json!({ "text": text, "file": file, "line": line, "col": col })
                    }
                    asm::Diagnostic::Error(e) => json!({
                        "text": e.to_string(), "file": e.file, "line": e.line, "col": null
                    }),
                })
                .collect();
            Ok(json!({ "ok": false, "diagnostics": list }))
        }
    }
}

// ===== build =====

/// What language a file is in: `lang` when the page sends it, else by the
/// file's extension (`.lisp`, `.scm` are Lisp; anything else is assembly).
fn is_lisp(file: &Value, name: &str) -> bool {
    match file["lang"].as_str() {
        Some(lang) => lang == "lisp",
        None => name.ends_with(".lisp") || name.ends_with(".scm"),
    }
}

/// `{"cmd":"build","files":[{"name":..,"text":..,"lang":"lisp"|"asm"}]}`:
/// compiles the Lisp file with `lispc::compile`, then assembles its output
/// together with the assembly files, as
/// `lispc -o foo.lisp.s foo.lisp && asm -o out.hex foo.lisp.s a.asm` would.
///
/// At most one Lisp file. A Lisp build always starts with
/// `tools/lispc/rt/handlers.asm` (the reset jump, the trap table and
/// `rt.dispatch`, from address 0), then the Lisp file's output, whatever its
/// place in the list, then the assembly files, which can hold the labels
/// its `extern`s name. If one of the assembly files defines `rt.dispatch`,
/// it is a copy of handlers.asm and goes first in its place; otherwise the
/// runtime's copy is added and listed in `generated` with
/// `"runtime": true, "trap_table": true`.
///
/// A Lisp program that calls a runtime function (`tools/lispc/rt/`) or an
/// OS function (`os/`, see src/rt.rs) gets its file added after the others, unless one of them (or handlers.asm)
/// defines the label; it is listed in `generated` with `"runtime": true`.
/// Runtime files that handlers.asm itself uses (`rt/hex7seg.asm`, the
/// 7-segment table rt.trap.halt reads) are added the same way, last, and
/// listed with `"runtime": true, "for_handlers": true`. They cannot go
/// right after handlers.asm: reset jumps to `lisp.start`, its end.
///
/// The answer is the `assemble` answer plus `"lisp": true|false`,
/// `"stage": "compile"|"assemble"` (where it failed) and
/// `"generated": [{"file","name","asm"}]`, the compiler's output.
fn build(req: &Value) -> Result<Value, String> {
    let files = req["files"].as_array().ok_or("files must be a list")?;
    let mut lisp_files = Vec::new();
    let mut asm_files = Vec::new();
    for f in files {
        let name = f["name"].as_str().unwrap_or("untitled.asm").to_string();
        let text = f["text"].as_str().unwrap_or("").to_string();
        if is_lisp(f, &name) {
            lisp_files.push((name, text));
        } else {
            asm_files.push((name, text));
        }
    }
    if lisp_files.len() > 1 {
        let names: Vec<_> = lisp_files.iter().map(|(n, _)| n.as_str()).collect();
        let text = format!(
            "only one Lisp program can be built at a time, but {} are included: {}. \
             Leave out all but one (click ● on the others).",
            names.len(),
            names.join(", ")
        );
        return Ok(json!({
            "ok": false, "lisp": true, "stage": "compile", "generated": [],
            "diagnostics": [{ "text": text, "file": null, "line": null, "col": null }],
        }));
    }

    let mut sources = Vec::new();
    let mut generated = Vec::new();
    if let Some((name, text)) = lisp_files.pop() {
        match lisp::compile(&name, &text) {
            Ok(asm_text) => {
                let asm_name = format!("{name}.s");
                generated.push(json!({ "file": name, "name": asm_name, "asm": asm_text }));
                sources.push((asm_name, asm_text));
            }
            Err(diagnostics) => {
                return Ok(json!({
                    "ok": false, "lisp": true, "stage": "compile", "generated": [],
                    "diagnostics": diagnostics,
                }));
            }
        }
    }
    let lisp = !generated.is_empty();
    // The trap table goes first in every Lisp build: the person's own copy
    // (a file that defines rt.dispatch) if there is one, else the runtime's.
    let mut handlers = None;
    if lisp {
        let own = asm_files
            .iter()
            .position(|(_, text)| rt::defines(text, rt::HANDLERS_LABEL));
        handlers = match own {
            Some(i) => Some(asm_files.remove(i)),
            None => rt::handlers().map(|(name, text)| {
                generated.push(json!({
                    "file": null, "name": name, "asm": text, "runtime": true, "trap_table": true,
                }));
                (name.to_string(), text.to_string())
            }),
        };
    }
    // Runtime and OS files the Lisp program calls (tools/lispc/rt/ and os/,
    // see src/rt.rs),
    // unless an included file (or handlers.asm) already defines the label.
    // The program still writes the `extern` itself; blocks write it for the
    // person.
    if let Some((_, compiled)) = sources.first() {
        let mut known = asm_files.clone();
        known.extend(handlers.clone());
        for (name, text) in rt::needed(compiled, &known) {
            generated.push(json!({ "file": null, "name": name, "asm": text, "runtime": true }));
            asm_files.push((name.to_string(), text.to_string()));
            known.push((name.to_string(), text.to_string()));
        }
        // Runtime files handlers.asm uses (rt.hex7seg), unless already there.
        if let Some((_, h)) = &handlers {
            for (name, text) in rt::needed(h, &known) {
                generated.push(json!({
                    "file": null, "name": name, "asm": text, "runtime": true, "for_handlers": true,
                }));
                asm_files.push((name.to_string(), text.to_string()));
            }
        }
    }
    if let Some(h) = handlers {
        sources.insert(0, h);
    }
    sources.extend(asm_files);

    let mut answer = assemble_sources(&sources)?;
    answer["lisp"] = json!(lisp);
    answer["stage"] = json!("assemble");
    answer["generated"] = json!(generated);
    Ok(answer)
}

/// The words of a .hex: one hex number a line, `//` comments, blank lines skipped.
pub fn parse_hex(hex: &str) -> Result<Vec<u32>, String> {
    hex.lines()
        .map(|line| line.split("//").next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .map(|line| u32::from_str_radix(line, 16).map_err(|_| format!("not a hex word: {line}")))
        .collect()
}

/// Takes out the color codes ariadne puts in its reports.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // ESC [ ... letter
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The `file:line:col` in an ariadne report's `╭─[ file:line:col ]` line.
fn report_place(text: &str) -> (Option<String>, Option<usize>, Option<usize>) {
    let Some(start) = text.find("─[") else {
        return (None, None, None);
    };
    let rest = &text[start + "─[".len()..];
    let Some(end) = rest.find(']') else {
        return (None, None, None);
    };
    let place = rest[..end].trim();
    let mut parts = place.rsplitn(3, ':');
    let col = parts.next().and_then(|s| s.parse().ok());
    let line = parts.next().and_then(|s| s.parse().ok());
    let file = parts.next().map(str::to_string);
    (file, line, col)
}

// ===== load =====

/// `{"cmd":"load","words":[..],"labels":{..},"min":bool,"regs":{"hp":N,..}}`
/// → the listing and state. `regs` (optional) are system registers to set
/// before the first step, in place of the OS: a Lisp program expects
/// HP, HL and ENV set the way docs/os.md 3a boots (the lispc e2e tests set
/// them the same way), and the page can give HP/HL a heap.
fn load(req: &Value, session: &mut Option<Session>) -> Result<Value, String> {
    let words: Vec<u32> = req["words"]
        .as_array()
        .ok_or("words must be a list")?
        .iter()
        .map(|w| {
            w.as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or("a word is not a 32-bit number")
        })
        .collect::<Result<_, _>>()?;
    let mut labels = LabelsAt::new();
    if let Some(map) = req["labels"].as_object() {
        for (name, addr) in map {
            if let Some(a) = addr.as_u64().and_then(|v| u32::try_from(v).ok()) {
                labels.entry(a).or_default().push(name.clone());
            }
        }
    }
    for names in labels.values_mut() {
        names.sort();
    }
    let is_min = req["min"].as_bool().unwrap_or(false);

    // Drop the old machine first: each one holds 64 MB of SDRAM, and wasm
    // memory does not shrink.
    *session = None;
    let mut s = Session::new(words, labels, is_min)?;
    if let Some(map) = req["regs"].as_object() {
        for (name, value) in map {
            let reg = REGS
                .iter()
                .copied()
                .find(|r| r.name() == name.as_str())
                .ok_or_else(|| format!("no system register {name:?}"))?;
            let v = value
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| format!("regs.{name} must be a 32-bit number"))?;
            s.machine.reg.write(reg, v);
        }
    }
    let listing: Vec<Value> = s
        .program
        .iter()
        .enumerate()
        .map(|(i, &raw)| {
            let addr = i as u32 * 4;
            json!({
                "addr": addr,
                "raw": raw,
                "text": disasm::disassemble(raw, &s.labels),
                "labels": s.labels.get(&addr).cloned().unwrap_or_default(),
            })
        })
        .collect();
    let st = state(&mut s);
    *session = Some(s);
    Ok(json!({ "listing": listing, "state": st }))
}

// ===== run =====

/// `{"cmd":"run","max":N,"until":{"pc":..,"fp":..}|null}` → `{"pause":..,"state":..}`.
fn run(req: &Value, s: &mut Session) -> Result<Value, String> {
    let max = req["max"].as_u64().unwrap_or(1);
    let until = match &req["until"] {
        Value::Object(_) => Some(Until {
            pc: u32_field(&req["until"], "pc")?,
            fp: u32_field(&req["until"], "fp")?,
        }),
        _ => None,
    };
    let pause = match s.run(max, until) {
        Pause::Budget => "budget",
        Pause::Breakpoint => "breakpoint",
        Pause::Reached => "reached",
        Pause::Stopped => "stopped",
    };
    Ok(json!({ "pause": pause, "state": state(s) }))
}

// ===== state =====

const REGS: [Sysreg; 10] = [
    Sysreg::Sp,
    Sysreg::Fp,
    Sysreg::Hp,
    Sysreg::Hl,
    Sysreg::Env,
    Sysreg::Tvec,
    Sysreg::Epc,
    Sysreg::Cause,
    Sysreg::Gb,
    Sysreg::Status,
];

/// Everything the views show after a step.
fn state(s: &mut Session) -> Value {
    let pc = s.machine.pc;
    let regs: Vec<Value> = REGS
        .iter()
        .map(|&r| json!({ "name": r.name(), "value": s.reg(r) }))
        .collect();
    let status = s.reg(Sysreg::Status).unwrap_or(0);
    let cause_name = s
        .reg(Sysreg::Cause)
        .and_then(|c| u8::try_from(c).ok())
        .and_then(|c| Cause::new_with_raw_value(c).ok())
        .map(|c| c.name());
    let next_raw = s.peek(pc);

    let stopped = s.stopped.as_ref().map(|st| match st {
        Stopped::Halt { pc } => json!({ "kind": "halt", "pc": pc, "message": "halt" }),
        Stopped::DoubleFault { pc } => {
            json!({ "kind": "double_fault", "pc": pc, "message": "double fault" })
        }
        Stopped::Error { pc, message } => json!({ "kind": "error", "pc": pc, "message": message }),
    });

    let frames = s.frames();
    let frame_list: Vec<Value> = frames
        .iter()
        .enumerate()
        .map(|(i, f)| {
            // The function a frame is in: where PC is for the newest frame,
            // the caller's return PC for the others.
            let at = if i == 0 {
                Some(pc)
            } else {
                frames[i - 1].return_pc
            };
            json!({
                "fp": f.fp,
                "saved_fp": f.saved_fp,
                "return_pc": f.return_pc,
                "return_label": f.return_pc.and_then(|r| s.symbolize(r)),
                "argc": f.argc,
                "function": at.and_then(|a| s.symbolize(a)),
            })
        })
        .collect();

    let (stack, stack_cut) = stack_view(s, &frames);
    // What a Lisp program's `main` returned, once it halts: the top of stack.
    let top = s
        .top_of_stack()
        .map(|v| json!({ "value": v, "desc": value::describe(v) }));
    let io = &s.machine.mem.io;
    let io_view = json!({
        "led": io.led,
        "hex": io.hex,
        "switch": io.switch,
        "display_task": io.display_task(),
        "current_task": io.current_task(),
    });

    let out_from = s.out.len().saturating_sub(OUT_VIEW_LEN);
    let out: Vec<Value> = s.out[out_from..]
        .iter()
        .map(|&v| json!({ "value": v, "desc": value::describe(v) }))
        .collect();

    let hist_from = s.history.len().saturating_sub(HISTORY_VIEW_LEN);
    let history: Vec<Value> = s
        .history
        .iter()
        .skip(hist_from)
        .map(|h| {
            json!({
                "pc": h.pc,
                "raw": h.raw,
                "interrupt": h.interrupt,
                "text": if h.interrupt {
                    "(vblank interrupt)".to_string()
                } else {
                    h.raw.map(|r| disasm::disassemble(r, &s.labels)).unwrap_or_default()
                },
            })
        })
        .collect();

    json!({
        "pc": pc,
        "pc_label": s.symbolize(pc),
        "next": next_raw.map(|r| disasm::disassemble(r, &s.labels)),
        "at_call": next_raw.is_some_and(disasm::is_call),
        "steps": s.steps,
        "interrupts": s.interrupts,
        "frames_shown": s.frames,
        "vblank_counter": s.machine.vblank_counter,
        "min": s.is_min,
        "stopped": stopped,
        "regs": regs,
        "status": { "ie": status & 1 == 1, "in_trap": status >> 1 & 1 == 1 },
        "cause_name": cause_name,
        "frames": frame_list,
        "stack": stack,
        "stack_cut": stack_cut,
        "top": top,
        "io": io_view,
        "out_total": s.out.len(),
        "out": out,
        "history": history,
    })
}

/// The operand stack, top first, with notes from the frame headers, up to SP.
/// It starts at the bottom of the stack SP is in: STACK_BASE, or the OS
/// stack's start when SP is on the OS stack (in a handler, or halted in
/// rt.trap.halt). For any other SP below STACK_BASE (for example another
/// task's stack) the bottom is not known, so it shows 256 words and says the
/// stack is cut.
fn stack_view(s: &mut Session, frames: &[session::FrameInfo]) -> (Vec<Value>, bool) {
    let sp = s.reg(Sysreg::Sp).unwrap_or(STACK_BASE);
    let lowest = sp.saturating_sub(4 * STACK_VIEW_LEN);
    let (mut bottom, mut cut) = if sp >= STACK_BASE {
        (STACK_BASE, false)
    } else if (OS_STACK.0..=OS_STACK.1).contains(&sp) {
        (OS_STACK.0, false)
    } else {
        (lowest, true)
    };
    if bottom < lowest {
        cut = true;
    }
    bottom = bottom.max(lowest) & !3;

    let note = |addr: u32| -> Option<String> {
        for (i, f) in frames.iter().enumerate() {
            let fp = f.fp;
            let tag = if i == 0 {
                String::new()
            } else {
                format!(" (frame {i})")
            };
            match addr.wrapping_sub(fp) {
                0 => return Some(format!("saved FP{tag}")),
                4 => return Some(format!("saved ENV{tag}")),
                8 => return Some(format!("return PC{tag}")),
                12 => return Some(format!("argc{tag}")),
                _ => {}
            }
            if let Some(argc) = f.argc
                && argc < 256
                && addr < fp
                && addr >= fp.wrapping_sub(4 * argc)
            {
                // Arguments are pushed right to left: arg n is at FP − 4(n + 1).
                let n = (fp - addr) / 4 - 1;
                return Some(format!("arg {n}{tag}"));
            }
            // Above the header of the newest frame: locals, then temporaries.
            if i == 0 && addr >= fp.wrapping_add(16) && fp != 0 {
                return Some(format!("FP+{}", addr - fp));
            }
        }
        None
    };

    let mut words = Vec::new();
    let mut addr = sp;
    while addr > bottom {
        addr -= 4;
        let v = s.peek(addr);
        let note = note(addr);
        // Saved FP, return PC and argc are raw (spec "Frame layout"), so do
        // not read them as tagged values; saved ENV is tagged.
        let raw_slot = note.as_deref().is_some_and(|n| {
            n.starts_with("saved FP") || n.starts_with("return PC") || n.starts_with("argc")
        });
        let desc = match v {
            Some(v) if raw_slot && note.as_deref().is_some_and(|n| n.starts_with("return PC")) => {
                Some(s.symbolize(v).unwrap_or_else(|| format!("raw {v:#x}")))
            }
            Some(v) if raw_slot => Some(format!("raw {v:#x}")),
            Some(v) => Some(value::describe(v)),
            None => None,
        };
        words.push(json!({ "addr": addr, "value": v, "desc": desc, "note": note }));
    }
    (words, cut)
}

// ===== memory and objects =====

/// `{"cmd":"mem","addr":A,"count":N}` → `{"words":[{"addr","value","region"}]}`.
/// Only main memory has values; other regions come back as `null`.
fn mem(req: &Value, s: &mut Session) -> Result<Value, String> {
    let start = u32_field(req, "addr")? & !3;
    let count = req["count"].as_u64().unwrap_or(64).min(4096) as u32;
    let words: Vec<Value> = (0..count)
        .map(|i| start.wrapping_add(4 * i))
        .map(|a| {
            let v = s.peek(a);
            json!({
                "addr": a,
                "value": v,
                "desc": v.map(value::describe),
                "region": Region::of(a).name(),
            })
        })
        .collect();
    Ok(json!({ "words": words }))
}

/// `{"cmd":"inspect","word":W}` → what a tagged pointer points to: a cons
/// cell's car and cdr, an object's header and payload, a closure's two words.
fn inspect(req: &Value, s: &mut Session) -> Result<Value, String> {
    let word = u32_field(req, "word")?;
    let Some((kind, addr)) = value::pointer(word) else {
        return Ok(json!({ "kind": "value", "desc": value::describe(word) }));
    };
    let field = |s: &Session, a: u32, name: String| {
        let v = s.peek(a);
        json!({ "name": name, "addr": a, "value": v, "desc": v.map(value::describe) })
    };
    let fields: Vec<Value> = match kind {
        "cons" => vec![
            field(s, addr, "car".into()),
            field(s, addr + 4, "cdr".into()),
        ],
        "closure" => vec![field(s, addr, "+0".into()), field(s, addr + 4, "+4".into())],
        _ => {
            // Object header: type (bits 31–24), flags (23–16), length in words (15–0).
            let Some(header) = s.peek(addr) else {
                return Ok(json!({ "kind": kind, "addr": addr, "error": "header not readable" }));
            };
            let len = header & 0xFFFF;
            let otype = isa::Otype::new_with_raw_value((header >> 24) as u8)
                .map(|o| o.name().to_string())
                .unwrap_or_else(|v| format!("type {v:#04x}"));
            let mut fields = vec![json!({
                "name": "header", "addr": addr, "value": header,
                "desc": format!("{otype}, flags {:#04x}, {len} words", header >> 16 & 0xFF),
            })];
            for i in 0..len.min(64) {
                fields.push(field(s, addr + 4 + 4 * i, format!("[{i}]")));
            }
            fields
        }
    };
    Ok(json!({ "kind": kind, "addr": addr, "fields": fields }))
}

// ===== breakpoints and switches =====

/// `{"cmd":"breakpoints","addrs":[..]}` replaces the breakpoints.
fn breakpoints(req: &Value, s: &mut Session) -> Result<Value, String> {
    s.breakpoints = req["addrs"]
        .as_array()
        .ok_or("addrs must be a list")?
        .iter()
        .filter_map(|a| a.as_u64().and_then(|v| u32::try_from(v).ok()))
        .collect();
    Ok(json!({ "count": s.breakpoints.len() }))
}

/// `{"cmd":"switch","value":V}` sets SW9–SW0, what a program reads at 0xFF00.
fn switch(req: &Value, s: &mut Session) -> Result<Value, String> {
    s.machine.mem.io.switch = (u32_field(req, "value")? & 0x3FF) as u16;
    Ok(json!({ "switch": s.machine.mem.io.switch }))
}

// ===== WebAssembly interface =====
//
// The page writes a request into memory from `ide_alloc`, calls `ide_call`
// with it, then reads `ide_result_len` bytes at `ide_result_ptr`.
// After a trap (a panic in Rust), `ide_panic_ptr`/`ide_panic_len` hold the
// panic message; the page then starts a new instance.

thread_local! {
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static PIXELS: RefCell<Vec<u8>> = RefCell::new(vec![0; 160 * 120 * 4]);
    static PANIC: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn ide_init() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info.to_string().into_bytes();
        PANIC.with(|p| {
            if let Ok(mut p) = p.try_borrow_mut() {
                *p = msg;
            }
        });
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn ide_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr` and `cap` must come from one `ide_alloc` call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ide_free(ptr: *mut u8, cap: usize) {
    drop(unsafe { Vec::from_raw_parts(ptr, 0, cap) });
}

/// # Safety
/// `ptr` must point to `len` bytes of UTF-8 written by the page.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ide_call(ptr: *const u8, len: usize) {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let answer = match std::str::from_utf8(bytes) {
        Ok(req) => handle(req),
        Err(_) => json!({ "error": "request is not UTF-8" }).to_string(),
    };
    RESULT.with_borrow_mut(|r| *r = answer.into_bytes());
}

#[unsafe(no_mangle)]
pub extern "C" fn ide_result_ptr() -> *const u8 {
    RESULT.with_borrow(|r| r.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn ide_result_len() -> usize {
    RESULT.with_borrow(|r| r.len())
}

/// Fills the pixel buffer with frame buffer `task` (front, or back when
/// `back` is 1) and returns where it is; null when no program is loaded.
#[unsafe(no_mangle)]
pub extern "C" fn ide_frame(task: u32, back: u32) -> *const u8 {
    SESSION.with_borrow(|session| match session {
        Some(s) => PIXELS.with_borrow_mut(|px| {
            s.frame_rgba(task as usize, back == 1, px);
            px.as_ptr()
        }),
        None => std::ptr::null(),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ide_panic_ptr() -> *const u8 {
    PANIC.with_borrow(|p| p.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn ide_panic_len() -> usize {
    PANIC.with_borrow(|p| p.len())
}
