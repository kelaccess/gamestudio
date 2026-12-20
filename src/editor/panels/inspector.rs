//! Inspector: selected object properties, or project settings when nothing is selected.

use super::*;

impl Editor {
    pub(in crate::editor) fn inspector_ui(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let focused = self.focus == Panel::Inspector && !self.game_focus;
        style::panel_header(ui, "Inspector", focused);
        egui::ScrollArea::vertical().id_salt("insp_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            match self.selected {
                Some(h) => self.object_inspector(ui, engine, h),
                None => self.project_inspector(ui, engine),
            }
        });
    }

    pub(in crate::editor) fn object_inspector(&mut self, ui: &mut egui::Ui, engine: &mut Engine, h: Handle) {
        let Some(mut o) = engine.shared.borrow().world.get(h).cloned() else { return };
        let before_mesh = o.mesh_src.clone();
        let before_tex = o.texture_src.clone();
        let before_body = o.body.clone();
        let mut changed = false;
        let models: Vec<String> = self.files.iter().filter(|f| kind_of(f).0 == "model").cloned().collect();
        let images: Vec<String> = self.files.iter().filter(|f| kind_of(f).0 == "image").cloned().collect();
        let scripts: Vec<String> = self.files.iter().filter(|f| kind_of(f).0 == "lua").cloned().collect();
        let mut open_script = None;
        let mut open_presets = false;
        let mut match_cam = false;
        let first = std::mem::take(&mut self.inspector_focus_req);

        // The retro look keeps the common settings up front and folds the rest away.
        let pk = style::pico();
        section(ui, "Object", true, |ui| {
            let r = text_prop(ui, "Name", &mut o.name, "");
            if first {
                r.request_focus();
            }
            changed |= r.changed();
            if !pk {
                changed |= text_prop(ui, "Tag", &mut o.tag, "none").changed();
            }
        });
        section(ui, "Transform", true, |ui| {
            vec3_prop(ui, "Position", &mut o.pos, 0.05, &mut changed);
            vec3_prop(ui, "Rotation", &mut o.rot, 1.0, &mut changed);
            vec3_prop(ui, "Scale", &mut o.scale, 0.02, &mut changed);
        });
        section(ui, if pk { "Look" } else { "Appearance" }, true, |ui| {
            let mut opts: Vec<&str> = vec![""];
            opts.extend(crate::mesh::PRIMITIVES.iter().copied());
            opts.extend(models.iter().map(|s| s.as_str()));
            combo_prop(ui, "Mesh", &mut o.mesh_src, &opts, &mut changed);
            let mut opts: Vec<&str> = vec!["", "grid", "checker"];
            opts.extend(images.iter().map(|s| s.as_str()));
            combo_prop(ui, "Texture", &mut o.texture_src, &opts, &mut changed);
            color4_prop(ui, "Color", &mut o.color, &mut changed);
            if !pk {
                num_prop(ui, "Tiling", &mut o.tile, 0.1..=64.0, 0.05, &mut changed);
                num_prop(ui, "Glow", &mut o.emissive, 0.0..=4.0, 0.01, &mut changed);
                check_prop(ui, "Visible", &mut o.visible, "", &mut changed);
                check_prop(ui, "Unlit", &mut o.unlit, "ignore lighting", &mut changed);
            }
        });
        section(ui, "Script", true, |ui| {
            let mut opts: Vec<&str> = vec!["", PRESET_OPTION];
            opts.extend(scripts.iter().map(|s| s.as_str()));
            let before = o.script.clone();
            combo_prop(ui, "File", &mut o.script, &opts, &mut changed);
            if o.script == PRESET_OPTION {
                // not a file: opens the searchable preset library instead
                o.script = before;
                open_presets = true;
            }
            if !o.script.is_empty() {
                prop(ui, "", |ui| {
                    if ui.button("Open in editor").clicked() {
                        open_script = Some(o.script.clone());
                    }
                });
                if let Ok(src) = std::fs::read_to_string(engine.root.join(&o.script)) {
                    let vars = crate::project::parse_script_vars(&src);
                    if !vars.is_empty() {
                        ui.add_space(2.0);
                        for (name, default_val) in vars {
                            let is_overridden = o.script_vars.contains_key(&name);
                            let mut val = o.script_vars.get(&name).cloned().unwrap_or(default_val);
                            let mut edited = false;
                            let mut reset = false;
                            ui.push_id(("script_var", &name), |ui| {
                                prop(ui, &name, |ui| {
                                    let w = (full_w(ui) - if is_overridden { 24.0 } else { 0.0 }).max(40.0);
                                    match &mut val {
                                        crate::world::ScriptVar::Bool(b) => {
                                            edited |= style::checkbox(ui, b, "").changed();
                                        }
                                        crate::world::ScriptVar::Num(n) => {
                                            let r = clipped_drag(ui, w, |ui| ui.add_sized([w, field_h()], egui::DragValue::new(n).speed(0.05).max_decimals(3)));
                                            style::drag_lock(&r);
                                            edited |= r.changed();
                                        }
                                        crate::world::ScriptVar::Str(s) => {
                                            edited |= ui.add(egui::TextEdit::singleline(s).desired_width(w)).changed();
                                        }
                                    }
                                    if is_overridden && style::tip(ui.small_button("x"), "Reset to script default").clicked() {
                                        reset = true;
                                    }
                                });
                            });
                            if reset {
                                o.script_vars.remove(&name);
                                changed = true;
                            } else if edited {
                                o.script_vars.insert(name, val);
                                changed = true;
                            }
                        }
                    }
                }
            }
        });
        section(ui, "Physics", !pk, |ui| {
            let mut has_body = o.body.is_some();
            let mut toggled = false;
            check_prop(ui, "Body", &mut has_body, "collides with things", &mut toggled);
            if toggled {
                o.body = has_body.then(BodyDesc::default);
                changed = true;
            }
            if let Some(b) = &mut o.body {
                combo_prop(ui, "Kind", &mut b.kind, &["static", "dynamic", "kinematic", "character"], &mut changed);
                combo_prop(ui, "Shape", &mut b.shape, &["auto", "box", "sphere", "capsule", "cylinder", "mesh"], &mut changed);
                num_prop(ui, "Mass", &mut b.mass, 0.01..=1000.0, 0.05, &mut changed);
                num_prop(ui, "Friction", &mut b.friction, 0.0..=2.0, 0.01, &mut changed);
                num_prop(ui, "Bounce", &mut b.bounce, 0.0..=1.0, 0.01, &mut changed);
                check_prop(ui, "Sensor", &mut b.sensor, "only detects overlaps", &mut changed);
            }
        });
        section(ui, "Light", !pk, |ui| {
            let mut has_light = o.light.is_some();
            let mut toggled = false;
            check_prop(ui, "Light", &mut has_light, "emits light", &mut toggled);
            if toggled {
                o.light = has_light.then(LightDesc::default);
                changed = true;
            }
            if let Some(l) = &mut o.light {
                color_prop(ui, "Color", &mut l.color, &mut changed);
                num_prop(ui, "Range", &mut l.range, 0.5..=60.0, 0.05, &mut changed);
                num_prop(ui, "Intensity", &mut l.intensity, 0.0..=8.0, 0.02, &mut changed);
            }
        });
        section(ui, "Camera", o.camera.is_some(), |ui| {
            let mut has_cam = o.camera.is_some();
            let mut toggled = false;
            check_prop(ui, "Camera", &mut has_cam, "game camera", &mut toggled);
            if toggled {
                o.camera = has_cam.then(crate::world::CameraDesc::default);
                changed = true;
            }
            if let Some(c) = &mut o.camera {
                let is_winner = engine.shared.borrow().world.active_camera_handle() == Some(h);
                let note = if is_winner { "active (in use)" } else if c.active { "waiting (lower priority)" } else { "disabled" };
                check_prop(ui, "Active", &mut c.active, note, &mut changed);
                prop(ui, "Priority", |ui| {
                    let w = full_w(ui);
                    let r = clipped_drag(ui, w, |ui| ui.add_sized([w, field_h()], egui::DragValue::new(&mut c.priority).speed(0.25)));
                    style::drag_lock(&r);
                    changed |= r.changed();
                });
                slider_prop(ui, "FOV", &mut c.fov, 20.0..=120.0, &mut changed);
                prop(ui, "", |ui| {
                    let looking = self.view.look_through == Some(h);
                    if ui.selectable_label(looking, "Look through").clicked() {
                        self.view.look_through = if looking { None } else { Some(h) };
                    }
                    if ui.button("Match editor view").clicked() {
                        match_cam = true;
                    }
                });
            }
        });
        if pk {
            section(ui, "More", false, |ui| {
                changed |= text_prop(ui, "Tag", &mut o.tag, "none").changed();
                num_prop(ui, "Tiling", &mut o.tile, 0.1..=64.0, 0.05, &mut changed);
                num_prop(ui, "Glow", &mut o.emissive, 0.0..=4.0, 0.01, &mut changed);
                check_prop(ui, "Visible", &mut o.visible, "", &mut changed);
                check_prop(ui, "Unlit", &mut o.unlit, "ignore lighting", &mut changed);
            });
        }
        if !o.from_scene {
            ui.add_space(6.0);
            ui.label(RichText::new("Spawned by Lua while playing, so it isn't saved with the scene.").color(DIM()).size(sz(13.0)));
        }
        if let Some(s) = open_script {
            let ctx = ui.ctx().clone();
            self.open_file(&ctx, engine, &s);
        }
        if open_presets {
            self.palette.toggle("preset ");
        }
        if !changed && !match_cam {
            return;
        }
        if changed {
            let running = engine.state != RunState::Editing;
            let mut st = engine.shared.borrow_mut();
            if o.mesh_src != before_mesh {
                o.mesh = if o.mesh_src.is_empty() { None } else { st.assets.mesh(&o.mesh_src).map_err(|e| st.console.error(e)).ok() };
            }
            if o.texture_src != before_tex {
                o.texture = if o.texture_src.is_empty() { None } else { st.assets.texture(&o.texture_src).map_err(|e| st.console.error(e)).ok() };
            }
            let body_changed = o.body != before_body || (o.mesh_src != before_mesh && o.body.is_some());
            o.dirty = true;
            if body_changed && o.body.is_none() {
                if let Some(rb) = o.rb.take() {
                    st.physics.remove_body(rb);
                }
            }
            if let Some(slot) = st.world.get_mut(h) {
                *slot = o;
            }
            if running && body_changed {
                st.create_body(h);
            }
            drop(st);
            self.touched = true;
        }
        if match_cam && self.view.match_camera_to_view(engine, h) {
            self.touched = true;
        }
    }

    pub(in crate::editor) fn project_inspector(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let (mut env, mut fx) = {
            let st = engine.shared.borrow();
            (st.world.env.clone(), st.world.fx.clone())
        };
        let (env0, fx0) = (env.clone(), fx.clone());
        let mut changed = false;
        let mut cfg_changed = false;
        let first = std::mem::take(&mut self.inspector_focus_req);
        ui.add(egui::Label::new(RichText::new("Nothing selected. These are the project settings.").color(DIM()).size(sz(13.0))).wrap());
        let pk = style::pico();
        section(ui, "Project", true, |ui| {
            let r = text_prop(ui, "Name", &mut engine.config.name, "");
            if first {
                r.request_focus();
            }
            cfg_changed |= r.changed();
            cfg_changed |= text_prop(ui, "Main file", &mut engine.config.main, "main.lua").changed();
        });
        let mut preset_pick: Option<&'static str> = None;
        let mut advanced = self.prefs.advanced_look;
        section(ui, "Look", true, |ui| {
            prop(ui, "Preset", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    for (id, name, about) in crate::world::LOOK_PRESETS {
                        let on = env.look.preset == *id;
                        if style::tip(ui.selectable_label(on, *name), &format!("{name}: {about}")).clicked() && !on {
                            preset_pick = Some(id);
                        }
                    }
                    if env.look.preset == "custom" {
                        let _ = ui.selectable_label(true, "Custom");
                    }
                });
            });
            slider_prop(ui, "Pixel size", &mut fx.pixel, 1.0..=12.0, &mut changed);
            let before = fx.palette.clone();
            combo_prop(ui, "Palette", &mut fx.palette, crate::palette::NAMES, &mut changed);
            if fx.palette != before {
                fx.palette_colors = crate::palette::named(&fx.palette).unwrap_or_default();
            }
            if fx.palette != "none" {
                slider_prop(ui, "Palette strength", &mut fx.palette_strength, 0.0..=1.0, &mut changed);
            }
            prop(ui, "Advanced", |ui| {
                style::checkbox(ui, &mut advanced, RichText::new("show every dial").color(DIM()));
            });
            if advanced {
                let l = &mut env.look;
                slider_prop(ui, "Smooth lighting", &mut l.smooth_light, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Smooth textures", &mut l.smooth_tex, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Shine", &mut l.shine, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Shadows", &mut l.shadow, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Shadow softness", &mut l.shadow_soft, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Tonemap", &mut l.tonemap, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Wobble", &mut fx.jitter, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Affine warp", &mut fx.affine, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Dither", &mut fx.dither, 0.0..=1.0, &mut changed);
                prop(ui, "Color levels", |ui| {
                    let w = full_w(ui);
                    ui.spacing_mut().slider_width = slider_w(ui, w, "888");
                    changed |= ui.add(egui::Slider::new(&mut fx.levels, 0..=32)).changed();
                });
                slider_prop(ui, "Saturation", &mut fx.saturation, 0.0..=2.0, &mut changed);
                slider_prop(ui, "Contrast", &mut fx.contrast, 0.0..=2.0, &mut changed);
                slider_prop(ui, "Scanlines", &mut fx.scanlines, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Vignette", &mut fx.vignette, 0.0..=1.0, &mut changed);
            }
        });
        if advanced != self.prefs.advanced_look {
            self.prefs.advanced_look = advanced;
            self.prefs.save();
        }
        if let Some(id) = preset_pick {
            self.set_look_preset(engine, id);
            return;
        }
        if env.look != env0.look {
            env.look.preset = "custom".into();
            env.style = if env.look.smooth_light >= 0.5 { Style::Modern } else { Style::Retro };
            if env.look.shadow > 0.0 {
                env.shadows = true;
            }
        }
        section(ui, "Lighting and sky", !pk, |ui| {
            color_prop(ui, "Sky top", &mut env.sky_top, &mut changed);
            color_prop(ui, "Sky bottom", &mut env.sky_bottom, &mut changed);
            color_prop(ui, "Ambient", &mut env.ambient, &mut changed);
            num_prop(ui, "Ambient amt", &mut env.ambient_strength, 0.0..=2.0, 0.01, &mut changed);
            color_prop(ui, "Sun color", &mut env.sun_color, &mut changed);
            num_prop(ui, "Sun amount", &mut env.sun_strength, 0.0..=4.0, 0.01, &mut changed);
            arr3_prop(ui, "Sun direction", &mut env.sun_dir, 0.02, &mut changed);
            color_prop(ui, "Fog color", &mut env.fog_color, &mut changed);
            num_prop(ui, "Fog start", &mut env.fog_start, 0.0..=400.0, 0.5, &mut changed);
            num_prop(ui, "Fog end", &mut env.fog_end, 1.0..=800.0, 0.5, &mut changed);
        });
        section(ui, "Physics", !pk, |ui| {
            arr3_prop(ui, "Gravity", &mut env.gravity, 0.1, &mut changed);
        });
        if cfg_changed {
            engine.scene_dirty = true;
        }
        if changed {
            let mut st = engine.shared.borrow_mut();
            if env.gravity != st.world.env.gravity {
                st.physics.set_gravity(env.gravity);
            }
            st.world.env = env.clone();
            st.world.fx = fx.clone();
            drop(st);
            // Only the fields edited here go into game.json. While playing, the live world also
            // holds whatever Lua changed (palette keys etc.), which must not be saved.
            engine.config.env = merge_changed(&engine.config.env, &env0, &env);
            engine.config.fx = merge_changed(&engine.config.fx, &fx0, &fx);
            engine.scene_dirty = true;
            self.touched = true;
        }
    }

    // ------------------------------------------------------------------ console
}
