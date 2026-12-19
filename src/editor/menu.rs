//! Top bar with keyboard-driven menus: Alt+letter opens, arrows move, Enter runs, Esc closes.

use super::actions::{self, Action, Choice, Menu, ACTIONS, MENUS};
use super::style::*;
use egui::{Align2, Color32, Key, Rect, Sense, Stroke};

#[derive(Default)]
pub struct MenuBar {
    pub open: Option<usize>,
    hi: usize,
    opened_by_keyboard: bool,
    /// Open submenu: index of its row in the open menu.
    sub: Option<usize>,
    sub_hi: usize,
}

/// Item state supplied by the editor: (enabled, checked).
pub type ItemState<'a> = &'a dyn Fn(Action) -> (bool, Option<bool>);
/// Options of a choice: (label, checked, enabled).
pub type Options<'a> = &'a dyn Fn(Choice) -> Vec<(String, bool, bool)>;

fn items(menu: Menu) -> Vec<&'static actions::ActionInfo> {
    ACTIONS.iter().filter(|a| a.menu == menu).collect()
}

impl MenuBar {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Opens a menu with Alt+letter. Returns true if consumed.
    pub fn handle_alt(&mut self, ctx: &egui::Context) -> bool {
        for (i, (_, _, key)) in MENUS.iter().enumerate() {
            let sc = actions::Shortcut { ctrl: false, shift: false, alt: true, key: *key };
            if actions::take(ctx, &sc) {
                self.open = Some(i);
                self.hi = 0;
                self.opened_by_keyboard = true;
                return true;
            }
        }
        false
    }

    pub fn open_menu(&mut self, menu: Menu) {
        self.open = MENUS.iter().position(|m| m.0 == menu);
        self.hi = 0;
        self.opened_by_keyboard = true;
    }

    /// Draws the menu titles into `ui` (a horizontal top bar) and the open dropdown.
    pub fn show(&mut self, ui: &mut egui::Ui, state: ItemState, options: Options) -> Option<Action> {
        let ctx = ui.ctx().clone();
        let mut run = None;
        let mut title_rects = Vec::new();
        for (i, (_, name, key)) in MENUS.iter().enumerate() {
            let galley = ui.painter().layout_no_wrap(name.to_string(), ui_font(14.5), BAR_TEXT());
            let size = egui::vec2(galley.size().x + 22.0, ui.available_height());
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            let open = self.open == Some(i);
            let fill = if open || resp.hovered() {
                BAR_HOVER()
            } else {
                BAR()
            };
            ui.painter().rect_filled(rect, 0.0, fill);
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, BAR_TEXT());
            // underline the Alt mnemonic letter
            let first = egui::pos2(rect.center().x - ui.painter().layout_no_wrap(name.to_string(), ui_font(14.5), TEXT()).size().x / 2.0, rect.center().y + big(8.0, 12.0));
            let w = ui.painter().layout_no_wrap(key_letter(*key).to_string(), ui_font(14.5), TEXT()).size().x;
            if ui.input(|i| i.modifiers.alt) || self.opened_by_keyboard && self.open.is_some() {
                ui.painter().line_segment([first, first + egui::vec2(w, 0.0)], Stroke::new(big(1.0, 3.0), BAR_DIM()));
            }
            if resp.clicked() {
                self.open = if open { None } else { Some(i) };
                self.hi = 0;
                self.opened_by_keyboard = false;
            }
            if resp.hovered() && self.open.is_some() && !open && !self.opened_by_keyboard {
                self.open = Some(i);
                self.hi = 0;
            }
            title_rects.push(rect);
        }

        let Some(mi) = self.open else {
            self.sub = None;
            return None;
        };
        let list = items(MENUS[mi].0);
        if self.sub.is_some_and(|i| i >= list.len() || !matches!(list[i].action, Action::Sub(_))) {
            self.sub = None;
        }
        let sub_choice = |i: usize| match list[i].action {
            Action::Sub(c) => Some(c),
            _ => None,
        };
        let sub_opts: Vec<(String, bool, bool)> = self.sub.and_then(sub_choice).map(options).unwrap_or_default();

        // keyboard navigation (consumed so nothing else reacts)
        let pressed = |k: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if let (Some(si), false) = (self.sub, sub_opts.is_empty()) {
            // keyboard inside an open submenu
            let n = sub_opts.len();
            if pressed(Key::Escape) || pressed(Key::ArrowLeft) {
                self.sub = None;
            } else if pressed(Key::ArrowDown) {
                self.sub_hi = (self.sub_hi + 1) % n;
            } else if pressed(Key::ArrowUp) {
                self.sub_hi = (self.sub_hi + n - 1) % n;
            } else if pressed(Key::Enter) || pressed(Key::Space) {
                let i = self.sub_hi.min(n - 1);
                if sub_opts[i].2 {
                    if let Some(c) = sub_choice(si) {
                        run = Some(Action::Pick(c, i as u8));
                    }
                }
                self.open = None;
                self.sub = None;
            }
            pressed(Key::ArrowRight);
        } else if pressed(Key::Escape) {
            self.open = None;
            return None;
        }
        if pressed(Key::ArrowDown) {
            self.hi = (self.hi + 1) % list.len();
        }
        if pressed(Key::ArrowUp) {
            self.hi = (self.hi + list.len() - 1) % list.len();
        }
        let open_sub = |me: &mut Self, i: usize| {
            if let Some(c) = sub_choice(i) {
                me.sub = Some(i);
                me.sub_hi = options(c).iter().position(|o| o.1).unwrap_or(0);
            }
        };
        if self.open.is_some() && self.sub.is_none() && pressed(Key::ArrowRight) {
            if sub_choice(self.hi.min(list.len() - 1)).is_some() {
                open_sub(self, self.hi.min(list.len() - 1));
                return None;
            }
            self.open = Some((mi + 1) % MENUS.len());
            self.hi = 0;
            return None;
        }
        if self.open.is_some() && self.sub.is_none() && pressed(Key::ArrowLeft) {
            self.open = Some((mi + MENUS.len() - 1) % MENUS.len());
            self.hi = 0;
            return None;
        }
        if self.sub.is_none() && self.open.is_some() && (pressed(Key::Enter) || pressed(Key::Space)) {
            let i = self.hi.min(list.len() - 1);
            let a = list[i].action;
            if matches!(a, Action::Sub(_)) {
                open_sub(self, i);
            } else {
                if state(a).0 {
                    run = Some(a);
                }
                self.open = None;
            }
        }
        if self.open.is_none() {
            return run;
        }
        let mut sub_anchor = None;

        let anchor = title_rects[mi].left_bottom();
        let width = big(320.0, 520.0);
        let row_h = big(30.0, 32.0);
        let area = egui::Area::new(egui::Id::new("menu_dropdown"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor)
            .show(&ctx, |ui| {
                let seps = list.iter().filter(|a| a.sep).count() as f32;
                let h = list.len() as f32 * row_h + seps * 7.0 + 6.0;
                let (frame, _) = ui.allocate_exact_size(egui::vec2(width, h), Sense::hover());
                let p = ui.painter();
                p.rect_filled(frame, 0.0, PANEL_HI());
                if pico() {
                    p.rect_filled(frame.translate(egui::vec2(3.0, 3.0)), 0.0, Color32::BLACK);
                    p.rect_filled(frame, 0.0, PANEL_HI());
                }
                p.rect_stroke(frame, 0.0, Stroke::new(big(1.0, 2.0), STROKE()), egui::StrokeKind::Inside);
                                let mut y = frame.top() + 4.0;
                for (idx, item) in list.iter().enumerate() {
                    if item.sep && idx > 0 {
                        ui.painter().line_segment(
                            [egui::pos2(frame.left() + 8.0, y + 3.0), egui::pos2(frame.right() - 8.0, y + 3.0)],
                            Stroke::new(1.0_f32, BORDER()),
                        );
                        y += 7.0;
                    }
                    let r = Rect::from_min_size(egui::pos2(frame.left() + 2.0, y), egui::vec2(width - 4.0, row_h));
                    let resp = ui.interact(r, egui::Id::new(("menu_item", mi, idx)), Sense::click());
                    let is_sub = matches!(item.action, Action::Sub(_));
                    if resp.hovered() && ui.input(|i| i.pointer.delta().length_sq() > 0.0) {
                        self.hi = idx;
                        if is_sub {
                            if self.sub != Some(idx) {
                                open_sub(self, idx);
                            }
                        } else {
                            self.sub = None;
                        }
                    }
                    if is_sub && self.sub == Some(idx) {
                        sub_anchor = Some(r);
                    }
                    let (enabled, checked) = state(item.action);
                    let p = ui.painter();
                    if idx == self.hi {
                        p.rect_filled(r, 0.0, HOVER());
                    }
                    let col = if idx == self.hi { ON_HOVER() } else if enabled { TEXT() } else { DIM() };
                    if let Some(c) = checked {
                        let b = Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), egui::vec2(big(9.0, 12.0), big(9.0, 12.0)));
                        p.rect_stroke(b, 0.0, Stroke::new(1.0_f32, if c { ACCENT() } else { DIM() }), egui::StrokeKind::Inside);
                        if c {
                            p.rect_filled(b.shrink(2.0), 0.0, ACCENT());
                        }
                    }
                    p.text(egui::pos2(r.left() + big(26.0, 32.0), r.center().y), Align2::LEFT_CENTER, item.label, ui_font(14.5), col);
                    if let Some(sc) = &item.shortcut {
                        p.text(r.right_center() - egui::vec2(8.0, 0.0), Align2::RIGHT_CENTER, actions::shortcut_text(sc), ui_font(13.0), DIM());
                    }
                    if is_sub {
                        let c = r.right_center() - egui::vec2(big(12.0, 16.0), 0.0);
                        pixel_icon(p, c, &["#..", "##.", "###", "##.", "#.."], big(2.0, 3.0), col);
                    }
                    if resp.clicked() && enabled {
                        if is_sub {
                            open_sub(self, idx);
                        } else {
                            run = Some(item.action);
                            self.open = None;
                        }
                    }
                    y += row_h;
                }
            });
        // the open submenu, to the right of its row
        let mut sub_rect = Rect::NOTHING;
        if let (Some(anchor), Some(si)) = (sub_anchor, self.sub) {
            let opts = &sub_opts;
            let text_w = opts.iter().map(|o| ui.painter().layout_no_wrap(o.0.clone(), ui_font(14.5), TEXT()).size().x).fold(0.0, f32::max);
            let sw = (text_w + big(46.0, 56.0)).max(big(180.0, 260.0));
            let pos = egui::pos2(anchor.right() + 4.0, anchor.top() - 4.0);
            let resp = egui::Area::new(egui::Id::new("menu_sub")).order(egui::Order::Foreground).fixed_pos(pos).show(&ctx, |ui| {
                let h = opts.len() as f32 * row_h + 8.0;
                let (frame, _) = ui.allocate_exact_size(egui::vec2(sw, h), Sense::hover());
                let p = ui.painter();
                if pico() {
                    p.rect_filled(frame.translate(egui::vec2(3.0, 3.0)), 0.0, Color32::BLACK);
                }
                p.rect_filled(frame, 0.0, PANEL_HI());
                p.rect_stroke(frame, 0.0, Stroke::new(big(1.0, 2.0), STROKE()), egui::StrokeKind::Inside);
                let mut y = frame.top() + 4.0;
                for (i, (label, checked, enabled)) in opts.iter().enumerate() {
                    let r = Rect::from_min_size(egui::pos2(frame.left() + 2.0, y), egui::vec2(sw - 4.0, row_h));
                    let resp = ui.interact(r, egui::Id::new(("menu_sub_item", si, i)), Sense::click());
                    if resp.hovered() && ui.input(|i| i.pointer.delta().length_sq() > 0.0) {
                        self.sub_hi = i;
                    }
                    let p = ui.painter();
                    if i == self.sub_hi {
                        p.rect_filled(r, 0.0, HOVER());
                    }
                    let col = if i == self.sub_hi { ON_HOVER() } else if *enabled { TEXT() } else { DIM() };
                    let b = Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), egui::vec2(big(9.0, 12.0), big(9.0, 12.0)));
                    if *checked {
                        p.rect_filled(b, 0.0, ACCENT());
                    } else {
                        p.rect_stroke(b, 0.0, Stroke::new(1.0_f32, DIM()), egui::StrokeKind::Inside);
                    }
                    p.text(egui::pos2(r.left() + big(26.0, 32.0), r.center().y), Align2::LEFT_CENTER, label, ui_font(14.5), col);
                    if resp.clicked() && *enabled {
                        if let Some(c) = sub_choice(si) {
                            run = Some(Action::Pick(c, i as u8));
                        }
                        self.open = None;
                        self.sub = None;
                    }
                    y += row_h;
                }
            });
            sub_rect = resp.response.rect;
        }
        // click outside closes
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                let inside = area.response.rect.contains(pos) || sub_rect.contains(pos) || title_rects.iter().any(|r| r.contains(pos));
                if !inside {
                    self.open = None;
                    self.sub = None;
                }
            }
        }
        run
    }
}

fn key_letter(k: Key) -> &'static str {
    match k {
        Key::F => "F",
        Key::E => "E",
        Key::G => "G",
        Key::V => "V",
        Key::O => "O",
        Key::H => "H",
        _ => "",
    }
}
