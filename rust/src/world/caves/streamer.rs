//! Pure-Rust cave interior streaming policy and thin GDExtension [`CaveStreamer`] bridge.
//!
//! Coordinates are world-space meters (`+Y` up, XZ ground plane). Horizontal load/unload
//! hysteresis radii are measured from each cave shell's exterior edge
//! (`dist_xz - exterior_radius_m`). The pure-Rust [`CaveStreamingPolicy`] is unit-tested
//! directly with zero Godot dependencies; [`CaveStreamer`] discovers `IslandWorld/Caves/Cave_*`
//! nodes, manages a ref-counted `PackedScene` cache, caps active cave lights via the canonical
//! [`select_nearest_light_indices`] helper, activates cave chaos props and world-space gag specs,
//! and tracks collected/spinning relics.

use crate::physics::props::{ScenePropHandle, prop_collider_offset_y, prop_kind_from_slug};
use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::builders::PropKind;
use crate::world::buildings::streaming_policy::select_nearest_light_indices;
use crate::world::caves::builder::{
    CAVE_CHAOS_PROPS_NODE_NAME, CAVE_FILL_LIGHT_PREFIX, CAVE_INTERIOR_MOUNT_NAME,
    CAVE_PROBE_NODE_NAME, META_CAVE_SLUG, META_EXTERIOR_RADIUS_M, META_INTERIOR_SCENE_PATH,
    META_SECRET_SITE_ID, SECRET_RELIC_NODE_NAME,
};
use crate::world::caves::geometry::{CaveGagSpec, generate_cave_interior};
use crate::world::caves::registry::{SECRET_SITE_COUNT, SecretSiteId, local_to_world_arr};
use crate::world::interiors::streamer::{BoundedThreadedSceneCache, SceneAcquireResult};
use crate::world::landmarks::LandmarkId;
use godot::builtin::Vector3;
use godot::classes::{Node, Node3D, OmniLight3D, ReflectionProbe, RigidBody3D};
use godot::prelude::*;
use std::collections::{HashMap, HashSet};

/// Edge-to-player horizontal distance at or below which a cave interior activates streaming.
pub const CAVE_LOAD_RADIUS_M: f32 = 85.0;
/// Edge-to-player horizontal distance beyond which a cave interior unloads.
pub const CAVE_UNLOAD_RADIUS_M: f32 = 115.0;
/// Strict global cap on simultaneously mounted cave/secret interiors across the island.
pub const MAX_ACTIVE_CAVES: usize = 3;
/// Strict global cap on simultaneously visible cave interior `OmniLight3D` nodes.
pub const MAX_ACTIVE_CAVE_LIGHTS: usize = 8;
/// Maximum cave interior scenes loaded per normal (`sync_all == false`) tick.
pub const MAX_CAVE_LOADS_PER_TICK: usize = 1;

/// Maximum cached cave `PackedScene` resources kept warm in the bounded LRU cache.
const MAX_CACHED_CAVE_SCENES: usize = 16;
/// Distance beyond which zero-ref cached cave scenes are reclaimed cleanly.
const CAVE_CACHE_EVICT_DISTANCE_M: f32 = 240.0;
/// Minimum focus movement in meters required before recomputing active cave lights/probes.
const LIGHT_REFRESH_MOVE_THRESHOLD_M: f32 = 0.25;

const CAVES_ROOT_NAME: &str = "Caves";
const PROP_COLLISION_LAYER: u32 = COLLISION_LAYER_WORLD;
const PROP_COLLISION_MASK: u32 = COLLISION_LAYER_WORLD;
const PROP_SCALE_EPSILON: f32 = 0.001;
const RELIC_SPIN_SPEED_RAD_PS: f32 = 1.65;
const RELIC_BOB_SPEED_RAD_PS: f32 = 2.4;
const RELIC_BOB_AMP_M: f32 = 0.14;

/// Immutable spatial metadata for one registered cave or secret area exterior shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaveRecord {
    /// World-space origin `(x, y, z)` of the cave exterior root node.
    pub origin_m: [f32; 3],
    /// Horizontal bounding radius in meters used for edge-distance hysteresis.
    pub exterior_radius_m: f32,
}

impl CaveRecord {
    /// Horizontal distance from `(focus_x, focus_z)` to the cave's outer footprint edge (`>= 0`).
    #[inline]
    pub fn edge_distance_m(&self, focus_x: f32, focus_z: f32) -> f32 {
        let dx = focus_x - self.origin_m[0];
        let dz = focus_z - self.origin_m[2];
        (dx.hypot(dz) - self.exterior_radius_m).max(0.0)
    }
}

/// Snapshot telemetry produced by cave streaming for HUD, telemetry, and GDScript tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaveStreamStats {
    pub registered_caves: usize,
    pub loaded_caves: usize,
    pub cached_scenes: usize,
    pub active_cave_lights: usize,
}

/// Load/unload delta computed by one call to [`CaveStreamingPolicy::plan_tick`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaveStreamPlan {
    /// Cave indices that should be unmounted and queued for freeing on this tick.
    pub to_unload: Vec<usize>,
    /// Cave indices that should be loaded and mounted on this tick (nearest first).
    pub to_load: Vec<usize>,
}

#[derive(Clone, Copy, Debug)]
struct LoadedCaveMeta {
    last_touched_tick: u64,
    edge_dist_m: f32,
    is_wanted: bool,
}

#[derive(Clone, Copy, Debug)]
struct LoadCandidate {
    cave_idx: usize,
    edge_dist_m: f32,
}

#[derive(Clone, Copy, Debug)]
struct EvictCandidate {
    cave_idx: usize,
    edge_dist_m: f32,
    last_touched_tick: u64,
}

/// Pure-Rust scheduler enforcing edge-distance hysteresis, per-tick load throttling, and the
/// global `MAX_ACTIVE_CAVES` cap across the island's cave systems and secret areas.
pub struct CaveStreamingPolicy {
    caves: Vec<CaveRecord>,
    loaded: HashMap<usize, LoadedCaveMeta>,
    desired_scratch: HashSet<usize>,
    load_candidates_scratch: Vec<LoadCandidate>,
    unload_candidates_scratch: Vec<EvictCandidate>,
    tick_counter: u64,
}

impl Default for CaveStreamingPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl CaveStreamingPolicy {
    /// Creates an empty cave streaming scheduler.
    pub fn new() -> Self {
        Self {
            caves: Vec::new(),
            loaded: HashMap::new(),
            desired_scratch: HashSet::new(),
            load_candidates_scratch: Vec::new(),
            unload_candidates_scratch: Vec::new(),
            tick_counter: 0,
        }
    }

    /// Registers a cave shell and returns its stable `cave_idx`.
    ///
    /// Returns `None` if `record` has non-finite coordinates or a negative/non-finite radius.
    pub fn register_cave(&mut self, record: CaveRecord) -> Option<usize> {
        if !record.origin_m[0].is_finite()
            || !record.origin_m[1].is_finite()
            || !record.origin_m[2].is_finite()
            || !record.exterior_radius_m.is_finite()
            || record.exterior_radius_m < 0.0
        {
            return None;
        }
        let idx = self.caves.len();
        self.caves.push(record);
        Some(idx)
    }

    /// Immutable reference to a registered cave record.
    pub fn cave(&self, idx: usize) -> Option<&CaveRecord> {
        self.caves.get(idx)
    }

    /// Total number of registered caves and secret areas.
    pub fn registered_caves(&self) -> usize {
        self.caves.len()
    }

    /// Number of currently mounted caves tracked by the scheduler.
    pub fn loaded_caves(&self) -> usize {
        self.loaded.len()
    }

    /// Returns `true` if `cave_idx` is currently marked loaded.
    pub fn is_cave_loaded(&self, cave_idx: usize) -> bool {
        self.loaded.contains_key(&cave_idx)
    }

    /// Iterates over all desired cave indices from the latest `plan_tick` (zero allocations).
    pub fn desired_cave_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.desired_scratch.iter().copied()
    }

    /// Reverts a cave that failed to load in the engine bridge so policy state matches reality.
    pub fn mark_load_failed(&mut self, cave_idx: usize) {
        self.loaded.remove(&cave_idx);
    }

    /// Clears all loaded cave tracking (e.g. during shutdown) while retaining registrations.
    pub fn clear_loaded(&mut self) {
        self.loaded.clear();
    }

    /// Runs one deterministic scheduling tick for world-space `focus_pos_m`.
    ///
    /// When `sync_all` is `true`, per-tick load throttling is bypassed so teleports and initial
    /// boot converge in a single tick while still enforcing `MAX_ACTIVE_CAVES`.
    pub fn plan_tick(&mut self, focus_pos_m: [f32; 3], sync_all: bool) -> CaveStreamPlan {
        self.plan_tick_filtered(focus_pos_m, sync_all, |_| true)
    }

    /// Runs one deterministic scheduling tick while checking `is_ready_to_mount` for async cave
    /// loads so an active cave is never evicted before its replacement finishes loading.
    pub fn plan_tick_filtered<F>(
        &mut self,
        focus_pos_m: [f32; 3],
        sync_all: bool,
        mut is_ready_to_mount: F,
    ) -> CaveStreamPlan
    where
        F: FnMut(usize) -> bool,
    {
        if !focus_pos_m[0].is_finite()
            || !focus_pos_m[1].is_finite()
            || !focus_pos_m[2].is_finite()
        {
            return CaveStreamPlan::default();
        }
        self.tick_counter = self.tick_counter.saturating_add(1);
        let tick = self.tick_counter;

        self.desired_scratch.clear();
        for (idx, record) in self.caves.iter().enumerate() {
            let edge_dist_m = record.edge_distance_m(focus_pos_m[0], focus_pos_m[2]);
            let keep_active = if self.loaded.contains_key(&idx) {
                edge_dist_m <= CAVE_UNLOAD_RADIUS_M
            } else {
                edge_dist_m <= CAVE_LOAD_RADIUS_M
            };
            if keep_active {
                self.desired_scratch.insert(idx);
            }
        }

        self.unload_candidates_scratch.clear();
        for (&cave_idx, meta) in &mut self.loaded {
            let edge_dist_m = self.caves[cave_idx].edge_distance_m(focus_pos_m[0], focus_pos_m[2]);
            meta.edge_dist_m = edge_dist_m;
            if self.desired_scratch.contains(&cave_idx) {
                meta.is_wanted = true;
                meta.last_touched_tick = tick;
            } else {
                meta.is_wanted = false;
                self.unload_candidates_scratch.push(EvictCandidate {
                    cave_idx,
                    edge_dist_m,
                    last_touched_tick: meta.last_touched_tick,
                });
            }
        }

        // Unload farthest and oldest unwanted caves first.
        self.unload_candidates_scratch.sort_unstable_by(|a, b| {
            b.edge_dist_m
                .total_cmp(&a.edge_dist_m)
                .then_with(|| a.last_touched_tick.cmp(&b.last_touched_tick))
                .then_with(|| a.cave_idx.cmp(&b.cave_idx))
        });

        let mut plan = CaveStreamPlan::default();
        let mut unload_candidates = std::mem::take(&mut self.unload_candidates_scratch);
        for candidate in unload_candidates.drain(..) {
            self.loaded.remove(&candidate.cave_idx);
            plan.to_unload.push(candidate.cave_idx);
        }

        let mut load_candidates = std::mem::take(&mut self.load_candidates_scratch);
        load_candidates.clear();
        for &cave_idx in &self.desired_scratch {
            if self.loaded.contains_key(&cave_idx) {
                continue;
            }
            let edge_dist_m = self.caves[cave_idx].edge_distance_m(focus_pos_m[0], focus_pos_m[2]);
            load_candidates.push(LoadCandidate {
                cave_idx,
                edge_dist_m,
            });
        }
        load_candidates.sort_unstable_by(|a, b| {
            a.edge_dist_m
                .total_cmp(&b.edge_dist_m)
                .then_with(|| a.cave_idx.cmp(&b.cave_idx))
        });

        let load_budget = if sync_all {
            usize::MAX
        } else {
            MAX_CAVE_LOADS_PER_TICK
        };

        let mut loads_done = 0usize;
        for &candidate in &load_candidates {
            if loads_done >= load_budget {
                break;
            }
            if !sync_all && !is_ready_to_mount(candidate.cave_idx) {
                continue;
            }
            if self.loaded.len() >= MAX_ACTIVE_CAVES {
                let Some(worst) = self.find_worst_loaded() else {
                    break;
                };
                if candidate.edge_dist_m + 0.01 >= worst.edge_dist_m {
                    break;
                }
                self.loaded.remove(&worst.cave_idx);
                plan.to_unload.push(worst.cave_idx);
            }
            self.loaded.insert(
                candidate.cave_idx,
                LoadedCaveMeta {
                    last_touched_tick: tick,
                    edge_dist_m: candidate.edge_dist_m,
                    is_wanted: true,
                },
            );
            plan.to_load.push(candidate.cave_idx);
            loads_done += 1;
        }

        unload_candidates.clear();
        load_candidates.clear();
        self.unload_candidates_scratch = unload_candidates;
        self.load_candidates_scratch = load_candidates;

        while self.loaded.len() > MAX_ACTIVE_CAVES {
            let Some(worst) = self.find_worst_loaded() else {
                break;
            };
            self.loaded.remove(&worst.cave_idx);
            plan.to_unload.push(worst.cave_idx);
        }

        plan
    }

    /// Selects up to `MAX_ACTIVE_CAVE_LIGHTS` nearest cave interior lights in place.
    pub fn select_active_lights(candidates: &mut [(f32, usize)], out_enabled: &mut [bool]) {
        select_nearest_light_indices(candidates, MAX_ACTIVE_CAVE_LIGHTS, out_enabled);
    }

    fn find_worst_loaded(&self) -> Option<EvictCandidate> {
        let mut worst: Option<EvictCandidate> = None;
        for (&cave_idx, meta) in &self.loaded {
            let cand = EvictCandidate {
                cave_idx,
                edge_dist_m: meta.edge_dist_m,
                last_touched_tick: meta.last_touched_tick,
            };
            let is_worse = match worst {
                None => true,
                Some(cur) => cand
                    .edge_dist_m
                    .total_cmp(&cur.edge_dist_m)
                    .then_with(|| cur.last_touched_tick.cmp(&cand.last_touched_tick))
                    .then_with(|| cur.cave_idx.cmp(&cand.cave_idx))
                    .is_gt(),
            };
            if is_worse {
                worst = Some(cand);
            }
        }
        worst
    }
}

/// Newly mounted cave payload emitted by [`CaveStreamer::update`].
///
/// Note: `scene_props` carry `LandmarkId::HistoricCaveMine` as their nominal host tag, but their
/// `RigidBody3D` nodes are owned and freed by `CaveStreamer` on cave unload rather than by
/// `WorldStreamer::deactivate_landmark`.
pub struct CaveActivation {
    pub id: SecretSiteId,
    pub scene_props: Vec<ScenePropHandle>,
    pub gags: Vec<CaveGagSpec>,
}

/// Delta of cave interiors mounted or unmounted during [`CaveStreamer::update`].
#[derive(Default)]
pub struct CaveStreamEvent {
    pub activated: Vec<CaveActivation>,
    pub deactivated: Vec<SecretSiteId>,
}

/// Minimum focus movement in meters before re-evaluating cave streaming policy when converged.
const CAVE_PLAN_MOVE_THRESHOLD_M: f32 = 0.75;

struct RegisteredCave {
    id: SecretSiteId,
    slug: String,
    mount: Gd<Node3D>,
    scene_path: String,
    world_origin: Vector3,
    cached_gags: Vec<CaveGagSpec>,
}

struct MountedCave {
    id: SecretSiteId,
    node: Gd<Node3D>,
    scene_path: String,
    lights: Vec<Gd<OmniLight3D>>,
    light_visible: Vec<bool>,
    light_desired: Vec<bool>,
    probes: Vec<Gd<ReflectionProbe>>,
    probes_visible: bool,
    probes_desired: bool,
    relic: Option<Gd<Node3D>>,
    relic_base_y: f32,
    world_origin: Vector3,
}

struct CaveLightRef {
    cave_idx: usize,
    light_idx: usize,
}

/// Runtime streamer managing dynamic mounting, bounded LRU threaded `PackedScene` caching, diffed
/// light/probe capping, chaos props, world-space launch gags, and collectible relic visuals for
/// all 12 secret sites.
pub struct CaveStreamer {
    policy: CaveStreamingPolicy,
    caves: Vec<RegisteredCave>,
    scene_cache: BoundedThreadedSceneCache,
    mounted: HashMap<usize, MountedCave>,
    collected_relics: [bool; SECRET_SITE_COUNT],
    active_cave_lights: usize,
    last_light_focus_pos: Vector3,
    last_plan_focus_pos: Vector3,
    policy_dirty: bool,
    lights_dirty: bool,
    relic_phase_rad: f32,
    light_candidates_scratch: Vec<(f32, usize)>,
    light_refs_scratch: Vec<CaveLightRef>,
    light_enabled_scratch: Vec<bool>,
}

impl Default for CaveStreamer {
    fn default() -> Self {
        Self::new()
    }
}

impl CaveStreamer {
    /// Creates an empty cave streamer with zero registered sites.
    pub fn new() -> Self {
        Self {
            policy: CaveStreamingPolicy::new(),
            caves: Vec::new(),
            scene_cache: BoundedThreadedSceneCache::new(
                "CaveStreamer",
                MAX_CACHED_CAVE_SCENES,
                CAVE_CACHE_EVICT_DISTANCE_M,
            ),
            mounted: HashMap::new(),
            collected_relics: [false; SECRET_SITE_COUNT],
            active_cave_lights: 0,
            last_light_focus_pos: Vector3::new(f32::NAN, f32::NAN, f32::NAN),
            last_plan_focus_pos: Vector3::new(f32::NAN, f32::NAN, f32::NAN),
            policy_dirty: true,
            lights_dirty: true,
            relic_phase_rad: 0.0,
            light_candidates_scratch: Vec::new(),
            light_refs_scratch: Vec::new(),
            light_enabled_scratch: Vec::new(),
        }
    }

    /// Discovers all baked `Cave_*` nodes under `IslandWorld/Caves`.
    pub fn attach(island_world: &Gd<Node>) -> Self {
        let mut streamer = Self::new();
        let Some(caves_root) = island_world.get_node_or_null(CAVES_ROOT_NAME) else {
            return streamer;
        };
        let count = caves_root.get_child_count();
        for i in 0..count {
            let Some(child) = caves_root.get_child(i) else {
                continue;
            };
            if child.get_name().to_string().starts_with("Cave_") {
                streamer.try_register_cave(&child);
            }
        }
        streamer
    }

    /// Advances cave streaming policy for `focus_pos`, unloads distant interiors, preloads/mounts
    /// newly active interiors, enforces `MAX_ACTIVE_CAVE_LIGHTS`, and reports activation deltas.
    pub fn update(&mut self, focus_pos: Vector3, sync_all: bool) -> CaveStreamEvent {
        self.update_with_budget(focus_pos, sync_all, true)
    }

    /// Budget-aware cave streaming tick: when `allow_mount` is `false` on an async tick, distant
    /// caves still unload and background preloads continue while new instantiations defer by 1 tick.
    pub fn update_with_budget(
        &mut self,
        focus_pos: Vector3,
        sync_all: bool,
        allow_mount: bool,
    ) -> CaveStreamEvent {
        let mut event = CaveStreamEvent::default();
        if !focus_pos.is_finite() {
            return event;
        }
        let focus_xz = [focus_pos.x, focus_pos.z];
        self.scene_cache.begin_tick(focus_xz);

        let moved_sq = if self.last_plan_focus_pos.is_finite() {
            (focus_pos - self.last_plan_focus_pos).length_squared()
        } else {
            f32::INFINITY
        };
        let has_unmounted_desired = self
            .policy
            .desired_cave_indices()
            .any(|idx| !self.mounted.contains_key(&idx));
        let need_plan = sync_all
            || self.policy_dirty
            || self.scene_cache.has_pending()
            || has_unmounted_desired
            || moved_sq >= CAVE_PLAN_MOVE_THRESHOLD_M * CAVE_PLAN_MOVE_THRESHOLD_M;

        if need_plan {
            self.last_plan_focus_pos = focus_pos;
            self.policy_dirty = false;

            let plan = if sync_all {
                self.policy
                    .plan_tick([focus_pos.x, focus_pos.y, focus_pos.z], true)
            } else {
                let caves = &self.caves;
                let scene_cache = &self.scene_cache;
                self.policy.plan_tick_filtered(
                    [focus_pos.x, focus_pos.y, focus_pos.z],
                    false,
                    |cave_idx| {
                        allow_mount
                            && caves
                                .get(cave_idx)
                                .is_some_and(|c| scene_cache.is_cached(&c.scene_path))
                    },
                )
            };

            for cave_idx in plan.to_unload {
                if let Some(id) = self.unload_cave(cave_idx) {
                    event.deactivated.push(id);
                }
            }

            if !sync_all {
                for cave_idx in self.policy.desired_cave_indices() {
                    if self.mounted.contains_key(&cave_idx) {
                        continue;
                    }
                    if let Some(cave) = self.caves.get(cave_idx) {
                        self.scene_cache.request_preload(
                            &cave.scene_path,
                            [cave.world_origin.x, cave.world_origin.z],
                        );
                    }
                }
            }

            for cave_idx in plan.to_load {
                if !sync_all && !allow_mount {
                    self.policy.mark_load_failed(cave_idx);
                    continue;
                }
                match self.load_cave(cave_idx, sync_all) {
                    Some(activation) => event.activated.push(activation),
                    None => self.policy.mark_load_failed(cave_idx),
                }
            }

            self.scene_cache.reclaim_far_unused(focus_xz, sync_all);
        }

        self.refresh_active_lights(focus_pos);
        event
    }

    /// Remembers a collected relic so re-entering the cave keeps it hidden, and hides it live if mounted.
    pub fn hide_relic(&mut self, id: SecretSiteId) {
        if let Some(slot) = self.collected_relics.get_mut(id as usize) {
            *slot = true;
        }
        for mounted in self.mounted.values_mut() {
            if mounted.id == id {
                if let Some(relic) = &mut mounted.relic {
                    if relic.is_instance_valid() {
                        relic.set_visible(false);
                    }
                }
            }
        }
    }

    /// Smoothly rotates and gently bobs every currently mounted, uncollected `SecretRelic`.
    pub fn spin_visible_relics(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.relic_phase_rad = (self.relic_phase_rad + dt).rem_euclid(std::f32::consts::TAU * 60.0);
        let bob_offset = (self.relic_phase_rad * RELIC_BOB_SPEED_RAD_PS).sin() * RELIC_BOB_AMP_M;
        let rot_step = RELIC_SPIN_SPEED_RAD_PS * dt;

        for mounted in self.mounted.values_mut() {
            if self.collected_relics[mounted.id as usize] {
                continue;
            }
            let Some(relic) = &mut mounted.relic else {
                continue;
            };
            if !relic.is_instance_valid() || !relic.is_visible() {
                continue;
            }
            let mut rot = relic.get_rotation();
            rot.y += rot_step;
            relic.set_rotation(rot);
            let mut pos = relic.get_position();
            pos.y = mounted.relic_base_y + bob_offset;
            relic.set_position(pos);
        }
    }

    /// Returns `true` when world-space `pos` lies inside any registered cave or secret area shell.
    pub fn is_pos_in_cave(&self, pos: Vector3) -> bool {
        if !pos.is_finite() {
            return false;
        }
        for rec in &self.policy.caves {
            let dx = pos.x - rec.origin_m[0];
            let dz = pos.z - rec.origin_m[2];
            if dx * dx + dz * dz <= rec.exterior_radius_m * rec.exterior_radius_m
                && pos.y >= rec.origin_m[1] - 2.0
                && pos.y <= rec.origin_m[1] + 12.0
            {
                return true;
            }
        }
        false
    }

    /// Returns live cave streaming counters for telemetry, HUD, and headless tests.
    pub fn stats(&self) -> CaveStreamStats {
        CaveStreamStats {
            registered_caves: self.policy.registered_caves(),
            loaded_caves: self.mounted.len(),
            cached_scenes: self.scene_cache.cached_count(),
            active_cave_lights: self.active_cave_lights,
        }
    }

    /// Unmounts and frees every loaded cave interior and drops all cached `PackedScene` handles.
    pub fn shutdown(&mut self) {
        let keys: Vec<usize> = self.mounted.keys().copied().collect();
        for cave_idx in keys {
            self.unload_cave(cave_idx);
        }
        self.scene_cache.shutdown();
        self.policy.clear_loaded();
        self.active_cave_lights = 0;
        self.last_light_focus_pos = Vector3::new(f32::NAN, f32::NAN, f32::NAN);
        self.last_plan_focus_pos = Vector3::new(f32::NAN, f32::NAN, f32::NAN);
        self.policy_dirty = true;
        self.lights_dirty = true;
        self.light_candidates_scratch.clear();
        self.light_refs_scratch.clear();
        self.light_enabled_scratch.clear();
    }

    fn try_register_cave(&mut self, node: &Gd<Node>) {
        let node_name = node.get_name().to_string();
        let Ok(node3d) = node.clone().try_cast::<Node3D>() else {
            godot_error!("CaveStreamer: '{node_name}' is not a Node3D");
            return;
        };

        let Some(site_idx) = read_meta_i32(node, META_SECRET_SITE_ID, &node_name) else {
            return;
        };
        let Some(id) = usize::try_from(site_idx)
            .ok()
            .and_then(SecretSiteId::from_index)
        else {
            godot_error!("CaveStreamer: '{node_name}' invalid secret_site_id={site_idx}");
            return;
        };
        let Some(slug) = read_meta_string(node, META_CAVE_SLUG, &node_name) else {
            return;
        };
        let Some(scene_path) = read_meta_string(node, META_INTERIOR_SCENE_PATH, &node_name) else {
            return;
        };
        if scene_path.is_empty() {
            godot_error!("CaveStreamer: '{node_name}' ({slug}) empty interior_scene_path");
            return;
        }
        let Some(exterior_radius_m) = read_meta_f32(node, META_EXTERIOR_RADIUS_M, &node_name)
        else {
            return;
        };
        let Some(mount_node) = node3d.get_node_or_null(CAVE_INTERIOR_MOUNT_NAME) else {
            godot_error!(
                "CaveStreamer: '{node_name}' ({slug}) missing required child '{CAVE_INTERIOR_MOUNT_NAME}'"
            );
            return;
        };
        let Ok(mount) = mount_node.try_cast::<Node3D>() else {
            godot_error!(
                "CaveStreamer: '{node_name}' ({slug}) child '{CAVE_INTERIOR_MOUNT_NAME}' is not a Node3D"
            );
            return;
        };

        let world_origin = if node3d.is_inside_tree() {
            node3d.get_global_position()
        } else {
            node3d.get_position()
        };
        let yaw_rad = node3d.get_rotation().y;
        let record = CaveRecord {
            origin_m: [world_origin.x, world_origin.y, world_origin.z],
            exterior_radius_m,
        };
        let Some(idx) = self.policy.register_cave(record) else {
            godot_error!("CaveStreamer: '{node_name}' ({slug}) rejected by CaveStreamingPolicy");
            return;
        };
        debug_assert_eq!(idx, self.caves.len());
        let plan = generate_cave_interior(id.spec());
        let cached_gags = transform_cave_gags(&plan.gags, world_origin, yaw_rad);
        self.caves.push(RegisteredCave {
            id,
            slug,
            mount,
            scene_path,
            world_origin,
            cached_gags,
        });
    }

    fn load_cave(&mut self, cave_idx: usize, allow_sync: bool) -> Option<CaveActivation> {
        if self.mounted.contains_key(&cave_idx) {
            return None;
        }
        let (id, slug, scene_path, world_origin, cached_gags, mut mount_ref) = self
            .caves
            .get(cave_idx)
            .map(|c| {
                (
                    c.id,
                    c.slug.clone(),
                    c.scene_path.clone(),
                    c.world_origin,
                    c.cached_gags.clone(),
                    c.mount.clone(),
                )
            })?;

        if !mount_ref.is_instance_valid() {
            godot_error!("CaveStreamer: InteriorMount freed for cave '{slug}'");
            return None;
        }

        let origin_xz = [world_origin.x, world_origin.z];
        let scene = match self.scene_cache.acquire(&scene_path, origin_xz, allow_sync) {
            SceneAcquireResult::Ready(s) => s,
            SceneAcquireResult::Pending | SceneAcquireResult::Failed => return None,
        };
        let Some(raw_instance) = scene.instantiate() else {
            godot_error!("CaveStreamer: failed to instantiate '{scene_path}' for cave '{slug}'");
            self.scene_cache.release(&scene_path, origin_xz);
            return None;
        };
        let mut interior_node = match raw_instance.try_cast::<Node3D>() {
            Ok(n) => n,
            Err(orig) => {
                godot_error!("CaveStreamer: root of '{scene_path}' for cave '{slug}' is not a Node3D");
                orig.free();
                self.scene_cache.release(&scene_path, origin_xz);
                return None;
            }
        };

        interior_node.set_name("Interior");
        mount_ref.add_child(&interior_node);

        // Underground cave interiors are occluded from outdoor sun cascades — disable shadows.
        crate::world::scene_batcher::disable_all_shadows_recursive(&interior_node.clone().upcast());

        let mut lights = Vec::new();
        let mut probes = Vec::new();
        let mut relic: Option<Gd<Node3D>> = None;
        collect_cave_nodes(
            &interior_node.clone().upcast::<Node>(),
            &mut lights,
            &mut probes,
            &mut relic,
        );
        for light in &mut lights {
            light.set_visible(false);
        }
        for probe in &mut probes {
            probe.set_visible(false);
        }
        let relic_base_y = if let Some(r) = &mut relic {
            r.set_physics_interpolation_mode(godot::classes::node::PhysicsInterpolationMode::OFF);
            if self.collected_relics[id as usize] {
                r.set_visible(false);
            }
            r.get_position().y
        } else {
            0.0
        };

        let scene_props = activate_cave_props(&slug, &interior_node);
        let gags = cached_gags;
        let light_count = lights.len();

        self.mounted.insert(
            cave_idx,
            MountedCave {
                id,
                node: interior_node,
                scene_path,
                lights,
                light_visible: vec![false; light_count],
                light_desired: vec![false; light_count],
                probes,
                probes_visible: false,
                probes_desired: false,
                relic,
                relic_base_y,
                world_origin,
            },
        );
        self.lights_dirty = true;

        Some(CaveActivation {
            id,
            scene_props,
            gags,
        })
    }

    fn unload_cave(&mut self, cave_idx: usize) -> Option<SecretSiteId> {
        let mut mounted = self.mounted.remove(&cave_idx)?;
        if mounted.node.is_instance_valid() {
            // Rename before deferred free so same-frame reloads never collide on child name, and
            // avoid premature `remove_child` transient orphan spikes.
            mounted.node.set_name("_Unloading_Interior");
            mounted.node.set_visible(false);
            mounted.node.queue_free();
        }
        self.scene_cache.release(
            &mounted.scene_path,
            [mounted.world_origin.x, mounted.world_origin.z],
        );
        self.lights_dirty = true;
        Some(mounted.id)
    }

    fn refresh_active_lights(&mut self, focus_pos: Vector3) {
        let moved_enough = !self.last_light_focus_pos.is_finite()
            || (focus_pos - self.last_light_focus_pos).length_squared()
                >= LIGHT_REFRESH_MOVE_THRESHOLD_M * LIGHT_REFRESH_MOVE_THRESHOLD_M;
        if !self.lights_dirty && !moved_enough {
            return;
        }
        self.lights_dirty = false;
        self.last_light_focus_pos = focus_pos;

        self.light_candidates_scratch.clear();
        self.light_refs_scratch.clear();

        for (&cave_idx, mounted) in &mut self.mounted {
            mounted.light_desired.fill(false);
            mounted.probes_desired = false;
            for (light_idx, light) in mounted.lights.iter().enumerate() {
                if light.is_instance_valid() {
                    let pos = if light.is_inside_tree() {
                        light.get_global_position()
                    } else {
                        mounted.world_origin
                    };
                    let dist_sq = (pos - focus_pos).length_squared();
                    let ref_idx = self.light_refs_scratch.len();
                    self.light_refs_scratch.push(CaveLightRef {
                        cave_idx,
                        light_idx,
                    });
                    self.light_candidates_scratch.push((dist_sq, ref_idx));
                }
            }
        }

        let total = self.light_refs_scratch.len();
        self.light_enabled_scratch.resize(total, false);
        CaveStreamingPolicy::select_active_lights(
            &mut self.light_candidates_scratch,
            &mut self.light_enabled_scratch,
        );

        for (ref_idx, &enabled) in self.light_enabled_scratch.iter().enumerate() {
            if !enabled {
                continue;
            }
            let h = &self.light_refs_scratch[ref_idx];
            if let Some(mounted) = self.mounted.get_mut(&h.cave_idx) {
                if let Some(slot) = mounted.light_desired.get_mut(h.light_idx) {
                    *slot = true;
                }
                mounted.probes_desired = true;
            }
        }

        let mut active_count = 0usize;
        for mounted in self.mounted.values_mut() {
            for ((light, vis), &desired) in mounted
                .lights
                .iter_mut()
                .zip(mounted.light_visible.iter_mut())
                .zip(mounted.light_desired.iter())
            {
                if light.is_instance_valid() {
                    if *vis != desired {
                        light.set_visible(desired);
                        *vis = desired;
                    }
                    if desired {
                        active_count += 1;
                    }
                } else {
                    *vis = false;
                }
            }
            if mounted.probes_visible != mounted.probes_desired {
                let desired = mounted.probes_desired;
                for probe in &mut mounted.probes {
                    if probe.is_instance_valid() {
                        probe.set_visible(desired);
                    }
                }
                mounted.probes_visible = desired;
            }
        }
        self.active_cave_lights = active_count;
    }
}

fn collect_cave_nodes(
    node: &Gd<Node>,
    lights: &mut Vec<Gd<OmniLight3D>>,
    probes: &mut Vec<Gd<ReflectionProbe>>,
    relic: &mut Option<Gd<Node3D>>,
) {
    let name = node.get_name().to_string();
    if name.starts_with(CAVE_FILL_LIGHT_PREFIX) {
        if let Ok(light) = node.clone().try_cast::<OmniLight3D>() {
            lights.push(light);
        }
    } else if name == CAVE_PROBE_NODE_NAME {
        if let Ok(probe) = node.clone().try_cast::<ReflectionProbe>() {
            probes.push(probe);
        }
    } else if name == SECRET_RELIC_NODE_NAME && relic.is_none() {
        if let Ok(n3d) = node.clone().try_cast::<Node3D>() {
            *relic = Some(n3d);
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            collect_cave_nodes(&child, lights, probes, relic);
        }
    }
}

fn apply_prop_scale(body: &mut Gd<RigidBody3D>, kind: PropKind, scale: f32) {
    if !scale.is_finite() || (scale - 1.0).abs() <= PROP_SCALE_EPSILON {
        return;
    }
    if let Some(mut visuals) = body
        .get_node_or_null("Visuals")
        .and_then(|n| n.try_cast::<Node3D>().ok())
    {
        visuals.set_scale(Vector3::splat(scale));
    }
    if let Some(mut cs) = body
        .get_node_or_null("Collision")
        .and_then(|n| n.try_cast::<Node3D>().ok())
    {
        cs.set_position(Vector3::new(0.0, prop_collider_offset_y(kind) * scale, 0.0));
        cs.set_scale(Vector3::splat(scale));
    }
}

fn activate_cave_props(slug: &str, interior_node: &Gd<Node3D>) -> Vec<ScenePropHandle> {
    let Some(mut chaos_root) = interior_node
        .get_node_or_null(CAVE_CHAOS_PROPS_NODE_NAME)
        .and_then(|n| n.try_cast::<Node3D>().ok())
    else {
        return Vec::new();
    };
    let count = chaos_root.get_child_count();
    let mut handles = Vec::with_capacity(count as usize);
    for i in 0..count {
        let Some(child) = chaos_root.get_child(i) else {
            continue;
        };
        let child_name = child.get_name().to_string();
        let Ok(mut body) = child.try_cast::<RigidBody3D>() else {
            continue;
        };
        if !body.has_meta("prop_kind") {
            godot_error!("Cave '{slug}': ChaosProps child '{child_name}' missing metadata/prop_kind");
            continue;
        }
        let prop_slug = match body.get_meta("prop_kind").try_to::<GString>() {
            Ok(s) => s.to_string(),
            Err(err) => {
                godot_error!(
                    "Cave '{slug}': ChaosProps child '{child_name}' invalid prop_kind meta: {err}"
                );
                continue;
            }
        };
        let Some(kind) = prop_kind_from_slug(&prop_slug) else {
            godot_error!(
                "Cave '{slug}': ChaosProps child '{child_name}' unknown prop_kind '{prop_slug}'"
            );
            continue;
        };
        if body.has_meta("prop_scale") {
            match body.get_meta("prop_scale").try_to::<f32>() {
                Ok(scale) => apply_prop_scale(&mut body, kind, scale),
                Err(err) => {
                    godot_error!(
                        "Cave '{slug}': ChaosProps child '{child_name}' invalid prop_scale meta: {err}"
                    );
                }
            }
        }
        body.set_linear_velocity(Vector3::ZERO);
        body.set_angular_velocity(Vector3::ZERO);
        body.set_collision_layer(PROP_COLLISION_LAYER);
        body.set_collision_mask(PROP_COLLISION_MASK);
        body.set_freeze_enabled(false);
        body.set_sleeping(true);
        body.set_visible(true);
        handles.push(ScenePropHandle {
            body,
            kind,
            landmark: LandmarkId::HistoricCaveMine,
        });
    }
    chaos_root.set_visible(true);
    handles
}

fn transform_cave_gags(gags: &[CaveGagSpec], origin: Vector3, yaw_rad: f32) -> Vec<CaveGagSpec> {
    let origin_arr = [origin.x, origin.y, origin.z];
    let (s, c) = yaw_rad.sin_cos();
    let mut out = Vec::with_capacity(gags.len());
    for g in gags {
        let world_pos = local_to_world_arr(origin_arr, yaw_rad, g.pos);
        let world_dir = [
            g.dir[0] * c + g.dir[2] * s,
            g.dir[1],
            -g.dir[0] * s + g.dir[2] * c,
        ];
        out.push(CaveGagSpec {
            kind: g.kind,
            pos: world_pos,
            dir: world_dir,
            radius_m: g.radius_m,
            power: g.power,
            label: g.label,
        });
    }
    out
}

fn read_meta_string(node: &Gd<Node>, key: &str, node_name: &str) -> Option<String> {
    if !node.has_meta(key) {
        godot_error!("CaveStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<GString>() {
        Ok(val) => Some(val.to_string()),
        Err(err) => {
            godot_error!("CaveStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}

fn read_meta_i32(node: &Gd<Node>, key: &str, node_name: &str) -> Option<i32> {
    if !node.has_meta(key) {
        godot_error!("CaveStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<i32>() {
        Ok(val) => Some(val),
        Err(err) => {
            godot_error!("CaveStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}

fn read_meta_f32(node: &Gd<Node>, key: &str, node_name: &str) -> Option<f32> {
    if !node.has_meta(key) {
        godot_error!("CaveStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<f32>() {
        Ok(val) if val.is_finite() => Some(val),
        Ok(_) => {
            godot_error!("CaveStreamer: '{node_name}' non-finite metadata '{key}'");
            None
        }
        Err(err) => {
            godot_error!("CaveStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cave_at(x: f32, z: f32, radius_m: f32) -> CaveRecord {
        CaveRecord {
            origin_m: [x, 0.0, z],
            exterior_radius_m: radius_m,
        }
    }

    #[test]
    fn hysteresis_prevents_thrashing_between_load_and_unload_radii() {
        let mut policy = CaveStreamingPolicy::new();
        let c = policy
            .register_cave(cave_at(0.0, 0.0, 15.0))
            .expect("valid cave");

        // Edge dist = 86.0 > 85.0 -> stays unloaded.
        let p0 = policy.plan_tick([101.0, 0.0, 0.0], true);
        assert!(p0.to_load.is_empty());
        assert_eq!(policy.loaded_caves(), 0);

        // Edge dist = 85.0 <= 85.0 -> loads.
        let p1 = policy.plan_tick([100.0, 0.0, 0.0], true);
        assert_eq!(p1.to_load, vec![c]);
        assert!(policy.is_cave_loaded(c));

        // Inside hysteresis band (edge dist = 100.0) -> stays loaded.
        let p2 = policy.plan_tick([115.0, 0.0, 0.0], true);
        assert!(p2.to_unload.is_empty());
        assert!(policy.is_cave_loaded(c));

        // Exactly at UNLOAD_RADIUS_M (edge dist = 115.0) -> stays loaded.
        let p3 = policy.plan_tick([130.0, 0.0, 0.0], true);
        assert!(p3.to_unload.is_empty());
        assert!(policy.is_cave_loaded(c));

        // Past UNLOAD_RADIUS_M (edge dist = 115.5 > 115.0) -> unloads.
        let p4 = policy.plan_tick([130.5, 0.0, 0.0], true);
        assert_eq!(p4.to_unload, vec![c]);
        assert_eq!(policy.loaded_caves(), 0);
    }

    #[test]
    fn throttles_normal_tick_loads_and_enforces_max_active_caves() {
        let mut policy = CaveStreamingPolicy::new();
        for i in 0..5 {
            policy
                .register_cave(cave_at(i as f32 * 10.0, 0.0, 5.0))
                .expect("valid dense cave");
        }

        // Normal tick loads at most MAX_CAVE_LOADS_PER_TICK (1).
        let p1 = policy.plan_tick([0.0, 0.0, 0.0], false);
        assert_eq!(p1.to_load.len(), MAX_CAVE_LOADS_PER_TICK);
        assert_eq!(p1.to_load, vec![0]);

        let p2 = policy.plan_tick([0.0, 0.0, 0.0], false);
        assert_eq!(p2.to_load, vec![1]);

        // sync_all fills up to MAX_ACTIVE_CAVES (3), never exceeding it.
        let p3 = policy.plan_tick([0.0, 0.0, 0.0], true);
        assert_eq!(p3.to_load, vec![2]);
        assert_eq!(policy.loaded_caves(), MAX_ACTIVE_CAVES);

        // Moving close to caves 3 & 4 evicts farthest caves so loaded count stays <= 3.
        let p4 = policy.plan_tick([40.0, 0.0, 0.0], true);
        assert_eq!(policy.loaded_caves(), MAX_ACTIVE_CAVES);
        assert!(p4.to_unload.contains(&0));
        assert!(policy.is_cave_loaded(4));
        assert!(policy.is_cave_loaded(3));
        assert!(policy.is_cave_loaded(2));
        assert!(!policy.is_cave_loaded(0));
    }

    #[test]
    fn rejects_invalid_inputs_and_handles_failed_load_rollback() {
        let mut policy = CaveStreamingPolicy::new();
        assert!(policy.register_cave(cave_at(f32::NAN, 0.0, 5.0)).is_none());
        assert!(policy.register_cave(cave_at(0.0, 0.0, -2.0)).is_none());
        assert!(policy.register_cave(cave_at(0.0, f32::INFINITY, 5.0)).is_none());

        let c = policy
            .register_cave(cave_at(0.0, 0.0, 10.0))
            .expect("valid cave");
        let empty = policy.plan_tick([f32::NAN, 0.0, 0.0], true);
        assert!(empty.to_load.is_empty());

        let loaded = policy.plan_tick([0.0, 0.0, 0.0], true);
        assert_eq!(loaded.to_load, vec![c]);
        policy.mark_load_failed(c);
        assert!(!policy.is_cave_loaded(c));
        assert!(policy.loaded_caves() == 0);
    }

    #[test]
    fn filtered_plan_does_not_evict_active_cave_before_replacement_is_ready() {
        let mut policy = CaveStreamingPolicy::new();
        for i in 0..4 {
            policy
                .register_cave(cave_at(i as f32 * 10.0, 0.0, 5.0))
                .expect("valid cave");
        }
        // Fill all 3 active cave slots with caves 0, 1, 2.
        policy.plan_tick([0.0, 0.0, 0.0], true);
        assert_eq!(policy.loaded_caves(), MAX_ACTIVE_CAVES);

        // Move right next to cave 3 while its scene is NOT yet cached/ready.
        // Cave 0 must stay loaded so there is zero pop-out window.
        let unready = policy.plan_tick_filtered([30.0, 0.0, 0.0], false, |_| false);
        assert!(unready.to_unload.is_empty());
        assert!(unready.to_load.is_empty());
        assert!(policy.is_cave_loaded(0));
        assert!(!policy.is_cave_loaded(3));

        // Once cave 3 becomes cached/ready, cave 0 evicts and cave 3 mounts atomically.
        let ready = policy.plan_tick_filtered([30.0, 0.0, 0.0], false, |idx| idx == 3);
        assert_eq!(ready.to_unload, vec![0]);
        assert_eq!(ready.to_load, vec![3]);
        assert!(!policy.is_cave_loaded(0));
        assert!(policy.is_cave_loaded(3));
    }

    #[test]
    fn select_active_lights_caps_at_max_active_cave_lights() {
        let mut candidates: Vec<(f32, usize)> = (0..12)
            .map(|i| ((12 - i) as f32 * 5.0, i))
            .collect();
        let mut enabled = vec![false; 12];
        CaveStreamingPolicy::select_active_lights(&mut candidates, &mut enabled);

        let count = enabled.iter().filter(|&&v| v).count();
        assert_eq!(count, MAX_ACTIVE_CAVE_LIGHTS);
        // Indices 4..=11 have the smallest distances (5.0..=40.0).
        for i in 0..4 {
            assert!(!enabled[i], "expected far light {i} disabled");
        }
        for i in 4..12 {
            assert!(enabled[i], "expected near light {i} enabled");
        }
    }

    #[test]
    fn transform_cave_gags_rotates_position_and_direction_consistently() {
        let g = CaveGagSpec {
            kind: crate::world::caves::geometry::CaveGagKind::BounceMushroom,
            pos: [0.0, 0.2, 4.0],
            dir: [0.0, 0.8, 0.6],
            radius_m: 1.8,
            power: 16.0,
            label: "Mushroom Bounce",
        };
        let out = transform_cave_gags(&[g], Vector3::new(10.0, 5.0, 20.0), std::f32::consts::FRAC_PI_2);
        assert_eq!(out.len(), 1);
        assert!((out[0].pos[0] - 14.0).abs() < 1e-4);
        assert!((out[0].pos[1] - 5.2).abs() < 1e-4);
        assert!((out[0].pos[2] - 20.0).abs() < 1e-4);
        assert!((out[0].dir[0] - 0.6).abs() < 1e-4);
        assert!((out[0].dir[1] - 0.8).abs() < 1e-4);
        assert!(out[0].dir[2].abs() < 1e-4);
    }
}
