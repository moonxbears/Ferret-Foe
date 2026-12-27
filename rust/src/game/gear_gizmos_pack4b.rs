//! Zero-allocation pooled 3D world gizmos and 60 Hz Jolt physics controllers for Pack 4B
//! wearables (indices `125..150`: Paintball Sentry, Stunt Ramp, Bouncy Castle, Hot-Potato Bomb,
//! Rail Cannon, Ice-Rink Blades, Suction Octo-Paws, Quicksand Sandals, Velcro Stack Socks,
//! Meteor Crater Boots, Tap-Dance Oxfords, Coaster Loop Skates, Circus Stilt Paws, Pinball
//! Flipper Shoes, Bubble Elevator Boots, Angler Fishing Rod, Wrecking Ball Crane, Comet Yo-Yo,
//! Alpine Cheese Wheel, Boxing Glove Trap, Maestro Baton, Party Drone Remote, Cartoon Paint
//! Roller, Titan Slingshot, and Chaos Snowglobe).
//!
//! All world nodes, `StaticBody3D` ramp colliders, and materials are pre-allocated once at
//! startup from shared [`MeshCache`], [`MaterialPalette`], and [`VfxShaderPalette`] — zero
//! per-frame heap allocations, zero inline materials or meshes, `TimeFreeze`-aware Jolt physics
//! via [`DeferredTimeStopQueue`], and panic-free FFI.

use crate::game::activities::ActivityTracker;
use crate::game::audio::{AudioBank, SfxKind};
use crate::game::gear_gizmos_pack2::compute_gizmo_ground_y;
use crate::game::manager::ChaosManager;
use crate::game::vfx_particles::{
    ParticleStyle, VFX_COLOR_SLOT_CYAN, VFX_COLOR_SLOT_DISCO, VFX_COLOR_SLOT_GOLD,
    VFX_COLOR_SLOT_PURPLE, VFX_COLOR_SLOT_RED, WorldVfxJuice,
};
use crate::game::vfx_shaders::VfxShaderPalette;
use crate::physics::props::PropWorld;
use crate::physics::ragdoll_npc::NpcWorld;
use crate::physics::time_freeze::DeferredTimeStopQueue;
use crate::physics::tuning::{
    COLLISION_LAYER_WORLD, PROP_MAX_SPEED_MPS, RAGDOLL_MAX_SPEED_MPS, clamp_vec3_len,
};
use crate::player::camera::OrbitCamera;
use crate::player::ferret::FerretAgent;
use crate::player::gear::{
    ABILITY_ANGLER_REEL_SPEED_MPS, ABILITY_BOUNCY_CASTLE_BASE_Y_MPS,
    ABILITY_BOUNCY_CASTLE_GROWTH_MULT, ABILITY_BOUNCY_CASTLE_SIZE_M, ABILITY_BOXING_TRAP_MAX_LIVE,
    ABILITY_BUBBLE_ELEVATOR_ASCENT_MPS, ABILITY_BUBBLE_ELEVATOR_HEIGHT_M,
    ABILITY_BUBBLE_ELEVATOR_RADIUS_M, ABILITY_CHEESE_BUMP_POWER_MPS, ABILITY_CHEESE_CHASE_RADIUS_M,
    ABILITY_CHEESE_DIAMETER_M, ABILITY_COASTER_EXIT_SPEED_MPS, ABILITY_COASTER_LOOP_DURATION_SECS,
    ABILITY_COASTER_LOOP_RADIUS_M, ABILITY_FLIPPERS_PADDLE_LENGTH_M, ABILITY_FLIPPERS_UP_LIFT_MPS,
    ABILITY_FLIPPERS_WHIP_POWER_MPS, ABILITY_HOT_POTATO_BASE_POWER_MPS,
    ABILITY_HOT_POTATO_BASE_RADIUS_M, ABILITY_HOT_POTATO_FUSE_SECS,
    ABILITY_HOT_POTATO_PASS_RADIUS_M, ABILITY_HOT_POTATO_POWER_PER_PASS_MPS,
    ABILITY_ICE_RINK_MAX_TILES, ABILITY_ICE_RINK_SLIDE_POWER_MPS,
    ABILITY_ICE_RINK_TILE_LIFETIME_SECS, ABILITY_ICE_RINK_TILE_RADIUS_M,
    ABILITY_MAESTRO_MAX_TARGETS, ABILITY_MAESTRO_SLAM_POWER_MPS, ABILITY_MAX_FERRET_SPEED_MPS,
    ABILITY_MAX_PROP_IMPULSE_MPS, ABILITY_METEOR_CRATER_POWER_MPS, ABILITY_METEOR_CRATER_RADIUS_M,
    ABILITY_METEOR_DIVE_SPEED_MPS, ABILITY_OCTO_BASE_DASH_MPS, ABILITY_OCTO_BUMP_POWER_MPS,
    ABILITY_OCTO_BUMP_RADIUS_M, ABILITY_OCTO_MAX_BOUNCES, ABILITY_OCTO_RICOCHET_MULT,
    ABILITY_PAINT_STRIP_BOUNCE_Y_MPS, ABILITY_PAINT_STRIP_FERRET_BOOST_MPS,
    ABILITY_PAINT_STRIP_LENGTH_M, ABILITY_PAINT_STRIP_MAX_LIVE, ABILITY_PAINT_STRIP_WIDTH_M,
    ABILITY_PARTY_DRONE_DART_INTERVAL_SECS, ABILITY_PARTY_DRONE_DART_RANGE_M,
    ABILITY_PARTY_DRONE_ORBIT_RADIUS_M, ABILITY_PARTY_DRONE_POP_POWER_MPS,
    ABILITY_QUICKSAND_BURP_UP_MPS, ABILITY_QUICKSAND_PULL_MPS, ABILITY_QUICKSAND_RADIUS_M,
    ABILITY_QUICKSAND_SWIRL_MPS, ABILITY_RAIL_RANGE_M, ABILITY_RAIL_VACUUM_PULL_MPS,
    ABILITY_RAIL_VACUUM_RADIUS_M, ABILITY_SENTRY_BALL_SPEED_MPS, ABILITY_SENTRY_FIRE_INTERVAL_SECS,
    ABILITY_SENTRY_MAX_LIVE, ABILITY_SENTRY_SPLAT_POWER_MPS, ABILITY_SENTRY_TARGET_RANGE_M,
    ABILITY_SLINGSHOT_LAUNCH_SPEED_MPS, ABILITY_SLINGSHOT_LAUNCH_UP_MPS,
    ABILITY_SNOWGLOBE_CHIME_POP_MPS, ABILITY_SNOWGLOBE_RADIUS_M, ABILITY_STILTS_HEIGHT_M,
    ABILITY_STILTS_SWEEP_POWER_MPS, ABILITY_STILTS_SWEEP_RADIUS_M,
    ABILITY_STUNT_RAMP_BOOST_SPEED_MPS, ABILITY_STUNT_RAMP_BOOST_UP_MPS,
    ABILITY_STUNT_RAMP_LENGTH_M, ABILITY_STUNT_RAMP_MAX_LIVE, ABILITY_STUNT_RAMP_WIDTH_M,
    ABILITY_TAP_DANCE_BEAT_INTERVAL_SECS, ABILITY_TAP_DANCE_FINALE_POWER_MPS,
    ABILITY_TAP_DANCE_FINALE_RADIUS_M, ABILITY_TAP_DANCE_HOP_POWER_MPS,
    ABILITY_TAP_DANCE_SHOCK_RANGE_M, ABILITY_TIME_SLOW_SCALE, ABILITY_VELCRO_GATHER_RADIUS_M,
    ABILITY_VELCRO_KICK_POWER_MPS, ABILITY_VELCRO_MAX_STACKED, ABILITY_WRECKING_BALL_DIAMETER_M,
    ABILITY_WRECKING_GANTRY_HEIGHT_M, ABILITY_WRECKING_IMPACT_POWER_MPS,
    ABILITY_WRECKING_MAX_ANGLE_RAD, ABILITY_YOYO_SNAP_PULL_MPS, ABILITY_YOYO_STRING_LENGTH_M,
    ABILITY_YOYO_SWEEP_POWER_MPS, ABILITY_YOYO_SWEEP_RADIUS_M, AbilityActivation,
    AbilityEffectKind, AbilityTickOutcome, compute_bouncy_castle_rebound_y,
    compute_coaster_loop_pose, compute_maestro_staff_slot, compute_pendulum_wrecking_ball_pos,
    compute_pendulum_wrecking_ball_vel, compute_quicksand_vortex_vel, compute_rail_vacuum_pull_vel,
    compute_snowglobe_blizzard_vel, compute_velcro_stack_slot,
};
use crate::world::landmarks::LandmarkId;
use crate::world::map::IslandMap;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::builtin::EulerOrder;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, MeshInstance3D, Node3D, ShaderMaterial,
    StandardMaterial3D, StaticBody3D,
};
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

const SENTRY_POOL_CAP: usize = ABILITY_SENTRY_MAX_LIVE;
const SENTRY_RETARGET_INTERVAL_SECS: f32 = 0.15;
const PAINTBALL_POOL_CAP: usize = 8;
const PAINTBALL_GRAVITY_MPS2: f32 = 11.5;
const PAINTBALL_LIFETIME_SECS: f32 = 1.65;

const RAMP_POOL_CAP: usize = ABILITY_STUNT_RAMP_MAX_LIVE;
const RAMP_PULSE_INTERVAL_SECS: f32 = 0.16;
const RAMP_FERRET_COOLDOWN_SECS: f32 = 0.42;

const CASTLE_TRACKER_CAP: usize = 16;
const CASTLE_BOUNCE_COOLDOWN_SECS: f32 = 0.28;
const CASTLE_SCAN_INTERVAL_SECS: f32 = 0.06;
const VELCRO_REGATHER_INTERVAL_SECS: f32 = 0.15;
const BOXING_TRAP_SCAN_INTERVAL_SECS: f32 = 0.08;
const RAGDOLL_POOL_SOFT_CAP: usize = 20;
const MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO: usize = 4;

const RAIL_RING_COUNT: usize = 4;
const RAIL_BEAM_FLASH_SECS: f32 = 0.34;
const RAIL_IMPLODE_VFX_SECS: f32 = 0.36;

const ICE_TILE_POOL_CAP: usize = ABILITY_ICE_RINK_MAX_TILES;
const ICE_TILE_DROP_INTERVAL_SECS: f32 = 0.42;
const ICE_TILE_MIN_SPACING_SQ_M: f32 = 2.0 * 2.0;
const ICE_TILE_PULSE_INTERVAL_SECS: f32 = 0.24;

const OCTO_BOUNCE_COOLDOWN_SECS: f32 = 0.22;
const OCTO_AFTERIMAGE_INTERVAL_SECS: f32 = 0.09;

const QUICKSAND_VFX_INTERVAL_SECS: f32 = 0.16;

const VELCRO_PULL_GAIN: f32 = 13.5;
const VELCRO_MAX_STACK: usize = ABILITY_VELCRO_MAX_STACKED;

const METEOR_TRAIL_INTERVAL_SECS: f32 = 0.05;
const METEOR_MAX_DIVE_SECS: f32 = 1.45;

const TAP_LINE_VFX_SECS: f32 = 0.34;

const COASTER_SEG_COUNT: usize = 16;
const COASTER_SPARK_INTERVAL_SECS: f32 = 0.07;

const STILTS_STEP_INTERVAL_SECS: f32 = 0.46;

const FLIPPER_SNAP_ANIM_SECS: f32 = 0.24;
const FLIPPER_SNAP_COOLDOWN_SECS: f32 = 0.34;

const ELEVATOR_RING_COUNT: usize = 3;
const ELEVATOR_BUBBLE_INTERVAL_SECS: f32 = 0.14;

const ANGLER_BOBBER_GRAVITY_MPS2: f32 = 14.0;
const ANGLER_REEL_ANIM_SECS: f32 = 0.45;

const WRECKING_HIT_COOLDOWN_SECS: f32 = 0.16;
const WRECKING_GONG_COOLDOWN_SECS: f32 = 0.36;

const YOYO_HOOK_CAP: usize = 4;
const YOYO_SWEEP_INTERVAL_SECS: f32 = 0.20;
const YOYO_SNAP_VFX_SECS: f32 = 0.28;

const CHEESE_SLOPE_GAIN_MPS2: f32 = 26.0;
const CHEESE_CHASE_REFRESH_SECS: f32 = 0.24;
const CHEESE_HIT_COOLDOWN_SECS: f32 = 0.18;
const CHEESE_DUST_INTERVAL_SECS: f32 = 0.09;

const BOXING_TRAP_POOL_CAP: usize = ABILITY_BOXING_TRAP_MAX_LIVE;
const BOXING_TRAP_ARM_DELAY_SECS: f32 = 0.18;
const BOXING_TRAP_PUNCH_HOLD_SECS: f32 = 0.52;
const BOXING_TRAP_TRIGGER_AHEAD_M: f32 = 3.5;

const MAESTRO_STAFF_LINE_COUNT: usize = 5;
const MAESTRO_MAX_TARGETS: usize = ABILITY_MAESTRO_MAX_TARGETS;
const MAESTRO_MOTE_INTERVAL_SECS: f32 = 0.18;
const MAESTRO_HARP_INTERVAL_SECS: f32 = 1.35;

const PARTY_DRONE_HOLD_SECS: f32 = 0.44;
const PARTY_DRONE_SPOTLIGHT_SECS: f32 = 0.40;

const PAINT_STRIP_POOL_CAP: usize = ABILITY_PAINT_STRIP_MAX_LIVE;
const PAINT_STRIP_PULSE_INTERVAL_SECS: f32 = 0.22;
const PAINT_STRIP_FERRET_CD_SECS: f32 = 0.34;

const SLINGSHOT_GRAVITY_MPS2: f32 = 16.0;
const SLINGSHOT_SMOKE_INTERVAL_SECS: f32 = 0.06;
const SLINGSHOT_MAX_FLIGHT_SECS: f32 = 2.3;

const SNOWGLOBE_FLAKE_INTERVAL_SECS: f32 = 0.09;
const SNOWGLOBE_SHAKE_INTERVAL_SECS: f32 = 0.34;

const MAX_RAGDOLL_VOICES_PER_BURST: usize = 2;
const SCRATCH_CAP: usize = 32;
const OFF_WORLD_PARK_POS: Vector3 = Vector3::new(0.0, -500.0, 0.0);

const PAINTBALL_COLORS_RGB: [[f32; 3]; 8] = [
    [1.00, 0.20, 0.28],
    [1.00, 0.78, 0.12],
    [1.00, 0.32, 0.80],
    [0.18, 0.72, 1.00],
    [0.24, 0.94, 0.56],
    [0.74, 0.30, 1.00],
    [1.00, 0.48, 0.12],
    [0.16, 0.94, 0.98],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackedTarget {
    Prop(u64),
    Npc(u64),
}

struct PaintballSentrySlot {
    root: Gd<Node3D>,
    turret_head: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    yaw_rad: f32,
    pitch_rad: f32,
    remaining_secs: f32,
    fire_cooldown_secs: f32,
    target_range_m: f32,
    fire_interval_secs: f32,
    ball_speed_mps: f32,
    splat_power_mps: f32,
    recoil_secs: f32,
    aim_target: Option<TrackedTarget>,
    aim_retarget_cd_secs: f32,
    color_seq: usize,
    spawn_order: u64,
}

struct PaintballSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    splat_power_mps: f32,
    color_rgb: [f32; 3],
    spawn_order: u64,
}

struct StuntRampSlot {
    body: Gd<StaticBody3D>,
    lower_shape: Gd<CollisionShape3D>,
    upper_shape: Gd<CollisionShape3D>,
    active: bool,
    center: Vector3,
    fwd: Vector3,
    right: Vector3,
    length_m: f32,
    width_m: f32,
    boost_speed_mps: f32,
    boost_up_mps: f32,
    remaining_secs: f32,
    ferret_cd_secs: f32,
    pulse_cd_secs: f32,
    spawn_order: u64,
}

struct IceTileSlot {
    disc: Gd<MeshInstance3D>,
    rim: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    dir: Vector3,
    radius_m: f32,
    slide_power_mps: f32,
    remaining_secs: f32,
    pulse_cd_secs: f32,
    spawn_order: u64,
}

#[derive(Debug, Clone, Copy)]
enum FishingPhase {
    Inactive,
    Casting {
        pos: Vector3,
        vel: Vector3,
        target: Option<TrackedTarget>,
        reel_speed_mps: f32,
        age_secs: f32,
    },
    Hooked {
        target: Option<TrackedTarget>,
        anchor_pos: Vector3,
        reel_speed_mps: f32,
    },
    Reeling {
        target: Option<TrackedTarget>,
        pos: Vector3,
        reel_speed_mps: f32,
        remaining_secs: f32,
    },
}

#[derive(Debug, Clone, Copy)]
enum BoxingTrapPhase {
    Inactive,
    Armed { arm_delay_secs: f32 },
    Punching { elapsed_secs: f32 },
}

struct BoxingTrapSlot {
    box_root: Gd<Node3D>,
    accordion: Gd<MeshInstance3D>,
    glove: Gd<Node3D>,
    phase: BoxingTrapPhase,
    pos: Vector3,
    fwd: Vector3,
    right: Vector3,
    remaining_secs: f32,
    scan_cd_secs: f32,
    trigger_radius_m: f32,
    punch_reach_m: f32,
    haymaker_power_mps: f32,
    spawn_order: u64,
}

struct PaintStripSlot {
    root: Gd<Node3D>,
    active: bool,
    center: Vector3,
    fwd: Vector3,
    right: Vector3,
    length_m: f32,
    width_m: f32,
    bounce_y_mps: f32,
    ferret_boost_mps: f32,
    remaining_secs: f32,
    ferret_cd_secs: f32,
    pulse_cd_secs: f32,
    spawn_order: u64,
}

#[derive(Debug, Clone, Copy)]
enum SlingshotPhase {
    Inactive,
    Loading {
        elapsed_secs: f32,
        load_delay_secs: f32,
        target: Option<TrackedTarget>,
    },
    Flying {
        target: Option<TrackedTarget>,
        pos: Vector3,
        vel: Vector3,
        elapsed_secs: f32,
    },
}

// ---------------------------------------------------------------------------
// Pure-Rust (Godot-free) Pack 4B gizmo math & slot helpers
// ---------------------------------------------------------------------------

/// Resolve effective world time scale (`0.0` during Time Freeze, `0.22` during Bullet Time,
/// `1.0` during normal play), safely clamping non-finite inputs.
pub fn resolve_pack4b_world_time_scale(outcome: &AbilityTickOutcome) -> f32 {
    if outcome.time_stop_active {
        0.0
    } else if outcome.world_time_scale.is_finite() && outcome.world_time_scale > 0.0 {
        outcome.world_time_scale.clamp(0.0, 1.0)
    } else if outcome.time_slow_active {
        ABILITY_TIME_SLOW_SCALE
    } else {
        1.0
    }
}

/// Canonical zero-allocation pool slot selector: chooses the first free slot, or recycles
/// the oldest active slot by `spawn_order`.
pub fn select_pack4b_pool_slot<T>(
    slots: &[T],
    is_free: impl Fn(&T) -> bool,
    spawn_order: impl Fn(&T) -> u64,
) -> usize {
    if slots.is_empty() {
        return 0;
    }
    slots.iter().position(&is_free).unwrap_or_else(|| {
        slots
            .iter()
            .enumerate()
            .min_by_key(|(_, s)| spawn_order(s))
            .map_or(0, |(i, _)| i)
    })
}

/// Check whether `pos` lies inside an oriented horizontal strip/ramp/flipper box centered at
/// `center` with unit axes `fwd`, `right`, extents `half_len_m`, `half_width_m`, and vertical
/// range `[min_dy_m, max_dy_m]`.
#[allow(clippy::too_many_arguments)]
pub fn point_in_oriented_strip(
    center: [f32; 3],
    fwd: [f32; 3],
    right: [f32; 3],
    half_len_m: f32,
    half_width_m: f32,
    min_dy_m: f32,
    max_dy_m: f32,
    pos: [f32; 3],
) -> bool {
    if !is_finite_arr(center)
        || !is_finite_arr(fwd)
        || !is_finite_arr(right)
        || !is_finite_arr(pos)
        || !half_len_m.is_finite()
        || !half_width_m.is_finite()
        || half_len_m <= 0.0
        || half_width_m <= 0.0
    {
        return false;
    }
    let rx = pos[0] - center[0];
    let ry = pos[1] - center[1];
    let rz = pos[2] - center[2];
    if ry < min_dy_m || ry > max_dy_m {
        return false;
    }
    let along = rx * fwd[0] + rz * fwd[2];
    let lat = rx * right[0] + rz * right[2];
    along.abs() <= half_len_m && lat.abs() <= half_width_m
}

/// Compute clamped forward + upward catapult velocity for `StuntRampPack`.
pub fn compute_stunt_ramp_launch_vel(
    fwd: [f32; 3],
    boost_speed_mps: f32,
    boost_up_mps: f32,
    max_speed_mps: f32,
) -> [f32; 3] {
    let dir = normalize_horiz_arr(fwd);
    let spd = finite_or(boost_speed_mps, ABILITY_STUNT_RAMP_BOOST_SPEED_MPS).clamp(4.0, 36.0);
    let up = finite_or(boost_up_mps, ABILITY_STUNT_RAMP_BOOST_UP_MPS).clamp(4.0, 28.0);
    let cap = finite_or(max_speed_mps, ABILITY_MAX_FERRET_SPEED_MPS).max(4.0);
    clamp_vec3_len([dir[0] * spd, up, dir[2] * spd], cap)
}

/// Record a bounce for `key` in a fixed-size bounce-tracker table (`(id, bounce_count, cooldown)`),
/// returning `Some(bounce_index_before_increment)` when off cooldown or `None` while cooling down.
pub fn record_castle_bounce(
    table: &mut [(u64, u32, f32)],
    key: u64,
    cooldown_secs: f32,
) -> Option<u32> {
    if key == 0 || table.is_empty() {
        return None;
    }
    let cd = finite_or(cooldown_secs, CASTLE_BOUNCE_COOLDOWN_SECS).clamp(0.05, 2.0);
    if let Some(entry) = table.iter_mut().find(|e| e.0 == key) {
        if entry.2 > 0.0 {
            return None;
        }
        let bounce_idx = entry.1;
        entry.1 = entry.1.saturating_add(1).min(8);
        entry.2 = cd;
        return Some(bounce_idx);
    }
    let slot_idx = table
        .iter()
        .position(|e| e.0 == 0)
        .or_else(|| table.iter().position(|e| e.2 <= 0.0))
        .unwrap_or(0);
    table[slot_idx] = (key, 1, cd);
    Some(0)
}

/// Compute accelerating tick interval (`0.55 s -> 0.14 s`) for `HotPotatoBombPack`.
pub fn compute_hot_potato_tick_interval_secs(remaining_secs: f32, total_secs: f32) -> f32 {
    if !remaining_secs.is_finite() || !total_secs.is_finite() || total_secs <= 0.0 {
        return 0.35;
    }
    let frac = (remaining_secs / total_secs).clamp(0.0, 1.0);
    0.14 + 0.41 * frac * frac
}

/// Compute escalating `(blast_radius_m, blast_power_mps)` for `HotPotatoBombPack` based on passes.
pub fn compute_hot_potato_blast_params(
    pass_count: u32,
    base_radius_m: f32,
    base_power_mps: f32,
    power_per_pass_mps: f32,
) -> (f32, f32) {
    let passes = pass_count.min(8) as f32;
    let br = finite_or(base_radius_m, ABILITY_HOT_POTATO_BASE_RADIUS_M).clamp(4.0, 14.0);
    let bp = finite_or(base_power_mps, ABILITY_HOT_POTATO_BASE_POWER_MPS).clamp(8.0, 34.0);
    let pp = finite_or(power_per_pass_mps, ABILITY_HOT_POTATO_POWER_PER_PASS_MPS).clamp(0.0, 8.0);
    let radius = (br + passes * 1.10).clamp(4.0, 14.5);
    let power = (bp + passes * pp).clamp(8.0, ABILITY_MAX_PROP_IMPULSE_MPS);
    (radius, power)
}

/// Compute railgun corridor ring radius: expands during initial shot, collapses inward during vacuum implosion.
pub fn compute_rail_ring_radius_m(progress_01: f32, imploding: bool, vacuum_radius_m: f32) -> f32 {
    let p = finite_or(progress_01, 0.0).clamp(0.0, 1.0);
    let vr = finite_or(vacuum_radius_m, ABILITY_RAIL_VACUUM_RADIUS_M).clamp(2.0, 12.0);
    if imploding {
        let ease = 1.0 - p * p;
        (0.45 + (vr * 0.85 - 0.45) * ease).max(0.35)
    } else {
        0.55 + 2.1 * (1.0 - (1.0 - p).powi(2))
    }
}

/// Compute escalating speed (`base * mult^bounces`) for `SuctionOctoPaws`, clamped safely.
pub fn compute_octo_chain_speed_mps(base_speed_mps: f32, mult: f32, bounces_done: usize) -> f32 {
    let base = finite_or(base_speed_mps, ABILITY_OCTO_BASE_DASH_MPS).clamp(8.0, 30.0);
    let m = finite_or(mult, ABILITY_OCTO_RICOCHET_MULT).clamp(1.0, 1.45);
    let exp = bounces_done.min(ABILITY_OCTO_MAX_BOUNCES) as i32;
    (base * m.powi(exp)).clamp(base, ABILITY_MAX_FERRET_SPEED_MPS)
}

/// Compute directional shock-line unit vector for beats 1 (left), 2 (right), and 3 (forward)
/// of `TapDanceOxfords`.
pub fn compute_tap_dance_beat_dir(fwd: [f32; 3], right: [f32; 3], beat_idx: u8) -> [f32; 3] {
    let f = normalize_horiz_arr(fwd);
    let r = normalize_horiz_arr(right);
    match beat_idx {
        0 => [-r[0], 0.0, -r[2]],
        1 => [r[0], 0.0, r[2]],
        _ => f,
    }
}

/// Compute twin pinball flipper paddle yaw offsets `(left_offset_rad, right_offset_rad)`
/// snapping briskly forward as `snap_frac` sweeps `0.0 -> 1.0`.
pub fn compute_flipper_paddle_angles_rad(snap_frac: f32) -> (f32, f32) {
    let f = finite_or(snap_frac, 0.0).clamp(0.0, 1.0);
    // Quick snap forward over the first 35%, smooth spring return over the remainder.
    let punch = if f <= 0.0 {
        0.0
    } else if f < 0.35 {
        let u = f / 0.35;
        u * (2.0 - u)
    } else {
        let u = (f - 0.35) / 0.65;
        (1.0 - u).powi(2)
    };
    let rest_angle = -0.44_f32;
    let peak_angle = 0.56_f32;
    let angle = rest_angle + (peak_angle - rest_angle) * punch;
    (angle, -angle)
}

/// Compute barrel `(yaw_rad, pitch_rad)` aiming a Paintball Sentry muzzle directly at `target_pos`.
pub fn compute_sentry_aim_angles(muzzle_pos: [f32; 3], target_pos: [f32; 3]) -> (f32, f32) {
    if !is_finite_arr(muzzle_pos) || !is_finite_arr(target_pos) {
        return (0.0, 0.0);
    }
    let dx = target_pos[0] - muzzle_pos[0];
    let dy = target_pos[1] - muzzle_pos[1];
    let dz = target_pos[2] - muzzle_pos[2];
    let horiz = dx.hypot(dz);
    if horiz < 1e-4 {
        return (0.0, 0.0);
    }
    let yaw = dx.atan2(dz);
    let pitch = (-dy.atan2(horiz)).clamp(-0.65, 0.45);
    (yaw, pitch)
}

/// Compute whip-reel velocity pulling a hooked target back across terrain toward `ferret_pos`.
pub fn compute_angler_reel_vel(
    ferret_pos: [f32; 3],
    target_pos: [f32; 3],
    reel_speed_mps: f32,
) -> [f32; 3] {
    if !is_finite_arr(ferret_pos) || !is_finite_arr(target_pos) {
        return [0.0, 6.0, 0.0];
    }
    let speed = finite_or(reel_speed_mps, ABILITY_ANGLER_REEL_SPEED_MPS).clamp(8.0, 34.0);
    let dx = ferret_pos[0] - target_pos[0];
    let dy = (ferret_pos[1] + 0.85) - target_pos[1];
    let dz = ferret_pos[2] - target_pos[2];
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if dist < 0.05 {
        return [0.0, 6.5, 0.0];
    }
    let inv = dist.recip();
    let lift = (0.36 + (dist * 0.015).min(0.28)).clamp(0.25, 0.65);
    let dir = normalize_vec3_arr([dx * inv, (dy * inv) + lift, dz * inv]);
    clamp_vec3_len(
        [dir[0] * speed, dir[1] * speed, dir[2] * speed],
        ABILITY_MAX_PROP_IMPULSE_MPS,
    )
}

/// Compute downhill terrain-slope acceleration on XZ for `AlpineCheeseWheel`.
pub fn compute_cheese_slope_accel_xz(terrain_normal: [f32; 3], slope_gain_mps2: f32) -> [f32; 3] {
    if !is_finite_arr(terrain_normal) || !slope_gain_mps2.is_finite() {
        return [0.0; 3];
    }
    let gain = slope_gain_mps2.clamp(0.0, 40.0);
    // Steepness projects normal's horizontal tilt downhill cleanly.
    [terrain_normal[0] * gain, 0.0, terrain_normal[2] * gain]
}

/// Compute accordion boxing glove punch extension (`0.0..=punch_reach_m`) over punch animation.
pub fn compute_boxing_glove_extension_m(elapsed_secs: f32, punch_reach_m: f32) -> f32 {
    if !elapsed_secs.is_finite() || !punch_reach_m.is_finite() || punch_reach_m <= 0.0 {
        return 0.0;
    }
    let reach = punch_reach_m.clamp(1.0, 8.0);
    let t = elapsed_secs.max(0.0);
    if t < 0.12 {
        let u = t / 0.12;
        reach * (1.0 - (1.0 - u).powi(3))
    } else if t < BOXING_TRAP_PUNCH_HOLD_SECS {
        let wobble = ((t - 0.12) * 32.0).sin() * 0.22 * (1.0 - t / BOXING_TRAP_PUNCH_HOLD_SECS);
        (reach + wobble).clamp(0.5, reach + 0.3)
    } else {
        0.0
    }
}

/// Compute shoulder-orbit hover world position for `PartyDroneRemote`.
pub fn compute_party_drone_orbit_pos(
    ferret_pos: [f32; 3],
    orbit_radius_m: f32,
    time_secs: f32,
) -> [f32; 3] {
    let base = [
        finite_or(ferret_pos[0], 0.0),
        finite_or(ferret_pos[1], 0.0),
        finite_or(ferret_pos[2], 0.0),
    ];
    let r = finite_or(orbit_radius_m, ABILITY_PARTY_DRONE_ORBIT_RADIUS_M).clamp(1.2, 4.5);
    let t = finite_or(time_secs, 0.0);
    let ang = t * 2.4;
    let bob = (t * 5.2).sin() * 0.24;
    [
        base[0] + ang.cos() * r,
        base[1] + 2.05 + bob,
        base[2] + ang.sin() * r,
    ]
}

/// Compute backward elastic pouch pullback distance (`0.0..=2.4 m`) during `TitanSlingshot` load.
pub fn compute_slingshot_pouch_pull_m(elapsed_secs: f32, load_delay_secs: f32) -> f32 {
    if !elapsed_secs.is_finite() || !load_delay_secs.is_finite() || load_delay_secs <= 0.0 {
        return 0.0;
    }
    let u = (elapsed_secs / load_delay_secs).clamp(0.0, 1.0);
    2.4 * (1.0 - (1.0 - u).powi(2))
}

/// Remaining newly-triggered NPC ragdoll budget for one gizmo on a single 60 Hz tick.
///
/// Already-ragdolled NPCs reuse their live rig and do not spend this budget; standing NPCs spend
/// 1 unit each up to `min(per_gizmo_cap, RAGDOLL_POOL_SOFT_CAP - active_ragdolls)` so simultaneous
/// gizmos never exhaust the 20-rig ragdoll pool and trigger mid-frame Jolt rig allocations.
pub fn compute_tick_new_ragdoll_budget(
    active_ragdolls: usize,
    time_frozen: bool,
    per_gizmo_cap: usize,
) -> usize {
    if time_frozen {
        return per_gizmo_cap;
    }
    let headroom = RAGDOLL_POOL_SOFT_CAP.saturating_sub(active_ragdolls);
    per_gizmo_cap.min(headroom)
}

// ---------------------------------------------------------------------------
// Pack4BWorldGizmos (lazily-initialized zero-allocation world controller)
// ---------------------------------------------------------------------------

/// Lazily-initialized 3D world gizmo and 60 Hz Jolt physics controller for Pack 4B wearables
/// (indices `125..150`: `PaintballSentryPack` through `ChaosSnowglobe`).
///
/// Allocates zero Godot nodes at startup; the pooled rig and `StaticBody3D` stunt ramps mount
/// lazily on first Pack 4B trigger and tear down cleanly on `shutdown`.
pub struct Pack4BWorldGizmos {
    parent: Gd<Node3D>,
    mats: Rc<MaterialPalette>,
    mesh_cache: Rc<MeshCache>,
    vfx_shaders: Rc<VfxShaderPalette>,
    inner: Option<Box<Pack4BWorldGizmosInner>>,
}

impl Pack4BWorldGizmos {
    /// Create a lightweight lazy handle for Pack 4B world gizmos under `parent` (zero boot nodes).
    pub fn new(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        Self::new_lazy(
            parent.clone(),
            Rc::new(mats.clone()),
            Rc::new(mesh_cache.clone()),
            Rc::new(vfx_shaders.clone()),
        )
    }

    /// Create a lightweight lazy handle sharing pre-wrapped `Rc` asset palettes.
    pub(crate) fn new_lazy(
        parent: Gd<Node3D>,
        mats: Rc<MaterialPalette>,
        mesh_cache: Rc<MeshCache>,
        vfx_shaders: Rc<VfxShaderPalette>,
    ) -> Self {
        Self {
            parent,
            mats,
            mesh_cache,
            vfx_shaders,
            inner: None,
        }
    }

    fn ensure_init(&mut self) -> Option<&mut Pack4BWorldGizmosInner> {
        if self.inner.is_none() {
            if !self.parent.is_instance_valid() || !self.parent.is_inside_tree() {
                return None;
            }
            self.inner = Some(Box::new(Pack4BWorldGizmosInner::new(
                &mut self.parent,
                &self.mats,
                &self.mesh_cache,
                &self.vfx_shaders,
            )));
        }
        self.inner.as_deref_mut()
    }

    /// Number of currently live autonomous Paintball Sentries (`0..=2`).
    pub fn sentries_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.sentries_live())
    }

    /// Number of currently live deployable booster stunt ramps (`0..=3`).
    pub fn ramps_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.ramps_live())
    }

    /// Number of currently live inflatable bouncy-castle pads (`0..=1`).
    pub fn bouncy_castle_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.bouncy_castle_live())
    }

    /// Returns `true` while a Hot-Potato panic bomb is ticking.
    pub fn hot_potato_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.hot_potato_active())
    }

    /// Number of currently live glistening cyan ice tiles (`0..=10`).
    pub fn ice_tiles_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.ice_tiles_live())
    }

    /// Returns `true` while the swirling golden Quicksand vortex is active.
    pub fn quicksand_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.quicksand_active())
    }

    /// Number of props currently magnetically stacked in the Velcro Jenga tower (`0..=6`).
    pub fn velcro_stacked(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.velcro_stacked())
    }

    /// Returns `true` while the glowing 7 m neon roller-coaster loop is live or being ridden.
    pub fn coaster_loop_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.coaster_loop_active())
    }

    /// Number of currently planted neon arcade pinball flipper paddles (`0` or `2`).
    pub fn flippers_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.flippers_live())
    }

    /// Returns `true` while the 12 m glassy Bubble Elevator column is live.
    pub fn bubble_elevator_active(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|i| i.bubble_elevator_active())
    }

    /// Returns `true` while the Angler Fishing Rod bobber is casting, hooked, or reeling.
    pub fn fishing_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.fishing_active())
    }

    /// Returns `true` while the 7 m Wrecking-Ball Crane gantry is swinging.
    pub fn wrecking_ball_active(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|i| i.wrecking_ball_active())
    }

    /// Returns `true` while the giant 1.8 m Alpine Cheese Wheel is rolling.
    pub fn cheese_wheel_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.cheese_wheel_active())
    }

    /// Number of currently live proximity Boxing-Glove ambush traps (`0..=3`).
    pub fn boxing_traps_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.boxing_traps_live())
    }

    /// Returns `true` while the hovering Quad-Rotor Party Drone is active.
    pub fn party_drone_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.party_drone_active())
    }

    /// Number of currently live magenta Cartoon Bounce-Paint road strips (`0..=2`).
    pub fn paint_strips_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.paint_strips_live())
    }

    /// Returns `true` while the 13 m Chaos Snowglobe blizzard dome is enclosing the area.
    pub fn snowglobe_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.snowglobe_active())
    }

    /// Hide and park all Pack 4B world gizmos and Jolt colliders immediately (e.g. fast travel).
    pub fn reset(&mut self) {
        if let Some(inner) = self.inner.as_deref_mut() {
            inner.reset();
        }
    }

    /// Free the pooled Pack 4B world gizmo container cleanly on `exit_tree` (zero orphan nodes).
    pub fn shutdown(&mut self) {
        if let Some(mut inner) = self.inner.take() {
            inner.shutdown();
        }
    }

    /// Execute immediate activation physics and pooled VFX for any of the 25 Pack 4B wearable
    /// effects (`125..150`, including early-toggle triggers). Returns `true` when handled,
    /// or `false` for non-Pack-4B variants.
    #[allow(clippy::too_many_arguments)]
    pub fn trigger(
        &mut self,
        act: &AbilityActivation,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) -> bool {
        let Some(inner) = self.ensure_init() else {
            return false;
        };
        inner.trigger(
            act,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            map,
            queue,
            nearest_landmark,
            juice,
        )
    }

    /// Advance all 25 Pack 4B pooled world gizmos, colliders, projectiles, and sustained fields
    /// at 60 Hz with zero heap allocations and strict `TimeFreeze` support.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt: f32,
        outcome: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let Some(inner) = self.inner.as_deref_mut() else {
            return;
        };
        inner.step(
            dt,
            outcome,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            map,
            queue,
            nearest_landmark,
            juice,
        );
    }
}

/// Complete pooled 3D world gizmo and 60 Hz Jolt physics controller for Pack 4B wearables
/// (indices `125..150`: `PaintballSentryPack` through `ChaosSnowglobe`).
struct Pack4BWorldGizmosInner {
    root: Gd<Node3D>,
    // 125 PaintballSentryPack
    sentries: [PaintballSentrySlot; SENTRY_POOL_CAP],
    paintballs: [PaintballSlot; PAINTBALL_POOL_CAP],
    // 126 StuntRampPack
    ramps: [StuntRampSlot; RAMP_POOL_CAP],
    // 127 BouncyCastlePack
    castle_root: Gd<Node3D>,
    castle_ring: Gd<MeshInstance3D>,
    castle_active: bool,
    castle_pos: Vector3,
    castle_size_m: f32,
    castle_base_y_mps: f32,
    castle_growth_mult: f32,
    castle_remaining_secs: f32,
    castle_ferret_bounces: u32,
    castle_ferret_cd_secs: f32,
    castle_squash_secs: f32,
    castle_scan_cd_secs: f32,
    castle_bounce_table: [(u64, u32, f32); CASTLE_TRACKER_CAP],
    // 128 HotPotatoBombPack
    potato_root: Gd<Node3D>,
    potato_ring: Gd<MeshInstance3D>,
    potato_active: bool,
    potato_carrier_id: Option<u64>,
    potato_last_carrier_id: Option<u64>,
    potato_pos: Vector3,
    potato_fuse_remaining_secs: f32,
    potato_fuse_total_secs: f32,
    potato_pass_radius_m: f32,
    potato_base_radius_m: f32,
    potato_base_power_mps: f32,
    potato_power_per_pass_mps: f32,
    potato_pass_count: u32,
    potato_pass_cd_secs: f32,
    potato_tick_accum_secs: f32,
    // 129 RailCannonPack
    rail_outer: Gd<MeshInstance3D>,
    rail_core: Gd<MeshInstance3D>,
    rail_rings: [Gd<MeshInstance3D>; RAIL_RING_COUNT],
    rail_vfx_timer_secs: f32,
    rail_vfx_duration_secs: f32,
    rail_origin: Vector3,
    rail_dir: Vector3,
    rail_range_m: f32,
    rail_vacuum_radius_m: f32,
    rail_vacuum_pull_mps: f32,
    rail_imploding: bool,
    // 130 IceRinkBlades
    ice_tiles: [IceTileSlot; ICE_TILE_POOL_CAP],
    ice_tile_radius_m: f32,
    ice_tile_lifetime_secs: f32,
    ice_tile_slide_power_mps: f32,
    ice_drop_accum_secs: f32,
    ice_last_drop_pos: Vector3,
    ice_has_last_drop: bool,
    // 131 SuctionOctoPaws
    octo_ring: Gd<MeshInstance3D>,
    octo_dir: Vector3,
    octo_speed_mps: f32,
    octo_base_speed_mps: f32,
    octo_ricochet_mult: f32,
    octo_bounces_done: usize,
    octo_max_bounces: usize,
    octo_bump_radius_m: f32,
    octo_bump_power_mps: f32,
    octo_bounce_cd_secs: f32,
    octo_afterimage_accum_secs: f32,
    // 132 QuicksandSandals
    quicksand_disc: Gd<MeshInstance3D>,
    quicksand_outer_ring: Gd<MeshInstance3D>,
    quicksand_inner_ring: Gd<MeshInstance3D>,
    quicksand_active: bool,
    quicksand_center: Vector3,
    quicksand_radius_m: f32,
    quicksand_swirl_mps: f32,
    quicksand_pull_mps: f32,
    quicksand_burp_up_mps: f32,
    quicksand_vfx_accum_secs: f32,
    // 133 VelcroStackSocks
    velcro_base_ring: Gd<MeshInstance3D>,
    velcro_tethers: [Gd<MeshInstance3D>; VELCRO_MAX_STACK],
    velcro_stacked_props: [Option<u64>; VELCRO_MAX_STACK],
    velcro_stacked_len: usize,
    velcro_gather_radius_m: f32,
    velcro_kick_power_mps: f32,
    velcro_gather_cd_secs: f32,
    velcro_active: bool,
    // 134 MeteorCraterBoots
    meteor_reticle_outer: Gd<MeshInstance3D>,
    meteor_reticle_inner: Gd<MeshInstance3D>,
    meteor_flame_cone: Gd<MeshInstance3D>,
    meteor_diving: bool,
    meteor_dive_elapsed_secs: f32,
    meteor_dive_speed_mps: f32,
    meteor_crater_radius_m: f32,
    meteor_crater_power_mps: f32,
    meteor_trail_accum_secs: f32,
    // 135 TapDanceOxfords
    tap_stage_ring: Gd<MeshInstance3D>,
    tap_shock_line: Gd<MeshInstance3D>,
    tap_beat_interval_secs: f32,
    tap_elapsed_secs: f32,
    tap_beats_fired: u8,
    tap_shock_range_m: f32,
    tap_hop_power_mps: f32,
    tap_finale_radius_m: f32,
    tap_finale_power_mps: f32,
    tap_line_timer_secs: f32,
    tap_line_origin: Vector3,
    tap_line_dir: Vector3,
    // 136 CoasterLoopSkates
    coaster_root: Gd<Node3D>,
    coaster_segments: [Gd<MeshInstance3D>; COASTER_SEG_COUNT],
    coaster_track_remaining_secs: f32,
    coaster_riding: bool,
    coaster_ride_elapsed_secs: f32,
    coaster_ride_duration_secs: f32,
    coaster_origin: Vector3,
    coaster_fwd: Vector3,
    coaster_loop_radius_m: f32,
    coaster_exit_speed_mps: f32,
    coaster_spark_accum_secs: f32,
    // 137 CircusStiltPaws
    stilt_left: Gd<Node3D>,
    stilt_right: Gd<Node3D>,
    stilts_sweep_radius_m: f32,
    stilts_sweep_power_mps: f32,
    stilts_step_accum_secs: f32,
    stilts_stride_phase: f32,
    // 138 PinballFlipperShoes
    flipper_left: Gd<Node3D>,
    flipper_right: Gd<Node3D>,
    flippers_active: bool,
    flippers_center: Vector3,
    flippers_fwd: Vector3,
    flippers_right: Vector3,
    flippers_yaw_rad: f32,
    flippers_paddle_len_m: f32,
    flippers_whip_power_mps: f32,
    flippers_up_lift_mps: f32,
    flippers_remaining_secs: f32,
    flippers_snap_anim_secs: f32,
    flippers_snap_cd_secs: f32,
    flippers_combo: usize,
    // 139 BubbleElevatorBoots
    elevator_shaft: Gd<MeshInstance3D>,
    elevator_base_ring: Gd<MeshInstance3D>,
    elevator_top_ring: Gd<MeshInstance3D>,
    elevator_rings: [Gd<MeshInstance3D>; ELEVATOR_RING_COUNT],
    elevator_active: bool,
    elevator_base_pos: Vector3,
    elevator_height_m: f32,
    elevator_radius_m: f32,
    elevator_ascent_mps: f32,
    elevator_remaining_secs: f32,
    elevator_bubble_accum_secs: f32,
    // 140 AnglerFishingRod
    bobber_root: Gd<Node3D>,
    fishing_line: Gd<MeshInstance3D>,
    bobber_ring: Gd<MeshInstance3D>,
    fishing_phase: FishingPhase,
    // 141 WreckingBallCrane
    crane_gantry: Gd<Node3D>,
    crane_cable: Gd<MeshInstance3D>,
    crane_ball: Gd<Node3D>,
    wrecking_active: bool,
    wrecking_pivot: Vector3,
    wrecking_swing_axis: Vector3,
    wrecking_rope_len_m: f32,
    wrecking_ball_radius_m: f32,
    wrecking_impact_power_mps: f32,
    wrecking_elapsed_secs: f32,
    wrecking_remaining_secs: f32,
    wrecking_hit_cd_secs: f32,
    wrecking_gong_cd_secs: f32,
    // 142 CometYoYo
    yoyo_root: Gd<Node3D>,
    yoyo_tether: Gd<MeshInstance3D>,
    yoyo_spin_ring: Gd<MeshInstance3D>,
    yoyo_pos: Vector3,
    yoyo_string_len_m: f32,
    yoyo_sweep_radius_m: f32,
    yoyo_sweep_power_mps: f32,
    yoyo_snap_pull_mps: f32,
    yoyo_sweep_cd_secs: f32,
    yoyo_hooked_props: [Option<u64>; YOYO_HOOK_CAP],
    yoyo_hooked_len: usize,
    yoyo_snap_vfx_secs: f32,
    // 143 AlpineCheeseWheel
    cheese_root: Gd<Node3D>,
    cheese_dust_ring: Gd<MeshInstance3D>,
    cheese_active: bool,
    cheese_pos: Vector3,
    cheese_vel_xz: Vector3,
    cheese_radius_m: f32,
    cheese_remaining_secs: f32,
    cheese_chase_radius_m: f32,
    cheese_bump_power_mps: f32,
    cheese_roll_rad: f32,
    cheese_chase_accum_secs: f32,
    cheese_hit_cd_secs: f32,
    cheese_dust_accum_secs: f32,
    // 144 BoxingGloveTrap
    boxing_traps: [BoxingTrapSlot; BOXING_TRAP_POOL_CAP],
    // 145 MaestroBaton
    maestro_lines: [Gd<MeshInstance3D>; MAESTRO_STAFF_LINE_COUNT],
    maestro_targets: [Option<TrackedTarget>; MAESTRO_MAX_TARGETS],
    maestro_target_len: usize,
    maestro_slam_power_mps: f32,
    maestro_mote_accum_secs: f32,
    maestro_harp_accum_secs: f32,
    maestro_active: bool,
    // 146 PartyDroneRemote
    drone_root: Gd<Node3D>,
    drone_spotlight: Gd<MeshInstance3D>,
    drone_active: bool,
    drone_pos: Vector3,
    drone_orbit_radius_m: f32,
    drone_dart_interval_secs: f32,
    drone_dart_range_m: f32,
    drone_pop_power_mps: f32,
    drone_dart_accum_secs: f32,
    drone_dart_target: Option<Vector3>,
    drone_hold_secs: f32,
    drone_spotlight_secs: f32,
    // 147 CartoonPaintRoller
    paint_strips: [PaintStripSlot; PAINT_STRIP_POOL_CAP],
    // 148 TitanSlingshot
    slingshot_root: Gd<Node3D>,
    slingshot_band_l: Gd<MeshInstance3D>,
    slingshot_band_r: Gd<MeshInstance3D>,
    slingshot_pouch: Gd<MeshInstance3D>,
    slingshot_phase: SlingshotPhase,
    slingshot_origin: Vector3,
    slingshot_fwd: Vector3,
    slingshot_right: Vector3,
    slingshot_launch_speed_mps: f32,
    slingshot_launch_up_mps: f32,
    slingshot_smoke_accum_secs: f32,
    // 149 ChaosSnowglobe
    snowglobe_dome: Gd<MeshInstance3D>,
    snowglobe_sheen: Gd<MeshInstance3D>,
    snowglobe_base: Gd<MeshInstance3D>,
    snowglobe_active: bool,
    snowglobe_center: Vector3,
    snowglobe_radius_m: f32,
    snowglobe_chime_pop_mps: f32,
    snowglobe_flake_accum_secs: f32,
    snowglobe_shake_accum_secs: f32,
    // Shared scratch buffers & timekeeping (zero per-frame heap allocs)
    vfx_time_secs: f32,
    next_spawn_order: u64,
    scratch_props: Vec<u64>,
    scratch_npcs: Vec<u64>,
    scratch_prop_poses: Vec<(u64, Vector3)>,
    scratch_npc_poses: Vec<(u64, Vector3)>,
    scratch_npc_hits: Vec<usize>,
}

impl Pack4BWorldGizmosInner {
    /// Allocate and mount all pooled Pack 4B world gizmos and Jolt colliders on first Pack 4B use.
    fn new(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("Pack4BWorldGizmos");
        parent.add_child(&root);

        // 125. PaintballSentryPack: 2 tripod turrets + 8 pooled rainbow paintball blobs.
        let sentries = std::array::from_fn(|i| {
            let (sentry_root, turret_head) =
                build_paintball_sentry_node(i, &mut root, mats, mesh_cache, vfx_shaders);
            PaintballSentrySlot {
                root: sentry_root,
                turret_head,
                active: false,
                pos: Vector3::ZERO,
                yaw_rad: 0.0,
                pitch_rad: 0.0,
                remaining_secs: 0.0,
                fire_cooldown_secs: 0.0,
                target_range_m: ABILITY_SENTRY_TARGET_RANGE_M,
                fire_interval_secs: ABILITY_SENTRY_FIRE_INTERVAL_SECS,
                ball_speed_mps: ABILITY_SENTRY_BALL_SPEED_MPS,
                splat_power_mps: ABILITY_SENTRY_SPLAT_POWER_MPS,
                recoil_secs: 0.0,
                aim_target: None,
                aim_retarget_cd_secs: 0.0,
                color_seq: i * 3,
                spawn_order: 0,
            }
        });
        let paintballs = std::array::from_fn(|i| {
            let mat = match i % 8 {
                0 => &mats.cup_red,
                1 => &mats.hard_hat_yellow,
                2 => &mats.shopper_pink,
                3 => &mats.trampoline_blue,
                4 => &mats.pastel_mint,
                5 => &mats.musician_purple,
                6 => &mats.highway_orange,
                _ => &mats.crystal_cyan,
            };
            let mesh = make_vfx_mesh(
                &mut root,
                &format!("PaintballBlob_{i}"),
                &mesh_cache.sphere_12x6,
                mat,
            );
            PaintballSlot {
                mesh,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                remaining_secs: 0.0,
                splat_power_mps: ABILITY_SENTRY_SPLAT_POWER_MPS,
                color_rgb: PAINTBALL_COLORS_RGB[i % PAINTBALL_COLORS_RGB.len()],
                spawn_order: 0,
            }
        });

        // 126. StuntRampPack: 3 pooled solid Jolt StaticBody3D curved booster stunt ramps.
        let mut ramp_lower_box = BoxShape3D::new_gd();
        ramp_lower_box.set_size(Vector3::new(ABILITY_STUNT_RAMP_WIDTH_M, 0.28, 3.25));
        let mut ramp_upper_box = BoxShape3D::new_gd();
        ramp_upper_box.set_size(Vector3::new(ABILITY_STUNT_RAMP_WIDTH_M, 0.28, 3.25));
        let ramps = std::array::from_fn(|i| {
            let mut body = StaticBody3D::new_alloc();
            body.set_name(&format!("StuntBoosterRamp_{i}"));
            body.set_collision_layer(COLLISION_LAYER_WORLD);
            body.set_collision_mask(COLLISION_LAYER_WORLD);
            body.set_visible(false);

            let mut lower_shape = CollisionShape3D::new_alloc();
            lower_shape.set_shape(&ramp_lower_box);
            lower_shape.set_position(Vector3::new(0.0, 0.42, -1.42));
            lower_shape.set_rotation(Vector3::new(-0.24, 0.0, 0.0));
            lower_shape.set_disabled(true);
            body.add_child(&lower_shape);

            let mut upper_shape = CollisionShape3D::new_alloc();
            upper_shape.set_shape(&ramp_upper_box);
            upper_shape.set_position(Vector3::new(0.0, 1.48, 1.38));
            upper_shape.set_rotation(Vector3::new(-0.44, 0.0, 0.0));
            upper_shape.set_disabled(true);
            body.add_child(&upper_shape);

            build_stunt_ramp_visual(&mut body, mats, mesh_cache, vfx_shaders);
            root.add_child(&body);
            if body.is_inside_tree() {
                body.set_global_position(OFF_WORLD_PARK_POS);
            }

            StuntRampSlot {
                body,
                lower_shape,
                upper_shape,
                active: false,
                center: OFF_WORLD_PARK_POS,
                fwd: Vector3::FORWARD,
                right: Vector3::RIGHT,
                length_m: ABILITY_STUNT_RAMP_LENGTH_M,
                width_m: ABILITY_STUNT_RAMP_WIDTH_M,
                boost_speed_mps: ABILITY_STUNT_RAMP_BOOST_SPEED_MPS,
                boost_up_mps: ABILITY_STUNT_RAMP_BOOST_UP_MPS,
                remaining_secs: 0.0,
                ferret_cd_secs: 0.0,
                pulse_cd_secs: 0.0,
                spawn_order: 0,
            }
        });

        // 127. BouncyCastlePack: colorful 5m x 5m 4-turret inflatable castle + rainbow ring.
        let castle_root = build_bouncy_castle_node(&mut root, mats, mesh_cache);
        let castle_ring = make_shader_mesh(
            &mut root,
            "BouncyCastleRainbowRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_disco_rainbow,
        );

        // 128. HotPotatoBombPack: blinking smiley bomb + pulsing red danger ring.
        let potato_root = build_hot_potato_node(&mut root, mats, mesh_cache, vfx_shaders);
        let potato_ring = make_shader_mesh(
            &mut root,
            "HotPotatoDangerRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_red,
        );

        // 129. RailCannonPack: 36m glowing cyan-white rail beam + 4 sonic/implosion rings.
        let rail_outer = make_shader_mesh(
            &mut root,
            "RailCannonOuterBeam",
            &mesh_cache.cyl_12,
            &vfx_shaders.beam_lightning_cyan,
        );
        let rail_core = make_vfx_mesh(
            &mut root,
            "RailCannonCoreBeam",
            &mesh_cache.cyl_8,
            &mats.lamp_glow,
        );
        let rail_rings = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("RailShockRing_{i}"),
                &mesh_cache.torus_12x6,
                &vfx_shaders.ring_cyan,
            )
        });

        // 130. IceRinkBlades: 10 glistening persistent cyan ice tiles.
        let ice_tiles = std::array::from_fn(|i| {
            let disc = make_shader_mesh(
                &mut root,
                &format!("IceRinkTile_{i}"),
                &mesh_cache.cyl_12,
                &vfx_shaders.wall_mime_shimmer,
            );
            let rim = make_shader_mesh(
                &mut root,
                &format!("IceRinkRim_{i}"),
                &mesh_cache.torus_12x6,
                &vfx_shaders.ring_cyan,
            );
            IceTileSlot {
                disc,
                rim,
                active: false,
                pos: Vector3::ZERO,
                dir: Vector3::FORWARD,
                radius_m: ABILITY_ICE_RINK_TILE_RADIUS_M,
                slide_power_mps: ABILITY_ICE_RINK_SLIDE_POWER_MPS,
                remaining_secs: 0.0,
                pulse_cd_secs: 0.0,
                spawn_order: 0,
            }
        });

        // 131. SuctionOctoPaws: glowing pinball chain-dash ring.
        let octo_ring = make_shader_mesh(
            &mut root,
            "SuctionOctoDashRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_disco_rainbow,
        );

        // 132. QuicksandSandals: swirling 6m golden sand vortex disc + twin rings.
        let quicksand_disc = make_vfx_mesh(
            &mut root,
            "QuicksandDisc",
            &mesh_cache.cyl_12,
            &mats.hay_gold,
        );
        let quicksand_outer_ring = make_shader_mesh(
            &mut root,
            "QuicksandOuterRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );
        let quicksand_inner_ring = make_shader_mesh(
            &mut root,
            "QuicksandInnerRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );

        // 133. VelcroStackSocks: purple magnetic tower base ring + 6 tether connectors.
        let velcro_base_ring = make_shader_mesh(
            &mut root,
            "VelcroStackBaseRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_purple,
        );
        let velcro_tethers = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("VelcroTether_{i}"),
                &mesh_cache.cyl_8,
                &vfx_shaders.beam_psi_magenta,
            )
        });

        // 134. MeteorCraterBoots: molten ground reticle rings + fiery comet dive cone.
        let meteor_reticle_outer = make_shader_mesh(
            &mut root,
            "MeteorReticleOuter",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_red,
        );
        let meteor_reticle_inner = make_shader_mesh(
            &mut root,
            "MeteorReticleInner",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );
        let meteor_flame_cone = make_shader_mesh(
            &mut root,
            "MeteorCometCone",
            &mesh_cache.cone_10,
            &vfx_shaders.portal_orange,
        );

        // 135. TapDanceOxfords: gold stage spotlight ring + directional shock-line bar.
        let tap_stage_ring = make_shader_mesh(
            &mut root,
            "TapDanceStageRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );
        let tap_shock_line = make_shader_mesh(
            &mut root,
            "TapDanceShockLine",
            &mesh_cache.box_unit,
            &vfx_shaders.ring_gold,
        );

        // 136. CoasterLoopSkates: towering 7m vertical neon 360-degree loop track.
        let mut coaster_root = Node3D::new_alloc();
        coaster_root.set_name("CoasterLoopTrack");
        coaster_root.set_visible(false);
        root.add_child(&coaster_root);
        let coaster_segments = std::array::from_fn(|i| {
            let mat = if i % 2 == 0 {
                &vfx_shaders.ring_cyan
            } else {
                &vfx_shaders.ring_purple
            };
            let mut seg = make_shader_mesh(
                &mut coaster_root,
                &format!("CoasterRailSeg_{i}"),
                &mesh_cache.box_unit,
                mat,
            );
            seg.set_visible(true);
            seg
        });

        // 137. CircusStiltPaws: twin telescoping red-gold circus stilts.
        let stilt_left =
            build_circus_stilt_node("CircusStiltL", &mut root, mats, mesh_cache, vfx_shaders);
        let stilt_right =
            build_circus_stilt_node("CircusStiltR", &mut root, mats, mesh_cache, vfx_shaders);

        // 138. PinballFlipperShoes: twin 3.5m glowing arcade flipper paddles.
        let flipper_left = build_arcade_flipper_node(
            "ArcadeFlipperL",
            true,
            &mut root,
            mats,
            mesh_cache,
            vfx_shaders,
        );
        let flipper_right = build_arcade_flipper_node(
            "ArcadeFlipperR",
            false,
            &mut root,
            mats,
            mesh_cache,
            vfx_shaders,
        );

        // 139. BubbleElevatorBoots: 12m shimmering water-bubble shaft + rising bubble rings.
        let elevator_shaft = make_shader_mesh(
            &mut root,
            "BubbleElevatorShaft",
            &mesh_cache.cyl_12,
            &vfx_shaders.dome_soap_iridescent,
        );
        let elevator_base_ring = make_shader_mesh(
            &mut root,
            "BubbleElevatorBaseRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );
        let elevator_top_ring = make_shader_mesh(
            &mut root,
            "BubbleElevatorTopRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );
        let elevator_rings = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("BubbleElevatorRiseRing_{i}"),
                &mesh_cache.torus_12x6,
                &vfx_shaders.dome_soap_iridescent,
            )
        });

        // 140. AnglerFishingRod: red-white bobber + taut fishing line + splash ring.
        let bobber_root = build_angler_bobber_node(&mut root, mats, mesh_cache);
        let fishing_line = make_vfx_mesh(
            &mut root,
            "AnglerFishingLine",
            &mesh_cache.cyl_8,
            &mats.drywall_white,
        );
        let bobber_ring = make_shader_mesh(
            &mut root,
            "AnglerSplashRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );

        // 141. WreckingBallCrane: 7m gantry + taut steel cable + 1.5m yellow-black wrecking ball.
        let crane_gantry = build_wrecking_gantry_node(&mut root, mats, mesh_cache);
        let crane_cable = make_vfx_mesh(
            &mut root,
            "WreckingCraneCable",
            &mesh_cache.cyl_8,
            &mats.steel_dark,
        );
        let crane_ball = build_wrecking_ball_node(&mut root, mats, mesh_cache);

        // 142. CometYoYo: neon twin-disc yo-yo + luminous magenta tether + sleeper spin ring.
        let yoyo_root = build_comet_yoyo_node(&mut root, mats, mesh_cache, vfx_shaders);
        let yoyo_tether = make_shader_mesh(
            &mut root,
            "CometYoYoTether",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_psi_magenta,
        );
        let yoyo_spin_ring = make_shader_mesh(
            &mut root,
            "CometYoYoSpinRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );

        // 143. AlpineCheeseWheel: giant 1.8m golden Swiss cheese wheel + golden trail ring.
        let cheese_root = build_cheese_wheel_node(&mut root, mats, mesh_cache);
        let cheese_dust_ring = make_shader_mesh(
            &mut root,
            "AlpineCheeseDustRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );

        // 144. BoxingGloveTrap: 3 disguised proximity crates + silver accordions + giant red gloves.
        let boxing_traps = std::array::from_fn(|i| {
            let box_root = build_boxing_trap_box_node(i, &mut root, mats, mesh_cache);
            let accordion = make_vfx_mesh(
                &mut root,
                &format!("BoxingAccordion_{i}"),
                &mesh_cache.cyl_8,
                &mats.mirror_chrome,
            );
            let glove = build_boxing_glove_node(i, &mut root, mats, mesh_cache);
            BoxingTrapSlot {
                box_root,
                accordion,
                glove,
                phase: BoxingTrapPhase::Inactive,
                pos: Vector3::ZERO,
                fwd: Vector3::FORWARD,
                right: Vector3::RIGHT,
                remaining_secs: 0.0,
                scan_cd_secs: 0.0,
                trigger_radius_m: BOXING_TRAP_TRIGGER_AHEAD_M,
                punch_reach_m: 5.0,
                haymaker_power_mps: 27.0,
                spawn_order: 0,
            }
        });

        // 145. MaestroBaton: 5 glowing golden floating musical staff lines.
        let maestro_lines = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("MaestroStaffLine_{i}"),
                &mesh_cache.box_unit,
                &vfx_shaders.ring_gold,
            )
        });

        // 146. PartyDroneRemote: hovering quad-rotor disco drone + downward spotlight cone.
        let drone_root = build_party_drone_node(&mut root, mats, mesh_cache, vfx_shaders);
        let drone_spotlight = make_shader_mesh(
            &mut root,
            "PartyDroneSpotlight",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_tuba_gold,
        );

        // 147. CartoonPaintRoller: 2 glowing 8m x 2.5m magenta bounce-paint road strips.
        let paint_strips = std::array::from_fn(|i| {
            let strip_root = build_paint_strip_node(i, &mut root, mats, mesh_cache, vfx_shaders);
            PaintStripSlot {
                root: strip_root,
                active: false,
                center: Vector3::ZERO,
                fwd: Vector3::FORWARD,
                right: Vector3::RIGHT,
                length_m: ABILITY_PAINT_STRIP_LENGTH_M,
                width_m: ABILITY_PAINT_STRIP_WIDTH_M,
                bounce_y_mps: ABILITY_PAINT_STRIP_BOUNCE_Y_MPS,
                ferret_boost_mps: ABILITY_PAINT_STRIP_FERRET_BOOST_MPS,
                remaining_secs: 0.0,
                ferret_cd_secs: 0.0,
                pulse_cd_secs: 0.0,
                spawn_order: 0,
            }
        });

        // 148. TitanSlingshot: wooden Y-fork + twin elastic bands + leather pouch.
        let slingshot_root = build_titan_slingshot_node(&mut root, mats, mesh_cache);
        let slingshot_band_l = make_vfx_mesh(
            &mut root,
            "TitanSlingshotBandL",
            &mesh_cache.cyl_8,
            &mats.cup_red,
        );
        let slingshot_band_r = make_vfx_mesh(
            &mut root,
            "TitanSlingshotBandR",
            &mesh_cache.cyl_8,
            &mats.cup_red,
        );
        let slingshot_pouch = make_vfx_mesh(
            &mut root,
            "TitanSlingshotPouch",
            &mesh_cache.box_unit,
            &mats.wood_dark,
        );

        // 149. ChaosSnowglobe: 13m glittering snowglobe dome + iridescent shell + base collar.
        let snowglobe_dome = make_shader_mesh(
            &mut root,
            "ChaosSnowglobeDome",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_zero_g_cyan,
        );
        let snowglobe_sheen = make_shader_mesh(
            &mut root,
            "ChaosSnowglobeSheen",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_soap_iridescent,
        );
        let snowglobe_base = make_vfx_mesh(
            &mut root,
            "ChaosSnowglobeBase",
            &mesh_cache.torus_12x6,
            &mats.wood_dark,
        );

        Self {
            root,
            sentries,
            paintballs,
            ramps,
            castle_root,
            castle_ring,
            castle_active: false,
            castle_pos: Vector3::ZERO,
            castle_size_m: ABILITY_BOUNCY_CASTLE_SIZE_M,
            castle_base_y_mps: ABILITY_BOUNCY_CASTLE_BASE_Y_MPS,
            castle_growth_mult: ABILITY_BOUNCY_CASTLE_GROWTH_MULT,
            castle_remaining_secs: 0.0,
            castle_ferret_bounces: 0,
            castle_ferret_cd_secs: 0.0,
            castle_squash_secs: 0.0,
            castle_scan_cd_secs: 0.0,
            castle_bounce_table: [(0, 0, 0.0); CASTLE_TRACKER_CAP],
            potato_root,
            potato_ring,
            potato_active: false,
            potato_carrier_id: None,
            potato_last_carrier_id: None,
            potato_pos: Vector3::ZERO,
            potato_fuse_remaining_secs: 0.0,
            potato_fuse_total_secs: ABILITY_HOT_POTATO_FUSE_SECS,
            potato_pass_radius_m: ABILITY_HOT_POTATO_PASS_RADIUS_M,
            potato_base_radius_m: ABILITY_HOT_POTATO_BASE_RADIUS_M,
            potato_base_power_mps: ABILITY_HOT_POTATO_BASE_POWER_MPS,
            potato_power_per_pass_mps: ABILITY_HOT_POTATO_POWER_PER_PASS_MPS,
            potato_pass_count: 0,
            potato_pass_cd_secs: 0.0,
            potato_tick_accum_secs: 0.0,
            rail_outer,
            rail_core,
            rail_rings,
            rail_vfx_timer_secs: 0.0,
            rail_vfx_duration_secs: RAIL_BEAM_FLASH_SECS,
            rail_origin: Vector3::ZERO,
            rail_dir: Vector3::FORWARD,
            rail_range_m: ABILITY_RAIL_RANGE_M,
            rail_vacuum_radius_m: ABILITY_RAIL_VACUUM_RADIUS_M,
            rail_vacuum_pull_mps: ABILITY_RAIL_VACUUM_PULL_MPS,
            rail_imploding: false,
            ice_tiles,
            ice_tile_radius_m: ABILITY_ICE_RINK_TILE_RADIUS_M,
            ice_tile_lifetime_secs: ABILITY_ICE_RINK_TILE_LIFETIME_SECS,
            ice_tile_slide_power_mps: ABILITY_ICE_RINK_SLIDE_POWER_MPS,
            ice_drop_accum_secs: 0.0,
            ice_last_drop_pos: Vector3::ZERO,
            ice_has_last_drop: false,
            octo_ring,
            octo_dir: Vector3::FORWARD,
            octo_speed_mps: ABILITY_OCTO_BASE_DASH_MPS,
            octo_base_speed_mps: ABILITY_OCTO_BASE_DASH_MPS,
            octo_ricochet_mult: ABILITY_OCTO_RICOCHET_MULT,
            octo_bounces_done: 0,
            octo_max_bounces: ABILITY_OCTO_MAX_BOUNCES,
            octo_bump_radius_m: ABILITY_OCTO_BUMP_RADIUS_M,
            octo_bump_power_mps: ABILITY_OCTO_BUMP_POWER_MPS,
            octo_bounce_cd_secs: 0.0,
            octo_afterimage_accum_secs: 0.0,
            quicksand_disc,
            quicksand_outer_ring,
            quicksand_inner_ring,
            quicksand_active: false,
            quicksand_center: Vector3::ZERO,
            quicksand_radius_m: ABILITY_QUICKSAND_RADIUS_M,
            quicksand_swirl_mps: ABILITY_QUICKSAND_SWIRL_MPS,
            quicksand_pull_mps: ABILITY_QUICKSAND_PULL_MPS,
            quicksand_burp_up_mps: ABILITY_QUICKSAND_BURP_UP_MPS,
            quicksand_vfx_accum_secs: 0.0,
            velcro_base_ring,
            velcro_tethers,
            velcro_stacked_props: [None; VELCRO_MAX_STACK],
            velcro_stacked_len: 0,
            velcro_gather_radius_m: ABILITY_VELCRO_GATHER_RADIUS_M,
            velcro_kick_power_mps: ABILITY_VELCRO_KICK_POWER_MPS,
            velcro_gather_cd_secs: 0.0,
            velcro_active: false,
            meteor_reticle_outer,
            meteor_reticle_inner,
            meteor_flame_cone,
            meteor_diving: false,
            meteor_dive_elapsed_secs: 0.0,
            meteor_dive_speed_mps: ABILITY_METEOR_DIVE_SPEED_MPS,
            meteor_crater_radius_m: ABILITY_METEOR_CRATER_RADIUS_M,
            meteor_crater_power_mps: ABILITY_METEOR_CRATER_POWER_MPS,
            meteor_trail_accum_secs: 0.0,
            tap_stage_ring,
            tap_shock_line,
            tap_beat_interval_secs: ABILITY_TAP_DANCE_BEAT_INTERVAL_SECS,
            tap_elapsed_secs: 0.0,
            tap_beats_fired: 0,
            tap_shock_range_m: ABILITY_TAP_DANCE_SHOCK_RANGE_M,
            tap_hop_power_mps: ABILITY_TAP_DANCE_HOP_POWER_MPS,
            tap_finale_radius_m: ABILITY_TAP_DANCE_FINALE_RADIUS_M,
            tap_finale_power_mps: ABILITY_TAP_DANCE_FINALE_POWER_MPS,
            tap_line_timer_secs: 0.0,
            tap_line_origin: Vector3::ZERO,
            tap_line_dir: Vector3::FORWARD,
            coaster_root,
            coaster_segments,
            coaster_track_remaining_secs: 0.0,
            coaster_riding: false,
            coaster_ride_elapsed_secs: 0.0,
            coaster_ride_duration_secs: ABILITY_COASTER_LOOP_DURATION_SECS,
            coaster_origin: Vector3::ZERO,
            coaster_fwd: Vector3::FORWARD,
            coaster_loop_radius_m: ABILITY_COASTER_LOOP_RADIUS_M,
            coaster_exit_speed_mps: ABILITY_COASTER_EXIT_SPEED_MPS,
            coaster_spark_accum_secs: 0.0,
            stilt_left,
            stilt_right,
            stilts_sweep_radius_m: ABILITY_STILTS_SWEEP_RADIUS_M,
            stilts_sweep_power_mps: ABILITY_STILTS_SWEEP_POWER_MPS,
            stilts_step_accum_secs: 0.0,
            stilts_stride_phase: 0.0,
            flipper_left,
            flipper_right,
            flippers_active: false,
            flippers_center: Vector3::ZERO,
            flippers_fwd: Vector3::FORWARD,
            flippers_right: Vector3::RIGHT,
            flippers_yaw_rad: 0.0,
            flippers_paddle_len_m: ABILITY_FLIPPERS_PADDLE_LENGTH_M,
            flippers_whip_power_mps: ABILITY_FLIPPERS_WHIP_POWER_MPS,
            flippers_up_lift_mps: ABILITY_FLIPPERS_UP_LIFT_MPS,
            flippers_remaining_secs: 0.0,
            flippers_snap_anim_secs: 0.0,
            flippers_snap_cd_secs: 0.0,
            flippers_combo: 0,
            elevator_shaft,
            elevator_base_ring,
            elevator_top_ring,
            elevator_rings,
            elevator_active: false,
            elevator_base_pos: Vector3::ZERO,
            elevator_height_m: ABILITY_BUBBLE_ELEVATOR_HEIGHT_M,
            elevator_radius_m: ABILITY_BUBBLE_ELEVATOR_RADIUS_M,
            elevator_ascent_mps: ABILITY_BUBBLE_ELEVATOR_ASCENT_MPS,
            elevator_remaining_secs: 0.0,
            elevator_bubble_accum_secs: 0.0,
            bobber_root,
            fishing_line,
            bobber_ring,
            fishing_phase: FishingPhase::Inactive,
            crane_gantry,
            crane_cable,
            crane_ball,
            wrecking_active: false,
            wrecking_pivot: Vector3::ZERO,
            wrecking_swing_axis: Vector3::RIGHT,
            wrecking_rope_len_m: 5.7,
            wrecking_ball_radius_m: ABILITY_WRECKING_BALL_DIAMETER_M * 0.5,
            wrecking_impact_power_mps: ABILITY_WRECKING_IMPACT_POWER_MPS,
            wrecking_elapsed_secs: 0.0,
            wrecking_remaining_secs: 0.0,
            wrecking_hit_cd_secs: 0.0,
            wrecking_gong_cd_secs: 0.0,
            yoyo_root,
            yoyo_tether,
            yoyo_spin_ring,
            yoyo_pos: Vector3::ZERO,
            yoyo_string_len_m: ABILITY_YOYO_STRING_LENGTH_M,
            yoyo_sweep_radius_m: ABILITY_YOYO_SWEEP_RADIUS_M,
            yoyo_sweep_power_mps: ABILITY_YOYO_SWEEP_POWER_MPS,
            yoyo_snap_pull_mps: ABILITY_YOYO_SNAP_PULL_MPS,
            yoyo_sweep_cd_secs: 0.0,
            yoyo_hooked_props: [None; YOYO_HOOK_CAP],
            yoyo_hooked_len: 0,
            yoyo_snap_vfx_secs: 0.0,
            cheese_root,
            cheese_dust_ring,
            cheese_active: false,
            cheese_pos: Vector3::ZERO,
            cheese_vel_xz: Vector3::ZERO,
            cheese_radius_m: ABILITY_CHEESE_DIAMETER_M * 0.5,
            cheese_remaining_secs: 0.0,
            cheese_chase_radius_m: ABILITY_CHEESE_CHASE_RADIUS_M,
            cheese_bump_power_mps: ABILITY_CHEESE_BUMP_POWER_MPS,
            cheese_roll_rad: 0.0,
            cheese_chase_accum_secs: 0.0,
            cheese_hit_cd_secs: 0.0,
            cheese_dust_accum_secs: 0.0,
            boxing_traps,
            maestro_lines,
            maestro_targets: [None; MAESTRO_MAX_TARGETS],
            maestro_target_len: 0,
            maestro_slam_power_mps: ABILITY_MAESTRO_SLAM_POWER_MPS,
            maestro_mote_accum_secs: 0.0,
            maestro_harp_accum_secs: 0.0,
            maestro_active: false,
            drone_root,
            drone_spotlight,
            drone_active: false,
            drone_pos: Vector3::ZERO,
            drone_orbit_radius_m: ABILITY_PARTY_DRONE_ORBIT_RADIUS_M,
            drone_dart_interval_secs: ABILITY_PARTY_DRONE_DART_INTERVAL_SECS,
            drone_dart_range_m: ABILITY_PARTY_DRONE_DART_RANGE_M,
            drone_pop_power_mps: ABILITY_PARTY_DRONE_POP_POWER_MPS,
            drone_dart_accum_secs: 0.0,
            drone_dart_target: None,
            drone_hold_secs: 0.0,
            drone_spotlight_secs: 0.0,
            paint_strips,
            slingshot_root,
            slingshot_band_l,
            slingshot_band_r,
            slingshot_pouch,
            slingshot_phase: SlingshotPhase::Inactive,
            slingshot_origin: Vector3::ZERO,
            slingshot_fwd: Vector3::FORWARD,
            slingshot_right: Vector3::RIGHT,
            slingshot_launch_speed_mps: ABILITY_SLINGSHOT_LAUNCH_SPEED_MPS,
            slingshot_launch_up_mps: ABILITY_SLINGSHOT_LAUNCH_UP_MPS,
            slingshot_smoke_accum_secs: 0.0,
            snowglobe_dome,
            snowglobe_sheen,
            snowglobe_base,
            snowglobe_active: false,
            snowglobe_center: Vector3::ZERO,
            snowglobe_radius_m: ABILITY_SNOWGLOBE_RADIUS_M,
            snowglobe_chime_pop_mps: ABILITY_SNOWGLOBE_CHIME_POP_MPS,
            snowglobe_flake_accum_secs: 0.0,
            snowglobe_shake_accum_secs: 0.0,
            vfx_time_secs: 0.0,
            next_spawn_order: 1,
            scratch_props: Vec::with_capacity(SCRATCH_CAP),
            scratch_npcs: Vec::with_capacity(SCRATCH_CAP),
            scratch_prop_poses: Vec::with_capacity(SCRATCH_CAP),
            scratch_npc_poses: Vec::with_capacity(16),
            scratch_npc_hits: Vec::with_capacity(SCRATCH_CAP),
        }
    }

    // -----------------------------------------------------------------------
    // Diagnostic getters (for `debug_pack4_gizmo_state()` & `test_wearables.gd`)
    // -----------------------------------------------------------------------

    /// Number of currently live autonomous Paintball Sentries (`0..=2`).
    pub fn sentries_live(&self) -> usize {
        self.sentries.iter().filter(|s| s.active).count()
    }

    /// Number of currently live deployable booster stunt ramps (`0..=3`).
    pub fn ramps_live(&self) -> usize {
        self.ramps.iter().filter(|r| r.active).count()
    }

    /// Number of currently live inflatable bouncy-castle pads (`0..=1`).
    pub fn bouncy_castle_live(&self) -> usize {
        usize::from(self.castle_active)
    }

    /// Returns `true` while a Hot-Potato panic bomb is ticking.
    pub fn hot_potato_active(&self) -> bool {
        self.potato_active
    }

    /// Number of currently live glistening cyan ice tiles (`0..=10`).
    pub fn ice_tiles_live(&self) -> usize {
        self.ice_tiles.iter().filter(|t| t.active).count()
    }

    /// Returns `true` while the swirling golden Quicksand vortex is active.
    pub fn quicksand_active(&self) -> bool {
        self.quicksand_active
    }

    /// Number of props currently magnetically stacked in the Velcro Jenga tower (`0..=6`).
    pub fn velcro_stacked(&self) -> usize {
        if self.velcro_active {
            self.velcro_stacked_len
        } else {
            0
        }
    }

    /// Returns `true` while the glowing 7 m neon roller-coaster loop is live or being ridden.
    pub fn coaster_loop_active(&self) -> bool {
        self.coaster_riding || self.coaster_track_remaining_secs > 0.0
    }

    /// Number of currently planted neon arcade pinball flipper paddles (`0` or `2`).
    pub fn flippers_live(&self) -> usize {
        if self.flippers_active { 2 } else { 0 }
    }

    /// Returns `true` while the 12 m glassy Bubble Elevator column is live.
    pub fn bubble_elevator_active(&self) -> bool {
        self.elevator_active
    }

    /// Returns `true` while the Angler Fishing Rod bobber is casting, hooked, or reeling.
    pub fn fishing_active(&self) -> bool {
        !matches!(self.fishing_phase, FishingPhase::Inactive)
    }

    /// Returns `true` while the 7 m Wrecking-Ball Crane gantry is swinging.
    pub fn wrecking_ball_active(&self) -> bool {
        self.wrecking_active
    }

    /// Returns `true` while the giant 1.8 m Alpine Cheese Wheel is rolling.
    pub fn cheese_wheel_active(&self) -> bool {
        self.cheese_active
    }

    /// Number of currently live proximity Boxing-Glove ambush traps (`0..=3`).
    pub fn boxing_traps_live(&self) -> usize {
        self.boxing_traps
            .iter()
            .filter(|t| !matches!(t.phase, BoxingTrapPhase::Inactive))
            .count()
    }

    /// Returns `true` while the hovering Quad-Rotor Party Drone is active.
    pub fn party_drone_active(&self) -> bool {
        self.drone_active
    }

    /// Number of currently live magenta Cartoon Bounce-Paint road strips (`0..=2`).
    pub fn paint_strips_live(&self) -> usize {
        self.paint_strips.iter().filter(|s| s.active).count()
    }

    /// Returns `true` while the 13 m Chaos Snowglobe blizzard dome is enclosing the area.
    pub fn snowglobe_active(&self) -> bool {
        self.snowglobe_active
    }

    /// Hide and park all Pack 4B world gizmos and Jolt colliders immediately (e.g. fast travel).
    pub fn reset(&mut self) {
        for sentry in &mut self.sentries {
            sentry.active = false;
            sentry.remaining_secs = 0.0;
            sentry.fire_cooldown_secs = 0.0;
            sentry.recoil_secs = 0.0;
            sentry.aim_target = None;
            sentry.aim_retarget_cd_secs = 0.0;
            hide_node(&mut sentry.root);
        }
        for ball in &mut self.paintballs {
            ball.active = false;
            ball.remaining_secs = 0.0;
            hide_mesh(&mut ball.mesh);
        }
        for ramp in &mut self.ramps {
            ramp.active = false;
            ramp.remaining_secs = 0.0;
            ramp.ferret_cd_secs = 0.0;
            ramp.pulse_cd_secs = 0.0;
            park_ramp_body(&mut ramp.body, &mut ramp.lower_shape, &mut ramp.upper_shape);
        }
        self.castle_active = false;
        self.castle_remaining_secs = 0.0;
        self.castle_ferret_bounces = 0;
        self.castle_ferret_cd_secs = 0.0;
        self.castle_squash_secs = 0.0;
        self.castle_scan_cd_secs = 0.0;
        self.castle_bounce_table = [(0, 0, 0.0); CASTLE_TRACKER_CAP];
        hide_node(&mut self.castle_root);
        hide_mesh(&mut self.castle_ring);

        self.potato_active = false;
        self.potato_carrier_id = None;
        self.potato_last_carrier_id = None;
        self.potato_fuse_remaining_secs = 0.0;
        self.potato_pass_count = 0;
        self.potato_pass_cd_secs = 0.0;
        self.potato_tick_accum_secs = 0.0;
        hide_node(&mut self.potato_root);
        hide_mesh(&mut self.potato_ring);

        self.rail_vfx_timer_secs = 0.0;
        self.rail_imploding = false;
        hide_mesh(&mut self.rail_outer);
        hide_mesh(&mut self.rail_core);
        for ring in &mut self.rail_rings {
            hide_mesh(ring);
        }

        for tile in &mut self.ice_tiles {
            tile.active = false;
            tile.remaining_secs = 0.0;
            tile.pulse_cd_secs = 0.0;
            hide_mesh(&mut tile.disc);
            hide_mesh(&mut tile.rim);
        }
        self.ice_drop_accum_secs = 0.0;
        self.ice_has_last_drop = false;

        self.octo_bounces_done = 0;
        self.octo_bounce_cd_secs = 0.0;
        self.octo_afterimage_accum_secs = 0.0;
        hide_mesh(&mut self.octo_ring);

        self.quicksand_active = false;
        self.quicksand_vfx_accum_secs = 0.0;
        hide_mesh(&mut self.quicksand_disc);
        hide_mesh(&mut self.quicksand_outer_ring);
        hide_mesh(&mut self.quicksand_inner_ring);

        self.velcro_active = false;
        self.velcro_gather_cd_secs = 0.0;
        self.velcro_stacked_props = [None; VELCRO_MAX_STACK];
        self.velcro_stacked_len = 0;
        hide_mesh(&mut self.velcro_base_ring);
        for bar in &mut self.velcro_tethers {
            hide_mesh(bar);
        }

        self.meteor_diving = false;
        self.meteor_dive_elapsed_secs = 0.0;
        self.meteor_trail_accum_secs = 0.0;
        hide_mesh(&mut self.meteor_reticle_outer);
        hide_mesh(&mut self.meteor_reticle_inner);
        hide_mesh(&mut self.meteor_flame_cone);

        self.tap_elapsed_secs = 0.0;
        self.tap_beats_fired = 0;
        self.tap_line_timer_secs = 0.0;
        hide_mesh(&mut self.tap_stage_ring);
        hide_mesh(&mut self.tap_shock_line);

        self.coaster_riding = false;
        self.coaster_track_remaining_secs = 0.0;
        self.coaster_ride_elapsed_secs = 0.0;
        self.coaster_spark_accum_secs = 0.0;
        hide_node(&mut self.coaster_root);

        self.stilts_step_accum_secs = 0.0;
        self.stilts_stride_phase = 0.0;
        hide_node(&mut self.stilt_left);
        hide_node(&mut self.stilt_right);

        self.flippers_active = false;
        self.flippers_remaining_secs = 0.0;
        self.flippers_snap_anim_secs = 0.0;
        self.flippers_snap_cd_secs = 0.0;
        self.flippers_combo = 0;
        hide_node(&mut self.flipper_left);
        hide_node(&mut self.flipper_right);

        self.elevator_active = false;
        self.elevator_remaining_secs = 0.0;
        self.elevator_bubble_accum_secs = 0.0;
        hide_mesh(&mut self.elevator_shaft);
        hide_mesh(&mut self.elevator_base_ring);
        hide_mesh(&mut self.elevator_top_ring);
        for ring in &mut self.elevator_rings {
            hide_mesh(ring);
        }

        self.fishing_phase = FishingPhase::Inactive;
        hide_node(&mut self.bobber_root);
        hide_mesh(&mut self.fishing_line);
        hide_mesh(&mut self.bobber_ring);

        self.wrecking_active = false;
        self.wrecking_remaining_secs = 0.0;
        self.wrecking_elapsed_secs = 0.0;
        self.wrecking_hit_cd_secs = 0.0;
        self.wrecking_gong_cd_secs = 0.0;
        hide_node(&mut self.crane_gantry);
        hide_mesh(&mut self.crane_cable);
        hide_node(&mut self.crane_ball);

        self.yoyo_hooked_props = [None; YOYO_HOOK_CAP];
        self.yoyo_hooked_len = 0;
        self.yoyo_sweep_cd_secs = 0.0;
        self.yoyo_snap_vfx_secs = 0.0;
        hide_node(&mut self.yoyo_root);
        hide_mesh(&mut self.yoyo_tether);
        hide_mesh(&mut self.yoyo_spin_ring);

        self.cheese_active = false;
        self.cheese_remaining_secs = 0.0;
        self.cheese_chase_accum_secs = 0.0;
        self.cheese_hit_cd_secs = 0.0;
        self.cheese_dust_accum_secs = 0.0;
        hide_node(&mut self.cheese_root);
        hide_mesh(&mut self.cheese_dust_ring);

        for trap in &mut self.boxing_traps {
            trap.phase = BoxingTrapPhase::Inactive;
            trap.remaining_secs = 0.0;
            trap.scan_cd_secs = 0.0;
            hide_node(&mut trap.box_root);
            hide_mesh(&mut trap.accordion);
            hide_node(&mut trap.glove);
        }

        self.maestro_active = false;
        self.maestro_targets = [None; MAESTRO_MAX_TARGETS];
        self.maestro_target_len = 0;
        self.maestro_mote_accum_secs = 0.0;
        self.maestro_harp_accum_secs = 0.0;
        for line in &mut self.maestro_lines {
            hide_mesh(line);
        }

        self.drone_active = false;
        self.drone_dart_target = None;
        self.drone_dart_accum_secs = 0.0;
        self.drone_hold_secs = 0.0;
        self.drone_spotlight_secs = 0.0;
        hide_node(&mut self.drone_root);
        hide_mesh(&mut self.drone_spotlight);

        for strip in &mut self.paint_strips {
            strip.active = false;
            strip.remaining_secs = 0.0;
            strip.ferret_cd_secs = 0.0;
            strip.pulse_cd_secs = 0.0;
            hide_node(&mut strip.root);
        }

        self.slingshot_phase = SlingshotPhase::Inactive;
        self.slingshot_smoke_accum_secs = 0.0;
        hide_node(&mut self.slingshot_root);
        hide_mesh(&mut self.slingshot_band_l);
        hide_mesh(&mut self.slingshot_band_r);
        hide_mesh(&mut self.slingshot_pouch);

        self.snowglobe_active = false;
        self.snowglobe_flake_accum_secs = 0.0;
        self.snowglobe_shake_accum_secs = 0.0;
        hide_mesh(&mut self.snowglobe_dome);
        hide_mesh(&mut self.snowglobe_sheen);
        hide_mesh(&mut self.snowglobe_base);
    }

    /// Free the pooled Pack 4B world gizmo container cleanly on `exit_tree` (zero orphan nodes).
    pub fn shutdown(&mut self) {
        self.reset();
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }

    fn alloc_order(&mut self) -> u64 {
        let ord = self.next_spawn_order;
        self.next_spawn_order = self.next_spawn_order.wrapping_add(1).max(1);
        ord
    }

    /// Execute immediate activation physics and pooled VFX for any of the 25 Pack 4B wearable
    /// effects (`125..150`, including early-toggle triggers). Returns `true` when handled,
    /// or `false` for non-Pack-4B variants.
    #[allow(clippy::too_many_arguments)]
    pub fn trigger(
        &mut self,
        act: &AbilityActivation,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) -> bool {
        let fpos = ferret.pos();
        let fwd = normalize_horiz_vec3(ferret.forward());
        let right = Vector3::new(-fwd.z, 0.0, fwd.x);
        let chaos_mult = ferret.gear.chaos_score_mult();

        match act.effect {
            // 125. PaintballSentryPack
            AbilityEffectKind::RainbowPaintballTurret {
                place_dist_m,
                target_range_m,
                fire_interval_secs,
                ball_speed_mps,
                splat_power_mps,
                lifetime_secs,
                ..
            } => {
                self.trigger_paintball_sentry(
                    fpos,
                    fwd,
                    place_dist_m,
                    target_range_m,
                    fire_interval_secs,
                    ball_speed_mps,
                    splat_power_mps,
                    lifetime_secs,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 126. StuntRampPack
            AbilityEffectKind::DeployableBoosterRamp {
                place_dist_m,
                ramp_length_m,
                ramp_width_m,
                boost_speed_mps,
                boost_up_mps,
                lifetime_secs,
                ..
            } => {
                self.trigger_stunt_ramp(
                    fpos,
                    fwd,
                    right,
                    place_dist_m,
                    ramp_length_m,
                    ramp_width_m,
                    boost_speed_mps,
                    boost_up_mps,
                    lifetime_secs,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 127. BouncyCastlePack
            AbilityEffectKind::CompoundingCastlePad {
                place_dist_m,
                pad_size_m,
                base_bounce_y_mps,
                bounce_growth_mult,
                lifetime_secs,
            } => {
                self.trigger_bouncy_castle(
                    fpos,
                    fwd,
                    place_dist_m,
                    pad_size_m,
                    base_bounce_y_mps,
                    bounce_growth_mult,
                    lifetime_secs,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 128. HotPotatoBombPack
            AbilityEffectKind::PassTheBombPanic {
                cast_range_m,
                fuse_secs,
                pass_radius_m,
                base_blast_radius_m,
                base_blast_power_mps,
                power_per_pass_mps,
            } => {
                self.trigger_hot_potato(
                    fpos,
                    fwd,
                    cast_range_m,
                    fuse_secs,
                    pass_radius_m,
                    base_blast_radius_m,
                    base_blast_power_mps,
                    power_per_pass_mps,
                    ferret,
                    npcs,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 129. RailCannonPack
            AbilityEffectKind::SupersonicVacuumTunnel {
                range_m,
                slug_radius_m,
                slug_power_mps,
                vacuum_radius_m,
                vacuum_pull_mps,
                ..
            } => {
                self.trigger_rail_cannon(
                    fpos,
                    fwd,
                    range_m,
                    slug_radius_m,
                    slug_power_mps,
                    vacuum_radius_m,
                    vacuum_pull_mps,
                    chaos_mult,
                    ferret,
                    props,
                    npcs,
                    chaos,
                    activities,
                    audio,
                    camera,
                    queue,
                    nearest_landmark,
                    juice,
                );
                true
            }
            // 130. IceRinkBlades
            AbilityEffectKind::FigureEightIceTrail {
                speed_mult,
                tile_radius_m,
                tile_lifetime_secs,
                spin_slide_power_mps,
                ..
            } => {
                ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
                self.ice_tile_radius_m = tile_radius_m.clamp(1.2, 4.0);
                self.ice_tile_lifetime_secs = tile_lifetime_secs.clamp(4.0, 20.0);
                self.ice_tile_slide_power_mps = spin_slide_power_mps.clamp(8.0, 30.0);
                self.ice_drop_accum_secs = 0.0;
                self.ice_has_last_drop = false;
                self.drop_ice_tile(fpos, fwd, map);
                let center = fpos + Vector3::new(0.0, 0.25, 0.0);
                ferret.spawn_burst(center, 14, Color::from_rgb(0.58, 0.94, 1.0), 6.0, 0.14);
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    20,
                    Color::from_rgb(0.56, 0.96, 1.0),
                    6.5,
                    0.15,
                    2.4,
                );
                juice.spawn_light_flash(center, Color::from_rgb(0.46, 0.92, 1.0), 4.2, 10.0, 0.28);
                audio.play(SfxKind::CryoFreeze, 0.14, -1.5);
                camera.add_shake(0.18);
                camera.add_fov_punch(5.0);
                true
            }
            // 131. SuctionOctoPaws
            AbilityEffectKind::PinballPlungerChainDash {
                base_dash_speed_mps,
                ricochet_speed_mult,
                max_bounces,
                bump_radius_m,
                bump_power_mps,
                ..
            } => {
                self.octo_dir = fwd;
                self.octo_base_speed_mps = base_dash_speed_mps.clamp(10.0, 30.0);
                self.octo_speed_mps = self.octo_base_speed_mps;
                self.octo_ricochet_mult = ricochet_speed_mult.clamp(1.05, 1.40);
                self.octo_bounces_done = 0;
                self.octo_max_bounces = max_bounces.clamp(1, ABILITY_OCTO_MAX_BOUNCES);
                self.octo_bump_radius_m = bump_radius_m.clamp(1.6, 5.5);
                self.octo_bump_power_mps = bump_power_mps.clamp(10.0, 34.0);
                self.octo_bounce_cd_secs = 0.06;
                self.octo_afterimage_accum_secs = 0.0;
                let cur = ferret.live_velocity();
                let launch = Vector3::new(
                    fwd.x * self.octo_speed_mps,
                    cur.y.max(1.8),
                    fwd.z * self.octo_speed_mps,
                );
                apply_ferret_velocity(ferret, launch, false);
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_DISCO, 0.30);
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 0.45, 0.0),
                    ParticleStyle::Spark,
                    16,
                    Color::from_rgb(0.96, 0.28, 0.62),
                    8.0,
                    0.14,
                    2.4,
                );
                audio.play(SfxKind::PlungerPop, 0.0, -1.5);
                camera.add_shake(0.22);
                camera.add_fov_punch(6.0);
                true
            }
            // 132. QuicksandSandals
            AbilityEffectKind::QuicksandVortexBurp {
                radius_m,
                swirl_speed_mps,
                pull_speed_mps,
                burp_up_mps,
                ..
            } => {
                let raw = fpos + fwd * 3.5;
                let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
                self.quicksand_active = true;
                self.quicksand_center = Vector3::new(raw.x, gy + 0.04, raw.z);
                self.quicksand_radius_m = radius_m.clamp(3.0, 10.0);
                self.quicksand_swirl_mps = swirl_speed_mps.clamp(3.0, 16.0);
                self.quicksand_pull_mps = pull_speed_mps.clamp(3.0, 16.0);
                self.quicksand_burp_up_mps = burp_up_mps.clamp(12.0, 32.0);
                self.quicksand_vfx_accum_secs = 0.0;
                self.update_quicksand_visuals(true);
                juice.spawn_impact_shockwave(
                    self.quicksand_center,
                    VFX_COLOR_SLOT_GOLD,
                    self.quicksand_radius_m,
                    0.46,
                    false,
                );
                juice.emit_burst(
                    self.quicksand_center + Vector3::new(0.0, 0.3, 0.0),
                    ParticleStyle::Smoke,
                    22,
                    Color::from_rgb(0.92, 0.74, 0.34),
                    6.8,
                    0.26,
                    1.2,
                );
                audio.play(SfxKind::MoleDig, -0.14, -1.5);
                camera.add_shake(0.24);
                camera.add_fov_punch(4.5);
                true
            }
            // 133. VelcroStackSocks (phase 1 stack)
            AbilityEffectKind::VelcroJengaStack {
                gather_radius_m,
                max_stacked,
                kick_power_mps,
                ..
            } => {
                self.trigger_velcro_stack(
                    fpos,
                    fwd,
                    right,
                    gather_radius_m,
                    max_stacked,
                    kick_power_mps,
                    ferret,
                    props,
                    audio,
                    camera,
                    juice,
                );
                true
            }
            // 133b. VelcroStackSocks (early kick)
            AbilityEffectKind::VelcroTowerKickEarly { kick_power_mps } => {
                self.velcro_kick_power_mps = kick_power_mps.clamp(12.0, 34.0);
                self.execute_velcro_tower_kick(
                    fpos,
                    fwd,
                    right,
                    chaos_mult,
                    ferret,
                    props,
                    npcs,
                    chaos,
                    activities,
                    audio,
                    camera,
                    queue,
                    nearest_landmark,
                    juice,
                );
                true
            }
            // 134. MeteorCraterBoots
            AbilityEffectKind::CometHoverDiveBomb {
                launch_y_mps,
                dive_speed_mps,
                crater_radius_m,
                crater_power_mps,
                ..
            } => {
                self.meteor_diving = false;
                self.meteor_dive_elapsed_secs = 0.0;
                self.meteor_dive_speed_mps =
                    dive_speed_mps.clamp(18.0, ABILITY_MAX_FERRET_SPEED_MPS);
                self.meteor_crater_radius_m = crater_radius_m.clamp(5.0, 15.0);
                self.meteor_crater_power_mps = crater_power_mps.clamp(14.0, 36.0);
                self.meteor_trail_accum_secs = 0.0;
                let cur = ferret.live_velocity();
                let rocket =
                    Vector3::new(cur.x * 0.72, launch_y_mps.clamp(14.0, 28.0), cur.z * 0.72);
                apply_ferret_velocity(ferret, rocket, false);
                let launch_pos = fpos + Vector3::new(0.0, 0.35, 0.0);
                ferret.spawn_burst(launch_pos, 18, Color::from_rgb(1.0, 0.44, 0.10), 7.5, 0.16);
                juice.emit_burst(
                    launch_pos,
                    ParticleStyle::Spark,
                    24,
                    Color::from_rgb(1.0, 0.46, 0.12),
                    9.5,
                    0.16,
                    2.6,
                );
                juice.emit_burst(
                    launch_pos,
                    ParticleStyle::Smoke,
                    16,
                    Color::from_rgb(0.45, 0.28, 0.18),
                    6.0,
                    0.26,
                    1.1,
                );
                juice.spawn_light_flash(
                    launch_pos,
                    Color::from_rgb(1.0, 0.42, 0.08),
                    5.5,
                    12.0,
                    0.30,
                );
                audio.play(SfxKind::FireworkWhistle, -0.10, -1.5);
                camera.add_shake(0.28);
                camera.add_fov_punch(6.0);
                true
            }
            // 135. TapDanceOxfords
            AbilityEffectKind::FourBeatTapSequencer {
                beat_interval_secs,
                shock_range_m,
                hop_power_mps,
                finale_radius_m,
                finale_power_mps,
                ..
            } => {
                self.tap_beat_interval_secs = beat_interval_secs.clamp(0.30, 1.2);
                self.tap_elapsed_secs = 0.0;
                self.tap_beats_fired = 1;
                self.tap_shock_range_m = shock_range_m.clamp(5.0, 16.0);
                self.tap_hop_power_mps = hop_power_mps.clamp(8.0, 26.0);
                self.tap_finale_radius_m = finale_radius_m.clamp(6.0, 16.0);
                self.tap_finale_power_mps = finale_power_mps.clamp(12.0, 34.0);
                self.fire_tap_dance_beat(
                    0,
                    fpos,
                    fwd,
                    right,
                    chaos_mult,
                    ferret,
                    props,
                    npcs,
                    chaos,
                    activities,
                    audio,
                    camera,
                    queue,
                    nearest_landmark,
                    juice,
                );
                true
            }
            // 136. CoasterLoopSkates
            AbilityEffectKind::CoasterLoopLaunch {
                loop_radius_m,
                track_lifetime_secs,
                loop_duration_secs,
                exit_speed_mps,
            } => {
                self.trigger_coaster_loop(
                    fpos,
                    fwd,
                    loop_radius_m,
                    track_lifetime_secs,
                    loop_duration_secs,
                    exit_speed_mps,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 137. CircusStiltPaws
            AbilityEffectKind::TelescopingCircusStilts {
                speed_mult,
                sweep_radius_m,
                sweep_power_mps,
                ..
            } => {
                ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
                self.stilts_sweep_radius_m = sweep_radius_m.clamp(2.2, 7.0);
                self.stilts_sweep_power_mps = sweep_power_mps.clamp(10.0, 30.0);
                self.stilts_step_accum_secs = 0.0;
                self.stilts_stride_phase = 0.0;
                let cur = ferret.live_velocity();
                apply_ferret_velocity(ferret, Vector3::new(cur.x, cur.y.max(6.8), cur.z), false);
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 0.4, 0.0),
                    ParticleStyle::Spark,
                    16,
                    Color::from_rgb(1.0, 0.78, 0.16),
                    7.0,
                    0.14,
                    2.2,
                );
                audio.play(SfxKind::BoingSpring, -0.18, -1.5);
                camera.add_shake(0.20);
                camera.add_fov_punch(4.5);
                true
            }
            // 138. PinballFlipperShoes
            AbilityEffectKind::TwinArcadeFlippers {
                place_dist_m,
                paddle_length_m,
                lifetime_secs,
                whip_power_mps,
                up_lift_mps,
            } => {
                self.trigger_twin_flippers(
                    fpos,
                    fwd,
                    right,
                    place_dist_m,
                    paddle_length_m,
                    lifetime_secs,
                    whip_power_mps,
                    up_lift_mps,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 139. BubbleElevatorBoots
            AbilityEffectKind::GlassyBubbleElevator {
                column_height_m,
                column_radius_m,
                lifetime_secs,
                ascent_speed_mps,
            } => {
                self.trigger_bubble_elevator(
                    fpos,
                    fwd,
                    column_height_m,
                    column_radius_m,
                    lifetime_secs,
                    ascent_speed_mps,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 140. AnglerFishingRod (cast bobber)
            AbilityEffectKind::AnglerCastBobber {
                cast_range_m,
                bobber_speed_mps,
                reel_speed_mps,
                ..
            } => {
                self.trigger_angler_cast(
                    fpos,
                    fwd,
                    cast_range_m,
                    bobber_speed_mps,
                    reel_speed_mps,
                    ferret,
                    props,
                    npcs,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 140b. AnglerFishingRod (early reel yank)
            AbilityEffectKind::AnglerReelYankEarly { reel_speed_mps } => {
                self.trigger_angler_reel_yank(
                    fpos,
                    reel_speed_mps,
                    chaos_mult,
                    ferret,
                    props,
                    npcs,
                    chaos,
                    activities,
                    audio,
                    camera,
                    queue,
                    nearest_landmark,
                    juice,
                );
                true
            }
            // 141. WreckingBallCrane
            AbilityEffectKind::PendulumWreckingCrane {
                duration_secs,
                gantry_height_m,
                ball_diameter_m,
                impact_power_mps,
                ..
            } => {
                self.trigger_wrecking_ball(
                    fpos,
                    fwd,
                    right,
                    duration_secs,
                    gantry_height_m,
                    ball_diameter_m,
                    impact_power_mps,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 142. CometYoYo
            AbilityEffectKind::CometYoYoSleeper {
                string_length_m,
                sweep_radius_m,
                sweep_power_mps,
                snap_pull_mps,
                ..
            } => {
                self.yoyo_string_len_m = string_length_m.clamp(4.0, 16.0);
                self.yoyo_sweep_radius_m = sweep_radius_m.clamp(1.4, 5.0);
                self.yoyo_sweep_power_mps = sweep_power_mps.clamp(10.0, 32.0);
                self.yoyo_snap_pull_mps = snap_pull_mps.clamp(12.0, 34.0);
                self.yoyo_pos = fpos + fwd * self.yoyo_string_len_m + Vector3::new(0.0, 0.78, 0.0);
                self.yoyo_sweep_cd_secs = 0.04;
                self.yoyo_hooked_props = [None; YOYO_HOOK_CAP];
                self.yoyo_hooked_len = 0;
                self.yoyo_snap_vfx_secs = 0.0;
                self.update_yoyo_visuals(true, fpos);
                juice.emit_burst(
                    self.yoyo_pos,
                    ParticleStyle::Spark,
                    18,
                    Color::from_rgb(0.32, 0.96, 0.88),
                    8.0,
                    0.14,
                    2.4,
                );
                audio.play(SfxKind::WindWhoosh, 0.28, -1.5);
                camera.add_shake(0.18);
                camera.add_fov_punch(4.5);
                true
            }
            // 143. AlpineCheeseWheel
            AbilityEffectKind::AlpineCheeseRollChase {
                wheel_diameter_m,
                roll_speed_mps,
                lifetime_secs,
                chase_radius_m,
                bump_power_mps,
            } => {
                self.trigger_cheese_wheel(
                    fpos,
                    fwd,
                    wheel_diameter_m,
                    roll_speed_mps,
                    lifetime_secs,
                    chase_radius_m,
                    bump_power_mps,
                    ferret,
                    npcs,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 144. BoxingGloveTrap
            AbilityEffectKind::AccordionHaymakerTrap {
                place_dist_m,
                lifetime_secs,
                trigger_radius_m,
                punch_reach_m,
                haymaker_power_mps,
                ..
            } => {
                self.trigger_boxing_trap(
                    fpos,
                    fwd,
                    right,
                    place_dist_m,
                    lifetime_secs,
                    trigger_radius_m,
                    punch_reach_m,
                    haymaker_power_mps,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 145. MaestroBaton
            AbilityEffectKind::SymphonyStaffCrescendo {
                radius_m,
                max_targets,
                slam_power_mps,
                ..
            } => {
                self.trigger_maestro_symphony(
                    fpos,
                    fwd,
                    radius_m,
                    max_targets,
                    slam_power_mps,
                    ferret,
                    props,
                    npcs,
                    audio,
                    camera,
                    juice,
                );
                true
            }
            // 146. PartyDroneRemote
            AbilityEffectKind::QuadRotorPartyDrone {
                orbit_radius_m,
                dart_interval_secs,
                dart_range_m,
                pop_power_mps,
                ..
            } => {
                self.drone_active = true;
                self.drone_orbit_radius_m = orbit_radius_m.clamp(1.4, 4.0);
                self.drone_dart_interval_secs = dart_interval_secs.clamp(0.5, 3.0);
                self.drone_dart_range_m = dart_range_m.clamp(6.0, 20.0);
                self.drone_pop_power_mps = pop_power_mps.clamp(10.0, 30.0);
                self.drone_dart_accum_secs = self.drone_dart_interval_secs * 0.65;
                self.drone_dart_target = None;
                self.drone_hold_secs = 0.0;
                self.drone_spotlight_secs = 0.0;
                let start = arr_to_vec3(compute_party_drone_orbit_pos(
                    [fpos.x, fpos.y, fpos.z],
                    self.drone_orbit_radius_m,
                    self.vfx_time_secs,
                ));
                self.drone_pos = start;
                self.update_party_drone_visuals(true);
                juice.emit_confetti(start, 20, 7.5);
                juice.spawn_light_flash(start, Color::from_rgb(0.24, 0.88, 1.0), 4.5, 10.0, 0.28);
                audio.play(SfxKind::HeliRotor, 0.35, -3.0);
                audio.play(SfxKind::DiscoGroove, 0.16, -3.5);
                camera.add_fov_punch(3.5);
                true
            }
            // 147. CartoonPaintRoller
            AbilityEffectKind::BouncePaintRoadStrip {
                place_dist_m,
                strip_length_m,
                strip_width_m,
                lifetime_secs,
                bounce_y_mps,
                ferret_boost_mps,
                ..
            } => {
                self.trigger_paint_strip(
                    fpos,
                    fwd,
                    right,
                    place_dist_m,
                    strip_length_m,
                    strip_width_m,
                    lifetime_secs,
                    bounce_y_mps,
                    ferret_boost_mps,
                    ferret,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 148. TitanSlingshot
            AbilityEffectKind::TitanPouchSkyTwang {
                place_dist_m,
                load_delay_secs,
                gather_radius_m,
                launch_speed_mps,
                launch_up_mps,
                ..
            } => {
                self.trigger_titan_slingshot(
                    fpos,
                    fwd,
                    right,
                    place_dist_m,
                    load_delay_secs,
                    gather_radius_m,
                    launch_speed_mps,
                    launch_up_mps,
                    ferret,
                    props,
                    npcs,
                    audio,
                    camera,
                    map,
                    juice,
                );
                true
            }
            // 149. ChaosSnowglobe
            AbilityEffectKind::BlizzardSnowglobeShake {
                radius_m,
                chime_pop_power_mps,
                ..
            } => {
                self.snowglobe_active = true;
                self.snowglobe_center = fpos;
                self.snowglobe_radius_m = radius_m.clamp(6.0, 18.0);
                self.snowglobe_chime_pop_mps = chime_pop_power_mps.clamp(12.0, 34.0);
                self.snowglobe_flake_accum_secs = 0.0;
                self.snowglobe_shake_accum_secs = 0.0;
                self.update_snowglobe_visuals(true);
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 1.5, 0.0),
                    ParticleStyle::FloatingGlow,
                    32,
                    Color::from_rgb(0.84, 0.96, 1.0),
                    8.5,
                    0.16,
                    2.6,
                );
                juice.spawn_light_flash(
                    fpos + Vector3::new(0.0, 1.4, 0.0),
                    Color::from_rgb(0.72, 0.94, 1.0),
                    5.8,
                    16.0,
                    0.38,
                );
                audio.play(SfxKind::SnowglobeChime, 0.0, -1.0);
                camera.add_shake(0.32);
                camera.add_fov_punch(5.5);
                true
            }
            _ => false,
        }
    }

    /// Advance all 25 Pack 4B pooled world gizmos, colliders, projectiles, and sustained fields
    /// at 60 Hz with zero heap allocations and strict `TimeFreeze` support.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt: f32,
        outcome: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let safe_dt = if dt.is_finite() {
            dt.clamp(0.0, 0.1)
        } else {
            0.0
        };
        let world_dt = safe_dt * resolve_pack4b_world_time_scale(outcome);
        self.vfx_time_secs += safe_dt;

        let fpos = ferret.pos();
        let fwd = normalize_horiz_vec3(ferret.forward());
        let right = Vector3::new(-fwd.z, 0.0, fwd.x);
        let chaos_mult = ferret.gear.chaos_score_mult();

        // 125. PaintballSentryPack turrets + rainbow paintball blobs.
        self.step_paintball_sentries(
            world_dt,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            map,
            queue,
            nearest_landmark,
            juice,
        );

        // 126. StuntRampPack 6 m curved booster stunt ramps.
        self.step_stunt_ramps(
            safe_dt,
            world_dt,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 127. BouncyCastlePack compounding 1.25x inflatable trampoline pad.
        self.step_bouncy_castle(
            safe_dt,
            world_dt,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 128. HotPotatoBombPack panic passing & rainbow supernova.
        self.step_hot_potato(
            world_dt,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 129. RailCannonPack beam flash + 0.25 s vacuum tunnel implosion.
        self.step_rail_cannon(
            safe_dt,
            outcome,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 130. IceRinkBlades glistening 10-tile ice trail.
        self.step_ice_rink(
            safe_dt,
            world_dt,
            outcome.ice_rink_carve_active,
            fpos,
            fwd,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            map,
            queue,
            nearest_landmark,
            juice,
        );

        // 131. SuctionOctoPaws 5-bounce accelerating chain-dash.
        self.step_octo_chain(
            safe_dt,
            outcome.octo_chain_active,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 132. QuicksandSandals golden vortex sink + sand-fountain burp.
        self.step_quicksand(
            safe_dt,
            world_dt,
            outcome,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 133. VelcroStackSocks 6-prop vertical Jenga tower + topple kick.
        self.step_velcro_stack(
            world_dt,
            outcome,
            fpos,
            fwd,
            right,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 134. MeteorCraterBoots steerable molten hover + flaming comet dive-bomb.
        self.step_meteor_crater(
            safe_dt,
            outcome,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            map,
            queue,
            nearest_landmark,
            juice,
        );

        // 135. TapDanceOxfords 4-beat step sequencer + jazz-hands gold burst.
        self.step_tap_dance(
            safe_dt,
            outcome,
            fpos,
            fwd,
            right,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 136. CoasterLoopSkates 7 m neon 360-degree vertical loop ride & turbo exit.
        self.step_coaster_loop(
            safe_dt,
            world_dt,
            outcome,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 137. CircusStiltPaws 2.2 m telescoping stilts + booming stride sweeps.
        self.step_circus_stilts(
            safe_dt,
            outcome,
            fpos,
            fwd,
            right,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 138. PinballFlipperShoes twin 3.5 m auto-snap arcade flippers.
        self.step_twin_flippers(
            safe_dt,
            world_dt,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 139. BubbleElevatorBoots 12 m glassy ascending water-bubble shaft.
        self.step_bubble_elevator(safe_dt, world_dt, fpos, ferret, props, npcs, juice);

        // 140. AnglerFishingRod cast bobber, hook, and whip-reel.
        self.step_angler_fishing(
            safe_dt,
            world_dt,
            outcome,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            map,
            queue,
            nearest_landmark,
            juice,
        );

        // 141. WreckingBallCrane 7 m harmonic pendulum gantry.
        self.step_wrecking_ball(
            world_dt,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 142. CometYoYo 11 m luminous sleeper sweep + snap-back drag.
        self.step_comet_yoyo(
            safe_dt,
            world_dt,
            outcome,
            fpos,
            fwd,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 143. AlpineCheeseWheel downhill Swiss wheel + Cooper's Hill NPC chase.
        self.step_cheese_wheel(
            world_dt,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            map,
            queue,
            nearest_landmark,
            juice,
        );

        // 144. BoxingGloveTrap disguised proximity traps + 5 m accordion haymakers.
        self.step_boxing_traps(
            world_dt,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 145. MaestroBaton 10-target musical-staff levitation + CRESCENDO slam.
        self.step_maestro_symphony(
            safe_dt,
            world_dt,
            outcome,
            fpos,
            fwd,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 146. PartyDroneRemote hovering quad-rotor disco drone.
        self.step_party_drone(
            safe_dt,
            world_dt,
            outcome.party_drone_active,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            queue,
            nearest_landmark,
            juice,
        );

        // 147. CartoonPaintRoller magenta bounce-paint road strips.
        self.step_paint_strips(
            safe_dt,
            world_dt,
            fpos,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );

        // 148. TitanSlingshot wooden Y-fork pouch draw + 35 m sky launch.
        self.step_titan_slingshot(
            world_dt,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            map,
            queue,
            nearest_landmark,
            juice,
        );

        // 149. ChaosSnowglobe 13 m blizzard dome + crystal chime pop.
        self.step_snowglobe(
            safe_dt,
            world_dt,
            outcome,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            queue,
            nearest_landmark,
            juice,
        );
    }

    // -----------------------------------------------------------------------
    // 125..130 Back mechanics (Paintball Sentry, Stunt Ramp, Bouncy Castle, Hot Potato, Rail Cannon)
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn trigger_paintball_sentry(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        place_dist_m: f32,
        target_range_m: f32,
        fire_interval_secs: f32,
        ball_speed_mps: f32,
        splat_power_mps: f32,
        lifetime_secs: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let idx = select_pack4b_pool_slot(&self.sentries, |s| !s.active, |s| s.spawn_order);
        let ord = self.alloc_order();
        let raw = fpos + fwd * place_dist_m.clamp(1.2, 6.0);
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let world_pos = Vector3::new(raw.x, gy, raw.z);
        let yaw = fwd.x.atan2(fwd.z);

        let slot = &mut self.sentries[idx];
        slot.active = true;
        slot.pos = world_pos;
        slot.yaw_rad = yaw;
        slot.pitch_rad = 0.0;
        slot.remaining_secs = lifetime_secs.clamp(4.0, 20.0);
        slot.fire_cooldown_secs = 0.20;
        slot.target_range_m = target_range_m.clamp(6.0, 24.0);
        slot.fire_interval_secs = fire_interval_secs.clamp(0.25, 1.5);
        slot.ball_speed_mps = ball_speed_mps.clamp(16.0, 38.0);
        slot.splat_power_mps = splat_power_mps.clamp(8.0, 28.0);
        slot.recoil_secs = 0.0;
        slot.aim_target = None;
        slot.aim_retarget_cd_secs = 0.0;
        slot.spawn_order = ord;
        if slot.root.is_instance_valid() {
            slot.root.set_global_position(world_pos);
            slot.root.set_visible(true);
        }
        if slot.turret_head.is_instance_valid() {
            slot.turret_head.set_rotation(Vector3::new(0.0, yaw, 0.0));
        }
        let burst = world_pos + Vector3::new(0.0, 0.9, 0.0);
        ferret.spawn_burst(burst, 14, Color::from_rgb(0.98, 0.36, 0.82), 6.2, 0.14);
        juice.emit_burst(
            burst,
            ParticleStyle::Splash,
            18,
            Color::from_rgb(0.98, 0.36, 0.82),
            7.4,
            0.14,
            2.2,
        );
        juice.spawn_light_flash(burst, Color::from_rgb(0.98, 0.40, 0.86), 4.0, 9.0, 0.24);
        audio.play(SfxKind::PaintballSplat, 0.18, -2.0);
        camera.add_shake(0.16);
        camera.add_fov_punch(3.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_paintball_sentries(
        &mut self,
        world_dt: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        if !self.sentries.iter().any(|s| s.active) && !self.paintballs.iter().any(|b| b.active) {
            return;
        }
        for s_idx in 0..SENTRY_POOL_CAP {
            if !self.sentries[s_idx].active {
                continue;
            }
            self.sentries[s_idx].remaining_secs =
                (self.sentries[s_idx].remaining_secs - world_dt).max(0.0);
            if self.sentries[s_idx].remaining_secs <= 0.0 {
                self.sentries[s_idx].active = false;
                self.sentries[s_idx].aim_target = None;
                hide_node(&mut self.sentries[s_idx].root);
                continue;
            }
            self.sentries[s_idx].recoil_secs =
                (self.sentries[s_idx].recoil_secs - world_dt).max(0.0);
            self.sentries[s_idx].fire_cooldown_secs =
                (self.sentries[s_idx].fire_cooldown_secs - world_dt).max(0.0);
            self.sentries[s_idx].aim_retarget_cd_secs =
                (self.sentries[s_idx].aim_retarget_cd_secs - world_dt).max(0.0);

            let sentry_pos = self.sentries[s_idx].pos;
            let muzzle_base = sentry_pos + Vector3::new(0.0, 1.05, 0.0);
            let range_m = self.sentries[s_idx].target_range_m;
            let range_sq = range_m * range_m;
            let mut target_opt = self.sentries[s_idx].aim_target.and_then(|t| {
                let p = match t {
                    TrackedTarget::Npc(nid) => {
                        npcs.npc_current_pos(nid).map(|pos| pos + Vector3::new(0.0, 0.72, 0.0))
                    }
                    TrackedTarget::Prop(rid) => props.prop_pos_by_rid_id(rid),
                }?;
                ((p - muzzle_base).length_squared() <= range_sq).then_some((t, p))
            });
            if target_opt.is_none() {
                self.sentries[s_idx].aim_target = None;
            }
            if self.sentries[s_idx].aim_retarget_cd_secs <= 0.0
                || (self.sentries[s_idx].fire_cooldown_secs <= 0.0 && target_opt.is_none())
            {
                self.sentries[s_idx].aim_retarget_cd_secs = SENTRY_RETARGET_INTERVAL_SECS;
                target_opt = find_nearest_world_target(muzzle_base, range_m, props, npcs);
                self.sentries[s_idx].aim_target = target_opt.map(|(t, _)| t);
            }

            if let Some((_, tpos)) = target_opt {
                let (goal_yaw, goal_pitch) = compute_sentry_aim_angles(
                    [muzzle_base.x, muzzle_base.y, muzzle_base.z],
                    [tpos.x, tpos.y, tpos.z],
                );
                let alpha = (1.0 - (-12.0 * world_dt).exp()).clamp(0.0, 1.0);
                self.sentries[s_idx].yaw_rad =
                    lerp_angle_rad(self.sentries[s_idx].yaw_rad, goal_yaw, alpha);
                self.sentries[s_idx].pitch_rad +=
                    (goal_pitch - self.sentries[s_idx].pitch_rad) * alpha;
            } else {
                self.sentries[s_idx].yaw_rad += world_dt * 1.45;
                self.sentries[s_idx].pitch_rad *= (1.0 - 6.0 * world_dt).clamp(0.0, 1.0);
            }

            let cur_yaw = self.sentries[s_idx].yaw_rad;
            let cur_pitch = self.sentries[s_idx].pitch_rad;
            let recoil = self.sentries[s_idx].recoil_secs / 0.14;
            if self.sentries[s_idx].turret_head.is_instance_valid() {
                self.sentries[s_idx].turret_head.set_rotation(Vector3::new(
                    cur_pitch - recoil * 0.14,
                    cur_yaw,
                    0.0,
                ));
            }

            if self.sentries[s_idx].fire_cooldown_secs <= 0.0
                && let Some((_, tpos)) = target_opt
            {
                let interval = self.sentries[s_idx].fire_interval_secs;
                let speed = self.sentries[s_idx].ball_speed_mps;
                let power = self.sentries[s_idx].splat_power_mps;
                let c_seq = self.sentries[s_idx].color_seq;
                self.sentries[s_idx].color_seq = c_seq.wrapping_add(1);
                self.sentries[s_idx].fire_cooldown_secs = interval;
                self.sentries[s_idx].recoil_secs = 0.14;

                let delta = tpos - muzzle_base;
                let dist = delta.length().max(0.1);
                let aim_dir = (delta / dist + Vector3::new(0.0, (dist * 0.012).min(0.24), 0.0))
                    .normalized_or_zero();
                let spawn_pos = muzzle_base + aim_dir * 0.85;
                let rgb = PAINTBALL_COLORS_RGB[c_seq % PAINTBALL_COLORS_RGB.len()];

                let b_idx =
                    select_pack4b_pool_slot(&self.paintballs, |b| !b.active, |b| b.spawn_order);
                let ord = self.alloc_order();
                let ball = &mut self.paintballs[b_idx];
                ball.active = true;
                ball.pos = spawn_pos;
                ball.vel = aim_dir * speed;
                ball.remaining_secs = PAINTBALL_LIFETIME_SECS;
                ball.splat_power_mps = power;
                ball.color_rgb = rgb;
                ball.spawn_order = ord;
                if ball.mesh.is_instance_valid() {
                    ball.mesh.set_global_position(spawn_pos);
                    ball.mesh.set_scale(Vector3::splat(0.32));
                    ball.mesh.set_visible(true);
                }

                let col = Color::from_rgb(rgb[0], rgb[1], rgb[2]);
                juice.emit_directional(
                    spawn_pos,
                    aim_dir,
                    0.35,
                    ParticleStyle::Splash,
                    8,
                    col,
                    9.0,
                    0.12,
                    2.2,
                );
                juice.spawn_light_flash(spawn_pos, col, 3.6, 8.0, 0.16);
                audio.play(
                    SfxKind::PaintballSplat,
                    -0.12 + ((c_seq % 5) as f32) * 0.08,
                    -3.5,
                );
            }
        }

        // Advance flying rainbow paintball blobs.
        for b_idx in 0..PAINTBALL_POOL_CAP {
            if !self.paintballs[b_idx].active {
                continue;
            }
            self.paintballs[b_idx].remaining_secs =
                (self.paintballs[b_idx].remaining_secs - world_dt).max(0.0);
            self.paintballs[b_idx].vel.y -= PAINTBALL_GRAVITY_MPS2 * world_dt;
            let start = self.paintballs[b_idx].pos;
            let next_pos = start + self.paintballs[b_idx].vel * world_dt;
            let gy = map.height(next_pos.x, next_pos.z) + 0.12;

            let npc_hit = npcs.find_npc_impact_along_segment(start, next_pos, 0.65);
            let prop_hit = props.find_prop_impact_along_segment(start, next_pos, 0.58);
            let hit_pos_opt = npc_hit
                .map(|(_, p)| p)
                .or_else(|| prop_hit.map(|(_, p)| p))
                .or_else(|| (next_pos.y <= gy).then_some(Vector3::new(next_pos.x, gy, next_pos.z)));

            if let Some(hit_pos) = hit_pos_opt {
                let power = self.paintballs[b_idx].splat_power_mps;
                let rgb = self.paintballs[b_idx].color_rgb;
                self.paintballs[b_idx].active = false;
                hide_mesh(&mut self.paintballs[b_idx].mesh);

                let p_hits = props.apply_radial_impulse_with_freeze(hit_pos, 2.8, power, queue);
                let (n_buf, n_len) =
                    self.radial_ragdoll_npcs_zero_alloc(hit_pos, 2.8, power, npcs, queue);
                let col = Color::from_rgb(rgb[0], rgb[1], rgb[2]);
                ferret.spawn_burst(hit_pos, 10, col, 6.0, 0.14);
                juice.emit_burst(hit_pos, ParticleStyle::Splash, 18, col, 7.8, 0.15, 2.3);
                juice.spawn_light_flash(hit_pos, col, 4.2, 8.5, 0.22);
                audio.play(SfxKind::PaintballSplat, 0.08, -2.5);
                report_hits(
                    p_hits,
                    &n_buf[..n_len],
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "RAINBOW PAINTBALL SPLAT!",
                );
                continue;
            }

            if self.paintballs[b_idx].remaining_secs <= 0.0 {
                self.paintballs[b_idx].active = false;
                hide_mesh(&mut self.paintballs[b_idx].mesh);
                continue;
            }
            self.paintballs[b_idx].pos = next_pos;
            if self.paintballs[b_idx].mesh.is_instance_valid() {
                self.paintballs[b_idx].mesh.set_global_position(next_pos);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_stunt_ramp(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        place_dist_m: f32,
        ramp_length_m: f32,
        ramp_width_m: f32,
        boost_speed_mps: f32,
        boost_up_mps: f32,
        lifetime_secs: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let idx = select_pack4b_pool_slot(&self.ramps, |r| !r.active, |r| r.spawn_order);
        let ord = self.alloc_order();
        let raw = fpos + fwd * place_dist_m.clamp(2.5, 7.0);
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let world_pos = Vector3::new(raw.x, gy, raw.z);
        let yaw = fwd.x.atan2(fwd.z);

        let slot = &mut self.ramps[idx];
        slot.active = true;
        slot.center = world_pos;
        slot.fwd = fwd;
        slot.right = right;
        slot.length_m = ramp_length_m.clamp(4.0, 9.0);
        slot.width_m = ramp_width_m.clamp(2.0, 4.5);
        slot.boost_speed_mps = boost_speed_mps.clamp(14.0, 32.0);
        slot.boost_up_mps = boost_up_mps.clamp(8.0, 24.0);
        slot.remaining_secs = lifetime_secs.clamp(6.0, 26.0);
        slot.ferret_cd_secs = 0.0;
        slot.pulse_cd_secs = 0.08;
        slot.spawn_order = ord;
        if slot.body.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
            slot.body
                .set_global_transform(Transform3D::new(basis, world_pos));
            slot.body.set_visible(true);
        }
        if slot.lower_shape.is_instance_valid() {
            slot.lower_shape.set_disabled(false);
        }
        if slot.upper_shape.is_instance_valid() {
            slot.upper_shape.set_disabled(false);
        }

        let burst = world_pos + Vector3::new(0.0, 0.85, 0.0);
        ferret.spawn_burst(burst, 16, Color::from_rgb(0.18, 0.92, 1.0), 6.8, 0.14);
        juice.spawn_impact_shockwave(burst, VFX_COLOR_SLOT_CYAN, 5.2, 0.42, false);
        juice.emit_burst(
            burst,
            ParticleStyle::Spark,
            20,
            Color::from_rgb(0.24, 0.94, 1.0),
            8.2,
            0.14,
            2.4,
        );
        audio.play(SfxKind::WindWhoosh, 0.16, -2.0);
        audio.play(SfxKind::BoingSpring, 0.12, -3.5);
        camera.add_shake(0.18);
        camera.add_fov_punch(4.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_stunt_ramps(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.ramps.iter().any(|r| r.active) {
            return;
        }
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for r_idx in 0..RAMP_POOL_CAP {
            if !self.ramps[r_idx].active {
                continue;
            }
            if world_dt > 0.0 {
                self.ramps[r_idx].remaining_secs =
                    (self.ramps[r_idx].remaining_secs - world_dt).max(0.0);
                if self.ramps[r_idx].remaining_secs <= 0.0 {
                    self.ramps[r_idx].active = false;
                    let ramp = &mut self.ramps[r_idx];
                    park_ramp_body(&mut ramp.body, &mut ramp.lower_shape, &mut ramp.upper_shape);
                    continue;
                }
            }
            self.ramps[r_idx].ferret_cd_secs =
                (self.ramps[r_idx].ferret_cd_secs - safe_dt).max(0.0);
            self.ramps[r_idx].pulse_cd_secs = (self.ramps[r_idx].pulse_cd_secs - world_dt).max(0.0);

            let center = self.ramps[r_idx].center;
            let rfwd = self.ramps[r_idx].fwd;
            let rright = self.ramps[r_idx].right;
            let half_len = self.ramps[r_idx].length_m * 0.52;
            let half_w = self.ramps[r_idx].width_m * 0.58;
            let boost_spd = self.ramps[r_idx].boost_speed_mps;
            let boost_up = self.ramps[r_idx].boost_up_mps;

            // Booster launch for traversing player ferret!
            if self.ramps[r_idx].ferret_cd_secs <= 0.0
                && point_in_oriented_strip(
                    [center.x, center.y, center.z],
                    [rfwd.x, rfwd.y, rfwd.z],
                    [rright.x, rright.y, rright.z],
                    half_len,
                    half_w,
                    -0.35,
                    2.65,
                    [fpos.x, fpos.y, fpos.z],
                )
            {
                let along = (fpos - center).dot(rfwd);
                if along >= -0.45 {
                    self.ramps[r_idx].ferret_cd_secs = RAMP_FERRET_COOLDOWN_SECS;
                    let vel = arr_to_vec3(compute_stunt_ramp_launch_vel(
                        [rfwd.x, rfwd.y, rfwd.z],
                        boost_spd,
                        boost_up,
                        ABILITY_MAX_FERRET_SPEED_MPS,
                    ));
                    apply_ferret_velocity(ferret, vel, false);
                    juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.30);
                    juice.emit_directional(
                        fpos + Vector3::new(0.0, 0.4, 0.0),
                        rfwd + Vector3::new(0.0, 0.5, 0.0),
                        0.45,
                        ParticleStyle::Spark,
                        18,
                        Color::from_rgb(0.18, 0.96, 1.0),
                        10.0,
                        0.15,
                        2.6,
                    );
                    juice.spawn_light_flash(
                        fpos + Vector3::new(0.0, 0.6, 0.0),
                        Color::from_rgb(0.16, 0.96, 1.0),
                        4.8,
                        10.0,
                        0.24,
                    );
                    audio.play(SfxKind::WindWhoosh, 0.24, -1.0);
                    audio.play(SfxKind::BoingSpring, 0.18, -3.0);
                    camera.add_shake(0.24);
                    camera.add_fov_punch(6.0);
                    let pts = scale_points(85, chaos_mult);
                    chaos.award_stunt("BOOSTER STUNT RAMP!", pts, Some(nearest_landmark));
                }
            }

            if world_dt <= 0.0 || self.ramps[r_idx].pulse_cd_secs > 0.0 {
                continue;
            }
            self.ramps[r_idx].pulse_cd_secs = RAMP_PULSE_INTERVAL_SECS;

            let prop_vel = arr_to_vec3(compute_stunt_ramp_launch_vel(
                [rfwd.x, rfwd.y, rfwd.z],
                boost_spd,
                boost_up,
                PROP_MAX_SPEED_MPS,
            ));
            let npc_vel = arr_to_vec3(compute_stunt_ramp_launch_vel(
                [rfwd.x, rfwd.y, rfwd.z],
                boost_spd * 0.92,
                boost_up * 0.95,
                RAGDOLL_MAX_SPEED_MPS,
            ));

            self.scratch_props.clear();
            for p in &props.props {
                if self.scratch_props.len() >= SCRATCH_CAP {
                    break;
                }
                if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                    continue;
                }
                let ppos = p.body.get_global_position();
                if point_in_oriented_strip(
                    [center.x, center.y, center.z],
                    [rfwd.x, rfwd.y, rfwd.z],
                    [rright.x, rright.y, rright.z],
                    half_len,
                    half_w,
                    -0.4,
                    2.6,
                    [ppos.x, ppos.y, ppos.z],
                ) {
                    self.scratch_props.push(p.rid_id);
                }
            }
            let mut p_hits = 0_usize;
            for i in 0..self.scratch_props.len() {
                let rid = self.scratch_props[i];
                if props.slam_prop_by_rid_id(rid, prop_vel, queue) {
                    p_hits += 1;
                }
            }

            self.scratch_npcs.clear();
            for npc in &npcs.npcs {
                if self.scratch_npcs.len() >= 16 {
                    break;
                }
                if npc.is_grabbed() || npc.pinned_by_mjolnir {
                    continue;
                }
                let npos = npc.current_pos();
                if point_in_oriented_strip(
                    [center.x, center.y, center.z],
                    [rfwd.x, rfwd.y, rfwd.z],
                    [rright.x, rright.y, rright.z],
                    half_len,
                    half_w,
                    -0.4,
                    2.6,
                    [npos.x, npos.y, npos.z],
                ) {
                    self.scratch_npcs.push(npc.id);
                }
            }
            let mut n_buf = [(None, false); 16];
            let mut n_len = 0_usize;
            for i in 0..self.scratch_npcs.len() {
                let nid = self.scratch_npcs[i];
                let already_rag = npcs.npc_is_ragdolled(nid);
                if !already_rag && new_ragdoll_budget == 0 {
                    continue;
                }
                if n_len < n_buf.len()
                    && let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, npc_vel, queue)
                {
                    if !already_rag {
                        new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                    }
                    n_buf[n_len] = hit;
                    n_len += 1;
                }
            }
            if p_hits > 0 || n_len > 0 {
                let crest = center + rfwd * (half_len * 0.7) + Vector3::new(0.0, 1.8, 0.0);
                juice.emit_burst(
                    crest,
                    ParticleStyle::Spark,
                    12,
                    Color::from_rgb(0.20, 0.96, 1.0),
                    7.8,
                    0.14,
                    2.4,
                );
                audio.play(SfxKind::WindWhoosh, 0.18, -3.5);
                report_hits(
                    p_hits,
                    &n_buf[..n_len],
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "STUNT RAMP CATAPULT!",
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_bouncy_castle(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        place_dist_m: f32,
        pad_size_m: f32,
        base_bounce_y_mps: f32,
        bounce_growth_mult: f32,
        lifetime_secs: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let raw = fpos + fwd * place_dist_m.clamp(2.0, 6.5);
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let world_pos = Vector3::new(raw.x, gy, raw.z);
        self.castle_active = true;
        self.castle_pos = world_pos;
        self.castle_size_m = pad_size_m.clamp(3.2, 7.0);
        self.castle_base_y_mps = base_bounce_y_mps.clamp(8.0, 22.0);
        self.castle_growth_mult = bounce_growth_mult.clamp(1.10, 1.45);
        self.castle_remaining_secs = lifetime_secs.clamp(6.0, 22.0);
        self.castle_ferret_bounces = 0;
        self.castle_ferret_cd_secs = 0.0;
        self.castle_squash_secs = 0.28;
        self.castle_scan_cd_secs = 0.0;
        self.castle_bounce_table = [(0, 0, 0.0); CASTLE_TRACKER_CAP];

        let scale_xz = self.castle_size_m / ABILITY_BOUNCY_CASTLE_SIZE_M;
        if self.castle_root.is_instance_valid() {
            self.castle_root.set_global_position(world_pos);
            self.castle_root
                .set_scale(Vector3::new(scale_xz, 1.0, scale_xz));
            self.castle_root.set_visible(true);
        }
        if self.castle_ring.is_instance_valid() {
            self.castle_ring
                .set_global_position(world_pos + Vector3::new(0.0, 0.25, 0.0));
            self.castle_ring.set_scale(Vector3::new(
                self.castle_size_m * 1.12,
                0.26,
                self.castle_size_m * 1.12,
            ));
            self.castle_ring.set_visible(true);
        }

        let center = world_pos + Vector3::new(0.0, 0.7, 0.0);
        ferret.spawn_burst(center, 16, Color::from_rgb(0.24, 0.68, 1.0), 6.5, 0.15);
        juice.spawn_impact_shockwave(
            center,
            VFX_COLOR_SLOT_DISCO,
            self.castle_size_m * 1.1,
            0.46,
            false,
        );
        juice.emit_confetti(center, 28, 8.2);
        juice.spawn_light_flash(center, Color::from_rgb(0.28, 0.74, 1.0), 4.6, 11.0, 0.28);
        audio.play(SfxKind::BoingSpring, -0.06, -1.5);
        camera.add_shake(0.20);
        camera.add_fov_punch(4.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_bouncy_castle(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.castle_active {
            return;
        }
        if world_dt > 0.0 {
            self.castle_remaining_secs = (self.castle_remaining_secs - world_dt).max(0.0);
            if self.castle_remaining_secs <= 0.0 {
                self.castle_active = false;
                hide_node(&mut self.castle_root);
                hide_mesh(&mut self.castle_ring);
                return;
            }
        }
        self.castle_ferret_cd_secs = (self.castle_ferret_cd_secs - safe_dt).max(0.0);
        self.castle_squash_secs = (self.castle_squash_secs - safe_dt).max(0.0);
        for entry in &mut self.castle_bounce_table {
            if entry.2 > 0.0 {
                entry.2 = (entry.2 - world_dt).max(0.0);
            }
        }

        // Squash-and-stretch bouncy castle animation + rotating rainbow aura ring.
        let scale_xz = self.castle_size_m / ABILITY_BOUNCY_CASTLE_SIZE_M;
        let squash = if self.castle_squash_secs > 0.0 {
            let phase = (1.0 - self.castle_squash_secs / 0.28) * TAU;
            1.0 - phase.sin() * 0.24
        } else {
            1.0 + (self.vfx_time_secs * 4.5).sin() * 0.04
        };
        if self.castle_root.is_instance_valid() {
            self.castle_root.set_scale(Vector3::new(
                scale_xz * (2.0 - squash).clamp(0.88, 1.18),
                squash,
                scale_xz * (2.0 - squash).clamp(0.88, 1.18),
            ));
        }
        if self.castle_ring.is_instance_valid() {
            self.castle_ring
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 2.2, 0.0));
        }

        let half = self.castle_size_m * 0.52;
        let cpos = self.castle_pos;

        // Compounding bounce for player ferret!
        if self.castle_ferret_cd_secs <= 0.0
            && (fpos.x - cpos.x).abs() <= half
            && (fpos.z - cpos.z).abs() <= half
            && fpos.y >= cpos.y - 0.4
            && fpos.y <= cpos.y + 1.25
        {
            let cur = ferret.live_velocity();
            if cur.y <= 3.0 {
                let bounce_y = compute_bouncy_castle_rebound_y(
                    self.castle_ferret_bounces,
                    self.castle_base_y_mps,
                    self.castle_growth_mult,
                )
                .min(ABILITY_MAX_FERRET_SPEED_MPS);
                self.castle_ferret_bounces = self.castle_ferret_bounces.saturating_add(1).min(8);
                self.castle_ferret_cd_secs = 0.24;
                self.castle_squash_secs = 0.28;

                apply_ferret_velocity(ferret, Vector3::new(cur.x, bounce_y, cur.z), false);
                let pitch = (self.castle_ferret_bounces as f32 * 0.09).min(0.65);
                audio.play(SfxKind::BoingSpring, pitch, -1.0);
                juice.emit_confetti(fpos + Vector3::new(0.0, 0.35, 0.0), 18, 7.6);
                juice.spawn_impact_shockwave(
                    Vector3::new(fpos.x, cpos.y + 0.35, fpos.z),
                    VFX_COLOR_SLOT_DISCO,
                    3.8,
                    0.34,
                    false,
                );
                camera.add_shake(0.16);
                camera.add_fov_punch((3.5 + self.castle_ferret_bounces as f32 * 0.65).min(8.5));
                let pts = scale_points(55 + self.castle_ferret_bounces * 20, chaos_mult);
                chaos.award_stunt("BOUNCY CASTLE COMBO!", pts, Some(nearest_landmark));
            }
        }

        if world_dt <= 0.0 {
            return;
        }
        self.castle_scan_cd_secs = (self.castle_scan_cd_secs - world_dt).max(0.0);
        if self.castle_scan_cd_secs > 0.0 {
            return;
        }
        self.castle_scan_cd_secs = CASTLE_SCAN_INTERVAL_SECS;

        // Compounding bounce for world props & NPCs landing on the 5m x 5m castle pad.
        let mut p_hits = 0_usize;
        self.scratch_props.clear();
        for p in &props.props {
            if self.scratch_props.len() >= SCRATCH_CAP {
                break;
            }
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let ppos = p.body.get_global_position();
            if (ppos.x - cpos.x).abs() <= half
                && (ppos.z - cpos.z).abs() <= half
                && ppos.y >= cpos.y - 0.35
                && ppos.y <= cpos.y + 1.45
            {
                self.scratch_props.push(p.rid_id);
            }
        }
        for i in 0..self.scratch_props.len() {
            let rid = self.scratch_props[i];
            if let Some(b_idx) = record_castle_bounce(
                &mut self.castle_bounce_table,
                rid,
                CASTLE_BOUNCE_COOLDOWN_SECS,
            ) {
                let rebound_y = compute_bouncy_castle_rebound_y(
                    b_idx,
                    self.castle_base_y_mps,
                    self.castle_growth_mult,
                );
                let ang = (rid as f32) * 1.13;
                let vel = Vector3::new(ang.cos() * 2.4, rebound_y, ang.sin() * 2.4);
                if props.slam_prop_by_rid_id(rid, vel, queue) {
                    p_hits += 1;
                    self.castle_squash_secs = 0.26;
                }
            }
        }

        self.scratch_npcs.clear();
        for npc in &npcs.npcs {
            if self.scratch_npcs.len() >= 16 {
                break;
            }
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let npos = npc.current_pos();
            if (npos.x - cpos.x).abs() <= half
                && (npos.z - cpos.z).abs() <= half
                && npos.y >= cpos.y - 0.35
                && npos.y <= cpos.y + 1.50
            {
                self.scratch_npcs.push(npc.id);
            }
        }
        let mut n_buf = [(None, false); 16];
        let mut n_len = 0_usize;
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..self.scratch_npcs.len() {
            let nid = self.scratch_npcs[i];
            let already_rag = npcs.npc_is_ragdolled(nid);
            if !already_rag && new_ragdoll_budget == 0 {
                continue;
            }
            let tracker_key = nid ^ 0xA55A_0000_0000_0000;
            if n_len < n_buf.len()
                && let Some(b_idx) = record_castle_bounce(
                    &mut self.castle_bounce_table,
                    tracker_key,
                    CASTLE_BOUNCE_COOLDOWN_SECS,
                )
            {
                let rebound_y = compute_bouncy_castle_rebound_y(
                    b_idx,
                    self.castle_base_y_mps,
                    self.castle_growth_mult,
                )
                .min(RAGDOLL_MAX_SPEED_MPS);
                let ang = (nid as f32) * 1.618;
                let vel = Vector3::new(ang.cos() * 3.0, rebound_y, ang.sin() * 3.0);
                if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, vel, queue) {
                    if !already_rag {
                        new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                    }
                    n_buf[n_len] = hit;
                    n_len += 1;
                    self.castle_squash_secs = 0.26;
                }
            }
        }

        if p_hits > 0 || n_len > 0 {
            let burst = cpos + Vector3::new(0.0, 0.8, 0.0);
            juice.emit_confetti(burst, 16, 8.0);
            audio.play(SfxKind::BoingSpring, 0.14, -2.5);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "COMPOUNDING CASTLE BOUNCE!",
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_hot_potato(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        cast_range_m: f32,
        fuse_secs: f32,
        pass_radius_m: f32,
        base_blast_radius_m: f32,
        base_blast_power_mps: f32,
        power_per_pass_mps: f32,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let range = cast_range_m.clamp(6.0, 26.0);
        let range_sq = range * range;
        let mut best_npc: Option<(u64, Vector3, f32)> = None;
        for npc in &npcs.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let pos = npc.current_pos();
            let d_sq = (pos - fpos).length_squared();
            if d_sq <= range_sq && best_npc.is_none_or(|(_, _, bd)| d_sq < bd) {
                best_npc = Some((npc.id, pos, d_sq));
            }
        }

        let (carrier_id, bomb_pos) = if let Some((id, npos, _)) = best_npc {
            (Some(id), npos + Vector3::new(0.0, 1.75, 0.0))
        } else {
            let raw = fpos + fwd * 5.0;
            let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
            (None, Vector3::new(raw.x, gy + 0.65, raw.z))
        };

        self.potato_active = true;
        self.potato_carrier_id = carrier_id;
        self.potato_last_carrier_id = None;
        self.potato_pos = bomb_pos;
        self.potato_fuse_total_secs = fuse_secs.clamp(2.0, 8.0);
        self.potato_fuse_remaining_secs = self.potato_fuse_total_secs;
        self.potato_pass_radius_m = pass_radius_m.clamp(1.6, 5.0);
        self.potato_base_radius_m = base_blast_radius_m.clamp(4.0, 11.0);
        self.potato_base_power_mps = base_blast_power_mps.clamp(12.0, 30.0);
        self.potato_power_per_pass_mps = power_per_pass_mps.clamp(1.0, 8.0);
        self.potato_pass_count = 0;
        self.potato_pass_cd_secs = 0.25;
        self.potato_tick_accum_secs = 0.0;

        self.update_hot_potato_visuals(true);
        ferret.spawn_burst(bomb_pos, 14, Color::from_rgb(1.0, 0.42, 0.12), 6.2, 0.14);
        juice.emit_burst(
            bomb_pos,
            ParticleStyle::Spark,
            18,
            Color::from_rgb(1.0, 0.56, 0.14),
            7.8,
            0.14,
            2.4,
        );
        juice.spawn_light_flash(bomb_pos, Color::from_rgb(1.0, 0.44, 0.12), 4.6, 10.0, 0.26);
        audio.play(SfxKind::HotPotatoTick, 0.0, -1.5);
        camera.add_shake(0.18);
        camera.add_fov_punch(4.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_hot_potato(
        &mut self,
        world_dt: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.potato_active || world_dt <= 0.0 {
            return;
        }
        self.potato_fuse_remaining_secs = (self.potato_fuse_remaining_secs - world_dt).max(0.0);
        self.potato_pass_cd_secs = (self.potato_pass_cd_secs - world_dt).max(0.0);
        self.potato_tick_accum_secs += world_dt;

        // Follow current carrier and steer them frantically toward the nearest neighbor!
        if let Some(cid) = self.potato_carrier_id {
            if let Some(c_idx) = npcs.npc_index_by_id(cid) {
                let cpos = npcs.npcs[c_idx].current_pos();
                self.potato_pos = cpos + Vector3::new(0.0, 1.75, 0.0);

                // Find nearest OTHER NPC to pass the bomb to.
                let mut best_neighbor: Option<(u64, Vector3, f32)> = None;
                let mut fallback_neighbor: Option<(u64, Vector3, f32)> = None;
                for other in &npcs.npcs {
                    if other.id == cid || other.is_grabbed() || other.pinned_by_mjolnir {
                        continue;
                    }
                    let opos = other.current_pos();
                    let d_sq = (opos - cpos).length_squared();
                    if d_sq > 22.0 * 22.0 {
                        continue;
                    }
                    if fallback_neighbor.is_none_or(|(_, _, bd)| d_sq < bd) {
                        fallback_neighbor = Some((other.id, opos, d_sq));
                    }
                    if Some(other.id) != self.potato_last_carrier_id
                        && best_neighbor.is_none_or(|(_, _, bd)| d_sq < bd)
                    {
                        best_neighbor = Some((other.id, opos, d_sq));
                    }
                }
                if let Some((nid, npos, d_sq)) = best_neighbor.or(fallback_neighbor) {
                    // Drive panicked carrier straight toward the neighbor so they tag-pass!
                    if npcs.npcs[c_idx].ragdoll.is_none() {
                        npcs.npcs[c_idx].red_dot_timer_secs =
                            npcs.npcs[c_idx].red_dot_timer_secs.max(0.35);
                        npcs.npcs[c_idx].red_dot_target = npos;
                        npcs.npcs[c_idx].panic_timer = 0.0;
                    }
                    if self.potato_pass_cd_secs <= 0.0
                        && d_sq <= self.potato_pass_radius_m * self.potato_pass_radius_m
                    {
                        self.potato_last_carrier_id = Some(cid);
                        self.potato_carrier_id = Some(nid);
                        self.potato_pass_count = self.potato_pass_count.saturating_add(1);
                        self.potato_pass_cd_secs = 0.45;
                        self.potato_pos = npos + Vector3::new(0.0, 1.75, 0.0);
                        let pitch = (self.potato_pass_count as f32 * 0.12).min(0.75);
                        audio.play(SfxKind::HotPotatoTick, pitch, -1.0);
                        juice.emit_burst(
                            self.potato_pos,
                            ParticleStyle::Spark,
                            16,
                            Color::from_rgb(1.0, 0.84, 0.14),
                            8.2,
                            0.14,
                            2.5,
                        );
                        juice.spawn_light_flash(
                            self.potato_pos,
                            Color::from_rgb(1.0, 0.62, 0.14),
                            4.8,
                            10.0,
                            0.22,
                        );
                        let pts = scale_points(75 + self.potato_pass_count * 25, chaos_mult);
                        chaos.award_stunt("HOT POTATO PASS!", pts, Some(nearest_landmark));
                    }
                }
            } else {
                self.potato_carrier_id = None;
            }
        }

        let tick_iv = compute_hot_potato_tick_interval_secs(
            self.potato_fuse_remaining_secs,
            self.potato_fuse_total_secs,
        );
        if self.potato_tick_accum_secs >= tick_iv {
            self.potato_tick_accum_secs = 0.0;
            let urgency = 1.0
                - (self.potato_fuse_remaining_secs / self.potato_fuse_total_secs).clamp(0.0, 1.0);
            audio.play(SfxKind::HotPotatoTick, urgency * 0.55, -2.5);
            juice.emit_burst(
                self.potato_pos + Vector3::new(0.0, 0.42, 0.0),
                ParticleStyle::Spark,
                6,
                Color::from_rgb(1.0, 0.72, 0.18),
                5.4,
                0.11,
                2.3,
            );
        }

        if self.potato_fuse_remaining_secs <= 0.0 {
            self.potato_active = false;
            self.potato_carrier_id = None;
            self.update_hot_potato_visuals(false);

            let boom_pos = self.potato_pos;
            let (blast_radius_m, blast_power_mps) = compute_hot_potato_blast_params(
                self.potato_pass_count,
                self.potato_base_radius_m,
                self.potato_base_power_mps,
                self.potato_power_per_pass_mps,
            );
            let p_hits = props.apply_radial_impulse_with_freeze(
                boom_pos,
                blast_radius_m,
                blast_power_mps,
                queue,
            );
            let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
                boom_pos,
                blast_radius_m,
                blast_power_mps,
                npcs,
                queue,
            );

            ferret.spawn_burst(boom_pos, 24, Color::from_rgb(1.0, 0.78, 0.18), 9.0, 0.18);
            juice.spawn_impact_shockwave(boom_pos, VFX_COLOR_SLOT_GOLD, 10.5, 0.60, true);
            juice.emit_confetti(boom_pos, 48, 10.8);
            juice.emit_burst(
                boom_pos,
                ParticleStyle::Spark,
                28,
                Color::from_rgb(1.0, 0.64, 0.12),
                11.5,
                0.18,
                2.8,
            );
            juice.spawn_light_flash(boom_pos, Color::from_rgb(1.0, 0.80, 0.20), 8.2, 18.5, 0.42);
            juice.trigger_hitstop(0.05);
            juice.trigger_screen_flash(0.50, [1.0, 0.82, 0.22]);
            audio.play(SfxKind::CannonBoom, 0.04, -0.5);
            audio.play(SfxKind::PinataBurst, 0.10, -1.5);
            camera.add_shake(0.54);
            camera.add_fov_punch(7.5);
            let bonus = scale_points(140 + self.potato_pass_count * 60, chaos_mult);
            chaos.award_stunt("HOT POTATO SUPERNOVA!", bonus, Some(nearest_landmark));
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "HOT POTATO SUPERNOVA!",
            );
            return;
        }
        self.update_hot_potato_visuals(true);
    }

    fn update_hot_potato_visuals(&mut self, visible: bool) {
        if !visible {
            hide_node(&mut self.potato_root);
            hide_mesh(&mut self.potato_ring);
            return;
        }
        let urgency =
            1.0 - (self.potato_fuse_remaining_secs / self.potato_fuse_total_secs).clamp(0.0, 1.0);
        let pulse_hz = 6.0 + urgency * 22.0;
        let scale = 1.0 + (self.vfx_time_secs * pulse_hz).sin().abs() * (0.16 + urgency * 0.28);
        if self.potato_root.is_instance_valid() {
            self.potato_root.set_global_position(self.potato_pos);
            self.potato_root
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 5.0, 0.0));
            self.potato_root.set_scale(Vector3::splat(scale));
            self.potato_root.set_visible(true);
        }
        if self.potato_ring.is_instance_valid() {
            let ring_d = 1.45 + urgency * 1.4 + (self.vfx_time_secs * pulse_hz).sin() * 0.25;
            self.potato_ring
                .set_global_position(self.potato_pos + Vector3::new(0.0, 0.55, 0.0));
            self.potato_ring
                .set_scale(Vector3::new(ring_d, 0.18, ring_d));
            self.potato_ring.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_rail_cannon(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        range_m: f32,
        slug_radius_m: f32,
        slug_power_mps: f32,
        vacuum_radius_m: f32,
        vacuum_pull_mps: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let origin = fpos + Vector3::new(0.0, 0.58, 0.0);
        let safe_range = range_m.clamp(12.0, 48.0);
        self.rail_origin = origin;
        self.rail_dir = fwd;
        self.rail_range_m = safe_range;
        self.rail_vacuum_radius_m = vacuum_radius_m.clamp(3.0, 12.0);
        self.rail_vacuum_pull_mps = vacuum_pull_mps.clamp(10.0, 34.0);
        self.rail_imploding = false;
        self.rail_vfx_duration_secs = RAIL_BEAM_FLASH_SECS;
        self.rail_vfx_timer_secs = RAIL_BEAM_FLASH_SECS;

        let p_hits = props.apply_beam_impulse_with_freeze(
            origin,
            fwd,
            safe_range,
            slug_radius_m.clamp(0.7, 3.0),
            slug_power_mps.clamp(14.0, 36.0),
            queue,
        );
        let (n_buf, n_len) = self.beam_ragdoll_npcs_zero_alloc(
            origin,
            fwd,
            safe_range,
            slug_radius_m.clamp(0.7, 3.0),
            slug_power_mps.clamp(14.0, 36.0),
            npcs,
            queue,
        );

        // Crisp electromagnetic recoil kickback.
        let cur = ferret.live_velocity();
        apply_ferret_velocity(
            ferret,
            Vector3::new(cur.x - fwd.x * 4.8, cur.y.max(1.2), cur.z - fwd.z * 4.8),
            false,
        );

        self.update_rail_beam_visuals(0.0);
        ferret.spawn_burst(
            origin + fwd * 1.4,
            18,
            Color::from_rgb(0.24, 0.94, 1.0),
            8.2,
            0.14,
        );
        juice.emit_directional(
            origin + fwd * 1.2,
            fwd,
            0.22,
            ParticleStyle::Spark,
            28,
            Color::from_rgb(0.45, 0.98, 1.0),
            18.0,
            0.15,
            3.0,
        );
        juice.spawn_light_flash(
            origin + fwd * 2.5,
            Color::from_rgb(0.32, 0.94, 1.0),
            7.2,
            16.0,
            0.30,
        );
        juice.trigger_screen_flash(0.38, [0.24, 0.94, 1.0]);
        audio.play(SfxKind::OrbitalIon, 0.16, -1.0);
        camera.add_shake(0.46);
        camera.add_fov_punch(8.5);
        report_hits(
            p_hits,
            &n_buf[..n_len],
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "SUPERSONIC RAIL SLUG!",
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn step_rail_cannon(
        &mut self,
        safe_dt: f32,
        outcome: &AbilityTickOutcome,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.rail_implode_just_fired {
            let origin = arr_to_vec3(outcome.rail_origin_m);
            let dir = normalize_horiz_vec3(arr_to_vec3(outcome.rail_dir));
            self.rail_origin = origin;
            self.rail_dir = dir;
            self.rail_imploding = true;
            self.rail_vfx_duration_secs = RAIL_IMPLODE_VFX_SECS;
            self.rail_vfx_timer_secs = RAIL_IMPLODE_VFX_SECS;

            let orig_arr = [origin.x, origin.y, origin.z];
            let dir_arr = [dir.x, dir.y, dir.z];

            self.scratch_prop_poses.clear();
            for p in &props.props {
                if self.scratch_prop_poses.len() >= SCRATCH_CAP {
                    break;
                }
                if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                    continue;
                }
                let ppos = p.body.get_global_position();
                if let Some(vel) = compute_rail_vacuum_pull_vel(
                    orig_arr,
                    dir_arr,
                    self.rail_range_m,
                    self.rail_vacuum_radius_m,
                    [ppos.x, ppos.y, ppos.z],
                    self.rail_vacuum_pull_mps,
                ) {
                    self.scratch_prop_poses.push((p.rid_id, arr_to_vec3(vel)));
                }
            }
            let mut p_hits = 0_usize;
            for i in 0..self.scratch_prop_poses.len() {
                let (rid, vel) = self.scratch_prop_poses[i];
                if props.slam_prop_by_rid_id(rid, vel, queue) {
                    p_hits += 1;
                }
            }

            self.scratch_npc_poses.clear();
            for npc in &npcs.npcs {
                if self.scratch_npc_poses.len() >= 16 {
                    break;
                }
                if npc.is_grabbed() || npc.pinned_by_mjolnir {
                    continue;
                }
                let npos = npc.current_pos();
                if let Some(vel) = compute_rail_vacuum_pull_vel(
                    orig_arr,
                    dir_arr,
                    self.rail_range_m,
                    self.rail_vacuum_radius_m,
                    [npos.x, npos.y, npos.z],
                    self.rail_vacuum_pull_mps,
                ) {
                    self.scratch_npc_poses.push((npc.id, arr_to_vec3(vel)));
                }
            }
            let mut n_buf = [(None, false); 16];
            let mut n_len = 0_usize;
            let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
                npcs.active_ragdoll_count(),
                npcs.is_time_frozen(),
                MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
            );
            for i in 0..self.scratch_npc_poses.len() {
                let (nid, vel) = self.scratch_npc_poses[i];
                let already_rag = npcs.npc_is_ragdolled(nid);
                if !already_rag && new_ragdoll_budget == 0 {
                    continue;
                }
                if n_len < n_buf.len()
                    && let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, vel, queue)
                {
                    if !already_rag {
                        new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                    }
                    n_buf[n_len] = hit;
                    n_len += 1;
                }
            }

            let mid = origin + dir * (self.rail_range_m * 0.35);
            ferret.spawn_burst(mid, 18, Color::from_rgb(0.42, 0.96, 1.0), 7.5, 0.16);
            juice.spawn_impact_shockwave(
                mid,
                VFX_COLOR_SLOT_CYAN,
                self.rail_vacuum_radius_m + 1.5,
                0.44,
                false,
            );
            juice.emit_burst(
                mid,
                ParticleStyle::Smoke,
                20,
                Color::from_rgb(0.68, 0.96, 1.0),
                8.4,
                0.24,
                1.4,
            );
            audio.play(SfxKind::TimeResumeBoom, 0.16, -1.5);
            camera.add_shake(0.36);
            camera.add_fov_punch(-4.0);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "VACUUM TUNNEL IMPLOSION!",
            );
        }

        if self.rail_vfx_timer_secs > 0.0 {
            self.rail_vfx_timer_secs = (self.rail_vfx_timer_secs - safe_dt).max(0.0);
            if self.rail_vfx_timer_secs <= 0.0 {
                hide_mesh(&mut self.rail_outer);
                hide_mesh(&mut self.rail_core);
                for ring in &mut self.rail_rings {
                    hide_mesh(ring);
                }
            } else {
                let p = 1.0
                    - (self.rail_vfx_timer_secs / self.rail_vfx_duration_secs.max(0.05))
                        .clamp(0.0, 1.0);
                self.update_rail_beam_visuals(p);
            }
        }
    }

    fn update_rail_beam_visuals(&mut self, progress_01: f32) {
        let fade = (1.0 - progress_01).clamp(0.08, 1.0);
        let end = self.rail_origin + self.rail_dir * self.rail_range_m;
        if !self.rail_imploding {
            update_beam_mesh(&mut self.rail_outer, self.rail_origin, end, 0.95 * fade);
            update_beam_mesh(&mut self.rail_core, self.rail_origin, end, 0.36 * fade);
        } else {
            hide_mesh(&mut self.rail_core);
            update_beam_mesh(&mut self.rail_outer, self.rail_origin, end, 0.50 * fade);
        }
        let ring_r =
            compute_rail_ring_radius_m(progress_01, self.rail_imploding, self.rail_vacuum_radius_m);
        let ring_d = ring_r * 2.0;
        for (i, ring) in self.rail_rings.iter_mut().enumerate() {
            if !ring.is_instance_valid() {
                continue;
            }
            let frac = (i as f32 + 1.0) / ((RAIL_RING_COUNT as f32) + 0.5);
            let pos = self.rail_origin + self.rail_dir * (self.rail_range_m * frac);
            let basis = basis_align_y_scaled(self.rail_dir, Vector3::new(ring_d, 0.24, ring_d));
            ring.set_global_transform(Transform3D::new(basis, pos));
            ring.set_visible(true);
        }
    }

    // -----------------------------------------------------------------------
    // 130..135 Paws part 1 (Ice-Rink, Suction Octo-Paws, Quicksand, Velcro Stack, Meteor Crater)
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn step_ice_rink(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        carve_active: bool,
        fpos: Vector3,
        fwd: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !carve_active && !self.ice_tiles.iter().any(|t| t.active) {
            self.ice_drop_accum_secs = 0.0;
            return;
        }
        if carve_active {
            self.ice_drop_accum_secs += safe_dt;
            let moved_far = !self.ice_has_last_drop
                || (fpos - self.ice_last_drop_pos).length_squared() >= ICE_TILE_MIN_SPACING_SQ_M;
            if self.ice_drop_accum_secs >= ICE_TILE_DROP_INTERVAL_SECS && moved_far {
                self.ice_drop_accum_secs = 0.0;
                self.drop_ice_tile(fpos, fwd, map);
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 0.20, 0.0),
                    ParticleStyle::FloatingGlow,
                    6,
                    Color::from_rgb(0.60, 0.96, 1.0),
                    4.2,
                    0.12,
                    2.2,
                );
            }
        } else {
            self.ice_drop_accum_secs = 0.0;
        }

        if world_dt <= 0.0 {
            return;
        }
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..ICE_TILE_POOL_CAP {
            if !self.ice_tiles[i].active {
                continue;
            }
            self.ice_tiles[i].remaining_secs =
                (self.ice_tiles[i].remaining_secs - world_dt).max(0.0);
            if self.ice_tiles[i].remaining_secs <= 0.0 {
                self.ice_tiles[i].active = false;
                hide_mesh(&mut self.ice_tiles[i].disc);
                hide_mesh(&mut self.ice_tiles[i].rim);
                continue;
            }
            self.ice_tiles[i].pulse_cd_secs = (self.ice_tiles[i].pulse_cd_secs - world_dt).max(0.0);
            if self.ice_tiles[i].pulse_cd_secs > 0.0 {
                continue;
            }
            self.ice_tiles[i].pulse_cd_secs = ICE_TILE_PULSE_INTERVAL_SECS;

            let pos = self.ice_tiles[i].pos;
            let dir = self.ice_tiles[i].dir;
            let radius = self.ice_tiles[i].radius_m;
            let power = self.ice_tiles[i].slide_power_mps;

            let p_hits = props.apply_slick_lane_props(pos, radius, dir, power * 0.55, 3.2);
            let r_sq = radius * radius;
            self.scratch_npcs.clear();
            for npc in &mut npcs.npcs {
                if self.scratch_npcs.len() >= 12 {
                    break;
                }
                if npc.is_grabbed() || npc.pinned_by_mjolnir {
                    continue;
                }
                let npos = npc.current_pos();
                if (npos - pos).length_squared() <= r_sq {
                    npc.cryo_timer_secs = npc.cryo_timer_secs.max(3.2);
                    self.scratch_npcs.push(npc.id);
                }
            }
            let mut n_buf = [(None, false); 12];
            let mut n_len = 0_usize;
            let spin_tangent = Vector3::new(-dir.z, 0.0, dir.x);
            for k in 0..self.scratch_npcs.len() {
                let nid = self.scratch_npcs[k];
                let already_rag = npcs.npc_is_ragdolled(nid);
                if !already_rag && new_ragdoll_budget == 0 {
                    continue;
                }
                let slide_vel = (dir * 0.72 + spin_tangent * 0.45 + Vector3::new(0.0, 0.25, 0.0))
                    .normalized_or_zero()
                    * (power * 0.85);
                if n_len < n_buf.len()
                    && let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, slide_vel, queue)
                {
                    if !already_rag {
                        new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                    }
                    n_buf[n_len] = hit;
                    n_len += 1;
                }
            }

            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            if n_len > 0 {
                ferret.spawn_burst(
                    pos + Vector3::new(0.0, 0.25, 0.0),
                    6,
                    Color::from_rgb(0.56, 0.94, 1.0),
                    5.0,
                    0.12,
                );
                juice.emit_burst(
                    pos + Vector3::new(0.0, 0.25, 0.0),
                    ParticleStyle::FloatingGlow,
                    10,
                    Color::from_rgb(0.56, 0.96, 1.0),
                    5.6,
                    0.13,
                    2.2,
                );
                audio.play(SfxKind::SlipWhistle, 0.16, -4.0);
                report_hits(
                    0,
                    &n_buf[..n_len],
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "FIGURE-8 ICE SPIN!",
                );
            }
        }
    }

    fn drop_ice_tile(&mut self, fpos: Vector3, fwd: Vector3, map: &IslandMap) {
        let idx = select_pack4b_pool_slot(&self.ice_tiles, |t| !t.active, |t| t.spawn_order);
        let ord = self.alloc_order();
        let gy = compute_gizmo_ground_y(fpos.y, map.height(fpos.x, fpos.z));
        let world_pos = Vector3::new(fpos.x, gy + 0.04, fpos.z);
        let diam = self.ice_tile_radius_m * 1.95;

        let slot = &mut self.ice_tiles[idx];
        slot.active = true;
        slot.pos = world_pos;
        slot.dir = fwd;
        slot.radius_m = self.ice_tile_radius_m;
        slot.slide_power_mps = self.ice_tile_slide_power_mps;
        slot.remaining_secs = self.ice_tile_lifetime_secs;
        slot.pulse_cd_secs = 0.08;
        slot.spawn_order = ord;

        if slot.disc.is_instance_valid() {
            slot.disc.set_global_position(world_pos);
            slot.disc.set_scale(Vector3::new(diam, 0.07, diam));
            slot.disc.set_visible(true);
        }
        if slot.rim.is_instance_valid() {
            slot.rim
                .set_global_position(world_pos + Vector3::new(0.0, 0.06, 0.0));
            slot.rim
                .set_scale(Vector3::new(diam * 1.02, 0.10, diam * 1.02));
            slot.rim.set_visible(true);
        }
        self.ice_last_drop_pos = world_pos;
        self.ice_has_last_drop = true;
    }

    #[allow(clippy::too_many_arguments)]
    fn step_octo_chain(
        &mut self,
        safe_dt: f32,
        active: bool,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !active {
            hide_mesh(&mut self.octo_ring);
            return;
        }
        self.octo_bounce_cd_secs = (self.octo_bounce_cd_secs - safe_dt).max(0.0);
        self.octo_afterimage_accum_secs += safe_dt;

        if self.octo_ring.is_instance_valid() {
            let pulse = 1.6 + (self.vfx_time_secs * 18.0).sin() * 0.18;
            self.octo_ring
                .set_global_position(fpos + Vector3::new(0.0, 0.45, 0.0));
            self.octo_ring
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 11.0, 0.0));
            self.octo_ring.set_scale(Vector3::new(pulse, 0.24, pulse));
            self.octo_ring.set_visible(true);
        }

        let cur = ferret.live_velocity();
        let dash_vel = Vector3::new(
            self.octo_dir.x * self.octo_speed_mps,
            cur.y.clamp(-14.0, 12.0),
            self.octo_dir.z * self.octo_speed_mps,
        );
        apply_ferret_velocity(ferret, dash_vel, false);

        if self.octo_afterimage_accum_secs >= OCTO_AFTERIMAGE_INTERVAL_SECS {
            self.octo_afterimage_accum_secs = 0.0;
            let yaw = self.octo_dir.x.atan2(self.octo_dir.z);
            juice.spawn_speed_afterimage(fpos, yaw, VFX_COLOR_SLOT_DISCO, 0.24);
        }

        if self.octo_bounce_cd_secs > 0.0 || self.octo_bounces_done >= self.octo_max_bounces {
            return;
        }

        let check_pos = fpos + self.octo_dir * 0.75 + Vector3::new(0.0, 0.45, 0.0);
        let hit_prop = props.find_nearest_prop(check_pos, self.octo_bump_radius_m);
        let hit_npc = npcs.find_nearest_biteable_npc(check_pos, self.octo_bump_radius_m);
        let hit_wall =
            !ferret.is_ragdolled() && ferret.body.is_instance_valid() && ferret.body.is_on_wall();
        if hit_prop.is_none() && hit_npc.is_none() && !hit_wall {
            return;
        }

        self.octo_bounces_done += 1;
        self.octo_bounce_cd_secs = OCTO_BOUNCE_COOLDOWN_SECS;
        self.octo_speed_mps = compute_octo_chain_speed_mps(
            self.octo_base_speed_mps,
            self.octo_ricochet_mult,
            self.octo_bounces_done,
        );

        let p_hits = props.apply_radial_impulse_with_freeze(
            check_pos,
            self.octo_bump_radius_m + 0.8,
            self.octo_bump_power_mps,
            queue,
        );
        let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
            check_pos,
            self.octo_bump_radius_m + 0.8,
            self.octo_bump_power_mps,
            npcs,
            queue,
        );

        // Aim toward next nearby target outside immediate blast, else reflect off wall or turn sharply!
        let next_dir =
            if let Some((_, next_pos)) = find_next_ricochet_target(fpos, 3.2, 16.0, props, npcs) {
                normalize_horiz_vec3(next_pos - fpos)
            } else if hit_wall && ferret.body.is_instance_valid() {
                let wn = normalize_horiz_vec3(ferret.body.get_wall_normal());
                let d = self.octo_dir;
                normalize_horiz_vec3(d - wn * (2.0 * d.dot(wn)))
            } else {
                let angle = 2.05_f32;
                let (s, c) = angle.sin_cos();
                normalize_horiz_vec3(Vector3::new(
                    self.octo_dir.x * c - self.octo_dir.z * s,
                    0.0,
                    self.octo_dir.x * s + self.octo_dir.z * c,
                ))
            };
        self.octo_dir = next_dir;
        ferret.yaw = next_dir.x.atan2(next_dir.z);
        apply_ferret_velocity(
            ferret,
            Vector3::new(
                next_dir.x * self.octo_speed_mps,
                cur.y.max(3.2),
                next_dir.z * self.octo_speed_mps,
            ),
            false,
        );

        let pitch = (self.octo_bounces_done as f32) * 0.12;
        audio.play(SfxKind::PlungerPop, pitch, -1.0);
        audio.play(SfxKind::PinballDing, pitch * 0.9, -2.5);
        juice.spawn_impact_shockwave(check_pos, VFX_COLOR_SLOT_DISCO, 3.8, 0.34, false);
        juice.emit_burst(
            check_pos,
            ParticleStyle::Spark,
            18,
            Color::from_rgb(0.98, 0.28, 0.64),
            9.2,
            0.14,
            2.6,
        );
        juice.spawn_light_flash(check_pos, Color::from_rgb(0.98, 0.32, 0.68), 4.6, 9.5, 0.22);
        camera.add_shake(0.22);
        camera.add_fov_punch((2.8 + self.octo_bounces_done as f32 * 1.1).min(8.5));
        report_hits(
            p_hits,
            &n_buf[..n_len],
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "OCTO-PAW RICOCHET CHAIN!",
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn step_quicksand(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.quicksand_just_burped {
            self.quicksand_active = false;
            self.update_quicksand_visuals(false);
            let center = self.quicksand_center;
            let rad = self.quicksand_radius_m + 1.4;
            let burp_up = self.quicksand_burp_up_mps;

            self.scratch_prop_poses.clear();
            let r_sq = rad * rad;
            for p in &props.props {
                if self.scratch_prop_poses.len() >= SCRATCH_CAP {
                    break;
                }
                if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                    continue;
                }
                let ppos = p.body.get_global_position();
                if (ppos - center).length_squared() <= r_sq {
                    self.scratch_prop_poses.push((p.rid_id, ppos));
                }
            }
            let mut p_hits = 0_usize;
            for i in 0..self.scratch_prop_poses.len() {
                let (rid, ppos) = self.scratch_prop_poses[i];
                let out = normalize_horiz_vec3(ppos - center);
                let launch = Vector3::new(out.x * 6.5, burp_up, out.z * 6.5);
                if props.slam_prop_by_rid_id(rid, launch, queue) {
                    p_hits += 1;
                }
            }

            self.scratch_npc_poses.clear();
            for npc in &npcs.npcs {
                if self.scratch_npc_poses.len() >= 16 {
                    break;
                }
                if npc.is_grabbed() || npc.pinned_by_mjolnir {
                    continue;
                }
                let npos = npc.current_pos();
                if (npos - center).length_squared() <= r_sq {
                    self.scratch_npc_poses.push((npc.id, npos));
                }
            }
            let mut n_buf = [(None, false); 16];
            let mut n_len = 0_usize;
            let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
                npcs.active_ragdoll_count(),
                npcs.is_time_frozen(),
                MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
            );
            for i in 0..self.scratch_npc_poses.len() {
                let (nid, npos) = self.scratch_npc_poses[i];
                let already_rag = npcs.npc_is_ragdolled(nid);
                if !already_rag && new_ragdoll_budget == 0 {
                    continue;
                }
                if n_len < n_buf.len() {
                    let out = normalize_horiz_vec3(npos - center);
                    let launch = Vector3::new(out.x * 7.5, burp_up, out.z * 7.5);
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, launch, queue) {
                        if !already_rag {
                            new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                        }
                        n_buf[n_len] = hit;
                        n_len += 1;
                    }
                }
            }

            ferret.spawn_burst(
                center + Vector3::new(0.0, 0.8, 0.0),
                22,
                Color::from_rgb(0.94, 0.78, 0.36),
                9.2,
                0.18,
            );
            juice.spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, rad + 1.5, 0.56, true);
            juice.emit_burst(
                center + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Smoke,
                34,
                Color::from_rgb(0.92, 0.76, 0.36),
                10.5,
                0.32,
                1.3,
            );
            juice.emit_burst(
                center + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Spark,
                20,
                Color::from_rgb(1.0, 0.86, 0.24),
                9.0,
                0.15,
                2.2,
            );
            juice.spawn_light_flash(
                center + Vector3::new(0.0, 1.0, 0.0),
                Color::from_rgb(1.0, 0.80, 0.28),
                6.2,
                14.5,
                0.36,
            );
            audio.play(SfxKind::VolcanoMortar, 0.10, -1.5);
            audio.play(SfxKind::WhoopeeFart, -0.08, -2.5);
            camera.add_shake(0.42);
            camera.add_fov_punch(6.5);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "QUICKSAND FOUNTAIN BURP!",
            );
            return;
        }

        if !outcome.quicksand_active {
            if self.quicksand_active {
                self.quicksand_active = false;
                self.update_quicksand_visuals(false);
            }
            return;
        }
        self.quicksand_active = true;
        self.update_quicksand_visuals(true);

        self.quicksand_vfx_accum_secs += safe_dt;
        if self.quicksand_vfx_accum_secs >= QUICKSAND_VFX_INTERVAL_SECS {
            self.quicksand_vfx_accum_secs = 0.0;
            let ang = self.vfx_time_secs * 5.0;
            let r = self.quicksand_radius_m * 0.55;
            let p = self.quicksand_center + Vector3::new(ang.cos() * r, 0.25, ang.sin() * r);
            juice.emit_burst(
                p,
                ParticleStyle::Smoke,
                5,
                Color::from_rgb(0.92, 0.74, 0.34),
                4.2,
                0.22,
                1.1,
            );
        }

        if world_dt <= 0.0 {
            return;
        }
        let c = self.quicksand_center;
        let c_arr = [c.x, c.y, c.z];
        let blend = (1.0 - (-7.0 * world_dt).exp()).clamp(0.0, 1.0);
        for p in &mut props.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let ppos = p.body.get_global_position();
            if let Some(desired) = compute_quicksand_vortex_vel(
                c_arr,
                [ppos.x, ppos.y, ppos.z],
                self.quicksand_radius_m,
                self.quicksand_pull_mps,
                self.quicksand_swirl_mps,
            ) {
                let cur = p.body.get_linear_velocity();
                if !cur.is_finite() || !desired.iter().all(|c| c.is_finite()) {
                    continue;
                }
                let blended = cur.lerp(arr_to_vec3(desired), blend);
                let next = arr_to_vec3(clamp_vec3_len(
                    [blended.x, blended.y, blended.z],
                    PROP_MAX_SPEED_MPS,
                ));
                if next.is_finite() {
                    p.body.set_sleeping(false);
                    p.body.set_linear_velocity(next);
                }
            }
        }

        self.scratch_npc_poses.clear();
        let r_sq = self.quicksand_radius_m * self.quicksand_radius_m;
        for npc in &npcs.npcs {
            if self.scratch_npc_poses.len() >= 16 {
                break;
            }
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let npos = npc.current_pos();
            let dx = npos.x - c.x;
            let dz = npos.z - c.z;
            if dx * dx + dz * dz <= r_sq && (npos.y - c.y).abs() <= 4.5 {
                self.scratch_npc_poses.push((npc.id, npos));
            }
        }
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..self.scratch_npc_poses.len() {
            let (nid, npos) = self.scratch_npc_poses[i];
            let already_rag = npcs.npc_is_ragdolled(nid);
            if !already_rag && new_ragdoll_budget == 0 {
                continue;
            }
            if let Some(vel) = compute_quicksand_vortex_vel(
                c_arr,
                [npos.x, npos.y, npos.z],
                self.quicksand_radius_m,
                self.quicksand_pull_mps,
                self.quicksand_swirl_mps,
            ) {
                let sink_target = npos + arr_to_vec3(vel) * 0.25;
                if npcs.hover_npc_by_id(nid, sink_target, 7.5) && !already_rag {
                    new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                }
            }
        }
    }

    fn update_quicksand_visuals(&mut self, visible: bool) {
        if !visible {
            hide_mesh(&mut self.quicksand_disc);
            hide_mesh(&mut self.quicksand_outer_ring);
            hide_mesh(&mut self.quicksand_inner_ring);
            return;
        }
        let diam = self.quicksand_radius_m * 2.0;
        let spin = self.vfx_time_secs * 2.6;
        if self.quicksand_disc.is_instance_valid() {
            self.quicksand_disc
                .set_global_position(self.quicksand_center);
            self.quicksand_disc
                .set_rotation(Vector3::new(0.0, spin, 0.0));
            self.quicksand_disc
                .set_scale(Vector3::new(diam, 0.10, diam));
            self.quicksand_disc.set_visible(true);
        }
        if self.quicksand_outer_ring.is_instance_valid() {
            self.quicksand_outer_ring
                .set_global_position(self.quicksand_center + Vector3::new(0.0, 0.12, 0.0));
            self.quicksand_outer_ring
                .set_rotation(Vector3::new(0.0, -spin * 1.4, 0.0));
            self.quicksand_outer_ring
                .set_scale(Vector3::new(diam * 1.02, 0.22, diam * 1.02));
            self.quicksand_outer_ring.set_visible(true);
        }
        if self.quicksand_inner_ring.is_instance_valid() {
            let inner = diam * (0.48 + (self.vfx_time_secs * 5.0).sin() * 0.08);
            self.quicksand_inner_ring
                .set_global_position(self.quicksand_center + Vector3::new(0.0, 0.18, 0.0));
            self.quicksand_inner_ring
                .set_rotation(Vector3::new(0.0, spin * 2.4, 0.0));
            self.quicksand_inner_ring
                .set_scale(Vector3::new(inner, 0.24, inner));
            self.quicksand_inner_ring.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_velcro_stack(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        gather_radius_m: f32,
        max_stacked: usize,
        kick_power_mps: f32,
        ferret: &mut FerretAgent,
        props: &PropWorld,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        juice: &mut WorldVfxJuice,
    ) {
        self.velcro_active = true;
        self.velcro_gather_radius_m = gather_radius_m.clamp(4.0, 14.0);
        self.velcro_kick_power_mps = kick_power_mps.clamp(12.0, 34.0);
        self.velcro_gather_cd_secs = 0.0;
        self.velcro_stacked_props = [None; VELCRO_MAX_STACK];
        self.velcro_stacked_len = 0;

        let cap = max_stacked.clamp(1, VELCRO_MAX_STACK);
        self.gather_velcro_props(fpos, cap, props);

        let base = fpos + right * 1.45 + fwd * 0.95;
        ferret.spawn_burst(
            base + Vector3::new(0.0, 0.8, 0.0),
            14,
            Color::from_rgb(0.70, 0.34, 0.98),
            6.2,
            0.14,
        );
        juice.emit_burst(
            base + Vector3::new(0.0, 0.8, 0.0),
            ParticleStyle::FloatingGlow,
            18,
            Color::from_rgb(0.72, 0.36, 1.0),
            6.6,
            0.14,
            2.3,
        );
        audio.play(SfxKind::MagnetHum, 0.18, -1.5);
        camera.add_shake(0.18);
        camera.add_fov_punch(3.5);
    }

    fn gather_velcro_props(&mut self, center: Vector3, cap: usize, props: &PropWorld) {
        let needed = cap.min(VELCRO_MAX_STACK).saturating_sub(self.velcro_stacked_len);
        if needed == 0 {
            return;
        }
        let r_sq = self.velcro_gather_radius_m * self.velcro_gather_radius_m;
        // Single-pass top-K nearest collector (zero heap allocations, eliminates up to 6× scans).
        let mut best: [(f32, Option<u64>); VELCRO_MAX_STACK] = [(f32::INFINITY, None); VELCRO_MAX_STACK];
        for p in &props.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            if self.velcro_stacked_props[..self.velcro_stacked_len].contains(&Some(p.rid_id)) {
                continue;
            }
            let d_sq = (p.body.get_global_position() - center).length_squared();
            if d_sq > r_sq || d_sq >= best[needed - 1].0 {
                continue;
            }
            let mut pos = needed - 1;
            while pos > 0 && d_sq < best[pos - 1].0 {
                best[pos] = best[pos - 1];
                pos -= 1;
            }
            best[pos] = (d_sq, Some(p.rid_id));
        }
        for &(_, rid_opt) in best.iter().take(needed) {
            if let Some(rid) = rid_opt
                && self.velcro_stacked_len < VELCRO_MAX_STACK
            {
                self.velcro_stacked_props[self.velcro_stacked_len] = Some(rid);
                self.velcro_stacked_len += 1;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_velcro_stack(
        &mut self,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.velcro_tower_just_kicked && self.velcro_active {
            self.execute_velcro_tower_kick(
                fpos,
                fwd,
                right,
                chaos_mult,
                ferret,
                props,
                npcs,
                chaos,
                activities,
                audio,
                camera,
                queue,
                nearest_landmark,
                juice,
            );
            return;
        }
        if !outcome.velcro_tower_active || !self.velcro_active {
            if !outcome.velcro_tower_active && self.velcro_active {
                self.velcro_active = false;
                self.velcro_stacked_len = 0;
                hide_mesh(&mut self.velcro_base_ring);
                for bar in &mut self.velcro_tethers {
                    hide_mesh(bar);
                }
            }
            return;
        }

        if self.velcro_stacked_len < VELCRO_MAX_STACK {
            self.velcro_gather_cd_secs = (self.velcro_gather_cd_secs - world_dt).max(0.0);
            if self.velcro_gather_cd_secs <= 0.0 {
                self.velcro_gather_cd_secs = VELCRO_REGATHER_INTERVAL_SECS;
                self.gather_velcro_props(fpos, VELCRO_MAX_STACK, props);
            }
        }

        let base = fpos + right * 1.45 + fwd * 0.95;
        if self.velcro_base_ring.is_instance_valid() {
            self.velcro_base_ring
                .set_global_position(base + Vector3::new(0.0, 0.12, 0.0));
            self.velcro_base_ring
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 4.0, 0.0));
            self.velcro_base_ring
                .set_scale(Vector3::new(1.85, 0.18, 1.85));
            self.velcro_base_ring.set_visible(true);
        }

        let mut prev_pos = base + Vector3::new(0.0, 0.15, 0.0);
        for story in 0..VELCRO_MAX_STACK {
            if story >= self.velcro_stacked_len {
                hide_mesh(&mut self.velcro_tethers[story]);
                continue;
            }
            let Some(rid) = self.velcro_stacked_props[story] else {
                hide_mesh(&mut self.velcro_tethers[story]);
                continue;
            };
            let slot_pos = arr_to_vec3(compute_velcro_stack_slot(
                [base.x, base.y, base.z],
                story,
                self.vfx_time_secs,
            ));
            if world_dt > 0.0 {
                let _held = props.hover_prop_by_rid_id(rid, slot_pos, VELCRO_PULL_GAIN);
            }
            let link_end = props.prop_pos_by_rid_id(rid).unwrap_or(slot_pos);
            update_beam_mesh(&mut self.velcro_tethers[story], prev_pos, link_end, 0.10);
            prev_pos = link_end;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_velcro_tower_kick(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let base = fpos + right * 1.45 + fwd * 0.95;
        let power = self.velcro_kick_power_mps;
        let mut p_hits = 0_usize;

        for story in 0..self.velcro_stacked_len {
            if let Some(rid) = self.velcro_stacked_props[story] {
                let story_f = story as f32;
                // Bottom prop takes direct boot kick; upper stories cascade forward in a dramatic arc!
                let fwd_scale = 1.0 - story_f * 0.07;
                let lift_y = 4.5 + story_f * 2.2;
                let lat = ((story % 2) as f32 * 2.0 - 1.0) * (story_f * 0.85);
                let vel = fwd * (power * fwd_scale) + right * lat + Vector3::new(0.0, lift_y, 0.0);
                if props.slam_prop_by_rid_id(rid, vel, queue) {
                    p_hits += 1;
                }
            }
        }
        // Also knock forward bystanders in the cascading tower's path.
        let cascade_center = base + fwd * 2.2 + Vector3::new(0.0, 0.8, 0.0);
        let (n_buf, n_len) =
            self.radial_ragdoll_npcs_zero_alloc(cascade_center, 4.5, power * 0.82, npcs, queue);

        self.velcro_active = false;
        self.velcro_gather_cd_secs = 0.0;
        self.velcro_stacked_props = [None; VELCRO_MAX_STACK];
        self.velcro_stacked_len = 0;
        hide_mesh(&mut self.velcro_base_ring);
        for bar in &mut self.velcro_tethers {
            hide_mesh(bar);
        }

        ferret.spawn_burst(
            cascade_center,
            18,
            Color::from_rgb(0.74, 0.34, 1.0),
            7.8,
            0.15,
        );
        juice.spawn_impact_shockwave(cascade_center, VFX_COLOR_SLOT_PURPLE, 6.8, 0.44, false);
        juice.emit_burst(
            cascade_center,
            ParticleStyle::Spark,
            24,
            Color::from_rgb(0.84, 0.42, 1.0),
            9.5,
            0.15,
            2.5,
        );
        juice.spawn_light_flash(
            cascade_center,
            Color::from_rgb(0.76, 0.36, 1.0),
            5.2,
            12.0,
            0.28,
        );
        audio.play(SfxKind::BoxingPow, 0.14, -1.5);
        audio.play(SfxKind::WoodCrash, 0.08, -2.5);
        camera.add_shake(0.36);
        camera.add_fov_punch(6.0);
        report_hits(
            p_hits,
            &n_buf[..n_len],
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "6-STORY JENGA TOPPLE!",
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn step_meteor_crater(
        &mut self,
        safe_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let ground_y = map.height(fpos.x, fpos.z);

        if outcome.meteor_hover_active {
            // Once climbed high enough, soften vertical drop into a steerable targeting hover!
            let cur = ferret.live_velocity();
            if cur.y < 1.2 {
                apply_ferret_velocity(ferret, Vector3::new(cur.x, 0.65, cur.z), false);
            }
            let reticle_pos = Vector3::new(fpos.x, ground_y + 0.14, fpos.z);
            let outer_d = self.meteor_crater_radius_m * 1.45;
            let pulse = 1.0 + (self.vfx_time_secs * 10.0).sin() * 0.08;
            if self.meteor_reticle_outer.is_instance_valid() {
                self.meteor_reticle_outer.set_global_position(reticle_pos);
                self.meteor_reticle_outer.set_rotation(Vector3::new(
                    0.0,
                    self.vfx_time_secs * 3.0,
                    0.0,
                ));
                self.meteor_reticle_outer.set_scale(Vector3::new(
                    outer_d * pulse,
                    0.24,
                    outer_d * pulse,
                ));
                self.meteor_reticle_outer.set_visible(true);
            }
            if self.meteor_reticle_inner.is_instance_valid() {
                let inner_d = outer_d * 0.42;
                self.meteor_reticle_inner
                    .set_global_position(reticle_pos + Vector3::new(0.0, 0.08, 0.0));
                self.meteor_reticle_inner.set_rotation(Vector3::new(
                    0.0,
                    -self.vfx_time_secs * 5.0,
                    0.0,
                ));
                self.meteor_reticle_inner
                    .set_scale(Vector3::new(inner_d, 0.22, inner_d));
                self.meteor_reticle_inner.set_visible(true);
            }
        }

        if outcome.meteor_dive_just_triggered {
            self.meteor_diving = true;
            self.meteor_dive_elapsed_secs = 0.0;
            self.meteor_trail_accum_secs = 0.0;
            let cur = ferret.live_velocity();
            apply_ferret_velocity(
                ferret,
                Vector3::new(cur.x * 0.4, -self.meteor_dive_speed_mps, cur.z * 0.4),
                false,
            );
            audio.play(SfxKind::VolcanoMortar, 0.22, -1.5);
            camera.add_fov_punch(5.0);
        }

        if !self.meteor_diving {
            if !outcome.meteor_hover_active {
                hide_mesh(&mut self.meteor_reticle_outer);
                hide_mesh(&mut self.meteor_reticle_inner);
                hide_mesh(&mut self.meteor_flame_cone);
            }
            return;
        }

        self.meteor_dive_elapsed_secs += safe_dt;
        self.meteor_trail_accum_secs += safe_dt;
        let cur = ferret.live_velocity();
        apply_ferret_velocity(
            ferret,
            Vector3::new(cur.x * 0.85, -self.meteor_dive_speed_mps, cur.z * 0.85),
            false,
        );

        if self.meteor_flame_cone.is_instance_valid() {
            let basis = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(PI, self.vfx_time_secs * 12.0, 0.0),
            )
            .scaled(Vector3::new(1.85, 2.8, 1.85));
            self.meteor_flame_cone
                .set_global_transform(Transform3D::new(basis, fpos + Vector3::new(0.0, 0.85, 0.0)));
            self.meteor_flame_cone.set_visible(true);
        }

        if self.meteor_trail_accum_secs >= METEOR_TRAIL_INTERVAL_SECS {
            self.meteor_trail_accum_secs = 0.0;
            juice.emit_burst(
                fpos + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Spark,
                10,
                Color::from_rgb(1.0, 0.46, 0.08),
                8.5,
                0.15,
                2.8,
            );
            juice.emit_burst(
                fpos + Vector3::new(0.0, 0.8, 0.0),
                ParticleStyle::Smoke,
                6,
                Color::from_rgb(0.36, 0.24, 0.16),
                5.0,
                0.24,
                1.1,
            );
        }

        let landed = (self.meteor_dive_elapsed_secs >= 0.08
            && (ferret.is_on_floor() || fpos.y <= ground_y + 0.65))
            || self.meteor_dive_elapsed_secs >= METEOR_MAX_DIVE_SECS;
        if landed {
            self.meteor_diving = false;
            hide_mesh(&mut self.meteor_reticle_outer);
            hide_mesh(&mut self.meteor_reticle_inner);
            hide_mesh(&mut self.meteor_flame_cone);

            let impact = Vector3::new(fpos.x, ground_y.max(fpos.y - 0.15) + 0.25, fpos.z);
            let p_hits = props.apply_radial_impulse_with_freeze(
                impact,
                self.meteor_crater_radius_m,
                self.meteor_crater_power_mps,
                queue,
            );
            let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
                impact,
                self.meteor_crater_radius_m,
                self.meteor_crater_power_mps,
                npcs,
                queue,
            );
            ferret.spawn_burst(impact, 28, Color::from_rgb(1.0, 0.40, 0.08), 10.5, 0.20);
            juice.spawn_impact_shockwave(impact, VFX_COLOR_SLOT_RED, 11.0, 0.65, true);
            juice.emit_burst(
                impact,
                ParticleStyle::Spark,
                38,
                Color::from_rgb(1.0, 0.42, 0.08),
                13.0,
                0.18,
                3.0,
            );
            juice.emit_burst(
                impact,
                ParticleStyle::Smoke,
                26,
                Color::from_rgb(0.34, 0.22, 0.16),
                8.8,
                0.34,
                1.2,
            );
            juice.spawn_light_flash(impact, Color::from_rgb(1.0, 0.36, 0.08), 9.5, 22.0, 0.46);
            juice.trigger_hitstop(0.055);
            juice.trigger_screen_flash(0.56, [1.0, 0.34, 0.08]);
            audio.play(SfxKind::CannonBoom, -0.14, 0.0);
            audio.play(SfxKind::VolcanoMortar, -0.06, -1.0);
            camera.add_shake(0.62);
            camera.add_fov_punch(9.0);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "METEOR CRATER IMPACT!",
            );
        }
    }

    // -----------------------------------------------------------------------
    // 135..140 Paws part 2 (Tap Dance, Coaster Loop, Circus Stilts, Pinball Flippers, Bubble Elevator)
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn step_tap_dance(
        &mut self,
        safe_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if self.tap_line_timer_secs > 0.0 {
            self.tap_line_timer_secs = (self.tap_line_timer_secs - safe_dt).max(0.0);
            if self.tap_line_timer_secs <= 0.0 {
                hide_mesh(&mut self.tap_shock_line);
            } else if self.tap_shock_line.is_instance_valid() {
                let frac = 1.0 - (self.tap_line_timer_secs / TAP_LINE_VFX_SECS).clamp(0.0, 1.0);
                let len = self.tap_shock_range_m * (0.35 + 0.65 * frac);
                let mid = self.tap_line_origin
                    + self.tap_line_dir * (len * 0.5)
                    + Vector3::new(0.0, 0.20, 0.0);
                let yaw = self.tap_line_dir.x.atan2(self.tap_line_dir.z);
                let width = (1.65 * (1.0 - frac * 0.45)).max(0.45);
                let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0))
                    .scaled(Vector3::new(width, 0.14, len));
                self.tap_shock_line
                    .set_global_transform(Transform3D::new(basis, mid));
                self.tap_shock_line.set_visible(true);
            }
        }

        if outcome.tap_dance_just_finished {
            hide_mesh(&mut self.tap_stage_ring);
            let center = fpos + Vector3::new(0.0, 0.50, 0.0);
            let p_hits = props.apply_radial_impulse_with_freeze(
                center,
                self.tap_finale_radius_m,
                self.tap_finale_power_mps,
                queue,
            );
            let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
                center,
                self.tap_finale_radius_m,
                self.tap_finale_power_mps,
                npcs,
                queue,
            );
            let disco_count =
                npcs.trigger_disco_in_radius(center, self.tap_finale_radius_m + 3.0, 2.5);
            ferret.spawn_burst(center, 22, Color::from_rgb(1.0, 0.86, 0.24), 8.5, 0.16);
            juice.spawn_impact_shockwave(
                center,
                VFX_COLOR_SLOT_GOLD,
                self.tap_finale_radius_m,
                0.56,
                true,
            );
            juice.emit_confetti(center, 44, 9.8);
            juice.spawn_light_flash(center, Color::from_rgb(1.0, 0.86, 0.24), 6.5, 15.0, 0.36);
            audio.play(SfxKind::AirhornCheer, 0.08, -1.5);
            audio.play(SfxKind::OrchestraHarp, 0.14, -2.5);
            camera.add_shake(0.38);
            camera.add_fov_punch(7.0);
            if disco_count > 0 {
                let pts = scale_points(80 + (disco_count as u32) * 24, chaos_mult);
                chaos.award_stunt("JAZZ-HANDS ENCORE!", pts, Some(nearest_landmark));
            }
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "JAZZ-HANDS FINALE!",
            );
            return;
        }

        if !outcome.tap_dance_active {
            hide_mesh(&mut self.tap_stage_ring);
            return;
        }

        if self.tap_stage_ring.is_instance_valid() {
            let pulse = 2.4 + (self.vfx_time_secs * 12.0).sin() * 0.22;
            self.tap_stage_ring
                .set_global_position(fpos + Vector3::new(0.0, 0.10, 0.0));
            self.tap_stage_ring
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 4.5, 0.0));
            self.tap_stage_ring
                .set_scale(Vector3::new(pulse, 0.16, pulse));
            self.tap_stage_ring.set_visible(true);
        }

        self.tap_elapsed_secs += safe_dt;
        let expected_beats = ((self.tap_elapsed_secs / self.tap_beat_interval_secs) as u8) + 1;
        while self.tap_beats_fired < expected_beats && self.tap_beats_fired < 3 {
            let beat_idx = self.tap_beats_fired;
            self.tap_beats_fired += 1;
            self.fire_tap_dance_beat(
                beat_idx,
                fpos,
                fwd,
                right,
                chaos_mult,
                ferret,
                props,
                npcs,
                chaos,
                activities,
                audio,
                camera,
                queue,
                nearest_landmark,
                juice,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fire_tap_dance_beat(
        &mut self,
        beat_idx: u8,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let dir = arr_to_vec3(compute_tap_dance_beat_dir(
            [fwd.x, fwd.y, fwd.z],
            [right.x, right.y, right.z],
            beat_idx,
        ));
        let origin = fpos + Vector3::new(0.0, 0.35, 0.0);
        self.tap_line_origin = origin;
        self.tap_line_dir = dir;
        self.tap_line_timer_secs = TAP_LINE_VFX_SECS;

        let cur = ferret.live_velocity();
        apply_ferret_velocity(ferret, Vector3::new(cur.x, cur.y.max(5.5), cur.z), false);

        let p_hits = props.apply_beam_impulse_with_freeze(
            origin,
            dir,
            self.tap_shock_range_m,
            2.1,
            self.tap_hop_power_mps,
            queue,
        );
        let hopped = npcs.trigger_shoelace_hop(origin + dir * 4.5, 6.5, 1.4);
        let (n_buf, n_len) = self.beam_ragdoll_npcs_zero_alloc(
            origin,
            dir,
            self.tap_shock_range_m,
            1.7,
            self.tap_hop_power_mps * 0.85,
            npcs,
            queue,
        );

        let pitch = (beat_idx as f32) * 0.14;
        audio.play(SfxKind::DominoClack, pitch, -1.5);
        audio.play(SfxKind::PinballDing, pitch, -3.5);
        juice.emit_directional(
            origin,
            dir,
            0.28,
            ParticleStyle::Spark,
            16,
            Color::from_rgb(1.0, 0.86, 0.24),
            12.0,
            0.14,
            2.4,
        );
        juice.spawn_light_flash(
            origin + dir * 2.5,
            Color::from_rgb(1.0, 0.86, 0.26),
            4.2,
            10.0,
            0.22,
        );
        camera.add_shake(0.18);
        camera.add_fov_punch(3.5);
        if hopped > 0 {
            let pts = scale_points(50 + (hopped as u32) * 18, chaos_mult);
            chaos.award_stunt("TAP-DANCE RHYTHM HOP!", pts, Some(nearest_landmark));
        }
        report_hits(
            p_hits,
            &n_buf[..n_len],
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "TAP-DANCE SHOCK-LINE!",
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_coaster_loop(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        loop_radius_m: f32,
        track_lifetime_secs: f32,
        loop_duration_secs: f32,
        exit_speed_mps: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let gy = compute_gizmo_ground_y(fpos.y, map.height(fpos.x, fpos.z));
        let origin = Vector3::new(fpos.x, gy + 0.30, fpos.z);
        let safe_r = loop_radius_m.clamp(2.5, 6.0);
        self.coaster_origin = origin;
        self.coaster_fwd = fwd;
        self.coaster_loop_radius_m = safe_r;
        self.coaster_track_remaining_secs = track_lifetime_secs.clamp(4.0, 20.0);
        self.coaster_ride_duration_secs = loop_duration_secs.clamp(0.8, 4.0);
        self.coaster_ride_elapsed_secs = 0.0;
        self.coaster_riding = true;
        self.coaster_exit_speed_mps = exit_speed_mps.clamp(16.0, ABILITY_MAX_FERRET_SPEED_MPS);
        self.coaster_spark_accum_secs = 0.0;

        // Position all 16 glowing neon track segments along the exact 360-degree vertical loop.
        let orig_arr = [origin.x, origin.y, origin.z];
        let fwd_arr = [fwd.x, fwd.y, fwd.z];
        let seg_len = (TAU * safe_r / COASTER_SEG_COUNT as f32) * 1.15;
        for (i, seg) in self.coaster_segments.iter_mut().enumerate() {
            if !seg.is_instance_valid() {
                continue;
            }
            let u = (i as f32 + 0.5) / COASTER_SEG_COUNT as f32;
            let (pos_arr, tan_arr) = compute_coaster_loop_pose(orig_arr, fwd_arr, safe_r, u);
            let basis =
                basis_align_y_scaled(arr_to_vec3(tan_arr), Vector3::new(0.88, seg_len, 0.22));
            seg.set_global_transform(Transform3D::new(basis, arr_to_vec3(pos_arr)));
        }
        if self.coaster_root.is_instance_valid() {
            self.coaster_root.set_visible(true);
        }

        ferret.spawn_burst(
            origin + Vector3::new(0.0, 0.8, 0.0),
            16,
            Color::from_rgb(0.98, 0.20, 0.78),
            7.5,
            0.14,
        );
        juice.spawn_impact_shockwave(origin, VFX_COLOR_SLOT_PURPLE, 5.0, 0.44, false);
        juice.emit_burst(
            origin + Vector3::new(0.0, 0.6, 0.0),
            ParticleStyle::Spark,
            22,
            Color::from_rgb(0.18, 0.94, 1.0),
            9.2,
            0.15,
            2.6,
        );
        audio.play(SfxKind::CoasterLoop, 0.0, -1.0);
        camera.add_shake(0.24);
        camera.add_fov_punch(5.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_coaster_loop(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if self.coaster_track_remaining_secs > 0.0 && world_dt > 0.0 {
            self.coaster_track_remaining_secs =
                (self.coaster_track_remaining_secs - world_dt).max(0.0);
            if self.coaster_track_remaining_secs <= 0.0 && !self.coaster_riding {
                hide_node(&mut self.coaster_root);
            }
        }

        if self.coaster_riding && (outcome.coaster_loop_active || !outcome.coaster_loop_just_exited)
        {
            self.coaster_ride_elapsed_secs += safe_dt;
            let progress =
                (self.coaster_ride_elapsed_secs / self.coaster_ride_duration_secs).clamp(0.0, 1.0);
            let (loop_pos_arr, tan_arr) = compute_coaster_loop_pose(
                [
                    self.coaster_origin.x,
                    self.coaster_origin.y,
                    self.coaster_origin.z,
                ],
                [self.coaster_fwd.x, self.coaster_fwd.y, self.coaster_fwd.z],
                self.coaster_loop_radius_m,
                progress,
            );
            let loop_pos = arr_to_vec3(loop_pos_arr);
            let tan = arr_to_vec3(tan_arr);
            if !ferret.is_ragdolled()
                && ferret.body.is_instance_valid()
                && ferret.body.is_inside_tree()
                && loop_pos.is_finite()
            {
                ferret.body.set_global_position(loop_pos);
            }
            apply_ferret_velocity(ferret, tan * 19.0, false);

            self.coaster_spark_accum_secs += safe_dt;
            if self.coaster_spark_accum_secs >= COASTER_SPARK_INTERVAL_SECS {
                self.coaster_spark_accum_secs = 0.0;
                juice.spawn_speed_afterimage(loop_pos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.22);
                juice.emit_burst(
                    loop_pos,
                    ParticleStyle::Spark,
                    10,
                    Color::from_rgb(0.98, 0.24, 0.80),
                    7.2,
                    0.13,
                    2.6,
                );
                let p_hits = props.apply_radial_impulse_with_freeze(loop_pos, 3.0, 16.0, queue);
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
            }
        }

        if self.coaster_riding
            && (outcome.coaster_loop_just_exited
                || self.coaster_ride_elapsed_secs >= self.coaster_ride_duration_secs)
        {
            self.coaster_riding = false;
            let exit_vel =
                self.coaster_fwd * self.coaster_exit_speed_mps + Vector3::new(0.0, 4.6, 0.0);
            let clamped = arr_to_vec3(clamp_vec3_len(
                [exit_vel.x, exit_vel.y, exit_vel.z],
                ABILITY_MAX_FERRET_SPEED_MPS,
            ));
            apply_ferret_velocity(ferret, clamped, false);

            let p_hits = props.apply_radial_impulse_with_freeze(fpos, 4.5, 22.0, queue);
            let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(fpos, 4.5, 22.0, npcs, queue);
            juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_PURPLE, 0.34);
            juice.spawn_impact_shockwave(fpos, VFX_COLOR_SLOT_PURPLE, 7.2, 0.44, false);
            juice.emit_confetti(fpos, 26, 9.2);
            juice.spawn_light_flash(fpos, Color::from_rgb(0.98, 0.22, 0.78), 5.8, 14.0, 0.30);
            audio.play(SfxKind::CoasterLoop, 0.24, -1.0);
            camera.add_shake(0.34);
            camera.add_fov_punch(9.5);
            let pts = scale_points(120, chaos_mult);
            chaos.award_stunt("360° COASTER LOOP EXIT!", pts, Some(nearest_landmark));
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "COASTER LOOP SLINGSHOT!",
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_circus_stilts(
        &mut self,
        safe_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !outcome.stilts_active {
            self.stilts_step_accum_secs = 0.0;
            hide_node(&mut self.stilt_left);
            hide_node(&mut self.stilt_right);
            return;
        }

        let height_m = outcome.stilts_height_m.clamp(0.25, ABILITY_STILTS_HEIGHT_M);
        let speed_xz = ferret.live_velocity().x.hypot(ferret.live_velocity().z);
        self.stilts_stride_phase += safe_dt * (3.5 + speed_xz * 0.55);
        let swing_l = self.stilts_stride_phase.sin() * 0.26;
        let swing_r = -swing_l;
        let yaw = fwd.x.atan2(fwd.z);

        let left_anchor = fpos - right * 0.24 + Vector3::new(0.0, 0.16, 0.0);
        let right_anchor = fpos + right * 0.24 + Vector3::new(0.0, 0.16, 0.0);
        if self.stilt_left.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(swing_l, yaw, 0.0))
                .scaled(Vector3::new(1.0, height_m / ABILITY_STILTS_HEIGHT_M, 1.0));
            self.stilt_left
                .set_global_transform(Transform3D::new(basis, left_anchor));
            self.stilt_left.set_visible(true);
        }
        if self.stilt_right.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(swing_r, yaw, 0.0))
                .scaled(Vector3::new(1.0, height_m / ABILITY_STILTS_HEIGHT_M, 1.0));
            self.stilt_right
                .set_global_transform(Transform3D::new(basis, right_anchor));
            self.stilt_right.set_visible(true);
        }

        self.stilts_step_accum_secs += safe_dt;
        let cadence = if speed_xz > 2.0 {
            STILTS_STEP_INTERVAL_SECS
        } else {
            STILTS_STEP_INTERVAL_SECS * 1.45
        };
        if self.stilts_step_accum_secs < cadence {
            return;
        }
        self.stilts_step_accum_secs = 0.0;

        let foot_pos = fpos + fwd * 0.65 + Vector3::new(0.0, 0.25, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            foot_pos,
            self.stilts_sweep_radius_m,
            self.stilts_sweep_power_mps,
            queue,
        );
        let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
            foot_pos,
            self.stilts_sweep_radius_m,
            self.stilts_sweep_power_mps,
            npcs,
            queue,
        );
        if p_hits > 0 || n_len > 0 {
            ferret.spawn_burst(foot_pos, 10, Color::from_rgb(1.0, 0.78, 0.16), 5.8, 0.13);
            juice.spawn_impact_shockwave(
                foot_pos,
                VFX_COLOR_SLOT_GOLD,
                self.stilts_sweep_radius_m,
                0.32,
                false,
            );
            juice.emit_burst(
                foot_pos,
                ParticleStyle::Spark,
                14,
                Color::from_rgb(1.0, 0.76, 0.18),
                7.2,
                0.13,
                2.2,
            );
            audio.play(SfxKind::WoodCrash, -0.22, -2.5);
            camera.add_shake(0.18);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "CIRCUS STILT SWEEP!",
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_twin_flippers(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        place_dist_m: f32,
        paddle_length_m: f32,
        lifetime_secs: f32,
        whip_power_mps: f32,
        up_lift_mps: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let raw = fpos + fwd * place_dist_m.clamp(1.8, 6.0);
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let center = Vector3::new(raw.x, gy + 0.05, raw.z);
        self.flippers_active = true;
        self.flippers_center = center;
        self.flippers_fwd = fwd;
        self.flippers_right = right;
        self.flippers_yaw_rad = fwd.x.atan2(fwd.z);
        self.flippers_paddle_len_m = paddle_length_m.clamp(2.2, 5.0);
        self.flippers_whip_power_mps = whip_power_mps.clamp(16.0, 34.0);
        self.flippers_up_lift_mps = up_lift_mps.clamp(6.0, 22.0);
        self.flippers_remaining_secs = lifetime_secs.clamp(4.0, 14.0);
        self.flippers_snap_anim_secs = 0.0;
        self.flippers_snap_cd_secs = 0.05;
        self.flippers_combo = 0;

        self.update_twin_flippers_visuals(true, 0.0);
        ferret.spawn_burst(
            center + Vector3::new(0.0, 0.5, 0.0),
            16,
            Color::from_rgb(0.18, 0.88, 1.0),
            6.8,
            0.14,
        );
        juice.spawn_impact_shockwave(center, VFX_COLOR_SLOT_CYAN, 5.0, 0.42, false);
        audio.play(SfxKind::PinballDing, 0.0, -1.5);
        camera.add_shake(0.18);
        camera.add_fov_punch(4.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_twin_flippers(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.flippers_active {
            return;
        }
        if world_dt > 0.0 {
            self.flippers_remaining_secs = (self.flippers_remaining_secs - world_dt).max(0.0);
            if self.flippers_remaining_secs <= 0.0 {
                self.flippers_active = false;
                self.update_twin_flippers_visuals(false, 0.0);
                return;
            }
        }
        self.flippers_snap_cd_secs = (self.flippers_snap_cd_secs - world_dt).max(0.0);
        let snap_frac = if self.flippers_snap_anim_secs > 0.0 {
            self.flippers_snap_anim_secs = (self.flippers_snap_anim_secs - safe_dt).max(0.0);
            1.0 - (self.flippers_snap_anim_secs / FLIPPER_SNAP_ANIM_SECS).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.update_twin_flippers_visuals(true, snap_frac);

        if world_dt <= 0.0 || self.flippers_snap_cd_secs > 0.0 {
            return;
        }

        let pocket = self.flippers_center + self.flippers_fwd * 1.4;
        let pocket_arr = [pocket.x, pocket.y, pocket.z];
        let fwd_arr = [
            self.flippers_fwd.x,
            self.flippers_fwd.y,
            self.flippers_fwd.z,
        ];
        let right_arr = [
            self.flippers_right.x,
            self.flippers_right.y,
            self.flippers_right.z,
        ];

        self.scratch_props.clear();
        for p in &props.props {
            if self.scratch_props.len() >= SCRATCH_CAP {
                break;
            }
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let ppos = p.body.get_global_position();
            if point_in_oriented_strip(
                pocket_arr,
                fwd_arr,
                right_arr,
                2.5,
                3.2,
                -0.4,
                2.4,
                [ppos.x, ppos.y, ppos.z],
            ) {
                self.scratch_props.push(p.rid_id);
            }
        }

        self.scratch_npcs.clear();
        for npc in &npcs.npcs {
            if self.scratch_npcs.len() >= 16 {
                break;
            }
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let npos = npc.current_pos();
            if point_in_oriented_strip(
                pocket_arr,
                fwd_arr,
                right_arr,
                2.5,
                3.2,
                -0.4,
                2.4,
                [npos.x, npos.y, npos.z],
            ) {
                self.scratch_npcs.push(npc.id);
            }
        }

        let ferret_in_pocket = point_in_oriented_strip(
            pocket_arr,
            fwd_arr,
            right_arr,
            2.3,
            2.9,
            -0.3,
            2.0,
            [fpos.x, fpos.y, fpos.z],
        );

        if self.scratch_props.is_empty() && self.scratch_npcs.is_empty() && !ferret_in_pocket {
            return;
        }

        // SNAP BOTH ARCADE FLIPPERS FORWARD!
        self.flippers_snap_anim_secs = FLIPPER_SNAP_ANIM_SECS;
        self.flippers_snap_cd_secs = FLIPPER_SNAP_COOLDOWN_SECS;
        self.flippers_combo = self.flippers_combo.saturating_add(1);

        let launch_vec = self.flippers_fwd * self.flippers_whip_power_mps
            + Vector3::new(0.0, self.flippers_up_lift_mps, 0.0);
        let mut p_hits = 0_usize;
        for i in 0..self.scratch_props.len() {
            let rid = self.scratch_props[i];
            if props.slam_prop_by_rid_id(rid, launch_vec, queue) {
                p_hits += 1;
            }
        }
        let mut n_buf = [(None, false); 16];
        let mut n_len = 0_usize;
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..self.scratch_npcs.len() {
            let nid = self.scratch_npcs[i];
            let already_rag = npcs.npc_is_ragdolled(nid);
            if !already_rag && new_ragdoll_budget == 0 {
                continue;
            }
            if n_len < n_buf.len()
                && let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, launch_vec, queue)
            {
                if !already_rag {
                    new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                }
                n_buf[n_len] = hit;
                n_len += 1;
            }
        }
        if ferret_in_pocket {
            let fvel = arr_to_vec3(clamp_vec3_len(
                [launch_vec.x, launch_vec.y, launch_vec.z],
                ABILITY_MAX_FERRET_SPEED_MPS,
            ));
            apply_ferret_velocity(ferret, fvel, false);
        }

        let pitch = (self.flippers_combo.min(6) as f32) * 0.11;
        audio.play(SfxKind::PinballDing, pitch, -0.5);
        juice.spawn_impact_shockwave(pocket, VFX_COLOR_SLOT_CYAN, 5.8, 0.38, false);
        juice.emit_burst(
            pocket + Vector3::new(0.0, 0.45, 0.0),
            ParticleStyle::Spark,
            22,
            Color::from_rgb(0.20, 0.92, 1.0),
            10.5,
            0.15,
            2.6,
        );
        juice.spawn_light_flash(
            pocket + Vector3::new(0.0, 0.5, 0.0),
            Color::from_rgb(0.20, 0.94, 1.0),
            5.4,
            12.0,
            0.24,
        );
        camera.add_shake(0.28);
        camera.add_fov_punch(5.5);
        report_hits(
            p_hits,
            &n_buf[..n_len],
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "TWIN PINBALL FLIPPER WHIP!",
        );
    }

    fn update_twin_flippers_visuals(&mut self, visible: bool, snap_frac: f32) {
        if !visible {
            hide_node(&mut self.flipper_left);
            hide_node(&mut self.flipper_right);
            return;
        }
        let (left_off, right_off) = compute_flipper_paddle_angles_rad(snap_frac);
        let len_scale = self.flippers_paddle_len_m / ABILITY_FLIPPERS_PADDLE_LENGTH_M;
        let left_pivot = self.flippers_center - self.flippers_right * 2.45;
        let right_pivot = self.flippers_center + self.flippers_right * 2.45;
        if self.flipper_left.is_instance_valid() {
            let basis = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(0.0, self.flippers_yaw_rad + left_off, 0.0),
            )
            .scaled(Vector3::new(len_scale, 1.0, 1.0));
            self.flipper_left
                .set_global_transform(Transform3D::new(basis, left_pivot));
            self.flipper_left.set_visible(true);
        }
        if self.flipper_right.is_instance_valid() {
            let basis = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(0.0, self.flippers_yaw_rad + right_off, 0.0),
            )
            .scaled(Vector3::new(len_scale, 1.0, 1.0));
            self.flipper_right
                .set_global_transform(Transform3D::new(basis, right_pivot));
            self.flipper_right.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_bubble_elevator(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        column_height_m: f32,
        column_radius_m: f32,
        lifetime_secs: f32,
        ascent_speed_mps: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let raw = fpos + fwd * 0.95;
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let base = Vector3::new(raw.x, gy, raw.z);
        self.elevator_active = true;
        self.elevator_base_pos = base;
        self.elevator_height_m = column_height_m.clamp(6.0, 18.0);
        self.elevator_radius_m = column_radius_m.clamp(1.5, 4.5);
        self.elevator_ascent_mps = ascent_speed_mps.clamp(6.0, 18.0);
        self.elevator_remaining_secs = lifetime_secs.clamp(4.0, 16.0);
        self.elevator_bubble_accum_secs = 0.0;

        self.update_bubble_elevator_visuals(true);
        ferret.spawn_burst(
            base + Vector3::new(0.0, 0.8, 0.0),
            18,
            Color::from_rgb(0.32, 0.94, 1.0),
            6.5,
            0.16,
        );
        juice.spawn_impact_shockwave(
            base + Vector3::new(0.0, 0.3, 0.0),
            VFX_COLOR_SLOT_CYAN,
            self.elevator_radius_m * 1.9,
            0.46,
            true,
        );
        juice.emit_burst(
            base + Vector3::new(0.0, 1.0, 0.0),
            ParticleStyle::FloatingGlow,
            24,
            Color::from_rgb(0.54, 0.96, 1.0),
            7.2,
            0.16,
            2.4,
        );
        audio.play(SfxKind::WaterBubble, 0.0, -1.0);
        audio.play(SfxKind::WaterBreach, 0.14, -2.5);
        camera.add_shake(0.18);
        camera.add_fov_punch(4.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_bubble_elevator(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        fpos: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.elevator_active {
            return;
        }
        if world_dt > 0.0 {
            self.elevator_remaining_secs = (self.elevator_remaining_secs - world_dt).max(0.0);
            if self.elevator_remaining_secs <= 0.0 {
                self.elevator_active = false;
                self.update_bubble_elevator_visuals(false);
                return;
            }
        }
        self.update_bubble_elevator_visuals(true);

        let base = self.elevator_base_pos;
        let top_y = base.y + self.elevator_height_m;
        let rad = self.elevator_radius_m;

        self.elevator_bubble_accum_secs += safe_dt;
        if self.elevator_bubble_accum_secs >= ELEVATOR_BUBBLE_INTERVAL_SECS {
            self.elevator_bubble_accum_secs = 0.0;
            let ang = self.vfx_time_secs * 6.5;
            let bpos = base
                + Vector3::new(
                    ang.cos() * (rad * 0.55),
                    0.8 + ((self.vfx_time_secs * 4.5) % (self.elevator_height_m - 1.0)),
                    ang.sin() * (rad * 0.55),
                );
            juice.emit_burst(
                bpos,
                ParticleStyle::FloatingGlow,
                6,
                Color::from_rgb(0.62, 0.98, 1.0),
                4.2,
                0.15,
                2.3,
            );
        }

        // Smooth rooftop ascent for player ferret inside the shimmering shaft!
        let fdx = fpos.x - base.x;
        let fdz = fpos.z - base.z;
        let f_rad = rad + 0.38;
        if fdx * fdx + fdz * fdz <= f_rad * f_rad && fpos.y >= base.y - 0.5 && fpos.y <= top_y + 0.4
        {
            let cur = ferret.live_velocity();
            let target_vy = if fpos.y >= top_y - 0.9 {
                5.5
            } else {
                self.elevator_ascent_mps
            };
            let next_vy = cur.y + (target_vy - cur.y) * (1.0 - (-9.0 * safe_dt).exp());
            apply_ferret_velocity(ferret, Vector3::new(cur.x, next_vy, cur.z), false);
        }

        if world_dt <= 0.0 {
            return;
        }

        // Lift props and NPCs smoothly inside the 12 m glassy column (cached positions, zero secondary lookups)!
        let r_sq = rad * rad;
        self.scratch_prop_poses.clear();
        for p in &props.props {
            if self.scratch_prop_poses.len() >= SCRATCH_CAP {
                break;
            }
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let ppos = p.body.get_global_position();
            let dx = ppos.x - base.x;
            let dz = ppos.z - base.z;
            if dx * dx + dz * dz <= r_sq && ppos.y >= base.y - 0.4 && ppos.y <= top_y + 0.6 {
                self.scratch_prop_poses.push((p.rid_id, ppos));
            }
        }
        for i in 0..self.scratch_prop_poses.len() {
            let (rid, ppos) = self.scratch_prop_poses[i];
            let target = Vector3::new(
                base.x + (ppos.x - base.x) * 0.72,
                (ppos.y + 2.4).min(top_y + 0.3),
                base.z + (ppos.z - base.z) * 0.72,
            );
            let _lifted = props.hover_prop_by_rid_id(rid, target, 8.5);
        }

        self.scratch_npc_poses.clear();
        for npc in &npcs.npcs {
            if self.scratch_npc_poses.len() >= 12 {
                break;
            }
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let npos = npc.current_pos();
            let dx = npos.x - base.x;
            let dz = npos.z - base.z;
            if dx * dx + dz * dz <= r_sq && npos.y >= base.y - 0.4 && npos.y <= top_y + 0.6 {
                self.scratch_npc_poses.push((npc.id, npos));
            }
        }
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..self.scratch_npc_poses.len() {
            let (nid, npos) = self.scratch_npc_poses[i];
            let already_rag = npcs.npc_is_ragdolled(nid);
            if !already_rag && new_ragdoll_budget == 0 {
                continue;
            }
            let target = Vector3::new(
                base.x + (npos.x - base.x) * 0.72,
                (npos.y + 2.4).min(top_y + 0.2),
                base.z + (npos.z - base.z) * 0.72,
            );
            if npcs.hover_npc_by_id(nid, target, 7.5) && !already_rag {
                new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
            }
        }
    }

    fn update_bubble_elevator_visuals(&mut self, visible: bool) {
        if !visible {
            hide_mesh(&mut self.elevator_shaft);
            hide_mesh(&mut self.elevator_base_ring);
            hide_mesh(&mut self.elevator_top_ring);
            for ring in &mut self.elevator_rings {
                hide_mesh(ring);
            }
            return;
        }
        let base = self.elevator_base_pos;
        let h = self.elevator_height_m;
        let diam = self.elevator_radius_m * 2.0;
        let breath = 1.0 + (self.vfx_time_secs * 5.0).sin() * 0.03;

        if self.elevator_shaft.is_instance_valid() {
            self.elevator_shaft
                .set_global_position(base + Vector3::new(0.0, h * 0.5, 0.0));
            self.elevator_shaft
                .set_scale(Vector3::new(diam * breath, h, diam * breath));
            self.elevator_shaft.set_visible(true);
        }
        if self.elevator_base_ring.is_instance_valid() {
            self.elevator_base_ring
                .set_global_position(base + Vector3::new(0.0, 0.14, 0.0));
            self.elevator_base_ring
                .set_scale(Vector3::new(diam * 1.08, 0.22, diam * 1.08));
            self.elevator_base_ring.set_visible(true);
        }
        if self.elevator_top_ring.is_instance_valid() {
            self.elevator_top_ring
                .set_global_position(base + Vector3::new(0.0, h, 0.0));
            self.elevator_top_ring
                .set_scale(Vector3::new(diam * 1.05, 0.22, diam * 1.05));
            self.elevator_top_ring.set_visible(true);
        }
        for (i, ring) in self.elevator_rings.iter_mut().enumerate() {
            if !ring.is_instance_valid() {
                continue;
            }
            let frac =
                ((self.vfx_time_secs * 0.65) + (i as f32 / ELEVATOR_RING_COUNT as f32)) % 1.0;
            let ry = base.y + frac * h;
            let r_scale = diam * (0.94 + (frac * PI).sin() * 0.10);
            ring.set_global_position(Vector3::new(base.x, ry, base.z));
            ring.set_scale(Vector3::new(r_scale, 0.18, r_scale));
            ring.set_visible(true);
        }
    }

    // -----------------------------------------------------------------------
    // 140..145 Hand part 1 (Angler Rod, Wrecking Ball, Comet Yo-Yo, Cheese Wheel, Boxing Trap)
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn trigger_angler_cast(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        cast_range_m: f32,
        bobber_speed_mps: f32,
        reel_speed_mps: f32,
        ferret: &mut FerretAgent,
        props: &PropWorld,
        npcs: &NpcWorld,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let start = fpos + fwd * 0.75 + Vector3::new(0.0, 0.85, 0.0);
        let range = cast_range_m.clamp(8.0, 32.0);
        let target_opt = self.find_cone_target_pack4b(start, fwd, range, 0.62, props, npcs);
        let aim_point = if let Some((_, tp)) = target_opt {
            tp
        } else {
            let raw = fpos + fwd * (range * 0.78);
            Vector3::new(raw.x, map.height(raw.x, raw.z) + 0.35, raw.z)
        };
        let delta = aim_point - start;
        let dist = delta.length().max(1.0);
        let speed = bobber_speed_mps.clamp(16.0, 36.0);
        let flight_t = (dist / speed).clamp(0.12, 1.15);
        let vel = Vector3::new(
            delta.x / flight_t,
            (delta.y + 0.5 * ANGLER_BOBBER_GRAVITY_MPS2 * flight_t * flight_t) / flight_t,
            delta.z / flight_t,
        );

        self.fishing_phase = FishingPhase::Casting {
            pos: start,
            vel,
            target: target_opt.map(|(t, _)| t),
            reel_speed_mps: reel_speed_mps.clamp(14.0, 34.0),
            age_secs: 0.0,
        };
        self.update_angler_visuals(true, fpos, start, false);
        ferret.spawn_burst(start, 10, Color::from_rgb(0.96, 0.24, 0.22), 5.8, 0.12);
        juice.emit_directional(
            start,
            fwd,
            0.30,
            ParticleStyle::Splash,
            14,
            Color::from_rgb(0.60, 0.92, 1.0),
            9.5,
            0.13,
            1.8,
        );
        audio.play(SfxKind::FishingReel, 0.0, -1.5);
        camera.add_fov_punch(3.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_angler_reel_yank(
        &mut self,
        fpos: Vector3,
        reel_speed_mps: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let (target_opt, anchor_pos) = match self.fishing_phase {
            FishingPhase::Casting { pos, target, .. } => (target, pos),
            FishingPhase::Hooked {
                target, anchor_pos, ..
            } => (target, anchor_pos),
            FishingPhase::Reeling { .. } | FishingPhase::Inactive => return,
        };
        let speed = reel_speed_mps.clamp(14.0, 34.0);
        let live_pos = target_opt
            .and_then(|t| self.resolve_target_pos(t, props, npcs))
            .unwrap_or(anchor_pos);

        let mut p_hits = 0_usize;
        let mut n_buf = [(None, false); 2];
        let mut n_len = 0_usize;
        if let Some(target) = target_opt {
            let yank = arr_to_vec3(compute_angler_reel_vel(
                [fpos.x, fpos.y, fpos.z],
                [live_pos.x, live_pos.y, live_pos.z],
                speed,
            ));
            match target {
                TrackedTarget::Prop(rid) => {
                    if props.slam_prop_by_rid_id(rid, yank, queue) {
                        p_hits = 1;
                    }
                }
                TrackedTarget::Npc(nid) => {
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, yank, queue) {
                        n_buf[0] = hit;
                        n_len = 1;
                    }
                }
            }
        }
        self.fishing_phase = FishingPhase::Reeling {
            target: target_opt,
            pos: live_pos,
            reel_speed_mps: speed,
            remaining_secs: ANGLER_REEL_ANIM_SECS,
        };
        ferret.ability_state.set_fishing_hooked(false);

        ferret.spawn_burst(live_pos, 16, Color::from_rgb(0.45, 0.90, 1.0), 7.5, 0.14);
        juice.emit_burst(
            live_pos,
            ParticleStyle::Splash,
            24,
            Color::from_rgb(0.56, 0.94, 1.0),
            9.2,
            0.16,
            2.1,
        );
        juice.spawn_impact_shockwave(live_pos, VFX_COLOR_SLOT_CYAN, 4.5, 0.38, false);
        audio.play(SfxKind::FishingReel, 0.24, -0.5);
        audio.play(SfxKind::Splash, 0.14, -2.0);
        camera.add_shake(0.28);
        camera.add_fov_punch(5.5);
        report_hits(
            p_hits,
            &n_buf[..n_len],
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "PRIZE CATCH REEL-IN!",
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn step_angler_fishing(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.fishing_just_reeled
            && matches!(
                self.fishing_phase,
                FishingPhase::Casting { .. } | FishingPhase::Hooked { .. }
            )
        {
            let speed = match self.fishing_phase {
                FishingPhase::Casting { reel_speed_mps, .. }
                | FishingPhase::Hooked { reel_speed_mps, .. } => reel_speed_mps,
                _ => ABILITY_ANGLER_REEL_SPEED_MPS,
            };
            self.trigger_angler_reel_yank(
                fpos,
                speed,
                chaos_mult,
                ferret,
                props,
                npcs,
                chaos,
                activities,
                audio,
                camera,
                queue,
                nearest_landmark,
                juice,
            );
            return;
        }

        match self.fishing_phase {
            FishingPhase::Inactive => {}
            FishingPhase::Casting {
                mut pos,
                mut vel,
                target,
                reel_speed_mps,
                mut age_secs,
            } => {
                if world_dt <= 0.0 {
                    self.update_angler_visuals(true, fpos, pos, false);
                    return;
                }
                age_secs += world_dt;
                vel.y -= ANGLER_BOBBER_GRAVITY_MPS2 * world_dt;
                let next_pos = pos + vel * world_dt;
                let gy = map.height(next_pos.x, next_pos.z) + 0.22;

                let npc_hit = npcs.find_npc_impact_along_segment(pos, next_pos, 0.95);
                let prop_hit = props.find_prop_impact_along_segment(pos, next_pos, 0.85);
                let landed = next_pos.y <= gy || age_secs >= 1.25;

                if let Some((npc_id, hp)) = npc_hit {
                    self.fishing_phase = FishingPhase::Hooked {
                        target: Some(TrackedTarget::Npc(npc_id)),
                        anchor_pos: hp,
                        reel_speed_mps,
                    };
                    juice.emit_burst(
                        hp,
                        ParticleStyle::Splash,
                        16,
                        Color::from_rgb(0.60, 0.94, 1.0),
                        7.2,
                        0.14,
                        1.9,
                    );
                    audio.play(SfxKind::Splash, 0.18, -2.0);
                    audio.play(SfxKind::PlungerPop, 0.12, -2.5);
                    self.update_angler_visuals(true, fpos, hp, true);
                    return;
                }
                if let Some((prop_idx, hp)) = prop_hit {
                    let hooked = props.prop_rid_id(prop_idx).map(TrackedTarget::Prop);
                    self.fishing_phase = FishingPhase::Hooked {
                        target: hooked,
                        anchor_pos: hp,
                        reel_speed_mps,
                    };
                    juice.emit_burst(
                        hp,
                        ParticleStyle::Splash,
                        16,
                        Color::from_rgb(0.60, 0.94, 1.0),
                        7.2,
                        0.14,
                        1.9,
                    );
                    audio.play(SfxKind::Splash, 0.18, -2.0);
                    audio.play(SfxKind::PlungerPop, 0.12, -2.5);
                    self.update_angler_visuals(true, fpos, hp, true);
                    return;
                }
                if landed {
                    let land_pos = Vector3::new(next_pos.x, gy, next_pos.z);
                    let hooked = target.or_else(|| {
                        find_nearest_world_target(land_pos, 3.2, props, npcs).map(|(t, _)| t)
                    });
                    self.fishing_phase = FishingPhase::Hooked {
                        target: hooked,
                        anchor_pos: land_pos,
                        reel_speed_mps,
                    };
                    juice.emit_burst(
                        land_pos,
                        ParticleStyle::Splash,
                        14,
                        Color::from_rgb(0.60, 0.94, 1.0),
                        6.5,
                        0.14,
                        1.8,
                    );
                    audio.play(SfxKind::Splash, 0.05, -2.5);
                    self.update_angler_visuals(true, fpos, land_pos, true);
                    return;
                }
                pos = next_pos;
                self.fishing_phase = FishingPhase::Casting {
                    pos,
                    vel,
                    target,
                    reel_speed_mps,
                    age_secs,
                };
                self.update_angler_visuals(true, fpos, pos, false);
            }
            FishingPhase::Hooked {
                target,
                mut anchor_pos,
                reel_speed_mps,
            } => {
                if !outcome.fishing_active {
                    self.fishing_phase = FishingPhase::Inactive;
                    self.update_angler_visuals(false, fpos, Vector3::ZERO, false);
                    return;
                }
                if let Some(t) = target
                    && let Some(tp) = self.resolve_target_pos(t, props, npcs)
                {
                    anchor_pos = tp;
                }
                self.fishing_phase = FishingPhase::Hooked {
                    target,
                    anchor_pos,
                    reel_speed_mps,
                };
                self.update_angler_visuals(true, fpos, anchor_pos, true);
            }
            FishingPhase::Reeling {
                target,
                mut pos,
                reel_speed_mps,
                mut remaining_secs,
            } => {
                remaining_secs = (remaining_secs - safe_dt).max(0.0);
                if let Some(t) = target
                    && let Some(tp) = self.resolve_target_pos(t, props, npcs)
                {
                    pos = tp;
                } else {
                    pos = pos.lerp(
                        fpos + Vector3::new(0.0, 0.65, 0.0),
                        (10.0 * safe_dt).clamp(0.0, 1.0),
                    );
                }
                if remaining_secs <= 0.0 || (pos - fpos).length_squared() <= 2.4 * 2.4 {
                    self.fishing_phase = FishingPhase::Inactive;
                    self.update_angler_visuals(false, fpos, Vector3::ZERO, false);
                    return;
                }
                self.fishing_phase = FishingPhase::Reeling {
                    target,
                    pos,
                    reel_speed_mps,
                    remaining_secs,
                };
                self.update_angler_visuals(true, fpos, pos, false);
            }
        }
    }

    fn update_angler_visuals(
        &mut self,
        visible: bool,
        fpos: Vector3,
        bobber_pos: Vector3,
        show_ring: bool,
    ) {
        if !visible {
            hide_node(&mut self.bobber_root);
            hide_mesh(&mut self.fishing_line);
            hide_mesh(&mut self.bobber_ring);
            return;
        }
        let bob = Vector3::new(0.0, (self.vfx_time_secs * 9.0).sin() * 0.08, 0.0);
        let bpos = bobber_pos + bob;
        if self.bobber_root.is_instance_valid() {
            self.bobber_root.set_global_position(bpos);
            self.bobber_root.set_visible(true);
        }
        let rod_tip = fpos + Vector3::new(0.0, 0.95, 0.0);
        update_beam_mesh(&mut self.fishing_line, rod_tip, bpos, 0.045);
        if show_ring && self.bobber_ring.is_instance_valid() {
            let ripple = 0.85 + ((self.vfx_time_secs * 3.0) % 1.0) * 1.45;
            self.bobber_ring.set_global_position(bobber_pos);
            self.bobber_ring
                .set_scale(Vector3::new(ripple, 0.10, ripple));
            self.bobber_ring.set_visible(true);
        } else {
            hide_mesh(&mut self.bobber_ring);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_wrecking_ball(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        duration_secs: f32,
        gantry_height_m: f32,
        ball_diameter_m: f32,
        impact_power_mps: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let raw = fpos + fwd * 4.2;
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let h = gantry_height_m.clamp(5.0, 10.0);
        let diam = ball_diameter_m.clamp(1.0, 2.4);
        self.wrecking_active = true;
        self.wrecking_pivot = Vector3::new(raw.x, gy + h, raw.z);
        self.wrecking_swing_axis = right;
        self.wrecking_rope_len_m = (h - 1.15).max(3.5);
        self.wrecking_ball_radius_m = diam * 0.5;
        self.wrecking_impact_power_mps = impact_power_mps.clamp(16.0, 36.0);
        self.wrecking_elapsed_secs = 0.0;
        self.wrecking_remaining_secs = duration_secs.clamp(3.0, 12.0);
        self.wrecking_hit_cd_secs = 0.0;
        self.wrecking_gong_cd_secs = 0.0;

        let yaw = fwd.x.atan2(fwd.z);
        let h_scale = h / ABILITY_WRECKING_GANTRY_HEIGHT_M;
        if self.crane_gantry.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0))
                .scaled(Vector3::new(1.0, h_scale, 1.0));
            self.crane_gantry
                .set_global_transform(Transform3D::new(basis, Vector3::new(raw.x, gy, raw.z)));
            self.crane_gantry.set_visible(true);
        }
        let b_scale = diam / ABILITY_WRECKING_BALL_DIAMETER_M;
        if self.crane_ball.is_instance_valid() {
            self.crane_ball.set_scale(Vector3::splat(b_scale));
            self.crane_ball.set_visible(true);
        }

        let start_ball = arr_to_vec3(compute_pendulum_wrecking_ball_pos(
            [
                self.wrecking_pivot.x,
                self.wrecking_pivot.y,
                self.wrecking_pivot.z,
            ],
            [right.x, right.y, right.z],
            self.wrecking_rope_len_m,
            ABILITY_WRECKING_MAX_ANGLE_RAD,
            0.0,
        ));
        if self.crane_ball.is_instance_valid() {
            self.crane_ball.set_global_position(start_ball);
        }
        update_beam_mesh(&mut self.crane_cable, self.wrecking_pivot, start_ball, 0.14);

        ferret.spawn_burst(start_ball, 16, Color::from_rgb(0.98, 0.72, 0.12), 7.2, 0.15);
        juice.emit_burst(
            start_ball,
            ParticleStyle::Spark,
            20,
            Color::from_rgb(1.0, 0.76, 0.16),
            8.5,
            0.15,
            2.4,
        );
        audio.play(SfxKind::WreckingGong, -0.10, -1.5);
        camera.add_shake(0.28);
        camera.add_fov_punch(5.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_wrecking_ball(
        &mut self,
        world_dt: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.wrecking_active || world_dt <= 0.0 {
            return;
        }
        self.wrecking_remaining_secs = (self.wrecking_remaining_secs - world_dt).max(0.0);
        if self.wrecking_remaining_secs <= 0.0 {
            self.wrecking_active = false;
            hide_node(&mut self.crane_gantry);
            hide_mesh(&mut self.crane_cable);
            hide_node(&mut self.crane_ball);
            return;
        }
        self.wrecking_elapsed_secs += world_dt;
        self.wrecking_hit_cd_secs = (self.wrecking_hit_cd_secs - world_dt).max(0.0);
        self.wrecking_gong_cd_secs = (self.wrecking_gong_cd_secs - world_dt).max(0.0);

        let pivot_arr = [
            self.wrecking_pivot.x,
            self.wrecking_pivot.y,
            self.wrecking_pivot.z,
        ];
        let axis_arr = [
            self.wrecking_swing_axis.x,
            self.wrecking_swing_axis.y,
            self.wrecking_swing_axis.z,
        ];
        let ball_pos = arr_to_vec3(compute_pendulum_wrecking_ball_pos(
            pivot_arr,
            axis_arr,
            self.wrecking_rope_len_m,
            ABILITY_WRECKING_MAX_ANGLE_RAD,
            self.wrecking_elapsed_secs,
        ));
        let swing_vel = arr_to_vec3(compute_pendulum_wrecking_ball_vel(
            axis_arr,
            self.wrecking_rope_len_m,
            ABILITY_WRECKING_MAX_ANGLE_RAD,
            self.wrecking_elapsed_secs,
        ));

        if self.crane_ball.is_instance_valid() {
            self.crane_ball.set_global_position(ball_pos);
            self.crane_ball
                .set_rotation(Vector3::new(0.0, self.wrecking_elapsed_secs * 2.5, 0.0));
        }
        update_beam_mesh(&mut self.crane_cable, self.wrecking_pivot, ball_pos, 0.14);

        if self.wrecking_hit_cd_secs > 0.0 {
            return;
        }

        let sweep_r = self.wrecking_ball_radius_m + 1.20;
        let sweep_sq = sweep_r * sweep_r;
        let swing_dir = if swing_vel.length_squared() > 0.25 {
            swing_vel.normalized()
        } else {
            self.wrecking_swing_axis
        };
        let smash_vel = (swing_dir + Vector3::new(0.0, 0.48, 0.0)).normalized()
            * self.wrecking_impact_power_mps;

        self.scratch_props.clear();
        for p in &props.props {
            if self.scratch_props.len() >= SCRATCH_CAP {
                break;
            }
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            if (p.body.get_global_position() - ball_pos).length_squared() <= sweep_sq {
                self.scratch_props.push(p.rid_id);
            }
        }
        let mut p_hits = 0_usize;
        for i in 0..self.scratch_props.len() {
            let rid = self.scratch_props[i];
            if props.slam_prop_by_rid_id(rid, smash_vel, queue) {
                p_hits += 1;
            }
        }

        self.scratch_npcs.clear();
        for npc in &npcs.npcs {
            if self.scratch_npcs.len() >= 16 {
                break;
            }
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let npos = npc.current_pos() + Vector3::new(0.0, 0.65, 0.0);
            if (npos - ball_pos).length_squared() <= sweep_sq {
                self.scratch_npcs.push(npc.id);
            }
        }
        let mut n_buf = [(None, false); 16];
        let mut n_len = 0_usize;
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..self.scratch_npcs.len() {
            let nid = self.scratch_npcs[i];
            let already_rag = npcs.npc_is_ragdolled(nid);
            if !already_rag && new_ragdoll_budget == 0 {
                continue;
            }
            if n_len < n_buf.len()
                && let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, smash_vel, queue)
            {
                if !already_rag {
                    new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                }
                n_buf[n_len] = hit;
                n_len += 1;
            }
        }

        if p_hits > 0 || n_len > 0 {
            self.wrecking_hit_cd_secs = WRECKING_HIT_COOLDOWN_SECS;
            ferret.spawn_burst(ball_pos, 14, Color::from_rgb(1.0, 0.76, 0.14), 8.5, 0.16);
            juice.spawn_impact_shockwave(ball_pos, VFX_COLOR_SLOT_GOLD, 6.2, 0.42, true);
            juice.emit_burst(
                ball_pos,
                ParticleStyle::Spark,
                24,
                Color::from_rgb(1.0, 0.78, 0.14),
                11.0,
                0.16,
                2.6,
            );
            juice.spawn_light_flash(ball_pos, Color::from_rgb(1.0, 0.76, 0.16), 6.0, 14.0, 0.28);
            if p_hits + n_len >= 2 {
                juice.trigger_hitstop(0.045);
            }
            if self.wrecking_gong_cd_secs <= 0.0 {
                self.wrecking_gong_cd_secs = WRECKING_GONG_COOLDOWN_SECS;
                audio.play(SfxKind::WreckingGong, 0.04, -1.0);
            }
            camera.add_shake(0.40);
            camera.add_fov_punch(6.0);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "WRECKING BALL SMASH!",
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_comet_yoyo(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.yoyo_just_snapped {
            self.yoyo_snap_vfx_secs = YOYO_SNAP_VFX_SECS;
            let mut p_hits = 0_usize;
            for i in 0..self.yoyo_hooked_len {
                if let Some(rid) = self.yoyo_hooked_props[i]
                    && let Some(ppos) = props.prop_pos_by_rid_id(rid)
                {
                    let pull = arr_to_vec3(compute_angler_reel_vel(
                        [fpos.x, fpos.y, fpos.z],
                        [ppos.x, ppos.y, ppos.z],
                        self.yoyo_snap_pull_mps,
                    ));
                    if props.slam_prop_by_rid_id(rid, pull, queue) {
                        p_hits += 1;
                    }
                }
            }
            // Also yank any prop/NPC right around the yo-yo on snap-back!
            let pull_center = self.yoyo_pos;
            let r_sq = (self.yoyo_sweep_radius_m + 1.2) * (self.yoyo_sweep_radius_m + 1.2);
            self.scratch_npc_poses.clear();
            for npc in &npcs.npcs {
                if self.scratch_npc_poses.len() >= 12 {
                    break;
                }
                if npc.is_grabbed() || npc.pinned_by_mjolnir {
                    continue;
                }
                let npos = npc.current_pos();
                if (npos - pull_center).length_squared() <= r_sq {
                    self.scratch_npc_poses.push((npc.id, npos));
                }
            }
            let mut n_buf = [(None, false); 12];
            let mut n_len = 0_usize;
            let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
                npcs.active_ragdoll_count(),
                npcs.is_time_frozen(),
                MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
            );
            for i in 0..self.scratch_npc_poses.len() {
                let (nid, npos) = self.scratch_npc_poses[i];
                let already_rag = npcs.npc_is_ragdolled(nid);
                if !already_rag && new_ragdoll_budget == 0 {
                    continue;
                }
                if n_len < n_buf.len() {
                    let yank = arr_to_vec3(compute_angler_reel_vel(
                        [fpos.x, fpos.y, fpos.z],
                        [npos.x, npos.y, npos.z],
                        self.yoyo_snap_pull_mps,
                    ));
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, yank, queue) {
                        if !already_rag {
                            new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                        }
                        n_buf[n_len] = hit;
                        n_len += 1;
                    }
                }
            }

            self.yoyo_hooked_props = [None; YOYO_HOOK_CAP];
            self.yoyo_hooked_len = 0;

            ferret.spawn_burst(
                pull_center,
                16,
                Color::from_rgb(0.92, 0.24, 0.90),
                8.2,
                0.14,
            );
            juice.spawn_impact_shockwave(pull_center, VFX_COLOR_SLOT_PURPLE, 5.5, 0.40, false);
            juice.emit_burst(
                pull_center,
                ParticleStyle::Spark,
                22,
                Color::from_rgb(0.32, 0.96, 0.88),
                10.0,
                0.15,
                2.6,
            );
            audio.play(SfxKind::ReceiptWhip, 0.22, -1.5);
            camera.add_shake(0.30);
            camera.add_fov_punch(6.0);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "COMET YO-YO SNAP-BACK!",
            );
        }

        if self.yoyo_snap_vfx_secs > 0.0 {
            self.yoyo_snap_vfx_secs = (self.yoyo_snap_vfx_secs - safe_dt).max(0.0);
            self.yoyo_pos = self.yoyo_pos.lerp(
                fpos + Vector3::new(0.0, 0.72, 0.0),
                (16.0 * safe_dt).clamp(0.0, 1.0),
            );
            if self.yoyo_snap_vfx_secs <= 0.0 {
                self.update_yoyo_visuals(false, fpos);
            } else {
                self.update_yoyo_visuals(true, fpos);
            }
            return;
        }

        if !outcome.yoyo_sleep_active {
            self.update_yoyo_visuals(false, fpos);
            return;
        }

        // Sleeping yo-yo sweeps dynamically with player aim & strafe!
        let desired_pos = fpos + fwd * self.yoyo_string_len_m + Vector3::new(0.0, 0.78, 0.0);
        let follow = (1.0 - (-9.5 * safe_dt).exp()).clamp(0.0, 1.0);
        self.yoyo_pos = self.yoyo_pos.lerp(desired_pos, follow);
        self.update_yoyo_visuals(true, fpos);

        if world_dt <= 0.0 {
            return;
        }
        self.yoyo_sweep_cd_secs = (self.yoyo_sweep_cd_secs - world_dt).max(0.0);
        if self.yoyo_sweep_cd_secs > 0.0 {
            return;
        }
        self.yoyo_sweep_cd_secs = YOYO_SWEEP_INTERVAL_SECS;

        let ypos = self.yoyo_pos;
        let r_sq = self.yoyo_sweep_radius_m * self.yoyo_sweep_radius_m;
        for p in &props.props {
            if self.yoyo_hooked_len >= YOYO_HOOK_CAP {
                break;
            }
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            if !self.yoyo_hooked_props[..self.yoyo_hooked_len].contains(&Some(p.rid_id))
                && (p.body.get_global_position() - ypos).length_squared() <= r_sq
            {
                self.yoyo_hooked_props[self.yoyo_hooked_len] = Some(p.rid_id);
                self.yoyo_hooked_len += 1;
            }
        }

        let p_hits = props.apply_radial_impulse_with_freeze(
            ypos,
            self.yoyo_sweep_radius_m,
            self.yoyo_sweep_power_mps,
            queue,
        );
        let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
            ypos,
            self.yoyo_sweep_radius_m,
            self.yoyo_sweep_power_mps,
            npcs,
            queue,
        );
        if p_hits > 0 || n_len > 0 {
            juice.emit_burst(
                ypos,
                ParticleStyle::Spark,
                14,
                Color::from_rgb(0.92, 0.24, 0.90),
                7.6,
                0.13,
                2.4,
            );
            audio.play(SfxKind::LaserZap, 0.34, -4.5);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "COMET YO-YO SLEEPER!",
            );
        }
    }

    fn update_yoyo_visuals(&mut self, visible: bool, fpos: Vector3) {
        if !visible {
            hide_node(&mut self.yoyo_root);
            hide_mesh(&mut self.yoyo_tether);
            hide_mesh(&mut self.yoyo_spin_ring);
            return;
        }
        let paw = fpos + Vector3::new(0.0, 0.72, 0.0);
        if self.yoyo_root.is_instance_valid() {
            self.yoyo_root.set_global_position(self.yoyo_pos);
            self.yoyo_root.set_rotation(Vector3::new(
                self.vfx_time_secs * 34.0,
                self.vfx_time_secs * 4.0,
                0.0,
            ));
            self.yoyo_root.set_visible(true);
        }
        update_beam_mesh(&mut self.yoyo_tether, paw, self.yoyo_pos, 0.08);
        if self.yoyo_spin_ring.is_instance_valid() {
            let d = self.yoyo_sweep_radius_m * 1.4;
            self.yoyo_spin_ring.set_global_position(self.yoyo_pos);
            self.yoyo_spin_ring
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 12.0, 0.0));
            self.yoyo_spin_ring.set_scale(Vector3::new(d, 0.16, d));
            self.yoyo_spin_ring.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_cheese_wheel(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        wheel_diameter_m: f32,
        roll_speed_mps: f32,
        lifetime_secs: f32,
        chase_radius_m: f32,
        bump_power_mps: f32,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let diam = wheel_diameter_m.clamp(1.2, 2.6);
        let radius = diam * 0.5;
        let raw = fpos + fwd * 1.8;
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let start = Vector3::new(raw.x, gy + radius, raw.z);

        self.cheese_active = true;
        self.cheese_pos = start;
        self.cheese_vel_xz = fwd * roll_speed_mps.clamp(10.0, 24.0);
        self.cheese_radius_m = radius;
        self.cheese_remaining_secs = lifetime_secs.clamp(4.0, 16.0);
        self.cheese_chase_radius_m = chase_radius_m.clamp(6.0, 22.0);
        self.cheese_bump_power_mps = bump_power_mps.clamp(12.0, 32.0);
        self.cheese_roll_rad = 0.0;
        self.cheese_chase_accum_secs = 0.0;
        self.cheese_hit_cd_secs = 0.0;
        self.cheese_dust_accum_secs = 0.0;

        let scale = diam / ABILITY_CHEESE_DIAMETER_M;
        if self.cheese_root.is_instance_valid() {
            self.cheese_root.set_global_position(start);
            self.cheese_root.set_scale(Vector3::splat(scale));
            self.cheese_root.set_visible(true);
        }
        let _chasing = npcs.trigger_candy_scramble(start, self.cheese_chase_radius_m, 1.8);
        ferret.spawn_burst(start, 14, Color::from_rgb(0.99, 0.80, 0.16), 6.5, 0.15);
        juice.emit_burst(
            start,
            ParticleStyle::Smoke,
            16,
            Color::from_rgb(0.98, 0.84, 0.34),
            6.2,
            0.22,
            1.2,
        );
        audio.play(SfxKind::BowlingStrike, -0.14, -1.5);
        camera.add_shake(0.22);
        camera.add_fov_punch(4.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_cheese_wheel(
        &mut self,
        world_dt: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.cheese_active || world_dt <= 0.0 {
            return;
        }
        self.cheese_remaining_secs = (self.cheese_remaining_secs - world_dt).max(0.0);
        if self.cheese_remaining_secs <= 0.0 {
            self.cheese_active = false;
            hide_node(&mut self.cheese_root);
            hide_mesh(&mut self.cheese_dust_ring);
            return;
        }

        // Roll downhill following live island terrain slope!
        let normal = map.normal(self.cheese_pos.x, self.cheese_pos.z);
        let slope_accel = arr_to_vec3(compute_cheese_slope_accel_xz(
            normal,
            CHEESE_SLOPE_GAIN_MPS2,
        ));
        self.cheese_vel_xz += slope_accel * world_dt;
        self.cheese_vel_xz.y = 0.0;
        let speed = self.cheese_vel_xz.length();
        let clamped_speed = speed.clamp(6.5, 25.0);
        let dir = if speed > 0.05 {
            self.cheese_vel_xz / speed
        } else {
            Vector3::FORWARD
        };
        self.cheese_vel_xz = dir * clamped_speed;

        self.cheese_pos.x += self.cheese_vel_xz.x * world_dt;
        self.cheese_pos.z += self.cheese_vel_xz.z * world_dt;
        self.cheese_pos.y = map.height(self.cheese_pos.x, self.cheese_pos.z) + self.cheese_radius_m;
        self.cheese_roll_rad += (clamped_speed * world_dt) / self.cheese_radius_m.max(0.4);

        let yaw = dir.x.atan2(dir.z);
        let scale = (self.cheese_radius_m * 2.0) / ABILITY_CHEESE_DIAMETER_M;
        if self.cheese_root.is_instance_valid() {
            let basis = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(self.cheese_roll_rad, yaw, 0.0),
            )
            .scaled(Vector3::splat(scale));
            self.cheese_root
                .set_global_transform(Transform3D::new(basis, self.cheese_pos));
            self.cheese_root.set_visible(true);
        }
        if self.cheese_dust_ring.is_instance_valid() {
            self.cheese_dust_ring.set_global_position(Vector3::new(
                self.cheese_pos.x,
                self.cheese_pos.y - self.cheese_radius_m + 0.10,
                self.cheese_pos.z,
            ));
            self.cheese_dust_ring.set_scale(Vector3::new(
                self.cheese_radius_m * 2.5,
                0.16,
                self.cheese_radius_m * 2.5,
            ));
            self.cheese_dust_ring.set_visible(true);
        }

        self.cheese_dust_accum_secs += world_dt;
        if self.cheese_dust_accum_secs >= CHEESE_DUST_INTERVAL_SECS {
            self.cheese_dust_accum_secs = 0.0;
            juice.emit_burst(
                self.cheese_pos - Vector3::new(0.0, self.cheese_radius_m * 0.75, 0.0),
                ParticleStyle::Smoke,
                5,
                Color::from_rgb(0.98, 0.84, 0.34),
                4.2,
                0.20,
                1.1,
            );
        }

        // Cooper's Hill diving chase refresh!
        self.cheese_chase_accum_secs += world_dt;
        if self.cheese_chase_accum_secs >= CHEESE_CHASE_REFRESH_SECS {
            self.cheese_chase_accum_secs = 0.0;
            let _chasing =
                npcs.trigger_candy_scramble(self.cheese_pos, self.cheese_chase_radius_m, 1.2);
        }

        self.cheese_hit_cd_secs = (self.cheese_hit_cd_secs - world_dt).max(0.0);
        if self.cheese_hit_cd_secs > 0.0 {
            return;
        }
        let hit_r = self.cheese_radius_m + 1.05;
        let p_hits = props.apply_radial_impulse_with_freeze(
            self.cheese_pos,
            hit_r,
            self.cheese_bump_power_mps,
            queue,
        );
        let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
            self.cheese_pos,
            hit_r,
            self.cheese_bump_power_mps,
            npcs,
            queue,
        );
        if p_hits > 0 || n_len > 0 {
            self.cheese_hit_cd_secs = CHEESE_HIT_COOLDOWN_SECS;
            ferret.spawn_burst(
                self.cheese_pos,
                10,
                Color::from_rgb(0.99, 0.82, 0.18),
                6.5,
                0.14,
            );
            juice.emit_burst(
                self.cheese_pos,
                ParticleStyle::Spark,
                14,
                Color::from_rgb(1.0, 0.84, 0.22),
                7.6,
                0.14,
                2.1,
            );
            audio.play(SfxKind::WoodCrash, 0.10, -2.5);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "COOPER'S HILL CHEESE PILEUP!",
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_boxing_trap(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        place_dist_m: f32,
        lifetime_secs: f32,
        trigger_radius_m: f32,
        punch_reach_m: f32,
        haymaker_power_mps: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let idx = select_pack4b_pool_slot(
            &self.boxing_traps,
            |t| matches!(t.phase, BoxingTrapPhase::Inactive),
            |t| t.spawn_order,
        );
        let ord = self.alloc_order();
        let raw = fpos + fwd * place_dist_m.clamp(1.2, 5.0);
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let world_pos = Vector3::new(raw.x, gy, raw.z);
        let yaw = fwd.x.atan2(fwd.z);

        let slot = &mut self.boxing_traps[idx];
        slot.phase = BoxingTrapPhase::Armed {
            arm_delay_secs: BOXING_TRAP_ARM_DELAY_SECS,
        };
        slot.pos = world_pos;
        slot.fwd = fwd;
        slot.right = right;
        slot.remaining_secs = lifetime_secs.clamp(5.0, 22.0);
        slot.scan_cd_secs = 0.0;
        slot.trigger_radius_m = trigger_radius_m.max(BOXING_TRAP_TRIGGER_AHEAD_M);
        slot.punch_reach_m = punch_reach_m.clamp(3.0, 7.5);
        slot.haymaker_power_mps = haymaker_power_mps.clamp(16.0, 36.0);
        slot.spawn_order = ord;

        if slot.box_root.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
            slot.box_root
                .set_global_transform(Transform3D::new(basis, world_pos));
            slot.box_root.set_visible(true);
        }
        hide_mesh(&mut slot.accordion);
        hide_node(&mut slot.glove);

        let burst = world_pos + Vector3::new(0.0, 0.45, 0.0);
        ferret.spawn_burst(burst, 10, Color::from_rgb(0.94, 0.16, 0.18), 5.6, 0.13);
        juice.emit_burst(
            burst,
            ParticleStyle::Spark,
            12,
            Color::from_rgb(1.0, 0.24, 0.20),
            6.5,
            0.13,
            2.2,
        );
        audio.play(SfxKind::WoodCrash, 0.24, -2.5);
        camera.add_shake(0.14);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_boxing_traps(
        &mut self,
        world_dt: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0
            || self
                .boxing_traps
                .iter()
                .all(|t| matches!(t.phase, BoxingTrapPhase::Inactive))
        {
            return;
        }
        for t_idx in 0..BOXING_TRAP_POOL_CAP {
            match self.boxing_traps[t_idx].phase {
                BoxingTrapPhase::Inactive => {}
                BoxingTrapPhase::Armed { mut arm_delay_secs } => {
                    self.boxing_traps[t_idx].remaining_secs =
                        (self.boxing_traps[t_idx].remaining_secs - world_dt).max(0.0);
                    if self.boxing_traps[t_idx].remaining_secs <= 0.0 {
                        self.boxing_traps[t_idx].phase = BoxingTrapPhase::Inactive;
                        hide_node(&mut self.boxing_traps[t_idx].box_root);
                        continue;
                    }
                    if arm_delay_secs > 0.0 {
                        arm_delay_secs = (arm_delay_secs - world_dt).max(0.0);
                        self.boxing_traps[t_idx].phase = BoxingTrapPhase::Armed { arm_delay_secs };
                        continue;
                    }
                    self.boxing_traps[t_idx].scan_cd_secs =
                        (self.boxing_traps[t_idx].scan_cd_secs - world_dt).max(0.0);
                    if self.boxing_traps[t_idx].scan_cd_secs > 0.0 {
                        continue;
                    }
                    self.boxing_traps[t_idx].scan_cd_secs = BOXING_TRAP_SCAN_INTERVAL_SECS;

                    let pos = self.boxing_traps[t_idx].pos;
                    let tfwd = self.boxing_traps[t_idx].fwd;
                    let tright = self.boxing_traps[t_idx].right;
                    let trig = self.boxing_traps[t_idx].trigger_radius_m;
                    let check_center = pos + tfwd * (trig * 0.5);
                    let check_arr = [check_center.x, check_center.y, check_center.z];
                    let fwd_arr = [tfwd.x, tfwd.y, tfwd.z];
                    let right_arr = [tright.x, tright.y, tright.z];

                    let mut triggered = false;
                    for npc in &npcs.npcs {
                        if npc.is_grabbed() || npc.pinned_by_mjolnir {
                            continue;
                        }
                        let np = npc.current_pos();
                        if point_in_oriented_strip(
                            check_arr,
                            fwd_arr,
                            right_arr,
                            trig * 0.58,
                            1.8,
                            -0.4,
                            2.4,
                            [np.x, np.y, np.z],
                        ) {
                            triggered = true;
                            break;
                        }
                    }
                    if !triggered {
                        for p in &props.props {
                            if p.pinned_by_mjolnir
                                || !p.body.is_instance_valid()
                                || !p.body.is_inside_tree()
                            {
                                continue;
                            }
                            let pp = p.body.get_global_position();
                            if point_in_oriented_strip(
                                check_arr,
                                fwd_arr,
                                right_arr,
                                trig * 0.58,
                                1.8,
                                -0.4,
                                2.4,
                                [pp.x, pp.y, pp.z],
                            ) {
                                triggered = true;
                                break;
                            }
                        }
                    }

                    if triggered {
                        let reach = self.boxing_traps[t_idx].punch_reach_m;
                        let power = self.boxing_traps[t_idx].haymaker_power_mps;
                        self.boxing_traps[t_idx].phase =
                            BoxingTrapPhase::Punching { elapsed_secs: 0.0 };

                        let punch_origin = pos + Vector3::new(0.0, 0.72, 0.0);
                        let punch_tip = punch_origin + tfwd * reach;
                        let p_hits = props.apply_beam_impulse_with_freeze(
                            punch_origin,
                            tfwd,
                            reach + 0.8,
                            1.9,
                            power,
                            queue,
                        );
                        let (n_buf, n_len) = self.beam_ragdoll_npcs_zero_alloc(
                            punch_origin,
                            tfwd,
                            reach + 0.8,
                            1.9,
                            power,
                            npcs,
                            queue,
                        );

                        ferret.spawn_burst(
                            punch_tip,
                            18,
                            Color::from_rgb(0.96, 0.16, 0.18),
                            8.6,
                            0.16,
                        );
                        juice.spawn_impact_shockwave(
                            punch_tip,
                            VFX_COLOR_SLOT_RED,
                            6.2,
                            0.44,
                            true,
                        );
                        juice.emit_burst(
                            punch_tip,
                            ParticleStyle::Spark,
                            26,
                            Color::from_rgb(1.0, 0.24, 0.18),
                            10.8,
                            0.16,
                            2.7,
                        );
                        juice.spawn_light_flash(
                            punch_tip,
                            Color::from_rgb(1.0, 0.22, 0.16),
                            6.2,
                            13.5,
                            0.30,
                        );
                        juice.trigger_hitstop(0.04);
                        audio.play(SfxKind::BoxingPow, 0.0, -0.5);
                        camera.add_shake(0.42);
                        camera.add_fov_punch(6.0);
                        report_hits(
                            p_hits,
                            &n_buf[..n_len],
                            chaos_mult,
                            chaos,
                            activities,
                            audio,
                            nearest_landmark,
                            "ACCORDION HAYMAKER POW!",
                        );
                    }
                }
                BoxingTrapPhase::Punching { mut elapsed_secs } => {
                    elapsed_secs += world_dt;
                    if elapsed_secs >= BOXING_TRAP_PUNCH_HOLD_SECS {
                        self.boxing_traps[t_idx].phase = BoxingTrapPhase::Inactive;
                        hide_node(&mut self.boxing_traps[t_idx].box_root);
                        hide_mesh(&mut self.boxing_traps[t_idx].accordion);
                        hide_node(&mut self.boxing_traps[t_idx].glove);
                        continue;
                    }
                    self.boxing_traps[t_idx].phase = BoxingTrapPhase::Punching { elapsed_secs };
                    let pos = self.boxing_traps[t_idx].pos;
                    let tfwd = self.boxing_traps[t_idx].fwd;
                    let reach = self.boxing_traps[t_idx].punch_reach_m;
                    let ext = compute_boxing_glove_extension_m(elapsed_secs, reach);
                    let start = pos + Vector3::new(0.0, 0.65, 0.0);
                    let tip = start + tfwd * ext;
                    update_beam_mesh(&mut self.boxing_traps[t_idx].accordion, start, tip, 0.22);
                    if self.boxing_traps[t_idx].glove.is_instance_valid() {
                        let yaw = tfwd.x.atan2(tfwd.z);
                        let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
                        self.boxing_traps[t_idx]
                            .glove
                            .set_global_transform(Transform3D::new(basis, tip));
                        self.boxing_traps[t_idx].glove.set_visible(true);
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // 145..150 Hand part 2 (Maestro Baton, Party Drone, Paint Roller, Titan Slingshot, Chaos Snowglobe)
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn trigger_maestro_symphony(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        radius_m: f32,
        max_targets: usize,
        slam_power_mps: f32,
        ferret: &mut FerretAgent,
        props: &PropWorld,
        npcs: &NpcWorld,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        juice: &mut WorldVfxJuice,
    ) {
        let cap = max_targets.clamp(1, MAESTRO_MAX_TARGETS);
        let safe_r = radius_m.clamp(6.0, 22.0);
        let r_sq = safe_r * safe_r;

        // Stack-only insertion-sorted top-K nearest targets (zero heap allocations).
        let mut best: [(f32, Option<TrackedTarget>); MAESTRO_MAX_TARGETS] =
            [(f32::INFINITY, None); MAESTRO_MAX_TARGETS];
        let mut count = 0_usize;

        for npc in &npcs.npcs {
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let d_sq = (npc.current_pos() - fpos).length_squared();
            if d_sq <= r_sq {
                insert_nearest_tracked(
                    &mut best,
                    &mut count,
                    cap,
                    d_sq,
                    TrackedTarget::Npc(npc.id),
                );
            }
        }
        for p in &props.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let d_sq = (p.body.get_global_position() - fpos).length_squared();
            if d_sq <= r_sq {
                insert_nearest_tracked(
                    &mut best,
                    &mut count,
                    cap,
                    d_sq,
                    TrackedTarget::Prop(p.rid_id),
                );
            }
        }

        self.maestro_targets = [None; MAESTRO_MAX_TARGETS];
        for i in 0..count {
            self.maestro_targets[i] = best[i].1;
        }
        self.maestro_target_len = count;
        self.maestro_slam_power_mps = slam_power_mps.clamp(14.0, 36.0);
        self.maestro_mote_accum_secs = 0.0;
        self.maestro_harp_accum_secs = 0.0;
        self.maestro_active = true;
        self.update_maestro_staff_visuals(true, fpos, fwd);

        let stage = fpos + fwd * 4.5 + Vector3::new(0.0, 2.6, 0.0);
        ferret.spawn_burst(stage, 18, Color::from_rgb(1.0, 0.84, 0.24), 7.2, 0.14);
        juice.emit_burst(
            stage,
            ParticleStyle::FloatingGlow,
            26,
            Color::from_rgb(1.0, 0.86, 0.28),
            7.8,
            0.16,
            2.6,
        );
        juice.spawn_light_flash(stage, Color::from_rgb(1.0, 0.84, 0.26), 5.4, 14.0, 0.34);
        audio.play(SfxKind::OrchestraHarp, 0.0, -1.0);
        camera.add_shake(0.20);
        camera.add_fov_punch(5.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_maestro_symphony(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.maestro_just_crescendo && self.maestro_active {
            self.maestro_active = false;
            self.update_maestro_staff_visuals(false, fpos, fwd);

            let slam_pt = fpos + fwd * 11.0 + Vector3::new(0.0, 0.65, 0.0);
            let mut p_hits = 0_usize;
            let mut n_buf = [(None, false); 16];
            let mut n_len = 0_usize;
            let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
                npcs.active_ragdoll_count(),
                npcs.is_time_frozen(),
                MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
            );

            for i in 0..self.maestro_target_len {
                let Some(target) = self.maestro_targets[i] else {
                    continue;
                };
                match target {
                    TrackedTarget::Prop(rid) => {
                        if let Some(ppos) = props.prop_pos_by_rid_id(rid) {
                            let dir = (slam_pt - ppos).normalized_or_zero();
                            let raw =
                                dir * self.maestro_slam_power_mps + Vector3::new(0.0, 3.2, 0.0);
                            let vel = arr_to_vec3(clamp_vec3_len(
                                [raw.x, raw.y, raw.z],
                                PROP_MAX_SPEED_MPS,
                            ));
                            if props.slam_prop_by_rid_id(rid, vel, queue) {
                                p_hits += 1;
                            }
                        }
                    }
                    TrackedTarget::Npc(nid) => {
                        let already_rag = npcs.npc_is_ragdolled(nid);
                        if !already_rag && new_ragdoll_budget == 0 {
                            continue;
                        }
                        if let Some(npos) = npcs.npc_current_pos(nid) {
                            let dir = (slam_pt - npos).normalized_or_zero();
                            let raw =
                                dir * self.maestro_slam_power_mps + Vector3::new(0.0, 3.4, 0.0);
                            let vel = arr_to_vec3(clamp_vec3_len(
                                [raw.x, raw.y, raw.z],
                                RAGDOLL_MAX_SPEED_MPS,
                            ));
                            if n_len < n_buf.len()
                                && let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, vel, queue)
                            {
                                if !already_rag {
                                    new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                                }
                                n_buf[n_len] = hit;
                                n_len += 1;
                            }
                        }
                    }
                }
            }

            // Secondary crescendo impact burst at the convergence point.
            let extra_p = props.apply_radial_impulse_with_freeze(
                slam_pt,
                5.5,
                self.maestro_slam_power_mps * 0.72,
                queue,
            );
            let (extra_n, extra_n_len) = self.radial_ragdoll_npcs_zero_alloc(
                slam_pt,
                5.5,
                self.maestro_slam_power_mps * 0.68,
                npcs,
                queue,
            );
            for item in extra_n.iter().take(extra_n_len) {
                if n_len < n_buf.len() {
                    n_buf[n_len] = *item;
                    n_len += 1;
                }
            }

            self.maestro_targets = [None; MAESTRO_MAX_TARGETS];
            self.maestro_target_len = 0;

            ferret.spawn_burst(slam_pt, 24, Color::from_rgb(1.0, 0.84, 0.22), 9.6, 0.18);
            juice.spawn_impact_shockwave(slam_pt, VFX_COLOR_SLOT_GOLD, 9.5, 0.56, true);
            juice.emit_confetti(slam_pt, 38, 10.2);
            juice.emit_burst(
                slam_pt,
                ParticleStyle::Spark,
                28,
                Color::from_rgb(1.0, 0.88, 0.26),
                11.2,
                0.17,
                2.8,
            );
            juice.spawn_light_flash(slam_pt, Color::from_rgb(1.0, 0.86, 0.26), 8.0, 17.0, 0.42);
            juice.trigger_hitstop(0.045);
            juice.trigger_screen_flash(0.38, [1.0, 0.88, 0.30]);
            audio.play(SfxKind::OrchestraHarp, 0.32, -0.5);
            audio.play(SfxKind::CannonBoom, 0.08, -1.5);
            camera.add_shake(0.48);
            camera.add_fov_punch(7.5);
            report_hits(
                p_hits + extra_p,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "MAESTRO CRESCENDO SLAM!",
            );
            return;
        }

        if !outcome.maestro_active {
            if self.maestro_active {
                self.maestro_active = false;
                self.maestro_targets = [None; MAESTRO_MAX_TARGETS];
                self.maestro_target_len = 0;
                self.update_maestro_staff_visuals(false, fpos, fwd);
            }
            return;
        }

        if !self.maestro_active {
            return;
        }
        self.update_maestro_staff_visuals(true, fpos, fwd);

        if world_dt > 0.0 && self.maestro_target_len > 0 {
            let center_arr = [fpos.x, fpos.y, fpos.z];
            let fwd_arr = [fwd.x, fwd.y, fwd.z];
            let total = self.maestro_target_len;
            for i in 0..total {
                let Some(target) = self.maestro_targets[i] else {
                    continue;
                };
                let slot_pos = arr_to_vec3(compute_maestro_staff_slot(
                    center_arr,
                    fwd_arr,
                    i,
                    total,
                    self.vfx_time_secs,
                ));
                match target {
                    TrackedTarget::Prop(rid) => {
                        let _hovered = props.hover_prop_by_rid_id(rid, slot_pos, 11.5);
                    }
                    TrackedTarget::Npc(nid) => {
                        let _hovered = npcs.hover_npc_by_id(nid, slot_pos, 11.5);
                    }
                }
            }
        }

        self.maestro_mote_accum_secs += safe_dt;
        if self.maestro_mote_accum_secs >= MAESTRO_MOTE_INTERVAL_SECS {
            self.maestro_mote_accum_secs = 0.0;
            let mote_pos = fpos + fwd * 5.0 + Vector3::new(0.0, 3.0, 0.0);
            juice.emit_burst(
                mote_pos,
                ParticleStyle::FloatingGlow,
                7,
                Color::from_rgb(1.0, 0.88, 0.30),
                4.8,
                0.13,
                2.4,
            );
        }

        self.maestro_harp_accum_secs += safe_dt;
        if self.maestro_harp_accum_secs >= MAESTRO_HARP_INTERVAL_SECS {
            self.maestro_harp_accum_secs = 0.0;
            let pitch = ((self.vfx_time_secs * 0.35).sin() * 0.16).clamp(-0.2, 0.25);
            audio.play(SfxKind::OrchestraHarp, pitch, -4.0);
        }
    }

    fn update_maestro_staff_visuals(&mut self, visible: bool, fpos: Vector3, fwd: Vector3) {
        if !visible {
            for line in &mut self.maestro_lines {
                hide_mesh(line);
            }
            return;
        }
        let yaw = fwd.x.atan2(fwd.z);
        let stage_base = fpos + fwd * 5.1;
        for (i, line) in self.maestro_lines.iter_mut().enumerate() {
            if !line.is_instance_valid() {
                continue;
            }
            let wave = (self.vfx_time_secs * 4.2 - (i as f32) * 0.55).sin() * 0.24;
            let pos = stage_base + Vector3::new(0.0, 2.15 + (i as f32) * 0.55 + wave, 0.0);
            let roll = (self.vfx_time_secs * 3.0 + (i as f32) * 0.4).sin() * 0.06;
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, roll))
                .scaled(Vector3::new(10.5, 0.08, 0.12));
            line.set_global_transform(Transform3D::new(basis, pos));
            line.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_party_drone(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        active: bool,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !active {
            if self.drone_active {
                self.drone_active = false;
                self.drone_dart_target = None;
                self.drone_hold_secs = 0.0;
                self.drone_spotlight_secs = 0.0;
                self.update_party_drone_visuals(false);
            }
            return;
        }
        self.drone_active = true;
        self.drone_spotlight_secs = (self.drone_spotlight_secs - safe_dt).max(0.0);

        let orbit_goal = arr_to_vec3(compute_party_drone_orbit_pos(
            [fpos.x, fpos.y, fpos.z],
            self.drone_orbit_radius_m,
            self.vfx_time_secs,
        ));

        if world_dt > 0.0 {
            if self.drone_hold_secs > 0.0 {
                self.drone_hold_secs = (self.drone_hold_secs - world_dt).max(0.0);
                if self.drone_hold_secs <= 0.0 {
                    self.drone_dart_target = None;
                }
            } else {
                self.drone_dart_accum_secs += world_dt;
                if self.drone_dart_accum_secs >= self.drone_dart_interval_secs {
                    self.drone_dart_accum_secs = 0.0;
                    if let Some((_, tpos)) =
                        find_nearest_world_target(fpos, self.drone_dart_range_m, props, npcs)
                    {
                        self.drone_dart_target = Some(tpos + Vector3::new(0.0, 2.35, 0.0));
                        self.drone_hold_secs = PARTY_DRONE_HOLD_SECS;
                        self.drone_spotlight_secs = PARTY_DRONE_SPOTLIGHT_SECS;

                        let p_hits = props.apply_radial_impulse_with_freeze(
                            tpos,
                            3.6,
                            self.drone_pop_power_mps,
                            queue,
                        );
                        let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
                            tpos,
                            3.6,
                            self.drone_pop_power_mps * 0.85,
                            npcs,
                            queue,
                        );
                        let _dancers = npcs.trigger_disco_in_radius(tpos, 5.2, 2.2);

                        let pop_pos = tpos + Vector3::new(0.0, 0.65, 0.0);
                        ferret.spawn_burst(
                            pop_pos,
                            12,
                            Color::from_rgb(1.0, 0.34, 0.90),
                            7.0,
                            0.14,
                        );
                        juice.emit_confetti(pop_pos, 24, 8.6);
                        juice.spawn_impact_shockwave(tpos, VFX_COLOR_SLOT_DISCO, 4.5, 0.36, false);
                        juice.spawn_light_flash(
                            tpos + Vector3::new(0.0, 1.5, 0.0),
                            Color::from_rgb(1.0, 0.36, 0.94),
                            5.8,
                            12.5,
                            0.30,
                        );
                        audio.play(SfxKind::PinataBurst, 0.14, -2.5);
                        audio.play(SfxKind::DiscoGroove, 0.18, -4.5);
                        report_hits(
                            p_hits,
                            &n_buf[..n_len],
                            chaos_mult,
                            chaos,
                            activities,
                            audio,
                            nearest_landmark,
                            "PARTY DRONE SPOTLIGHT POP!",
                        );
                    }
                }
            }
        }

        let goal = self.drone_dart_target.unwrap_or(orbit_goal);
        let follow = (1.0 - (-11.0 * safe_dt).exp()).clamp(0.0, 1.0);
        self.drone_pos = self.drone_pos.lerp(goal, follow);
        self.update_party_drone_visuals(true);
    }

    fn update_party_drone_visuals(&mut self, visible: bool) {
        if !visible {
            hide_node(&mut self.drone_root);
            hide_mesh(&mut self.drone_spotlight);
            return;
        }
        if self.drone_root.is_instance_valid() {
            let yaw = self.vfx_time_secs * 6.5;
            let tilt = (self.vfx_time_secs * 5.0).sin() * 0.14;
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(tilt, yaw, tilt * 0.7));
            self.drone_root
                .set_global_transform(Transform3D::new(basis, self.drone_pos));
            self.drone_root.set_visible(true);
        }
        if self.drone_spotlight_secs > 0.0 {
            if self.drone_spotlight.is_instance_valid() {
                let fade = (self.drone_spotlight_secs / PARTY_DRONE_SPOTLIGHT_SECS).clamp(0.2, 1.0);
                let cone_pos = self.drone_pos - Vector3::new(0.0, 1.45, 0.0);
                self.drone_spotlight.set_global_position(cone_pos);
                self.drone_spotlight.set_rotation(Vector3::ZERO);
                self.drone_spotlight
                    .set_scale(Vector3::new(2.4 * fade, 2.8, 2.4 * fade));
                self.drone_spotlight.set_visible(true);
            }
        } else {
            hide_mesh(&mut self.drone_spotlight);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_paint_strip(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        place_dist_m: f32,
        strip_length_m: f32,
        strip_width_m: f32,
        lifetime_secs: f32,
        bounce_y_mps: f32,
        ferret_boost_mps: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let idx = select_pack4b_pool_slot(&self.paint_strips, |s| !s.active, |s| s.spawn_order);
        let ord = self.alloc_order();
        let len = strip_length_m.clamp(4.0, 12.0);
        let width = strip_width_m.clamp(1.6, 4.5);
        let raw = fpos + fwd * (place_dist_m.clamp(1.2, 5.0) + len * 0.35);
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let center = Vector3::new(raw.x, gy + 0.04, raw.z);
        let yaw = fwd.x.atan2(fwd.z);

        let slot = &mut self.paint_strips[idx];
        slot.active = true;
        slot.center = center;
        slot.fwd = fwd;
        slot.right = right;
        slot.length_m = len;
        slot.width_m = width;
        slot.bounce_y_mps = bounce_y_mps.clamp(10.0, 26.0);
        slot.ferret_boost_mps = ferret_boost_mps.clamp(12.0, ABILITY_MAX_FERRET_SPEED_MPS);
        slot.remaining_secs = lifetime_secs.clamp(5.0, 22.0);
        slot.ferret_cd_secs = 0.0;
        slot.pulse_cd_secs = 0.06;
        slot.spawn_order = ord;

        if slot.root.is_instance_valid() {
            let sx = width / ABILITY_PAINT_STRIP_WIDTH_M;
            let sz = len / ABILITY_PAINT_STRIP_LENGTH_M;
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0))
                .scaled(Vector3::new(sx, 1.0, sz));
            slot.root
                .set_global_transform(Transform3D::new(basis, center));
            slot.root.set_visible(true);
        }

        let burst = center + Vector3::new(0.0, 0.35, 0.0);
        ferret.spawn_burst(burst, 16, Color::from_rgb(0.98, 0.24, 0.84), 7.2, 0.14);
        juice.emit_burst(
            burst,
            ParticleStyle::Splash,
            24,
            Color::from_rgb(0.98, 0.24, 0.84),
            8.4,
            0.16,
            2.4,
        );
        juice.spawn_light_flash(burst, Color::from_rgb(0.98, 0.28, 0.86), 5.0, 11.5, 0.28);
        audio.play(SfxKind::PaintballSplat, -0.06, -1.5);
        camera.add_shake(0.18);
        camera.add_fov_punch(4.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_paint_strips(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        fpos: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.paint_strips.iter().any(|s| s.active) {
            return;
        }
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        let f_arr = [fpos.x, fpos.y, fpos.z];
        for s_idx in 0..PAINT_STRIP_POOL_CAP {
            if !self.paint_strips[s_idx].active {
                continue;
            }
            self.paint_strips[s_idx].ferret_cd_secs =
                (self.paint_strips[s_idx].ferret_cd_secs - safe_dt).max(0.0);
            if world_dt > 0.0 {
                self.paint_strips[s_idx].remaining_secs =
                    (self.paint_strips[s_idx].remaining_secs - world_dt).max(0.0);
                if self.paint_strips[s_idx].remaining_secs <= 0.0 {
                    self.paint_strips[s_idx].active = false;
                    hide_node(&mut self.paint_strips[s_idx].root);
                    continue;
                }
            }

            let center = self.paint_strips[s_idx].center;
            let sfwd = self.paint_strips[s_idx].fwd;
            let sright = self.paint_strips[s_idx].right;
            let half_len = self.paint_strips[s_idx].length_m * 0.5;
            let half_w = self.paint_strips[s_idx].width_m * 0.55;
            let bounce_y = self.paint_strips[s_idx].bounce_y_mps;
            let boost_spd = self.paint_strips[s_idx].ferret_boost_mps;
            let c_arr = [center.x, center.y, center.z];
            let f_dir = [sfwd.x, sfwd.y, sfwd.z];
            let r_dir = [sright.x, sright.y, sright.z];

            if self.paint_strips[s_idx].ferret_cd_secs <= 0.0
                && point_in_oriented_strip(c_arr, f_dir, r_dir, half_len, half_w, -0.5, 1.8, f_arr)
            {
                self.paint_strips[s_idx].ferret_cd_secs = PAINT_STRIP_FERRET_CD_SECS;
                let boost = arr_to_vec3(clamp_vec3_len(
                    [sfwd.x * boost_spd, 10.5, sfwd.z * boost_spd],
                    ABILITY_MAX_FERRET_SPEED_MPS,
                ));
                apply_ferret_velocity(ferret, boost, false);
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_DISCO, 0.28);
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 0.25, 0.0),
                    ParticleStyle::Splash,
                    16,
                    Color::from_rgb(0.98, 0.24, 0.84),
                    7.6,
                    0.14,
                    2.4,
                );
                audio.play(SfxKind::BoingSpring, 0.20, -1.5);
                camera.add_shake(0.20);
                camera.add_fov_punch(5.5);
                let pts = scale_points(55, chaos_mult);
                chaos.award_stunt("BOUNCE-PAINT TURBO!", pts, Some(nearest_landmark));
            }

            if world_dt <= 0.0 {
                continue;
            }
            self.paint_strips[s_idx].pulse_cd_secs =
                (self.paint_strips[s_idx].pulse_cd_secs - world_dt).max(0.0);
            if self.paint_strips[s_idx].pulse_cd_secs > 0.0 {
                continue;
            }
            self.paint_strips[s_idx].pulse_cd_secs = PAINT_STRIP_PULSE_INTERVAL_SECS;

            self.scratch_props.clear();
            for p in &props.props {
                if self.scratch_props.len() >= SCRATCH_CAP {
                    break;
                }
                if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                    continue;
                }
                let pp = p.body.get_global_position();
                if point_in_oriented_strip(
                    c_arr,
                    f_dir,
                    r_dir,
                    half_len,
                    half_w,
                    -0.4,
                    1.9,
                    [pp.x, pp.y, pp.z],
                ) {
                    self.scratch_props.push(p.rid_id);
                }
            }
            let mut p_hits = 0_usize;
            for k in 0..self.scratch_props.len() {
                let rid = self.scratch_props[k];
                let _bouncy = props.apply_rubber_chicken_bounce_prop(rid, 6.0);
                let kick = arr_to_vec3(clamp_vec3_len(
                    [sfwd.x * 7.2, bounce_y, sfwd.z * 7.2],
                    PROP_MAX_SPEED_MPS,
                ));
                if props.slam_prop_by_rid_id(rid, kick, queue) {
                    p_hits += 1;
                }
            }

            self.scratch_npcs.clear();
            for npc in &npcs.npcs {
                if self.scratch_npcs.len() >= 12 {
                    break;
                }
                if npc.is_grabbed() || npc.pinned_by_mjolnir {
                    continue;
                }
                let np = npc.current_pos();
                if point_in_oriented_strip(
                    c_arr,
                    f_dir,
                    r_dir,
                    half_len,
                    half_w,
                    -0.4,
                    2.0,
                    [np.x, np.y, np.z],
                ) {
                    self.scratch_npcs.push(npc.id);
                }
            }
            let mut n_buf = [(None, false); 12];
            let mut n_len = 0_usize;
            for k in 0..self.scratch_npcs.len() {
                let nid = self.scratch_npcs[k];
                let _bouncy = npcs.apply_rubber_chicken_bounce_npc(nid, 6.0);
                let already_rag = npcs.npc_is_ragdolled(nid);
                if !already_rag && new_ragdoll_budget == 0 {
                    continue;
                }
                let kick = arr_to_vec3(clamp_vec3_len(
                    [sfwd.x * 6.4, bounce_y, sfwd.z * 6.4],
                    RAGDOLL_MAX_SPEED_MPS,
                ));
                if n_len < n_buf.len()
                    && let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, kick, queue)
                {
                    if !already_rag {
                        new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                    }
                    n_buf[n_len] = hit;
                    n_len += 1;
                }
            }

            if p_hits > 0 || n_len > 0 {
                let fx = center + Vector3::new(0.0, 0.35, 0.0);
                ferret.spawn_burst(fx, 10, Color::from_rgb(0.98, 0.24, 0.84), 6.5, 0.14);
                juice.emit_burst(
                    fx,
                    ParticleStyle::Splash,
                    16,
                    Color::from_rgb(0.98, 0.26, 0.86),
                    7.8,
                    0.15,
                    2.3,
                );
                juice.spawn_impact_shockwave(fx, VFX_COLOR_SLOT_PURPLE, 4.4, 0.36, false);
                audio.play(SfxKind::BoingSpring, 0.14, -2.5);
                report_hits(
                    p_hits,
                    &n_buf[..n_len],
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "RUBBER-PAINT SUPERBOUNCE!",
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_titan_slingshot(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        right: Vector3,
        place_dist_m: f32,
        load_delay_secs: f32,
        gather_radius_m: f32,
        launch_speed_mps: f32,
        launch_up_mps: f32,
        ferret: &mut FerretAgent,
        props: &PropWorld,
        npcs: &NpcWorld,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        juice: &mut WorldVfxJuice,
    ) {
        let raw = fpos + fwd * place_dist_m.clamp(1.6, 5.5);
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let origin = Vector3::new(raw.x, gy, raw.z);
        let yaw = fwd.x.atan2(fwd.z);

        let target =
            find_nearest_world_target(origin, gather_radius_m.clamp(4.0, 14.0), props, npcs)
                .map(|(t, _)| t);

        self.slingshot_origin = origin;
        self.slingshot_fwd = fwd;
        self.slingshot_right = right;
        self.slingshot_launch_speed_mps =
            launch_speed_mps.clamp(16.0, ABILITY_MAX_PROP_IMPULSE_MPS);
        self.slingshot_launch_up_mps = launch_up_mps.clamp(10.0, 26.0);
        self.slingshot_smoke_accum_secs = 0.0;
        self.slingshot_phase = SlingshotPhase::Loading {
            elapsed_secs: 0.0,
            load_delay_secs: load_delay_secs.clamp(0.35, 1.4),
            target,
        };

        if self.slingshot_root.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
            self.slingshot_root
                .set_global_transform(Transform3D::new(basis, origin));
            self.slingshot_root.set_visible(true);
        }
        let rest_pouch = origin + Vector3::new(0.0, 1.48, 0.0);
        self.update_slingshot_pouch_visuals(true, rest_pouch);

        ferret.spawn_burst(
            origin + Vector3::new(0.0, 0.65, 0.0),
            12,
            Color::from_rgb(0.86, 0.56, 0.24),
            6.0,
            0.14,
        );
        juice.emit_burst(
            origin + Vector3::new(0.0, 0.55, 0.0),
            ParticleStyle::Smoke,
            12,
            Color::from_rgb(0.86, 0.72, 0.46),
            5.2,
            0.20,
            1.1,
        );
        audio.play(SfxKind::WoodCrash, -0.10, -2.0);
        camera.add_shake(0.18);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_titan_slingshot(
        &mut self,
        world_dt: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        match self.slingshot_phase {
            SlingshotPhase::Inactive => {}
            SlingshotPhase::Loading {
                mut elapsed_secs,
                load_delay_secs,
                target,
            } => {
                elapsed_secs += world_dt;
                let pull_m = compute_slingshot_pouch_pull_m(elapsed_secs, load_delay_secs);
                let pouch_pos = self.slingshot_origin + Vector3::new(0.0, 1.48, 0.0)
                    - self.slingshot_fwd * pull_m;
                self.update_slingshot_pouch_visuals(true, pouch_pos);

                if let Some(t) = target {
                    match t {
                        TrackedTarget::Prop(rid) => {
                            let _h = props.hover_prop_by_rid_id(rid, pouch_pos, 15.0);
                        }
                        TrackedTarget::Npc(nid) => {
                            let _h = npcs.hover_npc_by_id(nid, pouch_pos, 15.0);
                        }
                    }
                }

                if elapsed_secs >= load_delay_secs {
                    let launch_vel = arr_to_vec3(clamp_vec3_len(
                        [
                            self.slingshot_fwd.x * self.slingshot_launch_speed_mps,
                            self.slingshot_launch_up_mps,
                            self.slingshot_fwd.z * self.slingshot_launch_speed_mps,
                        ],
                        ABILITY_MAX_PROP_IMPULSE_MPS,
                    ));
                    let mut p_hits = 0_usize;
                    let mut n_buf = [(None, false); 1];
                    let mut n_len = 0_usize;
                    if let Some(t) = target {
                        match t {
                            TrackedTarget::Prop(rid) => {
                                if props.slam_prop_by_rid_id(rid, launch_vel, queue) {
                                    p_hits = 1;
                                }
                            }
                            TrackedTarget::Npc(nid) => {
                                if let Some(hit) =
                                    npcs.queue_or_ragdoll_npc_by_id(nid, launch_vel, queue)
                                {
                                    n_buf[0] = hit;
                                    n_len = 1;
                                }
                            }
                        }
                    }

                    let launch_origin = self.slingshot_origin
                        + Vector3::new(0.0, 1.48, 0.0)
                        + self.slingshot_fwd * 0.5;
                    self.update_slingshot_pouch_visuals(true, launch_origin);
                    ferret.spawn_burst(
                        launch_origin,
                        18,
                        Color::from_rgb(1.0, 0.72, 0.22),
                        8.4,
                        0.15,
                    );
                    juice.emit_directional(
                        launch_origin,
                        launch_vel.normalized_or_zero(),
                        0.28,
                        ParticleStyle::Smoke,
                        18,
                        Color::from_rgb(0.96, 0.88, 0.72),
                        10.5,
                        0.22,
                        1.4,
                    );
                    juice.spawn_light_flash(
                        launch_origin,
                        Color::from_rgb(1.0, 0.74, 0.24),
                        5.2,
                        12.0,
                        0.26,
                    );
                    audio.play(SfxKind::SlingshotTwang, 0.0, -0.5);
                    camera.add_shake(0.34);
                    camera.add_fov_punch(6.5);
                    if p_hits > 0 || n_len > 0 {
                        report_hits(
                            p_hits,
                            &n_buf[..n_len],
                            chaos_mult,
                            chaos,
                            activities,
                            audio,
                            nearest_landmark,
                            "TITAN SLINGSHOT SKY TWANG!",
                        );
                    }
                    self.slingshot_phase = SlingshotPhase::Flying {
                        target,
                        pos: launch_origin,
                        vel: launch_vel,
                        elapsed_secs: 0.0,
                    };
                } else {
                    self.slingshot_phase = SlingshotPhase::Loading {
                        elapsed_secs,
                        load_delay_secs,
                        target,
                    };
                }
            }
            SlingshotPhase::Flying {
                target,
                mut pos,
                mut vel,
                mut elapsed_secs,
            } => {
                elapsed_secs += world_dt;
                if elapsed_secs > 0.65 {
                    hide_node(&mut self.slingshot_root);
                    self.update_slingshot_pouch_visuals(false, pos);
                }

                vel.y -= SLINGSHOT_GRAVITY_MPS2 * world_dt;
                pos += vel * world_dt;
                if let Some(t) = target
                    && let Some(tp) = self.resolve_target_pos(t, props, npcs)
                {
                    pos = tp;
                }

                self.slingshot_smoke_accum_secs += world_dt;
                if self.slingshot_smoke_accum_secs >= SLINGSHOT_SMOKE_INTERVAL_SECS {
                    self.slingshot_smoke_accum_secs = 0.0;
                    juice.emit_burst(
                        pos,
                        ParticleStyle::Smoke,
                        5,
                        Color::from_rgb(0.95, 0.90, 0.78),
                        3.8,
                        0.22,
                        1.2,
                    );
                }

                let gy = map.height(pos.x, pos.z) + 0.55;
                if (elapsed_secs >= 0.28 && pos.y <= gy)
                    || elapsed_secs >= SLINGSHOT_MAX_FLIGHT_SECS
                {
                    let land_pos = Vector3::new(pos.x, map.height(pos.x, pos.z) + 0.35, pos.z);
                    self.slingshot_phase = SlingshotPhase::Inactive;
                    hide_node(&mut self.slingshot_root);
                    self.update_slingshot_pouch_visuals(false, land_pos);

                    let p_hits = props.apply_radial_impulse_with_freeze(land_pos, 7.5, 25.0, queue);
                    let (n_buf, n_len) =
                        self.radial_ragdoll_npcs_zero_alloc(land_pos, 7.5, 24.0, npcs, queue);
                    ferret.spawn_burst(land_pos, 22, Color::from_rgb(1.0, 0.68, 0.20), 9.0, 0.18);
                    juice.spawn_impact_shockwave(land_pos, VFX_COLOR_SLOT_GOLD, 8.2, 0.50, true);
                    juice.emit_burst(
                        land_pos,
                        ParticleStyle::Smoke,
                        24,
                        Color::from_rgb(0.88, 0.76, 0.52),
                        8.8,
                        0.26,
                        1.4,
                    );
                    juice.emit_burst(
                        land_pos,
                        ParticleStyle::Spark,
                        22,
                        Color::from_rgb(1.0, 0.76, 0.22),
                        10.2,
                        0.16,
                        2.5,
                    );
                    juice.spawn_light_flash(
                        land_pos,
                        Color::from_rgb(1.0, 0.74, 0.22),
                        6.8,
                        15.0,
                        0.36,
                    );
                    audio.play(SfxKind::CannonBoom, 0.06, -1.0);
                    camera.add_shake(0.40);
                    camera.add_fov_punch(5.5);
                    report_hits(
                        p_hits,
                        &n_buf[..n_len],
                        chaos_mult,
                        chaos,
                        activities,
                        audio,
                        nearest_landmark,
                        "TITAN SLINGSHOT IMPACT!",
                    );
                } else {
                    self.slingshot_phase = SlingshotPhase::Flying {
                        target,
                        pos,
                        vel,
                        elapsed_secs,
                    };
                }
            }
        }
    }

    fn update_slingshot_pouch_visuals(&mut self, visible: bool, pouch_pos: Vector3) {
        if !visible {
            hide_mesh(&mut self.slingshot_band_l);
            hide_mesh(&mut self.slingshot_band_r);
            hide_mesh(&mut self.slingshot_pouch);
            return;
        }
        let prong_l =
            self.slingshot_origin + Vector3::new(0.0, 2.05, 0.0) - self.slingshot_right * 0.92;
        let prong_r =
            self.slingshot_origin + Vector3::new(0.0, 2.05, 0.0) + self.slingshot_right * 0.92;
        update_beam_mesh(&mut self.slingshot_band_l, prong_l, pouch_pos, 0.11);
        update_beam_mesh(&mut self.slingshot_band_r, prong_r, pouch_pos, 0.11);
        if self.slingshot_pouch.is_instance_valid() {
            let yaw = self.slingshot_fwd.x.atan2(self.slingshot_fwd.z);
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0))
                .scaled(Vector3::new(0.55, 0.42, 0.24));
            self.slingshot_pouch
                .set_global_transform(Transform3D::new(basis, pouch_pos));
            self.slingshot_pouch.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_snowglobe(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.snowglobe_just_popped {
            let raw_c = arr_to_vec3(outcome.snowglobe_center_m);
            let center = if raw_c.length_squared() > 0.01 {
                raw_c
            } else {
                self.snowglobe_center
            };
            self.snowglobe_active = false;
            self.update_snowglobe_visuals(false);

            let p_hits = props.apply_radial_impulse_with_freeze(
                center,
                self.snowglobe_radius_m,
                self.snowglobe_chime_pop_mps,
                queue,
            );
            let (n_buf, n_len) = self.radial_ragdoll_npcs_zero_alloc(
                center,
                self.snowglobe_radius_m,
                self.snowglobe_chime_pop_mps,
                npcs,
                queue,
            );
            let burst_pos = center + Vector3::new(0.0, 1.4, 0.0);
            ferret.spawn_burst(burst_pos, 26, Color::from_rgb(0.84, 0.96, 1.0), 9.6, 0.18);
            juice.spawn_impact_shockwave(
                burst_pos,
                VFX_COLOR_SLOT_CYAN,
                self.snowglobe_radius_m,
                0.62,
                true,
            );
            juice.emit_confetti(burst_pos, 46, 10.6);
            juice.emit_burst(
                burst_pos,
                ParticleStyle::FloatingGlow,
                36,
                Color::from_rgb(0.88, 0.98, 1.0),
                10.5,
                0.18,
                2.8,
            );
            juice.spawn_light_flash(burst_pos, Color::from_rgb(0.76, 0.96, 1.0), 8.2, 18.0, 0.44);
            juice.trigger_hitstop(0.045);
            juice.trigger_screen_flash(0.42, [0.78, 0.96, 1.0]);
            audio.play(SfxKind::SnowglobeChime, 0.24, -0.5);
            audio.play(SfxKind::GlassShatter, 0.12, -1.5);
            camera.add_shake(0.48);
            camera.add_fov_punch(7.5);
            report_hits(
                p_hits,
                &n_buf[..n_len],
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "SNOWGLOBE CRYSTAL SHATTER!",
            );
            return;
        }

        if !outcome.snowglobe_active {
            if self.snowglobe_active {
                self.snowglobe_active = false;
                self.update_snowglobe_visuals(false);
            }
            return;
        }

        self.snowglobe_active = true;
        let raw_c = arr_to_vec3(outcome.snowglobe_center_m);
        if raw_c.is_finite() && raw_c.length_squared() > 0.01 {
            self.snowglobe_center = raw_c;
        }
        self.update_snowglobe_visuals(true);

        self.snowglobe_shake_accum_secs += safe_dt;
        if self.snowglobe_shake_accum_secs >= SNOWGLOBE_SHAKE_INTERVAL_SECS {
            self.snowglobe_shake_accum_secs = 0.0;
            camera.add_shake(0.16);
        }

        self.snowglobe_flake_accum_secs += safe_dt;
        if self.snowglobe_flake_accum_secs >= SNOWGLOBE_FLAKE_INTERVAL_SECS {
            self.snowglobe_flake_accum_secs = 0.0;
            let ang = self.vfx_time_secs * 5.2;
            let r = self.snowglobe_radius_m * 0.48;
            let flake_pos = self.snowglobe_center
                + Vector3::new(ang.cos() * r, 2.2 + (ang * 1.4).sin() * 1.4, ang.sin() * r);
            juice.emit_burst(
                flake_pos,
                ParticleStyle::FloatingGlow,
                10,
                Color::from_rgb(0.90, 0.98, 1.0),
                6.2,
                0.15,
                2.6,
            );
        }

        if world_dt <= 0.0 {
            return;
        }
        let center_arr = [
            self.snowglobe_center.x,
            self.snowglobe_center.y,
            self.snowglobe_center.z,
        ];
        let r = self.snowglobe_radius_m;
        let r_sq = r * r;

        self.scratch_prop_poses.clear();
        for p in &props.props {
            if self.scratch_prop_poses.len() >= SCRATCH_CAP {
                break;
            }
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let ppos = p.body.get_global_position();
            if (ppos - self.snowglobe_center).length_squared() <= r_sq {
                self.scratch_prop_poses.push((p.rid_id, ppos));
            }
        }
        for i in 0..self.scratch_prop_poses.len() {
            let (rid, ppos) = self.scratch_prop_poses[i];
            if let Some(vel_arr) = compute_snowglobe_blizzard_vel(
                center_arr,
                [ppos.x, ppos.y, ppos.z],
                r,
                self.vfx_time_secs,
            ) {
                let goal = ppos + arr_to_vec3(vel_arr) * 0.35;
                let _hovered = props.hover_prop_by_rid_id(rid, goal, 8.5);
            }
        }

        self.scratch_npc_poses.clear();
        for npc in &npcs.npcs {
            if self.scratch_npc_poses.len() >= 16 {
                break;
            }
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let npos = npc.current_pos();
            if (npos - self.snowglobe_center).length_squared() <= r_sq {
                self.scratch_npc_poses.push((npc.id, npos));
            }
        }
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..self.scratch_npc_poses.len() {
            let (nid, npos) = self.scratch_npc_poses[i];
            let already_rag = npcs.npc_is_ragdolled(nid);
            if !already_rag && new_ragdoll_budget == 0 {
                continue;
            }
            if let Some(vel_arr) = compute_snowglobe_blizzard_vel(
                center_arr,
                [npos.x, npos.y, npos.z],
                r,
                self.vfx_time_secs,
            ) {
                let goal = npos + arr_to_vec3(vel_arr) * 0.35;
                if npcs.hover_npc_by_id(nid, goal, 8.5) && !already_rag {
                    new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                }
            }
        }
    }

    fn update_snowglobe_visuals(&mut self, visible: bool) {
        if !visible {
            hide_mesh(&mut self.snowglobe_dome);
            hide_mesh(&mut self.snowglobe_sheen);
            hide_mesh(&mut self.snowglobe_base);
            return;
        }
        let wobble_x = (self.vfx_time_secs * 14.0).sin() * 0.32;
        let wobble_z = (self.vfx_time_secs * 11.5).cos() * 0.28;
        let center = self.snowglobe_center + Vector3::new(wobble_x, 0.8, wobble_z);
        let diam = self.snowglobe_radius_m * 2.0;
        if self.snowglobe_dome.is_instance_valid() {
            self.snowglobe_dome.set_global_position(center);
            self.snowglobe_dome
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 0.8, 0.0));
            self.snowglobe_dome.set_scale(Vector3::splat(diam));
            self.snowglobe_dome.set_visible(true);
        }
        if self.snowglobe_sheen.is_instance_valid() {
            self.snowglobe_sheen.set_global_position(center);
            self.snowglobe_sheen
                .set_rotation(Vector3::new(0.0, -self.vfx_time_secs * 1.1, 0.0));
            self.snowglobe_sheen.set_scale(Vector3::splat(diam * 1.02));
            self.snowglobe_sheen.set_visible(true);
        }
        if self.snowglobe_base.is_instance_valid() {
            self.snowglobe_base
                .set_global_position(self.snowglobe_center + Vector3::new(0.0, 0.16, 0.0));
            self.snowglobe_base
                .set_scale(Vector3::new(diam * 0.96, 0.55, diam * 0.96));
            self.snowglobe_base.set_visible(true);
        }
    }

    // -----------------------------------------------------------------------
    // Shared zero-allocation physics sweep & target resolution helpers
    // -----------------------------------------------------------------------

    fn radial_ragdoll_npcs_zero_alloc(
        &mut self,
        center: Vector3,
        radius_m: f32,
        power_mps: f32,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
    ) -> ([(Option<LandmarkId>, bool); 16], usize) {
        let mut out = [(None, false); 16];
        let mut len = 0_usize;
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !power_mps.is_finite()
            || power_mps <= 0.0
        {
            return (out, 0);
        }
        let r_sq = radius_m * radius_m;
        self.scratch_npc_hits.clear();
        for (idx, npc) in npcs.npcs.iter().enumerate() {
            if self.scratch_npc_hits.len() >= out.len() {
                break;
            }
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let diff = npc.current_pos() - center;
            if diff.length_squared() <= r_sq {
                self.scratch_npc_hits.push(idx);
            }
        }
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..self.scratch_npc_hits.len() {
            let idx = self.scratch_npc_hits[i];
            if idx >= npcs.npcs.len() || len >= out.len() {
                continue;
            }
            let already_rag = npcs.npcs[idx].ragdoll.is_some();
            if !already_rag && new_ragdoll_budget == 0 {
                continue;
            }
            let nid = npcs.npcs[idx].id;
            let npos = npcs.npcs[idx].current_pos();
            let diff = npos - center;
            let dist = diff.length();
            let horiz = normalize_horiz_vec3(diff);
            let falloff = (1.0 - 0.55 * (dist / radius_m)).clamp(0.45, 1.0);
            let raw =
                horiz * (power_mps * falloff) + Vector3::new(0.0, power_mps * 0.44 * falloff, 0.0);
            let kick = arr_to_vec3(clamp_vec3_len([raw.x, raw.y, raw.z], RAGDOLL_MAX_SPEED_MPS));
            if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, kick, queue) {
                if !already_rag {
                    new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                }
                out[len] = hit;
                len += 1;
            }
        }
        (out, len)
    }

    #[allow(clippy::too_many_arguments)]
    fn beam_ragdoll_npcs_zero_alloc(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        power_mps: f32,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
    ) -> ([(Option<LandmarkId>, bool); 16], usize) {
        let mut out = [(None, false); 16];
        let mut len = 0_usize;
        if !origin.is_finite()
            || !dir.is_finite()
            || !range_m.is_finite()
            || range_m <= 0.0
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !power_mps.is_finite()
            || power_mps <= 0.0
        {
            return (out, 0);
        }
        let unit_dir = arr_to_vec3(normalize_vec3_arr([dir.x, dir.y, dir.z]));
        let r_sq = radius_m * radius_m;
        self.scratch_npc_hits.clear();
        for (idx, npc) in npcs.npcs.iter().enumerate() {
            if self.scratch_npc_hits.len() >= out.len() {
                break;
            }
            if npc.is_grabbed() || npc.pinned_by_mjolnir {
                continue;
            }
            let npos = npc.current_pos() + Vector3::new(0.0, 0.72, 0.0);
            let rel = npos - origin;
            let along = rel.dot(unit_dir);
            if along < -0.5 || along > range_m {
                continue;
            }
            let perp = rel - unit_dir * along;
            if perp.length_squared() <= r_sq {
                self.scratch_npc_hits.push(idx);
            }
        }
        let mut new_ragdoll_budget = compute_tick_new_ragdoll_budget(
            npcs.active_ragdoll_count(),
            npcs.is_time_frozen(),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO,
        );
        for i in 0..self.scratch_npc_hits.len() {
            let idx = self.scratch_npc_hits[i];
            if idx >= npcs.npcs.len() || len >= out.len() {
                continue;
            }
            let already_rag = npcs.npcs[idx].ragdoll.is_some();
            if !already_rag && new_ragdoll_budget == 0 {
                continue;
            }
            let nid = npcs.npcs[idx].id;
            let raw = unit_dir * power_mps + Vector3::new(0.0, power_mps * 0.42, 0.0);
            let kick = arr_to_vec3(clamp_vec3_len([raw.x, raw.y, raw.z], RAGDOLL_MAX_SPEED_MPS));
            if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(nid, kick, queue) {
                if !already_rag {
                    new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                }
                out[len] = hit;
                len += 1;
            }
        }
        (out, len)
    }

    fn find_cone_target_pack4b(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> Option<(TrackedTarget, Vector3)> {
        props.collect_props_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            4,
            &mut self.scratch_props,
        );
        npcs.collect_npcs_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            4,
            &mut self.scratch_npcs,
        );

        let mut best: Option<(TrackedTarget, Vector3, f32)> = None;
        for &nid in &self.scratch_npcs {
            if let Some(p) = npcs.npc_current_pos(nid) {
                let tp = p + Vector3::new(0.0, 0.72, 0.0);
                let d_sq = (tp - origin).length_squared();
                if best.is_none_or(|(_, _, bd)| d_sq < bd) {
                    best = Some((TrackedTarget::Npc(nid), tp, d_sq));
                }
            }
        }
        for &rid in &self.scratch_props {
            if let Some(p) = props.prop_pos_by_rid_id(rid) {
                let d_sq = (p - origin).length_squared();
                if best.is_none_or(|(_, _, bd)| d_sq < bd) {
                    best = Some((TrackedTarget::Prop(rid), p, d_sq));
                }
            }
        }
        best.map(|(t, p, _)| (t, p))
    }

    fn resolve_target_pos(
        &self,
        target: TrackedTarget,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> Option<Vector3> {
        match target {
            TrackedTarget::Prop(rid) => props.prop_pos_by_rid_id(rid),
            TrackedTarget::Npc(nid) => npcs
                .npc_current_pos(nid)
                .map(|p| p + Vector3::new(0.0, 0.72, 0.0)),
        }
    }
}

// ---------------------------------------------------------------------------
// Pooled 3D world-gizmo node builders (MeshCache + MaterialPalette + VfxShaderPalette only)
// ---------------------------------------------------------------------------

fn build_paintball_sentry_node(
    idx: usize,
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("PaintballSentry_{idx}"));
    root.set_visible(false);
    parent.add_child(&root);

    // Three splayed steel tripod legs + central collar.
    for leg_i in 0..3 {
        let ang = (leg_i as f32) * (TAU / 3.0);
        let (sa, ca) = ang.sin_cos();
        add_part_mesh(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.steel_dark,
            Vector3::new(sa * 0.36, 0.44, ca * 0.36),
            Vector3::new(ca * 0.36, 0.0, -sa * 0.36),
            Vector3::new(0.11, 0.96, 0.11),
        );
    }
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.90, 0.0),
        Vector3::ZERO,
        Vector3::new(0.42, 0.22, 0.42),
    );

    // Rotating turret head: swivels cleanly toward nearest target.
    let mut head = Node3D::new_alloc();
    head.set_name("TurretHead");
    head.set_position(Vector3::new(0.0, 1.05, 0.0));
    root.add_child(&head);

    add_part_mesh(
        &mut head,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.06, 0.0),
        Vector3::ZERO,
        Vector3::new(0.48, 0.34, 0.62),
    );
    // Horizontal rainbow paintball barrel extending along +Z.
    add_part_mesh(
        &mut head,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.06, 0.56),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.15, 0.78, 0.15),
    );
    add_part_shader_mesh(
        &mut head,
        &mesh_cache.torus_12x6,
        &vfx_shaders.ring_disco_rainbow,
        Vector3::new(0.0, 0.06, 0.92),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.24, 0.10, 0.24),
    );
    // Gravity-fed translucent paintball hopper atop the turret.
    add_part_mesh(
        &mut head,
        &mesh_cache.sphere_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.40, -0.05),
        Vector3::ZERO,
        Vector3::new(0.36, 0.34, 0.42),
    );
    add_part_mesh(
        &mut head,
        &mesh_cache.sphere_12x6,
        &mats.hard_hat_yellow,
        Vector3::new(0.14, 0.36, 0.10),
        Vector3::ZERO,
        Vector3::splat(0.16),
    );
    (root, head)
}

fn build_stunt_ramp_visual(
    parent: &mut Gd<StaticBody3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) {
    let mut visual = Node3D::new_alloc();
    visual.set_name("StuntRampVisual");
    parent.add_child(&visual);

    // Lower entry deck + steeper upper launch deck forming a curved 6 m stunt ramp.
    add_part_mesh(
        &mut visual,
        &mesh_cache.box_unit,
        &mats.carnival_stripe,
        Vector3::new(0.0, 0.42, -1.42),
        Vector3::new(-0.24, 0.0, 0.0),
        Vector3::new(ABILITY_STUNT_RAMP_WIDTH_M, 0.26, 3.25),
    );
    add_part_mesh(
        &mut visual,
        &mesh_cache.box_unit,
        &mats.carnival_stripe,
        Vector3::new(0.0, 1.48, 1.38),
        Vector3::new(-0.44, 0.0, 0.0),
        Vector3::new(ABILITY_STUNT_RAMP_WIDTH_M, 0.26, 3.25),
    );
    // Glowing cyan hard-light booster strip down the centerline.
    add_part_shader_mesh(
        &mut visual,
        &mesh_cache.box_unit,
        &vfx_shaders.wall_hard_light_cyan,
        Vector3::new(0.0, 0.58, -1.42),
        Vector3::new(-0.24, 0.0, 0.0),
        Vector3::new(1.15, 0.08, 3.10),
    );
    add_part_shader_mesh(
        &mut visual,
        &mesh_cache.box_unit,
        &vfx_shaders.wall_hard_light_cyan,
        Vector3::new(0.0, 1.64, 1.38),
        Vector3::new(-0.44, 0.0, 0.0),
        Vector3::new(1.15, 0.08, 3.10),
    );
    // Sturdy rear steel support struts & yellow hazard side rails.
    for side in [-1.0_f32, 1.0_f32] {
        let sx = side * (ABILITY_STUNT_RAMP_WIDTH_M * 0.48);
        add_part_mesh(
            &mut visual,
            &mesh_cache.cyl_8,
            &mats.steel_dark,
            Vector3::new(sx, 1.05, 2.55),
            Vector3::ZERO,
            Vector3::new(0.20, 2.10, 0.20),
        );
        add_part_mesh(
            &mut visual,
            &mesh_cache.box_unit,
            &mats.hard_hat_yellow,
            Vector3::new(sx, 1.68, 1.38),
            Vector3::new(-0.44, 0.0, 0.0),
            Vector3::new(0.18, 0.30, 3.20),
        );
    }
}

fn build_bouncy_castle_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("BouncyCastlePad");
    root.set_visible(false);
    parent.add_child(&root);

    let sz = ABILITY_BOUNCY_CASTLE_SIZE_M;
    let half = sz * 0.46;

    // Puffy inflatable trampoline mattress floor.
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.28, 0.0),
        Vector3::ZERO,
        Vector3::new(sz, 0.54, sz),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.56, 0.0),
        Vector3::ZERO,
        Vector3::new(sz * 0.72, 0.08, sz * 0.72),
    );

    // 4 colorful inflatable corner castle turrets + pointed pennant spires.
    let corners = [
        (-half, -half, &mats.cup_red, &mats.hard_hat_yellow),
        (half, -half, &mats.shopper_pink, &mats.crystal_cyan),
        (-half, half, &mats.pastel_mint, &mats.highway_orange),
        (half, half, &mats.musician_purple, &mats.cup_red),
    ];
    for (cx, cz, wall_mat, roof_mat) in corners {
        add_part_mesh(
            &mut root,
            &mesh_cache.cyl_12,
            wall_mat,
            Vector3::new(cx, 1.15, cz),
            Vector3::ZERO,
            Vector3::new(0.95, 2.25, 0.95),
        );
        add_part_mesh(
            &mut root,
            &mesh_cache.cone_10,
            roof_mat,
            Vector3::new(cx, 2.65, cz),
            Vector3::ZERO,
            Vector3::new(1.12, 0.92, 1.12),
        );
    }
    // Low bouncy perimeter bolsters on three sides so targets roll in cleanly.
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        &mats.highway_orange,
        Vector3::new(0.0, 0.72, -half),
        Vector3::ZERO,
        Vector3::new(sz * 0.85, 0.52, 0.42),
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part_mesh(
            &mut root,
            &mesh_cache.box_unit,
            &mats.cup_red,
            Vector3::new(side * half, 0.72, 0.0),
            Vector3::ZERO,
            Vector3::new(0.42, 0.52, sz * 0.85),
        );
    }
    root
}

fn build_hot_potato_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("HotPotatoSmileyBomb");
    root.set_visible(false);
    parent.add_child(&root);

    // Chubby cartoon bomb body + cheerful yellow smiley face + lit orange spark tip.
    add_part_mesh(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.66),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.02, 0.22),
        Vector3::ZERO,
        Vector3::new(0.44, 0.42, 0.24),
    );
    for side in [-0.11_f32, 0.11_f32] {
        add_part_mesh(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side, 0.10, 0.34),
            Vector3::ZERO,
            Vector3::splat(0.09),
        );
    }
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.steel_dark,
        Vector3::new(0.0, 0.38, 0.0),
        Vector3::ZERO,
        Vector3::new(0.16, 0.18, 0.16),
    );
    add_part_shader_mesh(
        &mut root,
        &mesh_cache.sphere_12x6,
        &vfx_shaders.portal_orange,
        Vector3::new(0.0, 0.56, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.24),
    );
    root
}

fn build_circus_stilt_node(
    name: &str,
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(name);
    root.set_visible(false);
    parent.add_child(&root);

    // Telescoping red-gold circus stilt shaft anchored at foot (y = 0) extending upward 1.0 m unit.
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_red,
        Vector3::new(0.0, 0.50, 0.0),
        Vector3::ZERO,
        Vector3::new(0.14, 1.0, 0.14),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, 0.52, 0.0),
        Vector3::ZERO,
        Vector3::new(0.20, 0.14, 0.20),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, 0.06, 0.0),
        Vector3::ZERO,
        Vector3::new(0.26, 0.12, 0.26),
    );
    add_part_shader_mesh(
        &mut root,
        &mesh_cache.torus_12x6,
        &vfx_shaders.ring_gold,
        Vector3::new(0.0, 0.10, 0.0),
        Vector3::ZERO,
        Vector3::new(0.32, 0.08, 0.32),
    );
    root
}

fn build_arcade_flipper_node(
    name: &str,
    is_left: bool,
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(name);
    root.set_visible(false);
    parent.add_child(&root);

    let len = ABILITY_FLIPPERS_PADDLE_LENGTH_M;
    let body_mat = if is_left {
        &mats.trampoline_blue
    } else {
        &mats.shopper_pink
    };
    let glow_mat = if is_left {
        &vfx_shaders.ring_cyan
    } else {
        &vfx_shaders.ring_purple
    };

    // Cylindrical neon pivot hub at origin.
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, 0.42, 0.0),
        Vector3::ZERO,
        Vector3::new(0.76, 0.84, 0.76),
    );
    // Tapered arcade flipper paddle extending forward along +Z.
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        body_mat,
        Vector3::new(0.0, 0.42, len * 0.46),
        Vector3::ZERO,
        Vector3::new(0.46, 0.62, len * 0.92),
    );
    add_part_shader_mesh(
        &mut root,
        &mesh_cache.box_unit,
        glow_mat,
        Vector3::new(0.0, 0.76, len * 0.46),
        Vector3::ZERO,
        Vector3::new(0.52, 0.10, len * 0.94),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.42, len * 0.92),
        Vector3::ZERO,
        Vector3::new(0.44, 0.64, 0.44),
    );
    root
}

fn build_angler_bobber_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("AnglerBobber");
    root.set_visible(false);
    parent.add_child(&root);

    // Classic oversized cartoon red-top / white-bottom fishing bobber.
    add_part_mesh(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.0, 0.14, 0.0),
        Vector3::ZERO,
        Vector3::new(0.46, 0.34, 0.46),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.drywall_white,
        Vector3::new(0.0, -0.10, 0.0),
        Vector3::ZERO,
        Vector3::new(0.44, 0.34, 0.44),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.gold,
        Vector3::new(0.0, 0.36, 0.0),
        Vector3::ZERO,
        Vector3::new(0.08, 0.24, 0.08),
    );
    root
}

fn build_wrecking_gantry_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("WreckingCraneGantry");
    root.set_visible(false);
    parent.add_child(&root);

    let h = ABILITY_WRECKING_GANTRY_HEIGHT_M;
    // Overhead yellow-black steel A-frame crane gantry (height 7 m, span 10 m).
    for side in [-4.8_f32, 4.8_f32] {
        add_part_mesh(
            &mut root,
            &mesh_cache.box_unit,
            &mats.hard_hat_yellow,
            Vector3::new(side, h * 0.5, 0.0),
            Vector3::ZERO,
            Vector3::new(0.44, h, 0.44),
        );
        add_part_mesh(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(side, 0.22, 0.0),
            Vector3::ZERO,
            Vector3::new(1.10, 0.44, 1.40),
        );
    }
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, h, 0.0),
        Vector3::ZERO,
        Vector3::new(10.4, 0.52, 0.52),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel_dark,
        Vector3::new(0.0, h - 0.16, 0.0),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.54, 0.72, 0.54),
    );
    root
}

fn build_wrecking_ball_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("WreckingSteelBall");
    root.set_visible(false);
    parent.add_child(&root);

    let d = ABILITY_WRECKING_BALL_DIAMETER_M;
    add_part_mesh(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.steel_dark,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(d),
    );
    // High-visibility yellow-black demolition hazard bands.
    add_part_mesh(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.hard_hat_yellow,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(d * 1.02, 0.22, d * 1.02),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.hard_hat_yellow,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(d * 1.02, 0.22, d * 1.02),
    );
    root
}

fn build_comet_yoyo_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("CometYoYoDisc");
    root.set_visible(false);
    parent.add_child(&root);

    // Twin neon yo-yo halves flanking a glowing magenta axle.
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.crystal_cyan,
        Vector3::new(-0.20, 0.0, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.92, 0.20, 0.92),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.shopper_pink,
        Vector3::new(0.20, 0.0, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.92, 0.20, 0.92),
    );
    add_part_shader_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &vfx_shaders.beam_psi_magenta,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.32, 0.36, 0.32),
    );
    root
}

fn build_cheese_wheel_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("AlpineCheeseWheel");
    root.set_visible(false);
    parent.add_child(&root);

    let d = ABILITY_CHEESE_DIAMETER_M;
    // Giant upright golden Swiss wheel rolling forward (+Z) around its X axle.
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hard_hat_yellow,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(d, 0.66, d),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.highway_orange,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(d * 1.01, 0.64, d * 1.01),
    );
    // Iconic Swiss cheese dimple craters on both wheel faces.
    let holes = [
        (0.34, 0.26, 0.22),
        (0.34, -0.32, -0.28),
        (0.34, 0.05, -0.45),
        (-0.34, -0.22, 0.32),
        (-0.34, 0.36, -0.18),
    ];
    for (hx, hy, hz) in holes {
        add_part_mesh(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.hay_gold,
            Vector3::new(hx, hy, hz),
            Vector3::ZERO,
            Vector3::new(0.10, 0.28, 0.28),
        );
    }
    root
}

fn build_boxing_trap_box_node(
    idx: usize,
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("BoxingTrapBox_{idx}"));
    root.set_visible(false);
    parent.add_child(&root);

    // Disguised red-gold surprise crate facing +Z with bold warning bow.
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.48, 0.0),
        Vector3::ZERO,
        Vector3::new(0.96, 0.96, 0.96),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.48, 0.0),
        Vector3::ZERO,
        Vector3::new(1.00, 0.20, 1.00),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.48, 0.0),
        Vector3::ZERO,
        Vector3::new(0.20, 1.00, 1.00),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel_dark,
        Vector3::new(0.0, 0.62, 0.50),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.36, 0.08, 0.36),
    );
    root
}

fn build_boxing_glove_node(
    idx: usize,
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("BoxingHaymakerGlove_{idx}"));
    root.set_visible(false);
    parent.add_child(&root);

    // Giant cherry-red cartoon boxing glove + thumb + white lace cuff.
    add_part_mesh(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.0, 0.0, 0.22),
        Vector3::ZERO,
        Vector3::new(0.92, 0.84, 1.05),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.42, -0.10, 0.16),
        Vector3::ZERO,
        Vector3::new(0.42, 0.44, 0.52),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.drywall_white,
        Vector3::new(0.0, 0.0, -0.34),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.58, 0.36, 0.58),
    );
    root
}

fn build_party_drone_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("PartyQuadRotorDrone");
    root.set_visible(false);
    parent.add_child(&root);

    // Sparkling disco-ball hub + 4 quad-rotor booms & glowing cyan rotor rings.
    add_part_mesh(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.mirror_chrome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.54),
    );
    add_part_shader_mesh(
        &mut root,
        &mesh_cache.torus_12x6,
        &vfx_shaders.ring_disco_rainbow,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.76, 0.14, 0.76),
    );
    let arms = [
        (0.52_f32, 0.52_f32),
        (-0.52, 0.52),
        (0.52, -0.52),
        (-0.52, -0.52),
    ];
    for (ax, az) in arms {
        add_part_mesh(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(ax * 0.5, 0.06, az * 0.5),
            Vector3::new(0.0, ax.atan2(az), 0.0),
            Vector3::new(0.08, 0.07, 0.74),
        );
        add_part_shader_mesh(
            &mut root,
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
            Vector3::new(ax, 0.14, az),
            Vector3::ZERO,
            Vector3::new(0.42, 0.07, 0.42),
        );
    }
    root
}

fn build_paint_strip_node(
    idx: usize,
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("BouncePaintStrip_{idx}"));
    root.set_visible(false);
    parent.add_child(&root);

    let w = ABILITY_PAINT_STRIP_WIDTH_M;
    let l = ABILITY_PAINT_STRIP_LENGTH_M;
    // Glossy magenta road strip + glowing cyan hard-light edge rails + rainbow bounce chevrons.
    add_part_mesh(
        &mut root,
        &mesh_cache.box_unit,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.02, 0.0),
        Vector3::ZERO,
        Vector3::new(w, 0.06, l),
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part_shader_mesh(
            &mut root,
            &mesh_cache.box_unit,
            &vfx_shaders.wall_hard_light_cyan,
            Vector3::new(side * (w * 0.48), 0.06, 0.0),
            Vector3::ZERO,
            Vector3::new(0.16, 0.08, l),
        );
    }
    for chev_i in 0..3 {
        let z = -l * 0.30 + (chev_i as f32) * (l * 0.30);
        add_part_shader_mesh(
            &mut root,
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_disco_rainbow,
            Vector3::new(0.0, 0.07, z),
            Vector3::ZERO,
            Vector3::new(w * 0.62, 0.08, 1.10),
        );
    }
    root
}

fn build_titan_slingshot_node(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("TitanWoodSlingshot");
    root.set_visible(false);
    parent.add_child(&root);

    // Chunky Y-shaped timber slingshot rooted at ground (y = 0), prongs at y = 2.05, x = +/-0.92.
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_log,
        Vector3::new(0.0, 0.56, 0.0),
        Vector3::ZERO,
        Vector3::new(0.46, 1.12, 0.46),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_log,
        Vector3::new(-0.48, 1.56, 0.0),
        Vector3::new(0.0, 0.0, 0.62),
        Vector3::new(0.34, 1.38, 0.34),
    );
    add_part_mesh(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_log,
        Vector3::new(0.48, 1.56, 0.0),
        Vector3::new(0.0, 0.0, -0.62),
        Vector3::new(0.34, 1.38, 0.34),
    );
    // Red anchor rings around both wooden prong tips.
    for sx in [-0.92_f32, 0.92_f32] {
        add_part_mesh(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.cup_red,
            Vector3::new(sx, 2.05, 0.0),
            Vector3::ZERO,
            Vector3::new(0.42, 0.14, 0.42),
        );
    }
    root
}

// ---------------------------------------------------------------------------
// Module-local Godot node, scoring, target-search, and basis helpers
// ---------------------------------------------------------------------------

fn add_part_mesh(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    parent.add_child(&mi);
}

fn add_part_shader_mesh(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<ShaderMaterial>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    parent.add_child(&mi);
}

fn make_vfx_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visible(false);
    parent.add_child(&mi);
    mi
}

fn make_shader_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<ShaderMaterial>,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visible(false);
    parent.add_child(&mi);
    mi
}

fn park_ramp_body(
    body: &mut Gd<StaticBody3D>,
    lower_shape: &mut Gd<CollisionShape3D>,
    upper_shape: &mut Gd<CollisionShape3D>,
) {
    if lower_shape.is_instance_valid() {
        lower_shape.set_disabled(true);
    }
    if upper_shape.is_instance_valid() {
        upper_shape.set_disabled(true);
    }
    if body.is_instance_valid() {
        body.set_visible(false);
        if body.is_inside_tree() {
            body.set_global_position(OFF_WORLD_PARK_POS);
        }
    }
}

fn hide_node(node: &mut Gd<Node3D>) {
    if node.is_instance_valid() && node.is_visible() {
        node.set_visible(false);
    }
}

fn hide_mesh(mi: &mut Gd<MeshInstance3D>) {
    if mi.is_instance_valid() && mi.is_visible() {
        mi.set_visible(false);
    }
}

fn update_beam_mesh(mi: &mut Gd<MeshInstance3D>, start: Vector3, end: Vector3, thickness: f32) {
    if !mi.is_instance_valid() || !mi.is_inside_tree() {
        return;
    }
    let delta = end - start;
    let len = delta.length();
    if !len.is_finite() || len < 0.08 {
        mi.set_visible(false);
        return;
    }
    let dir = delta / len;
    let mid = start + delta * 0.5;
    let basis = basis_align_y_scaled(dir, Vector3::new(thickness, len, thickness));
    mi.set_global_transform(Transform3D::new(basis, mid));
    mi.set_visible(true);
}

fn apply_ferret_velocity(ferret: &mut FerretAgent, vel: Vector3, launch_gag: bool) {
    if launch_gag {
        ferret.on_gag_launch(vel);
    } else if ferret.is_ragdolled() {
        ferret.apply_ragdoll_launch(vel);
    } else {
        ferret.velocity = vel;
        if ferret.body.is_instance_valid() {
            ferret.body.set_velocity(vel);
        }
    }
}

fn find_nearest_world_target(
    origin: Vector3,
    max_radius_m: f32,
    props: &PropWorld,
    npcs: &NpcWorld,
) -> Option<(TrackedTarget, Vector3)> {
    if !origin.is_finite() || !max_radius_m.is_finite() || max_radius_m <= 0.0 {
        return None;
    }
    let r_sq = max_radius_m * max_radius_m;
    let mut best: Option<(TrackedTarget, Vector3, f32)> = None;

    for npc in &npcs.npcs {
        if npc.is_grabbed() || npc.pinned_by_mjolnir {
            continue;
        }
        let p = npc.current_pos() + Vector3::new(0.0, 0.72, 0.0);
        let d_sq = (p - origin).length_squared();
        if d_sq <= r_sq && best.is_none_or(|(_, _, bd)| d_sq < bd) {
            best = Some((TrackedTarget::Npc(npc.id), p, d_sq));
        }
    }
    for prop in &props.props {
        if prop.pinned_by_mjolnir || !prop.body.is_instance_valid() || !prop.body.is_inside_tree() {
            continue;
        }
        let p = prop.body.get_global_position();
        let d_sq = (p - origin).length_squared();
        if d_sq <= r_sq && best.is_none_or(|(_, _, bd)| d_sq < bd) {
            best = Some((TrackedTarget::Prop(prop.rid_id), p, d_sq));
        }
    }
    best.map(|(t, p, _)| (t, p))
}

fn find_next_ricochet_target(
    origin: Vector3,
    min_radius_m: f32,
    max_radius_m: f32,
    props: &PropWorld,
    npcs: &NpcWorld,
) -> Option<(TrackedTarget, Vector3)> {
    if !origin.is_finite()
        || !min_radius_m.is_finite()
        || !max_radius_m.is_finite()
        || max_radius_m <= min_radius_m
    {
        return None;
    }
    let min_sq = min_radius_m.max(0.0).powi(2);
    let max_sq = max_radius_m * max_radius_m;
    let mut best: Option<(TrackedTarget, Vector3, f32)> = None;

    for npc in &npcs.npcs {
        if npc.is_grabbed() || npc.pinned_by_mjolnir {
            continue;
        }
        let p = npc.current_pos() + Vector3::new(0.0, 0.72, 0.0);
        let d_sq = (p - origin).length_squared();
        if d_sq >= min_sq && d_sq <= max_sq && best.is_none_or(|(_, _, bd)| d_sq < bd) {
            best = Some((TrackedTarget::Npc(npc.id), p, d_sq));
        }
    }
    for prop in &props.props {
        if prop.pinned_by_mjolnir || !prop.body.is_instance_valid() || !prop.body.is_inside_tree() {
            continue;
        }
        let p = prop.body.get_global_position();
        let d_sq = (p - origin).length_squared();
        if d_sq >= min_sq && d_sq <= max_sq && best.is_none_or(|(_, _, bd)| d_sq < bd) {
            best = Some((TrackedTarget::Prop(prop.rid_id), p, d_sq));
        }
    }
    best.map(|(t, p, _)| (t, p))
}

fn insert_nearest_tracked(
    buf: &mut [(f32, Option<TrackedTarget>)],
    len: &mut usize,
    cap: usize,
    dist_sq: f32,
    target: TrackedTarget,
) {
    let limit = cap.min(buf.len());
    if limit == 0 || !dist_sq.is_finite() {
        return;
    }
    if *len >= limit && dist_sq >= buf[limit - 1].0 {
        return;
    }
    let mut idx = (*len).min(limit - 1);
    if *len < limit {
        *len += 1;
    }
    while idx > 0 && dist_sq < buf[idx - 1].0 {
        buf[idx] = buf[idx - 1];
        idx -= 1;
    }
    buf[idx] = (dist_sq, Some(target));
}

fn lerp_angle_rad(from_rad: f32, to_rad: f32, alpha: f32) -> f32 {
    if !from_rad.is_finite() || !to_rad.is_finite() {
        return 0.0;
    }
    let a = finite_or(alpha, 0.0).clamp(0.0, 1.0);
    let mut diff = (to_rad - from_rad) % TAU;
    if diff > PI {
        diff -= TAU;
    } else if diff < -PI {
        diff += TAU;
    }
    from_rad + diff * a
}

#[allow(clippy::too_many_arguments)]
fn report_hits(
    prop_hits: usize,
    npc_hits: &[(Option<LandmarkId>, bool)],
    chaos_mult: f32,
    chaos: &mut ChaosManager,
    activities: &mut ActivityTracker,
    audio: &mut AudioBank,
    nearest_landmark: LandmarkId,
    stunt_label: &str,
) {
    if prop_hits > 0 {
        activities.on_prop_impact(prop_hits as u32);
        let pts = scale_points(30 + (prop_hits as u32) * 20, chaos_mult);
        chaos.award_stunt(stunt_label, pts, Some(nearest_landmark));
    }
    award_npc_hits(npc_hits, chaos_mult, chaos, activities, audio);
}

fn award_npc_hits(
    hits: &[(Option<LandmarkId>, bool)],
    chaos_mult: f32,
    chaos: &mut ChaosManager,
    activities: &mut ActivityTracker,
    audio: &mut AudioBank,
) {
    if hits.is_empty() {
        return;
    }
    let mut voices = 0_usize;
    for &(lm_opt, is_chicken) in hits {
        let base_pts = if is_chicken { 140 } else { 200 };
        let pts = scale_points(base_pts, chaos_mult);
        chaos.award_ragdoll(
            if is_chicken {
                "POULTRY PUNT!"
            } else {
                "ABILITY RAGDOLL!"
            },
            pts,
            lm_opt,
        );
        if voices < MAX_RAGDOLL_VOICES_PER_BURST {
            audio.play(
                if is_chicken {
                    SfxKind::ChickenCluck
                } else {
                    SfxKind::NpcYelp
                },
                0.08 * (voices as f32),
                -4.5,
            );
            voices += 1;
        }
    }
    activities.on_ragdoll(hits.len() as u32);
}

fn scale_points(base_points: u32, chaos_score_mult: f32) -> u32 {
    if base_points == 0 {
        return 0;
    }
    let safe_mult = if chaos_score_mult.is_finite() {
        chaos_score_mult.clamp(1.0, 4.0)
    } else {
        1.0
    };
    ((base_points as f32) * safe_mult).round().max(1.0) as u32
}

#[inline]
fn arr_to_vec3(v: [f32; 3]) -> Vector3 {
    Vector3::new(v[0], v[1], v[2])
}

#[inline]
fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

#[inline]
fn is_finite_arr(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

fn normalize_horiz_arr(v: [f32; 3]) -> [f32; 3] {
    let x = finite_or(v[0], 0.0);
    let z = finite_or(v[2], 1.0);
    let lsq = x * x + z * z;
    if lsq > 1e-6 {
        let inv = lsq.sqrt().recip();
        [x * inv, 0.0, z * inv]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn normalize_vec3_arr(v: [f32; 3]) -> [f32; 3] {
    let x = finite_or(v[0], 0.0);
    let y = finite_or(v[1], 0.0);
    let z = finite_or(v[2], 1.0);
    let lsq = x * x + y * y + z * z;
    if lsq > 1e-6 {
        let inv = lsq.sqrt().recip();
        [x * inv, y * inv, z * inv]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn normalize_horiz_vec3(v: Vector3) -> Vector3 {
    arr_to_vec3(normalize_horiz_arr([v.x, v.y, v.z]))
}

fn basis_align_y_scaled(axis_y: Vector3, local_scale: Vector3) -> Basis {
    let lsq = axis_y.x * axis_y.x + axis_y.y * axis_y.y + axis_y.z * axis_y.z;
    let up = if lsq > 1e-6 && lsq.is_finite() {
        axis_y / lsq.sqrt()
    } else {
        Vector3::UP
    };
    let ref_v = if up.y.abs() < 0.92 {
        Vector3::UP
    } else {
        Vector3::RIGHT
    };
    let x = ref_v.cross(up).normalized_or_zero();
    let z = x.cross(up);
    Basis::from_cols(x * local_scale.x, up * local_scale.y, z * local_scale.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_pack4b_world_time_scale_handles_freeze_slow_normal_and_nan() {
        let normal = AbilityTickOutcome::default();
        assert!((resolve_pack4b_world_time_scale(&normal) - 1.0).abs() < 1e-6);

        let frozen = AbilityTickOutcome {
            time_stop_active: true,
            world_time_scale: 0.0,
            ..Default::default()
        };
        assert!((resolve_pack4b_world_time_scale(&frozen) - 0.0).abs() < 1e-6);

        let slowed = AbilityTickOutcome {
            time_slow_active: true,
            world_time_scale: ABILITY_TIME_SLOW_SCALE,
            ..Default::default()
        };
        assert!((resolve_pack4b_world_time_scale(&slowed) - ABILITY_TIME_SLOW_SCALE).abs() < 1e-6);

        let nan_outcome = AbilityTickOutcome {
            world_time_scale: f32::NAN,
            ..Default::default()
        };
        assert!((resolve_pack4b_world_time_scale(&nan_outcome) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn pool_slot_selector_and_oriented_strip_geometry_are_deterministic_and_nan_safe() {
        let mixed = [(true, 9_u64), (false, 3_u64), (true, 2_u64)];
        assert_eq!(select_pack4b_pool_slot(&mixed, |s| !s.0, |s| s.1), 1);

        let full = [(true, 10_u64), (true, 4_u64), (true, 14_u64)];
        assert_eq!(select_pack4b_pool_slot(&full, |s| !s.0, |s| s.1), 1);

        let center = [10.0, 1.0, 5.0];
        let fwd = [0.0, 0.0, 1.0];
        let right = [-1.0, 0.0, 0.0];
        assert!(point_in_oriented_strip(
            center,
            fwd,
            right,
            4.0,
            1.5,
            -0.5,
            2.0,
            [11.0, 1.5, 8.2]
        ));
        assert!(!point_in_oriented_strip(
            center,
            fwd,
            right,
            4.0,
            1.5,
            -0.5,
            2.0,
            [13.0, 1.5, 5.0]
        ));
        assert!(!point_in_oriented_strip(
            center,
            fwd,
            right,
            4.0,
            1.5,
            -0.5,
            2.0,
            [f32::NAN, 1.5, 5.0]
        ));
    }

    #[test]
    fn stunt_ramp_bouncy_castle_hot_potato_and_rail_helpers_clamp_and_escalate() {
        let launch = compute_stunt_ramp_launch_vel([0.0, 0.0, 1.0], 24.0, 14.0, 30.0);
        let speed = (launch[0] * launch[0] + launch[1] * launch[1] + launch[2] * launch[2]).sqrt();
        assert!(launch[2] > 0.0 && launch[1] > 0.0);
        assert!(speed <= 30.001);

        let mut table = [(0_u64, 0_u32, 0.0_f32); 4];
        assert_eq!(record_castle_bounce(&mut table, 42, 0.25), Some(0));
        // Still on cooldown -> None.
        assert_eq!(record_castle_bounce(&mut table, 42, 0.25), None);
        table[0].2 = 0.0;
        assert_eq!(record_castle_bounce(&mut table, 42, 0.25), Some(1));
        assert_eq!(record_castle_bounce(&mut table, 0, 0.25), None);

        // Hot potato ticks faster as remaining fuse approaches zero, and grows blast on passes.
        let iv_early = compute_hot_potato_tick_interval_secs(4.5, 4.5);
        let iv_late = compute_hot_potato_tick_interval_secs(0.3, 4.5);
        assert!(iv_late < iv_early && iv_late >= 0.14);
        let (r0, p0) = compute_hot_potato_blast_params(0, 8.0, 20.0, 3.0);
        let (r3, p3) = compute_hot_potato_blast_params(3, 8.0, 20.0, 3.0);
        assert!(r3 > r0 && p3 > p0 && p3 <= ABILITY_MAX_PROP_IMPULSE_MPS);

        // Rail ring expands during shot, collapses inward during vacuum implosion.
        assert!(
            compute_rail_ring_radius_m(0.8, false, 6.0)
                > compute_rail_ring_radius_m(0.1, false, 6.0)
        );
        assert!(
            compute_rail_ring_radius_m(0.9, true, 6.0) < compute_rail_ring_radius_m(0.1, true, 6.0)
        );
    }

    #[test]
    fn octo_tap_flipper_sentry_angler_cheese_boxing_drone_and_slingshot_math_invariants_hold() {
        // Suction Octo-Paws escalates strictly 1.25x per bounce and clamps to ABILITY_MAX_FERRET_SPEED_MPS.
        let s0 = compute_octo_chain_speed_mps(16.0, 1.25, 0);
        let s2 = compute_octo_chain_speed_mps(16.0, 1.25, 2);
        let s5 = compute_octo_chain_speed_mps(16.0, 1.25, 5);
        assert!(s2 > s0 && s5 >= s2 && s5 <= ABILITY_MAX_FERRET_SPEED_MPS);

        // Tap-Dance beats 0/1/2 emit left, right, forward orthogonal horizontal shock lines.
        let fwd = [0.0, 0.0, 1.0];
        let right = [-1.0, 0.0, 0.0];
        let b0 = compute_tap_dance_beat_dir(fwd, right, 0);
        let b1 = compute_tap_dance_beat_dir(fwd, right, 1);
        let b2 = compute_tap_dance_beat_dir(fwd, right, 2);
        assert!(
            (b0[0] - 1.0).abs() < 1e-5 && (b1[0] + 1.0).abs() < 1e-5 && (b2[2] - 1.0).abs() < 1e-5
        );

        // Twin arcade flippers are symmetric and snap forward sharply near snap_frac = 0.35.
        let (l_rest, r_rest) = compute_flipper_paddle_angles_rad(0.0);
        let (l_peak, r_peak) = compute_flipper_paddle_angles_rad(0.35);
        assert!((l_rest + r_rest).abs() < 1e-6 && (l_peak + r_peak).abs() < 1e-6);
        assert!(l_peak > l_rest);

        // Paintball sentry aims at +X target with yaw ~ +PI/2 and finite pitch.
        let (yaw, pitch) = compute_sentry_aim_angles([0.0, 1.0, 0.0], [10.0, 2.0, 0.0]);
        assert!((yaw - FRAC_PI_2).abs() < 1e-4 && pitch.is_finite() && pitch < 0.0);

        // Angler reel pulls target cleanly back toward ferret with upward lift.
        let reel = compute_angler_reel_vel([0.0, 0.0, 0.0], [0.0, 0.0, 15.0], 24.0);
        assert!(reel[2] < 0.0 && reel[1] > 0.0);

        // Cheese slope accelerates downhill along terrain normal XZ.
        let accel = compute_cheese_slope_accel_xz([0.3, 0.9, -0.2], 25.0);
        assert!(accel[0] > 0.0 && accel[1] == 0.0 && accel[2] < 0.0);

        // Boxing glove extends smoothly from 0 to punch_reach and retracts after hold.
        let ext0 = compute_boxing_glove_extension_m(0.0, 5.0);
        let ext_hit = compute_boxing_glove_extension_m(0.12, 5.0);
        let ext_end = compute_boxing_glove_extension_m(BOXING_TRAP_PUNCH_HOLD_SECS + 0.1, 5.0);
        assert!(ext0.abs() < 1e-5 && (ext_hit - 5.0).abs() < 0.1 && ext_end == 0.0);

        // Party drone orbits cleanly around shoulder height; slingshot pouch draws monotonically.
        let d0 = compute_party_drone_orbit_pos([2.0, 1.0, 3.0], 2.2, 0.0);
        let d1 = compute_party_drone_orbit_pos([2.0, 1.0, 3.0], 2.2, 0.5);
        assert!(is_finite_arr(d0) && is_finite_arr(d1) && d0[1] > 2.5);
        let pull0 = compute_slingshot_pouch_pull_m(0.0, 0.7);
        let pull_half = compute_slingshot_pouch_pull_m(0.35, 0.7);
        let pull_full = compute_slingshot_pouch_pull_m(0.7, 0.7);
        assert!(
            pull0 == 0.0
                && pull_half > 0.0
                && pull_full > pull_half
                && (pull_full - 2.4).abs() < 1e-5
        );

        // Shortest-arc angle interpolation wraps cleanly across +/-PI.
        let wrapped = lerp_angle_rad(PI - 0.1, -PI + 0.1, 0.5);
        assert!(wrapped.abs() > 3.0);
    }

    #[test]
    fn tick_new_ragdoll_budget_caps_per_gizmo_and_respects_pool_headroom() {
        assert_eq!(
            compute_tick_new_ragdoll_budget(0, false, MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
        );
        assert_eq!(
            compute_tick_new_ragdoll_budget(
                RAGDOLL_POOL_SOFT_CAP - 2,
                false,
                MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
            ),
            2
        );
        assert_eq!(
            compute_tick_new_ragdoll_budget(
                RAGDOLL_POOL_SOFT_CAP,
                false,
                MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
            ),
            0
        );
        assert_eq!(
            compute_tick_new_ragdoll_budget(
                RAGDOLL_POOL_SOFT_CAP + 5,
                false,
                MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
            ),
            0
        );
        // Time-frozen hits queue rather than immediately spawning Jolt rigs.
        assert_eq!(
            compute_tick_new_ragdoll_budget(
                RAGDOLL_POOL_SOFT_CAP,
                true,
                MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
            ),
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
        );
    }
}
