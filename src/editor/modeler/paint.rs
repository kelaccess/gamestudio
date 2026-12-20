//! Per-face paint for the modeler: every face owns a small square RGBA tile plus one stored uv per
//! corner (`EditMesh::face_uv`, parallel to `faces` and to each face's vertex list) that anchors the
//! tile to the surface. Painting, fills, texture baking, the viewport preview and the OBJ + atlas
//! save/load all work through those stored uvs, so the picture behaves like real UV mapping:
//! moving, rotating or scaling vertices (gizmo, number fields, sculpt, smooth, Rotate Y, ...)
//! carries the picture along instead of re-projecting it from the current geometry. A uv is created
//! as a planar projection (tangent basis from the face normal, normalised to the face's 2D bounding
//! box, see `FaceFrame`) only when a face is created or resampled.
//!
//! Keeping the tiles and uvs in sync with `EditMesh::faces`: every topology op must create or remove
//! faces through the helpers below, never by touching `faces` alone.
//!   - `push_face_from(verts, parent)`: new face that inherits the tile and corner uvs of `parent`.
//!   - `push_face_mirrored(verts, parent)`: same, for a copy whose vertex list runs in reverse order
//!     (mirror copies): the corner uvs are reversed with it so the picture comes out mirrored.
//!   - `push_face_tile(verts, tile)`: new face with an explicit tile and fresh planar uvs.
//!   - `remove_face_at(fi)` / `retain_valid_faces()`: drop faces together with their tiles and uvs.
//!   - `replace_faces_from(list)`: rebuild the whole face list; each entry names its parent face
//!     (an index into the OLD list) so the tile and uvs follow it.
//!   - `remap_face_corners(f)`: remap vertex indices (weld, merge, pinch), dropping duplicate
//!     corners together with their uv and keeping the other uvs.
//!   - `sync_face_attrs()`: defensive pad/truncate/resample, called after undo/redo/load. Also
//!     rebuilds planar uvs for any face whose uv count no longer matches its corner count.
//!
//! Position-correct inheritance: when an op splits or reshapes a face, a child's frame covers only
//! part of the parent (or a different region), so copying the whole tile would squash the picture.
//! Such ops capture a `ParentPaint` (tile, corner uvs and the mapping `FaceMap` built from the
//! geometry BEFORE the op touched anything) and build each child tile by mapping every child texel
//! to its 3D point (child planar frame), finding that point's uv on the parent (barycentric in the
//! parent's triangle fan, clamped to the parent's bounds) and sampling the parent tile. Nearest
//! sampling keeps pixel-art crisp for ratios near 1:1 and for exact 2x splits; strong upscales
//! (child covers well under half of the parent) use bilinear. Coplanar children (knife halves,
//! subdivide pieces, inset ring and inner face, extrude cap, bevel inner faces) get the exact patch
//! of the parent, and children perpendicular to the parent (extrude sides, bevel strips) collapse
//! onto the parent's border and stretch its border texels across. Resampled children get fresh
//! planar uvs. A child that is just the parent plus extra corners on its edges (knife T-junction
//! fix-ups) keeps the tile and uvs untouched and gets uvs interpolated along the edge for the new
//! corners. Uniform tiles never build a mapping and stay a plain tile copy.
//!   - `parent_paint(fi)` / `paint_snapshot()`: capture one / every face before the op.
//!   - `push_face_resampled(verts, &parent)`: like `push_face_from` but resampled.
//!   - `retile_face(fi, &parent)`: re-derive an existing face's tile and uvs after its vertices
//!     were replaced.
//!   - `replace_faces_resampled(&snapshot, list)`: like `replace_faces_from` but resampled.
//!   - `insert_edge_corner(fi, edge, vi, t)`: put an existing vertex into a face after corner
//!     `edge`, with the uv interpolated by `t` along that edge.
//! `push_face_from` / `replace_faces_from` stay whole-tile copies for ops where position does not
//! matter (duplicate, mirror, append, delete).

use super::*;
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) const TILE_SIZES: [usize; 3] = [8, 16, 32];
pub(super) const DEFAULT_TILE_RES: usize = 16;
const WHITE: [u8; 4] = [255, 255, 255, 255];
const MAX_RECENT: usize = 8;
const PICO8: [u32; 16] = [
    0x000000, 0x1d2b53, 0x7e2553, 0x008751, 0xab5236, 0x5f574f, 0xc2c3c7, 0xfff1e8, 0xff004d, 0xffa300, 0xffec27,
    0x00e436, 0x29adff, 0x83769c, 0xff77a8, 0xffccaa,
];

fn to_c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn from_c32(c: Color32) -> [u8; 4] {
    [c.r(), c.g(), c.b(), 255]
}

fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Square RGBA tile (row 0 is the top of the face's "up" direction). Cheap to clone (shared pixels).
#[derive(Clone)]
pub(super) struct FaceTile {
    res: usize,
    px: Arc<Vec<[u8; 4]>>,
    uniform: Option<[u8; 4]>,
}

impl FaceTile {
    pub(super) fn solid(res: usize, c: [u8; 4]) -> Self {
        Self { res, px: Arc::new(vec![c; res * res]), uniform: Some(c) }
    }

    pub(super) fn white(res: usize) -> Self {
        Self::solid(res, WHITE)
    }

    fn from_pixels(res: usize, px: Vec<[u8; 4]>) -> Self {
        let first = px[0];
        let uniform = px.iter().all(|&c| c == first).then_some(first);
        Self { res, px: Arc::new(px), uniform }
    }

    pub(super) fn res(&self) -> usize {
        self.res
    }

    pub(super) fn get(&self, x: usize, y: usize) -> [u8; 4] {
        self.px[y.min(self.res - 1) * self.res + x.min(self.res - 1)]
    }

    /// The single colour of the tile, if every texel is the same.
    pub(super) fn uniform(&self) -> Option<[u8; 4]> {
        self.uniform
    }

    pub(super) fn is_white(&self) -> bool {
        self.uniform == Some(WHITE)
    }

    /// Mutates the texels, then refreshes the cached uniform colour.
    pub(super) fn edit(&mut self, f: impl FnOnce(&mut [[u8; 4]], usize)) {
        let res = self.res;
        let px = Arc::make_mut(&mut self.px);
        f(px, res);
        let first = px[0];
        self.uniform = px.iter().all(|&c| c == first).then_some(first);
    }

    pub(super) fn resized(&self, res: usize) -> FaceTile {
        if res == self.res {
            return self.clone();
        }
        let mut out = Vec::with_capacity(res * res);
        for y in 0..res {
            for x in 0..res {
                out.push(self.get(x * self.res / res, y * self.res / res));
            }
        }
        FaceTile { res, px: Arc::new(out), uniform: self.uniform }
    }

    /// Nearest sample at face-plane coordinates `u`, `v` in [0, 1] (v grows toward the face's up).
    pub(super) fn sample_uv(&self, u: f32, v: f32) -> [u8; 4] {
        let (x, y) = tile_xy(u, v, self.res);
        self.get(x, y)
    }

    /// Bilinear sample at `u`, `v` in [0, 1] (texel centres at half-integers, clamped at the edge).
    pub(super) fn sample_bilinear(&self, u: f32, v: f32) -> [u8; 4] {
        let r = self.res as f32;
        let (fx, fy) = (u * r - 0.5, (1.0 - v) * r - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let at = |x: f32, y: f32| self.get(x.clamp(0.0, r - 1.0) as usize, y.clamp(0.0, r - 1.0) as usize);
        let (a, b, c, d) = (at(x0, y0), at(x0 + 1.0, y0), at(x0, y0 + 1.0), at(x0 + 1.0, y0 + 1.0));
        let mut out = [255u8; 4];
        for k in 0..3 {
            let top = a[k] as f32 + (b[k] as f32 - a[k] as f32) * tx;
            let bot = c[k] as f32 + (d[k] as f32 - c[k] as f32) * tx;
            out[k] = (top + (bot - top) * ty).round().clamp(0.0, 255.0) as u8;
        }
        out
    }
}

/// Tile texel under face-plane coordinates `u`, `v` (both in [0, 1], v up).
pub(super) fn tile_xy(u: f32, v: f32, res: usize) -> (usize, usize) {
    let r = res as f32;
    let x = (u * r).floor().clamp(0.0, r - 1.0) as usize;
    let y = ((1.0 - v) * r).floor().clamp(0.0, r - 1.0) as usize;
    (x, y)
}

/// Planar basis of one face: the tangent/bitangent `to_obj` uses, normalised to the face's 2D
/// bounding box so (u, v) in [0, 1] covers the whole tile.
pub(super) struct FaceFrame {
    center: Vec3,
    t: Vec3,
    b: Vec3,
    amin: f32,
    bmin: f32,
    wa: f32,
    wb: f32,
}

impl FaceFrame {
    pub(super) fn uv(&self, p: Vec3) -> (f32, f32) {
        let d = p - self.center;
        ((d.dot(self.t) - self.amin) / self.wa, (d.dot(self.b) - self.bmin) / self.wb)
    }

    pub(super) fn world(&self, u: f32, v: f32) -> Vec3 {
        self.center + self.t * (self.amin + u * self.wa) + self.b * (self.bmin + v * self.wb)
    }

    fn plane_2d(&self, p: Vec3) -> Pos2 {
        let d = p - self.center;
        Pos2::new(d.dot(self.t), d.dot(self.b))
    }
}

/// Barycentric coordinates of `p` (projected onto the triangle's plane) in triangle `a, b, c`.
fn bary3(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<[f32; 3]> {
    let (v0, v1, v2) = (b - a, c - a, p - a);
    let (d00, d01, d11) = (v0.dot(v0), v0.dot(v1), v1.dot(v1));
    let den = d00 * d11 - d01 * d01;
    if d00 * d11 <= 0.0 || den <= 1e-6 * d00 * d11 {
        return None;
    }
    let (d20, d21) = (v2.dot(v0), v2.dot(v1));
    let v = (d11 * d20 - d01 * d21) / den;
    let w = (d00 * d21 - d01 * d20) / den;
    Some([1.0 - v - w, v, w])
}

/// Barycentric coordinates of the 2D point `p` in the 2D triangle `a, b, c`.
fn bary2(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> Option<[f32; 3]> {
    let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    let scale = ((b[0] - a[0]).abs() + (b[1] - a[1]).abs()) * ((c[0] - a[0]).abs() + (c[1] - a[1]).abs());
    if scale <= 0.0 || den.abs() <= 1e-6 * scale {
        return None;
    }
    let l0 = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / den;
    let l1 = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / den;
    Some([l0, l1, 1.0 - l0 - l1])
}

/// A face's surface mapping: the world position and the stored uv of every corner. Both directions
/// go through the same fan triangulation the viewport and the exporter use, so what you see, what
/// the brush hits and what is saved all agree.
pub(super) struct FaceMap {
    pos: Vec<Vec3>,
    uv: Vec<[f32; 2]>,
}

impl FaceMap {
    /// The uv under world point `p` (projected onto the nearest fan triangle, clamped to it).
    pub(super) fn uv_at(&self, p: Vec3) -> Option<(f32, f32)> {
        let mut best: Option<(f32, [f32; 3], usize)> = None;
        for i in 1..self.pos.len().saturating_sub(1) {
            let Some(b) = bary3(p, self.pos[0], self.pos[i], self.pos[i + 1]) else { continue };
            let m = b[0].min(b[1]).min(b[2]);
            if best.is_none_or(|(bm, _, _)| m > bm) {
                best = Some((m, b, i));
            }
        }
        let (_, b, i) = best?;
        let b = [b[0].max(0.0), b[1].max(0.0), b[2].max(0.0)];
        let s = (b[0] + b[1] + b[2]).max(1e-9);
        let (u0, u1, u2) = (self.uv[0], self.uv[i], self.uv[i + 1]);
        Some(((b[0] * u0[0] + b[1] * u1[0] + b[2] * u2[0]) / s, (b[0] * u0[1] + b[1] * u1[1] + b[2] * u2[1]) / s))
    }

    /// The world point whose uv is (`u`, `v`); extrapolates past the uv region so tile texels
    /// outside the polygon still get a sensible position.
    pub(super) fn world_at(&self, u: f32, v: f32) -> Option<Vec3> {
        let mut best: Option<(f32, [f32; 3], usize)> = None;
        for i in 1..self.pos.len().saturating_sub(1) {
            let Some(b) = bary2([u, v], self.uv[0], self.uv[i], self.uv[i + 1]) else { continue };
            let m = b[0].min(b[1]).min(b[2]);
            if best.is_none_or(|(bm, _, _)| m > bm) {
                best = Some((m, b, i));
            }
        }
        let (_, b, i) = best?;
        Some(self.pos[0] * b[0] + self.pos[i] * b[1] + self.pos[i + 1] * b[2])
    }
}

/// A face's paint as it was BEFORE an op reshaped it: the tile, its corner vertices and uvs, and
/// (for non-uniform tiles) the surface mapping used to resample children.
pub(super) struct ParentPaint {
    tile: FaceTile,
    corners: Vec<usize>,
    uvs: Vec<[f32; 2]>,
    map: Option<FaceMap>,
}

impl ParentPaint {
    fn plain(tile: FaceTile) -> Self {
        Self { tile, corners: Vec::new(), uvs: Vec::new(), map: None }
    }

    /// Tile for a child whose planar frame is `child`: each texel is mapped to 3D, looked up in
    /// this parent's uv mapping and sampled (nearest near 1:1 or 2x, bilinear for strong upscales).
    /// Falls back to a whole-tile copy when the parent has no mapping.
    fn tile_for(&self, cf: &FaceFrame, res: usize) -> FaceTile {
        let Some(map) = &self.map else { return self.tile.clone() };
        let r = res as f32;
        let uv_of = |x: usize, y: usize| -> (f32, f32) {
            let (u, v) = ((x as f32 + 0.5) / r, 1.0 - (y as f32 + 0.5) / r);
            let (pu, pv) = map.uv_at(cf.world(u, v)).unwrap_or((0.5, 0.5));
            (pu.clamp(0.0, 1.0), pv.clamp(0.0, 1.0))
        };
        // Parent texels crossed per child texel along each axis; well under 1 means magnification.
        let last = res.saturating_sub(1).max(1);
        let (o, ex, ey) = (uv_of(0, 0), uv_of(res - 1, 0), uv_of(0, res - 1));
        let pres = self.tile.res() as f32;
        let span = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).hypot(a.1 - b.1)) * pres / last as f32;
        let smooth = span(o, ex).max(span(o, ey)) < BILINEAR_BELOW;
        let mut px = Vec::with_capacity(res * res);
        for y in 0..res {
            for x in 0..res {
                let (u, v) = uv_of(x, y);
                px.push(if smooth { self.tile.sample_bilinear(u, v) } else { self.tile.sample_uv(u, v) });
            }
        }
        FaceTile::from_pixels(res, px)
    }
}

/// Resampling switches from nearest to bilinear when a child texel covers less than this many
/// parent texels (a plain 2x split is 0.5 and stays crisp).
const BILINEAR_BELOW: f32 = 0.45;

/// For every corner of `child`: the index of the parent corner it is, or `None` for a corner that
/// was inserted. Succeeds only when the child is the parent's corner loop with extra corners
/// added (same order, possibly rotated).
fn match_inserted(parent: &[usize], child: &[usize]) -> Option<Vec<Option<usize>>> {
    if parent.len() < 3 || child.len() < parent.len() {
        return None;
    }
    let start = child.iter().position(|&v| v == parent[0])?;
    let n = child.len();
    let mut out = vec![None; n];
    let mut k = 0;
    for j in 0..n {
        let idx = (start + j) % n;
        if k < parent.len() && child[idx] == parent[k] {
            out[idx] = Some(k);
            k += 1;
        }
    }
    (k == parent.len()).then_some(out)
}

/// Atlas of every face tile with a 1 px duplicated border around each cell.
pub(super) struct Atlas {
    pub(super) image: RgbaImage,
    cells: Vec<(u32, u32)>,
    res: u32,
}

impl Atlas {
    /// Atlas `vt` for face `fi` at face-plane coordinates (`u`, `v`).
    pub(super) fn vt(&self, fi: usize, u: f32, v: f32) -> [f32; 2] {
        let (cx, cy) = self.cells[fi];
        let r = self.res as f32;
        let x = cx as f32 + u * r;
        let y = cy as f32 + (1.0 - v) * r;
        [x / self.image.width() as f32, 1.0 - y / self.image.height() as f32]
    }
}

pub(super) struct ModelExport {
    pub(super) obj: String,
    pub(super) mtl: Option<String>,
    pub(super) png: Option<RgbaImage>,
}

/// What `from_obj_full` read besides the geometry.
#[derive(Default)]
pub(super) struct ObjExtras {
    pub(super) mtllib: Option<String>,
    pub(super) face_vts: Vec<Vec<Option<[f32; 2]>>>,
}

fn next_pow2(n: u32) -> u32 {
    n.max(1).next_power_of_two()
}

#[cfg(test)]
thread_local! {
    /// How often `ensure_synced` found `face_paint` / `face_uv` out of step with `faces` (a face op
    /// that bypassed the helpers); tests assert it stays zero.
    pub(super) static SYNC_FALLBACKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl EditMesh {
    pub(super) fn from_parts(verts: Vec<Vec3>, faces: Vec<Vec<usize>>) -> Self {
        let mut m = Self { verts, faces, face_paint: Vec::new(), face_uv: Vec::new(), tile_res: DEFAULT_TILE_RES };
        m.sync_face_attrs();
        m
    }

    fn white_tile(&self) -> FaceTile {
        FaceTile::white(self.tile_res)
    }

    /// Pads with white tiles, truncates extras and resamples tiles of the wrong size so
    /// `face_paint` and `face_uv` are parallel to `faces` again. Faces whose uv count does not match
    /// their corner count get fresh planar uvs.
    pub(super) fn sync_face_attrs(&mut self) {
        let res = self.tile_res;
        self.face_paint.truncate(self.faces.len());
        for t in &mut self.face_paint {
            if t.res != res {
                *t = t.resized(res);
            }
        }
        while self.face_paint.len() < self.faces.len() {
            self.face_paint.push(FaceTile::white(res));
        }
        self.face_uv.truncate(self.faces.len());
        for fi in 0..self.faces.len() {
            if self.face_uv.len() <= fi {
                let uv = self.planar_uvs(fi);
                self.face_uv.push(uv);
            } else if self.face_uv[fi].len() != self.faces[fi].len() {
                self.face_uv[fi] = self.planar_uvs(fi);
            }
        }
    }

    pub(super) fn ensure_synced(&mut self) {
        if self.face_paint.len() != self.faces.len() || self.face_uv.len() != self.faces.len() {
            #[cfg(test)]
            SYNC_FALLBACKS.with(|c| c.set(c.get() + 1));
            self.sync_face_attrs();
        }
    }

    /// Planar uvs of every corner of face `fi` from the current geometry (what a freshly created
    /// face starts with): the face's tangent frame normalised to its 2D bounding box.
    pub(super) fn planar_uvs(&self, fi: usize) -> Vec<[f32; 2]> {
        let Some(f) = self.faces.get(fi) else { return Vec::new() };
        match self.face_frame(fi) {
            Some(fr) => f
                .iter()
                .map(|&vi| {
                    let (u, v) = fr.uv(self.verts[vi]);
                    [u, v]
                })
                .collect(),
            None => vec![[0.0, 0.0]; f.len()],
        }
    }

    /// The stored corner uvs of face `fi` (planar ones if the stored list is missing or stale).
    pub(super) fn corner_uvs(&self, fi: usize) -> std::borrow::Cow<'_, [[f32; 2]]> {
        match (self.face_uv.get(fi), self.faces.get(fi)) {
            (Some(u), Some(f)) if u.len() == f.len() => std::borrow::Cow::Borrowed(u.as_slice()),
            _ => std::borrow::Cow::Owned(self.planar_uvs(fi)),
        }
    }

    /// World corner positions plus stored uvs of face `fi`, for uv <-> surface lookups.
    pub(super) fn face_map(&self, fi: usize) -> Option<FaceMap> {
        let f = self.faces.get(fi)?;
        if f.len() < 3 || f.iter().any(|&vi| vi >= self.verts.len()) {
            return None;
        }
        Some(FaceMap { pos: f.iter().map(|&vi| self.verts[vi]).collect(), uv: self.corner_uvs(fi).into_owned() })
    }

    /// Appends a face with an explicit tile and corner uvs (fresh planar uvs when `uvs` is `None`
    /// or has the wrong length) and returns its index.
    fn push_face_full(&mut self, verts: Vec<usize>, tile: FaceTile, uvs: Option<Vec<[f32; 2]>>) -> usize {
        self.ensure_synced();
        let tile = if tile.res == self.tile_res { tile } else { tile.resized(self.tile_res) };
        let n = verts.len();
        self.faces.push(verts);
        self.face_paint.push(tile);
        let fi = self.faces.len() - 1;
        let uv = match uvs {
            Some(u) if u.len() == n => u,
            _ => self.planar_uvs(fi),
        };
        self.face_uv.push(uv);
        fi
    }

    /// Appends a face with an explicit tile (fresh planar uvs) and returns its index.
    pub(super) fn push_face_tile(&mut self, verts: Vec<usize>, tile: FaceTile) -> usize {
        self.push_face_full(verts, tile, None)
    }

    /// Appends a face with an explicit tile and corner uvs (e.g. a copy of another mesh's face).
    pub(super) fn push_face_with_uvs(&mut self, verts: Vec<usize>, tile: FaceTile, uvs: Vec<[f32; 2]>) -> usize {
        self.push_face_full(verts, tile, Some(uvs))
    }

    /// Appends a face that inherits the tile of `parent` (white when `None`) and, when `verts` runs
    /// parallel to the parent's corners, its corner uvs. Returns the new index.
    pub(super) fn push_face_from(&mut self, verts: Vec<usize>, parent: Option<usize>) -> usize {
        self.ensure_synced();
        let tile = parent.and_then(|p| self.face_paint.get(p)).cloned().unwrap_or_else(|| self.white_tile());
        let uvs = parent.and_then(|p| self.face_uv.get(p)).cloned();
        self.push_face_full(verts, tile, uvs)
    }

    /// Like `push_face_from` for a copy whose corner list runs in reverse order relative to the
    /// parent's (mirror copies): the uvs are reversed with it, so corner `k` of the copy shows the
    /// same texel as the parent corner it mirrors and the picture comes out mirrored.
    pub(super) fn push_face_mirrored(&mut self, verts: Vec<usize>, parent: Option<usize>) -> usize {
        self.ensure_synced();
        let tile = parent.and_then(|p| self.face_paint.get(p)).cloned().unwrap_or_else(|| self.white_tile());
        let uvs = parent.and_then(|p| self.face_uv.get(p)).map(|u| u.iter().rev().copied().collect());
        self.push_face_full(verts, tile, uvs)
    }

    /// Captures the paint of face `fi` for position-correct inheritance. Call before the op moves
    /// any vertex of that face.
    pub(super) fn parent_paint(&self, fi: usize) -> Option<ParentPaint> {
        let tile = self.face_paint.get(fi)?.clone();
        let map = if tile.uniform().is_some() { None } else { self.face_map(fi) };
        Some(ParentPaint { tile, corners: self.faces[fi].clone(), uvs: self.corner_uvs(fi).into_owned(), map })
    }

    /// `parent_paint` for every face (cheap when the tiles are uniform).
    pub(super) fn paint_snapshot(&self) -> Vec<ParentPaint> {
        (0..self.faces.len())
            .map(|fi| self.parent_paint(fi).unwrap_or_else(|| ParentPaint::plain(FaceTile::white(self.tile_res))))
            .collect()
    }

    /// Appends a face whose tile is resampled from `parent` (see the header comment).
    pub(super) fn push_face_resampled(&mut self, verts: Vec<usize>, parent: &ParentPaint) -> usize {
        let fi = self.push_face_tile(verts, parent.tile.clone());
        self.retile_face(fi, parent);
        fi
    }

    /// Re-derives the tile of face `fi` from `parent` using the face's current geometry and gives
    /// it fresh planar uvs.
    pub(super) fn retile_face(&mut self, fi: usize, parent: &ParentPaint) {
        self.ensure_synced();
        if fi >= self.faces.len() {
            return;
        }
        self.face_uv[fi] = self.planar_uvs(fi);
        if parent.map.is_none() {
            return;
        }
        if let Some(cf) = self.face_frame(fi) {
            self.face_paint[fi] = parent.tile_for(&cf, self.tile_res);
        }
    }

    /// Inserts vertex `vi` into face `fi` right after corner `edge` (between `edge` and the next
    /// corner); its uv is interpolated by `t` along that edge, so the picture does not move.
    #[allow(dead_code)]
    pub(super) fn insert_edge_corner(&mut self, fi: usize, edge: usize, vi: usize, t: f32) {
        self.ensure_synced();
        let Some(f) = self.faces.get(fi) else { return };
        let n = f.len();
        if edge >= n {
            return;
        }
        let uvs = self.corner_uvs(fi).into_owned();
        let (a, b) = (uvs[edge], uvs[(edge + 1) % n]);
        let uv = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        self.faces[fi].insert(edge + 1, vi);
        let mut uvs = uvs;
        uvs.insert(edge + 1, uv);
        self.face_uv[fi] = uvs;
    }

    /// Removes vertex `vi`: it drops out of every face (with its corner uv), faces left with fewer
    /// than three corners go, and higher vertex indices shift down.
    pub(super) fn remove_vertex(&mut self, vi: usize) {
        if vi >= self.verts.len() {
            return;
        }
        self.ensure_synced();
        for fi in 0..self.faces.len() {
            let uvs = self.corner_uvs(fi).into_owned();
            let mut verts = Vec::with_capacity(self.faces[fi].len());
            let mut keep = Vec::with_capacity(uvs.len());
            for (k, &idx) in self.faces[fi].iter().enumerate() {
                if idx != vi {
                    verts.push(if idx > vi { idx - 1 } else { idx });
                    keep.push(uvs[k]);
                }
            }
            self.faces[fi] = verts;
            self.face_uv[fi] = keep;
        }
        self.retain_valid_faces();
        self.verts.remove(vi);
    }

    /// Removes a face and its tile and uvs.
    pub(super) fn remove_face_at(&mut self, fi: usize) -> Vec<usize> {
        self.ensure_synced();
        if fi < self.face_paint.len() {
            self.face_paint.remove(fi);
        }
        if fi < self.face_uv.len() {
            self.face_uv.remove(fi);
        }
        self.faces.remove(fi)
    }

    /// Drops faces with fewer than three vertices (and their tiles and uvs).
    pub(super) fn retain_valid_faces(&mut self) {
        self.ensure_synced();
        let keep: Vec<bool> = self.faces.iter().map(|f| f.len() >= 3).collect();
        let mut it = keep.iter();
        self.faces.retain(|_| *it.next().unwrap_or(&true));
        let mut it = keep.iter();
        self.face_paint.retain(|_| *it.next().unwrap_or(&true));
        let mut it = keep.iter();
        self.face_uv.retain(|_| *it.next().unwrap_or(&true));
    }

    /// Maps every face corner through `remap` (weld, merge, pinch) and drops corners that now repeat
    /// their predecessor (or the first corner), together with their uvs. Faces left with fewer than
    /// three corners are not removed here: call `retain_valid_faces` afterwards.
    pub(super) fn remap_face_corners(&mut self, remap: impl Fn(usize) -> usize) {
        self.ensure_synced();
        for fi in 0..self.faces.len() {
            let uvs = std::mem::take(&mut self.face_uv[fi]);
            let valid = uvs.len() == self.faces[fi].len();
            let mut verts: Vec<usize> = Vec::with_capacity(uvs.len());
            let mut keep_uv: Vec<[f32; 2]> = Vec::with_capacity(uvs.len());
            for (k, &vi) in self.faces[fi].iter().enumerate() {
                let r = remap(vi);
                if verts.last() != Some(&r) {
                    verts.push(r);
                    if valid {
                        keep_uv.push(uvs[k]);
                    }
                }
            }
            if verts.len() > 1 && verts.first() == verts.last() {
                verts.pop();
                keep_uv.pop();
            }
            self.faces[fi] = verts;
            self.face_uv[fi] = if valid { keep_uv } else { Vec::new() };
        }
        for fi in 0..self.faces.len() {
            if self.face_uv[fi].len() != self.faces[fi].len() {
                self.face_uv[fi] = self.planar_uvs(fi);
            }
        }
    }

    /// Rebuilds the face list. Each entry is `(vertices, parent)` where `parent` indexes the face
    /// list as it was before this call; the new face takes that face's tile (white for `None`) and,
    /// when its corner count matches, its corner uvs.
    pub(super) fn replace_faces_from(&mut self, new_faces: Vec<(Vec<usize>, Option<usize>)>) {
        let old = std::mem::take(&mut self.face_paint);
        let old_uv = std::mem::take(&mut self.face_uv);
        let mut faces = Vec::with_capacity(new_faces.len());
        let mut paint = Vec::with_capacity(new_faces.len());
        let mut uvs = Vec::with_capacity(new_faces.len());
        for (f, parent) in new_faces {
            paint.push(parent.and_then(|p| old.get(p)).cloned().unwrap_or_else(|| FaceTile::white(self.tile_res)));
            uvs.push(parent.and_then(|p| old_uv.get(p)).filter(|u| u.len() == f.len()).cloned().unwrap_or_default());
            faces.push(f);
        }
        self.faces = faces;
        self.face_paint = paint;
        self.face_uv = uvs;
        self.sync_face_attrs();
    }

    /// `replace_faces_from` with position-correct tiles: `snapshot` is `paint_snapshot()` taken
    /// before the op, and each new face is resampled from its parent using the current geometry
    /// (or, when it is just the parent plus inserted edge corners, keeps tile and uvs as they are).
    pub(super) fn replace_faces_resampled(&mut self, snapshot: &[ParentPaint], new_faces: Vec<(Vec<usize>, Option<usize>)>) {
        let res = self.tile_res;
        let mut faces = Vec::with_capacity(new_faces.len());
        let mut parents = Vec::with_capacity(new_faces.len());
        for (f, parent) in new_faces {
            faces.push(f);
            parents.push(parent);
        }
        self.faces = faces;
        self.face_paint = Vec::new();
        self.face_uv = Vec::new();
        let mut paint = Vec::with_capacity(self.faces.len());
        let mut uvs = Vec::with_capacity(self.faces.len());
        for (fi, parent) in parents.into_iter().enumerate() {
            let pp = parent.and_then(|p| snapshot.get(p));
            if let Some(pp) = pp {
                if let Some(matched) = match_inserted(&pp.corners, &self.faces[fi]) {
                    if pp.uvs.len() == pp.corners.len() {
                        paint.push(pp.tile.clone());
                        uvs.push(self.inserted_corner_uvs(&self.faces[fi], &matched, pp));
                        continue;
                    }
                }
            }
            uvs.push(self.planar_uvs(fi));
            paint.push(match pp {
                Some(pp) if pp.map.is_some() => match self.face_frame(fi) {
                    Some(cf) => pp.tile_for(&cf, res),
                    None => pp.tile.clone(),
                },
                Some(pp) => pp.tile.clone(),
                None => FaceTile::white(res),
            });
        }
        self.face_paint = paint;
        self.face_uv = uvs;
        self.sync_face_attrs();
    }

    /// Corner uvs for `child` (the parent's corner loop plus inserted corners): parent corners keep
    /// their uv, inserted ones are interpolated along the edge they sit on.
    fn inserted_corner_uvs(&self, child: &[usize], matched: &[Option<usize>], parent: &ParentPaint) -> Vec<[f32; 2]> {
        let n = child.len();
        let pos = |i: usize| self.verts.get(child[i]).copied();
        (0..n)
            .map(|i| {
                if let Some(k) = matched[i] {
                    return parent.uvs[k];
                }
                let mut a = i;
                while matched[a].is_none() {
                    a = (a + n - 1) % n;
                }
                let mut b = i;
                while matched[b].is_none() {
                    b = (b + 1) % n;
                }
                let (ua, ub) = (parent.uvs[matched[a].unwrap_or(0)], parent.uvs[matched[b].unwrap_or(0)]);
                let t = match (pos(a), pos(b), pos(i)) {
                    (Some(pa), Some(pb), Some(p)) if pa.distance_squared(pb) > 1e-12 => {
                        ((p - pa).dot(pb - pa) / pa.distance_squared(pb)).clamp(0.0, 1.0)
                    }
                    _ => 0.5,
                };
                [ua[0] + (ub[0] - ua[0]) * t, ua[1] + (ub[1] - ua[1]) * t]
            })
            .collect()
    }

    /// Reverses a face's winding. The corner uvs reverse with the corners, so every corner keeps
    /// its texel and the picture does not change.
    pub(super) fn flip_face_winding(&mut self, fi: usize) {
        self.ensure_synced();
        let uvs = self.corner_uvs(fi).into_owned();
        self.faces[fi].reverse();
        self.face_uv[fi] = uvs.into_iter().rev().collect();
    }

    pub(super) fn set_tile_res(&mut self, res: usize) {
        self.tile_res = res;
        self.sync_face_attrs();
    }

    pub(super) fn has_paint(&self) -> bool {
        self.face_paint.iter().any(|t| !t.is_white())
    }

    pub(super) fn face_frame(&self, fi: usize) -> Option<FaceFrame> {
        let f = self.faces.get(fi)?;
        if f.len() < 3 || f.iter().any(|&vi| vi >= self.verts.len()) {
            return None;
        }
        let n = self.face_normal(fi);
        let ref_axis = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let t = ref_axis.cross(n).normalize_or_zero();
        let b = n.cross(t).normalize_or_zero();
        let center = self.face_center(fi);
        let (mut amin, mut amax, mut bmin, mut bmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for &vi in f {
            let d = self.verts[vi] - center;
            let (a, bb) = (d.dot(t), d.dot(b));
            amin = amin.min(a);
            amax = amax.max(a);
            bmin = bmin.min(bb);
            bmax = bmax.max(bb);
        }
        Some(FaceFrame { center, t, b, amin, bmin, wa: (amax - amin).max(1e-4), wb: (bmax - bmin).max(1e-4) })
    }

    pub(super) fn fill_faces(&mut self, faces: &[usize], col: [u8; 4]) -> usize {
        self.ensure_synced();
        let res = self.tile_res;
        let mut n = 0;
        for &fi in faces {
            if let Some(t) = self.face_paint.get_mut(fi) {
                *t = FaceTile::solid(res, col);
                n += 1;
            }
        }
        n
    }

    /// Paints every texel within `radius` of world point `p` on faces that do not face away from
    /// `normal` (so a stroke crosses edges onto neighbouring faces but not through to the back).
    pub(super) fn paint_sphere(&mut self, p: Vec3, normal: Vec3, radius: f32, col: [u8; 4], opacity: f32, soft: bool) -> usize {
        self.ensure_synced();
        let mut touched = 0;
        for fi in 0..self.faces.len() {
            let f = &self.faces[fi];
            if f.len() < 3 || f.iter().any(|&vi| vi >= self.verts.len()) {
                continue;
            }
            let fnorm = self.face_normal(fi);
            if fnorm.dot(normal) < -0.2 || (p - self.face_center(fi)).dot(fnorm).abs() > radius {
                continue;
            }
            // Quick reject: the brush must reach the face's 3D bounding box.
            let lo = f.iter().fold(Vec3::splat(f32::MAX), |m, &vi| m.min(self.verts[vi]));
            let hi = f.iter().fold(Vec3::splat(f32::MIN), |m, &vi| m.max(self.verts[vi]));
            if p.cmplt(lo - Vec3::splat(radius)).any() || p.cmpgt(hi + Vec3::splat(radius)).any() {
                continue;
            }
            let Some(map) = self.face_map(fi) else { continue };
            let mut hit = false;
            self.face_paint[fi].edit(|px, res| {
                for y in 0..res {
                    for x in 0..res {
                        let tu = (x as f32 + 0.5) / res as f32;
                        let tv = 1.0 - (y as f32 + 0.5) / res as f32;
                        let Some(w) = map.world_at(tu, tv) else { continue };
                        let d = w.distance(p);
                        if d > radius {
                            continue;
                        }
                        let falloff = if soft { 0.5 * (1.0 + (PI * (d / radius)).cos()) } else { 1.0 };
                        let a = (opacity * falloff).clamp(0.0, 1.0);
                        let old = px[y * res + x];
                        let mut out = [255u8; 4];
                        for c in 0..3 {
                            out[c] = (old[c] as f32 + (col[c] as f32 - old[c] as f32) * a).round().clamp(0.0, 255.0) as u8;
                        }
                        if out != old {
                            px[y * res + x] = out;
                            hit = true;
                        }
                    }
                }
            });
            if hit {
                touched += 1;
            }
        }
        touched
    }

    /// Bakes `img` (nearest filtering, alpha over white) into the tiles of `faces`, repeated
    /// `repeat` times across each face.
    pub(super) fn bake_image(&mut self, faces: &[usize], img: &RgbaImage, repeat: f32) -> usize {
        self.ensure_synced();
        if img.width() == 0 || img.height() == 0 {
            return 0;
        }
        let (w, h) = (img.width() as f32, img.height() as f32);
        let repeat = repeat.max(0.1);
        let mut n = 0;
        for &fi in faces {
            let Some(tile) = self.face_paint.get_mut(fi) else { continue };
            tile.edit(|px, res| {
                for y in 0..res {
                    for x in 0..res {
                        let u = (x as f32 + 0.5) / res as f32 * repeat;
                        let v = (y as f32 + 0.5) / res as f32 * repeat;
                        let ix = ((u - u.floor()) * w) as u32;
                        let iy = ((v - v.floor()) * h) as u32;
                        let s = img.get_pixel(ix.min(img.width() - 1), iy.min(img.height() - 1)).0;
                        let a = s[3] as f32 / 255.0;
                        let mix = |c: u8| (c as f32 * a + 255.0 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
                        px[y * res + x] = [mix(s[0]), mix(s[1]), mix(s[2]), 255];
                    }
                }
            });
            n += 1;
        }
        n
    }

    /// Packs every face tile into one atlas image (cells of `res + 2` texels, border duplicated).
    pub(super) fn build_atlas(&self) -> Atlas {
        let res = self.tile_res as u32;
        let cell = res + 2;
        let n = self.faces.len().max(1) as u32;
        let cols = (n as f32).sqrt().ceil() as u32;
        let rows = n.div_ceil(cols);
        let (w, h) = (next_pow2(cols * cell), next_pow2(rows * cell));
        let mut image = RgbaImage::from_pixel(w, h, image::Rgba(WHITE));
        let mut cells = Vec::with_capacity(self.faces.len());
        for fi in 0..self.faces.len() {
            let (gx, gy) = (fi as u32 % cols, fi as u32 / cols);
            let (ox, oy) = (gx * cell, gy * cell);
            cells.push((ox + 1, oy + 1));
            let Some(tile) = self.face_paint.get(fi) else { continue };
            for j in 0..cell {
                for i in 0..cell {
                    let tx = (i.saturating_sub(1)).min(res - 1) as usize;
                    let ty = (j.saturating_sub(1)).min(res - 1) as usize;
                    image.put_pixel(ox + i, oy + j, image::Rgba(tile.get(tx, ty)));
                }
            }
        }
        Atlas { image, cells, res }
    }

    /// OBJ text plus, when any face is painted, the MTL and atlas PNG that go with it.
    pub(super) fn export(&self, name: &str) -> ModelExport {
        if !self.has_paint() {
            return ModelExport { obj: self.to_obj(name), mtl: None, png: None };
        }
        let atlas = self.build_atlas();
        let obj = self.to_obj_with(name, Some(&atlas));
        let mtl = format!("# Exported by GameStudio Modeler\nnewmtl gs_paint\nKd 1 1 1\nmap_Kd {name}.png\n");
        ModelExport { obj, mtl: Some(mtl), png: Some(atlas.image) }
    }

    /// Parses `text` and, when it points at an MTL with a `map_Kd` image next to `path`, restores
    /// the face tiles from that image.
    pub(super) fn from_obj_file(path: &Path, text: &str) -> Result<Self, String> {
        let (mut mesh, extras) = Self::from_obj_full(text)?;
        if let (Some(lib), Some(dir)) = (&extras.mtllib, path.parent()) {
            if let Ok(mtl) = std::fs::read_to_string(dir.join(lib)) {
                let tex = mtl.lines().find_map(|l| {
                    let l = l.trim();
                    let rest = l.strip_prefix("map_Kd")?;
                    rest.split_whitespace().last().map(|s| s.to_string())
                });
                if let Some(img) = tex.and_then(|t| image::open(dir.join(t)).ok()) {
                    mesh.bake_from_atlas(&img.to_rgba8(), &extras.face_vts);
                }
            }
        }
        Ok(mesh)
    }

    /// Resamples each face's UV rectangle of `img` into its tile and restores the corner uvs
    /// (relative to that rectangle) so the picture lands on the surface as it was saved.
    pub(super) fn bake_from_atlas(&mut self, img: &RgbaImage, face_vts: &[Vec<Option<[f32; 2]>>]) {
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        // (face, x0, y0, w, h, u0, v0, du, dv): image pixels (y down) plus the vt box (v up).
        let mut rects: Vec<(usize, f32, f32, f32, f32, f32, f32, f32, f32)> = Vec::new();
        for (fi, corners) in face_vts.iter().enumerate().take(self.faces.len()) {
            if corners.is_empty() || corners.iter().any(|c| c.is_none()) {
                continue;
            }
            let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for c in corners.iter().flatten() {
                u0 = u0.min(c[0]);
                u1 = u1.max(c[0]);
                v0 = v0.min(c[1]);
                v1 = v1.max(c[1]);
            }
            let (w, h) = ((u1 - u0) * iw, (v1 - v0) * ih);
            if w >= 1.0 && h >= 1.0 {
                rects.push((fi, u0 * iw, (1.0 - v1) * ih, w, h, u0, v0, u1 - u0, v1 - v0));
            }
        }
        if rects.is_empty() {
            return;
        }
        let mut widths: Vec<f32> = rects.iter().map(|r| r.3).collect();
        widths.sort_by(|a, b| a.total_cmp(b));
        let median = widths[widths.len() / 2];
        let res = *TILE_SIZES
            .iter()
            .min_by(|a, b| (**a as f32 - median).abs().total_cmp(&(**b as f32 - median).abs()))
            .unwrap_or(&DEFAULT_TILE_RES);
        self.set_tile_res(res);
        for (fi, x0, y0, w, h, u0, v0, du, dv) in rects {
            self.face_paint[fi].edit(|px, res| {
                for y in 0..res {
                    for x in 0..res {
                        let ax = (x0 + (x as f32 + 0.5) / res as f32 * w).floor().clamp(0.0, iw - 1.0) as u32;
                        let ay = (y0 + (y as f32 + 0.5) / res as f32 * h).floor().clamp(0.0, ih - 1.0) as u32;
                        let s = img.get_pixel(ax, ay).0;
                        px[y * res + x] = [s[0], s[1], s[2], 255];
                    }
                }
            });
            let uvs: Vec<[f32; 2]> = face_vts[fi].iter().flatten().map(|c| [(c[0] - u0) / du, (c[1] - v0) / dv]).collect();
            if uvs.len() == self.faces[fi].len() {
                self.face_uv[fi] = uvs;
            }
        }
    }

    /// Nearest front-facing face hit by a ray, with the hit point.
    pub(super) fn pick_surface(&self, origin: Vec3, dir: Vec3) -> Option<(usize, Vec3)> {
        let mut best: Option<(usize, Vec3, f32)> = None;
        for fi in 0..self.faces.len() {
            let Some(frame) = self.face_frame(fi) else { continue };
            let n = self.face_normal(fi);
            let denom = n.dot(dir);
            if denom >= -1e-6 {
                continue;
            }
            let t = (frame.center - origin).dot(n) / denom;
            if t <= 0.0 || best.is_some_and(|(_, _, bt)| t >= bt) {
                continue;
            }
            let p = origin + dir * t;
            let poly: Vec<Pos2> = self.faces[fi].iter().map(|&vi| frame.plane_2d(self.verts[vi])).collect();
            if point_in_poly(frame.plane_2d(p), &poly) {
                best = Some((fi, p, t));
            }
        }
        best.map(|(fi, p, _)| (fi, p))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PaintTool {
    Brush,
    FillFace,
    FillPart,
    Pick,
}

pub(super) struct PaintStroke {
    last: Pos2,
    erase: bool,
    undo_pushed: bool,
    painted: bool,
}

pub(super) struct PaintState {
    pub(super) tool: PaintTool,
    pub(super) color: Color32,
    pub(super) recent: Vec<Color32>,
    pub(super) radius: f32,
    pub(super) opacity: f32,
    pub(super) soft: bool,
    stroke: Option<PaintStroke>,
    tex_choice: String,
    tex_tiles: f32,
    /// Project root and its image files, refreshed by the left panel each frame.
    pub(super) root: PathBuf,
    textures: Vec<String>,
}

impl Default for PaintState {
    fn default() -> Self {
        Self {
            tool: PaintTool::Brush,
            color: rgb_u32(PICO8[8]),
            recent: Vec::new(),
            radius: 0.15,
            opacity: 1.0,
            soft: false,
            stroke: None,
            tex_choice: "checker".into(),
            tex_tiles: 1.0,
            root: PathBuf::new(),
            textures: Vec::new(),
        }
    }
}

fn rgb_u32(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

impl PaintState {
    pub(super) fn cancel_stroke(&mut self) {
        self.stroke = None;
    }

    fn use_color(&mut self, c: Color32) {
        self.color = c;
    }

    fn remember(&mut self, c: Color32) {
        self.recent.retain(|&r| r != c);
        self.recent.insert(0, c);
        self.recent.truncate(MAX_RECENT);
    }

    /// Image files under `<root>/assets`, as `assets/...` paths.
    pub(super) fn refresh_textures(&mut self) {
        let mut out = Vec::new();
        fn walk(dir: &Path, root: &Path, depth: u32, out: &mut Vec<String>) {
            if depth > 3 {
                return;
            }
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, root, depth + 1, out);
                } else if matches!(crate::assets::ext_of(&p.to_string_lossy()).as_str(), "png" | "jpg" | "jpeg") {
                    if let Ok(rel) = p.strip_prefix(root) {
                        out.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        walk(&self.root.join("assets"), &self.root, 0, &mut out);
        out.sort();
        self.textures = out;
    }

    fn load_texture(&self) -> Result<RgbaImage, String> {
        match self.tex_choice.as_str() {
            "checker" => Ok(RgbaImage::from_fn(8, 8, |x, y| {
                if (x / 4 + y / 4) % 2 == 0 {
                    image::Rgba([235, 235, 235, 255])
                } else {
                    image::Rgba([170, 170, 178, 255])
                }
            })),
            "grid" => Ok(RgbaImage::from_fn(16, 16, |x, y| {
                if x == 0 || y == 0 {
                    image::Rgba([150, 150, 160, 255])
                } else {
                    image::Rgba([240, 240, 240, 255])
                }
            })),
            name => image::open(self.root.join(name)).map(|i| i.to_rgba8()).map_err(|e| format!("can't load {name}: {e}")),
        }
    }
}

fn swatch(ui: &mut egui::Ui, col: Color32, size: f32, active: bool, help: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, col);
    let stroke = if active { Stroke::new(2.0_f32, ACCENT()) } else { Stroke::new(1.0_f32, BORDER()) };
    ui.painter().rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
    tip(resp, help).clicked()
}

fn small_btn(ui: &mut egui::Ui, label: &str, help: &str, active: bool, enabled: bool, width: f32) -> bool {
    let col = if !enabled {
        DIM()
    } else if active {
        BG()
    } else {
        TEXT()
    };
    let b = egui::Button::new(egui::RichText::new(label).font(ui_font(14.0)).color(col))
        .fill(if active { ACCENT() } else { PANEL_HI() })
        .min_size(Vec2::new(width, 26.0));
    tip(ui.add_enabled(enabled, b), help).clicked()
}

impl Modeler {
    /// World-space ray through a screen position (inverse of `project`).
    fn screen_ray(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> (Vec3, Vec3) {
        let (cam, forward, right, up) = *basis;
        let focal = rect.width().min(rect.height()) * 0.95;
        let c = rect.center();
        let dir = forward + right * ((pos.x - c.x) / focal) - up * ((pos.y - c.y) / focal);
        (cam, dir.normalize_or_zero())
    }

    fn surface_at(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<(usize, Vec3)> {
        let (o, d) = self.screen_ray(pos, rect, basis);
        self.mesh.pick_surface(o, d)
    }

    /// The hit point and normal repeated across every enabled symmetry axis (and combinations).
    /// A point on a symmetry plane is listed once, so dabs on the seam aren't applied twice.
    fn sym_points(&self, p: Vec3, n: Vec3) -> Vec<(Vec3, Vec3)> {
        sym_images(p, &self.sym_axes()).into_iter().map(|(q, m)| (q, mirror_mask(n, m))).collect()
    }

    fn paint_dab(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), erase: bool, soft: bool) {
        let Some((fi, p)) = self.surface_at(pos, rect, basis) else { return };
        if self.paint.stroke.as_ref().is_some_and(|s| !s.undo_pushed) {
            self.push_undo();
            if let Some(s) = self.paint.stroke.as_mut() {
                s.undo_pushed = true;
            }
        }
        let n = self.mesh.face_normal(fi);
        let col = if erase { WHITE } else { from_c32(self.paint.color) };
        let (radius, opacity) = (self.paint.radius, self.paint.opacity);
        for (pp, nn) in self.sym_points(p, n) {
            self.mesh.paint_sphere(pp, nn, radius, col, opacity, soft);
        }
        if let Some(s) = self.paint.stroke.as_mut() {
            s.painted = true;
        }
    }

    fn eyedrop(&mut self, hit: Option<(usize, Vec3)>) {
        let Some((fi, p)) = hit else {
            self.status = "pick: no face under the cursor".into();
            return;
        };
        let (Some(map), Some(tile)) = (self.mesh.face_map(fi), self.mesh.face_paint.get(fi)) else { return };
        let Some((u, v)) = map.uv_at(p) else { return };
        let c = to_c32(tile.sample_uv(u, v));
        self.paint.use_color(c);
        self.status = format!("picked color #{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
    }

    fn fill_with_current(&mut self, faces: Vec<usize>, what: &str) {
        if faces.is_empty() {
            return;
        }
        self.push_undo();
        let faces = self.expand_faces_sym(&faces);
        let col = from_c32(self.paint.color);
        let n = self.mesh.fill_faces(&faces, col);
        let c = self.paint.color;
        self.paint.remember(c);
        self.status = format!("filled {n} face(s) ({what})");
    }

    /// Shift+F: fills every selected face with the current color.
    pub(super) fn color_selected_faces(&mut self) {
        let faces = if self.sel_all { (0..self.mesh.faces.len()).collect() } else { self.selected_faces_vec() };
        if faces.is_empty() {
            self.status = "color faces: select faces first (Face mode, 1)".into();
            return;
        }
        self.fill_with_current(faces, "selected");
    }

    /// Shift+T / buttons: bakes the chosen texture into the selected faces (or their whole parts).
    pub(super) fn apply_texture(&mut self, whole_part: bool) {
        let mut faces = if self.sel_all { (0..self.mesh.faces.len()).collect() } else { self.selected_faces_vec() };
        if faces.is_empty() {
            self.status = "apply texture: select faces first (Face mode, 1)".into();
            return;
        }
        if whole_part {
            faces = self.mesh.connected_faces_multi(&faces);
        }
        let img = match self.paint.load_texture() {
            Ok(i) => i,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        self.push_undo();
        let faces = self.expand_faces_sym(&faces);
        let n = self.mesh.bake_image(&faces, &img, self.paint.tex_tiles);
        self.status = format!("applied {} to {n} face(s)", self.paint.tex_choice);
    }

    pub(super) fn set_paint_tool(&mut self, tool: PaintTool) {
        self.paint.tool = tool;
        self.status = match tool {
            PaintTool::Brush => "paint tool: Brush".into(),
            PaintTool::FillFace => "paint tool: Fill face".into(),
            PaintTool::FillPart => "paint tool: Fill part".into(),
            PaintTool::Pick => "paint tool: Pick color".into(),
        };
    }

    /// `[` / `]` in Paint mode.
    pub(super) fn adjust_paint_radius(&mut self, up: bool) {
        let f = if up { 1.15_f32 } else { 1.0 / 1.15 };
        self.paint.radius = (self.paint.radius * f).clamp(0.02, 2.0);
        self.status = format!("paint radius: {:.2}", self.paint.radius);
    }

    /// LMB handling in Paint mode: brush strokes, fills and the eyedropper (Alt+Click).
    pub(super) fn handle_paint_input(&mut self, ui: &egui::Ui, rect: Rect, resp: &egui::Response, basis: &(Vec3, Vec3, Vec3, Vec3)) {
        let (shift, ctrl, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.ctrl || i.modifiers.command, i.modifiers.alt));
        let (pressed, down) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        let pos = resp.hover_pos().or_else(|| resp.interact_pointer_pos());

        if pressed && resp.hovered() {
            let Some(pos) = pos else { return };
            if alt || self.paint.tool == PaintTool::Pick {
                let hit = self.surface_at(pos, rect, basis);
                self.eyedrop(hit);
                return;
            }
            match self.paint.tool {
                PaintTool::Brush => {
                    self.paint.stroke = Some(PaintStroke { last: pos, erase: ctrl, undo_pushed: false, painted: false });
                    self.paint_dab(pos, rect, basis, ctrl, shift != self.paint.soft);
                }
                PaintTool::FillFace => {
                    if let Some((fi, _)) = self.surface_at(pos, rect, basis) {
                        self.fill_with_current(vec![fi], "face");
                    }
                }
                PaintTool::FillPart => {
                    if let Some((fi, _)) = self.surface_at(pos, rect, basis) {
                        let part = self.mesh.connected_faces(fi);
                        self.fill_with_current(part, "part");
                    }
                }
                PaintTool::Pick => {}
            }
            ui.ctx().request_repaint();
            return;
        }

        if let Some(st) = self.paint.stroke.take() {
            if down {
                if let Some(cur) = pos {
                    let dist = st.last.distance(cur);
                    let steps = ((dist / 3.0).ceil() as usize).clamp(1, 300);
                    let (last, erase) = (st.last, st.erase);
                    self.paint.stroke = Some(st);
                    for s in 1..=steps {
                        let p = last.lerp(cur, s as f32 / steps as f32);
                        self.paint_dab(p, rect, basis, erase, shift != self.paint.soft);
                    }
                    if let Some(s) = self.paint.stroke.as_mut() {
                        s.last = cur;
                    }
                } else {
                    self.paint.stroke = Some(st);
                }
                ui.ctx().request_repaint();
            } else if st.painted && !st.erase {
                let c = self.paint.color;
                self.paint.remember(c);
                self.status = "painted stroke".into();
            }
        }
    }

    /// Ring showing the brush footprint under the cursor (and its symmetric twins).
    pub(super) fn draw_paint_overlay(&self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) {
        let Some(hp) = self.last_hover_pos else { return };
        let (ctrl, alt) = ui.input(|i| (i.modifiers.ctrl || i.modifiers.command, i.modifiers.alt));
        let Some((fi, p)) = self.surface_at(hp, rect, basis) else {
            painter.circle_filled(hp, 2.0_f32, with_alpha(TEXT(), 160));
            return;
        };
        let n = self.mesh.face_normal(fi);
        let brush = self.paint.tool == PaintTool::Brush && !alt;
        let ring = if ctrl { RED() } else if alt || self.paint.tool == PaintTool::Pick { CYAN() } else { self.paint.color };
        let outline = Stroke::new(1.0_f32, with_alpha(Color32::BLACK, 200));
        for (pp, nn) in self.sym_points(p, n) {
            // Ring drawn in the plane of the hit normal so it hugs the surface.
            let t = nn.cross(if nn.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize_or_zero();
            let b = nn.cross(t).normalize_or_zero();
            let mut pts: Vec<Pos2> = Vec::new();
            let r = if brush { self.paint.radius } else { 0.02 };
            for k in 0..28 {
                let a = k as f32 / 28.0 * TAU;
                let w = pp + (t * a.cos() + b * a.sin()) * r;
                if let Some((sp, _)) = self.project(w, rect, basis) {
                    pts.push(sp);
                }
            }
            if pts.len() > 2 {
                painter.add(Shape::closed_line(pts.clone(), Stroke::new(3.0_f32, with_alpha(Color32::BLACK, 150))));
                painter.add(Shape::closed_line(pts, Stroke::new(1.5_f32, ring)));
            }
            if let Some((sp, _)) = self.project(pp, rect, basis) {
                painter.circle_stroke(sp, 2.5_f32, outline);
                painter.circle_filled(sp, 1.5_f32, ring);
            }
        }
    }

    pub(super) fn draw_paint_controls(&mut self, ui: &mut egui::Ui) {
        let full_w = ui.available_width().max(80.0);
        let half_w = ((full_w - 6.0) * 0.5).max(60.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let mut c = self.paint.color;
            if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed() {
                self.paint.use_color(c);
            }
            ui.label(
                egui::RichText::new(format!("#{:02x}{:02x}{:02x}", self.paint.color.r(), self.paint.color.g(), self.paint.color.b()))
                    .font(mono_font(14.0))
                    .color(TEXT()),
            );
        });
        ui.add_space(2.0);
        let sw = ((full_w - 3.0 * 7.0) / 8.0).clamp(14.0, 30.0);
        for row in PICO8.chunks(8) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                for &c in row {
                    let col = rgb_u32(c);
                    if swatch(ui, col, sw, self.paint.color == col, &format!("PICO-8 color #{c:06x}")) {
                        self.paint.use_color(col);
                    }
                }
            });
        }
        ui.add_space(2.0);
        ui.label(egui::RichText::new("Recent").font(ui_font(14.0)).color(DIM()));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(3.0);
            for i in 0..MAX_RECENT {
                match self.paint.recent.get(i).copied() {
                    Some(col) => {
                        if swatch(ui, col, sw, self.paint.color == col, "Recently used color") {
                            self.paint.use_color(col);
                        }
                    }
                    None => {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(sw), Sense::hover());
                        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
                    }
                }
            }
        });
        ui.add_space(4.0);

        let tools = [
            (PaintTool::Brush, "Brush (B)", "Drag to paint. Shift: toggle soft edge, Ctrl: erase to white, Alt+Click: pick color"),
            (PaintTool::FillFace, "Fill Face (F)", "Click a face to fill it with the current color"),
            (PaintTool::FillPart, "Fill Part (G)", "Click to fill every face connected to the clicked face"),
            (PaintTool::Pick, "Pick (V)", "Click a face to pick its color (also Alt+Click with any tool)"),
        ];
        for pair in tools.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for &(tool, label, help) in pair {
                    if small_btn(ui, label, help, self.paint.tool == tool, true, half_w) {
                        self.set_paint_tool(tool);
                    }
                }
            });
            ui.add_space(2.0);
        }
        ui.add_space(2.0);
        ui.add(egui::Slider::new(&mut self.paint.radius, 0.02..=2.0).logarithmic(true).text("Radius"));
        ui.add(egui::Slider::new(&mut self.paint.opacity, 0.05..=1.0).text("Opacity"));
        ui.checkbox(&mut self.paint.soft, "Soft edge");
        ui.label(egui::RichText::new("[ / ]: radius | Sym X/Y/Z mirror strokes").font(ui_font(14.0)).color(DIM()));
        ui.add_space(4.0);

        ui.label(egui::RichText::new("Tile resolution (texels per face)").font(ui_font(14.0)).color(DIM()));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let w = ((full_w - 12.0) / 3.0).max(40.0);
            for res in TILE_SIZES {
                let label = format!("{res}px");
                if small_btn(ui, &label, "Resolution of each face tile (resamples existing paint)", self.mesh.tile_res == res, true, w) {
                    if self.mesh.tile_res != res {
                        self.push_undo();
                        self.mesh.set_tile_res(res);
                        self.status = format!("tile resolution {res}px");
                    }
                }
            }
        });
        ui.add_space(4.0);

        let has_face = !self.sel_faces.is_empty() || self.sel_all || self.sel_face.is_some_and(|fi| fi < self.mesh.faces.len());
        if small_btn(ui, "Color selected (Shift+F)", "Fill all selected faces with the current color (select faces in Face mode, 1)", false, has_face, full_w) {
            self.color_selected_faces();
        }
        ui.add_space(2.0);
        if small_btn(ui, "Clear selected paint", "Reset the selected faces back to unpainted white", false, has_face, full_w) {
            let white = [255u8; 4];
            let faces = if self.sel_all { (0..self.mesh.faces.len()).collect() } else { self.selected_faces_vec() };
            self.push_undo();
            let faces = self.expand_faces_sym(&faces);
            let n = self.mesh.fill_faces(&faces, white);
            self.status = format!("cleared paint on {n} face(s)");
        }
        ui.add_space(6.0);

        ui.label(egui::RichText::new("Texture").font(ui_font(14.0)).color(DIM()));
        let current = self.paint.tex_choice.clone();
        egui::ComboBox::from_id_salt("modeler_paint_texture")
            .selected_text(current)
            .width((full_w - 4.0).max(80.0))
            .show_ui(ui, |ui| {
                for name in ["checker", "grid"] {
                    ui.selectable_value(&mut self.paint.tex_choice, name.to_string(), name);
                }
                for name in self.paint.textures.clone() {
                    ui.selectable_value(&mut self.paint.tex_choice, name.clone(), name);
                }
            });
        ui.add(egui::Slider::new(&mut self.paint.tex_tiles, 1.0..=8.0).step_by(1.0).text("Tiles"));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if small_btn(ui, "To faces (Shift+T)", "Bake the texture into the selected faces (nearest filter, repeated by Tiles)", false, has_face, half_w) {
                self.apply_texture(false);
            }
            if small_btn(ui, "To part", "Bake the texture into every face connected to the selection", false, has_face, half_w) {
                self.apply_texture(true);
            }
        });
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new("Paint is saved as <name>.png + .mtl next to the OBJ")
                .font(ui_font(14.0))
                .color(DIM()),
        );
    }

    /// Short hint line for the viewport footer.
    pub(super) fn paint_hint(&self) -> &'static str {
        "LMB Paint | Shift Soft | Ctrl Erase | Alt+Click Pick | B/F/G/V Tool | [ / ] Radius | Shift+F Color selected | Shift+T Texture | 1-5 Mode"
    }
}

impl SoftBuf {
    /// Like `fill_triangle` but samples `tile` with affine (screen-space) texel coordinates,
    /// multiplied by the flat `shade` and optionally blended toward a highlight tint.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_triangle_tex(
        &mut self,
        v0: (f32, f32, f32),
        v1: (f32, f32, f32),
        v2: (f32, f32, f32),
        t0: (f32, f32),
        t1: (f32, f32),
        t2: (f32, f32),
        tile: &FaceTile,
        shade: f32,
        tint: Option<(Color32, f32)>,
    ) {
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
        let res = tile.res() as i32;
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
                        let idx = y as usize * self.w + x as usize;
                        if z >= self.depth[idx] {
                            continue;
                        }
                        let u = w0 * t0.0 + w1 * t1.0 + w2 * t2.0;
                        let v = w0 * t0.1 + w1 * t1.1 + w2 * t2.1;
                        let tx = (u.floor() as i32).clamp(0, res - 1) as usize;
                        let ty = (v.floor() as i32).clamp(0, res - 1) as usize;
                        let mut col = scale_color(to_c32(tile.get(tx, ty)), shade);
                        if let Some((tc, amt)) = tint {
                            col = mix_color(col, tc, amt);
                        }
                        self.depth[idx] = z;
                        self.pixels[idx] = col;
                    }
                }
            }
        }
    }
}

impl Modeler {
    /// Draws one painted face into the software viewport buffer. `pts` are buffer-space vertices.
    pub(super) fn draw_painted_face(
        &self,
        buf: &mut SoftBuf,
        fi: usize,
        pts: &[(f32, f32, f32)],
        shade: f32,
        tint: Option<(Color32, f32)>,
    ) -> bool {
        let Some(tile) = self.mesh.face_paint.get(fi) else { return false };
        if tile.is_white() {
            return false;
        }
        if let Some(c) = tile.uniform() {
            let mut col = scale_color(to_c32(c), shade);
            if let Some((tc, amt)) = tint {
                col = mix_color(col, tc, amt);
            }
            for i in 1..(pts.len() - 1) {
                buf.fill_triangle(pts[0], pts[i], pts[i + 1], col);
            }
            return true;
        }
        let r = tile.res() as f32;
        let uvs: Vec<(f32, f32)> = self.mesh.corner_uvs(fi).iter().map(|uv| (uv[0] * r, (1.0 - uv[1]) * r)).collect();
        if uvs.len() != pts.len() {
            return false;
        }
        for i in 1..(pts.len() - 1) {
            buf.fill_triangle_tex(pts[0], pts[i], pts[i + 1], uvs[0], uvs[i], uvs[i + 1], tile, shade, tint);
        }
        true
    }

    /// Writes `<name>.obj` (and `<name>.mtl` + `<name>.png` when painted) into `dir`.
    /// Returns whether paint files were written.
    pub(super) fn write_model_files(&self, dir: &Path, name: &str) -> Result<bool, String> {
        let ex = self.mesh.export(name);
        std::fs::write(dir.join(format!("{name}.obj")), ex.obj).map_err(|e| e.to_string())?;
        if let (Some(mtl), Some(png)) = (ex.mtl, ex.png) {
            std::fs::write(dir.join(format!("{name}.mtl")), mtl).map_err(|e| e.to_string())?;
            png.save(dir.join(format!("{name}.png"))).map_err(|e| e.to_string())?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Paint files from an earlier painted save of `name` that still sit next to its OBJ. An
    /// unpainted save writes an OBJ without `mtllib`, so the engine and the loader never read
    /// them; they are only reported, never deleted.
    pub(super) fn stale_paint_files(dir: &Path, name: &str) -> Vec<String> {
        ["png", "mtl"].iter().map(|e| format!("{name}.{e}")).filter(|f| dir.join(f).exists()).collect()
    }

    /// `--action "modeler paint resave test"`: recolors the front face of the demo model.
    pub fn debug_repaint(&mut self) {
        self.mesh.fill_faces(&[0], from_c32(rgb_u32(PICO8[11])));
    }

    /// `--action "modeler paint test"`: a cube with solid colors, a brush stroke and a texture.
    pub(super) fn debug_paint_scene(&mut self) {
        self.mesh = EditMesh::cube();
        self.mode = EditMode::Paint;
        self.paint.tool = PaintTool::Brush;
        self.sel_all = false;
        self.sel_faces.clear();
        self.sel_face = None;
        // Cube faces: 0 +Z, 1 -Z, 2 +X, 3 -X, 4 +Y, 5 -Y.
        self.mesh.fill_faces(&[0], from_c32(rgb_u32(PICO8[8])));
        self.mesh.fill_faces(&[2], from_c32(rgb_u32(PICO8[12])));
        self.mesh.fill_faces(&[3], from_c32(rgb_u32(PICO8[11])));
        self.mesh.fill_faces(&[1], from_c32(rgb_u32(PICO8[10])));
        // Checker texture on the top face.
        self.paint.tex_choice = "checker".into();
        if let Ok(img) = self.paint.load_texture() {
            self.mesh.bake_image(&[4], &img, 2.0);
        }
        // A diagonal brush stroke across the front and right faces.
        let col = from_c32(rgb_u32(PICO8[7]));
        for k in 0..=24 {
            let t = k as f32 / 24.0;
            let p = vec3(0.5 - t * 0.35, 0.15 + t * 0.7, 0.5);
            self.mesh.paint_sphere(p, Vec3::Z, 0.09, col, 1.0, false);
        }
        let col = from_c32(rgb_u32(PICO8[2]));
        for k in 0..=16 {
            let t = k as f32 / 16.0;
            let p = vec3(0.5, 0.2 + t * 0.2, 0.4 - t * 0.35);
            self.mesh.paint_sphere(p, Vec3::X, 0.1, col, 1.0, true);
        }
        self.paint.recent = vec![rgb_u32(PICO8[2]), rgb_u32(PICO8[7]), rgb_u32(PICO8[12])];
        self.paint.color = rgb_u32(PICO8[9]);
        self.name = "paint_demo".into();
        self.yaw = 0.8;
        self.pitch = 0.5;
        self.dist = 3.0;
    }
}

impl Modeler {
    /// `--action "modeler paint rotate test"`: the painted demo cube turned 90 degrees and with its
    /// top face dragged sideways and up, so the picture has to follow and stretch with the surface.
    pub(super) fn debug_paint_rotate_scene(&mut self) {
        self.debug_paint_scene();
        self.mesh.rotate_y_90();
        self.mesh.move_face(4, vec3(0.3, 0.35, 0.25));
        self.mesh.scale_face(5, 0.6);
        self.mode = EditMode::Face;
        self.name = "paint_rotate".into();
        self.status = "paint rotate test: rotated 90, top face moved, bottom face scaled".into();
    }
}

#[cfg(test)]
mod paint_tests {
    use super::*;

    const RED: [u8; 4] = [255, 0, 77, 255];
    const BLUE: [u8; 4] = [41, 173, 255, 255];

    fn assert_synced(m: &EditMesh) {
        assert_eq!(m.face_paint.len(), m.faces.len(), "face_paint out of sync with faces");
        assert!(m.face_paint.iter().all(|t| t.res() == m.tile_res));
        assert_eq!(m.face_uv.len(), m.faces.len(), "face_uv out of sync with faces");
        for (f, uv) in m.faces.iter().zip(&m.face_uv) {
            assert_eq!(uv.len(), f.len(), "corner uv count differs from corner count");
        }
    }

    fn painted_cube() -> EditMesh {
        let mut m = EditMesh::cube();
        m.fill_faces(&[4], RED);
        m
    }

    #[test]
    fn new_meshes_are_white_and_in_sync() {
        for m in [EditMesh::cube(), EditMesh::sphere(8, 5), EditMesh::cylinder(6), EditMesh::capsule(8, 2), EditMesh::ramp()] {
            assert_synced(&m);
            assert!(!m.has_paint());
        }
    }

    #[test]
    fn extrude_and_inset_inherit_the_source_tile() {
        let mut m = painted_cube();
        m.extrude_face(4, 0.3);
        assert_synced(&m);
        assert_eq!(m.faces.len(), 10);
        assert!(m.face_paint[4..].iter().filter(|t| t.uniform() == Some(RED)).count() == 5);
        assert!(m.face_paint[6].is_white() || m.face_paint[6].uniform().is_some());
        let mut m = painted_cube();
        m.inset_face(4, 0.6);
        assert_synced(&m);
        assert_eq!(m.face_paint.iter().filter(|t| t.uniform() == Some(RED)).count(), 5);
    }

    #[test]
    fn subdivide_keeps_paint() {
        let mut m = painted_cube();
        m.subdivide_all();
        assert_synced(&m);
        assert_eq!(m.faces.len(), 24);
        assert_eq!(m.face_paint.iter().filter(|t| t.uniform() == Some(RED)).count(), 4);
        let mut m = painted_cube();
        m.subdivide_face(4);
        assert_synced(&m);
        assert_eq!(m.faces.len(), 9);
        assert_eq!(m.face_paint.iter().filter(|t| t.uniform() == Some(RED)).count(), 4);
    }

    #[test]
    fn bevel_keeps_paint_in_sync() {
        let mut m = painted_cube();
        assert!(m.bevel_faces(&[4], 0.1));
        assert_synced(&m);
        assert_eq!(m.faces.len(), 10);
        assert_eq!(m.face_paint.iter().filter(|t| t.uniform() == Some(RED)).count(), 5);
        let mut m = painted_cube();
        let corner = m.faces[4][0];
        let created = m.bevel_verts(&[corner], 0.1);
        assert!(!created.is_empty());
        assert_synced(&m);
        assert_eq!(m.faces.len(), 7);
        assert_eq!(m.face_paint[4].uniform(), Some(RED));
    }

    #[test]
    fn delete_and_pinch_drop_tiles() {
        let mut m = painted_cube();
        m.delete_face(4);
        assert_synced(&m);
        assert_eq!(m.faces.len(), 5);
        assert!(!m.has_paint());
        let mut m = painted_cube();
        m.pinch_face_to_point(0);
        assert_synced(&m);
        let mut m = painted_cube();
        m.delete_part(0);
        assert_synced(&m);
        assert!(m.faces.is_empty());
    }

    #[test]
    fn duplicate_and_mirror_copy_tiles() {
        let mut m = painted_cube();
        let seed = m.duplicate_part(0).unwrap();
        assert_synced(&m);
        assert_eq!(m.faces.len(), 12);
        assert_eq!(m.face_paint[seed + 4].uniform(), Some(RED));
        let mut m = painted_cube();
        m.mirror_x_copy();
        assert_synced(&m);
        assert_eq!(m.face_paint[10].uniform(), Some(RED));
        let mut m = painted_cube();
        m.auto_mirror_x();
        assert_synced(&m);
        assert_eq!(m.face_paint.iter().filter(|t| t.uniform() == Some(RED)).count(), 2);
    }

    #[test]
    fn other_ops_keep_sync() {
        let mut m = painted_cube();
        m.append_mesh(EditMesh::sphere(8, 5), vec3(2.0, 0.0, 0.0));
        assert_synced(&m);
        m.weld_vertices(0.001);
        assert_synced(&m);
        m.merge_by_distance(0.001);
        assert_synced(&m);
        m.flip_normals();
        assert_synced(&m);
        m.recalc_normals_outward();
        assert_synced(&m);
        m.faces.truncate(3);
        m.sync_face_attrs();
        assert_synced(&m);
        m.set_tile_res(32);
        assert_synced(&m);
        assert_eq!(m.face_paint[0].res(), 32);
    }

    #[test]
    fn collapsing_ops_drop_tiles_with_their_faces() {
        // A triangle whose corners all merge collapses and must take its tile with it.
        let mut m = EditMesh::from_parts(
            vec![vec3(0.0, 0.0, 0.0), vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), vec3(0.001, 0.0, 0.0), vec3(0.0, 0.001, 0.0)],
            vec![vec![0, 1, 2], vec![0, 3, 4]],
        );
        m.fill_faces(&[0], RED);
        m.fill_faces(&[1], BLUE);
        assert_eq!(m.merge_by_distance(0.01), 2);
        assert_synced(&m);
        assert_eq!(m.faces.len(), 1);
        assert_eq!(m.face_paint[0].uniform(), Some(RED));
    }

    /// Fraction of texels of `t` equal to `c`.
    fn share(t: &FaceTile, c: [u8; 4]) -> f32 {
        let r = t.res();
        let n = (0..r * r).filter(|i| t.get(i % r, i / r) == c).count();
        n as f32 / (r * r) as f32
    }

    fn paint_front_quadrants(m: &mut EditMesh) -> [[u8; 4]; 4] {
        // Quadrant colours in tile space: [top-left, top-right, bottom-left, bottom-right].
        let cols = [RED, BLUE, [0, 228, 54, 255], [255, 236, 39, 255]];
        m.face_paint[0].edit(|px, res| {
            for y in 0..res {
                for x in 0..res {
                    px[y * res + x] = cols[(y >= res / 2) as usize * 2 + (x >= res / 2) as usize];
                }
            }
        });
        cols
    }

    #[test]
    fn subdivide_face_children_sample_their_own_quadrant() {
        let mut m = EditMesh::cube();
        let cols = paint_front_quadrants(&mut m);
        m.subdivide_face(0);
        assert_synced(&m);
        assert_eq!(m.faces.len(), 9);
        // Each fan triangle only covers part of the picture, so it shows at most two of the four
        // quadrant colours; a whole-tile copy would show all four.
        for fi in 5..9 {
            let covered = cols.iter().filter(|&&c| share(&m.face_paint[fi], c) > 0.05).count();
            assert!(covered <= 2, "child {fi} shows {covered} colours, tile was not resampled");
        }
    }

    #[test]
    fn subdivide_all_quads_give_one_quadrant_each() {
        let mut m = EditMesh::cube();
        let cols = paint_front_quadrants(&mut m);
        m.subdivide_all();
        assert_synced(&m);
        assert_eq!(m.faces.len(), 24);
        // The four children of the front face (parent 0) come first and sit at x/y = +-0.25.
        let mut found = [false; 4];
        for fi in 0..4 {
            let c = m.face_center(fi);
            assert!(c.z > 0.4, "child {fi} is not on the front face");
            let want = match (c.x > 0.0, c.y > 0.5) {
                (false, true) => 0,
                (true, true) => 1,
                (false, false) => 2,
                (true, false) => 3,
            };
            assert!(share(&m.face_paint[fi], cols[want]) > 0.95, "child {fi} is not its own quadrant");
            found[want] = true;
        }
        assert!(found.iter().all(|&f| f));
    }

    #[test]
    fn uniform_tiles_stay_uniform_through_resampling() {
        let mut m = painted_cube();
        m.subdivide_all();
        assert_synced(&m);
        assert_eq!(m.face_paint.iter().filter(|t| t.uniform() == Some(RED)).count(), 4);
        assert_eq!(m.face_paint.iter().filter(|t| t.is_white()).count(), 20);
        assert!(m.inset_face(0, 0.5).is_some());
        assert!(m.face_paint.iter().all(|t| t.uniform().is_some()));
    }

    #[test]
    fn inset_keeps_the_picture_in_place() {
        let mut m = EditMesh::cube();
        let cols = paint_front_quadrants(&mut m);
        m.inset_face(0, 0.5).unwrap();
        assert_synced(&m);
        // The inner face spans the middle half of the parent, so it still shows all four quadrants
        // in equal shares instead of the full-size picture squashed in.
        for c in cols {
            let s = share(&m.face_paint[0], c);
            assert!((s - 0.25).abs() < 0.1, "inner face share {s}");
        }
    }

    #[test]
    fn extrude_sides_stretch_the_border_texels() {
        let mut m = EditMesh::cube();
        let cols = paint_front_quadrants(&mut m);
        m.extrude_face(0, 0.5).unwrap();
        assert_synced(&m);
        // Cap keeps the picture. The side above the parent's top edge (+Y side) carries the top
        // row of the picture: only the two top-quadrant colours.
        assert!(share(&m.face_paint[0], cols[2]) > 0.2);
        let top = (6..10).find(|&fi| m.face_center(fi).y > 0.9).unwrap();
        assert!(share(&m.face_paint[top], cols[0]) + share(&m.face_paint[top], cols[1]) > 0.95);
    }

    #[test]
    fn flipping_a_face_keeps_the_picture() {
        // Intentional change: flipping used to mirror the tile because the planar frame was
        // re-derived from the new normal. With stored corner uvs the uvs reverse with the corners
        // and the tile stays, so every corner keeps its texel.
        let mut m = EditMesh::plane();
        m.face_paint[0].edit(|px, res| {
            for y in 0..res {
                for x in 0..res {
                    px[y * res + x] = if x < res / 2 { RED } else { BLUE };
                }
            }
        });
        let before = corner_colors(&m, 0);
        let tile_before = m.face_paint[0].get(0, 0);
        m.flip_face_winding(0);
        assert_synced(&m);
        assert_eq!(m.face_paint[0].get(0, 0), tile_before);
        let after = corner_colors(&m, 0);
        let mut want = before.clone();
        want.reverse();
        assert_eq!(after, want, "corners must keep their colors when the winding reverses");
        assert_eq!(before.iter().filter(|&&c| c == RED).count(), 2);
    }

    #[test]
    fn planar_mapping_corner_lands_on_tile_corner() {
        let m = EditMesh::cube();
        let res = m.tile_res;
        // Front face (+Z): tangent +X, bitangent +Y.
        let frame = m.face_frame(0).unwrap();
        let (u, v) = frame.uv(vec3(-0.5, 0.0, 0.5));
        assert!(u.abs() < 1e-4 && v.abs() < 1e-4);
        assert_eq!(tile_xy(u, v, res), (0, res - 1));
        let (u, v) = frame.uv(vec3(0.5, 1.0, 0.5));
        assert!((u - 1.0).abs() < 1e-4 && (v - 1.0).abs() < 1e-4);
        assert_eq!(tile_xy(u, v, res), (res - 1, 0));
        // The mapping is invertible.
        let w = frame.world(0.25, 0.75);
        let (u, v) = frame.uv(w);
        assert!((u - 0.25).abs() < 1e-4 && (v - 0.75).abs() < 1e-4);
        // Every face of every primitive covers the full [0, 1] range.
        for fi in 0..m.faces.len() {
            let fr = m.face_frame(fi).unwrap();
            let us: Vec<f32> = m.faces[fi].iter().map(|&vi| fr.uv(m.verts[vi]).0).collect();
            assert!(us.iter().cloned().fold(f32::MAX, f32::min).abs() < 1e-4);
            assert!((us.iter().cloned().fold(f32::MIN, f32::max) - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn brush_crosses_edges_but_not_to_the_back() {
        let mut m = EditMesh::cube();
        // On the top/front edge, hit coming from the front face.
        let touched = m.paint_sphere(vec3(0.0, 1.0, 0.5), Vec3::Z, 0.2, RED, 1.0, false);
        assert!(touched >= 2, "expected the stroke to reach the neighbouring top face");
        assert!(!m.face_paint[0].is_white());
        assert!(!m.face_paint[4].is_white());
        assert!(m.face_paint[1].is_white(), "back face must stay untouched");
        assert!(m.face_paint[5].is_white());
    }

    #[test]
    fn ray_pick_finds_the_front_face() {
        let m = EditMesh::cube();
        let hit = m.pick_surface(vec3(0.1, 0.5, 4.0), vec3(0.0, 0.0, -1.0)).unwrap();
        assert_eq!(hit.0, 0);
        assert!((hit.1.z - 0.5).abs() < 1e-4);
        assert!(m.pick_surface(vec3(3.0, 0.5, 4.0), vec3(0.0, 0.0, -1.0)).is_none());
    }

    #[test]
    fn unpainted_models_export_plain_obj() {
        let ex = EditMesh::cube().export("plain");
        assert!(ex.mtl.is_none() && ex.png.is_none());
        assert!(!ex.obj.contains("mtllib") && !ex.obj.contains("usemtl"));
    }

    #[test]
    fn atlas_round_trip_preserves_tiles() {
        for res in TILE_SIZES {
            let mut m = EditMesh::cube();
            m.set_tile_res(res);
            m.fill_faces(&[0], RED);
            m.fill_faces(&[2], BLUE);
            m.paint_sphere(vec3(0.0, 1.0, 0.0), Vec3::Y, 0.25, [0, 228, 54, 255], 1.0, false);
            let ex = m.export("rt");
            let mtl = ex.mtl.as_ref().unwrap();
            assert!(mtl.contains("newmtl gs_paint") && mtl.contains("map_Kd rt.png"));
            assert!(ex.obj.contains("mtllib rt.mtl") && ex.obj.contains("usemtl gs_paint"));
            let png = ex.png.unwrap();
            assert!(png.width().is_power_of_two() && png.height().is_power_of_two());

            let (mut back, extras) = EditMesh::from_obj_full(&ex.obj).unwrap();
            assert_eq!(extras.mtllib.as_deref(), Some("rt.mtl"));
            back.bake_from_atlas(&png, &extras.face_vts);
            assert_synced(&back);
            assert_eq!(back.tile_res, res);
            assert_eq!(back.faces.len(), m.faces.len());
            for fi in 0..m.faces.len() {
                for y in 0..res {
                    for x in 0..res {
                        assert_eq!(back.face_paint[fi].get(x, y), m.face_paint[fi].get(x, y), "res {res} face {fi} texel {x},{y}");
                    }
                }
            }
            assert_eq!(back.face_paint[0].uniform(), Some(RED));
            assert_eq!(back.face_paint[2].uniform(), Some(BLUE));
        }
    }

    #[test]
    fn saved_files_round_trip_through_disk() {
        let dir = std::path::PathBuf::from("/tmp/opencode/gs/paint_test_assets");
        std::fs::create_dir_all(&dir).unwrap();
        let mut modeler = Modeler::default();
        modeler.mesh.fill_faces(&[0], RED);
        modeler.mesh.fill_faces(&[3], BLUE);
        assert!(modeler.write_model_files(&dir, "disk").unwrap());
        let obj_path = dir.join("disk.obj");
        let text = std::fs::read_to_string(&obj_path).unwrap();
        let back = EditMesh::from_obj_file(&obj_path, &text).unwrap();
        assert_eq!(back.face_paint[0].uniform(), Some(RED));
        assert_eq!(back.face_paint[3].uniform(), Some(BLUE));
        assert!(back.face_paint[1].is_white());
        // The engine loader sees the atlas as the model's texture.
        let (data, tex) = crate::mesh::load_obj(&obj_path).unwrap();
        assert!(!data.vertices.is_empty());
        let tex = tex.expect("engine should return the diffuse texture");
        assert_eq!(tex.width(), tex.height());
    }

    #[test]
    fn engine_orientation_matches_the_modeler() {
        // Paint the top-left quarter of the front face red and check the engine-side UV of the
        // corner that is top-left in the modeler lands on a red texel after the v flip.
        let dir = std::path::PathBuf::from("/tmp/opencode/gs/paint_test_assets");
        std::fs::create_dir_all(&dir).unwrap();
        let mut modeler = Modeler::default();
        modeler.mesh.face_paint[0].edit(|px, res| {
            for y in 0..res / 2 {
                for x in 0..res / 2 {
                    px[y * res + x] = RED;
                }
            }
        });
        modeler.write_model_files(&dir, "orient").unwrap();
        let (data, tex) = crate::mesh::load_obj(&dir.join("orient.obj")).unwrap();
        let tex = tex.unwrap();
        // Front face top-left corner in the modeler: x = -0.5, y = 1.0, z = 0.5.
        let v = data.vertices.iter().find(|v| v.pos == [-0.5, 1.0, 0.5] && v.normal[2] > 0.9).unwrap();
        let px = ((v.uv[0] * tex.width() as f32).floor() as u32).min(tex.width() - 1);
        let py = ((v.uv[1] * tex.height() as f32).floor() as u32).min(tex.height() - 1);
        // The corner sits on the cell border, so nudge half a texel inside the cell.
        let inside = tex.get_pixel((px + 1).min(tex.width() - 1), (py + 1).min(tex.height() - 1)).0;
        assert_eq!(inside, RED);
        // And the opposite (bottom-right) corner is white.
        let w = data.vertices.iter().find(|v| v.pos == [0.5, 0.0, 0.5] && v.normal[2] > 0.9).unwrap();
        let px = ((w.uv[0] * tex.width() as f32).floor() as u32).min(tex.width() - 1);
        let py = ((w.uv[1] * tex.height() as f32).floor() as u32).min(tex.height() - 1);
        let inside = tex.get_pixel(px.saturating_sub(1), py.saturating_sub(1)).0;
        assert_eq!(inside, WHITE);
    }

    // ---- stored corner uv mapping -------------------------------------------------------------

    const GREEN: [u8; 4] = [0, 228, 54, 255];
    const YELLOW: [u8; 4] = [255, 236, 39, 255];

    /// Colour shown just inside each corner of face `fi` (a tenth of the way to the centre).
    fn corner_colors(m: &EditMesh, fi: usize) -> Vec<[u8; 4]> {
        let map = m.face_map(fi).unwrap();
        let c = m.face_center(fi);
        m.faces[fi]
            .iter()
            .map(|&vi| {
                let p = m.verts[vi] + (c - m.verts[vi]) * 0.1;
                let (u, v) = map.uv_at(p).unwrap();
                m.face_paint[fi].sample_uv(u, v)
            })
            .collect()
    }

    fn all_corner_colors(m: &EditMesh) -> Vec<Vec<[u8; 4]>> {
        (0..m.faces.len()).map(|fi| corner_colors(m, fi)).collect()
    }

    fn pixels(t: &FaceTile) -> Vec<[u8; 4]> {
        (0..t.res() * t.res()).map(|i| t.get(i % t.res(), i / t.res())).collect()
    }

    /// Every face of a cube carries the four-quadrant picture (corner colours all differ).
    fn quadrant_cube() -> EditMesh {
        let mut m = EditMesh::cube();
        for fi in 0..m.faces.len() {
            let cols = [RED, BLUE, GREEN, YELLOW];
            m.face_paint[fi].edit(|px, res| {
                for y in 0..res {
                    for x in 0..res {
                        px[y * res + x] = cols[(y >= res / 2) as usize * 2 + (x >= res / 2) as usize];
                    }
                }
            });
        }
        m
    }

    #[test]
    fn new_faces_start_with_planar_uvs() {
        let m = EditMesh::cube();
        assert_synced(&m);
        // Front face (+Z): bottom-left corner (-0.5, 0, 0.5) is uv (0, 0), top-right is (1, 1).
        let uv = &m.face_uv[0];
        assert!(uv.iter().any(|c| c[0].abs() < 1e-4 && c[1].abs() < 1e-4));
        assert!(uv.iter().any(|c| (c[0] - 1.0).abs() < 1e-4 && (c[1] - 1.0).abs() < 1e-4));
    }

    #[test]
    fn translating_a_face_leaves_uvs_and_tile_unchanged() {
        let mut m = quadrant_cube();
        let (uv, tile, colors) = (m.face_uv.clone(), pixels(&m.face_paint[0]), all_corner_colors(&m));
        m.move_face(0, vec3(0.3, 0.2, 0.1));
        assert_eq!(m.face_uv, uv);
        assert_eq!(pixels(&m.face_paint[0]), tile);
        assert_eq!(all_corner_colors(&m), colors);
        // Whole-object translations are no-ops for the paint as well.
        m.ground();
        m.center_xz();
        assert_eq!(m.face_uv, uv);
        assert_eq!(all_corner_colors(&m), colors);
    }

    #[test]
    fn rotating_the_mesh_rotates_the_picture() {
        let mut m = quadrant_cube();
        let colors = all_corner_colors(&m);
        let uv = m.face_uv.clone();
        m.rotate_y_90();
        assert_eq!(m.face_uv, uv);
        assert_eq!(all_corner_colors(&m), colors, "rotate Y 90 moved the picture relative to the surface");
        // An arbitrary rotation behaves the same way.
        let q = glam::Quat::from_euler(glam::EulerRot::XYZ, 0.4, 1.1, -0.7);
        for v in &mut m.verts {
            *v = q * *v;
        }
        assert_eq!(all_corner_colors(&m), colors);
        // The front face's picture now shows on the rotated surface: the texel at a world point
        // follows the point, not the old axes.
        let map = m.face_map(0).unwrap();
        let p = map.world_at(0.2, 0.8).unwrap();
        let (u, v) = map.uv_at(p).unwrap();
        assert!((u - 0.2).abs() < 1e-3 && (v - 0.8).abs() < 1e-3);
    }

    #[test]
    fn deforming_stretches_the_picture_like_uvs() {
        let mut m = quadrant_cube();
        let colors = all_corner_colors(&m);
        for v in &mut m.verts {
            v.x *= 2.5;
            v.y *= 0.4;
        }
        assert_eq!(all_corner_colors(&m), colors);
        // Moving one corner drags the picture with it: the red corner stays red.
        let top_left = m.faces[0][3];
        m.verts[top_left] += vec3(-0.4, 0.3, 0.0);
        assert_eq!(all_corner_colors(&m), colors);
        let centre = m.face_center(0);
        let map = m.face_map(0).unwrap();
        let (u, v) = map.uv_at(centre).unwrap();
        assert!(u > 0.2 && u < 0.8 && v > 0.2 && v < 0.8);
    }

    #[test]
    fn vertex_edits_and_sculpt_like_moves_do_not_swim() {
        let mut m = quadrant_cube();
        let colors = all_corner_colors(&m);
        m.scale_uniform(1.7);
        m.scale_face(2, 0.5);
        let n = m.verts.len();
        for i in 0..n {
            m.verts[i] += vec3(0.05 * (i as f32).sin(), 0.04 * (i as f32).cos(), 0.0);
        }
        m.smooth_verts(&[0, 1, 2], 0.5);
        assert_eq!(all_corner_colors(&m), colors);
        // Painting after a rotation lands on the surface point that was hit.
        let mut m = EditMesh::cube();
        m.rotate_y_90();
        m.scale_uniform(2.0);
        let p = m.face_center(0);
        let n0 = m.face_normal(0);
        m.paint_sphere(p, n0, 0.2, RED, 1.0, false);
        let map = m.face_map(0).unwrap();
        let (u, v) = map.uv_at(p).unwrap();
        assert_eq!(m.face_paint[0].sample_uv(u, v), RED);
        let (cu, cv) = map.uv_at(m.verts[m.faces[0][0]] + (p - m.verts[m.faces[0][0]]) * 0.02).unwrap();
        assert_eq!(m.face_paint[0].sample_uv(cu, cv), WHITE, "far corner must stay unpainted");
    }

    #[test]
    fn mirror_copy_is_visually_mirrored() {
        let mut m = quadrant_cube();
        m.mirror_x_copy();
        assert_synced(&m);
        assert_eq!(m.faces.len(), 12);
        for fi in 0..6 {
            let (a, b) = (m.face_map(fi).unwrap(), m.face_map(fi + 6).unwrap());
            for (u, v) in [(0.2, 0.2), (0.8, 0.3), (0.3, 0.8), (0.7, 0.9)] {
                let p = a.world_at(u, v).unwrap();
                let q = vec3(-p.x, p.y, p.z);
                let (mu, mv) = b.uv_at(q).unwrap();
                assert!((mu - u).abs() < 1e-3 && (mv - v).abs() < 1e-3, "face {fi}: mirrored point has uv {mu},{mv}");
                assert_eq!(m.face_paint[fi + 6].sample_uv(mu, mv), m.face_paint[fi].sample_uv(u, v));
            }
        }
        // On the front face the mirror image shows red (top-left of the original) at +x.
        let at = |fi: usize, x: f32| {
            let (u, v) = m.face_map(fi).unwrap().uv_at(vec3(x, 0.9, 0.5)).unwrap();
            m.face_paint[fi].sample_uv(u, v)
        };
        assert_eq!(at(0, -0.4), RED);
        assert_eq!(at(6, 0.4), RED);
        assert_eq!(at(0, 0.4), BLUE);
        assert_eq!(at(6, -0.4), BLUE);
    }

    #[test]
    fn auto_mirror_is_visually_mirrored() {
        let mut m = EditMesh::box_at(vec3(0.5, 0.5, 0.0), Vec3::splat(1.0));
        let cols = [RED, BLUE, GREEN, YELLOW];
        m.face_paint[0].edit(|px, res| {
            for y in 0..res {
                for x in 0..res {
                    px[y * res + x] = cols[(y >= res / 2) as usize * 2 + (x >= res / 2) as usize];
                }
            }
        });
        m.auto_mirror_x();
        assert_synced(&m);
        // The -X face lies in the mirror plane and is dropped (it would end up inside the model):
        // 5 kept faces plus their 5 mirror copies, appended in the same order.
        assert_eq!(m.faces.len(), 10);
        let at = |fi: usize, x: f32| {
            let (u, v) = m.face_map(fi).unwrap().uv_at(vec3(x, 0.9, 0.5)).unwrap();
            m.face_paint[fi].sample_uv(u, v)
        };
        // Original front face spans x in [0, 1]: left quadrant red; mirrored spans [-1, 0].
        assert_eq!(at(0, 0.1), RED);
        assert_eq!(at(5, -0.1), RED);
        assert_eq!(at(0, 0.9), BLUE);
        assert_eq!(at(5, -0.9), BLUE);
    }

    #[test]
    fn weld_and_merge_drop_corner_uvs_with_their_corners() {
        // A quad whose last corner sits on top of the third one welds down to a triangle.
        let mut m = EditMesh::from_parts(
            vec![vec3(0.0, 0.0, 0.0), vec3(1.0, 0.0, 0.0), vec3(1.0, 0.0, 1.0), vec3(1.0, 0.0001, 1.0)],
            vec![vec![0, 1, 2, 3]],
        );
        m.fill_faces(&[0], RED);
        let uvs = m.face_uv[0].clone();
        assert_eq!(m.weld_vertices(0.01), 1);
        assert_synced(&m);
        assert_eq!(m.faces[0].len(), 3);
        assert_eq!(m.face_uv[0], uvs[..3].to_vec());
        // A face that collapses takes its tile and uvs with it.
        let mut m = EditMesh::from_parts(
            vec![vec3(0.0, 0.0, 0.0), vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), vec3(0.001, 0.0, 0.0), vec3(0.0, 0.001, 0.0)],
            vec![vec![0, 1, 2], vec![0, 3, 4]],
        );
        m.fill_faces(&[1], BLUE);
        assert_eq!(m.merge_by_distance(0.01), 2);
        assert_synced(&m);
        assert_eq!(m.faces.len(), 1);
        assert_eq!(m.face_uv.len(), 1);
        // Welding a cube with a sphere appended keeps every face consistent.
        let mut m = quadrant_cube();
        m.append_mesh(EditMesh::sphere(8, 5), vec3(2.0, 0.0, 0.0));
        let n = m.faces.len();
        m.weld_vertices(0.001);
        assert_synced(&m);
        assert_eq!(m.faces.len(), n);
        m.merge_by_distance(0.001);
        assert_synced(&m);
    }

    #[test]
    fn append_keeps_the_corner_uvs_of_the_other_mesh() {
        let mut other = quadrant_cube();
        other.verts[6] += vec3(0.2, 0.3, 0.0);
        let colors = all_corner_colors(&other);
        let uv = other.face_uv.clone();
        let mut m = EditMesh::cube();
        let base = m.append_mesh(other, vec3(3.0, 0.0, 0.0));
        assert_synced(&m);
        for fi in 0..6 {
            assert_eq!(m.face_uv[base + fi], uv[fi]);
            assert_eq!(corner_colors(&m, base + fi), colors[fi]);
        }
    }

    #[test]
    fn saved_corner_uvs_round_trip_through_the_atlas() {
        for res in TILE_SIZES {
            let mut m = quadrant_cube();
            m.set_tile_res(res);
            // Deform and rotate first: the stored uvs must carry the picture through the file.
            m.verts[6] += vec3(0.3, 0.2, -0.1);
            m.rotate_y_90();
            m.fill_faces(&[4], RED);
            m.paint_sphere(m.face_center(2), m.face_normal(2), 0.15, [10, 20, 30, 255], 1.0, false);
            let want = all_corner_colors(&m);
            let ex = m.export("uvrt");
            let png = ex.png.unwrap();
            let (mut back, extras) = EditMesh::from_obj_full(&ex.obj).unwrap();
            back.bake_from_atlas(&png, &extras.face_vts);
            assert_synced(&back);
            assert_eq!(back.tile_res, res);
            assert_eq!(all_corner_colors(&back), want, "res {res}: colors at the corners changed");
            for fi in 0..m.faces.len() {
                for (a, b) in m.face_uv[fi].iter().zip(&back.face_uv[fi]) {
                    assert!((a[0] - b[0]).abs() < 2e-3 && (a[1] - b[1]).abs() < 2e-3, "res {res} face {fi}: uv {a:?} vs {b:?}");
                }
            }
        }
    }

    #[test]
    fn engine_uvs_follow_a_deformed_face() {
        let dir = std::path::PathBuf::from("/tmp/opencode/gs/paint_test_assets");
        std::fs::create_dir_all(&dir).unwrap();
        let mut modeler = Modeler::default();
        modeler.mesh = quadrant_cube();
        modeler.mesh.rotate_y_90();
        modeler.write_model_files(&dir, "deform").unwrap();
        let (data, tex) = crate::mesh::load_obj(&dir.join("deform.obj")).unwrap();
        let tex = tex.unwrap();
        // Front face (+Z) turned into +X: its top-left corner (-0.5, 1.0, 0.5) is now (0.5, 1.0, 0.5)
        // and must still sample the red quadrant just inside the cell.
        let v = data.vertices.iter().find(|v| v.pos == [0.5, 1.0, 0.5] && v.normal[0] > 0.9).unwrap();
        let px = ((v.uv[0] * tex.width() as f32).floor() as u32).min(tex.width() - 1);
        let py = ((v.uv[1] * tex.height() as f32).floor() as u32).min(tex.height() - 1);
        assert_eq!(tex.get_pixel((px + 1).min(tex.width() - 1), (py + 1).min(tex.height() - 1)).0, RED);
    }

    #[test]
    fn edge_vertex_insertion_interpolates_the_uv() {
        let mut m = EditMesh::cube();
        m.face_paint[0].edit(|px, res| {
            for y in 0..res {
                for x in 0..res {
                    px[y * res + x] = if x < res / 2 { RED } else { BLUE };
                }
            }
        });
        let colors = corner_colors(&m, 0);
        let (a, b) = (m.faces[0][1], m.faces[0][2]);
        let p = m.verts[a].lerp(m.verts[b], 0.25);
        m.verts.push(p);
        let vi = m.verts.len() - 1;
        let (ua, ub) = (m.face_uv[0][1], m.face_uv[0][2]);
        m.insert_edge_corner(0, 1, vi, 0.25);
        assert_synced(&m);
        assert_eq!(m.faces[0].len(), 5);
        assert_eq!(m.faces[0][2], vi);
        let uv = m.face_uv[0][2];
        assert!((uv[0] - (ua[0] + (ub[0] - ua[0]) * 0.25)).abs() < 1e-5);
        assert!((uv[1] - (ua[1] + (ub[1] - ua[1]) * 0.25)).abs() < 1e-5);
        // The picture did not move: the old corners still show their colors.
        let after = corner_colors(&m, 0);
        assert_eq!([after[0], after[1], after[3], after[4]], [colors[0], colors[1], colors[2], colors[3]]);
    }

    #[test]
    fn knife_style_replace_keeps_tile_and_interpolates_inserted_uvs() {
        let mut m = EditMesh::cube();
        let cols = paint_front_quadrants(&mut m);
        let snapshot = m.paint_snapshot();
        let tile = pixels(&m.face_paint[0]);
        let (a, b) = (m.faces[0][0], m.faces[0][1]);
        let mid = m.verts[a].lerp(m.verts[b], 0.5);
        m.verts.push(mid);
        let vi = m.verts.len() - 1;
        let (ua, ub) = (m.face_uv[0][0], m.face_uv[0][1]);
        let mut list: Vec<(Vec<usize>, Option<usize>)> = (0..6).map(|fi| (m.faces[fi].clone(), Some(fi))).collect();
        list[0].0 = vec![a, vi, b, m.faces[0][2], m.faces[0][3]];
        m.replace_faces_resampled(&snapshot, list);
        assert_synced(&m);
        assert_eq!(pixels(&m.face_paint[0]), tile, "an edge-vertex-only change must not resample the tile");
        let uv = m.face_uv[0][1];
        assert!((uv[0] - (ua[0] + ub[0]) * 0.5).abs() < 1e-5 && (uv[1] - (ua[1] + ub[1]) * 0.5).abs() < 1e-5);
        assert_eq!(corner_colors(&m, 0)[0], cols[2]);
    }

    #[test]
    fn strong_upscales_are_smooth_and_near_1_to_1_stays_crisp() {
        let stripes = |m: &mut EditMesh| {
            m.face_paint[0].edit(|px, res| {
                for y in 0..res {
                    for x in 0..res {
                        px[y * res + x] = if x < res / 2 { RED } else { BLUE };
                    }
                }
            });
        };
        let blended = |t: &FaceTile| pixels(t).iter().filter(|&&c| c != RED && c != BLUE).count();
        // A small inner face (about a fifth of the parent) shows the red/blue edge magnified: bilinear.
        let mut m = EditMesh::cube();
        stripes(&mut m);
        m.inset_face(0, 0.2).unwrap();
        assert!(blended(&m.face_paint[0]) > 0, "strong upscale should be smoothed");
        // 2x split (subdivide) and 1:1 stay pixel-crisp.
        let mut m = EditMesh::cube();
        stripes(&mut m);
        m.subdivide_all();
        assert!((0..4).all(|fi| blended(&m.face_paint[fi]) == 0));
        let mut m = EditMesh::cube();
        stripes(&mut m);
        m.inset_face(0, 0.99).unwrap();
        assert_eq!(blended(&m.face_paint[0]), 0);
    }

    #[test]
    fn unpainted_save_ignores_old_paint_files() {
        let dir = std::path::PathBuf::from("/tmp/opencode/gs/paint_test_assets");
        std::fs::create_dir_all(&dir).unwrap();
        let mut modeler = Modeler::default();
        modeler.mesh.fill_faces(&[0], RED);
        assert!(modeler.write_model_files(&dir, "stale").unwrap());
        assert!(crate::mesh::load_obj(&dir.join("stale.obj")).unwrap().1.is_some());
        // Save the same model again without paint: stale.png / stale.mtl stay behind but unused.
        let modeler = Modeler::default();
        assert!(!modeler.write_model_files(&dir, "stale").unwrap());
        let obj = std::fs::read_to_string(dir.join("stale.obj")).unwrap();
        assert!(!obj.contains("mtllib") && !obj.contains("usemtl"));
        assert!(crate::mesh::load_obj(&dir.join("stale.obj")).unwrap().1.is_none(), "engine must not load a stale texture");
        let back = EditMesh::from_obj_file(&dir.join("stale.obj"), &obj).unwrap();
        assert!(!back.has_paint());
        assert_eq!(Modeler::stale_paint_files(&dir, "stale"), vec!["stale.png".to_string(), "stale.mtl".to_string()]);
        assert!(Modeler::stale_paint_files(&dir, "never_saved_model").is_empty());
    }
}
