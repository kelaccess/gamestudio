#![allow(non_snake_case)]
//! Lua code editor: tabs, syntax colours, line numbers, error line, auto-indent, find, go-to-line
//! and the animated caret (glides to its target with a short smear trail and a soft pulse).

use super::style::*;
use crate::engine::ScriptError;
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{Color32, Pos2, Rect};
use std::path::Path;

pub struct Tab {
    pub path: String,
    pub text: String,
    pub saved: String,
}

impl Tab {
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }
    fn id(&self) -> egui::Id {
        egui::Id::new(("code", &self.path))
    }
}

#[derive(Default)]
struct Caret {
    head: Pos2,
    head_vel: egui::Vec2,
    tail: Pos2,
    band_y: f32,
    target: Pos2,
    height: f32,
    idle: f32,
    pop: f32,
    init: bool,
}

/// Shape of the code cursor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorStyle {
    Line,
    Block,
    Underline,
}

impl CursorStyle {
    pub const ALL: [CursorStyle; 3] = [CursorStyle::Line, CursorStyle::Block, CursorStyle::Underline];

    pub fn name(self) -> &'static str {
        match self {
            CursorStyle::Line => "line",
            CursorStyle::Block => "block",
            CursorStyle::Underline => "underline",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CursorStyle::Line => "Line  |",
            CursorStyle::Block => "Block  (classic terminal)",
            CursorStyle::Underline => "Underline  _",
        }
    }

    pub fn from_name(n: &str) -> Self {
        Self::ALL.into_iter().find(|c| c.name() == n).unwrap_or(CursorStyle::Line)
    }
}

#[derive(Default)]
struct Bar {
    text: String,
    just_opened: bool,
}

#[derive(Clone, Debug)]
struct SnippetSession {
    tab_path: String,
    stops: Vec<(usize, usize)>,
    current: usize,
    exit_char: usize,
    last_text_len: usize,
}

pub struct CodeEditor {
    pub tabs: Vec<Tab>,
    pub active: usize,
    caret: Caret,
    pub font_size: f32,
    pub smooth_caret: bool,
    pub cursor: CursorStyle,
    find: Option<Bar>,
    goto: Option<Bar>,
    pending_cursor: Option<(usize, usize)>,
    scroll_to_caret: bool,
    pub want_focus: bool,
    pub has_focus: bool,
    pub line_col: (usize, usize),
    pub open_manual_req: Option<String>,
    hl_cache: Option<(u64, f32, LayoutJob)>,
    diag_cache: Option<(u64, String, Option<super::lua_assist::Diag>)>,
    suggest_sel: usize,
    suggest_dismissed: Option<(usize, usize)>,
    suggest_armed: bool,
    snippet: Option<SnippetSession>,
}

const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or",
    "repeat", "return", "then", "true", "until", "while",
];

pub const API: &[&str] = &[
    "spawn", "find", "find_all", "cam", "style", "sky", "ambient", "sun", "fog", "shadows", "gravity", "pixel", "dither",
    "scanlines", "vignette", "jitter", "affine", "colors", "palette", "screen", "text", "text_size", "rect", "rectfill", "line",
    "circ", "circfill", "bar", "button", "world_to_screen", "key", "keyp", "btn", "btnp", "move", "look", "mouse", "mbtn",
    "mbtnp", "wheel", "lock_mouse", "mouse_locked", "pad_axis", "pads", "sfx", "music", "stop_music", "synth", "beep", "note",
    "raycast", "rnd", "flr", "ceil", "clamp", "lerp", "sgn", "approach", "print", "warn", "time", "frame", "fps", "stats",
    "quit", "restart", "math", "string", "table", "require", "pairs", "ipairs", "tostring", "tonumber", "type", "select",
    "setmetatable", "getmetatable", "pcall", "error",
    "findAll", "textSize", "worldToScreen", "lockMouse", "mouseLocked", "padAxis", "stopMusic", "paletteStrength", "saturation", "contrast", "gfx", "namespace", "go", "scene", "scenes", "onEnter", "onExit", "onScene", "entered", "exited", "setVel", "setPos", "lookAt", "worldPos", "moveLocal",
];

// syntax colours come from the active colour scheme
fn C_KEYWORD() -> Color32 { scheme().kw }
fn C_STRING() -> Color32 { scheme().string }
fn C_NUMBER() -> Color32 { scheme().number }
fn C_COMMENT() -> Color32 { scheme().comment }
fn C_API() -> Color32 { scheme().api }
fn C_FUNC() -> Color32 { scheme().func }
fn C_SELF() -> Color32 { scheme().self_ }
fn C_OP() -> Color32 { scheme().op }
fn C_TEXT() -> Color32 { scheme().plain }
/// Caret colour with alpha.
fn caret_c(a: u8) -> Color32 {
    let c = ACCENT();
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn highlight(text: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = mono_font(size);
    let fmt = |c: Color32| TextFormat { font_id: font.clone(), color: c, ..Default::default() };
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let n = chars.len();
    let byte = |i: usize| if i < n { chars[i].0 } else { text.len() };
    let mut i = 0;
    let mut prev_word = String::new();
    while i < n {
        let c = chars[i].1;
        let start = i;
        let color;
        if c == '-' && i + 1 < n && chars[i + 1].1 == '-' {
            // comment (line or --[[ block ]])
            let rest = &text[byte(i)..];
            if rest.starts_with("--[[") {
                let end = rest.find("]]").map(|e| e + 2).unwrap_or(rest.len());
                let end_b = byte(i) + end;
                while i < n && chars[i].0 < end_b {
                    i += 1;
                }
            } else {
                while i < n && chars[i].1 != '\n' {
                    i += 1;
                }
            }
            color = C_COMMENT();
        } else if c == '"' || c == '\'' {
            i += 1;
            while i < n && chars[i].1 != c && chars[i].1 != '\n' {
                if chars[i].1 == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(n);
            color = C_STRING();
        } else if c == '[' && i + 1 < n && chars[i + 1].1 == '[' {
            let rest = &text[byte(i)..];
            let end = rest.find("]]").map(|e| e + 2).unwrap_or(rest.len());
            let end_b = byte(i) + end;
            while i < n && chars[i].0 < end_b {
                i += 1;
            }
            color = C_STRING();
        } else if c.is_ascii_digit() {
            while i < n && (chars[i].1.is_ascii_alphanumeric() || chars[i].1 == '.') {
                i += 1;
            }
            color = C_NUMBER();
        } else if c.is_alphabetic() || c == '_' {
            while i < n && (chars[i].1.is_alphanumeric() || chars[i].1 == '_') {
                i += 1;
            }
            let w = &text[byte(start)..byte(i)];
            let next_is_call = text[byte(i)..].trim_start().starts_with('(');
            color = if KEYWORDS.contains(&w) {
                C_KEYWORD()
            } else if w == "self" {
                C_SELF()
            } else if prev_word == "function" || (next_is_call && !API.contains(&w)) {
                C_FUNC()
            } else if API.contains(&w) {
                C_API()
            } else {
                C_TEXT()
            };
            prev_word = w.to_string();
            job.append(w, 0.0, fmt(color));
            continue;
        } else if "+-*/%^#=<>~(){}[];:,.".contains(c) {
            i += 1;
            color = C_OP();
        } else {
            i += 1;
            color = C_TEXT();
        }
        if !c.is_whitespace() {
            prev_word.clear();
        }
        job.append(&text[byte(start)..byte(i)], 0.0, fmt(color));
    }
    job
}

fn char_to_byte(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len())
}

fn symbol_at_char(s: &str, ci: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let idx = ci.min(chars.len().saturating_sub(1));
    let is_id = |c: char| c.is_alphanumeric() || c == '_';
    if !is_id(chars[idx]) {
        return String::new();
    }
    let mut start = idx;
    while start > 0 && is_id(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < chars.len() && is_id(chars[end]) {
        end += 1;
    }
    let word: String = chars[start..end].iter().collect();
    // Preserve `cam.` prefix so Ctrl+Click on `cam.lookAt` finds the right manual entry.
    if start >= 4 && chars[start - 1] == '.' {
        let prev: String = chars[start - 4..start - 1].iter().collect();
        if prev == "cam" {
            return format!("cam.{word}");
        }
    }
    word
}

fn line_start_char(s: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut l = 1;
    for (ci, ch) in s.chars().enumerate() {
        if ch == '\n' {
            l += 1;
            if l == line {
                return ci + 1;
            }
        }
    }
    s.chars().count()
}

impl CodeEditor {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            caret: Caret::default(),
            font_size: 14.0,
            smooth_caret: true,
            cursor: CursorStyle::Line,
            find: None,
            goto: None,
            pending_cursor: None,
            scroll_to_caret: false,
            want_focus: false,
            has_focus: false,
            line_col: (1, 1),
            open_manual_req: None,
            hl_cache: None,
            diag_cache: None,
            suggest_sel: 0,
            suggest_dismissed: None,
            suggest_armed: false,
            snippet: None,
        }
    }

    pub fn open(&mut self, root: &Path, rel: &str) -> Result<(), String> {
        if let Some(i) = self.tabs.iter().position(|t| t.path == rel) {
            if self.active != i {
                self.suggest_armed = false;
                self.snippet = None;
            }
            self.active = i;
        } else {
            let text = std::fs::read_to_string(root.join(rel)).map_err(|e| format!("can't open {rel}: {e}"))?;
            self.tabs.push(Tab { path: rel.to_string(), saved: text.clone(), text });
            self.active = self.tabs.len() - 1;
            self.pending_cursor = Some((0, 0));
            self.suggest_armed = false;
            self.snippet = None;
        }
        self.want_focus = true;
        self.caret.init = false;
        Ok(())
    }

    pub fn goto_line(&mut self, rel: &str, line: usize) {
        if let Some(i) = self.tabs.iter().position(|t| t.path == rel) {
            if self.active != i {
                self.suggest_armed = false;
                self.snippet = None;
            }
            self.active = i;
            let c = line_start_char(&self.tabs[i].text, line);
            self.pending_cursor = Some((c, c));
            self.scroll_to_caret = true;
            self.want_focus = true;
        }
    }

    pub fn save_active(&mut self, root: &Path) -> Result<Option<String>, String> {
        let Some(t) = self.tabs.get_mut(self.active) else { return Ok(None) };
        super::history::keep_disk(root, &t.path, &t.text);
        std::fs::write(root.join(&t.path), &t.text).map_err(|e| format!("can't save {}: {e}", t.path))?;
        t.saved = t.text.clone();
        Ok(Some(t.path.clone()))
    }

    pub fn save_all(&mut self, root: &Path) -> Result<usize, String> {
        let mut n = 0;
        for t in &mut self.tabs {
            if t.dirty() {
                super::history::keep_disk(root, &t.path, &t.text);
                std::fs::write(root.join(&t.path), &t.text).map_err(|e| format!("can't save {}: {e}", t.path))?;
                t.saved = t.text.clone();
                n += 1;
            }
        }
        Ok(n)
    }

    pub fn any_dirty(&self) -> bool {
        self.tabs.iter().any(|t| t.dirty())
    }

    pub fn close_active(&mut self) {
        if self.active < self.tabs.len() {
            self.tabs.remove(self.active);
            self.active = self.active.saturating_sub(1).min(self.tabs.len().saturating_sub(1));
            self.caret.init = false;
            self.suggest_armed = false;
            self.snippet = None;
        }
    }

    /// Reload tabs whose file changed on disk and that have no unsaved edits.
    pub fn reload_from_disk(&mut self, root: &Path) {
        for t in &mut self.tabs {
            if !t.dirty() {
                if let Ok(s) = std::fs::read_to_string(root.join(&t.path)) {
                    if s != t.saved {
                        t.text = s.clone();
                        t.saved = s;
                    }
                }
            }
        }
    }

    pub fn open_find(&mut self) {
        self.find = Some(Bar { text: self.find.take().map(|b| b.text).unwrap_or_default(), just_opened: true });
        self.goto = None;
    }

    pub fn open_goto(&mut self) {
        self.goto = Some(Bar { text: String::new(), just_opened: true });
        self.find = None;
    }

    pub fn clear_hl_cache(&mut self) {
        self.hl_cache = None;
    }

    fn cursor_of(ctx: &egui::Context, id: egui::Id) -> Option<CCursorRange> {
        egui::text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range())
    }

    fn set_cursor(ctx: &egui::Context, id: egui::Id, a: usize, b: usize) {
        if let Some(mut s) = egui::text_edit::TextEditState::load(ctx, id) {
            s.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
            s.store(ctx, id);
        } else {
            let mut s = egui::text_edit::TextEditState::default();
            s.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
            s.store(ctx, id);
        }
    }

    fn apply_suggestion(
        ctx: &egui::Context,
        tab: &mut Tab,
        start_c: usize,
        end_c: usize,
        item: &super::lua_assist::Suggestion,
    ) -> Option<SnippetSession> {
        let (cursor_sel, sess) = if item.is_call && !item.args.is_empty() {
            let joined = item.args.join(", ");
            let full = format!("{}({})", item.insert, joined);
            let mut stops = Vec::with_capacity(item.args.len());
            let mut pos = start_c + item.insert.chars().count() + 1;
            for (i, arg) in item.args.iter().enumerate() {
                let len = arg.chars().count();
                stops.push((pos, pos + len));
                pos += len;
                if i + 1 < item.args.len() {
                    pos += 2;
                }
            }
            let exit_char = pos + 1;
            let sb = char_to_byte(&tab.text, start_c);
            let eb = char_to_byte(&tab.text, end_c);
            tab.text.replace_range(sb..eb, &full);
            let last_text_len = tab.text.chars().count();
            let first = stops[0];
            let sess = SnippetSession {
                tab_path: tab.path.clone(),
                stops,
                current: 0,
                exit_char,
                last_text_len,
            };
            (first, Some(sess))
        } else if item.is_call {
            let full = format!("{}()", item.insert);
            let sb = char_to_byte(&tab.text, start_c);
            let eb = char_to_byte(&tab.text, end_c);
            tab.text.replace_range(sb..eb, &full);
            let new_c = start_c + full.chars().count();
            ((new_c, new_c), None)
        } else {
            let sb = char_to_byte(&tab.text, start_c);
            let eb = char_to_byte(&tab.text, end_c);
            tab.text.replace_range(sb..eb, &item.insert);
            let new_c = start_c + item.insert.chars().count();
            ((new_c, new_c), None)
        };
        Self::set_cursor(ctx, tab.id(), cursor_sel.0, cursor_sel.1);
        sess
    }

    fn find_next(&mut self, ctx: &egui::Context, backwards: bool) {
        let Some(bar) = &self.find else { return };
        let Some(tab) = self.tabs.get(self.active) else { return };
        if bar.text.is_empty() {
            return;
        }
        let id = tab.id();
        let hay = tab.text.to_lowercase();
        let needle = bar.text.to_lowercase();
        let cur = Self::cursor_of(ctx, id).map(|r| r.primary.index.max(r.secondary.index)).unwrap_or(0);
        let cur_b = char_to_byte(&tab.text, cur);
        let found = if backwards {
            let before = char_to_byte(&tab.text, cur.saturating_sub(needle.chars().count() + 1));
            hay[..before.min(hay.len())].rfind(&needle).or_else(|| hay.rfind(&needle))
        } else {
            hay[cur_b.min(hay.len())..].find(&needle).map(|p| p + cur_b).or_else(|| hay.find(&needle))
        };
        if let Some(b) = found {
            let a = tab.text[..b].chars().count();
            self.pending_cursor = Some((a, a + needle.chars().count()));
            self.scroll_to_caret = true;
        }
    }

    /// Returns true if the editor (or one of its bars) has keyboard focus.
    pub fn show(&mut self, ui: &mut egui::Ui, root: &Path, error: Option<&ScriptError>) -> bool {
        let ctx = ui.ctx().clone();
        if self.tabs.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("No file open").color(DIM()).size(sz(16.0)));
            });
            return false;
        }
        self.active = self.active.min(self.tabs.len() - 1);
        let mut bar_focus = false;

        // ---- find / goto bars
        let mut do_find: Option<bool> = None;
        let mut close_find = false;
        if let Some(bar) = &mut self.find {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Find").color(DIM()));
                let r = ui.add(egui::TextEdit::singleline(&mut bar.text).desired_width(260.0).hint_text(egui::RichText::new("Enter: next   Shift+Enter: previous").color(DIM())));
                if bar.just_opened {
                    r.request_focus();
                    bar.just_opened = false;
                }
                if r.has_focus() {
                    bar_focus = true;
                    let (enter, shift, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.modifiers.shift, i.key_pressed(egui::Key::Escape)));
                    if esc {
                        close_find = true;
                    }
                    if enter {
                        do_find = Some(shift);
                    }
                } else if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let shift = ui.input(|i| i.modifiers.shift);
                    do_find = Some(shift);
                    r.request_focus();
                }
                if r.changed() {
                    do_find = Some(false);
                }
                if ui.button("x").clicked() {
                    close_find = true;
                }
            });
        }
        if let Some(back) = do_find {
            self.find_next(&ctx, back);
        }
        if close_find {
            self.find = None;
            self.want_focus = true;
        }
        let mut goto_line = None;
        let mut close_goto = false;
        if let Some(bar) = &mut self.goto {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Go to line").color(DIM()));
                let r = ui.add(egui::TextEdit::singleline(&mut bar.text).desired_width(80.0));
                if bar.just_opened {
                    r.request_focus();
                    bar.just_opened = false;
                }
                bar_focus |= r.has_focus();
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close_goto = true;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    goto_line = bar.text.trim().parse::<usize>().ok();
                    close_goto = true;
                }
            });
        }
        if close_goto {
            self.goto = None;
            self.want_focus = true;
        }
        if let Some(l) = goto_line {
            let path = self.tabs[self.active].path.clone();
            self.goto_line(&path, l);
        }

        // ---- error banner for this file (runtime error first, then live Lua check)
        let tab_path = self.tabs[self.active].path.clone();
        let is_lua = tab_path.ends_with(".lua");
        let err_here = error.filter(|e| {
            let f = e.file.trim_start_matches("./");
            !f.is_empty() && (f == tab_path || tab_path.ends_with(f))
        });
        let live_diag = if is_lua && err_here.is_none() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&self.tabs[self.active].text, &mut h);
            let key = std::hash::Hasher::finish(&h);
            let cached = match &self.diag_cache {
                Some((k, p, d)) if *k == key && p == &tab_path => d.clone(),
                _ => {
                    let d = super::lua_assist::check_lua(&self.tabs[self.active].text);
                    self.diag_cache = Some((key, tab_path.clone(), d.clone()));
                    d
                }
            };
            cached
        } else {
            None
        };
        let diag_line = err_here.map(|e| e.line).or_else(|| live_diag.as_ref().map(|d| d.line));
        let diag_is_warn = err_here.is_none() && live_diag.as_ref().is_some_and(|d| d.is_warning);
        if let Some(e) = err_here {
            let first = e.msg.lines().next().unwrap_or("");
            egui::Frame::new().fill(Color32::from_rgb(70, 40, 46)).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(format!("line {}: {}", e.line, first)).color(RED()).monospace());
            });
        } else if let Some(d) = &live_diag {
            let (bg, fg, tag) = if d.is_warning {
                (Color32::from_rgb(66, 56, 32), YELLOW(), "hint")
            } else {
                (Color32::from_rgb(70, 40, 46), RED(), "error")
            };
            egui::Frame::new().fill(bg).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(format!("line {} ({tag}): {}", d.line, d.message)).color(fg).monospace());
            });
        }

        // ---- the editor itself
        let font_size = self.font_size;
        let smooth = self.smooth_caret;
        let cstyle = self.cursor;
        let CodeEditor { tabs, active, caret, hl_cache, pending_cursor, scroll_to_caret, want_focus, line_col, suggest_sel, suggest_dismissed, suggest_armed, snippet, open_manual_req, .. } = self;
        let tab = &mut tabs[*active];
        let id = tab.id();
        if snippet.as_ref().is_some_and(|s| s.tab_path != tab.path) {
            *snippet = None;
        }
        if let Some((a, b)) = pending_cursor.take() {
            Self::set_cursor(&ctx, id, a, b);
        }
        // ---- context-aware autocomplete & snippet tab-stops (keys handled before TextEdit consumes them)
        let has_focus_now = ctx.memory(|m| m.has_focus(id));
        if is_lua && has_focus_now && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Space)) {
            *suggest_armed = true;
            *suggest_dismissed = None;
        }
        let mut accept_suggest: Option<(usize, usize, super::lua_assist::Suggestion)> = None;
        let mut active_suggest = if is_lua && has_focus_now && *suggest_armed {
            let ci = Self::cursor_of(&ctx, id).map(|r| r.primary.index).unwrap_or(0);
            let cur_len = tab.text.chars().count();
            if *suggest_dismissed == Some((ci, cur_len)) {
                None
            } else {
                *suggest_dismissed = None;
                let res = super::lua_assist::suggest(&tab.text, ci);
                res.map(|r| (ci, cur_len, r))
            }
        } else {
            None
        };
        let mut clear_active = false;
        if let Some((ci, cur_len, ref res)) = active_suggest {
            if *suggest_sel >= res.items.len() {
                *suggest_sel = 0;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                *suggest_dismissed = Some((ci, cur_len));
                *suggest_armed = false;
                *snippet = None;
                clear_active = true;
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
                *suggest_sel = (*suggest_sel + 1) % res.items.len();
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
                *suggest_sel = (*suggest_sel + res.items.len() - 1) % res.items.len();
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
                accept_suggest = Some((res.replace_start_char, ci, res.items[*suggest_sel].clone()));
                clear_active = true;
            }
        } else if has_focus_now {
            if let Some(s) = snippet.as_mut().filter(|s| s.tab_path == tab.path) {
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    *snippet = None;
                    *suggest_armed = false;
                } else if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                    *snippet = None;
                } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
                    s.current += 1;
                    if s.current < s.stops.len() {
                        let (a, b) = s.stops[s.current];
                        Self::set_cursor(&ctx, id, a, b);
                    } else {
                        Self::set_cursor(&ctx, id, s.exit_char, s.exit_char);
                        *snippet = None;
                    }
                }
            } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                *suggest_armed = false;
            }
        }
        if clear_active {
            active_suggest = None;
        }
        let nav_pressed = has_focus_now
            && (ctx.input(|i| {
                i.key_pressed(egui::Key::ArrowLeft)
                    || i.key_pressed(egui::Key::ArrowRight)
                    || i.key_pressed(egui::Key::Home)
                    || i.key_pressed(egui::Key::End)
                    || i.key_pressed(egui::Key::PageUp)
                    || i.key_pressed(egui::Key::PageDown)
            }) || (active_suggest.is_none()
                && ctx.input(|i| i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowDown))));
        if nav_pressed {
            *suggest_armed = false;
            active_suggest = None;
        }
        if let Some((start_c, end_c, item)) = accept_suggest.take() {
            *snippet = Self::apply_suggestion(&ctx, tab, start_c, end_c, &item);
            *suggest_sel = 0;
            *suggest_armed = false;
        }
        let old_len = tab.text.chars().count();
        let mut has_focus = false;

        egui::ScrollArea::both().id_salt(("code_scroll", &tab.path)).auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(8.0);
            let line_count = tab.text.lines().count().max(1) + 1;
            let char_w = ui.fonts(|f| f.glyph_width(&mono_font(font_size), '0'));
            let gutter_w = (line_count.to_string().len().max(3) as f32) * char_w + 30.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (gutter, _) = ui.allocate_exact_size(egui::vec2(gutter_w, 10.0), egui::Sense::hover());
                let bg_slot = ui.painter().add(egui::Shape::Noop);
                // egui's own caret is hidden; ours below supports line / block / underline
                ui.visuals_mut().text_cursor.stroke.color = Color32::TRANSPARENT;
                let mut layouter = |ui: &egui::Ui, text: &str, _wrap: f32| {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    std::hash::Hash::hash(text, &mut h);
                    let key = std::hash::Hasher::finish(&h);
                    let job = match hl_cache {
                        Some((k, s, job)) if *k == key && *s == font_size => job.clone(),
                        _ => {
                            let job = highlight(text, font_size);
                            *hl_cache = Some((key, font_size, job.clone()));
                            job
                        }
                    };
                    ui.fonts(|f| f.layout_job(job))
                };
                let out = egui::TextEdit::multiline(&mut tab.text)
                    .id(id)
                    .font(mono_font(font_size))
                    .code_editor()
                    .frame(false)
                    .lock_focus(true)
                    .desired_width(f32::INFINITY)
                    .desired_rows(30)
                    .layouter(&mut layouter)
                    .show(ui);
                has_focus = out.response.has_focus();
                if !has_focus || out.response.clicked() {
                    *suggest_armed = false;
                }
                if *want_focus {
                    out.response.request_focus();
                    *want_focus = false;
                }
                let galley = &out.galley;
                let gpos = out.galley_pos;

                // ---- Ctrl+Click symbol lookup (opens the built-in Manual)
                if ctx.input(|i| i.modifiers.ctrl) {
                    if let Some(hpos) = ctx.input(|i| i.pointer.hover_pos()) {
                        let grect = Rect::from_min_size(gpos, galley.size());
                        if grect.contains(hpos) {
                            let cc = galley.cursor_from_pos(hpos - gpos).ccursor.index;
                            let word = symbol_at_char(&tab.text, cc);
                            if !word.is_empty() && super::manual::has_symbol(&word) {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                let tp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("manual_link_tip")));
                                let msg = format!("Ctrl+Click: manual for '{word}'");
                                let g = tp.layout_no_wrap(msg, ui_font(14.0), TEXT());
                                let r = Rect::from_min_size(hpos + egui::vec2(12.0, 14.0), g.size() + egui::vec2(10.0, 4.0));
                                tp.rect_filled(r, 0.0, PANEL());
                                tp.rect_stroke(r, 0.0, egui::Stroke::new(1.0_f32, ACCENT()), egui::StrokeKind::Inside);
                                tp.galley(r.min + egui::vec2(5.0, 2.0), g, TEXT());
                                if ctx.input(|i| i.pointer.primary_clicked()) {
                                    *open_manual_req = Some(word);
                                }
                            }
                        }
                    }
                }

                // gutter numbers + current/error line bands
                let cursor_ci = out.cursor_range.map(|r| r.primary.ccursor.index);
                let mut cur_line = 1;
                if let Some(ci) = cursor_ci {
                    cur_line = tab.text.chars().take(ci).filter(|c| *c == '\n').count() + 1;
                    let col = ci - tab.text.chars().take(ci).collect::<String>().rfind('\n').map(|b| tab.text[..b].chars().count() + 1).unwrap_or(0);
                    *line_col = (cur_line, col + 1);
                }
                let painter = ui.painter();
                let full_w = ui.clip_rect().right();
                let mut line = 1;
                let mut new_line = true;
                let mut bands = Vec::new();
                for row in &galley.rows {
                    let r = row.rect.translate(gpos.to_vec2());
                    if new_line {
                        let is_err = diag_line == Some(line);
                        let is_cur = has_focus && line == cur_line;
                        let band = Rect::from_x_y_ranges(gutter.left()..=full_w, r.y_range());
                        if is_err {
                            let col = if diag_is_warn {
                                Color32::from_rgba_unmultiplied(230, 195, 80, 36)
                            } else {
                                Color32::from_rgba_unmultiplied(224, 108, 117, 40)
                            };
                            bands.push(egui::Shape::rect_filled(band, 0.0, col));
                        } else if is_cur && !(smooth && caret.init) {
                            bands.push(egui::Shape::rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10)));
                        }
                        painter.text(
                            egui::pos2(gutter.right() - 16.0, r.center().y),
                            egui::Align2::RIGHT_CENTER,
                            line.to_string(),
                            mono_font(font_size * 0.9),
                            if is_err {
                                if diag_is_warn { YELLOW() } else { RED() }
                            } else if line == cur_line {
                                TEXT()
                            } else {
                                Color32::from_rgb(92, 99, 112)
                            },
                        );
                    }
                    new_line = row.ends_with_newline;
                    if row.ends_with_newline {
                        line += 1;
                    }
                }
                // animated active-line highlight band glides smoothly between lines
                if has_focus && smooth && caret.init {
                    let bh = caret.height.max(font_size);
                    let band = Rect::from_min_max(
                        egui::pos2(gutter.left(), caret.band_y),
                        egui::pos2(full_w, caret.band_y + bh),
                    );
                    bands.push(egui::Shape::rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10)));
                }
                ui.painter().set(bg_slot, egui::Shape::Vec(bands));

                // Zed-style animated caret: spring head, trailing smear quad, gliding line band, breathing pulse
                if let Some(cr) = out.cursor_range {
                    let rect = galley.pos_from_cursor(&cr.primary).translate(gpos.to_vec2());
                    let target = rect.left_top();
                    let dt = ui.input(|i| i.stable_dt).min(0.05);
                    if !caret.init || caret.target.distance(target) > 1400.0 {
                        caret.head = target;
                        caret.head_vel = egui::Vec2::ZERO;
                        caret.tail = target;
                        caret.band_y = target.y;
                        caret.init = true;
                    }
                    if caret.target != target {
                        caret.idle = 0.0;
                        caret.pop = 1.0;
                    } else {
                        caret.idle += dt;
                    }
                    caret.pop = (caret.pop - dt * 7.5).max(0.0);
                    caret.target = target;
                    caret.height = rect.height().max(font_size);
                    if smooth {
                        // Snappy slightly underdamped spring for the head
                        let omega = 26.0_f32;
                        let zeta = 0.85_f32;
                        let diff = target - caret.head;
                        let acc = diff * (omega * omega) - caret.head_vel * (2.0 * zeta * omega);
                        caret.head_vel += acc * dt;
                        caret.head += caret.head_vel * dt;
                        if (target - caret.head).length() < 0.25 && caret.head_vel.length() < 1.0 {
                            caret.head = target;
                            caret.head_vel = egui::Vec2::ZERO;
                        }
                        caret.tail = caret.tail + (caret.head - caret.tail) * (1.0 - (-dt * 12.0).exp());
                        caret.band_y = caret.band_y + (target.y - caret.band_y) * (1.0 - (-dt * 22.0).exp());
                    } else {
                        caret.head = target;
                        caret.head_vel = egui::Vec2::ZERO;
                        caret.tail = target;
                        caret.band_y = target.y;
                    }
                    if *scroll_to_caret {
                        ui.scroll_to_rect(rect.expand(40.0), Some(egui::Align::Center));
                        *scroll_to_caret = false;
                    }
                    if has_focus {
                        if smooth {
                            ctx.request_repaint();
                        }
                        let h = caret.height;
                        let pulse = if !smooth {
                            // plain blink
                            if caret.idle < 0.5 || (caret.idle * 1.8) as u32 % 2 == 0 { 1.0 } else { 0.0 }
                        } else if caret.idle < 0.55 {
                            1.0
                        } else {
                            0.28 + 0.72 * (0.5 + 0.5 * ((caret.idle - 0.55) * 4.2).cos())
                        };
                        let p = ui.painter();
                        let px: f32 = if font().data.is_some() { (h / font().rows).round().max(1.0) } else { 1.0 };
                        // Oriented 4-corner smear quad from lagging tail to spring head (handles any direction)
                        let (a, b) = (caret.tail, caret.head);
                        let delta = b - a;
                        let dist = delta.length();
                        if smooth && dist > 1.2 {
                            let dir = delta / dist;
                            let perp = egui::vec2(-dir.y, dir.x);
                            let (hc, tc) = match cstyle {
                                CursorStyle::Line => (a + egui::vec2(px * 0.5, h * 0.5), b + egui::vec2(px * 0.5, h * 0.5)),
                                CursorStyle::Block => (a + egui::vec2(char_w * 0.5, h * 0.5), b + egui::vec2(char_w * 0.5, h * 0.5)),
                                CursorStyle::Underline => {
                                    let th = (2.0 * px).max(2.0);
                                    (a + egui::vec2(char_w * 0.5, h - th * 0.5), b + egui::vec2(char_w * 0.5, h - th * 0.5))
                                }
                            };
                            let (cw, ch) = match cstyle {
                                CursorStyle::Line => (2.0_f32.max(px), h),
                                CursorStyle::Block => (char_w, h),
                                CursorStyle::Underline => (char_w, (2.0 * px).max(2.0)),
                            };
                            let half_head = (perp.x.abs() * (cw * 0.5) + perp.y.abs() * (ch * 0.5)).max(1.0);
                            let half_tail = (half_head * 0.35).max(0.5);
                            // Soft outer halo quad
                            let mut halo = egui::Mesh::default();
                            halo.colored_vertex(hc - perp * (half_tail + 2.0), caret_c(0));
                            halo.colored_vertex(hc + perp * (half_tail + 2.0), caret_c(0));
                            halo.colored_vertex(tc + perp * (half_head + 2.0), caret_c(55));
                            halo.colored_vertex(tc - perp * (half_head + 2.0), caret_c(55));
                            halo.add_triangle(0, 1, 2);
                            halo.add_triangle(0, 2, 3);
                            p.add(egui::Shape::mesh(halo));
                            // Core smear quad
                            let mut core = egui::Mesh::default();
                            core.colored_vertex(hc - perp * half_tail, caret_c(0));
                            core.colored_vertex(hc + perp * half_tail, caret_c(0));
                            core.colored_vertex(tc + perp * half_head, caret_c(185));
                            core.colored_vertex(tc - perp * half_head, caret_c(185));
                            core.add_triangle(0, 1, 2);
                            core.add_triangle(0, 2, 3);
                            p.add(egui::Shape::mesh(core));
                        }
                        let glow_pad = 2.0 + 1.5 * caret.pop;
                        let glow_alpha = ((45.0 + 55.0 * caret.pop) * pulse).min(140.0) as u8;
                        match cstyle {
                            CursorStyle::Line => {
                                let head = Rect::from_min_size(b, egui::vec2(2.0_f32.max(px), h));
                                p.rect_filled(head.expand(glow_pad), 0.0, caret_c(glow_alpha));
                                p.rect_filled(head, 0.0, ACCENT().gamma_multiply(pulse));
                            }
                            CursorStyle::Underline => {
                                let th = (2.0 * px).max(2.0);
                                let head = Rect::from_min_size(egui::pos2(b.x, b.y + h - th), egui::vec2(char_w, th));
                                p.rect_filled(head.expand(glow_pad * 0.7), 0.0, caret_c(glow_alpha));
                                p.rect_filled(head, 0.0, ACCENT().gamma_multiply(pulse));
                            }
                            CursorStyle::Block => {
                                let head = Rect::from_min_size(b, egui::vec2(char_w, h));
                                p.rect_filled(head.expand(glow_pad * 0.6), 0.0, caret_c(glow_alpha));
                                p.rect_filled(head, 0.0, ACCENT().gamma_multiply(pulse));
                                // the letter under the block, in the background colour
                                if pulse > 0.5 && b.distance(target) < 1.0 {
                                    if let Some(ch) = tab.text.chars().nth(cr.primary.ccursor.index).filter(|c| !c.is_whitespace()) {
                                        p.text(b, egui::Align2::LEFT_TOP, ch, mono_font(font_size), BG());
                                    }
                                }
                            }
                        }
                    }
                }

                // auto-indent on Enter, tabs become two spaces
                if out.response.changed() {
                    *suggest_armed = true;
                    *suggest_dismissed = None;
                    if let Some(cr) = out.cursor_range {
                        let mut ci = cr.primary.ccursor.index;
                        if tab.text.contains('\t') {
                            let before = tab.text.chars().take(ci).filter(|c| *c == '\t').count();
                            tab.text = tab.text.replace('\t', "  ");
                            ci += before;
                            Self::set_cursor(&ctx, id, ci, ci);
                        }
                        let new_len = tab.text.chars().count();
                        let b = char_to_byte(&tab.text, ci);
                        if new_len == old_len + 1 && ci > 0 && tab.text[..b].ends_with('\n') {
                            let prev_start = tab.text[..b - 1].rfind('\n').map(|p| p + 1).unwrap_or(0);
                            let prev = &tab.text[prev_start..b - 1];
                            let mut indent: String = prev.chars().take_while(|c| *c == ' ').collect();
                            let t = prev.trim_end();
                            let opens = t.ends_with("then")
                                || t.ends_with(" do")
                                || t == "do"
                                || t.ends_with("else")
                                || t.ends_with('{')
                                || t.ends_with("repeat")
                                || (t.contains("function") && t.ends_with(')'));
                            if opens {
                                indent.push_str("  ");
                            }
                            if !indent.is_empty() {
                                tab.text.insert_str(b, &indent);
                                let nc = ci + indent.chars().count();
                                Self::set_cursor(&ctx, id, nc, nc);
                            }
                        }
                    }
                    if let Some(s) = snippet.as_mut().filter(|s| s.tab_path == tab.path) {
                        let cur_len = tab.text.chars().count();
                        let delta = cur_len as isize - s.last_text_len as isize;
                        if delta != 0 {
                            if let Some(stop) = s.stops.get_mut(s.current) {
                                stop.1 = (stop.1 as isize + delta).max(0) as usize;
                            }
                            for stop in s.stops.iter_mut().skip(s.current + 1) {
                                stop.0 = (stop.0 as isize + delta).max(0) as usize;
                                stop.1 = (stop.1 as isize + delta).max(0) as usize;
                            }
                            s.exit_char = (s.exit_char as isize + delta).max(0) as usize;
                            s.last_text_len = cur_len;
                        }
                    }
                }
                if let (Some(cr), Some(s)) = (out.cursor_range, snippet.as_ref().filter(|s| s.tab_path == tab.path)) {
                    if let Some(first) = s.stops.first() {
                        let p = cr.primary.ccursor.index;
                        if p < first.0 || p > s.exit_char {
                            *snippet = None;
                        }
                    }
                }
            });
        });
        // ---- floating autocomplete popup anchored below the caret
        if has_focus {
            if let Some((ci, _, res)) = active_suggest {
                let mut picked: Option<super::lua_assist::Suggestion> = None;
                let anchor = egui::pos2(
                    self.caret.target.x.min((ctx.screen_rect().right() - big(480.0, 580.0)).max(8.0)),
                    (self.caret.target.y + self.caret.height + 4.0).min((ctx.screen_rect().bottom() - 260.0).max(8.0)),
                );
                let stroke_w = if pico() { 2.0_f32 } else { 1.0_f32 };
                egui::Area::new(egui::Id::new("code_suggest_popup"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(anchor)
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(PANEL())
                            .stroke(egui::Stroke::new(stroke_w, ACCENT()))
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                let pw = big(460.0, 560.0);
                                ui.set_min_width(pw);
                                ui.set_max_width(pw);
                                let row_h = sz(14.0) + big(10.0, 12.0);
                                let kind_col_w = ui.fonts(|f| f.layout_no_wrap("setting".into(), mono_font(14.0), TEXT()).size().x) + 12.0;
                                for (i, item) in res.items.iter().enumerate() {
                                    let sel = i == self.suggest_sel;
                                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
                                    let p = ui.painter();
                                    if sel {
                                        p.rect_filled(rect, 0.0, ACCENT_DIM());
                                        p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(big(2.0, 3.0), row_h)), 0.0, ACCENT());
                                    } else if resp.hovered() {
                                        p.rect_filled(rect, 0.0, PANEL_HI());
                                    }
                                    let kind_col = match item.kind {
                                        "method" | "cam" | "fn" => CYAN(),
                                        "prop" | "setting" => GREEN(),
                                        "kw" => ACCENT(),
                                        _ => DIM(),
                                    };
                                    let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
                                    clip.text(egui::pos2(rect.left() + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, item.kind, mono_font(14.0), kind_col);
                                    clip.text(egui::pos2(rect.left() + 8.0 + kind_col_w, rect.center().y), egui::Align2::LEFT_CENTER, &item.label, mono_font(14.0), if sel { TEXT() } else { SOFT() });
                                    clip.text(egui::pos2(rect.right() - 8.0, rect.center().y), egui::Align2::RIGHT_CENTER, &item.detail, ui_font(14.0), DIM());
                                    if resp.clicked() {
                                        picked = Some(item.clone());
                                    }
                                }
                            });
                    });
                if let Some(item) = picked {
                    let tab = &mut self.tabs[self.active];
                    self.snippet = Self::apply_suggestion(&ctx, tab, res.replace_start_char, ci, &item);
                    self.suggest_sel = 0;
                    self.suggest_armed = false;
                }
            }
        }
        self.has_focus = has_focus || bar_focus;
        let _ = root;
        self.has_focus
    }
}
