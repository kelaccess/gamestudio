//! Standalone game export: bundles the current binary with a copy of the project.

use std::fs;
use std::path::{Path, PathBuf};

const SKIP_DIRS: &[&str] = &[".gamestudio", ".git", "export", "target"];

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst)
        .map_err(|e| format!("failed to create directory '{}': {e}", dst.display()))?;
    let entries = fs::read_dir(src)
        .map_err(|e| format!("failed to read directory '{}': {e}", src.display()))?;
    for entry in entries {
        let entry = entry
            .map_err(|e| format!("failed to read entry in '{}': {e}", src.display()))?;
        let path = entry.path();
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        if path.is_dir() {
            if SKIP_DIRS.contains(&name.as_ref()) {
                continue;
            }
            copy_dir_recursive(&path, &dst.join(&file_name))?;
        } else if path.is_file() {
            let target = dst.join(&file_name);
            fs::copy(&path, &target).map_err(|e| {
                format!(
                    "failed to copy '{}' to '{}': {e}",
                    path.display(),
                    target.display()
                )
            })?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)
        .map_err(|e| format!("failed to read metadata for '{}': {e}", path.display()))?
        .permissions();
    perms.set_mode(mode);
    fs::set_permissions(path, perms)
        .map_err(|e| format!("failed to set permissions on '{}': {e}", path.display()))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> Result<(), String> {
    Ok(())
}

pub fn export_game(project_root: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    let game_dir = dest_dir.join("game");
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("failed to create '{}': {e}", dest_dir.display()))?;
    fs::create_dir_all(&game_dir)
        .map_err(|e| format!("failed to create '{}': {e}", game_dir.display()))?;

    let exe_src = std::env::current_exe()
        .map_err(|e| format!("failed to locate current executable: {e}"))?;
    let exe_dst = dest_dir.join("gamestudio");
    fs::copy(&exe_src, &exe_dst).map_err(|e| {
        format!(
            "failed to copy executable '{}' to '{}': {e}",
            exe_src.display(),
            exe_dst.display()
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&exe_src)
            .map(|m| m.permissions().mode() | 0o111)
            .unwrap_or(0o755);
        set_mode(&exe_dst, mode)?;
    }

    copy_dir_recursive(project_root, &game_dir)?;

    let play_sh = dest_dir.join("play.sh");
    let script = "#!/bin/sh\nDIR=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\nexec \"$DIR/gamestudio\" run \"$DIR/game\" \"$@\"\n";
    fs::write(&play_sh, script)
        .map_err(|e| format!("failed to write '{}': {e}", play_sh.display()))?;
    set_mode(&play_sh, 0o755)?;

    Ok(dest_dir.to_path_buf())
}
