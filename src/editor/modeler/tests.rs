//! Geometry and selection tests for the modeler.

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
fn mirror_twin_faces_are_found_on_a_subdivided_cube() {
    let mut m = EditMesh::cube();
    m.subdivide_all();
    let fi = (0..m.faces.len()).find(|&i| m.face_center(i).x > 0.1 && m.face_normal(i).z > 0.9).unwrap();
    let both = SymMap::build(&m.verts, &[0]).expand_faces(&m.faces, &[fi]);
    assert_eq!(both.len(), 2);
    let twin = both.into_iter().find(|&t| t != fi).unwrap();
    assert!((m.face_center(twin).x + m.face_center(fi).x).abs() < 1e-4);
}

fn is_x_symmetric(m: &EditMesh) -> bool {
    m.verts.iter().all(|v| m.verts.iter().any(|w| w.distance(vec3(-v.x, v.y, v.z)) < 1e-4))
}

#[test]
fn auto_mirror_clips_faces_that_cross_the_plane() {
    // A cube shifted to x in [-0.2, 0.8]: four faces straddle x = 0.
    let mut m = EditMesh::box_at(vec3(0.3, 0.5, 0.0), Vec3::splat(1.0));
    m.auto_mirror_x();
    assert!(m.verts.iter().all(|v| v.x.abs() <= 0.8 + 1e-5), "no stray geometry past the mirror of +X");
    assert!(is_x_symmetric(&m));
    assert!(validate_mesh(&m).boundary.is_empty(), "the result is closed");
    assert_clean(&m, "auto mirror (straddling cube)");
    assert_eq!(m.face_paint.len(), m.faces.len());
}

#[test]
fn auto_mirror_drops_faces_lying_in_the_plane_and_keeps_tiny_detail() {
    // Half box x in [0, 0.01]: its -X face lies in the plane and must not survive.
    let mut m = EditMesh::box_at(vec3(0.005, 0.5, 0.0), vec3(0.01, 1.0, 1.0));
    m.auto_mirror_x();
    assert!(is_x_symmetric(&m));
    assert!((0..m.faces.len()).all(|fi| m.face_normal(fi).x.abs() < 0.9 || m.face_center(fi).x.abs() > 1e-6));
    assert!(m.verts.iter().any(|v| (v.x - 0.01).abs() < 1e-6), "detail 0.01 from the plane is kept, not snapped flat");
    assert!(validate_mesh(&m).boundary.is_empty());
    assert_clean(&m, "auto mirror (thin half box)");
}

#[test]
fn mirror_copy_welds_the_seam() {
    // Half box x in [0, 1] whose -X face lies in the plane.
    let mut m = EditMesh::box_at(vec3(0.5, 0.5, 0.0), Vec3::splat(1.0));
    let verts_before = m.verts.len();
    m.mirror_x_copy();
    assert_eq!(m.verts.len(), verts_before + 4, "the 4 seam vertices are shared, not duplicated");
    assert_eq!(m.faces.len(), 11, "the in-plane face is not copied");
    assert!(is_x_symmetric(&m));
}

#[test]
fn vertex_delete_removes_every_selected_vertex() {
    let mut md = Modeler::default();
    md.mesh = EditMesh::grid(2, 2.0);
    md.mode = EditMode::Vertex;
    let before = md.mesh.verts.len();
    md.sel_verts = [0, 1, 2].into_iter().collect();
    md.sel_vert = Some(2);
    md.delete_selected();
    assert_eq!(md.mesh.verts.len(), before - 3);
    assert!(!md.has_selection(), "nothing stays selected after deleting");
}

#[test]
fn deleting_a_part_leaves_no_ghost_selection() {
    let mut md = Modeler::default();
    md.mesh = EditMesh::cube();
    md.mesh.append_mesh(EditMesh::cube(), vec3(3.0, 0.0, 0.0));
    md.mode = EditMode::Object;
    let last = md.mesh.faces.len() - 1;
    md.sel_face = Some(last);
    md.sel_faces = [last].into_iter().collect();
    md.delete_selected();
    assert_eq!(md.mesh.faces.len(), 6);
    assert!(!md.has_selection());
    // An out-of-range active face (e.g. after undo) is dropped, not moved to another face.
    md.sel_face = Some(40);
    md.clamp_selection();
    assert_eq!(md.sel_face, None);
}

#[test]
fn unsaved_edits_ignore_selection_and_track_mesh_changes() {
    let mut m = Modeler::default();
    assert!(!m.has_unsaved_edits(), "a fresh cube has nothing to save");
    m.sel_faces.insert(1);
    assert!(!m.has_unsaved_edits(), "selection is not an edit");
    m.mesh.verts[0].y += 0.5;
    assert!(m.has_unsaved_edits(), "moving a vertex is an edit");
    m.saved_mesh = m.mesh.clone();
    assert!(!m.has_unsaved_edits(), "after a save it is clean again");
}
