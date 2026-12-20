//! Chiptune synth designer with a 16-step piano-roll and volume timeline.

use super::style::{self, *};
use crate::audio::{list_sfx_assets, load_sfx_asset, preset, sanitize_sfx_name, save_sfx_asset, wave_from_name, SfxAsset, Synth, Wave};
use crate::engine::Engine;
use std::time::Instant;

const STEPS: usize = 16;
const MIN_MIDI: i32 = 48; // C3
const MAX_MIDI: i32 = 72; // C5
const PITCHES: usize = (MAX_MIDI - MIN_MIDI + 1) as usize; // 25 semitones

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Timeline,
    Single,
}

pub struct SynthDesigner {
    pub synth: Synth,
    pub preset_name: String,
    pub sound_name: String,
    status: String,
    mode: Mode,
    notes: [Option<i32>; STEPS],
    vols: [f32; STEPS],
    step_ms: f32,
    play_start: Option<Instant>,
    last_painted: Option<(usize, i32)>,
    rng_state: u32,
}

impl Default for SynthDesigner {
    fn default() -> Self {
        let (notes, vols, step_ms) = preset_pattern("jump");
        Self {
            synth: preset("jump").unwrap_or_default(),
            preset_name: "jump".into(),
            sound_name: "jump".into(),
            status: String::new(),
            mode: Mode::Timeline,
            notes,
            vols,
            step_ms,
            play_start: None,
            last_painted: None,
            rng_state: 0x5EED_1234,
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

fn is_black_key(midi: i32) -> bool {
    matches!(midi.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

fn midi_name(midi: i32) -> String {
    let pc = midi.rem_euclid(12) as usize;
    let oct = midi.div_euclid(12) - 1;
    format!("{}{}", NOTE_NAMES[pc], oct)
}

fn midi_freq(midi: i32) -> f32 {
    440.0 * 2.0_f32.powf((midi - 69) as f32 / 12.0)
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

fn shade_color(c: egui::Color32, delta: i32) -> egui::Color32 {
    let ch = |v: u8| (v as i32 + delta).clamp(0, 255) as u8;
    egui::Color32::from_rgba_unmultiplied(ch(c.r()), ch(c.g()), ch(c.b()), c.a())
}

fn bpm_from_step_ms(step_ms: f32) -> f32 {
    60_000.0 / (step_ms.max(1.0) * 4.0)
}

fn preset_pattern(name: &str) -> ([Option<i32>; STEPS], [f32; STEPS], f32) {
    let mut notes = [None; STEPS];
    let mut vols = [0.7_f32; STEPS];
    let step_ms;

    match name {
        "jump" => {
            step_ms = 90.0;
            let pat = [
                (0, 60, 0.75),
                (1, 64, 0.8),
                (2, 67, 0.85),
                (3, 72, 0.9),
                (6, 64, 0.65),
                (7, 67, 0.7),
                (8, 72, 0.85),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        "coin" => {
            step_ms = 110.0;
            let pat = [
                (0, 71, 0.8),
                (1, 64, 0.65),
                (2, 72, 0.95),
                (4, 71, 0.7),
                (5, 67, 0.75),
                (6, 72, 0.95),
                (10, 67, 0.6),
                (11, 72, 0.85),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        "hit" => {
            step_ms = 80.0;
            let pat = [
                (0, 56, 1.0),
                (1, 52, 0.85),
                (2, 49, 0.7),
                (3, 48, 0.55),
                (8, 55, 0.9),
                (9, 51, 0.7),
                (10, 48, 0.5),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        "explode" => {
            step_ms = 110.0;
            let pat = [
                (0, 55, 1.0),
                (1, 53, 0.95),
                (2, 52, 0.9),
                (3, 50, 0.85),
                (4, 49, 0.75),
                (5, 48, 0.65),
                (6, 48, 0.5),
                (7, 48, 0.35),
                (8, 48, 0.25),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        "laser" => {
            step_ms = 65.0;
            let pat = [
                (0, 72, 0.85),
                (1, 69, 0.8),
                (2, 65, 0.75),
                (3, 61, 0.7),
                (4, 57, 0.6),
                (5, 52, 0.45),
                (8, 72, 0.85),
                (9, 68, 0.8),
                (10, 63, 0.7),
                (11, 58, 0.6),
                (12, 53, 0.45),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        "powerup" => {
            step_ms = 95.0;
            let pat = [
                (0, 48, 0.6),
                (1, 52, 0.65),
                (2, 55, 0.7),
                (3, 60, 0.75),
                (4, 55, 0.7),
                (5, 60, 0.75),
                (6, 64, 0.8),
                (7, 67, 0.85),
                (8, 60, 0.75),
                (9, 64, 0.8),
                (10, 67, 0.85),
                (11, 72, 0.95),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        "blip" => {
            step_ms = 120.0;
            let pat = [
                (0, 67, 0.7),
                (2, 72, 0.8),
                (4, 64, 0.6),
                (8, 67, 0.7),
                (10, 69, 0.75),
                (12, 72, 0.85),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        "step" => {
            step_ms = 135.0;
            let pat = [
                (0, 50, 0.55),
                (4, 48, 0.45),
                (8, 50, 0.55),
                (12, 48, 0.45),
                (14, 52, 0.35),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        "lose" => {
            step_ms = 160.0;
            let pat = [
                (0, 64, 0.8),
                (2, 63, 0.75),
                (4, 62, 0.7),
                (6, 61, 0.65),
                (8, 60, 0.7),
                (10, 57, 0.65),
                (12, 55, 0.6),
                (14, 48, 0.75),
            ];
            for (i, m, v) in pat {
                notes[i] = Some(m);
                vols[i] = v;
            }
        }
        _ => {
            step_ms = 120.0;
            notes[0] = Some(60);
            notes[4] = Some(64);
            notes[8] = Some(67);
            notes[12] = Some(72);
        }
    }

    (notes, vols, step_ms)
}

fn lua_snippet_single(s: &Synth) -> String {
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

fn lua_snippet_timeline(
    notes: &[Option<i32>; STEPS],
    vols: &[f32; STEPS],
    wave: Wave,
    step_ms: f32,
) -> String {
    let dur = fmt_num(step_ms / 1000.0);
    let bpm = bpm_from_step_ms(step_ms).round() as i32;
    let freqs: Vec<String> = notes
        .iter()
        .map(|n| match n {
            Some(m) => format!("{:.1}", midi_freq(*m)),
            None => "0".into(),
        })
        .collect();
    let vol_list: Vec<String> = vols.iter().map(|v| format!("{v:.2}")).collect();
    format!(
        "-- 16-step sequence ({}, {}ms/step, {} BPM)\nlocal seq = {{ {} }}\nlocal vols = {{ {} }}\nlocal t, step = 0, 1\nlocal function play_seq(dt)\n  t = t + dt\n  if t >= {dur} then\n    t = t - {dur}\n    local f = seq[step]\n    if f > 0 then synth({{ wave = \"{}\", freq = f, dur = {dur}, vol = vols[step] }}) end\n    step = step % {STEPS} + 1\n  end\nend",
        wave_name(wave),
        step_ms.round() as i32,
        bpm,
        freqs.join(", "),
        vol_list.join(", "),
        wave_name(wave),
    )
}

impl SynthDesigner {
    pub fn list_sound_names(&self, engine: &Engine) -> Vec<String> {
        list_sfx_assets(&engine.root)
    }

    pub fn load_sound_by_name(&mut self, engine: &Engine, name: &str) {
        let clean = sanitize_sfx_name(name);
        if let Some(asset) = load_sfx_asset(&engine.root, &clean) {
            self.mode = if asset.mode == "sliders" {
                Mode::Single
            } else {
                Mode::Timeline
            };
            self.synth = Synth {
                wave: wave_from_name(&asset.wave),
                freq: asset.freq,
                slide: asset.slide,
                dur: asset.dur,
                vol: asset.vol,
                attack: asset.attack,
                release: asset.release,
                vibrato: asset.vibrato,
                vib_rate: asset.vib_rate,
                arp: asset.arp,
            };
            self.step_ms = asset.step_ms.clamp(40.0, 300.0);
            self.notes = [None; STEPS];
            for (i, n) in asset.notes.into_iter().take(STEPS).enumerate() {
                self.notes[i] = n.map(|m| m.clamp(MIN_MIDI, MAX_MIDI));
            }
            self.vols = [0.7_f32; STEPS];
            for (i, v) in asset.vols.into_iter().take(STEPS).enumerate() {
                self.vols[i] = v.clamp(0.1, 1.0);
            }
            self.sound_name = clean.clone();
            self.play_start = None;
            self.status = format!("Loaded sfx/{clean}.json");
        } else {
            self.status = format!("Not found: sfx/{clean}.json");
        }
    }

    /// Saves the open sound if it differs from its file (or, never saved, from a fresh sound),
    /// so switching sounds or quitting doesn't drop edits.
    pub fn save_if_changed(&mut self, engine: &Engine) {
        let json = |a: SfxAsset| serde_json::to_value(a).ok();
        let base = match load_sfx_asset(&engine.root, &self.sound_name) {
            Some(disk) => json(disk),
            None => json(Self::default().current_asset()),
        };
        if json(self.current_asset()) != base {
            self.save_current_sound(engine);
        }
    }

    pub fn save_current_sound(&mut self, engine: &Engine) {
        let clean = sanitize_sfx_name(&self.sound_name);
        self.sound_name = clean.clone();
        let asset = self.current_asset();
        match save_sfx_asset(&engine.root, &clean, &asset) {
            Ok(_) => self.status = format!("Saved sfx/{clean}.json"),
            Err(e) => self.status = e,
        }
    }

    fn current_asset(&self) -> SfxAsset {
        SfxAsset {
            mode: match self.mode {
                Mode::Timeline => "timeline".into(),
                Mode::Single => "sliders".into(),
            },
            wave: wave_name(self.synth.wave).into(),
            step_ms: self.step_ms,
            notes: self.notes.to_vec(),
            vols: self.vols.to_vec(),
            freq: self.synth.freq,
            slide: self.synth.slide,
            dur: self.synth.dur,
            vol: self.synth.vol,
            attack: self.synth.attack,
            release: self.synth.release,
            vibrato: self.synth.vibrato,
            vib_rate: self.synth.vib_rate,
            arp: self.synth.arp,
        }
    }

    pub fn new_sound(&mut self, engine: &Engine) {
        let existing = self.list_sound_names(engine);
        let mut idx = 1usize;
        let name = loop {
            let candidate = format!("sound_{idx}");
            if !existing.iter().any(|n| n == &candidate) {
                break candidate;
            }
            idx += 1;
        };
        self.sound_name = name;
        self.synth = Synth::default();
        self.notes = [None; STEPS];
        self.vols = [0.7_f32; STEPS];
        self.step_ms = 120.0;
        self.play_start = None;
        self.save_current_sound(engine);
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng_state;
        if x == 0 {
            x = 0xACE1_BEEF;
        }
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x
    }

    fn build_sequence(&self) -> Vec<Option<(f32, f32)>> {
        (0..STEPS)
            .map(|i| self.notes[i].map(|m| (midi_freq(m), self.vols[i].clamp(0.1, 1.0))))
            .collect()
    }

    fn play_timeline(&mut self, engine: &mut Engine) {
        let steps = self.build_sequence();
        engine
            .shared
            .borrow_mut()
            .audio
            .play_sequence(&steps, self.synth.wave, self.step_ms / 1000.0);
        self.play_start = Some(Instant::now());
    }

    fn preview_note(&self, engine: &mut Engine, midi: i32, vol: f32) {
        let blip = Synth {
            wave: self.synth.wave,
            freq: midi_freq(midi),
            slide: 0.0,
            dur: 0.075,
            vol: (vol * 0.65).clamp(0.08, 0.9),
            attack: 0.004,
            release: 0.03,
            vibrato: 0.0,
            vib_rate: 6.0,
            arp: 1.0,
        };
        engine.shared.borrow_mut().audio.play_synth(&blip);
    }

    fn shift_octave(&mut self, delta: i32) {
        for slot in &mut self.notes {
            if let Some(m) = slot {
                *m = (*m + delta * 12).clamp(MIN_MIDI, MAX_MIDI);
            }
        }
    }

    fn randomize_pattern(&mut self) {
        // C major pentatonic offsets across two octaves
        const SCALE: &[i32] = &[0, 2, 4, 7, 9, 12, 14, 16, 19, 21, 24];
        for i in 0..STEPS {
            let r = self.next_rand();
            if r % 100 < 62 {
                let idx = (self.next_rand() as usize) % SCALE.len();
                self.notes[i] = Some(MIN_MIDI + SCALE[idx]);
                let v = 0.4 + ((self.next_rand() % 60) as f32 / 100.0);
                self.vols[i] = v.clamp(0.1, 1.0);
            } else {
                self.notes[i] = None;
            }
        }
    }

    fn current_snippet(&self) -> String {
        match self.mode {
            Mode::Timeline => lua_snippet_timeline(&self.notes, &self.vols, self.synth.wave, self.step_ms),
            Mode::Single => lua_snippet_single(&self.synth),
        }
    }

    fn active_step_count(&self) -> usize {
        self.notes.iter().filter(|n| n.is_some()).count()
    }

    fn playhead_step(&mut self, ctx: &egui::Context) -> Option<(usize, f32)> {
        let start = self.play_start?;
        let elapsed = start.elapsed().as_secs_f32();
        let step_dur = (self.step_ms / 1000.0).max(0.03);
        let total = step_dur * STEPS as f32;
        if elapsed >= total {
            self.play_start = None;
            return None;
        }
        ctx.request_repaint();
        let pos = elapsed / step_dur;
        let idx = (pos.floor() as usize).min(STEPS - 1);
        Some((idx, pos))
    }

    /// Plays what is being designed: the 16-step pattern (Timeline) or the single sound.
    pub fn play_current(&mut self, engine: &mut Engine) {
        match self.mode {
            Mode::Timeline => self.play_timeline(engine),
            Mode::Single => engine.shared.borrow_mut().audio.play_synth(&self.synth),
        }
    }

    /// Space plays the current sound (unless a text field is being typed in).
    fn space_to_play(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        if !typing(ctx) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
            self.play_current(engine);
        }
    }

    /// Renders the left controls sidebar (for Retro `SidePanel::left` or Clean 2-pane).
    pub fn left_panel(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let ctx = ui.ctx().clone();
        let snippet = self.current_snippet();
        self.draw_sidebar(ui, engine, &ctx, &snippet);
    }

    /// Renders the right main editor pane (piano-roll timeline or single-SFX preview).
    pub fn main_panel(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let ctx = ui.ctx().clone();
        self.space_to_play(&ctx, engine);
        let snippet = self.current_snippet();
        match self.mode {
            Mode::Timeline => self.draw_timeline_pane(ui, engine, &ctx, &snippet),
            Mode::Single => self.draw_single_pane(ui, engine, &ctx, &snippet),
        }
    }

    /// Renders the chiptune synth designer inside a tab or panel (Clean mode 2-pane).
    pub fn show_contents(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        self.space_to_play(&ui.ctx().clone(), engine);
        let full = ui.available_rect_before_wrap();
        let sidebar_w = big(252.0, 268.0).min((full.width() * 0.42).max(200.0));
        let left_rect = egui::Rect::from_min_size(full.min, egui::vec2(sidebar_w, full.height()));
        let right_rect = egui::Rect::from_min_max(
            egui::pos2(full.min.x + sidebar_w, full.min.y),
            full.max,
        );

        // Background fills for both panes
        let painter = ui.painter();
        painter.rect_filled(left_rect, 0.0, PANEL());
        painter.rect_filled(right_rect, 0.0, BG());
        painter.vline(
            left_rect.right(),
            full.y_range(),
            egui::Stroke::new(if pico() { 2.0_f32 } else { 1.0_f32 }, BORDER()),
        );

        // Left sidebar
        let pad = big(8.0, 10.0);
        let left_inner = left_rect.shrink2(egui::vec2(pad, pad));
        let mut left_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(left_inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        left_ui.set_clip_rect(left_rect);
        self.left_panel(&mut left_ui, engine);

        // Right main pane
        let right_inner = right_rect.shrink2(egui::vec2(pad + 2.0, pad));
        let mut right_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(right_inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        right_ui.set_clip_rect(right_rect);
        self.main_panel(&mut right_ui, engine);

        // Advance parent cursor past the allocated two-pane rect
        ui.allocate_rect(full, egui::Sense::hover());
    }

    fn draw_sidebar(
        &mut self,
        ui: &mut egui::Ui,
        engine: &mut Engine,
        ctx: &egui::Context,
        snippet: &str,
    ) {
        let is_pico = pico();
        egui::ScrollArea::vertical()
            .id_salt("synth_sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let inner_w = (ui.available_width() - 16.0).max(150.0);
                ui.set_max_width(inner_w);
                style::panel_header(ui, "Synth", true);
                ui.add_space(6.0);

                // Sound Name + Save row
                ui.label(egui::RichText::new("Name").font(ui_font()).color(DIM()));
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let save_w = 60.0_f32;
                    let name_w = (inner_w - save_w - 18.0).max(60.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.sound_name)
                            .font(mono_font())
                            .desired_width(name_w)
                            .hint_text("sound_name"),
                    );
                    let save_btn = egui::Button::new(
                        egui::RichText::new("Save").font(ui_font()).color(BG()),
                    )
                    .fill(ACCENT())
                    .min_size(egui::vec2(save_w, 26.0));
                    if tip(ui.add(save_btn), "Save to sfx/<name>.json").clicked() {
                        self.save_current_sound(engine);
                    }
                });
                if !self.status.is_empty() {
                    let col = if self.status.starts_with("Saved") || self.status.starts_with("Loaded") {
                        GREEN()
                    } else {
                        YELLOW()
                    };
                    ui.label(egui::RichText::new(&self.status).font(mono_font()).color(col));
                }

                ui.add_space(8.0);

                // Prominent, unclipped Timeline | Sliders toggle
                ui.horizontal(|ui| {
                    let modes = [(Mode::Timeline, "Timeline"), (Mode::Single, "Sliders")];
                    let gap = 6.0;
                    let btn_w = ((inner_w - gap) * 0.5).max(68.0);
                    let btn_h = big(32.0, 36.0);
                    ui.spacing_mut().item_spacing.x = gap;
                    for (m, label) in modes {
                        let active = self.mode == m;
                        let stroke = if is_pico {
                            egui::Stroke::new(2.0_f32, if active { STROKE() } else { BORDER() })
                        } else {
                            egui::Stroke::new(1.0_f32, if active { ACCENT() } else { BORDER() })
                        };
                        let btn = egui::Button::new(
                            egui::RichText::new(label)
                                .font(ui_font())
                                .color(if active { BG() } else { TEXT() }),
                        )
                        .fill(if active { ACCENT() } else { PANEL_HI() })
                        .stroke(stroke)
                        .corner_radius(egui::CornerRadius::ZERO)
                        .min_size(egui::vec2(btn_w, btn_h));
                        if ui.add(btn).clicked() {
                            self.mode = m;
                            if m == Mode::Single {
                                self.play_start = None;
                            }
                        }
                    }
                });

                ui.add_space(10.0);

                // Presets
                ui.label(egui::RichText::new("Presets").font(ui_font()).color(DIM()));
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    for &name in PRESETS {
                        let active = self.preset_name == name;
                        let btn = egui::Button::new(
                            egui::RichText::new(name)
                                .font(ui_font())
                                .color(if active { BG() } else { TEXT() }),
                        )
                        .fill(if active { ACCENT() } else { PANEL_HI() });
                        if tip(ui.add(btn), "Load preset dials and timeline pattern").clicked() {
                            if let Some(p) = preset(name) {
                                self.synth = p;
                                self.preset_name = name.into();
                                let (notes, vols, step_ms) = preset_pattern(name);
                                self.notes = notes;
                                self.vols = vols;
                                self.step_ms = step_ms;
                                self.play_current(engine);
                            }
                        }
                    }
                });

                ui.add_space(10.0);

                // Waveform selector
                ui.label(egui::RichText::new("Waveform").font(ui_font()).color(DIM()));
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    for &(wave, label) in WAVES {
                        let active = self.synth.wave == wave;
                        let btn = egui::Button::new(
                            egui::RichText::new(label)
                                .font(ui_font())
                                .color(if active { BG() } else { TEXT() }),
                        )
                        .fill(if active { CYAN() } else { PANEL_HI() });
                        if ui.add(btn).clicked() {
                            self.synth.wave = wave;
                        }
                    }
                });

                ui.add_space(10.0);

                // Step duration slider + BPM readout
                let bpm = bpm_from_step_ms(self.step_ms);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Step").font(ui_font()).color(DIM()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{:.0} BPM", bpm))
                                .font(mono_font())
                                .color(YELLOW()),
                        );
                    });
                });
                ui.spacing_mut().slider_width = (inner_w - 104.0).max(50.0);
                let step_resp = ui.add(
                    egui::Slider::new(&mut self.step_ms, 40.0..=300.0)
                        .suffix(" ms")
                        .max_decimals(0),
                );
                drag_lock(&step_resp);

                // Single SFX dials when in Sliders mode
                if self.mode == Mode::Single {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("SFX Parameters")
                            .font(ui_font())
                            .color(DIM()),
                    );
                    ui.add_space(2.0);
                    let label_w = 92.0_f32;
                    let value_w = 88.0_f32;
                    let slider_w = (inner_w - label_w - value_w - 18.0).max(36.0);
                    egui::Grid::new("synth_single_params")
                        .num_columns(2)
                        .spacing([6.0, 6.0])
                        .show(ui, |ui| {
                            ui.spacing_mut().slider_width = slider_w;

                            macro_rules! param {
                                ($label:expr, $val:expr, $range:expr, $suffix:expr) => {
                                    ui.label(
                                        egui::RichText::new($label)
                                            .font(ui_font())
                                            .color(SOFT()),
                                    );
                                    let resp = ui.add(
                                        egui::Slider::new($val, $range)
                                            .suffix($suffix)
                                            .max_decimals(3),
                                    );
                                    drag_lock(&resp);
                                    ui.end_row();
                                };
                            }

                            param!("freq", &mut self.synth.freq, 20.0..=4000.0, "Hz");
                            param!("slide", &mut self.synth.slide, -8000.0..=8000.0, "");
                            param!("dur", &mut self.synth.dur, 0.01..=2.0, "s");
                            param!("vol", &mut self.synth.vol, 0.0..=1.0, "");
                            param!("attack", &mut self.synth.attack, 0.0..=0.5, "s");
                            param!("release", &mut self.synth.release, 0.0..=1.0, "s");
                            param!("vibrato", &mut self.synth.vibrato, 0.0..=0.5, "");
                            param!("vib_rate", &mut self.synth.vib_rate, 0.0..=30.0, "Hz");
                            param!("arp", &mut self.synth.arp, 0.25..=4.0, "x");
                        });
                }

                ui.add_space(12.0);

                // Sidebar Copy Lua button
                let copy_btn = egui::Button::new(
                    egui::RichText::new("Copy Lua").font(ui_font()).color(TEXT()),
                )
                .fill(PANEL_HI())
                .min_size(egui::vec2(inner_w, big(28.0, 32.0)));
                if tip(ui.add(copy_btn), "Copy playable Lua snippet for the active mode").clicked() {
                    ctx.copy_text(snippet.to_string());
                }
            });
    }

    fn draw_timeline_pane(
        &mut self,
        ui: &mut egui::Ui,
        engine: &mut Engine,
        ctx: &egui::Context,
        snippet: &str,
    ) {
        let is_pico = pico();
        let stroke_w = if is_pico { 2.0_f32 } else { 1.0_f32 };
        let playhead = self.playhead_step(ctx);
        let active_count = self.active_step_count();

        // Top toolbar
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let play_btn = egui::Button::new(
                egui::RichText::new("Play").font(ui_font()).color(BG()),
            )
            .fill(GREEN());
            if tip(ui.add(play_btn), "Play the 16-step sequence (Space)").clicked() {
                self.play_timeline(engine);
            }
            style::new_mark(ui);

            let clear_btn = egui::Button::new(
                egui::RichText::new("Clear").font(ui_font()).color(TEXT()),
            )
            .fill(PANEL_HI());
            if tip(ui.add(clear_btn), "Clear all steps").clicked() {
                self.notes = [None; STEPS];
                self.play_start = None;
            }

            let rand_btn = egui::Button::new(
                egui::RichText::new("Random").font(ui_font()).color(TEXT()),
            )
            .fill(PANEL_HI());
            if tip(ui.add(rand_btn), "Generate a random pentatonic pattern").clicked() {
                self.randomize_pattern();
            }

            let oct_dn = egui::Button::new(
                egui::RichText::new("Oct -").font(ui_font()).color(TEXT()),
            )
            .fill(PANEL_HI());
            if tip(ui.add(oct_dn), "Shift all notes down one octave").clicked() {
                self.shift_octave(-1);
            }

            let oct_up = egui::Button::new(
                egui::RichText::new("Oct +").font(ui_font()).color(TEXT()),
            )
            .fill(PANEL_HI());
            if tip(ui.add(oct_up), "Shift all notes up one octave").clicked() {
                self.shift_octave(1);
            }

            let steps_text = format!("{active_count}/{STEPS} steps");
            if ui.available_width() >= 96.0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(steps_text)
                            .font(mono_font())
                            .color(DIM()),
                    );
                });
            } else {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(steps_text)
                        .font(mono_font())
                        .color(DIM()),
                );
            }
        });

        ui.add_space(6.0);

        // Compute heights so the piano roll, volume strip, and compact footer fit cleanly
        let avail_h = ui.available_height();
        let bottom_box_h = big(34.0, 38.0);
        let vol_header_h = 20.0;
        let vol_strip_h = big(74.0, 84.0);
        let step_num_h = 20.0;
        let min_grid_h = 140.0;
        let grid_h = (avail_h - bottom_box_h - vol_header_h - vol_strip_h - step_num_h - 52.0)
            .max(min_grid_h);

        let key_axis_w = big(52.0, 58.0);
        let total_w = ui.available_width().max(240.0);
        let grid_w = (total_w - key_axis_w).max(160.0);
        let step_w = grid_w / STEPS as f32;
        let row_h = grid_h / PITCHES as f32;

        // Step index header strip
        let (hdr_rect, _) =
            ui.allocate_exact_size(egui::vec2(total_w, step_num_h), egui::Sense::hover());
        let hp = ui.painter();
        for s in 0..STEPS {
            let x = hdr_rect.left() + key_axis_w + s as f32 * step_w;
            let is_beat = s % 4 == 0;
            let is_play = playhead.is_some_and(|(idx, _)| idx == s);
            let col = if is_play {
                CYAN()
            } else if is_beat {
                TEXT()
            } else {
                DIM()
            };
            hp.text(
                egui::pos2(x + step_w * 0.5, hdr_rect.center().y),
                egui::Align2::CENTER_CENTER,
                format!("{}", s + 1),
                mono_font(),
                col,
            );
        }

        // Piano-roll grid + key axis
        let (roll_rect, roll_resp) = ui.allocate_exact_size(
            egui::vec2(total_w, grid_h),
            egui::Sense::click_and_drag(),
        );
        let grid_rect = egui::Rect::from_min_max(
            egui::pos2(roll_rect.left() + key_axis_w, roll_rect.top()),
            roll_rect.max,
        );

        let p = ui.painter_at(roll_rect);
        p.rect_filled(roll_rect, 0.0, BG());

        // Rows: top = MAX_MIDI (C5), bottom = MIN_MIDI (C3)
        for row in 0..PITCHES {
            let midi = MAX_MIDI - row as i32;
            let y0 = grid_rect.top() + row as f32 * row_h;
            let y1 = y0 + row_h;
            let black = is_black_key(midi);
            let is_c = midi.rem_euclid(12) == 0;

            // Key axis cell
            let key_rect = egui::Rect::from_min_max(
                egui::pos2(roll_rect.left(), y0),
                egui::pos2(grid_rect.left(), y1),
            );
            let key_bg = if black { PANEL() } else { PANEL_HI() };
            p.rect_filled(key_rect, 0.0, key_bg);
            if is_c || row_h >= 16.0 {
                let label = if is_c {
                    midi_name(midi)
                } else {
                    NOTE_NAMES[midi.rem_euclid(12) as usize].to_string()
                };
                p.text(
                    egui::pos2(key_rect.right() - 4.0, key_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    label,
                    mono_font(),
                    if is_c { ACCENT() } else if black { DIM() } else { SOFT() },
                );
            }

            // Grid row background
            let row_rect = egui::Rect::from_min_max(
                egui::pos2(grid_rect.left(), y0),
                egui::pos2(grid_rect.right(), y1),
            );
            let row_bg = if black {
                PANEL()
            } else {
                BG()
            };
            p.rect_filled(row_rect, 0.0, row_bg);

            // Row horizontal divider (crisp octave line on C)
            if is_c {
                p.hline(
                    roll_rect.x_range(),
                    y1,
                    egui::Stroke::new(stroke_w, STROKE()),
                );
            } else {
                p.hline(
                    grid_rect.x_range(),
                    y1,
                    egui::Stroke::new(1.0_f32, BORDER()),
                );
            }
        }

        // Vertical step dividers & alternating beat shading
        for s in 0..=STEPS {
            let x = grid_rect.left() + s as f32 * step_w;
            if s < STEPS && (s / 4) % 2 == 1 {
                let col_shade = egui::Rect::from_min_max(
                    egui::pos2(x, grid_rect.top()),
                    egui::pos2(x + step_w, grid_rect.bottom()),
                );
                p.rect_filled(col_shade, 0.0, egui::Color32::from_white_alpha(7));
            }
            let is_bar = s % 4 == 0;
            p.vline(
                x,
                grid_rect.y_range(),
                egui::Stroke::new(
                    if is_bar { stroke_w } else { 1.0_f32 },
                    if is_bar { STROKE() } else { BORDER() },
                ),
            );
        }

        // Active note blocks
        for s in 0..STEPS {
            if let Some(midi) = self.notes[s] {
                if (MIN_MIDI..=MAX_MIDI).contains(&midi) {
                    let row = (MAX_MIDI - midi) as usize;
                    let x0 = grid_rect.left() + s as f32 * step_w + 1.0;
                    let x1 = x0 + step_w - 2.0;
                    let y0 = grid_rect.top() + row as f32 * row_h + 1.0;
                    let y1 = y0 + row_h - 2.0;
                    let nrect = egui::Rect::from_min_max(
                        egui::pos2(x0, y0),
                        egui::pos2(x1.max(x0 + 2.0), y1.max(y0 + 2.0)),
                    );
                    let is_play = playhead.is_some_and(|(idx, _)| idx == s);
                    let fill = if is_play {
                        CYAN()
                    } else if (s / 4) % 2 == 0 {
                        ACCENT()
                    } else {
                        CYAN()
                    };
                    p.rect_filled(nrect, 0.0, fill);
                    if is_pico {
                        // Beveled pixel-tile note block: 2px BORDER outline + 2px top/left highlight + 2px bottom/right shade
                        let inner = nrect.shrink(2.0);
                        if inner.width() >= 4.0 && inner.height() >= 4.0 {
                            let hi = shade_color(fill, 75);
                            let lo = shade_color(fill, -85);
                            p.rect_filled(
                                egui::Rect::from_min_max(
                                    inner.min,
                                    egui::pos2(inner.right(), inner.top() + 2.0),
                                ),
                                0.0,
                                hi,
                            );
                            p.rect_filled(
                                egui::Rect::from_min_max(
                                    inner.min,
                                    egui::pos2(inner.left() + 2.0, inner.bottom()),
                                ),
                                0.0,
                                hi,
                            );
                            p.rect_filled(
                                egui::Rect::from_min_max(
                                    egui::pos2(inner.left(), inner.bottom() - 2.0),
                                    inner.max,
                                ),
                                0.0,
                                lo,
                            );
                            p.rect_filled(
                                egui::Rect::from_min_max(
                                    egui::pos2(inner.right() - 2.0, inner.top()),
                                    inner.max,
                                ),
                                0.0,
                                lo,
                            );
                        }
                        p.rect_stroke(
                            nrect,
                            0.0,
                            egui::Stroke::new(2.0_f32, BORDER()),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        p.rect_stroke(
                            nrect,
                            0.0,
                            egui::Stroke::new(1.0_f32, STROKE()),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
        }

        // Animated playhead column
        if let Some((idx, pos)) = playhead {
            let hx0 = grid_rect.left() + idx as f32 * step_w;
            let hx_rect = egui::Rect::from_min_max(
                egui::pos2(hx0, grid_rect.top()),
                egui::pos2(hx0 + step_w, grid_rect.bottom()),
            );
            p.rect_filled(hx_rect, 0.0, egui::Color32::from_white_alpha(24));
            let line_x = grid_rect.left() + pos * step_w;
            p.vline(
                line_x,
                grid_rect.y_range(),
                egui::Stroke::new(2.0_f32, GREEN()),
            );
        }

        // Outer border around piano roll
        p.rect_stroke(
            roll_rect,
            0.0,
            egui::Stroke::new(stroke_w, BORDER()),
            egui::StrokeKind::Inside,
        );

        // Pointer interaction on the grid: left-click/drag paints, right-click clears
        let primary_down = ui.input(|i| i.pointer.primary_down());
        let secondary_down = ui.input(|i| i.pointer.secondary_down());
        if !primary_down {
            self.last_painted = None;
        }
        if let Some(pos) = roll_resp.interact_pointer_pos() {
            if grid_rect.contains(pos) {
                let step = (((pos.x - grid_rect.left()) / step_w).floor() as usize).min(STEPS - 1);
                let row = (((pos.y - grid_rect.top()) / row_h).floor() as usize).min(PITCHES - 1);
                let midi = MAX_MIDI - row as i32;

                if secondary_down {
                    self.notes[step] = None;
                    self.last_painted = None;
                } else if primary_down {
                    if self.last_painted != Some((step, midi)) {
                        self.notes[step] = Some(midi);
                        self.last_painted = Some((step, midi));
                        self.preview_note(engine, midi, self.vols[step]);
                    }
                }
            } else if roll_resp.clicked_by(egui::PointerButton::Primary)
                && pos.x >= roll_rect.left()
                && pos.x < grid_rect.left()
            {
                // Clicking a piano key previews that pitch
                let row = (((pos.y - grid_rect.top()) / row_h).floor() as usize).min(PITCHES - 1);
                let midi = MAX_MIDI - row as i32;
                self.preview_note(engine, midi, 0.75);
            }
        }
        if roll_resp.hovered() {
            style::help_if(
                true,
                "Left-click/drag to paint notes, right-click to clear a step, click piano keys to preview",
            );
        }

        ui.add_space(4.0);

        // Volume strip header
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Volume").font(ui_font()).color(DIM()));
            ui.label(
                egui::RichText::new("(drag bars 0.1..1.0)")
                    .font(ui_font())
                    .color(DIM()),
            );
        });

        // 16 vertical volume bars
        let (vol_rect, vol_resp) = ui.allocate_exact_size(
            egui::vec2(total_w, vol_strip_h),
            egui::Sense::click_and_drag(),
        );
        let vol_grid = egui::Rect::from_min_max(
            egui::pos2(vol_rect.left() + key_axis_w, vol_rect.top()),
            vol_rect.max,
        );
        let vp = ui.painter_at(vol_rect);
        vp.rect_filled(vol_rect, 0.0, BG());

        // Axis label
        let axis_rect = egui::Rect::from_min_max(
            vol_rect.min,
            egui::pos2(vol_grid.left(), vol_rect.bottom()),
        );
        vp.rect_filled(axis_rect, 0.0, PANEL());
        vp.text(
            egui::pos2(axis_rect.right() - 4.0, axis_rect.top() + 10.0),
            egui::Align2::RIGHT_CENTER,
            "1.0",
            mono_font(),
            DIM(),
        );
        vp.text(
            egui::pos2(axis_rect.right() - 4.0, axis_rect.bottom() - 10.0),
            egui::Align2::RIGHT_CENTER,
            "0.1",
            mono_font(),
            DIM(),
        );

        for s in 0..STEPS {
            let x0 = vol_grid.left() + s as f32 * step_w;
            let bar_rect = egui::Rect::from_min_max(
                egui::pos2(x0 + 2.0, vol_grid.top() + 3.0),
                egui::pos2(x0 + step_w - 2.0, vol_grid.bottom() - 3.0),
            );
            let v = self.vols[s].clamp(0.1, 1.0);
            let is_play = playhead.is_some_and(|(idx, _)| idx == s);
            let active = self.notes[s].is_some();
            let col = if is_play {
                GREEN()
            } else if active {
                if (s / 4) % 2 == 0 {
                    ACCENT()
                } else {
                    CYAN()
                }
            } else {
                PANEL_HI()
            };

            if is_pico {
                // Chunky stacked pixel-LED segments: 4px tall with 2px vertical gaps
                let seg_h = 4.0_f32;
                let gap = 2.0_f32;
                let stride = seg_h + gap;
                let max_segs = ((bar_rect.height() + gap) / stride).floor().max(1.0) as usize;
                let lit_segs = ((max_segs as f32) * v).round().clamp(1.0, max_segs as f32) as usize;
                for i in 0..lit_segs {
                    let sy1 = bar_rect.bottom() - i as f32 * stride;
                    let sy0 = (sy1 - seg_h).max(bar_rect.top());
                    let seg = egui::Rect::from_min_max(
                        egui::pos2(bar_rect.left(), sy0),
                        egui::pos2(bar_rect.right(), sy1),
                    );
                    vp.rect_filled(seg, 0.0, col);
                    vp.rect_stroke(
                        seg,
                        0.0,
                        egui::Stroke::new(1.0_f32, BORDER()),
                        egui::StrokeKind::Inside,
                    );
                }
            } else {
                let h = bar_rect.height() * v;
                let filled = egui::Rect::from_min_max(
                    egui::pos2(bar_rect.left(), bar_rect.bottom() - h),
                    bar_rect.max,
                );
                vp.rect_filled(filled, 0.0, col);
                vp.rect_stroke(
                    filled,
                    0.0,
                    egui::Stroke::new(1.0_f32, STROKE()),
                    egui::StrokeKind::Inside,
                );
            }
            if s % 4 == 0 {
                vp.vline(
                    x0,
                    vol_grid.y_range(),
                    egui::Stroke::new(stroke_w, STROKE()),
                );
            }
        }
        vp.rect_stroke(
            vol_rect,
            0.0,
            egui::Stroke::new(stroke_w, BORDER()),
            egui::StrokeKind::Inside,
        );

        if let Some(pos) = vol_resp.interact_pointer_pos() {
            if vol_grid.contains(pos) && (vol_resp.clicked() || vol_resp.dragged()) {
                let step = (((pos.x - vol_grid.left()) / step_w).floor() as usize).min(STEPS - 1);
                let norm = 1.0 - ((pos.y - vol_grid.top()) / vol_grid.height()).clamp(0.0, 1.0);
                self.vols[step] = norm.clamp(0.1, 1.0);
            }
        }

        ui.add_space(6.0);
        let _ = snippet;
        self.draw_lua_footer(ui, engine, ctx);
    }

    fn draw_single_pane(
        &mut self,
        ui: &mut egui::Ui,
        engine: &mut Engine,
        ctx: &egui::Context,
        snippet: &str,
    ) {
        let is_pico = pico();
        ui.horizontal_wrapped(|ui| {
            let play_btn = egui::Button::new(
                egui::RichText::new("Play SFX").font(ui_font()).color(BG()),
            )
            .fill(GREEN());
            if tip(ui.add(play_btn), "Preview the current single sound effect (Space)").clicked() {
                engine.shared.borrow_mut().audio.play_synth(&self.synth);
            }
            style::new_mark(ui);
            ui.label(
                egui::RichText::new(format!(
                    "preset: {}  |  wave: {}  |  {} Hz  |  {} s",
                    self.preset_name,
                    wave_name(self.synth.wave),
                    fmt_num(self.synth.freq),
                    fmt_num(self.synth.dur)
                ))
                .font(mono_font())
                .color(SOFT()),
            );
        });

        ui.add_space(10.0);

        // Waveform preview card
        let card_h = big(140.0, 160.0);
        let (card, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), card_h),
            egui::Sense::hover(),
        );
        let p = ui.painter_at(card);
        p.rect_filled(card, 0.0, BG());
        p.hline(
            card.x_range(),
            card.center().y,
            egui::Stroke::new(1.0_f32, BORDER()),
        );
        let samples = crate::audio::render_synth(&self.synth);
        if samples.len() >= 2 {
            let w = card.width().max(1.0);
            let h = card.height() * 0.42;
            let cy = card.center().y;
            let cols = (w as usize).max(2);
            let mut pts = Vec::with_capacity(cols);
            for i in 0..cols {
                let idx = (i * (samples.len() - 1)) / (cols - 1);
                let x = card.left() + (i as f32 / (cols - 1) as f32) * w;
                let y = cy - samples[idx].clamp(-1.0, 1.0) * h;
                pts.push(egui::pos2(x, y));
            }
            p.add(egui::Shape::line(
                pts,
                egui::Stroke::new(if is_pico { 2.0_f32 } else { 1.5_f32 }, CYAN()),
            ));
        }
        p.rect_stroke(
            card,
            0.0,
            egui::Stroke::new(if is_pico { 2.0_f32 } else { 1.0_f32 }, BORDER()),
            egui::StrokeKind::Inside,
        );

        ui.add_space(10.0);
        let _ = snippet;
        self.draw_lua_footer(ui, engine, ctx);
    }

    fn draw_lua_footer(
        &mut self,
        ui: &mut egui::Ui,
        engine: &mut Engine,
        ctx: &egui::Context,
    ) {
        let is_pico = pico();
        let stroke_w = if is_pico { 2.0_f32 } else { 1.0_f32 };
        let clean = sanitize_sfx_name(&self.sound_name);
        let call = format!("sfx(\"{clean}\")");
        let footer_h = big(34.0, 38.0);
        let (bar_rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(120.0), footer_h),
            egui::Sense::hover(),
        );
        let fp = ui.painter_at(bar_rect);
        fp.rect_filled(bar_rect, 0.0, PANEL());
        fp.rect_stroke(
            bar_rect,
            0.0,
            egui::Stroke::new(stroke_w, BORDER()),
            egui::StrokeKind::Inside,
        );

        let inner = bar_rect.shrink2(egui::vec2(8.0, 4.0));
        let mut bar_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        bar_ui.set_clip_rect(inner);
        bar_ui.label(
            egui::RichText::new("Use in Lua:")
                .font(ui_font())
                .color(DIM()),
        );
        bar_ui.label(
            egui::RichText::new(&call)
                .font(mono_font())
                .color(CYAN()),
        );
        bar_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let save_btn = egui::Button::new(
                egui::RichText::new("Save").font(ui_font()).color(BG()),
            )
            .fill(ACCENT());
            if tip(ui.add(save_btn), "Save current sound to sfx/<name>.json").clicked() {
                self.save_current_sound(engine);
            }
            let copy_btn = egui::Button::new(
                egui::RichText::new("Copy").font(ui_font()).color(TEXT()),
            )
            .fill(PANEL_HI());
            if tip(ui.add(copy_btn), "Copy sfx(\"<name>\") call to clipboard").clicked() {
                ctx.copy_text(call.clone());
            }
        });
    }
}
