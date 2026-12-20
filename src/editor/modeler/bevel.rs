//! Bevel (Ctrl+B): face and vertex bevel geometry plus the interactive width drag.

use super::*;

impl EditMesh {
    /// Chamfers the border of the selected face regions with no depth offset (see `bevel_faces_depth`).
    #[cfg(test)]
    pub(super) fn bevel_faces(&mut self, selected: &[usize], width: f32) -> bool {
        self.bevel_faces_depth(selected, width, 0.0)
    }

    /// Chamfers the border of the selected face fans. Each fan is inset by `width` inside its own
    /// plane; border vertices with a usable outward edge slide `width` along it (a cube-style
    /// chamfer). Border vertices without one (flat regions) stay put and the inner ring is
    /// offset along the normal by `depth * width` (0 = flat inset, 1 = 45 degree band, negative
    /// sinks it). A strip of quads joins the two rings. Fans are split per vertex, so pinch
    /// points get one inner vertex per fan. Returns false when nothing could be beveled.
    pub(super) fn bevel_faces_depth(&mut self, selected: &[usize], width: f32, depth: f32) -> bool {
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
    pub(super) fn bevel_verts(&mut self, selected: &[usize], width: f32) -> Vec<usize> {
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
}

impl Modeler {
    pub(super) fn bevel_inputs(&self) -> Option<(bool, Vec<usize>, Vec<usize>)> {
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
    pub(super) fn apply_bevel_preview(&mut self) -> bool {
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
    pub(super) fn update_bevel_drag(&mut self, pos: Pos2, center: Pos2, shift: bool, ctrl: bool) {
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
    pub(super) fn bevel_center_screen(&self, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Pos2 {
        self.bevel
            .as_ref()
            .and_then(|st| self.project(st.center, rect, basis))
            .map(|(p, _)| p)
            .unwrap_or_else(|| rect.center())
    }

    pub(super) fn confirm_bevel(&mut self) {
        if self.bevel.take().is_some() {
            self.clamp_selection();
            self.status = format!("beveled (width {:.3})", self.bevel_width);
        }
    }

    pub(super) fn cancel_bevel(&mut self) {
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
    pub(super) fn bevel_selected(&mut self) {
        self.begin_bevel();
        if self.bevel.is_some() {
            self.confirm_bevel();
        }
    }
}
