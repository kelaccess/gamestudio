//! State shared between the engine, the Lua API and the editor.

use crate::assets::Assets;
use crate::audio::Audio;
use crate::hud::HudCmd;
use crate::input::Input;
use crate::physics::Physics;
use crate::world::{Handle, Object, World};
use glam::{Mat4, Vec2, Vec3};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub level: Level,
    pub text: String,
}

#[derive(Default)]
pub struct Console {
    pub lines: Vec<LogLine>,
}

impl Console {
    pub fn log(&mut self, level: Level, text: impl Into<String>) {
        let text = text.into();
        let tag = match level {
            Level::Info => "",
            Level::Warn => "[warn] ",
            Level::Error => "[error] ",
        };
        eprintln!("{tag}{text}");
        self.lines.push(LogLine { level, text });
        if self.lines.len() > 2000 {
            self.lines.drain(..500);
        }
    }
    pub fn info(&mut self, t: impl Into<String>) {
        self.log(Level::Info, t)
    }
    pub fn warn(&mut self, t: impl Into<String>) {
        self.log(Level::Warn, t)
    }
    pub fn error(&mut self, t: impl Into<String>) {
        self.log(Level::Error, t)
    }
}

pub struct Shared {
    pub root: PathBuf,
    pub world: World,
    pub physics: Physics,
    pub assets: Assets,
    pub audio: Audio,
    pub input: Input,
    pub console: Console,
    pub hud: Vec<HudCmd>,
    /// Current game text font from `font(name)` (0 = default).
    pub hud_font: u8,
    /// Low-res game resolution of the last frame.
    pub screen: Vec2,
    pub view_proj: Mat4,
    pub time: f64,
    pub frame: u64,
    pub quit_requested: bool,
    pub restart_requested: bool,
    /// Newly spawned objects that still need their object script attached.
    pub pending_scripts: Vec<Handle>,
    /// Handles destroyed since the last script sweep (drained to clean Lua registry tables).
    pub dead_handles: Vec<Handle>,
    pub fps: f32,
    /// CPU time of the last frame (logic + render submission), in ms.
    pub cpu_ms: f32,
    pub stats: crate::render::RenderStats,
    /// Scene the running game is in (`scene()` in Lua).
    pub scene_name: String,
    /// Set by `go(name)`; the engine switches scenes at the end of the frame.
    pub scene_request: Option<String>,
    /// Trigger zones (sensor bodies): what overlapped them last frame, and what entered / left this frame.
    pub overlaps: HashMap<Handle, Vec<Handle>>,
    pub entered: HashMap<Handle, Vec<Handle>>,
    pub left: HashMap<Handle, Vec<Handle>>,
}

pub type SharedRc = Rc<RefCell<Shared>>;

impl Shared {
    pub fn new(root: PathBuf) -> Self {
        Self {
            assets: Assets::new(root.clone()),
            root,
            world: World::new(),
            physics: Physics::new(),
            audio: Audio::new(),
            input: Input::new(),
            console: Console::default(),
            hud: Vec::new(),
            hud_font: 0,
            screen: Vec2::new(320.0, 180.0),
            view_proj: Mat4::IDENTITY,
            time: 0.0,
            frame: 0,
            quit_requested: false,
            restart_requested: false,
            pending_scripts: Vec::new(),
            dead_handles: Vec::new(),
            fps: 0.0,
            cpu_ms: 0.0,
            stats: Default::default(),
            scene_name: crate::project::MAIN_SCENE.into(),
            scene_request: None,
            overlaps: HashMap::new(),
            entered: HashMap::new(),
            left: HashMap::new(),
        }
    }

    /// Resolves mesh/texture names, spawns the object, and creates its physics body if it has one.
    pub fn spawn(&mut self, mut obj: Object, make_body: bool) -> Handle {
        if !obj.mesh_src.is_empty() {
            match self.assets.mesh(&obj.mesh_src) {
                Ok(id) => obj.mesh = Some(id),
                Err(e) => self.console.error(e),
            }
        }
        if !obj.texture_src.is_empty() {
            match self.assets.texture(&obj.texture_src) {
                Ok(id) => obj.texture = Some(id),
                Err(e) => self.console.error(e),
            }
        }
        let has_script = !obj.script.is_empty();
        let h = self.world.spawn(obj);
        if make_body {
            self.create_body(h);
        }
        if has_script {
            self.pending_scripts.push(h);
        }
        h
    }

    pub fn create_body(&mut self, h: Handle) {
        let Some(o) = self.world.get(h) else { return };
        let Some(desc) = o.body.clone() else { return };
        if let Some(rb) = o.rb {
            self.physics.remove_body(rb);
        }
        let m = self.world.world_matrix(h);
        let (scale, rot, pos) = m.to_scale_rotation_translation();
        let mesh = o.mesh.and_then(|id| self.assets.meshes.get(id).cloned());
        let rb = self.physics.add_body(h, &desc, pos, rot, scale, &o.mesh_src, mesh.as_deref());
        self.world.get_mut(h).unwrap().rb = Some(rb);
    }

    /// Updates trigger zone overlaps after a physics step: fills `entered` / `left`.
    /// Bodies are found by physics; objects without a body count when their centre is inside the zone.
    pub fn update_triggers(&mut self) {
        self.entered.clear();
        self.left.clear();
        let zones: Vec<(Handle, rapier3d::prelude::RigidBodyHandle)> = self
            .world
            .iter()
            .filter(|(_, o)| o.body.as_ref().is_some_and(|b| b.sensor))
            .filter_map(|(h, o)| o.rb.map(|rb| (h, rb)))
            .collect();
        if zones.is_empty() {
            self.overlaps.clear();
            return;
        }
        let mats = self.world.world_matrices();
        let mut next = HashMap::new();
        for (z, rb) in zones {
            let mut now: Vec<Handle> = self.physics.touching(rb);
            if let Some(zm) = mats[z.idx as usize] {
                let inv = zm.inverse();
                let (min, max) = match self.world.get(z).and_then(|o| o.mesh).and_then(|id| self.assets.meshes.get(id)) {
                    Some(md) => (md.min, md.max),
                    None => (glam::Vec3::splat(-0.5), glam::Vec3::splat(0.5)),
                };
                for (h, o) in self.world.iter() {
                    if h == z || o.rb.is_some() || o.mesh.is_none() || o.parent == Some(z) {
                        continue;
                    }
                    let Some(m) = mats[h.idx as usize] else { continue };
                    let p = inv.transform_point3(m.w_axis.truncate());
                    if p.cmpge(min).all() && p.cmple(max).all() {
                        now.push(h);
                    }
                }
            }
            now.retain(|h| {
                *h != z && !self.world.get(*h).is_some_and(|o| o.body.as_ref().is_some_and(|b| b.kind == "static"))
            });
            now.sort_by_key(|h| h.pack());
            now.dedup();
            let prev = self.overlaps.remove(&z).unwrap_or_default();
            let ent: Vec<Handle> = now.iter().filter(|h| !prev.contains(h)).copied().collect();
            let lft: Vec<Handle> = prev.iter().filter(|h| !now.contains(h)).copied().collect();
            if !ent.is_empty() {
                self.entered.insert(z, ent);
            }
            if !lft.is_empty() {
                self.left.insert(z, lft);
            }
            next.insert(z, now);
        }
        self.overlaps = next;
    }

    fn collect_tree(&self, h: Handle, out: &mut Vec<Handle>) {
        if !self.world.alive(h) || out.contains(&h) {
            return;
        }
        out.push(h);
        for child in self.world.children(h) {
            self.collect_tree(child, out);
        }
    }

    pub fn destroy(&mut self, h: Handle) {
        let mut handles = Vec::new();
        self.collect_tree(h, &mut handles);
        self.dead_handles.extend(handles);
        for o in self.world.destroy(h) {
            if let Some(rb) = o.rb {
                self.physics.remove_body(rb);
            }
        }
    }

    /// Pushes script/editor transform changes into physics before a step.
    pub fn sync_to_physics(&mut self) {
        let mut moves = Vec::new();
        for (h, o) in self.world.iter_mut() {
            if let Some(rb) = o.rb {
                let kinematic = o.body.as_ref().is_some_and(|b| b.kind == "kinematic");
                if o.dirty || kinematic {
                    moves.push((h, rb));
                }
                o.dirty = false;
            }
        }
        for (h, rb) in moves {
            let m = self.world.world_matrix(h);
            let (_, rot, pos) = m.to_scale_rotation_translation();
            self.physics.teleport(rb, pos, rot);
        }
    }

    /// Copies dynamic body transforms back onto objects after a step.
    pub fn sync_from_physics(&mut self) {
        let Shared { world, physics, .. } = self;
        for (_, o) in world.iter_mut() {
            let Some(rb) = o.rb else { continue };
            if o.parent.is_some() {
                continue;
            }
            if let Some((pos, rot, dynamic)) = physics.body_transform(rb) {
                if dynamic {
                    o.pos = pos;
                    o.rot = crate::world::quat_to_euler(rot);
                }
            }
        }
    }

    pub fn world_to_screen(&self, p: Vec3) -> Option<Vec2> {
        let c = self.view_proj * p.extend(1.0);
        if c.w <= 0.0 {
            return None;
        }
        let ndc = c.truncate() / c.w;
        Some(Vec2::new((ndc.x * 0.5 + 0.5) * self.screen.x, (0.5 - ndc.y * 0.5) * self.screen.y))
    }
}
