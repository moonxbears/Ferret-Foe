//! Articulated ferret `CharacterBody3D` controller, vent-crouch squeeze, swimming,
//! pooled `MultiMeshInstance3D` particles, and 5-body ragdoll.
//!
//! Zero runtime `StandardMaterial3D` or `MeshInstance3D` allocations occur on particle bursts
//! or gear swaps; all materials and meshes come from `MaterialPalette` and `MeshCache`.

use crate::player::gear::{
    GearKind, GearLoadout, build_captain_hat_node, build_golden_ladle_node, build_hard_hat_node,
    build_red_solo_cup_from_parts, build_red_solo_cup_node, build_roller_skate_node,
    build_soda_jetpack_node, build_space_helmet_node,
};
use crate::world::island_map::SEA_LEVEL;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::generic6_dof_joint_3d::Param as JointParam;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, CapsuleShape3D, CharacterBody3D, CollisionShape3D, Generic6DofJoint3D,
    MeshInstance3D, MultiMesh, MultiMeshInstance3D, Node3D, RigidBody3D, Shape3D, SphereShape3D,
    StandardMaterial3D,
};
use godot::prelude::*;

const PARTICLE_POOL_CAP: usize = 128;
const PARTICLE_GRAVITY_MPS2: f32 = 14.0;
const PARTICLE_LIFETIME_SECS: f32 = 0.55;
const STANDING_HEIGHT_M: f32 = 0.86;
const CROUCH_HEIGHT_M: f32 = 0.48;
const PAW_BASE_OFFSETS: [Vector3; 4] = [
    Vector3::new(-0.18, 0.14, 0.22),
    Vector3::new(0.18, 0.14, 0.22),
    Vector3::new(-0.19, 0.14, -0.26),
    Vector3::new(0.19, 0.14, -0.26),
];

struct ParticleSlot {
    pos: Vector3,
    vel: Vector3,
    color: Color,
    diameter: f32,
    life: f32,
    max_life: f32,
}

struct FerretRagdollAssets {
    fur_brown: Gd<StandardMaterial3D>,
    fur_cream: Gd<StandardMaterial3D>,
    fur_dark: Gd<StandardMaterial3D>,
    cup_red: Gd<StandardMaterial3D>,
    cup_white: Gd<StandardMaterial3D>,
    sphere_mesh: Gd<ArrayMesh>,
    cyl_12: Gd<ArrayMesh>,
    torus_12x6: Gd<ArrayMesh>,
    part_shapes: [Gd<Shape3D>; 5],
}

pub struct RagdollFerret {
    pub root: Gd<Node3D>,
    pub pelvis: Gd<RigidBody3D>,
    pub chest: Gd<RigidBody3D>,
    pub head: Gd<RigidBody3D>,
}

pub struct FerretAgent {
    pub body: Gd<CharacterBody3D>,
    pub col_shape: Gd<CollisionShape3D>,
    cap_shape: Gd<CapsuleShape3D>,
    pub rig_root: Gd<Node3D>,
    pub head_node: Gd<Node3D>,
    pub chest_node: Gd<Node3D>,
    pub tail_node: Gd<Node3D>,
    pub paw_nodes: [Gd<Node3D>; 4],
    pub hand_socket: Gd<Node3D>,
    pub head_socket: Gd<Node3D>,
    pub back_socket: Gd<Node3D>,
    pub skate_nodes: [Gd<Node3D>; 4],
    pub gear: GearLoadout,
    pub yaw: f32,
    pub velocity: Vector3,
    pub is_crouching: bool,
    pub attack_timer: f32,
    pub dook_timer: f32,
    pub anim_time: f32,
    pub jetpack_fuel: f32,
    pub ragdoll: Option<RagdollFerret>,
    pub ragdoll_cooldown: f32,
    pub grabbed_prop_idx: Option<usize>,
    pub grabbed_npc_idx: Option<usize>,
    pub mounted_vehicle_idx: Option<usize>,
    parent_ref: Gd<Node3D>,
    _particle_mm_node: Gd<MultiMeshInstance3D>,
    particle_mm: Gd<MultiMesh>,
    particles: Vec<ParticleSlot>,
    pub coyote_timer: f32,
    pub air_flipped: bool,
    gear_cup_node: Gd<Node3D>,
    gear_hard_hat_node: Gd<Node3D>,
    gear_space_helmet_node: Gd<Node3D>,
    gear_captain_hat_node: Gd<Node3D>,
    gear_ladle_node: Gd<Node3D>,
    gear_jetpack_node: Gd<Node3D>,
    ragdoll_assets: FerretRagdollAssets,
}

fn add_mesh_child(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
    cast_shadow: bool,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    parent.add_child(&mi);
}

fn make_sphere_shape(radius: f32) -> Gd<Shape3D> {
    let mut sh = SphereShape3D::new_gd();
    sh.set_radius(radius);
    sh.upcast()
}

impl FerretAgent {
    /// Construct the player ferret rig, pre-attached gear visuals, and pooled particle `MultiMesh`.
    pub fn new(
        parent: &mut Gd<Node3D>,
        spawn_pos: Vector3,
        spawn_yaw: f32,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> Self {
        let mut body = CharacterBody3D::new_alloc();
        body.set_name("FerretPlayer");
        body.set_position(spawn_pos);
        body.set_rotation(Vector3::new(0.0, spawn_yaw, 0.0));
        body.set_floor_snap_length(0.45);
        body.set_up_direction(Vector3::UP);

        let mut col_shape = CollisionShape3D::new_alloc();
        let mut cap_shape = CapsuleShape3D::new_gd();
        cap_shape.set_radius(0.32);
        cap_shape.set_height(STANDING_HEIGHT_M);
        col_shape.set_shape(&cap_shape);
        col_shape.set_position(Vector3::new(0.0, 0.44, 0.0));
        body.add_child(&col_shape);

        let mut rig_root = Node3D::new_alloc();
        rig_root.set_name("FerretRig");
        body.add_child(&rig_root);

        // Pelvis / lower torso (hero silhouette uses sphere_16x8).
        add_mesh_child(
            &mut rig_root,
            &mesh_cache.sphere_16x8,
            &mats.fur_brown,
            Vector3::new(0.0, 0.34, -0.18),
            Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.48, 0.56, 0.48),
            true,
        );

        // Chest / flexible upper torso
        let mut chest_node = Node3D::new_alloc();
        chest_node.set_name("Chest");
        chest_node.set_position(Vector3::new(0.0, 0.38, 0.16));
        rig_root.add_child(&chest_node);

        add_mesh_child(
            &mut chest_node,
            &mesh_cache.sphere_16x8,
            &mats.fur_brown,
            Vector3::ZERO,
            Vector3::new(std::f32::consts::FRAC_PI_2 - 0.18, 0.0, 0.0),
            Vector3::new(0.44, 0.52, 0.44),
            true,
        );
        add_mesh_child(
            &mut chest_node,
            &mesh_cache.sphere_16x8,
            &mats.fur_cream,
            Vector3::new(0.0, -0.07, 0.04),
            Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.36, 0.46, 0.36),
            false,
        );

        // Back gear socket (Soda Jetpack)
        let mut back_socket = Node3D::new_alloc();
        back_socket.set_name("BackSocket");
        back_socket.set_position(Vector3::new(0.0, 0.22, -0.12));
        back_socket.set_rotation(Vector3::new(-0.35, 0.0, 0.0));
        let gear_jetpack_node = build_soda_jetpack_node(mats, mesh_cache);
        back_socket.add_child(&gear_jetpack_node);
        chest_node.add_child(&back_socket);

        // Hand / Ladle socket
        let mut hand_socket = Node3D::new_alloc();
        hand_socket.set_name("HandSocket");
        hand_socket.set_position(Vector3::new(0.22, 0.05, 0.18));
        let gear_ladle_node = build_golden_ladle_node(mats, mesh_cache);
        hand_socket.add_child(&gear_ladle_node);
        chest_node.add_child(&hand_socket);

        // Expressive ferret head
        let mut head_node = Node3D::new_alloc();
        head_node.set_name("Head");
        head_node.set_position(Vector3::new(0.0, 0.24, 0.24));
        chest_node.add_child(&head_node);

        add_mesh_child(
            &mut head_node,
            &mesh_cache.sphere_16x8,
            &mats.fur_cream,
            Vector3::ZERO,
            Vector3::ZERO,
            Vector3::new(0.38, 0.36, 0.38),
            true,
        );
        // Bandit eye mask
        add_mesh_child(
            &mut head_node,
            &mesh_cache.box_unit,
            &mats.fur_dark,
            Vector3::new(0.0, 0.03, 0.11),
            Vector3::ZERO,
            Vector3::new(0.31, 0.11, 0.14),
            false,
        );
        // Snout & pink nose
        add_mesh_child(
            &mut head_node,
            &mesh_cache.sphere_12x6,
            &mats.fur_cream,
            Vector3::new(0.0, -0.05, 0.16),
            Vector3::ZERO,
            Vector3::new(0.20, 0.18, 0.20),
            false,
        );
        add_mesh_child(
            &mut head_node,
            &mesh_cache.sphere_12x6,
            &mats.pink_nose,
            Vector3::new(0.0, -0.02, 0.25),
            Vector3::ZERO,
            Vector3::new(0.09, 0.08, 0.09),
            false,
        );

        // Glossy eyes, catchlight sparkles, and rounded ears
        for side in [-0.085_f32, 0.085_f32] {
            add_mesh_child(
                &mut head_node,
                &mesh_cache.sphere_12x6,
                &mats.eye_black,
                Vector3::new(side, 0.04, 0.17),
                Vector3::ZERO,
                Vector3::new(0.084, 0.084, 0.084),
                false,
            );
            add_mesh_child(
                &mut head_node,
                &mesh_cache.sphere_12x6,
                &mats.eye_white,
                Vector3::new(side + 0.012, 0.054, 0.205),
                Vector3::ZERO,
                Vector3::new(0.03, 0.03, 0.03),
                false,
            );
            add_mesh_child(
                &mut head_node,
                &mesh_cache.sphere_12x6,
                &mats.fur_brown,
                Vector3::new(side * 1.65, 0.15, -0.02),
                Vector3::ZERO,
                Vector3::new(0.136, 0.12, 0.136),
                false,
            );
        }

        // Head hat socket with pre-attached gear nodes toggled via visibility (zero churn on swap).
        let mut head_socket = Node3D::new_alloc();
        head_socket.set_name("HeadSocket");
        head_socket.set_position(Vector3::new(0.0, 0.18, -0.01));
        let gear_cup_node = build_red_solo_cup_node(mats, mesh_cache);
        let gear_hard_hat_node = build_hard_hat_node(mats, mesh_cache);
        let gear_space_helmet_node = build_space_helmet_node(mats, mesh_cache);
        let gear_captain_hat_node = build_captain_hat_node(mats, mesh_cache);
        head_socket.add_child(&gear_cup_node);
        head_socket.add_child(&gear_hard_hat_node);
        head_socket.add_child(&gear_space_helmet_node);
        head_socket.add_child(&gear_captain_hat_node);
        head_node.add_child(&head_socket);

        // Fluffy dark-tipped wagging tail
        let mut tail_node = Node3D::new_alloc();
        tail_node.set_name("Tail");
        tail_node.set_position(Vector3::new(0.0, 0.36, -0.44));
        rig_root.add_child(&tail_node);

        add_mesh_child(
            &mut tail_node,
            &mesh_cache.sphere_12x6,
            &mats.fur_dark,
            Vector3::new(0.0, 0.12, -0.26),
            Vector3::new(std::f32::consts::FRAC_PI_2 + 0.35, 0.0, 0.0),
            Vector3::new(0.22, 0.68, 0.22),
            true,
        );

        // 4 little paws + Yellow Roller Skate sockets
        let mut paw_nodes_vec = Vec::with_capacity(4);
        let mut skate_nodes_vec = Vec::with_capacity(4);
        for (i, &off) in PAW_BASE_OFFSETS.iter().enumerate() {
            let mut paw = Node3D::new_alloc();
            paw.set_name(&format!("Paw{i}"));
            paw.set_position(off);
            add_mesh_child(
                &mut paw,
                &mesh_cache.sphere_12x6,
                &mats.fur_dark,
                Vector3::ZERO,
                Vector3::ZERO,
                Vector3::new(0.144, 0.19, 0.144),
                false,
            );

            let mut skate = build_roller_skate_node(mats, mesh_cache);
            skate.set_position(Vector3::new(0.0, -0.11, 0.02));
            paw.add_child(&skate);
            skate_nodes_vec.push(skate);

            rig_root.add_child(&paw);
            paw_nodes_vec.push(paw);
        }
        let paw_nodes: [Gd<Node3D>; 4] = [
            paw_nodes_vec[0].clone(),
            paw_nodes_vec[1].clone(),
            paw_nodes_vec[2].clone(),
            paw_nodes_vec[3].clone(),
        ];
        let skate_nodes: [Gd<Node3D>; 4] = [
            skate_nodes_vec[0].clone(),
            skate_nodes_vec[1].clone(),
            skate_nodes_vec[2].clone(),
            skate_nodes_vec[3].clone(),
        ];

        parent.add_child(&body);

        // Single pooled 128-cap MultiMeshInstance3D for all ferret bursts (zero alloc/free churn).
        let mut particle_mm = MultiMesh::new_gd();
        particle_mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        particle_mm.set_use_colors(true);
        particle_mm.set_mesh(&mesh_cache.particle_8x4);
        particle_mm.set_instance_count(PARTICLE_POOL_CAP as i32);
        particle_mm.set_visible_instance_count(0);

        let mut particle_mm_node = MultiMeshInstance3D::new_alloc();
        particle_mm_node.set_name("FerretParticles");
        particle_mm_node.set_multimesh(&particle_mm);
        particle_mm_node.set_material_override(&mats.particle_unshaded);
        particle_mm_node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        particle_mm_node.set_custom_aabb(Aabb::new(
            Vector3::new(-2500.0, -200.0, -1500.0),
            Vector3::new(5000.0, 1200.0, 3000.0),
        ));
        parent.add_child(&particle_mm_node);

        let ragdoll_assets = FerretRagdollAssets {
            fur_brown: mats.fur_brown.clone(),
            fur_cream: mats.fur_cream.clone(),
            fur_dark: mats.fur_dark.clone(),
            cup_red: mats.cup_red.clone(),
            cup_white: mats.cup_white.clone(),
            sphere_mesh: mesh_cache.sphere_12x6.clone(),
            cyl_12: mesh_cache.cyl_12.clone(),
            torus_12x6: mesh_cache.torus_12x6.clone(),
            part_shapes: [
                make_sphere_shape(0.22),
                make_sphere_shape(0.20),
                make_sphere_shape(0.18),
                make_sphere_shape(0.11),
                make_sphere_shape(0.09),
            ],
        };

        let mut agent = Self {
            body,
            col_shape,
            cap_shape,
            rig_root,
            head_node,
            chest_node,
            tail_node,
            paw_nodes,
            hand_socket,
            head_socket,
            back_socket,
            skate_nodes,
            gear: GearLoadout::new(),
            yaw: spawn_yaw,
            velocity: Vector3::ZERO,
            is_crouching: false,
            attack_timer: 0.0,
            dook_timer: 0.0,
            anim_time: 0.0,
            jetpack_fuel: 1.0,
            ragdoll: None,
            ragdoll_cooldown: 0.0,
            grabbed_prop_idx: None,
            grabbed_npc_idx: None,
            mounted_vehicle_idx: None,
            parent_ref: parent.clone(),
            _particle_mm_node: particle_mm_node,
            particle_mm,
            particles: Vec::with_capacity(PARTICLE_POOL_CAP),
            coyote_timer: 0.0,
            air_flipped: false,
            gear_cup_node,
            gear_hard_hat_node,
            gear_space_helmet_node,
            gear_captain_hat_node,
            gear_ladle_node,
            gear_jetpack_node,
            ragdoll_assets,
        };
        agent.refresh_gear_visuals();
        agent
    }

    pub fn refresh_gear_visuals(&mut self) {
        self.gear_cup_node
            .set_visible(self.gear.is_equipped(GearKind::RedSoloCup));
        self.gear_hard_hat_node
            .set_visible(self.gear.is_equipped(GearKind::HardHat));
        self.gear_space_helmet_node
            .set_visible(self.gear.is_equipped(GearKind::SpaceHelmet));
        self.gear_captain_hat_node
            .set_visible(self.gear.is_equipped(GearKind::CaptainHat));
        self.gear_ladle_node
            .set_visible(self.gear.is_equipped(GearKind::GoldenLadle));
        self.gear_jetpack_node
            .set_visible(self.gear.is_equipped(GearKind::SodaJetpack));

        let show_skates = self.gear.is_equipped(GearKind::YellowRollerSkates);
        for s in &mut self.skate_nodes {
            s.set_visible(show_skates);
        }
    }

    pub fn pos(&self) -> Vector3 {
        if let Some(r) = &self.ragdoll {
            r.pelvis.get_global_position()
        } else {
            self.body.get_global_position()
        }
    }

    pub fn forward(&self) -> Vector3 {
        Vector3::new(self.yaw.sin(), 0.0, self.yaw.cos()).normalized()
    }

    pub fn is_ragdolled(&self) -> bool {
        self.ragdoll.is_some()
    }

    /// Returns the number of currently active pooled particle instances.
    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub fn teleport(&mut self, pos: Vector3, yaw: f32) {
        self.recover_from_ragdoll();
        self.mounted_vehicle_idx = None;
        self.grabbed_prop_idx = None;
        self.grabbed_npc_idx = None;
        self.body.set_global_position(pos);
        self.body.set_rotation(Vector3::new(0.0, yaw, 0.0));
        self.body.set_velocity(Vector3::ZERO);
        self.velocity = Vector3::ZERO;
        self.yaw = yaw;
    }

    /// Emit particles into the fixed-capacity `MultiMesh` pool without allocating nodes or materials.
    pub fn spawn_burst(&mut self, pos: Vector3, count: usize, color: Color, speed: f32, size: f32) {
        let diameter = (size * 2.0).max(0.02);
        let denom = count.max(1) as f32;
        for i in 0..count {
            if self.particles.len() >= PARTICLE_POOL_CAP {
                break;
            }
            let ang = (i as f32 / denom) * std::f32::consts::TAU + self.anim_time;
            let vel = Vector3::new(
                ang.cos() * speed,
                speed * (0.65 + (i % 3) as f32 * 0.25),
                ang.sin() * speed,
            );
            let idx = self.particles.len() as i32;
            self.particles.push(ParticleSlot {
                pos,
                vel,
                color,
                diameter,
                life: PARTICLE_LIFETIME_SECS,
                max_life: PARTICLE_LIFETIME_SECS,
            });
            let xf = Transform3D::new(Basis::from_scale(Vector3::splat(diameter)), pos);
            self.particle_mm.set_instance_transform(idx, xf);
            self.particle_mm.set_instance_color(idx, color);
        }
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    pub fn enter_ragdoll(&mut self, kick_vel: Vector3) {
        if self.ragdoll.is_some() || self.ragdoll_cooldown > 0.0 {
            return;
        }
        let origin = self.body.get_global_position() + Vector3::new(0.0, 0.55, 0.0);
        let base_vel = self.velocity + kick_vel;
        self.body.set_visible(false);
        self.col_shape.set_disabled(true);

        let mut root = Node3D::new_alloc();
        root.set_name("FerretRagdoll");
        self.parent_ref.add_child(&root);

        let assets = &self.ragdoll_assets;
        let make_part = |parent: &mut Gd<Node3D>,
                         name: &str,
                         pos: Vector3,
                         radius: f32,
                         mass: f32,
                         mat: &Gd<StandardMaterial3D>,
                         shape: &Gd<Shape3D>|
         -> Gd<RigidBody3D> {
            let mut rb = RigidBody3D::new_alloc();
            rb.set_name(name);
            rb.set_mass(mass);
            rb.set_position(pos);
            let mut mi = MeshInstance3D::new_alloc();
            mi.set_mesh(&assets.sphere_mesh);
            mi.set_material_override(mat);
            mi.set_scale(Vector3::new(radius * 2.0, radius * 2.1, radius * 2.0));
            rb.add_child(&mi);
            let mut cs = CollisionShape3D::new_alloc();
            cs.set_shape(shape);
            rb.add_child(&cs);
            parent.add_child(&rb);
            rb
        };

        let fwd = self.forward();
        let mut pelvis = make_part(
            &mut root,
            "Pelvis",
            origin - fwd * 0.18,
            0.22,
            1.4,
            &assets.fur_brown,
            &assets.part_shapes[0],
        );
        let mut chest = make_part(
            &mut root,
            "Chest",
            origin + fwd * 0.18,
            0.20,
            1.2,
            &assets.fur_brown,
            &assets.part_shapes[1],
        );
        let mut head = make_part(
            &mut root,
            "Head",
            origin + fwd * 0.52 + Vector3::new(0.0, 0.15, 0.0),
            0.18,
            0.8,
            &assets.fur_cream,
            &assets.part_shapes[2],
        );
        let tail1 = make_part(
            &mut root,
            "Tail1",
            origin - fwd * 0.52,
            0.11,
            0.35,
            &assets.fur_dark,
            &assets.part_shapes[3],
        );
        let tail2 = make_part(
            &mut root,
            "Tail2",
            origin - fwd * 0.82,
            0.09,
            0.25,
            &assets.fur_dark,
            &assets.part_shapes[4],
        );

        if self.gear.is_equipped(GearKind::RedSoloCup) {
            let mut cup = build_red_solo_cup_from_parts(
                &assets.cup_red,
                &assets.cup_white,
                &assets.cyl_12,
                &assets.torus_12x6,
            );
            cup.set_position(Vector3::new(0.0, 0.16, 0.0));
            head.add_child(&cup);
        }

        // Wire Generic6DofJoint3D ONLY AFTER both bodies and the joint are in the SceneTree.
        let wire_joint = |parent: &mut Gd<Node3D>,
                          a: &Gd<RigidBody3D>,
                          b: &Gd<RigidBody3D>,
                          anchor: Vector3| {
            let mut j = Generic6DofJoint3D::new_alloc();
            j.set_position(anchor);
            parent.add_child(&j);
            j.set_node_a(&a.get_path());
            j.set_node_b(&b.get_path());
            j.set_param_x(JointParam::ANGULAR_LOWER_LIMIT, -0.85);
            j.set_param_x(JointParam::ANGULAR_UPPER_LIMIT, 0.85);
            j.set_param_y(JointParam::ANGULAR_LOWER_LIMIT, -0.85);
            j.set_param_y(JointParam::ANGULAR_UPPER_LIMIT, 0.85);
            j.set_param_z(JointParam::ANGULAR_LOWER_LIMIT, -0.65);
            j.set_param_z(JointParam::ANGULAR_UPPER_LIMIT, 0.65);
        };

        wire_joint(&mut root, &pelvis, &chest, origin);
        wire_joint(&mut root, &chest, &head, origin + fwd * 0.35);
        wire_joint(&mut root, &pelvis, &tail1, origin - fwd * 0.35);
        wire_joint(&mut root, &tail1, &tail2, origin - fwd * 0.68);

        pelvis.set_linear_velocity(base_vel);
        chest.set_linear_velocity(base_vel + Vector3::new(0.0, 2.2, 0.0));
        head.set_linear_velocity(base_vel + Vector3::new(0.0, 3.0, 0.0));
        pelvis.set_angular_velocity(Vector3::new(4.5, 2.5, -5.0));

        self.ragdoll = Some(RagdollFerret {
            root,
            pelvis,
            chest,
            head,
        });
    }

    pub fn recover_from_ragdoll(&mut self) {
        if let Some(mut r) = self.ragdoll.take() {
            let recover_pos = r.pelvis.get_global_position() + Vector3::new(0.0, 0.55, 0.0);
            r.root.queue_free();
            self.body.set_visible(true);
            self.col_shape.set_disabled(false);
            self.body.set_global_position(recover_pos);
            self.velocity = Vector3::new(0.0, 3.5, 0.0);
            self.ragdoll_cooldown = 0.25;
        }
    }

    pub fn update_particles(&mut self, dt: f32) {
        if self.particles.is_empty() {
            return;
        }
        let mut i = 0;
        while i < self.particles.len() {
            self.particles[i].life -= dt;
            if self.particles[i].life <= 0.0 {
                self.particles.swap_remove(i);
            } else {
                let p = &mut self.particles[i];
                p.vel.y -= PARTICLE_GRAVITY_MPS2 * dt;
                p.pos += p.vel * dt;
                let frac = (p.life / p.max_life).clamp(0.05, 1.0);
                let s = p.diameter * frac;
                let xf = Transform3D::new(Basis::from_scale(Vector3::splat(s)), p.pos);
                let col = Color::from_rgba(p.color.r, p.color.g, p.color.b, frac);
                self.particle_mm.set_instance_transform(i as i32, xf);
                self.particle_mm.set_instance_color(i as i32, col);
                i += 1;
            }
        }
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    pub fn physics_step(
        &mut self,
        dt: f32,
        move_input_world: Vector3,
        sprint: bool,
        jump_just_pressed: bool,
        jump_held: bool,
        crouch_held: bool,
    ) {
        self.anim_time += dt;
        self.ragdoll_cooldown = (self.ragdoll_cooldown - dt).max(0.0);
        self.attack_timer = (self.attack_timer - dt).max(0.0);
        self.dook_timer = (self.dook_timer - dt).max(0.0);
        self.update_particles(dt);

        if let Some(r) = &mut self.ragdoll {
            if move_input_world.length_squared() > 0.05 {
                let force = move_input_world.normalized() * 34.0;
                r.chest.apply_central_force(force);
                r.pelvis
                    .apply_torque(Vector3::new(force.z * 0.4, 2.5, -force.x * 0.4));
            }
            return;
        }

        if self.mounted_vehicle_idx.is_some() {
            self.body.set_rotation(Vector3::new(0.0, self.yaw, 0.0));
            return;
        }

        // Vent crouch squeeze updates cached CapsuleShape3D handle with zero cast overhead.
        if self.is_crouching != crouch_held {
            self.is_crouching = crouch_held;
            let target_h = if self.is_crouching {
                CROUCH_HEIGHT_M
            } else {
                STANDING_HEIGHT_M
            };
            self.cap_shape.set_height(target_h);
            self.col_shape
                .set_position(Vector3::new(0.0, target_h * 0.52, 0.0));
        }

        let pos = self.body.get_global_position();
        let in_water = pos.y < SEA_LEVEL + 0.05;
        let on_floor = self.body.is_on_floor();
        if on_floor {
            self.coyote_timer = 0.14;
            self.air_flipped = false;
            self.jetpack_fuel = (self.jetpack_fuel + dt * 0.9).min(1.0);
        } else {
            self.coyote_timer = (self.coyote_timer - dt).max(0.0);
        }

        let base_speed = if self.is_crouching {
            8.5
        } else if sprint {
            19.0
        } else {
            12.8
        };
        let speed = base_speed
            * self.gear.speed_mult()
            * if in_water {
                self.gear.swim_mult() * 0.72
            } else {
                1.0
            };

        let horiz_target = move_input_world * speed;
        let accel = if on_floor {
            if self.gear.is_equipped(GearKind::YellowRollerSkates) {
                7.5
            } else {
                14.0
            }
        } else {
            5.0
        };

        self.velocity.x += (horiz_target.x - self.velocity.x) * (accel * dt).min(1.0);
        self.velocity.z += (horiz_target.z - self.velocity.z) * (accel * dt).min(1.0);

        if move_input_world.length_squared() > 0.02 {
            let target_yaw = move_input_world.x.atan2(move_input_world.z);
            let mut diff = target_yaw - self.yaw;
            while diff > std::f32::consts::PI {
                diff -= std::f32::consts::TAU;
            }
            while diff < -std::f32::consts::PI {
                diff += std::f32::consts::TAU;
            }
            self.yaw += diff * (12.0 * dt).min(1.0);
        }

        if in_water {
            let depth = (SEA_LEVEL + 0.05 - pos.y).clamp(0.0, 2.0);
            self.velocity.y += (depth * 22.0 - self.velocity.y * 4.5) * dt;
            if jump_just_pressed {
                self.velocity.y = 9.0;
            }
        } else {
            let grav = 22.0 * self.gear.gravity_mult();
            self.velocity.y -= grav * dt;

            if jump_just_pressed && (self.coyote_timer > 0.0 || !self.air_flipped) {
                let is_flip = self.coyote_timer <= 0.0;
                self.velocity.y = if is_flip { 10.6 } else { 11.4 };
                if is_flip {
                    self.air_flipped = true;
                }
                self.coyote_timer = 0.0;
            }
            if jump_held && self.gear.is_equipped(GearKind::SodaJetpack) && self.jetpack_fuel > 0.02 {
                self.velocity.y += 38.0 * dt;
                self.velocity.y = self.velocity.y.min(18.0);
                self.jetpack_fuel = (self.jetpack_fuel - dt * 0.5).max(0.0);
                if (self.anim_time * 30.0) as i32 % 3 == 0 {
                    self.spawn_burst(
                        pos + Vector3::new(0.0, 0.3, 0.0),
                        1,
                        Color::from_rgb(0.95, 0.92, 0.85),
                        2.5,
                        0.12,
                    );
                }
            }
        }

        let hspeed = (self.velocity.x * self.velocity.x + self.velocity.z * self.velocity.z).sqrt();
        if on_floor
            && self.gear.is_equipped(GearKind::YellowRollerSkates)
            && hspeed > 8.0
            && ((self.anim_time * 16.0) as i32 % 3 == 0)
        {
            self.spawn_burst(
                pos + Vector3::new(0.0, 0.12, 0.0),
                1,
                Color::from_rgb(0.92, 0.86, 0.72),
                1.8,
                0.11,
            );
        }

        self.body.set_velocity(self.velocity);
        self.body.move_and_slide();
        self.velocity = self.body.get_velocity();
        self.body.set_rotation(Vector3::new(0.0, self.yaw, 0.0));

        let squash_y = if self.is_crouching { 0.56 } else { 1.0 };
        let dook_hop = if self.dook_timer > 0.0 {
            (self.dook_timer * 26.0).sin().abs() * 0.32
        } else {
            0.0
        };
        let gallop = if hspeed > 1.2 && on_floor {
            (self.anim_time * (9.0 + hspeed * 0.35)).sin()
        } else {
            0.0
        };
        self.rig_root.set_scale(Vector3::new(
            if self.is_crouching { 1.15 } else { 1.0 },
            squash_y,
            if self.is_crouching { 1.18 } else { 1.0 },
        ));
        self.rig_root
            .set_position(Vector3::new(0.0, dook_hop + gallop.abs() * 0.06, 0.0));

        let pitch_arch = gallop * 0.14 + if self.attack_timer > 0.0 { -0.35 } else { 0.0 };
        let dook_roll = if self.dook_timer > 0.0 {
            (self.dook_timer * 32.0).sin() * 0.45
        } else {
            0.0
        };
        self.chest_node
            .set_rotation(Vector3::new(pitch_arch, 0.0, dook_roll));
        self.head_node
            .set_rotation(Vector3::new(-pitch_arch * 0.6, (self.anim_time * 2.2).sin() * 0.06, 0.0));
        self.tail_node
            .set_rotation(Vector3::new(gallop * 0.25, (self.anim_time * 7.0).sin() * 0.32, 0.0));

        let swing = if self.attack_timer > 0.0 {
            (self.attack_timer * 22.0).sin() * 1.15
        } else {
            0.0
        };
        self.hand_socket
            .set_rotation(Vector3::new(swing, 0.0, -swing * 0.4));

        for (i, paw) in self.paw_nodes.iter_mut().enumerate() {
            let phase = if i < 2 { 0.0 } else { std::f32::consts::PI };
            let off_z = (self.anim_time * 12.0 + phase).sin() * 0.09 * (hspeed / 12.0).clamp(0.0, 1.4);
            paw.set_position(PAW_BASE_OFFSETS[i] + Vector3::new(0.0, off_z.max(0.0) * 0.8, off_z));
        }
    }
}
