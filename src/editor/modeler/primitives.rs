//! Built-in primitive shapes for the modeler (cube, sphere, cylinder, ...).

use super::*;

impl EditMesh {
    pub(super) fn cube() -> Self {
        Self::box_at(Vec3::new(0.0, 0.5, 0.0), Vec3::splat(1.0))
    }

    pub(super) fn box_at(center: Vec3, size: Vec3) -> Self {
        let h = size * 0.5;
        let verts = vec![
            center + vec3(-h.x, -h.y, -h.z), // 0
            center + vec3(h.x, -h.y, -h.z),  // 1
            center + vec3(h.x, h.y, -h.z),   // 2
            center + vec3(-h.x, h.y, -h.z),  // 3
            center + vec3(-h.x, -h.y, h.z),  // 4
            center + vec3(h.x, -h.y, h.z),   // 5
            center + vec3(h.x, h.y, h.z),    // 6
            center + vec3(-h.x, h.y, h.z),   // 7
        ];
        let faces = vec![
            vec![4, 5, 6, 7], // +Z front
            vec![1, 0, 3, 2], // -Z back
            vec![5, 1, 2, 6], // +X right
            vec![0, 4, 7, 3], // -X left
            vec![7, 6, 2, 3], // +Y top
            vec![0, 1, 5, 4], // -Y bottom
        ];
        Self::from_parts(verts, faces)
    }

    pub(super) fn pyramid() -> Self {
        let verts = vec![
            vec3(-0.5, 0.0, -0.5), // 0 back-left
            vec3(0.5, 0.0, -0.5),  // 1 back-right
            vec3(0.5, 0.0, 0.5),   // 2 front-right
            vec3(-0.5, 0.0, 0.5),  // 3 front-left
            vec3(0.0, 1.0, 0.0),   // 4 apex
        ];
        let faces = vec![
            vec![0, 1, 2, 3], // -Y bottom
            vec![3, 2, 4],    // +Z front
            vec![2, 1, 4],    // +X right
            vec![1, 0, 4],    // -Z back
            vec![0, 3, 4],    // -X left
        ];
        Self::from_parts(verts, faces)
    }

    pub(super) fn cylinder(segments: usize) -> Self {
        let segs = segments.max(3);
        let r = 0.5_f32;
        let mut verts = Vec::with_capacity(segs * 2);
        for i in 0..segs {
            let a = (i as f32 / segs as f32) * TAU;
            let x = a.cos() * r;
            let z = -a.sin() * r;
            verts.push(vec3(x, 0.0, z));
            verts.push(vec3(x, 1.0, z));
        }

        let mut faces = Vec::with_capacity(segs + 2);
        let mut top = Vec::with_capacity(segs);
        let mut bottom = Vec::with_capacity(segs);
        for i in 0..segs {
            let n = (i + 1) % segs;
            let b0 = i * 2;
            let t0 = b0 + 1;
            let b1 = n * 2;
            let t1 = b1 + 1;
            faces.push(vec![b0, b1, t1, t0]);
            top.push(t0);
            bottom.push(b0);
        }
        bottom.reverse();
        faces.push(top);
        faces.push(bottom);
        Self::from_parts(verts, faces)
    }

    pub(super) fn sphere(segments: usize, rings: usize) -> Self {
        let segs = segments.max(6);
        let rings = rings.max(4);
        let r = 0.5_f32;
        let center = vec3(0.0, r, 0.0);

        let mut verts = Vec::new();
        let top_pole = 0;
        verts.push(center + vec3(0.0, r, 0.0));

        for ri in 1..rings {
            let phi = (ri as f32 / rings as f32) * PI;
            let y = phi.cos() * r;
            let ring_r = phi.sin() * r;
            for si in 0..segs {
                let theta = (si as f32 / segs as f32) * TAU;
                let x = theta.cos() * ring_r;
                let z = -theta.sin() * ring_r;
                verts.push(center + vec3(x, y, z));
            }
        }

        let bot_pole = verts.len();
        verts.push(center + vec3(0.0, -r, 0.0));

        let mut faces = Vec::new();
        let ring_start = |ri: usize| -> usize { 1 + (ri - 1) * segs };

        // Top cap triangles.
        let r1 = ring_start(1);
        for si in 0..segs {
            let n = (si + 1) % segs;
            faces.push(vec![top_pole, r1 + si, r1 + n]);
        }

        // Middle quad bands.
        for ri in 1..(rings - 1) {
            let a = ring_start(ri);
            let b = ring_start(ri + 1);
            for si in 0..segs {
                let n = (si + 1) % segs;
                faces.push(vec![a + si, b + si, b + n, a + n]);
            }
        }

        // Bottom cap triangles.
        let rl = ring_start(rings - 1);
        for si in 0..segs {
            let n = (si + 1) % segs;
            faces.push(vec![rl + si, bot_pole, rl + n]);
        }

        Self::from_parts(verts, faces)
    }

    pub(super) fn plane() -> Self {
        let h = 0.8_f32;
        let verts = vec![
            vec3(-h, 0.0, h),
            vec3(h, 0.0, h),
            vec3(h, 0.0, -h),
            vec3(-h, 0.0, -h),
        ];
        let faces = vec![vec![0, 1, 2, 3]];
        Self::from_parts(verts, faces)
    }

    /// Flat `n` x `n` quad grid in the XZ plane (normal +Y), `size` wide. Face `r * n + c`.
    pub(super) fn grid(n: usize, size: f32) -> Self {
        let n = n.max(1);
        let step = size / n as f32;
        let o = -size * 0.5;
        let mut verts = Vec::with_capacity((n + 1) * (n + 1));
        for r in 0..=n {
            for c in 0..=n {
                verts.push(vec3(o + c as f32 * step, 0.0, o + r as f32 * step));
            }
        }
        let vi = |r: usize, c: usize| r * (n + 1) + c;
        let mut faces = Vec::with_capacity(n * n);
        for r in 0..n {
            for c in 0..n {
                faces.push(vec![vi(r + 1, c), vi(r + 1, c + 1), vi(r, c + 1), vi(r, c)]);
            }
        }
        Self::from_parts(verts, faces)
    }

    pub(super) fn cone(segments: usize) -> Self {
        let segs = segments.max(3);
        let r = 0.5_f32;
        let mut verts = Vec::with_capacity(segs + 1);
        for i in 0..segs {
            let a = (i as f32 / segs as f32) * TAU;
            verts.push(vec3(a.cos() * r, 0.0, -a.sin() * r));
        }
        let apex = verts.len();
        verts.push(vec3(0.0, 1.0, 0.0));

        let mut faces = Vec::with_capacity(segs + 1);
        let mut bottom = Vec::with_capacity(segs);
        for i in 0..segs {
            let n = (i + 1) % segs;
            faces.push(vec![i, n, apex]);
            bottom.push(i);
        }
        bottom.reverse();
        faces.push(bottom);
        Self::from_parts(verts, faces)
    }

    pub(super) fn capsule(segments: usize, half_rings: usize) -> Self {
        let segs = segments.max(6);
        let hrings = half_rings.max(2);
        let r = 0.35_f32;
        let top_c = vec3(0.0, 1.0 - r, 0.0);
        let bot_c = vec3(0.0, r, 0.0);

        let mut verts = Vec::new();
        let top_pole = 0usize;
        verts.push(top_c + vec3(0.0, r, 0.0));

        let mut ring_starts = Vec::new();
        // Top hemisphere rings (excluding pole, including top equator).
        for ri in 1..=hrings {
            let phi = (ri as f32 / hrings as f32) * (PI * 0.5);
            let y = phi.cos() * r;
            let ring_r = phi.sin() * r;
            ring_starts.push(verts.len());
            for si in 0..segs {
                let theta = (si as f32 / segs as f32) * TAU;
                verts.push(top_c + vec3(theta.cos() * ring_r, y, -theta.sin() * ring_r));
            }
        }
        // Bottom hemisphere rings (including bottom equator, excluding pole).
        for ri in 0..hrings {
            let phi = (PI * 0.5) + (ri as f32 / hrings as f32) * (PI * 0.5);
            let y = phi.cos() * r;
            let ring_r = phi.sin() * r;
            ring_starts.push(verts.len());
            for si in 0..segs {
                let theta = (si as f32 / segs as f32) * TAU;
                verts.push(bot_c + vec3(theta.cos() * ring_r, y, -theta.sin() * ring_r));
            }
        }

        let bot_pole = verts.len();
        verts.push(bot_c + vec3(0.0, -r, 0.0));

        let mut faces = Vec::new();
        let first_ring = ring_starts[0];
        for si in 0..segs {
            let n = (si + 1) % segs;
            faces.push(vec![top_pole, first_ring + si, first_ring + n]);
        }
        for w in ring_starts.windows(2) {
            let a = w[0];
            let b = w[1];
            for si in 0..segs {
                let n = (si + 1) % segs;
                faces.push(vec![a + si, b + si, b + n, a + n]);
            }
        }
        let last_ring = *ring_starts.last().unwrap();
        for si in 0..segs {
            let n = (si + 1) % segs;
            faces.push(vec![last_ring + si, bot_pole, last_ring + n]);
        }
        Self::from_parts(verts, faces)
    }

    pub(super) fn ramp() -> Self {
        let verts = vec![
            vec3(-0.5, 0.0, -0.5), // 0 back-left bottom
            vec3(0.5, 0.0, -0.5),  // 1 back-right bottom
            vec3(0.5, 0.0, 0.5),   // 2 front-right bottom
            vec3(-0.5, 0.0, 0.5),  // 3 front-left bottom
            vec3(-0.5, 1.0, -0.5), // 4 back-left top
            vec3(0.5, 1.0, -0.5),  // 5 back-right top
        ];
        let faces = vec![
            vec![0, 1, 2, 3], // -Y bottom
            vec![1, 0, 4, 5], // -Z back
            vec![3, 2, 5, 4], // +Y/+Z slope
            vec![2, 1, 5],    // +X right
            vec![0, 3, 4],    // -X left
        ];
        Self::from_parts(verts, faces)
    }

    pub(super) fn primitive_by_kind(kind: &str) -> Option<(Self, &'static str)> {
        match kind.to_ascii_lowercase().as_str() {
            "cube" => Some((Self::cube(), "cube")),
            "sphere" => Some((Self::sphere(12, 8), "sphere")),
            "plane" => Some((Self::plane(), "plane")),
            "cylinder" => Some((Self::cylinder(12), "cylinder")),
            "cone" => Some((Self::cone(12), "cone")),
            "capsule" => Some((Self::capsule(12, 3), "capsule")),
            "ramp" => Some((Self::ramp(), "ramp")),
            "pyramid" => Some((Self::pyramid(), "pyramid")),
            _ => None,
        }
    }
}
