//! Zero-allocation pooled 3D world gizmos and 60 Hz Jolt physics controllers for Pack 3B
//! wearables (indices `75..100`: Tube-Man Pack, Bubble-Wrap Cape, Espresso IV Pack, Sock-Thief
//! Cape, Velvet-Rope Belt, Mag-Cling Walkers, Horizon-Flipper Paws, Zero-Friction Booties,
//! Hard-Light Paws, Shark-Chomp Slippers, Jack-in-the-Box Clogs, Waffle-Iron Stompers, Dad
//! Socks-and-Sandals, Wet-Cement Boots, Digging Paws, Boomerang Disc, Hyper-Winch Coupler,
//! Helium Balloon Bunch, Custard Pie Platter, Rubber Chicken, Giant Foam Finger, Dad BBQ Tongs,
//! Karaoke Mic, Tax-Audit Briefcase, Endless Receipt).
//!
//! All world nodes, `StaticBody3D` colliders, and materials are pre-allocated once at startup
//! from shared [`MeshCache`], [`MaterialPalette`], and canonical `player::gear::build_*_node`
//! builders — zero runtime heap allocations, zero inline materials/meshes, freeze-aware Jolt
//! physics, and panic-free FFI.

use crate::game::activities::ActivityTracker;
use crate::game::audio::{AudioBank, SfxKind};
use crate::game::gear_gizmos_pack2::compute_gizmo_ground_y;
use crate::game::manager::ChaosManager;
use crate::game::vfx_particles::{
    ParticleStyle, VFX_COLOR_SLOT_CYAN, VFX_COLOR_SLOT_DISCO, VFX_COLOR_SLOT_GOLD,
    VFX_COLOR_SLOT_PURPLE, WorldVfxJuice,
};
use crate::game::vfx_shaders::{VfxShaderPalette, apply_material_recursive};
use crate::physics::props::PropWorld;
use crate::physics::ragdoll_npc::NpcWorld;
use crate::physics::time_freeze::DeferredTimeStopQueue;
use crate::physics::tuning::{COLLISION_LAYER_WORLD, clamp_vec3_len};
use crate::player::camera::OrbitCamera;
use crate::player::ferret::FerretAgent;
use crate::player::gear::{
    ABILITY_BOOMERANG_MAX_BOUNCES, ABILITY_CEMENT_MAX_LIVE, ABILITY_CEMENT_PUDDLE_COUNT,
    ABILITY_ESPRESSO_CROWD_RADIUS_M, ABILITY_HORIZON_FLIP_ACCEL_MPS2,
    ABILITY_HORIZON_FLIP_RADIUS_M, ABILITY_KARAOKE_PULSE_POWER_MPS, ABILITY_KARAOKE_RADIUS_M,
    ABILITY_MAG_CLING_TUG_RADIUS_M, ABILITY_MAX_FERRET_SPEED_MPS,
    ABILITY_RECEIPT_WHIP_DURATION_SECS, ABILITY_RECEIPT_WHIP_HALF_ANGLE_DEG,
    ABILITY_RECEIPT_WHIP_POWER_MPS, ABILITY_RECEIPT_WHIP_RANGE_M, ABILITY_SHARK_CHOMP_POWER_MPS,
    ABILITY_SHARK_CHOMP_RADIUS_M, ABILITY_SLICK_LANE_RADIUS_M, ABILITY_SLICK_LANE_SLIDE_POWER_MPS,
    ABILITY_TIME_SLOW_SCALE, ABILITY_TUBE_MAN_ARM_REACH_M, ABILITY_TUBE_MAN_SWAT_POWER_MPS,
    AbilityActivation, AbilityEffectKind, AbilityTickOutcome, CEMENT_PUDDLE_DIAMETER_M,
    LIGHT_WALL_SEGMENT_SIZE_M, STANCHION_POST_HEIGHT_M, build_boomerang_disc_node,
    build_cement_puddle_node, build_custard_pie_node, build_helium_balloon_node,
    build_light_wall_segment_node, build_stanchion_post_node, build_tube_man_node,
    compute_boomerang_next_dir, compute_burger_flip_vel, compute_cement_puddle_offsets,
    compute_coupon_whip_impulse, compute_digging_clod_vel, compute_ferret_dash_vel,
    compute_foam_finger_homerun_vel, compute_sideways_gravity_accel,
};
use crate::world::landmarks::LandmarkId;
use crate::world::map::IslandMap;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::builtin::EulerOrder;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, Material, MeshInstance3D, Node3D, ShaderMaterial,
    StandardMaterial3D, StaticBody3D,
};
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

const STANCHION_POST_COUNT: usize = 4;
const STANCHION_ROPE_COUNT: usize = 3;
const STANCHION_PLACE_DIST_M: f32 = 2.8;
const STANCHION_ROPE_HEIGHT_M: f32 = STANCHION_POST_HEIGHT_M * 0.80;

const LIGHT_WALL_POOL_CAP: usize = 6;
const LIGHT_WALL_LENGTH_M: f32 = LIGHT_WALL_SEGMENT_SIZE_M[0];
const LIGHT_WALL_HEIGHT_M: f32 = LIGHT_WALL_SEGMENT_SIZE_M[1];
const LIGHT_WALL_THICKNESS_M: f32 = LIGHT_WALL_SEGMENT_SIZE_M[2];
const LIGHT_WALL_DROP_INTERVAL_SECS: f32 = 0.35;
const LIGHT_WALL_LIFETIME_SECS: f32 = 5.0;
const LIGHT_WALL_TRAIL_OFFSET_M: f32 = 1.55;
const LIGHT_WALL_CLOTHESLINE_COOLDOWN_SECS: f32 = 0.28;
const LIGHT_WALL_CLOTHESLINE_POWER_MPS: f32 = 17.5;

const SLICK_TILE_POOL_CAP: usize = 6;
const SLICK_TILE_DROP_INTERVAL_SECS: f32 = 0.32;
const SLICK_TILE_LIFETIME_SECS: f32 = 4.5;
const SLICK_TILE_PULSE_INTERVAL_SECS: f32 = 0.22;

const CEMENT_PUDDLE_POOL_CAP: usize = ABILITY_CEMENT_MAX_LIVE;
const CEMENT_PUDDLE_LIFETIME_SECS: f32 = 14.0;

const SOCK_LOOT_POOL_CAP: usize = 6;
const SOCK_LOOT_GRAVITY_MPS2: f32 = 18.0;
const SOCK_TRAP_LIFETIME_SECS: f32 = 3.2;

const DIGGING_CLOD_POOL_CAP: usize = 8;
const DIGGING_EMIT_INTERVAL_SECS: f32 = 0.15;
const DIGGING_CLOD_GRAVITY_MPS2: f32 = 19.6;

const WINCH_POOL_CAP: usize = 4;
const WINCH_SLAM_DIST_M: f32 = 1.65;
const WINCH_NPC_PULL_GAIN: f32 = 11.5;
const WINCH_PROP_PULL_GAIN: f32 = 12.5;

const BALLOON_POOL_CAP: usize = 10;
const BALLOON_FREE_RISE_SPEED_MPS: f32 = 2.6;
const BALLOON_FREE_CATCH_RADIUS_M: f32 = 1.35;

const PIE_POOL_CAP: usize = 3;
const PIE_GRAVITY_MPS2: f32 = 13.5;
const PIE_ARC_LIFT_MPS: f32 = 4.2;

const KARAOKE_RING_POOL_CAP: usize = 3;
const KARAOKE_RING_DURATION_SECS: f32 = 0.65;
const KARAOKE_PULSE_INTERVAL_SECS: f32 = 0.42;
const KARAOKE_SFX_INTERVAL_SECS: f32 = 1.15;

const AUDIT_PAPER_POOL_CAP: usize = 8;
const AUDIT_PAPER_LIFETIME_SECS: f32 = 2.3;
const AUDIT_WHITE_BURST_COUNT: usize = 36;
const AUDIT_GOLD_BURST_COUNT: usize = 24;

const JACK_SPRING_RING_COUNT: usize = 3;
const JACK_SPRING_DURATION_SECS: f32 = 0.55;
const JACK_UPPERCUT_MIN_Y_MPS: f32 = 18.0;

const TUBE_MAN_SWAT_INTERVAL_SECS: f32 = 0.22;
const BUBBLE_WRAP_PULSE_INTERVAL_SECS: f32 = 0.28;
const BUBBLE_WRAP_PROXIMITY_M: f32 = 3.4;
const ESPRESSO_TRAIL_INTERVAL_SECS: f32 = 0.10;
const ESPRESSO_CROWD_REFRESH_SECS: f32 = 0.40;
const MAG_CLING_SPARK_INTERVAL_SECS: f32 = 0.16;
const HORIZON_PULSE_INTERVAL_SECS: f32 = 0.26;
const SHARK_CHOMP_COOLDOWN_SECS: f32 = 0.24;
const WAFFLE_GRAVITY_MPS2: f32 = 4.2;
const WAFFLE_LIFETIME_SECS: f32 = 1.65;
const BOOMERANG_HIT_RADIUS_M: f32 = 1.25;
const BOOMERANG_MAX_SEEK_SECS: f32 = 1.15;
const BOOMERANG_MAX_OUT_SECS: f32 = 3.2;
const BOOMERANG_MAX_RETURN_SECS: f32 = 2.2;
const BOOMERANG_CATCH_DIST_M: f32 = 1.35;
const FOAM_POKE_DURATION_SECS: f32 = 0.32;
const TONG_DOUBLE_CLICK_DELAY_SECS: f32 = 0.13;
const CONE_VFX_DURATION_SECS: f32 = 0.42;
const RING_VFX_DURATION_SECS: f32 = 0.44;
const MAX_RAGDOLL_VOICES_PER_BURST: usize = 2;
const OFF_WORLD_PARK_POS: Vector3 = Vector3::new(0.0, -500.0, 0.0);

#[derive(Debug, Clone, Copy)]
enum RingMatSlot {
    Gold = 0,
    Cyan = 1,
    Red = 2,
    Purple = 3,
    Green = 4,
    Warm = 5,
}

#[derive(Debug, Clone, Copy)]
enum ConeMatSlot {
    LawnGreen = 0,
    HeistPink = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackedTarget {
    Prop(u64),
    Npc(u64),
}

struct LightWallSlot {
    body: Gd<StaticBody3D>,
    shape_node: Gd<CollisionShape3D>,
    remaining_secs: f32,
    clothesline_cooldown_secs: f32,
    center: Vector3,
    tangent: Vector3,
    normal: Vector3,
    spawn_order: u64,
}

struct SlickTileSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    dir: Vector3,
    radius_m: f32,
    power_mps: f32,
    remaining_secs: f32,
    pulse_cooldown_secs: f32,
    spawn_order: u64,
}

struct CementPuddleSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    remaining_secs: f32,
    radius_m: f32,
    lock_duration_secs: f32,
    spawn_order: u64,
}

struct BallisticPropVfx {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    spin_seed: f32,
    spawn_order: u64,
}

struct AuditPaperSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    phase_seed: f32,
}

#[derive(Debug, Clone, Copy)]
enum BoomerangPhase {
    Inactive,
    Ricocheting {
        pos: Vector3,
        vel: Vector3,
        speed_mps: f32,
        chain_radius_m: f32,
        hit_power_mps: f32,
        bounces_done: usize,
        max_bounces: usize,
        age_secs: f32,
        target: Option<TrackedTarget>,
        visited: [Option<TrackedTarget>; ABILITY_BOOMERANG_MAX_BOUNCES],
        visited_len: usize,
    },
    Returning {
        pos: Vector3,
        speed_mps: f32,
        age_secs: f32,
    },
}

struct WinchLinkSlot {
    beam: Gd<MeshInstance3D>,
    cap_a: Gd<MeshInstance3D>,
    cap_b: Gd<MeshInstance3D>,
    active: bool,
    target_a: TrackedTarget,
    target_b: TrackedTarget,
    pull_speed_mps: f32,
    remaining_secs: f32,
    slammed: bool,
    spawn_order: u64,
}

#[derive(Debug, Clone, Copy)]
enum BalloonAnchor {
    Target(TrackedTarget),
    FreeFloat { pos: Vector3, vel: Vector3 },
}

struct HeliumBalloonSlot {
    node: Gd<Node3D>,
    active: bool,
    anchor: BalloonAnchor,
    remaining_secs: f32,
    stack_slot: u8,
    sway_seed: f32,
    spawn_order: u64,
}

struct CustardPieSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    splat_radius_m: f32,
    blind_duration_secs: f32,
    spawn_order: u64,
}

struct KaraokeRingSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    center: Vector3,
    target_radius_m: f32,
    remaining_secs: f32,
}

// ---------------------------------------------------------------------------
// Pure-Rust (Godot-free) Pack 3B gizmo state/math helpers
// ---------------------------------------------------------------------------

/// Resolve effective world time scale (`0.0` during Time Freeze, `0.22` during Bullet Time,
/// `1.0` during normal play) safely handling default-initialized outcomes.
pub fn resolve_world_time_scale(outcome: &AbilityTickOutcome) -> f32 {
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

/// Compute wildly waving inflatable tube-man `(pitch, yaw, roll)` Euler angles in radians.
pub fn compute_tube_man_wave_euler(time_secs: f32, base_yaw_rad: f32) -> [f32; 3] {
    let t = if time_secs.is_finite() {
        time_secs
    } else {
        0.0
    };
    let yaw = if base_yaw_rad.is_finite() {
        base_yaw_rad
    } else {
        0.0
    };
    let pitch = (t * 11.5).sin() * 0.42 + (t * 5.3).cos() * 0.14;
    let wave_yaw = yaw + (t * 7.2).sin() * 0.68;
    let roll = (t * 14.0).cos() * 0.56;
    [pitch, wave_yaw, roll]
}

/// Compute 4 evenly spaced VIP stanchion post ground offsets ahead of `origin_m` spanning `width_m`
/// and the facing yaw angle in radians.
pub fn compute_stanchion_post_positions(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
    width_m: f32,
) -> ([[f32; 3]; STANCHION_POST_COUNT], f32) {
    let ox = finite_or(origin_m[0], 0.0);
    let oy = finite_or(origin_m[1], 0.0);
    let oz = finite_or(origin_m[2], 0.0);
    let fwd = normalize_horiz_arr(forward_dir);
    let right = [-fwd[2], 0.0, fwd[0]];
    let safe_w = if width_m.is_finite() {
        width_m.clamp(2.4, 9.0)
    } else {
        5.0
    };
    let half_w = safe_w * 0.5;
    let center = [
        ox + fwd[0] * STANCHION_PLACE_DIST_M,
        oy,
        oz + fwd[2] * STANCHION_PLACE_DIST_M,
    ];
    let posts = std::array::from_fn(|i| {
        let frac = (i as f32) / ((STANCHION_POST_COUNT - 1) as f32);
        let lat = -half_w + safe_w * frac;
        [
            center[0] + right[0] * lat,
            center[1],
            center[2] + right[2] * lat,
        ]
    });
    let yaw = fwd[0].atan2(fwd[2]);
    (posts, yaw)
}

/// Compute trailing solid Hard-Light ribbon segment pose `(center_m, yaw_rad, tangent, normal)`
/// placed safely behind `origin_m` so consecutive segments form a glowing Tron light-cycle wall.
pub fn compute_light_wall_segment_pose(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> ([f32; 3], f32, [f32; 3], [f32; 3]) {
    let ox = finite_or(origin_m[0], 0.0);
    let oy = finite_or(origin_m[1], 0.0);
    let oz = finite_or(origin_m[2], 0.0);
    let tangent = normalize_horiz_arr(forward_dir);
    let normal = [-tangent[2], 0.0, tangent[0]];
    let center = [
        ox - tangent[0] * LIGHT_WALL_TRAIL_OFFSET_M,
        oy,
        oz - tangent[2] * LIGHT_WALL_TRAIL_OFFSET_M,
    ];
    // `build_light_wall_segment_node` is `2.2 m` along local X and `0.18 m` along local Z,
    // so adding `FRAC_PI_2` aligns the 2.2 m ribbon length cleanly along `tangent`.
    let yaw = tangent[0].atan2(tangent[2]) + FRAC_PI_2;
    (center, yaw, tangent, normal)
}

/// Check whether a world-space point `npc_pos` intersects a live Hard-Light ribbon wall's
/// oriented clothesline footprint (`2.2 × 1.6 m` ribbon with generous contact margin).
pub fn point_clotheslined_by_light_wall(
    wall_center: [f32; 3],
    tangent: [f32; 3],
    normal: [f32; 3],
    npc_pos: [f32; 3],
) -> bool {
    if !is_finite_arr(wall_center)
        || !is_finite_arr(tangent)
        || !is_finite_arr(normal)
        || !is_finite_arr(npc_pos)
    {
        return false;
    }
    let rx = npc_pos[0] - wall_center[0];
    let ry = npc_pos[1] - wall_center[1];
    let rz = npc_pos[2] - wall_center[2];
    if !(-0.6..=LIGHT_WALL_HEIGHT_M + 0.55).contains(&ry) {
        return false;
    }
    let along = (rx * tangent[0] + rz * tangent[2]).abs();
    let perp = (rx * normal[0] + rz * normal[2]).abs();
    along <= LIGHT_WALL_LENGTH_M * 0.58 && perp <= 0.85
}

/// Compute escalating musical pitch shift (`0.0..=0.60`) for `BoomerangDisc` ricochet clangs.
pub fn compute_boomerang_clang_pitch(bounce_num: usize) -> f32 {
    let step = bounce_num
        .saturating_sub(1)
        .min(ABILITY_BOOMERANG_MAX_BOUNCES - 1);
    (step as f32) * 0.12
}

/// Compute swaying bouquet attachment offset above a floating prop or NPC for stacked helium
/// balloons (`stack_slot = 0..5`).
pub fn compute_balloon_bouquet_offset(
    stack_slot: u8,
    time_secs: f32,
    sway_seed: f32,
    is_npc: bool,
) -> [f32; 3] {
    let t = finite_or(time_secs, 0.0);
    let seed = finite_or(sway_seed, 0.0);
    let base_y = if is_npc { 1.05 } else { 0.42 };
    let angle = (stack_slot as f32) * (TAU / 5.0) + seed * 0.35;
    let spread = if stack_slot == 0 { 0.0 } else { 0.24 };
    let sway_x = (t * 3.1 + seed).sin() * 0.10;
    let sway_z = (t * 2.6 + seed * 1.3).cos() * 0.10;
    let bob_y = (t * 4.0 + seed).sin() * 0.07;
    [
        angle.cos() * spread + sway_x,
        base_y + (stack_slot as f32) * 0.08 + bob_y,
        angle.sin() * spread + sway_z,
    ]
}

/// Compute smooth sweeping arc yaw angle (`-half_angle_rad..=+half_angle_rad`) for
/// `EndlessReceipt`'s 10-meter coupon whip ribbon.
pub fn compute_receipt_whip_sweep_angle(
    elapsed_secs: f32,
    duration_secs: f32,
    half_angle_rad: f32,
) -> f32 {
    if !elapsed_secs.is_finite()
        || !duration_secs.is_finite()
        || !half_angle_rad.is_finite()
        || duration_secs <= 0.0
    {
        return 0.0;
    }
    let t = (elapsed_secs / duration_secs).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    let safe_half = half_angle_rad.abs().min(std::f32::consts::PI);
    -safe_half + 2.0 * safe_half * smooth
}

/// Compute telescoping spring ring `(height_m, diameter_m)` for `JackInBoxClogs` uppercut coil.
pub fn compute_jack_spring_ring_height(ring_idx: usize, frac: f32) -> (f32, f32) {
    let f = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bounce = (f * std::f32::consts::PI).sin().max(0.0) + f * 0.45;
    let idx = ring_idx.min(JACK_SPRING_RING_COUNT - 1) as f32;
    let height = 0.22 + (idx + 1.0) * 0.72 * bounce;
    let diam = 1.15 + idx * 0.45 + f * 1.85;
    (height, diam)
}

/// Canonical zero-allocation pool slot selector: chooses the first free slot within `slots`,
/// or recycles the oldest live slot by `spawn_order`.
pub fn select_pool_slot_index<T>(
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

// ---------------------------------------------------------------------------
// Pack3BWorldGizmos (pooled zero-allocation world controller)
// ---------------------------------------------------------------------------

/// Lazily-initialized 3D world gizmo and 60 Hz Jolt physics controller for Pack 3B wearables
/// (indices `75..100`: `TubeManPack` through `EndlessReceipt`).
///
/// Allocates zero Godot nodes at startup; the pooled rig and `StaticBody3D` walls mount lazily on
/// the first Pack 3B trigger and tear down cleanly on `shutdown`.
pub struct Pack3BWorldGizmos {
    parent: Gd<Node3D>,
    mats: Rc<MaterialPalette>,
    mesh_cache: Rc<MeshCache>,
    vfx_shaders: Rc<VfxShaderPalette>,
    inner: Option<Box<Pack3BWorldGizmosInner>>,
}

impl Pack3BWorldGizmos {
    /// Create a lightweight lazy handle for Pack 3B world gizmos under `parent` (zero boot nodes).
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

    fn ensure_init(&mut self) -> Option<&mut Pack3BWorldGizmosInner> {
        if self.inner.is_none() {
            if !self.parent.is_instance_valid() || !self.parent.is_inside_tree() {
                return None;
            }
            self.inner = Some(Box::new(Pack3BWorldGizmosInner::new(
                &mut self.parent,
                &self.mats,
                &self.mesh_cache,
                &self.vfx_shaders,
            )));
        }
        self.inner.as_deref_mut()
    }

    /// Returns `true` while the inflatable Wacky Car-Lot Tube-Man is flailing above the ferret.
    pub fn tube_man_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.tube_man_active())
    }

    /// Number of currently live solid Hard-Light Tron ribbon wall segments (`0..=6`).
    pub fn light_walls_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.light_walls_live())
    }

    /// Number of currently live wet concrete ankle-lock puddles (`0..=6`).
    pub fn cement_puddles_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.cement_puddles_live())
    }

    /// Returns `true` while the Star-Spangled Boomerang Disc is ricocheting or returning.
    pub fn boomerang_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.boomerang_active())
    }

    /// Number of currently active Hyper-Winch plasma tether links (`0..=4`).
    pub fn winch_links_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.winch_links_live())
    }

    /// Number of currently live pooled Helium Balloons (`0..=10`).
    pub fn balloons_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.balloons_live())
    }

    /// Number of currently airborne pooled Custard Pies (`0..=3`).
    pub fn pies_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.pies_live())
    }

    /// Hide and park all Pack 3B world gizmos and Jolt colliders immediately (e.g. fast travel).
    pub fn reset(&mut self) {
        if let Some(inner) = self.inner.as_deref_mut() {
            inner.reset();
        }
    }

    /// Free the pooled Pack 3B world gizmo container cleanly on `exit_tree`.
    pub fn shutdown(&mut self) {
        if let Some(mut inner) = self.inner.take() {
            inner.shutdown();
        }
    }

    /// Execute immediate activation physics and pooled VFX for any of the 25 Pack 3B wearable
    /// effects (`75..100`). Returns `true` when handled, or `false` for non-Pack-3B variants.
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

    /// Advance all Pack 3B pooled world gizmos, solid Hard-Light walls, puddles, projectiles,
    /// winches, floating balloons, and sustained overlays at 60 Hz with zero heap allocations.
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

/// Complete pooled 3D world gizmo and 60 Hz Jolt physics controller for Pack 3B wearables
/// (indices `75..100`: `TubeManPack` through `EndlessReceipt`).
struct Pack3BWorldGizmosInner {
    root: Gd<Node3D>,
    // 75 TubeManPack
    tube_man_node: Gd<Node3D>,
    tube_man_active: bool,
    tube_man_arm_reach_m: f32,
    tube_man_swat_power_mps: f32,
    tube_man_swat_accum_secs: f32,
    // 76 BubbleWrapCape
    bubble_wrap_dome: Gd<MeshInstance3D>,
    bubble_wrap_ring: Gd<MeshInstance3D>,
    bubble_wrap_pop_radius_m: f32,
    bubble_wrap_pop_power_mps: f32,
    bubble_wrap_pops_left: usize,
    bubble_wrap_pulse_accum_secs: f32,
    // 77 EspressoIvPack
    espresso_steam_ring: Gd<MeshInstance3D>,
    espresso_crowd_radius_m: f32,
    espresso_trail_accum_secs: f32,
    espresso_crowd_accum_secs: f32,
    // 78 SockThiefCape
    sock_loot: [BallisticPropVfx; SOCK_LOOT_POOL_CAP],
    sock_trap_pos: Vector3,
    sock_trap_radius_m: f32,
    sock_trap_power_mps: f32,
    sock_trap_remaining_secs: f32,
    // 79 VelvetRopeBelt
    stanchion_posts: [Gd<Node3D>; STANCHION_POST_COUNT],
    stanchion_ropes: [Gd<MeshInstance3D>; STANCHION_ROPE_COUNT],
    velvet_rope_remaining_secs: f32,
    // 80 MagClingWalkers
    mag_cling_ring: Gd<MeshInstance3D>,
    mag_cling_tug_radius_m: f32,
    mag_cling_spark_accum_secs: f32,
    // 81 HorizonFlipperPaws
    horizon_dome: Gd<MeshInstance3D>,
    horizon_ring: Gd<MeshInstance3D>,
    horizon_arrow: Gd<MeshInstance3D>,
    horizon_radius_m: f32,
    horizon_accel_mps2: f32,
    horizon_pulse_accum_secs: f32,
    // 82 ZeroFrictionBooties
    slick_tiles: [SlickTileSlot; SLICK_TILE_POOL_CAP],
    slick_lane_radius_m: f32,
    slick_slide_power_mps: f32,
    slick_drop_accum_secs: f32,
    // 83 HardLightPaws
    light_walls: [LightWallSlot; LIGHT_WALL_POOL_CAP],
    light_wall_drop_accum_secs: f32,
    light_wall_lifetime_secs: f32,
    // 84 SharkChompSlippers
    shark_fin: Gd<MeshInstance3D>,
    shark_wake_ring: Gd<MeshInstance3D>,
    shark_chomp_radius_m: f32,
    shark_chomp_power_mps: f32,
    shark_chomp_cooldown_secs: f32,
    // 85 JackInBoxClogs
    jack_spring_rings: [Gd<MeshInstance3D>; JACK_SPRING_RING_COUNT],
    jack_spring_center: Vector3,
    jack_spring_timer_secs: f32,
    // 86 WaffleIronStompers
    waffle_disc: Gd<MeshInstance3D>,
    waffle_active: bool,
    waffle_pos: Vector3,
    waffle_vel: Vector3,
    waffle_remaining_secs: f32,
    waffle_power_mps: f32,
    waffle_flatten_secs: f32,
    // 88 WetCementBoots
    cement_puddles: [CementPuddleSlot; CEMENT_PUDDLE_POOL_CAP],
    // 89 DiggingPaws
    digging_clods: [BallisticPropVfx; DIGGING_CLOD_POOL_CAP],
    digging_clod_speed_mps: f32,
    digging_clod_radius_m: f32,
    digging_clod_power_mps: f32,
    digging_emit_accum_secs: f32,
    digging_clod_seq: usize,
    // 90 BoomerangDisc
    boomerang_node: Gd<Node3D>,
    boomerang_phase: BoomerangPhase,
    // 91 HyperWinchCoupler
    winch_links: [WinchLinkSlot; WINCH_POOL_CAP],
    // 92 HeliumBalloonBunch
    balloons: [HeliumBalloonSlot; BALLOON_POOL_CAP],
    // 93 CustardPiePlatter
    pies: [CustardPieSlot; PIE_POOL_CAP],
    // 95 GiantFoamFinger
    foam_poke_beam: Gd<MeshInstance3D>,
    foam_poke_tip: Gd<MeshInstance3D>,
    foam_poke_timer_secs: f32,
    // 96 DadBbqTongs
    tong_second_click_timer_secs: f32,
    // 97 KaraokeMic
    karaoke_rings: [KaraokeRingSlot; KARAOKE_RING_POOL_CAP],
    karaoke_radius_m: f32,
    karaoke_pulse_power_mps: f32,
    karaoke_pulse_accum_secs: f32,
    karaoke_sfx_accum_secs: f32,
    karaoke_ring_cursor: usize,
    karaoke_note_step: u8,
    // 98 TaxAuditBriefcase
    audit_papers: [AuditPaperSlot; AUDIT_PAPER_POOL_CAP],
    // 99 EndlessReceipt
    receipt_ribbon: Gd<MeshInstance3D>,
    receipt_tip_stripe: Gd<MeshInstance3D>,
    receipt_range_m: f32,
    receipt_half_angle_cos: f32,
    receipt_whip_power_mps: f32,
    receipt_duration_secs: f32,
    receipt_elapsed_secs: f32,
    receipt_mid_pulse_done: bool,
    // Shared transient VFX
    shockwave_ring: Gd<MeshInstance3D>,
    ring_mats: [Gd<ShaderMaterial>; 6],
    ring_center: Vector3,
    ring_target_radius_m: f32,
    ring_timer_secs: f32,
    ring_duration_secs: f32,
    cone_vfx: Gd<MeshInstance3D>,
    cone_mats: [Gd<ShaderMaterial>; 2],
    cone_timer_secs: f32,
    cone_origin: Vector3,
    cone_dir: Vector3,
    cone_range_m: f32,
    // Shared scratch buffers & timekeeping
    vfx_time_secs: f32,
    next_spawn_order: u64,
    scratch_props: Vec<u64>,
    scratch_npcs: Vec<u64>,
}

impl Pack3BWorldGizmosInner {
    /// Allocate and mount all pooled Pack 3B world gizmos and Jolt colliders on first Pack 3B use.
    fn new(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("Pack3BWorldGizmos");
        parent.add_child(&root);

        let hard_light_mat = vfx_shaders
            .wall_hard_light_cyan
            .clone()
            .upcast::<Material>();

        // 75. TubeManPack pooled wavy inflatable node.
        let mut tube_man_node = build_tube_man_node(mats, mesh_cache);
        tube_man_node.set_name("TubeManFlail");
        tube_man_node.set_visible(false);
        root.add_child(&tube_man_node);

        // 76. BubbleWrapCape glowing translucent pop-shield sphere + ring.
        let bubble_wrap_dome = make_shader_mesh(
            &mut root,
            "BubbleWrapDomeVfx",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_bubble_wrap,
        );
        let bubble_wrap_ring = make_shader_mesh(
            &mut root,
            "BubbleWrapRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );

        // 77. EspressoIvPack jittering steam ring.
        let espresso_steam_ring = make_shader_mesh(
            &mut root,
            "EspressoSteamRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );

        // 78. SockThiefCape tumbling laundry loot burst meshes.
        let sock_loot = std::array::from_fn(|i| {
            let mat = match i % 3 {
                0 => &mats.shopper_pink,
                1 => &mats.cup_white,
                _ => &mats.trampoline_blue,
            };
            let mesh = make_vfx_mesh(
                &mut root,
                &format!("SockLoot_{i}"),
                &mesh_cache.box_unit,
                mat,
            );
            BallisticPropVfx {
                mesh,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                remaining_secs: 0.0,
                spin_seed: (i as f32) * 1.7 + 0.5,
                spawn_order: 0,
            }
        });

        // 79. VelvetRopeBelt 4 pooled brass stanchion posts + 3 velvet rope spans.
        let stanchion_posts = std::array::from_fn(|i| {
            let mut post = build_stanchion_post_node(mats, mesh_cache);
            post.set_name(&format!("VipStanchion_{i}"));
            post.set_visible(false);
            root.add_child(&post);
            post
        });
        let stanchion_ropes = std::array::from_fn(|i| {
            make_vfx_mesh(
                &mut root,
                &format!("VipVelvetRope_{i}"),
                &mesh_cache.cyl_8,
                &mats.velvet_red,
            )
        });

        // 80. MagClingWalkers cyan magnetic paw-ring.
        let mag_cling_ring = make_shader_mesh(
            &mut root,
            "MagClingPawRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );

        // 81. HorizonFlipperPaws translucent tilted violet gravity dome + ring + direction arrow.
        let horizon_dome = make_shader_mesh(
            &mut root,
            "HorizonFlipDomeVfx",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_horizon_violet,
        );
        let horizon_ring = make_shader_mesh(
            &mut root,
            "HorizonFlipRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_purple,
        );
        let horizon_arrow = make_shader_mesh(
            &mut root,
            "HorizonFlipArrowVfx",
            &mesh_cache.cone_10,
            &vfx_shaders.dome_horizon_violet,
        );

        // 82. ZeroFrictionBooties gleaming cyan slick-lane trail tiles.
        let slick_tiles = std::array::from_fn(|i| {
            let mesh = make_shader_mesh(
                &mut root,
                &format!("SlickLaneTile_{i}"),
                &mesh_cache.box_unit,
                &vfx_shaders.wall_mime_shimmer,
            );
            SlickTileSlot {
                mesh,
                active: false,
                pos: Vector3::ZERO,
                dir: Vector3::FORWARD,
                radius_m: ABILITY_SLICK_LANE_RADIUS_M,
                power_mps: ABILITY_SLICK_LANE_SLIDE_POWER_MPS,
                remaining_secs: 0.0,
                pulse_cooldown_secs: 0.0,
                spawn_order: 0,
            }
        });

        // 83. HardLightPaws 6 pooled solid Jolt StaticBody3D + BoxShape3D + ribbon wall segments.
        let mut wall_box = BoxShape3D::new_gd();
        wall_box.set_size(Vector3::new(
            LIGHT_WALL_LENGTH_M,
            LIGHT_WALL_HEIGHT_M,
            LIGHT_WALL_THICKNESS_M,
        ));
        let light_walls = std::array::from_fn(|i| {
            let mut body = StaticBody3D::new_alloc();
            body.set_name(&format!("HardLightWall_{i}"));
            body.set_collision_layer(COLLISION_LAYER_WORLD);
            body.set_collision_mask(COLLISION_LAYER_WORLD);
            body.set_visible(false);
            let mut cs = CollisionShape3D::new_alloc();
            cs.set_shape(&wall_box);
            cs.set_position(Vector3::new(0.0, LIGHT_WALL_HEIGHT_M * 0.5, 0.0));
            cs.set_disabled(true);
            body.add_child(&cs);
            let mut vis = build_light_wall_segment_node(mats, mesh_cache);
            vis.set_name("Visual");
            apply_material_recursive(&mut vis, &hard_light_mat);
            body.add_child(&vis);
            root.add_child(&body);
            if body.is_inside_tree() {
                body.set_global_position(OFF_WORLD_PARK_POS);
            }
            LightWallSlot {
                body,
                shape_node: cs,
                remaining_secs: 0.0,
                clothesline_cooldown_secs: 0.0,
                center: OFF_WORLD_PARK_POS,
                tangent: Vector3::FORWARD,
                normal: Vector3::RIGHT,
                spawn_order: 0,
            }
        });

        // 84. SharkChompSlippers grey dorsal fin + wake ring.
        let shark_fin = make_vfx_mesh(
            &mut root,
            "SharkDorsalFinVfx",
            &mesh_cache.cone_10,
            &mats.steel,
        );
        let shark_wake_ring = make_shader_mesh(
            &mut root,
            "SharkWakeRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );

        // 85. JackInBoxClogs coiled spring rings.
        let jack_spring_rings = std::array::from_fn(|i| {
            let mat = if i == 1 {
                &vfx_shaders.ring_red
            } else {
                &vfx_shaders.ring_gold
            };
            make_shader_mesh(
                &mut root,
                &format!("JackSpringRing_{i}"),
                &mesh_cache.torus_12x6,
                mat,
            )
        });

        // 86. WaffleIronStompers spinning golden waffle disc projectile.
        let waffle_disc = make_vfx_mesh(
            &mut root,
            "GoldenWaffleDiscVfx",
            &mesh_cache.cyl_12,
            &mats.hay_gold,
        );

        // 88. WetCementBoots pooled concrete puddles.
        let cement_puddles = std::array::from_fn(|i| {
            let mut node = build_cement_puddle_node(mats, mesh_cache);
            node.set_name(&format!("WetCementPuddle_{i}"));
            node.set_visible(false);
            root.add_child(&node);
            CementPuddleSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                remaining_secs: 0.0,
                radius_m: 2.25,
                lock_duration_secs: 5.5,
                spawn_order: 0,
            }
        });

        // 89. DiggingPaws pooled back-kicked dirt clods.
        let digging_clods = std::array::from_fn(|i| {
            let mat = if i % 2 == 0 {
                &mats.trunk_brown
            } else {
                &mats.cliff_rock
            };
            let mesh = make_vfx_mesh(
                &mut root,
                &format!("DiggingClod_{i}"),
                &mesh_cache.sphere_12x6,
                mat,
            );
            BallisticPropVfx {
                mesh,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                remaining_secs: 0.0,
                spin_seed: (i as f32) * 1.15 + 0.3,
                spawn_order: 0,
            }
        });

        // 90. BoomerangDisc pooled hero saucer disc.
        let mut boomerang_node = build_boomerang_disc_node(mats, mesh_cache);
        boomerang_node.set_name("BoomerangDiscWorld");
        boomerang_node.set_visible(false);
        root.add_child(&boomerang_node);

        // 91. HyperWinchCoupler 4 pooled glowing cyan tether bars + endpoint caps.
        let winch_links = std::array::from_fn(|i| {
            let beam = make_shader_mesh(
                &mut root,
                &format!("WinchBeam_{i}"),
                &mesh_cache.cyl_8,
                &vfx_shaders.beam_lightning_cyan,
            );
            let cap_a = make_shader_mesh(
                &mut root,
                &format!("WinchCapA_{i}"),
                &mesh_cache.sphere_12x6,
                &vfx_shaders.dome_zero_g_cyan,
            );
            let cap_b = make_shader_mesh(
                &mut root,
                &format!("WinchCapB_{i}"),
                &mesh_cache.sphere_12x6,
                &vfx_shaders.dome_zero_g_cyan,
            );
            WinchLinkSlot {
                beam,
                cap_a,
                cap_b,
                active: false,
                target_a: TrackedTarget::Prop(0),
                target_b: TrackedTarget::Prop(0),
                pull_speed_mps: 24.0,
                remaining_secs: 0.0,
                slammed: false,
                spawn_order: 0,
            }
        });

        // 92. HeliumBalloonBunch 10 pooled colorful balloon nodes.
        let balloons = std::array::from_fn(|i| {
            let mut node = build_helium_balloon_node(i, mats, mesh_cache);
            node.set_name(&format!("HeliumBalloon_{i}"));
            node.set_visible(false);
            root.add_child(&node);
            HeliumBalloonSlot {
                node,
                active: false,
                anchor: BalloonAnchor::FreeFloat {
                    pos: Vector3::ZERO,
                    vel: Vector3::ZERO,
                },
                remaining_secs: 0.0,
                stack_slot: 0,
                sway_seed: (i as f32) * 1.37 + 0.4,
                spawn_order: 0,
            }
        });

        // 93. CustardPiePlatter 3 pooled arcing custard pies.
        let pies = std::array::from_fn(|i| {
            let mut node = build_custard_pie_node(mats, mesh_cache);
            node.set_name(&format!("CustardPie_{i}"));
            node.set_visible(false);
            root.add_child(&node);
            CustardPieSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                remaining_secs: 0.0,
                splat_radius_m: 3.2,
                blind_duration_secs: 4.0,
                spawn_order: 0,
            }
        });

        // 95. GiantFoamFinger stadium mega-poke flash beam + tip orb.
        let foam_poke_beam = make_shader_mesh(
            &mut root,
            "FoamFingerPokeBeamVfx",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_laser_ruby,
        );
        let foam_poke_tip = make_shader_mesh(
            &mut root,
            "FoamFingerPokeTipVfx",
            &mesh_cache.sphere_12x6,
            &vfx_shaders.ring_gold,
        );

        // 97. KaraokeMic 3 pooled expanding neon music rings.
        let karaoke_rings = std::array::from_fn(|i| {
            let mat = match i % 3 {
                0 => &vfx_shaders.ring_disco_rainbow,
                1 => &vfx_shaders.ring_cyan,
                _ => &vfx_shaders.ring_purple,
            };
            let mesh = make_shader_mesh(
                &mut root,
                &format!("KaraokeMusicRing_{i}"),
                &mesh_cache.torus_12x6,
                mat,
            );
            KaraokeRingSlot {
                mesh,
                active: false,
                center: Vector3::ZERO,
                target_radius_m: ABILITY_KARAOKE_RADIUS_M,
                remaining_secs: 0.0,
            }
        });

        // 98. TaxAuditBriefcase 8 pooled fluttering white/gold paper cards.
        let audit_papers = std::array::from_fn(|i| {
            let mat = if i % 2 == 0 {
                &mats.drywall_white
            } else {
                &mats.gold
            };
            let mesh = make_vfx_mesh(
                &mut root,
                &format!("TaxAuditPaper_{i}"),
                &mesh_cache.box_unit,
                mat,
            );
            AuditPaperSlot {
                mesh,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                remaining_secs: 0.0,
                phase_seed: (i as f32) * 0.91 + 0.25,
            }
        });

        // 99. EndlessReceipt 10 m sweeping white paper ribbon + red coupon stripe tip.
        let receipt_ribbon = make_vfx_mesh(
            &mut root,
            "EndlessReceiptRibbonVfx",
            &mesh_cache.box_unit,
            &mats.drywall_white,
        );
        let receipt_tip_stripe = make_vfx_mesh(
            &mut root,
            "EndlessReceiptTipVfx",
            &mesh_cache.box_unit,
            &mats.cup_red,
        );

        // Shared transient shockwave ring + directional cone meshes.
        let shockwave_ring = make_shader_mesh(
            &mut root,
            "Pack3BShockwaveRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );
        let ring_mats = [
            vfx_shaders.ring_gold.clone(),
            vfx_shaders.ring_cyan.clone(),
            vfx_shaders.ring_red.clone(),
            vfx_shaders.ring_purple.clone(),
            vfx_shaders.ring_lime.clone(),
            vfx_shaders.ring_gold.clone(),
        ];
        let cone_vfx = make_shader_mesh(
            &mut root,
            "Pack3BConeVfx",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_ufo_green,
        );
        let cone_mats = [
            vfx_shaders.cone_ufo_green.clone(),
            vfx_shaders.cone_tornado_swirl.clone(),
        ];

        Self {
            root,
            tube_man_node,
            tube_man_active: false,
            tube_man_arm_reach_m: ABILITY_TUBE_MAN_ARM_REACH_M,
            tube_man_swat_power_mps: ABILITY_TUBE_MAN_SWAT_POWER_MPS,
            tube_man_swat_accum_secs: 0.0,
            bubble_wrap_dome,
            bubble_wrap_ring,
            bubble_wrap_pop_radius_m: 5.5,
            bubble_wrap_pop_power_mps: 18.5,
            bubble_wrap_pops_left: 0,
            bubble_wrap_pulse_accum_secs: 0.0,
            espresso_steam_ring,
            espresso_crowd_radius_m: ABILITY_ESPRESSO_CROWD_RADIUS_M,
            espresso_trail_accum_secs: 0.0,
            espresso_crowd_accum_secs: 0.0,
            sock_loot,
            sock_trap_pos: Vector3::ZERO,
            sock_trap_radius_m: 4.5,
            sock_trap_power_mps: 17.5,
            sock_trap_remaining_secs: 0.0,
            stanchion_posts,
            stanchion_ropes,
            velvet_rope_remaining_secs: 0.0,
            mag_cling_ring,
            mag_cling_tug_radius_m: ABILITY_MAG_CLING_TUG_RADIUS_M,
            mag_cling_spark_accum_secs: 0.0,
            horizon_dome,
            horizon_ring,
            horizon_arrow,
            horizon_radius_m: ABILITY_HORIZON_FLIP_RADIUS_M,
            horizon_accel_mps2: ABILITY_HORIZON_FLIP_ACCEL_MPS2,
            horizon_pulse_accum_secs: 0.0,
            slick_tiles,
            slick_lane_radius_m: ABILITY_SLICK_LANE_RADIUS_M,
            slick_slide_power_mps: ABILITY_SLICK_LANE_SLIDE_POWER_MPS,
            slick_drop_accum_secs: 0.0,
            light_walls,
            light_wall_drop_accum_secs: 0.0,
            light_wall_lifetime_secs: LIGHT_WALL_LIFETIME_SECS,
            shark_fin,
            shark_wake_ring,
            shark_chomp_radius_m: ABILITY_SHARK_CHOMP_RADIUS_M,
            shark_chomp_power_mps: ABILITY_SHARK_CHOMP_POWER_MPS,
            shark_chomp_cooldown_secs: 0.0,
            jack_spring_rings,
            jack_spring_center: Vector3::ZERO,
            jack_spring_timer_secs: 0.0,
            waffle_disc,
            waffle_active: false,
            waffle_pos: Vector3::ZERO,
            waffle_vel: Vector3::ZERO,
            waffle_remaining_secs: 0.0,
            waffle_power_mps: 20.0,
            waffle_flatten_secs: 4.5,
            cement_puddles,
            digging_clods,
            digging_clod_speed_mps: 20.0,
            digging_clod_radius_m: 7.5,
            digging_clod_power_mps: 19.0,
            digging_emit_accum_secs: 0.0,
            digging_clod_seq: 0,
            boomerang_node,
            boomerang_phase: BoomerangPhase::Inactive,
            winch_links,
            balloons,
            pies,
            foam_poke_beam,
            foam_poke_tip,
            foam_poke_timer_secs: 0.0,
            tong_second_click_timer_secs: 0.0,
            karaoke_rings,
            karaoke_radius_m: ABILITY_KARAOKE_RADIUS_M,
            karaoke_pulse_power_mps: ABILITY_KARAOKE_PULSE_POWER_MPS,
            karaoke_pulse_accum_secs: 0.0,
            karaoke_sfx_accum_secs: 0.0,
            karaoke_ring_cursor: 0,
            karaoke_note_step: 0,
            audit_papers,
            receipt_ribbon,
            receipt_tip_stripe,
            receipt_range_m: ABILITY_RECEIPT_WHIP_RANGE_M,
            receipt_half_angle_cos: ABILITY_RECEIPT_WHIP_HALF_ANGLE_DEG.to_radians().cos(),
            receipt_whip_power_mps: ABILITY_RECEIPT_WHIP_POWER_MPS,
            receipt_duration_secs: ABILITY_RECEIPT_WHIP_DURATION_SECS,
            receipt_elapsed_secs: 0.0,
            receipt_mid_pulse_done: false,
            shockwave_ring,
            ring_mats,
            ring_center: Vector3::ZERO,
            ring_target_radius_m: 1.0,
            ring_timer_secs: 0.0,
            ring_duration_secs: RING_VFX_DURATION_SECS,
            cone_vfx,
            cone_mats,
            cone_timer_secs: 0.0,
            cone_origin: Vector3::ZERO,
            cone_dir: Vector3::FORWARD,
            cone_range_m: 10.0,
            vfx_time_secs: 0.0,
            next_spawn_order: 1,
            scratch_props: Vec::with_capacity(24),
            scratch_npcs: Vec::with_capacity(24),
        }
    }

    /// Returns `true` while the inflatable Wacky Car-Lot Tube-Man is flailing above the ferret.
    pub fn tube_man_active(&self) -> bool {
        self.tube_man_active
    }

    /// Number of currently live solid Hard-Light Tron ribbon wall segments (`0..=6`).
    pub fn light_walls_live(&self) -> usize {
        self.light_walls
            .iter()
            .filter(|w| w.remaining_secs > 0.0)
            .count()
    }

    /// Number of currently live wet concrete ankle-lock puddles (`0..=6`).
    pub fn cement_puddles_live(&self) -> usize {
        self.cement_puddles.iter().filter(|p| p.active).count()
    }

    /// Returns `true` while the Star-Spangled Boomerang Disc is ricocheting or returning.
    pub fn boomerang_active(&self) -> bool {
        !matches!(self.boomerang_phase, BoomerangPhase::Inactive)
    }

    /// Number of currently active Hyper-Winch plasma tether links (`0..=4`).
    pub fn winch_links_live(&self) -> usize {
        self.winch_links.iter().filter(|w| w.active).count()
    }

    /// Number of currently live pooled Helium Balloons (`0..=10`).
    pub fn balloons_live(&self) -> usize {
        self.balloons.iter().filter(|b| b.active).count()
    }

    /// Number of currently airborne pooled Custard Pies (`0..=3`).
    pub fn pies_live(&self) -> usize {
        self.pies.iter().filter(|p| p.active).count()
    }

    /// Hide and park all Pack 3B world gizmos and Jolt colliders immediately (e.g. fast travel).
    pub fn reset(&mut self) {
        self.tube_man_active = false;
        self.tube_man_swat_accum_secs = 0.0;
        hide_node(&mut self.tube_man_node);

        self.bubble_wrap_pops_left = 0;
        self.bubble_wrap_pulse_accum_secs = 0.0;
        hide_mesh(&mut self.bubble_wrap_dome);
        hide_mesh(&mut self.bubble_wrap_ring);

        self.espresso_trail_accum_secs = 0.0;
        self.espresso_crowd_accum_secs = 0.0;
        hide_mesh(&mut self.espresso_steam_ring);

        for slot in &mut self.sock_loot {
            slot.active = false;
            slot.remaining_secs = 0.0;
            hide_mesh(&mut slot.mesh);
        }
        self.sock_trap_remaining_secs = 0.0;

        for post in &mut self.stanchion_posts {
            hide_node(post);
        }
        for rope in &mut self.stanchion_ropes {
            hide_mesh(rope);
        }
        self.velvet_rope_remaining_secs = 0.0;

        self.mag_cling_spark_accum_secs = 0.0;
        hide_mesh(&mut self.mag_cling_ring);

        self.horizon_pulse_accum_secs = 0.0;
        hide_mesh(&mut self.horizon_dome);
        hide_mesh(&mut self.horizon_ring);
        hide_mesh(&mut self.horizon_arrow);

        for tile in &mut self.slick_tiles {
            tile.active = false;
            tile.remaining_secs = 0.0;
            hide_mesh(&mut tile.mesh);
        }
        self.slick_drop_accum_secs = 0.0;

        for wall in &mut self.light_walls {
            wall.remaining_secs = 0.0;
            wall.clothesline_cooldown_secs = 0.0;
            park_static_gizmo(&mut wall.body, &mut wall.shape_node);
        }
        self.light_wall_drop_accum_secs = 0.0;

        self.shark_chomp_cooldown_secs = 0.0;
        hide_mesh(&mut self.shark_fin);
        hide_mesh(&mut self.shark_wake_ring);

        self.jack_spring_timer_secs = 0.0;
        for ring in &mut self.jack_spring_rings {
            hide_mesh(ring);
        }

        self.waffle_active = false;
        self.waffle_remaining_secs = 0.0;
        hide_mesh(&mut self.waffle_disc);

        for puddle in &mut self.cement_puddles {
            puddle.active = false;
            puddle.remaining_secs = 0.0;
            hide_node(&mut puddle.node);
        }

        for clod in &mut self.digging_clods {
            clod.active = false;
            clod.remaining_secs = 0.0;
            hide_mesh(&mut clod.mesh);
        }
        self.digging_emit_accum_secs = 0.0;

        self.boomerang_phase = BoomerangPhase::Inactive;
        hide_node(&mut self.boomerang_node);

        for link in &mut self.winch_links {
            link.active = false;
            link.remaining_secs = 0.0;
            hide_mesh(&mut link.beam);
            hide_mesh(&mut link.cap_a);
            hide_mesh(&mut link.cap_b);
        }

        for balloon in &mut self.balloons {
            balloon.active = false;
            balloon.remaining_secs = 0.0;
            hide_node(&mut balloon.node);
        }

        for pie in &mut self.pies {
            pie.active = false;
            pie.remaining_secs = 0.0;
            hide_node(&mut pie.node);
        }

        self.foam_poke_timer_secs = 0.0;
        hide_mesh(&mut self.foam_poke_beam);
        hide_mesh(&mut self.foam_poke_tip);

        self.tong_second_click_timer_secs = 0.0;

        for kr in &mut self.karaoke_rings {
            kr.active = false;
            kr.remaining_secs = 0.0;
            hide_mesh(&mut kr.mesh);
        }
        self.karaoke_pulse_accum_secs = 0.0;
        self.karaoke_sfx_accum_secs = 0.0;

        for paper in &mut self.audit_papers {
            paper.active = false;
            paper.remaining_secs = 0.0;
            hide_mesh(&mut paper.mesh);
        }

        self.receipt_elapsed_secs = 0.0;
        self.receipt_mid_pulse_done = false;
        hide_mesh(&mut self.receipt_ribbon);
        hide_mesh(&mut self.receipt_tip_stripe);

        self.ring_timer_secs = 0.0;
        hide_mesh(&mut self.shockwave_ring);
        self.cone_timer_secs = 0.0;
        hide_mesh(&mut self.cone_vfx);
    }

    /// Free the pooled Pack 3B world gizmo container cleanly on `exit_tree`.
    fn shutdown(&mut self) {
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

    /// Execute immediate activation physics and pooled VFX for any of the 25 Pack 3B wearable
    /// effects (`75..100`). Returns `true` when handled, or `false` for non-Pack-3B variants.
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
        let chaos_mult = ferret.gear.chaos_score_mult();

        match act.effect {
            // 75 TubeManPack
            AbilityEffectKind::WackyCarLotFlail {
                arm_reach_m,
                swat_power_mps,
                ..
            } => {
                self.tube_man_active = true;
                self.tube_man_arm_reach_m = arm_reach_m.clamp(2.0, 9.0);
                self.tube_man_swat_power_mps = swat_power_mps.clamp(8.0, 32.0);
                self.tube_man_swat_accum_secs = 0.0;
                self.update_tube_man_pose(fpos, fwd);
                let center = fpos + Vector3::new(0.0, 0.70, 0.0);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center,
                    self.tube_man_arm_reach_m,
                    self.tube_man_swat_power_mps * 0.85,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    self.tube_man_arm_reach_m,
                    self.tube_man_swat_power_mps * 0.88,
                    queue,
                );
                self.trigger_ring(center, self.tube_man_arm_reach_m, RingMatSlot::Gold);
                ferret.spawn_burst(center, 14, Color::from_rgb(1.0, 0.86, 0.14), 6.0, 0.15);
                juice.spawn_impact_shockwave(
                    center,
                    VFX_COLOR_SLOT_GOLD,
                    self.tube_man_arm_reach_m,
                    0.44,
                    false,
                );
                juice.emit_confetti(center, 22, 7.6);
                juice.spawn_light_flash(center, Color::from_rgb(1.0, 0.86, 0.14), 4.0, 9.0, 0.26);
                audio.play(SfxKind::WindWhoosh, 0.14, -2.0);
                camera.add_shake(0.24);
                camera.add_fov_punch(4.5);
                report_hits(
                    p_hits,
                    &n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "CAR-LOT FLAIL SWAT!",
                );
                true
            }
            // 76 BubbleWrapCape
            AbilityEffectKind::TactilePopArmor {
                pop_radius_m,
                pop_power_mps,
                max_pops,
                ..
            } => {
                self.bubble_wrap_pop_radius_m = pop_radius_m.clamp(2.5, 10.0);
                self.bubble_wrap_pop_power_mps = pop_power_mps.clamp(8.0, 30.0);
                self.bubble_wrap_pops_left = max_pops.max(1);
                self.bubble_wrap_pulse_accum_secs = 0.0;
                let center = fpos + Vector3::new(0.0, 0.58, 0.0);
                self.update_bubble_wrap_visual(true, center);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center,
                    self.bubble_wrap_pop_radius_m,
                    self.bubble_wrap_pop_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    self.bubble_wrap_pop_radius_m,
                    self.bubble_wrap_pop_power_mps * 0.90,
                    queue,
                );
                self.trigger_ring(center, self.bubble_wrap_pop_radius_m, RingMatSlot::Cyan);
                ferret.spawn_burst(center, 14, Color::from_rgb(0.76, 0.94, 1.0), 6.2, 0.14);
                juice.spawn_impact_shockwave(
                    center,
                    VFX_COLOR_SLOT_CYAN,
                    self.bubble_wrap_pop_radius_m,
                    0.44,
                    false,
                );
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    22,
                    Color::from_rgb(0.68, 0.94, 1.0),
                    6.6,
                    0.15,
                    2.3,
                );
                juice.spawn_light_flash(center, Color::from_rgb(0.64, 0.94, 1.0), 4.6, 10.5, 0.28);
                audio.play(SfxKind::BubbleWrapPop, 0.0, -1.5);
                camera.add_shake(0.26);
                camera.add_fov_punch(5.0);
                report_hits(
                    p_hits,
                    &n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "POP-ARMOR BLAST!",
                );
                true
            }
            // 77 EspressoIvPack
            AbilityEffectKind::TripleShotOvercaffeinate {
                duration_secs,
                speed_mult,
                crowd_radius_m,
            } => {
                ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
                let cur = ferret.live_velocity();
                let dash = compute_ferret_dash_vel(
                    [cur.x, cur.y, cur.z],
                    [fwd.x, fwd.y, fwd.z],
                    20.0,
                    0.8,
                );
                apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
                self.espresso_crowd_radius_m = crowd_radius_m.clamp(4.0, 18.0);
                self.espresso_trail_accum_secs = 0.0;
                self.espresso_crowd_accum_secs = 0.0;
                let hyped =
                    npcs.trigger_espresso_hyper(fpos, self.espresso_crowd_radius_m, duration_secs);
                let center = fpos + Vector3::new(0.0, 0.45, 0.0);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center,
                    self.espresso_crowd_radius_m * 0.42,
                    10.5,
                    queue,
                );
                self.trigger_ring(
                    center,
                    self.espresso_crowd_radius_m * 0.72,
                    RingMatSlot::Warm,
                );
                ferret.spawn_burst(center, 14, Color::from_rgb(0.96, 0.90, 0.80), 6.2, 0.15);
                ferret.spawn_burst(center, 10, Color::from_rgb(0.48, 0.28, 0.14), 5.2, 0.13);
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_GOLD, 0.34);
                juice.emit_burst(
                    center,
                    ParticleStyle::Smoke,
                    16,
                    Color::from_rgb(0.96, 0.90, 0.80),
                    5.6,
                    0.22,
                    1.1,
                );
                juice.emit_burst(
                    center,
                    ParticleStyle::Spark,
                    18,
                    Color::from_rgb(1.0, 0.72, 0.22),
                    8.0,
                    0.13,
                    2.3,
                );
                juice.spawn_light_flash(center, Color::from_rgb(1.0, 0.78, 0.34), 4.4, 9.5, 0.28);
                audio.play(SfxKind::WindWhoosh, 0.34, -2.0);
                audio.play(SfxKind::Dook, 0.28, -3.5);
                camera.add_shake(0.24);
                camera.add_fov_punch(7.5);
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                if hyped > 0 {
                    let pts = scale_points(80 + (hyped as u32) * 28, chaos_mult);
                    chaos.award_stunt("TRIPLE-SHOT FRENZY!", pts, Some(nearest_landmark));
                }
                true
            }
            // 78 SockThiefCape
            AbilityEffectKind::BarefootShoeHeist {
                dash_speed_mps,
                vacuum_radius_m,
                sock_trap_radius_m,
                trap_power_mps,
            } => {
                self.trigger_sock_heist(
                    fpos,
                    fwd,
                    dash_speed_mps,
                    vacuum_radius_m,
                    sock_trap_radius_m,
                    trap_power_mps,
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
            // 79 VelvetRopeBelt
            AbilityEffectKind::InstantQueueBarrier {
                duration_secs,
                rope_width_m,
                attract_radius_m,
                ..
            } => {
                self.trigger_velvet_rope(
                    fpos,
                    fwd,
                    duration_secs,
                    rope_width_m,
                    attract_radius_m,
                    chaos_mult,
                    ferret,
                    npcs,
                    chaos,
                    audio,
                    camera,
                    map,
                    nearest_landmark,
                    juice,
                );
                true
            }
            // 80 MagClingWalkers
            AbilityEffectKind::MagneticWallSurge {
                speed_mult,
                climb_speed_mps,
                leap_y_mps,
                tug_radius_m,
                ..
            } => {
                ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
                let cur = ferret.live_velocity();
                let burst_arr = clamp_vec3_len(
                    [
                        cur.x * 0.35 + fwd.x * (climb_speed_mps * 0.72),
                        leap_y_mps.clamp(8.0, 22.0),
                        cur.z * 0.35 + fwd.z * (climb_speed_mps * 0.72),
                    ],
                    ABILITY_MAX_FERRET_SPEED_MPS,
                );
                apply_ferret_velocity(ferret, arr_to_vec3(burst_arr), false);
                self.mag_cling_tug_radius_m = tug_radius_m.clamp(3.0, 12.0);
                self.mag_cling_spark_accum_secs = 0.0;
                let p_hits = props.step_slipstream_pull(
                    fpos,
                    Vector3::ZERO,
                    self.mag_cling_tug_radius_m,
                    14.5,
                    0.12,
                );
                let center = fpos + Vector3::new(0.0, 0.22, 0.0);
                self.trigger_ring(center, self.mag_cling_tug_radius_m, RingMatSlot::Cyan);
                ferret.spawn_burst(center, 14, Color::from_rgb(0.24, 0.78, 1.0), 6.0, 0.14);
                juice.spawn_impact_shockwave(
                    center,
                    VFX_COLOR_SLOT_CYAN,
                    self.mag_cling_tug_radius_m,
                    0.44,
                    false,
                );
                juice.emit_burst(
                    center,
                    ParticleStyle::Spark,
                    20,
                    Color::from_rgb(0.24, 0.82, 1.0),
                    7.8,
                    0.14,
                    2.5,
                );
                juice.spawn_light_flash(center, Color::from_rgb(0.24, 0.84, 1.0), 4.4, 10.0, 0.28);
                audio.play(SfxKind::MagnetHum, 0.18, -2.0);
                camera.add_shake(0.24);
                camera.add_fov_punch(5.5);
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                true
            }
            // 81 HorizonFlipperPaws
            AbilityEffectKind::SidewaysGravityBubble {
                radius_m,
                gravity_accel_mps2,
                pull_dir,
                ..
            } => {
                self.horizon_radius_m = radius_m.clamp(4.0, 16.0);
                self.horizon_accel_mps2 = gravity_accel_mps2.clamp(6.0, 28.0);
                self.horizon_pulse_accum_secs = 0.0;
                let center = fpos + Vector3::new(0.0, 0.65, 0.0);
                let accel = arr_to_vec3(compute_sideways_gravity_accel(
                    pull_dir,
                    self.horizon_accel_mps2,
                ));
                let p_hits =
                    props.apply_sideways_gravity_props(center, self.horizon_radius_m, accel, 0.08);
                let n_hits =
                    npcs.apply_sideways_gravity_npcs(center, self.horizon_radius_m, accel, 0.08);
                self.update_horizon_visual(true, center, arr_to_vec3(pull_dir));
                self.trigger_ring(center, self.horizon_radius_m, RingMatSlot::Purple);
                ferret.spawn_burst(center, 16, Color::from_rgb(0.76, 0.42, 1.0), 6.6, 0.15);
                juice.spawn_impact_shockwave(center, VFX_COLOR_SLOT_PURPLE, 10.0, 0.60, true);
                juice.trigger_time_ripple();
                juice.spawn_light_flash(center, Color::from_rgb(0.68, 0.26, 1.0), 6.0, 14.5, 0.40);
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    28,
                    Color::from_rgb(0.74, 0.36, 1.0),
                    7.8,
                    0.17,
                    2.5,
                );
                juice.trigger_screen_flash(0.38, [0.68, 0.30, 1.0]);
                audio.play(SfxKind::PsiHum, -0.10, -1.5);
                camera.add_shake(0.32);
                camera.add_fov_punch(6.0);
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                if n_hits > 0 {
                    activities.on_ragdoll(n_hits as u32);
                    let pts = scale_points(75 + (n_hits as u32) * 35, chaos_mult);
                    chaos.award_stunt("SIDEWAYS GRAVITY AVALANCHE!", pts, Some(nearest_landmark));
                }
                true
            }
            // 82 ZeroFrictionBooties
            AbilityEffectKind::FrictionlessSlickLane {
                duration_secs,
                speed_mult,
                lane_length_m,
                lane_radius_m,
                slide_power_mps,
            } => {
                ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
                let cur = ferret.live_velocity();
                let dash = compute_ferret_dash_vel(
                    [cur.x, cur.y, cur.z],
                    [fwd.x, fwd.y, fwd.z],
                    20.5,
                    0.65,
                );
                apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
                self.slick_lane_radius_m = lane_radius_m.clamp(2.0, 8.0);
                self.slick_slide_power_mps = slide_power_mps.clamp(8.0, 28.0);
                self.slick_drop_accum_secs = 0.0;
                self.drop_slick_tile(fpos, fwd, map);
                let center = fpos + Vector3::new(0.0, 0.35, 0.0);
                let p_hits = props.apply_slick_lane_props(
                    center,
                    self.slick_lane_radius_m,
                    fwd,
                    self.slick_slide_power_mps,
                    duration_secs,
                );
                let n_hits = npcs.freeze_npcs_in_cone(
                    center,
                    fwd,
                    (lane_length_m * 0.55).clamp(4.0, 12.0),
                    0.40,
                    self.slick_slide_power_mps * 0.82,
                    duration_secs.clamp(2.0, 5.0),
                    queue,
                );
                self.trigger_ring(center, self.slick_lane_radius_m * 1.2, RingMatSlot::Cyan);
                ferret.spawn_burst(center, 14, Color::from_rgb(0.42, 0.94, 1.0), 6.0, 0.14);
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.30);
                juice.emit_directional(
                    center,
                    fwd,
                    0.36,
                    ParticleStyle::Splash,
                    20,
                    Color::from_rgb(0.42, 0.94, 1.0),
                    9.5,
                    0.14,
                    2.0,
                );
                juice.spawn_light_flash(center, Color::from_rgb(0.38, 0.94, 1.0), 4.2, 9.5, 0.26);
                audio.play(SfxKind::CryoFreeze, 0.16, -2.5);
                camera.add_shake(0.20);
                camera.add_fov_punch(6.5);
                report_hits(
                    p_hits,
                    &n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "ZERO-FRICTION HYDROPLANE!",
                );
                true
            }
            // 83 HardLightPaws
            AbilityEffectKind::LightCycleRibbonWall {
                speed_mult,
                segment_lifetime_secs,
                ..
            } => {
                ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
                let cur = ferret.live_velocity();
                let dash = compute_ferret_dash_vel(
                    [cur.x, cur.y, cur.z],
                    [fwd.x, fwd.y, fwd.z],
                    20.0,
                    0.75,
                );
                apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
                self.light_wall_drop_accum_secs = 0.0;
                self.light_wall_lifetime_secs = segment_lifetime_secs
                    .clamp(2.0, 10.0)
                    .min(LIGHT_WALL_LIFETIME_SECS);
                self.drop_light_wall_segment(fpos, fwd, map);
                let center = fpos + Vector3::new(0.0, 0.45, 0.0);
                self.trigger_ring(center, 4.5, RingMatSlot::Cyan);
                ferret.spawn_burst(center, 14, Color::from_rgb(0.14, 0.96, 0.94), 6.2, 0.14);
                juice.spawn_light_flash(center, Color::from_rgb(0.14, 0.96, 0.96), 5.2, 11.5, 0.32);
                juice.emit_burst(
                    center,
                    ParticleStyle::Spark,
                    22,
                    Color::from_rgb(0.14, 0.96, 0.98),
                    8.2,
                    0.14,
                    2.6,
                );
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.32);
                audio.play(SfxKind::LaserZap, -0.06, -2.5);
                camera.add_shake(0.22);
                camera.add_fov_punch(7.0);
                true
            }
            // 84 SharkChompSlippers
            AbilityEffectKind::DorsalFinSkimChomp {
                speed_mult,
                skim_speed_mps,
                chomp_radius_m,
                chomp_power_mps,
                ..
            } => {
                ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
                let cur = ferret.live_velocity();
                let dash = compute_ferret_dash_vel(
                    [cur.x, cur.y, cur.z],
                    [fwd.x, fwd.y, fwd.z],
                    skim_speed_mps,
                    0.95,
                );
                apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
                self.shark_chomp_radius_m = chomp_radius_m.clamp(1.8, 6.0);
                self.shark_chomp_power_mps = chomp_power_mps.clamp(10.0, 32.0);
                self.shark_chomp_cooldown_secs = SHARK_CHOMP_COOLDOWN_SECS;
                self.update_shark_fin_visual(true, fpos, fwd);
                let bite_center = fpos + fwd * 1.15 + Vector3::new(0.0, 0.42, 0.0);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    bite_center,
                    self.shark_chomp_radius_m,
                    self.shark_chomp_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    bite_center,
                    self.shark_chomp_radius_m,
                    self.shark_chomp_power_mps * 0.92,
                    queue,
                );
                ferret.spawn_burst(
                    bite_center,
                    14,
                    Color::from_rgb(0.54, 0.84, 0.98),
                    6.2,
                    0.14,
                );
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.30);
                juice.emit_burst(
                    bite_center,
                    ParticleStyle::Splash,
                    24,
                    Color::from_rgb(0.46, 0.84, 1.0),
                    8.2,
                    0.16,
                    1.9,
                );
                juice.spawn_light_flash(
                    bite_center,
                    Color::from_rgb(0.44, 0.86, 1.0),
                    4.0,
                    9.0,
                    0.24,
                );
                audio.play(SfxKind::Splash, -0.08, -2.0);
                camera.add_shake(0.28);
                camera.add_fov_punch(6.5);
                report_hits(
                    p_hits,
                    &n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "SHARK ANKLE CHOMP!",
                );
                true
            }
            // 85 JackInBoxClogs
            AbilityEffectKind::MusicalAmbushUppercut {
                radius_m,
                uppercut_y_mps,
                outward_power_mps,
                ferret_launch_y_mps,
            } => {
                let cur = ferret.live_velocity();
                let ferret_up = ferret_launch_y_mps
                    .clamp(JACK_UPPERCUT_MIN_Y_MPS, ABILITY_MAX_FERRET_SPEED_MPS);
                let launch_vel = arr_to_vec3(clamp_vec3_len(
                    [cur.x * 0.65, ferret_up, cur.z * 0.65],
                    ABILITY_MAX_FERRET_SPEED_MPS,
                ));
                apply_ferret_velocity(ferret, launch_vel, true);

                let center = fpos + Vector3::new(0.0, 0.35, 0.0);
                let blast_power = uppercut_y_mps.max(JACK_UPPERCUT_MIN_Y_MPS);
                let p_hits =
                    props.apply_radial_impulse_with_freeze(center, radius_m, blast_power, queue);
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    radius_m,
                    (blast_power * 0.92).max(outward_power_mps),
                    queue,
                );
                self.jack_spring_center = fpos;
                self.jack_spring_timer_secs = JACK_SPRING_DURATION_SECS;
                self.trigger_ring(center, radius_m, RingMatSlot::Red);
                ferret.spawn_burst(center, 16, Color::from_rgb(0.98, 0.24, 0.24), 6.8, 0.16);
                ferret.spawn_burst(center, 12, Color::from_rgb(1.0, 0.88, 0.18), 6.2, 0.15);
                juice.spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, 9.5, 0.55, true);
                juice.emit_confetti(center + Vector3::new(0.0, 0.5, 0.0), 32, 9.2);
                juice.emit_burst(
                    center,
                    ParticleStyle::Spark,
                    22,
                    Color::from_rgb(1.0, 0.30, 0.22),
                    9.4,
                    0.16,
                    2.5,
                );
                juice.spawn_light_flash(
                    center + Vector3::new(0.0, 0.8, 0.0),
                    Color::from_rgb(1.0, 0.84, 0.20),
                    6.0,
                    14.0,
                    0.36,
                );
                juice.trigger_hitstop(0.05);
                juice.trigger_screen_flash(0.45, [1.0, 0.85, 0.2]);
                audio.play(SfxKind::BoingSpring, 0.0, -1.0);
                camera.add_shake(0.42);
                camera.add_fov_punch(8.0);
                report_hits(
                    p_hits,
                    &n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "JACK-IN-THE-BOX UPPERCUT!",
                );
                true
            }
            // 86 WaffleIronStompers
            AbilityEffectKind::PancakePressFlatten {
                radius_m,
                flatten_duration_secs,
                disc_speed_mps,
                disc_power_mps,
            } => {
                let center = fpos + Vector3::new(0.0, 0.30, 0.0);
                let p_flat = props.flatten_props_in_radius(center, radius_m, flatten_duration_secs);
                let n_flat = npcs.flatten_npcs_in_radius(center, radius_m, flatten_duration_secs);
                let _rattle =
                    props.apply_radial_impulse_with_freeze(center, radius_m * 0.65, 9.5, queue);

                let start = fpos + fwd * 0.95 + Vector3::new(0.0, 0.62, 0.0);
                self.waffle_active = true;
                self.waffle_pos = start;
                self.waffle_vel =
                    fwd * disc_speed_mps.clamp(12.0, 34.0) + Vector3::new(0.0, 1.4, 0.0);
                self.waffle_remaining_secs = WAFFLE_LIFETIME_SECS;
                self.waffle_power_mps = disc_power_mps.clamp(10.0, 32.0);
                self.waffle_flatten_secs = flatten_duration_secs.clamp(2.0, 8.0);
                if self.waffle_disc.is_instance_valid() {
                    self.waffle_disc.set_global_position(start);
                    self.waffle_disc.set_scale(Vector3::new(0.84, 0.14, 0.84));
                    self.waffle_disc.set_visible(true);
                }

                self.trigger_ring(center, radius_m, RingMatSlot::Gold);
                ferret.spawn_burst(center, 16, Color::from_rgb(0.96, 0.74, 0.24), 6.2, 0.15);
                juice.spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, radius_m, 0.48, true);
                juice.emit_burst(
                    center,
                    ParticleStyle::Smoke,
                    14,
                    Color::from_rgb(0.96, 0.86, 0.58),
                    5.4,
                    0.22,
                    1.1,
                );
                juice.emit_burst(
                    center,
                    ParticleStyle::Spark,
                    20,
                    Color::from_rgb(1.0, 0.78, 0.20),
                    8.2,
                    0.15,
                    2.3,
                );
                juice.spawn_light_flash(center, Color::from_rgb(1.0, 0.76, 0.22), 4.8, 11.0, 0.30);
                audio.play(SfxKind::WoodCrash, -0.14, -1.5);
                audio.play(SfxKind::WindWhoosh, 0.24, -4.0);
                camera.add_shake(0.36);
                camera.add_fov_punch(5.5);
                if p_flat > 0 {
                    activities.on_prop_impact(p_flat as u32);
                }
                if p_flat + n_flat > 0 {
                    let pts = scale_points(95 + ((p_flat + n_flat) as u32) * 28, chaos_mult);
                    chaos.award_stunt("PANCAKE PRESS FLATTEN!", pts, Some(nearest_landmark));
                }
                true
            }
            // 87 DadSocksSandals
            AbilityEffectKind::LawnPridePowerStride {
                range_m,
                half_angle_cos,
                mow_power_mps,
                cringe_radius_m,
                cringe_power_mps,
            } => {
                let origin = fpos + Vector3::new(0.0, 0.42, 0.0);
                let p_hits = props.apply_cone_impulse_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    mow_power_mps,
                    0.34,
                    queue,
                );
                let n_hits = npcs.apply_cone_ragdoll_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    cringe_power_mps,
                    queue,
                );
                let startled = npcs.startle_in_radius(origin, cringe_radius_m);
                self.trigger_cone(
                    origin + fwd * 0.5,
                    fwd,
                    range_m * 0.78,
                    ConeMatSlot::LawnGreen,
                );
                self.trigger_ring(
                    origin + fwd * 1.4,
                    cringe_radius_m * 0.75,
                    RingMatSlot::Green,
                );
                ferret.spawn_burst(
                    origin + fwd * 1.5,
                    16,
                    Color::from_rgb(0.34, 0.86, 0.28),
                    6.4,
                    0.15,
                );
                juice.emit_directional(
                    origin + fwd * 1.2,
                    fwd,
                    0.48,
                    ParticleStyle::Confetti,
                    24,
                    Color::from_rgb(0.32, 0.88, 0.26),
                    9.0,
                    0.14,
                    1.4,
                );
                juice.emit_burst(
                    origin + fwd * 1.5,
                    ParticleStyle::Smoke,
                    12,
                    Color::from_rgb(0.54, 0.88, 0.36),
                    5.2,
                    0.20,
                    1.1,
                );
                juice.spawn_light_flash(
                    origin + fwd * 1.5,
                    Color::from_rgb(0.38, 0.92, 0.28),
                    4.0,
                    9.0,
                    0.26,
                );
                audio.play(SfxKind::WindWhoosh, -0.14, -2.0);
                audio.play(SfxKind::ClownHonk, -0.18, -4.5);
                camera.add_shake(0.28);
                camera.add_fov_punch(4.5);
                report_hits(
                    p_hits,
                    &n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "LAWN-PRIDE MOW STRIPE!",
                );
                if startled > 0 {
                    let pts = scale_points((startled as u32) * 24, chaos_mult);
                    chaos.award_stunt("DAD-JOKE CRINGE RECOIL!", pts, Some(nearest_landmark));
                }
                true
            }
            // 88 WetCementBoots
            AbilityEffectKind::QuickDrySidewalkTrap {
                puddle_count,
                max_live,
                puddle_radius_m,
                lock_duration_secs,
            } => {
                self.trigger_cement_puddles(
                    fpos,
                    fwd,
                    puddle_count,
                    max_live,
                    puddle_radius_m,
                    lock_duration_secs,
                    chaos_mult,
                    ferret,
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
                true
            }
            // 89 DiggingPaws
            AbilityEffectKind::FrenziedFerretExcavation {
                speed_mult,
                clod_speed_mps,
                clod_radius_m,
                clod_power_mps,
                ..
            } => {
                ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
                self.digging_clod_speed_mps = clod_speed_mps.clamp(10.0, 32.0);
                self.digging_clod_radius_m = clod_radius_m.clamp(3.0, 12.0);
                self.digging_clod_power_mps = clod_power_mps.clamp(10.0, 30.0);
                self.digging_emit_accum_secs = DIGGING_EMIT_INTERVAL_SECS;
                self.digging_clod_seq = 0;
                let rear = fpos - fwd * 0.55 + Vector3::new(0.0, 0.25, 0.0);
                ferret.spawn_burst(rear, 14, Color::from_rgb(0.46, 0.30, 0.16), 6.0, 0.14);
                juice.emit_directional(
                    rear,
                    -fwd,
                    0.45,
                    ParticleStyle::Smoke,
                    14,
                    Color::from_rgb(0.52, 0.36, 0.20),
                    8.2,
                    0.20,
                    1.0,
                );
                audio.play(SfxKind::WoodCrash, 0.24, -2.5);
                camera.add_shake(0.18);
                camera.add_fov_punch(5.0);
                true
            }
            // 90 BoomerangDisc
            AbilityEffectKind::SixBounceRicochetThrow {
                max_bounces,
                disc_speed_mps,
                chain_radius_m,
                hit_power_mps,
            } => {
                self.trigger_boomerang(
                    fpos,
                    fwd,
                    max_bounces,
                    disc_speed_mps,
                    chain_radius_m,
                    hit_power_mps,
                    ferret,
                    props,
                    npcs,
                    audio,
                    camera,
                    juice,
                );
                true
            }
            // 91 HyperWinchCoupler
            AbilityEffectKind::DualObjectEnergyWinch {
                range_m,
                max_pair_dist_m,
                pull_speed_mps,
                duration_secs,
            } => {
                self.trigger_winch(
                    fpos,
                    fwd,
                    range_m,
                    max_pair_dist_m,
                    pull_speed_mps,
                    duration_secs,
                    chaos_mult,
                    ferret,
                    props,
                    npcs,
                    chaos,
                    audio,
                    camera,
                    nearest_landmark,
                    juice,
                );
                true
            }
            // 92 HeliumBalloonBunch
            AbilityEffectKind::BuoyancyTieUp {
                range_m,
                max_balloons,
                duration_secs,
                ..
            } => {
                self.trigger_helium_balloon(
                    fpos,
                    fwd,
                    range_m,
                    max_balloons,
                    duration_secs,
                    chaos_mult,
                    ferret,
                    props,
                    npcs,
                    chaos,
                    activities,
                    audio,
                    camera,
                    nearest_landmark,
                    juice,
                );
                true
            }
            // 93 CustardPiePlatter
            AbilityEffectKind::WhippedCreamBullseye {
                range_m,
                pie_speed_mps,
                splat_radius_m,
                blind_duration_secs,
            } => {
                self.trigger_custard_pie(
                    fpos,
                    fwd,
                    range_m,
                    pie_speed_mps,
                    splat_radius_m,
                    blind_duration_secs,
                    ferret,
                    audio,
                    camera,
                    juice,
                );
                true
            }
            // 94 RubberChicken
            AbilityEffectKind::ContagiousSquawkBounce {
                range_m,
                radius_m,
                bounce_duration_secs,
                slap_power_mps,
            } => {
                self.trigger_rubber_chicken(
                    fpos,
                    fwd,
                    range_m,
                    radius_m,
                    bounce_duration_secs,
                    slap_power_mps,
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
            // 95 GiantFoamFinger
            AbilityEffectKind::JumbotronMegaPoke {
                range_m,
                radius_m,
                home_run_speed_mps,
                up_lift_mps,
            } => {
                self.trigger_foam_finger(
                    fpos,
                    fwd,
                    range_m,
                    radius_m,
                    home_run_speed_mps,
                    up_lift_mps,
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
            // 96 DadBbqTongs
            AbilityEffectKind::ClickClickBurgerFlip {
                range_m,
                half_angle_cos,
                flip_y_mps,
                flip_out_mps,
            } => {
                self.trigger_bbq_tongs(
                    fpos,
                    fwd,
                    range_m,
                    half_angle_cos,
                    flip_y_mps,
                    flip_out_mps,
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
            // 97 KaraokeMic
            AbilityEffectKind::AutoTunedPowerBallad {
                radius_m,
                pulse_power_mps,
                ..
            } => {
                self.karaoke_radius_m = radius_m.clamp(5.0, 20.0);
                self.karaoke_pulse_power_mps = pulse_power_mps.clamp(8.0, 28.0);
                self.karaoke_pulse_accum_secs = 0.0;
                self.karaoke_sfx_accum_secs = 0.0;
                self.karaoke_note_step = 1;
                ferret.dook_timer = 0.75;
                activities.on_dook_burst();
                let center = fpos + Vector3::new(0.0, 0.55, 0.0);
                self.spawn_karaoke_ring(center);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center,
                    self.karaoke_radius_m,
                    self.karaoke_pulse_power_mps * 0.82,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    self.karaoke_radius_m * 0.72,
                    self.karaoke_pulse_power_mps * 0.80,
                    queue,
                );
                let _startled = npcs.startle_in_radius(center, self.karaoke_radius_m * 1.15);
                ferret.spawn_burst(center, 16, Color::from_rgb(0.98, 0.42, 0.84), 6.2, 0.15);
                juice.spawn_impact_shockwave(
                    center,
                    VFX_COLOR_SLOT_DISCO,
                    self.karaoke_radius_m * 0.72,
                    0.52,
                    false,
                );
                juice.emit_confetti(center, 26, 8.2);
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    16,
                    Color::from_rgb(1.0, 0.36, 0.84),
                    6.2,
                    0.15,
                    2.4,
                );
                juice.spawn_light_flash(center, Color::from_rgb(1.0, 0.34, 0.84), 5.0, 12.0, 0.34);
                audio.play(SfxKind::KaraokeSinging, 0.0, -1.5);
                camera.add_shake(0.28);
                camera.add_fov_punch(5.5);
                report_hits(
                    p_hits,
                    &n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "AUTO-TUNED POWER BALLAD!",
                );
                true
            }
            // 98 TaxAuditBriefcase
            AbilityEffectKind::AssetSeizureSlam {
                radius_m,
                slam_power_mps,
                ..
            } => {
                self.trigger_tax_audit(
                    fpos,
                    radius_m,
                    slam_power_mps,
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
            // 99 EndlessReceipt
            AbilityEffectKind::TenMeterCouponWhip {
                duration_secs,
                range_m,
                half_angle_cos,
                whip_power_mps,
            } => {
                self.trigger_receipt_whip(
                    fpos,
                    fwd,
                    duration_secs,
                    range_m,
                    half_angle_cos,
                    whip_power_mps,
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
            _ => false,
        }
    }

    /// Advance all Pack 3B pooled world gizmos, solid Hard-Light walls, puddles, projectiles,
    /// winches, floating balloons, and sustained overlays at 60 Hz with zero heap allocations.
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
        let world_dt = safe_dt * resolve_world_time_scale(outcome);
        self.vfx_time_secs += safe_dt;

        let fpos = ferret.pos();
        let fwd = normalize_horiz_vec3(ferret.forward());
        let chaos_mult = ferret.gear.chaos_score_mult();

        // 75. TubeManPack waving inflatable + 0.22s swat cadence.
        self.step_tube_man(
            safe_dt,
            outcome.tube_man_active,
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

        // 76. BubbleWrapCape glowing pop shield + proximity rebound pulse.
        self.step_bubble_wrap(
            safe_dt,
            outcome.bubble_wrap_active,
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

        // 77. EspressoIvPack jittery trail & steam aura.
        self.step_espresso(
            safe_dt,
            outcome.espresso_active,
            fpos,
            fwd,
            ferret,
            npcs,
            juice,
        );

        // 78. SockThiefCape tumbling loot & sock trap.
        self.step_sock_heist(
            world_dt,
            chaos_mult,
            ferret,
            npcs,
            chaos,
            activities,
            audio,
            map,
            nearest_landmark,
            juice,
        );

        // 79. VelvetRopeBelt stanchions & ropes timer.
        self.step_velvet_rope(world_dt);

        // 80. MagClingWalkers cyan magnetic paw-ring & clutter tug.
        self.step_mag_cling(
            safe_dt,
            outcome.mag_cling_active,
            fpos,
            ferret,
            props,
            juice,
        );

        // 81. HorizonFlipperPaws translucent tilted violet gravity dome & 60 Hz sideways pull.
        self.step_horizon_flip(safe_dt, outcome, ferret, props, npcs, activities, juice);

        // 82. ZeroFrictionBooties gleaming cyan slick-lane trail.
        self.step_slick_lane(
            safe_dt,
            world_dt,
            outcome.slick_lane_active,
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

        // 83. HardLightPaws solid Jolt Tron light-cycle ribbon walls.
        self.step_light_walls(
            safe_dt,
            world_dt,
            outcome.hard_light_active,
            fpos,
            fwd,
            chaos_mult,
            ferret,
            npcs,
            chaos,
            activities,
            audio,
            map,
            queue,
            nearest_landmark,
            juice,
        );

        // 84. SharkChompSlippers gliding grey dorsal fin + biting radial contact launch.
        self.step_shark_skim(
            safe_dt,
            outcome.shark_skim_active,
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

        // 85. JackInBoxClogs telescoping spring coil visual.
        self.step_jack_spring(safe_dt);

        // 86. WaffleIronStompers spinning golden waffle frisbee projectile.
        self.step_waffle_disc(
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

        // 88. WetCementBoots 60 Hz concrete puddle ankle-lock checks.
        self.step_cement_puddles(
            world_dt,
            chaos_mult,
            ferret,
            npcs,
            chaos,
            activities,
            audio,
            queue,
            nearest_landmark,
            juice,
        );

        // 89. DiggingPaws 2.2s back-kick rooster-tail clods + rearward blast.
        self.step_digging(
            safe_dt,
            world_dt,
            outcome.digging_active,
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

        // 90. BoomerangDisc 6-bounce auto-ricochet & return curve.
        self.step_boomerang(
            safe_dt,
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

        // 91. HyperWinchCoupler dual-object plasma bungee slam.
        self.step_winch_links(
            world_dt,
            chaos_mult,
            ferret,
            props,
            npcs,
            chaos,
            activities,
            audio,
            camera,
            nearest_landmark,
            juice,
        );

        // 92. HeliumBalloonBunch pooled balloons riding floating targets skyward.
        self.step_balloons(world_dt, ferret, props, npcs, audio, juice);

        // 93. CustardPiePlatter arcing pies + whipped-cream blind splat.
        self.step_custard_pies(
            safe_dt,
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

        // 96. DadBbqTongs mandatory second CLACK!
        if self.tong_second_click_timer_secs > 0.0 {
            self.tong_second_click_timer_secs =
                (self.tong_second_click_timer_secs - safe_dt).max(0.0);
            if self.tong_second_click_timer_secs <= 0.0 {
                audio.play(SfxKind::TongClack, 0.14, -1.5);
            }
        }

        // 97. KaraokeMic 3.5s walking neon music rings.
        self.step_karaoke(
            safe_dt,
            outcome.karaoke_active,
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

        // 98. TaxAuditBriefcase fluttering white/gold tax forms.
        self.step_audit_papers(world_dt, map);

        // 99. EndlessReceipt sweeping 10 m white coupon ribbon bar.
        self.step_receipt_whip(
            safe_dt,
            outcome.receipt_whip_active,
            fpos,
            fwd,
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

        // Shared transient VFX (shockwave ring, directional cone, foam finger poke beam).
        self.step_transient_vfx(safe_dt);
    }

    // -----------------------------------------------------------------------
    // Trigger helpers
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn trigger_sock_heist(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        dash_speed_mps: f32,
        vacuum_radius_m: f32,
        sock_trap_radius_m: f32,
        trap_power_mps: f32,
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
        let cur = ferret.live_velocity();
        let dash = compute_ferret_dash_vel(
            [cur.x, cur.y, cur.z],
            [fwd.x, fwd.y, fwd.z],
            dash_speed_mps,
            0.9,
        );
        apply_ferret_velocity(ferret, arr_to_vec3(dash), false);

        let origin = fpos + Vector3::new(0.0, 0.45, 0.0);
        let vac_range = vacuum_radius_m.max(12.0);
        let half_cos = 45.0_f32.to_radians().cos();
        props.collect_props_in_cone(
            origin,
            fwd,
            vac_range,
            half_cos,
            12,
            &mut self.scratch_props,
        );
        let pull_anchor = origin + fwd * 1.4;
        let mut p_hits = 0_usize;
        for &rid_id in &self.scratch_props {
            if let Some(ppos) = props.prop_pos_by_rid_id(rid_id) {
                let to_ferret = (pull_anchor - ppos).normalized_or_zero();
                let vel = to_ferret * 16.5 + Vector3::new(0.0, 5.2, 0.0);
                if props.slam_prop_by_rid_id(rid_id, vel, queue) {
                    p_hits += 1;
                }
            }
        }
        let _extra_pull =
            props.step_slipstream_pull(origin + fwd * 3.0, -fwd, vac_range, 15.0, 0.10);
        let startled = npcs.startle_in_radius(origin, vac_range);

        let trap_pos = fpos - fwd * 1.0 + Vector3::new(0.0, 0.28, 0.0);
        self.sock_trap_pos = trap_pos;
        self.sock_trap_radius_m = sock_trap_radius_m.clamp(2.0, 8.0);
        self.sock_trap_power_mps = trap_power_mps.clamp(8.0, 28.0);
        self.sock_trap_remaining_secs = SOCK_TRAP_LIFETIME_SECS;

        let right = Vector3::new(-fwd.z, 0.0, fwd.x);
        for i in 0..SOCK_LOOT_POOL_CAP {
            let ord = self.alloc_order();
            let angle = (i as f32) * (TAU / SOCK_LOOT_POOL_CAP as f32);
            let vel = (-fwd * 4.5 + right * (angle.cos() * 4.8) + fwd * (angle.sin() * 2.4))
                + Vector3::new(0.0, 5.8 + (i % 3) as f32 * 1.1, 0.0);
            let slot = &mut self.sock_loot[i];
            slot.active = true;
            slot.pos = trap_pos + Vector3::new(0.0, 0.25, 0.0);
            slot.vel = vel;
            slot.remaining_secs = 1.65;
            slot.spawn_order = ord;
            if slot.mesh.is_instance_valid() {
                slot.mesh.set_global_position(slot.pos);
                slot.mesh.set_scale(Vector3::new(0.32, 0.18, 0.44));
                slot.mesh.set_visible(true);
            }
        }

        let trap_props = props.apply_radial_impulse_with_freeze(
            trap_pos,
            self.sock_trap_radius_m,
            self.sock_trap_power_mps * 0.72,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            trap_pos,
            self.sock_trap_radius_m,
            self.sock_trap_power_mps * 0.85,
            queue,
        );

        self.trigger_cone(
            origin + fwd * 0.5,
            fwd,
            vac_range * 0.65,
            ConeMatSlot::HeistPink,
        );
        ferret.spawn_burst(trap_pos, 16, Color::from_rgb(0.96, 0.38, 0.56), 6.4, 0.15);
        ferret.spawn_burst(
            origin + fwd * 1.6,
            10,
            Color::from_rgb(0.98, 0.96, 0.92),
            5.6,
            0.13,
        );
        juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_PURPLE, 0.30);
        juice.emit_directional(
            origin + fwd * 0.5,
            fwd,
            0.45,
            ParticleStyle::Smoke,
            14,
            Color::from_rgb(0.96, 0.48, 0.68),
            8.2,
            0.20,
            1.2,
        );
        juice.emit_confetti(trap_pos, 18, 7.0);
        juice.spawn_light_flash(trap_pos, Color::from_rgb(0.98, 0.40, 0.62), 3.8, 8.5, 0.24);
        audio.play(SfxKind::WindWhoosh, 0.20, -2.0);
        audio.play(SfxKind::SlipWhistle, 0.12, -4.0);
        camera.add_shake(0.26);
        camera.add_fov_punch(6.0);
        report_hits(
            p_hits + trap_props,
            &n_hits,
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "BAREFOOT SOCK HEIST!",
        );
        if startled > 0 {
            let pts = scale_points((startled as u32) * 20, chaos_mult);
            chaos.award_stunt("SHOE PANIC!", pts, Some(nearest_landmark));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_velvet_rope(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        duration_secs: f32,
        rope_width_m: f32,
        attract_radius_m: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let (post_arrs, yaw) = compute_stanchion_post_positions(
            [fpos.x, fpos.y, fpos.z],
            [fwd.x, fwd.y, fwd.z],
            rope_width_m,
        );
        let mut grounded_posts = [Vector3::ZERO; STANCHION_POST_COUNT];
        let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
        for i in 0..STANCHION_POST_COUNT {
            let p = post_arrs[i];
            let gy = compute_gizmo_ground_y(fpos.y, map.height(p[0], p[2]));
            let world_p = Vector3::new(p[0], gy, p[2]);
            grounded_posts[i] = world_p;
            if self.stanchion_posts[i].is_instance_valid() {
                self.stanchion_posts[i].set_global_transform(Transform3D::new(basis, world_p));
                self.stanchion_posts[i].set_visible(true);
            }
        }
        for i in 0..STANCHION_ROPE_COUNT {
            let a = grounded_posts[i] + Vector3::new(0.0, STANCHION_ROPE_HEIGHT_M, 0.0);
            let b = grounded_posts[i + 1] + Vector3::new(0.0, STANCHION_ROPE_HEIGHT_M, 0.0);
            update_beam_mesh(&mut self.stanchion_ropes[i], a, b, 0.08);
        }
        self.velvet_rope_remaining_secs = duration_secs.clamp(2.0, 12.0);

        let barrier_center = (grounded_posts[1] + grounded_posts[2]) * 0.5;
        let queued = npcs.trigger_vip_queue(barrier_center, fwd, attract_radius_m, duration_secs);
        self.trigger_ring(
            barrier_center + Vector3::new(0.0, 0.25, 0.0),
            4.8,
            RingMatSlot::Gold,
        );
        ferret.spawn_burst(
            barrier_center + Vector3::new(0.0, 0.7, 0.0),
            14,
            Color::from_rgb(0.92, 0.16, 0.28),
            5.0,
            0.14,
        );
        juice.spawn_impact_shockwave(
            barrier_center + Vector3::new(0.0, 0.25, 0.0),
            VFX_COLOR_SLOT_GOLD,
            5.2,
            0.42,
            false,
        );
        juice.emit_burst(
            barrier_center + Vector3::new(0.0, 0.7, 0.0),
            ParticleStyle::Spark,
            18,
            Color::from_rgb(1.0, 0.84, 0.24),
            6.2,
            0.13,
            2.3,
        );
        juice.spawn_light_flash(
            barrier_center + Vector3::new(0.0, 0.8, 0.0),
            Color::from_rgb(1.0, 0.78, 0.24),
            4.0,
            9.0,
            0.28,
        );
        audio.play(SfxKind::HoardChime, -0.05, -2.0);
        camera.add_shake(0.18);
        camera.add_fov_punch(3.5);
        if queued > 0 {
            let pts = scale_points(70 + (queued as u32) * 30, chaos_mult);
            chaos.award_stunt("VIP QUEUE FORMED!", pts, Some(nearest_landmark));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_cement_puddles(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        puddle_count: usize,
        max_live: usize,
        puddle_radius_m: f32,
        lock_duration_secs: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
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
        let cap = max_live.clamp(1, CEMENT_PUDDLE_POOL_CAP);
        let count = puddle_count.clamp(1, ABILITY_CEMENT_PUDDLE_COUNT);
        let offsets =
            compute_cement_puddle_offsets([fpos.x, fpos.y, fpos.z], [fwd.x, fwd.y, fwd.z]);
        let safe_r = puddle_radius_m.clamp(1.0, 4.5);
        let safe_lock = lock_duration_secs.clamp(1.5, 10.0);
        let mut total_trapped = 0_usize;

        for &pos_arr in offsets.iter().take(count) {
            let idx = select_pool_slot_index(
                &self.cement_puddles[..cap],
                |p| !p.active,
                |p| p.spawn_order,
            );
            let gy = compute_gizmo_ground_y(fpos.y, map.height(pos_arr[0], pos_arr[2]));
            let world_pos = Vector3::new(pos_arr[0], gy + 0.03, pos_arr[2]);
            let ord = self.alloc_order();
            let slot = &mut self.cement_puddles[idx];
            slot.active = true;
            slot.pos = world_pos;
            slot.remaining_secs = CEMENT_PUDDLE_LIFETIME_SECS;
            slot.radius_m = safe_r;
            slot.lock_duration_secs = safe_lock;
            slot.spawn_order = ord;
            if slot.node.is_instance_valid() {
                let s = ((safe_r * 2.0) / CEMENT_PUDDLE_DIAMETER_M).clamp(0.75, 1.85);
                slot.node.set_global_position(world_pos);
                slot.node.set_scale(Vector3::new(s, 1.0, s));
                slot.node.set_visible(true);
            }
            let hits = npcs.trigger_cement_trap(world_pos, safe_r, safe_lock, queue);
            if !hits.is_empty() {
                total_trapped += hits.len();
                award_npc_hits(&hits, chaos_mult, chaos, activities, audio);
            }
            ferret.spawn_burst(
                world_pos + Vector3::new(0.0, 0.20, 0.0),
                6,
                Color::from_rgb(0.62, 0.64, 0.66),
                4.4,
                0.13,
            );
            juice.emit_burst(
                world_pos + Vector3::new(0.0, 0.22, 0.0),
                ParticleStyle::Splash,
                14,
                Color::from_rgb(0.62, 0.65, 0.68),
                6.0,
                0.16,
                1.2,
            );
        }

        audio.play(SfxKind::Splash, -0.26, -2.0);
        camera.add_shake(0.24);
        camera.add_fov_punch(3.5);
        if total_trapped > 0 {
            let pts = scale_points(90 + (total_trapped as u32) * 40, chaos_mult);
            chaos.award_stunt("CONCRETE SHOES!", pts, Some(nearest_landmark));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_boomerang(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        max_bounces: usize,
        disc_speed_mps: f32,
        chain_radius_m: f32,
        hit_power_mps: f32,
        ferret: &mut FerretAgent,
        props: &PropWorld,
        npcs: &NpcWorld,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        juice: &mut WorldVfxJuice,
    ) {
        let start = fpos + fwd * 0.85 + Vector3::new(0.0, 0.62, 0.0);
        let speed = disc_speed_mps.clamp(14.0, 36.0);
        let chain_r = chain_radius_m.clamp(5.0, 22.0);
        let first_target = self.find_initial_cone_target(start, fwd, chain_r, 0.35, props, npcs);
        let init_vel = if let Some((t, tpos)) = first_target {
            let _tracked = t;
            arr_to_vec3(compute_boomerang_next_dir(
                [start.x, start.y, start.z],
                [tpos.x, tpos.y, tpos.z],
                speed,
            ))
        } else {
            fwd * speed
        };

        self.boomerang_phase = BoomerangPhase::Ricocheting {
            pos: start,
            vel: init_vel,
            speed_mps: speed,
            chain_radius_m: chain_r,
            hit_power_mps: hit_power_mps.clamp(10.0, 32.0),
            bounces_done: 0,
            max_bounces: max_bounces.clamp(1, ABILITY_BOOMERANG_MAX_BOUNCES),
            age_secs: 0.0,
            target: first_target.map(|(t, _)| t),
            visited: [None; ABILITY_BOOMERANG_MAX_BOUNCES],
            visited_len: 0,
        };
        if self.boomerang_node.is_instance_valid() {
            self.boomerang_node.set_global_position(start);
            self.boomerang_node.set_visible(true);
        }
        ferret.spawn_burst(start, 10, Color::from_rgb(0.24, 0.56, 1.0), 5.4, 0.13);
        juice.emit_burst(
            start,
            ParticleStyle::Spark,
            14,
            Color::from_rgb(0.24, 0.62, 1.0),
            6.8,
            0.13,
            2.3,
        );
        juice.spawn_light_flash(start, Color::from_rgb(0.28, 0.68, 1.0), 3.6, 8.0, 0.20);
        audio.play(SfxKind::WindWhoosh, 0.24, -2.5);
        camera.add_shake(0.16);
        camera.add_fov_punch(3.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_winch(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        range_m: f32,
        max_pair_dist_m: f32,
        pull_speed_mps: f32,
        duration_secs: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let origin = fpos + Vector3::new(0.0, 0.52, 0.0);
        let safe_range = range_m.clamp(6.0, 30.0);
        let safe_pair = max_pair_dist_m.clamp(4.0, 26.0);
        let pair_opt = self
            .find_winch_pair(origin, fwd, safe_range, 0.25, safe_pair, props, npcs)
            .or_else(|| {
                self.find_winch_pair(origin, fwd, safe_range, -1.0, safe_pair, props, npcs)
            });

        let Some((target_a, pos_a, target_b, pos_b)) = pair_opt else {
            ferret.spawn_burst(
                origin + fwd * 1.4,
                8,
                Color::from_rgb(0.18, 0.90, 1.0),
                4.6,
                0.12,
            );
            audio.play(SfxKind::LaserZap, 0.22, -4.0);
            return;
        };

        let idx = select_pool_slot_index(&self.winch_links, |w| !w.active, |w| w.spawn_order);
        let ord = self.alloc_order();
        let pull = pull_speed_mps.clamp(10.0, 34.0);
        let slot = &mut self.winch_links[idx];
        slot.active = true;
        slot.target_a = target_a;
        slot.target_b = target_b;
        slot.pull_speed_mps = pull;
        slot.remaining_secs = duration_secs.clamp(0.8, 5.0);
        slot.slammed = false;
        slot.spawn_order = ord;
        update_beam_mesh(&mut slot.beam, pos_a, pos_b, 0.11);
        place_orb(&mut slot.cap_a, pos_a, 0.30);
        place_orb(&mut slot.cap_b, pos_b, 0.30);

        if let (TrackedTarget::Prop(a), TrackedTarget::Prop(b)) = (target_a, target_b) {
            let _pulled = props.apply_winch_pull_between_props(a, b, pull);
        }

        ferret.spawn_burst(pos_a, 10, Color::from_rgb(0.18, 0.92, 1.0), 5.2, 0.13);
        ferret.spawn_burst(pos_b, 10, Color::from_rgb(0.18, 0.92, 1.0), 5.2, 0.13);
        juice.spawn_lightning_arc(pos_a, pos_b, 0.26);
        juice.emit_burst(
            pos_a,
            ParticleStyle::Spark,
            12,
            Color::from_rgb(0.18, 0.94, 1.0),
            6.4,
            0.13,
            2.5,
        );
        juice.emit_burst(
            pos_b,
            ParticleStyle::Spark,
            12,
            Color::from_rgb(0.18, 0.94, 1.0),
            6.4,
            0.13,
            2.5,
        );
        audio.play(SfxKind::LaserZap, 0.14, -2.0);
        camera.add_shake(0.24);
        camera.add_fov_punch(4.0);
        let pts = scale_points(85, chaos_mult);
        chaos.award_stunt("PLASMA WINCH COUPLED!", pts, Some(nearest_landmark));
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_helium_balloon(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        range_m: f32,
        max_balloons: u8,
        duration_secs: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let origin = fpos + Vector3::new(0.0, 0.55, 0.0);
        let safe_range = range_m.clamp(3.0, 18.0);
        let safe_dur = duration_secs.clamp(2.5, 16.0);
        let max_stack = max_balloons.max(1);

        let target_opt = self
            .find_initial_cone_target(origin, fwd, safe_range, 0.35, props, npcs)
            .or_else(|| {
                self.find_initial_cone_target(origin, fwd, safe_range * 0.75, -1.0, props, npcs)
            });

        let idx = select_pool_slot_index(&self.balloons, |b| !b.active, |b| b.spawn_order);
        let ord = self.alloc_order();

        if let Some((target, tpos)) = target_opt {
            let count = match target {
                TrackedTarget::Prop(rid_id) => {
                    props.attach_helium_balloon_to_prop(rid_id, safe_dur)
                }
                TrackedTarget::Npc(npc_id) => npcs.attach_helium_balloon_to_npc(npc_id, safe_dur),
            };
            if count > 0 {
                let stack_slot = count.min(max_stack).saturating_sub(1);
                let is_npc = matches!(target, TrackedTarget::Npc(_));
                let off = compute_balloon_bouquet_offset(
                    stack_slot,
                    self.vfx_time_secs,
                    self.balloons[idx].sway_seed,
                    is_npc,
                );
                let world_p = tpos + arr_to_vec3(off);
                let slot = &mut self.balloons[idx];
                slot.active = true;
                slot.anchor = BalloonAnchor::Target(target);
                slot.remaining_secs = safe_dur;
                slot.stack_slot = stack_slot;
                slot.spawn_order = ord;
                if slot.node.is_instance_valid() {
                    slot.node.set_global_position(world_p);
                    slot.node.set_rotation(Vector3::ZERO);
                    slot.node.set_visible(true);
                }
                ferret.spawn_burst(world_p, 10, Color::from_rgb(0.98, 0.38, 0.56), 4.4, 0.13);
                juice.emit_burst(
                    world_p,
                    ParticleStyle::FloatingGlow,
                    14,
                    Color::from_rgb(1.0, 0.44, 0.72),
                    4.6,
                    0.14,
                    2.1,
                );
                juice.spawn_light_flash(world_p, Color::from_rgb(1.0, 0.48, 0.76), 3.0, 6.5, 0.20);
                audio.play(SfxKind::BalloonSqueak, (stack_slot as f32) * 0.08, -2.0);
                camera.add_shake(0.10);
                match target {
                    TrackedTarget::Prop(_) => {
                        let _cnt = activities.on_prop_impact(1);
                    }
                    TrackedTarget::Npc(_) => {
                        let _cnt = activities.on_ragdoll(1);
                    }
                }
                let pts = scale_points(55 + (count as u32) * 20, chaos_mult);
                chaos.award_stunt("HELIUM TIE-UP!", pts, Some(nearest_landmark));
                return;
            }
        }

        // Open-air release: float a bright stray balloon skyward that also ties onto brushed targets!
        let spawn_p = origin + fwd * 1.25 + Vector3::new(0.0, 0.45, 0.0);
        let slot = &mut self.balloons[idx];
        slot.active = true;
        slot.anchor = BalloonAnchor::FreeFloat {
            pos: spawn_p,
            vel: fwd * 2.8 + Vector3::new(0.0, BALLOON_FREE_RISE_SPEED_MPS, 0.0),
        };
        slot.remaining_secs = safe_dur;
        slot.stack_slot = 0;
        slot.spawn_order = ord;
        if slot.node.is_instance_valid() {
            slot.node.set_global_position(spawn_p);
            slot.node.set_rotation(Vector3::ZERO);
            slot.node.set_visible(true);
        }
        ferret.spawn_burst(spawn_p, 8, Color::from_rgb(0.98, 0.42, 0.62), 4.0, 0.12);
        juice.emit_burst(
            spawn_p,
            ParticleStyle::FloatingGlow,
            10,
            Color::from_rgb(1.0, 0.48, 0.76),
            4.2,
            0.13,
            2.0,
        );
        audio.play(SfxKind::BalloonSqueak, 0.12, -2.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_custard_pie(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        range_m: f32,
        pie_speed_mps: f32,
        splat_radius_m: f32,
        blind_duration_secs: f32,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        juice: &mut WorldVfxJuice,
    ) {
        let idx = select_pool_slot_index(&self.pies, |p| !p.active, |p| p.spawn_order);
        let ord = self.alloc_order();
        let speed = pie_speed_mps.clamp(10.0, 32.0);
        let start = fpos + fwd * 0.85 + Vector3::new(0.0, 0.68, 0.0);
        let vel = fwd * speed + Vector3::new(0.0, PIE_ARC_LIFT_MPS, 0.0);
        let max_flight = (range_m / speed.max(6.0)).clamp(0.65, 2.2);

        let slot = &mut self.pies[idx];
        slot.active = true;
        slot.pos = start;
        slot.vel = vel;
        slot.remaining_secs = max_flight;
        slot.splat_radius_m = splat_radius_m.clamp(1.6, 6.0);
        slot.blind_duration_secs = blind_duration_secs.clamp(1.5, 8.0);
        slot.spawn_order = ord;
        if slot.node.is_instance_valid() {
            slot.node.set_global_position(start);
            slot.node.set_visible(true);
        }
        ferret.spawn_burst(start, 8, Color::from_rgb(0.99, 0.96, 0.88), 4.2, 0.12);
        juice.emit_directional(
            start,
            fwd,
            0.26,
            ParticleStyle::Splash,
            10,
            Color::from_rgb(0.99, 0.96, 0.88),
            8.2,
            0.13,
            1.3,
        );
        audio.play(SfxKind::WindWhoosh, 0.24, -3.5);
        camera.add_shake(0.12);
        camera.add_fov_punch(3.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_rubber_chicken(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        range_m: f32,
        radius_m: f32,
        bounce_duration_secs: f32,
        slap_power_mps: f32,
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
        let origin = fpos + Vector3::new(0.0, 0.50, 0.0);
        let safe_range = range_m.clamp(3.0, 14.0);
        let safe_dur = bounce_duration_secs.clamp(2.0, 10.0);
        let slap_vel =
            (fwd + Vector3::new(0.0, 0.55, 0.0)).normalized() * slap_power_mps.clamp(10.0, 32.0);

        props.collect_props_in_cone(origin, fwd, safe_range, 0.30, 3, &mut self.scratch_props);
        npcs.collect_npcs_in_cone(origin, fwd, safe_range, 0.30, 3, &mut self.scratch_npcs);

        let mut p_hits = 0_usize;
        for &rid_id in &self.scratch_props {
            if props.apply_rubber_chicken_bounce_prop(rid_id, safe_dur) {
                let _slapped = props.slam_prop_by_rid_id(rid_id, slap_vel, queue);
                p_hits += 1;
            }
        }
        let mut n_hit_count = 0_usize;
        for &npc_id in &self.scratch_npcs {
            if npcs.apply_rubber_chicken_bounce_npc(npc_id, safe_dur) {
                if npcs.is_time_frozen() {
                    let _queued = npcs.queue_or_ragdoll_npc_by_id(npc_id, slap_vel, queue);
                }
                n_hit_count += 1;
            }
        }

        let slap_zone = origin + fwd * 1.8;
        if p_hits == 0 && n_hit_count == 0 {
            if let Some((prop_idx, _, _)) = props.find_nearest_prop(slap_zone, radius_m)
                && let Some(rid_id) = props.prop_rid_id(prop_idx)
                && props.apply_rubber_chicken_bounce_prop(rid_id, safe_dur)
            {
                let _slapped = props.slam_prop_by_rid_id(rid_id, slap_vel, queue);
                p_hits += 1;
            }
            if let Some(m) = npcs.find_nearest_biteable_npc(slap_zone, radius_m)
                && npcs.apply_rubber_chicken_bounce_npc(m.id, safe_dur)
            {
                n_hit_count += 1;
            }
        }

        self.trigger_ring(slap_zone, radius_m.max(2.5), RingMatSlot::Gold);
        ferret.spawn_burst(slap_zone, 16, Color::from_rgb(1.0, 0.88, 0.14), 6.2, 0.15);
        juice.spawn_impact_shockwave(
            slap_zone,
            VFX_COLOR_SLOT_GOLD,
            radius_m.max(3.2),
            0.42,
            false,
        );
        juice.emit_confetti(slap_zone, 20, 7.6);
        juice.emit_burst(
            slap_zone,
            ParticleStyle::Spark,
            16,
            Color::from_rgb(1.0, 0.88, 0.14),
            7.2,
            0.15,
            2.2,
        );
        juice.spawn_light_flash(slap_zone, Color::from_rgb(1.0, 0.88, 0.18), 4.2, 9.5, 0.26);
        audio.play(SfxKind::RubberSquawk, 0.0, -1.0);
        camera.add_shake(0.30);
        camera.add_fov_punch(5.0);
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        if n_hit_count > 0 {
            activities.on_ragdoll(n_hit_count as u32);
        }
        if p_hits + n_hit_count > 0 {
            let pts = scale_points(95 + ((p_hits + n_hit_count) as u32) * 35, chaos_mult);
            chaos.award_stunt("CONTAGIOUS SQUAWK-BOUNCE!", pts, Some(nearest_landmark));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_foam_finger(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        range_m: f32,
        radius_m: f32,
        home_run_speed_mps: f32,
        up_lift_mps: f32,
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
        let origin = fpos + Vector3::new(0.0, 0.54, 0.0);
        let safe_range = range_m.clamp(3.0, 14.0);
        let hr_vel = arr_to_vec3(compute_foam_finger_homerun_vel(
            [fwd.x, fwd.y, fwd.z],
            home_run_speed_mps,
            up_lift_mps,
        ));

        let target_opt = self
            .find_initial_cone_target(origin, fwd, safe_range, 0.35, props, npcs)
            .or_else(|| {
                self.find_initial_cone_target(
                    origin + fwd * 2.0,
                    fwd,
                    (radius_m * 1.6).clamp(2.5, 7.0),
                    -1.0,
                    props,
                    npcs,
                )
            });

        let mut impact_pos = origin + fwd * (safe_range * 0.65);
        let mut p_hits = 0_usize;
        let mut npc_hit_opt = None;

        if let Some((target, tpos)) = target_opt {
            impact_pos = tpos;
            match target {
                TrackedTarget::Prop(rid_id) => {
                    if props.slam_prop_by_rid_id(rid_id, hr_vel, queue) {
                        p_hits = 1;
                    }
                }
                TrackedTarget::Npc(npc_id) => {
                    npc_hit_opt = npcs.queue_or_ragdoll_npc_by_id(npc_id, hr_vel, queue);
                }
            }
        } else {
            p_hits = props.apply_cone_impulse_with_freeze(
                origin,
                fwd,
                safe_range,
                0.55,
                home_run_speed_mps,
                0.35,
                queue,
            );
            let fallback_npcs = npcs.apply_cone_ragdoll_with_freeze(
                origin,
                fwd,
                safe_range,
                0.55,
                home_run_speed_mps,
                queue,
            );
            if !fallback_npcs.is_empty() {
                award_npc_hits(&fallback_npcs, chaos_mult, chaos, activities, audio);
            }
        }

        self.foam_poke_timer_secs = FOAM_POKE_DURATION_SECS;
        update_beam_mesh(
            &mut self.foam_poke_beam,
            origin + fwd * 0.4,
            impact_pos,
            0.24,
        );
        place_orb(&mut self.foam_poke_tip, impact_pos, 0.65);
        self.trigger_ring(impact_pos, 5.2, RingMatSlot::Red);
        ferret.spawn_burst(impact_pos, 18, Color::from_rgb(0.98, 0.22, 0.22), 7.6, 0.16);
        ferret.spawn_burst(impact_pos, 12, Color::from_rgb(1.0, 0.90, 0.22), 6.8, 0.15);
        juice.spawn_impact_shockwave(impact_pos, VFX_COLOR_SLOT_GOLD, 9.5, 0.55, true);
        juice.emit_confetti(impact_pos, 36, 9.8);
        juice.emit_burst(
            impact_pos,
            ParticleStyle::Spark,
            28,
            Color::from_rgb(1.0, 0.26, 0.22),
            10.5,
            0.17,
            2.7,
        );
        juice.spawn_light_flash(
            impact_pos + Vector3::new(0.0, 0.6, 0.0),
            Color::from_rgb(1.0, 0.84, 0.22),
            6.5,
            15.0,
            0.38,
        );
        juice.trigger_hitstop(0.05);
        juice.trigger_screen_flash(0.45, [1.0, 0.85, 0.2]);
        audio.play(SfxKind::AirhornCheer, 0.0, -1.0);
        camera.add_shake(0.48);
        camera.add_fov_punch(8.0);

        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        if let Some(hit) = npc_hit_opt {
            award_npc_hits(&[hit], chaos_mult, chaos, activities, audio);
        }
        if p_hits > 0 || npc_hit_opt.is_some() {
            let pts = scale_points(165, chaos_mult);
            chaos.award_stunt("JUMBOTRON HOME RUN!", pts, Some(nearest_landmark));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_bbq_tongs(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        flip_y_mps: f32,
        flip_out_mps: f32,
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
        let origin = fpos + Vector3::new(0.0, 0.45, 0.0);
        let origin_arr = [origin.x, origin.y, origin.z];
        props.collect_props_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            8,
            &mut self.scratch_props,
        );
        npcs.collect_npcs_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            8,
            &mut self.scratch_npcs,
        );

        let mut p_hits = 0_usize;
        for &rid_id in &self.scratch_props {
            if let Some(tpos) = props.prop_pos_by_rid_id(rid_id) {
                let vel = compute_burger_flip_vel(
                    origin_arr,
                    [tpos.x, tpos.y, tpos.z],
                    flip_y_mps,
                    flip_out_mps,
                );
                if props.slam_prop_by_rid_id(rid_id, arr_to_vec3(vel), queue) {
                    p_hits += 1;
                }
            }
        }
        let mut n_flipped = 0_usize;
        for &npc_id in &self.scratch_npcs {
            if let Some(tpos) = npcs.npc_current_pos(npc_id) {
                let vel = compute_burger_flip_vel(
                    origin_arr,
                    [tpos.x, tpos.y, tpos.z],
                    flip_y_mps,
                    flip_out_mps,
                );
                if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(npc_id, arr_to_vec3(vel), queue)
                {
                    award_npc_hits(&[hit], chaos_mult, chaos, activities, audio);
                    n_flipped += 1;
                }
            }
        }

        // Mandatory double-click CLACK-CLACK!
        audio.play(SfxKind::TongClack, 0.0, -1.5);
        self.tong_second_click_timer_secs = TONG_DOUBLE_CLICK_DELAY_SECS;

        let grill_spot = origin + fwd * 1.9;
        self.trigger_ring(grill_spot, range_m * 0.65, RingMatSlot::Warm);
        ferret.spawn_burst(grill_spot, 14, Color::from_rgb(0.86, 0.86, 0.88), 5.2, 0.16);
        ferret.spawn_burst(grill_spot, 8, Color::from_rgb(1.0, 0.48, 0.16), 5.6, 0.13);
        juice.spawn_impact_shockwave(grill_spot, VFX_COLOR_SLOT_GOLD, range_m * 0.65, 0.44, false);
        juice.emit_burst(
            grill_spot,
            ParticleStyle::Smoke,
            18,
            Color::from_rgb(0.84, 0.82, 0.82),
            5.6,
            0.24,
            1.1,
        );
        juice.emit_burst(
            grill_spot,
            ParticleStyle::Spark,
            20,
            Color::from_rgb(1.0, 0.52, 0.14),
            8.4,
            0.14,
            2.5,
        );
        juice.spawn_light_flash(
            grill_spot,
            Color::from_rgb(1.0, 0.54, 0.16),
            4.8,
            10.5,
            0.30,
        );
        camera.add_shake(0.30);
        camera.add_fov_punch(5.0);

        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        if p_hits + n_flipped > 0 {
            let pts = scale_points(105 + ((p_hits + n_flipped) as u32) * 32, chaos_mult);
            chaos.award_stunt("720° BURGER FLIP!", pts, Some(nearest_landmark));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_tax_audit(
        &mut self,
        fpos: Vector3,
        radius_m: f32,
        slam_power_mps: f32,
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
        let center = fpos + Vector3::new(0.0, 0.45, 0.0);
        let p_hits =
            props.apply_radial_impulse_with_freeze(center, radius_m, slam_power_mps, queue);
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            center,
            radius_m,
            slam_power_mps * 0.88,
            queue,
        );
        let startled = npcs.startle_in_radius(center, radius_m * 1.35);

        // 60 fluttering white & gold paper particles (36 crisp white + 24 golden audit seals).
        ferret.spawn_burst(
            center + Vector3::new(0.0, 0.6, 0.0),
            AUDIT_WHITE_BURST_COUNT,
            Color::from_rgb(0.98, 0.98, 0.96),
            7.2,
            0.14,
        );
        ferret.spawn_burst(
            center + Vector3::new(0.0, 0.8, 0.0),
            AUDIT_GOLD_BURST_COUNT,
            Color::from_rgb(1.0, 0.84, 0.22),
            6.4,
            0.13,
        );

        // Launch 8 pooled 3D fluttering paper sheets.
        for (i, paper) in self.audit_papers.iter_mut().enumerate() {
            let ang = (i as f32) * (TAU / AUDIT_PAPER_POOL_CAP as f32);
            let out_spd = 3.2 + (i % 3) as f32 * 1.4;
            paper.active = true;
            paper.pos = center + Vector3::new(ang.cos() * 0.6, 0.85, ang.sin() * 0.6);
            paper.vel = Vector3::new(
                ang.cos() * out_spd,
                4.4 + (i % 2) as f32 * 1.5,
                ang.sin() * out_spd,
            );
            paper.remaining_secs = AUDIT_PAPER_LIFETIME_SECS;
            if paper.mesh.is_instance_valid() {
                paper.mesh.set_global_position(paper.pos);
                paper.mesh.set_scale(Vector3::new(0.38, 0.02, 0.50));
                paper.mesh.set_visible(true);
            }
        }

        self.trigger_ring(center, radius_m, RingMatSlot::Gold);
        juice.spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, radius_m, 0.55, true);
        juice.emit_confetti(center + Vector3::new(0.0, 0.7, 0.0), 40, 9.4);
        juice.emit_burst(
            center + Vector3::new(0.0, 0.6, 0.0),
            ParticleStyle::Spark,
            24,
            Color::from_rgb(1.0, 0.86, 0.22),
            9.2,
            0.16,
            2.5,
        );
        juice.spawn_light_flash(
            center + Vector3::new(0.0, 0.8, 0.0),
            Color::from_rgb(1.0, 0.86, 0.24),
            6.0,
            14.5,
            0.36,
        );
        juice.trigger_hitstop(0.045);
        juice.trigger_screen_flash(0.42, [1.0, 0.88, 0.28]);
        audio.play(SfxKind::CannonBoom, -0.08, -1.5);
        audio.play(SfxKind::HoardChime, 0.14, -2.0);
        camera.add_shake(0.46);
        camera.add_fov_punch(7.0);

        let bonus_pts = scale_points(
            180 + (p_hits as u32) * 30 + (n_hits.len() as u32) * 55 + (startled as u32) * 20,
            chaos_mult,
        );
        chaos.award_stunt(
            "AUDITED — ASSET SEIZURE!",
            bonus_pts,
            Some(nearest_landmark),
        );
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_receipt_whip(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        duration_secs: f32,
        range_m: f32,
        half_angle_cos: f32,
        whip_power_mps: f32,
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
        self.receipt_range_m = range_m.clamp(4.0, 14.0);
        self.receipt_half_angle_cos = half_angle_cos.clamp(-1.0, 0.95);
        self.receipt_whip_power_mps = whip_power_mps.clamp(10.0, 34.0);
        self.receipt_duration_secs = duration_secs.clamp(0.25, 2.0);
        self.receipt_elapsed_secs = 0.0;
        self.receipt_mid_pulse_done = false;

        let (p_hits, n_hits_buf, n_hits_len) =
            self.apply_receipt_whip_arc(fpos, fwd, props, npcs, queue);
        let n_hits = &n_hits_buf[..n_hits_len];
        self.update_receipt_ribbon_visual(true, fpos, fwd, 0.0);

        ferret.spawn_burst(
            fpos + fwd * 2.2 + Vector3::new(0.0, 0.55, 0.0),
            16,
            Color::from_rgb(0.98, 0.98, 0.96),
            6.8,
            0.14,
        );
        juice.emit_directional(
            fpos + fwd * 1.6 + Vector3::new(0.0, 0.55, 0.0),
            fwd,
            0.55,
            ParticleStyle::Confetti,
            24,
            Color::from_rgb(0.98, 0.98, 0.96),
            9.0,
            0.14,
            1.4,
        );
        juice.emit_burst(
            fpos + fwd * 2.5 + Vector3::new(0.0, 0.55, 0.0),
            ParticleStyle::Spark,
            14,
            Color::from_rgb(1.0, 0.24, 0.22),
            7.2,
            0.13,
            2.2,
        );
        juice.spawn_light_flash(
            fpos + fwd * 2.5 + Vector3::new(0.0, 0.7, 0.0),
            Color::from_rgb(1.0, 0.96, 0.92),
            4.0,
            9.5,
            0.24,
        );
        audio.play(SfxKind::ReceiptWhip, 0.0, -1.0);
        camera.add_shake(0.32);
        camera.add_fov_punch(5.5);

        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        if !n_hits.is_empty() {
            award_npc_hits(n_hits, chaos_mult, chaos, activities, audio);
        }
        if p_hits > 0 || !n_hits.is_empty() {
            let pts = scale_points(110 + (p_hits as u32) * 24, chaos_mult);
            chaos.award_stunt("10-METER COUPON WHIP!", pts, Some(nearest_landmark));
        }
    }

    // -----------------------------------------------------------------------
    // 60 Hz step helpers
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn step_tube_man(
        &mut self,
        safe_dt: f32,
        active: bool,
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
        self.tube_man_active = active;
        if !active {
            self.tube_man_swat_accum_secs = 0.0;
            hide_node(&mut self.tube_man_node);
            return;
        }
        self.update_tube_man_pose(fpos, fwd);
        self.tube_man_swat_accum_secs += safe_dt;
        if self.tube_man_swat_accum_secs < TUBE_MAN_SWAT_INTERVAL_SECS {
            return;
        }
        self.tube_man_swat_accum_secs -= TUBE_MAN_SWAT_INTERVAL_SECS;

        let center = fpos + Vector3::new(0.0, 0.72, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            center,
            self.tube_man_arm_reach_m,
            self.tube_man_swat_power_mps * 0.80,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            center,
            self.tube_man_arm_reach_m,
            self.tube_man_swat_power_mps * 0.85,
            queue,
        );
        if p_hits > 0 || !n_hits.is_empty() {
            ferret.spawn_burst(center, 6, Color::from_rgb(1.0, 0.88, 0.16), 5.2, 0.13);
            juice.emit_burst(
                center,
                ParticleStyle::Spark,
                10,
                Color::from_rgb(1.0, 0.88, 0.16),
                6.4,
                0.13,
                2.0,
            );
            audio.play(SfxKind::WindWhoosh, 0.20, -5.0);
            camera.add_shake(0.14);
            report_hits(
                p_hits,
                &n_hits,
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "NOODLE-ARM SWAT!",
            );
        }
    }

    fn update_tube_man_pose(&mut self, fpos: Vector3, fwd: Vector3) {
        if !self.tube_man_node.is_instance_valid() {
            return;
        }
        let base_yaw = fwd.x.atan2(fwd.z);
        let euler = compute_tube_man_wave_euler(self.vfx_time_secs, base_yaw);
        let stretch = 1.18 + (self.vfx_time_secs * 15.0).sin() * 0.10;
        let anchor = fpos - fwd * 0.22 + Vector3::new(0.0, 0.64, 0.0);
        let basis = Basis::from_euler(EulerOrder::YXZ, arr_to_vec3(euler))
            .scaled(Vector3::new(1.12, stretch, 1.12));
        self.tube_man_node
            .set_global_transform(Transform3D::new(basis, anchor));
        self.tube_man_node.set_visible(true);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_bubble_wrap(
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
        let center = fpos + Vector3::new(0.0, 0.58, 0.0);
        self.update_bubble_wrap_visual(active, center);
        if !active {
            self.bubble_wrap_pulse_accum_secs = 0.0;
            return;
        }
        self.bubble_wrap_pulse_accum_secs += safe_dt;
        if self.bubble_wrap_pulse_accum_secs < BUBBLE_WRAP_PULSE_INTERVAL_SECS
            || self.bubble_wrap_pops_left == 0
        {
            return;
        }
        let has_nearby = props
            .find_nearest_prop(center, BUBBLE_WRAP_PROXIMITY_M)
            .is_some()
            || npcs
                .find_nearest_biteable_npc(center, BUBBLE_WRAP_PROXIMITY_M)
                .is_some();
        if !has_nearby {
            return;
        }
        self.bubble_wrap_pulse_accum_secs = 0.0;
        self.bubble_wrap_pops_left = self.bubble_wrap_pops_left.saturating_sub(1);

        let p_hits = props.apply_radial_impulse_with_freeze(
            center,
            self.bubble_wrap_pop_radius_m,
            self.bubble_wrap_pop_power_mps,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            center,
            self.bubble_wrap_pop_radius_m,
            self.bubble_wrap_pop_power_mps * 0.90,
            queue,
        );
        let pitch = 0.05 * (12_usize.saturating_sub(self.bubble_wrap_pops_left) as f32);
        audio.play(SfxKind::BubbleWrapPop, pitch, -2.0);
        ferret.spawn_burst(center, 10, Color::from_rgb(0.76, 0.94, 1.0), 5.6, 0.13);
        juice.emit_burst(
            center,
            ParticleStyle::FloatingGlow,
            16,
            Color::from_rgb(0.72, 0.96, 1.0),
            6.2,
            0.14,
            2.2,
        );
        juice.spawn_light_flash(center, Color::from_rgb(0.68, 0.96, 1.0), 3.8, 8.5, 0.22);
        self.trigger_ring(
            center,
            self.bubble_wrap_pop_radius_m * 0.85,
            RingMatSlot::Cyan,
        );
        camera.add_shake(0.20);
        camera.add_fov_punch(3.5);
        report_hits(
            p_hits,
            &n_hits,
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "POP-ARMOR REBOUND!",
        );
    }

    fn update_bubble_wrap_visual(&mut self, active: bool, center: Vector3) {
        if !active {
            hide_mesh(&mut self.bubble_wrap_dome);
            hide_mesh(&mut self.bubble_wrap_ring);
            return;
        }
        let pulse = 2.25 + (self.vfx_time_secs * 10.0).sin() * 0.14;
        if self.bubble_wrap_dome.is_instance_valid() {
            self.bubble_wrap_dome.set_global_position(center);
            self.bubble_wrap_dome.set_scale(Vector3::splat(pulse));
            self.bubble_wrap_dome.set_visible(true);
        }
        if self.bubble_wrap_ring.is_instance_valid() {
            let spin = self.vfx_time_secs * 7.5;
            self.bubble_wrap_ring.set_global_position(center);
            self.bubble_wrap_ring
                .set_rotation(Vector3::new(spin * 0.6, spin, spin * 0.4));
            self.bubble_wrap_ring
                .set_scale(Vector3::new(pulse * 1.08, 0.20, pulse * 1.08));
            self.bubble_wrap_ring.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_espresso(
        &mut self,
        safe_dt: f32,
        active: bool,
        fpos: Vector3,
        fwd: Vector3,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        juice: &mut WorldVfxJuice,
    ) {
        if !active {
            self.espresso_trail_accum_secs = 0.0;
            self.espresso_crowd_accum_secs = 0.0;
            hide_mesh(&mut self.espresso_steam_ring);
            return;
        }
        let jitter = Vector3::new(
            (self.vfx_time_secs * 44.0).sin() * 0.09,
            0.38 + (self.vfx_time_secs * 38.0).cos() * 0.06,
            (self.vfx_time_secs * 48.0).cos() * 0.09,
        );
        if self.espresso_steam_ring.is_instance_valid() {
            self.espresso_steam_ring.set_global_position(fpos + jitter);
            self.espresso_steam_ring.set_rotation(Vector3::new(
                0.18,
                self.vfx_time_secs * 14.0,
                -0.18,
            ));
            self.espresso_steam_ring
                .set_scale(Vector3::new(1.55, 0.24, 1.55));
            self.espresso_steam_ring.set_visible(true);
        }
        self.espresso_trail_accum_secs += safe_dt;
        if self.espresso_trail_accum_secs >= ESPRESSO_TRAIL_INTERVAL_SECS {
            self.espresso_trail_accum_secs = 0.0;
            ferret.spawn_burst(
                fpos - fwd * 0.35 + jitter,
                3,
                Color::from_rgb(0.96, 0.90, 0.78),
                5.4,
                0.11,
            );
            juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_GOLD, 0.22);
            juice.emit_burst(
                fpos - fwd * 0.35 + jitter,
                ParticleStyle::Smoke,
                4,
                Color::from_rgb(0.96, 0.90, 0.78),
                4.4,
                0.16,
                1.1,
            );
        }
        self.espresso_crowd_accum_secs += safe_dt;
        if self.espresso_crowd_accum_secs >= ESPRESSO_CROWD_REFRESH_SECS {
            self.espresso_crowd_accum_secs = 0.0;
            let _hyped =
                npcs.trigger_espresso_hyper(fpos, self.espresso_crowd_radius_m * 0.65, 2.2);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_sock_heist(
        &mut self,
        world_dt: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.sock_loot {
            if !slot.active {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.mesh);
                continue;
            }
            slot.vel.y -= SOCK_LOOT_GRAVITY_MPS2 * world_dt;
            slot.pos += slot.vel * world_dt;
            let gy = map.height(slot.pos.x, slot.pos.z) + 0.10;
            if slot.pos.y < gy {
                slot.pos.y = gy;
                slot.vel.y = slot.vel.y.abs() * 0.35;
                slot.vel.x *= 0.72;
                slot.vel.z *= 0.72;
            }
            if slot.mesh.is_instance_valid() {
                slot.mesh.set_global_position(slot.pos);
                let spin = self.vfx_time_secs * 9.0 + slot.spin_seed;
                slot.mesh
                    .set_rotation(Vector3::new(spin, spin * 0.7, spin * 0.5));
            }
        }
        if self.sock_trap_remaining_secs > 0.0 {
            self.sock_trap_remaining_secs = (self.sock_trap_remaining_secs - world_dt).max(0.0);
            let slips = npcs.slip_npcs_near(
                self.sock_trap_pos,
                self.sock_trap_radius_m * 0.75,
                self.sock_trap_power_mps,
            );
            if !slips.is_empty() {
                ferret.spawn_burst(
                    self.sock_trap_pos + Vector3::new(0.0, 0.3, 0.0),
                    8,
                    Color::from_rgb(0.96, 0.36, 0.54),
                    5.0,
                    0.13,
                );
                juice.emit_burst(
                    self.sock_trap_pos + Vector3::new(0.0, 0.3, 0.0),
                    ParticleStyle::Smoke,
                    10,
                    Color::from_rgb(0.96, 0.42, 0.60),
                    4.8,
                    0.18,
                    1.1,
                );
                audio.play(SfxKind::SlipWhistle, 0.16, -3.5);
                let pts = scale_points(70 * (slips.len() as u32), chaos_mult);
                chaos.award_stunt("LAUNDRY PILE TRIP!", pts, Some(nearest_landmark));
                award_npc_hits(&slips, chaos_mult, chaos, activities, audio);
            }
        }
    }

    fn step_velvet_rope(&mut self, world_dt: f32) {
        if world_dt <= 0.0 || self.velvet_rope_remaining_secs <= 0.0 {
            return;
        }
        self.velvet_rope_remaining_secs = (self.velvet_rope_remaining_secs - world_dt).max(0.0);
        if self.velvet_rope_remaining_secs <= 0.0 {
            for post in &mut self.stanchion_posts {
                hide_node(post);
            }
            for rope in &mut self.stanchion_ropes {
                hide_mesh(rope);
            }
        }
    }

    fn step_mag_cling(
        &mut self,
        safe_dt: f32,
        active: bool,
        fpos: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        juice: &mut WorldVfxJuice,
    ) {
        if !active {
            self.mag_cling_spark_accum_secs = 0.0;
            hide_mesh(&mut self.mag_cling_ring);
            return;
        }
        if self.mag_cling_ring.is_instance_valid() {
            let pulse = 1.45 + (self.vfx_time_secs * 14.0).sin() * 0.16;
            self.mag_cling_ring
                .set_global_position(fpos + Vector3::new(0.0, 0.16, 0.0));
            self.mag_cling_ring
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 9.0, 0.0));
            self.mag_cling_ring
                .set_scale(Vector3::new(pulse, 0.22, pulse));
            self.mag_cling_ring.set_visible(true);
        }
        let _tugged = props.step_slipstream_pull(
            fpos,
            Vector3::ZERO,
            self.mag_cling_tug_radius_m,
            8.5,
            safe_dt,
        );
        self.mag_cling_spark_accum_secs += safe_dt;
        if self.mag_cling_spark_accum_secs >= MAG_CLING_SPARK_INTERVAL_SECS {
            self.mag_cling_spark_accum_secs = 0.0;
            ferret.spawn_burst(
                fpos + Vector3::new(0.0, 0.16, 0.0),
                3,
                Color::from_rgb(0.24, 0.78, 1.0),
                4.0,
                0.10,
            );
            juice.emit_burst(
                fpos + Vector3::new(0.0, 0.18, 0.0),
                ParticleStyle::Spark,
                5,
                Color::from_rgb(0.24, 0.84, 1.0),
                5.2,
                0.11,
                2.2,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_horizon_flip(
        &mut self,
        safe_dt: f32,
        outcome: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        activities: &mut ActivityTracker,
        juice: &mut WorldVfxJuice,
    ) {
        if !outcome.horizon_flip_active {
            self.horizon_pulse_accum_secs = 0.0;
            self.update_horizon_visual(false, Vector3::ZERO, Vector3::FORWARD);
            return;
        }
        let center = arr_to_vec3(outcome.horizon_flip_center_m) + Vector3::new(0.0, 0.65, 0.0);
        let pull_dir = arr_to_vec3(outcome.horizon_flip_dir);
        let accel = arr_to_vec3(compute_sideways_gravity_accel(
            outcome.horizon_flip_dir,
            self.horizon_accel_mps2,
        ));
        let p_cnt =
            props.apply_sideways_gravity_props(center, self.horizon_radius_m, accel, safe_dt);
        let n_cnt = npcs.apply_sideways_gravity_npcs(center, self.horizon_radius_m, accel, safe_dt);
        self.update_horizon_visual(true, center, pull_dir);

        self.horizon_pulse_accum_secs += safe_dt;
        if self.horizon_pulse_accum_secs >= HORIZON_PULSE_INTERVAL_SECS {
            self.horizon_pulse_accum_secs = 0.0;
            if p_cnt > 0 {
                activities.on_prop_impact((p_cnt.min(3)) as u32);
            }
            if n_cnt > 0 {
                activities.on_ragdoll((n_cnt.min(2)) as u32);
            }
            ferret.spawn_burst(
                center + Vector3::new(0.0, 0.8, 0.0),
                4,
                Color::from_rgb(0.78, 0.44, 1.0),
                5.4,
                0.12,
            );
            juice.emit_directional(
                center + Vector3::new(0.0, 0.8, 0.0),
                pull_dir,
                0.48,
                ParticleStyle::FloatingGlow,
                8,
                Color::from_rgb(0.76, 0.40, 1.0),
                9.0,
                0.15,
                2.3,
            );
        }
    }

    fn update_horizon_visual(&mut self, active: bool, center: Vector3, pull_dir: Vector3) {
        if !active {
            hide_mesh(&mut self.horizon_dome);
            hide_mesh(&mut self.horizon_ring);
            hide_mesh(&mut self.horizon_arrow);
            return;
        }
        let norm_dir = normalize_horiz_vec3(pull_dir);
        let yaw = norm_dir.x.atan2(norm_dir.z);
        let breath = 1.0 + (self.vfx_time_secs * 4.2).sin() * 0.03;
        let diam = self.horizon_radius_m * 2.0 * breath;

        if self.horizon_dome.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.42, yaw, 0.25))
                .scaled(Vector3::splat(diam));
            self.horizon_dome
                .set_global_transform(Transform3D::new(basis, center));
            self.horizon_dome.set_visible(true);
        }
        if self.horizon_ring.is_instance_valid() {
            let ring_basis = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(0.58, yaw + self.vfx_time_secs * 1.8, 0.22),
            )
            .scaled(Vector3::new(diam * 0.96, 0.42, diam * 0.96));
            self.horizon_ring
                .set_global_transform(Transform3D::new(ring_basis, center));
            self.horizon_ring.set_visible(true);
        }
        if self.horizon_arrow.is_instance_valid() {
            let arrow_pos = center + norm_dir * 2.4 + Vector3::new(0.0, 1.4, 0.0);
            let arrow_basis = basis_align_y_scaled(norm_dir, Vector3::new(1.1, 2.2, 1.1));
            self.horizon_arrow
                .set_global_transform(Transform3D::new(arrow_basis, arrow_pos));
            self.horizon_arrow.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_slick_lane(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        active: bool,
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
        if !active && !self.slick_tiles.iter().any(|s| s.active) {
            self.slick_drop_accum_secs = 0.0;
            return;
        }
        if active {
            self.slick_drop_accum_secs += safe_dt;
            if self.slick_drop_accum_secs >= SLICK_TILE_DROP_INTERVAL_SECS {
                self.slick_drop_accum_secs -= SLICK_TILE_DROP_INTERVAL_SECS;
                self.drop_slick_tile(fpos, fwd, map);
            }
        } else {
            self.slick_drop_accum_secs = 0.0;
        }
        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.slick_tiles {
            if !slot.active {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.mesh);
                continue;
            }
            slot.pulse_cooldown_secs = (slot.pulse_cooldown_secs - world_dt).max(0.0);
            if slot.pulse_cooldown_secs > 0.0 {
                continue;
            }
            slot.pulse_cooldown_secs = SLICK_TILE_PULSE_INTERVAL_SECS;
            let p_slid = props.apply_slick_lane_props(
                slot.pos,
                slot.radius_m * 0.72,
                slot.dir,
                slot.power_mps * 0.55,
                2.5,
            );
            let n_slid = npcs.freeze_npcs_in_cone(
                slot.pos - slot.dir * 1.1,
                slot.dir,
                3.0,
                0.20,
                slot.power_mps * 0.78,
                2.6,
                queue,
            );
            if p_slid > 0 {
                activities.on_prop_impact(p_slid as u32);
            }
            if !n_slid.is_empty() {
                ferret.spawn_burst(
                    slot.pos + Vector3::new(0.0, 0.25, 0.0),
                    6,
                    Color::from_rgb(0.45, 0.96, 1.0),
                    4.8,
                    0.12,
                );
                juice.emit_burst(
                    slot.pos + Vector3::new(0.0, 0.25, 0.0),
                    ParticleStyle::Splash,
                    10,
                    Color::from_rgb(0.45, 0.96, 1.0),
                    5.8,
                    0.13,
                    1.9,
                );
                audio.play(SfxKind::SlipWhistle, 0.14, -4.5);
                let pts = scale_points(70 * (n_slid.len() as u32), chaos_mult);
                chaos.award_stunt("SLICK LANE WIPEOUT!", pts, Some(nearest_landmark));
                award_npc_hits(&n_slid, chaos_mult, chaos, activities, audio);
            }
        }
    }

    fn drop_slick_tile(&mut self, fpos: Vector3, fwd: Vector3, map: &IslandMap) {
        let idx = select_pool_slot_index(&self.slick_tiles, |t| !t.active, |t| t.spawn_order);
        let ord = self.alloc_order();
        let raw = fpos - fwd * 0.65;
        let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
        let world_pos = Vector3::new(raw.x, gy + 0.04, raw.z);
        let yaw = fwd.x.atan2(fwd.z);
        let slot = &mut self.slick_tiles[idx];
        slot.active = true;
        slot.pos = world_pos;
        slot.dir = fwd;
        slot.radius_m = self.slick_lane_radius_m;
        slot.power_mps = self.slick_slide_power_mps;
        slot.remaining_secs = SLICK_TILE_LIFETIME_SECS;
        slot.pulse_cooldown_secs = 0.08;
        slot.spawn_order = ord;
        if slot.mesh.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0))
                .scaled(Vector3::new(2.4, 0.06, 2.3));
            slot.mesh
                .set_global_transform(Transform3D::new(basis, world_pos));
            slot.mesh.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_light_walls(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        active: bool,
        fpos: Vector3,
        fwd: Vector3,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !active && !self.light_walls.iter().any(|w| w.remaining_secs > 0.0) {
            self.light_wall_drop_accum_secs = 0.0;
            return;
        }
        if active {
            self.light_wall_drop_accum_secs += safe_dt;
            if self.light_wall_drop_accum_secs >= LIGHT_WALL_DROP_INTERVAL_SECS {
                self.light_wall_drop_accum_secs -= LIGHT_WALL_DROP_INTERVAL_SECS;
                self.drop_light_wall_segment(fpos, fwd, map);
                let trail_pos = fpos - fwd * 1.4 + Vector3::new(0.0, 0.7, 0.0);
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.26);
                juice.emit_burst(
                    trail_pos,
                    ParticleStyle::Spark,
                    10,
                    Color::from_rgb(0.14, 0.96, 0.98),
                    6.2,
                    0.12,
                    2.5,
                );
                juice.spawn_light_flash(
                    trail_pos + Vector3::new(0.0, 0.1, 0.0),
                    Color::from_rgb(0.14, 0.96, 0.98),
                    3.6,
                    8.0,
                    0.20,
                );
            }
        } else {
            self.light_wall_drop_accum_secs = 0.0;
        }
        if world_dt <= 0.0 {
            return;
        }
        for wall in &mut self.light_walls {
            if wall.remaining_secs <= 0.0 {
                continue;
            }
            wall.remaining_secs = (wall.remaining_secs - world_dt).max(0.0);
            wall.clothesline_cooldown_secs = (wall.clothesline_cooldown_secs - world_dt).max(0.0);
            if wall.remaining_secs <= 0.0 {
                park_static_gizmo(&mut wall.body, &mut wall.shape_node);
                continue;
            }
            if wall.clothesline_cooldown_secs > 0.0 {
                continue;
            }
            // Zero-allocation scan for standing/chasing NPCs crossing this solid Tron ribbon wall.
            let mut hit_npc_id: Option<(u64, Vector3)> = None;
            let wall_c = [wall.center.x, wall.center.y, wall.center.z];
            let wall_t = [wall.tangent.x, wall.tangent.y, wall.tangent.z];
            let wall_n = [wall.normal.x, wall.normal.y, wall.normal.z];
            for npc in &npcs.npcs {
                if npc.is_grabbed() || npc.ragdoll.is_some() {
                    continue;
                }
                let npos = npc.current_pos();
                if point_clotheslined_by_light_wall(
                    wall_c,
                    wall_t,
                    wall_n,
                    [npos.x, npos.y, npos.z],
                ) {
                    hit_npc_id = Some((npc.id, npos));
                    break;
                }
            }
            if let Some((npc_id, npos)) = hit_npc_id {
                let side = if (npos - wall.center).dot(wall.normal) >= 0.0 {
                    wall.normal
                } else {
                    -wall.normal
                };
                let kick = (side * 0.78 + Vector3::new(0.0, 0.62, 0.0)).normalized()
                    * LIGHT_WALL_CLOTHESLINE_POWER_MPS;
                if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(npc_id, kick, queue) {
                    wall.clothesline_cooldown_secs = LIGHT_WALL_CLOTHESLINE_COOLDOWN_SECS;
                    ferret.spawn_burst(
                        npos + Vector3::new(0.0, 0.85, 0.0),
                        10,
                        Color::from_rgb(0.14, 0.96, 0.96),
                        6.0,
                        0.13,
                    );
                    juice.spawn_lightning_arc(
                        wall.center + Vector3::new(0.0, 0.8, 0.0),
                        npos + Vector3::new(0.0, 0.9, 0.0),
                        0.22,
                    );
                    juice.emit_burst(
                        npos + Vector3::new(0.0, 0.85, 0.0),
                        ParticleStyle::Spark,
                        18,
                        Color::from_rgb(0.16, 0.98, 1.0),
                        8.0,
                        0.14,
                        2.6,
                    );
                    juice.spawn_light_flash(
                        npos + Vector3::new(0.0, 0.85, 0.0),
                        Color::from_rgb(0.16, 0.98, 1.0),
                        4.4,
                        9.5,
                        0.24,
                    );
                    audio.play(SfxKind::LaserZap, 0.24, -3.0);
                    let pts = scale_points(115, chaos_mult);
                    chaos.award_stunt("LIGHT-CYCLE CLOTHESLINE!", pts, Some(nearest_landmark));
                    award_npc_hits(&[hit], chaos_mult, chaos, activities, audio);
                }
            }
        }
    }

    fn drop_light_wall_segment(&mut self, fpos: Vector3, fwd: Vector3, map: &IslandMap) {
        let idx = select_pool_slot_index(
            &self.light_walls,
            |w| w.remaining_secs <= 0.0,
            |w| w.spawn_order,
        );
        let (center_arr, yaw, tan_arr, norm_arr) =
            compute_light_wall_segment_pose([fpos.x, fpos.y, fpos.z], [fwd.x, fwd.y, fwd.z]);
        let gy = compute_gizmo_ground_y(fpos.y, map.height(center_arr[0], center_arr[2]));
        let world_pos = Vector3::new(center_arr[0], gy, center_arr[2]);
        let ord = self.alloc_order();

        let slot = &mut self.light_walls[idx];
        slot.remaining_secs = self.light_wall_lifetime_secs;
        slot.clothesline_cooldown_secs = 0.0;
        slot.center = world_pos;
        slot.tangent = arr_to_vec3(tan_arr);
        slot.normal = arr_to_vec3(norm_arr);
        slot.spawn_order = ord;

        if slot.body.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
            slot.body
                .set_global_transform(Transform3D::new(basis, world_pos));
            slot.body.set_visible(true);
        }
        if slot.shape_node.is_instance_valid() {
            slot.shape_node.set_disabled(false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_shark_skim(
        &mut self,
        safe_dt: f32,
        active: bool,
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
        self.update_shark_fin_visual(active, fpos, fwd);
        if !active {
            self.shark_chomp_cooldown_secs = 0.0;
            return;
        }
        self.shark_chomp_cooldown_secs = (self.shark_chomp_cooldown_secs - safe_dt).max(0.0);
        if self.shark_chomp_cooldown_secs > 0.0 {
            return;
        }
        let bite_center = fpos + fwd * 1.05 + Vector3::new(0.0, 0.42, 0.0);
        let contact = props
            .find_nearest_prop(bite_center, self.shark_chomp_radius_m)
            .is_some()
            || npcs
                .find_nearest_biteable_npc(bite_center, self.shark_chomp_radius_m)
                .is_some();
        if !contact {
            return;
        }
        self.shark_chomp_cooldown_secs = SHARK_CHOMP_COOLDOWN_SECS;
        let p_hits = props.apply_radial_impulse_with_freeze(
            bite_center,
            self.shark_chomp_radius_m,
            self.shark_chomp_power_mps,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            bite_center,
            self.shark_chomp_radius_m,
            self.shark_chomp_power_mps * 0.92,
            queue,
        );
        ferret.spawn_burst(bite_center, 10, Color::from_rgb(0.62, 0.88, 1.0), 5.6, 0.13);
        juice.emit_burst(
            bite_center,
            ParticleStyle::Splash,
            16,
            Color::from_rgb(0.54, 0.88, 1.0),
            7.2,
            0.15,
            1.9,
        );
        juice.spawn_light_flash(
            bite_center,
            Color::from_rgb(0.50, 0.88, 1.0),
            3.4,
            7.5,
            0.20,
        );
        audio.play(SfxKind::Splash, 0.14, -3.0);
        camera.add_shake(0.20);
        report_hits(
            p_hits,
            &n_hits,
            chaos_mult,
            chaos,
            activities,
            audio,
            nearest_landmark,
            "DORSAL FIN CHOMP!",
        );
    }

    fn update_shark_fin_visual(&mut self, active: bool, fpos: Vector3, fwd: Vector3) {
        if !active {
            hide_mesh(&mut self.shark_fin);
            hide_mesh(&mut self.shark_wake_ring);
            return;
        }
        let yaw = fwd.x.atan2(fwd.z);
        let sway = (self.vfx_time_secs * 14.0).sin() * 0.18;
        if self.shark_fin.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(-0.26, yaw, sway))
                .scaled(Vector3::new(0.20, 0.82, 0.68));
            self.shark_fin
                .set_global_transform(Transform3D::new(basis, fpos + Vector3::new(0.0, 0.72, 0.0)));
            self.shark_fin.set_visible(true);
        }
        if self.shark_wake_ring.is_instance_valid() {
            let pulse = 1.65 + (self.vfx_time_secs * 16.0).sin() * 0.16;
            self.shark_wake_ring
                .set_global_position(fpos + Vector3::new(0.0, 0.12, 0.0));
            self.shark_wake_ring
                .set_scale(Vector3::new(pulse, 0.16, pulse));
            self.shark_wake_ring.set_visible(true);
        }
    }

    fn step_jack_spring(&mut self, safe_dt: f32) {
        if self.jack_spring_timer_secs <= 0.0 {
            return;
        }
        self.jack_spring_timer_secs = (self.jack_spring_timer_secs - safe_dt).max(0.0);
        if self.jack_spring_timer_secs <= 0.0 {
            for ring in &mut self.jack_spring_rings {
                hide_mesh(ring);
            }
            return;
        }
        let frac = 1.0 - (self.jack_spring_timer_secs / JACK_SPRING_DURATION_SECS).clamp(0.0, 1.0);
        for (i, ring) in self.jack_spring_rings.iter_mut().enumerate() {
            if ring.is_instance_valid() {
                let (h, diam) = compute_jack_spring_ring_height(i, frac);
                ring.set_global_position(self.jack_spring_center + Vector3::new(0.0, h, 0.0));
                ring.set_scale(Vector3::new(diam, 0.24, diam));
                ring.set_visible(true);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_waffle_disc(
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
        if !self.waffle_active || world_dt <= 0.0 {
            return;
        }
        self.waffle_remaining_secs = (self.waffle_remaining_secs - world_dt).max(0.0);
        self.waffle_vel.y -= WAFFLE_GRAVITY_MPS2 * world_dt;
        let next_pos = self.waffle_pos + self.waffle_vel * world_dt;

        let npc_hit = npcs.find_npc_impact_along_segment(self.waffle_pos, next_pos, 0.72);
        let prop_hit = props.find_prop_impact_along_segment(self.waffle_pos, next_pos, 0.65);
        let ground_y = map.height(next_pos.x, next_pos.z) + 0.14;
        let hit_pos_opt = npc_hit
            .map(|(_, hp)| hp)
            .or_else(|| prop_hit.map(|(_, hp)| hp))
            .or_else(|| {
                (next_pos.y <= ground_y).then_some(Vector3::new(next_pos.x, ground_y, next_pos.z))
            });

        if let Some(hit_pos) = hit_pos_opt {
            self.waffle_active = false;
            hide_mesh(&mut self.waffle_disc);
            let p_hits =
                props.apply_radial_impulse_with_freeze(hit_pos, 3.4, self.waffle_power_mps, queue);
            let _pf = props.flatten_props_in_radius(hit_pos, 3.0, self.waffle_flatten_secs);
            let _nf = npcs.flatten_npcs_in_radius(hit_pos, 3.0, self.waffle_flatten_secs);
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                hit_pos,
                3.2,
                self.waffle_power_mps * 0.88,
                queue,
            );
            ferret.spawn_burst(hit_pos, 14, Color::from_rgb(0.98, 0.76, 0.24), 6.0, 0.14);
            juice.spawn_impact_shockwave(hit_pos, VFX_COLOR_SLOT_GOLD, 4.5, 0.40, false);
            juice.emit_burst(
                hit_pos,
                ParticleStyle::Spark,
                16,
                Color::from_rgb(1.0, 0.78, 0.22),
                7.2,
                0.14,
                2.2,
            );
            juice.spawn_light_flash(hit_pos, Color::from_rgb(1.0, 0.78, 0.24), 4.0, 8.5, 0.24);
            audio.play(SfxKind::WoodCrash, 0.18, -2.0);
            camera.add_shake(0.24);
            report_hits(
                p_hits,
                &n_hits,
                chaos_mult,
                chaos,
                activities,
                audio,
                nearest_landmark,
                "GOLDEN WAFFLE FRISBEE!",
            );
            return;
        }

        if self.waffle_remaining_secs <= 0.0 {
            self.waffle_active = false;
            hide_mesh(&mut self.waffle_disc);
            return;
        }
        self.waffle_pos = next_pos;
        if self.waffle_disc.is_instance_valid() {
            let basis = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(0.14, self.vfx_time_secs * 24.0, 0.0),
            )
            .scaled(Vector3::new(0.84, 0.14, 0.84));
            self.waffle_disc
                .set_global_transform(Transform3D::new(basis, next_pos));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_cement_puddles(
        &mut self,
        world_dt: f32,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        queue: &mut DeferredTimeStopQueue,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.cement_puddles {
            if !slot.active {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_node(&mut slot.node);
                continue;
            }
            let hits =
                npcs.trigger_cement_trap(slot.pos, slot.radius_m, slot.lock_duration_secs, queue);
            if !hits.is_empty() {
                ferret.spawn_burst(
                    slot.pos + Vector3::new(0.0, 0.22, 0.0),
                    8,
                    Color::from_rgb(0.62, 0.64, 0.66),
                    4.4,
                    0.13,
                );
                juice.emit_burst(
                    slot.pos + Vector3::new(0.0, 0.24, 0.0),
                    ParticleStyle::Splash,
                    12,
                    Color::from_rgb(0.64, 0.67, 0.70),
                    5.4,
                    0.14,
                    1.2,
                );
                audio.play(SfxKind::Splash, -0.18, -3.0);
                let pts = scale_points(85 * (hits.len() as u32), chaos_mult);
                chaos.award_stunt("CONCRETE ANKLE LOCK!", pts, Some(nearest_landmark));
                award_npc_hits(&hits, chaos_mult, chaos, activities, audio);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_digging(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        active: bool,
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
        if !active && !self.digging_clods.iter().any(|c| c.active) {
            self.digging_emit_accum_secs = 0.0;
            return;
        }
        if active {
            self.digging_emit_accum_secs += safe_dt;
            if self.digging_emit_accum_secs >= DIGGING_EMIT_INTERVAL_SECS {
                self.digging_emit_accum_secs -= DIGGING_EMIT_INTERVAL_SECS;
                let rear_origin = fpos - fwd * 0.45 + Vector3::new(0.0, 0.24, 0.0);
                for _ in 0..2 {
                    let idx = select_pool_slot_index(
                        &self.digging_clods,
                        |c| !c.active,
                        |c| c.spawn_order,
                    );
                    let ord = self.alloc_order();
                    let vel = arr_to_vec3(compute_digging_clod_vel(
                        [fwd.x, fwd.y, fwd.z],
                        self.digging_clod_seq,
                        self.digging_clod_speed_mps,
                    ));
                    self.digging_clod_seq = self.digging_clod_seq.wrapping_add(1);
                    let slot = &mut self.digging_clods[idx];
                    slot.active = true;
                    slot.pos = rear_origin;
                    slot.vel = vel;
                    slot.remaining_secs = 0.95;
                    slot.spawn_order = ord;
                    if slot.mesh.is_instance_valid() {
                        slot.mesh.set_global_position(rear_origin);
                        slot.mesh.set_scale(Vector3::new(0.30, 0.24, 0.28));
                        slot.mesh.set_visible(true);
                    }
                }
                ferret.spawn_burst(rear_origin, 6, Color::from_rgb(0.46, 0.30, 0.16), 6.2, 0.13);
                juice.emit_directional(
                    rear_origin,
                    -fwd + Vector3::new(0.0, 0.35, 0.0),
                    0.38,
                    ParticleStyle::Splash,
                    10,
                    Color::from_rgb(0.46, 0.30, 0.16),
                    9.0,
                    0.15,
                    1.0,
                );
                juice.emit_burst(
                    rear_origin,
                    ParticleStyle::Smoke,
                    4,
                    Color::from_rgb(0.58, 0.42, 0.26),
                    4.2,
                    0.18,
                    1.0,
                );

                let blast_origin = fpos + Vector3::new(0.0, 0.42, 0.0);
                let p_hits = props.apply_cone_impulse_with_freeze(
                    blast_origin,
                    -fwd,
                    self.digging_clod_radius_m,
                    0.50,
                    self.digging_clod_power_mps * 0.68,
                    0.35,
                    queue,
                );
                let n_hits = npcs.apply_cone_ragdoll_with_freeze(
                    blast_origin,
                    -fwd,
                    self.digging_clod_radius_m,
                    0.50,
                    self.digging_clod_power_mps * 0.72,
                    queue,
                );
                if p_hits > 0 || !n_hits.is_empty() {
                    audio.play(SfxKind::WoodCrash, 0.28, -5.5);
                    report_hits(
                        p_hits,
                        &n_hits,
                        chaos_mult,
                        chaos,
                        activities,
                        audio,
                        nearest_landmark,
                        "ROOSTER-TAIL CLOD BLAST!",
                    );
                }
            }
        } else {
            self.digging_emit_accum_secs = 0.0;
        }

        if world_dt <= 0.0 {
            return;
        }
        for clod in &mut self.digging_clods {
            if !clod.active {
                continue;
            }
            clod.remaining_secs = (clod.remaining_secs - world_dt).max(0.0);
            clod.vel.y -= DIGGING_CLOD_GRAVITY_MPS2 * world_dt;
            clod.pos += clod.vel * world_dt;
            let gy = map.height(clod.pos.x, clod.pos.z) - 0.05;
            if clod.remaining_secs <= 0.0 || clod.pos.y <= gy {
                clod.active = false;
                hide_mesh(&mut clod.mesh);
                continue;
            }
            if clod.mesh.is_instance_valid() {
                clod.mesh.set_global_position(clod.pos);
                let spin = self.vfx_time_secs * 12.0 + clod.spin_seed;
                clod.mesh.set_rotation(Vector3::new(spin, spin * 0.8, 0.0));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_boomerang(
        &mut self,
        safe_dt: f32,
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
        match self.boomerang_phase {
            BoomerangPhase::Inactive => {}
            BoomerangPhase::Ricocheting {
                pos,
                mut vel,
                speed_mps,
                chain_radius_m,
                hit_power_mps,
                mut bounces_done,
                max_bounces,
                mut age_secs,
                mut target,
                mut visited,
                mut visited_len,
            } => {
                age_secs += safe_dt;
                if let Some(t) = target {
                    if let Some(tpos) = self.target_pos(t, props, npcs) {
                        vel = arr_to_vec3(compute_boomerang_next_dir(
                            [pos.x, pos.y, pos.z],
                            [tpos.x, tpos.y, tpos.z],
                            speed_mps,
                        ));
                    } else {
                        target = None;
                    }
                }
                let next_pos = pos + vel * safe_dt;

                // Determine impact against tracked target or swept unvisited prop/NPC.
                let mut struck: Option<(TrackedTarget, Vector3)> = None;
                if let Some(t) = target
                    && let Some(tpos) = self.target_pos(t, props, npcs)
                    && (next_pos - tpos).length_squared()
                        <= BOOMERANG_HIT_RADIUS_M * BOOMERANG_HIT_RADIUS_M
                {
                    struck = Some((t, tpos));
                }
                if struck.is_none()
                    && let Some((npc_id, hp)) =
                        npcs.find_npc_impact_along_segment(pos, next_pos, 0.85)
                {
                    let cand = TrackedTarget::Npc(npc_id);
                    if !visited[..visited_len].contains(&Some(cand)) {
                        struck = Some((cand, hp));
                    }
                }
                if struck.is_none()
                    && let Some((prop_idx, hp)) =
                        props.find_prop_impact_along_segment(pos, next_pos, 0.80)
                    && let Some(rid_id) = props.prop_rid_id(prop_idx)
                {
                    let cand = TrackedTarget::Prop(rid_id);
                    if !visited[..visited_len].contains(&Some(cand)) {
                        struck = Some((cand, hp));
                    }
                }

                if let Some((hit_target, hit_pos)) = struck {
                    let strike_dir = vel.normalized_or_zero();
                    let strike_vel = (strike_dir * 0.78 + Vector3::new(0.0, 0.45, 0.0))
                        .normalized()
                        * hit_power_mps;
                    match hit_target {
                        TrackedTarget::Prop(rid_id) => {
                            if props.slam_prop_by_rid_id(rid_id, strike_vel, queue) {
                                activities.on_prop_impact(1);
                            }
                        }
                        TrackedTarget::Npc(npc_id) => {
                            if let Some(hit) =
                                npcs.queue_or_ragdoll_npc_by_id(npc_id, strike_vel, queue)
                            {
                                award_npc_hits(&[hit], chaos_mult, chaos, activities, audio);
                            }
                        }
                    }

                    if visited_len < visited.len() {
                        visited[visited_len] = Some(hit_target);
                        visited_len += 1;
                    }
                    bounces_done += 1;
                    let pitch = compute_boomerang_clang_pitch(bounces_done);
                    audio.play(SfxKind::LadleClang, pitch, -1.5);
                    ferret.spawn_burst(hit_pos, 12, Color::from_rgb(0.28, 0.64, 1.0), 6.0, 0.14);
                    ferret.spawn_burst(hit_pos, 6, Color::from_rgb(1.0, 0.88, 0.24), 5.2, 0.13);
                    juice.spawn_impact_shockwave(hit_pos, VFX_COLOR_SLOT_CYAN, 3.8, 0.34, false);
                    juice.emit_burst(
                        hit_pos,
                        ParticleStyle::Spark,
                        18,
                        Color::from_rgb(0.32, 0.72, 1.0),
                        8.0,
                        0.14,
                        2.5,
                    );
                    juice.spawn_light_flash(
                        hit_pos,
                        Color::from_rgb(0.34, 0.76, 1.0),
                        4.4,
                        9.5,
                        0.22,
                    );
                    camera.add_shake(0.18);
                    camera.add_fov_punch(3.0);
                    let pts = scale_points(70 + (bounces_done as u32) * 30, chaos_mult);
                    chaos.award_stunt("BOOMERANG RICOCHET!", pts, Some(nearest_landmark));

                    if bounces_done < max_bounces
                        && let Some((next_t, next_tpos)) = self.find_next_boomerang_target(
                            hit_pos,
                            chain_radius_m,
                            &visited[..visited_len],
                            props,
                            npcs,
                        )
                    {
                        let next_vel = arr_to_vec3(compute_boomerang_next_dir(
                            [hit_pos.x, hit_pos.y, hit_pos.z],
                            [next_tpos.x, next_tpos.y, next_tpos.z],
                            speed_mps,
                        ));
                        self.boomerang_phase = BoomerangPhase::Ricocheting {
                            pos: hit_pos,
                            vel: next_vel,
                            speed_mps,
                            chain_radius_m,
                            hit_power_mps,
                            bounces_done,
                            max_bounces,
                            age_secs,
                            target: Some(next_t),
                            visited,
                            visited_len,
                        };
                        self.place_boomerang(hit_pos);
                        return;
                    }

                    self.boomerang_phase = BoomerangPhase::Returning {
                        pos: hit_pos,
                        speed_mps,
                        age_secs: 0.0,
                    };
                    self.place_boomerang(hit_pos);
                    return;
                }

                if (bounces_done == 0 && age_secs >= BOOMERANG_MAX_SEEK_SECS)
                    || age_secs >= BOOMERANG_MAX_OUT_SECS
                {
                    self.boomerang_phase = BoomerangPhase::Returning {
                        pos: next_pos,
                        speed_mps,
                        age_secs: 0.0,
                    };
                    self.place_boomerang(next_pos);
                    return;
                }

                self.boomerang_phase = BoomerangPhase::Ricocheting {
                    pos: next_pos,
                    vel,
                    speed_mps,
                    chain_radius_m,
                    hit_power_mps,
                    bounces_done,
                    max_bounces,
                    age_secs,
                    target,
                    visited,
                    visited_len,
                };
                self.place_boomerang(next_pos);
            }
            BoomerangPhase::Returning {
                pos,
                speed_mps,
                mut age_secs,
            } => {
                age_secs += safe_dt;
                let hand = fpos + Vector3::new(0.0, 0.62, 0.0);
                let to_hand = hand - pos;
                let dist = to_hand.length();
                if dist <= BOOMERANG_CATCH_DIST_M
                    || age_secs >= BOOMERANG_MAX_RETURN_SECS
                    || !dist.is_finite()
                {
                    self.boomerang_phase = BoomerangPhase::Inactive;
                    hide_node(&mut self.boomerang_node);
                    ferret.spawn_burst(hand, 8, Color::from_rgb(0.32, 0.72, 1.0), 4.4, 0.12);
                    audio.play(SfxKind::LadleClang, 0.34, -4.5);
                    return;
                }
                let mut ret_vel = arr_to_vec3(compute_boomerang_next_dir(
                    [pos.x, pos.y, pos.z],
                    [hand.x, hand.y, hand.z],
                    speed_mps * 1.05,
                ));
                // Subtle lateral boomerang arc when far away, straightening smoothly into the catch.
                if dist > 4.0 {
                    let side = Vector3::new(-ret_vel.z, 0.0, ret_vel.x).normalized_or_zero();
                    ret_vel += side * (speed_mps * 0.18);
                }
                let step = (ret_vel.length() * safe_dt).min(dist);
                let next_pos = pos + ret_vel.normalized_or_zero() * step;
                self.boomerang_phase = BoomerangPhase::Returning {
                    pos: next_pos,
                    speed_mps,
                    age_secs,
                };
                self.place_boomerang(next_pos);
            }
        }
    }

    fn place_boomerang(&mut self, pos: Vector3) {
        if self.boomerang_node.is_instance_valid() {
            let basis = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(0.10, self.vfx_time_secs * 28.0, 0.0),
            );
            self.boomerang_node
                .set_global_transform(Transform3D::new(basis, pos));
            self.boomerang_node.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_winch_links(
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
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.winch_links {
            if !slot.active {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.beam);
                hide_mesh(&mut slot.cap_a);
                hide_mesh(&mut slot.cap_b);
                continue;
            }

            let endpoints = match (slot.target_a, slot.target_b) {
                (TrackedTarget::Prop(a), TrackedTarget::Prop(b)) => {
                    props.apply_winch_pull_between_props(a, b, slot.pull_speed_mps)
                }
                (TrackedTarget::Npc(a), TrackedTarget::Npc(b)) => {
                    match (npcs.npc_current_pos(a), npcs.npc_current_pos(b)) {
                        (Some(pa), Some(pb)) => {
                            let mid = (pa + pb) * 0.5 + Vector3::new(0.0, 0.65, 0.0);
                            let ok_a = npcs.hover_npc_by_id(a, mid, WINCH_NPC_PULL_GAIN);
                            let ok_b = npcs.hover_npc_by_id(b, mid, WINCH_NPC_PULL_GAIN);
                            if ok_a && ok_b {
                                Some((
                                    pa + Vector3::new(0.0, 0.65, 0.0),
                                    pb + Vector3::new(0.0, 0.65, 0.0),
                                ))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    }
                }
                (TrackedTarget::Prop(p), TrackedTarget::Npc(n))
                | (TrackedTarget::Npc(n), TrackedTarget::Prop(p)) => {
                    match (props.prop_pos_by_rid_id(p), npcs.npc_current_pos(n)) {
                        (Some(pp), Some(pn)) => {
                            let pn_mid = pn + Vector3::new(0.0, 0.65, 0.0);
                            let mid = (pp + pn_mid) * 0.5;
                            let ok_p = props.hover_prop_by_rid_id(p, mid, WINCH_PROP_PULL_GAIN);
                            let ok_n = npcs.hover_npc_by_id(n, mid, WINCH_NPC_PULL_GAIN);
                            if ok_p && ok_n {
                                Some((pp, pn_mid))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    }
                }
            };

            let Some((pos_a, pos_b)) = endpoints else {
                slot.active = false;
                hide_mesh(&mut slot.beam);
                hide_mesh(&mut slot.cap_a);
                hide_mesh(&mut slot.cap_b);
                continue;
            };

            let pulse = 0.09 + (self.vfx_time_secs * 24.0).sin().abs() * 0.04;
            update_beam_mesh(&mut slot.beam, pos_a, pos_b, pulse);
            place_orb(&mut slot.cap_a, pos_a, 0.28);
            place_orb(&mut slot.cap_b, pos_b, 0.28);

            if !slot.slammed
                && (pos_a - pos_b).length_squared() <= WINCH_SLAM_DIST_M * WINCH_SLAM_DIST_M
            {
                slot.slammed = true;
                slot.remaining_secs = slot.remaining_secs.min(0.32);
                let mid = (pos_a + pos_b) * 0.5;
                ferret.spawn_burst(mid, 14, Color::from_rgb(0.20, 0.94, 1.0), 6.4, 0.15);
                juice.spawn_impact_shockwave(mid, VFX_COLOR_SLOT_CYAN, 6.8, 0.46, true);
                juice.emit_burst(
                    mid,
                    ParticleStyle::Spark,
                    26,
                    Color::from_rgb(0.22, 0.96, 1.0),
                    9.4,
                    0.16,
                    2.7,
                );
                juice.spawn_light_flash(mid, Color::from_rgb(0.20, 0.95, 1.0), 5.6, 13.0, 0.32);
                juice.trigger_hitstop(0.04);
                audio.play(SfxKind::CannonBoom, 0.22, -3.5);
                camera.add_shake(0.28);
                camera.add_fov_punch(6.0);
                let pts = scale_points(130, chaos_mult);
                chaos.award_stunt("HYPER-WINCH COLLISION!", pts, Some(nearest_landmark));
                match (slot.target_a, slot.target_b) {
                    (TrackedTarget::Prop(_), TrackedTarget::Prop(_)) => {
                        let _cnt = activities.on_prop_impact(2);
                    }
                    (TrackedTarget::Npc(_), TrackedTarget::Npc(_)) => {
                        let _cnt = activities.on_ragdoll(2);
                    }
                    _ => {
                        let _p = activities.on_prop_impact(1);
                        let _n = activities.on_ragdoll(1);
                    }
                }
            }
        }
    }

    fn step_balloons(
        &mut self,
        world_dt: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        audio: &mut AudioBank,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.balloons {
            if !slot.active {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                let pop_pos = match slot.anchor {
                    BalloonAnchor::Target(t) => match t {
                        TrackedTarget::Prop(r) => props.prop_pos_by_rid_id(r),
                        TrackedTarget::Npc(n) => npcs.npc_current_pos(n),
                    },
                    BalloonAnchor::FreeFloat { pos, .. } => Some(pos),
                };
                slot.active = false;
                hide_node(&mut slot.node);
                if let Some(pp) = pop_pos {
                    ferret.spawn_burst(
                        pp + Vector3::new(0.0, 0.9, 0.0),
                        6,
                        Color::from_rgb(0.98, 0.42, 0.62),
                        4.2,
                        0.11,
                    );
                    juice.emit_confetti(pp + Vector3::new(0.0, 0.9, 0.0), 12, 5.5);
                }
                audio.play(SfxKind::BubblePop, 0.30, -7.5);
                continue;
            }

            let world_p = match slot.anchor {
                BalloonAnchor::Target(target) => {
                    let tpos_opt = match target {
                        TrackedTarget::Prop(r) => props.prop_pos_by_rid_id(r),
                        TrackedTarget::Npc(n) => npcs.npc_current_pos(n),
                    };
                    if let Some(tpos) = tpos_opt {
                        let is_npc = matches!(target, TrackedTarget::Npc(_));
                        let off = compute_balloon_bouquet_offset(
                            slot.stack_slot,
                            self.vfx_time_secs,
                            slot.sway_seed,
                            is_npc,
                        );
                        tpos + arr_to_vec3(off)
                    } else {
                        slot.active = false;
                        hide_node(&mut slot.node);
                        continue;
                    }
                }
                BalloonAnchor::FreeFloat { mut pos, mut vel } => {
                    vel.x *= (-1.5 * world_dt).exp();
                    vel.z *= (-1.5 * world_dt).exp();
                    vel.y = BALLOON_FREE_RISE_SPEED_MPS;
                    pos += vel * world_dt;
                    pos.x += (self.vfx_time_secs * 2.4 + slot.sway_seed).sin() * 0.45 * world_dt;
                    pos.z += (self.vfx_time_secs * 2.1 + slot.sway_seed).cos() * 0.45 * world_dt;

                    // Opportunistically tie onto any target brushed while floating upward!
                    if let Some(m) =
                        npcs.find_nearest_biteable_npc(pos, BALLOON_FREE_CATCH_RADIUS_M)
                    {
                        let cnt =
                            npcs.attach_helium_balloon_to_npc(m.id, slot.remaining_secs.max(4.0));
                        if cnt > 0 {
                            slot.anchor = BalloonAnchor::Target(TrackedTarget::Npc(m.id));
                            slot.stack_slot = cnt.saturating_sub(1);
                            audio.play(SfxKind::BalloonSqueak, 0.08, -3.5);
                        } else {
                            slot.anchor = BalloonAnchor::FreeFloat { pos, vel };
                        }
                    } else if let Some((p_idx, _, _)) =
                        props.find_nearest_prop(pos, BALLOON_FREE_CATCH_RADIUS_M)
                        && let Some(rid_id) = props.prop_rid_id(p_idx)
                    {
                        let cnt = props
                            .attach_helium_balloon_to_prop(rid_id, slot.remaining_secs.max(4.0));
                        if cnt > 0 {
                            slot.anchor = BalloonAnchor::Target(TrackedTarget::Prop(rid_id));
                            slot.stack_slot = cnt.saturating_sub(1);
                            audio.play(SfxKind::BalloonSqueak, 0.08, -3.5);
                        } else {
                            slot.anchor = BalloonAnchor::FreeFloat { pos, vel };
                        }
                    } else {
                        slot.anchor = BalloonAnchor::FreeFloat { pos, vel };
                    }
                    pos
                }
            };

            if slot.node.is_instance_valid() {
                let sway_x = (self.vfx_time_secs * 3.2 + slot.sway_seed).sin() * 0.12;
                let sway_z = (self.vfx_time_secs * 2.7 + slot.sway_seed).cos() * 0.12;
                let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(sway_x, 0.0, sway_z));
                slot.node
                    .set_global_transform(Transform3D::new(basis, world_p));
                slot.node.set_visible(true);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_custard_pies(
        &mut self,
        safe_dt: f32,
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
        for slot in &mut self.pies {
            if !slot.active {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - safe_dt).max(0.0);
            slot.vel.y -= PIE_GRAVITY_MPS2 * safe_dt;
            let next_pos = slot.pos + slot.vel * safe_dt;

            let npc_hit = npcs.find_npc_impact_along_segment(slot.pos, next_pos, 0.72);
            let prop_hit = props.find_prop_impact_along_segment(slot.pos, next_pos, 0.65);
            let ground_y = map.height(next_pos.x, next_pos.z) + 0.12;
            let impact_opt =
                npc_hit
                    .map(|(_, hp)| hp)
                    .or_else(|| prop_hit.map(|(_, hp)| hp))
                    .or_else(|| {
                        (next_pos.y <= ground_y || slot.remaining_secs <= 0.0).then_some(
                            Vector3::new(next_pos.x, next_pos.y.max(ground_y), next_pos.z),
                        )
                    });

            if let Some(hit_pos) = impact_opt {
                let travel_dir = normalize_horiz_vec3(slot.vel);
                let splat_r = slot.splat_radius_m;
                let blind_secs = slot.blind_duration_secs;
                slot.active = false;
                hide_node(&mut slot.node);

                let blinded = npcs.trigger_pie_blind(
                    hit_pos - travel_dir * splat_r,
                    travel_dir,
                    splat_r * 2.2,
                    splat_r,
                    blind_secs,
                );
                let p_hits = props.apply_radial_impulse_with_freeze(hit_pos, splat_r, 10.0, queue);
                ferret.spawn_burst(hit_pos, 18, Color::from_rgb(0.99, 0.98, 0.94), 6.2, 0.18);
                ferret.spawn_burst(hit_pos, 6, Color::from_rgb(0.94, 0.16, 0.18), 5.2, 0.13);
                juice.emit_burst(
                    hit_pos,
                    ParticleStyle::Splash,
                    28,
                    Color::from_rgb(0.99, 0.98, 0.92),
                    8.0,
                    0.19,
                    1.4,
                );
                juice.emit_burst(
                    hit_pos,
                    ParticleStyle::Splash,
                    10,
                    Color::from_rgb(0.96, 0.18, 0.20),
                    6.8,
                    0.14,
                    1.6,
                );
                juice.spawn_light_flash(hit_pos, Color::from_rgb(1.0, 0.96, 0.86), 3.6, 8.0, 0.24);
                audio.play(SfxKind::PieSplat, 0.0, -1.5);
                camera.add_shake(0.24);
                camera.add_fov_punch(4.0);
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                if blinded > 0 || p_hits > 0 {
                    let pts = scale_points(
                        85 + (blinded as u32) * 45 + (p_hits as u32) * 16,
                        chaos_mult,
                    );
                    chaos.award_stunt("WHIPPED-CREAM BULLSEYE!", pts, Some(nearest_landmark));
                }
                continue;
            }

            slot.pos = next_pos;
            if slot.node.is_instance_valid() {
                let yaw = slot.vel.x.atan2(slot.vel.z);
                let basis = Basis::from_euler(
                    EulerOrder::YXZ,
                    Vector3::new(0.18, yaw + self.vfx_time_secs * 14.0, 0.0),
                );
                slot.node
                    .set_global_transform(Transform3D::new(basis, next_pos));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_karaoke(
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
        if !active && !self.karaoke_rings.iter().any(|r| r.active) {
            self.karaoke_pulse_accum_secs = 0.0;
            self.karaoke_sfx_accum_secs = 0.0;
            return;
        }
        if active {
            self.karaoke_pulse_accum_secs += safe_dt;
            if self.karaoke_pulse_accum_secs >= KARAOKE_PULSE_INTERVAL_SECS {
                self.karaoke_pulse_accum_secs -= KARAOKE_PULSE_INTERVAL_SECS;
                let center = fpos + Vector3::new(0.0, 0.55, 0.0);
                self.spawn_karaoke_ring(center);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center,
                    self.karaoke_radius_m,
                    self.karaoke_pulse_power_mps * 0.78,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    self.karaoke_radius_m * 0.72,
                    self.karaoke_pulse_power_mps * 0.76,
                    queue,
                );
                let _startled = npcs.startle_in_radius(center, self.karaoke_radius_m * 1.15);
                ferret.spawn_burst(center, 6, Color::from_rgb(0.98, 0.42, 0.84), 5.6, 0.13);
                juice.emit_confetti(center, 10, 6.4);
                juice.spawn_light_flash(center, Color::from_rgb(0.32, 0.92, 1.0), 3.6, 9.0, 0.22);
                camera.add_shake(0.15);
                report_hits(
                    p_hits,
                    &n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "POWER BALLAD SHATTER!",
                );
            }
            self.karaoke_sfx_accum_secs += safe_dt;
            if self.karaoke_sfx_accum_secs >= KARAOKE_SFX_INTERVAL_SECS {
                self.karaoke_sfx_accum_secs = 0.0;
                const BALLAD_PITCHES: [f32; 4] = [0.0, 0.12, -0.06, 0.22];
                let pitch =
                    BALLAD_PITCHES[(self.karaoke_note_step as usize) % BALLAD_PITCHES.len()];
                self.karaoke_note_step = self.karaoke_note_step.wrapping_add(1);
                audio.play(SfxKind::KaraokeSinging, pitch, -2.5);
            }
        } else {
            self.karaoke_pulse_accum_secs = 0.0;
            self.karaoke_sfx_accum_secs = 0.0;
        }

        for ring in &mut self.karaoke_rings {
            if !ring.active {
                continue;
            }
            ring.remaining_secs = (ring.remaining_secs - safe_dt).max(0.0);
            if ring.remaining_secs <= 0.0 {
                ring.active = false;
                hide_mesh(&mut ring.mesh);
                continue;
            }
            if ring.mesh.is_instance_valid() {
                let frac = 1.0 - (ring.remaining_secs / KARAOKE_RING_DURATION_SECS).clamp(0.0, 1.0);
                let cur_r = 0.8 + (ring.target_radius_m - 0.8) * frac;
                let diam = cur_r * 2.0;
                let thick = (0.44 * (1.0 - frac * 0.65)).max(0.10);
                ring.mesh
                    .set_global_position(ring.center + Vector3::new(0.0, frac * 0.55, 0.0));
                ring.mesh.set_scale(Vector3::new(diam, thick, diam));
            }
        }
    }

    fn spawn_karaoke_ring(&mut self, center: Vector3) {
        let idx = self.karaoke_ring_cursor % KARAOKE_RING_POOL_CAP;
        self.karaoke_ring_cursor = self.karaoke_ring_cursor.wrapping_add(1);
        let slot = &mut self.karaoke_rings[idx];
        slot.active = true;
        slot.center = center;
        slot.target_radius_m = self.karaoke_radius_m;
        slot.remaining_secs = KARAOKE_RING_DURATION_SECS;
        if slot.mesh.is_instance_valid() {
            slot.mesh.set_global_position(center);
            slot.mesh.set_scale(Vector3::new(1.6, 0.42, 1.6));
            slot.mesh.set_visible(true);
        }
    }

    fn step_audit_papers(&mut self, world_dt: f32, map: &IslandMap) {
        if world_dt <= 0.0 {
            return;
        }
        for paper in &mut self.audit_papers {
            if !paper.active {
                continue;
            }
            paper.remaining_secs = (paper.remaining_secs - world_dt).max(0.0);
            // Gentle fluttering paper descent with horizontal drag & sinusoidal leaf sway.
            paper.vel.x *= (-2.2 * world_dt).exp();
            paper.vel.z *= (-2.2 * world_dt).exp();
            paper.vel.y = (paper.vel.y - 6.0 * world_dt).max(-1.6);
            let flutter_x = (self.vfx_time_secs * 5.5 + paper.phase_seed).sin() * 1.4;
            let flutter_z = (self.vfx_time_secs * 4.8 + paper.phase_seed).cos() * 1.4;
            paper.pos += (paper.vel + Vector3::new(flutter_x, 0.0, flutter_z)) * world_dt;
            let gy = map.height(paper.pos.x, paper.pos.z) + 0.06;
            if paper.remaining_secs <= 0.0 || paper.pos.y <= gy {
                paper.active = false;
                hide_mesh(&mut paper.mesh);
                continue;
            }
            if paper.mesh.is_instance_valid() {
                paper.mesh.set_global_position(paper.pos);
                let rock = (self.vfx_time_secs * 7.5 + paper.phase_seed).sin() * 0.72;
                paper.mesh.set_rotation(Vector3::new(
                    rock,
                    self.vfx_time_secs * 2.5 + paper.phase_seed,
                    rock * 0.8,
                ));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_receipt_whip(
        &mut self,
        safe_dt: f32,
        active: bool,
        fpos: Vector3,
        fwd: Vector3,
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
            self.receipt_elapsed_secs = 0.0;
            self.receipt_mid_pulse_done = false;
            self.update_receipt_ribbon_visual(false, fpos, fwd, 0.0);
            return;
        }
        self.receipt_elapsed_secs += safe_dt;
        let half_rad = self.receipt_half_angle_cos.clamp(-1.0, 1.0).acos();
        let sweep_rad = compute_receipt_whip_sweep_angle(
            self.receipt_elapsed_secs,
            self.receipt_duration_secs,
            half_rad,
        );
        self.update_receipt_ribbon_visual(true, fpos, fwd, sweep_rad);

        if !self.receipt_mid_pulse_done
            && self.receipt_elapsed_secs >= self.receipt_duration_secs * 0.48
        {
            self.receipt_mid_pulse_done = true;
            let (p_hits, n_hits_buf, n_hits_len) =
                self.apply_receipt_whip_arc(fpos, fwd, props, npcs, queue);
            let n_hits = &n_hits_buf[..n_hits_len];
            if p_hits > 0 || !n_hits.is_empty() {
                ferret.spawn_burst(
                    fpos + fwd * 4.5 + Vector3::new(0.0, 0.5, 0.0),
                    10,
                    Color::from_rgb(0.98, 0.98, 0.96),
                    5.8,
                    0.13,
                );
                juice.emit_confetti(fpos + fwd * 4.5 + Vector3::new(0.0, 0.55, 0.0), 16, 7.2);
                report_hits(
                    p_hits,
                    n_hits,
                    chaos_mult,
                    chaos,
                    activities,
                    audio,
                    nearest_landmark,
                    "COUPON FOLLOW-THROUGH!",
                );
            }
        }
    }

    fn apply_receipt_whip_arc(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
    ) -> (usize, [(Option<LandmarkId>, bool); 16], usize) {
        let origin = fpos + Vector3::new(0.0, 0.50, 0.0);
        let origin_arr = [origin.x, origin.y, origin.z];
        let fwd_arr = [fwd.x, fwd.y, fwd.z];

        props.collect_props_in_cone(
            origin,
            fwd,
            self.receipt_range_m,
            self.receipt_half_angle_cos,
            16,
            &mut self.scratch_props,
        );
        npcs.collect_npcs_in_cone(
            origin,
            fwd,
            self.receipt_range_m,
            self.receipt_half_angle_cos,
            16,
            &mut self.scratch_npcs,
        );

        let mut p_hits = 0_usize;
        for &rid_id in &self.scratch_props {
            if let Some(tpos) = props.prop_pos_by_rid_id(rid_id)
                && let Some(imp) = compute_coupon_whip_impulse(
                    origin_arr,
                    fwd_arr,
                    [tpos.x, tpos.y, tpos.z],
                    self.receipt_range_m,
                    self.receipt_half_angle_cos,
                    self.receipt_whip_power_mps,
                )
                && props.slam_prop_by_rid_id(rid_id, arr_to_vec3(imp), queue)
            {
                p_hits += 1;
            }
        }

        let mut n_hits = [(None, false); 16];
        let mut n_len = 0_usize;
        for &npc_id in &self.scratch_npcs {
            if n_len >= n_hits.len() {
                break;
            }
            if let Some(tpos) = npcs.npc_current_pos(npc_id)
                && let Some(imp) = compute_coupon_whip_impulse(
                    origin_arr,
                    fwd_arr,
                    [tpos.x, tpos.y, tpos.z],
                    self.receipt_range_m,
                    self.receipt_half_angle_cos,
                    self.receipt_whip_power_mps,
                )
                && let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(npc_id, arr_to_vec3(imp), queue)
            {
                n_hits[n_len] = hit;
                n_len += 1;
            }
        }
        (p_hits, n_hits, n_len)
    }

    fn update_receipt_ribbon_visual(
        &mut self,
        active: bool,
        fpos: Vector3,
        fwd: Vector3,
        sweep_rad: f32,
    ) {
        if !active {
            hide_mesh(&mut self.receipt_ribbon);
            hide_mesh(&mut self.receipt_tip_stripe);
            return;
        }
        let (s, c) = sweep_rad.sin_cos();
        let whip_dir =
            Vector3::new(fwd.x * c + fwd.z * s, 0.0, -fwd.x * s + fwd.z * c).normalized_or_zero();
        let start = fpos + Vector3::new(0.0, 0.54, 0.0) + whip_dir * 0.45;
        let len = self.receipt_range_m;
        let mid = start + whip_dir * (len * 0.5);
        let tip = start + whip_dir * len;
        let yaw = whip_dir.x.atan2(whip_dir.z);
        let wave_roll = (self.vfx_time_secs * 26.0).sin() * 0.35;

        if self.receipt_ribbon.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, wave_roll))
                .scaled(Vector3::new(0.28, 0.04, len));
            self.receipt_ribbon
                .set_global_transform(Transform3D::new(basis, mid));
            self.receipt_ribbon.set_visible(true);
        }
        if self.receipt_tip_stripe.is_instance_valid() {
            let tip_basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, wave_roll))
                .scaled(Vector3::new(0.32, 0.06, 0.65));
            self.receipt_tip_stripe
                .set_global_transform(Transform3D::new(tip_basis, tip));
            self.receipt_tip_stripe.set_visible(true);
        }
    }

    fn step_transient_vfx(&mut self, safe_dt: f32) {
        if self.ring_timer_secs > 0.0 {
            self.ring_timer_secs = (self.ring_timer_secs - safe_dt).max(0.0);
            if self.shockwave_ring.is_instance_valid() {
                if self.ring_timer_secs <= 0.0 {
                    self.shockwave_ring.set_visible(false);
                } else {
                    let frac =
                        1.0 - (self.ring_timer_secs / self.ring_duration_secs).clamp(0.0, 1.0);
                    let cur_r = 0.65 + (self.ring_target_radius_m - 0.65) * frac;
                    let diam = cur_r * 2.0;
                    let thick = (0.40 * (1.0 - frac * 0.65)).max(0.10);
                    self.shockwave_ring.set_global_position(self.ring_center);
                    self.shockwave_ring
                        .set_scale(Vector3::new(diam, thick, diam));
                }
            }
        }
        if self.cone_timer_secs > 0.0 {
            self.cone_timer_secs = (self.cone_timer_secs - safe_dt).max(0.0);
            if self.cone_vfx.is_instance_valid() {
                if self.cone_timer_secs <= 0.0 {
                    self.cone_vfx.set_visible(false);
                } else {
                    let frac =
                        1.0 - (self.cone_timer_secs / CONE_VFX_DURATION_SECS).clamp(0.0, 1.0);
                    let len = self.cone_range_m * (0.45 + 0.55 * frac);
                    let diam = (1.6 + 4.4 * frac) * 1.4;
                    let mid = self.cone_origin + self.cone_dir * (len * 0.5);
                    let basis = basis_align_y_scaled(-self.cone_dir, Vector3::new(diam, len, diam));
                    self.cone_vfx
                        .set_global_transform(Transform3D::new(basis, mid));
                    self.cone_vfx.set_visible(true);
                }
            }
        }
        if self.foam_poke_timer_secs > 0.0 {
            self.foam_poke_timer_secs = (self.foam_poke_timer_secs - safe_dt).max(0.0);
            if self.foam_poke_timer_secs <= 0.0 {
                hide_mesh(&mut self.foam_poke_beam);
                hide_mesh(&mut self.foam_poke_tip);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Zero-allocation targeting & shared VFX helpers
    // -----------------------------------------------------------------------

    fn trigger_ring(&mut self, center: Vector3, target_radius_m: f32, mat_slot: RingMatSlot) {
        if !self.shockwave_ring.is_instance_valid() {
            return;
        }
        self.ring_center = center;
        self.ring_target_radius_m = target_radius_m.max(1.0);
        self.ring_duration_secs = RING_VFX_DURATION_SECS;
        self.ring_timer_secs = RING_VFX_DURATION_SECS;
        self.shockwave_ring
            .set_material_override(&self.ring_mats[mat_slot as usize]);
        self.shockwave_ring.set_global_position(center);
        self.shockwave_ring.set_scale(Vector3::new(1.2, 0.35, 1.2));
        self.shockwave_ring.set_visible(true);
    }

    fn trigger_cone(&mut self, origin: Vector3, dir: Vector3, range_m: f32, mat_slot: ConeMatSlot) {
        if !self.cone_vfx.is_instance_valid() {
            return;
        }
        self.cone_origin = origin;
        self.cone_dir = normalize_horiz_vec3(dir);
        self.cone_range_m = range_m.max(2.0);
        self.cone_timer_secs = CONE_VFX_DURATION_SECS;
        self.cone_vfx
            .set_material_override(&self.cone_mats[mat_slot as usize]);
        self.cone_vfx.set_visible(true);
    }

    fn target_pos(
        &self,
        target: TrackedTarget,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> Option<Vector3> {
        match target {
            TrackedTarget::Prop(rid_id) => props.prop_pos_by_rid_id(rid_id),
            TrackedTarget::Npc(npc_id) => npcs
                .npc_current_pos(npc_id)
                .map(|p| p + Vector3::new(0.0, 0.72, 0.0)),
        }
    }

    fn find_initial_cone_target(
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
            1,
            &mut self.scratch_props,
        );
        npcs.collect_npcs_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            1,
            &mut self.scratch_npcs,
        );

        let best_prop = self.scratch_props.first().copied().and_then(|rid| {
            props
                .prop_pos_by_rid_id(rid)
                .map(|p| (TrackedTarget::Prop(rid), p))
        });
        let best_npc = self.scratch_npcs.first().copied().and_then(|id| {
            npcs.npc_current_pos(id)
                .map(|p| (TrackedTarget::Npc(id), p + Vector3::new(0.0, 0.72, 0.0)))
        });

        match (best_npc, best_prop) {
            (Some((tn, pn)), Some((tp, pp))) => {
                if (pn - origin).length_squared() <= (pp - origin).length_squared() {
                    Some((tn, pn))
                } else {
                    Some((tp, pp))
                }
            }
            (Some(n), None) => Some(n),
            (None, Some(p)) => Some(p),
            (None, None) => None,
        }
    }

    fn find_next_boomerang_target(
        &self,
        from: Vector3,
        max_radius_m: f32,
        visited: &[Option<TrackedTarget>],
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> Option<(TrackedTarget, Vector3)> {
        let r_sq = max_radius_m * max_radius_m;
        let mut best: Option<(TrackedTarget, Vector3, f32)> = None;

        for npc in &npcs.npcs {
            if npc.is_grabbed() {
                continue;
            }
            let cand = TrackedTarget::Npc(npc.id);
            if visited.contains(&Some(cand)) {
                continue;
            }
            let p = npc.current_pos() + Vector3::new(0.0, 0.72, 0.0);
            let d_sq = (p - from).length_squared();
            if d_sq <= r_sq && best.is_none_or(|(_, _, bd)| d_sq < bd) {
                best = Some((cand, p, d_sq));
            }
        }
        for prop in &props.props {
            if prop.pinned_by_mjolnir
                || !prop.body.is_instance_valid()
                || !prop.body.is_inside_tree()
            {
                continue;
            }
            let cand = TrackedTarget::Prop(prop.rid_id);
            if visited.contains(&Some(cand)) {
                continue;
            }
            let p = prop.body.get_global_position();
            let d_sq = (p - from).length_squared();
            if d_sq <= r_sq && best.is_none_or(|(_, _, bd)| d_sq < bd) {
                best = Some((cand, p, d_sq));
            }
        }
        best.map(|(t, p, _)| (t, p))
    }

    #[allow(clippy::too_many_arguments)]
    fn find_winch_pair(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        max_pair_dist_m: f32,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> Option<(TrackedTarget, Vector3, TrackedTarget, Vector3)> {
        props.collect_props_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            6,
            &mut self.scratch_props,
        );
        npcs.collect_npcs_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            6,
            &mut self.scratch_npcs,
        );

        // Build up to 8 stack-only interleaved candidates (zero heap allocs!).
        let mut cands: [(TrackedTarget, Vector3); 8] = [(TrackedTarget::Prop(0), Vector3::ZERO); 8];
        let mut len = 0_usize;
        let mut pi = 0_usize;
        let mut ni = 0_usize;
        while len < cands.len() && (pi < self.scratch_props.len() || ni < self.scratch_npcs.len()) {
            if ni < self.scratch_npcs.len() {
                let id = self.scratch_npcs[ni];
                ni += 1;
                if let Some(p) = npcs.npc_current_pos(id) {
                    cands[len] = (TrackedTarget::Npc(id), p + Vector3::new(0.0, 0.65, 0.0));
                    len += 1;
                }
            }
            if len >= cands.len() {
                break;
            }
            if pi < self.scratch_props.len() {
                let rid = self.scratch_props[pi];
                pi += 1;
                if let Some(p) = props.prop_pos_by_rid_id(rid) {
                    cands[len] = (TrackedTarget::Prop(rid), p);
                    len += 1;
                }
            }
        }

        let max_sq = max_pair_dist_m * max_pair_dist_m;
        for i in 0..len {
            for j in (i + 1)..len {
                let (ta, pa) = cands[i];
                let (tb, pb) = cands[j];
                if ta == tb {
                    continue;
                }
                let d_sq = (pa - pb).length_squared();
                if d_sq >= 0.25 && d_sq <= max_sq {
                    return Some((ta, pa, tb, pb));
                }
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Module-local Godot node, scoring, and basis helpers (zero allocs)
// ---------------------------------------------------------------------------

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

fn park_static_gizmo(body: &mut Gd<StaticBody3D>, shape_node: &mut Gd<CollisionShape3D>) {
    if shape_node.is_instance_valid() {
        shape_node.set_disabled(true);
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

fn place_orb(mi: &mut Gd<MeshInstance3D>, pos: Vector3, diam: f32) {
    if mi.is_instance_valid() && mi.is_inside_tree() {
        mi.set_global_position(pos);
        mi.set_scale(Vector3::splat(diam));
        mi.set_visible(true);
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
    fn resolve_world_time_scale_handles_freeze_slow_normal_and_default() {
        let def = AbilityTickOutcome::default();
        assert!((resolve_world_time_scale(&def) - 1.0).abs() < 1e-6);

        let frozen = AbilityTickOutcome {
            time_stop_active: true,
            world_time_scale: 0.0,
            ..Default::default()
        };
        assert!((resolve_world_time_scale(&frozen) - 0.0).abs() < 1e-6);

        let slowed = AbilityTickOutcome {
            time_slow_active: true,
            world_time_scale: ABILITY_TIME_SLOW_SCALE,
            ..Default::default()
        };
        assert!((resolve_world_time_scale(&slowed) - ABILITY_TIME_SLOW_SCALE).abs() < 1e-6);

        let nan_scale = AbilityTickOutcome {
            world_time_scale: f32::NAN,
            ..Default::default()
        };
        assert!((resolve_world_time_scale(&nan_scale) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn tube_man_wave_and_stanchion_layout_are_finite_and_symmetric() {
        let e0 = compute_tube_man_wave_euler(0.0, 0.5);
        let e1 = compute_tube_man_wave_euler(0.25, 0.5);
        let e_nan = compute_tube_man_wave_euler(f32::NAN, f32::NAN);
        assert!(is_finite_arr(e0) && is_finite_arr(e1) && is_finite_arr(e_nan));
        assert!((e0[0] - e1[0]).abs() > 0.05 || (e0[2] - e1[2]).abs() > 0.05);

        let (posts, yaw) = compute_stanchion_post_positions([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], 6.0);
        assert!(yaw.abs() < 1e-5);
        // Right vector for +Z forward is (-1, 0, 0), spanning +/-3.0 m laterally around x = 1.0.
        assert!((posts[0][0] - 4.0).abs() < 1e-4);
        assert!((posts[3][0] - (-2.0)).abs() < 1e-4);
        for p in &posts {
            assert!((p[2] - (3.0 + STANCHION_PLACE_DIST_M)).abs() < 1e-4);
        }
    }

    #[test]
    fn light_wall_pose_trails_safely_behind_and_clotheslines_crossing_npcs() {
        let (center, yaw, tangent, normal) =
            compute_light_wall_segment_pose([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        assert!((center[2] + LIGHT_WALL_TRAIL_OFFSET_M).abs() < 1e-4);
        assert!((yaw - FRAC_PI_2).abs() < 1e-4);
        assert!((tangent[2] - 1.0).abs() < 1e-5);
        assert!((normal[0].abs() - 1.0).abs() < 1e-5);

        // Inside wall ribbon -> clotheslined!
        assert!(point_clotheslined_by_light_wall(
            center,
            tangent,
            normal,
            [0.3, 1.5, center[2] + 0.5]
        ));
        // Far off to the side or high above -> clear!
        assert!(!point_clotheslined_by_light_wall(
            center,
            tangent,
            normal,
            [2.4, 1.5, center[2]]
        ));
        assert!(!point_clotheslined_by_light_wall(
            center,
            tangent,
            normal,
            [0.0, 4.5, center[2]]
        ));
        assert!(!point_clotheslined_by_light_wall(
            center,
            tangent,
            normal,
            [f32::NAN, 1.0, 0.0]
        ));
    }

    #[test]
    fn boomerang_pitch_balloon_bouquet_receipt_sweep_and_pool_selection_behave_deterministically() {
        // Boomerang clang pitch escalates strictly across hits 1..=6 and caps cleanly.
        let p1 = compute_boomerang_clang_pitch(1);
        let p3 = compute_boomerang_clang_pitch(3);
        let p6 = compute_boomerang_clang_pitch(6);
        let p9 = compute_boomerang_clang_pitch(9);
        assert!((p1 - 0.0).abs() < 1e-6);
        assert!(p3 > p1 && p6 > p3);
        assert!((p6 - p9).abs() < 1e-6);

        // Helium balloon bouquet fans stacked balloons and lifts higher on NPCs than props.
        let b_prop = compute_balloon_bouquet_offset(0, 0.0, 0.0, false);
        let b_npc = compute_balloon_bouquet_offset(0, 0.0, 0.0, true);
        let b_stack = compute_balloon_bouquet_offset(3, 0.0, 0.0, true);
        assert!(b_npc[1] > b_prop[1]);
        assert!(b_stack[1] > b_npc[1]);

        // Receipt whip sweeps smoothly from -half_angle to +half_angle.
        let half = 0.9_f32;
        let a_start = compute_receipt_whip_sweep_angle(0.0, 0.65, half);
        let a_mid = compute_receipt_whip_sweep_angle(0.325, 0.65, half);
        let a_end = compute_receipt_whip_sweep_angle(0.65, 0.65, half);
        assert!((a_start + half).abs() < 1e-5);
        assert!(a_mid.abs() < 1e-5);
        assert!((a_end - half).abs() < 1e-5);
        assert!((compute_receipt_whip_sweep_angle(f32::NAN, 0.65, half) - 0.0).abs() < 1e-6);

        // Jack-in-the-Box spring coil rings stack monotonically with ring index.
        let (h0, d0) = compute_jack_spring_ring_height(0, 0.5);
        let (h2, d2) = compute_jack_spring_ring_height(2, 0.5);
        assert!(h2 > h0 && d2 > d0);

        // Pool slot selector prefers free slots first, then recycles lowest spawn_order.
        let mixed = [(true, 5_u64), (false, 2_u64), (true, 1_u64)];
        assert_eq!(select_pool_slot_index(&mixed, |s| !s.0, |s| s.1), 1);
        let full = [(true, 8_u64), (true, 3_u64), (true, 12_u64)];
        assert_eq!(select_pool_slot_index(&full, |s| !s.0, |s| s.1), 1);
    }
}
