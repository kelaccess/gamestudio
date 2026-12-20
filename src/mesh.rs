//! CPU-side mesh data: built-in primitives plus OBJ and glTF loading.

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3};
use std::f32::consts::{PI, TAU};
use std::path::Path;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

impl Vertex {
    pub fn new(pos: Vec3, normal: Vec3, uv: [f32; 2]) -> Self {
        Self { pos: pos.into(), normal: normal.into(), uv, color: [1.0; 4] }
    }
}

pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub min: Vec3,
    pub max: Vec3,
    /// Radius of a sphere around the local origin that contains the whole mesh.
    pub radius: f32,
}

impl MeshData {
    pub fn new(vertices: Vec<Vertex>, indices: Vec<u32>) -> Self {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        let mut radius: f32 = 0.0;
        for v in &vertices {
            let p = Vec3::from(v.pos);
            min = min.min(p);
            max = max.max(p);
            radius = radius.max(p.length());
        }
        if vertices.is_empty() {
            min = Vec3::ZERO;
            max = Vec3::ZERO;
        }
        Self { vertices, indices, min, max, radius }
    }
}

/// Names of every built-in primitive mesh, in id order.
pub const PRIMITIVES: &[&str] = &["cube", "sphere", "plane", "cylinder", "cone", "capsule", "ramp"];

pub fn primitive(name: &str) -> Option<MeshData> {
    Some(match name {
        "cube" => cube(),
        "sphere" => sphere(24, 16),
        "plane" => plane(),
        "cylinder" => cylinder(24),
        "cone" => cone(24),
        "capsule" => capsule(20, 8),
        "ramp" => ramp(),
        _ => return None,
    })
}

/// Unit cube centred on the origin (size 1).
pub fn cube() -> MeshData {
    let mut v = Vec::new();
    let mut i = Vec::new();
    let faces = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ];
    for (n, u, w) in faces {
        let base = v.len() as u32;
        let c = n * 0.5;
        let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
        for (a, b) in corners {
            let p = c + u * a + w * b;
            v.push(Vertex::new(p, n, [a + 0.5, 0.5 - b]));
        }
        i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    MeshData::new(v, i)
}

/// Sphere with radius 0.5.
pub fn sphere(segs: u32, rings: u32) -> MeshData {
    let mut v = Vec::new();
    let mut i = Vec::new();
    for r in 0..=rings {
        let t = r as f32 / rings as f32;
        let phi = t * PI;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let th = u * TAU;
            let n = Vec3::new(phi.sin() * th.sin(), phi.cos(), phi.sin() * th.cos());
            v.push(Vertex::new(n * 0.5, n, [u, t]));
        }
    }
    let row = segs + 1;
    for r in 0..rings {
        for s in 0..segs {
            let a = r * row + s;
            let b = a + row;
            i.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    MeshData::new(v, i)
}

/// Flat 1x1 square on the XZ plane facing up.
pub fn plane() -> MeshData {
    let n = Vec3::Y;
    let v = vec![
        Vertex::new(Vec3::new(-0.5, 0.0, -0.5), n, [0.0, 0.0]),
        Vertex::new(Vec3::new(-0.5, 0.0, 0.5), n, [0.0, 1.0]),
        Vertex::new(Vec3::new(0.5, 0.0, 0.5), n, [1.0, 1.0]),
        Vertex::new(Vec3::new(0.5, 0.0, -0.5), n, [1.0, 0.0]),
    ];
    MeshData::new(v, vec![0, 1, 2, 0, 2, 3])
}

fn ring_side(v: &mut Vec<Vertex>, i: &mut Vec<u32>, segs: u32, r0: f32, y0: f32, r1: f32, y1: f32) {
    let base = v.len() as u32;
    let slope = (r0 - r1) / (y1 - y0);
    for s in 0..=segs {
        let u = s as f32 / segs as f32;
        let th = u * TAU;
        let (sn, cs) = th.sin_cos();
        let n = Vec3::new(sn, slope, cs).normalize();
        v.push(Vertex::new(Vec3::new(sn * r0, y0, cs * r0), n, [u, 1.0]));
        v.push(Vertex::new(Vec3::new(sn * r1, y1, cs * r1), n, [u, 0.0]));
    }
    for s in 0..segs {
        let a = base + s * 2;
        i.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
    }
}

fn disc(v: &mut Vec<Vertex>, i: &mut Vec<u32>, segs: u32, r: f32, y: f32, up: bool) {
    let n = if up { Vec3::Y } else { Vec3::NEG_Y };
    let c = v.len() as u32;
    v.push(Vertex::new(Vec3::new(0.0, y, 0.0), n, [0.5, 0.5]));
    for s in 0..=segs {
        let th = s as f32 / segs as f32 * TAU;
        let (sn, cs) = th.sin_cos();
        v.push(Vertex::new(Vec3::new(sn * r, y, cs * r), n, [0.5 + sn * 0.5, 0.5 + cs * 0.5]));
    }
    for s in 0..segs {
        let a = c + 1 + s;
        if up {
            i.extend_from_slice(&[c, a, a + 1]);
        } else {
            i.extend_from_slice(&[c, a + 1, a]);
        }
    }
}

/// Cylinder with radius 0.5 and height 1, centred on the origin.
pub fn cylinder(segs: u32) -> MeshData {
    let mut v = Vec::new();
    let mut i = Vec::new();
    ring_side(&mut v, &mut i, segs, 0.5, -0.5, 0.5, 0.5);
    disc(&mut v, &mut i, segs, 0.5, 0.5, true);
    disc(&mut v, &mut i, segs, 0.5, -0.5, false);
    MeshData::new(v, i)
}

/// Cone with base radius 0.5 and height 1, centred on the origin.
pub fn cone(segs: u32) -> MeshData {
    let mut v = Vec::new();
    let mut i = Vec::new();
    ring_side(&mut v, &mut i, segs, 0.5, -0.5, 0.0001, 0.5);
    disc(&mut v, &mut i, segs, 0.5, -0.5, false);
    MeshData::new(v, i)
}

/// Capsule with radius 0.5 and total height 2 (matches the physics capsule).
pub fn capsule(segs: u32, cap_rings: u32) -> MeshData {
    let mut v = Vec::new();
    let mut i = Vec::new();
    let rings = cap_rings * 2 + 1;
    for r in 0..=rings {
        let (phi, yoff) = if r <= cap_rings {
            (r as f32 / cap_rings as f32 * PI * 0.5, 0.5)
        } else {
            ((r - 1) as f32 / cap_rings as f32 * PI * 0.5, -0.5)
        };
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let th = u * TAU;
            let n = Vec3::new(phi.sin() * th.sin(), phi.cos(), phi.sin() * th.cos());
            let p = n * 0.5 + Vec3::Y * yoff;
            v.push(Vertex::new(p, n, [u, r as f32 / rings as f32]));
        }
    }
    let row = segs + 1;
    for r in 0..rings {
        for s in 0..segs {
            let a = r * row + s;
            let b = a + row;
            i.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    MeshData::new(v, i)
}

/// Wedge: 1x1x1, slope rising from +Z (low) to -Z (high).
pub fn ramp() -> MeshData {
    let mut v = Vec::new();
    let mut i = Vec::new();
    let mut quad = |p: [Vec3; 4]| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        let b = v.len() as u32;
        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        for k in 0..4 {
            v.push(Vertex::new(p[k], n, uvs[k]));
        }
        i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    let (l, r, f, k, d, u) = (-0.5, 0.5, 0.5, -0.5, -0.5, 0.5);
    // bottom
    quad([Vec3::new(l, d, k), Vec3::new(r, d, k), Vec3::new(r, d, f), Vec3::new(l, d, f)]);
    // back (tall side)
    quad([Vec3::new(r, d, k), Vec3::new(l, d, k), Vec3::new(l, u, k), Vec3::new(r, u, k)]);
    // slope
    quad([Vec3::new(l, d, f), Vec3::new(r, d, f), Vec3::new(r, u, k), Vec3::new(l, u, k)]);
    // sides (triangles)
    let mut tri = |a: Vec3, b: Vec3, c: Vec3| {
        let n = (b - a).cross(c - a).normalize();
        let base = v.len() as u32;
        v.push(Vertex::new(a, n, [0.0, 1.0]));
        v.push(Vertex::new(b, n, [1.0, 1.0]));
        v.push(Vertex::new(c, n, [1.0, 0.0]));
        i.extend_from_slice(&[base, base + 1, base + 2]);
    };
    tri(Vec3::new(l, d, k), Vec3::new(l, d, f), Vec3::new(l, u, k));
    tri(Vec3::new(r, d, f), Vec3::new(r, d, k), Vec3::new(r, u, k));
    MeshData::new(v, i)
}

/// Loads a Wavefront OBJ file, merging all of its models into one mesh.
/// Returns the first material's diffuse texture (`map_Kd`, relative to the OBJ), if it loads.
pub fn load_obj(path: &Path) -> Result<(MeshData, Option<image::RgbaImage>), String> {
    let (models, materials) = tobj::load_obj(path, &tobj::GPU_LOAD_OPTIONS).map_err(|e| e.to_string())?;
    let materials = materials.unwrap_or_default();
    let used_tex = models
        .iter()
        .filter_map(|m| m.mesh.material_id)
        .filter_map(|id| materials.get(id))
        .find_map(|mat| mat.diffuse_texture.clone().filter(|t| !t.is_empty()))
        .or_else(|| materials.iter().find_map(|mat| mat.diffuse_texture.clone().filter(|t| !t.is_empty())));
    let tex = used_tex.and_then(|name| {
        let p = path.parent().unwrap_or(Path::new("")).join(name.replace('\\', "/"));
        image::open(p).ok().map(|i| i.to_rgba8())
    });
    let mut v = Vec::new();
    let mut idx = Vec::new();
    for m in models {
        let mesh = m.mesh;
        let base = v.len() as u32;
        let count = mesh.positions.len() / 3;
        let tint = mesh
            .material_id
            .and_then(|id| materials.get(id))
            .and_then(|mat| mat.diffuse)
            .map(|d| [d[0], d[1], d[2], 1.0])
            .unwrap_or([1.0; 4]);
        for k in 0..count {
            let p = [mesh.positions[k * 3], mesh.positions[k * 3 + 1], mesh.positions[k * 3 + 2]];
            let n = if mesh.normals.len() >= (k + 1) * 3 {
                [mesh.normals[k * 3], mesh.normals[k * 3 + 1], mesh.normals[k * 3 + 2]]
            } else {
                [0.0, 0.0, 0.0]
            };
            let uv = if mesh.texcoords.len() >= (k + 1) * 2 {
                [mesh.texcoords[k * 2], 1.0 - mesh.texcoords[k * 2 + 1]]
            } else {
                [0.0, 0.0]
            };
            let mut color = tint;
            if mesh.vertex_color.len() >= (k + 1) * 3 {
                color = [mesh.vertex_color[k * 3], mesh.vertex_color[k * 3 + 1], mesh.vertex_color[k * 3 + 2], 1.0];
            }
            v.push(Vertex { pos: p, normal: n, uv, color });
        }
        idx.extend(mesh.indices.iter().map(|i| i + base));
        if mesh.normals.is_empty() {
            compute_normals(&mut v[base as usize..], &mesh.indices);
        }
    }
    if v.is_empty() {
        return Err("OBJ file contains no geometry".into());
    }
    Ok((MeshData::new(v, idx), tex))
}

fn compute_normals(v: &mut [Vertex], indices: &[u32]) {
    let mut acc = vec![Vec3::ZERO; v.len()];
    for t in indices.chunks(3) {
        if t.len() < 3 {
            continue;
        }
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let n = (Vec3::from(v[b].pos) - Vec3::from(v[a].pos)).cross(Vec3::from(v[c].pos) - Vec3::from(v[a].pos));
        acc[a] += n;
        acc[b] += n;
        acc[c] += n;
    }
    for (vert, n) in v.iter_mut().zip(acc) {
        vert.normal = n.normalize_or(Vec3::Y).into();
    }
}

/// Loads a glTF/GLB file: all meshes are baked into one mesh with node transforms applied.
/// Returns the first base colour texture, if any.
pub fn load_gltf(path: &Path) -> Result<(MeshData, Option<image::RgbaImage>), String> {
    let (doc, buffers, images) = gltf::import(path).map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let mut tex_index: Option<usize> = None;

    fn visit(
        node: gltf::Node,
        parent: Mat4,
        buffers: &[gltf::buffer::Data],
        v: &mut Vec<Vertex>,
        idx: &mut Vec<u32>,
        tex_index: &mut Option<usize>,
    ) {
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let m = parent * local;
        let nm = Mat3::from_mat4(m).inverse().transpose();
        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| Some(&buffers[b.index()]));
                let Some(positions) = reader.read_positions() else { continue };
                let base = v.len() as u32;
                let positions: Vec<[f32; 3]> = positions.collect();
                let normals: Vec<[f32; 3]> = reader.read_normals().map(|n| n.collect()).unwrap_or_default();
                let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_default();
                let colors: Vec<[f32; 4]> = reader.read_colors(0).map(|c| c.into_rgba_f32().collect()).unwrap_or_default();
                let pbr = prim.material().pbr_metallic_roughness();
                let factor = pbr.base_color_factor();
                if tex_index.is_none() {
                    if let Some(info) = pbr.base_color_texture() {
                        *tex_index = Some(info.texture().source().index());
                    }
                }
                for (k, p) in positions.iter().enumerate() {
                    let pos = m.transform_point3(Vec3::from(*p));
                    let n = normals.get(k).map(|n| (nm * Vec3::from(*n)).normalize_or(Vec3::Y)).unwrap_or(Vec3::ZERO);
                    let uv = uvs.get(k).copied().unwrap_or([0.0, 0.0]);
                    let c = colors.get(k).copied().unwrap_or([1.0; 4]);
                    let color = [c[0] * factor[0], c[1] * factor[1], c[2] * factor[2], c[3] * factor[3]];
                    v.push(Vertex { pos: pos.into(), normal: n.into(), uv, color });
                }
                let start = idx.len();
                match reader.read_indices() {
                    Some(ind) => idx.extend(ind.into_u32().map(|i| i + base)),
                    None => idx.extend(base..base + positions.len() as u32),
                }
                if normals.is_empty() {
                    let local_idx: Vec<u32> = idx[start..].iter().map(|i| i - base).collect();
                    compute_normals(&mut v[base as usize..], &local_idx);
                }
            }
        }
        for child in node.children() {
            visit(child, m, buffers, v, idx, tex_index);
        }
    }

    let scene = doc.default_scene().or_else(|| doc.scenes().next()).ok_or("glTF has no scene")?;
    for node in scene.nodes() {
        visit(node, Mat4::IDENTITY, &buffers, &mut v, &mut idx, &mut tex_index);
    }
    if v.is_empty() {
        return Err("glTF file contains no geometry".into());
    }
    let tex = tex_index.and_then(|i| images.get(i)).and_then(gltf_image_to_rgba);
    Ok((MeshData::new(v, idx), tex))
}

fn gltf_image_to_rgba(img: &gltf::image::Data) -> Option<image::RgbaImage> {
    use gltf::image::Format;
    let px = (img.width * img.height) as usize;
    let mut out = Vec::with_capacity(px * 4);
    match img.format {
        Format::R8G8B8A8 => out.extend_from_slice(&img.pixels),
        Format::R8G8B8 => {
            for c in img.pixels.chunks(3) {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Format::R8 => {
            for &c in &img.pixels {
                out.extend_from_slice(&[c, c, c, 255]);
            }
        }
        Format::R8G8 => {
            for c in img.pixels.chunks(2) {
                out.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
        }
        _ => return None,
    }
    image::RgbaImage::from_raw(img.width, img.height, out)
}
