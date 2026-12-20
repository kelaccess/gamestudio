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
mod menu;
pub mod modeler;
mod palette;
mod panels;
pub mod projects;
mod scene_view;
pub mod style;
pub mod synth_panel;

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
}

fn default_true() -> bool {
    true
}

fn default_look_sensitivity() -> f32 {
    1.0
}

impl Default for Prefs {
    fn default() -> Self {
        Self { ui_scale: 1.0, code_size: 15.0, smooth_caret: true, auto_restart: true, layout: Layout::Docked, pico: true, scheme: String::new(), boot_screen: true, font: String::new(), cursor: "line".into(), advanced_look: false, recent: Vec::new(), projects_dir: projects::default_projects_dir(), look_sensitivity: 1.0, show_poly_counter: true, manual_rect: None, api_rect: None }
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

    /// PICO-8 style intro: a burst of colour noise, the logo typed out, a little jingle.
    /// Any key or click skips it.
    fn boot_screen(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let Some((start, notes)) = self.boot else { return };
        let t = start.elapsed().as_secs_f32();
        let skip = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })) || i.pointer.any_pressed());
        if t > 2.8 || (skip && t > 0.15) {
            self.boot = None;
            // swallow the key that skipped the intro
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
            return;
        }
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        // jingle
        const JINGLE: [(f32, f32, f32); 5] = [(0.50, 523.25, 0.08), (0.60, 659.25, 0.08), (0.70, 783.99, 0.08), (0.80, 1046.5, 0.08), (0.92, 1567.98, 0.35)];
        if notes < JINGLE.len() && t >= JINGLE[notes].0 {
            let (_, f, d) = JINGLE[notes];
            let s = crate::audio::Synth { wave: crate::audio::Wave::Square, freq: f, dur: d, vol: 0.18, ..Default::default() };
            engine.shared.borrow_mut().audio.play_synth(&s);
            self.boot = Some((start, notes + 1));
        }
        const COLS: [u32; 15] = [0x1d2b53, 0x7e2553, 0x008751, 0xab5236, 0x5f574f, 0xc2c3c7, 0xfff1e8, 0xff004d, 0xffa300, 0xffec27, 0x00e436, 0x29adff, 0x83769c, 0xff77a8, 0xffccaa];
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("boot")).order(egui::Order::Debug).fixed_pos(screen.min).show(ctx, |ui| {
            let p = ui.painter();
            p.rect_filled(screen, 0.0, Color32::BLACK);
            let cell = 24.0;
            if t < 0.45 {
                // colour noise, thinning out
                let frame = (t * 30.0) as u32;
                let density = 1.0 - t / 0.45;
                let cols = (screen.width() / cell) as u32 + 1;
                let rows = (screen.height() / cell) as u32 + 1;
                for y in 0..rows {
                    for x in 0..cols {
                        let h = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ frame.wrapping_mul(83_492_791)).wrapping_mul(2_654_435_761);
                        if (h % 1000) as f32 / 1000.0 < density * 0.8 {
                            let c = style::rgb(COLS[(h >> 12) as usize % COLS.len()]);
                            p.rect_filled(Rect::from_min_size(screen.min + egui::vec2(x as f32, y as f32) * cell, egui::vec2(cell, cell * 0.5)), 0.0, c);
                        }
                    }
                }
                return;
            }
            let o = screen.min + egui::vec2(48.0, 48.0);
            // logo: a stack of PICO coloured blocks plus the name, one letter colour each
            for (i, c) in [0xff004du32, 0xffa300, 0xffec27, 0x00e436, 0x29adff, 0xff77a8].iter().enumerate() {
                let r = Rect::from_min_size(o + egui::vec2(i as f32 * 14.0, 0.0), egui::vec2(14.0, 56.0));
                p.rect_filled(r, 0.0, style::rgb(*c));
            }
            let name = "GAMESTUDIO";
            let shown = (((t - 0.45) / 0.04) as usize).min(name.len());
            let mut x = o.x + 6.0 * 14.0 + 20.0;
            for (i, ch) in name.chars().take(shown).enumerate() {
                let c = style::rgb([0xfff1e8, 0xffccaa, 0xff77a8, 0xffec27, 0x29adff][i % 5]);
                let g = p.layout_no_wrap(ch.to_string(), style::pixel_font(56.0), c);
                let w = g.size().x;
                p.galley(egui::pos2(x, o.y), g, c);
                x += w;
            }
            let lines = [
                (format!("gamestudio {}", env!("CARGO_PKG_VERSION")), 0xc2c3c7u32),
                ("a tiny 3d engine with lua".to_string(), 0x83769c),
                (String::new(), 0),
                (format!("project: {}", engine.config.name), 0xfff1e8),
            ];
            for (i, (l, c)) in lines.iter().enumerate() {
                if t > 0.9 + i as f32 * 0.12 {
                    p.text(o + egui::vec2(0.0, 84.0 + i as f32 * 35.0), egui::Align2::LEFT_TOP, l, style::pixel_font(28.0), style::rgb(*c));
                }
            }
            if t > 1.5 && (t * 2.5) as u32 % 2 == 0 {
                p.text(o + egui::vec2(0.0, 84.0 + 5.0 * 35.0), egui::Align2::LEFT_TOP, "press any key", style::pixel_font(28.0), style::rgb(0xff77a8));
            }
        });
    }

    /// Options of a choice for submenus and the palette: (label, checked, enabled).
    fn choice_options(&self, c: Choice, engine: &Engine) -> Vec<(String, bool, bool)> {
        let st = engine.shared.borrow();
        let pk = self.prefs.pico;
        match c {
            Choice::RenderLook => {
                let cur = &st.world.env.look.preset;
                crate::world::LOOK_PRESETS.iter().map(|p| (p.1.to_string(), cur == p.0, true)).collect()
            }
            Choice::GamePalette => crate::palette::NAMES.iter().map(|n| (n.to_string(), st.world.fx.palette == *n, true)).collect(),
            Choice::PixelSize => PIXEL_SIZES
                .iter()
                .map(|p| (if *p == 1.0 { "1  (full resolution)".to_string() } else { format!("{p}") }, (st.world.fx.pixel - p).abs() < 0.01, true))
                .collect(),
            Choice::EditorLook => vec![("Retro (pixel, one screen at a time)".into(), pk, true), ("Clean (panels and tabs)".into(), !pk, true)],
            Choice::Scheme => {
                let auto = self.prefs.scheme.is_empty();
                let mut v = vec![("Auto (matches the look)".to_string(), auto, true)];
                v.extend(style::SCHEMES.iter().map(|s| (s.name.to_string(), !auto && self.prefs.scheme == s.name, true)));
                v
            }
            Choice::Font => {
                let auto = self.prefs.font.is_empty();
                let mut v = vec![("Auto (matches the look)".to_string(), auto, true)];
                v.extend(style::FONTS.iter().map(|f| (f.name.to_string(), !auto && self.prefs.font == f.name, true)));
                v
            }
            Choice::Cursor => code::CursorStyle::ALL.iter().map(|c| (c.label().to_string(), self.code.cursor == *c, true)).collect(),
            Choice::Scene => crate::project::list_scenes(&engine.root)
                .into_iter()
                .map(|n| {
                    let label = if n == engine.config.start_scene { format!("{n}  (start)") } else { n.clone() };
                    (label, n == engine.scene_name, true)
                })
                .collect(),
            Choice::Layout => vec![
                ("Docked panels".into(), self.prefs.layout == Layout::Docked, !pk),
                ("Overlay on the game".into(), self.prefs.layout == Layout::Overlay, !pk),
            ],
        }
    }

    /// Applies option `i` of a choice.
    fn pick(&mut self, c: Choice, i: usize, ctx: &egui::Context, engine: &mut Engine) {
        match c {
            Choice::RenderLook => {
                let Some(p) = crate::world::LOOK_PRESETS.get(i) else { return };
                self.set_look_preset(engine, p.0);
            }
            Choice::GamePalette => {
                let Some(n) = crate::palette::NAMES.get(i) else { return };
                let mut st = engine.shared.borrow_mut();
                st.world.fx.palette = n.to_string();
                st.world.fx.palette_colors = crate::palette::named(n).unwrap_or_default();
                engine.config.fx.palette = n.to_string();
                engine.config.fx.palette_colors.clear();
                drop(st);
                engine.scene_dirty = true;
                self.touched = true;
                self.toast(format!("palette: {n}"), ACCENT());
            }
            Choice::PixelSize => {
                let Some(p) = PIXEL_SIZES.get(i).copied() else { return };
                engine.shared.borrow_mut().world.fx.pixel = p;
                engine.config.fx.pixel = p;
                engine.scene_dirty = true;
                self.touched = true;
                self.toast(format!("pixel size {p}"), ACCENT());
            }
            Choice::EditorLook => {
                let want = i == 0;
                if want != self.prefs.pico {
                    self.run(Action::ToggleLook, ctx, engine);
                }
            }
            Choice::Scheme => {
                self.prefs.scheme = if i == 0 { String::new() } else { style::SCHEMES.get(i - 1).map(|s| s.name.to_string()).unwrap_or_default() };
                self.prefs.save();
                self.apply_style(ctx, true);
                self.toast(format!("colors: {}", style::scheme().name), ACCENT());
            }
            Choice::Font => {
                self.prefs.font = if i == 0 { String::new() } else { style::FONTS.get(i - 1).map(|f| f.name.to_string()).unwrap_or_default() };
                self.prefs.save();
                self.apply_style(ctx, true);
                self.toast(format!("font: {}", style::font().name), ACCENT());
            }
            Choice::Cursor => {
                let Some(c) = code::CursorStyle::ALL.get(i) else { return };
                self.prefs.cursor = c.name().to_string();
                self.code.cursor = *c;
                self.prefs.save();
            }
            Choice::Layout => {
                self.prefs.layout = if i == 0 { Layout::Docked } else { Layout::Overlay };
                self.prefs.save();
            }
            Choice::Scene => {
                let Some(name) = crate::project::list_scenes(&engine.root).get(i).cloned() else { return };
                if name == engine.scene_name {
                    return;
                }
                if engine.scene_dirty {
                    if let Err(e) = engine.save() {
                        self.toast(format!("can't save this scene first: {e}"), RED());
                        return;
                    }
                }
                self.switch_scene(engine, &name);
                self.toast(format!("scene: {name}"), ACCENT());
            }
        }
    }

    /// Copies preset `i` into scripts/ (reusing an identical copy, else a free name) and attaches
    /// it to the selected object; with nothing selected it just opens the copy.
    fn use_preset(&mut self, ctx: &egui::Context, engine: &mut Engine, i: usize) {
        let Some(p) = crate::presets::all().get(i) else { return };
        let dir = engine.root.join("scripts");
        let _ = std::fs::create_dir_all(&dir);
        let stem = p.file.trim_end_matches(".lua");
        let mut rel = String::new();
        for n in 1..100 {
            let name = if n == 1 { format!("{stem}.lua") } else { format!("{stem}{n}.lua") };
            let path = dir.join(&name);
            match std::fs::read_to_string(&path) {
                Ok(old) if old == p.source => {
                    rel = format!("scripts/{name}");
                    break;
                }
                Ok(_) => continue,
                Err(_) => {
                    if let Err(e) = std::fs::write(&path, p.source) {
                        self.toast(format!("can't write {name}: {e}"), RED());
                        return;
                    }
                    rel = format!("scripts/{name}");
                    break;
                }
            }
        }
        if rel.is_empty() {
            return;
        }
        engine.rescan();
        self.refresh_files(engine, true);
        let needs = if p.needs.is_empty() || p.needs.starts_with("nothing") { String::new() } else { format!(". Needs {}", p.needs) };
        match self.selected.filter(|_| engine.state == RunState::Editing) {
            Some(h) => {
                if let Some(o) = engine.shared.borrow_mut().world.get_mut(h) {
                    o.script = rel.clone();
                }
                self.touched = true;
                self.toast(format!("attached {} ({rel}){needs}", p.name), GREEN());
            }
            None => {
                self.open_file(ctx, engine, &rel);
                self.toast(format!("added {rel}: attach it in the Inspector's Script field{needs}"), GREEN());
            }
        }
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
        engine.open(path);
        self.on_project_opened(engine);
    }

    /// Project files changed on disk: reload clean code tabs and the file list.
    pub fn files_changed(&mut self, engine: &Engine) {
        self.code.reload_from_disk(&engine.root);
        self.files_time = None;
    }

    /// Runs an action by its menu label, or a few test helpers (used by `--action`).
    pub fn run_by_label(&mut self, label: &str, ctx: &egui::Context, engine: &mut Engine) {
        if label == "save thumbnail" {
            self.thumb_request = true;
            return;
        }
        if let Some(rest) = label.strip_prefix("scheme ") {
            let i = style::scheme_index(rest, self.prefs.pico);
            self.prefs.scheme = style::SCHEMES[i].name.to_string();
            return;
        }
        // "Color scheme: nord", "Game look: ps1", ...
        if let Some((head, opt)) = label.split_once(": ") {
            if let Some(c) = Choice::ALL.iter().find(|c| c.label().eq_ignore_ascii_case(head)) {
                let opt = opt.to_lowercase();
                match self.choice_options(*c, engine).iter().position(|o| o.0.to_lowercase().starts_with(&opt)) {
                    Some(i) => self.pick(*c, i, ctx, engine),
                    None => eprintln!("--action: '{head}' has no option '{opt}'"),
                }
                return;
            }
        }
        if label.starts_with("modeler knife") {
            if !(self.focus == Panel::Modeler || self.center_modeler) {
                self.run(Action::Modeler, ctx, engine);
            }
            self.modeler.knife_test_action(label);
            return;
        }
        if label == "clean" {
            self.prefs.pico = false;
            return;
        }
        if label == "boot" {
            self.boot = Some((Instant::now(), 0));
            return;
        }
        if let Some(which) = label.strip_prefix("modeler ").and_then(|r| r.strip_suffix(" test")) {
            if !(self.focus == Panel::Modeler || self.center_modeler) {
                self.run(Action::Modeler, ctx, engine);
            }
            if which == "paint save" {
                // Painted demo model saved into the project and added to the scene (the Add to Scene flow).
                self.modeler.debug_scene("paint");
                if let Some(p) = self.modeler.save_current_model(engine) {
                    self.add_object(engine, &p);
                }
                return;
            }
            if which == "paint resave" {
                // Repaint the front face and re-save: the scene object must pick up the new texture.
                self.modeler.debug_repaint();
                self.modeler.save_current_model(engine);
                return;
            }
            self.modeler.debug_scene(which);
            return;
        }
        if let Some(rest) = label.strip_prefix("select ") {
            self.selected = engine.shared.borrow().world.find(rest);
            return;
        }
        if let Some(rest) = label.strip_prefix("open ") {
            self.open_file(ctx, engine, rest);
            return;
        }
        if let Some(rest) = label.strip_prefix("menu ") {
            if let Some((m, _, _)) = actions::MENUS.iter().find(|m| m.1.eq_ignore_ascii_case(rest)) {
                self.menubar.open_menu(*m);
            }
            return;
        }
        if let Some(rest) = label.strip_prefix("type ") {
            if let Some(t) = self.code.tabs.get_mut(self.code.active) {
                t.text.push_str(&rest.replace("\\n", "\n"));
            }
            return;
        }
        let l = label.to_lowercase();
        match ACTIONS.iter().find(|a| a.label.to_lowercase().starts_with(&l)) {
            Some(a) => self.run(a.action, ctx, engine),
            None => eprintln!("--action: no action called '{label}'"),
        }
    }

    pub fn request_quit(&mut self, engine: &Engine) {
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

    pub fn run(&mut self, a: Action, ctx: &egui::Context, engine: &mut Engine) {
        use Action::*;
        match a {
            NewProject => self.dialog = Some(dialogs::PathDialog::new(dialogs::Kind::NewProject, engine)),
            OpenProject => self.dialog = Some(dialogs::PathDialog::new(dialogs::Kind::OpenProject, engine)),
            Projects => self.projects.show_now(&self.prefs.projects_dir),
            Save => self.save(engine, false),
            SaveAll => self.save(engine, true),
            NewScript => self.dialog = Some(dialogs::PathDialog::new(dialogs::Kind::NewScript, engine)),
            Import => self.dialog = Some(dialogs::PathDialog::new(dialogs::Kind::Import, engine)),
            CloseTab => {
                if self.center_code {
                    self.code.close_active();
                    if self.code.tabs.is_empty() && !self.prefs.pico {
                        self.set_focus(ctx, engine, Panel::Viewport);
                    } else {
                        self.code.want_focus = true;
                    }
                }
            }
            OpenFolder => {
                let _ = std::process::Command::new("xdg-open").arg(&engine.root).spawn();
            }
            Quit => self.request_quit(engine),
            Undo => {
                if self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler) {
                    self.modeler.perform_undo();
                } else {
                    self.undo(engine);
                }
            }
            Redo => {
                if self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler) {
                    self.modeler.perform_redo();
                } else {
                    self.redo(engine);
                }
            }
            Duplicate => {
                if self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler) {
                    self.modeler.duplicate_selected();
                } else if let Some(h) = self.selected {
                    let sh = engine.shared.clone();
                    let mut st = sh.borrow_mut();
                    if let Some(mut o) = st.world.get(h).cloned() {
                        o.name = st.world.unique_name(&o.name);
                        o.pos.x += 1.0;
                        o.rb = None;
                        let body = engine.state != RunState::Editing && o.body.is_some();
                        let nh = st.spawn(o, body);
                        st.pending_scripts.clear();
                        drop(st);
                        self.selected = Some(nh);
                        self.touched = true;
                    }
                }
            }
            Delete => {
                if self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler) {
                    self.modeler.delete_selected();
                } else if let Some(h) = self.selected.take() {
                    engine.shared.borrow_mut().destroy(h);
                    self.touched = true;
                }
            }
            Rename => {
                if let Some(h) = self.selected {
                    let name = engine.shared.borrow().world.get(h).map(|o| o.name.clone()).unwrap_or_default();
                    self.rename = Some((h, name, true));
                    self.focus = Panel::Hierarchy;
                }
            }
            Deselect => {
                if self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler) {
                    self.modeler.clear_selection();
                } else {
                    self.selected = None;
                }
            }
            Find => {
                self.set_focus(ctx, engine, Panel::Code);
                self.code.open_find();
            }
            GotoLine => {
                self.set_focus(ctx, engine, Panel::Code);
                self.code.open_goto();
            }
            Preferences => {
                self.show_prefs = !self.show_prefs;
                if self.show_prefs {
                    self.prefs_opens = self.prefs_opens.wrapping_add(1);
                }
            }
            PlayRestart => {
                if self.code.any_dirty() {
                    let _ = self.code.save_all(&engine.root);
                }
                if engine.state == RunState::Editing {
                    engine.play();
                } else {
                    engine.restart();
                }
                self.game_focus = true;
                self.focus = Panel::Viewport;
                self.center_code = false;
            }
            Stop => {
                engine.stop();
                self.game_focus = false;
                self.last = None;
            }
            Pause => engine.pause(),
            Step => {
                if engine.state == RunState::Playing {
                    engine.pause();
                }
                engine.step_once = true;
            }
            ToggleStyle => {
                let modern = engine.shared.borrow().world.env.style == Style::Modern;
                self.set_look_preset(engine, if modern { "retro" } else { "modern" });
            }
            RestoreVersion => {
                if self.code.tabs.is_empty() {
                    self.toast("open a script first", YELLOW());
                } else {
                    self.palette.toggle("version ");
                }
            }
            Sub(c) => {
                // from the palette or a shortcut: open the palette filtered to this choice
                self.palette.toggle(&format!("{}: ", c.label().to_lowercase()));
            }
            Pick(c, i) => self.pick(c, i as usize, ctx, engine),
            PixelUp | PixelDown => {
                let mut st = engine.shared.borrow_mut();
                let d = if a == PixelUp { 1.0 } else { -1.0 };
                let p = (st.world.fx.pixel.round() + d).clamp(1.0, 16.0);
                st.world.fx.pixel = p;
                engine.config.fx.pixel = p;
                drop(st);
                self.touched = true;
                self.toast(format!("pixel size {p}"), ACCENT());
            }
            CyclePalette => {
                let names = crate::palette::NAMES;
                let mut st = engine.shared.borrow_mut();
                let i = names.iter().position(|n| *n == st.world.fx.palette).map(|i| (i + 1) % names.len()).unwrap_or(0);
                st.world.fx.palette = names[i].to_string();
                st.world.fx.palette_colors = crate::palette::named(names[i]).unwrap_or_default();
                engine.config.fx.palette = st.world.fx.palette.clone();
                engine.config.fx.palette_colors.clear();
                drop(st);
                self.touched = true;
                self.toast(format!("palette: {}", names[i]), ACCENT());
            }
            TogglePolyCounter => {
                self.prefs.show_poly_counter = !self.prefs.show_poly_counter;
                self.prefs.save();
            }
            AutoRestart => {
                self.prefs.auto_restart = !self.prefs.auto_restart;
                engine.auto_restart = self.prefs.auto_restart;
                self.prefs.save();
            }
            ToggleEditor => {
                self.visible = !self.visible;
                self.game_focus = !self.visible || engine.is_running();
            }
            CommandPalette => self.palette.toggle(""),
            Profiler => self.show_profiler = !self.show_profiler,
            FocusViewport => self.set_focus(ctx, engine, Panel::Viewport),
            FocusCode => self.set_focus(ctx, engine, Panel::Code),
            FocusHierarchy => self.set_focus(ctx, engine, Panel::Hierarchy),
            FocusInspector => self.set_focus(ctx, engine, Panel::Inspector),
            FocusAssets => self.set_focus(ctx, engine, Panel::Assets),
            FocusConsole => self.set_focus(ctx, engine, Panel::Console),
            NextTab => {
                // cycles Scene -> file 1 -> file 2 -> ... -> Scene
                if !self.center_code && !self.code.tabs.is_empty() {
                    self.code.active = 0;
                    self.set_focus(ctx, engine, Panel::Code);
                } else if self.center_code && self.code.active + 1 < self.code.tabs.len() {
                    self.code.active += 1;
                    self.set_focus(ctx, engine, Panel::Code);
                } else {
                    self.set_focus(ctx, engine, Panel::Viewport);
                }
            }
            NextScreen | PrevScreen => {
                let order = [Panel::Viewport, Panel::Code, Panel::Console];
                let cur = order.iter().position(|p| Screen::of(*p) == Screen::of(self.focus)).unwrap_or(0);
                let n = if a == NextScreen { (cur + 1) % 3 } else { (cur + 2) % 3 };
                self.set_focus(ctx, engine, order[n]);
            }
            ToggleLook => {
                self.prefs.pico = !self.prefs.pico;
                self.prefs.save();
                self.apply_style(ctx, true);
                self.toast(if self.prefs.pico { "retro look" } else { "clean look" }, ACCENT());
            }
            DetachGame => self.detached = !self.detached,
            Fullscreen => self.fullscreen_toggle = true,
            ToggleFiles => self.show_files = !self.show_files,
            Bevel => {
                // Ctrl+B: bevel in the 3D modeler, otherwise show / hide the project files.
                if self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler) {
                    self.modeler.begin_bevel();
                } else {
                    self.show_files = !self.show_files;
                }
            }
            ZoomIn => self.prefs.ui_scale = (self.prefs.ui_scale + 0.1).min(2.5),
            ZoomOut => self.prefs.ui_scale = (self.prefs.ui_scale - 0.1).max(0.6),
            ZoomReset => self.prefs.ui_scale = 1.0,
            AddPyramid => {
                if self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler) {
                    self.modeler.add_primitive("pyramid");
                }
            }
            AddCube | AddSphere | AddPlane | AddCylinder | AddCone | AddCapsule | AddRamp => {
                let kind = match a {
                    AddCube => "cube",
                    AddSphere => "sphere",
                    AddPlane => "plane",
                    AddCylinder => "cylinder",
                    AddCone => "cone",
                    AddCapsule => "capsule",
                    _ => "ramp",
                };
                if Screen::of(self.focus) == Screen::Modeler || self.center_modeler {
                    self.modeler.add_primitive(kind);
                    self.toast(format!("added {kind} to model"), GREEN());
                } else {
                    self.add_object(engine, kind);
                }
            }
            AddLight => self.add_object(engine, "light"),
            AddCamera => self.add_object(engine, "camera"),
            AddEmpty => self.add_object(engine, "empty"),
            AddTrigger => self.add_object(engine, "trigger"),
            AddPreset => self.palette.toggle("preset "),
            GizmoMove => {
                self.view.gizmo = scene_view::GizmoMode::Move;
                self.toast("move tool", ACCENT());
            }
            GizmoRotate => {
                self.view.gizmo = scene_view::GizmoMode::Rotate;
                self.toast("rotate tool", ACCENT());
            }
            GizmoScale => {
                self.view.gizmo = scene_view::GizmoMode::Scale;
                self.toast("scale tool", ACCENT());
            }
            SnapToGround => {
                if let Some(h) = self.selected {
                    if self.view.snap_to_ground(engine, h) {
                        self.touched = true;
                        self.toast("snapped to ground", GREEN());
                    }
                }
            }
            SavePrefab => {
                if let Some(h) = self.selected {
                    let name = engine.shared.borrow().world.get(h).map(|o| o.name.clone()).unwrap_or_default();
                    let mut d = dialogs::PathDialog::new(dialogs::Kind::SavePrefab, engine);
                    d.text = name;
                    self.dialog = Some(d);
                }
            }
            AddPrefab => self.palette.toggle("prefab "),
            SynthDesigner => {
                if self.focus == Panel::Synth || self.center_synth {
                    self.center_synth = false;
                    self.set_focus(ctx, engine, Panel::Viewport);
                } else {
                    self.center_code = false;
                    self.center_modeler = false;
                    self.center_synth = true;
                    self.set_focus(ctx, engine, Panel::Synth);
                }
            }
            Modeler => {
                if self.focus == Panel::Modeler || self.center_modeler {
                    self.center_modeler = false;
                    self.set_focus(ctx, engine, Panel::Viewport);
                } else {
                    self.center_code = false;
                    self.center_synth = false;
                    self.center_modeler = true;
                    self.set_focus(ctx, engine, Panel::Modeler);
                }
            }
            ExportGame => self.dialog = Some(dialogs::PathDialog::new(dialogs::Kind::ExportGame, engine)),
            NewScene => self.dialog = Some(dialogs::PathDialog::new(dialogs::Kind::NewScene, engine)),
            RenameScene => {
                if engine.scene_name == crate::project::MAIN_SCENE {
                    self.toast("the first scene is always called main", YELLOW());
                } else {
                    self.dialog = Some(dialogs::PathDialog::new(dialogs::Kind::RenameScene, engine));
                }
            }
            SetStartScene => {
                engine.config.start_scene = engine.scene_name.clone();
                match crate::project::save_config(&engine.root, &engine.config) {
                    Ok(()) => self.toast(format!("the game now starts in '{}'", engine.scene_name), GREEN()),
                    Err(e) => self.toast(format!("can't save game.json: {e}"), RED()),
                }
            }
            PlayFromStart => {
                if self.code.any_dirty() {
                    let _ = self.code.save_all(&engine.root);
                }
                engine.play_from_start();
                self.game_focus = true;
                self.focus = Panel::Viewport;
                self.center_code = false;
            }
            AddModel => self.palette.toggle("model "),
            FocusSelected => self.view.frame_selected(engine, self.selected),
            ApiReference => self.manual.open = !self.manual.open,
            Shortcuts => self.show_shortcuts = !self.show_shortcuts,
            Examples => self.palette.toggle("example "),
            About => self.show_about = !self.show_about,
        }
        if matches!(a, ZoomIn | ZoomOut | ZoomReset) {
            self.prefs.save();
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        if self.palette.open || self.dialog.is_some() || self.pending.is_some() {
            return;
        }
        if self.menubar.is_open() {
            return;
        }
        if self.visible && self.menubar.handle_alt(ctx) {
            return;
        }
        let typing = style::typing(ctx);
        let game_keys = self.keyboard_to_game(engine);
        // Esc returns the keyboard from the game to the editor
        if self.visible && self.game_focus && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.game_focus = false;
            engine.shared.borrow_mut().input.want_lock = false;
            return;
        }
        let mut fired = Vec::new();
        for info in ACTIONS {
            let Some(sc) = &info.shortcut else { continue };
            if info.scope == Scope::Editor && (typing || game_keys || !self.visible) {
                continue;
            }
            if info.action == Action::FocusSelected && (self.focus != Panel::Viewport || self.center_modeler) {
                continue;
            }
            if actions::take(ctx, sc) {
                fired.push(info.action);
            }
        }
        for a in fired {
            self.run(a, ctx, engine);
        }
    }

    fn palette_entries(&mut self, engine: &Engine) -> Vec<palette::Entry> {
        let mut v = Vec::new();
        for info in ACTIONS {
            if let Action::Sub(c) = info.action {
                for (i, (label, _, enabled)) in self.choice_options(c, engine).into_iter().enumerate() {
                    if enabled {
                        v.push(palette::Entry { label: format!("{}: {label}", c.label()), detail: String::new(), item: palette::Item::Action(Action::Pick(c, i as u8)) });
                    }
                }
                continue;
            }
            v.push(palette::Entry {
                label: info.label.to_string(),
                detail: info.shortcut.as_ref().map(actions::shortcut_text).unwrap_or_default(),
                item: palette::Item::Action(info.action),
            });
        }
        self.refresh_files(engine, false);
        for f in &self.files {
            let ext = crate::assets::ext_of(f);
            if ext == "lua" || ext == "json" {
                v.push(palette::Entry { label: format!("open {f}"), detail: "file".into(), item: palette::Item::OpenFile(f.clone()) });
            }
            if ["obj", "gltf", "glb"].contains(&ext.as_str()) {
                v.push(palette::Entry { label: format!("model {f}"), detail: "add to scene".into(), item: palette::Item::AddModel(f.clone()) });
            }
        }
        let st = engine.shared.borrow();
        for (h, o) in st.world.iter().take(2000) {
            v.push(palette::Entry { label: format!("select {}", o.name), detail: o.mesh_src.clone(), item: palette::Item::SelectObject(h) });
        }
        let ex = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples");
        if let Ok(rd) = std::fs::read_dir(ex) {
            for e in rd.flatten() {
                if crate::project::is_project(&e.path()) {
                    v.push(palette::Entry {
                        label: format!("example {}", e.file_name().to_string_lossy()),
                        detail: "open project".into(),
                        item: palette::Item::OpenProject(e.path()),
                    });
                }
            }
        }
        if let Some(t) = self.code.tabs.get(self.code.active) {
            for (p, ms, why, size) in history::list(&engine.root, &t.path) {
                v.push(palette::Entry { label: format!("version {}  {}  ({why})", t.path, history::age(ms)), detail: format!("{size} bytes"), item: palette::Item::RestoreVersion(p) });
            }
        }
        for (i, p) in crate::presets::all().iter().enumerate() {
            v.push(palette::Entry { label: format!("preset {}: {}", p.category, p.name), detail: p.about.clone(), item: palette::Item::Preset(i) });
        }
        for name in crate::project::list_prefabs(&engine.root) {
            v.push(palette::Entry { label: format!("prefab {name}"), detail: "add prefab to the current scene".into(), item: palette::Item::Prefab(name) });
        }
        for r in &self.prefs.recent {
            v.push(palette::Entry { label: format!("recent {r}"), detail: "open project".into(), item: palette::Item::OpenProject(PathBuf::from(r)) });
        }
        v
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
                let a = (1.0 - ((age - 2.0) / 0.5).max(0.0)).clamp(0.0, 1.0);
                let screen = ctx.screen_rect();
                egui::Area::new(egui::Id::new("toast")).order(egui::Order::Tooltip).fixed_pos(egui::pos2(screen.center().x - 160.0, screen.bottom() - 70.0)).show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(PANEL_HI().gamma_multiply(a))
                        .stroke(egui::Stroke::new(1.0_f32, col.gamma_multiply(a)))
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

    fn top_bar(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let editing = engine.state == RunState::Editing;
        let modeler_active = self.focus == Panel::Modeler || (!self.prefs.pico && self.center_modeler);
        if !modeler_active {
            self.modeler.cancel_knife();
        }
        let synth_active = (pico() && Screen::of(self.focus) == Screen::Synth) || (!pico() && self.center_synth);
        let flags = (
            editing,
            if modeler_active { self.modeler.has_selection() } else { self.selected.is_some() },
            self.show_profiler,
            self.prefs.auto_restart,
            self.prefs.layout,
            self.detached,
            if modeler_active { self.modeler.can_undo() } else { !self.undo.is_empty() },
            if modeler_active { self.modeler.can_redo() } else { !self.redo.is_empty() },
            !self.code.tabs.is_empty(),
            self.visible,
            self.prefs.pico,
            self.focus == Panel::Synth || self.center_synth,
            self.show_files,
            modeler_active,
            self.prefs.show_poly_counter,
        );
        let state = move |a: Action| -> (bool, Option<bool>) {
            use Action::*;
            let (editing, sel, prof, auto, _layout, det, cu, cr, tabs, vis, pk, synth, files, mod_on, polys) = flags;
            match a {
                Undo => ((editing || mod_on) && cu, None),
                Redo => ((editing || mod_on) && cr, None),
                Duplicate | Delete | Rename | FocusSelected | SnapToGround | SavePrefab => (sel, None),
                Deselect => (sel, None),
                AddPyramid => (mod_on, None),
                CloseTab | Find | GotoLine => (tabs, None),
                Profiler => (true, Some(prof)),
                SynthDesigner => (true, Some(synth)),
                ToggleFiles => (true, Some(files)),
                AutoRestart => (true, Some(auto)),
                TogglePolyCounter => (true, Some(polys)),
                Sub(Choice::Layout) => (!pk, None),
                NextScreen | PrevScreen => (pk, None),
                DetachGame => (true, Some(det)),
                ToggleEditor => (true, Some(vis)),
                _ => (true, None),
            }
        };
        let opts: Vec<(Choice, Vec<(String, bool, bool)>)> = if self.menubar.is_open() {
            Choice::ALL.iter().map(|c| (*c, self.choice_options(*c, engine))).collect()
        } else {
            Vec::new()
        };
        let options = |c: Choice| opts.iter().find(|o| o.0 == c).map(|o| o.1.clone()).unwrap_or_default();
        let mut run = None;
        let mut screen_click: Option<Panel> = None;
        egui::TopBottomPanel::top("top_bar")
            .exact_height(big(40.0, 44.0))
            .show_separator_line(!pico())
            .frame(egui::Frame::new().fill(BAR()))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(6.0);
                    run = self.menubar.show(ui, &state, &options);
                });

                // run controls, centred
                let c = full.center();
                let running = engine.is_running();
                let paused = engine.state == RunState::Paused;
                let sz = egui::vec2(36.0, big(28.0, 34.0));
                let r_play = Rect::from_center_size(c - egui::vec2(40.0, 0.0), sz);
                let r_pause = Rect::from_center_size(c, sz);
                let r_stop = Rect::from_center_size(c + egui::vec2(40.0, 0.0), sz);
                let (play_col, stop_col) = if pico() { (BAR_TEXT(), BAR_TEXT()) } else { (GREEN(), RED()) };
                let (play_icon, play_tip) = if running { (Icon::Restart, "Restart (F5)") } else { (Icon::Play, "Play (F5)") };
                if icon_button(ui, r_play, play_icon, play_col, true, play_tip) {
                    run = Some(Action::PlayRestart);
                }
                let (pause_icon, pause_tip) = if paused { (Icon::Play, "Resume (F6)") } else { (Icon::Pause, "Pause (F6)") };
                if icon_button(ui, r_pause, pause_icon, TEXT(), running, pause_tip) {
                    run = Some(Action::Pause);
                }
                if icon_button(ui, r_stop, Icon::Stop, stop_col, running, "Stop (Shift+F5)") {
                    run = Some(Action::Stop);
                }

                // PICO look: screen tabs on the right, like PICO-8's editor icons
                if pico() {
                    let cur = Screen::of(self.focus);
                    let tabs = [
                        (Screen::Scene, &ICON_SCENE[..], "Scene: place and edit objects (Ctrl+1, Alt+Left/Right)", Panel::Viewport),
                        (Screen::Code, &ICON_CODE[..], "Code: Lua scripts and project files (Ctrl+2)", Panel::Code),
                        (Screen::Modeler, &ICON_MODELER[..], "3D Modeler: build and export .obj models", Panel::Modeler),
                        (Screen::Synth, &ICON_SYNTH[..], "Synth: chiptune sound designer", Panel::Synth),
                        (Screen::Console, &ICON_CONSOLE[..], "Console: messages and Lua commands (Ctrl+6)", Panel::Console),
                    ];
                    let w = 44.0;
                    for (i, (scr, icon, tip, panel)) in tabs.iter().enumerate() {
                        let rect = Rect::from_min_size(egui::pos2(full.right() - 8.0 - w * (5 - i) as f32, full.top() + 4.0), egui::vec2(w - 4.0, full.height() - 4.0));
                        let resp = style::tip(ui.interact(rect, egui::Id::new(("screen_tab", i)), egui::Sense::click()), tip);
                        let active = cur == *scr;
                        let p = ui.painter();
                        if active {
                            p.rect_filled(rect, 0.0, PANEL());
                        } else if resp.hovered() {
                            p.rect_filled(rect, 0.0, BAR_HOVER());
                        }
                        let col = if active { TEXT() } else if resp.hovered() { BAR_TEXT() } else { BAR_OFF() };
                        pixel_icon(p, rect.center(), icon, 3.0, col);
                        if resp.clicked() {
                            screen_click = Some(*panel);
                        }
                    }
                    // Global Sound / Model picker in the open space between run controls and screen tabs
                    if synth_active || modeler_active {
                        let picker_area = Rect::from_min_max(
                            egui::pos2(c.x + 76.0, full.top()),
                            egui::pos2(full.right() - 8.0 - w * 5.0 - 12.0, full.max.y),
                        );
                        if picker_area.width() > 140.0 {
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(picker_area).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if synth_active {
                                    let sounds = self.synth_designer.list_sound_names(engine);
                                    if style::tip(ui.button(egui::RichText::new("Save").color(TEXT())), "Save current sound to sfx/<name>.json").clicked() {
                                        self.synth_designer.save_current_sound(engine);
                                    }
                                    if style::tip(ui.button(egui::RichText::new("+").color(TEXT())), "Create a new named sound").clicked() {
                                        self.synth_designer.new_sound(engine);
                                    }
                                    let shown = if self.synth_designer.sound_name.is_empty() { "(sound)".to_string() } else { self.synth_designer.sound_name.clone() };
                                    egui::ComboBox::from_id_salt("top_sound_picker")
                                        .selected_text(shown)
                                        .width((picker_area.width() - 150.0).clamp(80.0, 150.0))
                                        .icon(style::combo_icon)
                                        .show_ui(ui, |ui| {
                                            if sounds.is_empty() {
                                                ui.label(egui::RichText::new("(no saved sounds)").color(DIM()));
                                            }
                                            for s in &sounds {
                                                if ui.selectable_label(self.synth_designer.sound_name == *s, s).clicked() {
                                                    self.synth_designer.load_sound_by_name(engine, s);
                                                }
                                            }
                                        });
                                    ui.label(egui::RichText::new("Sound").color(BAR_TEXT()));
                                } else if modeler_active {
                                    let models = self.modeler.list_model_names(engine);
                                    if style::tip(ui.button(egui::RichText::new("Save").color(TEXT())), "Save current model to assets/<name>.obj").clicked() {
                                        self.modeler.save_current_model(engine);
                                    }
                                    if style::tip(ui.button(egui::RichText::new("+").color(TEXT())), "Start a new blank cube model").clicked() {
                                        self.modeler.new_model();
                                    }
                                    let shown = if self.modeler.name.is_empty() { "(model)".to_string() } else { self.modeler.name.clone() };
                                    egui::ComboBox::from_id_salt("top_model_picker")
                                        .selected_text(shown)
                                        .width((picker_area.width() - 150.0).clamp(80.0, 150.0))
                                        .icon(style::combo_icon)
                                        .show_ui(ui, |ui| {
                                            if models.is_empty() {
                                                ui.label(egui::RichText::new("(no saved models)").color(DIM()));
                                            }
                                            for m in &models {
                                                if ui.selectable_label(self.modeler.name == *m, m).clicked() {
                                                    self.modeler.load_model_by_name(engine, m);
                                                }
                                            }
                                        });
                                    ui.label(egui::RichText::new("Model").color(BAR_TEXT()));
                                }
                            });
                        }
                    }
                    return;
                }

                // look controls, right aligned (or Sound/Model picker when those tabs are open)
                let right = Rect::from_min_max(egui::pos2(c.x + 80.0, full.top()), full.max);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(10.0);
                    if synth_active {
                        let sounds = self.synth_designer.list_sound_names(engine);
                        if style::tip(ui.button("Save"), "Save current sound to sfx/<name>.json").clicked() {
                            self.synth_designer.save_current_sound(engine);
                        }
                        ui.add_space(4.0);
                        if style::tip(ui.button("+"), "Create a new named sound").clicked() {
                            self.synth_designer.new_sound(engine);
                        }
                        ui.add_space(4.0);
                        let shown = if self.synth_designer.sound_name.is_empty() { "(sound)".to_string() } else { self.synth_designer.sound_name.clone() };
                        egui::ComboBox::from_id_salt("top_sound_picker_clean")
                            .selected_text(shown)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                if sounds.is_empty() {
                                    ui.label(egui::RichText::new("(no saved sounds)").color(DIM()));
                                }
                                for s in &sounds {
                                    if ui.selectable_label(self.synth_designer.sound_name == *s, s).clicked() {
                                        self.synth_designer.load_sound_by_name(engine, s);
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Sound").color(DIM()));
                        return;
                    }
                    if modeler_active {
                        let models = self.modeler.list_model_names(engine);
                        if style::tip(ui.button("Save"), "Save current model to assets/<name>.obj").clicked() {
                            self.modeler.save_current_model(engine);
                        }
                        ui.add_space(4.0);
                        if style::tip(ui.button("+"), "Start a new blank cube model").clicked() {
                            self.modeler.new_model();
                        }
                        ui.add_space(4.0);
                        let shown = if self.modeler.name.is_empty() { "(model)".to_string() } else { self.modeler.name.clone() };
                        egui::ComboBox::from_id_salt("top_model_picker_clean")
                            .selected_text(shown)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                if models.is_empty() {
                                    ui.label(egui::RichText::new("(no saved models)").color(DIM()));
                                }
                                for m in &models {
                                    if ui.selectable_label(self.modeler.name == *m, m).clicked() {
                                        self.modeler.load_model_by_name(engine, m);
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Model").color(DIM()));
                        return;
                    }
                    let cur = engine.shared.borrow().world.env.look.preset.clone();
                    let shown = crate::world::LOOK_PRESETS.iter().find(|p| p.0 == cur).map(|p| p.1).unwrap_or("Custom");
                    let mut cb = egui::ComboBox::from_id_salt("top_look").selected_text(shown).width(130.0);
                    if pico() {
                        cb = cb.icon(style::combo_icon);
                    }
                    let r = cb.show_ui(ui, |ui| {
                        for (i, (id, name, about)) in crate::world::LOOK_PRESETS.iter().enumerate() {
                            if style::tip(ui.selectable_label(cur == *id, *name), about).clicked() {
                                run = Some(Action::Pick(Choice::RenderLook, i as u8));
                            }
                        }
                    });
                    style::tip(r.response, "Game look: a preset for how the 3D scene is drawn. Fine-tune it in the inspector (click empty space) under Advanced");
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Look").color(DIM()));
                    ui.add_space(18.0);
                    let mut st = engine.shared.borrow_mut();
                    let mut px = st.world.fx.pixel;
                    let r = style::tip(
                        ui.add(egui::DragValue::new(&mut px).range(1.0..=12.0).speed(0.05).fixed_decimals(1)),
                        "Size of one game pixel. Drag, or click to type (Ctrl+[ and Ctrl+])",
                    );
                    style::drag_lock(&r);
                    if r.changed() {
                        st.world.fx.pixel = px;
                        engine.config.fx.pixel = px;
                        engine.scene_dirty = true;
                        self.touched = true;
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Pixel size").color(DIM()));
                });
            });
        if let Some(p) = screen_click {
            self.set_focus(ctx, engine, p);
        }
        if let Some(a) = run {
            self.run(a, ctx, engine);
        }
    }

    /// Tab strip (Scene + one tab per open script) and the active tab's content.
    fn center(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let ctx = ui.ctx().clone();
        let pk = pico();
        let scr = Screen::of(self.focus);
        if pk {
            self.center_code = scr == Screen::Code;
            self.center_synth = scr == Screen::Synth;
            self.center_modeler = scr == Screen::Modeler;
        }
        // the retro look has no tab strip on the Scene screen and no Scene/Synth/Modeler tab on the Code screen
        if !pk || scr == Screen::Code {
            let strip_h = big(36.0, 38.0);
            let (strip, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), strip_h), egui::Sense::hover());
            ui.painter().rect_filled(strip, 0.0, PANEL());
            ui.painter().line_segment([strip.left_bottom(), strip.right_bottom()], egui::Stroke::new(1.0_f32, BORDER()));
            if self.code.tabs.is_empty() && !pk {
                self.center_code = false;
            }
            self.code.active = self.code.active.min(self.code.tabs.len().saturating_sub(1));

            // (label, dirty, kind: 0=Scene, 1=Synth, 3=Modeler, 2=Code)
            let mut entries: Vec<(String, bool, u8)> = vec![("Scene".into(), false, 0)];
            if !pk {
                entries.push(("Modeler".into(), false, 3));
                entries.push(("Synth".into(), false, 1));
            }
            let code_start = entries.len();
            for t in &self.code.tabs {
                let name = Path::new(&t.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                entries.push((name, t.dirty(), 2));
            }
            let font = ui_font(14.5);
            let mut x = strip.left();
            let mut switch: Option<u8> = None;
            let mut switch_code: Option<usize> = None;
            let mut close: Option<usize> = None;
            for (i, (label, dirty, kind)) in entries.iter().enumerate() {
                let is_scene = *kind == 0;
                let is_synth = *kind == 1;
                let is_modeler = *kind == 3;
                if pk && is_scene {
                    continue;
                }
                let galley = ui.painter().layout_no_wrap(label.clone(), font.clone(), TEXT());
                let lead = if is_scene { 18.0 } else { 0.0 };
                let w = galley.size().x + 32.0 + lead + if *kind == 2 { 18.0 } else { 0.0 };
                let rect = Rect::from_min_size(egui::pos2(x, strip.top()), egui::vec2(w, strip_h));
                x += w;
                let resp = ui.interact(rect, egui::Id::new(("center_tab", i)), egui::Sense::click());
                let active = match *kind {
                    0 => !self.center_code && !self.center_synth && !self.center_modeler,
                    1 => self.center_synth,
                    3 => self.center_modeler,
                    _ => self.center_code && self.code.active == i - code_start,
                };
                let p = ui.painter();
                let fill = if active {
                    BG()
                } else if resp.hovered() {
                    PANEL_HI()
                } else {
                    PANEL()
                };
                p.rect_filled(rect, 0.0, fill);
                if active {
                    p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(w, 2.0)), 0.0, ACCENT());
                }
                p.line_segment([rect.right_top(), rect.right_bottom()], egui::Stroke::new(1.0_f32, BORDER()));
                let tx = rect.left() + 16.0 + lead;
                if is_scene {
                    let dot = match engine.state {
                        RunState::Editing => DIM(),
                        RunState::Playing => GREEN(),
                        RunState::Paused => YELLOW(),
                        RunState::Error => RED(),
                    };
                    p.rect_filled(Rect::from_center_size(egui::pos2(rect.left() + 20.0, rect.center().y), egui::vec2(7.0, 7.0)), 0.0, dot);
                }
                p.galley(egui::pos2(tx, rect.center().y - galley.size().y / 2.0), galley, if active { TEXT() } else { DIM() });
                if *kind == 2 {
                    let ci = i - code_start;
                    let cr = Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), egui::vec2(16.0, 16.0));
                    let close_resp = ui.interact(cr, egui::Id::new(("center_tab_close", i)), egui::Sense::click());
                    let p = ui.painter();
                    if close_resp.hovered() {
                        p.rect_filled(cr, 0.0, HOVER());
                    }
                    if close_resp.hovered() || resp.hovered() || (active && !*dirty) {
                        let s = 4.0;
                        let col = if close_resp.hovered() { TEXT() } else { DIM() };
                        p.line_segment([cr.center() - egui::vec2(s, s), cr.center() + egui::vec2(s, s)], egui::Stroke::new(1.5_f32, col));
                        p.line_segment([cr.center() + egui::vec2(-s, s), cr.center() + egui::vec2(s, -s)], egui::Stroke::new(1.5_f32, col));
                    } else if *dirty {
                        p.circle_filled(cr.center(), 4.0, TEXT());
                    }
                    if close_resp.clicked() || resp.middle_clicked() {
                        close = Some(ci);
                        continue;
                    }
                    style::tip(resp.clone(), &format!("{}  (middle-click or Ctrl+W closes it)", self.code.tabs[ci].path));
                } else if is_synth {
                    style::tip(resp.clone(), "Synth: chiptune sound designer");
                } else if is_modeler {
                    style::tip(resp.clone(), "Modeler: build and export 3D .obj models");
                } else {
                    style::tip(resp.clone(), "Scene: the 3D view (Ctrl+1)");
                }
                if resp.clicked() {
                    if *kind == 2 {
                        switch_code = Some(i - code_start);
                    } else {
                        switch = Some(*kind);
                    }
                }
            }
            if let Some(i) = close {
                self.code.active = i;
                self.code.close_active();
                if self.code.tabs.is_empty() && !pk {
                    self.center_code = false;
                    self.focus = Panel::Viewport;
                }
            }
            if let Some(ci) = switch_code {
                self.center_synth = false;
                self.center_modeler = false;
                self.center_code = true;
                self.code.active = ci;
                self.set_focus(&ctx, engine, Panel::Code);
            } else if let Some(kind) = switch {
                if kind == 1 {
                    self.center_code = false;
                    self.center_modeler = false;
                    self.center_synth = true;
                    self.set_focus(&ctx, engine, Panel::Synth);
                } else if kind == 3 {
                    self.center_code = false;
                    self.center_synth = false;
                    self.center_modeler = true;
                    self.set_focus(&ctx, engine, Panel::Modeler);
                } else {
                    self.center_code = false;
                    self.center_synth = false;
                    self.center_modeler = false;
                    self.set_focus(&ctx, engine, Panel::Viewport);
                }
            }
        }

        let content = ui.available_rect_before_wrap();
        let pressed = ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed());
        let clicked_here = pressed && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| content.contains(p));
        if self.center_modeler && !pk {
            self.viewport = None;
            if clicked_here {
                self.focus = Panel::Modeler;
                self.game_focus = false;
            }
            let mut add_path = None;
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.set_clip_rect(content);
                egui::Frame::new().fill(BG()).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    add_path = self.modeler.show_contents(ui, engine);
                });
            });
            if let Some(p) = add_path {
                self.add_object(engine, &p);
                self.toast(format!("added {p}"), GREEN());
            }
            return;
        }
        if self.center_synth && !pk {
            self.viewport = None;
            if clicked_here {
                self.focus = Panel::Synth;
                self.game_focus = false;
            }
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.set_clip_rect(content);
                egui::Frame::new().fill(BG()).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                    self.synth_designer.show_contents(ui, engine);
                });
            });
            return;
        }
        if pk && scr == Screen::Code && self.code.tabs.is_empty() {
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.add_space(60.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("No script open").color(DIM()).size(sz(16.0)));
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Pick a .lua file on the left, or make one with File > New script").color(DIM()));
                });
            });
            return;
        }
        if self.center_code && !self.code.tabs.is_empty() {
            self.viewport = None;
            if clicked_here {
                self.focus = Panel::Code;
                self.game_focus = false;
            }
            let has = ui
                .allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                    ui.set_clip_rect(content);
                    let err = engine.error.clone();
                    self.code.show(ui, &engine.root, err.as_ref())
                })
                .inner;
            if has {
                self.focus = Panel::Code;
            }
            return;
        }
        if self.detached {
            self.viewport = None;
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new("The game is running in its own window").color(DIM()));
                });
            });
            return;
        }
        self.viewport = Some(content);
        if clicked_here {
            self.focus = Panel::Viewport;
        }
        let typing = style::typing(&ctx);
        let mut touched = false;
        let focused = self.focus == Panel::Viewport;
        let tex = self.game_tex;
        let mut sel = self.selected;
        let mut gf = self.game_focus;
        self.view.show(ui, content, scene_view::ViewInput { engine, selected: &mut sel, focused, typing, game_focus: &mut gf, tex, touched: &mut touched, poly_counter: self.prefs.show_poly_counter });
        self.selected = sel;
        self.game_focus = gf;
        if gf {
            self.focus = Panel::Viewport;
        }
        self.touched |= touched;
        if engine.state == RunState::Editing {
            if let Some(a) = self.toolbar(ui, content) {
                self.run(a, &ctx, engine);
            }
        }
    }

    /// Row of pixel-art buttons over the scene: add objects, frame, delete.
    fn toolbar(&mut self, ui: &mut egui::Ui, area: Rect) -> Option<Action> {
        use Action::*;
        let items: [(Option<Action>, &[&str], &str); 16] = [
            (Some(AddCube), &TB_CUBE, "Add a cube (Shift+1)"),
            (Some(AddSphere), &TB_SPHERE, "Add a sphere (Shift+2)"),
            (Some(AddPlane), &TB_PLANE, "Add a flat plane (Shift+3)"),
            (Some(AddCylinder), &TB_CYLINDER, "Add a cylinder (Shift+4)"),
            (Some(AddCone), &TB_CONE, "Add a cone (Shift+5)"),
            (Some(AddCapsule), &TB_CAPSULE, "Add a capsule (Shift+6)"),
            (Some(AddRamp), &TB_RAMP, "Add a ramp (Shift+7)"),
            (Some(AddLight), &TB_LIGHT, "Add a point light (Shift+8)"),
            (Some(AddCamera), &TB_CAMERA, "Add a camera (Shift+C)"),
            (Some(AddEmpty), &TB_EMPTY, "Add an empty object, handy as a parent or marker (Shift+9)"),
            (Some(AddTrigger), &TB_TRIGGER, "Add an invisible trigger zone that notices what walks into it (Shift+0)"),
            (Some(AddModel), &TB_MODEL, "Add a model from your project files (Shift+M)"),
            (None, &[], ""),
            (Some(FocusSelected), &TB_FRAME, "Move the camera to the selected object (F)"),
            (Some(Duplicate), &TB_DUP, "Duplicate the selected object (Ctrl+D)"),
            (Some(Delete), &TB_DELETE, "Delete the selected object (Delete)"),
        ];
        let b = big(28.0, 36.0);
        let gap = 2.0;
        let sep = 10.0;
        let w: f32 = items.iter().map(|(a, _, _)| if a.is_some() { b + gap } else { sep }).sum::<f32>() + 6.0;
        let bar = Rect::from_min_size(area.min + egui::vec2(10.0, 10.0), egui::vec2(w, b + 6.0));
        if bar.right() > area.right() - 10.0 || bar.bottom() > area.bottom() - 10.0 {
            return None; // scene view too small
        }
        let p = ui.painter().clone();
        if pico() {
            p.rect_filled(bar.translate(egui::vec2(3.0, 3.0)), 0.0, Color32::from_black_alpha(160));
        }
        p.rect_filled(bar, 0.0, PANEL());
        p.rect_stroke(bar, 0.0, egui::Stroke::new(big(1.0, 2.0), STROKE()), egui::StrokeKind::Inside);
        let mut x = bar.left() + 3.0;
        let mut out = None;
        let has_sel = self.selected.is_some();
        for (i, (a, icon, tip)) in items.iter().enumerate() {
            let Some(a) = a else {
                p.line_segment([egui::pos2(x + sep / 2.0, bar.top() + 6.0), egui::pos2(x + sep / 2.0, bar.bottom() - 6.0)], egui::Stroke::new(big(1.0, 2.0), BORDER()));
                x += sep;
                continue;
            };
            let r = Rect::from_min_size(egui::pos2(x, bar.top() + 3.0), egui::vec2(b, b));
            x += b + gap;
            let enabled = !matches!(a, FocusSelected | Duplicate | Delete) || has_sel;
            let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
            let resp = style::tip(ui.interact(r, egui::Id::new(("toolbar", i)), sense), tip);
            let col = if !enabled {
                BORDER()
            } else if resp.hovered() {
                p.rect_filled(r, 0.0, HOVER());
                ON_HOVER()
            } else {
                SOFT()
            };
            style::pixel_icon(&p, r.center(), icon, big(2.0, 3.0), col);
            if resp.clicked() {
                out = Some(*a);
            }
        }
        out
    }

    fn docked(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let pressed = ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed());
        let ppos = ctx.input(|i| i.pointer.interact_pos());
        let clicked_in = |rect: Rect, p: Panel, me: &mut Self| {
            if pressed && ppos.is_some_and(|pp| rect.contains(pp)) {
                me.focus = p;
                me.game_focus = false;
            }
        };
        let side = egui::Frame::new().fill(PANEL()).inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 6 });

        let left = style::pinned_panel(ctx, "left", egui::SidePanel::left("left").resizable(true).default_width(270.0).width_range(180.0..=520.0).frame(side), |ui| {
            let h = ui.available_height();
            let top = ui.allocate_ui(egui::vec2(ui.available_width(), h * 0.58), |ui| {
                ui.set_min_height(h * 0.58);
                self.hierarchy_ui(ui, engine);
            });
            let r1 = top.response.rect;
            let (sep, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().rect_filled(sep, 0.0, BORDER());
            let bottom = ui.allocate_ui(egui::vec2(ui.available_width(), ui.available_height()), |ui| {
                ui.set_min_height(ui.available_height());
                self.assets_ui(ctx, ui, engine);
            });
            (r1, bottom.response.rect)
        });
        clicked_in(left.inner.0, Panel::Hierarchy, self);
        clicked_in(left.inner.1, Panel::Assets, self);

        let right = style::pinned_panel(ctx, "right", egui::SidePanel::right("right").resizable(true).default_width(330.0).width_range(240.0..=600.0).frame(side), |ui| {
            self.inspector_ui(ui, engine);
        });
        clicked_in(right.response.rect, Panel::Inspector, self);

        let bottom = egui::TopBottomPanel::bottom("console").resizable(true).default_height(170.0).height_range(70.0..=520.0).frame(side).show(ctx, |ui| {
            self.console_ui(ui, engine);
        });
        clicked_in(bottom.response.rect, Panel::Console, self);

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG())).show(ctx, |ui| {
            self.center(ui, engine);
        });
    }

    /// Retro look: one screen at a time (Scene, Code or Console), picked with the icons in the top bar.
    fn pico_screens(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let pressed = ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed());
        let ppos = ctx.input(|i| i.pointer.interact_pos());
        let clicked = |rect: Rect| pressed && ppos.is_some_and(|pp| rect.contains(pp));
        let side = egui::Frame::new().fill(PANEL()).inner_margin(egui::Margin { left: 8, right: 8, top: 2, bottom: 8 });
        match Screen::of(self.focus) {
            Screen::Scene => {
                let left = style::pinned_panel(ctx, "p8_objects", egui::SidePanel::left("p8_objects").resizable(true).default_width(300.0).width_range(200.0..=560.0).frame(side), |ui| {
                    self.hierarchy_ui(ui, engine);
                });
                if clicked(left.response.rect) {
                    self.focus = Panel::Hierarchy;
                    self.game_focus = false;
                }
                let right = style::pinned_panel(ctx, "p8_inspector", egui::SidePanel::right("p8_inspector").resizable(true).default_width(440.0).width_range(300.0..=700.0).frame(side), |ui| {
                    self.inspector_ui(ui, engine);
                });
                if clicked(right.response.rect) {
                    self.focus = Panel::Inspector;
                    self.game_focus = false;
                }
            }
            Screen::Code => {
                if self.show_files {
                    let left = style::pinned_panel(ctx, "p8_files", egui::SidePanel::left("p8_files").resizable(true).default_width(300.0).width_range(200.0..=560.0).frame(side), |ui| {
                        self.assets_ui(ctx, ui, engine);
                    });
                    if clicked(left.response.rect) {
                        self.focus = Panel::Assets;
                        self.game_focus = false;
                    }
                }
            }
            Screen::Modeler => {
                let mut add_path = None;
                let px = engine.shared.borrow().world.fx.pixel.max(1.0);
                let left = style::pinned_panel(ctx, "p8_mod_left", egui::SidePanel::left("p8_mod_left").resizable(true).default_width(300.0).width_range(220.0..=500.0).frame(side), |ui| {
                    add_path = self.modeler.left_panel(ui, engine);
                });
                if clicked(left.response.rect) {
                    self.focus = Panel::Modeler;
                    self.game_focus = false;
                }
                let right = style::pinned_panel(ctx, "p8_mod_right", egui::SidePanel::right("p8_mod_right").resizable(true).default_width(330.0).width_range(240.0..=540.0).frame(side), |ui| {
                    self.modeler.right_panel(ui);
                });
                if clicked(right.response.rect) {
                    self.focus = Panel::Modeler;
                    self.game_focus = false;
                }
                egui::CentralPanel::default().frame(egui::Frame::new().fill(BG())).show(ctx, |ui| {
                    self.modeler.viewport_panel(ui, px);
                });
                if let Some(p) = add_path {
                    self.add_object(engine, &p);
                    self.toast(format!("added {p}"), GREEN());
                }
                self.viewport = None;
                return;
            }
            Screen::Synth => {
                let left = style::pinned_panel(ctx, "p8_synth_left", egui::SidePanel::left("p8_synth_left").resizable(true).default_width(320.0).width_range(240.0..=500.0).frame(side), |ui| {
                    self.synth_designer.left_panel(ui, engine);
                });
                if clicked(left.response.rect) {
                    self.focus = Panel::Synth;
                    self.game_focus = false;
                }
                egui::CentralPanel::default().frame(egui::Frame::new().fill(BG()).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
                    self.synth_designer.main_panel(ui, engine);
                });
                self.viewport = None;
                return;
            }
            Screen::Console => {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(BG()).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
                    self.console_ui(ui, engine);
                });
                self.viewport = None;
                return;
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG())).show(ctx, |ui| {
            self.center(ui, engine);
        });
    }

    fn overlay(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let central = egui::CentralPanel::default().frame(egui::Frame::new().fill(BG())).show(ctx, |ui| {
            self.center(ui, engine);
        });
        if self.center_code {
            return;
        }
        let frame = egui::Frame::new().fill(PANEL()).stroke(egui::Stroke::new(1.0_f32, BORDER())).inner_margin(egui::Margin::same(6));
        let area = central.response.rect.shrink(8.0);
        let top = area.top() + 40.0;
        egui::Window::new("Hierarchy").frame(frame).default_pos([area.left() + 4.0, top]).default_size([260.0, 340.0]).title_bar(false).constrain_to(area).show(ctx, |ui| {
            self.hierarchy_ui(ui, engine);
        });
        egui::Window::new("Inspector").frame(frame).default_pos([area.right() - 330.0, top]).default_size([320.0, 500.0]).title_bar(false).constrain_to(area).show(ctx, |ui| {
            self.inspector_ui(ui, engine);
        });
        egui::Window::new("Console").frame(frame).default_pos([area.left() + 4.0, area.bottom() - 180.0]).default_size([560.0, 170.0]).title_bar(false).constrain_to(area).show(ctx, |ui| {
            self.console_ui(ui, engine);
        });
        if self.focus == Panel::Assets {
            egui::Window::new("Assets").frame(frame).default_pos([area.left() + 4.0, top + 360.0]).default_size([260.0, 260.0]).title_bar(false).constrain_to(area).show(ctx, |ui| {
                self.assets_ui(ctx, ui, engine);
            });
        }
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Play,
    Restart,
    Pause,
    Stop,
}

/// Square icon button with painted glyphs (no font icons needed).
fn icon_button(ui: &mut egui::Ui, rect: Rect, icon: Icon, color: Color32, enabled: bool, tip: &str) -> bool {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let resp = style::tip(ui.interact(rect, egui::Id::new(("icon_btn", rect.min.x as i32)), sense), tip);
    let p = ui.painter();
    if enabled && resp.hovered() {
        p.rect_filled(rect, 0.0, BAR_HOVER());
    }
    let col = if enabled { color } else { BAR_OFF() };
    let c = rect.center();
    match icon {
        Icon::Play => {
            let pts = vec![c + egui::vec2(-5.0, -7.0), c + egui::vec2(7.0, 0.0), c + egui::vec2(-5.0, 7.0)];
            p.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
        }
        Icon::Restart => {
            p.rect_filled(Rect::from_center_size(c + egui::vec2(-7.0, 0.0), egui::vec2(2.5, 14.0)), 0.0, col);
            let pts = vec![c + egui::vec2(-3.0, -7.0), c + egui::vec2(8.0, 0.0), c + egui::vec2(-3.0, 7.0)];
            p.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_center_size(c + egui::vec2(-3.5, 0.0), egui::vec2(3.5, 14.0)), 0.0, col);
            p.rect_filled(Rect::from_center_size(c + egui::vec2(3.5, 0.0), egui::vec2(3.5, 14.0)), 0.0, col);
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_center_size(c, egui::vec2(12.0, 12.0)), 0.0, col);
        }
    }
    resp.clicked()
}

// 7 x 7 pixel-art icons for the retro screen tabs
const ICON_SCENE: [&str; 7] = ["..###..", "##...##", "#.###.#", "#..#..#", "#..#..#", "##.#.##", "..###.."];
const ICON_CODE: [&str; 7] = ["####...", ".......", ".#####.", ".......", ".###...", ".......", "#####.."];
const ICON_MODELER: [&str; 7] = ["..###..", ".#...#.", "#.###.#", "#..#..#", "#..#..#", ".#.#.#.", "..###.."];
const ICON_SYNTH: [&str; 7] = ["...####", "...#..#", "...#..#", "...#..#", ".###.##", ".###.##", "......."];
const ICON_CONSOLE: [&str; 7] = [".......", "#......", ".#.....", "..#....", ".#.....", "#..###.", "......."];

// 7 x 7 pixel-art toolbar icons
const TB_CUBE: [&str; 7] = [".#####.", "#....##", "#####.#", "#...#.#", "#...#.#", "#...##.", "#####.."];
const TB_SPHERE: [&str; 7] = ["..###..", ".#####.", "##.####", "#######", "#######", ".#####.", "..###.."];
const TB_PLANE: [&str; 7] = [".......", ".......", "..#####", ".#...#.", "#####..", ".......", "......."];
const TB_CYLINDER: [&str; 7] = [".#####.", "#.....#", "#######", "#.....#", "#.....#", "#.....#", ".#####."];
const TB_CONE: [&str; 7] = ["...#...", "...#...", "..#.#..", "..#.#..", ".#...#.", ".#...#.", "#######"];
const TB_CAPSULE: [&str; 7] = ["..###..", ".#...#.", ".#...#.", ".#...#.", ".#...#.", ".#...#.", "..###.."];
const TB_RAMP: [&str; 7] = [".......", "......#", ".....##", "....#.#", "...#..#", "..#...#", "#######"];
const TB_LIGHT: [&str; 7] = ["...#...", ".#...#.", "..###..", "#.###.#", "..###..", ".#...#.", "...#..."];
const TB_CAMERA: [&str; 7] = [".......", ".####.#", ".#..###", ".#..###", ".####.#", ".......", "......."];
const TB_TRIGGER: [&str; 7] = ["#.#.#.#", ".......", "#.....#", "...#...", "#.....#", ".......", "#.#.#.#"];
const TB_EMPTY: [&str; 7] = ["...#...", "...#...", ".......", "##...##", ".......", "...#...", "...#..."];
const TB_MODEL: [&str; 7] = ["...#...", "...#...", ".#####.", "..###..", "#..#..#", "#.....#", "#######"];
const TB_FRAME: [&str; 7] = ["##...##", "#.....#", ".......", "...#...", ".......", "#.....#", "##...##"];
const TB_DUP: [&str; 7] = ["####...", "#..#...", "#.####.", "###..#.", "..#..#.", "..####.", "......."];
const TB_DELETE: [&str; 7] = ["#.....#", ".#...#.", "..#.#..", "...#...", "..#.#..", ".#...#.", "#.....#"];

/// Pixel sizes offered in the Game > Pixel size submenu.
const PIXEL_SIZES: [f32; 8] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];
