//! Wavefront OBJ import / export and the model files in the project's `assets/` folder.

use super::*;

impl EditMesh {
    /// Parses the geometry plus the per-face `vt` corners and `mtllib` name needed to restore paint.
    pub(super) fn from_obj_full(text: &str) -> Result<(Self, paint::ObjExtras), String> {
        let mut verts = Vec::new();
        let mut faces = Vec::new();
        let mut extras = paint::ObjExtras::default();
        let mut vts: Vec<[f32; 2]> = Vec::new();

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let Some(tag) = parts.next() else {
                continue;
            };
            match tag {
                "mtllib" => {
                    if extras.mtllib.is_none() {
                        extras.mtllib = parts.next().map(|s| s.to_string());
                    }
                }
                "vt" => {
                    let u: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let v: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    vts.push([u, v]);
                }
                "v" => {
                    let x: f32 = parts
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| "invalid vertex x coordinate".to_string())?;
                    let y: f32 = parts
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| "invalid vertex y coordinate".to_string())?;
                    let z: f32 = parts
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| "invalid vertex z coordinate".to_string())?;
                    verts.push(vec3(x, y, z));
                }
                "f" => {
                    let mut indices = Vec::new();
                    let mut corner_vts = Vec::new();
                    for tok in parts {
                        let mut fields = tok.split('/');
                        let v_str = fields.next().unwrap_or("");
                        let vt_str = fields.next().unwrap_or("");
                        if let Ok(raw) = v_str.parse::<isize>() {
                            let idx = if raw > 0 {
                                raw - 1
                            } else if raw < 0 {
                                verts.len() as isize + raw
                            } else {
                                -1
                            };
                            if idx >= 0 && (idx as usize) < verts.len() {
                                indices.push(idx as usize);
                                let vt = vt_str.parse::<isize>().ok().and_then(|r| {
                                    let i = if r > 0 { r - 1 } else { vts.len() as isize + r };
                                    if i >= 0 { vts.get(i as usize).copied() } else { None }
                                });
                                corner_vts.push(vt);
                            }
                        }
                    }
                    if indices.len() >= 3 {
                        faces.push(indices);
                        extras.face_vts.push(corner_vts);
                    }
                }
                _ => {}
            }
        }

        if verts.is_empty() || faces.is_empty() {
            return Err("OBJ has no geometry (missing v/f data)".into());
        }
        Ok((Self::from_parts(verts, faces), extras))
    }

    pub(super) fn to_obj(&self, name: &str) -> String {
        self.to_obj_with(name, None)
    }

    /// With an `atlas`, every face's `vt` points into its own atlas cell (painted model); without,
    /// faces get plain planar UVs.
    pub(super) fn to_obj_with(&self, name: &str, atlas: Option<&paint::Atlas>) -> String {
        let mut out = String::new();
        out.push_str("# Exported by GameStudio Modeler\n");
        if atlas.is_some() {
            out.push_str(&format!("mtllib {name}.mtl\n"));
        }
        out.push_str(&format!("o {name}\n"));

        for v in &self.verts {
            out.push_str(&format!("v {:.5} {:.5} {:.5}\n", v.x, v.y, v.z));
        }

        let mut vt_list: Vec<[f32; 2]> = Vec::new();
        let mut vn_list: Vec<Vec3> = Vec::with_capacity(self.faces.len());
        let mut face_defs: Vec<Vec<(usize, usize, usize)>> = Vec::with_capacity(self.faces.len());

        for (fi, f) in self.faces.iter().enumerate() {
            if f.len() < 3 {
                continue;
            }
            let n = self.face_normal(fi);
            vn_list.push(n);
            let vn_idx = vn_list.len();

            let ref_axis = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
            let tangent = ref_axis.cross(n).normalize_or_zero();
            let bitangent = n.cross(tangent).normalize_or_zero();
            let center = self.face_center(fi);

            let mut corners = Vec::with_capacity(f.len());
            let stored = atlas.map(|_| self.corner_uvs(fi));
            for (k, &vi) in f.iter().enumerate() {
                let d = self.verts[vi] - center;
                let u = d.dot(tangent) + 0.5;
                let v = d.dot(bitangent) + 0.5;
                match (atlas, &stored) {
                    (Some(at), Some(uvs)) => vt_list.push(at.vt(fi, uvs[k][0], uvs[k][1])),
                    _ => vt_list.push([u, v]),
                }
                corners.push((vi + 1, vt_list.len(), vn_idx));
            }
            face_defs.push(corners);
        }

        for uv in &vt_list {
            out.push_str(&format!("vt {:.5} {:.5}\n", uv[0], uv[1]));
        }
        for n in &vn_list {
            out.push_str(&format!("vn {:.5} {:.5} {:.5}\n", n.x, n.y, n.z));
        }
        if atlas.is_some() {
            out.push_str("usemtl gs_paint\n");
        }
        for corners in &face_defs {
            out.push('f');
            for (v, vt, vn) in corners {
                out.push_str(&format!(" {v}/{vt}/{vn}"));
            }
            out.push('\n');
        }
        out
    }
}

impl Modeler {
    pub(super) fn sanitized_name(&self) -> String {
        let s: String = self
            .name
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let trimmed = s.trim_matches('_');
        if trimmed.is_empty() {
            DEFAULT_MODEL_NAME.into()
        } else {
            trimmed.into()
        }
    }

    pub(super) fn list_project_objs(&self, engine: &Engine) -> Vec<String> {
        let dir = engine.root.join("assets");
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("obj")) == Some(true) {
                if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                    names.push(fname.to_string());
                }
            }
        }
        names.sort();
        names
    }

    pub fn list_model_names(&self, engine: &Engine) -> Vec<String> {
        self.list_project_objs(engine)
            .into_iter()
            .filter_map(|fname| {
                std::path::Path::new(&fname)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
            })
            .collect()
    }

    pub fn load_model_by_name(&mut self, engine: &Engine, name: &str) {
        let filename = format!("{name}.obj");
        self.load_obj(engine, &filename);
        self.name = name.into();
    }

    /// Whether the mesh differs from what was last loaded or saved (selection changes don't count).
    pub fn has_unsaved_edits(&self) -> bool {
        let (a, b) = (self.mesh.export("m"), self.saved_mesh.export("m"));
        a.obj != b.obj || a.mtl != b.mtl || a.png.as_ref().map(|p| p.as_raw()) != b.png.as_ref().map(|p| p.as_raw())
    }

    /// Saves the open model if it has unsaved edits (before switching models or quitting).
    pub fn save_if_changed(&mut self, engine: &mut Engine) {
        if self.has_unsaved_edits() {
            self.save_obj(engine);
        }
    }

    pub fn save_current_model(&mut self, engine: &mut Engine) -> Option<String> {
        self.save_obj(engine)
    }

    pub(super) fn load_obj(&mut self, engine: &Engine, filename: &str) {
        if filename.is_empty() {
            self.status = "no OBJ file selected".into();
            return;
        }
        let path = engine.root.join("assets").join(filename);
        match std::fs::read_to_string(&path) {
            Ok(content) => match EditMesh::from_obj_file(&path, &content) {
                Ok(mesh) => {
                    self.push_undo();
                    self.mesh = mesh;
                    self.sel_all = false;
                    self.sel_faces.clear();
                    self.sel_face = if self.mesh.faces.is_empty() { None } else { Some(0) };
                    if let Some(f) = self.sel_face {
                        self.sel_faces.insert(f);
                    }
                    self.sel_vert = if self.mesh.verts.is_empty() { None } else { Some(0) };
                    if let Some(stem) = std::path::Path::new(filename).file_stem().and_then(|s| s.to_str()) {
                        self.name = stem.to_string();
                    }
                    self.saved_mesh = self.mesh.clone();
                    self.status = format!("loaded assets/{filename}");
                }
                Err(e) => {
                    self.status = format!("parse error: {e}");
                }
            },
            Err(e) => {
                self.status = format!("load failed: {e}");
            }
        }
    }

    pub(super) fn save_obj(&mut self, engine: &mut Engine) -> Option<String> {
        let safe = self.sanitized_name();
        let assets_dir = engine.root.join("assets");
        if let Err(e) = std::fs::create_dir_all(&assets_dir) {
            self.status = format!("save failed: {e}");
            return None;
        }
        let path = assets_dir.join(format!("{safe}.obj"));
        match self.write_model_files(&assets_dir, &safe) {
            Ok(painted) => {
                self.saved_mesh = self.mesh.clone();
                engine.rescan();
                engine.reload_model_assets(&path);
                let rel = format!("assets/{safe}.obj");
                self.selected_obj = format!("{safe}.obj");
                self.status = if painted {
                    format!("saved {rel} + {safe}.png/.mtl (painted)")
                } else {
                    match Self::stale_paint_files(&assets_dir, &safe) {
                        stale if stale.is_empty() => format!("saved {rel}"),
                        stale => format!("saved {rel} (old paint files left unused: {})", stale.join(", ")),
                    }
                };
                Some(rel)
            }
            Err(e) => {
                self.status = format!("save failed: {e}");
                None
            }
        }
    }
}
