//! Zero-allocation pooled 3D world gizmos and 60 Hz Jolt physics controllers for Pack 2
//! wearables (indices `30..50`: Ferretzilla, Mime Wall, Psi-Crane, Cryo-Breath, Mass-Scrambler,
//! Bubble-Wand, Red-Dot Cat-Eye, Holo-Hamster Ball, Whoopee Cushion, Vending Sky-Drop, Mach-Blur,
//! Tectonic Pillar, Clown Shoes, Snap-Bricks, Roomba Paws, Shoelace-Bandit, Wormhole Portal Wand,
//! Mjolnir Plush-Hammer, Cotton-Candy Katamari, Self-Checkout Scanner).
//!
//! All nodes, `StaticBody3D` colliders, and materials are pre-allocated once at startup from
//! shared [`MeshCache`], [`MaterialPalette`], and canonical `player::gear::build_*_node` builders
//! — zero runtime heap allocations, zero inline materials, panic-free FFI.

use crate::game::activities::ActivityTracker;
use crate::game::audio::{AudioBank, SfxKind};
use crate::game::manager::ChaosManager;
use crate::game::vfx_particles::{
    ParticleStyle, VFX_COLOR_SLOT_CYAN, VFX_COLOR_SLOT_LIME, VFX_COLOR_SLOT_PURPLE,
    VFX_COLOR_SLOT_RED, WorldVfxJuice,
};
use crate::game::vfx_shaders::{VfxShaderPalette, apply_material_recursive};
use crate::physics::props::PropWorld;
use crate::physics::ragdoll_npc::NpcWorld;
use crate::physics::time_freeze::DeferredTimeStopQueue;
use crate::physics::tuning::{
    CAMERA_COLLISION_MASK, COLLISION_LAYER_WORLD, PROP_MAX_SPEED_MPS, clamp_vec3_len,
};
use crate::player::camera::OrbitCamera;
use crate::player::ferret::FerretAgent;
use crate::player::gear::{
    ABILITY_BRICK_DROP_COUNT, ABILITY_BRICK_MAX_LIVE, ABILITY_BUBBLE_COUNT,
    ABILITY_BUBBLE_LIFT_SPEED_MPS, ABILITY_BUBBLE_MAX_LIVE, ABILITY_CHECKOUT_MAX_TARGETS,
    ABILITY_CRYO_RANGE_M, ABILITY_FERRETZILLA_STOMP_POWER_MPS, ABILITY_FERRETZILLA_STOMP_RADIUS_M,
    ABILITY_HAMSTER_BALL_RADIUS_M, ABILITY_HAMSTER_KNOCKBACK_POWER_MPS,
    ABILITY_HAMSTER_KNOCKBACK_RADIUS_M, ABILITY_KATAMARI_LEAD_DIST_M, ABILITY_KATAMARI_MAX_STUCK,
    ABILITY_MACH_WAKE_PULL_MPS, ABILITY_MACH_WAKE_RADIUS_M, ABILITY_MIME_WALL_HEIGHT_M,
    ABILITY_MIME_WALL_MAX_LIVE, ABILITY_MIME_WALL_REBOUND_MPS, ABILITY_MIME_WALL_THICKNESS_M,
    ABILITY_MIME_WALL_WIDTH_M, ABILITY_PSI_CRANE_HOLD_DIST_M, ABILITY_PSI_CRANE_HOLD_HEIGHT_M,
    ABILITY_PSI_CRANE_MAX_TARGETS, ABILITY_PSI_CRANE_PULL_GAIN, ABILITY_RED_DOT_ATTRACT_RADIUS_M,
    ABILITY_RED_DOT_CAST_DIST_M, ABILITY_ROOMBA_BUMP_POWER_MPS, ABILITY_ROOMBA_BUMP_RADIUS_M,
    ABILITY_TECTONIC_HEIGHT_M, ABILITY_TECTONIC_MAX_LIVE, ABILITY_TECTONIC_WIDTH_M,
    ABILITY_VENDING_LIFETIME_SECS, AbilityTickOutcome, build_mime_wall_frame_node,
    build_mjolnir_world_node, build_portal_hoop_node, build_snap_brick_node,
    build_soap_bubble_node, build_tectonic_pillar_node, build_vending_machine_node,
    compute_brick_scatter_offsets, compute_bubble_spawn_velocities, compute_checkout_eject_vel,
    compute_katamari_orbit_offset, compute_katamari_radius, compute_mime_wall_transform,
    compute_portal_exit_transform, compute_psi_crane_hold_slot, compute_tectonic_pillar_transform,
    compute_vending_drop_positions,
};
use crate::world::landmarks::LandmarkId;
use crate::world::map::IslandMap;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::builtin::EulerOrder;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, Material, MeshInstance3D, Node3D,
    PhysicsRayQueryParameters3D, ShaderMaterial, StaticBody3D,
};
use godot::prelude::*;
use std::rc::Rc;

const MIME_WALL_POOL_CAP: usize = ABILITY_MIME_WALL_MAX_LIVE;
const TECTONIC_PILLAR_POOL_CAP: usize = ABILITY_TECTONIC_MAX_LIVE;
const VENDING_POOL_CAP: usize = 3;
const BUBBLE_POOL_CAP: usize = ABILITY_BUBBLE_MAX_LIVE;
const BRICK_POOL_CAP: usize = ABILITY_BRICK_MAX_LIVE;

const OFF_WORLD_PARK_POS: Vector3 = Vector3::new(0.0, -500.0, 0.0);
const INDOOR_FLOOR_THRESHOLD_M: f32 = 0.85;
const MIME_BONK_COOLDOWN_SECS: f32 = 0.35;
const MIME_WALL_MIN_APPROACH_SPEED_MPS: f32 = 2.2;
const TECTONIC_ERUPT_RISE_SECS: f32 = 0.22;
const TECTONIC_SINK_OUT_SECS: f32 = 0.35;
const TECTONIC_RAMP_PITCH_RAD: f32 = 0.44;
const TECTONIC_RAMP_DEPTH_M: f32 = 3.2;
const VENDING_DROP_INIT_VY_MPS: f32 = -6.0;
const VENDING_DROP_GRAVITY_MPS2: f32 = 34.0;
const VENDING_COLLIDER_SIZE_M: Vector3 = Vector3::new(1.2, 1.8, 0.85);
const BUBBLE_HORIZ_DRAG_PER_S: f32 = 1.6;
const BUBBLE_HOVER_PULL_GAIN: f32 = 9.0;
const BRICK_ARM_DELAY_SECS: f32 = 0.12;
const BRICK_LIFETIME_SECS: f32 = 26.0;
const PORTAL_DEFAULT_HEIGHT_M: f32 = 1.05;
const PORTAL_MIN_FERRET_COOLDOWN_SECS: f32 = 0.55;
const MJOLNIR_FLIGHT_GRAVITY_MPS2: f32 = 6.5;
const MJOLNIR_MAX_FLIGHT_SECS: f32 = 1.85;
const MJOLNIR_CATCH_DIST_M: f32 = 1.30;
const MJOLNIR_RECALL_PULSE_SECS: f32 = 0.08;
const KATAMARI_HOVER_PULL_GAIN: f32 = 12.0;
const KATAMARI_PICKUP_MARGIN_M: f32 = 0.90;
const CHECKOUT_STACCATO_INTERVAL_SECS: f32 = 0.28;
const FERRETZILLA_STOMP_INTERVAL_SECS: f32 = 0.42;
const FERRETZILLA_STOMP_RING_SECS: f32 = 0.36;
const PACK2_PULSE_INTERVAL_SECS: f32 = 0.14;
const MAX_RAGDOLL_VOICES_PER_BURST: usize = 2;

/// Pure-Rust floor placement height respecting elevated indoor floors vs outdoor terrain.
pub fn compute_gizmo_ground_y(origin_y_m: f32, terrain_y_m: f32) -> f32 {
    if !origin_y_m.is_finite() {
        return if terrain_y_m.is_finite() {
            terrain_y_m
        } else {
            0.0
        };
    }
    if !terrain_y_m.is_finite() || origin_y_m > terrain_y_m + INDOOR_FLOOR_THRESHOLD_M {
        origin_y_m
    } else {
        terrain_y_m
    }
}

/// Pure-Rust eruption height fraction (`0.0..=1.0`) for `TectonicGreaves` ramp pillars.
pub fn compute_tectonic_erupt_fraction(elapsed_secs: f32, remaining_secs: f32) -> f32 {
    if !elapsed_secs.is_finite() || !remaining_secs.is_finite() || remaining_secs <= 0.0 {
        return 0.0;
    }
    let rise = (elapsed_secs / TECTONIC_ERUPT_RISE_SECS).clamp(0.0, 1.0);
    let sink = (remaining_secs / TECTONIC_SINK_OUT_SECS).clamp(0.0, 1.0);
    let t = rise.min(sink);
    t * t * (3.0 - 2.0 * t)
}

struct MimeWallSlot {
    body: Gd<StaticBody3D>,
    shape_node: Gd<CollisionShape3D>,
    remaining_secs: f32,
    bonk_cooldown_secs: f32,
    pos: Vector3,
    normal: Vector3,
    spawn_order: u64,
}

struct TectonicPillarSlot {
    body: Gd<StaticBody3D>,
    shape_node: Gd<CollisionShape3D>,
    elapsed_secs: f32,
    remaining_secs: f32,
    base_pos: Vector3,
    yaw: f32,
    spawn_order: u64,
}

#[derive(Debug, Clone, Copy)]
enum VendingPhase {
    Inactive,
    Falling {
        pos: Vector3,
        vel_y: f32,
        ground_y: f32,
        yaw: f32,
        impact_radius_m: f32,
        impact_power_mps: f32,
    },
    Parked {
        pos: Vector3,
        yaw: f32,
        remaining_secs: f32,
    },
}

struct VendingSlot {
    body: Gd<StaticBody3D>,
    shape_node: Gd<CollisionShape3D>,
    target_ring: Gd<MeshInstance3D>,
    phase: VendingPhase,
    spawn_order: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackedTarget {
    Prop(u64),
    Npc(u64),
}

struct BubbleSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    vel: Vector3,
    remaining_secs: f32,
    trap_radius_m: f32,
    pop_power_mps: f32,
    trapped: Option<TrackedTarget>,
    wobble_seed: f32,
    spawn_order: u64,
}

struct BrickSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    remaining_secs: f32,
    arm_delay_secs: f32,
    trigger_radius_m: f32,
    hop_power_mps: f32,
    spawn_order: u64,
}

struct PortalSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    normal: Vector3,
    radius_m: f32,
    cooldown_secs: f32,
}

#[derive(Debug, Clone, Copy)]
enum MjolnirPhase {
    Inactive,
    FlyingOut {
        pos: Vector3,
        vel: Vector3,
        age_secs: f32,
        hit_radius_m: f32,
    },
    Pinned {
        pos: Vector3,
        target: Option<TrackedTarget>,
    },
    Recalling {
        pos: Vector3,
        speed_mps: f32,
        sweep_radius_m: f32,
        power_mps: f32,
        pulse_accum_secs: f32,
    },
}

/// Compute the sanitized, speed-clamped Mime Wall prop rebound velocity.
///
/// Rebounds props approaching either face of the wall (`vn_out < -2.2 m/s` along the outward
/// face normal `bounce_n`), reflecting outward along `+bounce_n`, and clamping to
/// `PROP_MAX_SPEED_MPS`. Returns `None` for receding, slow, or non-finite inputs.
pub fn compute_mime_wall_prop_rebound_vel(
    vel_mps: [f32; 3],
    wall_normal: [f32; 3],
    dist_n_m: f32,
) -> Option<[f32; 3]> {
    if !dist_n_m.is_finite()
        || !vel_mps.iter().all(|c| c.is_finite())
        || !wall_normal.iter().all(|c| c.is_finite())
    {
        return None;
    }
    let n_len_sq = wall_normal[0] * wall_normal[0]
        + wall_normal[1] * wall_normal[1]
        + wall_normal[2] * wall_normal[2];
    if !n_len_sq.is_finite() || n_len_sq < 1e-6 {
        return None;
    }
    let inv_n = 1.0 / n_len_sq.sqrt();
    let sign = if dist_n_m >= 0.0 { 1.0 } else { -1.0 };
    let bounce_n = [
        wall_normal[0] * inv_n * sign,
        wall_normal[1] * inv_n * sign,
        wall_normal[2] * inv_n * sign,
    ];
    let vn_out = vel_mps[0] * bounce_n[0] + vel_mps[1] * bounce_n[1] + vel_mps[2] * bounce_n[2];
    if !vn_out.is_finite() || vn_out >= -MIME_WALL_MIN_APPROACH_SPEED_MPS {
        return None;
    }
    let delta = ABILITY_MIME_WALL_REBOUND_MPS * 0.45 - vn_out * 1.4;
    let raw = [
        vel_mps[0] + bounce_n[0] * delta,
        vel_mps[1] + bounce_n[1] * delta,
        vel_mps[2] + bounce_n[2] * delta,
    ];
    if !raw.iter().all(|c| c.is_finite()) {
        return None;
    }
    let clamped = clamp_vec3_len(raw, PROP_MAX_SPEED_MPS);
    if !clamped.iter().all(|c| c.is_finite()) {
        return None;
    }
    Some(clamped)
}

/// Complete lazily-initialized world-gizmo controller for all 20 Pack 2 wearables.
///
/// Allocates zero Godot nodes at startup; the underlying pooled rig and `StaticBody3D` colliders
/// are mounted on the first Pack 2 ability activation and torn down cleanly on `shutdown`.
pub struct Pack2WorldGizmos {
    parent: Gd<Node3D>,
    mats: Rc<MaterialPalette>,
    mesh_cache: Rc<MeshCache>,
    vfx_shaders: Rc<VfxShaderPalette>,
    inner: Option<Box<Pack2WorldGizmosInner>>,
}

impl Pack2WorldGizmos {
    /// Create a lightweight lazy handle for Pack 2 world gizmos under `parent` (zero boot nodes).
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

    fn ensure_init(&mut self) -> Option<&mut Pack2WorldGizmosInner> {
        if self.inner.is_none() {
            if !self.parent.is_instance_valid() || !self.parent.is_inside_tree() {
                return None;
            }
            self.inner = Some(Box::new(Pack2WorldGizmosInner::new(
                &mut self.parent,
                &self.mats,
                &self.mesh_cache,
                &self.vfx_shaders,
            )));
        }
        self.inner.as_deref_mut()
    }

    /// Number of currently live solid Mime Walls (`0..=3`).
    pub fn mime_walls_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.mime_walls_live())
    }

    /// Number of currently live erupted Tectonic Pillars (`0..=3`).
    pub fn tectonic_pillars_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.tectonic_pillars_live())
    }

    /// Number of currently falling or parked ACME Vending Machines (`0..=3`).
    pub fn vending_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.vending_live())
    }

    /// Number of currently floating soap trap bubbles (`0..=6`).
    pub fn bubbles_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.bubbles_live())
    }

    /// Number of currently live scattered Snap-Bricks (`0..=16`).
    pub fn bricks_live(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.bricks_live())
    }

    /// Returns `true` when both Orange and Teal wormhole portals are placed and linked.
    pub fn portals_linked(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.portals_linked())
    }

    /// Returns `true` while Mjolnir Plush-Hammer is flying, pinned, or recalling in the world.
    pub fn mjolnir_out(&self) -> bool {
        self.inner.as_ref().is_some_and(|i| i.mjolnir_out())
    }

    /// Number of props + NPCs currently levitated by Psi-Crane.
    pub fn psi_crane_held(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.psi_crane_held())
    }

    /// Number of props + NPCs currently stuck to the rolling Cotton-Candy Katamari.
    pub fn katamari_stuck(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.katamari_stuck())
    }

    /// Number of props + NPCs currently tagged for Self-Checkout Scanner ejection.
    pub fn checkout_tagged(&self) -> usize {
        self.inner.as_ref().map_or(0, |i| i.checkout_tagged())
    }

    /// Unpin any prop or NPC currently pinned by Mjolnir before resetting gizmos (e.g. fast-travel).
    pub fn release_mjolnir_pin(&mut self, props: &mut PropWorld, npcs: &mut NpcWorld) {
        if let Some(inner) = self.inner.as_deref_mut() {
            inner.release_mjolnir_pin(props, npcs);
        }
    }

    /// Hide and park all Pack 2 world gizmos immediately (e.g., on fast-travel teleport).
    pub fn reset(&mut self) {
        if let Some(inner) = self.inner.as_deref_mut() {
            inner.reset();
        }
    }

    /// Free the pooled Pack 2 world gizmo container cleanly on `exit_tree`.
    pub fn shutdown(&mut self) {
        if let Some(mut inner) = self.inner.take() {
            inner.shutdown();
        }
    }

    /// Place a solid Jolt `StaticBody3D` invisible glass Mime Wall ahead of the ferret.
    pub fn place_mime_wall(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        duration_secs: f32,
        max_live: usize,
        map: &IslandMap,
    ) {
        let Some(inner) = self.ensure_init() else {
            return;
        };
        inner.place_mime_wall(origin, fwd, duration_secs, max_live, map);
    }

    /// Erupt a solid angled Tectonic Pillar ramp from the ground and launch nearby targets skyward.
    #[allow(clippy::too_many_arguments)]
    pub fn erupt_tectonic_pillar(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        duration_secs: f32,
        launch_radius_m: f32,
        launch_power_mps: f32,
        max_live: usize,
        map: &IslandMap,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
    ) -> (Vector3, usize, Vec<(Option<LandmarkId>, bool)>) {
        let Some(inner) = self.ensure_init() else {
            return (origin, 0, Vec::new());
        };
        inner.erupt_tectonic_pillar(
            origin,
            fwd,
            duration_secs,
            launch_radius_m,
            launch_power_mps,
            max_live,
            map,
            props,
            npcs,
            queue,
        )
    }

    /// Spawn an ACME sky-drop Vending Machine high above the aim point.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_vending_drop(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        drop_height_m: f32,
        impact_radius_m: f32,
        impact_power_mps: f32,
        max_live: usize,
        map: &IslandMap,
    ) -> Vector3 {
        let Some(inner) = self.ensure_init() else {
            return origin;
        };
        inner.spawn_vending_drop(
            origin,
            fwd,
            drop_height_m,
            impact_radius_m,
            impact_power_mps,
            max_live,
            map,
        )
    }

    /// Blow fanned iridescent soap trap bubbles forward from the ferret.
    pub fn spawn_bubbles(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        bubble_count: usize,
        duration_secs: f32,
        trap_radius_m: f32,
        pop_power_mps: f32,
    ) {
        let Some(inner) = self.ensure_init() else {
            return;
        };
        inner.spawn_bubbles(
            origin,
            fwd,
            bubble_count,
            duration_secs,
            trap_radius_m,
            pop_power_mps,
        );
    }

    /// Scatter colorful Snap-Bricks across the ground ahead of the ferret.
    pub fn scatter_bricks(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        brick_count: usize,
        trigger_radius_m: f32,
        hop_power_mps: f32,
        map: &IslandMap,
    ) {
        let Some(inner) = self.ensure_init() else {
            return;
        };
        inner.scatter_bricks(
            origin,
            fwd,
            brick_count,
            trigger_radius_m,
            hop_power_mps,
            map,
        );
    }

    /// Place the Orange (`is_teal = false`) or Teal (`is_teal = true`) wormhole portal hoop.
    #[allow(clippy::too_many_arguments)]
    pub fn place_portal(
        &mut self,
        is_teal: bool,
        origin: Vector3,
        fwd: Vector3,
        cast_range_m: f32,
        portal_radius_m: f32,
        cooldown_secs: f32,
        map: &IslandMap,
        world_host: &Gd<Node3D>,
    ) -> Vector3 {
        let Some(inner) = self.ensure_init() else {
            return origin;
        };
        inner.place_portal(
            is_teal,
            origin,
            fwd,
            cast_range_m,
            portal_radius_m,
            cooldown_secs,
            map,
            world_host,
        )
    }

    /// Hurl the cosmic Mjolnir Plush-Hammer forward to pin the first struck prop or NPC.
    #[allow(clippy::too_many_arguments)]
    pub fn hurl_mjolnir(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        launch_speed_mps: f32,
        hit_radius_m: f32,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        ferret: &mut FerretAgent,
    ) {
        let Some(inner) = self.ensure_init() else {
            return;
        };
        inner.hurl_mjolnir(
            origin,
            fwd,
            launch_speed_mps,
            hit_radius_m,
            props,
            npcs,
            ferret,
        );
    }

    /// Recall the cosmic Mjolnir Plush-Hammer, unpinning any target and bowling everything on return.
    pub fn recall_mjolnir(
        &mut self,
        recall_speed_mps: f32,
        sweep_radius_m: f32,
        recall_power_mps: f32,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        ferret: &mut FerretAgent,
    ) -> Option<Vector3> {
        let Some(inner) = self.inner.as_deref_mut() else {
            ferret.ability_state.set_mjolnir_out(false);
            return None;
        };
        inner.recall_mjolnir(
            recall_speed_mps,
            sweep_radius_m,
            recall_power_mps,
            props,
            npcs,
            ferret,
        )
    }

    /// Acquire up to `max_targets` nearest props/NPCs in front cone for Psi-Crane levitation.
    #[allow(clippy::too_many_arguments)]
    pub fn start_psi_crane(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        max_targets: usize,
        slam_power_mps: f32,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> usize {
        let Some(inner) = self.ensure_init() else {
            return 0;
        };
        inner.start_psi_crane(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            max_targets,
            slam_power_mps,
            props,
            npcs,
        )
    }

    /// Violently slam all currently levitated Psi-Crane props & NPCs downward and forward.
    #[allow(clippy::too_many_arguments)]
    pub fn slam_psi_crane(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        override_power_mps: Option<f32>,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        nearest_landmark: LandmarkId,
    ) -> usize {
        let Some(inner) = self.inner.as_deref_mut() else {
            return 0;
        };
        inner.slam_psi_crane(
            fpos,
            fwd,
            override_power_mps,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            nearest_landmark,
        )
    }

    /// Initialize a rolling Cotton-Candy Katamari ball ahead of the ferret.
    pub fn start_katamari(&mut self, max_stuck: usize, fling_power_mps: f32) {
        let Some(inner) = self.ensure_init() else {
            return;
        };
        inner.start_katamari(max_stuck, fling_power_mps);
    }

    /// Tag up to `max_targets` props/NPCs in front cone for Self-Checkout Scanner sky-ejection.
    #[allow(clippy::too_many_arguments)]
    pub fn start_checkout_scan(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        max_targets: usize,
        eject_y_mps: f32,
        eject_out_mps: f32,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> usize {
        let Some(inner) = self.ensure_init() else {
            return 0;
        };
        inner.start_checkout_scan(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            max_targets,
            eject_y_mps,
            eject_out_mps,
            props,
            npcs,
        )
    }

    /// Advance all Pack 2 world gizmos, colliders, portals, Mjolnir, Psi-Crane, Katamari,
    /// Checkout Scanner, and sustained overlays at 60 Hz with zero heap allocations.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        tick: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        world_host: &Gd<Node3D>,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if self.inner.is_none() {
            let needs_init = tick.ferretzilla_active
                || tick.hamster_ball_active
                || tick.red_dot_active
                || tick.mach_blur_active
                || tick.roomba_active
                || tick.cryo_beam_active
                || tick.psi_crane_active
                || tick.psi_crane_just_slammed
                || tick.katamari_active
                || tick.katamari_just_ended_fling
                || tick.checkout_scan_active;
            if !needs_init {
                return;
            }
            if self.ensure_init().is_none() {
                return;
            }
        }
        if let Some(inner) = self.inner.as_deref_mut() {
            inner.step(
                safe_dt,
                world_dt,
                tick,
                ferret,
                props,
                npcs,
                queue,
                chaos,
                activities,
                audio,
                camera,
                map,
                world_host,
                nearest_landmark,
                juice,
            );
        }
    }
}

/// Complete pooled world-gizmo controller for all 20 Pack 2 wearables (zero runtime allocations).
struct Pack2WorldGizmosInner {
    root: Gd<Node3D>,
    mime_walls: [MimeWallSlot; MIME_WALL_POOL_CAP],
    tectonic_pillars: [TectonicPillarSlot; TECTONIC_PILLAR_POOL_CAP],
    vendings: [VendingSlot; VENDING_POOL_CAP],
    bubbles: [BubbleSlot; BUBBLE_POOL_CAP],
    bricks: [BrickSlot; BRICK_POOL_CAP],
    portal_orange: PortalSlot,
    portal_teal: PortalSlot,
    ferret_portal_cooldown_secs: f32,
    mjolnir_node: Gd<Node3D>,
    mjolnir_phase: MjolnirPhase,
    psi_ring: Gd<MeshInstance3D>,
    psi_beam: Gd<MeshInstance3D>,
    psi_held_props: Vec<u64>,
    psi_held_npcs: Vec<u64>,
    psi_slam_power_mps: f32,
    katamari_ball: Gd<MeshInstance3D>,
    katamari_ring: Gd<MeshInstance3D>,
    katamari_props: Vec<u64>,
    katamari_npcs: Vec<u64>,
    katamari_spin_rad: f32,
    katamari_max_stuck: usize,
    katamari_fling_power_mps: f32,
    checkout_targets: [Option<TrackedTarget>; ABILITY_CHECKOUT_MAX_TARGETS],
    checkout_rings: [Gd<MeshInstance3D>; ABILITY_CHECKOUT_MAX_TARGETS],
    checkout_beam: Gd<MeshInstance3D>,
    checkout_eject_timer_secs: f32,
    checkout_eject_y_mps: f32,
    checkout_eject_out_mps: f32,
    checkout_beep_step: u8,
    hamster_dome: Gd<MeshInstance3D>,
    hamster_ring: Gd<MeshInstance3D>,
    red_dot_orb: Gd<MeshInstance3D>,
    red_dot_beam: Gd<MeshInstance3D>,
    cryo_cone: Gd<MeshInstance3D>,
    stomp_ring: Gd<MeshInstance3D>,
    stomp_ring_center: Vector3,
    stomp_ring_timer_secs: f32,
    ferretzilla_stomp_accum_secs: f32,
    pulse_accum_secs: f32,
    vfx_time_secs: f32,
    next_spawn_order: u64,
    scratch_props: Vec<u64>,
    scratch_npcs: Vec<u64>,
    ray_query: Gd<PhysicsRayQueryParameters3D>,
}

impl Pack2WorldGizmosInner {
    /// Allocate and mount all pooled Pack 2 world gizmos and Jolt colliders on first Pack 2 use.
    fn new(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("Pack2WorldGizmos");
        parent.add_child(&root);

        let mime_wall_mat = vfx_shaders.wall_mime_shimmer.clone().upcast::<Material>();
        let soap_bubble_mat = vfx_shaders
            .dome_soap_iridescent
            .clone()
            .upcast::<Material>();
        let portal_orange_mat = vfx_shaders.portal_orange.clone().upcast::<Material>();
        let portal_teal_mat = vfx_shaders.portal_teal.clone().upcast::<Material>();

        // 1. MimeWallPool (3 solid StaticBody3D glass walls).
        let mut mime_box = BoxShape3D::new_gd();
        mime_box.set_size(Vector3::new(
            ABILITY_MIME_WALL_WIDTH_M,
            ABILITY_MIME_WALL_HEIGHT_M,
            ABILITY_MIME_WALL_THICKNESS_M,
        ));
        let mime_walls = std::array::from_fn(|i| {
            let mut body = StaticBody3D::new_alloc();
            body.set_name(&format!("MimeWall_{i}"));
            body.set_collision_layer(COLLISION_LAYER_WORLD);
            body.set_collision_mask(COLLISION_LAYER_WORLD);
            body.set_visible(false);
            let mut cs = CollisionShape3D::new_alloc();
            cs.set_shape(&mime_box);
            cs.set_disabled(true);
            body.add_child(&cs);
            let mut vis = build_mime_wall_frame_node(mats, mesh_cache);
            vis.set_name("Visual");
            apply_material_recursive(&mut vis, &mime_wall_mat);
            body.add_child(&vis);
            root.add_child(&body);
            if body.is_inside_tree() {
                body.set_global_position(OFF_WORLD_PARK_POS);
            }
            MimeWallSlot {
                body,
                shape_node: cs,
                remaining_secs: 0.0,
                bonk_cooldown_secs: 0.0,
                pos: OFF_WORLD_PARK_POS,
                normal: Vector3::FORWARD,
                spawn_order: 0,
            }
        });

        // 2. TectonicPillarPool (3 angled solid StaticBody3D stunt ramps).
        let mut pillar_box = BoxShape3D::new_gd();
        pillar_box.set_size(Vector3::new(
            ABILITY_TECTONIC_WIDTH_M,
            ABILITY_TECTONIC_HEIGHT_M,
            TECTONIC_RAMP_DEPTH_M,
        ));
        let tectonic_pillars = std::array::from_fn(|i| {
            let mut body = StaticBody3D::new_alloc();
            body.set_name(&format!("TectonicPillar_{i}"));
            body.set_collision_layer(COLLISION_LAYER_WORLD);
            body.set_collision_mask(COLLISION_LAYER_WORLD);
            body.set_visible(false);
            let mut cs = CollisionShape3D::new_alloc();
            cs.set_shape(&pillar_box);
            cs.set_position(Vector3::new(0.0, ABILITY_TECTONIC_HEIGHT_M * 0.45, 0.0));
            cs.set_rotation(Vector3::new(-TECTONIC_RAMP_PITCH_RAD, 0.0, 0.0));
            cs.set_disabled(true);
            body.add_child(&cs);
            let mut vis = build_tectonic_pillar_node(mats, mesh_cache);
            vis.set_name("Visual");
            body.add_child(&vis);
            root.add_child(&body);
            if body.is_inside_tree() {
                body.set_global_position(OFF_WORLD_PARK_POS);
            }
            TectonicPillarSlot {
                body,
                shape_node: cs,
                elapsed_secs: 0.0,
                remaining_secs: 0.0,
                base_pos: OFF_WORLD_PARK_POS,
                yaw: 0.0,
                spawn_order: 0,
            }
        });

        // 3. VendingPool (3 ACME sky-drop vending machines + target rings).
        let mut vending_box = BoxShape3D::new_gd();
        vending_box.set_size(VENDING_COLLIDER_SIZE_M);
        let vendings = std::array::from_fn(|i| {
            let mut body = StaticBody3D::new_alloc();
            body.set_name(&format!("VendingDrop_{i}"));
            body.set_collision_layer(COLLISION_LAYER_WORLD);
            body.set_collision_mask(COLLISION_LAYER_WORLD);
            body.set_visible(false);
            let mut cs = CollisionShape3D::new_alloc();
            cs.set_shape(&vending_box);
            cs.set_position(Vector3::new(0.0, VENDING_COLLIDER_SIZE_M.y * 0.5, 0.0));
            cs.set_disabled(true);
            body.add_child(&cs);
            let mut vis = build_vending_machine_node(mats, mesh_cache);
            vis.set_name("Visual");
            body.add_child(&vis);
            root.add_child(&body);
            if body.is_inside_tree() {
                body.set_global_position(OFF_WORLD_PARK_POS);
            }

            let target_ring = make_shader_mesh(
                &mut root,
                &format!("VendingTargetRing_{i}"),
                &mesh_cache.torus_12x6,
                &vfx_shaders.ring_red,
            );
            VendingSlot {
                body,
                shape_node: cs,
                target_ring,
                phase: VendingPhase::Inactive,
                spawn_order: 0,
            }
        });

        // 4. BubblePool (6 floating iridescent trap bubbles).
        let bubbles = std::array::from_fn(|i| {
            let mut node = build_soap_bubble_node(mats, mesh_cache);
            node.set_name(&format!("SoapBubble_{i}"));
            apply_material_recursive(&mut node, &soap_bubble_mat);
            node.set_visible(false);
            root.add_child(&node);
            BubbleSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                vel: Vector3::ZERO,
                remaining_secs: 0.0,
                trap_radius_m: 1.65,
                pop_power_mps: 16.5,
                trapped: None,
                wobble_seed: (i as f32) * 1.43,
                spawn_order: 0,
            }
        });

        // 5. BrickPool (16 scattered colorful Snap-Bricks).
        let bricks = std::array::from_fn(|i| {
            let mut node = build_snap_brick_node(i, mats, mesh_cache);
            node.set_name(&format!("SnapBrick_{i}"));
            node.set_visible(false);
            root.add_child(&node);
            BrickSlot {
                node,
                active: false,
                pos: Vector3::ZERO,
                remaining_secs: 0.0,
                arm_delay_secs: 0.0,
                trigger_radius_m: 1.05,
                hop_power_mps: 16.5,
                spawn_order: 0,
            }
        });

        // 6. PortalPair (Orange + Teal hoops).
        let mut orange_node = build_portal_hoop_node(false, mats, mesh_cache);
        orange_node.set_name("WormholeOrange");
        apply_material_recursive(&mut orange_node, &portal_orange_mat);
        orange_node.set_visible(false);
        root.add_child(&orange_node);
        let portal_orange = PortalSlot {
            node: orange_node,
            active: false,
            pos: Vector3::ZERO,
            normal: Vector3::FORWARD,
            radius_m: 1.65,
            cooldown_secs: 0.85,
        };

        let mut teal_node = build_portal_hoop_node(true, mats, mesh_cache);
        teal_node.set_name("WormholeTeal");
        apply_material_recursive(&mut teal_node, &portal_teal_mat);
        teal_node.set_visible(false);
        root.add_child(&teal_node);
        let portal_teal = PortalSlot {
            node: teal_node,
            active: false,
            pos: Vector3::ZERO,
            normal: Vector3::FORWARD,
            radius_m: 1.65,
            cooldown_secs: 0.85,
        };

        // 7. Mjolnir world plush-hammer node.
        let mut mjolnir_node = build_mjolnir_world_node(mats, mesh_cache);
        mjolnir_node.set_name("WorldMjolnirHammer");
        mjolnir_node.set_visible(false);
        root.add_child(&mjolnir_node);

        // 8. Psi-Crane, Katamari, Checkout Scanner, Hamster Ball, Red Dot, Cryo Cone, Stomp Ring VFX.
        let psi_ring = make_shader_mesh(
            &mut root,
            "PsiCraneRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_purple,
        );
        let psi_beam = make_shader_mesh(
            &mut root,
            "PsiCraneBeamVfx",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_psi_magenta,
        );
        let katamari_ball = make_shader_mesh(
            &mut root,
            "KatamariBallVfx",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_katamari_pink,
        );
        let katamari_ring = make_shader_mesh(
            &mut root,
            "KatamariSwirlRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_purple,
        );
        let checkout_rings = std::array::from_fn(|i| {
            make_shader_mesh(
                &mut root,
                &format!("CheckoutRing_{i}"),
                &mesh_cache.torus_12x6,
                &vfx_shaders.ring_red,
            )
        });
        let checkout_beam = make_shader_mesh(
            &mut root,
            "CheckoutBeamVfx",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_scanner_crimson,
        );
        let hamster_dome = make_shader_mesh(
            &mut root,
            "HoloHamsterDomeVfx",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_hamster_energy,
        );
        let hamster_ring = make_shader_mesh(
            &mut root,
            "HoloHamsterRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan,
        );
        let red_dot_orb = make_shader_mesh(
            &mut root,
            "RedDotOrbVfx",
            &mesh_cache.sphere_12x6,
            &vfx_shaders.beam_laser_ruby,
        );
        let red_dot_beam = make_shader_mesh(
            &mut root,
            "RedDotBeamVfx",
            &mesh_cache.cyl_8,
            &vfx_shaders.beam_laser_ruby,
        );
        let cryo_cone = make_shader_mesh(
            &mut root,
            "CryoBreathConeVfx",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_cryo_frost,
        );
        let stomp_ring = make_shader_mesh(
            &mut root,
            "FerretzillaStompRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_lime,
        );

        let mut ray_query = PhysicsRayQueryParameters3D::new_gd();
        ray_query.set_collision_mask(CAMERA_COLLISION_MASK);
        ray_query.set_hit_from_inside(false);

        Self {
            root,
            mime_walls,
            tectonic_pillars,
            vendings,
            bubbles,
            bricks,
            portal_orange,
            portal_teal,
            ferret_portal_cooldown_secs: 0.0,
            mjolnir_node,
            mjolnir_phase: MjolnirPhase::Inactive,
            psi_ring,
            psi_beam,
            psi_held_props: Vec::with_capacity(ABILITY_PSI_CRANE_MAX_TARGETS),
            psi_held_npcs: Vec::with_capacity(ABILITY_PSI_CRANE_MAX_TARGETS),
            psi_slam_power_mps: 28.0,
            katamari_ball,
            katamari_ring,
            katamari_props: Vec::with_capacity(ABILITY_KATAMARI_MAX_STUCK),
            katamari_npcs: Vec::with_capacity(ABILITY_KATAMARI_MAX_STUCK),
            katamari_spin_rad: 0.0,
            katamari_max_stuck: ABILITY_KATAMARI_MAX_STUCK,
            katamari_fling_power_mps: 24.0,
            checkout_targets: [None; ABILITY_CHECKOUT_MAX_TARGETS],
            checkout_rings,
            checkout_beam,
            checkout_eject_timer_secs: 0.0,
            checkout_eject_y_mps: 22.0,
            checkout_eject_out_mps: 9.5,
            checkout_beep_step: 0,
            hamster_dome,
            hamster_ring,
            red_dot_orb,
            red_dot_beam,
            cryo_cone,
            stomp_ring,
            stomp_ring_center: Vector3::ZERO,
            stomp_ring_timer_secs: 0.0,
            ferretzilla_stomp_accum_secs: 0.0,
            pulse_accum_secs: 0.0,
            vfx_time_secs: 0.0,
            next_spawn_order: 1,
            scratch_props: Vec::with_capacity(16),
            scratch_npcs: Vec::with_capacity(16),
            ray_query,
        }
    }

    /// Number of currently live solid Mime Walls (`0..=3`).
    pub fn mime_walls_live(&self) -> usize {
        self.mime_walls
            .iter()
            .filter(|w| w.remaining_secs > 0.0)
            .count()
    }

    /// Number of currently live erupted Tectonic Pillars (`0..=3`).
    pub fn tectonic_pillars_live(&self) -> usize {
        self.tectonic_pillars
            .iter()
            .filter(|p| p.remaining_secs > 0.0)
            .count()
    }

    /// Number of currently falling or parked ACME Vending Machines (`0..=3`).
    pub fn vending_live(&self) -> usize {
        self.vendings
            .iter()
            .filter(|v| !matches!(v.phase, VendingPhase::Inactive))
            .count()
    }

    /// Number of currently floating soap trap bubbles (`0..=6`).
    pub fn bubbles_live(&self) -> usize {
        self.bubbles.iter().filter(|b| b.active).count()
    }

    /// Number of currently live scattered Snap-Bricks (`0..=16`).
    pub fn bricks_live(&self) -> usize {
        self.bricks.iter().filter(|b| b.active).count()
    }

    /// Returns `true` when both Orange and Teal wormhole portals are placed and linked.
    pub fn portals_linked(&self) -> bool {
        self.portal_orange.active && self.portal_teal.active
    }

    /// Returns `true` while Mjolnir Plush-Hammer is flying, pinned, or recalling in the world.
    pub fn mjolnir_out(&self) -> bool {
        !matches!(self.mjolnir_phase, MjolnirPhase::Inactive)
    }

    /// Number of props + NPCs currently levitated by Psi-Crane.
    pub fn psi_crane_held(&self) -> usize {
        self.psi_held_props.len() + self.psi_held_npcs.len()
    }

    /// Number of props + NPCs currently stuck to the rolling Cotton-Candy Katamari.
    pub fn katamari_stuck(&self) -> usize {
        self.katamari_props.len() + self.katamari_npcs.len()
    }

    /// Number of props + NPCs currently tagged for Self-Checkout Scanner ejection.
    pub fn checkout_tagged(&self) -> usize {
        self.checkout_targets.iter().filter(|t| t.is_some()).count()
    }

    /// Unpin any prop or NPC currently pinned by Mjolnir before resetting gizmos (e.g. fast-travel).
    pub fn release_mjolnir_pin(&mut self, props: &mut PropWorld, npcs: &mut NpcWorld) {
        if let MjolnirPhase::Pinned {
            target: Some(target),
            ..
        } = self.mjolnir_phase
        {
            match target {
                TrackedTarget::Prop(rid_id) => {
                    let _unpinned = props.pin_prop_by_rid_id(rid_id, false);
                }
                TrackedTarget::Npc(npc_id) => {
                    let _unpinned = npcs.pin_npc_by_id(npc_id, false);
                }
            }
        }
    }

    /// Hide and park all Pack 2 world gizmos immediately (e.g., on fast-travel teleport).
    pub fn reset(&mut self) {
        for slot in &mut self.mime_walls {
            slot.remaining_secs = 0.0;
            slot.bonk_cooldown_secs = 0.0;
            park_static_gizmo(&mut slot.body, &mut slot.shape_node);
        }
        for slot in &mut self.tectonic_pillars {
            slot.remaining_secs = 0.0;
            slot.elapsed_secs = 0.0;
            park_static_gizmo(&mut slot.body, &mut slot.shape_node);
        }
        for slot in &mut self.vendings {
            slot.phase = VendingPhase::Inactive;
            park_static_gizmo(&mut slot.body, &mut slot.shape_node);
            hide_mesh(&mut slot.target_ring);
        }
        for slot in &mut self.bubbles {
            slot.active = false;
            slot.trapped = None;
            hide_node(&mut slot.node);
        }
        for slot in &mut self.bricks {
            slot.active = false;
            hide_node(&mut slot.node);
        }
        self.portal_orange.active = false;
        self.portal_teal.active = false;
        self.ferret_portal_cooldown_secs = 0.0;
        hide_node(&mut self.portal_orange.node);
        hide_node(&mut self.portal_teal.node);

        self.mjolnir_phase = MjolnirPhase::Inactive;
        hide_node(&mut self.mjolnir_node);

        self.psi_held_props.clear();
        self.psi_held_npcs.clear();
        hide_mesh(&mut self.psi_ring);
        hide_mesh(&mut self.psi_beam);

        self.katamari_props.clear();
        self.katamari_npcs.clear();
        hide_mesh(&mut self.katamari_ball);
        hide_mesh(&mut self.katamari_ring);

        for slot in &mut self.checkout_targets {
            *slot = None;
        }
        for ring in &mut self.checkout_rings {
            hide_mesh(ring);
        }
        hide_mesh(&mut self.checkout_beam);
        hide_mesh(&mut self.hamster_dome);
        hide_mesh(&mut self.hamster_ring);
        hide_mesh(&mut self.red_dot_orb);
        hide_mesh(&mut self.red_dot_beam);
        hide_mesh(&mut self.cryo_cone);
        hide_mesh(&mut self.stomp_ring);
        self.stomp_ring_timer_secs = 0.0;
        self.ferretzilla_stomp_accum_secs = 0.0;
        self.pulse_accum_secs = 0.0;
    }

    /// Free the pooled Pack 2 world gizmo container cleanly on `exit_tree`.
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

    /// Place a solid Jolt `StaticBody3D` invisible glass Mime Wall ahead of the ferret.
    pub fn place_mime_wall(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        duration_secs: f32,
        max_live: usize,
        map: &IslandMap,
    ) {
        let cap = max_live.clamp(1, MIME_WALL_POOL_CAP);
        let idx = self.mime_walls[..cap]
            .iter()
            .position(|s| s.remaining_secs <= 0.0)
            .unwrap_or_else(|| {
                self.mime_walls[..cap]
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.spawn_order)
                    .map_or(0, |(i, _)| i)
            });
        let (pos_arr, yaw) =
            compute_mime_wall_transform([origin.x, origin.y, origin.z], [fwd.x, fwd.y, fwd.z]);
        let ground_y = compute_gizmo_ground_y(origin.y, map.height(pos_arr[0], pos_arr[2]));
        let pos = Vector3::new(
            pos_arr[0],
            ground_y + ABILITY_MIME_WALL_HEIGHT_M * 0.5,
            pos_arr[2],
        );
        let normal = Vector3::new(yaw.sin(), 0.0, yaw.cos()).normalized_or_zero();
        let ord = self.alloc_order();
        let slot = &mut self.mime_walls[idx];
        slot.remaining_secs = duration_secs.clamp(1.0, 20.0);
        slot.bonk_cooldown_secs = 0.0;
        slot.pos = pos;
        slot.normal = if normal.length_squared() > 1e-4 {
            normal
        } else {
            Vector3::FORWARD
        };
        slot.spawn_order = ord;
        if slot.body.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
            slot.body.set_global_transform(Transform3D::new(basis, pos));
            slot.body.set_visible(true);
        }
        if slot.shape_node.is_instance_valid() {
            slot.shape_node.set_disabled(false);
        }
    }

    /// Erupt a solid angled Tectonic Pillar ramp from the ground and launch nearby targets skyward.
    #[allow(clippy::too_many_arguments)]
    pub fn erupt_tectonic_pillar(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        duration_secs: f32,
        launch_radius_m: f32,
        launch_power_mps: f32,
        max_live: usize,
        map: &IslandMap,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
    ) -> (Vector3, usize, Vec<(Option<LandmarkId>, bool)>) {
        let cap = max_live.clamp(1, TECTONIC_PILLAR_POOL_CAP);
        let idx = self.tectonic_pillars[..cap]
            .iter()
            .position(|s| s.remaining_secs <= 0.0)
            .unwrap_or_else(|| {
                self.tectonic_pillars[..cap]
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.spawn_order)
                    .map_or(0, |(i, _)| i)
            });
        let (pos_arr, yaw) = compute_tectonic_pillar_transform(
            [origin.x, origin.y, origin.z],
            [fwd.x, fwd.y, fwd.z],
        );
        let ground_y = compute_gizmo_ground_y(origin.y, map.height(pos_arr[0], pos_arr[2]));
        let base_pos = Vector3::new(pos_arr[0], ground_y, pos_arr[2]);
        let ord = self.alloc_order();
        let slot = &mut self.tectonic_pillars[idx];
        slot.elapsed_secs = 0.0;
        slot.remaining_secs = duration_secs.clamp(1.0, 20.0);
        slot.base_pos = base_pos;
        slot.yaw = yaw;
        slot.spawn_order = ord;
        if slot.body.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
            let start_pos = base_pos - Vector3::new(0.0, ABILITY_TECTONIC_HEIGHT_M * 0.85, 0.0);
            slot.body
                .set_global_transform(Transform3D::new(basis, start_pos));
            slot.body.set_visible(true);
        }
        if slot.shape_node.is_instance_valid() {
            slot.shape_node.set_disabled(false);
        }

        let launch_center = base_pos + Vector3::new(0.0, 0.55, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            launch_center,
            launch_radius_m,
            launch_power_mps,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            launch_center,
            launch_radius_m,
            launch_power_mps * 0.92,
            queue,
        );
        (base_pos, p_hits, n_hits)
    }

    /// Spawn an ACME sky-drop Vending Machine high above the aim point.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_vending_drop(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        drop_height_m: f32,
        impact_radius_m: f32,
        impact_power_mps: f32,
        max_live: usize,
        map: &IslandMap,
    ) -> Vector3 {
        let cap = max_live.clamp(1, VENDING_POOL_CAP);
        let idx = self.vendings[..cap]
            .iter()
            .position(|s| matches!(s.phase, VendingPhase::Inactive))
            .unwrap_or_else(|| {
                self.vendings[..cap]
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.spawn_order)
                    .map_or(0, |(i, _)| i)
            });
        let (_sky_arr, ground_arr) =
            compute_vending_drop_positions([origin.x, origin.y, origin.z], [fwd.x, fwd.y, fwd.z]);
        let ground_y = compute_gizmo_ground_y(origin.y, map.height(ground_arr[0], ground_arr[2]));
        let height = drop_height_m.clamp(5.5, 18.0);
        let spawn_pos = Vector3::new(ground_arr[0], ground_y + height, ground_arr[2]);
        let yaw = fwd.x.atan2(fwd.z) + std::f32::consts::PI;
        let ord = self.alloc_order();
        let slot = &mut self.vendings[idx];
        slot.phase = VendingPhase::Falling {
            pos: spawn_pos,
            vel_y: VENDING_DROP_INIT_VY_MPS,
            ground_y,
            yaw,
            impact_radius_m,
            impact_power_mps,
        };
        slot.spawn_order = ord;
        if slot.shape_node.is_instance_valid() {
            slot.shape_node.set_disabled(true);
        }
        if slot.body.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
            slot.body
                .set_global_transform(Transform3D::new(basis, spawn_pos));
            slot.body.set_visible(true);
        }
        let target_pos = Vector3::new(ground_arr[0], ground_y + 0.12, ground_arr[2]);
        if slot.target_ring.is_instance_valid() {
            slot.target_ring.set_global_position(target_pos);
            slot.target_ring.set_scale(Vector3::new(2.2, 0.28, 2.2));
            slot.target_ring.set_visible(true);
        }
        target_pos
    }

    /// Blow fanned iridescent soap trap bubbles forward from the ferret.
    pub fn spawn_bubbles(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        bubble_count: usize,
        duration_secs: f32,
        trap_radius_m: f32,
        pop_power_mps: f32,
    ) {
        let vels = compute_bubble_spawn_velocities([fwd.x, fwd.y, fwd.z]);
        let count = bubble_count.clamp(1, ABILITY_BUBBLE_COUNT);
        let start_base = origin + fwd * 0.95 + Vector3::new(0.0, 0.65, 0.0);
        for &vel_arr in vels.iter().take(count) {
            let idx = self
                .bubbles
                .iter()
                .position(|b| !b.active)
                .unwrap_or_else(|| {
                    self.bubbles
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, b)| b.spawn_order)
                        .map_or(0, |(i, _)| i)
                });
            let ord = self.alloc_order();
            let slot = &mut self.bubbles[idx];
            slot.active = true;
            slot.pos = start_base;
            slot.vel = Vector3::new(vel_arr[0], vel_arr[1], vel_arr[2]);
            slot.remaining_secs = duration_secs.clamp(1.0, 10.0);
            slot.trap_radius_m = trap_radius_m.clamp(0.6, 4.0);
            slot.pop_power_mps = pop_power_mps.clamp(4.0, 32.0);
            slot.trapped = None;
            slot.spawn_order = ord;
            if slot.node.is_instance_valid() {
                slot.node.set_global_position(start_base);
                slot.node.set_scale(Vector3::ONE);
                slot.node.set_visible(true);
            }
        }
    }

    /// Scatter colorful Snap-Bricks across the ground ahead of the ferret.
    pub fn scatter_bricks(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        brick_count: usize,
        trigger_radius_m: f32,
        hop_power_mps: f32,
        map: &IslandMap,
    ) {
        let offsets =
            compute_brick_scatter_offsets([origin.x, origin.y, origin.z], [fwd.x, fwd.y, fwd.z]);
        let count = brick_count.clamp(1, ABILITY_BRICK_DROP_COUNT);
        for (k, &pos_arr) in offsets.iter().take(count).enumerate() {
            let idx = self
                .bricks
                .iter()
                .position(|b| !b.active)
                .unwrap_or_else(|| {
                    self.bricks
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, b)| b.spawn_order)
                        .map_or(0, |(i, _)| i)
                });
            let ground_y = compute_gizmo_ground_y(origin.y, map.height(pos_arr[0], pos_arr[2]));
            let pos = Vector3::new(pos_arr[0], ground_y + 0.04, pos_arr[2]);
            let ord = self.alloc_order();
            let slot = &mut self.bricks[idx];
            slot.active = true;
            slot.pos = pos;
            slot.remaining_secs = BRICK_LIFETIME_SECS;
            slot.arm_delay_secs = BRICK_ARM_DELAY_SECS;
            slot.trigger_radius_m = trigger_radius_m.clamp(0.4, 3.0);
            slot.hop_power_mps = hop_power_mps.clamp(6.0, 30.0);
            slot.spawn_order = ord;
            if slot.node.is_instance_valid() {
                let yaw = (k as f32) * 0.93 + pos.x * 0.4;
                let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
                slot.node.set_global_transform(Transform3D::new(basis, pos));
                slot.node.set_visible(true);
            }
        }
    }

    /// Place the Orange (`is_teal = false`) or Teal (`is_teal = true`) wormhole portal hoop.
    #[allow(clippy::too_many_arguments)]
    pub fn place_portal(
        &mut self,
        is_teal: bool,
        origin: Vector3,
        fwd: Vector3,
        cast_range_m: f32,
        portal_radius_m: f32,
        cooldown_secs: f32,
        map: &IslandMap,
        world_host: &Gd<Node3D>,
    ) -> Vector3 {
        let norm_fwd = if fwd.length_squared() > 1e-4 {
            fwd.normalized()
        } else {
            Vector3::FORWARD
        };
        let ray_from = origin + Vector3::new(0.0, 0.65, 0.0);
        let (pos, normal) = if let Some((hit_pos, hit_norm)) =
            self.raycast_world_hit(world_host, ray_from, norm_fwd, cast_range_m)
        {
            let flat_n = Vector3::new(hit_norm.x, 0.0, hit_norm.z);
            let portal_n = if flat_n.length_squared() > 0.04 {
                flat_n.normalized()
            } else {
                -norm_fwd
            };
            let ground_y = compute_gizmo_ground_y(origin.y, map.height(hit_pos.x, hit_pos.z));
            let lifted_y = hit_pos.y.max(ground_y + PORTAL_DEFAULT_HEIGHT_M);
            (
                Vector3::new(hit_pos.x, lifted_y, hit_pos.z) + portal_n * 0.35,
                portal_n,
            )
        } else {
            let place_dist = (cast_range_m * 0.40).clamp(4.0, 12.0);
            let raw = origin + norm_fwd * place_dist;
            let ground_y = compute_gizmo_ground_y(origin.y, map.height(raw.x, raw.z));
            (
                Vector3::new(raw.x, ground_y + PORTAL_DEFAULT_HEIGHT_M, raw.z),
                -norm_fwd,
            )
        };

        let slot = if is_teal {
            &mut self.portal_teal
        } else {
            &mut self.portal_orange
        };
        slot.active = true;
        slot.pos = pos;
        slot.normal = normal;
        slot.radius_m = portal_radius_m.clamp(0.8, 3.5);
        slot.cooldown_secs = cooldown_secs.clamp(0.3, 3.0);
        if slot.node.is_instance_valid() {
            let yaw = normal.x.atan2(normal.z);
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
            slot.node.set_global_transform(Transform3D::new(basis, pos));
            slot.node.set_visible(true);
        }
        pos
    }

    /// Hurl the cosmic Mjolnir Plush-Hammer forward to pin the first struck prop or NPC.
    pub fn hurl_mjolnir(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        launch_speed_mps: f32,
        hit_radius_m: f32,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        ferret: &mut FerretAgent,
    ) {
        self.unpin_mjolnir_target(props, npcs);
        let norm_fwd = if fwd.length_squared() > 1e-4 {
            fwd.normalized()
        } else {
            Vector3::FORWARD
        };
        let start = origin + norm_fwd * 0.85 + Vector3::new(0.0, 0.58, 0.0);
        let vel = norm_fwd * launch_speed_mps.clamp(12.0, 38.0) + Vector3::new(0.0, 1.4, 0.0);
        self.mjolnir_phase = MjolnirPhase::FlyingOut {
            pos: start,
            vel,
            age_secs: 0.0,
            hit_radius_m: hit_radius_m.clamp(0.5, 3.0),
        };
        ferret.ability_state.set_mjolnir_out(true);
        if self.mjolnir_node.is_instance_valid() {
            self.mjolnir_node.set_global_position(start);
            self.mjolnir_node.set_visible(true);
        }
    }

    /// Recall the cosmic Mjolnir Plush-Hammer, unpinning any target and bowling everything on return.
    pub fn recall_mjolnir(
        &mut self,
        recall_speed_mps: f32,
        sweep_radius_m: f32,
        recall_power_mps: f32,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        ferret: &mut FerretAgent,
    ) -> Option<Vector3> {
        let start_pos = match self.mjolnir_phase {
            MjolnirPhase::Inactive | MjolnirPhase::Recalling { .. } => {
                ferret.ability_state.set_mjolnir_out(false);
                return None;
            }
            MjolnirPhase::FlyingOut { pos, .. } | MjolnirPhase::Pinned { pos, .. } => pos,
        };
        self.unpin_mjolnir_target(props, npcs);
        self.mjolnir_phase = MjolnirPhase::Recalling {
            pos: start_pos,
            speed_mps: recall_speed_mps.clamp(14.0, 42.0),
            sweep_radius_m: sweep_radius_m.clamp(1.2, 5.0),
            power_mps: recall_power_mps.clamp(10.0, 36.0),
            pulse_accum_secs: MJOLNIR_RECALL_PULSE_SECS,
        };
        ferret.ability_state.set_mjolnir_out(false);
        Some(start_pos)
    }

    fn unpin_mjolnir_target(&mut self, props: &mut PropWorld, npcs: &mut NpcWorld) {
        if let MjolnirPhase::Pinned {
            target: Some(target),
            ..
        } = self.mjolnir_phase
        {
            match target {
                TrackedTarget::Prop(rid_id) => {
                    let _released = props.pin_prop_by_rid_id(rid_id, false);
                }
                TrackedTarget::Npc(npc_id) => {
                    let _released = npcs.pin_npc_by_id(npc_id, false);
                }
            }
        }
    }

    /// Acquire up to `max_targets` nearest props/NPCs in front cone for Psi-Crane levitation.
    #[allow(clippy::too_many_arguments)]
    pub fn start_psi_crane(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        max_targets: usize,
        slam_power_mps: f32,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> usize {
        self.psi_held_props.clear();
        self.psi_held_npcs.clear();
        self.psi_slam_power_mps = slam_power_mps.clamp(12.0, 38.0);
        let limit = max_targets.clamp(1, ABILITY_PSI_CRANE_MAX_TARGETS);
        props.collect_props_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            limit,
            &mut self.scratch_props,
        );
        npcs.collect_npcs_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            limit,
            &mut self.scratch_npcs,
        );

        // Interleave NPCs and props so both crowds and chaos props hoist into the telekinetic ring!
        let mut pi = 0_usize;
        let mut ni = 0_usize;
        while self.psi_held_props.len() + self.psi_held_npcs.len() < limit
            && (pi < self.scratch_props.len() || ni < self.scratch_npcs.len())
        {
            if ni < self.scratch_npcs.len() {
                self.psi_held_npcs.push(self.scratch_npcs[ni]);
                ni += 1;
            }
            if self.psi_held_props.len() + self.psi_held_npcs.len() >= limit {
                break;
            }
            if pi < self.scratch_props.len() {
                self.psi_held_props.push(self.scratch_props[pi]);
                pi += 1;
            }
        }
        self.psi_held_props.len() + self.psi_held_npcs.len()
    }

    /// Violently slam all currently levitated Psi-Crane props & NPCs downward and forward.
    #[allow(clippy::too_many_arguments)]
    pub fn slam_psi_crane(
        &mut self,
        fpos: Vector3,
        fwd: Vector3,
        override_power_mps: Option<f32>,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        nearest_landmark: LandmarkId,
    ) -> usize {
        hide_mesh(&mut self.psi_ring);
        hide_mesh(&mut self.psi_beam);
        let total = self.psi_held_props.len() + self.psi_held_npcs.len();
        if total == 0 {
            return 0;
        }
        let power = override_power_mps
            .unwrap_or(self.psi_slam_power_mps)
            .clamp(12.0, 38.0);
        let norm_fwd = if fwd.length_squared() > 1e-4 {
            fwd.normalized()
        } else {
            Vector3::FORWARD
        };
        let slam_vel = (norm_fwd * 0.58 + Vector3::new(0.0, -0.82, 0.0)).normalized() * power;

        let mut slammed_props = 0_usize;
        for rid_id in self.psi_held_props.drain(..) {
            if props.slam_prop_by_rid_id(rid_id, slam_vel, queue) {
                slammed_props += 1;
            }
        }
        let mut npc_hits = Vec::with_capacity(self.psi_held_npcs.len());
        for npc_id in self.psi_held_npcs.drain(..) {
            if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(npc_id, slam_vel, queue) {
                npc_hits.push(hit);
            }
        }

        let slam_center =
            fpos + norm_fwd * ABILITY_PSI_CRANE_HOLD_DIST_M + Vector3::new(0.0, 1.0, 0.0);
        ferret.spawn_burst(slam_center, 16, Color::from_rgb(0.84, 0.36, 1.0), 7.2, 0.16);
        audio.play(SfxKind::CannonBoom, 0.14, -2.0);
        camera.add_shake(0.44);
        let chaos_mult = ferret.gear.chaos_score_mult();
        let pts = scale_points(110 + (total as u32) * 35, chaos_mult);
        chaos.award_stunt("PSI CRATER SLAM!", pts, Some(nearest_landmark));
        award_npc_hits(&npc_hits, chaos_mult, chaos, activities, audio);
        if slammed_props > 0 {
            activities.on_prop_impact(slammed_props as u32);
        }
        total
    }

    /// Initialize a rolling Cotton-Candy Katamari ball ahead of the ferret.
    pub fn start_katamari(&mut self, max_stuck: usize, fling_power_mps: f32) {
        self.katamari_props.clear();
        self.katamari_npcs.clear();
        self.katamari_spin_rad = 0.0;
        self.katamari_max_stuck = max_stuck.clamp(1, ABILITY_KATAMARI_MAX_STUCK);
        self.katamari_fling_power_mps = fling_power_mps.clamp(10.0, 36.0);
    }

    /// Tag up to `max_targets` props/NPCs in front cone for Self-Checkout Scanner sky-ejection.
    #[allow(clippy::too_many_arguments)]
    pub fn start_checkout_scan(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        max_targets: usize,
        eject_y_mps: f32,
        eject_out_mps: f32,
        props: &PropWorld,
        npcs: &NpcWorld,
    ) -> usize {
        for slot in &mut self.checkout_targets {
            *slot = None;
        }
        for ring in &mut self.checkout_rings {
            hide_mesh(ring);
        }
        self.checkout_eject_y_mps = eject_y_mps;
        self.checkout_eject_out_mps = eject_out_mps;
        self.checkout_eject_timer_secs = CHECKOUT_STACCATO_INTERVAL_SECS;
        self.checkout_beep_step = 0;

        let limit = max_targets.clamp(1, ABILITY_CHECKOUT_MAX_TARGETS);
        props.collect_props_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            limit,
            &mut self.scratch_props,
        );
        npcs.collect_npcs_in_cone(
            origin,
            fwd,
            range_m,
            half_angle_cos,
            limit,
            &mut self.scratch_npcs,
        );

        let mut count = 0_usize;
        let mut pi = 0_usize;
        let mut ni = 0_usize;
        while count < limit && (pi < self.scratch_props.len() || ni < self.scratch_npcs.len()) {
            if ni < self.scratch_npcs.len() {
                self.checkout_targets[count] = Some(TrackedTarget::Npc(self.scratch_npcs[ni]));
                ni += 1;
                count += 1;
            }
            if count >= limit {
                break;
            }
            if pi < self.scratch_props.len() {
                self.checkout_targets[count] = Some(TrackedTarget::Prop(self.scratch_props[pi]));
                pi += 1;
                count += 1;
            }
        }
        count
    }

    /// Advance all Pack 2 world gizmos, colliders, portals, Mjolnir, Psi-Crane, Katamari,
    /// Checkout Scanner, and sustained overlays at 60 Hz with zero heap allocations.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        safe_dt: f32,
        world_dt: f32,
        tick: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        world_host: &Gd<Node3D>,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        self.vfx_time_secs += safe_dt;
        self.pulse_accum_secs += safe_dt;
        let pulse_ready = if self.pulse_accum_secs >= PACK2_PULSE_INTERVAL_SECS {
            self.pulse_accum_secs -= PACK2_PULSE_INTERVAL_SECS;
            true
        } else {
            false
        };
        let fpos = ferret.pos();
        let fwd = ferret.forward();
        let chaos_mult = ferret.gear.chaos_score_mult();

        // 1. Mime Walls lifetime + bonk chime detection.
        self.step_mime_walls(world_dt, props, ferret, audio, juice);

        // 2. Tectonic Pillars smooth erupt/hold/sink lifecycle.
        self.step_tectonic_pillars(world_dt, juice);

        // 3. ACME Vending Machine sky-drops + touchdown craters.
        self.step_vendings(
            world_dt,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            nearest_landmark,
            juice,
        );

        // 4. Iridescent Soap Bubbles floating + trapping + popping.
        self.step_bubbles(
            world_dt,
            pulse_ready,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            nearest_landmark,
            juice,
        );

        // 5. Snap-Brick *YOWCH!* ground traps.
        self.step_bricks(
            world_dt,
            ferret,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            nearest_landmark,
            juice,
        );

        // 6. Dual-Link Wormhole Portals (ferret + props + NPCs velocity-preserving warps).
        self.step_portals(
            safe_dt,
            ferret,
            props,
            npcs,
            chaos,
            audio,
            camera,
            map,
            nearest_landmark,
            juice,
        );

        // 7. Cosmic Mjolnir Plush-Hammer flight, pin, and thunder recall.
        self.step_mjolnir(
            safe_dt,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            map,
            world_host,
            nearest_landmark,
            juice,
        );

        // 8. Psi-Crane levitation & natural-expiry crater slam.
        self.step_psi_crane(
            pulse_ready,
            fpos,
            fwd,
            tick,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            nearest_landmark,
            juice,
        );

        // 9. Cotton-Candy Katamari roll-up & finale fling.
        self.step_katamari(
            safe_dt,
            pulse_ready,
            fpos,
            fwd,
            tick,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            nearest_landmark,
            juice,
        );

        // 10. Self-Checkout Scanner beam + staccato sky-ejection.
        self.step_checkout_scanner(
            safe_dt,
            pulse_ready,
            fpos,
            fwd,
            tick,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            nearest_landmark,
            juice,
        );

        // 11. Sustained Pack 2 fields & overlays: Ferretzilla stomps, Holo-Hamster Ball, Red-Dot,
        //     Mach-Blur slipstream, Roomba Paws bump/suction, and Cryo-Breath cone.
        self.step_sustained_overlays(
            safe_dt,
            pulse_ready,
            fpos,
            fwd,
            tick,
            chaos_mult,
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            map,
            world_host,
            nearest_landmark,
            juice,
        );
    }

    fn step_mime_walls(
        &mut self,
        world_dt: f32,
        props: &mut PropWorld,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        let half_w = ABILITY_MIME_WALL_WIDTH_M * 0.52;
        let half_h = ABILITY_MIME_WALL_HEIGHT_M * 0.55;
        for slot in &mut self.mime_walls {
            if slot.remaining_secs <= 0.0 {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            slot.bonk_cooldown_secs = (slot.bonk_cooldown_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                park_static_gizmo(&mut slot.body, &mut slot.shape_node);
                continue;
            }
            if slot.bonk_cooldown_secs > 0.0 || props.is_time_frozen() {
                continue;
            }
            let right = Vector3::new(-slot.normal.z, 0.0, slot.normal.x);
            for p in &mut props.props {
                if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                    continue;
                }
                let p_pos = p.body.get_global_position();
                let rel = p_pos - slot.pos;
                let dist_n = rel.dot(slot.normal);
                if dist_n.abs() > 0.85 || rel.y.abs() > half_h || rel.dot(right).abs() > half_w {
                    continue;
                }
                let vel = p.body.get_linear_velocity();
                if let Some(refl_arr) = compute_mime_wall_prop_rebound_vel(
                    [vel.x, vel.y, vel.z],
                    [slot.normal.x, slot.normal.y, slot.normal.z],
                    dist_n,
                ) {
                    let refl = arr_to_vec3(refl_arr);
                    if refl.is_finite() {
                        p.body.set_sleeping(false);
                        p.body.set_linear_velocity(refl);
                        ferret.spawn_burst(p_pos, 6, Color::from_rgb(0.84, 0.96, 1.0), 4.2, 0.11);
                        juice.emit_burst(
                            p_pos,
                            ParticleStyle::Spark,
                            12,
                            Color::from_rgb(0.74, 0.96, 1.0),
                            6.5,
                            0.13,
                            2.2,
                        );
                        juice.spawn_light_flash(
                            p_pos,
                            Color::from_rgb(0.68, 0.94, 1.0),
                            3.2,
                            6.5,
                            0.18,
                        );
                        audio.play(SfxKind::MimeGlassBonk, 0.05, -3.5);
                        slot.bonk_cooldown_secs = MIME_BONK_COOLDOWN_SECS;
                        break;
                    }
                }
            }
        }
    }

    fn step_tectonic_pillars(&mut self, world_dt: f32, juice: &mut WorldVfxJuice) {
        if world_dt <= 0.0 {
            return;
        }
        for slot in &mut self.tectonic_pillars {
            if slot.remaining_secs <= 0.0 {
                continue;
            }
            let just_erupted = slot.elapsed_secs == 0.0;
            slot.elapsed_secs += world_dt;
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                park_static_gizmo(&mut slot.body, &mut slot.shape_node);
                continue;
            }
            if just_erupted {
                let burst_pos = slot.base_pos + Vector3::new(0.0, 0.65, 0.0);
                juice.emit_burst(
                    burst_pos,
                    ParticleStyle::Smoke,
                    14,
                    Color::from_rgb(0.66, 0.60, 0.52),
                    5.6,
                    0.24,
                    1.0,
                );
                juice.emit_burst(
                    burst_pos + Vector3::new(0.0, 0.25, 0.0),
                    ParticleStyle::Spark,
                    18,
                    Color::from_rgb(0.45, 0.92, 1.0),
                    8.0,
                    0.14,
                    2.3,
                );
                juice.spawn_light_flash(
                    burst_pos + Vector3::new(0.0, 0.4, 0.0),
                    Color::from_rgb(0.45, 0.92, 1.0),
                    4.6,
                    10.5,
                    0.30,
                );
            }
            let frac = compute_tectonic_erupt_fraction(slot.elapsed_secs, slot.remaining_secs);
            let y_offset = (frac - 1.0) * (ABILITY_TECTONIC_HEIGHT_M * 0.88);
            if slot.body.is_instance_valid() {
                let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, slot.yaw, 0.0));
                slot.body.set_global_transform(Transform3D::new(
                    basis,
                    slot.base_pos + Vector3::new(0.0, y_offset, 0.0),
                ));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_vendings(
        &mut self,
        world_dt: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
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
        let chaos_mult = ferret.gear.chaos_score_mult();
        for slot in &mut self.vendings {
            match slot.phase {
                VendingPhase::Inactive => {}
                VendingPhase::Falling {
                    mut pos,
                    mut vel_y,
                    ground_y,
                    yaw,
                    impact_radius_m,
                    impact_power_mps,
                } => {
                    vel_y -= VENDING_DROP_GRAVITY_MPS2 * world_dt;
                    pos.y += vel_y * world_dt;
                    if slot.target_ring.is_instance_valid() {
                        let pulse = 1.6 + (self.vfx_time_secs * 16.0).sin().abs() * 0.9;
                        slot.target_ring.set_scale(Vector3::new(pulse, 0.25, pulse));
                    }
                    if pos.y <= ground_y {
                        pos.y = ground_y;
                        slot.phase = VendingPhase::Parked {
                            pos,
                            yaw,
                            remaining_secs: ABILITY_VENDING_LIFETIME_SECS,
                        };
                        hide_mesh(&mut slot.target_ring);
                        if slot.body.is_instance_valid() {
                            let basis =
                                Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
                            slot.body.set_global_transform(Transform3D::new(basis, pos));
                            slot.body.set_visible(true);
                        }
                        if slot.shape_node.is_instance_valid() {
                            slot.shape_node.set_disabled(false);
                        }

                        let impact = pos + Vector3::new(0.0, 0.45, 0.0);
                        let p_hits = props.apply_radial_impulse_with_freeze(
                            impact,
                            impact_radius_m,
                            impact_power_mps,
                            queue,
                        );
                        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                            impact,
                            impact_radius_m,
                            impact_power_mps * 0.92,
                            queue,
                        );
                        ferret.spawn_burst(
                            impact,
                            14,
                            Color::from_rgb(0.98, 0.28, 0.24),
                            7.2,
                            0.16,
                        );
                        ferret.spawn_burst(
                            impact + Vector3::new(0.0, 0.4, 0.0),
                            10,
                            Color::from_rgb(1.0, 0.86, 0.24),
                            6.2,
                            0.14,
                        );
                        juice.spawn_impact_shockwave(impact, VFX_COLOR_SLOT_RED, 8.5, 0.55, true);
                        juice.spawn_light_flash(
                            impact + Vector3::new(0.0, 0.6, 0.0),
                            Color::from_rgb(1.0, 0.36, 0.20),
                            6.0,
                            14.0,
                            0.36,
                        );
                        juice.emit_burst(
                            impact,
                            ParticleStyle::Spark,
                            30,
                            Color::from_rgb(1.0, 0.65, 0.20),
                            10.5,
                            0.16,
                            2.6,
                        );
                        juice.emit_burst(
                            impact + Vector3::new(0.0, 0.3, 0.0),
                            ParticleStyle::Smoke,
                            14,
                            Color::from_rgb(0.75, 0.72, 0.68),
                            5.2,
                            0.26,
                            1.0,
                        );
                        juice.trigger_hitstop(0.045);
                        juice.trigger_screen_flash(0.45, [1.0, 0.45, 0.2]);
                        audio.play(SfxKind::VendingCrash, 0.0, -1.0);
                        camera.add_shake(0.55);
                        camera.add_fov_punch(6.0);
                        let pts = scale_points(150 + (p_hits as u32) * 24, chaos_mult);
                        chaos.award_stunt("EXACT CHANGE SMASH!", pts, Some(nearest_landmark));
                        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                        if p_hits > 0 {
                            activities.on_prop_impact(p_hits as u32);
                        }
                    } else {
                        slot.phase = VendingPhase::Falling {
                            pos,
                            vel_y,
                            ground_y,
                            yaw,
                            impact_radius_m,
                            impact_power_mps,
                        };
                        if slot.body.is_instance_valid() {
                            let basis =
                                Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0));
                            slot.body.set_global_transform(Transform3D::new(basis, pos));
                        }
                    }
                }
                VendingPhase::Parked {
                    pos,
                    yaw,
                    mut remaining_secs,
                } => {
                    remaining_secs = (remaining_secs - world_dt).max(0.0);
                    if remaining_secs <= 0.0 {
                        slot.phase = VendingPhase::Inactive;
                        park_static_gizmo(&mut slot.body, &mut slot.shape_node);
                    } else {
                        slot.phase = VendingPhase::Parked {
                            pos,
                            yaw,
                            remaining_secs,
                        };
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_bubbles(
        &mut self,
        world_dt: f32,
        pulse_ready: bool,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        let drag = (-BUBBLE_HORIZ_DRAG_PER_S * world_dt).exp();
        let chaos_mult = ferret.gear.chaos_score_mult();
        for slot in &mut self.bubbles {
            if !slot.active {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            slot.vel.x *= drag;
            slot.vel.z *= drag;
            slot.vel.y = slot.vel.y
                + (ABILITY_BUBBLE_LIFT_SPEED_MPS - slot.vel.y) * (3.0 * world_dt).clamp(0.0, 1.0);
            slot.pos += slot.vel * world_dt;

            if slot.trapped.is_none() {
                if let Some(m) = npcs.find_nearest_biteable_npc(slot.pos, slot.trap_radius_m) {
                    slot.trapped = Some(TrackedTarget::Npc(m.id));
                } else if let Some((idx, _, _)) =
                    props.find_nearest_prop(slot.pos, slot.trap_radius_m)
                    && let Some(rid_id) = props.prop_rid_id(idx)
                {
                    slot.trapped = Some(TrackedTarget::Prop(rid_id));
                }
            }

            if let Some(target) = slot.trapped {
                let alive = match target {
                    TrackedTarget::Prop(rid_id) => {
                        props.hover_prop_by_rid_id(rid_id, slot.pos, BUBBLE_HOVER_PULL_GAIN)
                    }
                    TrackedTarget::Npc(npc_id) => {
                        npcs.hover_npc_by_id(npc_id, slot.pos, BUBBLE_HOVER_PULL_GAIN)
                    }
                };
                if !alive {
                    slot.trapped = None;
                }
            }

            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                let had_target = slot.trapped.take().is_some();
                hide_node(&mut slot.node);
                let p_hits = props.apply_radial_impulse_with_freeze(
                    slot.pos,
                    slot.trap_radius_m * 1.4,
                    slot.pop_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    slot.pos,
                    slot.trap_radius_m * 1.3,
                    slot.pop_power_mps * 0.85,
                    queue,
                );
                ferret.spawn_burst(slot.pos, 10, Color::from_rgb(0.45, 0.94, 1.0), 5.2, 0.14);
                ferret.spawn_burst(slot.pos, 6, Color::from_rgb(0.96, 0.62, 1.0), 4.4, 0.12);
                juice.emit_burst(
                    slot.pos,
                    ParticleStyle::FloatingGlow,
                    12,
                    Color::from_rgb(0.56, 0.96, 1.0),
                    5.8,
                    0.15,
                    2.1,
                );
                juice.emit_burst(
                    slot.pos,
                    ParticleStyle::Splash,
                    8,
                    Color::from_rgb(0.96, 0.68, 1.0),
                    5.4,
                    0.12,
                    1.8,
                );
                juice.spawn_light_flash(slot.pos, Color::from_rgb(0.62, 0.94, 1.0), 3.0, 6.5, 0.22);
                audio.play(SfxKind::BubblePop, 0.08, -3.0);
                if had_target || p_hits > 0 || !n_hits.is_empty() {
                    let pts = scale_points(70 + (p_hits as u32) * 18, chaos_mult);
                    chaos.award_stunt("BUBBLE POP!", pts, Some(nearest_landmark));
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                }
                continue;
            }

            if pulse_ready {
                juice.emit_burst(
                    slot.pos,
                    ParticleStyle::FloatingGlow,
                    1,
                    Color::from_rgb(0.68, 0.94, 1.0),
                    1.6,
                    0.10,
                    1.8,
                );
            }

            if slot.node.is_instance_valid() {
                let wobble = 1.0 + (self.vfx_time_secs * 7.5 + slot.wobble_seed).sin() * 0.08;
                let base_scale = if slot.trapped.is_some() {
                    slot.trap_radius_m * 1.55
                } else {
                    slot.trap_radius_m * 1.15
                };
                slot.node.set_global_position(slot.pos);
                slot.node.set_scale(Vector3::new(
                    base_scale * wobble,
                    base_scale / wobble,
                    base_scale * wobble,
                ));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_bricks(
        &mut self,
        world_dt: f32,
        ferret: &mut FerretAgent,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if world_dt <= 0.0 {
            return;
        }
        let chaos_mult = ferret.gear.chaos_score_mult();
        for slot in &mut self.bricks {
            if !slot.active {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - world_dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                slot.active = false;
                hide_node(&mut slot.node);
                continue;
            }
            if slot.arm_delay_secs > 0.0 {
                slot.arm_delay_secs = (slot.arm_delay_secs - world_dt).max(0.0);
                continue;
            }
            let hits = npcs.trip_npcs_on_bricks(
                slot.pos,
                slot.trigger_radius_m,
                slot.hop_power_mps,
                queue,
            );
            if !hits.is_empty() {
                slot.active = false;
                hide_node(&mut slot.node);
                ferret.spawn_burst(
                    slot.pos + Vector3::new(0.0, 0.25, 0.0),
                    8,
                    Color::from_rgb(1.0, 0.86, 0.16),
                    5.2,
                    0.13,
                );
                ferret.spawn_burst(
                    slot.pos + Vector3::new(0.0, 0.25, 0.0),
                    6,
                    Color::from_rgb(0.98, 0.24, 0.22),
                    4.6,
                    0.12,
                );
                juice.emit_burst(
                    slot.pos + Vector3::new(0.0, 0.3, 0.0),
                    ParticleStyle::Spark,
                    14,
                    Color::from_rgb(1.0, 0.84, 0.18),
                    7.2,
                    0.13,
                    2.2,
                );
                juice.spawn_light_flash(
                    slot.pos + Vector3::new(0.0, 0.4, 0.0),
                    Color::from_rgb(1.0, 0.45, 0.18),
                    3.2,
                    6.0,
                    0.20,
                );
                audio.play(SfxKind::BrickYowch, 0.06, -2.5);
                let pts = scale_points(115 * (hits.len() as u32), chaos_mult);
                chaos.award_stunt("MIDNIGHT BRICK YOWCH!", pts, Some(nearest_landmark));
                award_npc_hits(&hits, chaos_mult, chaos, activities, audio);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_portals(
        &mut self,
        safe_dt: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        chaos: &mut ChaosManager,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        self.ferret_portal_cooldown_secs = (self.ferret_portal_cooldown_secs - safe_dt).max(0.0);

        let pulse = 1.0 + (self.vfx_time_secs * 6.0).sin() * 0.05;
        if self.portal_orange.active && self.portal_orange.node.is_instance_valid() {
            self.portal_orange.node.set_scale(Vector3::splat(pulse));
        }
        if self.portal_teal.active && self.portal_teal.node.is_instance_valid() {
            self.portal_teal.node.set_scale(Vector3::splat(pulse));
        }
        if !self.portals_linked() {
            return;
        }

        let orange_pos = self.portal_orange.pos;
        let teal_pos = self.portal_teal.pos;
        let radius_m = self.portal_orange.radius_m.max(self.portal_teal.radius_m);
        let cooldown_secs = self
            .portal_orange
            .cooldown_secs
            .max(self.portal_teal.cooldown_secs);

        // 1. Player Ferret warp.
        if self.ferret_portal_cooldown_secs <= 0.0 && ferret.mounted_vehicle_idx.is_none() {
            let f_center = ferret.pos() + Vector3::new(0.0, 0.45, 0.0);
            let da_sq = (f_center - orange_pos).length_squared();
            let db_sq = (f_center - teal_pos).length_squared();
            let r_sq = radius_m * radius_m;
            let exit_opt = if da_sq <= r_sq && da_sq <= db_sq {
                Some((orange_pos, teal_pos, self.portal_teal.normal))
            } else if db_sq <= r_sq {
                Some((teal_pos, orange_pos, self.portal_orange.normal))
            } else {
                None
            };
            if let Some((entry_pos, exit_pos, exit_normal)) = exit_opt {
                let cur_vel = ferret.live_velocity();
                let (out_pos_arr, out_vel_arr) = compute_portal_exit_transform(
                    [exit_pos.x, exit_pos.y, exit_pos.z],
                    [exit_normal.x, exit_normal.y, exit_normal.z],
                    [cur_vel.x, cur_vel.y, cur_vel.z],
                );
                let floor_y = map.height(out_pos_arr[0], out_pos_arr[2]).max(0.0) + 0.22;
                let out_pos =
                    Vector3::new(out_pos_arr[0], out_pos_arr[1].max(floor_y), out_pos_arr[2]);
                let out_vel = Vector3::new(out_vel_arr[0], out_vel_arr[1], out_vel_arr[2]);
                if ferret.is_ragdolled() {
                    ferret.recover_from_ragdoll();
                }
                if ferret.body.is_instance_valid()
                    && ferret.body.is_inside_tree()
                    && out_pos.is_finite()
                    && out_vel.is_finite()
                {
                    ferret.body.set_global_position(out_pos);
                    ferret.velocity = out_vel;
                    ferret.body.set_velocity(out_vel);
                    if out_vel.x.hypot(out_vel.z) > 0.5 {
                        ferret.yaw = out_vel.x.atan2(out_vel.z);
                        ferret.body.set_rotation(Vector3::new(0.0, ferret.yaw, 0.0));
                    }
                }
                self.ferret_portal_cooldown_secs =
                    cooldown_secs.max(PORTAL_MIN_FERRET_COOLDOWN_SECS);
                ferret.spawn_burst(entry_pos, 10, Color::from_rgb(1.0, 0.56, 0.14), 5.2, 0.14);
                ferret.spawn_burst(exit_pos, 12, Color::from_rgb(0.18, 0.94, 0.98), 5.6, 0.15);
                juice.emit_burst(
                    entry_pos,
                    ParticleStyle::FloatingGlow,
                    14,
                    Color::from_rgb(1.0, 0.56, 0.14),
                    5.2,
                    0.15,
                    2.2,
                );
                juice.emit_burst(
                    exit_pos,
                    ParticleStyle::FloatingGlow,
                    22,
                    Color::from_rgb(0.18, 0.94, 0.98),
                    6.2,
                    0.16,
                    2.4,
                );
                juice.spawn_light_flash(
                    exit_pos,
                    Color::from_rgb(0.24, 0.92, 1.0),
                    4.8,
                    10.5,
                    0.28,
                );
                camera.add_fov_punch(5.5);
                audio.play(SfxKind::PortalWhoosh, 0.0, -2.0);
                let pts = scale_points(85, ferret.gear.chaos_score_mult());
                chaos.award_stunt("WORMHOLE WARP!", pts, Some(nearest_landmark));
            }
        }

        // 2. Props & NPCs warp conserving velocity!
        let p_warped =
            props.teleport_props_through_portal(orange_pos, teal_pos, radius_m, cooldown_secs);
        let n_warped =
            npcs.teleport_npcs_through_portal(orange_pos, teal_pos, radius_m, cooldown_secs);
        if p_warped + n_warped > 0 {
            ferret.spawn_burst(orange_pos, 8, Color::from_rgb(1.0, 0.56, 0.14), 4.6, 0.13);
            ferret.spawn_burst(teal_pos, 8, Color::from_rgb(0.18, 0.94, 0.98), 4.6, 0.13);
            juice.emit_burst(
                orange_pos,
                ParticleStyle::FloatingGlow,
                10,
                Color::from_rgb(1.0, 0.56, 0.14),
                4.8,
                0.14,
                2.0,
            );
            juice.emit_burst(
                teal_pos,
                ParticleStyle::FloatingGlow,
                10,
                Color::from_rgb(0.18, 0.94, 0.98),
                4.8,
                0.14,
                2.0,
            );
            juice.spawn_light_flash(teal_pos, Color::from_rgb(0.20, 0.92, 1.0), 3.4, 7.5, 0.20);
            audio.play(SfxKind::PortalWhoosh, 0.14, -3.5);
            let pts = scale_points(
                55 * ((p_warped + n_warped) as u32),
                ferret.gear.chaos_score_mult(),
            );
            chaos.award_stunt("PORTAL CHAOS!", pts, Some(nearest_landmark));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_mjolnir(
        &mut self,
        safe_dt: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        world_host: &Gd<Node3D>,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let chaos_mult = ferret.gear.chaos_score_mult();
        match self.mjolnir_phase {
            MjolnirPhase::Inactive => {}
            MjolnirPhase::FlyingOut {
                pos,
                mut vel,
                mut age_secs,
                hit_radius_m,
            } => {
                age_secs += safe_dt;
                vel.y -= MJOLNIR_FLIGHT_GRAVITY_MPS2 * safe_dt;
                let next_pos = pos + vel * safe_dt;

                // Sweep segment against NPCs, props, then world geometry / terrain.
                if let Some((npc_id, hit_pos)) =
                    npcs.find_npc_impact_along_segment(pos, next_pos, hit_radius_m)
                {
                    let _pinned = npcs.pin_npc_by_id(npc_id, true);
                    let pin_pos = hit_pos + Vector3::new(0.0, 0.48, 0.0);
                    self.mjolnir_phase = MjolnirPhase::Pinned {
                        pos: pin_pos,
                        target: Some(TrackedTarget::Npc(npc_id)),
                    };
                    self.place_mjolnir_planted(pin_pos);
                    ferret.spawn_burst(pin_pos, 14, Color::from_rgb(0.36, 0.90, 1.0), 6.2, 0.15);
                    juice.spawn_lightning_arc(pin_pos + Vector3::new(0.0, 4.5, 0.0), pin_pos, 0.24);
                    juice.emit_burst(
                        pin_pos,
                        ParticleStyle::Spark,
                        20,
                        Color::from_rgb(0.36, 0.92, 1.0),
                        8.2,
                        0.15,
                        2.6,
                    );
                    juice.spawn_light_flash(
                        pin_pos,
                        Color::from_rgb(0.36, 0.92, 1.0),
                        5.0,
                        11.0,
                        0.28,
                    );
                    audio.play(SfxKind::ThunderRecall, 0.08, -2.0);
                    camera.add_shake(0.38);
                    camera.add_fov_punch(4.5);
                    let pts = scale_points(145, chaos_mult);
                    chaos.award_stunt("UNWORTHY PIN!", pts, Some(nearest_landmark));
                    activities.on_ragdoll(1);
                } else if let Some((prop_idx, hit_pos)) =
                    props.find_prop_impact_along_segment(pos, next_pos, hit_radius_m)
                    && let Some(rid_id) = props.prop_rid_id(prop_idx)
                {
                    let _pinned = props.pin_prop_by_rid_id(rid_id, true);
                    let pin_pos = hit_pos + Vector3::new(0.0, 0.42, 0.0);
                    self.mjolnir_phase = MjolnirPhase::Pinned {
                        pos: pin_pos,
                        target: Some(TrackedTarget::Prop(rid_id)),
                    };
                    self.place_mjolnir_planted(pin_pos);
                    ferret.spawn_burst(pin_pos, 14, Color::from_rgb(0.36, 0.90, 1.0), 6.0, 0.15);
                    juice.spawn_lightning_arc(pin_pos + Vector3::new(0.0, 4.5, 0.0), pin_pos, 0.24);
                    juice.emit_burst(
                        pin_pos,
                        ParticleStyle::Spark,
                        20,
                        Color::from_rgb(0.36, 0.92, 1.0),
                        8.0,
                        0.15,
                        2.6,
                    );
                    juice.spawn_light_flash(
                        pin_pos,
                        Color::from_rgb(0.36, 0.92, 1.0),
                        4.8,
                        10.5,
                        0.26,
                    );
                    audio.play(SfxKind::ThunderRecall, 0.04, -2.0);
                    camera.add_shake(0.34);
                    camera.add_fov_punch(4.0);
                    let pts = scale_points(125, chaos_mult);
                    chaos.award_stunt("10,000 KG PIN!", pts, Some(nearest_landmark));
                    activities.on_prop_impact(1);
                } else {
                    let seg = next_pos - pos;
                    let seg_len = seg.length();
                    let world_hit = if seg_len > 1e-4 {
                        self.raycast_world_hit(world_host, pos, seg / seg_len, seg_len)
                            .map(|(hp, _)| hp)
                    } else {
                        None
                    };
                    let ground_y = map.height(next_pos.x, next_pos.z) + 0.28;
                    if world_hit.is_some()
                        || next_pos.y <= ground_y
                        || age_secs >= MJOLNIR_MAX_FLIGHT_SECS
                    {
                        let pin_pos = world_hit.unwrap_or(Vector3::new(
                            next_pos.x,
                            next_pos.y.max(ground_y),
                            next_pos.z,
                        ));
                        self.mjolnir_phase = MjolnirPhase::Pinned {
                            pos: pin_pos,
                            target: None,
                        };
                        self.place_mjolnir_planted(pin_pos);
                        let _p_hits =
                            props.apply_radial_impulse_with_freeze(pin_pos, 3.8, 12.0, queue);
                        ferret.spawn_burst(
                            pin_pos,
                            12,
                            Color::from_rgb(0.36, 0.90, 1.0),
                            5.4,
                            0.14,
                        );
                        juice.spawn_lightning_arc(
                            pin_pos + Vector3::new(0.0, 4.0, 0.0),
                            pin_pos,
                            0.22,
                        );
                        juice.emit_burst(
                            pin_pos,
                            ParticleStyle::Spark,
                            18,
                            Color::from_rgb(0.36, 0.92, 1.0),
                            7.4,
                            0.14,
                            2.5,
                        );
                        juice.spawn_light_flash(
                            pin_pos,
                            Color::from_rgb(0.36, 0.92, 1.0),
                            4.5,
                            10.0,
                            0.24,
                        );
                        audio.play(SfxKind::ThunderRecall, -0.05, -2.5);
                        camera.add_shake(0.28);
                    } else {
                        self.mjolnir_phase = MjolnirPhase::FlyingOut {
                            pos: next_pos,
                            vel,
                            age_secs,
                            hit_radius_m,
                        };
                        if self.mjolnir_node.is_instance_valid() {
                            let spin = Basis::from_euler(
                                EulerOrder::YXZ,
                                Vector3::new(self.vfx_time_secs * 18.0, vel.x.atan2(vel.z), 0.0),
                            );
                            self.mjolnir_node
                                .set_global_transform(Transform3D::new(spin, next_pos));
                        }
                    }
                }
                ferret.ability_state.set_mjolnir_out(true);
            }
            MjolnirPhase::Pinned { pos, target } => {
                let anchor = match target {
                    Some(TrackedTarget::Prop(rid_id)) => props
                        .prop_pos_by_rid_id(rid_id)
                        .map(|p| p + Vector3::new(0.0, 0.42, 0.0))
                        .unwrap_or(pos),
                    Some(TrackedTarget::Npc(npc_id)) => npcs
                        .npc_current_pos(npc_id)
                        .map(|p| p + Vector3::new(0.0, 0.48, 0.0))
                        .unwrap_or(pos),
                    None => pos,
                };
                self.place_mjolnir_planted(anchor);
                ferret.ability_state.set_mjolnir_out(true);
            }
            MjolnirPhase::Recalling {
                pos,
                speed_mps,
                sweep_radius_m,
                power_mps,
                mut pulse_accum_secs,
            } => {
                let target_hand = ferret.pos() + Vector3::new(0.0, 0.58, 0.0);
                let to_hand = target_hand - pos;
                let dist = to_hand.length();
                if dist <= MJOLNIR_CATCH_DIST_M || !dist.is_finite() {
                    self.mjolnir_phase = MjolnirPhase::Inactive;
                    hide_node(&mut self.mjolnir_node);
                    ferret.ability_state.set_mjolnir_out(false);
                    ferret.spawn_burst(
                        target_hand,
                        12,
                        Color::from_rgb(0.42, 0.92, 1.0),
                        5.6,
                        0.14,
                    );
                    juice.spawn_impact_shockwave(target_hand, VFX_COLOR_SLOT_CYAN, 7.0, 0.45, true);
                    juice.spawn_light_flash(
                        target_hand,
                        Color::from_rgb(0.40, 0.94, 1.0),
                        6.0,
                        13.0,
                        0.34,
                    );
                    juice.emit_burst(
                        target_hand,
                        ParticleStyle::Spark,
                        24,
                        Color::from_rgb(0.42, 0.95, 1.0),
                        9.0,
                        0.15,
                        2.8,
                    );
                    juice.trigger_hitstop(0.045);
                    juice.trigger_screen_flash(0.42, [0.4, 0.9, 1.0]);
                    audio.play(SfxKind::ThunderRecall, 0.18, -2.5);
                    camera.add_shake(0.22);
                    camera.add_fov_punch(6.5);
                    return;
                }
                let step_len = (speed_mps * safe_dt).min(dist);
                let dir = to_hand / dist;
                let next_pos = pos + dir * step_len;
                pulse_accum_secs += safe_dt;
                if pulse_accum_secs >= MJOLNIR_RECALL_PULSE_SECS {
                    pulse_accum_secs = 0.0;
                    let p_hits = props.apply_radial_impulse_with_freeze(
                        next_pos,
                        sweep_radius_m,
                        power_mps,
                        queue,
                    );
                    let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                        next_pos,
                        sweep_radius_m,
                        power_mps * 0.90,
                        queue,
                    );
                    if p_hits > 0 {
                        activities.on_prop_impact(p_hits as u32);
                    }
                    if !n_hits.is_empty() {
                        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                        camera.add_shake(0.20);
                    }
                    ferret.spawn_burst(next_pos, 4, Color::from_rgb(0.45, 0.92, 1.0), 4.8, 0.12);
                    juice.spawn_lightning_arc(next_pos, target_hand, 0.24);
                    juice.emit_burst(
                        next_pos,
                        ParticleStyle::Spark,
                        20,
                        Color::from_rgb(0.36, 0.94, 1.0),
                        8.0,
                        0.14,
                        2.6,
                    );
                    juice.spawn_light_flash(
                        next_pos,
                        Color::from_rgb(0.36, 0.94, 1.0),
                        4.4,
                        9.5,
                        0.20,
                    );
                }
                self.mjolnir_phase = MjolnirPhase::Recalling {
                    pos: next_pos,
                    speed_mps,
                    sweep_radius_m,
                    power_mps,
                    pulse_accum_secs,
                };
                if self.mjolnir_node.is_instance_valid() {
                    let spin = Basis::from_euler(
                        EulerOrder::YXZ,
                        Vector3::new(self.vfx_time_secs * 24.0, dir.x.atan2(dir.z), 0.0),
                    );
                    self.mjolnir_node
                        .set_global_transform(Transform3D::new(spin, next_pos));
                }
                ferret.ability_state.set_mjolnir_out(false);
            }
        }
    }

    fn place_mjolnir_planted(&mut self, pos: Vector3) {
        if self.mjolnir_node.is_instance_valid() {
            let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.12, 0.4, -0.08));
            self.mjolnir_node
                .set_global_transform(Transform3D::new(basis, pos));
            self.mjolnir_node.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_psi_crane(
        &mut self,
        pulse_ready: bool,
        fpos: Vector3,
        fwd: Vector3,
        tick: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if tick.psi_crane_just_slammed {
            let slammed = self.slam_psi_crane(
                fpos,
                fwd,
                None,
                ferret,
                props,
                npcs,
                queue,
                chaos,
                activities,
                audio,
                camera,
                nearest_landmark,
            );
            if slammed > 0 {
                let norm_fwd = if fwd.length_squared() > 1e-4 {
                    fwd.normalized()
                } else {
                    Vector3::FORWARD
                };
                let slam_center =
                    fpos + norm_fwd * ABILITY_PSI_CRANE_HOLD_DIST_M + Vector3::new(0.0, 1.0, 0.0);
                juice.spawn_impact_shockwave(slam_center, VFX_COLOR_SLOT_PURPLE, 8.0, 0.50, true);
                juice.spawn_light_flash(
                    slam_center,
                    Color::from_rgb(0.88, 0.30, 1.0),
                    5.2,
                    12.0,
                    0.32,
                );
                juice.emit_burst(
                    slam_center,
                    ParticleStyle::Spark,
                    22,
                    Color::from_rgb(0.92, 0.36, 1.0),
                    9.0,
                    0.15,
                    2.5,
                );
                juice.trigger_hitstop(0.04);
                camera.add_fov_punch(5.5);
            }
            return;
        }
        if !tick.psi_crane_active {
            if !self.psi_held_props.is_empty() || !self.psi_held_npcs.is_empty() {
                self.psi_held_props.clear();
                self.psi_held_npcs.clear();
            }
            hide_mesh(&mut self.psi_ring);
            hide_mesh(&mut self.psi_beam);
            return;
        }

        let total = self.psi_held_props.len() + self.psi_held_npcs.len();
        let origin_arr = [fpos.x, fpos.y, fpos.z];
        let fwd_arr = [fwd.x, fwd.y, fwd.z];
        let t = self.vfx_time_secs;

        let mut slot_idx = 0_usize;
        let mut i = 0_usize;
        while i < self.psi_held_props.len() {
            let rid_id = self.psi_held_props[i];
            let target =
                compute_psi_crane_hold_slot(origin_arr, fwd_arr, slot_idx, total.max(1), t);
            slot_idx += 1;
            if props.hover_prop_by_rid_id(rid_id, arr_to_vec3(target), ABILITY_PSI_CRANE_PULL_GAIN)
            {
                i += 1;
            } else {
                self.psi_held_props.swap_remove(i);
            }
        }
        let mut j = 0_usize;
        while j < self.psi_held_npcs.len() {
            let npc_id = self.psi_held_npcs[j];
            let target =
                compute_psi_crane_hold_slot(origin_arr, fwd_arr, slot_idx, total.max(1), t);
            slot_idx += 1;
            if npcs.hover_npc_by_id(npc_id, arr_to_vec3(target), ABILITY_PSI_CRANE_PULL_GAIN) {
                j += 1;
            } else {
                self.psi_held_npcs.swap_remove(j);
            }
        }

        let norm_fwd = if fwd.length_squared() > 1e-4 {
            fwd.normalized()
        } else {
            Vector3::FORWARD
        };
        let cluster_center = fpos
            + norm_fwd * ABILITY_PSI_CRANE_HOLD_DIST_M
            + Vector3::new(0.0, ABILITY_PSI_CRANE_HOLD_HEIGHT_M, 0.0);
        if self.psi_ring.is_instance_valid() {
            let spin = t * 4.6;
            let ring_s = 3.2 + (t * 8.0).sin() * 0.25;
            self.psi_ring.set_global_position(cluster_center);
            self.psi_ring
                .set_rotation(Vector3::new(0.18 * spin.cos(), spin, 0.18 * spin.sin()));
            self.psi_ring.set_scale(Vector3::new(ring_s, 0.32, ring_s));
            self.psi_ring.set_visible(true);
        }
        update_beam_mesh(
            &mut self.psi_beam,
            fpos + Vector3::new(0.0, 0.52, 0.0),
            cluster_center,
            0.14,
        );
        if pulse_ready {
            juice.emit_burst(
                cluster_center,
                ParticleStyle::FloatingGlow,
                4,
                Color::from_rgb(0.94, 0.28, 0.92),
                3.4,
                0.14,
                2.2,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_katamari(
        &mut self,
        safe_dt: f32,
        pulse_ready: bool,
        fpos: Vector3,
        fwd: Vector3,
        tick: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let norm_fwd = if fwd.length_squared() > 1e-4 {
            fwd.normalized()
        } else {
            Vector3::FORWARD
        };
        if tick.katamari_just_ended_fling {
            hide_mesh(&mut self.katamari_ball);
            hide_mesh(&mut self.katamari_ring);
            let total = self.katamari_props.len() + self.katamari_npcs.len();
            let fling_vel = (norm_fwd + Vector3::new(0.0, 0.36, 0.0)).normalized()
                * self.katamari_fling_power_mps;
            let mut flung_props = 0_usize;
            for rid_id in self.katamari_props.drain(..) {
                if props.slam_prop_by_rid_id(rid_id, fling_vel, queue) {
                    flung_props += 1;
                }
            }
            let mut npc_hits = Vec::with_capacity(self.katamari_npcs.len());
            for npc_id in self.katamari_npcs.drain(..) {
                if let Some(hit) = npcs.queue_or_ragdoll_npc_by_id(npc_id, fling_vel, queue) {
                    npc_hits.push(hit);
                }
            }
            let center =
                fpos + norm_fwd * ABILITY_KATAMARI_LEAD_DIST_M + Vector3::new(0.0, 1.0, 0.0);
            ferret.spawn_burst(center, 16, Color::from_rgb(1.0, 0.56, 0.86), 7.2, 0.16);
            ferret.spawn_burst(center, 10, Color::from_rgb(0.45, 0.90, 1.0), 6.2, 0.14);
            juice.spawn_impact_shockwave(center, VFX_COLOR_SLOT_PURPLE, 8.5, 0.52, true);
            juice.emit_confetti(center, 28, 8.5);
            juice.emit_burst(
                center,
                ParticleStyle::FloatingGlow,
                16,
                Color::from_rgb(1.0, 0.44, 0.82),
                7.2,
                0.16,
                2.3,
            );
            juice.spawn_light_flash(center, Color::from_rgb(1.0, 0.40, 0.80), 5.2, 12.0, 0.34);
            audio.play(SfxKind::BubblePop, -0.10, -2.0);
            audio.play(SfxKind::CannonBoom, 0.22, -3.5);
            camera.add_shake(0.42);
            camera.add_fov_punch(5.5);
            let chaos_mult = ferret.gear.chaos_score_mult();
            let pts = scale_points(115 + (total as u32) * 32, chaos_mult);
            chaos.award_stunt("KATAMARI FLING!", pts, Some(nearest_landmark));
            award_npc_hits(&npc_hits, chaos_mult, chaos, activities, audio);
            if flung_props > 0 {
                activities.on_prop_impact(flung_props as u32);
            }
            return;
        }
        if !tick.katamari_active {
            if !self.katamari_props.is_empty() || !self.katamari_npcs.is_empty() {
                self.katamari_props.clear();
                self.katamari_npcs.clear();
            }
            hide_mesh(&mut self.katamari_ball);
            hide_mesh(&mut self.katamari_ring);
            return;
        }

        let stuck_total = self.katamari_props.len() + self.katamari_npcs.len();
        let radius = compute_katamari_radius(stuck_total);
        let ball_center =
            fpos + norm_fwd * ABILITY_KATAMARI_LEAD_DIST_M + Vector3::new(0.0, radius, 0.0);
        let speed = ferret.live_velocity().length();
        self.katamari_spin_rad += (3.5 + speed * 0.65) * safe_dt;

        // Glue new props/NPCs touched by the rolling sticky ball.
        if stuck_total < self.katamari_max_stuck {
            let pickup_r = radius + KATAMARI_PICKUP_MARGIN_M;
            if let Some((idx, _, _)) = props.find_nearest_prop(ball_center, pickup_r)
                && let Some(rid_id) = props.prop_rid_id(idx)
                && !self.katamari_props.contains(&rid_id)
            {
                self.katamari_props.push(rid_id);
                juice.emit_burst(
                    ball_center,
                    ParticleStyle::Spark,
                    8,
                    Color::from_rgb(1.0, 0.62, 0.88),
                    5.5,
                    0.12,
                    2.0,
                );
                audio.play(SfxKind::BubblePop, 0.22, -5.5);
            } else if let Some(m) = npcs.find_nearest_biteable_npc(ball_center, pickup_r)
                && !self.katamari_npcs.contains(&m.id)
            {
                self.katamari_npcs.push(m.id);
                juice.emit_burst(
                    ball_center,
                    ParticleStyle::Spark,
                    8,
                    Color::from_rgb(1.0, 0.62, 0.88),
                    5.5,
                    0.12,
                    2.0,
                );
                audio.play(SfxKind::BubblePop, 0.16, -5.0);
            }
        }
        if pulse_ready {
            juice.emit_burst(
                ball_center,
                ParticleStyle::FloatingGlow,
                5,
                Color::from_rgb(1.0, 0.42, 0.78),
                3.6,
                0.14,
                2.0,
            );
        }

        let mut slot_idx = 0_usize;
        let mut i = 0_usize;
        while i < self.katamari_props.len() {
            let rid_id = self.katamari_props[i];
            let off = compute_katamari_orbit_offset(radius, slot_idx, self.katamari_spin_rad);
            slot_idx += 1;
            let target = ball_center + arr_to_vec3(off);
            if props.hover_prop_by_rid_id(rid_id, target, KATAMARI_HOVER_PULL_GAIN) {
                i += 1;
            } else {
                self.katamari_props.swap_remove(i);
            }
        }
        let mut j = 0_usize;
        while j < self.katamari_npcs.len() {
            let npc_id = self.katamari_npcs[j];
            let off = compute_katamari_orbit_offset(radius, slot_idx, self.katamari_spin_rad);
            slot_idx += 1;
            let target = ball_center + arr_to_vec3(off);
            if npcs.hover_npc_by_id(npc_id, target, KATAMARI_HOVER_PULL_GAIN) {
                j += 1;
            } else {
                self.katamari_npcs.swap_remove(j);
            }
        }

        if self.katamari_ball.is_instance_valid() {
            let diam = radius * 2.0;
            let yaw = norm_fwd.x.atan2(norm_fwd.z);
            let basis = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(self.katamari_spin_rad, yaw, 0.0),
            )
            .scaled(Vector3::splat(diam));
            self.katamari_ball
                .set_global_transform(Transform3D::new(basis, ball_center));
            self.katamari_ball.set_visible(true);
        }
        if self.katamari_ring.is_instance_valid() {
            let ring_s = radius * 2.35;
            self.katamari_ring.set_global_position(ball_center);
            self.katamari_ring.set_rotation(Vector3::new(
                self.katamari_spin_rad * 0.7,
                -self.katamari_spin_rad * 1.1,
                0.35,
            ));
            self.katamari_ring
                .set_scale(Vector3::new(ring_s, 0.30, ring_s));
            self.katamari_ring.set_visible(true);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_checkout_scanner(
        &mut self,
        safe_dt: f32,
        pulse_ready: bool,
        fpos: Vector3,
        fwd: Vector3,
        tick: &AbilityTickOutcome,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let has_tagged = self.checkout_targets.iter().any(|t| t.is_some());
        if !tick.checkout_scan_active && !has_tagged {
            hide_mesh(&mut self.checkout_beam);
            for ring in &mut self.checkout_rings {
                hide_mesh(ring);
            }
            return;
        }

        let norm_fwd = if fwd.length_squared() > 1e-4 {
            fwd.normalized()
        } else {
            Vector3::FORWARD
        };
        let beam_start = fpos + Vector3::new(0.0, 0.52, 0.0) + norm_fwd * 0.45;
        let beam_end = beam_start + norm_fwd * 12.0;
        if tick.checkout_scan_active {
            update_beam_mesh(&mut self.checkout_beam, beam_start, beam_end, 0.10);
            if pulse_ready {
                juice.emit_directional(
                    beam_start,
                    norm_fwd,
                    0.14,
                    ParticleStyle::Spark,
                    4,
                    Color::from_rgb(1.0, 0.16, 0.18),
                    14.0,
                    0.11,
                    2.4,
                );
            }
        } else {
            hide_mesh(&mut self.checkout_beam);
        }

        // Update flashing red checkout rings beneath every still-tagged target.
        let pulse = 1.15 + (self.vfx_time_secs * 22.0).sin().abs() * 0.45;
        for i in 0..ABILITY_CHECKOUT_MAX_TARGETS {
            let pos_opt = match self.checkout_targets[i] {
                Some(TrackedTarget::Prop(rid_id)) => props.prop_pos_by_rid_id(rid_id),
                Some(TrackedTarget::Npc(npc_id)) => npcs.npc_current_pos(npc_id),
                None => None,
            };
            if let Some(tpos) = pos_opt {
                if self.checkout_rings[i].is_instance_valid() {
                    self.checkout_rings[i].set_global_position(tpos + Vector3::new(0.0, 0.14, 0.0));
                    self.checkout_rings[i].set_scale(Vector3::new(pulse, 0.22, pulse));
                    self.checkout_rings[i].set_visible(true);
                }
            } else {
                self.checkout_targets[i] = None;
                hide_mesh(&mut self.checkout_rings[i]);
            }
        }

        if !has_tagged {
            return;
        }
        self.checkout_eject_timer_secs = (self.checkout_eject_timer_secs - safe_dt).max(0.0);
        if self.checkout_eject_timer_secs > 0.0 {
            return;
        }
        self.checkout_eject_timer_secs = CHECKOUT_STACCATO_INTERVAL_SECS;

        let Some(slot_idx) = self.checkout_targets.iter().position(|t| t.is_some()) else {
            return;
        };
        let Some(target) = self.checkout_targets[slot_idx].take() else {
            return;
        };
        hide_mesh(&mut self.checkout_rings[slot_idx]);

        let chaos_mult = ferret.gear.chaos_score_mult();
        let origin_arr = [fpos.x, fpos.y, fpos.z];
        let pitch = (self.checkout_beep_step as f32) * 0.10;
        self.checkout_beep_step = self.checkout_beep_step.saturating_add(1);
        match target {
            TrackedTarget::Prop(rid_id) => {
                if let Some(tpos) = props.prop_pos_by_rid_id(rid_id) {
                    let ej = compute_checkout_eject_vel(
                        origin_arr,
                        [tpos.x, tpos.y, tpos.z],
                        self.checkout_eject_y_mps,
                        self.checkout_eject_out_mps,
                    );
                    if props.slam_prop_by_rid_id(rid_id, arr_to_vec3(ej), queue) {
                        ferret.spawn_burst(tpos, 10, Color::from_rgb(1.0, 0.24, 0.22), 5.6, 0.14);
                        juice.emit_burst(
                            tpos + Vector3::new(0.0, 0.4, 0.0),
                            ParticleStyle::Spark,
                            16,
                            Color::from_rgb(1.0, 0.20, 0.18),
                            7.6,
                            0.14,
                            2.5,
                        );
                        juice.spawn_light_flash(
                            tpos + Vector3::new(0.0, 0.5, 0.0),
                            Color::from_rgb(1.0, 0.18, 0.18),
                            4.2,
                            8.5,
                            0.22,
                        );
                        camera.add_fov_punch(2.5);
                        audio.play(SfxKind::ScannerBeep, pitch, -2.0);
                        let pts = scale_points(95, chaos_mult);
                        chaos.award_stunt("UNEXPECTED ITEM!", pts, Some(nearest_landmark));
                        activities.on_prop_impact(1);
                    }
                }
            }
            TrackedTarget::Npc(npc_id) => {
                if let Some(tpos) = npcs.npc_current_pos(npc_id) {
                    let ej = compute_checkout_eject_vel(
                        origin_arr,
                        [tpos.x, tpos.y, tpos.z],
                        self.checkout_eject_y_mps,
                        self.checkout_eject_out_mps,
                    );
                    if let Some(hit) =
                        npcs.queue_or_ragdoll_npc_by_id(npc_id, arr_to_vec3(ej), queue)
                    {
                        ferret.spawn_burst(
                            tpos + Vector3::new(0.0, 0.6, 0.0),
                            10,
                            Color::from_rgb(1.0, 0.24, 0.22),
                            5.8,
                            0.14,
                        );
                        juice.emit_burst(
                            tpos + Vector3::new(0.0, 0.6, 0.0),
                            ParticleStyle::Spark,
                            16,
                            Color::from_rgb(1.0, 0.20, 0.18),
                            7.8,
                            0.14,
                            2.5,
                        );
                        juice.spawn_light_flash(
                            tpos + Vector3::new(0.0, 0.7, 0.0),
                            Color::from_rgb(1.0, 0.18, 0.18),
                            4.2,
                            8.5,
                            0.22,
                        );
                        camera.add_fov_punch(2.5);
                        audio.play(SfxKind::ScannerBeep, pitch, -2.0);
                        let pts = scale_points(115, chaos_mult);
                        chaos.award_stunt("PRICE CHECK YEET!", pts, Some(nearest_landmark));
                        award_npc_hits(&[hit], chaos_mult, chaos, activities, audio);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_sustained_overlays(
        &mut self,
        safe_dt: f32,
        pulse_ready: bool,
        fpos: Vector3,
        fwd: Vector3,
        tick: &AbilityTickOutcome,
        chaos_mult: f32,
        ferret: &mut FerretAgent,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        world_host: &Gd<Node3D>,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        // A. Ferretzilla giant footstep shockwaves & stomp ring VFX.
        if tick.ferretzilla_active {
            let speed_xz = ferret.live_velocity().x.hypot(ferret.live_velocity().z);
            if ferret.is_on_floor() && speed_xz > 1.8 {
                self.ferretzilla_stomp_accum_secs += safe_dt;
                if self.ferretzilla_stomp_accum_secs >= FERRETZILLA_STOMP_INTERVAL_SECS {
                    self.ferretzilla_stomp_accum_secs = 0.0;
                    let stomp_pos = fpos + Vector3::new(0.0, 0.25, 0.0);
                    let p_hits = props.apply_radial_impulse_with_freeze(
                        stomp_pos,
                        ABILITY_FERRETZILLA_STOMP_RADIUS_M,
                        ABILITY_FERRETZILLA_STOMP_POWER_MPS,
                        queue,
                    );
                    let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                        stomp_pos,
                        ABILITY_FERRETZILLA_STOMP_RADIUS_M,
                        ABILITY_FERRETZILLA_STOMP_POWER_MPS * 0.88,
                        queue,
                    );
                    self.stomp_ring_center = stomp_pos;
                    self.stomp_ring_timer_secs = FERRETZILLA_STOMP_RING_SECS;
                    if self.stomp_ring.is_instance_valid() {
                        self.stomp_ring.set_global_position(stomp_pos);
                        self.stomp_ring.set_visible(true);
                    }
                    ferret.spawn_burst(stomp_pos, 8, Color::from_rgb(0.45, 0.96, 0.34), 5.0, 0.15);
                    juice.spawn_impact_shockwave(
                        stomp_pos,
                        VFX_COLOR_SLOT_LIME,
                        ABILITY_FERRETZILLA_STOMP_RADIUS_M,
                        0.46,
                        true,
                    );
                    juice.emit_burst(
                        stomp_pos,
                        ParticleStyle::Smoke,
                        12,
                        Color::from_rgb(0.45, 0.94, 0.32),
                        5.4,
                        0.24,
                        1.3,
                    );
                    juice.spawn_light_flash(
                        stomp_pos + Vector3::new(0.0, 0.5, 0.0),
                        Color::from_rgb(0.42, 0.98, 0.30),
                        4.6,
                        11.0,
                        0.28,
                    );
                    audio.play(SfxKind::CannonBoom, -0.25, -5.0);
                    camera.add_shake(0.24);
                    camera.add_fov_punch(3.5);
                    if p_hits > 0 {
                        let pts = scale_points(55 * p_hits as u32, chaos_mult);
                        chaos.award_stunt("KAIJU STOMP", pts, Some(nearest_landmark));
                        activities.on_prop_impact(p_hits as u32);
                    }
                    if !n_hits.is_empty() {
                        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                    }
                }
            }
        } else {
            self.ferretzilla_stomp_accum_secs = 0.0;
        }
        if self.stomp_ring_timer_secs > 0.0 {
            self.stomp_ring_timer_secs = (self.stomp_ring_timer_secs - safe_dt).max(0.0);
            if self.stomp_ring_timer_secs <= 0.0 {
                hide_mesh(&mut self.stomp_ring);
            } else if self.stomp_ring.is_instance_valid() {
                let frac = 1.0
                    - (self.stomp_ring_timer_secs / FERRETZILLA_STOMP_RING_SECS).clamp(0.0, 1.0);
                let diam = (1.0 + ABILITY_FERRETZILLA_STOMP_RADIUS_M * 1.8 * frac).max(1.0);
                self.stomp_ring.set_global_position(self.stomp_ring_center);
                self.stomp_ring.set_scale(Vector3::new(
                    diam,
                    (0.42 * (1.0 - frac * 0.65)).max(0.1),
                    diam,
                ));
            }
        }

        // B. Holo-Hamster Pack glowing energy dome around ferret + pinball crowd knockback.
        if tick.hamster_ball_active {
            let center = fpos + Vector3::new(0.0, 0.65, 0.0);
            let diam = ABILITY_HAMSTER_BALL_RADIUS_M * 2.0;
            if self.hamster_dome.is_instance_valid() {
                self.hamster_dome.set_global_position(center);
                self.hamster_dome.set_scale(Vector3::splat(diam));
                self.hamster_dome.set_visible(true);
            }
            if self.hamster_ring.is_instance_valid() {
                let spin = self.vfx_time_secs * 9.0;
                self.hamster_ring.set_global_position(center);
                self.hamster_ring
                    .set_rotation(Vector3::new(spin * 0.7, spin, spin * 0.4));
                self.hamster_ring
                    .set_scale(Vector3::new(diam * 1.08, 0.24, diam * 1.08));
                self.hamster_ring.set_visible(true);
            }
            if pulse_ready {
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center,
                    ABILITY_HAMSTER_KNOCKBACK_RADIUS_M,
                    ABILITY_HAMSTER_KNOCKBACK_POWER_MPS * 0.78,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    ABILITY_HAMSTER_KNOCKBACK_RADIUS_M,
                    ABILITY_HAMSTER_KNOCKBACK_POWER_MPS * 0.82,
                    queue,
                );
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                if !n_hits.is_empty() {
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                    juice.emit_burst(
                        center,
                        ParticleStyle::Spark,
                        12,
                        Color::from_rgb(0.28, 0.95, 1.0),
                        7.2,
                        0.13,
                        2.2,
                    );
                    juice.spawn_light_flash(
                        center,
                        Color::from_rgb(0.26, 0.94, 1.0),
                        3.5,
                        8.0,
                        0.20,
                    );
                    audio.play(SfxKind::BoingSpring, 0.16, -4.5);
                    camera.add_shake(0.18);
                } else if p_hits > 0 {
                    juice.emit_burst(
                        center,
                        ParticleStyle::Spark,
                        8,
                        Color::from_rgb(0.28, 0.95, 1.0),
                        6.2,
                        0.12,
                        2.1,
                    );
                }
            }
        } else {
            hide_mesh(&mut self.hamster_dome);
            hide_mesh(&mut self.hamster_ring);
        }

        // C. Red-Dot Cat-Eye live laser dot projection + continuous crowd obsession refresh.
        if tick.red_dot_active {
            let norm_fwd = if fwd.length_squared() > 1e-4 {
                fwd.normalized()
            } else {
                Vector3::FORWARD
            };
            let ray_from = fpos + Vector3::new(0.0, 0.56, 0.0);
            let dot_pos = if let Some((hp, _)) =
                self.raycast_world_hit(world_host, ray_from, norm_fwd, ABILITY_RED_DOT_CAST_DIST_M)
            {
                hp + Vector3::new(0.0, 0.08, 0.0)
            } else {
                let raw = fpos + norm_fwd * ABILITY_RED_DOT_CAST_DIST_M;
                let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
                Vector3::new(raw.x, gy + 0.10, raw.z)
            };
            ferret
                .ability_state
                .set_red_dot_pos([dot_pos.x, dot_pos.y, dot_pos.z]);
            if self.red_dot_orb.is_instance_valid() {
                let s = 0.36 + (self.vfx_time_secs * 24.0).sin().abs() * 0.12;
                self.red_dot_orb.set_global_position(dot_pos);
                self.red_dot_orb.set_scale(Vector3::splat(s));
                self.red_dot_orb.set_visible(true);
            }
            update_beam_mesh(&mut self.red_dot_beam, ray_from, dot_pos, 0.055);
            if pulse_ready {
                let _chasing =
                    npcs.trigger_red_dot_chase(dot_pos, ABILITY_RED_DOT_ATTRACT_RADIUS_M, 1.5);
                juice.emit_burst(
                    dot_pos,
                    ParticleStyle::Spark,
                    4,
                    Color::from_rgb(1.0, 0.14, 0.14),
                    3.8,
                    0.10,
                    2.6,
                );
            }
        } else {
            hide_mesh(&mut self.red_dot_orb);
            hide_mesh(&mut self.red_dot_beam);
        }

        // D. Mach-Blur supersonic slipstream wake pull.
        if tick.mach_blur_active {
            let wake_center = fpos - fwd * 1.4 + Vector3::new(0.0, 0.45, 0.0);
            let p_pulled = props.step_slipstream_pull(
                wake_center,
                fwd,
                ABILITY_MACH_WAKE_RADIUS_M,
                ABILITY_MACH_WAKE_PULL_MPS,
                safe_dt,
            );
            let _n_pulled = npcs.apply_magnet_pull(
                wake_center,
                ABILITY_MACH_WAKE_RADIUS_M * 0.85,
                ABILITY_MACH_WAKE_PULL_MPS * 0.72,
                0.0,
                safe_dt,
            );
            if pulse_ready {
                if p_pulled > 0 {
                    activities.on_prop_impact(p_pulled as u32);
                }
                ferret.spawn_burst(
                    fpos + Vector3::new(0.0, 0.35, 0.0),
                    4,
                    Color::from_rgb(0.32, 0.94, 1.0),
                    6.4,
                    0.12,
                );
                juice.spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.24);
                juice.emit_directional(
                    fpos + Vector3::new(0.0, 0.4, 0.0),
                    -fwd,
                    0.28,
                    ParticleStyle::Spark,
                    8,
                    Color::from_rgb(0.32, 0.96, 1.0),
                    10.0,
                    0.12,
                    2.3,
                );
            }
        }

        // E. Roomba Paws omnidirectional floor suction + bump punt.
        if tick.roomba_active {
            let center = fpos + Vector3::new(0.0, 0.35, 0.0);
            let _pulled = props.step_slipstream_pull(
                center,
                Vector3::ZERO,
                ABILITY_ROOMBA_BUMP_RADIUS_M * 1.8,
                11.0,
                safe_dt,
            );
            if pulse_ready {
                let p_hits = props.apply_radial_impulse_with_freeze(
                    center + fwd * 0.8,
                    ABILITY_ROOMBA_BUMP_RADIUS_M,
                    ABILITY_ROOMBA_BUMP_POWER_MPS * 0.72,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    center + fwd * 0.8,
                    ABILITY_ROOMBA_BUMP_RADIUS_M,
                    ABILITY_ROOMBA_BUMP_POWER_MPS * 0.78,
                    queue,
                );
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
                if !n_hits.is_empty() {
                    award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                }
                ferret.spawn_burst(center, 3, Color::from_rgb(0.22, 0.92, 0.86), 3.6, 0.10);
                juice.emit_burst(
                    center,
                    ParticleStyle::Spark,
                    6,
                    Color::from_rgb(0.22, 0.94, 0.88),
                    4.8,
                    0.11,
                    2.0,
                );
            }
        }

        // F. Cryo-Breath cyan frost cone visual.
        if tick.cryo_beam_active {
            let origin = arr_to_vec3(tick.cryo_origin_m) + Vector3::new(0.0, 0.48, 0.0);
            let dir = arr_to_vec3(tick.cryo_dir);
            let norm_dir = if dir.length_squared() > 1e-4 {
                dir.normalized()
            } else {
                Vector3::FORWARD
            };
            let len = ABILITY_CRYO_RANGE_M * 0.65;
            let diam = 5.4 * (1.0 + (self.vfx_time_secs * 22.0).sin() * 0.08);
            if self.cryo_cone.is_instance_valid() {
                let basis = basis_align_y_scaled(-norm_dir, Vector3::new(diam, len, diam));
                self.cryo_cone
                    .set_global_transform(Transform3D::new(basis, origin + norm_dir * (len * 0.5)));
                self.cryo_cone.set_visible(true);
            }
            if pulse_ready {
                juice.emit_directional(
                    origin,
                    norm_dir,
                    0.34,
                    ParticleStyle::FloatingGlow,
                    8,
                    Color::from_rgb(0.45, 0.94, 1.0),
                    12.5,
                    0.16,
                    2.1,
                );
                juice.spawn_light_flash(
                    origin + norm_dir * 2.5,
                    Color::from_rgb(0.36, 0.88, 1.0),
                    3.4,
                    8.5,
                    0.18,
                );
            }
        } else {
            hide_mesh(&mut self.cryo_cone);
        }
    }

    fn raycast_world_hit(
        &mut self,
        world_host: &Gd<Node3D>,
        from: Vector3,
        dir: Vector3,
        max_dist_m: f32,
    ) -> Option<(Vector3, Vector3)> {
        let mut space = world_host
            .get_world_3d()
            .and_then(|w| w.get_direct_space_state())?;
        let norm_dir = if dir.length_squared() > 1e-5 {
            dir.normalized()
        } else {
            Vector3::FORWARD
        };
        self.ray_query.set_from(from);
        self.ray_query.set_to(from + norm_dir * max_dist_m);
        let hit = space.intersect_ray(&self.ray_query);
        let hit_pos = hit.get("position")?.try_to::<Vector3>().ok()?;
        let hit_norm = hit
            .get("normal")
            .and_then(|v| v.try_to::<Vector3>().ok())
            .unwrap_or(-norm_dir);
        if hit_pos.is_finite() && hit_norm.is_finite() {
            Some((hit_pos, hit_norm))
        } else {
            None
        }
    }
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

#[inline]
fn arr_to_vec3(v: [f32; 3]) -> Vector3 {
    Vector3::new(v[0], v[1], v[2])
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
    fn gizmo_ground_y_respects_indoor_floors_and_nan_guards() {
        assert!((compute_gizmo_ground_y(5.0, 4.8) - 4.8).abs() < 1e-5);
        assert!((compute_gizmo_ground_y(10.0, 4.8) - 10.0).abs() < 1e-5);
        assert!((compute_gizmo_ground_y(f32::NAN, 3.5) - 3.5).abs() < 1e-5);
        assert!((compute_gizmo_ground_y(f32::NAN, f32::NAN) - 0.0).abs() < 1e-5);
    }

    #[test]
    fn tectonic_erupt_fraction_rises_plateaus_and_sinks_smoothly() {
        assert!((compute_tectonic_erupt_fraction(0.0, 8.0) - 0.0).abs() < 1e-5);
        let mid_rise = compute_tectonic_erupt_fraction(TECTONIC_ERUPT_RISE_SECS * 0.5, 8.0);
        assert!(mid_rise > 0.3 && mid_rise < 0.7);
        assert!((compute_tectonic_erupt_fraction(2.0, 6.0) - 1.0).abs() < 1e-5);
        let mid_sink = compute_tectonic_erupt_fraction(8.0, TECTONIC_SINK_OUT_SECS * 0.5);
        assert!(mid_sink > 0.3 && mid_sink < 0.7);
        assert!((compute_tectonic_erupt_fraction(8.0, 0.0) - 0.0).abs() < 1e-5);
        assert!((compute_tectonic_erupt_fraction(f32::NAN, 5.0) - 0.0).abs() < 1e-5);
    }

    #[test]
    fn mime_wall_rebound_reflects_front_and_back_faces_away_from_wall() {
        let normal = [0.0, 0.0, 1.0];
        // Front face (+normal side): prop approaching wall with -Z velocity reflects to +Z.
        let front = compute_mime_wall_prop_rebound_vel([1.5, 0.2, -10.0], normal, 0.35)
            .expect("front-face approaching prop must rebound");
        assert!(
            front[2] > 0.0,
            "front-face rebound must point along +normal (away from wall), got {front:?}"
        );
        assert!((front[0] - 1.5).abs() < 1e-4);

        // Back face (-normal side): prop approaching wall with +Z velocity reflects to -Z!
        let back = compute_mime_wall_prop_rebound_vel([1.5, 0.2, 10.0], normal, -0.35)
            .expect("back-face approaching prop must rebound");
        assert!(
            back[2] < 0.0,
            "back-face rebound must point along -normal (away from wall), got {back:?}"
        );
        assert!((back[2] + front[2]).abs() < 1e-4);

        // Already receding or slow props on either face must not trigger a rebound.
        assert!(compute_mime_wall_prop_rebound_vel([0.0, 0.0, 10.0], normal, 0.35).is_none());
        assert!(compute_mime_wall_prop_rebound_vel([0.0, 0.0, -10.0], normal, -0.35).is_none());
        assert!(compute_mime_wall_prop_rebound_vel([0.0, 0.0, -1.5], normal, 0.35).is_none());
        assert!(compute_mime_wall_prop_rebound_vel([0.0, 0.0, 1.5], normal, -0.35).is_none());
    }

    #[test]
    fn mime_wall_rebound_clamps_to_prop_max_speed_and_guards_non_finite() {
        let normal = [0.0, 0.0, 1.0];
        // Extreme impact on back face must reflect away from wall and stay clamped to PROP_MAX_SPEED_MPS.
        let back_fast = compute_mime_wall_prop_rebound_vel([0.0, 0.0, 400.0], normal, -0.20)
            .expect("fast back-face impact must rebound");
        let speed = (back_fast[0] * back_fast[0]
            + back_fast[1] * back_fast[1]
            + back_fast[2] * back_fast[2])
            .sqrt();
        assert!(back_fast[2] < 0.0, "must still reflect away from back face");
        assert!(
            speed <= PROP_MAX_SPEED_MPS + 1e-3,
            "rebound speed {speed} exceeded PROP_MAX_SPEED_MPS ({PROP_MAX_SPEED_MPS})"
        );
        assert!(back_fast.iter().all(|c| c.is_finite()));

        // Non-finite inputs and degenerate normals must safely return None.
        assert!(compute_mime_wall_prop_rebound_vel([f32::NAN, 0.0, -10.0], normal, 0.2).is_none());
        assert!(
            compute_mime_wall_prop_rebound_vel([0.0, 0.0, f32::INFINITY], normal, -0.2).is_none()
        );
        assert!(compute_mime_wall_prop_rebound_vel([0.0, 0.0, -10.0], normal, f32::NAN).is_none());
        assert!(compute_mime_wall_prop_rebound_vel([0.0, 0.0, -10.0], [0.0, 0.0, 0.0], 0.2).is_none());
    }
}
