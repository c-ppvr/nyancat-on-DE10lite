//! The assembly functions the blocks can call: the Lisp runtime in
//! `tools/lispc/rt/` and the OS's files in `os/` (decided 2026-12-21, see
//! docs/os.md item 9e), found when the IDE is built (build.rs). They are
//! named `rt/<file>.asm` and `os/<file>.asm`.
//!
//! A function is listed when its file has a line
//! `;! (extern (name a b ...) rt.label)` and defines `rt.label:` (see
//! tools/lispc/rt/README.md). The label starts with the file's folder:
//! `rt.` for a file in `rt/`, `os.` for a file in `os/`. The line is the
//! `extern` a Lisp program writes, so the blocks copy it as it is.

use serde_json::{Value, json};

mod files {
    include!(concat!(env!("OUT_DIR"), "/rt_files.rs"));
}

/// Every file as `(name, text)`; `name` is `rt/<file>.asm` or
/// `os/<file>.asm`.
pub fn files() -> &'static [(&'static str, &'static str)] {
    files::FILES
}

/// The trap table and `rt.dispatch`. Every Lisp build puts it first, so the
/// table starts at address 0 and lispc's output follows it (decided by the
/// lispc owner, 2026-12-21; see the top of tools/lispc/rt/handlers.asm).
pub const HANDLERS: &str = "rt/handlers.asm";

/// A label only the trap table file defines: a file that defines it is a
/// copy of handlers.asm (maybe changed) and takes its place.
pub const HANDLERS_LABEL: &str = "rt.dispatch";

/// `rt/handlers.asm` as `(name, text)`.
pub fn handlers() -> Option<(&'static str, &'static str)> {
    files().iter().find(|(name, _)| *name == HANDLERS).copied()
}

/// One runtime function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Func {
    /// The Lisp name in the `extern`, e.g. `make-vector`.
    pub name: String,
    /// Its parameter names.
    pub params: Vec<String>,
    /// The assembly label, e.g. `rt.make_vector`.
    pub label: String,
    /// The file it is in, e.g. `rt/make_vector.asm` or `os/sys.asm`.
    pub file: String,
    /// The `extern` line, e.g. `(extern (make-vector n x) rt.make_vector)`.
    pub decl: String,
}

/// The functions in all files, in file order (`rt/` first, then `os/`).
pub fn funcs() -> Vec<Func> {
    files()
        .iter()
        .flat_map(|(file, text)| funcs_in(file, text))
        .collect()
}

/// The label prefix of a file's functions: its folder and a dot, `rt.` for
/// `rt/x.asm`, `os.` for `os/x.asm`; `rt.` for a name with no folder.
pub fn prefix(file: &str) -> String {
    match file.split_once('/') {
        Some((folder, _)) => format!("{folder}."),
        None => "rt.".to_string(),
    }
}

/// Whether `label` is `<prefix><name>` with one name of letters, digits and
/// `_`: `rt.make_vector`, not `rt.make_vector.loop` or `os.x` for `rt.`.
fn is_label(label: &str, prefix: &str) -> bool {
    label.strip_prefix(prefix).is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// The functions declared in one file. A `;!` line that is not an `extern`
/// of a label with the file's prefix (see `prefix`) that the file defines
/// is skipped.
pub fn funcs_in(file: &str, text: &str) -> Vec<Func> {
    let prefix = prefix(file);
    text.lines()
        .filter_map(|line| line.trim_start().strip_prefix(";!"))
        .filter_map(|decl| parse_decl(decl.trim(), &prefix))
        .filter(|(_, _, label)| defines(text, label))
        .map(|(name, params, label)| Func {
            decl: format!(
                "(extern ({}) {label})",
                [name.as_str()]
                    .into_iter()
                    .chain(params.iter().map(String::as_str))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            name,
            params,
            label,
            file: file.to_string(),
        })
        .collect()
}

/// `(extern (name a b) rt.label)` → `(name, [a, b], rt.label)`, when the
/// label starts with `prefix`.
fn parse_decl(decl: &str, prefix: &str) -> Option<(String, Vec<String>, String)> {
    let inner = decl.strip_prefix("(extern")?.strip_suffix(')')?.trim();
    let inner = inner.strip_prefix('(')?;
    let (sig, label) = inner.split_once(')')?;
    let label = label.trim();
    let mut words = sig.split_whitespace().map(str::to_string);
    let name = words.next()?;
    let params: Vec<String> = words.collect();
    is_label(label, prefix).then(|| (name, params, label.to_string()))
}

/// Whether `text` has a line starting with `label:`.
pub fn defines(text: &str, label: &str) -> bool {
    text.lines().any(|l| {
        l.trim_start()
            .strip_prefix(label)
            .is_some_and(|rest| rest.starts_with(':'))
    })
}

/// The labels a file defines for callers: `<prefix><name>:` with no second
/// dot (see `prefix`), so `rt.make_vector.loop` is left out.
pub fn labels_in<'t>(file: &str, text: &'t str) -> Vec<&'t str> {
    let prefix = prefix(file);
    text.lines()
        .filter_map(|l| l.trim_start().split_once(':').map(|(label, _)| label))
        .filter(|label| is_label(label, &prefix))
        .collect()
}

/// The files a build needs (`rt/` and `os/`): each file one of whose labels
/// is used as an operand in `compiled` (lispc's output, e.g. `call
/// rt.make_vector, 2`) and is not defined by any of `asm_files` (the person
/// may have added the file themselves).
pub fn needed(compiled: &str, asm_files: &[(String, String)]) -> Vec<(&'static str, &'static str)> {
    needed_in(files(), compiled, asm_files)
}

/// `needed`, choosing from `files` instead of the files found at build
/// time (for tests).
pub fn needed_in<'f>(
    files: &[(&'f str, &'f str)],
    compiled: &str,
    asm_files: &[(String, String)],
) -> Vec<(&'f str, &'f str)> {
    let used = |label: &str| {
        compiled.lines().any(|line| {
            let code = line.split(';').next().unwrap_or("");
            code.split(|c: char| c.is_whitespace() || c == ',')
                .any(|tok| tok == label)
        })
    };
    let defined = |label: &str| asm_files.iter().any(|(_, text)| defines(text, label));
    files
        .iter()
        .filter(|(name, text)| {
            labels_in(name, text)
                .into_iter()
                .any(|l| used(l) && !defined(l))
        })
        .copied()
        .collect()
}

/// The `runtime` answer: `{"files":[{"name","text"}],"funcs":[{"name","params","label","file","decl"}]}`.
pub fn answer() -> Value {
    let files: Vec<Value> = files()
        .iter()
        .map(|(name, text)| json!({ "name": name, "text": text }))
        .collect();
    let funcs: Vec<Value> = funcs()
        .into_iter()
        .map(|f| json!({ "name": f.name, "params": f.params, "label": f.label, "file": f.file, "decl": f.decl }))
        .collect();
    json!({ "files": files, "funcs": funcs })
}
