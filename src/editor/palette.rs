//! Ctrl+P command palette: fuzzy search over every action, file, object, model and example.

use super::style::*;
use egui::{Align2, Key, Rect, Sense, Stroke};

#[derive(Clone, Debug)]
pub enum Item {
    Action(super::actions::Action),
    OpenFile(String),
    SelectObject(crate::world::Handle),
    AddModel(String),
    OpenProject(std::path::PathBuf),
    /// Load an earlier version of the active script (from the local history).
    RestoreVersion(std::path::PathBuf),
    /// Copy a preset script (index into `presets::all()`) into scripts/ and attach it.
    Preset(usize),
    /// Instantiate a saved prefab (`prefabs/<name>.json`) into the current scene.
    Prefab(String),
}

pub struct Entry {
    pub label: String,
    pub detail: String,
    pub item: Item,
}

#[derive(Default)]
pub struct CommandPalette {
    pub open: bool,
    pub query: String,
    sel: usize,
    just_opened: bool,
}

/// Subsequence fuzzy match. Higher is better; None = no match.
pub fn fuzzy(query: &str, text: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let mut score = 0;
    let mut ti = 0;
    let mut prev_match: Option<usize> = None;
    for qc in query.to_lowercase().chars() {
        if qc == ' ' {
            continue;
        }
        let mut found = false;
        while ti < t.len() {
            if t[ti] == qc {
                score += 10;
                if prev_match == Some(ti.wrapping_sub(1)) {
                    score += 15;
                }
                if ti == 0 || !t[ti - 1].is_alphanumeric() {
                    score += 20;
                }
                prev_match = Some(ti);
                ti += 1;
                found = true;
                break;
            }
            ti += 1;
        }
        if !found {
            return None;
        }
    }
    Some(score - t.len() as i32 / 4)
}

/// `text` cut to fit `width` (ending in "..."), or empty if not even that fits.
fn fit_text(p: &egui::Painter, text: &str, font: egui::FontId, width: f32) -> String {
    let w = |s: &str| p.layout_no_wrap(s.to_string(), font.clone(), egui::Color32::WHITE).size().x;
    if width <= 0.0 {
        return String::new();
    }
    if w(text) <= width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let s: String = chars[..mid].iter().collect::<String>() + "...";
        if w(&s) <= width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        return String::new();
    }
    chars[..lo].iter().collect::<String>().trim_end().to_string() + "..."
}

impl CommandPalette {
    pub fn toggle(&mut self, prefill: &str) {
        self.open = !self.open || !prefill.is_empty();
        self.query = prefill.to_string();
        self.sel = 0;
        self.just_opened = true;
    }

    pub fn show(&mut self, ctx: &egui::Context, entries: Vec<Entry>) -> Option<Item> {
        if !self.open {
            return None;
        }
        let mut scored: Vec<(i32, Entry)> = entries
            .into_iter()
            .filter_map(|e| fuzzy(&self.query, &e.label).map(|s| s + 1000).or_else(|| fuzzy(&self.query, &format!("{} {}", e.label, e.detail))).map(|s| (s, e)))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.truncate(200);
        let n = scored.len();

        let consume = |k: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if consume(Key::Escape) {
            self.open = false;
            return None;
        }
        if consume(Key::ArrowDown) && n > 0 {
            self.sel = (self.sel + 1) % n;
        }
        if consume(Key::ArrowUp) && n > 0 {
            self.sel = (self.sel + n - 1) % n;
        }
        let mut chosen = None;
        if consume(Key::Enter) {
            if let Some((_, e)) = scored.get(self.sel) {
                chosen = Some(e.item.clone());
            }
            self.open = false;
        }

        let screen = ctx.screen_rect();
        let width = (screen.width() * 0.5).clamp(420.0, 720.0);
        let pos = egui::pos2(screen.center().x - width / 2.0, screen.top() + 60.0);
        egui::Area::new(egui::Id::new("command_palette")).order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::new()
                .fill(PANEL_HI())
                .stroke(Stroke::new(1.0_f32, ACCENT()))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(width);
                    let id = egui::Id::new("palette_query");
                    let before = self.query.clone();
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .id(id)
                            .hint_text(egui::RichText::new("type a command, file, object or model...  (Esc closes)").color(DIM()))
                            .desired_width(f32::INFINITY)
                            .font(ui_font(16.0)),
                    );
                    if self.just_opened {
                        r.request_focus();
                        self.just_opened = false;
                    }
                    if before != self.query {
                        self.sel = 0;
                    }
                    ui.add_space(4.0);
                    let mut selected_detail: Option<String> = None;
                    egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
                        for (i, (_, e)) in scored.iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::click());
                            let p = ui.painter();
                            if i == self.sel {
                                p.rect_filled(rect, 0.0, HOVER());
                                p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())), 0.0, ACCENT());
                                resp.scroll_to_me(None);
                            }
                            let label = p.layout_no_wrap(e.label.clone(), ui_font(14.0), TEXT());
                            let room = rect.width() - label.size().x - 10.0 - 8.0 - 24.0;
                            p.galley(rect.left_center() + egui::vec2(10.0, -label.size().y / 2.0), label, TEXT());
                            // the detail gets only the space beside the label (long ones end in "...")
                            let detail = fit_text(p, &e.detail, mono_font(11.5), room);
                            if detail.len() < e.detail.len() && i == self.sel {
                                selected_detail = Some(e.detail.clone());
                            }
                            p.text(rect.right_center() - egui::vec2(8.0, 0.0), Align2::RIGHT_CENTER, detail, mono_font(11.5), DIM());
                            if resp.clicked() {
                                chosen = Some(e.item.clone());
                                self.open = false;
                            }
                        }
                        if scored.is_empty() {
                            ui.label(egui::RichText::new("no matches").color(DIM()));
                        }
                    });
                    // full text of a shortened description (e.g. what a preset script does)
                    if let Some(d) = selected_detail {
                        ui.add_space(2.0);
                        ui.add(egui::Label::new(egui::RichText::new(d).color(TEXT()).font(mono_font(12.5))).wrap());
                    }
                });
        });
        chosen
    }
}
