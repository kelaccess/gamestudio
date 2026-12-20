//! The preset script library: ready-made object scripts baked into the binary (presets/ folder,
//! collected by build.rs). Each file starts with a header:
//! `-- @name ...`, `-- @category ...`, `-- @about ...`, optional `-- @needs ...`.

include!(concat!(env!("OUT_DIR"), "/presets.rs"));

#[derive(Clone, Debug)]
pub struct Preset {
    /// File name to copy into the project's scripts/ folder (e.g. "platformerPlayer.lua").
    pub file: &'static str,
    pub name: String,
    pub category: String,
    pub about: String,
    pub needs: String,
    pub source: &'static str,
}

fn parse(rel: &'static str, source: &'static str) -> Preset {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    let folder = rel.split('/').next().unwrap_or("");
    let mut p = Preset {
        file,
        name: file.trim_end_matches(".lua").to_string(),
        category: folder.to_string(),
        about: String::new(),
        needs: String::new(),
        source,
    };
    for line in source.lines().take(12) {
        let Some(rest) = line.trim().strip_prefix("--") else { break };
        let rest = rest.trim();
        for (tag, field) in [("@name", &mut p.name), ("@category", &mut p.category), ("@about", &mut p.about), ("@needs", &mut p.needs)] {
            if let Some(v) = rest.strip_prefix(tag) {
                *field = v.trim().to_string();
            }
        }
    }
    p
}

/// Every preset, sorted by category then name.
pub fn all() -> &'static [Preset] {
    static ALL: std::sync::OnceLock<Vec<Preset>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<Preset> = PRESET_FILES.iter().map(|(rel, src)| parse(rel, src)).collect();
        v.sort_by(|a, b| a.category.cmp(&b.category).then(a.name.cmp(&b.name)));
        v
    })
}
