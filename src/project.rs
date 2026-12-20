//! Project folder layout: `game.json` (settings), `scene.json` (the first scene, called "main"),
//! `scenes/<name>.json` (more scenes), `main.lua`, `scripts/`, `assets/`.

use crate::world::{BodyDesc, CameraDesc, Env, LightDesc, PixelFx};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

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
    fs::write(dir.join("game.json"), serde_json::to_string_pretty(cfg).unwrap())
}

/// Name of the first scene, stored in `scene.json` (every other scene lives in `scenes/`).
pub const MAIN_SCENE: &str = "main";

/// File of a scene, relative to the project: "main" is `scene.json`, others `scenes/<name>.json`.
pub fn scene_rel(name: &str) -> String {
    if name == MAIN_SCENE || name.is_empty() {
        "scene.json".into()
    } else {
        format!("scenes/{name}.json")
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
    fs::write(path, serde_json::to_string_pretty(scene).unwrap())
}

pub fn is_project(dir: &Path) -> bool {
    dir.join("game.json").exists() || dir.join("main.lua").exists()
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
