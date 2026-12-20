//! Sound: file playback (wav/ogg), looping music and a tiny chiptune synth with presets.
//! If no audio device is available everything silently becomes a no-op.

use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const RATE: u32 = 44100;
/// Longest sound `render_synth` will produce (the designer goes to 2 s; scripts can ask for more).
const MAX_SYNTH_SECS: f32 = 10.0;

#[derive(Clone)]
struct Bytes(Arc<Vec<u8>>);
impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

pub struct Audio {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    sinks: Vec<Sink>,
    music: Option<Sink>,
    cache: HashMap<PathBuf, Bytes>,
    pub master: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Square,
    Pulse,
    Saw,
    Triangle,
    Sine,
    Noise,
}

#[derive(Clone, Debug)]
pub struct Synth {
    pub wave: Wave,
    pub freq: f32,
    /// Frequency change in Hz per second.
    pub slide: f32,
    pub dur: f32,
    pub vol: f32,
    pub attack: f32,
    pub release: f32,
    /// Vibrato depth (fraction of frequency) and rate (Hz).
    pub vibrato: f32,
    pub vib_rate: f32,
    /// Second note (arpeggio jump) as a frequency multiplier, applied halfway through. 1 = off.
    pub arp: f32,
}

impl Default for Synth {
    fn default() -> Self {
        Self { wave: Wave::Square, freq: 440.0, slide: 0.0, dur: 0.2, vol: 0.5, attack: 0.005, release: 0.08, vibrato: 0.0, vib_rate: 6.0, arp: 1.0 }
    }
}

pub fn wave_from_name(s: &str) -> Wave {
    match s {
        "pulse" => Wave::Pulse,
        "saw" => Wave::Saw,
        "tri" | "triangle" => Wave::Triangle,
        "sine" => Wave::Sine,
        "noise" => Wave::Noise,
        _ => Wave::Square,
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SfxAsset {
    pub mode: String, // "timeline" or "sliders"
    pub wave: String,
    pub step_ms: f32,
    pub notes: Vec<Option<i32>>,
    pub vols: Vec<f32>,
    pub freq: f32,
    pub slide: f32,
    pub dur: f32,
    pub vol: f32,
    pub attack: f32,
    pub release: f32,
    pub vibrato: f32,
    pub vib_rate: f32,
    pub arp: f32,
}

pub fn sanitize_sfx_name(name: &str) -> String {
    let trimmed = name.trim();
    let base = trimmed.strip_suffix(".json").unwrap_or(trimmed);
    let mut out = String::with_capacity(base.len());
    for c in base.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c.to_ascii_lowercase());
        } else if (c.is_whitespace() || c == '.' || c == '/' || c == '\\')
            && !out.is_empty()
            && !out.ends_with('_')
        {
            out.push('_');
        }
    }
    let out = out.trim_matches(|c| c == '_' || c == '-').to_string();
    if out.is_empty() {
        "sound".into()
    } else {
        out
    }
}

pub fn list_sfx_assets(root: &Path) -> Vec<String> {
    let dir = root.join("sfx");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("json") {
                p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect();
    names.sort();
    names
}

pub fn load_sfx_asset(root: &Path, name: &str) -> Option<SfxAsset> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
        return None;
    }
    let clean = sanitize_sfx_name(trimmed);
    let path = root.join("sfx").join(format!("{clean}.json"));
    let data = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn save_sfx_asset(root: &Path, name: &str, asset: &SfxAsset) -> Result<PathBuf, String> {
    let dir = root.join("sfx");
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't create sfx dir: {e}"))?;
    let clean = sanitize_sfx_name(name);
    let path = dir.join(format!("{clean}.json"));
    let json = serde_json::to_string_pretty(asset)
        .map_err(|e| format!("can't serialize sfx '{clean}': {e}"))?;
    std::fs::write(&path, json).map_err(|e| format!("can't write sfx '{}': {e}", path.display()))?;
    Ok(path)
}

pub fn preset(name: &str) -> Option<Synth> {
    let d = Synth::default();
    Some(match name {
        "jump" => Synth { wave: Wave::Square, freq: 260.0, slide: 1400.0, dur: 0.16, vol: 0.35, ..d },
        "coin" => Synth { wave: Wave::Pulse, freq: 988.0, dur: 0.22, vol: 0.3, arp: 1.335, ..d },
        "hit" => Synth { wave: Wave::Noise, freq: 900.0, slide: -3000.0, dur: 0.18, vol: 0.45, ..d },
        "explode" => Synth { wave: Wave::Noise, freq: 300.0, slide: -500.0, dur: 0.6, vol: 0.55, release: 0.4, ..d },
        "laser" => Synth { wave: Wave::Saw, freq: 1500.0, slide: -5000.0, dur: 0.18, vol: 0.25, ..d },
        "powerup" => Synth { wave: Wave::Triangle, freq: 330.0, slide: 900.0, dur: 0.5, vol: 0.45, vibrato: 0.04, vib_rate: 14.0, arp: 1.5, ..d },
        "blip" => Synth { wave: Wave::Square, freq: 660.0, dur: 0.05, vol: 0.25, release: 0.02, ..d },
        "step" => Synth { wave: Wave::Noise, freq: 2500.0, slide: -6000.0, dur: 0.05, vol: 0.18, release: 0.03, ..d },
        "lose" => Synth { wave: Wave::Square, freq: 400.0, slide: -500.0, dur: 0.7, vol: 0.35, vibrato: 0.03, ..d },
        _ => return None,
    })
}

/// Note name ("C4", "F#3", "Bb5") to frequency in Hz.
pub fn note_freq(name: &str) -> Option<f32> {
    let mut chars = name.chars();
    let base = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (acc, oct) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    let octave: i32 = oct.parse().unwrap_or(4);
    let semis = base + acc + (octave + 1) * 12 - 69;
    Some(440.0 * 2f32.powf(semis as f32 / 12.0))
}

pub fn render_synth(s: &Synth) -> Vec<f32> {
    let dur = if s.dur.is_finite() { s.dur.clamp(0.005, MAX_SYNTH_SECS) } else { 0.005 };
    let n = (dur * RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    let mut noise_val = 0.0f32;
    let mut lfsr: u32 = 0xACE1;
    let mut last_phase_int = 0i64;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let mut f = (s.freq + s.slide * t).max(10.0);
        if s.arp != 1.0 && t > s.dur * 0.4 {
            f *= s.arp;
        }
        if s.vibrato > 0.0 {
            f *= 1.0 + s.vibrato * (t * s.vib_rate * std::f32::consts::TAU).sin();
        }
        phase += f / RATE as f32;
        let p = phase.fract();
        let v = match s.wave {
            Wave::Square => if p < 0.5 { 1.0 } else { -1.0 },
            Wave::Pulse => if p < 0.25 { 1.0 } else { -1.0 },
            Wave::Saw => p * 2.0 - 1.0,
            Wave::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
            Wave::Sine => (p * std::f32::consts::TAU).sin(),
            Wave::Noise => {
                let pi = (phase * 2.0) as i64;
                if pi != last_phase_int {
                    last_phase_int = pi;
                    let bit = (lfsr ^ (lfsr >> 1)) & 1;
                    lfsr = (lfsr >> 1) | (bit << 14);
                    noise_val = if lfsr & 1 == 1 { 1.0 } else { -1.0 };
                }
                noise_val
            }
        };
        let env_a = if s.attack > 0.0 { (t / s.attack).min(1.0) } else { 1.0 };
        let env_r = if s.release > 0.0 { ((s.dur - t) / s.release).clamp(0.0, 1.0) } else { 1.0 };
        out.push(v * s.vol * env_a * env_r * 0.6);
    }
    out
}

impl Audio {
    pub fn new() -> Self {
        let (stream, handle) = match OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(e) => {
                eprintln!("[gamestudio] audio disabled: {e}");
                (None, None)
            }
        };
        Self { _stream: stream, handle, sinks: Vec::new(), music: None, cache: HashMap::new(), master: 1.0 }
    }

    fn bytes(&mut self, path: &Path) -> Result<Bytes, String> {
        if let Some(b) = self.cache.get(path) {
            return Ok(b.clone());
        }
        let data = std::fs::read(path).map_err(|e| format!("can't read sound '{}': {e}", path.display()))?;
        let b = Bytes(Arc::new(data));
        self.cache.insert(path.to_path_buf(), b.clone());
        Ok(b)
    }

    fn new_sink(&mut self) -> Option<Sink> {
        self.sinks.retain(|s| !s.empty());
        let h = self.handle.as_ref()?;
        Sink::try_new(h).ok()
    }

    pub fn play_file(&mut self, path: &Path, vol: f32, pitch: f32) -> Result<(), String> {
        if self.handle.is_none() {
            return Ok(());
        }
        let b = self.bytes(path)?;
        let dec = Decoder::new(Cursor::new(b)).map_err(|e| format!("can't decode '{}': {e}", path.display()))?;
        if let Some(sink) = self.new_sink() {
            sink.set_volume(vol * self.master);
            sink.set_speed(pitch.max(0.05));
            sink.append(dec);
            self.sinks.push(sink);
        }
        Ok(())
    }

    pub fn play_music(&mut self, path: &Path, vol: f32) -> Result<(), String> {
        self.stop_music();
        let Some(h) = self.handle.as_ref() else { return Ok(()) };
        let sink = Sink::try_new(h).map_err(|e| e.to_string())?;
        let b = self.bytes(path)?;
        let dec = Decoder::new(Cursor::new(b)).map_err(|e| format!("can't decode '{}': {e}", path.display()))?;
        sink.set_volume(vol * self.master);
        sink.append(dec.buffered().repeat_infinite());
        self.music = Some(sink);
        Ok(())
    }

    pub fn stop_music(&mut self) {
        if let Some(m) = self.music.take() {
            m.stop();
        }
    }

    pub fn play_synth(&mut self, s: &Synth) {
        if self.handle.is_none() {
            return;
        }
        let samples = render_synth(s);
        if let Some(sink) = self.new_sink() {
            sink.set_volume(self.master);
            sink.append(SamplesBuffer::new(1, RATE, samples));
            self.sinks.push(sink);
        }
    }

    /// Plays a 16-step (or arbitrary length) chiptune sequence of optional `(freq_hz, volume)` notes.
    pub fn play_sequence(&mut self, steps: &[Option<(f32, f32)>], wave: Wave, step_dur: f32) {
        if self.handle.is_none() || steps.is_empty() {
            return;
        }
        let step_dur = step_dur.clamp(0.03, 1.0);
        let step_samples = (RATE as f32 * step_dur) as usize;
        let mut all = Vec::with_capacity(steps.len() * step_samples);
        let d = Synth::default();
        for step in steps {
            match step {
                Some((freq, vol)) => {
                    let s = Synth {
                        wave,
                        freq: *freq,
                        dur: step_dur,
                        vol: vol.clamp(0.0, 1.0),
                        attack: 0.005,
                        release: (step_dur * 0.25).min(0.04),
                        ..d
                    };
                    let mut buf = render_synth(&s);
                    buf.resize(step_samples, 0.0);
                    all.extend_from_slice(&buf);
                }
                None => all.resize(all.len() + step_samples, 0.0),
            }
        }
        if let Some(sink) = self.new_sink() {
            sink.set_volume(self.master);
            sink.append(SamplesBuffer::new(1, RATE, all));
            self.sinks.push(sink);
        }
    }

    pub fn play_sfx_asset(&mut self, asset: &SfxAsset, vol_scale: f32, pitch_scale: f32) {
        let wave = wave_from_name(&asset.wave);
        let vol_scale = vol_scale.max(0.0);
        let pitch_scale = pitch_scale.max(0.05);
        if asset.mode == "timeline" {
            let steps: Vec<Option<(f32, f32)>> = asset
                .notes
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    n.map(|midi| {
                        let freq = 440.0 * 2.0_f32.powf((midi - 69) as f32 / 12.0) * pitch_scale;
                        let vol = (asset.vols.get(i).copied().unwrap_or(0.7) * vol_scale)
                            .clamp(0.0, 1.0);
                        (freq, vol)
                    })
                })
                .collect();
            self.play_sequence(&steps, wave, asset.step_ms / 1000.0);
        } else {
            let syn = Synth {
                wave,
                freq: (asset.freq * pitch_scale).max(10.0),
                slide: asset.slide * pitch_scale,
                dur: asset.dur,
                vol: (asset.vol * vol_scale).clamp(0.0, 1.0),
                attack: asset.attack,
                release: asset.release,
                vibrato: asset.vibrato,
                vib_rate: asset.vib_rate,
                arp: asset.arp,
            };
            self.play_synth(&syn);
        }
    }

    pub fn stop_all(&mut self) {
        for s in self.sinks.drain(..) {
            s.stop();
        }
        self.stop_music();
        self.cache.clear();
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;

    #[test]
    fn huge_or_broken_durations_stay_bounded() {
        for dur in [1e9_f32, f32::INFINITY, f32::NAN, -5.0] {
            let s = Synth { dur, ..Synth::default() };
            assert!(render_synth(&s).len() <= (MAX_SYNTH_SECS * RATE as f32) as usize + 1, "dur {dur}");
        }
    }
}
