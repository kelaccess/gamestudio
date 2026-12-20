//! Thin wrapper over Rapier: bodies are created from object descriptions, stepped at a fixed 60 Hz.

use crate::mesh::MeshData;
use crate::world::{BodyDesc, Handle};
use glam::{Quat, Vec3};
use rapier3d::na::{Quaternion, UnitQuaternion};
use rapier3d::prelude::*;

pub const STEP: f32 = 1.0 / 60.0;

pub struct Physics {
    pipeline: PhysicsPipeline,
    pub gravity: Vector<Real>,
    params: IntegrationParameters,
    islands: IslandManager,
    broad: DefaultBroadPhase,
    narrow: NarrowPhase,
    pub bodies: RigidBodySet,
    pub colliders: ColliderSet,
    impulse_joints: ImpulseJointSet,
    multibody: MultibodyJointSet,
    ccd: CCDSolver,
    query: QueryPipeline,
    accumulator: f32,
}

fn to_na_quat(q: Quat) -> UnitQuaternion<f32> {
    UnitQuaternion::from_quaternion(Quaternion::new(q.w, q.x, q.y, q.z))
}

fn iso(pos: Vec3, rot: Quat) -> Isometry<Real> {
    Isometry::from_parts(Translation::new(pos.x, pos.y, pos.z), to_na_quat(rot))
}

pub fn v3(v: &Vector<Real>) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

impl Physics {
    pub fn new() -> Self {
        let params = IntegrationParameters { dt: STEP, ..Default::default() };
        Self {
            pipeline: PhysicsPipeline::new(),
            gravity: vector![0.0, -20.0, 0.0],
            params,
            islands: IslandManager::new(),
            broad: DefaultBroadPhase::new(),
            narrow: NarrowPhase::new(),
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            impulse_joints: ImpulseJointSet::new(),
            multibody: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
            query: QueryPipeline::new(),
            accumulator: 0.0,
        }
    }

    pub fn set_gravity(&mut self, g: [f32; 3]) {
        self.gravity = vector![g[0], g[1], g[2]];
    }

    fn shape_for(desc: &BodyDesc, mesh_name: &str, mesh: Option<&MeshData>, scale: Vec3) -> SharedShape {
        // Finite and within sane bounds: huge or NaN sizes make parry's hull builder panic.
        let s = Vec3::from_array(scale.to_array().map(|v| if v.is_finite() { v.abs().clamp(0.001, 10_000.0) } else { 1.0 }));
        let mut shape = desc.shape.as_str();
        if shape == "auto" {
            shape = match mesh_name {
                "sphere" => "sphere",
                "capsule" => "capsule",
                "cylinder" => "cylinder",
                "cube" | "plane" | "" => "box",
                _ => "mesh",
            };
        }
        match shape {
            "sphere" => SharedShape::ball(0.5 * s.max_element()),
            "capsule" => {
                let r = 0.5 * s.x.max(s.z);
                SharedShape::capsule_y((s.y - r).max(0.01), r)
            }
            "cylinder" => SharedShape::cylinder(0.5 * s.y, 0.5 * s.x.max(s.z)),
            "mesh" if mesh.is_some() => {
                let m = mesh.unwrap();
                let pts: Vec<Point<Real>> = m.vertices.iter().map(|v| point![v.pos[0] * s.x, v.pos[1] * s.y, v.pos[2] * s.z]).collect();
                if desc.kind == "static" || desc.kind == "kinematic" {
                    let idx: Vec<[u32; 3]> = m.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
                    if !idx.is_empty() {
                        return SharedShape::trimesh(pts, idx);
                    }
                }
                SharedShape::convex_hull(&pts).unwrap_or_else(|| {
                    let he = (m.max - m.min) * 0.5 * s;
                    SharedShape::cuboid(he.x.max(0.01), he.y.max(0.01), he.z.max(0.01))
                })
            }
            _ => {
                let (min, max) = match mesh {
                    Some(m) if mesh_name != "" => (m.min, m.max),
                    _ => (Vec3::splat(-0.5), Vec3::splat(0.5)),
                };
                let he = ((max - min) * 0.5 * s).max(Vec3::splat(0.005));
                let c = (max + min) * 0.5 * s;
                if c.length_squared() > 1e-6 {
                    SharedShape::compound(vec![(Isometry::translation(c.x, c.y, c.z), SharedShape::cuboid(he.x, he.y, he.z))])
                } else {
                    SharedShape::cuboid(he.x, he.y, he.z)
                }
            }
        }
    }

    pub fn add_body(
        &mut self,
        h: Handle,
        desc: &BodyDesc,
        pos: Vec3,
        rot: Quat,
        scale: Vec3,
        mesh_name: &str,
        mesh: Option<&MeshData>,
    ) -> RigidBodyHandle {
        let builder = match desc.kind.as_str() {
            "dynamic" => RigidBodyBuilder::dynamic(),
            "character" => RigidBodyBuilder::dynamic().lock_rotations().ccd_enabled(true),
            "kinematic" => RigidBodyBuilder::kinematic_position_based(),
            _ => RigidBodyBuilder::fixed(),
        };
        let body = builder.position(iso(pos, rot)).user_data(h.pack() as u128).build();
        let rb = self.bodies.insert(body);
        let shape = Self::shape_for(desc, mesh_name, mesh, scale);
        let friction = if desc.kind == "character" { 0.0 } else { desc.friction };
        let mut col = ColliderBuilder::new(shape)
            .friction(friction)
            .restitution(desc.bounce)
            .sensor(desc.sensor)
            .user_data(h.pack() as u128)
            .active_events(ActiveEvents::COLLISION_EVENTS);
        if desc.sensor {
            // trigger zones notice every kind of body, also kinematic lifts and static ones
            col = col.active_collision_types(ActiveCollisionTypes::all());
        }
        if desc.kind == "character" {
            col = col.friction_combine_rule(CoefficientCombineRule::Min);
        }
        if desc.kind == "dynamic" || desc.kind == "character" {
            col = col.mass(desc.mass.max(0.001));
        }
        self.colliders.insert_with_parent(col.build(), rb, &mut self.bodies);
        rb
    }

    pub fn remove_body(&mut self, rb: RigidBodyHandle) {
        self.bodies.remove(rb, &mut self.islands, &mut self.colliders, &mut self.impulse_joints, &mut self.multibody, true);
    }

    pub fn teleport(&mut self, rb: RigidBodyHandle, pos: Vec3, rot: Quat) {
        if let Some(b) = self.bodies.get_mut(rb) {
            if b.is_kinematic() {
                b.set_next_kinematic_position(iso(pos, rot));
            } else {
                b.set_position(iso(pos, rot), true);
            }
        }
    }

    /// Steps the simulation by the real frame time, so motion lines up with every rendered
    /// frame (a fixed 60 Hz step stutters on 75/144 Hz screens). Long frames are split
    /// into sub-steps no longer than `STEP * 2`. Returns how many steps ran.
    pub fn step(&mut self, dt: f32) -> u32 {
        let dt = dt.clamp(0.0, STEP * 6.0);
        if dt <= 0.0 {
            self.query.update(&self.colliders);
            return 0;
        }
        let n = (dt / (STEP * 2.0)).ceil().max(1.0) as u32;
        self.params.dt = dt / n as f32;
        self.accumulator = 0.0;
        for _ in 0..n {
            self.pipeline.step(
                &self.gravity,
                &self.params,
                &mut self.islands,
                &mut self.broad,
                &mut self.narrow,
                &mut self.bodies,
                &mut self.colliders,
                &mut self.impulse_joints,
                &mut self.multibody,
                &mut self.ccd,
                Some(&mut self.query),
                &(),
                &(),
            );
        }
        for (_, b) in self.bodies.iter_mut() {
            if b.is_dynamic() {
                b.reset_forces(false);
            }
        }
        n
    }

    pub fn body_transform(&self, rb: RigidBodyHandle) -> Option<(Vec3, Quat, bool)> {
        let b = self.bodies.get(rb)?;
        let p = b.position();
        let r = p.rotation;
        Some((Vec3::new(p.translation.x, p.translation.y, p.translation.z), Quat::from_xyzw(r.i, r.j, r.k, r.w), b.is_dynamic()))
    }

    pub fn velocity(&self, rb: RigidBodyHandle) -> Vec3 {
        self.bodies.get(rb).map(|b| v3(b.linvel())).unwrap_or(Vec3::ZERO)
    }

    pub fn set_velocity(&mut self, rb: RigidBodyHandle, v: Vec3) {
        if let Some(b) = self.bodies.get_mut(rb) {
            b.set_linvel(vector![v.x, v.y, v.z], true);
        }
    }

    pub fn impulse(&mut self, rb: RigidBodyHandle, v: Vec3) {
        if let Some(b) = self.bodies.get_mut(rb) {
            b.apply_impulse(vector![v.x, v.y, v.z], true);
        }
    }

    pub fn force(&mut self, rb: RigidBodyHandle, v: Vec3) {
        if let Some(b) = self.bodies.get_mut(rb) {
            b.add_force(vector![v.x, v.y, v.z], true);
        }
    }

    /// Casts a ray; returns (object handle, distance, hit point, normal).
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32, exclude: Option<RigidBodyHandle>) -> Option<(Handle, f32, Vec3, Vec3)> {
        let d = dir.normalize_or(Vec3::NEG_Y);
        let ray = Ray::new(point![origin.x, origin.y, origin.z], vector![d.x, d.y, d.z]);
        let mut filter = QueryFilter::default().exclude_sensors();
        if let Some(rb) = exclude {
            filter = filter.exclude_rigid_body(rb);
        }
        let (ch, hit) = self.query.cast_ray_and_get_normal(&self.bodies, &self.colliders, &ray, max, true, filter)?;
        let c = self.colliders.get(ch)?;
        let p = ray.point_at(hit.time_of_impact);
        Some((Handle::unpack(c.user_data as u64), hit.time_of_impact, Vec3::new(p.x, p.y, p.z), v3(&hit.normal)))
    }

    /// True when something solid is just below the body.
    pub fn grounded(&self, rb: RigidBodyHandle) -> bool {
        let Some(b) = self.bodies.get(rb) else { return false };
        let Some(&ch) = b.colliders().first() else { return false };
        let Some(c) = self.colliders.get(ch) else { return false };
        let aabb = c.compute_aabb();
        let center = aabb.center();
        let he = aabb.half_extents();
        let r = (he.x.min(he.z) * 0.6).max(0.01);
        let start_y = aabb.mins.y + 0.05;
        for (ox, oz) in [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)] {
            if self.raycast(Vec3::new(center.x + ox, start_y, center.z + oz), Vec3::NEG_Y, 0.15, Some(rb)).is_some() {
                return true;
            }
        }
        false
    }

    /// Every object currently touching (or overlapping, for sensors) this body.
    pub fn touching(&self, rb: RigidBodyHandle) -> Vec<Handle> {
        let mut out = Vec::new();
        let Some(b) = self.bodies.get(rb) else { return out };
        for &ch in b.colliders() {
            for pair in self.narrow.contact_pairs_with(ch) {
                if pair.has_any_active_contact {
                    let other = if pair.collider1 == ch { pair.collider2 } else { pair.collider1 };
                    if let Some(c) = self.colliders.get(other) {
                        out.push(Handle::unpack(c.user_data as u64));
                    }
                }
            }
            for (c1, c2, hit) in self.narrow.intersection_pairs_with(ch) {
                if hit {
                    let other = if c1 == ch { c2 } else { c1 };
                    if let Some(c) = self.colliders.get(other) {
                        out.push(Handle::unpack(c.user_data as u64));
                    }
                }
            }
        }
        out.sort_by_key(|h| h.pack());
        out.dedup();
        out
    }
}
