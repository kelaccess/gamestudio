//! Simplified Blender/Blockbench-style 3D model editor that loads and exports Wavefront `.obj` files in `assets/`.

use super::style::*;
use crate::engine::Engine;
use egui::{Align2, Color32, CornerRadius, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};
use glam::{vec3, Vec3};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::f32::consts::{PI, TAU};

mod bevel;
mod color;
mod debug;
mod input;
mod knife;
mod mesh;
mod obj;
mod paint;
mod primitives;
mod sculpt;
mod select;
mod subdiv;
mod symmetry;
mod ui;
mod view;
#[cfg(test)]
mod tests;
use knife::KnifeState;
use paint::{FaceTile, PaintState, PaintTool};
use subdiv::SubdivKind;
use symmetry::{mirror_mask, sym_images, Mask, SymMap, NO_MASK};
use color::{from_c32, mix_color, scale_color, to_c32, with_alpha};
use view::SoftBuf;

const MAX_UNDO: usize = 32;
const DEFAULT_MODEL_NAME: &str = "my_model";
const SNAP_STEP: f32 = 0.25_f32;

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditMode {
    Face,
    Vertex,
    Object,
    Sculpt,
    Paint,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SelectTool {
    Box,
    Paint,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SculptBrush {
    Draw,
    Inflate,
    Smooth,
    Grab,
    Flatten,
    Pinch,
}

enum SelectDrag {
    Box { start: Pos2, cur: Pos2, add: bool, sub: bool },
    Paint { sub: bool },
}

struct SculptStroke {
    brush: SculptBrush,
    invert: bool,
    start_screen: Pos2,
    /// Grab brush: `(vertex, start position, falloff weight, world units per pixel)`.
    grab_verts: Vec<(usize, Vec3, f32, f32)>,
    /// Twins for live symmetry, built from the mesh as it was when the stroke started.
    sym: SymMap,
}

fn edge_key(a: usize, b: usize) -> (usize, usize) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Pre-bevel snapshot and parameters for the interactive Ctrl+B drag.
struct BevelState {
    base: EditMesh,
    face_mode: bool,
    faces: Vec<usize>,
    verts: Vec<usize>,
    /// World-space selection center the drag distance is measured from.
    center: Vec3,
    /// Cursor-to-center distance (px) at the first frame, `None` until the first mouse sample.
    start_dist: Option<f32>,
    /// Last raw cursor-to-center distance (px), used to scale deltas for Shift precision.
    prev_dist: f32,
    /// Effective (precision-scaled) cursor-to-center distance (px).
    eff_dist: f32,
    start_width: f32,
    saved_sel: (BTreeSet<usize>, Option<usize>, BTreeSet<usize>, Option<usize>, bool),
}

#[derive(Clone, Copy, PartialEq)]
struct GizmoDrag {
    axis: usize,
    start_screen: Pos2,
    axis_screen_dir: Vec2,
    world_per_px: f32,
    start_center: Vec3,
}

#[derive(Clone)]
struct EditMesh {
    verts: Vec<Vec3>,
    /// Polygons (tris, quads, or n-gons) with CCW outward winding.
    faces: Vec<Vec<usize>>,
    /// Per-face paint tile, parallel to `faces`. Never push/remove faces directly: use
    /// `push_face_from`, `remove_face_at`, `retain_valid_faces` or `replace_faces_from` (see paint.rs).
    face_paint: Vec<FaceTile>,
    /// Per-face, per-corner uv into the face's tile (parallel to `faces` and each face's vertex
    /// list). Anchors the paint to the surface so vertex moves deform the picture instead of
    /// re-projecting it; edited only through the helpers in paint.rs.
    face_uv: Vec<Vec<[f32; 2]>>,
    /// Edge length in texels of every face tile (8, 16 or 32).
    tile_res: usize,
}


/// Interactive 3D modeler panel state.
pub struct Modeler {
    mesh: EditMesh,
    mode: EditMode,
    sel_face: Option<usize>,
    sel_faces: BTreeSet<usize>,
    sel_vert: Option<usize>,
    sel_verts: BTreeSet<usize>,
    sel_all: bool,
    select_tool: SelectTool,
    select_drag: Option<SelectDrag>,
    xray: bool,
    sym_x: bool,
    sym_y: bool,
    sym_z: bool,
    sculpt_brush: SculptBrush,
    sculpt_radius: f32,
    sculpt_strength: f32,
    sculpt_stroke: Option<SculptStroke>,
    paint: PaintState,
    /// Twins of the vertices being dragged by the gizmo (built when the drag starts).
    gizmo_sym: Option<SymMap>,
    last_hover_pos: Option<Pos2>,
    pub sensitivity: f32,
    extrude_dist: f32,
    inset_scale: f32,
    bevel_width: f32,
    /// Normal offset of the inner ring on flat regions, as a multiple of the width (1.0 = 45 degrees).
    bevel_depth: f32,
    bevel: Option<BevelState>,
    /// Twins of the vertex being edited in the X/Y/Z fields (built when the edit starts).
    field_sym: Option<SymMap>,
    swallow_click: bool,
    yaw: f32,
    pitch: f32,
    dist: f32,
    target: Vec3,
    wireframe: bool,
    snap: bool,
    pub name: String,
    /// The mesh as last loaded/saved/started, to tell whether there are unsaved edits.
    saved_mesh: EditMesh,
    selected_obj: String,
    status: String,
    undo: Vec<EditMesh>,
    redo_stack: Vec<EditMesh>,
    drag_undo_pushed: bool,
    gizmo_drag: Option<GizmoDrag>,
    gizmo_start_verts: Vec<(usize, Vec3)>,
    hovered_gizmo_axis: Option<usize>,
    knife: Option<KnifeState>,
    tex: Option<egui::TextureHandle>,
    subdiv_kind: SubdivKind,
    /// Cuts (Simple) or levels (Smooth) for Subdivide.
    subdiv_count: usize,
    /// Preference: the Tools panel lives in a left-panel tab and a toolbar row instead of on the right.
    pub tools_left: bool,
    /// Which tab the left panel shows when `tools_left` is on.
    left_tools_tab: bool,
    /// Whether the floating toolbar shows its quick-action row (`tools_left` only).
    quick_row: bool,
}

impl Default for Modeler {
    fn default() -> Self {
        Self {
            mesh: EditMesh::cube(),
            mode: EditMode::Face,
            sel_face: Some(0),
            sel_faces: BTreeSet::from([0]),
            sel_vert: Some(0),
            sel_verts: BTreeSet::from([0]),
            sel_all: false,
            select_tool: SelectTool::Box,
            select_drag: None,
            xray: false,
            sym_x: false,
            sym_y: false,
            sym_z: false,
            sculpt_brush: SculptBrush::Draw,
            sculpt_radius: 48.0,
            sculpt_strength: 0.35,
            sculpt_stroke: None,
            paint: PaintState::default(),
            gizmo_sym: None,
            last_hover_pos: None,
            sensitivity: 1.0,
            extrude_dist: 0.4,
            inset_scale: 0.75,
            bevel_width: 0.1,
            bevel_depth: 1.0,
            bevel: None,
            field_sym: None,
            swallow_click: false,
            yaw: 0.72,
            pitch: 0.48,
            dist: 3.6,
            target: vec3(0.0, 0.5, 0.0),
            wireframe: false,
            snap: false,
            name: DEFAULT_MODEL_NAME.into(),
            saved_mesh: EditMesh::cube(),
            selected_obj: String::new(),
            status: "ready".into(),
            undo: Vec::new(),
            redo_stack: Vec::new(),
            drag_undo_pushed: false,
            gizmo_drag: None,
            gizmo_start_verts: Vec::new(),
            hovered_gizmo_axis: None,
            knife: None,
            tex: None,
            subdiv_kind: SubdivKind::Simple,
            subdiv_count: 1,
            tools_left: false,
            left_tools_tab: false,
            quick_row: true,
        }
    }
}

impl Modeler {
    fn push_undo(&mut self) {
        if self.undo.len() >= MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(self.mesh.clone());
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn perform_undo(&mut self) {
        if self.bevel.is_some() {
            self.cancel_bevel();
            return;
        }
        self.knife = None;
        if let Some(prev) = self.undo.pop() {
            if self.redo_stack.len() >= MAX_UNDO {
                self.redo_stack.remove(0);
            }
            self.redo_stack.push(self.mesh.clone());
            self.mesh = prev;
            self.mesh.sync_face_attrs();
            self.clamp_selection();
            self.status = "undid last edit".into();
        }
    }

    pub fn perform_redo(&mut self) {
        if self.bevel.is_some() {
            return;
        }
        self.knife = None;
        if let Some(next) = self.redo_stack.pop() {
            if self.undo.len() >= MAX_UNDO {
                self.undo.remove(0);
            }
            self.undo.push(self.mesh.clone());
            self.mesh = next;
            self.mesh.sync_face_attrs();
            self.clamp_selection();
            self.status = "redid edit".into();
        }
    }

    fn sym_axes(&self) -> Vec<usize> {
        [(self.sym_x, 0usize), (self.sym_y, 1), (self.sym_z, 2)]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, axis)| axis)
            .collect()
    }

    /// Twin map of the current mesh for the enabled symmetry axes.
    fn sym_map(&self) -> SymMap {
        SymMap::build(&self.mesh.verts, &self.sym_axes())
    }

    /// `verts` plus their twins across every enabled symmetry axis (and combinations).
    fn expand_verts_sym(&self, verts: &[usize]) -> Vec<usize> {
        self.sym_map().expand(verts)
    }

    /// `faces` plus their mirrored twins across every enabled symmetry axis (and combinations).
    fn expand_faces_sym(&self, faces: &[usize]) -> Vec<usize> {
        let map = self.sym_map();
        if map.is_empty() {
            return faces.to_vec();
        }
        map.expand_faces(&self.mesh.faces, faces)
    }

    fn append_primitive(&mut self, prim: EditMesh, label: &str) {
        self.push_undo();
        let new_face = self.mesh.append_mesh(prim, Vec3::ZERO);
        self.sel_all = false;
        self.sel_faces.clear();
        self.sel_faces.insert(new_face);
        self.sel_face = Some(new_face);
        self.status = format!("appended {label}");
    }

    /// Appends a named primitive (`"cube"`, `"sphere"`, `"plane"`, `"cylinder"`, `"cone"`,
    /// `"capsule"`, `"ramp"`, `"pyramid"`) to the mesh, pushes undo, selects it, and updates status.
    pub fn add_primitive(&mut self, kind: &str) {
        if self.bevel.is_some() {
            return;
        }
        if let Some((mut prim, label)) = EditMesh::primitive_by_kind(kind) {
            prim.scale_uniform(0.6);
            self.append_primitive(prim, label);
        } else {
            self.status = format!("unknown primitive: {kind}");
        }
    }

    pub fn new_model(&mut self) {
        self.push_undo();
        self.mesh = EditMesh::cube();
        self.sel_all = false;
        self.sel_faces.clear();
        self.sel_face = if self.mesh.faces.is_empty() { None } else { Some(0) };
        if let Some(f) = self.sel_face {
            self.sel_faces.insert(f);
        }
        self.sel_vert = if self.mesh.verts.is_empty() { None } else { Some(0) };
        self.gizmo_drag = None;
        self.name = DEFAULT_MODEL_NAME.into();
        self.saved_mesh = self.mesh.clone();
        self.selected_obj.clear();
        self.status = "new cube model".into();
    }

}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    p.distance(proj)
}

fn point_in_poly(p: Pos2, poly: &[Pos2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        let cond = (a.y > p.y) != (b.y > p.y)
            && p.x < (b.x - a.x) * (p.y - a.y) / ((b.y - a.y) + 1e-6) + a.x;
        if cond {
            inside = !inside;
        }
        j = i;
    }
    inside
}
