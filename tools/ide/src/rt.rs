//! The Lisp runtime the blocks can call: the files in `tools/lispc/rt/`,
//! found when the IDE is built (build.rs).
//!
//! A function is listed when its file has a line
//! `;! (extern (name a b ...) rt.label)` and defines `rt.label:` (see
//! tools/lispc/rt/README.md). The line is the `extern` a Lisp program
//! writes, so the blocks copy it as it is.

use serde_json::{Value, json};

mod files {
    include!(concat!(env!("OUT_DIR"), "/rt_files.rs"));
}

/// Every runtime file as `(name, text)`; `name` is `rt/<file>.asm`.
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
    /// The file it is in, e.g. `rt/make_vector.asm`.
    pub file: String,
    /// The `extern` line, e.g. `(extern (make-vector n x) rt.make_vector)`.
    pub decl: String,
}

/// The functions in all runtime files, in file order.
pub fn funcs() -> Vec<Func> {
    files()
        .iter()
        .flat_map(|(file, text)| funcs_in(file, text))
        .collect()
}

/// The functions declared in one file. A `;!` line that is not an `extern`
/// of an `rt.` label the file defines is skipped.
pub fn funcs_in(file: &str, text: &str) -> Vec<Func> {
    text.lines()
        .filter_map(|line| line.trim_start().strip_prefix(";!"))
        .filter_map(|decl| parse_decl(decl.trim()))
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

/// `(extern (name a b) rt.label)` → `(name, [a, b], rt.label)`.
fn parse_decl(decl: &str) -> Option<(String, Vec<String>, String)> {
    let inner = decl.strip_prefix("(extern")?.strip_suffix(')')?.trim();
    let inner = inner.strip_prefix('(')?;
    let (sig, label) = inner.split_once(')')?;
    let label = label.trim();
    let mut words = sig.split_whitespace().map(str::to_string);
    let name = words.next()?;
    let params: Vec<String> = words.collect();
    let ok_label = label.strip_prefix("rt.").is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    });
    ok_label.then(|| (name, params, label.to_string()))
}

/// Whether `text` has a line starting with `label:`.
pub fn defines(text: &str, label: &str) -> bool {
    text.lines().any(|l| {
        l.trim_start()
            .strip_prefix(label)
            .is_some_and(|rest| rest.starts_with(':'))
    })
}

/// The labels a runtime file defines for callers: `rt.<name>:` with no
/// second dot, so `rt.make_vector.loop` is left out.
pub fn labels_in(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|l| l.trim_start().split_once(':').map(|(label, _)| label))
        .filter(|label| {
            label.strip_prefix("rt.").is_some_and(|rest| {
                !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
        })
        .collect()
}

/// The runtime files a build needs: each file one of whose labels is used
/// as an operand in `compiled` (lispc's output, e.g. `call rt.make_vector,
/// 2`) and is not defined by any of `asm_files` (the person may have added
/// the file themselves).
pub fn needed<'a>(
    compiled: &str,
    asm_files: &[(String, String)],
) -> Vec<(&'static str, &'static str)> {
    let used = |label: &str| {
        compiled.lines().any(|line| {
            let code = line.split(';').next().unwrap_or("");
            code.split(|c: char| c.is_whitespace() || c == ',')
                .any(|tok| tok == label)
        })
    };
    let defined = |label: &str| asm_files.iter().any(|(_, text)| defines(text, label));
    files()
        .iter()
        .filter(|(_, text)| labels_in(text).into_iter().any(|l| used(l) && !defined(l)))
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
