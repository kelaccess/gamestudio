//! Engine lifecycle: open a project, play/pause/stop, run Lua each frame, step physics,
//! and restart automatically when project files change on disk.

use crate::project::{self, GameConfig, Scene, SceneNode};
use crate::script;
use crate::state::{Shared, SharedRc};
use crate::world::{Handle, Object};
use glam::Vec3;
use mlua::Lua;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunState {
    /// Scene is shown for editing; no Lua runs.
    Editing,
    Playing,
    Paused,
    /// A Lua error stopped the game; fix the file and it restarts.
    Error,
}

#[derive(Clone, Debug)]
pub struct ScriptError {
    pub file: String,
    pub line: usize,
    pub msg: String,
}

#[derive(Default, Clone, Copy)]
pub struct Timings {
    pub script_ms: f32,
    pub physics_ms: f32,
}

pub struct Engine {
    pub shared: SharedRc,
    lua: Option<Lua>,
    pub state: RunState,
    pub root: PathBuf,
    pub config: GameConfig,
    /// The scene open in the editor (edits go here before saving); Play starts from it.
    pub scene: Scene,
    /// Name of `scene` ("main" = scene.json, others in scenes/).
    pub scene_name: String,
    /// Set by "Play from start scene": the scene the current run started in, if not `scene`.
    play_scene: Option<String>,
    pub scene_dirty: bool,
    pub error: Option<ScriptError>,
    watch: HashMap<PathBuf, SystemTime>,
    last_watch: Instant,
    pub timings: Timings,
    pub step_once: bool,
    pub auto_restart: bool,
}

const WATCH_EXTS: &[&str] = &["lua", "json", "obj", "gltf", "glb", "png", "jpg", "jpeg", "wav", "ogg"];

fn scan(dir: &Path, out: &mut HashMap<PathBuf, SystemTime>, depth: u32) {
    if depth > 6 || out.len() > 4000 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "target" {
            continue;
        }
        if p.is_dir() {
            scan(&p, out, depth + 1);
        } else if WATCH_EXTS.contains(&crate::assets::ext_of(&name).as_str()) {
            if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                out.insert(p, m);
            }
        }
    }
}

pub fn node_to_object(n: &SceneNode) -> Object {
    Object {
        name: n.name.clone(),
        tag: n.tag.clone(),
        mesh_src: n.mesh.clone(),
        texture_src: n.texture.clone(),
        pos: Vec3::from(n.pos),
        rot: Vec3::from(n.rot),
        scale: Vec3::from(n.scale),
        color: n.color,
        visible: n.visible,
        unlit: n.unlit,
        emissive: n.emissive,
        tile: n.tile,
        light: n.light.clone(),
        camera: n.camera.clone(),
        body: n.body.clone(),
        script: n.script.clone(),
        script_vars: n.script_vars.clone(),
        from_scene: true,
        ..Default::default()
    }
}

impl Engine {
    pub fn new(root: PathBuf) -> Self {
        let shared = Rc::new(RefCell::new(Shared::new(root.clone())));
        let mut e = Self {
            shared,
            lua: None,
            state: RunState::Editing,
            root: root.clone(),
            config: GameConfig::default(),
            scene: Scene::default(),
            scene_name: project::MAIN_SCENE.into(),
            play_scene: None,
            scene_dirty: false,
            error: None,
            watch: HashMap::new(),
            last_watch: Instant::now(),
            timings: Timings::default(),
            step_once: false,
            auto_restart: true,
        };
        e.open(root);
        e
    }

    pub fn open(&mut self, root: PathBuf) {
        self.lua = None;
        self.root = root.clone();
        self.config = project::load_config(&root);
        self.scene_name = if project::scene_exists(&root, &self.config.start_scene) { self.config.start_scene.clone() } else { project::MAIN_SCENE.into() };
        self.play_scene = None;
        self.scene = match project::load_scene_named(&root, &self.scene_name) {
            Ok(s) => s,
            Err(e) => {
                self.shared.borrow_mut().console.error(e);
                Scene::default()
            }
        };
        self.scene_dirty = false;
        self.error = None;
        {
            let mut st = self.shared.borrow_mut();
            st.root = root.clone();
            st.audio.stop_all();
        }
        self.build_world(false);
        self.state = RunState::Editing;
        self.rescan();
        self.shared.borrow_mut().console.info(format!("opened project '{}' ({})", self.config.name, root.display()));
    }

    /// Opens another scene in the editor (the caller saves unsaved changes first).
    pub fn open_scene(&mut self, name: &str) -> Result<(), String> {
        let scene = project::load_scene_named(&self.root, name)?;
        if self.is_running() {
            self.stop();
        }
        self.scene = scene;
        self.scene_name = name.to_string();
        self.scene_dirty = false;
        self.build_world(false);
        self.shared.borrow_mut().console.info(format!("opened scene '{name}'"));
        Ok(())
    }

    /// Rebuilds the world from `self.scene` (or the "Play from start scene" scene). With `physics`, bodies are created too.
    fn build_world(&mut self, physics: bool) {
        let (scene, name) = match self.play_scene.clone().filter(|n| physics && *n != self.scene_name) {
            Some(n) => match project::load_scene_named(&self.root, &n) {
                Ok(s) => (s, n),
                Err(e) => {
                    self.shared.borrow_mut().console.error(e);
                    (self.scene.clone(), self.scene_name.clone())
                }
            },
            None => (self.scene.clone(), self.scene_name.clone()),
        };
        let mut st = self.shared.borrow_mut();
        let st = &mut *st;
        st.world.clear();
        st.physics = crate::physics::Physics::new();
        st.physics.set_gravity(self.config.env.gravity);
        st.assets.reset(self.root.clone());
        st.world.env = self.config.env.clone();
        st.world.fx = self.config.fx.clone();
        if st.world.fx.palette != "none" && st.world.fx.palette_colors.is_empty() {
            st.world.fx.palette_colors = crate::palette::named(&st.world.fx.palette).unwrap_or_default();
        }
        st.hud.clear();
        st.pending_scripts.clear();
        st.time = 0.0;
        st.frame = 0;
        st.overlaps.clear();
        st.entered.clear();
        st.left.clear();
        st.scene_request = None;
        st.scene_name = name;
        spawn_scene(st, &scene, physics);
        if physics {
            st.world.apply_active_camera();
        } else {
            st.pending_scripts.clear();
        }
    }

    /// `go(name)` from Lua: removes every object not marked `keep`, loads the scene, calls `on_scene(name)`.
    /// Lua globals (score, lives ...) stay.
    fn switch_scene(&mut self, lua: &Lua, name: &str) -> mlua::Result<()> {
        let scene = if name == self.scene_name { self.scene.clone() } else { project::load_scene_named(&self.root, name).map_err(mlua::Error::runtime)? };
        {
            let mut st = self.shared.borrow_mut();
            let st = &mut *st;
            // kept objects let go of parents that are about to vanish (keeping where they are)
            let kept: Vec<_> = st.world.iter().filter(|(_, o)| o.keep).map(|(h, _)| h).collect();
            for h in kept {
                let parent = st.world.get(h).and_then(|o| o.parent);
                if let Some(p) = parent.filter(|p| !st.world.get(*p).is_some_and(|o| o.keep)) {
                    let _ = p;
                    let (s, r, t) = st.world.world_matrix(h).to_scale_rotation_translation();
                    let o = st.world.get_mut(h).unwrap();
                    o.parent = None;
                    o.pos = t;
                    o.scale = s;
                    o.rot = crate::world::quat_to_euler(r);
                    o.dirty = true;
                }
            }
            let gone: Vec<_> = st.world.iter().filter(|(_, o)| !o.keep).map(|(h, _)| h).collect();
            for h in gone {
                st.destroy(h);
            }
            st.pending_scripts.clear();
            st.overlaps.clear();
            st.entered.clear();
            st.left.clear();
            st.scene_name = name.to_string();
            spawn_scene(st, &scene, true);
            st.console.info(format!("scene '{name}'"));
        }
        script::attach_pending(lua)?;
        call_global(lua, "on_scene", name.to_string())?;
        script::attach_pending(lua)
    }

    /// Captures editor-placed objects from the live world into a scene description.
    pub fn snapshot_scene(&self) -> Scene {
        let st = self.shared.borrow();
        let mut objects = Vec::new();
        for (_, o) in st.world.iter() {
            if !o.from_scene {
                continue;
            }
            objects.push(SceneNode {
                name: o.name.clone(),
                tag: o.tag.clone(),
                mesh: o.mesh_src.clone(),
                texture: o.texture_src.clone(),
                pos: o.pos.into(),
                rot: o.rot.into(),
                scale: o.scale.into(),
                color: o.color,
                visible: o.visible,
                unlit: o.unlit,
                emissive: o.emissive,
                tile: o.tile,
                script: o.script.clone(),
                script_vars: o.script_vars.clone(),
                parent: o.parent.and_then(|p| st.world.get(p)).map(|p| p.name.clone()),
                body: o.body.clone(),
                light: o.light.clone(),
                camera: o.camera.clone(),
            });
        }
        Scene { objects }
    }

    /// Collects `root_h` and all its descendants as prefab nodes, with the root at `parent = None` and `pos = [0, 0, 0]`.
    pub fn extract_prefab(&self, root_h: Handle) -> Vec<project::SceneNode> {
        let st = self.shared.borrow();
        if !st.world.alive(root_h) {
            return Vec::new();
        }
        let mut order = Vec::new();
        let mut queue = vec![root_h];
        while let Some(h) = queue.first().copied() {
            queue.remove(0);
            order.push(h);
            for child in st.world.children(h) {
                if !order.contains(&child) && !queue.contains(&child) {
                    queue.push(child);
                }
            }
        }
        let mut out = Vec::with_capacity(order.len());
        for (i, h) in order.into_iter().enumerate() {
            let Some(o) = st.world.get(h) else { continue };
            let is_root = i == 0;
            out.push(SceneNode {
                name: o.name.clone(),
                tag: o.tag.clone(),
                mesh: o.mesh_src.clone(),
                texture: o.texture_src.clone(),
                pos: if is_root { [0.0, 0.0, 0.0] } else { o.pos.into() },
                rot: o.rot.into(),
                scale: o.scale.into(),
                color: o.color,
                visible: o.visible,
                unlit: o.unlit,
                emissive: o.emissive,
                tile: o.tile,
                script: o.script.clone(),
                script_vars: o.script_vars.clone(),
                parent: if is_root { None } else { o.parent.and_then(|p| st.world.get(p)).map(|p| p.name.clone()) },
                body: o.body.clone(),
                light: o.light.clone(),
                camera: o.camera.clone(),
            });
        }
        out
    }

    /// Loads `prefabs/<name>.json` and spawns it into the world at `pos`.
    pub fn instantiate_prefab(&mut self, name: &str, pos: glam::Vec3, physics: bool) -> Result<Handle, String> {
        let mut nodes = project::load_prefab(&self.root, name)?;
        if nodes.is_empty() {
            return Err(format!("prefab '{name}' is empty"));
        }
        let root_idx = nodes.iter().position(|n| n.parent.is_none()).unwrap_or(0);
        nodes[root_idx].pos = pos.into();
        let mut st = self.shared.borrow_mut();
        spawn_prefab_nodes(&mut st, &nodes, physics, !physics)
    }

    /// Replaces the editor world with `scene` (used by editor undo/redo). Keeps env and fx.
    pub fn apply_scene(&mut self, scene: Scene) {
        let (env, fx) = {
            let st = self.shared.borrow();
            (st.world.env.clone(), st.world.fx.clone())
        };
        self.scene = scene;
        self.build_world(false);
        let mut st = self.shared.borrow_mut();
        st.world.env = env;
        st.world.fx = fx;
    }

    pub fn save(&mut self) -> Result<(), String> {
        if self.state == RunState::Editing {
            self.scene = self.snapshot_scene();
        }
        project::save_scene_named(&self.root, &self.scene_name, &self.scene).map_err(|e| e.to_string())?;
        project::save_config(&self.root, &self.config).map_err(|e| e.to_string())?;
        self.scene_dirty = false;
        self.rescan();
        self.shared.borrow_mut().console.info(format!("saved {} and game.json", project::scene_rel(&self.scene_name)));
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state, RunState::Playing | RunState::Paused | RunState::Error)
    }

    /// Plays from the project's start scene instead of the one open in the editor.
    pub fn play_from_start(&mut self) {
        if self.state == RunState::Editing {
            self.scene = self.snapshot_scene();
        }
        self.play_scene = Some(self.config.start_scene.clone()).filter(|n| project::scene_exists(&self.root, n));
        self.start();
    }

    pub fn play(&mut self) {
        match self.state {
            RunState::Paused => {
                self.state = RunState::Playing;
                return;
            }
            RunState::Playing => return,
            RunState::Editing => self.scene = self.snapshot_scene(),
            RunState::Error => {}
        }
        self.start();
    }

    pub fn pause(&mut self) {
        if self.state == RunState::Playing {
            self.state = RunState::Paused;
        } else if self.state == RunState::Paused {
            self.state = RunState::Playing;
        }
    }

    pub fn stop(&mut self) {
        if self.state == RunState::Editing {
            return;
        }
        self.lua = None;
        self.play_scene = None;
        self.shared.borrow_mut().audio.stop_all();
        self.shared.borrow_mut().input.want_lock = false;
        self.build_world(false);
        self.state = RunState::Editing;
        self.error = None;
    }

    pub fn restart(&mut self) {
        if self.state == RunState::Editing {
            self.scene = self.snapshot_scene();
            self.play_scene = None;
        }
        self.start();
    }

    fn start(&mut self) {
        self.lua = None;
        self.error = None;
        // Re-read the config so edits to game.json apply.
        let cfg = project::load_config(&self.root);
        self.config.main = cfg.main;
        self.shared.borrow_mut().audio.stop_all();
        self.shared.borrow_mut().input.want_lock = false;
        self.shared.borrow_mut().hud_font = 0;
        self.build_world(true);
        self.state = RunState::Playing;
        let lua = match script::new_lua(self.shared.clone(), &self.root) {
            Ok(l) => l,
            Err(e) => return self.fail(e),
        };
        let main_path = self.root.join(&self.config.main);
        let src = match std::fs::read_to_string(&main_path) {
            Ok(s) => s,
            Err(e) => {
                self.shared.borrow_mut().console.warn(format!("no {} ({e}); running scene only", self.config.main));
                String::new()
            }
        };
        script::arm_watchdog(&lua);
        let r = lua
            .load(src)
            .set_name(format!("@{}", self.config.main))
            .exec()
            .and_then(|_| script::attach_pending(&lua))
            .and_then(|_| call_global(&lua, "init", ()))
            .and_then(|_| script::attach_pending(&lua))
            .and_then(|_| {
                let name = self.shared.borrow().scene_name.clone();
                call_global(&lua, "on_scene", name)
            })
            .and_then(|_| script::attach_pending(&lua));
        self.lua = Some(lua);
        if let Err(e) = r {
            self.fail(e);
        } else {
            self.shared.borrow_mut().console.info("game started");
        }
    }

    fn fail(&mut self, e: mlua::Error) {
        let msg = match &e {
            mlua::Error::CallbackError { traceback, cause } => format!("{cause}\n{traceback}"),
            other => other.to_string(),
        };
        let (file, line) = script::error_location(&msg).unwrap_or_default();
        self.shared.borrow_mut().console.error(msg.clone());
        self.error = Some(ScriptError { file, line, msg });
        self.state = RunState::Error;
        self.shared.borrow_mut().input.want_lock = false;
    }

    /// One frame of game logic. `dt` is in seconds.
    pub fn update(&mut self, dt: f32) {
        let dt = dt.min(0.1);
        let run = self.state == RunState::Playing || (self.state == RunState::Paused && self.step_once);
        self.step_once = false;
        if run {
            if let Some(lua) = self.lua.take() {
                let t0 = Instant::now();
                script::arm_watchdog(&lua);
                {
                    let mut st = self.shared.borrow_mut();
                    st.time += dt as f64;
                    st.frame += 1;
                }
                let r = call_global(&lua, "update", dt)
                    .and_then(|_| script::attach_pending(&lua))
                    .and_then(|_| script::call_objects(&lua, "update", Some(dt)))
                    .and_then(|_| script::attach_pending(&lua));
                self.timings.script_ms = t0.elapsed().as_secs_f32() * 1000.0;
                if let Err(e) = r {
                    self.lua = Some(lua);
                    self.fail(e);
                    return;
                }
                let t1 = Instant::now();
                {
                    let mut st = self.shared.borrow_mut();
                    st.sync_to_physics();
                    st.physics.step(dt);
                    st.sync_from_physics();
                    st.update_triggers();
                }
                self.timings.physics_ms = t1.elapsed().as_secs_f32() * 1000.0;
                // trigger callbacks, then a scene switch requested with go()
                let mut r = script::call_triggers(&lua);
                let req = self.shared.borrow_mut().scene_request.take();
                if let (Ok(()), Some(name)) = (&r, req) {
                    r = self.switch_scene(&lua, &name);
                }
                self.shared.borrow_mut().world.apply_active_camera();
                self.lua = Some(lua);
                if let Err(e) = r {
                    self.fail(e);
                    return;
                }
            }
        }
        // HUD is redrawn every frame (also while paused).
        self.shared.borrow_mut().hud.clear();
        if self.is_running() && self.state != RunState::Error {
            if let Some(lua) = self.lua.take() {
                script::arm_watchdog(&lua);
                let r = call_global(&lua, "draw", ()).and_then(|_| script::call_objects(&lua, "draw", None));
                self.lua = Some(lua);
                if let Err(e) = r {
                    self.fail(e);
                }
            }
        }
        if self.state == RunState::Error {
            if let Some(e) = &self.error {
                use crate::hud::HudCmd;
                let mut st = self.shared.borrow_mut();
                let (w, h) = (st.screen.x, st.screen.y);
                let size = (h / 26.0).clamp(7.0, 22.0).round();
                let first: Vec<&str> = e.msg.lines().take(4).collect();
                let bh = size * (first.len() as f32 + 3.2);
                let r = egui::Rect::from_min_size(egui::pos2(4.0, h - bh - 4.0), egui::vec2(w - 8.0, bh));
                st.hud.push(HudCmd::Rect { r, color: egui::Color32::from_rgba_unmultiplied(40, 6, 12, 235), fill: true });
                st.hud.push(HudCmd::Rect { r, color: egui::Color32::from_rgb(255, 0, 77), fill: false });
                let mut y = r.top() + size * 0.4;
                st.hud.push(HudCmd::Text { pos: egui::pos2(r.left() + 6.0, y), text: "SCRIPT ERROR - fix the file and save, it restarts by itself (F5 to retry)".into(), size, color: egui::Color32::from_rgb(255, 119, 168), align: egui::Align2::LEFT_TOP, shadow: true, font: 0 });
                y += size * 1.5;
                for l in first {
                    let l: String = l.chars().take(((w - 20.0) / (size * 0.6)) as usize).collect();
                    st.hud.push(HudCmd::Text { pos: egui::pos2(r.left() + 6.0, y), text: l.replace('\t', "  "), size, color: egui::Color32::WHITE, align: egui::Align2::LEFT_TOP, shadow: true, font: 0 });
                    y += size * 1.05;
                }
            }
        }
        let quit_restart = {
            let mut st = self.shared.borrow_mut();
            let r = st.restart_requested;
            st.restart_requested = false;
            r
        };
        if quit_restart {
            self.start();
        }
    }

    pub fn lua_memory(&self) -> usize {
        self.lua.as_ref().map(|l| l.used_memory()).unwrap_or(0)
    }

    /// Refreshes the cached copy of a model file the editor just re-saved (mesh and its texture).
    pub fn reload_model_assets(&mut self, path: &Path) {
        self.shared.borrow_mut().assets.reload_file(path);
    }

    pub fn rescan(&mut self) {
        self.watch.clear();
        scan(&self.root, &mut self.watch, 0);
    }

    /// Polls the project folder; returns true if something changed (and restarts if running).
    pub fn poll_files(&mut self) -> bool {
        if self.last_watch.elapsed().as_secs_f32() < 0.4 {
            return false;
        }
        self.last_watch = Instant::now();
        let mut now = HashMap::new();
        scan(&self.root, &mut now, 0);
        if now == self.watch {
            return false;
        }
        let changed: Vec<String> = now
            .iter()
            .filter(|(p, t)| self.watch.get(*p) != Some(*t))
            .map(|(p, _)| p.strip_prefix(&self.root).unwrap_or(p).display().to_string())
            .collect();
        self.watch = now;
        if changed.is_empty() {
            return true;
        }
        if self.auto_restart && self.is_running() {
            self.shared.borrow_mut().console.info(format!("changed: {} - restarting", changed.join(", ")));
            let rel = project::scene_rel(&self.scene_name);
            if changed.iter().any(|c| *c == rel) {
                if let Ok(s) = project::load_scene_named(&self.root, &self.scene_name) {
                    self.scene = s;
                }
            }
            self.start();
        } else if self.state == RunState::Editing && changed.iter().any(|c| *c == project::scene_rel(&self.scene_name)) && !self.scene_dirty {
            if let Ok(s) = project::load_scene_named(&self.root, &self.scene_name) {
                self.scene = s;
                self.build_world(false);
            }
        }
        true
    }

    /// Runs a snippet of Lua in the running game (used by the console).
    pub fn eval(&mut self, code: &str) {
        let Some(lua) = self.lua.take() else {
            self.shared.borrow_mut().console.warn("start the game to run Lua");
            return;
        };
        script::arm_watchdog(&lua);
        let r = lua.load(code).set_name("=console").exec().and_then(|_| script::attach_pending(&lua));
        self.lua = Some(lua);
        if let Err(e) = r {
            self.shared.borrow_mut().console.error(e.to_string());
        }
    }
}

/// Spawns prefab nodes into an existing world with unique names and remapped internal parents.
pub(crate) fn spawn_prefab_nodes(st: &mut Shared, nodes: &[SceneNode], physics: bool, from_scene: bool) -> Result<Handle, String> {
    if nodes.is_empty() {
        return Err("prefab is empty".into());
    }
    let root_idx = nodes.iter().position(|n| n.parent.is_none()).unwrap_or(0);
    let mut handles = Vec::with_capacity(nodes.len());
    let mut name_map: HashMap<String, Handle> = HashMap::new();
    for n in nodes {
        let mut obj = node_to_object(n);
        obj.from_scene = from_scene;
        obj.name = st.world.unique_name(if n.name.is_empty() { "object" } else { &n.name });
        let h = st.spawn(obj, false);
        name_map.entry(n.name.clone()).or_insert(h);
        handles.push(h);
    }
    for (n, &h) in nodes.iter().zip(&handles) {
        if let Some(pname) = &n.parent {
            if let Some(&ph) = name_map.get(pname).filter(|&&ph| !st.world.would_cycle(h, ph)) {
                if let Some(o) = st.world.get_mut(h) {
                    o.parent = Some(ph);
                }
            }
        }
    }
    if physics {
        for &h in &handles {
            st.create_body(h);
        }
    }
    Ok(handles[root_idx])
}

/// Spawns the objects of a scene (parents resolved by name among them), with bodies if `physics`.
fn spawn_scene(st: &mut Shared, scene: &Scene, physics: bool) {
    let mut handles = Vec::new();
    for n in &scene.objects {
        handles.push(st.spawn(node_to_object(n), false));
    }
    for (n, h) in scene.objects.iter().zip(&handles) {
        if let Some(pname) = &n.parent {
            // Links that would close a loop (broken file) are dropped so the objects stay reachable.
            let p = scene.objects.iter().position(|o| o.name == *pname).map(|i| handles[i]).filter(|&p| !st.world.would_cycle(*h, p));
            if let Some(o) = st.world.get_mut(*h) {
                o.parent = p;
            }
        }
    }
    if physics {
        for h in &handles {
            st.create_body(*h);
        }
    }
}

fn call_global<A: mlua::IntoLuaMulti>(lua: &Lua, name: &str, args: A) -> mlua::Result<()> {
    // on_scene() or onScene()
    match script::get_fn(&lua.globals(), name)? {
        Some(f) => f.call::<()>(args),
        None => Ok(()),
    }
}

