//! Live symmetry (Sym X / Y / Z) shared by every modeler tool.
//!
//! Symmetry planes always pass through the origin (x = 0, y = 0, z = 0). With several axes on, a
//! vertex has a twin for every combination of them (Sym X + Z: the X twin, the Z twin and the
//! diagonal XZ twin). [`SymMap`] finds all twins once (spatial hash, tolerance relative to the
//! model size) and [`SymMap::enforce`] makes a set of edited vertices symmetric again:
//! - for every group of twins that was touched, one touched member is the source (the one on the
//!   positive side), and every other twin becomes its exact mirror image;
//! - vertices that are their own twin (they lie on a symmetry plane) are kept on that plane.

use glam::{vec3, Vec3};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Which axes a mirror flips: `[x, y, z]`.
pub(super) type Mask = [bool; 3];
pub(super) const NO_MASK: Mask = [false; 3];

/// Mirror image of `p` across the plane through the origin perpendicular to `axis`.
pub(super) fn mirror_vec(p: Vec3, axis: usize) -> Vec3 {
    match axis {
        0 => vec3(-p.x, p.y, p.z),
        1 => vec3(p.x, -p.y, p.z),
        _ => vec3(p.x, p.y, -p.z),
    }
}

/// `p` mirrored across every axis set in `mask`.
pub(super) fn mirror_mask(p: Vec3, mask: Mask) -> Vec3 {
    (0..3).filter(|&a| mask[a]).fold(p, |q, a| mirror_vec(q, a))
}

fn xor(a: Mask, b: Mask) -> Mask {
    [a[0] != b[0], a[1] != b[1], a[2] != b[2]]
}

/// Every non-empty combination of the enabled axes (Sym X + Z: X, Z and XZ).
pub(super) fn masks(axes: &[usize]) -> Vec<Mask> {
    let axes: Vec<usize> = axes.iter().copied().filter(|&a| a < 3).collect();
    (1..(1usize << axes.len()))
        .map(|bits| {
            let mut m = NO_MASK;
            for (i, &a) in axes.iter().enumerate() {
                m[a] = bits & (1 << i) != 0;
            }
            m
        })
        .collect()
}

/// `p` and its mirror images across every combination of `axes`, without duplicates (a point on
/// a symmetry plane is its own image and is listed once).
pub(super) fn sym_images(p: Vec3, axes: &[usize]) -> Vec<(Vec3, Mask)> {
    let mut out = vec![(p, NO_MASK)];
    for m in masks(axes) {
        let q = mirror_mask(p, m);
        if out.iter().all(|(o, _)| o.distance(q) > 1e-5) {
            out.push((q, m));
        }
    }
    out
}

/// Twin lookup tolerance for a model: small against its size, so dense meshes don't pair up
/// neighbouring vertices.
pub(super) fn tolerance(verts: &[Vec3]) -> f32 {
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for &v in verts {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let extent = if verts.is_empty() { 1.0 } else { (hi - lo).max_element() };
    (extent * 1e-3).max(1e-5)
}

/// Spatial hash over vertex positions for nearest-point queries within a tolerance.
struct Grid {
    cell: f32,
    map: HashMap<(i32, i32, i32), Vec<usize>>,
}

impl Grid {
    fn new(verts: &[Vec3], tol: f32) -> Self {
        let cell = tol * 4.0;
        let mut map: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
        for (i, &v) in verts.iter().enumerate() {
            map.entry(Self::key(v, cell)).or_default().push(i);
        }
        Self { cell, map }
    }

    fn key(p: Vec3, cell: f32) -> (i32, i32, i32) {
        ((p.x / cell).floor() as i32, (p.y / cell).floor() as i32, (p.z / cell).floor() as i32)
    }

    fn nearest(&self, verts: &[Vec3], p: Vec3, tol: f32) -> Option<usize> {
        let (kx, ky, kz) = Self::key(p, self.cell);
        let mut best: Option<(usize, f32)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let Some(list) = self.map.get(&(kx + dx, ky + dy, kz + dz)) else { continue };
                    for &i in list {
                        let d = verts[i].distance(p);
                        if d <= tol && best.is_none_or(|(_, bd)| d < bd) {
                            best = Some((i, d));
                        }
                    }
                }
            }
        }
        best.map(|(i, _)| i)
    }
}

/// Every vertex's twins across the enabled symmetry axes.
pub(super) struct SymMap {
    masks: Vec<Mask>,
    /// `twins[v][k]`: twin of `v` across `masks[k]` (may be `v` itself on a symmetry plane).
    twins: Vec<Vec<Option<usize>>>,
}

impl SymMap {
    pub(super) fn build(verts: &[Vec3], axes: &[usize]) -> Self {
        let masks = masks(axes);
        if masks.is_empty() {
            return Self { masks, twins: Vec::new() };
        }
        let tol = tolerance(verts);
        let grid = Grid::new(verts, tol);
        let twins = verts
            .iter()
            .map(|&v| masks.iter().map(|&m| grid.nearest(verts, mirror_mask(v, m), tol)).collect())
            .collect();
        Self { masks, twins }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.masks.is_empty()
    }

    /// `v` itself plus each twin with the mirror that maps `v` onto it.
    fn orbit(&self, v: usize) -> Vec<(usize, Mask)> {
        let mut out = vec![(v, NO_MASK)];
        if let Some(row) = self.twins.get(v) {
            for (k, t) in row.iter().enumerate() {
                if let Some(t) = *t {
                    out.push((t, self.masks[k]));
                }
            }
        }
        out
    }

    /// `verts` plus all their twins.
    pub(super) fn expand(&self, verts: &[usize]) -> Vec<usize> {
        let mut set: BTreeSet<usize> = BTreeSet::new();
        for &v in verts {
            set.extend(self.orbit(v).into_iter().map(|(u, _)| u));
        }
        set.into_iter().collect()
    }

    /// Faces plus the faces made of their twins (looked up by vertex set).
    pub(super) fn expand_faces(&self, faces: &[Vec<usize>], picked: &[usize]) -> Vec<usize> {
        let mut by_verts: HashMap<Vec<usize>, usize> = HashMap::new();
        for (fi, f) in faces.iter().enumerate() {
            let mut key = f.clone();
            key.sort_unstable();
            by_verts.entry(key).or_insert(fi);
        }
        let mut out: BTreeSet<usize> = picked.iter().copied().filter(|&fi| fi < faces.len()).collect();
        for &fi in picked {
            let Some(f) = faces.get(fi) else { continue };
            for k in 0..self.masks.len() {
                let mapped: Option<Vec<usize>> = f.iter().map(|&v| self.twins.get(v).and_then(|row| row[k])).collect();
                if let Some(mut key) = mapped {
                    key.sort_unstable();
                    if let Some(&tw) = by_verts.get(&key) {
                        out.insert(tw);
                    }
                }
            }
        }
        out.into_iter().collect()
    }

    /// Makes the twin groups of every `touched` vertex symmetric again after an edit (see the
    /// module docs). Untouched vertices whose twins were not touched are left alone.
    pub(super) fn enforce(&self, verts: &mut [Vec3], touched: &HashSet<usize>) {
        if self.is_empty() {
            return;
        }
        let mut order: Vec<usize> = touched.iter().copied().filter(|&v| v < verts.len()).collect();
        order.sort_unstable();
        let mut done: HashSet<usize> = HashSet::new();
        for v in order {
            if done.contains(&v) {
                continue;
            }
            let orbit: Vec<(usize, Mask)> = self.orbit(v).into_iter().filter(|&(u, _)| u < verts.len()).collect();
            done.extend(orbit.iter().map(|&(u, _)| u));
            // Source: the touched member furthest on the positive side of the mirrored axes.
            let score = |u: usize| -> f32 { (0..3).filter(|&a| self.masks.iter().any(|m| m[a])).map(|a| verts[u][a]).sum() };
            let Some(&(src, src_mask)) = orbit
                .iter()
                .filter(|(u, _)| touched.contains(u))
                .max_by(|a, b| score(a.0).total_cmp(&score(b.0)).then(b.0.cmp(&a.0)))
            else {
                continue;
            };
            let mut p = verts[src];
            // A vertex that is its own twin across an axis lies on that plane: keep it there.
            for (i, &(u, mu)) in orbit.iter().enumerate() {
                for &(w, mw) in &orbit[i + 1..] {
                    if u == w {
                        let rel = xor(mu, mw);
                        for a in 0..3 {
                            if rel[a] {
                                p[a] = 0.0;
                            }
                        }
                    }
                }
            }
            for &(u, m) in &orbit {
                verts[u] = mirror_mask(p, xor(m, src_mask));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sym_ok(verts: &[Vec3], axes: &[usize]) -> bool {
        let tol = tolerance(verts) * 2.0;
        verts.iter().all(|&v| {
            masks(axes).iter().all(|&m| {
                let q = mirror_mask(v, m);
                verts.iter().any(|w| w.distance(q) < tol)
            })
        })
    }

    fn cube_verts() -> Vec<Vec3> {
        let mut v = Vec::new();
        for x in [-1.0_f32, 1.0] {
            for y in [-1.0_f32, 1.0] {
                for z in [-1.0_f32, 1.0] {
                    v.push(vec3(x, y, z));
                }
            }
        }
        v
    }

    #[test]
    fn combined_axes_move_the_diagonal_twin() {
        let mut v = cube_verts();
        let map = SymMap::build(&v, &[0, 2]);
        let i = v.iter().position(|p| *p == vec3(1.0, 1.0, 1.0)).unwrap();
        v[i] = vec3(1.5, 1.2, 1.3);
        map.enforce(&mut v, &HashSet::from([i]));
        assert!(v.contains(&vec3(-1.5, 1.2, -1.3)), "diagonal twin must follow: {v:?}");
        assert!(v.contains(&vec3(-1.5, 1.2, 1.3)) && v.contains(&vec3(1.5, 1.2, -1.3)));
        assert!(sym_ok(&v, &[0, 2]));
    }

    #[test]
    fn center_vertex_stays_on_the_plane() {
        let mut v = vec![vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), vec3(-1.0, 0.0, 0.0)];
        let map = SymMap::build(&v, &[0]);
        v[0] = vec3(0.4, 1.5, 0.0);
        map.enforce(&mut v, &HashSet::from([0]));
        assert_eq!(v[0], vec3(0.0, 1.5, 0.0));
    }

    #[test]
    fn both_twins_selected_and_moved_along_the_axis_stay_symmetric() {
        let mut v = vec![vec3(1.0, 0.0, 0.0), vec3(-1.0, 0.0, 0.0)];
        let map = SymMap::build(&v, &[0]);
        v[0].x += 0.5;
        v[1].x += 0.5;
        map.enforce(&mut v, &HashSet::from([0, 1]));
        assert_eq!(v[0], vec3(1.5, 0.0, 0.0));
        assert_eq!(v[1], vec3(-1.5, 0.0, 0.0));
    }

    #[test]
    fn untouched_groups_are_left_alone_and_tolerance_is_relative() {
        // Dense small mesh: verts 0.01 apart must not pair up with each other.
        let v: Vec<Vec3> = (0..10).map(|i| vec3(0.005 + i as f32 * 0.01, 0.0, 0.0)).collect();
        let map = SymMap::build(&v, &[0]);
        assert!(map.twins.iter().all(|row| row[0].is_none()));
        let mut w = v.clone();
        map.enforce(&mut w, &HashSet::from([3]));
        assert_eq!(v, w);
    }

    #[test]
    fn expand_faces_finds_the_mirrored_face() {
        let v = vec![vec3(1.0, 0.0, 0.0), vec3(2.0, 0.0, 0.0), vec3(1.0, 1.0, 0.0), vec3(-1.0, 0.0, 0.0), vec3(-2.0, 0.0, 0.0), vec3(-1.0, 1.0, 0.0)];
        let faces = vec![vec![0, 1, 2], vec![3, 5, 4]];
        let map = SymMap::build(&v, &[0]);
        assert_eq!(map.expand_faces(&faces, &[0]), vec![0, 1]);
    }

    #[test]
    fn images_on_a_plane_are_not_duplicated() {
        assert_eq!(sym_images(vec3(0.0, 1.0, 0.0), &[0]).len(), 1);
        assert_eq!(sym_images(vec3(1.0, 1.0, 0.0), &[0, 2]).len(), 2);
        assert_eq!(sym_images(vec3(1.0, 1.0, 1.0), &[0, 2]).len(), 4);
    }
}
