//! Zero-allocation pooled 3D world gizmos and 60 Hz Jolt physics controllers for all 25 Pack 4A
//! wearables (indices `100..125`: Pinball Bumper Crown, Stormcloud Beanie, Grand Domino Top Hat,
//! Gravity Juggler Jester, Cuckoo Clock Belfry, Subterranean Mole Helmet, Orbit-Strike Dish,
//! Mirror-Mime Marionette Cap, Twin-Blade Chopper Beanie, Mini Volcano Tiki Crown, Saturn-Ring
//! Kaleidoscope, Comic X-Ray Blueprint Specs, Bidding-War Auctioneer Specs, Submarine Periscope
//! Torpedo, Retro 3D Anaglyph Glasses, Plasma Arc-Welder Mask, Zoom-Snipe Opera Anvil, Suds-Foam
//! Firehose Beard, Pied-Piper Hypno-Swirl Parade, Tactical Thermal Recon NVGs, Acrobat Seesaw
//! Launcher, Factory Conveyor Dispenser, Pop-Up Chrome Toaster Pack, Turbo Stunt-Kite Parasail,
//! and Dual-Post Zipline Spool).
//!
//! All nodes, meshes, and materials are pre-allocated once at startup exclusively from shared
//! [`MeshCache`], [`MaterialPalette`], and [`VfxShaderPalette`] — zero runtime heap allocations,
//! zero inline materials/meshes, zero `let _ =`, panic-free FFI, and full `TimeFreeze` support.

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
    ABILITY_ARC_WELDER_MAX_WELDED, ABILITY_CONVEYOR_MAX_LIVE, ABILITY_DOMINO_COUNT,
    ABILITY_FOAM_MOUND_COUNT, ABILITY_JUGGLER_MAX_TARGETS, ABILITY_MAX_FERRET_SPEED_MPS,
    ABILITY_MAX_PROP_IMPULSE_MPS, ABILITY_PARADE_MAX_MARCHERS, ABILITY_PINBALL_BUMPER_MAX_LIVE,
    ABILITY_PUPPETEER_MAX_PUPPETS, ABILITY_SEESAW_MAX_LIVE, ABILITY_THERMAL_NVG_MAX_TARGETS,
    ABILITY_VOLCANO_MORTAR_COUNT, AbilityActivation, AbilityEffectKind, AbilityTickOutcome,
    compute_domino_arc_transforms, compute_heli_hover_vel, compute_juggler_figure8_pos,
    compute_pinball_bumper_offsets, compute_saturn_ring_vel, compute_seesaw_launch_vel,
    compute_volcano_mortar_velocities, compute_zipline_point,
};
use crate::world::landmarks::LandmarkId;
use crate::world::map::IslandMap;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{ArrayMesh, MeshInstance3D, Node3D, ShaderMaterial, StandardMaterial3D};
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

const BUMPER_POOL_CAP: usize = ABILITY_PINBALL_BUMPER_MAX_LIVE;
const DOMINO_POOL_CAP: usize = ABILITY_DOMINO_COUNT;
const JUGGLER_POOL_CAP: usize = ABILITY_JUGGLER_MAX_TARGETS;
const PUPPETEER_POOL_CAP: usize = ABILITY_PUPPETEER_MAX_PUPPETS;
const VOLCANO_POOL_CAP: usize = ABILITY_VOLCANO_MORTAR_COUNT;
const SATURN_TARGET_CAP: usize = 8;
const XRAY_TREASURE_CAP: usize = 4;
const ANAGLYPH_TARGET_CAP: usize = 6;
const WELDER_POOL_CAP: usize = ABILITY_ARC_WELDER_MAX_WELDED;
const FOAM_POOL_CAP: usize = ABILITY_FOAM_MOUND_COUNT;
const PARADE_TRAIL_CAP: usize = 64;
const PARADE_MARCHER_CAP: usize = ABILITY_PARADE_MAX_MARCHERS;
const THERMAL_DART_CAP: usize = ABILITY_THERMAL_NVG_MAX_TARGETS;
const SEESAW_POOL_CAP: usize = ABILITY_SEESAW_MAX_LIVE;
const CONVEYOR_POOL_CAP: usize = ABILITY_CONVEYOR_MAX_LIVE;
const TOAST_SLICE_CAP: usize = 2;

const PACK4A_PULSE_INTERVAL_SECS: f32 = 0.14;
const MAX_RAGDOLL_VOICES_PER_BURST: usize = 2;
const RAGDOLL_POOL_SOFT_CAP: usize = 20;
const MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO: usize = 4;
const FULL_SPHERE_COS: f32 = -1.01;
const MAGMA_GRAVITY_MPS2: f32 = 17.5;
const ANVIL_GRAVITY_MPS2: f32 = 42.0;
const TREASURE_GRAVITY_MPS2: f32 = 16.0;
const FOAM_INFLATE_SECS: f32 = 1.4;
const ZIPLINE_POST_HEIGHT_M: f32 = 2.4;
const ZIPLINE_GRAB_RADIUS_M: f32 = 2.1;
const ZIPLINE_MOUNT_COOLDOWN_SECS: f32 = 0.85;
const TOAST_LIFETIME_SECS: f32 = 1.6;
const JUGGLER_HOVER_GAIN: f32 = 14.0;
const SATURN_HOVER_GAIN: f32 = 11.5;
const PUPPETEER_HOVER_GAIN: f32 = 10.5;
const PARADE_HOVER_GAIN: f32 = 8.5;
const WELDER_HOVER_GAIN: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackedTarget {
    Prop(u64),
    Npc(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MagmaStage {
    Inactive,
    Flying,
    Puddle,
}

struct PinballBumperSlot {
    node: Gd<Node3D>,
    cap_mesh: Gd<MeshInstance3D>,
    ring_mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    radius_m: f32,
    ricochet_speed_mps: f32,
    remaining_secs: f32,
    pulse_secs: f32,
    ferret_cd_secs: f32,
    world_cd_secs: f32,
    ding_chain: u8,
    spawn_order: u64,
}

struct DominoSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    fwd: Vector3,
    yaw_rad: f32,
    tilt_rad: f32,
    falling: bool,
    fallen: bool,
    triggered_next: bool,
    remaining_secs: f32,
}

struct MagmaMortarSlot {
    boulder_mesh: Gd<MeshInstance3D>,
    puddle_mesh: Gd<MeshInstance3D>,
    stage: MagmaStage,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    puddle_radius_m: f32,
    puddle_lifetime_secs: f32,
    hop_impulse_mps: f32,
    hop_cd_secs: f32,
}

struct TreasurePopSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
}

struct FoamHillSlot {
    mesh: Gd<MeshInstance3D>,
    active: bool,
    pos: Vector3,
    age_secs: f32,
    lifetime_secs: f32,
    start_radius_m: f32,
    max_radius_m: f32,
    bounce_power_mps: f32,
    ferret_cd_secs: f32,
    world_cd_secs: f32,
    spawn_order: u64,
}

struct ThermalDartSlot {
    lock_diamond: Gd<MeshInstance3D>,
    dart_mesh: Gd<MeshInstance3D>,
    active: bool,
    target: Option<TrackedTarget>,
    fallback_pos: Vector3,
    pos: Vector3,
    vel: Vector3,
    launch_delay_secs: f32,
    launched: bool,
    remaining_secs: f32,
    dart_speed_mps: f32,
    dart_power_mps: f32,
}

struct SeesawSlot {
    node: Gd<Node3D>,
    plank_pivot: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    fwd: Vector3,
    plank_length_m: f32,
    remaining_secs: f32,
    tilt_rad: f32,
    target_tilt_rad: f32,
    launch_cd_secs: f32,
    spawn_order: u64,
}

struct ConveyorSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    fwd: Vector3,
    length_m: f32,
    width_m: f32,
    speed_mps: f32,
    remaining_secs: f32,
    hum_accum_secs: f32,
    spawn_order: u64,
}

struct ToastSliceSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    spin_rad: f32,
    power_mps: f32,
    hit_cd_secs: f32,
}

// ---------------------------------------------------------------------------
// Pure-Rust Pack 4A gizmo math helpers (zero-alloc, NaN-safe, unit-tested)
// ---------------------------------------------------------------------------

/// Compute clamped hyper-ricochet velocity off a pinball bumper, steering toward `next_bumper_m`
/// when another live bumper exists or bouncing radially outward otherwise.
pub fn compute_bumper_ricochet_vel(
    bumper_pos_m: [f32; 3],
    target_pos_m: [f32; 3],
    next_bumper_m: Option<[f32; 3]>,
    ricochet_speed_mps: f32,
    speed_cap_mps: f32,
) -> [f32; 3] {
    let cap = if speed_cap_mps.is_finite() {
        speed_cap_mps.clamp(6.0, ABILITY_MAX_PROP_IMPULSE_MPS)
    } else {
        ABILITY_MAX_FERRET_SPEED_MPS
    };
    let speed = if ricochet_speed_mps.is_finite() {
        ricochet_speed_mps.clamp(6.0, cap)
    } else {
        22.0
    };
    let raw_dir = if let Some(next_b) = next_bumper_m {
        [
            next_b[0] - target_pos_m[0],
            0.0,
            next_b[2] - target_pos_m[2],
        ]
    } else {
        [
            target_pos_m[0] - bumper_pos_m[0],
            0.0,
            target_pos_m[2] - bumper_pos_m[2],
        ]
    };
    let lsq = raw_dir[0] * raw_dir[0] + raw_dir[2] * raw_dir[2];
    let (dx, dz) = if lsq > 1e-4 && lsq.is_finite() {
        let inv = lsq.sqrt().recip();
        (raw_dir[0] * inv, raw_dir[2] * inv)
    } else {
        (0.0, 1.0)
    };
    clamp_vec3_len([dx * speed, 7.2, dz * speed], cap)
}

/// Oriented horizontal + vertical bounds check determining whether `point_m` stands on a deployed
/// motorized conveyor strip centered at `center_m` facing `fwd_xz`.
pub fn is_on_conveyor_strip(
    center_m: [f32; 3],
    fwd_xz: [f32; 2],
    length_m: f32,
    width_m: f32,
    point_m: [f32; 3],
) -> bool {
    if !length_m.is_finite()
        || !width_m.is_finite()
        || length_m <= 0.0
        || width_m <= 0.0
        || !point_m[0].is_finite()
        || !point_m[1].is_finite()
        || !point_m[2].is_finite()
    {
        return false;
    }
    let flsq = fwd_xz[0] * fwd_xz[0] + fwd_xz[1] * fwd_xz[1];
    if flsq < 1e-6 || !flsq.is_finite() {
        return false;
    }
    let inv = flsq.sqrt().recip();
    let fx = fwd_xz[0] * inv;
    let fz = fwd_xz[1] * inv;
    let rx = -fz;
    let rz = fx;
    let dx = point_m[0] - center_m[0];
    let dy = point_m[1] - center_m[1];
    let dz = point_m[2] - center_m[2];
    if dy < -0.65 || dy > 1.75 {
        return false;
    }
    let along = dx * fx + dz * fz;
    let across = dx * rx + dz * rz;
    along.abs() <= length_m * 0.5 && across.abs() <= width_m * 0.5
}

/// Smoothly inflate a `SudsFoamBeard` soap mound radius from `start_radius_m` to `max_radius_m`
/// over `FOAM_INFLATE_SECS`, then softly taper down in its final `0.8 s`.
pub fn compute_foam_hill_radius(
    age_secs: f32,
    lifetime_secs: f32,
    start_radius_m: f32,
    max_radius_m: f32,
) -> f32 {
    if !age_secs.is_finite()
        || !lifetime_secs.is_finite()
        || !start_radius_m.is_finite()
        || !max_radius_m.is_finite()
        || lifetime_secs <= 0.0
        || age_secs < 0.0
        || age_secs >= lifetime_secs
    {
        return 0.0;
    }
    let start_r = start_radius_m.clamp(0.1, 2.5);
    let max_r = max_radius_m.clamp(start_r, 3.5);
    let t_in = (age_secs / FOAM_INFLATE_SECS).clamp(0.0, 1.0);
    let eased_in = t_in * (2.0 - t_in);
    let rem = (lifetime_secs - age_secs).max(0.0);
    let t_out = (rem / 0.8).clamp(0.0, 1.0);
    (start_r + (max_r - start_r) * eased_in) * (0.25 + 0.75 * t_out)
}

/// Push a world position into the fixed 64-slot zero-allocation parade breadcrumb ring buffer.
pub fn push_parade_breadcrumb(
    trail: &mut [[f32; 3]; PARADE_TRAIL_CAP],
    head: &mut usize,
    len: &mut usize,
    pos_m: [f32; 3],
) {
    if !pos_m[0].is_finite() || !pos_m[1].is_finite() || !pos_m[2].is_finite() {
        return;
    }
    let idx = *head % PARADE_TRAIL_CAP;
    trail[idx] = pos_m;
    *head = (idx + 1) % PARADE_TRAIL_CAP;
    if *len < PARADE_TRAIL_CAP {
        *len += 1;
    }
}

/// Sample `steps_back` historical breadcrumb entries behind the latest recorded ferret position.
pub fn sample_parade_breadcrumb(
    trail: &[[f32; 3]; PARADE_TRAIL_CAP],
    head: usize,
    len: usize,
    steps_back: usize,
    fallback_m: [f32; 3],
) -> [f32; 3] {
    if len == 0 {
        return fallback_m;
    }
    let clamped_back = steps_back.min(len.saturating_sub(1));
    let latest = (head + PARADE_TRAIL_CAP - 1) % PARADE_TRAIL_CAP;
    let idx = (latest + PARADE_TRAIL_CAP - clamped_back) % PARADE_TRAIL_CAP;
    trail[idx]
}

// ---------------------------------------------------------------------------
// Pack4AWorldGizmos controller
// ---------------------------------------------------------------------------

/// Lazily-initialized 60 Hz world-gizmo controller for all 25 Pack 4A wearables (`100..125`).
///
/// Allocates zero Godot nodes at startup; the pooled rig mounts on first Pack 4A activation.
pub struct Pack4AWorldGizmos {
    parent: Gd<Node3D>,
    mats: Rc<MaterialPalette>,
    mesh_cache: Rc<MeshCache>,
    vfx_shaders: Rc<VfxShaderPalette>,
    inner: Option<Box<Pack4AWorldGizmosInner>>,
}

impl Pack4AWorldGizmos {
    /// Create a lightweight lazy handle for Pack 4A world gizmos under `parent` (zero boot nodes).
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

    fn ensure_init(&mut self) -> Option<&mut Pack4AWorldGizmosInner> {
        if self.inner.is_none() {
            if !self.parent.is_instance_valid() || !self.parent.is_inside_tree() {
                return None;
            }
            self.inner = Some(Box::new(Pack4AWorldGizmosInner::new(
                &mut self.parent,
                &self.mats,
                &self.mesh_cache,
                &self.vfx_shaders,
            )));
        }
        self.inner.as_deref_mut()
    }

    /// Number of currently live arcade pinball bumpers (`0..=6`).
    pub fn pinball_bumpers_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.pinball_bumpers_live())
    }

    /// Whether the autonomous roaming mini thunderhead is currently active.
    pub fn stormcloud_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.stormcloud_active())
    }

    /// Number of currently standing or cascading giant dominoes (`0..=8`).
    pub fn dominoes_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.dominoes_live())
    }

    /// Number of props/NPCs currently aloft in `JugglerJesterCap`'s figure-8 orbit (`0..=3`).
    pub fn juggler_held(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.juggler_held())
    }

    /// Whether the planted chalet cuckoo clock tower is actively punching.
    pub fn cuckoo_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.cuckoo_active())
    }

    /// Whether the orbital ion strike beacon or sky-laser column is currently active.
    pub fn orbital_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.orbital_active())
    }

    /// Number of targets currently orbiting inside `KaleidoscopeGoggles`'s twin Saturn rings.
    pub fn saturn_held(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.saturn_held())
    }

    /// Whether `PeriscopeVisor`'s homing clockwork torpedo is actively skimming.
    pub fn torpedo_active(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.torpedo_active())
    }

    /// Number of props currently fused inside `ArcWelderMask`'s rigid sculpture cluster (`0..=5`).
    pub fn welded_count(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.welded_count())
    }

    /// Number of currently live expanding `SudsFoamBeard` soap-foam hills (`0..=6`).
    pub fn foam_hills_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.foam_hills_live())
    }

    /// Number of currently deployed `SeesawPlankPack` fulcrum seesaws (`0..=2`).
    pub fn seesaws_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.seesaws_live())
    }

    /// Number of currently deployed `ConveyorBeltPack` motorized strips (`0..=2`).
    pub fn conveyors_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.conveyors_live())
    }

    /// Whether `ZiplineSpoolPack` currently spans a rideable cable between Post A and Post B.
    pub fn zipline_linked(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.zipline_linked())
    }

    /// Immediately clear and hide all pooled Pack 4A gizmos (e.g. on teleport or respawn).
    pub fn reset(&mut self) {
        if let Some(inner) = self.inner.as_deref_mut() {
            inner.reset();
        }
    }

    /// Free the pooled container node cleanly on `exit_tree` (zero orphan nodes).
    pub fn shutdown(&mut self) {
        if let Some(mut inner) = self.inner.take() {
            inner.shutdown();
        }
    }

    /// Execute any Pack 4A [`AbilityEffectKind`] (`100..125` + `JugglerSpikeEarly` /
    /// `ZiplineAnchorPostB`), returning `true` when handled.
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

    /// Advance every live Pack 4A gizmo by one fixed physics step (`dt`), respecting `TimeFreeze`.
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

/// Complete pooled 60 Hz world-gizmo controller for all 25 Pack 4A wearables (`100..125`).
struct Pack4AWorldGizmosInner {
    root: Gd<Node3D>,
    // 100 PinballBumperCrown
    bumpers: [PinballBumperSlot; BUMPER_POOL_CAP],
    // 101 StormcloudBeanie
    stormcloud_node: Gd<Node3D>,
    stormcloud_active_local: bool,
    stormcloud_pos: Vector3,
    stormcloud_dir: Vector3,
    stormcloud_remaining_secs: f32,
    stormcloud_drift_mps: f32,
    stormcloud_zap_radius_m: f32,
    stormcloud_zap_interval_secs: f32,
    stormcloud_zap_accum_secs: f32,
    stormcloud_zap_power_mps: f32,
    stormcloud_rain_accum_secs: f32,
    // 102 DominoTopHat
    dominoes: [DominoSlot; DOMINO_POOL_CAP],
    domino_finale_radius_m: f32,
    domino_finale_power_mps: f32,
    domino_finale_fired: bool,
    // 103 JugglerJesterCap
    juggler_targets: [Option<TrackedTarget>; JUGGLER_POOL_CAP],
    juggler_orbs: [Gd<MeshInstance3D>; JUGGLER_POOL_CAP],
    juggler_active_local: bool,
    juggler_spike_speed_mps: f32,
    // 104 CuckooClockHelm
    cuckoo_tower: Gd<Node3D>,
    cuckoo_spring_bar: Gd<MeshInstance3D>,
    cuckoo_bird: Gd<MeshInstance3D>,
    cuckoo_active_local: bool,
    cuckoo_pos: Vector3,
    cuckoo_dir: Vector3,
    cuckoo_elapsed_secs: f32,
    cuckoo_duration_secs: f32,
    cuckoo_beat_interval_secs: f32,
    cuckoo_beat_count: usize,
    cuckoo_beats_fired: usize,
    cuckoo_punch_anim_secs: f32,
    cuckoo_punch_reach_m: f32,
    cuckoo_punch_power_mps: f32,
    cuckoo_gong_radius_m: f32,
    cuckoo_gong_power_mps: f32,
    // 105 MoleMinerHelmet
    mole_mound: Gd<Node3D>,
    mole_ring: Gd<MeshInstance3D>,
    mole_geyser_radius_m: f32,
    mole_geyser_up_mps: f32,
    mole_geyser_out_mps: f32,
    mole_dust_accum_secs: f32,
    // 106 OrbitalDishBeanie
    orbital_beacon_ring: Gd<MeshInstance3D>,
    orbital_cross_a: Gd<MeshInstance3D>,
    orbital_cross_b: Gd<MeshInstance3D>,
    orbital_sky_beam: Gd<MeshInstance3D>,
    orbital_locking_local: bool,
    orbital_beam_timer_secs: f32,
    orbital_target_pos: Vector3,
    orbital_lock_total_secs: f32,
    orbital_lock_elapsed_secs: f32,
    orbital_lure_radius_m: f32,
    orbital_beam_height_m: f32,
    orbital_beam_radius_m: f32,
    orbital_blast_power_mps: f32,
    // 107 PuppeteerBeret
    puppeteer_cross: Gd<Node3D>,
    puppeteer_cords: [Gd<MeshInstance3D>; PUPPETEER_POOL_CAP],
    puppeteer_targets: [Option<u64>; PUPPETEER_POOL_CAP],
    puppeteer_active_local: bool,
    puppeteer_prev_ferret_pos: Vector3,
    puppeteer_release_pop_mps: f32,
    // 108 ChopperBeanie
    heli_downwash_ring: Gd<MeshInstance3D>,
    heli_rotor_accum_secs: f32,
    heli_downwash_radius_m: f32,
    heli_downwash_power_mps: f32,
    // 109 VolcanoTikiCrown
    magma_mortars: [MagmaMortarSlot; VOLCANO_POOL_CAP],
    // 110 KaleidoscopeGoggles
    saturn_inner_ring: Gd<MeshInstance3D>,
    saturn_outer_ring: Gd<MeshInstance3D>,
    saturn_targets: [Option<(TrackedTarget, bool)>; SATURN_TARGET_CAP],
    saturn_active_local: bool,
    saturn_slingshot_power_mps: f32,
    // 111 XRayBlueprintSpecs
    xray_cone: Gd<MeshInstance3D>,
    xray_timer_secs: f32,
    xray_treasures: [TreasurePopSlot; XRAY_TREASURE_CAP],
    // 112 AuctioneerMonocle
    auction_spotlight: Gd<MeshInstance3D>,
    auction_ring: Gd<MeshInstance3D>,
    auction_gavel: Gd<Node3D>,
    auction_gavel_timer_secs: f32,
    auction_target: Option<TrackedTarget>,
    auction_pos: Vector3,
    auction_attract_radius_m: f32,
    auction_blast_radius_m: f32,
    auction_blast_power_mps: f32,
    // 113 PeriscopeVisor
    torpedo_node: Gd<Node3D>,
    torpedo_active_local: bool,
    torpedo_pos: Vector3,
    torpedo_dir: Vector3,
    torpedo_traveled_m: f32,
    torpedo_max_range_m: f32,
    torpedo_speed_mps: f32,
    torpedo_turn_rate_rad_s: f32,
    torpedo_spout_radius_m: f32,
    torpedo_spout_up_mps: f32,
    torpedo_wake_accum_secs: f32,
    // 114 Cinema3DGlasses
    anaglyph_targets: [Option<TrackedTarget>; ANAGLYPH_TARGET_CAP],
    anaglyph_red_echoes: [Gd<MeshInstance3D>; ANAGLYPH_TARGET_CAP],
    anaglyph_cyan_echoes: [Gd<MeshInstance3D>; ANAGLYPH_TARGET_CAP],
    anaglyph_active_local: bool,
    anaglyph_split_offset_m: f32,
    anaglyph_snap_up_mps: f32,
    anaglyph_snap_out_mps: f32,
    // 115 ArcWelderMask
    welded_props: [Option<(u64, Vector3)>; WELDER_POOL_CAP],
    weld_bars: [Gd<MeshInstance3D>; WELDER_POOL_CAP - 1],
    weld_timer_secs: f32,
    weld_spin_rad: f32,
    weld_spin_rate_rad_s: f32,
    weld_spin_impulse_mps: f32,
    // 116 OperaSniperGlasses
    anvil_node: Gd<Node3D>,
    anvil_reticle: Gd<MeshInstance3D>,
    anvil_sight_beam: Gd<MeshInstance3D>,
    anvil_active_local: bool,
    anvil_pos: Vector3,
    anvil_target_ground: Vector3,
    anvil_vel_y: f32,
    anvil_impact_radius_m: f32,
    anvil_impact_power_mps: f32,
    anvil_sight_timer_secs: f32,
    // 117 SudsFoamBeard
    foam_hills: [FoamHillSlot; FOAM_POOL_CAP],
    // 118 HypnoParadeSpecs
    parade_trail: [[f32; 3]; PARADE_TRAIL_CAP],
    parade_trail_head: usize,
    parade_trail_len: usize,
    parade_marchers: [Option<u64>; PARADE_MARCHER_CAP],
    parade_rings: [Gd<MeshInstance3D>; PARADE_MARCHER_CAP],
    parade_active_local: bool,
    parade_starburst_power_mps: f32,
    parade_sample_accum_secs: f32,
    // 119 ThermalLockNvgs
    thermal_darts: [ThermalDartSlot; THERMAL_DART_CAP],
    // 120 SeesawPlankPack
    seesaws: [SeesawSlot; SEESAW_POOL_CAP],
    // 121 ConveyorBeltPack
    conveyors: [ConveyorSlot; CONVEYOR_POOL_CAP],
    // 122 ChromeToasterPack
    toaster_glow_ring: Gd<MeshInstance3D>,
    toast_slices: [ToastSliceSlot; TOAST_SLICE_CAP],
    toaster_toast_speed_mps: f32,
    toaster_toast_power_mps: f32,
    toaster_ferret_pop_y_mps: f32,
    // 123 StuntKitePack
    kite_node: Gd<Node3D>,
    kite_tether: Gd<MeshInstance3D>,
    kite_tail_orb: Gd<MeshInstance3D>,
    kite_active_local: bool,
    kite_altitude_m: f32,
    kite_pull_speed_mps: f32,
    kite_tail_reach_m: f32,
    kite_clothesline_mps: f32,
    // 124 ZiplineSpoolPack
    zipline_post_a: Gd<Node3D>,
    zipline_post_b: Gd<Node3D>,
    zipline_cable: Gd<MeshInstance3D>,
    zipline_pulley: Gd<MeshInstance3D>,
    zipline_post_a_placed: bool,
    zipline_linked_local: bool,
    zipline_pos_a: Vector3,
    zipline_pos_b: Vector3,
    zipline_remaining_secs: f32,
    zipline_max_span_m: f32,
    zipline_speed_mps: f32,
    zipline_ride_active: bool,
    zipline_ride_t: f32,
    zipline_ride_dir: f32,
    zipline_ride_cd_secs: f32,
    zipline_afterimage_accum_secs: f32,
    // Timers & zero-alloc scratch buffers
    pulse_accum_secs: f32,
    vfx_time_secs: f32,
    next_spawn_order: u64,
    scratch_props: Vec<u64>,
    scratch_npcs: Vec<u64>,
    scratch_prop_poses: Vec<(u64, Vector3)>,
    scratch_npc_poses: Vec<(u64, Vector3)>,
    scratch_npc_hits: Vec<(Option<LandmarkId>, bool)>,
}

impl Pack4AWorldGizmosInner {
    /// Allocate and mount all pooled Pack 4A world gizmos on first Pack 4A trigger.
    fn new(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("Pack4AWorldGizmos");
        parent.add_child(&root);

        // 100 PinballBumperCrown: 6 pooled neon arcade bumpers.
        let bumper_rings = [
            &vfx_shaders.ring_cyan,
            &vfx_shaders.ring_purple,
            &vfx_shaders.ring_gold,
            &vfx_shaders.ring_red,
            &vfx_shaders.ring_lime,
            &vfx_shaders.ring_disco_rainbow,
        ];
        let bumper_caps = [
            &mats.cup_red,
            &mats.crystal_cyan,
            &mats.hard_hat_yellow,
            &mats.shopper_pink,
            &mats.musician_purple,
            &mats.trampoline_blue,
        ];
        let bumpers = std::array::from_fn(|i| {
            let (node, cap_mesh, ring_mesh) = build_pinball_bumper_node(
                i,
                mats,
                mesh_cache,
                bumper_caps[i % bumper_caps.len()],
                bumper_rings[i % bumper_rings.len()],
            );
            root.add_child(&node);
            PinballBumperSlot {
                node,
                cap_mesh,
                ring_mesh,
                active: false,
                pos: Vector3::ZERO,
                radius_m: 1.25,
                ricochet_speed_mps: 25.0,
                remaining_secs: 0.0,
                pulse_secs: 0.0,
                ferret_cd_secs: 0.0,
                world_cd_secs: 0.0,
                ding_chain: 0,
                spawn_order: 0,
            }
        });

        // 101 StormcloudBeanie: autonomous drifting stormcloud cluster.
        let stormcloud_node = build_stormcloud_node(mats, mesh_cache, vfx_shaders);
        root.add_child(&stormcloud_node);

        // 102 DominoTopHat: 8 giant 2.0 m glossy dominoes (#7 is golden mega-domino).
        let dominoes = std::array::from_fn(|i| {
            let node = build_domino_node(i, i + 1 == DOMINO_POOL_CAP, mats, mesh_cache);
            root.add_child(&node);
            DominoSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                fwd: Vector3::FORWARD,
                yaw_rad: 0.0,
                tilt_rad: 0.0,
                falling: false,
                fallen: false,
                triggered_next: false,
                remaining_secs: 0.0,
            }
        });

        // 103 JugglerJesterCap: 3 glowing figure-8 orbit halos.
        let juggler_orbs = std::array::from_fn(|i| {
            let mat = match i % 3 {
                0 => &vfx_shaders.dome_katamari_pink,
                1 => &vfx_shaders.dome_zero_g_cyan,
                _ => &vfx_shaders.dome_horizon_violet,
            };
            make_shader_mesh(
                &mut root,
                &format!("JugglerOrbitHalo_{i}"),
                &mesh_cache.sphere_12x6,
                mat,
            )
        });

        // 104 CuckooClockHelm: chalet clock tower + telescoping spring cuckoo punch.
        let cuckoo_tower = build_cuckoo_tower_node(mats, mesh_cache);
        root.add_child(&cuckoo_tower);
        let cuckoo_spring_bar = make_vfx_mesh(
            &mut root,
            "CuckooSpringBar",
            &mesh_cache.cyl_8,
            &mats.brass_trim,
        );
        let cuckoo_bird = make_vfx_mesh(
            &mut root,
            "CuckooBirdHead",
            &mesh_cache.sphere_12x6,
            &mats.gold,
        );

        // 105 MoleMinerHelmet: raised dirt mound fin + gold turf ring.
        let mole_mound = build_mole_mound_node(mats, mesh_cache);
        root.add_child(&mole_mound);
        let mole_ring = make_shader_mesh(
            &mut root,
            "MoleBurrowRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );

        // 106 OrbitalDishBeanie: shrinking target cross-hair + 35 m orbital ion beam.
        let orbital_beacon_ring = make_shader_mesh(
            &mut root,
            "OrbitalBeaconRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );
        let orbital_cross_a = make_shader_mesh(
            &mut root,
            "OrbitalCrossA",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_lightning_cyan,
        );
        let orbital_cross_b = make_shader_mesh(
            &mut root,
            "OrbitalCrossB",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_lightning_cyan,
        );
        let orbital_sky_beam = make_shader_mesh(
            &mut root,
            "OrbitalIonSkyBeam",
            &mesh_cache.cyl_12,
            &vfx_shaders.beam_lightning_cyan,
        );

        // 107 PuppeteerBeret: floating wooden marionette crossbar + 4 glowing cords.
        let puppeteer_cross = build_puppeteer_cross_node(mats, mesh_cache);
        root.add_child(&puppeteer_cross);
        let puppeteer_cords = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("PuppeteerCord_{i}"),
                &mesh_cache.cyl_8,
                &vfx_shaders.beam_psi_magenta,
            )
        });

        // 108 ChopperBeanie: ground rotor-downwash ring.
        let heli_downwash_ring = make_shader_mesh(
            &mut root,
            "ChopperDownwashRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );

        // 109 VolcanoTikiCrown: 6 parabolic molten magma boulders + sizzling lava puddles.
        let magma_mortars = std::array::from_fn(|i| MagmaMortarSlot {
            boulder_mesh: make_vfx_mesh(
                &mut root,
                &format!("VolcanoBoulder_{i}"),
                &mesh_cache.sphere_12x6,
                &mats.highway_orange,
            ),
            puddle_mesh: make_shader_mesh(
                &mut root,
                &format!("VolcanoPuddle_{i}"),
                &mesh_cache.torus_12x6,
                &vfx_shaders.ring_red,
            ),
            stage: MagmaStage::Inactive,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            remaining_secs: 0.0,
            puddle_radius_m: 2.3,
            puddle_lifetime_secs: 7.5,
            hop_impulse_mps: 16.5,
            hop_cd_secs: 0.0,
        });

        // 110 KaleidoscopeGoggles: inner CW cyan ring & outer CCW purple ring.
        let saturn_inner_ring = make_shader_mesh(
            &mut root,
            "SaturnInnerRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );
        let saturn_outer_ring = make_shader_mesh(
            &mut root,
            "SaturnOuterRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_purple,
        );

        // 111 XRayBlueprintSpecs: cyan-emerald scan wedge + 4 hidden bonus treasure pops.
        let xray_cone = make_shader_mesh(
            &mut root,
            "XRayScanCone",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_ufo_green,
        );
        let xray_treasures = std::array::from_fn(|i| TreasurePopSlot {
            mesh: make_vfx_mesh(
                &mut root,
                &format!("XRayTreasure_{i}"),
                if i % 2 == 0 {
                    &mesh_cache.golden_ferret_trophy
                } else {
                    &mesh_cache.sphere_12x6
                },
                if i % 2 == 0 {
                    &mats.hoard_glow
                } else {
                    &mats.crystal_cyan
                },
            ),
            active: false,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            remaining_secs: 0.0,
        });

        // 112 AuctioneerMonocle: golden spotlight cone, lot ring, and slamming giant gavel.
        let auction_spotlight = make_shader_mesh(
            &mut root,
            "AuctionSpotlight",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_tuba_gold,
        );
        let auction_ring = make_shader_mesh(
            &mut root,
            "AuctionLotRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );
        let auction_gavel = build_auction_gavel_node(mats, mesh_cache);
        root.add_child(&auction_gavel);

        // 113 PeriscopeVisor: homing brass clockwork torpedo.
        let torpedo_node = build_torpedo_node(mats, mesh_cache);
        root.add_child(&torpedo_node);

        // 114 Cinema3DGlasses: 6 red & 6 cyan offset stereoscopic ghost echoes.
        let anaglyph_red_echoes = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("AnaglyphRed_{i}"),
                &mesh_cache.sphere_12x6,
                &vfx_shaders.dome_katamari_pink,
            )
        });
        let anaglyph_cyan_echoes = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("AnaglyphCyan_{i}"),
                &mesh_cache.sphere_12x6,
                &vfx_shaders.dome_zero_g_cyan,
            )
        });

        // 115 ArcWelderMask: 4 glowing weld link bars connecting up to 5 props.
        let weld_bars = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("ArcWeldBar_{i}"),
                &mesh_cache.cyl_8,
                &vfx_shaders.beam_lightning_cyan,
            )
        });

        // 116 OperaSniperGlasses: 500 kg cartoon iron anvil, target reticle & sight beam.
        let anvil_node = build_cartoon_anvil_node(mats, mesh_cache);
        root.add_child(&anvil_node);
        let anvil_reticle = make_shader_mesh(
            &mut root,
            "AnvilDropReticle",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_red,
        );
        let anvil_sight_beam = make_shader_mesh(
            &mut root,
            "AnvilSightBeam",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_scanner_crimson,
        );

        // 117 SudsFoamBeard: 6 expanding iridescent soap-foam hills.
        let foam_hills = std::array::from_fn(|i| FoamHillSlot {
            mesh: make_shader_mesh(
                &mut root,
                &format!("FoamHill_{i}"),
                &mesh_cache.sphere_16x8,
                &vfx_shaders.dome_soap_iridescent,
            ),
            active: false,
            pos: Vector3::ZERO,
            age_secs: 0.0,
            lifetime_secs: 10.0,
            start_radius_m: 0.4,
            max_radius_m: 1.8,
            bounce_power_mps: 16.0,
            ferret_cd_secs: 0.0,
            world_cd_secs: 0.0,
            spawn_order: 0,
        });

        // 118 HypnoParadeSpecs: 6 swirling purple hypnotized marcher rings.
        let parade_rings = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("ParadeRing_{i}"),
                &mesh_cache.torus_12x6,
                &vfx_shaders.ring_purple,
            )
        });

        // 119 ThermalLockNvgs: 6 neon-green lock diamonds + curving homing micro-darts.
        let thermal_darts = std::array::from_fn(|i| ThermalDartSlot {
            lock_diamond: make_shader_mesh(
                &mut root,
                &format!("ThermalLock_{i}"),
                &mesh_cache.torus_12x6,
                &vfx_shaders.ring_lime,
            ),
            dart_mesh: make_shader_mesh(
                &mut root,
                &format!("ThermalDart_{i}"),
                &mesh_cache.cyl_8,
                &vfx_shaders.beam_shrink_emerald,
            ),
            active: false,
            target: None,
            fallback_pos: Vector3::ZERO,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            launch_delay_secs: 0.0,
            launched: false,
            remaining_secs: 0.0,
            dart_speed_mps: 31.0,
            dart_power_mps: 20.0,
        });

        // 120 SeesawPlankPack: 2 deployed 5 m fulcrum seesaws.
        let seesaws = std::array::from_fn(|i| {
            let (node, plank_pivot) = build_seesaw_node(i, mats, mesh_cache);
            root.add_child(&node);
            SeesawSlot {
                node,
                plank_pivot,
                active: false,
                pos: Vector3::ZERO,
                fwd: Vector3::FORWARD,
                plank_length_m: 5.0,
                remaining_secs: 0.0,
                tilt_rad: 0.0,
                target_tilt_rad: 0.0,
                launch_cd_secs: 0.0,
                spawn_order: 0,
            }
        });

        // 121 ConveyorBeltPack: 2 deployed 9 m x 2.4 m motorized treadmill strips.
        let conveyors = std::array::from_fn(|i| {
            let node = build_conveyor_node(i, mats, mesh_cache, vfx_shaders);
            root.add_child(&node);
            ConveyorSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                fwd: Vector3::FORWARD,
                length_m: 9.0,
                width_m: 2.4,
                speed_mps: 16.0,
                remaining_secs: 0.0,
                hum_accum_secs: 0.0,
                spawn_order: 0,
            }
        });

        // 122 ChromeToasterPack: heating glow ring + 2 giant 1.6 m buttered toast slabs.
        let toaster_glow_ring = make_shader_mesh(
            &mut root,
            "ToasterHeatRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold,
        );
        let toast_slices = std::array::from_fn(|i| {
            let node = build_toast_slice_node(i, mats, mesh_cache);
            root.add_child(&node);
            ToastSliceSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                remaining_secs: 0.0,
                spin_rad: 0.0,
                power_mps: 22.0,
                hit_cd_secs: 0.0,
            }
        });

        // 123 StuntKitePack: tethered overhead diamond stunt-kite + taut cord + tail orb.
        let kite_node = build_stunt_kite_node(mats, mesh_cache);
        root.add_child(&kite_node);
        let kite_tether = make_shader_mesh(
            &mut root,
            "StuntKiteTether",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_psi_magenta,
        );
        let kite_tail_orb = make_shader_mesh(
            &mut root,
            "StuntKiteTailRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_disco_rainbow,
        );

        // 124 ZiplineSpoolPack: Post A, Post B, luminous cable & zipping steel pulley.
        let zipline_post_a = build_zipline_post_node("ZiplinePostA", mats, mesh_cache, vfx_shaders);
        let zipline_post_b = build_zipline_post_node("ZiplinePostB", mats, mesh_cache, vfx_shaders);
        root.add_child(&zipline_post_a);
        root.add_child(&zipline_post_b);
        let zipline_cable = make_shader_mesh(
            &mut root,
            "ZiplineCable",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_lightning_cyan,
        );
        let zipline_pulley = make_vfx_mesh(
            &mut root,
            "ZiplinePulley",
            &mesh_cache.sphere_12x6,
            &mats.hoard_glow,
        );

        Self {
            root,
            bumpers,
            stormcloud_node,
            stormcloud_active_local: false,
            stormcloud_pos: Vector3::ZERO,
            stormcloud_dir: Vector3::FORWARD,
            stormcloud_remaining_secs: 0.0,
            stormcloud_drift_mps: 4.2,
            stormcloud_zap_radius_m: 6.5,
            stormcloud_zap_interval_secs: 0.85,
            stormcloud_zap_accum_secs: 0.0,
            stormcloud_zap_power_mps: 21.0,
            stormcloud_rain_accum_secs: 0.0,
            dominoes,
            domino_finale_radius_m: 9.0,
            domino_finale_power_mps: 26.0,
            domino_finale_fired: false,
            juggler_targets: [None; JUGGLER_POOL_CAP],
            juggler_orbs,
            juggler_active_local: false,
            juggler_spike_speed_mps: 30.0,
            cuckoo_tower,
            cuckoo_spring_bar,
            cuckoo_bird,
            cuckoo_active_local: false,
            cuckoo_pos: Vector3::ZERO,
            cuckoo_dir: Vector3::FORWARD,
            cuckoo_elapsed_secs: 0.0,
            cuckoo_duration_secs: 5.0,
            cuckoo_beat_interval_secs: 1.0,
            cuckoo_beat_count: 5,
            cuckoo_beats_fired: 0,
            cuckoo_punch_anim_secs: 0.0,
            cuckoo_punch_reach_m: 5.0,
            cuckoo_punch_power_mps: 22.0,
            cuckoo_gong_radius_m: 9.5,
            cuckoo_gong_power_mps: 25.0,
            mole_mound,
            mole_ring,
            mole_geyser_radius_m: 7.5,
            mole_geyser_up_mps: 21.0,
            mole_geyser_out_mps: 13.5,
            mole_dust_accum_secs: 0.0,
            orbital_beacon_ring,
            orbital_cross_a,
            orbital_cross_b,
            orbital_sky_beam,
            orbital_locking_local: false,
            orbital_beam_timer_secs: 0.0,
            orbital_target_pos: Vector3::ZERO,
            orbital_lock_total_secs: 1.6,
            orbital_lock_elapsed_secs: 0.0,
            orbital_lure_radius_m: 14.0,
            orbital_beam_height_m: 35.0,
            orbital_beam_radius_m: 7.5,
            orbital_blast_power_mps: 29.0,
            puppeteer_cross,
            puppeteer_cords,
            puppeteer_targets: [None; PUPPETEER_POOL_CAP],
            puppeteer_active_local: false,
            puppeteer_prev_ferret_pos: Vector3::ZERO,
            puppeteer_release_pop_mps: 15.0,
            heli_downwash_ring,
            heli_rotor_accum_secs: 0.0,
            heli_downwash_radius_m: 7.5,
            heli_downwash_power_mps: 18.5,
            magma_mortars,
            saturn_inner_ring,
            saturn_outer_ring,
            saturn_targets: [None; SATURN_TARGET_CAP],
            saturn_active_local: false,
            saturn_slingshot_power_mps: 26.0,
            xray_cone,
            xray_timer_secs: 0.0,
            xray_treasures,
            auction_spotlight,
            auction_ring,
            auction_gavel,
            auction_gavel_timer_secs: 0.0,
            auction_target: None,
            auction_pos: Vector3::ZERO,
            auction_attract_radius_m: 16.0,
            auction_blast_radius_m: 8.5,
            auction_blast_power_mps: 25.0,
            torpedo_node,
            torpedo_active_local: false,
            torpedo_pos: Vector3::ZERO,
            torpedo_dir: Vector3::FORWARD,
            torpedo_traveled_m: 0.0,
            torpedo_max_range_m: 28.0,
            torpedo_speed_mps: 21.0,
            torpedo_turn_rate_rad_s: 3.2,
            torpedo_spout_radius_m: 7.5,
            torpedo_spout_up_mps: 23.0,
            torpedo_wake_accum_secs: 0.0,
            anaglyph_targets: [None; ANAGLYPH_TARGET_CAP],
            anaglyph_red_echoes,
            anaglyph_cyan_echoes,
            anaglyph_active_local: false,
            anaglyph_split_offset_m: 1.15,
            anaglyph_snap_up_mps: 19.5,
            anaglyph_snap_out_mps: 12.5,
            welded_props: [None; WELDER_POOL_CAP],
            weld_bars,
            weld_timer_secs: 0.0,
            weld_spin_rad: 0.0,
            weld_spin_rate_rad_s: 1.6,
            weld_spin_impulse_mps: 18.0,
            anvil_node,
            anvil_reticle,
            anvil_sight_beam,
            anvil_active_local: false,
            anvil_pos: Vector3::ZERO,
            anvil_target_ground: Vector3::ZERO,
            anvil_vel_y: 0.0,
            anvil_impact_radius_m: 7.0,
            anvil_impact_power_mps: 26.0,
            anvil_sight_timer_secs: 0.0,
            foam_hills,
            parade_trail: [[0.0; 3]; PARADE_TRAIL_CAP],
            parade_trail_head: 0,
            parade_trail_len: 0,
            parade_marchers: [None; PARADE_MARCHER_CAP],
            parade_rings,
            parade_active_local: false,
            parade_starburst_power_mps: 19.5,
            parade_sample_accum_secs: 0.0,
            thermal_darts,
            seesaws,
            conveyors,
            toaster_glow_ring,
            toast_slices,
            toaster_toast_speed_mps: 26.0,
            toaster_toast_power_mps: 22.0,
            toaster_ferret_pop_y_mps: 19.5,
            kite_node,
            kite_tether,
            kite_tail_orb,
            kite_active_local: false,
            kite_altitude_m: 8.0,
            kite_pull_speed_mps: 17.5,
            kite_tail_reach_m: 5.5,
            kite_clothesline_mps: 19.0,
            zipline_post_a,
            zipline_post_b,
            zipline_cable,
            zipline_pulley,
            zipline_post_a_placed: false,
            zipline_linked_local: false,
            zipline_pos_a: Vector3::ZERO,
            zipline_pos_b: Vector3::ZERO,
            zipline_remaining_secs: 0.0,
            zipline_max_span_m: 35.0,
            zipline_speed_mps: 22.0,
            zipline_ride_active: false,
            zipline_ride_t: 0.0,
            zipline_ride_dir: 1.0,
            zipline_ride_cd_secs: 0.0,
            zipline_afterimage_accum_secs: 0.0,
            pulse_accum_secs: 0.0,
            vfx_time_secs: 0.0,
            next_spawn_order: 0,
            scratch_props: Vec::with_capacity(16),
            scratch_npcs: Vec::with_capacity(16),
            scratch_prop_poses: Vec::with_capacity(16),
            scratch_npc_poses: Vec::with_capacity(16),
            scratch_npc_hits: Vec::with_capacity(16),
        }
    }

    // -----------------------------------------------------------------------
    // Locked diagnostic getters (for `debug_pack4_gizmo_state` & tests)
    // -----------------------------------------------------------------------

    /// Number of currently live arcade pinball bumpers (`0..=6`).
    pub fn pinball_bumpers_live(&self) -> usize {
        self.bumpers.iter().filter(|b| b.active).count()
    }

    /// Whether the autonomous roaming mini thunderhead is currently active.
    pub fn stormcloud_active(&self) -> bool {
        self.stormcloud_active_local
    }

    /// Number of currently standing or cascading giant dominoes (`0..=8`).
    pub fn dominoes_live(&self) -> usize {
        self.dominoes.iter().filter(|d| d.active).count()
    }

    /// Number of props/NPCs currently aloft in `JugglerJesterCap`'s figure-8 orbit (`0..=3`).
    pub fn juggler_held(&self) -> usize {
        if !self.juggler_active_local {
            return 0;
        }
        self.juggler_targets.iter().filter(|t| t.is_some()).count()
    }

    /// Whether the planted chalet cuckoo clock tower is actively punching.
    pub fn cuckoo_active(&self) -> bool {
        self.cuckoo_active_local
    }

    /// Whether the orbital ion strike beacon or sky-laser column is currently active.
    pub fn orbital_active(&self) -> bool {
        self.orbital_locking_local || self.orbital_beam_timer_secs > 0.0
    }

    /// Number of targets currently orbiting inside `KaleidoscopeGoggles`'s twin Saturn rings.
    pub fn saturn_held(&self) -> usize {
        if !self.saturn_active_local {
            return 0;
        }
        self.saturn_targets.iter().filter(|t| t.is_some()).count()
    }

    /// Whether `PeriscopeVisor`'s homing clockwork torpedo is actively skimming.
    pub fn torpedo_active(&self) -> bool {
        self.torpedo_active_local
    }

    /// Number of props currently fused inside `ArcWelderMask`'s rigid sculpture cluster (`0..=5`).
    pub fn welded_count(&self) -> usize {
        if self.weld_timer_secs <= 0.0 {
            return 0;
        }
        self.welded_props.iter().filter(|w| w.is_some()).count()
    }

    /// Number of currently live expanding `SudsFoamBeard` soap-foam hills (`0..=6`).
    pub fn foam_hills_live(&self) -> usize {
        self.foam_hills.iter().filter(|f| f.active).count()
    }

    /// Number of currently deployed `SeesawPlankPack` fulcrum seesaws (`0..=2`).
    pub fn seesaws_live(&self) -> usize {
        self.seesaws.iter().filter(|s| s.active).count()
    }

    /// Number of currently deployed `ConveyorBeltPack` motorized strips (`0..=2`).
    pub fn conveyors_live(&self) -> usize {
        self.conveyors.iter().filter(|c| c.active).count()
    }

    /// Whether `ZiplineSpoolPack` currently spans a rideable cable between Post A and Post B.
    pub fn zipline_linked(&self) -> bool {
        self.zipline_linked_local
    }

    // -----------------------------------------------------------------------
    // Reset & shutdown (0 orphan nodes)
    // -----------------------------------------------------------------------

    /// Immediately clear and hide all pooled Pack 4A gizmos (e.g. on teleport or respawn).
    pub fn reset(&mut self) {
        for b in &mut self.bumpers {
            b.active = false;
            b.remaining_secs = 0.0;
            hide_node(&mut b.node);
        }
        self.stormcloud_active_local = false;
        self.stormcloud_remaining_secs = 0.0;
        hide_node(&mut self.stormcloud_node);

        self.domino_finale_fired = false;
        for d in &mut self.dominoes {
            d.active = false;
            d.falling = false;
            d.fallen = false;
            d.triggered_next = false;
            hide_node(&mut d.node);
        }

        self.juggler_active_local = false;
        self.juggler_targets = [None; JUGGLER_POOL_CAP];
        for o in &mut self.juggler_orbs {
            hide_mesh(o);
        }

        self.cuckoo_active_local = false;
        self.cuckoo_punch_anim_secs = 0.0;
        hide_node(&mut self.cuckoo_tower);
        hide_mesh(&mut self.cuckoo_spring_bar);
        hide_mesh(&mut self.cuckoo_bird);

        hide_node(&mut self.mole_mound);
        hide_mesh(&mut self.mole_ring);

        self.orbital_locking_local = false;
        self.orbital_beam_timer_secs = 0.0;
        hide_mesh(&mut self.orbital_beacon_ring);
        hide_mesh(&mut self.orbital_cross_a);
        hide_mesh(&mut self.orbital_cross_b);
        hide_mesh(&mut self.orbital_sky_beam);

        self.puppeteer_active_local = false;
        self.puppeteer_targets = [None; PUPPETEER_POOL_CAP];
        hide_node(&mut self.puppeteer_cross);
        for c in &mut self.puppeteer_cords {
            hide_mesh(c);
        }

        hide_mesh(&mut self.heli_downwash_ring);

        for m in &mut self.magma_mortars {
            m.stage = MagmaStage::Inactive;
            m.remaining_secs = 0.0;
            hide_mesh(&mut m.boulder_mesh);
            hide_mesh(&mut m.puddle_mesh);
        }

        self.saturn_active_local = false;
        self.saturn_targets = [None; SATURN_TARGET_CAP];
        hide_mesh(&mut self.saturn_inner_ring);
        hide_mesh(&mut self.saturn_outer_ring);

        self.xray_timer_secs = 0.0;
        hide_mesh(&mut self.xray_cone);
        for tr in &mut self.xray_treasures {
            tr.active = false;
            hide_mesh(&mut tr.mesh);
        }

        self.auction_gavel_timer_secs = 0.0;
        self.auction_target = None;
        hide_mesh(&mut self.auction_spotlight);
        hide_mesh(&mut self.auction_ring);
        hide_node(&mut self.auction_gavel);

        self.torpedo_active_local = false;
        hide_node(&mut self.torpedo_node);

        self.anaglyph_active_local = false;
        self.anaglyph_targets = [None; ANAGLYPH_TARGET_CAP];
        for e in &mut self.anaglyph_red_echoes {
            hide_mesh(e);
        }
        for e in &mut self.anaglyph_cyan_echoes {
            hide_mesh(e);
        }

        self.weld_timer_secs = 0.0;
        self.welded_props = [None; WELDER_POOL_CAP];
        for b in &mut self.weld_bars {
            hide_mesh(b);
        }

        self.anvil_active_local = false;
        self.anvil_sight_timer_secs = 0.0;
        hide_node(&mut self.anvil_node);
        hide_mesh(&mut self.anvil_reticle);
        hide_mesh(&mut self.anvil_sight_beam);

        for f in &mut self.foam_hills {
            f.active = false;
            hide_mesh(&mut f.mesh);
        }

        self.parade_active_local = false;
        self.parade_trail_head = 0;
        self.parade_trail_len = 0;
        self.parade_marchers = [None; PARADE_MARCHER_CAP];
        for r in &mut self.parade_rings {
            hide_mesh(r);
        }

        for d in &mut self.thermal_darts {
            d.active = false;
            d.target = None;
            hide_mesh(&mut d.lock_diamond);
            hide_mesh(&mut d.dart_mesh);
        }

        for s in &mut self.seesaws {
            s.active = false;
            hide_node(&mut s.node);
        }

        for c in &mut self.conveyors {
            c.active = false;
            hide_node(&mut c.node);
        }

        hide_mesh(&mut self.toaster_glow_ring);
        for sl in &mut self.toast_slices {
            sl.active = false;
            hide_node(&mut sl.node);
        }

        self.kite_active_local = false;
        hide_node(&mut self.kite_node);
        hide_mesh(&mut self.kite_tether);
        hide_mesh(&mut self.kite_tail_orb);

        self.zipline_post_a_placed = false;
        self.zipline_linked_local = false;
        self.zipline_ride_active = false;
        self.zipline_remaining_secs = 0.0;
        hide_node(&mut self.zipline_post_a);
        hide_node(&mut self.zipline_post_b);
        hide_mesh(&mut self.zipline_cable);
        hide_mesh(&mut self.zipline_pulley);

        self.pulse_accum_secs = 0.0;
    }

    /// Free the pooled container node cleanly on `exit_tree` (zero orphan nodes).
    pub fn shutdown(&mut self) {
        self.reset();
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }

    // -----------------------------------------------------------------------
    // Activation dispatcher (all 25 Pack 4A wearables + 2 secondary triggers)
    // -----------------------------------------------------------------------

    /// Execute any Pack 4A [`AbilityEffectKind`] (`100..125` + `JugglerSpikeEarly` /
    /// `ZiplineAnchorPostB`), returning `true` when handled.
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
        let fwd = flat_forward_or_default(ferret.forward());
        let chaos_mult = ferret.gear.chaos_score_mult();
        let accent = Color::from_rgb(act.accent_rgb[0], act.accent_rgb[1], act.accent_rgb[2]);

        match act.effect {
            // 100. Pinball Bumper Crown
            AbilityEffectKind::ArcadeBumperDrop {
                bumper_count,
                max_live,
                lifetime_secs,
                bumper_radius_m,
                ricochet_speed_mps,
            } => {
                let offsets =
                    compute_pinball_bumper_offsets([fpos.x, fpos.y, fpos.z], [fwd.x, fwd.y, fwd.z]);
                let count = bumper_count.min(offsets.len());
                let cap = max_live.clamp(1, BUMPER_POOL_CAP);
                for offset in offsets.iter().take(count) {
                    let slot_idx = self.pick_bumper_slot(cap);
                    self.next_spawn_order = self.next_spawn_order.wrapping_add(1);
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(offset[0], offset[2]));
                    let pos = Vector3::new(offset[0], gy + 0.04, offset[2]);
                    let slot = &mut self.bumpers[slot_idx];
                    slot.active = true;
                    slot.pos = pos;
                    slot.radius_m = bumper_radius_m.clamp(0.75, 2.5);
                    slot.ricochet_speed_mps = ricochet_speed_mps;
                    slot.remaining_secs = lifetime_secs.max(2.0);
                    slot.pulse_secs = 0.28;
                    slot.ferret_cd_secs = 0.25;
                    slot.world_cd_secs = 0.0;
                    slot.ding_chain = 0;
                    slot.spawn_order = self.next_spawn_order;
                    if slot.node.is_instance_valid() {
                        slot.node.set_global_position(pos);
                        slot.node.set_visible(true);
                    }
                    juice.emit_burst(
                        pos + Vector3::new(0.0, 0.5, 0.0),
                        ParticleStyle::Spark,
                        10,
                        accent,
                        6.8,
                        0.12,
                        2.3,
                    );
                }
                juice.spawn_light_flash(fpos + fwd * 3.2, accent, 4.2, 9.0, 0.26);
                audio.play(SfxKind::PinballDing, 0.0, -1.5);
                camera.add_shake(0.16);
                true
            }

            // 101. Stormcloud Umbrella Hat
            AbilityEffectKind::MiniThunderheadPatrol {
                duration_secs,
                drift_speed_mps,
                zap_radius_m,
                zap_interval_secs,
                zap_power_mps,
            } => {
                let start_ground = compute_gizmo_ground_y(
                    fpos.y,
                    map.height(fpos.x + fwd.x * 2.5, fpos.z + fwd.z * 2.5),
                );
                let cloud_pos = Vector3::new(
                    fpos.x + fwd.x * 2.5,
                    start_ground + 5.2,
                    fpos.z + fwd.z * 2.5,
                );
                self.stormcloud_active_local = true;
                self.stormcloud_pos = cloud_pos;
                self.stormcloud_dir = fwd;
                self.stormcloud_remaining_secs = duration_secs.max(1.0);
                self.stormcloud_drift_mps = drift_speed_mps;
                self.stormcloud_zap_radius_m = zap_radius_m;
                self.stormcloud_zap_interval_secs = zap_interval_secs.max(0.25);
                self.stormcloud_zap_accum_secs = zap_interval_secs * 0.6;
                self.stormcloud_zap_power_mps = zap_power_mps;
                self.stormcloud_rain_accum_secs = 0.0;
                if self.stormcloud_node.is_instance_valid() {
                    self.stormcloud_node.set_global_position(cloud_pos);
                    self.stormcloud_node.set_visible(true);
                }
                juice.emit_burst(
                    cloud_pos,
                    ParticleStyle::Smoke,
                    16,
                    Color::from_rgb(0.32, 0.42, 0.58),
                    4.5,
                    0.28,
                    1.0,
                );
                audio.play(SfxKind::WindWhoosh, 0.0, -2.5);
                audio.play(SfxKind::ElectricZap, 0.14, -3.0);
                camera.add_shake(0.18);
                true
            }

            // 102. Grand Domino Top Hat
            AbilityEffectKind::KineticDominoCascade {
                domino_count,
                finale_radius_m,
                finale_power_mps,
                ..
            } => {
                let arc =
                    compute_domino_arc_transforms([fpos.x, fpos.y, fpos.z], [fwd.x, fwd.y, fwd.z]);
                let count = domino_count.min(DOMINO_POOL_CAP);
                self.domino_finale_radius_m = finale_radius_m;
                self.domino_finale_power_mps = finale_power_mps;
                self.domino_finale_fired = false;
                for (i, slot) in self.dominoes.iter_mut().enumerate() {
                    if i >= count {
                        slot.active = false;
                        hide_node(&mut slot.node);
                        continue;
                    }
                    let (pos_arr, yaw) = arc[i];
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(pos_arr[0], pos_arr[2]));
                    let pos = Vector3::new(pos_arr[0], gy, pos_arr[2]);
                    let dir = Vector3::new(yaw.sin(), 0.0, yaw.cos());
                    slot.active = true;
                    slot.pos = pos;
                    slot.fwd = dir;
                    slot.yaw_rad = yaw;
                    slot.tilt_rad = 0.0;
                    slot.falling = i == 0;
                    slot.fallen = false;
                    slot.triggered_next = false;
                    slot.remaining_secs = 4.8;
                    if slot.node.is_instance_valid() {
                        slot.node.set_global_position(pos);
                        slot.node.set_rotation(Vector3::new(0.0, yaw, 0.0));
                        slot.node.set_visible(true);
                    }
                }
                juice.emit_burst(
                    fpos + fwd * 3.0 + Vector3::new(0.0, 1.0, 0.0),
                    ParticleStyle::Spark,
                    14,
                    accent,
                    6.5,
                    0.12,
                    2.0,
                );
                audio.play(SfxKind::DominoClack, 0.0, -1.5);
                camera.add_shake(0.18);
                true
            }

            // 103. Gravity Juggler Jester (Scoop)
            AbilityEffectKind::FigureEightOrbitSpike {
                scoop_radius_m,
                max_juggled,
                spike_speed_mps,
                ..
            } => {
                self.juggler_targets = [None; JUGGLER_POOL_CAP];
                self.juggler_active_local = true;
                self.juggler_spike_speed_mps = spike_speed_mps;
                let cap = max_juggled.min(JUGGLER_POOL_CAP);
                props.collect_props_in_cone(
                    fpos,
                    fwd,
                    scoop_radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_props,
                );
                npcs.collect_npcs_in_cone(
                    fpos,
                    fwd,
                    scoop_radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_npcs,
                );
                let mut count = 0_usize;
                for &id in &self.scratch_npcs {
                    if count >= cap {
                        break;
                    }
                    self.juggler_targets[count] = Some(TrackedTarget::Npc(id));
                    count += 1;
                }
                for &rid in &self.scratch_props {
                    if count >= cap {
                        break;
                    }
                    self.juggler_targets[count] = Some(TrackedTarget::Prop(rid));
                    count += 1;
                }
                for (i, orb) in self.juggler_orbs.iter_mut().enumerate() {
                    let p = arr_to_vec3(compute_juggler_figure8_pos(
                        [fpos.x, fpos.y, fpos.z],
                        [fwd.x, fwd.y, fwd.z],
                        i,
                        self.vfx_time_secs,
                    ));
                    if orb.is_instance_valid() {
                        orb.set_global_position(p);
                        orb.set_scale(Vector3::splat(0.45));
                        orb.set_visible(true);
                    }
                }
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 2.0, 0.0),
                    ParticleStyle::FloatingGlow,
                    18,
                    accent,
                    5.8,
                    0.14,
                    2.2,
                );
                audio.play(SfxKind::MagicChime, 0.0, -2.0);
                true
            }

            // 103b. Gravity Juggler Jester (Early Volleyball Ace Spike!)
            AbilityEffectKind::JugglerSpikeEarly { spike_speed_mps } => {
                self.execute_juggler_spike(
                    fpos,
                    fwd,
                    spike_speed_mps,
                    props,
                    npcs,
                    queue,
                    chaos,
                    activities,
                    audio,
                    camera,
                    chaos_mult,
                    nearest_landmark,
                    juice,
                );
                true
            }

            // 104. Cuckoo Clock Belfry
            AbilityEffectKind::FiveBeatCuckooPunch {
                duration_secs,
                beat_count,
                beat_interval_secs,
                punch_reach_m,
                punch_power_mps,
                gong_radius_m,
                gong_power_mps,
            } => {
                let place_pos = fpos + fwd * 2.6;
                let gy = compute_gizmo_ground_y(fpos.y, map.height(place_pos.x, place_pos.z));
                let pos = Vector3::new(place_pos.x, gy, place_pos.z);
                let yaw = fwd.x.atan2(fwd.z);
                self.cuckoo_active_local = true;
                self.cuckoo_pos = pos;
                self.cuckoo_dir = fwd;
                self.cuckoo_elapsed_secs = 0.0;
                self.cuckoo_duration_secs = duration_secs.max(1.0);
                self.cuckoo_beat_interval_secs = beat_interval_secs.max(0.35);
                self.cuckoo_beat_count = beat_count.max(1);
                self.cuckoo_beats_fired = 0;
                self.cuckoo_punch_anim_secs = 0.0;
                self.cuckoo_punch_reach_m = punch_reach_m;
                self.cuckoo_punch_power_mps = punch_power_mps;
                self.cuckoo_gong_radius_m = gong_radius_m;
                self.cuckoo_gong_power_mps = gong_power_mps;
                if self.cuckoo_tower.is_instance_valid() {
                    self.cuckoo_tower.set_global_position(pos);
                    self.cuckoo_tower.set_rotation(Vector3::new(0.0, yaw, 0.0));
                    self.cuckoo_tower.set_visible(true);
                }
                self.fire_cuckoo_beat(
                    false, props, npcs, queue, chaos, activities, audio, camera, chaos_mult, juice,
                );
                self.cuckoo_beats_fired = 1;
                true
            }

            // 105. Subterranean Mole Helmet
            AbilityEffectKind::TurfGeyserBurrow {
                geyser_radius_m,
                geyser_up_mps,
                geyser_out_mps,
                ..
            } => {
                self.mole_geyser_radius_m = geyser_radius_m;
                self.mole_geyser_up_mps = geyser_up_mps;
                self.mole_geyser_out_mps = geyser_out_mps;
                self.mole_dust_accum_secs = 0.0;
                let gy = compute_gizmo_ground_y(fpos.y, map.height(fpos.x, fpos.z));
                let mpos = Vector3::new(fpos.x, gy + 0.05, fpos.z);
                if self.mole_mound.is_instance_valid() {
                    self.mole_mound.set_global_position(mpos);
                    self.mole_mound.set_visible(true);
                }
                if self.mole_ring.is_instance_valid() {
                    self.mole_ring
                        .set_global_position(mpos + Vector3::new(0.0, 0.08, 0.0));
                    self.mole_ring.set_scale(Vector3::new(1.5, 0.35, 1.5));
                    self.mole_ring.set_visible(true);
                }
                juice.emit_burst(
                    mpos + Vector3::new(0.0, 0.3, 0.0),
                    ParticleStyle::Smoke,
                    18,
                    Color::from_rgb(0.55, 0.38, 0.22),
                    6.2,
                    0.24,
                    1.0,
                );
                audio.play(SfxKind::MoleDig, 0.0, -1.0);
                camera.add_shake(0.24);
                true
            }

            // 106. Orbit-Strike Dish Beanie
            AbilityEffectKind::OrbitalIonSkyStrike {
                lock_delay_secs,
                target_dist_m,
                lure_radius_m,
                beam_height_m,
                beam_radius_m,
                blast_power_mps,
            } => {
                let raw_t = fpos + fwd * target_dist_m;
                let gy = compute_gizmo_ground_y(fpos.y, map.height(raw_t.x, raw_t.z));
                let target_pos = Vector3::new(raw_t.x, gy + 0.08, raw_t.z);
                self.orbital_locking_local = true;
                self.orbital_beam_timer_secs = 0.0;
                self.orbital_target_pos = target_pos;
                self.orbital_lock_total_secs = lock_delay_secs.max(0.25);
                self.orbital_lock_elapsed_secs = 0.0;
                self.orbital_lure_radius_m = lure_radius_m;
                self.orbital_beam_height_m = beam_height_m;
                self.orbital_beam_radius_m = beam_radius_m;
                self.orbital_blast_power_mps = blast_power_mps;
                npcs.trigger_red_dot_chase(target_pos, lure_radius_m, lock_delay_secs + 0.2);
                hide_mesh(&mut self.orbital_sky_beam);
                self.position_orbital_beacon(1.0);
                juice.spawn_light_flash(
                    target_pos + Vector3::new(0.0, 0.8, 0.0),
                    accent,
                    4.5,
                    12.0,
                    0.40,
                );
                audio.play(SfxKind::OrbitalIon, 0.0, -2.5);
                true
            }

            // 107. Mirror-Mime Marionette Cap
            AbilityEffectKind::MarionetteMirrorStrings {
                tether_radius_m,
                max_puppets,
                release_pop_mps,
                ..
            } => {
                self.puppeteer_targets = [None; PUPPETEER_POOL_CAP];
                self.puppeteer_active_local = true;
                self.puppeteer_prev_ferret_pos = fpos;
                self.puppeteer_release_pop_mps = release_pop_mps;
                let cap = max_puppets.min(PUPPETEER_POOL_CAP);
                npcs.collect_npcs_in_cone(
                    fpos,
                    fwd,
                    tether_radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_npcs,
                );
                for (i, &id) in self.scratch_npcs.iter().take(cap).enumerate() {
                    self.puppeteer_targets[i] = Some(id);
                }
                if self.puppeteer_cross.is_instance_valid() {
                    self.puppeteer_cross
                        .set_global_position(fpos + Vector3::new(0.0, 2.5, 0.0));
                    self.puppeteer_cross.set_visible(true);
                }
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 2.2, 0.0),
                    ParticleStyle::FloatingGlow,
                    18,
                    accent,
                    5.2,
                    0.14,
                    2.2,
                );
                audio.play(SfxKind::MagicChime, 0.0, -2.0);
                true
            }

            // 108. Twin-Blade Chopper Beanie
            AbilityEffectKind::VtolDownwashHover {
                downwash_radius_m,
                downwash_power_mps,
                ..
            } => {
                self.heli_rotor_accum_secs = 0.0;
                self.heli_downwash_radius_m = downwash_radius_m;
                self.heli_downwash_power_mps = downwash_power_mps;
                let v = ferret.live_velocity();
                apply_ferret_velocity(ferret, Vector3::new(v.x, v.y.max(9.5), v.z));
                let gy = compute_gizmo_ground_y(fpos.y, map.height(fpos.x, fpos.z));
                if self.heli_downwash_ring.is_instance_valid() {
                    self.heli_downwash_ring.set_global_position(Vector3::new(
                        fpos.x,
                        gy + 0.12,
                        fpos.z,
                    ));
                    self.heli_downwash_ring.set_scale(Vector3::new(
                        downwash_radius_m * 0.55,
                        0.4,
                        downwash_radius_m * 0.55,
                    ));
                    self.heli_downwash_ring.set_visible(true);
                }
                juice.emit_directional(
                    fpos,
                    Vector3::DOWN,
                    0.85,
                    ParticleStyle::Smoke,
                    18,
                    Color::from_rgb(0.84, 0.94, 1.0),
                    8.5,
                    0.22,
                    1.2,
                );
                audio.play(SfxKind::HeliRotor, 0.0, -1.5);
                camera.add_fov_punch(4.5);
                true
            }

            // 109. Mini Volcano Tiki Crown
            AbilityEffectKind::MagmaMortarBarrage {
                mortar_count,
                puddle_radius_m,
                puddle_lifetime_secs,
                hop_impulse_mps,
                ..
            } => {
                let vels = compute_volcano_mortar_velocities([fwd.x, fwd.y, fwd.z]);
                let count = mortar_count.min(VOLCANO_POOL_CAP);
                let origin = fpos + Vector3::new(0.0, 1.05, 0.0);
                for (i, slot) in self.magma_mortars.iter_mut().enumerate() {
                    if i >= count {
                        continue;
                    }
                    slot.stage = MagmaStage::Flying;
                    slot.pos = origin;
                    slot.vel = arr_to_vec3(vels[i]);
                    slot.remaining_secs = 4.0;
                    slot.puddle_radius_m = puddle_radius_m;
                    slot.puddle_lifetime_secs = puddle_lifetime_secs.max(2.0);
                    slot.hop_impulse_mps = hop_impulse_mps;
                    slot.hop_cd_secs = 0.0;
                    hide_mesh(&mut slot.puddle_mesh);
                    if slot.boulder_mesh.is_instance_valid() {
                        slot.boulder_mesh.set_global_position(origin);
                        slot.boulder_mesh.set_scale(Vector3::splat(0.46));
                        slot.boulder_mesh.set_visible(true);
                    }
                }
                juice.emit_burst(
                    origin,
                    ParticleStyle::Spark,
                    22,
                    Color::from_rgb(1.0, 0.44, 0.08),
                    9.5,
                    0.16,
                    2.6,
                );
                juice.spawn_light_flash(origin, Color::from_rgb(1.0, 0.42, 0.10), 5.0, 11.0, 0.32);
                audio.play(SfxKind::VolcanoMortar, 0.0, -1.0);
                camera.add_shake(0.32);
                camera.add_fov_punch(5.5);
                true
            }

            // 110. Saturn-Ring Kaleidoscope
            AbilityEffectKind::CounterSpinSaturnRings {
                inner_radius_m,
                outer_radius_m,
                slingshot_power_mps,
                ..
            } => {
                self.saturn_targets = [None; SATURN_TARGET_CAP];
                self.saturn_active_local = true;
                self.saturn_slingshot_power_mps = slingshot_power_mps;
                let capture_r = outer_radius_m + 3.0;
                props.collect_props_in_cone(
                    fpos,
                    fwd,
                    capture_r,
                    FULL_SPHERE_COS,
                    SATURN_TARGET_CAP,
                    &mut self.scratch_props,
                );
                npcs.collect_npcs_in_cone(
                    fpos,
                    fwd,
                    capture_r,
                    FULL_SPHERE_COS,
                    SATURN_TARGET_CAP,
                    &mut self.scratch_npcs,
                );
                let mut idx = 0_usize;
                for &id in &self.scratch_npcs {
                    if idx >= SATURN_TARGET_CAP {
                        break;
                    }
                    self.saturn_targets[idx] = Some((TrackedTarget::Npc(id), idx % 2 == 1));
                    idx += 1;
                }
                for &rid in &self.scratch_props {
                    if idx >= SATURN_TARGET_CAP {
                        break;
                    }
                    self.saturn_targets[idx] = Some((TrackedTarget::Prop(rid), idx % 2 == 1));
                    idx += 1;
                }
                if self.saturn_inner_ring.is_instance_valid() {
                    self.saturn_inner_ring
                        .set_global_position(fpos + Vector3::new(0.0, 1.5, 0.0));
                    self.saturn_inner_ring.set_scale(Vector3::new(
                        inner_radius_m,
                        0.32,
                        inner_radius_m,
                    ));
                    self.saturn_inner_ring.set_visible(true);
                }
                if self.saturn_outer_ring.is_instance_valid() {
                    self.saturn_outer_ring
                        .set_global_position(fpos + Vector3::new(0.0, 1.5, 0.0));
                    self.saturn_outer_ring.set_scale(Vector3::new(
                        outer_radius_m,
                        0.36,
                        outer_radius_m,
                    ));
                    self.saturn_outer_ring.set_visible(true);
                }
                juice.spawn_light_flash(
                    fpos + Vector3::new(0.0, 1.5, 0.0),
                    accent,
                    4.6,
                    12.0,
                    0.35,
                );
                audio.play(SfxKind::MagnetHum, 0.0, -2.0);
                audio.play(SfxKind::MagicChime, 0.12, -2.5);
                true
            }

            // 111. Comic X-Ray Blueprint Specs
            AbilityEffectKind::RibcageScanLootPop {
                duration_secs,
                range_m,
                half_angle_cos,
                jolt_up_mps,
                treasure_count,
            } => {
                self.xray_timer_secs = duration_secs.max(0.45);
                let origin = fpos + Vector3::new(0.0, 0.55, 0.0);
                if self.xray_cone.is_instance_valid() {
                    let mid = origin + fwd * (range_m * 0.5);
                    let basis = basis_align_y_scaled(
                        -fwd,
                        Vector3::new(range_m * 0.55, range_m, range_m * 0.55),
                    );
                    self.xray_cone
                        .set_global_transform(Transform3D::new(basis, mid));
                    self.xray_cone.set_visible(true);
                }
                npcs.collect_npcs_in_cone(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    12,
                    &mut self.scratch_npcs,
                );
                self.scratch_npc_hits.clear();
                for &id in &self.scratch_npcs {
                    let kick = Vector3::new(fwd.x * 3.5, jolt_up_mps, fwd.z * 3.5);
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, kick, queue) {
                        self.scratch_npc_hits.push(hit);
                    }
                }
                award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
                let p_hits = props.apply_cone_impulse_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    12.0,
                    jolt_up_mps * 0.65,
                    queue,
                );
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                juice.spawn_impact_shockwave(
                    origin + fwd * 3.0,
                    VFX_COLOR_SLOT_LIME,
                    5.2,
                    0.38,
                    false,
                );
                // Materialize 4 glowing bonus treasure props popping out of the ground!
                let right = Vector3::new(-fwd.z, 0.0, fwd.x);
                let pop_n = treasure_count.min(XRAY_TREASURE_CAP);
                for (i, slot) in self.xray_treasures.iter_mut().enumerate().take(pop_n) {
                    let lat = (i as f32 - 1.5) * 1.65;
                    let dist = 4.2 + (i % 2) as f32 * 2.4;
                    let base = fpos + fwd * dist + right * lat;
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(base.x, base.z));
                    let pos = Vector3::new(base.x, gy + 0.25, base.z);
                    slot.active = true;
                    slot.pos = pos;
                    slot.vel = Vector3::new(lat * 1.1, 10.5 + (i as f32) * 0.9, fwd.z * 2.2);
                    slot.remaining_secs = 2.4;
                    if slot.mesh.is_instance_valid() {
                        slot.mesh.set_global_position(pos);
                        slot.mesh.set_scale(Vector3::splat(0.45));
                        slot.mesh.set_visible(true);
                    }
                    juice.emit_burst(pos, ParticleStyle::FloatingGlow, 10, accent, 5.2, 0.15, 2.4);
                }
                chaos.award_stunt(
                    "X-RAY TREASURE POP!",
                    scale_points(180, chaos_mult),
                    Some(nearest_landmark),
                );
                audio.play(SfxKind::ScannerBeep, 0.0, -1.5);
                audio.play(SfxKind::RelicPickup, 0.14, -1.5);
                camera.add_fov_punch(4.5);
                true
            }

            // 112. Bidding-War Auctioneer Specs
            AbilityEffectKind::BiddingWarScrum {
                duration_secs,
                attract_radius_m,
                gavel_blast_radius_m,
                gavel_blast_power_mps,
            } => {
                props.collect_props_in_cone(
                    fpos,
                    fwd,
                    14.0,
                    FULL_SPHERE_COS,
                    1,
                    &mut self.scratch_props,
                );
                let (target, pos) = if let Some(&rid) = self.scratch_props.first()
                    && let Some(ppos) = props.prop_pos_by_rid_id(rid)
                {
                    (Some(TrackedTarget::Prop(rid)), ppos)
                } else {
                    let raw = fpos + fwd * 4.5;
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
                    (None, Vector3::new(raw.x, gy + 0.3, raw.z))
                };
                self.auction_target = target;
                self.auction_pos = pos;
                self.auction_attract_radius_m = attract_radius_m;
                self.auction_blast_radius_m = gavel_blast_radius_m;
                self.auction_blast_power_mps = gavel_blast_power_mps;
                self.auction_gavel_timer_secs = 0.0;
                hide_node(&mut self.auction_gavel);
                npcs.trigger_candy_scramble(pos, attract_radius_m, duration_secs);
                self.position_auction_vfx(pos);
                juice.spawn_light_flash(pos + Vector3::new(0.0, 2.0, 0.0), accent, 4.8, 12.0, 0.35);
                audio.play(SfxKind::AuctionGavel, 0.0, -2.0);
                true
            }

            // 113. Submarine Periscope Mask
            AbilityEffectKind::ClockworkHomingTorpedo {
                max_range_m,
                speed_mps,
                turn_rate_rad_s,
                spout_radius_m,
                spout_up_mps,
            } => {
                let launch = fpos + fwd * 1.4;
                let surf_y = map.height(launch.x, launch.z).max(0.0);
                let pos = Vector3::new(launch.x, surf_y.max(fpos.y - 0.5) + 0.45, launch.z);
                self.torpedo_active_local = true;
                self.torpedo_pos = pos;
                self.torpedo_dir = fwd;
                self.torpedo_traveled_m = 0.0;
                self.torpedo_max_range_m = max_range_m.max(8.0);
                self.torpedo_speed_mps = speed_mps.max(8.0);
                self.torpedo_turn_rate_rad_s = turn_rate_rad_s;
                self.torpedo_spout_radius_m = spout_radius_m;
                self.torpedo_spout_up_mps = spout_up_mps;
                self.torpedo_wake_accum_secs = 0.0;
                if self.torpedo_node.is_instance_valid() {
                    let yaw = fwd.x.atan2(fwd.z);
                    self.torpedo_node.set_global_position(pos);
                    self.torpedo_node.set_rotation(Vector3::new(0.0, yaw, 0.0));
                    self.torpedo_node.set_visible(true);
                }
                juice.emit_burst(
                    pos,
                    ParticleStyle::Splash,
                    16,
                    Color::from_rgb(0.45, 0.90, 1.0),
                    7.2,
                    0.16,
                    1.8,
                );
                audio.play(SfxKind::TorpedoSonar, 0.0, -1.0);
                true
            }

            // 114. Retro 3D Anaglyph Glasses
            AbilityEffectKind::AnaglyphEchoSnap {
                radius_m,
                split_offset_m,
                snap_up_mps,
                snap_out_mps,
                ..
            } => {
                self.anaglyph_targets = [None; ANAGLYPH_TARGET_CAP];
                self.anaglyph_active_local = true;
                self.anaglyph_split_offset_m = split_offset_m;
                self.anaglyph_snap_up_mps = snap_up_mps;
                self.anaglyph_snap_out_mps = snap_out_mps;
                npcs.collect_npcs_in_cone(
                    fpos,
                    fwd,
                    radius_m,
                    FULL_SPHERE_COS,
                    ANAGLYPH_TARGET_CAP,
                    &mut self.scratch_npcs,
                );
                props.collect_props_in_cone(
                    fpos,
                    fwd,
                    radius_m,
                    FULL_SPHERE_COS,
                    ANAGLYPH_TARGET_CAP,
                    &mut self.scratch_props,
                );
                let mut idx = 0_usize;
                for &id in &self.scratch_npcs {
                    if idx >= ANAGLYPH_TARGET_CAP {
                        break;
                    }
                    self.anaglyph_targets[idx] = Some(TrackedTarget::Npc(id));
                    idx += 1;
                }
                for &rid in &self.scratch_props {
                    if idx >= ANAGLYPH_TARGET_CAP {
                        break;
                    }
                    self.anaglyph_targets[idx] = Some(TrackedTarget::Prop(rid));
                    idx += 1;
                }
                juice.spawn_light_flash(
                    fpos + Vector3::new(0.0, 1.0, 0.0),
                    Color::from_rgb(1.0, 0.20, 0.45),
                    4.2,
                    10.0,
                    0.30,
                );
                audio.play(SfxKind::MagicChime, 0.0, -1.8);
                true
            }

            // 115. Plasma Arc-Welder Mask
            AbilityEffectKind::SculptureClusterWeld {
                duration_secs,
                weld_radius_m,
                max_welded,
                spin_impulse_mps,
            } => {
                self.welded_props = [None; WELDER_POOL_CAP];
                let cap = max_welded.min(WELDER_POOL_CAP);
                props.collect_props_in_cone(
                    fpos,
                    fwd,
                    weld_radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_props,
                );
                let mut anchor_pos = Vector3::ZERO;
                let mut count = 0_usize;
                for &rid in self.scratch_props.iter().take(cap) {
                    if let Some(ppos) = props.prop_pos_by_rid_id(rid) {
                        if count == 0 {
                            anchor_pos = ppos;
                        }
                        self.welded_props[count] = Some((rid, ppos - anchor_pos));
                        if count > 0 {
                            juice.spawn_lightning_arc(anchor_pos, ppos, 0.32);
                        }
                        juice.emit_burst(
                            ppos,
                            ParticleStyle::Spark,
                            12,
                            Color::from_rgb(0.45, 0.92, 1.0),
                            7.4,
                            0.12,
                            2.6,
                        );
                        count += 1;
                    }
                }
                self.weld_timer_secs = if count >= 2 { duration_secs } else { 0.0 };
                self.weld_spin_rad = 0.0;
                self.weld_spin_rate_rad_s = 2.4;
                self.weld_spin_impulse_mps = spin_impulse_mps;
                audio.play(SfxKind::ArcWelder, 0.0, -1.0);
                camera.add_shake(0.20);
                true
            }

            // 116. Zoom-Snipe Opera Glasses (500 kg Anvil Air-Mail!)
            AbilityEffectKind::AnvilAirMailSnipe {
                max_range_m,
                half_angle_cos,
                drop_height_m,
                impact_radius_m,
                impact_power_mps,
                ..
            } => {
                let eye = fpos + Vector3::new(0.0, 0.55, 0.0);
                npcs.collect_npcs_in_cone(
                    eye,
                    fwd,
                    max_range_m,
                    half_angle_cos,
                    1,
                    &mut self.scratch_npcs,
                );
                props.collect_props_in_cone(
                    eye,
                    fwd,
                    max_range_m,
                    half_angle_cos,
                    1,
                    &mut self.scratch_props,
                );
                let target_pt = if let Some(t) = pick_closer_target(
                    eye,
                    self.scratch_npcs.first().copied(),
                    self.scratch_props.first().copied(),
                    props,
                    npcs,
                ) && let Some(tp) = target_world_pos(t, props, npcs)
                {
                    tp
                } else {
                    let raw = fpos + fwd * 22.0;
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
                    Vector3::new(raw.x, gy, raw.z)
                };
                let gy = compute_gizmo_ground_y(target_pt.y, map.height(target_pt.x, target_pt.z));
                let ground = Vector3::new(target_pt.x, gy, target_pt.z);
                let spawn_pos = ground + Vector3::new(0.0, drop_height_m.max(8.0), 0.0);
                self.anvil_active_local = true;
                self.anvil_pos = spawn_pos;
                self.anvil_target_ground = ground;
                self.anvil_vel_y = -6.0;
                self.anvil_impact_radius_m = impact_radius_m;
                self.anvil_impact_power_mps = impact_power_mps;
                self.anvil_sight_timer_secs = 0.42;
                if self.anvil_node.is_instance_valid() {
                    self.anvil_node.set_global_position(spawn_pos);
                    self.anvil_node.set_visible(true);
                }
                if self.anvil_reticle.is_instance_valid() {
                    self.anvil_reticle
                        .set_global_position(ground + Vector3::new(0.0, 0.10, 0.0));
                    self.anvil_reticle.set_scale(Vector3::new(2.2, 0.35, 2.2));
                    self.anvil_reticle.set_visible(true);
                }
                update_beam_mesh(
                    &mut self.anvil_sight_beam,
                    eye,
                    ground + Vector3::new(0.0, 0.4, 0.0),
                    0.06,
                );
                audio.play(SfxKind::SlipWhistle, 0.0, -1.5);
                true
            }

            // 117. Suds-Foam Firehose Beard
            AbilityEffectKind::ExpandingFoamHills {
                mound_count,
                start_radius_m,
                max_radius_m,
                lifetime_secs,
                bounce_power_mps,
            } => {
                let right = Vector3::new(-fwd.z, 0.0, fwd.x);
                let count = mound_count.min(FOAM_POOL_CAP);
                for i in 0..count {
                    let slot_idx = self.pick_foam_slot();
                    self.next_spawn_order = self.next_spawn_order.wrapping_add(1);
                    let row = (i / 2) as f32;
                    let side = if i % 2 == 0 { -1.45 } else { 1.45 };
                    let raw = fpos + fwd * (2.6 + row * 2.5) + right * side;
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
                    let pos = Vector3::new(raw.x, gy + 0.05, raw.z);
                    let slot = &mut self.foam_hills[slot_idx];
                    slot.active = true;
                    slot.pos = pos;
                    slot.age_secs = 0.0;
                    slot.lifetime_secs = lifetime_secs.max(3.0);
                    slot.start_radius_m = start_radius_m;
                    slot.max_radius_m = max_radius_m;
                    slot.bounce_power_mps = bounce_power_mps;
                    slot.ferret_cd_secs = 0.22;
                    slot.world_cd_secs = 0.0;
                    slot.spawn_order = self.next_spawn_order;
                    if slot.mesh.is_instance_valid() {
                        slot.mesh.set_global_position(pos);
                        slot.mesh.set_scale(Vector3::splat(start_radius_m));
                        slot.mesh.set_visible(true);
                    }
                }
                juice.emit_directional(
                    fpos + Vector3::new(0.0, 0.45, 0.0),
                    fwd,
                    0.55,
                    ParticleStyle::Splash,
                    22,
                    Color::from_rgb(0.86, 0.96, 1.0),
                    9.5,
                    0.18,
                    1.6,
                );
                audio.play(SfxKind::BubblePop, 0.0, -1.5);
                true
            }

            // 118. Pied-Piper Hypno-Swirl Parade
            AbilityEffectKind::BreadcrumbMarchingBand {
                recruit_radius_m,
                max_marchers,
                starburst_power_mps,
                ..
            } => {
                self.parade_active_local = true;
                self.parade_trail_head = 0;
                self.parade_trail_len = 0;
                self.parade_sample_accum_secs = 0.0;
                self.parade_starburst_power_mps = starburst_power_mps;
                push_parade_breadcrumb(
                    &mut self.parade_trail,
                    &mut self.parade_trail_head,
                    &mut self.parade_trail_len,
                    [fpos.x, fpos.y, fpos.z],
                );
                self.parade_marchers = [None; PARADE_MARCHER_CAP];
                let cap = max_marchers.min(PARADE_MARCHER_CAP);
                npcs.collect_npcs_in_cone(
                    fpos,
                    fwd,
                    recruit_radius_m,
                    FULL_SPHERE_COS,
                    cap,
                    &mut self.scratch_npcs,
                );
                for (i, &id) in self.scratch_npcs.iter().take(cap).enumerate() {
                    self.parade_marchers[i] = Some(id);
                }
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 0.8, 0.0),
                    ParticleStyle::FloatingGlow,
                    20,
                    accent,
                    5.6,
                    0.15,
                    2.2,
                );
                audio.play(SfxKind::DiscoGroove, 0.0, -2.0);
                true
            }

            // 119. Tactical Thermal Recon NVGs
            AbilityEffectKind::ThermalMicroDartRipple {
                range_m,
                half_angle_cos,
                max_targets,
                ripple_interval_secs,
                dart_speed_mps,
                dart_power_mps,
            } => {
                let eye = fpos + Vector3::new(0.0, 0.55, 0.0);
                let cap = max_targets.min(THERMAL_DART_CAP);
                npcs.collect_npcs_in_cone(
                    eye,
                    fwd,
                    range_m,
                    half_angle_cos,
                    cap,
                    &mut self.scratch_npcs,
                );
                props.collect_props_in_cone(
                    eye,
                    fwd,
                    range_m,
                    half_angle_cos,
                    cap,
                    &mut self.scratch_props,
                );
                let right = Vector3::new(-fwd.z, 0.0, fwd.x);
                let mut targets: [Option<TrackedTarget>; THERMAL_DART_CAP] =
                    [None; THERMAL_DART_CAP];
                let mut t_count = 0_usize;
                for &id in &self.scratch_npcs {
                    if t_count >= cap {
                        break;
                    }
                    targets[t_count] = Some(TrackedTarget::Npc(id));
                    t_count += 1;
                }
                for &rid in &self.scratch_props {
                    if t_count >= cap {
                        break;
                    }
                    targets[t_count] = Some(TrackedTarget::Prop(rid));
                    t_count += 1;
                }
                for (i, slot) in self.thermal_darts.iter_mut().enumerate().take(cap) {
                    let spread = (i as f32 - 2.5) * 2.2;
                    let fallback = eye + fwd * 14.0 + right * spread;
                    let lock_pos = targets[i]
                        .and_then(|t| target_world_pos(t, props, npcs))
                        .unwrap_or(fallback);
                    slot.active = true;
                    slot.target = targets[i];
                    slot.fallback_pos = lock_pos;
                    slot.pos = eye;
                    slot.vel = fwd * dart_speed_mps;
                    slot.launch_delay_secs = (i as f32) * ripple_interval_secs.max(0.05) + 0.14;
                    slot.launched = false;
                    slot.remaining_secs = 2.0;
                    slot.dart_speed_mps = dart_speed_mps;
                    slot.dart_power_mps = dart_power_mps;
                    if slot.lock_diamond.is_instance_valid() {
                        slot.lock_diamond
                            .set_global_position(lock_pos + Vector3::new(0.0, 0.8, 0.0));
                        slot.lock_diamond.set_scale(Vector3::splat(0.75));
                        slot.lock_diamond.set_visible(true);
                    }
                    hide_mesh(&mut slot.dart_mesh);
                }
                audio.play(SfxKind::ScannerBeep, 0.0, -1.5);
                true
            }

            // 120. Acrobat Seesaw Launcher
            AbilityEffectKind::FulcrumCatapultSeesaw {
                place_dist_m,
                plank_length_m,
                max_live,
                lifetime_secs,
                ..
            } => {
                let slot_idx = self.pick_seesaw_slot(max_live);
                self.next_spawn_order = self.next_spawn_order.wrapping_add(1);
                let raw = fpos + fwd * place_dist_m;
                let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
                let pos = Vector3::new(raw.x, gy, raw.z);
                let yaw = fwd.x.atan2(fwd.z);
                let slot = &mut self.seesaws[slot_idx];
                slot.active = true;
                slot.pos = pos;
                slot.fwd = fwd;
                slot.plank_length_m = plank_length_m.max(3.0);
                slot.remaining_secs = lifetime_secs.max(4.0);
                slot.tilt_rad = 0.24;
                slot.target_tilt_rad = 0.24;
                slot.launch_cd_secs = 0.25;
                slot.spawn_order = self.next_spawn_order;
                if slot.node.is_instance_valid() {
                    slot.node.set_global_position(pos);
                    slot.node.set_rotation(Vector3::new(0.0, yaw, 0.0));
                    slot.node.set_visible(true);
                }
                if slot.plank_pivot.is_instance_valid() {
                    slot.plank_pivot
                        .set_rotation(Vector3::new(slot.tilt_rad, 0.0, 0.0));
                }
                juice.emit_burst(
                    pos + Vector3::new(0.0, 0.5, 0.0),
                    ParticleStyle::Spark,
                    12,
                    accent,
                    5.8,
                    0.12,
                    1.9,
                );
                audio.play(SfxKind::WoodCrash, 0.0, -2.5);
                true
            }

            // 121. Factory Conveyor Dispenser
            AbilityEffectKind::MotorizedTreadmillStrip {
                place_dist_m,
                belt_length_m,
                belt_width_m,
                belt_speed_mps,
                max_live,
                lifetime_secs,
            } => {
                let slot_idx = self.pick_conveyor_slot(max_live);
                self.next_spawn_order = self.next_spawn_order.wrapping_add(1);
                let raw = fpos + fwd * place_dist_m;
                let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
                let pos = Vector3::new(raw.x, gy + 0.05, raw.z);
                let yaw = fwd.x.atan2(fwd.z);
                let slot = &mut self.conveyors[slot_idx];
                slot.active = true;
                slot.pos = pos;
                slot.fwd = fwd;
                slot.length_m = belt_length_m;
                slot.width_m = belt_width_m;
                slot.speed_mps = belt_speed_mps;
                slot.remaining_secs = lifetime_secs.max(4.0);
                slot.hum_accum_secs = 0.0;
                slot.spawn_order = self.next_spawn_order;
                if slot.node.is_instance_valid() {
                    slot.node.set_global_position(pos);
                    slot.node.set_rotation(Vector3::new(0.0, yaw, 0.0));
                    slot.node.set_visible(true);
                }
                juice.emit_burst(
                    pos + Vector3::new(0.0, 0.35, 0.0),
                    ParticleStyle::Spark,
                    14,
                    accent,
                    6.2,
                    0.12,
                    2.0,
                );
                audio.play(SfxKind::ConveyorHum, 0.0, -1.5);
                true
            }

            // 122. Pop-Up Chrome Toaster Pack
            AbilityEffectKind::DoubleToastPopLaunch {
                toast_speed_mps,
                toast_power_mps,
                ferret_pop_y_mps,
                ..
            } => {
                self.toaster_toast_speed_mps = toast_speed_mps;
                self.toaster_toast_power_mps = toast_power_mps;
                self.toaster_ferret_pop_y_mps = ferret_pop_y_mps;
                if self.toaster_glow_ring.is_instance_valid() {
                    self.toaster_glow_ring
                        .set_global_position(fpos + Vector3::new(0.0, 0.45, 0.0));
                    self.toaster_glow_ring
                        .set_scale(Vector3::new(1.2, 0.35, 1.2));
                    self.toaster_glow_ring.set_visible(true);
                }
                juice.emit_burst(
                    fpos + Vector3::new(0.0, 0.5, 0.0),
                    ParticleStyle::Smoke,
                    12,
                    Color::from_rgb(1.0, 0.72, 0.30),
                    4.2,
                    0.18,
                    1.5,
                );
                audio.play(SfxKind::MagnetHum, 0.0, -3.0);
                true
            }

            // 123. Turbo Stunt-Kite Parasail
            AbilityEffectKind::FigureEightParasailSwoop {
                kite_altitude_m,
                pull_speed_mps,
                tail_reach_m,
                clothesline_power_mps,
                ..
            } => {
                self.kite_active_local = true;
                self.kite_altitude_m = kite_altitude_m;
                self.kite_pull_speed_mps = pull_speed_mps;
                self.kite_tail_reach_m = tail_reach_m;
                self.kite_clothesline_mps = clothesline_power_mps;
                let v = ferret.live_velocity();
                apply_ferret_velocity(
                    ferret,
                    Vector3::new(
                        fwd.x * pull_speed_mps * 0.8,
                        v.y.max(9.5),
                        fwd.z * pull_speed_mps * 0.8,
                    ),
                );
                if self.kite_node.is_instance_valid() {
                    self.kite_node
                        .set_global_position(fpos + Vector3::new(0.0, kite_altitude_m, 0.0));
                    self.kite_node.set_visible(true);
                }
                audio.play(SfxKind::WindWhoosh, 0.0, -1.5);
                camera.add_fov_punch(5.5);
                true
            }

            // 124a. Dual-Post Zipline Spool — Tap 1 anchors Post A
            AbilityEffectKind::ZiplineAnchorPostA {
                anchor_pos_m,
                max_span_m,
                zip_speed_mps,
                ..
            } => {
                let raw = arr_to_vec3(anchor_pos_m);
                let gy = compute_gizmo_ground_y(raw.y, map.height(raw.x, raw.z));
                let pos_a = Vector3::new(raw.x, gy, raw.z);
                self.zipline_post_a_placed = true;
                self.zipline_linked_local = false;
                self.zipline_ride_active = false;
                self.zipline_pos_a = pos_a;
                self.zipline_max_span_m = max_span_m;
                self.zipline_speed_mps = zip_speed_mps;
                hide_node(&mut self.zipline_post_b);
                hide_mesh(&mut self.zipline_cable);
                hide_mesh(&mut self.zipline_pulley);
                if self.zipline_post_a.is_instance_valid() {
                    self.zipline_post_a.set_global_position(pos_a);
                    self.zipline_post_a.set_visible(true);
                }
                juice.emit_burst(
                    pos_a + Vector3::new(0.0, 1.5, 0.0),
                    ParticleStyle::Spark,
                    14,
                    accent,
                    6.8,
                    0.12,
                    2.2,
                );
                audio.play(SfxKind::LadleClang, 0.0, -2.0);
                true
            }

            // 124b. Dual-Post Zipline Spool — Tap 2 anchors Post B and spans cable!
            AbilityEffectKind::ZiplineAnchorPostB {
                post_a_pos_m,
                post_b_pos_m,
                max_span_m,
                cable_lifetime_secs,
                zip_speed_mps,
            } => {
                let raw_a = if self.zipline_post_a_placed {
                    self.zipline_pos_a
                } else {
                    arr_to_vec3(post_a_pos_m)
                };
                let raw_b = arr_to_vec3(post_b_pos_m);
                let diff = raw_b - raw_a;
                let dist = diff.length();
                let clamped_b = if dist < 2.0 {
                    raw_a + fwd * 10.0
                } else if dist > max_span_m {
                    raw_a + diff * (max_span_m / dist)
                } else {
                    raw_b
                };
                let gy_b =
                    compute_gizmo_ground_y(clamped_b.y, map.height(clamped_b.x, clamped_b.z));
                let pos_b = Vector3::new(clamped_b.x, gy_b, clamped_b.z);
                self.zipline_pos_a = raw_a;
                self.zipline_pos_b = pos_b;
                self.zipline_post_a_placed = true;
                self.zipline_linked_local = true;
                self.zipline_remaining_secs = cable_lifetime_secs.max(5.0);
                self.zipline_max_span_m = max_span_m;
                self.zipline_speed_mps = zip_speed_mps;
                self.zipline_ride_active = false;
                self.zipline_ride_cd_secs = 0.25;
                if self.zipline_post_a.is_instance_valid() {
                    self.zipline_post_a.set_global_position(raw_a);
                    self.zipline_post_a.set_visible(true);
                }
                if self.zipline_post_b.is_instance_valid() {
                    self.zipline_post_b.set_global_position(pos_b);
                    self.zipline_post_b.set_visible(true);
                }
                let top_a = raw_a + Vector3::new(0.0, ZIPLINE_POST_HEIGHT_M, 0.0);
                let top_b = pos_b + Vector3::new(0.0, ZIPLINE_POST_HEIGHT_M, 0.0);
                update_beam_mesh(&mut self.zipline_cable, top_a, top_b, 0.11);
                juice.spawn_light_flash(top_b, Color::from_rgb(0.32, 0.94, 1.0), 4.6, 11.0, 0.30);
                juice.emit_burst(
                    top_b,
                    ParticleStyle::Spark,
                    18,
                    Color::from_rgb(0.32, 0.94, 1.0),
                    8.0,
                    0.14,
                    2.5,
                );
                audio.play(SfxKind::ZiplineZip, 0.0, -1.0);
                camera.add_fov_punch(5.0);
                true
            }

            _ => false,
        }
    }

    // -----------------------------------------------------------------------
    // 60 Hz fixed-tick step for all active Pack 4A gizmos
    // -----------------------------------------------------------------------

    /// Advance every live Pack 4A gizmo by one fixed physics step (`dt`), respecting `TimeFreeze`.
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
        let world_dt = safe_dt * outcome.world_time_scale.clamp(0.0, 1.0);
        self.vfx_time_secs += safe_dt;
        self.pulse_accum_secs += safe_dt;
        let pulse_ready = if self.pulse_accum_secs >= PACK4A_PULSE_INTERVAL_SECS {
            self.pulse_accum_secs -= PACK4A_PULSE_INTERVAL_SECS;
            true
        } else {
            false
        };

        let fpos = ferret.pos();
        let fwd = flat_forward_or_default(ferret.forward());
        let chaos_mult = ferret.gear.chaos_score_mult();

        // 100. Pinball bumpers
        self.step_pinball_bumpers(
            safe_dt,
            world_dt,
            fpos,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            chaos_mult,
            nearest_landmark,
            juice,
        );

        // 101. Stormcloud mini thunderhead
        self.step_stormcloud(
            world_dt, props, npcs, queue, chaos, activities, audio, map, chaos_mult, juice,
        );

        // 102. Giant domino sequential cascade
        self.step_dominoes(
            world_dt, props, npcs, queue, chaos, activities, audio, camera, chaos_mult, juice,
        );

        // 103. Juggler figure-8 orbit & natural finish spike
        self.step_juggler(
            world_dt,
            outcome,
            fpos,
            fwd,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            chaos_mult,
            nearest_landmark,
            juice,
        );

        // 104. Cuckoo clock 5-beat punch tower
        self.step_cuckoo_clock(
            world_dt, props, npcs, queue, chaos, activities, audio, camera, chaos_mult, juice,
        );

        // 105. Subterranean mole burrow & eruption geyser
        self.step_mole_burrow(
            safe_dt, outcome, fpos, ferret, props, npcs, queue, chaos, activities, audio, camera,
            map, chaos_mult, juice,
        );

        // 106. Orbital ion sky-strike lock beacon & towering sky laser
        self.step_orbital_strike(
            safe_dt,
            outcome,
            pulse_ready,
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

        // 107. Puppeteer marionette mirror strings
        self.step_puppeteer(
            world_dt, outcome, fpos, npcs, queue, chaos, activities, audio, chaos_mult, juice,
        );

        // 108. Twin-blade chopper VTOL hover & downwash ring
        self.step_chopper_hover(
            safe_dt,
            world_dt,
            outcome,
            pulse_ready,
            fpos,
            fwd,
            ferret,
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

        // 109. Volcano magma mortars & sizzling lava puddles
        self.step_volcano_mortars(
            world_dt, props, npcs, queue, chaos, activities, audio, map, chaos_mult, juice,
        );

        // 110. Saturn-ring counter-spin & opposite tangential slingshot
        self.step_saturn_rings(
            world_dt, outcome, fpos, props, npcs, queue, chaos, activities, audio, camera,
            chaos_mult, juice,
        );

        // 111. X-Ray scan cone & treasure pop arcs
        self.step_xray_scan(safe_dt, world_dt, map);

        // 112. Auctioneer LOT #1 scrum & giant gavel slam
        self.step_auction_scrum(
            safe_dt,
            outcome,
            pulse_ready,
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

        // 113. Submarine clockwork homing torpedo
        self.step_torpedo(
            world_dt, props, npcs, queue, chaos, activities, audio, camera, map, chaos_mult, juice,
        );

        // 114. Retro 3D anaglyph echoes & snap pop
        self.step_anaglyph(
            outcome, fwd, props, npcs, queue, chaos, activities, audio, camera, chaos_mult, juice,
        );

        // 115. Plasma arc-welder rigid sculpture cluster
        self.step_arc_welder(world_dt, fpos, props, juice);

        // 116. Opera sniper 500 kg anvil drop
        self.step_opera_anvil(
            safe_dt, world_dt, props, npcs, queue, chaos, activities, audio, camera, chaos_mult,
            juice,
        );

        // 117. Expanding bouncy soap-foam hills
        self.step_foam_hills(
            safe_dt, world_dt, fpos, ferret, props, npcs, queue, chaos, activities, audio,
            chaos_mult, juice,
        );

        // 118. Pied-piper breadcrumb marching band
        self.step_parade_march(
            safe_dt, world_dt, outcome, fpos, npcs, queue, chaos, activities, audio, chaos_mult,
            juice,
        );

        // 119. Thermal NVG multi-lock micro-dart ripple
        self.step_thermal_darts(
            world_dt, fpos, props, npcs, queue, chaos, activities, audio, chaos_mult, juice,
        );

        // 120. Acrobat fulcrum seesaw launchers
        self.step_seesaws(
            safe_dt,
            world_dt,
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
            nearest_landmark,
            juice,
        );

        // 121. Factory motorized conveyor strips
        self.step_conveyors(
            safe_dt,
            world_dt,
            pulse_ready,
            fpos,
            ferret,
            props,
            npcs,
            queue,
            audio,
            juice,
        );

        // 122. Pop-up chrome toaster heat & giant toast slices
        self.step_toaster(
            world_dt, outcome, fpos, fwd, ferret, props, npcs, queue, chaos, activities, audio,
            camera, chaos_mult, juice,
        );

        // 123. Turbo stunt-kite parasail figure-8 swoops
        self.step_stunt_kite(
            safe_dt,
            world_dt,
            outcome,
            pulse_ready,
            fpos,
            fwd,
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

        // 124. Dual-post zipline cable & rideable pulley
        self.step_zipline(
            safe_dt,
            world_dt,
            pulse_ready,
            fpos,
            ferret,
            props,
            npcs,
            queue,
            audio,
            camera,
            juice,
        );
    }

    // -----------------------------------------------------------------------
    // Per-ability step helpers
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn step_pinball_bumpers(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        fpos: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        chaos_mult: f32,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.bumpers.iter().any(|b| b.active) {
            return;
        }
        let mut new_ragdoll_budget = if npcs.is_time_frozen() {
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
        } else {
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
                .min(RAGDOLL_POOL_SOFT_CAP.saturating_sub(npcs.active_ragdoll_count()))
        };
        let mut active_positions = [Vector3::ZERO; BUMPER_POOL_CAP];
        let mut active_flags = [false; BUMPER_POOL_CAP];
        for (i, b) in self.bumpers.iter().enumerate() {
            active_positions[i] = b.pos;
            active_flags[i] = b.active;
        }

        for i in 0..BUMPER_POOL_CAP {
            if !self.bumpers[i].active {
                continue;
            }
            self.bumpers[i].remaining_secs -= world_dt;
            self.bumpers[i].ferret_cd_secs = (self.bumpers[i].ferret_cd_secs - safe_dt).max(0.0);
            self.bumpers[i].world_cd_secs = (self.bumpers[i].world_cd_secs - world_dt).max(0.0);
            self.bumpers[i].pulse_secs = (self.bumpers[i].pulse_secs - safe_dt).max(0.0);
            if self.bumpers[i].remaining_secs <= 0.0 {
                self.bumpers[i].active = false;
                hide_node(&mut self.bumpers[i].node);
                continue;
            }

            let bpos = self.bumpers[i].pos;
            let rad = self.bumpers[i].radius_m;
            let ricochet_speed = self.bumpers[i].ricochet_speed_mps;

            // Find nearest OTHER active bumper to aim pinball-to-pinball hyper-ricochets!
            let mut next_bumper: Option<[f32; 3]> = None;
            let mut best_sq = f32::INFINITY;
            for j in 0..BUMPER_POOL_CAP {
                if j == i || !active_flags[j] {
                    continue;
                }
                let dsq = (active_positions[j] - bpos).length_squared();
                if dsq > 1.0 && dsq < best_sq {
                    best_sq = dsq;
                    next_bumper = Some([
                        active_positions[j].x,
                        active_positions[j].y,
                        active_positions[j].z,
                    ]);
                }
            }

            // Ferret bumper bounce
            let fdiff = fpos - bpos;
            if self.bumpers[i].ferret_cd_secs <= 0.0
                && fdiff.y.abs() < 1.6
                && (fdiff.x * fdiff.x + fdiff.z * fdiff.z) <= (rad + 0.35) * (rad + 0.35)
            {
                let v = arr_to_vec3(compute_bumper_ricochet_vel(
                    [bpos.x, bpos.y, bpos.z],
                    [fpos.x, fpos.y, fpos.z],
                    next_bumper,
                    ricochet_speed * 0.92,
                    ABILITY_MAX_FERRET_SPEED_MPS,
                ));
                apply_ferret_velocity(ferret, v);
                self.bumpers[i].ferret_cd_secs = 0.28;
                self.bumpers[i].pulse_secs = 0.26;
                self.bumpers[i].ding_chain = self.bumpers[i].ding_chain.saturating_add(1).min(8);
                let pitch_off = (self.bumpers[i].ding_chain as f32) * 0.06;
                audio.play(SfxKind::PinballDing, pitch_off, -1.0);
                juice.spawn_light_flash(
                    bpos + Vector3::new(0.0, 0.7, 0.0),
                    Color::from_rgb(1.0, 0.28, 0.72),
                    4.5,
                    8.5,
                    0.22,
                );
                juice.emit_burst(
                    bpos + Vector3::new(0.0, 0.6, 0.0),
                    ParticleStyle::Spark,
                    14,
                    Color::from_rgb(1.0, 0.88, 0.24),
                    8.5,
                    0.13,
                    2.5,
                );
                chaos.award_stunt(
                    "PINBALL RICOCHET!",
                    scale_points(65, chaos_mult),
                    Some(nearest_landmark),
                );
            }

            // Props & NPCs bumper hyper-ricochet (single-pass position cache, zero secondary FFI lookups)
            if world_dt > 0.0 && self.bumpers[i].world_cd_secs <= 0.0 {
                let trig_r = rad + 0.55;
                let trig_r_sq = trig_r * trig_r;
                self.scratch_prop_poses.clear();
                for p in &props.props {
                    if self.scratch_prop_poses.len() >= 6 {
                        break;
                    }
                    if p.pinned_by_mjolnir
                        || !p.body.is_instance_valid()
                        || !p.body.is_inside_tree()
                    {
                        continue;
                    }
                    let ppos = p.body.get_global_position();
                    if (ppos - bpos).length_squared() <= trig_r_sq {
                        self.scratch_prop_poses.push((p.rid_id, ppos));
                    }
                }
                self.scratch_npc_poses.clear();
                for npc in &npcs.npcs {
                    if self.scratch_npc_poses.len() >= 6 {
                        break;
                    }
                    if npc.is_grabbed() || npc.pinned_by_mjolnir {
                        continue;
                    }
                    let npos = npc.current_pos();
                    if (npos - bpos).length_squared() <= trig_r_sq {
                        self.scratch_npc_poses.push((npc.id, npos));
                    }
                }
                let mut bounced = false;
                let mut prop_hits = 0_usize;
                for &(rid, ppos) in &self.scratch_prop_poses {
                    let v = arr_to_vec3(compute_bumper_ricochet_vel(
                        [bpos.x, bpos.y, bpos.z],
                        [ppos.x, ppos.y, ppos.z],
                        next_bumper,
                        ricochet_speed,
                        ABILITY_MAX_PROP_IMPULSE_MPS,
                    ));
                    if props.slam_prop_by_rid_id(rid, v, queue) {
                        prop_hits += 1;
                        bounced = true;
                    }
                }
                self.scratch_npc_hits.clear();
                for &(id, npos) in &self.scratch_npc_poses {
                    let already_rag = npcs.npc_is_ragdolled(id);
                    if !already_rag && new_ragdoll_budget == 0 {
                        continue;
                    }
                    let v = arr_to_vec3(compute_bumper_ricochet_vel(
                        [bpos.x, bpos.y, bpos.z],
                        [npos.x, npos.y, npos.z],
                        next_bumper,
                        ricochet_speed * 0.88,
                        ABILITY_MAX_PROP_IMPULSE_MPS,
                    ));
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, v, queue) {
                        if !already_rag {
                            new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                        }
                        self.scratch_npc_hits.push(hit);
                        bounced = true;
                    }
                }
                if prop_hits > 0 {
                    activities.on_prop_impact(prop_hits as u32);
                }
                award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
                if bounced {
                    self.bumpers[i].world_cd_secs = 0.24;
                    self.bumpers[i].pulse_secs = 0.28;
                    self.bumpers[i].ding_chain =
                        self.bumpers[i].ding_chain.saturating_add(1).min(8);
                    audio.play(
                        SfxKind::PinballDing,
                        (self.bumpers[i].ding_chain as f32) * 0.06,
                        -1.5,
                    );
                    juice.emit_burst(
                        bpos + Vector3::new(0.0, 0.6, 0.0),
                        ParticleStyle::Spark,
                        12,
                        Color::from_rgb(0.32, 0.94, 1.0),
                        8.0,
                        0.12,
                        2.5,
                    );
                }
            }

            let pulse_scale = 1.0 + (self.bumpers[i].pulse_secs / 0.28).clamp(0.0, 1.0) * 0.38;
            if self.bumpers[i].cap_mesh.is_instance_valid() {
                self.bumpers[i].cap_mesh.set_scale(Vector3::new(
                    1.05 * pulse_scale,
                    0.32,
                    1.05 * pulse_scale,
                ));
            }
            if self.bumpers[i].ring_mesh.is_instance_valid() {
                self.bumpers[i].ring_mesh.set_scale(Vector3::new(
                    1.15 * pulse_scale,
                    0.35,
                    1.15 * pulse_scale,
                ));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_stormcloud(
        &mut self,
        world_dt: f32,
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
        if !self.stormcloud_active_local || world_dt <= 0.0 {
            return;
        }
        self.stormcloud_remaining_secs -= world_dt;
        if self.stormcloud_remaining_secs <= 0.0 {
            self.stormcloud_active_local = false;
            hide_node(&mut self.stormcloud_node);
            return;
        }
        self.stormcloud_pos.x += self.stormcloud_dir.x * self.stormcloud_drift_mps * world_dt;
        self.stormcloud_pos.z += self.stormcloud_dir.z * self.stormcloud_drift_mps * world_dt;
        let gy = compute_gizmo_ground_y(
            self.stormcloud_pos.y - 5.2,
            map.height(self.stormcloud_pos.x, self.stormcloud_pos.z),
        );
        self.stormcloud_pos.y = gy + 5.2 + (self.vfx_time_secs * 2.8).sin() * 0.25;
        if self.stormcloud_node.is_instance_valid() {
            self.stormcloud_node
                .set_global_position(self.stormcloud_pos);
            self.stormcloud_node
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 0.45, 0.0));
        }

        // Pouring rain stream below cloud
        self.stormcloud_rain_accum_secs += world_dt;
        if self.stormcloud_rain_accum_secs >= 0.10 {
            self.stormcloud_rain_accum_secs = 0.0;
            juice.emit_directional(
                self.stormcloud_pos - Vector3::new(0.0, 0.45, 0.0),
                Vector3::DOWN,
                0.42,
                ParticleStyle::Splash,
                6,
                Color::from_rgb(0.42, 0.78, 1.0),
                11.0,
                0.10,
                1.3,
            );
        }

        // Periodic jagged 3D lightning strike downward!
        self.stormcloud_zap_accum_secs += world_dt;
        if self.stormcloud_zap_accum_secs >= self.stormcloud_zap_interval_secs {
            self.stormcloud_zap_accum_secs -= self.stormcloud_zap_interval_secs;
            let ground_center =
                Vector3::new(self.stormcloud_pos.x, gy + 0.2, self.stormcloud_pos.z);
            npcs.collect_npcs_in_cone(
                ground_center,
                Vector3::FORWARD,
                self.stormcloud_zap_radius_m,
                FULL_SPHERE_COS,
                1,
                &mut self.scratch_npcs,
            );
            props.collect_props_in_cone(
                ground_center,
                Vector3::FORWARD,
                self.stormcloud_zap_radius_m,
                FULL_SPHERE_COS,
                1,
                &mut self.scratch_props,
            );
            let strike_pos = if let Some(t) = pick_closer_target(
                ground_center,
                self.scratch_npcs.first().copied(),
                self.scratch_props.first().copied(),
                props,
                npcs,
            ) && let Some(tp) = target_world_pos(t, props, npcs)
            {
                tp
            } else {
                ground_center
            };
            juice.spawn_lightning_arc(
                self.stormcloud_pos - Vector3::new(0.0, 0.35, 0.0),
                strike_pos,
                0.30,
            );
            juice.spawn_impact_shockwave(strike_pos, VFX_COLOR_SLOT_CYAN, 3.8, 0.35, false);
            juice.emit_burst(
                strike_pos,
                ParticleStyle::Spark,
                14,
                Color::from_rgb(0.45, 0.94, 1.0),
                8.2,
                0.13,
                2.7,
            );
            let p_hits = props.apply_radial_impulse_with_freeze(
                strike_pos,
                3.6,
                self.stormcloud_zap_power_mps,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                strike_pos,
                3.4,
                self.stormcloud_zap_power_mps * 0.9,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            audio.play(SfxKind::ElectricZap, 0.0, -2.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_dominoes(
        &mut self,
        world_dt: f32,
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
        if world_dt <= 0.0 {
            return;
        }
        let mut trigger_next_idx: Option<usize> = None;
        let mut finale_pos: Option<Vector3> = None;

        for i in 0..DOMINO_POOL_CAP {
            let slot = &mut self.dominoes[i];
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_node(&mut slot.node);
                continue;
            }
            if slot.falling && !slot.fallen {
                slot.tilt_rad = (slot.tilt_rad + 4.8 * world_dt).min(FRAC_PI_2);
                if slot.node.is_instance_valid() {
                    slot.node
                        .set_rotation(Vector3::new(slot.tilt_rad, slot.yaw_rad, 0.0));
                }
                if !slot.triggered_next && slot.tilt_rad >= 0.62 {
                    slot.triggered_next = true;
                    let hit_pt = slot.pos + slot.fwd * 1.1 + Vector3::new(0.0, 0.8, 0.0);
                    let p_hits = props.apply_radial_impulse_with_freeze(hit_pt, 2.8, 17.5, queue);
                    let n_hits =
                        npcs.trigger_ragdoll_in_radius_with_freeze(hit_pt, 2.6, 16.0, queue);
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                    juice.emit_burst(
                        hit_pt,
                        ParticleStyle::Spark,
                        8,
                        Color::from_rgb(1.0, 0.94, 0.72),
                        6.4,
                        0.12,
                        2.1,
                    );
                    audio.play(SfxKind::DominoClack, (i as f32) * 0.05, -2.0);
                    if i + 1 < DOMINO_POOL_CAP {
                        trigger_next_idx = Some(i + 1);
                    }
                }
                if slot.tilt_rad >= FRAC_PI_2 - 0.02 {
                    slot.fallen = true;
                    if i + 1 == DOMINO_POOL_CAP && !self.domino_finale_fired {
                        self.domino_finale_fired = true;
                        finale_pos = Some(slot.pos + slot.fwd * 1.2 + Vector3::new(0.0, 0.6, 0.0));
                    }
                }
            }
        }

        if let Some(next_i) = trigger_next_idx
            && self.dominoes[next_i].active
        {
            self.dominoes[next_i].falling = true;
        }
        if let Some(fpt) = finale_pos {
            let p_hits = props.apply_radial_impulse_with_freeze(
                fpt,
                self.domino_finale_radius_m,
                self.domino_finale_power_mps,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                fpt,
                self.domino_finale_radius_m * 0.9,
                self.domino_finale_power_mps * 0.9,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            juice.spawn_impact_shockwave(
                fpt,
                VFX_COLOR_SLOT_GOLD,
                self.domino_finale_radius_m,
                0.60,
                true,
            );
            juice.emit_confetti(fpt, 26, 9.5);
            juice.spawn_light_flash(fpt, Color::from_rgb(1.0, 0.86, 0.28), 6.2, 14.0, 0.36);
            juice.trigger_hitstop(0.045);
            juice.trigger_screen_flash(0.55, [1.0, 0.88, 0.32]);
            audio.play(SfxKind::CannonBoom, 0.0, -1.0);
            camera.add_shake(0.45);
            camera.add_fov_punch(7.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_juggler(
        &mut self,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        fwd: Vector3,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.juggler_active && self.juggler_active_local {
            for i in 0..JUGGLER_POOL_CAP {
                let slot_pos = arr_to_vec3(compute_juggler_figure8_pos(
                    [fpos.x, fpos.y, fpos.z],
                    [fwd.x, fwd.y, fwd.z],
                    i,
                    self.vfx_time_secs,
                ));
                if self.juggler_orbs[i].is_instance_valid() {
                    self.juggler_orbs[i].set_global_position(slot_pos);
                    self.juggler_orbs[i].set_visible(true);
                }
                if world_dt > 0.0
                    && let Some(target) = self.juggler_targets[i]
                {
                    match target {
                        TrackedTarget::Prop(rid) => {
                            if !props.hover_prop_by_rid_id(rid, slot_pos, JUGGLER_HOVER_GAIN) {
                                self.juggler_targets[i] = None;
                            }
                        }
                        TrackedTarget::Npc(id) => {
                            if !npcs.hover_npc_by_id(id, slot_pos, JUGGLER_HOVER_GAIN) {
                                self.juggler_targets[i] = None;
                            }
                        }
                    }
                }
            }
        } else if outcome.juggler_just_spiked && self.juggler_active_local {
            let speed = self.juggler_spike_speed_mps;
            self.execute_juggler_spike(
                fpos,
                fwd,
                speed,
                props,
                npcs,
                queue,
                chaos,
                activities,
                audio,
                camera,
                chaos_mult,
                nearest_landmark,
                juice,
            );
        } else if self.juggler_active_local {
            self.juggler_active_local = false;
            self.juggler_targets = [None; JUGGLER_POOL_CAP];
            for o in &mut self.juggler_orbs {
                hide_mesh(o);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_juggler_spike(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        spike_speed_mps: f32,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        chaos_mult: f32,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        self.juggler_active_local = false;
        for o in &mut self.juggler_orbs {
            hide_mesh(o);
        }
        let mut spiked_first = false;
        let mut prop_hits = 0_usize;
        self.scratch_npc_hits.clear();
        for slot in &mut self.juggler_targets {
            if let Some(target) = slot.take() {
                let vel = if !spiked_first {
                    spiked_first = true;
                    arr_to_vec3(clamp_vec3_len(
                        [fwd.x * spike_speed_mps, 6.8, fwd.z * spike_speed_mps],
                        ABILITY_MAX_PROP_IMPULSE_MPS,
                    ))
                } else {
                    arr_to_vec3(clamp_vec3_len(
                        [fwd.x * 14.0, 9.5, fwd.z * 14.0],
                        ABILITY_MAX_PROP_IMPULSE_MPS,
                    ))
                };
                match target {
                    TrackedTarget::Prop(rid) => {
                        if props.slam_prop_by_rid_id(rid, vel, queue) {
                            prop_hits += 1;
                        }
                    }
                    TrackedTarget::Npc(id) => {
                        if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, vel, queue) {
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
        let burst_pos = fpos + fwd * 1.4 + Vector3::new(0.0, 2.2, 0.0);
        juice.emit_confetti(burst_pos, 22, 8.5);
        juice.spawn_impact_shockwave(burst_pos, VFX_COLOR_SLOT_GOLD, 5.2, 0.42, false);
        audio.play(SfxKind::BoingSpring, 0.0, -1.0);
        camera.add_fov_punch(6.5);
        if spiked_first {
            chaos.award_stunt(
                "VOLLEYBALL ACE SPIKE!",
                scale_points(150, chaos_mult),
                Some(nearest_landmark),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_cuckoo_clock(
        &mut self,
        world_dt: f32,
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
        if !self.cuckoo_active_local || world_dt <= 0.0 {
            return;
        }
        self.cuckoo_elapsed_secs += world_dt;
        self.cuckoo_punch_anim_secs = (self.cuckoo_punch_anim_secs - world_dt).max(0.0);

        let next_beat_time = (self.cuckoo_beats_fired as f32) * self.cuckoo_beat_interval_secs;
        if self.cuckoo_beats_fired < self.cuckoo_beat_count
            && self.cuckoo_elapsed_secs >= next_beat_time
        {
            self.cuckoo_beats_fired += 1;
            let is_finale = self.cuckoo_beats_fired >= self.cuckoo_beat_count;
            self.fire_cuckoo_beat(
                is_finale, props, npcs, queue, chaos, activities, audio, camera, chaos_mult, juice,
            );
        }

        if self.cuckoo_punch_anim_secs > 0.0 {
            let frac = (self.cuckoo_punch_anim_secs / 0.38).clamp(0.0, 1.0);
            let ext = (1.0 - (frac - 0.5).abs() * 2.0).clamp(0.15, 1.0) * self.cuckoo_punch_reach_m;
            let start = self.cuckoo_pos + Vector3::new(0.0, 1.65, 0.0);
            let tip = start + self.cuckoo_dir * ext;
            update_beam_mesh(&mut self.cuckoo_spring_bar, start, tip, 0.14);
            if self.cuckoo_bird.is_instance_valid() {
                self.cuckoo_bird.set_global_position(tip);
                self.cuckoo_bird.set_scale(Vector3::splat(0.45));
                self.cuckoo_bird.set_visible(true);
            }
        } else {
            hide_mesh(&mut self.cuckoo_spring_bar);
            hide_mesh(&mut self.cuckoo_bird);
        }

        if self.cuckoo_elapsed_secs >= self.cuckoo_duration_secs + 0.35 {
            self.cuckoo_active_local = false;
            hide_node(&mut self.cuckoo_tower);
            hide_mesh(&mut self.cuckoo_spring_bar);
            hide_mesh(&mut self.cuckoo_bird);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fire_cuckoo_beat(
        &mut self,
        is_finale: bool,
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
        self.cuckoo_punch_anim_secs = 0.38;
        let punch_origin = self.cuckoo_pos + Vector3::new(0.0, 1.4, 0.0);
        let tip = punch_origin + self.cuckoo_dir * self.cuckoo_punch_reach_m;
        let p_hits = props.apply_cone_impulse_with_freeze(
            punch_origin,
            self.cuckoo_dir,
            self.cuckoo_punch_reach_m + 1.5,
            0.70,
            self.cuckoo_punch_power_mps,
            9.5,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            tip,
            3.2,
            self.cuckoo_punch_power_mps * 0.9,
            queue,
        );
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        juice.emit_burst(
            tip,
            ParticleStyle::Spark,
            12,
            Color::from_rgb(1.0, 0.84, 0.24),
            7.5,
            0.13,
            2.4,
        );
        audio.play(SfxKind::CuckooChime, 0.0, -1.5);

        if is_finale {
            let gong_p = props.apply_radial_impulse_with_freeze(
                self.cuckoo_pos,
                self.cuckoo_gong_radius_m,
                self.cuckoo_gong_power_mps,
                queue,
            );
            let gong_n = npcs.trigger_ragdoll_in_radius_with_freeze(
                self.cuckoo_pos,
                self.cuckoo_gong_radius_m * 0.9,
                self.cuckoo_gong_power_mps * 0.9,
                queue,
            );
            if gong_p > 0 {
                activities.on_prop_impact(gong_p as u32);
            }
            award_npc_hits(&gong_n, chaos_mult, chaos, activities, audio);
            juice.spawn_impact_shockwave(
                self.cuckoo_pos + Vector3::new(0.0, 0.6, 0.0),
                VFX_COLOR_SLOT_GOLD,
                self.cuckoo_gong_radius_m,
                0.55,
                true,
            );
            audio.play(SfxKind::WreckingGong, 0.0, -1.0);
            camera.add_shake(0.38);
            camera.add_fov_punch(6.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_mole_burrow(
        &mut self,
        safe_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        let gy = compute_gizmo_ground_y(fpos.y, map.height(fpos.x, fpos.z));
        let mpos = Vector3::new(fpos.x, gy + 0.06, fpos.z);
        if outcome.mole_burrow_active {
            if self.mole_mound.is_instance_valid() {
                self.mole_mound.set_global_position(mpos);
                self.mole_mound
                    .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 3.5, 0.0));
                self.mole_mound.set_visible(true);
            }
            if self.mole_ring.is_instance_valid() {
                self.mole_ring
                    .set_global_position(mpos + Vector3::new(0.0, 0.06, 0.0));
                self.mole_ring.set_visible(true);
            }
            self.mole_dust_accum_secs += safe_dt;
            if self.mole_dust_accum_secs >= 0.14 {
                self.mole_dust_accum_secs = 0.0;
                juice.emit_burst(
                    mpos + Vector3::new(0.0, 0.22, 0.0),
                    ParticleStyle::Smoke,
                    6,
                    Color::from_rgb(0.55, 0.38, 0.22),
                    4.2,
                    0.20,
                    1.0,
                );
            }
        } else if outcome.mole_burrow_just_erupted {
            hide_node(&mut self.mole_mound);
            hide_mesh(&mut self.mole_ring);
            let p_hits = props.apply_radial_impulse_with_freeze(
                mpos,
                self.mole_geyser_radius_m,
                self.mole_geyser_out_mps + self.mole_geyser_up_mps * 0.5,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                mpos,
                self.mole_geyser_radius_m * 0.9,
                self.mole_geyser_up_mps,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            let cur_v = ferret.live_velocity();
            apply_ferret_velocity(ferret, Vector3::new(cur_v.x, 14.5, cur_v.z));
            juice.spawn_impact_shockwave(
                mpos,
                VFX_COLOR_SLOT_GOLD,
                self.mole_geyser_radius_m,
                0.55,
                true,
            );
            juice.emit_burst(
                mpos + Vector3::new(0.0, 0.5, 0.0),
                ParticleStyle::Smoke,
                22,
                Color::from_rgb(0.56, 0.40, 0.22),
                9.5,
                0.28,
                1.2,
            );
            juice.emit_burst(
                mpos + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Spark,
                18,
                Color::from_rgb(1.0, 0.80, 0.22),
                10.5,
                0.15,
                2.5,
            );
            audio.play(SfxKind::CannonBoom, 0.0, -1.0);
            camera.add_shake(0.45);
            camera.add_fov_punch(7.0);
        } else {
            hide_node(&mut self.mole_mound);
            hide_mesh(&mut self.mole_ring);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_orbital_strike(
        &mut self,
        safe_dt: f32,
        outcome: &AbilityTickOutcome,
        pulse_ready: bool,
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
        if outcome.orbital_strike_locking && self.orbital_locking_local {
            self.orbital_lock_elapsed_secs += safe_dt;
            let remain_frac = (1.0 - self.orbital_lock_elapsed_secs / self.orbital_lock_total_secs)
                .clamp(0.15, 1.0);
            self.position_orbital_beacon(remain_frac);
            if pulse_ready {
                npcs.trigger_red_dot_chase(
                    self.orbital_target_pos,
                    self.orbital_lure_radius_m,
                    0.6,
                );
                juice.emit_burst(
                    self.orbital_target_pos + Vector3::new(0.0, 0.4, 0.0),
                    ParticleStyle::FloatingGlow,
                    6,
                    Color::from_rgb(0.24, 0.92, 1.0),
                    4.8,
                    0.15,
                    2.6,
                );
            }
        } else if outcome.orbital_strike_just_fired && self.orbital_locking_local {
            self.orbital_locking_local = false;
            hide_mesh(&mut self.orbital_beacon_ring);
            hide_mesh(&mut self.orbital_cross_a);
            hide_mesh(&mut self.orbital_cross_b);
            self.orbital_beam_timer_secs = 0.65;

            let hit = self.orbital_target_pos;
            let top = hit + Vector3::new(0.0, self.orbital_beam_height_m, 0.0);
            update_beam_mesh(&mut self.orbital_sky_beam, hit, top, 2.2);

            let p_hits = props.apply_radial_impulse_with_freeze(
                hit,
                self.orbital_beam_radius_m,
                self.orbital_blast_power_mps,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                hit,
                self.orbital_beam_radius_m * 0.92,
                self.orbital_blast_power_mps * 0.9,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            juice.spawn_impact_shockwave(hit, VFX_COLOR_SLOT_CYAN, 11.0, 0.65, true);
            juice.spawn_light_flash(
                hit + Vector3::new(0.0, 2.5, 0.0),
                Color::from_rgb(0.22, 0.94, 1.0),
                8.5,
                20.0,
                0.45,
            );
            juice.emit_burst(
                hit + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Spark,
                32,
                Color::from_rgb(0.32, 0.96, 1.0),
                14.0,
                0.18,
                3.0,
            );
            juice.trigger_hitstop(0.055);
            juice.trigger_screen_flash(0.70, [0.28, 0.92, 1.0]);
            audio.play(SfxKind::OrbitalIon, 0.0, 0.0);
            audio.play(SfxKind::CannonBoom, 0.05, -0.5);
            camera.add_shake(0.60);
            camera.add_fov_punch(8.5);
        } else if self.orbital_locking_local {
            self.orbital_locking_local = false;
            hide_mesh(&mut self.orbital_beacon_ring);
            hide_mesh(&mut self.orbital_cross_a);
            hide_mesh(&mut self.orbital_cross_b);
        }

        if self.orbital_beam_timer_secs > 0.0 {
            self.orbital_beam_timer_secs = (self.orbital_beam_timer_secs - safe_dt).max(0.0);
            if self.orbital_beam_timer_secs <= 0.0 {
                hide_mesh(&mut self.orbital_sky_beam);
            } else {
                let taper = (self.orbital_beam_timer_secs / 0.65).clamp(0.15, 1.0);
                let top =
                    self.orbital_target_pos + Vector3::new(0.0, self.orbital_beam_height_m, 0.0);
                update_beam_mesh(
                    &mut self.orbital_sky_beam,
                    self.orbital_target_pos,
                    top,
                    2.2 * taper,
                );
            }
        }
    }

    fn position_orbital_beacon(&mut self, shrink_frac: f32) {
        let p = self.orbital_target_pos;
        let r = 1.2 + shrink_frac * 4.8;
        if self.orbital_beacon_ring.is_instance_valid() {
            self.orbital_beacon_ring.set_global_position(p);
            self.orbital_beacon_ring.set_scale(Vector3::new(r, 0.35, r));
            self.orbital_beacon_ring
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 3.0, 0.0));
            self.orbital_beacon_ring.set_visible(true);
        }
        let rot = self.vfx_time_secs * 2.0;
        let d1 = Vector3::new(rot.cos(), 0.0, rot.sin()) * r;
        let d2 = Vector3::new(-rot.sin(), 0.0, rot.cos()) * r;
        update_beam_mesh(&mut self.orbital_cross_a, p - d1, p + d1, 0.09);
        update_beam_mesh(&mut self.orbital_cross_b, p - d2, p + d2, 0.09);
    }

    #[allow(clippy::too_many_arguments)]
    fn step_puppeteer(
        &mut self,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.puppeteer_active && self.puppeteer_active_local {
            let cross_pos = fpos + Vector3::new(0.0, 2.55, 0.0);
            if self.puppeteer_cross.is_instance_valid() {
                self.puppeteer_cross.set_global_position(cross_pos);
                self.puppeteer_cross
                    .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 2.2, 0.0));
                self.puppeteer_cross.set_visible(true);
            }
            let delta = fpos - self.puppeteer_prev_ferret_pos;
            self.puppeteer_prev_ferret_pos = fpos;

            for i in 0..PUPPETEER_POOL_CAP {
                if let Some(npc_id) = self.puppeteer_targets[i]
                    && let Some(npos) = npcs.npc_current_pos(npc_id)
                {
                    let target = npos + Vector3::new(delta.x * 1.25, delta.y * 1.4, delta.z * 1.25);
                    if world_dt > 0.0 && !npcs.hover_npc_by_id(npc_id, target, PUPPETEER_HOVER_GAIN)
                    {
                        self.puppeteer_targets[i] = None;
                    }
                    update_beam_mesh(
                        &mut self.puppeteer_cords[i],
                        cross_pos,
                        npos + Vector3::new(0.0, 1.35, 0.0),
                        0.05,
                    );
                } else {
                    hide_mesh(&mut self.puppeteer_cords[i]);
                }
            }
        } else if self.puppeteer_active_local {
            self.puppeteer_active_local = false;
            hide_node(&mut self.puppeteer_cross);
            self.scratch_npc_hits.clear();
            for i in 0..PUPPETEER_POOL_CAP {
                hide_mesh(&mut self.puppeteer_cords[i]);
                if let Some(npc_id) = self.puppeteer_targets[i].take() {
                    let pop = Vector3::new(0.0, self.puppeteer_release_pop_mps, 0.0);
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(npc_id, pop, queue) {
                        self.scratch_npc_hits.push(hit);
                    }
                }
            }
            award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
            juice.emit_confetti(fpos + Vector3::new(0.0, 1.8, 0.0), 18, 7.5);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_chopper_hover(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        pulse_ready: bool,
        fpos: Vector3,
        fwd: Vector3,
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
        if !outcome.heli_hover_active {
            hide_mesh(&mut self.heli_downwash_ring);
            return;
        }
        let gy = compute_gizmo_ground_y(fpos.y, map.height(fpos.x, fpos.z));
        let alt = (fpos.y - gy).max(0.0);
        let cur_vel = ferret.live_velocity();
        let next_vel = arr_to_vec3(compute_heli_hover_vel(
            [cur_vel.x, cur_vel.y, cur_vel.z],
            alt,
            [fwd.x, fwd.z],
            safe_dt,
        ));
        apply_ferret_velocity(ferret, next_vel);

        let ground_pos = Vector3::new(fpos.x, gy + 0.14, fpos.z);
        if self.heli_downwash_ring.is_instance_valid() {
            let pulse = 0.85 + 0.15 * (self.vfx_time_secs * 12.0).sin();
            let r = self.heli_downwash_radius_m * 0.65 * pulse;
            self.heli_downwash_ring.set_global_position(ground_pos);
            self.heli_downwash_ring.set_scale(Vector3::new(r, 0.35, r));
            self.heli_downwash_ring
                .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 7.5, 0.0));
            self.heli_downwash_ring.set_visible(true);
        }
        self.heli_rotor_accum_secs += safe_dt;
        if self.heli_rotor_accum_secs >= 0.42 {
            self.heli_rotor_accum_secs = 0.0;
            audio.play(SfxKind::HeliRotor, 0.0, -4.0);
        }
        if world_dt > 0.0 && pulse_ready {
            let p_hits = props.apply_radial_impulse_with_freeze(
                ground_pos,
                self.heli_downwash_radius_m,
                self.heli_downwash_power_mps * 0.55,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                ground_pos,
                self.heli_downwash_radius_m * 0.72,
                self.heli_downwash_power_mps * 0.50,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            juice.emit_directional(
                ground_pos + Vector3::new(0.0, 0.4, 0.0),
                Vector3::UP,
                1.2,
                ParticleStyle::Smoke,
                6,
                Color::from_rgb(0.82, 0.92, 0.98),
                5.5,
                0.22,
                1.0,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_volcano_mortars(
        &mut self,
        world_dt: f32,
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
        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.magma_mortars {
            match slot.stage {
                MagmaStage::Inactive => {}
                MagmaStage::Flying => {
                    slot.remaining_secs -= world_dt;
                    slot.vel.y -= MAGMA_GRAVITY_MPS2 * world_dt;
                    slot.pos += slot.vel * world_dt;
                    let gy = compute_gizmo_ground_y(slot.pos.y, map.height(slot.pos.x, slot.pos.z));
                    if slot.pos.y <= gy + 0.25 || slot.remaining_secs <= 0.0 {
                        slot.stage = MagmaStage::Puddle;
                        slot.pos.y = gy + 0.08;
                        slot.remaining_secs = slot.puddle_lifetime_secs;
                        slot.hop_cd_secs = 0.0;
                        hide_mesh(&mut slot.boulder_mesh);
                        if slot.puddle_mesh.is_instance_valid() {
                            slot.puddle_mesh.set_global_position(slot.pos);
                            slot.puddle_mesh.set_scale(Vector3::new(
                                slot.puddle_radius_m,
                                0.28,
                                slot.puddle_radius_m,
                            ));
                            slot.puddle_mesh.set_visible(true);
                        }
                        juice.emit_burst(
                            slot.pos + Vector3::new(0.0, 0.25, 0.0),
                            ParticleStyle::Spark,
                            12,
                            Color::from_rgb(1.0, 0.42, 0.08),
                            7.6,
                            0.14,
                            2.5,
                        );
                        juice.spawn_light_flash(
                            slot.pos + Vector3::new(0.0, 0.4, 0.0),
                            Color::from_rgb(1.0, 0.36, 0.06),
                            3.6,
                            7.5,
                            0.22,
                        );
                        audio.play(SfxKind::VolcanoMortar, 0.0, -3.5);
                    } else if slot.boulder_mesh.is_instance_valid() {
                        slot.boulder_mesh.set_global_position(slot.pos);
                    }
                }
                MagmaStage::Puddle => {
                    slot.remaining_secs -= world_dt;
                    slot.hop_cd_secs = (slot.hop_cd_secs - world_dt).max(0.0);
                    if slot.remaining_secs <= 0.0 {
                        slot.stage = MagmaStage::Inactive;
                        hide_mesh(&mut slot.puddle_mesh);
                        continue;
                    }
                    if slot.hop_cd_secs <= 0.0 {
                        slot.hop_cd_secs = 0.48;
                        let p_hits = props.apply_radial_impulse_with_freeze(
                            slot.pos,
                            slot.puddle_radius_m,
                            slot.hop_impulse_mps,
                            queue,
                        );
                        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                            slot.pos,
                            slot.puddle_radius_m,
                            slot.hop_impulse_mps,
                            queue,
                        );
                        if p_hits > 0 {
                            activities.on_prop_impact(p_hits as u32);
                        }
                        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                        juice.emit_burst(
                            slot.pos + Vector3::new(0.0, 0.15, 0.0),
                            ParticleStyle::Smoke,
                            3,
                            Color::from_rgb(1.0, 0.48, 0.14),
                            3.2,
                            0.18,
                            1.5,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_saturn_rings(
        &mut self,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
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
        if outcome.saturn_rings_active && self.saturn_active_local {
            let center = fpos + Vector3::new(0.0, 1.5, 0.0);
            if self.saturn_inner_ring.is_instance_valid() {
                self.saturn_inner_ring.set_global_position(center);
                self.saturn_inner_ring.set_rotation(Vector3::new(
                    0.32,
                    -self.vfx_time_secs * 3.4,
                    0.18,
                ));
                self.saturn_inner_ring.set_visible(true);
            }
            if self.saturn_outer_ring.is_instance_valid() {
                self.saturn_outer_ring.set_global_position(center);
                self.saturn_outer_ring.set_rotation(Vector3::new(
                    -0.32,
                    self.vfx_time_secs * 2.6,
                    -0.18,
                ));
                self.saturn_outer_ring.set_visible(true);
            }
            if world_dt > 0.0 {
                for slot in &mut self.saturn_targets {
                    if let Some((target, is_outer)) = *slot
                        && let Some(tpos) = target_world_pos(target, props, npcs)
                    {
                        let vel = arr_to_vec3(compute_saturn_ring_vel(
                            [fpos.x, fpos.y, fpos.z],
                            [tpos.x, tpos.y, tpos.z],
                            is_outer,
                            self.vfx_time_secs,
                        ));
                        let desired = tpos + vel * 0.12;
                        match target {
                            TrackedTarget::Prop(rid) => {
                                if !props.hover_prop_by_rid_id(rid, desired, SATURN_HOVER_GAIN) {
                                    *slot = None;
                                }
                            }
                            TrackedTarget::Npc(id) => {
                                if !npcs.hover_npc_by_id(id, desired, SATURN_HOVER_GAIN) {
                                    *slot = None;
                                }
                            }
                        }
                    }
                }
            }
        } else if outcome.saturn_rings_just_slingshot && self.saturn_active_local {
            self.saturn_active_local = false;
            hide_mesh(&mut self.saturn_inner_ring);
            hide_mesh(&mut self.saturn_outer_ring);
            let mut prop_hits = 0_usize;
            self.scratch_npc_hits.clear();
            for slot in &mut self.saturn_targets {
                if let Some((target, is_outer)) = slot.take()
                    && let Some(tpos) = target_world_pos(target, props, npcs)
                {
                    let rad = safe_dir_or(tpos - fpos, Vector3::RIGHT);
                    let sign = if is_outer { 1.0 } else { -1.0 };
                    let tang = Vector3::new(rad.z * sign, 0.0, -rad.x * sign);
                    let fling = arr_to_vec3(clamp_vec3_len(
                        [
                            (tang.x * 0.8 + rad.x * 0.4) * self.saturn_slingshot_power_mps,
                            9.5,
                            (tang.z * 0.8 + rad.z * 0.4) * self.saturn_slingshot_power_mps,
                        ],
                        ABILITY_MAX_PROP_IMPULSE_MPS,
                    ));
                    match target {
                        TrackedTarget::Prop(rid) => {
                            if props.slam_prop_by_rid_id(rid, fling, queue) {
                                prop_hits += 1;
                            }
                        }
                        TrackedTarget::Npc(id) => {
                            if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, fling, queue) {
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
            juice.spawn_impact_shockwave(
                fpos + Vector3::new(0.0, 1.0, 0.0),
                VFX_COLOR_SLOT_PURPLE,
                9.5,
                0.50,
                false,
            );
            juice.emit_confetti(fpos + Vector3::new(0.0, 1.5, 0.0), 22, 8.5);
            audio.play(SfxKind::WindWhoosh, 0.0, -1.0);
            camera.add_fov_punch(6.0);
        } else if self.saturn_active_local {
            self.saturn_active_local = false;
            self.saturn_targets = [None; SATURN_TARGET_CAP];
            hide_mesh(&mut self.saturn_inner_ring);
            hide_mesh(&mut self.saturn_outer_ring);
        }
    }

    fn step_xray_scan(&mut self, safe_dt: f32, world_dt: f32, map: &IslandMap) {
        if self.xray_timer_secs > 0.0 {
            self.xray_timer_secs = (self.xray_timer_secs - safe_dt).max(0.0);
            if self.xray_timer_secs <= 0.0 {
                hide_mesh(&mut self.xray_cone);
            }
        }
        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.xray_treasures {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            slot.vel.y -= TREASURE_GRAVITY_MPS2 * world_dt;
            slot.pos += slot.vel * world_dt;
            let gy = compute_gizmo_ground_y(slot.pos.y, map.height(slot.pos.x, slot.pos.z));
            if slot.pos.y < gy + 0.25 {
                slot.pos.y = gy + 0.25;
                slot.vel.y = (-slot.vel.y * 0.55).max(0.0);
                slot.vel.x *= 0.82;
                slot.vel.z *= 0.82;
            }
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.mesh);
            } else if slot.mesh.is_instance_valid() {
                slot.mesh.set_global_position(slot.pos);
                slot.mesh
                    .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 5.0, 0.0));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_auction_scrum(
        &mut self,
        safe_dt: f32,
        outcome: &AbilityTickOutcome,
        pulse_ready: bool,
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
        if outcome.auction_active {
            if let Some(t) = self.auction_target
                && let Some(p) = target_world_pos(t, props, npcs)
            {
                self.auction_pos = p;
            }
            self.position_auction_vfx(self.auction_pos);
            if pulse_ready {
                npcs.trigger_candy_scramble(self.auction_pos, self.auction_attract_radius_m, 0.8);
            }
        } else if outcome.auction_just_sold {
            hide_mesh(&mut self.auction_spotlight);
            hide_mesh(&mut self.auction_ring);
            self.auction_gavel_timer_secs = 0.55;
            let pos = self.auction_pos;
            if self.auction_gavel.is_instance_valid() {
                self.auction_gavel
                    .set_global_position(pos + Vector3::new(0.0, 0.8, 0.0));
                self.auction_gavel
                    .set_rotation(Vector3::new(0.95, 0.0, 0.0));
                self.auction_gavel.set_visible(true);
            }
            let p_hits = props.apply_radial_impulse_with_freeze(
                pos,
                self.auction_blast_radius_m,
                self.auction_blast_power_mps,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                pos,
                self.auction_blast_radius_m * 0.92,
                self.auction_blast_power_mps * 0.90,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            juice.spawn_impact_shockwave(
                pos,
                VFX_COLOR_SLOT_GOLD,
                self.auction_blast_radius_m,
                0.55,
                true,
            );
            juice.emit_confetti(pos + Vector3::new(0.0, 0.8, 0.0), 28, 9.2);
            juice.trigger_hitstop(0.042);
            audio.play(SfxKind::AuctionGavel, 0.0, 0.0);
            audio.play(SfxKind::CannonBoom, 0.04, -1.5);
            camera.add_shake(0.42);
            camera.add_fov_punch(6.5);
        } else {
            hide_mesh(&mut self.auction_spotlight);
            hide_mesh(&mut self.auction_ring);
        }

        if self.auction_gavel_timer_secs > 0.0 {
            self.auction_gavel_timer_secs = (self.auction_gavel_timer_secs - safe_dt).max(0.0);
            if self.auction_gavel_timer_secs <= 0.0 {
                hide_node(&mut self.auction_gavel);
            }
        }
    }

    fn position_auction_vfx(&mut self, pos: Vector3) {
        if self.auction_spotlight.is_instance_valid() {
            self.auction_spotlight
                .set_global_position(pos + Vector3::new(0.0, 3.2, 0.0));
            self.auction_spotlight
                .set_scale(Vector3::new(2.2, 6.4, 2.2));
            self.auction_spotlight.set_visible(true);
        }
        if self.auction_ring.is_instance_valid() {
            let pulse = 0.88 + 0.16 * (self.vfx_time_secs * 8.0).sin();
            self.auction_ring
                .set_global_position(pos + Vector3::new(0.0, 0.15, 0.0));
            self.auction_ring
                .set_scale(Vector3::new(2.0 * pulse, 0.35, 2.0 * pulse));
            self.auction_ring.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_torpedo(
        &mut self,
        world_dt: f32,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.torpedo_active_local || world_dt <= 0.0 {
            return;
        }
        // Home smoothly onto nearest NPC or prop ahead within 18 m.
        npcs.collect_npcs_in_cone(
            self.torpedo_pos,
            self.torpedo_dir,
            18.0,
            0.25,
            1,
            &mut self.scratch_npcs,
        );
        props.collect_props_in_cone(
            self.torpedo_pos,
            self.torpedo_dir,
            18.0,
            0.25,
            1,
            &mut self.scratch_props,
        );
        let mut hit_target = false;
        if let Some(target) = pick_closer_target(
            self.torpedo_pos,
            self.scratch_npcs.first().copied(),
            self.scratch_props.first().copied(),
            props,
            npcs,
        ) && let Some(tp) = target_world_pos(target, props, npcs)
        {
            let diff = tp - self.torpedo_pos;
            let flat_dist = Vector3::new(diff.x, 0.0, diff.z).length();
            if flat_dist <= 2.1 {
                hit_target = true;
            } else {
                let desired = safe_dir_or(diff, self.torpedo_dir);
                let blend = (self.torpedo_turn_rate_rad_s * world_dt).clamp(0.0, 0.5);
                self.torpedo_dir =
                    safe_dir_or(self.torpedo_dir.lerp(desired, blend), self.torpedo_dir);
            }
        }

        let step_dist = self.torpedo_speed_mps * world_dt;
        self.torpedo_pos.x += self.torpedo_dir.x * step_dist;
        self.torpedo_pos.z += self.torpedo_dir.z * step_dist;
        let surf_y = map.height(self.torpedo_pos.x, self.torpedo_pos.z).max(0.0);
        self.torpedo_pos.y = surf_y + 0.45;
        self.torpedo_traveled_m += step_dist;

        if self.torpedo_node.is_instance_valid() {
            let yaw = self.torpedo_dir.x.atan2(self.torpedo_dir.z);
            self.torpedo_node.set_global_position(self.torpedo_pos);
            self.torpedo_node.set_rotation(Vector3::new(0.0, yaw, 0.0));
        }

        self.torpedo_wake_accum_secs += world_dt;
        if self.torpedo_wake_accum_secs >= 0.07 {
            self.torpedo_wake_accum_secs = 0.0;
            juice.emit_burst(
                self.torpedo_pos,
                ParticleStyle::Splash,
                5,
                Color::from_rgb(0.68, 0.94, 1.0),
                4.2,
                0.13,
                1.5,
            );
        }

        if hit_target || self.torpedo_traveled_m >= self.torpedo_max_range_m {
            self.torpedo_active_local = false;
            hide_node(&mut self.torpedo_node);
            let pos = self.torpedo_pos;
            let p_hits = props.apply_radial_impulse_with_freeze(
                pos,
                self.torpedo_spout_radius_m,
                self.torpedo_spout_up_mps,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                pos,
                self.torpedo_spout_radius_m * 0.9,
                self.torpedo_spout_up_mps,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            juice.spawn_impact_shockwave(
                pos,
                VFX_COLOR_SLOT_CYAN,
                self.torpedo_spout_radius_m,
                0.62,
                true,
            );
            juice.emit_burst(
                pos + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Splash,
                32,
                Color::from_rgb(0.32, 0.88, 1.0),
                12.5,
                0.20,
                2.2,
            );
            audio.play(SfxKind::Splash, 0.0, -0.5);
            audio.play(SfxKind::CannonBoom, 0.05, -1.5);
            camera.add_shake(0.36);
            camera.add_fov_punch(6.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_anaglyph(
        &mut self,
        outcome: &AbilityTickOutcome,
        fwd: Vector3,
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
        let right = Vector3::new(-fwd.z, 0.0, fwd.x);
        if outcome.anaglyph_active && self.anaglyph_active_local {
            let spread =
                self.anaglyph_split_offset_m * (0.75 + 0.25 * (self.vfx_time_secs * 7.0).sin());
            for i in 0..ANAGLYPH_TARGET_CAP {
                if let Some(target) = self.anaglyph_targets[i]
                    && let Some(tpos) = target_world_pos(target, props, npcs)
                {
                    let c = tpos + Vector3::new(0.0, 0.75, 0.0);
                    if self.anaglyph_red_echoes[i].is_instance_valid() {
                        self.anaglyph_red_echoes[i].set_global_position(c - right * spread);
                        self.anaglyph_red_echoes[i].set_scale(Vector3::splat(0.65));
                        self.anaglyph_red_echoes[i].set_visible(true);
                    }
                    if self.anaglyph_cyan_echoes[i].is_instance_valid() {
                        self.anaglyph_cyan_echoes[i].set_global_position(c + right * spread);
                        self.anaglyph_cyan_echoes[i].set_scale(Vector3::splat(0.65));
                        self.anaglyph_cyan_echoes[i].set_visible(true);
                    }
                } else {
                    hide_mesh(&mut self.anaglyph_red_echoes[i]);
                    hide_mesh(&mut self.anaglyph_cyan_echoes[i]);
                }
            }
        } else if outcome.anaglyph_just_snapped && self.anaglyph_active_local {
            self.anaglyph_active_local = false;
            let mut prop_hits = 0_usize;
            self.scratch_npc_hits.clear();
            for i in 0..ANAGLYPH_TARGET_CAP {
                hide_mesh(&mut self.anaglyph_red_echoes[i]);
                hide_mesh(&mut self.anaglyph_cyan_echoes[i]);
                if let Some(target) = self.anaglyph_targets[i].take()
                    && let Some(tpos) = target_world_pos(target, props, npcs)
                {
                    let snap = arr_to_vec3(clamp_vec3_len(
                        [
                            right.x
                                * if i % 2 == 0 {
                                    self.anaglyph_snap_out_mps
                                } else {
                                    -self.anaglyph_snap_out_mps
                                },
                            self.anaglyph_snap_up_mps,
                            right.z
                                * if i % 2 == 0 {
                                    self.anaglyph_snap_out_mps
                                } else {
                                    -self.anaglyph_snap_out_mps
                                },
                        ],
                        ABILITY_MAX_PROP_IMPULSE_MPS,
                    ));
                    match target {
                        TrackedTarget::Prop(rid) => {
                            if props.slam_prop_by_rid_id(rid, snap, queue) {
                                prop_hits += 1;
                            }
                        }
                        TrackedTarget::Npc(id) => {
                            if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, snap, queue) {
                                self.scratch_npc_hits.push(hit);
                            }
                        }
                    }
                    juice.emit_burst(
                        tpos + Vector3::new(0.0, 0.8, 0.0),
                        ParticleStyle::Spark,
                        10,
                        Color::from_rgb(1.0, 0.25, 0.55),
                        7.5,
                        0.13,
                        2.5,
                    );
                }
            }
            if prop_hits > 0 {
                activities.on_prop_impact(prop_hits as u32);
            }
            award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
            audio.play(SfxKind::PlungerPop, 0.0, -1.0);
            camera.add_fov_punch(5.5);
        } else if self.anaglyph_active_local {
            self.anaglyph_active_local = false;
            self.anaglyph_targets = [None; ANAGLYPH_TARGET_CAP];
            for e in &mut self.anaglyph_red_echoes {
                hide_mesh(e);
            }
            for e in &mut self.anaglyph_cyan_echoes {
                hide_mesh(e);
            }
        }
    }

    fn step_arc_welder(
        &mut self,
        world_dt: f32,
        fpos: Vector3,
        props: &mut PropWorld,
        juice: &mut WorldVfxJuice,
    ) {
        if self.weld_timer_secs <= 0.0 {
            return;
        }
        self.weld_timer_secs = (self.weld_timer_secs - world_dt).max(0.0);
        if self.weld_timer_secs <= 0.0 {
            self.welded_props = [None; WELDER_POOL_CAP];
            for b in &mut self.weld_bars {
                hide_mesh(b);
            }
            return;
        }
        let Some((anchor_rid, _)) = self.welded_props[0] else {
            self.weld_timer_secs = 0.0;
            return;
        };
        let Some(anchor_pos) = props.prop_pos_by_rid_id(anchor_rid) else {
            self.weld_timer_secs = 0.0;
            for b in &mut self.weld_bars {
                hide_mesh(b);
            }
            return;
        };
        if (fpos - anchor_pos).length_squared() < 9.0 {
            self.weld_spin_rate_rad_s = (self.weld_spin_rate_rad_s + 5.0 * world_dt).min(7.5);
        } else {
            self.weld_spin_rate_rad_s = (self.weld_spin_rate_rad_s - 1.5 * world_dt).max(1.2);
        }
        self.weld_spin_rad += self.weld_spin_rate_rad_s * world_dt;
        let (s, c) = self.weld_spin_rad.sin_cos();

        for i in 1..WELDER_POOL_CAP {
            if let Some((rid, rel)) = self.welded_props[i] {
                let rot_rel = Vector3::new(rel.x * c - rel.z * s, rel.y, rel.x * s + rel.z * c);
                let target_pos = anchor_pos + rot_rel;
                if world_dt > 0.0 && !props.hover_prop_by_rid_id(rid, target_pos, WELDER_HOVER_GAIN)
                {
                    self.welded_props[i] = None;
                }
                if let Some(cur) = props.prop_pos_by_rid_id(rid) {
                    update_beam_mesh(&mut self.weld_bars[i - 1], anchor_pos, cur, 0.08);
                    if self.weld_spin_rate_rad_s > 4.5
                        && (self.vfx_time_secs * 10.0) as i32 % 5 == 0
                    {
                        juice.emit_burst(
                            cur,
                            ParticleStyle::Spark,
                            2,
                            Color::from_rgb(0.45, 0.92, 1.0),
                            self.weld_spin_impulse_mps * 0.35,
                            0.10,
                            2.4,
                        );
                    }
                } else {
                    hide_mesh(&mut self.weld_bars[i - 1]);
                }
            } else {
                hide_mesh(&mut self.weld_bars[i - 1]);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_opera_anvil(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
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
        if self.anvil_sight_timer_secs > 0.0 {
            self.anvil_sight_timer_secs = (self.anvil_sight_timer_secs - safe_dt).max(0.0);
            if self.anvil_sight_timer_secs <= 0.0 {
                hide_mesh(&mut self.anvil_sight_beam);
            }
        }
        if !self.anvil_active_local || world_dt <= 0.0 {
            return;
        }
        self.anvil_vel_y -= ANVIL_GRAVITY_MPS2 * world_dt;
        self.anvil_pos.y += self.anvil_vel_y * world_dt;
        if self.anvil_node.is_instance_valid() {
            self.anvil_node.set_global_position(self.anvil_pos);
        }
        if self.anvil_pos.y <= self.anvil_target_ground.y + 0.45 {
            self.anvil_active_local = false;
            hide_node(&mut self.anvil_node);
            hide_mesh(&mut self.anvil_reticle);
            let impact = self.anvil_target_ground + Vector3::new(0.0, 0.25, 0.0);
            let p_hits = props.apply_radial_impulse_with_freeze(
                impact,
                self.anvil_impact_radius_m,
                self.anvil_impact_power_mps,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                impact,
                self.anvil_impact_radius_m * 0.9,
                self.anvil_impact_power_mps * 0.9,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            juice.spawn_impact_shockwave(
                impact,
                VFX_COLOR_SLOT_RED,
                self.anvil_impact_radius_m,
                0.58,
                true,
            );
            juice.emit_burst(
                impact,
                ParticleStyle::Spark,
                26,
                Color::from_rgb(1.0, 0.72, 0.22),
                11.0,
                0.15,
                2.8,
            );
            juice.emit_burst(
                impact,
                ParticleStyle::Smoke,
                16,
                Color::from_rgb(0.65, 0.66, 0.70),
                6.5,
                0.28,
                1.1,
            );
            juice.trigger_hitstop(0.05);
            juice.trigger_screen_flash(0.55, [1.0, 0.42, 0.22]);
            audio.play(SfxKind::AnvilClang, 0.0, 0.0);
            camera.add_shake(0.55);
            camera.add_fov_punch(6.5);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_foam_hills(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        fpos: Vector3,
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
        for slot in &mut self.foam_hills {
            if !slot.active {
                continue;
            }
            slot.age_secs += world_dt;
            slot.ferret_cd_secs = (slot.ferret_cd_secs - safe_dt).max(0.0);
            slot.world_cd_secs = (slot.world_cd_secs - world_dt).max(0.0);
            let r = compute_foam_hill_radius(
                slot.age_secs,
                slot.lifetime_secs,
                slot.start_radius_m,
                slot.max_radius_m,
            );
            if r <= 0.01 {
                slot.active = false;
                hide_mesh(&mut slot.mesh);
                continue;
            }
            if slot.mesh.is_instance_valid() {
                slot.mesh.set_scale(Vector3::new(r, r * 0.72, r));
            }
            let diff = fpos - slot.pos;
            if slot.ferret_cd_secs <= 0.0
                && diff.y.abs() < r + 0.6
                && (diff.x * diff.x + diff.z * diff.z) <= r * r
            {
                let v = ferret.live_velocity();
                apply_ferret_velocity(
                    ferret,
                    Vector3::new(v.x * 1.15, slot.bounce_power_mps * 0.9, v.z * 1.15),
                );
                slot.ferret_cd_secs = 0.40;
                audio.play(SfxKind::BubblePop, 0.0, -2.5);
                juice.emit_burst(
                    slot.pos + Vector3::new(0.0, r * 0.6, 0.0),
                    ParticleStyle::FloatingGlow,
                    8,
                    Color::from_rgb(0.84, 0.96, 1.0),
                    5.0,
                    0.16,
                    1.8,
                );
            }
            if world_dt > 0.0 && slot.world_cd_secs <= 0.0 {
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    slot.pos,
                    r,
                    slot.bounce_power_mps * 0.85,
                    queue,
                );
                let p_hits = props.apply_radial_impulse_with_freeze(
                    slot.pos,
                    r,
                    slot.bounce_power_mps * 0.75,
                    queue,
                );
                if p_hits > 0 || !n_hits.is_empty() {
                    slot.world_cd_secs = 0.45;
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_parade_march(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        fpos: Vector3,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if outcome.parade_active && self.parade_active_local {
            self.parade_sample_accum_secs += safe_dt;
            if self.parade_sample_accum_secs >= 0.12 {
                self.parade_sample_accum_secs = 0.0;
                let latest = sample_parade_breadcrumb(
                    &self.parade_trail,
                    self.parade_trail_head,
                    self.parade_trail_len,
                    0,
                    [fpos.x, fpos.y, fpos.z],
                );
                let dsq = (fpos.x - latest[0]).powi(2) + (fpos.z - latest[2]).powi(2);
                if dsq >= 0.16 || self.parade_trail_len < 2 {
                    push_parade_breadcrumb(
                        &mut self.parade_trail,
                        &mut self.parade_trail_head,
                        &mut self.parade_trail_len,
                        [fpos.x, fpos.y, fpos.z],
                    );
                }
            }
            for i in 0..PARADE_MARCHER_CAP {
                if let Some(npc_id) = self.parade_marchers[i] {
                    let steps_back = (i + 1) * 4;
                    let slot_pt = arr_to_vec3(sample_parade_breadcrumb(
                        &self.parade_trail,
                        self.parade_trail_head,
                        self.parade_trail_len,
                        steps_back,
                        [fpos.x, fpos.y, fpos.z],
                    ));
                    let bob = ((self.vfx_time_secs * 9.0 + i as f32).sin().abs()) * 0.32;
                    let goal = slot_pt + Vector3::new(0.0, bob, 0.0);
                    if world_dt > 0.0 && !npcs.hover_npc_by_id(npc_id, goal, PARADE_HOVER_GAIN) {
                        self.parade_marchers[i] = None;
                    }
                    if let Some(npos) = npcs.npc_current_pos(npc_id)
                        && self.parade_rings[i].is_instance_valid()
                    {
                        self.parade_rings[i]
                            .set_global_position(npos + Vector3::new(0.0, 0.12, 0.0));
                        self.parade_rings[i].set_scale(Vector3::new(0.75, 0.25, 0.75));
                        self.parade_rings[i].set_visible(true);
                    }
                } else {
                    hide_mesh(&mut self.parade_rings[i]);
                }
            }
        } else if outcome.parade_just_dismissed && self.parade_active_local {
            self.parade_active_local = false;
            self.scratch_npc_hits.clear();
            for i in 0..PARADE_MARCHER_CAP {
                hide_mesh(&mut self.parade_rings[i]);
                if let Some(npc_id) = self.parade_marchers[i].take() {
                    let ang = (i as f32) * (TAU / PARADE_MARCHER_CAP as f32);
                    let burst = Vector3::new(
                        ang.cos() * self.parade_starburst_power_mps,
                        10.5,
                        ang.sin() * self.parade_starburst_power_mps,
                    );
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(npc_id, burst, queue) {
                        self.scratch_npc_hits.push(hit);
                    }
                }
            }
            award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
            juice.emit_confetti(fpos + Vector3::new(0.0, 1.2, 0.0), 26, 8.8);
            juice.spawn_impact_shockwave(fpos, VFX_COLOR_SLOT_DISCO, 7.5, 0.50, false);
            audio.play(SfxKind::PinataBurst, 0.0, -1.5);
        } else if self.parade_active_local {
            self.parade_active_local = false;
            self.parade_marchers = [None; PARADE_MARCHER_CAP];
            for r in &mut self.parade_rings {
                hide_mesh(r);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_thermal_darts(
        &mut self,
        world_dt: f32,
        fpos: Vector3,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        chaos_mult: f32,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        let eye = fpos + Vector3::new(0.0, 0.55, 0.0);
        for slot in &mut self.thermal_darts {
            if !slot.active {
                continue;
            }
            let aim_pos = slot
                .target
                .and_then(|t| target_world_pos(t, props, npcs))
                .unwrap_or(slot.fallback_pos);
            if slot.lock_diamond.is_instance_valid() {
                slot.lock_diamond
                    .set_global_position(aim_pos + Vector3::new(0.0, 0.85, 0.0));
                slot.lock_diamond
                    .set_rotation(Vector3::new(0.0, self.vfx_time_secs * 6.0, 0.0));
            }
            if !slot.launched {
                slot.launch_delay_secs -= world_dt;
                if slot.launch_delay_secs <= 0.0 {
                    slot.launched = true;
                    slot.pos = eye;
                    let dir = safe_dir_or(aim_pos - eye, Vector3::FORWARD);
                    slot.vel = dir * slot.dart_speed_mps + Vector3::new(0.0, 4.5, 0.0);
                    audio.play(SfxKind::LaserZap, 0.0, -3.5);
                }
                continue;
            }
            slot.remaining_secs -= world_dt;
            let to_target = (aim_pos + Vector3::new(0.0, 0.65, 0.0)) - slot.pos;
            let dist = to_target.length();
            if dist <= 1.2 || slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_mesh(&mut slot.lock_diamond);
                hide_mesh(&mut slot.dart_mesh);
                let hit_dir = if slot.vel.length_squared() > 1e-4 {
                    slot.vel.normalized()
                } else {
                    Vector3::FORWARD
                };
                let kick = Vector3::new(
                    hit_dir.x * slot.dart_power_mps,
                    8.0,
                    hit_dir.z * slot.dart_power_mps,
                );
                if let Some(target) = slot.target {
                    match target {
                        TrackedTarget::Prop(rid) => {
                            if props.slam_prop_by_rid_id(rid, kick, queue) {
                                activities.on_prop_impact(1);
                            }
                        }
                        TrackedTarget::Npc(id) => {
                            self.scratch_npc_hits.clear();
                            if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, kick, queue) {
                                self.scratch_npc_hits.push(hit);
                            }
                            award_npc_hits(
                                &self.scratch_npc_hits,
                                chaos_mult,
                                chaos,
                                activities,
                                audio,
                            );
                        }
                    }
                }
                juice.emit_burst(
                    aim_pos + Vector3::new(0.0, 0.7, 0.0),
                    ParticleStyle::Spark,
                    12,
                    Color::from_rgb(0.24, 1.0, 0.42),
                    8.5,
                    0.12,
                    2.6,
                );
                juice.spawn_light_flash(
                    aim_pos + Vector3::new(0.0, 0.7, 0.0),
                    Color::from_rgb(0.24, 1.0, 0.42),
                    3.2,
                    6.5,
                    0.18,
                );
                continue;
            }
            let desired_vel = (to_target / dist) * slot.dart_speed_mps;
            slot.vel = slot
                .vel
                .lerp(desired_vel, (9.5 * world_dt).clamp(0.0, 0.65));
            let prev = slot.pos;
            slot.pos += slot.vel * world_dt;
            update_beam_mesh(&mut slot.dart_mesh, prev, slot.pos, 0.09);
            juice.emit_burst(
                slot.pos,
                ParticleStyle::Spark,
                2,
                Color::from_rgb(0.28, 1.0, 0.45),
                2.5,
                0.08,
                2.2,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_seesaws(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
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
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        for slot in &mut self.seesaws {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            slot.launch_cd_secs = (slot.launch_cd_secs - safe_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_node(&mut slot.node);
                continue;
            }
            slot.tilt_rad +=
                (slot.target_tilt_rad - slot.tilt_rad) * (12.0 * world_dt).clamp(0.0, 1.0);
            if slot.plank_pivot.is_instance_valid() {
                slot.plank_pivot
                    .set_rotation(Vector3::new(slot.tilt_rad, 0.0, 0.0));
            }
            if slot.launch_cd_secs > 0.0 {
                continue;
            }

            let half = slot.plank_length_m * 0.38;
            let side_a = slot.pos + slot.fwd * half;
            let side_b = slot.pos - slot.fwd * half;

            // Check if ferret stomped Side B -> catapult Side A skyward (or vice versa)!
            let ferret_on_b = (fpos - side_b).length_squared() < 2.25;
            let ferret_on_a = (fpos - side_a).length_squared() < 2.25;
            if ferret_on_b || ferret_on_a {
                let launch_end = if ferret_on_b { side_a } else { side_b };
                slot.target_tilt_rad = if ferret_on_b { -0.34 } else { 0.34 };
                slot.launch_cd_secs = 0.65;
                let impact_speed = ferret.live_velocity().length();
                let v = arr_to_vec3(compute_seesaw_launch_vel(impact_speed));
                let mut launched_any = false;

                props.collect_props_in_cone(
                    launch_end,
                    Vector3::FORWARD,
                    2.6,
                    FULL_SPHERE_COS,
                    6,
                    &mut self.scratch_props,
                );
                let mut prop_hits = 0_usize;
                for &rid in &self.scratch_props {
                    if props.slam_prop_by_rid_id(rid, v, queue) {
                        prop_hits += 1;
                        launched_any = true;
                    }
                }
                npcs.collect_npcs_in_cone(
                    launch_end,
                    Vector3::FORWARD,
                    2.6,
                    FULL_SPHERE_COS,
                    6,
                    &mut self.scratch_npcs,
                );
                self.scratch_npc_hits.clear();
                for &id in &self.scratch_npcs {
                    if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(id, v, queue) {
                        self.scratch_npc_hits.push(hit);
                        launched_any = true;
                    }
                }
                if prop_hits > 0 {
                    activities.on_prop_impact(prop_hits as u32);
                }
                award_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
                if !launched_any {
                    // Empty opposite end bounces the ferret skyward instead!
                    apply_ferret_velocity(
                        ferret,
                        Vector3::new(slot.fwd.x * 8.0, 19.5, slot.fwd.z * 8.0),
                    );
                } else {
                    chaos.award_stunt(
                        "SEESAW CATAPULT!",
                        scale_points(120, chaos_mult),
                        Some(nearest_landmark),
                    );
                }
                juice.spawn_impact_shockwave(launch_end, VFX_COLOR_SLOT_GOLD, 4.8, 0.42, false);
                juice.emit_burst(
                    launch_end + Vector3::new(0.0, 0.5, 0.0),
                    ParticleStyle::Spark,
                    16,
                    Color::from_rgb(1.0, 0.65, 0.16),
                    8.5,
                    0.13,
                    2.4,
                );
                audio.play(SfxKind::BoingSpring, 0.0, -1.0);
                camera.add_fov_punch(6.0);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_conveyors(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        pulse_ready: bool,
        fpos: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        audio: &mut AudioBank,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.conveyors.iter().any(|c| c.active) {
            return;
        }
        let mut new_ragdoll_budget = if npcs.is_time_frozen() {
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
        } else {
            MAX_NEW_RAGDOLLS_PER_TICK_PER_GIZMO
                .min(RAGDOLL_POOL_SOFT_CAP.saturating_sub(npcs.active_ragdoll_count()))
        };
        for slot in &mut self.conveyors {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_node(&mut slot.node);
                continue;
            }
            let belt_vel = slot.fwd * slot.speed_mps;
            if is_on_conveyor_strip(
                [slot.pos.x, slot.pos.y, slot.pos.z],
                [slot.fwd.x, slot.fwd.z],
                slot.length_m,
                slot.width_m,
                [fpos.x, fpos.y, fpos.z],
            ) {
                let cur = ferret.live_velocity();
                let blend = (10.0 * safe_dt).clamp(0.0, 0.65);
                let blended = Vector3::new(
                    cur.x + (belt_vel.x - cur.x) * blend,
                    cur.y,
                    cur.z + (belt_vel.z - cur.z) * blend,
                );
                apply_ferret_velocity(ferret, blended);
            }

            // Whisk props and NPCs standing on the conveyor belt forward at 16 m/s!
            if world_dt > 0.0 && pulse_ready {
                let slot_pos_arr = [slot.pos.x, slot.pos.y, slot.pos.z];
                let slot_fwd_xz = [slot.fwd.x, slot.fwd.z];
                self.scratch_props.clear();
                for p in &props.props {
                    if self.scratch_props.len() >= 10 {
                        break;
                    }
                    if p.pinned_by_mjolnir
                        || !p.body.is_instance_valid()
                        || !p.body.is_inside_tree()
                    {
                        continue;
                    }
                    let ppos = p.body.get_global_position();
                    if is_on_conveyor_strip(
                        slot_pos_arr,
                        slot_fwd_xz,
                        slot.length_m,
                        slot.width_m,
                        [ppos.x, ppos.y, ppos.z],
                    ) {
                        self.scratch_props.push(p.rid_id);
                    }
                }
                for &rid in &self.scratch_props {
                    props.slam_prop_by_rid_id(
                        rid,
                        Vector3::new(belt_vel.x, 1.4, belt_vel.z),
                        queue,
                    );
                }
                self.scratch_npcs.clear();
                for npc in &npcs.npcs {
                    if self.scratch_npcs.len() >= 8 {
                        break;
                    }
                    if npc.is_grabbed() || npc.pinned_by_mjolnir {
                        continue;
                    }
                    let npos = npc.current_pos();
                    if is_on_conveyor_strip(
                        slot_pos_arr,
                        slot_fwd_xz,
                        slot.length_m,
                        slot.width_m,
                        [npos.x, npos.y, npos.z],
                    ) {
                        self.scratch_npcs.push(npc.id);
                    }
                }
                for &id in &self.scratch_npcs {
                    let already_rag = npcs.npc_is_ragdolled(id);
                    if !already_rag && new_ragdoll_budget == 0 {
                        continue;
                    }
                    if npcs
                        .queue_or_ragdoll_npc_by_id(
                            id,
                            Vector3::new(belt_vel.x, 2.2, belt_vel.z),
                            queue,
                        )
                        .is_some()
                        && !already_rag
                    {
                        new_ragdoll_budget = new_ragdoll_budget.saturating_sub(1);
                    }
                }
            }

            slot.hum_accum_secs += world_dt;
            if slot.hum_accum_secs >= 0.75 {
                slot.hum_accum_secs = 0.0;
                audio.play(SfxKind::ConveyorHum, 0.0, -7.0);
                let end_roller =
                    slot.pos + slot.fwd * (slot.length_m * 0.48) + Vector3::new(0.0, 0.2, 0.0);
                juice.emit_burst(
                    end_roller,
                    ParticleStyle::Spark,
                    4,
                    Color::from_rgb(1.0, 0.82, 0.16),
                    4.5,
                    0.09,
                    2.0,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_toaster(
        &mut self,
        world_dt: f32,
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
        if outcome.toaster_heating {
            if self.toaster_glow_ring.is_instance_valid() {
                let s = 1.1 + 0.35 * (self.vfx_time_secs * 18.0).sin().abs();
                self.toaster_glow_ring
                    .set_global_position(fpos + Vector3::new(0.0, 0.45, 0.0));
                self.toaster_glow_ring.set_scale(Vector3::new(s, 0.35, s));
                self.toaster_glow_ring.set_visible(true);
            }
        } else if outcome.toaster_just_popped {
            hide_mesh(&mut self.toaster_glow_ring);
            let v = ferret.live_velocity();
            apply_ferret_velocity(
                ferret,
                Vector3::new(v.x, self.toaster_ferret_pop_y_mps, v.z),
            );
            let right = Vector3::new(-fwd.z, 0.0, fwd.x);
            let angles: [f32; TOAST_SLICE_CAP] = [-0.18, 0.18];
            for (i, slot) in self.toast_slices.iter_mut().enumerate() {
                let (sa, ca) = angles[i].sin_cos();
                let dir = (fwd * ca + right * sa).normalized_or_zero();
                let start =
                    fpos + Vector3::new(0.0, 0.9, 0.0) + right * if i == 0 { -0.45 } else { 0.45 };
                slot.active = true;
                slot.pos = start;
                slot.vel = Vector3::new(
                    dir.x * self.toaster_toast_speed_mps,
                    2.6,
                    dir.z * self.toaster_toast_speed_mps,
                );
                slot.remaining_secs = TOAST_LIFETIME_SECS;
                slot.spin_rad = 0.0;
                slot.power_mps = self.toaster_toast_power_mps;
                slot.hit_cd_secs = 0.0;
                if slot.node.is_instance_valid() {
                    slot.node.set_global_position(start);
                    slot.node.set_visible(true);
                }
            }
            juice.spawn_impact_shockwave(
                fpos + Vector3::new(0.0, 0.5, 0.0),
                VFX_COLOR_SLOT_GOLD,
                6.5,
                0.45,
                false,
            );
            juice.emit_burst(
                fpos + Vector3::new(0.0, 0.8, 0.0),
                ParticleStyle::Spark,
                22,
                Color::from_rgb(1.0, 0.88, 0.35),
                9.5,
                0.14,
                2.5,
            );
            audio.play(SfxKind::ToasterDing, 0.0, 0.0);
            camera.add_shake(0.30);
            camera.add_fov_punch(7.0);
        } else {
            hide_mesh(&mut self.toaster_glow_ring);
        }

        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.toast_slices {
            if !slot.active {
                continue;
            }
            slot.remaining_secs -= world_dt;
            slot.hit_cd_secs = (slot.hit_cd_secs - world_dt).max(0.0);
            slot.pos += slot.vel * world_dt;
            slot.spin_rad += 14.0 * world_dt;
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_node(&mut slot.node);
                continue;
            }
            if slot.node.is_instance_valid() {
                slot.node.set_global_position(slot.pos);
                slot.node
                    .set_rotation(Vector3::new(0.0, slot.spin_rad, 0.0));
            }
            if slot.hit_cd_secs <= 0.0 {
                let p_hits =
                    props.apply_radial_impulse_with_freeze(slot.pos, 2.2, slot.power_mps, queue);
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    slot.pos,
                    2.2,
                    slot.power_mps * 0.9,
                    queue,
                );
                if p_hits > 0 || !n_hits.is_empty() {
                    slot.hit_cd_secs = 0.16;
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                    juice.emit_burst(
                        slot.pos,
                        ParticleStyle::Spark,
                        8,
                        Color::from_rgb(1.0, 0.86, 0.28),
                        6.8,
                        0.12,
                        2.2,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_stunt_kite(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        outcome: &AbilityTickOutcome,
        pulse_ready: bool,
        fpos: Vector3,
        fwd: Vector3,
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
        if !outcome.stunt_kite_active {
            if self.kite_active_local {
                self.kite_active_local = false;
                hide_node(&mut self.kite_node);
                hide_mesh(&mut self.kite_tether);
                hide_mesh(&mut self.kite_tail_orb);
            }
            return;
        }
        let right = Vector3::new(-fwd.z, 0.0, fwd.x);
        let phase = self.vfx_time_secs * 3.1;
        let lat = phase.sin() * 3.6;
        let bob = (phase * 2.0).cos() * 1.1;
        let kite_pos =
            fpos + fwd * 2.8 + right * lat + Vector3::new(0.0, self.kite_altitude_m + bob, 0.0);
        if self.kite_node.is_instance_valid() {
            let yaw = fwd.x.atan2(fwd.z);
            self.kite_node.set_global_position(kite_pos);
            self.kite_node
                .set_rotation(Vector3::new(0.32, yaw, -phase.cos() * 0.45));
            self.kite_node.set_visible(true);
        }
        update_beam_mesh(
            &mut self.kite_tether,
            fpos + Vector3::new(0.0, 0.55, 0.0),
            kite_pos,
            0.05,
        );
        let tail_pos = fpos - fwd * 1.8 + right * (lat * 0.75) + Vector3::new(0.0, 1.1, 0.0);
        if self.kite_tail_orb.is_instance_valid() {
            self.kite_tail_orb.set_global_position(tail_pos);
            self.kite_tail_orb.set_scale(Vector3::new(1.35, 0.35, 1.35));
            self.kite_tail_orb.set_visible(true);
        }
        // Surf-pull ferret forward with buoyant wind-lift!
        let cur = ferret.live_velocity();
        let pull_x =
            cur.x + (fwd.x * self.kite_pull_speed_mps - cur.x) * (3.5 * safe_dt).clamp(0.0, 0.5);
        let pull_z =
            cur.z + (fwd.z * self.kite_pull_speed_mps - cur.z) * (3.5 * safe_dt).clamp(0.0, 0.5);
        apply_ferret_velocity(ferret, Vector3::new(pull_x, cur.y.max(-1.8), pull_z));

        if world_dt > 0.0 && pulse_ready {
            let p_hits = props.apply_radial_impulse_with_freeze(
                tail_pos,
                self.kite_tail_reach_m * 0.65,
                self.kite_clothesline_mps,
                queue,
            );
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                tail_pos,
                self.kite_tail_reach_m * 0.65,
                self.kite_clothesline_mps * 0.9,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            juice.emit_burst(
                tail_pos,
                ParticleStyle::Spark,
                6,
                Color::from_rgb(1.0, 0.34, 0.52),
                5.5,
                0.11,
                2.2,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_zipline(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        pulse_ready: bool,
        fpos: Vector3,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        juice: &mut WorldVfxJuice,
    ) {
        if !self.zipline_linked_local {
            return;
        }
        self.zipline_remaining_secs -= world_dt;
        self.zipline_ride_cd_secs = (self.zipline_ride_cd_secs - safe_dt).max(0.0);
        if self.zipline_remaining_secs <= 0.0 {
            self.zipline_linked_local = false;
            self.zipline_post_a_placed = false;
            self.zipline_ride_active = false;
            hide_node(&mut self.zipline_post_a);
            hide_node(&mut self.zipline_post_b);
            hide_mesh(&mut self.zipline_cable);
            hide_mesh(&mut self.zipline_pulley);
            return;
        }

        let top_a = self.zipline_pos_a + Vector3::new(0.0, ZIPLINE_POST_HEIGHT_M, 0.0);
        let top_b = self.zipline_pos_b + Vector3::new(0.0, ZIPLINE_POST_HEIGHT_M, 0.0);
        let span_m = (top_b - top_a).length().max(2.0);
        let cable_dir = (top_b - top_a) / span_m;

        // Check if ferret mounts either post to zip across at 22 m/s!
        if !self.zipline_ride_active && self.zipline_ride_cd_secs <= 0.0 {
            let near_a = (fpos - self.zipline_pos_a).length_squared()
                <= ZIPLINE_GRAB_RADIUS_M * ZIPLINE_GRAB_RADIUS_M;
            let near_b = (fpos - self.zipline_pos_b).length_squared()
                <= ZIPLINE_GRAB_RADIUS_M * ZIPLINE_GRAB_RADIUS_M;
            if near_a || near_b {
                self.zipline_ride_active = true;
                self.zipline_ride_t = if near_a { 0.02 } else { 0.98 };
                self.zipline_ride_dir = if near_a { 1.0 } else { -1.0 };
                self.zipline_afterimage_accum_secs = 0.0;
                audio.play(SfxKind::ZiplineZip, 0.0, -1.0);
                camera.add_fov_punch(6.0);
            }
        }

        if self.zipline_ride_active {
            let dt_step = (self.zipline_speed_mps * safe_dt) / span_m;
            self.zipline_ride_t += dt_step * self.zipline_ride_dir;
            let pt = arr_to_vec3(compute_zipline_point(
                [top_a.x, top_a.y, top_a.z],
                [top_b.x, top_b.y, top_b.z],
                self.zipline_ride_t,
                self.zipline_max_span_m,
            ));
            let travel_dir = cable_dir * self.zipline_ride_dir;
            let zip_vel = travel_dir * self.zipline_speed_mps;
            relocate_ferret_preserving_abilities(
                ferret,
                pt - Vector3::new(0.0, 0.65, 0.0),
                zip_vel,
            );
            if self.zipline_pulley.is_instance_valid() {
                self.zipline_pulley.set_global_position(pt);
                self.zipline_pulley.set_scale(Vector3::splat(0.32));
                self.zipline_pulley.set_visible(true);
            }
            self.zipline_afterimage_accum_secs += safe_dt;
            if self.zipline_afterimage_accum_secs >= 0.08 {
                self.zipline_afterimage_accum_secs = 0.0;
                let yaw = travel_dir.x.atan2(travel_dir.z);
                juice.spawn_speed_afterimage(
                    pt - Vector3::new(0.0, 0.55, 0.0),
                    yaw,
                    VFX_COLOR_SLOT_CYAN,
                    0.24,
                );
                juice.emit_burst(
                    pt,
                    ParticleStyle::Spark,
                    6,
                    Color::from_rgb(0.38, 0.94, 1.0),
                    6.0,
                    0.10,
                    2.6,
                );
            }
            if self.zipline_ride_t >= 1.0 || self.zipline_ride_t <= 0.0 {
                self.zipline_ride_active = false;
                self.zipline_ride_cd_secs = ZIPLINE_MOUNT_COOLDOWN_SECS;
                hide_mesh(&mut self.zipline_pulley);
                apply_ferret_velocity(ferret, zip_vel + Vector3::new(0.0, 6.5, 0.0));
            }
        }

        // Also zip nearby props/NPCs touching Post A along the cable!
        if world_dt > 0.0 && pulse_ready {
            let zip_kick = Vector3::new(
                cable_dir.x * self.zipline_speed_mps,
                5.5,
                cable_dir.z * self.zipline_speed_mps,
            );
            props.collect_props_in_cone(
                self.zipline_pos_a,
                Vector3::FORWARD,
                2.0,
                FULL_SPHERE_COS,
                3,
                &mut self.scratch_props,
            );
            for &rid in &self.scratch_props {
                props.slam_prop_by_rid_id(rid, zip_kick, queue);
            }
            npcs.collect_npcs_in_cone(
                self.zipline_pos_a,
                Vector3::FORWARD,
                2.0,
                FULL_SPHERE_COS,
                3,
                &mut self.scratch_npcs,
            );
            for &id in &self.scratch_npcs {
                npcs.queue_or_ragdoll_npc_by_id(id, zip_kick, queue);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Pool slot recyclers (O(1) bounded arrays, zero allocs)
    // -----------------------------------------------------------------------

    fn pick_bumper_slot(&self, cap: usize) -> usize {
        let limit = cap.clamp(1, BUMPER_POOL_CAP);
        if let Some(i) = self.bumpers[..limit].iter().position(|b| !b.active) {
            return i;
        }
        self.bumpers[..limit]
            .iter()
            .enumerate()
            .min_by_key(|(_, b)| b.spawn_order)
            .map_or(0, |(i, _)| i)
    }

    fn pick_foam_slot(&self) -> usize {
        if let Some(i) = self.foam_hills.iter().position(|f| !f.active) {
            return i;
        }
        self.foam_hills
            .iter()
            .enumerate()
            .min_by_key(|(_, f)| f.spawn_order)
            .map_or(0, |(i, _)| i)
    }

    fn pick_seesaw_slot(&self, max_live: usize) -> usize {
        let cap = max_live.clamp(1, SEESAW_POOL_CAP);
        if let Some(i) = self.seesaws[..cap].iter().position(|s| !s.active) {
            return i;
        }
        self.seesaws[..cap]
            .iter()
            .enumerate()
            .min_by_key(|(_, s)| s.spawn_order)
            .map_or(0, |(i, _)| i)
    }

    fn pick_conveyor_slot(&self, max_live: usize) -> usize {
        let cap = max_live.clamp(1, CONVEYOR_POOL_CAP);
        if let Some(i) = self.conveyors[..cap].iter().position(|c| !c.active) {
            return i;
        }
        self.conveyors[..cap]
            .iter()
            .enumerate()
            .min_by_key(|(_, c)| c.spawn_order)
            .map_or(0, |(i, _)| i)
    }
}

// ---------------------------------------------------------------------------
// Pooled low-poly 3D node builders (strictly MeshCache + MaterialPalette + VfxShaderPalette)
// ---------------------------------------------------------------------------

fn build_pinball_bumper_node(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    cap_mat: &Gd<StandardMaterial3D>,
    ring_mat: &Gd<ShaderMaterial>,
) -> (Gd<Node3D>, Gd<MeshInstance3D>, Gd<MeshInstance3D>) {
    let mut node = Node3D::new_alloc();
    node.set_name(&format!("PinballBumper_{idx}"));
    node.set_visible(false);

    let mut base = make_vfx_mesh(&mut node, "Base", &mesh_cache.cyl_12, &mats.steel_dark);
    base.set_position(Vector3::new(0.0, 0.35, 0.0));
    base.set_scale(Vector3::new(0.75, 0.70, 0.75));
    base.set_visible(true);

    let mut cap = make_vfx_mesh(&mut node, "Cap", &mesh_cache.cyl_12, cap_mat);
    cap.set_position(Vector3::new(0.0, 0.85, 0.0));
    cap.set_scale(Vector3::new(1.05, 0.32, 1.05));
    cap.set_visible(true);

    let mut ring = make_shader_mesh(&mut node, "GlowRing", &mesh_cache.torus_12x6, ring_mat);
    ring.set_position(Vector3::new(0.0, 0.62, 0.0));
    ring.set_scale(Vector3::new(1.15, 0.35, 1.15));
    ring.set_visible(true);

    (node, cap, ring)
}

fn build_stormcloud_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name("MiniThunderhead");
    node.set_visible(false);

    const PUFFS: [([f32; 3], [f32; 3]); 5] = [
        ([0.0, 0.25, 0.0], [1.45, 0.95, 1.35]),
        ([-1.05, 0.05, 0.25], [1.05, 0.75, 0.95]),
        ([1.05, 0.08, -0.20], [1.10, 0.78, 0.98]),
        ([0.15, 0.12, 0.95], [0.95, 0.72, 0.88]),
        ([-0.25, 0.10, -0.90], [0.98, 0.70, 0.86]),
    ];
    for (i, (pos, sc)) in PUFFS.iter().enumerate() {
        let mut puff = make_vfx_mesh(
            &mut node,
            &format!("Puff_{i}"),
            &mesh_cache.sphere_12x6,
            &mats.roof_slate,
        );
        puff.set_position(arr_to_vec3(*pos));
        puff.set_scale(arr_to_vec3(*sc));
        puff.set_visible(true);
    }
    let mut core_glow = make_shader_mesh(
        &mut node,
        "ChargeCore",
        &mesh_cache.torus_12x6,
        &vfx_shaders.ring_cyan,
    );
    core_glow.set_position(Vector3::new(0.0, -0.35, 0.0));
    core_glow.set_scale(Vector3::new(1.35, 0.28, 1.35));
    core_glow.set_visible(true);
    node
}

fn build_domino_node(
    idx: usize,
    is_mega_gold: bool,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name(&format!("GiantDomino_{idx}"));
    node.set_visible(false);

    let slab_mat = if is_mega_gold {
        &mats.hoard_glow
    } else {
        &mats.steel_dark
    };
    let pip_mat = if is_mega_gold {
        &mats.cup_red
    } else {
        &mats.eye_white
    };

    let mut slab = make_vfx_mesh(&mut node, "Slab", &mesh_cache.box_unit, slab_mat);
    slab.set_position(Vector3::new(0.0, 1.0, 0.0));
    slab.set_scale(Vector3::new(1.05, 2.0, 0.28));
    slab.set_visible(true);

    let mut divider = make_vfx_mesh(&mut node, "Divider", &mesh_cache.box_unit, &mats.gold);
    divider.set_position(Vector3::new(0.0, 1.0, 0.0));
    divider.set_scale(Vector3::new(0.96, 0.08, 0.31));
    divider.set_visible(true);

    for (p, &(px, py)) in [(-0.26_f32, 1.48_f32), (0.26, 1.48), (0.0, 0.52)]
        .iter()
        .enumerate()
    {
        let mut pip = make_vfx_mesh(
            &mut node,
            &format!("Pip_{p}"),
            &mesh_cache.sphere_12x6,
            pip_mat,
        );
        pip.set_position(Vector3::new(px, py, 0.16));
        pip.set_scale(Vector3::splat(0.14));
        pip.set_visible(true);
    }
    node
}

fn build_cuckoo_tower_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name("CuckooClockTower");
    node.set_visible(false);

    let mut body = make_vfx_mesh(&mut node, "Chalet", &mesh_cache.box_unit, &mats.wood_plank);
    body.set_position(Vector3::new(0.0, 1.15, 0.0));
    body.set_scale(Vector3::new(1.15, 2.30, 0.95));
    body.set_visible(true);

    let mut roof = make_vfx_mesh(&mut node, "Roof", &mesh_cache.cone_10, &mats.roof_red);
    roof.set_position(Vector3::new(0.0, 2.68, 0.0));
    roof.set_scale(Vector3::new(1.15, 0.85, 1.05));
    roof.set_visible(true);

    let mut dial = make_vfx_mesh(&mut node, "ClockDial", &mesh_cache.cyl_12, &mats.hoard_glow);
    dial.set_position(Vector3::new(0.0, 1.10, 0.50));
    dial.set_rotation(Vector3::new(FRAC_PI_2, 0.0, 0.0));
    dial.set_scale(Vector3::new(0.46, 0.08, 0.46));
    dial.set_visible(true);
    node
}

fn build_mole_mound_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name("MoleDirtMound");
    node.set_visible(false);

    let mut mound = make_vfx_mesh(&mut node, "Dirt", &mesh_cache.sphere_12x6, &mats.bark);
    mound.set_position(Vector3::new(0.0, 0.18, 0.0));
    mound.set_scale(Vector3::new(1.35, 0.65, 1.35));
    mound.set_visible(true);

    let mut lamp = make_vfx_mesh(
        &mut node,
        "HeadlampFin",
        &mesh_cache.cone_10,
        &mats.hard_hat_yellow,
    );
    lamp.set_position(Vector3::new(0.0, 0.58, 0.0));
    lamp.set_scale(Vector3::new(0.38, 0.42, 0.38));
    lamp.set_visible(true);
    node
}

fn build_puppeteer_cross_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name("PuppeteerCrossbar");
    node.set_visible(false);

    let mut bar_a = make_vfx_mesh(&mut node, "BarA", &mesh_cache.box_unit, &mats.wood_plank);
    bar_a.set_scale(Vector3::new(1.85, 0.12, 0.14));
    bar_a.set_visible(true);

    let mut bar_b = make_vfx_mesh(&mut node, "BarB", &mesh_cache.box_unit, &mats.gold);
    bar_b.set_scale(Vector3::new(0.14, 0.12, 1.65));
    bar_b.set_visible(true);
    node
}

fn build_auction_gavel_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name("GiantAuctionGavel");
    node.set_visible(false);

    let mut handle = make_vfx_mesh(&mut node, "Handle", &mesh_cache.cyl_8, &mats.wood_dark);
    handle.set_position(Vector3::new(0.0, 1.0, 0.0));
    handle.set_scale(Vector3::new(0.16, 2.0, 0.16));
    handle.set_visible(true);

    let mut head = make_vfx_mesh(&mut node, "Head", &mesh_cache.cyl_12, &mats.gold);
    head.set_position(Vector3::new(0.0, 2.0, 0.0));
    head.set_rotation(Vector3::new(0.0, 0.0, FRAC_PI_2));
    head.set_scale(Vector3::new(0.55, 1.25, 0.55));
    head.set_visible(true);
    node
}

fn build_torpedo_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name("ClockworkTorpedo");
    node.set_visible(false);

    let mut hull = make_vfx_mesh(&mut node, "Hull", &mesh_cache.cyl_12, &mats.brass_trim);
    hull.set_rotation(Vector3::new(FRAC_PI_2, 0.0, 0.0));
    hull.set_scale(Vector3::new(0.32, 1.45, 0.32));
    hull.set_visible(true);

    let mut nose = make_vfx_mesh(&mut node, "Nose", &mesh_cache.sphere_12x6, &mats.cup_red);
    nose.set_position(Vector3::new(0.0, 0.0, 0.72));
    nose.set_scale(Vector3::splat(0.32));
    nose.set_visible(true);

    let mut prop = make_vfx_mesh(
        &mut node,
        "Propeller",
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
    );
    prop.set_position(Vector3::new(0.0, 0.0, -0.78));
    prop.set_scale(Vector3::new(0.56, 0.10, 0.10));
    prop.set_visible(true);
    node
}

fn build_cartoon_anvil_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name("CartoonIronAnvil");
    node.set_visible(false);

    let mut base = make_vfx_mesh(&mut node, "Base", &mesh_cache.box_unit, &mats.steel_dark);
    base.set_position(Vector3::new(0.0, 0.18, 0.0));
    base.set_scale(Vector3::new(1.15, 0.36, 0.72));
    base.set_visible(true);

    let mut waist = make_vfx_mesh(&mut node, "Waist", &mesh_cache.box_unit, &mats.steel_dark);
    waist.set_position(Vector3::new(0.0, 0.56, 0.0));
    waist.set_scale(Vector3::new(0.68, 0.42, 0.52));
    waist.set_visible(true);

    let mut top = make_vfx_mesh(&mut node, "Top", &mesh_cache.box_unit, &mats.steel);
    top.set_position(Vector3::new(0.0, 0.92, 0.0));
    top.set_scale(Vector3::new(1.35, 0.34, 0.76));
    top.set_visible(true);

    let mut horn = make_vfx_mesh(&mut node, "Horn", &mesh_cache.cone_10, &mats.steel);
    horn.set_position(Vector3::new(0.88, 0.92, 0.0));
    horn.set_rotation(Vector3::new(0.0, 0.0, -FRAC_PI_2));
    horn.set_scale(Vector3::new(0.32, 0.62, 0.32));
    horn.set_visible(true);
    node
}

fn build_seesaw_node(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut node = Node3D::new_alloc();
    node.set_name(&format!("AcrobatSeesaw_{idx}"));
    node.set_visible(false);

    let mut fulcrum = make_vfx_mesh(&mut node, "Fulcrum", &mesh_cache.cone_10, &mats.brass_trim);
    fulcrum.set_position(Vector3::new(0.0, 0.42, 0.0));
    fulcrum.set_scale(Vector3::new(0.68, 0.84, 0.68));
    fulcrum.set_visible(true);

    let mut pivot = Node3D::new_alloc();
    pivot.set_name("PlankPivot");
    pivot.set_position(Vector3::new(0.0, 0.78, 0.0));
    node.add_child(&pivot);

    let mut plank = make_vfx_mesh(
        &mut pivot,
        "Plank",
        &mesh_cache.box_unit,
        &mats.carnival_stripe,
    );
    plank.set_scale(Vector3::new(1.15, 0.16, 5.0));
    plank.set_visible(true);

    (node, pivot)
}

fn build_conveyor_node(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name(&format!("ConveyorStrip_{idx}"));
    node.set_visible(false);

    let mut bed = make_vfx_mesh(&mut node, "Bed", &mesh_cache.box_unit, &mats.steel_dark);
    bed.set_position(Vector3::new(0.0, 0.14, 0.0));
    bed.set_scale(Vector3::new(2.4, 0.22, 9.0));
    bed.set_visible(true);

    let mut deck = make_shader_mesh(
        &mut node,
        "ChevronDeck",
        &mesh_cache.box_unit,
        &vfx_shaders.wall_hard_light_cyan,
    );
    deck.set_position(Vector3::new(0.0, 0.27, 0.0));
    deck.set_scale(Vector3::new(2.05, 0.04, 8.8));
    deck.set_visible(true);

    for (side, sx) in [("RailL", -1.24), ("RailR", 1.24)] {
        let mut rail = make_vfx_mesh(&mut node, side, &mesh_cache.box_unit, &mats.hard_hat_yellow);
        rail.set_position(Vector3::new(sx, 0.24, 0.0));
        rail.set_scale(Vector3::new(0.14, 0.28, 9.0));
        rail.set_visible(true);
    }
    node
}

fn build_toast_slice_node(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name(&format!("GiantToast_{idx}"));
    node.set_visible(false);

    let mut crust = make_vfx_mesh(&mut node, "Crust", &mesh_cache.box_unit, &mats.wood_plank);
    crust.set_scale(Vector3::new(1.6, 0.18, 1.6));
    crust.set_visible(true);

    let mut crumb = make_vfx_mesh(
        &mut node,
        "Crumb",
        &mesh_cache.box_unit,
        &mats.pastel_yellow,
    );
    crumb.set_scale(Vector3::new(1.38, 0.21, 1.38));
    crumb.set_visible(true);

    let mut butter = make_vfx_mesh(
        &mut node,
        "Butter",
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
    );
    butter.set_position(Vector3::new(0.0, 0.13, 0.0));
    butter.set_scale(Vector3::new(0.45, 0.08, 0.45));
    butter.set_visible(true);
    node
}

fn build_stunt_kite_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name("TurboStuntKite");
    node.set_visible(false);

    let mut sail = make_vfx_mesh(&mut node, "Sail", &mesh_cache.box_unit, &mats.cup_red);
    sail.set_rotation(Vector3::new(0.0, PI * 0.25, 0.0));
    sail.set_scale(Vector3::new(1.85, 0.08, 1.85));
    sail.set_visible(true);

    let mut stripe = make_vfx_mesh(
        &mut node,
        "Stripe",
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
    );
    stripe.set_position(Vector3::new(0.0, 0.05, 0.0));
    stripe.set_rotation(Vector3::new(0.0, PI * 0.25, 0.0));
    stripe.set_scale(Vector3::new(0.95, 0.06, 0.95));
    stripe.set_visible(true);
    node
}

fn build_zipline_post_node(
    name: &str,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vfx_shaders: &VfxShaderPalette,
) -> Gd<Node3D> {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_visible(false);

    let mut pole = make_vfx_mesh(&mut node, "Pole", &mesh_cache.cyl_8, &mats.steel);
    pole.set_position(Vector3::new(0.0, ZIPLINE_POST_HEIGHT_M * 0.5, 0.0));
    pole.set_scale(Vector3::new(0.22, ZIPLINE_POST_HEIGHT_M, 0.22));
    pole.set_visible(true);

    let mut beacon = make_shader_mesh(
        &mut node,
        "TopBeacon",
        &mesh_cache.torus_12x6,
        &vfx_shaders.ring_gold,
    );
    beacon.set_position(Vector3::new(0.0, ZIPLINE_POST_HEIGHT_M, 0.0));
    beacon.set_scale(Vector3::new(0.55, 0.22, 0.55));
    beacon.set_visible(true);
    node
}

// ---------------------------------------------------------------------------
// Shared thin Godot / math utilities (matching Pack 3A conventions)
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
    fn bumper_ricochet_aims_toward_next_bumper_and_stays_clamped() {
        let chained = compute_bumper_ricochet_vel(
            [0.0, 0.0, 0.0],
            [0.5, 0.0, 0.0],
            Some([0.5, 0.0, 6.0]),
            25.0,
            ABILITY_MAX_PROP_IMPULSE_MPS,
        );
        assert!(chained[2] > 20.0 && chained[1] > 5.0);
        let speed =
            (chained[0] * chained[0] + chained[1] * chained[1] + chained[2] * chained[2]).sqrt();
        assert!(speed <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-3);

        let solo = compute_bumper_ricochet_vel(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            None,
            999.0,
            ABILITY_MAX_FERRET_SPEED_MPS,
        );
        assert!(solo[0] > 10.0);
        let solo_speed = (solo[0] * solo[0] + solo[1] * solo[1] + solo[2] * solo[2]).sqrt();
        assert!(solo_speed <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-3);
    }

    #[test]
    fn conveyor_strip_oriented_bounds_and_nan_guards_hold() {
        assert!(is_on_conveyor_strip(
            [0.0, 1.0, 0.0],
            [0.0, 1.0],
            9.0,
            2.4,
            [0.5, 1.4, 3.8]
        ));
        assert!(!is_on_conveyor_strip(
            [0.0, 1.0, 0.0],
            [0.0, 1.0],
            9.0,
            2.4,
            [2.0, 1.4, 0.0]
        ));
        assert!(!is_on_conveyor_strip(
            [0.0, 1.0, 0.0],
            [0.0, 1.0],
            9.0,
            2.4,
            [0.0, 1.4, 5.2]
        ));
        assert!(!is_on_conveyor_strip(
            [0.0, 1.0, 0.0],
            [0.0, 1.0],
            9.0,
            2.4,
            [f32::NAN, 1.4, 0.0]
        ));
    }

    #[test]
    fn foam_hill_radius_inflates_from_start_to_max_and_tapers() {
        let r0 = compute_foam_hill_radius(0.0, 10.0, 0.4, 1.8);
        let r_mid = compute_foam_hill_radius(3.0, 10.0, 0.4, 1.8);
        let r_end = compute_foam_hill_radius(10.0, 10.0, 0.4, 1.8);
        assert!((r0 - 0.4).abs() < 1e-4);
        assert!((r_mid - 1.8).abs() < 1e-4);
        assert_eq!(r_end, 0.0);
        assert_eq!(compute_foam_hill_radius(f32::NAN, 10.0, 0.4, 1.8), 0.0);
    }

    #[test]
    fn parade_breadcrumb_ring_buffer_wraps_cleanly_with_zero_allocs() {
        let mut trail = [[0.0; 3]; PARADE_TRAIL_CAP];
        let mut head = 0_usize;
        let mut len = 0_usize;
        for step in 0..80 {
            push_parade_breadcrumb(&mut trail, &mut head, &mut len, [step as f32, 0.0, 0.0]);
        }
        assert_eq!(len, PARADE_TRAIL_CAP);
        assert_eq!(
            sample_parade_breadcrumb(&trail, head, len, 0, [0.0; 3]),
            [79.0, 0.0, 0.0]
        );
        assert_eq!(
            sample_parade_breadcrumb(&trail, head, len, 5, [0.0; 3]),
            [74.0, 0.0, 0.0]
        );
        assert_eq!(
            sample_parade_breadcrumb(&trail, head, len, 999, [0.0; 3]),
            [16.0, 0.0, 0.0]
        );
    }
}
