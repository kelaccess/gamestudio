//! The GameStudio IDE. Optional: F1 hides it and the game runs full-window.
//! Keyboard first: every command is in `actions::ACTIONS` with a shortcut, menus open with
//! Alt+letter, Ctrl+P searches everything, Ctrl+1..6 jump between panels.

pub mod actions;
mod code;
pub mod export;
mod history;
mod lua_assist;
mod manual;
mod dialogs;
mod dispatch;
mod layout;
mod menu;
pub mod modeler;
mod palette;
mod panels;
pub mod projects;
mod scene_view;
pub mod style;
pub mod synth_panel;
mod usage;

use crate::engine::{Engine, RunState};
use crate::project::Scene;
use crate::world::{Handle, Object, Style};
use actions::{Action, Choice, Scope, ACTIONS};
use egui::{Color32, Rect};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Instant;
use style::*;

pub use scene_view::SceneView;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel {
    Viewport,
    Code,
    Hierarchy,
    Inspector,
    Assets,
    Console,
    Synth,
    Modeler,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Layout {
    Docked,
    Overlay,
}

/// The retro look shows one full screen at a time, like PICO-8's editor tabs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Scene,
    Code,
    Synth,
    Modeler,
    Console,
}

impl Screen {
    fn of(p: Panel) -> Screen {
        match p {
            Panel::Viewport | Panel::Hierarchy | Panel::Inspector => Screen::Scene,
            Panel::Code | Panel::Assets => Screen::Code,
            Panel::Synth => Screen::Synth,
            Panel::Modeler => Screen::Modeler,
            Panel::Console => Screen::Console,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub ui_scale: f32,
    pub code_size: f32,
    pub smooth_caret: bool,
    pub auto_restart: bool,
    pub layout: Layout,
    /// PICO-8 style editor look (pixel font, 16 colours, one screen at a time).
    pub pico: bool,
    /// Colour scheme name ("" = auto: PICO-8 for the retro look, Clean dark for the clean look).
    pub scheme: String,
    /// Short PICO-8 style intro when the editor starts.
    pub boot_screen: bool,
    /// Editor font name ("" = auto: PICO-8 for the retro look, System for clean).
    pub font: String,
    /// Code cursor: "line", "block" or "underline".
    pub cursor: String,
    /// Show every render dial in the inspector (otherwise just preset, pixel size and palette).
    pub advanced_look: bool,
    pub recent: Vec<String>,
    /// Folder whose projects the project viewer lists (default ~/GameStudio).
    pub projects_dir: String,
    /// Global 3D mouse look/orbit/pan sensitivity multiplier.
    #[serde(default = "default_look_sensitivity")]
    pub look_sensitivity: f32,
    /// Scene polygon counter overlay in the scene viewport.
    #[serde(default = "default_true")]
    pub show_poly_counter: bool,
    /// Last position and size `[x, y, w, h]` of the Manual window.
    #[serde(default)]
    pub manual_rect: Option<[f32; 4]>,
    /// Last position and size `[x, y, w, h]` of the Lua API window.
    #[serde(default)]
    pub api_rect: Option<[f32; 4]>,
    /// 3D Modeler: Tools panel moved into a left-panel tab plus a toolbar row.
    #[serde(default)]
    pub modeler_tools_left: bool,
    /// Project files: hide files nothing in the project uses.
    #[serde(default = "default_true")]
    pub hide_unused: bool,
    /// Project files pinned to the top of the list, per project folder.
    #[serde(default)]
    pub pins: std::collections::BTreeMap<String, Vec<String>>,
}

fn default_true() -> bool {
    true
}

fn default_look_sensitivity() -> f32 {
    1.0
}

impl Default for Prefs {
    fn default() -> Self {
        Self { ui_scale: 1.0, code_size: 15.0, smooth_caret: true, auto_restart: true, layout: Layout::Docked, pico: true, scheme: String::new(), boot_screen: true, font: String::new(), cursor: "line".into(), advanced_look: false, recent: Vec::new(), projects_dir: projects::default_projects_dir(), look_sensitivity: 1.0, show_poly_counter: true, manual_rect: None, api_rect: None, modeler_tools_left: false, hide_unused: true, pins: Default::default() }
    }
}

/// The most recently opened project that still exists (from the editor prefs).
pub fn last_project() -> Option<PathBuf> {
    Prefs::load().recent.iter().map(PathBuf::from).find(|p| crate::project::is_project(p))
}

/// Show the project viewer on the first frame (set by main.rs when started without a project).
pub static START_WITH_PROJECTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Automated test runs (`--shot`) must not touch the user's editor.json.
pub static NO_PREFS_SAVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn prefs_path() -> Option<PathBuf> {
    if NO_PREFS_SAVE.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/gamestudio/editor.json"))
}

impl Prefs {
    pub fn load() -> Self {
        prefs_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if NO_PREFS_SAVE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        if let Some(p) = prefs_path() {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let _ = std::fs::write(p, serde_json::to_string_pretty(self).unwrap());
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub frame_ms: f32,
    pub cpu_ms: f32,
    pub script_ms: f32,
    pub physics_ms: f32,
    pub render_ms: f32,
    pub ui_ms: f32,
}

#[derive(Default)]
pub struct Profiler {
    pub samples: VecDeque<Sample>,
    pub fps: f32,
}

impl Profiler {
    pub fn push(&mut self, s: Sample) {
        self.samples.push_back(s);
        if self.samples.len() > 300 {
            self.samples.pop_front();
        }
    }
}

#[derive(Clone, Debug)]
enum Pending {
    Quit,
    Open(PathBuf),
}

pub struct Editor {
    pub visible: bool,
    pub detached: bool,
    pub focus: Panel,
    pub game_focus: bool,
    pub show_profiler: bool,
    show_api: bool,
    show_shortcuts: bool,
    show_about: bool,
    show_prefs: bool,
    /// Bumped on every open so the Preferences window re-centres (new egui window id).
    prefs_opens: u32,
    pub selected: Option<Handle>,
    pub view: SceneView,
    code: code::CodeEditor,
    menubar: menu::MenuBar,
    palette: palette::CommandPalette,
    dialog: Option<dialogs::PathDialog>,
    pending: Option<Pending>,
    pub prefs: Prefs,
    undo: Vec<Scene>,
    redo: Vec<Scene>,
    last: Option<Scene>,
    touched: bool,
    console_input: String,
    history: Vec<String>,
    hist_pos: Option<usize>,
    console_focus_req: bool,
    inspector_focus_req: bool,
    rename: Option<(Handle, String, bool)>,
    hier_filter: String,
    hier_drag: Option<Handle>,
    hier_rows: Vec<Handle>,
    files: Vec<String>,
    /// Files nothing in the project refers to (hidden while `prefs.hide_unused`).
    unused_files: std::collections::BTreeSet<String>,
    files_time: Option<Instant>,
    asset_sel: usize,
    asset_filter: String,
    api_filter: String,
    center_code: bool,
    center_synth: bool,
    center_modeler: bool,
    /// Where the game image goes this frame (points). None = full window / separate window.
    pub viewport: Option<Rect>,
    pub game_tex: egui::TextureId,
    pub quit: bool,
    pub fullscreen_toggle: bool,
    /// Project viewer (File > Projects, and at startup without a project argument).
    pub projects: projects::ProjectsView,
    synth_designer: synth_panel::SynthDesigner,
    modeler: modeler::Modeler,
    manual: manual::Manual,
    show_files: bool,
    /// Set when the app should write the project thumbnail this frame (taken by app.rs).
    pub thumb_request: bool,
    /// Frames until the automatic thumbnail after opening a project (0 = none pending).
    thumb_countdown: u32,
    applied_scale: f32,
    applied_pico: Option<bool>,
    applied_scheme: Option<usize>,
    applied_font: Option<usize>,
    toast: Option<(String, Instant, Color32)>,
    last_state: RunState,
    /// Boot screen: start time and how many jingle notes have played.
    boot: Option<(Instant, usize)>,
}

impl Editor {
    pub fn new(game_tex: egui::TextureId, visible: bool) -> Self {
        let prefs = Prefs::load();
        let boot = (visible && prefs.boot_screen && !NO_PREFS_SAVE.load(std::sync::atomic::Ordering::Relaxed)).then(|| (Instant::now(), 0));
        let mut code = code::CodeEditor::new();
        code.font_size = prefs.code_size;
        code.smooth_caret = prefs.smooth_caret;
        Self {
            visible,
            detached: false,
            projects: Default::default(),
            synth_designer: Default::default(),
            modeler: Default::default(),
            manual: Default::default(),
            show_files: true,
            thumb_request: false,
            thumb_countdown: 0,
            focus: Panel::Viewport,
            game_focus: !visible,
            show_profiler: false,
            show_api: false,
            show_shortcuts: false,
            show_about: false,
            show_prefs: false,
            prefs_opens: 0,
            selected: None,
            view: SceneView::new(),
            code,
            menubar: Default::default(),
            palette: Default::default(),
            dialog: None,
            pending: None,
            prefs,
            undo: Vec::new(),
            redo: Vec::new(),
            last: None,
            touched: false,
            console_input: String::new(),
            history: Vec::new(),
            hist_pos: None,
            console_focus_req: false,
            inspector_focus_req: false,
            rename: None,
            hier_filter: String::new(),
            hier_drag: None,
            hier_rows: Vec::new(),
            files: Vec::new(),
            unused_files: Default::default(),
            files_time: None,
            asset_sel: 0,
            asset_filter: String::new(),
            api_filter: String::new(),
            center_code: false,
            center_synth: false,
            center_modeler: false,
            viewport: None,
            game_tex,
            quit: false,
            fullscreen_toggle: false,
            applied_scale: 0.0,
            applied_pico: None,
            applied_scheme: None,
            applied_font: None,
            toast: None,
            last_state: RunState::Editing,
            boot,
        }
    }

    /// Re-applies fonts, colours and sizes when the look, scheme or zoom changed (or when forced).
    fn apply_style(&mut self, ctx: &egui::Context, force: bool) {
        let idx = style::scheme_index(&self.prefs.scheme, self.prefs.pico);
        let fi = style::font_index(&self.prefs.font, self.prefs.pico);
        if force
            || self.applied_scale != self.prefs.ui_scale
            || self.applied_pico != Some(self.prefs.pico)
            || self.applied_scheme != Some(idx)
            || self.applied_font != Some(fi)
        {
            style::apply(ctx, self.prefs.ui_scale, self.prefs.pico, idx, fi);
            self.code.clear_hl_cache();
            self.applied_scale = self.prefs.ui_scale;
            self.applied_pico = Some(self.prefs.pico);
            self.applied_scheme = Some(idx);
            self.applied_font = Some(fi);
        }
        self.code.cursor = code::CursorStyle::from_name(&self.prefs.cursor);
    }

    /// Opens another scene in the editor (unsaved changes must be saved by the caller).
    pub(super) fn switch_scene(&mut self, engine: &mut Engine, name: &str) {
        if let Err(e) = engine.open_scene(name) {
            self.toast(e, RED());
            return;
        }
        self.selected = None;
        self.undo.clear();
        self.redo.clear();
        self.last = None;
        self.refresh_files(engine, true);
        self.view.frame_scene(engine);
    }

    /// Applies a game look preset to the live world and the project settings.
    pub(super) fn set_look_preset(&mut self, engine: &mut Engine, id: &str) {
        let mut st = engine.shared.borrow_mut();
        if !st.world.apply_look_preset(id) {
            return;
        }
        let (env, fx) = (st.world.env.clone(), st.world.fx.clone());
        drop(st);
        let c = &mut engine.config;
        c.env.style = env.style;
        c.env.look = env.look;
        c.fx.pixel = fx.pixel;
        c.fx.jitter = fx.jitter;
        c.fx.affine = fx.affine;
        c.fx.dither = fx.dither;
        c.fx.levels = fx.levels;
        engine.scene_dirty = true;
        self.touched = true;
        let name = crate::world::LOOK_PRESETS.iter().find(|p| p.0 == id).map(|p| p.1).unwrap_or(id);
        self.toast(format!("game look: {name}"), ACCENT());
    }

    pub fn toast(&mut self, msg: impl Into<String>, col: Color32) {
        self.toast = Some((msg.into(), Instant::now(), col));
    }

    /// Called after a project is opened.
    pub fn on_project_opened(&mut self, engine: &Engine) {
        self.code.tabs.clear();
        // Start the designers fresh so nothing from the previous project is saved into this one.
        self.synth_designer = Default::default();
        self.modeler = Default::default();
        self.selected = None;
        self.undo.clear();
        self.redo.clear();
        self.last = None;
        self.files_time = None;
        self.thumb_countdown = 180;
        let p = engine.root.display().to_string();
        self.prefs.recent.retain(|r| *r != p);
        self.prefs.recent.insert(0, p);
        self.prefs.recent.truncate(12);
        self.prefs.save();
        let main = engine.config.main.clone();
        if engine.root.join(&main).exists() {
            let _ = self.code.open(&engine.root, &main);
            self.code.want_focus = false;
        }
        // Start the editor camera looking at the game's starting view area.
        self.view = SceneView::new();
        self.view.frame_scene(engine);
    }

    pub fn keyboard_to_game(&self, engine: &Engine) -> bool {
        !self.visible || (self.game_focus && engine.is_running())
    }

    // ------------------------------------------------------------------ undo

    fn commit_undo(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        if engine.state != RunState::Editing {
            self.last = None;
            return;
        }
        if self.last.is_none() {
            self.last = Some(engine.snapshot_scene());
            return;
        }
        let busy = ctx.input(|i| i.pointer.any_down()) || style::typing(ctx);
        if self.touched && !busy {
            self.touched = false;
            let snap = engine.snapshot_scene();
            if Some(&snap) != self.last.as_ref() {
                if let Some(prev) = self.last.replace(snap) {
                    self.undo.push(prev);
                    if self.undo.len() > 200 {
                        self.undo.remove(0);
                    }
                }
                self.redo.clear();
                engine.scene_dirty = true;
            }
        }
    }

    fn restore(&mut self, engine: &mut Engine, scene: Scene) {
        let sel_name = self.selected.and_then(|h| engine.shared.borrow().world.get(h).map(|o| o.name.clone()));
        engine.apply_scene(scene.clone());
        self.last = Some(scene);
        self.selected = sel_name.and_then(|n| engine.shared.borrow().world.find(&n));
        engine.scene_dirty = true;
    }

    fn undo(&mut self, engine: &mut Engine) {
        if engine.state != RunState::Editing {
            self.toast("undo works while editing (Shift+F5 stops the game)", YELLOW());
            return;
        }
        if let Some(prev) = self.undo.pop() {
            if let Some(cur) = self.last.take() {
                self.redo.push(cur);
            }
            self.restore(engine, prev);
            self.toast("undo", DIM());
        }
    }

    fn redo(&mut self, engine: &mut Engine) {
        if engine.state != RunState::Editing {
            return;
        }
        if let Some(next) = self.redo.pop() {
            if let Some(cur) = self.last.take() {
                self.undo.push(cur);
            }
            self.restore(engine, next);
            self.toast("redo", DIM());
        }
    }

    // ------------------------------------------------------------------ actions

    fn add_object(&mut self, engine: &mut Engine, kind: &str) {
        let pos = self.view.cam.pos + self.view.cam.forward() * 6.0;
        let pos = glam::Vec3::new((pos.x * 2.0).round() / 2.0, (pos.y.max(0.5) * 2.0).round() / 2.0, (pos.z * 2.0).round() / 2.0);
        let sh = engine.shared.clone();
        let mut st = sh.borrow_mut();
        let base = match kind {
            "light" => "light",
            "camera" => "camera",
            "empty" => "empty",
            "trigger" => "trigger",
            k => Path::new(k).file_stem().and_then(|s| s.to_str()).unwrap_or(k),
        };
        let mut o = Object { name: st.world.unique_name(base), pos, from_scene: true, ..Default::default() };
        match kind {
            "light" => {
                o.light = Some(Default::default());
                o.mesh_src = "sphere".into();
                o.scale = glam::Vec3::splat(0.25);
                o.unlit = true;
                o.color = [1.0, 0.85, 0.6, 1.0];
            }
            "camera" => {
                o.camera = Some(Default::default());
                o.visible = false;
                o.tag = "camera".into();
            }
            "empty" => {}
            "trigger" => {
                // invisible walk-through box: detects what enters it (on_enter / o:entered())
                o.mesh_src = "cube".into();
                o.scale = glam::Vec3::splat(2.0);
                o.visible = false;
                o.tag = "trigger".into();
                o.color = [1.0, 0.8, 0.2, 0.4];
                o.body = Some(crate::world::BodyDesc { sensor: true, ..Default::default() });
            }
            k => o.mesh_src = k.to_string(),
        }
        let running = engine.state != RunState::Editing;
        o.from_scene = !running;
        let h = st.spawn(o, false);
        st.pending_scripts.clear();
        drop(st);
        self.selected = Some(h);
        self.touched = true;
        self.toast(format!("added {base}"), GREEN());
    }

    fn save(&mut self, engine: &mut Engine, all: bool) {
        let mut saved = Vec::new();
        let code = if all { self.code.save_all(&engine.root).map(|n| (n > 0).then(|| format!("{n} files"))) } else { self.code.save_active(&engine.root) };
        match code {
            Ok(Some(p)) => saved.push(p),
            Ok(None) => {}
            Err(e) => {
                engine.shared.borrow_mut().console.error(e.clone());
                self.toast(e, RED());
                return;
            }
        }
        if engine.scene_dirty || all || engine.state == RunState::Editing {
            match engine.save() {
                Ok(()) => saved.push("scene".into()),
                Err(e) => self.toast(e, RED()),
            }
        }
        if !saved.is_empty() {
            self.thumb_request = true;
            self.toast(format!("saved {}", saved.join(", ")), GREEN());
        }
    }

    fn open_project(&mut self, engine: &mut Engine, path: PathBuf) {
        if self.code.any_dirty() || engine.scene_dirty {
            self.pending = Some(Pending::Open(path));
            return;
        }
        // Unsaved sound/model edits belong to the project being left.
        self.synth_designer.save_if_changed(engine);
        self.modeler.save_if_changed(engine);
        engine.open(path);
        self.on_project_opened(engine);
    }

    /// Project files changed on disk: reload clean code tabs and the file list.
    pub fn files_changed(&mut self, engine: &Engine) {
        self.code.reload_from_disk(&engine.root);
        self.files_time = None;
    }

    pub fn request_quit(&mut self, engine: &mut Engine) {
        // Designed sounds and models have no save prompt: keep their edits.
        self.synth_designer.save_if_changed(engine);
        self.modeler.save_if_changed(engine);
        if self.code.any_dirty() || engine.scene_dirty {
            self.pending = Some(Pending::Quit);
        } else {
            self.quit = true;
        }
    }

    fn set_focus(&mut self, ctx: &egui::Context, engine: &Engine, p: Panel) {
        self.focus = p;
        self.game_focus = false;
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        match p {
            Panel::Viewport => {
                self.center_code = false;
                if engine.is_running() {
                    self.game_focus = true;
                }
            }
            Panel::Code => {
                if self.code.tabs.is_empty() {
                    let main = engine.config.main.clone();
                    let _ = self.code.open(&engine.root, &main);
                }
                self.center_code = !self.code.tabs.is_empty();
                self.code.want_focus = true;
            }
            Panel::Console => self.console_focus_req = true,
            Panel::Inspector => self.inspector_focus_req = true,
            _ => {}
        }
    }

    pub fn refresh_files(&mut self, engine: &Engine, force: bool) {
        if !force && self.files_time.is_some_and(|t| t.elapsed().as_secs_f32() < 2.0) {
            return;
        }
        self.files_time = Some(Instant::now());
        let mut out = Vec::new();
        fn walk(root: &Path, dir: &Path, out: &mut Vec<String>, depth: u32) {
            if depth > 5 || out.len() > 3000 {
                return;
            }
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            let mut entries: Vec<_> = rd.flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for e in entries {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name == "target" {
                    continue;
                }
                let p = e.path();
                if p.is_dir() {
                    walk(root, &p, out, depth + 1);
                } else if let Ok(rel) = p.strip_prefix(root) {
                    out.push(rel.display().to_string());
                }
            }
        }
        walk(&engine.root, &engine.root, &mut out, 0);
        for f in &mut out {
            *f = f.replace('\\', "/");
        }
        let mut roots: Vec<String> = self.code.tabs.iter().map(|t| t.path.clone()).collect();
        roots.push(crate::project::scene_rel(&engine.scene_name));
        self.unused_files = usage::unused_files(&engine.root, &out, &roots);
        let stem = |f: &str| f.rsplit('/').next().unwrap_or(f).rsplit_once('.').map_or(f, |(a, _)| a).to_string();
        let in_dir = |dir: &str, ext: &[&str]| -> Vec<String> {
            out.iter().filter(|f| f.starts_with(dir) && ext.iter().any(|e| f.ends_with(e))).map(|f| stem(f)).collect()
        };
        let mut scenes = vec![crate::project::MAIN_SCENE.to_string()];
        scenes.extend(in_dir("scenes/", &[".json"]));
        let mut objects: Vec<String> = engine.shared.borrow().world.iter().map(|(_, o)| o.name.clone()).filter(|n| !n.is_empty()).collect();
        objects.sort();
        objects.dedup();
        lua_assist::set_project_names(lua_assist::ProjectNames {
            scenes,
            sounds: in_dir("sfx/", &[".json"]).into_iter().chain(out.iter().filter(|f| [".wav", ".ogg", ".mp3"].iter().any(|e| f.ends_with(e))).cloned()).collect(),
            prefabs: in_dir("prefabs/", &[".json"]),
            models: out.iter().filter(|f| [".obj", ".gltf", ".glb"].iter().any(|e| f.ends_with(e))).cloned().collect(),
            objects,
        });
        self.files = out;
    }

    fn open_file(&mut self, ctx: &egui::Context, engine: &mut Engine, rel: &str) {
        match self.code.open(&engine.root, rel) {
            Ok(()) => self.set_focus(ctx, engine, Panel::Code),
            Err(e) => self.toast(e, RED()),
        }
    }

    // ------------------------------------------------------------------ frame

    /// Builds the whole editor UI for one frame.
    pub fn ui(&mut self, ctx: &egui::Context, engine: &mut Engine, prof: &Profiler) {
        style::help_begin_frame();
        self.apply_style(ctx, false);
        if self.boot.is_some() {
            self.boot_screen(ctx, engine);
        }
        if START_WITH_PROJECTS.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.projects.show_now(&self.prefs.projects_dir);
        }
        if self.thumb_countdown > 0 {
            self.thumb_countdown -= 1;
            if self.thumb_countdown == 0 {
                self.thumb_request = true;
            }
        }
        engine.auto_restart = self.prefs.auto_restart;
        self.code.font_size = self.prefs.code_size;
        self.code.smooth_caret = self.prefs.smooth_caret;
        let sens = self.prefs.look_sensitivity.clamp(0.1, 4.0);
        self.view.sensitivity = sens;
        self.modeler.sensitivity = sens;
        self.modeler.tools_left = self.prefs.modeler_tools_left;
        engine.shared.borrow_mut().input.mouse_sensitivity = sens;
        if engine.state != self.last_state {
            if engine.state == RunState::Editing {
                self.game_focus = !self.visible;
                self.last = None;
            }
            if engine.state == RunState::Error {
                if let Some(e) = engine.error.clone() {
                    let f = e.file.trim_start_matches("./").to_string();
                    if !f.is_empty() && engine.root.join(&f).exists() && self.visible {
                        let _ = self.code.open(&engine.root, &f);
                        self.code.goto_line(&f, e.line);
                        self.center_code = true;
                        self.focus = Panel::Code;
                        self.game_focus = false;
                    }
                }
            }
            self.last_state = engine.state;
        }
        if let Some(h) = self.selected {
            if !engine.shared.borrow().world.alive(h) {
                self.selected = None;
            }
        }

        self.handle_shortcuts(ctx, engine);

        if self.visible {
            self.top_bar(ctx, engine);
            self.status_bar(ctx, engine, prof);
            if self.prefs.pico {
                self.pico_screens(ctx, engine);
            } else {
                match self.prefs.layout {
                    Layout::Docked => self.docked(ctx, engine),
                    Layout::Overlay => self.overlay(ctx, engine),
                }
            }
        } else {
            self.viewport = None;
        }

        // floating windows and modal-ish things (also when the editor is hidden)
        if self.show_profiler {
            self.profiler_window(ctx, engine, prof);
        }
        if let Some(sym) = self.code.open_manual_req.take() {
            self.manual.lookup(&sym);
        }
        if let Some(r) = self.manual.ui(ctx, self.prefs.manual_rect) {
            let new = [r.min.x, r.min.y, r.width(), r.height()];
            let moved = self.prefs.manual_rect.map_or(true, |o| o.iter().zip(new).any(|(a, b)| (a - b).abs() > 1.0));
            if moved && !ctx.input(|i| i.pointer.any_down()) {
                self.prefs.manual_rect = Some(new);
                self.prefs.save();
            }
        }
        self.windows(ctx, engine);
        if let Some(d) = &mut self.dialog {
            match d.show(ctx) {
                dialogs::Outcome::None => {}
                dialogs::Outcome::Cancel => self.dialog = None,
                dialogs::Outcome::Submit(kind, path) => {
                    self.dialog = None;
                    self.dialog_submit(ctx, engine, kind, path);
                }
            }
        }
        if self.pending.is_some() {
            self.pending_window(ctx, engine);
        }
        if self.projects.open {
            let recent = self.prefs.recent.clone();
            let dir = self.prefs.projects_dir.clone();
            let out = self.projects.show(ctx, &recent, &dir, &engine.root);
            if self.projects.dir_text != self.prefs.projects_dir && !ctx.memory(|m| m.has_focus(egui::Id::new("proj_dir"))) {
                self.prefs.projects_dir = self.projects.dir_text.clone();
                self.prefs.save();
            }
            match out {
                projects::Outcome::None | projects::Outcome::Close => {}
                projects::Outcome::Open(p) => {
                    if p != engine.root {
                        self.open_project(engine, p);
                    }
                }
                projects::Outcome::NewProject => self.run(Action::NewProject, ctx, engine),
                projects::Outcome::OpenFolder => self.run(Action::OpenProject, ctx, engine),
            }
        }
        let entries = if self.palette.open { self.palette_entries(engine) } else { Vec::new() };
        if let Some(item) = self.palette.show(ctx, entries) {
            match item {
                palette::Item::Action(a) => self.run(a, ctx, engine),
                palette::Item::OpenFile(f) => self.open_file(ctx, engine, &f),
                palette::Item::SelectObject(h) => {
                    self.selected = Some(h);
                    self.view.frame_selected(engine, Some(h));
                    self.focus = Panel::Hierarchy;
                }
                palette::Item::AddModel(f) => self.add_object(engine, &f),
                palette::Item::OpenProject(p) => self.open_project(engine, p),
                palette::Item::Preset(i) => self.use_preset(ctx, engine, i),
                palette::Item::Prefab(name) => {
                    let pos = self.view.cam.pos + self.view.cam.forward() * 6.0;
                    let pos = glam::Vec3::new((pos.x * 2.0).round() / 2.0, (pos.y.max(0.5) * 2.0).round() / 2.0, (pos.z * 2.0).round() / 2.0);
                    match engine.instantiate_prefab(&name, pos, false) {
                        Ok(h) => {
                            self.selected = Some(h);
                            self.touched = true;
                            self.toast(format!("added prefab {name}"), GREEN());
                        }
                        Err(e) => self.toast(e, RED()),
                    }
                }
                palette::Item::RestoreVersion(p) => match (std::fs::read_to_string(&p), self.code.tabs.get_mut(self.code.active)) {
                    (Ok(text), Some(t)) => {
                        // keep what is in the editor now, then load the old version (unsaved until Ctrl+S)
                        history::keep(&engine.root, &t.path, &t.text, "replaced");
                        t.text = text;
                        self.set_focus(&ctx, engine, Panel::Code);
                        self.toast("earlier version loaded. Ctrl+S keeps it", GREEN());
                    }
                    _ => self.toast("can't read that version", RED()),
                },
            }
        }
        if let Some((msg, t, col)) = &self.toast {
            let age = t.elapsed().as_secs_f32();
            if age > 2.5 {
                self.toast = None;
            } else {
                // fades out over its last half second (the retro look just cuts)
                let a = if pico() { 1.0 } else { (1.0 - ((age - 2.0) / 0.5).max(0.0)).clamp(0.0, 1.0) };
                let screen = ctx.screen_rect();
                egui::Area::new(egui::Id::new("toast")).order(egui::Order::Tooltip).fixed_pos(egui::pos2(screen.center().x - 160.0, screen.bottom() - 70.0)).show(ctx, |ui| {
                    popup_frame(ctx, col.gamma_multiply(a))
                        .fill(PANEL_HI().gamma_multiply(a))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(296.0);
                            ui.vertical_centered(|ui| ui.label(egui::RichText::new(msg.as_str()).color(TEXT().gamma_multiply(a))));
                        });
                });
            }
        }
        self.commit_undo(ctx, engine);
    }

    /// The 3D modeler is on screen and owns modeler shortcuts (Ctrl+B bevel, Undo/Redo, Delete ...).
    fn modeler_active(&self) -> bool {
        self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler)
    }

}
