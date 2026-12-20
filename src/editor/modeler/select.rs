//! Selection: picking, box/paint/linked/loop select and the topology walks behind them.

use super::*;

impl EditMesh {
    /// Maps every undirected edge `(lo, hi)` to the faces that use it.
    pub(super) fn edge_faces(&self) -> HashMap<(usize, usize), Vec<usize>> {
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
    pub(super) fn linked_verts(&self, seeds: &[usize]) -> Vec<usize> {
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
    pub(super) fn face_loop(&self, seed: usize, edge: usize) -> Vec<usize> {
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
    pub(super) fn edge_loop_step(&self, emap: &HashMap<(usize, usize), Vec<usize>>, prev: usize, cur: usize) -> Option<usize> {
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
    pub(super) fn edge_loop_verts(&self, a: usize, b: usize) -> Vec<usize> {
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
}

impl Modeler {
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

    /// Drops selected indices that no longer exist after an edit. A vanished active face/vertex
    /// falls back to another still-selected one, never to an unrelated element.
    pub(super) fn clamp_selection(&mut self) {
        let (nf, nv) = (self.mesh.faces.len(), self.mesh.verts.len());
        self.sel_faces.retain(|&fi| fi < nf);
        self.sel_verts.retain(|&vi| vi < nv);
        if self.sel_face.is_none_or(|fi| fi >= nf) {
            self.sel_face = self.sel_faces.iter().next_back().copied();
        }
        if self.sel_vert.is_none_or(|vi| vi >= nv) {
            self.sel_vert = self.sel_verts.iter().next_back().copied();
        }
    }

    pub(super) fn set_face_selection(&mut self, faces: Vec<usize>, add: bool) {
        if !add {
            self.sel_faces.clear();
        }
        self.sel_all = false;
        self.sel_faces.extend(faces.into_iter().filter(|&fi| fi < self.mesh.faces.len()));
        self.sel_face = self.sel_faces.iter().next_back().copied();
    }

    pub(super) fn set_vert_selection(&mut self, verts: Vec<usize>, add: bool) {
        if !add {
            self.sel_verts.clear();
        }
        self.sel_all = false;
        self.sel_verts.extend(verts.into_iter().filter(|&vi| vi < self.mesh.verts.len()));
        self.sel_vert = self.sel_verts.iter().next_back().copied();
    }

    /// Ctrl+I: selects every face (Face mode) or vertex (Vertex mode) that was not selected.
    pub(super) fn invert_selection(&mut self) {
        match self.mode {
            EditMode::Face => {
                let cur: HashSet<usize> = if self.sel_all { (0..self.mesh.faces.len()).collect() } else { self.selected_faces_vec().into_iter().collect() };
                let inv = (0..self.mesh.faces.len()).filter(|f| !cur.contains(f)).collect();
                self.set_face_selection(inv, false);
                self.status = format!("inverted: {} face(s)", self.sel_faces.len());
            }
            EditMode::Vertex => {
                let cur: HashSet<usize> = self.selection_verts().into_iter().collect();
                let inv = (0..self.mesh.verts.len()).filter(|v| !cur.contains(v)).collect();
                self.set_vert_selection(inv, false);
                self.status = format!("inverted: {} vert(s)", self.sel_verts.len());
            }
            _ => {}
        }
    }

    /// Ctrl+Numpad+/-: grows the selection by one ring of neighbours, or shrinks it by one.
    pub(super) fn grow_selection(&mut self, grow: bool) {
        if self.sel_all && grow {
            return;
        }
        let nv = self.mesh.verts.len();
        let mut vert_faces: Vec<Vec<usize>> = vec![Vec::new(); nv];
        for (fi, f) in self.mesh.faces.iter().enumerate() {
            for &vi in f {
                vert_faces[vi].push(fi);
            }
        }
        match self.mode {
            EditMode::Face => {
                let cur: HashSet<usize> = if self.sel_all { (0..self.mesh.faces.len()).collect() } else { self.selected_faces_vec().into_iter().collect() };
                let touches = |fi: usize, pred: &dyn Fn(usize) -> bool| self.mesh.faces[fi].iter().any(|&v| vert_faces[v].iter().any(|&o| pred(o)));
                let next: Vec<usize> = if grow {
                    (0..self.mesh.faces.len()).filter(|&f| cur.contains(&f) || touches(f, &|o| cur.contains(&o))).collect()
                } else {
                    cur.iter().copied().filter(|&f| !touches(f, &|o| !cur.contains(&o))).collect()
                };
                self.set_face_selection(next, false);
                self.status = format!("{}: {} face(s)", if grow { "grown" } else { "shrunk" }, self.sel_faces.len());
            }
            EditMode::Vertex => {
                let cur: HashSet<usize> = self.selection_verts().into_iter().collect();
                let adj = self.mesh.vertex_neighbors();
                let next: Vec<usize> = if grow {
                    (0..nv).filter(|&v| cur.contains(&v) || adj[v].iter().any(|n| cur.contains(n))).collect()
                } else {
                    cur.iter().copied().filter(|&v| adj[v].iter().all(|n| cur.contains(n))).collect()
                };
                self.set_vert_selection(next, false);
                self.status = format!("{}: {} vert(s)", if grow { "grown" } else { "shrunk" }, self.sel_verts.len());
            }
            _ => {}
        }
    }

    /// Rounds the selected vertices (everything with Ctrl+A) to the 0.25 snap grid.
    pub(super) fn snap_selection_to_grid(&mut self) {
        let verts = match self.mode {
            EditMode::Object => self.sel_face.filter(|&f| f < self.mesh.faces.len()).map(|f| self.mesh.unique_verts_of_faces(&self.mesh.connected_faces(f))).unwrap_or_default(),
            _ => self.selection_verts(),
        };
        if verts.is_empty() {
            return;
        }
        self.push_undo();
        for &vi in &verts {
            self.mesh.verts[vi] = (self.mesh.verts[vi] / 0.25).round() * 0.25;
        }
        self.status = format!("snapped {} vert(s) to the 0.25 grid", verts.len());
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
    pub(super) fn select_linked_at(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), add: bool) {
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
    pub(super) fn find_nearest_edge(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<(usize, usize)> {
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
    pub(super) fn pick_loop(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), add: bool) {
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

    pub(super) fn selection_center(&self) -> Option<Vec3> {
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

    pub(super) fn selected_faces_vec(&self) -> Vec<usize> {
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

    pub(super) fn selection_verts(&self) -> Vec<usize> {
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
            EditMode::Object => self.delete_selected_part(),
            EditMode::Sculpt | EditMode::Paint => {}
            EditMode::Vertex => {
                let mut verts = self.selection_verts();
                if !verts.is_empty() {
                    let count = verts.len();
                    verts.sort_unstable_by(|a, b| b.cmp(a));
                    self.push_undo();
                    for vi in verts {
                        self.mesh.remove_vertex(vi);
                    }
                    self.clear_selection();
                    self.status = format!("deleted {count} vertex(es)");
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

    /// Deletes the connected part containing the active face.
    pub(super) fn delete_selected_part(&mut self) {
        if let Some(fi) = self.sel_face.filter(|&f| f < self.mesh.faces.len()) {
            self.push_undo();
            self.mesh.delete_part(fi);
            self.clear_selection();
            self.status = "deleted selected part".into();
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

    pub(super) fn find_picked_face(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<usize> {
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

    pub(super) fn find_picked_vertex(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<usize> {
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

    pub(super) fn pick_face(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), toggle_add: bool) {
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

    pub(super) fn pick_part(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) {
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

    pub(super) fn pick_vertex(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3), toggle_add: bool) {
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
}
