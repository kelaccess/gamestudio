//! The game world: objects (nodes), camera, environment and pixel effects.
//! Objects live in a generational arena so Lua handles stay safe after deletion.

use crate::assets::{MeshId, TexId};
use glam::{EulerRot, Mat4, Quat, Vec3};
use rapier3d::prelude::RigidBodyHandle;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Handle {
    pub idx: u32,
    pub gen: u32,
}

impl Handle {
    pub fn pack(self) -> u64 {
        self.idx as u64 | ((self.gen as u64) << 32)
    }
    pub fn unpack(v: u64) -> Self {
        Self { idx: v as u32, gen: (v >> 32) as u32 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BodyDesc {
    /// "static", "dynamic", "kinematic" or "character"
    pub kind: String,
    /// "auto", "box", "sphere", "capsule", "cylinder" or "mesh"
    pub shape: String,
    pub mass: f32,
    pub friction: f32,
    pub bounce: f32,
    /// Sensors detect overlaps (touching) but don't collide.
    pub sensor: bool,
}

impl Default for BodyDesc {
    fn default() -> Self {
        Self { kind: "static".into(), shape: "auto".into(), mass: 1.0, friction: 0.6, bounce: 0.0, sensor: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LightDesc {
    pub color: [f32; 3],
    pub range: f32,
    pub intensity: f32,
}

impl Default for LightDesc {
    fn default() -> Self {
        Self { color: [1.0, 0.85, 0.6], range: 8.0, intensity: 1.5 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CameraDesc {
    pub active: bool,
    pub priority: i32,
    pub fov: f32,
}

impl Default for CameraDesc {
    fn default() -> Self {
        Self { active: true, priority: 0, fov: 60.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ScriptVar {
    Bool(bool),
    Num(f64),
    Str(String),
}

#[derive(Clone, Debug)]
pub struct Object {
    pub name: String,
    pub tag: String,
    /// Mesh name: a primitive ("cube") or a project file ("assets/tree.obj"). Empty = no mesh.
    pub mesh_src: String,
    pub mesh: Option<MeshId>,
    pub texture_src: String,
    pub texture: Option<TexId>,
    pub pos: Vec3,
    /// Euler rotation in degrees (x = pitch, y = yaw, z = roll).
    pub rot: Vec3,
    pub scale: Vec3,
    /// sRGB colour with alpha.
    pub color: [f32; 4],
    pub visible: bool,
    pub unlit: bool,
    pub emissive: f32,
    pub tile: f32,
    pub light: Option<LightDesc>,
    pub camera: Option<CameraDesc>,
    pub body: Option<BodyDesc>,
    pub rb: Option<RigidBodyHandle>,
    pub script: String,
    pub script_vars: std::collections::BTreeMap<String, ScriptVar>,
    pub parent: Option<Handle>,
    /// Part of the saved scene (as opposed to spawned at runtime by Lua).
    pub from_scene: bool,
    /// Survives scene switches (`go("level2")`); set from Lua with `o.keep = true`.
    pub keep: bool,
    /// Transform was changed by script/editor; physics body must be teleported.
    pub dirty: bool,
}

impl Default for Object {
    fn default() -> Self {
        Self {
            name: "object".into(),
            tag: String::new(),
            mesh_src: String::new(),
            mesh: None,
            texture_src: String::new(),
            texture: None,
            pos: Vec3::ZERO,
            rot: Vec3::ZERO,
            scale: Vec3::ONE,
            color: [1.0; 4],
            visible: true,
            unlit: false,
            emissive: 0.0,
            tile: 1.0,
            light: None,
            camera: None,
            body: None,
            rb: None,
            script: String::new(),
            script_vars: std::collections::BTreeMap::new(),
            parent: None,
            from_scene: false,
            keep: false,
            dirty: false,
        }
    }
}

pub fn euler_to_quat(rot_deg: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, rot_deg.y.to_radians(), rot_deg.x.to_radians(), rot_deg.z.to_radians())
}

pub fn quat_to_euler(q: Quat) -> Vec3 {
    let (y, x, z) = q.to_euler(EulerRot::YXZ);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

impl Object {
    pub fn quat(&self) -> Quat {
        euler_to_quat(self.rot)
    }
    pub fn local_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.quat(), self.pos)
    }
}

struct Slot {
    gen: u32,
    obj: Option<Object>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Style {
    Retro,
    Modern,
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub pos: Vec3,
    /// Degrees. 0 looks down -Z.
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    /// Some(half-height) for orthographic (isometric / top-down) cameras.
    pub ortho: Option<f32>,
    pub near: f32,
    pub far: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { pos: Vec3::new(0.0, 4.0, 10.0), yaw: 0.0, pitch: -18.0, fov: 60.0, ortho: None, near: 0.1, far: 500.0 }
    }
}

impl Camera {
    pub fn forward(&self) -> Vec3 {
        let (y, p) = (self.yaw.to_radians(), self.pitch.to_radians());
        Vec3::new(-y.sin() * p.cos(), p.sin(), -y.cos() * p.cos())
    }
    pub fn right(&self) -> Vec3 {
        self.forward().cross(Vec3::Y).normalize_or(Vec3::X)
    }
    pub fn look_at(&mut self, target: Vec3) {
        let d = target - self.pos;
        if d.length_squared() < 1e-8 {
            return;
        }
        let d = d.normalize();
        self.yaw = (-d.x).atan2(-d.z).to_degrees();
        self.pitch = d.y.clamp(-1.0, 1.0).asin().to_degrees();
    }
    pub fn view(&self) -> Mat4 {
        Mat4::look_to_rh(self.pos, self.forward(), Vec3::Y)
    }
    pub fn proj(&self, aspect: f32) -> Mat4 {
        match self.ortho {
            Some(h) => Mat4::orthographic_rh(-h * aspect, h * aspect, -h, h, -self.far, self.far),
            None => Mat4::perspective_rh(self.fov.to_radians(), aspect, self.near, self.far),
        }
    }
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.proj(aspect) * self.view()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Env {
    pub style: Style,
    pub sky_top: [f32; 3],
    pub sky_bottom: [f32; 3],
    pub ambient: [f32; 3],
    pub ambient_strength: f32,
    /// Direction the sun light travels *towards* is the negative of this (it points at the sun).
    pub sun_dir: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_strength: f32,
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub shadows: bool,
    pub gravity: [f32; 3],
    /// Render look (preset + the individual dials). An empty preset means "from `style`" (old projects).
    pub look: Look,
}

/// How the 3D scene is drawn. Presets fill these in; moving any dial makes the look "custom".
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Look {
    /// "retro", "modern", "ps1", "n64", "clean", "custom" ("" = derive from `Env::style`).
    pub preset: String,
    /// 0 = lighting per vertex (blocky, retro) .. 1 = per pixel (smooth).
    pub smooth_light: f32,
    /// 0 = sharp nearest-neighbour textures .. 1 = smooth filtered textures.
    pub smooth_tex: f32,
    /// Shiny highlights and rim light, 0..1.
    pub shine: f32,
    /// Sun shadow darkness, 0 = no shadows.
    pub shadow: f32,
    /// 0 = hard shadow edges .. 1 = soft.
    pub shadow_soft: f32,
    /// Filmic roll-off of very bright light, 0..1.
    pub tonemap: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self { preset: String::new(), smooth_light: 0.0, smooth_tex: 0.0, shine: 0.0, shadow: 0.0, shadow_soft: 0.0, tonemap: 0.0 }
    }
}

/// Built-in looks: (id, display name, description).
pub const LOOK_PRESETS: &[(&str, &str, &str)] = &[
    ("retro", "Retro", "chunky pixels, lighting per vertex, sharp textures"),
    ("modern", "Modern", "full resolution, smooth lighting, soft shadows, shine"),
    ("ps1", "PS1", "wobbly vertices, warped textures, dithered 15-bit color"),
    ("n64", "N64", "low-res with blurry filtered textures and soft colors"),
    ("clean", "Clean pixel", "big pixels but smooth lighting and crisp shadows"),
    ("cute", "Cute", "soft pastel pixels, gentle lighting, cozy shadows"),
];

/// The dials a preset sets: the look plus pixel size, wobble, warp, dither and color levels.
pub fn look_preset(id: &str) -> Option<(Look, f32, f32, f32, f32, u32)> {
    let l = |smooth_light, smooth_tex, shine, shadow, shadow_soft, tonemap| Look { preset: id.to_string(), smooth_light, smooth_tex, shine, shadow, shadow_soft, tonemap };
    Some(match id {
        //                      light tex  shine shadow soft tone   pixel jitter affine dither levels
        "retro" => (l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0), 3.0, 0.0, 0.0, 0.0, 0),
        "modern" => (l(1.0, 1.0, 1.0, 1.0, 0.5, 1.0), 1.0, 0.0, 0.0, 0.0, 0),
        "ps1" => (l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0), 3.0, 0.5, 0.8, 0.6, 32),
        "n64" => (l(0.0, 1.0, 0.0, 0.0, 0.0, 0.3), 2.0, 0.0, 0.0, 0.25, 32),
        "clean" => (l(1.0, 0.0, 0.4, 0.8, 0.0, 1.0), 3.0, 0.0, 0.0, 0.0, 0),
        "cute" => (l(1.0, 0.0, 0.25, 0.45, 0.85, 0.6), 2.0, 0.0, 0.0, 0.2, 0),
        _ => return None,
    })
}

impl Env {
    /// Fills in the look for projects saved before looks existed (only `style` was stored).
    pub fn normalize(&mut self) {
        if self.look.preset.is_empty() {
            let id = if self.style == Style::Modern { "modern" } else { "retro" };
            if let Some((l, ..)) = look_preset(id) {
                self.look = l;
            }
        }
    }
}

impl World {
    /// Highest-priority active camera node (tie-broken by most recently created handle).
    pub fn active_camera_handle(&self) -> Option<Handle> {
        self.iter()
            .filter_map(|(h, o)| {
                let c = o.camera.as_ref()?;
                if c.active { Some(((c.priority, h.pack()), h)) } else { None }
            })
            .max_by_key(|(k, _)| *k)
            .map(|(_, h)| h)
    }

    /// Copies the winning active camera node's transform and FOV onto `self.camera`.
    pub fn apply_active_camera(&mut self) -> bool {
        let Some(h) = self.active_camera_handle() else { return false };
        let Some(fov) = self.get(h).and_then(|o| o.camera.as_ref()).map(|c| c.fov) else { return false };
        let m = self.world_matrix(h);
        let pos = m.w_axis.truncate();
        let fwd = (-m.z_axis.truncate()).normalize_or(Vec3::NEG_Z);
        self.camera.pos = pos;
        self.camera.look_at(pos + fwd);
        self.camera.fov = fov.clamp(10.0, 150.0);
        self.camera.ortho = None;
        true
    }

    /// Applies a look preset (also sets pixel size, wobble, warp, dither and color levels).
    pub fn apply_look_preset(&mut self, id: &str) -> bool {
        let Some((l, pixel, jitter, affine, dither, levels)) = look_preset(id) else { return false };
        self.env.style = if l.smooth_light >= 0.5 { Style::Modern } else { Style::Retro };
        self.env.look = l;
        self.fx.pixel = pixel;
        self.fx.jitter = jitter;
        self.fx.affine = affine;
        self.fx.dither = dither;
        self.fx.levels = levels;
        if id == "cute" {
            self.fx.palette = "cute".to_string();
            self.fx.palette_strength = 0.55;
        }
        true
    }
}

impl Default for Env {
    fn default() -> Self {
        Self {
            style: Style::Retro,
            sky_top: [0.33, 0.55, 0.92],
            sky_bottom: [0.86, 0.9, 0.96],
            ambient: [0.62, 0.68, 0.82],
            ambient_strength: 0.45,
            sun_dir: [0.45, 0.8, 0.35],
            sun_color: [1.0, 0.95, 0.85],
            sun_strength: 1.0,
            fog_color: [0.86, 0.9, 0.96],
            fog_start: 40.0,
            fog_end: 140.0,
            shadows: true,
            gravity: [0.0, -20.0, 0.0],
            look: Look::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PixelFx {
    /// Size of one game pixel in screen pixels (1 = full resolution).
    pub pixel: f32,
    /// 0..1 ordered dithering strength.
    pub dither: f32,
    /// Colour levels per channel (0 = unlimited).
    pub levels: u32,
    /// Palette name ("none", "pico8", ...) or "custom".
    pub palette: String,
    /// sRGB colours used when a palette is active.
    pub palette_colors: Vec<[f32; 3]>,
    pub scanlines: f32,
    pub vignette: f32,
    /// Retro vertex snapping (PS1 wobble), 0..1.
    pub jitter: f32,
    /// Retro affine texture warping, 0..1.
    pub affine: f32,
    /// How strongly the palette replaces the real colors, 0..1.
    pub palette_strength: f32,
    /// 0 = grey, 1 = normal, 2 = very colorful.
    pub saturation: f32,
    /// 1 = normal.
    pub contrast: f32,
}

impl Default for PixelFx {
    fn default() -> Self {
        Self {
            pixel: 3.0,
            dither: 0.0,
            levels: 0,
            palette: "none".into(),
            palette_colors: Vec::new(),
            scanlines: 0.0,
            vignette: 0.15,
            jitter: 0.0,
            affine: 0.0,
            palette_strength: 1.0,
            saturation: 1.0,
            contrast: 1.0,
        }
    }
}

pub struct World {
    slots: Vec<Slot>,
    free: Vec<u32>,
    pub camera: Camera,
    pub env: Env,
    pub fx: PixelFx,
}

impl World {
    pub fn new() -> Self {
        Self { slots: Vec::new(), free: Vec::new(), camera: Camera::default(), env: Env::default(), fx: PixelFx::default() }
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.free.clear();
        self.camera = Camera::default();
    }

    pub fn spawn(&mut self, obj: Object) -> Handle {
        if let Some(idx) = self.free.pop() {
            let slot = &mut self.slots[idx as usize];
            slot.gen = slot.gen.wrapping_add(1);
            slot.obj = Some(obj);
            Handle { idx, gen: slot.gen }
        } else {
            self.slots.push(Slot { gen: 1, obj: Some(obj) });
            Handle { idx: self.slots.len() as u32 - 1, gen: 1 }
        }
    }

    pub fn get(&self, h: Handle) -> Option<&Object> {
        self.slots.get(h.idx as usize).filter(|s| s.gen == h.gen).and_then(|s| s.obj.as_ref())
    }

    pub fn get_mut(&mut self, h: Handle) -> Option<&mut Object> {
        self.slots.get_mut(h.idx as usize).filter(|s| s.gen == h.gen).and_then(|s| s.obj.as_mut())
    }

    pub fn alive(&self, h: Handle) -> bool {
        self.get(h).is_some()
    }

    /// Removes an object and all its children. Returns every removed object (for physics cleanup).
    pub fn destroy(&mut self, h: Handle) -> Vec<Object> {
        let mut out = Vec::new();
        if !self.alive(h) {
            return out;
        }
        for child in self.children(h) {
            out.extend(self.destroy(child));
        }
        let slot = &mut self.slots[h.idx as usize];
        if let Some(o) = slot.obj.take() {
            out.push(o);
        }
        self.free.push(h.idx);
        out
    }

    pub fn iter(&self) -> impl Iterator<Item = (Handle, &Object)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.obj.as_ref().map(|o| (Handle { idx: i as u32, gen: s.gen }, o)))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Handle, &mut Object)> {
        self.slots
            .iter_mut()
            .enumerate()
            .filter_map(|(i, s)| {
                let gen = s.gen;
                s.obj.as_mut().map(|o| (Handle { idx: i as u32, gen }, o))
            })
    }

    pub fn count(&self) -> usize {
        self.slots.iter().filter(|s| s.obj.is_some()).count()
    }

    pub fn find(&self, name: &str) -> Option<Handle> {
        self.iter().find(|(_, o)| o.name == name).map(|(h, _)| h)
    }

    pub fn children(&self, h: Handle) -> Vec<Handle> {
        self.iter().filter(|(_, o)| o.parent == Some(h)).map(|(c, _)| c).collect()
    }

    /// Reparents `child` under `new_parent` (or root when `None`), preserving its world transform
    /// and rejecting cycles. Returns true if the parent changed.
    /// Whether making `p` the parent of `child` would form a loop. Bounded, so a loop already in a
    /// broken file can't hang it (counts as a loop).
    pub fn would_cycle(&self, child: Handle, p: Handle) -> bool {
        let mut cur = Some(p);
        for _ in 0..=256 {
            match cur {
                Some(a) if a == child => return true,
                Some(a) => cur = self.get(a).and_then(|o| o.parent),
                None => return false,
            }
        }
        true
    }

    pub fn set_parent(&mut self, child: Handle, new_parent: Option<Handle>) -> bool {
        if !self.alive(child) {
            return false;
        }
        if let Some(p) = new_parent {
            if !self.alive(p) || p == child {
                return false;
            }
            // Reject cycles (cannot parent under own descendant).
            if self.would_cycle(child, p) {
                return false;
            }
        }
        if self.get(child).unwrap().parent == new_parent {
            return false;
        }
        let world_m = self.world_matrix(child);
        let local_m = match new_parent {
            Some(p) => self.world_matrix(p).inverse() * world_m,
            None => world_m,
        };
        let (scale, rot, pos) = local_m.to_scale_rotation_translation();
        if let Some(o) = self.get_mut(child) {
            o.parent = new_parent;
            o.pos = pos;
            o.rot = quat_to_euler(rot);
            o.scale = scale;
            o.dirty = true;
        }
        true
    }

    /// World matrix of an object (walks up the parent chain).
    pub fn world_matrix(&self, h: Handle) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        let mut cur = Some(h);
        let mut depth = 0;
        while let Some(c) = cur {
            let Some(o) = self.get(c) else { break };
            m = o.local_matrix() * m;
            cur = o.parent;
            depth += 1;
            if depth > 64 {
                break;
            }
        }
        m
    }

    /// World matrices for every slot (None for empty slots), computed with memoisation.
    pub fn world_matrices(&self) -> Vec<Option<Mat4>> {
        let mut out: Vec<Option<Mat4>> = vec![None; self.slots.len()];
        fn calc(w: &World, i: usize, out: &mut Vec<Option<Mat4>>, depth: u32) -> Mat4 {
            if let Some(m) = out[i] {
                return m;
            }
            let o = w.slots[i].obj.as_ref().unwrap();
            let local = o.local_matrix();
            let m = match o.parent {
                Some(p) if depth < 64 && w.alive(p) => calc(w, p.idx as usize, out, depth + 1) * local,
                _ => local,
            };
            out[i] = Some(m);
            m
        }
        for i in 0..self.slots.len() {
            if self.slots[i].obj.is_some() {
                calc(self, i, &mut out, 0);
            }
        }
        out
    }

    pub fn world_pos(&self, h: Handle) -> Vec3 {
        self.world_matrix(h).w_axis.truncate()
    }

    /// Makes a unique name based on `base` ("cube", "cube2", ...).
    pub fn unique_name(&self, base: &str) -> String {
        if self.find(base).is_none() {
            return base.to_string();
        }
        let stem = base.trim_end_matches(|c: char| c.is_ascii_digit());
        for n in 2.. {
            let cand = format!("{stem}{n}");
            if self.find(&cand).is_none() {
                return cand;
            }
        }
        unreachable!()
    }
}

/// sRGB (0..1) to linear.
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn lin3(c: [f32; 3]) -> [f32; 3] {
    [srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2])]
}

#[cfg(test)]
mod parent_loop_tests {
    use super::*;

    #[test]
    fn existing_loops_cannot_hang_reparenting() {
        let mut w = World::new();
        let a = w.spawn(Object::default());
        let b = w.spawn(Object::default());
        let c = w.spawn(Object::default());
        // A loop as a broken file could load it (assigned directly, bypassing the checks).
        w.get_mut(a).unwrap().parent = Some(b);
        w.get_mut(b).unwrap().parent = Some(a);
        assert!(w.would_cycle(c, a), "a parent chain that never ends counts as a loop");
        assert!(!w.set_parent(c, Some(a)), "and must not hang or be accepted");
        assert!(w.would_cycle(a, a), "own parent");
        let d = w.spawn(Object::default());
        assert!(w.set_parent(d, Some(c)), "normal parenting still works");
        assert!(w.would_cycle(c, d), "parent under own child");
    }
}
