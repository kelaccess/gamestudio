//! Project viewer: a grid of project cards with thumbnails (recent projects, the bundled examples and
//! every project in the projects folder). Keyboard: type to filter, arrows move, Enter opens, Esc closes.
//! Thumbnails live in `<project>/.gamestudio/thumb.png` (written by the app, see `app.rs save_thumb`).

use super::style::*;
use egui::{Align2, Color32, Key, Rect, Sense, Stroke};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Recent,
    Example,
    Folder,
}

impl Source {
    fn label(self) -> &'static str {
        match self {
            Source::Recent => "recent",
            Source::Example => "example",
            Source::Folder => "folder",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Card {
    pub path: PathBuf,
    pub name: String,
    pub source: Source,
    /// When the thumbnail was last written (= last opened or saved), else when game.json changed.
    pub when: Option<SystemTime>,
}

pub enum Outcome {
    None,
    Close,
    Open(PathBuf),
    NewProject,
    OpenFolder,
}

pub fn thumb_path(project: &Path) -> PathBuf {
    project.join(".gamestudio").join("thumb.png")
}

pub fn default_projects_dir() -> String {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("GameStudio").display().to_string()).unwrap_or_default()
}

fn project_name(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("game.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
}

fn modified(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn age(t: SystemTime) -> String {
    let s = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86400),
    }
}

/// Every project to show: recent first, then examples, then the projects folder (no duplicates).
pub fn collect(recent: &[String], projects_dir: &str) -> Vec<Card> {
    let mut out: Vec<Card> = Vec::new();
    let push = |p: PathBuf, source: Source, out: &mut Vec<Card>| {
        let p = std::fs::canonicalize(&p).unwrap_or(p);
        if !crate::project::is_project(&p) || out.iter().any(|c| c.path == p) {
            return;
        }
        let when = modified(&thumb_path(&p)).or_else(|| modified(&p.join("game.json")));
        out.push(Card { name: project_name(&p), path: p, source, when });
    };
    for r in recent {
        push(PathBuf::from(r), Source::Recent, &mut out);
    }
    let mut more: Vec<(PathBuf, Source)> = Vec::new();
    for (dir, source) in [(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples"), Source::Example), (super::dialogs::expand(projects_dir), Source::Folder)] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            v.sort();
            more.extend(v.into_iter().map(|p| (p, source)));
        }
    }
    for (p, s) in more {
        push(p, s, &mut out);
    }
    out
}

#[derive(Default)]
pub struct ProjectsView {
    pub open: bool,
    query: String,
    sel: usize,
    cards: Vec<Card>,
    scanned: Option<Instant>,
    /// Thumbnail textures by project path (None = no thumbnail), with the file time they were loaded for.
    thumbs: HashMap<PathBuf, (Option<SystemTime>, Option<egui::TextureHandle>)>,
    pub dir_text: String,
    just_opened: bool,
}

impl ProjectsView {
    pub fn show_now(&mut self, projects_dir: &str) {
        self.open = true;
        self.query.clear();
        self.sel = 0;
        self.scanned = None;
        self.dir_text = projects_dir.to_string();
        self.just_opened = true;
    }

    fn thumb(&mut self, ctx: &egui::Context, p: &Path) -> Option<egui::TextureHandle> {
        let tp = thumb_path(p);
        let t = modified(&tp);
        if let Some((when, tex)) = self.thumbs.get(p) {
            if *when == t {
                return tex.clone();
            }
        }
        let tex = t.and_then(|_| image::open(&tp).ok()).map(|img| {
            let img = img.to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let ci = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            ctx.load_texture(format!("thumb:{}", p.display()), ci, egui::TextureOptions::NEAREST)
        });
        self.thumbs.insert(p.to_path_buf(), (t, tex.clone()));
        tex
    }

    /// Draws the viewer over everything. `projects_dir` is the pref; a changed folder comes back in `dir_text`.
    pub fn show(&mut self, ctx: &egui::Context, recent: &[String], projects_dir: &str, current: &Path) -> Outcome {
        if !self.open {
            return Outcome::None;
        }
        if self.scanned.is_none_or(|t| t.elapsed().as_secs_f32() > 3.0) {
            self.cards = collect(recent, projects_dir);
            self.scanned = Some(Instant::now());
        }
        let q = self.query.to_lowercase();
        let shown: Vec<Card> = self
            .cards
            .iter()
            .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || c.path.display().to_string().to_lowercase().contains(&q))
            .cloned()
            .collect();
        let n = shown.len();
        if n > 0 {
            self.sel = self.sel.min(n - 1);
        }

        let screen = ctx.screen_rect();
        let card_w = big(230.0, 270.0);
        let gap = big(12.0, 16.0);
        let cols = (((screen.width() - 2.0 * gap) + gap) / (card_w + gap)).floor().max(1.0) as usize;

        let typing_dir = ctx.memory(|m| m.has_focus(egui::Id::new("proj_dir")));
        let consume = |k: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if consume(Key::Escape) {
            self.open = false;
            return Outcome::Close;
        }
        let mut out = Outcome::None;
        if !typing_dir {
            if consume(Key::ArrowRight) && n > 0 {
                self.sel = (self.sel + 1).min(n - 1);
            }
            if consume(Key::ArrowLeft) {
                self.sel = self.sel.saturating_sub(1);
            }
            if consume(Key::ArrowDown) && n > 0 {
                self.sel = (self.sel + cols).min(n - 1);
            }
            if consume(Key::ArrowUp) {
                self.sel = self.sel.saturating_sub(cols);
            }
            if consume(Key::Enter) {
                if let Some(c) = shown.get(self.sel) {
                    out = Outcome::Open(c.path.clone());
                }
            }
        }

        egui::Area::new(egui::Id::new("projects_view")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            ui.painter().rect_filled(screen, 0.0, BG());
            ui.set_min_size(screen.size());
            ui.set_max_size(screen.size());
            let inner = screen.shrink(gap);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("PROJECTS").color(ACCENT()).size(sz(18.0)).strong());
                    ui.add_space(12.0);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .id(egui::Id::new("proj_query"))
                            .hint_text(egui::RichText::new("type to filter").color(DIM()))
                            .desired_width(big(220.0, 280.0)),
                    );
                    if self.just_opened {
                        r.request_focus();
                        self.just_opened = false;
                    }
                    if r.changed() {
                        self.sel = 0;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if tip(ui.button("Close"), "Back to the editor (Esc)").clicked() {
                            out = Outcome::Close;
                        }
                        if tip(ui.button("Open folder..."), "Open a project folder by path").clicked() {
                            out = Outcome::OpenFolder;
                        }
                        if tip(ui.button("New project..."), "Create a new project").clicked() {
                            out = Outcome::NewProject;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Projects folder").color(DIM()));
                    let r = ui.add(egui::TextEdit::singleline(&mut self.dir_text).id(egui::Id::new("proj_dir")).desired_width(big(320.0, 400.0)));
                    if r.lost_focus() && self.dir_text != projects_dir {
                        self.scanned = None; // the caller stores the new folder in the prefs
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("Arrows + Enter open, Esc closes").color(DIM()).size(sz(11.0)));
                    });
                });
                ui.add_space(gap / 2.0);
                if n == 0 {
                    ui.label(egui::RichText::new("No projects found. Make one with New project...").color(DIM()));
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let thumb_h = card_w * 9.0 / 16.0;
                    let card_h = thumb_h + big(46.0, 56.0);
                    for row in shown.chunks(cols).enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (j, c) in row.1.iter().enumerate() {
                                let i = row.0 * cols + j;
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(card_w, card_h), Sense::click());
                                let selected = i == self.sel;
                                if selected && (ui.input(|inp| inp.key_down(Key::ArrowDown) || inp.key_down(Key::ArrowUp)) || self.scanned.is_some()) {
                                    resp.scroll_to_me(None);
                                }
                                self.card(ui, rect, c, selected || resp.hovered(), c.path == current);
                                if resp.clicked() {
                                    self.sel = i;
                                    out = Outcome::Open(c.path.clone());
                                }
                            }
                        });
                        ui.add_space(gap);
                    }
                });
            });
        });
        if !matches!(out, Outcome::None) {
            self.open = false;
        }
        out
    }

    fn card(&mut self, ui: &egui::Ui, rect: Rect, c: &Card, hot: bool, is_current: bool) {
        let p = ui.painter();
        let pad = 4.0;
        if pico() {
            p.rect_filled(rect.translate(egui::vec2(3.0, 3.0)), 0.0, Color32::from_black_alpha(160));
        }
        p.rect_filled(rect, 0.0, PANEL());
        let border = if hot { ACCENT() } else { STROKE() };
        p.rect_stroke(rect, 0.0, Stroke::new(if hot { big(2.0, 3.0) } else { big(1.0, 2.0) }, border), egui::StrokeKind::Inside);
        let thumb = Rect::from_min_size(rect.min + egui::vec2(pad, pad), egui::vec2(rect.width() - 2.0 * pad, (rect.width() - 2.0 * pad) * 9.0 / 16.0));
        match self.thumb(ui.ctx(), &c.path) {
            Some(tex) => {
                // cover the 16:9 box, cropping the image if its shape differs
                let ts = tex.size_vec2();
                let (bw, bh) = (thumb.width(), thumb.height());
                let s = (bw / ts.x).max(bh / ts.y);
                let (uw, uh) = (bw / (ts.x * s), bh / (ts.y * s));
                let uv = Rect::from_min_max(egui::pos2((1.0 - uw) / 2.0, (1.0 - uh) / 2.0), egui::pos2((1.0 + uw) / 2.0, (1.0 + uh) / 2.0));
                p.image(tex.id(), thumb, uv, Color32::WHITE);
            }
            None => {
                p.rect_filled(thumb, 0.0, FIELD());
                // simple pixel-art cube as a placeholder
                let u = (thumb.height() / 14.0).floor().max(2.0);
                let o = thumb.center() - egui::vec2(3.5 * u, 3.5 * u);
                for (y, row) in ["..###..", ".#####.", "#######", "##.#.##", "#######", ".#####.", "..###.."].iter().enumerate() {
                    for (x, ch) in row.chars().enumerate() {
                        if ch == '#' {
                            p.rect_filled(Rect::from_min_size(o + egui::vec2(x as f32 * u, y as f32 * u), egui::vec2(u, u)), 0.0, DIM());
                        }
                    }
                }
            }
        }
        let tx = rect.left() + pad + 2.0;
        let max_x = rect.right() - pad - 2.0;
        let y1 = thumb.bottom() + big(6.0, 8.0);
        let badge = if is_current { "open" } else { c.source.label() };
        let badge_color = if is_current {
            ACCENT()
        } else if c.source == Source::Example {
            CYAN()
        } else {
            DIM()
        };
        let badge_galley = p.layout_no_wrap(badge.to_string(), mono_font(11.0), badge_color);
        let badge_w = badge_galley.size().x;
        let name_max_w = (max_x - tx - badge_w - 8.0).max(20.0);
        let name_font = ui_font(14.0);
        let name = fit_text(p, &c.name, &name_font, name_max_w);
        p.text(egui::pos2(tx, y1), Align2::LEFT_TOP, name, name_font, TEXT());
        p.galley(egui::pos2(max_x - badge_w, y1 + big(2.0, 3.0)), badge_galley, badge_color);
        let when = c.when.map(age).unwrap_or_default();
        let folder = c.path.display().to_string();
        let home = std::env::var("HOME").unwrap_or_default();
        let folder = if !home.is_empty() && folder.starts_with(&home) { format!("~{}", &folder[home.len()..]) } else { folder };
        let line2_raw = if when.is_empty() { folder } else { format!("{when}  {folder}") };
        let line2_font = mono_font(11.0);
        let line2 = fit_text(p, &line2_raw, &line2_font, (max_x - tx).max(20.0));
        p.text(egui::pos2(tx, y1 + big(20.0, 26.0)), Align2::LEFT_TOP, line2, line2_font, DIM());
    }
}

fn fit_text(p: &egui::Painter, text: &str, font: &egui::FontId, max_w: f32) -> String {
    if p.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let s: String = chars[..mid].iter().collect::<String>() + "...";
        if p.layout_no_wrap(s, font.clone(), Color32::WHITE).size().x <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        "...".to_string()
    } else {
        chars[..lo].iter().collect::<String>() + "..."
    }
}
