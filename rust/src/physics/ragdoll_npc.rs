//! Stylized cartoon NPCs with patrol/panic/chase AI and pooled 5-body `Generic6DofJoint3D` ragdolls.
//!
//! Consumes `MaterialPalette` and `MeshCache` exclusively (zero inline materials or meshes) and
//! recycles ragdoll rigs via freeze/hide/disable pooling so mid-combat hits incur zero node churn.

use crate::world::builders::{NpcRole, NpcSpawn};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::generic6_dof_joint_3d::Param as JointParam;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::node::ProcessMode;
use godot::classes::rigid_body_3d::FreezeMode;
use godot::classes::{
    ArrayMesh, CollisionShape3D, Generic6DofJoint3D, MeshInstance3D, Node3D, RigidBody3D, Shape3D,
    StandardMaterial3D,
};
use godot::prelude::*;

const MAX_POOLED_RAGDOLLS: usize = 16;
const RAGDOLL_DURATION_SECS: f32 = 4.2;
const PART_LOCAL_OFFSETS: [Vector3; 5] = [
    Vector3::new(0.0, -0.28, 0.0), // 0: pelvis
    Vector3::new(0.0, 0.16, 0.0),  // 1: torso
    Vector3::new(0.0, 0.58, 0.0),  // 2: head
    Vector3::new(-0.36, 0.20, 0.0), // 3: arm_l
    Vector3::new(0.36, 0.20, 0.0), // 4: arm_r
];
const PART_RADII_M: [f32; 5] = [0.24, 0.28, 0.20, 0.14, 0.14];
const PART_MASSES_KG: [f32; 5] = [3.0, 3.5, 1.5, 0.8, 0.8];

pub struct NpcRagdoll {
    pub root: Gd<Node3D>,
    pub pelvis: Gd<RigidBody3D>,
    pub torso: Gd<RigidBody3D>,
    pub head: Gd<RigidBody3D>,
    bodies: [Gd<RigidBody3D>; 5],
    shapes: [Gd<CollisionShape3D>; 5],
    torso_meshes: [Gd<MeshInstance3D>; 4],
    head_mesh: Gd<MeshInstance3D>,
    pub timer: f32,
}

pub struct ChaosNpc {
    pub node: Gd<Node3D>,
    pub role: NpcRole,
    pub landmark: LandmarkId,
    pub home_pos: Vector3,
    pub pos: Vector3,
    pub yaw: f32,
    pub state_timer: f32,
    pub panic_timer: f32,
    pub walk_dir: Vector3,
    pub ragdoll: Option<NpcRagdoll>,
}

struct NpcAssets {
    box_unit: Gd<ArrayMesh>,
    cyl_8: Gd<ArrayMesh>,
    cyl_12: Gd<ArrayMesh>,
    sphere_12x6: Gd<ArrayMesh>,
    ragdoll_shapes: [Gd<Shape3D>; 4],
    skin: Gd<StandardMaterial3D>,
    eye_black: Gd<StandardMaterial3D>,
    mustache_dark: Gd<StandardMaterial3D>,
    guard_blue: Gd<StandardMaterial3D>,
    guard_pants: Gd<StandardMaterial3D>,
    guard_cap: Gd<StandardMaterial3D>,
    farmer_red: Gd<StandardMaterial3D>,
    farmer_overalls: Gd<StandardMaterial3D>,
    straw_hat: Gd<StandardMaterial3D>,
    musician_purple: Gd<StandardMaterial3D>,
    musician_pants: Gd<StandardMaterial3D>,
    shopper_pink: Gd<StandardMaterial3D>,
    shopper_teal: Gd<StandardMaterial3D>,
    patron_blue: Gd<StandardMaterial3D>,
    patron_pants: Gd<StandardMaterial3D>,
    tourist_yellow: Gd<StandardMaterial3D>,
    tourist_pants: Gd<StandardMaterial3D>,
    chicken_white: Gd<StandardMaterial3D>,
    chicken_comb: Gd<StandardMaterial3D>,
    chicken_beak: Gd<StandardMaterial3D>,
}

impl NpcAssets {
    fn from_shared(mats: &MaterialPalette, mc: &MeshCache) -> Self {
        Self {
            box_unit: mc.box_unit.clone(),
            cyl_8: mc.cyl_8.clone(),
            cyl_12: mc.cyl_12.clone(),
            sphere_12x6: mc.sphere_12x6.clone(),
            ragdoll_shapes: [
                mc.ragdoll_shape(0),
                mc.ragdoll_shape(1),
                mc.ragdoll_shape(2),
                mc.ragdoll_shape(3),
            ],
            skin: mats.skin.clone(),
            eye_black: mats.eye_black.clone(),
            mustache_dark: mats.mustache_dark.clone(),
            guard_blue: mats.guard_blue.clone(),
            guard_pants: mats.guard_pants.clone(),
            guard_cap: mats.guard_cap.clone(),
            farmer_red: mats.farmer_red.clone(),
            farmer_overalls: mats.farmer_overalls.clone(),
            straw_hat: mats.straw_hat.clone(),
            musician_purple: mats.musician_purple.clone(),
            musician_pants: mats.musician_pants.clone(),
            shopper_pink: mats.shopper_pink.clone(),
            shopper_teal: mats.shopper_teal.clone(),
            patron_blue: mats.patron_blue.clone(),
            patron_pants: mats.patron_pants.clone(),
            tourist_yellow: mats.tourist_yellow.clone(),
            tourist_pants: mats.tourist_pants.clone(),
            chicken_white: mats.chicken_white.clone(),
            chicken_comb: mats.chicken_comb.clone(),
            chicken_beak: mats.chicken_beak.clone(),
        }
    }

    fn role_palette(
        &self,
        role: NpcRole,
    ) -> (&Gd<StandardMaterial3D>, &Gd<StandardMaterial3D>, Option<&Gd<StandardMaterial3D>>) {
        match role {
            NpcRole::MuseumGuard => (&self.guard_blue, &self.guard_pants, Some(&self.guard_cap)),
            NpcRole::Farmer => (&self.farmer_red, &self.farmer_overalls, Some(&self.straw_hat)),
            NpcRole::Musician => (&self.musician_purple, &self.musician_pants, None),
            NpcRole::Shopper => (&self.shopper_pink, &self.shopper_teal, None),
            NpcRole::Patron => (&self.patron_blue, &self.patron_pants, None),
            NpcRole::Tourist => (&self.tourist_yellow, &self.tourist_pants, None),
            NpcRole::Chicken => (&self.chicken_white, &self.chicken_beak, Some(&self.chicken_comb)),
        }
    }

    fn ragdoll_materials(&self, role: NpcRole) -> (&Gd<StandardMaterial3D>, &Gd<StandardMaterial3D>) {
        match role {
            NpcRole::Chicken => (&self.chicken_white, &self.chicken_comb),
            NpcRole::MuseumGuard => (&self.guard_blue, &self.skin),
            NpcRole::Farmer => (&self.farmer_red, &self.straw_hat),
            NpcRole::Musician => (&self.musician_purple, &self.skin),
            NpcRole::Shopper => (&self.shopper_pink, &self.skin),
            NpcRole::Patron => (&self.patron_blue, &self.skin),
            NpcRole::Tourist => (&self.tourist_yellow, &self.skin),
        }
    }
}

pub struct NpcWorld {
    pub root: Gd<Node3D>,
    pub npcs: Vec<ChaosNpc>,
    ragdoll_pool: Vec<NpcRagdoll>,
    scratch_recovered: Vec<usize>,
    assets: NpcAssets,
}

fn add_part(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    scale: Vector3,
    cast_shadow: bool,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    parent.add_child(&mi);
}

impl NpcWorld {
    pub fn new(parent: &mut Gd<Node3D>, mats: &MaterialPalette, mesh_cache: &MeshCache) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("ChaosNpcs");
        parent.add_child(&root);
        Self {
            root,
            npcs: Vec::new(),
            ragdoll_pool: Vec::with_capacity(MAX_POOLED_RAGDOLLS),
            scratch_recovered: Vec::with_capacity(MAX_POOLED_RAGDOLLS),
            assets: NpcAssets::from_shared(mats, mesh_cache),
        }
    }

    pub fn spawn_batch(&mut self, spawns: &[NpcSpawn]) {
        for sp in spawns {
            self.spawn_npc(sp);
        }
    }

    pub fn despawn_landmark(&mut self, id: LandmarkId) {
        let mut i = 0;
        while i < self.npcs.len() {
            if self.npcs[i].landmark == id {
                let mut dead = self.npcs.swap_remove(i);
                dead.node.queue_free();
                if let Some(r) = dead.ragdoll {
                    self.release_ragdoll_rig(r);
                }
            } else {
                i += 1;
            }
        }
    }

    /// Free all active NPC nodes and pooled ragdoll rigs cleanly on teardown.
    pub fn shutdown(&mut self) {
        for npc in &mut self.npcs {
            if let Some(mut r) = npc.ragdoll.take() {
                if r.root.is_instance_valid() {
                    r.root.queue_free();
                }
            }
            if npc.node.is_instance_valid() {
                npc.node.queue_free();
            }
        }
        self.npcs.clear();
        for mut r in self.ragdoll_pool.drain(..) {
            if r.root.is_instance_valid() {
                r.root.queue_free();
            }
        }
    }

    /// Returns the number of NPCs currently simulated in active (un-pooled) 5-body ragdoll mode.
    pub fn active_ragdoll_count(&self) -> usize {
        self.npcs.iter().filter(|n| n.ragdoll.is_some()).count()
    }

    fn spawn_npc(&mut self, sp: &NpcSpawn) {
        let mut n = Node3D::new_alloc();
        n.set_name(&format!("Npc_{:?}", sp.role));
        n.set_position(sp.pos);
        n.set_rotation(Vector3::new(0.0, sp.yaw, 0.0));

        let a = &self.assets;
        match sp.role {
            NpcRole::Chicken => {
                add_part(&mut n, &a.sphere_12x6, &a.chicken_white, Vector3::new(0.0, 0.34, 0.0), Vector3::new(0.56, 0.50, 0.56), true);
                add_part(&mut n, &a.sphere_12x6, &a.chicken_white, Vector3::new(0.0, 0.56, 0.18), Vector3::new(0.36, 0.36, 0.36), false);
                add_part(&mut n, &a.box_unit, &a.chicken_comb, Vector3::new(0.0, 0.74, 0.16), Vector3::new(0.08, 0.14, 0.22), false);
                add_part(&mut n, &a.box_unit, &a.chicken_beak, Vector3::new(0.0, 0.54, 0.36), Vector3::new(0.12, 0.08, 0.18), false);
            }
            _ => {
                let (shirt, pants, hat_opt) = a.role_palette(sp.role);
                for lx in [-0.14_f32, 0.14] {
                    add_part(&mut n, &a.cyl_8, pants, Vector3::new(lx, 0.31, 0.0), Vector3::new(0.21, 0.62, 0.21), true);
                }
                add_part(&mut n, &a.sphere_12x6, shirt, Vector3::new(0.0, 0.88, 0.0), Vector3::new(0.64, 0.76, 0.64), true);
                add_part(&mut n, &a.sphere_12x6, &a.skin, Vector3::new(0.0, 1.44, 0.0), Vector3::new(0.48, 0.48, 0.48), true);
                for ex in [-0.085_f32, 0.085] {
                    add_part(&mut n, &a.sphere_12x6, &a.eye_black, Vector3::new(ex, 1.48, 0.21), Vector3::new(0.064, 0.064, 0.064), false);
                }
                if matches!(sp.role, NpcRole::MuseumGuard | NpcRole::Farmer) {
                    add_part(&mut n, &a.box_unit, &a.mustache_dark, Vector3::new(0.0, 1.37, 0.22), Vector3::new(0.24, 0.06, 0.08), false);
                }
                if let Some(hmat) = hat_opt {
                    let brim_d = if sp.role == NpcRole::Farmer { 0.90 } else { 0.56 };
                    add_part(&mut n, &a.cyl_12, hmat, Vector3::new(0.0, 1.62, 0.02), Vector3::new(brim_d, 0.06, brim_d), true);
                    add_part(&mut n, &a.cyl_12, hmat, Vector3::new(0.0, 1.72, 0.0), Vector3::new(0.46, 0.18, 0.46), false);
                }
            }
        }

        self.root.add_child(&n);
        self.npcs.push(ChaosNpc {
            node: n,
            role: sp.role,
            landmark: sp.landmark,
            home_pos: sp.pos,
            pos: sp.pos,
            yaw: sp.yaw,
            state_timer: 1.5,
            panic_timer: 0.0,
            walk_dir: Vector3::new(sp.yaw.sin(), 0.0, sp.yaw.cos()),
            ragdoll: None,
        });
    }

    fn alloc_ragdoll_rig(&mut self, origin: Vector3) -> NpcRagdoll {
        let mut rroot = Node3D::new_alloc();
        rroot.set_name("NpcRagdollRig");
        rroot.set_position(origin);
        self.root.add_child(&rroot);

        let shape_idx_map = [0_usize, 1, 2, 3, 3];
        let mut bodies_vec = Vec::with_capacity(5);
        let mut shapes_vec = Vec::with_capacity(5);
        let mut meshes_vec = Vec::with_capacity(5);

        for i in 0..5 {
            let mut rb = RigidBody3D::new_alloc();
            rb.set_mass(PART_MASSES_KG[i]);
            rb.set_position(PART_LOCAL_OFFSETS[i]);
            let mut mi = MeshInstance3D::new_alloc();
            mi.set_mesh(&self.assets.sphere_12x6);
            let d = PART_RADII_M[i] * 2.0;
            mi.set_scale(Vector3::new(d, d, d));
            rb.add_child(&mi);
            let mut cs = CollisionShape3D::new_alloc();
            cs.set_shape(&self.assets.ragdoll_shapes[shape_idx_map[i]]);
            rb.add_child(&cs);
            rroot.add_child(&rb);
            bodies_vec.push(rb);
            shapes_vec.push(cs);
            meshes_vec.push(mi);
        }

        // Wire joints ONLY AFTER both bodies and joints are inside the SceneTree.
        let wire = |parent: &mut Gd<Node3D>,
                    a: &Gd<RigidBody3D>,
                    b: &Gd<RigidBody3D>,
                    anchor: Vector3| {
            let mut j = Generic6DofJoint3D::new_alloc();
            j.set_position(anchor);
            parent.add_child(&j);
            j.set_node_a(&a.get_path());
            j.set_node_b(&b.get_path());
            j.set_param_x(JointParam::ANGULAR_LOWER_LIMIT, -1.0);
            j.set_param_x(JointParam::ANGULAR_UPPER_LIMIT, 1.0);
            j.set_param_z(JointParam::ANGULAR_LOWER_LIMIT, -1.0);
            j.set_param_z(JointParam::ANGULAR_UPPER_LIMIT, 1.0);
        };
        wire(&mut rroot, &bodies_vec[0], &bodies_vec[1], Vector3::ZERO);
        wire(&mut rroot, &bodies_vec[1], &bodies_vec[2], Vector3::new(0.0, 0.38, 0.0));
        wire(&mut rroot, &bodies_vec[1], &bodies_vec[3], Vector3::new(-0.24, 0.20, 0.0));
        wire(&mut rroot, &bodies_vec[1], &bodies_vec[4], Vector3::new(0.24, 0.20, 0.0));

        let pelvis = bodies_vec[0].clone();
        let torso = bodies_vec[1].clone();
        let head = bodies_vec[2].clone();
        let bodies = [
            bodies_vec[0].clone(),
            bodies_vec[1].clone(),
            bodies_vec[2].clone(),
            bodies_vec[3].clone(),
            bodies_vec[4].clone(),
        ];
        let shapes = [
            shapes_vec[0].clone(),
            shapes_vec[1].clone(),
            shapes_vec[2].clone(),
            shapes_vec[3].clone(),
            shapes_vec[4].clone(),
        ];
        let torso_meshes = [
            meshes_vec[0].clone(),
            meshes_vec[1].clone(),
            meshes_vec[3].clone(),
            meshes_vec[4].clone(),
        ];
        let head_mesh = meshes_vec[2].clone();

        NpcRagdoll {
            root: rroot,
            pelvis,
            torso,
            head,
            bodies,
            shapes,
            torso_meshes,
            head_mesh,
            timer: RAGDOLL_DURATION_SECS,
        }
    }

    fn release_ragdoll_rig(&mut self, mut r: NpcRagdoll) {
        if self.ragdoll_pool.len() >= MAX_POOLED_RAGDOLLS || !r.root.is_instance_valid() {
            if r.root.is_instance_valid() {
                r.root.queue_free();
            }
            return;
        }
        for i in 0..5 {
            r.bodies[i].set_linear_velocity(Vector3::ZERO);
            r.bodies[i].set_angular_velocity(Vector3::ZERO);
            r.bodies[i].set_freeze_mode(FreezeMode::STATIC);
            r.bodies[i].set_freeze_enabled(true);
            r.shapes[i].set_disabled(true);
        }
        r.root.set_visible(false);
        r.root.set_process_mode(ProcessMode::DISABLED);
        self.ragdoll_pool.push(r);
    }

    pub fn trigger_ragdoll_in_radius(
        &mut self,
        center: Vector3,
        radius: f32,
        power: f32,
    ) -> Vec<(LandmarkId, bool)> {
        let radius_sq = radius * radius;
        let mut hits = Vec::new();
        for i in 0..self.npcs.len() {
            let npc_pos = self.npcs[i].current_pos();
            let diff = npc_pos - center;
            let dist_sq = diff.length_squared();
            if dist_sq <= radius_sq {
                let dist = dist_sq.sqrt();
                let dir = if dist > 0.05 { diff / dist } else { Vector3::FORWARD };
                let kick = (dir + Vector3::new(0.0, 0.85, 0.0)).normalized()
                    * power
                    * (1.0 - dist / (radius * 1.4)).max(0.45);
                let is_chicken = self.npcs[i].role == NpcRole::Chicken;
                let lm = self.npcs[i].landmark;
                self.ragdoll_npc(i, kick);
                hits.push((lm, is_chicken));
            }
        }
        hits
    }

    pub fn startle_in_radius(&mut self, center: Vector3, radius: f32) -> usize {
        let radius_sq = radius * radius;
        let mut count = 0;
        for npc in &mut self.npcs {
            if npc.ragdoll.is_none() && (npc.pos - center).length_squared() <= radius_sq {
                npc.panic_timer = 4.0;
                let away = npc.pos - center;
                if away.length_squared() > 0.01 {
                    npc.walk_dir = Vector3::new(away.x, 0.0, away.z).normalized();
                }
                count += 1;
            }
        }
        count
    }

    pub fn ragdoll_npc(&mut self, idx: usize, kick_vel: Vector3) {
        if let Some(r) = &mut self.npcs[idx].ragdoll {
            r.torso.apply_central_impulse(kick_vel * 2.2);
            r.timer = RAGDOLL_DURATION_SECS;
            return;
        }
        let origin = self.npcs[idx].pos + Vector3::new(0.0, 0.75, 0.0);
        let role = self.npcs[idx].role;
        self.npcs[idx].node.set_visible(false);

        let mut r = match self.ragdoll_pool.pop() {
            Some(pooled) => pooled,
            None => self.alloc_ragdoll_rig(origin),
        };

        let (torso_mat, head_mat) = self.assets.ragdoll_materials(role);
        for m in &mut r.torso_meshes {
            m.set_material_override(torso_mat);
        }
        r.head_mesh.set_material_override(head_mat);

        r.root.set_process_mode(ProcessMode::INHERIT);
        r.root.set_position(origin);
        r.root.set_rotation(Vector3::ZERO);
        for i in 0..5 {
            r.bodies[i].set_position(PART_LOCAL_OFFSETS[i]);
            r.bodies[i].set_rotation(Vector3::ZERO);
            r.shapes[i].set_disabled(false);
            r.bodies[i].set_freeze_enabled(false);
            r.bodies[i].set_sleeping(false);
            r.bodies[i].set_linear_velocity(Vector3::ZERO);
            r.bodies[i].set_angular_velocity(Vector3::ZERO);
        }
        r.torso.set_linear_velocity(kick_vel);
        r.head
            .set_linear_velocity(kick_vel + Vector3::new(0.0, 2.5, 0.0));
        r.pelvis.set_angular_velocity(Vector3::new(5.5, 3.0, -4.5));
        r.timer = RAGDOLL_DURATION_SECS;
        r.root.set_visible(true);

        self.npcs[idx].ragdoll = Some(r);
    }

    pub fn update(&mut self, dt: f32, ferret_pos: Vector3) {
        let mut recovered = std::mem::take(&mut self.scratch_recovered);
        recovered.clear();
        for (i, npc) in self.npcs.iter_mut().enumerate() {
            if let Some(r) = &mut npc.ragdoll {
                r.timer -= dt;
                if r.timer <= 0.0 {
                    let recover = r.pelvis.get_global_position();
                    npc.pos = Vector3::new(recover.x, npc.home_pos.y, recover.z);
                    npc.node.set_position(npc.pos);
                    npc.node.set_visible(true);
                    recovered.push(i);
                }
                continue;
            }

            let to_ferret = ferret_pos - npc.pos;
            let dist_sq = to_ferret.length_squared();

            if npc.panic_timer > 0.0 {
                npc.panic_timer -= dt;
                let speed = if npc.role == NpcRole::Chicken { 5.8 } else { 4.2 };
                npc.pos += npc.walk_dir * speed * dt;
                npc.yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
            } else if npc.role == NpcRole::MuseumGuard
                && dist_sq < 18.0 * 18.0
                && dist_sq > 2.2 * 2.2
            {
                let dir = Vector3::new(to_ferret.x, 0.0, to_ferret.z).normalized();
                npc.pos += dir * 3.8 * dt;
                npc.yaw = dir.x.atan2(dir.z);
            } else {
                npc.state_timer -= dt;
                if npc.state_timer <= 0.0 {
                    npc.state_timer = 2.4;
                    let ang = (npc.pos.x * 0.7 + npc.home_pos.z * 0.3).sin() * std::f32::consts::PI;
                    let to_home = npc.home_pos - npc.pos;
                    if to_home.length_squared() > 7.5 * 7.5 {
                        npc.walk_dir = Vector3::new(to_home.x, 0.0, to_home.z).normalized();
                    } else {
                        npc.walk_dir = Vector3::new(ang.sin(), 0.0, ang.cos());
                    }
                }
                npc.pos += npc.walk_dir * 0.8 * dt;
                npc.yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
            }

            let bob = if npc.panic_timer > 0.0 {
                (npc.panic_timer * 14.0).sin().abs() * 0.25
            } else {
                0.0
            };
            npc.node.set_position(npc.pos + Vector3::new(0.0, bob, 0.0));
            npc.node.set_rotation(Vector3::new(0.0, npc.yaw, 0.0));
        }

        for idx in recovered.drain(..) {
            if let Some(r) = self.npcs[idx].ragdoll.take() {
                self.release_ragdoll_rig(r);
            }
        }
        self.scratch_recovered = recovered;
    }
}

impl Drop for NpcWorld {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl ChaosNpc {
    pub fn current_pos(&self) -> Vector3 {
        if let Some(r) = &self.ragdoll {
            r.pelvis.get_global_position()
        } else {
            self.pos
        }
    }
}
