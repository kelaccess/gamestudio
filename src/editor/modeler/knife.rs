//! Knife tool for the 3D Modeler (K in Face or Vertex mode).
//!
//! Clicks drop cut points on the surface of the mesh (snapping to vertices and edges). Confirming
//! cuts every visible face the polyline crosses: crossed edges get a shared new vertex on both
//! neighbour faces and each crossed face is split in two along the cut. The geometry is pure
//! (`EditMesh::knife_cut`) so it can be unit tested without a UI.
//!
//! A cut is defined in 3D: the click points plus, per segment, the cutting plane through the two
//! points and the view point. A face is cut only where the crossing is visible from the camera
//! (front-facing and not hidden behind another face). With symmetry on, the same cut is repeated as
//! extra passes whose points, cutting planes and visibility are all mirrored (so the mirrored cut
//! never depends on the current camera). A line end that lies inside a face is extended along its
//! direction to the face boundary so the face is split fully.

use super::*;
use std::collections::BTreeMap;

const EDGE_Q: f32 = 10000.0;
const PLANE_EPS: f32 = 1e-4;
const ENDPOINT_T: f32 = 1e-3;
const SNAP_VERT_PX: f32 = 10.0;
const SNAP_EDGE_PX: f32 = 8.0;

const KNIFE_HINT: &str = "Knife: click to add cuts, Enter confirm, Esc cancel, Backspace undo point";

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum KnifeSnap {
    Free,
    Vert(usize),
    /// Edge `(u, v)` with `u < v` and the parameter `t` measured from `u` to `v`.
    Edge(usize, usize, f32),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct KnifeClick {
    pub pos: Vec3,
    pub snap: KnifeSnap,
}

pub(super) struct KnifeState {
    points: Vec<KnifeClick>,
    hover: Option<KnifeClick>,
    rect: Option<Rect>,
    sig: (usize, usize),
}

impl KnifeState {
    fn new(mesh: &EditMesh) -> Self {
        Self { points: Vec::new(), hover: None, rect: None, sig: (mesh.verts.len(), mesh.faces.len()) }
    }
}

#[derive(Default)]
pub(super) struct KnifeOutcome {
    pub new_verts: Vec<usize>,
    pub new_faces: Vec<usize>,
    /// Faces that existed before the cut and were split (their halves are `split_faces` + `new_faces`).
    pub split_faces: Vec<usize>,
    pub cut_faces: usize,
    pub dropped: usize,
    /// Line ends inside a face that were extended to the face boundary.
    pub extended: usize,
    /// Mirrored passes (symmetry) that cut something.
    pub mirrored: usize,
}

impl KnifeOutcome {
    fn merge(&mut self, o: KnifeOutcome) {
        self.new_verts.extend(o.new_verts);
        self.new_faces.extend(o.new_faces);
        self.split_faces.extend(o.split_faces);
        self.cut_faces += o.cut_faces;
        self.dropped += o.dropped;
        self.extended += o.extended;
    }
}

type KMask = [bool; 3];
const NO_MASK: KMask = [false; 3];

fn mirror_mask(p: Vec3, mask: KMask) -> Vec3 {
    (0..3).filter(|&a| mask[a]).fold(p, |q, a| mirror_vec(q, a))
}

/// Every non-empty combination of the enabled symmetry axes.
fn knife_masks(axes: &[usize]) -> Vec<KMask> {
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

fn same_path(a: &[Vec3], b: &[Vec3]) -> bool {
    let close = |x: &Vec3, y: &Vec3| x.distance(*y) < 1e-4;
    a.len() == b.len() && (a.iter().zip(b).all(|(x, y)| close(x, y)) || a.iter().zip(b.iter().rev()).all(|(x, y)| close(x, y)))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum KNode {
    Vert(usize),
    /// Edge `(u, v)` with `u < v` and the parameter quantized by `EDGE_Q` from `u` to `v`.
    Edge(usize, usize, i32),
    /// Free click point inside a face (index into the click list).
    Free(usize),
}

fn knife_node_pos(verts: &[Vec3], clicks: &[KnifeClick], node: KNode) -> Vec3 {
    match node {
        KNode::Vert(v) => verts[v],
        KNode::Edge(u, v, tq) => verts[u].lerp(verts[v], tq as f32 / EDGE_Q),
        KNode::Free(k) => clicks[k].pos,
    }
}

fn knife_edge_node(a: usize, b: usize, t: f32, clicks: &[KnifeClick]) -> KNode {
    let (u, v, t) = if a < b { (a, b, t) } else { (b, a, 1.0 - t) };
    if t < ENDPOINT_T {
        return KNode::Vert(u);
    }
    if t > 1.0 - ENDPOINT_T {
        return KNode::Vert(v);
    }
    for c in clicks {
        if let KnifeSnap::Edge(cu, cv, ct) = c.snap {
            if cu == u && cv == v && (ct - t).abs() < 2e-3 {
                return KNode::Edge(u, v, (ct * EDGE_Q).round() as i32);
            }
        }
    }
    KNode::Edge(u, v, (t * EDGE_Q).round() as i32)
}

fn join_chains(a: &[KNode], b: &[KNode]) -> Option<Vec<KNode>> {
    let (a0, a1) = (a[0], a[a.len() - 1]);
    let (b0, b1) = (b[0], b[b.len() - 1]);
    let free = |n: KNode| matches!(n, KNode::Free(_));
    let rev = |v: &[KNode]| v.iter().rev().copied().collect::<Vec<_>>();
    if free(a1) && a1 == b0 {
        return Some(a.iter().chain(b[1..].iter()).copied().collect());
    }
    if free(a1) && a1 == b1 {
        let r = rev(b);
        return Some(a.iter().chain(r[1..].iter()).copied().collect());
    }
    if free(a0) && a0 == b1 {
        return Some(b.iter().chain(a[1..].iter()).copied().collect());
    }
    if free(a0) && a0 == b0 {
        let r = rev(b);
        return Some(r.iter().chain(a[1..].iter()).copied().collect());
    }
    None
}

fn assemble_chains(chords: &[(KNode, KNode)]) -> Vec<Vec<KNode>> {
    let mut chains: Vec<Vec<KNode>> = chords.iter().map(|&(a, b)| vec![a, b]).collect();
    'again: loop {
        for i in 0..chains.len() {
            for j in (i + 1)..chains.len() {
                if let Some(c) = join_chains(&chains[i], &chains[j]) {
                    chains[i] = c;
                    chains.remove(j);
                    continue 'again;
                }
            }
        }
        break;
    }
    chains
}

/// Splits `poly` along the path `a -> interior -> b` (both ends must be vertices of `poly`).
fn split_poly(poly: &[usize], a: usize, b: usize, interior: &[usize]) -> Option<(Vec<usize>, Vec<usize>)> {
    let ia = poly.iter().position(|&v| v == a)?;
    let ib = poly.iter().position(|&v| v == b)?;
    if ia == ib {
        return None;
    }
    let m = poly.len();
    let walk = |from: usize, to: usize| {
        let mut out = Vec::new();
        let mut i = from;
        loop {
            out.push(poly[i]);
            if i == to {
                break;
            }
            i = (i + 1) % m;
        }
        out
    };
    let mut p1 = walk(ia, ib);
    p1.extend(interior.iter().rev());
    let mut p2 = walk(ib, ia);
    p2.extend(interior.iter());
    if p1.len() < 3 || p2.len() < 3 {
        return None;
    }
    Some((p1, p2))
}

impl EditMesh {
    fn knife_facing(&self, cam_pos: Vec3) -> Vec<bool> {
        (0..self.faces.len())
            .map(|fi| self.faces[fi].len() >= 3 && self.face_normal(fi).dot(cam_pos - self.face_center(fi)) > 0.0)
            .collect()
    }

    fn point_in_face_3d(&self, fi: usize, p: Vec3) -> bool {
        let f = &self.faces[fi];
        if f.len() < 3 {
            return false;
        }
        let n = self.face_normal(fi);
        let v0 = self.verts[f[0]];
        if (p - v0).dot(n).abs() > 1e-3 {
            return false;
        }
        let mut u = (self.verts[f[1]] - v0).normalize_or_zero();
        if u == Vec3::ZERO {
            u = n.any_orthonormal_vector();
        }
        let w = n.cross(u);
        let pts: Vec<Pos2> = f
            .iter()
            .map(|&vi| {
                let r = self.verts[vi] - v0;
                Pos2::new(r.dot(u), r.dot(w))
            })
            .collect();
        let r = p - v0;
        point_in_poly(Pos2::new(r.dot(u), r.dot(w)), &pts)
    }

    /// Snap info for a 3D point on the current mesh (used for mirrored cut points).
    fn knife_snap_at(&self, p: Vec3) -> KnifeClick {
        let mut best: Option<(usize, f32)> = None;
        for (vi, &v) in self.verts.iter().enumerate() {
            let d = v.distance(p);
            if d < 2e-3 && best.map_or(true, |(_, bd)| d < bd) {
                best = Some((vi, d));
            }
        }
        if let Some((vi, _)) = best {
            return KnifeClick { pos: self.verts[vi], snap: KnifeSnap::Vert(vi) };
        }
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        let mut best: Option<(usize, usize, f32, f32)> = None;
        for f in &self.faces {
            for i in 0..f.len() {
                let (u, v) = (f[i].min(f[(i + 1) % f.len()]), f[i].max(f[(i + 1) % f.len()]));
                if u == v || !seen.insert((u, v)) {
                    continue;
                }
                let e = self.verts[v] - self.verts[u];
                let t = ((p - self.verts[u]).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
                let d = self.verts[u].lerp(self.verts[v], t).distance(p);
                if d < 5e-4 && best.map_or(true, |(_, _, _, bd)| d < bd) {
                    best = Some((u, v, t, d));
                }
            }
        }
        match best {
            Some((u, v, t, _)) => KnifeClick { pos: self.verts[u].lerp(self.verts[v], t), snap: KnifeSnap::Edge(u, v, t) },
            None => KnifeClick { pos: p, snap: KnifeSnap::Free },
        }
    }

    /// True when point `mid` of face `fi` is visible: it faces the view point and no other face lies
    /// between. For a mirrored pass (`mask`) the point is mapped back to the source side first, so a
    /// mirrored crossing is cut exactly when its source crossing was.
    fn knife_visible(&self, fi: usize, mid: Vec3, view: Vec3, mask: KMask) -> bool {
        let q = mirror_mask(mid, mask);
        let n = mirror_mask(self.face_normal(fi), mask);
        let to = view - q;
        let dist = to.length();
        if dist < 1e-6 || n.dot(to) <= 1e-4 * dist {
            return false;
        }
        let dir = q - view;
        for (fj, f) in self.faces.iter().enumerate() {
            if f.len() < 3 {
                continue;
            }
            let nj = self.face_normal(fj);
            let denom = nj.dot(dir);
            if denom.abs() < 1e-9 {
                continue;
            }
            let t = nj.dot(self.verts[f[0]] - view) / denom;
            if t <= 1e-4 || (1.0 - t) * dist <= 2e-3 {
                continue;
            }
            if self.point_in_face_3d(fj, view + dir * t) {
                return false;
            }
        }
        true
    }

    /// Extends a chain end that lies inside face `fi` along the direction `toward -> from` until it
    /// meets the face boundary, returning the boundary node.
    fn knife_extend(&self, fi: usize, from: KNode, toward: KNode, clicks: &[KnifeClick]) -> Option<KNode> {
        let p = knife_node_pos(&self.verts, clicks, from);
        let d = (p - knife_node_pos(&self.verts, clicks, toward)).normalize_or_zero();
        if d == Vec3::ZERO {
            return None;
        }
        let f = &self.faces[fi];
        let n = self.face_normal(fi);
        let v0 = self.verts[f[0]];
        let mut u = (self.verts[f[1]] - v0).normalize_or_zero();
        if u == Vec3::ZERO {
            u = n.any_orthonormal_vector();
        }
        let w = n.cross(u);
        let to2 = |q: Vec3| ((q - v0).dot(u), (q - v0).dot(w));
        let cr = |a: (f32, f32), b: (f32, f32)| a.0 * b.1 - a.1 * b.0;
        let p2 = to2(p);
        let d2 = (to2(p + d).0 - p2.0, to2(p + d).1 - p2.1);
        let mut best: Option<(f32, usize, usize, f32)> = None;
        for i in 0..f.len() {
            let (a, b) = (f[i], f[(i + 1) % f.len()]);
            let (a2, b2) = (to2(self.verts[a]), to2(self.verts[b]));
            let e = (b2.0 - a2.0, b2.1 - a2.1);
            let ap = (a2.0 - p2.0, a2.1 - p2.1);
            let den = cr(d2, e);
            if den.abs() < 1e-9 {
                continue;
            }
            let lam = cr(ap, e) / den;
            let mu = cr(ap, d2) / den;
            if lam > 1e-4 && (-1e-4..=1.0 + 1e-4).contains(&mu) && best.map_or(true, |(bl, ..)| lam < bl) {
                best = Some((lam, a, b, mu.clamp(0.0, 1.0)));
            }
        }
        best.map(|(_, a, b, mu)| knife_edge_node(a, b, mu, clicks))
    }

    /// Cuts the mesh along the polyline `clicks` as seen from `cam_pos`. With `sym_axes` the cut is
    /// repeated mirrored across every enabled axis and every combination of them (mirrored points,
    /// mirrored cutting planes and mirrored visibility, computed in 3D, not from the camera).
    pub(super) fn knife_cut(&mut self, cam_pos: Vec3, clicks: &[KnifeClick], sym_axes: &[usize]) -> KnifeOutcome {
        let mut out = self.knife_pass(cam_pos, cam_pos, NO_MASK, clicks);
        let mut done: Vec<Vec<Vec3>> = vec![clicks.iter().map(|c| c.pos).collect()];
        for mask in knife_masks(sym_axes) {
            let path: Vec<Vec3> = clicks.iter().map(|c| mirror_mask(c.pos, mask)).collect();
            if done.iter().any(|d| same_path(d, &path)) {
                continue;
            }
            let pts: Vec<KnifeClick> = path.iter().map(|&p| self.knife_snap_at(p)).collect();
            let o = self.knife_pass(mirror_mask(cam_pos, mask), cam_pos, mask, &pts);
            if o.cut_faces > 0 {
                out.mirrored += 1;
            }
            out.merge(o);
            done.push(path);
        }
        out
    }

    /// One cut: per segment the cutting plane passes through `plane_cam` and the two points; a face
    /// is cut where the crossing is visible from `view_cam` (seen through the mirror `mask`).
    fn knife_pass(&mut self, plane_cam: Vec3, view_cam: Vec3, mask: KMask, clicks: &[KnifeClick]) -> KnifeOutcome {
        let mut out = KnifeOutcome::default();
        let nv = self.verts.len();
        let mut clicks: Vec<KnifeClick> = clicks.to_vec();
        for c in clicks.iter_mut() {
            if let KnifeSnap::Edge(u, v, t) = c.snap {
                let (u, v, t) = if u < v { (u, v, t) } else { (v, u, 1.0 - t) };
                if u >= nv || v >= nv {
                    return out;
                }
                if t < ENDPOINT_T {
                    *c = KnifeClick { pos: self.verts[u], snap: KnifeSnap::Vert(u) };
                } else if t > 1.0 - ENDPOINT_T {
                    *c = KnifeClick { pos: self.verts[v], snap: KnifeSnap::Vert(v) };
                } else {
                    c.snap = KnifeSnap::Edge(u, v, t);
                }
            } else if let KnifeSnap::Vert(v) = c.snap {
                if v >= nv {
                    return out;
                }
            }
        }
        let clicks = &clicks[..];
        let mut chords: BTreeMap<usize, Vec<(KNode, KNode)>> = BTreeMap::new();

        for k in 0..clicks.len().saturating_sub(1) {
            let (a, b) = (clicks[k], clicks[k + 1]);
            let (ua, wb) = (a.pos - plane_cam, b.pos - plane_cam);
            let cross = ua.cross(wb);
            let cl = cross.length();
            if cl < 1e-5 * ua.length() * wb.length() {
                continue;
            }
            let normal = cross / cl;
            let (g11, g12, g22) = (ua.dot(ua), ua.dot(wb), wb.dot(wb));
            let det = g11 * g22 - g12 * g12;
            if det <= 1e-12 {
                continue;
            }
            // Position along the segment: p - cam = alpha * (a - cam) + beta * (b - cam), s = beta / (alpha + beta).
            let s_of = |p: Vec3| -> Option<f32> {
                let d = p - plane_cam;
                let (r1, r2) = (d.dot(ua), d.dot(wb));
                let alpha = (r1 * g22 - r2 * g12) / det;
                let beta = (g11 * r2 - g12 * r1) / det;
                (alpha + beta > 1e-9).then(|| beta / (alpha + beta))
            };

            for fi in 0..self.faces.len() {
                let f = &self.faces[fi];
                let m = f.len();
                if m < 3 {
                    continue;
                }
                let d: Vec<f32> = f.iter().map(|&vi| normal.dot(self.verts[vi] - plane_cam)).collect();
                let sg: Vec<i8> = d
                    .iter()
                    .map(|&x| if x > PLANE_EPS { 1 } else if x < -PLANE_EPS { -1 } else { 0 })
                    .collect();
                let mut nodes: Vec<(f32, KNode)> = Vec::new();
                for i in 0..m {
                    let j = (i + 1) % m;
                    if sg[i] == 0 {
                        if let Some(s) = s_of(self.verts[f[i]]) {
                            nodes.push((s, KNode::Vert(f[i])));
                        }
                    }
                    if sg[i] * sg[j] < 0 {
                        let t = d[i] / (d[i] - d[j]);
                        let node = knife_edge_node(f[i], f[j], t, clicks);
                        if let Some(s) = s_of(knife_node_pos(&self.verts, clicks, node)) {
                            nodes.push((s, node));
                        }
                    }
                }
                nodes.retain(|&(s, _)| s > -ENDPOINT_T && s < 1.0 + ENDPOINT_T);
                for (idx, s) in [(k, 0.0_f32), (k + 1, 1.0_f32)] {
                    if clicks[idx].snap == KnifeSnap::Free && self.point_in_face_3d(fi, clicks[idx].pos) {
                        nodes.push((s, KNode::Free(idx)));
                    }
                }
                nodes.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
                nodes.dedup_by(|x, y| x.1 == y.1);
                if nodes.len() < 2 || nodes.len() % 2 != 0 {
                    continue;
                }
                for pair in nodes.chunks(2) {
                    let (n0, n1) = (pair[0].1, pair[1].1);
                    if n0 == n1 {
                        continue;
                    }
                    let list = chords.entry(fi).or_default();
                    if list.iter().any(|&(x, y)| (x, y) == (n0, n1) || (x, y) == (n1, n0)) {
                        continue;
                    }
                    let mid = (knife_node_pos(&self.verts, clicks, n0) + knife_node_pos(&self.verts, clicks, n1)) * 0.5;
                    if self.knife_visible(fi, mid, view_cam, mask) {
                        list.push((n0, n1));
                    }
                }
            }
        }

        let mut valid: BTreeMap<usize, Vec<Vec<KNode>>> = BTreeMap::new();
        for (fi, cs) in &chords {
            for mut chain in assemble_chains(cs) {
                for at_end in [false, true] {
                    let n = chain.len();
                    let (node, next) = if at_end { (chain[n - 1], chain[n - 2]) } else { (chain[0], chain[1]) };
                    if !matches!(node, KNode::Free(_)) {
                        continue;
                    }
                    if let Some(ext) = self.knife_extend(*fi, node, next, clicks) {
                        if at_end {
                            chain.push(ext);
                        } else {
                            chain.insert(0, ext);
                        }
                        out.extended += 1;
                    }
                }
                let (first, last) = (chain[0], chain[chain.len() - 1]);
                if matches!(first, KNode::Free(_)) || matches!(last, KNode::Free(_)) || first == last {
                    out.dropped += 1;
                } else {
                    valid.entry(*fi).or_default().push(chain);
                }
            }
        }
        if valid.is_empty() {
            return out;
        }

        let mut vmap: HashMap<KNode, usize> = HashMap::new();
        let mut splits: HashMap<(usize, usize), Vec<(i32, usize)>> = HashMap::new();
        for chains in valid.values() {
            for chain in chains {
                for &node in chain {
                    if vmap.contains_key(&node) {
                        continue;
                    }
                    let vi = match node {
                        KNode::Vert(v) => v,
                        _ => {
                            let p = knife_node_pos(&self.verts, clicks, node);
                            self.verts.push(p);
                            let vi = self.verts.len() - 1;
                            if let KNode::Edge(u, v, tq) = node {
                                splits.entry((u, v)).or_default().push((tq, vi));
                            }
                            vi
                        }
                    };
                    out.new_verts.push(vi);
                    vmap.insert(node, vi);
                }
            }
        }

        self.ensure_synced();
        let snapshot = self.paint_snapshot();
        let old = std::mem::take(&mut self.faces);
        let mut kept: Vec<(Vec<usize>, Option<usize>)> = Vec::with_capacity(old.len());
        let mut extra: Vec<(Vec<usize>, Option<usize>)> = Vec::new();
        for (fi, f) in old.into_iter().enumerate() {
            let m = f.len();
            let mut poly: Vec<usize> = Vec::with_capacity(m + 2);
            for i in 0..m {
                let (a, b) = (f[i], f[(i + 1) % m]);
                poly.push(a);
                if let Some(list) = splits.get(&(a.min(b), a.max(b))) {
                    let mut l = list.clone();
                    l.sort_by_key(|e| e.0);
                    if a > b {
                        l.reverse();
                    }
                    poly.extend(l.iter().map(|e| e.1));
                }
            }
            let Some(chains) = valid.get(&fi) else {
                kept.push((poly, Some(fi)));
                continue;
            };
            let mut polys = vec![poly];
            for chain in chains {
                let a = vmap[&chain[0]];
                let b = vmap[&chain[chain.len() - 1]];
                let interior: Vec<usize> = chain[1..chain.len() - 1].iter().map(|n| vmap[n]).collect();
                let Some(pi) = polys.iter().position(|p| p.contains(&a) && p.contains(&b)) else { continue };
                if let Some((p1, p2)) = split_poly(&polys[pi], a, b, &interior) {
                    polys[pi] = p1;
                    polys.push(p2);
                    out.cut_faces += 1;
                }
            }
            if polys.len() > 1 {
                out.split_faces.push(fi);
            }
            let mut it = polys.into_iter();
            kept.push((it.next().unwrap_or_default(), Some(fi)));
            extra.extend(it.map(|p| (p, Some(fi))));
        }
        let first_new = kept.len();
        out.new_faces = (first_new..first_new + extra.len()).collect();
        kept.extend(extra);
        self.replace_faces_resampled(&snapshot, kept);
        out
    }
}

impl Modeler {
    pub fn cancel_knife(&mut self) {
        if self.knife.take().is_some() {
            self.status = "knife cancelled".into();
        }
    }

    pub(super) fn toggle_knife(&mut self) {
        if self.bevel.is_some() {
            return;
        }
        if self.knife.is_some() {
            self.cancel_knife();
        } else if matches!(self.mode, EditMode::Face | EditMode::Vertex) {
            self.knife = Some(KnifeState::new(&self.mesh));
            self.gizmo_drag = None;
            self.select_drag = None;
            self.status = KNIFE_HINT.into();
        } else if self.mode != EditMode::Paint {
            self.status = "knife works in Face or Vert mode (1 / 2)".into();
        }
    }

    pub(super) fn knife_hint(&self) -> Option<&'static str> {
        self.knife.as_ref().map(|_| KNIFE_HINT)
    }

    /// Knife keys (K toggle, Enter / Space confirm, Esc cancel, Backspace remove last point).
    /// Returns true when a key was consumed.
    pub(super) fn knife_hotkeys(&mut self, ui: &egui::Ui) -> bool {
        let (k, enter, space, esc, back, blocked) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::K),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Backspace),
                i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt,
            )
        });
        if blocked {
            return false;
        }
        if k {
            self.toggle_knife();
            return true;
        }
        if self.knife.is_none() {
            return false;
        }
        if esc {
            self.cancel_knife();
            true
        } else if enter || space {
            self.confirm_knife();
            true
        } else if back {
            if let Some(st) = self.knife.as_mut() {
                st.points.pop();
            }
            self.status = KNIFE_HINT.into();
            true
        } else {
            false
        }
    }

    pub(super) fn confirm_knife(&mut self) {
        let Some(st) = self.knife.as_ref() else { return };
        if st.points.len() < 2 {
            self.status = "knife: place at least 2 points first".into();
            return;
        }
        if st.rect.is_none() {
            self.cancel_knife();
            return;
        }
        let clicks = st.points.clone();
        let basis = self.camera_basis();
        let mut mesh = self.mesh.clone();
        let out = mesh.knife_cut(basis.0, &clicks, &self.sym_axes());
        if out.cut_faces == 0 {
            self.status = if out.dropped > 0 {
                "knife: nothing to cut here (the cut line must lie on visible faces)".into()
            } else {
                "knife: nothing to cut, the line must cross visible faces".into()
            };
            return;
        }
        self.push_undo();
        self.mesh = mesh;
        self.knife = None;
        self.sel_all = false;
        match self.mode {
            EditMode::Vertex => {
                self.sel_verts = out.new_verts.iter().copied().collect();
                self.sel_vert = self.sel_verts.iter().next_back().copied();
            }
            _ => {
                if !out.new_faces.is_empty() {
                    self.sel_faces = out.new_faces.iter().chain(out.split_faces.iter()).copied().collect();
                    self.sel_face = self.sel_faces.iter().next_back().copied();
                }
            }
        }
        self.clamp_selection();
        let mut msg = format!("knife: cut {} face(s), {} cut vert(s)", out.cut_faces, out.new_verts.len());
        if out.mirrored > 0 {
            msg += &format!(", {} mirrored cut(s)", out.mirrored);
        }
        if out.extended > 0 {
            msg += ", line ends inside a face were extended to the face boundary";
        }
        self.status = msg;
    }

    /// Screen-space picking for knife points: front-most face under the cursor plus snapping.
    fn knife_pick(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<KnifeClick> {
        let (cam, forward, right, up) = *basis;
        let focal = rect.width().min(rect.height()) * 0.95;
        let c = rect.center();
        let dir = forward + right * ((pos.x - c.x) / focal) + up * (-(pos.y - c.y) / focal);
        let facing = self.mesh.knife_facing(cam);

        let mut hit: Option<(f32, Vec3)> = None;
        for fi in 0..self.mesh.faces.len() {
            if !facing[fi] {
                continue;
            }
            let n = self.mesh.face_normal(fi);
            let denom = n.dot(dir);
            if denom >= -1e-6 {
                continue;
            }
            let v0 = self.mesh.verts[self.mesh.faces[fi][0]];
            let t = n.dot(v0 - cam) / denom;
            if t <= 0.05 || hit.is_some_and(|(bt, _)| t >= bt) {
                continue;
            }
            let p = cam + dir * t;
            if self.mesh.point_in_face_3d(fi, p) {
                hit = Some((t, p));
            }
        }
        let depth_ok = |z: f32| hit.map_or(true, |(ht, _)| z <= ht * 1.05 + 0.1);
        let pv: Vec<Option<(Pos2, f32)>> = self.mesh.verts.iter().map(|&v| self.project(v, rect, basis)).collect();

        let mut best_vert: Option<(usize, f32)> = None;
        let mut best_edge: Option<(usize, usize, f32, f32)> = None;
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        for (fi, f) in self.mesh.faces.iter().enumerate() {
            if !facing[fi] {
                continue;
            }
            for i in 0..f.len() {
                let (a, b) = (f[i], f[(i + 1) % f.len()]);
                if let Some((pa, za)) = pv[a] {
                    let d = pa.distance(pos);
                    if d < SNAP_VERT_PX && depth_ok(za) && best_vert.map_or(true, |(_, bd)| d < bd) {
                        best_vert = Some((a, d));
                    }
                }
                let (u, v) = (a.min(b), a.max(b));
                if u == v || !seen.insert((u, v)) {
                    continue;
                }
                let (Some((pu, zu)), Some((pw, zw))) = (pv[u], pv[v]) else { continue };
                let d = dist_to_segment(pos, pu, pw);
                if d >= SNAP_EDGE_PX || best_edge.map_or(false, |(_, _, _, bd)| d >= bd) {
                    continue;
                }
                let ab = pw - pu;
                let ts = ((pos - pu).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                let z = 1.0 / ((1.0 - ts) / zu + ts / zw);
                if depth_ok(z) {
                    let t = ts * zu / (ts * zu + (1.0 - ts) * zw);
                    best_edge = Some((u, v, t, d));
                }
            }
        }
        if let Some((vi, _)) = best_vert {
            return Some(KnifeClick { pos: self.mesh.verts[vi], snap: KnifeSnap::Vert(vi) });
        }
        if let Some((u, v, t, _)) = best_edge {
            let p = self.mesh.verts[u].lerp(self.mesh.verts[v], t);
            return Some(KnifeClick { pos: p, snap: KnifeSnap::Edge(u, v, t) });
        }
        hit.map(|(_, p)| KnifeClick { pos: p, snap: KnifeSnap::Free })
    }

    /// Viewport interaction while the knife is active (replaces selection and gizmo input).
    pub(super) fn knife_input(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        resp: &egui::Response,
        basis: &(Vec3, Vec3, Vec3, Vec3),
    ) {
        if !matches!(self.mode, EditMode::Face | EditMode::Vertex) {
            self.cancel_knife();
            return;
        }
        let sig = (self.mesh.verts.len(), self.mesh.faces.len());
        if self.knife.as_ref().map_or(true, |st| st.sig != sig) {
            self.cancel_knife();
            return;
        }
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let last_screen = self
            .knife
            .as_ref()
            .and_then(|st| st.points.last())
            .and_then(|p| self.project(p.pos, rect, basis))
            .map(|(sp, _)| sp);
        let constrain = |pos: Pos2| -> Pos2 {
            match last_screen {
                Some(l) if ctrl => {
                    let d = pos - l;
                    let step = PI / 4.0;
                    let ang = (d.y.atan2(d.x) / step).round() * step;
                    l + Vec2::new(ang.cos(), ang.sin()) * d.length()
                }
                _ => pos,
            }
        };
        let hover = resp.hover_pos().and_then(|hp| self.knife_pick(constrain(hp), rect, basis));
        let click = if resp.clicked_by(PointerButton::Primary) {
            resp.interact_pointer_pos().and_then(|cp| self.knife_pick(constrain(cp), rect, basis))
        } else {
            None
        };
        let confirm = resp.clicked_by(PointerButton::Secondary);
        if let Some(st) = self.knife.as_mut() {
            st.rect = Some(rect);
            st.hover = hover;
            if let Some(c) = click {
                if st.points.last().map_or(true, |l| l.pos.distance(c.pos) > 1e-4) {
                    st.points.push(c);
                }
            }
        }
        if confirm {
            self.confirm_knife();
        }
    }

    pub(super) fn draw_knife_overlay(&self, painter: &egui::Painter, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) {
        let Some(st) = self.knife.as_ref() else { return };
        let line_col = ACCENT();
        let dot_col = |s: KnifeSnap| match s {
            KnifeSnap::Free => TEXT(),
            KnifeSnap::Edge(..) => YELLOW(),
            KnifeSnap::Vert(_) => GREEN(),
        };
        let pts: Vec<(Pos2, KnifeSnap)> = st
            .points
            .iter()
            .filter_map(|p| self.project(p.pos, rect, basis).map(|(sp, _)| (sp, p.snap)))
            .collect();
        for w in pts.windows(2) {
            painter.line_segment([w[0].0, w[1].0], Stroke::new(2.5_f32, line_col));
        }
        let hover_sp = st
            .hover
            .and_then(|h| self.project(h.pos, rect, basis).map(|(sp, _)| (sp, h.snap)))
            .or_else(|| self.last_hover_pos.map(|p| (p, KnifeSnap::Free)));
        if let (Some(&(last, _)), Some((hp, _))) = (pts.last(), hover_sp) {
            painter.line_segment([last, hp], Stroke::new(1.5_f32, with_alpha(line_col, 170)));
        }
        let hover_pos = st.hover.map(|h| h.pos);
        for mask in knife_masks(&self.sym_axes()) {
            let mut path: Vec<Vec3> = st.points.iter().map(|p| mirror_mask(p.pos, mask)).collect();
            let n = path.len();
            if let Some(h) = hover_pos.filter(|_| n > 0) {
                path.push(mirror_mask(h, mask));
            }
            let sp: Vec<Option<Pos2>> = path.iter().map(|&p| self.project(p, rect, basis).map(|(q, _)| q)).collect();
            for (i, w) in sp.windows(2).enumerate() {
                if let (Some(a), Some(b)) = (w[0], w[1]) {
                    let alpha = if i + 1 >= n { 90 } else { 130 };
                    painter.line_segment([a, b], Stroke::new(2.0_f32, with_alpha(line_col, alpha)));
                }
            }
            for q in sp.iter().take(n).flatten() {
                painter.circle_filled(*q, 3.5_f32, with_alpha(TEXT(), 140));
            }
        }
        for &(sp, snap) in &pts {
            painter.circle_filled(sp, 4.5_f32, dot_col(snap));
            painter.circle_stroke(sp, 4.5_f32, Stroke::new(1.0_f32, BORDER()));
        }
        if let (Some(h), Some((hp, snap))) = (st.hover, hover_sp) {
            painter.circle_stroke(hp, 7.0_f32, Stroke::new(2.0_f32, dot_col(snap)));
            let label = match h.snap {
                KnifeSnap::Free => "surface",
                KnifeSnap::Edge(..) => "edge",
                KnifeSnap::Vert(_) => "vertex",
            };
            painter.text(hp + Vec2::new(12.0, 10.0), Align2::LEFT_TOP, label, ui_font(14.0), dot_col(snap));
        }
    }

    fn knife_demo_points(&self) -> Vec<KnifeClick> {
        let edge = |u: usize, v: usize, t: f32| KnifeClick {
            pos: self.mesh.verts[u].lerp(self.mesh.verts[v], t),
            snap: KnifeSnap::Edge(u, v, t),
        };
        vec![
            edge(4, 7, 0.3),
            KnifeClick { pos: vec3(0.0, 0.55, 0.5), snap: KnifeSnap::Free },
            edge(5, 6, 0.8),
        ]
    }

    fn knife_demo_cut(&mut self) -> usize {
        let pts = self.knife_demo_points();
        let basis = self.camera_basis();
        let mut mesh = self.mesh.clone();
        let out = mesh.knife_cut(basis.0, &pts, &self.sym_axes());
        self.mesh = mesh;
        self.sel_all = false;
        self.sel_verts = out.new_verts.iter().copied().collect();
        self.sel_vert = self.sel_verts.iter().next_back().copied();
        out.cut_faces
    }

    /// Screenshot/test hook for `--action "modeler knife test"` and `--action "modeler knife preview"`.
    pub fn knife_test_action(&mut self, label: &str) {
        self.knife = None;
        self.mode = EditMode::Vertex;
        self.sym_x = label.contains("sym");
        self.mesh = EditMesh::cube();
        if label.ends_with("preview") {
            let mut st = KnifeState::new(&self.mesh);
            st.points = self.knife_demo_points();
            st.hover = None;
            self.knife = Some(st);
            self.status = KNIFE_HINT.into();
            return;
        }
        let cut = self.knife_demo_cut();
        self.wireframe = label.contains("wire");
        self.status = format!("knife test: cut {cut} face(s)");
    }

    /// `--action "modeler paint knife test"`: the painted demo cube with the knife demo cut applied,
    /// so both halves of the cut face keep their paint.
    pub(super) fn debug_paint_knife_scene(&mut self) {
        self.debug_paint_scene();
        self.mode = EditMode::Vertex;
        let cut = self.knife_demo_cut();
        self.status = format!("paint knife test: cut {cut} face(s)");
    }
}

#[cfg(test)]
mod knife_tests {
    use super::*;

    fn closed(mesh: &EditMesh) -> bool {
        let mut directed: HashMap<(usize, usize), usize> = HashMap::new();
        for f in &mesh.faces {
            for i in 0..f.len() {
                *directed.entry((f[i], f[(i + 1) % f.len()])).or_default() += 1;
            }
        }
        directed.iter().all(|(&(a, b), &n)| n == 1 && directed.get(&(b, a)) == Some(&1))
    }

    fn setup(yaw: f32, pitch: f32) -> (Modeler, Rect) {
        let mut m = Modeler::default();
        m.yaw = yaw;
        m.pitch = pitch;
        (m, Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)))
    }

    fn edge_click(m: &EditMesh, u: usize, v: usize, t: f32) -> KnifeClick {
        KnifeClick { pos: m.verts[u].lerp(m.verts[v], t), snap: KnifeSnap::Edge(u, v, t) }
    }

    fn run(m: &Modeler, _rect: Rect, mesh: &mut EditMesh, clicks: &[KnifeClick]) -> KnifeOutcome {
        mesh.knife_cut(m.camera_basis().0, clicks, &[])
    }

    fn run_sym(m: &Modeler, mesh: &mut EditMesh, clicks: &[KnifeClick], axes: &[usize]) -> KnifeOutcome {
        mesh.knife_cut(m.camera_basis().0, clicks, axes)
    }

    fn symmetric_x(mesh: &EditMesh) -> bool {
        mesh.verts.iter().all(|v| mesh.verts.iter().any(|w| w.distance(vec3(-v.x, v.y, v.z)) < 1e-3))
    }

    fn sane(mesh: &EditMesh) {
        assert!(mesh.faces.iter().all(|f| f.len() >= 3));
        for f in &mesh.faces {
            let mut s = f.clone();
            s.sort_unstable();
            s.dedup();
            assert_eq!(s.len(), f.len(), "face repeats a vertex: {f:?}");
            assert!(f.iter().all(|&v| v < mesh.verts.len()));
        }
        for i in 0..mesh.verts.len() {
            for j in (i + 1)..mesh.verts.len() {
                assert!(mesh.verts[i].distance(mesh.verts[j]) > 1e-4, "duplicate verts {i} {j}");
            }
        }
    }

    fn paint_all(mut m: EditMesh) -> EditMesh {
        for fi in 0..m.faces.len() {
            m.face_paint[fi].edit(|px, _| {
                for (i, p) in px.iter_mut().enumerate() {
                    *p = [((i * 7 + fi * 31) % 256) as u8, (fi * 40 % 256) as u8, 200, 255];
                }
            });
        }
        m
    }

    fn assert_attrs_in_sync(m: &EditMesh, label: &str) {
        assert_eq!(m.face_paint.len(), m.faces.len(), "{label}: face_paint desynced");
        assert_eq!(m.face_uv.len(), m.faces.len(), "{label}: face_uv desynced");
        for (fi, (f, uv)) in m.faces.iter().zip(&m.face_uv).enumerate() {
            assert_eq!(uv.len(), f.len(), "{label}: face {fi} has {} corners but {} uvs", f.len(), uv.len());
            assert!(uv.iter().all(|c| c[0].is_finite() && c[1].is_finite()), "{label}: face {fi} has a non-finite uv");
        }
    }

    /// Runs `op` on a painted mesh and checks the face attributes straight away: no explicit sync
    /// and no helper had to repair a desync on the way (`SYNC_FALLBACKS`).
    fn check_op(label: &str, base: EditMesh, op: impl FnOnce(&mut EditMesh)) {
        let mut m = paint_all(base);
        assert_attrs_in_sync(&m, label);
        paint::SYNC_FALLBACKS.with(|c| c.set(0));
        op(&mut m);
        assert_attrs_in_sync(&m, label);
        assert_eq!(paint::SYNC_FALLBACKS.with(|c| c.get()), 0, "{label}: a helper had to repair a desync");
    }

    #[test]
    fn every_face_op_keeps_paint_and_uvs_in_sync() {
        let (m, _) = setup(0.72, 0.48);
        let cam = m.camera_basis().0;
        check_op("extrude", EditMesh::cube(), |m| {
            m.extrude_face(0, 0.3);
        });
        check_op("inset", EditMesh::cube(), |m| {
            m.inset_face(0, 0.5);
        });
        check_op("subdivide_face", EditMesh::cube(), |m| m.subdivide_face(2));
        check_op("subdivide_all", EditMesh::cube(), |m| m.subdivide_all());
        for depth in [0.0, 1.0] {
            check_op("bevel faces cube", EditMesh::cube(), |m| {
                assert!(m.bevel_faces_depth(&[4], 0.1, depth));
            });
            check_op("bevel faces flat", EditMesh::grid(4, 2.0), |m| {
                assert!(m.bevel_faces_depth(&[5, 6, 9, 10], 0.15, depth));
            });
            check_op("bevel faces pinch", EditMesh::grid(4, 2.0), |m| {
                assert!(m.bevel_faces_depth(&[5, 10], 0.1, depth));
            });
        }
        check_op("bevel verts cube", EditMesh::cube(), |m| {
            m.bevel_verts(&[6], 0.2);
        });
        check_op("bevel verts open edge", EditMesh::grid(2, 2.0), |m| {
            m.bevel_verts(&[1], 0.2);
        });
        check_op("bevel verts open corner", EditMesh::grid(2, 2.0), |m| {
            m.bevel_verts(&[0], 0.2);
        });
        check_op("bevel verts interior", EditMesh::grid(2, 2.0), |m| {
            m.bevel_verts(&[4], 0.2);
        });
        check_op("knife sym x", EditMesh::cube(), |m| {
            let clicks = [edge_click(m, 4, 7, 0.3), edge_click(m, 1, 2, 0.3)];
            assert_eq!(m.knife_cut(cam, &clicks, &[0]).mirrored, 1);
        });
        check_op("knife plain", EditMesh::cube(), |m| {
            let clicks = [edge_click(m, 4, 7, 0.4), edge_click(m, 5, 6, 0.4)];
            assert_eq!(m.knife_cut(cam, &clicks, &[]).cut_faces, 1);
        });
        check_op("mirror_x_copy", EditMesh::cube(), |m| m.mirror_x_copy());
        check_op("auto_mirror_x", EditMesh::cube(), |m| m.auto_mirror_x());
        let touching = || {
            let mut m = EditMesh::cube();
            m.append_mesh(EditMesh::cube(), vec3(1.0, 0.0, 0.0));
            m
        };
        check_op("append_mesh", EditMesh::cube(), |m| {
            m.append_mesh(EditMesh::cube(), vec3(3.0, 0.0, 0.0));
        });
        check_op("weld", touching(), |m| {
            assert!(m.weld_vertices(0.01) > 0);
        });
        check_op("merge by distance", touching(), |m| {
            assert!(m.merge_by_distance(0.01) > 0);
        });
        check_op("pinch", EditMesh::cube(), |m| m.pinch_face_to_point(0));
        check_op("pinch grid", EditMesh::grid(3, 2.0), |m| m.pinch_face_to_point(4));
        check_op("delete face", EditMesh::cube(), |m| m.delete_face(0));
        check_op("delete part", touching(), |m| m.delete_part(0));
        check_op("delete vertex", EditMesh::cube(), |m| m.remove_vertex(0));
        check_op("delete vertex grid", EditMesh::grid(2, 2.0), |m| m.remove_vertex(4));
        check_op("duplicate part", EditMesh::cube(), |m| {
            m.duplicate_part(0);
        });
        check_op("flip", EditMesh::cube(), |m| m.flip_normals());
        check_op("recalc", EditMesh::cube(), |m| m.recalc_normals_outward());
    }

    #[test]
    fn deleting_a_vertex_keeps_the_other_corner_uvs() {
        let mut m = paint_all(EditMesh::cube());
        let (face, uvs) = (m.faces[0].clone(), m.face_uv[0].clone());
        let gone = face[1];
        m.remove_vertex(gone);
        assert_attrs_in_sync(&m, "remove_vertex");
        assert_eq!(m.faces[0].len(), 3);
        assert_eq!(m.face_uv[0], vec![uvs[0], uvs[2], uvs[3]]);
    }

    #[test]
    fn horizontal_cut_across_front_face() {
        let (m, rect) = setup(0.0, 0.0);
        let mut mesh = EditMesh::cube();
        let clicks = [edge_click(&mesh, 4, 7, 0.4), edge_click(&mesh, 5, 6, 0.4)];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 1);
        assert_eq!(mesh.faces.len(), 7);
        assert_eq!(mesh.verts.len(), 10);
        assert!(closed(&mesh));
        sane(&mesh);
    }

    #[test]
    fn cut_across_two_faces_over_shared_edge() {
        let (m, rect) = setup(0.72, 0.48);
        let mut mesh = EditMesh::cube();
        let clicks = [edge_click(&mesh, 4, 7, 0.3), edge_click(&mesh, 1, 2, 0.3)];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 2);
        assert_eq!(mesh.faces.len(), 8);
        assert_eq!(mesh.verts.len(), 11);
        assert!(closed(&mesh));
        sane(&mesh);
    }

    #[test]
    fn interior_corner_point_makes_a_bent_cut() {
        let (m, rect) = setup(0.0, 0.0);
        let mut mesh = EditMesh::cube();
        let mid = KnifeClick { pos: vec3(0.0, 0.7, 0.5), snap: KnifeSnap::Free };
        let clicks = [edge_click(&mesh, 4, 7, 0.3), mid, edge_click(&mesh, 5, 6, 0.8)];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 1);
        assert_eq!(mesh.faces.len(), 7);
        assert_eq!(mesh.verts.len(), 11);
        assert!(closed(&mesh));
        sane(&mesh);
    }

    #[test]
    fn polyline_bending_on_a_shared_edge_point() {
        let (m, rect) = setup(0.72, 0.48);
        let mut mesh = EditMesh::cube();
        let clicks = [
            edge_click(&mesh, 4, 7, 0.3),
            edge_click(&mesh, 5, 6, 0.3),
            edge_click(&mesh, 1, 2, 0.3),
        ];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 2);
        assert_eq!(mesh.faces.len(), 8);
        assert_eq!(mesh.verts.len(), 11);
        assert!(closed(&mesh));
        sane(&mesh);
    }

    #[test]
    fn interior_only_segment_splits_the_face_fully() {
        let (m, rect) = setup(0.0, 0.0);
        let mut mesh = EditMesh::cube();
        let clicks = [
            KnifeClick { pos: vec3(-0.2, 0.4, 0.5), snap: KnifeSnap::Free },
            KnifeClick { pos: vec3(0.2, 0.4, 0.5), snap: KnifeSnap::Free },
        ];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 1);
        assert_eq!(out.extended, 2);
        assert_eq!(mesh.faces.len(), 7);
        assert_eq!(mesh.verts.len(), 12);
        assert_eq!(mesh.face_paint.len(), mesh.faces.len());
        assert!(closed(&mesh));
        sane(&mesh);
        for p in [vec3(-0.5, 0.4, 0.5), vec3(0.5, 0.4, 0.5), clicks[0].pos, clicks[1].pos] {
            assert!(mesh.verts.iter().any(|v| v.distance(p) < 1e-4), "missing vert at {p:?}");
        }
    }

    #[test]
    fn mirrored_cut_with_sym_x_is_symmetric() {
        let (m, _) = setup(0.72, 0.48);
        let mut mesh = EditMesh::cube();
        let clicks = [edge_click(&mesh, 4, 7, 0.3), edge_click(&mesh, 1, 2, 0.3)];
        let out = run_sym(&m, &mut mesh, &clicks, &[0]);
        assert_eq!(out.mirrored, 1);
        assert_eq!(mesh.faces.len(), 11);
        assert_eq!(mesh.verts.len(), 15);
        assert_eq!(mesh.face_paint.len(), mesh.faces.len());
        assert!(symmetric_x(&mesh), "vertices are not symmetric under x -> -x");
        assert!(closed(&mesh));
        sane(&mesh);
        let mut plain = EditMesh::cube();
        let one = run(&m, Rect::NOTHING, &mut plain, &clicks);
        assert_eq!(one.cut_faces, 2);
        assert!(!symmetric_x(&plain));
    }

    #[test]
    fn mirrored_cut_reaches_the_hidden_side() {
        let (m, _) = setup(0.72, 0.48);
        let mut mesh = EditMesh::cube();
        let clicks = [edge_click(&mesh, 4, 7, 0.3), edge_click(&mesh, 1, 2, 0.3)];
        run_sym(&m, &mut mesh, &clicks, &[0]);
        // The -X face is back-facing for this camera, yet the mirror of the cut on +X splits it.
        let left = (0..mesh.faces.len()).filter(|&fi| mesh.face_center(fi).x < -0.49).count();
        assert!(left >= 2, "the hidden -X face should be split by the mirrored cut");
    }

    #[test]
    fn cut_on_the_symmetry_plane_is_not_applied_twice() {
        let (m, _) = setup(0.0, 0.9);
        let base = EditMesh::cube();
        let clicks = [edge_click(&base, 7, 6, 0.5), edge_click(&base, 3, 2, 0.5)];
        let mut plain = EditMesh::cube();
        let one = run(&m, Rect::NOTHING, &mut plain, &clicks);
        assert_eq!(one.cut_faces, 1);
        let mut mesh = EditMesh::cube();
        let out = run_sym(&m, &mut mesh, &clicks, &[0]);
        assert_eq!(out.mirrored, 0);
        assert_eq!(out.cut_faces, 1);
        assert_eq!(mesh.faces.len(), plain.faces.len());
        assert_eq!(mesh.verts.len(), plain.verts.len());
        assert!(symmetric_x(&mesh));
        assert!(closed(&mesh));
        sane(&mesh);
    }

    #[test]
    fn sym_xy_cut_applies_three_mirrored_cuts() {
        let (m, _) = setup(0.72, 0.48);
        let mut mesh = EditMesh::cube();
        let clicks = [edge_click(&mesh, 4, 7, 0.3), edge_click(&mesh, 5, 6, 0.7)];
        let out = run_sym(&m, &mut mesh, &clicks, &[0, 2]);
        assert_eq!(out.mirrored, 3);
        assert_eq!(out.cut_faces, 6);
        assert_eq!(mesh.faces.len(), 12);
        assert!(symmetric_x(&mesh));
        assert!(mesh.verts.iter().all(|v| mesh.verts.iter().any(|w| w.distance(vec3(v.x, v.y, -v.z)) < 1e-3)));
        assert_eq!(mesh.face_paint.len(), mesh.faces.len());
        assert!(closed(&mesh));
        sane(&mesh);
    }

    fn two_boxes() -> EditMesh {
        let a = EditMesh::cube();
        let b = EditMesh::box_at(vec3(0.0, 0.5, -2.0), vec3(0.6, 1.0, 1.0));
        let mut verts = a.verts.clone();
        let off = verts.len();
        verts.extend(b.verts.iter().copied());
        let mut faces = a.faces.clone();
        faces.extend(b.faces.iter().map(|f| f.iter().map(|&v| v + off).collect::<Vec<_>>()));
        EditMesh::from_parts(verts, faces)
    }

    #[test]
    fn occluded_back_faces_are_not_cut() {
        let (m, _) = setup(0.0, 0.0);
        let mut mesh = two_boxes();
        let clicks = [edge_click(&mesh, 4, 7, 0.4), edge_click(&mesh, 5, 6, 0.4)];
        let out = run(&m, Rect::NOTHING, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 1, "only the front box face is visible at the cut");
        assert_eq!(mesh.faces.len(), 13);
        assert_eq!(mesh.verts.len(), 18);
        for f in &mesh.faces[6..12] {
            assert_eq!(f.len(), 4, "the box behind must stay uncut");
        }
        assert_eq!(mesh.face_paint.len(), mesh.faces.len());
    }

    #[test]
    fn selecting_after_a_cut_picks_both_halves() {
        let mut m = Modeler::default();
        m.mode = EditMode::Face;
        m.sym_x = true;
        m.yaw = 0.72;
        m.pitch = 0.48;
        m.mesh = EditMesh::cube();
        let mut st = KnifeState::new(&m.mesh);
        st.rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)));
        st.points = vec![edge_click(&m.mesh, 4, 7, 0.3), edge_click(&m.mesh, 1, 2, 0.3)];
        m.knife = Some(st);
        m.confirm_knife();
        assert!(m.knife.is_none());
        assert_eq!(m.mesh.faces.len(), 11);
        assert_eq!(m.mesh.face_paint.len(), m.mesh.faces.len());
        // Back (1), top (4) and bottom (5) are untouched; every half of front/right/left is selected.
        let expect: BTreeSet<usize> = (0..m.mesh.faces.len()).filter(|fi| ![1, 4, 5].contains(fi)).collect();
        assert_eq!(m.sel_faces, expect);
        assert_eq!(m.undo.len(), 1);
    }

    #[test]
    fn diagonal_through_vertex_and_edge_splits_face() {
        let (m, rect) = setup(0.0, 0.0);
        let mut mesh = EditMesh::cube();
        let clicks = [
            KnifeClick { pos: mesh.verts[4], snap: KnifeSnap::Vert(4) },
            edge_click(&mesh, 5, 6, 0.5),
        ];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 1);
        assert_eq!(mesh.faces.len(), 7);
        assert!(closed(&mesh));
        sane(&mesh);
    }

    #[test]
    fn split_halves_inherit_the_face_paint() {
        let (m, rect) = setup(0.0, 0.0);
        let mut mesh = EditMesh::cube();
        let red = [255, 0, 77, 255];
        mesh.fill_faces(&[0], red);
        let clicks = [edge_click(&mesh, 4, 7, 0.4), edge_click(&mesh, 5, 6, 0.4)];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 1);
        assert_eq!(mesh.faces.len(), 7);
        assert_eq!(mesh.face_paint.len(), mesh.faces.len());
        let halves = [0, out.new_faces[0]];
        for fi in halves {
            assert_eq!(mesh.face_paint[fi].uniform(), Some(red), "half {fi} lost its paint");
        }
        for fi in 0..mesh.faces.len() {
            if !halves.contains(&fi) {
                assert!(mesh.face_paint[fi].is_white(), "face {fi} should still be white");
            }
        }
    }

    #[test]
    fn knife_halves_keep_a_half_painted_face_in_place() {
        let (m, rect) = setup(0.0, 0.0);
        let mut mesh = EditMesh::cube();
        let red = [255, 0, 77, 255];
        mesh.face_paint[0].edit(|px, res| {
            for y in 0..res {
                for x in 0..res {
                    px[y * res + x] = if x < res / 2 { red } else { [255, 255, 255, 255] };
                }
            }
        });
        let clicks = [edge_click(&mesh, 4, 5, 0.5), edge_click(&mesh, 6, 7, 0.5)];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 1);
        assert_eq!(mesh.face_paint.len(), mesh.faces.len());
        let halves = [0, out.new_faces[0]];
        let (left, right) = if mesh.face_center(halves[0]).x < mesh.face_center(halves[1]).x {
            (halves[0], halves[1])
        } else {
            (halves[1], halves[0])
        };
        assert_eq!(mesh.face_paint[left].uniform(), Some(red), "left half should be solid red");
        assert!(mesh.face_paint[right].is_white(), "right half should be solid white");
    }

    #[test]
    fn knife_off_center_cut_resamples_the_stripe() {
        let (m, rect) = setup(0.0, 0.0);
        let mut mesh = EditMesh::cube();
        let red = [255, 0, 77, 255];
        // Red stripe on the left quarter of the face only.
        mesh.face_paint[0].edit(|px, res| {
            for y in 0..res {
                for x in 0..res {
                    px[y * res + x] = if x < res / 4 { red } else { [255, 255, 255, 255] };
                }
            }
        });
        // Cut at u = 0.5: left half spans parent u in [0, 0.5], so half of it is red.
        let clicks = [edge_click(&mesh, 4, 5, 0.5), edge_click(&mesh, 6, 7, 0.5)];
        let out = run(&m, rect, &mut mesh, &clicks);
        let halves = [0, out.new_faces[0]];
        let left = if mesh.face_center(halves[0]).x < mesh.face_center(halves[1]).x { halves[0] } else { halves[1] };
        let t = &mesh.face_paint[left];
        let reds = (0..t.res() * t.res()).filter(|i| t.get(i % t.res(), i / t.res()) == red).count();
        let frac = reds as f32 / (t.res() * t.res()) as f32;
        assert!((frac - 0.5).abs() < 0.1, "stripe should fill half of the left half, got {frac}");
    }
}
