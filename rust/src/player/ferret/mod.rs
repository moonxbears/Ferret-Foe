//! Canonical player ferret controller (`FerretAgent`), articulated 26-bone skinned rig,
//! natural procedural locomotion & facial expressions, wearable gear attachments, pooled
//! `MultiMeshInstance3D` particles, and live ragdoll physics.

pub mod animation;
pub mod mesh;
pub mod physics;
pub mod rig;
pub mod skeleton;
pub mod studio;

pub use animation::{
    FerretAnimInput, FerretAnimator, FerretMotionPose, FerretMountKind, FerretMountPoseInput,
    FerretShowcasePose, FerretStoryAnim, FerretStoryAnimState, build_motion_showcase_pose,
    build_showcase_pose,
};
pub use rig::{FerretRig, FerretSharedAssets};
pub use skeleton::{FerretBone, FerretFacePose, FerretPose};
pub use studio::{FERRET_STUDIO_FOV_DEG, FerretStudioRig};

use crate::physics::godot_math::{clamp_finite_vec3, is_finite_vec3, safe_orthonormalized};
use crate::physics::tuning::{
    COLLISION_LAYER_PROPS, COLLISION_LAYER_VEHICLES, COLLISION_LAYER_WORLD,
    NPC_RAGDOLL_BODY_COUNT, PROP_COLLISION_MASK,
};
use crate::player::ferret::physics::{
    BASE_GRAVITY_MPS2, CROUCH_SPEED_MPS, GAG_JETPACK_REFILL, HorizStepInput,
    JETPACK_BURN_PER_SEC, JETPACK_MAX_UP_VEL_MPS, JETPACK_REFILL_PER_SEC, JETPACK_THRUST_MPS2,
    JumpState, PROP_PUSH_MAX_IMPULSE_NS, RAGDOLL_MAX_ANGULAR_SPEED_RAD_S,
    RAGDOLL_MAX_LINEAR_SPEED_MPS, SPRINT_SPEED_MPS, SlideState, WALK_SPEED_MPS,
    WATER_SPLASH_MIN_FALL_SPEED_MPS, WATER_SUBMERGE_THRESHOLD_M, WaterMotionInput, WaterSwimMode,
    clamp_ragdoll_angular_vel, clamp_ragdoll_linear_vel, clamp_vec3_len, compute_mouth_drag_anchor,
    compute_prop_push_impulse, compute_ragdoll_water_buoyancy_vel, compute_recovery_velocity,
    drag_speed_multiplier, prop_push_ferret_retention, step_horiz_velocity, step_water_motion,
    wrap_angle_rad,
};
use crate::player::gear::{
    ABILITY_MAX_FERRET_SPEED_MPS, ABILITY_ROOMBA_CRUISE_SPEED_MPS, AbilityRuntimeState, GearKind,
    GearLoadout, GearVisualSet, compute_bouncy_ragdoll_bounce, compute_roomba_ricochet_yaw,
    step_glider_velocity,
};
use crate::world::map::{WaterBodyKind, WaterSurfaceSample};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::character_body_3d::PlatformOnLeave;
use godot::classes::generic6_dof_joint_3d::Param as JointParam;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::node::PhysicsInterpolationMode;
use godot::classes::{
    CapsuleShape3D, CharacterBody3D, CollisionShape3D, Generic6DofJoint3D, MultiMesh,
    MultiMeshInstance3D, Node, Node3D, PhysicsMaterial, PhysicsRayQueryParameters3D, RigidBody3D,
    Shape3D, SphereShape3D,
};
use godot::prelude::*;

const PARTICLE_POOL_CAP: usize = 256;
const PARTICLE_GRAVITY_MPS2: f32 = 14.0;
const PARTICLE_LIFETIME_SECS: f32 = 0.55;
const PARTICLE_STREAK_MIN_SPEED_MPS: f32 = 1.2;
const PARTICLE_STREAK_SPEED_GAIN: f32 = 0.24;
const PARTICLE_STREAK_MAX_ELONGATION: f32 = 3.4;
const STANDING_HEIGHT_M: f32 = 0.86;
const CROUCH_HEIGHT_M: f32 = 0.48;
const CROUCH_HEADROOM_RAY_START_Y_M: f32 = 0.30;
const CROUCH_HEADROOM_MARGIN_M: f32 = 0.04;
const CROUCH_CEILING_MAX_NORMAL_Y: f32 = -0.25;
const FLOOR_MAX_ANGLE_DEG: f32 = 52.0;
const FLOOR_SNAP_LENGTH_M: f32 = 0.45;
const YAW_TURN_RATE_PER_SEC: f32 = 12.0;
const SWIM_SPEED_MULT: f32 = 0.72;
const BUBBLE_LIFETIME_SECS: f32 = 1.15;
const BUBBLE_GRAVITY_SCALE: f32 = -0.22;
const BUBBLE_WOBBLE_AMPLITUDE_MPS: f32 = 0.55;
const BUBBLE_WOBBLE_FREQ_RAD_S: f32 = 6.2;
const SWIM_STROKE_INTERVAL_SECS: f32 = 0.42;
const SWIM_STROKE_BOOST_INTERVAL_SECS: f32 = 0.28;
const UNDERWATER_BUBBLE_INTERVAL_SECS: f32 = 0.24;
const UNDERWATER_BUBBLE_BOOST_INTERVAL_SECS: f32 = 0.11;
const FUR_DRY_SECS: f32 = 6.0;
const FUR_SHAKE_DRY_MULT: f32 = 3.0;
const SHAKE_DROPLET_INTERVAL_SECS: f32 = 0.045;
const HARD_LANDING_PARTICLE_MIN_MPS: f32 = 8.0;
const RAGDOLL_BOUNCE: f32 = 0.34;
const RAGDOLL_FRICTION: f32 = 0.48;
const RAGDOLL_LINEAR_DAMP: f32 = 0.16;
const RAGDOLL_ANGULAR_DAMP: f32 = 0.50;
const RAGDOLL_RECOVERY_OFFSET_Y_M: f32 = 0.48;
const RAGDOLL_RECOVERY_COOLDOWN_SECS: f32 = 0.25;
const RAGDOLL_PART_RADII_M: [f32; 5] = [0.20, 0.19, 0.17, 0.10, 0.08];
/// Local `[forward_m, up_m]` offsets from ragdoll `origin` for `[pelvis, chest, head, tail1, tail2]`,
/// spaced with strictly positive sphere clearance (`dist > r_a + r_b`) so Jolt never depenetrates on spawn.
const RAGDOLL_PART_OFFSETS_FWD_UP_M: [[f32; 2]; 5] = [
    [-0.24, 0.0],  // Pelvis (r=0.20)
    [0.22, 0.0],   // Chest  (r=0.19, dist to pelvis = 0.46 > 0.39)
    [0.50, 0.26],  // Head   (r=0.17, dist to chest  = 0.382 > 0.36)
    [-0.56, 0.0],  // Tail1  (r=0.10, dist to pelvis = 0.32 > 0.30)
    [-0.80, 0.0],  // Tail2  (r=0.08, dist to tail1  = 0.24 > 0.18)
];
const RAGDOLL_STEER_FORCE_N: f32 = 46.0;
const RAGDOLL_STEER_TORQUE_NM: f32 = 0.52;
const RAGDOLL_STEER_YAW_TORQUE_NM: f32 = 3.2;
const RAGDOLL_STEER_FLOP_LIFT_N: f32 = 6.5;
const BOUNCY_LANDING_MIN_SPEED_MPS: f32 = 7.5;
const BOUNCY_LANDING_REBOUND_RATIO: f32 = 0.58;
const BOUNCY_LANDING_MAX_REBOUND_MPS: f32 = 14.5;
const PROP_PUSH_GEAR_MAX_IMPULSE_NS: f32 = PROP_PUSH_MAX_IMPULSE_NS * 1.35;
const PROP_PUSH_GEAR_MAX_TORQUE_NM: f32 = 14.0;
const ROOMBA_RICOCHET_COOLDOWN_SECS: f32 = 0.18;
const HAMSTER_PINBALL_MIN_REBOUND_MPS: f32 = 14.5;
const HAMSTER_PINBALL_REBOUND_COOLDOWN_SECS: f32 = 0.14;
const WALL_NORMAL_MAX_Y: f32 = 0.45;
const RECALL_HISTORY_CAP: usize = 220;
const RECALL_LOOKBACK_TICKS: usize = 210;
const MAG_CLING_FLOOR_MAX_ANGLE_DEG: f32 = 78.0;
const MAG_CLING_WALL_CLIMB_UP_MPS: f32 = 12.5;

/// Gameplay & audio events emitted by one fixed-tick [`FerretAgent::physics_step`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FerretStepEvents {
    pub jumped: bool,
    pub air_flipped: bool,
    pub landed_speed_mps: f32,
    pub water_splashed: bool,
    pub water_breached: bool,
    pub water_dived: bool,
    pub swim_stroke_pulse: bool,
    pub bubble_pulse: bool,
    pub pushed_props: u32,
}

struct ParticleSlot {
    pos: Vector3,
    vel: Vector3,
    color: Color,
    diameter: f32,
    life: f32,
    max_life: f32,
    gravity_scale: f32,
    wobble_phase: f32,
    surface_y_cap: Option<f32>,
}

/// Active 5-body Jolt physics ragdoll driving the canonical skinned `FerretRig` directly.
pub struct RagdollFerret {
    pub root: Gd<Node3D>,
    pub pelvis: Gd<RigidBody3D>,
    pub chest: Gd<RigidBody3D>,
    pub head: Gd<RigidBody3D>,
    pub tail1: Gd<RigidBody3D>,
    pub tail2: Gd<RigidBody3D>,
}

/// Canonical playable ferret agent: `CharacterBody3D` locomotion + 26-bone skinned `FerretRig` +
/// natural procedural animator + wearable gear + pooled particle emitter + Jolt ragdoll.
pub struct FerretAgent {
    pub body: Gd<CharacterBody3D>,
    pub col_shape: Gd<CollisionShape3D>,
    cap_shape: Gd<CapsuleShape3D>,
    pub rig: FerretRig,
    pub shared_assets: FerretSharedAssets,
    pub animator: FerretAnimator,
    pub story_anim: FerretStoryAnimState,
    pub in_vent: bool,
    pub beat6_determined: bool,
    pub gear: GearLoadout,
    pub gear_visuals: GearVisualSet,
    pub ability_state: AbilityRuntimeState,
    pub active_ability_speed_mult: f32,
    /// Scratch buffer recording frozen prop collisions `(rid, lin_imp, ang_imp)` during Time Stop
    /// so `app.rs` drains them into `DeferredTimeStopQueue` with zero per-frame allocations.
    pub deferred_prop_pushes: Vec<(Rid, Vector3, Vector3)>,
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
    pub grabbed_prop_rid: Option<Rid>,
    pub grabbed_npc_id: Option<u64>,
    pub grabbed_npc_label: Option<&'static str>,
    pub grabbed_npc_is_chicken: bool,
    grabbed_npc_bodies: Vec<Gd<RigidBody3D>>,
    grabbed_npc_rids: Vec<Rid>,
    pub mounted_vehicle_idx: Option<usize>,
    parent_ref: Gd<Node3D>,
    _particle_mm_node: Gd<MultiMeshInstance3D>,
    particle_mm: Gd<MultiMesh>,
    particles: Vec<ParticleSlot>,
    pub coyote_timer: f32,
    pub air_flipped: bool,
    pub in_water: bool,
    pub is_underwater: bool,
    pub water_depth_m: f32,
    pub water_surface_y_m: f32,
    pub water_body_kind: WaterBodyKind,
    pub fur_wetness: f32,
    shake_droplet_timer: f32,
    jump_state: JumpState,
    slide_state: SlideState,
    prev_crouch_held: bool,
    was_on_floor: bool,
    was_in_water: bool,
    swim_stroke_timer: f32,
    bubble_timer: f32,
    prev_vert_vel: f32,
    pending_startle: bool,
    last_visual_scale: f32,
    prev_pose: FerretPose,
    curr_pose: FerretPose,
    has_prev_pose: bool,
    prev_anim_time: f32,
    mag_cling_floor_raised: bool,
    phase_shift_mask_dropped: bool,
    recall_history: [Vector3; RECALL_HISTORY_CAP],
    recall_head: usize,
    recall_len: usize,
    roomba_bounce_count: usize,
    roomba_ricochet_cooldown_secs: f32,
    hamster_rebound_cooldown_secs: f32,
    ragdoll_shapes: [Gd<Shape3D>; 5],
    ragdoll_phys_mat: Gd<PhysicsMaterial>,
    headroom_ray_query: Gd<PhysicsRayQueryParameters3D>,
    _headroom_exclude_arr: Array<Rid>,
}

fn make_sphere_shape(radius: f32) -> Gd<Shape3D> {
    let mut sh = SphereShape3D::new_gd();
    sh.set_radius(radius);
    sh.upcast()
}

impl FerretAgent {
    /// Heap-allocating constructor keeping `FerretAgent` off mobile render-thread stacks.
    #[inline(never)]
    pub fn new_boxed(
        parent: &mut Gd<Node3D>,
        spawn_pos: Vector3,
        spawn_yaw: f32,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> Box<Self> {
        Box::new(Self::new(parent, spawn_pos, spawn_yaw, mats, mesh_cache))
    }

    /// Construct the player ferret rig, pre-attached gear visuals, and pooled particle `MultiMesh`.
    #[inline(never)]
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
        body.set_floor_max_angle(FLOOR_MAX_ANGLE_DEG.to_radians());
        body.set_floor_constant_speed_enabled(true);
        body.set_floor_snap_length(FLOOR_SNAP_LENGTH_M);
        body.set_floor_stop_on_slope_enabled(true);
        body.set_up_direction(Vector3::UP);
        body.set_collision_mask(PROP_COLLISION_MASK);
        body.set_platform_on_leave(PlatformOnLeave::DO_NOTHING);
        body.set_platform_floor_layers(COLLISION_LAYER_WORLD | COLLISION_LAYER_VEHICLES);

        let mut col_shape = CollisionShape3D::new_alloc();
        let mut cap_shape = CapsuleShape3D::new_gd();
        cap_shape.set_radius(0.32);
        cap_shape.set_height(STANDING_HEIGHT_M);
        col_shape.set_shape(&cap_shape);
        col_shape.set_position(Vector3::new(0.0, 0.44, 0.0));
        body.add_child(&col_shape);

        let shared_assets = FerretSharedAssets::new();
        let mut body_as_node: Gd<Node3D> = body.clone().upcast();
        let mut rig = FerretRig::new(&mut body_as_node, "FerretRig", &shared_assets);

        // Pre-attached 30-wearable visual set toggled via visibility on `BoneAttachment3D` sockets.
        let gear_visuals = GearVisualSet::attach_to_rig(&mut rig, mats, mesh_cache);

        parent.add_child(&body);
        let _ = body.get_global_transform_interpolated();
        body.reset_physics_interpolation();
        rig.root.set_as_top_level(true);
        rig.root
            .set_physics_interpolation_mode(PhysicsInterpolationMode::OFF);
        rig.root.set_global_transform(body.get_global_transform());

        // Single pooled 256-cap MultiMeshInstance3D for all ferret bursts (zero alloc/free churn).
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
        particle_mm_node.set_physics_interpolation_mode(PhysicsInterpolationMode::OFF);
        parent.add_child(&particle_mm_node);

        let ragdoll_shapes = [
            make_sphere_shape(RAGDOLL_PART_RADII_M[0]),
            make_sphere_shape(RAGDOLL_PART_RADII_M[1]),
            make_sphere_shape(RAGDOLL_PART_RADII_M[2]),
            make_sphere_shape(RAGDOLL_PART_RADII_M[3]),
            make_sphere_shape(RAGDOLL_PART_RADII_M[4]),
        ];
        let mut ragdoll_phys_mat = PhysicsMaterial::new_gd();
        ragdoll_phys_mat.set_bounce(RAGDOLL_BOUNCE);
        ragdoll_phys_mat.set_friction(RAGDOLL_FRICTION);

        let mut headroom_exclude_arr = Array::new();
        headroom_exclude_arr.push(body.get_rid());
        let mut headroom_ray_query = PhysicsRayQueryParameters3D::new_gd();
        headroom_ray_query.set_collision_mask(COLLISION_LAYER_WORLD);
        headroom_ray_query.set_hit_from_inside(false);
        headroom_ray_query.set_exclude(&headroom_exclude_arr);

        let mut agent = Self {
            body,
            col_shape,
            cap_shape,
            rig,
            shared_assets,
            animator: FerretAnimator::new(),
            story_anim: FerretStoryAnimState::new(),
            in_vent: false,
            beat6_determined: false,
            gear: GearLoadout::new(),
            gear_visuals,
            ability_state: AbilityRuntimeState::new(),
            active_ability_speed_mult: 1.0,
            deferred_prop_pushes: Vec::with_capacity(16),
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
            grabbed_prop_rid: None,
            grabbed_npc_id: None,
            grabbed_npc_label: None,
            grabbed_npc_is_chicken: false,
            grabbed_npc_bodies: Vec::with_capacity(NPC_RAGDOLL_BODY_COUNT),
            grabbed_npc_rids: Vec::with_capacity(NPC_RAGDOLL_BODY_COUNT),
            mounted_vehicle_idx: None,
            parent_ref: parent.clone(),
            _particle_mm_node: particle_mm_node,
            particle_mm,
            particles: Vec::with_capacity(PARTICLE_POOL_CAP),
            coyote_timer: 0.0,
            air_flipped: false,
            in_water: false,
            is_underwater: false,
            water_depth_m: 0.0,
            water_surface_y_m: 0.0,
            water_body_kind: WaterBodyKind::None,
            fur_wetness: 0.0,
            shake_droplet_timer: 0.0,
            jump_state: JumpState::default(),
            slide_state: SlideState::default(),
            prev_crouch_held: false,
            was_on_floor: true,
            was_in_water: false,
            swim_stroke_timer: 0.0,
            bubble_timer: 0.0,
            prev_vert_vel: 0.0,
            pending_startle: false,
            last_visual_scale: 1.0,
            prev_pose: FerretPose::rest(),
            curr_pose: FerretPose::rest(),
            has_prev_pose: false,
            prev_anim_time: 0.0,
            mag_cling_floor_raised: false,
            phase_shift_mask_dropped: false,
            recall_history: [spawn_pos; RECALL_HISTORY_CAP],
            recall_head: 1 % RECALL_HISTORY_CAP,
            recall_len: 1,
            roomba_bounce_count: 0,
            roomba_ricochet_cooldown_secs: 0.0,
            hamster_rebound_cooldown_secs: 0.0,
            ragdoll_shapes,
            ragdoll_phys_mat,
            headroom_ray_query,
            _headroom_exclude_arr: headroom_exclude_arr,
        };
        agent.refresh_gear_visuals();
        agent
    }

    pub fn refresh_gear_visuals(&mut self) {
        self.gear_visuals.sync_visibility(&self.gear);
        let bounce = compute_bouncy_ragdoll_bounce(RAGDOLL_BOUNCE, self.gear.has_bouncy_ragdoll());
        self.ragdoll_phys_mat.set_bounce(bounce);
    }

    /// Clear sustained active-ability state for any wearable no longer present in `equipped`,
    /// restoring floor-angle and phase-shift prop collision mask overrides cleanly.
    /// Returns `true` if world time-stop or time-slow was cancelled (callers must unfreeze
    /// props/NPCs and reset world time scale).
    pub fn clear_ability_state_for_unequipped(&mut self, equipped: crate::player::gear::GearMask) -> bool {
        let cancelled_time_control = self.ability_state.clear_for_unequipped(equipped);
        self.active_ability_speed_mult = 1.0;
        if self.ability_state.mag_cling_secs <= 0.0 && self.mag_cling_floor_raised {
            if self.body.is_instance_valid() {
                self.body.set_floor_max_angle(FLOOR_MAX_ANGLE_DEG.to_radians());
            }
            self.mag_cling_floor_raised = false;
        }
        if self.ability_state.phase_shift_secs <= 0.0 {
            self.restore_phase_shift_mask();
        }
        cancelled_time_control
    }

    fn restore_phase_shift_mask(&mut self) {
        if self.phase_shift_mask_dropped {
            if self.body.is_instance_valid() {
                self.body.set_collision_mask(PROP_COLLISION_MASK);
            }
            self.phase_shift_mask_dropped = false;
        }
    }

    fn reset_crouch_capsule(&mut self) {
        if self.is_crouching {
            self.is_crouching = false;
            self.cap_shape.set_height(STANDING_HEIGHT_M);
            if self.col_shape.is_instance_valid() {
                self.col_shape
                    .set_position(Vector3::new(0.0, STANDING_HEIGHT_M * 0.52, 0.0));
            }
        }
    }

    /// Returns `true` when standing (`CharacterBody3D`) and currently grounded on a floor.
    pub fn is_on_floor(&self) -> bool {
        self.ragdoll.is_none() && self.body.is_instance_valid() && self.body.is_on_floor()
    }

    /// Trigger a brief adorable startled `O_O` expression (e.g., on bumper/geyser launch!).
    pub fn trigger_startle(&mut self) {
        self.pending_startle = true;
    }

    /// Play an expressive additive [`FerretStoryAnim`] clip atop the ferret's live rig pose.
    pub fn trigger_story_anim(&mut self, anim: FerretStoryAnim) {
        self.story_anim.trigger(anim);
    }

    /// Immediately stop any active [`FerretStoryAnim`] clip.
    pub fn clear_story_anim(&mut self) {
        self.story_anim.clear();
    }

    /// Toggle duct-interior state so jetpack thrusts emit subtle lint, soot, and crayon puffs.
    pub fn set_in_vent(&mut self, in_vent: bool) {
        self.in_vent = in_vent;
    }

    /// Toggle Beat-6 wide-eyed determined facial override during finale flight.
    pub fn set_beat6_determined(&mut self, active: bool) {
        self.beat6_determined = active;
    }

    /// Returns `true` if the ferret's `NoseSocket` node is valid on the `HeadAttach` bone.
    pub fn has_nose_socket(&self) -> bool {
        self.rig.nose_socket.is_instance_valid()
    }

    /// Access the ferret's snout-tip `NoseSocket` attachment node.
    pub fn nose_socket(&self) -> &Gd<Node3D> {
        &self.rig.nose_socket
    }

    /// Currently active additive [`FerretStoryAnim`], if any.
    pub fn active_story_anim(&self) -> Option<FerretStoryAnim> {
        self.story_anim.active()
    }

    pub fn pos(&self) -> Vector3 {
        if let Some(r) = &self.ragdoll {
            if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
                let p = r.pelvis.get_global_position();
                if is_finite_vec3(p) {
                    return p;
                }
            }
        } else if self.body.is_instance_valid() && self.body.is_inside_tree() {
            let p = self.body.get_global_position();
            if is_finite_vec3(p) {
                return p;
            }
        }
        if let Some(idx) = sample_recall_ring_index(self.recall_head, self.recall_len, RECALL_HISTORY_CAP, 1) {
            let fallback = self.recall_history[idx];
            if is_finite_vec3(fallback) {
                return fallback;
            }
        }
        Vector3::ZERO
    }

    /// Render-interpolated world position for camera, HUD, and visual systems in `process()`.
    pub fn visual_pos(&mut self) -> Vector3 {
        if let Some(r) = &mut self.ragdoll {
            if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
                let p = r.pelvis.get_global_transform_interpolated().origin;
                if is_finite_vec3(p) {
                    return p;
                }
            }
        } else if self.body.is_instance_valid() && self.body.is_inside_tree() {
            let p = self.body.get_global_transform_interpolated().origin;
            if is_finite_vec3(p) {
                return p;
            }
        }
        self.pos()
    }

    fn sync_rig_to_body_transform(&mut self, xf: Transform3D, scale: f32) {
        if !self.rig.root.is_instance_valid() || !is_finite_vec3(xf.origin) {
            return;
        }
        let safe_scale = if scale.is_finite() {
            scale.clamp(0.35, 3.2)
        } else {
            1.0
        };
        let ortho = safe_orthonormalized(xf.basis);
        let basis = if (safe_scale - 1.0).abs() > 1.0e-4 {
            ortho.scaled(Vector3::splat(safe_scale))
        } else {
            ortho
        };
        self.rig
            .root
            .set_global_transform(Transform3D::new(basis, xf.origin));
        self.last_visual_scale = safe_scale;
    }

    /// Upward raycast checking whether static overhead geometry (low vent/ceiling) prevents
    /// expanding from the crouch capsule back to standing height.
    fn is_headroom_blocked(&mut self, pos: Vector3) -> bool {
        if !is_finite_vec3(pos)
            || !self.body.is_instance_valid()
            || !self.body.is_inside_tree()
        {
            return false;
        }
        let Some(mut space) = self
            .body
            .get_world_3d()
            .and_then(|w| w.get_direct_space_state())
        else {
            return false;
        };
        let from = pos + Vector3::new(0.0, CROUCH_HEADROOM_RAY_START_Y_M, 0.0);
        let to = pos + Vector3::new(0.0, STANDING_HEIGHT_M + CROUCH_HEADROOM_MARGIN_M, 0.0);
        self.headroom_ray_query.set_from(from);
        self.headroom_ray_query.set_to(to);
        let hit = space.intersect_ray(&self.headroom_ray_query);
        if hit.is_empty() {
            return false;
        }
        hit.get("normal")
            .and_then(|n| n.try_to::<Vector3>().ok())
            .is_some_and(|n| is_finite_vec3(n) && n.y < CROUCH_CEILING_MAX_NORMAL_Y)
    }

    /// Sync the uninterpolated `FerretRig` and blended skeleton pose to Godot's render fraction.
    pub fn update_visual_interpolation(&mut self, interp_frac: f32) {
        let alpha = if interp_frac.is_finite() {
            interp_frac.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if let Some(r) = &mut self.ragdoll {
            if r.pelvis.is_instance_valid()
                && r.pelvis.is_inside_tree()
                && r.chest.is_instance_valid()
                && r.chest.is_inside_tree()
                && r.head.is_instance_valid()
                && r.head.is_inside_tree()
                && r.tail1.is_instance_valid()
                && r.tail1.is_inside_tree()
                && r.tail2.is_instance_valid()
                && r.tail2.is_inside_tree()
            {
                let pel_xf = r.pelvis.get_global_transform_interpolated();
                let speed = r.pelvis.get_linear_velocity().length();
                let anim_t = self.prev_anim_time + (self.anim_time - self.prev_anim_time) * alpha;
                self.rig.apply_ragdoll_transforms(
                    pel_xf,
                    r.chest.get_global_transform_interpolated(),
                    r.head.get_global_transform_interpolated(),
                    r.tail1.get_global_transform_interpolated(),
                    r.tail2.get_global_transform_interpolated(),
                    speed,
                    anim_t,
                    self.beat6_determined,
                );
                self.last_visual_scale = 1.0;
            }
            return;
        }
        if !self.body.is_instance_valid() || !self.body.is_inside_tree() {
            return;
        }
        let body_xf = self.body.get_global_transform_interpolated();
        let visual_scale = if self.mounted_vehicle_idx.is_some() {
            1.0
        } else {
            self.ability_state.ferret_visual_scale().clamp(0.35, 3.2)
        };
        self.sync_rig_to_body_transform(body_xf, visual_scale);
        if self.has_prev_pose {
            let mut blended = self.prev_pose.clone();
            blended.blend_toward(&self.curr_pose, alpha);
            self.rig.apply_pose(&blended);
        } else {
            self.rig.apply_pose(&self.curr_pose);
        }
    }

    /// Current live linear velocity of the ferret (active ragdoll pelvis if flopped, else body velocity).
    pub fn live_velocity(&self) -> Vector3 {
        if let Some(r) = &self.ragdoll {
            if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
                let v = r.pelvis.get_linear_velocity();
                if is_finite_vec3(v) {
                    return v;
                }
            }
            return Vector3::ZERO;
        }
        if is_finite_vec3(self.velocity) {
            self.velocity
        } else {
            Vector3::ZERO
        }
    }

    pub fn forward(&self) -> Vector3 {
        let safe_yaw = if self.yaw.is_finite() { self.yaw } else { 0.0 };
        Vector3::new(safe_yaw.sin(), 0.0, safe_yaw.cos())
    }

    /// Stable `Rid::to_u64()` identifier of the currently grabbed prop, if any.
    pub fn grabbed_prop_rid_id(&self) -> Option<u64> {
        self.grabbed_prop_rid.map(Rid::to_u64)
    }

    /// Record a grabbed prop handle (`idx` + stable `Rid`) while releasing any grabbed NPC.
    pub fn grab_prop(&mut self, idx: usize, rid: Option<Rid>) {
        self.detach_grabbed_npc();
        self.grabbed_prop_idx = Some(idx);
        self.grabbed_prop_rid = rid;
    }

    /// Clear any currently held prop handle.
    pub fn clear_grabbed_prop(&mut self) {
        self.grabbed_prop_idx = None;
        self.grabbed_prop_rid = None;
    }

    pub fn is_ragdolled(&self) -> bool {
        self.ragdoll.is_some()
    }

    /// Record the ferret's current world position into the zero-alloc 60 Hz recall ring buffer.
    fn record_recall_pos(&mut self, pos: Vector3) {
        if !pos.is_finite() {
            return;
        }
        self.recall_history[self.recall_head] = pos;
        self.recall_head = (self.recall_head + 1) % RECALL_HISTORY_CAP;
        if self.recall_len < RECALL_HISTORY_CAP {
            self.recall_len += 1;
        }
    }

    /// Return the recorded world position from ~3.5 seconds ago (`RecallLoopThruster`),
    /// falling back safely to the ferret's live position if no valid history exists.
    pub fn recall_position_3_5s_ago(&self) -> Vector3 {
        if let Some(idx) = sample_recall_ring_index(
            self.recall_head,
            self.recall_len,
            RECALL_HISTORY_CAP,
            RECALL_LOOKBACK_TICKS,
        ) {
            let sample = self.recall_history[idx];
            if sample.is_finite() {
                return sample;
            }
        }
        self.pos()
    }

    /// Returns the number of currently active pooled particle instances.
    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    /// Latch an articulated NPC ragdoll to the ferret's jaws, registering Jolt collision exceptions
    /// so `FerretPlayer` never blocks or body-kicks the dragged person.
    pub fn attach_grabbed_npc(
        &mut self,
        id: u64,
        label: &'static str,
        is_chicken: bool,
        bodies: Vec<Gd<RigidBody3D>>,
    ) {
        self.detach_grabbed_npc();
        self.grabbed_prop_idx = None;
        self.grabbed_prop_rid = None;
        self.grabbed_npc_id = Some(id);
        self.grabbed_npc_label = Some(label);
        self.grabbed_npc_is_chicken = is_chicken;
        let body_valid = self.body.is_instance_valid();
        for rb in bodies {
            if !rb.is_instance_valid() {
                continue;
            }
            if body_valid {
                let node: Gd<Node> = rb.clone().upcast();
                self.body.add_collision_exception_with(&node);
            }
            self.grabbed_npc_rids.push(rb.get_rid());
            self.grabbed_npc_bodies.push(rb);
        }
    }

    /// Release any latched NPC from the ferret's jaws and clean up Jolt collision exceptions.
    pub fn detach_grabbed_npc(&mut self) -> Option<u64> {
        let body_valid = self.body.is_instance_valid();
        for rb in self.grabbed_npc_bodies.drain(..) {
            if body_valid && rb.is_instance_valid() {
                let node: Gd<Node> = rb.upcast();
                self.body.remove_collision_exception_with(&node);
            }
        }
        self.grabbed_npc_rids.clear();
        self.grabbed_npc_label = None;
        self.grabbed_npc_is_chicken = false;
        self.grabbed_npc_id.take()
    }

    /// Live world-space snout anchor for biting and dragging an articulated NPC ragdoll.
    pub fn bite_drag_anchor(&self) -> Vector3 {
        let fpos = self.pos();
        let fwd = self.forward();
        let socket_pos = if !self.is_ragdolled()
            && self.rig.mouth_socket.is_instance_valid()
            && self.rig.mouth_socket.is_inside_tree()
        {
            let p = self.rig.mouth_socket.get_global_position();
            Some([p.x, p.y, p.z])
        } else {
            None
        };
        to_vec3(compute_mouth_drag_anchor(
            [fpos.x, fpos.y, fpos.z],
            [fwd.x, fwd.y, fwd.z],
            socket_pos,
        ))
    }

    /// Bind or clear the mounted vehicle index, keeping the ferret capsule disabled while mounted
    /// or ragdolled and restoring upright local transforms on dismount.
    pub fn set_mounted_vehicle(&mut self, vehicle_idx: Option<usize>) {
        self.mounted_vehicle_idx = vehicle_idx;
        self.has_prev_pose = false;
        if self.col_shape.is_instance_valid() {
            self.col_shape
                .set_disabled(vehicle_idx.is_some() || self.ragdoll.is_some());
        }
        if vehicle_idx.is_none() {
            let safe_yaw = wrap_angle_rad(self.yaw);
            self.yaw = safe_yaw;
            if self.body.is_instance_valid() {
                self.body.set_rotation(Vector3::new(0.0, safe_yaw, 0.0));
                if self.body.is_inside_tree() {
                    let _ = self.body.get_global_transform_interpolated();
                    self.body.reset_physics_interpolation();
                    let xf = self.body.get_global_transform();
                    self.sync_rig_to_body_transform(xf, 1.0);
                }
            }
        }
    }

    /// Apply the mounted vehicle's full 3D transform and step the specialized rider IK pose once
    /// per physics tick.
    pub fn apply_mounted_frame(
        &mut self,
        dt: f32,
        world_pos: Vector3,
        world_euler_yxz: Vector3,
        rider_vel: Vector3,
        mount_input: FerretMountPoseInput,
    ) {
        let safe_dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
        let safe_euler = if is_finite_vec3(world_euler_yxz) {
            world_euler_yxz
        } else {
            Vector3::new(0.0, wrap_angle_rad(self.yaw), 0.0)
        };
        let safe_vel = if is_finite_vec3(rider_vel) {
            rider_vel
        } else {
            Vector3::ZERO
        };
        if is_finite_vec3(world_pos)
            && self.body.is_instance_valid()
            && self.body.is_inside_tree()
        {
            let basis = Basis::from_euler(godot::builtin::EulerOrder::YXZ, safe_euler);
            self.body
                .set_global_transform(Transform3D::new(basis, world_pos));
            if !self.has_prev_pose {
                let _ = self.body.get_global_transform_interpolated();
                self.body.reset_physics_interpolation();
            }
        }
        self.yaw = wrap_angle_rad(safe_euler.y);
        self.velocity = safe_vel;

        self.story_anim.step(safe_dt);
        let mut pose = self.animator.step_with_story(
            safe_dt,
            FerretAnimInput {
                horiz_speed_mps: safe_vel.length(),
                on_floor: !mount_input.in_air,
                is_mounted: true,
                dook_timer_secs: self.dook_timer,
                mount: mount_input,
                ..Default::default()
            },
            &self.story_anim,
        );
        if self.beat6_determined {
            rig::apply_beat6_determined_face(&mut pose.face, self.anim_time);
            pose.set_euler(FerretBone::Jaw, [pose.face.jaw_open * 0.58, 0.0, 0.0]);
        }
        if self.has_prev_pose {
            self.prev_pose = self.curr_pose.clone();
        } else {
            self.prev_pose = pose.clone();
            self.has_prev_pose = true;
        }
        self.curr_pose = pose;
        self.rig.apply_pose(&self.curr_pose);
        self.rig.set_fur_fx(self.fur_wetness, 0.0);
        if self.body.is_instance_valid() && self.body.is_inside_tree() {
            let xf = self.body.get_global_transform();
            self.sync_rig_to_body_transform(xf, 1.0);
        }
    }

    pub fn teleport(&mut self, pos: Vector3, yaw: f32) {
        if !is_finite_vec3(pos) {
            return;
        }
        let safe_yaw = wrap_angle_rad(yaw);
        self.recover_from_ragdoll();
        self.mounted_vehicle_idx = None;
        if self.col_shape.is_instance_valid() {
            self.col_shape
                .set_disabled(self.mounted_vehicle_idx.is_some() || self.ragdoll.is_some());
        }
        self.grabbed_prop_idx = None;
        self.grabbed_prop_rid = None;
        self.detach_grabbed_npc();
        self.reset_crouch_capsule();
        self.jump_state.reset();
        self.slide_state.reset();
        self.ability_state.clear_active_fields();
        self.active_ability_speed_mult = 1.0;
        self.deferred_prop_pushes.clear();
        self.restore_phase_shift_mask();
        self.coyote_timer = 0.0;
        self.air_flipped = false;
        self.prev_crouch_held = false;
        self.in_water = false;
        self.is_underwater = false;
        self.water_depth_m = 0.0;
        self.water_surface_y_m = 0.0;
        self.water_body_kind = WaterBodyKind::None;
        self.fur_wetness = 0.0;
        self.shake_droplet_timer = 0.0;
        self.rig.set_fur_fx(0.0, 0.0);
        self.was_in_water = false;
        self.swim_stroke_timer = 0.0;
        self.bubble_timer = 0.0;
        if self.body.is_instance_valid() {
            if self.body.is_inside_tree() {
                self.body.set_global_position(pos);
            } else {
                self.body.set_position(pos);
            }
            self.body.set_rotation(Vector3::new(0.0, safe_yaw, 0.0));
            self.body.set_velocity(Vector3::ZERO);
            if self.mag_cling_floor_raised {
                self.body.set_floor_max_angle(FLOOR_MAX_ANGLE_DEG.to_radians());
                self.mag_cling_floor_raised = false;
            }
        }
        self.has_prev_pose = false;
        if self.body.is_instance_valid() && self.body.is_inside_tree() {
            let _ = self.body.get_global_transform_interpolated();
            self.body.reset_physics_interpolation();
            let xf = self.body.get_global_transform();
            self.sync_rig_to_body_transform(xf, 1.0);
        }
        self.recall_history[0] = pos;
        self.recall_head = 1 % RECALL_HISTORY_CAP;
        self.recall_len = 1;
        self.roomba_bounce_count = 0;
        self.roomba_ricochet_cooldown_secs = 0.0;
        self.hamster_rebound_cooldown_secs = 0.0;
        self.velocity = Vector3::ZERO;
        self.yaw = safe_yaw;
    }

    /// Emit particles into the fixed-capacity `MultiMesh` pool without allocating nodes or materials.
    pub fn spawn_burst(&mut self, pos: Vector3, count: usize, color: Color, speed: f32, size: f32) {
        if !is_finite_vec3(pos) || count == 0 || !self.particle_mm.is_instance_valid() {
            return;
        }
        let safe_speed = if speed.is_finite() { speed.max(0.0) } else { 0.0 };
        let safe_size = if size.is_finite() { size.max(0.01) } else { 0.10 };
        let diameter = (safe_size * 2.0).max(0.02);
        let denom = count.max(1) as f32;
        for i in 0..count {
            if self.particles.len() >= PARTICLE_POOL_CAP {
                break;
            }
            let ang = (i as f32 / denom) * std::f32::consts::TAU + self.anim_time;
            let vel = Vector3::new(
                ang.cos() * safe_speed,
                safe_speed * (0.65 + (i % 3) as f32 * 0.25),
                ang.sin() * safe_speed,
            );
            let idx = self.particles.len() as i32;
            self.particles.push(ParticleSlot {
                pos,
                vel,
                color,
                diameter,
                life: PARTICLE_LIFETIME_SECS,
                max_life: PARTICLE_LIFETIME_SECS,
                gravity_scale: 1.0,
                wobble_phase: 0.0,
                surface_y_cap: None,
            });
            let xf = Transform3D::new(particle_streak_basis(vel, diameter, false), pos);
            self.particle_mm.set_instance_transform(idx, xf);
            self.particle_mm.set_instance_color(idx, color);
        }
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    /// Emit a juicy horizontal ring-shaped dust/spark burst expanding radially outward and upward
    /// (ideal for jumps, slams, air-flips, and hard landings).
    pub fn spawn_ring_burst(
        &mut self,
        center: Vector3,
        radius_m: f32,
        count: usize,
        color: Color,
        upward_speed: f32,
        size: f32,
    ) {
        if !is_finite_vec3(center) || count == 0 || !self.particle_mm.is_instance_valid() {
            return;
        }
        let safe_radius = if radius_m.is_finite() {
            radius_m.clamp(0.0, 12.0)
        } else {
            0.35
        };
        let safe_upward = if upward_speed.is_finite() {
            upward_speed.clamp(0.4, 24.0)
        } else {
            3.0
        };
        let safe_size = if size.is_finite() { size.max(0.01) } else { 0.12 };
        let diameter = (safe_size * 2.0).max(0.02);
        let phase_rad = self.anim_time * 0.65;
        for i in 0..count {
            if self.particles.len() >= PARTICLE_POOL_CAP {
                break;
            }
            let (offset, vel_arr) =
                compute_ring_burst_sample(i, count, safe_radius, safe_upward, phase_rad);
            let spawn_pos = center + to_vec3(offset);
            let vel = to_vec3(vel_arr);
            let idx = self.particles.len() as i32;
            self.particles.push(ParticleSlot {
                pos: spawn_pos,
                vel,
                color,
                diameter,
                life: PARTICLE_LIFETIME_SECS,
                max_life: PARTICLE_LIFETIME_SECS,
                gravity_scale: 1.0,
                wobble_phase: 0.0,
                surface_y_cap: None,
            });
            let xf = Transform3D::new(particle_streak_basis(vel, diameter, false), spawn_pos);
            self.particle_mm.set_instance_transform(idx, xf);
            self.particle_mm.set_instance_color(idx, color);
        }
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    /// Emit buoyant aqua-white air bubbles that rise with gentle horizontal wobble and pop at `surface_y`.
    pub fn spawn_bubbles(
        &mut self,
        pos: Vector3,
        count: usize,
        rise_speed: f32,
        size: f32,
        surface_y: f32,
    ) {
        if !is_finite_vec3(pos)
            || count == 0
            || !surface_y.is_finite()
            || pos.y >= surface_y
            || !self.particle_mm.is_instance_valid()
        {
            return;
        }
        let safe_rise = if rise_speed.is_finite() {
            rise_speed.max(0.4)
        } else {
            1.6
        };
        let safe_size = if size.is_finite() { size.max(0.01) } else { 0.08 };
        let diameter = (safe_size * 2.0).max(0.02);
        let denom = count.max(1) as f32;
        let color = Color::from_rgba(0.84, 0.97, 1.0, 0.88);
        for i in 0..count {
            if self.particles.len() >= PARTICLE_POOL_CAP {
                break;
            }
            let ang = (i as f32 / denom) * std::f32::consts::TAU + self.anim_time * 1.7;
            let spread = 0.25 + (i % 3) as f32 * 0.20;
            let vel = Vector3::new(
                ang.cos() * spread,
                safe_rise * (0.78 + (i % 4) as f32 * 0.14),
                ang.sin() * spread,
            );
            let spawn_pos = pos + Vector3::new(ang.cos() * 0.14, (i % 2) as f32 * 0.08, ang.sin() * 0.14);
            let idx = self.particles.len() as i32;
            self.particles.push(ParticleSlot {
                pos: spawn_pos,
                vel,
                color,
                diameter,
                life: BUBBLE_LIFETIME_SECS,
                max_life: BUBBLE_LIFETIME_SECS,
                gravity_scale: BUBBLE_GRAVITY_SCALE,
                wobble_phase: ang,
                surface_y_cap: Some(surface_y),
            });
            let xf = Transform3D::new(Basis::from_scale(Vector3::splat(diameter)), spawn_pos);
            self.particle_mm.set_instance_transform(idx, xf);
            self.particle_mm.set_instance_color(idx, color);
        }
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    /// Enter live 5-body Jolt physics ragdoll, driving the canonical sculpted `FerretRig` directly.
    ///
    /// Canonically clears any grabbed prop/NPC, resets crouch capsule height, restores phase-shift
    /// prop collision mask, and unmounts any ridden vehicle — returning `Some(vehicle_idx)` when
    /// dismounting so callers (`app.rs`) can clear vehicle rider tracking state.
    pub fn enter_ragdoll(&mut self, kick_vel: Vector3) -> Option<usize> {
        if self.ragdoll.is_some()
            || self.ragdoll_cooldown > 0.0
            || !self.body.is_instance_valid()
            || !self.body.is_inside_tree()
            || !self.parent_ref.is_instance_valid()
            || !self.parent_ref.is_inside_tree()
        {
            return None;
        }
        let body_pos = self.body.get_global_position();
        if !is_finite_vec3(body_pos) {
            return None;
        }
        let unmounted_vehicle_idx = self.mounted_vehicle_idx.take();
        let origin = body_pos + Vector3::new(0.0, 0.42, 0.0);
        let safe_kick = if is_finite_vec3(kick_vel) {
            kick_vel
        } else {
            Vector3::ZERO
        };
        let safe_vel = if is_finite_vec3(self.velocity) {
            self.velocity
        } else {
            Vector3::ZERO
        };
        let raw_base = safe_vel + safe_kick;
        let base_vel = to_vec3(clamp_ragdoll_linear_vel([raw_base.x, raw_base.y, raw_base.z]));
        self.slide_state.reset();
        self.reset_crouch_capsule();
        self.restore_phase_shift_mask();
        self.has_prev_pose = false;
        self.prev_anim_time = self.anim_time;
        self.grabbed_prop_idx = None;
        self.grabbed_prop_rid = None;
        self.detach_grabbed_npc();
        if self.col_shape.is_instance_valid() {
            self.col_shape.set_disabled(true);
        }
        if (1.0 - self.last_visual_scale).abs() > 1.0e-4 && self.rig.root.is_instance_valid() {
            self.rig.root.set_scale(Vector3::ONE);
            self.last_visual_scale = 1.0;
        }

        let mut root = Node3D::new_alloc();
        root.set_name("FerretRagdoll");
        self.parent_ref.add_child(&root);

        let safe_yaw = wrap_angle_rad(self.yaw);
        self.yaw = safe_yaw;
        let body_basis =
            Basis::from_euler(godot::builtin::EulerOrder::YXZ, Vector3::new(0.0, safe_yaw, 0.0));
        self.ragdoll_phys_mat.set_bounce(compute_bouncy_ragdoll_bounce(
            RAGDOLL_BOUNCE,
            self.gear.has_bouncy_ragdoll(),
        ));
        let phys_mat = &self.ragdoll_phys_mat;
        let make_part = |parent: &mut Gd<Node3D>,
                         name: &str,
                         pos: Vector3,
                         mass: f32,
                         shape: &Gd<Shape3D>|
         -> Gd<RigidBody3D> {
            let mut rb = RigidBody3D::new_alloc();
            rb.set_name(name);
            rb.set_mass(mass);
            rb.set_physics_material_override(phys_mat);
            rb.set_linear_damp(RAGDOLL_LINEAR_DAMP);
            rb.set_angular_damp(RAGDOLL_ANGULAR_DAMP);
            rb.set_collision_mask(PROP_COLLISION_MASK);
            rb.set_use_continuous_collision_detection(true);
            rb.set_transform(Transform3D::new(body_basis, pos));
            let mut cs = CollisionShape3D::new_alloc();
            cs.set_shape(shape);
            rb.add_child(&cs);
            parent.add_child(&rb);
            let _ = rb.get_global_transform_interpolated();
            rb.reset_physics_interpolation();
            rb
        };

        let fwd = self.forward();
        let part_pos = |idx: usize| -> Vector3 {
            let [fwd_off, up_off] = RAGDOLL_PART_OFFSETS_FWD_UP_M[idx];
            origin + fwd * fwd_off + Vector3::new(0.0, up_off, 0.0)
        };
        let mut pelvis = make_part(&mut root, "Pelvis", part_pos(0), 1.4, &self.ragdoll_shapes[0]);
        let mut chest = make_part(&mut root, "Chest", part_pos(1), 1.2, &self.ragdoll_shapes[1]);
        let mut head = make_part(&mut root, "Head", part_pos(2), 0.8, &self.ragdoll_shapes[2]);
        let mut tail1 = make_part(&mut root, "Tail1", part_pos(3), 0.35, &self.ragdoll_shapes[3]);
        let mut tail2 = make_part(&mut root, "Tail2", part_pos(4), 0.25, &self.ragdoll_shapes[4]);

        // Disable all intra-ragdoll self-collisions (matching `ragdoll_npc.rs`) so non-adjacent
        // body spheres never trigger Jolt depenetration spikes during tight flips or bounces.
        {
            let bodies = [&mut pelvis, &mut chest, &mut head, &mut tail1, &mut tail2];
            for i in 0..bodies.len() {
                for j in (i + 1)..bodies.len() {
                    let other: Gd<Node> = bodies[j].clone().upcast();
                    bodies[i].add_collision_exception_with(&other);
                }
            }
        }

        let wire_joint = |parent: &mut Gd<Node3D>,
                          a: &Gd<RigidBody3D>,
                          b: &Gd<RigidBody3D>,
                          anchor: Vector3| {
            let mut j = Generic6DofJoint3D::new_alloc();
            j.set_position(anchor);
            parent.add_child(&j);
            if a.is_inside_tree() && b.is_inside_tree() {
                j.set_node_a(&a.get_path());
                j.set_node_b(&b.get_path());
            }
            j.set_param_x(JointParam::ANGULAR_LOWER_LIMIT, -0.80);
            j.set_param_x(JointParam::ANGULAR_UPPER_LIMIT, 0.80);
            j.set_param_y(JointParam::ANGULAR_LOWER_LIMIT, -0.80);
            j.set_param_y(JointParam::ANGULAR_UPPER_LIMIT, 0.80);
            j.set_param_z(JointParam::ANGULAR_LOWER_LIMIT, -0.60);
            j.set_param_z(JointParam::ANGULAR_UPPER_LIMIT, 0.60);
        };

        wire_joint(&mut root, &pelvis, &chest, (part_pos(0) + part_pos(1)) * 0.5);
        wire_joint(&mut root, &chest, &head, (part_pos(1) + part_pos(2)) * 0.5);
        wire_joint(&mut root, &pelvis, &tail1, (part_pos(0) + part_pos(3)) * 0.5);
        wire_joint(&mut root, &tail1, &tail2, (part_pos(3) + part_pos(4)) * 0.5);

        let chest_vel = to_vec3(clamp_ragdoll_linear_vel([base_vel.x, base_vel.y + 2.0, base_vel.z]));
        let head_vel = to_vec3(clamp_ragdoll_linear_vel([base_vel.x, base_vel.y + 2.8, base_vel.z]));
        let init_ang = to_vec3(clamp_ragdoll_angular_vel([4.2, 2.2, -4.6]));
        pelvis.set_linear_velocity(base_vel);
        chest.set_linear_velocity(chest_vel);
        head.set_linear_velocity(head_vel);
        tail1.set_linear_velocity(base_vel);
        tail2.set_linear_velocity(base_vel);
        pelvis.set_angular_velocity(init_ang);

        self.ragdoll = Some(RagdollFerret {
            root,
            pelvis,
            chest,
            head,
            tail1,
            tail2,
        });
        unmounted_vehicle_idx
    }

    /// Launch all 5 bodies of an active ferret ragdoll safely with clamped velocity and spin.
    pub fn apply_ragdoll_launch(&mut self, vel: Vector3) {
        let Some(r) = &mut self.ragdoll else {
            return;
        };
        let safe_vel = to_vec3(clamp_ragdoll_linear_vel([vel.x, vel.y, vel.z]));
        let chest_vel =
            to_vec3(clamp_ragdoll_linear_vel([safe_vel.x, safe_vel.y + 1.0, safe_vel.z]));
        let head_vel =
            to_vec3(clamp_ragdoll_linear_vel([safe_vel.x, safe_vel.y + 1.5, safe_vel.z]));
        let spin = to_vec3(clamp_ragdoll_angular_vel([safe_vel.z * 0.25, 2.4, -safe_vel.x * 0.25]));
        if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
            r.pelvis.set_linear_velocity(safe_vel);
            r.pelvis.set_angular_velocity(spin);
        }
        if r.chest.is_instance_valid() && r.chest.is_inside_tree() {
            r.chest.set_linear_velocity(chest_vel);
        }
        if r.head.is_instance_valid() && r.head.is_inside_tree() {
            r.head.set_linear_velocity(head_vel);
        }
        if r.tail1.is_instance_valid() && r.tail1.is_inside_tree() {
            r.tail1.set_linear_velocity(safe_vel);
        }
        if r.tail2.is_instance_valid() && r.tail2.is_inside_tree() {
            r.tail2.set_linear_velocity(safe_vel);
        }
    }

    /// Current linear speed of the active ragdoll pelvis in `m/s`, or `0.0` when standing.
    pub fn ragdoll_speed_mps(&self) -> f32 {
        let Some(r) = &self.ragdoll else {
            return 0.0;
        };
        if !r.pelvis.is_instance_valid() || !r.pelvis.is_inside_tree() {
            return 0.0;
        }
        let spd = r.pelvis.get_linear_velocity().length();
        if spd.is_finite() { spd } else { 0.0 }
    }

    /// Launch the ferret from a trampoline, geyser, or bumper — works both standing and ragdolled.
    /// Resets air-flip availability, refills jetpack fuel (`+0.40`), and triggers startle expression.
    pub fn on_gag_launch(&mut self, vel: Vector3) {
        let safe_vel = to_vec3(clamp_ragdoll_linear_vel([vel.x, vel.y, vel.z]));
        self.jump_state.on_gag_launch();
        self.air_flipped = false;
        self.coyote_timer = 0.0;
        self.jetpack_fuel = (self.jetpack_fuel + GAG_JETPACK_REFILL).min(1.0);
        self.trigger_startle();
        if self.ragdoll.is_some() {
            self.apply_ragdoll_launch(safe_vel);
        } else {
            let clamped = clamp_finite_vec3(safe_vel, ABILITY_MAX_FERRET_SPEED_MPS);
            self.velocity = clamped;
            if self.body.is_instance_valid() {
                self.body.set_velocity(clamped);
            }
        }
    }

    /// Recover cleanly from ragdoll with a springy pop-up preserving a fraction of pelvis momentum.
    pub fn recover_from_ragdoll(&mut self) {
        if let Some(mut r) = self.ragdoll.take() {
            let p_vel = if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
                let v = r.pelvis.get_linear_velocity();
                if is_finite_vec3(v) { v } else { Vector3::ZERO }
            } else {
                Vector3::ZERO
            };
            let rec_vel = clamp_finite_vec3(
                to_vec3(compute_recovery_velocity([p_vel.x, p_vel.y, p_vel.z])),
                ABILITY_MAX_FERRET_SPEED_MPS,
            );
            let raw_recover_pos = if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
                r.pelvis.get_global_position() + Vector3::new(0.0, RAGDOLL_RECOVERY_OFFSET_Y_M, 0.0)
            } else {
                self.pos() + Vector3::new(0.0, RAGDOLL_RECOVERY_OFFSET_Y_M, 0.0)
            };
            let recover_pos = if is_finite_vec3(raw_recover_pos) {
                raw_recover_pos
            } else {
                self.pos()
            };
            if r.root.is_instance_valid() {
                r.root.queue_free();
            }
            if self.col_shape.is_instance_valid() {
                self.col_shape
                    .set_disabled(self.mounted_vehicle_idx.is_some() || self.ragdoll.is_some());
            }
            let safe_yaw = wrap_angle_rad(self.yaw);
            self.yaw = safe_yaw;
            if self.body.is_instance_valid() {
                if self.body.is_inside_tree() && is_finite_vec3(recover_pos) {
                    self.body.set_global_position(recover_pos);
                }
                self.body.set_rotation(Vector3::new(0.0, safe_yaw, 0.0));
                self.body.set_velocity(rec_vel);
            }
            self.has_prev_pose = false;
            if self.body.is_instance_valid() && self.body.is_inside_tree() {
                let _ = self.body.get_global_transform_interpolated();
                self.body.reset_physics_interpolation();
                let xf = self.body.get_global_transform();
                self.sync_rig_to_body_transform(xf, 1.0);
            }
            self.velocity = rec_vel;
            self.jump_state.reset();
            self.coyote_timer = 0.0;
            self.air_flipped = false;
            self.ragdoll_cooldown = RAGDOLL_RECOVERY_COOLDOWN_SECS;
        }
    }

    pub fn update_particles(&mut self, dt: f32) {
        if self.particles.is_empty()
            || !dt.is_finite()
            || dt <= 0.0
            || !self.particle_mm.is_instance_valid()
        {
            return;
        }
        let dt = dt.min(0.1);
        let mut i = 0;
        while i < self.particles.len() {
            self.particles[i].life -= dt;
            if self.particles[i].life <= 0.0 {
                self.particles.swap_remove(i);
            } else {
                let p = &mut self.particles[i];
                p.vel.y -= PARTICLE_GRAVITY_MPS2 * p.gravity_scale * dt;
                if p.gravity_scale < 0.0 {
                    p.wobble_phase += BUBBLE_WOBBLE_FREQ_RAD_S * dt;
                    p.pos.x += p.wobble_phase.sin() * BUBBLE_WOBBLE_AMPLITUDE_MPS * dt;
                    p.pos.z += (p.wobble_phase * 0.85).cos() * BUBBLE_WOBBLE_AMPLITUDE_MPS * dt;
                }
                p.pos += p.vel * dt;
                if let Some(cap_y) = p.surface_y_cap
                    && p.pos.y >= cap_y
                {
                    self.particles.swap_remove(i);
                    continue;
                }
                let frac = (p.life / p.max_life).clamp(0.05, 1.0);
                let is_bubble = p.gravity_scale < 0.0;
                let s = if is_bubble {
                    // Air bubbles expand slightly as they rise and remain crisp until popping.
                    p.diameter * (0.82 + (1.0 - frac) * 0.42)
                } else {
                    p.diameter * frac
                };
                let xf = Transform3D::new(particle_streak_basis(p.vel, s, is_bubble), p.pos);
                let col = Color::from_rgba(p.color.r, p.color.g, p.color.b, p.color.a * frac);
                self.particle_mm.set_instance_transform(i as i32, xf);
                self.particle_mm.set_instance_color(i as i32, col);
                i += 1;
            }
        }
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    /// Step ferret movement, 3D water/underwater buoyancy, ragdoll flopping, prop pushing, and procedural animation.
    #[allow(clippy::too_many_arguments)]
    pub fn physics_step(
        &mut self,
        dt: f32,
        move_input_world: Vector3,
        sprint: bool,
        jump_just_pressed: bool,
        jump_held: bool,
        crouch_held: bool,
        water: WaterSurfaceSample,
        cam_forward_3d: Vector3,
    ) -> FerretStepEvents {
        let mut events = FerretStepEvents::default();
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.1)
        } else {
            0.0
        };
        let move_input_world = if is_finite_vec3(move_input_world) {
            move_input_world
        } else {
            Vector3::ZERO
        };
        let cam_forward_3d = if is_finite_vec3(cam_forward_3d) {
            cam_forward_3d
        } else {
            Vector3::FORWARD
        };
        if !self.yaw.is_finite() {
            self.yaw = 0.0;
        }
        if !is_finite_vec3(self.velocity) {
            self.velocity = Vector3::ZERO;
        }
        self.deferred_prop_pushes.clear();
        self.prev_anim_time = self.anim_time;
        self.anim_time += dt;
        self.ragdoll_cooldown = (self.ragdoll_cooldown - dt).max(0.0);
        self.attack_timer = (self.attack_timer - dt).max(0.0);
        self.dook_timer = (self.dook_timer - dt).max(0.0);
        self.story_anim.step(dt);
        self.roomba_ricochet_cooldown_secs = (self.roomba_ricochet_cooldown_secs - dt).max(0.0);
        self.hamster_rebound_cooldown_secs = (self.hamster_rebound_cooldown_secs - dt).max(0.0);
        self.update_particles(dt);

        self.water_surface_y_m = water.surface_y_m;
        self.water_body_kind = water.body_kind;
        let has_duck_floatie = self.gear.is_equipped(GearKind::RubberDuckFloatie);
        let has_flippers = self.gear.is_equipped(GearKind::MoonFlippers);
        let in_water_body = water.body_kind != WaterBodyKind::None;

        let visual_scale = self.ability_state.ferret_visual_scale().clamp(0.35, 3.2);
        let mag_cling_active = self.ability_state.mag_cling_secs > 0.0;
        if mag_cling_active != self.mag_cling_floor_raised && self.body.is_instance_valid() {
            let max_angle_deg = if mag_cling_active {
                MAG_CLING_FLOOR_MAX_ANGLE_DEG
            } else {
                FLOOR_MAX_ANGLE_DEG
            };
            self.body.set_floor_max_angle(max_angle_deg.to_radians());
            self.mag_cling_floor_raised = mag_cling_active;
        }
        let phase_shift_mask_wanted =
            self.ragdoll.is_none() && self.ability_state.phase_shift_secs > 0.0;
        if phase_shift_mask_wanted != self.phase_shift_mask_dropped && self.body.is_instance_valid()
        {
            let mask = if phase_shift_mask_wanted {
                PROP_COLLISION_MASK & !COLLISION_LAYER_PROPS
            } else {
                PROP_COLLISION_MASK
            };
            self.body.set_collision_mask(mask);
            self.phase_shift_mask_dropped = phase_shift_mask_wanted;
        }

        if let Some(r) = &mut self.ragdoll {
            let all_ragdoll_valid = r.pelvis.is_instance_valid()
                && r.pelvis.is_inside_tree()
                && r.chest.is_instance_valid()
                && r.chest.is_inside_tree()
                && r.head.is_instance_valid()
                && r.head.is_inside_tree()
                && r.tail1.is_instance_valid()
                && r.tail1.is_inside_tree()
                && r.tail2.is_instance_valid()
                && r.tail2.is_inside_tree();
            if !all_ragdoll_valid {
                self.recover_from_ragdoll();
                return events;
            }
            if move_input_world.length_squared() > 0.05 {
                let dir = move_input_world.normalized();
                let force = dir * RAGDOLL_STEER_FORCE_N;
                r.chest
                    .apply_central_force(force + Vector3::new(0.0, RAGDOLL_STEER_FLOP_LIFT_N, 0.0));
                r.pelvis.apply_central_force(force * 0.65);
                r.pelvis.apply_torque(Vector3::new(
                    force.z * RAGDOLL_STEER_TORQUE_NM,
                    RAGDOLL_STEER_YAW_TORQUE_NM,
                    -force.x * RAGDOLL_STEER_TORQUE_NM,
                ));
            }
            let mut any_submerged = false;
            let mut splash_pos: Option<Vector3> = None;
            let pelvis_pos = r.pelvis.get_global_position();
            let pelvis_vy = r.pelvis.get_linear_velocity().y;
            if in_water_body {
                for rb in [&mut r.pelvis, &mut r.chest, &mut r.head, &mut r.tail1, &mut r.tail2] {
                    let bp = rb.get_global_position();
                    let lv = rb.get_linear_velocity();
                    if let Some(next_v) = compute_ragdoll_water_buoyancy_vel(
                        bp.y,
                        [lv.x, lv.y, lv.z],
                        water.surface_y_m,
                        water.flow_vel_xz_mps,
                        has_duck_floatie,
                        dt,
                    ) {
                        rb.set_linear_velocity(to_vec3(next_v));
                        any_submerged = true;
                    }
                }
                if any_submerged && !self.was_in_water && pelvis_vy <= -WATER_SPLASH_MIN_FALL_SPEED_MPS
                {
                    events.water_splashed = true;
                    splash_pos = Some(Vector3::new(pelvis_pos.x, water.surface_y_m + 0.08, pelvis_pos.z));
                }
            }
            clamp_ragdoll_body_live(&mut r.pelvis);
            clamp_ragdoll_body_live(&mut r.chest);
            clamp_ragdoll_body_live(&mut r.head);
            clamp_ragdoll_body_live(&mut r.tail1);
            clamp_ragdoll_body_live(&mut r.tail2);

            let speed = r.pelvis.get_linear_velocity().length();
            self.rig.apply_ragdoll_transforms(
                r.pelvis.get_global_transform(),
                r.chest.get_global_transform(),
                r.head.get_global_transform(),
                r.tail1.get_global_transform(),
                r.tail2.get_global_transform(),
                speed,
                self.anim_time,
                self.beat6_determined,
            );
            if (1.0 - self.last_visual_scale).abs() > 1.0e-4 && self.rig.root.is_instance_valid() {
                self.rig.root.set_scale(Vector3::ONE);
                self.last_visual_scale = 1.0;
            }
            self.record_recall_pos(pelvis_pos);
            self.in_water = any_submerged;
            self.water_depth_m = if any_submerged {
                (water.surface_y_m - pelvis_pos.y).max(0.0)
            } else {
                0.0
            };
            self.is_underwater = any_submerged && self.water_depth_m > WATER_SUBMERGE_THRESHOLD_M;
            self.fur_wetness = if any_submerged {
                1.0
            } else {
                (self.fur_wetness - dt / FUR_DRY_SECS).max(0.0)
            };
            self.rig.set_fur_fx(self.fur_wetness, 0.0);
            self.was_in_water = any_submerged;
            if let Some(sp) = splash_pos {
                self.spawn_burst(sp, 10, Color::from_rgb(0.84, 0.96, 1.0), 4.2, 0.15);
            }
            self.gear_visuals.animate_active(
                dt,
                self.anim_time,
                self.attack_timer,
                self.ability_state.active_sustained_kind(),
            );
            return events;
        }

        if self.mounted_vehicle_idx.is_some() {
            self.slide_state.reset();
            self.in_water = false;
            self.is_underwater = false;
            self.water_depth_m = 0.0;
            self.was_in_water = false;
            if self.body.is_instance_valid() && self.body.is_inside_tree() {
                let mounted_pos = self.body.get_global_position();
                self.record_recall_pos(mounted_pos);
            }
            return events;
        }

        if !self.body.is_instance_valid() || !self.body.is_inside_tree() {
            return events;
        }

        let pos = self.body.get_global_position();
        if !is_finite_vec3(pos) {
            return events;
        }
        let on_floor = self.body.is_on_floor();
        let floor_normal = if on_floor {
            let n = self.body.get_floor_normal();
            [n.x, n.y, n.z]
        } else {
            [0.0, 1.0, 0.0]
        };

        let roomba_active = self.ability_state.roomba_secs > 0.0;
        let hamster_active = self.ability_state.hamster_ball_secs > 0.0;
        let effective_move_input = if roomba_active && move_input_world.length_squared() <= 0.02 {
            self.forward()
        } else {
            move_input_world
        };

        let water_out = if in_water_body {
            step_water_motion(WaterMotionInput {
                pos_y_m: pos.y,
                vel_mps: [self.velocity.x, self.velocity.y, self.velocity.z],
                move_input_xz: [effective_move_input.x, effective_move_input.z],
                cam_forward_3d: [cam_forward_3d.x, cam_forward_3d.y, cam_forward_3d.z],
                water_surface_y_m: water.surface_y_m,
                seabed_y_m: water.seabed_y_m,
                flow_vel_xz_mps: water.flow_vel_xz_mps,
                was_in_water: self.was_in_water,
                was_underwater: self.is_underwater,
                jump_just_pressed,
                jump_held,
                crouch_held,
                sprint_held: sprint,
                swim_speed_mult: self.gear.swim_mult() * SWIM_SPEED_MULT,
                has_duck_floatie,
                has_flippers,
                dt,
            })
        } else {
            physics::WaterMotionOutput {
                mode: WaterSwimMode::Dry,
                new_vel_mps: [self.velocity.x, self.velocity.y, self.velocity.z],
                submersion_depth_m: 0.0,
                splashed_in: false,
                breached_out: false,
                dived_under: false,
                is_boost_swimming: false,
                swim_pitch_rad: 0.0,
                clamped_min_y_m: None,
            }
        };
        let in_water = water_out.mode != WaterSwimMode::Dry;
        let is_underwater = water_out.mode == WaterSwimMode::Underwater;
        events.water_splashed = water_out.splashed_in;
        events.water_breached = water_out.breached_out;
        events.water_dived = water_out.dived_under;
        let just_exited_water = self.was_in_water && !in_water;
        self.in_water = in_water;
        self.is_underwater = is_underwater;
        self.water_depth_m = water_out.submersion_depth_m;
        self.was_in_water = in_water;

        // Vent crouch squeeze updates cached CapsuleShape3D handle (never shrink while diving
        // underwater, and keep crouching while overhead static ceiling blocks standing headroom).
        let mut wants_crouch_capsule = crouch_held && !is_underwater;
        if self.is_crouching
            && !wants_crouch_capsule
            && !is_underwater
            && self.is_headroom_blocked(pos)
        {
            wants_crouch_capsule = true;
        }
        if self.is_crouching != wants_crouch_capsule {
            self.is_crouching = wants_crouch_capsule;
            let target_h = if self.is_crouching {
                CROUCH_HEIGHT_M
            } else {
                STANDING_HEIGHT_M
            };
            self.cap_shape.set_height(target_h);
            if self.col_shape.is_instance_valid() {
                self.col_shape
                    .set_position(Vector3::new(0.0, target_h * 0.52, 0.0));
            }
        }

        if events.water_splashed {
            self.spawn_burst(
                Vector3::new(pos.x, water.surface_y_m + 0.08, pos.z),
                12,
                Color::from_rgb(0.84, 0.96, 1.0),
                4.4,
                0.16,
            );
        }
        if events.water_breached {
            self.spawn_burst(
                Vector3::new(pos.x, water.surface_y_m + 0.14, pos.z),
                14,
                Color::from_rgb(0.92, 0.99, 1.0),
                5.0,
                0.16,
            );
        }
        if events.water_dived {
            self.spawn_bubbles(
                Vector3::new(pos.x, pos.y + 0.28, pos.z),
                10,
                2.4,
                0.09,
                water.surface_y_m,
            );
        }

        if on_floor {
            self.jetpack_fuel = (self.jetpack_fuel + dt * JETPACK_REFILL_PER_SEC).min(1.0);
        }

        if let Some(slide_vel) = self.slide_state.update(
            dt,
            on_floor,
            in_water,
            crouch_held,
            self.prev_crouch_held,
            [self.velocity.x, self.velocity.z],
        ) {
            self.velocity.x = slide_vel[0];
            self.velocity.z = slide_vel[1];
            self.spawn_burst(
                pos + Vector3::new(0.0, 0.14, 0.0),
                6,
                Color::from_rgb(0.94, 0.90, 0.80),
                2.8,
                0.13,
            );
        }
        self.prev_crouch_held = crouch_held;

        let has_skates = self.gear.is_equipped(GearKind::YellowRollerSkates);
        let base_speed = if self.is_crouching {
            CROUCH_SPEED_MPS
        } else if sprint || roomba_active {
            SPRINT_SPEED_MPS
        } else {
            WALK_SPEED_MPS
        };
        let speed = compute_clamped_target_speed_mps(
            base_speed,
            self.gear.speed_mult(),
            self.active_ability_speed_mult,
            drag_speed_multiplier(
                self.grabbed_npc_id.is_some(),
                self.grabbed_npc_is_chicken,
            ),
        );

        if in_water {
            self.velocity = to_vec3(water_out.new_vel_mps);
            self.jump_state.reset();
            if events.water_breached {
                events.jumped = true;
            }
            let moving_in_water =
                effective_move_input.length_squared() > 0.04 || crouch_held || jump_held;
            if moving_in_water {
                self.swim_stroke_timer -= dt;
                if self.swim_stroke_timer <= 0.0 {
                    events.swim_stroke_pulse = true;
                    self.swim_stroke_timer = if water_out.is_boost_swimming {
                        SWIM_STROKE_BOOST_INTERVAL_SECS
                    } else {
                        SWIM_STROKE_INTERVAL_SECS
                    };
                }
            } else {
                self.swim_stroke_timer = 0.0;
            }
            if is_underwater {
                self.bubble_timer -= dt;
                if self.bubble_timer <= 0.0 {
                    events.bubble_pulse = true;
                    let bcount = if water_out.is_boost_swimming { 4 } else { 2 };
                    let rise = if water_out.is_boost_swimming { 2.2 } else { 1.6 };
                    self.spawn_bubbles(
                        pos + Vector3::new(0.0, 0.34, 0.0),
                        bcount,
                        rise,
                        0.065,
                        water.surface_y_m,
                    );
                    self.bubble_timer = if water_out.is_boost_swimming {
                        UNDERWATER_BUBBLE_BOOST_INTERVAL_SECS
                    } else {
                        UNDERWATER_BUBBLE_INTERVAL_SECS
                    };
                }
            } else {
                self.bubble_timer = 0.0;
            }
        } else {
            self.swim_stroke_timer = 0.0;
            self.bubble_timer = 0.0;
            let next_xz = step_horiz_velocity(HorizStepInput {
                current_xz: [self.velocity.x, self.velocity.z],
                input_xz: [effective_move_input.x, effective_move_input.z],
                target_speed_mps: speed,
                floor_normal,
                on_floor,
                has_skates,
                is_sliding: self.slide_state.active,
                dt,
            });
            self.velocity.x = next_xz[0];
            self.velocity.z = next_xz[1];
        }

        let prev_yaw = self.yaw;
        if effective_move_input.length_squared() > 0.02 {
            let target_yaw = effective_move_input.x.atan2(effective_move_input.z);
            let diff = wrap_angle_rad(target_yaw - self.yaw);
            self.yaw = wrap_angle_rad(self.yaw + diff * (1.0 - (-YAW_TURN_RATE_PER_SEC * dt).exp()));
        }
        let turn_rate_rad_s = wrap_angle_rad(self.yaw - prev_yaw) / dt.max(0.001);

        let mut jetpack_active = false;
        let mut glider_active = false;
        if !in_water {
            self.jump_state.step_timers(dt, on_floor, jump_just_pressed);
            let grav = BASE_GRAVITY_MPS2 * self.gear.gravity_mult();
            self.velocity.y -= grav * dt;

            let fwd = self.forward();
            if let Some(mut outcome) = self.jump_state.try_consume_jump(
                [fwd.x, fwd.z],
                [move_input_world.x, move_input_world.z],
                [self.velocity.x, self.velocity.y, self.velocity.z],
            ) {
                if !outcome.is_air_flip {
                    outcome.new_vel[1] *= self.gear.jump_vel_mult();
                }
                self.velocity = to_vec3(outcome.new_vel);
                if outcome.is_air_flip {
                    events.air_flipped = true;
                    self.spawn_ring_burst(
                        pos + Vector3::new(0.0, 0.22, 0.0),
                        0.36,
                        9,
                        Color::from_rgb(0.98, 0.96, 0.90),
                        2.9,
                        0.12,
                    );
                } else {
                    events.jumped = true;
                    self.spawn_ring_burst(
                        pos + Vector3::new(0.0, 0.08, 0.0),
                        0.28,
                        6,
                        Color::from_rgb(0.92, 0.88, 0.78),
                        2.1,
                        0.10,
                    );
                }
            }

            if jump_held && self.gear.is_equipped(GearKind::SodaJetpack) && self.jetpack_fuel > 0.02
            {
                jetpack_active = true;
                self.jump_state.jump_rise_active = false;
                self.velocity.y = (self.velocity.y + JETPACK_THRUST_MPS2 * dt).min(JETPACK_MAX_UP_VEL_MPS);
                self.jetpack_fuel = (self.jetpack_fuel - dt * JETPACK_BURN_PER_SEC).max(0.0);
                if (self.anim_time * 30.0) as i32 % 3 == 0 {
                    let puff_tick = (self.anim_time * 30.0) as usize;
                    let (exhaust_color, exhaust_size) = if self.in_vent {
                        (vent_exhaust_color(puff_tick), 0.14)
                    } else {
                        (Color::from_rgb(0.95, 0.92, 0.85), 0.12)
                    };
                    self.spawn_burst(
                        pos + Vector3::new(0.0, 0.3, 0.0),
                        1,
                        exhaust_color,
                        2.5,
                        exhaust_size,
                    );
                }
            } else if !on_floor
                && jump_held
                && self.velocity.y < 0.0
                && self.gear.has_glider()
            {
                glider_active = true;
                self.jump_state.jump_rise_active = false;
                let glided = step_glider_velocity(
                    [self.velocity.x, self.velocity.y, self.velocity.z],
                    [fwd.x, fwd.z],
                    dt,
                );
                self.velocity = to_vec3(glided);
                if (self.anim_time * 24.0) as i32 % 4 == 0 {
                    self.spawn_burst(
                        pos + Vector3::new(0.0, 0.36, 0.0),
                        1,
                        Color::from_rgb(0.96, 0.88, 0.70),
                        1.6,
                        0.09,
                    );
                }
            } else {
                self.velocity.y =
                    self.jump_state
                        .apply_variable_jump_cut(dt, self.velocity.y, jump_held);
            }
        }
        self.coyote_timer = self.jump_state.coyote_timer_secs;
        self.air_flipped = self.jump_state.air_flipped;

        let hspeed = (self.velocity.x * self.velocity.x + self.velocity.z * self.velocity.z).sqrt();
        if on_floor
            && (self.slide_state.active || (has_skates && hspeed > 6.4))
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

        let pre_move_vel = clamp_finite_vec3(self.velocity, ABILITY_MAX_FERRET_SPEED_MPS);
        self.velocity = pre_move_vel;
        self.body.set_velocity(self.velocity);
        self.body.move_and_slide();
        self.velocity = clamp_finite_vec3(self.body.get_velocity(), ABILITY_MAX_FERRET_SPEED_MPS);
        self.body.set_velocity(self.velocity);
        // Zero phantom upward slope-climb velocity while grounded so `apply_floor_snap()`
        // keeps the ferret glued over terrain crests without micro-hops.
        if !in_water
            && !events.jumped
            && !events.air_flipped
            && !jetpack_active
            && self.body.is_on_floor()
            && self.velocity.y > 0.0
        {
            self.velocity.y = 0.0;
            self.body.set_velocity(self.velocity);
        }
        if let Some(min_y) = water_out.clamped_min_y_m
            && min_y.is_finite()
        {
            let mut cur_pos = self.body.get_global_position();
            if is_finite_vec3(cur_pos) && cur_pos.y < min_y {
                cur_pos.y = min_y;
                self.body.set_global_position(cur_pos);
                if self.velocity.y < 0.0 {
                    self.velocity.y = 0.0;
                }
            }
        }
        self.body.set_rotation(Vector3::new(0.0, self.yaw, 0.0));

        // Tactile prop pushing: plow through loose `RigidBody3D` props scaled cleanly by canonical `gear.prop_push_mult()`.
        // During Phase-Shift Cyber-Visor ghost-walk, skip prop push resistance for unobstructed pass-through!
        let phase_shift_active = self.ability_state.phase_shift_secs > 0.0;
        let prop_push_mult = self.gear.prop_push_mult();
        let slide_count = self.body.get_slide_collision_count();
        let mut solid_wall_normal_xz: Option<[f32; 2]> = None;
        for i in 0..slide_count {
            let Some(col) = self.body.get_slide_collision(i) else {
                continue;
            };
            let n = col.get_normal();
            let col_rid = col.get_collider_rid();
            if self.grabbed_prop_rid == Some(col_rid)
                || self.grabbed_npc_rids.contains(&col_rid)
            {
                continue;
            }
            let Some(collider) = col.get_collider() else {
                continue;
            };
            let Ok(mut rb) = collider.try_cast::<RigidBody3D>() else {
                if n.y.abs() < WALL_NORMAL_MAX_Y && solid_wall_normal_xz.is_none() {
                    solid_wall_normal_xz = Some([n.x, n.z]);
                }
                continue;
            };
            if phase_shift_active {
                // Ghost-walk smoothly past loose props with zero drag/resistance.
                self.velocity.x = pre_move_vel.x;
                self.velocity.z = pre_move_vel.z;
                continue;
            }
            let prop_mass = rb.get_mass();
            let (raw_lin, raw_ang) = compute_prop_push_impulse(
                [pre_move_vel.x, pre_move_vel.y, pre_move_vel.z],
                [n.x, n.y, n.z],
                prop_mass,
                sprint,
                false,
                false,
            );
            let lin_imp = clamp_vec3_len(
                [
                    raw_lin[0] * prop_push_mult,
                    raw_lin[1] * prop_push_mult,
                    raw_lin[2] * prop_push_mult,
                ],
                PROP_PUSH_GEAR_MAX_IMPULSE_NS,
            );
            let ang_imp = clamp_vec3_len(
                [
                    raw_ang[0] * prop_push_mult,
                    raw_ang[1] * prop_push_mult,
                    raw_ang[2] * prop_push_mult,
                ],
                PROP_PUSH_GEAR_MAX_TORQUE_NM,
            );
            if self.ability_state.is_time_stopped() {
                // World is frozen: queue deferred kinetic impulse and pop violet-gold impact sparks!
                if self.deferred_prop_pushes.len() < 16 {
                    self.deferred_prop_pushes
                        .push((col_rid, to_vec3(lin_imp), to_vec3(ang_imp)));
                }
                let hit_pos = col.get_position();
                self.spawn_burst(hit_pos, 5, Color::from_rgb(0.84, 0.50, 1.0), 3.4, 0.11);
                self.spawn_burst(hit_pos, 3, Color::from_rgb(1.0, 0.86, 0.30), 2.8, 0.09);
            } else if self.ability_state.is_time_slowed() {
                let t_scale = self.ability_state.world_time_scale().clamp(0.05, 1.0);
                rb.apply_impulse(to_vec3(lin_imp) * t_scale);
                rb.apply_torque_impulse(to_vec3(ang_imp) * t_scale);
            } else {
                rb.apply_impulse(to_vec3(lin_imp));
                rb.apply_torque_impulse(to_vec3(ang_imp));
            }
            let retain = prop_push_ferret_retention(prop_mass);
            self.velocity.x = self.velocity.x.lerp(pre_move_vel.x * retain, 0.65);
            self.velocity.z = self.velocity.z.lerp(pre_move_vel.z * retain, 0.65);
            events.pushed_props += 1;
        }

        // Resolve wall contact normal once for Mag-Cling Wall-Walkers, Roomba Paws, and Hamster Ball.
        let hit_wall = self.body.is_on_wall() || solid_wall_normal_xz.is_some();
        let wall_normal_xz = if self.body.is_on_wall() {
            let wn = self.body.get_wall_normal();
            [wn.x, wn.z]
        } else {
            solid_wall_normal_xz.unwrap_or([0.0, 0.0])
        };

        // Mag-Cling Wall-Walkers: upward wall-surge lift when pressing against steep walls!
        if mag_cling_active && hit_wall && effective_move_input.length_squared() > 0.04 {
            let push_dot = effective_move_input.x * wall_normal_xz[0]
                + effective_move_input.z * wall_normal_xz[1];
            if push_dot < -0.15 {
                self.velocity.y = self.velocity.y.max(MAG_CLING_WALL_CLIMB_UP_MPS);
                self.jump_state.on_gag_launch();
                if (self.anim_time * 24.0) as i32 % 3 == 0 {
                    self.spawn_burst(
                        self.body.get_global_position() + Vector3::new(0.0, 0.35, 0.0),
                        2,
                        Color::from_rgb(0.24, 0.94, 1.0),
                        3.4,
                        0.10,
                    );
                }
            }
        }

        // Autonomous Roomba Paws ricochet pivot on wall or solid horizontal slide collision.
        if roomba_active && hit_wall && self.roomba_ricochet_cooldown_secs <= 0.0 {
            self.yaw = compute_roomba_ricochet_yaw(
                self.yaw,
                wall_normal_xz,
                self.roomba_bounce_count,
            );
            self.roomba_bounce_count = self.roomba_bounce_count.wrapping_add(1);
            self.roomba_ricochet_cooldown_secs = ROOMBA_RICOCHET_COOLDOWN_SECS;
            let next_fwd = self.forward();
            let cruise_spd = speed
                .max(ABILITY_ROOMBA_CRUISE_SPEED_MPS)
                .min(ABILITY_MAX_FERRET_SPEED_MPS);
            self.velocity.x = next_fwd.x * cruise_spd;
            self.velocity.z = next_fwd.z * cruise_spd;
            self.body.set_rotation(Vector3::new(0.0, self.yaw, 0.0));
            self.spawn_burst(
                self.body.get_global_position() + Vector3::new(0.0, 0.25, 0.0),
                8,
                Color::from_rgb(0.24, 0.94, 0.88),
                5.0,
                0.13,
            );
        }

        // Holo-Hamster Pack lively horizontal pinball wall reflection.
        if hamster_active
            && hit_wall
            && self.hamster_rebound_cooldown_secs <= 0.0
            && let Some(rebound_xz) =
                compute_hamster_wall_rebound([pre_move_vel.x, pre_move_vel.z], wall_normal_xz)
        {
            self.velocity.x = rebound_xz[0];
            self.velocity.z = rebound_xz[1];
            self.yaw = rebound_xz[0].atan2(rebound_xz[1]);
            self.body.set_rotation(Vector3::new(0.0, self.yaw, 0.0));
            self.hamster_rebound_cooldown_secs = HAMSTER_PINBALL_REBOUND_COOLDOWN_SECS;
            self.spawn_burst(
                self.body.get_global_position() + Vector3::new(0.0, 0.55, 0.0),
                10,
                Color::from_rgb(0.32, 0.96, 1.0),
                6.2,
                0.15,
            );
        }

        let post_on_floor = self.body.is_on_floor();
        let post_floor_normal = if post_on_floor {
            let n = self.body.get_floor_normal();
            [n.x, n.y, n.z]
        } else {
            [0.0, 1.0, 0.0]
        };
        let (slope_pitch_rad, slope_roll_rad) = compute_slope_angles(post_floor_normal, self.yaw);
        let just_landed_speed_mps = if post_on_floor && !self.was_on_floor {
            (-self.prev_vert_vel.min(pre_move_vel.y)).max(0.0)
        } else {
            0.0
        };
        events.landed_speed_mps = just_landed_speed_mps;
        if just_landed_speed_mps > HARD_LANDING_PARTICLE_MIN_MPS {
            let count = ((just_landed_speed_mps * 0.55) as usize).clamp(7, 14);
            let ring_rad = (0.36 + just_landed_speed_mps * 0.025).clamp(0.40, 0.95);
            self.spawn_ring_burst(
                pos + Vector3::new(0.0, 0.10, 0.0),
                ring_rad,
                count,
                Color::from_rgb(0.90, 0.86, 0.76),
                3.2,
                0.14,
            );
        }
        // Rubber Duck Floatie / Spring Boots high-speed elastic floor bounce when not crouching or Pogo-Slamming.
        if just_landed_speed_mps > BOUNCY_LANDING_MIN_SPEED_MPS
            && !crouch_held
            && self.gear.has_bouncy_ragdoll()
            && self.ability_state.pogo_slam_armed_secs <= 0.0
        {
            let bounce_scale =
                compute_bouncy_ragdoll_bounce(RAGDOLL_BOUNCE, true) * BOUNCY_LANDING_REBOUND_RATIO;
            let rebound_y = (just_landed_speed_mps * bounce_scale)
                .clamp(5.0, BOUNCY_LANDING_MAX_REBOUND_MPS);
            self.velocity.y = rebound_y;
            self.jump_state.on_gag_launch();
            self.spawn_burst(
                pos + Vector3::new(0.0, 0.18, 0.0),
                6,
                Color::from_rgb(0.99, 0.88, 0.24),
                3.6,
                0.13,
            );
        }
        self.velocity = clamp_finite_vec3(self.velocity, ABILITY_MAX_FERRET_SPEED_MPS);
        self.was_on_floor = post_on_floor;
        self.prev_vert_vel = self.velocity.y;

        let just_startled = self.pending_startle;
        self.pending_startle = false;

        let post_hspeed = (self.velocity.x * self.velocity.x + self.velocity.z * self.velocity.z).sqrt();
        let mut pose = self.animator.step_with_story(
            dt,
            FerretAnimInput {
                horiz_speed_mps: post_hspeed,
                vert_vel_mps: self.velocity.y,
                turn_rate_rad_s,
                on_floor: post_on_floor,
                in_water,
                is_underwater,
                swim_pitch_rad: water_out.swim_pitch_rad,
                is_swim_boosting: water_out.is_boost_swimming,
                is_crouching: self.is_crouching,
                is_sprinting: sprint,
                is_grabbing: self.grabbed_prop_rid.is_some()
                    || self.grabbed_prop_idx.is_some()
                    || self.grabbed_npc_id.is_some(),
                is_mounted: false,
                air_flipped: self.air_flipped,
                jetpack_active,
                attack_timer_secs: self.attack_timer,
                dook_timer_secs: self.dook_timer,
                just_landed_speed_mps,
                just_startled,
                is_sliding: self.slide_state.active,
                has_skates,
                glider_active,
                slope_pitch_rad,
                slope_roll_rad,
                just_exited_water,
                mount: FerretMountPoseInput::default(),
            },
            &self.story_anim,
        );
        if self.beat6_determined {
            rig::apply_beat6_determined_face(&mut pose.face, self.anim_time);
            pose.set_euler(FerretBone::Jaw, [pose.face.jaw_open * 0.58, 0.0, 0.0]);
        }
        if self.has_prev_pose {
            self.prev_pose = self.curr_pose.clone();
        } else {
            self.prev_pose = pose.clone();
            self.has_prev_pose = true;
        }
        self.curr_pose = pose;
        self.rig.apply_pose(&self.curr_pose);
        let shake_amp = self.animator.shake_amp();
        if in_water {
            self.fur_wetness = 1.0;
        } else {
            let dry_rate = if shake_amp > 0.05 {
                FUR_SHAKE_DRY_MULT / FUR_DRY_SECS
            } else {
                1.0 / FUR_DRY_SECS
            };
            self.fur_wetness = (self.fur_wetness - dt * dry_rate).clamp(0.0, 1.0);
        }
        self.rig.set_fur_fx(self.fur_wetness, shake_amp);
        let post_pos = self.body.get_global_position();
        if shake_amp > 0.15 && self.fur_wetness > 0.05 {
            self.shake_droplet_timer -= dt;
            if self.shake_droplet_timer <= 0.0 {
                self.shake_droplet_timer = SHAKE_DROPLET_INTERVAL_SECS;
                self.spawn_burst(
                    post_pos + Vector3::new(0.0, 0.34, 0.0),
                    4,
                    Color::from_rgba(0.86, 0.96, 1.0, 0.90),
                    3.2 + shake_amp * 1.4,
                    0.075,
                );
            }
        } else {
            self.shake_droplet_timer = 0.0;
        }
        if self.body.is_instance_valid() && self.body.is_inside_tree() {
            let xf = self.body.get_global_transform();
            self.sync_rig_to_body_transform(xf, visual_scale);
        }
        self.record_recall_pos(post_pos);

        let visual_active_kind = self.ability_state.active_sustained_kind().or_else(|| {
            if glider_active {
                Some(GearKind::GliderWings)
            } else if jetpack_active {
                Some(GearKind::SodaJetpack)
            } else {
                None
            }
        });
        self.gear_visuals.animate_active(
            dt,
            self.anim_time,
            self.attack_timer,
            visual_active_kind,
        );

        events
    }
}

/// Pure-Rust projection of a world floor normal onto ferret forward/right axes returning
/// `(slope_pitch_rad, slope_roll_rad)` clamped to `±0.42 rad` (`+pitch` nose down, `+roll` right).
fn compute_slope_angles(floor_normal: [f32; 3], yaw_rad: f32) -> (f32, f32) {
    if !floor_normal[0].is_finite()
        || !floor_normal[1].is_finite()
        || !floor_normal[2].is_finite()
        || !yaw_rad.is_finite()
    {
        return (0.0, 0.0);
    }
    let n_len_sq = floor_normal[0] * floor_normal[0]
        + floor_normal[1] * floor_normal[1]
        + floor_normal[2] * floor_normal[2];
    if n_len_sq <= 1.0e-6 {
        return (0.0, 0.0);
    }
    let inv = n_len_sq.sqrt().recip();
    let nx = floor_normal[0] * inv;
    let ny = floor_normal[1] * inv;
    let nz = floor_normal[2] * inv;
    let (sy, cy) = yaw_rad.sin_cos();
    let fwd_dot = nx * sy + nz * cy;
    let right_dot = nx * (-cy) + nz * sy;
    let _ = ny;
    let pitch = fwd_dot.clamp(-1.0, 1.0).asin().clamp(-0.42, 0.42);
    let roll = right_dot.clamp(-1.0, 1.0).asin().clamp(-0.42, 0.42);
    (pitch, roll)
}

fn vent_exhaust_color(tick_idx: usize) -> Color {
    match tick_idx % 5 {
        0 => Color::from_rgba(0.24, 0.22, 0.20, 0.85), // Soot puff
        1 => Color::from_rgba(0.80, 0.78, 0.74, 0.82), // Vent lint
        2 => Color::from_rgba(1.00, 0.36, 0.48, 0.92), // Crayon coral fleck
        3 => Color::from_rgba(0.30, 0.84, 1.00, 0.92), // Crayon cyan fleck
        _ => Color::from_rgba(1.00, 0.86, 0.24, 0.92), // Crayon yellow fleck
    }
}

fn to_vec3(v: [f32; 3]) -> Vector3 {
    Vector3::new(v[0], v[1], v[2])
}

/// Build a velocity-elongated cartoon motion-streak `Basis` for fast particles (bubbles stay round).
fn particle_streak_basis(vel: Vector3, diameter_m: f32, is_bubble: bool) -> Basis {
    let cols = compute_particle_streak_basis_cols([vel.x, vel.y, vel.z], diameter_m, is_bubble);
    Basis::from_cols(to_vec3(cols[0]), to_vec3(cols[1]), to_vec3(cols[2]))
}

/// Pure-Rust right-handed motion-streak basis columns `[col_x, col_y, col_z]` aligning local `+Y`
/// along `vel` with speed-driven elongation (`1.0..=3.4x`) and subtle radial slimming.
fn compute_particle_streak_basis_cols(
    vel: [f32; 3],
    diameter_m: f32,
    is_bubble: bool,
) -> [[f32; 3]; 3] {
    let d = if diameter_m.is_finite() {
        diameter_m.max(0.01)
    } else {
        0.10
    };
    let speed_sq = vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2];
    if is_bubble || !speed_sq.is_finite() || speed_sq <= PARTICLE_STREAK_MIN_SPEED_MPS * PARTICLE_STREAK_MIN_SPEED_MPS {
        return [[d, 0.0, 0.0], [0.0, d, 0.0], [0.0, 0.0, d]];
    }
    let speed = speed_sq.sqrt();
    let inv = speed.recip();
    let up = [vel[0] * inv, vel[1] * inv, vel[2] * inv];
    let ref_v = if up[1].abs() < 0.92 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let rx = [
        ref_v[1] * up[2] - ref_v[2] * up[1],
        ref_v[2] * up[0] - ref_v[0] * up[2],
        ref_v[0] * up[1] - ref_v[1] * up[0],
    ];
    let rx_inv = (rx[0] * rx[0] + rx[1] * rx[1] + rx[2] * rx[2]).sqrt().recip();
    let x = [rx[0] * rx_inv, rx[1] * rx_inv, rx[2] * rx_inv];
    let z = [
        x[1] * up[2] - x[2] * up[1],
        x[2] * up[0] - x[0] * up[2],
        x[0] * up[1] - x[1] * up[0],
    ];
    let stretch = (1.0 + (speed - PARTICLE_STREAK_MIN_SPEED_MPS) * PARTICLE_STREAK_SPEED_GAIN)
        .clamp(1.0, PARTICLE_STREAK_MAX_ELONGATION);
    let axial = d * stretch;
    let radial = d * stretch.powf(-0.30);
    [
        [x[0] * radial, x[1] * radial, x[2] * radial],
        [up[0] * axial, up[1] * axial, up[2] * axial],
        [z[0] * radial, z[1] * radial, z[2] * radial],
    ]
}

/// Pure-Rust ring-burst sample returning `(local_offset_m, initial_vel_mps)` for slot `idx` of `count`.
fn compute_ring_burst_sample(
    idx: usize,
    count: usize,
    radius_m: f32,
    upward_speed_mps: f32,
    phase_rad: f32,
) -> ([f32; 3], [f32; 3]) {
    let denom = count.max(1) as f32;
    let angle = (idx as f32 / denom) * std::f32::consts::TAU + phase_rad;
    let (sa, ca) = angle.sin_cos();
    let offset = [ca * radius_m, 0.04, sa * radius_m];
    let radial_speed = (upward_speed_mps * 0.92 + radius_m * 1.15).clamp(1.6, 16.0)
        * (0.85 + (idx % 3) as f32 * 0.14);
    let vy = upward_speed_mps * (0.72 + (idx % 4) as f32 * 0.16);
    let vel = [ca * radial_speed, vy, sa * radial_speed];
    (offset, vel)
}

/// Pure-Rust ring-buffer lookback index helper for `RecallLoopThruster` (~3.5 s breadcrumb trail).
fn sample_recall_ring_index(
    head: usize,
    len: usize,
    cap: usize,
    lookback_ticks: usize,
) -> Option<usize> {
    if len == 0 || cap == 0 {
        return None;
    }
    let steps = lookback_ticks.clamp(1, len.min(cap));
    let norm_head = head % cap;
    Some((norm_head + cap - steps) % cap)
}

/// Pure-Rust horizontal pinball wall reflection for `HoloHamsterPack`, clamped to `ABILITY_MAX_FERRET_SPEED_MPS`.
fn compute_hamster_wall_rebound(vel_xz: [f32; 2], wall_normal_xz: [f32; 2]) -> Option<[f32; 2]> {
    if !vel_xz[0].is_finite()
        || !vel_xz[1].is_finite()
        || !wall_normal_xz[0].is_finite()
        || !wall_normal_xz[1].is_finite()
    {
        return None;
    }
    let n_sq = wall_normal_xz[0] * wall_normal_xz[0] + wall_normal_xz[1] * wall_normal_xz[1];
    if n_sq <= 1.0e-6 || !n_sq.is_finite() {
        return None;
    }
    let n_inv = n_sq.sqrt().recip();
    let nx = wall_normal_xz[0] * n_inv;
    let nz = wall_normal_xz[1] * n_inv;
    let dot = vel_xz[0] * nx + vel_xz[1] * nz;
    let (rx, rz) = if dot < -0.15 {
        (vel_xz[0] - 2.0 * dot * nx, vel_xz[1] - 2.0 * dot * nz)
    } else {
        (nx, nz)
    };
    let r_len = rx.hypot(rz);
    if r_len <= 1.0e-5 || !r_len.is_finite() {
        return Some([nx * HAMSTER_PINBALL_MIN_REBOUND_MPS, nz * HAMSTER_PINBALL_MIN_REBOUND_MPS]);
    }
    let out_speed = r_len
        .max(HAMSTER_PINBALL_MIN_REBOUND_MPS)
        .min(ABILITY_MAX_FERRET_SPEED_MPS);
    Some([rx / r_len * out_speed, rz / r_len * out_speed])
}

/// Pure-Rust clamped horizontal target speed combining base speed, passive gear multiplier,
/// active ability multiplier (`RoombaPaws`, `MachSneakers`, etc.), and NPC drag scaling — capped
/// strictly to [`ABILITY_MAX_FERRET_SPEED_MPS`].
#[inline]
fn compute_clamped_target_speed_mps(
    base_speed_mps: f32,
    gear_speed_mult: f32,
    ability_speed_mult: f32,
    drag_mult: f32,
) -> f32 {
    let base = if base_speed_mps.is_finite() {
        base_speed_mps.max(0.0)
    } else {
        0.0
    };
    let gear_m = if gear_speed_mult.is_finite() {
        gear_speed_mult.max(0.0)
    } else {
        1.0
    };
    let ab_m = if ability_speed_mult.is_finite() {
        ability_speed_mult.clamp(0.25, ABILITY_MAX_FERRET_SPEED_MPS)
    } else {
        1.0
    };
    let drag_m = if drag_mult.is_finite() {
        drag_mult.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let raw = base * gear_m * ab_m * drag_m;
    if raw.is_finite() {
        raw.clamp(0.0, ABILITY_MAX_FERRET_SPEED_MPS)
    } else {
        ABILITY_MAX_FERRET_SPEED_MPS
    }
}

fn clamp_ragdoll_body_live(rb: &mut Gd<RigidBody3D>) {
    if !rb.is_instance_valid() || !rb.is_inside_tree() {
        return;
    }
    let lv = rb.get_linear_velocity();
    let lv_sq = lv.x * lv.x + lv.y * lv.y + lv.z * lv.z;
    if !lv.is_finite() || lv_sq > RAGDOLL_MAX_LINEAR_SPEED_MPS * RAGDOLL_MAX_LINEAR_SPEED_MPS {
        rb.set_linear_velocity(to_vec3(clamp_ragdoll_linear_vel([lv.x, lv.y, lv.z])));
    }
    let av = rb.get_angular_velocity();
    let av_sq = av.x * av.x + av.y * av.y + av.z * av.z;
    if !av.is_finite() || av_sq > RAGDOLL_MAX_ANGULAR_SPEED_RAD_S * RAGDOLL_MAX_ANGULAR_SPEED_RAD_S
    {
        rb.set_angular_velocity(to_vec3(clamp_ragdoll_angular_vel([av.x, av.y, av.z])));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_speed_clamps_roomba_paws_stacking_to_ability_ceiling() {
        // Sprint (15.2) * gear (1.35) * RoombaPaws (1.78) = 36.526 -> clamped to 34.0 m/s!
        let stacked = compute_clamped_target_speed_mps(SPRINT_SPEED_MPS, 1.35, 1.78, 1.0);
        assert!(
            stacked <= ABILITY_MAX_FERRET_SPEED_MPS + 1.0e-5,
            "stacked target speed bypassed clamp: {stacked}"
        );
        assert!((stacked - ABILITY_MAX_FERRET_SPEED_MPS).abs() < 1.0e-5);
        // Normal walk/sprint remain untouched; legitimate < 1.0 ability slows are respected and floored at 0.25.
        assert!((compute_clamped_target_speed_mps(WALK_SPEED_MPS, 1.0, 1.0, 1.0) - WALK_SPEED_MPS).abs() < 1.0e-5);
        assert!((compute_clamped_target_speed_mps(WALK_SPEED_MPS, 1.0, 0.5, 1.0) - (WALK_SPEED_MPS * 0.5)).abs() < 1.0e-5);
        assert!((compute_clamped_target_speed_mps(WALK_SPEED_MPS, 1.0, 0.05, 1.0) - (WALK_SPEED_MPS * 0.25)).abs() < 1.0e-5);
        assert_eq!(compute_clamped_target_speed_mps(f32::NAN, 1.0, 1.0, 1.0), 0.0);
    }

    #[test]
    fn ferret_ragdoll_initial_spheres_have_positive_clearance_across_all_pairs() {
        for i in 0..RAGDOLL_PART_RADII_M.len() {
            for j in (i + 1)..RAGDOLL_PART_RADII_M.len() {
                let df = RAGDOLL_PART_OFFSETS_FWD_UP_M[i][0] - RAGDOLL_PART_OFFSETS_FWD_UP_M[j][0];
                let du = RAGDOLL_PART_OFFSETS_FWD_UP_M[i][1] - RAGDOLL_PART_OFFSETS_FWD_UP_M[j][1];
                let dist = df.hypot(du);
                let min_dist = RAGDOLL_PART_RADII_M[i] + RAGDOLL_PART_RADII_M[j];
                assert!(
                    dist > min_dist,
                    "ragdoll parts {i} and {j} overlap initially: dist={dist:.4} <= sum_r={min_dist:.4}"
                );
            }
        }
    }

    #[test]
    fn hamster_wall_rebound_reflects_and_clamps_safely() {
        // Heading +Z into wall with normal -Z bounces cleanly back toward -Z.
        let reb = compute_hamster_wall_rebound([0.0, 18.0], [0.0, -1.0])
            .expect("valid wall normal must rebound");
        assert!(reb[1] <= -HAMSTER_PINBALL_MIN_REBOUND_MPS + 1e-3);
        assert!(reb[0].hypot(reb[1]) <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-4);

        // Extreme speed clamps strictly to ABILITY_MAX_FERRET_SPEED_MPS; NaN fails safely to None.
        let clamped = compute_hamster_wall_rebound([200.0, 0.0], [-1.0, 0.0]).unwrap();
        assert!(clamped[0] < 0.0);
        assert!(clamped[0].hypot(clamped[1]) <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-4);
        assert!(compute_hamster_wall_rebound([f32::NAN, 0.0], [1.0, 0.0]).is_none());
        assert!(compute_hamster_wall_rebound([5.0, 0.0], [0.0, 0.0]).is_none());
    }

    #[test]
    fn recall_ring_index_wraps_safely_across_partial_and_full_buffers() {
        assert_eq!(sample_recall_ring_index(0, 0, RECALL_HISTORY_CAP, RECALL_LOOKBACK_TICKS), None);
        // Partially filled buffer clamps cleanly to oldest recorded sample (index 0).
        assert_eq!(
            sample_recall_ring_index(45, 45, RECALL_HISTORY_CAP, RECALL_LOOKBACK_TICKS),
            Some(0)
        );
        // Full wrapped buffer looks back exact RECALL_LOOKBACK_TICKS (210 ticks = 3.5 s at 60 Hz).
        assert_eq!(
            sample_recall_ring_index(10, RECALL_HISTORY_CAP, RECALL_HISTORY_CAP, RECALL_LOOKBACK_TICKS),
            Some((10 + RECALL_HISTORY_CAP - RECALL_LOOKBACK_TICKS) % RECALL_HISTORY_CAP)
        );
    }

    #[test]
    fn particle_streak_basis_elongates_fast_particles_and_keeps_bubbles_round() {
        assert_eq!(PARTICLE_POOL_CAP, 256);

        let bubble = compute_particle_streak_basis_cols([0.0, 12.0, 0.0], 0.24, true);
        assert!((bubble[0][0] - 0.24).abs() < 1e-5);
        assert!((bubble[1][1] - 0.24).abs() < 1e-5);
        assert!((bubble[2][2] - 0.24).abs() < 1e-5);

        let slow = compute_particle_streak_basis_cols([0.5, 0.3, 0.0], 0.20, false);
        assert!((slow[0][0] - 0.20).abs() < 1e-5 && (slow[1][1] - 0.20).abs() < 1e-5);

        let fast = compute_particle_streak_basis_cols([9.0, 4.5, -3.0], 0.20, false);
        let len_x = (fast[0][0].powi(2) + fast[0][1].powi(2) + fast[0][2].powi(2)).sqrt();
        let len_y = (fast[1][0].powi(2) + fast[1][1].powi(2) + fast[1][2].powi(2)).sqrt();
        let len_z = (fast[2][0].powi(2) + fast[2][1].powi(2) + fast[2][2].powi(2)).sqrt();
        assert!(len_y > 0.20 * 2.0, "expected fast particle elongation > 2x, got {len_y}");
        assert!(len_y <= 0.20 * PARTICLE_STREAK_MAX_ELONGATION + 1e-4);
        assert!((len_x - len_z).abs() < 1e-5 && len_x < 0.20);
        // Right-handed positive determinant.
        let det = fast[0][0] * (fast[1][1] * fast[2][2] - fast[1][2] * fast[2][1])
            - fast[0][1] * (fast[1][0] * fast[2][2] - fast[1][2] * fast[2][0])
            + fast[0][2] * (fast[1][0] * fast[2][1] - fast[1][1] * fast[2][0]);
        assert!(det > 0.0, "streak basis must remain right-handed, got det={det}");
    }

    #[test]
    fn ring_burst_samples_place_particles_symmetrically_outward() {
        let count = 8;
        let radius = 0.6;
        let mut sum_x = 0.0_f32;
        let mut sum_z = 0.0_f32;
        for i in 0..count {
            let (off, vel) = compute_ring_burst_sample(i, count, radius, 3.5, 0.0);
            let r = off[0].hypot(off[2]);
            assert!((r - radius).abs() < 1e-4);
            // Outward velocity aligns positively with radial offset.
            let radial_dot = off[0] * vel[0] + off[2] * vel[2];
            assert!(radial_dot > 0.0, "ring burst particle must move outward");
            assert!(vel[1] > 2.0, "ring burst particle must lift upward");
            sum_x += off[0];
            sum_z += off[2];
        }
        assert!(sum_x.abs() < 1e-4 && sum_z.abs() < 1e-4);
    }

    #[test]
    fn slope_angle_projection_matches_ferret_axes_and_clamps_safely() {
        // Uphill facing +Z (`yaw = 0`): normal tilts back toward -Z -> negative pitch (nose up).
        let (p_up, r_up) = compute_slope_angles([0.0, 0.94, -0.34], 0.0);
        assert!(p_up < -0.3 && r_up.abs() < 1e-4);
        // Side-slope dropping to ferret's right (-X at yaw=0): normal tilts toward -X -> positive roll.
        let (p_side, r_side) = compute_slope_angles([-0.34, 0.94, 0.0], 0.0);
        assert!(p_side.abs() < 1e-4 && r_side > 0.3);
        // Steep wall clamps cleanly to ±0.42 rad; NaN/zero return (0.0, 0.0).
        let (p_max, _) = compute_slope_angles([0.0, 0.1, 0.99], 0.0);
        assert!((p_max - 0.42).abs() < 1e-5);
        assert_eq!(compute_slope_angles([f32::NAN, 1.0, 0.0], 0.0), (0.0, 0.0));
        assert_eq!(compute_slope_angles([0.0, 0.0, 0.0], 0.0), (0.0, 0.0));
    }
}
