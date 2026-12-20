//! Blender-style subdivision and face-splitting tools: Simple (grid cuts), Smooth (Catmull-Clark),
//! Poke (fan to the center), Triangulate and Tris to Quads. Every op keeps paint in place and
//! inserts the new edge points into untouched neighbours so the surface never cracks.

use super::*;

/// The Subdivide menu entries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum SubdivKind {
    Simple,
    Smooth,
    Poke,
    Triangulate,
    TrisToQuads,
}

impl SubdivKind {
    pub(super) const ALL: [SubdivKind; 5] =
        [SubdivKind::Simple, SubdivKind::Smooth, SubdivKind::Poke, SubdivKind::Triangulate, SubdivKind::TrisToQuads];

    pub(super) fn label(self) -> &'static str {
        match self {
            SubdivKind::Simple => "Simple",
            SubdivKind::Smooth => "Smooth",
            SubdivKind::Poke => "Poke",
            SubdivKind::Triangulate => "Triangulate",
            SubdivKind::TrisToQuads => "Tris to Quads",
        }
    }

    pub(super) fn help(self) -> &'static str {
        match self {
            SubdivKind::Simple => "Cut every edge into equal parts: quads become a grid of quads, triangles a grid of triangles",
            SubdivKind::Smooth => "Catmull-Clark: split into quads and round the shape off (like a Subdivision Surface)",
            SubdivKind::Poke => "Add a vertex in the middle of each face and fan triangles to it",
            SubdivKind::Triangulate => "Split faces into triangles (quads along their shorter diagonal)",
            SubdivKind::TrisToQuads => "Join pairs of neighbouring triangles that lie flat into quads",
        }
    }

    /// Whether the Cuts / Levels slider applies.
    pub(super) fn uses_count(self) -> bool {
        matches!(self, SubdivKind::Simple | SubdivKind::Smooth)
    }

    /// Whether the newly selectable child faces should stay selected after the op.
    pub(super) fn keep_selection(self) -> bool {
        !matches!(self, SubdivKind::TrisToQuads)
    }
}

/// Shared new vertices on edges, keyed by the sorted vertex pair and stored in min -> max order.
#[derive(Default)]
struct EdgePoints(HashMap<(usize, usize), Vec<usize>>);

impl EdgePoints {
    fn key(a: usize, b: usize) -> (usize, usize) {
        if a < b { (a, b) } else { (b, a) }
    }

    /// Points strictly between `a` and `b`, ordered from `a` to `b` (empty if the edge is not cut).
    fn along(&self, a: usize, b: usize) -> Vec<usize> {
        match self.0.get(&Self::key(a, b)) {
            Some(p) if a < b => p.clone(),
            Some(p) => p.iter().rev().copied().collect(),
            None => Vec::new(),
        }
    }

    /// A face with the cut points of its edges inserted (the same outline, no cracks).
    fn with_inserted(&self, f: &[usize]) -> Vec<usize> {
        let n = f.len();
        let mut out = Vec::with_capacity(n * 2);
        for i in 0..n {
            out.push(f[i]);
            out.extend(self.along(f[i], f[(i + 1) % n]));
        }
        out
    }
}

impl EditMesh {
    /// Valid, de-duplicated face indices.
    fn face_set(&self, faces: &[usize]) -> BTreeSet<usize> {
        faces.iter().copied().filter(|&f| f < self.faces.len() && self.faces[f].len() >= 3).collect()
    }

    /// Runs one Subdivide menu entry on `faces`. `count` is the number of cuts (Simple) or levels
    /// (Smooth). Returns the indices of the faces that replaced the input faces.
    pub(super) fn subdivide_kind(&mut self, kind: SubdivKind, faces: &[usize], count: usize) -> Vec<usize> {
        match kind {
            SubdivKind::Simple => self.subdivide_simple(faces, count),
            SubdivKind::Smooth => {
                let mut sel: Vec<usize> = faces.to_vec();
                for _ in 0..count.clamp(1, 3) {
                    sel = self.subdivide_smooth(&sel);
                }
                sel
            }
            SubdivKind::Poke => self.poke_faces(faces),
            SubdivKind::Triangulate => self.triangulate_faces(faces),
            SubdivKind::TrisToQuads => self.tris_to_quads(faces),
        }
    }

    /// Simple subdivide with `cuts` points per edge. Quads become (cuts + 1)^2 quads, triangles
    /// (cuts + 1)^2 triangles, other polygons a fan around their center.
    pub(super) fn subdivide_simple(&mut self, faces: &[usize], cuts: usize) -> Vec<usize> {
        let sel = self.face_set(faces);
        if sel.is_empty() {
            return Vec::new();
        }
        let cuts = cuts.clamp(1, 8);
        let m = cuts + 1;
        let snapshot = self.paint_snapshot();
        let mut edges = EdgePoints::default();
        for &fi in &sel {
            let f = self.faces[fi].clone();
            for i in 0..f.len() {
                let key = EdgePoints::key(f[i], f[(i + 1) % f.len()]);
                if !edges.0.contains_key(&key) {
                    let (pa, pb) = (self.verts[key.0], self.verts[key.1]);
                    let pts = (1..=cuts)
                        .map(|k| {
                            self.verts.push(pa.lerp(pb, k as f32 / m as f32));
                            self.verts.len() - 1
                        })
                        .collect();
                    edges.0.insert(key, pts);
                }
            }
        }

        let old = self.faces.clone();
        let mut new_faces = Vec::with_capacity(old.len() + sel.len() * m * m);
        let mut children = Vec::new();
        for (fi, f) in old.iter().enumerate() {
            if !sel.contains(&fi) {
                new_faces.push((edges.with_inserted(f), Some(fi)));
                continue;
            }
            let start = new_faces.len();
            let side = |i: usize| edges.along(f[i], f[(i + 1) % f.len()]);
            match f.len() {
                4 => {
                    let (s0, s1, s2, s3) = (side(0), side(1), side(2), side(3));
                    let c = [self.verts[f[0]], self.verts[f[1]], self.verts[f[2]], self.verts[f[3]]];
                    // g[i][j]: i runs along f0 -> f1, j along f0 -> f3.
                    let mut g = vec![vec![0usize; m + 1]; m + 1];
                    for i in 0..=m {
                        for j in 0..=m {
                            g[i][j] = match (i, j) {
                                (0, 0) => f[0],
                                (_, 0) if i == m => f[1],
                                (_, _) if i == m && j == m => f[2],
                                (0, _) if j == m => f[3],
                                (_, 0) => s0[i - 1],
                                (_, _) if i == m => s1[j - 1],
                                (_, _) if j == m => s2[m - 1 - i],
                                (0, _) => s3[m - 1 - j],
                                _ => {
                                    let (u, v) = (i as f32 / m as f32, j as f32 / m as f32);
                                    let p = c[0].lerp(c[1], u).lerp(c[3].lerp(c[2], u), v);
                                    self.verts.push(p);
                                    self.verts.len() - 1
                                }
                            };
                        }
                    }
                    for i in 0..m {
                        for j in 0..m {
                            new_faces.push((vec![g[i][j], g[i + 1][j], g[i + 1][j + 1], g[i][j + 1]], Some(fi)));
                        }
                    }
                }
                3 => {
                    let (s0, s1, s2) = (side(0), side(1), side(2));
                    let (a, b, c) = (self.verts[f[0]], self.verts[f[1]], self.verts[f[2]]);
                    // p[i][j] = a + (b - a) i / m + (c - a) j / m, for i + j <= m.
                    let mut p = vec![vec![usize::MAX; m + 1]; m + 1];
                    for i in 0..=m {
                        for j in 0..=(m - i) {
                            p[i][j] = match (i, j) {
                                (0, 0) => f[0],
                                (_, 0) if i == m => f[1],
                                (0, _) if j == m => f[2],
                                (_, 0) => s0[i - 1],
                                (0, _) => s2[m - 1 - j],
                                _ if i + j == m => s1[j - 1],
                                _ => {
                                    let q = a + (b - a) * (i as f32 / m as f32) + (c - a) * (j as f32 / m as f32);
                                    self.verts.push(q);
                                    self.verts.len() - 1
                                }
                            };
                        }
                    }
                    for i in 0..m {
                        for j in 0..(m - i) {
                            new_faces.push((vec![p[i][j], p[i + 1][j], p[i][j + 1]], Some(fi)));
                            if i + j + 1 < m {
                                new_faces.push((vec![p[i + 1][j], p[i + 1][j + 1], p[i][j + 1]], Some(fi)));
                            }
                        }
                    }
                }
                n => {
                    let center = f.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.verts[vi]) / n as f32;
                    self.verts.push(center);
                    let cv = self.verts.len() - 1;
                    if cuts == 1 {
                        for i in 0..n {
                            let next = side(i)[0];
                            let prev = side((i + n - 1) % n)[0];
                            new_faces.push((vec![f[i], next, cv, prev], Some(fi)));
                        }
                    } else {
                        let ring = edges.with_inserted(f);
                        for k in 0..ring.len() {
                            new_faces.push((vec![ring[k], ring[(k + 1) % ring.len()], cv], Some(fi)));
                        }
                    }
                }
            }
            children.extend(start..new_faces.len());
        }
        self.replace_faces_resampled(&snapshot, new_faces);
        children
    }

    /// One Catmull-Clark step on `faces`. Vertices shared with unselected faces stay put and the
    /// unselected neighbours get the new edge midpoints, so a partial smooth never tears the mesh.
    pub(super) fn subdivide_smooth(&mut self, faces: &[usize]) -> Vec<usize> {
        let sel = self.face_set(faces);
        if sel.is_empty() {
            return Vec::new();
        }
        let snapshot = self.paint_snapshot();
        let old_verts = self.verts.clone();
        let old = self.faces.clone();
        let face_pt: HashMap<usize, Vec3> = sel
            .iter()
            .map(|&fi| (fi, old[fi].iter().fold(Vec3::ZERO, |acc, &vi| acc + old_verts[vi]) / old[fi].len() as f32))
            .collect();

        // Edge -> faces using it (whole mesh), and per-vertex info.
        let mut edge_faces: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (fi, f) in old.iter().enumerate() {
            for i in 0..f.len() {
                edge_faces.entry(EdgePoints::key(f[i], f[(i + 1) % f.len()])).or_default().push(fi);
            }
        }
        let mut vert_faces: Vec<Vec<usize>> = vec![Vec::new(); old_verts.len()];
        for (fi, f) in old.iter().enumerate() {
            for &vi in f {
                vert_faces[vi].push(fi);
            }
        }

        // Edge points.
        let mut edges = EdgePoints::default();
        for (&key, users) in &edge_faces {
            let sel_users: Vec<usize> = users.iter().copied().filter(|f| sel.contains(f)).collect();
            if sel_users.is_empty() {
                continue;
            }
            let mid = (old_verts[key.0] + old_verts[key.1]) * 0.5;
            let p = if users.len() == 2 && sel_users.len() == 2 {
                (old_verts[key.0] + old_verts[key.1] + face_pt[&sel_users[0]] + face_pt[&sel_users[1]]) * 0.25
            } else {
                mid
            };
            self.verts.push(p);
            edges.0.insert(key, vec![self.verts.len() - 1]);
        }

        // Move original vertices that only selected faces use.
        let mut moved = vec![false; old_verts.len()];
        for &fi in &sel {
            for &vi in &old[fi] {
                moved[vi] = true;
            }
        }
        for vi in 0..old_verts.len() {
            if !moved[vi] || vert_faces[vi].iter().any(|f| !sel.contains(f)) {
                continue;
            }
            let mut nbrs: Vec<usize> = Vec::new();
            let mut boundary: Vec<usize> = Vec::new();
            for &fi in &vert_faces[vi] {
                let f = &old[fi];
                let k = f.iter().position(|&x| x == vi).unwrap_or(0);
                for nb in [f[(k + 1) % f.len()], f[(k + f.len() - 1) % f.len()]] {
                    if !nbrs.contains(&nb) {
                        nbrs.push(nb);
                        if edge_faces.get(&EdgePoints::key(vi, nb)).is_some_and(|u| u.len() == 1) {
                            boundary.push(nb);
                        }
                    }
                }
            }
            let p = old_verts[vi];
            self.verts[vi] = match boundary.len() {
                0 => {
                    let n = vert_faces[vi].len() as f32;
                    let fa = vert_faces[vi].iter().fold(Vec3::ZERO, |acc, f| acc + face_pt[f]) / n;
                    let ra = nbrs.iter().fold(Vec3::ZERO, |acc, &nb| acc + (p + old_verts[nb]) * 0.5) / nbrs.len().max(1) as f32;
                    (fa + ra * 2.0 + p * (n - 3.0)) / n
                }
                2 => (p * 6.0 + old_verts[boundary[0]] + old_verts[boundary[1]]) / 8.0,
                _ => p,
            };
        }

        let mut new_faces = Vec::with_capacity(old.len() + sel.len() * 4);
        let mut children = Vec::new();
        for (fi, f) in old.iter().enumerate() {
            if !sel.contains(&fi) {
                new_faces.push((edges.with_inserted(f), Some(fi)));
                continue;
            }
            self.verts.push(face_pt[&fi]);
            let cv = self.verts.len() - 1;
            let n = f.len();
            for i in 0..n {
                let next = edges.along(f[i], f[(i + 1) % n])[0];
                let prev = edges.along(f[(i + n - 1) % n], f[i])[0];
                children.push(new_faces.len());
                new_faces.push((vec![f[i], next, cv, prev], Some(fi)));
            }
        }
        self.replace_faces_resampled(&snapshot, new_faces);
        children
    }

    /// Poke: a center vertex per face with a triangle fan around it.
    pub(super) fn poke_faces(&mut self, faces: &[usize]) -> Vec<usize> {
        let sel = self.face_set(faces);
        let snapshot = self.paint_snapshot();
        let old = self.faces.clone();
        let mut new_faces = Vec::with_capacity(old.len() + sel.len() * 4);
        let mut children = Vec::new();
        for (fi, f) in old.iter().enumerate() {
            if !sel.contains(&fi) {
                new_faces.push((f.clone(), Some(fi)));
                continue;
            }
            self.verts.push(f.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.verts[vi]) / f.len() as f32);
            let cv = self.verts.len() - 1;
            for i in 0..f.len() {
                children.push(new_faces.len());
                new_faces.push((vec![f[i], f[(i + 1) % f.len()], cv], Some(fi)));
            }
        }
        self.replace_faces_resampled(&snapshot, new_faces);
        children
    }

    /// Splits faces into triangles: quads along the shorter diagonal, other polygons as a fan.
    pub(super) fn triangulate_faces(&mut self, faces: &[usize]) -> Vec<usize> {
        let sel = self.face_set(faces);
        let snapshot = self.paint_snapshot();
        let old = self.faces.clone();
        let mut new_faces = Vec::with_capacity(old.len() + sel.len() * 2);
        let mut children = Vec::new();
        for (fi, f) in old.iter().enumerate() {
            if !sel.contains(&fi) || f.len() == 3 {
                if sel.contains(&fi) {
                    children.push(new_faces.len());
                }
                new_faces.push((f.clone(), Some(fi)));
                continue;
            }
            let start = if f.len() == 4 {
                let d02 = self.verts[f[0]].distance_squared(self.verts[f[2]]);
                let d13 = self.verts[f[1]].distance_squared(self.verts[f[3]]);
                usize::from(d13 < d02)
            } else {
                0
            };
            let n = f.len();
            for k in 1..n - 1 {
                children.push(new_faces.len());
                new_faces.push((vec![f[start], f[(start + k) % n], f[(start + k + 1) % n]], Some(fi)));
            }
        }
        self.replace_faces_resampled(&snapshot, new_faces);
        children
    }

    /// Joins pairs of neighbouring triangles into quads when they are nearly flat (under 40
    /// degrees apart), the quad is convex and both carry the same paint. Flattest pairs go first.
    pub(super) fn tris_to_quads(&mut self, faces: &[usize]) -> Vec<usize> {
        let sel: BTreeSet<usize> = self.face_set(faces).into_iter().filter(|&f| self.faces[f].len() == 3).collect();
        let snapshot = self.paint_snapshot();
        let mut edge_tris: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for &fi in &sel {
            let f = &self.faces[fi];
            for i in 0..3 {
                edge_tris.entry(EdgePoints::key(f[i], f[(i + 1) % 3])).or_default().push(fi);
            }
        }
        let same_paint = |a: usize, b: usize| -> bool {
            match (self.face_paint.get(a), self.face_paint.get(b)) {
                (Some(ta), Some(tb)) => ta.uniform().is_some() && ta.uniform() == tb.uniform(),
                _ => true,
            }
        };
        let mut cands: Vec<(f32, usize, usize, [usize; 4])> = Vec::new();
        for (&(x, y), tris) in &edge_tris {
            let [t1, t2] = tris[..] else { continue };
            if !same_paint(t1, t2) {
                continue;
            }
            let (n1, n2) = (self.face_normal(t1), self.face_normal(t2));
            let dot = n1.dot(n2);
            if dot < 40f32.to_radians().cos() {
                continue;
            }
            // Rotate t1 so the shared edge is its first edge (a -> b), then the quad is a, q, b, p.
            let f1 = &self.faces[t1];
            let f2 = &self.faces[t2];
            let Some(k) = (0..3).find(|&k| EdgePoints::key(f1[k], f1[(k + 1) % 3]) == (x, y)) else { continue };
            let (a, b, p) = (f1[k], f1[(k + 1) % 3], f1[(k + 2) % 3]);
            let Some(q) = f2.iter().copied().find(|&v| v != a && v != b) else { continue };
            let quad = [a, q, b, p];
            let normal = (n1 + n2).normalize_or_zero();
            let convex = (0..4).all(|i| {
                let (p0, p1, p2) = (self.verts[quad[i]], self.verts[quad[(i + 1) % 4]], self.verts[quad[(i + 2) % 4]]);
                (p1 - p0).cross(p2 - p1).dot(normal) > 1e-7
            });
            if convex {
                cands.push((1.0 - dot, t1, t2, quad));
            }
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut used: HashSet<usize> = HashSet::new();
        let mut joined: HashMap<usize, [usize; 4]> = HashMap::new();
        for (_, t1, t2, quad) in cands {
            if used.contains(&t1) || used.contains(&t2) {
                continue;
            }
            used.insert(t1);
            used.insert(t2);
            joined.insert(t1, quad);
        }
        let old = self.faces.clone();
        let mut new_faces = Vec::with_capacity(old.len());
        let mut children = Vec::new();
        for (fi, f) in old.iter().enumerate() {
            if let Some(quad) = joined.get(&fi) {
                children.push(new_faces.len());
                new_faces.push((quad.to_vec(), Some(fi)));
            } else if !used.contains(&fi) {
                if sel.contains(&fi) {
                    children.push(new_faces.len());
                }
                new_faces.push((f.clone(), Some(fi)));
            }
        }
        self.replace_faces_resampled(&snapshot, new_faces);
        children
    }
}

impl Modeler {
    /// Faces Subdivide works on: everything (Ctrl+A), the picked part (Part mode), the selected
    /// faces (Face mode) or the faces whose corners are all selected (Vertex mode).
    fn subdiv_targets(&self) -> Vec<usize> {
        if self.sel_all {
            return (0..self.mesh.faces.len()).collect();
        }
        match self.mode {
            EditMode::Object => self.sel_face.filter(|&f| f < self.mesh.faces.len()).map(|f| self.mesh.connected_faces(f)).unwrap_or_default(),
            EditMode::Vertex => {
                let sel: HashSet<usize> = self.selection_verts().into_iter().collect();
                (0..self.mesh.faces.len()).filter(|&f| self.mesh.faces[f].iter().all(|v| sel.contains(v))).collect()
            }
            _ => self.selected_faces_vec(),
        }
    }

    /// Runs the chosen Subdivide entry and keeps the result selected.
    pub(super) fn apply_subdivide(&mut self) {
        let faces = self.subdiv_targets();
        if faces.is_empty() {
            self.status = "subdivide: select faces first (Ctrl+A for all)".into();
            return;
        }
        let kind = self.subdiv_kind;
        self.push_undo();
        let before = self.mesh.faces.len();
        let children = self.mesh.subdivide_kind(kind, &faces, self.subdiv_count);
        if kind.keep_selection() && !self.sel_all && self.mode == EditMode::Face {
            self.set_face_selection(children, false);
        }
        self.sel_faces.retain(|&f| f < self.mesh.faces.len());
        self.clamp_selection();
        self.status = format!("{}: {} -> {} faces", kind.label().to_lowercase(), before, self.mesh.faces.len());
    }

    /// Subdivide picker (type, cuts / levels, Apply) shared by Face Ops and Mesh tools.
    pub(super) fn draw_subdivide_controls(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new(new_tag("Subdivide")).font(ui_font()).color(DIM()));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let resp = egui::ComboBox::from_id_salt(("modeler_subdiv_kind", ui.id()))
                .selected_text(self.subdiv_kind.label())
                .show_ui(ui, |ui| {
                    for k in SubdivKind::ALL {
                        let r = ui.selectable_label(self.subdiv_kind == k, k.label());
                        if tip(r, k.help()).clicked() {
                            self.subdiv_kind = k;
                        }
                    }
                });
            tip(resp.response, self.subdiv_kind.help());
            if self.subdiv_kind.uses_count() {
                let (name, max) = if self.subdiv_kind == SubdivKind::Smooth { ("Levels", 3) } else { ("Cuts", 8) };
                self.subdiv_count = self.subdiv_count.clamp(1, max);
                tip(
                    ui.add(egui::DragValue::new(&mut self.subdiv_count).range(1..=max).prefix(format!("{name} "))),
                    "Simple: points added on each edge. Smooth: how many times to repeat",
                );
            }
            let b = egui::Button::new(egui::RichText::new("Apply").font(ui_font()).color(TEXT())).fill(PANEL_HI());
            if tip(ui.add(b), "Subdivide the selection (all faces with Ctrl+A, the whole part in Part mode)").clicked() {
                self.apply_subdivide();
            }
        });
    }

    /// E: extrude the selected faces along their normals.
    pub(super) fn extrude_selected(&mut self) {
        let d = self.extrude_dist;
        self.per_face_op("extruded", |m, fi| m.extrude_face(fi, d));
    }

    /// I: inset the selected faces.
    pub(super) fn inset_selected(&mut self) {
        let s = self.inset_scale;
        self.per_face_op("inset", |m, fi| m.inset_face(fi, s));
    }

    /// Applies `op` to each selected face (highest index first) and selects the results.
    fn per_face_op(&mut self, verb: &str, op: impl Fn(&mut EditMesh, usize) -> Option<usize>) {
        let mut faces = self.selected_faces_vec();
        if faces.is_empty() {
            return;
        }
        faces.sort_unstable_by(|a, b| b.cmp(a));
        self.push_undo();
        let mut new_sel = BTreeSet::new();
        for fi in faces {
            if let Some(nf) = op(&mut self.mesh, fi) {
                new_sel.insert(nf);
            }
        }
        self.sel_faces = new_sel;
        self.sel_face = self.sel_faces.iter().next_back().copied();
        self.sel_all = false;
        self.status = format!("{verb} {} face(s)", self.sel_faces.len());
    }
}

#[cfg(test)]
impl EditMesh {
    /// Simple subdivide (1 cut) of every face.
    pub(super) fn subdivide_all(&mut self) {
        let all: Vec<usize> = (0..self.faces.len()).collect();
        self.subdivide_simple(&all, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every edge is used by exactly two faces (closed, no cracks or T-junction holes).
    fn closed(m: &EditMesh) -> bool {
        let mut count: HashMap<(usize, usize), usize> = HashMap::new();
        for f in &m.faces {
            for i in 0..f.len() {
                *count.entry(EdgePoints::key(f[i], f[(i + 1) % f.len()])).or_default() += 1;
            }
        }
        count.values().all(|&c| c == 2)
    }

    fn all(m: &EditMesh) -> Vec<usize> {
        (0..m.faces.len()).collect()
    }

    #[test]
    fn simple_cuts_make_grids_and_stay_closed() {
        let mut m = EditMesh::cube();
        m.subdivide_simple(&all(&m), 2);
        assert_eq!(m.faces.len(), 6 * 9);
        assert!(closed(&m));
        let mut t = EditMesh::cube();
        t.triangulate_faces(&all(&t));
        t.subdivide_simple(&all(&t), 3);
        assert_eq!(t.faces.len(), 12 * 16);
        assert!(closed(&t));
    }

    #[test]
    fn partial_subdivide_has_no_cracks() {
        for kind in SubdivKind::ALL {
            let mut m = EditMesh::cube();
            m.subdivide_kind(kind, &[0, 2], 2);
            assert!(closed(&m), "{kind:?} left a crack");
            assert_eq!(m.faces.len(), m.face_paint.len());
            assert_eq!(m.faces.len(), m.face_uv.len());
        }
    }

    #[test]
    fn smooth_rounds_the_cube() {
        let mut m = EditMesh::cube();
        m.subdivide_smooth(&all(&m));
        assert_eq!(m.faces.len(), 24);
        assert!(closed(&m));
        let r: Vec<f32> = m.verts.iter().map(|v| (*v - vec3(0.0, 0.5, 0.0)).length()).collect();
        let corner = r.iter().cloned().fold(0.0, f32::max);
        assert!(corner < 0.5 * 3f32.sqrt() - 0.05, "corners pulled in: {corner}");
    }

    #[test]
    fn triangulate_then_join_gives_quads_back() {
        let mut m = EditMesh::cube();
        m.triangulate_faces(&all(&m));
        assert_eq!(m.faces.len(), 12);
        assert!(m.faces.iter().all(|f| f.len() == 3));
        m.tris_to_quads(&all(&m));
        assert_eq!(m.faces.len(), 6);
        assert!(m.faces.iter().all(|f| f.len() == 4));
        assert!(closed(&m));
    }

    #[test]
    fn subdivide_keeps_uniform_paint() {
        let mut m = EditMesh::cube();
        m.fill_faces(&[0], [200, 10, 10, 255]);
        m.subdivide_simple(&[0], 1);
        let red = m.face_paint.iter().filter(|t| t.uniform() == Some([200, 10, 10, 255])).count();
        assert_eq!(red, 4);
    }
}
