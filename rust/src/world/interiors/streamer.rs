//! Thin GDExtension bridge that streams standalone multi-floor building interior `.tscn` scenes
//! according to [`BuildingStreamingPolicy`].
//!
//! Discovers every building carrying `"floor_scene_paths"` metadata under `IslandWorld/Districts`,
//! `IslandWorld/MegalopolisSkyline`, and `IslandWorld/Landmarks`, mounts active floors at
//! `(0.0, floor_heights_m[f], 0.0)` under child `Node3D` `"InteriorMount"`, maintains a bounded
//! LRU `PackedScene` cache with threaded `ResourceLoader` preloading (`BoundedThreadedSceneCache`,
//! shared canonically with `CaveStreamer`), avoids transient orphan spikes on unload, diffs
//! `OmniLight3D` & `ReflectionProbe` visibility only on actual state changes, and enforces
//! `MAX_ACTIVE_INTERIOR_LIGHTS = 8`.

use crate::world::buildings::streaming_policy::{
    BuildingRecord, BuildingStreamStats, BuildingStreamingPolicy, FloorKey,
    MAX_ACTIVE_INTERIOR_LIGHTS, select_nearest_light_indices,
};
use godot::builtin::{PackedFloat32Array, PackedStringArray, Vector3};
use godot::classes::resource_loader::ThreadLoadStatus;
use godot::classes::{
    Node, Node3D, OmniLight3D, PackedScene, ReflectionProbe, Resource, ResourceLoader,
};
use godot::global::Error as GodotError;
use godot::obj::EngineEnum;
use godot::prelude::*;
use std::collections::HashMap;

const DISCOVERY_ROOTS: [&str; 3] = ["Districts", "MegalopolisSkyline", "Landmarks"];
const INTERIOR_MOUNT_NAME: &str = "InteriorMount";
const META_BUILDING_SLUG: &str = "building_slug";
const META_FLOOR_COUNT: &str = "floor_count";
const META_BASE_FLOOR_Y_M: &str = "base_floor_y_m";
const META_FLOOR_HEIGHTS_M: &str = "floor_heights_m";
const META_FLOOR_SCENE_PATHS: &str = "floor_scene_paths";
const META_FOOTPRINT_RADIUS_M: &str = "footprint_radius_m";
const META_ALLOW_INTERIOR_LIGHTS: &str = "allow_interior_lights";
const FILL_LIGHT_NODE_NAME: &str = "InteriorFillLight";
const PROBE_NODE_NAME: &str = "InteriorProbe";

/// Maximum cached floor `PackedScene` resources kept warm in the bounded LRU cache.
const MAX_CACHED_INTERIOR_SCENES: usize = 48;
/// Distance beyond which zero-ref cached floor scenes are reclaimed to free memory across districts.
const INTERIOR_CACHE_EVICT_DISTANCE_M: f32 = 200.0;
/// Minimum focus movement in meters required before recomputing active interior lights/probes.
const LIGHT_REFRESH_MOVE_THRESHOLD_M: f32 = 0.25;

struct CachedSceneEntry {
    scene: Gd<PackedScene>,
    ref_count: usize,
    last_used_tick: u64,
    last_used_xz: [f32; 2],
}

/// Outcome of acquiring a `PackedScene` from [`BoundedThreadedSceneCache`].
pub(crate) enum SceneAcquireResult {
    Ready(Gd<PackedScene>),
    Pending,
    Failed,
}

/// Canonical bounded LRU `PackedScene` cache with threaded background preloading via Godot's
/// `ResourceLoader` (`load_threaded_request` / `load_threaded_get_status` / `load_threaded_get`).
///
/// Shared by both [`BuildingInteriorStreamer`] and [`crate::world::caves::streamer::CaveStreamer`].
pub(crate) struct BoundedThreadedSceneCache {
    owner_tag: &'static str,
    max_cached_scenes: usize,
    evict_distance_m: f32,
    tick_counter: u64,
    entries: HashMap<String, CachedSceneEntry>,
    pending_loads: HashMap<String, [f32; 2]>,
    pending_keys_scratch: Vec<String>,
}

impl BoundedThreadedSceneCache {
    pub(crate) fn new(
        owner_tag: &'static str,
        max_cached_scenes: usize,
        evict_distance_m: f32,
    ) -> Self {
        Self {
            owner_tag,
            max_cached_scenes,
            evict_distance_m,
            tick_counter: 0,
            entries: HashMap::new(),
            pending_loads: HashMap::new(),
            pending_keys_scratch: Vec::new(),
        }
    }

    #[inline]
    pub(crate) fn cached_count(&self) -> usize {
        self.entries.len()
    }

    /// Advances the LRU clock and collects any background threaded loads that have finished.
    pub(crate) fn begin_tick(&mut self, focus_xz: [f32; 2]) {
        self.tick_counter = self.tick_counter.saturating_add(1);
        if self.pending_loads.is_empty() {
            return;
        }

        self.pending_keys_scratch.clear();
        self.pending_keys_scratch
            .extend(self.pending_loads.keys().cloned());

        let mut loader = ResourceLoader::singleton();
        let max_dist_sq = self.evict_distance_m * self.evict_distance_m;
        let focus_finite = focus_xz[0].is_finite() && focus_xz[1].is_finite();
        let mut keys = std::mem::take(&mut self.pending_keys_scratch);

        for path in keys.drain(..) {
            let status = poll_threaded_status(&mut loader, &path);
            if status == ThreadLoadStatus::IN_PROGRESS.ord() {
                continue;
            }
            let Some(origin_xz) = self.pending_loads.remove(&path) else {
                continue;
            };
            if status == ThreadLoadStatus::LOADED.ord() {
                let Some(scene) = take_threaded_scene(&mut loader, &path, self.owner_tag) else {
                    continue;
                };
                let near_focus = !focus_finite || {
                    let dx = focus_xz[0] - origin_xz[0];
                    let dz = focus_xz[1] - origin_xz[1];
                    dx * dx + dz * dz <= max_dist_sq
                };
                if near_focus && !self.entries.contains_key(&path) {
                    self.entries.insert(
                        path,
                        CachedSceneEntry {
                            scene,
                            ref_count: 0,
                            last_used_tick: self.tick_counter,
                            last_used_xz: origin_xz,
                        },
                    );
                    self.enforce_lru_cap();
                }
            } else {
                // Collect failed/invalid entry from Godot's threaded loader to prevent resource leaks.
                let _ = loader.try_call(
                    "load_threaded_get",
                    &[GString::from(path.as_str()).to_variant()],
                );
                godot_error!(
                    "{}: threaded load failed for '{path}' (status={status})",
                    self.owner_tag
                );
            }
        }
        self.pending_keys_scratch = keys;
    }

    /// Enqueues a non-blocking background `ResourceLoader` load if `path` is neither cached nor pending.
    pub(crate) fn request_preload(&mut self, path: &str, origin_xz: [f32; 2]) {
        if let Some(entry) = self.entries.get_mut(path) {
            entry.last_used_tick = self.tick_counter;
            entry.last_used_xz = origin_xz;
            return;
        }
        if let Some(pos) = self.pending_loads.get_mut(path) {
            *pos = origin_xz;
            return;
        }

        let mut loader = ResourceLoader::singleton();
        if let Some(scene) = try_get_engine_cached_scene(&loader, path) {
            self.entries.insert(
                path.to_string(),
                CachedSceneEntry {
                    scene,
                    ref_count: 0,
                    last_used_tick: self.tick_counter,
                    last_used_xz: origin_xz,
                },
            );
            self.enforce_lru_cap();
            return;
        }

        match loader.try_call(
            "load_threaded_request",
            &[
                GString::from(path).to_variant(),
                GString::from("PackedScene").to_variant(),
            ],
        ) {
            Ok(ret) if ret.try_to::<i32>().ok() == Some(GodotError::OK.ord()) => {
                self.pending_loads.insert(path.to_string(), origin_xz);
            }
            Ok(ret) => {
                godot_warn!(
                    "{}: load_threaded_request('{path}') returned {ret}",
                    self.owner_tag
                );
            }
            Err(err) => {
                godot_warn!(
                    "{}: load_threaded_request('{path}') call error: {err}",
                    self.owner_tag
                );
            }
        }
    }

    /// Acquires a ref-counted `PackedScene`. When `allow_sync` is `false`, never blocks the main
    /// thread on disk I/O and returns [`SceneAcquireResult::Pending`] while the background load runs.
    pub(crate) fn acquire(
        &mut self,
        path: &str,
        origin_xz: [f32; 2],
        allow_sync: bool,
    ) -> SceneAcquireResult {
        if let Some(entry) = self.entries.get_mut(path) {
            entry.ref_count = entry.ref_count.saturating_add(1);
            entry.last_used_tick = self.tick_counter;
            entry.last_used_xz = origin_xz;
            return SceneAcquireResult::Ready(entry.scene.clone());
        }

        let mut loader = ResourceLoader::singleton();
        if !self.pending_loads.contains_key(path) {
            if let Some(scene) = try_get_engine_cached_scene(&loader, path) {
                self.entries.insert(
                    path.to_string(),
                    CachedSceneEntry {
                        scene: scene.clone(),
                        ref_count: 1,
                        last_used_tick: self.tick_counter,
                        last_used_xz: origin_xz,
                    },
                );
                self.enforce_lru_cap();
                return SceneAcquireResult::Ready(scene);
            }
        }

        if !allow_sync {
            if self.pending_loads.contains_key(path) {
                let status = poll_threaded_status(&mut loader, path);
                if status == ThreadLoadStatus::LOADED.ord() {
                    self.pending_loads.remove(path);
                    let Some(scene) = take_threaded_scene(&mut loader, path, self.owner_tag) else {
                        return SceneAcquireResult::Failed;
                    };
                    self.entries.insert(
                        path.to_string(),
                        CachedSceneEntry {
                            scene: scene.clone(),
                            ref_count: 1,
                            last_used_tick: self.tick_counter,
                            last_used_xz: origin_xz,
                        },
                    );
                    self.enforce_lru_cap();
                    return SceneAcquireResult::Ready(scene);
                }
                if status == ThreadLoadStatus::IN_PROGRESS.ord() {
                    return SceneAcquireResult::Pending;
                }
                self.pending_loads.remove(path);
                let _ = loader.try_call(
                    "load_threaded_get",
                    &[GString::from(path).to_variant()],
                );
                godot_error!(
                    "{}: threaded load failed for '{path}' (status={status})",
                    self.owner_tag
                );
                return SceneAcquireResult::Failed;
            }

            drop(loader);
            self.request_preload(path, origin_xz);
            if let Some(entry) = self.entries.get_mut(path) {
                entry.ref_count = entry.ref_count.saturating_add(1);
                entry.last_used_tick = self.tick_counter;
                entry.last_used_xz = origin_xz;
                return SceneAcquireResult::Ready(entry.scene.clone());
            }
            return if self.pending_loads.contains_key(path) {
                SceneAcquireResult::Pending
            } else {
                SceneAcquireResult::Failed
            };
        }

        // Synchronous path (`sync_all == true`): collect any in-flight request or load directly.
        if self.pending_loads.remove(path).is_some() {
            if let Some(scene) = take_threaded_scene(&mut loader, path, self.owner_tag) {
                self.entries.insert(
                    path.to_string(),
                    CachedSceneEntry {
                        scene: scene.clone(),
                        ref_count: 1,
                        last_used_tick: self.tick_counter,
                        last_used_xz: origin_xz,
                    },
                );
                self.enforce_lru_cap();
                return SceneAcquireResult::Ready(scene);
            }
        }

        let Some(res) = loader.load(path) else {
            godot_error!("{}: failed to load scene '{path}'", self.owner_tag);
            return SceneAcquireResult::Failed;
        };
        let Ok(scene) = res.try_cast::<PackedScene>() else {
            godot_error!("{}: resource '{path}' is not a PackedScene", self.owner_tag);
            return SceneAcquireResult::Failed;
        };
        self.entries.insert(
            path.to_string(),
            CachedSceneEntry {
                scene: scene.clone(),
                ref_count: 1,
                last_used_tick: self.tick_counter,
                last_used_xz: origin_xz,
            },
        );
        self.enforce_lru_cap();
        SceneAcquireResult::Ready(scene)
    }

    /// Decrements `ref_count` without immediately evicting the scene so boundary crossings reuse it.
    pub(crate) fn release(&mut self, path: &str, origin_xz: [f32; 2]) {
        if let Some(entry) = self.entries.get_mut(path) {
            entry.ref_count = entry.ref_count.saturating_sub(1);
            entry.last_used_tick = self.tick_counter;
            entry.last_used_xz = origin_xz;
        }
        self.enforce_lru_cap();
    }

    /// Evicts zero-ref cached scenes whose last-used location is far beyond `evict_distance_m`,
    /// keeping memory bounded across the 4 km island without thrashing local boundary crossings.
    pub(crate) fn reclaim_far_unused(&mut self, focus_xz: [f32; 2]) {
        if self.entries.is_empty() || !focus_xz[0].is_finite() || !focus_xz[1].is_finite() {
            return;
        }
        let max_dist_sq = self.evict_distance_m * self.evict_distance_m;
        self.entries.retain(|_, entry| {
            if entry.ref_count > 0 {
                return true;
            }
            let dx = focus_xz[0] - entry.last_used_xz[0];
            let dz = focus_xz[1] - entry.last_used_xz[1];
            dx * dx + dz * dz <= max_dist_sq
        });
    }

    /// Drains all in-flight threaded loader requests and drops all cached `PackedScene` handles.
    pub(crate) fn shutdown(&mut self) {
        if !self.pending_loads.is_empty() {
            let mut loader = ResourceLoader::singleton();
            for path in self.pending_loads.keys() {
                let status = poll_threaded_status(&mut loader, path);
                if status != ThreadLoadStatus::INVALID_RESOURCE.ord() {
                    let _ = loader.try_call(
                        "load_threaded_get",
                        &[GString::from(path.as_str()).to_variant()],
                    );
                }
            }
            self.pending_loads.clear();
        }
        self.entries.clear();
        self.pending_keys_scratch.clear();
    }

    fn enforce_lru_cap(&mut self) {
        while self.entries.len() > self.max_cached_scenes {
            let victim = self
                .entries
                .iter()
                .filter(|(_, e)| e.ref_count == 0)
                .min_by(|(ka, ea), (kb, eb)| {
                    ea.last_used_tick
                        .cmp(&eb.last_used_tick)
                        .then_with(|| ka.cmp(kb))
                })
                .map(|(k, _)| k.clone());
            let Some(key) = victim else {
                break;
            };
            self.entries.remove(&key);
        }
    }
}

fn try_get_engine_cached_scene(loader: &Gd<ResourceLoader>, path: &str) -> Option<Gd<PackedScene>> {
    if !loader.has_cached(path) {
        return None;
    }
    let res = loader.get_cached_ref(path)?;
    if !res.is_instance_valid() {
        return None;
    }
    res.try_cast::<PackedScene>().ok()
}

fn poll_threaded_status(loader: &mut Gd<ResourceLoader>, path: &str) -> i32 {
    match loader.try_call(
        "load_threaded_get_status",
        &[GString::from(path).to_variant()],
    ) {
        Ok(val) => val
            .try_to::<i32>()
            .unwrap_or(ThreadLoadStatus::FAILED.ord()),
        Err(_) => ThreadLoadStatus::FAILED.ord(),
    }
}

fn take_threaded_scene(
    loader: &mut Gd<ResourceLoader>,
    path: &str,
    owner_tag: &str,
) -> Option<Gd<PackedScene>> {
    let ret = match loader.try_call("load_threaded_get", &[GString::from(path).to_variant()]) {
        Ok(v) => v,
        Err(err) => {
            godot_error!("{owner_tag}: load_threaded_get('{path}') call error: {err}");
            return None;
        }
    };
    let Ok(res) = ret.try_to::<Gd<Resource>>() else {
        godot_error!("{owner_tag}: load_threaded_get('{path}') returned null/non-Resource");
        return None;
    };
    if !res.is_instance_valid() {
        godot_error!("{owner_tag}: load_threaded_get('{path}') returned invalid Resource");
        return None;
    }
    match res.try_cast::<PackedScene>() {
        Ok(scene) => Some(scene),
        Err(_) => {
            godot_error!("{owner_tag}: threaded resource '{path}' is not a PackedScene");
            None
        }
    }
}

struct RegisteredBuilding {
    slug: String,
    mount: Gd<Node3D>,
    floor_scene_paths: Vec<String>,
    allow_interior_lights: bool,
}

struct MountedFloor {
    node: Gd<Node3D>,
    scene_path: String,
    lights: Vec<Gd<OmniLight3D>>,
    light_visible: Vec<bool>,
    light_desired: Vec<bool>,
    probes: Vec<Gd<ReflectionProbe>>,
    probes_visible: bool,
    probes_desired: bool,
    world_origin: Vector3,
    allow_interior_lights: bool,
}

struct LightHandleRef {
    floor_key: FloorKey,
    light_idx: usize,
}

/// Runtime streamer managing dynamic mounting, bounded LRU threaded scene caching, unloading, and
/// diffed active light/probe capping for all multi-floor building interiors on the island.
pub struct BuildingInteriorStreamer {
    policy: BuildingStreamingPolicy,
    buildings: Vec<RegisteredBuilding>,
    scene_cache: BoundedThreadedSceneCache,
    mounted_floors: HashMap<FloorKey, MountedFloor>,
    active_interior_lights: usize,
    last_light_focus_pos: Vector3,
    lights_dirty: bool,
    light_candidates_scratch: Vec<(f32, usize)>,
    light_refs_scratch: Vec<LightHandleRef>,
    light_enabled_scratch: Vec<bool>,
}

impl Default for BuildingInteriorStreamer {
    fn default() -> Self {
        Self::new()
    }
}

impl BuildingInteriorStreamer {
    /// Creates an empty streamer with zero registered buildings.
    pub fn new() -> Self {
        Self {
            policy: BuildingStreamingPolicy::new(),
            buildings: Vec::new(),
            scene_cache: BoundedThreadedSceneCache::new(
                "BuildingInteriorStreamer",
                MAX_CACHED_INTERIOR_SCENES,
                INTERIOR_CACHE_EVICT_DISTANCE_M,
            ),
            mounted_floors: HashMap::new(),
            active_interior_lights: 0,
            last_light_focus_pos: Vector3::new(f32::NAN, f32::NAN, f32::NAN),
            lights_dirty: true,
            light_candidates_scratch: Vec::new(),
            light_refs_scratch: Vec::new(),
            light_enabled_scratch: Vec::new(),
        }
    }

    /// Walks `IslandWorld/{Districts,MegalopolisSkyline,Landmarks}` and registers every building
    /// carrying `"floor_scene_paths"` metadata.
    pub fn attach(island_world: &Gd<Node>) -> Self {
        let mut streamer = Self::new();
        for root_name in DISCOVERY_ROOTS {
            let Some(section) = island_world.get_node_or_null(root_name) else {
                continue;
            };
            streamer.discover_recursive(&section);
        }
        streamer
    }

    /// Advances streaming policy for `focus_pos`, unloads distant floors, preloads/mounts newly
    /// active floors, and enforces the global active interior light cap without visibility thrash.
    pub fn update(&mut self, focus_pos: Vector3, sync_all: bool) {
        if !focus_pos.is_finite() {
            return;
        }
        let focus_xz = [focus_pos.x, focus_pos.z];
        self.scene_cache.begin_tick(focus_xz);

        let plan = self
            .policy
            .plan_tick([focus_pos.x, focus_pos.y, focus_pos.z], sync_all);

        for key in plan.to_unload {
            self.unload_floor(key);
        }

        // In async gameplay ticks, enqueue background threaded preloads for all desired floors
        // so Godot's loader thread prepares upcoming floors in parallel off the main thread.
        if !sync_all {
            for key in self.policy.desired_floor_keys() {
                if self.mounted_floors.contains_key(&key) {
                    continue;
                }
                if let (Some(b), Some(rec)) = (
                    self.buildings.get(key.building_idx),
                    self.policy.building(key.building_idx),
                ) {
                    if let Some(path) = b.floor_scene_paths.get(key.floor_idx) {
                        self.scene_cache
                            .request_preload(path, [rec.origin_m[0], rec.origin_m[2]]);
                    }
                }
            }
        }

        for key in plan.to_load {
            if !self.load_floor(key, sync_all) {
                self.policy.mark_load_failed(key);
            }
        }

        self.scene_cache.reclaim_far_unused(focus_xz);
        self.refresh_active_lights(focus_pos);
    }

    /// Returns live building-stream counters for telemetry, debug HUD, and GDScript tests.
    pub fn stats(&self) -> BuildingStreamStats {
        BuildingStreamStats {
            registered_buildings: self.policy.registered_buildings(),
            loaded_buildings: self.policy.loaded_buildings(),
            loaded_floors: self.mounted_floors.len(),
            cached_floor_scenes: self.scene_cache.cached_count(),
            total_realized_floors: self.policy.total_realized_floors(),
            active_interior_lights: self.active_interior_lights,
        }
    }

    /// Unmounts and frees every loaded floor and drops all cached `PackedScene` handles.
    pub fn shutdown(&mut self) {
        let keys: Vec<FloorKey> = self.mounted_floors.keys().copied().collect();
        for key in keys {
            self.unload_floor(key);
        }
        self.scene_cache.shutdown();
        self.policy.clear_loaded();
        self.active_interior_lights = 0;
        self.last_light_focus_pos = Vector3::new(f32::NAN, f32::NAN, f32::NAN);
        self.lights_dirty = true;
        self.light_candidates_scratch.clear();
        self.light_refs_scratch.clear();
        self.light_enabled_scratch.clear();
    }

    fn discover_recursive(&mut self, node: &Gd<Node>) {
        if node.has_meta(META_FLOOR_SCENE_PATHS) {
            self.try_register_building(node);
            return;
        }
        let child_count = node.get_child_count();
        for i in 0..child_count {
            if let Some(child) = node.get_child(i) {
                self.discover_recursive(&child);
            }
        }
    }

    fn try_register_building(&mut self, node: &Gd<Node>) {
        let node_name = node.get_name().to_string();
        let Ok(node3d) = node.clone().try_cast::<Node3D>() else {
            godot_error!("BuildingInteriorStreamer: '{node_name}' has floor_scene_paths but is not a Node3D");
            return;
        };

        let Some(slug) = read_meta_string(node, META_BUILDING_SLUG, &node_name) else {
            return;
        };
        let Some(floor_count_i32) = read_meta_i32(node, META_FLOOR_COUNT, &node_name) else {
            return;
        };
        if floor_count_i32 <= 0 {
            godot_error!("BuildingInteriorStreamer: '{node_name}' ({slug}) invalid floor_count={floor_count_i32}");
            return;
        }
        let floor_count = floor_count_i32 as usize;

        let Some(base_floor_y_m) = read_meta_f32(node, META_BASE_FLOOR_Y_M, &node_name) else {
            return;
        };
        let Some(heights_arr) = read_meta_f32_array(node, META_FLOOR_HEIGHTS_M, &node_name) else {
            return;
        };
        let Some(paths_arr) = read_meta_string_array(node, META_FLOOR_SCENE_PATHS, &node_name) else {
            return;
        };
        let Some(footprint_radius_m) = read_meta_f32(node, META_FOOTPRINT_RADIUS_M, &node_name) else {
            return;
        };
        let Some(allow_interior_lights) = read_meta_bool(node, META_ALLOW_INTERIOR_LIGHTS, &node_name) else {
            return;
        };

        if heights_arr.len() != floor_count {
            godot_error!(
                "BuildingInteriorStreamer: '{node_name}' ({slug}) floor_heights_m len {} != floor_count {floor_count}",
                heights_arr.len()
            );
            return;
        }
        if paths_arr.len() != floor_count {
            godot_error!(
                "BuildingInteriorStreamer: '{node_name}' ({slug}) floor_scene_paths len {} != floor_count {floor_count}",
                paths_arr.len()
            );
            return;
        }

        let mut floor_heights_m = Vec::with_capacity(floor_count);
        for i in 0..floor_count {
            let Some(h) = heights_arr.get(i) else {
                godot_error!("BuildingInteriorStreamer: '{node_name}' ({slug}) missing floor_heights_m[{i}]");
                return;
            };
            if !h.is_finite() {
                godot_error!("BuildingInteriorStreamer: '{node_name}' ({slug}) non-finite floor_heights_m[{i}]");
                return;
            }
            floor_heights_m.push(h);
        }

        let mut floor_scene_paths = Vec::with_capacity(floor_count);
        for i in 0..floor_count {
            let Some(p) = paths_arr.get(i) else {
                godot_error!("BuildingInteriorStreamer: '{node_name}' ({slug}) missing floor_scene_paths[{i}]");
                return;
            };
            let s = p.to_string();
            if s.is_empty() {
                godot_error!("BuildingInteriorStreamer: '{node_name}' ({slug}) empty floor_scene_paths[{i}]");
                return;
            }
            floor_scene_paths.push(s);
        }

        let Some(mount_node) = node3d.get_node_or_null(INTERIOR_MOUNT_NAME) else {
            godot_error!(
                "BuildingInteriorStreamer: '{node_name}' ({slug}) missing required child Node3D '{INTERIOR_MOUNT_NAME}'"
            );
            return;
        };
        let Ok(mount) = mount_node.try_cast::<Node3D>() else {
            godot_error!(
                "BuildingInteriorStreamer: '{node_name}' ({slug}) child '{INTERIOR_MOUNT_NAME}' is not a Node3D"
            );
            return;
        };

        let global_pos = if node3d.is_inside_tree() {
            node3d.get_global_position()
        } else {
            node3d.get_position()
        };
        let record = BuildingRecord {
            origin_m: [global_pos.x, global_pos.y, global_pos.z],
            footprint_radius_m,
            base_floor_y_m,
            floor_heights_m,
            allow_interior_lights,
        };
        let Some(idx) = self.policy.register_building(record) else {
            godot_error!(
                "BuildingInteriorStreamer: '{node_name}' ({slug}) rejected by BuildingStreamingPolicy"
            );
            return;
        };
        debug_assert_eq!(idx, self.buildings.len());
        self.buildings.push(RegisteredBuilding {
            slug,
            mount,
            floor_scene_paths,
            allow_interior_lights,
        });
    }

    fn load_floor(&mut self, key: FloorKey, allow_sync: bool) -> bool {
        if self.mounted_floors.contains_key(&key) {
            return true;
        }
        let Some((slug, scene_path, allow_lights, local_y, origin_m, mut mount_ref)) = self
            .buildings
            .get(key.building_idx)
            .and_then(|b| {
                let p = b.floor_scene_paths.get(key.floor_idx)?.clone();
                let rec = self.policy.building(key.building_idx)?;
                let local_y = rec.floor_heights_m.get(key.floor_idx).copied()?;
                Some((
                    b.slug.clone(),
                    p,
                    b.allow_interior_lights,
                    local_y,
                    rec.origin_m,
                    b.mount.clone(),
                ))
            })
        else {
            godot_error!(
                "BuildingInteriorStreamer: invalid FloorKey ({}, {}) during load",
                key.building_idx,
                key.floor_idx
            );
            return false;
        };

        if !mount_ref.is_instance_valid() {
            godot_error!("BuildingInteriorStreamer: InteriorMount freed for '{slug}'");
            return false;
        }

        let origin_xz = [origin_m[0], origin_m[2]];
        let scene = match self.scene_cache.acquire(&scene_path, origin_xz, allow_sync) {
            SceneAcquireResult::Ready(s) => s,
            SceneAcquireResult::Pending | SceneAcquireResult::Failed => return false,
        };
        let Some(raw_instance) = scene.instantiate() else {
            godot_error!(
                "BuildingInteriorStreamer: failed to instantiate '{scene_path}' for '{slug}' floor {}",
                key.floor_idx
            );
            self.scene_cache.release(&scene_path, origin_xz);
            return false;
        };
        let mut floor_node = match raw_instance.try_cast::<Node3D>() {
            Ok(n) => n,
            Err(orig) => {
                godot_error!(
                    "BuildingInteriorStreamer: root of '{scene_path}' for '{slug}' is not a Node3D"
                );
                orig.free();
                self.scene_cache.release(&scene_path, origin_xz);
                return false;
            }
        };

        floor_node.set_name(&format!("Floor_{:02}", key.floor_idx));
        floor_node.set_position(Vector3::new(0.0, local_y, 0.0));
        mount_ref.add_child(&floor_node);

        let mut lights = Vec::new();
        let mut probes = Vec::new();
        collect_floor_lighting(
            &floor_node.clone().upcast::<Node>(),
            &mut lights,
            &mut probes,
        );
        for light in &mut lights {
            light.set_visible(false);
        }
        for probe in &mut probes {
            probe.set_visible(false);
        }

        let base_origin = if mount_ref.is_instance_valid() && mount_ref.is_inside_tree() {
            mount_ref.get_global_position()
        } else {
            Vector3::new(origin_m[0], origin_m[1], origin_m[2])
        };
        let world_origin = base_origin + Vector3::new(0.0, local_y, 0.0);
        let light_count = lights.len();
        self.mounted_floors.insert(
            key,
            MountedFloor {
                node: floor_node,
                scene_path,
                lights,
                light_visible: vec![false; light_count],
                light_desired: vec![false; light_count],
                probes,
                probes_visible: false,
                probes_desired: false,
                world_origin,
                allow_interior_lights: allow_lights,
            },
        );
        self.lights_dirty = true;
        true
    }

    fn unload_floor(&mut self, key: FloorKey) {
        let Some(mut mounted) = self.mounted_floors.remove(&key) else {
            return;
        };
        if mounted.node.is_instance_valid() {
            // Rename before deferred free so a same-frame reload of the same floor index cannot
            // collide on child name, and avoid premature `remove_child` transient orphan spikes.
            mounted
                .node
                .set_name(&format!("_Unloading_Floor_{:02}", key.floor_idx));
            mounted.node.set_visible(false);
            mounted.node.queue_free();
        }
        self.scene_cache.release(
            &mounted.scene_path,
            [mounted.world_origin.x, mounted.world_origin.z],
        );
        self.lights_dirty = true;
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

        // Compute desired light/probe visibility without touching Godot scene-tree visibility yet.
        for (&key, mounted) in &mut self.mounted_floors {
            mounted.light_desired.fill(false);
            mounted.probes_desired = false;
            if !mounted.allow_interior_lights || mounted.lights.is_empty() {
                continue;
            }
            let dist_sq = (mounted.world_origin - focus_pos).length_squared();
            for (light_idx, light) in mounted.lights.iter().enumerate() {
                if light.is_instance_valid() {
                    let ref_idx = self.light_refs_scratch.len();
                    self.light_refs_scratch.push(LightHandleRef {
                        floor_key: key,
                        light_idx,
                    });
                    self.light_candidates_scratch.push((dist_sq, ref_idx));
                }
            }
        }

        let total = self.light_refs_scratch.len();
        self.light_enabled_scratch.resize(total, false);
        select_nearest_light_indices(
            &mut self.light_candidates_scratch,
            MAX_ACTIVE_INTERIOR_LIGHTS,
            &mut self.light_enabled_scratch,
        );

        for (ref_idx, &enabled) in self.light_enabled_scratch.iter().enumerate() {
            if !enabled {
                continue;
            }
            let h = &self.light_refs_scratch[ref_idx];
            if let Some(mounted) = self.mounted_floors.get_mut(&h.floor_key) {
                if let Some(slot) = mounted.light_desired.get_mut(h.light_idx) {
                    *slot = true;
                }
                mounted.probes_desired = true;
            }
        }

        // Diff against cached visibility so `set_visible` is only called on actual state transitions.
        let mut active_count = 0usize;
        for mounted in self.mounted_floors.values_mut() {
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
        self.active_interior_lights = active_count;
    }
}

fn collect_floor_lighting(
    node: &Gd<Node>,
    lights: &mut Vec<Gd<OmniLight3D>>,
    probes: &mut Vec<Gd<ReflectionProbe>>,
) {
    let name = node.get_name().to_string();
    if name == FILL_LIGHT_NODE_NAME {
        if let Ok(light) = node.clone().try_cast::<OmniLight3D>() {
            lights.push(light);
        }
    } else if name == PROBE_NODE_NAME {
        if let Ok(probe) = node.clone().try_cast::<ReflectionProbe>() {
            probes.push(probe);
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            collect_floor_lighting(&child, lights, probes);
        }
    }
}

fn read_meta_string(node: &Gd<Node>, key: &str, node_name: &str) -> Option<String> {
    if !node.has_meta(key) {
        godot_error!("BuildingInteriorStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<GString>() {
        Ok(val) => Some(val.to_string()),
        Err(err) => {
            godot_error!("BuildingInteriorStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}

fn read_meta_i32(node: &Gd<Node>, key: &str, node_name: &str) -> Option<i32> {
    if !node.has_meta(key) {
        godot_error!("BuildingInteriorStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<i32>() {
        Ok(val) => Some(val),
        Err(err) => {
            godot_error!("BuildingInteriorStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}

fn read_meta_f32(node: &Gd<Node>, key: &str, node_name: &str) -> Option<f32> {
    if !node.has_meta(key) {
        godot_error!("BuildingInteriorStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<f32>() {
        Ok(val) if val.is_finite() => Some(val),
        Ok(_) => {
            godot_error!("BuildingInteriorStreamer: '{node_name}' non-finite metadata '{key}'");
            None
        }
        Err(err) => {
            godot_error!("BuildingInteriorStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}

fn read_meta_bool(node: &Gd<Node>, key: &str, node_name: &str) -> Option<bool> {
    if !node.has_meta(key) {
        godot_error!("BuildingInteriorStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<bool>() {
        Ok(val) => Some(val),
        Err(err) => {
            godot_error!("BuildingInteriorStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}

fn read_meta_f32_array(node: &Gd<Node>, key: &str, node_name: &str) -> Option<PackedFloat32Array> {
    if !node.has_meta(key) {
        godot_error!("BuildingInteriorStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<PackedFloat32Array>() {
        Ok(val) => Some(val),
        Err(err) => {
            godot_error!("BuildingInteriorStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}

fn read_meta_string_array(node: &Gd<Node>, key: &str, node_name: &str) -> Option<PackedStringArray> {
    if !node.has_meta(key) {
        godot_error!("BuildingInteriorStreamer: '{node_name}' missing metadata '{key}'");
        return None;
    }
    match node.get_meta(key).try_to::<PackedStringArray>() {
        Ok(val) => Some(val),
        Err(err) => {
            godot_error!("BuildingInteriorStreamer: '{node_name}' invalid metadata '{key}': {err}");
            None
        }
    }
}
