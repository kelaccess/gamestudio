//! Project folder layout: `game.json` (settings), `scene.json` (the first scene, called "main"),
//! `scenes/<name>.json` (more scenes), `main.lua`, `scripts/`, `assets/`.

use crate::world::{BodyDesc, CameraDesc, Env, LightDesc, PixelFx, ScriptVar};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct GameConfig {
    pub name: String,
    pub main: String,
    pub window: [u32; 2],
    /// Scene the game starts in ("main" = scene.json).
    pub start_scene: String,
    pub env: Env,
    pub fx: PixelFx,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self { name: "My Game".into(), main: "main.lua".into(), window: [1280, 720], start_scene: MAIN_SCENE.into(), env: Env::default(), fx: PixelFx::default() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SceneNode {
    pub name: String,
    pub tag: String,
    pub mesh: String,
    pub texture: String,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scale: [f32; 3],
    pub color: [f32; 4],
    pub visible: bool,
    pub unlit: bool,
    pub emissive: f32,
    pub tile: f32,
    pub script: String,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub script_vars: std::collections::BTreeMap<String, ScriptVar>,
    pub parent: Option<String>,
    pub body: Option<BodyDesc>,
    pub light: Option<LightDesc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraDesc>,
}

impl Default for SceneNode {
    fn default() -> Self {
        Self {
            name: "object".into(),
            tag: String::new(),
            mesh: String::new(),
            texture: String::new(),
            pos: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0; 3],
            color: [1.0; 4],
            visible: true,
            unlit: false,
            emissive: 0.0,
            tile: 1.0,
            script: String::new(),
            script_vars: std::collections::BTreeMap::new(),
            parent: None,
            body: None,
            light: None,
            camera: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Scene {
    pub objects: Vec<SceneNode>,
}

pub fn load_config(dir: &Path) -> GameConfig {
    let mut cfg: GameConfig = fs::read_to_string(dir.join("game.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    cfg.env.normalize();
    cfg
}

pub fn save_config(dir: &Path, cfg: &GameConfig) -> std::io::Result<()> {
    keep_if_unreadable::<GameConfig>(&dir.join("game.json"));
    fs::write(dir.join("game.json"), serde_json::to_string_pretty(cfg).unwrap())
}

/// Name of the first scene, stored in `scene.json` (every other scene lives in `scenes/`).
pub const MAIN_SCENE: &str = "main";

/// File of a scene, relative to the project: "main" is `scene.json`, others `scenes/<name>.json`.
pub fn scene_rel(name: &str) -> String {
    if name == MAIN_SCENE || name.is_empty() {
        "scene.json".into()
    } else {
        format!("scenes/{}.json", clean_scene_name(name))
    }
}

/// Every scene of the project: "main" first, then `scenes/*.json` sorted by name.
pub fn list_scenes(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir.join("scenes"))
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.strip_suffix(".json").filter(|s| !s.is_empty() && !s.starts_with('.')).map(|s| s.to_string())
                })
                .filter(|n| n != MAIN_SCENE)
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|a| a.to_lowercase());
    v.insert(0, MAIN_SCENE.into());
    v
}

pub fn scene_exists(dir: &Path, name: &str) -> bool {
    name == MAIN_SCENE || dir.join(scene_rel(name)).exists()
}

/// A scene name that works as a file name: letters, digits, `_` and `-` (spaces become `_`).
pub fn clean_scene_name(name: &str) -> String {
    name.trim().chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

pub fn load_scene_named(dir: &Path, name: &str) -> Result<Scene, String> {
    let rel = scene_rel(name);
    match fs::read_to_string(dir.join(&rel)) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{rel}: {e}")),
        Err(_) => Ok(Scene::default()),
    }
}

pub fn save_scene(dir: &Path, scene: &Scene) -> std::io::Result<()> {
    save_scene_named(dir, MAIN_SCENE, scene)
}

pub fn save_scene_named(dir: &Path, name: &str, scene: &Scene) -> std::io::Result<()> {
    let path = dir.join(scene_rel(name));
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    keep_if_unreadable::<Scene>(&path);
    fs::write(path, serde_json::to_string_pretty(scene).unwrap())
}

/// Before overwriting `path`: if it exists but doesn't parse (it loaded as a default), copy it
/// to `<file>.broken` so a hand-edited file with a typo isn't silently replaced.
fn keep_if_unreadable<T: serde::de::DeserializeOwned>(path: &Path) {
    let Ok(text) = fs::read_to_string(path) else { return };
    if serde_json::from_str::<T>(&text).is_err() {
        let mut backup = path.as_os_str().to_owned();
        backup.push(".broken");
        let _ = fs::write(PathBuf::from(backup), text);
    }
}

pub fn is_project(dir: &Path) -> bool {
    dir.join("game.json").exists() || dir.join("main.lua").exists()
}

fn is_lua_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn strip_lua_line_comment(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            return &s[..i];
        }
        i += 1;
    }
    s
}

fn parse_lua_string_literal(s: &str) -> Option<String> {
    let mut chars = s.chars();
    let q = chars.next()?;
    if q != '"' && q != '\'' {
        return None;
    }
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                '\'' => out.push('\''),
                other => out.push(other),
            }
        } else if c == q {
            return if chars.next().is_none() { Some(out) } else { None };
        } else {
            out.push(c);
        }
    }
    None
}

/// Parses top-level lines of the form `<Ident>.<key> = <number|bool|"string"|'string'>`
/// (skipping comments, functions, tables, expressions, indented lines, and duplicate keys).
pub fn parse_script_vars(src: &str) -> Vec<(String, ScriptVar)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw_line in src.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.is_empty() || line.starts_with(char::is_whitespace) || line.starts_with("--") {
            continue;
        }
        let Some(eq_idx) = line.find('=') else { continue };
        let lhs_raw = &line[..eq_idx];
        let rhs_raw = &line[eq_idx + 1..];
        if lhs_raw.ends_with(['=', '~', '<', '>']) || rhs_raw.starts_with('=') {
            continue;
        }
        let lhs = lhs_raw.trim();
        let mut parts = lhs.split('.');
        let (Some(table), Some(key), None) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if !is_lua_ident(table) || !is_lua_ident(key) {
            continue;
        }
        if seen.contains(key) {
            continue;
        }
        let rhs = strip_lua_line_comment(rhs_raw).trim();
        let val = if rhs == "true" {
            Some(ScriptVar::Bool(true))
        } else if rhs == "false" {
            Some(ScriptVar::Bool(false))
        } else if rhs.starts_with('"') || rhs.starts_with('\'') {
            parse_lua_string_literal(rhs).map(ScriptVar::Str)
        } else if rhs.starts_with(|c: char| c.is_ascii_digit() || c == '-') && !rhs.contains(char::is_whitespace) {
            rhs.parse::<f64>().ok().filter(|n| n.is_finite()).map(ScriptVar::Num)
        } else {
            None
        };
        if let Some(v) = val {
            seen.insert(key.to_string());
            out.push((key.to_string(), v));
        }
    }
    out
}

pub fn prefabs_dir(root: &Path) -> PathBuf {
    root.join("prefabs")
}

pub fn save_prefab(root: &Path, name: &str, nodes: &[SceneNode]) -> Result<PathBuf, String> {
    let stem = name.strip_suffix(".json").unwrap_or(name);
    let clean = clean_scene_name(stem);
    if clean.is_empty() {
        return Err("prefab name is empty".into());
    }
    let dir = prefabs_dir(root);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{clean}.json"));
    let data = serde_json::to_string_pretty(&Scene { objects: nodes.to_vec() }).map_err(|e| e.to_string())?;
    fs::write(&path, data).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn load_prefab(root: &Path, name: &str) -> Result<Vec<SceneNode>, String> {
    let stem = name.strip_suffix(".json").unwrap_or(name);
    let clean = clean_scene_name(stem);
    if clean.is_empty() {
        return Err("prefab name is empty".into());
    }
    let path = prefabs_dir(root).join(format!("{clean}.json"));
    let text = fs::read_to_string(&path).map_err(|e| format!("prefab '{clean}': {e}"))?;
    let scene: Scene = serde_json::from_str(&text).map_err(|e| format!("prefab '{clean}': {e}"))?;
    Ok(scene.objects)
}

pub fn list_prefabs(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(prefabs_dir(root))
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.strip_suffix(".json").filter(|s| !s.is_empty() && !s.starts_with('.')).map(|s| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|a| a.to_lowercase());
    v
}

pub const MAIN_TEMPLATE: &str = r#"-- Welcome to GameStudio!
-- init() runs once, update(dt) runs every frame, draw() is for the 2D HUD.
-- Objects placed in the editor are in scene.json; grab them with find("name").
-- Press Help > Lua API (or F1 to hide the editor) any time.

function init()
  -- The look (preset, pixel size, palette) comes from the project settings: click empty space
  -- in the scene and use the Look section. Lua can still change it, e.g. gfx("ps1") or pixel(2).

  namespace("s")       -- every object in the scene is now s.<name>: s.player, s.ground, ...
  player = s.player
  cam.pos(0, 5, 9)
  cam.lookAt(0, 0, 0)
end

function update(dt)
  -- move() returns the WASD / arrow keys / left stick direction
  local mx, mz = move()
  player.x = player.x + mx * 5 * dt
  player.z = player.z + mz * 5 * dt

  if btnp("a") then           -- space / Z / gamepad A
    synth("jump")
  end
end

function draw()
  text("hello, gamestudio!", 4, 4, 7)
end
"#;

pub const SCRIPT_TEMPLATE: &str = r#"-- An object script. Attach it to an object in the Inspector (Script field)
-- or with spawn("cube", { script = "scripts/this_file.lua" }).
-- `self` is the object: self.x, self.ry, self.color ... plus any fields you add.
local S = {}

function S:init()
  self.speed = 90
end

function S:update(dt)
  self.ry = self.ry + self.speed * dt
end

return S
"#;

/// Creates a new project from the template. Fails if the folder already contains a project.
pub fn create_project(dir: &Path, name: &str) -> Result<(), String> {
    if is_project(dir) {
        return Err(format!("{} already contains a project", dir.display()));
    }
    fs::create_dir_all(dir.join("scripts")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join("assets")).map_err(|e| e.to_string())?;
    let cfg = GameConfig { name: name.to_string(), ..Default::default() };
    save_config(dir, &cfg).map_err(|e| e.to_string())?;
    fs::write(dir.join("main.lua"), MAIN_TEMPLATE).map_err(|e| e.to_string())?;
    fs::write(dir.join("scripts/spinner.lua"), SCRIPT_TEMPLATE).map_err(|e| e.to_string())?;
    let scene = Scene {
        objects: vec![
            SceneNode {
                name: "ground".into(),
                mesh: "cube".into(),
                texture: "grid".into(),
                pos: [0.0, -0.5, 0.0],
                scale: [20.0, 1.0, 20.0],
                color: [0.55, 0.75, 0.45, 1.0],
                tile: 20.0,
                body: Some(BodyDesc::default()),
                ..Default::default()
            },
            SceneNode {
                name: "player".into(),
                mesh: "cube".into(),
                pos: [0.0, 0.5, 0.0],
                color: [1.0, 0.55, 0.25, 1.0],
                ..Default::default()
            },
            SceneNode {
                name: "spinner".into(),
                mesh: "cone".into(),
                pos: [3.0, 0.75, -2.0],
                scale: [1.0, 1.5, 1.0],
                color: [0.35, 0.6, 1.0, 1.0],
                script: "scripts/spinner.lua".into(),
                ..Default::default()
            },
            SceneNode {
                name: "lamp".into(),
                mesh: "sphere".into(),
                pos: [-3.0, 1.5, -1.0],
                scale: [0.3; 3],
                color: [1.0, 0.85, 0.5, 1.0],
                unlit: true,
                light: Some(LightDesc::default()),
                ..Default::default()
            },
        ],
    };
    save_scene(dir, &scene).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod save_safety_tests {
    use super::*;

    #[test]
    fn saving_over_an_unreadable_file_keeps_a_copy() {
        let dir = std::env::temp_dir().join(format!("gs_savesafe_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let broken_scene = "{ \"objects\": [ {\"name\": \"hero\",, } ] }";
        let broken_cfg = "{ \"start_scene\": \"main\", oops }";
        fs::write(dir.join("scene.json"), broken_scene).unwrap();
        fs::write(dir.join("game.json"), broken_cfg).unwrap();
        save_scene(&dir, &Scene::default()).unwrap();
        save_config(&dir, &GameConfig::default()).unwrap();
        assert_eq!(fs::read_to_string(dir.join("scene.json.broken")).unwrap(), broken_scene);
        assert_eq!(fs::read_to_string(dir.join("game.json.broken")).unwrap(), broken_cfg);
        // A readable file is just overwritten, no copy.
        save_scene(&dir, &Scene::default()).unwrap();
        assert_eq!(fs::read_to_string(dir.join("scene.json.broken")).unwrap(), broken_scene);
        let _ = fs::remove_dir_all(&dir);
    }
}
