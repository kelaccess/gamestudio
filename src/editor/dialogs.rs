//! Keyboard-driven path prompt used for New project / Open project / New script / Import.
//! Type a path, Up/Down pick a suggestion, Tab completes it, Enter confirms, Esc cancels.

use super::style::*;
use crate::engine::Engine;
use egui::{Align2, Key, Rect, Sense, Stroke};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    NewProject,
    OpenProject,
    NewScript,
    Import,
    NewScene,
    RenameScene,
    SavePrefab,
    ExportGame,
}

pub enum Outcome {
    None,
    Cancel,
    Submit(Kind, String),
}

pub struct PathDialog {
    pub kind: Kind,
    pub text: String,
    sel: usize,
    just_opened: bool,
    /// Project root, for relative paths (NewScript).
    root: PathBuf,
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// Expands a leading `~`.
pub fn expand(s: &str) -> PathBuf {
    if let Some(rest) = s.strip_prefix("~/") {
        home().join(rest)
    } else if s == "~" {
        home()
    } else {
        PathBuf::from(s)
    }
}

impl PathDialog {
    pub fn new(kind: Kind, engine: &Engine) -> Self {
        let parent = engine.root.parent().map(|p| p.to_path_buf()).unwrap_or_else(home);
        let text = match kind {
            Kind::NewProject => format!("{}/", parent.display()),
            Kind::OpenProject => format!("{}/", parent.display()),
            Kind::NewScript => "scripts/".into(),
            Kind::Import => format!("{}/", home().display()),
            Kind::NewScene => String::new(),
            Kind::RenameScene => engine.scene_name.clone(),
            Kind::SavePrefab => String::new(),
            Kind::ExportGame => engine.root.join("export").display().to_string(),
        };
        Self { kind, text, sel: 0, just_opened: true, root: engine.root.clone() }
    }

    fn title(&self) -> (&'static str, &'static str) {
        match self.kind {
            Kind::NewProject => ("NEW PROJECT", "folder for the new game (created if missing)"),
            Kind::OpenProject => ("OPEN PROJECT", "a folder with main.lua or game.json"),
            Kind::NewScript => ("NEW SCRIPT", "path inside the project, e.g. scripts/enemy.lua"),
            Kind::Import => ("IMPORT FILE", "OBJ / glTF / PNG / WAV / OGG, copied into assets/"),
            Kind::NewScene => ("NEW SCENE", "a name, e.g. level2 (Lua switches to it with go(\"level2\"))"),
            Kind::RenameScene => ("RENAME SCENE", "new name for this scene (update go(...) calls in your scripts)"),
            Kind::SavePrefab => ("SAVE PREFAB", "name for prefabs/<name>.json"),
            Kind::ExportGame => ("EXPORT GAME", "folder for the standalone game bundle"),
        }
    }

    /// Directory entries matching what has been typed so far.
    fn suggestions(&self) -> Vec<(String, bool)> {
        if matches!(self.kind, Kind::NewScene | Kind::RenameScene | Kind::SavePrefab) {
            return Vec::new();
        }
        let (dir_txt, prefix) = match self.text.rfind('/') {
            Some(i) => (&self.text[..=i], &self.text[i + 1..]),
            None => ("", self.text.as_str()),
        };
        let dir = if self.kind == Kind::NewScript && !dir_txt.starts_with('/') {
            self.root.join(dir_txt)
        } else if dir_txt.is_empty() {
            PathBuf::from(".")
        } else {
            expand(dir_txt)
        };
        let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
        let want_files = matches!(self.kind, Kind::Import | Kind::NewScript);
        let mut v: Vec<(String, bool)> = rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') && !prefix.starts_with('.') {
                    return None;
                }
                if !name.to_lowercase().starts_with(&prefix.to_lowercase()) {
                    return None;
                }
                let is_dir = e.path().is_dir();
                (is_dir || want_files).then(|| (format!("{dir_txt}{name}{}", if is_dir { "/" } else { "" }), is_dir))
            })
            .collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        v.truncate(200);
        v
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Outcome {
        let sugg = self.suggestions();
        let n = sugg.len();
        let consume = |k: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if consume(Key::Escape) {
            return Outcome::Cancel;
        }
        if consume(Key::ArrowDown) && n > 0 {
            self.sel = (self.sel + 1) % n;
        }
        if consume(Key::ArrowUp) && n > 0 {
            self.sel = (self.sel + n - 1) % n;
        }
        let mut moved_cursor = false;
        if consume(Key::Tab) {
            if let Some((s, _)) = sugg.get(self.sel.min(n.saturating_sub(1))) {
                self.text = s.clone();
                self.sel = 0;
                moved_cursor = true;
            }
        }
        let mut out = Outcome::None;
        if consume(Key::Enter) {
            let t = self.text.trim().trim_end_matches('/').to_string();
            if !t.is_empty() {
                out = Outcome::Submit(self.kind, t);
            }
        }

        let (title, hint) = self.title();
        let screen = ctx.screen_rect();
        let width = (screen.width() * 0.5).clamp(440.0, 760.0);
        let pos = egui::pos2(screen.center().x - width / 2.0, screen.top() + 80.0);
        let mut clicked: Option<String> = None;
        egui::Area::new(egui::Id::new("path_dialog")).order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::new().fill(PANEL_HI()).stroke(Stroke::new(1.0_f32, ACCENT())).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(title).color(ACCENT()).size(sz(12.0)).strong());
                    ui.label(egui::RichText::new(hint).color(DIM()).size(sz(11.5)));
                });
                let id = egui::Id::new("path_dialog_text");
                let r = ui.add(egui::TextEdit::singleline(&mut self.text).id(id).desired_width(f32::INFINITY).font(mono_font(14.0)));
                if self.just_opened || moved_cursor {
                    r.request_focus();
                    self.just_opened = false;
                    // caret to the end
                    if let Some(mut s) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
                        let end = egui::text::CCursor::new(self.text.chars().count());
                        s.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                        s.store(ui.ctx(), id);
                    }
                }
                if r.changed() {
                    self.sel = 0;
                }
                ui.label(egui::RichText::new("Up/Down choose   Tab complete   Enter confirm   Esc cancel").color(DIM()).size(sz(11.0)));
                ui.add_space(2.0);
                egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (i, (s, is_dir)) in sugg.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 21.0), Sense::click());
                        let p = ui.painter();
                        if i == self.sel {
                            p.rect_filled(rect, 0.0, HOVER());
                            p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())), 0.0, ACCENT());
                            resp.scroll_to_me(None);
                        }
                        let name = Path::new(s.trim_end_matches('/')).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        let is_proj = *is_dir && crate::project::is_project(&expand(s));
                        p.text(
                            rect.left_center() + egui::vec2(10.0, 0.0),
                            Align2::LEFT_CENTER,
                            if *is_dir { format!("{name}/") } else { name },
                            mono_font(13.0),
                            if *is_dir { CYAN() } else { TEXT() },
                        );
                        if is_proj {
                            p.text(rect.right_center() - egui::vec2(8.0, 0.0), Align2::RIGHT_CENTER, "project", mono_font(11.0), GREEN());
                        }
                        if resp.clicked() {
                            clicked = Some(s.clone());
                        }
                    }
                });
            });
        });
        if let Some(s) = clicked {
            self.text = s;
            self.just_opened = true;
        }
        out
    }
}
