//! Sound, music and synth globals.

use super::*;

/// Audio.
pub(super) fn audio(lua: &Lua, g: &Table) -> LResult<()> {
    func!(lua, g, "sfx", |lua, (name, vol, pitch): (String, Option<f32>, Option<f32>)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let v = vol.unwrap_or(1.0);
        let p = pitch.unwrap_or(1.0);
        if let Some(asset) = audio::load_sfx_asset(&st.assets.root, &name) {
            st.audio.play_sfx_asset(&asset, v, p);
            return Ok(());
        }
        if let Some(mut syn) = audio::preset(&name) {
            syn.vol = (syn.vol * v.max(0.0)).clamp(0.0, 1.0);
            syn.freq = (syn.freq * p.max(0.05)).max(10.0);
            syn.slide *= p.max(0.05);
            st.audio.play_synth(&syn);
            return Ok(());
        }
        let mut full = st.assets.resolve(&name);
        if !full.exists() {
            for ext in ["wav", "ogg", "mp3"] {
                let candidate = st.assets.root.join("assets").join(format!("{name}.{ext}"));
                if candidate.exists() {
                    full = candidate;
                    break;
                }
            }
        }
        if let Err(e) = st.audio.play_file(&full, v, p) {
            st.console.error(e);
        }
        Ok(())
    });
    func!(lua, g, "music", |lua, (path, vol): (String, Option<f32>)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let full = st.assets.resolve(&path);
        if let Err(e) = st.audio.play_music(&full, vol.unwrap_or(0.7)) {
            st.console.error(e);
        }
        Ok(())
    });
    func!(lua, g, "stop_music", |lua, ()| {
        sh(lua).borrow_mut().audio.stop_music();
        Ok(())
    });
    func!(lua, g, "synth", |lua, (p, overrides): (Value, Option<Table>)| {
        let mut syn = match &p {
            Value::String(n) => {
                let n = n.to_str()?.to_string();
                audio::preset(&n).ok_or_else(|| err(format!("unknown synth preset '{n}' (jump, coin, hit, explode, laser, powerup, blip, step, lose)")))?
            }
            _ => Synth::default(),
        };
        let tables: Vec<&Table> = match (&p, &overrides) {
            (Value::Table(t), _) => vec![t],
            (_, Some(t)) => vec![t],
            _ => vec![],
        };
        for t in tables {
            if let Ok(w) = t.get::<String>("wave") {
                syn.wave = audio::wave_from_name(&w);
            }
            match t.get::<Value>("freq")? {
                Value::String(n) => syn.freq = audio::note_freq(&n.to_str()?).unwrap_or(syn.freq),
                v => {
                    if let Some(f) = numf(&v) {
                        syn.freq = f;
                    }
                }
            }
            if let Ok(v) = t.get::<f32>("slide") {
                syn.slide = v;
            }
            if let Ok(v) = t.get::<f32>("dur") {
                syn.dur = v;
            }
            if let Ok(v) = t.get::<f32>("vol") {
                syn.vol = v;
            }
            if let Ok(v) = t.get::<f32>("attack") {
                syn.attack = v;
            }
            if let Ok(v) = t.get::<f32>("release") {
                syn.release = v;
            }
            if let Ok(v) = t.get::<f32>("vibrato") {
                syn.vibrato = v;
            }
            if let Ok(v) = t.get::<f32>("arp") {
                syn.arp = v;
            }
        }
        sh(lua).borrow_mut().audio.play_synth(&syn);
        Ok(())
    });
    func!(lua, g, "beep", |lua, (freq, dur, wave): (Value, Option<f32>, Option<String>)| {
        let f = match &freq {
            Value::String(n) => audio::note_freq(&n.to_str()?).unwrap_or(440.0),
            v => numf(v).unwrap_or(440.0),
        };
        let syn = Synth { freq: f, dur: dur.unwrap_or(0.12), wave: audio::wave_from_name(wave.as_deref().unwrap_or("square")), vol: 0.35, ..Default::default() };
        sh(lua).borrow_mut().audio.play_synth(&syn);
        Ok(())
    });
    func!(lua, g, "note", |_, name: String| Ok(audio::note_freq(&name)));
    Ok(())
}
