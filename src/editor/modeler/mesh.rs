//! Editable polygon mesh: queries (normals, centers, parts) and topology operations.

use super::*;

impl EditMesh {
    pub(super) fn append_mesh(&mut self, mut other: EditMesh, offset: Vec3) -> usize {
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

    pub(super) fn count_components(&self) -> usize {
        self.list_components().len()
    }

    /// Returns `(seed_face, face_count)` for each connected component in the mesh.
    pub(super) fn list_components(&self) -> Vec<(usize, usize)> {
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

    pub(super) fn connected_faces(&self, seed_face: usize) -> Vec<usize> {
        self.connected_faces_multi(&[seed_face])
    }

    /// Every face connected (through shared vertices) to any of `seeds`.
    pub(super) fn connected_faces_multi(&self, seeds: &[usize]) -> Vec<usize> {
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

    pub(super) fn unique_verts_of_faces(&self, face_indices: &[usize]) -> Vec<usize> {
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

    pub(super) fn face_center(&self, fi: usize) -> Vec3 {
        let f = &self.faces[fi];
        if f.is_empty() {
            return Vec3::ZERO;
        }
        let sum = f.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.verts[vi]);
        sum / (f.len() as f32)
    }

    pub(super) fn part_center(&self, seed_face: usize) -> Vec3 {
        let faces = self.connected_faces(seed_face);
        let verts = self.unique_verts_of_faces(&faces);
        if verts.is_empty() {
            return Vec3::ZERO;
        }
        let sum = verts.iter().fold(Vec3::ZERO, |acc, &vi| acc + self.verts[vi]);
        sum / (verts.len() as f32)
    }

    pub(super) fn tri_count(&self) -> usize {
        self.faces.iter().map(|f| f.len().saturating_sub(2)).sum()
    }

    /// Computes outward unit normal using Newell's method.
    pub(super) fn face_normal(&self, fi: usize) -> Vec3 {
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

    pub(super) fn extrude_face(&mut self, fi: usize, dist: f32) -> Option<usize> {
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

    pub(super) fn inset_face(&mut self, fi: usize, scale: f32) -> Option<usize> {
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

    pub(super) fn scale_face(&mut self, fi: usize, factor: f32) {
        if fi >= self.faces.len() {
            return;
        }
        let center = self.face_center(fi);
        let verts = self.unique_verts_of_faces(&[fi]);
        for vi in verts {
            self.verts[vi] = center + (self.verts[vi] - center) * factor;
        }
    }

    pub(super) fn pinch_face_to_point(&mut self, fi: usize) {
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

    pub(super) fn subdivide_face(&mut self, fi: usize) {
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

    pub(super) fn subdivide_all(&mut self) {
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

    pub(super) fn move_face(&mut self, fi: usize, delta: Vec3) {
        if fi >= self.faces.len() {
            return;
        }
        let verts = self.unique_verts_of_faces(&[fi]);
        for vi in verts {
            self.verts[vi] += delta;
        }
    }

    pub(super) fn delete_face(&mut self, fi: usize) {
        if fi >= self.faces.len() {
            return;
        }
        self.remove_face_at(fi);
        self.prune_unused_verts();
    }

    pub(super) fn duplicate_part(&mut self, seed_face: usize) -> Option<usize> {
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

    pub(super) fn delete_part(&mut self, seed_face: usize) {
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

    pub(super) fn weld_vertices(&mut self, threshold: f32) -> usize {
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

    pub(super) fn prune_unused_verts(&mut self) {
        self.prune_unused_verts_map();
    }

    /// Drops vertices no face uses and returns the old-to-new index map.
    pub(super) fn prune_unused_verts_map(&mut self) -> HashMap<usize, usize> {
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

    /// Appends a mirror image of the whole model across x = 0. Vertices on the plane are shared
    /// (the seam is welded) and faces lying in the plane are not doubled.
    pub(super) fn mirror_x_copy(&mut self) {
        let eps = symmetry::tolerance(&self.verts);
        self.mirror_faces_x(eps);
    }

    /// Mirrors every face across x = 0 and appends the copies, welding vertices that lie on the
    /// plane (|x| <= eps). Faces lying entirely in the plane are not copied.
    pub(super) fn mirror_faces_x(&mut self, eps: f32) {
        let n = self.verts.len();
        let mut map = vec![0usize; n];
        for i in 0..n {
            let v = self.verts[i];
            if v.x.abs() <= eps {
                self.verts[i].x = 0.0;
                map[i] = i;
            } else {
                map[i] = self.verts.len();
                self.verts.push(vec3(-v.x, v.y, v.z));
            }
        }
        for fi in 0..self.faces.len() {
            let f = self.faces[fi].clone();
            if f.iter().all(|&vi| map[vi] == vi) {
                continue;
            }
            let mirrored: Vec<usize> = f.iter().rev().map(|&vi| map[vi]).collect();
            self.push_face_mirrored(mirrored, Some(fi));
        }
    }

    pub(super) fn ground(&mut self) {
        if self.verts.is_empty() {
            return;
        }
        let min_y = self.verts.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
        for v in &mut self.verts {
            v.y -= min_y;
        }
    }

    pub(super) fn center_xz(&mut self) {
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

    pub(super) fn flip_normals(&mut self) {
        for fi in 0..self.faces.len() {
            self.flip_face_winding(fi);
        }
    }

    pub(super) fn vertex_normals(&self) -> Vec<Vec3> {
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

    pub(super) fn vertex_neighbors(&self) -> Vec<Vec<usize>> {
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

    pub(super) fn smooth_verts(&mut self, verts: &[usize], factor: f32) {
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

    /// Blender-style Auto Mirror X: cuts the model at x = 0, throws the -X half away, mirrors the
    /// +X half onto it and welds the seam. Faces crossing the plane are clipped (neighbours share
    /// the new seam vertex) and faces lying in the plane are dropped (they would end up inside).
    pub(super) fn auto_mirror_x(&mut self) {
        let eps = symmetry::tolerance(&self.verts);
        for v in &mut self.verts {
            if v.x.abs() <= eps {
                v.x = 0.0;
            }
        }
        let snapshot = self.paint_snapshot();
        let mut seam: HashMap<(usize, usize), usize> = HashMap::new();
        let mut kept: Vec<(Vec<usize>, Option<usize>)> = Vec::new();
        for fi in 0..self.faces.len() {
            let f = self.faces[fi].clone();
            let xs: Vec<f32> = f.iter().map(|&vi| self.verts[vi].x).collect();
            if xs.iter().all(|&x| x <= 0.0) {
                continue;
            }
            if xs.iter().all(|&x| x >= 0.0) {
                kept.push((f, Some(fi)));
                continue;
            }
            let mut poly = Vec::with_capacity(f.len() + 2);
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                let (xa, xb) = (xs[k], xs[(k + 1) % f.len()]);
                if xa >= 0.0 {
                    poly.push(a);
                }
                if (xa > 0.0 && xb < 0.0) || (xa < 0.0 && xb > 0.0) {
                    let verts = &mut self.verts;
                    let cut = *seam.entry(edge_key(a, b)).or_insert_with(|| {
                        let t = xa / (xa - xb);
                        let mut p = verts[a].lerp(verts[b], t);
                        p.x = 0.0;
                        verts.push(p);
                        verts.len() - 1
                    });
                    poly.push(cut);
                }
            }
            if poly.len() >= 3 {
                kept.push((poly, Some(fi)));
            }
        }
        if kept.is_empty() {
            return;
        }
        self.replace_faces_resampled(&snapshot, kept);
        self.prune_unused_verts();
        self.mirror_faces_x(0.0);
    }

    pub(super) fn merge_by_distance(&mut self, eps: f32) -> usize {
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

    pub(super) fn recalc_normals_outward(&mut self) {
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

    pub(super) fn rotate_y_90(&mut self) {
        for v in &mut self.verts {
            let x = v.x;
            let z = v.z;
            v.x = z;
            v.z = -x;
        }
    }

    pub(super) fn scale_uniform(&mut self, factor: f32) {
        for v in &mut self.verts {
            *v *= factor;
        }
    }
}
