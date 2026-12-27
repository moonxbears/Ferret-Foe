//! Pure-Rust (Godot-free) spatial hash scheduler and policy engine for multi-floor building
//! interior streaming.
//!
//! Coordinates are world-space meters (`+Y` up, XZ ground plane). Horizontal load/unload
//! hysteresis radii are measured from each building's edge (`dist_xz - footprint_radius_m`).
//! Nearby multi-floor buildings stream a vertical sliding window around the player's current
//! floor, always keeping Floor `0` ready within ground-level proximity.

use std::collections::{HashMap, HashSet};

/// Spatial hash cell width/depth in world meters (`64 m × 64 m`).
pub const SPATIAL_CELL_SIZE_M: f32 = 64.0;
/// Edge-to-player horizontal distance at or below which a building activates streaming.
pub const LOAD_RADIUS_M: f32 = 58.0;
/// Edge-to-player horizontal distance beyond which a building unloads all floors.
pub const UNLOAD_RADIUS_M: f32 = 78.0;
/// Number of floors below the clamped player floor included in the vertical sliding window.
pub const WINDOW_BELOW_FLOORS: usize = 1;
/// Number of floors above the clamped player floor included in the vertical sliding window.
pub const WINDOW_ABOVE_FLOORS: usize = 2;
/// Vertical proximity to `base_floor_y_m` within which Floor `0` is always kept ready.
pub const GROUND_LOBBY_READY_HEIGHT_M: f32 = 10.0;
/// Maximum floor scenes loaded per normal (`sync_all == false`) tick.
pub const MAX_LOADS_PER_TICK: usize = 1;
/// Maximum floor scenes unloaded per normal (`sync_all == false`) tick.
pub const MAX_UNLOADS_PER_TICK: usize = 4;
/// Strict global cap on simultaneously mounted interior floors across the entire island.
pub const MAX_ACTIVE_FLOORS: usize = 28;
/// Strict global cap on simultaneously visible interior `OmniLight3D` nodes.
pub const MAX_ACTIVE_INTERIOR_LIGHTS: usize = 8;

/// Unique identifier for a single realized floor inside a registered building.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FloorKey {
    /// Index into the scheduler's registered building table.
    pub building_idx: usize,
    /// Zero-based floor index (`0..floor_count`).
    pub floor_idx: usize,
}

/// Immutable spatial and vertical metadata for one registered multi-floor building.
#[derive(Clone, Debug)]
pub struct BuildingRecord {
    /// World-space origin `(x, y, z)` of the building shell node.
    pub origin_m: [f32; 3],
    /// Horizontal bounding radius in meters used for edge-distance hysteresis.
    pub footprint_radius_m: f32,
    /// Local Y offset of Floor `0` relative to `origin_m[1]`.
    pub base_floor_y_m: f32,
    /// Local Y offsets of every realized floor (`len == floor_count`), sorted ascending.
    pub floor_heights_m: Vec<f32>,
    /// Whether this building is allowed to turn on dynamic interior lights.
    pub allow_interior_lights: bool,
}

impl BuildingRecord {
    /// Number of realized streamable floors in this building.
    pub fn floor_count(&self) -> usize {
        self.floor_heights_m.len()
    }

    /// World-space floor Y elevation for floor index `floor_idx`.
    pub fn floor_world_y_m(&self, floor_idx: usize) -> f32 {
        let local_y = self
            .floor_heights_m
            .get(floor_idx)
            .copied()
            .unwrap_or(self.base_floor_y_m);
        self.origin_m[1] + local_y
    }

    /// Horizontal distance from `focus_xz` to the building's outer footprint edge (clamped `>= 0`).
    pub fn edge_distance_m(&self, focus_x: f32, focus_z: f32) -> f32 {
        let dx = focus_x - self.origin_m[0];
        let dz = focus_z - self.origin_m[2];
        let center_dist = dx.hypot(dz);
        (center_dist - self.footprint_radius_m).max(0.0)
    }

    /// Clamped floor index (`0..floor_count`) corresponding to world-space `focus_y_m`.
    pub fn player_floor_index(&self, focus_y_m: f32) -> usize {
        let count = self.floor_heights_m.len();
        if count <= 1 {
            return 0;
        }
        let rel_y = focus_y_m - self.origin_m[1];
        let mut best = 0usize;
        for (idx, &floor_y) in self.floor_heights_m.iter().enumerate() {
            if floor_y <= rel_y {
                best = idx;
            } else {
                break;
            }
        }
        best
    }

    /// Returns the inclusive vertical floor range `[min_floor..=max_floor]` plus whether Floor `0`
    /// must also be kept ready due to ground-level proximity.
    pub fn desired_floor_window(&self, focus_y_m: f32) -> (usize, usize, bool) {
        let count = self.floor_heights_m.len();
        if count == 0 {
            return (0, 0, false);
        }
        let max_valid = count - 1;
        let player_floor = self.player_floor_index(focus_y_m);
        let lo = player_floor.saturating_sub(WINDOW_BELOW_FLOORS);
        let hi = player_floor
            .saturating_add(WINDOW_ABOVE_FLOORS)
            .min(max_valid);
        let base_world_y = self.origin_m[1] + self.base_floor_y_m;
        let force_ground_floor =
            (focus_y_m - base_world_y).abs() <= GROUND_LOBBY_READY_HEIGHT_M;
        (lo, hi, force_ground_floor)
    }
}

/// Snapshot telemetry produced by [`BuildingStreamingPolicy`] and enriched by the Godot bridge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildingStreamStats {
    pub registered_buildings: usize,
    pub loaded_buildings: usize,
    pub loaded_floors: usize,
    pub cached_floor_scenes: usize,
    pub total_realized_floors: usize,
    pub active_interior_lights: usize,
}

/// Load/unload delta computed by one call to [`BuildingStreamingPolicy::plan_tick`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StreamPlan {
    /// Floors that should be unmounted and queued for freeing on this tick.
    pub to_unload: Vec<FloorKey>,
    /// Floors that should be loaded and mounted on this tick (ordered highest priority first).
    pub to_load: Vec<FloorKey>,
}

#[derive(Clone, Copy, Debug)]
struct LoadedFloorMeta {
    last_touched_tick: u64,
    edge_dist_m: f32,
    is_wanted: bool,
}

#[derive(Clone, Copy, Debug)]
struct LoadCandidate {
    key: FloorKey,
    edge_dist_m: f32,
    floor_delta: usize,
    is_priority: bool,
}

#[derive(Clone, Copy, Debug)]
struct EvictCandidate {
    key: FloorKey,
    edge_dist_m: f32,
    last_touched_tick: u64,
}

/// Pure-Rust spatial hash scheduler enforcing hysteresis, vertical floor windows, per-tick
/// load/unload budgets, and the global active-floor cap.
pub struct BuildingStreamingPolicy {
    buildings: Vec<BuildingRecord>,
    total_realized_floors: usize,
    spatial_grid: HashMap<(i32, i32), Vec<usize>>,
    loaded_floors: HashMap<FloorKey, LoadedFloorMeta>,
    loaded_floor_counts: Vec<usize>,
    active_building_indices: HashSet<usize>,
    desired_scratch: HashSet<FloorKey>,
    candidate_buildings_scratch: Vec<usize>,
    seen_stamp: Vec<u64>,
    tick_counter: u64,
    load_candidates_scratch: Vec<LoadCandidate>,
    unload_candidates_scratch: Vec<EvictCandidate>,
    last_plan_loaded_building_count: usize,
    elevator_priority_floor: Option<FloorKey>,
}

impl Default for BuildingStreamingPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl BuildingStreamingPolicy {
    /// Creates an empty scheduler.
    pub fn new() -> Self {
        Self {
            buildings: Vec::new(),
            total_realized_floors: 0,
            spatial_grid: HashMap::new(),
            loaded_floors: HashMap::new(),
            loaded_floor_counts: Vec::new(),
            active_building_indices: HashSet::new(),
            desired_scratch: HashSet::new(),
            candidate_buildings_scratch: Vec::new(),
            seen_stamp: Vec::new(),
            tick_counter: 0,
            load_candidates_scratch: Vec::new(),
            unload_candidates_scratch: Vec::new(),
            last_plan_loaded_building_count: 0,
            elevator_priority_floor: None,
        }
    }

    /// Registers a building in the spatial hash and returns its stable `building_idx`.
    ///
    /// Returns `None` if `record` has zero floors or non-finite coordinates/radius.
    pub fn register_building(&mut self, record: BuildingRecord) -> Option<usize> {
        if record.floor_heights_m.is_empty()
            || !record.origin_m[0].is_finite()
            || !record.origin_m[1].is_finite()
            || !record.origin_m[2].is_finite()
            || !record.footprint_radius_m.is_finite()
            || record.footprint_radius_m < 0.0
            || !record.base_floor_y_m.is_finite()
        {
            return None;
        }
        let idx = self.buildings.len();
        let x = record.origin_m[0];
        let z = record.origin_m[2];
        let r = record.footprint_radius_m;

        let min_cx = cell_coord(x - r);
        let max_cx = cell_coord(x + r);
        let min_cz = cell_coord(z - r);
        let max_cz = cell_coord(z + r);
        for cz in min_cz..=max_cz {
            for cx in min_cx..=max_cx {
                self.spatial_grid.entry((cx, cz)).or_default().push(idx);
            }
        }

        self.total_realized_floors = self
            .total_realized_floors
            .saturating_add(record.floor_heights_m.len());
        self.buildings.push(record);
        self.loaded_floor_counts.push(0);
        self.seen_stamp.push(0);
        Some(idx)
    }

    /// Immutable reference to a registered building record.
    pub fn building(&self, idx: usize) -> Option<&BuildingRecord> {
        self.buildings.get(idx)
    }

    /// Returns `true` when world-space `pos_m` lies inside any registered building footprint
    /// and vertical floor span (O(1) spatial-hash cell lookup).
    pub fn is_pos_in_building(&self, pos_m: [f32; 3]) -> bool {
        if !pos_m[0].is_finite() || !pos_m[1].is_finite() || !pos_m[2].is_finite() {
            return false;
        }
        let cx = cell_coord(pos_m[0]);
        let cz = cell_coord(pos_m[2]);
        let Some(bucket) = self.spatial_grid.get(&(cx, cz)) else {
            return false;
        };
        for &idx in bucket {
            let b = &self.buildings[idx];
            let dx = pos_m[0] - b.origin_m[0];
            let dz = pos_m[2] - b.origin_m[2];
            if dx * dx + dz * dz > b.footprint_radius_m * b.footprint_radius_m {
                continue;
            }
            let min_y = b.origin_m[1] + b.base_floor_y_m - 0.5;
            let top_floor_local = b
                .floor_heights_m
                .last()
                .copied()
                .unwrap_or(b.base_floor_y_m);
            let max_y = b.origin_m[1] + top_floor_local + 8.0;
            if pos_m[1] >= min_y && pos_m[1] <= max_y {
                return true;
            }
        }
        false
    }

    /// Total number of registered buildings.
    pub fn registered_buildings(&self) -> usize {
        self.buildings.len()
    }

    /// Total realized streamable floors across all registered buildings.
    pub fn total_realized_floors(&self) -> usize {
        self.total_realized_floors
    }

    /// Number of buildings that currently have at least one mounted floor.
    pub fn loaded_buildings(&self) -> usize {
        self.last_plan_loaded_building_count
    }

    /// Number of currently mounted floors tracked by the scheduler.
    pub fn loaded_floors(&self) -> usize {
        self.loaded_floors.len()
    }

    /// Returns `true` if the specified floor is currently marked loaded.
    pub fn is_floor_loaded(&self, key: FloorKey) -> bool {
        self.loaded_floors.contains_key(&key)
    }

    /// Pins an active elevator destination floor so it is loaded first and never evicted while
    /// en route or arriving. Pass `None` to release the pin cleanly.
    pub fn set_elevator_priority_floor(&mut self, key: Option<FloorKey>) {
        self.elevator_priority_floor = key;
    }

    /// Returns the currently pinned elevator destination floor, if any.
    pub fn elevator_priority_floor(&self) -> Option<FloorKey> {
        self.elevator_priority_floor
    }

    /// Marks `key` as loaded outside a regular `plan_tick` (e.g., synchronous elevator arrival
    /// mount). If `loaded_floors` is already at [`MAX_ACTIVE_FLOORS`], evicts and returns the
    /// worst non-priority loaded floor so the global cap always holds.
    pub fn mark_floor_loaded(&mut self, key: FloorKey) -> Option<FloorKey> {
        let building = self.buildings.get(key.building_idx)?;
        if key.floor_idx >= building.floor_count() {
            return None;
        }
        if let Some(meta) = self.loaded_floors.get_mut(&key) {
            meta.last_touched_tick = self.tick_counter;
            meta.is_wanted = true;
            return None;
        }

        let mut evicted = None;
        if self.loaded_floors.len() >= MAX_ACTIVE_FLOORS {
            let protected = self.valid_priority_key();
            if let Some(worst) = self.find_worst_wanted_or_unwanted_floor(protected) {
                self.remove_loaded_floor(worst.key);
                evicted = Some(worst.key);
            }
        }
        self.insert_loaded_floor(key, 0.0, self.tick_counter);
        self.last_plan_loaded_building_count = self.active_building_indices.len();
        evicted
    }

    /// Iterates over all currently loaded floor keys (zero allocations).
    pub fn loaded_floor_keys(&self) -> impl Iterator<Item = FloorKey> + '_ {
        self.loaded_floors.keys().copied()
    }

    /// Iterates over all desired floor keys computed during the latest `plan_tick`
    /// (zero allocations; used to enqueue background `ResourceLoader` preloads ahead of mount).
    pub fn desired_floor_keys(&self) -> impl Iterator<Item = FloorKey> + '_ {
        self.desired_scratch.iter().copied()
    }

    /// Returns `true` when at least one desired floor from the latest tick is not yet loaded.
    #[inline]
    pub fn has_pending_desired_floors(&self) -> bool {
        self.desired_scratch
            .iter()
            .any(|key| !self.loaded_floors.contains_key(key))
    }

    /// Reverts a floor that failed to load in the engine bridge so policy state matches reality.
    pub fn mark_load_failed(&mut self, key: FloorKey) {
        if self.loaded_floors.remove(&key).is_some() {
            if let Some(count) = self.loaded_floor_counts.get_mut(key.building_idx) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    self.active_building_indices.remove(&key.building_idx);
                    self.last_plan_loaded_building_count = self.active_building_indices.len();
                }
            }
        }
    }

    /// Clears all loaded-floor tracking (e.g. during shutdown) while retaining registrations.
    pub fn clear_loaded(&mut self) {
        self.loaded_floors.clear();
        self.loaded_floor_counts.fill(0);
        self.active_building_indices.clear();
        self.last_plan_loaded_building_count = 0;
    }

    /// Runs one deterministic scheduling tick for world-space `focus_pos_m`.
    ///
    /// When `sync_all` is `true`, per-tick load and unload throttles are bypassed so teleports
    /// and initial boot converge in a single tick while still enforcing `MAX_ACTIVE_FLOORS`.
    pub fn plan_tick(&mut self, focus_pos_m: [f32; 3], sync_all: bool) -> StreamPlan {
        self.plan_tick_filtered(focus_pos_m, sync_all, |_| true)
    }

    /// Runs one deterministic scheduling tick while checking `is_ready_to_mount` for async floor
    /// loads so a still-pending background threaded load never head-of-line blocks a ready floor.
    pub fn plan_tick_filtered<F>(
        &mut self,
        focus_pos_m: [f32; 3],
        sync_all: bool,
        mut is_ready_to_mount: F,
    ) -> StreamPlan
    where
        F: FnMut(FloorKey) -> bool,
    {
        if !focus_pos_m[0].is_finite()
            || !focus_pos_m[1].is_finite()
            || !focus_pos_m[2].is_finite()
        {
            return StreamPlan::default();
        }
        self.tick_counter = self.tick_counter.saturating_add(1);
        let tick = self.tick_counter;

        self.collect_candidate_buildings(focus_pos_m[0], focus_pos_m[2]);
        self.compute_desired_floors(focus_pos_m);

        self.unload_candidates_scratch.clear();

        // Update metadata on all currently loaded floors and classify unwanted vs wanted.
        for (&key, meta) in &mut self.loaded_floors {
            let edge_dist_m = self.buildings[key.building_idx]
                .edge_distance_m(focus_pos_m[0], focus_pos_m[2]);
            meta.edge_dist_m = edge_dist_m;
            if self.desired_scratch.contains(&key) {
                meta.is_wanted = true;
                meta.last_touched_tick = tick;
            } else {
                meta.is_wanted = false;
                self.unload_candidates_scratch.push(EvictCandidate {
                    key,
                    edge_dist_m,
                    last_touched_tick: meta.last_touched_tick,
                });
            }
        }

        // Unload farthest and oldest unwanted floors first.
        self.unload_candidates_scratch.sort_unstable_by(|a, b| {
            b.edge_dist_m
                .total_cmp(&a.edge_dist_m)
                .then_with(|| a.last_touched_tick.cmp(&b.last_touched_tick))
                .then_with(|| a.key.building_idx.cmp(&b.key.building_idx))
                .then_with(|| a.key.floor_idx.cmp(&b.key.floor_idx))
        });

        let unload_budget = if sync_all {
            usize::MAX
        } else {
            MAX_UNLOADS_PER_TICK
        };
        let load_budget = if sync_all {
            usize::MAX
        } else {
            MAX_LOADS_PER_TICK
        };

        let mut plan = StreamPlan::default();
        let mut unload_candidates = std::mem::take(&mut self.unload_candidates_scratch);
        let scheduled_unloads = unload_candidates.len().min(unload_budget);
        for candidate in unload_candidates.drain(..scheduled_unloads) {
            self.remove_loaded_floor(candidate.key);
            plan.to_unload.push(candidate.key);
        }

        // Collect desired floors that are not yet loaded, prioritizing any active elevator target
        // first, then nearest building edge and vertical proximity to the player's current floor.
        let priority_key = self.valid_priority_key();
        let mut load_candidates = std::mem::take(&mut self.load_candidates_scratch);
        load_candidates.clear();
        for &key in &self.desired_scratch {
            if self.loaded_floors.contains_key(&key) {
                continue;
            }
            let b = &self.buildings[key.building_idx];
            let edge_dist_m = b.edge_distance_m(focus_pos_m[0], focus_pos_m[2]);
            let player_floor = b.player_floor_index(focus_pos_m[1]);
            let floor_delta = key.floor_idx.abs_diff(player_floor);
            load_candidates.push(LoadCandidate {
                key,
                edge_dist_m,
                floor_delta,
                is_priority: priority_key == Some(key),
            });
        }
        load_candidates.sort_unstable_by(|a, b| {
            b.is_priority
                .cmp(&a.is_priority)
                .then_with(|| a.edge_dist_m.total_cmp(&b.edge_dist_m))
                .then_with(|| a.floor_delta.cmp(&b.floor_delta))
                .then_with(|| a.key.floor_idx.cmp(&b.key.floor_idx))
                .then_with(|| a.key.building_idx.cmp(&b.key.building_idx))
        });

        // Build eviction pool of wanted floors in case dense skyline clusters exceed MAX_ACTIVE_FLOORS.
        let mut loaded_count = self.loaded_floors.len();
        let mut loads_done = 0usize;
        for &candidate in &load_candidates {
            if loads_done >= load_budget {
                break;
            }
            if !sync_all && !is_ready_to_mount(candidate.key) {
                continue;
            }
            if loaded_count >= MAX_ACTIVE_FLOORS {
                // First evict any remaining unwanted floor deferred by the normal unload budget.
                if let Some(evict) = unload_candidates.first().copied() {
                    unload_candidates.remove(0);
                    self.remove_loaded_floor(evict.key);
                    plan.to_unload.push(evict.key);
                    loaded_count -= 1;
                } else {
                    // Evict farthest / oldest non-pinned wanted floor when the candidate is
                    // pinned or strictly closer (or strictly closer vertically on a distance tie).
                    let worst_wanted = self.find_worst_wanted_floor(priority_key);
                    let Some(worst) = worst_wanted else {
                        break;
                    };
                    let worst_b = &self.buildings[worst.key.building_idx];
                    let worst_delta = worst
                        .key
                        .floor_idx
                        .abs_diff(worst_b.player_floor_index(focus_pos_m[1]));
                    let candidate_wins = candidate.is_priority
                        || candidate.edge_dist_m + 0.01 < worst.edge_dist_m
                        || ((candidate.edge_dist_m - worst.edge_dist_m).abs() <= 0.01
                            && candidate.floor_delta < worst_delta);
                    if !candidate_wins {
                        break;
                    }
                    self.remove_loaded_floor(worst.key);
                    plan.to_unload.push(worst.key);
                    loaded_count -= 1;
                }
            }

            self.insert_loaded_floor(candidate.key, candidate.edge_dist_m, tick);
            plan.to_load.push(candidate.key);
            loaded_count += 1;
            loads_done += 1;
        }
        unload_candidates.clear();
        load_candidates.clear();
        self.unload_candidates_scratch = unload_candidates;
        self.load_candidates_scratch = load_candidates;

        // Enforce strict global cap even if loaded count somehow exceeded it before this tick.
        while self.loaded_floors.len() > MAX_ACTIVE_FLOORS {
            let Some(worst) = self.find_worst_wanted_or_unwanted_floor(priority_key) else {
                break;
            };
            self.remove_loaded_floor(worst.key);
            plan.to_unload.push(worst.key);
        }

        self.last_plan_loaded_building_count = self.active_building_indices.len();
        plan
    }

    /// Queries candidate building indices near `(focus_x, focus_z)` via the spatial hash plus
    /// every currently active building (so teleports always unload distant buildings).
    fn collect_candidate_buildings(&mut self, focus_x: f32, focus_z: f32) {
        let stamp = self.tick_counter;
        self.candidate_buildings_scratch.clear();

        let min_cx = cell_coord(focus_x - UNLOAD_RADIUS_M);
        let max_cx = cell_coord(focus_x + UNLOAD_RADIUS_M);
        let min_cz = cell_coord(focus_z - UNLOAD_RADIUS_M);
        let max_cz = cell_coord(focus_z + UNLOAD_RADIUS_M);

        for cz in min_cz..=max_cz {
            for cx in min_cx..=max_cx {
                let Some(bucket) = self.spatial_grid.get(&(cx, cz)) else {
                    continue;
                };
                for &idx in bucket {
                    if self.seen_stamp[idx] != stamp {
                        self.seen_stamp[idx] = stamp;
                        self.candidate_buildings_scratch.push(idx);
                    }
                }
            }
        }

        for &idx in &self.active_building_indices {
            if self.seen_stamp[idx] != stamp {
                self.seen_stamp[idx] = stamp;
                self.candidate_buildings_scratch.push(idx);
            }
        }
    }

    fn compute_desired_floors(&mut self, focus_pos_m: [f32; 3]) {
        self.desired_scratch.clear();
        for &idx in &self.candidate_buildings_scratch {
            let b = &self.buildings[idx];
            let edge_dist_m = b.edge_distance_m(focus_pos_m[0], focus_pos_m[2]);
            let is_active = self.loaded_floor_counts[idx] > 0;
            let keep_active = if is_active {
                edge_dist_m <= UNLOAD_RADIUS_M
            } else {
                edge_dist_m <= LOAD_RADIUS_M
            };
            if !keep_active {
                continue;
            }
            let (lo, hi, force_ground) = b.desired_floor_window(focus_pos_m[1]);
            for floor_idx in lo..=hi {
                self.desired_scratch.insert(FloorKey {
                    building_idx: idx,
                    floor_idx,
                });
            }
            if force_ground {
                self.desired_scratch.insert(FloorKey {
                    building_idx: idx,
                    floor_idx: 0,
                });
            }
        }
        if let Some(pkey) = self.valid_priority_key() {
            self.desired_scratch.insert(pkey);
        }
    }

    fn valid_priority_key(&self) -> Option<FloorKey> {
        let pkey = self.elevator_priority_floor?;
        let building = self.buildings.get(pkey.building_idx)?;
        (pkey.floor_idx < building.floor_count()).then_some(pkey)
    }

    fn insert_loaded_floor(&mut self, key: FloorKey, edge_dist_m: f32, tick: u64) {
        if self
            .loaded_floors
            .insert(
                key,
                LoadedFloorMeta {
                    last_touched_tick: tick,
                    edge_dist_m,
                    is_wanted: true,
                },
            )
            .is_none()
        {
            self.loaded_floor_counts[key.building_idx] += 1;
            self.active_building_indices.insert(key.building_idx);
        }
    }

    fn remove_loaded_floor(&mut self, key: FloorKey) {
        if self.loaded_floors.remove(&key).is_some() {
            let count = &mut self.loaded_floor_counts[key.building_idx];
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.active_building_indices.remove(&key.building_idx);
            }
        }
    }

    fn find_worst_wanted_floor(&self, protected: Option<FloorKey>) -> Option<EvictCandidate> {
        let mut worst: Option<EvictCandidate> = None;
        for (&key, meta) in &self.loaded_floors {
            if !meta.is_wanted || protected == Some(key) {
                continue;
            }
            let cand = EvictCandidate {
                key,
                edge_dist_m: meta.edge_dist_m,
                last_touched_tick: meta.last_touched_tick,
            };
            if is_worse_candidate(cand, worst) {
                worst = Some(cand);
            }
        }
        worst
    }

    fn find_worst_wanted_or_unwanted_floor(
        &self,
        protected: Option<FloorKey>,
    ) -> Option<EvictCandidate> {
        let mut worst_unwanted: Option<EvictCandidate> = None;
        let mut worst_wanted: Option<EvictCandidate> = None;
        for (&key, meta) in &self.loaded_floors {
            if protected == Some(key) {
                continue;
            }
            let cand = EvictCandidate {
                key,
                edge_dist_m: meta.edge_dist_m,
                last_touched_tick: meta.last_touched_tick,
            };
            if meta.is_wanted {
                if is_worse_candidate(cand, worst_wanted) {
                    worst_wanted = Some(cand);
                }
            } else if is_worse_candidate(cand, worst_unwanted) {
                worst_unwanted = Some(cand);
            }
        }
        worst_unwanted.or(worst_wanted)
    }
}

/// Returns `true` when `cand` should be evicted before `current` (farthest first, then LRU).
fn is_worse_candidate(cand: EvictCandidate, current: Option<EvictCandidate>) -> bool {
    let Some(cur) = current else {
        return true;
    };
    cand.edge_dist_m
        .total_cmp(&cur.edge_dist_m)
        .then_with(|| cur.last_touched_tick.cmp(&cand.last_touched_tick))
        .then_with(|| cur.key.building_idx.cmp(&cand.key.building_idx))
        .then_with(|| cur.key.floor_idx.cmp(&cand.key.floor_idx))
        .is_gt()
}

/// Converts a world-space X or Z coordinate in meters to a floor-rounded spatial hash cell index.
#[inline]
pub fn cell_coord(world_m: f32) -> i32 {
    (world_m / SPATIAL_CELL_SIZE_M).floor() as i32
}

/// Selects up to `max_lights` closest loaded lights from `(dist_sq, light_idx)` candidates.
///
/// Mutates `candidates` in place (zero heap allocations).
pub fn select_nearest_light_indices(
    candidates: &mut [(f32, usize)],
    max_lights: usize,
    out_enabled: &mut [bool],
) {
    out_enabled.fill(false);
    candidates.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    for &(_, idx) in candidates.iter().take(max_lights) {
        if let Some(slot) = out_enabled.get_mut(idx) {
            *slot = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_building(x: f32, y: f32, z: f32, radius_m: f32, floors: usize) -> BuildingRecord {
        let floor_heights_m = (0..floors).map(|f| f as f32 * 4.0).collect();
        BuildingRecord {
            origin_m: [x, y, z],
            footprint_radius_m: radius_m,
            base_floor_y_m: 0.0,
            floor_heights_m,
            allow_interior_lights: true,
        }
    }

    fn drain_sync(policy: &mut BuildingStreamingPolicy, pos: [f32; 3]) -> StreamPlan {
        policy.plan_tick(pos, true)
    }

    #[test]
    fn hysteresis_prevents_thrashing_between_load_and_unload_radii() {
        let mut policy = BuildingStreamingPolicy::new();
        let b = policy
            .register_building(make_building(0.0, 0.0, 0.0, 10.0, 4))
            .expect("valid building");

        // Outside LOAD_RADIUS_M (edge distance = 60.0 > 58.0) -> stays unloaded.
        let p0 = policy.plan_tick([70.0, 0.0, 0.0], true);
        assert!(p0.to_load.is_empty());
        assert_eq!(policy.loaded_floors(), 0);

        // Exactly at LOAD_RADIUS_M (edge distance = 58.0) -> activates vertical window [0, 1, 2].
        let p1 = policy.plan_tick([68.0, 0.0, 0.0], true);
        assert_eq!(p1.to_load.len(), 3);
        assert!(policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 0 }));
        assert!(policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 1 }));
        assert!(policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 2 }));

        // Retreat into hysteresis band (edge distance = 70.0, between 58 and 78) -> stays loaded.
        let p2 = policy.plan_tick([80.0, 0.0, 0.0], true);
        assert!(p2.to_unload.is_empty());
        assert_eq!(policy.loaded_floors(), 3);

        // Exactly at UNLOAD_RADIUS_M (edge distance = 78.0) -> still stays loaded.
        let p3 = policy.plan_tick([88.0, 0.0, 0.0], true);
        assert!(p3.to_unload.is_empty());
        assert_eq!(policy.loaded_floors(), 3);

        // Past UNLOAD_RADIUS_M (edge distance = 78.5 > 78.0) -> unloads completely.
        let p4 = policy.plan_tick([88.5, 0.0, 0.0], true);
        assert_eq!(p4.to_unload.len(), 3);
        assert_eq!(policy.loaded_floors(), 0);
        assert_eq!(policy.loaded_buildings(), 0);
    }

    #[test]
    fn vertical_sliding_window_and_ground_lobby_readiness() {
        let mut policy = BuildingStreamingPolicy::new();
        let b = policy
            .register_building(make_building(0.0, 10.0, 0.0, 12.0, 10))
            .expect("valid skyscraper");

        // Ground level (y = 10.0): floor 0 -> window [0..=2].
        drain_sync(&mut policy, [0.0, 10.0, 0.0]);
        for f in 0..=2 {
            assert!(policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: f }));
        }
        assert!(!policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 3 }));

        // Climb to floor 2 (y = 18.0, within 10 m of base y = 10.0): window [1..=4] PLUS floor 0.
        drain_sync(&mut policy, [0.0, 18.0, 0.0]);
        for f in [0, 1, 2, 3, 4] {
            assert!(
                policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: f }),
                "expected floor {f} loaded near ground lobby"
            );
        }
        assert!(!policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 5 }));

        // Climb to floor 5 (y = 30.0, > 10 m above base y = 10.0): window [4..=7], floor 0 unloads.
        drain_sync(&mut policy, [0.0, 30.0, 0.0]);
        assert!(!policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 0 }));
        assert!(!policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 3 }));
        for f in 4..=7 {
            assert!(policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: f }));
        }
        assert!(!policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 8 }));

        // Top floor (y = 46.0 -> floor 9): window clamps cleanly to [8..=9].
        drain_sync(&mut policy, [0.0, 46.0, 0.0]);
        assert_eq!(policy.loaded_floors(), 2);
        assert!(policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 8 }));
        assert!(policy.is_floor_loaded(FloorKey { building_idx: b, floor_idx: 9 }));
    }

    #[test]
    fn rate_budgets_throttle_normal_ticks_while_sync_all_converges() {
        let mut policy = BuildingStreamingPolicy::new();
        for i in 0..4 {
            policy
                .register_building(make_building(i as f32 * 20.0, 0.0, 0.0, 6.0, 3))
                .expect("valid building");
        }

        // Normal tick loads at most MAX_LOADS_PER_TICK.
        let p1 = policy.plan_tick([0.0, 0.0, 0.0], false);
        assert_eq!(p1.to_load.len(), MAX_LOADS_PER_TICK);
        assert_eq!(policy.loaded_floors(), MAX_LOADS_PER_TICK);

        // Next normal tick loads MAX_LOADS_PER_TICK more.
        let p2 = policy.plan_tick([0.0, 0.0, 0.0], false);
        assert_eq!(p2.to_load.len(), MAX_LOADS_PER_TICK);
        assert_eq!(policy.loaded_floors(), MAX_LOADS_PER_TICK * 2);

        // sync_all finishes all remaining floors immediately.
        let p3 = policy.plan_tick([0.0, 0.0, 0.0], true);
        assert_eq!(p3.to_load.len(), 12 - MAX_LOADS_PER_TICK * 2);
        assert_eq!(policy.loaded_floors(), 12);

        // Teleport far away on normal tick: unloads at most MAX_UNLOADS_PER_TICK (4) per tick.
        let u1 = policy.plan_tick([500.0, 0.0, 500.0], false);
        assert_eq!(u1.to_unload.len(), MAX_UNLOADS_PER_TICK);
        assert_eq!(policy.loaded_floors(), 8);

        let u2 = policy.plan_tick([500.0, 0.0, 500.0], false);
        assert_eq!(u2.to_unload.len(), MAX_UNLOADS_PER_TICK);
        assert_eq!(policy.loaded_floors(), 4);

        let u3 = policy.plan_tick([500.0, 0.0, 500.0], false);
        assert_eq!(u3.to_unload.len(), MAX_UNLOADS_PER_TICK);
        assert_eq!(policy.loaded_floors(), 0);
        assert_eq!(policy.loaded_buildings(), 0);
    }

    #[test]
    fn global_cap_evicts_farthest_floors_and_never_exceeds_limit() {
        let mut policy = BuildingStreamingPolicy::new();
        // 15 dense buildings × 3 desired floors each = 45 desired floors (> MAX_ACTIVE_FLOORS = 28).
        for i in 0..15 {
            policy
                .register_building(make_building(i as f32 * 3.0, 0.0, 0.0, 5.0, 4))
                .expect("valid dense building");
        }

        drain_sync(&mut policy, [0.0, 0.0, 0.0]);
        assert_eq!(policy.loaded_floors(), MAX_ACTIVE_FLOORS);

        // Move toward the far end (building 14 at x = 42.0): farthest early floors evict to stay <= 28.
        let move_plan = drain_sync(&mut policy, [42.0, 0.0, 0.0]);
        assert!(!move_plan.to_unload.is_empty());
        assert!(policy.loaded_floors() <= MAX_ACTIVE_FLOORS);
        assert!(policy.is_floor_loaded(FloorKey {
            building_idx: 14,
            floor_idx: 0,
        }));
        assert!(!policy.is_floor_loaded(FloorKey {
            building_idx: 0,
            floor_idx: 2,
        }));
    }

    #[test]
    fn spatial_hash_handles_negative_coords_and_large_footprints() {
        let mut policy = BuildingStreamingPolicy::new();
        let neg_b = policy
            .register_building(make_building(-256.0, 0.0, -192.0, 28.0, 2))
            .expect("valid negative coord building");
        let far_b = policy
            .register_building(make_building(1800.0, 0.0, 900.0, 10.0, 2))
            .expect("valid far building");

        // Approach negative building edge: dist = 80, radius = 28 -> edge = 52 <= 58.
        drain_sync(&mut policy, [-176.0, 0.0, -192.0]);
        assert!(policy.is_floor_loaded(FloorKey {
            building_idx: neg_b,
            floor_idx: 0,
        }));
        assert!(!policy.is_floor_loaded(FloorKey {
            building_idx: far_b,
            floor_idx: 0,
        }));

        // Invalid inputs rejected cleanly.
        assert!(policy.register_building(make_building(f32::NAN, 0.0, 0.0, 5.0, 2)).is_none());
        assert!(policy.register_building(make_building(0.0, 0.0, 0.0, -1.0, 2)).is_none());
        assert!(policy.register_building(make_building(0.0, 0.0, 0.0, 5.0, 0)).is_none());
        assert!(policy.plan_tick([f32::INFINITY, 0.0, 0.0], true).to_load.is_empty());
        assert_eq!(policy.loaded_floors(), 2);

        // Failed load rollback restores exact counts.
        policy.mark_load_failed(FloorKey {
            building_idx: neg_b,
            floor_idx: 0,
        });
        policy.mark_load_failed(FloorKey {
            building_idx: neg_b,
            floor_idx: 1,
        });
        assert_eq!(policy.loaded_floors(), 0);
        assert_eq!(policy.loaded_buildings(), 0);
    }

    #[test]
    fn nearest_light_selector_caps_strictly() {
        let mut candidates = [(14.0, 0), (2.5, 1), (9.0, 2), (1.0, 3), (5.0, 4)];
        let mut enabled = [false; 5];
        select_nearest_light_indices(&mut candidates, 3, &mut enabled);
        assert_eq!(enabled, [false, true, false, true, true]);
    }

    #[test]
    fn elevator_priority_floor_loads_first_resists_eviction_and_releases_cleanly() {
        let mut policy = BuildingStreamingPolicy::new();
        // Saturate MAX_ACTIVE_FLOORS with dense nearby buildings.
        for i in 0..14 {
            policy
                .register_building(make_building(i as f32 * 2.0, 0.0, 0.0, 5.0, 4))
                .expect("valid dense building");
        }
        let far_tower = policy
            .register_building(make_building(300.0, 0.0, 0.0, 8.0, 20))
            .expect("valid far tower");
        let pinned_key = FloorKey {
            building_idx: far_tower,
            floor_idx: 15,
        };

        drain_sync(&mut policy, [0.0, 0.0, 0.0]);
        assert_eq!(policy.loaded_floors(), MAX_ACTIVE_FLOORS);
        assert!(!policy.is_floor_loaded(pinned_key));

        // Pin far elevator destination: loads first even on a normal 1-load tick and stays <= cap.
        policy.set_elevator_priority_floor(Some(pinned_key));
        let p_pin = policy.plan_tick([0.0, 0.0, 0.0], false);
        assert_eq!(p_pin.to_load, vec![pinned_key]);
        assert!(policy.is_floor_loaded(pinned_key));
        assert_eq!(policy.loaded_floors(), MAX_ACTIVE_FLOORS);

        // Moving to another cluster keeps the pinned floor loaded until released.
        drain_sync(&mut policy, [-1450.0, 0.0, -450.0]);
        assert!(policy.is_floor_loaded(pinned_key));
        assert_eq!(policy.loaded_floors(), 1);

        // Releasing the pin allows Frontier teleport to unload cleanly to 0 floors.
        policy.set_elevator_priority_floor(None);
        drain_sync(&mut policy, [-1450.0, 0.0, -450.0]);
        assert!(!policy.is_floor_loaded(pinned_key));
        assert_eq!(policy.loaded_floors(), 0);
        assert_eq!(policy.loaded_buildings(), 0);

        // Out-of-bounds priority keys are ignored safely without panicking.
        policy.set_elevator_priority_floor(Some(FloorKey {
            building_idx: 999,
            floor_idx: 0,
        }));
        drain_sync(&mut policy, [-1450.0, 0.0, -450.0]);
        assert_eq!(policy.loaded_floors(), 0);
        policy.set_elevator_priority_floor(Some(FloorKey {
            building_idx: far_tower,
            floor_idx: 999,
        }));
        drain_sync(&mut policy, [-1450.0, 0.0, -450.0]);
        assert_eq!(policy.loaded_floors(), 0);
    }

    #[test]
    fn mark_floor_loaded_enforces_global_cap_and_protects_priority_floor() {
        let mut policy = BuildingStreamingPolicy::new();
        for i in 0..14 {
            policy
                .register_building(make_building(i as f32 * 2.0, 0.0, 0.0, 5.0, 4))
                .expect("valid dense building");
        }
        let far_tower = policy
            .register_building(make_building(300.0, 0.0, 0.0, 8.0, 20))
            .expect("valid far tower");
        let pinned = FloorKey {
            building_idx: far_tower,
            floor_idx: 12,
        };
        let extra = FloorKey {
            building_idx: far_tower,
            floor_idx: 13,
        };

        drain_sync(&mut policy, [0.0, 0.0, 0.0]);
        assert_eq!(policy.loaded_floors(), MAX_ACTIVE_FLOORS);

        policy.set_elevator_priority_floor(Some(pinned));
        let evicted_for_pinned = policy.mark_floor_loaded(pinned);
        assert!(evicted_for_pinned.is_some());
        assert!(policy.is_floor_loaded(pinned));
        assert_eq!(policy.loaded_floors(), MAX_ACTIVE_FLOORS);

        // Already-loaded key returns None with no eviction.
        assert_eq!(policy.mark_floor_loaded(pinned), None);

        // Loading another floor while pinned evicts a non-priority floor, never `pinned`.
        let evicted_for_extra = policy.mark_floor_loaded(extra);
        assert!(evicted_for_extra.is_some());
        assert_ne!(evicted_for_extra, Some(pinned));
        assert!(policy.is_floor_loaded(pinned));
        assert!(policy.is_floor_loaded(extra));
        assert_eq!(policy.loaded_floors(), MAX_ACTIVE_FLOORS);
        assert_eq!(policy.loaded_buildings(), policy.active_building_indices.len());
    }

    #[test]
    fn plan_tick_filtered_skips_pending_floor_without_blocking_ready_floor() {
        let mut policy = BuildingStreamingPolicy::new();
        let b0 = policy
            .register_building(make_building(0.0, 0.0, 0.0, 5.0, 4))
            .expect("valid building");
        let pending_key = FloorKey {
            building_idx: b0,
            floor_idx: 0,
        };
        let ready_key = FloorKey {
            building_idx: b0,
            floor_idx: 1,
        };

        // Floor 0 is highest priority (delta 0) but still pending on background loader thread;
        // floor 1 is ready and must mount immediately instead of head-of-line stalling.
        let plan = policy.plan_tick_filtered([0.0, 0.0, 0.0], false, |k| k != pending_key);
        assert_eq!(plan.to_load, vec![ready_key]);
        assert!(policy.is_floor_loaded(ready_key));
        assert!(!policy.is_floor_loaded(pending_key));
        assert!(policy.has_pending_desired_floors());
    }
}
