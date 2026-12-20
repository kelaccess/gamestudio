//! Floating chiptune synth designer window.

use super::style::*;
use crate::audio::{preset, Synth, Wave};
use crate::engine::Engine;
use egui::{CornerRadius, Stroke};

const PRESETS: &[&str] = &[
    "jump", "coin", "hit", "explode", "laser", "powerup", "blip", "step", "lose",
];

const WAVES: &[(Wave, &str)] = &[
    (Wave::Square, "square"),
    (Wave::Pulse, "pulse"),
    (Wave::Saw, "saw"),
    (Wave::Triangle, "triangle"),
    (Wave::Sine, "sine"),
    (Wave::Noise, "noise"),
];

pub struct SynthDesigner {
    pub open: bool,
    pub synth: Synth,
    pub preset_name: String,
}

impl Default for SynthDesigner {
    fn default() -> Self {
        Self {
            open: false,
            synth: preset("jump").unwrap_or_default(),
            preset_name: "jump".into(),
        }
    }
}

fn wave_name(wave: Wave) -> &'static str {
    match wave {
        Wave::Square => "square",
        Wave::Pulse => "pulse",
        Wave::Saw => "saw",
        Wave::Triangle => "triangle",
        Wave::Sine => "sine",
        Wave::Noise => "noise",
    }
}

fn fmt_num(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

fn lua_snippet(s: &Synth) -> String {
    format!(
        "synth({{ wave = \"{}\", freq = {}, slide = {}, dur = {}, vol = {}, attack = {}, release = {}, vibrato = {}, vib_rate = {}, arp = {} }})",
        wave_name(s.wave),
        fmt_num(s.freq),
        fmt_num(s.slide),
        fmt_num(s.dur),
        fmt_num(s.vol),
        fmt_num(s.attack),
        fmt_num(s.release),
        fmt_num(s.vibrato),
        fmt_num(s.vib_rate),
        fmt_num(s.arp),
    )
}

impl SynthDesigner {
    pub fn ui(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        if !self.open {
            return;
        }
        let mut open = self.open;
        let title = if pico() { "SYNTH DESIGNER" } else { "Synth designer" };
        egui::Window::new(title)
            .id(egui::Id::new("synth_designer"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(big(420.0, 460.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(PANEL())
                    .stroke(Stroke::new(if pico() { 2.0_f32 } else { 1.0_f32 }, STROKE()))
                    .corner_radius(CornerRadius::ZERO),
            )
            .show(ctx, |ui| {
                // Presets row
                ui.label(egui::RichText::new("Presets").font(ui_font(12.0)).color(DIM()));
                ui.horizontal_wrapped(|ui| {
                    for &name in PRESETS {
                        let active = self.preset_name == name;
                        let btn = egui::Button::new(
                            egui::RichText::new(name)
                                .font(ui_font(12.0))
                                .color(if active { BG() } else { TEXT() }),
                        )
                        .fill(if active { ACCENT() } else { PANEL_HI() });
                        if tip(ui.add(btn), "Load synth preset").clicked() {
                            if let Some(p) = preset(name) {
                                self.synth = p;
                                self.preset_name = name.into();
                                engine.shared.borrow_mut().audio.play_synth(&self.synth);
                            }
                        }
                    }
                });

                ui.add_space(6.0);

                // Waveform selector
                ui.label(egui::RichText::new("Waveform").font(ui_font(12.0)).color(DIM()));
                ui.horizontal_wrapped(|ui| {
                    for &(wave, label) in WAVES {
                        let active = self.synth.wave == wave;
                        let btn = egui::Button::new(
                            egui::RichText::new(label)
                                .font(ui_font(12.0))
                                .color(if active { BG() } else { TEXT() }),
                        )
                        .fill(if active { CYAN() } else { PANEL_HI() });
                        if ui.add(btn).clicked() {
                            self.synth.wave = wave;
                        }
                    }
                });

                ui.add_space(6.0);

                // Parameter sliders
                egui::Grid::new("synth_params")
                    .num_columns(2)
                    .spacing([10.0, 5.0])
                    .show(ui, |ui| {
                        let slider_w = (ui.available_width() - 95.0).max(120.0);
                        ui.spacing_mut().slider_width = slider_w;

                        macro_rules! param {
                            ($label:expr, $val:expr, $range:expr, $suffix:expr) => {
                                ui.label(egui::RichText::new($label).font(ui_font(13.0)).color(SOFT()));
                                let resp = ui.add(
                                    egui::Slider::new($val, $range)
                                        .suffix($suffix)
                                        .max_decimals(3),
                                );
                                drag_lock(&resp);
                                ui.end_row();
                            };
                        }

                        param!("freq", &mut self.synth.freq, 20.0..=4000.0, " Hz");
                        param!("slide", &mut self.synth.slide, -8000.0..=8000.0, " Hz/s");
                        param!("dur", &mut self.synth.dur, 0.01..=2.0, " s");
                        param!("vol", &mut self.synth.vol, 0.0..=1.0, "");
                        param!("attack", &mut self.synth.attack, 0.0..=0.5, " s");
                        param!("release", &mut self.synth.release, 0.0..=1.0, " s");
                        param!("vibrato", &mut self.synth.vibrato, 0.0..=0.5, "");
                        param!("vib_rate", &mut self.synth.vib_rate, 0.0..=30.0, " Hz");
                        param!("arp", &mut self.synth.arp, 0.25..=4.0, "x");
                    });

                ui.add_space(8.0);

                let snippet = lua_snippet(&self.synth);

                // Action buttons
                ui.horizontal(|ui| {
                    let play_btn = egui::Button::new(
                        egui::RichText::new("Play").font(ui_font(13.0)).color(BG()),
                    )
                    .fill(GREEN());
                    if tip(ui.add(play_btn), "Preview the current sound").clicked() {
                        engine.shared.borrow_mut().audio.play_synth(&self.synth);
                    }

                    let copy_btn = egui::Button::new(
                        egui::RichText::new("Copy Lua").font(ui_font(13.0)).color(TEXT()),
                    )
                    .fill(PANEL_HI());
                    if tip(ui.add(copy_btn), "Copy synth(...) call to clipboard").clicked() {
                        ctx.copy_text(snippet.clone());
                    }
                });

                ui.add_space(6.0);

                // Live Lua snippet box
                ui.label(egui::RichText::new("Lua snippet").font(ui_font(12.0)).color(DIM()));
                let mut shown = snippet;
                ui.add(
                    egui::TextEdit::multiline(&mut shown)
                        .font(mono_font(12.0))
                        .text_color(TEXT())
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .interactive(false)
                        .frame(true),
                );
            });
        self.open = open;
    }
}
