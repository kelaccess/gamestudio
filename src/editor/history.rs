//! Local file history: every save keeps the previous version of a script, and text thrown away
//! with "Discard" is kept too, in `<project>/.gamestudio/history/`. File > Restore earlier
//! version brings any of them back. Nothing a user typed is ever lost for good.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Versions kept per file.
const KEEP: usize = 40;

fn dir_for(root: &Path, rel: &str) -> PathBuf {
    root.join(".gamestudio").join("history").join(rel.replace(['/', '\\'], "__"))
}

/// Stores `text` as a version of `rel`. `why` ends up in the file name ("saved", "discarded").
pub fn keep(root: &Path, rel: &str, text: &str, why: &str) {
    if text.is_empty() {
        return;
    }
    let dir = dir_for(root, rel);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    // skip if identical to the newest version
    if let Some((p, ..)) = list(root, rel).first() {
        if std::fs::read_to_string(p).is_ok_and(|t| t == text) {
            return;
        }
    }
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let _ = std::fs::write(dir.join(format!("{ms}-{why}.txt")), text);
    for (old, ..) in list(root, rel).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(old);
    }
}

/// Before overwriting `rel` on disk with `new`, keep what is there now.
pub fn keep_disk(root: &Path, rel: &str, new: &str) {
    if let Ok(old) = std::fs::read_to_string(root.join(rel)) {
        if old != new {
            keep(root, rel, &old, "before-save");
        }
    }
}

/// Versions of `rel`, newest first: (path, unix millis, why, size in bytes).
pub fn list(root: &Path, rel: &str) -> Vec<(PathBuf, u128, String, u64)> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir_for(root, rel)) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Some(stem) = name.strip_suffix(".txt") else { continue };
            let Some((ms, why)) = stem.split_once('-') else { continue };
            let Ok(ms) = ms.parse::<u128>() else { continue };
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            v.push((e.path(), ms, why.replace('-', " "), size));
        }
    }
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

/// "3 min ago" style age of a unix-millis timestamp.
pub fn age(ms: u128) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let s = (now.saturating_sub(ms) / 1000) as u64;
    match s {
        0..=59 => format!("{s} s ago"),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86_400),
    }
}
