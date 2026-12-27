//! Zero-allocation pooled 3D world gizmos and 60 Hz Jolt physics controllers for Pack 3A
//! wearables (indices `50..75`: Nano-Noodle, Shadow-Dook Clones, Tesla Static, Rooster Stampede,
//! Piñata Sombrero, Conga Express, Beehive Wig, Wi-Fi Router, Tinfoil UFO, Traffic Warden,
//! Quantum Swap-Shades, Phase-Shift Visor, Watermelon Pip Gatling, Party Kazoo, Frog-Tongue,
//! Spaghetti Meatballs, Bedsheet Poltergeist, Snooze Alarm, Ring-Light Freeze, HOA Citations,
//! Recall-Loop Thruster, Elastic-Noodle Rig, Jump-Pad Dispenser, Pocket-Void Pack, Popcorn Kettle).
//!
//! All nodes and materials are pre-allocated once at startup from shared [`MeshCache`],
//! [`MaterialPalette`], and canonical `player::gear::build_*_node` builders — zero runtime heap
//! allocations, zero inline materials, zero `let _ =`, panic-free FFI.

use crate::game::activities::ActivityTracker;
use crate::game::audio::{AudioBank, SfxKind};
use crate::game::gear_gizmos_pack2::compute_gizmo_ground_y;
use crate::game::manager::ChaosManager;
use crate::game::vfx_particles::{
    ParticleStyle, VFX_COLOR_SLOT_CYAN, VFX_COLOR_SLOT_DISCO, VFX_COLOR_SLOT_GOLD,
    VFX_COLOR_SLOT_LIME, VFX_COLOR_SLOT_PURPLE, VFX_COLOR_SLOT_RED, WorldVfxJuice,
};
use crate::game::vfx_shaders::VfxShaderPalette;
use crate::physics::props::PropWorld;
use crate::physics::ragdoll_npc::NpcWorld;
use crate::physics::time_freeze::DeferredTimeStopQueue;
use crate::physics::tuning::clamp_vec3_len;
use crate::player::camera::OrbitCamera;
use crate::player::ferret::FerretAgent;
use crate::player::gear::{
    ABILITY_CONGA_MAX_COUPLED, ABILITY_HOA_TICKET_COUNT, ABILITY_JUMP_PAD_MAX_LIVE,
    ABILITY_MAX_FERRET_SPEED_MPS, ABILITY_MAX_PROP_IMPULSE_MPS, ABILITY_MEATBALL_COUNT,
    ABILITY_PINATA_CANDY_COUNT, ABILITY_POCKET_VOID_MAX_STORED, ABILITY_ROOSTER_CHICKEN_COUNT,
    ABILITY_SHADOW_CLONE_COUNT, ABILITY_TESLA_MAX_TARGETS, ABILITY_UFO_MAX_TARGETS,
    AbilityActivation, AbilityEffectKind, AbilityTickOutcome, build_jump_pad_node,
    build_meatball_node, build_ufo_saucer_node, compute_candy_scatter_offsets,
    compute_conga_slot_target, compute_elastic_snap_vel, compute_jump_pad_launch_vel,
    compute_jump_pad_transform, compute_meatball_spawn_velocities, compute_rooster_wedge_positions,
    compute_shadow_clone_offsets,
};
use crate::world::builders::NpcRole;
use crate::world::landmarks::LandmarkId;
use crate::world::map::IslandMap;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{ArrayMesh, MeshInstance3D, Node3D, ShaderMaterial, StandardMaterial3D};
use godot::prelude::*;
use std::f32::consts::TAU;
use std::rc::Rc;

const SHADOW_CLONE_POOL_CAP: usize = ABILITY_SHADOW_CLONE_COUNT;
const TESLA_ARC_POOL_CAP: usize = ABILITY_TESLA_MAX_TARGETS;
const ROOSTER_POOL_CAP: usize = ABILITY_ROOSTER_CHICKEN_COUNT;
const PINATA_CANDY_POOL_CAP: usize = ABILITY_PINATA_CANDY_COUNT;
const CONGA_POOL_CAP: usize = ABILITY_CONGA_MAX_COUPLED;
const BEE_POOL_CAP: usize = 4;
const WIFI_RING_POOL_CAP: usize = 3;
const UFO_TARGET_CAP: usize = ABILITY_UFO_MAX_TARGETS;
const PIP_POOL_CAP: usize = 8;
const MEATBALL_POOL_CAP: usize = 6;
const HOA_TICKET_POOL_CAP: usize = ABILITY_HOA_TICKET_COUNT;
const JUMP_PAD_POOL_CAP: usize = ABILITY_JUMP_PAD_MAX_LIVE;
const POPCORN_POOL_CAP: usize = 12;

const PACK3A_PULSE_INTERVAL_SECS: f32 = 0.16;
const MAX_RAGDOLL_VOICES_PER_BURST: usize = 2;
const FULL_SPHERE_COS: f32 = -1.01;
const RING_FLASH_DEFAULT_SECS: f32 = 0.45;
const MEATBALL_GRAVITY_MPS2: f32 = 18.0;
const MEATBALL_BOUNCE_RESTITUTION: f32 = 0.68;
const MEATBALL_DRAG_PER_S: f32 = 0.22;
const MEATBALL_HIT_COOLDOWN_SECS: f32 = 0.24;
const JUMP_PAD_ARM_COOLDOWN_SECS: f32 = 0.22;
const JUMP_PAD_BOUNCE_COOLDOWN_SECS: f32 = 0.35;
const JUMP_PAD_WORLD_COOLDOWN_SECS: f32 = 0.28;
const JUMP_PAD_PULSE_SECS: f32 = 0.26;
const JUMP_PAD_VERTICAL_BAND_M: f32 = 1.45;
const CONGA_HOVER_GAIN: f32 = 11.5;
const UFO_HOVER_GAIN: f32 = 9.5;
const POCKET_VOID_HOVER_GAIN: f32 = 14.0;
const FROG_HOVER_GAIN: f32 = 15.0;
const PIP_LIFETIME_SECS: f32 = 0.62;
const HOA_TICKET_GRAVITY_MPS2: f32 = 6.5;
const HOA_TICKET_LIFETIME_SECS: f32 = 0.85;
const POPCORN_GRAVITY_MPS2: f32 = 17.0;
const POPCORN_LIFETIME_SECS: f32 = 0.58;
const CANDY_GRAVITY_MPS2: f32 = 18.0;
const SWAP_BEAM_SECS: f32 = 0.40;
const RECALL_BEAM_SECS: f32 = 0.46;
const SWAP_MIN_RADIAL_CLEARANCE_M: f32 = 1.50;
const SWAP_WALL_BACKOFF_M: f32 = 0.45;
const SWAP_VERTICAL_LIFT_M: f32 = 0.65;
const SWAP_MIN_GROUND_CLEARANCE_M: f32 = 0.85;
const SWAP_PROP_FLOOR_LIFT_M: f32 = 0.35;
const RAGDOLL_POOL_SOFT_CAP: usize = 20;
const MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackedTarget {
    Prop(u64),
    Npc(u64),
}

#[derive(Debug, Clone, Copy)]
enum RingColorSlot {
    Cyan = 0,
    Gold = 1,
    Red = 2,
    Purple = 3,
    Warm = 4,
}

struct CandySlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    ground_y: f32,
    remaining_secs: f32,
}

struct PipSeedSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
}

struct MeatballSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    radius_m: f32,
    remaining_secs: f32,
    hit_cd_secs: f32,
    knockback_power_mps: f32,
    roll_rad: f32,
    spawn_order: u64,
}

struct HoaTicketSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    weight_impulse_mps: f32,
    detonated: bool,
}

struct JumpPadSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    fwd: Vector3,
    radius_m: f32,
    launch_y_mps: f32,
    launch_fwd_mps: f32,
    remaining_secs: f32,
    ferret_cd_secs: f32,
    world_cd_secs: f32,
    pulse_secs: f32,
    spawn_order: u64,
}

struct PopcornSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    popped: bool,
    pop_radius_m: f32,
    pop_power_mps: f32,
}

/// Pure-Rust meatball vertical bounce step against ground elevation (`ground_y_m + radius_m`).
pub fn step_meatball_bounce_y(
    pos_y_m: f32,
    vel_y_mps: f32,
    ground_y_m: f32,
    radius_m: f32,
    dt_secs: f32,
) -> (f32, f32, bool) {
    if !pos_y_m.is_finite()
        || !vel_y_mps.is_finite()
        || !ground_y_m.is_finite()
        || !radius_m.is_finite()
        || !dt_secs.is_finite()
        || dt_secs <= 0.0
    {
        return (ground_y_m.max(-100.0), 0.0, false);
    }
    let floor_y = ground_y_m + radius_m.clamp(0.15, 2.0);
    let next_vy = vel_y_mps - MEATBALL_GRAVITY_MPS2 * dt_secs;
    let next_y = pos_y_m + next_vy * dt_secs;
    if next_y <= floor_y {
        let bounced_vy = if next_vy < -1.4 {
            (-next_vy * MEATBALL_BOUNCE_RESTITUTION).min(14.0)
        } else {
            0.0
        };
        (floor_y, bounced_vy, next_vy < -1.4)
    } else {
        (next_y, next_vy, false)
    }
}

/// Pure-Rust horizontal distance-squared test + vertical band check for stunt jump pads.
pub fn is_within_jump_pad_trigger(
    pad_pos_m: [f32; 3],
    target_pos_m: [f32; 3],
    pad_radius_m: f32,
) -> bool {
    if !pad_radius_m.is_finite() || pad_radius_m <= 0.0 {
        return false;
    }
    let dx = target_pos_m[0] - pad_pos_m[0];
    let dy = target_pos_m[1] - pad_pos_m[1];
    let dz = target_pos_m[2] - pad_pos_m[2];
    if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() {
        return false;
    }
    dy.abs() <= JUMP_PAD_VERTICAL_BAND_M && (dx * dx + dz * dz) <= pad_radius_m * pad_radius_m
}

/// Pure-Rust telescoping kazoo extension length (`0.4 m..=range_m`) peaking cleanly mid-duration.
pub fn compute_kazoo_extension_m(remaining_secs: f32, duration_secs: f32, range_m: f32) -> f32 {
    if !remaining_secs.is_finite()
        || !duration_secs.is_finite()
        || !range_m.is_finite()
        || remaining_secs <= 0.0
        || duration_secs <= 0.0
        || range_m <= 0.0
    {
        return 0.0;
    }
    let frac = (1.0 - remaining_secs / duration_secs).clamp(0.0, 1.0);
    let triangle = if frac < 0.35 {
        frac / 0.35
    } else {
        (1.0 - frac) / 0.65
    };
    let eased = triangle.clamp(0.0, 1.0);
    0.45 + (range_m.max(0.5) - 0.45) * (eased * (2.0 - eased))
}

/// Pure-Rust pocket-void supernova belch fan velocity clamped strictly to `ABILITY_MAX_PROP_IMPULSE_MPS`.
pub fn compute_pocket_void_belch_vel(
    forward_dir: [f32; 3],
    slot_idx: usize,
    total_count: usize,
    belch_speed_mps: f32,
) -> [f32; 3] {
    let fx = if forward_dir[0].is_finite() {
        forward_dir[0]
    } else {
        0.0
    };
    let fz = if forward_dir[2].is_finite() {
        forward_dir[2]
    } else {
        1.0
    };
    let flen = (fx * fx + fz * fz).sqrt();
    let (nx, nz) = if flen > 1e-4 {
        (fx / flen, fz / flen)
    } else {
        (0.0, 1.0)
    };
    let rx = -nz;
    let rz = nx;
    let denom = total_count.max(1) as f32;
    let spread = if total_count <= 1 {
        0.0
    } else {
        ((slot_idx as f32) / (denom - 1.0) - 0.5) * 0.72
    };
    let (s, c) = spread.sin_cos();
    let dx = nx * c + rx * s;
    let dz = nz * c + rz * s;
    let speed = if belch_speed_mps.is_finite() {
        belch_speed_mps.clamp(8.0, ABILITY_MAX_PROP_IMPULSE_MPS)
    } else {
        26.0
    };
    let lift_y = 5.5 + ((slot_idx % 3) as f32) * 1.8;
    clamp_vec3_len(
        [dx * speed, lift_y, dz * speed],
        ABILITY_MAX_PROP_IMPULSE_MPS,
    )
}

/// Pure-Rust horizontal clearance target `[x, z]` for `MomentumTransferSwap` so the teleported
/// `FerretPlayer` (`CharacterBody3D`) keeps at least `SWAP_MIN_RADIAL_CLEARANCE_M` separation from
/// the swapped prop/NPC placed at `ferret_pos` and backs off slightly from surfaces behind the
/// swapped target.
pub fn compute_safe_swap_ferret_dest_xz(
    ferret_pos: [f32; 3],
    target_old_pos: [f32; 3],
    fallback_fwd: [f32; 3],
) -> [f32; 2] {
    let safe_fpos = if ferret_pos.iter().all(|c| c.is_finite()) {
        ferret_pos
    } else {
        [0.0; 3]
    };
    let safe_tpos = if target_old_pos.iter().all(|c| c.is_finite()) {
        target_old_pos
    } else {
        safe_fpos
    };
    let dx = safe_tpos[0] - safe_fpos[0];
    let dz = safe_tpos[2] - safe_fpos[2];
    let dist_xz = dx.hypot(dz);
    let (dir_x, dir_z) = if dist_xz.is_finite() && dist_xz > 1e-3 {
        (dx / dist_xz, dz / dist_xz)
    } else {
        let fl = fallback_fwd[0].hypot(fallback_fwd[2]);
        if fl.is_finite() && fl > 1e-3 {
            (fallback_fwd[0] / fl, fallback_fwd[2] / fl)
        } else {
            (0.0, -1.0)
        }
    };
    if !dist_xz.is_finite() || dist_xz < SWAP_MIN_RADIAL_CLEARANCE_M {
        [
            safe_fpos[0] + dir_x * SWAP_MIN_RADIAL_CLEARANCE_M,
            safe_fpos[2] + dir_z * SWAP_MIN_RADIAL_CLEARANCE_M,
        ]
    } else {
        let backoff = (dist_xz - SWAP_MIN_RADIAL_CLEARANCE_M).min(SWAP_WALL_BACKOFF_M);
        [safe_tpos[0] - dir_x * backoff, safe_tpos[2] - dir_z * backoff]
    }
}

/// Pure-Rust safe destination for `MomentumTransferSwap` lifting the ferret cleanly above both
/// `target_old_pos.y` and `dest_ground_y_m` to avoid Jolt `CharacterBody3D` depenetration spikes.
pub fn compute_safe_swap_ferret_dest(
    ferret_pos: [f32; 3],
    target_old_pos: [f32; 3],
    fallback_fwd: [f32; 3],
    dest_ground_y_m: f32,
) -> [f32; 3] {
    let xz = compute_safe_swap_ferret_dest_xz(ferret_pos, target_old_pos, fallback_fwd);
    let base_y = if target_old_pos[1].is_finite() {
        target_old_pos[1]
    } else if ferret_pos[1].is_finite() {
        ferret_pos[1]
    } else {
        0.0
    };
    let gy = if dest_ground_y_m.is_finite() {
        dest_ground_y_m
    } else {
        base_y
    };
    let dest_y = (base_y + SWAP_VERTICAL_LIFT_M).max(gy + SWAP_MIN_GROUND_CLEARANCE_M);
    [xz[0], dest_y, xz[1]]
}

/// Lazily-initialized world-gizmo controller for all 25 Pack 3A wearables (`50..75`).
///
/// Allocates zero Godot nodes at startup; the pooled rig is created on first Pack 3A trigger.
pub struct Pack3AWorldGizmos {
    parent: Gd<Node3D>,
    mats: Rc<MaterialPalette>,
    mesh_cache: Rc<MeshCache>,
    vfx_shaders: Rc<VfxShaderPalette>,
    inner: Option<Box<Pack3AWorldGizmosInner>>,
}

impl Pack3AWorldGizmos {
    /// Create a lightweight lazy handle for Pack 3A world gizmos under `parent` (zero boot nodes).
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

    fn ensure_init(&mut self) -> Option<&mut Pack3AWorldGizmosInner> {
        if self.inner.is_none() {
            if !self.parent.is_instance_valid() || !self.parent.is_inside_tree() {
                return None;
            }
            self.inner = Some(Box::new(Pack3AWorldGizmosInner::new(
                &mut self.parent,
                &self.mats,
                &self.mesh_cache,
                &self.vfx_shaders,
            )));
        }
        self.inner.as_deref_mut()
    }

    /// Number of active mirroring shadow ferret clones (`0` or `4`).
    pub fn shadow_clones_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.shadow_clones_live())
    }

    /// Number of active stampeding rooster chickens (`0` or `7`).
    pub fn rooster_chickens_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.rooster_chickens_live())
    }

    /// Whether the Tinfoil Hat mini-UFO tractor beam is actively hovering.
    pub fn ufo_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.ufo_active())
    }

    /// Number of currently rolling giant meatballs (`0..=6`).
    pub fn meatballs_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.meatballs_live())
    }

    /// Number of currently live deployed stunt jump pads (`0..=4`).
    pub fn jump_pads_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.jump_pads_live())
    }

    /// Number of props/NPCs currently held inside the Pocket-Void Pack (`0..=10`).
    pub fn pocket_void_held(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.pocket_void_held())
    }

    /// Whether the Elastic-Noodle Rig slingshot anchor is currently taut and armed.
    pub fn elastic_anchored(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.elastic_anchored())
    }

    /// Immediately clear and hide all pooled Pack 3A gizmos (e.g. on fast-travel teleport).
    pub fn reset(&mut self) {
        if let Some(inner) = self.inner.as_deref_mut() {
            inner.reset();
        }
    }

    /// Free the pooled container node cleanly on `exit_tree`.
    pub fn shutdown(&mut self) {
        if let Some(mut inner) = self.inner.take() {
            inner.shutdown();
        }
    }

    /// Execute any Pack 3A `AbilityEffectKind` (`50..75` plus early snap/belch), returning `true`
    /// when handled.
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

    /// Step all active Pack 3A pooled gizmos, projectiles, and sustained 60 Hz physics fields.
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

/// Complete pooled world-gizmo controller for all 25 Pack 3A wearables (`50..75`).
struct Pack3AWorldGizmosInner {
    root: Gd<Node3D>,
    // Shared transient flash ring & beam
    flash_ring: Gd<MeshInstance3D>,
    ring_mats: [Gd<ShaderMaterial>; 5],
    flash_ring_center: Vector3,
    flash_ring_radius_m: f32,
    flash_ring_timer_secs: f32,
    flash_ring_duration_secs: f32,
    link_beam: Gd<MeshInstance3D>,
    link_beam_timer_secs: f32,
    // 51 ShadowDookHeadband
    shadow_clones: [Gd<Node3D>; SHADOW_CLONE_POOL_CAP],
    shadow_clones_active_local: bool,
    shadow_clone_bump_radius_m: f32,
    shadow_clone_bump_power_mps: f32,
    // 52 TeslaStaticHelmet
    tesla_arcs: [Gd<MeshInstance3D>; TESLA_ARC_POOL_CAP],
    tesla_sparks: [Gd<MeshInstance3D>; TESLA_ARC_POOL_CAP],
    tesla_arc_timer_secs: f32,
    // 53 RoosterCrown
    rooster_nodes: [Gd<MeshInstance3D>; ROOSTER_POOL_CAP],
    rooster_active: bool,
    rooster_origin: Vector3,
    rooster_dir: Vector3,
    rooster_elapsed_secs: f32,
    rooster_duration_secs: f32,
    rooster_bump_power_mps: f32,
    // 54 PinataSombrero
    candies: [CandySlot; PINATA_CANDY_POOL_CAP],
    // 55 ConductorCap
    conga_cars: [Option<TrackedTarget>; CONGA_POOL_CAP],
    conga_links: [Gd<MeshInstance3D>; CONGA_POOL_CAP],
    conga_active_local: bool,
    conga_whip_power_mps: f32,
    // 56 BeehiveWig
    honey_orb: Gd<MeshInstance3D>,
    bee_nodes: [Gd<Node3D>; BEE_POOL_CAP],
    beehive_timer_secs: f32,
    beehive_target: Option<TrackedTarget>,
    beehive_pos: Vector3,
    beehive_swarm_radius_m: f32,
    beehive_panic_power_mps: f32,
    // 57 WifiRouterCrown
    wifi_rings: [Gd<MeshInstance3D>; WIFI_RING_POOL_CAP],
    wifi_timer_secs: f32,
    wifi_center: Vector3,
    wifi_radius_m: f32,
    // 58 TinfoilHat
    ufo_node: Gd<Node3D>,
    ufo_beam_cone: Gd<MeshInstance3D>,
    ufo_targets: [Option<TrackedTarget>; UFO_TARGET_CAP],
    ufo_active_local: bool,
    ufo_hover_height_m: f32,
    ufo_drop_spin_power_mps: f32,
    // 61 PhaseShiftVisor
    phase_dome: Gd<MeshInstance3D>,
    phase_ring: Gd<MeshInstance3D>,
    phase_pop_radius_m: f32,
    phase_pop_power_mps: f32,
    // 62 WatermelonSmile
    pip_seeds: [PipSeedSlot; PIP_POOL_CAP],
    pip_next_slot: usize,
    pip_fire_accum_secs: f32,
    pip_interval_secs: f32,
    pip_speed_mps: f32,
    pip_range_m: f32,
    pip_impulse_mps: f32,
    // 63 PartyKazooMask
    kazoo_bar: Gd<MeshInstance3D>,
    kazoo_tip: Gd<MeshInstance3D>,
    kazoo_timer_secs: f32,
    kazoo_duration_secs: f32,
    kazoo_range_m: f32,
    // 64 FrogTongueSnout
    frog_bar: Gd<MeshInstance3D>,
    frog_tip: Gd<MeshInstance3D>,
    frog_timer_secs: f32,
    frog_duration_secs: f32,
    frog_target: Option<TrackedTarget>,
    frog_fallback_pos: Vector3,
    frog_whip_power_mps: f32,
    frog_whipped: bool,
    // 65 SpaghettiMustache
    meatballs: [MeatballSlot; MEATBALL_POOL_CAP],
    // 67 SnoozeSleepMask
    snooze_ring: Gd<MeshInstance3D>,
    snooze_launch_y_mps: f32,
    // 69 HoaReadingGlasses
    hoa_tickets: [HoaTicketSlot; HOA_TICKET_POOL_CAP],
    // 71 ElasticNoodleRig
    elastic_bar: Gd<MeshInstance3D>,
    elastic_anchor_orb: Gd<MeshInstance3D>,
    elastic_anchored_local: bool,
    elastic_snap_power_mps: f32,
    // 72 JumpPadDispenser
    jump_pads: [JumpPadSlot; JUMP_PAD_POOL_CAP],
    // 73 PocketVoidPack
    void_sphere: Gd<MeshInstance3D>,
    void_ring: Gd<MeshInstance3D>,
    pocket_void_targets: Vec<TrackedTarget>,
    pocket_void_active_local: bool,
    pocket_void_inhale_radius_m: f32,
    pocket_void_max_stored: usize,
    pocket_void_belch_speed_mps: f32,
    // 74 PopcornKettlePack
    popcorn_puffs: [PopcornSlot; POPCORN_POOL_CAP],
    popcorn_next_slot: usize,
    popcorn_accum_secs: f32,
    popcorn_interval_secs: f32,
    popcorn_pop_radius_m: f32,
    popcorn_pop_power_mps: f32,
    // Timers & zero-alloc scratch buffers
    pulse_accum_secs: f32,
    vfx_time_secs: f32,
    next_spawn_order: u64,
    scratch_props: Vec<u64>,
    scratch_npcs: Vec<u64>,
    scratch_npc_hits: Vec<(Option<LandmarkId>, bool)>,
}

impl Pack3AWorldGizmosInner {
    /// Allocate and mount all pooled Pack 3A world gizmo nodes on first Pack 3A trigger.
    fn new(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("Pack3AWorldGizmos");
        parent.add_child(&root);

        let flash_ring = make_shader_mesh(
            &mut root,
            "Pack3AFlashRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );
        let ring_mats = [
            vfx_shaders.ring_cyan.clone(),
            vfx_shaders.ring_gold.clone(),
            vfx_shaders.ring_red.clone(),
            vfx_shaders.ring_purple.clone(),
            vfx_shaders.ring_gold.clone(),
        ];
        let link_beam = make_shader_mesh(
            &mut root,
            "Pack3ALinkBeam",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_lightning_cyan,
        );

        // 51 ShadowDookHeadband: 4 stylized dark ninja ferret clone nodes.
        let shadow_clones = std::array::from_fn(|i| {
            let clone = build_shadow_clone_node(i, mats, mesh_cache);
            root.add_child(&clone);
            clone
        });

        // 52 TeslaStaticHelmet: 8 chain-lightning arc cylinders + 8 contact sparks.
        let tesla_arcs = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("TeslaArc_{i}"),
                &mesh_cache.cyl_8,
                &vfx_shaders.beam_lightning_cyan,
            )
        });
        let tesla_sparks = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("TeslaSpark_{i}"),
                &mesh_cache.sphere_12x6,
                &vfx_shaders.dome_zero_g_cyan,
            )
        });

        // 53 RoosterCrown: 7 pooled chicken meshes from MeshCache.
        let chicken_mesh = mesh_cache.npc_mesh(NpcRole::Chicken);
        let rooster_nodes = std::array::from_fn(|i| {
            make_vfx_mesh(
                &mut root,
                &format!("RoosterStampede_{i}"),
                chicken_mesh,
                &mats.vertex_color_lit,
            )
        });

        // 54 PinataSombrero: 18 pooled bright candy cubes/spheres.
        let candy_mats = [
            &mats.cup_red,
            &mats.hard_hat_yellow,
            &mats.crystal_cyan,
            &mats.shopper_pink,
            &mats.musician_purple,
            &mats.trampoline_blue,
        ];
        let candies = std::array::from_fn(|i| {
            let mesh_ref = if i % 2 == 0 {
                &mesh_cache.box_unit
            } else {
                &mesh_cache.sphere_12x6
            };
            let mesh = make_vfx_mesh(
                &mut root,
                &format!("PinataCandy_{i}"),
                mesh_ref,
                candy_mats[i % candy_mats.len()],
            );
            CandySlot {
                mesh,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                ground_y: 0.0,
                remaining_secs: 0.0,
            }
        });

        // 55 ConductorCap: 5 brass coupling link bars.
        let conga_links = std::array::from_fn(|i| {
            make_vfx_mesh(
                &mut root,
                &format!("CongaLink_{i}"),
                &mesh_cache.cyl_8,
                &mats.hoard_glow,
            )
        });

        // 56 BeehiveWig: golden honey orb + 4 orbiting cartoon bees.
        let honey_orb = make_vfx_mesh(
            &mut root,
            "BeehiveHoneyOrb",
            &mesh_cache.sphere_12x6,
            &mats.hoard_glow,
        );
        let bee_nodes = std::array::from_fn(|i| {
            let bee = build_cartoon_bee_node(i, mats, mesh_cache);
            root.add_child(&bee);
            bee
        });

        // 57 WifiRouterCrown: 3 pulsing concentric Wi-Fi rings.
        let wifi_rings = std::array::from_fn(|i| {
            let mat = if i % 2 == 0 {
                &vfx_shaders.ring_red
            } else {
                &vfx_shaders.ring_cyan
            };
            make_shader_mesh(
                &mut root,
                &format!("WifiDeadZoneRing_{i}"),
                &mesh_cache.torus_12x6,
                mat,
            )
        });

        // 58 TinfoilHat: canonical UFO saucer + translucent tractor beam cone.
        let mut ufo_node = build_ufo_saucer_node(mats, mesh_cache);
        ufo_node.set_name("TinfoilUfoSaucer");
        ufo_node.set_visible(false);
        root.add_child(&ufo_node);
        let ufo_beam_cone = make_shader_mesh(
            &mut root,
            "TinfoilUfoBeamCone",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_ufo_green,
        );

        // 61 PhaseShiftVisor: ghost halo dome + cyan orbit ring.
        let phase_dome = make_shader_mesh(
            &mut root,
            "PhaseShiftDome",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_zero_g_cyan,
        );
        let phase_ring = make_shader_mesh(
            &mut root,
            "PhaseShiftRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );

        // 62 WatermelonSmile: 8 pooled glossy black watermelon seeds.
        let pip_seeds = std::array::from_fn(|i| PipSeedSlot {
            mesh: make_vfx_mesh(
                &mut root,
                &format!("WatermelonPip_{i}"),
                &mesh_cache.sphere_12x6,
                &mats.eye_black,
            ),
            active: false,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            remaining_secs: 0.0,
        });

        // 63 PartyKazooMask: extending colorful kazoo tube + flared horn tip.
        let kazoo_bar = make_vfx_mesh(
            &mut root,
            "PartyKazooBar",
            &mesh_cache.cyl_12,
            &mats.carnival_stripe,
        );
        let kazoo_tip = make_vfx_mesh(
            &mut root,
            "PartyKazooTip",
            &mesh_cache.cone_10,
            &mats.hard_hat_yellow,
        );

        // 64 FrogTongueSnout: pink elastic tongue bar + sticky tip orb.
        let frog_bar = make_vfx_mesh(
            &mut root,
            "FrogTongueBar",
            &mesh_cache.cyl_8,
            &mats.pink_nose,
        );
        let frog_tip = make_vfx_mesh(
            &mut root,
            "FrogTongueTip",
            &mesh_cache.sphere_12x6,
            &mats.shopper_pink,
        );

        // 65 SpaghettiMustache: 6 pooled canonical marinara meatball spheres.
        let meatballs = std::array::from_fn(|i| {
            let mut node = build_meatball_node(mats, mesh_cache);
            node.set_name(&format!("SpaghettiMeatball_{i}"));
            node.set_visible(false);
            root.add_child(&node);
            MeatballSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                radius_m: 0.60,
                remaining_secs: 0.0,
                hit_cd_secs: 0.0,
                knockback_power_mps: 21.0,
                roll_rad: 0.0,
                spawn_order: 0,
            }
        });

        // 67 SnoozeSleepMask: lavender lullaby ring.
        let snooze_ring = make_shader_mesh(
            &mut root,
            "SnoozeLullabyRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_purple,
        );

        // 69 HoaReadingGlasses: 6 neon-orange citation fine tickets.
        let hoa_tickets = std::array::from_fn(|i| HoaTicketSlot {
            mesh: make_vfx_mesh(
                &mut root,
                &format!("HoaCitationTicket_{i}"),
                &mesh_cache.box_unit,
                &mats.highway_orange,
            ),
            active: false,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            remaining_secs: 0.0,
            weight_impulse_mps: 16.5,
            detonated: false,
        });

        // 71 ElasticNoodleRig: glowing slingshot tether + anchor pin orb.
        let elastic_bar = make_shader_mesh(
            &mut root,
            "ElasticNoodleBar",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_psi_magenta,
        );
        let elastic_anchor_orb = make_vfx_mesh(
            &mut root,
            "ElasticAnchorOrb",
            &mesh_cache.sphere_12x6,
            &mats.shopper_pink,
        );

        // 72 JumpPadDispenser: 4 pooled canonical stunt bounce pads.
        let jump_pads = std::array::from_fn(|i| {
            let mut node = build_jump_pad_node(mats, mesh_cache);
            node.set_name(&format!("JumpPad_{i}"));
            node.set_visible(false);
            root.add_child(&node);
            JumpPadSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                fwd: Vector3::FORWARD,
                radius_m: 1.65,
                launch_y_mps: 20.5,
                launch_fwd_mps: 11.0,
                remaining_secs: 0.0,
                ferret_cd_secs: 0.0,
                world_cd_secs: 0.0,
                pulse_secs: 0.0,
                spawn_order: 0,
            }
        });

        // 73 PocketVoidPack: swirling dark-violet void sphere + cyan horizon ring.
        let void_sphere = make_shader_mesh(
            &mut root,
            "PocketVoidSphere",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_void_dark,
        );
        let void_ring = make_shader_mesh(
            &mut root,
            "PocketVoidRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_purple,
        );

        // 74 PopcornKettlePack: 12 pooled buttery yellow/cream popcorn puffs.
        let popcorn_puffs = std::array::from_fn(|i| {
            let mat = if i % 2 == 0 {
                &mats.pastel_yellow
            } else {
                &mats.fur_cream
            };
            PopcornSlot {
                mesh: make_vfx_mesh(
                    &mut root,
                    &format!("PopcornPuff_{i}"),
                    &mesh_cache.sphere_12x6,
                    mat,
                ),
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                remaining_secs: 0.0,
                popped: false,
                pop_radius_m: 3.2,
                pop_power_mps: 16.5,
            }
        });

        Self {
            root,
            flash_ring,
            ring_mats,
            flash_ring_center: Vector3::ZERO,
            flash_ring_radius_m: 1.0,
            flash_ring_timer_secs: 0.0,
            flash_ring_duration_secs: RING_FLASH_DEFAULT_SECS,
            link_beam,
            link_beam_timer_secs: 0.0,
            shadow_clones,
            shadow_clones_active_local: false,
            shadow_clone_bump_radius_m: 1.65,
            shadow_clone_bump_power_mps: 17.5,
            tesla_arcs,
            tesla_sparks,
            tesla_arc_timer_secs: 0.0,
            rooster_nodes,
            rooster_active: false,
            rooster_origin: Vector3::ZERO,
            rooster_dir: Vector3::FORWARD,
            rooster_elapsed_secs: 0.0,
            rooster_duration_secs: 5.0,
            rooster_bump_power_mps: 18.5,
            candies,
            conga_cars: [None; CONGA_POOL_CAP],
            conga_links,
            conga_active_local: false,
            conga_whip_power_mps: 22.0,
            honey_orb,
            bee_nodes,
            beehive_timer_secs: 0.0,
            beehive_target: None,
            beehive_pos: Vector3::ZERO,
            beehive_swarm_radius_m: 5.5,
            beehive_panic_power_mps: 18.0,
            wifi_rings,
            wifi_timer_secs: 0.0,
            wifi_center: Vector3::ZERO,
            wifi_radius_m: 12.0,
            ufo_node,
            ufo_beam_cone,
            ufo_targets: [None; UFO_TARGET_CAP],
            ufo_active_local: false,
            ufo_hover_height_m: 6.5,
            ufo_drop_spin_power_mps: 19.5,
            phase_dome,
            phase_ring,
            phase_pop_radius_m: 7.0,
            phase_pop_power_mps: 24.0,
            pip_seeds,
            pip_next_slot: 0,
            pip_fire_accum_secs: 0.0,
            pip_interval_secs: 0.08,
            pip_speed_mps: 28.0,
            pip_range_m: 18.0,
            pip_impulse_mps: 11.5,
            kazoo_bar,
            kazoo_tip,
            kazoo_timer_secs: 0.0,
            kazoo_duration_secs: 0.45,
            kazoo_range_m: 6.5,
            frog_bar,
            frog_tip,
            frog_timer_secs: 0.0,
            frog_duration_secs: 1.4,
            frog_target: None,
            frog_fallback_pos: Vector3::ZERO,
            frog_whip_power_mps: 22.0,
            frog_whipped: false,
            meatballs,
            snooze_ring,
            snooze_launch_y_mps: 18.5,
            hoa_tickets,
            elastic_bar,
            elastic_anchor_orb,
            elastic_anchored_local: false,
            elastic_snap_power_mps: 30.0,
            jump_pads,
            void_sphere,
            void_ring,
            pocket_void_targets: Vec::with_capacity(ABILITY_POCKET_VOID_MAX_STORED),
            pocket_void_active_local: false,
            pocket_void_inhale_radius_m: 10.5,
            pocket_void_max_stored: ABILITY_POCKET_VOID_MAX_STORED,
            pocket_void_belch_speed_mps: 28.0,
            popcorn_puffs,
            popcorn_next_slot: 0,
            popcorn_accum_secs: 0.0,
            popcorn_interval_secs: 0.14,
            popcorn_pop_radius_m: 3.2,
            popcorn_pop_power_mps: 16.5,
            pulse_accum_secs: 0.0,
            vfx_time_secs: 0.0,
            next_spawn_order: 0,
            scratch_props: Vec::with_capacity(16),
            scratch_npcs: Vec::with_capacity(16),
            scratch_npc_hits: Vec::with_capacity(16),
        }
    }

    // -----------------------------------------------------------------------
    // Debug telemetry getters
    // -----------------------------------------------------------------------

    /// Number of active mirroring shadow ferret clones (`0` or `4`).
    pub fn shadow_clones_live(&self) -> usize {
        if self.shadow_clones_active_local {
            SHADOW_CLONE_POOL_CAP
        } else {
            0
        }
    }

    /// Number of active stampeding rooster chickens (`0` or `7`).
    pub fn rooster_chickens_live(&self) -> usize {
        if self.rooster_active {
            ROOSTER_POOL_CAP
        } else {
            0
        }
    }

    /// Whether the Tinfoil Hat mini-UFO tractor beam is actively hovering.
    pub fn ufo_active(&self) -> bool {
        self.ufo_active_local
    }

    /// Number of currently rolling giant meatballs (`0..=6`).
    pub fn meatballs_live(&self) -> usize {
        self.meatballs.iter().filter(|m| m.active).count()
    }

    /// Number of currently live deployed stunt jump pads (`0..=4`).
    pub fn jump_pads_live(&self) -> usize {
        self.jump_pads.iter().filter(|p| p.active).count()
    }

    /// Number of props/NPCs currently held inside the Pocket-Void Pack (`0..=10`).
    pub fn pocket_void_held(&self) -> usize {
        self.pocket_void_targets.len()
    }

    /// Whether the Elastic-Noodle Rig slingshot anchor is currently taut and armed.
    pub fn elastic_anchored(&self) -> bool {
        self.elastic_anchored_local
    }

    // -----------------------------------------------------------------------
    // Reset & shutdown
    // -----------------------------------------------------------------------

    /// Immediately clear and hide all pooled Pack 3A gizmos (e.g. on fast-travel teleport).
    pub fn reset(&mut self) {
        self.flash_ring_timer_secs = 0.0;
        self.link_beam_timer_secs = 0.0;
        hide_mesh(&mut self.flash_ring);
        hide_mesh(&mut self.link_beam);

        self.shadow_clones_active_local = false;
        for c in &mut self.shadow_clones {
            hide_node(c);
        }

        self.tesla_arc_timer_secs = 0.0;
        for a in &mut self.tesla_arcs {
            hide_mesh(a);
        }
        for s in &mut self.tesla_sparks {
            hide_mesh(s);
        }

        self.rooster_active = false;
        self.rooster_elapsed_secs = 0.0;
        for r in &mut self.rooster_nodes {
            hide_mesh(r);
        }

        for c in &mut self.candies {
            c.active = false;
            c.remaining_secs = 0.0;
            hide_mesh(&mut c.mesh);
        }

        self.conga_active_local = false;
        self.conga_cars = [None; CONGA_POOL_CAP];
        for l in &mut self.conga_links {
            hide_mesh(l);
        }

        self.beehive_timer_secs = 0.0;
        self.beehive_target = None;
        hide_mesh(&mut self.honey_orb);
        for b in &mut self.bee_nodes {
            hide_node(b);
        }

        self.wifi_timer_secs = 0.0;
        for r in &mut self.wifi_rings {
            hide_mesh(r);
        }

        self.ufo_active_local = false;
        self.ufo_targets = [None; UFO_TARGET_CAP];
        hide_node(&mut self.ufo_node);
        hide_mesh(&mut self.ufo_beam_cone);

        hide_mesh(&mut self.phase_dome);
        hide_mesh(&mut self.phase_ring);

        self.pip_fire_accum_secs = 0.0;
        for s in &mut self.pip_seeds {
            s.active = false;
            s.remaining_secs = 0.0;
            hide_mesh(&mut s.mesh);
        }

        self.kazoo_timer_secs = 0.0;
        hide_mesh(&mut self.kazoo_bar);
        hide_mesh(&mut self.kazoo_tip);

        self.frog_timer_secs = 0.0;
        self.frog_target = None;
        self.frog_whipped = false;
        hide_mesh(&mut self.frog_bar);
        hide_mesh(&mut self.frog_tip);

        for m in &mut self.meatballs {
            m.active = false;
            m.remaining_secs = 0.0;
            hide_node(&mut m.node);
        }

        hide_mesh(&mut self.snooze_ring);

        for t in &mut self.hoa_tickets {
            t.active = false;
            t.remaining_secs = 0.0;
            hide_mesh(&mut t.mesh);
        }

        self.elastic_anchored_local = false;
        hide_mesh(&mut self.elastic_bar);
        hide_mesh(&mut self.elastic_anchor_orb);

        for p in &mut self.jump_pads {
            p.active = false;
            p.remaining_secs = 0.0;
            hide_node(&mut p.node);
        }

        self.pocket_void_active_local = false;
        self.pocket_void_targets.clear();
        hide_mesh(&mut self.void_sphere);
        hide_mesh(&mut self.void_ring);

        self.popcorn_accum_secs = 0.0;
        for p in &mut self.popcorn_puffs {
            p.active = false;
            p.remaining_secs = 0.0;
            hide_mesh(&mut p.mesh);
        }

        self.pulse_accum_secs = 0.0;
    }

    /// Free the pooled container node cleanly on `exit_tree`.
    pub fn shutdown(&mut self) {
        self.reset();
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }

    // -----------------------------------------------------------------------
    // Activation dispatcher (25 wearables + 2 early re-triggers)
    // -----------------------------------------------------------------------

    /// Execute any Pack 3A `AbilityEffectKind` (`50..75` plus early snap/belch), returning `true`
    /// when handled.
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
        _nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) -> bool {
        let fpos = ferret.pos();
        let fwd = flat_forward_or_default(ferret.forward());
        let chaos_mult = ferret.gear.chaos_score_mult();
        let accent = Color::from_rgb(act.accent_rgb[0], act.accent_rgb[1], act.accent_rgb[2]);

        match act.effect {
            // 50. Nano-Noodle Shrink Helmet
            AbilityEffectKind::SubAtomicShrink {
                burst_radius_m,
                burst_power_mps,
                ..
            } => {
                let center = fpos + Vector3::new(0.0, 0.35, 0.0);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center,
                    burst_radius_m,
                    burst_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    burst_radius_m * 0.85,
                    burst_power_mps * 0.85,
                    queue,
                );
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                self.trigger_flash_ring(center, burst_radius_m, RingColorSlot::Cyan, 0.42);
                ferret.spawn_burst(center, 16, accent, 5.8, 0.13);
                juice.spawn_impact_shockwave(
                    center,
                    VFX_COLOR_SLOT_CYAN,
                    burst_radius_m,
                    0.44,
                    false,
                );
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    22,
                    accent,
                    6.2,
                    0.14,
                    2.3,
                );
                juice.spawn_light_flash(center, accent, 4.2, 9.5, 0.28);
                audio.play(SfxKind::ShrinkZap, 0.16, -2.0);
                camera.add_shake(0.22);
                camera.add_fov_punch(5.5);
                true
            }

            // 51. Shadow-Dook Clone Headband
            AbilityEffectKind::MultiFuzzCloneJutsu {
                bump_radius_m,
                bump_power_mps,
                ..
            } => {
                self.shadow_clones_active_local = true;
                self.shadow_clone_bump_radius_m = bump_radius_m.max(0.8);
                self.shadow_clone_bump_power_mps = bump_power_mps.max(6.0);
                let offsets = compute_shadow_clone_offsets(
                    [fpos.x, fpos.y, fpos.z],
                    [fwd.x, fwd.y, fwd.z],
                    self.vfx_time_secs,
                );
                let yaw = fwd.x.atan2(fwd.z);
                for (i, pos_arr) in offsets.iter().enumerate() {
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(pos_arr[0], pos_arr[2]));
                    let pos = Vector3::new(pos_arr[0], gy + 0.25, pos_arr[2]);
                    if self.shadow_clones[i].is_instance_valid() {
                        self.shadow_clones[i].set_global_position(pos);
                        self.shadow_clones[i].set_rotation(Vector3::new(0.0, yaw, 0.0));
                        self.shadow_clones[i].set_visible(true);
                    }
                    ferret.spawn_burst(pos, 6, Color::from_rgb(0.45, 0.30, 0.85), 4.2, 0.14);
                    juice.spawn_speed_afterimage(pos, yaw, VFX_COLOR_SLOT_PURPLE, 0.34);
                    juice.emit_burst(
                        pos,
                        ParticleStyle::Smoke,
                        10,
                        Color::from_rgb(0.42, 0.28, 0.78),
                        4.6,
                        0.22,
                        1.1,
                    );
                }
                juice.spawn_light_flash(
                    fpos + Vector3::new(0.0, 0.6, 0.0),
                    Color::from_rgb(0.58, 0.32, 1.0),
                    4.4,
                    9.5,
                    0.28,
                );
                audio.play(SfxKind::WindWhoosh, 0.18, -2.5);
                audio.play(SfxKind::Dook, 0.12, -3.5);
                camera.add_shake(0.18);
                camera.add_fov_punch(6.5);
                true
            }

            // 52. Tesla Static-Fur Helmet
            AbilityEffectKind::MegaStaticDischarge {
                range_m,
                max_targets,
                jolt_power_mps,
                arc_duration_secs,
            } => {
                let origin = fpos + Vector3::new(0.0, 0.55, 0.0);
                let cap = max_targets.min(TESLA_ARC_POOL_CAP);
                props.collect_props_in_cone(
                    origin,
                    fwd,
                    range_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_props,
                );
                npcs.collect_npcs_in_cone(
                    origin,
                    fwd,
                    range_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_npcs,
                );

                // Interleave nearest NPCs and props up to `cap` for crackling chain lightning.
                let mut chain_pts = [Vector3::ZERO; TESLA_ARC_POOL_CAP];
                let mut chain_len = 0_usize;
                let mut p_idx = 0_usize;
                let mut n_idx = 0_usize;
                let mut prop_hits = 0_usize;
                self.scratch_npc_hits.clear();

                while chain_len < cap
                    && (n_idx < self.scratch_npcs.len() || p_idx < self.scratch_props.len())
                {
                    if n_idx < self.scratch_npcs.len() {
                        let id = self.scratch_npcs[n_idx];
                        n_idx += 1;
                        if let Some(pos) = npcs.npc_current_pos(id) {
                            let target_pt = pos + Vector3::new(0.0, 0.85, 0.0);
                            let out_dir = safe_dir_or(target_pt - origin, fwd);
                            let kick = Vector3::new(
                                out_dir.x * jolt_power_mps * 0.65,
                                jolt_power_mps * 0.72,
                                out_dir.z * jolt_power_mps * 0.65,
                            );
                            if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, kick, queue) {
                                self.scratch_npc_hits.push(hit);
                            }
                            chain_pts[chain_len] = target_pt;
                            chain_len += 1;
                            if chain_len >= cap {
                                break;
                            }
                        }
                    }
                    if p_idx < self.scratch_props.len() {
                        let rid = self.scratch_props[p_idx];
                        p_idx += 1;
                        if let Some(pos) = props.prop_pos_by_rid_id(rid) {
                            let out_dir = safe_dir_or(pos - origin, fwd);
                            let kick = Vector3::new(
                                out_dir.x * jolt_power_mps * 0.70,
                                jolt_power_mps * 0.68,
                                out_dir.z * jolt_power_mps * 0.70,
                            );
                            if props.slam_prop_by_rid_id(rid, kick, queue) {
                                prop_hits += 1;
                            }
                            chain_pts[chain_len] = pos;
                            chain_len += 1;
                        }
                    }
                }

                // Visual lightning arcs hopping origin -> pt[0] -> pt[1] -> ...
                self.tesla_arc_timer_secs = arc_duration_secs.max(0.32);
                let mut prev = origin;
                for (i, &next_pt) in chain_pts.iter().enumerate() {
                    if i < chain_len {
                        let next = next_pt;
                        update_beam_mesh(&mut self.tesla_arcs[i], prev, next, 0.11);
                        if self.tesla_sparks[i].is_instance_valid() {
                            self.tesla_sparks[i].set_global_position(next);
                            self.tesla_sparks[i].set_scale(Vector3::splat(0.42));
                            self.tesla_sparks[i].set_visible(true);
                        }
                        ferret.spawn_burst(next, 5, Color::from_rgb(0.38, 0.96, 1.0), 5.6, 0.11);
                        if i < 6 {
                            juice.spawn_lightning_arc(prev, next, 0.28);
                        }
                        juice.emit_burst(
                            next,
                            ParticleStyle::Spark,
                            14,
                            Color::from_rgb(0.32, 0.95, 1.0),
                            7.8,
                            0.14,
                            2.7,
                        );
                        prev = next;
                    } else if chain_len == 0 && i < 4 {
                        // Dramatic radial static crackling forks even in empty open space.
                        let ang = (i as f32) * (TAU * 0.25) + 0.35;
                        let (sa, ca) = ang.sin_cos();
                        let tip =
                            origin + Vector3::new(ca * 5.2, 0.6 + (i % 2) as f32 * 0.7, sa * 5.2);
                        update_beam_mesh(&mut self.tesla_arcs[i], origin, tip, 0.10);
                        if self.tesla_sparks[i].is_instance_valid() {
                            self.tesla_sparks[i].set_global_position(tip);
                            self.tesla_sparks[i].set_scale(Vector3::splat(0.32));
                            self.tesla_sparks[i].set_visible(true);
                        }
                        juice.spawn_lightning_arc(origin, tip, 0.26);
                    } else {
                        hide_mesh(&mut self.tesla_arcs[i]);
                        hide_mesh(&mut self.tesla_sparks[i]);
                    }
                }

                if prop_hits > 0 {
                    activities.on_prop_impact(prop_hits as u32);
                }
                award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
                self.trigger_flash_ring(origin, range_m * 0.55, RingColorSlot::Cyan, 0.44);
                ferret.spawn_burst(origin, 14, Color::from_rgb(0.35, 0.95, 1.0), 6.4, 0.13);
                juice.spawn_impact_shockwave(
                    origin,
                    VFX_COLOR_SLOT_CYAN,
                    range_m * 0.55,
                    0.44,
                    true,
                );
                juice.spawn_light_flash(origin, Color::from_rgb(0.28, 0.94, 1.0), 5.6, 13.0, 0.34);
                juice.emit_burst(
                    origin,
                    ParticleStyle::Spark,
                    24,
                    Color::from_rgb(0.36, 0.96, 1.0),
                    8.5,
                    0.14,
                    2.7,
                );
                juice.trigger_screen_flash(0.34, [0.35, 0.92, 1.0]);
                audio.play(SfxKind::ElectricZap, 0.0, -1.5);
                camera.add_shake(0.34);
                camera.add_fov_punch(5.5);
                true
            }

            // 53. Rooster-Alarm Crown
            AbilityEffectKind::CockADoodleStampede {
                duration_secs,
                bump_power_mps,
                ..
            } => {
                self.rooster_active = true;
                self.rooster_origin = fpos;
                self.rooster_dir = fwd;
                self.rooster_elapsed_secs = 0.0;
                self.rooster_duration_secs = duration_secs.max(1.0);
                self.rooster_bump_power_mps = bump_power_mps.max(8.0);
                let wedge = compute_rooster_wedge_positions(
                    [fpos.x, fpos.y, fpos.z],
                    [fwd.x, fwd.y, fwd.z],
                    0.0,
                );
                let yaw = fwd.x.atan2(fwd.z);
                for (i, pos_arr) in wedge.iter().enumerate() {
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(pos_arr[0], pos_arr[2]));
                    if self.rooster_nodes[i].is_instance_valid() {
                        self.rooster_nodes[i]
                            .set_global_position(Vector3::new(pos_arr[0], gy, pos_arr[2]));
                        self.rooster_nodes[i].set_rotation(Vector3::new(0.0, yaw, 0.0));
                        self.rooster_nodes[i].set_scale(Vector3::splat(1.18));
                        self.rooster_nodes[i].set_visible(true);
                    }
                }
                ferret.spawn_burst(
                    fpos + fwd * 1.4 + Vector3::new(0.0, 0.6, 0.0),
                    16,
                    Color::from_rgb(1.0, 0.94, 0.80),
                    6.0,
                    0.13,
                );
                juice.emit_directional(
                    fpos + fwd * 1.2 + Vector3::new(0.0, 0.5, 0.0),
                    fwd,
                    0.45,
                    ParticleStyle::Confetti,
                    20,
                    Color::from_rgb(1.0, 0.94, 0.80),
                    8.0,
                    0.14,
                    1.3,
                );
                juice.emit_burst(
                    fpos + fwd * 1.4,
                    ParticleStyle::Smoke,
                    12,
                    Color::from_rgb(0.92, 0.86, 0.72),
                    4.8,
                    0.22,
                    1.0,
                );
                juice.spawn_light_flash(
                    fpos + fwd * 1.5 + Vector3::new(0.0, 0.7, 0.0),
                    Color::from_rgb(1.0, 0.78, 0.24),
                    4.0,
                    9.0,
                    0.26,
                );
                audio.play(SfxKind::ChickenStampede, 0.0, -1.5);
                camera.add_shake(0.26);
                camera.add_fov_punch(4.5);
                true
            }

            // 54. Piñata Sombrero
            AbilityEffectKind::CandyScrambleBurst {
                attract_radius_m,
                scramble_duration_secs,
                ..
            } => {
                let offsets =
                    compute_candy_scatter_offsets([fpos.x, fpos.y, fpos.z], [fwd.x, fwd.y, fwd.z]);
                let burst_center = fpos + fwd * 1.1 + Vector3::new(0.0, 0.45, 0.0);
                for (i, dst) in offsets.iter().enumerate() {
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(dst[0], dst[2]));
                    let delta = Vector3::new(dst[0] - burst_center.x, 0.0, dst[2] - burst_center.z);
                    let launch_vel =
                        Vector3::new(delta.x * 1.65, 5.2 + ((i % 4) as f32) * 1.1, delta.z * 1.65);
                    let slot = &mut self.candies[i];
                    slot.active = true;
                    slot.pos = burst_center;
                    slot.vel = launch_vel;
                    slot.ground_y = gy + 0.16;
                    slot.remaining_secs = scramble_duration_secs.max(1.5);
                    if slot.mesh.is_instance_valid() {
                        slot.mesh.set_global_position(slot.pos);
                        slot.mesh.set_scale(Vector3::splat(0.24));
                        slot.mesh.set_visible(true);
                    }
                }
                let _scrambling = npcs.trigger_candy_scramble(
                    burst_center,
                    attract_radius_m,
                    scramble_duration_secs,
                );
                let p_hits = props.apply_radial_impulse_with_freeze(burst_center, 4.5, 11.0, queue);
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                self.trigger_flash_ring(burst_center, 5.5, RingColorSlot::Gold, 0.44);
                ferret.spawn_burst(
                    burst_center,
                    16,
                    Color::from_rgb(1.0, 0.35, 0.72),
                    6.2,
                    0.14,
                );
                ferret.spawn_burst(
                    burst_center,
                    12,
                    Color::from_rgb(1.0, 0.88, 0.22),
                    5.4,
                    0.13,
                );
                juice.emit_confetti(burst_center, 36, 8.8);
                juice.spawn_impact_shockwave(burst_center, VFX_COLOR_SLOT_DISCO, 6.0, 0.46, false);
                juice.spawn_light_flash(
                    burst_center,
                    Color::from_rgb(1.0, 0.52, 0.82),
                    5.0,
                    11.5,
                    0.34,
                );
                audio.play(SfxKind::PinataBurst, 0.0, -1.5);
                camera.add_shake(0.26);
                camera.add_fov_punch(5.0);
                true
            }

            // 55. Conductor's Conga Cap
            AbilityEffectKind::CongaExpressCoupling {
                max_coupled,
                couple_radius_m,
                whip_power_mps,
                ..
            } => {
                self.conga_cars = [None; CONGA_POOL_CAP];
                let cap = max_coupled.min(CONGA_POOL_CAP);
                let origin = fpos + Vector3::new(0.0, 0.45, 0.0);
                npcs.collect_npcs_in_cone(
                    origin,
                    fwd,
                    couple_radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_npcs,
                );
                props.collect_props_in_cone(
                    origin,
                    fwd,
                    couple_radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_props,
                );
                let mut slot = 0_usize;
                for &id in &self.scratch_npcs {
                    if slot >= cap {
                        break;
                    }
                    self.conga_cars[slot] = Some(TrackedTarget::Npc(id));
                    slot += 1;
                }
                for &rid in &self.scratch_props {
                    if slot >= cap {
                        break;
                    }
                    self.conga_cars[slot] = Some(TrackedTarget::Prop(rid));
                    slot += 1;
                }
                self.conga_active_local = true;
                self.conga_whip_power_mps = whip_power_mps.max(10.0);
                self.trigger_flash_ring(origin, couple_radius_m * 0.6, RingColorSlot::Gold, 0.42);
                ferret.spawn_burst(origin, 14, Color::from_rgb(1.0, 0.88, 0.40), 5.2, 0.14);
                juice.emit_burst(
                    origin,
                    ParticleStyle::Smoke,
                    14,
                    Color::from_rgb(0.96, 0.96, 0.98),
                    5.0,
                    0.22,
                    1.1,
                );
                juice.emit_burst(
                    origin,
                    ParticleStyle::Spark,
                    14,
                    Color::from_rgb(1.0, 0.86, 0.28),
                    6.4,
                    0.13,
                    2.2,
                );
                juice.spawn_light_flash(origin, Color::from_rgb(1.0, 0.84, 0.28), 4.0, 9.0, 0.26);
                audio.play(SfxKind::TrainWhistle, 0.0, -1.5);
                camera.add_shake(0.20);
                camera.add_fov_punch(3.5);
                true
            }

            // 56. Beehive Wig
            AbilityEffectKind::HoneyTagBeeChase {
                duration_secs,
                cast_range_m,
                swarm_radius_m,
                panic_power_mps,
            } => {
                let origin = fpos + Vector3::new(0.0, 0.55, 0.0);
                npcs.collect_npcs_in_cone(
                    origin,
                    fwd,
                    cast_range_m,
                    0.55,
                    1,
                    &mut self.scratch_npcs,
                );
                props.collect_props_in_cone(
                    origin,
                    fwd,
                    cast_range_m,
                    0.55,
                    1,
                    &mut self.scratch_props,
                );
                let chosen = pick_closer_target(
                    origin,
                    self.scratch_npcs.first().copied(),
                    self.scratch_props.first().copied(),
                    props,
                    npcs,
                );
                self.beehive_target = chosen;
                self.beehive_pos = chosen
                    .and_then(|t| target_world_pos(t, props, npcs))
                    .unwrap_or_else(|| {
                        let fallback = fpos + fwd * 6.5;
                        let gy = compute_gizmo_ground_y(fpos.y, map.height(fallback.x, fallback.z));
                        Vector3::new(fallback.x, gy + 0.65, fallback.z)
                    });
                self.beehive_timer_secs = duration_secs.max(1.0);
                self.beehive_swarm_radius_m = swarm_radius_m.max(2.0);
                self.beehive_panic_power_mps = panic_power_mps.max(8.0);
                if self.honey_orb.is_instance_valid() {
                    self.honey_orb.set_global_position(self.beehive_pos);
                    self.honey_orb.set_scale(Vector3::splat(0.44));
                    self.honey_orb.set_visible(true);
                }
                ferret.spawn_burst(
                    self.beehive_pos,
                    14,
                    Color::from_rgb(1.0, 0.78, 0.14),
                    5.2,
                    0.14,
                );
                juice.emit_burst(
                    self.beehive_pos,
                    ParticleStyle::Splash,
                    18,
                    Color::from_rgb(1.0, 0.76, 0.10),
                    6.2,
                    0.15,
                    1.8,
                );
                juice.spawn_light_flash(
                    self.beehive_pos,
                    Color::from_rgb(1.0, 0.80, 0.16),
                    3.8,
                    8.5,
                    0.28,
                );
                audio.play(SfxKind::BeeBuzz, 0.0, -1.5);
                camera.add_shake(0.18);
                true
            }

            // 57. Wi-Fi Router Crown
            AbilityEffectKind::BufferingDeadZone {
                duration_secs,
                radius_m,
            } => {
                let center = fpos + Vector3::new(0.0, 0.35, 0.0);
                let _spun = npcs.trigger_wifi_spin(center, radius_m, duration_secs);
                self.wifi_timer_secs = duration_secs.max(1.0);
                self.wifi_center = center;
                self.wifi_radius_m = radius_m.max(3.0);
                ferret.spawn_burst(center, 14, Color::from_rgb(1.0, 0.28, 0.32), 5.6, 0.13);
                ferret.spawn_burst(center, 10, Color::from_rgb(0.28, 0.92, 1.0), 5.0, 0.12);
                juice.spawn_impact_shockwave(
                    center,
                    VFX_COLOR_SLOT_CYAN,
                    radius_m * 0.65,
                    0.48,
                    false,
                );
                juice.emit_burst(
                    center,
                    ParticleStyle::Spark,
                    20,
                    Color::from_rgb(0.24, 0.94, 1.0),
                    7.2,
                    0.13,
                    2.4,
                );
                juice.spawn_light_flash(center, Color::from_rgb(0.28, 0.90, 1.0), 4.4, 10.5, 0.30);
                audio.play(SfxKind::ElectricZap, 0.24, -2.5);
                camera.add_shake(0.20);
                camera.add_fov_punch(4.0);
                true
            }

            // 58. Tinfoil Conspiracy Hat
            AbilityEffectKind::AbductionHotline {
                radius_m,
                max_targets,
                hover_height_m,
                drop_spin_power_mps,
                ..
            } => {
                let center = fpos + fwd * 2.2;
                let cap = max_targets.min(UFO_TARGET_CAP);
                self.ufo_targets = [None; UFO_TARGET_CAP];
                npcs.collect_npcs_in_cone(
                    center,
                    fwd,
                    radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_npcs,
                );
                props.collect_props_in_cone(
                    center,
                    fwd,
                    radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_props,
                );
                let mut idx = 0_usize;
                for &id in &self.scratch_npcs {
                    if idx >= cap {
                        break;
                    }
                    self.ufo_targets[idx] = Some(TrackedTarget::Npc(id));
                    idx += 1;
                }
                for &rid in &self.scratch_props {
                    if idx >= cap {
                        break;
                    }
                    self.ufo_targets[idx] = Some(TrackedTarget::Prop(rid));
                    idx += 1;
                }
                self.ufo_active_local = true;
                self.ufo_hover_height_m = hover_height_m.max(3.5);
                self.ufo_drop_spin_power_mps = drop_spin_power_mps.max(10.0);
                let ufo_pos = center + Vector3::new(0.0, self.ufo_hover_height_m, 0.0);
                if self.ufo_node.is_instance_valid() {
                    self.ufo_node.set_global_position(ufo_pos);
                    self.ufo_node.set_visible(true);
                }
                ferret.spawn_burst(ufo_pos, 14, Color::from_rgb(0.32, 1.0, 0.62), 5.6, 0.15);
                juice.emit_directional(
                    center + Vector3::new(0.0, 0.4, 0.0),
                    Vector3::UP,
                    0.42,
                    ParticleStyle::FloatingGlow,
                    22,
                    Color::from_rgb(0.26, 1.0, 0.48),
                    7.4,
                    0.16,
                    2.4,
                );
                juice.spawn_light_flash(ufo_pos, Color::from_rgb(0.24, 1.0, 0.44), 5.4, 13.0, 0.38);
                audio.play(SfxKind::UfoBeam, 0.0, -1.5);
                camera.add_shake(0.24);
                camera.add_fov_punch(4.5);
                true
            }

            // 59. Traffic Warden's Cap
            AbilityEffectKind::AllWayGridlock {
                radius_m,
                brake_shock_power_mps,
            } => {
                let center = fpos + Vector3::new(0.0, 0.45, 0.0);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center,
                    radius_m,
                    brake_shock_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    radius_m,
                    brake_shock_power_mps * 0.90,
                    queue,
                );
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                self.trigger_flash_ring(center, radius_m * 0.72, RingColorSlot::Red, 0.46);
                ferret.spawn_burst(center, 16, Color::from_rgb(1.0, 0.22, 0.18), 6.5, 0.15);
                ferret.spawn_burst(center, 12, Color::from_rgb(1.0, 0.86, 0.18), 5.4, 0.13);
                juice.spawn_impact_shockwave(
                    center,
                    VFX_COLOR_SLOT_RED,
                    radius_m * 0.72,
                    0.48,
                    true,
                );
                juice.emit_burst(
                    center,
                    ParticleStyle::Spark,
                    24,
                    Color::from_rgb(1.0, 0.24, 0.18),
                    8.5,
                    0.15,
                    2.5,
                );
                juice.emit_burst(
                    center,
                    ParticleStyle::Smoke,
                    10,
                    Color::from_rgb(0.88, 0.84, 0.76),
                    5.0,
                    0.22,
                    1.0,
                );
                juice.spawn_light_flash(center, Color::from_rgb(1.0, 0.22, 0.16), 5.2, 12.0, 0.32);
                audio.play(SfxKind::TrainWhistle, 0.22, -1.5);
                camera.add_shake(0.36);
                camera.add_fov_punch(5.5);
                true
            }

            // 60. Quantum Swap-Shades
            AbilityEffectKind::MomentumTransferSwap {
                range_m,
                half_angle_cos,
                burst_radius_m,
                burst_power_mps,
            } => {
                let origin = fpos + Vector3::new(0.0, 0.50, 0.0);
                npcs.collect_npcs_in_cone(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    1,
                    &mut self.scratch_npcs,
                );
                props.collect_props_in_cone(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    1,
                    &mut self.scratch_props,
                );
                let chosen = pick_closer_target(
                    origin,
                    self.scratch_npcs.first().copied(),
                    self.scratch_props.first().copied(),
                    props,
                    npcs,
                );
                let ferret_vel = ferret.live_velocity();
                let swapped = match chosen {
                    Some(TrackedTarget::Npc(id)) => {
                        npcs.swap_npc_pose_and_vel(id, fpos, ferret_vel)
                    }
                    Some(TrackedTarget::Prop(rid)) => props.swap_prop_pose_and_vel(
                        rid,
                        fpos + Vector3::new(0.0, SWAP_PROP_FLOOR_LIFT_M, 0.0),
                        ferret_vel,
                    ),
                    None => None,
                };
                if let Some((target_old_pos, target_old_vel)) = swapped {
                    let fpos_arr = [fpos.x, fpos.y, fpos.z];
                    let tpos_arr = [target_old_pos.x, target_old_pos.y, target_old_pos.z];
                    let fwd_arr = [fwd.x, fwd.y, fwd.z];
                    let dest_xz = compute_safe_swap_ferret_dest_xz(fpos_arr, tpos_arr, fwd_arr);
                    let gy = compute_gizmo_ground_y(
                        target_old_pos.y,
                        map.height(dest_xz[0], dest_xz[1]),
                    );
                    let dest = arr_to_vec3(compute_safe_swap_ferret_dest(
                        fpos_arr, tpos_arr, fwd_arr, gy,
                    ));
                    let safe_vel = if target_old_vel.is_finite() {
                        arr_to_vec3(clamp_vec3_len(
                            [target_old_vel.x, target_old_vel.y, target_old_vel.z],
                            ABILITY_MAX_FERRET_SPEED_MPS,
                        ))
                    } else {
                        Vector3::ZERO
                    };
                    relocate_ferret_preserving_abilities(ferret, dest, safe_vel);
                    update_beam_mesh(
                        &mut self.link_beam,
                        fpos + Vector3::new(0.0, 0.5, 0.0),
                        dest + Vector3::new(0.0, 0.5, 0.0),
                        0.16,
                    );
                    self.link_beam_timer_secs = SWAP_BEAM_SECS;
                    let p_hits = props.apply_radial_impulse_with_freeze(
                        dest,
                        burst_radius_m,
                        burst_power_mps,
                        queue,
                    );
                    let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                        dest,
                        burst_radius_m * 0.85,
                        burst_power_mps * 0.85,
                        queue,
                    );
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                    self.trigger_flash_ring(dest, burst_radius_m, RingColorSlot::Cyan, 0.40);
                    ferret.spawn_burst(fpos + Vector3::new(0.0, 0.5, 0.0), 12, accent, 5.8, 0.14);
                    ferret.spawn_burst(dest + Vector3::new(0.0, 0.5, 0.0), 14, accent, 6.4, 0.15);
                    juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.32);
                    juice.spawn_lightning_arc(
                        fpos + Vector3::new(0.0, 0.5, 0.0),
                        dest + Vector3::new(0.0, 0.5, 0.0),
                        0.28,
                    );
                    juice.spawn_impact_shockwave(
                        dest,
                        VFX_COLOR_SLOT_CYAN,
                        burst_radius_m,
                        0.42,
                        false,
                    );
                    juice.emit_burst(
                        dest + Vector3::new(0.0, 0.5, 0.0),
                        ParticleStyle::FloatingGlow,
                        20,
                        accent,
                        6.8,
                        0.15,
                        2.4,
                    );
                    juice.spawn_light_flash(
                        dest + Vector3::new(0.0, 0.6, 0.0),
                        accent,
                        4.8,
                        11.0,
                        0.28,
                    );
                    camera.add_fov_punch(6.5);
                } else {
                    self.trigger_flash_ring(origin, 3.8, RingColorSlot::Cyan, 0.34);
                    ferret.spawn_burst(origin + fwd * 1.2, 12, accent, 5.2, 0.13);
                    juice.emit_burst(
                        origin + fwd * 1.2,
                        ParticleStyle::FloatingGlow,
                        12,
                        accent,
                        5.2,
                        0.13,
                        2.1,
                    );
                    juice.spawn_light_flash(origin, accent, 3.2, 7.0, 0.20);
                }
                audio.play(SfxKind::PortalWhoosh, 0.14, -1.5);
                camera.add_shake(0.28);
                true
            }

            // 61. Phase-Shift Cyber-Visor
            AbilityEffectKind::QuantumPhaseWalk {
                pop_radius_m,
                pop_power_mps,
                ..
            } => {
                self.phase_pop_radius_m = pop_radius_m.max(3.0);
                self.phase_pop_power_mps = pop_power_mps.max(10.0);
                let center = fpos + Vector3::new(0.0, 0.5, 0.0);
                self.trigger_flash_ring(center, 4.2, RingColorSlot::Cyan, 0.36);
                ferret.spawn_burst(center, 16, Color::from_rgb(0.32, 0.96, 1.0), 5.6, 0.14);
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.30);
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    20,
                    Color::from_rgb(0.28, 0.96, 1.0),
                    6.2,
                    0.14,
                    2.4,
                );
                juice.spawn_light_flash(center, Color::from_rgb(0.28, 0.96, 1.0), 4.2, 9.0, 0.28);
                audio.play(SfxKind::PortalWhoosh, 0.24, -2.5);
                camera.add_shake(0.18);
                camera.add_fov_punch(5.5);
                true
            }

            // 62. Watermelon Smile
            AbilityEffectKind::RapidFirePipGatling {
                duration_secs,
                total_seeds,
                seed_speed_mps,
                seed_range_m,
                seed_impulse_mps,
            } => {
                self.pip_fire_accum_secs = 0.0;
                self.pip_interval_secs =
                    (duration_secs / total_seeds.max(1) as f32).clamp(0.055, 0.22);
                self.pip_speed_mps = seed_speed_mps.max(14.0);
                self.pip_range_m = seed_range_m.max(6.0);
                self.pip_impulse_mps = seed_impulse_mps.max(6.0);
                self.fire_watermelon_pip(
                    ferret, props, npcs, queue, chaos, activities, audio, chaos_mult, juice,
                );
                juice.spawn_light_flash(
                    fpos + fwd * 0.6 + Vector3::new(0.0, 0.48, 0.0),
                    Color::from_rgb(0.98, 0.26, 0.36),
                    3.0,
                    6.5,
                    0.16,
                );
                camera.add_shake(0.16);
                camera.add_fov_punch(3.0);
                true
            }

            // 63. Party Kazoo Mask
            AbilityEffectKind::TelescopingKazooPoke {
                duration_secs,
                range_m,
                radius_m,
                poke_power_mps,
            } => {
                self.kazoo_duration_secs = duration_secs.max(0.20);
                self.kazoo_timer_secs = self.kazoo_duration_secs;
                self.kazoo_range_m = range_m.max(2.0);
                let origin = fpos + Vector3::new(0.0, 0.48, 0.0);
                let p_hits = props.apply_beam_impulse_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    radius_m,
                    poke_power_mps,
                    queue,
                );
                let n_hits = npcs.apply_beam_ragdoll_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    radius_m * 1.15,
                    poke_power_mps * 0.92,
                    queue,
                );
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                ferret.spawn_burst(
                    origin + fwd * 1.6,
                    14,
                    Color::from_rgb(1.0, 0.86, 0.20),
                    5.8,
                    0.13,
                );
                juice.emit_confetti(origin + fwd * 1.8, 24, 8.2);
                juice.emit_directional(
                    origin + fwd * 0.8,
                    fwd,
                    0.30,
                    ParticleStyle::Spark,
                    14,
                    Color::from_rgb(1.0, 0.86, 0.20),
                    11.0,
                    0.13,
                    2.2,
                );
                juice.spawn_light_flash(
                    origin + fwd * 1.8,
                    Color::from_rgb(1.0, 0.86, 0.22),
                    4.0,
                    8.5,
                    0.24,
                );
                audio.play(SfxKind::ClownHonk, 0.18, -1.5);
                camera.add_shake(0.24);
                camera.add_fov_punch(4.5);
                true
            }

            // 64. Frog-Tongue Snout
            AbilityEffectKind::StickyFrogTongueLash {
                duration_secs,
                range_m,
                whip_power_mps,
                ..
            } => {
                let origin = fpos + Vector3::new(0.0, 0.48, 0.0);
                npcs.collect_npcs_in_cone(origin, fwd, range_m, 0.65, 1, &mut self.scratch_npcs);
                props.collect_props_in_cone(origin, fwd, range_m, 0.65, 1, &mut self.scratch_props);
                let chosen = pick_closer_target(
                    origin,
                    self.scratch_npcs.first().copied(),
                    self.scratch_props.first().copied(),
                    props,
                    npcs,
                );
                self.frog_target = chosen;
                self.frog_duration_secs = if chosen.is_some() {
                    duration_secs.max(0.50)
                } else {
                    0.36
                };
                self.frog_timer_secs = self.frog_duration_secs;
                self.frog_fallback_pos = origin + fwd * (range_m * 0.55);
                self.frog_whip_power_mps = whip_power_mps.max(10.0);
                self.frog_whipped = false;
                let tip_pos = chosen
                    .and_then(|t| target_world_pos(t, props, npcs))
                    .unwrap_or(self.frog_fallback_pos);
                update_beam_mesh(&mut self.frog_bar, origin, tip_pos, 0.10);
                if self.frog_tip.is_instance_valid() {
                    self.frog_tip.set_global_position(tip_pos);
                    self.frog_tip.set_scale(Vector3::splat(0.28));
                    self.frog_tip.set_visible(true);
                }
                ferret.spawn_burst(tip_pos, 10, Color::from_rgb(1.0, 0.42, 0.68), 4.8, 0.13);
                juice.emit_burst(
                    tip_pos,
                    ParticleStyle::Splash,
                    14,
                    Color::from_rgb(1.0, 0.42, 0.70),
                    6.0,
                    0.13,
                    1.8,
                );
                juice.spawn_light_flash(tip_pos, Color::from_rgb(1.0, 0.44, 0.72), 3.2, 7.0, 0.22);
                audio.play(SfxKind::PlungerPop, 0.16, -1.5);
                camera.add_shake(0.20);
                true
            }

            // 65. Giant Spaghetti Mustache
            AbilityEffectKind::MamaMiaMeatballRoll {
                meatball_count,
                radius_m,
                lifetime_secs,
                knockback_power_mps,
                ..
            } => {
                let vels = compute_meatball_spawn_velocities([fwd.x, fwd.y, fwd.z]);
                let count = meatball_count.min(ABILITY_MEATBALL_COUNT);
                let right = Vector3::new(-fwd.z, 0.0, fwd.x);
                for (i, vel_arr) in vels.iter().enumerate().take(count) {
                    let slot_idx = self.pick_meatball_slot();
                    self.next_spawn_order = self.next_spawn_order.wrapping_add(1);
                    let lat = ((i as f32) - 1.0) * 0.95;
                    let spawn_pos = fpos + fwd * 1.45 + right * lat + Vector3::new(0.0, 0.85, 0.0);
                    let slot = &mut self.meatballs[slot_idx];
                    slot.active = true;
                    slot.pos = spawn_pos;
                    slot.vel = arr_to_vec3(*vel_arr);
                    slot.radius_m = radius_m.clamp(0.35, 1.2);
                    slot.remaining_secs = lifetime_secs.max(1.5);
                    slot.hit_cd_secs = 0.0;
                    slot.knockback_power_mps = knockback_power_mps.max(8.0);
                    slot.roll_rad = 0.0;
                    slot.spawn_order = self.next_spawn_order;
                    if slot.node.is_instance_valid() {
                        slot.node.set_global_position(spawn_pos);
                        slot.node.set_visible(true);
                    }
                }
                ferret.spawn_burst(
                    fpos + fwd * 1.4 + Vector3::new(0.0, 0.7, 0.0),
                    14,
                    Color::from_rgb(0.84, 0.24, 0.14),
                    5.6,
                    0.15,
                );
                juice.emit_directional(
                    fpos + fwd * 1.3 + Vector3::new(0.0, 0.65, 0.0),
                    fwd,
                    0.42,
                    ParticleStyle::Splash,
                    20,
                    Color::from_rgb(0.88, 0.18, 0.10),
                    8.5,
                    0.15,
                    1.6,
                );
                juice.spawn_light_flash(
                    fpos + fwd * 1.4 + Vector3::new(0.0, 0.7, 0.0),
                    Color::from_rgb(0.95, 0.32, 0.14),
                    3.6,
                    8.0,
                    0.24,
                );
                audio.play(SfxKind::WoodCrash, -0.14, -1.5);
                camera.add_shake(0.28);
                camera.add_fov_punch(4.5);
                true
            }

            // 66. Bedsheet Ghost Mask
            AbilityEffectKind::BudgetPoltergeist {
                duration_secs,
                radius_m,
                ..
            } => {
                let origin = fpos + Vector3::new(0.0, 0.5, 0.0);
                npcs.collect_npcs_in_cone(
                    origin,
                    fwd,
                    radius_m * 1.35,
                    FULL_SPHERE_COS,
                    1,
                    &mut self.scratch_npcs,
                );
                let chase_target = self
                    .scratch_npcs
                    .first()
                    .copied()
                    .and_then(|id| npcs.npc_current_pos(id))
                    .unwrap_or_else(|| fpos + fwd * 8.0);
                let haunted =
                    props.trigger_poltergeist_chase(origin, radius_m, chase_target, duration_secs);
                if haunted > 0 {
                    activities.on_prop_impact(haunted as u32);
                }
                let _startled = npcs.startle_in_radius(origin, radius_m);
                self.trigger_flash_ring(origin, radius_m * 0.70, RingColorSlot::Cyan, 0.50);
                ferret.spawn_burst(origin, 16, Color::from_rgb(0.75, 0.96, 1.0), 5.2, 0.16);
                juice.spawn_impact_shockwave(
                    origin,
                    VFX_COLOR_SLOT_CYAN,
                    radius_m * 0.72,
                    0.50,
                    false,
                );
                juice.emit_burst(
                    origin,
                    ParticleStyle::FloatingGlow,
                    24,
                    Color::from_rgb(0.76, 0.98, 1.0),
                    5.8,
                    0.16,
                    2.3,
                );
                juice.emit_burst(
                    origin,
                    ParticleStyle::Smoke,
                    12,
                    Color::from_rgb(0.84, 0.94, 1.0),
                    4.2,
                    0.24,
                    1.2,
                );
                juice.spawn_light_flash(origin, Color::from_rgb(0.72, 0.96, 1.0), 4.6, 11.0, 0.34);
                audio.play(SfxKind::MagicChime, -0.18, -1.5);
                camera.add_shake(0.22);
                camera.add_fov_punch(4.5);
                true
            }

            // 67. Snooze-Button Sleep Mask
            AbilityEffectKind::FiveMoreMinutesAlarm {
                nap_duration_secs,
                radius_m,
                alarm_launch_y_mps,
            } => {
                let center = fpos + Vector3::new(0.0, 0.4, 0.0);
                let _nappers = npcs.trigger_snooze_nap(center, radius_m, nap_duration_secs);
                self.snooze_launch_y_mps = alarm_launch_y_mps.max(8.0);
                self.trigger_flash_ring(center, radius_m * 0.65, RingColorSlot::Purple, 0.48);
                ferret.spawn_burst(center, 12, Color::from_rgb(0.66, 0.52, 1.0), 4.2, 0.14);
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    18,
                    Color::from_rgb(0.68, 0.50, 1.0),
                    4.4,
                    0.15,
                    2.2,
                );
                juice.spawn_light_flash(center, Color::from_rgb(0.66, 0.48, 1.0), 3.8, 9.0, 0.30);
                audio.play(SfxKind::MagicChime, -0.32, -2.5);
                camera.add_shake(0.14);
                true
            }

            // 68. Influencer Ring-Light Shades
            AbilityEffectKind::ViralFreezeFrame {
                duration_secs,
                range_m,
                ..
            } => {
                let flash_center = fpos + fwd * (range_m * 0.35) + Vector3::new(0.0, 0.6, 0.0);
                let _frozen =
                    npcs.trigger_selfie_freeze(flash_center, range_m * 0.85, duration_secs);
                self.trigger_flash_ring(flash_center, range_m * 0.72, RingColorSlot::Warm, 0.36);
                ferret.spawn_burst(
                    flash_center,
                    18,
                    Color::from_rgb(1.0, 0.98, 0.88),
                    6.2,
                    0.15,
                );
                juice.spawn_impact_shockwave(
                    flash_center,
                    VFX_COLOR_SLOT_GOLD,
                    range_m * 0.72,
                    0.40,
                    false,
                );
                juice.emit_burst(
                    flash_center,
                    ParticleStyle::Spark,
                    26,
                    Color::from_rgb(1.0, 0.98, 0.88),
                    8.2,
                    0.15,
                    3.0,
                );
                juice.spawn_light_flash(
                    flash_center,
                    Color::from_rgb(1.0, 0.98, 0.90),
                    8.5,
                    16.0,
                    0.30,
                );
                juice.trigger_screen_flash(0.45, [1.0, 0.98, 0.90]);
                audio.play(SfxKind::ScannerBeep, 0.24, -1.5);
                camera.add_shake(0.22);
                camera.add_fov_punch(5.0);
                true
            }

            // 69. HOA Reading Glasses
            AbilityEffectKind::ViolationCitationVolley {
                ticket_count,
                ticket_speed_mps,
                weight_impulse_mps,
                ..
            } => {
                let origin = fpos + Vector3::new(0.0, 0.60, 0.0);
                let right = Vector3::new(-fwd.z, 0.0, fwd.x);
                let count = ticket_count.min(HOA_TICKET_POOL_CAP);
                for i in 0..count {
                    let frac = if count <= 1 {
                        0.0
                    } else {
                        (i as f32) / ((count - 1) as f32) - 0.5
                    };
                    let angle = frac * 0.58;
                    let (sa, ca) = angle.sin_cos();
                    let dir =
                        Vector3::new(fwd.x * ca + right.x * sa, 0.12, fwd.z * ca + right.z * sa)
                            .normalized();
                    let slot = &mut self.hoa_tickets[i];
                    slot.active = true;
                    slot.detonated = false;
                    slot.pos = origin + dir * 0.75;
                    slot.vel = dir * ticket_speed_mps.max(14.0);
                    slot.remaining_secs = HOA_TICKET_LIFETIME_SECS;
                    slot.weight_impulse_mps = weight_impulse_mps.max(8.0);
                    if slot.mesh.is_instance_valid() {
                        slot.mesh.set_global_position(slot.pos);
                        slot.mesh.set_scale(Vector3::new(0.36, 0.05, 0.48));
                        slot.mesh.set_visible(true);
                    }
                }
                ferret.spawn_burst(
                    origin + fwd * 0.9,
                    14,
                    Color::from_rgb(1.0, 0.48, 0.12),
                    5.6,
                    0.13,
                );
                juice.emit_directional(
                    origin + fwd * 0.9,
                    fwd,
                    0.45,
                    ParticleStyle::Confetti,
                    18,
                    Color::from_rgb(1.0, 0.48, 0.12),
                    8.5,
                    0.13,
                    1.5,
                );
                juice.spawn_light_flash(
                    origin + fwd * 1.0,
                    Color::from_rgb(1.0, 0.48, 0.12),
                    3.4,
                    7.5,
                    0.20,
                );
                audio.play(SfxKind::ReceiptWhip, 0.10, -1.5);
                camera.add_shake(0.22);
                camera.add_fov_punch(3.5);
                true
            }

            // 70. Recall-Loop Thruster
            AbilityEffectKind::GhostTrailRewind {
                decoy_blast_radius_m,
                decoy_blast_power_mps,
                ..
            } => {
                let old_pos = fpos;
                let recall_pos = ferret.recall_position_3_5s_ago();
                let gy =
                    compute_gizmo_ground_y(recall_pos.y, map.height(recall_pos.x, recall_pos.z));
                let dest = Vector3::new(recall_pos.x, recall_pos.y.max(gy + 0.18), recall_pos.z);

                let blast_center = old_pos + Vector3::new(0.0, 0.5, 0.0);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    blast_center,
                    decoy_blast_radius_m,
                    decoy_blast_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    blast_center,
                    decoy_blast_radius_m,
                    decoy_blast_power_mps * 0.90,
                    queue,
                );
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);

                relocate_ferret_preserving_abilities(ferret, dest, Vector3::new(0.0, 2.5, 0.0));
                update_beam_mesh(
                    &mut self.link_beam,
                    blast_center,
                    dest + Vector3::new(0.0, 0.5, 0.0),
                    0.18,
                );
                self.link_beam_timer_secs = RECALL_BEAM_SECS;
                self.trigger_flash_ring(
                    blast_center,
                    decoy_blast_radius_m,
                    RingColorSlot::Gold,
                    0.46,
                );
                ferret.spawn_burst(
                    blast_center,
                    18,
                    Color::from_rgb(0.32, 0.96, 1.0),
                    7.2,
                    0.16,
                );
                ferret.spawn_burst(dest + Vector3::new(0.0, 0.5, 0.0), 14, accent, 5.8, 0.14);
                juice.spawn_speed_afterimage(old_pos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.40);
                juice.spawn_speed_afterimage(
                    old_pos.lerp(dest, 0.5),
                    ferret.yaw,
                    VFX_COLOR_SLOT_GOLD,
                    0.30,
                );
                juice.spawn_impact_shockwave(
                    blast_center,
                    VFX_COLOR_SLOT_GOLD,
                    decoy_blast_radius_m,
                    0.50,
                    true,
                );
                juice.emit_burst(
                    blast_center,
                    ParticleStyle::Spark,
                    26,
                    Color::from_rgb(0.32, 0.96, 1.0),
                    9.2,
                    0.16,
                    2.6,
                );
                juice.emit_burst(
                    dest + Vector3::new(0.0, 0.5, 0.0),
                    ParticleStyle::FloatingGlow,
                    22,
                    accent,
                    6.8,
                    0.15,
                    2.4,
                );
                juice.spawn_light_flash(
                    dest + Vector3::new(0.0, 0.6, 0.0),
                    Color::from_rgb(0.32, 0.96, 1.0),
                    5.6,
                    13.0,
                    0.34,
                );
                juice.trigger_time_ripple();
                juice.trigger_screen_flash(0.38, [0.35, 0.92, 1.0]);
                audio.play(SfxKind::TimeResumeBoom, 0.10, -1.0);
                camera.add_shake(0.36);
                camera.add_fov_punch(8.5);
                true
            }

            // 71A. Elastic-Noodle Harness (anchor & stretch)
            AbilityEffectKind::SlingshotNoodleSnap {
                snap_power_mps,
                anchor_pos_m,
                ..
            } => {
                let anchor = arr_to_vec3(anchor_pos_m) + Vector3::new(0.0, 0.45, 0.0);
                self.elastic_anchored_local = true;
                self.elastic_snap_power_mps = snap_power_mps.max(12.0);
                if self.elastic_anchor_orb.is_instance_valid() {
                    self.elastic_anchor_orb.set_global_position(anchor);
                    self.elastic_anchor_orb.set_scale(Vector3::splat(0.42));
                    self.elastic_anchor_orb.set_visible(true);
                }
                ferret.spawn_burst(anchor, 12, Color::from_rgb(1.0, 0.48, 0.82), 4.8, 0.13);
                juice.emit_burst(
                    anchor,
                    ParticleStyle::FloatingGlow,
                    14,
                    Color::from_rgb(1.0, 0.48, 0.82),
                    5.0,
                    0.14,
                    2.2,
                );
                juice.spawn_light_flash(anchor, Color::from_rgb(1.0, 0.48, 0.82), 3.4, 7.5, 0.24);
                audio.play(SfxKind::PlungerPop, -0.06, -2.0);
                camera.add_shake(0.16);
                true
            }

            // 71B. Elastic-Noodle Harness (early manual [V] slingshot snap!)
            AbilityEffectKind::ElasticNoodleSnapEarly {
                snap_power_mps,
                anchor_pos_m,
            } => {
                self.execute_elastic_snap(
                    anchor_pos_m,
                    snap_power_mps,
                    ferret,
                    props,
                    npcs,
                    queue,
                    chaos,
                    activities,
                    audio,
                    camera,
                    chaos_mult,
                    juice,
                );
                true
            }

            // 72. Portable Jump-Pad Dispenser
            AbilityEffectKind::DeployableStuntPad {
                pad_radius_m,
                launch_y_mps,
                launch_fwd_mps,
                max_live,
                lifetime_secs,
                ..
            } => {
                let (pos_arr, yaw) =
                    compute_jump_pad_transform([fpos.x, fpos.y, fpos.z], [fwd.x, fwd.y, fwd.z]);
                let gy = compute_gizmo_ground_y(fpos.y, map.height(pos_arr[0], pos_arr[2]));
                let pad_pos = Vector3::new(pos_arr[0], gy + 0.04, pos_arr[2]);
                let slot_idx = self.pick_jump_pad_slot(max_live.clamp(1, JUMP_PAD_POOL_CAP));
                self.next_spawn_order = self.next_spawn_order.wrapping_add(1);
                let slot = &mut self.jump_pads[slot_idx];
                slot.active = true;
                slot.pos = pad_pos;
                slot.fwd = fwd;
                slot.radius_m = pad_radius_m.clamp(0.8, 3.5);
                slot.launch_y_mps = launch_y_mps.max(10.0);
                slot.launch_fwd_mps = launch_fwd_mps.max(0.0);
                slot.remaining_secs = lifetime_secs.max(4.0);
                slot.ferret_cd_secs = JUMP_PAD_ARM_COOLDOWN_SECS;
                slot.world_cd_secs = 0.0;
                slot.pulse_secs = JUMP_PAD_PULSE_SECS;
                slot.spawn_order = self.next_spawn_order;
                if slot.node.is_instance_valid() {
                    slot.node.set_global_position(pad_pos);
                    slot.node.set_rotation(Vector3::new(0.0, yaw, 0.0));
                    slot.node.set_scale(Vector3::ONE);
                    slot.node.set_visible(true);
                }
                self.trigger_flash_ring(
                    pad_pos + Vector3::new(0.0, 0.15, 0.0),
                    2.8,
                    RingColorSlot::Cyan,
                    0.34,
                );
                ferret.spawn_burst(pad_pos + Vector3::new(0.0, 0.3, 0.0), 12, accent, 4.8, 0.13);
                juice.spawn_impact_shockwave(
                    pad_pos + Vector3::new(0.0, 0.15, 0.0),
                    VFX_COLOR_SLOT_CYAN,
                    3.2,
                    0.36,
                    false,
                );
                juice.emit_burst(
                    pad_pos + Vector3::new(0.0, 0.3, 0.0),
                    ParticleStyle::FloatingGlow,
                    16,
                    accent,
                    5.4,
                    0.14,
                    2.2,
                );
                juice.spawn_light_flash(
                    pad_pos + Vector3::new(0.0, 0.4, 0.0),
                    accent,
                    3.6,
                    8.0,
                    0.24,
                );
                audio.play(SfxKind::BoingSpring, 0.12, -2.0);
                camera.add_shake(0.18);
                true
            }

            // 73A. Pocket-Void Backpack (inhale window)
            AbilityEffectKind::VoidInhaleAndBelch {
                inhale_radius_m,
                max_stored,
                belch_speed_mps,
                ..
            } => {
                self.pocket_void_targets.clear();
                self.pocket_void_active_local = true;
                self.pocket_void_inhale_radius_m = inhale_radius_m.max(3.5);
                self.pocket_void_max_stored = max_stored.clamp(1, ABILITY_POCKET_VOID_MAX_STORED);
                self.pocket_void_belch_speed_mps = belch_speed_mps.max(12.0);
                let center = fpos + fwd * 1.4 + Vector3::new(0.0, 0.75, 0.0);
                self.inhale_into_pocket_void(center, fwd, props, npcs);
                self.trigger_flash_ring(center, 4.5, RingColorSlot::Purple, 0.38);
                ferret.spawn_burst(center, 14, Color::from_rgb(0.62, 0.24, 1.0), 5.4, 0.15);
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    22,
                    Color::from_rgb(0.68, 0.24, 1.0),
                    5.6,
                    0.16,
                    2.4,
                );
                juice.spawn_light_flash(center, Color::from_rgb(0.66, 0.22, 1.0), 4.6, 10.5, 0.32);
                audio.play(SfxKind::MagnetHum, -0.10, -2.0);
                camera.add_shake(0.20);
                true
            }

            // 73B. Pocket-Void Backpack (early manual [V] supernova belch!)
            AbilityEffectKind::PocketVoidBelchEarly {
                belch_speed_mps, ..
            } => {
                self.execute_pocket_void_belch(
                    belch_speed_mps,
                    ferret,
                    props,
                    npcs,
                    queue,
                    chaos,
                    activities,
                    audio,
                    camera,
                    chaos_mult,
                    juice,
                );
                true
            }

            // 74. Popcorn Kettle Backpack
            AbilityEffectKind::ButteredPopcornBarrage {
                duration_secs,
                kernel_count,
                pop_radius_m,
                pop_power_mps,
            } => {
                self.popcorn_accum_secs = 0.0;
                self.popcorn_interval_secs =
                    (duration_secs / kernel_count.max(1) as f32).clamp(0.09, 0.24);
                self.popcorn_pop_radius_m = pop_radius_m.max(1.8);
                self.popcorn_pop_power_mps = pop_power_mps.max(8.0);
                self.spawn_popcorn_puff(ferret, audio);
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 0.65, 0.0),
                    ParticleStyle::Smoke,
                    12,
                    Color::from_rgb(1.0, 0.96, 0.80),
                    4.8,
                    0.20,
                    1.2,
                );
                juice.spawn_light_flash(
                    fpos + Vector3::new(0.0, 0.7, 0.0),
                    Color::from_rgb(1.0, 0.88, 0.34),
                    3.6,
                    8.0,
                    0.22,
                );
                camera.add_shake(0.16);
                camera.add_fov_punch(3.5);
                true
            }

            _ => false,
        }
    }

    // -----------------------------------------------------------------------
    // 60 Hz step
    // -----------------------------------------------------------------------

    /// Step all active Pack 3A pooled gizmos, projectiles, and sustained 60 Hz physics fields.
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
        _nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let safe_dt = if dt.is_finite() {
            dt.clamp(0.0, 0.1)
        } else {
            0.0
        };
        let world_dt = safe_dt * outcome.world_time_scale.clamp(0.0, 1.0);
        self.vfx_time_secs += safe_dt;
        self.pulse_accum_secs += safe_dt;
        let pulse_ready = if self.pulse_accum_secs >= PACK3A_PULSE_INTERVAL_SECS {
            self.pulse_accum_secs -= PACK3A_PULSE_INTERVAL_SECS;
            true
        } else {
            false
        };

        let fpos = ferret.pos();
        let fwd = flat_forward_or_default(ferret.forward());
        let chaos_mult = ferret.gear.chaos_score_mult();

        // Shared flash ring & link beam
        self.step_transient_rings(safe_dt);

        // 51. Shadow-Dook Clones
        self.step_shadow_clones(
            outcome,
            fpos,
            fwd,
            pulse_ready,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            map,
            chaos_mult,
            juice,
        );

        // 52. Tesla Static arcs
        if self.tesla_arc_timer_secs > 0.0 {
            self.tesla_arc_timer_secs = (self.tesla_arc_timer_secs - safe_dt).max(0.0);
            if self.tesla_arc_timer_secs <= 0.0 {
                for a in &mut self.tesla_arcs {
                    hide_mesh(a);
                }
                for s in &mut self.tesla_sparks {
                    hide_mesh(s);
                }
            }
        }

        // 53. Rooster Stampede
        self.step_rooster_stampede(
            world_dt,
            pulse_ready,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            map,
            chaos_mult,
            juice,
        );

        // 54. Piñata Candies
        self.step_candies(world_dt);

        // 55. Conductor Conga Express
        self.step_conga_express(
            outcome, fpos, fwd, ferret, props, npcs, queue, chaos, activities, audio, camera,
            chaos_mult, juice,
        );

        // 56. Beehive Honey-Tag Swarm
        self.step_beehive_swarm(
            safe_dt,
            pulse_ready,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            chaos_mult,
            juice,
        );

        // 57. Wi-Fi Dead-Zone rings
        self.step_wifi_dead_zone(safe_dt, pulse_ready, npcs, juice);

        // 58. Tinfoil Hat Mini-UFO Tractor Beam
        self.step_ufo_abduction(
            outcome,
            pulse_ready,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            chaos_mult,
            juice,
        );

        // 61. Phase-Shift Ghost Halo + Exit Displacement Pop
        self.step_phase_shift(
            outcome,
            pulse_ready,
            fpos,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            chaos_mult,
            juice,
        );

        // 62. Watermelon Pip Gatling
        self.step_pip_gatling(
            safe_dt, world_dt, outcome, ferret, props, npcs, queue, chaos, activities, audio,
            chaos_mult, juice,
        );

        // 63. Telescoping Kazoo Poke
        self.step_kazoo(safe_dt, fpos, fwd);

        // 64. Sticky Frog-Tongue Lash
        self.step_frog_tongue(
            safe_dt, fpos, fwd, ferret, props, npcs, queue, chaos, activities, audio, camera,
            chaos_mult, juice,
        );

        // 65. Giant Rolling Meatballs
        self.step_meatballs(
            world_dt, ferret, props, npcs, queue, chaos, activities, audio, map, chaos_mult, juice,
        );

        // 67. Snooze Alarm Lullaby + Wakeup Launch
        self.step_snooze_alarm(
            outcome, ferret, npcs, queue, chaos, activities, audio, camera, chaos_mult, juice,
        );

        // 69. HOA Citation Volley
        self.step_hoa_tickets(
            world_dt, ferret, props, npcs, queue, chaos, activities, audio, map, chaos_mult, juice,
        );

        // 71. Elastic-Noodle Rig Clothesline & Auto-Snap
        self.step_elastic_noodle(
            outcome,
            fpos,
            pulse_ready,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            chaos_mult,
            juice,
        );

        // 72. Deployable Jump Pads
        self.step_jump_pads(
            safe_dt, fpos, ferret, props, npcs, queue, chaos, activities, audio, camera,
            chaos_mult, juice,
        );

        // 73. Pocket-Void Pack Inhale & Auto-Belch
        self.step_pocket_void(
            outcome,
            fpos,
            fwd,
            pulse_ready,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            chaos_mult,
            juice,
        );

        // 74. Buttered Popcorn Barrage
        self.step_popcorn_barrage(
            safe_dt, world_dt, outcome, ferret, props, npcs, queue, chaos, activities, audio, map,
            chaos_mult, juice,
        );
    }

    // -----------------------------------------------------------------------
    // Private step helpers
    // -----------------------------------------------------------------------

    fn trigger_flash_ring(
        &mut self,
        center: Vector3,
        target_radius_m: f32,
        color_slot: RingColorSlot,
        duration_secs: f32,
    ) {
        if !self.flash_ring.is_instance_valid() {
            return;
        }
        self.flash_ring_center = center;
        self.flash_ring_radius_m = target_radius_m.max(1.2);
        self.flash_ring_duration_secs = duration_secs.max(0.18);
        self.flash_ring_timer_secs = self.flash_ring_duration_secs;
        self.flash_ring
            .set_material_override(&self.ring_mats[color_slot as usize]);
        self.flash_ring.set_global_position(center);
        self.flash_ring.set_scale(Vector3::new(1.0, 0.34, 1.0));
        self.flash_ring.set_visible(true);
    }

    fn step_transient_rings(&mut self, safe_dt: f32) {
        if self.flash_ring_timer_secs > 0.0 {
            self.flash_ring_timer_secs = (self.flash_ring_timer_secs - safe_dt).max(0.0);
            if self.flash_ring_timer_secs <= 0.0 {
                hide_mesh(&mut self.flash_ring);
            } else if self.flash_ring.is_instance_valid() {
                let frac = 1.0
                    - (self.flash_ring_timer_secs / self.flash_ring_duration_secs).clamp(0.0, 1.0);
                let diam = (0.8 + (self.flash_ring_radius_m * 2.0 - 0.8) * frac).max(0.8);
                let thickness = (0.42 * (1.0 - frac * 0.65)).max(0.10);
                self.flash_ring.set_global_position(self.flash_ring_center);
                self.flash_ring
                    .set_scale(Vector3::new(diam, thickness, diam));
            }
        }
        if self.link_beam_timer_secs > 0.0 {
            self.link_beam_timer_secs = (self.link_beam_timer_secs - safe_dt).max(0.0);
            if self.link_beam_timer_secs <= 0.0 {
                hide_mesh(&mut self.link_beam);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_shadow_clones(
        &mut self,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        pulse_ready: bool,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if !outcome.shadow_clones_active {
            if self.shadow_clones_active_local {
                self.shadow_clones_active_local = false;
                for c in &mut self.shadow_clones {
                    hide_node(c);
                }
            }
            return;
        }
        self.shadow_clones_active_local = true;
        let offsets = compute_shadow_clone_offsets(
            [fpos.x, fpos.y, fpos.z],
            [fwd.x, fwd.y, fwd.z],
            self.vfx_time_secs,
        );
        let yaw = fwd.x.atan2(fwd.z);
        let ghost_slot = ((self.vfx_time_secs * 6.0) as usize) % SHADOW_CLONE_POOL_CAP;
        for (i, pos_arr) in offsets.iter().enumerate() {
            let gy = compute_gizmo_ground_y(fpos.y, map.height(pos_arr[0], pos_arr[2]));
            let hop = (pos_arr[1] - fpos.y).max(0.0);
            let pos = Vector3::new(pos_arr[0], gy + 0.12 + hop, pos_arr[2]);
            if self.shadow_clones[i].is_instance_valid() {
                self.shadow_clones[i].set_global_position(pos);
                self.shadow_clones[i].set_rotation(Vector3::new(0.0, yaw, 0.0));
                self.shadow_clones[i].set_visible(true);
            }
            if pulse_ready {
                if i == ghost_slot {
                    juice.spawn_speed_afterimage(pos, yaw, VFX_COLOR_SLOT_PURPLE, 0.22);
                }
                let hit_center = pos + Vector3::new(0.0, 0.35, 0.0);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    hit_center,
                    self.shadow_clone_bump_radius_m,
                    self.shadow_clone_bump_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    hit_center,
                    self.shadow_clone_bump_radius_m,
                    self.shadow_clone_bump_power_mps * 0.85,
                    queue,
                );
                if p_hits > 0 || !n_hits.is_empty() {
                    juice.emit_burst(
                        hit_center,
                        ParticleStyle::Smoke,
                        6,
                        Color::from_rgb(0.46, 0.30, 0.84),
                        4.8,
                        0.20,
                        1.1,
                    );
                }
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_rooster_stampede(
        &mut self,
        world_dt: f32,
        pulse_ready: bool,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.rooster_active {
            return;
        }
        self.rooster_elapsed_secs += world_dt;
        if self.rooster_elapsed_secs >= self.rooster_duration_secs {
            self.rooster_active = false;
            for r in &mut self.rooster_nodes {
                hide_mesh(r);
            }
            return;
        }
        let wedge = compute_rooster_wedge_positions(
            [
                self.rooster_origin.x,
                self.rooster_origin.y,
                self.rooster_origin.z,
            ],
            [self.rooster_dir.x, self.rooster_dir.y, self.rooster_dir.z],
            self.rooster_elapsed_secs,
        );
        let yaw = self.rooster_dir.x.atan2(self.rooster_dir.z);
        for (i, pos_arr) in wedge.iter().enumerate() {
            let gy =
                compute_gizmo_ground_y(self.rooster_origin.y, map.height(pos_arr[0], pos_arr[2]));
            let hop = (pos_arr[1] - self.rooster_origin.y).max(0.0);
            let pos = Vector3::new(pos_arr[0], gy + hop, pos_arr[2]);
            let roll = (self.rooster_elapsed_secs * 18.0 + (i as f32)).sin() * 0.24;
            if self.rooster_nodes[i].is_instance_valid() {
                self.rooster_nodes[i].set_global_position(pos);
                self.rooster_nodes[i].set_rotation(Vector3::new(0.10, yaw, roll));
                self.rooster_nodes[i].set_visible(true);
            }
            if pulse_ready {
                if i == 0 {
                    juice.emit_burst(
                        pos + Vector3::new(0.0, 0.25, 0.0),
                        ParticleStyle::Smoke,
                        3,
                        Color::from_rgb(0.92, 0.86, 0.72),
                        3.4,
                        0.18,
                        1.0,
                    );
                }
                let p_hits = props.apply_radial_impulse_with_freeze(
                    pos + Vector3::new(0.0, 0.35, 0.0),
                    1.6,
                    self.rooster_bump_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    pos + Vector3::new(0.0, 0.45, 0.0),
                    1.55,
                    self.rooster_bump_power_mps * 0.90,
                    queue,
                );
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            }
        }
    }

    fn step_candies(&mut self, world_dt: f32) {
        for (i, slot) in self.candies.iter_mut().enumerate() {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.mesh);
                continue;
            }
            slot.vel.y -= CANDY_GRAVITY_MPS2 * world_dt;
            slot.pos += slot.vel * world_dt;
            if slot.pos.y <= slot.ground_y {
                slot.pos.y = slot.ground_y;
                slot.vel.x *= 0.65;
                slot.vel.z *= 0.65;
                slot.vel.y = if slot.vel.y < -1.2 {
                    -slot.vel.y * 0.45
                } else {
                    0.0
                };
            }
            if slot.mesh.is_instance_valid() {
                let spin = self.vfx_time_secs * 4.0 + (i as f32);
                slot.mesh.set_global_position(slot.pos);
                slot.mesh.set_rotation(Vector3::new(spin * 0.5, spin, 0.0));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_conga_express(
        &mut self,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if !outcome.conga_active {
            if self.conga_active_local {
                self.conga_active_local = false;
                let right = Vector3::new(-fwd.z, 0.0, fwd.x);
                let mut prop_hits = 0_usize;
                self.scratch_npc_hits.clear();
                for i in 0..CONGA_POOL_CAP {
                    hide_mesh(&mut self.conga_links[i]);
                    if let Some(target) = self.conga_cars[i].take() {
                        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                        let fling_dir = (fwd * 0.65 + right * (0.75 * side)).normalized();
                        let fling_vel = Vector3::new(
                            fling_dir.x * self.conga_whip_power_mps,
                            8.5,
                            fling_dir.z * self.conga_whip_power_mps,
                        );
                        match target {
                            TrackedTarget::Prop(rid) => {
                                if props.slam_prop_by_rid_id(rid, fling_vel, queue) {
                                    prop_hits += 1;
                                }
                            }
                            TrackedTarget::Npc(id) => {
                                if let Some(hit) =
                                    npcs.queue_or_ragdoll_npc_by_id(id, fling_vel, queue)
                                {
                                    self.scratch_npc_hits.push(hit);
                                }
                            }
                        }
                    }
                }
                if prop_hits > 0 {
                    activities.on_prop_impact(prop_hits as u32);
                }
                award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
                ferret.spawn_burst(
                    fpos + Vector3::new(0.0, 0.5, 0.0),
                    12,
                    Color::from_rgb(1.0, 0.85, 0.30),
                    6.0,
                    0.14,
                );
                juice.spawn_impact_shockwave(
                    fpos + Vector3::new(0.0, 0.5, 0.0),
                    VFX_COLOR_SLOT_GOLD,
                    6.5,
                    0.42,
                    false,
                );
                juice.emit_confetti(fpos + Vector3::new(0.0, 0.6, 0.0), 20, 7.2);
                audio.play(SfxKind::TrainWhistle, 0.12, -2.5);
                camera.add_shake(0.24);
                camera.add_fov_punch(5.0);
            }
            return;
        }

        let mut prev_pos = fpos + Vector3::new(0.0, 0.45, 0.0);
        for i in 0..CONGA_POOL_CAP {
            let Some(target) = self.conga_cars[i] else {
                hide_mesh(&mut self.conga_links[i]);
                continue;
            };
            let desired = arr_to_vec3(compute_conga_slot_target(
                [fpos.x, fpos.y, fpos.z],
                [fwd.x, fwd.y, fwd.z],
                i,
                self.vfx_time_secs,
            ));
            let ok = match target {
                TrackedTarget::Prop(rid) => {
                    props.hover_prop_by_rid_id(rid, desired, CONGA_HOVER_GAIN)
                }
                TrackedTarget::Npc(id) => npcs.hover_npc_by_id(id, desired, CONGA_HOVER_GAIN),
            };
            if ok {
                let car_pos = target_world_pos(target, props, npcs).unwrap_or(desired);
                update_beam_mesh(&mut self.conga_links[i], prev_pos, car_pos, 0.08);
                prev_pos = car_pos;
            } else {
                hide_mesh(&mut self.conga_links[i]);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_beehive_swarm(
        &mut self,
        safe_dt: f32,
        pulse_ready: bool,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if self.beehive_timer_secs <= 0.0 {
            return;
        }
        self.beehive_timer_secs = (self.beehive_timer_secs - safe_dt).max(0.0);
        if self.beehive_timer_secs <= 0.0 {
            self.beehive_target = None;
            hide_mesh(&mut self.honey_orb);
            for b in &mut self.bee_nodes {
                hide_node(b);
            }
            return;
        }
        if let Some(target) = self.beehive_target
            && let Some(pos) = target_world_pos(target, props, npcs)
        {
            self.beehive_pos = pos + Vector3::new(0.0, 0.65, 0.0);
        }
        if self.honey_orb.is_instance_valid() {
            let s = 0.38 + (self.vfx_time_secs * 10.0).sin().abs() * 0.08;
            self.honey_orb.set_global_position(self.beehive_pos);
            self.honey_orb.set_scale(Vector3::splat(s));
            self.honey_orb.set_visible(true);
        }
        for i in 0..BEE_POOL_CAP {
            let phase = self.vfx_time_secs * 12.0 + (i as f32) * (TAU / BEE_POOL_CAP as f32);
            let rad = 0.85 + (phase * 1.3).sin() * 0.35;
            let bee_pos = self.beehive_pos
                + Vector3::new(
                    phase.cos() * rad,
                    0.35 + (phase * 2.1).sin() * 0.35,
                    phase.sin() * rad,
                );
            if self.bee_nodes[i].is_instance_valid() {
                self.bee_nodes[i].set_global_position(bee_pos);
                self.bee_nodes[i].set_rotation(Vector3::new(0.0, -phase, 0.0));
                self.bee_nodes[i].set_visible(true);
            }
        }
        if pulse_ready {
            let _startled = npcs.startle_in_radius(self.beehive_pos, self.beehive_swarm_radius_m);
            let p_hits = props.apply_radial_impulse_with_freeze(
                self.beehive_pos,
                self.beehive_swarm_radius_m * 0.65,
                self.beehive_panic_power_mps * 0.55,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                self.beehive_pos,
                self.beehive_swarm_radius_m * 0.58,
                self.beehive_panic_power_mps * 0.72,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            ferret.spawn_burst(
                self.beehive_pos,
                3,
                Color::from_rgb(1.0, 0.84, 0.14),
                3.4,
                0.09,
            );
            juice.emit_burst(
                self.beehive_pos,
                ParticleStyle::FloatingGlow,
                4,
                Color::from_rgb(1.0, 0.86, 0.18),
                3.6,
                0.11,
                2.0,
            );
        }
    }

    fn step_wifi_dead_zone(
        &mut self,
        safe_dt: f32,
        pulse_ready: bool,
        npcs: &mut NpcWorld,
        juice: &mut WorldVfxJuice,
    ) {
        if self.wifi_timer_secs <= 0.0 {
            return;
        }
        self.wifi_timer_secs = (self.wifi_timer_secs - safe_dt).max(0.0);
        if self.wifi_timer_secs <= 0.0 {
            for r in &mut self.wifi_rings {
                hide_mesh(r);
            }
            return;
        }
        for i in 0..WIFI_RING_POOL_CAP {
            let cycle =
                ((self.vfx_time_secs * 1.15) + (i as f32) / (WIFI_RING_POOL_CAP as f32)) % 1.0;
            let diam = (1.2 + cycle * self.wifi_radius_m * 1.8).max(1.2);
            let thick = (0.32 * (1.0 - cycle * 0.6)).max(0.09);
            if self.wifi_rings[i].is_instance_valid() {
                self.wifi_rings[i].set_global_position(
                    self.wifi_center + Vector3::new(0.0, 0.25 + cycle * 0.65, 0.0),
                );
                self.wifi_rings[i].set_scale(Vector3::new(diam, thick, diam));
                self.wifi_rings[i].set_visible(true);
            }
        }
        if pulse_ready {
            let _refresh = npcs.trigger_wifi_spin(
                self.wifi_center,
                self.wifi_radius_m,
                self.wifi_timer_secs.max(0.5),
            );
            juice.emit_burst(
                self.wifi_center + Vector3::new(0.0, 0.4, 0.0),
                ParticleStyle::FloatingGlow,
                4,
                Color::from_rgb(1.0, 0.28, 0.34),
                3.8,
                0.12,
                2.1,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_ufo_abduction(
        &mut self,
        outcome: &AbilityTickOutcome,
        pulse_ready: bool,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        let center = arr_to_vec3(outcome.ufo_center_m);
        if !outcome.ufo_active {
            if self.ufo_active_local {
                self.ufo_active_local = false;
                hide_node(&mut self.ufo_node);
                hide_mesh(&mut self.ufo_beam_cone);
                let mut prop_hits = 0_usize;
                self.scratch_npc_hits.clear();
                for i in 0..UFO_TARGET_CAP {
                    if let Some(target) = self.ufo_targets[i].take() {
                        let ang = (i as f32) * (TAU / UFO_TARGET_CAP as f32) + self.vfx_time_secs;
                        let (sa, ca) = ang.sin_cos();
                        let drop_vel = Vector3::new(
                            ca * self.ufo_drop_spin_power_mps,
                            4.5,
                            sa * self.ufo_drop_spin_power_mps,
                        );
                        match target {
                            TrackedTarget::Prop(rid) => {
                                if props.slam_prop_by_rid_id(rid, drop_vel, queue) {
                                    prop_hits += 1;
                                }
                            }
                            TrackedTarget::Npc(id) => {
                                if let Some(hit) =
                                    npcs.queue_or_ragdoll_npc_by_id(id, drop_vel, queue)
                                {
                                    self.scratch_npc_hits.push(hit);
                                }
                            }
                        }
                    }
                }
                if prop_hits > 0 {
                    activities.on_prop_impact(prop_hits as u32);
                }
                award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
                ferret.spawn_burst(
                    center + Vector3::new(0.0, self.ufo_hover_height_m * 0.7, 0.0),
                    14,
                    Color::from_rgb(0.32, 1.0, 0.62),
                    6.2,
                    0.15,
                );
                juice.spawn_impact_shockwave(
                    center + Vector3::new(0.0, 0.4, 0.0),
                    VFX_COLOR_SLOT_LIME,
                    7.5,
                    0.48,
                    true,
                );
                juice.emit_burst(
                    center + Vector3::new(0.0, self.ufo_hover_height_m * 0.6, 0.0),
                    ParticleStyle::Spark,
                    20,
                    Color::from_rgb(0.30, 1.0, 0.56),
                    8.2,
                    0.15,
                    2.4,
                );
                audio.play(SfxKind::PortalWhoosh, -0.14, -2.0);
                camera.add_shake(0.24);
                camera.add_fov_punch(5.0);
            }
            return;
        }

        self.ufo_active_local = true;
        let bob = (self.vfx_time_secs * 3.8).sin() * 0.32;
        let ufo_pos = center + Vector3::new(0.0, self.ufo_hover_height_m + bob, 0.0);
        if self.ufo_node.is_instance_valid() {
            self.ufo_node.set_global_position(ufo_pos);
            self.ufo_node
                .set_rotation(Vector3::new(0.08 * bob, self.vfx_time_secs * 3.4, 0.0));
            self.ufo_node.set_visible(true);
        }
        if self.ufo_beam_cone.is_instance_valid() {
            let beam_h = (self.ufo_hover_height_m + bob).max(2.0);
            let diam = 4.6 + (self.vfx_time_secs * 10.0).sin() * 0.35;
            self.ufo_beam_cone
                .set_global_position(center + Vector3::new(0.0, beam_h * 0.5, 0.0));
            self.ufo_beam_cone
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 2.5, 0.0));
            self.ufo_beam_cone
                .set_scale(Vector3::new(diam, beam_h, diam));
            self.ufo_beam_cone.set_visible(true);
        }
        if pulse_ready {
            juice.emit_directional(
                center + Vector3::new(0.0, 0.3, 0.0),
                Vector3::UP,
                0.38,
                ParticleStyle::FloatingGlow,
                6,
                Color::from_rgb(0.26, 1.0, 0.48),
                6.5,
                0.14,
                2.2,
            );
            juice.spawn_light_flash(
                center + Vector3::new(0.0, 2.0, 0.0),
                Color::from_rgb(0.24, 1.0, 0.44),
                3.4,
                9.5,
                0.20,
            );
        }

        for i in 0..UFO_TARGET_CAP {
            let Some(target) = self.ufo_targets[i] else {
                continue;
            };
            let phase = self.vfx_time_secs * 4.4 + (i as f32) * (TAU / UFO_TARGET_CAP as f32);
            let lift_h = 2.6 + (i as f32) * 0.65 + (phase * 0.5).sin() * 0.4;
            let desired = center + Vector3::new(phase.cos() * 1.4, lift_h, phase.sin() * 1.4);
            let _ok = match target {
                TrackedTarget::Prop(rid) => {
                    props.hover_prop_by_rid_id(rid, desired, UFO_HOVER_GAIN)
                }
                TrackedTarget::Npc(id) => npcs.hover_npc_by_id(id, desired, UFO_HOVER_GAIN),
            };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_phase_shift(
        &mut self,
        outcome: &AbilityTickOutcome,
        pulse_ready: bool,
        fpos: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.phase_shift_active {
            let center = fpos + Vector3::new(0.0, 0.52, 0.0);
            if self.phase_dome.is_instance_valid() {
                let s = 1.65 + (self.vfx_time_secs * 12.0).sin() * 0.10;
                self.phase_dome.set_global_position(center);
                self.phase_dome.set_scale(Vector3::splat(s));
                self.phase_dome.set_visible(true);
            }
            if self.phase_ring.is_instance_valid() {
                let spin = self.vfx_time_secs * 7.5;
                self.phase_ring.set_global_position(center);
                self.phase_ring.set_rotation(Vector3::new(
                    0.45 * spin.cos(),
                    spin,
                    0.45 * spin.sin(),
                ));
                self.phase_ring.set_scale(Vector3::new(1.85, 0.16, 1.85));
                self.phase_ring.set_visible(true);
            }
            if pulse_ready {
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.22);
            }
        } else {
            hide_mesh(&mut self.phase_dome);
            hide_mesh(&mut self.phase_ring);
        }

        if outcome.phase_shift_just_ended {
            let center = fpos + Vector3::new(0.0, 0.5, 0.0);
            let p_hits = props.apply_radial_impulse_with_freeze(
                center,
                self.phase_pop_radius_m,
                self.phase_pop_power_mps,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                center,
                self.phase_pop_radius_m,
                self.phase_pop_power_mps * 0.90,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            self.trigger_flash_ring(center, self.phase_pop_radius_m, RingColorSlot::Cyan, 0.42);
            ferret.spawn_burst(center, 18, Color::from_rgb(0.32, 0.96, 1.0), 7.0, 0.15);
            juice.spawn_impact_shockwave(
                center,
                VFX_COLOR_SLOT_CYAN,
                self.phase_pop_radius_m,
                0.46,
                true,
            );
            juice.emit_burst(
                center,
                ParticleStyle::Spark,
                24,
                Color::from_rgb(0.32, 0.96, 1.0),
                8.6,
                0.15,
                2.6,
            );
            juice.spawn_light_flash(center, Color::from_rgb(0.32, 0.96, 1.0), 5.2, 12.0, 0.30);
            juice.trigger_hitstop(0.035);
            audio.play(SfxKind::TimeResumeBoom, 0.18, -1.5);
            camera.add_shake(0.34);
            camera.add_fov_punch(6.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fire_watermelon_pip(
        &mut self,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        let fpos = ferret.pos();
        let fwd = flat_forward_or_default(ferret.forward());
        let right = Vector3::new(-fwd.z, 0.0, fwd.x);
        let idx = self.pip_next_slot % PIP_POOL_CAP;
        self.pip_next_slot = self.pip_next_slot.wrapping_add(1);
        let jitter = ((idx as f32) - 3.5) * 0.032;
        let dir = (fwd + right * jitter + Vector3::new(0.0, 0.06, 0.0)).normalized();
        let origin = fpos + fwd * 0.55 + Vector3::new(0.0, 0.44, 0.0);

        let slot = &mut self.pip_seeds[idx];
        slot.active = true;
        slot.pos = origin;
        slot.vel = dir * self.pip_speed_mps;
        slot.remaining_secs = PIP_LIFETIME_SECS;
        if slot.mesh.is_instance_valid() {
            slot.mesh.set_global_position(origin);
            slot.mesh.set_scale(Vector3::new(0.11, 0.09, 0.19));
            slot.mesh.set_visible(true);
        }

        let p_hits = props.apply_beam_impulse_with_freeze(
            origin,
            dir,
            self.pip_range_m,
            0.85,
            self.pip_impulse_mps,
            queue,
        );
        let n_hits = npcs.apply_beam_ragdoll_with_freeze(
            origin,
            dir,
            self.pip_range_m,
            0.95,
            self.pip_impulse_mps * 0.90,
            queue,
        );
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        ferret.spawn_burst(origin, 3, Color::from_rgb(0.12, 0.14, 0.12), 4.6, 0.08);
        juice.emit_directional(
            origin,
            dir,
            0.24,
            ParticleStyle::Splash,
            6,
            Color::from_rgb(0.98, 0.22, 0.34),
            11.0,
            0.11,
            1.7,
        );
        audio.play(SfxKind::PlungerPop, 0.42 + (idx as f32) * 0.03, -6.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_pip_gatling(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.pip_gatling_active {
            self.pip_fire_accum_secs += safe_dt;
            if self.pip_fire_accum_secs >= self.pip_interval_secs {
                self.pip_fire_accum_secs -= self.pip_interval_secs;
                self.fire_watermelon_pip(
                    ferret, props, npcs, queue, chaos, activities, audio, chaos_mult, juice,
                );
            }
        }
        for slot in &mut self.pip_seeds {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.mesh);
                continue;
            }
            slot.pos += slot.vel * world_dt;
            if slot.mesh.is_instance_valid() {
                slot.mesh.set_global_position(slot.pos);
            }
        }
    }

    fn step_kazoo(&mut self, safe_dt: f32, fpos: Vector3, fwd: Vector3) {
        if self.kazoo_timer_secs <= 0.0 {
            return;
        }
        self.kazoo_timer_secs = (self.kazoo_timer_secs - safe_dt).max(0.0);
        if self.kazoo_timer_secs <= 0.0 {
            hide_mesh(&mut self.kazoo_bar);
            hide_mesh(&mut self.kazoo_tip);
            return;
        }
        let ext = compute_kazoo_extension_m(
            self.kazoo_timer_secs,
            self.kazoo_duration_secs,
            self.kazoo_range_m,
        );
        let start = fpos + Vector3::new(0.0, 0.48, 0.0) + fwd * 0.35;
        let end = start + fwd * ext;
        update_beam_mesh(&mut self.kazoo_bar, start, end, 0.16);
        if self.kazoo_tip.is_instance_valid() {
            let basis = basis_align_y_scaled(fwd, Vector3::new(0.42, 0.42, 0.42));
            self.kazoo_tip
                .set_global_transform(Transform3D::new(basis, end));
            self.kazoo_tip.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_frog_tongue(
        &mut self,
        safe_dt: f32,
        fpos: Vector3,
        fwd: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if self.frog_timer_secs <= 0.0 {
            return;
        }
        self.frog_timer_secs = (self.frog_timer_secs - safe_dt).max(0.0);
        let origin = fpos + Vector3::new(0.0, 0.46, 0.0);
        if self.frog_timer_secs <= 0.0 {
            self.frog_target = None;
            hide_mesh(&mut self.frog_bar);
            hide_mesh(&mut self.frog_tip);
            return;
        }

        let frac = 1.0 - (self.frog_timer_secs / self.frog_duration_secs).clamp(0.0, 1.0);
        let Some(target) = self.frog_target else {
            let tip = origin.lerp(self.frog_fallback_pos, (1.0 - frac).max(0.15));
            update_beam_mesh(&mut self.frog_bar, origin, tip, 0.09);
            if self.frog_tip.is_instance_valid() {
                self.frog_tip.set_global_position(tip);
                self.frog_tip.set_visible(true);
            }
            return;
        };

        if !self.frog_whipped && frac < 0.55 {
            let pull_goal = origin + fwd * 1.45 + Vector3::new(0.0, 0.35, 0.0);
            let _ok = match target {
                TrackedTarget::Prop(rid) => {
                    props.hover_prop_by_rid_id(rid, pull_goal, FROG_HOVER_GAIN)
                }
                TrackedTarget::Npc(id) => npcs.hover_npc_by_id(id, pull_goal, FROG_HOVER_GAIN),
            };
        } else if !self.frog_whipped {
            self.frog_whipped = true;
            let right = Vector3::new(-fwd.z, 0.0, fwd.x);
            let whip_vel = Vector3::new(
                (-fwd.x * 0.55 + right.x * 0.85) * self.frog_whip_power_mps,
                9.0,
                (-fwd.z * 0.55 + right.z * 0.85) * self.frog_whip_power_mps,
            );
            match target {
                TrackedTarget::Prop(rid) => {
                    if props.slam_prop_by_rid_id(rid, whip_vel, queue) {
                        activities.on_prop_impact(1);
                    }
                }
                TrackedTarget::Npc(id) => {
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, whip_vel, queue) {
                        award_npc_hits(&[hit], chaos_mult, chaos, activities, audio);
                    }
                }
            }
            audio.play(SfxKind::WindWhoosh, 0.22, -2.0);
            ferret.spawn_burst(origin, 10, Color::from_rgb(1.0, 0.45, 0.72), 5.4, 0.13);
            juice.emit_burst(
                origin,
                ParticleStyle::Splash,
                16,
                Color::from_rgb(1.0, 0.44, 0.72),
                7.0,
                0.14,
                1.9,
            );
            camera.add_fov_punch(4.0);
        }

        if let Some(tip) = target_world_pos(target, props, npcs) {
            update_beam_mesh(&mut self.frog_bar, origin, tip, 0.09);
            if self.frog_tip.is_instance_valid() {
                self.frog_tip.set_global_position(tip);
                self.frog_tip.set_visible(true);
            }
        } else {
            hide_mesh(&mut self.frog_bar);
            hide_mesh(&mut self.frog_tip);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_meatballs(
        &mut self,
        world_dt: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        let drag = (1.0 - MEATBALL_DRAG_PER_S * world_dt).clamp(0.5, 1.0);
        for slot in &mut self.meatballs {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            slot.hit_cd_secs = (slot.hit_cd_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_node(&mut slot.node);
                continue;
            }
            slot.vel.x *= drag;
            slot.vel.z *= drag;
            slot.pos.x += slot.vel.x * world_dt;
            slot.pos.z += slot.vel.z * world_dt;
            let ground_y = compute_gizmo_ground_y(
                slot.pos.y - slot.radius_m,
                map.height(slot.pos.x, slot.pos.z),
            );
            let (next_y, next_vy, bounced) =
                step_meatball_bounce_y(slot.pos.y, slot.vel.y, ground_y, slot.radius_m, world_dt);
            slot.pos.y = next_y;
            slot.vel.y = next_vy;
            let horiz_speed = (slot.vel.x * slot.vel.x + slot.vel.z * slot.vel.z).sqrt();
            slot.roll_rad += (horiz_speed / slot.radius_m.max(0.3)) * world_dt;
            let yaw = if horiz_speed > 0.2 {
                slot.vel.x.atan2(slot.vel.z)
            } else {
                0.0
            };
            if slot.node.is_instance_valid() {
                slot.node.set_global_position(slot.pos);
                slot.node
                    .set_rotation(Vector3::new(slot.roll_rad, yaw, 0.0));
                slot.node.set_visible(true);
            }
            if bounced {
                ferret.spawn_burst(
                    slot.pos - Vector3::new(0.0, slot.radius_m * 0.8, 0.0),
                    4,
                    Color::from_rgb(0.84, 0.22, 0.14),
                    3.8,
                    0.11,
                );
                juice.emit_burst(
                    slot.pos - Vector3::new(0.0, slot.radius_m * 0.7, 0.0),
                    ParticleStyle::Splash,
                    10,
                    Color::from_rgb(0.88, 0.20, 0.12),
                    5.6,
                    0.14,
                    1.6,
                );
            }
            if slot.hit_cd_secs <= 0.0 {
                let hit_r = slot.radius_m + 0.95;
                let p_hits = props.apply_radial_impulse_with_freeze(
                    slot.pos,
                    hit_r,
                    slot.knockback_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    slot.pos,
                    hit_r,
                    slot.knockback_power_mps * 0.92,
                    queue,
                );
                if p_hits > 0 || !n_hits.is_empty() {
                    slot.hit_cd_secs = MEATBALL_HIT_COOLDOWN_SECS;
                    juice.emit_burst(
                        slot.pos,
                        ParticleStyle::Splash,
                        12,
                        Color::from_rgb(0.88, 0.20, 0.12),
                        6.2,
                        0.15,
                        1.6,
                    );
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_snooze_alarm(
        &mut self,
        outcome: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        let center = arr_to_vec3(outcome.snooze_alarm_center_m);
        if outcome.snooze_alarm_active {
            if self.snooze_ring.is_instance_valid() {
                let bob = 0.65 + (self.vfx_time_secs * 3.0).sin() * 0.25;
                let diam = 5.4 + (self.vfx_time_secs * 2.2).cos() * 0.45;
                self.snooze_ring
                    .set_global_position(center + Vector3::new(0.0, bob, 0.0));
                self.snooze_ring.set_scale(Vector3::new(diam, 0.22, diam));
                self.snooze_ring.set_visible(true);
            }
        } else {
            hide_mesh(&mut self.snooze_ring);
        }

        if outcome.snooze_alarm_just_rang {
            let hits = npcs.wake_snoozing_npcs_launch(self.snooze_launch_y_mps, queue);
            award_npc_hits(&hits, chaos_mult, chaos, activities, audio);
            self.trigger_flash_ring(
                center + Vector3::new(0.0, 0.5, 0.0),
                11.5,
                RingColorSlot::Gold,
                0.46,
            );
            ferret.spawn_burst(
                center + Vector3::new(0.0, 0.8, 0.0),
                18,
                Color::from_rgb(1.0, 0.88, 0.24),
                6.8,
                0.15,
            );
            juice.spawn_impact_shockwave(
                center + Vector3::new(0.0, 0.5, 0.0),
                VFX_COLOR_SLOT_GOLD,
                11.0,
                0.50,
                true,
            );
            juice.emit_burst(
                center + Vector3::new(0.0, 0.8, 0.0),
                ParticleStyle::Spark,
                26,
                Color::from_rgb(1.0, 0.88, 0.22),
                9.0,
                0.16,
                2.5,
            );
            juice.spawn_light_flash(
                center + Vector3::new(0.0, 1.0, 0.0),
                Color::from_rgb(1.0, 0.88, 0.24),
                5.6,
                13.0,
                0.34,
            );
            juice.trigger_screen_flash(0.36, [1.0, 0.88, 0.30]);
            audio.play(SfxKind::ActivityChime, 0.16, -1.0);
            camera.add_shake(0.32);
            camera.add_fov_punch(6.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_hoa_tickets(
        &mut self,
        world_dt: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        for (i, slot) in self.hoa_tickets.iter_mut().enumerate() {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            slot.vel.y -= HOA_TICKET_GRAVITY_MPS2 * world_dt;
            slot.pos += slot.vel * world_dt;
            let gy = compute_gizmo_ground_y(slot.pos.y, map.height(slot.pos.x, slot.pos.z));
            let hit_ground = slot.pos.y <= gy + 0.10;
            if slot.mesh.is_instance_valid() {
                let flutter = self.vfx_time_secs * 14.0 + (i as f32);
                slot.mesh.set_global_position(slot.pos);
                slot.mesh
                    .set_rotation(Vector3::new(flutter * 0.4, flutter, 0.25));
            }
            if !slot.detonated {
                let p_hits = props.apply_radial_impulse_with_freeze(
                    slot.pos,
                    1.55,
                    slot.weight_impulse_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    slot.pos,
                    1.65,
                    slot.weight_impulse_mps * 0.85,
                    queue,
                );
                if p_hits > 0 || !n_hits.is_empty() || hit_ground {
                    slot.detonated = true;
                    slot.active = false;
                    hide_mesh(&mut slot.mesh);
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                    ferret.spawn_burst(slot.pos, 5, Color::from_rgb(1.0, 0.48, 0.12), 4.2, 0.10);
                    juice.emit_burst(
                        slot.pos,
                        ParticleStyle::Spark,
                        10,
                        Color::from_rgb(1.0, 0.48, 0.12),
                        6.2,
                        0.12,
                        2.1,
                    );
                    continue;
                }
            }
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.mesh);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_elastic_snap(
        &mut self,
        anchor_pos_m: [f32; 3],
        snap_power_mps: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        let fpos = ferret.pos();
        let fwd = flat_forward_or_default(ferret.forward());
        let snap_vel = compute_elastic_snap_vel(
            anchor_pos_m,
            [fpos.x, fpos.y, fpos.z],
            [fwd.x, fwd.y, fwd.z],
            snap_power_mps,
        );
        apply_ferret_velocity(ferret, arr_to_vec3(snap_vel));
        let center = fpos + Vector3::new(0.0, 0.45, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(center, 4.2, 16.0, queue);
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(center, 4.0, 15.0, queue);
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        self.elastic_anchored_local = false;
        hide_mesh(&mut self.elastic_bar);
        hide_mesh(&mut self.elastic_anchor_orb);
        self.trigger_flash_ring(center, 4.8, RingColorSlot::Gold, 0.36);
        ferret.spawn_burst(center, 16, Color::from_rgb(1.0, 0.72, 0.24), 6.8, 0.14);
        juice.spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, 5.5, 0.42, false);
        juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_GOLD, 0.32);
        juice.emit_burst(
            center,
            ParticleStyle::FloatingGlow,
            20,
            Color::from_rgb(1.0, 0.72, 0.24),
            7.6,
            0.15,
            2.3,
        );
        juice.spawn_light_flash(center, Color::from_rgb(1.0, 0.72, 0.24), 4.6, 10.0, 0.28);
        audio.play(SfxKind::BoingSpring, 0.22, -1.0);
        camera.add_shake(0.32);
        camera.add_fov_punch(5.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_elastic_noodle(
        &mut self,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        pulse_ready: bool,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.elastic_anchor_active {
            self.elastic_anchored_local = true;
            let anchor = arr_to_vec3(outcome.elastic_anchor_pos_m) + Vector3::new(0.0, 0.45, 0.0);
            let torso = fpos + Vector3::new(0.0, 0.45, 0.0);
            update_beam_mesh(&mut self.elastic_bar, anchor, torso, 0.11);
            if self.elastic_anchor_orb.is_instance_valid() {
                self.elastic_anchor_orb.set_global_position(anchor);
                self.elastic_anchor_orb.set_visible(true);
            }
            if pulse_ready {
                let delta = torso - anchor;
                let dist = delta.length();
                if dist > 0.6 {
                    let dir = delta / dist;
                    let p_hits =
                        props.apply_beam_impulse_with_freeze(anchor, dir, dist, 0.85, 16.5, queue);
                    let n_hits =
                        npcs.apply_beam_ragdoll_with_freeze(anchor, dir, dist, 0.95, 15.5, queue);
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                }
            }
        } else if outcome.elastic_anchor_just_snapped && self.elastic_anchored_local {
            self.execute_elastic_snap(
                outcome.elastic_anchor_pos_m,
                self.elastic_snap_power_mps,
                ferret,
                props,
                npcs,
                queue,
                chaos,
                activities,
                audio,
                camera,
                chaos_mult,
                juice,
            );
        } else if self.elastic_anchored_local {
            self.elastic_anchored_local = false;
            hide_mesh(&mut self.elastic_bar);
            hide_mesh(&mut self.elastic_anchor_orb);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_jump_pads(
        &mut self,
        safe_dt: f32,
        fpos: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.jump_pads.iter().any(|p| p.active) {
            return;
        }
        let mut new_ragdoll_budget = if npcs.is_time_frozen() {
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
        } else {
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
                .min(RAGDOLL_POOL_SOFT_CAP.saturating_sub(npcs.active_ragdoll_count()))
        };
        let fpos_arr = [fpos.x, fpos.y, fpos.z];
        for i in 0..JUMP_PAD_POOL_CAP {
            if !self.jump_pads[i].active {
                continue;
            }
            self.jump_pads[i].remaining_secs -= safe_dt;
            self.jump_pads[i].ferret_cd_secs =
                (self.jump_pads[i].ferret_cd_secs - safe_dt).max(0.0);
            self.jump_pads[i].world_cd_secs = (self.jump_pads[i].world_cd_secs - safe_dt).max(0.0);
            self.jump_pads[i].pulse_secs = (self.jump_pads[i].pulse_secs - safe_dt).max(0.0);

            if self.jump_pads[i].remaining_secs <= 0.0 {
                self.jump_pads[i].active = false;
                hide_node(&mut self.jump_pads[i].node);
                continue;
            }

            let pad_pos = self.jump_pads[i].pos;
            let pad_fwd = self.jump_pads[i].fwd;
            let pad_r = self.jump_pads[i].radius_m;
            let ly = self.jump_pads[i].launch_y_mps;
            let lf = self.jump_pads[i].launch_fwd_mps;

            // 1. Ferret catapult check
            if self.jump_pads[i].ferret_cd_secs <= 0.0
                && is_within_jump_pad_trigger([pad_pos.x, pad_pos.y, pad_pos.z], fpos_arr, pad_r)
            {
                let launch = compute_jump_pad_launch_vel(
                    [pad_fwd.x, pad_fwd.y, pad_fwd.z],
                    ly,
                    lf,
                    ABILITY_MAX_FERRET_SPEED_MPS,
                );
                apply_ferret_velocity(ferret, arr_to_vec3(launch));
                self.jump_pads[i].ferret_cd_secs = JUMP_PAD_BOUNCE_COOLDOWN_SECS;
                self.jump_pads[i].pulse_secs = JUMP_PAD_PULSE_SECS;
                ferret.spawn_burst(
                    pad_pos + Vector3::new(0.0, 0.35, 0.0),
                    12,
                    Color::from_rgb(0.28, 0.88, 1.0),
                    5.8,
                    0.13,
                );
                juice.spawn_impact_shockwave(
                    pad_pos + Vector3::new(0.0, 0.18, 0.0),
                    VFX_COLOR_SLOT_CYAN,
                    4.4,
                    0.40,
                    false,
                );
                juice.emit_directional(
                    pad_pos + Vector3::new(0.0, 0.3, 0.0),
                    Vector3::UP,
                    0.36,
                    ParticleStyle::FloatingGlow,
                    18,
                    Color::from_rgb(0.28, 0.90, 1.0),
                    8.2,
                    0.14,
                    2.3,
                );
                juice.spawn_light_flash(
                    pad_pos + Vector3::new(0.0, 0.5, 0.0),
                    Color::from_rgb(0.28, 0.90, 1.0),
                    4.4,
                    9.5,
                    0.26,
                );
                audio.play(SfxKind::BoingSpring, 0.24, -1.5);
                camera.add_shake(0.22);
                camera.add_fov_punch(5.5);
            }

            // 2. Props & NPCs catapult check (single-pass filter eliminates secondary pos lookups)
            if self.jump_pads[i].world_cd_secs <= 0.0 {
                let trigger_r = pad_r + 0.35;
                let pad_arr = [pad_pos.x, pad_pos.y, pad_pos.z];
                self.scratch_props.clear();
                for p in &props.props {
                    if self.scratch_props.len() >= 6 {
                        break;
                    }
                    if p.pinned_by_mjolnir
                        || !p.body.is_instance_valid()
                        || !p.body.is_inside_tree()
                    {
                        continue;
                    }
                    let pp = p.body.get_global_position();
                    if is_within_jump_pad_trigger(pad_arr, [pp.x, pp.y, pp.z], trigger_r) {
                        self.scratch_props.push(p.rid_id);
                    }
                }
                self.scratch_npcs.clear();
                for npc in &npcs.npcs {
                    if self.scratch_npcs.len() >= 6 {
                        break;
                    }
                    if npc.is_grabbed() || npc.pinned_by_mjolnir {
                        continue;
                    }
                    let np = npc.current_pos();
                    if is_within_jump_pad_trigger(pad_arr, [np.x, np.y, np.z], trigger_r) {
                        self.scratch_npcs.push(npc.id);
                    }
                }
                let launch = arr_to_vec3(compute_jump_pad_launch_vel(
                    [pad_fwd.x, pad_fwd.y, pad_fwd.z],
                    ly,
                    lf,
                    ABILITY_MAX_PROP_IMPULSE_MPS,
                ));
                let mut prop_hits = 0_usize;
                for &rid in &self.scratch_props {
                    if props.slam_prop_by_rid_id(rid, launch, queue) {
                        prop_hits += 1;
                    }
                }
                self.scratch_npc_hits.clear();
                for &id in &self.scratch_npcs {
                    let already_rag = npcs.npc_is_ragdolled(id);
                    if !already_rag && new_ragdoll_budget == 0 {
                        continue;
                    }
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, launch, queue) {
                        if !already_rag {
                            new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                        }
                        self.scratch_npc_hits.push(hit);
                    }
                }
                if prop_hits > 0 || !self.scratch_npc_hits.is_empty() {
                    self.jump_pads[i].world_cd_secs = JUMP_PAD_WORLD_COOLDOWN_SECS;
                    self.jump_pads[i].pulse_secs = JUMP_PAD_PULSE_SECS;
                    juice.emit_burst(
                        pad_pos + Vector3::new(0.0, 0.35, 0.0),
                        ParticleStyle::FloatingGlow,
                        12,
                        Color::from_rgb(0.28, 0.90, 1.0),
                        6.2,
                        0.13,
                        2.1,
                    );
                    if prop_hits > 0 {
                        activities.on_prop_impact(prop_hits as u32);
                    }
                    award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
                    audio.play(SfxKind::BoingSpring, 0.10, -3.5);
                }
            }

            if self.jump_pads[i].node.is_instance_valid() {
                let pfrac = (self.jump_pads[i].pulse_secs / JUMP_PAD_PULSE_SECS).clamp(0.0, 1.0);
                let sy = 1.0 + pfrac * 0.45;
                let sxz = 1.0 - pfrac * 0.12;
                self.jump_pads[i].node.set_scale(Vector3::new(sxz, sy, sxz));
            }
        }
    }

    fn inhale_into_pocket_void(
        &mut self,
        center: Vector3,
        fwd: Vector3,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) {
        if self.pocket_void_targets.len() >= self.pocket_void_max_stored {
            return;
        }
        let need = self.pocket_void_max_stored - self.pocket_void_targets.len();
        props.collect_props_in_cone(
            center,
            fwd,
            self.pocket_void_inhale_radius_m,
            FULL_SPHERE_COS,
            need,
            &mut self.scratch_props,
        );
        npcs.collect_npcs_in_cone(
            center,
            fwd,
            self.pocket_void_inhale_radius_m,
            FULL_SPHERE_COS,
            need,
            &mut self.scratch_npcs,
        );
        for &rid in &self.scratch_props {
            if self.pocket_void_targets.len() >= self.pocket_void_max_stored {
                break;
            }
            let cand = TrackedTarget::Prop(rid);
            if !self.pocket_void_targets.contains(&cand) {
                self.pocket_void_targets.push(cand);
            }
        }
        for &id in &self.scratch_npcs {
            if self.pocket_void_targets.len() >= self.pocket_void_max_stored {
                break;
            }
            let cand = TrackedTarget::Npc(id);
            if !self.pocket_void_targets.contains(&cand) {
                self.pocket_void_targets.push(cand);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_pocket_void_belch(
        &mut self,
        belch_speed_mps: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        let fpos = ferret.pos();
        let fwd = flat_forward_or_default(ferret.forward());
        let blast_origin = fpos + fwd * 1.45 + Vector3::new(0.0, 0.72, 0.0);
        let total = self.pocket_void_targets.len();
        let mut prop_hits = 0_usize;
        self.scratch_npc_hits.clear();

        for i in 0..total {
            let target = self.pocket_void_targets[i];
            let belch_vel = arr_to_vec3(compute_pocket_void_belch_vel(
                [fwd.x, fwd.y, fwd.z],
                i,
                total,
                belch_speed_mps,
            ));
            match target {
                TrackedTarget::Prop(rid) => {
                    if props.slam_prop_by_rid_id(rid, belch_vel, queue) {
                        prop_hits += 1;
                    }
                }
                TrackedTarget::Npc(id) => {
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, belch_vel, queue) {
                        self.scratch_npc_hits.push(hit);
                    }
                }
            }
        }
        // Also blast forward cone so empty-void belches still punch clutter!
        prop_hits += props.apply_cone_impulse_with_freeze(
            blast_origin,
            fwd,
            9.0,
            0.65,
            belch_speed_mps * 0.78,
            0.35,
            queue,
        );
        let cone_npcs = npcs.apply_cone_ragdoll_with_freeze(
            blast_origin,
            fwd,
            9.0,
            0.65,
            belch_speed_mps * 0.75,
            queue,
        );
        self.scratch_npc_hits.extend(cone_npcs);

        if prop_hits > 0 {
            activities.on_prop_impact(prop_hits as u32);
        }
        award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);

        self.pocket_void_targets.clear();
        self.pocket_void_active_local = false;
        hide_mesh(&mut self.void_sphere);
        hide_mesh(&mut self.void_ring);
        self.trigger_flash_ring(blast_origin, 7.5, RingColorSlot::Purple, 0.44);
        ferret.spawn_burst(
            blast_origin,
            18,
            Color::from_rgb(0.68, 0.28, 1.0),
            7.6,
            0.16,
        );
        juice.spawn_impact_shockwave(blast_origin, VFX_COLOR_SLOT_PURPLE, 9.0, 0.55, true);
        juice.spawn_light_flash(
            blast_origin,
            Color::from_rgb(0.74, 0.28, 1.0),
            6.2,
            14.5,
            0.38,
        );
        juice.emit_burst(
            blast_origin,
            ParticleStyle::FloatingGlow,
            24,
            Color::from_rgb(0.76, 0.28, 1.0),
            9.4,
            0.17,
            2.7,
        );
        juice.emit_directional(
            blast_origin,
            fwd,
            0.42,
            ParticleStyle::Spark,
            20,
            Color::from_rgb(0.92, 0.52, 1.0),
            13.0,
            0.15,
            2.6,
        );
        juice.trigger_hitstop(0.04);
        juice.trigger_screen_flash(0.42, [0.72, 0.32, 1.0]);
        audio.play(SfxKind::CannonBoom, 0.06, -1.0);
        camera.add_shake(0.38);
        camera.add_fov_punch(6.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_pocket_void(
        &mut self,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        pulse_ready: bool,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.pocket_void_active {
            self.pocket_void_active_local = true;
            let center = fpos + fwd * 1.45 + Vector3::new(0.0, 0.85, 0.0);
            if pulse_ready {
                self.inhale_into_pocket_void(center, fwd, props, npcs);
                juice.emit_burst(
                    center,
                    ParticleStyle::FloatingGlow,
                    6,
                    Color::from_rgb(0.72, 0.24, 1.0),
                    4.2,
                    0.14,
                    2.3,
                );
            }
            let held = self.pocket_void_targets.len();
            if self.void_sphere.is_instance_valid() {
                let s = 0.85 + (held as f32) * 0.08 + (self.vfx_time_secs * 10.0).sin() * 0.06;
                self.void_sphere.set_global_position(center);
                self.void_sphere.set_scale(Vector3::splat(s));
                self.void_sphere.set_visible(true);
            }
            if self.void_ring.is_instance_valid() {
                let spin = self.vfx_time_secs * 8.0;
                self.void_ring.set_global_position(center);
                self.void_ring.set_rotation(Vector3::new(
                    0.35 * spin.cos(),
                    spin,
                    0.35 * spin.sin(),
                ));
                self.void_ring.set_scale(Vector3::new(1.9, 0.20, 1.9));
                self.void_ring.set_visible(true);
            }
            for i in 0..held {
                let target = self.pocket_void_targets[i];
                let ang = self.vfx_time_secs * 7.5 + (i as f32) * (TAU / held.max(1) as f32);
                let goal = center
                    + Vector3::new(ang.cos() * 0.65, (ang * 1.3).sin() * 0.35, ang.sin() * 0.65);
                let _ok = match target {
                    TrackedTarget::Prop(rid) => {
                        props.hover_prop_by_rid_id(rid, goal, POCKET_VOID_HOVER_GAIN)
                    }
                    TrackedTarget::Npc(id) => {
                        npcs.hover_npc_by_id(id, goal, POCKET_VOID_HOVER_GAIN)
                    }
                };
            }
        } else if outcome.pocket_void_just_belched && self.pocket_void_active_local {
            self.execute_pocket_void_belch(
                self.pocket_void_belch_speed_mps,
                ferret,
                props,
                npcs,
                queue,
                chaos,
                activities,
                audio,
                camera,
                chaos_mult,
                juice,
            );
        } else if self.pocket_void_active_local {
            self.pocket_void_active_local = false;
            self.pocket_void_targets.clear();
            hide_mesh(&mut self.void_sphere);
            hide_mesh(&mut self.void_ring);
        }
    }

    fn spawn_popcorn_puff(&mut self, ferret: &mut FerretAgent, audio: &mut AudioBank) {
        let fpos = ferret.pos();
        let fwd = flat_forward_or_default(ferret.forward());
        let right = Vector3::new(-fwd.z, 0.0, fwd.x);
        let idx = self.popcorn_next_slot % POPCORN_POOL_CAP;
        self.popcorn_next_slot = self.popcorn_next_slot.wrapping_add(1);
        let side = (((idx % 5) as f32) - 2.0) * 1.4;
        let start = fpos - fwd * 0.6 + Vector3::new(0.0, 0.65, 0.0);
        let vel = Vector3::new(
            -fwd.x * 4.5 + right.x * side,
            6.2 + ((idx % 3) as f32) * 1.4,
            -fwd.z * 4.5 + right.z * side,
        );
        let slot = &mut self.popcorn_puffs[idx];
        slot.active = true;
        slot.popped = false;
        slot.pos = start;
        slot.vel = vel;
        slot.remaining_secs = POPCORN_LIFETIME_SECS;
        slot.pop_radius_m = self.popcorn_pop_radius_m;
        slot.pop_power_mps = self.popcorn_pop_power_mps;
        if slot.mesh.is_instance_valid() {
            slot.mesh.set_global_position(start);
            slot.mesh.set_scale(Vector3::splat(0.18));
            slot.mesh.set_visible(true);
        }
        audio.play(SfxKind::BubbleWrapPop, 0.18 + (idx as f32) * 0.04, -5.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_popcorn_barrage(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        map: &IslandMap,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.popcorn_active {
            self.popcorn_accum_secs += safe_dt;
            if self.popcorn_accum_secs >= self.popcorn_interval_secs {
                self.popcorn_accum_secs -= self.popcorn_interval_secs;
                self.spawn_popcorn_puff(ferret, audio);
            }
        }
        for slot in &mut self.popcorn_puffs {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            slot.vel.y -= POPCORN_GRAVITY_MPS2 * world_dt;
            slot.pos += slot.vel * world_dt;
            let gy = compute_gizmo_ground_y(slot.pos.y, map.height(slot.pos.x, slot.pos.z));
            if !slot.popped && (slot.pos.y <= gy + 0.16 || slot.remaining_secs <= 0.18) {
                slot.popped = true;
                slot.pos.y = slot.pos.y.max(gy + 0.22);
                slot.vel = Vector3::new(slot.vel.x * 0.2, 3.8, slot.vel.z * 0.2);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    slot.pos,
                    slot.pop_radius_m,
                    slot.pop_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    slot.pos,
                    slot.pop_radius_m * 0.85,
                    slot.pop_power_mps * 0.82,
                    queue,
                );
                let _startled = npcs.startle_in_radius(slot.pos, slot.pop_radius_m * 1.4);
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                ferret.spawn_burst(slot.pos, 5, Color::from_rgb(1.0, 0.92, 0.44), 4.6, 0.11);
                juice.emit_burst(
                    slot.pos,
                    ParticleStyle::Smoke,
                    6,
                    Color::from_rgb(1.0, 0.95, 0.78),
                    4.4,
                    0.18,
                    1.1,
                );
                juice.emit_burst(
                    slot.pos,
                    ParticleStyle::Spark,
                    8,
                    Color::from_rgb(1.0, 0.88, 0.32),
                    6.2,
                    0.12,
                    2.2,
                );
                juice.spawn_light_flash(slot.pos, Color::from_rgb(1.0, 0.88, 0.34), 3.0, 6.5, 0.16);
            }
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.mesh);
                continue;
            }
            if slot.mesh.is_instance_valid() {
                let s = if slot.popped { 0.44 } else { 0.18 };
                slot.mesh.set_global_position(slot.pos);
                slot.mesh.set_scale(Vector3::splat(s));
            }
        }
    }

    fn pick_meatball_slot(&self) -> usize {
        if let Some(i) = self.meatballs.iter().position(|m| !m.active) {
            return i;
        }
        self.meatballs
            .iter()
            .enumerate()
            .min_by_key(|(_, m)| m.spawn_order)
            .map_or(0, |(i, _)| i)
    }

    fn pick_jump_pad_slot(&self, max_live: usize) -> usize {
        let cap = max_live.clamp(1, JUMP_PAD_POOL_CAP);
        if let Some(i) = self.jump_pads[..cap].iter().position(|p| !p.active) {
            return i;
        }
        self.jump_pads[..cap]
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| p.spawn_order)
            .map_or(0, |(i, _)| i)
    }
}

// ---------------------------------------------------------------------------
// Pooled mesh & math helpers (strictly MeshCache + MaterialPalette)
// ---------------------------------------------------------------------------

fn build_shadow_clone_node(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name(&format!("ShadowClone_{idx}"));
    node.set_visible(false);

    let mut body = make_vfx_mesh(&mut node, "Body", &mesh_cache.sphere_12x6, &mats.steel_dark);
    body.set_position(Vector3::new(0.0, 0.24, 0.0));
    body.set_scale(Vector3::new(0.32, 0.26, 0.72));
    body.set_visible(true);

    let mut head = make_vfx_mesh(
        &mut node,
        "Head",
        &mesh_cache.sphere_12x6,
        &mats.musician_purple,
    );
    head.set_position(Vector3::new(0.0, 0.34, 0.38));
    head.set_scale(Vector3::new(0.24, 0.22, 0.28));
    head.set_visible(true);

    let mut band = make_vfx_mesh(
        &mut node,
        "Headband",
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
    );
    band.set_position(Vector3::new(0.0, 0.38, 0.38));
    band.set_scale(Vector3::new(0.26, 0.14, 0.26));
    band.set_visible(true);

    let mut tail = make_vfx_mesh(&mut node, "Tail", &mesh_cache.cone_10, &mats.steel_dark);
    tail.set_position(Vector3::new(0.0, 0.22, -0.48));
    tail.set_rotation(Vector3::new(-1.35, 0.0, 0.0));
    tail.set_scale(Vector3::new(0.14, 0.42, 0.14));
    tail.set_visible(true);

    node
}

fn build_cartoon_bee_node(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name(&format!("CartoonBee_{idx}"));
    node.set_visible(false);

    let mut body = make_vfx_mesh(
        &mut node,
        "Body",
        &mesh_cache.sphere_12x6,
        &mats.hard_hat_yellow,
    );
    body.set_scale(Vector3::new(0.18, 0.16, 0.26));
    body.set_visible(true);

    let mut stripe = make_vfx_mesh(&mut node, "Stripe", &mesh_cache.cyl_8, &mats.steel_dark);
    stripe.set_rotation(Vector3::new(1.57, 0.0, 0.0));
    stripe.set_scale(Vector3::new(0.19, 0.08, 0.19));
    stripe.set_visible(true);

    let mut wing_l = make_vfx_mesh(
        &mut node,
        "WingL",
        &mesh_cache.sphere_12x6,
        &mats.space_glass,
    );
    wing_l.set_position(Vector3::new(-0.11, 0.10, 0.0));
    wing_l.set_scale(Vector3::new(0.14, 0.03, 0.10));
    wing_l.set_visible(true);

    let mut wing_r = make_vfx_mesh(
        &mut node,
        "WingR",
        &mesh_cache.sphere_12x6,
        &mats.space_glass,
    );
    wing_r.set_position(Vector3::new(0.11, 0.10, 0.0));
    wing_r.set_scale(Vector3::new(0.14, 0.03, 0.10));
    wing_r.set_visible(true);

    node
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

#[inline]
fn arr_to_vec3(v: [f32; 3]) -> Vector3 {
    Vector3::new(v[0], v[1], v[2])
}

fn flat_forward_or_default(fwd: Vector3) -> Vector3 {
    let flat = Vector3::new(fwd.x, 0.0, fwd.z);
    if flat.length_squared() > 1e-4 && flat.is_finite() {
        flat.normalized()
    } else {
        Vector3::FORWARD
    }
}

fn safe_dir_or(delta: Vector3, fallback: Vector3) -> Vector3 {
    let flat = Vector3::new(delta.x, 0.0, delta.z);
    if flat.length_squared() > 1e-4 && flat.is_finite() {
        flat.normalized()
    } else {
        fallback
    }
}

fn target_world_pos(target: TrackedTarget, props: &PropWorld, npcs: &NpcWorld) -> Option<Vector3> {
    match target {
        TrackedTarget::Prop(rid) => props.prop_pos_by_rid_id(rid),
        TrackedTarget::Npc(id) => npcs.npc_current_pos(id),
    }
}

fn pick_closer_target(
    origin: Vector3,
    npc_id: Option<u64>,
    prop_rid: Option<u64>,
    props: &PropWorld,
    npcs: &NpcWorld,
) -> Option<TrackedTarget> {
    match (npc_id, prop_rid) {
        (Some(nid), Some(pid)) => {
            let nd = npcs
                .npc_current_pos(nid)
                .map_or(f32::INFINITY, |p| (p - origin).length_squared());
            let pd = props
                .prop_pos_by_rid_id(pid)
                .map_or(f32::INFINITY, |p| (p - origin).length_squared());
            if nd <= pd {
                Some(TrackedTarget::Npc(nid))
            } else {
                Some(TrackedTarget::Prop(pid))
            }
        }
        (Some(nid), None) => Some(TrackedTarget::Npc(nid)),
        (None, Some(pid)) => Some(TrackedTarget::Prop(pid)),
        (None, None) => None,
    }
}

fn apply_ferret_velocity(ferret: &mut FerretAgent, vel: Vector3) {
    let clamped = arr_to_vec3(clamp_vec3_len(
        [vel.x, vel.y, vel.z],
        ABILITY_MAX_FERRET_SPEED_MPS,
    ));
    if ferret.is_ragdolled() {
        ferret.apply_ragdoll_launch(clamped);
    } else {
        ferret.velocity = clamped;
        if ferret.body.is_instance_valid() {
            ferret.body.set_velocity(clamped);
        }
    }
}

fn relocate_ferret_preserving_abilities(ferret: &mut FerretAgent, dest: Vector3, new_vel: Vector3) {
    if !dest.is_finite() {
        return;
    }
    if ferret.is_ragdolled() {
        ferret.recover_from_ragdoll();
    }
    let clamped = if new_vel.is_finite() {
        arr_to_vec3(clamp_vec3_len(
            [new_vel.x, new_vel.y, new_vel.z],
            ABILITY_MAX_FERRET_SPEED_MPS,
        ))
    } else {
        Vector3::ZERO
    };
    ferret.velocity = clamped;
    if ferret.body.is_instance_valid() && ferret.body.is_inside_tree() {
        ferret.body.set_global_position(dest);
        ferret.body.set_velocity(clamped);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meatball_bounce_respects_floor_restitution_and_nan_guards() {
        let (y, vy, bounced) = step_meatball_bounce_y(1.0, -8.0, 0.5, 0.6, 0.1);
        assert!(bounced, "falling meatball hitting floor must bounce");
        assert!(
            (y - 1.1).abs() < 1e-4,
            "expected resting height 1.1, got {y}"
        );
        assert!(
            vy > 4.0 && vy < 10.0,
            "expected damped upward bounce vel, got {vy}"
        );

        let (ny, nvy, nb) = step_meatball_bounce_y(f32::NAN, -5.0, 2.0, 0.6, 0.1);
        assert!(!nb && nvy == 0.0 && (ny - 2.0).abs() < 1e-4);
    }

    #[test]
    fn jump_pad_trigger_checks_horizontal_radius_and_vertical_band() {
        assert!(is_within_jump_pad_trigger(
            [0.0, 5.0, 0.0],
            [1.0, 5.4, 0.8],
            1.65
        ));
        assert!(!is_within_jump_pad_trigger(
            [0.0, 5.0, 0.0],
            [3.0, 5.1, 0.0],
            1.65
        ));
        assert!(!is_within_jump_pad_trigger(
            [0.0, 5.0, 0.0],
            [0.2, 8.5, 0.2],
            1.65
        ));
        assert!(!is_within_jump_pad_trigger(
            [0.0, 5.0, 0.0],
            [f32::NAN, 5.0, 0.0],
            1.65
        ));
    }

    #[test]
    fn kazoo_extension_peaks_mid_duration_and_stays_clamped() {
        let start = compute_kazoo_extension_m(0.45, 0.45, 6.5);
        let peak = compute_kazoo_extension_m(0.45 * 0.65, 0.45, 6.5);
        let end = compute_kazoo_extension_m(0.0, 0.45, 6.5);
        assert!((0.4..1.0).contains(&start));
        assert!(peak > 6.0 && peak <= 6.51);
        assert_eq!(end, 0.0);
        assert_eq!(compute_kazoo_extension_m(f32::NAN, 0.45, 6.5), 0.0);
    }

    #[test]
    fn pocket_void_belch_vel_fans_out_and_respects_speed_ceiling() {
        let left = compute_pocket_void_belch_vel([0.0, 0.0, 1.0], 0, 5, 28.0);
        let mid = compute_pocket_void_belch_vel([0.0, 0.0, 1.0], 2, 5, 28.0);
        let right = compute_pocket_void_belch_vel([0.0, 0.0, 1.0], 4, 5, 28.0);
        assert!(
            left[0] > 0.0 && right[0] < 0.0,
            "expected opposite lateral fan: {left:?} vs {right:?}"
        );
        assert!(mid[2] > 20.0 && mid[1] > 5.0);
        for v in [left, mid, right] {
            let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!(speed <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-3);
        }
    }

    #[test]
    fn safe_swap_ferret_dest_enforces_radial_and_vertical_clearance() {
        // Point-blank swap target (0.3 m away): ferret must stay >= SWAP_MIN_RADIAL_CLEARANCE_M
        // clear of the swapped body placed at ferret_pos and lift vertically above ground/target.
        let close = compute_safe_swap_ferret_dest(
            [10.0, 5.0, 10.0],
            [10.3, 5.2, 10.0],
            [1.0, 0.0, 0.0],
            5.0,
        );
        let close_sep = (close[0] - 10.0).hypot(close[2] - 10.0);
        assert!(
            close_sep >= SWAP_MIN_RADIAL_CLEARANCE_M - 1e-4,
            "expected >= {SWAP_MIN_RADIAL_CLEARANCE_M} m separation, got {close_sep}"
        );
        assert!(close[1] >= 5.85 - 1e-4, "expected safe vertical lift, got {}", close[1]);

        // Distant swap target (6 m away): backs off slightly along approach vector and lifts Y.
        let far = compute_safe_swap_ferret_dest(
            [0.0, 2.0, 0.0],
            [0.0, 2.4, 6.0],
            [0.0, 0.0, 1.0],
            2.0,
        );
        assert!(
            (far[2] - (6.0 - SWAP_WALL_BACKOFF_M)).abs() < 1e-4,
            "expected slight backoff along approach vector, got {far:?}"
        );
        assert!(far[1] >= 2.4 + SWAP_VERTICAL_LIFT_M - 1e-4);

        // Non-finite inputs must always produce finite coordinates.
        let nan_dest = compute_safe_swap_ferret_dest(
            [f32::NAN, 0.0, 0.0],
            [1.0, f32::INFINITY, 2.0],
            [0.0, 0.0, 1.0],
            f32::NAN,
        );
        assert!(nan_dest.iter().all(|c| c.is_finite()));
    }
}
