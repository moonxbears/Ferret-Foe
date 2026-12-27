//! Zero-allocation pooled 3D projectile and trap rigs for wearable `[V]` abilities:
//! sticky alien octopuses (`SplatienPool`), comedic ground traps (`BananaPeelPool`), and
//! spiraling multi-color bottle-rockets (`FireworksPool`).
//!
//! All nodes are allocated once at startup strictly from shared [`MeshCache`],
//! [`MaterialPalette`], and canonical [`build_splatien_octopus_node`] — zero runtime material
//! or mesh allocations, panic-free FFI, and fixed-tick 60 Hz Jolt physics integration.

use crate::game::activities::ActivityTracker;
use crate::game::audio::{AudioBank, SfxKind};
use crate::game::manager::ChaosManager;
use crate::game::vfx_particles::{
    ParticleStyle, VFX_COLOR_SLOT_GOLD, VFX_COLOR_SLOT_LIME, WorldVfxJuice,
};
use crate::physics::props::PropWorld;
use crate::physics::ragdoll_npc::NpcWorld;
use crate::physics::time_freeze::DeferredTimeStopQueue;
use crate::physics::tuning::CAMERA_COLLISION_MASK;
use crate::player::camera::OrbitCamera;
use crate::player::ferret::FerretAgent;
use crate::player::gear::{
    ABILITY_BANANA_MAX_LIVE, ABILITY_FIREWORKS_COUNT, ABILITY_SPLATIEN_HIT_RADIUS_M,
    ABILITY_SPLATIEN_MAX_STUCK, build_splatien_octopus_node, compute_banana_peel_drop_offsets,
    compute_firework_spiral_vel,
};
use crate::world::landmarks::LandmarkId;
use crate::world::map::IslandMap;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{ArrayMesh, MeshInstance3D, Node3D, PhysicsRayQueryParameters3D, StandardMaterial3D};
use godot::prelude::*;

const SPLATIEN_POOL_CAP: usize = ABILITY_SPLATIEN_MAX_STUCK;
const SPLATIEN_GRAVITY_MPS2: f32 = 12.0;
const SPLATIEN_MAX_FLIGHT_SECS: f32 = 4.0;
const SPLATIEN_VISUAL_SCALE: f32 = 0.92;
const SPLATIEN_WIGGLE_FREQ_RAD_S: f32 = 10.5;
const SPLATIEN_CHAIN_FX_STEP_SECS: f32 = 0.055;
const SPLATIEN_SINGLE_CHAOS_PTS: u32 = 110;
const SPLATIEN_CHAIN_PER_EXTRA_PTS: u32 = 75;

const BANANA_POOL_CAP: usize = ABILITY_BANANA_MAX_LIVE;
const BANANA_ARM_DELAY_SECS: f32 = 0.14;
const BANANA_LIFETIME_SECS: f32 = 28.0;
const BANANA_INDOOR_FLOOR_THRESHOLD_M: f32 = 0.85;

const FIREWORK_POOL_CAP: usize = ABILITY_FIREWORKS_COUNT;
const FIREWORK_FUSE_SECS: f32 = 0.85;
const FIREWORK_HIT_RADIUS_M: f32 = 0.55;
const FIREWORK_TRAIL_INTERVAL_SECS: f32 = 0.07;

const MAX_VOICES_PER_BURST: usize = 2;

/// Pure-Rust chaos score bonus for detonating `count` planted Splatiens simultaneously.
pub fn compute_splatien_chain_bonus_points(count: usize, chaos_score_mult: f32) -> u32 {
    if count == 0 {
        return 0;
    }
    let mult = if chaos_score_mult.is_finite() {
        chaos_score_mult.clamp(1.0, 4.0)
    } else {
        1.0
    };
    let raw = SPLATIEN_SINGLE_CHAOS_PTS
        .saturating_add(((count - 1) as u32).saturating_mul(SPLATIEN_CHAIN_PER_EXTRA_PTS));
    ((raw as f32) * mult).round().max(1.0) as u32
}

/// Pure-Rust floor placement height for a dropped Banana Peel (respects elevated indoor floors).
pub fn compute_peel_ground_y(origin_y_m: f32, terrain_y_m: f32) -> f32 {
    if !origin_y_m.is_finite() {
        return if terrain_y_m.is_finite() {
            terrain_y_m + 0.05
        } else {
            0.05
        };
    }
    if !terrain_y_m.is_finite() || origin_y_m > terrain_y_m + BANANA_INDOOR_FLOOR_THRESHOLD_M {
        origin_y_m + 0.04
    } else {
        terrain_y_m + 0.05
    }
}

/// Pure-Rust squash-and-stretch wiggle scale `[sx, sy, sz]` for a stuck pulsing Splatien octopus.
pub fn compute_splatien_wiggle_scale(age_secs: f32, seed: f32) -> [f32; 3] {
    let t = if age_secs.is_finite() { age_secs } else { 0.0 };
    let s = if seed.is_finite() { seed } else { 0.0 };
    let wave = (t * SPLATIEN_WIGGLE_FREQ_RAD_S + s).sin();
    let squash = SPLATIEN_VISUAL_SCALE * (1.0 + 0.14 * wave);
    let stretch = SPLATIEN_VISUAL_SCALE * (1.0 - 0.10 * wave);
    [squash, stretch, squash]
}

// ---------------------------------------------------------------------------
// 1. SplatienPool — 12 pooled sticky cute alien octopuses
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
enum SplatienState {
    Inactive,
    Flying {
        pos: Vector3,
        vel: Vector3,
        age_secs: f32,
    },
    StuckWorld {
        pos: Vector3,
        basis: Basis,
        age_secs: f32,
    },
    StuckProp {
        prop_rid_id: u64,
        local_offset: Vector3,
        local_basis: Basis,
        last_world_pos: Vector3,
        age_secs: f32,
    },
    StuckNpc {
        npc_id: u64,
        local_offset: Vector3,
        local_basis: Basis,
        last_world_pos: Vector3,
        age_secs: f32,
    },
}

struct SplatienSlot {
    node: Gd<Node3D>,
    state: SplatienState,
    blast_radius_m: f32,
    blast_power_mps: f32,
    wiggle_seed: f32,
    spawn_order: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct PendingPopFx {
    active: bool,
    pos: Vector3,
    delay_secs: f32,
    pitch_step: f32,
}

/// Pooled 12-slot sticky alien octopus launcher & chain-detonator (zero runtime allocs).
pub struct SplatienPool {
    slots: [SplatienSlot; SPLATIEN_POOL_CAP],
    pending_fx: [PendingPopFx; SPLATIEN_POOL_CAP],
    next_spawn_order: u64,
    ray_query: Gd<PhysicsRayQueryParameters3D>,
    scratch_npc_hits: Vec<(Option<LandmarkId>, bool)>,
}

impl SplatienPool {
    /// Pre-allocate all 12 canonical [`build_splatien_octopus_node`] visual rigs under `parent`.
    pub fn new(parent: &mut Gd<Node3D>, mats: &MaterialPalette, mesh_cache: &MeshCache) -> Self {
        let slots = std::array::from_fn(|i| {
            let mut node = build_splatien_octopus_node(mats, mesh_cache);
            node.set_name(&format!("WorldSplatien_{i}"));
            node.set_visible(false);
            parent.add_child(&node);
            SplatienSlot {
                node,
                state: SplatienState::Inactive,
                blast_radius_m: 5.2,
                blast_power_mps: 22.0,
                wiggle_seed: (i as f32) * 1.37,
                spawn_order: 0,
            }
        });
        let mut ray_query = PhysicsRayQueryParameters3D::new_gd();
        ray_query.set_collision_mask(CAMERA_COLLISION_MASK);
        ray_query.set_hit_from_inside(false);

        Self {
            slots,
            pending_fx: [PendingPopFx::default(); SPLATIEN_POOL_CAP],
            next_spawn_order: 1,
            ray_query,
            scratch_npc_hits: Vec::with_capacity(16),
        }
    }

    /// Number of currently flying or stuck Splatiens in the world (`0..=12`).
    pub fn active_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| !matches!(s.state, SplatienState::Inactive))
            .count()
    }

    /// Clear and hide all Splatiens immediately (e.g. on fast-travel teleport).
    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.state = SplatienState::Inactive;
            if slot.node.is_instance_valid() {
                slot.node.set_visible(false);
            }
        }
        for fx in &mut self.pending_fx {
            fx.active = false;
        }
    }

    /// Launch one sticky Splatien forward from `(origin, dir)`, recycling the oldest stuck slot
    /// if all 12 slots are already occupied.
    pub fn launch(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        launch_speed_mps: f32,
        blast_radius_m: f32,
        blast_power_mps: f32,
    ) {
        let idx = self
            .slots
            .iter()
            .position(|s| matches!(s.state, SplatienState::Inactive))
            .unwrap_or_else(|| {
                self.slots
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.spawn_order)
                    .map_or(0, |(i, _)| i)
            });

        let norm_dir = if dir.length_squared() > 1.0e-5 {
            dir.normalized()
        } else {
            Vector3::FORWARD
        };
        let start = origin + norm_dir * 0.65 + Vector3::new(0.0, 0.52, 0.0);
        let vel = norm_dir * launch_speed_mps.clamp(4.0, 38.0) + Vector3::new(0.0, 2.2, 0.0);
        let order = self.next_spawn_order;
        self.next_spawn_order = self.next_spawn_order.wrapping_add(1);

        let slot = &mut self.slots[idx];
        slot.state = SplatienState::Flying {
            pos: start,
            vel,
            age_secs: 0.0,
        };
        slot.blast_radius_m = blast_radius_m;
        slot.blast_power_mps = blast_power_mps;
        slot.spawn_order = order;
        if slot.node.is_instance_valid() {
            let basis = Basis::from_scale(Vector3::splat(SPLATIEN_VISUAL_SCALE));
            slot.node
                .set_global_transform(Transform3D::new(basis, start));
            slot.node.set_visible(true);
        }
    }

    /// Advance flying Splatiens, perform segment-sweep sticking onto NPCs/props/world, ride
    /// moving targets while wiggling, and play any staggered comic pop-chain bursts.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt: f32,
        props: &PropWorld,
        npcs: &NpcWorld,
        ferret: &mut FerretAgent,
        audio: &mut AudioBank,
        map: &IslandMap,
        world_host: &Gd<Node3D>,
        juice: &mut WorldVfxJuice,
    ) {
        let safe_dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };

        // Step staggered comic chain-pop particle/SFX/light bursts.
        for fx in &mut self.pending_fx {
            if !fx.active {
                continue;
            }
            fx.delay_secs -= safe_dt;
            if fx.delay_secs <= 0.0 {
                fx.active = false;
                let lime = Color::from_rgb(0.42, 1.0, 0.34);
                ferret.spawn_burst(fx.pos, 10, Color::from_rgb(0.98, 0.34, 0.84), 6.5, 0.16);
                juice.emit_burst(fx.pos, ParticleStyle::Splash, 16, lime, 7.6, 0.17, 2.2);
                juice.emit_burst(
                    fx.pos + Vector3::new(0.0, 0.25, 0.0),
                    ParticleStyle::Spark,
                    12,
                    Color::from_rgb(1.0, 0.92, 0.24),
                    7.4,
                    0.14,
                    2.5,
                );
                juice.spawn_light_flash(fx.pos + Vector3::new(0.0, 0.35, 0.0), lime, 3.8, 9.0, 0.26);
                audio.play(SfxKind::SplatienPop, fx.pitch_step.clamp(-0.2, 0.55), -3.5);
            }
        }

        for slot in &mut self.slots {
            match slot.state {
                SplatienState::Inactive => {}
                SplatienState::Flying {
                    pos,
                    mut vel,
                    mut age_secs,
                } => {
                    age_secs += safe_dt;
                    vel.y -= SPLATIEN_GRAVITY_MPS2 * safe_dt;
                    let next_pos = pos + vel * safe_dt;

                    // 1. Check NPC segment impact first so Splatiens stick onto people/chickens!
                    if let Some((npc_id, hit_pos)) =
                        npcs.find_npc_impact_along_segment(pos, next_pos, ABILITY_SPLATIEN_HIT_RADIUS_M)
                        && let Some((pose_pos, pose_basis)) = npcs.npc_world_pose(npc_id)
                    {
                        let orient = basis_align_up((pos - hit_pos).normalized_or_zero());
                        let inv_b = pose_basis.transposed();
                        slot.state = SplatienState::StuckNpc {
                            npc_id,
                            local_offset: inv_b * (hit_pos - pose_pos),
                            local_basis: inv_b * orient,
                            last_world_pos: hit_pos,
                            age_secs: 0.0,
                        };
                        on_splatien_stuck(hit_pos, ferret, audio, juice);
                        continue;
                    }

                    // 2. Check moving chaos prop segment impact!
                    if let Some((prop_idx, hit_pos)) =
                        props.find_prop_impact_along_segment(pos, next_pos, ABILITY_SPLATIEN_HIT_RADIUS_M)
                        && let Some(prop_rid_id) = props.prop_rid_id(prop_idx)
                        && let Some((pose_pos, pose_basis)) = props.prop_world_pose_by_rid_id(prop_rid_id)
                    {
                        let orient = basis_align_up((pos - hit_pos).normalized_or_zero());
                        let inv_b = pose_basis.transposed();
                        slot.state = SplatienState::StuckProp {
                            prop_rid_id,
                            local_offset: inv_b * (hit_pos - pose_pos),
                            local_basis: inv_b * orient,
                            last_world_pos: hit_pos,
                            age_secs: 0.0,
                        };
                        on_splatien_stuck(hit_pos, ferret, audio, juice);
                        continue;
                    }

                    // 3. Check static world geometry raycast!
                    if let Some((hit_pos, hit_normal)) =
                        raycast_segment_hit(&mut self.ray_query, world_host, pos, next_pos)
                    {
                        let orient = basis_align_up(hit_normal);
                        slot.state = SplatienState::StuckWorld {
                            pos: hit_pos + hit_normal * 0.06,
                            basis: orient,
                            age_secs: 0.0,
                        };
                        on_splatien_stuck(hit_pos, ferret, audio, juice);
                        continue;
                    }

                    // 4. Check terrain surface height fallback!
                    let ground_y = map.height(next_pos.x, next_pos.z);
                    if next_pos.y <= ground_y + 0.14 {
                        let stuck_pos = Vector3::new(next_pos.x, ground_y + 0.14, next_pos.z);
                        slot.state = SplatienState::StuckWorld {
                            pos: stuck_pos,
                            basis: Basis::IDENTITY,
                            age_secs: 0.0,
                        };
                        on_splatien_stuck(stuck_pos, ferret, audio, juice);
                        continue;
                    }

                    if age_secs >= SPLATIEN_MAX_FLIGHT_SECS {
                        slot.state = SplatienState::Inactive;
                        if slot.node.is_instance_valid() {
                            slot.node.set_visible(false);
                        }
                        continue;
                    }

                    slot.state = SplatienState::Flying {
                        pos: next_pos,
                        vel,
                        age_secs,
                    };
                    if slot.node.is_instance_valid() {
                        let spin_basis = Basis::from_euler(
                            godot::builtin::EulerOrder::YXZ,
                            Vector3::new(age_secs * 7.5, age_secs * 9.0, 0.0),
                        )
                        .scaled(Vector3::splat(SPLATIEN_VISUAL_SCALE));
                        slot.node
                            .set_global_transform(Transform3D::new(spin_basis, next_pos));
                    }
                }
                SplatienState::StuckWorld {
                    pos,
                    basis,
                    mut age_secs,
                } => {
                    age_secs += safe_dt;
                    slot.state = SplatienState::StuckWorld {
                        pos,
                        basis,
                        age_secs,
                    };
                    apply_wiggle_transform(&mut slot.node, pos, basis, age_secs, slot.wiggle_seed);
                }
                SplatienState::StuckProp {
                    prop_rid_id,
                    local_offset,
                    local_basis,
                    last_world_pos,
                    mut age_secs,
                } => {
                    age_secs += safe_dt;
                    if let Some((pose_pos, pose_basis)) = props.prop_world_pose_by_rid_id(prop_rid_id) {
                        let world_pos = pose_pos + pose_basis * local_offset;
                        let world_basis = (pose_basis * local_basis).orthonormalized();
                        slot.state = SplatienState::StuckProp {
                            prop_rid_id,
                            local_offset,
                            local_basis,
                            last_world_pos: world_pos,
                            age_secs,
                        };
                        apply_wiggle_transform(
                            &mut slot.node,
                            world_pos,
                            world_basis,
                            age_secs,
                            slot.wiggle_seed,
                        );
                    } else {
                        slot.state = SplatienState::StuckWorld {
                            pos: last_world_pos,
                            basis: Basis::IDENTITY,
                            age_secs,
                        };
                    }
                }
                SplatienState::StuckNpc {
                    npc_id,
                    local_offset,
                    local_basis,
                    last_world_pos,
                    mut age_secs,
                } => {
                    age_secs += safe_dt;
                    if let Some((pose_pos, pose_basis)) = npcs.npc_world_pose(npc_id) {
                        let world_pos = pose_pos + pose_basis * local_offset;
                        let world_basis = (pose_basis * local_basis).orthonormalized();
                        slot.state = SplatienState::StuckNpc {
                            npc_id,
                            local_offset,
                            local_basis,
                            last_world_pos: world_pos,
                            age_secs,
                        };
                        apply_wiggle_transform(
                            &mut slot.node,
                            world_pos,
                            world_basis,
                            age_secs,
                            slot.wiggle_seed,
                        );
                    } else {
                        slot.state = SplatienState::StuckWorld {
                            pos: last_world_pos,
                            basis: Basis::IDENTITY,
                            age_secs,
                        };
                    }
                }
            }
        }
    }

    /// Detonate every planted/flying Splatien in a comic chain-blast, applying freeze-aware
    /// radial impulses to props & NPCs, queueing staggered pop FX, and awarding chaos points.
    /// Returns the number of Splatiens detonated.
    #[allow(clippy::too_many_arguments)]
    pub fn detonate_all(
        &mut self,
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
        out_blasts: &mut Vec<([f32; 3], f32, f32)>,
    ) -> usize {
        let mut detonated = 0_usize;
        let mut total_prop_hits = 0_usize;
        self.scratch_npc_hits.clear();
        let mut first_pos: Option<Vector3> = None;

        for (slot_idx, slot) in self.slots.iter_mut().enumerate() {
            let world_pos = match slot.state {
                SplatienState::Inactive => continue,
                SplatienState::Flying { pos, .. } | SplatienState::StuckWorld { pos, .. } => pos,
                SplatienState::StuckProp {
                    prop_rid_id,
                    local_offset,
                    last_world_pos,
                    ..
                } => props
                    .prop_world_pose_by_rid_id(prop_rid_id)
                    .map_or(last_world_pos, |(p, b)| p + b * local_offset),
                SplatienState::StuckNpc {
                    npc_id,
                    local_offset,
                    last_world_pos,
                    ..
                } => npcs
                    .npc_world_pose(npc_id)
                    .map_or(last_world_pos, |(p, b)| p + b * local_offset),
            };

            let blast_r = slot.blast_radius_m;
            let blast_p = slot.blast_power_mps;
            slot.state = SplatienState::Inactive;
            if slot.node.is_instance_valid() {
                slot.node.set_visible(false);
            }

            let p_hits = props.apply_radial_impulse_with_freeze(world_pos, blast_r, blast_p, queue);
            out_blasts.push(([world_pos.x, world_pos.y, world_pos.z], blast_r, blast_p));
            let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                world_pos,
                blast_r,
                blast_p * 0.92,
                queue,
            );
            total_prop_hits += p_hits;
            self.scratch_npc_hits.extend(n_hits);

            if first_pos.is_none() {
                first_pos = Some(world_pos);
                let lime = Color::from_rgb(0.42, 1.0, 0.34);
                let yellow = Color::from_rgb(1.0, 0.92, 0.24);
                ferret.spawn_burst(world_pos, 14, Color::from_rgb(0.98, 0.34, 0.84), 7.0, 0.17);
                juice.spawn_impact_shockwave(world_pos, VFX_COLOR_SLOT_LIME, 8.0, 0.55, true);
                juice.emit_burst(world_pos, ParticleStyle::Splash, 26, lime, 8.2, 0.18, 2.2);
                juice.emit_burst(
                    world_pos + Vector3::new(0.0, 0.3, 0.0),
                    ParticleStyle::Spark,
                    18,
                    yellow,
                    8.8,
                    0.15,
                    2.6,
                );
                juice.spawn_light_flash(
                    world_pos + Vector3::new(0.0, 0.4, 0.0),
                    lime,
                    4.5,
                    11.0,
                    0.35,
                );
            } else {
                self.pending_fx[slot_idx] = PendingPopFx {
                    active: true,
                    pos: world_pos,
                    delay_secs: (detonated as f32) * SPLATIEN_CHAIN_FX_STEP_SECS,
                    pitch_step: (detonated as f32) * 0.07,
                };
            }
            detonated += 1;
        }

        if detonated == 0 {
            return 0;
        }

        let chaos_mult = ferret.gear.chaos_score_mult();
        let chain_pts = compute_splatien_chain_bonus_points(detonated, chaos_mult)
            .saturating_add(scale_pts(total_prop_hits as u32 * 22, chaos_mult));
        let label = if detonated >= 2 {
            "SPLATIEN CHAIN KABOOM!"
        } else {
            "SPLATIEN POP!"
        };
        chaos.award_stunt(label, chain_pts, Some(nearest_landmark));
        award_projectile_npc_hits(&self.scratch_npc_hits, chaos_mult, chaos, activities, audio);
        if total_prop_hits > 0 {
            activities.on_prop_impact(total_prop_hits as u32);
        }
        audio.play(SfxKind::SplatienPop, 0.0, -1.5);
        audio.play(SfxKind::CannonBoom, 0.14, -3.0);
        camera.add_shake((0.34 + 0.04 * (detonated as f32)).min(0.62));
        camera.add_fov_punch(7.5);
        juice.trigger_hitstop(0.05);
        juice.trigger_screen_flash(0.55, [0.45, 1.0, 0.35]);
        detonated
    }
}

fn on_splatien_stuck(
    pos: Vector3,
    ferret: &mut FerretAgent,
    audio: &mut AudioBank,
    juice: &mut WorldVfxJuice,
) {
    let lime = Color::from_rgb(0.42, 1.0, 0.34);
    ferret.spawn_burst(pos, 8, Color::from_rgb(0.96, 0.36, 0.82), 4.2, 0.13);
    juice.emit_burst(pos, ParticleStyle::Splash, 14, lime, 5.2, 0.14, 2.2);
    juice.spawn_light_flash(pos + Vector3::new(0.0, 0.25, 0.0), lime, 3.4, 7.5, 0.24);
    audio.play(SfxKind::SplatienSplat, 0.06, -3.0);
}

fn apply_wiggle_transform(
    node: &mut Gd<Node3D>,
    pos: Vector3,
    basis: Basis,
    age_secs: f32,
    seed: f32,
) {
    if !node.is_instance_valid() {
        return;
    }
    let sc = compute_splatien_wiggle_scale(age_secs, seed);
    let scaled_basis = basis * Basis::from_scale(Vector3::new(sc[0], sc[1], sc[2]));
    node.set_global_transform(Transform3D::new(scaled_basis, pos));
}

// ---------------------------------------------------------------------------
// 2. BananaPeelPool — 12 pooled yellow cartoon banana peels
// ---------------------------------------------------------------------------

struct BananaPeelSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    trigger_radius_m: f32,
    slip_power_mps: f32,
    arm_timer_secs: f32,
    life_secs: f32,
}

/// Pooled 12-slot Banana Peel trap manager (zero runtime node/material allocs).
pub struct BananaPeelPool {
    slots: [BananaPeelSlot; BANANA_POOL_CAP],
    next_cursor: usize,
}

impl BananaPeelPool {
    /// Pre-allocate 12 cartoon 3-petal banana peel meshes under `parent` using shared resources.
    pub fn new(parent: &mut Gd<Node3D>, mats: &MaterialPalette, mesh_cache: &MeshCache) -> Self {
        let slots = std::array::from_fn(|i| {
            let mut root = Node3D::new_alloc();
            root.set_name(&format!("BananaPeel_{i}"));
            root.set_visible(false);
            for p in 0..3 {
                let ang = (p as f32) * (std::f32::consts::TAU / 3.0);
                let mut petal = make_mesh_part(
                    &format!("Petal{p}"),
                    &mesh_cache.cone_10,
                    &mats.skate_yellow,
                );
                let rot = Basis::from_euler(
                    godot::builtin::EulerOrder::YXZ,
                    Vector3::new(1.12, ang, 0.0),
                )
                .scaled(Vector3::new(0.16, 0.34, 0.12));
                let offset = Vector3::new(ang.sin() * 0.12, 0.06, ang.cos() * 0.12);
                petal.set_transform(Transform3D::new(rot, offset));
                root.add_child(&petal);
            }
            let mut stem = make_mesh_part("Stem", &mesh_cache.cyl_8, &mats.wood_dark);
            stem.set_transform(Transform3D::new(
                Basis::from_scale(Vector3::new(0.05, 0.11, 0.05)),
                Vector3::new(0.0, 0.16, 0.0),
            ));
            root.add_child(&stem);
            parent.add_child(&root);
            BananaPeelSlot {
                node: root,
                active: false,
                pos: Vector3::ZERO,
                trigger_radius_m: 1.15,
                slip_power_mps: 19.5,
                arm_timer_secs: 0.0,
                life_secs: 0.0,
            }
        });
        Self {
            slots,
            next_cursor: 0,
        }
    }

    /// Number of currently armed/live banana peels in the world (`0..=12`).
    pub fn live_count(&self) -> usize {
        self.slots.iter().filter(|s| s.active).count()
    }

    /// Hide and deactivate all banana peels immediately.
    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.active = false;
            if slot.node.is_instance_valid() {
                slot.node.set_visible(false);
            }
        }
    }

    /// Drop 4 fanned banana peels behind `(origin, fwd)` flush on the ground/floor.
    pub fn drop_peels(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        map: &IslandMap,
        trigger_radius_m: f32,
        slip_power_mps: f32,
    ) {
        let offsets = compute_banana_peel_drop_offsets(
            [origin.x, origin.y, origin.z],
            [fwd.x, fwd.y, fwd.z],
        );
        for (k, raw_pos) in offsets.iter().enumerate() {
            let idx = self
                .slots
                .iter()
                .position(|s| !s.active)
                .unwrap_or_else(|| {
                    let cur = self.next_cursor;
                    self.next_cursor = (self.next_cursor + 1) % BANANA_POOL_CAP;
                    cur
                });
            let ground_y = compute_peel_ground_y(origin.y, map.height(raw_pos[0], raw_pos[2]));
            let world_pos = Vector3::new(raw_pos[0], ground_y, raw_pos[2]);
            let slot = &mut self.slots[idx];
            slot.active = true;
            slot.pos = world_pos;
            slot.trigger_radius_m = trigger_radius_m;
            slot.slip_power_mps = slip_power_mps;
            slot.arm_timer_secs = BANANA_ARM_DELAY_SECS;
            slot.life_secs = BANANA_LIFETIME_SECS;
            if slot.node.is_instance_valid() {
                let yaw = (k as f32) * 1.15 + origin.x * 0.3;
                slot.node.set_global_transform(Transform3D::new(
                    Basis::from_euler(godot::builtin::EulerOrder::YXZ, Vector3::new(0.0, yaw, 0.0)),
                    world_pos,
                ));
                slot.node.set_visible(true);
            }
        }
    }

    /// Check live peels against nearby NPCs and props on 60 Hz ticks, consuming slipped peels.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        world_dt: f32,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        ferret: &mut FerretAgent,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        if props.is_time_frozen() || !world_dt.is_finite() || world_dt <= 0.0 {
            return;
        }
        let chaos_mult = ferret.gear.chaos_score_mult();
        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            slot.life_secs -= world_dt;
            if slot.life_secs <= 0.0 {
                slot.active = false;
                if slot.node.is_instance_valid() {
                    slot.node.set_visible(false);
                }
                continue;
            }
            if slot.arm_timer_secs > 0.0 {
                slot.arm_timer_secs = (slot.arm_timer_secs - world_dt).max(0.0);
                continue;
            }

            let npc_hits = npcs.slip_npcs_near(slot.pos, slot.trigger_radius_m, slot.slip_power_mps);
            let prop_hits = props.slip_props_near(
                slot.pos,
                slot.trigger_radius_m,
                slot.slip_power_mps * 0.72,
            );
            if !npc_hits.is_empty() || prop_hits > 0 {
                slot.active = false;
                if slot.node.is_instance_valid() {
                    slot.node.set_visible(false);
                }
                let slip_pos = slot.pos + Vector3::new(0.0, 0.25, 0.0);
                let yellow = Color::from_rgb(1.0, 0.90, 0.16);
                ferret.spawn_burst(slip_pos, 10, yellow, 5.4, 0.14);
                juice.emit_burst(slip_pos, ParticleStyle::Spark, 12, yellow, 6.2, 0.14, 2.0);
                juice.emit_burst(
                    slip_pos + Vector3::new(0.0, 0.12, 0.0),
                    ParticleStyle::FloatingGlow,
                    6,
                    Color::from_rgb(1.0, 0.96, 0.45),
                    3.5,
                    0.12,
                    1.8,
                );
                juice.spawn_light_flash(slip_pos + Vector3::new(0.0, 0.15, 0.0), yellow, 2.6, 6.5, 0.22);
                audio.play(SfxKind::SlipWhistle, 0.0, -2.0);
                let pts = scale_pts(
                    95 + (prop_hits as u32 * 25) + (npc_hits.len() as u32 * 40),
                    chaos_mult,
                );
                chaos.award_stunt("BANANA SLIP!", pts, Some(nearest_landmark));
                award_projectile_npc_hits(&npc_hits, chaos_mult, chaos, activities, audio);
                if prop_hits > 0 {
                    activities.on_prop_impact(prop_hits as u32);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 3. FireworksPool — 5 pooled spiraling multi-color bottle-rockets
// ---------------------------------------------------------------------------

struct FireworkSlot {
    node: Gd<Node3D>,
    active: bool,
    pos: Vector3,
    base_dir: [f32; 3],
    speed_mps: f32,
    blast_radius_m: f32,
    blast_power_mps: f32,
    flight_secs: f32,
    trail_accum_secs: f32,
    color: Color,
}

/// Pooled 5-slot spiraling bottle-rocket salvo manager (zero runtime node/material allocs).
pub struct FireworksPool {
    slots: [FireworkSlot; FIREWORK_POOL_CAP],
    ray_query: Gd<PhysicsRayQueryParameters3D>,
}

impl FireworksPool {
    /// Pre-allocate all 5 festive bottle-rocket meshes under `parent` using shared resources.
    pub fn new(parent: &mut Gd<Node3D>, mats: &MaterialPalette, mesh_cache: &MeshCache) -> Self {
        let body_mats = [
            &mats.cup_red,
            &mats.crystal_cyan,
            &mats.hoard_glow,
            &mats.musician_purple,
            &mats.shopper_pink,
        ];
        let burst_colors = [
            Color::from_rgb(1.0, 0.28, 0.34),
            Color::from_rgb(0.24, 0.92, 1.0),
            Color::from_rgb(1.0, 0.88, 0.22),
            Color::from_rgb(0.84, 0.42, 1.0),
            Color::from_rgb(1.0, 0.44, 0.78),
        ];
        let slots = std::array::from_fn(|i| {
            let mut root = Node3D::new_alloc();
            root.set_name(&format!("FireworkRocket_{i}"));
            root.set_visible(false);

            let mut tube = make_mesh_part("Tube", &mesh_cache.cyl_8, body_mats[i % body_mats.len()]);
            tube.set_scale(Vector3::new(0.14, 0.44, 0.14));
            root.add_child(&tube);

            let mut nose = make_mesh_part("Nose", &mesh_cache.cone_10, &mats.lamp_glow);
            nose.set_transform(Transform3D::new(
                Basis::from_scale(Vector3::new(0.18, 0.22, 0.18)),
                Vector3::new(0.0, 0.30, 0.0),
            ));
            root.add_child(&nose);

            let mut stick = make_mesh_part("Stick", &mesh_cache.box_unit, &mats.wood_plank);
            stick.set_transform(Transform3D::new(
                Basis::from_scale(Vector3::new(0.03, 0.42, 0.03)),
                Vector3::new(0.07, -0.30, 0.0),
            ));
            root.add_child(&stick);

            parent.add_child(&root);
            FireworkSlot {
                node: root,
                active: false,
                pos: Vector3::ZERO,
                base_dir: [0.0, 0.0, 1.0],
                speed_mps: 19.5,
                blast_radius_m: 6.0,
                blast_power_mps: 21.0,
                flight_secs: 0.0,
                trail_accum_secs: 0.0,
                color: burst_colors[i % burst_colors.len()],
            }
        });
        let mut ray_query = PhysicsRayQueryParameters3D::new_gd();
        ray_query.set_collision_mask(CAMERA_COLLISION_MASK);
        ray_query.set_hit_from_inside(false);

        Self { slots, ray_query }
    }

    /// Hide and deactivate all active firework rockets immediately.
    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.active = false;
            if slot.node.is_instance_valid() {
                slot.node.set_visible(false);
            }
        }
    }

    /// Launch a 5-rocket spiraling salvo forward from `(origin, fwd)`.
    pub fn launch_salvo(
        &mut self,
        origin: Vector3,
        fwd: Vector3,
        speed_mps: f32,
        blast_radius_m: f32,
        blast_power_mps: f32,
    ) {
        let norm_dir = if fwd.length_squared() > 1.0e-5 {
            fwd.normalized()
        } else {
            Vector3::FORWARD
        };
        let base_dir = [norm_dir.x, norm_dir.y, norm_dir.z];
        let start_base = origin + norm_dir * 0.65 + Vector3::new(0.0, 0.58, 0.0);
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let spread_x = (i as f32 - 2.0) * 0.16;
            let right = Vector3::new(-norm_dir.z, 0.0, norm_dir.x);
            let start = start_base + right * spread_x;
            slot.active = true;
            slot.pos = start;
            slot.base_dir = base_dir;
            slot.speed_mps = speed_mps;
            slot.blast_radius_m = blast_radius_m;
            slot.blast_power_mps = blast_power_mps;
            slot.flight_secs = 0.0;
            slot.trail_accum_secs = 0.0;
            if slot.node.is_instance_valid() {
                slot.node.set_global_position(start);
                slot.node.set_visible(true);
            }
        }
    }

    /// Step all active rockets along spiraling arcs, exploding in colorful bursts on hit or fuse end.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt: f32,
        props: &mut PropWorld,
        npcs: &mut NpcWorld,
        queue: &mut DeferredTimeStopQueue,
        ferret: &mut FerretAgent,
        chaos: &mut ChaosManager,
        activities: &mut ActivityTracker,
        audio: &mut AudioBank,
        camera: &mut OrbitCamera,
        map: &IslandMap,
        world_host: &Gd<Node3D>,
        nearest_landmark: LandmarkId,
        juice: &mut WorldVfxJuice,
    ) {
        let safe_dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
        let chaos_mult = ferret.gear.chaos_score_mult();

        for (i, slot) in self.slots.iter_mut().enumerate() {
            if !slot.active {
                continue;
            }
            slot.flight_secs += safe_dt;
            let vel_arr = compute_firework_spiral_vel(
                slot.base_dir,
                slot.speed_mps,
                slot.flight_secs,
                i,
            );
            let vel = Vector3::new(vel_arr[0], vel_arr[1], vel_arr[2]);
            let prev_pos = slot.pos;
            let next_pos = prev_pos + vel * safe_dt;

            slot.trail_accum_secs += safe_dt;
            if slot.trail_accum_secs >= FIREWORK_TRAIL_INTERVAL_SECS {
                slot.trail_accum_secs = 0.0;
                ferret.spawn_burst(prev_pos, 2, slot.color, 2.4, 0.09);
                juice.emit_directional(
                    prev_pos,
                    -vel,
                    0.35,
                    ParticleStyle::Spark,
                    3,
                    slot.color,
                    4.6,
                    0.11,
                    2.2,
                );
                juice.emit_burst(
                    prev_pos,
                    ParticleStyle::Smoke,
                    2,
                    Color::from_rgb(0.92, 0.90, 0.86),
                    1.8,
                    0.14,
                    0.9,
                );
            }

            let impact_pos = if let Some((_, hit_pos)) =
                npcs.find_npc_impact_along_segment(prev_pos, next_pos, FIREWORK_HIT_RADIUS_M)
            {
                Some(hit_pos)
            } else if let Some((_, hit_pos)) =
                props.find_prop_impact_along_segment(prev_pos, next_pos, FIREWORK_HIT_RADIUS_M)
            {
                Some(hit_pos)
            } else if let Some((hit_pos, _)) =
                raycast_segment_hit(&mut self.ray_query, world_host, prev_pos, next_pos)
            {
                Some(hit_pos)
            } else if next_pos.y <= map.height(next_pos.x, next_pos.z) + 0.15
                || slot.flight_secs >= FIREWORK_FUSE_SECS
            {
                Some(next_pos)
            } else {
                None
            };

            if let Some(boom_pos) = impact_pos {
                slot.active = false;
                if slot.node.is_instance_valid() {
                    slot.node.set_visible(false);
                }
                let p_hits = props.apply_radial_impulse_with_freeze(
                    boom_pos,
                    slot.blast_radius_m,
                    slot.blast_power_mps,
                    queue,
                );
                let n_hits = npcs.trigger_ragdoll_in_radius_with_freeze(
                    boom_pos,
                    slot.blast_radius_m,
                    slot.blast_power_mps * 0.90,
                    queue,
                );
                ferret.spawn_burst(boom_pos, 10, slot.color, 7.2, 0.16);
                juice.emit_burst(boom_pos, ParticleStyle::Spark, 22, slot.color, 8.8, 0.16, 2.8);
                juice.emit_confetti(boom_pos, 10, 6.4);
                juice.emit_burst(
                    boom_pos,
                    ParticleStyle::Smoke,
                    6,
                    Color::from_rgb(0.90, 0.88, 0.85),
                    2.4,
                    0.22,
                    0.9,
                );
                juice.spawn_light_flash(boom_pos, slot.color, 5.2, 12.0, 0.34);
                let ring_slot = if i == 0 {
                    VFX_COLOR_SLOT_GOLD
                } else {
                    (i + 1) % 6
                };
                juice.spawn_impact_shockwave(boom_pos, ring_slot, slot.blast_radius_m, 0.45, i == 0);
                audio.play(SfxKind::CannonBoom, 0.18 + (i as f32) * 0.06, -3.5);
                camera.add_shake(0.24);
                camera.add_fov_punch(3.5);
                let pts = scale_pts(65 + p_hits as u32 * 18, chaos_mult);
                chaos.award_stunt("SKYROCKET BOOM!", pts, Some(nearest_landmark));
                award_projectile_npc_hits(&n_hits, chaos_mult, chaos, activities, audio);
                if p_hits > 0 {
                    activities.on_prop_impact(p_hits as u32);
                }
            } else {
                slot.pos = next_pos;
                if slot.node.is_instance_valid() {
                    let basis = basis_align_up(vel.normalized_or_zero());
                    slot.node
                        .set_global_transform(Transform3D::new(basis, next_pos));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Shared private helpers
// ---------------------------------------------------------------------------

fn make_mesh_part(
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi
}

fn raycast_segment_hit(
    ray_query: &mut Gd<PhysicsRayQueryParameters3D>,
    world_host: &Gd<Node3D>,
    start: Vector3,
    end: Vector3,
) -> Option<(Vector3, Vector3)> {
    let mut space = world_host
        .get_world_3d()
        .and_then(|w| w.get_direct_space_state())?;
    ray_query.set_from(start);
    ray_query.set_to(end);
    let hit = space.intersect_ray(&*ray_query);
    let pos = hit.get("position")?.try_to::<Vector3>().ok()?;
    let normal = hit
        .get("normal")
        .and_then(|v| v.try_to::<Vector3>().ok())
        .unwrap_or(Vector3::UP);
    if pos.is_finite() && normal.is_finite() {
        Some((pos, normal))
    } else {
        None
    }
}

fn basis_align_up(up_dir: Vector3) -> Basis {
    let up = if up_dir.length_squared() > 1.0e-5 && up_dir.is_finite() {
        up_dir.normalized()
    } else {
        Vector3::UP
    };
    let ref_v = if up.y.abs() < 0.92 {
        Vector3::UP
    } else {
        Vector3::RIGHT
    };
    let x = ref_v.cross(up).normalized();
    let z = x.cross(up).normalized();
    Basis::from_cols(x, up, z)
}

fn scale_pts(base: u32, mult: f32) -> u32 {
    if base == 0 {
        return 0;
    }
    let safe = if mult.is_finite() {
        mult.clamp(1.0, 4.0)
    } else {
        1.0
    };
    ((base as f32) * safe).round().max(1.0) as u32
}

fn award_projectile_npc_hits(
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
        let base = if is_chicken { 140 } else { 200 };
        chaos.award_ragdoll(
            if is_chicken {
                "POULTRY PUNT!"
            } else {
                "ABILITY RAGDOLL!"
            },
            scale_pts(base, chaos_mult),
            lm_opt,
        );
        if voices < MAX_VOICES_PER_BURST {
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
    fn splatien_chain_bonus_scales_with_count_and_multiplier() {
        assert_eq!(compute_splatien_chain_bonus_points(0, 1.5), 0);
        let one = compute_splatien_chain_bonus_points(1, 1.0);
        let four = compute_splatien_chain_bonus_points(4, 1.0);
        let boosted = compute_splatien_chain_bonus_points(4, 1.5);
        assert_eq!(one, SPLATIEN_SINGLE_CHAOS_PTS);
        assert!(four > one);
        assert!(boosted > four);
        assert_eq!(compute_splatien_chain_bonus_points(2, f32::NAN), SPLATIEN_SINGLE_CHAOS_PTS + SPLATIEN_CHAIN_PER_EXTRA_PTS);
    }

    #[test]
    fn peel_ground_y_respects_outdoor_terrain_and_elevated_indoor_floors() {
        assert!((compute_peel_ground_y(5.2, 5.0) - 5.05).abs() < 1e-4);
        assert!((compute_peel_ground_y(9.0, 5.0) - 9.04).abs() < 1e-4);
        assert!(compute_peel_ground_y(f32::NAN, 2.0).is_finite());
    }

    #[test]
    fn splatien_wiggle_scale_stays_positive_and_bounded() {
        for i in 0..20 {
            let sc = compute_splatien_wiggle_scale(i as f32 * 0.13, 1.2);
            for axis in sc {
                assert!(axis.is_finite() && axis > 0.5 && axis < 1.5, "bad scale {sc:?}");
            }
        }
    }
}
