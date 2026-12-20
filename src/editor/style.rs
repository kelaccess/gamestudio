//! The editor look.
//!
//! Two independent choices:
//! - the *look*: "retro" (default; PICO-8 style pixel font, chunky sizes, one screen at a time) or
//!   "clean" (Zed / VS Code style system fonts, docked or overlay panels);
//! - the *colour scheme* (PICO-8, Clean dark, Nord, Game Boy, Commodore 64, Amber / Green
//!   terminal, Sweetie 16). "Auto" picks PICO-8 for retro and Clean dark for clean.
//!
//! Colours are functions (`BG()`, `TEXT()`, ...) that read the active scheme, so everything can
//! switch at runtime. Square corners everywhere. Also home of the pixel widgets (checkbox,
//! arrows, icons) and the hover-help line used by the status bar.
#![allow(non_snake_case)]

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Rect, Response, Sense, Stroke, TextStyle, Visuals};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;

static PICO: AtomicBool = AtomicBool::new(true);
static SCHEME: AtomicUsize = AtomicUsize::new(0);
static FONT: AtomicUsize = AtomicUsize::new(1);
static SCALE: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
static PPP: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

/// Current UI zoom scale (replaces egui's blurry `zoom_factor`).
pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed)).clamp(0.6, 2.5)
}

/// Native display pixels-per-point.
pub fn ppp() -> f32 {
    f32::from_bits(PPP.load(Ordering::Relaxed)).max(0.5)
}

/// Snaps a logical point value to the nearest whole physical pixel.
fn snap_px(v: f32) -> f32 {
    let p = ppp();
    (v * p).round() / p
}

/// An editor font. Pixel fonts are crisp at sizes that are whole multiples of `rows`.
pub struct FontInfo {
    pub name: &'static str,
    /// None = the system fonts (Inter / JetBrains Mono if installed).
    pub data: Option<&'static [u8]>,
    /// Pixel rows per em.
    pub rows: f32,
    /// Pixel rows of a capital letter.
    pub caps: f32,
}

pub static FONTS: &[FontInfo] = &[
    FontInfo { name: "System", data: None, rows: 0.0, caps: 0.0 },
    FontInfo { name: "PICO-8", data: Some(include_bytes!("pixel.ttf")), rows: 7.0, caps: 5.0 },
    FontInfo { name: "Classic 5x7", data: Some(include_bytes!("pixel_classic.ttf")), rows: 10.0, caps: 7.0 },
    FontInfo { name: "Chunky 8x8", data: Some(include_bytes!("pixel_chunky.ttf")), rows: 9.0, caps: 7.0 },
    FontInfo { name: "Tall 4x8", data: Some(include_bytes!("pixel_tall.ttf")), rows: 11.0, caps: 8.0 },
    FontInfo { name: "Rounded 6x8", data: Some(include_bytes!("pixel_round.ttf")), rows: 10.0, caps: 7.0 },
    FontInfo { name: "Tiny 3x5", data: Some(include_bytes!("pixel_tiny.ttf")), rows: 8.0, caps: 5.0 },
    FontInfo { name: "Wide 7x7", data: Some(include_bytes!("pixel_wide.ttf")), rows: 10.0, caps: 7.0 },
    FontInfo { name: "Terminal 8x14", data: Some(include_bytes!("pixel_term.ttf")), rows: 14.0, caps: 10.0 },
    FontInfo { name: "Serif 7x9", data: Some(include_bytes!("pixel_serif.ttf")), rows: 12.0, caps: 9.0 },
    FontInfo { name: "Thin 5x9", data: Some(include_bytes!("pixel_thin.ttf")), rows: 12.0, caps: 9.0 },
    FontInfo { name: "Slant 5x9", data: Some(include_bytes!("pixel_slant.ttf")), rows: 12.0, caps: 9.0 },
];

/// Font by name; "" (auto) or unknown gives PICO-8 for the retro look and System for clean.
pub fn font_index(name: &str, pico_look: bool) -> usize {
    FONTS.iter().position(|f| f.name.eq_ignore_ascii_case(name)).unwrap_or(if pico_look { 1 } else { 0 })
}

pub fn font() -> &'static FontInfo {
    &FONTS[FONT.load(Ordering::Relaxed).min(FONTS.len() - 1)]
}

/// True while the retro (PICO-8 style) look is active.
pub fn pico() -> bool {
    PICO.load(Ordering::Relaxed)
}

pub const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Fixed gizmo / XYZ colours (kept the same in every scheme so the axes stay readable).
pub const AXIS: [Color32; 3] = [rgb(0xff4d5e), rgb(0x3ddc5a), rgb(0x3fa9ff)];

/// One editor colour scheme. Every colour the editor paints comes from here.
pub struct Scheme {
    pub name: &'static str,
    pub bg: Color32,
    pub panel: Color32,
    pub panel_hi: Color32,
    pub widget: Color32,
    pub hover: Color32,
    /// Text on hovered / pressed widgets.
    pub on_hover: Color32,
    pub border: Color32,
    /// Window and popup outline.
    pub stroke: Color32,
    pub text: Color32,
    pub dim: Color32,
    /// Between text and dim.
    pub soft: Color32,
    pub accent: Color32,
    pub accent_dim: Color32,
    pub cyan: Color32,
    pub green: Color32,
    pub red: Color32,
    pub yellow: Color32,
    /// Top bar and status bar.
    pub bar: Color32,
    pub bar_text: Color32,
    pub bar_dim: Color32,
    pub bar_hover: Color32,
    pub bar_off: Color32,
    /// Text field background.
    pub field: Color32,
    pub st_edit: Color32,
    pub st_play: Color32,
    pub st_pause: Color32,
    pub st_err: Color32,
    // syntax
    pub kw: Color32,
    pub string: Color32,
    pub number: Color32,
    pub comment: Color32,
    pub api: Color32,
    pub func: Color32,
    pub self_: Color32,
    pub op: Color32,
    pub plain: Color32,
}

pub static SCHEMES: &[Scheme] = &[
    Scheme {
        name: "PICO-8",
       
        bg: rgb(0x1d2b53),
        panel: rgb(0x111d35),
        panel_hi: rgb(0x2b3b6e),
        widget: rgb(0x5f574f),
        hover: rgb(0x83769c),
        on_hover: rgb(0xfff1e8),
        border: rgb(0x000000),
        stroke: rgb(0x83769c),
        text: rgb(0xfff1e8),
        dim: rgb(0x83769c),
        soft: rgb(0xc2c3c7),
        accent: rgb(0xff77a8),
        accent_dim: rgb(0x7e2553),
        cyan: rgb(0x29adff),
        green: rgb(0x00e436),
        red: rgb(0xff004d),
        yellow: rgb(0xffec27),
        bar: rgb(0xff004d),
        bar_text: rgb(0xfff1e8),
        bar_dim: rgb(0xffccaa),
        bar_hover: rgb(0x7e2553),
        bar_off: rgb(0x7e2553),
        field: rgb(0x000000),
        st_edit: rgb(0x7e2553),
        st_play: rgb(0x008751),
        st_pause: rgb(0xab5236),
        st_err: rgb(0x000000),
        kw: rgb(0xff77a8),
        string: rgb(0x29adff),
        number: rgb(0xffccaa),
        comment: rgb(0x83769c),
        api: rgb(0x00e436),
        func: rgb(0xffec27),
        self_: rgb(0xffa300),
        op: rgb(0xc2c3c7),
        plain: rgb(0xfff1e8),
    },
    Scheme {
        name: "Clean dark",
       
        bg: rgb(0x23262d),
        panel: rgb(0x2a2e36),
        panel_hi: rgb(0x323741),
        widget: rgb(0x373c47),
        hover: rgb(0x3f4552),
        on_hover: rgb(0xffffff),
        border: rgb(0x1e2127),
        stroke: rgb(0x1e2127),
        text: rgb(0xdce0e5),
        dim: rgb(0x8c93a0),
        soft: rgb(0xaab0bb),
        accent: rgb(0x74ade8),
        accent_dim: rgb(0x2d4868),
        cyan: rgb(0x61afef),
        green: rgb(0x98c379),
        red: rgb(0xe06c75),
        yellow: rgb(0xe5c07b),
        bar: rgb(0x2a2e36),
        bar_text: rgb(0xdce0e5),
        bar_dim: rgb(0x8c93a0),
        bar_hover: rgb(0x3f4552),
        bar_off: rgb(0x555b68),
        field: rgb(0x23262d),
        st_edit: rgb(0x2d4868),
        st_play: rgb(0x3e603c),
        st_pause: rgb(0x6e5a2d),
        st_err: rgb(0x783038),
        kw: rgb(0xc678dd),
        string: rgb(0x98c379),
        number: rgb(0xd19a66),
        comment: rgb(0x6e7685),
        api: rgb(0x56b6c2),
        func: rgb(0x61afef),
        self_: rgb(0xe06c75),
        op: rgb(0xabb2bf),
        plain: rgb(0xdce0e5),
    },
    Scheme {
        name: "Nord",
       
        bg: rgb(0x2e3440),
        panel: rgb(0x3b4252),
        panel_hi: rgb(0x434c5e),
        widget: rgb(0x434c5e),
        hover: rgb(0x4c566a),
        on_hover: rgb(0xeceff4),
        border: rgb(0x272c36),
        stroke: rgb(0x272c36),
        text: rgb(0xeceff4),
        dim: rgb(0x8d99ae),
        soft: rgb(0xd8dee9),
        accent: rgb(0x88c0d0),
        accent_dim: rgb(0x3e5266),
        cyan: rgb(0x81a1c1),
        green: rgb(0xa3be8c),
        red: rgb(0xbf616a),
        yellow: rgb(0xebcb8b),
        bar: rgb(0x3b4252),
        bar_text: rgb(0xeceff4),
        bar_dim: rgb(0x8d99ae),
        bar_hover: rgb(0x4c566a),
        bar_off: rgb(0x616e88),
        field: rgb(0x2e3440),
        st_edit: rgb(0x5e81ac),
        st_play: rgb(0x4f6b45),
        st_pause: rgb(0x8a7140),
        st_err: rgb(0x8f3f47),
        kw: rgb(0x81a1c1),
        string: rgb(0xa3be8c),
        number: rgb(0xb48ead),
        comment: rgb(0x616e88),
        api: rgb(0x88c0d0),
        func: rgb(0x8fbcbb),
        self_: rgb(0xd08770),
        op: rgb(0xd8dee9),
        plain: rgb(0xd8dee9),
    },
    Scheme {
        name: "Game Boy",
       
        bg: rgb(0x0f380f),
        panel: rgb(0x0a2c0a),
        panel_hi: rgb(0x306230),
        widget: rgb(0x306230),
        hover: rgb(0x8bac0f),
        on_hover: rgb(0x0f380f),
        border: rgb(0x051f05),
        stroke: rgb(0x8bac0f),
        text: rgb(0x9bbc0f),
        dim: rgb(0x5f8a1c),
        soft: rgb(0x8bac0f),
        accent: rgb(0xc4e04a),
        accent_dim: rgb(0x306230),
        cyan: rgb(0x8bac0f),
        green: rgb(0x9bbc0f),
        red: rgb(0xd8f070),
        yellow: rgb(0xc4e04a),
        bar: rgb(0x8bac0f),
        bar_text: rgb(0x0f380f),
        bar_dim: rgb(0x306230),
        bar_hover: rgb(0x9bbc0f),
        bar_off: rgb(0x306230),
        field: rgb(0x051f05),
        st_edit: rgb(0x306230),
        st_play: rgb(0x0f380f),
        st_pause: rgb(0x306230),
        st_err: rgb(0x0f380f),
        kw: rgb(0xc4e04a),
        string: rgb(0x8bac0f),
        number: rgb(0x8bac0f),
        comment: rgb(0x4f7a1c),
        api: rgb(0xc4e04a),
        func: rgb(0xb0d030),
        self_: rgb(0x8bac0f),
        op: rgb(0x7a9a18),
        plain: rgb(0x9bbc0f),
    },
    Scheme {
        name: "Commodore 64",
       
        bg: rgb(0x40318d),
        panel: rgb(0x352879),
        panel_hi: rgb(0x4a3a9e),
        widget: rgb(0x50419d),
        hover: rgb(0x6c5eb5),
        on_hover: rgb(0xffffff),
        border: rgb(0x241a5e),
        stroke: rgb(0x7869c4),
        text: rgb(0xb0a8f8),
        dim: rgb(0x8578d0),
        soft: rgb(0x9a90e8),
        accent: rgb(0x9ad284),
        accent_dim: rgb(0x5a4aa8),
        cyan: rgb(0x70a4b2),
        green: rgb(0x9ad284),
        red: rgb(0xe07a6a),
        yellow: rgb(0xb8c76f),
        bar: rgb(0x7869c4),
        bar_text: rgb(0xffffff),
        bar_dim: rgb(0x241a5e),
        bar_hover: rgb(0x9a8de0),
        bar_off: rgb(0x4a3a9e),
        field: rgb(0x2a1f6e),
        st_edit: rgb(0x241a5e),
        st_play: rgb(0x588d43),
        st_pause: rgb(0x6f4f25),
        st_err: rgb(0x68372b),
        kw: rgb(0xffffff),
        string: rgb(0x9ad284),
        number: rgb(0xb8c76f),
        comment: rgb(0x7d72c8),
        api: rgb(0x70a4b2),
        func: rgb(0xe0d080),
        self_: rgb(0xe07a6a),
        op: rgb(0x9a90e8),
        plain: rgb(0xc8c2ff),
    },
    Scheme {
        name: "Amber terminal",
       
        bg: rgb(0x140c00),
        panel: rgb(0x0c0700),
        panel_hi: rgb(0x2a1a00),
        widget: rgb(0x3a2400),
        hover: rgb(0x5a3800),
        on_hover: rgb(0xffcc66),
        border: rgb(0x000000),
        stroke: rgb(0x7a4a00),
        text: rgb(0xffb000),
        dim: rgb(0x9a6600),
        soft: rgb(0xd08f10),
        accent: rgb(0xffd060),
        accent_dim: rgb(0x4a2e00),
        cyan: rgb(0xffcc66),
        green: rgb(0xffb000),
        red: rgb(0xff6a20),
        yellow: rgb(0xffe080),
        bar: rgb(0xffb000),
        bar_text: rgb(0x140c00),
        bar_dim: rgb(0x4a2e00),
        bar_hover: rgb(0xffd060),
        bar_off: rgb(0x7a4a00),
        field: rgb(0x080500),
        st_edit: rgb(0x4a2e00),
        st_play: rgb(0x6a4a00),
        st_pause: rgb(0x5a3800),
        st_err: rgb(0x7a1a00),
        kw: rgb(0xffd060),
        string: rgb(0xff9a20),
        number: rgb(0xffe0a0),
        comment: rgb(0x8a5a00),
        api: rgb(0xffc040),
        func: rgb(0xffe080),
        self_: rgb(0xff8030),
        op: rgb(0xd08f10),
        plain: rgb(0xffb000),
    },
    Scheme {
        name: "Green terminal",
       
        bg: rgb(0x001400),
        panel: rgb(0x000c00),
        panel_hi: rgb(0x002a00),
        widget: rgb(0x003800),
        hover: rgb(0x005a10),
        on_hover: rgb(0x99ff99),
        border: rgb(0x000000),
        stroke: rgb(0x0a7a2a),
        text: rgb(0x33ff66),
        dim: rgb(0x1a9a3a),
        soft: rgb(0x2ad050),
        accent: rgb(0x99ff99),
        accent_dim: rgb(0x004a10),
        cyan: rgb(0x66ffcc),
        green: rgb(0x33ff66),
        red: rgb(0xff6655),
        yellow: rgb(0xccff66),
        bar: rgb(0x33ff66),
        bar_text: rgb(0x001400),
        bar_dim: rgb(0x004a10),
        bar_hover: rgb(0x99ff99),
        bar_off: rgb(0x0a7a2a),
        field: rgb(0x000800),
        st_edit: rgb(0x004a10),
        st_play: rgb(0x006a20),
        st_pause: rgb(0x4a4a00),
        st_err: rgb(0x6a1010),
        kw: rgb(0x99ff99),
        string: rgb(0x66ffcc),
        number: rgb(0xccff99),
        comment: rgb(0x1a8a3a),
        api: rgb(0x66ff99),
        func: rgb(0xb0ffb0),
        self_: rgb(0x99ffcc),
        op: rgb(0x2ad050),
        plain: rgb(0x33ff66),
    },
    Scheme {
        name: "Sweetie 16",
       
        bg: rgb(0x1a1c2c),
        panel: rgb(0x13141f),
        panel_hi: rgb(0x333c57),
        widget: rgb(0x333c57),
        hover: rgb(0x566c86),
        on_hover: rgb(0xf4f4f4),
        border: rgb(0x0d0e16),
        stroke: rgb(0x566c86),
        text: rgb(0xf4f4f4),
        dim: rgb(0x94b0c2),
        soft: rgb(0xc0d0dc),
        accent: rgb(0x73eff7),
        accent_dim: rgb(0x29366f),
        cyan: rgb(0x41a6f6),
        green: rgb(0xa7f070),
        red: rgb(0xb13e53),
        yellow: rgb(0xffcd75),
        bar: rgb(0x5d275d),
        bar_text: rgb(0xf4f4f4),
        bar_dim: rgb(0xffcd75),
        bar_hover: rgb(0xb13e53),
        bar_off: rgb(0x8a4a8a),
        field: rgb(0x0d0e16),
        st_edit: rgb(0x29366f),
        st_play: rgb(0x257179),
        st_pause: rgb(0xef7d57),
        st_err: rgb(0xb13e53),
        kw: rgb(0xef7d57),
        string: rgb(0xa7f070),
        number: rgb(0xffcd75),
        comment: rgb(0x566c86),
        api: rgb(0x73eff7),
        func: rgb(0x41a6f6),
        self_: rgb(0xb13e53),
        op: rgb(0x94b0c2),
        plain: rgb(0xf4f4f4),
    },
    Scheme {
        name: "Dracula",
       
        bg: rgb(0x282a36),
        panel: rgb(0x21222c),
        panel_hi: rgb(0x343746),
        widget: rgb(0x44475a),
        hover: rgb(0x565b78),
        on_hover: rgb(0xf8f8f2),
        border: rgb(0x191a21),
        stroke: rgb(0x383a4c),
        text: rgb(0xf8f8f2),
        dim: rgb(0x7b83a8),
        soft: rgb(0xbfc2d6),
        accent: rgb(0xbd93f9),
        accent_dim: rgb(0x4b3f72),
        cyan: rgb(0x8be9fd),
        green: rgb(0x50fa7b),
        red: rgb(0xff5555),
        yellow: rgb(0xf1fa8c),
        bar: rgb(0x191a21),
        bar_text: rgb(0xf8f8f2),
        bar_dim: rgb(0x9f9f9e),
        bar_hover: rgb(0x3a3b40),
        bar_off: rgb(0x5c5d60),
        field: rgb(0x1e2028),
        st_edit: rgb(0x4b3f72),
        st_play: rgb(0x206431),
        st_pause: rgb(0x606438),
        st_err: rgb(0x802a2a),
        kw: rgb(0xff79c6),
        string: rgb(0x50fa7b),
        number: rgb(0xffb86c),
        comment: rgb(0x6272a4),
        api: rgb(0x8be9fd),
        func: rgb(0xbd93f9),
        self_: rgb(0xff5555),
        op: rgb(0xbfc2d6),
        plain: rgb(0xf8f8f2),
    },
    Scheme {
        name: "Gruvbox",
       
        bg: rgb(0x282828),
        panel: rgb(0x1d2021),
        panel_hi: rgb(0x3c3836),
        widget: rgb(0x3c3836),
        hover: rgb(0x504945),
        on_hover: rgb(0xebdbb2),
        border: rgb(0x141617),
        stroke: rgb(0x32302e),
        text: rgb(0xebdbb2),
        dim: rgb(0x928374),
        soft: rgb(0xd5c4a1),
        accent: rgb(0xfabd2f),
        accent_dim: rgb(0x665c54),
        cyan: rgb(0x83a598),
        green: rgb(0xb8bb26),
        red: rgb(0xfb4934),
        yellow: rgb(0xfabd2f),
        bar: rgb(0x1d2021),
        bar_text: rgb(0xebdbb2),
        bar_dim: rgb(0x999078),
        bar_hover: rgb(0x3c3c37),
        bar_off: rgb(0x5b584c),
        field: rgb(0x1e1e1e),
        st_edit: rgb(0x665c54),
        st_play: rgb(0x4a4b0f),
        st_pause: rgb(0x644c13),
        st_err: rgb(0x7e241a),
        kw: rgb(0xd3869b),
        string: rgb(0xb8bb26),
        number: rgb(0xfe8019),
        comment: rgb(0x928374),
        api: rgb(0x83a598),
        func: rgb(0xfabd2f),
        self_: rgb(0xfb4934),
        op: rgb(0xd5c4a1),
        plain: rgb(0xebdbb2),
    },
    Scheme {
        name: "Solarized Dark",
       
        bg: rgb(0x002b36),
        panel: rgb(0x073642),
        panel_hi: rgb(0x0d4250),
        widget: rgb(0x0d4250),
        hover: rgb(0x1a5566),
        on_hover: rgb(0x93a1a1),
        border: rgb(0x00212b),
        stroke: rgb(0x0d3b48),
        text: rgb(0x93a1a1),
        dim: rgb(0x657b83),
        soft: rgb(0x839496),
        accent: rgb(0x268bd2),
        accent_dim: rgb(0x1a4f6a),
        cyan: rgb(0x2aa198),
        green: rgb(0x859900),
        red: rgb(0xdc322f),
        yellow: rgb(0xb58900),
        bar: rgb(0x073642),
        bar_text: rgb(0x93a1a1),
        bar_dim: rgb(0x5b767b),
        bar_hover: rgb(0x1c4650),
        bar_off: rgb(0x31565e),
        field: rgb(0x002028),
        st_edit: rgb(0x1a4f6a),
        st_play: rgb(0x353d00),
        st_pause: rgb(0x483700),
        st_err: rgb(0x6e1918),
        kw: rgb(0x6c71c4),
        string: rgb(0x859900),
        number: rgb(0xcb4b16),
        comment: rgb(0x586e75),
        api: rgb(0x2aa198),
        func: rgb(0x268bd2),
        self_: rgb(0xdc322f),
        op: rgb(0x839496),
        plain: rgb(0x93a1a1),
    },
    Scheme {
        name: "Monokai",
       
        bg: rgb(0x272822),
        panel: rgb(0x1e1f1c),
        panel_hi: rgb(0x3e3d32),
        widget: rgb(0x3e3d32),
        hover: rgb(0x49483e),
        on_hover: rgb(0xf8f8f2),
        border: rgb(0x171814),
        stroke: rgb(0x303029),
        text: rgb(0xf8f8f2),
        dim: rgb(0x90908a),
        soft: rgb(0xcfcfc2),
        accent: rgb(0xa6e22e),
        accent_dim: rgb(0x4a5a1e),
        cyan: rgb(0x66d9ef),
        green: rgb(0xa6e22e),
        red: rgb(0xf92672),
        yellow: rgb(0xe6db74),
        bar: rgb(0x1e1f1c),
        bar_text: rgb(0xf8f8f2),
        bar_dim: rgb(0xa1a19c),
        bar_hover: rgb(0x3f403c),
        bar_off: rgb(0x5f605c),
        field: rgb(0x1d1e1a),
        st_edit: rgb(0x4a5a1e),
        st_play: rgb(0x425a12),
        st_pause: rgb(0x5c582e),
        st_err: rgb(0x7c1339),
        kw: rgb(0xf92672),
        string: rgb(0xa6e22e),
        number: rgb(0xfd971f),
        comment: rgb(0x75715e),
        api: rgb(0x66d9ef),
        func: rgb(0xe6db74),
        self_: rgb(0xf92672),
        op: rgb(0xcfcfc2),
        plain: rgb(0xf8f8f2),
    },
    Scheme {
        name: "Catppuccin",
       
        bg: rgb(0x1e1e2e),
        panel: rgb(0x181825),
        panel_hi: rgb(0x313244),
        widget: rgb(0x313244),
        hover: rgb(0x45475a),
        on_hover: rgb(0xcdd6f4),
        border: rgb(0x11111b),
        stroke: rgb(0x2b2c3a),
        text: rgb(0xcdd6f4),
        dim: rgb(0x7f849c),
        soft: rgb(0xbac2de),
        accent: rgb(0xcba6f7),
        accent_dim: rgb(0x45386a),
        cyan: rgb(0x89dceb),
        green: rgb(0xa6e3a1),
        red: rgb(0xf38ba8),
        yellow: rgb(0xf9e2af),
        bar: rgb(0x181825),
        bar_text: rgb(0xcdd6f4),
        bar_dim: rgb(0x858aa1),
        bar_hover: rgb(0x333444),
        bar_off: rgb(0x4e5163),
        field: rgb(0x161622),
        st_edit: rgb(0x45386a),
        st_play: rgb(0x425b40),
        st_pause: rgb(0x645a46),
        st_err: rgb(0x7a4654),
        kw: rgb(0xcba6f7),
        string: rgb(0xa6e3a1),
        number: rgb(0xfab387),
        comment: rgb(0x6c7086),
        api: rgb(0x89dceb),
        func: rgb(0xf9e2af),
        self_: rgb(0xf38ba8),
        op: rgb(0xbac2de),
        plain: rgb(0xcdd6f4),
    },
    Scheme {
        name: "Tokyo Night",
       
        bg: rgb(0x1a1b26),
        panel: rgb(0x16161e),
        panel_hi: rgb(0x292e42),
        widget: rgb(0x292e42),
        hover: rgb(0x3b4261),
        on_hover: rgb(0xc0caf5),
        border: rgb(0x101014),
        stroke: rgb(0x26293a),
        text: rgb(0xc0caf5),
        dim: rgb(0x737aa2),
        soft: rgb(0xa9b1d6),
        accent: rgb(0x7aa2f7),
        accent_dim: rgb(0x2e3c64),
        cyan: rgb(0x7dcfff),
        green: rgb(0x9ece6a),
        red: rgb(0xf7768e),
        yellow: rgb(0xe0af68),
        bar: rgb(0x16161e),
        bar_text: rgb(0xc0caf5),
        bar_dim: rgb(0x7c829f),
        bar_hover: rgb(0x30313e),
        bar_off: rgb(0x494c5e),
        field: rgb(0x14141c),
        st_edit: rgb(0x2e3c64),
        st_play: rgb(0x3f522a),
        st_pause: rgb(0x5a462a),
        st_err: rgb(0x7c3b47),
        kw: rgb(0xbb9af7),
        string: rgb(0x9ece6a),
        number: rgb(0xff9e64),
        comment: rgb(0x565f89),
        api: rgb(0x7dcfff),
        func: rgb(0x7aa2f7),
        self_: rgb(0xf7768e),
        op: rgb(0xa9b1d6),
        plain: rgb(0xc0caf5),
    },
    Scheme {
        name: "Vaporwave",
       
        bg: rgb(0x241734),
        panel: rgb(0x1a0f28),
        panel_hi: rgb(0x3a2357),
        widget: rgb(0x3a2357),
        hover: rgb(0x5c2d82),
        on_hover: rgb(0xf0e6ff),
        border: rgb(0x12091d),
        stroke: rgb(0x371b50),
        text: rgb(0xf0e6ff),
        dim: rgb(0x9a7fc0),
        soft: rgb(0xc9b3ea),
        accent: rgb(0xff71ce),
        accent_dim: rgb(0x6a2a6e),
        cyan: rgb(0x01cdfe),
        green: rgb(0x05ffa1),
        red: rgb(0xff6b8b),
        yellow: rgb(0xfffb96),
        bar: rgb(0xff71ce),
        bar_text: rgb(0x241734),
        bar_dim: rgb(0x6a2a6e),
        bar_hover: rgb(0x01cdfe),
        bar_off: rgb(0xbd56a0),
        field: rgb(0x1b1127),
        st_edit: rgb(0x6a2a6e),
        st_play: rgb(0x026640),
        st_pause: rgb(0x66643c),
        st_err: rgb(0x803646),
        kw: rgb(0xb967ff),
        string: rgb(0x05ffa1),
        number: rgb(0xffb26b),
        comment: rgb(0x8a6fb0),
        api: rgb(0x01cdfe),
        func: rgb(0xff71ce),
        self_: rgb(0xff6b8b),
        op: rgb(0xc9b3ea),
        plain: rgb(0xf0e6ff),
    },
    Scheme {
        name: "Matrix",
       
        bg: rgb(0x000000),
        panel: rgb(0x020a02),
        panel_hi: rgb(0x0a2a0a),
        widget: rgb(0x0a2a0a),
        hover: rgb(0x0f4a0f),
        on_hover: rgb(0x00ff41),
        border: rgb(0x000000),
        stroke: rgb(0x082508),
        text: rgb(0x00ff41),
        dim: rgb(0x008f11),
        soft: rgb(0x00c832),
        accent: rgb(0xaaffaa),
        accent_dim: rgb(0x0a4a1a),
        cyan: rgb(0x66ffaa),
        green: rgb(0x00ff41),
        red: rgb(0xff5050),
        yellow: rgb(0xccff66),
        bar: rgb(0x003b00),
        bar_text: rgb(0x00ff41),
        bar_dim: rgb(0x00b127),
        bar_hover: rgb(0x00580a),
        bar_off: rgb(0x007614),
        field: rgb(0x000000),
        st_edit: rgb(0x0a4a1a),
        st_play: rgb(0x00661a),
        st_pause: rgb(0x526629),
        st_err: rgb(0x802828),
        kw: rgb(0x66ff99),
        string: rgb(0x00ff41),
        number: rgb(0x99ff66),
        comment: rgb(0x007a1a),
        api: rgb(0x66ffaa),
        func: rgb(0xaaffaa),
        self_: rgb(0xff5050),
        op: rgb(0x00c832),
        plain: rgb(0x00ff41),
    },
    Scheme {
        name: "Ocean",
       
        bg: rgb(0x0f1c2e),
        panel: rgb(0x0b1624),
        panel_hi: rgb(0x1b2d45),
        widget: rgb(0x1b2d45),
        hover: rgb(0x27405f),
        on_hover: rgb(0xd6e6f5),
        border: rgb(0x08101c),
        stroke: rgb(0x18283e),
        text: rgb(0xd6e6f5),
        dim: rgb(0x7891ad),
        soft: rgb(0xa9c1d8),
        accent: rgb(0x4fd1c5),
        accent_dim: rgb(0x1d4f5a),
        cyan: rgb(0x63b3ed),
        green: rgb(0x68d391),
        red: rgb(0xfc8181),
        yellow: rgb(0xf6e05e),
        bar: rgb(0x145a70),
        bar_text: rgb(0xe6f6ff),
        bar_dim: rgb(0x92b8c6),
        bar_hover: rgb(0x316f84),
        bar_off: rgb(0x53899b),
        field: rgb(0x0b1522),
        st_edit: rgb(0x1d4f5a),
        st_play: rgb(0x2a543a),
        st_pause: rgb(0x625a26),
        st_err: rgb(0x7e4040),
        kw: rgb(0x9f7aea),
        string: rgb(0x68d391),
        number: rgb(0xf6ad55),
        comment: rgb(0x5a7290),
        api: rgb(0x63b3ed),
        func: rgb(0x4fd1c5),
        self_: rgb(0xfc8181),
        op: rgb(0xa9c1d8),
        plain: rgb(0xd6e6f5),
    },
    Scheme {
        name: "Forest",
       
        bg: rgb(0x1e2a1e),
        panel: rgb(0x172117),
        panel_hi: rgb(0x2b3a2b),
        widget: rgb(0x2f3f2f),
        hover: rgb(0x3e523e),
        on_hover: rgb(0xdfe8d0),
        border: rgb(0x111a11),
        stroke: rgb(0x283628),
        text: rgb(0xdfe8d0),
        dim: rgb(0x8a9c7f),
        soft: rgb(0xb8c7a8),
        accent: rgb(0xa3d977),
        accent_dim: rgb(0x3d5a2a),
        cyan: rgb(0x7fc8b0),
        green: rgb(0xa3d977),
        red: rgb(0xe07a5f),
        yellow: rgb(0xe9c46a),
        bar: rgb(0x2d4a22),
        bar_text: rgb(0xe9f5d8),
        bar_dim: rgb(0x9eb18f),
        bar_hover: rgb(0x48623c),
        bar_off: rgb(0x657d59),
        field: rgb(0x162016),
        st_edit: rgb(0x3d5a2a),
        st_play: rgb(0x415730),
        st_pause: rgb(0x5d4e2a),
        st_err: rgb(0x703d30),
        kw: rgb(0xb39ddb),
        string: rgb(0xa3d977),
        number: rgb(0xf4a261),
        comment: rgb(0x6f8566),
        api: rgb(0x7fc8b0),
        func: rgb(0xe9c46a),
        self_: rgb(0xe07a5f),
        op: rgb(0xb8c7a8),
        plain: rgb(0xdfe8d0),
    },
    Scheme {
        name: "Coffee",
       
        bg: rgb(0x2b211c),
        panel: rgb(0x231a16),
        panel_hi: rgb(0x3a2d26),
        widget: rgb(0x3e3029),
        hover: rgb(0x54423a),
        on_hover: rgb(0xeadbc8),
        border: rgb(0x1a1310),
        stroke: rgb(0x372a25),
        text: rgb(0xeadbc8),
        dim: rgb(0x9c8574),
        soft: rgb(0xc8b4a0),
        accent: rgb(0xd4a373),
        accent_dim: rgb(0x5c4330),
        cyan: rgb(0x8fb8b0),
        green: rgb(0xa7c080),
        red: rgb(0xd9776b),
        yellow: rgb(0xe6c384),
        bar: rgb(0x4a3428),
        bar_text: rgb(0xf5e6d3),
        bar_dim: rgb(0xb19f8f),
        bar_hover: rgb(0x624d40),
        bar_off: rgb(0x7d695b),
        field: rgb(0x201915),
        st_edit: rgb(0x5c4330),
        st_play: rgb(0x434d33),
        st_pause: rgb(0x5c4e35),
        st_err: rgb(0x6c3c36),
        kw: rgb(0xc39bd3),
        string: rgb(0xa7c080),
        number: rgb(0xe0a36b),
        comment: rgb(0x7f6a5c),
        api: rgb(0x8fb8b0),
        func: rgb(0xd4a373),
        self_: rgb(0xd9776b),
        op: rgb(0xc8b4a0),
        plain: rgb(0xeadbc8),
    },
    Scheme {
        name: "Cute",
       
        bg: rgb(0xfff5f8),
        panel: rgb(0xfde8f0),
        panel_hi: rgb(0xf8d4e3),
        widget: rgb(0xf5c9dc),
        hover: rgb(0xf0b2cc),
        on_hover: rgb(0x4a2c40),
        border: rgb(0xe5b7cb),
        stroke: rgb(0xdba0ba),
        text: rgb(0x4a2c40),
        dim: rgb(0x8c627d),
        soft: rgb(0x6e4761),
        accent: rgb(0xff6fa5),
        accent_dim: rgb(0xf7cfe0),
        cyan: rgb(0x2a8c9e),
        green: rgb(0x3a8c62),
        red: rgb(0xc9426b),
        yellow: rgb(0xb87620),
        bar: rgb(0xf7bfd4),
        bar_text: rgb(0x4a2c40),
        bar_dim: rgb(0x7a4e68),
        bar_hover: rgb(0xf2a6c4),
        bar_off: rgb(0xb07c96),
        field: rgb(0xffffff),
        st_edit: rgb(0xe8bfd8),
        st_play: rgb(0xbde8d2),
        st_pause: rgb(0xfce1b8),
        st_err: rgb(0xf7bac8),
        kw: rgb(0xc22b6d),
        string: rgb(0x1f826b),
        number: rgb(0x5b4ca8),
        comment: rgb(0x9a758c),
        api: rgb(0x7e42a6),
        func: rgb(0xc74d42),
        self_: rgb(0xb53c6a),
        op: rgb(0x7d566f),
        plain: rgb(0x4a2c40),
    },
];

/// The active scheme.
pub fn scheme() -> &'static Scheme {
    &SCHEMES[SCHEME.load(Ordering::Relaxed).min(SCHEMES.len() - 1)]
}

/// Index of a scheme by name; "" (auto) or unknown names give PICO-8 for retro, Clean dark for clean.
pub fn scheme_index(name: &str, pico_look: bool) -> usize {
    SCHEMES.iter().position(|s| s.name.eq_ignore_ascii_case(name)).unwrap_or(if pico_look { 0 } else { 1 })
}

macro_rules! role {
    ($($(#[$m:meta])* $name:ident => $field:ident;)*) => {
        $( $(#[$m])* pub fn $name() -> Color32 { scheme().$field } )*
    };
}

role! {
    /// Editor / scene background (the "document" area).
    BG => bg;
    /// Side bars and panels.
    PANEL => panel;
    /// Raised things: popups, active tab, hovered rows.
    PANEL_HI => panel_hi;
    HOVER => hover;
    ON_HOVER => on_hover;
    BORDER => border;
    STROKE => stroke;
    TEXT => text;
    DIM => dim;
    SOFT => soft;
    ACCENT => accent;
    /// Selection background.
    ACCENT_DIM => accent_dim;
    CYAN => cyan;
    GREEN => green;
    RED => red;
    YELLOW => yellow;
    /// Top bar and status bar.
    BAR => bar;
    BAR_TEXT => bar_text;
    /// Secondary text on the bars.
    BAR_DIM => bar_dim;
    BAR_HOVER => bar_hover;
    BAR_OFF => bar_off;
    FIELD => field;
}

/// Font size snapped to the physical pixel grid. For pixel fonts, sizes are whole multiples of
/// `rows` in physical pixels (so every font pixel lands cleanly on screen pixels at any zoom).
/// System fonts are rounded to whole physical pixels.
pub fn sz(s: f32) -> f32 {
    sz_for(font(), s)
}

/// `sz` for a given font (font previews are sized for their own pixel grid).
pub fn sz_for(f: &FontInfo, s: f32) -> f32 {
    let sc = scale();
    let p = ppp();
    if f.data.is_none() {
        return (s * sc * p).round().max(8.0) / p;
    }
    let base = if s < 12.0 {
        10.0
    } else if s < 20.0 {
        15.0
    } else {
        20.0
    };
    let target_px = base * sc * p;
    let mult = (target_px / f.caps).round().max(1.0);
    (mult * f.rows) / p
}

/// The one text size of the editor UI: every label, button, menu, heading and hint uses it.
pub const TEXT_SIZE: f32 = 15.0;

/// The editor font at the UI text size.
pub fn ui_font() -> FontId {
    FontId::proportional(sz(TEXT_SIZE))
}

/// The monospace editor font at the UI text size (numbers, paths, details).
pub fn mono_font() -> FontId {
    FontId::monospace(sz(TEXT_SIZE))
}

/// The code editor font at its own size (Preferences > code size).
pub fn code_font(size: f32) -> FontId {
    FontId::monospace(sz(size))
}

/// The pixel font in any look (boot screen). Use multiples of 7 for crisp pixels.
pub fn pixel_font(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("pixel".into()))
}

/// A size that grows a little in the retro look (bars, rows) because the pixel text is bigger,
/// scaled crisply by the current UI zoom.
pub fn big(clean: f32, pico_: f32) -> f32 {
    ((if pico() { pico_ } else { clean }) * scale()).round()
}


/// Proportional / monospace font candidates (first one found wins; egui's built-in fonts otherwise).
const UI_FONTS: &[&str] = &[
    "/usr/share/fonts/rsms-inter/Inter-Regular.otf",
    "/usr/share/fonts/inter/Inter-Regular.ttf",
    "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/open-sans/OpenSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
];
const MONO_FONTS: &[&str] = &[
    "/usr/share/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf",
    "/usr/share/fonts/fira-code/FiraCode-Regular.ttf",
    "/usr/share/fonts/truetype/firacode/FiraCode-Regular.ttf",
    "/usr/share/fonts/source-foundry-hack/Hack-Regular.ttf",
    "/usr/share/fonts/truetype/hack/Hack-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
];

fn first_font(list: &[&str]) -> Option<Vec<u8>> {
    list.iter().find_map(|p| std::fs::read(p).ok())
}

/// A pixel font for everything, or nicer system fonts if present. egui's built-ins stay as
/// fallbacks for missing glyphs, and the PICO-8 font is always available as "pixel".
pub fn load_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("pixel".into(), Arc::new(FontData::from_static(FONTS[1].data.unwrap())));
    let mut pixel_fam = vec!["pixel".to_string()];
    pixel_fam.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("pixel".into()), pixel_fam);
    for f in FONTS.iter().skip(1) {
        if let Some(data) = f.data {
            fonts.font_data.insert(f.name.into(), Arc::new(FontData::from_static(data)));
            let mut fam = vec![f.name.to_string()];
            fam.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
            fonts.families.insert(FontFamily::Name(f.name.into()), fam);
        }
    }
    if let Some(data) = font().data {
        fonts.font_data.insert("editor".into(), Arc::new(FontData::from_static(data)));
        for fam in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().insert(0, "editor".into());
        }
    } else {
        if let Some(data) = first_font(UI_FONTS) {
            fonts.font_data.insert("ui".into(), Arc::new(FontData::from_owned(data)));
            fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "ui".into());
        }
        if let Some(data) = first_font(MONO_FONTS) {
            fonts.font_data.insert("mono".into(), Arc::new(FontData::from_owned(data)));
            fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
        }
    }
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, ui_scale: f32, pico_look: bool, scheme_idx: usize, font_idx: usize) {
    let sc = ui_scale.clamp(0.6, 2.5);
    let p = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.5);
    SCALE.store(sc.to_bits(), Ordering::Relaxed);
    PPP.store(p.to_bits(), Ordering::Relaxed);
    PICO.store(pico_look, Ordering::Relaxed);
    FONT.store(font_idx.min(FONTS.len() - 1), Ordering::Relaxed);
    SCHEME.store(scheme_idx.min(SCHEMES.len() - 1), Ordering::Relaxed);
    load_fonts(ctx);
    // Keep egui zoom_factor at 1.0 so fonts, icons, and strokes rasterize natively instead of
    // being resampled blurrily.
    ctx.set_zoom_factor(1.0);
    let pk = pico_look;
    let s = scheme();
    let mut style = (*ctx.style()).clone();
    let mut v = Visuals::dark();
    let sq = CornerRadius::ZERO;
    v.window_corner_radius = sq;
    v.menu_corner_radius = sq;
    if pk {
        // The retro look snaps: no fades or slides, and no anti-aliased resize corner (windows
        // draw a pixel grip instead).
        style.animation_time = 0.0;
        v.resize_corner_size = 0.0;
        // hard pixel drop shadows instead of soft blur
        let ox = (4.0 * sc).round().max(1.0) as i8;
        let ox2 = (3.0 * sc).round().max(1.0) as i8;
        v.window_shadow = egui::Shadow { offset: [ox, ox], blur: 0, spread: 0, color: Color32::from_black_alpha(160) };
        v.popup_shadow = egui::Shadow { offset: [ox2, ox2], blur: 0, spread: 0, color: Color32::from_black_alpha(160) };
    } else {
        v.window_shadow = egui::Shadow { offset: [0, (6.0 * sc).round() as i8], blur: (18.0 * sc).round() as u8, spread: 0, color: Color32::from_black_alpha(90) };
        v.popup_shadow = egui::Shadow { offset: [0, (4.0 * sc).round() as i8], blur: (12.0 * sc).round() as u8, spread: 0, color: Color32::from_black_alpha(80) };
    }
    v.window_fill = s.panel;
    v.panel_fill = s.panel;
    v.faint_bg_color = s.panel_hi;
    v.extreme_bg_color = s.field;
    v.code_bg_color = s.bg;
    let win_stroke_w = (if pk { 2.0_f32 } else { 1.0_f32 } * sc * p).round().max(1.0) / p;
    let thin_stroke_w = (1.0_f32 * sc * p).round().max(1.0) / p;
    v.window_stroke = Stroke::new(win_stroke_w, s.stroke);
    v.selection.bg_fill = s.accent_dim;
    v.selection.stroke = Stroke::new(thin_stroke_w, s.accent);
    v.hyperlink_color = s.accent;
    v.override_text_color = Some(s.text);
    v.text_cursor.stroke = Stroke::new((if pk { 3.0_f32 } else { 2.0_f32 } * sc * p).round().max(1.0) / p, s.accent);
    v.resize_corner_size = (10.0 * sc).round();
    v.striped = false;
    v.slider_trailing_fill = true;
    for (w, fill) in [
        (&mut v.widgets.noninteractive, s.panel),
        (&mut v.widgets.inactive, s.widget),
        (&mut v.widgets.hovered, s.hover),
        (&mut v.widgets.active, s.accent_dim),
        (&mut v.widgets.open, s.hover),
    ] {
        w.corner_radius = sq;
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.expansion = 0.0;
    }
    let line = win_stroke_w;
    v.widgets.noninteractive.bg_stroke = Stroke::new(thin_stroke_w, s.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(thin_stroke_w, s.text);
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(line, s.text);
    v.widgets.hovered.bg_stroke = Stroke::new(thin_stroke_w, if pk { s.text } else { s.dim });
    v.widgets.hovered.fg_stroke = Stroke::new(line, s.on_hover);
    v.widgets.active.bg_stroke = Stroke::new(thin_stroke_w, s.accent);
    v.widgets.active.fg_stroke = Stroke::new(line, s.on_hover);
    v.widgets.open.fg_stroke = Stroke::new(line, s.on_hover);
    style.visuals = v;
    if pk {
        style.spacing.item_spacing = egui::vec2((9.0 * sc).round(), (6.0 * sc).round());
        style.spacing.button_padding = egui::vec2((12.0 * sc).round(), (3.0 * sc).round());
        style.spacing.interact_size = egui::vec2((48.0 * sc).round(), (28.0 * sc).round());
        style.spacing.icon_width = (21.0 * sc).round();
        style.spacing.icon_width_inner = (9.0 * sc).round();
        style.spacing.indent = (21.0 * sc).round();
        style.spacing.scroll.bar_width = (9.0 * sc).round().max(4.0);
        style.spacing.scroll.handle_min_length = (24.0 * sc).round();
        style.spacing.scroll.floating = false;
    } else {
        style.spacing.item_spacing = egui::vec2((8.0 * sc).round(), (6.0 * sc).round());
        style.spacing.button_padding = egui::vec2((10.0 * sc).round(), (4.0 * sc).round());
        style.spacing.interact_size = egui::vec2((40.0 * sc).round(), (24.0 * sc).round());
        style.spacing.icon_width = (14.0 * sc).round();
        style.spacing.icon_width_inner = (8.0 * sc).round();
        style.spacing.indent = (16.0 * sc).round();
        style.spacing.scroll.bar_width = (8.0 * sc).round().max(4.0);
        style.spacing.scroll.handle_min_length = (24.0 * sc).round();
        style.spacing.scroll.floating = true;
    }
    style.spacing.window_margin = egui::Margin::same((10.0 * sc).round() as i8);
    style.spacing.menu_margin = egui::Margin::same((6.0 * sc).round() as i8);
    style.spacing.slider_width = (120.0 * sc).round();
    style.spacing.combo_width = (120.0 * sc).round();
    for t in [TextStyle::Body, TextStyle::Button, TextStyle::Small, TextStyle::Heading] {
        style.text_styles.insert(t, ui_font());
    }
    style.text_styles.insert(TextStyle::Monospace, mono_font());
    ctx.set_style(style);
}

/// Panel title. Focused panels get an accent marker on the left.
pub fn panel_header(ui: &mut egui::Ui, title: &str, focused: bool) {
    let h = big(30.0, 34.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::hover());
    let p = ui.painter();
    if pico() {
        let col = if focused { ACCENT() } else { DIM() };
        p.rect_filled(Rect::from_center_size(rect.left_center() + egui::vec2(9.0, 0.0), egui::vec2(6.0, 6.0)), 0.0, col);
        p.text(rect.left_center() + egui::vec2(20.0, 0.0), egui::Align2::LEFT_CENTER, title.to_uppercase(), ui_font(), if focused { TEXT() } else { col });
        return;
    }
    if focused {
        p.rect_filled(Rect::from_min_size(rect.min + egui::vec2(0.0, 7.0), egui::vec2(2.0, 16.0)), 0.0, ACCENT());
    }
    p.text(rect.left_center() + egui::vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, title, ui_font(), if focused { TEXT() } else { DIM() });
}

/// `panel_header` with several clickable titles (tabs). Returns the clicked tab, if any.
pub fn panel_tabs(ui: &mut egui::Ui, titles: &[&str], active: usize) -> Option<usize> {
    let h = big(30.0, 34.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::hover());
    let mut x = rect.left();
    let mut clicked = None;
    for (i, title) in titles.iter().enumerate() {
        let on = i == active;
        let text = if pico() { title.to_uppercase() } else { title.to_string() };
        let w = ui.fonts(|f| f.layout_no_wrap(text.clone(), ui_font(), TEXT()).size().x) + 30.0;
        let r = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, h));
        let resp = ui.interact(r, ui.id().with(("panel_tab", i)), Sense::click());
        let p = ui.painter();
        let col = if on { ACCENT() } else if resp.hovered() { TEXT() } else { DIM() };
        if pico() {
            p.rect_filled(Rect::from_center_size(r.left_center() + egui::vec2(9.0, 0.0), egui::vec2(6.0, 6.0)), 0.0, col);
        } else if on {
            p.rect_filled(Rect::from_min_size(r.min + egui::vec2(0.0, 7.0), egui::vec2(2.0, 16.0)), 0.0, ACCENT());
        }
        p.text(r.left_center() + egui::vec2(if pico() { 20.0 } else { 10.0 }, 0.0), egui::Align2::LEFT_CENTER, text, ui_font(), if on { TEXT() } else { col });
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            clicked = Some(i);
        }
        x += w;
    }
    clicked
}

/// True only while a text field has keyboard focus. (egui's `wants_keyboard_input` is true for
/// any focused widget, which blocked WASD after clicking the scene view.)
pub fn typing(ctx: &egui::Context) -> bool {
    match ctx.memory(|m| m.focused()) {
        Some(id) => egui::text_edit::TextEditState::load(ctx, id).is_some(),
        None => false,
    }
}

// ---------------------------------------------------------------- pixel art

/// Paints a tiny bitmap ('#' = pixel), centred, each pixel `scale` points big (snapped to whole physical pixels).
pub fn pixel_icon(p: &egui::Painter, center: egui::Pos2, rows: &[&str], scale: f32, col: Color32) {
    let h = rows.len() as f32;
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as f32;
    let pp = ppp();
    let s = (scale * pp).round().max(1.0) / pp;
    let raw = center - egui::vec2(w, h) * s / 2.0;
    let origin = egui::pos2(snap_px(raw.x), snap_px(raw.y));
    for (y, row) in rows.iter().enumerate() {
        let mut x = 0;
        let b = row.as_bytes();
        while x < b.len() {
            if b[x] == b'#' {
                let start = x;
                while x < b.len() && b[x] == b'#' {
                    x += 1;
                }
                p.rect_filled(Rect::from_min_size(origin + egui::vec2(start as f32, y as f32) * s, egui::vec2((x - start) as f32 * s, s)), 0.0, col);
            } else {
                x += 1;
            }
        }
    }
}

const ARROW_RIGHT: [&str; 5] = ["#..", "##.", "###", "##.", "#.."];
const ARROW_DOWN: [&str; 3] = ["#####", ".###.", "..#.."];
const CHECK: [&str; 5] = ["....#", "...##", "#.##.", "###..", ".#..."];

/// Checkbox: a chunky pixel box in the retro look, egui's own otherwise.
pub fn checkbox(ui: &mut egui::Ui, value: &mut bool, text: impl Into<egui::WidgetText>) -> Response {
    if !pico() {
        return ui.checkbox(value, text);
    }
    let text: egui::WidgetText = text.into();
    let galley = text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, TextStyle::Body);
    let bx = 21.0;
    let w = bx + if galley.size().x > 0.0 { 9.0 + galley.size().x } else { 0.0 };
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(w, bx.max(galley.size().y)), Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    let p = ui.painter();
    let b = Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - bx / 2.0).round(), egui::vec2(bx, bx));
    p.rect_filled(b, 0.0, FIELD());
    p.rect_stroke(b, 0.0, Stroke::new(3.0_f32, if resp.hovered() { TEXT() } else { DIM() }), egui::StrokeKind::Inside);
    if *value {
        pixel_icon(p, b.center(), &CHECK, 2.0, ACCENT());
    }
    let tc = if resp.hovered() { TEXT() } else { SOFT() };
    p.galley(egui::pos2(b.right() + 9.0, rect.center().y - galley.size().y / 2.0), galley, tc);
    resp
}

/// Collapsing header with a pixel arrow in the retro look.
pub fn collapsing(title: egui::RichText) -> egui::CollapsingHeader {
    let h = egui::CollapsingHeader::new(title);
    if !pico() {
        return h;
    }
    h.icon(|ui, openness, resp| {
        let col = if resp.hovered() { TEXT() } else { ACCENT() };
        fold_arrow(ui.painter(), resp.rect.center(), openness > 0.5, col);
    })
}

/// The expand / collapse arrow used by sections and folder rows: pixel art in the retro look,
/// a small triangle in the clean look.
pub fn fold_arrow(p: &egui::Painter, center: egui::Pos2, open: bool, col: Color32) {
    if pico() {
        pixel_icon(p, center, if open { &ARROW_DOWN[..] } else { &ARROW_RIGHT[..] }, 3.0, col);
        return;
    }
    let r = 4.0_f32;
    let pts = if open {
        vec![center + egui::vec2(-r, -r * 0.6), center + egui::vec2(r, -r * 0.6), center + egui::vec2(0.0, r * 0.6)]
    } else {
        vec![center + egui::vec2(-r * 0.6, -r), center + egui::vec2(r * 0.6, 0.0), center + egui::vec2(-r * 0.6, r)]
    };
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

/// Pixel arrow for combo boxes in the retro look (pass to `ComboBox::icon`).
pub fn combo_icon(ui: &egui::Ui, rect: Rect, _vis: &egui::style::WidgetVisuals, _open: bool, _dir: egui::AboveOrBelow) {
    pixel_icon(ui.painter(), rect.center(), &ARROW_DOWN, 3.0, TEXT());
}

// ---------------------------------------------------------------- hover help

thread_local! {
    /// (this frame, last frame)
    static HELP: RefCell<(String, String)> = const { RefCell::new((String::new(), String::new())) };
}

thread_local! {
    /// A number field is being dragged this frame (the app then locks the mouse in place).
    static DRAGGING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Marks a dragged number field so the mouse stays in place instead of running off screen.
pub fn drag_lock(resp: &Response) {
    if resp.dragged_by(egui::PointerButton::Primary) {
        DRAGGING.with(|d| d.set(true));
    }
}

/// True if a number field was dragged during the last UI pass.
pub fn drag_lock_active() -> bool {
    DRAGGING.with(|d| d.get())
}

/// First call inside a resizable side panel: the contents claim exactly the panel's width.
/// egui stores a panel's width from what its contents used, so contents a pixel too wide or too
/// narrow made panels creep wider or narrower every frame and fight the user's drag.
pub fn hold_panel_width(ui: &mut egui::Ui) {
    let w = ui.available_width();
    ui.set_min_width(w);
    ui.set_max_width(w);
}

/// A resizable side panel whose width only changes when the user drags its edge.
/// egui otherwise stores the width its contents used each frame, so any row a few pixels too wide
/// or too narrow made the panel creep and fight the drag.
pub fn pinned_panel<R>(ctx: &egui::Context, id: &'static str, panel: egui::SidePanel, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    use egui::containers::panel::PanelState;
    let eid = egui::Id::new(id);
    let before = PanelState::load(ctx, eid);
    let r = panel.show(ctx, |ui| {
        hold_panel_width(ui);
        let rect = ui.available_rect_before_wrap();
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        child.set_clip_rect(rect);
        let out = add(&mut child);
        ui.advance_cursor_after_rect(rect);
        out
    });
    let dragging = ctx.read_response(eid.with("__resize")).is_some_and(|r| r.dragged());
    if let (Some(b), false) = (before, dragging) {
        if let Some(mut now) = PanelState::load(ctx, eid) {
            let w = b.rect.width();
            if (now.rect.width() - w).abs() > 0.5 {
                // keep the edge that touches the window side, restore the user's width
                if (now.rect.min.x - b.rect.min.x).abs() < 0.5 {
                    now.rect.max.x = now.rect.min.x + w;
                } else {
                    now.rect.min.x = now.rect.max.x - w;
                }
                ctx.data_mut(|d| d.insert_persisted(eid, now));
            }
        }
    }
    r
}

/// Call once per frame before building the UI.
pub fn help_begin_frame() {
    DRAGGING.with(|d| d.set(false));
    HELP.with(|h| {
        let mut h = h.borrow_mut();
        h.1 = std::mem::take(&mut h.0);
    });
}

/// Help text of whatever the pointer was over last frame (empty if nothing).
pub fn help_text() -> String {
    HELP.with(|h| h.borrow().1.clone())
}

/// Records help for a hovered region without needing a Response.
pub fn help_if(hovered: bool, text: &str) {
    if hovered && !text.is_empty() {
        HELP.with(|h| h.borrow_mut().0 = text.to_string());
    }
}

/// Hover help: the retro look shows it in the status bar (like PICO-8), the clean look as a tooltip.
pub fn tip(resp: Response, text: &str) -> Response {
    help_if(resp.hovered(), text);
    if pico() {
        resp
    } else {
        resp.on_hover_text(text)
    }
}

/// Hover / state fade from 0 to 1 over `secs`; instant in the retro look.
pub fn anim(ctx: &egui::Context, id: egui::Id, on: bool, secs: f32) -> f32 {
    ctx.animate_bool_with_time(id, on, if pico() { 0.0 } else { secs })
}

const CLOSE_X: [&str; 5] = ["#...#", ".#.#.", "..#..", ".#.#.", "#...#"];
const GRIP: [&str; 5] = ["....#", ".....", "..#.#", ".....", "#.#.#"];

/// Marks a control added in the latest update. Each update removes the previous tags (search
/// for `new_tag(`) and tags only its own additions.
/// The label keeps the normal text colour; " *new" is drawn in the theme's dim grey.
#[allow(dead_code)] // used by whichever update tags a plain-text control
pub fn new_tag(label: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let fmt = |color| egui::TextFormat { font_id: ui_font(), color, ..Default::default() };
    job.append(label, 0.0, fmt(TEXT()));
    job.append(" *new", 0.0, fmt(DIM()));
    job
}

/// A grey "*new" placed right after the previous widget (for labels with their own font/colour).
pub fn new_mark(ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("*new").font(ui_font()).color(DIM()));
}

/// Height of the top bar (menus, play controls) on every screen.
pub fn top_bar_h() -> f32 {
    big(40.0, 44.0)
}

/// Height of the status bar on every screen.
pub fn status_bar_h() -> f32 {
    big(26.0, 30.0)
}

/// Frame for popups that aren't windows (prompts, palette, suggestions, toasts): the window
/// outline width and the look's popup shadow, so every floating box matches.
pub fn popup_frame(ctx: &egui::Context, border: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL_HI())
        .stroke(Stroke::new(if pico() { 2.0_f32 } else { 1.0_f32 }, border))
        .shadow(ctx.style().visuals.popup_shadow)
}

/// Linear interpolation between two RGBA colors.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| ((x as f32) + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}

/// Floating window with an animated custom title bar and hover-lit close `X` button.
#[allow(clippy::too_many_arguments)]
pub fn animated_window(
    ctx: &egui::Context,
    id: egui::Id,
    title: &str,
    open: &mut bool,
    default_pos: Option<[f32; 2]>,
    default_size: Option<[f32; 2]>,
    resizable: bool,
    body: impl FnOnce(&mut egui::Ui),
) -> Option<Rect> {
    animated_window_at(ctx, id, title, open, default_pos, default_size, resizable, false, body)
}

/// Like `animated_window`; with `center` the window uses a centred pivot at `default_pos`.
pub fn animated_window_at(
    ctx: &egui::Context,
    id: egui::Id,
    title: &str,
    open: &mut bool,
    default_pos: Option<[f32; 2]>,
    default_size: Option<[f32; 2]>,
    resizable: bool,
    center: bool,
    body: impl FnOnce(&mut egui::Ui),
) -> Option<Rect> {
    if !*open {
        return None;
    }
    let stroke_w = if pico() { 2.0_f32 } else { 1.0_f32 };
    let mut win = egui::Window::new(title)
        .id(id)
        .fade_in(!pico())
        .fade_out(!pico())
        .title_bar(false)
        .collapsible(false)
        .resizable(resizable)
        .movable(true)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(PANEL())
                .stroke(Stroke::new(stroke_w, STROKE()))
                .corner_radius(egui::CornerRadius::ZERO)
                .inner_margin(egui::Margin::ZERO),
        );
    if let Some(pos) = default_pos {
        win = win.default_pos(pos);
    }
    if let Some(size) = default_size {
        win = win.default_size(size);
    }

    if center {
        win = win.pivot(egui::Align2::CENTER_CENTER);
    }

    let mut close_clicked = false;
    let shown = win.show(ctx, |ui| {
        let bar_h = big(28.0, 32.0);
        let (bar_rect, bar_resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), bar_h), egui::Sense::hover());
        let bar_hover = anim(ctx, id.with("bar_hover"), bar_resp.hovered(), 0.14);

        let p = ui.painter();
        if pico() {
            // Same as the panel headers: flat bar, square marker, upper-case title.
            p.rect_filled(bar_rect, 0.0, PANEL_HI());
            p.hline(bar_rect.x_range(), bar_rect.bottom(), Stroke::new(stroke_w, BORDER()));
            p.rect_filled(Rect::from_center_size(bar_rect.left_center() + egui::vec2(9.0, 0.0), egui::vec2(6.0, 6.0)), 0.0, ACCENT());
            p.text(bar_rect.left_center() + egui::vec2(20.0, 0.0), egui::Align2::LEFT_CENTER, title.to_uppercase(), ui_font(), ACCENT());
        } else {
            p.rect_filled(bar_rect, 0.0, lerp_color(PANEL_HI(), lerp_color(PANEL_HI(), ACCENT(), 0.12), bar_hover));
            p.hline(bar_rect.x_range(), bar_rect.top(), Stroke::new(1.0_f32, lerp_color(BORDER(), ACCENT(), 0.4 + 0.6 * bar_hover)));
            p.hline(bar_rect.x_range(), bar_rect.bottom(), Stroke::new(stroke_w, BORDER()));
            p.text(egui::pos2(bar_rect.left() + 10.0, bar_rect.center().y), egui::Align2::LEFT_CENTER, title, ui_font(), TEXT());
        }

        let close_w = big(28.0, 32.0);
        let close_rect = Rect::from_min_max(
            egui::pos2(bar_rect.right() - close_w, bar_rect.top()),
            bar_rect.max,
        );
        let close_resp = ui.interact(close_rect, id.with("close_btn"), egui::Sense::click());
        let close_t = anim(ctx, id.with("close_hover"), close_resp.hovered(), 0.12);
        let pressed = close_resp.is_pointer_button_down_on();
        let bg_target = if pressed { lerp_color(RED(), Color32::BLACK, 0.25) } else { RED() };
        let bg = lerp_color(Color32::TRANSPARENT, bg_target, close_t);
        if close_t > 0.01 {
            p.rect_filled(close_rect.shrink(1.0), 0.0, bg);
        }
        let x_col = lerp_color(DIM(), Color32::WHITE, close_t);
        let cx = close_rect.center();
        if pico() {
            pixel_icon(p, cx, &CLOSE_X, 3.0, x_col);
        } else {
            let r = 5.0_f32;
            p.line_segment([cx + egui::vec2(-r, -r), cx + egui::vec2(r, r)], Stroke::new(2.0_f32, x_col));
            p.line_segment([cx + egui::vec2(-r, r), cx + egui::vec2(r, -r)], Stroke::new(2.0_f32, x_col));
        }
        if close_resp.clicked() {
            close_clicked = true;
        }
        if close_resp.hovered() {
            help_if(true, "Close window (Esc)");
        }

        egui::Frame::new()
            .inner_margin(egui::Margin::same(8))
            .show(ui, body);
    });

    if close_clicked {
        *open = false;
    }
    if let (true, true, Some(r)) = (pico(), resizable, &shown) {
        let rect = r.response.rect;
        let p = ctx.layer_painter(r.response.layer_id);
        pixel_icon(&p, rect.right_bottom() - egui::vec2(9.0, 9.0), &GRIP, 2.0, DIM());
    }
    shown.map(|r| r.response.rect)
}

/// Clamp a saved window rect `[x, y, w, h]` so it stays fully on the current screen.
pub fn fit_saved_rect(ctx: &egui::Context, r: [f32; 4]) -> ([f32; 2], [f32; 2]) {
    let s = ctx.screen_rect();
    let w = r[2].clamp(200.0, (s.width() - 16.0).max(200.0));
    let h = r[3].clamp(120.0, (s.height() - 16.0).max(120.0));
    let x = r[0].clamp(s.left(), (s.right() - w).max(s.left()));
    let y = r[1].clamp(s.top(), (s.bottom() - h).max(s.top()));
    ([x, y], [w, h])
}
