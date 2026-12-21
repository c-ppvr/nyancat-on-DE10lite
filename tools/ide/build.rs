//! Finds the Lisp runtime, `tools/lispc/rt/*.asm`, and the OS's assembly
//! files, `os/*.asm` at the top of the repo, and puts every file in the wasm
//! (`$OUT_DIR/rt_files.rs`, used by src/rt.rs) as `rt/<file>` and
//! `os/<file>`. A new file in either folder needs no change here: it is
//! picked up on the next build. `os/` may not exist yet; then only the
//! runtime is found.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// The `.asm` files in `dir`, sorted; none if `dir` does not exist.
fn asm_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .map(|it| {
            it.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "asm"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let root = Path::new(&manifest).join("../..");
    let rt = Path::new(&manifest).join("../lispc/rt");
    let os = root.join("os");
    println!("cargo:rerun-if-changed={}", rt.display());
    if os.is_dir() {
        println!("cargo:rerun-if-changed={}", os.display());
    } else {
        // Creating os/ changes the repo root, so the next build finds it.
        println!("cargo:rerun-if-changed={}", root.display());
    }

    let mut out = String::from("pub const FILES: &[(&str, &str)] = &[\n");
    for (folder, dir) in [("rt", &rt), ("os", &os)] {
        for path in asm_files(dir) {
            println!("cargo:rerun-if-changed={}", path.display());
            let name = path.file_name().unwrap().to_string_lossy();
            let abs = fs::canonicalize(&path).unwrap();
            out += &format!(
                "    ({:?}, include_str!({:?})),\n",
                format!("{folder}/{name}"),
                abs
            );
        }
    }
    out += "];\n";
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("rt_files.rs"),
        out,
    )
    .unwrap();
}
