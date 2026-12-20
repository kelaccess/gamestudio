//! Prebuilt demo scenes for the `--action "modeler ... test"` screenshot harness.

use super::*;

impl Modeler {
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
        } else if which == "paint close" {
            // Close, steep camera: strong perspective shows any texture sliding on the surface.
            self.debug_paint_scene();
            self.dist = 1.6;
            self.pitch = 0.9;
            self.yaw = 0.35;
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
}
