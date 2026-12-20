//! Knife tool for the 3D Modeler (K in Face or Vertex mode).
//!
//! Clicks drop cut points on the surface of the mesh (snapping to vertices and edges). Confirming
//! cuts every front-facing face the polyline crosses: crossed edges get a shared new vertex on both
//! neighbour faces and each crossed face is split in two along the cut. The geometry is pure
//! (`EditMesh::knife_cut`) so it can be unit tested without a UI.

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
    pub cut_faces: usize,
    pub dropped: usize,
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

    /// Cuts the mesh along the polyline `clicks` as seen from `cam_pos`. `proj` maps world points
    /// to screen space and is used to decide which part of each cut plane lies between two clicks.
    pub(super) fn knife_cut(
        &mut self,
        cam_pos: Vec3,
        clicks: &[KnifeClick],
        proj: &dyn Fn(Vec3) -> Option<Pos2>,
    ) -> KnifeOutcome {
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
        let facing = self.knife_facing(cam_pos);
        let mut chords: BTreeMap<usize, Vec<(KNode, KNode)>> = BTreeMap::new();

        for k in 0..clicks.len().saturating_sub(1) {
            let (a, b) = (clicks[k], clicks[k + 1]);
            let (Some(a2), Some(b2)) = (proj(a.pos), proj(b.pos)) else { continue };
            let ab2 = b2 - a2;
            let len2 = ab2.length_sq();
            if len2 < 1.0 {
                continue;
            }
            let cross = (a.pos - cam_pos).cross(b.pos - cam_pos);
            let cl = cross.length();
            if cl < 1e-5 * (a.pos - cam_pos).length() * (b.pos - cam_pos).length() {
                continue;
            }
            let normal = cross / cl;
            let s_of = |p: Vec3| proj(p).map(|p2| (p2 - a2).dot(ab2) / len2);

            for fi in 0..self.faces.len() {
                if !facing[fi] {
                    continue;
                }
                let f = &self.faces[fi];
                let m = f.len();
                let d: Vec<f32> = f.iter().map(|&vi| normal.dot(self.verts[vi] - cam_pos)).collect();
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
                    if pair[0].1 != pair[1].1 {
                        chords.entry(fi).or_default().push((pair[0].1, pair[1].1));
                    }
                }
            }
        }

        let mut valid: BTreeMap<usize, Vec<Vec<KNode>>> = BTreeMap::new();
        for (fi, cs) in &chords {
            for chain in assemble_chains(cs) {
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

        self.sync_face_attrs();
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
        let Some(rect) = st.rect else {
            self.cancel_knife();
            return;
        };
        let clicks = st.points.clone();
        let basis = self.camera_basis();
        let mut mesh = self.mesh.clone();
        let out = mesh.knife_cut(basis.0, &clicks, &|p| self.project(p, rect, &basis).map(|(sp, _)| sp));
        if out.cut_faces == 0 {
            self.status = if out.dropped > 0 {
                "knife: a cut must cross a face edge (dangling ends are dropped)".into()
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
                    self.sel_faces = out.new_faces.iter().copied().collect();
                    self.sel_face = self.sel_faces.iter().next_back().copied();
                }
            }
        }
        self.clamp_selection();
        self.status = format!("knife: cut {} face(s), {} cut vert(s)", out.cut_faces, out.new_verts.len());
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
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let basis = self.camera_basis();
        let mut mesh = self.mesh.clone();
        let out = mesh.knife_cut(basis.0, &pts, &|p| self.project(p, rect, &basis).map(|(sp, _)| sp));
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

    fn run(m: &Modeler, rect: Rect, mesh: &mut EditMesh, clicks: &[KnifeClick]) -> KnifeOutcome {
        let basis = m.camera_basis();
        mesh.knife_cut(basis.0, clicks, &|p| m.project(p, rect, &basis).map(|(sp, _)| sp))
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
    fn dangling_interior_endpoints_are_dropped() {
        let (m, rect) = setup(0.0, 0.0);
        let mut mesh = EditMesh::cube();
        let clicks = [
            KnifeClick { pos: vec3(-0.2, 0.4, 0.5), snap: KnifeSnap::Free },
            KnifeClick { pos: vec3(0.2, 0.4, 0.5), snap: KnifeSnap::Free },
        ];
        let out = run(&m, rect, &mut mesh, &clicks);
        assert_eq!(out.cut_faces, 0);
        assert_eq!(mesh.faces.len(), 6);
        assert_eq!(mesh.verts.len(), 8);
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
