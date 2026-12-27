//! Stylized cartoon NPCs with multi-surface sculpted `PersonKind` meshes, outdoor path
//! traversal, building interior waypoint roaming, vehicle avoidance, interactive 30-person
//! Island Cast Showcase Promenade, bite-and-drag latching, and pooled invisible 7-body Jolt
//! `Generic6DofJoint3D` ragdoll proxy rigs that drive each character's real 13-bone `Skeleton3D`.
//!
//! Consumes `PersonMaterialSet`, `MaterialPalette`, and `MeshCache` (for chickens), routes
//! outdoor island-wide pedestrians through the canonical [`PedestrianTrafficSim`], routes
//! enterable landmark buildings through [`BuildingInteriorNav`], and recycles ragdoll physics
//! rigs via freeze/hide/disable pooling so mid-combat hits incur zero node churn and zero visual
//! sphere substitutions.

use crate::game::story::{BiomeMood, EPISODE_COUNT, EpisodeId};
use crate::physics::godot_math::{is_finite_vec3, safe_basis_quaternion, safe_orthonormalized};
use crate::physics::people::animation::StoryActKind;
use crate::physics::people::{
    AnimInputs, AnimLocomotionState, CHICKEN_MESH_OFFSET_Y_M, CHICKEN_RAGDOLL_INERTIA_KG_M2,
    CHICKEN_RAGDOLL_MASS_KG, CHICKEN_RAGDOLL_RADIUS_M, HUMAN_RAGDOLL_JOINTS,
    HUMAN_RAGDOLL_LIMB_BOUNCE, HUMAN_RAGDOLL_LIMB_FRICTION, HUMAN_RAGDOLL_PART_COUNT,
    HUMAN_RAGDOLL_PARTS, HumanRagdollPart, PersonAnimProfile, PersonAnimState, PersonKind,
    PersonMaterialSet, RagdollColliderShape, SkinnedPersonMesh, apply_pose_to_skeleton,
    build_person_mesh_set, compute_ragdoll_person_pose, spawn_pelvis_y_for_spec,
    spawn_skinned_person_node,
};
use crate::physics::time_freeze::{
    DeferredTimeStopQueue, TIME_SCALE_NORMAL, gravity_scale_for_time_dilation, sanitize_time_scale,
    scale_velocity_for_time_dilation,
};
use crate::physics::tuning::{
    FIXED_PHYSICS_DT_SECS, GAG_LAUNCH_COOLDOWN_SECS, NPC_BITE_TRIP_SPEED_MPS,
    NPC_RAGDOLL_BODY_COUNT, NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S, PROP_COLLISION_MASK,
    RAGDOLL_ANGULAR_DAMP, RAGDOLL_BOUNCE, RAGDOLL_DRAG_ANGULAR_DAMP, RAGDOLL_FRICTION,
    RAGDOLL_LINEAR_DAMP, RAGDOLL_MAX_SPEED_MPS, TetherStep, clamp_vec3_len,
    compute_gag_launch_vel, compute_ragdoll_drag_vel, compute_ragdoll_part_velocities,
    should_ragdoll_recover, wrap_angle_rad,
};
use crate::world::builders::{GagKind, GagTrigger, NpcActivity, NpcRole, NpcSpawn};
use crate::world::landmarks::LandmarkId;
use crate::world::map::{District, IslandMap, SEA_LEVEL};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use crate::world::pedestrian_paths::{
    BuildingInteriorNav, PedestrianTrafficSim, building_interior_nav, pedestrian_surface_y,
};
use godot::builtin::EulerOrder;
use godot::classes::generic6_dof_joint_3d::{Flag as JointFlag, Param as JointParam};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::node::ProcessMode;
use godot::classes::rigid_body_3d::FreezeMode;
use godot::classes::{
    ArrayMesh, CapsuleShape3D, CollisionShape3D, Generic6DofJoint3D, MeshInstance3D, Node3D,
    PhysicsMaterial, RigidBody3D, Shape3D, Skeleton3D, SphereShape3D, StandardMaterial3D,
};
use godot::prelude::*;
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

const _: () = assert!(HUMAN_RAGDOLL_PART_COUNT == NPC_RAGDOLL_BODY_COUNT);

const MAX_POOLED_RAGDOLLS: usize = 20;
const MAX_POOLED_CHICKEN_RAGDOLLS: usize = 6;
const RAGDOLL_DURATION_SECS: f32 = 4.2;
const RELEASED_RAGDOLL_RECOVERY_SECS: f32 = 2.2;
const POST_BITE_PANIC_SECS: f32 = 3.5;
const BITE_TRIP_UP_VEL_MPS: f32 = 0.65;
const BITE_TRIP_SPIN_SCALE: f32 = 0.35;
const STANDING_BITE_CENTER_Y_M: f32 = 0.58;
const CHICKEN_BITE_CENTER_Y_M: f32 = 0.30;
const DRAG_CORE_HORIZ_FOLLOW_ALPHA: f32 = 0.26;
const DRAG_LIMB_HORIZ_FOLLOW_ALPHA: f32 = 0.14;
const NPC_VIS_RANGE_M: f32 = 95.0;
const SHOWCASE_NPC_VIS_RANGE_M: f32 = 140.0;
const CHICKEN_VIS_RANGE_M: f32 = 65.0;
const PED_SPAWN_RADIUS_M: f32 = 135.0;
const PED_DESPAWN_RADIUS_M: f32 = 170.0;

// Skeletal animation LOD, visibility/shadow culling, & ferret proximity look-at constants.
const ANIM_LOD_FULL_DIST_M: f32 = 24.0;
const ANIM_LOD_HALF_DIST_M: f32 = 48.0;
const ANIM_LOD_QUARTER_DIST_M: f32 = 95.0;
const NPC_SHADOW_ENABLE_DIST_M: f32 = 36.0;
const NPC_SHADOW_DISABLE_DIST_M: f32 = 42.0;
const NPC_VIS_SHOW_MARGIN_M: f32 = 5.0;
const NPC_VIS_HIDE_MARGIN_M: f32 = 15.0;
const DISTRICT_CACHE_REQUERY_DIST_M: f32 = 8.0;
const TRAFFIC_YIELD_REPORT_RANGE_M: f32 = 260.0;
const NPC_SIM_CULL_MARGIN_M: f32 = 20.0;
const NPC_TRANSFORM_EPS_M: f32 = 1.0e-4;
const NPC_ROT_EPS_RAD: f32 = 1.0e-4;
const RECOVER_WATER_MARGIN_M: f32 = 0.25;
const LOOK_AT_MAX_DIST_M: f32 = 9.5;
const LOOK_AT_FULL_WEIGHT_DIST_M: f32 = 4.5;
const LOOK_AT_FERRET_EYE_Y_M: f32 = 0.35;
const LOOK_AT_MIN_FWD_DOT: f32 = -0.15;
const ANIM_SPEED_SMOOTH_RATE_PER_S: f32 = 10.0;

/// Verified flat meadow anchor for the 30-Person Island Cast Showcase Promenade near spawn.
pub const PEOPLE_SHOWCASE_ANCHOR_XZ: [f32; 2] = [-377.5, -96.5];
const PEOPLE_SHOWCASE_LOT_YAW_RAD: f32 = 1.35;
const PEOPLE_SHOWCASE_SPAWN_TARGET_XZ: [f32; 2] = [-353.0, -112.0];
const PEOPLE_SHOWCASE_COL_STEP_M: f32 = 2.3;
const PEOPLE_SHOWCASE_ROW_STEP_M: f32 = 2.4;
const SHOWCASE_HOME_ARRIVE_RADIUS_M: f32 = 0.15;

/// Height-tiered 3×10 "class photo" cast order (Row 0 front = 10 kids/elders,
/// Row 1 staggered middle = 10 teens/everyday, Row 2 back = 10 taller adults).
const SHOWCASE_CAST_ORDER: [PersonKind; PersonKind::COUNT] = [
    // Row 0 (front, closest to spawn)
    PersonKind::TeddyBearToddler,
    PersonKind::DinoOnesieKid,
    PersonKind::StripedKid,
    PersonKind::BackpackGlassesKid,
    PersonKind::PaperPlaneBoy,
    PersonKind::SuperheroCapeKid,
    PersonKind::BraidsBookwormGirl,
    PersonKind::YellowRaincoatGirl,
    PersonKind::GardenGrandma,
    PersonKind::MintTracksuitGrandma,
    // Row 1 (middle, staggered +0.5 col)
    PersonKind::SkaterBoy,
    PersonKind::VarsityJacketTeen,
    PersonKind::MustardHoodieTeen,
    PersonKind::HeadphoneGirl,
    PersonKind::PonytailOverallsGirl,
    PersonKind::WinterPufferGirl,
    PersonKind::VestGrandpa,
    PersonKind::LavenderShopper,
    PersonKind::SunhatSundressWoman,
    PersonKind::BeretArtist,
    // Row 2 (back, tallest adults)
    PersonKind::OrchardFarmer,
    PersonKind::ParkRanger,
    PersonKind::BbqDad,
    PersonKind::TealJogger,
    PersonKind::PoliceOfficer,
    PersonKind::Chef,
    PersonKind::ConstructionWorker,
    PersonKind::OfficeCommuter,
    PersonKind::CameraTourist,
    PersonKind::SunglassesGuy,
];

const STROLL_SPEED_MPS: f32 = 1.05;
const JOG_SPEED_MPS: f32 = 2.6;
const GUARD_PATROL_SPEED_MPS: f32 = 1.25;
const GUARD_CHASE_SPEED_MPS: f32 = 3.8;
const GUARD_CHASE_DIST_M: f32 = 18.0;
const GUARD_STOP_DIST_M: f32 = 2.2;
const PANIC_SPEED_MPS: f32 = 4.2;
const CHICKEN_PANIC_SPEED_MPS: f32 = 5.8;
const CHICKEN_DART_SPEED_MPS: f32 = 1.7;
const HOME_LEASH_M: f32 = 7.5;
const JOG_LOOP_RADIUS_M: f32 = 5.5;
const ROAM_ARRIVE_RADIUS_M: f32 = 0.24;
const ROAM_DEFAULT_SPEED_MPS: f32 = 1.38;
const ROAM_SKATER_SPEED_MPS: f32 = 2.05;
const ROAM_COMMUTER_SPEED_MPS: f32 = 1.62;
const VEHICLE_AVOID_RADIUS_M: f32 = 4.5;
const ELEVATED_FLOOR_PRESERVE_DELTA_M: f32 = 1.25;

// Wearable ability ragdoll constants (SI units).
const ABILITY_CONE_LIFT_BIAS: f32 = 0.55;
const ABILITY_BEAM_LIFT_BIAS: f32 = 0.42;
const ABILITY_BEAM_OUTWARD_BIAS: f32 = 0.18;
const STANDING_UPPER_CHEST_Y_M: f32 = 1.25;
const ZERO_G_NPC_INITIAL_FLOAT_MPS: f32 = 2.4;
const ZERO_G_NPC_SPIN_SCALE: f32 = 0.30;
const ZERO_G_NPC_GRAVITY_COMP_MPS2: f32 = 9.8;
const ZERO_G_NPC_MAX_RISE_SPEED_MPS: f32 = 3.8;
const ZERO_G_NPC_SWIRL_ACCEL_MPS2: f32 = 1.6;
const ZERO_G_NPC_HORIZ_DAMP_PER_S: f32 = 0.90;
const ZERO_G_NPC_MIN_TIMER_SECS: f32 = 1.2;
const MAGNET_NPC_ORBIT_HEIGHT_OFFSET_M: f32 = 1.10;
const MAGNET_NPC_VEL_BLEND_RATE_PER_S: f32 = 6.5;
const MAGNET_NPC_INIT_MAX_SPEED_MPS: f32 = 7.5;
const MAGNET_NPC_INIT_LIFT_MPS: f32 = 1.8;
const MAGNET_NPC_INIT_SPIN_SCALE: f32 = 0.45;
const MAGNET_NPC_MIN_TIMER_SECS: f32 = 1.5;
const PLUNGER_NPC_CONE_HALF_ANGLE_COS: f32 = 0.6428;
const PLUNGER_NPC_POINT_BLANK_M: f32 = 1.4;
const PLUNGER_NPC_YANK_LIFT_BIAS: f32 = 0.38;
const NPC_SHRINK_MIN_SCALE: f32 = 0.25;
const NPC_SHRINK_APPLY_RATE_PER_S: f32 = 12.0;
const NPC_SHRINK_RESTORE_RATE_PER_S: f32 = 6.0;
const NPC_SHRINK_PANIC_SECS: f32 = 2.6;
const NPC_SHRINK_POP_UP_MPS: f32 = 3.2;
const NPC_DISCO_BEAT_HZ: f32 = 2.1;
const NPC_DISCO_BOUNCE_AMP_M: f32 = 0.24;
const NPC_DISCO_ROLL_AMP_RAD: f32 = 0.20;
const NPC_DISCO_SPIN_BASE_RAD_S: f32 = 2.8;
const NPC_DISCO_SPIN_SWAY_RAD_S: f32 = 1.5;
const NPC_DISCO_ANIM_SPEED_MPS: f32 = 3.6;
const NPC_HUMAN_HIT_RADIUS_M: f32 = 0.42;
const NPC_CHICKEN_HIT_RADIUS_M: f32 = 0.28;
const NPC_SLIP_UP_LIFT_BIAS: f32 = 0.78;
const NPC_SLIP_SPIN_SCALE: f32 = 1.45;

// Stage 1B wearable hook tuning constants (SI units).
const CRYO_NPC_FRICTION: f32 = 0.02;
const CRYO_NPC_BOUNCE: f32 = 0.14;
const CRYO_NPC_LINEAR_DAMP: f32 = 0.02;
const CRYO_NPC_SLIDE_LIFT_BIAS: f32 = 0.16;
const CRYO_NPC_SLIDE_SPIN_SCALE: f32 = 0.35;
const RED_DOT_CHASE_SPEED_MPS: f32 = 5.2;
const RED_DOT_CHICKEN_CHASE_SPEED_MPS: f32 = 6.4;
const RED_DOT_DIVE_RADIUS_M: f32 = 1.4;
const RED_DOT_DIVE_SPEED_MPS: f32 = 6.8;
const RED_DOT_DIVE_UP_MPS: f32 = 2.6;
const RED_DOT_DIVE_SPIN_SCALE: f32 = 1.15;
const SHOELACE_HOP_FREQ_HZ: f32 = 2.4;
const SHOELACE_HOP_HEIGHT_M: f32 = 0.38;
const SHOELACE_HOP_SPEED_MPS: f32 = 1.65;
const SHOELACE_HOP_PITCH_RAD: f32 = 0.24;
const SHOELACE_HOP_ROLL_RAD: f32 = 0.18;
const SHOELACE_BUMP_RADIUS_M: f32 = 1.15;
const SHOELACE_VEHICLE_BUMP_RADIUS_M: f32 = 2.4;
const SHOELACE_TRIP_SPEED_MPS: f32 = 4.6;
const SHOELACE_TRIP_UP_MPS: f32 = 2.1;
const SHOELACE_TRIP_SPIN_SCALE: f32 = 1.25;
const NPC_HOVER_MAX_SPEED_MPS: f32 = 24.0;
const NPC_HOVER_VEL_BLEND_RATE_PER_S: f32 = 10.0;
const NPC_HOVER_GRAVITY_COMP_MPS2: f32 = 9.8;
const NPC_HOVER_ANGULAR_DAMP_FACTOR: f32 = 0.86;
const NPC_HOVER_INIT_SPIN_SCALE: f32 = 0.35;
const NPC_HOVER_MIN_TIMER_SECS: f32 = 1.4;
const NPC_HOVER_LIMB_FOLLOW_ALPHA: f32 = 0.45;
const NPC_PORTAL_MIN_COOLDOWN_SECS: f32 = 0.15;
const NPC_BRICK_YOWCH_UP_BIAS: f32 = 1.45;
const NPC_BRICK_YOWCH_SPIN_SCALE: f32 = 1.35;
const NPC_CONE_COLLECT_STACK_CAP: usize = 128;

// Pack 3 wearable hook tuning constants (SI units).
const WIFI_SPIN_YAW_RATE_RAD_S: f32 = 9.4;
const WIFI_SPIN_DRIFT_SPEED_MPS: f32 = 1.65;
const WIFI_SPIN_TILT_RAD: f32 = 0.22;
const WIFI_SPIN_TRIP_SPEED_MPS: f32 = 5.4;
const WIFI_SPIN_TRIP_UP_MPS: f32 = 2.4;
const WIFI_SPIN_TRIP_SPIN_SCALE: f32 = 1.35;
const WIFI_SPIN_LEDGE_DELTA_M: f32 = 0.45;
const SNOOZE_SLUMP_PITCH_RAD: f32 = 0.36;
const SNOOZE_BREATH_AMP_RAD: f32 = 0.08;
const SNOOZE_WAKE_HORIZ_SCATTER_MPS: f32 = 2.6;
const SNOOZE_WAKE_SPIN_SCALE: f32 = 1.25;
const SELFIE_POSE_ROLL_RAD: f32 = 0.12;
const SELFIE_POSE_PITCH_RAD: f32 = -0.06;
const ESPRESSO_SPEED_MULT: f32 = 2.2;
const ESPRESSO_JITTER_YAW_RAD_S: f32 = 5.8;
const ESPRESSO_JITTER_ROLL_RAD: f32 = 0.16;
const ESPRESSO_HOME_LEASH_M: f32 = 22.0;
const VIP_QUEUE_SLOT_SPACING_M: f32 = 1.35;
const VIP_QUEUE_WALK_SPEED_MPS: f32 = 3.2;
const VIP_QUEUE_ARRIVE_RADIUS_M: f32 = 0.22;
const PIE_BLIND_WALK_SPEED_MPS: f32 = 2.15;
const PIE_BLIND_SWERVE_RAD_S: f32 = 4.6;
const PIE_BLIND_ROLL_RAD: f32 = 0.28;
const PIE_BLIND_PITCH_RAD: f32 = 0.20;
const PIE_PRATFALL_SPEED_MPS: f32 = 5.8;
const PIE_PRATFALL_UP_MPS: f32 = 2.6;
const PIE_PRATFALL_SPIN_SCALE: f32 = 1.40;
const NPC_FLATTEN_TARGET_Y_SCALE: f32 = 0.20;
const NPC_FLATTEN_APPLY_RATE_PER_S: f32 = 16.0;
const NPC_FLATTEN_RESTORE_RATE_PER_S: f32 = 6.0;
const NPC_MAX_BALLOONS: u8 = 5;
const NPC_BALLOON_BASE_GRAVITY_SCALE: f32 = -0.18;
const NPC_BALLOON_PER_EXTRA_GRAVITY_SCALE: f32 = -0.14;
const NPC_BALLOON_INIT_LIFT_MPS: f32 = 2.6;
const NPC_BALLOON_MAX_RISE_SPEED_MPS: f32 = 3.8;
const NPC_BALLOON_HORIZ_DAMP_PER_S: f32 = 0.70;
const NPC_BALLOON_MIN_RAGDOLL_TIMER_SECS: f32 = 1.4;
const NPC_BALLOON_SPIN_SCALE: f32 = 0.28;
const NPC_RUBBER_BOUNCE_RESTITUTION: f32 = 0.95;
const NPC_RUBBER_BOUNCE_FRICTION: f32 = 0.22;
const NPC_RUBBER_BOUNCE_LINEAR_DAMP: f32 = 0.04;
const NPC_RUBBER_BOUNCE_UP_MPS: f32 = 9.2;
const NPC_RUBBER_BOUNCE_HORIZ_MPS: f32 = 4.4;
const NPC_RUBBER_BOUNCE_SPIN_SCALE: f32 = 1.45;
const NPC_SWAP_RAGDOLL_SPEED_THRESHOLD_MPS: f32 = 2.5;
const CEMENT_STRUGGLE_MAX_PITCH_RAD: f32 = 0.56;
const CEMENT_STRUGGLE_WOBBLE_RAD: f32 = 0.14;
const CEMENT_TIMBER_FWD_MPS: f32 = 4.2;
const CEMENT_TIMBER_UP_MPS: f32 = 1.4;
const CEMENT_TIMBER_SPIN_SCALE: f32 = 1.15;
const CANDY_SCRAMBLE_SPEED_MPS: f32 = 5.4;
const CANDY_SCRAMBLE_CHICKEN_SPEED_MPS: f32 = 6.6;
const CANDY_PILEUP_DIVE_RADIUS_M: f32 = 1.6;
const CANDY_PILEUP_DIVE_SPEED_MPS: f32 = 7.2;
const CANDY_PILEUP_DIVE_UP_MPS: f32 = 2.8;
const CANDY_PILEUP_DIVE_SPIN_SCALE: f32 = 1.30;
const SIDEWAYS_GRAVITY_NPC_COUNTER_Y_MPS2: f32 = 6.8;
const SIDEWAYS_GRAVITY_NPC_MIN_TIMER_SECS: f32 = 1.2;
const SIDEWAYS_GRAVITY_NPC_INIT_SPIN_SCALE: f32 = 0.65;

/// Nearest biteable (standing or ragdolled) NPC within ferret bite reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiteableNpcMatch {
    pub id: u64,
    pub label: &'static str,
    pub dist_m: f32,
    pub is_ragdolled: bool,
    pub is_chicken: bool,
}

/// Live handle and Jolt collision bodies returned when the ferret latches onto an NPC.
pub struct GrabbedNpcInfo {
    pub id: u64,
    pub label: &'static str,
    pub is_chicken: bool,
    pub newly_ragdolled: bool,
    pub landmark: Option<LandmarkId>,
    pub grabbed_part_idx: usize,
    pub collision_bodies: Vec<Gd<RigidBody3D>>,
}

fn roam_speed_for_role(role: NpcRole) -> f32 {
    match role {
        NpcRole::Skater => ROAM_SKATER_SPEED_MPS,
        NpcRole::Commuter | NpcRole::Hiker => ROAM_COMMUTER_SPEED_MPS,
        _ => ROAM_DEFAULT_SPEED_MPS,
    }
}

/// Canonical identifiers for the 5 named story locals driven by [`NpcWorld::set_story_local_act`].
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoryLocalId {
    LookoutRanger = 0,
    HoaPresident = 1,
    SkateParkKid = 2,
    MuseumCurator = 3,
    Founder = 4,
}

impl StoryLocalId {
    /// Total number of named story locals.
    pub const COUNT: usize = 5;

    /// Canonical ordered list of all named story locals.
    pub const ALL: [Self; Self::COUNT] = [
        Self::LookoutRanger,
        Self::HoaPresident,
        Self::SkateParkKid,
        Self::MuseumCurator,
        Self::Founder,
    ];

    /// Zero-based slot index (`0..5`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Canonical sculpted [`PersonKind`] archetype for this story local.
    #[inline]
    pub const fn person_kind(self) -> PersonKind {
        match self {
            Self::LookoutRanger => PersonKind::ParkRanger,
            Self::HoaPresident => PersonKind::OfficeCommuter,
            Self::SkateParkKid => PersonKind::SkaterBoy,
            Self::MuseumCurator => PersonKind::BeretArtist,
            Self::Founder => PersonKind::VestGrandpa,
        }
    }

    /// Primary landmark home for this story local.
    #[inline]
    pub const fn home_landmark(self) -> LandmarkId {
        match self {
            Self::LookoutRanger => LandmarkId::FireLookout,
            Self::HoaPresident => LandmarkId::CulDeSacsPools,
            Self::SkateParkKid => LandmarkId::SuburbanSkatePark,
            Self::MuseumCurator => LandmarkId::CityArtMuseum,
            Self::Founder => LandmarkId::ObservationDome,
        }
    }

    /// Reverse lookup from a [`PersonKind`] archetype to its [`StoryLocalId`], if any.
    #[inline]
    pub const fn from_person_kind(kind: PersonKind) -> Option<Self> {
        match kind {
            PersonKind::ParkRanger => Some(Self::LookoutRanger),
            PersonKind::OfficeCommuter => Some(Self::HoaPresident),
            PersonKind::SkaterBoy => Some(Self::SkateParkKid),
            PersonKind::BeretArtist => Some(Self::MuseumCurator),
            PersonKind::VestGrandpa => Some(Self::Founder),
            _ => None,
        }
    }
}

/// Canonical `District -> EpisodeId` mapping used for Order-vs-Madness crowd animation moods.
#[inline]
pub const fn episode_for_district(district: District) -> Option<EpisodeId> {
    match district {
        District::Frontier | District::Rural => Some(EpisodeId::Ep1),
        District::Suburban | District::Rurban => Some(EpisodeId::Ep2),
        District::Urban | District::PeriUrban => Some(EpisodeId::Ep3),
        District::Megalopolis => Some(EpisodeId::Ep4),
        District::Ocean => None,
    }
}

/// Resolve the active [`BiomeMood`] for `district` from the 4-episode mood array.
#[inline]
const fn mood_for_district(district: District, moods: &[BiomeMood; EPISODE_COUNT]) -> BiomeMood {
    match episode_for_district(district) {
        Some(ep) => moods[ep.index()],
        None => BiomeMood::Order,
    }
}

/// Resolve any active named story-local override for `npc` in O(1) without heap allocation.
#[inline]
fn story_local_act_for_npc(
    npc: &ChaosNpc,
    acts: &[Option<StoryActKind>; StoryLocalId::COUNT],
) -> Option<StoryActKind> {
    let kind = npc.person_kind?;
    let local = StoryLocalId::from_person_kind(kind)?;
    let act = acts[local.index()]?;
    match npc.owner {
        NpcOwner::Landmark(lm) if lm == local.home_landmark() => Some(act),
        NpcOwner::Showcase(_) => Some(act),
        _ => None,
    }
}

/// Ownership tag distinguishing landmark-bound NPCs, streamed outdoor pedestrians, and the
/// permanent 30-person Island Cast Showcase Promenade near spawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcOwner {
    /// Owned by a streamed hero landmark scene; despawns when that landmark unloads.
    Landmark(LandmarkId),
    /// Owned by the canonical outdoor [`PedestrianTrafficSim`]; streams in/out by focus proximity.
    PathPedestrian(usize),
    /// Permanent interactive member of the 30-person Island Cast Showcase Promenade near spawn.
    Showcase(PersonKind),
}

fn npc_role_label(role: NpcRole) -> &'static str {
    match role {
        NpcRole::MuseumGuard => "Museum Guard",
        NpcRole::Farmer => "Farmer",
        NpcRole::Patron => "Patron",
        NpcRole::Tourist => "Tourist",
        NpcRole::Musician => "Musician",
        NpcRole::Shopper => "Shopper",
        NpcRole::Chicken => "Chicken",
        NpcRole::Hiker => "Hiker",
        NpcRole::Chef => "Chef",
        NpcRole::Skater => "Skater",
        NpcRole::Commuter => "Commuter",
        NpcRole::Fisherman => "Fisherman",
    }
}

#[inline]
fn vec3_to_arr(v: Vector3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

#[inline]
fn arr_to_vec3(a: [f32; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

#[inline]
fn arr_is_finite(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

#[inline]
fn arr_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn arr_sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn arr_normalize_opt(v: [f32; 3]) -> Option<[f32; 3]> {
    if !arr_is_finite(v) {
        return None;
    }
    let lsq = arr_dot(v, v);
    if lsq <= 1e-6 || !lsq.is_finite() {
        return None;
    }
    let inv = lsq.sqrt().recip();
    Some([v[0] * inv, v[1] * inv, v[2] * inv])
}

/// Pure-Rust radial burst ragdoll launch velocity for an NPC target inside `(center, radius)`.
fn compute_npc_radial_kick(
    center: [f32; 3],
    target_pos: [f32; 3],
    radius: f32,
    power: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(center)
        || !arr_is_finite(target_pos)
        || !radius.is_finite()
        || radius <= 0.0
        || !power.is_finite()
        || power <= 0.0
    {
        return None;
    }
    let diff = arr_sub(target_pos, center);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius * radius {
        return None;
    }
    let dist = dist_sq.sqrt();
    let dir = if dist > 0.05 {
        [diff[0] / dist, diff[1] / dist, diff[2] / dist]
    } else {
        [0.0, 0.0, -1.0]
    };
    let launch_dir =
        arr_normalize_opt([dir[0], dir[1] + 0.85, dir[2]]).unwrap_or([0.0, 1.0, 0.0]);
    let falloff = (1.0 - dist / (radius * 1.4)).max(0.45);
    let speed = power * falloff;
    Some(clamp_vec3_len(
        [
            launch_dir[0] * speed,
            launch_dir[1] * speed,
            launch_dir[2] * speed,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pure-Rust 3-tier skeletal animation LOD cadence: `60 Hz` within `24 m`, `30 Hz` in `24..48 m`,
/// `15 Hz` in `48..max_anim_dist_m`, and `None` beyond `max_anim_dist_m`.
fn compute_anim_lod_step_dt(
    dist_sq: f32,
    max_anim_dist_m: f32,
    dt_secs: f32,
    anim_tick: &mut u8,
) -> Option<f32> {
    if !dist_sq.is_finite()
        || !max_anim_dist_m.is_finite()
        || max_anim_dist_m <= 0.0
        || !dt_secs.is_finite()
        || dt_secs <= 0.0
        || dist_sq > max_anim_dist_m * max_anim_dist_m
    {
        return None;
    }
    if dist_sq <= ANIM_LOD_FULL_DIST_M * ANIM_LOD_FULL_DIST_M {
        return Some(dt_secs);
    }
    *anim_tick = anim_tick.wrapping_add(1);
    if dist_sq <= ANIM_LOD_HALF_DIST_M * ANIM_LOD_HALF_DIST_M {
        if (*anim_tick & 1) != 0 {
            return None;
        }
        return Some(dt_secs * 2.0);
    }
    if (*anim_tick & 3) != 0 {
        return None;
    }
    Some(dt_secs * 4.0)
}

/// Pure-Rust hysteresis shadow-casting state for all non-ragdolled NPCs (Showcase, Landmark,
/// and PathPedestrian): crisp shadows within `36 m`, culled past `42 m`, always ON while ragdolled.
fn compute_npc_shadow_enabled(
    currently_enabled: bool,
    is_ragdolled: bool,
    ferret_dist_sq: f32,
) -> bool {
    if is_ragdolled {
        return true;
    }
    if !ferret_dist_sq.is_finite() {
        return false;
    }
    if ferret_dist_sq <= NPC_SHADOW_ENABLE_DIST_M * NPC_SHADOW_ENABLE_DIST_M {
        true
    } else if ferret_dist_sq >= NPC_SHADOW_DISABLE_DIST_M * NPC_SHADOW_DISABLE_DIST_M {
        false
    } else {
        currently_enabled
    }
}

/// Pure-Rust hysteresis visibility culling outside an NPC's `visibility_range_end` (`+5 m` show /
/// `+15 m` hide margin) so far Showcase/Landmark NPCs incur zero RenderingServer skinning or
/// frustum traversal across distant biomes, with zero pop-in.
fn compute_npc_visible(
    currently_visible: bool,
    is_ragdolled: bool,
    ferret_dist_sq: f32,
    vis_range_m: f32,
) -> bool {
    if is_ragdolled || !ferret_dist_sq.is_finite() || !vis_range_m.is_finite() || vis_range_m <= 0.0
    {
        return true;
    }
    let show_r = vis_range_m + NPC_VIS_SHOW_MARGIN_M;
    let hide_r = vis_range_m + NPC_VIS_HIDE_MARGIN_M;
    if ferret_dist_sq <= show_r * show_r {
        true
    } else if ferret_dist_sq >= hide_r * hide_r {
        false
    } else {
        currently_visible
    }
}

/// Pure-Rust dry-shore fallback for ragdoll recovery so NPCs flung into deep ocean/water recover
/// cleanly to dry ground instead of walking along the seabed.
fn resolve_dry_recovery_pos(
    recover_xz: [f32; 2],
    recover_gy: f32,
    home_pos: [f32; 3],
    home_gy: f32,
    sea_level: f32,
) -> [f32; 3] {
    let rec_ok = recover_xz[0].is_finite() && recover_xz[1].is_finite() && recover_gy.is_finite();
    if rec_ok && recover_gy >= sea_level - RECOVER_WATER_MARGIN_M {
        return [recover_xz[0], recover_gy, recover_xz[1]];
    }
    if arr_is_finite(home_pos) {
        let safe_y = if home_gy.is_finite() {
            home_pos[1].max(home_gy).max(sea_level)
        } else {
            home_pos[1].max(sea_level)
        };
        return [home_pos[0], safe_y, home_pos[2]];
    }
    if rec_ok {
        [recover_xz[0], sea_level, recover_xz[1]]
    } else {
        [0.0, sea_level, 0.0]
    }
}

/// Pure-Rust directional cone ragdoll launch velocity for an NPC target inside `(origin, dir, range_m, half_angle_cos)`.
fn compute_npc_cone_kick(
    origin: [f32; 3],
    dir: [f32; 3],
    target_pos: [f32; 3],
    range_m: f32,
    half_angle_cos: f32,
    power: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(origin)
        || !arr_is_finite(target_pos)
        || !range_m.is_finite()
        || range_m <= 0.0
        || !half_angle_cos.is_finite()
        || !power.is_finite()
        || power <= 0.0
    {
        return None;
    }
    let axis = arr_normalize_opt(dir)?;
    let diff = arr_sub(target_pos, origin);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > range_m * range_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    let ang_falloff = if dist > 0.05 {
        let cos_theta = arr_dot(diff, axis) / dist;
        if cos_theta < half_angle_cos {
            return None;
        }
        let span = (1.0 - half_angle_cos).max(1e-3);
        0.55 + 0.45 * ((cos_theta - half_angle_cos) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let dist_falloff = (1.0 - dist / (range_m * 1.35)).clamp(0.42, 1.0);
    let launch_dir = arr_normalize_opt([axis[0], axis[1] + ABILITY_CONE_LIFT_BIAS, axis[2]])
        .unwrap_or([0.0, 1.0, 0.0]);
    let speed = power * dist_falloff * ang_falloff;
    Some(clamp_vec3_len(
        [
            launch_dir[0] * speed,
            launch_dir[1] * speed,
            launch_dir[2] * speed,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pure-Rust cylinder-beam ragdoll launch velocity for an NPC target intersecting `(origin, dir, range_m, radius_m)`.
fn compute_npc_beam_kick(
    origin: [f32; 3],
    dir: [f32; 3],
    target_pos: [f32; 3],
    range_m: f32,
    radius_m: f32,
    power: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(origin)
        || !arr_is_finite(target_pos)
        || !range_m.is_finite()
        || range_m <= 0.0
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !power.is_finite()
        || power <= 0.0
    {
        return None;
    }
    let axis = arr_normalize_opt(dir)?;
    let diff = arr_sub(target_pos, origin);
    let along = arr_dot(diff, axis);
    if !along.is_finite() || along < -radius_m * 0.25 || along > range_m {
        return None;
    }
    let clamped_t = along.clamp(0.0, range_m);
    let closest = [
        origin[0] + axis[0] * clamped_t,
        origin[1] + axis[1] * clamped_t,
        origin[2] + axis[2] * clamped_t,
    ];
    let perp = arr_sub(target_pos, closest);
    let perp_sq = arr_dot(perp, perp);
    if !perp_sq.is_finite() || perp_sq > radius_m * radius_m {
        return None;
    }
    let perp_dist = perp_sq.sqrt();
    let rad_falloff = (1.0 - perp_dist / radius_m).clamp(0.40, 1.0);
    let len_falloff = (1.0 - (clamped_t / range_m) * 0.30).clamp(0.70, 1.0);
    let outward = if perp_dist > 0.04 {
        [perp[0] / perp_dist, perp[1] / perp_dist, perp[2] / perp_dist]
    } else {
        [0.0; 3]
    };
    let launch_dir = arr_normalize_opt([
        axis[0] + outward[0] * ABILITY_BEAM_OUTWARD_BIAS,
        axis[1] + outward[1] * ABILITY_BEAM_OUTWARD_BIAS + ABILITY_BEAM_LIFT_BIAS,
        axis[2] + outward[2] * ABILITY_BEAM_OUTWARD_BIAS,
    ])
    .unwrap_or(axis);
    let speed = power * rad_falloff * len_falloff;
    Some(clamp_vec3_len(
        [
            launch_dir[0] * speed,
            launch_dir[1] * speed,
            launch_dir[2] * speed,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pure-Rust Zero-G bubble buoyant velocity step for an active NPC ragdoll body.
fn compute_npc_zero_g_vel(
    center: [f32; 3],
    body_pos: [f32; 3],
    cur_vel: [f32; 3],
    radius_m: f32,
    lift_mps2: f32,
    dt: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(center)
        || !arr_is_finite(body_pos)
        || !arr_is_finite(cur_vel)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !lift_mps2.is_finite()
        || !dt.is_finite()
        || dt <= 0.0
    {
        return None;
    }
    let diff = arr_sub(body_pos, center);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let safe_dt = dt.clamp(0.0, 0.1);
    let dist = dist_sq.sqrt();
    let falloff = (1.0 - dist / radius_m).clamp(0.25, 1.0);

    let excess_lift = (lift_mps2 - ZERO_G_NPC_GRAVITY_COMP_MPS2).max(0.0);
    let base_comp = lift_mps2.min(ZERO_G_NPC_GRAVITY_COMP_MPS2).max(0.0);
    let rise_headroom =
        (1.0 - (cur_vel[1] / ZERO_G_NPC_MAX_RISE_SPEED_MPS).max(0.0)).clamp(0.0, 1.0);
    let next_vy = if cur_vel[1] > ZERO_G_NPC_MAX_RISE_SPEED_MPS {
        cur_vel[1]
            + (ZERO_G_NPC_MAX_RISE_SPEED_MPS - cur_vel[1]) * (2.5 * safe_dt).clamp(0.0, 1.0)
    } else {
        cur_vel[1] + (base_comp + excess_lift * rise_headroom) * falloff * safe_dt
    };

    let h_dist = diff[0].hypot(diff[2]);
    let (swirl_x, swirl_z) = if h_dist > 0.15 {
        (-diff[2] / h_dist, diff[0] / h_dist)
    } else {
        (0.0, 0.0)
    };
    let h_damp = (1.0 - ZERO_G_NPC_HORIZ_DAMP_PER_S * safe_dt).clamp(0.75, 1.0);
    let next_vx = cur_vel[0] * h_damp + swirl_x * ZERO_G_NPC_SWIRL_ACCEL_MPS2 * falloff * safe_dt;
    let next_vz = cur_vel[2] * h_damp + swirl_z * ZERO_G_NPC_SWIRL_ACCEL_MPS2 * falloff * safe_dt;
    Some(clamp_vec3_len(
        [next_vx, next_vy, next_vz],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pure-Rust MagnetPack orbital swirl / Hypno-Dook inward pull velocity for an NPC.
fn compute_npc_magnet_vel(
    center: [f32; 3],
    npc_pos: [f32; 3],
    cur_vel: [f32; 3],
    radius_m: f32,
    pull_speed: f32,
    orbit_speed: f32,
    dt: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(center)
        || !arr_is_finite(npc_pos)
        || !arr_is_finite(cur_vel)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !pull_speed.is_finite()
        || !orbit_speed.is_finite()
        || !dt.is_finite()
        || dt <= 0.0
    {
        return None;
    }
    let diff = arr_sub(npc_pos, center);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let safe_dt = dt.clamp(0.0, 0.1);
    let h_dist = diff[0].hypot(diff[2]);
    let (rx, rz) = if h_dist > 0.05 {
        (diff[0] / h_dist, diff[2] / h_dist)
    } else {
        (1.0, 0.0)
    };
    let (tx, tz) = (-rz, rx);

    let orbit_ring_m = if orbit_speed.abs() > 1e-3 {
        (radius_m * 0.28).clamp(2.0, 3.6)
    } else {
        1.5
    };
    let radial_err = h_dist - orbit_ring_m;
    let radial_speed = if radial_err > 0.0 {
        -(radial_err / orbit_ring_m.max(1.0)).clamp(0.35, 1.0) * pull_speed
    } else {
        (-radial_err / orbit_ring_m.max(1.0)).clamp(0.0, 0.40) * pull_speed
    };

    let target_y = center[1] + MAGNET_NPC_ORBIT_HEIGHT_OFFSET_M;
    let desired_vy = ((target_y - npc_pos[1]) * 3.0).clamp(-5.0, 8.5);
    let desired = [
        rx * radial_speed + tx * orbit_speed,
        desired_vy,
        rz * radial_speed + tz * orbit_speed,
    ];
    let alpha = (1.0 - (-MAGNET_NPC_VEL_BLEND_RATE_PER_S * safe_dt).exp()).clamp(0.0, 1.0);
    let blended = [
        cur_vel[0] + (desired[0] - cur_vel[0]) * alpha,
        cur_vel[1] + (desired[1] - cur_vel[1]) * alpha,
        cur_vel[2] + (desired[2] - cur_vel[2]) * alpha,
    ];
    Some(clamp_vec3_len(blended, RAGDOLL_MAX_SPEED_MPS))
}

/// Pure-Rust front-cone distance score for GrapplePlunger NPC targeting.
fn npc_plunger_cone_dist_sq(
    origin: [f32; 3],
    axis: [f32; 3],
    target_pos: [f32; 3],
    range_m: f32,
) -> Option<f32> {
    if !arr_is_finite(target_pos) {
        return None;
    }
    let diff = arr_sub(target_pos, origin);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > range_m * range_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    if dist <= 0.05 {
        return Some(dist_sq);
    }
    let cos_theta = arr_dot(diff, axis) / dist;
    let min_cos = if dist <= PLUNGER_NPC_POINT_BLANK_M {
        0.0
    } else {
        PLUNGER_NPC_CONE_HALF_ANGLE_COS
    };
    (cos_theta >= min_cos).then_some(dist_sq)
}

/// Pure-Rust yank velocity pulling an NPC from `hit_pos` back toward `origin` with an upward arc.
fn compute_npc_yank_vel(origin: [f32; 3], hit_pos: [f32; 3], pull_speed: f32) -> [f32; 3] {
    let to_origin = arr_sub(origin, hit_pos);
    let base_dir = arr_normalize_opt(to_origin).unwrap_or([0.0, 1.0, 0.0]);
    let launch_dir = arr_normalize_opt([
        base_dir[0],
        base_dir[1] + PLUNGER_NPC_YANK_LIFT_BIAS,
        base_dir[2],
    ])
    .unwrap_or([0.0, 1.0, 0.0]);
    let safe_speed = if pull_speed.is_finite() {
        pull_speed.max(0.0)
    } else {
        0.0
    };
    clamp_vec3_len(
        [
            launch_dir[0] * safe_speed,
            launch_dir[1] * safe_speed,
            launch_dir[2] * safe_speed,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    )
}

/// Pure-Rust cylinder inclusion test `(origin, dir, range_m, radius_m)` for Shrink Ray NPC hits.
fn npc_point_inside_beam(
    origin: [f32; 3],
    dir: [f32; 3],
    point: [f32; 3],
    range_m: f32,
    radius_m: f32,
) -> bool {
    if !arr_is_finite(origin)
        || !arr_is_finite(point)
        || !range_m.is_finite()
        || range_m <= 0.0
        || !radius_m.is_finite()
        || radius_m <= 0.0
    {
        return false;
    }
    let Some(axis) = arr_normalize_opt(dir) else {
        return false;
    };
    let diff = arr_sub(point, origin);
    let along = arr_dot(diff, axis);
    if !along.is_finite() || along < -radius_m * 0.25 || along > range_m {
        return false;
    }
    let clamped_t = along.clamp(0.0, range_m);
    let closest = [
        origin[0] + axis[0] * clamped_t,
        origin[1] + axis[1] * clamped_t,
        origin[2] + axis[2] * clamped_t,
    ];
    let perp = arr_sub(point, closest);
    let perp_sq = arr_dot(perp, perp);
    perp_sq.is_finite() && perp_sq <= radius_m * radius_m
}

/// Pure-Rust segment vs. sphere hit test for sticky projectile impacts against NPCs.
fn npc_segment_sphere_hit(
    start: [f32; 3],
    end: [f32; 3],
    center: [f32; 3],
    hit_radius_m: f32,
) -> Option<(f32, [f32; 3])> {
    if !arr_is_finite(start)
        || !arr_is_finite(end)
        || !arr_is_finite(center)
        || !hit_radius_m.is_finite()
        || hit_radius_m <= 0.0
    {
        return None;
    }
    let seg = arr_sub(end, start);
    let seg_len_sq = arr_dot(seg, seg);
    let t = if seg_len_sq > 1.0e-8 && seg_len_sq.is_finite() {
        (arr_dot(arr_sub(center, start), seg) / seg_len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = [
        start[0] + seg[0] * t,
        start[1] + seg[1] * t,
        start[2] + seg[2] * t,
    ];
    let delta = arr_sub(closest, center);
    let dist_sq = arr_dot(delta, delta);
    if !dist_sq.is_finite() || dist_sq > hit_radius_m * hit_radius_m {
        return None;
    }
    Some((t, closest))
}

/// Pure-Rust Banana Peel slip ragdoll launch velocity sending an NPC flying feet-first.
fn compute_npc_slip_kick(
    peel_pos: [f32; 3],
    npc_pos: [f32; 3],
    walk_dir: [f32; 3],
    radius_m: f32,
    launch_power: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(peel_pos)
        || !arr_is_finite(npc_pos)
        || !arr_is_finite(walk_dir)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !launch_power.is_finite()
        || launch_power <= 0.0
    {
        return None;
    }
    let diff = arr_sub(npc_pos, peel_pos);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let horiz_walk = [walk_dir[0], 0.0, walk_dir[2]];
    let horiz_away = [diff[0], 0.0, diff[2]];
    let slip_dir = arr_normalize_opt(horiz_walk)
        .or_else(|| arr_normalize_opt(horiz_away))
        .unwrap_or([0.0, 0.0, -1.0]);
    let launch_dir = arr_normalize_opt([slip_dir[0], NPC_SLIP_UP_LIFT_BIAS, slip_dir[2]])
        .unwrap_or([0.0, 1.0, 0.0]);
    Some(clamp_vec3_len(
        [
            launch_dir[0] * launch_power,
            launch_dir[1] * launch_power,
            launch_dir[2] * launch_power,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pure-Rust shrink timer and smooth scale interpolation for shrunken NPCs; returns `true` on change.
fn step_npc_shrink_scale(
    timer_secs: &mut f32,
    visual_scale: &mut f32,
    target_scale: f32,
    dt: f32,
) -> bool {
    if !dt.is_finite() || dt <= 0.0 {
        return false;
    }
    let prev = *visual_scale;
    if *timer_secs > 0.0 {
        *timer_secs = (*timer_secs - dt).max(0.0);
        let safe_target = target_scale.clamp(NPC_SHRINK_MIN_SCALE, 1.0);
        let alpha = (NPC_SHRINK_APPLY_RATE_PER_S * dt).clamp(0.0, 1.0);
        *visual_scale += (safe_target - *visual_scale) * alpha;
        if (*visual_scale - safe_target).abs() < 0.002 {
            *visual_scale = safe_target;
        }
    } else if (*visual_scale - 1.0).abs() > 0.001 {
        let alpha = (NPC_SHRINK_RESTORE_RATE_PER_S * dt).clamp(0.0, 1.0);
        *visual_scale += (1.0 - *visual_scale) * alpha;
        if (*visual_scale - 1.0).abs() < 0.004 {
            *visual_scale = 1.0;
        }
    }
    (*visual_scale - prev).abs() > 1.0e-5
}

/// Pure-Rust per-tick disco dance pose delta (`yaw_delta_rad`, vertical hop, funky torso roll).
#[derive(Debug, Clone, Copy, PartialEq)]
struct DiscoDanceStep {
    yaw_delta_rad: f32,
    bounce_y_m: f32,
    roll_rad: f32,
}

fn compute_disco_dance_step(phase: f32, dt: f32) -> DiscoDanceStep {
    if !phase.is_finite() || !dt.is_finite() || dt <= 0.0 {
        return DiscoDanceStep {
            yaw_delta_rad: 0.0,
            bounce_y_m: 0.0,
            roll_rad: 0.0,
        };
    }
    let beat = (phase * NPC_DISCO_BEAT_HZ * TAU).sin().abs();
    let yaw_rate = NPC_DISCO_SPIN_BASE_RAD_S + NPC_DISCO_SPIN_SWAY_RAD_S * (phase * 1.6).sin();
    let roll = (phase * NPC_DISCO_BEAT_HZ * PI).sin() * NPC_DISCO_ROLL_AMP_RAD;
    DiscoDanceStep {
        yaw_delta_rad: yaw_rate * dt,
        bounce_y_m: beat * NPC_DISCO_BOUNCE_AMP_M,
        roll_rad: roll,
    }
}

/// Pure-Rust forward-cone distance check returning squared distance if `target_pos` is inside cone.
fn npc_cone_target_dist_sq(
    origin: [f32; 3],
    axis: [f32; 3],
    target_pos: [f32; 3],
    range_m: f32,
    half_angle_cos: f32,
) -> Option<f32> {
    if !arr_is_finite(origin)
        || !arr_is_finite(target_pos)
        || !range_m.is_finite()
        || range_m <= 0.0
        || !half_angle_cos.is_finite()
    {
        return None;
    }
    let diff = arr_sub(target_pos, origin);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > range_m * range_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    if dist <= 0.05 {
        return Some(dist_sq);
    }
    let cos_theta = arr_dot(diff, axis) / dist;
    (cos_theta >= half_angle_cos).then_some(dist_sq)
}

/// Zero-allocation sorted top-K insertion into a stack buffer ordered by ascending `dist_sq`.
fn insert_nearest_npc_candidate(
    buf: &mut [(f32, u64)],
    len: &mut usize,
    cap: usize,
    dist_sq: f32,
    id: u64,
) {
    let limit = cap.min(buf.len());
    if limit == 0 || !dist_sq.is_finite() {
        return;
    }
    if *len >= limit && dist_sq >= buf[limit - 1].0 {
        return;
    }
    let mut insert_at = (*len).min(limit - 1);
    while insert_at > 0 && dist_sq < buf[insert_at - 1].0 {
        if insert_at < limit {
            buf[insert_at] = buf[insert_at - 1];
        }
        insert_at -= 1;
    }
    buf[insert_at] = (dist_sq, id);
    if *len < limit {
        *len += 1;
    }
}

/// Pure-Rust Cryo-Breath low-arc curling slide velocity for an NPC inside `(origin, dir, range_m, half_angle_cos)`.
fn compute_npc_cryo_slide_kick(
    origin: [f32; 3],
    dir: [f32; 3],
    target_pos: [f32; 3],
    range_m: f32,
    half_angle_cos: f32,
    slide_power: f32,
) -> Option<[f32; 3]> {
    if !slide_power.is_finite() || slide_power < 0.0 {
        return None;
    }
    let axis = arr_normalize_opt(dir)?;
    let dist_sq = npc_cone_target_dist_sq(origin, axis, target_pos, range_m, half_angle_cos)?;
    let dist = dist_sq.sqrt();
    let dist_falloff = (1.0 - dist / (range_m * 1.4)).clamp(0.45, 1.0);
    let launch_dir = arr_normalize_opt([axis[0], axis[1] + CRYO_NPC_SLIDE_LIFT_BIAS, axis[2]])
        .unwrap_or([0.0, 1.0, 0.0]);
    let speed = slide_power.max(2.0) * dist_falloff;
    Some(clamp_vec3_len(
        [
            launch_dir[0] * speed,
            launch_dir[1] * speed,
            launch_dir[2] * speed,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pure-Rust smooth velocity pull toward `target_pos` for Psi-Crane, Bubble Lift, and Katamari.
fn compute_npc_hover_vel(
    cur_pos: [f32; 3],
    cur_vel: [f32; 3],
    target_pos: [f32; 3],
    pull_gain: f32,
    time_scale: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(cur_pos)
        || !arr_is_finite(cur_vel)
        || !arr_is_finite(target_pos)
        || !pull_gain.is_finite()
        || pull_gain <= 0.0
    {
        return None;
    }
    let safe_scale = sanitize_time_scale(time_scale);
    let max_speed = NPC_HOVER_MAX_SPEED_MPS.min(RAGDOLL_MAX_SPEED_MPS) * safe_scale;
    let diff = arr_sub(target_pos, cur_pos);
    let desired = clamp_vec3_len(
        [
            diff[0] * pull_gain * safe_scale,
            diff[1] * pull_gain * safe_scale,
            diff[2] * pull_gain * safe_scale,
        ],
        max_speed,
    );
    let blend_rate = (NPC_HOVER_VEL_BLEND_RATE_PER_S * safe_scale).max(2.0);
    let alpha = (1.0 - (-blend_rate * FIXED_PHYSICS_DT_SECS).exp()).clamp(0.0, 1.0);
    let grav_comp = NPC_HOVER_GRAVITY_COMP_MPS2 * safe_scale * safe_scale * FIXED_PHYSICS_DT_SECS;
    let blended = [
        cur_vel[0] + (desired[0] - cur_vel[0]) * alpha,
        cur_vel[1] + (desired[1] - cur_vel[1]) * alpha + grav_comp,
        cur_vel[2] + (desired[2] - cur_vel[2]) * alpha,
    ];
    Some(clamp_vec3_len(blended, RAGDOLL_MAX_SPEED_MPS * safe_scale))
}

/// Pure-Rust portal crossing check returning `(world_translation_delta, dest_portal_pos)`
/// preserving vertical height offset relative to the entered portal.
fn compute_npc_portal_delta(
    check_pos: [f32; 3],
    portal_a: [f32; 3],
    portal_b: [f32; 3],
    radius_m: f32,
) -> Option<([f32; 3], [f32; 3])> {
    if !arr_is_finite(check_pos)
        || !arr_is_finite(portal_a)
        || !arr_is_finite(portal_b)
        || !radius_m.is_finite()
        || radius_m <= 0.0
    {
        return None;
    }
    let da = arr_sub(check_pos, portal_a);
    let db = arr_sub(check_pos, portal_b);
    let da_sq = arr_dot(da, da);
    let db_sq = arr_dot(db, db);
    let r_sq = radius_m * radius_m;
    let (src, dst) = if da_sq <= r_sq && db_sq <= r_sq {
        if da_sq <= db_sq {
            (portal_a, portal_b)
        } else {
            (portal_b, portal_a)
        }
    } else if da_sq <= r_sq {
        (portal_a, portal_b)
    } else if db_sq <= r_sq {
        (portal_b, portal_a)
    } else {
        return None;
    };
    let delta = [dst[0] - check_pos[0], dst[1] - src[1], dst[2] - check_pos[2]];
    Some((delta, dst))
}

/// Pure-Rust Snap-Brick *YOWCH!* high-hop topple kick velocity for an NPC stepping on bricks.
fn compute_npc_brick_yowch_kick(
    brick_pos: [f32; 3],
    npc_pos: [f32; 3],
    walk_dir: [f32; 3],
    radius_m: f32,
    hop_power: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(brick_pos)
        || !arr_is_finite(npc_pos)
        || !arr_is_finite(walk_dir)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !hop_power.is_finite()
        || hop_power <= 0.0
    {
        return None;
    }
    let diff = arr_sub(npc_pos, brick_pos);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let horiz_away = [diff[0], 0.0, diff[2]];
    let horiz_walk = [walk_dir[0], 0.0, walk_dir[2]];
    let recoil_dir = arr_normalize_opt(horiz_away)
        .or_else(|| arr_normalize_opt(horiz_walk))
        .unwrap_or([0.0, 0.0, -1.0]);
    let launch_dir = arr_normalize_opt([
        recoil_dir[0] * 0.55,
        NPC_BRICK_YOWCH_UP_BIAS,
        recoil_dir[2] * 0.55,
    ])
    .unwrap_or([0.0, 1.0, 0.0]);
    Some(clamp_vec3_len(
        [
            launch_dir[0] * hop_power,
            launch_dir[1] * hop_power,
            launch_dir[2] * hop_power,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pure-Rust per-tick Shoelace-Bandit stiff-legged potato-sack hop delta.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ShoelaceHopStep {
    hop_y_m: f32,
    forward_step_m: f32,
    pitch_rad: f32,
    roll_rad: f32,
}

fn compute_shoelace_hop_step(phase: f32, dt: f32) -> ShoelaceHopStep {
    if !phase.is_finite() || !dt.is_finite() || dt <= 0.0 {
        return ShoelaceHopStep {
            hop_y_m: 0.0,
            forward_step_m: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        };
    }
    let cycle = (phase * SHOELACE_HOP_FREQ_HZ).fract();
    let hop_arc = if cycle < 0.72 {
        (cycle / 0.72 * PI).sin()
    } else {
        0.0
    };
    let forward_mult = if cycle < 0.72 { 1.0 } else { 0.05 };
    let roll = (phase * SHOELACE_HOP_FREQ_HZ * PI).sin() * SHOELACE_HOP_ROLL_RAD;
    ShoelaceHopStep {
        hop_y_m: hop_arc * SHOELACE_HOP_HEIGHT_M,
        forward_step_m: SHOELACE_HOP_SPEED_MPS * forward_mult * dt,
        pitch_rad: SHOELACE_HOP_PITCH_RAD * (0.45 + 0.55 * hop_arc),
        roll_rad: roll,
    }
}

/// Outcome of one Red-Dot Cat-Eye chase tick (`Chase` sprint or `Dive` ragdoll within `1.4 m`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum RedDotStep {
    Chase {
        next_xz: [f32; 2],
        dir_xz: [f32; 2],
        speed_mps: f32,
    },
    Dive {
        launch_vel: [f32; 3],
    },
}

fn compute_red_dot_step(
    npc_pos: [f32; 3],
    target_pos: [f32; 3],
    is_chicken: bool,
    dt: f32,
) -> RedDotStep {
    let dx = target_pos[0] - npc_pos[0];
    let dz = target_pos[2] - npc_pos[2];
    let dist_xz = dx.hypot(dz);
    let dir_xz = if dist_xz > 1.0e-4 && dist_xz.is_finite() {
        [dx / dist_xz, dz / dist_xz]
    } else {
        [0.0, -1.0]
    };
    if !dist_xz.is_finite() || dist_xz <= RED_DOT_DIVE_RADIUS_M {
        let launch_vel = clamp_vec3_len(
            [
                dir_xz[0] * RED_DOT_DIVE_SPEED_MPS,
                RED_DOT_DIVE_UP_MPS,
                dir_xz[1] * RED_DOT_DIVE_SPEED_MPS,
            ],
            RAGDOLL_MAX_SPEED_MPS,
        );
        return RedDotStep::Dive { launch_vel };
    }
    let speed = if is_chicken {
        RED_DOT_CHICKEN_CHASE_SPEED_MPS
    } else {
        RED_DOT_CHASE_SPEED_MPS
    };
    let step = (speed * dt.max(0.0)).min(dist_xz);
    RedDotStep::Chase {
        next_xz: [npc_pos[0] + dir_xz[0] * step, npc_pos[2] + dir_xz[1] * step],
        dir_xz,
        speed_mps: speed,
    }
}

/// Pure-Rust negative/buoyant gravity scale for a ragdolled NPC lifted by `1..=5` helium balloons.
fn compute_npc_balloon_gravity_scale(balloon_count: u8) -> f32 {
    if balloon_count == 0 {
        return 1.0;
    }
    let clamped = balloon_count.min(NPC_MAX_BALLOONS);
    (NPC_BALLOON_BASE_GRAVITY_SCALE
        + NPC_BALLOON_PER_EXTRA_GRAVITY_SCALE * (clamped - 1) as f32)
        .clamp(-0.80, -0.14)
}

/// Pure-Rust canonical ragdoll gravity scale incorporating active helium balloons and time dilation.
fn effective_npc_ragdoll_gravity_scale(
    balloon_count: u8,
    balloon_timer_secs: f32,
    time_scale: f32,
) -> f32 {
    let base_grav = if balloon_count > 0 && balloon_timer_secs > 0.0 {
        compute_npc_balloon_gravity_scale(balloon_count)
    } else {
        1.0
    };
    gravity_scale_for_time_dilation(base_grav, time_scale)
}

/// Pure-Rust pancake flatten timer and smooth Y-scale interpolation (`0.20` -> `1.0`); returns
/// `true` when `current_y_scale` changed.
fn step_npc_flatten_y_scale(
    timer_secs: &mut f32,
    current_y_scale: &mut f32,
    dt: f32,
) -> bool {
    if !dt.is_finite() || dt <= 0.0 {
        return false;
    }
    let prev = *current_y_scale;
    if *timer_secs > 0.0 {
        *timer_secs = (*timer_secs - dt).max(0.0);
        let alpha = (NPC_FLATTEN_APPLY_RATE_PER_S * dt).clamp(0.0, 1.0);
        *current_y_scale += (NPC_FLATTEN_TARGET_Y_SCALE - *current_y_scale) * alpha;
        if (*current_y_scale - NPC_FLATTEN_TARGET_Y_SCALE).abs() < 0.002 {
            *current_y_scale = NPC_FLATTEN_TARGET_Y_SCALE;
        }
    } else if (*current_y_scale - 1.0).abs() > 0.001 {
        let alpha = (NPC_FLATTEN_RESTORE_RATE_PER_S * dt).clamp(0.0, 1.0);
        *current_y_scale += (1.0 - *current_y_scale) * alpha;
        if (*current_y_scale - 1.0).abs() < 0.004 {
            *current_y_scale = 1.0;
        }
    }
    (*current_y_scale - prev).abs() > 1.0e-5
}

/// Pure-Rust per-tick dizzy Wi-Fi jammer blind spin delta.
#[derive(Debug, Clone, Copy, PartialEq)]
struct WifiSpinStep {
    yaw_delta_rad: f32,
    drift_step_m: f32,
    pitch_rad: f32,
    roll_rad: f32,
}

fn compute_wifi_spin_step(phase: f32, dt: f32) -> WifiSpinStep {
    if !phase.is_finite() || !dt.is_finite() || dt <= 0.0 {
        return WifiSpinStep {
            yaw_delta_rad: 0.0,
            drift_step_m: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        };
    }
    WifiSpinStep {
        yaw_delta_rad: WIFI_SPIN_YAW_RATE_RAD_S * dt,
        drift_step_m: WIFI_SPIN_DRIFT_SPEED_MPS * dt,
        pitch_rad: (phase * 7.0).sin() * WIFI_SPIN_TILT_RAD * 0.65,
        roll_rad: (phase * 9.5).cos() * WIFI_SPIN_TILT_RAD,
    }
}

/// Pure-Rust startled Snooze-Alarm vertical rocket-wake ragdoll launch velocity.
fn compute_snooze_wake_launch_vel(walk_dir: [f32; 3], launch_y_mps: f32) -> [f32; 3] {
    let safe_y = if launch_y_mps.is_finite() {
        launch_y_mps.max(2.0)
    } else {
        8.0
    };
    let horiz = arr_normalize_opt([walk_dir[0], 0.0, walk_dir[2]]).unwrap_or([0.0, 0.0, -1.0]);
    clamp_vec3_len(
        [
            horiz[0] * SNOOZE_WAKE_HORIZ_SCATTER_MPS,
            safe_y,
            horiz[2] * SNOOZE_WAKE_HORIZ_SCATTER_MPS,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    )
}

/// Pure-Rust 2.2x hyper-caffeinated jittery sprint step (`next_xz`, `dir_xz`, `speed_mps`, `roll_rad`).
fn compute_espresso_hyper_step(
    pos: [f32; 3],
    home_pos: [f32; 3],
    walk_dir: [f32; 3],
    phase: f32,
    is_chicken: bool,
    dt: f32,
) -> ([f32; 2], [f32; 2], f32, f32) {
    let base_speed = if is_chicken {
        CHICKEN_PANIC_SPEED_MPS
    } else {
        PANIC_SPEED_MPS
    };
    let speed = base_speed * ESPRESSO_SPEED_MULT;
    let safe_dt = if dt.is_finite() && dt > 0.0 {
        dt.clamp(0.0, 0.1)
    } else {
        0.0
    };
    let to_home_x = home_pos[0] - pos[0];
    let to_home_z = home_pos[2] - pos[2];
    let home_dist_sq = to_home_x * to_home_x + to_home_z * to_home_z;
    let base_dir = if home_dist_sq > ESPRESSO_HOME_LEASH_M * ESPRESSO_HOME_LEASH_M {
        arr_normalize_opt([to_home_x, 0.0, to_home_z]).unwrap_or([0.0, 0.0, -1.0])
    } else {
        arr_normalize_opt([walk_dir[0], 0.0, walk_dir[2]]).unwrap_or([0.0, 0.0, -1.0])
    };
    let jitter_ang = (phase * 11.5).sin() * ESPRESSO_JITTER_YAW_RAD_S * safe_dt;
    let (s, c) = jitter_ang.sin_cos();
    let dir_x = base_dir[0] * c - base_dir[2] * s;
    let dir_z = base_dir[0] * s + base_dir[2] * c;
    let norm = dir_x.hypot(dir_z).max(1.0e-4);
    let dir_xz = [dir_x / norm, dir_z / norm];
    let next_xz = [
        pos[0] + dir_xz[0] * speed * safe_dt,
        pos[2] + dir_xz[1] * speed * safe_dt,
    ];
    let roll_rad = (phase * 22.0).sin() * ESPRESSO_JITTER_ROLL_RAD;
    (next_xz, dir_xz, speed, roll_rad)
}

/// Pure-Rust VIP queue slot world position along `center + dir * (slot * spacing)`.
fn compute_vip_queue_anchor(center: [f32; 3], dir: [f32; 3], slot: usize) -> [f32; 3] {
    let axis = arr_normalize_opt([dir[0], 0.0, dir[2]]).unwrap_or([0.0, 0.0, 1.0]);
    let offset = (slot as f32) * VIP_QUEUE_SLOT_SPACING_M;
    [
        center[0] + axis[0] * offset,
        center[1],
        center[2] + axis[2] * offset,
    ]
}

/// Outcome of one VIP queue marching step.
#[derive(Debug, Clone, Copy, PartialEq)]
enum VipQueueStep {
    Walking {
        next_xz: [f32; 2],
        dir_xz: [f32; 2],
        speed_mps: f32,
    },
    Waiting,
}

fn compute_vip_queue_step(npc_pos: [f32; 3], anchor: [f32; 3], dt: f32) -> VipQueueStep {
    let dx = anchor[0] - npc_pos[0];
    let dz = anchor[2] - npc_pos[2];
    let dist = dx.hypot(dz);
    if !dist.is_finite() || dist <= VIP_QUEUE_ARRIVE_RADIUS_M {
        return VipQueueStep::Waiting;
    }
    let dir_xz = [dx / dist, dz / dist];
    let step = (VIP_QUEUE_WALK_SPEED_MPS * dt.max(0.0)).min(dist);
    VipQueueStep::Walking {
        next_xz: [npc_pos[0] + dir_xz[0] * step, npc_pos[2] + dir_xz[1] * step],
        dir_xz,
        speed_mps: VIP_QUEUE_WALK_SPEED_MPS,
    }
}

/// Pure-Rust per-tick pie-blind erratic stumbling delta.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PieBlindStep {
    yaw_delta_rad: f32,
    step_m: f32,
    pitch_rad: f32,
    roll_rad: f32,
}

fn compute_pie_blind_step(phase: f32, dt: f32) -> PieBlindStep {
    if !phase.is_finite() || !dt.is_finite() || dt <= 0.0 {
        return PieBlindStep {
            yaw_delta_rad: 0.0,
            step_m: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
        };
    }
    let swerve = ((phase * 3.7).sin() + 0.55 * (phase * 8.1).cos()) * PIE_BLIND_SWERVE_RAD_S;
    PieBlindStep {
        yaw_delta_rad: swerve * dt,
        step_m: PIE_BLIND_WALK_SPEED_MPS * dt,
        pitch_rad: PIE_BLIND_PITCH_RAD * (0.5 + 0.5 * (phase * 6.5).sin().abs()),
        roll_rad: (phase * 7.8).sin() * PIE_BLIND_ROLL_RAD,
    }
}

/// Outcome of one Pinata Candy Scramble tick (`Sprint` toward candy or `Pileup` ragdoll dive).
#[derive(Debug, Clone, Copy, PartialEq)]
enum CandyScrambleStep {
    Sprint {
        next_xz: [f32; 2],
        dir_xz: [f32; 2],
        speed_mps: f32,
    },
    Pileup {
        launch_vel: [f32; 3],
    },
}

fn compute_candy_scramble_step(
    npc_pos: [f32; 3],
    candy_pos: [f32; 3],
    is_chicken: bool,
    dt: f32,
) -> CandyScrambleStep {
    let dx = candy_pos[0] - npc_pos[0];
    let dz = candy_pos[2] - npc_pos[2];
    let dist_xz = dx.hypot(dz);
    let dir_xz = if dist_xz > 1.0e-4 && dist_xz.is_finite() {
        [dx / dist_xz, dz / dist_xz]
    } else {
        [0.0, -1.0]
    };
    if !dist_xz.is_finite() || dist_xz <= CANDY_PILEUP_DIVE_RADIUS_M {
        let launch_vel = clamp_vec3_len(
            [
                dir_xz[0] * CANDY_PILEUP_DIVE_SPEED_MPS,
                CANDY_PILEUP_DIVE_UP_MPS,
                dir_xz[1] * CANDY_PILEUP_DIVE_SPEED_MPS,
            ],
            RAGDOLL_MAX_SPEED_MPS,
        );
        return CandyScrambleStep::Pileup { launch_vel };
    }
    let speed = if is_chicken {
        CANDY_SCRAMBLE_CHICKEN_SPEED_MPS
    } else {
        CANDY_SCRAMBLE_SPEED_MPS
    };
    let step = (speed * dt.max(0.0)).min(dist_xz);
    CandyScrambleStep::Sprint {
        next_xz: [npc_pos[0] + dir_xz[0] * step, npc_pos[2] + dir_xz[1] * step],
        dir_xz,
        speed_mps: speed,
    }
}

/// Pure-Rust Horizon-Flipper sideways gravity initial topple velocity for a standing NPC.
fn compute_npc_sideways_gravity_init_vel(accel: [f32; 3]) -> Option<[f32; 3]> {
    let dir = arr_normalize_opt(accel)?;
    let mag = arr_dot(accel, accel).sqrt();
    if !mag.is_finite() || mag <= 1.0e-4 {
        return None;
    }
    let init_speed = (mag * 0.36).clamp(3.0, 9.5);
    Some(clamp_vec3_len(
        [
            dir[0] * init_speed,
            (dir[1] * init_speed).max(1.8),
            dir[2] * init_speed,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pure-Rust Horizon-Flipper sideways gravity velocity step for an active NPC ragdoll body.
fn compute_npc_sideways_gravity_vel(
    center: [f32; 3],
    body_pos: [f32; 3],
    cur_vel: [f32; 3],
    radius_m: f32,
    accel: [f32; 3],
    dt: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(center)
        || !arr_is_finite(body_pos)
        || !arr_is_finite(cur_vel)
        || !arr_is_finite(accel)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !dt.is_finite()
        || dt <= 0.0
    {
        return None;
    }
    let accel_dir = arr_normalize_opt(accel)?;
    let diff = arr_sub(body_pos, center);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let safe_dt = dt.clamp(0.0, 0.1);
    let dist = dist_sq.sqrt();
    let falloff = (1.0 - dist / radius_m).clamp(0.30, 1.0);
    let horiz_ratio = accel_dir[0].hypot(accel_dir[2]).clamp(0.0, 1.0);
    let counter_y = SIDEWAYS_GRAVITY_NPC_COUNTER_Y_MPS2 * horiz_ratio;
    Some(clamp_vec3_len(
        [
            cur_vel[0] + accel[0] * falloff * safe_dt,
            cur_vel[1] + (accel[1] + counter_y) * falloff * safe_dt,
            cur_vel[2] + accel[2] * falloff * safe_dt,
        ],
        RAGDOLL_MAX_SPEED_MPS,
    ))
}

/// Pooled invisible Jolt physics ragdoll rig (7 articulated bodies for humans, 1 sphere for chickens)
/// that drives the character's real sculpted `PersonRoot`/`Skeleton3D` or `chicken_mesh` directly.
pub struct NpcRagdoll {
    pub root: Gd<Node3D>,
    pub pelvis: Gd<RigidBody3D>,
    pub bodies: Vec<Gd<RigidBody3D>>,
    shapes: Vec<Gd<CollisionShape3D>>,
    pub is_chicken: bool,
    pub is_grabbed: bool,
    pub grabbed_part_idx: Option<usize>,
    pub timer: f32,
    pub gag_cooldown: f32,
    saved_freeze_lin_vels: [Vector3; HUMAN_RAGDOLL_PART_COUNT],
    saved_freeze_ang_vels: [Vector3; HUMAN_RAGDOLL_PART_COUNT],
}

/// Active runtime NPC instance rendered in the Godot scene tree.
pub struct ChaosNpc {
    pub id: u64,
    pub node: Gd<Node3D>,
    mesh_instance: Option<Gd<MeshInstance3D>>,
    shadow_enabled: bool,
    vis_culled: bool,
    pub skeleton: Option<Gd<Skeleton3D>>,
    pub role: NpcRole,
    pub person_kind: Option<PersonKind>,
    pub owner: NpcOwner,
    pub activity: NpcActivity,
    pub home_pos: Vector3,
    pub pos: Vector3,
    pub yaw: f32,
    home_yaw: f32,
    last_written_pos: Vector3,
    last_written_rot: Vector3,
    pose_dirty: bool,
    cached_district: Option<District>,
    district_sample_xz: [f32; 2],
    pub state_timer: f32,
    pub panic_timer: f32,
    panic_after_ragdoll: bool,
    pub walk_dir: Vector3,
    phase: f32,
    pub anim: PersonAnimState,
    pub smoothed_speed_mps: f32,
    pub anim_tick: u8,
    pub story_act: Option<StoryActKind>,
    pub order_march_district: bool,
    roam_prev_wp: usize,
    roam_target_wp: usize,
    roam_dwell_secs: f32,
    roam_rng: u64,
    pub shrink_timer_secs: f32,
    shrink_target_scale: f32,
    pub visual_scale: f32,
    pub disco_timer_secs: f32,
    disco_phase: f32,
    pub red_dot_timer_secs: f32,
    pub red_dot_target: Vector3,
    pub shoelace_timer_secs: f32,
    shoelace_phase: f32,
    pub cryo_timer_secs: f32,
    pub portal_cooldown_secs: f32,
    pub pinned_by_mjolnir: bool,
    pub wifi_spin_timer_secs: f32,
    pub snooze_timer_secs: f32,
    pub selfie_freeze_timer_secs: f32,
    pub espresso_timer_secs: f32,
    pub vip_queue_timer_secs: f32,
    pub vip_queue_anchor: Vector3,
    pub pie_blind_timer_secs: f32,
    pub flatten_timer_secs: f32,
    current_flatten_y_scale: f32,
    pub balloon_count: u8,
    pub balloon_timer_secs: f32,
    pub rubber_bounce_timer_secs: f32,
    pub cement_timer_secs: f32,
    pub candy_scramble_timer_secs: f32,
    pub candy_target: Vector3,
    /// True when the owning landmark unloaded while this NPC was held, so it despawns cleanly on release.
    despawn_on_release: bool,
    pub ragdoll: Option<NpcRagdoll>,
}

struct NpcAssets {
    vertex_color_lit: Gd<StandardMaterial3D>,
    person_material_set: PersonMaterialSet,
    skinned_people: [SkinnedPersonMesh; PersonKind::COUNT],
    chicken_mesh: Gd<ArrayMesh>,
    human_ragdoll_shapes: [Gd<Shape3D>; HUMAN_RAGDOLL_PART_COUNT],
    chicken_ragdoll_shape: Gd<Shape3D>,
    ragdoll_physics_mat: Gd<PhysicsMaterial>,
    ragdoll_limb_physics_mat: Gd<PhysicsMaterial>,
    cryo_ragdoll_physics_mat: Gd<PhysicsMaterial>,
    bouncy_ragdoll_physics_mat: Gd<PhysicsMaterial>,
}

fn make_collider_shape(shape: RagdollColliderShape) -> Gd<Shape3D> {
    match shape {
        RagdollColliderShape::Sphere { radius_m } => {
            let mut s = SphereShape3D::new_gd();
            s.set_radius(radius_m);
            s.upcast()
        }
        RagdollColliderShape::Capsule { radius_m, height_m } => {
            let mut c = CapsuleShape3D::new_gd();
            c.set_radius(radius_m);
            c.set_height(height_m);
            c.upcast()
        }
    }
}

impl NpcAssets {
    fn from_shared(mats: &MaterialPalette, mc: &MeshCache) -> Self {
        let person_material_set = PersonMaterialSet::new();
        let skinned_people = std::array::from_fn(|idx| {
            let mesh_set = build_person_mesh_set(PersonKind::ALL[idx]);
            person_material_set.build_skinned_person_mesh(&mesh_set)
        });
        let human_ragdoll_shapes =
            std::array::from_fn(|idx| make_collider_shape(HUMAN_RAGDOLL_PARTS[idx].shape));
        let chicken_ragdoll_shape = make_collider_shape(RagdollColliderShape::Sphere {
            radius_m: CHICKEN_RAGDOLL_RADIUS_M,
        });
        Self {
            vertex_color_lit: mats.vertex_color_lit.clone(),
            person_material_set,
            skinned_people,
            chicken_mesh: mc.npc_mesh(NpcRole::Chicken).clone(),
            human_ragdoll_shapes,
            chicken_ragdoll_shape,
            ragdoll_physics_mat: {
                let mut pm = PhysicsMaterial::new_gd();
                pm.set_bounce(RAGDOLL_BOUNCE);
                pm.set_friction(RAGDOLL_FRICTION);
                pm
            },
            ragdoll_limb_physics_mat: {
                let mut pm = PhysicsMaterial::new_gd();
                pm.set_bounce(HUMAN_RAGDOLL_LIMB_BOUNCE);
                pm.set_friction(HUMAN_RAGDOLL_LIMB_FRICTION);
                pm
            },
            cryo_ragdoll_physics_mat: {
                let mut pm = PhysicsMaterial::new_gd();
                pm.set_bounce(CRYO_NPC_BOUNCE);
                pm.set_friction(CRYO_NPC_FRICTION);
                pm
            },
            bouncy_ragdoll_physics_mat: {
                let mut pm = PhysicsMaterial::new_gd();
                pm.set_bounce(NPC_RUBBER_BOUNCE_RESTITUTION);
                pm.set_friction(NPC_RUBBER_BOUNCE_FRICTION);
                pm
            },
        }
    }

    fn person_mesh(&self, kind: PersonKind) -> &Gd<ArrayMesh> {
        &self.skinned_people[kind.index()].mesh
    }

    fn skinned_person(&self, kind: PersonKind) -> &SkinnedPersonMesh {
        &self.skinned_people[kind.index()]
    }
}

/// Canonical owner of all island pedestrians, building-roaming landmark NPCs, and pooled ragdolls.
pub struct NpcWorld {
    pub root: Gd<Node3D>,
    pub npcs: Vec<ChaosNpc>,
    id_to_index: HashMap<u64, usize>,
    human_ragdoll_pool: Vec<NpcRagdoll>,
    chicken_ragdoll_pool: Vec<NpcRagdoll>,
    scratch_recovered: Vec<usize>,
    scratch_pending_ragdolls: Vec<(usize, Vector3, f32)>,
    scratch_ped_spawn: Vec<usize>,
    scratch_ped_positions: Vec<[f32; 3]>,
    ped_sim: Option<PedestrianTrafficSim>,
    active_peds: HashSet<usize>,
    landmark_navs: HashMap<LandmarkId, BuildingInteriorNav>,
    total_roam_distance_m: f32,
    next_npc_id: u64,
    next_ragdoll_rig_id: u64,
    next_anim_seed: u64,
    time_scale: f32,
    time_frozen: bool,
    biome_moods: [BiomeMood; EPISODE_COUNT],
    story_local_acts: [Option<StoryActKind>; StoryLocalId::COUNT],
    assets: NpcAssets,
}

impl NpcWorld {
    /// Mount the `ChaosNpcs` container under `parent` using shared `MaterialPalette` and `MeshCache`.
    pub fn new(parent: &mut Gd<Node3D>, mats: &MaterialPalette, mesh_cache: &MeshCache) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("ChaosNpcs");
        parent.add_child(&root);
        Self {
            root,
            npcs: Vec::new(),
            id_to_index: HashMap::with_capacity(128),
            human_ragdoll_pool: Vec::with_capacity(MAX_POOLED_RAGDOLLS),
            chicken_ragdoll_pool: Vec::with_capacity(MAX_POOLED_CHICKEN_RAGDOLLS),
            scratch_recovered: Vec::with_capacity(MAX_POOLED_RAGDOLLS),
            scratch_pending_ragdolls: Vec::with_capacity(MAX_POOLED_RAGDOLLS),
            scratch_ped_spawn: Vec::with_capacity(64),
            scratch_ped_positions: Vec::with_capacity(128),
            ped_sim: None,
            active_peds: HashSet::with_capacity(64),
            landmark_navs: HashMap::with_capacity(LandmarkId::COUNT),
            total_roam_distance_m: 0.0,
            next_npc_id: 1,
            next_ragdoll_rig_id: 1,
            next_anim_seed: 1,
            time_scale: TIME_SCALE_NORMAL,
            time_frozen: false,
            biome_moods: [BiomeMood::Order; EPISODE_COUNT],
            story_local_acts: [None; StoryLocalId::COUNT],
            assets: NpcAssets::from_shared(mats, mesh_cache),
        }
    }

    /// Apply per-episode [`BiomeMood`] across crowds and pedestrian path discipline.
    pub fn set_biome_moods(&mut self, moods: &[BiomeMood; EPISODE_COUNT]) {
        self.biome_moods = *moods;
        if let Some(sim) = &mut self.ped_sim {
            for district in [
                District::Frontier,
                District::Rural,
                District::Rurban,
                District::Suburban,
                District::PeriUrban,
                District::Urban,
                District::Megalopolis,
            ] {
                let order_mode = mood_for_district(district, moods) == BiomeMood::Order;
                sim.set_district_order_mode(district, order_mode);
            }
        }
    }

    /// Override (or clear with `None`) the acting clip for one of the 5 named story locals.
    pub fn set_story_local_act(&mut self, local: StoryLocalId, act: Option<StoryActKind>) {
        self.story_local_acts[local.index()] = act;
    }

    /// Current per-episode crowd [`BiomeMood`] array.
    #[inline]
    pub fn biome_moods(&self) -> &[BiomeMood; EPISODE_COUNT] {
        &self.biome_moods
    }

    /// Current acting clip override for `local`, if any.
    #[inline]
    pub fn story_local_act(&self, local: StoryLocalId) -> Option<StoryActKind> {
        self.story_local_acts[local.index()]
    }

    /// Current world time-dilation scale (`1.0` normal, `< 1.0` bullet time).
    pub fn time_scale(&self) -> f32 {
        self.time_scale
    }

    /// Returns `true` while NPCs and active ragdolls are frozen in Time Stop.
    pub fn is_time_frozen(&self) -> bool {
        self.time_frozen
    }

    /// Rescale active NPC ragdoll gravity and velocities cleanly for Bullet Time dilation.
    pub fn set_time_scale(&mut self, scale: f32) {
        let new_scale = sanitize_time_scale(scale);
        let prev_scale = self.time_scale;
        if (new_scale - prev_scale).abs() <= 1.0e-5 {
            return;
        }
        self.time_scale = new_scale;
        for npc in &mut self.npcs {
            let grav = effective_npc_ragdoll_gravity_scale(
                npc.balloon_count,
                npc.balloon_timer_secs,
                new_scale,
            );
            let Some(r) = &mut npc.ragdoll else {
                continue;
            };
            for (i, rb) in r.bodies.iter_mut().enumerate() {
                if !rb.is_instance_valid() || !rb.is_inside_tree() {
                    continue;
                }
                rb.set_gravity_scale(grav);
                if self.time_frozen {
                    if i < HUMAN_RAGDOLL_PART_COUNT {
                        let next_lin = scale_velocity_for_time_dilation(
                            vec3_to_arr(r.saved_freeze_lin_vels[i]),
                            prev_scale,
                            new_scale,
                        );
                        let next_ang = scale_velocity_for_time_dilation(
                            vec3_to_arr(r.saved_freeze_ang_vels[i]),
                            prev_scale,
                            new_scale,
                        );
                        r.saved_freeze_lin_vels[i] =
                            arr_to_vec3(clamp_vec3_len(next_lin, RAGDOLL_MAX_SPEED_MPS));
                        r.saved_freeze_ang_vels[i] = arr_to_vec3(clamp_vec3_len(
                            next_ang,
                            NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S,
                        ));
                    }
                } else {
                    let lv = rb.get_linear_velocity();
                    let av = rb.get_angular_velocity();
                    let next_lin = scale_velocity_for_time_dilation(
                        vec3_to_arr(lv),
                        prev_scale,
                        new_scale,
                    );
                    let next_ang = scale_velocity_for_time_dilation(
                        vec3_to_arr(av),
                        prev_scale,
                        new_scale,
                    );
                    rb.set_linear_velocity(arr_to_vec3(clamp_vec3_len(
                        next_lin,
                        RAGDOLL_MAX_SPEED_MPS,
                    )));
                    rb.set_angular_velocity(arr_to_vec3(clamp_vec3_len(
                        next_ang,
                        NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S,
                    )));
                    clamp_ragdoll_body_live(rb);
                }
            }
        }
    }

    /// Enter or exit Time Stop across all NPCs and active ragdolls.
    ///
    /// Entering freeze saves and freezes every active ragdoll `RigidBody3D`. Exiting freeze
    /// restores saved ragdoll velocities and immediately launches every NPC accumulated in
    /// `queue` (`drain_npcs()`), returning `(owner_landmark, is_chicken)` metadata for scoring.
    pub fn set_time_frozen(
        &mut self,
        frozen: bool,
        queue: &mut DeferredTimeStopQueue,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        if self.time_frozen == frozen {
            return Vec::new();
        }
        if frozen {
            self.time_frozen = true;
            for npc in &mut self.npcs {
                let Some(r) = &mut npc.ragdoll else {
                    continue;
                };
                if npc.pinned_by_mjolnir {
                    r.saved_freeze_lin_vels = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
                    r.saved_freeze_ang_vels = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
                    continue;
                }
                for (i, rb) in r.bodies.iter_mut().enumerate() {
                    if !rb.is_instance_valid() || !rb.is_inside_tree() {
                        continue;
                    }
                    if i < HUMAN_RAGDOLL_PART_COUNT {
                        r.saved_freeze_lin_vels[i] = rb.get_linear_velocity();
                        r.saved_freeze_ang_vels[i] = rb.get_angular_velocity();
                    }
                    rb.set_freeze_mode(FreezeMode::KINEMATIC);
                    rb.set_freeze_enabled(true);
                    rb.set_linear_velocity(Vector3::ZERO);
                    rb.set_angular_velocity(Vector3::ZERO);
                }
            }
            return Vec::new();
        }

        self.time_frozen = false;
        for npc in &mut self.npcs {
            let Some(r) = &mut npc.ragdoll else {
                continue;
            };
            if npc.pinned_by_mjolnir {
                r.saved_freeze_lin_vels = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
                r.saved_freeze_ang_vels = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
                for rb in &mut r.bodies {
                    if rb.is_instance_valid() && rb.is_inside_tree() {
                        rb.set_freeze_mode(FreezeMode::KINEMATIC);
                        rb.set_freeze_enabled(true);
                        rb.set_linear_velocity(Vector3::ZERO);
                        rb.set_angular_velocity(Vector3::ZERO);
                    }
                }
                continue;
            }
            for (i, rb) in r.bodies.iter_mut().enumerate() {
                if rb.is_instance_valid() && rb.is_inside_tree() {
                    rb.set_freeze_enabled(false);
                    rb.set_sleeping(false);
                    if i < HUMAN_RAGDOLL_PART_COUNT {
                        rb.set_linear_velocity(r.saved_freeze_lin_vels[i]);
                        rb.set_angular_velocity(r.saved_freeze_ang_vels[i]);
                    }
                    clamp_ragdoll_body_live(rb);
                }
                if i < HUMAN_RAGDOLL_PART_COUNT {
                    r.saved_freeze_lin_vels[i] = Vector3::ZERO;
                    r.saved_freeze_ang_vels[i] = Vector3::ZERO;
                }
            }
        }

        let mut hits = Vec::with_capacity(queue.npc_target_count());
        for entry in queue.drain_npcs() {
            let Some(idx) = self.npc_index_by_id(entry.npc_id) else {
                continue;
            };
            if self.npcs[idx].is_grabbed() || self.npcs[idx].pinned_by_mjolnir {
                continue;
            }
            let is_chicken = self.npcs[idx].role == NpcRole::Chicken;
            let lm = self.npcs[idx].landmark();
            self.ragdoll_npc(idx, arr_to_vec3(entry.launch_vel));
            let bouncy_active = self.npcs[idx].rubber_bounce_timer_secs > 0.0;
            let cryo_active = self.npcs[idx].cryo_timer_secs > 0.0;
            if let Some(r) = &mut self.npcs[idx].ragdoll {
                if bouncy_active {
                    apply_bouncy_material_to_ragdoll(r, &self.assets.bouncy_ragdoll_physics_mat);
                } else if cryo_active {
                    apply_cryo_material_to_ragdoll(r, &self.assets.cryo_ragdoll_physics_mat);
                }
            }
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Initialize the island-wide outdoor [`PedestrianTrafficSim`] across all 7 land districts.
    pub fn init_world_pedestrians(&mut self, map: &IslandMap) {
        self.despawn_all_path_pedestrians();
        self.ped_sim = Some(PedestrianTrafficSim::new(map));
        let moods = self.biome_moods;
        self.set_biome_moods(&moods);
    }

    /// Borrow the cached multi-surface `Gd<ArrayMesh>` for a sculpted [`PersonKind`].
    pub fn person_mesh(&self, kind: PersonKind) -> &Gd<ArrayMesh> {
        self.assets.person_mesh(kind)
    }

    /// Borrow the cached GPU-skinned asset (`ArrayMesh` + `Skin` + `PersonSkeletonSpec`) for `kind`.
    pub fn skinned_person(&self, kind: PersonKind) -> &SkinnedPersonMesh {
        self.assets.skinned_person(kind)
    }

    /// Borrow the shared 4-material [`PersonMaterialSet`] (e.g. for startup shader prewarm).
    pub fn person_material_set(&self) -> &PersonMaterialSet {
        &self.assets.person_material_set
    }

    /// Spawn all 30 stylized characters on the verified flat 3×10 staggered "class photo"
    /// Island Cast Showcase Promenade right near `AppleOrchardMarket` spawn as full interactive
    /// `ChaosNpc` instances (gentle joyful idle + full ferret dook/tackle ragdoll reaction).
    pub fn spawn_showcase_cast(&mut self, map: &IslandMap) {
        let (sin_lot, cos_lot) = PEOPLE_SHOWCASE_LOT_YAW_RAD.sin_cos();
        for (slot, &kind) in SHOWCASE_CAST_ORDER.iter().enumerate() {
            let row = slot / 10; // 0 = front (kids/elders), 1 = middle (staggered), 2 = back (adults)
            let col = slot % 10;
            let stag = if row == 1 { 0.5 } else { 0.0 };
            let lx = (col as f32 - 4.5 + stag - 0.17) * PEOPLE_SHOWCASE_COL_STEP_M;
            let lz = (1.0 - row as f32) * PEOPLE_SHOWCASE_ROW_STEP_M;
            let wx = PEOPLE_SHOWCASE_ANCHOR_XZ[0] + lx * cos_lot + lz * sin_lot;
            let wz = PEOPLE_SHOWCASE_ANCHOR_XZ[1] - lx * sin_lot + lz * cos_lot;
            // Exact terrain height (y_offset = 0.0) so shoes rest flush on emerald meadow grass.
            let wy = map.height(wx, wz);
            // Aim every showcase character cleanly toward the launch spawn / camera focal point.
            let yaw = (PEOPLE_SHOWCASE_SPAWN_TARGET_XZ[0] - wx)
                .atan2(PEOPLE_SHOWCASE_SPAWN_TARGET_XZ[1] - wz);

            self.spawn_single_npc(
                kind.default_npc_role(),
                Some(kind),
                NpcOwner::Showcase(kind),
                NpcActivity::ShowcaseIdle,
                Vector3::new(wx, wy, wz),
                yaw,
                &format!("Showcase_{}", kind.slug()),
                0,
                0,
            );
        }
    }

    /// Register `id`'s world-space [`BuildingInteriorNav`] at `(origin, yaw)` and spawn its NPCs.
    pub fn spawn_landmark_batch(
        &mut self,
        id: LandmarkId,
        origin: Vector3,
        yaw: f32,
        spawns: &[NpcSpawn],
    ) {
        let nav = building_interior_nav(id, [origin.x, origin.y, origin.z], yaw);
        self.landmark_navs.insert(id, nav);
        self.spawn_batch(spawns);
    }

    /// Spawn a batch of landmark NPC descriptors, automatically binding `BuildingRoam` waypoints
    /// whenever that landmark's [`BuildingInteriorNav`] is registered.
    pub fn spawn_batch(&mut self, spawns: &[NpcSpawn]) {
        for (idx, sp) in spawns.iter().enumerate() {
            let (prev_wp, target_wp, spawn_pos) = if sp.activity == NpcActivity::BuildingRoam
                && let Some(nav) = self.landmark_navs.get(&sp.landmark)
                && !nav.waypoints.is_empty()
            {
                let start_wp = nav.nearest_waypoint([sp.pos.x, sp.pos.y, sp.pos.z]);
                let nbrs = &nav.adj[start_wp];
                let next_wp = if nbrs.is_empty() {
                    start_wp
                } else {
                    nbrs[idx % nbrs.len()]
                };
                let wp_world = nav.world_positions[start_wp];
                (start_wp, next_wp, Vector3::new(wp_world[0], wp_world[1], wp_world[2]))
            } else {
                (0, 0, sp.pos)
            };

            let variant_seed = (sp.landmark as usize).wrapping_mul(31).wrapping_add(idx);
            let person_kind = PersonKind::for_npc_role(sp.role, variant_seed);
            self.spawn_single_npc(
                sp.role,
                person_kind,
                NpcOwner::Landmark(sp.landmark),
                sp.activity,
                spawn_pos,
                sp.yaw,
                &format!("Npc_{:?}", sp.role),
                prev_wp,
                target_wp,
            );
        }
    }

    /// Stream outdoor path-traversing pedestrians in within `135.0 m` and despawn beyond `170.0 m`.
    pub fn update_ambient_streaming(&mut self, focus_pos: Vector3) {
        if self.ped_sim.is_none() {
            return;
        }

        let despawn_sq = PED_DESPAWN_RADIUS_M * PED_DESPAWN_RADIUS_M;
        let mut i = 0;
        while i < self.npcs.len() {
            if let NpcOwner::PathPedestrian(ped_id) = self.npcs[i].owner
                && !self.npcs[i].is_grabbed()
            {
                let p = self.npcs[i].current_pos();
                let dx = p.x - focus_pos.x;
                let dz = p.z - focus_pos.z;
                if dx * dx + dz * dz > despawn_sq {
                    self.active_peds.remove(&ped_id);
                    if let Some(sim) = &mut self.ped_sim
                        && let Some(ped) = sim.pedestrians.get_mut(ped_id)
                    {
                        ped.externally_controlled = false;
                    }
                    let mut dead = self.swap_remove_npc(i);
                    if dead.node.is_instance_valid() {
                        dead.node.queue_free();
                    }
                    if let Some(r) = dead.ragdoll {
                        self.release_ragdoll_rig(r);
                    }
                    continue;
                }
            }
            i += 1;
        }

        let spawn_sq = PED_SPAWN_RADIUS_M * PED_SPAWN_RADIUS_M;
        let mut pending = std::mem::take(&mut self.scratch_ped_spawn);
        pending.clear();
        if let Some(sim) = &self.ped_sim {
            for (idx, ped) in sim.pedestrians.iter().enumerate() {
                if self.active_peds.contains(&ped.id) {
                    continue;
                }
                let dx = ped.pos[0] - focus_pos.x;
                let dz = ped.pos[2] - focus_pos.z;
                if dx * dx + dz * dz <= spawn_sq {
                    pending.push(idx);
                }
            }
        }

        for idx in pending.drain(..) {
            let Some((ped_id, role, pos, yaw_rad)) = self
                .ped_sim
                .as_ref()
                .and_then(|s| s.pedestrians.get(idx))
                .map(|p| (p.id, p.role, p.pos, p.yaw_rad))
            else {
                continue;
            };
            self.active_peds.insert(ped_id);
            let person_kind = PersonKind::for_npc_role(role, ped_id);
            self.spawn_single_npc(
                role,
                person_kind,
                NpcOwner::PathPedestrian(ped_id),
                NpcActivity::PathWalk,
                Vector3::new(pos[0], pos[1], pos[2]),
                yaw_rad,
                &format!("Ped_{role:?}_{ped_id}"),
                0,
                0,
            );
        }
        self.scratch_ped_spawn = pending;
    }

    /// Despawn all non-grabbed NPCs owned by `id` and remove its cached [`BuildingInteriorNav`].
    /// Any currently grabbed NPC owned by `id` is marked `despawn_on_release` so it cleans up
    /// immediately when dropped/thrown instead of leaking or duplicating on landmark re-entry.
    pub fn despawn_landmark(&mut self, id: LandmarkId) {
        self.landmark_navs.remove(&id);
        let mut i = 0;
        while i < self.npcs.len() {
            if self.npcs[i].owner == NpcOwner::Landmark(id) {
                if self.npcs[i].is_grabbed() {
                    self.npcs[i].despawn_on_release = true;
                    i += 1;
                } else {
                    self.despawn_npc_at(i);
                }
            } else {
                i += 1;
            }
        }
    }

    fn despawn_npc_at(&mut self, idx: usize) {
        let mut dead = self.swap_remove_npc(idx);
        if dead.node.is_instance_valid() {
            dead.node.queue_free();
        }
        if let Some(r) = dead.ragdoll {
            self.release_ragdoll_rig(r);
        }
    }

    fn despawn_all_path_pedestrians(&mut self) {
        let mut i = 0;
        while i < self.npcs.len() {
            if let NpcOwner::PathPedestrian(ped_id) = self.npcs[i].owner
                && !self.npcs[i].is_grabbed()
            {
                self.active_peds.remove(&ped_id);
                let mut dead = self.swap_remove_npc(i);
                if dead.node.is_instance_valid() {
                    dead.node.queue_free();
                }
                if let Some(r) = dead.ragdoll {
                    self.release_ragdoll_rig(r);
                }
            } else {
                i += 1;
            }
        }
    }

    fn swap_remove_npc(&mut self, idx: usize) -> ChaosNpc {
        let removed = self.npcs.swap_remove(idx);
        let moved_id = self.npcs.get(idx).map(|n| n.id);
        sync_swap_remove_npc_index(&mut self.id_to_index, removed.id, moved_id, idx);
        removed
    }

    /// Free all active NPC nodes, pooled ragdoll rigs, and nav caches cleanly on teardown.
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
        self.id_to_index.clear();
        self.active_peds.clear();
        self.landmark_navs.clear();
        self.ped_sim = None;
        self.scratch_ped_positions.clear();
        for mut r in self.human_ragdoll_pool.drain(..) {
            if r.root.is_instance_valid() {
                r.root.queue_free();
            }
        }
        for mut r in self.chicken_ragdoll_pool.drain(..) {
            if r.root.is_instance_valid() {
                r.root.queue_free();
            }
        }
    }

    /// Returns the number of NPCs currently simulated in active (un-pooled) ragdoll mode.
    pub fn active_ragdoll_count(&self) -> usize {
        self.npcs.iter().filter(|n| n.ragdoll.is_some()).count()
    }

    /// Total simulated outdoor path pedestrians across the entire island.
    pub fn pedestrian_sim_count(&self) -> usize {
        self.ped_sim.as_ref().map_or(0, |s| s.pedestrians.len())
    }

    /// Number of currently streamed outdoor path-traversing pedestrian nodes.
    pub fn active_path_pedestrian_count(&self) -> usize {
        self.active_peds.len()
    }

    /// Number of currently active building-roaming landmark NPCs.
    pub fn active_building_roam_count(&self) -> usize {
        self.npcs
            .iter()
            .filter(|n| n.activity == NpcActivity::BuildingRoam)
            .count()
    }

    /// Cumulative distance traveled (meters) by all outdoor path walkers and building roamers.
    pub fn total_pedestrian_distance_m(&self) -> f32 {
        self.ped_sim.as_ref().map_or(0.0, |s| s.total_distance_m) + self.total_roam_distance_m
    }

    /// Zero-allocation slice of active non-ragdolled pedestrian `[x, y, z]` world positions for
    /// road vehicle yielding checks.
    pub fn active_pedestrian_positions(&self) -> &[[f32; 3]] {
        &self.scratch_ped_positions
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_single_npc(
        &mut self,
        role: NpcRole,
        person_kind: Option<PersonKind>,
        owner: NpcOwner,
        activity: NpcActivity,
        pos: Vector3,
        yaw: f32,
        node_name: &str,
        roam_prev_wp: usize,
        roam_target_wp: usize,
    ) {
        let vis_range = if matches!(owner, NpcOwner::Showcase(_)) {
            SHOWCASE_NPC_VIS_RANGE_M
        } else if role == NpcRole::Chicken {
            CHICKEN_VIS_RANGE_M
        } else {
            NPC_VIS_RANGE_M
        };

        let (node, mesh_instance, shadow_enabled, skeleton): (
            Gd<Node3D>,
            Option<Gd<MeshInstance3D>>,
            bool,
            Option<Gd<Skeleton3D>>,
        ) = if let Some(pk) = person_kind {
            // GPU-skinned multi-surface person rig sharing cached ArrayMesh & Skin with a fresh
            // lightweight per-instance Skeleton3D (never override with `vertex_color_lit`).
            let skinned = self.assets.skinned_person(pk);
            let mut nodes =
                spawn_skinned_person_node(&skinned.mesh, &skinned.skin, &skinned.skeleton_spec);
            nodes.root.set_name(node_name);
            nodes
                .mesh_instance
                .set_cast_shadows_setting(ShadowCastingSetting::ON);
            nodes.mesh_instance.set_visibility_range_end(vis_range);
            nodes.root.set_position(pos);
            nodes.root.set_rotation(Vector3::new(0.0, yaw, 0.0));
            self.root.add_child(&nodes.root);
            (
                nodes.root,
                Some(nodes.mesh_instance),
                true,
                Some(nodes.skeleton),
            )
        } else {
            let mut mi = MeshInstance3D::new_alloc();
            mi.set_name(node_name);
            mi.set_mesh(&self.assets.chicken_mesh);
            mi.set_material_override(&self.assets.vertex_color_lit);
            let cast_shadows = !matches!(owner, NpcOwner::PathPedestrian(_));
            mi.set_cast_shadows_setting(if cast_shadows {
                ShadowCastingSetting::ON
            } else {
                ShadowCastingSetting::OFF
            });
            mi.set_visibility_range_end(vis_range);
            mi.set_position(pos);
            mi.set_rotation(Vector3::new(0.0, yaw, 0.0));
            self.root.add_child(&mi);
            let mi_ref = mi.clone();
            (mi.upcast(), Some(mi_ref), cast_shadows, None)
        };

        let npc_id = self.next_npc_id;
        self.next_npc_id = self.next_npc_id.wrapping_add(1).max(1);
        let anim_seed = self.next_anim_seed;
        self.next_anim_seed = self.next_anim_seed.wrapping_add(1);
        let init_state = match activity {
            NpcActivity::Jog => AnimLocomotionState::Jog,
            NpcActivity::PathWalk | NpcActivity::Stroll | NpcActivity::BuildingRoam => {
                AnimLocomotionState::Walk
            }
            _ => AnimLocomotionState::Idle,
        };
        let anim = PersonAnimState::new_in_state(anim_seed as u32, init_state);

        let phase = (pos.x * 0.37 + pos.z * 0.53 + yaw).rem_euclid(TAU);
        let state_timer = 1.0 + (phase * 0.4).sin().abs() * 1.6;
        let roam_rng = ((pos.x.to_bits() as u64) << 32)
            ^ (pos.z.to_bits() as u64)
            ^ (anim_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let push_idx = self.npcs.len();
        self.npcs.push(ChaosNpc {
            id: npc_id,
            node,
            mesh_instance,
            shadow_enabled,
            vis_culled: false,
            skeleton,
            role,
            person_kind,
            owner,
            activity,
            home_pos: pos,
            pos,
            yaw,
            home_yaw: yaw,
            last_written_pos: pos,
            last_written_rot: Vector3::new(0.0, yaw, 0.0),
            pose_dirty: false,
            cached_district: None,
            district_sample_xz: [pos.x, pos.z],
            state_timer,
            panic_timer: 0.0,
            panic_after_ragdoll: false,
            walk_dir: Vector3::new(yaw.sin(), 0.0, yaw.cos()),
            phase,
            anim,
            smoothed_speed_mps: 0.0,
            anim_tick: (anim_seed as u8) & 3,
            story_act: None,
            order_march_district: false,
            roam_prev_wp,
            roam_target_wp,
            roam_dwell_secs: 0.0,
            roam_rng,
            shrink_timer_secs: 0.0,
            shrink_target_scale: 1.0,
            visual_scale: 1.0,
            disco_timer_secs: 0.0,
            disco_phase: 0.0,
            red_dot_timer_secs: 0.0,
            red_dot_target: Vector3::ZERO,
            shoelace_timer_secs: 0.0,
            shoelace_phase: 0.0,
            cryo_timer_secs: 0.0,
            portal_cooldown_secs: 0.0,
            pinned_by_mjolnir: false,
            wifi_spin_timer_secs: 0.0,
            snooze_timer_secs: 0.0,
            selfie_freeze_timer_secs: 0.0,
            espresso_timer_secs: 0.0,
            vip_queue_timer_secs: 0.0,
            vip_queue_anchor: Vector3::ZERO,
            pie_blind_timer_secs: 0.0,
            flatten_timer_secs: 0.0,
            current_flatten_y_scale: 1.0,
            balloon_count: 0,
            balloon_timer_secs: 0.0,
            rubber_bounce_timer_secs: 0.0,
            cement_timer_secs: 0.0,
            candy_scramble_timer_secs: 0.0,
            candy_target: Vector3::ZERO,
            despawn_on_release: false,
            ragdoll: None,
        });
        self.id_to_index.insert(npc_id, push_idx);
    }

    fn alloc_human_ragdoll_rig(&mut self, origin: Vector3, yaw: f32) -> NpcRagdoll {
        let rig_id = self.next_ragdoll_rig_id;
        self.next_ragdoll_rig_id = self.next_ragdoll_rig_id.wrapping_add(1).max(1);
        let mut rroot = Node3D::new_alloc();
        rroot.set_name(&format!("NpcRagdollRig_{rig_id}"));
        let root_basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
        rroot.set_transform(Transform3D::new(root_basis, origin));
        self.root.add_child(&rroot);

        let mut bodies = Vec::with_capacity(HUMAN_RAGDOLL_PART_COUNT);
        let mut shapes = Vec::with_capacity(HUMAN_RAGDOLL_PART_COUNT);

        for (i, part_spec) in HUMAN_RAGDOLL_PARTS.iter().enumerate() {
            let mut rb = RigidBody3D::new_alloc();
            rb.set_name(part_spec.name);
            rb.set_mass(part_spec.mass_kg);
            rb.set_inertia(arr_to_vec3(part_spec.inertia_kg_m2));
            let phys_mat = if part_spec.part.is_extremity() {
                &self.assets.ragdoll_limb_physics_mat
            } else {
                &self.assets.ragdoll_physics_mat
            };
            rb.set_physics_material_override(phys_mat);
            rb.set_linear_damp(RAGDOLL_LINEAR_DAMP);
            rb.set_angular_damp(RAGDOLL_ANGULAR_DAMP * part_spec.angular_damp_mult);
            rb.set_collision_mask(PROP_COLLISION_MASK);
            rb.set_use_continuous_collision_detection(true);
            rb.set_transform(Transform3D::new(
                Basis::IDENTITY,
                arr_to_vec3(part_spec.local_offset_m),
            ));

            let mut cs = CollisionShape3D::new_alloc();
            cs.set_shape(&self.assets.human_ragdoll_shapes[i]);
            rb.add_child(&cs);

            rroot.add_child(&rb);
            bodies.push(rb);
            shapes.push(cs);
        }

        // Disable all intra-ragdoll self-collisions (anatomical 6-DoF limits prevent folding
        // while avoiding thin-limb self-contact impulse spikes in Jolt).
        for i in 0..bodies.len() {
            for j in (i + 1)..bodies.len() {
                let other = bodies[j].clone();
                bodies[i].add_collision_exception_with(&other);
            }
        }

        // Wire joints ONLY AFTER all 7 bodies are inside the SceneTree so local anchors lock cleanly.
        for jt in &HUMAN_RAGDOLL_JOINTS {
            let mut j = Generic6DofJoint3D::new_alloc();
            j.set_name(jt.name);
            j.set_position(arr_to_vec3(jt.anchor_local_m));
            rroot.add_child(&j);
            j.set_node_a(&bodies[jt.parent.index()].get_path());
            j.set_node_b(&bodies[jt.child.index()].get_path());
            j.set_flag_x(JointFlag::ENABLE_LINEAR_LIMIT, true);
            j.set_flag_y(JointFlag::ENABLE_LINEAR_LIMIT, true);
            j.set_flag_z(JointFlag::ENABLE_LINEAR_LIMIT, true);
            j.set_param_x(JointParam::LINEAR_LOWER_LIMIT, 0.0);
            j.set_param_x(JointParam::LINEAR_UPPER_LIMIT, 0.0);
            j.set_param_y(JointParam::LINEAR_LOWER_LIMIT, 0.0);
            j.set_param_y(JointParam::LINEAR_UPPER_LIMIT, 0.0);
            j.set_param_z(JointParam::LINEAR_LOWER_LIMIT, 0.0);
            j.set_param_z(JointParam::LINEAR_UPPER_LIMIT, 0.0);
            j.set_flag_x(JointFlag::ENABLE_ANGULAR_LIMIT, true);
            j.set_flag_y(JointFlag::ENABLE_ANGULAR_LIMIT, true);
            j.set_flag_z(JointFlag::ENABLE_ANGULAR_LIMIT, true);
            j.set_param_x(JointParam::ANGULAR_LOWER_LIMIT, jt.ang_lower_rad[0]);
            j.set_param_x(JointParam::ANGULAR_UPPER_LIMIT, jt.ang_upper_rad[0]);
            j.set_param_y(JointParam::ANGULAR_LOWER_LIMIT, jt.ang_lower_rad[1]);
            j.set_param_y(JointParam::ANGULAR_UPPER_LIMIT, jt.ang_upper_rad[1]);
            j.set_param_z(JointParam::ANGULAR_LOWER_LIMIT, jt.ang_lower_rad[2]);
            j.set_param_z(JointParam::ANGULAR_UPPER_LIMIT, jt.ang_upper_rad[2]);
        }

        let pelvis = bodies[HumanRagdollPart::Pelvis.index()].clone();
        NpcRagdoll {
            root: rroot,
            pelvis,
            bodies,
            shapes,
            is_chicken: false,
            is_grabbed: false,
            grabbed_part_idx: None,
            timer: RAGDOLL_DURATION_SECS,
            gag_cooldown: 0.0,
            saved_freeze_lin_vels: [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT],
            saved_freeze_ang_vels: [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT],
        }
    }

    fn alloc_chicken_ragdoll_rig(&mut self, origin: Vector3, yaw: f32) -> NpcRagdoll {
        let rig_id = self.next_ragdoll_rig_id;
        self.next_ragdoll_rig_id = self.next_ragdoll_rig_id.wrapping_add(1).max(1);
        let mut rroot = Node3D::new_alloc();
        rroot.set_name(&format!("ChickenRagdollRig_{rig_id}"));
        let root_basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
        rroot.set_transform(Transform3D::new(root_basis, origin));
        self.root.add_child(&rroot);

        let mut rb = RigidBody3D::new_alloc();
        rb.set_name("Body");
        rb.set_mass(CHICKEN_RAGDOLL_MASS_KG);
        rb.set_inertia(arr_to_vec3(CHICKEN_RAGDOLL_INERTIA_KG_M2));
        rb.set_physics_material_override(&self.assets.ragdoll_physics_mat);
        rb.set_linear_damp(RAGDOLL_LINEAR_DAMP);
        rb.set_angular_damp(RAGDOLL_ANGULAR_DAMP);
        rb.set_collision_mask(PROP_COLLISION_MASK);
        rb.set_use_continuous_collision_detection(true);
        rb.set_transform(Transform3D::IDENTITY);

        let mut cs = CollisionShape3D::new_alloc();
        cs.set_shape(&self.assets.chicken_ragdoll_shape);
        rb.add_child(&cs);

        rroot.add_child(&rb);
        let pelvis = rb.clone();
        NpcRagdoll {
            root: rroot,
            pelvis,
            bodies: vec![rb],
            shapes: vec![cs],
            is_chicken: true,
            is_grabbed: false,
            grabbed_part_idx: None,
            timer: RAGDOLL_DURATION_SECS,
            gag_cooldown: 0.0,
            saved_freeze_lin_vels: [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT],
            saved_freeze_ang_vels: [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT],
        }
    }

    fn release_ragdoll_rig(&mut self, mut r: NpcRagdoll) {
        let (pool, cap) = if r.is_chicken {
            (&mut self.chicken_ragdoll_pool, MAX_POOLED_CHICKEN_RAGDOLLS)
        } else {
            (&mut self.human_ragdoll_pool, MAX_POOLED_RAGDOLLS)
        };
        if pool.len() >= cap || !r.root.is_instance_valid() {
            if r.root.is_instance_valid() {
                r.root.queue_free();
            }
            return;
        }
        r.is_grabbed = false;
        r.grabbed_part_idx = None;
        r.saved_freeze_lin_vels = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
        r.saved_freeze_ang_vels = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
        restore_normal_material_to_ragdoll(
            &mut r,
            &self.assets.ragdoll_physics_mat,
            &self.assets.ragdoll_limb_physics_mat,
        );
        for (rb, cs) in r.bodies.iter_mut().zip(r.shapes.iter_mut()) {
            if rb.is_instance_valid() {
                rb.set_gravity_scale(1.0);
                rb.set_linear_velocity(Vector3::ZERO);
                rb.set_angular_velocity(Vector3::ZERO);
                rb.set_freeze_mode(FreezeMode::STATIC);
                rb.set_freeze_enabled(true);
            }
            if cs.is_instance_valid() {
                cs.set_disabled(true);
            }
        }
        r.root.set_visible(false);
        r.root.set_process_mode(ProcessMode::DISABLED);
        pool.push(r);
    }

    /// Look up the live slice index for a monotonic NPC `id` in O(1) (immune to `swap_remove` shifts).
    #[inline]
    pub fn npc_index_by_id(&self, id: u64) -> Option<usize> {
        let &idx = self.id_to_index.get(&id)?;
        if self.npcs.get(idx).is_some_and(|n| n.id == id) {
            Some(idx)
        } else {
            None
        }
    }

    /// Live world position of NPC `id` (pelvis when ragdolled, grounded root when upright).
    pub fn npc_current_pos(&self, id: u64) -> Option<Vector3> {
        let idx = self.npc_index_by_id(id)?;
        Some(self.npcs[idx].current_pos())
    }

    /// Live `(world_center, orthonormalized_basis)` of NPC `id` so sticky projectiles ride both
    /// walking and ragdolled NPCs smoothly.
    pub fn npc_world_pose(&self, id: u64) -> Option<(Vector3, Basis)> {
        let idx = self.npc_index_by_id(id)?;
        let npc = &self.npcs[idx];
        if let Some(r) = &npc.ragdoll
            && r.pelvis.is_instance_valid()
            && r.pelvis.is_inside_tree()
        {
            let xf = r.pelvis.get_global_transform();
            if is_finite_vec3(xf.origin) {
                let basis = safe_orthonormalized(xf.basis);
                return Some((xf.origin, basis));
            }
        }
        let pos = npc.ability_target_pos();
        let safe_yaw = wrap_angle_rad(npc.yaw);
        let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, safe_yaw, 0.0));
        if is_finite_vec3(pos) && basis.is_finite() {
            Some((pos, basis))
        } else {
            None
        }
    }

    /// Queue a ragdoll launch on NPC `npc_id` while frozen, or launch immediately when unfrozen.
    pub fn queue_or_ragdoll_npc_by_id(
        &mut self,
        npc_id: u64,
        kick_vel: Vector3,
        queue: &mut DeferredTimeStopQueue,
    ) -> Option<(Option<LandmarkId>, bool)> {
        let idx = self.npc_index_by_id(npc_id)?;
        if self.npcs[idx].is_grabbed() || self.npcs[idx].pinned_by_mjolnir {
            return None;
        }
        let is_chicken = self.npcs[idx].role == NpcRole::Chicken;
        let lm = self.npcs[idx].landmark();
        if self.time_frozen {
            queue.record_npc_hit(npc_id, vec3_to_arr(kick_vel));
        } else {
            self.ragdoll_npc(idx, kick_vel);
        }
        Some((lm, is_chicken))
    }

    /// Returns `true` if NPC `id` currently exists and is in active ragdoll physics mode.
    pub fn npc_is_ragdolled(&self, id: u64) -> bool {
        self.npc_index_by_id(id)
            .is_some_and(|idx| self.npcs[idx].ragdoll.is_some())
    }

    /// Returns `true` if NPC `id`'s real sculpted visual node (`PersonRoot` or chicken mesh) is visible.
    pub fn npc_visual_visible(&self, id: u64) -> bool {
        self.npc_index_by_id(id).is_some_and(|idx| {
            let node = &self.npcs[idx].node;
            node.is_instance_valid() && node.is_visible()
        })
    }

    /// Ragdoll all non-grabbed NPCs inside `radius` meters of `center`, returning `(owner_landmark, is_chicken)`.
    pub fn trigger_ragdoll_in_radius(
        &mut self,
        center: Vector3,
        radius: f32,
        power: f32,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        self.trigger_ragdoll_in_radius_inner(center, radius, power, None)
    }

    /// Freeze-aware radial ragdoll burst: queues hits in `queue` without moving frozen NPCs when
    /// Time Stop is active, otherwise launches immediately.
    pub fn trigger_ragdoll_in_radius_with_freeze(
        &mut self,
        center: Vector3,
        radius: f32,
        power: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        self.trigger_ragdoll_in_radius_inner(center, radius, power, Some(queue))
    }

    fn trigger_ragdoll_in_radius_inner(
        &mut self,
        center: Vector3,
        radius: f32,
        power: f32,
        mut queue: Option<&mut DeferredTimeStopQueue>,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        if !is_finite_vec3(center)
            || !radius.is_finite()
            || radius <= 0.0
            || !power.is_finite()
            || power <= 0.0
        {
            return Vec::new();
        }
        let center_arr = vec3_to_arr(center);
        let frozen = self.time_frozen;
        let mut hits = Vec::new();
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed() || self.npcs[i].pinned_by_mjolnir {
                continue;
            }
            let npc_pos = self.npcs[i].current_pos();
            let Some(kick_arr) =
                compute_npc_radial_kick(center_arr, vec3_to_arr(npc_pos), radius, power)
            else {
                continue;
            };
            let is_chicken = self.npcs[i].role == NpcRole::Chicken;
            let lm = self.npcs[i].landmark();
            if frozen {
                if let Some(q) = queue.as_deref_mut() {
                    q.record_npc_hit(self.npcs[i].id, kick_arr);
                    hits.push((lm, is_chicken));
                }
                continue;
            }
            self.ragdoll_npc(i, arr_to_vec3(kick_arr));
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Ragdoll all non-grabbed NPCs inside a forward cone `(origin, dir, range_m, half_angle_cos)`,
    /// reusing pooled ragdoll rigs and returning `(owner_landmark, is_chicken)` metadata per hit.
    pub fn apply_cone_ragdoll(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        self.apply_cone_ragdoll_inner(origin, dir, range_m, half_angle_cos, power, None)
    }

    /// Freeze-aware forward cone ragdoll burst: queues into `queue` while Time Stop is active.
    pub fn apply_cone_ragdoll_with_freeze(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        self.apply_cone_ragdoll_inner(origin, dir, range_m, half_angle_cos, power, Some(queue))
    }

    fn apply_cone_ragdoll_inner(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
        mut queue: Option<&mut DeferredTimeStopQueue>,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let frozen = self.time_frozen;
        let mut hits = Vec::new();
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed() || self.npcs[i].pinned_by_mjolnir {
                continue;
            }
            let target_pos = self.npcs[i].ability_target_pos();
            let Some(kick_arr) = compute_npc_cone_kick(
                origin_arr,
                dir_arr,
                vec3_to_arr(target_pos),
                range_m,
                half_angle_cos,
                power,
            ) else {
                continue;
            };
            let is_chicken = self.npcs[i].role == NpcRole::Chicken;
            let lm = self.npcs[i].landmark();
            if frozen {
                if let Some(q) = queue.as_deref_mut() {
                    q.record_npc_hit(self.npcs[i].id, kick_arr);
                    hits.push((lm, is_chicken));
                }
                continue;
            }
            self.ragdoll_npc(i, arr_to_vec3(kick_arr));
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Ragdoll all non-grabbed NPCs intersecting a focused beam cylinder `(origin, dir, range_m, radius_m)`,
    /// reusing pooled ragdoll rigs and returning `(owner_landmark, is_chicken)` metadata per hit.
    pub fn apply_beam_ragdoll(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        power: f32,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        self.apply_beam_ragdoll_inner(origin, dir, range_m, radius_m, power, None)
    }

    /// Freeze-aware focused beam ragdoll burst: queues into `queue` while Time Stop is active.
    pub fn apply_beam_ragdoll_with_freeze(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        power: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        self.apply_beam_ragdoll_inner(origin, dir, range_m, radius_m, power, Some(queue))
    }

    fn apply_beam_ragdoll_inner(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        power: f32,
        mut queue: Option<&mut DeferredTimeStopQueue>,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let frozen = self.time_frozen;
        let mut hits = Vec::new();
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed() || self.npcs[i].pinned_by_mjolnir {
                continue;
            }
            let center_pos = self.npcs[i].ability_target_pos();
            let kick_opt = compute_npc_beam_kick(
                origin_arr,
                dir_arr,
                vec3_to_arr(center_pos),
                range_m,
                radius_m,
                power,
            )
            .or_else(|| {
                if self.npcs[i].ragdoll.is_none() && self.npcs[i].person_kind.is_some() {
                    let upper = self.npcs[i].pos + Vector3::new(0.0, STANDING_UPPER_CHEST_Y_M, 0.0);
                    compute_npc_beam_kick(
                        origin_arr,
                        dir_arr,
                        vec3_to_arr(upper),
                        range_m,
                        radius_m,
                        power,
                    )
                } else {
                    None
                }
            });
            let Some(kick_arr) = kick_opt else {
                continue;
            };
            let is_chicken = self.npcs[i].role == NpcRole::Chicken;
            let lm = self.npcs[i].landmark();
            if frozen {
                if let Some(q) = queue.as_deref_mut() {
                    q.record_npc_hit(self.npcs[i].id, kick_arr);
                    hits.push((lm, is_chicken));
                }
                continue;
            }
            self.ragdoll_npc(i, arr_to_vec3(kick_arr));
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Shrink NPCs intersecting beam `(origin, dir, range_m, radius_m)` down to `target_scale`
    /// for `duration_secs`, popping them startled; smoothly restores to `1.0` in `update`.
    pub fn shrink_in_beam(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        target_scale: f32,
        duration_secs: f32,
    ) -> usize {
        if !target_scale.is_finite() || !duration_secs.is_finite() || duration_secs <= 0.0 {
            return 0;
        }
        let safe_scale = target_scale.clamp(NPC_SHRINK_MIN_SCALE, 1.0);
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let mut hit = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() {
                continue;
            }
            let center_pos = npc.ability_target_pos();
            let inside = npc_point_inside_beam(
                origin_arr,
                dir_arr,
                vec3_to_arr(center_pos),
                range_m,
                radius_m,
            ) || (npc.ragdoll.is_none()
                && npc.person_kind.is_some()
                && npc_point_inside_beam(
                    origin_arr,
                    dir_arr,
                    vec3_to_arr(npc.pos + Vector3::new(0.0, STANDING_UPPER_CHEST_Y_M, 0.0)),
                    range_m,
                    radius_m,
                ));
            if !inside {
                continue;
            }
            npc.shrink_timer_secs = npc.shrink_timer_secs.max(duration_secs);
            npc.shrink_target_scale = safe_scale;
            npc.visual_scale = safe_scale;
            let eff_scale = npc.effective_scale_vec();
            if npc.node.is_instance_valid() {
                npc.node.set_scale(eff_scale);
            }
            if !self.time_frozen {
                if let Some(r) = &mut npc.ragdoll {
                    if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
                        let mut vel = r.pelvis.get_linear_velocity();
                        vel.y = vel.y.max(NPC_SHRINK_POP_UP_MPS * self.time_scale);
                        r.pelvis.set_sleeping(false);
                        r.pelvis.set_linear_velocity(vel);
                    }
                } else {
                    npc.panic_timer = npc.panic_timer.max(NPC_SHRINK_PANIC_SECS);
                    if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                        && let Some(sim) = &mut self.ped_sim
                        && let Some(ped) = sim.pedestrians.get_mut(ped_id)
                    {
                        ped.externally_controlled = true;
                    }
                    let away = npc.pos - origin;
                    let flat = Vector3::new(away.x, 0.0, away.z);
                    if flat.length_squared() > 0.01 {
                        npc.walk_dir = flat.normalized();
                    }
                }
            }
            hit += 1;
        }
        hit
    }

    /// Trigger contagious disco fever on all non-grabbed NPCs within `radius_m` of `center`,
    /// making them visibly bounce, spin, and dance in place during `update(dt)`.
    pub fn trigger_disco_in_radius(
        &mut self,
        center: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - center).length_squared() > radius_sq {
                continue;
            }
            npc.disco_timer_secs = npc.disco_timer_secs.max(duration_secs);
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Find the earliest NPC hit along world segment `[start, end]` within `hit_radius_m`,
    /// returning `(npc_id, impact_world_pos)` so sticky Splatiens stick onto and ride NPCs.
    pub fn find_npc_impact_along_segment(
        &self,
        start: Vector3,
        end: Vector3,
        hit_radius_m: f32,
    ) -> Option<(u64, Vector3)> {
        if !hit_radius_m.is_finite() || hit_radius_m < 0.0 {
            return None;
        }
        let start_arr = vec3_to_arr(start);
        let end_arr = vec3_to_arr(end);
        let mut best: Option<(u64, f32, [f32; 3])> = None;
        for npc in &self.npcs {
            let body_r = if npc.person_kind.is_some() {
                NPC_HUMAN_HIT_RADIUS_M
            } else {
                NPC_CHICKEN_HIT_RADIUS_M
            };
            let combined_r = hit_radius_m + body_r;
            let primary = npc.ability_target_pos();
            let mut hit_opt =
                npc_segment_sphere_hit(start_arr, end_arr, vec3_to_arr(primary), combined_r);
            if npc.ragdoll.is_none() && npc.person_kind.is_some() {
                let upper = npc.pos + Vector3::new(0.0, STANDING_UPPER_CHEST_Y_M, 0.0);
                if let Some(upper_hit) =
                    npc_segment_sphere_hit(start_arr, end_arr, vec3_to_arr(upper), combined_r)
                    && hit_opt.is_none_or(|(t, _)| upper_hit.0 < t)
                {
                    hit_opt = Some(upper_hit);
                }
            }
            let Some((t, hit_pos)) = hit_opt else {
                continue;
            };
            if best.is_none_or(|(_, best_t, _)| t < best_t) {
                best = Some((npc.id, t, hit_pos));
            }
        }
        best.map(|(id, _, hit_pos)| (id, arr_to_vec3(hit_pos)))
    }

    /// Slip non-grabbed NPCs stepping near a Banana Peel into high-spin comic ragdolls.
    pub fn slip_npcs_near(
        &mut self,
        pos: Vector3,
        radius_m: f32,
        launch_power: f32,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        if self.time_frozen {
            return Vec::new();
        }
        let peel_arr = vec3_to_arr(pos);
        let mut hits = Vec::new();
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed()
                || self.npcs[i].pinned_by_mjolnir
                || self.npcs[i].ragdoll.is_some()
            {
                continue;
            }
            let npc_pos = self.npcs[i].pos;
            let walk_dir = self.npcs[i].walk_dir;
            let Some(kick_arr) = compute_npc_slip_kick(
                peel_arr,
                vec3_to_arr(npc_pos),
                vec3_to_arr(walk_dir),
                radius_m,
                launch_power,
            ) else {
                continue;
            };
            let is_chicken = self.npcs[i].role == NpcRole::Chicken;
            let lm = self.npcs[i].landmark();
            self.enter_ragdoll_for_npc(i, arr_to_vec3(kick_arr), NPC_SLIP_SPIN_SCALE);
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Trigger gentle upward ragdoll float on standing NPCs and buoy active ragdoll bodies inside a
    /// SpaceHelmet Zero-G Bubble with zero heap allocations.
    pub fn apply_zero_g_field(
        &mut self,
        center: Vector3,
        radius_m: f32,
        lift_mps2: f32,
        dt: f32,
    ) -> usize {
        if self.time_frozen {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        if !arr_is_finite(center_arr)
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !lift_mps2.is_finite()
            || !dt.is_finite()
            || dt <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut affected = 0;
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed() || self.npcs[i].pinned_by_mjolnir {
                continue;
            }
            let npc_pos = self.npcs[i].current_pos();
            if (npc_pos - center).length_squared() > radius_sq {
                continue;
            }
            if self.npcs[i].ragdoll.is_none() {
                let dx = npc_pos.x - center.x;
                let dz = npc_pos.z - center.z;
                let h = dx.hypot(dz);
                let (sx, sz) = if h > 0.15 { (-dz / h, dx / h) } else { (0.0, 0.0) };
                let float_kick = Vector3::new(sx * 0.6, ZERO_G_NPC_INITIAL_FLOAT_MPS, sz * 0.6);
                self.enter_ragdoll_for_npc(i, float_kick, ZERO_G_NPC_SPIN_SCALE);
                affected += 1;
                continue;
            }
            if let Some(r) = &mut self.npcs[i].ragdoll {
                r.timer = r.timer.max(ZERO_G_NPC_MIN_TIMER_SECS);
                for rb in &mut r.bodies {
                    if !rb.is_instance_valid() || !rb.is_inside_tree() {
                        continue;
                    }
                    let pos = rb.get_global_position();
                    let vel = rb.get_linear_velocity();
                    let Some(next_vel) = compute_npc_zero_g_vel(
                        center_arr,
                        vec3_to_arr(pos),
                        vec3_to_arr(vel),
                        radius_m,
                        lift_mps2,
                        dt,
                    ) else {
                        continue;
                    };
                    rb.set_sleeping(false);
                    rb.set_linear_velocity(arr_to_vec3(next_vel));
                    clamp_ragdoll_body_live(rb);
                }
                affected += 1;
            }
        }
        affected
    }

    /// Pull nearby non-grabbed NPCs into ragdoll orbit or toward `center` (MagnetPack / Hypno-Dook)
    /// with zero heap allocations.
    pub fn apply_magnet_pull(
        &mut self,
        center: Vector3,
        radius_m: f32,
        pull_speed: f32,
        orbit_speed: f32,
        dt: f32,
    ) -> usize {
        if self.time_frozen {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        if !arr_is_finite(center_arr)
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !pull_speed.is_finite()
            || !orbit_speed.is_finite()
            || !dt.is_finite()
            || dt <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut affected = 0;
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed() || self.npcs[i].pinned_by_mjolnir {
                continue;
            }
            let npc_pos = self.npcs[i].current_pos();
            if (npc_pos - center).length_squared() > radius_sq {
                continue;
            }
            if self.npcs[i].ragdoll.is_none() {
                let Some(step_vel) = compute_npc_magnet_vel(
                    center_arr,
                    vec3_to_arr(npc_pos),
                    [0.0; 3],
                    radius_m,
                    pull_speed,
                    orbit_speed,
                    0.22,
                ) else {
                    continue;
                };
                let init_vel = clamp_vec3_len(
                    [
                        step_vel[0],
                        step_vel[1].max(MAGNET_NPC_INIT_LIFT_MPS),
                        step_vel[2],
                    ],
                    MAGNET_NPC_INIT_MAX_SPEED_MPS,
                );
                self.enter_ragdoll_for_npc(i, arr_to_vec3(init_vel), MAGNET_NPC_INIT_SPIN_SCALE);
                affected += 1;
                continue;
            }
            if let Some(r) = &mut self.npcs[i].ragdoll {
                if !r.pelvis.is_instance_valid() || !r.pelvis.is_inside_tree() {
                    continue;
                }
                let pelvis_pos = r.pelvis.get_global_position();
                let pelvis_vel = r.pelvis.get_linear_velocity();
                let Some(next_vel) = compute_npc_magnet_vel(
                    center_arr,
                    vec3_to_arr(pelvis_pos),
                    vec3_to_arr(pelvis_vel),
                    radius_m,
                    pull_speed,
                    orbit_speed,
                    dt,
                ) else {
                    continue;
                };
                r.timer = r.timer.max(MAGNET_NPC_MIN_TIMER_SECS);
                let next_v = arr_to_vec3(next_vel);
                for rb in &mut r.bodies {
                    if !rb.is_instance_valid() || !rb.is_inside_tree() {
                        continue;
                    }
                    rb.set_sleeping(false);
                    rb.set_linear_velocity(next_v);
                    clamp_ragdoll_body_live(rb);
                }
                affected += 1;
            }
        }
        affected
    }

    /// Yank the nearest non-grabbed NPC inside the forward plunger cone toward `origin`, returning
    /// `(hit_pos, owner_landmark, is_chicken)`.
    pub fn yank_nearest_in_cone(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        pull_speed: f32,
    ) -> Option<(Vector3, Option<LandmarkId>, bool)> {
        if self.time_frozen {
            return None;
        }
        let origin_arr = vec3_to_arr(origin);
        if !arr_is_finite(origin_arr)
            || !range_m.is_finite()
            || range_m <= 0.0
            || !pull_speed.is_finite()
            || pull_speed <= 0.0
        {
            return None;
        }
        let axis = arr_normalize_opt(vec3_to_arr(dir))?;
        let mut best: Option<(usize, Vector3, f32)> = None;
        for (idx, npc) in self.npcs.iter().enumerate() {
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let target_pos = npc.ability_target_pos();
            let Some(dist_sq) =
                npc_plunger_cone_dist_sq(origin_arr, axis, vec3_to_arr(target_pos), range_m)
            else {
                continue;
            };
            if best.is_none_or(|(_, _, b_sq)| dist_sq < b_sq) {
                best = Some((idx, target_pos, dist_sq));
            }
        }
        let (idx, hit_pos, _) = best?;
        let lm = self.npcs[idx].landmark();
        let is_chicken = self.npcs[idx].role == NpcRole::Chicken;
        let yank_vel = compute_npc_yank_vel(origin_arr, vec3_to_arr(hit_pos), pull_speed);
        self.ragdoll_npc(idx, arr_to_vec3(yank_vel));
        Some((hit_pos, lm, is_chicken))
    }

    /// Startle all non-ragdolled NPCs within `radius` meters of `center` into panic sprint.
    pub fn startle_in_radius(&mut self, center: Vector3, radius: f32) -> usize {
        let radius_sq = radius * radius;
        let mut count = 0;
        for npc in &mut self.npcs {
            if npc.ragdoll.is_none() && (npc.pos - center).length_squared() <= radius_sq {
                npc.panic_timer = 4.0;
                if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                    && let Some(sim) = &mut self.ped_sim
                    && let Some(ped) = sim.pedestrians.get_mut(ped_id)
                {
                    ped.externally_controlled = true;
                }
                let away = npc.pos - center;
                let away_xz = Vector3::new(away.x, 0.0, away.z);
                if away_xz.length_squared() > 0.01 {
                    npc.walk_dir = away_xz.normalized();
                }
                count += 1;
            }
        }
        count
    }

    /// Launch NPC `idx` into active invisible-proxy ragdoll physics driving its real sculpted rig.
    pub fn ragdoll_npc(&mut self, idx: usize, kick_vel: Vector3) {
        self.enter_ragdoll_for_npc(idx, kick_vel, 1.0);
    }

    fn enter_ragdoll_for_npc(&mut self, idx: usize, kick_vel: Vector3, spin_scale: f32) {
        if idx >= self.npcs.len() {
            return;
        }
        if self.npcs[idx].is_grabbed() || self.npcs[idx].pinned_by_mjolnir {
            return;
        }
        self.npcs[idx].clear_standing_behavior_timers();
        let grav_scale = effective_npc_ragdoll_gravity_scale(
            self.npcs[idx].balloon_count,
            self.npcs[idx].balloon_timer_secs,
            self.time_scale,
        );
        let time_scale = self.time_scale;

        if let NpcOwner::PathPedestrian(ped_id) = self.npcs[idx].owner
            && let Some(sim) = &mut self.ped_sim
            && let Some(ped) = sim.pedestrians.get_mut(ped_id)
        {
            ped.externally_controlled = true;
        }

        if let Some(r) = &mut self.npcs[idx].ragdoll {
            for rb in &mut r.bodies {
                if rb.is_instance_valid() && rb.is_inside_tree() {
                    rb.set_gravity_scale(grav_scale);
                }
            }
            apply_ragdoll_launch_velocities(r, kick_vel, spin_scale, time_scale);
            r.timer = RAGDOLL_DURATION_SECS;
            return;
        }

        let is_chicken = self.npcs[idx].person_kind.is_none();
        let spawn_y = match self.npcs[idx].person_kind {
            Some(kind) => spawn_pelvis_y_for_spec(&self.assets.skinned_person(kind).skeleton_spec),
            None => -CHICKEN_MESH_OFFSET_Y_M,
        };
        let origin = self.npcs[idx].pos + Vector3::new(0.0, spawn_y, 0.0);
        if !is_finite_vec3(origin) || !self.root.is_instance_valid() || !self.root.is_inside_tree() {
            return;
        }
        let yaw = wrap_angle_rad(self.npcs[idx].yaw);

        let rig_is_reusable = |r: &NpcRagdoll| -> bool {
            r.root.is_instance_valid()
                && r.root.is_inside_tree()
                && r.pelvis.is_instance_valid()
                && r.bodies.iter().all(|b| b.is_instance_valid())
                && r.shapes.iter().all(|s| s.is_instance_valid())
        };
        let mut r = if is_chicken {
            let mut found = None;
            while let Some(pooled) = self.chicken_ragdoll_pool.pop() {
                if rig_is_reusable(&pooled) {
                    found = Some(pooled);
                    break;
                }
            }
            match found {
                Some(pooled) => pooled,
                None => self.alloc_chicken_ragdoll_rig(origin, yaw),
            }
        } else {
            let mut found = None;
            while let Some(pooled) = self.human_ragdoll_pool.pop() {
                if rig_is_reusable(&pooled) {
                    found = Some(pooled);
                    break;
                }
            }
            match found {
                Some(pooled) => pooled,
                None => self.alloc_human_ragdoll_rig(origin, yaw),
            }
        };

        if !r.root.is_instance_valid() {
            return;
        }
        let root_basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
        r.root.set_process_mode(ProcessMode::INHERIT);
        r.root.set_transform(Transform3D::new(root_basis, origin));
        r.root.reset_physics_interpolation();
        for (i, (rb, cs)) in r.bodies.iter_mut().zip(r.shapes.iter_mut()).enumerate() {
            let local_pos = if r.is_chicken {
                Vector3::ZERO
            } else {
                arr_to_vec3(HUMAN_RAGDOLL_PARTS[i].local_offset_m)
            };
            if rb.is_instance_valid() {
                rb.set_transform(Transform3D::new(Basis::IDENTITY, local_pos));
                rb.reset_physics_interpolation();
                rb.set_gravity_scale(grav_scale);
                rb.set_freeze_enabled(false);
                rb.set_sleeping(false);
                rb.set_angular_velocity(Vector3::ZERO);
            }
            if cs.is_instance_valid() {
                cs.set_disabled(false);
            }
        }
        apply_ragdoll_launch_velocities(&mut r, kick_vel, spin_scale, time_scale);
        if self.npcs[idx].rubber_bounce_timer_secs > 0.0 {
            apply_bouncy_material_to_ragdoll(&mut r, &self.assets.bouncy_ragdoll_physics_mat);
        } else if self.npcs[idx].cryo_timer_secs > 0.0 {
            apply_cryo_material_to_ragdoll(&mut r, &self.assets.cryo_ragdoll_physics_mat);
        }
        r.is_grabbed = false;
        r.grabbed_part_idx = None;
        r.timer = RAGDOLL_DURATION_SECS;
        r.gag_cooldown = 0.0;
        r.root.set_visible(true);

        // Keep the real sculpted character/chicken node visible and sync it immediately on frame 0!
        if self.npcs[idx].node.is_instance_valid() {
            self.npcs[idx].node.set_visible(true);
            self.npcs[idx].vis_culled = false;
        }
        self.npcs[idx].ragdoll = Some(r);
        sync_npc_visuals_from_ragdoll(&mut self.npcs[idx], &self.assets.skinned_people);
        if self.npcs[idx].node.is_instance_valid() {
            self.npcs[idx].node.reset_physics_interpolation();
        }
    }

    /// Find the closest biteable (standing or ragdolled, non-grabbed) NPC within `max_dist_m`.
    pub fn find_nearest_biteable_npc(
        &self,
        pos: Vector3,
        max_dist_m: f32,
    ) -> Option<BiteableNpcMatch> {
        if !max_dist_m.is_finite() || max_dist_m <= 0.0 {
            return None;
        }
        let max_dist_sq = max_dist_m * max_dist_m;
        let mut best: Option<(BiteableNpcMatch, f32)> = None;

        for npc in &self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let d_sq = if let Some(r) = &npc.ragdoll {
                let mut min_part_sq = f32::INFINITY;
                for rb in &r.bodies {
                    if rb.is_instance_valid() && rb.is_inside_tree() {
                        let p = rb.get_global_position();
                        if p.is_finite() {
                            min_part_sq = min_part_sq.min((p - pos).length_squared());
                        }
                    }
                }
                if !min_part_sq.is_finite() {
                    continue;
                }
                min_part_sq
            } else {
                let center_y = if npc.person_kind.is_some() {
                    STANDING_BITE_CENTER_Y_M
                } else {
                    CHICKEN_BITE_CENTER_Y_M
                };
                let to_feet = (npc.pos - pos).length_squared();
                let to_body = (npc.pos + Vector3::new(0.0, center_y, 0.0) - pos).length_squared();
                to_feet.min(to_body)
            };

            if d_sq <= max_dist_sq && best.as_ref().is_none_or(|(_, b_sq)| d_sq < *b_sq) {
                best = Some((
                    BiteableNpcMatch {
                        id: npc.id,
                        label: npc.display_label(),
                        dist_m: d_sq.sqrt(),
                        is_ragdolled: npc.ragdoll.is_some(),
                        is_chicken: npc.person_kind.is_none(),
                    },
                    d_sq,
                ));
            }
        }
        best.map(|(m, _)| m)
    }

    /// Bite and latch onto NPC `id` (whether standing or already ragdolled), collapsing a standing
    /// person gently into ragdoll and latching onto whichever body part is closest to `mouth_pos`.
    pub fn bite_and_grab_npc(
        &mut self,
        id: u64,
        mouth_pos: Vector3,
        pull_dir: Vector3,
    ) -> Option<GrabbedNpcInfo> {
        let idx = self.npc_index_by_id(id)?;
        if self.npcs[idx].pinned_by_mjolnir {
            return None;
        }
        let newly_ragdolled = self.npcs[idx].ragdoll.is_none();

        if newly_ragdolled {
            if self.time_frozen {
                return None;
            }
            let horiz = Vector3::new(pull_dir.x, 0.0, pull_dir.z);
            let dir = if horiz.length_squared() > 1.0e-4 {
                horiz.normalized()
            } else {
                self.npcs[idx].walk_dir.normalized_or_zero()
            };
            let trip_vel = dir * NPC_BITE_TRIP_SPEED_MPS + Vector3::new(0.0, BITE_TRIP_UP_VEL_MPS, 0.0);
            self.enter_ragdoll_for_npc(idx, trip_vel, BITE_TRIP_SPIN_SCALE);
        }

        let npc = self.npcs.get_mut(idx)?;
        let r = npc.ragdoll.as_mut()?;

        // Latch onto the live body part closest to the ferret's snout (legs/torso/arm/head).
        let mut best_part = 0_usize;
        let mut best_sq = f32::INFINITY;
        for (p_idx, rb) in r.bodies.iter().enumerate() {
            if rb.is_instance_valid() && rb.is_inside_tree() {
                let d_sq = (rb.get_global_position() - mouth_pos).length_squared();
                if d_sq < best_sq {
                    best_sq = d_sq;
                    best_part = p_idx;
                }
            }
        }

        r.is_grabbed = true;
        r.grabbed_part_idx = Some(best_part);
        r.timer = r.timer.max(RAGDOLL_DURATION_SECS * 0.65);
        let is_chicken = r.is_chicken;
        let collision_bodies = r
            .bodies
            .iter()
            .filter(|rb| rb.is_instance_valid())
            .cloned()
            .collect();

        npc.panic_after_ragdoll = true;

        Some(GrabbedNpcInfo {
            id: npc.id,
            label: npc.display_label(),
            is_chicken,
            newly_ragdolled,
            landmark: npc.landmark(),
            grabbed_part_idx: best_part,
            collision_bodies,
        })
    }

    /// Drag a latched ragdolled NPC by its bitten limb using the moving-frame critically damped
    /// solver (`compute_ragdoll_drag_vel`), pausing recovery while held. Returns `false` if invalid
    /// or snapped beyond `RAGDOLL_DRAG_BREAK_DIST_M`.
    pub fn pull_grabbed_npc(&mut self, id: u64, anchor: Vector3, anchor_vel: Vector3) -> bool {
        if self.time_frozen {
            return self.npc_index_by_id(id).is_some_and(|idx| {
                self.npcs
                    .get(idx)
                    .and_then(|n| n.ragdoll.as_ref())
                    .is_some_and(|r| r.is_grabbed && !r.bodies.is_empty())
            });
        }
        if !is_finite_vec3(anchor) || !is_finite_vec3(anchor_vel) {
            return false;
        }
        let Some(idx) = self.npc_index_by_id(id) else {
            return false;
        };
        let Some(npc) = self.npcs.get_mut(idx) else {
            return false;
        };
        let Some(r) = &mut npc.ragdoll else {
            return false;
        };
        if r.bodies.is_empty() {
            r.is_grabbed = false;
            r.grabbed_part_idx = None;
            return false;
        }
        let part_idx = r.grabbed_part_idx.unwrap_or(0).min(r.bodies.len() - 1);
        if !r.bodies[part_idx].is_instance_valid() || !r.bodies[part_idx].is_inside_tree() {
            r.is_grabbed = false;
            r.grabbed_part_idx = None;
            return false;
        }

        let part_pos = r.bodies[part_idx].get_global_position();
        let part_vel = r.bodies[part_idx].get_linear_velocity();
        let TetherStep::Held { velocity } = compute_ragdoll_drag_vel(
            vec3_to_arr(part_pos),
            vec3_to_arr(part_vel),
            vec3_to_arr(anchor),
            vec3_to_arr(anchor_vel),
            FIXED_PHYSICS_DT_SECS,
        ) else {
            r.is_grabbed = false;
            r.grabbed_part_idx = None;
            r.timer = r.timer.min(RELEASED_RAGDOLL_RECOVERY_SECS);
            if npc.despawn_on_release {
                self.despawn_npc_at(idx);
            }
            return false;
        };

        for rb in &mut r.bodies {
            if rb.is_instance_valid() && rb.is_inside_tree() {
                rb.set_sleeping(false);
            }
        }
        let grabbed_ang = r.bodies[part_idx].get_angular_velocity();
        r.bodies[part_idx].set_linear_velocity(arr_to_vec3(velocity));
        r.bodies[part_idx].set_angular_velocity(grabbed_ang * RAGDOLL_DRAG_ANGULAR_DAMP);

        // Cooperatively transfer horizontal drag momentum through the skeletal chain so pulling a
        // light limb (1 kg leg/arm) slides the full 10 kg ragdoll smoothly over ground friction
        // without stretching or snapping the bite tether, while gravity keeps non-grabbed limbs trailing.
        if !r.is_chicken {
            let target_vx = velocity[0];
            let target_vz = velocity[2];
            for (b_idx, rb) in r.bodies.iter_mut().enumerate() {
                if b_idx == part_idx || !rb.is_instance_valid() || !rb.is_inside_tree() {
                    continue;
                }
                let is_core = b_idx == HumanRagdollPart::Pelvis.index()
                    || b_idx == HumanRagdollPart::Torso.index();
                let follow = if is_core {
                    DRAG_CORE_HORIZ_FOLLOW_ALPHA
                } else {
                    DRAG_LIMB_HORIZ_FOLLOW_ALPHA
                };
                let cur_v = rb.get_linear_velocity();
                let next_vx = cur_v.x + (target_vx - cur_v.x) * follow;
                let next_vz = cur_v.z + (target_vz - cur_v.z) * follow;
                rb.set_linear_velocity(Vector3::new(next_vx, cur_v.y, next_vz));
                if is_core {
                    let ang = rb.get_angular_velocity();
                    rb.set_angular_velocity(ang * RAGDOLL_DRAG_ANGULAR_DAMP);
                }
            }
        }
        for rb in &mut r.bodies {
            clamp_ragdoll_body_live(rb);
        }

        r.is_grabbed = true;
        r.timer = r.timer.max(RAGDOLL_DURATION_SECS * 0.65);
        true
    }

    /// Release a dragged NPC cleanly onto the ground so it flops briefly and scrambles up in panic.
    pub fn release_grabbed_npc(&mut self, id: u64) {
        let Some(idx) = self.npc_index_by_id(id) else {
            return;
        };
        if self.npcs[idx].despawn_on_release {
            self.despawn_npc_at(idx);
            return;
        }
        if let Some(r) = &mut self.npcs[idx].ragdoll {
            r.is_grabbed = false;
            r.grabbed_part_idx = None;
            r.timer = r.timer.min(RELEASED_RAGDOLL_RECOVERY_SECS);
        }
    }

    /// Coordinately launch a grabbed ragdolled NPC across all bodies with velocity clamping.
    pub fn throw_grabbed_npc(&mut self, id: u64, vel: Vector3) -> bool {
        self.throw_grabbed_npc_inner(id, vel, None)
    }

    /// Freeze-aware dragged NPC throw: queues a deferred launch in `queue` while Time Stop is
    /// active, or launches scaled by `self.time_scale` so Bullet Time preserves exact slow-mo arcs.
    pub fn throw_grabbed_npc_with_freeze(
        &mut self,
        id: u64,
        vel: Vector3,
        queue: &mut DeferredTimeStopQueue,
    ) -> bool {
        self.throw_grabbed_npc_inner(id, vel, Some(queue))
    }

    fn throw_grabbed_npc_inner(
        &mut self,
        id: u64,
        vel: Vector3,
        queue: Option<&mut DeferredTimeStopQueue>,
    ) -> bool {
        let frozen = self.time_frozen;
        let t_scale = self.time_scale;
        let Some(idx) = self.npc_index_by_id(id) else {
            return false;
        };
        let Some(r) = &mut self.npcs[idx].ragdoll else {
            return false;
        };
        r.is_grabbed = false;
        r.grabbed_part_idx = None;
        if frozen {
            if let Some(q) = queue {
                q.record_npc_hit(id, vec3_to_arr(vel));
            } else {
                let scaled = vel * t_scale;
                let count = r.bodies.len().min(HUMAN_RAGDOLL_PART_COUNT);
                for slot in &mut r.saved_freeze_lin_vels[..count] {
                    *slot = scaled;
                }
            }
            r.timer = RAGDOLL_DURATION_SECS;
            r.gag_cooldown = 0.0;
            return true;
        }
        apply_ragdoll_launch_velocities(r, vel, 1.0, t_scale);
        r.timer = RAGDOLL_DURATION_SECS;
        r.gag_cooldown = 0.0;
        true
    }

    /// Bounce active non-grabbed NPC ragdolls off `Trampoline`, `Geyser`, and `PinballBumper` triggers.
    pub fn step_gag_launches(&mut self, gags: &[GagTrigger]) -> u32 {
        if self.time_frozen {
            return 0;
        }
        let has_launch_gag = gags.iter().any(|g| {
            matches!(
                g.kind,
                GagKind::Trampoline | GagKind::Geyser | GagKind::PinballBumper
            )
        });
        if !has_launch_gag {
            return 0;
        }
        let t_scale = self.time_scale;
        let mut launched = 0_u32;
        for npc in &mut self.npcs {
            if npc.pinned_by_mjolnir {
                continue;
            }
            let Some(r) = &mut npc.ragdoll else {
                continue;
            };
            if r.is_grabbed {
                continue;
            }
            if r.gag_cooldown > 0.0 {
                r.gag_cooldown = (r.gag_cooldown - FIXED_PHYSICS_DT_SECS * t_scale).max(0.0);
                continue;
            }
            if !r.pelvis.is_instance_valid() || !r.pelvis.is_inside_tree() {
                continue;
            }
            let pos = r.pelvis.get_global_position();
            let pos_arr = vec3_to_arr(pos);
            for g in gags {
                if (pos - g.pos).length_squared() > g.radius * g.radius {
                    continue;
                }
                let Some(launch_vel) = compute_gag_launch_vel(
                    g.kind,
                    vec3_to_arr(g.pos),
                    vec3_to_arr(g.dir),
                    g.power,
                    pos_arr,
                    RAGDOLL_MAX_SPEED_MPS,
                ) else {
                    continue;
                };
                apply_ragdoll_launch_velocities(r, arr_to_vec3(launch_vel), 1.0, t_scale);
                r.gag_cooldown = GAG_LAUNCH_COOLDOWN_SECS;
                r.timer = r.timer.max(RAGDOLL_DURATION_SECS * 0.75);
                launched += 1;
                break;
            }
        }
        launched
    }

    /// Ragdoll non-grabbed, non-pinned NPCs in a forward cone `(origin, dir, range_m, half_angle_cos)`
    /// into slippery low-friction icy curling slides; restores normal ragdoll friction when
    /// `cryo_timer_secs` expires in `update(dt)`.
    #[allow(clippy::too_many_arguments)]
    pub fn freeze_npcs_in_cone(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        slide_power: f32,
        duration_secs: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        if !duration_secs.is_finite() || duration_secs <= 0.0 || !slide_power.is_finite() {
            return Vec::new();
        }
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let frozen = self.time_frozen;
        let mut hits = Vec::new();
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed() || self.npcs[i].pinned_by_mjolnir {
                continue;
            }
            let target_pos = self.npcs[i].ability_target_pos();
            let Some(kick_arr) = compute_npc_cryo_slide_kick(
                origin_arr,
                dir_arr,
                vec3_to_arr(target_pos),
                range_m,
                half_angle_cos,
                slide_power,
            ) else {
                continue;
            };
            let is_chicken = self.npcs[i].role == NpcRole::Chicken;
            let lm = self.npcs[i].landmark();
            self.npcs[i].cryo_timer_secs = self.npcs[i].cryo_timer_secs.max(duration_secs);
            if frozen {
                queue.record_npc_hit(self.npcs[i].id, kick_arr);
                hits.push((lm, is_chicken));
                continue;
            }
            self.enter_ragdoll_for_npc(i, arr_to_vec3(kick_arr), CRYO_NPC_SLIDE_SPIN_SCALE);
            if let Some(r) = &mut self.npcs[i].ragdoll {
                apply_cryo_material_to_ragdoll(r, &self.assets.cryo_ragdoll_physics_mat);
                r.timer = r.timer.max(duration_secs.clamp(0.5, 6.0));
            }
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Make standing NPCs and chickens within `radius_m` of `dot_pos` frantically sprint toward
    /// `dot_pos` during `update` and dive-ragdoll when arriving within `1.4 m`.
    pub fn trigger_red_dot_chase(
        &mut self,
        dot_pos: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !dot_pos.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - dot_pos).length_squared() > radius_sq {
                continue;
            }
            npc.red_dot_timer_secs = npc.red_dot_timer_secs.max(duration_secs);
            npc.red_dot_target = dot_pos;
            npc.disco_timer_secs = 0.0;
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Tie shoelaces of standing NPCs within `radius_m` of `center`, making them visibly hop
    /// stiff-legged like a potato-sack race during `update` until tripping when the timer ends or bumped.
    pub fn trigger_shoelace_hop(
        &mut self,
        center: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - center).length_squared() > radius_sq {
                continue;
            }
            npc.shoelace_timer_secs = npc.shoelace_timer_secs.max(duration_secs);
            npc.disco_timer_secs = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Clear and populate caller's scratch `out_ids` with up to `max_count` nearest non-grabbed,
    /// non-pinned NPC IDs inside `(origin, dir, range_m, half_angle_cos)` with zero heap allocations.
    pub fn collect_npcs_in_cone(
        &self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        max_count: usize,
        out_ids: &mut Vec<u64>,
    ) {
        out_ids.clear();
        if max_count == 0 {
            return;
        }
        let origin_arr = vec3_to_arr(origin);
        let Some(axis) = arr_normalize_opt(vec3_to_arr(dir)) else {
            return;
        };
        let cap = max_count.min(NPC_CONE_COLLECT_STACK_CAP);
        let mut stack_buf = [(f32::INFINITY, 0_u64); NPC_CONE_COLLECT_STACK_CAP];
        let mut count = 0_usize;
        for npc in &self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let target_pos = npc.ability_target_pos();
            let Some(dist_sq) = npc_cone_target_dist_sq(
                origin_arr,
                axis,
                vec3_to_arr(target_pos),
                range_m,
                half_angle_cos,
            ) else {
                continue;
            };
            insert_nearest_npc_candidate(&mut stack_buf, &mut count, cap, dist_sq, npc.id);
        }
        for &(_, id) in &stack_buf[..count] {
            out_ids.push(id);
        }
    }

    /// Trigger gentle ragdoll if standing and smoothly pull NPC `id`'s pelvis toward `target_pos`
    /// for Psi-Crane, Bubble Lift, and Cotton-Candy Katamari.
    pub fn hover_npc_by_id(&mut self, id: u64, target_pos: Vector3, pull_gain: f32) -> bool {
        if self.time_frozen
            || !target_pos.is_finite()
            || !pull_gain.is_finite()
            || pull_gain <= 0.0
        {
            return false;
        }
        let Some(idx) = self.npc_index_by_id(id) else {
            return false;
        };
        if self.npcs[idx].is_grabbed() || self.npcs[idx].pinned_by_mjolnir {
            return false;
        }
        let time_scale = self.time_scale;
        if self.npcs[idx].ragdoll.is_none() {
            let cur = self.npcs[idx].ability_target_pos();
            let Some(init_vel) = compute_npc_hover_vel(
                vec3_to_arr(cur),
                [0.0; 3],
                vec3_to_arr(target_pos),
                pull_gain.min(4.5),
                time_scale,
            ) else {
                return false;
            };
            self.enter_ragdoll_for_npc(idx, arr_to_vec3(init_vel), NPC_HOVER_INIT_SPIN_SCALE);
            if let Some(r) = &mut self.npcs[idx].ragdoll {
                r.timer = r.timer.max(NPC_HOVER_MIN_TIMER_SECS);
            }
            return true;
        }
        let Some(r) = &mut self.npcs[idx].ragdoll else {
            return false;
        };
        if !r.pelvis.is_instance_valid() || !r.pelvis.is_inside_tree() {
            return false;
        }
        let pelvis_pos = r.pelvis.get_global_position();
        let pelvis_vel = r.pelvis.get_linear_velocity();
        let Some(next_vel_arr) = compute_npc_hover_vel(
            vec3_to_arr(pelvis_pos),
            vec3_to_arr(pelvis_vel),
            vec3_to_arr(target_pos),
            pull_gain,
            time_scale,
        ) else {
            return false;
        };
        let next_vel = arr_to_vec3(next_vel_arr);
        r.timer = r.timer.max(NPC_HOVER_MIN_TIMER_SECS);
        r.pelvis.set_sleeping(false);
        r.pelvis.set_linear_velocity(next_vel);
        let pelvis_ang = r.pelvis.get_angular_velocity();
        r.pelvis
            .set_angular_velocity(pelvis_ang * NPC_HOVER_ANGULAR_DAMP_FACTOR);
        for (b_idx, rb) in r.bodies.iter_mut().enumerate() {
            if !rb.is_instance_valid() || !rb.is_inside_tree() {
                continue;
            }
            if b_idx != HumanRagdollPart::Pelvis.index() {
                rb.set_sleeping(false);
                let cur_v = rb.get_linear_velocity();
                let blended = cur_v + (next_vel - cur_v) * NPC_HOVER_LIMB_FOLLOW_ALPHA;
                rb.set_linear_velocity(blended);
                let ang = rb.get_angular_velocity();
                rb.set_angular_velocity(ang * NPC_HOVER_ANGULAR_DAMP_FACTOR);
            }
            clamp_ragdoll_body_live(rb);
        }
        true
    }

    /// Cosmic Mjolnir pin/unpin on NPC `id` without colliding with Time Stop freeze state.
    pub fn pin_npc_by_id(&mut self, id: u64, pinned: bool) -> bool {
        let Some(idx) = self.npc_index_by_id(id) else {
            return false;
        };
        if pinned {
            if self.npcs[idx].is_grabbed() {
                return false;
            }
            self.npcs[idx].clear_standing_behavior_timers();
            if self.npcs[idx].ragdoll.is_none() && !self.time_frozen {
                self.enter_ragdoll_for_npc(idx, Vector3::new(0.0, -0.5, 0.0), 0.1);
            }
            self.npcs[idx].pinned_by_mjolnir = true;
            if let Some(r) = &mut self.npcs[idx].ragdoll {
                r.saved_freeze_lin_vels = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
                r.saved_freeze_ang_vels = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
                r.timer = r.timer.max(RAGDOLL_DURATION_SECS);
                for rb in &mut r.bodies {
                    if rb.is_instance_valid() && rb.is_inside_tree() {
                        rb.set_freeze_mode(FreezeMode::KINEMATIC);
                        rb.set_freeze_enabled(true);
                        rb.set_linear_velocity(Vector3::ZERO);
                        rb.set_angular_velocity(Vector3::ZERO);
                    }
                }
            }
            return true;
        }
        self.npcs[idx].pinned_by_mjolnir = false;
        let frozen = self.time_frozen;
        if let Some(r) = &mut self.npcs[idx].ragdoll {
            if !frozen {
                for rb in &mut r.bodies {
                    if rb.is_instance_valid() && rb.is_inside_tree() {
                        rb.set_freeze_enabled(false);
                        rb.set_sleeping(false);
                    }
                }
            }
            r.timer = r.timer.min(RELEASED_RAGDOLL_RECOVERY_SECS);
        }
        true
    }

    /// Teleport standing or ragdolled NPCs within `radius_m` of `portal_a` or `portal_b`
    /// (with `portal_cooldown_secs <= 0.0`) to the opposite portal conserving full velocity.
    pub fn teleport_npcs_through_portal(
        &mut self,
        portal_a: Vector3,
        portal_b: Vector3,
        radius_m: f32,
        cooldown_secs: f32,
    ) -> usize {
        if self.time_frozen || !cooldown_secs.is_finite() || cooldown_secs < 0.0 {
            return 0;
        }
        let pa = vec3_to_arr(portal_a);
        let pb = vec3_to_arr(portal_b);
        let safe_cd = cooldown_secs.max(NPC_PORTAL_MIN_COOLDOWN_SECS);
        let skinned_people = &self.assets.skinned_people;
        let mut ped_sim = self.ped_sim.as_mut();
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.portal_cooldown_secs > 0.0 {
                continue;
            }
            let check_pos = npc.ability_target_pos();
            let Some((delta_arr, _dst_portal)) =
                compute_npc_portal_delta(vec3_to_arr(check_pos), pa, pb, radius_m)
            else {
                continue;
            };
            let delta = arr_to_vec3(delta_arr);
            if let Some(r) = &mut npc.ragdoll {
                let body_count = r.bodies.len().min(HUMAN_RAGDOLL_PART_COUNT);
                let mut saved_xfs = [Transform3D::IDENTITY; HUMAN_RAGDOLL_PART_COUNT];
                let mut saved_lin = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
                let mut saved_ang = [Vector3::ZERO; HUMAN_RAGDOLL_PART_COUNT];
                let mut valid = [false; HUMAN_RAGDOLL_PART_COUNT];
                for i in 0..body_count {
                    let rb = &r.bodies[i];
                    if rb.is_instance_valid() && rb.is_inside_tree() {
                        saved_xfs[i] = rb.get_global_transform();
                        saved_lin[i] = arr_to_vec3(clamp_vec3_len(
                            vec3_to_arr(rb.get_linear_velocity()),
                            RAGDOLL_MAX_SPEED_MPS,
                        ));
                        saved_ang[i] = arr_to_vec3(clamp_vec3_len(
                            vec3_to_arr(rb.get_angular_velocity()),
                            NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S,
                        ));
                        valid[i] = true;
                    }
                }
                if r.root.is_instance_valid() && r.root.is_inside_tree() {
                    let root_pos = r.root.get_global_position();
                    r.root.set_global_position(root_pos + delta);
                }
                for i in 0..body_count {
                    if valid[i] {
                        let rb = &mut r.bodies[i];
                        let shifted = Transform3D::new(saved_xfs[i].basis, saved_xfs[i].origin + delta);
                        rb.set_global_transform(shifted);
                        rb.set_sleeping(false);
                        rb.set_linear_velocity(saved_lin[i]);
                        rb.set_angular_velocity(saved_ang[i]);
                        clamp_ragdoll_body_live(rb);
                    }
                }
                sync_npc_visuals_from_ragdoll(npc, skinned_people);
            } else {
                npc.pos += delta;
                if npc.node.is_instance_valid() {
                    npc.node.set_position(npc.pos);
                    npc.last_written_pos = npc.pos;
                    npc.pose_dirty = false;
                }
                if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                    && let Some(sim) = ped_sim.as_deref_mut()
                    && let Some(ped) = sim.pedestrians.get_mut(ped_id)
                {
                    ped.pos = [npc.pos.x, npc.pos.y, npc.pos.z];
                }
            }
            npc.portal_cooldown_secs = safe_cd;
            count += 1;
        }
        count
    }

    /// Snap-Brick *YOWCH!* hop-topple for standing NPCs stepping within `radius_m` of `pos`,
    /// freeze-aware via `queue` and returning `(owner_landmark, is_chicken)` per tripped NPC.
    pub fn trip_npcs_on_bricks(
        &mut self,
        pos: Vector3,
        radius_m: f32,
        hop_power: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        let brick_arr = vec3_to_arr(pos);
        let frozen = self.time_frozen;
        let mut hits = Vec::new();
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed()
                || self.npcs[i].pinned_by_mjolnir
                || self.npcs[i].ragdoll.is_some()
            {
                continue;
            }
            let npc_pos = self.npcs[i].pos;
            let walk_dir = self.npcs[i].walk_dir;
            let Some(kick_arr) = compute_npc_brick_yowch_kick(
                brick_arr,
                vec3_to_arr(npc_pos),
                vec3_to_arr(walk_dir),
                radius_m,
                hop_power,
            ) else {
                continue;
            };
            let is_chicken = self.npcs[i].role == NpcRole::Chicken;
            let lm = self.npcs[i].landmark();
            self.npcs[i].clear_standing_behavior_timers();
            if frozen {
                queue.record_npc_hit(self.npcs[i].id, kick_arr);
                hits.push((lm, is_chicken));
                continue;
            }
            self.enter_ragdoll_for_npc(i, arr_to_vec3(kick_arr), NPC_BRICK_YOWCH_SPIN_SCALE);
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Trigger Wi-Fi Jammer dizzy blind spinning on standing NPCs within `radius_m` of `center`;
    /// spinning NPCs trip into ragdolls if bumping the ferret, a vehicle, or a steep ledge.
    pub fn trigger_wifi_spin(
        &mut self,
        center: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - center).length_squared() > radius_sq {
                continue;
            }
            npc.clear_standing_behavior_timers();
            npc.wifi_spin_timer_secs = duration_secs;
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Lull standing NPCs within `radius_m` of `center` into a drowsy cartoon nap for `nap_secs`.
    pub fn trigger_snooze_nap(
        &mut self,
        center: Vector3,
        radius_m: f32,
        nap_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !nap_secs.is_finite()
            || nap_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - center).length_squared() > radius_sq {
                continue;
            }
            npc.clear_standing_behavior_timers();
            npc.snooze_timer_secs = nap_secs;
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Startle every currently snoozing NPC straight into the air with vertical velocity
    /// `launch_y_mps` (freeze-aware via `queue`), returning `(owner_landmark, is_chicken)` per launch.
    pub fn wake_snoozing_npcs_launch(
        &mut self,
        launch_y_mps: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        if !launch_y_mps.is_finite() || launch_y_mps <= 0.0 {
            return Vec::new();
        }
        let frozen = self.time_frozen;
        let mut hits = Vec::new();
        for i in 0..self.npcs.len() {
            if self.npcs[i].snooze_timer_secs <= 0.0
                || self.npcs[i].is_grabbed()
                || self.npcs[i].pinned_by_mjolnir
                || self.npcs[i].ragdoll.is_some()
            {
                continue;
            }
            self.npcs[i].snooze_timer_secs = 0.0;
            let kick_arr =
                compute_snooze_wake_launch_vel(vec3_to_arr(self.npcs[i].walk_dir), launch_y_mps);
            let is_chicken = self.npcs[i].role == NpcRole::Chicken;
            let lm = self.npcs[i].landmark();
            if frozen {
                queue.record_npc_hit(self.npcs[i].id, kick_arr);
                hits.push((lm, is_chicken));
                continue;
            }
            self.enter_ragdoll_for_npc(i, arr_to_vec3(kick_arr), SNOOZE_WAKE_SPIN_SCALE);
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Freeze standing NPCs within `radius_m` of `center` stiff in a jaunty selfie pose facing
    /// the camera for `duration_secs`.
    pub fn trigger_selfie_freeze(
        &mut self,
        center: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - center).length_squared() > radius_sq {
                continue;
            }
            npc.clear_standing_behavior_timers();
            npc.selfie_freeze_timer_secs = duration_secs;
            npc.panic_timer = 0.0;
            let to_cam = Vector3::new(center.x - npc.pos.x, 0.0, center.z - npc.pos.z);
            if to_cam.length_squared() > 0.01 {
                npc.walk_dir = to_cam.normalized();
                npc.yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
            }
            if npc.node.is_instance_valid() {
                npc.sync_node_pose_if_changed(
                    npc.pos,
                    Vector3::new(SELFIE_POSE_PITCH_RAD, npc.yaw, SELFIE_POSE_ROLL_RAD),
                );
            }
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Over-caffeinate standing NPCs within `radius_m` of `center` into a 2.2x frantic jittery
    /// sprint for `duration_secs`.
    pub fn trigger_espresso_hyper(
        &mut self,
        center: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - center).length_squared() > radius_sq {
                continue;
            }
            npc.clear_standing_behavior_timers();
            npc.espresso_timer_secs = duration_secs;
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Compel standing NPCs within `radius_m` of `center` to line up single-file along
    /// `center + dir * (slot * 1.35 m)` for `duration_secs`.
    pub fn trigger_vip_queue(
        &mut self,
        center: Vector3,
        dir: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !dir.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        let dir_arr = vec3_to_arr(dir);
        let line_axis = arr_normalize_opt([dir_arr[0], 0.0, dir_arr[2]]).unwrap_or([0.0, 0.0, 1.0]);
        let radius_sq = radius_m * radius_m;
        let mut slot = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - center).length_squared() > radius_sq {
                continue;
            }
            let anchor = compute_vip_queue_anchor(center_arr, dir_arr, slot);
            npc.clear_standing_behavior_timers();
            npc.vip_queue_timer_secs = duration_secs;
            npc.vip_queue_anchor = arr_to_vec3(anchor);
            // Face the head of the queue once standing in slot.
            npc.walk_dir = Vector3::new(-line_axis[0], 0.0, -line_axis[2]);
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            slot += 1;
        }
        slot
    }

    /// Blind standing NPCs inside pie trajectory cylinder `(origin, dir, range_m, radius_m)` so
    /// they stumble erratically for `duration_secs` before pratfalling into ragdolls.
    pub fn trigger_pie_blind(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !duration_secs.is_finite() || duration_secs <= 0.0 {
            return 0;
        }
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            let center_pos = npc.ability_target_pos();
            let inside = npc_point_inside_beam(
                origin_arr,
                dir_arr,
                vec3_to_arr(center_pos),
                range_m,
                radius_m,
            ) || (npc.person_kind.is_some()
                && npc_point_inside_beam(
                    origin_arr,
                    dir_arr,
                    vec3_to_arr(npc.pos + Vector3::new(0.0, STANDING_UPPER_CHEST_Y_M, 0.0)),
                    range_m,
                    radius_m,
                ));
            if !inside {
                continue;
            }
            npc.clear_standing_behavior_timers();
            npc.pie_blind_timer_secs = duration_secs;
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Squash non-grabbed NPCs within `radius_m` of `center` down to pancake `scale.y = 0.20` for
    /// `duration_secs`; smoothly restores back to full height on expiry in `update(dt)`.
    pub fn flatten_npcs_in_radius(
        &mut self,
        center: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let skinned_people = &self.assets.skinned_people;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() {
                continue;
            }
            if (npc.current_pos() - center).length_squared() > radius_sq {
                continue;
            }
            npc.flatten_timer_secs = npc.flatten_timer_secs.max(duration_secs);
            npc.current_flatten_y_scale = NPC_FLATTEN_TARGET_Y_SCALE;
            if npc.ragdoll.is_some() {
                sync_npc_visuals_from_ragdoll(npc, skinned_people);
            } else if npc.node.is_instance_valid() {
                let eff_scale = npc.effective_scale_vec();
                npc.node.set_scale(eff_scale);
            }
            count += 1;
        }
        count
    }

    /// Attach a helium balloon to NPC `id` (stacking up to `5`), ragdolling and gently floating
    /// them upward with negative `gravity_scale` for `duration_secs`; restores on expiry.
    pub fn attach_helium_balloon_to_npc(&mut self, id: u64, duration_secs: f32) -> u8 {
        if !duration_secs.is_finite() || duration_secs <= 0.0 {
            return 0;
        }
        let Some(idx) = self.npc_index_by_id(id) else {
            return 0;
        };
        if self.npcs[idx].is_grabbed() || self.npcs[idx].pinned_by_mjolnir {
            return 0;
        }
        let next_count = self.npcs[idx]
            .balloon_count
            .saturating_add(1)
            .min(NPC_MAX_BALLOONS);
        self.npcs[idx].balloon_count = next_count;
        self.npcs[idx].balloon_timer_secs = self.npcs[idx].balloon_timer_secs.max(duration_secs);

        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        if !frozen && self.npcs[idx].ragdoll.is_none() {
            let init_kick = Vector3::new(0.0, NPC_BALLOON_INIT_LIFT_MPS, 0.0);
            self.enter_ragdoll_for_npc(idx, init_kick, NPC_BALLOON_SPIN_SCALE);
        }
        let grav = effective_npc_ragdoll_gravity_scale(
            next_count,
            self.npcs[idx].balloon_timer_secs,
            time_scale,
        );
        if let Some(r) = &mut self.npcs[idx].ragdoll {
            r.timer = r.timer.max(duration_secs.clamp(NPC_BALLOON_MIN_RAGDOLL_TIMER_SECS, 8.0));
            let rise_nudge = (NPC_BALLOON_INIT_LIFT_MPS
                + 0.35 * (next_count.saturating_sub(1)) as f32)
                .min(NPC_BALLOON_MAX_RISE_SPEED_MPS)
                * time_scale;
            for rb in &mut r.bodies {
                if !rb.is_instance_valid() || !rb.is_inside_tree() {
                    continue;
                }
                rb.set_gravity_scale(grav);
                if !frozen {
                    rb.set_sleeping(false);
                    let mut v = rb.get_linear_velocity();
                    v.y = v.y.max(rise_nudge);
                    rb.set_linear_velocity(v);
                    clamp_ragdoll_body_live(rb);
                }
            }
        }
        next_count
    }

    /// Turn NPC `id` into a high-bounce (`0.95` restitution) pinball ragdoll for `duration_secs`;
    /// normal ragdoll material restores automatically on expiry in `update(dt)`.
    pub fn apply_rubber_chicken_bounce_npc(&mut self, id: u64, duration_secs: f32) -> bool {
        if !duration_secs.is_finite() || duration_secs <= 0.0 {
            return false;
        }
        let Some(idx) = self.npc_index_by_id(id) else {
            return false;
        };
        if self.npcs[idx].is_grabbed() || self.npcs[idx].pinned_by_mjolnir {
            return false;
        }
        self.npcs[idx].rubber_bounce_timer_secs =
            self.npcs[idx].rubber_bounce_timer_secs.max(duration_secs);
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let golden_ratio = 0.5 * (1.0 + 5.0_f32.sqrt());
        let angle = (id as f32) * golden_ratio;
        let kick = Vector3::new(
            angle.cos() * NPC_RUBBER_BOUNCE_HORIZ_MPS,
            NPC_RUBBER_BOUNCE_UP_MPS,
            angle.sin() * NPC_RUBBER_BOUNCE_HORIZ_MPS,
        );
        if !frozen {
            if self.npcs[idx].ragdoll.is_none() {
                self.enter_ragdoll_for_npc(idx, kick, NPC_RUBBER_BOUNCE_SPIN_SCALE);
            } else if let Some(r) = &mut self.npcs[idx].ragdoll {
                apply_bouncy_material_to_ragdoll(r, &self.assets.bouncy_ragdoll_physics_mat);
                apply_ragdoll_launch_velocities(
                    r,
                    kick,
                    NPC_RUBBER_BOUNCE_SPIN_SCALE,
                    time_scale,
                );
                r.timer = r.timer.max(duration_secs.clamp(1.2, 6.0));
            }
        } else if let Some(r) = &mut self.npcs[idx].ragdoll {
            apply_bouncy_material_to_ragdoll(r, &self.assets.bouncy_ragdoll_physics_mat);
        }
        true
    }

    /// Quantum Swap-Shades exact position + velocity swap on NPC `id`, returning its previous
    /// `(old_pos, old_vel)` when the swap succeeds.
    pub fn swap_npc_pose_and_vel(
        &mut self,
        id: u64,
        new_pos: Vector3,
        new_vel: Vector3,
    ) -> Option<(Vector3, Vector3)> {
        if !new_pos.is_finite() || !new_vel.is_finite() {
            return None;
        }
        let idx = self.npc_index_by_id(id)?;
        if self.npcs[idx].is_grabbed() || self.npcs[idx].pinned_by_mjolnir {
            return None;
        }
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let clamped_new = arr_to_vec3(clamp_vec3_len(
            vec3_to_arr(new_vel),
            RAGDOLL_MAX_SPEED_MPS * time_scale,
        ));
        if self.npcs[idx].ragdoll.is_some() {
            let skinned_people = &self.assets.skinned_people;
            let npc = &mut self.npcs[idx];
            let r = npc.ragdoll.as_mut()?;
            if !r.pelvis.is_instance_valid() || !r.pelvis.is_inside_tree() {
                return None;
            }
            let old_pos = r.pelvis.get_global_position();
            let old_vel = if frozen {
                r.saved_freeze_lin_vels[0]
            } else {
                r.pelvis.get_linear_velocity()
            };
            let delta = new_pos - old_pos;
            let body_count = r.bodies.len().min(HUMAN_RAGDOLL_PART_COUNT);
            let mut saved_xfs = [Transform3D::IDENTITY; HUMAN_RAGDOLL_PART_COUNT];
            let mut valid = [false; HUMAN_RAGDOLL_PART_COUNT];
            for i in 0..body_count {
                let rb = &r.bodies[i];
                if rb.is_instance_valid() && rb.is_inside_tree() {
                    saved_xfs[i] = rb.get_global_transform();
                    valid[i] = true;
                }
            }
            if r.root.is_instance_valid() && r.root.is_inside_tree() {
                let root_pos = r.root.get_global_position();
                r.root.set_global_position(root_pos + delta);
            }
            for i in 0..body_count {
                if valid[i] {
                    let rb = &mut r.bodies[i];
                    rb.set_global_transform(Transform3D::new(
                        saved_xfs[i].basis,
                        saved_xfs[i].origin + delta,
                    ));
                    if frozen {
                        r.saved_freeze_lin_vels[i] = clamped_new;
                    } else {
                        rb.set_sleeping(false);
                        rb.set_linear_velocity(clamped_new);
                        clamp_ragdoll_body_live(rb);
                    }
                }
            }
            sync_npc_visuals_from_ragdoll(npc, skinned_people);
            return Some((old_pos, old_vel));
        }

        let old_pos = self.npcs[idx].pos;
        let old_vel = self.npcs[idx].walk_dir * self.npcs[idx].smoothed_speed_mps;
        self.npcs[idx].pos = new_pos;
        if self.npcs[idx].node.is_instance_valid() {
            self.npcs[idx].node.set_position(new_pos);
            self.npcs[idx].last_written_pos = new_pos;
            self.npcs[idx].pose_dirty = false;
        }
        if let NpcOwner::PathPedestrian(ped_id) = self.npcs[idx].owner
            && let Some(sim) = &mut self.ped_sim
            && let Some(ped) = sim.pedestrians.get_mut(ped_id)
        {
            ped.pos = [new_pos.x, new_pos.y, new_pos.z];
        }
        let speed_thresh_sq =
            NPC_SWAP_RAGDOLL_SPEED_THRESHOLD_MPS * NPC_SWAP_RAGDOLL_SPEED_THRESHOLD_MPS;
        if !frozen && new_vel.length_squared() > speed_thresh_sq {
            self.ragdoll_npc(idx, clamped_new);
        }
        Some((old_pos, old_vel))
    }

    /// Quick-Dry Cement Trap: locks crossing standing NPCs' ankles within `radius_m` of `pos` for
    /// `duration_secs` while they lean helplessly before timber-falling into ragdolls (queues
    /// timber-fall in `queue` when Time Stop is active).
    pub fn trigger_cement_trap(
        &mut self,
        pos: Vector3,
        radius_m: f32,
        duration_secs: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> Vec<(Option<LandmarkId>, bool)> {
        if !pos.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return Vec::new();
        }
        let radius_sq = radius_m * radius_m;
        let frozen = self.time_frozen;
        let mut hits = Vec::new();
        for npc in &mut self.npcs {
            if npc.is_grabbed()
                || npc.pinned_by_mjolnir
                || npc.ragdoll.is_some()
                || npc.cement_timer_secs > 0.0
            {
                continue;
            }
            if (npc.pos - pos).length_squared() > radius_sq {
                continue;
            }
            let is_chicken = npc.role == NpcRole::Chicken;
            let lm = npc.landmark();
            npc.clear_standing_behavior_timers();
            npc.cement_timer_secs = duration_secs;
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            if frozen {
                let dir = arr_normalize_opt([npc.walk_dir.x, 0.0, npc.walk_dir.z])
                    .unwrap_or([npc.yaw.sin(), 0.0, npc.yaw.cos()]);
                queue.record_npc_hit(
                    npc.id,
                    [
                        dir[0] * CEMENT_TIMBER_FWD_MPS,
                        CEMENT_TIMBER_UP_MPS,
                        dir[2] * CEMENT_TIMBER_FWD_MPS,
                    ],
                );
            }
            hits.push((lm, is_chicken));
        }
        hits
    }

    /// Pinata Candy Scramble: standing NPCs within `radius_m` of `candy_pos` sprint eagerly toward
    /// `candy_pos` and dive into a chaotic ragdoll pileup on arrival.
    pub fn trigger_candy_scramble(
        &mut self,
        candy_pos: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !candy_pos.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut count = 0_usize;
        for npc in &mut self.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir || npc.ragdoll.is_some() {
                continue;
            }
            if (npc.pos - candy_pos).length_squared() > radius_sq {
                continue;
            }
            npc.clear_standing_behavior_timers();
            npc.candy_scramble_timer_secs = duration_secs;
            npc.candy_target = candy_pos;
            npc.panic_timer = 0.0;
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner
                && let Some(sim) = &mut self.ped_sim
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = true;
            }
            count += 1;
        }
        count
    }

    /// Horizon-Flipper sideways gravity pull on non-grabbed, non-pinned NPCs within `radius_m` of
    /// `center` for fixed step `dt` (zero heap allocations).
    pub fn apply_sideways_gravity_npcs(
        &mut self,
        center: Vector3,
        radius_m: f32,
        accel: Vector3,
        dt: f32,
    ) -> usize {
        if self.time_frozen
            || !center.is_finite()
            || !accel.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !dt.is_finite()
            || dt <= 0.0
        {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        let accel_arr = vec3_to_arr(accel);
        let Some(init_vel_arr) = compute_npc_sideways_gravity_init_vel(accel_arr) else {
            return 0;
        };
        let radius_sq = radius_m * radius_m;
        let time_scale = self.time_scale;
        let mut affected = 0_usize;
        for i in 0..self.npcs.len() {
            if self.npcs[i].is_grabbed() || self.npcs[i].pinned_by_mjolnir {
                continue;
            }
            let npc_pos = self.npcs[i].current_pos();
            if (npc_pos - center).length_squared() > radius_sq {
                continue;
            }
            if self.npcs[i].ragdoll.is_none() {
                self.enter_ragdoll_for_npc(
                    i,
                    arr_to_vec3(init_vel_arr),
                    SIDEWAYS_GRAVITY_NPC_INIT_SPIN_SCALE,
                );
                if let Some(r) = &mut self.npcs[i].ragdoll {
                    r.timer = r.timer.max(SIDEWAYS_GRAVITY_NPC_MIN_TIMER_SECS);
                }
                affected += 1;
                continue;
            }
            if let Some(r) = &mut self.npcs[i].ragdoll {
                r.timer = r.timer.max(SIDEWAYS_GRAVITY_NPC_MIN_TIMER_SECS);
                for rb in &mut r.bodies {
                    if !rb.is_instance_valid() || !rb.is_inside_tree() {
                        continue;
                    }
                    let pos = rb.get_global_position();
                    let vel = rb.get_linear_velocity();
                    let Some(next_vel) = compute_npc_sideways_gravity_vel(
                        center_arr,
                        vec3_to_arr(pos),
                        vec3_to_arr(vel),
                        radius_m,
                        accel_arr,
                        dt * time_scale,
                    ) else {
                        continue;
                    };
                    let clamped = clamp_vec3_len(next_vel, RAGDOLL_MAX_SPEED_MPS * time_scale);
                    rb.set_sleeping(false);
                    rb.set_linear_velocity(arr_to_vec3(clamped));
                    clamp_ragdoll_body_live(rb);
                }
                affected += 1;
            }
        }
        affected
    }

    /// Fixed-tick simulation update stepping outdoor path traversal, building interior roaming,
    /// vehicle avoidance, disco dance, shrink restoration, panic/grounding, and ragdoll recovery
    /// with zero per-frame allocations. Respects Time Stop freeze and Bullet Time dilation.
    pub fn update(
        &mut self,
        dt: f32,
        map: &IslandMap,
        ferret_pos: Vector3,
        vehicle_positions: &[[f32; 3]],
    ) {
        self.scratch_ped_positions.clear();
        if self.time_frozen || !dt.is_finite() || dt <= 0.0 {
            for npc in &self.npcs {
                if npc.ragdoll.is_none() {
                    self.scratch_ped_positions
                        .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                }
            }
            return;
        }

        let world_dt = dt;
        if let Some(sim) = &mut self.ped_sim {
            sim.step(world_dt, map, vehicle_positions);
        }

        let mut recovered = std::mem::take(&mut self.scratch_recovered);
        recovered.clear();
        let mut pending_ragdolls = std::mem::take(&mut self.scratch_pending_ragdolls);
        pending_ragdolls.clear();

        let landmark_navs = &self.landmark_navs;
        let mut ped_sim = self.ped_sim.as_mut();
        let biome_moods = self.biome_moods;
        let story_local_acts = self.story_local_acts;
        let skinned_people = &self.assets.skinned_people;
        let ragdoll_core_mat = &self.assets.ragdoll_physics_mat;
        let ragdoll_limb_mat = &self.assets.ragdoll_limb_physics_mat;
        let cryo_ragdoll_mat = &self.assets.cryo_ragdoll_physics_mat;
        let bouncy_ragdoll_mat = &self.assets.bouncy_ragdoll_physics_mat;
        let time_scale = self.time_scale;
        let mut roam_dist_delta = 0.0_f32;
        let inv_dt = if world_dt > 1e-4 {
            world_dt.recip()
        } else {
            0.0
        };

        let traffic_yield_range_sq = TRAFFIC_YIELD_REPORT_RANGE_M * TRAFFIC_YIELD_REPORT_RANGE_M;

        for (i, npc) in self.npcs.iter_mut().enumerate() {
            let fdx = ferret_pos.x - npc.pos.x;
            let fdz = ferret_pos.z - npc.pos.z;
            let ferret_dist_sq = fdx * fdx + fdz * fdz;

            npc.update_visibility_and_shadow_lod(ferret_dist_sq);

            if npc.vis_culled
                && npc.ragdoll.is_none()
                && !npc.pinned_by_mjolnir
                && !npc.has_active_standing_override()
                && !npc.has_active_body_effect()
            {
                continue;
            }

            let district = if let NpcOwner::PathPedestrian(ped_id) = npc.owner {
                ped_sim
                    .as_deref()
                    .and_then(|s| s.pedestrians.get(ped_id))
                    .map_or_else(|| npc.resolve_cached_district(map), |p| p.district)
            } else {
                npc.resolve_cached_district(map)
            };
            npc.anim.biome_mood = mood_for_district(district, &biome_moods);
            npc.order_march_district = district == District::Megalopolis;
            npc.story_act = story_local_act_for_npc(npc, &story_local_acts);

            if npc.portal_cooldown_secs > 0.0 {
                npc.portal_cooldown_secs = (npc.portal_cooldown_secs - world_dt).max(0.0);
            }
            let mut mat_expired = false;
            if npc.cryo_timer_secs > 0.0 {
                npc.cryo_timer_secs = (npc.cryo_timer_secs - world_dt).max(0.0);
                if npc.cryo_timer_secs <= 0.0 {
                    mat_expired = true;
                }
            }
            if npc.rubber_bounce_timer_secs > 0.0 {
                npc.rubber_bounce_timer_secs = (npc.rubber_bounce_timer_secs - world_dt).max(0.0);
                if npc.rubber_bounce_timer_secs <= 0.0 {
                    mat_expired = true;
                }
            }
            let mut balloon_expired = false;
            if npc.balloon_timer_secs > 0.0 {
                npc.balloon_timer_secs = (npc.balloon_timer_secs - world_dt).max(0.0);
                if npc.balloon_timer_secs <= 0.0 {
                    npc.balloon_count = 0;
                    balloon_expired = true;
                }
            }

            let shrink_changed = (npc.shrink_timer_secs > 0.0
                || (npc.visual_scale - 1.0).abs() > 0.001)
                && step_npc_shrink_scale(
                    &mut npc.shrink_timer_secs,
                    &mut npc.visual_scale,
                    npc.shrink_target_scale,
                    world_dt,
                );
            let flatten_changed = (npc.flatten_timer_secs > 0.0
                || (npc.current_flatten_y_scale - 1.0).abs() > 0.001)
                && step_npc_flatten_y_scale(
                    &mut npc.flatten_timer_secs,
                    &mut npc.current_flatten_y_scale,
                    world_dt,
                );

            if let Some(r) = &mut npc.ragdoll {
                if mat_expired {
                    if npc.rubber_bounce_timer_secs > 0.0 {
                        apply_bouncy_material_to_ragdoll(r, bouncy_ragdoll_mat);
                    } else if npc.cryo_timer_secs > 0.0 {
                        apply_cryo_material_to_ragdoll(r, cryo_ragdoll_mat);
                    } else {
                        restore_normal_material_to_ragdoll(r, ragdoll_core_mat, ragdoll_limb_mat);
                    }
                }
                if balloon_expired {
                    let normal_grav = gravity_scale_for_time_dilation(1.0, time_scale);
                    for rb in &mut r.bodies {
                        if rb.is_instance_valid() && rb.is_inside_tree() {
                            rb.set_gravity_scale(normal_grav);
                            rb.set_sleeping(false);
                        }
                    }
                } else if npc.balloon_count > 0
                    && npc.balloon_timer_secs > 0.0
                    && !npc.pinned_by_mjolnir
                {
                    r.timer = r.timer.max(NPC_BALLOON_MIN_RAGDOLL_TIMER_SECS);
                    let h_damp = (1.0 - NPC_BALLOON_HORIZ_DAMP_PER_S * world_dt).clamp(0.75, 1.0);
                    let max_rise = NPC_BALLOON_MAX_RISE_SPEED_MPS * time_scale;
                    for rb in &mut r.bodies {
                        if !rb.is_instance_valid() || !rb.is_inside_tree() {
                            continue;
                        }
                        rb.set_sleeping(false);
                        let mut v = rb.get_linear_velocity();
                        v.x *= h_damp;
                        v.z *= h_damp;
                        if v.y > max_rise {
                            v.y = max_rise;
                        }
                        rb.set_linear_velocity(v);
                    }
                }
                if npc.pinned_by_mjolnir {
                    r.timer = r.timer.max(RAGDOLL_DURATION_SECS * 0.65);
                    sync_npc_visuals_from_ragdoll(npc, skinned_people);
                    continue;
                }
                for rb in &mut r.bodies {
                    clamp_ragdoll_body_live(rb);
                }
                if r.is_grabbed {
                    r.timer = r.timer.max(RAGDOLL_DURATION_SECS * 0.65);
                } else {
                    r.timer -= world_dt;
                }
                let pelvis_speed = if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
                    r.pelvis.get_linear_velocity().length()
                } else {
                    0.0
                };
                if !r.is_grabbed && should_ragdoll_recover(r.timer, pelvis_speed) {
                    let recover = if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
                        r.pelvis.get_global_position()
                    } else {
                        npc.pos
                    };
                    recover_npc_pose(npc, recover, ferret_pos, map, landmark_navs, &mut ped_sim);
                    npc.smoothed_speed_mps = 0.0;
                    if npc.node.is_instance_valid() {
                        let eff_scale = npc.effective_scale_vec();
                        let safe_rot = Vector3::new(0.0, wrap_angle_rad(npc.yaw), 0.0);
                        if is_finite_vec3(npc.pos) {
                            npc.node.set_position(npc.pos);
                            npc.last_written_pos = npc.pos;
                        }
                        npc.node.set_rotation(safe_rot);
                        npc.last_written_rot = safe_rot;
                        npc.pose_dirty = false;
                        npc.node.set_scale(eff_scale);
                        npc.node.reset_physics_interpolation();
                        if let Some(skel) = npc.skeleton.as_mut()
                            && skel.is_instance_valid()
                        {
                            skel.reset_bone_poses();
                        }
                        npc.node.set_visible(true);
                        npc.vis_culled = false;
                    }
                    recovered.push(i);
                } else {
                    sync_npc_visuals_from_ragdoll(npc, skinned_people);
                }
                continue;
            }

            if !npc.node.is_instance_valid() {
                continue;
            }

            if shrink_changed || flatten_changed {
                let eff_scale = npc.effective_scale_vec();
                npc.node.set_scale(eff_scale);
            }

            if npc.pinned_by_mjolnir {
                if ferret_dist_sq <= traffic_yield_range_sq {
                    self.scratch_ped_positions
                        .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                }
                continue;
            }

            npc.phase += world_dt;

            // Quick-Dry Cement Trap: ankles locked in place while leaning until TIMBER! ragdoll fall.
            if npc.cement_timer_secs > 0.0 {
                npc.cement_timer_secs = (npc.cement_timer_secs - world_dt).max(0.0);
                if npc.cement_timer_secs <= 0.0 {
                    let fwd = npc.walk_dir.normalized_or_zero();
                    let dir = if fwd.length_squared() > 1.0e-4 {
                        fwd
                    } else {
                        Vector3::new(npc.yaw.sin(), 0.0, npc.yaw.cos())
                    };
                    let timber_vel = dir * CEMENT_TIMBER_FWD_MPS
                        + Vector3::new(0.0, CEMENT_TIMBER_UP_MPS, 0.0);
                    pending_ragdolls.push((i, timber_vel, CEMENT_TIMBER_SPIN_SCALE));
                    continue;
                }
                let progress =
                    (1.0 - (npc.cement_timer_secs / 2.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                let pitch = CEMENT_STRUGGLE_MAX_PITCH_RAD * (0.25 + 0.75 * progress);
                let wobble = (npc.phase * 14.0).sin() * CEMENT_STRUGGLE_WOBBLE_RAD;
                npc.sync_node_pose_if_changed(npc.pos, Vector3::new(pitch, npc.yaw, wobble));
                if let Some(kind) = npc.person_kind {
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        0.0,
                        ferret_pos,
                        true,
                    );
                }
                if ferret_dist_sq <= traffic_yield_range_sq {
                    self.scratch_ped_positions
                        .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                }
                continue;
            }

            // Selfie-Flash Mannequin Freeze: stands completely stiff in pose until timer expires.
            if npc.selfie_freeze_timer_secs > 0.0 {
                npc.selfie_freeze_timer_secs = (npc.selfie_freeze_timer_secs - world_dt).max(0.0);
                if npc.selfie_freeze_timer_secs <= 0.0 {
                    npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                    release_path_ped_if_idle(npc, &mut ped_sim);
                } else {
                    npc.sync_node_pose_if_changed(
                        npc.pos,
                        Vector3::new(SELFIE_POSE_PITCH_RAD, npc.yaw, SELFIE_POSE_ROLL_RAD),
                    );
                }
                if ferret_dist_sq <= traffic_yield_range_sq {
                    self.scratch_ped_positions
                        .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                }
                continue;
            }

            // Snooze-Alarm Nap: gently nods off in place until timer ends or rocket-woken!
            if npc.snooze_timer_secs > 0.0 {
                npc.snooze_timer_secs = (npc.snooze_timer_secs - world_dt).max(0.0);
                let slump = SNOOZE_SLUMP_PITCH_RAD
                    + (npc.phase * 1.6).sin() * SNOOZE_BREATH_AMP_RAD;
                let breathe_y = (npc.phase * 1.6).sin().abs() * 0.025;
                npc.sync_node_pose_if_changed(
                    npc.pos + Vector3::new(0.0, breathe_y, 0.0),
                    Vector3::new(slump, npc.yaw, 0.0),
                );
                if let Some(kind) = npc.person_kind {
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        0.0,
                        ferret_pos,
                        false,
                    );
                }
                if npc.snooze_timer_secs <= 0.0 {
                    npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                    release_path_ped_if_idle(npc, &mut ped_sim);
                }
                if ferret_dist_sq <= traffic_yield_range_sq {
                    self.scratch_ped_positions
                        .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                }
                continue;
            }

            // Shoelace-Bandit stiff-legged potato-sack hopping: trips into ragdoll when timer ends or bumped!
            if npc.shoelace_timer_secs > 0.0 {
                if npc.red_dot_timer_secs > 0.0 {
                    npc.red_dot_timer_secs = (npc.red_dot_timer_secs - world_dt).max(0.0);
                    let to_dot = Vector3::new(
                        npc.red_dot_target.x - npc.pos.x,
                        0.0,
                        npc.red_dot_target.z - npc.pos.z,
                    );
                    if to_dot.length_squared() > 0.01 {
                        npc.walk_dir = to_dot.normalized();
                        npc.yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
                    }
                }
                let bumped_by_ferret = (npc.pos - ferret_pos).length_squared()
                    <= SHOELACE_BUMP_RADIUS_M * SHOELACE_BUMP_RADIUS_M;
                let bumped_by_vehicle = vehicle_positions.iter().any(|vp| {
                    let dx = npc.pos.x - vp[0];
                    let dz = npc.pos.z - vp[2];
                    dx * dx + dz * dz
                        <= SHOELACE_VEHICLE_BUMP_RADIUS_M * SHOELACE_VEHICLE_BUMP_RADIUS_M
                });
                npc.shoelace_timer_secs = (npc.shoelace_timer_secs - world_dt).max(0.0);
                if bumped_by_ferret || bumped_by_vehicle || npc.shoelace_timer_secs <= 0.0 {
                    npc.shoelace_timer_secs = 0.0;
                    npc.red_dot_timer_secs = 0.0;
                    let fwd = npc.walk_dir.normalized_or_zero();
                    let dir = if fwd.length_squared() > 1.0e-4 {
                        fwd
                    } else {
                        Vector3::new(npc.yaw.sin(), 0.0, npc.yaw.cos())
                    };
                    let trip_vel = dir * SHOELACE_TRIP_SPEED_MPS
                        + Vector3::new(0.0, SHOELACE_TRIP_UP_MPS, 0.0);
                    pending_ragdolls.push((i, trip_vel, SHOELACE_TRIP_SPIN_SCALE));
                    continue;
                }
                npc.shoelace_phase += world_dt;
                let hop = compute_shoelace_hop_step(npc.shoelace_phase, world_dt);
                let next_x = npc.pos.x + npc.walk_dir.x * hop.forward_step_m;
                let next_z = npc.pos.z + npc.walk_dir.z * hop.forward_step_m;
                let next_y = if matches!(npc.owner, NpcOwner::Showcase(_)) {
                    map.height(next_x, next_z)
                } else {
                    ground_landmark_y(npc, map, next_x, next_z)
                };
                npc.pos = Vector3::new(next_x, next_y, next_z);
                npc.sync_node_pose_if_changed(
                    npc.pos + Vector3::new(0.0, hop.hop_y_m, 0.0),
                    Vector3::new(hop.pitch_rad, npc.yaw, hop.roll_rad),
                );
                if let Some(kind) = npc.person_kind {
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        0.45,
                        ferret_pos,
                        true,
                    );
                }
                self.scratch_ped_positions
                    .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                continue;
            }

            // Pie-in-the-Face blind erratic stumbling + pratfall on bump or expiry!
            if npc.pie_blind_timer_secs > 0.0 {
                let bumped_by_ferret = (npc.pos - ferret_pos).length_squared()
                    <= SHOELACE_BUMP_RADIUS_M * SHOELACE_BUMP_RADIUS_M;
                let bumped_by_vehicle = vehicle_positions.iter().any(|vp| {
                    let dx = npc.pos.x - vp[0];
                    let dz = npc.pos.z - vp[2];
                    dx * dx + dz * dz
                        <= SHOELACE_VEHICLE_BUMP_RADIUS_M * SHOELACE_VEHICLE_BUMP_RADIUS_M
                });
                npc.pie_blind_timer_secs = (npc.pie_blind_timer_secs - world_dt).max(0.0);
                if bumped_by_ferret || bumped_by_vehicle || npc.pie_blind_timer_secs <= 0.0 {
                    npc.pie_blind_timer_secs = 0.0;
                    let dir = Vector3::new(npc.yaw.sin(), 0.0, npc.yaw.cos());
                    let fall_vel =
                        dir * PIE_PRATFALL_SPEED_MPS + Vector3::new(0.0, PIE_PRATFALL_UP_MPS, 0.0);
                    pending_ragdolls.push((i, fall_vel, PIE_PRATFALL_SPIN_SCALE));
                    continue;
                }
                let step = compute_pie_blind_step(npc.phase, world_dt);
                npc.yaw = wrap_angle_rad(npc.yaw + step.yaw_delta_rad);
                npc.walk_dir = Vector3::new(npc.yaw.sin(), 0.0, npc.yaw.cos());
                let next_x = npc.pos.x + npc.walk_dir.x * step.step_m;
                let next_z = npc.pos.z + npc.walk_dir.z * step.step_m;
                let next_y = if matches!(npc.owner, NpcOwner::Showcase(_)) {
                    map.height(next_x, next_z)
                } else {
                    ground_landmark_y(npc, map, next_x, next_z)
                };
                npc.pos = Vector3::new(next_x, next_y, next_z);
                npc.sync_node_pose_if_changed(
                    npc.pos,
                    Vector3::new(step.pitch_rad, npc.yaw, step.roll_rad),
                );
                if let Some(kind) = npc.person_kind {
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        PIE_BLIND_WALK_SPEED_MPS,
                        ferret_pos,
                        true,
                    );
                }
                self.scratch_ped_positions
                    .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                continue;
            }

            // Wi-Fi Jammer dizzy blind spinning: trips into ragdoll if bumping ferret/vehicle/ledge!
            if npc.wifi_spin_timer_secs > 0.0 {
                let bumped_by_ferret = (npc.pos - ferret_pos).length_squared()
                    <= SHOELACE_BUMP_RADIUS_M * SHOELACE_BUMP_RADIUS_M;
                let bumped_by_vehicle = vehicle_positions.iter().any(|vp| {
                    let dx = npc.pos.x - vp[0];
                    let dz = npc.pos.z - vp[2];
                    dx * dx + dz * dz
                        <= SHOELACE_VEHICLE_BUMP_RADIUS_M * SHOELACE_VEHICLE_BUMP_RADIUS_M
                });
                npc.wifi_spin_timer_secs = (npc.wifi_spin_timer_secs - world_dt).max(0.0);
                let step = compute_wifi_spin_step(npc.phase, world_dt);
                npc.yaw = wrap_angle_rad(npc.yaw + step.yaw_delta_rad);
                npc.walk_dir = Vector3::new(npc.yaw.sin(), 0.0, npc.yaw.cos());
                let next_x = npc.pos.x + npc.walk_dir.x * step.drift_step_m;
                let next_z = npc.pos.z + npc.walk_dir.z * step.drift_step_m;
                let next_y = if matches!(npc.owner, NpcOwner::Showcase(_)) {
                    map.height(next_x, next_z)
                } else {
                    ground_landmark_y(npc, map, next_x, next_z)
                };
                let bumped_ledge = (next_y - npc.pos.y).abs() > WIFI_SPIN_LEDGE_DELTA_M;
                if bumped_by_ferret || bumped_by_vehicle || bumped_ledge {
                    npc.wifi_spin_timer_secs = 0.0;
                    let trip_vel = npc.walk_dir * WIFI_SPIN_TRIP_SPEED_MPS
                        + Vector3::new(0.0, WIFI_SPIN_TRIP_UP_MPS, 0.0);
                    pending_ragdolls.push((i, trip_vel, WIFI_SPIN_TRIP_SPIN_SCALE));
                    continue;
                }
                npc.pos = Vector3::new(next_x, next_y, next_z);
                npc.sync_node_pose_if_changed(
                    npc.pos,
                    Vector3::new(step.pitch_rad, npc.yaw, step.roll_rad),
                );
                if let Some(kind) = npc.person_kind {
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        WIFI_SPIN_DRIFT_SPEED_MPS,
                        ferret_pos,
                        true,
                    );
                }
                if npc.wifi_spin_timer_secs <= 0.0 {
                    npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                    release_path_ped_if_idle(npc, &mut ped_sim);
                }
                self.scratch_ped_positions
                    .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                continue;
            }

            // Pinata Candy Scramble: sprint eagerly & dive-pileup onto `candy_target`!
            if npc.candy_scramble_timer_secs > 0.0 {
                npc.candy_scramble_timer_secs =
                    (npc.candy_scramble_timer_secs - world_dt).max(0.0);
                let is_chicken = npc.role == NpcRole::Chicken;
                match compute_candy_scramble_step(
                    vec3_to_arr(npc.pos),
                    vec3_to_arr(npc.candy_target),
                    is_chicken,
                    world_dt,
                ) {
                    CandyScrambleStep::Pileup { launch_vel } => {
                        npc.candy_scramble_timer_secs = 0.0;
                        pending_ragdolls.push((
                            i,
                            arr_to_vec3(launch_vel),
                            CANDY_PILEUP_DIVE_SPIN_SCALE,
                        ));
                        continue;
                    }
                    CandyScrambleStep::Sprint {
                        next_xz,
                        dir_xz,
                        speed_mps,
                    } => {
                        let next_y = if matches!(npc.owner, NpcOwner::Showcase(_)) {
                            map.height(next_xz[0], next_xz[1])
                        } else {
                            ground_landmark_y(npc, map, next_xz[0], next_xz[1])
                        };
                        npc.pos = Vector3::new(next_xz[0], next_y, next_xz[1]);
                        npc.walk_dir = Vector3::new(dir_xz[0], 0.0, dir_xz[1]);
                        npc.yaw = dir_xz[0].atan2(dir_xz[1]);
                        if let Some(kind) = npc.person_kind {
                            npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                            step_human_skeleton_animation(
                                npc,
                                kind,
                                &skinned_people[kind.index()],
                                world_dt,
                                speed_mps,
                                ferret_pos,
                                true,
                            );
                        } else {
                            let hop = (npc.phase * 17.0).sin().abs() * 0.18;
                            npc.sync_node_pose_if_changed(
                                npc.pos + Vector3::new(0.0, hop, 0.0),
                                Vector3::new(0.16, npc.yaw, 0.0),
                            );
                        }
                        if npc.candy_scramble_timer_secs <= 0.0 {
                            release_path_ped_if_idle(npc, &mut ped_sim);
                        }
                        self.scratch_ped_positions
                            .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                        continue;
                    }
                }
            }

            // Red-Dot Cat-Eye obsession: NPCs & chickens sprint toward `red_dot_target` and dive within 1.4 m!
            if npc.red_dot_timer_secs > 0.0 {
                npc.red_dot_timer_secs = (npc.red_dot_timer_secs - world_dt).max(0.0);
                let is_chicken = npc.role == NpcRole::Chicken;
                match compute_red_dot_step(
                    vec3_to_arr(npc.pos),
                    vec3_to_arr(npc.red_dot_target),
                    is_chicken,
                    world_dt,
                ) {
                    RedDotStep::Dive { launch_vel } => {
                        npc.red_dot_timer_secs = 0.0;
                        pending_ragdolls.push((i, arr_to_vec3(launch_vel), RED_DOT_DIVE_SPIN_SCALE));
                        continue;
                    }
                    RedDotStep::Chase {
                        next_xz,
                        dir_xz,
                        speed_mps,
                    } => {
                        let next_y = if matches!(npc.owner, NpcOwner::Showcase(_)) {
                            map.height(next_xz[0], next_xz[1])
                        } else {
                            ground_landmark_y(npc, map, next_xz[0], next_xz[1])
                        };
                        npc.pos = Vector3::new(next_xz[0], next_y, next_xz[1]);
                        npc.walk_dir = Vector3::new(dir_xz[0], 0.0, dir_xz[1]);
                        npc.yaw = dir_xz[0].atan2(dir_xz[1]);
                        if let Some(kind) = npc.person_kind {
                            npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                            step_human_skeleton_animation(
                                npc,
                                kind,
                                &skinned_people[kind.index()],
                                world_dt,
                                speed_mps,
                                ferret_pos,
                                true,
                            );
                        } else {
                            let hop = (npc.phase * 16.0).sin().abs() * 0.16;
                            npc.sync_node_pose_if_changed(
                                npc.pos + Vector3::new(0.0, hop, 0.0),
                                Vector3::new(0.14, npc.yaw, 0.0),
                            );
                        }
                        if npc.red_dot_timer_secs <= 0.0 {
                            release_path_ped_if_idle(npc, &mut ped_sim);
                        }
                        self.scratch_ped_positions
                            .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                        continue;
                    }
                }
            }

            // VIP Rope Queue: march briskly into assigned line slot and stand politely waiting!
            if npc.vip_queue_timer_secs > 0.0 {
                npc.vip_queue_timer_secs = (npc.vip_queue_timer_secs - world_dt).max(0.0);
                let inst_speed_mps = match compute_vip_queue_step(
                    vec3_to_arr(npc.pos),
                    vec3_to_arr(npc.vip_queue_anchor),
                    world_dt,
                ) {
                    VipQueueStep::Walking {
                        next_xz,
                        dir_xz,
                        speed_mps,
                    } => {
                        let next_y = if matches!(npc.owner, NpcOwner::Showcase(_)) {
                            map.height(next_xz[0], next_xz[1])
                        } else {
                            ground_landmark_y(npc, map, next_xz[0], next_xz[1])
                        };
                        npc.pos = Vector3::new(next_xz[0], next_y, next_xz[1]);
                        npc.yaw = dir_xz[0].atan2(dir_xz[1]);
                        speed_mps
                    }
                    VipQueueStep::Waiting => {
                        let target_yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
                        let d_yaw = wrap_angle_rad(target_yaw - npc.yaw);
                        npc.yaw = wrap_angle_rad(npc.yaw + d_yaw * (8.0 * world_dt).clamp(0.0, 1.0));
                        0.0
                    }
                };
                if let Some(kind) = npc.person_kind {
                    npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        inst_speed_mps,
                        ferret_pos,
                        false,
                    );
                } else {
                    let fidget = (npc.phase * 3.5).sin().abs() * 0.04;
                    npc.sync_node_pose_if_changed(
                        npc.pos + Vector3::new(0.0, fidget, 0.0),
                        Vector3::new(0.0, npc.yaw, 0.0),
                    );
                }
                if npc.vip_queue_timer_secs <= 0.0 {
                    release_path_ped_if_idle(npc, &mut ped_sim);
                }
                self.scratch_ped_positions
                    .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                continue;
            }

            // Espresso Hyper-Sprint: 2.2x frantic jittery caffeinated zoomies!
            if npc.espresso_timer_secs > 0.0 {
                npc.espresso_timer_secs = (npc.espresso_timer_secs - world_dt).max(0.0);
                let is_chicken = npc.role == NpcRole::Chicken;
                let (next_xz, dir_xz, speed_mps, roll_rad) = compute_espresso_hyper_step(
                    vec3_to_arr(npc.pos),
                    vec3_to_arr(npc.home_pos),
                    vec3_to_arr(npc.walk_dir),
                    npc.phase,
                    is_chicken,
                    world_dt,
                );
                let next_y = if matches!(npc.owner, NpcOwner::Showcase(_)) {
                    map.height(next_xz[0], next_xz[1])
                } else {
                    ground_landmark_y(npc, map, next_xz[0], next_xz[1])
                };
                npc.pos = Vector3::new(next_xz[0], next_y, next_xz[1]);
                npc.walk_dir = Vector3::new(dir_xz[0], 0.0, dir_xz[1]);
                npc.yaw = dir_xz[0].atan2(dir_xz[1]);
                if let Some(kind) = npc.person_kind {
                    npc.sync_node_pose_if_changed(
                        npc.pos,
                        Vector3::new(0.08, npc.yaw, roll_rad),
                    );
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        speed_mps,
                        ferret_pos,
                        true,
                    );
                } else {
                    let hop = (npc.phase * 22.0).sin().abs() * 0.20;
                    npc.sync_node_pose_if_changed(
                        npc.pos + Vector3::new(0.0, hop, 0.0),
                        Vector3::new(0.14, npc.yaw, roll_rad),
                    );
                }
                if npc.espresso_timer_secs <= 0.0 {
                    npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                    release_path_ped_if_idle(npc, &mut ped_sim);
                }
                self.scratch_ped_positions
                    .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                continue;
            }

            // Contagious Disco Fever: visibly bounce, spin, and dance in place!
            if npc.disco_timer_secs > 0.0 {
                npc.disco_timer_secs = (npc.disco_timer_secs - world_dt).max(0.0);
                npc.disco_phase += world_dt;
                let dance = compute_disco_dance_step(npc.disco_phase, world_dt);
                npc.yaw = wrap_angle_rad(npc.yaw + dance.yaw_delta_rad);
                npc.sync_node_pose_if_changed(
                    npc.pos + Vector3::new(0.0, dance.bounce_y_m, 0.0),
                    Vector3::new(0.0, npc.yaw, dance.roll_rad),
                );
                if let Some(kind) = npc.person_kind {
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        NPC_DISCO_ANIM_SPEED_MPS,
                        ferret_pos,
                        true,
                    );
                }
                if npc.disco_timer_secs <= 0.0 {
                    npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                    release_path_ped_if_idle(npc, &mut ped_sim);
                }
                self.scratch_ped_positions
                    .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                continue;
            }

            let prev_pos = npc.pos;

            // Outdoor path-traversing pedestrians driven by canonical `PedestrianTrafficSim`.
            if let NpcOwner::PathPedestrian(ped_id) = npc.owner {
                let mut inst_speed_mps = 0.0_f32;
                let (bob, pitch, roll) = if npc.panic_timer > 0.0 {
                    let res = step_panic(npc, world_dt, map, None);
                    inst_speed_mps = (npc.pos.x - prev_pos.x).hypot(npc.pos.z - prev_pos.z) * inv_dt;
                    if npc.panic_timer <= 0.0
                        && let Some(sim) = ped_sim.as_deref_mut()
                        && let Some(ped) = sim.pedestrians.get_mut(ped_id)
                    {
                        ped.externally_controlled = false;
                        ped.pos = [npc.pos.x, npc.pos.y, npc.pos.z];
                    }
                    res
                } else if let Some(ped) = ped_sim
                    .as_deref()
                    .and_then(|s| s.pedestrians.get(ped_id))
                {
                    npc.pos = Vector3::new(ped.pos[0], ped.pos[1], ped.pos[2]);
                    npc.yaw = ped.yaw_rad;
                    npc.walk_dir = Vector3::new(ped.yaw_rad.sin(), 0.0, ped.yaw_rad.cos());
                    inst_speed_mps = if ped.pause_secs > 0.0 {
                        0.0
                    } else {
                        ped.speed_mps
                    };
                    let bob = if ped.pause_secs > 0.0 {
                        (npc.phase * 2.2).sin().abs() * 0.02
                    } else {
                        let stride_freq = (ped.speed_mps * 4.4).clamp(4.5, 11.0);
                        (npc.phase * stride_freq).sin().abs() * 0.055
                    };
                    let pitch = if ped.pause_secs > 0.0 || ped.speed_mps < 2.0 {
                        0.0
                    } else {
                        0.05
                    };
                    (bob, pitch, 0.0)
                } else {
                    (0.0, 0.0, 0.0)
                };

                if let Some(kind) = npc.person_kind {
                    npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                    step_human_skeleton_animation(
                        npc,
                        kind,
                        &skinned_people[kind.index()],
                        world_dt,
                        inst_speed_mps,
                        ferret_pos,
                        false,
                    );
                } else {
                    npc.sync_node_pose_if_changed(
                        npc.pos + Vector3::new(0.0, bob, 0.0),
                        Vector3::new(pitch, npc.yaw, roll),
                    );
                }
                if ferret_dist_sq <= traffic_yield_range_sq {
                    self.scratch_ped_positions
                        .push([npc.pos.x, npc.pos.y, npc.pos.z]);
                }
                continue;
            }

            // Skip behavior, terrain queries, and FFI updates for far off-visibility idle/patrol
            // landmark and showcase NPCs (never cull active standing gags or panic).
            let sim_cull_r = npc.sim_cull_radius_m();
            if npc.panic_timer <= 0.0 && ferret_dist_sq > sim_cull_r * sim_cull_r {
                continue;
            }

            // Landmark, showcase, & building-roaming NPCs.
            let nav_opt = match npc.owner {
                NpcOwner::Landmark(lm_id) => landmark_navs.get(&lm_id),
                NpcOwner::PathPedestrian(_) | NpcOwner::Showcase(_) => None,
            };

            let (bob, pitch, roll) = if npc.panic_timer > 0.0 {
                step_panic(npc, world_dt, map, nav_opt)
            } else {
                // Startle/step-aside check if a road vehicle comes very close to an outdoor landmark NPC.
                if npc.activity != NpcActivity::BuildingRoam
                    && npc.activity != NpcActivity::Perform
                    && npc.activity != NpcActivity::ShowcaseIdle
                {
                    maybe_step_aside_for_vehicle(npc, vehicle_positions);
                }
                step_landmark_npc_behavior(
                    npc,
                    world_dt,
                    map,
                    ferret_pos,
                    nav_opt,
                    &mut roam_dist_delta,
                )
            };

            if let Some(kind) = npc.person_kind {
                // Human NPCs stay cleanly grounded on root with smooth yaw; all stride bounce,
                // lean, hip sway, gestures, and head tracking come from the live Skeleton3D!
                let inst_speed_mps = (npc.pos.x - prev_pos.x).hypot(npc.pos.z - prev_pos.z) * inv_dt;
                npc.sync_node_pose_if_changed(npc.pos, Vector3::new(0.0, npc.yaw, 0.0));
                step_human_skeleton_animation(
                    npc,
                    kind,
                    &skinned_people[kind.index()],
                    world_dt,
                    inst_speed_mps,
                    ferret_pos,
                    false,
                );
            } else {
                npc.sync_node_pose_if_changed(
                    npc.pos + Vector3::new(0.0, bob, 0.0),
                    Vector3::new(pitch, npc.yaw, roll),
                );
            }

            // Report nearby outdoor non-indoor NPCs to `VehicleWorld` for pedestrian yielding.
            let is_indoor = nav_opt.is_some_and(|nav| {
                npc.activity == NpcActivity::BuildingRoam
                    && nav
                        .waypoints
                        .get(npc.roam_target_wp)
                        .is_some_and(|w| w.is_indoor)
            });
            if !is_indoor && ferret_dist_sq <= traffic_yield_range_sq {
                self.scratch_ped_positions
                    .push([npc.pos.x, npc.pos.y, npc.pos.z]);
            }
        }

        self.total_roam_distance_m += roam_dist_delta;

        for idx in recovered.drain(..) {
            if self.npcs[idx].despawn_on_release {
                self.despawn_npc_at(idx);
            } else if let Some(r) = self.npcs[idx].ragdoll.take() {
                self.release_ragdoll_rig(r);
            }
        }
        self.scratch_recovered = recovered;

        for (idx, kick_vel, spin_scale) in pending_ragdolls.drain(..) {
            self.enter_ragdoll_for_npc(idx, kick_vel, spin_scale);
        }
        self.scratch_pending_ragdolls = pending_ragdolls;
    }
}

fn apply_cryo_material_to_ragdoll(r: &mut NpcRagdoll, cryo_mat: &Gd<PhysicsMaterial>) {
    for rb in &mut r.bodies {
        if rb.is_instance_valid() {
            rb.set_physics_material_override(cryo_mat);
            rb.set_linear_damp(CRYO_NPC_LINEAR_DAMP);
        }
    }
}

fn apply_bouncy_material_to_ragdoll(r: &mut NpcRagdoll, bouncy_mat: &Gd<PhysicsMaterial>) {
    for rb in &mut r.bodies {
        if rb.is_instance_valid() {
            rb.set_physics_material_override(bouncy_mat);
            rb.set_linear_damp(NPC_RUBBER_BOUNCE_LINEAR_DAMP);
        }
    }
}

fn release_path_ped_if_idle(
    npc: &ChaosNpc,
    ped_sim: &mut Option<&mut PedestrianTrafficSim>,
) {
    if npc.has_active_standing_override() {
        return;
    }
    if let NpcOwner::PathPedestrian(ped_id) = npc.owner
        && let Some(sim) = ped_sim.as_deref_mut()
        && let Some(ped) = sim.pedestrians.get_mut(ped_id)
    {
        ped.externally_controlled = false;
        ped.pos = [npc.pos.x, npc.pos.y, npc.pos.z];
    }
}

fn restore_normal_material_to_ragdoll(
    r: &mut NpcRagdoll,
    core_mat: &Gd<PhysicsMaterial>,
    limb_mat: &Gd<PhysicsMaterial>,
) {
    for (idx, rb) in r.bodies.iter_mut().enumerate() {
        if !rb.is_instance_valid() {
            continue;
        }
        let mat = if !r.is_chicken
            && idx < HUMAN_RAGDOLL_PARTS.len()
            && HUMAN_RAGDOLL_PARTS[idx].part.is_extremity()
        {
            limb_mat
        } else {
            core_mat
        };
        rb.set_physics_material_override(mat);
        rb.set_linear_damp(RAGDOLL_LINEAR_DAMP);
    }
}

fn clamp_ragdoll_body_live(rb: &mut Gd<RigidBody3D>) {
    if !rb.is_instance_valid() || !rb.is_inside_tree() {
        return;
    }
    let lv = rb.get_linear_velocity();
    let lv_sq = lv.x * lv.x + lv.y * lv.y + lv.z * lv.z;
    if !lv.is_finite() || lv_sq > RAGDOLL_MAX_SPEED_MPS * RAGDOLL_MAX_SPEED_MPS {
        rb.set_linear_velocity(arr_to_vec3(clamp_vec3_len(
            vec3_to_arr(lv),
            RAGDOLL_MAX_SPEED_MPS,
        )));
    }
    let av = rb.get_angular_velocity();
    let av_sq = av.x * av.x + av.y * av.y + av.z * av.z;
    if !av.is_finite()
        || av_sq > NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S * NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S
    {
        rb.set_angular_velocity(arr_to_vec3(clamp_vec3_len(
            vec3_to_arr(av),
            NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S,
        )));
    }
}

/// Pure-Rust slow-mo-safe ragdoll launch velocity helper: derives pelvis tumble spin from
/// unscaled `kick_vel`, then multiplies both linear and angular velocities once by `time_scale`.
fn compute_scaled_ragdoll_launch(
    kick_vel: [f32; 3],
    spin_scale: f32,
    time_scale: f32,
) -> ([[f32; 3]; NPC_RAGDOLL_BODY_COUNT], [f32; 3]) {
    let safe_scale = sanitize_time_scale(time_scale);
    let safe_spin_scale = if spin_scale.is_finite() { spin_scale } else { 1.0 };
    let (mut part_vels, pelvis_spin) = compute_ragdoll_part_velocities(kick_vel, kick_vel);
    for v in &mut part_vels {
        v[0] *= safe_scale;
        v[1] *= safe_scale;
        v[2] *= safe_scale;
    }
    let scaled_spin = clamp_vec3_len(
        [
            pelvis_spin[0] * safe_spin_scale * safe_scale,
            pelvis_spin[1] * safe_spin_scale * safe_scale,
            pelvis_spin[2] * safe_spin_scale * safe_scale,
        ],
        NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S,
    );
    (part_vels, scaled_spin)
}

fn apply_ragdoll_launch_velocities(
    r: &mut NpcRagdoll,
    kick_vel: Vector3,
    spin_scale: f32,
    time_scale: f32,
) {
    let (part_vels, scaled_spin) =
        compute_scaled_ragdoll_launch(vec3_to_arr(kick_vel), spin_scale, time_scale);
    for (i, rb) in r.bodies.iter_mut().enumerate() {
        if !rb.is_instance_valid() || !rb.is_inside_tree() {
            continue;
        }
        rb.set_sleeping(false);
        let v = part_vels[i.min(part_vels.len() - 1)];
        rb.set_linear_velocity(arr_to_vec3(v));
    }
    if r.pelvis.is_instance_valid() && r.pelvis.is_inside_tree() {
        r.pelvis.set_angular_velocity(arr_to_vec3(scaled_spin));
    }
}

/// Drive the character's real sculpted `PersonRoot`/`Skeleton3D` (or `chicken_mesh`) directly from
/// the live invisible Jolt ragdoll physics bodies — zero sphere substitution, zero heap allocs.
fn sync_npc_visuals_from_ragdoll(
    npc: &mut ChaosNpc,
    skinned_people: &[SkinnedPersonMesh; PersonKind::COUNT],
) {
    let Some(r) = &npc.ragdoll else {
        return;
    };
    if !npc.node.is_instance_valid()
        || !npc.node.is_inside_tree()
        || !r.pelvis.is_instance_valid()
        || !r.pelvis.is_inside_tree()
    {
        return;
    }
    let pelvis_xf = r.pelvis.get_global_transform();
    if !is_finite_vec3(pelvis_xf.origin) {
        return;
    }
    let ortho_pelvis = safe_orthonormalized(pelvis_xf.basis);

    let eff_scale = npc.effective_scale_vec();
    if let Some(kind) = npc.person_kind
        && let Some(skel) = npc.skeleton.as_mut()
        && skel.is_instance_valid()
        && r.bodies.len() == HUMAN_RAGDOLL_PART_COUNT
    {
        let mut body_quats = [[0.0, 0.0, 0.0, 1.0]; HUMAN_RAGDOLL_PART_COUNT];
        for (i, rb) in r.bodies.iter().enumerate() {
            if rb.is_instance_valid() && rb.is_inside_tree() {
                let q = safe_basis_quaternion(rb.get_global_transform().basis);
                body_quats[i] = [q.x, q.y, q.z, q.w];
            }
        }
        let pelvis_speed = r.pelvis.get_linear_velocity().length();
        let skinned = &skinned_people[kind.index()];
        let profile = PersonAnimProfile::for_kind(kind);
        let pose = compute_ragdoll_person_pose(
            &body_quats,
            &skinned.skeleton_spec,
            &profile,
            pelvis_speed,
        );
        let scaled_basis = ortho_pelvis.scaled(eff_scale);
        npc.node
            .set_global_transform(Transform3D::new(scaled_basis, pelvis_xf.origin));
        npc.pose_dirty = true;
        npc.node.set_visible(true);
        apply_pose_to_skeleton(
            skel,
            &skinned.skeleton_spec,
            pose.hips_offset_m,
            &pose.bone_rotations,
        );
    } else {
        // Unskinned chicken NPC: follow the physics sphere directly while keeping chicken_mesh centered.
        let mesh_origin =
            pelvis_xf.origin + ortho_pelvis * Vector3::new(0.0, CHICKEN_MESH_OFFSET_Y_M * eff_scale.y, 0.0);
        let scaled_basis = ortho_pelvis.scaled(eff_scale);
        npc.node
            .set_global_transform(Transform3D::new(scaled_basis, mesh_origin));
        npc.pose_dirty = true;
        npc.node.set_visible(true);
    }
}

fn recover_npc_pose(
    npc: &mut ChaosNpc,
    recover: Vector3,
    ferret_pos: Vector3,
    map: &IslandMap,
    landmark_navs: &HashMap<LandmarkId, BuildingInteriorNav>,
    ped_sim: &mut Option<&mut PedestrianTrafficSim>,
) {
    let recover = if is_finite_vec3(recover) {
        recover
    } else {
        npc.home_pos
    };
    npc.cached_district = None;
    let should_panic = npc.panic_after_ragdoll;
    npc.panic_after_ragdoll = false;
    npc.panic_timer = if should_panic {
        let away = Vector3::new(recover.x - ferret_pos.x, 0.0, recover.z - ferret_pos.z);
        if away.length_squared() > 0.01 {
            npc.walk_dir = away.normalized();
            npc.yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
        }
        POST_BITE_PANIC_SECS
    } else {
        0.0
    };
    match npc.owner {
        NpcOwner::PathPedestrian(ped_id) => {
            let gy = pedestrian_surface_y(map, recover.x, recover.z);
            let home_gy = pedestrian_surface_y(map, npc.home_pos.x, npc.home_pos.z);
            let dry = resolve_dry_recovery_pos(
                [recover.x, recover.z],
                gy,
                vec3_to_arr(npc.home_pos),
                home_gy,
                SEA_LEVEL,
            );
            npc.pos = arr_to_vec3(dry);
            if let Some(sim) = ped_sim.as_deref_mut()
                && let Some(ped) = sim.pedestrians.get_mut(ped_id)
            {
                ped.externally_controlled = should_panic;
                ped.pos = dry;
            }
        }
        NpcOwner::Landmark(lm_id) => {
            if npc.activity == NpcActivity::BuildingRoam
                && let Some(nav) = landmark_navs.get(&lm_id)
                && !nav.waypoints.is_empty()
            {
                let wp_idx = nav.nearest_waypoint([recover.x, recover.y, recover.z]);
                let p = nav.world_positions[wp_idx];
                npc.pos = Vector3::new(p[0], p[1], p[2]);
                npc.roam_prev_wp = wp_idx;
                npc.roam_target_wp = nav.adj[wp_idx].first().copied().unwrap_or(wp_idx);
                npc.roam_dwell_secs = 0.4;
                return;
            }
            let gy = pedestrian_surface_y(map, recover.x, recover.z);
            if gy < SEA_LEVEL - RECOVER_WATER_MARGIN_M {
                let home_gy = pedestrian_surface_y(map, npc.home_pos.x, npc.home_pos.z);
                let dry = resolve_dry_recovery_pos(
                    [recover.x, recover.z],
                    gy,
                    vec3_to_arr(npc.home_pos),
                    home_gy,
                    SEA_LEVEL,
                );
                npc.pos = arr_to_vec3(dry);
            } else {
                let y = if npc.home_pos.y > gy + ELEVATED_FLOOR_PRESERVE_DELTA_M {
                    npc.home_pos.y
                } else {
                    gy
                };
                npc.pos = Vector3::new(recover.x, y, recover.z);
            }
        }
        NpcOwner::Showcase(_) => {
            let gy = map.height(recover.x, recover.z);
            let home_gy = map.height(npc.home_pos.x, npc.home_pos.z);
            let dry = resolve_dry_recovery_pos(
                [recover.x, recover.z],
                gy,
                vec3_to_arr(npc.home_pos),
                home_gy,
                SEA_LEVEL,
            );
            npc.pos = arr_to_vec3(dry);
        }
    }
}

fn maybe_step_aside_for_vehicle(npc: &mut ChaosNpc, vehicle_positions: &[[f32; 3]]) {
    let avoid_sq = VEHICLE_AVOID_RADIUS_M * VEHICLE_AVOID_RADIUS_M;
    for vp in vehicle_positions {
        let dx = npc.pos.x - vp[0];
        let dz = npc.pos.z - vp[2];
        let d_sq = dx * dx + dz * dz;
        if d_sq < avoid_sq && d_sq > 0.01 {
            let d = d_sq.sqrt();
            npc.walk_dir = Vector3::new(dx / d, 0.0, dz / d);
            npc.panic_timer = npc.panic_timer.max(1.2);
            return;
        }
    }
}

fn step_panic(
    npc: &mut ChaosNpc,
    dt: f32,
    map: &IslandMap,
    nav_opt: Option<&BuildingInteriorNav>,
) -> (f32, f32, f32) {
    npc.panic_timer = (npc.panic_timer - dt).max(0.0);
    let speed = if npc.role == NpcRole::Chicken {
        CHICKEN_PANIC_SPEED_MPS
    } else {
        PANIC_SPEED_MPS
    };
    let next = npc.pos + npc.walk_dir * speed * dt;
    let gy = if matches!(npc.owner, NpcOwner::Showcase(_)) {
        map.height(next.x, next.z)
    } else {
        pedestrian_surface_y(map, next.x, next.z)
    };
    let next_y = if npc.activity == NpcActivity::BuildingRoam
        && let Some(nav) = nav_opt
        && !nav.waypoints.is_empty()
    {
        let nearest = nav.nearest_waypoint([next.x, npc.pos.y, next.z]);
        let anchor = nav.world_positions[nearest];
        let horiz = (next.x - anchor[0]).hypot(next.z - anchor[2]);
        if horiz > 5.5 {
            // Steer back along interior/courtyard space instead of clipping through walls.
            let back_x = anchor[0] - npc.pos.x;
            let back_z = anchor[2] - npc.pos.z;
            let blen = back_x.hypot(back_z).max(0.01);
            npc.walk_dir = Vector3::new(back_x / blen, 0.0, back_z / blen);
        }
        npc.pos.y
    } else if npc.home_pos.y > gy + ELEVATED_FLOOR_PRESERVE_DELTA_M {
        npc.home_pos.y
    } else {
        gy
    };
    npc.pos = Vector3::new(next.x, next_y, next.z);
    npc.yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
    let bob = (npc.panic_timer * 14.0).sin().abs() * 0.24;
    (bob, 0.0, 0.0)
}

fn step_landmark_npc_behavior(
    npc: &mut ChaosNpc,
    dt: f32,
    map: &IslandMap,
    ferret_pos: Vector3,
    nav_opt: Option<&BuildingInteriorNav>,
    roam_dist_accum: &mut f32,
) -> (f32, f32, f32) {
    match npc.activity {
        NpcActivity::BuildingRoam => {
            if let Some(nav) = nav_opt {
                step_building_roam(npc, dt, nav, roam_dist_accum)
            } else {
                step_stroll(npc, dt, map, STROLL_SPEED_MPS)
            }
        }
        NpcActivity::PathWalk => step_stroll(npc, dt, map, STROLL_SPEED_MPS),
        NpcActivity::GuardPatrol => step_guard_patrol(npc, dt, map, ferret_pos),
        NpcActivity::Stroll => step_stroll(npc, dt, map, STROLL_SPEED_MPS),
        NpcActivity::Jog => step_jog_loop(npc, map),
        NpcActivity::Perform => {
            npc.yaw = npc.home_yaw + (npc.phase * 2.8).sin() * 0.52;
            let hop = (npc.phase * 5.2).sin().abs() * 0.14;
            let sway = (npc.phase * 3.4).sin() * 0.09;
            (hop, 0.0, sway)
        }
        NpcActivity::Hangout => {
            npc.state_timer -= dt;
            if npc.state_timer <= 0.0 {
                npc.state_timer = 2.8 + (npc.phase * 1.1).sin().abs() * 2.2;
                let turn = (npc.phase * 1.7 + npc.home_pos.x * 0.19).sin() * 0.85;
                npc.yaw = npc.home_yaw + turn;
            }
            let breathe = (npc.phase * 2.2).sin().abs() * 0.025;
            (breathe, 0.0, 0.0)
        }
        NpcActivity::ChickenPeck => step_chicken_peck(npc, dt, map),
        NpcActivity::ShowcaseIdle => step_showcase_idle(npc, dt, map),
    }
}

fn step_showcase_idle(npc: &mut ChaosNpc, dt: f32, map: &IslandMap) -> (f32, f32, f32) {
    let to_home = Vector3::new(npc.home_pos.x - npc.pos.x, 0.0, npc.home_pos.z - npc.pos.z);
    let dist_sq = to_home.length_squared();
    if dist_sq > SHOWCASE_HOME_ARRIVE_RADIUS_M * SHOWCASE_HOME_ARRIVE_RADIUS_M {
        let dist = dist_sq.sqrt();
        let dir = to_home / dist;
        let step = (STROLL_SPEED_MPS * dt).min(dist);
        let next_x = npc.pos.x + dir.x * step;
        let next_z = npc.pos.z + dir.z * step;
        let gy = map.height(next_x, next_z);
        npc.pos = Vector3::new(next_x, gy, next_z);
        npc.walk_dir = dir;
        let target_yaw = dir.x.atan2(dir.z);
        let d_yaw = wrap_angle_rad(target_yaw - npc.yaw);
        npc.yaw = wrap_angle_rad(npc.yaw + d_yaw * (8.0 * dt).clamp(0.0, 1.0));
        let bob = (npc.phase * 5.6).sin().abs() * 0.04;
        return (bob, 0.0, 0.0);
    }

    npc.pos = npc.home_pos;
    // Keep showcase root smoothly aligned to `home_yaw`; live Skeleton3D handles breathing,
    // gestures, weight shift, and proximity look-at toward the player ferret.
    let d_yaw = wrap_angle_rad(npc.home_yaw - npc.yaw);
    npc.yaw = wrap_angle_rad(npc.yaw + d_yaw * (6.0 * dt).clamp(0.0, 1.0));
    (0.0, 0.0, 0.0)
}

/// Zero-allocation skeletal animation update with 3-tier distance LOD (`60 Hz` within `24 m`,
/// `30 Hz` in `24..48 m`, `15 Hz` in `48..95 m`, skipped beyond range) and smooth player-ferret
/// proximity look-at.
fn step_human_skeleton_animation(
    npc: &mut ChaosNpc,
    kind: PersonKind,
    skinned: &SkinnedPersonMesh,
    dt: f32,
    inst_speed_mps: f32,
    ferret_pos: Vector3,
    is_dancing: bool,
) {
    let smooth_alpha = (ANIM_SPEED_SMOOTH_RATE_PER_S * dt).clamp(0.0, 1.0);
    npc.smoothed_speed_mps += (inst_speed_mps - npc.smoothed_speed_mps) * smooth_alpha;

    let Some(skel) = npc.skeleton.as_mut() else {
        return;
    };
    if !skel.is_instance_valid() || !npc.node.is_visible() {
        return;
    }

    let dx = ferret_pos.x - npc.pos.x;
    let dz = ferret_pos.z - npc.pos.z;
    let dist_sq = dx * dx + dz * dz;
    let max_anim_dist = if matches!(npc.owner, NpcOwner::Showcase(_)) {
        SHOWCASE_NPC_VIS_RANGE_M
    } else {
        ANIM_LOD_QUARTER_DIST_M
    };
    let Some(step_dt) = compute_anim_lod_step_dt(dist_sq, max_anim_dist, dt, &mut npc.anim_tick)
    else {
        return;
    };

    let state = if is_dancing || npc.panic_timer > 0.0 {
        AnimLocomotionState::Panic
    } else if let Some(act) = npc.story_act {
        AnimLocomotionState::StoryAct(act)
    } else if npc.activity == NpcActivity::Jog
        || npc.smoothed_speed_mps >= 2.2
        || (npc.activity == NpcActivity::GuardPatrol && inst_speed_mps >= 2.2)
    {
        AnimLocomotionState::Jog
    } else if npc.smoothed_speed_mps >= 0.20 {
        if npc.anim.biome_mood == BiomeMood::Order && npc.order_march_district {
            AnimLocomotionState::OrderMarch
        } else {
            AnimLocomotionState::Walk
        }
    } else {
        match npc.anim.biome_mood {
            BiomeMood::Order => AnimLocomotionState::OrderIdle,
            BiomeMood::Madness => match npc.id % 5 {
                0 => AnimLocomotionState::Lounge,
                1 => AnimLocomotionState::CheerWave,
                2 => AnimLocomotionState::Dance,
                3 => AnimLocomotionState::PaperPlaneToss,
                _ => AnimLocomotionState::Idle,
            },
            BiomeMood::Celebration => match npc.id % 5 {
                0 => AnimLocomotionState::CheerWave,
                1 => AnimLocomotionState::Clap,
                2 => AnimLocomotionState::Dance,
                3 => AnimLocomotionState::PaperPlaneToss,
                _ => AnimLocomotionState::Lounge,
            },
        }
    };

    // Smooth ferret proximity look-at in character local space (+Z forward, +X left, +Y up).
    let mut look_target_yaw_rad = 0.0_f32;
    let mut look_target_pitch_rad = 0.0_f32;
    let mut look_target_weight = 0.0_f32;
    if npc.panic_timer <= 0.0 && dist_sq < LOOK_AT_MAX_DIST_M * LOOK_AT_MAX_DIST_M && dist_sq > 0.06
    {
        let horiz_dist = dist_sq.sqrt();
        let (sin_y, cos_y) = npc.yaw.sin_cos();
        let local_z = dx * sin_y + dz * cos_y;
        let fwd_dot = local_z / horiz_dist;
        if fwd_dot > LOOK_AT_MIN_FWD_DOT {
            let local_x = dx * cos_y - dz * sin_y;
            let head_world_y = npc.pos.y + skinned.skeleton_spec.head_center_m[1];
            let local_y = (ferret_pos.y + LOOK_AT_FERRET_EYE_Y_M) - head_world_y;
            look_target_yaw_rad = local_x.atan2(local_z.max(0.05));
            look_target_pitch_rad = (-local_y).atan2(horiz_dist);
            let dist_w = 1.0
                - ((horiz_dist - LOOK_AT_FULL_WEIGHT_DIST_M)
                    / (LOOK_AT_MAX_DIST_M - LOOK_AT_FULL_WEIGHT_DIST_M))
                    .clamp(0.0, 1.0);
            let cone_w = ((fwd_dot - LOOK_AT_MIN_FWD_DOT) / 0.45).clamp(0.0, 1.0);
            look_target_weight = dist_w * cone_w;
        }
    }

    let profile = PersonAnimProfile::for_kind(kind);
    let inputs = AnimInputs {
        dt_secs: step_dt,
        state,
        speed_mps: npc.smoothed_speed_mps,
        look_target_yaw_rad,
        look_target_pitch_rad,
        look_target_weight,
    };
    let pose = npc.anim.step(&profile, &inputs);
    apply_pose_to_skeleton(
        skel,
        &skinned.skeleton_spec,
        pose.hips_offset_m,
        &pose.bone_rotations,
    );
}

fn next_roam_u64(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x517C_C1B7_2722_0A95;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn step_building_roam(
    npc: &mut ChaosNpc,
    dt: f32,
    nav: &BuildingInteriorNav,
    roam_dist_accum: &mut f32,
) -> (f32, f32, f32) {
    if nav.waypoints.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    if npc.roam_target_wp >= nav.waypoints.len() {
        npc.roam_target_wp = 0;
    }

    if npc.roam_dwell_secs > 0.0 {
        npc.roam_dwell_secs = (npc.roam_dwell_secs - dt).max(0.0);
        // Subtle head-turn glance while browsing exhibits, stalls, or views.
        let glance = (npc.phase * 1.3).sin() * 0.35;
        let breathe = (npc.phase * 2.2).sin().abs() * 0.02;
        npc.yaw = wrap_angle_rad(npc.yaw + glance * dt * 0.6);
        return (breathe, 0.0, 0.0);
    }

    let target = nav.world_positions[npc.roam_target_wp];
    let target_v = Vector3::new(target[0], target[1], target[2]);
    let diff = target_v - npc.pos;
    let dist = diff.length();

    if dist <= ROAM_ARRIVE_RADIUS_M {
        let arrived = npc.roam_target_wp;
        npc.pos = target_v;
        let wp_spec = nav.waypoints[arrived];
        let u = ((next_roam_u64(&mut npc.roam_rng) >> 40) as f32) / ((1_u32 << 24) as f32);
        let dwell = wp_spec.dwell_secs_range[0]
            + (wp_spec.dwell_secs_range[1] - wp_spec.dwell_secs_range[0]) * u;
        npc.roam_dwell_secs = dwell;

        let nbrs = &nav.adj[arrived];
        if !nbrs.is_empty() {
            let mut forward_count = 0_usize;
            for &n in nbrs {
                if n != npc.roam_prev_wp {
                    forward_count += 1;
                }
            }
            let next_wp = if forward_count == 0 {
                nbrs[0]
            } else {
                let pick = (next_roam_u64(&mut npc.roam_rng) as usize) % forward_count;
                let mut seen = 0_usize;
                let mut chosen = nbrs[0];
                for &n in nbrs {
                    if n != npc.roam_prev_wp {
                        if seen == pick {
                            chosen = n;
                            break;
                        }
                        seen += 1;
                    }
                }
                chosen
            };
            npc.roam_prev_wp = arrived;
            npc.roam_target_wp = next_wp;
        }
        return (0.02, 0.0, 0.0);
    }

    let speed = roam_speed_for_role(npc.role);
    let step_len = (speed * dt).min(dist);
    let dir = diff / dist.max(1e-4);
    npc.pos += dir * step_len;
    *roam_dist_accum += step_len;

    let horiz = dir.x.hypot(dir.z);
    if horiz > 0.05 {
        npc.walk_dir = Vector3::new(dir.x / horiz, 0.0, dir.z / horiz);
        let target_yaw = dir.x.atan2(dir.z);
        let d_yaw = wrap_angle_rad(target_yaw - npc.yaw);
        npc.yaw = wrap_angle_rad(npc.yaw + d_yaw * (7.5 * dt).clamp(0.0, 1.0));
    }

    let stride_freq = (speed * 4.6).clamp(5.0, 10.5);
    let bob = (npc.phase * stride_freq).sin().abs() * 0.048;
    (bob, 0.0, 0.0)
}

fn ground_landmark_y(npc: &ChaosNpc, map: &IslandMap, x: f32, z: f32) -> f32 {
    let gy = pedestrian_surface_y(map, x, z);
    if npc.home_pos.y > gy + ELEVATED_FLOOR_PRESERVE_DELTA_M {
        npc.home_pos.y
    } else {
        gy
    }
}

/// Pure-Rust O(1) index sync helper mirroring `Vec::swap_remove(idx)` on `NpcWorld::id_to_index`.
#[inline]
fn sync_swap_remove_npc_index(
    id_to_index: &mut HashMap<u64, usize>,
    removed_id: u64,
    moved_id: Option<u64>,
    idx: usize,
) {
    id_to_index.remove(&removed_id);
    if let Some(moved) = moved_id {
        id_to_index.insert(moved, idx);
    }
}

fn step_guard_patrol(
    npc: &mut ChaosNpc,
    dt: f32,
    map: &IslandMap,
    ferret_pos: Vector3,
) -> (f32, f32, f32) {
    let to_ferret = ferret_pos - npc.pos;
    let dist_sq = to_ferret.length_squared();
    if dist_sq < GUARD_CHASE_DIST_M * GUARD_CHASE_DIST_M
        && dist_sq > GUARD_STOP_DIST_M * GUARD_STOP_DIST_M
    {
        let flat = Vector3::new(to_ferret.x, 0.0, to_ferret.z);
        if flat.length_squared() > 0.001 {
            let dir = flat.normalized();
            let next = npc.pos + dir * GUARD_CHASE_SPEED_MPS * dt;
            let y = ground_landmark_y(npc, map, next.x, next.z);
            npc.pos = Vector3::new(next.x, y, next.z);
            npc.yaw = dir.x.atan2(dir.z);
            let stride = (npc.phase * 11.0).sin().abs() * 0.10;
            return (stride, 0.08, 0.0);
        }
    }
    step_stroll(npc, dt, map, GUARD_PATROL_SPEED_MPS)
}

fn step_stroll(npc: &mut ChaosNpc, dt: f32, map: &IslandMap, speed: f32) -> (f32, f32, f32) {
    npc.state_timer -= dt;
    if npc.state_timer <= 0.0 {
        npc.state_timer = 2.4;
        let to_home = npc.home_pos - npc.pos;
        let flat_home = Vector3::new(to_home.x, 0.0, to_home.z);
        if flat_home.length_squared() > HOME_LEASH_M * HOME_LEASH_M {
            npc.walk_dir = flat_home.normalized();
        } else {
            let ang = (npc.pos.x * 0.7 + npc.home_pos.z * 0.3 + npc.phase * 0.5).sin() * PI;
            npc.walk_dir = Vector3::new(ang.sin(), 0.0, ang.cos());
        }
    }
    let next = npc.pos + npc.walk_dir * speed * dt;
    let y = ground_landmark_y(npc, map, next.x, next.z);
    npc.pos = Vector3::new(next.x, y, next.z);
    npc.yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
    let bob = (npc.phase * 5.6).sin().abs() * 0.04;
    (bob, 0.0, 0.0)
}

fn step_jog_loop(npc: &mut ChaosNpc, map: &IslandMap) -> (f32, f32, f32) {
    let ang_speed = JOG_SPEED_MPS / JOG_LOOP_RADIUS_M;
    let theta = npc.phase * ang_speed;
    let next_x = npc.home_pos.x + theta.cos() * JOG_LOOP_RADIUS_M;
    let next_z = npc.home_pos.z + theta.sin() * JOG_LOOP_RADIUS_M;
    let dir = Vector3::new(next_x - npc.pos.x, 0.0, next_z - npc.pos.z);
    let y = ground_landmark_y(npc, map, next_x, next_z);
    npc.pos = Vector3::new(next_x, y, next_z);
    if dir.length_squared() > 1e-6 {
        let d = dir.normalized();
        npc.walk_dir = d;
        npc.yaw = d.x.atan2(d.z);
    }
    let bounce = (npc.phase * 9.5).sin().abs() * 0.11;
    (bounce, 0.07, 0.0)
}

fn step_chicken_peck(npc: &mut ChaosNpc, dt: f32, map: &IslandMap) -> (f32, f32, f32) {
    npc.state_timer -= dt;
    if npc.state_timer <= -1.1 {
        npc.state_timer = 0.8 + (npc.phase * 1.9).sin().abs() * 0.8;
        let to_home = npc.home_pos - npc.pos;
        let flat_home = Vector3::new(to_home.x, 0.0, to_home.z);
        if flat_home.length_squared() > 5.0 * 5.0 {
            npc.walk_dir = flat_home.normalized();
        } else {
            let ang = (npc.phase * 3.1 + npc.pos.x * 0.9).sin() * PI;
            npc.walk_dir = Vector3::new(ang.sin(), 0.0, ang.cos());
        }
    }
    if npc.state_timer > 0.0 {
        let next = npc.pos + npc.walk_dir * CHICKEN_DART_SPEED_MPS * dt;
        let y = ground_landmark_y(npc, map, next.x, next.z);
        npc.pos = Vector3::new(next.x, y, next.z);
        npc.yaw = npc.walk_dir.x.atan2(npc.walk_dir.z);
        let hop = (npc.phase * 12.0).sin().abs() * 0.08;
        (hop, 0.0, 0.0)
    } else {
        let peck = (npc.phase * 13.5).sin().abs();
        (0.0, peck * 0.34, 0.0)
    }
}

impl Drop for NpcWorld {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl ChaosNpc {
    /// Dirty-checked root node transform update avoiding redundant Godot FFI writes when an NPC
    /// has not moved or rotated since the previous tick.
    #[inline]
    fn sync_node_pose_if_changed(&mut self, pos: Vector3, rot: Vector3) {
        if !is_finite_vec3(pos) || !is_finite_vec3(rot) {
            return;
        }
        let pos_changed = self.pose_dirty
            || (pos - self.last_written_pos).length_squared()
                > NPC_TRANSFORM_EPS_M * NPC_TRANSFORM_EPS_M;
        let rot_changed = self.pose_dirty
            || (rot - self.last_written_rot).length_squared()
                > NPC_ROT_EPS_RAD * NPC_ROT_EPS_RAD;
        if pos_changed {
            self.node.set_position(pos);
            self.last_written_pos = pos;
        }
        if rot_changed {
            self.node.set_rotation(rot);
            self.last_written_rot = rot;
        }
        self.pose_dirty = false;
    }

    /// Cached `IslandMap::district_at` lookup that only re-queries when the NPC moves more than
    /// `DISTRICT_CACHE_REQUERY_DIST_M` from its last sample point.
    #[inline]
    fn resolve_cached_district(&mut self, map: &IslandMap) -> District {
        let dx = self.pos.x - self.district_sample_xz[0];
        let dz = self.pos.z - self.district_sample_xz[1];
        if let Some(d) = self.cached_district
            && dx * dx + dz * dz
                <= DISTRICT_CACHE_REQUERY_DIST_M * DISTRICT_CACHE_REQUERY_DIST_M
        {
            return d;
        }
        let d = map.district_at(self.pos.x, self.pos.z);
        self.cached_district = Some(d);
        self.district_sample_xz = [self.pos.x, self.pos.z];
        d
    }

    /// Canonical visibility range (`visibility_range_end`) for this NPC archetype.
    #[inline]
    fn vis_range_m(&self) -> f32 {
        if matches!(self.owner, NpcOwner::Showcase(_)) {
            SHOWCASE_NPC_VIS_RANGE_M
        } else if self.role == NpcRole::Chicken {
            CHICKEN_VIS_RANGE_M
        } else {
            NPC_VIS_RANGE_M
        }
    }

    /// Hysteresis visibility & shadow-casting toggle across all NPCs (Showcase, Landmark, and
    /// PathPedestrian), keeping crisp shadows within `36 m` and on active ragdolls while culling
    /// shadows past `42 m` and hiding nodes past `vis_range + 15 m`.
    #[inline]
    fn update_visibility_and_shadow_lod(&mut self, ferret_dist_sq: f32) {
        let is_ragdolled = self.ragdoll.is_some();
        let want_visible = compute_npc_visible(
            !self.vis_culled,
            is_ragdolled,
            ferret_dist_sq,
            self.vis_range_m(),
        );
        if want_visible == self.vis_culled && self.node.is_instance_valid() {
            self.node.set_visible(want_visible);
            if want_visible {
                self.node.reset_physics_interpolation();
            }
            self.vis_culled = !want_visible;
        }

        // Ambient PathPedestrian chickens never cast shadows; all humans & landmark/showcase
        // NPCs toggle shadows dynamically via hysteresis (disabled automatically while hidden).
        let shadow_eligible =
            self.person_kind.is_some() || !matches!(self.owner, NpcOwner::PathPedestrian(_));
        if !shadow_eligible {
            return;
        }
        let want_shadow =
            want_visible && compute_npc_shadow_enabled(self.shadow_enabled, is_ragdolled, ferret_dist_sq);
        if want_shadow == self.shadow_enabled {
            return;
        }
        if let Some(mi) = self.mesh_instance.as_mut()
            && mi.is_instance_valid()
        {
            mi.set_cast_shadows_setting(if want_shadow {
                ShadowCastingSetting::ON
            } else {
                ShadowCastingSetting::OFF
            });
            self.shadow_enabled = want_shadow;
        }
    }

    /// Simulation culling radius (visibility range + safety margin) for non-ragdolled landmark
    /// and showcase NPCs.
    #[inline]
    fn sim_cull_radius_m(&self) -> f32 {
        self.vis_range_m() + NPC_SIM_CULL_MARGIN_M
    }

    /// Returns `true` if any scale/material/portal body effect timer is still active.
    #[inline]
    fn has_active_body_effect(&self) -> bool {
        self.portal_cooldown_secs > 0.0
            || self.cryo_timer_secs > 0.0
            || self.rubber_bounce_timer_secs > 0.0
            || self.balloon_timer_secs > 0.0
            || self.shrink_timer_secs > 0.0
            || self.flatten_timer_secs > 0.0
            || (self.visual_scale - 1.0).abs() > 0.001
            || (self.current_flatten_y_scale - 1.0).abs() > 0.001
    }

    /// Human-readable display label (unique `PersonKind::display_name` for people, role label for chickens).
    pub fn display_label(&self) -> &'static str {
        self.person_kind
            .map(PersonKind::display_name)
            .unwrap_or_else(|| npc_role_label(self.role))
    }

    /// Returns `true` if this NPC is currently latched in the ferret's jaws.
    pub fn is_grabbed(&self) -> bool {
        self.ragdoll.as_ref().is_some_and(|r| r.is_grabbed)
    }

    /// Returns the owning hero landmark if this NPC belongs to a landmark crew.
    pub fn landmark(&self) -> Option<LandmarkId> {
        match self.owner {
            NpcOwner::Landmark(id) => Some(id),
            NpcOwner::PathPedestrian(_) | NpcOwner::Showcase(_) => None,
        }
    }

    /// Current live world position (active ragdoll pelvis if ragdolled, else upright pose).
    pub fn current_pos(&self) -> Vector3 {
        if let Some(r) = &self.ragdoll
            && r.pelvis.is_instance_valid()
            && r.pelvis.is_inside_tree()
        {
            r.pelvis.get_global_position()
        } else {
            self.pos
        }
    }

    /// World-space target center used by directional abilities (pelvis when ragdolled, torso/body center when standing).
    fn ability_target_pos(&self) -> Vector3 {
        if self.ragdoll.is_some() {
            self.current_pos()
        } else {
            let center_y = if self.person_kind.is_some() {
                STANDING_BITE_CENTER_Y_M
            } else {
                CHICKEN_BITE_CENTER_Y_M
            };
            self.pos + Vector3::new(0.0, center_y, 0.0)
        }
    }

    /// Combined visual scale incorporating both Shrink Ray (`visual_scale`) and pancake flatten.
    fn effective_scale_vec(&self) -> Vector3 {
        Vector3::new(
            self.visual_scale,
            self.visual_scale * self.current_flatten_y_scale,
            self.visual_scale,
        )
    }

    /// Clear all standing-only crowd/ability behavior timers (preserving ragdoll-compatible effects).
    fn clear_standing_behavior_timers(&mut self) {
        self.disco_timer_secs = 0.0;
        self.red_dot_timer_secs = 0.0;
        self.shoelace_timer_secs = 0.0;
        self.wifi_spin_timer_secs = 0.0;
        self.snooze_timer_secs = 0.0;
        self.selfie_freeze_timer_secs = 0.0;
        self.espresso_timer_secs = 0.0;
        self.vip_queue_timer_secs = 0.0;
        self.pie_blind_timer_secs = 0.0;
        self.cement_timer_secs = 0.0;
        self.candy_scramble_timer_secs = 0.0;
    }

    /// Returns `true` if any standing override behavior timer is currently active.
    fn has_active_standing_override(&self) -> bool {
        self.panic_timer > 0.0
            || self.disco_timer_secs > 0.0
            || self.red_dot_timer_secs > 0.0
            || self.shoelace_timer_secs > 0.0
            || self.wifi_spin_timer_secs > 0.0
            || self.snooze_timer_secs > 0.0
            || self.selfie_freeze_timer_secs > 0.0
            || self.espresso_timer_secs > 0.0
            || self.vip_queue_timer_secs > 0.0
            || self.pie_blind_timer_secs > 0.0
            || self.cement_timer_secs > 0.0
            || self.candy_scramble_timer_secs > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_cone_and_beam_kicks_filter_geometry_and_clamp_speed() {
        let cone = compute_npc_cone_kick(
            [0.0, 0.6, 0.0],
            [0.0, 0.0, -1.0],
            [0.5, 0.6, -5.0],
            12.0,
            0.7,
            22.0,
        )
        .expect("NPC inside cone should be kicked");
        assert!(cone[2] < 0.0 && cone[1] > 0.0);
        assert!(arr_dot(cone, cone).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);

        // Outside cone angle misses.
        assert!(
            compute_npc_cone_kick(
                [0.0, 0.6, 0.0],
                [0.0, 0.0, -1.0],
                [5.0, 0.6, -1.0],
                12.0,
                0.85,
                22.0,
            )
            .is_none()
        );

        let beam = compute_npc_beam_kick(
            [0.0, 0.8, 0.0],
            [1.0, 0.0, 0.0],
            [10.0, 1.0, 0.4],
            20.0,
            1.4,
            26.0,
        )
        .expect("NPC inside beam cylinder should be kicked");
        assert!(beam[0] > 0.0 && beam[1] > 0.0);
        assert!(arr_dot(beam, beam).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);

        // Extreme power clamps strictly to RAGDOLL_MAX_SPEED_MPS.
        let clamped = compute_npc_beam_kick(
            [0.0, 0.8, 0.0],
            [1.0, 0.0, 0.0],
            [4.0, 0.8, 0.0],
            20.0,
            1.4,
            500.0,
        )
        .unwrap();
        assert!(arr_dot(clamped, clamped).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn npc_zero_g_and_magnet_pull_support_orbit_and_hypno_dook() {
        let zg = compute_npc_zero_g_vel(
            [0.0, 0.0, 0.0],
            [3.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            9.0,
            12.5,
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("NPC inside zero-g sphere should buoy upward");
        assert!(zg[1] > 0.0 && zg[2] > 0.0);
        assert!(arr_dot(zg, zg).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);

        // Orbital MagnetPack mode (orbit_speed > 0) pulls inward + swirls tangentially + lifts.
        let orbit = compute_npc_magnet_vel(
            [0.0, 0.0, 0.0],
            [7.0, 0.3, 0.0],
            [0.0, 0.0, 0.0],
            12.0,
            14.0,
            9.0,
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("NPC inside magnet radius should orbit");
        assert!(orbit[0] < 0.0 && orbit[1] > 0.0 && orbit[2] > 0.0);
        assert!(arr_dot(orbit, orbit).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);

        // Pure Hypno-Dook mode (orbit_speed == 0) pulls directly inward with zero tangential swirl.
        let hypno = compute_npc_magnet_vel(
            [0.0, 0.0, 0.0],
            [6.0, 1.1, 0.0],
            [0.0, 0.0, 0.0],
            12.0,
            12.0,
            0.0,
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("NPC inside hypno pull radius should pull inward");
        assert!(hypno[0] < 0.0);
        assert!(hypno[2].abs() < 1e-5, "expected pure inward pull: {hypno:?}");
    }

    #[test]
    fn npc_plunger_cone_and_yank_vel_clamp_safely() {
        let axis = [0.0, 0.0, -1.0];
        assert!(npc_plunger_cone_dist_sq([0.0; 3], axis, [0.0, 0.5, -10.0], 18.0).is_some());
        assert!(npc_plunger_cone_dist_sq([0.0; 3], axis, [0.0, 0.5, 5.0], 18.0).is_none());

        let yank = compute_npc_yank_vel([0.0, 1.0, 0.0], [0.0, 1.0, -12.0], 26.0);
        assert!(yank[2] > 0.0 && yank[1] > 0.0);
        assert!(arr_dot(yank, yank).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);

        let extreme = compute_npc_yank_vel([0.0; 3], [0.0, 0.0, -5.0], 999.0);
        assert!(arr_dot(extreme, extreme).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn npc_shrink_disco_segment_and_banana_slip_helpers_work_cleanly() {
        // Segment impact test hits NPC sphere cleanly and rejects far misses.
        let (t, pos) = npc_segment_sphere_hit([0.0, 1.0, 0.0], [0.0, 1.0, -10.0], [0.2, 1.0, -5.0], 0.6)
            .expect("segment should hit NPC");
        assert!((t - 0.5).abs() < 1e-4);
        assert!((pos[2] + 5.0).abs() < 1e-4);
        assert!(npc_segment_sphere_hit([0.0, 1.0, 0.0], [0.0, 1.0, -10.0], [4.0, 1.0, -5.0], 0.6).is_none());

        // Shrink beam & smooth scale restoration.
        assert!(npc_point_inside_beam([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [6.0, 1.2, 0.3], 14.0, 1.2));
        assert!(!npc_point_inside_beam([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [-2.0, 1.0, 0.0], 14.0, 1.2));
        let mut shrink_t = 0.5_f32;
        let mut scale = 1.0_f32;
        for _ in 0..30 {
            step_npc_shrink_scale(&mut shrink_t, &mut scale, 0.4, FIXED_PHYSICS_DT_SECS);
        }
        assert!(shrink_t <= 1e-4 && (scale - 0.4).abs() < 0.06);
        for _ in 0..140 {
            step_npc_shrink_scale(&mut shrink_t, &mut scale, 0.4, FIXED_PHYSICS_DT_SECS);
        }
        assert!((scale - 1.0).abs() < 1e-4, "NPC shrink scale failed to restore: {scale}");

        // Disco dance step produces rhythmic positive hop, spin, and bounded roll.
        let dance = compute_disco_dance_step(0.12, FIXED_PHYSICS_DT_SECS);
        assert!(dance.yaw_delta_rad > 0.0);
        assert!(dance.bounce_y_m > 0.0 && dance.bounce_y_m <= NPC_DISCO_BOUNCE_AMP_M + 1e-4);
        assert!(dance.roll_rad.abs() <= NPC_DISCO_ROLL_AMP_RAD + 1e-4);

        // Banana peel slip produces clamped upward-forward ragdoll kick.
        let slip = compute_npc_slip_kick([0.0, 0.0, 0.0], [0.3, 0.0, 0.0], [0.0, 0.0, -1.0], 1.8, 16.0)
            .expect("NPC over peel should slip");
        assert!(slip[2] < 0.0 && slip[1] > 0.0);
        assert!(arr_dot(slip, slip).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
        let extreme_slip =
            compute_npc_slip_kick([0.0; 3], [0.1, 0.0, 0.0], [1.0, 0.0, 0.0], 2.0, 500.0).unwrap();
        assert!(arr_dot(extreme_slip, extreme_slip).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn npc_stage_1b_hooks_math_validates_cryo_red_dot_shoelace_cone_hover_portal_bricks() {
        // Cryo slide produces flatter low-arc curling kick inside cone and rejects outside.
        let cryo = compute_npc_cryo_slide_kick(
            [0.0, 0.6, 0.0],
            [0.0, 0.0, -1.0],
            [0.0, 0.6, -4.0],
            12.0,
            0.7,
            18.0,
        )
        .expect("NPC inside cryo cone should slide");
        assert!(cryo[2] < -8.0 && cryo[1] > 0.0 && cryo[1] < cryo[2].abs() * 0.4);
        assert!(arr_dot(cryo, cryo).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
        assert!(
            compute_npc_cryo_slide_kick(
                [0.0, 0.6, 0.0],
                [0.0, 0.0, -1.0],
                [0.0, 0.6, 5.0],
                12.0,
                0.7,
                18.0,
            )
            .is_none()
        );

        // Red-Dot Cat-Eye sprints toward dot and dive-ragdolls within 1.4 m.
        let chase = compute_red_dot_step([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], false, FIXED_PHYSICS_DT_SECS);
        match chase {
            RedDotStep::Chase {
                next_xz,
                dir_xz,
                speed_mps,
            } => {
                assert!(next_xz[0] > 0.0 && dir_xz[0] > 0.99 && speed_mps >= RED_DOT_CHASE_SPEED_MPS);
            }
            RedDotStep::Dive { .. } => panic!("far NPC should sprint before diving"),
        }
        let dive = compute_red_dot_step([9.0, 0.0, 0.0], [10.0, 0.0, 0.0], true, FIXED_PHYSICS_DT_SECS);
        match dive {
            RedDotStep::Dive { launch_vel } => {
                assert!(launch_vel[0] > 0.0 && launch_vel[1] > 0.0);
                assert!(arr_dot(launch_vel, launch_vel).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
            }
            RedDotStep::Chase { .. } => panic!("NPC within 1.4 m should dive-ragdoll"),
        }

        // Shoelace-Bandit stiff-legged hop produces positive hop height, forward lurch, and tilt.
        let hop = compute_shoelace_hop_step(0.15, FIXED_PHYSICS_DT_SECS);
        assert!(hop.hop_y_m > 0.0 && hop.hop_y_m <= SHOELACE_HOP_HEIGHT_M + 1e-4);
        assert!(hop.forward_step_m > 0.0 && hop.pitch_rad > 0.0);
        assert!(hop.roll_rad.abs() <= SHOELACE_HOP_ROLL_RAD + 1e-4);

        // Nearest-K cone collector orders ascending by distance without heap allocs.
        let mut buf = [(f32::INFINITY, 0_u64); 4];
        let mut len = 0_usize;
        for (id, pos) in [
            (1_u64, [0.0, 0.6, -9.0]),
            (2_u64, [0.0, 0.6, -2.5]),
            (3_u64, [0.0, 0.6, -5.0]),
            (4_u64, [0.0, 0.6, 3.0]),
        ] {
            if let Some(d_sq) = npc_cone_target_dist_sq([0.0, 0.6, 0.0], [0.0, 0.0, -1.0], pos, 12.0, 0.7) {
                insert_nearest_npc_candidate(&mut buf, &mut len, 2, d_sq, id);
            }
        }
        assert_eq!(len, 2);
        assert_eq!(buf[0].1, 2);
        assert_eq!(buf[1].1, 3);

        // Hover velocity pulls smoothly toward target and clamps cleanly.
        let hover = compute_npc_hover_vel([0.0, 1.0, 0.0], [0.0; 3], [0.0, 5.0, -4.0], 8.0, 1.0)
            .expect("valid hover step");
        assert!(hover[1] > 0.0 && hover[2] < 0.0);
        assert!(arr_dot(hover, hover).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);

        // Portal crossing computes exact translation delta A->B and B->A.
        let (delta_ab, dst_b) = compute_npc_portal_delta(
            [0.5, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [30.0, 11.0, -5.0],
            1.8,
        )
        .expect("NPC inside portal A");
        assert!((dst_b[0] - 30.0).abs() < 1e-4);
        assert!((delta_ab[0] - 29.5).abs() < 1e-4 && (delta_ab[1] - 10.0).abs() < 1e-4);
        assert!(
            compute_npc_portal_delta([12.0, 1.0, 0.0], [0.0, 1.0, 0.0], [30.0, 11.0, -5.0], 1.8)
                .is_none()
        );

        // Snap-Brick YOWCH kick launches strongly upward and clamps cleanly.
        let brick = compute_npc_brick_yowch_kick(
            [0.0, 0.0, 0.0],
            [0.4, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            1.6,
            16.0,
        )
        .expect("NPC stepping on snap-bricks should yelp-hop");
        assert!(brick[1] > brick[0].abs() * 1.5);
        assert!(arr_dot(brick, brick).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
        assert!(
            compute_npc_brick_yowch_kick([0.0; 3], [4.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.6, 16.0)
                .is_none()
        );
    }

    #[test]
    fn npc_pack3_hooks_math_validates_wifi_snooze_espresso_vip_pie_flatten_balloon_candy_sideways()
    {
        // Wi-Fi spin rotates rapidly and drifts with bounded dizzy tilt.
        let wifi = compute_wifi_spin_step(0.25, FIXED_PHYSICS_DT_SECS);
        assert!(wifi.yaw_delta_rad > 0.1 && wifi.drift_step_m > 0.0);
        assert!(wifi.roll_rad.abs() <= WIFI_SPIN_TILT_RAD + 1e-4);

        // Snooze rocket wake launches vertically and clamps cleanly to RAGDOLL_MAX_SPEED_MPS.
        let wake = compute_snooze_wake_launch_vel([0.0, 0.0, -1.0], 14.0);
        assert!(wake[1] > 10.0 && wake[2] < 0.0);
        assert!(arr_dot(wake, wake).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
        let wake_clamped = compute_snooze_wake_launch_vel([1.0, 0.0, 0.0], 999.0);
        assert!(arr_dot(wake_clamped, wake_clamped).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);

        // Espresso hyper-sprint runs at 2.2x panic speed and leashes back when far from home.
        let (next_xz, _dir, speed, roll) = compute_espresso_hyper_step(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            0.35,
            false,
            FIXED_PHYSICS_DT_SECS,
        );
        assert!((speed - PANIC_SPEED_MPS * ESPRESSO_SPEED_MULT).abs() < 1e-4);
        assert!(next_xz[0] > 0.0 && roll.abs() <= ESPRESSO_JITTER_ROLL_RAD + 1e-4);
        let (_leashed_xz, leashed_dir, _, _) = compute_espresso_hyper_step(
            [40.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            0.0,
            false,
            FIXED_PHYSICS_DT_SECS,
        );
        assert!(leashed_dir[0] < -0.5, "far caffeinated NPC should turn back toward home");

        // VIP queue anchors space sequentially along dir and step smoothly until Waiting.
        let slot0 = compute_vip_queue_anchor([10.0, 0.0, 5.0], [1.0, 0.0, 0.0], 0);
        let slot2 = compute_vip_queue_anchor([10.0, 0.0, 5.0], [1.0, 0.0, 0.0], 2);
        assert!((slot0[0] - 10.0).abs() < 1e-4);
        assert!((slot2[0] - (10.0 + 2.0 * VIP_QUEUE_SLOT_SPACING_M)).abs() < 1e-4);
        assert!(matches!(
            compute_vip_queue_step([0.0, 0.0, 0.0], slot2, FIXED_PHYSICS_DT_SECS),
            VipQueueStep::Walking { .. }
        ));
        assert_eq!(
            compute_vip_queue_step(slot2, slot2, FIXED_PHYSICS_DT_SECS),
            VipQueueStep::Waiting
        );

        // Pie-blind stumbling produces bounded erratic swerve and forward stagger.
        let pie = compute_pie_blind_step(0.4, FIXED_PHYSICS_DT_SECS);
        assert!(pie.step_m > 0.0 && pie.roll_rad.abs() <= PIE_BLIND_ROLL_RAD + 1e-4);

        // Flatten Y-scale squashes to 0.20 while active and restores cleanly to 1.0 after expiry.
        let mut flat_t = 0.5_f32;
        let mut flat_y = 1.0_f32;
        for _ in 0..30 {
            step_npc_flatten_y_scale(&mut flat_t, &mut flat_y, FIXED_PHYSICS_DT_SECS);
        }
        assert!(flat_t <= 1e-4 && (flat_y - NPC_FLATTEN_TARGET_Y_SCALE).abs() < 0.05);
        for _ in 0..150 {
            step_npc_flatten_y_scale(&mut flat_t, &mut flat_y, FIXED_PHYSICS_DT_SECS);
        }
        assert!((flat_y - 1.0).abs() < 1e-4, "NPC flatten Y failed to restore: {flat_y}");

        // Helium balloon gravity scale grows strictly more buoyant up to 5 balloons and respects time dilation.
        let b1 = compute_npc_balloon_gravity_scale(1);
        let b5 = compute_npc_balloon_gravity_scale(5);
        let b9 = compute_npc_balloon_gravity_scale(9);
        assert!(b1 < 0.0 && b5 < b1 && (b5 - b9).abs() < 1e-6);
        assert!(effective_npc_ragdoll_gravity_scale(2, 4.0, 1.0) < 0.0);
        assert!((effective_npc_ragdoll_gravity_scale(2, 0.0, 1.0) - 1.0).abs() < 1e-6);

        // Candy scramble sprints toward candy and dives into a clamped pileup within 1.6 m.
        assert!(matches!(
            compute_candy_scramble_step([0.0; 3], [8.0, 0.0, 0.0], false, FIXED_PHYSICS_DT_SECS),
            CandyScrambleStep::Sprint { .. }
        ));
        match compute_candy_scramble_step([7.0, 0.0, 0.0], [8.0, 0.0, 0.0], true, FIXED_PHYSICS_DT_SECS) {
            CandyScrambleStep::Pileup { launch_vel } => {
                assert!(launch_vel[0] > 0.0 && launch_vel[1] > 0.0);
                assert!(arr_dot(launch_vel, launch_vel).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
            }
            CandyScrambleStep::Sprint { .. } => panic!("NPC within 1.6 m of candy should dive-pileup"),
        }

        // Horizon-Flipper sideways gravity pulls along flipped axis and clamps cleanly.
        let init_sg = compute_npc_sideways_gravity_init_vel([16.0, 0.0, 0.0])
            .expect("valid sideways accel");
        assert!(init_sg[0] > 0.0 && init_sg[1] > 0.0);
        assert!(arr_dot(init_sg, init_sg).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
        let step_sg = compute_npc_sideways_gravity_vel(
            [0.0; 3],
            [2.0, 1.0, 0.0],
            [0.0; 3],
            12.0,
            [16.0, 0.0, 0.0],
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("NPC inside sideways gravity should accelerate");
        assert!(step_sg[0] > 0.0 && step_sg[1] > 0.0);
        assert!(arr_dot(step_sg, step_sg).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
        assert!(
            compute_npc_sideways_gravity_vel(
                [0.0; 3],
                [25.0, 1.0, 0.0],
                [0.0; 3],
                12.0,
                [16.0, 0.0, 0.0],
                FIXED_PHYSICS_DT_SECS,
            )
            .is_none()
        );
    }

    #[test]
    fn story_local_ids_and_district_episode_mapping_are_canonical() {
        assert_eq!(StoryLocalId::LookoutRanger.person_kind(), PersonKind::ParkRanger);
        assert_eq!(StoryLocalId::HoaPresident.person_kind(), PersonKind::OfficeCommuter);
        assert_eq!(StoryLocalId::SkateParkKid.person_kind(), PersonKind::SkaterBoy);
        assert_eq!(StoryLocalId::MuseumCurator.person_kind(), PersonKind::BeretArtist);
        assert_eq!(StoryLocalId::Founder.person_kind(), PersonKind::VestGrandpa);

        for local in StoryLocalId::ALL {
            assert_eq!(StoryLocalId::from_person_kind(local.person_kind()), Some(local));
        }

        assert_eq!(episode_for_district(District::Frontier), Some(EpisodeId::Ep1));
        assert_eq!(episode_for_district(District::Rural), Some(EpisodeId::Ep1));
        assert_eq!(episode_for_district(District::Suburban), Some(EpisodeId::Ep2));
        assert_eq!(episode_for_district(District::Rurban), Some(EpisodeId::Ep2));
        assert_eq!(episode_for_district(District::Urban), Some(EpisodeId::Ep3));
        assert_eq!(episode_for_district(District::PeriUrban), Some(EpisodeId::Ep3));
        assert_eq!(episode_for_district(District::Megalopolis), Some(EpisodeId::Ep4));
        assert_eq!(episode_for_district(District::Ocean), None);
    }

    #[test]
    fn npc_id_index_map_stays_consistent_across_swap_remove_despawns() {
        let mut ids = vec![10_u64, 20, 30, 40];
        let mut map: HashMap<u64, usize> =
            ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();

        // Despawn index 1 (id=20) -> tail id=40 moves into slot 1.
        let removed = ids.swap_remove(1);
        sync_swap_remove_npc_index(&mut map, removed, ids.get(1).copied(), 1);
        assert_eq!(map.get(&20), None);
        assert_eq!(map.get(&40), Some(&1));
        assert_eq!(ids[1], 40);

        // Despawn tail index 2 (id=30) -> no moved element.
        let removed_tail = ids.swap_remove(2);
        sync_swap_remove_npc_index(&mut map, removed_tail, ids.get(2).copied(), 2);
        assert_eq!(map.get(&30), None);
        assert_eq!(map.len(), ids.len());
        for (i, &id) in ids.iter().enumerate() {
            assert_eq!(map.get(&id), Some(&i));
        }
    }

    #[test]
    fn radial_kick_rejects_zero_negative_and_nan_inputs() {
        assert!(compute_npc_radial_kick([0.0; 3], [1.0, 0.0, 0.0], 0.0, 12.0).is_none());
        assert!(compute_npc_radial_kick([0.0; 3], [1.0, 0.0, 0.0], -3.0, 12.0).is_none());
        assert!(compute_npc_radial_kick([0.0; 3], [1.0, 0.0, 0.0], f32::NAN, 12.0).is_none());
        assert!(compute_npc_radial_kick([0.0; 3], [1.0, 0.0, 0.0], 5.0, f32::NAN).is_none());
        assert!(compute_npc_radial_kick([f32::INFINITY, 0.0, 0.0], [1.0, 0.0, 0.0], 5.0, 12.0).is_none());

        let kick = compute_npc_radial_kick([0.0; 3], [2.0, 0.0, 0.0], 6.0, 14.0)
            .expect("valid NPC inside radius receives radial launch");
        assert!(arr_is_finite(kick) && kick[0] > 0.0 && kick[1] > 0.0);
        assert!(arr_dot(kick, kick).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn anim_lod_three_tiers_and_ped_shadow_hysteresis() {
        let dt = FIXED_PHYSICS_DT_SECS;
        let mut tick = 0_u8;
        // Close (<= 24 m): 60 Hz every frame.
        for _ in 0..4 {
            assert_eq!(compute_anim_lod_step_dt(10.0 * 10.0, 95.0, dt, &mut tick), Some(dt));
        }
        // Mid (24..48 m): 30 Hz (2 hits per 4 frames, dt * 2.0).
        tick = 0;
        let mut mid_hits = 0;
        for _ in 0..4 {
            if let Some(s) = compute_anim_lod_step_dt(36.0 * 36.0, 95.0, dt, &mut tick) {
                assert!((s - dt * 2.0).abs() < 1e-6);
                mid_hits += 1;
            }
        }
        assert_eq!(mid_hits, 2);
        // Far (48..95 m): 15 Hz (1 hit per 4 frames, dt * 4.0).
        tick = 0;
        let mut far_hits = 0;
        for _ in 0..4 {
            if let Some(s) = compute_anim_lod_step_dt(70.0 * 70.0, 95.0, dt, &mut tick) {
                assert!((s - dt * 4.0).abs() < 1e-6);
                far_hits += 1;
            }
        }
        assert_eq!(far_hits, 1);
        // Beyond range: skipped.
        assert_eq!(compute_anim_lod_step_dt(100.0 * 100.0, 95.0, dt, &mut tick), None);

        // Shadow hysteresis: ON <= 36 m, OFF >= 42 m, holds previous inside 36..42 m, ON while ragdolled.
        assert!(compute_npc_shadow_enabled(false, false, 34.0 * 34.0));
        assert!(!compute_npc_shadow_enabled(true, false, 44.0 * 44.0));
        assert!(compute_npc_shadow_enabled(true, false, 39.0 * 39.0));
        assert!(!compute_npc_shadow_enabled(false, false, 39.0 * 39.0));
        assert!(compute_npc_shadow_enabled(false, true, 80.0 * 80.0));

        // Visibility culling hysteresis for Showcase (140 m vis range -> 145 m show / 155 m hide).
        assert!(compute_npc_visible(false, false, 140.0 * 140.0, SHOWCASE_NPC_VIS_RANGE_M));
        assert!(!compute_npc_visible(true, false, 160.0 * 160.0, SHOWCASE_NPC_VIS_RANGE_M));
        assert!(compute_npc_visible(true, false, 150.0 * 150.0, SHOWCASE_NPC_VIS_RANGE_M));
        assert!(!compute_npc_visible(false, false, 150.0 * 150.0, SHOWCASE_NPC_VIS_RANGE_M));
        assert!(compute_npc_visible(false, true, 500.0 * 500.0, SHOWCASE_NPC_VIS_RANGE_M));
    }

    #[test]
    fn dry_recovery_returns_submerged_npcs_to_dry_home_shore() {
        let dry = resolve_dry_recovery_pos([10.0, 20.0], 3.5, [0.0, 2.0, 0.0], 2.0, 0.0);
        assert_eq!(dry, [10.0, 3.5, 20.0]);

        let wet = resolve_dry_recovery_pos([10.0, 20.0], -4.5, [5.0, 2.5, 6.0], 2.5, 0.0);
        assert_eq!(wet, [5.0, 2.5, 6.0]);

        let nan_rec = resolve_dry_recovery_pos([f32::NAN, 20.0], 1.0, [5.0, 2.5, 6.0], 2.5, 0.0);
        assert_eq!(nan_rec, [5.0, 2.5, 6.0]);
    }

    #[test]
    fn ragdoll_launch_spin_scales_linearly_with_time_scale() {
        let kick = [12.0, 5.0, -4.0];
        let (lin_full, ang_full) = compute_scaled_ragdoll_launch(kick, 1.0, 1.0);
        let slow = 0.25_f32;
        let (lin_slow, ang_slow) = compute_scaled_ragdoll_launch(kick, 1.0, slow);

        let full_lin_mag = (lin_full[0][0].powi(2) + lin_full[0][1].powi(2) + lin_full[0][2].powi(2)).sqrt();
        let slow_lin_mag = (lin_slow[0][0].powi(2) + lin_slow[0][1].powi(2) + lin_slow[0][2].powi(2)).sqrt();
        let full_ang_mag = (ang_full[0].powi(2) + ang_full[1].powi(2) + ang_full[2].powi(2)).sqrt();
        let slow_ang_mag = (ang_slow[0].powi(2) + ang_slow[1].powi(2) + ang_slow[2].powi(2)).sqrt();

        assert!(full_ang_mag > 1.0);
        assert!((slow_lin_mag / full_lin_mag - slow).abs() < 1e-4);
        assert!(
            (slow_ang_mag / full_ang_mag - slow).abs() < 1e-4,
            "spin must scale by time_scale ({slow}), got ratio {}",
            slow_ang_mag / full_ang_mag
        );
    }
}
