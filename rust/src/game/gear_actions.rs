//! Canonical world-space execution and pooled 3D VFX for all 150 wearable `[V]` abilities
//! (GDExtension bridge).
//!
//! Connects pure-Rust [`AbilityRuntimeState`] transitions to 60 Hz Jolt physics (`PropWorld`,
//! `NpcWorld`, `FerretAgent`, `DeferredTimeStopQueue`), pooled projectile/trap rigs
//! (`SplatienPool`, `BananaPeelPool`, `FireworksPool`), scoring (`ChaosManager`,
//! `ActivityTracker`), procedural audio (`AudioBank`), camera shake (`OrbitCamera`), and
//! reusable pooled 3D VFX meshes built strictly from shared [`MeshCache`] and
//! [`MaterialPalette`] resources (zero runtime node/material allocs).

use crate::game::activities::ActivityTracker;
use crate::game::audio::{AudioBank, SfxKind};
use crate::game::gear_gizmos_pack2::{Pack2WorldGizmos, compute_gizmo_ground_y};
use crate::game::gear_gizmos_pack3a::Pack3AWorldGizmos;
use crate::game::gear_gizmos_pack3b::Pack3BWorldGizmos;
use crate::game::gear_gizmos_pack4a::Pack4AWorldGizmos;
use crate::game::gear_gizmos_pack4b::Pack4BWorldGizmos;
use crate::game::gear_projectiles::{BananaPeelPool, FireworksPool, SplatienPool};
use crate::game::manager::ChaosManager;
use crate::game::vfx_particles::{
    ParticleStyle, VFX_COLOR_SLOT_CYAN, VFX_COLOR_SLOT_DISCO, VFX_COLOR_SLOT_GOLD,
    VFX_COLOR_SLOT_LIME, VFX_COLOR_SLOT_PURPLE, VFX_COLOR_SLOT_RED, WorldVfxJuice,
};
use crate::game::vfx_shaders::VfxShaderPalette;
use crate::physics::props::PropWorld;
use crate::physics::ragdoll_npc::NpcWorld;
use crate::physics::time_freeze::DeferredTimeStopQueue;
use crate::physics::tuning::{CAMERA_COLLISION_MASK, PROP_MAX_SPEED_MPS, clamp_vec3_len};
use crate::player::camera::OrbitCamera;
use crate::player::ferret::FerretAgent;
use crate::player::gear::{
    ABILITY_BOWLING_POWER_MPS, ABILITY_BOWLING_RADIUS_M, ABILITY_DISCO_BEAT_DROP_POWER_MPS,
    ABILITY_DISCO_DURATION_SECS, ABILITY_DISCO_RADIUS_M, ABILITY_GRAVITY_STOMP_RADIUS_M,
    ABILITY_GRAVITY_STOMP_SLAM_POWER_MPS, ABILITY_LASER_RADIUS_M, ABILITY_LASER_RANGE_M,
    ABILITY_LEAF_BLOWER_HALF_ANGLE_DEG, ABILITY_LEAF_BLOWER_RANGE_M, ABILITY_MAGNET_FLING_POWER,
    ABILITY_MAGNET_ORBIT_SPEED_MPS, ABILITY_MAGNET_PULL_SPEED_MPS, ABILITY_MAGNET_RADIUS_M,
    ABILITY_POGO_SLAM_RADIUS_M, ABILITY_SHRINK_DURATION_SECS, ABILITY_SHRINK_RADIUS_M,
    ABILITY_SHRINK_RANGE_M, ABILITY_SHRINK_SCALE, ABILITY_TORNADO_FLING_POWER_MPS,
    ABILITY_TORNADO_LIFT_MPS, ABILITY_TORNADO_PULL_SPEED_MPS, ABILITY_TORNADO_RADIUS_M,
    ABILITY_TORNADO_SWIRL_SPEED_MPS, ABILITY_ZERO_G_LIFT_MPS2, ABILITY_ZERO_G_RADIUS_M,
    AbilityActivation, AbilityEffectKind, GearKind, compute_blink_destination,
    compute_disco_hop_vel, compute_ferret_dash_vel, compute_plunger_tether_vel,
    compute_tornado_funnel_vel,
};
use crate::world::landmarks::LandmarkId;
use crate::world::map::IslandMap;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    Material, MeshInstance3D, Node3D, PhysicsRayQueryParameters3D, ShaderMaterial,
};
use godot::prelude::*;
use std::rc::Rc;

const RING_VFX_DURATION_SECS: f32 = 0.44;
const CANNONBALL_COUNT: usize = 3;
const CANNONBALL_SALVO_SECS: f32 = 0.55;
const CANNONBALL_SPEED_MPS: f32 = 28.0;
const CANNONBALL_GRAVITY_MPS2: f32 = 16.0;
const CANNONBALL_SPREAD_RAD: [f32; CANNONBALL_COUNT] = [-0.24, 0.0, 0.24];
const TUBA_CONE_VFX_SECS: f32 = 0.36;
const SUSTAINED_PULSE_INTERVAL_SECS: f32 = 0.14;
const SUSTAINED_SFX_REPEAT_SECS: f32 = 1.25;
const MAX_RAGDOLL_VOICES_PER_BURST: usize = 2;
const HARD_HAT_RAM_RADIUS_M: f32 = 3.4;
const HARD_HAT_RAM_POWER: f32 = 22.0;
const LEAF_BLOWER_TICK_POWER: f32 = 18.0;
const LEAF_BLOWER_UP_LIFT_MPS: f32 = 4.5;
const LASER_TICK_POWER: f32 = 16.0;
const POGO_SLAM_POWER: f32 = 25.0;
const HYDRO_DASH_WAKE_RADIUS_M: f32 = 3.2;
const HYDRO_DASH_WAKE_POWER: f32 = 11.0;
const FREEZE_SHATTER_DURATION_SECS: f32 = 0.52;
const WHOOPEE_STINK_DOME_DURATION_SECS: f32 = 1.15;
const CHARGE_MARKER_POOL_CAP: usize = 12;
const TORNADO_VEL_BLEND_RATE_PER_S: f32 = 6.5;
const TIME_SHATTER_MAX_ARCS: usize = 4;

#[derive(Debug, Clone, Copy)]
enum RingPaletteSlot {
    Gold = 0,
    Cyan = 1,
    Red = 2,
    Purple = 3,
    Blue = 4,
    Warm = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindConeMode {
    Wind,
    Tuba,
}

#[derive(Debug, Clone, Copy, Default)]
struct CannonballSlot {
    pos: Vector3,
    vel: Vector3,
}

/// Replication metadata emitted by canonical gear ability and detonation entry points so
/// `app.rs` can broadcast `GameplayNetEvent::AbilityTriggered` and `WorldRadialImpulse`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbilityBroadcastEvent {
    pub gear_idx: u16,
    pub pos: [f32; 3],
    pub yaw_rad: f32,
    pub radial_blast: Option<([f32; 3], f32, f32)>,
}

/// Pooled, zero-runtime-allocation 3D VFX rig for all active wearable abilities.
///
/// Every `MeshInstance3D` and animated `ShaderMaterial` is cloned once from `MeshCache`,
/// `MaterialPalette`, and `VfxShaderPalette` during startup and toggled via visibility on `60 Hz` ticks.
pub struct AbilityWorldVfx {
    root: Gd<Node3D>,
    mats: Rc<MaterialPalette>,
    mesh_cache: Rc<MeshCache>,
    pub shaders: VfxShaderPalette,
    pub juice: WorldVfxJuice,
    laser_root: Gd<Node3D>,
    laser_outer: Gd<MeshInstance3D>,
    laser_core: Gd<MeshInstance3D>,
    zero_g_dome: Gd<MeshInstance3D>,
    time_freeze_dome: Gd<MeshInstance3D>,
    whoopee_stink_dome: Gd<MeshInstance3D>,
    whoopee_stink_timer_secs: f32,
    whoopee_stink_center: Vector3,
    whoopee_stink_radius_m: f32,
    magnet_ring: Gd<MeshInstance3D>,
    shockwave_ring: Gd<MeshInstance3D>,
    ring_mats: [Gd<ShaderMaterial>; 6],
    cannonballs: [Gd<MeshInstance3D>; CANNONBALL_COUNT],
    cannonball_states: [CannonballSlot; CANNONBALL_COUNT],
    cannonball_timer_secs: f32,
    tether_bar: Gd<MeshInstance3D>,
    plunger_tip: Gd<MeshInstance3D>,
    wind_cone: Gd<MeshInstance3D>,
    wind_cone_mode: WindConeMode,
    splatiens: Option<SplatienPool>,
    bananas: Option<BananaPeelPool>,
    fireworks: Option<FireworksPool>,
    pub pack2: Pack2WorldGizmos,
    pub pack3a: Pack3AWorldGizmos,
    pub pack3b: Pack3BWorldGizmos,
    pub pack4a: Pack4AWorldGizmos,
    pub pack4b: Pack4BWorldGizmos,
    tornado_cone: Gd<MeshInstance3D>,
    tornado_ring: Gd<MeshInstance3D>,
    disco_ring: Gd<MeshInstance3D>,
    disco_ball: Gd<MeshInstance3D>,
    shrink_root: Gd<Node3D>,
    shrink_outer: Gd<MeshInstance3D>,
    shrink_core: Gd<MeshInstance3D>,
    freeze_shatter_ring: Gd<MeshInstance3D>,
    freeze_shatter_timer_secs: f32,
    freeze_shatter_center: Vector3,
    charge_markers: [Gd<MeshInstance3D>; CHARGE_MARKER_POOL_CAP],
    ring_center: Vector3,
    ring_target_radius_m: f32,
    ring_timer_secs: f32,
    ring_duration_secs: f32,
    tuba_cone_timer_secs: f32,
    tuba_cone_origin: Vector3,
    tuba_cone_dir: Vector3,
    tuba_cone_range_m: f32,
    sustained_pulse_accum_secs: f32,
    sustained_sfx_accum_secs: f32,
    vfx_time_secs: f32,
    ray_query: Gd<PhysicsRayQueryParameters3D>,
    scratch_npc_hits: Vec<(Option<LandmarkId>, bool)>,
    pending_mp_events: Vec<AbilityBroadcastEvent>,
    scratch_splatien_blasts: Vec<([f32; 3], f32, f32)>,
}

impl AbilityWorldVfx {
    /// Allocate and mount all pooled ability VFX nodes once at startup under `parent`.
    pub fn new(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("AbilityWorldVfx");
        parent.add_child(&root);

        let juice = WorldVfxJuice::new(&mut root, mats, mesh_cache, vfx_shaders);

        // 1. Laser beam (animated ruby plasma outer cylinder + bright inner filament core).
        let mut laser_root = Node3D::new_alloc();
        laser_root.set_name("LaserBeamVfx");
        laser_root.set_visible(false);
        let laser_outer = make_vfx_mesh(
            &mut laser_root,
            "LaserOuter",
            &mesh_cache.cyl_12,
            &vfx_shaders.beam_laser_ruby.clone().upcast(),
        );
        let laser_core = make_vfx_mesh(
            &mut laser_root,
            "LaserCore",
            &mesh_cache.cyl_8,
            &mats.lamp_glow.clone().upcast(),
        );
        root.add_child(&laser_root);

        // 2. Animated Fresnel energy domes (Zero-G cyan, Time-Freeze violet, Whoopee stink lime).
        let zero_g_dome = make_vfx_mesh(
            &mut root,
            "ZeroGDomeVfx",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_zero_g_cyan.clone().upcast(),
        );
        let time_freeze_dome = make_vfx_mesh(
            &mut root,
            "TimeFreezeDomeVfx",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_time_freeze_violet.clone().upcast(),
        );
        let whoopee_stink_dome = make_vfx_mesh(
            &mut root,
            "WhoopeeStinkDomeVfx",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_stink_lime.clone().upcast(),
        );

        // 3. Spinning orbital Magnet Pack ring.
        let magnet_ring = make_vfx_mesh(
            &mut root,
            "MagnetRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan.clone().upcast(),
        );

        // 4. Expanding luminous shockwave ring reusing shared animated ring shaders.
        let shockwave_ring = make_vfx_mesh(
            &mut root,
            "ShockwaveRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold.clone().upcast(),
        );
        let ring_mats = [
            vfx_shaders.ring_gold.clone(),
            vfx_shaders.ring_cyan.clone(),
            vfx_shaders.ring_red.clone(),
            vfx_shaders.ring_purple.clone(),
            vfx_shaders.ring_lime.clone(),
            vfx_shaders.ring_disco_rainbow.clone(),
        ];

        // 5. Three pooled Broadside Barrage cannonball meshes.
        let cannonballs = std::array::from_fn(|i| {
            make_vfx_mesh(
                &mut root,
                &format!("BroadsideBall{i}"),
                &mesh_cache.sphere_12x6,
                &mats.steel_dark.clone().upcast(),
            )
        });

        // 6. Grapple Plunger taut tether bar + suction cup tip.
        let tether_bar = make_vfx_mesh(
            &mut root,
            "PlungerTetherVfx",
            &mesh_cache.cyl_8,
            &mats.wood_plank.clone().upcast(),
        );
        let plunger_tip = make_vfx_mesh(
            &mut root,
            "PlungerTipVfx",
            &mesh_cache.cone_10,
            &mats.cup_red.clone().upcast(),
        );

        // 7. Swirling helical wind / acoustic cone (LeafBlower & TubaHorn).
        let wind_cone = make_vfx_mesh(
            &mut root,
            "WindConeVfx",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_wind_white.clone().upcast(),
        );

        // 8. Lazily-initialized world projectile, trap & Pack 2 / Pack 3 / Pack 4 gizmo rigs
        //    (zero boot nodes spawned until an ability from that pool/pack is actually triggered).
        let mats_rc = Rc::new(mats.clone());
        let mesh_cache_rc = Rc::new(mesh_cache.clone());
        let vfx_shaders_rc = Rc::new(vfx_shaders.clone());
        let pack2 = Pack2WorldGizmos::new_lazy(
            root.clone(),
            Rc::clone(&mats_rc),
            Rc::clone(&mesh_cache_rc),
            Rc::clone(&vfx_shaders_rc),
        );
        let pack3a = Pack3AWorldGizmos::new_lazy(
            root.clone(),
            Rc::clone(&mats_rc),
            Rc::clone(&mesh_cache_rc),
            Rc::clone(&vfx_shaders_rc),
        );
        let pack3b = Pack3BWorldGizmos::new_lazy(
            root.clone(),
            Rc::clone(&mats_rc),
            Rc::clone(&mesh_cache_rc),
            Rc::clone(&vfx_shaders_rc),
        );
        let pack4a = Pack4AWorldGizmos::new_lazy(
            root.clone(),
            Rc::clone(&mats_rc),
            Rc::clone(&mesh_cache_rc),
            Rc::clone(&vfx_shaders_rc),
        );
        let pack4b = Pack4BWorldGizmos::new_lazy(
            root.clone(),
            Rc::clone(&mats_rc),
            Rc::clone(&mesh_cache_rc),
            vfx_shaders_rc,
        );

        // 9. Tornado Funnel, Disco Floor & Ball, Shrink Beam, Time-Freeze Shatter Ring & Charge Orbs.
        let tornado_cone = make_vfx_mesh(
            &mut root,
            "TornadoFunnelVfx",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_tornado_swirl.clone().upcast(),
        );
        let tornado_ring = make_vfx_mesh(
            &mut root,
            "TornadoRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_cyan.clone().upcast(),
        );
        let disco_ring = make_vfx_mesh(
            &mut root,
            "DiscoRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_disco_rainbow.clone().upcast(),
        );
        let disco_ball = make_vfx_mesh(
            &mut root,
            "DiscoBallVfx",
            &mesh_cache.sphere_12x6,
            &mats.hoard_glow.clone().upcast(),
        );
        let mut shrink_root = Node3D::new_alloc();
        shrink_root.set_name("ShrinkBeamVfx");
        shrink_root.set_visible(false);
        let shrink_outer = make_vfx_mesh(
            &mut shrink_root,
            "ShrinkOuter",
            &mesh_cache.cyl_12,
            &vfx_shaders.beam_shrink_emerald.clone().upcast(),
        );
        let shrink_core = make_vfx_mesh(
            &mut shrink_root,
            "ShrinkCore",
            &mesh_cache.cyl_8,
            &mats.lamp_glow.clone().upcast(),
        );
        root.add_child(&shrink_root);

        let freeze_shatter_ring = make_vfx_mesh(
            &mut root,
            "TimeFreezeShatterRingVfx",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_purple.clone().upcast(),
        );
        let charge_markers = std::array::from_fn(|i| {
            make_vfx_mesh(
                &mut root,
                &format!("TimeChargeMarker_{i}"),
                &mesh_cache.sphere_12x6,
                &vfx_shaders.ring_gold.clone().upcast(),
            )
        });

        let mut ray_query = PhysicsRayQueryParameters3D::new_gd();
        ray_query.set_collision_mask(CAMERA_COLLISION_MASK);
        ray_query.set_hit_from_inside(false);

        Self {
            root,
            mats: mats_rc,
            mesh_cache: mesh_cache_rc,
            shaders: vfx_shaders.clone(),
            juice,
            laser_root,
            laser_outer,
            laser_core,
            zero_g_dome,
            time_freeze_dome,
            whoopee_stink_dome,
            whoopee_stink_timer_secs: 0.0,
            whoopee_stink_center: Vector3::ZERO,
            whoopee_stink_radius_m: 6.0,
            magnet_ring,
            shockwave_ring,
            ring_mats,
            cannonballs,
            cannonball_states: [CannonballSlot::default(); CANNONBALL_COUNT],
            cannonball_timer_secs: 0.0,
            tether_bar,
            plunger_tip,
            wind_cone,
            wind_cone_mode: WindConeMode::Wind,
            splatiens: None,
            bananas: None,
            fireworks: None,
            pack2,
            pack3a,
            pack3b,
            pack4a,
            pack4b,
            tornado_cone,
            tornado_ring,
            disco_ring,
            disco_ball,
            shrink_root,
            shrink_outer,
            shrink_core,
            freeze_shatter_ring,
            freeze_shatter_timer_secs: 0.0,
            freeze_shatter_center: Vector3::ZERO,
            charge_markers,
            ring_center: Vector3::ZERO,
            ring_target_radius_m: 1.0,
            ring_timer_secs: 0.0,
            ring_duration_secs: RING_VFX_DURATION_SECS,
            tuba_cone_timer_secs: 0.0,
            tuba_cone_origin: Vector3::ZERO,
            tuba_cone_dir: Vector3::FORWARD,
            tuba_cone_range_m: 12.0,
            sustained_pulse_accum_secs: 0.0,
            sustained_sfx_accum_secs: 0.0,
            vfx_time_secs: 0.0,
            ray_query,
            scratch_npc_hits: Vec::with_capacity(16),
            pending_mp_events: Vec::with_capacity(16),
            scratch_splatien_blasts: Vec::with_capacity(12),
        }
    }

    fn ensure_splatiens(&mut self) -> Option<&mut SplatienPool> {
        if self.splatiens.is_none() {
            if !self.root.is_instance_valid() || !self.root.is_inside_tree() {
                return None;
            }
            self.splatiens = Some(SplatienPool::new(
                &mut self.root,
                &self.mats,
                &self.mesh_cache,
            ));
        }
        self.splatiens.as_mut()
    }

    fn ensure_bananas(&mut self) -> Option<&mut BananaPeelPool> {
        if self.bananas.is_none() {
            if !self.root.is_instance_valid() || !self.root.is_inside_tree() {
                return None;
            }
            self.bananas = Some(BananaPeelPool::new(
                &mut self.root,
                &self.mats,
                &self.mesh_cache,
            ));
        }
        self.bananas.as_mut()
    }

    fn ensure_fireworks(&mut self) -> Option<&mut FireworksPool> {
        if self.fireworks.is_none() {
            if !self.root.is_instance_valid() || !self.root.is_inside_tree() {
                return None;
            }
            self.fireworks = Some(FireworksPool::new(
                &mut self.root,
                &self.mats,
                &self.mesh_cache,
            ));
        }
        self.fireworks.as_mut()
    }

    /// Number of currently flying or stuck Splatiens in the world (`0..=12`).
    pub fn active_splatien_count(&self) -> usize {
        self.splatiens
            .as_ref()
            .map_or(0, SplatienPool::active_count)
    }

    /// Number of currently live armed Banana Peels in the world (`0..=12`).
    pub fn live_banana_count(&self) -> usize {
        self.bananas.as_ref().map_or(0, BananaPeelPool::live_count)
    }

    /// Drain pending outbound multiplayer ability/blast events into `out` (zero steady-state allocs).
    pub fn drain_mp_events(&mut self, out: &mut Vec<AbilityBroadcastEvent>) {
        out.clear();
        out.append(&mut self.pending_mp_events);
    }

    /// Clear pending multiplayer ability/blast events (e.g. when offline or disconnecting).
    pub fn clear_mp_events(&mut self) {
        self.pending_mp_events.clear();
    }

    fn push_mp_event(&mut self, ev: AbilityBroadcastEvent) {
        if self.pending_mp_events.len() < 32 {
            self.pending_mp_events.push(ev);
        }
    }

    /// Hide all transient world VFX immediately (e.g. on fast-travel teleport).
    pub fn reset(&mut self) {
        self.pending_mp_events.clear();
        self.scratch_splatien_blasts.clear();
        self.ring_timer_secs = 0.0;
        self.cannonball_timer_secs = 0.0;
        self.tuba_cone_timer_secs = 0.0;
        self.freeze_shatter_timer_secs = 0.0;
        self.whoopee_stink_timer_secs = 0.0;
        self.sustained_pulse_accum_secs = 0.0;
        self.sustained_sfx_accum_secs = 0.0;
        self.juice.reset();
        if let Some(splatiens) = &mut self.splatiens {
            splatiens.reset();
        }
        if let Some(bananas) = &mut self.bananas {
            bananas.reset();
        }
        if let Some(fireworks) = &mut self.fireworks {
            fireworks.reset();
        }
        self.pack2.reset();
        self.pack3a.reset();
        self.pack3b.reset();
        self.pack4a.reset();
        self.pack4b.reset();
        if self.laser_root.is_instance_valid() {
            self.laser_root.set_visible(false);
        }
        if self.shrink_root.is_instance_valid() {
            self.shrink_root.set_visible(false);
        }
        if self.zero_g_dome.is_instance_valid() {
            self.zero_g_dome.set_visible(false);
        }
        if self.time_freeze_dome.is_instance_valid() {
            self.time_freeze_dome.set_visible(false);
        }
        if self.whoopee_stink_dome.is_instance_valid() {
            self.whoopee_stink_dome.set_visible(false);
        }
        if self.magnet_ring.is_instance_valid() {
            self.magnet_ring.set_visible(false);
        }
        if self.shockwave_ring.is_instance_valid() {
            self.shockwave_ring.set_visible(false);
        }
        if self.freeze_shatter_ring.is_instance_valid() {
            self.freeze_shatter_ring.set_visible(false);
        }
        if self.tornado_cone.is_instance_valid() {
            self.tornado_cone.set_visible(false);
        }
        if self.tornado_ring.is_instance_valid() {
            self.tornado_ring.set_visible(false);
        }
        if self.disco_ring.is_instance_valid() {
            self.disco_ring.set_visible(false);
        }
        if self.disco_ball.is_instance_valid() {
            self.disco_ball.set_visible(false);
        }
        if self.tether_bar.is_instance_valid() {
            self.tether_bar.set_visible(false);
        }
        if self.plunger_tip.is_instance_valid() {
            self.plunger_tip.set_visible(false);
        }
        if self.wind_cone.is_instance_valid() {
            self.wind_cone.set_visible(false);
        }
        for cb in &mut self.cannonballs {
            if cb.is_instance_valid() {
                cb.set_visible(false);
            }
        }
        for cm in &mut self.charge_markers {
            if cm.is_instance_valid() {
                cm.set_visible(false);
            }
        }
    }

    /// Free the pooled VFX container node cleanly on `exit_tree`.
    pub fn shutdown(&mut self) {
        self.splatiens = None;
        self.bananas = None;
        self.fireworks = None;
        self.juice.shutdown();
        self.pack2.shutdown();
        self.pack3a.shutdown();
        self.pack3b.shutdown();
        self.pack4a.shutdown();
        self.pack4b.shutdown();
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }

    fn trigger_ring(&mut self, center: Vector3, target_radius_m: f32, mat_slot: RingPaletteSlot) {
        if !self.shockwave_ring.is_instance_valid() || !self.shockwave_ring.is_inside_tree() {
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

    fn trigger_cannonballs(&mut self, origin: Vector3, dir: Vector3) {
        let flat = Vector3::new(dir.x, 0.0, dir.z);
        let base_dir = if flat.length_squared() > 1e-4 {
            flat.normalized()
        } else {
            Vector3::FORWARD
        };
        self.cannonball_timer_secs = CANNONBALL_SALVO_SECS;
        for (i, &ang) in CANNONBALL_SPREAD_RAD.iter().enumerate() {
            let (s, c) = ang.sin_cos();
            let spread_dir = Vector3::new(
                base_dir.x * c + base_dir.z * s,
                0.24,
                -base_dir.x * s + base_dir.z * c,
            )
            .normalized();
            let start = origin + spread_dir * 0.85 + Vector3::new(0.0, 0.55, 0.0);
            self.cannonball_states[i] = CannonballSlot {
                pos: start,
                vel: spread_dir * CANNONBALL_SPEED_MPS,
            };
            if self.cannonballs[i].is_instance_valid() && self.cannonballs[i].is_inside_tree() {
                self.cannonballs[i].set_global_position(start);
                self.cannonballs[i].set_scale(Vector3::splat(0.46));
                self.cannonballs[i].set_visible(true);
            }
        }
    }

    fn trigger_tuba_cone(&mut self, origin: Vector3, dir: Vector3, range_m: f32) {
        self.tuba_cone_timer_secs = TUBA_CONE_VFX_SECS;
        self.tuba_cone_origin = origin;
        self.tuba_cone_dir = if dir.length_squared() > 1e-4 {
            dir.normalized()
        } else {
            Vector3::FORWARD
        };
        self.tuba_cone_range_m = range_m.max(2.0);
    }

    fn trigger_whoopee_stink_dome(&mut self, center: Vector3, radius_m: f32) {
        self.whoopee_stink_center = center;
        self.whoopee_stink_radius_m = radius_m.clamp(2.5, 14.0);
        self.whoopee_stink_timer_secs = WHOOPEE_STINK_DOME_DURATION_SECS;
        if self.whoopee_stink_dome.is_instance_valid() && self.whoopee_stink_dome.is_inside_tree() {
            self.whoopee_stink_dome.set_global_position(center);
            self.whoopee_stink_dome.set_scale(Vector3::splat(1.8));
            self.whoopee_stink_dome.set_visible(true);
        }
    }

    fn update_laser_visual(&mut self, active: bool, origin: Vector3, dir: Vector3, range_m: f32) {
        if !self.laser_root.is_instance_valid() {
            return;
        }
        if !active {
            self.laser_root.set_visible(false);
            return;
        }
        if !self.laser_root.is_inside_tree() {
            return;
        }
        let norm_dir = if dir.length_squared() > 1e-5 {
            dir.normalized()
        } else {
            Vector3::FORWARD
        };
        let mid = origin + norm_dir * (range_m * 0.5);
        let basis = basis_align_y(norm_dir);
        self.laser_root
            .set_global_transform(Transform3D::new(basis, mid));
        let pulse = 1.0 + (self.vfx_time_secs * 38.0).sin() * 0.16;
        if self.laser_outer.is_instance_valid() {
            self.laser_outer
                .set_scale(Vector3::new(0.32 * pulse, range_m, 0.32 * pulse));
        }
        if self.laser_core.is_instance_valid() {
            self.laser_core
                .set_scale(Vector3::new(0.13 * pulse, range_m, 0.13 * pulse));
        }
        self.laser_root.set_visible(true);
    }

    fn update_tether_visual(&mut self, active: bool, start: Vector3, end: Vector3) {
        if !self.tether_bar.is_instance_valid() || !self.plunger_tip.is_instance_valid() {
            return;
        }
        if !active {
            self.tether_bar.set_visible(false);
            self.plunger_tip.set_visible(false);
            return;
        }
        if !self.tether_bar.is_inside_tree() || !self.plunger_tip.is_inside_tree() {
            return;
        }
        let delta = end - start;
        let len = delta.length();
        if !len.is_finite() || len < 0.15 {
            self.tether_bar.set_visible(false);
            self.plunger_tip.set_visible(false);
            return;
        }
        let dir = delta / len;
        let mid = start + delta * 0.5;
        let basis = basis_align_y_scaled(dir, Vector3::new(0.08, len, 0.08));
        self.tether_bar
            .set_global_transform(Transform3D::new(basis, mid));
        self.tether_bar.set_visible(true);

        // Suction cup cone oriented with wide base pressed against `end`.
        let cup_basis = basis_align_y_scaled(-dir, Vector3::new(0.46, 0.36, 0.46));
        self.plunger_tip
            .set_global_transform(Transform3D::new(cup_basis, end - dir * 0.16));
        self.plunger_tip.set_visible(true);
    }

    fn update_cone_visual(
        &mut self,
        active: bool,
        mode: WindConeMode,
        origin: Vector3,
        dir: Vector3,
        length_m: f32,
        base_radius_m: f32,
    ) {
        if !self.wind_cone.is_instance_valid() {
            return;
        }
        if !active {
            self.wind_cone.set_visible(false);
            return;
        }
        if !self.wind_cone.is_inside_tree() {
            return;
        }
        if self.wind_cone_mode != mode {
            self.wind_cone_mode = mode;
            let mat = match mode {
                WindConeMode::Wind => &self.shaders.cone_wind_white,
                WindConeMode::Tuba => &self.shaders.cone_tuba_gold,
            };
            self.wind_cone.set_material_override(mat);
        }
        let norm_dir = if dir.length_squared() > 1e-5 {
            dir.normalized()
        } else {
            Vector3::FORWARD
        };
        let pulse = 1.0 + (self.vfx_time_secs * 26.0).sin() * 0.08;
        let mid = origin + norm_dir * (length_m * 0.5);
        let diam = base_radius_m * 2.0 * pulse;
        // `cone_10` has apex at +0.5 Y and wide base (radius 0.5) at -0.5 Y -> align +Y to -dir.
        let basis = basis_align_y_scaled(-norm_dir, Vector3::new(diam, length_m, diam));
        self.wind_cone
            .set_global_transform(Transform3D::new(basis, mid));
        self.wind_cone.set_visible(true);
    }

    fn trigger_freeze_shatter(&mut self, center: Vector3) {
        if !self.freeze_shatter_ring.is_instance_valid()
            || !self.freeze_shatter_ring.is_inside_tree()
        {
            return;
        }
        self.freeze_shatter_center = center;
        self.freeze_shatter_timer_secs = FREEZE_SHATTER_DURATION_SECS;
        self.freeze_shatter_ring.set_global_position(center);
        self.freeze_shatter_ring
            .set_scale(Vector3::new(1.5, 0.55, 1.5));
        self.freeze_shatter_ring.set_visible(true);
    }

    fn update_shrink_beam_visual(
        &mut self,
        active: bool,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
    ) {
        if !self.shrink_root.is_instance_valid() {
            return;
        }
        if !active {
            self.shrink_root.set_visible(false);
            return;
        }
        if !self.shrink_root.is_inside_tree() {
            return;
        }
        let norm_dir = if dir.length_squared() > 1e-5 {
            dir.normalized()
        } else {
            Vector3::FORWARD
        };
        let mid = origin + norm_dir * (range_m * 0.5);
        let basis = basis_align_y(norm_dir);
        self.shrink_root
            .set_global_transform(Transform3D::new(basis, mid));
        let pulse = 1.0 + (self.vfx_time_secs * 28.0).sin() * 0.20;
        if self.shrink_outer.is_instance_valid() {
            self.shrink_outer
                .set_scale(Vector3::new(0.28 * pulse, range_m, 0.28 * pulse));
        }
        if self.shrink_core.is_instance_valid() {
            self.shrink_core
                .set_scale(Vector3::new(0.11 * pulse, range_m, 0.11 * pulse));
        }
        self.shrink_root.set_visible(true);
    }

    fn update_charge_markers(
        &mut self,
        active: bool,
        props: &PropWorld,
        npcs: &NpcWorld,
        queue: &DeferredTimeStopQueue,
    ) {
        if !active || queue.is_empty() {
            for cm in &mut self.charge_markers {
                if cm.is_instance_valid() && cm.is_visible() {
                    cm.set_visible(false);
                }
            }
            return;
        }
        let mut used = 0_usize;
        let pulse = 1.0 + (self.vfx_time_secs * 12.0).sin() * 0.18;
        for entry in queue.npcs() {
            if used >= CHARGE_MARKER_POOL_CAP {
                break;
            }
            if let Some(pos) = npcs.npc_current_pos(entry.npc_id)
                && self.charge_markers[used].is_instance_valid()
                && self.charge_markers[used].is_inside_tree()
            {
                let sc = (0.34 + 0.08 * (entry.hit_count.min(6) as f32)) * pulse;
                self.charge_markers[used].set_global_position(pos + Vector3::new(0.0, 1.35, 0.0));
                self.charge_markers[used].set_scale(Vector3::splat(sc));
                self.charge_markers[used].set_visible(true);
                used += 1;
            }
        }
        for entry in queue.props() {
            if used >= CHARGE_MARKER_POOL_CAP {
                break;
            }
            if let Some(pos) = props.prop_pos_by_rid_id(entry.prop_rid_id)
                && self.charge_markers[used].is_instance_valid()
                && self.charge_markers[used].is_inside_tree()
            {
                let sc = (0.28 + 0.07 * (entry.hit_count.min(6) as f32)) * pulse;
                self.charge_markers[used].set_global_position(pos + Vector3::new(0.0, 0.55, 0.0));
                self.charge_markers[used].set_scale(Vector3::splat(sc));
                self.charge_markers[used].set_visible(true);
                used += 1;
            }
        }
        for cm in &mut self.charge_markers[used..] {
            if cm.is_instance_valid() && cm.is_visible() {
                cm.set_visible(false);
            }
        }
    }

    fn raycast_world_dist(
        &mut self,
        world_host: &Gd<Node3D>,
        from: Vector3,
        dir: Vector3,
        max_dist_m: f32,
    ) -> Option<(f32, Vector3)> {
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
        let dist = (hit_pos - from).length();
        if dist.is_finite() && dist <= max_dist_m {
            Some((dist, hit_pos))
        } else {
            None
        }
    }
}

/// Cancel sustained active-ability state for any wearable no longer in `equipped`, unfreezing
/// props/NPCs and resetting world time scales immediately if `TimeFreeze` or `BulletTime` ended.
/// Returns `true` if world time control was cancelled.
pub fn cancel_active_ability_effects(
    ferret: &mut FerretAgent,
    props: &mut PropWorld,
    npcs: &mut NpcWorld,
    queue: &mut DeferredTimeStopQueue,
    vfx: &mut AbilityWorldVfx,
    equipped: crate::player::gear::GearMask,
) -> bool {
    let cancelled_time = ferret.clear_ability_state_for_unequipped(equipped);
    if cancelled_time {
        if props.is_time_frozen() || npcs.is_time_frozen() {
            queue.clear();
            props.set_time_frozen(false, queue);
            npcs.set_time_frozen(false, queue);
        }
        queue.clear();
        props.set_time_scale(1.0);
        npcs.set_time_scale(1.0);
        if vfx.time_freeze_dome.is_instance_valid() {
            vfx.time_freeze_dome.set_visible(false);
        }
    }
    cancelled_time
}

/// Remote-detonate all planted or flying Splatiens in a comic chain-explosion (`[H]` or hold `[V]`).
#[allow(clippy::too_many_arguments)]
pub fn detonate_all_splatiens(
    ferret: &mut FerretAgent,
    props: &mut PropWorld,
    npcs: &mut NpcWorld,
    queue: &mut DeferredTimeStopQueue,
    chaos: &mut ChaosManager,
    activities: &mut ActivityTracker,
    audio: &mut AudioBank,
    camera: &mut OrbitCamera,
    vfx: &mut AbilityWorldVfx,
    nearest_landmark: LandmarkId,
) -> usize {
    let Some(splatiens) = &mut vfx.splatiens else {
        return 0;
    };
    vfx.scratch_splatien_blasts.clear();
    let count = splatiens.detonate_all(
        ferret,
        props,
        npcs,
        queue,
        chaos,
        activities,
        audio,
        camera,
        nearest_landmark,
        &mut vfx.juice,
        &mut vfx.scratch_splatien_blasts,
    );
    if count > 0 {
        let fpos = ferret.pos();
        let center = fpos + Vector3::new(0.0, 0.4, 0.0);
        vfx.trigger_ring(center, 7.5, RingPaletteSlot::Purple);
        for i in 0..vfx.scratch_splatien_blasts.len() {
            let (b_pos, b_r, b_p) = vfx.scratch_splatien_blasts[i];
            vfx.push_mp_event(AbilityBroadcastEvent {
                gear_idx: GearKind::SplatienBlaster as u16,
                pos: b_pos,
                yaw_rad: ferret.yaw,
                radial_blast: Some((b_pos, b_r, b_p)),
            });
        }
        vfx.scratch_splatien_blasts.clear();
    }
    count
}

/// Canonical Time Stop release helper: unfreezes props & NPCs, unleashes every accumulated
/// impulse in `queue`, triggers shatter ring + lightning arcs + hitstop + time ripple +
/// `SfxKind::TimeResumeBoom`, and scores `"TIME SHATTER!"`.
#[allow(clippy::too_many_arguments)]
fn release_time_stop(
    ferret: &mut FerretAgent,
    props: &mut PropWorld,
    npcs: &mut NpcWorld,
    queue: &mut DeferredTimeStopQueue,
    chaos: &mut ChaosManager,
    activities: &mut ActivityTracker,
    audio: &mut AudioBank,
    camera: &mut OrbitCamera,
    vfx: &mut AbilityWorldVfx,
    nearest_landmark: LandmarkId,
) {
    let center = ferret.pos() + Vector3::new(0.0, 0.55, 0.0);
    let mut arc_targets = [Vector3::ZERO; TIME_SHATTER_MAX_ARCS];
    let mut arc_count = 0_usize;
    for entry in queue.npcs() {
        if arc_count >= TIME_SHATTER_MAX_ARCS {
            break;
        }
        if let Some(pos) = npcs.npc_current_pos(entry.npc_id) {
            arc_targets[arc_count] = pos + Vector3::new(0.0, 1.0, 0.0);
            arc_count += 1;
        }
    }
    for entry in queue.props() {
        if arc_count >= TIME_SHATTER_MAX_ARCS {
            break;
        }
        if let Some(pos) = props.prop_pos_by_rid_id(entry.prop_rid_id) {
            arc_targets[arc_count] = pos + Vector3::new(0.0, 0.4, 0.0);
            arc_count += 1;
        }
    }

    let stacked_hits = queue.total_hit_count();
    let prop_bursts = props.set_time_frozen(false, queue);
    let npc_hits = npcs.set_time_frozen(false, queue);
    vfx.update_charge_markers(false, props, npcs, queue);
    if vfx.time_freeze_dome.is_instance_valid() {
        vfx.time_freeze_dome.set_visible(false);
    }

    let violet = Color::from_rgb(0.76, 0.44, 1.0);
    vfx.trigger_freeze_shatter(center);
    vfx.trigger_ring(center, 14.0, RingPaletteSlot::Gold);
    vfx.juice
        .spawn_impact_shockwave(center, VFX_COLOR_SLOT_PURPLE, 11.0, 0.65, true);
    for &target_pos in &arc_targets[..arc_count] {
        vfx.juice.spawn_lightning_arc(center, target_pos, 0.28);
    }
    vfx.juice.spawn_light_flash(
        center + Vector3::new(0.0, 0.5, 0.0),
        violet,
        5.0,
        14.0,
        0.40,
    );
    vfx.juice.emit_burst(
        center,
        ParticleStyle::FloatingGlow,
        34,
        violet,
        7.8,
        0.18,
        2.8,
    );
    vfx.juice.trigger_hitstop(0.055);
    vfx.juice.trigger_screen_flash(0.65, [0.72, 0.45, 1.0]);
    vfx.juice.trigger_time_ripple();
    ferret.spawn_burst(center, 16, Color::from_rgb(0.84, 0.48, 1.0), 7.5, 0.16);
    ferret.spawn_burst(center, 12, Color::from_rgb(1.0, 0.88, 0.28), 6.8, 0.15);
    audio.play(SfxKind::TimeResumeBoom, 0.0, -1.0);
    camera.add_shake(if stacked_hits > 0 { 0.52 } else { 0.30 });
    camera.add_fov_punch(8.0);

    let chaos_mult = ferret.gear.chaos_score_mult();
    if stacked_hits > 0 || prop_bursts > 0 || !npc_hits.is_empty() {
        let shatter_pts = scale_chaos_points(
            140 + stacked_hits.saturating_mul(55) + (prop_bursts as u32 * 30),
            chaos_mult,
        );
        chaos.award_stunt("TIME SHATTER!", shatter_pts, Some(nearest_landmark));
        award_npc_hits(&npc_hits, chaos_mult, chaos, activities, audio);
        if prop_bursts > 0 {
            activities.on_prop_impact(prop_bursts as u32);
        }
    }
}

/// Trigger the player's currently bound `[V]` wearable ability across all 150 wearables.
///
/// Returns `Some(activation)` when off cooldown (or toggleable early) and executed, or `None` if
/// no wearable is equipped or the active ability is still cooling down.
#[allow(clippy::too_many_arguments)]
pub fn trigger_active_ability(
    ferret: &mut FerretAgent,
    props: &mut PropWorld,
    npcs: &mut NpcWorld,
    queue: &mut DeferredTimeStopQueue,
    chaos: &mut ChaosManager,
    activities: &mut ActivityTracker,
    audio: &mut AudioBank,
    camera: &mut OrbitCamera,
    vfx: &mut AbilityWorldVfx,
    map: &IslandMap,
    world_host: &Gd<Node3D>,
    nearest_landmark: LandmarkId,
) -> Option<AbilityActivation> {
    let active_kind = ferret.gear.active_ability_gear()?;
    if ferret.mounted_vehicle_idx.is_some() || ferret.is_ragdolled() {
        return None;
    }
    let fpos = ferret.pos();
    let fwd = ferret.forward();
    let activation = ferret.ability_state.try_trigger(
        active_kind,
        [fpos.x, fpos.y, fpos.z],
        [fwd.x, fwd.y, fwd.z],
    )?;

    let chaos_mult = ferret.gear.chaos_score_mult();
    let base_pts = scale_chaos_points(activation.chaos_points as u32, chaos_mult);
    let accent = Color::from_rgb(
        activation.accent_rgb[0],
        activation.accent_rgb[1],
        activation.accent_rgb[2],
    );
    let mut prop_hits = 0_usize;
    vfx.scratch_npc_hits.clear();
    let mut startled = 0_usize;
    let mut mp_blast: Option<([f32; 3], f32, f32)> = None;

    match activation.effect {
        AbilityEffectKind::PartyPopper {
            radius_m,
            impulse_power,
        } => {
            let center = fpos + Vector3::new(0.0, 0.5, 0.0);
            prop_hits =
                props.apply_radial_impulse_with_freeze(center, radius_m, impulse_power, queue);
            mp_blast = Some(([center.x, center.y, center.z], radius_m, impulse_power));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    radius_m * 0.58,
                    impulse_power * 0.8,
                    queue,
                ));
            startled = npcs.startle_in_radius(center, radius_m * 1.4);
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Red);
            vfx.juice
                .spawn_impact_shockwave(center, VFX_COLOR_SLOT_DISCO, radius_m, 0.48, false);
            vfx.juice
                .emit_confetti(center + Vector3::new(0.0, 0.5, 0.0), 34, 7.8);
            vfx.juice.spawn_light_flash(
                center + Vector3::new(0.0, 0.6, 0.0),
                Color::from_rgb(1.0, 0.86, 0.24),
                4.2,
                11.0,
                0.32,
            );
            ferret.spawn_burst(center + Vector3::new(0.0, 0.5, 0.0), 10, accent, 6.2, 0.14);
            audio.play(SfxKind::PlungerPop, 0.24, -3.0);
            audio.play(SfxKind::Dook, 0.14, -5.0);
            camera.add_shake(0.26);
            camera.add_fov_punch(4.5);
        }
        AbilityEffectKind::TurboCarve {
            speed_mult,
            burst_speed_mps,
            ..
        } => {
            ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
            let cur = ferret.live_velocity();
            let dash = compute_ferret_dash_vel(
                [cur.x, cur.y, cur.z],
                [fwd.x, fwd.y, fwd.z],
                burst_speed_mps,
                1.4,
            );
            apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
            prop_hits = props.apply_radial_impulse_with_freeze(fpos + fwd * 1.0, 3.5, 11.0, queue);
            let bc = fpos + fwd * 1.0;
            mp_blast = Some(([bc.x, bc.y, bc.z], 3.5, 11.0));
            vfx.trigger_ring(
                fpos + Vector3::new(0.0, 0.2, 0.0),
                4.2,
                RingPaletteSlot::Gold,
            );
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_GOLD, 0.34);
            vfx.juice.emit_directional(
                fpos + Vector3::new(0.0, 0.25, 0.0),
                -fwd,
                0.45,
                ParticleStyle::Spark,
                18,
                accent,
                10.5,
                0.14,
                2.4,
            );
            vfx.juice
                .spawn_light_flash(fpos + Vector3::new(0.0, 0.4, 0.0), accent, 3.4, 9.0, 0.26);
            ferret.spawn_burst(fpos + Vector3::new(0.0, 0.25, 0.0), 12, accent, 5.5, 0.13);
            audio.play(SfxKind::WindWhoosh, 0.20, -4.0);
            camera.add_shake(0.20);
            camera.add_fov_punch(8.5);
        }
        AbilityEffectKind::GrandSlamWhack {
            radius_m,
            impulse_power,
        } => {
            ferret.attack_timer = 0.45;
            let power = impulse_power * ferret.gear.attack_impulse_mult().min(2.4);
            let center = fpos + Vector3::new(0.0, 0.55, 0.0);
            prop_hits = props.apply_radial_impulse_with_freeze(center, radius_m, power, queue);
            mp_blast = Some(([center.x, center.y, center.z], radius_m, power));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    radius_m,
                    power * 0.9,
                    queue,
                ));
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Gold);
            vfx.juice
                .spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, radius_m, 0.48, true);
            vfx.juice
                .emit_burst(center, ParticleStyle::Spark, 20, accent, 8.2, 0.15, 2.5);
            vfx.juice.emit_burst(
                center,
                ParticleStyle::Smoke,
                10,
                Color::from_rgb(0.92, 0.88, 0.78),
                4.2,
                0.22,
                0.95,
            );
            vfx.juice.spawn_light_flash(center, accent, 4.4, 11.0, 0.30);
            vfx.juice.trigger_hitstop(0.04);
            ferret.spawn_burst(center, 14, accent, 6.5, 0.15);
            audio.play(SfxKind::LadleClang, -0.08, -2.0);
            camera.add_shake(0.38);
            camera.add_fov_punch(6.0);
        }
        AbilityEffectKind::WreckingRam {
            dash_speed_mps,
            ram_radius_m,
            ram_power,
            ..
        } => {
            ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(1.55);
            let cur = ferret.live_velocity();
            let dash = compute_ferret_dash_vel(
                [cur.x, cur.y, cur.z],
                [fwd.x, fwd.y, fwd.z],
                dash_speed_mps,
                1.2,
            );
            apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
            let hit_center = fpos + fwd * 1.3 + Vector3::new(0.0, 0.5, 0.0);
            prop_hits =
                props.apply_radial_impulse_with_freeze(hit_center, ram_radius_m, ram_power, queue);
            mp_blast = Some(([hit_center.x, hit_center.y, hit_center.z], ram_radius_m, ram_power));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    hit_center,
                    ram_radius_m,
                    ram_power * 0.85,
                    queue,
                ));
            vfx.trigger_ring(hit_center, ram_radius_m * 1.15, RingPaletteSlot::Gold);
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_GOLD, 0.32);
            vfx.juice.emit_directional(
                hit_center,
                -fwd,
                0.50,
                ParticleStyle::Spark,
                20,
                accent,
                11.0,
                0.15,
                2.5,
            );
            vfx.juice
                .spawn_light_flash(hit_center, accent, 4.0, 10.0, 0.28);
            ferret.spawn_burst(hit_center, 12, accent, 5.8, 0.14);
            audio.play(SfxKind::WoodCrash, -0.18, -2.5);
            camera.add_shake(0.34);
            camera.add_fov_punch(8.5);
        }
        AbilityEffectKind::ZeroGBubble {
            radius_m,
            lift_mps2,
            ..
        } => {
            let center = fpos;
            prop_hits = props.apply_zero_g_field(center, radius_m, lift_mps2, 0.08);
            let lifted_npcs = npcs.apply_zero_g_field(center, radius_m, lift_mps2, 0.08);
            if lifted_npcs > 0 {
                activities.on_ragdoll(lifted_npcs as u32);
            }
            if !ferret.is_ragdolled() {
                ferret.velocity.y = ferret.velocity.y.max(4.2);
            }
            let cyan = Color::from_rgb(0.24, 0.90, 1.0);
            vfx.trigger_ring(
                center + Vector3::new(0.0, 0.4, 0.0),
                radius_m,
                RingPaletteSlot::Cyan,
            );
            vfx.juice.spawn_impact_shockwave(
                center + Vector3::new(0.0, 0.4, 0.0),
                VFX_COLOR_SLOT_CYAN,
                radius_m,
                0.52,
                false,
            );
            vfx.juice.emit_burst(
                center + Vector3::new(0.0, 0.7, 0.0),
                ParticleStyle::FloatingGlow,
                24,
                cyan,
                4.8,
                0.16,
                2.4,
            );
            vfx.juice.spawn_light_flash(
                center + Vector3::new(0.0, 0.8, 0.0),
                cyan,
                4.0,
                12.0,
                0.36,
            );
            ferret.spawn_burst(center + Vector3::new(0.0, 0.8, 0.0), 14, accent, 4.6, 0.15);
            audio.play(SfxKind::MagnetHum, 0.18, -3.5);
            camera.add_shake(0.22);
            camera.add_fov_punch(4.0);
        }
        AbilityEffectKind::FizzBoost {
            launch_vel_mps,
            blast_radius_m,
            blast_power,
            fuel_refill,
        } => {
            ferret.jetpack_fuel = (ferret.jetpack_fuel + fuel_refill).min(1.0);
            ferret.on_gag_launch(arr_to_vec3(launch_vel_mps));
            let center = fpos + Vector3::new(0.0, 0.35, 0.0);
            prop_hits =
                props.apply_radial_impulse_with_freeze(center, blast_radius_m, blast_power, queue);
            mp_blast = Some(([center.x, center.y, center.z], blast_radius_m, blast_power));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    blast_radius_m * 0.85,
                    blast_power * 0.85,
                    queue,
                ));
            vfx.trigger_ring(center, blast_radius_m, RingPaletteSlot::Red);
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_RED, 0.34);
            vfx.juice.emit_directional(
                center,
                Vector3::DOWN,
                0.65,
                ParticleStyle::Splash,
                22,
                Color::from_rgb(0.98, 0.94, 0.86),
                9.5,
                0.18,
                1.6,
            );
            vfx.juice.emit_directional(
                center,
                Vector3::DOWN,
                0.50,
                ParticleStyle::Spark,
                14,
                accent,
                10.5,
                0.14,
                2.5,
            );
            vfx.juice.spawn_light_flash(center, accent, 4.4, 11.0, 0.32);
            ferret.spawn_burst(center, 14, Color::from_rgb(0.98, 0.95, 0.88), 6.2, 0.16);
            audio.play(SfxKind::CannonBoom, 0.22, -3.0);
            audio.play(SfxKind::Splash, 0.15, -6.0);
            camera.add_shake(0.35);
            camera.add_fov_punch(8.5);
        }
        AbilityEffectKind::BroadsideBarrage {
            range_m,
            half_angle_cos,
            power,
            up_lift,
        } => {
            let origin = fpos + Vector3::new(0.0, 0.55, 0.0);
            let lift_bias = cone_up_lift_bias(up_lift, power);
            prop_hits = props.apply_cone_impulse_with_freeze(
                origin,
                fwd,
                range_m,
                half_angle_cos,
                power,
                lift_bias,
                queue,
            );
            vfx.scratch_npc_hits
                .extend(npcs.apply_cone_ragdoll_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    power * 0.90,
                    queue,
                ));
            let fire_gold = Color::from_rgb(0.98, 0.72, 0.25);
            vfx.trigger_cannonballs(fpos, fwd);
            vfx.trigger_ring(origin + fwd * 1.4, 5.5, RingPaletteSlot::Warm);
            vfx.juice.emit_directional(
                origin + fwd * 1.1,
                fwd,
                0.52,
                ParticleStyle::Spark,
                24,
                fire_gold,
                13.5,
                0.16,
                2.8,
            );
            vfx.juice.emit_directional(
                origin + fwd * 1.1,
                fwd,
                0.58,
                ParticleStyle::Smoke,
                14,
                Color::from_rgb(0.86, 0.84, 0.80),
                7.5,
                0.26,
                0.95,
            );
            vfx.juice
                .spawn_light_flash(origin + fwd * 1.2, fire_gold, 5.2, 13.0, 0.36);
            vfx.juice.trigger_hitstop(0.04);
            ferret.spawn_burst(origin + fwd * 1.1, 14, fire_gold, 6.8, 0.16);
            audio.play(SfxKind::CannonBoom, -0.06, -1.5);
            camera.add_shake(0.48);
            camera.add_fov_punch(7.0);
        }
        AbilityEffectKind::ArcaneBlink {
            blink_dist_m,
            vortex_radius_m,
            vortex_power,
        } => {
            let ray_origin = fpos + Vector3::new(0.0, 0.55, 0.0);
            let obstacle_dist = vfx
                .raycast_world_dist(world_host, ray_origin, fwd, blink_dist_m)
                .map(|(d, _)| d);
            let raw_dest = compute_blink_destination(
                [fpos.x, fpos.y, fpos.z],
                [fwd.x, fwd.y, fwd.z],
                blink_dist_m,
                obstacle_dist,
            );
            let ground_y = map.height(raw_dest[0], raw_dest[2]).max(0.0) + 0.25;
            let dest = Vector3::new(raw_dest[0], raw_dest[1].max(ground_y), raw_dest[2]);
            let purple = Color::from_rgb(0.84, 0.56, 1.0);

            // Departure arcane vortex + afterimage ghost.
            prop_hits +=
                props.apply_radial_impulse_with_freeze(fpos, vortex_radius_m, vortex_power, queue);
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    fpos,
                    vortex_radius_m,
                    vortex_power * 0.85,
                    queue,
                ));
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_PURPLE, 0.36);
            vfx.juice.emit_burst(
                fpos + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::FloatingGlow,
                22,
                purple,
                5.8,
                0.15,
                2.6,
            );
            ferret.spawn_burst(fpos + Vector3::new(0.0, 0.6, 0.0), 12, accent, 5.2, 0.15);

            // Blink ferret safely to arrival destination.
            if ferret.is_ragdolled() {
                ferret.recover_from_ragdoll();
            }
            if ferret.body.is_instance_valid()
                && ferret.body.is_inside_tree()
                && dest.is_finite()
            {
                ferret.body.set_global_position(dest);
                let arrival_vel = fwd * 6.5 + Vector3::new(0.0, 3.2, 0.0);
                ferret.velocity = arrival_vel;
                ferret.body.set_velocity(arrival_vel);
            }

            // Arrival arcane vortex.
            prop_hits +=
                props.apply_radial_impulse_with_freeze(dest, vortex_radius_m, vortex_power, queue);
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    dest,
                    vortex_radius_m,
                    vortex_power * 0.85,
                    queue,
                ));
            vfx.trigger_ring(
                dest + Vector3::new(0.0, 0.45, 0.0),
                vortex_radius_m,
                RingPaletteSlot::Purple,
            );
            vfx.juice.spawn_impact_shockwave(
                dest + Vector3::new(0.0, 0.4, 0.0),
                VFX_COLOR_SLOT_PURPLE,
                vortex_radius_m,
                0.46,
                true,
            );
            vfx.juice.emit_burst(
                dest + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::FloatingGlow,
                24,
                purple,
                6.4,
                0.16,
                2.7,
            );
            vfx.juice.spawn_light_flash(
                dest + Vector3::new(0.0, 0.7, 0.0),
                purple,
                4.8,
                12.0,
                0.34,
            );
            ferret.spawn_burst(dest + Vector3::new(0.0, 0.6, 0.0), 14, purple, 5.8, 0.15);
            audio.play(SfxKind::MagicChime, 0.0, -2.5);
            camera.add_shake(0.28);
            camera.add_fov_punch(8.0);
        }
        AbilityEffectKind::RoyalEdict {
            radius_m,
            panic_power,
        } => {
            let center = fpos + Vector3::new(0.0, 0.5, 0.0);
            startled = npcs.startle_in_radius(center, radius_m * 1.45);
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    radius_m * 0.68,
                    panic_power,
                    queue,
                ));
            prop_hits =
                props.apply_radial_impulse_with_freeze(center, radius_m * 0.78, panic_power, queue);
            mp_blast = Some(([center.x, center.y, center.z], radius_m * 0.78, panic_power));
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Gold);
            vfx.juice
                .spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, radius_m, 0.52, true);
            vfx.juice
                .emit_confetti(center + Vector3::new(0.0, 0.7, 0.0), 26, 7.2);
            vfx.juice.spawn_light_flash(center, accent, 4.8, 12.0, 0.36);
            ferret.spawn_burst(center + Vector3::new(0.0, 0.6, 0.0), 16, accent, 6.4, 0.16);
            audio.play(SfxKind::LandmarkFanfare, 0.10, -2.5);
            audio.play(SfxKind::MagicChime, -0.10, -5.0);
            camera.add_shake(0.34);
            camera.add_fov_punch(5.5);
        }
        AbilityEffectKind::CyclopsZapper {
            range_m,
            radius_m,
            power,
            ..
        } => {
            let origin = fpos + Vector3::new(0.0, 0.48, 0.0);
            let ruby = Color::from_rgb(1.0, 0.16, 0.24);
            prop_hits =
                props.apply_beam_impulse_with_freeze(origin, fwd, range_m, radius_m, power, queue);
            vfx.scratch_npc_hits
                .extend(npcs.apply_beam_ragdoll_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    radius_m,
                    power * 0.92,
                    queue,
                ));
            vfx.update_laser_visual(true, origin, fwd, range_m);
            vfx.juice.emit_directional(
                origin + fwd * 0.7,
                fwd,
                0.22,
                ParticleStyle::Spark,
                18,
                ruby,
                14.0,
                0.14,
                2.8,
            );
            vfx.juice
                .spawn_light_flash(origin + fwd * 1.4, ruby, 4.2, 10.0, 0.28);
            ferret.spawn_burst(origin + fwd * 0.8, 10, accent, 5.5, 0.13);
            audio.play(SfxKind::LaserZap, 0.0, -2.0);
            camera.add_shake(0.32);
            camera.add_fov_punch(3.5);
        }
        AbilityEffectKind::HypnoDook {
            radius_m,
            pull_speed_mps,
            orbit_speed_mps,
        } => {
            ferret.dook_timer = 0.75;
            activities.on_dook_burst();
            let center = fpos + Vector3::new(0.0, 0.5, 0.0);
            prop_hits = props.apply_magnet_vortex(
                center,
                radius_m,
                pull_speed_mps * 2.2,
                orbit_speed_mps * 1.4,
                0.10,
            );
            let pulled_npcs = npcs.apply_magnet_pull(
                center,
                radius_m,
                pull_speed_mps * 1.8,
                orbit_speed_mps,
                0.10,
            );
            if pulled_npcs > 0 {
                activities.on_ragdoll(pulled_npcs as u32);
            }
            startled = npcs.startle_in_radius(center, radius_m * 1.35);
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Purple);
            vfx.juice.emit_burst(
                center + Vector3::new(0.0, 0.5, 0.0),
                ParticleStyle::FloatingGlow,
                22,
                accent,
                5.2,
                0.15,
                2.4,
            );
            vfx.juice.spawn_light_flash(center, accent, 3.6, 10.0, 0.30);
            ferret.spawn_burst(center + Vector3::new(0.0, 0.5, 0.0), 14, accent, 4.8, 0.14);
            audio.play(SfxKind::Dook, -0.10, -2.5);
            audio.play(SfxKind::BoingSpring, 0.22, -5.5);
            camera.add_shake(0.24);
            camera.add_fov_punch(4.0);
        }
        AbilityEffectKind::TidalGeyser {
            radius_m,
            ferret_launch_y_mps,
            prop_power,
        } => {
            let cur = ferret.live_velocity();
            let launch = Vector3::new(
                cur.x * 0.75 + fwd.x * 4.5,
                ferret_launch_y_mps,
                cur.z * 0.75 + fwd.z * 4.5,
            );
            ferret.on_gag_launch(launch);
            let center = fpos + Vector3::new(0.0, 0.3, 0.0);
            let aqua = Color::from_rgb(0.45, 0.94, 1.0);
            prop_hits = props.apply_radial_impulse_with_freeze(center, radius_m, prop_power, queue);
            mp_blast = Some(([center.x, center.y, center.z], radius_m, prop_power));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    radius_m,
                    prop_power * 0.85,
                    queue,
                ));
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Cyan);
            vfx.juice
                .spawn_impact_shockwave(center, VFX_COLOR_SLOT_CYAN, radius_m, 0.50, true);
            vfx.juice
                .emit_burst(center, ParticleStyle::Splash, 28, aqua, 9.2, 0.18, 1.9);
            vfx.juice.spawn_light_flash(center, aqua, 3.8, 10.0, 0.30);
            ferret.spawn_burst(center, 16, accent, 6.8, 0.16);
            audio.play(SfxKind::Splash, -0.08, -2.0);
            camera.add_shake(0.32);
            camera.add_fov_punch(6.0);
        }
        AbilityEffectKind::MegaBounce {
            radius_m,
            ferret_bounce_y_mps,
            prop_power,
        } => {
            let cur = ferret.live_velocity();
            let bounce = Vector3::new(
                cur.x + fwd.x * 5.0,
                ferret_bounce_y_mps,
                cur.z + fwd.z * 5.0,
            );
            ferret.on_gag_launch(bounce);
            let center = fpos + Vector3::new(0.0, 0.35, 0.0);
            prop_hits = props.apply_radial_impulse_with_freeze(center, radius_m, prop_power, queue);
            mp_blast = Some(([center.x, center.y, center.z], radius_m, prop_power));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    radius_m,
                    prop_power * 0.88,
                    queue,
                ));
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Gold);
            vfx.juice
                .spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, radius_m, 0.45, false);
            vfx.juice
                .emit_burst(center, ParticleStyle::Spark, 18, accent, 7.2, 0.15, 2.2);
            vfx.juice.spawn_light_flash(center, accent, 3.6, 9.5, 0.28);
            ferret.spawn_burst(center, 14, accent, 5.8, 0.15);
            audio.play(SfxKind::BoingSpring, 0.08, -2.5);
            camera.add_shake(0.28);
            camera.add_fov_punch(5.5);
        }
        AbilityEffectKind::FerretSingularity {
            radius_m,
            pull_speed_mps,
            orbit_speed_mps,
            ..
        } => {
            let center = fpos + Vector3::new(0.0, 0.4, 0.0);
            prop_hits =
                props.apply_magnet_vortex(center, radius_m, pull_speed_mps, orbit_speed_mps, 0.08);
            let pulled_npcs =
                npcs.apply_magnet_pull(center, radius_m, pull_speed_mps, orbit_speed_mps, 0.08);
            if pulled_npcs > 0 {
                activities.on_ragdoll(pulled_npcs as u32);
            }
            vfx.trigger_ring(center, radius_m * 0.85, RingPaletteSlot::Cyan);
            vfx.juice.emit_burst(
                center + Vector3::new(0.0, 0.5, 0.0),
                ParticleStyle::FloatingGlow,
                20,
                accent,
                5.4,
                0.15,
                2.4,
            );
            vfx.juice.spawn_light_flash(center, accent, 3.8, 11.0, 0.30);
            ferret.spawn_burst(center + Vector3::new(0.0, 0.5, 0.0), 14, accent, 5.0, 0.14);
            audio.play(SfxKind::MagnetHum, 0.0, -2.5);
            camera.add_shake(0.24);
            camera.add_fov_punch(3.5);
        }
        AbilityEffectKind::ThermalSoar {
            launch_vel_mps,
            gust_radius_m,
            gust_power,
        } => {
            ferret.on_gag_launch(arr_to_vec3(launch_vel_mps));
            let center = fpos + Vector3::new(0.0, 0.35, 0.0);
            prop_hits =
                props.apply_radial_impulse_with_freeze(center, gust_radius_m, gust_power, queue);
            startled = npcs.startle_in_radius(center, gust_radius_m * 1.45);
            vfx.trigger_ring(center, gust_radius_m, RingPaletteSlot::Warm);
            vfx.juice.emit_burst(
                center,
                ParticleStyle::Smoke,
                14,
                Color::from_rgb(0.96, 0.94, 0.88),
                5.2,
                0.22,
                1.0,
            );
            vfx.juice.spawn_light_flash(center, accent, 3.2, 9.0, 0.28);
            ferret.spawn_burst(center, 12, accent, 5.4, 0.14);
            audio.play(SfxKind::WindWhoosh, 0.10, -2.5);
            camera.add_shake(0.22);
            camera.add_fov_punch(5.0);
        }
        AbilityEffectKind::PogoSlam { vault_y_mps, .. } => {
            let cur = ferret.live_velocity();
            let vault = Vector3::new(cur.x + fwd.x * 4.5, vault_y_mps, cur.z + fwd.z * 4.5);
            ferret.on_gag_launch(vault);
            vfx.trigger_ring(
                fpos + Vector3::new(0.0, 0.15, 0.0),
                3.6,
                RingPaletteSlot::Red,
            );
            vfx.juice.emit_burst(
                fpos + Vector3::new(0.0, 0.25, 0.0),
                ParticleStyle::Spark,
                14,
                accent,
                6.4,
                0.14,
                2.2,
            );
            ferret.spawn_burst(fpos + Vector3::new(0.0, 0.25, 0.0), 10, accent, 5.2, 0.14);
            audio.play(SfxKind::BoingSpring, -0.08, -2.5);
            camera.add_shake(0.20);
            camera.add_fov_punch(4.5);
        }
        AbilityEffectKind::HydroDash {
            dash_speed_mps,
            splash_radius_m,
            splash_power,
            ..
        } => {
            ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(1.65);
            let cur = ferret.live_velocity();
            let dash = compute_ferret_dash_vel(
                [cur.x, cur.y, cur.z],
                [fwd.x, fwd.y, fwd.z],
                dash_speed_mps,
                1.4,
            );
            apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
            let center = fpos + fwd * 1.0 + Vector3::new(0.0, 0.4, 0.0);
            let aqua = Color::from_rgb(0.26, 0.92, 1.0);
            prop_hits = props.apply_radial_impulse_with_freeze(
                center,
                splash_radius_m,
                splash_power,
                queue,
            );
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    splash_radius_m,
                    splash_power * 0.8,
                    queue,
                ));
            vfx.trigger_ring(center, splash_radius_m, RingPaletteSlot::Blue);
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.34);
            vfx.juice.emit_directional(
                center,
                -fwd,
                0.52,
                ParticleStyle::Splash,
                22,
                aqua,
                10.0,
                0.16,
                1.9,
            );
            vfx.juice.spawn_light_flash(center, aqua, 3.6, 9.5, 0.28);
            ferret.spawn_burst(center, 12, accent, 5.8, 0.14);
            audio.play(SfxKind::Splash, 0.18, -3.0);
            camera.add_shake(0.24);
            camera.add_fov_punch(8.5);
        }
        AbilityEffectKind::GaleForce {
            range_m,
            half_angle_cos,
            power,
            up_lift,
            ..
        } => {
            let origin = fpos + Vector3::new(0.0, 0.48, 0.0);
            let wind_col = Color::from_rgb(0.92, 0.97, 1.0);
            let lift_bias = cone_up_lift_bias(up_lift, power);
            prop_hits = props.apply_cone_impulse_with_freeze(
                origin,
                fwd,
                range_m,
                half_angle_cos,
                power * 0.55,
                lift_bias,
                queue,
            );
            vfx.scratch_npc_hits
                .extend(npcs.apply_cone_ragdoll_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    power * 0.72,
                    queue,
                ));
            vfx.juice.emit_directional(
                origin + fwd * 0.8,
                fwd,
                0.44,
                ParticleStyle::Smoke,
                16,
                wind_col,
                14.0,
                0.22,
                1.0,
            );
            vfx.juice
                .spawn_light_flash(origin + fwd * 1.2, wind_col, 2.6, 7.5, 0.24);
            ferret.spawn_burst(origin + fwd * 1.2, 10, accent, 6.2, 0.13);
            audio.play(SfxKind::WindWhoosh, -0.05, -2.5);
            camera.add_shake(0.16);
            camera.add_fov_punch(3.2);
        }
        AbilityEffectKind::HonkShockwave {
            range_m,
            half_angle_cos,
            power,
            up_lift,
        } => {
            ferret.dook_timer = 0.55;
            activities.on_dook_burst();
            let origin = fpos + Vector3::new(0.0, 0.5, 0.0);
            let gold = Color::from_rgb(1.0, 0.86, 0.22);
            let lift_bias = cone_up_lift_bias(up_lift, power);
            prop_hits = props.apply_cone_impulse_with_freeze(
                origin,
                fwd,
                range_m,
                half_angle_cos,
                power,
                lift_bias,
                queue,
            );
            vfx.scratch_npc_hits
                .extend(npcs.apply_cone_ragdoll_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    power * 0.92,
                    queue,
                ));
            startled = npcs.startle_in_radius(origin, range_m * 1.15);
            vfx.trigger_tuba_cone(origin + fwd * 0.6, fwd, range_m * 0.78);
            vfx.trigger_ring(origin + fwd * 1.5, range_m * 0.65, RingPaletteSlot::Gold);
            vfx.juice.spawn_impact_shockwave(
                origin + fwd * 1.5,
                VFX_COLOR_SLOT_GOLD,
                range_m * 0.65,
                0.46,
                false,
            );
            vfx.juice.emit_directional(
                origin + fwd * 0.9,
                fwd,
                0.45,
                ParticleStyle::Spark,
                22,
                gold,
                15.0,
                0.16,
                2.5,
            );
            vfx.juice
                .spawn_light_flash(origin + fwd * 1.5, gold, 4.5, 11.0, 0.32);
            ferret.spawn_burst(origin + fwd * 1.2, 14, accent, 6.4, 0.15);
            audio.play(SfxKind::TubaHonk, 0.0, -1.5);
            camera.add_shake(0.42);
            camera.add_fov_punch(5.0);
        }
        AbilityEffectKind::PlungerYoink {
            range_m,
            pull_speed_mps,
            self_zip_speed_mps,
            ..
        } => {
            let origin = fpos + Vector3::new(0.0, 0.5, 0.0);
            if let Some(hit_pos) = props.yank_nearest_in_cone(origin, fwd, range_m, pull_speed_mps)
            {
                prop_hits = 1;
                ferret
                    .ability_state
                    .set_plunger_target([hit_pos.x, hit_pos.y, hit_pos.z]);
                vfx.juice
                    .emit_burst(hit_pos, ParticleStyle::Spark, 14, accent, 6.2, 0.14, 2.0);
                ferret.spawn_burst(hit_pos, 10, accent, 5.0, 0.14);
            } else if let Some((hit_pos, lm_opt, is_chicken)) =
                npcs.yank_nearest_in_cone(origin, fwd, range_m, pull_speed_mps)
            {
                vfx.scratch_npc_hits.push((lm_opt, is_chicken));
                ferret
                    .ability_state
                    .set_plunger_target([hit_pos.x, hit_pos.y, hit_pos.z]);
                vfx.juice
                    .emit_burst(hit_pos, ParticleStyle::Spark, 14, accent, 6.2, 0.14, 2.0);
                ferret.spawn_burst(hit_pos, 10, accent, 5.2, 0.14);
            } else {
                // No loose target in cone: grapple-zip the ferret toward solid geometry or open air ahead!
                let target = vfx
                    .raycast_world_dist(world_host, origin, fwd, range_m)
                    .map(|(_, hp)| hp)
                    .unwrap_or(origin + fwd * (range_m * 0.55) + Vector3::new(0.0, 1.2, 0.0));
                ferret
                    .ability_state
                    .set_plunger_target([target.x, target.y, target.z]);
                let zip_vel = compute_plunger_tether_vel(
                    [origin.x, origin.y, origin.z],
                    [target.x, target.y, target.z],
                    self_zip_speed_mps,
                    true,
                );
                ferret.on_gag_launch(arr_to_vec3(zip_vel));
                vfx.juice
                    .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_RED, 0.30);
                vfx.juice
                    .emit_burst(target, ParticleStyle::Spark, 14, accent, 6.0, 0.14, 2.0);
                ferret.spawn_burst(target, 10, accent, 4.8, 0.14);
                camera.add_fov_punch(6.0);
            }
            audio.play(SfxKind::PlungerPop, 0.0, -2.0);
            camera.add_shake(0.24);
        }
        AbilityEffectKind::BulletTime { time_scale, .. } => {
            if props.is_time_frozen() || npcs.is_time_frozen() {
                release_time_stop(
                    ferret,
                    props,
                    npcs,
                    queue,
                    chaos,
                    activities,
                    audio,
                    camera,
                    vfx,
                    nearest_landmark,
                );
            }
            props.set_time_scale(time_scale);
            npcs.set_time_scale(time_scale);
            let center = fpos + Vector3::new(0.0, 0.5, 0.0);
            let cyan = Color::from_rgb(0.32, 0.94, 1.0);
            vfx.trigger_ring(center, 11.5, RingPaletteSlot::Cyan);
            vfx.juice.trigger_time_ripple();
            vfx.juice.emit_burst(
                center,
                ParticleStyle::FloatingGlow,
                24,
                cyan,
                5.5,
                0.16,
                2.4,
            );
            vfx.juice.spawn_light_flash(center, cyan, 4.2, 12.0, 0.35);
            ferret.spawn_burst(center, 14, accent, 5.0, 0.14);
            audio.play(SfxKind::TimeSlowDown, 0.0, -1.5);
            camera.add_shake(0.22);
            camera.add_fov_punch(-4.5);
        }
        AbilityEffectKind::TimeSlowEndEarly => {
            props.set_time_scale(1.0);
            npcs.set_time_scale(1.0);
            let center = fpos + Vector3::new(0.0, 0.5, 0.0);
            let cyan = Color::from_rgb(0.42, 0.94, 1.0);
            vfx.trigger_ring(center, 8.0, RingPaletteSlot::Cyan);
            vfx.juice.trigger_time_ripple();
            vfx.juice.emit_burst(
                center,
                ParticleStyle::FloatingGlow,
                18,
                cyan,
                6.2,
                0.14,
                2.2,
            );
            vfx.juice.spawn_light_flash(center, cyan, 3.2, 10.0, 0.26);
            ferret.spawn_burst(center, 10, cyan, 5.2, 0.13);
            audio.play(SfxKind::TimeResumeBoom, 0.25, -4.5);
            camera.add_shake(0.14);
            camera.add_fov_punch(4.5);
        }
        AbilityEffectKind::TimeFreeze { .. } => {
            props.set_time_scale(1.0);
            npcs.set_time_scale(1.0);
            props.set_time_frozen(true, queue);
            npcs.set_time_frozen(true, queue);
            let center = fpos + Vector3::new(0.0, 0.55, 0.0);
            let violet = Color::from_rgb(0.80, 0.46, 1.0);
            vfx.trigger_freeze_shatter(center);
            vfx.trigger_ring(center, 13.5, RingPaletteSlot::Purple);
            vfx.juice.trigger_time_ripple();
            vfx.juice.emit_burst(
                center,
                ParticleStyle::FloatingGlow,
                28,
                violet,
                5.8,
                0.16,
                2.5,
            );
            vfx.juice.spawn_light_flash(center, violet, 4.6, 13.0, 0.38);
            ferret.spawn_burst(center, 14, violet, 5.4, 0.15);
            ferret.spawn_burst(center, 10, Color::from_rgb(1.0, 0.88, 0.28), 4.6, 0.13);
            audio.play(SfxKind::TimeStopTick, 0.0, -1.0);
            camera.add_shake(0.36);
            camera.add_fov_punch(-4.5);
        }
        AbilityEffectKind::TimeResumeEarly => {
            release_time_stop(
                ferret,
                props,
                npcs,
                queue,
                chaos,
                activities,
                audio,
                camera,
                vfx,
                nearest_landmark,
            );
        }
        AbilityEffectKind::SplatienLaunch {
            launch_speed_mps,
            blast_radius_m,
            blast_power_mps,
            ..
        } => {
            if let Some(splatiens) = vfx.ensure_splatiens() {
                splatiens.launch(fpos, fwd, launch_speed_mps, blast_radius_m, blast_power_mps);
            }
            let muzzle = fpos + fwd * 0.75 + Vector3::new(0.0, 0.52, 0.0);
            vfx.juice.emit_directional(
                muzzle,
                fwd,
                0.35,
                ParticleStyle::Splash,
                10,
                Color::from_rgb(0.42, 1.0, 0.34),
                8.5,
                0.13,
                2.0,
            );
            ferret.spawn_burst(muzzle, 8, accent, 4.4, 0.12);
            audio.play(SfxKind::SplatienSplat, 0.18, -3.5);
            camera.add_shake(0.14);
        }
        AbilityEffectKind::SkyrocketSalvo {
            speed_mps,
            blast_radius_m,
            blast_power_mps,
            ..
        } => {
            if let Some(fireworks) = vfx.ensure_fireworks() {
                fireworks.launch_salvo(fpos, fwd, speed_mps, blast_radius_m, blast_power_mps);
            }
            if !ferret.is_ragdolled() {
                ferret.velocity.y = ferret.velocity.y.max(3.6);
            }
            let muzzle = fpos + fwd * 0.65 + Vector3::new(0.0, 0.55, 0.0);
            let gold = Color::from_rgb(1.0, 0.84, 0.24);
            vfx.juice.emit_directional(
                muzzle,
                fwd,
                0.45,
                ParticleStyle::Spark,
                18,
                gold,
                11.0,
                0.14,
                2.6,
            );
            vfx.juice.spawn_light_flash(muzzle, gold, 3.8, 9.5, 0.26);
            ferret.spawn_burst(muzzle, 14, gold, 5.8, 0.14);
            audio.play(SfxKind::FireworkWhistle, 0.0, -2.0);
            camera.add_shake(0.28);
            camera.add_fov_punch(4.5);
        }
        AbilityEffectKind::FunkyFever {
            duration_secs,
            radius_m,
            ..
        } => {
            let center = fpos + Vector3::new(0.0, 0.35, 0.0);
            let dancers = npcs.trigger_disco_in_radius(center, radius_m, duration_secs);
            startled = dancers;
            prop_hits = hop_disco_props(props, center, radius_m, 0.0);
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Warm);
            vfx.juice
                .emit_confetti(center + Vector3::new(0.0, 1.4, 0.0), 30, 7.2);
            vfx.juice.spawn_light_flash(
                center + Vector3::new(0.0, 1.6, 0.0),
                Color::from_rgb(1.0, 0.42, 0.92),
                4.4,
                12.0,
                0.35,
            );
            ferret.spawn_burst(center + Vector3::new(0.0, 1.4, 0.0), 14, accent, 5.6, 0.14);
            audio.play(SfxKind::DiscoGroove, 0.0, -1.5);
            camera.add_shake(0.24);
            camera.add_fov_punch(4.5);
        }
        AbilityEffectKind::SlipNSlide {
            trigger_radius_m,
            slip_power_mps,
            ferret_hop_vel_mps,
            ..
        } => {
            if let Some(bananas) = vfx.ensure_bananas() {
                bananas.drop_peels(fpos, fwd, map, trigger_radius_m, slip_power_mps);
            }
            apply_ferret_velocity(ferret, arr_to_vec3(ferret_hop_vel_mps), false);
            let yellow = Color::from_rgb(1.0, 0.90, 0.16);
            vfx.juice.emit_burst(
                fpos + Vector3::new(0.0, 0.25, 0.0),
                ParticleStyle::Spark,
                12,
                yellow,
                5.4,
                0.13,
                1.9,
            );
            ferret.spawn_burst(fpos + Vector3::new(0.0, 0.25, 0.0), 12, yellow, 4.8, 0.13);
            audio.play(SfxKind::SlipWhistle, 0.08, -2.5);
            camera.add_shake(0.16);
        }
        AbilityEffectKind::FerretStrike {
            roll_speed_mps,
            strike_radius_m,
            strike_power_mps,
            ..
        } => {
            ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(1.70);
            let cur = ferret.live_velocity();
            let dash = compute_ferret_dash_vel(
                [cur.x, cur.y, cur.z],
                [fwd.x, fwd.y, fwd.z],
                roll_speed_mps,
                1.0,
            );
            apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
            let hit_center = fpos + fwd * 1.2 + Vector3::new(0.0, 0.45, 0.0);
            prop_hits = props.apply_radial_impulse_with_freeze(
                hit_center,
                strike_radius_m,
                strike_power_mps,
                queue,
            );
            mp_blast = Some(([hit_center.x, hit_center.y, hit_center.z], strike_radius_m, strike_power_mps));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    hit_center,
                    strike_radius_m,
                    strike_power_mps * 0.92,
                    queue,
                ));
            vfx.trigger_ring(hit_center, strike_radius_m * 1.4, RingPaletteSlot::Gold);
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_RED, 0.34);
            vfx.juice
                .emit_burst(hit_center, ParticleStyle::Spark, 18, accent, 8.2, 0.15, 2.4);
            vfx.juice
                .spawn_light_flash(hit_center, accent, 4.0, 10.0, 0.28);
            ferret.spawn_burst(hit_center, 14, accent, 6.2, 0.15);
            audio.play(SfxKind::BowlingStrike, 0.0, -1.5);
            camera.add_shake(0.38);
            camera.add_fov_punch(7.5);
        }
        AbilityEffectKind::StompQuake {
            radius_m,
            lift_vel_mps,
            ..
        } => {
            let center = fpos + Vector3::new(0.0, 0.35, 0.0);
            if !ferret.is_ragdolled() {
                ferret.velocity.y = ferret.velocity.y.max(6.2);
            }
            prop_hits = props.apply_radial_impulse_with_freeze(
                center,
                radius_m,
                lift_vel_mps * 1.25,
                queue,
            );
            mp_blast = Some(([center.x, center.y, center.z], radius_m, lift_vel_mps * 1.25));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    radius_m,
                    lift_vel_mps * 1.15,
                    queue,
                ));
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Purple);
            vfx.juice
                .spawn_impact_shockwave(center, VFX_COLOR_SLOT_PURPLE, radius_m, 0.48, false);
            vfx.juice.emit_burst(
                center,
                ParticleStyle::FloatingGlow,
                20,
                accent,
                6.2,
                0.16,
                2.4,
            );
            vfx.juice.spawn_light_flash(center, accent, 4.2, 11.0, 0.32);
            ferret.spawn_burst(center, 16, accent, 5.8, 0.16);
            audio.play(SfxKind::MagnetHum, -0.15, -2.0);
            camera.add_shake(0.32);
            camera.add_fov_punch(5.5);
        }
        AbilityEffectKind::ShrinkyZapper {
            range_m,
            radius_m,
            target_scale,
            shrink_duration_secs,
            ..
        } => {
            let origin = fpos + Vector3::new(0.0, 0.48, 0.0);
            let emerald = Color::from_rgb(0.24, 0.98, 0.68);
            prop_hits = props.shrink_in_beam(
                origin,
                fwd,
                range_m,
                radius_m,
                target_scale,
                shrink_duration_secs,
            );
            let shrunk_npcs = npcs.shrink_in_beam(
                origin,
                fwd,
                range_m,
                radius_m,
                target_scale,
                shrink_duration_secs,
            );
            startled = shrunk_npcs;
            vfx.update_shrink_beam_visual(true, origin, fwd, range_m);
            vfx.juice.emit_directional(
                origin + fwd * 0.8,
                fwd,
                0.24,
                ParticleStyle::FloatingGlow,
                16,
                emerald,
                12.0,
                0.14,
                2.5,
            );
            vfx.juice
                .spawn_light_flash(origin + fwd * 1.4, emerald, 3.8, 9.5, 0.28);
            ferret.spawn_burst(origin + fwd * 0.9, 12, accent, 5.2, 0.13);
            audio.play(SfxKind::ShrinkZap, 0.0, -2.0);
            camera.add_shake(0.18);
            camera.add_fov_punch(3.5);
        }
        AbilityEffectKind::FerretTwister {
            radius_m,
            pull_speed_mps,
            swirl_speed_mps,
            lift_mps,
            ..
        } => {
            let center = fpos + Vector3::new(0.0, 0.4, 0.0);
            prop_hits = step_tornado_props(
                props,
                center,
                radius_m,
                pull_speed_mps,
                swirl_speed_mps,
                lift_mps,
                0.08,
            );
            let swirled_npcs =
                npcs.apply_magnet_pull(center, radius_m, pull_speed_mps, swirl_speed_mps, 0.08);
            if swirled_npcs > 0 {
                activities.on_ragdoll(swirled_npcs as u32);
            }
            vfx.trigger_ring(center, radius_m * 0.75, RingPaletteSlot::Cyan);
            vfx.juice.emit_burst(
                center + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Smoke,
                16,
                Color::from_rgb(0.86, 0.96, 1.0),
                6.2,
                0.22,
                1.0,
            );
            vfx.juice.spawn_light_flash(center, accent, 3.6, 10.0, 0.30);
            ferret.spawn_burst(center + Vector3::new(0.0, 0.6, 0.0), 16, accent, 6.2, 0.15);
            audio.play(SfxKind::WindWhoosh, -0.10, -1.5);
            camera.add_shake(0.28);
            camera.add_fov_punch(4.5);
        }
        AbilityEffectKind::KaijuGrowthSpurt {
            roar_radius_m,
            roar_power_mps,
            ..
        } => {
            let center = fpos + Vector3::new(0.0, 0.65, 0.0);
            let kaiju_lime = Color::from_rgb(0.45, 0.98, 0.36);
            prop_hits = props.apply_radial_impulse_with_freeze(
                center,
                roar_radius_m,
                roar_power_mps,
                queue,
            );
            mp_blast = Some(([center.x, center.y, center.z], roar_radius_m, roar_power_mps));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    roar_radius_m,
                    roar_power_mps * 0.90,
                    queue,
                ));
            startled = npcs.startle_in_radius(center, roar_radius_m * 1.45);
            vfx.trigger_ring(center, roar_radius_m, RingPaletteSlot::Gold);
            vfx.juice
                .spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, 9.5, 0.55, true);
            vfx.juice.emit_burst(
                center,
                ParticleStyle::Smoke,
                18,
                Color::from_rgb(0.90, 0.88, 0.78),
                5.8,
                0.26,
                0.95,
            );
            vfx.juice
                .emit_burst(center, ParticleStyle::Spark, 22, kaiju_lime, 8.6, 0.17, 2.5);
            vfx.juice
                .spawn_light_flash(center, kaiju_lime, 5.0, 14.0, 0.40);
            vfx.juice.trigger_hitstop(0.045);
            vfx.juice.trigger_screen_flash(0.48, [0.65, 1.0, 0.32]);
            ferret.spawn_burst(center, 18, accent, 7.2, 0.17);
            audio.play(SfxKind::KaijuRoar, 0.0, -1.0);
            camera.add_shake(0.50);
            camera.add_fov_punch(6.5);
        }
        AbilityEffectKind::InvisibleMimeWall {
            duration_secs,
            max_live,
            ..
        } => {
            vfx.pack2
                .place_mime_wall(fpos, fwd, duration_secs, max_live, map);
            let wall_center = fpos + fwd * 3.6 + Vector3::new(0.0, 1.2, 0.0);
            let glass_ice = Color::from_rgb(0.82, 0.96, 1.0);
            vfx.juice.emit_burst(
                wall_center,
                ParticleStyle::FloatingGlow,
                18,
                glass_ice,
                4.6,
                0.14,
                2.0,
            );
            vfx.juice
                .spawn_light_flash(wall_center, glass_ice, 2.8, 7.5, 0.26);
            ferret.spawn_burst(wall_center, 12, glass_ice, 4.8, 0.13);
            audio.play(SfxKind::MimeGlassBonk, 0.0, -2.5);
            camera.add_shake(0.16);
        }
        AbilityEffectKind::TelekineticLiftSlam {
            range_m,
            half_angle_cos,
            max_targets,
            slam_power_mps,
            ..
        } => {
            let origin = fpos + Vector3::new(0.0, 0.52, 0.0);
            let magenta = Color::from_rgb(0.92, 0.32, 1.0);
            let grabbed = vfx.pack2.start_psi_crane(
                origin,
                fwd,
                range_m,
                half_angle_cos,
                max_targets,
                slam_power_mps,
                props,
                npcs,
            );
            prop_hits = grabbed;
            vfx.trigger_ring(origin + fwd * 2.4, 5.2, RingPaletteSlot::Purple);
            vfx.juice.emit_directional(
                origin + fwd * 1.2,
                fwd,
                0.42,
                ParticleStyle::FloatingGlow,
                20,
                magenta,
                10.5,
                0.15,
                2.5,
            );
            vfx.juice
                .spawn_light_flash(origin + fwd * 2.0, magenta, 4.0, 10.5, 0.30);
            ferret.spawn_burst(origin + fwd * 1.5, 14, accent, 5.4, 0.14);
            audio.play(SfxKind::PsiHum, 0.0, -2.0);
            camera.add_shake(0.24);
            camera.add_fov_punch(4.0);
        }
        AbilityEffectKind::PsiCraneSlamEarly { slam_power_mps } => {
            let slammed = vfx.pack2.slam_psi_crane(
                fpos,
                fwd,
                Some(slam_power_mps),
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
            prop_hits = slammed;
            let slam_pos = fpos + fwd * 4.5 + Vector3::new(0.0, 0.5, 0.0);
            let magenta = Color::from_rgb(0.92, 0.32, 1.0);
            vfx.juice
                .spawn_impact_shockwave(slam_pos, VFX_COLOR_SLOT_PURPLE, 7.5, 0.50, true);
            vfx.juice
                .emit_burst(slam_pos, ParticleStyle::Spark, 20, magenta, 8.2, 0.15, 2.5);
            vfx.juice
                .spawn_light_flash(slam_pos, magenta, 4.6, 12.0, 0.34);
            vfx.juice.trigger_hitstop(0.04);
            camera.add_fov_punch(6.0);
        }
        AbilityEffectKind::SubZeroFrostBreath {
            range_m,
            half_angle_cos,
            slide_power_mps,
            freeze_duration_secs,
            ..
        } => {
            let origin = fpos + Vector3::new(0.0, 0.50, 0.0);
            let frost = Color::from_rgb(0.45, 0.94, 1.0);
            prop_hits = props.freeze_props_in_cone(
                origin,
                fwd,
                range_m,
                half_angle_cos,
                slide_power_mps,
                freeze_duration_secs,
                queue,
            );
            vfx.scratch_npc_hits.extend(npcs.freeze_npcs_in_cone(
                origin,
                fwd,
                range_m,
                half_angle_cos,
                slide_power_mps,
                freeze_duration_secs,
                queue,
            ));
            vfx.trigger_ring(origin + fwd * 1.8, range_m * 0.55, RingPaletteSlot::Cyan);
            vfx.juice.emit_directional(
                origin + fwd * 0.8,
                fwd,
                0.42,
                ParticleStyle::FloatingGlow,
                22,
                frost,
                13.0,
                0.16,
                2.4,
            );
            vfx.juice.emit_directional(
                origin + fwd * 0.8,
                fwd,
                0.48,
                ParticleStyle::Smoke,
                10,
                frost,
                9.5,
                0.22,
                1.0,
            );
            vfx.juice
                .spawn_light_flash(origin + fwd * 1.5, frost, 4.0, 10.5, 0.32);
            ferret.spawn_burst(origin + fwd * 1.4, 16, frost, 6.4, 0.15);
            audio.play(SfxKind::CryoFreeze, 0.0, -1.5);
            camera.add_shake(0.24);
            camera.add_fov_punch(4.2);
        }
        AbilityEffectKind::PhysicsMassFlip {
            radius_m,
            duration_secs,
        } => {
            let center = fpos + Vector3::new(0.0, 0.45, 0.0);
            prop_hits = props.scramble_mass_in_radius(center, radius_m, duration_secs);
            let lifted_npcs = npcs.apply_zero_g_field(center, radius_m * 0.72, 13.5, 0.08);
            if lifted_npcs > 0 {
                activities.on_ragdoll(lifted_npcs as u32);
            }
            startled = npcs.startle_in_radius(center, radius_m);
            vfx.trigger_ring(center, radius_m, RingPaletteSlot::Purple);
            vfx.juice
                .spawn_impact_shockwave(center, VFX_COLOR_SLOT_PURPLE, radius_m, 0.50, false);
            vfx.juice.emit_burst(
                center,
                ParticleStyle::FloatingGlow,
                24,
                accent,
                6.0,
                0.16,
                2.5,
            );
            vfx.juice.spawn_light_flash(center, accent, 4.2, 11.0, 0.34);
            ferret.spawn_burst(center, 16, accent, 5.8, 0.15);
            audio.play(SfxKind::PsiHum, 0.14, -2.0);
            audio.play(SfxKind::MagicChime, -0.06, -4.5);
            camera.add_shake(0.28);
            camera.add_fov_punch(4.5);
        }
        AbilityEffectKind::IridescentBubbleLift {
            bubble_count,
            duration_secs,
            trap_radius_m,
            pop_power_mps,
            ..
        } => {
            vfx.pack2.spawn_bubbles(
                fpos,
                fwd,
                bubble_count,
                duration_secs,
                trap_radius_m,
                pop_power_mps,
            );
            let soap = Color::from_rgb(0.48, 0.96, 1.0);
            let origin = fpos + fwd * 1.0 + Vector3::new(0.0, 0.6, 0.0);
            vfx.juice.emit_burst(
                origin,
                ParticleStyle::FloatingGlow,
                20,
                soap,
                4.8,
                0.15,
                2.2,
            );
            vfx.juice.spawn_light_flash(origin, soap, 3.0, 8.0, 0.28);
            ferret.spawn_burst(origin, 12, soap, 4.6, 0.13);
            audio.play(SfxKind::BubblePop, 0.0, -2.5);
            camera.add_shake(0.14);
        }
        AbilityEffectKind::UnstoppableRedDot {
            duration_secs,
            cast_dist_m,
            attract_radius_m,
        } => {
            let ray_from = fpos + Vector3::new(0.0, 0.56, 0.0);
            let dot_pos = vfx
                .raycast_world_dist(world_host, ray_from, fwd, cast_dist_m)
                .map(|(_, hp)| hp + Vector3::new(0.0, 0.08, 0.0))
                .unwrap_or_else(|| {
                    let raw = fpos + fwd * cast_dist_m;
                    let gy = compute_gizmo_ground_y(fpos.y, map.height(raw.x, raw.z));
                    Vector3::new(raw.x, gy + 0.10, raw.z)
                });
            ferret
                .ability_state
                .set_red_dot_pos([dot_pos.x, dot_pos.y, dot_pos.z]);
            let red = Color::from_rgb(1.0, 0.18, 0.18);
            startled = npcs.trigger_red_dot_chase(dot_pos, attract_radius_m, duration_secs);
            vfx.trigger_ring(dot_pos, 4.5, RingPaletteSlot::Red);
            vfx.juice
                .emit_burst(dot_pos, ParticleStyle::Spark, 14, red, 5.4, 0.13, 2.6);
            vfx.juice.spawn_light_flash(dot_pos, red, 3.6, 8.5, 0.28);
            ferret.spawn_burst(dot_pos, 10, red, 4.6, 0.12);
            audio.play(SfxKind::LaserZap, 0.25, -4.0);
            camera.add_shake(0.14);
        }
        AbilityEffectKind::PlasmaBallRicochet {
            speed_mult,
            knockback_radius_m,
            knockback_power_mps,
            ..
        } => {
            ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
            let cur = ferret.live_velocity();
            let dash =
                compute_ferret_dash_vel([cur.x, cur.y, cur.z], [fwd.x, fwd.y, fwd.z], 21.0, 1.2);
            apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
            let center = fpos + Vector3::new(0.0, 0.55, 0.0);
            let cyan = Color::from_rgb(0.32, 0.94, 1.0);
            prop_hits = props.apply_radial_impulse_with_freeze(
                center,
                knockback_radius_m,
                knockback_power_mps,
                queue,
            );
            mp_blast = Some(([center.x, center.y, center.z], knockback_radius_m, knockback_power_mps));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    knockback_radius_m,
                    knockback_power_mps * 0.85,
                    queue,
                ));
            vfx.trigger_ring(center, knockback_radius_m * 1.2, RingPaletteSlot::Cyan);
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.30);
            vfx.juice
                .emit_burst(center, ParticleStyle::Spark, 18, cyan, 7.2, 0.15, 2.5);
            vfx.juice.spawn_light_flash(center, cyan, 4.0, 10.0, 0.28);
            ferret.spawn_burst(center, 14, cyan, 6.2, 0.15);
            audio.play(SfxKind::BoingSpring, 0.12, -2.0);
            camera.add_shake(0.28);
            camera.add_fov_punch(6.5);
        }
        AbilityEffectKind::WhoopeeRocketBlast {
            launch_vel_mps,
            stink_radius_m,
            stink_power_mps,
        } => {
            ferret.on_gag_launch(arr_to_vec3(launch_vel_mps));
            let center = fpos + Vector3::new(0.0, 0.40, 0.0);
            let lime = Color::from_rgb(0.46, 0.96, 0.28);
            prop_hits = props.apply_radial_impulse_with_freeze(
                center,
                stink_radius_m,
                stink_power_mps,
                queue,
            );
            mp_blast = Some(([center.x, center.y, center.z], stink_radius_m, stink_power_mps));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    stink_radius_m * 0.85,
                    stink_power_mps * 0.85,
                    queue,
                ));
            startled = npcs.startle_in_radius(center, stink_radius_m * 1.45);
            vfx.trigger_whoopee_stink_dome(center, stink_radius_m * 0.85);
            vfx.trigger_ring(center, stink_radius_m, RingPaletteSlot::Blue);
            vfx.juice.spawn_impact_shockwave(
                center,
                VFX_COLOR_SLOT_LIME,
                stink_radius_m,
                0.48,
                false,
            );
            vfx.juice.emit_directional(
                center,
                -fwd + Vector3::new(0.0, -0.4, 0.0),
                0.72,
                ParticleStyle::Smoke,
                22,
                lime,
                8.5,
                0.28,
                1.0,
            );
            vfx.juice.spawn_light_flash(center, lime, 4.0, 10.5, 0.34);
            ferret.spawn_burst(center, 16, lime, 6.6, 0.16);
            audio.play(SfxKind::WhoopeeFart, 0.0, -1.0);
            camera.add_shake(0.36);
            camera.add_fov_punch(6.0);
        }
        AbilityEffectKind::ExactChangeSkyDrop {
            drop_height_m,
            impact_radius_m,
            impact_power_mps,
            max_live,
            ..
        } => {
            let target = vfx.pack2.spawn_vending_drop(
                fpos,
                fwd,
                drop_height_m,
                impact_radius_m,
                impact_power_mps,
                max_live,
                map,
            );
            let gold = Color::from_rgb(1.0, 0.84, 0.24);
            vfx.trigger_ring(target, 3.6, RingPaletteSlot::Red);
            vfx.juice
                .spawn_impact_shockwave(target, VFX_COLOR_SLOT_RED, 3.8, 0.42, true);
            vfx.juice
                .emit_burst(target, ParticleStyle::Spark, 14, gold, 5.5, 0.13, 2.2);
            vfx.juice.spawn_light_flash(
                target + Vector3::new(0.0, 0.5, 0.0),
                Color::from_rgb(1.0, 0.32, 0.20),
                3.6,
                9.0,
                0.28,
            );
            ferret.spawn_burst(target, 8, gold, 4.6, 0.13);
            audio.play(SfxKind::FireworkWhistle, -0.22, -3.5);
            camera.add_shake(0.18);
        }
        AbilityEffectKind::SupersonicSlipstream {
            speed_mult,
            dash_speed_mps,
            wake_radius_m,
            wake_pull_mps,
            ..
        } => {
            ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
            let cur = ferret.live_velocity();
            let dash = compute_ferret_dash_vel(
                [cur.x, cur.y, cur.z],
                [fwd.x, fwd.y, fwd.z],
                dash_speed_mps,
                1.0,
            );
            apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
            let cyan = Color::from_rgb(0.36, 0.96, 1.0);
            prop_hits = props.step_slipstream_pull(fpos, fwd, wake_radius_m, wake_pull_mps, 0.08);
            vfx.trigger_ring(
                fpos + Vector3::new(0.0, 0.35, 0.0),
                5.2,
                RingPaletteSlot::Cyan,
            );
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.36);
            vfx.juice.emit_directional(
                fpos + Vector3::new(0.0, 0.4, 0.0),
                -fwd,
                0.42,
                ParticleStyle::Spark,
                22,
                cyan,
                12.0,
                0.14,
                2.6,
            );
            vfx.juice
                .spawn_light_flash(fpos + Vector3::new(0.0, 0.5, 0.0), cyan, 4.0, 10.0, 0.28);
            ferret.spawn_burst(fpos + Vector3::new(0.0, 0.4, 0.0), 16, cyan, 7.4, 0.14);
            audio.play(SfxKind::WindWhoosh, 0.22, -1.5);
            camera.add_shake(0.26);
            camera.add_fov_punch(8.5);
        }
        AbilityEffectKind::EarthPillarErupt {
            duration_secs,
            launch_radius_m,
            launch_power_mps,
            max_live,
            ..
        } => {
            let (base_pos, p_hits_p, n_hits_p) = vfx.pack2.erupt_tectonic_pillar(
                fpos,
                fwd,
                duration_secs,
                launch_radius_m,
                launch_power_mps,
                max_live,
                map,
                props,
                npcs,
                queue,
            );
            prop_hits = p_hits_p;
            vfx.scratch_npc_hits.extend(n_hits_p);
            let cyan = Color::from_rgb(0.45, 0.92, 1.0);
            vfx.trigger_ring(
                base_pos + Vector3::new(0.0, 0.3, 0.0),
                launch_radius_m,
                RingPaletteSlot::Gold,
            );
            vfx.juice.spawn_impact_shockwave(
                base_pos + Vector3::new(0.0, 0.3, 0.0),
                VFX_COLOR_SLOT_GOLD,
                launch_radius_m,
                0.52,
                true,
            );
            vfx.juice.emit_burst(
                base_pos + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Smoke,
                16,
                Color::from_rgb(0.86, 0.80, 0.70),
                6.2,
                0.24,
                0.95,
            );
            vfx.juice.emit_burst(
                base_pos + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::Spark,
                18,
                cyan,
                8.2,
                0.15,
                2.5,
            );
            vfx.juice.spawn_light_flash(
                base_pos + Vector3::new(0.0, 1.0, 0.0),
                cyan,
                4.6,
                11.5,
                0.34,
            );
            vfx.juice.trigger_hitstop(0.04);
            ferret.spawn_burst(base_pos + Vector3::new(0.0, 0.6, 0.0), 16, cyan, 6.8, 0.16);
            audio.play(SfxKind::CannonBoom, -0.14, -1.5);
            camera.add_shake(0.42);
            camera.add_fov_punch(6.5);
        }
        AbilityEffectKind::MegaHonkKick {
            range_m,
            half_angle_cos,
            punt_power_mps,
            up_lift_mps,
        } => {
            let origin = fpos + Vector3::new(0.0, 0.45, 0.0);
            let lift_bias = cone_up_lift_bias(up_lift_mps, punt_power_mps);
            prop_hits = props.apply_cone_impulse_with_freeze(
                origin,
                fwd,
                range_m,
                half_angle_cos,
                punt_power_mps,
                lift_bias,
                queue,
            );
            vfx.scratch_npc_hits
                .extend(npcs.apply_cone_ragdoll_with_freeze(
                    origin,
                    fwd,
                    range_m,
                    half_angle_cos,
                    punt_power_mps * 0.94,
                    queue,
                ));
            vfx.trigger_ring(origin + fwd * 1.4, range_m * 0.72, RingPaletteSlot::Red);
            vfx.juice.spawn_impact_shockwave(
                origin + fwd * 1.4,
                VFX_COLOR_SLOT_RED,
                range_m * 0.72,
                0.46,
                false,
            );
            vfx.juice.emit_confetti(origin + fwd * 1.2, 20, 7.6);
            vfx.juice.spawn_light_flash(
                origin + fwd * 1.2,
                Color::from_rgb(1.0, 0.30, 0.24),
                4.0,
                10.0,
                0.28,
            );
            ferret.spawn_burst(
                origin + fwd * 1.2,
                12,
                Color::from_rgb(1.0, 0.24, 0.24),
                6.4,
                0.15,
            );
            audio.play(SfxKind::ClownHonk, 0.0, -1.5);
            camera.add_shake(0.36);
            camera.add_fov_punch(5.5);
        }
        AbilityEffectKind::MidnightBrickSpill {
            brick_count,
            trigger_radius_m,
            hop_power_mps,
            ..
        } => {
            vfx.pack2
                .scatter_bricks(fpos, fwd, brick_count, trigger_radius_m, hop_power_mps, map);
            let spill_pos = fpos + fwd * 1.4 + Vector3::new(0.0, 0.25, 0.0);
            vfx.juice.emit_confetti(spill_pos, 16, 5.2);
            ferret.spawn_burst(spill_pos, 12, Color::from_rgb(1.0, 0.86, 0.18), 4.8, 0.13);
            audio.play(SfxKind::BrickYowch, 0.16, -3.5);
            camera.add_shake(0.14);
        }
        AbilityEffectKind::AutonomousBumpTurbo {
            speed_mult,
            cruise_speed_mps,
            bump_radius_m,
            bump_power_mps,
            ..
        } => {
            ferret.active_ability_speed_mult = ferret.active_ability_speed_mult.max(speed_mult);
            let cur = ferret.live_velocity();
            let dash = compute_ferret_dash_vel(
                [cur.x, cur.y, cur.z],
                [fwd.x, fwd.y, fwd.z],
                cruise_speed_mps,
                0.6,
            );
            apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
            let center = fpos + fwd * 0.9 + Vector3::new(0.0, 0.35, 0.0);
            let teal = Color::from_rgb(0.22, 0.94, 0.88);
            prop_hits = props.apply_radial_impulse_with_freeze(
                center,
                bump_radius_m,
                bump_power_mps,
                queue,
            );
            mp_blast = Some(([center.x, center.y, center.z], bump_radius_m, bump_power_mps));
            vfx.scratch_npc_hits
                .extend(npcs.trigger_ragdoll_in_radius_with_freeze(
                    center,
                    bump_radius_m,
                    bump_power_mps * 0.82,
                    queue,
                ));
            vfx.trigger_ring(center, bump_radius_m * 1.3, RingPaletteSlot::Cyan);
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.28);
            vfx.juice
                .emit_burst(center, ParticleStyle::Spark, 14, teal, 6.2, 0.13, 2.2);
            ferret.spawn_burst(center, 12, teal, 5.0, 0.13);
            audio.play(SfxKind::MagnetHum, 0.20, -3.0);
            camera.add_shake(0.20);
            camera.add_fov_punch(5.0);
        }
        AbilityEffectKind::DoubleKnotOwnLaces {
            radius_m,
            duration_secs,
            dash_speed_mps,
        } => {
            let cur = ferret.live_velocity();
            let dash = compute_ferret_dash_vel(
                [cur.x, cur.y, cur.z],
                [fwd.x, fwd.y, fwd.z],
                dash_speed_mps,
                1.0,
            );
            apply_ferret_velocity(ferret, arr_to_vec3(dash), false);
            startled = npcs.trigger_shoelace_hop(fpos, radius_m, duration_secs);
            let gold = Color::from_rgb(1.0, 0.86, 0.24);
            vfx.trigger_ring(
                fpos + Vector3::new(0.0, 0.25, 0.0),
                radius_m,
                RingPaletteSlot::Gold,
            );
            vfx.juice
                .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_GOLD, 0.28);
            vfx.juice.emit_burst(
                fpos + Vector3::new(0.0, 0.35, 0.0),
                ParticleStyle::Spark,
                16,
                gold,
                6.2,
                0.14,
                2.0,
            );
            ferret.spawn_burst(fpos + Vector3::new(0.0, 0.35, 0.0), 14, gold, 5.6, 0.14);
            audio.play(SfxKind::SlipWhistle, 0.06, -2.0);
            camera.add_shake(0.18);
            camera.add_fov_punch(5.5);
        }
        AbilityEffectKind::DualLinkWormhole {
            is_teal,
            cast_range_m,
            portal_radius_m,
            cooldown_secs,
        } => {
            let p_pos = vfx.pack2.place_portal(
                is_teal,
                fpos,
                fwd,
                cast_range_m,
                portal_radius_m,
                cooldown_secs,
                map,
                world_host,
            );
            let (slot, vfx_slot) = if is_teal {
                (RingPaletteSlot::Cyan, VFX_COLOR_SLOT_CYAN)
            } else {
                (RingPaletteSlot::Gold, VFX_COLOR_SLOT_GOLD)
            };
            vfx.trigger_ring(p_pos, portal_radius_m * 1.8, slot);
            vfx.juice
                .spawn_impact_shockwave(p_pos, vfx_slot, portal_radius_m * 1.8, 0.45, false);
            vfx.juice.emit_burst(
                p_pos,
                ParticleStyle::FloatingGlow,
                22,
                accent,
                5.6,
                0.16,
                2.6,
            );
            vfx.juice.spawn_light_flash(p_pos, accent, 4.2, 10.5, 0.34);
            ferret.spawn_burst(p_pos, 14, accent, 5.4, 0.14);
            audio.play(
                SfxKind::PortalWhoosh,
                if is_teal { 0.10 } else { -0.06 },
                -2.0,
            );
            camera.add_shake(0.20);
            camera.add_fov_punch(4.0);
        }
        AbilityEffectKind::UnworthyPinHurl {
            launch_speed_mps,
            hit_radius_m,
            ..
        } => {
            vfx.pack2.hurl_mjolnir(
                fpos,
                fwd,
                launch_speed_mps,
                hit_radius_m,
                props,
                npcs,
                ferret,
            );
            let cyan = Color::from_rgb(0.36, 0.92, 1.0);
            let start = fpos + Vector3::new(0.0, 0.55, 0.0);
            vfx.juice.spawn_lightning_arc(
                start,
                start + fwd * 4.2 + Vector3::new(0.0, 0.25, 0.0),
                0.24,
            );
            vfx.juice.emit_directional(
                start + fwd * 0.8,
                fwd,
                0.38,
                ParticleStyle::Spark,
                18,
                cyan,
                12.0,
                0.14,
                2.8,
            );
            ferret.spawn_burst(start + fwd * 0.9, 12, cyan, 5.8, 0.14);
            audio.play(SfxKind::ThunderRecall, 0.0, -2.0);
            camera.add_shake(0.24);
            camera.add_fov_punch(5.5);
        }
        AbilityEffectKind::MjolnirRecall {
            recall_speed_mps,
            sweep_radius_m,
            recall_power_mps,
        } => {
            if let Some(from_pos) = vfx.pack2.recall_mjolnir(
                recall_speed_mps,
                sweep_radius_m,
                recall_power_mps,
                props,
                npcs,
                ferret,
            ) {
                let cyan = Color::from_rgb(0.42, 0.94, 1.0);
                vfx.trigger_ring(from_pos, 4.5, RingPaletteSlot::Cyan);
                vfx.juice
                    .spawn_lightning_arc(from_pos, fpos + Vector3::new(0.0, 0.55, 0.0), 0.28);
                vfx.juice
                    .emit_burst(from_pos, ParticleStyle::Spark, 20, cyan, 7.6, 0.15, 2.8);
                ferret.spawn_burst(from_pos, 14, cyan, 6.2, 0.15);
            }
            audio.play(SfxKind::ThunderRecall, 0.14, -1.5);
            camera.add_shake(0.30);
            camera.add_fov_punch(5.0);
        }
        AbilityEffectKind::SugarSwirlRollUp {
            max_stuck,
            fling_power_mps,
            ..
        } => {
            vfx.pack2.start_katamari(max_stuck, fling_power_mps);
            let center = fpos + fwd * 2.0 + Vector3::new(0.0, 0.8, 0.0);
            let pink = Color::from_rgb(1.0, 0.58, 0.86);
            vfx.trigger_ring(center, 4.0, RingPaletteSlot::Purple);
            vfx.juice.emit_burst(
                center,
                ParticleStyle::FloatingGlow,
                18,
                pink,
                5.2,
                0.15,
                2.2,
            );
            vfx.juice.spawn_light_flash(center, pink, 3.4, 9.0, 0.28);
            ferret.spawn_burst(center, 14, pink, 5.4, 0.14);
            audio.play(SfxKind::BubblePop, -0.06, -2.5);
            camera.add_shake(0.20);
        }
        AbilityEffectKind::UnexpectedItemEject {
            range_m,
            half_angle_cos,
            max_targets,
            eject_y_mps,
            eject_out_mps,
            ..
        } => {
            let origin = fpos + Vector3::new(0.0, 0.52, 0.0);
            let crimson = Color::from_rgb(1.0, 0.22, 0.22);
            let tagged = vfx.pack2.start_checkout_scan(
                origin,
                fwd,
                range_m,
                half_angle_cos,
                max_targets,
                eject_y_mps,
                eject_out_mps,
                props,
                npcs,
            );
            prop_hits = tagged;
            vfx.juice.emit_directional(
                origin + fwd * 0.9,
                fwd,
                0.36,
                ParticleStyle::Spark,
                16,
                crimson,
                11.5,
                0.13,
                2.6,
            );
            vfx.juice
                .spawn_light_flash(origin + fwd * 1.5, crimson, 3.6, 9.0, 0.26);
            ferret.spawn_burst(origin + fwd * 1.1, 10, crimson, 4.8, 0.12);
            audio.play(SfxKind::ScannerBeep, 0.0, -2.0);
            camera.add_shake(0.16);
            camera.add_fov_punch(3.5);
        }
        // Pack 3A wearables (`50..75` plus early Elastic Snap & Pocket-Void Belch triggers)
        AbilityEffectKind::SubAtomicShrink { .. }
        | AbilityEffectKind::MultiFuzzCloneJutsu { .. }
        | AbilityEffectKind::MegaStaticDischarge { .. }
        | AbilityEffectKind::CockADoodleStampede { .. }
        | AbilityEffectKind::CandyScrambleBurst { .. }
        | AbilityEffectKind::CongaExpressCoupling { .. }
        | AbilityEffectKind::HoneyTagBeeChase { .. }
        | AbilityEffectKind::BufferingDeadZone { .. }
        | AbilityEffectKind::AbductionHotline { .. }
        | AbilityEffectKind::AllWayGridlock { .. }
        | AbilityEffectKind::MomentumTransferSwap { .. }
        | AbilityEffectKind::QuantumPhaseWalk { .. }
        | AbilityEffectKind::RapidFirePipGatling { .. }
        | AbilityEffectKind::TelescopingKazooPoke { .. }
        | AbilityEffectKind::StickyFrogTongueLash { .. }
        | AbilityEffectKind::MamaMiaMeatballRoll { .. }
        | AbilityEffectKind::BudgetPoltergeist { .. }
        | AbilityEffectKind::FiveMoreMinutesAlarm { .. }
        | AbilityEffectKind::ViralFreezeFrame { .. }
        | AbilityEffectKind::ViolationCitationVolley { .. }
        | AbilityEffectKind::GhostTrailRewind { .. }
        | AbilityEffectKind::SlingshotNoodleSnap { .. }
        | AbilityEffectKind::ElasticNoodleSnapEarly { .. }
        | AbilityEffectKind::DeployableStuntPad { .. }
        | AbilityEffectKind::VoidInhaleAndBelch { .. }
        | AbilityEffectKind::PocketVoidBelchEarly { .. }
        | AbilityEffectKind::ButteredPopcornBarrage { .. } => {
            if !vfx.pack3a.trigger(
                &activation,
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
                &mut vfx.juice,
            ) {
                godot_error!("Pack3AWorldGizmos did not handle {:?}", activation.kind);
            }
        }
        // Pack 3B wearables (`75..100`)
        AbilityEffectKind::WackyCarLotFlail { .. }
        | AbilityEffectKind::TactilePopArmor { .. }
        | AbilityEffectKind::TripleShotOvercaffeinate { .. }
        | AbilityEffectKind::BarefootShoeHeist { .. }
        | AbilityEffectKind::InstantQueueBarrier { .. }
        | AbilityEffectKind::MagneticWallSurge { .. }
        | AbilityEffectKind::SidewaysGravityBubble { .. }
        | AbilityEffectKind::FrictionlessSlickLane { .. }
        | AbilityEffectKind::LightCycleRibbonWall { .. }
        | AbilityEffectKind::DorsalFinSkimChomp { .. }
        | AbilityEffectKind::MusicalAmbushUppercut { .. }
        | AbilityEffectKind::PancakePressFlatten { .. }
        | AbilityEffectKind::LawnPridePowerStride { .. }
        | AbilityEffectKind::QuickDrySidewalkTrap { .. }
        | AbilityEffectKind::FrenziedFerretExcavation { .. }
        | AbilityEffectKind::SixBounceRicochetThrow { .. }
        | AbilityEffectKind::DualObjectEnergyWinch { .. }
        | AbilityEffectKind::BuoyancyTieUp { .. }
        | AbilityEffectKind::WhippedCreamBullseye { .. }
        | AbilityEffectKind::ContagiousSquawkBounce { .. }
        | AbilityEffectKind::JumbotronMegaPoke { .. }
        | AbilityEffectKind::ClickClickBurgerFlip { .. }
        | AbilityEffectKind::AutoTunedPowerBallad { .. }
        | AbilityEffectKind::AssetSeizureSlam { .. }
        | AbilityEffectKind::TenMeterCouponWhip { .. } => {
            if !vfx.pack3b.trigger(
                &activation,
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
                &mut vfx.juice,
            ) {
                godot_error!("Pack3BWorldGizmos did not handle {:?}", activation.kind);
            }
        }
        // Pack 4A wearables (`100..125` plus `JugglerSpikeEarly` & `ZiplineAnchorPostA`/`B`)
        AbilityEffectKind::ArcadeBumperDrop { .. }
        | AbilityEffectKind::MiniThunderheadPatrol { .. }
        | AbilityEffectKind::KineticDominoCascade { .. }
        | AbilityEffectKind::FigureEightOrbitSpike { .. }
        | AbilityEffectKind::JugglerSpikeEarly { .. }
        | AbilityEffectKind::FiveBeatCuckooPunch { .. }
        | AbilityEffectKind::TurfGeyserBurrow { .. }
        | AbilityEffectKind::OrbitalIonSkyStrike { .. }
        | AbilityEffectKind::MarionetteMirrorStrings { .. }
        | AbilityEffectKind::VtolDownwashHover { .. }
        | AbilityEffectKind::MagmaMortarBarrage { .. }
        | AbilityEffectKind::CounterSpinSaturnRings { .. }
        | AbilityEffectKind::RibcageScanLootPop { .. }
        | AbilityEffectKind::BiddingWarScrum { .. }
        | AbilityEffectKind::ClockworkHomingTorpedo { .. }
        | AbilityEffectKind::AnaglyphEchoSnap { .. }
        | AbilityEffectKind::SculptureClusterWeld { .. }
        | AbilityEffectKind::AnvilAirMailSnipe { .. }
        | AbilityEffectKind::ExpandingFoamHills { .. }
        | AbilityEffectKind::BreadcrumbMarchingBand { .. }
        | AbilityEffectKind::ThermalMicroDartRipple { .. }
        | AbilityEffectKind::FulcrumCatapultSeesaw { .. }
        | AbilityEffectKind::MotorizedTreadmillStrip { .. }
        | AbilityEffectKind::DoubleToastPopLaunch { .. }
        | AbilityEffectKind::FigureEightParasailSwoop { .. }
        | AbilityEffectKind::ZiplineAnchorPostA { .. }
        | AbilityEffectKind::ZiplineAnchorPostB { .. } => {
            if !vfx.pack4a.trigger(
                &activation,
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
                &mut vfx.juice,
            ) {
                godot_error!("Pack4AWorldGizmos did not handle {:?}", activation.kind);
            }
        }
        // Pack 4B wearables (`125..150` plus `VelcroTowerKickEarly` & `AnglerReelYankEarly`)
        AbilityEffectKind::RainbowPaintballTurret { .. }
        | AbilityEffectKind::DeployableBoosterRamp { .. }
        | AbilityEffectKind::CompoundingCastlePad { .. }
        | AbilityEffectKind::PassTheBombPanic { .. }
        | AbilityEffectKind::SupersonicVacuumTunnel { .. }
        | AbilityEffectKind::FigureEightIceTrail { .. }
        | AbilityEffectKind::PinballPlungerChainDash { .. }
        | AbilityEffectKind::QuicksandVortexBurp { .. }
        | AbilityEffectKind::VelcroJengaStack { .. }
        | AbilityEffectKind::VelcroTowerKickEarly { .. }
        | AbilityEffectKind::CometHoverDiveBomb { .. }
        | AbilityEffectKind::FourBeatTapSequencer { .. }
        | AbilityEffectKind::CoasterLoopLaunch { .. }
        | AbilityEffectKind::TelescopingCircusStilts { .. }
        | AbilityEffectKind::TwinArcadeFlippers { .. }
        | AbilityEffectKind::GlassyBubbleElevator { .. }
        | AbilityEffectKind::AnglerCastBobber { .. }
        | AbilityEffectKind::AnglerReelYankEarly { .. }
        | AbilityEffectKind::PendulumWreckingCrane { .. }
        | AbilityEffectKind::CometYoYoSleeper { .. }
        | AbilityEffectKind::AlpineCheeseRollChase { .. }
        | AbilityEffectKind::AccordionHaymakerTrap { .. }
        | AbilityEffectKind::SymphonyStaffCrescendo { .. }
        | AbilityEffectKind::QuadRotorPartyDrone { .. }
        | AbilityEffectKind::BouncePaintRoadStrip { .. }
        | AbilityEffectKind::TitanPouchSkyTwang { .. }
        | AbilityEffectKind::BlizzardSnowglobeShake { .. } => {
            if !vfx.pack4b.trigger(
                &activation,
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
                &mut vfx.juice,
            ) {
                godot_error!("Pack4BWorldGizmos did not handle {:?}", activation.kind);
            }
        }
    }

    // Award ability activation + hit chaos points scaled by `gear.chaos_score_mult()`.
    let bonus_hits = (prop_hits as u32 * 18) + (startled as u32 * 25);
    let total_ability_pts = base_pts + scale_chaos_points(bonus_hits, chaos_mult);
    if total_ability_pts > 0 {
        chaos.award_stunt(
            activation.ability_name,
            total_ability_pts,
            Some(nearest_landmark),
        );
    }
    award_npc_hits(&vfx.scratch_npc_hits, chaos_mult, chaos, activities, audio);
    if prop_hits > 0 {
        activities.on_prop_impact(prop_hits as u32);
    }

    vfx.push_mp_event(AbilityBroadcastEvent {
        gear_idx: active_kind as u16,
        pos: [fpos.x, fpos.y, fpos.z],
        yaw_rad: ferret.yaw,
        radial_blast: mp_blast,
    });

    Some(activation)
}

/// Step all active wearable cooldowns, sustained 60 Hz physics fields, pooled projectiles/traps,
/// time-control endings, touchdown slams, finale flings, and pooled 3D VFX with zero per-frame
/// heap allocations.
#[allow(clippy::too_many_arguments)]
pub fn step_active_abilities(
    dt: f32,
    ferret: &mut FerretAgent,
    props: &mut PropWorld,
    npcs: &mut NpcWorld,
    queue: &mut DeferredTimeStopQueue,
    chaos: &mut ChaosManager,
    activities: &mut ActivityTracker,
    audio: &mut AudioBank,
    camera: &mut OrbitCamera,
    vfx: &mut AbilityWorldVfx,
    map: &IslandMap,
    world_host: &Gd<Node3D>,
    nearest_landmark: LandmarkId,
) {
    let fpos = ferret.pos();
    let fwd = ferret.forward();
    let on_floor = ferret.is_on_floor();
    let tick = ferret.ability_state.step(
        dt,
        [fpos.x, fpos.y, fpos.z],
        [fwd.x, fwd.y, fwd.z],
        on_floor,
    );
    ferret.active_ability_speed_mult = tick.active_speed_mult;

    let safe_dt = if dt.is_finite() {
        dt.clamp(0.0, 0.1)
    } else {
        0.0
    };
    let world_dt = safe_dt * tick.world_time_scale;
    vfx.vfx_time_secs += safe_dt;
    vfx.sustained_pulse_accum_secs += safe_dt;
    let pulse_ready = if vfx.sustained_pulse_accum_secs >= SUSTAINED_PULSE_INTERVAL_SECS {
        vfx.sustained_pulse_accum_secs -= SUSTAINED_PULSE_INTERVAL_SECS;
        true
    } else {
        false
    };

    let any_loop_field = tick.leaf_blower_active
        || tick.magnet_active
        || tick.zero_g_active
        || tick.tornado_active
        || tick.disco_active;
    if any_loop_field {
        vfx.sustained_sfx_accum_secs += safe_dt;
    } else {
        vfx.sustained_sfx_accum_secs = 0.0;
    }

    let chaos_mult = ferret.gear.chaos_score_mult();

    // 0. Time Slow & Time Stop natural endings + glowing kinetic charge orbs & violet dome during freeze.
    if tick.time_slow_just_ended {
        props.set_time_scale(1.0);
        npcs.set_time_scale(1.0);
        let center = fpos + Vector3::new(0.0, 0.5, 0.0);
        let cyan = Color::from_rgb(0.42, 0.94, 1.0);
        vfx.juice.trigger_time_ripple();
        vfx.juice.emit_burst(
            center,
            ParticleStyle::FloatingGlow,
            18,
            cyan,
            6.0,
            0.14,
            2.2,
        );
        vfx.juice.spawn_light_flash(center, cyan, 3.2, 10.0, 0.26);
        camera.add_fov_punch(4.0);
        audio.play(SfxKind::TimeResumeBoom, 0.28, -5.0);
    }
    if tick.time_stop_just_ended {
        release_time_stop(
            ferret,
            props,
            npcs,
            queue,
            chaos,
            activities,
            audio,
            camera,
            vfx,
            nearest_landmark,
        );
    }
    if tick.time_stop_active {
        if vfx.time_freeze_dome.is_instance_valid() && vfx.time_freeze_dome.is_inside_tree() {
            let pulse = 1.0 + (vfx.vfx_time_secs * 2.8).sin() * 0.03;
            vfx.time_freeze_dome
                .set_global_position(fpos + Vector3::new(0.0, 0.7, 0.0));
            vfx.time_freeze_dome.set_scale(Vector3::splat(16.0 * pulse));
            vfx.time_freeze_dome.set_visible(true);
        }
    } else if vfx.time_freeze_dome.is_instance_valid() && vfx.time_freeze_dome.is_visible() {
        vfx.time_freeze_dome.set_visible(false);
    }
    vfx.update_charge_markers(tick.time_stop_active, props, npcs, queue);

    // 1. SpaceHelmet Zero-G Bubble sustained anti-gravity field.
    if tick.zero_g_active {
        let center = arr_to_vec3(tick.zero_g_center_m);
        props.apply_zero_g_field(
            center,
            ABILITY_ZERO_G_RADIUS_M,
            ABILITY_ZERO_G_LIFT_MPS2,
            safe_dt,
        );
        npcs.apply_zero_g_field(
            center,
            ABILITY_ZERO_G_RADIUS_M,
            ABILITY_ZERO_G_LIFT_MPS2,
            safe_dt,
        );
        if vfx.zero_g_dome.is_instance_valid() && vfx.zero_g_dome.is_inside_tree() {
            let breath = 1.0 + (vfx.vfx_time_secs * 3.8).sin() * 0.03;
            vfx.zero_g_dome
                .set_global_position(center + Vector3::new(0.0, 0.8, 0.0));
            vfx.zero_g_dome
                .set_scale(Vector3::splat(ABILITY_ZERO_G_RADIUS_M * 2.0 * breath));
            vfx.zero_g_dome.set_visible(true);
        }
        if pulse_ready {
            vfx.juice.emit_burst(
                center + Vector3::new(0.0, 0.6, 0.0),
                ParticleStyle::FloatingGlow,
                3,
                Color::from_rgb(0.28, 0.92, 1.0),
                3.2,
                0.13,
                2.2,
            );
        }
    } else if vfx.zero_g_dome.is_instance_valid() && vfx.zero_g_dome.is_visible() {
        vfx.zero_g_dome.set_visible(false);
    }

    // 2. MagnetPack Ferret Singularity sustained orbital swirl + explosive finale fling!
    if tick.magnet_active {
        let center = fpos + Vector3::new(0.0, 0.45, 0.0);
        props.apply_magnet_vortex(
            center,
            ABILITY_MAGNET_RADIUS_M,
            ABILITY_MAGNET_PULL_SPEED_MPS,
            ABILITY_MAGNET_ORBIT_SPEED_MPS,
            safe_dt,
        );
        npcs.apply_magnet_pull(
            center,
            ABILITY_MAGNET_RADIUS_M,
            ABILITY_MAGNET_PULL_SPEED_MPS,
            ABILITY_MAGNET_ORBIT_SPEED_MPS,
            safe_dt,
        );
        if vfx.magnet_ring.is_instance_valid() && vfx.magnet_ring.is_inside_tree() {
            let spin = vfx.vfx_time_secs * 5.2;
            let ring_scale = 5.4 + (vfx.vfx_time_secs * 8.0).sin() * 0.4;
            vfx.magnet_ring
                .set_global_position(center + Vector3::new(0.0, 0.4, 0.0));
            vfx.magnet_ring
                .set_rotation(Vector3::new(0.22 * spin.cos(), spin, 0.22 * spin.sin()));
            vfx.magnet_ring
                .set_scale(Vector3::new(ring_scale, 0.45, ring_scale));
            vfx.magnet_ring.set_visible(true);
        }
        if vfx.sustained_sfx_accum_secs >= SUSTAINED_SFX_REPEAT_SECS {
            vfx.sustained_sfx_accum_secs = 0.0;
            audio.play(SfxKind::MagnetHum, 0.08, -6.5);
        }
    } else if vfx.magnet_ring.is_instance_valid() && vfx.magnet_ring.is_visible() {
        vfx.magnet_ring.set_visible(false);
    }

    if tick.magnet_just_ended_fling {
        let center = fpos + Vector3::new(0.0, 0.5, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            center,
            ABILITY_MAGNET_RADIUS_M,
            ABILITY_MAGNET_FLING_POWER,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            center,
            ABILITY_MAGNET_RADIUS_M,
            ABILITY_MAGNET_FLING_POWER * 0.92,
            queue,
        );
        let cyan = Color::from_rgb(0.32, 0.84, 1.0);
        vfx.trigger_ring(center, ABILITY_MAGNET_RADIUS_M, RingPaletteSlot::Cyan);
        vfx.juice.spawn_impact_shockwave(
            center,
            VFX_COLOR_SLOT_CYAN,
            ABILITY_MAGNET_RADIUS_M,
            0.52,
            true,
        );
        vfx.juice
            .emit_burst(center, ParticleStyle::Spark, 24, cyan, 8.6, 0.16, 2.6);
        vfx.juice.spawn_light_flash(center, cyan, 4.6, 12.0, 0.34);
        vfx.juice.trigger_hitstop(0.04);
        ferret.spawn_burst(center, 18, cyan, 7.2, 0.16);
        audio.play(SfxKind::CannonBoom, 0.12, -2.0);
        camera.add_shake(0.45);
        camera.add_fov_punch(6.0);
        let pts = scale_chaos_points(110 + p_hits as u32 * 20, chaos_mult);
        chaos.award_stunt("SINGULARITY FLING!", pts, Some(nearest_landmark));
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
    }

    // 3. LeafBlower Gale Force sustained hurricane cone (plus transient TubaHorn blast cone).
    if tick.leaf_blower_active {
        let origin = fpos + Vector3::new(0.0, 0.48, 0.0);
        let half_cos = ABILITY_LEAF_BLOWER_HALF_ANGLE_DEG.to_radians().cos();
        let lift_bias = cone_up_lift_bias(LEAF_BLOWER_UP_LIFT_MPS, LEAF_BLOWER_TICK_POWER);
        let tick_power = (LEAF_BLOWER_TICK_POWER * safe_dt * 6.0).max(0.8);
        let p_hits = props.apply_cone_impulse_with_freeze(
            origin,
            fwd,
            ABILITY_LEAF_BLOWER_RANGE_M,
            half_cos,
            tick_power,
            lift_bias,
            queue,
        );
        if pulse_ready {
            let n_hits = npcs.apply_cone_ragdoll_with_freeze(
                origin,
                fwd,
                ABILITY_LEAF_BLOWER_RANGE_M,
                half_cos,
                LEAF_BLOWER_TICK_POWER * 0.65,
                queue,
            );
            if !n_hits.is_empty() {
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            }
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            ferret.spawn_burst(
                origin + fwd * 1.3,
                3,
                Color::from_rgb(0.92, 0.96, 1.0),
                6.5,
                0.11,
            );
            vfx.juice.emit_directional(
                origin + fwd * 1.0,
                fwd,
                0.42,
                ParticleStyle::Smoke,
                4,
                Color::from_rgb(0.92, 0.96, 1.0),
                13.5,
                0.18,
                1.0,
            );
        }
        if vfx.sustained_sfx_accum_secs >= SUSTAINED_SFX_REPEAT_SECS {
            vfx.sustained_sfx_accum_secs = 0.0;
            audio.play(SfxKind::WindWhoosh, 0.06, -5.5);
        }
        let base_r =
            ABILITY_LEAF_BLOWER_RANGE_M * ABILITY_LEAF_BLOWER_HALF_ANGLE_DEG.to_radians().tan();
        vfx.update_cone_visual(
            true,
            WindConeMode::Wind,
            origin + fwd * 0.45,
            fwd,
            ABILITY_LEAF_BLOWER_RANGE_M * 0.72,
            base_r * 0.58,
        );
    } else if vfx.tuba_cone_timer_secs > 0.0 {
        vfx.tuba_cone_timer_secs = (vfx.tuba_cone_timer_secs - safe_dt).max(0.0);
        let t = 1.0 - (vfx.tuba_cone_timer_secs / TUBA_CONE_VFX_SECS).clamp(0.0, 1.0);
        let len = vfx.tuba_cone_range_m * (0.45 + 0.55 * t);
        let rad = 1.2 + 3.2 * t;
        let orig = vfx.tuba_cone_origin;
        let dir = vfx.tuba_cone_dir;
        vfx.update_cone_visual(
            vfx.tuba_cone_timer_secs > 0.0,
            WindConeMode::Tuba,
            orig,
            dir,
            len,
            rad,
        );
    } else {
        vfx.update_cone_visual(
            false,
            WindConeMode::Wind,
            Vector3::ZERO,
            Vector3::FORWARD,
            1.0,
            1.0,
        );
    }

    // 4. HardHat Wrecking Ram & BowlingHelmet Ferret Strike sustained plowing bursts.
    if tick.hard_hat_ram_active && pulse_ready {
        let hit_center = fpos + fwd * 1.25 + Vector3::new(0.0, 0.45, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            hit_center,
            HARD_HAT_RAM_RADIUS_M,
            HARD_HAT_RAM_POWER * 0.7,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            hit_center,
            HARD_HAT_RAM_RADIUS_M,
            HARD_HAT_RAM_POWER * 0.75,
            queue,
        );
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        if !n_hits.is_empty() {
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            camera.add_shake(0.18);
        }
        ferret.spawn_burst(
            fpos + Vector3::new(0.0, 0.2, 0.0),
            3,
            Color::from_rgb(1.0, 0.78, 0.16),
            4.0,
            0.12,
        );
        vfx.juice
            .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_GOLD, 0.22);
    }
    if tick.bowling_roll_active && pulse_ready {
        let hit_center = fpos + fwd * 1.0 + Vector3::new(0.0, 0.45, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            hit_center,
            ABILITY_BOWLING_RADIUS_M,
            ABILITY_BOWLING_POWER_MPS * 0.82,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            hit_center,
            ABILITY_BOWLING_RADIUS_M,
            ABILITY_BOWLING_POWER_MPS * 0.88,
            queue,
        );
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        if !n_hits.is_empty() {
            award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        }
        if p_hits > 0 || !n_hits.is_empty() {
            audio.play(SfxKind::BowlingStrike, 0.12, -3.0);
            camera.add_shake(0.24);
        }
        ferret.spawn_burst(
            fpos + Vector3::new(0.0, 0.25, 0.0),
            4,
            Color::from_rgb(0.98, 0.28, 0.24),
            4.6,
            0.13,
        );
        vfx.juice
            .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_RED, 0.22);
    }

    // 5. TurboCarve, Mach-Blur & HydroDash wake bursts + speed afterimage streaks.
    if tick.turbo_carve_active && pulse_ready {
        ferret.spawn_burst(
            fpos + Vector3::new(0.0, 0.15, 0.0),
            2,
            Color::from_rgb(1.0, 0.88, 0.24),
            3.4,
            0.11,
        );
        vfx.juice
            .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_GOLD, 0.22);
        vfx.juice.emit_directional(
            fpos + Vector3::new(0.0, 0.18, 0.0),
            -fwd,
            0.35,
            ParticleStyle::Spark,
            4,
            Color::from_rgb(1.0, 0.88, 0.24),
            8.0,
            0.11,
            2.2,
        );
    }
    if tick.mach_blur_active && pulse_ready {
        vfx.juice
            .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.24);
        vfx.juice.emit_directional(
            fpos + Vector3::new(0.0, 0.35, 0.0),
            -fwd,
            0.35,
            ParticleStyle::Spark,
            5,
            Color::from_rgb(0.36, 0.96, 1.0),
            10.5,
            0.12,
            2.5,
        );
    }
    if tick.hydro_dash_active && pulse_ready {
        let p_hits = props.apply_radial_impulse_with_freeze(
            fpos + fwd * 0.8,
            HYDRO_DASH_WAKE_RADIUS_M,
            HYDRO_DASH_WAKE_POWER,
            queue,
        );
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
        ferret.spawn_burst(
            fpos + Vector3::new(0.0, 0.25, 0.0),
            3,
            Color::from_rgb(0.24, 0.88, 0.92),
            4.2,
            0.12,
        );
        vfx.juice
            .spawn_speed_afterimage(fpos, ferret.yaw, VFX_COLOR_SLOT_CYAN, 0.22);
        vfx.juice.emit_directional(
            fpos + Vector3::new(0.0, 0.25, 0.0),
            -fwd,
            0.48,
            ParticleStyle::Splash,
            6,
            Color::from_rgb(0.28, 0.92, 1.0),
            8.5,
            0.14,
            1.8,
        );
    }

    // 6. LaserVisor Cyclops Zapper & ShrinkRayGoggles Shrinky Zapper sustained beams.
    if tick.laser_beam_active {
        let origin = arr_to_vec3(tick.laser_origin_m);
        let dir = arr_to_vec3(tick.laser_dir);
        vfx.update_laser_visual(true, origin, dir, ABILITY_LASER_RANGE_M);
        if pulse_ready {
            let p_hits = props.apply_beam_impulse_with_freeze(
                origin,
                dir,
                ABILITY_LASER_RANGE_M,
                ABILITY_LASER_RADIUS_M,
                LASER_TICK_POWER,
                queue,
            );
            let n_hits = npcs.apply_beam_ragdoll_with_freeze(
                origin,
                dir,
                ABILITY_LASER_RANGE_M,
                ABILITY_LASER_RADIUS_M,
                LASER_TICK_POWER,
                queue,
            );
            if p_hits > 0 {
                activities.on_prop_impact(p_hits as u32);
            }
            if !n_hits.is_empty() {
                award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
            }
            vfx.juice.emit_directional(
                origin + dir * 0.9,
                dir,
                0.20,
                ParticleStyle::Spark,
                5,
                Color::from_rgb(1.0, 0.18, 0.26),
                13.5,
                0.11,
                2.6,
            );
        }
    } else {
        vfx.update_laser_visual(false, Vector3::ZERO, Vector3::FORWARD, 1.0);
    }

    if tick.shrink_beam_active {
        let origin = arr_to_vec3(tick.shrink_origin_m);
        let dir = arr_to_vec3(tick.shrink_dir);
        vfx.update_shrink_beam_visual(true, origin, dir, ABILITY_SHRINK_RANGE_M);
        if pulse_ready {
            let p_shrunk = props.shrink_in_beam(
                origin,
                dir,
                ABILITY_SHRINK_RANGE_M,
                ABILITY_SHRINK_RADIUS_M,
                ABILITY_SHRINK_SCALE,
                ABILITY_SHRINK_DURATION_SECS,
            );
            let n_shrunk = npcs.shrink_in_beam(
                origin,
                dir,
                ABILITY_SHRINK_RANGE_M,
                ABILITY_SHRINK_RADIUS_M,
                ABILITY_SHRINK_SCALE,
                ABILITY_SHRINK_DURATION_SECS,
            );
            if p_shrunk > 0 || n_shrunk > 0 {
                ferret.spawn_burst(
                    origin + dir * 2.5,
                    4,
                    Color::from_rgb(0.32, 0.98, 0.72),
                    4.0,
                    0.11,
                );
            }
            vfx.juice.emit_directional(
                origin + dir * 0.9,
                dir,
                0.22,
                ParticleStyle::FloatingGlow,
                4,
                Color::from_rgb(0.24, 0.98, 0.68),
                10.5,
                0.12,
                2.3,
            );
        }
    } else {
        vfx.update_shrink_beam_visual(false, Vector3::ZERO, Vector3::FORWARD, 1.0);
    }

    // 7. DiscoAfro Funky Fever dance floor + Beat Drop finale!
    if tick.disco_active {
        let center = arr_to_vec3(tick.disco_center_m);
        if vfx.disco_ring.is_instance_valid() && vfx.disco_ring.is_inside_tree() {
            let beat = 1.0 + (vfx.vfx_time_secs * 13.0).sin().abs() * 0.14;
            let diam = ABILITY_DISCO_RADIUS_M * 1.15 * beat;
            vfx.disco_ring
                .set_global_position(center + Vector3::new(0.0, 0.18, 0.0));
            vfx.disco_ring
                .set_rotation(Vector3::new(0.0, vfx.vfx_time_secs * 2.6, 0.0));
            vfx.disco_ring.set_scale(Vector3::new(diam, 0.30, diam));
            vfx.disco_ring.set_visible(true);
        }
        if vfx.disco_ball.is_instance_valid() && vfx.disco_ball.is_inside_tree() {
            vfx.disco_ball.set_global_position(
                center + Vector3::new(0.0, 3.2 + (vfx.vfx_time_secs * 5.0).sin() * 0.25, 0.0),
            );
            vfx.disco_ball
                .set_rotation(Vector3::new(0.0, vfx.vfx_time_secs * 4.5, 0.0));
            vfx.disco_ball.set_scale(Vector3::splat(0.95));
            vfx.disco_ball.set_visible(true);
        }
        if pulse_ready {
            npcs.trigger_disco_in_radius(
                center,
                ABILITY_DISCO_RADIUS_M,
                ABILITY_DISCO_DURATION_SECS * 0.5,
            );
            hop_disco_props(props, center, ABILITY_DISCO_RADIUS_M, vfx.vfx_time_secs);
            ferret.spawn_burst(
                center + Vector3::new(0.0, 2.8, 0.0),
                4,
                Color::from_rgb(0.96, 0.42, 0.94),
                4.5,
                0.12,
            );
            vfx.juice
                .emit_confetti(center + Vector3::new(0.0, 2.8, 0.0), 5, 5.2);
        }
        if vfx.sustained_sfx_accum_secs >= SUSTAINED_SFX_REPEAT_SECS {
            vfx.sustained_sfx_accum_secs = 0.0;
            audio.play(SfxKind::DiscoGroove, 0.06, -5.0);
        }
    } else {
        if vfx.disco_ring.is_instance_valid() && vfx.disco_ring.is_visible() {
            vfx.disco_ring.set_visible(false);
        }
        if vfx.disco_ball.is_instance_valid() && vfx.disco_ball.is_visible() {
            vfx.disco_ball.set_visible(false);
        }
    }
    if tick.disco_just_ended_drop {
        let center = arr_to_vec3(tick.disco_center_m) + Vector3::new(0.0, 0.4, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            center,
            ABILITY_DISCO_RADIUS_M,
            ABILITY_DISCO_BEAT_DROP_POWER_MPS,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            center,
            ABILITY_DISCO_RADIUS_M,
            ABILITY_DISCO_BEAT_DROP_POWER_MPS * 0.92,
            queue,
        );
        let disco_pink = Color::from_rgb(1.0, 0.42, 0.90);
        vfx.trigger_ring(center, ABILITY_DISCO_RADIUS_M, RingPaletteSlot::Warm);
        vfx.juice.spawn_impact_shockwave(
            center,
            VFX_COLOR_SLOT_DISCO,
            ABILITY_DISCO_RADIUS_M,
            0.55,
            true,
        );
        vfx.juice
            .emit_confetti(center + Vector3::new(0.0, 0.5, 0.0), 36, 8.2);
        vfx.juice
            .spawn_light_flash(center, disco_pink, 4.8, 12.5, 0.36);
        vfx.juice.trigger_hitstop(0.04);
        ferret.spawn_burst(center, 18, disco_pink, 7.2, 0.16);
        audio.play(SfxKind::DiscoGroove, -0.10, -1.5);
        audio.play(SfxKind::CannonBoom, 0.15, -2.5);
        camera.add_shake(0.46);
        camera.add_fov_punch(6.5);
        let pts = scale_chaos_points(125 + p_hits as u32 * 20, chaos_mult);
        chaos.award_stunt("DISCO BEAT DROP!", pts, Some(nearest_landmark));
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
    }

    // 8. GravityBoots StompQuake Phase-2 slam!
    if tick.gravity_stomp_phase2_fired {
        let center = arr_to_vec3(tick.gravity_stomp_center_m) + Vector3::new(0.0, 0.35, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            center,
            ABILITY_GRAVITY_STOMP_RADIUS_M,
            ABILITY_GRAVITY_STOMP_SLAM_POWER_MPS,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            center,
            ABILITY_GRAVITY_STOMP_RADIUS_M,
            ABILITY_GRAVITY_STOMP_SLAM_POWER_MPS * 0.94,
            queue,
        );
        let purple = Color::from_rgb(0.76, 0.40, 1.0);
        vfx.trigger_ring(
            center,
            ABILITY_GRAVITY_STOMP_RADIUS_M,
            RingPaletteSlot::Purple,
        );
        vfx.juice
            .spawn_impact_shockwave(center, VFX_COLOR_SLOT_PURPLE, 9.5, 0.55, true);
        vfx.juice.emit_burst(
            center,
            ParticleStyle::Smoke,
            16,
            Color::from_rgb(0.88, 0.84, 0.78),
            5.8,
            0.25,
            0.95,
        );
        vfx.juice.emit_burst(
            center,
            ParticleStyle::FloatingGlow,
            24,
            purple,
            8.2,
            0.17,
            2.7,
        );
        vfx.juice.spawn_light_flash(center, purple, 5.2, 14.0, 0.40);
        vfx.juice.trigger_hitstop(0.045);
        vfx.juice.trigger_screen_flash(0.50, [0.72, 0.40, 1.0]);
        ferret.spawn_burst(center, 20, purple, 7.6, 0.17);
        audio.play(SfxKind::CannonBoom, -0.12, -1.0);
        camera.add_shake(0.55);
        camera.add_fov_punch(6.5);
        let pts = scale_chaos_points(150 + p_hits as u32 * 24, chaos_mult);
        chaos.award_stunt("GRAVITY SLAM!", pts, Some(nearest_landmark));
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
    }

    // 9. TornadoTail Ferret Twister sustained conical cyclone + finale fling!
    if tick.tornado_active {
        let center = fpos + Vector3::new(0.0, 0.4, 0.0);
        step_tornado_props(
            props,
            center,
            ABILITY_TORNADO_RADIUS_M,
            ABILITY_TORNADO_PULL_SPEED_MPS,
            ABILITY_TORNADO_SWIRL_SPEED_MPS,
            ABILITY_TORNADO_LIFT_MPS,
            safe_dt,
        );
        let swirled_npcs = npcs.apply_magnet_pull(
            center,
            ABILITY_TORNADO_RADIUS_M,
            ABILITY_TORNADO_PULL_SPEED_MPS,
            ABILITY_TORNADO_SWIRL_SPEED_MPS,
            safe_dt,
        );
        npcs.apply_zero_g_field(
            center,
            ABILITY_TORNADO_RADIUS_M,
            ABILITY_TORNADO_LIFT_MPS * 2.2,
            safe_dt,
        );
        if swirled_npcs > 0 && pulse_ready {
            activities.on_ragdoll(swirled_npcs as u32);
        }
        if vfx.tornado_cone.is_instance_valid() && vfx.tornado_cone.is_inside_tree() {
            let spin = vfx.vfx_time_secs * 9.5;
            let wobble = 1.0 + (vfx.vfx_time_secs * 11.0).sin() * 0.08;
            // Inverted cone: apex near ground, wide funnel mouth overhead.
            let basis = Basis::from_euler(
                godot::builtin::EulerOrder::YXZ,
                Vector3::new(std::f32::consts::PI, spin, 0.0),
            )
            .scaled(Vector3::new(5.6 * wobble, 6.8, 5.6 * wobble));
            vfx.tornado_cone.set_global_transform(Transform3D::new(
                basis,
                center + Vector3::new(0.0, 3.2, 0.0),
            ));
            vfx.tornado_cone.set_visible(true);
        }
        if vfx.tornado_ring.is_instance_valid() && vfx.tornado_ring.is_inside_tree() {
            let spin = -vfx.vfx_time_secs * 8.0;
            vfx.tornado_ring.set_global_position(
                center + Vector3::new(0.0, 1.8 + (vfx.vfx_time_secs * 6.0).sin() * 0.8, 0.0),
            );
            vfx.tornado_ring
                .set_rotation(Vector3::new(0.15 * spin.cos(), spin, 0.15 * spin.sin()));
            vfx.tornado_ring.set_scale(Vector3::new(5.2, 0.42, 5.2));
            vfx.tornado_ring.set_visible(true);
        }
        if pulse_ready {
            ferret.spawn_burst(
                center + Vector3::new(0.0, 1.5, 0.0),
                4,
                Color::from_rgb(0.84, 0.96, 1.0),
                6.2,
                0.12,
            );
            vfx.juice.emit_burst(
                center + Vector3::new(0.0, 1.4, 0.0),
                ParticleStyle::Smoke,
                4,
                Color::from_rgb(0.86, 0.96, 1.0),
                4.8,
                0.22,
                1.0,
            );
        }
        if vfx.sustained_sfx_accum_secs >= SUSTAINED_SFX_REPEAT_SECS {
            vfx.sustained_sfx_accum_secs = 0.0;
            audio.play(SfxKind::WindWhoosh, 0.02, -4.5);
        }
    } else {
        if vfx.tornado_cone.is_instance_valid() && vfx.tornado_cone.is_visible() {
            vfx.tornado_cone.set_visible(false);
        }
        if vfx.tornado_ring.is_instance_valid() && vfx.tornado_ring.is_visible() {
            vfx.tornado_ring.set_visible(false);
        }
    }
    if tick.tornado_just_ended_fling {
        let center = fpos + Vector3::new(0.0, 0.5, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            center,
            ABILITY_TORNADO_RADIUS_M,
            ABILITY_TORNADO_FLING_POWER_MPS,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            center,
            ABILITY_TORNADO_RADIUS_M,
            ABILITY_TORNADO_FLING_POWER_MPS * 0.94,
            queue,
        );
        let cyan = Color::from_rgb(0.45, 0.94, 1.0);
        vfx.trigger_ring(center, ABILITY_TORNADO_RADIUS_M, RingPaletteSlot::Cyan);
        vfx.juice.spawn_impact_shockwave(
            center,
            VFX_COLOR_SLOT_CYAN,
            ABILITY_TORNADO_RADIUS_M,
            0.54,
            true,
        );
        vfx.juice
            .emit_burst(center, ParticleStyle::Spark, 24, cyan, 8.8, 0.16, 2.5);
        vfx.juice.spawn_light_flash(center, cyan, 4.6, 12.0, 0.34);
        vfx.juice.trigger_hitstop(0.04);
        ferret.spawn_burst(center, 18, cyan, 7.4, 0.16);
        audio.play(SfxKind::CannonBoom, 0.08, -2.0);
        camera.add_shake(0.48);
        camera.add_fov_punch(6.5);
        let pts = scale_chaos_points(130 + p_hits as u32 * 22, chaos_mult);
        chaos.award_stunt("TWISTER FLING!", pts, Some(nearest_landmark));
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
    }

    // 10. GrapplePlunger taut tether visual.
    let tether_start = fpos + Vector3::new(0.0, 0.45, 0.0) + fwd * 0.35;
    let tether_end = arr_to_vec3(tick.plunger_target_m);
    vfx.update_tether_visual(tick.plunger_tether_active, tether_start, tether_end);

    // 11. SpringBoots Pogo Slam touchdown shockwave!
    if tick.pogo_slam_landed {
        let center = fpos + Vector3::new(0.0, 0.3, 0.0);
        let p_hits = props.apply_radial_impulse_with_freeze(
            center,
            ABILITY_POGO_SLAM_RADIUS_M,
            POGO_SLAM_POWER,
            queue,
        );
        let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
            center,
            ABILITY_POGO_SLAM_RADIUS_M,
            POGO_SLAM_POWER * 0.92,
            queue,
        );
        let orange = Color::from_rgb(1.0, 0.56, 0.20);
        vfx.trigger_ring(center, ABILITY_POGO_SLAM_RADIUS_M, RingPaletteSlot::Gold);
        vfx.juice
            .spawn_impact_shockwave(center, VFX_COLOR_SLOT_GOLD, 9.5, 0.55, true);
        vfx.juice.emit_burst(
            center,
            ParticleStyle::Smoke,
            16,
            Color::from_rgb(0.90, 0.86, 0.76),
            5.6,
            0.24,
            0.95,
        );
        vfx.juice
            .emit_burst(center, ParticleStyle::Spark, 22, orange, 8.6, 0.16, 2.6);
        vfx.juice.spawn_light_flash(center, orange, 4.8, 12.0, 0.36);
        vfx.juice.trigger_hitstop(0.04);
        vfx.juice.trigger_screen_flash(0.45, [1.0, 0.65, 0.22]);
        ferret.spawn_burst(center, 18, orange, 6.8, 0.16);
        audio.play(SfxKind::CannonBoom, 0.10, -2.0);
        camera.add_shake(0.48);
        camera.add_fov_punch(6.5);
        let pts = scale_chaos_points(120 + p_hits as u32 * 22, chaos_mult);
        chaos.award_stunt("POGO SLAM!", pts, Some(nearest_landmark));
        award_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
        if p_hits > 0 {
            activities.on_prop_impact(p_hits as u32);
        }
    }

    // 12. Step lazily-initialized Splatiens, Banana Peels, Firework rockets, and Pack 2..4B gizmos!
    if let Some(splatiens) = &mut vfx.splatiens {
        splatiens.step(
            safe_dt,
            props,
            npcs,
            ferret,
            audio,
            map,
            world_host,
            &mut vfx.juice,
        );
    }
    if let Some(bananas) = &mut vfx.bananas {
        bananas.step(
            world_dt,
            props,
            npcs,
            ferret,
            chaos,
            activities,
            audio,
            nearest_landmark,
            &mut vfx.juice,
        );
    }
    if let Some(fireworks) = &mut vfx.fireworks {
        fireworks.step(
            safe_dt,
            props,
            npcs,
            queue,
            ferret,
            chaos,
            activities,
            audio,
            camera,
            map,
            world_host,
            nearest_landmark,
            &mut vfx.juice,
        );
    }
    vfx.pack2.step(
        safe_dt,
        world_dt,
        &tick,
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
        &mut vfx.juice,
    );
    vfx.pack3a.step(
        safe_dt,
        &tick,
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
        &mut vfx.juice,
    );
    vfx.pack3b.step(
        safe_dt,
        &tick,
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
        &mut vfx.juice,
    );
    vfx.pack4a.step(
        safe_dt,
        &tick,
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
        &mut vfx.juice,
    );
    vfx.pack4b.step(
        safe_dt,
        &tick,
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
        &mut vfx.juice,
    );

    // 13. Expanding shockwave rings, Whoopee stink dome, Broadside cannonballs, and WorldVfxJuice!
    if vfx.whoopee_stink_timer_secs > 0.0 {
        vfx.whoopee_stink_timer_secs = (vfx.whoopee_stink_timer_secs - safe_dt).max(0.0);
        if vfx.whoopee_stink_dome.is_instance_valid() {
            if vfx.whoopee_stink_timer_secs <= 0.0 {
                vfx.whoopee_stink_dome.set_visible(false);
            } else if vfx.whoopee_stink_dome.is_inside_tree() {
                let frac = 1.0
                    - (vfx.whoopee_stink_timer_secs / WHOOPEE_STINK_DOME_DURATION_SECS)
                        .clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - frac).powi(2);
                let diam = (1.6 + vfx.whoopee_stink_radius_m * 1.8 * ease) * (1.0 - frac * 0.18);
                vfx.whoopee_stink_dome.set_global_position(
                    vfx.whoopee_stink_center + Vector3::new(0.0, frac * 1.4, 0.0),
                );
                vfx.whoopee_stink_dome
                    .set_scale(Vector3::splat(diam.max(0.4)));
            }
        }
    }
    if vfx.ring_timer_secs > 0.0 {
        vfx.ring_timer_secs = (vfx.ring_timer_secs - safe_dt).max(0.0);
        if vfx.shockwave_ring.is_instance_valid() {
            if vfx.ring_timer_secs <= 0.0 {
                vfx.shockwave_ring.set_visible(false);
            } else if vfx.shockwave_ring.is_inside_tree() {
                let frac = 1.0 - (vfx.ring_timer_secs / vfx.ring_duration_secs).clamp(0.0, 1.0);
                let cur_radius = 0.6 + (vfx.ring_target_radius_m - 0.6) * frac;
                let diam = cur_radius * 2.0;
                let thickness = (0.42 * (1.0 - frac * 0.65)).max(0.10);
                vfx.shockwave_ring.set_global_position(vfx.ring_center);
                vfx.shockwave_ring
                    .set_scale(Vector3::new(diam, thickness, diam));
            }
        }
    }
    if vfx.freeze_shatter_timer_secs > 0.0 {
        vfx.freeze_shatter_timer_secs = (vfx.freeze_shatter_timer_secs - safe_dt).max(0.0);
        if vfx.freeze_shatter_ring.is_instance_valid() {
            if vfx.freeze_shatter_timer_secs <= 0.0 {
                vfx.freeze_shatter_ring.set_visible(false);
            } else if vfx.freeze_shatter_ring.is_inside_tree() {
                let frac = 1.0
                    - (vfx.freeze_shatter_timer_secs / FREEZE_SHATTER_DURATION_SECS)
                        .clamp(0.0, 1.0);
                let diam = (1.5 + 22.0 * frac) * 2.0;
                let thickness = (0.58 * (1.0 - frac * 0.72)).max(0.10);
                vfx.freeze_shatter_ring
                    .set_global_position(vfx.freeze_shatter_center);
                vfx.freeze_shatter_ring
                    .set_scale(Vector3::new(diam, thickness, diam));
            }
        }
    }

    if vfx.cannonball_timer_secs > 0.0 {
        vfx.cannonball_timer_secs = (vfx.cannonball_timer_secs - safe_dt).max(0.0);
        let visible = vfx.cannonball_timer_secs > 0.0;
        for i in 0..CANNONBALL_COUNT {
            vfx.cannonball_states[i].vel.y -= CANNONBALL_GRAVITY_MPS2 * safe_dt;
            vfx.cannonball_states[i].pos += vfx.cannonball_states[i].vel * safe_dt;
            if vfx.cannonballs[i].is_instance_valid() {
                vfx.cannonballs[i].set_visible(visible);
                if visible && vfx.cannonballs[i].is_inside_tree() {
                    vfx.cannonballs[i].set_global_position(vfx.cannonball_states[i].pos);
                }
            }
        }
    }

    // 14. Step pooled world juice (512 particles, 4 dynamic lights, double shockwaves, lightning, afterimages, screen FX).
    vfx.juice.step(safe_dt);
}

fn hop_disco_props(
    props: &mut PropWorld,
    center: Vector3,
    radius_m: f32,
    beat_phase: f32,
) -> usize {
    if props.is_time_frozen() {
        return 0;
    }
    let center_arr = [center.x, center.y, center.z];
    let scale = props.time_scale();
    let mut bounced = 0_usize;
    for p in &mut props.props {
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            continue;
        }
        let pos = p.body.get_global_position();
        let Some(hop) =
            compute_disco_hop_vel(center_arr, [pos.x, pos.y, pos.z], radius_m, beat_phase)
        else {
            continue;
        };
        let cur = p.body.get_linear_velocity();
        if !cur.is_finite() {
            continue;
        }
        p.body.set_sleeping(false);
        let next = clamp_vec3_len(
            [
                cur.x * 0.4 + hop[0] * scale,
                cur.y.max(hop[1] * scale),
                cur.z * 0.4 + hop[2] * scale,
            ],
            PROP_MAX_SPEED_MPS,
        );
        p.body.set_linear_velocity(arr_to_vec3(next));
        bounced += 1;
    }
    bounced
}

fn step_tornado_props(
    props: &mut PropWorld,
    center: Vector3,
    radius_m: f32,
    pull_speed_mps: f32,
    swirl_speed_mps: f32,
    lift_mps: f32,
    dt: f32,
) -> usize {
    if props.is_time_frozen() {
        return 0;
    }
    let center_arr = [center.x, center.y, center.z];
    let safe_dt = dt.clamp(0.0, 0.1);
    let alpha = (1.0 - (-TORNADO_VEL_BLEND_RATE_PER_S * safe_dt).exp()).clamp(0.0, 1.0);
    let t_scale = props.time_scale();
    let mut swirled = 0_usize;
    for p in &mut props.props {
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            continue;
        }
        let pos = p.body.get_global_position();
        let Some(desired) = compute_tornado_funnel_vel(
            center_arr,
            [pos.x, pos.y, pos.z],
            radius_m,
            pull_speed_mps,
            swirl_speed_mps,
            lift_mps,
        ) else {
            continue;
        };
        let cur = p.body.get_linear_velocity();
        if !cur.is_finite() {
            continue;
        }
        let blended = clamp_vec3_len(
            [
                cur.x + (desired[0] * t_scale - cur.x) * alpha,
                cur.y + (desired[1] * t_scale - cur.y) * alpha,
                cur.z + (desired[2] * t_scale - cur.z) * alpha,
            ],
            PROP_MAX_SPEED_MPS,
        );
        p.body.set_sleeping(false);
        p.body.set_linear_velocity(arr_to_vec3(blended));
        swirled += 1;
    }
    swirled
}

fn make_vfx_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<godot::classes::ArrayMesh>,
    mat: &Gd<Material>,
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
        let pts = scale_chaos_points(base_pts, chaos_mult);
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

#[inline]
fn arr_to_vec3(v: [f32; 3]) -> Vector3 {
    Vector3::new(v[0], v[1], v[2])
}

/// Scale base chaos points by the player's equipped `chaos_score_mult()`, preserving at least 1 point.
pub fn scale_chaos_points(base_points: u32, chaos_score_mult: f32) -> u32 {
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

/// Convert an ability's vertical m/s lift into the dimensionless upward bias expected by `PropWorld::apply_cone_impulse`.
pub fn cone_up_lift_bias(up_lift_mps: f32, power: f32) -> f32 {
    if !up_lift_mps.is_finite() || !power.is_finite() {
        return 0.30;
    }
    (up_lift_mps / power.max(1.0)).clamp(0.15, 0.95)
}

/// Canonical signature SFX associated with each of the 150 wearable active abilities.
pub const fn primary_sfx_for_wearable(kind: GearKind) -> SfxKind {
    match kind {
        GearKind::RedSoloCup => SfxKind::PlungerPop,
        GearKind::YellowRollerSkates => SfxKind::WindWhoosh,
        GearKind::GoldenLadle => SfxKind::LadleClang,
        GearKind::HardHat => SfxKind::WoodCrash,
        GearKind::SpaceHelmet => SfxKind::MagnetHum,
        GearKind::SodaJetpack => SfxKind::CannonBoom,
        GearKind::CaptainHat => SfxKind::CannonBoom,
        GearKind::WizardHat => SfxKind::MagicChime,
        GearKind::CrownOfChaos => SfxKind::LandmarkFanfare,
        GearKind::LaserVisor => SfxKind::LaserZap,
        GearKind::GooglyGlasses => SfxKind::Dook,
        GearKind::SnorkelMask => SfxKind::Splash,
        GearKind::RubberDuckFloatie => SfxKind::BoingSpring,
        GearKind::MagnetPack => SfxKind::MagnetHum,
        GearKind::GliderWings => SfxKind::WindWhoosh,
        GearKind::SpringBoots => SfxKind::BoingSpring,
        GearKind::MoonFlippers => SfxKind::Splash,
        GearKind::LeafBlower => SfxKind::WindWhoosh,
        GearKind::TubaHorn => SfxKind::TubaHonk,
        GearKind::GrapplePlunger => SfxKind::PlungerPop,
        GearKind::ChronoGoggles => SfxKind::TimeSlowDown,
        GearKind::ChronoStopwatch => SfxKind::TimeStopTick,
        GearKind::SplatienBlaster => SfxKind::SplatienSplat,
        GearKind::FireworksPack => SfxKind::FireworkWhistle,
        GearKind::DiscoAfro => SfxKind::DiscoGroove,
        GearKind::BananaPeelBelt => SfxKind::SlipWhistle,
        GearKind::BowlingHelmet => SfxKind::BowlingStrike,
        GearKind::GravityBoots => SfxKind::CannonBoom,
        GearKind::ShrinkRayGoggles => SfxKind::ShrinkZap,
        GearKind::TornadoTail => SfxKind::WindWhoosh,
        GearKind::FerretzillaHood => SfxKind::KaijuRoar,
        GearKind::MimeBeret => SfxKind::MimeGlassBonk,
        GearKind::PsiCraneVisor => SfxKind::PsiHum,
        GearKind::CryoBreathMask => SfxKind::CryoFreeze,
        GearKind::MassScramblerMonocle => SfxKind::PsiHum,
        GearKind::BubbleWandRing => SfxKind::BubblePop,
        GearKind::RedDotSpecs => SfxKind::LaserZap,
        GearKind::HoloHamsterPack => SfxKind::BoingSpring,
        GearKind::WhoopeeCushionPack => SfxKind::WhoopeeFart,
        GearKind::VendingMachinePack => SfxKind::VendingCrash,
        GearKind::MachSneakers => SfxKind::WindWhoosh,
        GearKind::TectonicGreaves => SfxKind::CannonBoom,
        GearKind::ClownShoes => SfxKind::ClownHonk,
        GearKind::SnapBrickSlippers => SfxKind::BrickYowch,
        GearKind::RoombaPaws => SfxKind::MagnetHum,
        GearKind::ShoelaceSneakers => SfxKind::SlipWhistle,
        GearKind::WormholeWand => SfxKind::PortalWhoosh,
        GearKind::MjolnirHammer => SfxKind::ThunderRecall,
        GearKind::KatamariCone => SfxKind::BubblePop,
        GearKind::CheckoutScanner => SfxKind::ScannerBeep,
        // Pack 3 Head (50..60)
        GearKind::NanoNoodleHelmet => SfxKind::ShrinkZap,
        GearKind::ShadowDookHeadband => SfxKind::Dook,
        GearKind::TeslaStaticHelmet => SfxKind::ElectricZap,
        GearKind::RoosterCrown => SfxKind::ChickenStampede,
        GearKind::PinataSombrero => SfxKind::PinataBurst,
        GearKind::ConductorCap => SfxKind::TrainWhistle,
        GearKind::BeehiveWig => SfxKind::BeeBuzz,
        GearKind::WifiRouterCrown => SfxKind::ElectricZap,
        GearKind::TinfoilHat => SfxKind::UfoBeam,
        GearKind::TrafficWardenCap => SfxKind::TrainWhistle,
        // Pack 3 Face (60..70)
        GearKind::QuantumSwapShades => SfxKind::PortalWhoosh,
        GearKind::PhaseShiftVisor => SfxKind::PortalWhoosh,
        GearKind::WatermelonSmile => SfxKind::PlungerPop,
        GearKind::PartyKazooMask => SfxKind::ClownHonk,
        GearKind::FrogTongueSnout => SfxKind::PlungerPop,
        GearKind::SpaghettiMustache => SfxKind::WoodCrash,
        GearKind::BedsheetGhostMask => SfxKind::MagicChime,
        GearKind::SnoozeSleepMask => SfxKind::ActivityChime,
        GearKind::RingLightShades => SfxKind::ScannerBeep,
        GearKind::HoaReadingGlasses => SfxKind::ReceiptWhip,
        // Pack 3 Back (70..80)
        GearKind::RecallLoopThruster => SfxKind::TimeResumeBoom,
        GearKind::ElasticNoodleRig => SfxKind::BoingSpring,
        GearKind::JumpPadDispenser => SfxKind::BoingSpring,
        GearKind::PocketVoidPack => SfxKind::CannonBoom,
        GearKind::PopcornKettlePack => SfxKind::BubbleWrapPop,
        GearKind::TubeManPack => SfxKind::WindWhoosh,
        GearKind::BubbleWrapCape => SfxKind::BubbleWrapPop,
        GearKind::EspressoIvPack => SfxKind::ElectricZap,
        GearKind::SockThiefCape => SfxKind::WindWhoosh,
        GearKind::VelvetRopeBelt => SfxKind::ActivityChime,
        // Pack 3 Paws (80..90)
        GearKind::MagClingWalkers => SfxKind::MagnetHum,
        GearKind::HorizonFlipperPaws => SfxKind::PsiHum,
        GearKind::ZeroFrictionBooties => SfxKind::CryoFreeze,
        GearKind::HardLightPaws => SfxKind::LaserZap,
        GearKind::SharkChompSlippers => SfxKind::Splash,
        GearKind::JackInBoxClogs => SfxKind::BoingSpring,
        GearKind::WaffleIronStompers => SfxKind::WoodCrash,
        GearKind::DadSocksSandals => SfxKind::TubaHonk,
        GearKind::WetCementBoots => SfxKind::SplatienSplat,
        GearKind::DiggingPaws => SfxKind::WoodCrash,
        // Pack 3 Hand (90..100)
        GearKind::BoomerangDisc => SfxKind::LadleClang,
        GearKind::HyperWinchCoupler => SfxKind::ElectricZap,
        GearKind::HeliumBalloonBunch => SfxKind::BalloonSqueak,
        GearKind::CustardPiePlatter => SfxKind::PieSplat,
        GearKind::RubberChicken => SfxKind::RubberSquawk,
        GearKind::GiantFoamFinger => SfxKind::AirhornCheer,
        GearKind::DadBbqTongs => SfxKind::TongClack,
        GearKind::KaraokeMic => SfxKind::KaraokeSinging,
        GearKind::TaxAuditBriefcase => SfxKind::WoodCrash,
        GearKind::EndlessReceipt => SfxKind::ReceiptWhip,
        // Pack 4 Head (100..110)
        GearKind::PinballBumperCrown => SfxKind::PinballDing,
        GearKind::StormcloudBeanie => SfxKind::ElectricZap,
        GearKind::DominoTopHat => SfxKind::DominoClack,
        GearKind::JugglerJesterCap => SfxKind::MagicChime,
        GearKind::CuckooClockHelm => SfxKind::CuckooChime,
        GearKind::MoleMinerHelmet => SfxKind::MoleDig,
        GearKind::OrbitalDishBeanie => SfxKind::OrbitalIon,
        GearKind::PuppeteerBeret => SfxKind::MagicChime,
        GearKind::ChopperBeanie => SfxKind::HeliRotor,
        GearKind::VolcanoTikiCrown => SfxKind::VolcanoMortar,
        // Pack 4 Face (110..120)
        GearKind::KaleidoscopeGoggles => SfxKind::MagnetHum,
        GearKind::XRayBlueprintSpecs => SfxKind::ScannerBeep,
        GearKind::AuctioneerMonocle => SfxKind::AuctionGavel,
        GearKind::PeriscopeVisor => SfxKind::TorpedoSonar,
        GearKind::Cinema3DGlasses => SfxKind::MagicChime,
        GearKind::ArcWelderMask => SfxKind::ArcWelder,
        GearKind::OperaSniperGlasses => SfxKind::AnvilClang,
        GearKind::SudsFoamBeard => SfxKind::BubblePop,
        GearKind::HypnoParadeSpecs => SfxKind::DiscoGroove,
        GearKind::ThermalLockNvgs => SfxKind::ScannerBeep,
        // Pack 4 Back (120..130)
        GearKind::SeesawPlankPack => SfxKind::BoingSpring,
        GearKind::ConveyorBeltPack => SfxKind::ConveyorHum,
        GearKind::ChromeToasterPack => SfxKind::ToasterDing,
        GearKind::StuntKitePack => SfxKind::WindWhoosh,
        GearKind::ZiplineSpoolPack => SfxKind::ZiplineZip,
        GearKind::PaintballSentryPack => SfxKind::PaintballSplat,
        GearKind::StuntRampPack => SfxKind::BoingSpring,
        GearKind::BouncyCastlePack => SfxKind::BoingSpring,
        GearKind::HotPotatoBombPack => SfxKind::HotPotatoTick,
        GearKind::RailCannonPack => SfxKind::OrbitalIon,
        // Pack 4 Paws (130..140)
        GearKind::IceRinkBlades => SfxKind::CryoFreeze,
        GearKind::SuctionOctoPaws => SfxKind::PlungerPop,
        GearKind::QuicksandSandals => SfxKind::MoleDig,
        GearKind::VelcroStackSocks => SfxKind::WoodCrash,
        GearKind::MeteorCraterBoots => SfxKind::VolcanoMortar,
        GearKind::TapDanceOxfords => SfxKind::DominoClack,
        GearKind::CoasterLoopSkates => SfxKind::CoasterLoop,
        GearKind::CircusStiltPaws => SfxKind::BoingSpring,
        GearKind::PinballFlipperShoes => SfxKind::PinballDing,
        GearKind::BubbleElevatorBoots => SfxKind::BubblePop,
        // Pack 4 Hand (140..150)
        GearKind::AnglerFishingRod => SfxKind::FishingReel,
        GearKind::WreckingBallCrane => SfxKind::WreckingGong,
        GearKind::CometYoYo => SfxKind::WindWhoosh,
        GearKind::AlpineCheeseWheel => SfxKind::BowlingStrike,
        GearKind::BoxingGloveTrap => SfxKind::BoxingPow,
        GearKind::MaestroBaton => SfxKind::OrchestraHarp,
        GearKind::PartyDroneRemote => SfxKind::HeliRotor,
        GearKind::CartoonPaintRoller => SfxKind::PaintballSplat,
        GearKind::TitanSlingshot => SfxKind::SlingshotTwang,
        GearKind::ChaosSnowglobe => SfxKind::SnowglobeChime,
    }
}

/// Construct a right-handed orthonormal `Basis` whose `+Y` column aligns with `axis_y` without gimbal lock.
fn basis_align_y(axis_y: Vector3) -> Basis {
    let cols = basis_align_y_cols([axis_y.x, axis_y.y, axis_y.z]);
    Basis::from_cols(
        arr_to_vec3(cols[0]),
        arr_to_vec3(cols[1]),
        arr_to_vec3(cols[2]),
    )
}

/// Construct a local-scaled `Basis` whose `+Y` axis aligns with `axis_y` and local axes scale by `local_scale`.
fn basis_align_y_scaled(axis_y: Vector3, local_scale: Vector3) -> Basis {
    let cols = basis_align_y_cols([axis_y.x, axis_y.y, axis_y.z]);
    Basis::from_cols(
        arr_to_vec3(cols[0]) * local_scale.x,
        arr_to_vec3(cols[1]) * local_scale.y,
        arr_to_vec3(cols[2]) * local_scale.z,
    )
}

/// Pure-Rust orthonormal basis column solver (`[col_x, col_y, col_z]`) aligning `+Y` to `axis_y`.
fn basis_align_y_cols(axis_y: [f32; 3]) -> [[f32; 3]; 3] {
    let lsq = axis_y[0] * axis_y[0] + axis_y[1] * axis_y[1] + axis_y[2] * axis_y[2];
    let up = if lsq > 1e-6 && lsq.is_finite() {
        let inv = lsq.sqrt().recip();
        [axis_y[0] * inv, axis_y[1] * inv, axis_y[2] * inv]
    } else {
        [0.0, 1.0, 0.0]
    };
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
    let rx_inv = (rx[0] * rx[0] + rx[1] * rx[1] + rx[2] * rx[2])
        .sqrt()
        .recip();
    let x = [rx[0] * rx_inv, rx[1] * rx_inv, rx[2] * rx_inv];
    let z = [
        x[1] * up[2] - x[2] * up[1],
        x[2] * up[0] - x[0] * up[2],
        x[0] * up[1] - x[1] * up[0],
    ];
    [x, up, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_chaos_points_and_cone_lift_bias_stay_safe_and_bounded() {
        assert_eq!(scale_chaos_points(0, 1.5), 0);
        assert_eq!(scale_chaos_points(100, 1.45), 145);
        assert_eq!(scale_chaos_points(100, f32::NAN), 100);
        assert_eq!(scale_chaos_points(100, 10.0), 400);

        let bias = cone_up_lift_bias(7.5, 26.0);
        assert!((bias - (7.5 / 26.0)).abs() < 1e-4);
        assert!((cone_up_lift_bias(f32::NAN, 20.0) - 0.30).abs() < 1e-6);
    }

    #[test]
    fn basis_align_y_cols_is_right_handed_orthonormal_for_all_axes() {
        let cases = [
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            [0.6, 0.8, 0.0],
            [1.0, 2.0, -3.0],
            [0.0, 0.0, 0.0],
        ];
        for axis in cases {
            let [x, y, z] = basis_align_y_cols(axis);
            let lx = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
            let ly = (y[0] * y[0] + y[1] * y[1] + y[2] * y[2]).sqrt();
            let lz = (z[0] * z[0] + z[1] * z[1] + z[2] * z[2]).sqrt();
            assert!((lx - 1.0).abs() < 1e-4 && (ly - 1.0).abs() < 1e-4 && (lz - 1.0).abs() < 1e-4);
            let det = x[0] * (y[1] * z[2] - y[2] * z[1]) - x[1] * (y[0] * z[2] - y[2] * z[0])
                + x[2] * (y[0] * z[1] - y[1] * z[0]);
            assert!(
                (det - 1.0).abs() < 1e-4,
                "expected det +1 for {axis:?}, got {det}"
            );
        }
    }

    #[test]
    fn every_wearable_maps_to_a_valid_sfx_kind() {
        for kind in GearKind::ALL {
            let sfx = primary_sfx_for_wearable(kind);
            assert!((sfx as usize) < SfxKind::COUNT);
        }
    }
}
