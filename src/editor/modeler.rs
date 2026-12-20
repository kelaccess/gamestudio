//! Simplified Blender/Blockbench-style 3D model editor that loads and exports Wavefront `.obj` files in `assets/`.

use super::style::*;
use crate::engine::Engine;
use egui::{Align2, Color32, CornerRadius, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};
use glam::{vec3, Vec3};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::f32::consts::{PI, TAU};

mod knife;
mod paint;
use knife::KnifeState;
use paint::{FaceTile, PaintState, PaintTool};

const MAX_UNDO: usize = 32;
const DEFAULT_MODEL_NAME: &str = "my_model";
const SNAP_STEP: f32 = 0.25_f32;

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditMode {
    Face,
    Vertex,
    Object,
    Sculpt,
    Paint,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SelectTool {
    Box,
    Paint,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SculptBrush {
    Draw,
    Inflate,
    Smooth,
    Grab,
    Flatten,
    Pinch,
}

enum SelectDrag {
    Box { start: Pos2, cur: Pos2, add: bool, sub: bool },
    Paint { sub: bool },
}

struct SculptStroke {
    brush: SculptBrush,
    invert: bool,
    start_screen: Pos2,
    grab_verts: Vec<(usize, Vec3, f32, f32)>,
}

fn mirror_vec(p: Vec3, axis: usize) -> Vec3 {
    match axis {
        0 => vec3(-p.x, p.y, p.z),
        1 => vec3(p.x, -p.y, p.z),
        _ => vec3(p.x, p.y, -p.z),
    }
}

fn edge_key(a: usize, b: usize) -> (usize, usize) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Pre-bevel snapshot and parameters for the interactive Ctrl+B drag.
struct BevelState {
    base: EditMesh,
    face_mode: bool,
    faces: Vec<usize>,
    verts: Vec<usize>,
    /// World-space selection center the drag distance is measured from.
    center: Vec3,
    /// Cursor-to-center distance (px) at the first frame, `None` until the first mouse sample.
    start_dist: Option<f32>,
    /// Last raw cursor-to-center distance (px), used to scale deltas for Shift precision.
    prev_dist: f32,
    /// Effective (precision-scaled) cursor-to-center distance (px).
    eff_dist: f32,
    start_width: f32,
    saved_sel: (BTreeSet<usize>, Option<usize>, BTreeSet<usize>, Option<usize>, bool),
}

#[derive(Clone, Copy, PartialEq)]
struct GizmoDrag {
    axis: usize,
    start_screen: Pos2,
    axis_screen_dir: Vec2,
    world_per_px: f32,
    start_center: Vec3,
}

#[derive(Clone)]
struct EditMesh {
    verts: Vec<Vec3>,
    /// Polygons (tris, quads, or n-gons) with CCW outward winding.
    faces: Vec<Vec<usize>>,
    /// Per-face paint tile, parallel to `faces`. Never push/remove faces directly: use
    /// `push_face_from`, `remove_face_at`, `retain_valid_faces` or `replace_faces_from` (see paint.rs).
    face_paint: Vec<FaceTile>,
    /// Per-face, per-corner uv into the face's tile (parallel to `faces` and each face's vertex
    /// list). Anchors the paint to the surface so vertex moves deform the picture instead of
    /// re-projecting it; edited only through the helpers in paint.rs.
    face_uv: Vec<Vec<[f32; 2]>>,
    /// Edge length in texels of every face tile (8, 16 or 32).
    tile_res: usize,
}

impl EditMesh {
    fn cube() -> Self {
        Self::box_at(Vec3::new(0.0, 0.5, 0.0), Vec3::splat(1.0))
    }

    fn box_at(center: Vec3, size: Vec3) -> Self {
        let h = size * 0.5;
        let verts = vec![
            center + vec3(-h.x, -h.y, -h.z), // 0
            center + vec3(h.x, -h.y, -h.z),  // 1
            center + vec3(h.x, h.y, -h.z),   // 2
            center + vec3(-h.x, h.y, -h.z),  // 3
            center + vec3(-h.x, -h.y, h.z),  // 4
            center + vec3(h.x, -h.y, h.z),   // 5
            center + vec3(h.x, h.y, h.z),    // 6
            center + vec3(-h.x, h.y, h.z),   // 7
        ];
        let faces = vec![
            vec![4, 5, 6, 7], // +Z front
            vec![1, 0, 3, 2], // -Z back
            vec![5, 1, 2, 6], // +X right
            vec![0, 4, 7, 3], // -X left
            vec![7, 6, 2, 3], // +Y top
            vec![0, 1, 5, 4], // -Y bottom
        ];
        Self::from_parts(verts, faces)
    }

    fn pyramid() -> Self {
        let verts = vec![
            vec3(-0.5, 0.0, -0.5), // 0 back-left
            vec3(0.5, 0.0, -0.5),  // 1 back-right
            vec3(0.5, 0.0, 0.5),   // 2 front-right
            vec3(-0.5, 0.0, 0.5),  // 3 front-left
            vec3(0.0, 1.0, 0.0),   // 4 apex
        ];
        let faces = vec![
            vec![0, 1, 2, 3], // -Y bottom
            vec![3, 2, 4],    // +Z front
            vec![2, 1, 4],    // +X right
            vec![1, 0, 4],    // -Z back
            vec![0, 3, 4],    // -X left
        ];
        Self::from_parts(verts, faces)
    }

    fn cylinder(segments: usize) -> Self {
        let segs = segments.max(3);
        let r = 0.5_f32;
        let mut verts = Vec::with_capacity(segs * 2);
        for i in 0..segs {
            let a = (i as f32 / segs as f32) * TAU;
            let x = a.cos() * r;
            let z = -a.sin() * r;
            verts.push(vec3(x, 0.0, z));
            verts.push(vec3(x, 1.0, z));
        }

        let mut faces = Vec::with_capacity(segs + 2);
        let mut top = Vec::with_capacity(segs);
        let mut bottom = Vec::with_capacity(segs);
        for i in 0..segs {
            let n = (i + 1) % segs;
            let b0 = i * 2;
            let t0 = b0 + 1;
            let b1 = n * 2;
            let t1 = b1 + 1;
            faces.push(vec![b0, b1, t1, t0]);
            top.push(t0);
            bottom.push(b0);
        }
        bottom.reverse();
        faces.push(top);
        faces.push(bottom);
        Self::from_parts(verts, faces)
    }

    fn sphere(segments: usize, rings: usize) -> Self {
        let segs = segments.max(6);
        let rings = rings.max(4);
        let r = 0.5_f32;
        let center = vec3(0.0, r, 0.0);

        let mut verts = Vec::new();
        let top_pole = 0;
        verts.push(center + vec3(0.0, r, 0.0));

        for ri in 1..rings {
            let phi = (ri as f32 / rings as f32) * PI;
            let y = phi.cos() * r;
            let ring_r = phi.sin() * r;
            for si in 0..segs {
                let theta = (si as f32 / segs as f32) * TAU;
                let x = theta.cos() * ring_r;
                let z = -theta.sin() * ring_r;
                verts.push(center + vec3(x, y, z));
            }
        }

        let bot_pole = verts.len();
        verts.push(center + vec3(0.0, -r, 0.0));

        let mut faces = Vec::new();
        let ring_start = |ri: usize| -> usize { 1 + (ri - 1) * segs };

        // Top cap triangles.
        let r1 = ring_start(1);
        for si in 0..segs {
            let n = (si + 1) % segs;
            faces.push(vec![top_pole, r1 + si, r1 + n]);
        }

        // Middle quad bands.
        for ri in 1..(rings - 1) {
            let a = ring_start(ri);
            let b = ring_start(ri + 1);
            for si in 0..segs {
                let n = (si + 1) % segs;
                faces.push(vec![a + si, b + si, b + n, a + n]);
            }
        }

        // Bottom cap triangles.
        let rl = ring_start(rings - 1);
        for si in 0..segs {
            let n = (si + 1) % segs;
            faces.push(vec![rl + si, bot_pole, rl + n]);
        }

        Self::from_parts(verts, faces)
    }

    fn plane() -> Self {
        let h = 0.8_f32;
        let verts = vec![
            vec3(-h, 0.0, h),
            vec3(h, 0.0, h),
            vec3(h, 0.0, -h),
            vec3(-h, 0.0, -h),
        ];
        let faces = vec![vec![0, 1, 2, 3]];
        Self::from_parts(verts, faces)
    }

    /// Flat `n` x `n` quad grid in the XZ plane (normal +Y), `size` wide. Face `r * n + c`.
    fn grid(n: usize, size: f32) -> Self {
        let n = n.max(1);
        let step = size / n as f32;
        let o = -size * 0.5;
        let mut verts = Vec::with_capacity((n + 1) * (n + 1));
        for r in 0..=n {
            for c in 0..=n {
                verts.push(vec3(o + c as f32 * step, 0.0, o + r as f32 * step));
            }
        }
        let vi = |r: usize, c: usize| r * (n + 1) + c;
        let mut faces = Vec::with_capacity(n * n);
        for r in 0..n {
            for c in 0..n {
                faces.push(vec![vi(r + 1, c), vi(r + 1, c + 1), vi(r, c + 1), vi(r, c)]);
            }
        }
        Self::from_parts(verts, faces)
    }

    fn cone(segments: usize) -> Self {
        let segs = segments.max(3);
        let r = 0.5_f32;
        let mut verts = Vec::with_capacity(segs + 1);
        for i in 0..segs {
            let a = (i as f32 / segs as f32) * TAU;
            verts.push(vec3(a.cos() * r, 0.0, -a.sin() * r));
        }
        let apex = verts.len();
        verts.push(vec3(0.0, 1.0, 0.0));

        let mut faces = Vec::with_capacity(segs + 1);
        let mut bottom = Vec::with_capacity(segs);
        for i in 0..segs {
            let n = (i + 1) % segs;
            faces.push(vec![i, n, apex]);
            bottom.push(i);
        }
        bottom.reverse();
        faces.push(bottom);
        Self::from_parts(verts, faces)
    }

    fn capsule(segments: usize, half_rings: usize) -> Self {
        let segs = segments.max(6);
        let hrings = half_rings.max(2);
        let r = 0.35_f32;
        let top_c = vec3(0.0, 1.0 - r, 0.0);
        let bot_c = vec3(0.0, r, 0.0);

        let mut verts = Vec::new();
        let top_pole = 0usize;
        verts.push(top_c + vec3(0.0, r, 0.0));

        let mut ring_starts = Vec::new();
        // Top hemisphere rings (excluding pole, including top equator).
        for ri in 1..=hrings {
            let phi = (ri as f32 / hrings as f32) * (PI * 0.5);
            let y = phi.cos() * r;
            let ring_r = phi.sin() * r;
            ring_starts.push(verts.len());
            for si in 0..segs {
                let theta = (si as f32 / segs as f32) * TAU;
                verts.push(top_c + vec3(theta.cos() * ring_r, y, -theta.sin() * ring_r));
            }
        }
        // Bottom hemisphere rings (including bottom equator, excluding pole).
        for ri in 0..hrings {
            let phi = (PI * 0.5) + (ri as f32 / hrings as f32) * (PI * 0.5);
            let y = phi.cos() * r;
            let ring_r = phi.sin() * r;
            ring_starts.push(verts.len());
            for si in 0..segs {
                let theta = (si as f32 / segs as f32) * TAU;
                verts.push(bot_c + vec3(theta.cos() * ring_r, y, -theta.sin() * ring_r));
            }
        }

        let bot_pole = verts.len();
        verts.push(bot_c + vec3(0.0, -r, 0.0));

        let mut faces = Vec::new();
        let first_ring = ring_starts[0];
        for si in 0..segs {
            let n = (si + 1) % segs;
            faces.push(vec![top_pole, first_ring + si, first_ring + n]);
        }
        for w in ring_starts.windows(2) {
            let a = w[0];
            let b = w[1];
            for si in 0..segs {
                let n = (si + 1) % segs;
                faces.push(vec![a + si, b + si, b + n, a + n]);
            }
        }
        let last_ring = *ring_starts.last().unwrap();
        for si in 0..segs {
            let n = (si + 1) % segs;
            faces.push(vec![last_ring + si, bot_pole, last_ring + n]);
        }
        Self::from_parts(verts, faces)
    }

    fn ramp() -> Self {
        let verts = vec![
            vec3(-0.5, 0.0, -0.5), // 0 back-left bottom
            vec3(0.5, 0.0, -0.5),  // 1 back-right bottom
            vec3(0.5, 0.0, 0.5),   // 2 front-right bottom
            vec3(-0.5, 0.0, 0.5),  // 3 front-left bottom
            vec3(-0.5, 1.0, -0.5), // 4 back-left top
            vec3(0.5, 1.0, -0.5),  // 5 back-right top
        ];
        let faces = vec![
            vec![0, 1, 2, 3], // -Y bottom
            vec![1, 0, 4, 5], // -Z back
            vec![3, 2, 5, 4], // +Y/+Z slope
            vec![2, 1, 5],    // +X right
            vec![0, 3, 4],    // -X left
        ];
        Self::from_parts(verts, faces)
    }

    fn primitive_by_kind(kind: &str) -> Option<(Self, &'static str)> {
        match kind.to_ascii_lowercase().as_str() {
            "cube" => Some((Self::cube(), "cube")),
            "sphere" => Some((Self::sphere(12, 8), "sphere")),
            "plane" => Some((Self::plane(), "plane")),
            "cylinder" => Some((Self::cylinder(12), "cylinder")),
            "cone" => Some((Self::cone(12), "cone")),
            "capsule" => Some((Self::capsule(12, 3), "capsule")),
            "ramp" => Some((Self::ramp(), "ramp")),
            "pyramid" => Some((Self::pyramid(), "pyramid")),
            _ => None,
        }
    }

    fn append_mesh(&mut self, mut other: EditMesh, offset: Vec3) -> usize {
        other.sync_face_attrs();
        for v in &mut other.verts {
            *v += offset;
        }
        let v_base = self.verts.len();
        let f_base = self.faces.len();
        self.verts.extend(other.verts);
        for ((f, tile), uvs) in other.faces.into_iter().zip(other.face_paint).zip(other.face_uv) {
            self.push_face_with_uvs(f.into_iter().map(|idx| idx + v_base).collect(), tile, uvs);
        }
        f_base
    }

    #[allow(dead_code)]
    fn next_append_offset(&self) -> Vec3 {
        let count = self.count_components() as f32;
        let step = (count % 5.0) - 0.5;
        vec3(1.1 + step * 0.3, 0.0, ((count * 0.8).sin()) * 0.6)
    }

    fn count_components(&self) -> usize {
        self.list_components().len()
    }

    /// Returns `(seed_face, face_count)` for each connected component in the mesh.
    fn list_components(&self) -> Vec<(usize, usize)> {
        let mut visited = vec![false; self.faces.len()];
        let mut out = Vec::new();
        for fi in 0..self.faces.len() {
            if visited[fi] {
                continue;
            }
            let comp = self.connected_faces(fi);
            let len = comp.len();
            for cf in comp {
                visited[cf] = true;
            }
            out.push((fi, len));
        }
        out
    }

    fn connected_faces(&self, seed_face: usize) -> Vec<usize> {
        self.connected_faces_multi(&[seed_face])
    }

    /// Every face connected (through shared vertices) to any of `seeds`.
    fn connected_faces_multi(&self, seeds: &[usize]) -> Vec<usize> {
        let mut vert_to_faces: HashMap<usize, Vec<usize>> = HashMap::new();
        for (fi, f) in self.faces.iter().enumerate() {
            for &vi in f {
                vert_to_faces.entry(vi).or_default().push(fi);
            }
        }
        let mut visited = vec![false; self.faces.len()];
        let mut queue = VecDeque::new();
        let mut result = Vec::new();
        for &seed_face in seeds {
            if seed_face < self.faces.len() && !visited[seed_face] {
                visited[seed_face] = true;
                queue.push_back(seed_face);
            }
        }
        while let Some(fi) = queue.pop_front() {
            result.push(fi);
            for &vi in &self.faces[fi] {
                if let Some(neighbors) = vert_to_faces.get(&vi) {
                    for &nfi in neighbors {
                        if !visited[nfi] {
                            visited[nfi] = true;
                            queue.push_back(nfi);
                        }
                    }
                }
            }
        }
        result
    }

    fn unique_verts_of_faces(&self, face_indices: &[usize]) -> Vec<usize> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for &fi in face_indices {
            if let Some(f) = self.faces.get(fi) {
                for &vi in f {
                    if vi < self.verts.len() && seen.insert(vi) {
                        out.push(vi);
                    }
                }
            }
        }
        out
    }

    fn face_center(&self, fi: usize) -> Vec3 {
        let f = &self.faces[fi];
        if f.is_empty() {
            return Vec3::ZERO;
        }
        let sum = f.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.verts[vi]);
        sum / (f.len() as f32)
    }

    fn part_center(&self, seed_face: usize) -> Vec3 {
        let faces = self.connected_faces(seed_face);
        let verts = self.unique_verts_of_faces(&faces);
        if verts.is_empty() {
            return Vec3::ZERO;
        }
        let sum = verts.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.verts[vi]);
        sum / (verts.len() as f32)
    }

    fn tri_count(&self) -> usize {
        self.faces.iter().map(|f| f.len().saturating_sub(2)).sum()
    }

    /// Computes outward unit normal using Newell's method.
    fn face_normal(&self, fi: usize) -> Vec3 {
        let f = &self.faces[fi];
        let n = f.len();
        if n < 3 {
            return Vec3::Y;
        }
        let mut normal = Vec3::ZERO;
        for i in 0..n {
            let a = self.verts[f[i]];
            let b = self.verts[f[(i + 1) % n]];
            normal.x += (a.y - b.y) * (a.z + b.z);
            normal.y += (a.z - b.z) * (a.x + b.x);
            normal.z += (a.x - b.x) * (a.y + b.y);
        }
        if normal.length_squared() > 1e-10 {
            normal.normalize()
        } else {
            Vec3::Y
        }
    }

    fn extrude_face(&mut self, fi: usize, dist: f32) -> Option<usize> {
        if fi >= self.faces.len() || self.faces[fi].len() < 3 {
            return None;
        }
        let normal = self.face_normal(fi);
        let old = self.faces[fi].clone();
        let n = old.len();
        let parent = self.parent_paint(fi);
        let mut new_indices = Vec::with_capacity(n);
        for &vi in &old {
            let p = self.verts[vi] + normal * dist;
            new_indices.push(self.verts.len());
            self.verts.push(p);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let side = vec![old[i], old[j], new_indices[j], new_indices[i]];
            match &parent {
                Some(pp) => self.push_face_resampled(side, pp),
                None => self.push_face_from(side, Some(fi)),
            };
        }
        self.faces[fi] = new_indices;
        Some(fi)
    }

    fn inset_face(&mut self, fi: usize, scale: f32) -> Option<usize> {
        if fi >= self.faces.len() || self.faces[fi].len() < 3 {
            return None;
        }
        let center = self.face_center(fi);
        let old = self.faces[fi].clone();
        let n = old.len();
        let s = scale.clamp(0.05, 0.99);
        let parent = self.parent_paint(fi);
        let mut new_indices = Vec::with_capacity(n);
        for &vi in &old {
            let p = center + (self.verts[vi] - center) * s;
            new_indices.push(self.verts.len());
            self.verts.push(p);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            let ring = vec![old[i], old[j], new_indices[j], new_indices[i]];
            match &parent {
                Some(pp) => self.push_face_resampled(ring, pp),
                None => self.push_face_from(ring, Some(fi)),
            };
        }
        self.faces[fi] = new_indices;
        if let Some(pp) = &parent {
            self.retile_face(fi, pp);
        }
        Some(fi)
    }

    fn scale_face(&mut self, fi: usize, factor: f32) {
        if fi >= self.faces.len() {
            return;
        }
        let center = self.face_center(fi);
        let verts = self.unique_verts_of_faces(&[fi]);
        for vi in verts {
            self.verts[vi] = center + (self.verts[vi] - center) * factor;
        }
    }

    fn pinch_face_to_point(&mut self, fi: usize) {
        if fi >= self.faces.len() {
            return;
        }
        let center = self.face_center(fi);
        let old = self.faces[fi].clone();
        if old.is_empty() {
            return;
        }
        let target_vi = old[0];
        let old_set: HashSet<usize> = old.into_iter().collect();
        let snapshot = self.paint_snapshot();
        let mut touched = vec![false; self.faces.len()];
        self.verts[target_vi] = center;

        for (fidx, f) in self.faces.iter().enumerate() {
            touched[fidx] = f.iter().any(|vi| old_set.contains(vi));
        }
        self.remap_face_corners(|vi| if old_set.contains(&vi) { target_vi } else { vi });
        let survivors: Vec<usize> = (0..self.faces.len()).filter(|&fi| self.faces[fi].len() >= 3).collect();
        self.retain_valid_faces();
        for (new_fi, &old_fi) in survivors.iter().enumerate() {
            if touched[old_fi] {
                self.retile_face(new_fi, &snapshot[old_fi]);
            }
        }
        self.prune_unused_verts();
    }

    fn subdivide_face(&mut self, fi: usize) {
        if fi >= self.faces.len() || self.faces[fi].len() < 3 {
            return;
        }
        let center = self.face_center(fi);
        let center_vi = self.verts.len();
        self.verts.push(center);
        let old = self.faces[fi].clone();
        let n = old.len();
        let parent = self.parent_paint(fi);
        for i in 0..n {
            let j = (i + 1) % n;
            let tri = vec![old[i], old[j], center_vi];
            match &parent {
                Some(pp) => self.push_face_resampled(tri, pp),
                None => self.push_face_from(tri, Some(fi)),
            };
        }
        self.remove_face_at(fi);
    }

    fn subdivide_all(&mut self) {
        if self.faces.is_empty() {
            return;
        }
        let mut edge_mid: HashMap<(usize, usize), usize> = HashMap::new();
        let mut new_faces: Vec<(Vec<usize>, Option<usize>)> = Vec::with_capacity(self.faces.len() * 4);

        let snapshot = self.paint_snapshot();
        let old_faces = std::mem::take(&mut self.faces);
        for (fi, f) in old_faces.into_iter().enumerate() {
            let n = f.len();
            if n < 3 {
                continue;
            }
            let center = f.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.verts[vi]) / (n as f32);
            let center_vi = self.verts.len();
            self.verts.push(center);

            let mut mids = Vec::with_capacity(n);
            for i in 0..n {
                let a = f[i];
                let b = f[(i + 1) % n];
                let key = if a < b { (a, b) } else { (b, a) };
                let mid_vi = *edge_mid.entry(key).or_insert_with(|| {
                    let m = (self.verts[a] + self.verts[b]) * 0.5;
                    let idx = self.verts.len();
                    self.verts.push(m);
                    idx
                });
                mids.push(mid_vi);
            }

            for i in 0..n {
                let prev_mid = mids[(i + n - 1) % n];
                let curr_mid = mids[i];
                new_faces.push((vec![f[i], curr_mid, center_vi, prev_mid], Some(fi)));
            }
        }
        self.replace_faces_resampled(&snapshot, new_faces);
    }

    fn move_face(&mut self, fi: usize, delta: Vec3) {
        if fi >= self.faces.len() {
            return;
        }
        let verts = self.unique_verts_of_faces(&[fi]);
        for vi in verts {
            self.verts[vi] += delta;
        }
    }

    fn delete_face(&mut self, fi: usize) {
        if fi >= self.faces.len() {
            return;
        }
        self.remove_face_at(fi);
        self.prune_unused_verts();
    }

    fn duplicate_part(&mut self, seed_face: usize) -> Option<usize> {
        let part_faces = self.connected_faces(seed_face);
        if part_faces.is_empty() {
            return None;
        }
        let part_verts = self.unique_verts_of_faces(&part_faces);
        let mut remap = HashMap::new();
        let offset = vec3(0.65, 0.0, 0.0);
        for vi in part_verts {
            let new_vi = self.verts.len();
            self.verts.push(self.verts[vi] + offset);
            remap.insert(vi, new_vi);
        }
        let new_seed = self.faces.len();
        for fi in part_faces {
            let nf: Vec<usize> = self.faces[fi].iter().map(|vi| remap[vi]).collect();
            self.push_face_from(nf, Some(fi));
        }
        Some(new_seed)
    }

    fn delete_part(&mut self, seed_face: usize) {
        let to_remove: HashSet<usize> = self.connected_faces(seed_face).into_iter().collect();
        if to_remove.is_empty() {
            return;
        }
        let kept: Vec<(Vec<usize>, Option<usize>)> = std::mem::take(&mut self.faces)
            .into_iter()
            .enumerate()
            .filter(|(fi, _)| !to_remove.contains(fi))
            .map(|(fi, f)| (f, Some(fi)))
            .collect();
        self.replace_faces_from(kept);
        self.prune_unused_verts();
    }

    fn weld_vertices(&mut self, threshold: f32) -> usize {
        if self.verts.is_empty() {
            return 0;
        }
        let thresh_sq = threshold * threshold;
        let mut remap = vec![0usize; self.verts.len()];
        let mut new_verts: Vec<Vec3> = Vec::with_capacity(self.verts.len());
        let mut merged = 0usize;

        for (i, &v) in self.verts.iter().enumerate() {
            let mut found = None;
            for (ni, &nv) in new_verts.iter().enumerate() {
                if v.distance_squared(nv) <= thresh_sq {
                    found = Some(ni);
                    break;
                }
            }
            if let Some(ni) = found {
                remap[i] = ni;
                merged += 1;
            } else {
                remap[i] = new_verts.len();
                new_verts.push(v);
            }
        }

        if merged == 0 {
            return 0;
        }

        self.verts = new_verts;
        self.remap_face_corners(|vi| remap[vi]);
        self.retain_valid_faces();
        self.prune_unused_verts();
        merged
    }

    fn prune_unused_verts(&mut self) {
        self.prune_unused_verts_map();
    }

    /// Drops vertices no face uses and returns the old-to-new index map.
    fn prune_unused_verts_map(&mut self) -> HashMap<usize, usize> {
        let mut used = vec![false; self.verts.len()];
        for f in &self.faces {
            for &vi in f {
                if vi < used.len() {
                    used[vi] = true;
                }
            }
        }
        let mut remap = HashMap::new();
        let mut new_verts = Vec::with_capacity(self.verts.len());
        for (old_idx, keep) in used.into_iter().enumerate() {
            if keep {
                remap.insert(old_idx, new_verts.len());
                new_verts.push(self.verts[old_idx]);
            }
        }
        self.verts = new_verts;
        for f in &mut self.faces {
            for vi in f.iter_mut() {
                if let Some(&ni) = remap.get(vi) {
                    *vi = ni;
                }
            }
        }
        remap
    }

    /// Maps every undirected edge `(lo, hi)` to the faces that use it.
    fn edge_faces(&self) -> HashMap<(usize, usize), Vec<usize>> {
        let mut map: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (fi, f) in self.faces.iter().enumerate() {
            let n = f.len();
            for i in 0..n {
                let (a, b) = (f[i], f[(i + 1) % n]);
                if a != b {
                    map.entry(edge_key(a, b)).or_default().push(fi);
                }
            }
        }
        map
    }

    /// Vertices connected (through shared faces) to any of `seeds`, including loose seeds.
    fn linked_verts(&self, seeds: &[usize]) -> Vec<usize> {
        let seed_set: HashSet<usize> = seeds.iter().copied().collect();
        let seed_faces: Vec<usize> = self
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| f.iter().any(|vi| seed_set.contains(vi)))
            .map(|(fi, _)| fi)
            .collect();
        let faces = self.connected_faces_multi(&seed_faces);
        let mut out = self.unique_verts_of_faces(&faces);
        let have: HashSet<usize> = out.iter().copied().collect();
        for &vi in seeds {
            if vi < self.verts.len() && !have.contains(&vi) && seed_set.contains(&vi) {
                out.push(vi);
            }
        }
        out
    }

    /// Ring of quads reached by repeatedly crossing opposite edges, starting by crossing edge
    /// `edge` of quad `seed` (edge `i` runs from `faces[seed][i]` to the next vertex).
    /// Stops at non-quads, open edges, junctions, or when the ring closes.
    fn face_loop(&self, seed: usize, edge: usize) -> Vec<usize> {
        if seed >= self.faces.len() {
            return Vec::new();
        }
        let mut out = vec![seed];
        if self.faces[seed].len() != 4 {
            return out;
        }
        let emap = self.edge_faces();
        let mut seen: HashSet<usize> = HashSet::from([seed]);
        for start_edge in [edge % 4, (edge + 2) % 4] {
            let mut cur = seed;
            let mut e = start_edge;
            loop {
                let f = &self.faces[cur];
                let key = edge_key(f[e], f[(e + 1) % 4]);
                let next = emap
                    .get(&key)
                    .filter(|v| v.len() == 2)
                    .and_then(|v| v.iter().copied().find(|&x| x != cur));
                let Some(next) = next else { break };
                if seen.contains(&next) || self.faces[next].len() != 4 {
                    break;
                }
                let g = &self.faces[next];
                let Some(j) = (0..4).find(|&j| edge_key(g[j], g[(j + 1) % 4]) == key) else { break };
                seen.insert(next);
                out.push(next);
                cur = next;
                e = (j + 2) % 4;
            }
        }
        out
    }

    /// Next vertex of an edge loop: from `cur` (reached from `prev`) continue straight through a
    /// valence-4 vertex surrounded by quads.
    fn edge_loop_step(&self, emap: &HashMap<(usize, usize), Vec<usize>>, prev: usize, cur: usize) -> Option<usize> {
        let on_edge = emap.get(&edge_key(prev, cur)).filter(|v| v.len() == 2)?;
        let incident: Vec<usize> = (0..self.faces.len()).filter(|&fi| self.faces[fi].contains(&cur)).collect();
        if incident.len() != 4 || incident.iter().any(|&fi| self.faces[fi].len() != 4) {
            return None;
        }
        let ring_neighbors = |fi: usize| -> [usize; 2] {
            let f = &self.faces[fi];
            let pos = f.iter().position(|&v| v == cur).unwrap_or(0);
            [f[(pos + 1) % 4], f[(pos + 3) % 4]]
        };
        let mut excluded: HashSet<usize> = HashSet::from([prev]);
        for &fi in on_edge {
            excluded.extend(ring_neighbors(fi));
        }
        let mut cand: HashSet<usize> = HashSet::new();
        for &fi in &incident {
            cand.extend(ring_neighbors(fi));
        }
        cand.retain(|v| !excluded.contains(v) && *v != cur);
        if cand.len() == 1 {
            cand.into_iter().next()
        } else {
            None
        }
    }

    /// Vertices of the edge loop passing through edge `(a, b)`, in walk order.
    fn edge_loop_verts(&self, a: usize, b: usize) -> Vec<usize> {
        if a >= self.verts.len() || b >= self.verts.len() || a == b {
            return Vec::new();
        }
        let emap = self.edge_faces();
        let mut out = vec![a, b];
        let mut seen: HashSet<usize> = HashSet::from([a, b]);
        for (mut prev, mut cur, forward) in [(a, b, true), (b, a, false)] {
            while let Some(next) = self.edge_loop_step(&emap, prev, cur) {
                if !seen.insert(next) {
                    break;
                }
                if forward {
                    out.push(next);
                } else {
                    out.insert(0, next);
                }
                prev = cur;
                cur = next;
            }
        }
        out
    }

    /// Face whose vertex set is the mirror image of face `fi` across `axis`.
    fn mirror_face_partner(&self, fi: usize, axis: usize, tol: f32) -> Option<usize> {
        let f = self.faces.get(fi)?;
        let mut mapped: Vec<usize> = Vec::with_capacity(f.len());
        for &vi in f {
            mapped.push(self.find_mirror_partner(self.verts[vi], axis, tol)?);
        }
        mapped.sort_unstable();
        self.faces.iter().position(|g| {
            if g.len() != mapped.len() {
                return false;
            }
            let mut s = g.clone();
            s.sort_unstable();
            s == mapped
        })
    }

    /// Chamfers the border of the selected face regions with no depth offset (see `bevel_faces_depth`).
    #[cfg(test)]
    fn bevel_faces(&mut self, selected: &[usize], width: f32) -> bool {
        self.bevel_faces_depth(selected, width, 0.0)
    }

    /// Chamfers the border of the selected face fans. Each fan is inset by `width` inside its own
    /// plane; border vertices with a usable outward edge slide `width` along it (a cube-style
    /// chamfer). Border vertices without one (flat regions) stay put and the inner ring is
    /// offset along the normal by `depth * width` (0 = flat inset, 1 = 45 degree band, negative
    /// sinks it). A strip of quads joins the two rings. Fans are split per vertex, so pinch
    /// points get one inner vertex per fan. Returns false when nothing could be beveled.
    fn bevel_faces_depth(&mut self, selected: &[usize], width: f32, depth: f32) -> bool {
        let mut sel: Vec<usize> = selected
            .iter()
            .copied()
            .filter(|&fi| fi < self.faces.len() && self.faces[fi].len() >= 3)
            .collect();
        sel.sort_unstable();
        sel.dedup();
        if sel.is_empty() || width <= 0.0 {
            return false;
        }
        let sel_set: HashSet<usize> = sel.iter().copied().collect();
        let emap = self.edge_faces();
        let snapshot = self.paint_snapshot();

        // Fans: selected faces around a vertex joined through shared edges at that vertex. A vertex
        // touched by two separate fans (pinch point) gets one inner vertex per fan.
        let mut corner_ix: HashMap<(usize, usize), usize> = HashMap::new();
        for &fi in &sel {
            for &v in &self.faces[fi] {
                let next = corner_ix.len();
                corner_ix.entry((fi, v)).or_insert(next);
            }
        }
        let mut dsu: Vec<usize> = (0..corner_ix.len()).collect();
        fn find(dsu: &mut [usize], mut x: usize) -> usize {
            while dsu[x] != x {
                dsu[x] = dsu[dsu[x]];
                x = dsu[x];
            }
            x
        }
        for &fi in &sel {
            let f = &self.faces[fi];
            let n = f.len();
            for i in 0..n {
                let v = f[i];
                for u in [f[(i + n - 1) % n], f[(i + 1) % n]] {
                    if let Some(neigh) = emap.get(&edge_key(v, u)) {
                        for &o in neigh {
                            if o != fi && sel_set.contains(&o) {
                                if let (Some(&x), Some(&y)) = (corner_ix.get(&(fi, v)), corner_ix.get(&(o, v))) {
                                    let (rx, ry) = (find(&mut dsu, x), find(&mut dsu, y));
                                    dsu[rx] = ry;
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut fan_of = |fi: usize, v: usize| -> usize { find(&mut dsu, corner_ix[&(fi, v)]) };

        // Border edges: used by a selected face but by no other selected face.
        let mut border: Vec<(usize, usize, usize)> = Vec::new();
        for &fi in &sel {
            let f = &self.faces[fi];
            let n = f.len();
            for i in 0..n {
                let (a, b) = (f[i], f[(i + 1) % n]);
                let shared = emap
                    .get(&edge_key(a, b))
                    .is_some_and(|v| v.iter().any(|&o| o != fi && sel_set.contains(&o)));
                if !shared {
                    border.push((a, b, fi));
                }
            }
        }
        if border.is_empty() {
            return false;
        }
        let border_verts: BTreeSet<usize> = border.iter().flat_map(|&(a, b, _)| [a, b]).collect();

        // Never let the bevel eat more than ~45% of any edge touching the border.
        let mut min_len = f32::MAX;
        for (&(a, b), _) in &emap {
            if border_verts.contains(&a) || border_verts.contains(&b) {
                min_len = min_len.min(self.verts[a].distance(self.verts[b]));
            }
        }
        let w = width.min(min_len * 0.45).max(1e-4);

        let orig = self.verts.clone();
        let normals: HashMap<usize, Vec3> = sel.iter().map(|&fi| (fi, self.face_normal(fi))).collect();

        // Inward directions (inside the face plane) per (fan, vertex).
        let mut inward: BTreeMap<(usize, usize), Vec<Vec3>> = BTreeMap::new();
        for &(a, b, fi) in &border {
            let dir = (orig[b] - orig[a]).normalize_or_zero();
            let inn = normals[&fi].cross(dir).normalize_or_zero();
            inward.entry((fan_of(fi, a), a)).or_default().push(inn);
            inward.entry((fan_of(fi, b), b)).or_default().push(inn);
        }

        // Average selected-face normal and outward edges per border vertex.
        let mut vert_normal: HashMap<usize, Vec3> = HashMap::new();
        for &fi in &sel {
            for &vi in &self.faces[fi] {
                *vert_normal.entry(vi).or_insert(Vec3::ZERO) += normals[&fi];
            }
        }
        let mut outer_dirs: HashMap<usize, Vec3> = HashMap::new();
        for (&(a, b), faces_on) in &emap {
            if faces_on.iter().any(|fi| sel_set.contains(fi)) {
                continue;
            }
            for (v, u) in [(a, b), (b, a)] {
                if !border_verts.contains(&v) {
                    continue;
                }
                let dir = (orig[u] - orig[v]).normalize_or_zero();
                let n = vert_normal.get(&v).copied().unwrap_or(Vec3::Y).normalize_or_zero();
                // Edges lying in the face plane would only distort the neighbours.
                if dir.dot(n).abs() > 0.2 {
                    *outer_dirs.entry(v).or_insert(Vec3::ZERO) += dir;
                }
            }
        }

        let mut slide: HashMap<usize, Vec3> = HashMap::new();
        let mut inner_map: HashMap<(usize, usize), usize> = HashMap::new();
        for (&(fan, v), dirs) in &inward {
            let miter = if dirs.len() == 2 {
                let denom = (1.0 + dirs[0].dot(dirs[1])).max(0.3);
                (dirs[0] + dirs[1]) / denom
            } else {
                dirs.iter().fold(Vec3::ZERO, |acc, d| acc + *d).normalize_or_zero()
            };
            let down = outer_dirs.get(&v).copied().unwrap_or(Vec3::ZERO).normalize_or_zero();
            let mut ring_pos = orig[v] + miter * w;
            if down == Vec3::ZERO {
                let n = vert_normal.get(&v).copied().unwrap_or(Vec3::Y).normalize_or_zero();
                ring_pos += n * (w * depth);
            } else {
                slide.entry(v).or_insert(down * w);
            }
            inner_map.insert((fan, v), self.verts.len());
            self.verts.push(ring_pos);
        }
        for (v, off) in slide {
            self.verts[v] = orig[v] + off;
        }

        for &fi in &sel {
            for k in 0..self.faces[fi].len() {
                let vi = self.faces[fi][k];
                if let Some(&ni) = inner_map.get(&(fan_of(fi, vi), vi)) {
                    self.faces[fi][k] = ni;
                }
            }
        }
        for &fi in &sel {
            self.retile_face(fi, &snapshot[fi]);
        }
        for &(a, b, fi) in &border {
            let (ia, ib) = (inner_map[&(fan_of(fi, a), a)], inner_map[&(fan_of(fi, b), b)]);
            self.push_face_resampled(vec![ib, ia, a, b], &snapshot[fi]);
        }
        true
    }

    /// Replaces each selected vertex with a small polygon of points slid `width` along every
    /// incident edge. Returns the indices of the new vertices (after compaction).
    fn bevel_verts(&mut self, selected: &[usize], width: f32) -> Vec<usize> {
        let sel: BTreeSet<usize> = selected.iter().copied().filter(|&vi| vi < self.verts.len()).collect();
        if sel.is_empty() || width <= 0.0 {
            return Vec::new();
        }
        let mut min_len = f32::MAX;
        for f in &self.faces {
            let n = f.len();
            for i in 0..n {
                let (a, b) = (f[i], f[(i + 1) % n]);
                if sel.contains(&a) || sel.contains(&b) {
                    min_len = min_len.min(self.verts[a].distance(self.verts[b]));
                }
            }
        }
        if min_len == f32::MAX {
            return Vec::new();
        }
        let w = width.min(min_len * 0.45).max(1e-4);

        let snapshot = self.paint_snapshot();
        let orig = self.verts.clone();
        let mut cut: HashMap<(usize, usize), usize> = HashMap::new();
        let mut cut_vert = |verts: &mut Vec<Vec3>, v: usize, u: usize| -> usize {
            *cut.entry((v, u)).or_insert_with(|| {
                let p = orig[v] + (orig[u] - orig[v]).normalize_or_zero() * w;
                verts.push(p);
                verts.len() - 1
            })
        };
        let mut verts = self.verts.clone();
        let mut cap_edges: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        let mut cap_parent: HashMap<usize, usize> = HashMap::new();
        let mut new_faces: Vec<(Vec<usize>, Option<usize>)> = Vec::with_capacity(self.faces.len() + sel.len());
        for (fi, f) in self.faces.iter().enumerate() {
            let n = f.len();
            let mut nf = Vec::with_capacity(n + 2);
            for i in 0..n {
                let v = f[i];
                if sel.contains(&v) {
                    let p = f[(i + n - 1) % n];
                    let q = f[(i + 1) % n];
                    let ep = cut_vert(&mut verts, v, p);
                    let eq = cut_vert(&mut verts, v, q);
                    nf.push(ep);
                    nf.push(eq);
                    cap_edges.entry(v).or_default().push((eq, ep));
                    cap_parent.entry(v).or_insert(fi);
                } else {
                    nf.push(v);
                }
            }
            new_faces.push((nf, Some(fi)));
        }
        // Cap each fan around a removed vertex: closed fans give a full polygon, open fans (vertex on
        // an open mesh boundary) give a partial polygon closed along the boundary by its last edge.
        for (cap_v, edges) in &cap_edges {
            let next: HashMap<usize, usize> = edges.iter().copied().collect();
            let targets: HashSet<usize> = next.values().copied().collect();
            let mut seen: HashSet<usize> = HashSet::new();
            let mut starts: Vec<usize> = edges.iter().map(|e| e.0).filter(|s| !targets.contains(s)).collect();
            starts.extend(edges.iter().map(|e| e.0));
            for start in starts {
                if seen.contains(&start) {
                    continue;
                }
                let mut ring = vec![start];
                seen.insert(start);
                let mut cur = next[&start];
                while !seen.contains(&cur) {
                    seen.insert(cur);
                    ring.push(cur);
                    match next.get(&cur) {
                        Some(&n) => cur = n,
                        None => break,
                    }
                }
                if ring.len() >= 3 {
                    new_faces.push((ring, cap_parent.get(cap_v).copied()));
                }
            }
        }
        let created: Vec<usize> = cut.values().copied().collect();
        self.verts = verts;
        self.replace_faces_resampled(&snapshot, new_faces);
        let remap = self.prune_unused_verts_map();
        let mut out: Vec<usize> = created.iter().filter_map(|vi| remap.get(vi).copied()).collect();
        out.sort_unstable();
        out
    }

    fn mirror_x_copy(&mut self) {
        let v_base = self.verts.len();
        let orig_verts: Vec<Vec3> = self.verts.iter().map(|v| vec3(-v.x, v.y, v.z)).collect();
        self.verts.extend(orig_verts);
        let orig_faces = self.faces.clone();
        for (fi, mut f) in orig_faces.into_iter().enumerate() {
            f.reverse();
            for vi in &mut f {
                *vi += v_base;
            }
            self.push_face_mirrored(f, Some(fi));
        }
    }

    fn ground(&mut self) {
        if self.verts.is_empty() {
            return;
        }
        let min_y = self.verts.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
        for v in &mut self.verts {
            v.y -= min_y;
        }
    }

    fn center_xz(&mut self) {
        if self.verts.is_empty() {
            return;
        }
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        for v in &self.verts {
            min_x = min_x.min(v.x);
            max_x = max_x.max(v.x);
            min_z = min_z.min(v.z);
            max_z = max_z.max(v.z);
        }
        let cx = (min_x + max_x) * 0.5;
        let cz = (min_z + max_z) * 0.5;
        for v in &mut self.verts {
            v.x -= cx;
            v.z -= cz;
        }
    }

    fn flip_normals(&mut self) {
        for fi in 0..self.faces.len() {
            self.flip_face_winding(fi);
        }
    }

    fn vertex_normals(&self) -> Vec<Vec3> {
        let mut norms = vec![Vec3::ZERO; self.verts.len()];
        for fi in 0..self.faces.len() {
            let n = self.face_normal(fi);
            for &vi in &self.faces[fi] {
                if vi < norms.len() {
                    norms[vi] += n;
                }
            }
        }
        for n in &mut norms {
            let len = n.length();
            if len > 1e-5 {
                *n /= len;
            } else {
                *n = Vec3::Y;
            }
        }
        norms
    }

    fn vertex_neighbors(&self) -> Vec<Vec<usize>> {
        let mut adj: Vec<HashSet<usize>> = vec![HashSet::new(); self.verts.len()];
        for f in &self.faces {
            let n = f.len();
            if n < 2 {
                continue;
            }
            for i in 0..n {
                let a = f[i];
                let b = f[(i + 1) % n];
                if a < adj.len() && b < adj.len() && a != b {
                    adj[a].insert(b);
                    adj[b].insert(a);
                }
            }
        }
        adj.into_iter().map(|s| s.into_iter().collect()).collect()
    }

    fn smooth_verts(&mut self, verts: &[usize], factor: f32) {
        let adj = self.vertex_neighbors();
        let orig = self.verts.clone();
        let t = factor.clamp(0.0, 1.0);
        for &vi in verts {
            if vi >= orig.len() || adj[vi].is_empty() {
                continue;
            }
            let sum = adj[vi].iter().fold(Vec3::ZERO, |acc, &nb| acc + orig[nb]);
            let avg = sum / (adj[vi].len() as f32);
            self.verts[vi] = orig[vi].lerp(avg, t);
        }
    }

    fn auto_mirror_x(&mut self) {
        let kept: Vec<(Vec<usize>, Option<usize>)> = (0..self.faces.len())
            .filter(|&fi| self.face_center(fi).x >= -0.001)
            .map(|fi| (self.faces[fi].clone(), Some(fi)))
            .collect();
        if !kept.is_empty() {
            self.replace_faces_from(kept);
        }
        self.prune_unused_verts();
        for v in &mut self.verts {
            if v.x.abs() < 0.05 {
                v.x = 0.0;
            }
        }
        let orig_len = self.verts.len();
        let mut map = vec![0usize; orig_len];
        for i in 0..orig_len {
            let v = self.verts[i];
            if v.x.abs() < 1e-4 {
                map[i] = i;
            } else {
                map[i] = self.verts.len();
                self.verts.push(vec3(-v.x, v.y, v.z));
            }
        }
        let orig_faces = self.faces.clone();
        for (fi, mut f) in orig_faces.into_iter().enumerate() {
            f.reverse();
            for vi in &mut f {
                *vi = map[*vi];
            }
            self.push_face_mirrored(f, Some(fi));
        }
    }

    fn merge_by_distance(&mut self, eps: f32) -> usize {
        let n = self.verts.len();
        let mut remap: Vec<usize> = (0..n).collect();
        let mut merged = 0usize;
        for i in 0..n {
            if remap[i] != i {
                continue;
            }
            for j in (i + 1)..n {
                if remap[j] == j && self.verts[i].distance(self.verts[j]) < eps {
                    remap[j] = i;
                    merged += 1;
                }
            }
        }
        if merged > 0 {
            self.remap_face_corners(|vi| remap[vi]);
            self.retain_valid_faces();
            self.prune_unused_verts();
        }
        merged
    }

    fn recalc_normals_outward(&mut self) {
        if self.verts.is_empty() {
            return;
        }
        let centroid = self.verts.iter().fold(Vec3::ZERO, |acc, &v| acc + v) / (self.verts.len() as f32);
        for fi in 0..self.faces.len() {
            let n = self.face_normal(fi);
            let c = self.face_center(fi);
            if n.dot(c - centroid) < 0.0 {
                self.flip_face_winding(fi);
            }
        }
    }

    fn find_mirror_partner(&self, orig_pos: Vec3, axis: usize, tol: f32) -> Option<usize> {
        let target = mirror_vec(orig_pos, axis);
        let mut best: Option<(usize, f32)> = None;
        for (vi, &v) in self.verts.iter().enumerate() {
            let d = v.distance(target);
            if d < tol && best.map_or(true, |(_, bd)| d < bd) {
                best = Some((vi, d));
            }
        }
        best.map(|(vi, _)| vi)
    }

    fn rotate_y_90(&mut self) {
        for v in &mut self.verts {
            let x = v.x;
            let z = v.z;
            v.x = z;
            v.z = -x;
        }
    }

    fn scale_uniform(&mut self, factor: f32) {
        for v in &mut self.verts {
            *v *= factor;
        }
    }

    /// Parses the geometry plus the per-face `vt` corners and `mtllib` name needed to restore paint.
    fn from_obj_full(text: &str) -> Result<(Self, paint::ObjExtras), String> {
        let mut verts = Vec::new();
        let mut faces = Vec::new();
        let mut extras = paint::ObjExtras::default();
        let mut vts: Vec<[f32; 2]> = Vec::new();

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let Some(tag) = parts.next() else {
                continue;
            };
            match tag {
                "mtllib" => {
                    if extras.mtllib.is_none() {
                        extras.mtllib = parts.next().map(|s| s.to_string());
                    }
                }
                "vt" => {
                    let u: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let v: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    vts.push([u, v]);
                }
                "v" => {
                    let x: f32 = parts
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| "invalid vertex x coordinate".to_string())?;
                    let y: f32 = parts
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| "invalid vertex y coordinate".to_string())?;
                    let z: f32 = parts
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| "invalid vertex z coordinate".to_string())?;
                    verts.push(vec3(x, y, z));
                }
                "f" => {
                    let mut indices = Vec::new();
                    let mut corner_vts = Vec::new();
                    for tok in parts {
                        let mut fields = tok.split('/');
                        let v_str = fields.next().unwrap_or("");
                        let vt_str = fields.next().unwrap_or("");
                        if let Ok(raw) = v_str.parse::<isize>() {
                            let idx = if raw > 0 {
                                raw - 1
                            } else if raw < 0 {
                                verts.len() as isize + raw
                            } else {
                                -1
                            };
                            if idx >= 0 && (idx as usize) < verts.len() {
                                indices.push(idx as usize);
                                let vt = vt_str.parse::<isize>().ok().and_then(|r| {
                                    let i = if r > 0 { r - 1 } else { vts.len() as isize + r };
                                    if i >= 0 { vts.get(i as usize).copied() } else { None }
                                });
                                corner_vts.push(vt);
                            }
                        }
                    }
                    if indices.len() >= 3 {
                        faces.push(indices);
                        extras.face_vts.push(corner_vts);
                    }
                }
                _ => {}
            }
        }

        if verts.is_empty() || faces.is_empty() {
            return Err("OBJ has no geometry (missing v/f data)".into());
        }
        Ok((Self::from_parts(verts, faces), extras))
    }

    fn to_obj(&self, name: &str) -> String {
        self.to_obj_with(name, None)
    }

    /// With an `atlas`, every face's `vt` points into its own atlas cell (painted model); without,
    /// faces get plain planar UVs.
    fn to_obj_with(&self, name: &str, atlas: Option<&paint::Atlas>) -> String {
        let mut out = String::new();
        out.push_str("# Exported by GameStudio Modeler\n");
        if atlas.is_some() {
            out.push_str(&format!("mtllib {name}.mtl\n"));
        }
        out.push_str(&format!("o {name}\n"));

        for v in &self.verts {
            out.push_str(&format!("v {:.5} {:.5} {:.5}\n", v.x, v.y, v.z));
        }

        let mut vt_list: Vec<[f32; 2]> = Vec::new();
        let mut vn_list: Vec<Vec3> = Vec::with_capacity(self.faces.len());
        let mut face_defs: Vec<Vec<(usize, usize, usize)>> = Vec::with_capacity(self.faces.len());

        for (fi, f) in self.faces.iter().enumerate() {
            if f.len() < 3 {
                continue;
            }
            let n = self.face_normal(fi);
            vn_list.push(n);
            let vn_idx = vn_list.len();

            let ref_axis = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
            let tangent = ref_axis.cross(n).normalize_or_zero();
            let bitangent = n.cross(tangent).normalize_or_zero();
            let center = self.face_center(fi);

            let mut corners = Vec::with_capacity(f.len());
            let stored = atlas.map(|_| self.corner_uvs(fi));
            for (k, &vi) in f.iter().enumerate() {
                let d = self.verts[vi] - center;
                let u = d.dot(tangent) + 0.5;
                let v = d.dot(bitangent) + 0.5;
                match (atlas, &stored) {
                    (Some(at), Some(uvs)) => vt_list.push(at.vt(fi, uvs[k][0], uvs[k][1])),
                    _ => vt_list.push([u, v]),
                }
                corners.push((vi + 1, vt_list.len(), vn_idx));
            }
            face_defs.push(corners);
        }

        for uv in &vt_list {
            out.push_str(&format!("vt {:.5} {:.5}\n", uv[0], uv[1]));
        }
        for n in &vn_list {
            out.push_str(&format!("vn {:.5} {:.5} {:.5}\n", n.x, n.y, n.z));
        }
        if atlas.is_some() {
            out.push_str("usemtl gs_paint\n");
        }
        for corners in &face_defs {
            out.push('f');
            for (v, vt, vn) in corners {
                out.push_str(&format!(" {v}/{vt}/{vn}"));
            }
            out.push('\n');
        }
        out
    }
}

/// Interactive 3D modeler panel state.
pub struct Modeler {
    mesh: EditMesh,
    mode: EditMode,
    sel_face: Option<usize>,
    sel_faces: BTreeSet<usize>,
    sel_vert: Option<usize>,
    sel_verts: BTreeSet<usize>,
    sel_all: bool,
    select_tool: SelectTool,
    select_drag: Option<SelectDrag>,
    xray: bool,
    sym_x: bool,
    sym_y: bool,
    sym_z: bool,
    sculpt_brush: SculptBrush,
    sculpt_radius: f32,
    sculpt_strength: f32,
    sculpt_stroke: Option<SculptStroke>,
    paint: PaintState,
    gizmo_mirror_pairs: Vec<(usize, usize, usize)>,
    last_hover_pos: Option<Pos2>,
    pub sensitivity: f32,
    extrude_dist: f32,
    inset_scale: f32,
    bevel_width: f32,
    /// Normal offset of the inner ring on flat regions, as a multiple of the width (1.0 = 45 degrees).
    bevel_depth: f32,
    bevel: Option<BevelState>,
    field_mirror: Vec<(usize, usize)>,
    swallow_click: bool,
    yaw: f32,
    pitch: f32,
    dist: f32,
    target: Vec3,
    wireframe: bool,
    snap: bool,
    pub name: String,
    selected_obj: String,
    status: String,
    undo: Vec<EditMesh>,
    redo_stack: Vec<EditMesh>,
    drag_undo_pushed: bool,
    gizmo_drag: Option<GizmoDrag>,
    gizmo_start_verts: Vec<(usize, Vec3)>,
    hovered_gizmo_axis: Option<usize>,
    knife: Option<KnifeState>,
    tex: Option<egui::TextureHandle>,
}

impl Default for Modeler {
    fn default() -> Self {
        Self {
            mesh: EditMesh::cube(),
            mode: EditMode::Face,
            sel_face: Some(0),
            sel_faces: BTreeSet::from([0]),
            sel_vert: Some(0),
            sel_verts: BTreeSet::from([0]),
            sel_all: false,
            select_tool: SelectTool::Box,
            select_drag: None,
            xray: false,
            sym_x: false,
            sym_y: false,
            sym_z: false,
            sculpt_brush: SculptBrush::Draw,
            sculpt_radius: 48.0,
            sculpt_strength: 0.35,
            sculpt_stroke: None,
            paint: PaintState::default(),
            gizmo_mirror_pairs: Vec::new(),
            last_hover_pos: None,
            sensitivity: 1.0,
            extrude_dist: 0.4,
            inset_scale: 0.75,
            bevel_width: 0.1,
            bevel_depth: 1.0,
            bevel: None,
            field_mirror: Vec::new(),
            swallow_click: false,
            yaw: 0.72,
            pitch: 0.48,
            dist: 3.6,
            target: vec3(0.0, 0.5, 0.0),
            wireframe: false,
            snap: false,
            name: DEFAULT_MODEL_NAME.into(),
            selected_obj: String::new(),
            status: "ready".into(),
            undo: Vec::new(),
            redo_stack: Vec::new(),
            drag_undo_pushed: false,
            gizmo_drag: None,
            gizmo_start_verts: Vec::new(),
            hovered_gizmo_axis: None,
            knife: None,
            tex: None,
        }
    }
}

impl Modeler {
    fn push_undo(&mut self) {
        if self.undo.len() >= MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(self.mesh.clone());
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn has_selection(&self) -> bool {
        self.sel_all
            || self.sel_face.is_some()
            || !self.sel_faces.is_empty()
            || self.sel_vert.is_some()
            || !self.sel_verts.is_empty()
    }

    pub fn select_all(&mut self) {
        self.sel_all = true;
        self.sel_faces = (0..self.mesh.faces.len()).collect();
        self.sel_verts = (0..self.mesh.verts.len()).collect();
        self.sel_face = if !self.mesh.faces.is_empty() { Some(0) } else { None };
        self.sel_vert = if !self.mesh.verts.is_empty() { Some(0) } else { None };
        self.status = format!(
            "selected all ({} verts, {} faces)",
            self.mesh.verts.len(),
            self.mesh.faces.len()
        );
    }

    pub fn clear_selection(&mut self) {
        self.sel_all = false;
        self.sel_faces.clear();
        self.sel_verts.clear();
        self.sel_face = None;
        self.sel_vert = None;
        self.gizmo_drag = None;
        self.select_drag = None;
        self.status = "selection cleared".into();
    }

    pub fn perform_undo(&mut self) {
        if self.bevel.is_some() {
            self.cancel_bevel();
            return;
        }
        self.knife = None;
        if let Some(prev) = self.undo.pop() {
            if self.redo_stack.len() >= MAX_UNDO {
                self.redo_stack.remove(0);
            }
            self.redo_stack.push(self.mesh.clone());
            self.mesh = prev;
            self.mesh.sync_face_attrs();
            self.clamp_selection();
            self.status = "undid last edit".into();
        }
    }

    pub fn perform_redo(&mut self) {
        if self.bevel.is_some() {
            return;
        }
        self.knife = None;
        if let Some(next) = self.redo_stack.pop() {
            if self.undo.len() >= MAX_UNDO {
                self.undo.remove(0);
            }
            self.undo.push(self.mesh.clone());
            self.mesh = next;
            self.mesh.sync_face_attrs();
            self.clamp_selection();
            self.status = "redid edit".into();
        }
    }

    fn clamp_selection(&mut self) {
        self.sel_faces.retain(|&fi| fi < self.mesh.faces.len());
        if let Some(fi) = self.sel_face {
            if fi >= self.mesh.faces.len() {
                self.sel_face = self.sel_faces.iter().next_back().copied().or_else(|| {
                    if self.mesh.faces.is_empty() {
                        None
                    } else {
                        Some(self.mesh.faces.len() - 1)
                    }
                });
            }
        } else {
            self.sel_face = self.sel_faces.iter().next_back().copied();
        }
        self.sel_verts.retain(|&vi| vi < self.mesh.verts.len());
        if let Some(vi) = self.sel_vert {
            if vi >= self.mesh.verts.len() {
                self.sel_vert = self.sel_verts.iter().next_back().copied().or_else(|| {
                    if self.mesh.verts.is_empty() {
                        None
                    } else {
                        Some(self.mesh.verts.len() - 1)
                    }
                });
            }
        } else {
            self.sel_vert = self.sel_verts.iter().next_back().copied();
        }
    }

    fn sym_axes(&self) -> Vec<usize> {
        [(self.sym_x, 0usize), (self.sym_y, 1), (self.sym_z, 2)]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, axis)| axis)
            .collect()
    }

    /// Adds the mirror partner of every vertex across each enabled symmetry axis.
    fn expand_verts_sym(&self, verts: &[usize]) -> Vec<usize> {
        let mut set: BTreeSet<usize> = verts.iter().copied().collect();
        for axis in self.sym_axes() {
            let current: Vec<usize> = set.iter().copied().collect();
            for vi in current {
                if let Some(p) = self.mesh.find_mirror_partner(self.mesh.verts[vi], axis, 0.03) {
                    set.insert(p);
                }
            }
        }
        set.into_iter().collect()
    }

    /// Adds the mirrored twin of every face across each enabled symmetry axis.
    fn expand_faces_sym(&self, faces: &[usize]) -> Vec<usize> {
        let mut set: BTreeSet<usize> = faces.iter().copied().collect();
        for axis in self.sym_axes() {
            let current: Vec<usize> = set.iter().copied().collect();
            for fi in current {
                if let Some(p) = self.mesh.mirror_face_partner(fi, axis, 0.03) {
                    set.insert(p);
                }
            }
        }
        set.into_iter().collect()
    }

    /// `(partner_vertex, axis)` for every enabled symmetry axis that has a mirror twin of `vi`.
    fn mirror_partners_of(&self, vi: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        if vi >= self.mesh.verts.len() {
            return out;
        }
        for axis in self.sym_axes() {
            if let Some(p) = self.mesh.find_mirror_partner(self.mesh.verts[vi], axis, 0.08) {
                if p != vi {
                    out.push((p, axis));
                }
            }
        }
        out
    }

    fn set_face_selection(&mut self, faces: Vec<usize>, add: bool) {
        if !add {
            self.sel_faces.clear();
        }
        self.sel_all = false;
        self.sel_faces.extend(faces.into_iter().filter(|&fi| fi < self.mesh.faces.len()));
        self.sel_face = self.sel_faces.iter().next_back().copied();
    }

    fn set_vert_selection(&mut self, verts: Vec<usize>, add: bool) {
        if !add {
            self.sel_verts.clear();
        }
        self.sel_all = false;
        self.sel_verts.extend(verts.into_iter().filter(|&vi| vi < self.mesh.verts.len()));
        self.sel_vert = self.sel_verts.iter().next_back().copied();
    }

    /// Ctrl+L: grows the selection to everything connected to it.
    pub fn select_linked_selection(&mut self) {
        if self.sel_all {
            return;
        }
        match self.mode {
            EditMode::Face => {
                let seeds = self.selected_faces_vec();
                if seeds.is_empty() {
                    return;
                }
                let faces = self.mesh.connected_faces_multi(&seeds);
                self.status = format!("selected linked: {} face(s)", faces.len());
                self.set_face_selection(faces, false);
            }
            EditMode::Vertex => {
                let seeds = self.selection_verts();
                if seeds.is_empty() {
                    return;
                }
                let verts = self.mesh.linked_verts(&seeds);
                self.status = format!("selected linked: {} vert(s)", verts.len());
                self.set_vert_selection(verts, false);
            }
            _ => {}
        }
    }

    /// L: selects the connected piece under the cursor (Shift adds).
    fn select_linked_at(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), add: bool) {
        match self.mode {
            EditMode::Face => {
                if let Some(fi) = self.find_picked_face(pos, rect, basis) {
                    let faces = self.mesh.connected_faces(fi);
                    self.status = format!("selected linked: {} face(s)", faces.len());
                    self.set_face_selection(faces, add);
                } else {
                    self.status = "nothing under the cursor to select linked".into();
                }
            }
            EditMode::Vertex => {
                let seeds = if let Some(vi) = self.find_picked_vertex(pos, rect, basis) {
                    vec![vi]
                } else if let Some(fi) = self.find_picked_face(pos, rect, basis) {
                    self.mesh.faces[fi].clone()
                } else {
                    Vec::new()
                };
                if seeds.is_empty() {
                    self.status = "nothing under the cursor to select linked".into();
                } else {
                    let verts = self.mesh.linked_verts(&seeds);
                    self.status = format!("selected linked: {} vert(s)", verts.len());
                    self.set_vert_selection(verts, add);
                }
            }
            _ => {}
        }
    }

    /// Visible mesh edge closest to `pos` on screen.
    fn find_nearest_edge(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<(usize, usize)> {
        let cam_pos = basis.0;
        let mut best: Option<((usize, usize), f32)> = None;
        for (&(a, b), faces_on) in &self.mesh.edge_faces() {
            if !self.wireframe && !self.xray {
                let front = faces_on.iter().any(|&fi| {
                    self.mesh.face_normal(fi).dot(cam_pos - self.mesh.face_center(fi)) > 0.0
                });
                if !front {
                    continue;
                }
            }
            let (Some((pa, _)), Some((pb, _))) = (
                self.project(self.mesh.verts[a], rect, basis),
                self.project(self.mesh.verts[b], rect, basis),
            ) else {
                continue;
            };
            let d = dist_to_segment(pos, pa, pb);
            if d < 22.0 && best.map_or(true, |(_, bd)| d < bd) {
                best = Some(((a, b), d));
            }
        }
        best.map(|(e, _)| e)
    }

    /// Alt+Click: face loop (Face mode) or edge loop vertices (Vertex mode). Shift adds.
    fn pick_loop(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), add: bool) {
        match self.mode {
            EditMode::Face => {
                let Some(fi) = self.find_picked_face(pos, rect, basis) else {
                    self.status = "no face under the cursor for a face loop".into();
                    return;
                };
                let f = &self.mesh.faces[fi];
                let n = f.len();
                let mut best: Option<(usize, f32)> = None;
                for i in 0..n {
                    if let (Some((pa, _)), Some((pb, _))) = (
                        self.project(self.mesh.verts[f[i]], rect, basis),
                        self.project(self.mesh.verts[f[(i + 1) % n]], rect, basis),
                    ) {
                        let d = dist_to_segment(pos, pa, pb);
                        if best.map_or(true, |(_, bd)| d < bd) {
                            best = Some((i, d));
                        }
                    }
                }
                let edge = best.map_or(0, |(i, _)| i);
                let faces = self.mesh.face_loop(fi, edge);
                self.status = if n != 4 {
                    "face loop needs a quad".into()
                } else {
                    format!("face loop: {} face(s)", faces.len())
                };
                self.set_face_selection(faces, add);
            }
            EditMode::Vertex => {
                let Some((a, b)) = self.find_nearest_edge(pos, rect, basis) else {
                    self.status = "no edge under the cursor for an edge loop".into();
                    return;
                };
                let verts = self.mesh.edge_loop_verts(a, b);
                self.status = format!("edge loop: {} vert(s)", verts.len());
                self.set_vert_selection(verts, add);
            }
            _ => {}
        }
    }

    fn bevel_inputs(&self) -> Option<(bool, Vec<usize>, Vec<usize>)> {
        match self.mode {
            EditMode::Face => {
                let faces = self.selected_faces_vec();
                if faces.is_empty() {
                    None
                } else {
                    Some((true, self.expand_faces_sym(&faces), Vec::new()))
                }
            }
            EditMode::Vertex => {
                let verts = self.selection_verts();
                if verts.is_empty() {
                    None
                } else {
                    Some((false, Vec::new(), self.expand_verts_sym(&verts)))
                }
            }
            _ => None,
        }
    }

    /// Ctrl+B: starts the interactive bevel (mouse sets the width, click/Enter confirms, RMB/Esc cancels).
    pub fn begin_bevel(&mut self) {
        if self.bevel.is_some() || self.knife.is_some() {
            return;
        }
        let Some((face_mode, faces, verts)) = self.bevel_inputs() else {
            self.status = "bevel: select faces (1) or vertices (2) first".into();
            return;
        };
        let center = self.selection_center().unwrap_or(Vec3::ZERO);
        self.push_undo();
        let saved_sel = (
            self.sel_faces.clone(),
            self.sel_face,
            self.sel_verts.clone(),
            self.sel_vert,
            self.sel_all,
        );
        self.bevel = Some(BevelState {
            base: self.mesh.clone(),
            face_mode,
            faces,
            verts,
            center,
            start_dist: None,
            prev_dist: 0.0,
            eff_dist: 0.0,
            start_width: self.bevel_width,
            saved_sel,
        });
        if self.apply_bevel_preview() {
            self.status = format!("bevel {:.2}: move mouse (Shift fine, Ctrl snap), click/Enter confirm, RMB/Esc cancel", self.bevel_width);
        } else {
            self.cancel_bevel();
            self.status = "nothing to bevel (whole closed mesh selected?)".into();
        }
    }

    /// Re-applies the bevel from the pre-bevel snapshot at the current width.
    fn apply_bevel_preview(&mut self) -> bool {
        let Some(st) = self.bevel.as_ref() else { return false };
        let mut mesh = st.base.clone();
        let (face_mode, faces, verts) = (st.face_mode, st.faces.clone(), st.verts.clone());
        let w = self.bevel_width;
        if face_mode {
            if !mesh.bevel_faces_depth(&faces, w, self.bevel_depth) {
                return false;
            }
            self.mesh = mesh;
            self.sel_faces = faces.into_iter().collect();
            self.sel_face = self.sel_faces.iter().next_back().copied();
        } else {
            let created = mesh.bevel_verts(&verts, w);
            if created.is_empty() {
                return false;
            }
            self.mesh = mesh;
            self.sel_verts = created.into_iter().collect();
            self.sel_vert = self.sel_verts.iter().next_back().copied();
        }
        self.sel_all = false;
        self.clamp_selection();
        true
    }

    /// Blender-style width: initial width scaled by the cursor's screen distance from the selection
    /// center relative to its starting distance. Shift slows the change, Ctrl snaps to 0.05 steps.
    fn update_bevel_drag(&mut self, pos: Pos2, center: Pos2, shift: bool, ctrl: bool) {
        let Some(st) = self.bevel.as_mut() else { return };
        let raw = (pos - center).length();
        let start = match st.start_dist {
            Some(d) => d,
            None => {
                let d = raw.max(24.0);
                st.start_dist = Some(d);
                st.prev_dist = raw;
                st.eff_dist = d;
                d
            }
        };
        let step = raw - st.prev_dist;
        st.prev_dist = raw;
        st.eff_dist += if shift { step * 0.1 } else { step };
        let mut w = (st.start_width * st.eff_dist / start).clamp(0.0, 1.0);
        if ctrl {
            w = ((w / 0.05).round() * 0.05).max(0.05);
        }
        let w = w.max(0.002);
        if (w - self.bevel_width).abs() > 1e-4 {
            self.bevel_width = w;
            self.apply_bevel_preview();
            self.status = format!("bevel width {w:.3}");
        }
    }

    /// Screen position of the bevel's selection center, falling back to the viewport middle.
    fn bevel_center_screen(&self, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Pos2 {
        self.bevel
            .as_ref()
            .and_then(|st| self.project(st.center, rect, basis))
            .map(|(p, _)| p)
            .unwrap_or_else(|| rect.center())
    }

    fn confirm_bevel(&mut self) {
        if self.bevel.take().is_some() {
            self.clamp_selection();
            self.status = format!("beveled (width {:.3})", self.bevel_width);
        }
    }

    fn cancel_bevel(&mut self) {
        if let Some(st) = self.bevel.take() {
            self.mesh = st.base;
            let (faces, face, verts, vert, all) = st.saved_sel;
            self.sel_faces = faces;
            self.sel_face = face;
            self.sel_verts = verts;
            self.sel_vert = vert;
            self.sel_all = all;
            self.undo.pop();
            self.clamp_selection();
            self.status = "bevel canceled".into();
        }
    }

    /// Bevel button: applies once at the panel width, no interactive drag.
    fn bevel_selected(&mut self) {
        self.begin_bevel();
        if self.bevel.is_some() {
            self.confirm_bevel();
        }
    }

    /// Test helper for the `--action "modeler ... test"` screenshot labels.
    pub fn debug_scene(&mut self, which: &str) {
        self.bevel = None;
        self.sym_x = false;
        self.sym_y = false;
        self.sym_z = false;
        if which == "bevel" {
            self.mesh = EditMesh::cube();
            self.mode = EditMode::Face;
            self.sel_all = false;
            self.sel_faces = BTreeSet::from([4]);
            self.sel_face = Some(4);
            self.begin_bevel();
            self.confirm_bevel();
            let corner = (0..self.mesh.verts.len())
                .max_by(|&a, &b| {
                    let key = |i: usize| {
                        let v = self.mesh.verts[i];
                        v.x + v.z - v.y
                    };
                    key(a).total_cmp(&key(b))
                })
                .unwrap_or(0);
            self.mode = EditMode::Vertex;
            self.sel_verts = BTreeSet::from([corner]);
            self.sel_vert = Some(corner);
            self.begin_bevel();
            self.confirm_bevel();
            self.mode = EditMode::Face;
            self.sel_faces = BTreeSet::from([4]);
            self.sel_face = Some(4);
        } else if which == "bevel flat" {
            let mut m = EditMesh::grid(4, 2.0);
            m.bevel_faces_depth(&[5, 6, 9, 10], 0.15, 1.0);
            let offset = m.faces.len();
            m.append_mesh(EditMesh::grid(4, 2.0), vec3(2.4, 0.0, 0.0));
            let second: Vec<usize> = [5, 6, 9, 10].iter().map(|f| f + offset).collect();
            m.bevel_faces_depth(&second, 0.15, 0.0);
            for v in &mut m.verts {
                v.y += 0.05;
            }
            self.mesh = m;
            self.mode = EditMode::Face;
            self.sel_all = false;
            self.sel_faces = BTreeSet::from([5, 6, 9, 10]);
            self.sel_face = Some(10);
            self.dist = 5.2;
            self.pitch = 0.8;
            self.target.x = 1.2;
        } else if which == "paint" {
            self.debug_paint_scene();
        } else if which == "paint rotate" {
            self.debug_paint_rotate_scene();
        } else if which == "paint knife" {
            self.debug_paint_knife_scene();
        } else {
            self.mesh = EditMesh::sphere(16, 10);
            self.mode = EditMode::Face;
            let seed = 16 + 16 * 3;
            let faces = self.mesh.face_loop(seed, 0);
            self.set_face_selection(faces, false);
            self.dist = 2.4;
        }
        self.undo.clear();
        self.redo_stack.clear();
    }

    #[allow(dead_code)]
    fn replace_mesh(&mut self, mesh: EditMesh, label: &str) {
        self.push_undo();
        self.mesh = mesh;
        self.sel_all = false;
        self.sel_faces.clear();
        self.sel_face = if self.mesh.faces.is_empty() { None } else { Some(0) };
        if let Some(f) = self.sel_face {
            self.sel_faces.insert(f);
        }
        self.sel_vert = if self.mesh.verts.is_empty() { None } else { Some(0) };
        self.status = format!("created {label}");
    }

    fn append_primitive(&mut self, prim: EditMesh, label: &str) {
        self.push_undo();
        let new_face = self.mesh.append_mesh(prim, Vec3::ZERO);
        self.sel_all = false;
        self.sel_faces.clear();
        self.sel_faces.insert(new_face);
        self.sel_face = Some(new_face);
        self.status = format!("appended {label}");
    }

    /// Appends a named primitive (`"cube"`, `"sphere"`, `"plane"`, `"cylinder"`, `"cone"`,
    /// `"capsule"`, `"ramp"`, `"pyramid"`) to the mesh, pushes undo, selects it, and updates status.
    pub fn add_primitive(&mut self, kind: &str) {
        if self.bevel.is_some() {
            return;
        }
        if let Some((mut prim, label)) = EditMesh::primitive_by_kind(kind) {
            prim.scale_uniform(0.6);
            self.append_primitive(prim, label);
        } else {
            self.status = format!("unknown primitive: {kind}");
        }
    }

    fn sanitized_name(&self) -> String {
        let s: String = self
            .name
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let trimmed = s.trim_matches('_');
        if trimmed.is_empty() {
            DEFAULT_MODEL_NAME.into()
        } else {
            trimmed.into()
        }
    }

    fn list_project_objs(&self, engine: &Engine) -> Vec<String> {
        let dir = engine.root.join("assets");
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("obj")) == Some(true) {
                if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                    names.push(fname.to_string());
                }
            }
        }
        names.sort();
        names
    }

    pub fn list_model_names(&self, engine: &Engine) -> Vec<String> {
        self.list_project_objs(engine)
            .into_iter()
            .filter_map(|fname| {
                std::path::Path::new(&fname)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
            })
            .collect()
    }

    pub fn load_model_by_name(&mut self, engine: &Engine, name: &str) {
        let filename = format!("{name}.obj");
        self.load_obj(engine, &filename);
        self.name = name.into();
    }

    pub fn save_current_model(&mut self, engine: &mut Engine) -> Option<String> {
        self.save_obj(engine)
    }

    pub fn new_model(&mut self) {
        self.push_undo();
        self.mesh = EditMesh::cube();
        self.sel_all = false;
        self.sel_faces.clear();
        self.sel_face = if self.mesh.faces.is_empty() { None } else { Some(0) };
        if let Some(f) = self.sel_face {
            self.sel_faces.insert(f);
        }
        self.sel_vert = if self.mesh.verts.is_empty() { None } else { Some(0) };
        self.gizmo_drag = None;
        self.name = DEFAULT_MODEL_NAME.into();
        self.selected_obj.clear();
        self.status = "new cube model".into();
    }

    fn load_obj(&mut self, engine: &Engine, filename: &str) {
        if filename.is_empty() {
            self.status = "no OBJ file selected".into();
            return;
        }
        let path = engine.root.join("assets").join(filename);
        match std::fs::read_to_string(&path) {
            Ok(content) => match EditMesh::from_obj_file(&path, &content) {
                Ok(mesh) => {
                    self.push_undo();
                    self.mesh = mesh;
                    self.sel_all = false;
                    self.sel_faces.clear();
                    self.sel_face = if self.mesh.faces.is_empty() { None } else { Some(0) };
                    if let Some(f) = self.sel_face {
                        self.sel_faces.insert(f);
                    }
                    self.sel_vert = if self.mesh.verts.is_empty() { None } else { Some(0) };
                    if let Some(stem) = std::path::Path::new(filename).file_stem().and_then(|s| s.to_str()) {
                        self.name = stem.to_string();
                    }
                    self.status = format!("loaded assets/{filename}");
                }
                Err(e) => {
                    self.status = format!("parse error: {e}");
                }
            },
            Err(e) => {
                self.status = format!("load failed: {e}");
            }
        }
    }

    fn save_obj(&mut self, engine: &mut Engine) -> Option<String> {
        let safe = self.sanitized_name();
        let assets_dir = engine.root.join("assets");
        if let Err(e) = std::fs::create_dir_all(&assets_dir) {
            self.status = format!("save failed: {e}");
            return None;
        }
        let path = assets_dir.join(format!("{safe}.obj"));
        match self.write_model_files(&assets_dir, &safe) {
            Ok(painted) => {
                engine.rescan();
                engine.reload_model_assets(&path);
                let rel = format!("assets/{safe}.obj");
                self.selected_obj = format!("{safe}.obj");
                self.status = if painted {
                    format!("saved {rel} + {safe}.png/.mtl (painted)")
                } else {
                    match Self::stale_paint_files(&assets_dir, &safe) {
                        stale if stale.is_empty() => format!("saved {rel}"),
                        stale => format!("saved {rel} (old paint files left unused: {})", stale.join(", ")),
                    }
                };
                Some(rel)
            }
            Err(e) => {
                self.status = format!("save failed: {e}");
                None
            }
        }
    }

    fn selection_center(&self) -> Option<Vec3> {
        if self.sel_all {
            if self.mesh.verts.is_empty() {
                return None;
            }
            let sum = self.mesh.verts.iter().fold(Vec3::ZERO, |acc, &v| acc + v);
            return Some(sum / (self.mesh.verts.len() as f32));
        }
        match self.mode {
            EditMode::Face => {
                let verts = self.selection_verts();
                if verts.is_empty() {
                    None
                } else {
                    let sum = verts.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.mesh.verts[vi]);
                    Some(sum / (verts.len() as f32))
                }
            }
            EditMode::Paint => None,
            EditMode::Vertex | EditMode::Sculpt => {
                let verts = self.selection_verts();
                if verts.is_empty() {
                    None
                } else {
                    let sum = verts.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.mesh.verts[vi]);
                    Some(sum / (verts.len() as f32))
                }
            }
            EditMode::Object => self
                .sel_face
                .filter(|&fi| fi < self.mesh.faces.len())
                .map(|fi| self.mesh.part_center(fi)),
        }
    }

    fn selected_faces_vec(&self) -> Vec<usize> {
        let mut faces: Vec<usize> = self
            .sel_faces
            .iter()
            .copied()
            .filter(|&fi| fi < self.mesh.faces.len())
            .collect();
        if faces.is_empty() {
            if let Some(fi) = self.sel_face.filter(|&fi| fi < self.mesh.faces.len()) {
                faces.push(fi);
            }
        }
        faces
    }

    fn selection_verts(&self) -> Vec<usize> {
        if self.sel_all {
            return (0..self.mesh.verts.len()).collect();
        }
        match self.mode {
            EditMode::Face => {
                let faces = self.selected_faces_vec();
                self.mesh.unique_verts_of_faces(&faces)
            }
            EditMode::Vertex => {
                let mut verts: Vec<usize> = self
                    .sel_verts
                    .iter()
                    .copied()
                    .filter(|&vi| vi < self.mesh.verts.len())
                    .collect();
                if verts.is_empty() {
                    if let Some(vi) = self.sel_vert.filter(|&vi| vi < self.mesh.verts.len()) {
                        verts.push(vi);
                    }
                }
                verts
            }
            EditMode::Sculpt | EditMode::Paint => Vec::new(),
            EditMode::Object => self
                .sel_face
                .filter(|&fi| fi < self.mesh.faces.len())
                .map(|fi| {
                    let faces = self.mesh.connected_faces(fi);
                    self.mesh.unique_verts_of_faces(&faces)
                })
                .unwrap_or_default(),
        }
    }

    fn handle_hotkeys(&mut self, ui: &egui::Ui) {
        if ui.ctx().wants_keyboard_input() {
            return;
        }
        if self.knife_hotkeys(ui) {
            return;
        }
        if self.bevel.is_some() {
            let (enter, esc, depth_up, depth_down) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::CloseBracket),
                    i.key_pressed(egui::Key::OpenBracket),
                )
            });
            if enter {
                self.confirm_bevel();
            } else if esc {
                self.cancel_bevel();
            } else if depth_up || depth_down {
                self.bevel_depth = (self.bevel_depth + if depth_up { 0.25 } else { -0.25 }).clamp(-2.0, 2.0);
                self.apply_bevel_preview();
                self.status = format!("bevel depth {:.2} x width", self.bevel_depth);
            }
            return;
        }
        let mut do_undo = false;
        let mut do_redo = false;
        let mut do_select_linked = false;
        let mut do_bevel = false;
        let mut do_select_all = false;
        let mut do_clear_sel = false;
        let mut do_extrude = false;
        let mut do_inset = false;
        let mut do_delete = false;
        let mut do_toggle_paint = false;
        let mut do_exit_paint = false;
        let mut do_toggle_xray = false;
        let mut radius_delta = 0.0_f32;
        let mut do_color_selected = false;
        let mut do_apply_texture = false;
        let mut paint_tool: Option<PaintTool> = None;
        let mode_now = self.mode;
        let mut set_mode: Option<EditMode> = None;
        let mut move_fwd = 0.0_f32;
        let mut move_right = 0.0_f32;

        ui.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let alt = i.modifiers.alt;
            if ctrl {
                if i.key_pressed(egui::Key::Z) {
                    if i.modifiers.shift {
                        do_redo = true;
                    } else {
                        do_undo = true;
                    }
                } else if i.key_pressed(egui::Key::Y) {
                    do_redo = true;
                } else if i.key_pressed(egui::Key::A) {
                    if i.modifiers.shift {
                        do_clear_sel = true;
                    } else {
                        do_select_all = true;
                    }
                } else if i.key_pressed(egui::Key::L) && !i.modifiers.shift {
                    do_select_linked = true;
                } else if i.key_pressed(egui::Key::B) && !i.modifiers.shift {
                    do_bevel = true;
                }
            } else if alt {
                if i.key_pressed(egui::Key::Z) {
                    do_toggle_xray = true;
                }
            } else {
                if i.key_down(egui::Key::W) {
                    move_fwd += 1.0;
                }
                if i.key_down(egui::Key::S) {
                    move_fwd -= 1.0;
                }
                if i.key_down(egui::Key::D) {
                    move_right += 1.0;
                }
                if i.key_down(egui::Key::A) {
                    move_right -= 1.0;
                }
                if i.key_pressed(egui::Key::Num1) {
                    set_mode = Some(EditMode::Face);
                } else if i.key_pressed(egui::Key::Num2) {
                    set_mode = Some(EditMode::Vertex);
                } else if i.key_pressed(egui::Key::Num3) {
                    set_mode = Some(EditMode::Object);
                } else if i.key_pressed(egui::Key::Num4) {
                    set_mode = Some(EditMode::Sculpt);
                } else if i.key_pressed(egui::Key::Num5) {
                    set_mode = Some(EditMode::Paint);
                } else if i.modifiers.shift
                    && matches!(mode_now, EditMode::Face | EditMode::Paint)
                    && i.key_pressed(egui::Key::F)
                {
                    do_color_selected = true;
                } else if i.modifiers.shift
                    && matches!(mode_now, EditMode::Face | EditMode::Paint)
                    && i.key_pressed(egui::Key::T)
                {
                    do_apply_texture = true;
                } else if mode_now == EditMode::Paint && i.key_pressed(egui::Key::B) {
                    paint_tool = Some(PaintTool::Brush);
                } else if mode_now == EditMode::Paint && i.key_pressed(egui::Key::F) {
                    paint_tool = Some(PaintTool::FillFace);
                } else if mode_now == EditMode::Paint && i.key_pressed(egui::Key::G) {
                    paint_tool = Some(PaintTool::FillPart);
                } else if mode_now == EditMode::Paint && i.key_pressed(egui::Key::V) {
                    paint_tool = Some(PaintTool::Pick);
                } else if i.key_pressed(egui::Key::C) {
                    do_toggle_paint = true;
                } else if i.key_pressed(egui::Key::Escape) {
                    do_exit_paint = true;
                } else if i.key_pressed(egui::Key::OpenBracket) {
                    radius_delta -= 6.0;
                } else if i.key_pressed(egui::Key::CloseBracket) {
                    radius_delta += 6.0;
                } else if i.key_pressed(egui::Key::E) {
                    do_extrude = true;
                } else if i.key_pressed(egui::Key::I) {
                    do_inset = true;
                } else if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::X) {
                    do_delete = true;
                }
            }
        });

        if do_undo {
            self.perform_undo();
        }
        if do_redo {
            self.perform_redo();
        }
        if do_select_all {
            self.select_all();
        }
        if do_select_linked {
            self.select_linked_selection();
        }
        if do_bevel {
            self.begin_bevel();
        }
        if do_clear_sel {
            self.clear_selection();
        }
        if do_toggle_paint && self.knife.is_none() {
            self.select_tool = match self.select_tool {
                SelectTool::Box => SelectTool::Paint,
                SelectTool::Paint => SelectTool::Box,
            };
            self.status = match self.select_tool {
                SelectTool::Box => "select tool: Box".into(),
                SelectTool::Paint => "select tool: Paint (Esc to exit)".into(),
            };
        }
        if do_exit_paint && self.select_tool == SelectTool::Paint {
            self.select_tool = SelectTool::Box;
            self.status = "select tool: Box".into();
        }
        if do_toggle_xray {
            self.xray = !self.xray;
            self.status = if self.xray { "x-ray select: ON".into() } else { "x-ray select: OFF".into() };
        }
        if radius_delta != 0.0 {
            if self.mode == EditMode::Paint {
                self.adjust_paint_radius(radius_delta > 0.0);
            } else {
                self.sculpt_radius = (self.sculpt_radius + radius_delta).clamp(12.0, 160.0);
                self.status = format!("brush radius: {:.0}px", self.sculpt_radius);
            }
        }
        if do_color_selected {
            self.color_selected_faces();
        }
        if do_apply_texture {
            self.apply_texture(false);
        }
        if let Some(t) = paint_tool {
            self.set_paint_tool(t);
        }
        if let Some(m) = set_mode {
            self.cancel_knife();
            self.mode = m;
            self.gizmo_drag = None;
            self.select_drag = None;
            self.sculpt_stroke = None;
            self.paint.cancel_stroke();
            self.status = match m {
                EditMode::Face => "mode: Face".into(),
                EditMode::Vertex => "mode: Vertex".into(),
                EditMode::Object => "mode: Part/Object".into(),
                EditMode::Sculpt => "mode: Sculpt".into(),
                EditMode::Paint => "mode: Paint (B brush, F fill face, G fill part, V pick)".into(),
            };
        }
        if do_extrude && self.mode != EditMode::Paint && self.knife.is_none() {
            let mut faces = self.selected_faces_vec();
            if !faces.is_empty() {
                faces.sort_unstable_by(|a, b| b.cmp(a));
                self.push_undo();
                let mut new_sel = BTreeSet::new();
                for fi in faces {
                    if let Some(nf) = self.mesh.extrude_face(fi, self.extrude_dist) {
                        new_sel.insert(nf);
                    }
                }
                self.sel_faces = new_sel;
                self.sel_face = self.sel_faces.iter().next_back().copied();
                self.sel_all = false;
                self.status = format!("extruded {} face(s) by {:.2}", self.sel_faces.len(), self.extrude_dist);
            }
        }
        if do_inset && self.mode != EditMode::Paint && self.knife.is_none() {
            let mut faces = self.selected_faces_vec();
            if !faces.is_empty() {
                faces.sort_unstable_by(|a, b| b.cmp(a));
                self.push_undo();
                let mut new_sel = BTreeSet::new();
                for fi in faces {
                    if let Some(nf) = self.mesh.inset_face(fi, self.inset_scale) {
                        new_sel.insert(nf);
                    }
                }
                self.sel_faces = new_sel;
                self.sel_face = self.sel_faces.iter().next_back().copied();
                self.sel_all = false;
                self.status = format!("inset {} face(s) ({:.2})", self.sel_faces.len(), self.inset_scale);
            }
        }
        if move_fwd != 0.0 || move_right != 0.0 {
            let dt = ui.input(|i| i.stable_dt.clamp(0.001, 0.05));
            let shift = ui.input(|i| i.modifiers.shift);
            let (_, forward, right, _) = self.camera_basis();
            let fwd_xz = vec3(forward.x, 0.0, forward.z).normalize_or_zero();
            let speed = (self.dist * 0.9).max(1.5) * if shift { 2.5 } else { 1.0 };
            self.target += (fwd_xz * move_fwd + right * move_right) * (dt * speed);
            ui.ctx().request_repaint();
        }
        if do_delete && self.knife.is_none() {
            self.delete_selected();
        }
    }

    pub fn delete_selected(&mut self) {
        if self.bevel.is_some() || self.knife.is_some() {
            return;
        }
        if self.sel_all {
            if !self.mesh.faces.is_empty() || !self.mesh.verts.is_empty() {
                self.push_undo();
                self.mesh.verts.clear();
                self.mesh.faces.clear();
                self.mesh.sync_face_attrs();
                self.clear_selection();
                self.status = "deleted all".into();
            }
            return;
        }
        match self.mode {
            EditMode::Object => {
                if let Some(fi) = self.sel_face.filter(|&f| f < self.mesh.faces.len()) {
                    self.push_undo();
                    self.mesh.delete_part(fi);
                    self.clamp_selection();
                    self.status = "deleted selected part".into();
                }
            }
            EditMode::Sculpt | EditMode::Paint => {}
            EditMode::Vertex => {
                if let Some(vi) = self.sel_vert.filter(|&v| v < self.mesh.verts.len()) {
                    self.push_undo();
                    self.mesh.remove_vertex(vi);
                    self.clamp_selection();
                    self.status = format!("deleted vertex #{vi}");
                }
            }
            EditMode::Face => {
                let mut faces = self.selected_faces_vec();
                if !faces.is_empty() {
                    let count = faces.len();
                    faces.sort_unstable_by(|a, b| b.cmp(a));
                    self.push_undo();
                    for fi in faces {
                        if fi < self.mesh.faces.len() {
                            self.mesh.delete_face(fi);
                        }
                    }
                    self.clear_selection();
                    self.status = format!("deleted {count} face(s)");
                }
            }
        }
    }

    pub fn duplicate_selected(&mut self) {
        if self.bevel.is_some() || self.knife.is_some() {
            return;
        }
        let fi = self.sel_face.filter(|&f| f < self.mesh.faces.len()).or_else(|| {
            if self.sel_all && !self.mesh.faces.is_empty() {
                Some(0)
            } else {
                None
            }
        });
        if let Some(fi) = fi {
            self.push_undo();
            if let Some(new_seed) = self.mesh.duplicate_part(fi) {
                self.sel_all = false;
                self.sel_faces.clear();
                self.sel_faces.insert(new_seed);
                self.sel_face = Some(new_seed);
                self.status = "duplicated selected part".into();
            }
        }
    }

    /// Left sidebar panel: Add Primitive, Parts hierarchy, and File / OBJ controls.
    /// Returns `Some("assets/<name>.obj")` when the user clicks "Add to Scene".
    pub fn left_panel(&mut self, ui: &mut egui::Ui, engine: &mut Engine) -> Option<String> {
        let mut add_to_scene: Option<String> = None;
        panel_header(ui, "Model", true);
        if self.paint.root != engine.root {
            self.paint.root = engine.root.clone();
        }
        if self.mode == EditMode::Paint {
            self.paint.refresh_textures();
        }

        egui::ScrollArea::vertical().id_salt("modeler_left_scroll").show(ui, |ui| {
            // Parts section (connected components, like Hierarchy).
            section(ui, "Parts", true, |ui| {
                let comps = self.mesh.list_components();
                let active_part: HashSet<usize> = self
                    .sel_face
                    .filter(|&fi| fi < self.mesh.faces.len())
                    .map(|fi| self.mesh.connected_faces(fi).into_iter().collect())
                    .unwrap_or_default();

                if comps.is_empty() {
                    ui.label(egui::RichText::new("(empty mesh)").font(ui_font(14.0)).color(DIM()));
                } else {
                    for (idx, (seed_face, face_count)) in comps.iter().enumerate() {
                        let selected = active_part.contains(seed_face);
                        let label = format!("Part {} ({} faces)", idx + 1, face_count);
                        let fill = if selected { ACCENT_DIM() } else { Color32::TRANSPARENT };
                        let fg = if selected { ACCENT() } else { TEXT() };
                        let resp = ui.add_sized(
                            Vec2::new(ui.available_width(), 26.0),
                            egui::Button::new(egui::RichText::new(label).font(ui_font(14.0)).color(fg))
                                .fill(fill)
                                .stroke(if selected {
                                    Stroke::new(1.0_f32, ACCENT())
                                } else {
                                    Stroke::NONE
                                }),
                        );
                        if tip(resp, "Select this connected part").clicked() {
                            self.sel_all = false;
                            self.sel_faces.clear();
                            self.sel_faces.insert(*seed_face);
                            self.sel_face = Some(*seed_face);
                            self.mode = EditMode::Object;
                            self.gizmo_drag = None;
                            self.status = format!("selected part {} ({} faces)", idx + 1, face_count);
                        }
                    }
                }
            });

            // File / OBJ section.
            section(ui, "File / OBJ", true, |ui| {
                let existing_objs = self.list_project_objs(engine);
                if self.selected_obj.is_empty() {
                    if let Some(first) = existing_objs.first() {
                        self.selected_obj = first.clone();
                    }
                }

                ui.label(egui::RichText::new("Load OBJ").font(ui_font(14.0)).color(DIM()));
                let combo_label = if self.selected_obj.is_empty() {
                    "(none)".to_string()
                } else {
                    self.selected_obj.clone()
                };
                egui::ComboBox::from_id_salt("modeler_obj_picker")
                    .selected_text(combo_label)
                    .width((ui.available_width() - 4.0).max(80.0))
                    .show_ui(ui, |ui| {
                        for f in &existing_objs {
                            ui.selectable_value(&mut self.selected_obj, f.clone(), f);
                        }
                    });
                ui.add_space(2.0);
                let can_load = !self.selected_obj.is_empty();
                let load_btn = egui::Button::new(
                    egui::RichText::new("Load OBJ")
                        .font(ui_font(14.0))
                        .color(if can_load { TEXT() } else { DIM() }),
                )
                .fill(PANEL_HI())
                .min_size(Vec2::new(ui.available_width(), 26.0));
                if tip(ui.add_enabled(can_load, load_btn), "Load selected assets/*.obj into editor").clicked() {
                    let target_file = self.selected_obj.clone();
                    self.load_obj(engine, &target_file);
                }

                ui.add_space(6.0);
                ui.label(egui::RichText::new("Name").font(ui_font(14.0)).color(DIM()));
                ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .desired_width(ui.available_width())
                        .font(mono_font(14.0)),
                );
                ui.add_space(4.0);

                let full_w = ui.available_width().max(80.0);
                let save_btn = egui::Button::new(
                    egui::RichText::new("Save OBJ").font(ui_font(14.0)).color(TEXT()),
                )
                .fill(PANEL_HI())
                .min_size(Vec2::new(full_w, 26.0));
                if tip(ui.add(save_btn), "Export mesh to assets/<name>.obj").clicked() {
                    self.save_obj(engine);
                }
                ui.add_space(3.0);

                let add_btn = egui::Button::new(
                    egui::RichText::new("Add to Scene").font(ui_font(14.0)).color(BG()),
                )
                .fill(ACCENT())
                .min_size(Vec2::new(full_w, 26.0));
                if tip(ui.add(add_btn), "Save OBJ and insert it into the scene").clicked() {
                    if let Some(rel) = self.save_obj(engine) {
                        add_to_scene = Some(rel);
                    }
                }
            });

            ui.add_space(6.0);
            ui.label(egui::RichText::new(&self.status).font(ui_font(14.0)).color(DIM()));
        });

        add_to_scene
    }

    /// Center edge-to-edge 3D viewport with compact floating toolbar at top-left.
    pub fn viewport_panel(&mut self, ui: &mut egui::Ui, pixel_size: f32) {
        self.handle_hotkeys(ui);
        let avail = ui.available_size();
        let size = Vec2::new(avail.x.max(120.0), avail.y.max(120.0));
        let (vp_rect, vp_resp) = ui.allocate_exact_size(size, Sense::click_and_drag());

        self.draw_viewport(ui, vp_rect, pixel_size);
        let (over_toolbar, tb_bottom) = self.draw_floating_toolbar(ui, vp_rect);

        // Viewport HUD stats placed below the toolbar (handles wrapping cleanly).
        let painter = ui.painter().with_clip_rect(vp_rect);
        let stats = format!(
            "V:{}  F:{}  T:{}",
            self.mesh.verts.len(),
            self.mesh.faces.len(),
            self.mesh.tri_count()
        );
        painter.text(
            Pos2::new(vp_rect.min.x + 10.0, tb_bottom + 6.0),
            Align2::LEFT_TOP,
            stats,
            mono_font(14.0),
            TEXT(),
        );
        let bevel_hint = format!(
            "BEVEL {:.3} | Mouse distance: width | Shift fine | Ctrl snap | [ ] depth | LMB/Enter OK | RMB/Esc cancel",
            self.bevel_width
        );
        let hint = if self.bevel.is_some() {
            bevel_hint.as_str()
        } else if self.knife.is_some() {
            self.knife_hint().unwrap_or("")
        } else {
            match self.mode {
                EditMode::Sculpt => "LMB Sculpt | Shift Smooth | Ctrl Carve | [ / ] Radius | RMB Orbit | Ctrl+Z Undo",
                EditMode::Paint => self.paint_hint(),
                _ => "LMB Click/Box | Shift+Click Add | Alt+Click Loop | L Linked | Ctrl+B Bevel | K Knife | C Circle | E Extrude | I Inset | 1-5 Mode",
            }
        };
        let hint_col = with_alpha(TEXT(), 175);
        let text = Self::fit_hint(ui, hint, (vp_rect.width() - 16.0).max(80.0));
        let galley = ui.fonts(|f| f.layout_no_wrap(text, ui_font(14.0), hint_col));
        let hint_pos = Pos2::new(vp_rect.min.x + 8.0, vp_rect.max.y - 6.0 - galley.size().y);
        painter.galley(hint_pos, galley, hint_col);

        if !over_toolbar {
            self.handle_viewport_input(ui, vp_rect, &vp_resp);
        }
    }

    fn switch_mode_from_toolbar(&mut self, mode: EditMode) {
        self.cancel_knife();
        self.mode = mode;
        self.gizmo_drag = None;
        self.select_drag = None;
        self.sculpt_stroke = None;
        self.paint.cancel_stroke();
    }

    /// Compact floating toolbar at top-left of the 3D viewport (matching Scene view's floating bar).
    /// Adapts to the available width: short labels, dropdowns for modes and views, and the display
    /// toggles folded into the View dropdown when the viewport is very narrow.
    /// Returns `(pointer_over_toolbar, toolbar_bottom_y)`.
    fn draw_floating_toolbar(&mut self, ui: &mut egui::Ui, vp_rect: Rect) -> (bool, f32) {
        let bar_rect = Rect::from_min_max(
            vp_rect.min + Vec2::new(8.0, 8.0),
            Pos2::new((vp_rect.max.x - 8.0).max(vp_rect.min.x + 40.0), (vp_rect.max.y - 8.0).max(vp_rect.min.y + 40.0)),
        );
        let mut over = false;
        let mut tb_bottom = bar_rect.min.y;
        let child_resp = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
            ui.set_clip_rect(bar_rect);
            let frame_resp = egui::Frame::new()
                .fill(with_alpha(PANEL(), 225))
                .stroke(Stroke::new(1.0_f32, BORDER()))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(egui::Margin::symmetric(4, 3))
                .show(ui, |ui| {
                    let inner_w = ui.available_width();
                    let wide = inner_w >= 880.0;
                    let tiny = inner_w < 330.0;
                    ui.horizontal_wrapped(|ui| {
                        {
                            let sp = ui.spacing_mut();
                            sp.item_spacing = Vec2::new(2.0, 3.0);
                            sp.icon_width = 10.0;
                            sp.button_padding = Vec2::new(4.0, 2.0);
                            sp.interact_size = Vec2::new(0.0, 22.0);
                            sp.combo_width = 0.0;
                        }
                        let tb_btn = |ui: &mut egui::Ui, label: &str, active: bool, help: &str| -> bool {
                            let b = egui::Button::new(
                                egui::RichText::new(label)
                                    .font(ui_font(14.0))
                                    .color(if active { BG() } else { TEXT() }),
                            )
                            .fill(if active { ACCENT() } else { PANEL_HI() });
                            tip(ui.add(b), help).clicked()
                        };
                        let modes = [
                            (EditMode::Face, "Face", "Face (1): select and edit faces"),
                            (EditMode::Vertex, "Vert", "Vertex (2): select and move vertices"),
                            (EditMode::Object, "Part", "Part (3): select and transform connected parts"),
                            (EditMode::Sculpt, "Sculpt", "Sculpt (4): sculpt the mesh with brush tools"),
                            (EditMode::Paint, "Paint", "Paint (5): paint face colors and textures (brush, fill, eyedropper)"),
                        ];
                        let mut new_mode: Option<EditMode> = None;
                        if wide {
                            for (mode, label, help) in modes {
                                if tb_btn(ui, label, self.mode == mode, help) {
                                    new_mode = Some(mode);
                                }
                            }
                        } else {
                            let cur = modes.iter().find(|m| m.0 == self.mode).map(|m| m.1).unwrap_or("Face");
                            let resp = egui::ComboBox::from_id_salt("modeler_mode_combo")
                                .selected_text(egui::RichText::new(cur).font(ui_font(14.0)))
                                .width(52.0)
                                .show_ui(ui, |ui| {
                                    for (i, (mode, label, help)) in modes.iter().enumerate() {
                                        let text = format!("{label} ({})", i + 1);
                                        if tip(ui.selectable_label(self.mode == *mode, text), help).clicked() {
                                            new_mode = Some(*mode);
                                        }
                                    }
                                });
                            tip(resp.response, "Edit mode (keys 1-5)");
                        }
                        if let Some(mode) = new_mode {
                            self.switch_mode_from_toolbar(mode);
                        }

                        if !matches!(self.mode, EditMode::Sculpt | EditMode::Paint) {
                            if wide {
                                ui.separator();
                                if tb_btn(ui, "Box", self.select_tool == SelectTool::Box, "Box select drag (Blender default)") {
                                    self.select_tool = SelectTool::Box;
                                }
                                if tb_btn(ui, "Circle", self.select_tool == SelectTool::Paint, "Circle/paint brush select (C, Esc to exit)") {
                                    self.select_tool = SelectTool::Paint;
                                }
                            } else {
                                let (label, next) = match self.select_tool {
                                    SelectTool::Box => ("Box", SelectTool::Paint),
                                    SelectTool::Paint => ("Circ", SelectTool::Box),
                                };
                                if tb_btn(
                                    ui,
                                    label,
                                    false,
                                    "Select tool: Box (drag) or Circle (paint brush, C). Click to switch",
                                ) {
                                    self.select_tool = next;
                                }
                            }
                        }
                        if matches!(self.mode, EditMode::Face | EditMode::Vertex)
                            && tb_btn(
                                ui,
                                if wide { "Knife" } else { "K" },
                                self.knife.is_some(),
                                "Knife (K): click to add cut points on the mesh, Enter confirm, Esc cancel, Backspace undo point",
                            )
                        {
                            self.toggle_knife();
                            ui.memory_mut(|m| {
                                if let Some(id) = m.focused() {
                                    m.surrender_focus(id);
                                }
                            });
                        }

                        if wide {
                            ui.separator();
                        }

                        let views = [
                            ("Persp", 0.72_f32, 0.48_f32, "Perspective 3/4 view"),
                            ("Front", 0.0, 0.0, "Front view (+Z)"),
                            ("Side", std::f32::consts::FRAC_PI_2, 0.0, "Side view (+X)"),
                            ("Top", 0.0, 1.44, "Top view (+Y)"),
                        ];
                        if wide {
                            for (label, yaw, pitch, help) in views {
                                if tb_btn(ui, label, false, help) {
                                    self.yaw = yaw;
                                    self.pitch = pitch;
                                }
                            }
                        } else {
                            let resp = egui::ComboBox::from_id_salt("modeler_view_combo")
                                .selected_text(egui::RichText::new("View").font(ui_font(14.0)))
                                .width(36.0)
                                .show_ui(ui, |ui| {
                                    for (label, yaw, pitch, help) in views {
                                        if tip(ui.selectable_label(false, label), help).clicked() {
                                            self.yaw = yaw;
                                            self.pitch = pitch;
                                        }
                                    }
                                    if tiny {
                                        ui.separator();
                                        if tip(ui.selectable_label(self.wireframe, "Wire"), "Toggle wireframe view").clicked() {
                                            self.wireframe = !self.wireframe;
                                        }
                                        if tip(ui.selectable_label(self.xray, "X-Ray"), "Select through mesh (Alt+Z)").clicked() {
                                            self.xray = !self.xray;
                                        }
                                        if tip(ui.selectable_label(self.snap, "Snap"), "Toggle 0.25 grid snap while dragging gizmo (or hold Ctrl)").clicked() {
                                            self.snap = !self.snap;
                                        }
                                    }
                                });
                            tip(resp.response, "Camera views and display options");
                        }

                        if !tiny {
                            if wide {
                                ui.separator();
                            }
                            if tb_btn(ui, "Wire", self.wireframe, "Toggle wireframe view") {
                                self.wireframe = !self.wireframe;
                            }
                            if tb_btn(ui, "X-Ray", self.xray, "Select through mesh (Alt+Z)") {
                                self.xray = !self.xray;
                            }
                            if tb_btn(ui, "Snap", self.snap, "Toggle 0.25 grid snap while dragging gizmo (or hold Ctrl)") {
                                self.snap = !self.snap;
                            }
                        }

                        if wide {
                            ui.separator();
                            ui.label(egui::RichText::new("Sym").font(ui_font(14.0)).color(DIM()));
                        }
                        for (label, axis, on) in [("SX", 'X', self.sym_x), ("SY", 'Y', self.sym_y), ("SZ", 'Z', self.sym_z)] {
                            if tb_btn(ui, label, on, &format!("Live {axis}-axis symmetry")) {
                                match axis {
                                    'X' => self.sym_x = !self.sym_x,
                                    'Y' => self.sym_y = !self.sym_y,
                                    _ => self.sym_z = !self.sym_z,
                                }
                            }
                        }

                        if wide {
                            ui.separator();
                        }
                        for (is_undo, enabled, help) in [
                            (true, !self.undo.is_empty(), "Undo last edit (Ctrl+Z)"),
                            (false, !self.redo_stack.is_empty(), "Redo edit (Ctrl+Y / Ctrl+Shift+Z)"),
                        ] {
                            let resp = ui.add_enabled(
                                enabled,
                                egui::Button::new("").fill(PANEL_HI()).min_size(Vec2::new(24.0, 22.0)),
                            );
                            let col = if enabled { TEXT() } else { DIM() };
                            let c = resp.rect.center();
                            let d = if is_undo { -1.0_f32 } else { 1.0_f32 };
                            let st = Stroke::new(2.0_f32, col);
                            let painter = ui.painter();
                            let tip_pt = c + Vec2::new(5.0 * d, 0.0);
                            painter.line_segment([c - Vec2::new(5.0 * d, 0.0), tip_pt], st);
                            painter.line_segment([tip_pt, tip_pt - Vec2::new(4.0 * d, 4.0)], st);
                            painter.line_segment([tip_pt, tip_pt - Vec2::new(4.0 * d, -4.0)], st);
                            if tip(resp, help).clicked() {
                                if is_undo {
                                    self.perform_undo();
                                } else {
                                    self.perform_redo();
                                }
                            }
                        }
                    });
                });
            tb_bottom = frame_resp.response.rect.max.y;
            if ui.rect_contains_pointer(frame_resp.response.rect) {
                over = true;
            }
        });
        let _ = child_resp;
        (over, tb_bottom)
    }

    /// Longest prefix of `hint` that fits `max_w` on one line, cut at a hint separator (" | " or ", ")
    /// and ending in "..." when something was dropped.
    fn fit_hint(ui: &egui::Ui, hint: &str, max_w: f32) -> String {
        let measure = |t: &str| ui.fonts(|f| f.layout_no_wrap(t.to_string(), ui_font(14.0), Color32::WHITE).size().x);
        if measure(hint) <= max_w {
            return hint.to_string();
        }
        let mut cuts: Vec<usize> = hint.match_indices(" | ").map(|(i, _)| i).collect();
        cuts.extend(hint.match_indices(", ").map(|(i, _)| i));
        cuts.sort_unstable();
        for &c in cuts.iter().rev() {
            let cand = format!("{} ...", &hint[..c]);
            if measure(&cand) <= max_w {
                return cand;
            }
        }
        let mut chars: Vec<char> = hint.chars().collect();
        while chars.len() > 1 {
            chars.pop();
            let cand: String = chars.iter().collect::<String>() + "...";
            if measure(&cand) <= max_w {
                return cand;
            }
        }
        String::new()
    }

    /// Right inspector panel: Selection, Face Ops, Vertex Ops, and Mesh & Symmetry tools.
    pub fn right_panel(&mut self, ui: &mut egui::Ui) {
        panel_header(ui, "Tools", true);

        egui::ScrollArea::vertical().id_salt("modeler_right_scroll").show(ui, |ui| {
            // Selection section.
            section(ui, "Selection", true, |ui| {
                let mode_str = match self.mode {
                    EditMode::Face => "Face",
                    EditMode::Vertex => "Vertex",
                    EditMode::Object => "Part",
                    EditMode::Sculpt => "Sculpt",
                    EditMode::Paint => "Paint",
                };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Mode").font(ui_font(14.0)).color(DIM()));
                    ui.label(egui::RichText::new(mode_str).font(ui_font(14.0)).color(ACCENT()).strong());
                });
                let sel_summary = match self.mode {
                    EditMode::Face => {
                        let count = self.sel_faces.len();
                        if self.sel_all {
                            format!("All faces ({})", self.mesh.faces.len())
                        } else if count > 1 {
                            format!("{count} faces selected")
                        } else {
                            self.sel_face
                                .filter(|&fi| fi < self.mesh.faces.len())
                                .map(|fi| format!("Face #{fi} ({} verts)", self.mesh.faces[fi].len()))
                                .unwrap_or_else(|| "None".into())
                        }
                    }
                    EditMode::Vertex => {
                        let count = self.sel_verts.len();
                        if self.sel_all {
                            format!("All verts ({})", self.mesh.verts.len())
                        } else if count > 1 {
                            format!("{count} verts selected")
                        } else {
                            self.sel_vert
                                .filter(|&vi| vi < self.mesh.verts.len())
                                .map(|vi| format!("Vertex #{vi}"))
                                .unwrap_or_else(|| "None".into())
                        }
                    }
                    EditMode::Object => self
                        .sel_face
                        .filter(|&fi| fi < self.mesh.faces.len())
                        .map(|fi| format!("Part ({} faces)", self.mesh.connected_faces(fi).len()))
                        .unwrap_or_else(|| "None".into()),
                    EditMode::Sculpt => format!("Brush: {:?}", self.sculpt_brush),
                    EditMode::Paint => {
                        let n = if self.sel_all { self.mesh.faces.len() } else { self.sel_faces.len() };
                        format!("{n} face(s) selected for Color / Texture")
                    }
                };
                ui.label(egui::RichText::new(sel_summary).font(ui_font(14.0)).color(TEXT()));
                if self.mode == EditMode::Paint {
                    ui.horizontal(|ui| {
                        let c = self.paint.color;
                        let (r, _) = ui.allocate_exact_size(Vec2::new(36.0, 18.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::ZERO, c);
                        ui.painter().rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
                        ui.label(
                            egui::RichText::new(format!("Color #{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()))
                                .font(mono_font(14.0))
                                .color(TEXT()),
                        );
                    });
                }
                ui.label(
                    egui::RichText::new(format!(
                        "V: {}   F: {}   T: {}   Parts: {}",
                        self.mesh.verts.len(),
                        self.mesh.faces.len(),
                        self.mesh.tri_count(),
                        self.mesh.count_components()
                    ))
                    .font(mono_font(14.0))
                    .color(DIM()),
                );
            });

            // Sculpt section.
            section(ui, "Sculpt", self.mode == EditMode::Sculpt, |ui| {
                self.draw_sculpt_controls(ui);
            });

            // Paint section.
            section(ui, "Paint", true, |ui| {
                self.draw_paint_controls(ui);
            });

            // Face Ops section.
            section(ui, "Face Ops", self.mode == EditMode::Face, |ui| {
                self.draw_face_controls(ui);
            });

            // Vertex Ops section.
            section(ui, "Vertex Ops", self.mode == EditMode::Vertex, |ui| {
                self.draw_vertex_controls(ui);
            });

            // Mesh & Symmetry section.
            section(ui, "Mesh & Symmetry", true, |ui| {
                self.draw_object_controls(ui);
            });
        });
    }

    /// Renders the 3-pane modeler layout (`left_panel` ~240px | `viewport_panel` flex | `right_panel` ~280px).
    /// Returns `Some("assets/<name>.obj")` when the user clicks "Add to Scene".
    pub fn show_contents(&mut self, ui: &mut egui::Ui, engine: &mut Engine) -> Option<String> {
        let mut add_to_scene: Option<String> = None;
        let pixel_size = engine.shared.borrow().world.fx.pixel.max(1.0);
        let full = ui.available_rect_before_wrap();
        let total_w = full.width().max(320.0);
        let left_w = 240.0_f32.min(total_w * 0.28);
        let right_w = 280.0_f32.min(total_w * 0.30);

        let left_rect = Rect::from_min_max(full.min, Pos2::new(full.min.x + left_w, full.max.y));
        let right_rect = Rect::from_min_max(Pos2::new(full.max.x - right_w, full.min.y), full.max);
        let center_rect = Rect::from_min_max(
            Pos2::new(left_rect.max.x, full.min.y),
            Pos2::new(right_rect.min.x, full.max.y),
        );

        // Left PANEL().
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left_rect), |ui| {
            ui.set_clip_rect(left_rect);
            egui::Frame::new()
                .fill(PANEL())
                .stroke(Stroke::new(1.0_f32, BORDER()))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    if let Some(p) = self.left_panel(ui, engine) {
                        add_to_scene = Some(p);
                    }
                });
        });

        // Center edge-to-edge 3D viewport.
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(center_rect), |ui| {
            ui.set_clip_rect(center_rect);
            self.viewport_panel(ui, pixel_size);
        });

        // Right PANEL().
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right_rect), |ui| {
            ui.set_clip_rect(right_rect);
            egui::Frame::new()
                .fill(PANEL())
                .stroke(Stroke::new(1.0_f32, BORDER()))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    self.right_panel(ui);
                });
        });

        add_to_scene
    }

    fn draw_face_controls(&mut self, ui: &mut egui::Ui) {
        let has_face = !self.sel_faces.is_empty() || self.sel_face.map_or(false, |fi| fi < self.mesh.faces.len());

        ui.add(egui::Slider::new(&mut self.extrude_dist, 0.05..=1.5).text("Extrude"));
        ui.add(egui::Slider::new(&mut self.inset_scale, 0.1..=0.95).text("Inset"));
        ui.add(egui::Slider::new(&mut self.bevel_width, 0.01..=0.5).text("Bevel"));
        tip(
            ui.add(egui::Slider::new(&mut self.bevel_depth, -1.0..=2.0).text("Depth")),
            "Flat-region bevel: inner ring offset along the normal as a multiple of the width (0 = flat inset, 1 = 45 degree band, negative sinks). Cube-style edge bevels ignore it ([ / ] adjust while beveling)",
        );
        ui.add_space(4.0);

        let btn_w = ((ui.available_width() - 6.0) * 0.5).max(60.0);
        let pair_btn = |ui: &mut egui::Ui, label: &str, help: &str, col: Color32| -> bool {
            let b = egui::Button::new(
                egui::RichText::new(label)
                    .font(ui_font(14.0))
                    .color(if has_face { col } else { DIM() }),
            )
            .fill(PANEL_HI())
            .min_size(Vec2::new(btn_w, 26.0));
            tip(ui.add_enabled(has_face, b), help).clicked()
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Extrude (E)", "Extrude selected face(s) along normal (E)", TEXT()) {
                let mut faces = self.selected_faces_vec();
                if !faces.is_empty() {
                    faces.sort_unstable_by(|a, b| b.cmp(a));
                    self.push_undo();
                    let mut new_sel = BTreeSet::new();
                    for fi in faces {
                        if let Some(nf) = self.mesh.extrude_face(fi, self.extrude_dist) {
                            new_sel.insert(nf);
                        }
                    }
                    self.sel_faces = new_sel;
                    self.sel_face = self.sel_faces.iter().next_back().copied();
                    self.sel_all = false;
                    self.status = format!("extruded {} face(s) by {:.2}", self.sel_faces.len(), self.extrude_dist);
                }
            }
            if pair_btn(ui, "Inset (I)", "Inset selected face(s) toward center (I)", TEXT()) {
                let mut faces = self.selected_faces_vec();
                if !faces.is_empty() {
                    faces.sort_unstable_by(|a, b| b.cmp(a));
                    self.push_undo();
                    let mut new_sel = BTreeSet::new();
                    for fi in faces {
                        if let Some(nf) = self.mesh.inset_face(fi, self.inset_scale) {
                            new_sel.insert(nf);
                        }
                    }
                    self.sel_faces = new_sel;
                    self.sel_face = self.sel_faces.iter().next_back().copied();
                    self.sel_all = false;
                    self.status = format!("inset {} face(s) ({:.2})", self.sel_faces.len(), self.inset_scale);
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Scale 0.8x", "Scale selection down by 0.8x", TEXT()) {
                if self.sel_all || self.mode == EditMode::Object || self.sel_faces.len() > 1 {
                    if let Some(center) = self.selection_center() {
                        let verts = self.selection_verts();
                        if !verts.is_empty() {
                            self.push_undo();
                            for vi in verts {
                                if vi < self.mesh.verts.len() {
                                    self.mesh.verts[vi] = center + (self.mesh.verts[vi] - center) * 0.8;
                                }
                            }
                            self.status = "scaled selection by 0.8x".into();
                        }
                    }
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    self.mesh.scale_face(fi, 0.8);
                    self.status = format!("scaled face #{fi} by 0.8x");
                }
            }
            if pair_btn(ui, "Scale 1.25x", "Scale selection up by 1.25x", TEXT()) {
                if self.sel_all || self.mode == EditMode::Object || self.sel_faces.len() > 1 {
                    if let Some(center) = self.selection_center() {
                        let verts = self.selection_verts();
                        if !verts.is_empty() {
                            self.push_undo();
                            for vi in verts {
                                if vi < self.mesh.verts.len() {
                                    self.mesh.verts[vi] = center + (self.mesh.verts[vi] - center) * 1.25;
                                }
                            }
                            self.status = "scaled selection by 1.25x".into();
                        }
                    }
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    self.mesh.scale_face(fi, 1.25);
                    self.status = format!("scaled face #{fi} by 1.25x");
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Move +", "Move selected face(s) outward along normal (+0.2)", TEXT()) {
                if self.sel_faces.len() > 1 {
                    let faces = self.selected_faces_vec();
                    let avg_n = faces.iter().fold(Vec3::ZERO, |acc, &fi| acc + self.mesh.face_normal(fi)).normalize_or_zero();
                    let verts = self.selection_verts();
                    if !verts.is_empty() {
                        self.push_undo();
                        for vi in verts {
                            self.mesh.verts[vi] += avg_n * 0.2;
                        }
                        self.status = format!("moved {} faces +0.2", faces.len());
                    }
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    let n = self.mesh.face_normal(fi);
                    self.mesh.move_face(fi, n * 0.2);
                    self.status = format!("moved face #{fi} +0.2");
                }
            }
            if pair_btn(ui, "Move -", "Move selected face(s) inward along normal (-0.2)", TEXT()) {
                if self.sel_faces.len() > 1 {
                    let faces = self.selected_faces_vec();
                    let avg_n = faces.iter().fold(Vec3::ZERO, |acc, &fi| acc + self.mesh.face_normal(fi)).normalize_or_zero();
                    let verts = self.selection_verts();
                    if !verts.is_empty() {
                        self.push_undo();
                        for vi in verts {
                            self.mesh.verts[vi] -= avg_n * 0.2;
                        }
                        self.status = format!("moved {} faces -0.2", faces.len());
                    }
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    let n = self.mesh.face_normal(fi);
                    self.mesh.move_face(fi, n * -0.2);
                    self.status = format!("moved face #{fi} -0.2");
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Pinch", "Collapse selected face to a single point", TEXT()) {
                if let Some(fi) = self.sel_face {
                    self.push_undo();
                    self.mesh.pinch_face_to_point(fi);
                    self.clamp_selection();
                    self.status = format!("pinched face #{fi} to point");
                }
            }
            if pair_btn(ui, "Subdivide", "Subdivide selection (whole mesh in Part mode or Ctrl+A)", TEXT()) {
                if self.sel_all || self.mode == EditMode::Object {
                    self.push_undo();
                    self.mesh.subdivide_all();
                    self.clamp_selection();
                    self.status = "subdivided all faces".into();
                } else if self.sel_faces.len() > 1 {
                    let mut faces = self.selected_faces_vec();
                    faces.sort_unstable_by(|a, b| b.cmp(a));
                    let count = faces.len();
                    self.push_undo();
                    for fi in faces {
                        if fi < self.mesh.faces.len() {
                            self.mesh.subdivide_face(fi);
                        }
                    }
                    self.clamp_selection();
                    self.status = format!("subdivided {count} faces");
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    self.mesh.subdivide_face(fi);
                    self.clamp_selection();
                    self.status = format!("subdivided face #{fi}");
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Bevel (Ctrl+B)", "Chamfer the border of the selected face(s) at the Bevel width (Ctrl+B: interactive, mouse sets width)", TEXT()) {
                self.bevel_selected();
            }
            if pair_btn(ui, "Linked (Ctrl+L)", "Select everything connected to the selection (L: piece under cursor, Shift+L adds)", TEXT()) {
                self.select_linked_selection();
            }
        });
        ui.label(
            egui::RichText::new("Alt+Click: face loop (Shift adds)")
                .font(ui_font(14.0))
                .color(DIM()),
        );
        ui.add_space(2.0);
        let del_btn = egui::Button::new(
            egui::RichText::new("Delete Face")
                .font(ui_font(14.0))
                .color(if has_face { RED() } else { DIM() }),
        )
        .fill(PANEL_HI())
        .min_size(Vec2::new(ui.available_width(), 26.0));
        if tip(ui.add_enabled(has_face, del_btn), "Delete selected face(s) (Del / X)").clicked() {
            self.delete_selected();
        }
    }

    fn draw_vertex_controls(&mut self, ui: &mut egui::Ui) {
        if let Some(vi) = self.sel_vert.filter(|&i| i < self.mesh.verts.len()) {
            let mut v = self.mesh.verts[vi];
            let mut any_dragging = false;
            let mut any_started = false;
            let mut changed = false;

            ui.label(egui::RichText::new(format!("Vertex #{vi}")).font(ui_font(14.0)).color(CYAN()));
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (axis, col, val) in [
                    ("X", AXIS[0], &mut v.x),
                    ("Y", AXIS[1], &mut v.y),
                    ("Z", AXIS[2], &mut v.z),
                ] {
                    ui.label(egui::RichText::new(axis).font(ui_font(14.0)).color(col).strong());
                    let resp = ui.add(egui::DragValue::new(val).speed(0.03));
                    drag_lock(&resp);
                    if resp.drag_started() {
                        any_started = true;
                    }
                    if resp.dragged() {
                        any_dragging = true;
                    }
                    if resp.changed() {
                        changed = true;
                    }
                }
            });

            if any_started && !self.drag_undo_pushed {
                self.push_undo();
                self.drag_undo_pushed = true;
                self.field_mirror = self.mirror_partners_of(vi);
            }
            if changed {
                if !self.drag_undo_pushed && !any_dragging {
                    self.push_undo();
                }
                let pairs = if self.drag_undo_pushed {
                    self.field_mirror.clone()
                } else {
                    self.mirror_partners_of(vi)
                };
                self.mesh.verts[vi] = v;
                for (partner, axis) in pairs {
                    if partner != vi && partner < self.mesh.verts.len() {
                        self.mesh.verts[partner] = mirror_vec(v, axis);
                    }
                }
            }
            if !any_dragging {
                self.drag_undo_pushed = false;
            }
        } else {
            ui.label(
                egui::RichText::new("Switch to Vert (2) and click a vertex.")
                    .font(ui_font(14.0))
                    .color(DIM()),
            );
        }

        ui.add_space(4.0);
        ui.add(egui::Slider::new(&mut self.bevel_width, 0.01..=0.5).text("Bevel"));
        let has_vert = !self.sel_verts.is_empty() || self.sel_vert.is_some_and(|vi| vi < self.mesh.verts.len());
        let vbtn_w = ((ui.available_width() - 6.0) * 0.5).max(60.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let vbtn = |ui: &mut egui::Ui, label: &str, help: &str| -> bool {
                let b = egui::Button::new(
                    egui::RichText::new(label)
                        .font(ui_font(14.0))
                        .color(if has_vert { TEXT() } else { DIM() }),
                )
                .fill(PANEL_HI())
                .min_size(Vec2::new(vbtn_w, 26.0));
                tip(ui.add_enabled(has_vert, b), help).clicked()
            };
            if vbtn(ui, "Bevel (Ctrl+B)", "Chamfer the selected vertices at the Bevel width (Ctrl+B: interactive, mouse sets width)") {
                self.bevel_selected();
            }
            if vbtn(ui, "Linked (Ctrl+L)", "Select everything connected to the selection (L: piece under cursor, Shift+L adds)") {
                self.select_linked_selection();
            }
        });
        ui.label(
            egui::RichText::new("Alt+Click: edge loop (Shift adds)")
                .font(ui_font(14.0))
                .color(DIM()),
        );
        ui.add_space(2.0);
        let merge_btn = egui::Button::new(
            egui::RichText::new("Merge Nearby").font(ui_font(14.0)).color(TEXT()),
        )
        .fill(PANEL_HI())
        .min_size(Vec2::new(ui.available_width(), 26.0));
        if tip(ui.add(merge_btn), "Weld nearby vertices within 0.05 distance").clicked() {
            self.push_undo();
            let count = self.mesh.weld_vertices(0.05);
            self.clamp_selection();
            self.status = format!("welded {count} nearby vertices");
        }
    }

    fn draw_sculpt_controls(&mut self, ui: &mut egui::Ui) {
        let btn_w = ((ui.available_width() - 6.0) * 0.5).max(56.0);
        let brushes = [
            (SculptBrush::Draw, "Draw", "Pull surface out along normal (Ctrl carves)"),
            (SculptBrush::Inflate, "Inflate", "Expand surface evenly along vertex normals"),
            (SculptBrush::Smooth, "Smooth", "Smooth bumps (Shift+drag in any brush)"),
            (SculptBrush::Grab, "Grab", "Pull a soft-falloff region with the mouse"),
            (SculptBrush::Flatten, "Flatten", "Level vertices toward the average plane"),
            (SculptBrush::Pinch, "Pinch", "Pinch vertices toward the brush center"),
        ];
        for pair in brushes.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for &(brush, label, help) in pair {
                    let active = self.sculpt_brush == brush;
                    let b = egui::Button::new(
                        egui::RichText::new(label)
                            .font(ui_font(14.0))
                            .color(if active { BG() } else { TEXT() }),
                    )
                    .fill(if active { ACCENT() } else { PANEL_HI() })
                    .min_size(Vec2::new(btn_w, 24.0));
                    if tip(ui.add(b), help).clicked() {
                        self.sculpt_brush = brush;
                        if self.mode != EditMode::Sculpt {
                            self.mode = EditMode::Sculpt;
                            self.status = format!("mode: Sculpt ({label})");
                        }
                    }
                }
            });
            ui.add_space(2.0);
        }
        ui.add_space(4.0);
        ui.add(egui::Slider::new(&mut self.sculpt_radius, 12.0..=160.0).text("Radius").suffix(" px"));
        ui.add(egui::Slider::new(&mut self.sculpt_strength, 0.05..=1.0).text("Strength"));
        ui.add_space(2.0);
        ui.label(egui::RichText::new("Shift: Smooth | Ctrl: Carve | [ / ]: Radius").font(ui_font(14.0)).color(DIM()));
    }

    fn draw_object_controls(&mut self, ui: &mut egui::Ui) {
        let has_part = self.sel_face.map_or(false, |fi| fi < self.mesh.faces.len());
        let btn_w = ((ui.available_width() - 6.0) * 0.5).max(60.0);

        let pbtn = |ui: &mut egui::Ui, label: &str, help: &str, col: Color32| -> bool {
            let b = egui::Button::new(
                egui::RichText::new(label)
                    .font(ui_font(14.0))
                    .color(if has_part { col } else { DIM() }),
            )
            .fill(PANEL_HI())
            .min_size(Vec2::new(btn_w, 26.0));
            tip(ui.add_enabled(has_part, b), help).clicked()
        };
        let btn = |ui: &mut egui::Ui, label: &str, help: &str| -> bool {
            let b = egui::Button::new(egui::RichText::new(label).font(ui_font(14.0)).color(TEXT()))
                .fill(PANEL_HI())
                .min_size(Vec2::new(btn_w, 26.0));
            tip(ui.add(b), help).clicked()
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pbtn(ui, "Duplicate", "Duplicate the selected connected part", TEXT()) {
                if let Some(fi) = self.sel_face {
                    self.push_undo();
                    if let Some(new_seed) = self.mesh.duplicate_part(fi) {
                        self.sel_face = Some(new_seed);
                        self.status = "duplicated selected part".into();
                    }
                }
            }
            if pbtn(ui, "Delete Part", "Delete selected connected part (Del / X)", RED()) {
                if let Some(fi) = self.sel_face {
                    self.push_undo();
                    self.mesh.delete_part(fi);
                    self.clamp_selection();
                    self.status = "deleted selected part".into();
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Subdivide All", "Subdivide all faces into quads using shared edge midpoints") {
                self.push_undo();
                self.mesh.subdivide_all();
                self.clamp_selection();
                self.status = "subdivided all faces".into();
            }
            if btn(ui, "Mirror X", "Append a mirrored symmetry copy across X = 0") {
                self.push_undo();
                self.mesh.mirror_x_copy();
                self.status = "mirrored symmetry copy across X".into();
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Ground", "Shift mesh vertically so min Y = 0") {
                self.push_undo();
                self.mesh.ground();
                self.status = "grounded mesh to y = 0".into();
            }
            if btn(ui, "Center XZ", "Center mesh bounding box on X = 0, Z = 0") {
                self.push_undo();
                self.mesh.center_xz();
                self.status = "centered mesh on XZ".into();
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Flip Normals", "Reverse winding of every face") {
                self.push_undo();
                self.mesh.flip_normals();
                self.status = "flipped face normals".into();
            }
            if btn(ui, "Rotate Y 90", "Rotate mesh 90 degrees around Y axis") {
                self.push_undo();
                self.mesh.rotate_y_90();
                self.status = "rotated mesh 90 deg around Y".into();
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Auto Mirror X", "Cut negative X, mirror positive X, weld seam, enable Sym X") {
                self.push_undo();
                self.mesh.auto_mirror_x();
                self.sym_x = true;
                self.clamp_selection();
                self.status = "auto mirrored X (live Sym X ON)".into();
            }
            if btn(ui, "Smooth Mesh", "Apply one Laplacian smooth pass to the whole mesh") {
                self.push_undo();
                let all: Vec<usize> = (0..self.mesh.verts.len()).collect();
                self.mesh.smooth_verts(&all, 0.4);
                self.status = "smoothed mesh".into();
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Merge Doubles", "Weld vertices closer than 0.01") {
                self.push_undo();
                let n = self.mesh.merge_by_distance(0.01);
                self.clamp_selection();
                self.status = format!("merged {n} duplicate verts");
            }
            if btn(ui, "Recalc Normals", "Orient face normals outward from centroid") {
                self.push_undo();
                self.mesh.recalc_normals_outward();
                self.status = "recalculated outward normals".into();
            }
        });
    }

    fn camera_basis(&self) -> (Vec3, Vec3, Vec3, Vec3) {
        let cp = self.pitch.cos();
        let cam_pos =
            self.target + vec3(cp * self.yaw.sin(), self.pitch.sin(), cp * self.yaw.cos()) * self.dist;
        let forward = (self.target - cam_pos).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        (cam_pos, forward, right, up)
    }

    fn project(&self, p: Vec3, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<(Pos2, f32)> {
        let (cam_pos, forward, right, up) = *basis;
        let rel = p - cam_pos;
        let z = rel.dot(forward);
        if z <= 0.05 {
            return None;
        }
        let x = rel.dot(right);
        let y = rel.dot(up);
        let focal = rect.width().min(rect.height()) * 0.95;
        let c = rect.center();
        Some((Pos2::new(c.x + (x / z) * focal, c.y - (y / z) * focal), z))
    }

    fn gizmo_axes(&self) -> [(usize, Vec3, Color32, &'static str); 3] {
        [
            (0, Vec3::X, AXIS[0], "X"),
            (1, Vec3::Y, AXIS[1], "Y"),
            (2, Vec3::Z, AXIS[2], "Z"),
        ]
    }

    fn gizmo_length(&self) -> f32 {
        (self.dist * 0.22).clamp(0.45, 2.5)
    }

    fn hit_test_gizmo(
        &self,
        pos: Pos2,
        rect: Rect,
        basis: &(Vec3, Vec3, Vec3, Vec3),
    ) -> Option<(usize, Vec2, f32)> {
        let origin = self.selection_center()?;
        let len = self.gizmo_length();
        let (po, _) = self.project(origin, rect, basis)?;

        let mut best: Option<(usize, f32, Vec2, f32)> = None;
        for (axis, dir, _, _) in self.gizmo_axes() {
            if let Some((pe, _)) = self.project(origin + dir * len, rect, basis) {
                let d_seg = dist_to_segment(pos, po, pe);
                let d_tip = pos.distance(pe);
                let hit_d = d_seg.min(d_tip * 0.8);
                let screen_vec = pe - po;
                let screen_len = screen_vec.length();
                if screen_len > 4.0 && hit_d < 14.0 && best.map_or(true, |(_, bd, _, _)| hit_d < bd) {
                    best = Some((axis, hit_d, screen_vec / screen_len, len / screen_len));
                }
            }
        }
        best.map(|(axis, _, dir, wpp)| (axis, dir, wpp))
    }

    fn handle_viewport_input(&mut self, ui: &egui::Ui, rect: Rect, resp: &egui::Response) {
        let basis = self.camera_basis();
        let shift = ui.input(|i| i.modifiers.shift);
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let alt = ui.input(|i| i.modifiers.alt);
        self.last_hover_pos = resp.hover_pos();

        // Update hovered gizmo axis for visual feedback.
        if !matches!(self.mode, EditMode::Sculpt | EditMode::Paint) && self.gizmo_drag.is_none() {
            self.hovered_gizmo_axis = resp
                .hover_pos()
                .and_then(|hp| self.hit_test_gizmo(hp, rect, &basis).map(|(a, _, _)| a));
        } else {
            self.hovered_gizmo_axis = None;
        }

        // Orbit / Pan with RMB or MMB.
        let sens = self.sensitivity.clamp(0.1, 4.0);
        let orbit_or_pan = resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle);
        if orbit_or_pan {
            let d = resp.drag_delta();
            if shift {
                let (_, _, right, up) = basis;
                let pan_scale = self.dist * 0.002 * sens;
                self.target += (-right * d.x + up * d.y) * pan_scale;
            } else {
                self.yaw -= d.x * 0.01 * sens;
                self.pitch = (self.pitch + d.y * 0.01 * sens).clamp(-1.45, 1.45);
            }
        }

        // Scroll zoom (Shift+Scroll pans vertically; Linux/Wayland converts Shift+wheel to X).
        if resp.hovered() {
            let (sy, sx) = ui.input(|i| (i.smooth_scroll_delta.y, i.smooth_scroll_delta.x));
            let scroll = if sy.abs() > 0.01 { sy } else { sx };
            if scroll.abs() > 0.01 {
                if shift {
                    self.target.y += scroll * self.dist * 0.0025;
                } else {
                    self.dist = (self.dist * (1.0 - scroll * 0.0025)).clamp(0.8, 24.0);
                }
            }
        }

        // The click that confirmed a bevel must not also pick or box-select.
        if self.swallow_click {
            if ui.input(|i| i.pointer.primary_down() || i.pointer.primary_released()) {
                return;
            }
            self.swallow_click = false;
        }

        // Interactive bevel: mouse sets the width, LMB confirms, RMB cancels.
        if self.bevel.is_some() {
            if let Some(hp) = resp.hover_pos() {
                let center = self.bevel_center_screen(rect, &basis);
                self.update_bevel_drag(hp, center, shift, ctrl);
            }
            let (primary, secondary) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed()));
            if primary && resp.hovered() {
                self.confirm_bevel();
                self.swallow_click = true;
            } else if secondary {
                self.cancel_bevel();
            }
            ui.ctx().request_repaint();
            return;
        }

        if self.knife.is_some() {
            self.knife_input(ui, rect, resp, &basis);
            return;
        }

        // L: select everything linked to the element under the cursor (Shift adds).
        if matches!(self.mode, EditMode::Face | EditMode::Vertex)
            && resp.hovered()
            && !ctrl
            && !alt
            && !ui.ctx().wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::L))
        {
            if let Some(hp) = resp.hover_pos() {
                self.select_linked_at(hp, rect, &basis, shift);
            }
        }

        if self.mode == EditMode::Paint {
            self.handle_paint_input(ui, rect, resp, &basis);
            return;
        }

        // Sculpt mode LMB stroke handling.
        if self.mode == EditMode::Sculpt {
            if resp.drag_started_by(PointerButton::Primary) {
                if let Some(press_pos) = ui.input(|i| i.pointer.press_origin()) {
                    self.push_undo();
                    let brush = if shift { SculptBrush::Smooth } else { self.sculpt_brush };
                    let grab_verts = if brush == SculptBrush::Grab {
                        let r = self.sculpt_radius.max(8.0);
                        let focal = rect.width().min(rect.height()) * 0.95;
                        self.mesh
                            .verts
                            .iter()
                            .enumerate()
                            .filter_map(|(vi, &v)| {
                                let (sp, z) = self.project(v, rect, &basis)?;
                                let d = sp.distance(press_pos);
                                if d <= r {
                                    let w = 0.5 * (1.0 + (PI * (d / r)).cos());
                                    let wpp = z / focal.max(1.0);
                                    Some((vi, v, w, wpp))
                                } else {
                                    None
                                }
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    self.sculpt_stroke = Some(SculptStroke {
                        brush,
                        invert: ctrl,
                        start_screen: press_pos,
                        grab_verts,
                    });
                    if brush != SculptBrush::Grab {
                        self.apply_sculpt_step(press_pos, rect, &basis);
                    }
                }
            }
            if self.sculpt_stroke.is_some() {
                if resp.dragged_by(PointerButton::Primary) {
                    if let Some(cur_pos) = resp.interact_pointer_pos() {
                        self.apply_sculpt_step(cur_pos, rect, &basis);
                        ui.ctx().request_repaint();
                    }
                } else {
                    self.sculpt_stroke = None;
                }
            }
            return;
        }

        // Start gizmo drag or Blender-style selection drag on LMB.
        if resp.drag_started_by(PointerButton::Primary) {
            if let Some(press_pos) = ui.input(|i| i.pointer.press_origin()) {
                if let Some((axis, axis_screen_dir, world_per_px)) =
                    self.hit_test_gizmo(press_pos, rect, &basis)
                {
                    let vert_indices = self.selection_verts();
                    if !vert_indices.is_empty() {
                        let start_center = self.selection_center().unwrap_or(Vec3::ZERO);
                        self.push_undo();
                        let sel_set: HashSet<usize> = vert_indices.iter().copied().collect();
                        self.gizmo_mirror_pairs.clear();
                        for (enabled, m_axis) in [(self.sym_x, 0usize), (self.sym_y, 1), (self.sym_z, 2)] {
                            if enabled {
                                for &vi in &vert_indices {
                                    if let Some(partner) = self.mesh.find_mirror_partner(self.mesh.verts[vi], m_axis, 0.08) {
                                        if partner != vi && !sel_set.contains(&partner) {
                                            self.gizmo_mirror_pairs.push((vi, partner, m_axis));
                                        }
                                    }
                                }
                            }
                        }
                        self.gizmo_start_verts = vert_indices
                            .into_iter()
                            .map(|vi| (vi, self.mesh.verts[vi]))
                            .collect();
                        self.gizmo_drag = Some(GizmoDrag {
                            axis,
                            start_screen: press_pos,
                            axis_screen_dir,
                            world_per_px,
                            start_center,
                        });
                    }
                } else if matches!(self.mode, EditMode::Face | EditMode::Vertex) && !alt {
                    if self.select_tool == SelectTool::Paint {
                        self.select_drag = Some(SelectDrag::Paint { sub: ctrl });
                    } else {
                        self.select_drag = Some(SelectDrag::Box {
                            start: press_pos,
                            cur: press_pos,
                            add: shift,
                            sub: ctrl,
                        });
                    }
                }
            }
        }

        // Active selection drag (Blender Box select default or Paint select via C).
        if let Some(drag) = self.select_drag.take() {
            if resp.dragged_by(PointerButton::Primary) {
                match drag {
                    SelectDrag::Paint { sub } => {
                        if let Some(cur_pos) = resp.interact_pointer_pos() {
                            match self.mode {
                                EditMode::Face => {
                                    if let Some(fi) = self.find_picked_face(cur_pos, rect, &basis) {
                                        if sub {
                                            self.sel_faces.remove(&fi);
                                        } else {
                                            self.sel_all = false;
                                            self.sel_faces.insert(fi);
                                        }
                                        self.sel_face = self.sel_faces.iter().next_back().copied();
                                        self.status = format!("selected {} face(s)", self.sel_faces.len());
                                    }
                                }
                                EditMode::Vertex => {
                                    if let Some(vi) = self.find_picked_vertex(cur_pos, rect, &basis) {
                                        if sub {
                                            self.sel_verts.remove(&vi);
                                        } else {
                                            self.sel_all = false;
                                            self.sel_verts.insert(vi);
                                        }
                                        self.sel_vert = self.sel_verts.iter().next_back().copied();
                                        self.status = format!("selected {} vert(s)", self.sel_verts.len());
                                    }
                                }
                                _ => {}
                            }
                        }
                        self.select_drag = Some(SelectDrag::Paint { sub });
                    }
                    SelectDrag::Box { start, cur, add, sub } => {
                        let new_cur = resp.interact_pointer_pos().unwrap_or(cur);
                        self.select_drag = Some(SelectDrag::Box { start, cur: new_cur, add, sub });
                    }
                }
            } else if let SelectDrag::Box { start, cur, add, sub } = drag {
                let box_rect = Rect::from_two_pos(start, cur);
                if box_rect.width() > 3.0 || box_rect.height() > 3.0 {
                    let cam_pos = basis.0;
                    match self.mode {
                        EditMode::Face => {
                            if !add && !sub {
                                self.sel_all = false;
                                self.sel_faces.clear();
                            } else if self.sel_all && sub {
                                self.sel_faces = (0..self.mesh.faces.len()).collect();
                                self.sel_all = false;
                            }
                            for (fi, f) in self.mesh.faces.iter().enumerate() {
                                if f.len() < 3 {
                                    continue;
                                }
                                let n = self.mesh.face_normal(fi);
                                let center = self.mesh.face_center(fi);
                                if !self.wireframe && !self.xray && n.dot(cam_pos - center) <= 0.0 {
                                    continue;
                                }
                                let hit = self
                                    .project(center, rect, &basis)
                                    .is_some_and(|(sp, _)| box_rect.contains(sp))
                                    || f.iter().any(|&vi| {
                                        self.project(self.mesh.verts[vi], rect, &basis)
                                            .is_some_and(|(sp, _)| box_rect.contains(sp))
                                    });
                                if hit {
                                    if sub {
                                        self.sel_faces.remove(&fi);
                                    } else {
                                        self.sel_faces.insert(fi);
                                    }
                                }
                            }
                            self.sel_face = self.sel_faces.iter().next_back().copied();
                            self.status = format!("selected {} face(s)", self.sel_faces.len());
                        }
                        EditMode::Vertex => {
                            if !add && !sub {
                                self.sel_all = false;
                                self.sel_verts.clear();
                            } else if self.sel_all && sub {
                                self.sel_verts = (0..self.mesh.verts.len()).collect();
                                self.sel_all = false;
                            }
                            for (vi, &v) in self.mesh.verts.iter().enumerate() {
                                if self.project(v, rect, &basis).is_some_and(|(sp, _)| box_rect.contains(sp)) {
                                    if sub {
                                        self.sel_verts.remove(&vi);
                                    } else {
                                        self.sel_verts.insert(vi);
                                    }
                                }
                            }
                            self.sel_vert = self.sel_verts.iter().next_back().copied();
                            self.status = format!("selected {} vert(s)", self.sel_verts.len());
                        }
                        _ => {}
                    }
                }
            }
        }

        // Active gizmo drag update.
        if let Some(drag) = self.gizmo_drag {
            if resp.dragged_by(PointerButton::Primary) {
                if let Some(cur_pos) = resp.interact_pointer_pos() {
                    let delta_screen = cur_pos - drag.start_screen;
                    let raw = delta_screen.dot(drag.axis_screen_dir) * drag.world_per_px;
                    let start_axis = match drag.axis {
                        0 => drag.start_center.x,
                        1 => drag.start_center.y,
                        _ => drag.start_center.z,
                    };
                    let amount = if self.snap || ctrl {
                        ((start_axis + raw) / SNAP_STEP).round() * SNAP_STEP - start_axis
                    } else {
                        raw
                    };
                    let axis_vec = match drag.axis {
                        0 => Vec3::X,
                        1 => Vec3::Y,
                        _ => Vec3::Z,
                    };
                    for &(vi, start_p) in &self.gizmo_start_verts {
                        if vi < self.mesh.verts.len() {
                            self.mesh.verts[vi] = start_p + axis_vec * amount;
                        }
                    }
                    for &(src, dst, m_axis) in &self.gizmo_mirror_pairs {
                        if src < self.mesh.verts.len() && dst < self.mesh.verts.len() {
                            self.mesh.verts[dst] = mirror_vec(self.mesh.verts[src], m_axis);
                        }
                    }
                    let axis_name = match drag.axis {
                        0 => "X",
                        1 => "Y",
                        _ => "Z",
                    };
                    let snap_tag = if self.snap || ctrl { " [snap]" } else { "" };
                    self.status = format!("moved along {axis_name}: {amount:+.2}{snap_tag}");
                }
            } else {
                self.gizmo_drag = None;
                self.gizmo_start_verts.clear();
            }
        }

        // LMB click picks face / vertex / connected part.
        if resp.clicked_by(PointerButton::Primary) {
            if let Some(click_pos) = resp.interact_pointer_pos() {
                // Ignore click right on gizmo arrow center.
                if self.hit_test_gizmo(click_pos, rect, &basis).is_none() {
                    if alt && matches!(self.mode, EditMode::Face | EditMode::Vertex) {
                        self.pick_loop(click_pos, rect, &basis, shift);
                        return;
                    }
                    match self.mode {
                        EditMode::Face => self.pick_face(click_pos, rect, &basis, shift || ctrl),
                        EditMode::Vertex => self.pick_vertex(click_pos, rect, &basis, shift || ctrl),
                        EditMode::Object => self.pick_part(click_pos, rect, &basis),
                        EditMode::Sculpt | EditMode::Paint => {}
                    }
                }
            }
        }
    }

    fn find_picked_face(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<usize> {
        let cam_pos = basis.0;
        let mut best_hit: Option<(usize, f32)> = None;
        let mut best_center: Option<(usize, f32)> = None;

        for (fi, f) in self.mesh.faces.iter().enumerate() {
            if f.len() < 3 {
                continue;
            }
            let n = self.mesh.face_normal(fi);
            let center = self.mesh.face_center(fi);
            if n.dot(cam_pos - center) <= 0.0 {
                continue;
            }

            let mut pts = Vec::with_capacity(f.len());
            let mut z_sum = 0.0;
            let mut visible = true;
            for &vi in f {
                if let Some((sp, z)) = self.project(self.mesh.verts[vi], rect, basis) {
                    pts.push(sp);
                    z_sum += z;
                } else {
                    visible = false;
                    break;
                }
            }
            if !visible {
                continue;
            }
            let z_avg = z_sum / (pts.len() as f32);
            if point_in_poly(pos, &pts) && best_hit.map_or(true, |(_, bz)| z_avg < bz) {
                best_hit = Some((fi, z_avg));
            }
            if let Some((sc, _)) = self.project(center, rect, basis) {
                let d = sc.distance(pos);
                if d < 28.0 && best_center.map_or(true, |(_, bd)| d < bd) {
                    best_center = Some((fi, d));
                }
            }
        }
        best_hit.or(best_center).map(|(fi, _)| fi)
    }

    fn apply_sculpt_step(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) {
        let Some(stroke) = self.sculpt_stroke.as_ref() else { return };
        let brush = stroke.brush;
        let invert = stroke.invert;
        let start_screen = stroke.start_screen;
        let r = self.sculpt_radius.max(8.0);
        let strength = self.sculpt_strength.clamp(0.05, 1.0);
        let sign = if invert { -1.0_f32 } else { 1.0_f32 };
        let mut modified: Vec<(usize, Vec3)> = Vec::new();
        let mut touched_set: HashSet<usize> = HashSet::new();

        match brush {
            SculptBrush::Grab => {
                let (_, _, right, up) = *basis;
                let ds = pos - start_screen;
                for &(vi, start_p, w, wpp) in &stroke.grab_verts {
                    if vi < self.mesh.verts.len() {
                        let old = self.mesh.verts[vi];
                        let offset = (right * ds.x - up * ds.y) * (wpp * w * (0.6 + strength * 0.6));
                        self.mesh.verts[vi] = start_p + offset;
                        modified.push((vi, old));
                        touched_set.insert(vi);
                    }
                }
            }
            SculptBrush::Smooth => {
                let mut inside = Vec::new();
                for (vi, &v) in self.mesh.verts.iter().enumerate() {
                    if let Some((sp, _)) = self.project(v, rect, basis) {
                        if sp.distance(pos) <= r {
                            inside.push(vi);
                            modified.push((vi, v));
                            touched_set.insert(vi);
                        }
                    }
                }
                if !inside.is_empty() {
                    self.mesh.smooth_verts(&inside, (strength * 0.5).clamp(0.02, 0.5));
                }
            }
            SculptBrush::Draw | SculptBrush::Inflate | SculptBrush::Flatten | SculptBrush::Pinch => {
                let vnorms = self.mesh.vertex_normals();
                let mut hits: Vec<(usize, f32)> = Vec::new();
                let mut avg_p = Vec3::ZERO;
                let mut avg_n = Vec3::ZERO;
                let mut w_sum = 0.0_f32;
                for (vi, &v) in self.mesh.verts.iter().enumerate() {
                    if let Some((sp, _)) = self.project(v, rect, basis) {
                        let d = sp.distance(pos);
                        if d <= r {
                            let w = 0.5 * (1.0 + (PI * (d / r)).cos());
                            hits.push((vi, w));
                            avg_p += v * w;
                            avg_n += vnorms[vi] * w;
                            w_sum += w;
                        }
                    }
                }
                if w_sum > 1e-4 {
                    avg_p /= w_sum;
                    avg_n = avg_n.normalize_or(Vec3::Y);
                    let step = self.dist * 0.025 * strength;
                    for (vi, w) in hits {
                        let old = self.mesh.verts[vi];
                        let next = match brush {
                            SculptBrush::Draw => old + avg_n * (step * w * sign),
                            SculptBrush::Inflate => old + vnorms[vi] * (step * w * sign),
                            SculptBrush::Flatten => {
                                let plane_d = (old - avg_p).dot(avg_n);
                                old - avg_n * (plane_d * (strength * 0.35 * w))
                            }
                            SculptBrush::Pinch => {
                                let dir = avg_p - old;
                                old + dir * (strength * 0.2 * w * sign)
                            }
                            _ => old,
                        };
                        self.mesh.verts[vi] = next;
                        modified.push((vi, old));
                        touched_set.insert(vi);
                    }
                }
            }
        }

        // Apply live symmetry across enabled axes.
        for (enabled, m_axis) in [(self.sym_x, 0usize), (self.sym_y, 1), (self.sym_z, 2)] {
            if enabled {
                for &(vi, old_pos) in &modified {
                    if let Some(partner) = self.mesh.find_mirror_partner(old_pos, m_axis, 0.08) {
                        if partner != vi && !touched_set.contains(&partner) {
                            self.mesh.verts[partner] = mirror_vec(self.mesh.verts[vi], m_axis);
                        }
                    }
                }
            }
        }
    }

    fn find_picked_vertex(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (vi, &v) in self.mesh.verts.iter().enumerate() {
            if let Some((sp, _)) = self.project(v, rect, basis) {
                let d = sp.distance(pos);
                if d < 18.0 && best.map_or(true, |(_, bd)| d < bd) {
                    best = Some((vi, d));
                }
            }
        }
        best.map(|(vi, _)| vi)
    }

    fn pick_face(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), toggle_add: bool) {
        if let Some(fi) = self.find_picked_face(pos, rect, basis) {
            if toggle_add {
                if self.sel_all {
                    self.sel_faces = (0..self.mesh.faces.len()).collect();
                    self.sel_all = false;
                }
                if !self.sel_faces.remove(&fi) {
                    self.sel_faces.insert(fi);
                }
                self.sel_face = self.sel_faces.iter().next_back().copied();
                self.status = format!("selected {} face(s)", self.sel_faces.len());
            } else {
                self.sel_all = false;
                self.sel_faces.clear();
                self.sel_faces.insert(fi);
                self.sel_face = Some(fi);
                self.status = format!("selected face #{fi}");
            }
        } else if !toggle_add {
            self.clear_selection();
        }
    }

    fn pick_part(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) {
        if let Some(fi) = self.find_picked_face(pos, rect, basis) {
            self.sel_all = false;
            self.sel_faces.clear();
            self.sel_faces.insert(fi);
            self.sel_face = Some(fi);
            let count = self.mesh.connected_faces(fi).len();
            self.status = format!("selected part ({count} faces)");
        } else {
            self.clear_selection();
        }
    }

    fn pick_vertex(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), toggle_add: bool) {
        if let Some(vi) = self.find_picked_vertex(pos, rect, basis) {
            if toggle_add {
                if self.sel_all {
                    self.sel_verts = (0..self.mesh.verts.len()).collect();
                    self.sel_all = false;
                }
                if !self.sel_verts.remove(&vi) {
                    self.sel_verts.insert(vi);
                }
                self.sel_vert = self.sel_verts.iter().next_back().copied();
                self.status = format!("selected {} vert(s)", self.sel_verts.len());
            } else {
                self.sel_all = false;
                self.sel_verts.clear();
                self.sel_verts.insert(vi);
                self.sel_vert = Some(vi);
                self.status = format!("selected vertex #{vi}");
            }
        } else if !toggle_add {
            self.clear_selection();
        }
    }

    fn draw_viewport(&mut self, ui: &egui::Ui, rect: Rect, pixel_size: f32) {
        let painter = ui.painter().with_clip_rect(rect);
        let basis = self.camera_basis();

        let px = pixel_size.max(1.0);
        let rw = (rect.width() / px).round().clamp(64.0, 960.0) as usize;
        let rh = (rect.height() / px).round().clamp(48.0, 540.0) as usize;
        let scale_x = rw as f32 / rect.width().max(1.0);
        let scale_y = rh as f32 / rect.height().max(1.0);
        let to_buf = |sp: Pos2, z: f32| -> (f32, f32, f32) {
            ((sp.x - rect.min.x) * scale_x, (sp.y - rect.min.y) * scale_y, z)
        };

        let mut buf = SoftBuf::new(rw, rh, BG());

        // Ground grid.
        let grid_col = with_alpha(DIM(), 95);
        let grid_half = 4;
        for i in -grid_half..=grid_half {
            let k = i as f32 * 0.5;
            let a = vec3(k, 0.0, -grid_half as f32 * 0.5);
            let b = vec3(k, 0.0, grid_half as f32 * 0.5);
            if let (Some((pa, za)), Some((pb, zb))) =
                (self.project(a, rect, &basis), self.project(b, rect, &basis))
            {
                let ba = to_buf(pa, za);
                let bb = to_buf(pb, zb);
                if let Some((ca, cb)) = clip_line_2d((ba.0, ba.1), (bb.0, bb.1), rw as f32 - 1.0, rh as f32 - 1.0) {
                    buf.line_blend(ca.0.round() as i32, ca.1.round() as i32, cb.0.round() as i32, cb.1.round() as i32, grid_col);
                }
            }
            let c = vec3(-grid_half as f32 * 0.5, 0.0, k);
            let d = vec3(grid_half as f32 * 0.5, 0.0, k);
            if let (Some((pc, zc)), Some((pd, zd))) =
                (self.project(c, rect, &basis), self.project(d, rect, &basis))
            {
                let bc = to_buf(pc, zc);
                let bd = to_buf(pd, zd);
                if let Some((ca, cb)) = clip_line_2d((bc.0, bc.1), (bd.0, bd.1), rw as f32 - 1.0, rh as f32 - 1.0) {
                    buf.line_blend(ca.0.round() as i32, ca.1.round() as i32, cb.0.round() as i32, cb.1.round() as i32, grid_col);
                }
            }
        }

        // World origin RGB axes.
        let axis_len = 1.2_f32;
        for (dir, col) in [
            (vec3(axis_len, 0.0, 0.0), with_alpha(AXIS[0], 175)),
            (vec3(0.0, axis_len, 0.0), with_alpha(AXIS[1], 175)),
            (vec3(0.0, 0.0, axis_len), with_alpha(AXIS[2], 175)),
        ] {
            if let (Some((po, zo)), Some((pe, ze))) =
                (self.project(Vec3::ZERO, rect, &basis), self.project(dir, rect, &basis))
            {
                let bo = to_buf(po, zo);
                let be = to_buf(pe, ze);
                if let Some((ca, cb)) = clip_line_2d((bo.0, bo.1), (be.0, be.1), rw as f32 - 1.0, rh as f32 - 1.0) {
                    buf.line_blend(ca.0.round() as i32, ca.1.round() as i32, cb.0.round() as i32, cb.1.round() as i32, col);
                }
            }
        }

        // Highlighted connected part faces in Object/Part mode.
        let part_set: HashSet<usize> = if self.mode == EditMode::Object {
            self.sel_face
                .filter(|&fi| fi < self.mesh.faces.len())
                .map(|fi| self.mesh.connected_faces(fi).into_iter().collect())
                .unwrap_or_default()
        } else {
            HashSet::new()
        };

        // Rasterize Z-buffered shaded faces and 1px Bresenham edges.
        let cam_pos = basis.0;
        let light_dir = vec3(0.55, 0.85, 0.6).normalize();
        let base_col = SOFT();
        let edge_col = BORDER();

        for (fi, f) in self.mesh.faces.iter().enumerate() {
            if f.len() < 3 {
                continue;
            }
            let n = self.mesh.face_normal(fi);
            let center = self.mesh.face_center(fi);
            if !self.wireframe && n.dot(cam_pos - center) <= 0.0 {
                continue;
            }
            let mut pts = Vec::with_capacity(f.len());
            let mut ok = true;
            for &vi in f {
                if let Some((sp, z)) = self.project(self.mesh.verts[vi], rect, &basis) {
                    pts.push(to_buf(sp, z));
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }

            let selected = self.sel_all
                || (self.mode == EditMode::Face && (self.sel_faces.contains(&fi) || self.sel_face == Some(fi)))
                || (self.mode == EditMode::Object && part_set.contains(&fi));

            if self.wireframe {
                let col = if selected { ACCENT() } else { TEXT() };
                let count = pts.len();
                for i in 0..count {
                    let a = pts[i];
                    let b = pts[(i + 1) % count];
                    if let Some((ca, cb)) = clip_line_depth(a, b, rw as f32 - 1.0, rh as f32 - 1.0) {
                        buf.line_depth(ca, cb, 0.002, col);
                    }
                }
            } else {
                let shade = 0.35 + 0.65 * n.dot(light_dir).max(0.0);
                let fill = if selected {
                    scale_color(ACCENT(), shade.max(0.55))
                } else {
                    scale_color(base_col, shade)
                };
                let tint = if selected { Some((ACCENT(), 0.5_f32)) } else { None };
                if !self.draw_painted_face(&mut buf, fi, &pts, shade, tint) {
                    for i in 1..(pts.len() - 1) {
                        buf.fill_triangle(pts[0], pts[i], pts[i + 1], fill);
                    }
                }
                let paint_sel = self.mode == EditMode::Paint && self.sel_faces.contains(&fi);
                let e_col = if selected || paint_sel { ACCENT() } else { edge_col };
                let e_bias = if selected || paint_sel { 0.01 } else { 0.004 };
                let count = pts.len();
                for i in 0..count {
                    let a = pts[i];
                    let b = pts[(i + 1) % count];
                    if let Some((ca, cb)) = clip_line_depth(a, b, rw as f32 - 1.0, rh as f32 - 1.0) {
                        buf.line_depth(ca, cb, e_bias, e_col);
                    }
                }
            }
        }

        // Pixelated vertex dots in Vertex mode (stamped directly into SoftBuf).
        if self.mode == EditMode::Vertex {
            let border = BORDER();
            for (vi, &v) in self.mesh.verts.iter().enumerate() {
                if let Some((sp, z)) = self.project(v, rect, &basis) {
                    let (bx, by, bz) = to_buf(sp, z);
                    let selected = self.sel_all || self.sel_verts.contains(&vi) || self.sel_vert == Some(vi);
                    let half = if selected { 2 } else { 1 };
                    let fill = if selected { CYAN() } else { TEXT() };
                    buf.draw_pixel_dot(bx.round() as i32, by.round() as i32, bz, half, fill, border);
                }
            }
        }

        // Upload low-res buffer with nearest-neighbor sampling and paint across viewport rect.
        let img = buf.into_color_image();
        let ctx = ui.ctx();
        let tex_id = match &mut self.tex {
            Some(tex) => {
                tex.set(img, egui::TextureOptions::NEAREST);
                tex.id()
            }
            None => {
                let tex = ctx.load_texture("modeler_vp", img, egui::TextureOptions::NEAREST);
                let id = tex.id();
                self.tex = Some(tex);
                id
            }
        };
        painter.image(
            tex_id,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);

        // Marquee box selection overlay (Blender Box select).
        if let Some(SelectDrag::Box { start, cur, add, sub }) = self.select_drag {
            let box_rect = Rect::from_two_pos(start, cur);
            let stroke_w = if pico() { 2.0_f32 } else { 1.0_f32 };
            let col = if sub { RED() } else if add { GREEN() } else { ACCENT() };
            painter.rect_filled(box_rect, CornerRadius::ZERO, with_alpha(col, 40));
            painter.rect_stroke(box_rect, CornerRadius::ZERO, Stroke::new(stroke_w, col), StrokeKind::Inside);
        }

        self.draw_knife_overlay(&painter, rect, &basis);

        // Live sculpt / paint-select brush ring.
        if let Some(hp) = self.last_hover_pos {
            if self.mode == EditMode::Sculpt {
                let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.ctrl || i.modifiers.command));
                let col = if shift { CYAN() } else if ctrl { RED() } else { ACCENT() };
                painter.circle_stroke(hp, self.sculpt_radius, Stroke::new(1.5_f32, with_alpha(col, 210)));
                painter.circle_filled(hp, 2.0_f32, col);
            } else if self.mode == EditMode::Paint {
                self.draw_paint_overlay(ui, &painter, rect, &basis);
            } else if self.select_tool == SelectTool::Paint && matches!(self.mode, EditMode::Face | EditMode::Vertex) {
                painter.circle_stroke(hp, 14.0_f32, Stroke::new(1.0_f32, with_alpha(ACCENT(), 190)));
            }
        }

        if self.bevel.is_some() {
            if let Some(hp) = self.last_hover_pos {
                let center = self.bevel_center_screen(rect, &basis);
                painter.extend(Shape::dashed_line(&[center, hp], Stroke::new(1.5_f32, with_alpha(ACCENT(), 200)), 6.0, 4.0));
                painter.circle_filled(center, 3.0_f32, ACCENT());
                painter.text(
                    hp + Vec2::new(14.0, -14.0),
                    Align2::LEFT_BOTTOM,
                    format!("Bevel {:.3}  depth {:.1}", self.bevel_width, self.bevel_depth),
                    mono_font(14.0),
                    ACCENT(),
                );
            }
        }

        // Draw 3D axis move gizmo at selection center.
        if let Some(origin) = self.selection_center().filter(|_| self.knife.is_none()) {
            if let Some((po, _)) = self.project(origin, rect, &basis) {
                let len = self.gizmo_length();
                let active_axis = self.gizmo_drag.map(|d| d.axis).or(self.hovered_gizmo_axis);
                for (axis, dir, col, label) in self.gizmo_axes() {
                    if let Some((pe, _)) = self.project(origin + dir * len, rect, &basis) {
                        let is_hot = active_axis == Some(axis);
                        let draw_col = if is_hot { Color32::WHITE } else { col };
                        let width = if is_hot { 3.5_f32 } else { 2.5_f32 };
                        painter.line_segment([po, pe], Stroke::new(width, draw_col));

                        let sdir = pe - po;
                        let slen = sdir.length();
                        if slen > 4.0 {
                            let u = sdir / slen;
                            let perp = Vec2::new(-u.y, u.x);
                            let tip_base = pe - u * 10.0;
                            let head = vec![pe, tip_base + perp * 4.5, tip_base - perp * 4.5];
                            painter.add(Shape::convex_polygon(head, draw_col, Stroke::NONE));
                            painter.text(
                                pe + u * 12.0,
                                Align2::CENTER_CENTER,
                                label,
                                ui_font(14.0),
                                draw_col,
                            );
                        }
                    }
                }
                painter.circle_filled(po, 3.5_f32, Color32::WHITE);
                painter.circle_stroke(po, 3.5_f32, Stroke::new(1.0_f32, BORDER()));
            }
        }
    }
}

/// Fraction of the depth subtracted from edge lines so they win against the coplanar faces they border.
const EDGE_DEPTH_BIAS: f32 = 0.008;

struct SoftBuf {
    w: usize,
    h: usize,
    pixels: Vec<Color32>,
    depth: Vec<f32>,
}

impl SoftBuf {
    fn new(w: usize, h: usize, clear: Color32) -> Self {
        let n = w * h;
        Self {
            w,
            h,
            pixels: vec![clear; n],
            depth: vec![f32::INFINITY; n],
        }
    }

    #[inline]
    fn blend_pixel(&mut self, x: i32, y: i32, col: Color32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let idx = y as usize * self.w + x as usize;
            let dst = self.pixels[idx];
            let a = col.a() as u32;
            let inv = 255 - a;
            let r = ((col.r() as u32 * a + dst.r() as u32 * inv) / 255) as u8;
            let g = ((col.g() as u32 * a + dst.g() as u32 * inv) / 255) as u8;
            let b = ((col.b() as u32 * a + dst.b() as u32 * inv) / 255) as u8;
            self.pixels[idx] = Color32::from_rgb(r, g, b);
        }
    }

    #[inline]
    fn set_pixel_depth(&mut self, x: i32, y: i32, z: f32, col: Color32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let idx = y as usize * self.w + x as usize;
            if z < self.depth[idx] {
                self.depth[idx] = z;
                self.pixels[idx] = col;
            }
        }
    }

    /// 1px Bresenham line blended over the buffer (for ground grid and axes).
    fn line_blend(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: Color32) {
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.blend_pixel(x, y, col);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = err * 2;
            if e2 >= dy {
                if x == x1 {
                    break;
                }
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                if y == y1 {
                    break;
                }
                err += dx;
                y += sy;
            }
        }
    }

    /// 1px Bresenham line with Z-buffer test. The bias is `bias` plus a share of the depth itself:
    /// Bresenham lands up to a pixel away from the exact edge, and the face plane's depth changes by
    /// a depth-proportional amount per pixel, so a fixed bias lets neighbouring coplanar faces
    /// overwrite parts of the line (broken dashes).
    fn line_depth(&mut self, a: (f32, f32, f32), b: (f32, f32, f32), bias: f32, col: Color32) {
        let x0 = a.0.round() as i32;
        let y0 = a.1.round() as i32;
        let x1 = b.0.round() as i32;
        let y1 = b.1.round() as i32;
        let steps = (x1 - x0).abs().max((y1 - y0).abs());
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut step = 0i32;
        loop {
            let t = if steps > 0 { step as f32 / steps as f32 } else { 0.0 };
            let z = a.2 + (b.2 - a.2) * t;
            let z = z - bias - z * EDGE_DEPTH_BIAS;
            self.set_pixel_depth(x, y, z, col);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = err * 2;
            if e2 >= dy {
                if x == x1 {
                    break;
                }
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                if y == y1 {
                    break;
                }
                err += dx;
                y += sy;
            }
            step += 1;
        }
    }

    /// Z-buffered flat-shaded triangle using perspective-correct 1/z interpolation.
    fn fill_triangle(&mut self, v0: (f32, f32, f32), v1: (f32, f32, f32), v2: (f32, f32, f32), col: Color32) {
        let min_x = v0.0.min(v1.0).min(v2.0).floor().max(0.0) as i32;
        let max_x = v0.0.max(v1.0).max(v2.0).ceil().min(self.w.saturating_sub(1) as f32) as i32;
        let min_y = v0.1.min(v1.1).min(v2.1).floor().max(0.0) as i32;
        let max_y = v0.1.max(v1.1).max(v2.1).ceil().min(self.h.saturating_sub(1) as f32) as i32;
        if min_x > max_x || min_y > max_y {
            return;
        }

        let area = (v1.0 - v0.0) * (v2.1 - v0.1) - (v2.0 - v0.0) * (v1.1 - v0.1);
        if area.abs() < 1e-4 {
            return;
        }
        let inv_area = 1.0 / area;

        let iz0 = 1.0 / v0.2.max(0.05);
        let iz1 = 1.0 / v1.2.max(0.05);
        let iz2 = 1.0 / v2.2.max(0.05);

        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let w0 = ((v1.0 - px) * (v2.1 - py) - (v2.0 - px) * (v1.1 - py)) * inv_area;
                let w1 = ((v2.0 - px) * (v0.1 - py) - (v0.0 - px) * (v2.1 - py)) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                    let iz = w0 * iz0 + w1 * iz1 + w2 * iz2;
                    if iz > 0.0 {
                        let z = 1.0 / iz;
                        self.set_pixel_depth(x, y, z, col);
                    }
                }
            }
        }
    }

    /// Stamps a crisp square pixel block with a 1-texel border and depth bias.
    fn draw_pixel_dot(&mut self, cx: i32, cy: i32, z: f32, half: i32, fill: Color32, border: Color32) {
        let zb = z - 0.03;
        for dy in -half..=half {
            for dx in -half..=half {
                let is_border = dx == -half || dx == half || dy == -half || dy == half;
                let col = if is_border { border } else { fill };
                self.set_pixel_depth(cx + dx, cy + dy, zb, col);
            }
        }
    }

    fn into_color_image(self) -> egui::ColorImage {
        egui::ColorImage {
            size: [self.w, self.h],
            pixels: self.pixels,
        }
    }
}

/// Liang-Barsky 2D line clip to `[0, max_x] x [0, max_y]`.
fn clip_line_2d(a: (f32, f32), b: (f32, f32), max_x: f32, max_y: f32) -> Option<((f32, f32), (f32, f32))> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;

    for (p, q) in [(-dx, a.0), (dx, max_x - a.0), (-dy, a.1), (dy, max_y - a.1)] {
        if p.abs() < 1e-6 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }

    Some(((a.0 + dx * t0, a.1 + dy * t0), (a.0 + dx * t1, a.1 + dy * t1)))
}

/// Liang-Barsky 2D line clip preserving interpolated depth `z`.
fn clip_line_depth(
    a: (f32, f32, f32),
    b: (f32, f32, f32),
    max_x: f32,
    max_y: f32,
) -> Option<((f32, f32, f32), (f32, f32, f32))> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let dz = b.2 - a.2;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;

    for (p, q) in [(-dx, a.0), (dx, max_x - a.0), (-dy, a.1), (dy, max_y - a.1)] {
        if p.abs() < 1e-6 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }

    Some((
        (a.0 + dx * t0, a.1 + dy * t0, a.2 + dz * t0),
        (a.0 + dx * t1, a.1 + dy * t1, a.2 + dz * t1),
    ))
}

/// Collapsible inspector section matching `panels.rs`.
fn section(ui: &mut egui::Ui, title: &str, open: bool, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(2.0);
    let t = if pico() {
        egui::RichText::new(title).color(ACCENT())
    } else {
        egui::RichText::new(title).strong().color(TEXT())
    };
    collapsing(t)
        .id_salt(("modeler_section", title))
        .default_open(open)
        .show_unindented(ui, |ui| {
            ui.add_space(2.0);
            add(ui);
            ui.add_space(4.0);
        });
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn scale_color(c: Color32, factor: f32) -> Color32 {
    let f = factor.clamp(0.0, 1.25);
    let r = (c.r() as f32 * f).clamp(0.0, 255.0) as u8;
    let g = (c.g() as f32 * f).clamp(0.0, 255.0) as u8;
    let b = (c.b() as f32 * f).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(r, g, b)
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    p.distance(proj)
}

fn point_in_poly(p: Pos2, poly: &[Pos2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        let cond = (a.y > p.y) != (b.y > p.y)
            && p.x < (b.x - a.x) * (p.y - a.y) / ((b.y - a.y) + 1e-6) + a.x;
        if cond {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every undirected edge is used by exactly two faces and every directed edge exactly once.
    fn assert_closed_oriented(m: &EditMesh) {
        let mut directed: HashMap<(usize, usize), usize> = HashMap::new();
        let mut undirected: HashMap<(usize, usize), usize> = HashMap::new();
        for f in &m.faces {
            let n = f.len();
            for i in 0..n {
                let (a, b) = (f[i], f[(i + 1) % n]);
                *directed.entry((a, b)).or_default() += 1;
                *undirected.entry(edge_key(a, b)).or_default() += 1;
            }
        }
        assert!(directed.values().all(|&c| c == 1), "a directed edge is used twice");
        assert!(undirected.values().all(|&c| c == 2), "an edge is not shared by exactly two faces");
        for f in &m.faces {
            assert!(f.iter().all(|&vi| vi < m.verts.len()));
        }
    }

    /// Edge-manifold with consistent winding (open boundaries allowed) and every vertex link a single fan.
    fn assert_manifold(m: &EditMesh) {
        let mut directed: HashMap<(usize, usize), usize> = HashMap::new();
        let mut undirected: HashMap<(usize, usize), usize> = HashMap::new();
        for f in &m.faces {
            let n = f.len();
            for i in 0..n {
                let (a, b) = (f[i], f[(i + 1) % n]);
                *directed.entry((a, b)).or_default() += 1;
                *undirected.entry(edge_key(a, b)).or_default() += 1;
            }
        }
        assert!(directed.values().all(|&c| c == 1), "a directed edge is used twice");
        assert!(undirected.values().all(|&c| c <= 2), "an edge has more than two faces");
        for v in 0..m.verts.len() {
            let around: Vec<usize> = (0..m.faces.len()).filter(|&fi| m.faces[fi].contains(&v)).collect();
            if around.is_empty() {
                continue;
            }
            let mut parent: Vec<usize> = (0..around.len()).collect();
            fn root(p: &mut Vec<usize>, mut x: usize) -> usize {
                while p[x] != x {
                    p[x] = p[p[x]];
                    x = p[x];
                }
                x
            }
            let nbrs = |fi: usize| -> Vec<usize> {
                let f = &m.faces[fi];
                let i = f.iter().position(|&x| x == v).unwrap();
                vec![f[(i + 1) % f.len()], f[(i + f.len() - 1) % f.len()]]
            };
            for x in 0..around.len() {
                for y in (x + 1)..around.len() {
                    let (nx, ny) = (nbrs(around[x]), nbrs(around[y]));
                    if nx.iter().any(|u| ny.contains(u)) {
                        let (rx, ry) = (root(&mut parent, x), root(&mut parent, y));
                        parent[rx] = ry;
                    }
                }
            }
            let roots: HashSet<usize> = (0..around.len()).map(|x| root(&mut parent, x)).collect();
            assert_eq!(roots.len(), 1, "vertex {v} touches more than one fan");
        }
    }

    /// Geometry problems of a mesh: open edges, bad winding, T-junctions, duplicate and degenerate faces.
    #[derive(Default, Debug)]
    struct MeshReport {
        boundary: Vec<(usize, usize)>,
        nonmanifold: usize,
        flipped_edges: usize,
        t_junctions: Vec<(usize, usize, usize)>,
        duplicate_faces: usize,
        degenerate_faces: Vec<usize>,
    }

    fn validate_mesh(m: &EditMesh) -> MeshReport {
        let mut r = MeshReport::default();
        let mut directed: HashMap<(usize, usize), usize> = HashMap::new();
        let mut undirected: HashMap<(usize, usize), usize> = HashMap::new();
        let mut seen_sets: HashSet<Vec<usize>> = HashSet::new();
        for (fi, f) in m.faces.iter().enumerate() {
            let n = f.len();
            let distinct: HashSet<usize> = f.iter().copied().collect();
            let area = {
                let mut sum = Vec3::ZERO;
                for i in 0..n {
                    sum += m.verts[f[i]].cross(m.verts[f[(i + 1) % n]]);
                }
                sum.length() * 0.5
            };
            if n < 3 || distinct.len() != n || area < 1e-7 {
                r.degenerate_faces.push(fi);
            }
            let mut key = f.clone();
            key.sort_unstable();
            if !seen_sets.insert(key) {
                r.duplicate_faces += 1;
            }
            for i in 0..n {
                let (a, b) = (f[i], f[(i + 1) % n]);
                *directed.entry((a, b)).or_default() += 1;
                *undirected.entry(edge_key(a, b)).or_default() += 1;
            }
        }
        r.flipped_edges = directed.values().filter(|&&c| c > 1).count();
        for (&k, &c) in &undirected {
            match c {
                1 => r.boundary.push(k),
                2 => {}
                _ => r.nonmanifold += 1,
            }
        }
        r.boundary.sort_unstable();
        for (fi, f) in m.faces.iter().enumerate() {
            let n = f.len();
            for i in 0..n {
                let (pa, pb) = (m.verts[f[i]], m.verts[f[(i + 1) % n]]);
                let ab = pb - pa;
                let len2 = ab.length_squared();
                if len2 < 1e-12 {
                    continue;
                }
                for (vi, &p) in m.verts.iter().enumerate() {
                    if f.contains(&vi) {
                        continue;
                    }
                    let t = (p - pa).dot(ab) / len2;
                    if t > 1e-3 && t < 1.0 - 1e-3 && (pa + ab * t).distance(p) < 1e-5 {
                        r.t_junctions.push((fi, i, vi));
                    }
                }
            }
        }
        r
    }

    fn assert_clean(m: &EditMesh, label: &str) {
        let r = validate_mesh(m);
        assert!(r.degenerate_faces.is_empty(), "{label}: degenerate faces {:?}", r.degenerate_faces);
        assert_eq!(r.duplicate_faces, 0, "{label}: duplicate faces");
        assert_eq!(r.nonmanifold, 0, "{label}: non-manifold edges");
        assert_eq!(r.flipped_edges, 0, "{label}: inconsistent winding");
        assert!(r.t_junctions.is_empty(), "{label}: t-junctions {:?}", r.t_junctions);
    }

    #[test]
    fn flat_bevel_meshes_validate_clean() {
        let plane = EditMesh::grid(4, 2.0);
        assert_clean(&plane, "plain grid");
        let mut sub = EditMesh::plane();
        sub.subdivide_all();
        sub.subdivide_all();
        assert_clean(&sub, "subdivided plane");
        for depth in [0.0, 1.0] {
            let mut m = EditMesh::grid(4, 2.0);
            assert!(m.bevel_faces_depth(&[5, 6, 9, 10], 0.15, depth));
            assert_clean(&m, &format!("flat bevel depth {depth}"));
            assert_eq!(validate_mesh(&m).boundary.len(), 16, "only the outer rim of the grid stays open");
        }
        let mut m = EditMesh::grid(2, 2.0);
        m.bevel_verts(&[1], 0.2);
        assert_clean(&m, "bevel_verts open edge");
        let mut m = EditMesh::grid(2, 2.0);
        m.bevel_verts(&[0], 0.2);
        assert_clean(&m, "bevel_verts open corner");
        let mut m = EditMesh::grid(2, 2.0);
        m.bevel_verts(&[4], 0.2);
        assert_clean(&m, "bevel_verts interior");
        let mut m = EditMesh::cube();
        m.bevel_verts(&[6], 0.2);
        assert_clean(&m, "bevel_verts cube");
        assert!(validate_mesh(&m).boundary.is_empty());
    }

    fn assert_paint_synced(m: &EditMesh) {
        assert_eq!(m.face_paint.len(), m.faces.len(), "face_paint desynced from faces");
    }

    #[test]
    fn bevel_flat_region_flat_inset_stays_coplanar() {
        let mut m = EditMesh::grid(4, 2.0);
        let base_verts = m.verts.len();
        assert!(m.bevel_faces_depth(&[5], 0.1, 0.0));
        assert_eq!(m.faces.len(), 16 + 4);
        assert_eq!(m.verts.len(), base_verts + 4);
        assert!(m.verts.iter().all(|v| v.y.abs() < 1e-5), "inner ring and border stay in the plane");
        let inner = &m.verts[base_verts..];
        let (min_x, max_x) = inner.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.x), a.1.max(v.x)));
        assert!((max_x - min_x - (0.5 - 0.2)).abs() < 1e-4, "ring is inset by the width on every side");
        assert_manifold(&m);
        assert_paint_synced(&m);
        for fi in 0..m.faces.len() {
            assert!(m.face_normal(fi).y > 0.99, "face {fi} still faces up");
        }
    }

    #[test]
    fn bevel_flat_region_depth_makes_a_sloped_band() {
        let mut m = EditMesh::grid(4, 2.0);
        let base_verts = m.verts.len();
        assert!(m.bevel_faces_depth(&[5, 6, 9, 10], 0.15, 1.0));
        assert_manifold(&m);
        assert_paint_synced(&m);
        let inner = &m.verts[base_verts..];
        assert!(inner.iter().all(|v| (v.y - 0.15).abs() < 1e-4), "inner ring raised by depth * width");
        assert!(m.verts[..base_verts].iter().all(|v| v.y.abs() < 1e-5), "border ring stays in the plane");
        let mut m = EditMesh::grid(4, 2.0);
        assert!(m.bevel_faces_depth(&[5], 0.1, -1.0));
        assert!(m.verts[25..].iter().all(|v| (v.y + 0.1).abs() < 1e-4), "negative depth sinks the ring");
    }

    #[test]
    fn bevel_flat_region_on_subdivided_cube_stays_closed() {
        let mut m = EditMesh::cube();
        m.subdivide_all();
        let top: Vec<usize> = (0..m.faces.len()).filter(|&fi| m.face_normal(fi).y > 0.9).collect();
        assert_eq!(top.len(), 4);
        assert!(m.bevel_faces_depth(&top, 0.1, 0.0));
        assert_closed_oriented(&m);
        assert_paint_synced(&m);
        let mut m = EditMesh::cube();
        m.subdivide_all();
        let one = (0..m.faces.len()).find(|&fi| m.face_normal(fi).y > 0.9).unwrap();
        assert!(m.bevel_faces_depth(&[one], 0.05, 0.0));
        assert_closed_oriented(&m);
        assert_paint_synced(&m);
        let mut m = EditMesh::cube();
        m.subdivide_all();
        let one = (0..m.faces.len()).find(|&fi| m.face_normal(fi).y > 0.9).unwrap();
        assert!(m.bevel_faces_depth(&[one], 0.05, 1.0));
        assert_closed_oriented(&m);
        assert_paint_synced(&m);
    }

    #[test]
    fn bevel_pinch_point_region_is_manifold() {
        let mut m = EditMesh::grid(4, 2.0);
        let region: Vec<usize> = [(1, 1), (0, 1), (0, 2), (0, 3), (1, 3), (2, 3), (2, 2)]
            .iter()
            .map(|&(r, c)| r * 4 + c)
            .collect();
        let before = m.verts.len();
        assert!(m.bevel_faces_depth(&region, 0.08, 0.5));
        assert_manifold(&m);
        assert_paint_synced(&m);
        let pinch = 2 * 5 + 2;
        let touching = m.faces.iter().filter(|f| f.contains(&pinch)).count();
        assert_eq!(touching, 2 + 4, "pinch vertex keeps its two unselected cells and gets band quads from both fans");
        assert!(m.verts.len() > before);
        assert!(m.verts.iter().all(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite()));
    }

    #[test]
    fn bevel_vertex_on_open_boundary_gets_partial_cap() {
        let mut m = EditMesh::grid(2, 2.0);
        assert_eq!(m.faces.len(), 4);
        let created = m.bevel_verts(&[1], 0.2);
        assert_eq!(created.len(), 3, "left, right and inward cut points");
        assert_eq!(m.faces.len(), 4 + 1, "open fan closed by a partial cap");
        assert_manifold(&m);
        assert_paint_synced(&m);
        let cap = m.faces.len() - 1;
        assert_eq!(m.faces[cap].len(), 3);
        assert!(m.face_normal(cap).y > 0.99, "cap faces up like the plane");
        let mut m = EditMesh::grid(2, 2.0);
        let created = m.bevel_verts(&[0], 0.2);
        assert_eq!(created.len(), 2, "corner vertex has only two edges");
        assert_manifold(&m);
        assert_paint_synced(&m);
    }

    #[test]
    fn bevel_vertex_closed_and_open_variants_keep_paint_in_sync() {
        let mut m = EditMesh::cube();
        m.bevel_verts(&[6], 0.2);
        assert_paint_synced(&m);
        assert_closed_oriented(&m);
        m.bevel_faces_depth(&[4], 0.05, 0.0);
        assert_paint_synced(&m);
        assert_closed_oriented(&m);
    }

    fn two_cubes() -> EditMesh {
        let mut m = EditMesh::cube();
        m.append_mesh(EditMesh::cube(), vec3(3.0, 0.0, 0.0));
        m
    }

    #[test]
    fn bevel_single_face_keeps_cube_closed() {
        let mut m = EditMesh::cube();
        assert!(m.bevel_faces(&[4], 0.1));
        assert_eq!(m.faces.len(), 6 + 4);
        assert_eq!(m.verts.len(), 8 + 4);
        assert_closed_oriented(&m);
    }

    #[test]
    fn bevel_adjacent_faces_keeps_cube_closed() {
        let mut m = EditMesh::cube();
        assert!(m.bevel_faces(&[4, 0], 0.1));
        assert_closed_oriented(&m);
        let mut m = EditMesh::cube();
        assert!(m.bevel_faces(&[4, 0, 2], 0.2));
        assert_closed_oriented(&m);
    }

    #[test]
    fn bevel_whole_closed_mesh_is_a_noop() {
        let mut m = EditMesh::cube();
        assert!(!m.bevel_faces(&[0, 1, 2, 3, 4, 5], 0.1));
        assert_eq!(m.faces.len(), 6);
    }

    #[test]
    fn bevel_face_chamfers_the_top() {
        let mut m = EditMesh::cube();
        m.bevel_faces(&[4], 0.1);
        let top_y = m.verts[m.faces[4][0]].y;
        assert!((top_y - 1.0).abs() < 1e-4, "top face stays at the original height");
        let max_x = m.faces[4].iter().map(|&vi| m.verts[vi].x).fold(f32::MIN, f32::max);
        assert!((max_x - 0.4).abs() < 1e-4, "top face is inset by the width");
        let lowest_rim = m.verts.iter().filter(|v| v.y > 0.8 && v.y < 0.95).count();
        assert_eq!(lowest_rim, 4, "side rim slid down by the width");
    }

    #[test]
    fn bevel_vertex_keeps_cube_closed() {
        let mut m = EditMesh::cube();
        let created = m.bevel_verts(&[6], 0.2);
        assert_eq!(created.len(), 3);
        assert_eq!(m.verts.len(), 8 - 1 + 3);
        assert_eq!(m.faces.len(), 7);
        assert_closed_oriented(&m);
        let center = m.verts.iter().fold(Vec3::ZERO, |a, &v| a + v) / m.verts.len() as f32;
        let cap = m.faces.last().unwrap();
        let cap_center = cap.iter().fold(Vec3::ZERO, |a, &vi| a + m.verts[vi]) / 3.0;
        let n = m.face_normal(m.faces.len() - 1);
        assert!(n.dot(cap_center - center) > 0.0, "corner cap faces outward");
    }

    #[test]
    fn bevel_all_vertices_truncates_cube() {
        let mut m = EditMesh::cube();
        let all: Vec<usize> = (0..8).collect();
        let created = m.bevel_verts(&all, 0.15);
        assert_eq!(created.len(), 24);
        assert_eq!(m.faces.len(), 6 + 8);
        assert_closed_oriented(&m);
    }

    #[test]
    fn face_loop_rings_a_subdivided_cube() {
        let mut m = EditMesh::cube();
        m.subdivide_all();
        assert_eq!(m.faces.len(), 24);
        for edge in 0..4 {
            let ring = m.face_loop(0, edge);
            assert_eq!(ring.len(), 8, "edge {edge}");
            let set: HashSet<usize> = ring.iter().copied().collect();
            assert_eq!(set.len(), 8);
        }
    }

    #[test]
    fn face_loop_on_cylinder_and_sphere() {
        let m = EditMesh::cylinder(8);
        assert_eq!(m.face_loop(0, 1).len(), 8, "around the side");
        assert_eq!(m.face_loop(0, 0).len(), 1, "stops at the n-gon caps");
        let s = EditMesh::sphere(12, 8);
        assert_eq!(s.face_loop(12, 0).len(), 12, "latitude band");
        assert_eq!(s.face_loop(0, 0).len(), 1, "triangle has no loop");
    }

    #[test]
    fn edge_loop_walks_a_subdivided_cube() {
        let mut m = EditMesh::cube();
        m.subdivide_all();
        let f = &m.faces[0];
        let ring = m.edge_loop_verts(f[1], f[2]);
        assert_eq!(ring.len(), 8, "closed ring around the cube");
        let corner = m.edge_loop_verts(f[0], f[1]);
        assert_eq!(corner.len(), 3, "runs along the cube edge and stops at both valence-3 corners");
        let set: HashSet<usize> = ring.iter().copied().collect();
        assert_eq!(set.len(), ring.len());
        for w in ring.windows(2) {
            assert!(m.edge_faces().contains_key(&edge_key(w[0], w[1])));
        }
    }

    #[test]
    fn select_linked_stays_on_one_cube() {
        let m = two_cubes();
        assert_eq!(m.count_components(), 2);
        let faces = m.connected_faces(0);
        assert_eq!(faces.len(), 6);
        assert!(faces.iter().all(|&fi| fi < 6));
        let verts = m.linked_verts(&[9]);
        assert_eq!(verts.len(), 8);
        assert!(verts.iter().all(|&vi| vi >= 8));
        assert_eq!(m.connected_faces_multi(&[0, 7]).len(), 12);
    }

    #[test]
    fn select_linked_keeps_loose_vertices() {
        let mut m = EditMesh::cube();
        m.verts.push(vec3(5.0, 5.0, 5.0));
        assert_eq!(m.linked_verts(&[8]), vec![8]);
    }

    #[test]
    fn mirror_face_partner_finds_twin() {
        let mut m = EditMesh::cube();
        m.subdivide_all();
        let fi = (0..m.faces.len()).find(|&i| m.face_center(i).x > 0.1 && m.face_normal(i).z > 0.9).unwrap();
        let twin = m.mirror_face_partner(fi, 0, 0.01).unwrap();
        assert_ne!(twin, fi);
        assert!((m.face_center(twin).x + m.face_center(fi).x).abs() < 1e-4);
    }
}
