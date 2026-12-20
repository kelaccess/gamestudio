//! Bakes every preset script in presets/<category>/*.lua into the binary (see src/presets.rs).

use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
    println!("cargo:rerun-if-changed=presets");
    let mut files = Vec::new();
    if let Ok(dirs) = std::fs::read_dir(&root) {
        for d in dirs.flatten() {
            let p = d.path();
            if p.is_dir() {
                println!("cargo:rerun-if-changed={}", p.display());
                if let Ok(rd) = std::fs::read_dir(&p) {
                    for f in rd.flatten() {
                        let f = f.path();
                        if f.extension().is_some_and(|e| e == "lua") {
                            files.push(f);
                        }
                    }
                }
            }
        }
    }
    files.sort();
    let mut out = String::from("pub static PRESET_FILES: &[(&str, &str)] = &[\n");
    for f in &files {
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        out.push_str(&format!("    ({rel:?}, include_str!({:?})),\n", f.display().to_string()));
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("presets.rs");
    std::fs::write(dest, out).unwrap();
}
