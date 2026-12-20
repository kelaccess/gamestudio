//! Asset registry: meshes and textures loaded on demand from the project folder and cached by name.
//! GPU uploads happen lazily in the renderer, keyed by the ids handed out here.

use crate::mesh::{self, MeshData};
use image::RgbaImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type MeshId = usize;
pub type TexId = usize;

/// Texture id 0 is always a plain white pixel ("no texture").
pub const WHITE_TEX: TexId = 0;

pub struct Assets {
    pub root: PathBuf,
    pub meshes: Vec<Arc<MeshData>>,
    mesh_names: HashMap<String, MeshId>,
    pub textures: Vec<Arc<RgbaImage>>,
    tex_names: HashMap<String, TexId>,
    /// Texture embedded in a model file (glTF), used when the object has no texture of its own.
    pub mesh_textures: HashMap<MeshId, TexId>,
    /// Bumped whenever the cache is cleared so the renderer can drop its GPU copies.
    pub generation: u64,
}


pub fn ext_of(path: &str) -> String {
    Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

impl Assets {
    pub fn new(root: PathBuf) -> Self {
        let mut a = Self {
            root,
            meshes: Vec::new(),
            mesh_names: HashMap::new(),
            textures: Vec::new(),
            tex_names: HashMap::new(),
            mesh_textures: HashMap::new(),
            generation: 0,
        };
        a.add_builtins();
        a
    }

    fn add_builtins(&mut self) {
        for name in mesh::PRIMITIVES {
            let id = self.meshes.len();
            self.meshes.push(Arc::new(mesh::primitive(name).unwrap()));
            self.mesh_names.insert(name.to_string(), id);
        }
        self.textures.push(Arc::new(RgbaImage::from_pixel(1, 1, image::Rgba([255, 255, 255, 255]))));
        self.tex_names.insert(String::new(), WHITE_TEX);
        // A handy prototyping texture.
        let checker = RgbaImage::from_fn(8, 8, |x, y| {
            if (x / 4 + y / 4) % 2 == 0 {
                image::Rgba([235, 235, 235, 255])
            } else {
                image::Rgba([170, 170, 178, 255])
            }
        });
        self.tex_names.insert("checker".into(), self.textures.len());
        self.textures.push(Arc::new(checker));
        let grid = RgbaImage::from_fn(16, 16, |x, y| {
            if x == 0 || y == 0 {
                image::Rgba([150, 150, 160, 255])
            } else {
                image::Rgba([240, 240, 240, 255])
            }
        });
        self.tex_names.insert("grid".into(), self.textures.len());
        self.textures.push(Arc::new(grid));
    }

    /// Drops every cached file asset (called on restart so edited files are re-read).
    pub fn reset(&mut self, root: PathBuf) {
        self.root = root;
        self.meshes.clear();
        self.mesh_names.clear();
        self.textures.clear();
        self.tex_names.clear();
        self.mesh_textures.clear();
        self.generation += 1;
        self.add_builtins();
    }

    pub fn resolve(&self, name: &str) -> PathBuf {
        let p = Path::new(name);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.root.join(p)
        }
    }

    pub fn mesh(&mut self, name: &str) -> Result<MeshId, String> {
        if let Some(&id) = self.mesh_names.get(name) {
            return Ok(id);
        }
        let ctx = |e: String| format!("can't load mesh '{name}': {e}");
        let mut ext = ext_of(name);
        let path = if ext.is_empty() {
            let candidates = [
                format!("assets/{name}.obj"),
                format!("assets/{name}.glb"),
                format!("assets/{name}.gltf"),
                format!("{name}.obj"),
            ];
            let mut found = None;
            for cand in &candidates {
                let p = self.resolve(cand);
                if p.exists() {
                    ext = ext_of(cand);
                    found = Some(p);
                    break;
                }
            }
            match found {
                Some(p) => p,
                None => {
                    return Err(format!(
                        "unknown mesh '{name}' (use a primitive like \"cube\", a model name in assets/, or an .obj/.gltf/.glb file)"
                    ));
                }
            }
        } else {
            self.resolve(name)
        };
        let (data, tex) = match ext.as_str() {
            "obj" => (mesh::load_obj(&path).map_err(ctx)?, None),
            "gltf" | "glb" => mesh::load_gltf(&path).map_err(ctx)?,
            _ => return Err(format!("unknown mesh '{name}' (use a primitive like \"cube\" or an .obj/.gltf/.glb file)")),
        };
        let id = self.meshes.len();
        self.meshes.push(Arc::new(data));
        self.mesh_names.insert(name.to_string(), id);
        if let Some(img) = tex {
            let tid = self.textures.len();
            self.textures.push(Arc::new(img));
            self.mesh_textures.insert(id, tid);
        }
        Ok(id)
    }

    pub fn texture(&mut self, name: &str) -> Result<TexId, String> {
        if let Some(&id) = self.tex_names.get(name) {
            return Ok(id);
        }
        let path = self.resolve(name);
        let img = image::open(&path).map_err(|e| format!("can't load texture '{name}': {e}"))?.to_rgba8();
        let id = self.textures.len();
        self.textures.push(Arc::new(img));
        self.tex_names.insert(name.to_string(), id);
        Ok(id)
    }
}
