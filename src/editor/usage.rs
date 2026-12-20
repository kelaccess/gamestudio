//! Which project files nothing points to, for the Project files "Hide unused" toggle.
//!
//! Starting points are the files at the project root (game.json, main.lua, scene.json, ...) plus
//! any extra roots the editor passes in (the open scene, open code tabs). A text file that is in
//! use marks another file as used when it mentions its path ("scripts/fire.lua", "scripts.fire")
//! or its name in quotes ("fire", 'player_d'), which covers scene/prefab fields, `go`, `spawn`,
//! `sfx`, `synth` and `require`. Files next to a used file with the same name (model.obj +
//! model.mtl + model.png) count as used too. Only files inside folders can be reported unused.

use std::collections::BTreeSet;
use std::path::Path;

/// Text files larger than this are not scanned for references (they still count as used).
const MAX_SCAN: u64 = 2 * 1024 * 1024;

fn is_text(rel: &str) -> bool {
    let ext = rel.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "lua" | "json" | "txt" | "md" | "mtl" | "gltf" | "toml" | "cfg" | "ini")
}

/// `dir/name.ext` -> (`dir/name`, `name`).
fn stems(rel: &str) -> (&str, &str) {
    let no_ext = rel.rsplit_once('.').map_or(rel, |(a, _)| a);
    let name = no_ext.rsplit_once('/').map_or(no_ext, |(_, b)| b);
    (no_ext, name)
}

/// The strings that point at `rel`: its path, and its name / dir/name / dir.name in quotes.
fn patterns(rel: &str) -> Vec<String> {
    let (no_ext, name) = stems(rel);
    let mut out = vec![rel.to_string()];
    if !name.is_empty() {
        let dotted = no_ext.replace('/', ".");
        for n in [name, no_ext, dotted.as_str()] {
            out.push(format!("\"{n}\""));
            out.push(format!("'{n}'"));
        }
    }
    out.dedup();
    out
}

/// Above this many files the scan is skipped (nothing is reported unused) to keep the editor smooth.
const MAX_FILES: usize = 1500;

/// Files under folders that nothing in use refers to. `files` are project-relative paths with
/// forward slashes; `extra_roots` are always treated as used.
pub fn unused_files(root: &Path, files: &[String], extra_roots: &[String]) -> BTreeSet<String> {
    let read = |rel: &str| -> Option<String> {
        let p = root.join(rel);
        if !is_text(rel) || std::fs::metadata(&p).ok()?.len() > MAX_SCAN {
            return None;
        }
        std::fs::read_to_string(p).ok()
    };
    let mut used: BTreeSet<String> = files.iter().filter(|f| !f.contains('/')).cloned().collect();
    used.extend(extra_roots.iter().filter(|r| files.contains(r)).cloned());
    if files.len() > MAX_FILES {
        return BTreeSet::new();
    }
    let pats: Vec<Vec<String>> = files.iter().map(|f| patterns(f)).collect();
    let mut queue: Vec<String> = used.iter().cloned().collect();
    while let Some(f) = queue.pop() {
        let Some(text) = read(&f) else { continue };
        for (c, ps) in files.iter().zip(&pats) {
            if !used.contains(c) && ps.iter().any(|p| text.contains(p.as_str())) {
                used.insert(c.clone());
                queue.push(c.clone());
            }
        }
    }
    // Siblings with the same name as a used file (exported model + material + texture).
    let used_stems: BTreeSet<&str> = used.iter().map(|f| stems(f).0).collect();
    files.iter().filter(|f| !used.contains(*f) && !used_stems.contains(stems(f).0)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> (std::path::PathBuf, Vec<String>) {
        let dir = std::env::temp_dir().join(format!("gs_usage_{}_{}", std::process::id(), files.len()));
        let _ = std::fs::remove_dir_all(&dir);
        for (rel, body) in files {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        }
        (dir, files.iter().map(|(r, _)| r.to_string()).collect())
    }

    #[test]
    fn follows_references_and_reports_the_rest() {
        let (dir, files) = project(&[
            ("game.json", r#"{"start_scene": "main"}"#),
            ("main.lua", r#"function init() go("level2") end"#),
            ("scene.json", r#"{"objects":[{"script":"scripts/tankControls2.lua"}]}"#),
            ("scenes/level2.json", r#"{"objects":[{"script":"scripts/bobber.lua"}]}"#),
            ("scenes/old.json", r#"{"objects":[{"script":"scripts/fire.lua"}]}"#),
            ("scripts/tankControls2.lua", r#"synth("sound_1") spawn('player_d')"#),
            ("scripts/tankControls.lua", ""),
            ("scripts/bobber.lua", r#"local f = require("scripts.fire2")"#),
            ("scripts/fire.lua", ""),
            ("scripts/fire2.lua", ""),
            ("prefabs/player_d.json", r#"{"mesh":"assets/ship.obj"}"#),
            ("sfx/sound_1.json", "{}"),
            ("sfx/sound_2.json", "{}"),
            ("assets/ship.obj", "mtllib ship.mtl"),
            ("assets/ship.mtl", ""),
            ("assets/ship.png", ""),
        ]);
        let unused = unused_files(&dir, &files, &[]);
        let want: BTreeSet<String> =
            ["scenes/old.json", "scripts/tankControls.lua", "scripts/fire.lua", "sfx/sound_2.json"].iter().map(|s| s.to_string()).collect();
        assert_eq!(unused, want);
        // An open file is never hidden.
        let unused = unused_files(&dir, &files, &["scripts/fire.lua".to_string()]);
        assert!(!unused.contains("scripts/fire.lua"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
