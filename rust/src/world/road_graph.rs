//! Pure-Rust road network graph, canonical road/bridge surface elevation sampler,
//! and deterministic O(N) autonomous road traffic simulation (Godot-free).
//!
//! Built directly from [`IslandMap`] road polylines (`highway`, paved `secondary_roads` filtered
//! via `IslandMap::secondary_road_kind`, bay bridges `bridges[0..3]`, standalone inland river
//! bridges `river_bridges`, Suburban cul-de-sac collectors/stems/bulbs, and Urban/Megalopolis
//! angled street grids). Uses spatial hashing during graph assembly and edge-bucketed occupancy
//! during fixed-tick simulation so both construction and stepping remain O(N) with zero hot-path
//! heap allocations.

use crate::physics::vehicles::RoadVehicleKind;
use crate::world::landmarks::LandmarkId;
use crate::world::map::networks::{
    BRIDGE_APPROACH_LEN_M, NORTH_HIGHWAY_TURNAROUND_RADIUS_M, bridge_touchdown_points,
};
use crate::world::map::{
    BridgeSpec, District, IslandMap, RiverBridgeSpec, RoadCorridorKind, SEA_LEVEL,
    corridor_profile, lerp, smoothstep,
};
use crate::world::road_mesh::sample_road_ground_y;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::{HashMap, VecDeque};
use std::f32::consts::{PI, TAU};

/// Deterministic RNG seed for traffic spawning and junction turns.
pub const ROAD_TRAFFIC_SEED: u64 = 0x524F_4144_5452_4146;
/// Default number of autonomous vehicles circulating across the island.
pub const DEFAULT_TRAFFIC_VEHICLE_COUNT: usize = 112;

/// Surface lift above ground matching canonical `Highway` offset in `map::road_spec`.
const ROAD_SURFACE_OFFSET_M: f32 = corridor_profile(RoadCorridorKind::Highway).surface_offset_m;
/// Surface lift above ground matching canonical `SecondaryPaved` offset in `map::road_spec`.
const SECONDARY_SURFACE_OFFSET_M: f32 =
    corridor_profile(RoadCorridorKind::SecondaryPaved).surface_offset_m;
/// Top deck offset above `IslandMap::bridge_deck_y` matching `baker::BRIDGE_DECK_HALF_THICK_M`.
const BRIDGE_DECK_TOP_OFFSET_M: f32 = 0.45;
/// Top asphalt offset above `IslandMap::river_bridge_deck_y` matching `river_bridge_mesh.rs`.
const RIVER_BRIDGE_DECK_TOP_OFFSET_M: f32 = 0.0;
/// Lateral half-width margin when checking if a point sits on a bay bridge deck or approach ramp.
const BRIDGE_LATERAL_PAD_M: f32 = 3.0;
/// Minimum elevation above sea level for bridge touchdown ground anchors (matches `baker.rs`).
const BRIDGE_TOUCHDOWN_MIN_Y_ABOVE_SEA_M: f32 = 0.5;

/// CoveredBridge deck half-length along its E-W span (`BridgeDeck` length 36 m in `rural.rs`).
const COVERED_BRIDGE_DECK_HALF_LEN_M: f32 = 18.0;
/// CoveredBridge ramp outer end along its E-W span (`ApproachRamp` reaches ±36 m in `rural.rs`).
const COVERED_BRIDGE_RAMP_OUTER_M: f32 = 36.0;
/// CoveredBridge lateral half-width clearance.
const COVERED_BRIDGE_HALF_W_M: f32 = 6.5;
/// CoveredBridge deck top offset above landmark origin (`y = 1.8 + 0.7 * 0.5`).
const COVERED_BRIDGE_DECK_TOP_LOCAL_M: f32 = 2.15;
/// CoveredBridge ramp foot top offset above landmark origin matching `builders/rural.rs`.
const COVERED_BRIDGE_RAMP_FOOT_LOCAL_M: f32 = 0.10;
/// Minimum clearance of CoveredBridge deck above river water.
const COVERED_BRIDGE_WATER_CLEARANCE_M: f32 = 0.85;

/// Maximum segment length when resampling raw polylines before graph building.
const GRAPH_RESAMPLE_MAX_SEG_M: f32 = 16.0;
/// Spatial hash cell size for O(N) intersection and node snapping.
const GRAPH_GRID_CELL_M: f32 = 20.0;
/// Merge tolerance for snapping nearby road endpoints into shared nodes.
const NODE_MERGE_TOL_M: f32 = 16.0;
/// Snap tolerance for attaching a road endpoint onto the interior of another road (T-junction).
const T_JUNCTION_TOL_M: f32 = 18.0;
/// Maximum dry-land connector span used to attach an isolated Suburban collector endpoint to a reachable road.
const COLLECTOR_RECONNECT_MAX_M: f32 = 48.0;
/// Clearance margin outside `map.ponds` ellipses when validating dry connector spans.
const POND_CLEAR_MARGIN_M: f32 = 2.0;
/// Crossing tolerance for splitting two intersecting road polylines.
const CROSSING_TOL_M: f32 = 3.5;
/// Minimum split spacing along a polyline so tiny degenerate micro-edges are avoided.
const MIN_SPLIT_SPACING_M: f32 = 6.0;
/// Minimum usable road edge arc length in meters.
const MIN_EDGE_LEN_M: f32 = 4.0;
/// Number of segments emitted around a turnaround bulb loop.
const BULB_LOOP_SEGS: usize = 12;
/// Bulb turnaround radius multiplier relative to `CulDeSacBulb::radius_m`.
const BULB_TURN_RADIUS_FRAC: f32 = 0.56;
/// Northern highway turnaround loop radius in meters.
const NORTH_TURNAROUND_LOOP_R_M: f32 = NORTH_HIGHWAY_TURNAROUND_RADIUS_M * 0.62;

/// Right-hand lane lateral offsets by road class (kept squarely inside canonical carriageways).
const HIGHWAY_LANE_OFFSET_M: f32 = 2.4;
const BRIDGE_LANE_OFFSET_M: f32 = 2.4;
const SECONDARY_LANE_OFFSET_M: f32 = 1.75;
const COLLECTOR_LANE_OFFSET_M: f32 = 1.75;
const STEM_LANE_OFFSET_M: f32 = 1.50;
const URBAN_GRID_LANE_OFFSET_M: f32 = 1.45;
const MEGA_GRID_LANE_OFFSET_M: f32 = 1.55;

/// Following, braking, steering, and obstacle-yielding tuning constants.
const BASE_FOLLOW_GAP_M: f32 = 6.5;
const TIME_HEADWAY_SECS: f32 = 0.55;
const HARD_STOP_GAP_M: f32 = 2.4;
const MAX_ACCEL_MPS2: f32 = 7.0;
const MAX_BRAKE_MPS2: f32 = 16.0;
const JUNCTION_SLOW_DIST_M: f32 = 14.0;
const TURN_MIN_SPEED_MPS: f32 = 5.0;
const UTURN_MIN_SPEED_MPS: f32 = 3.6;
const YAW_SMOOTH_RATE_HZ: f32 = 8.5;
const PITCH_SAMPLE_LOOKAHEAD_M: f32 = 2.0;
const MAX_PITCH_RAD: f32 = 0.32;
const OBSTACLE_LOOKAHEAD_M: f32 = 13.5;
const OBSTACLE_STOP_DIST_M: f32 = 4.5;
const OBSTACLE_LATERAL_PAD_M: f32 = 1.05;
const OBSTACLE_MAX_DY_M: f32 = 3.0;
const OFFROAD_REJOIN_MAX_DIST_M: f32 = 18.0;
const SPAWN_MIN_SPACING_M: f32 = 16.0;
/// Spacing in meters between pre-sampled surface elevations on standard road edges.
const ROAD_SURFACE_SAMPLE_STEP_M: f32 = 5.0;
/// Finer spacing in meters on arched bridges and covered-bridge corridors.
const BRIDGE_SURFACE_SAMPLE_STEP_M: f32 = 3.0;

// Generation-stamped coarse grid constants for O(1) obstacle lookup in `RoadTrafficSim::step`.
const OBS_GRID_CELL_M: f32 = 32.0;
const OBS_GRID_HALF_W_M: f32 = 2048.0;
const OBS_GRID_HALF_D_M: f32 = 1152.0;
const OBS_GRID_W: usize = 128;
const OBS_GRID_H: usize = 72;
const OBS_GRID_CELLS: usize = OBS_GRID_W * OBS_GRID_H;

#[inline]
fn obs_grid_coord_x(x: f32) -> usize {
    (((x + OBS_GRID_HALF_W_M) / OBS_GRID_CELL_M).floor() as isize)
        .clamp(0, (OBS_GRID_W - 1) as isize) as usize
}

#[inline]
fn obs_grid_coord_z(z: f32) -> usize {
    (((z + OBS_GRID_HALF_D_M) / OBS_GRID_CELL_M).floor() as isize)
        .clamp(0, (OBS_GRID_H - 1) as isize) as usize
}

/// Semantic road class driving lane offset, speed limit, and junction preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoadClass {
    Highway,
    Bridge,
    Secondary,
    Collector,
    CulDeSacStem,
    CulDeSacBulb,
    UrbanGrid,
    MegaGrid,
}

impl RoadClass {
    /// Right-hand lane lateral offset from road centerline in meters (`0.0` for one-way bulbs).
    pub const fn lane_offset_m(self) -> f32 {
        match self {
            Self::Highway => HIGHWAY_LANE_OFFSET_M,
            Self::Bridge => BRIDGE_LANE_OFFSET_M,
            Self::Secondary => SECONDARY_LANE_OFFSET_M,
            Self::Collector => COLLECTOR_LANE_OFFSET_M,
            Self::CulDeSacStem => STEM_LANE_OFFSET_M,
            Self::CulDeSacBulb => 0.0,
            Self::UrbanGrid => URBAN_GRID_LANE_OFFSET_M,
            Self::MegaGrid => MEGA_GRID_LANE_OFFSET_M,
        }
    }

    /// Nominal free-flow cruise speed in meters per second.
    pub const fn speed_limit_mps(self) -> f32 {
        match self {
            Self::Highway => 18.0,
            Self::Bridge => 16.5,
            Self::Secondary => 13.0,
            Self::Collector => 10.5,
            Self::CulDeSacStem => 7.5,
            Self::CulDeSacBulb => 6.2,
            Self::UrbanGrid => 11.2,
            Self::MegaGrid => 12.4,
        }
    }
}

/// Shared junction or dead-end vertex in the drivable road network.
#[derive(Debug, Clone)]
pub struct RoadNode {
    /// World XZ position in meters.
    pub pos: [f32; 2],
    /// Incident directed departures `(edge_idx, forward_from_start)`.
    pub outgoing: Vec<(usize, bool)>,
}

/// Drivable road polyline edge connecting `start_node` to `end_node`.
#[derive(Debug, Clone)]
pub struct RoadEdge {
    pub class: RoadClass,
    pub start_node: usize,
    pub end_node: usize,
    /// When `true`, vehicles may only traverse `start_node -> end_node` (e.g. turnaround bulb loops).
    pub one_way: bool,
    /// Resampled world XZ polyline points starting at `start_node` and ending at `end_node`.
    pub points: Vec<[f32; 2]>,
    /// Cumulative arc length at each point in meters (`cum_len[0] == 0.0`).
    pub cum_len: Vec<f32>,
    /// Total arc length of this edge in meters.
    pub length_m: f32,
    /// Representative island district at the midpoint of this edge.
    pub district: District,
    /// Optional bay bridge index (`0..3`) if this edge lies primarily on a bay bridge deck.
    pub bridge_idx: Option<usize>,
    /// Optional standalone river bridge index (`0..map.river_bridges.len()`) if this edge spans a river bridge.
    pub river_bridge_idx: Option<usize>,
    /// Pre-sampled road/bridge surface elevations (meters) spaced uniformly from `s = 0` to
    /// `length_m` along the edge centerline (eliminates 60 Hz analytic `IslandMap::height` calls).
    pub surface_y_samples: Vec<f32>,
}

impl RoadEdge {
    /// Sample centerline `(pos_xz, unit_tangent_xz)` at distance `s_m` from `start_node`.
    pub fn sample_at(&self, s_m: f32) -> ([f32; 2], [f32; 2]) {
        let n = self.points.len();
        if n < 2 || self.length_m <= 1e-4 {
            return (self.points.first().copied().unwrap_or([0.0, 0.0]), [0.0, 1.0]);
        }
        let s = s_m.clamp(0.0, self.length_m);
        let idx = match self
            .cum_len
            .binary_search_by(|v| v.partial_cmp(&s).unwrap_or(std::cmp::Ordering::Equal))
        {
            Ok(i) => i.min(n - 2),
            Err(i) => i.saturating_sub(1).min(n - 2),
        };
        let s0 = self.cum_len[idx];
        let s1 = self.cum_len[idx + 1];
        let seg_len = (s1 - s0).max(1e-4);
        let t = ((s - s0) / seg_len).clamp(0.0, 1.0);
        let a = self.points[idx];
        let b = self.points[idx + 1];
        let pos = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let dx = b[0] - a[0];
        let dz = b[1] - a[1];
        let len = dx.hypot(dz).max(1e-4);
        (pos, [dx / len, dz / len])
    }

    /// Outward departure unit tangent leaving `start_node` (`forward == true`) or `end_node` (`false`).
    pub fn departure_tangent(&self, forward: bool) -> [f32; 2] {
        if self.points.len() < 2 {
            return [0.0, 1.0];
        }
        let (a, b) = if forward {
            (self.points[0], self.points[1])
        } else {
            let n = self.points.len();
            (self.points[n - 1], self.points[n - 2])
        };
        let dx = b[0] - a[0];
        let dz = b[1] - a[1];
        let len = dx.hypot(dz).max(1e-4);
        [dx / len, dz / len]
    }

    /// Arrival unit tangent entering `end_node` (`forward == true`) or `start_node` (`false`).
    pub fn arrival_tangent(&self, forward: bool) -> [f32; 2] {
        let t = self.departure_tangent(!forward);
        [-t[0], -t[1]]
    }

    /// Sample right-hand lane world XZ position and travel tangent for direction `forward`.
    pub fn sample_lane_pose(&self, dist_along_dir_m: f32, forward: bool) -> ([f32; 2], [f32; 2]) {
        let s_m = if forward {
            dist_along_dir_m
        } else {
            self.length_m - dist_along_dir_m
        };
        let (center, base_tan) = self.sample_at(s_m);
        let tan = if forward {
            base_tan
        } else {
            [-base_tan[0], -base_tan[1]]
        };
        let lane_off = self.class.lane_offset_m();
        // Right-hand side of travel direction `tan` in right-handed +Y-up coordinates is `[-tan_z, tan_x]`.
        let rx = -tan[1];
        let rz = tan[0];
        ([center[0] + rx * lane_off, center[1] + rz * lane_off], tan)
    }

    /// Pre-sample canonical road/bridge surface elevations uniformly along this edge once.
    fn populate_surface_y_samples(&mut self, map: &IslandMap) {
        let mid = self.sample_at(self.length_m * 0.5).0;
        let cb = LandmarkId::CoveredBridge.spec();
        let near_covered = (mid[0] - cb.x).hypot(mid[1] - cb.z)
            <= self.length_m * 0.5 + COVERED_BRIDGE_RAMP_OUTER_M + 8.0;
        let step_m = if self.bridge_idx.is_some()
            || self.river_bridge_idx.is_some()
            || self.class == RoadClass::Bridge
            || near_covered
        {
            BRIDGE_SURFACE_SAMPLE_STEP_M
        } else {
            ROAD_SURFACE_SAMPLE_STEP_M
        };
        let segs = (self.length_m / step_m).ceil().max(1.0) as usize;
        let count = segs + 1;
        self.surface_y_samples.clear();
        self.surface_y_samples.reserve(count);
        for i in 0..count {
            let s_m = (i as f32 / segs as f32) * self.length_m;
            let (center_xz, _) = self.sample_at(s_m);
            self.surface_y_samples
                .push(road_surface_y(map, center_xz[0], center_xz[1]));
        }
    }

    /// O(1) interpolated road/bridge surface elevation (meters) at centerline arc length `s_center_m`.
    #[inline]
    pub fn sample_cached_surface_y(&self, s_center_m: f32) -> f32 {
        let n = self.surface_y_samples.len();
        if n == 0 {
            return 0.0;
        }
        if n == 1 || self.length_m <= 1e-4 {
            return self.surface_y_samples[0];
        }
        let u = (s_center_m / self.length_m).clamp(0.0, 1.0) * (n - 1) as f32;
        let i0 = (u.floor() as usize).min(n - 2);
        let frac = (u - i0 as f32).clamp(0.0, 1.0);
        lerp(
            self.surface_y_samples[i0],
            self.surface_y_samples[i0 + 1],
            frac,
        )
    }

    /// O(1) interpolated surface elevation (meters) and longitudinal pitch (radians, clamped to
    /// `±MAX_PITCH_RAD`) at distance `dist_along_dir_m` along travel direction `forward`.
    #[inline]
    pub fn sample_cached_y_and_pitch(&self, dist_along_dir_m: f32, forward: bool) -> (f32, f32) {
        let s_center = if forward {
            dist_along_dir_m
        } else {
            self.length_m - dist_along_dir_m
        };
        let y = self.sample_cached_surface_y(s_center);
        let s_a = (s_center - PITCH_SAMPLE_LOOKAHEAD_M).max(0.0);
        let s_b = (s_center + PITCH_SAMPLE_LOOKAHEAD_M).min(self.length_m);
        let ds = (s_b - s_a).max(0.25);
        let y_a = self.sample_cached_surface_y(s_a);
        let y_b = self.sample_cached_surface_y(s_b);
        let dy = if forward { y_b - y_a } else { y_a - y_b };
        let pitch_rad = -(dy.atan2(ds)).clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD);
        (y, pitch_rad)
    }
}

/// Canonical drivable road network built from [`IslandMap`].
#[derive(Debug, Clone)]
pub struct RoadGraph {
    pub nodes: Vec<RoadNode>,
    pub edges: Vec<RoadEdge>,
    /// Edge-midpoint spatial index `(cx, cz) -> Vec<edge_idx>` for O(1) nearest-edge queries.
    edge_grid: HashMap<(i32, i32), Vec<usize>>,
}

struct RawPolyline {
    class: RoadClass,
    one_way: bool,
    bridge_idx: Option<usize>,
    river_bridge_idx: Option<usize>,
    points: Vec<[f32; 2]>,
    cum_len: Vec<f32>,
}

/// Straight bridge deck corridor used to clip road polylines cleanly at abutments.
#[derive(Clone, Copy)]
struct BridgeSpan {
    start: [f32; 2],
    end: [f32; 2],
    half_clear_w_m: f32,
}

impl BridgeSpan {
    fn from_bay(spec: &BridgeSpec) -> Self {
        Self {
            start: spec.start,
            end: spec.end,
            half_clear_w_m: spec.half_width + BRIDGE_LATERAL_PAD_M + 8.0,
        }
    }

    fn from_river(spec: &RiverBridgeSpec) -> Self {
        Self {
            start: spec.start,
            end: spec.end,
            half_clear_w_m: spec.half_width + BRIDGE_LATERAL_PAD_M + 4.0,
        }
    }
}

impl RoadGraph {
    /// Build the canonical island road graph from [`IslandMap`] using O(N) spatial hashing.
    pub fn from_map(map: &IslandMap) -> Self {
        let mut raw_polys: Vec<RawPolyline> = Vec::with_capacity(112);

        let mut bridge_spans: Vec<BridgeSpan> =
            Vec::with_capacity(map.bridges.len() + map.river_bridges.len());
        for b in &map.bridges {
            bridge_spans.push(BridgeSpan::from_bay(b));
        }
        for rb in &map.river_bridges {
            bridge_spans.push(BridgeSpan::from_river(rb));
        }

        // 1. Main arterial highway split cleanly at every bay and river bridge abutment so each
        //    bridge owns a single explicit `RoadClass::Bridge` edge with zero duplicate span.
        let hw_resampled = resample_polyline(&map.highway, GRAPH_RESAMPLE_MAX_SEG_M);
        for run in split_polyline_outside_spans(&hw_resampled, &bridge_spans) {
            push_raw_poly(&mut raw_polys, &run, RoadClass::Highway, false, None, None);
        }

        // 1b. Northern highway turnaround bulb loop at `highway[0]`.
        if map.highway.len() >= 2 {
            let h0 = map.highway[0];
            let h1 = map.highway[1];
            let dx = h1[0] - h0[0];
            let dz = h1[1] - h0[1];
            let len = dx.hypot(dz).max(1e-4);
            let dir = [dx / len, dz / len];
            // Offset bulb center slightly beyond `h0` along `-dir` so loop attaches smoothly at `h0`.
            let loop_pts = build_turnaround_loop(h0, dir, NORTH_TURNAROUND_LOOP_R_M);
            push_raw_poly(
                &mut raw_polys,
                &loop_pts,
                RoadClass::CulDeSacBulb,
                true,
                None,
                None,
            );
        }

        // 2. Paved secondary roads only (canonically excluding `RoadCorridorKind::FrontierTrail`),
        //    split cleanly around bridge spans so standalone river/bay bridges own their decks.
        for (idx, road) in map.secondary_roads.iter().enumerate() {
            if map.secondary_road_kind(idx) == RoadCorridorKind::FrontierTrail {
                continue;
            }
            let resampled = resample_polyline(road, GRAPH_RESAMPLE_MAX_SEG_M);
            for run in split_polyline_outside_spans(&resampled, &bridge_spans) {
                push_raw_poly(&mut raw_polys, &run, RoadClass::Secondary, false, None, None);
            }
        }

        // 3. Explicit bridge deck edges for ALL 3 bay bridges (Northern, Central Suspension, Southern Coastal)
        //    and ALL standalone inland river bridges (`map.river_bridges`).
        for (bridge_idx, b) in map.bridges.iter().enumerate() {
            let span_pts = resample_straight(b.start, b.end, GRAPH_RESAMPLE_MAX_SEG_M);
            push_raw_poly(
                &mut raw_polys,
                &span_pts,
                RoadClass::Bridge,
                false,
                Some(bridge_idx),
                None,
            );
        }
        for (rb_idx, rb) in map.river_bridges.iter().enumerate() {
            let span_pts = resample_straight(rb.start, rb.end, GRAPH_RESAMPLE_MAX_SEG_M);
            push_raw_poly(
                &mut raw_polys,
                &span_pts,
                RoadClass::Bridge,
                false,
                None,
                Some(rb_idx),
            );
        }

        // 4. Suburban cul-de-sac collectors, stems, and circular turnaround bulbs.
        for collector in &map.culdesac_collectors {
            push_raw_poly(
                &mut raw_polys,
                collector,
                RoadClass::Collector,
                false,
                None,
                None,
            );
        }
        for (stem, bulb) in map.culdesac_stems.iter().zip(map.culdesac_bulbs.iter()) {
            if stem.len() < 2 {
                continue;
            }
            let bulb_r = (bulb.radius_m * BULB_TURN_RADIUS_FRAC).max(6.0);
            let prev = stem[stem.len() - 2];
            let dx = bulb.x - prev[0];
            let dz = bulb.z - prev[1];
            let len = dx.hypot(dz).max(1e-4);
            let dir = [dx / len, dz / len];
            let throat = [bulb.x - dir[0] * bulb_r, bulb.z - dir[1] * bulb_r];

            // Trim stem to stop cleanly at the bulb throat, then attach a circular turnaround loop.
            let mut trimmed_stem = trim_polyline_to_point(stem, throat);
            if trimmed_stem.len() >= 2 {
                if let Some(last) = trimmed_stem.last_mut() {
                    *last = throat;
                }
                push_raw_poly(
                    &mut raw_polys,
                    &trimmed_stem,
                    RoadClass::CulDeSacStem,
                    false,
                    None,
                    None,
                );
            }
            let loop_pts = build_bulb_loop([bulb.x, bulb.z], throat, bulb_r);
            push_raw_poly(
                &mut raw_polys,
                &loop_pts,
                RoadClass::CulDeSacBulb,
                true,
                None,
                None,
            );
        }

        // 5. Urban and Megalopolis angled street grids.
        for road in &map.urban_grid_roads {
            push_raw_poly(
                &mut raw_polys,
                road,
                RoadClass::UrbanGrid,
                false,
                None,
                None,
            );
        }
        for road in &map.mega_grid_roads {
            push_raw_poly(
                &mut raw_polys,
                road,
                RoadClass::MegaGrid,
                false,
                None,
                None,
            );
        }

        // 6. O(N) spatial-hash segment index for crossings and T-junction splits.
        let mut seg_grid: HashMap<(i32, i32), Vec<(usize, usize)>> = HashMap::new();
        for (p_idx, poly) in raw_polys.iter().enumerate() {
            if poly.one_way {
                continue;
            }
            for s_idx in 0..poly.points.len().saturating_sub(1) {
                let a = poly.points[s_idx];
                let b = poly.points[s_idx + 1];
                let min_cx = ((a[0].min(b[0])) / GRAPH_GRID_CELL_M).floor() as i32;
                let max_cx = ((a[0].max(b[0])) / GRAPH_GRID_CELL_M).floor() as i32;
                let min_cz = ((a[1].min(b[1])) / GRAPH_GRID_CELL_M).floor() as i32;
                let max_cz = ((a[1].max(b[1])) / GRAPH_GRID_CELL_M).floor() as i32;
                for cx in min_cx..=max_cx {
                    for cz in min_cz..=max_cz {
                        seg_grid.entry((cx, cz)).or_default().push((p_idx, s_idx));
                    }
                }
            }
        }

        let mut split_dists: Vec<Vec<f32>> = vec![Vec::new(); raw_polys.len()];

        // 6a. Detect segment-segment crossings inside each spatial hash cell (O(N)).
        for cell_segs in seg_grid.values() {
            let m = cell_segs.len();
            for i in 0..m {
                let (pi, si) = cell_segs[i];
                let a0 = raw_polys[pi].points[si];
                let a1 = raw_polys[pi].points[si + 1];
                for &(pj, sj) in &cell_segs[i + 1..] {
                    if pi == pj {
                        continue;
                    }
                    let b0 = raw_polys[pj].points[sj];
                    let b1 = raw_polys[pj].points[sj + 1];
                    if let Some((ta, tb, hit)) = segment_crossing_xz(a0, a1, b0, b1, CROSSING_TOL_M)
                    {
                        if !can_connect_at(map, raw_polys[pi].class, raw_polys[pj].class, hit) {
                            continue;
                        }
                        let da = lerp(
                            raw_polys[pi].cum_len[si],
                            raw_polys[pi].cum_len[si + 1],
                            ta,
                        );
                        let db = lerp(
                            raw_polys[pj].cum_len[sj],
                            raw_polys[pj].cum_len[sj + 1],
                            tb,
                        );
                        split_dists[pi].push(da);
                        split_dists[pj].push(db);
                    }
                }
            }
        }

        // 6b. Detect endpoint-to-interior T-junctions via 3x3 cell lookups (O(N)).
        for p_idx in 0..raw_polys.len() {
            if raw_polys[p_idx].one_way || raw_polys[p_idx].points.len() < 2 {
                continue;
            }
            let endpoints = [
                raw_polys[p_idx].points[0],
                raw_polys[p_idx].points[raw_polys[p_idx].points.len() - 1],
            ];
            let my_class = raw_polys[p_idx].class;
            for ep in endpoints {
                let cx = (ep[0] / GRAPH_GRID_CELL_M).floor() as i32;
                let cz = (ep[1] / GRAPH_GRID_CELL_M).floor() as i32;
                let mut best: Option<(usize, f32, f32)> = None;
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        let Some(cands) = seg_grid.get(&(cx + dx, cz + dz)) else {
                            continue;
                        };
                        for &(other_p, other_s) in cands {
                            if other_p == p_idx {
                                continue;
                            }
                            let a = raw_polys[other_p].points[other_s];
                            let b = raw_polys[other_p].points[other_s + 1];
                            let (t, proj, d_sq) = project_point_to_segment(ep, a, b);
                            if d_sq > T_JUNCTION_TOL_M * T_JUNCTION_TOL_M {
                                continue;
                            }
                            let mid = [(ep[0] + proj[0]) * 0.5, (ep[1] + proj[1]) * 0.5];
                            if !can_connect_at(map, my_class, raw_polys[other_p].class, mid) {
                                continue;
                            }
                            let dist = lerp(
                                raw_polys[other_p].cum_len[other_s],
                                raw_polys[other_p].cum_len[other_s + 1],
                                t,
                            );
                            if best.is_none_or(|b_hit| d_sq < b_hit.2) {
                                best = Some((other_p, dist, d_sq));
                            }
                        }
                    }
                }
                if let Some((target_p, target_d, _)) = best {
                    let total_len = *raw_polys[target_p].cum_len.last().unwrap_or(&0.0);
                    if target_d > MIN_SPLIT_SPACING_M
                        && target_d < total_len - MIN_SPLIT_SPACING_M
                    {
                        split_dists[target_p].push(target_d);
                    }
                }
            }
        }

        // 7. Split polylines at sorted split points and snap endpoints into shared RoadNodes (O(N)).
        let mut nodes: Vec<RoadNode> = Vec::new();
        let mut node_grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        let mut edges: Vec<RoadEdge> = Vec::new();

        for (p_idx, poly) in raw_polys.iter().enumerate() {
            let total_len = *poly.cum_len.last().unwrap_or(&0.0);
            if total_len < MIN_EDGE_LEN_M {
                continue;
            }
            let splits = normalize_splits(&mut split_dists[p_idx], total_len);
            for w in splits.windows(2) {
                let s0 = w[0];
                let s1 = w[1];
                if s1 - s0 < MIN_EDGE_LEN_M {
                    continue;
                }
                let mut sub_pts = extract_subpolyline(&poly.points, &poly.cum_len, s0, s1);
                if sub_pts.len() < 2 {
                    continue;
                }
                let start_pt = sub_pts[0];
                let end_pt = sub_pts[sub_pts.len() - 1];
                let allow_water = poly.class == RoadClass::Bridge
                    || point_on_any_bridge(map, start_pt[0], start_pt[1])
                    || point_on_any_bridge(map, end_pt[0], end_pt[1]);

                let start_node = find_or_insert_node(
                    map,
                    &mut nodes,
                    &mut node_grid,
                    start_pt,
                    allow_water,
                );
                let end_node = if poly.one_way {
                    start_node
                } else {
                    find_or_insert_node(map, &mut nodes, &mut node_grid, end_pt, allow_water)
                };

                if !poly.one_way && start_node == end_node && polyline_len(&sub_pts) < 28.0 {
                    continue;
                }

                // Anchor polyline endpoints cleanly to snapped node coordinates.
                anchor_endpoint(&mut sub_pts, true, nodes[start_node].pos);
                anchor_endpoint(&mut sub_pts, false, nodes[end_node].pos);

                let cum_len = compute_cum_len(&sub_pts);
                let length_m = *cum_len.last().unwrap_or(&0.0);
                if length_m < MIN_EDGE_LEN_M {
                    continue;
                }

                let mid = sample_polyline_at(&sub_pts, &cum_len, length_m * 0.5);
                let bridge_idx = poly.bridge_idx.or_else(|| {
                    if poly.river_bridge_idx.is_none() {
                        point_on_bay_bridge(map, mid[0], mid[1])
                    } else {
                        None
                    }
                });
                let river_bridge_idx = poly.river_bridge_idx.or_else(|| {
                    if bridge_idx.is_none() {
                        point_on_river_bridge(map, mid[0], mid[1])
                    } else {
                        None
                    }
                });
                let effective_class = if bridge_idx.is_some() || river_bridge_idx.is_some() {
                    RoadClass::Bridge
                } else {
                    poly.class
                };
                let district = resolve_edge_district(map, mid[0], mid[1], bridge_idx);

                let edge_idx = edges.len();
                edges.push(RoadEdge {
                    class: effective_class,
                    start_node,
                    end_node,
                    one_way: poly.one_way,
                    points: sub_pts,
                    cum_len,
                    length_m,
                    district,
                    bridge_idx,
                    river_bridge_idx,
                    surface_y_samples: Vec::new(),
                });

                nodes[start_node].outgoing.push((edge_idx, true));
                if !poly.one_way {
                    nodes[end_node].outgoing.push((edge_idx, false));
                }
            }
        }

        // 7b. Attach any isolated Suburban collector component to the nearest reachable dry road
        //     (e.g. South Suburban coastal arc stopping just short of the south arterial highway).
        reconnect_isolated_collectors(map, &mut nodes, &mut edges);

        // 7c. Pre-sample surface elevation profiles on all finalized road edges once so 60 Hz
        //     traffic stepping performs O(1) interpolation with zero `IslandMap::height` calls.
        for edge in &mut edges {
            edge.populate_surface_y_samples(map);
        }

        // 8. Build O(1) spatial hash of edges for off-road rejoin queries.
        let mut edge_grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (e_idx, edge) in edges.iter().enumerate() {
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_z = f32::INFINITY;
            let mut max_z = f32::NEG_INFINITY;
            for p in &edge.points {
                min_x = min_x.min(p[0]);
                max_x = max_x.max(p[0]);
                min_z = min_z.min(p[1]);
                max_z = max_z.max(p[1]);
            }
            let c0x = (min_x / GRAPH_GRID_CELL_M).floor() as i32;
            let c1x = (max_x / GRAPH_GRID_CELL_M).floor() as i32;
            let c0z = (min_z / GRAPH_GRID_CELL_M).floor() as i32;
            let c1z = (max_z / GRAPH_GRID_CELL_M).floor() as i32;
            for cx in c0x..=c1x {
                for cz in c0z..=c1z {
                    edge_grid.entry((cx, cz)).or_default().push(e_idx);
                }
            }
        }

        Self {
            nodes,
            edges,
            edge_grid,
        }
    }

    /// Find the closest drivable edge `(edge_idx, forward, dist_along_dir_m, lateral_dist_m)`
    /// near `(x, z)` aligned with `heading_yaw_rad` within `max_dist_m`.
    pub fn find_nearest_edge(
        &self,
        x: f32,
        z: f32,
        heading_yaw_rad: f32,
        max_dist_m: f32,
    ) -> Option<(usize, bool, f32, f32)> {
        let radius_cells = (max_dist_m / GRAPH_GRID_CELL_M).ceil() as i32 + 1;
        let cx = (x / GRAPH_GRID_CELL_M).floor() as i32;
        let cz = (z / GRAPH_GRID_CELL_M).floor() as i32;
        let hx = heading_yaw_rad.sin();
        let hz = heading_yaw_rad.cos();

        let mut best: Option<(usize, bool, f32, f32)> = None;
        let max_sq = max_dist_m * max_dist_m;

        for dx in -radius_cells..=radius_cells {
            for dz in -radius_cells..=radius_cells {
                let Some(cands) = self.edge_grid.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for &e_idx in cands {
                    let edge = &self.edges[e_idx];
                    for s_idx in 0..edge.points.len().saturating_sub(1) {
                        let a = edge.points[s_idx];
                        let b = edge.points[s_idx + 1];
                        let (t, _, d_sq) = project_point_to_segment([x, z], a, b);
                        if d_sq > max_sq {
                            continue;
                        }
                        let d = d_sq.sqrt();
                        if best.is_some_and(|b_hit| d >= b_hit.3) {
                            continue;
                        }
                        let s_m = lerp(edge.cum_len[s_idx], edge.cum_len[s_idx + 1], t);
                        let seg_dx = b[0] - a[0];
                        let seg_dz = b[1] - a[1];
                        let seg_len = seg_dx.hypot(seg_dz).max(1e-4);
                        let dot = (seg_dx * hx + seg_dz * hz) / seg_len;
                        let forward = if edge.one_way { true } else { dot >= 0.0 };
                        let along = if forward {
                            s_m
                        } else {
                            edge.length_m - s_m
                        };
                        best = Some((e_idx, forward, along, d));
                    }
                }
            }
        }
        best
    }
}

/// Canonical drivable road/bridge/river surface elevation at world `(x, z)` in meters.
///
/// Matches the baked bay bridges (`baker.rs` decks + `BRIDGE_APPROACH_LEN_M` smoothstep ramps),
/// standalone inland river bridges (`map.river_bridges` decks + `approach_len_m` smoothstep ramps),
/// `LandmarkId::CoveredBridge` timber deck + approach ramps, river crossing fills (`road_mesh.rs`),
/// and standard terrain roads (`height + 0.12 m`).
pub fn road_surface_y(map: &IslandMap, x: f32, z: f32) -> f32 {
    // 1. Bay bridges (`map.bridges[0..3]`) including embankment approach ramps.
    for spec in &map.bridges {
        if let Some(y) = sample_bay_bridge_surface_y(map, spec, x, z) {
            return y;
        }
    }

    // 2. Standalone inland river bridges (`map.river_bridges`) including approach ramps.
    for spec in &map.river_bridges {
        if let Some(y) = sample_river_bridge_surface_y(map, spec, x, z) {
            return y;
        }
    }

    // 3. Rural CoveredBridge deck and approach ramps over `river_main`.
    let cb = LandmarkId::CoveredBridge.spec();
    let (sin_cb, cos_cb) = cb.yaw.sin_cos();
    let rx = x - cb.x;
    let rz = z - cb.z;
    let along = rx * sin_cb + rz * cos_cb;
    let lat = (-rx * cos_cb + rz * sin_cb).abs();
    if lat <= COVERED_BRIDGE_HALF_W_M && along.abs() <= COVERED_BRIDGE_RAMP_OUTER_M {
        let cb_origin_y = map.landmark_pad_heights[LandmarkId::CoveredBridge as usize];
        let deck_top = (cb_origin_y + COVERED_BRIDGE_DECK_TOP_LOCAL_M).max(
            map.river_water_y(cb.x, cb.z)
                .max(map.river_water_y(x, z))
                + COVERED_BRIDGE_WATER_CLEARANCE_M,
        );
        if along.abs() <= COVERED_BRIDGE_DECK_HALF_LEN_M {
            return deck_top;
        }
        let t = ((COVERED_BRIDGE_RAMP_OUTER_M - along.abs())
            / (COVERED_BRIDGE_RAMP_OUTER_M - COVERED_BRIDGE_DECK_HALF_LEN_M))
            .clamp(0.0, 1.0);
        return lerp(cb_origin_y + COVERED_BRIDGE_RAMP_FOOT_LOCAL_M, deck_top, t);
    }

    // 4. Rivers & standard terrain roads.
    sample_road_ground_with_river_y(map, x, z)
}

struct ArchBridgeParams {
    start: [f32; 2],
    end: [f32; 2],
    deck_height: f32,
    arch_extra: f32,
    deck_top_offset_m: f32,
    half_width: f32,
    approach_len_m: f32,
    touch_start: [f32; 2],
    touch_end: [f32; 2],
    approach_surface_offset_m: f32,
    clamp_to_terrain: bool,
}

fn sample_arch_bridge_surface_y(
    map: &IslandMap,
    p: ArchBridgeParams,
    x: f32,
    z: f32,
) -> Option<f32> {
    let dx = p.end[0] - p.start[0];
    let dz = p.end[1] - p.start[1];
    let span_len = dx.hypot(dz).max(1.0);
    let ux = dx / span_len;
    let uz = dz / span_len;
    let rx = x - p.start[0];
    let rz = z - p.start[1];
    let s_m = rx * ux + rz * uz;
    if s_m < -p.approach_len_m || s_m > span_len + p.approach_len_m {
        return None;
    }
    let lat_m = (rx * (-uz) + rz * ux).abs();
    if lat_m > p.half_width + BRIDGE_LATERAL_PAD_M {
        return None;
    }
    if s_m >= 0.0 && s_m <= span_len {
        let s = (s_m / span_len).clamp(0.0, 1.0);
        let deck_y = p.deck_height + p.arch_extra * (s * PI).sin();
        return Some(deck_y + p.deck_top_offset_m);
    }
    let top_end = p.deck_height + p.deck_top_offset_m;
    let (touch, t) = if s_m < 0.0 {
        (
            p.touch_start,
            ((s_m + p.approach_len_m) / p.approach_len_m).clamp(0.0, 1.0),
        )
    } else {
        (
            p.touch_end,
            ((span_len + p.approach_len_m - s_m) / p.approach_len_m).clamp(0.0, 1.0),
        )
    };
    let touch_ground = map
        .height(touch[0], touch[1])
        .max(SEA_LEVEL + BRIDGE_TOUCHDOWN_MIN_Y_ABOVE_SEA_M);
    let top_start = touch_ground + p.approach_surface_offset_m;
    let y = lerp(top_start, top_end, smoothstep(0.0, 1.0, t));
    if p.clamp_to_terrain {
        Some(y.max(map.height(x, z) + p.approach_surface_offset_m))
    } else {
        Some(y)
    }
}

fn sample_bay_bridge_surface_y(map: &IslandMap, spec: &BridgeSpec, x: f32, z: f32) -> Option<f32> {
    let (touch_start, touch_end) = bridge_touchdown_points(spec);
    sample_arch_bridge_surface_y(
        map,
        ArchBridgeParams {
            start: spec.start,
            end: spec.end,
            deck_height: spec.deck_height,
            arch_extra: spec.arch_extra,
            deck_top_offset_m: BRIDGE_DECK_TOP_OFFSET_M,
            half_width: spec.half_width,
            approach_len_m: BRIDGE_APPROACH_LEN_M,
            touch_start,
            touch_end,
            approach_surface_offset_m: ROAD_SURFACE_OFFSET_M,
            clamp_to_terrain: false,
        },
        x,
        z,
    )
}

fn sample_river_bridge_surface_y(
    map: &IslandMap,
    spec: &RiverBridgeSpec,
    x: f32,
    z: f32,
) -> Option<f32> {
    let (touch_start, touch_end) = IslandMap::river_bridge_touchdown_points(spec);
    let surface_off = if spec.is_highway {
        ROAD_SURFACE_OFFSET_M
    } else {
        SECONDARY_SURFACE_OFFSET_M
    };
    sample_arch_bridge_surface_y(
        map,
        ArchBridgeParams {
            start: spec.start,
            end: spec.end,
            deck_height: spec.deck_height,
            arch_extra: spec.arch_extra,
            deck_top_offset_m: RIVER_BRIDGE_DECK_TOP_OFFSET_M,
            half_width: spec.half_width,
            approach_len_m: spec.approach_len_m,
            touch_start,
            touch_end,
            approach_surface_offset_m: surface_off,
            clamp_to_terrain: true,
        },
        x,
        z,
    )
}

#[inline]
fn sample_road_ground_with_river_y(map: &IslandMap, x: f32, z: f32) -> f32 {
    sample_road_ground_y(map, x, z) + ROAD_SURFACE_OFFSET_M
}

/// Live pose and navigation state of one autonomous (or player-hijacked) road vehicle.
#[derive(Debug, Clone)]
pub struct TrafficVehicle {
    pub id: u32,
    pub kind: RoadVehicleKind,
    pub edge_idx: usize,
    pub forward: bool,
    /// Distance traveled along the active edge in the current travel direction (`0..=edge.length_m`).
    pub dist_m: f32,
    /// Pre-selected next directed edge `(edge_idx, forward)` to enter at the upcoming node.
    pub next_move: (usize, bool),
    /// Current forward speed in meters per second.
    pub speed_mps: f32,
    /// Per-vehicle personality cruise multiplier (`0.88..1.10`).
    pub cruise_scale: f32,
    /// Current world position `[x, y, z]` in meters.
    pub pos: [f32; 3],
    /// Current heading yaw around `+Y` in radians (`forward = (sin(yaw), 0, cos(yaw))`).
    pub yaw_rad: f32,
    /// Current terrain/bridge pitch in radians (`Godot EulerOrder::YXZ` X component).
    pub pitch_rad: f32,
    /// `true` while driven directly by the player ferret.
    pub hijacked: bool,
    /// `true` if released far off-road so it stays parked where the player left it.
    pub parked_offroad: bool,
}

/// Pure-Rust deterministic autonomous traffic simulation over [`RoadGraph`].
pub struct RoadTrafficSim {
    graph: RoadGraph,
    vehicles: Vec<TrafficVehicle>,
    rng: StdRng,
    /// Reused edge-bucket scratch storage (`2 * edges.len()`, zero per-tick allocations).
    edge_buckets: Vec<Vec<(usize, f32)>>,
    /// Reused per-vehicle target-speed scratch buffer (zero per-tick allocations).
    target_speeds: Vec<f32>,
    /// Reused generation-stamped coarse spatial grid for O(1) obstacle queries.
    obs_grid_head: Vec<i32>,
    obs_grid_stamp: Vec<u32>,
    obs_grid_next: Vec<i32>,
    obs_grid_gen: u32,
    /// Cumulative distance driven across all vehicles in meters (for telemetry/tests).
    total_distance_m: f32,
}

impl RoadTrafficSim {
    /// Construct a deterministic traffic simulation with `DEFAULT_TRAFFIC_VEHICLE_COUNT` vehicles.
    pub fn new(map: &IslandMap) -> Self {
        Self::with_seed_and_count(map, ROAD_TRAFFIC_SEED, DEFAULT_TRAFFIC_VEHICLE_COUNT)
    }

    /// Construct a deterministic traffic simulation with an explicit RNG seed and fleet size.
    pub fn with_seed_and_count(map: &IslandMap, seed: u64, count: usize) -> Self {
        let graph = RoadGraph::from_map(map);
        let rng = StdRng::seed_from_u64(seed);
        let edge_buckets = vec![Vec::with_capacity(4); graph.edges.len() * 2];
        let mut sim = Self {
            graph,
            vehicles: Vec::with_capacity(count),
            rng,
            edge_buckets,
            target_speeds: vec![0.0; count],
            obs_grid_head: vec![-1; OBS_GRID_CELLS],
            obs_grid_stamp: vec![0; OBS_GRID_CELLS],
            obs_grid_next: Vec::with_capacity(256),
            obs_grid_gen: 0,
            total_distance_m: 0.0,
        };
        sim.spawn_initial_fleet(map, count);
        sim
    }

    /// Access the underlying canonical [`RoadGraph`].
    pub fn graph(&self) -> &RoadGraph {
        &self.graph
    }

    /// Access all simulated road vehicles.
    pub fn vehicles(&self) -> &[TrafficVehicle] {
        &self.vehicles
    }

    /// Cumulative distance traveled by all traffic vehicles since startup in meters.
    pub fn total_distance_m(&self) -> f32 {
        self.total_distance_m
    }

    /// Mark traffic vehicle `idx` as hijacked by the player (`true`) or released (`false`).
    ///
    /// On release, if the vehicle is within `18.0 m` of a drivable road edge it smoothly merges
    /// back into autonomous traffic; otherwise it stays parked where the player left it.
    pub fn set_hijacked(&mut self, idx: usize, hijacked: bool) {
        let Some(v) = self.vehicles.get_mut(idx) else {
            return;
        };
        if hijacked {
            v.hijacked = true;
            v.parked_offroad = false;
            return;
        }
        v.hijacked = false;
        if let Some((e_idx, forward, dist_m, _)) = self.graph.find_nearest_edge(
            v.pos[0],
            v.pos[2],
            v.yaw_rad,
            OFFROAD_REJOIN_MAX_DIST_M,
        ) {
            v.edge_idx = e_idx;
            v.forward = forward;
            v.dist_m = dist_m.clamp(0.0, self.graph.edges[e_idx].length_m);
            v.next_move = choose_next_move(&self.graph, e_idx, forward, &mut self.rng);
            v.parked_offroad = false;
        } else {
            v.speed_mps = 0.0;
            v.parked_offroad = true;
        }
    }

    /// Synchronize a player-hijacked traffic vehicle's world pose and speed back into the simulation.
    pub fn sync_hijacked_pose(
        &mut self,
        idx: usize,
        pos: [f32; 3],
        yaw_rad: f32,
        pitch_rad: f32,
        speed_mps: f32,
    ) {
        let Some(v) = self.vehicles.get_mut(idx) else {
            return;
        };
        let dx = pos[0] - v.pos[0];
        let dz = pos[2] - v.pos[2];
        let moved = dx.hypot(dz);
        if moved.is_finite() && moved < 50.0 {
            self.total_distance_m += moved;
        }
        v.pos = pos;
        v.yaw_rad = yaw_rad;
        v.pitch_rad = pitch_rad;
        v.speed_mps = speed_mps;
    }

    /// Advance all non-hijacked traffic vehicles by one fixed physics step `dt`.
    ///
    /// Runs in O(N) using reused edge-bucketed occupancy scratch buffers, cached polyline
    /// elevations/pitches (zero 60 Hz `IslandMap::height` calls), and a coarse spatial grid for
    /// obstacle yielding (zero per-tick heap allocations).
    pub fn step(&mut self, dt: f32, _map: &IslandMap, obstacles: &[[f32; 3]]) {
        if self.vehicles.is_empty() || self.graph.edges.is_empty() || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.clamp(0.0001, 0.05);

        // 0. Index active obstacles into generation-stamped 32 m grid in O(M) (zero allocs).
        let has_obstacles = !obstacles.is_empty();
        if has_obstacles {
            self.obs_grid_gen = self.obs_grid_gen.wrapping_add(1);
            if self.obs_grid_gen == 0 {
                self.obs_grid_stamp.fill(0);
                self.obs_grid_gen = 1;
            }
            let grid_gen = self.obs_grid_gen;
            self.obs_grid_next.resize(obstacles.len(), -1);
            for (o_idx, obs) in obstacles.iter().enumerate() {
                if !obs[0].is_finite() || !obs[1].is_finite() || !obs[2].is_finite() {
                    continue;
                }
                let cell = obs_grid_coord_z(obs[2]) * OBS_GRID_W + obs_grid_coord_x(obs[0]);
                if self.obs_grid_stamp[cell] != grid_gen {
                    self.obs_grid_stamp[cell] = grid_gen;
                    self.obs_grid_head[cell] = -1;
                }
                self.obs_grid_next[o_idx] = self.obs_grid_head[cell];
                self.obs_grid_head[cell] = o_idx as i32;
            }
        }

        // 1. Bucket all active autonomous vehicles by directed edge (O(N), zero allocs).
        for bucket in &mut self.edge_buckets {
            bucket.clear();
        }
        for (idx, v) in self.vehicles.iter().enumerate() {
            if v.hijacked || v.parked_offroad {
                continue;
            }
            let b_idx = v.edge_idx * 2 + usize::from(v.forward);
            if let Some(bucket) = self.edge_buckets.get_mut(b_idx) {
                bucket.push((idx, v.dist_m));
            }
        }
        for bucket in &mut self.edge_buckets {
            if bucket.len() > 1 {
                bucket.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
            }
        }

        // 2. Compute target speed for each vehicle from road limit, turns, ahead vehicle, and obstacles.
        if self.target_speeds.len() != self.vehicles.len() {
            self.target_speeds.resize(self.vehicles.len(), 0.0);
        }
        for bucket in &self.edge_buckets {
            for pos_in_bucket in 0..bucket.len() {
                let (v_idx, my_dist) = bucket[pos_in_bucket];
                let v = &self.vehicles[v_idx];
                let edge = &self.graph.edges[v.edge_idx];
                let mut target = edge.class.speed_limit_mps() * v.cruise_scale;

                // Smooth deceleration approaching turns or U-turns at edge end.
                let rem_m = (edge.length_m - my_dist).max(0.0);
                if rem_m < JUNCTION_SLOW_DIST_M {
                    let turn_limit = upcoming_turn_speed_limit(&self.graph, v);
                    if turn_limit < target {
                        let frac = (rem_m / JUNCTION_SLOW_DIST_M).clamp(0.0, 1.0);
                        target = lerp(turn_limit, target, frac);
                    }
                }

                // O(1) same-lane leader following check inside this directed edge bucket.
                let my_half_len = v.kind.target_dimensions_m()[2] * 0.5;
                if let Some(&(ahead_idx, ahead_dist)) = bucket.get(pos_in_bucket + 1) {
                    let ahead = &self.vehicles[ahead_idx];
                    let ahead_half_len = ahead.kind.target_dimensions_m()[2] * 0.5;
                    let gap_m = (ahead_dist - my_dist) - my_half_len - ahead_half_len;
                    let desired_gap = BASE_FOLLOW_GAP_M + v.speed_mps * TIME_HEADWAY_SECS;
                    if gap_m < desired_gap {
                        let scale = ((gap_m - HARD_STOP_GAP_M)
                            / (desired_gap - HARD_STOP_GAP_M).max(0.5))
                            .clamp(0.0, 1.0);
                        target = target.min(ahead.speed_mps * 0.9 + target * scale * 0.5);
                        if gap_m <= HARD_STOP_GAP_M {
                            target = 0.0;
                        }
                    }
                } else if rem_m < BASE_FOLLOW_GAP_M + my_half_len + 4.0 {
                    // Check the tail vehicle on the pre-selected next directed edge so cars don't bunch across junctions.
                    let (next_e, next_fwd) = v.next_move;
                    let next_b = next_e * 2 + usize::from(next_fwd);
                    if let Some(&(ahead_idx, ahead_dist)) =
                        self.edge_buckets.get(next_b).and_then(|b| b.first())
                        && ahead_idx != v_idx
                    {
                        let ahead = &self.vehicles[ahead_idx];
                        let ahead_half_len = ahead.kind.target_dimensions_m()[2] * 0.5;
                        let gap_m = (rem_m + ahead_dist) - my_half_len - ahead_half_len;
                        let desired_gap = BASE_FOLLOW_GAP_M + v.speed_mps * TIME_HEADWAY_SECS;
                        if gap_m < desired_gap {
                            let scale = ((gap_m - HARD_STOP_GAP_M)
                                / (desired_gap - HARD_STOP_GAP_M).max(0.5))
                                .clamp(0.0, 1.0);
                            target = target.min(ahead.speed_mps * 0.9 + target * scale * 0.5);
                            if gap_m <= HARD_STOP_GAP_M {
                                target = 0.0;
                            }
                        }
                    }
                }

                // Yield smoothly to nearby ferret / pedestrians directly ahead via O(1) coarse grid.
                if has_obstacles {
                    let half_w = v.kind.target_dimensions_m()[0] * 0.5 + OBSTACLE_LATERAL_PAD_M;
                    let fwd_x = v.yaw_rad.sin();
                    let fwd_z = v.yaw_rad.cos();
                    let right_x = -fwd_z;
                    let right_z = fwd_x;
                    let pad = OBSTACLE_LOOKAHEAD_M + 2.0;
                    let min_cx = obs_grid_coord_x(v.pos[0] - pad);
                    let max_cx = obs_grid_coord_x(v.pos[0] + pad);
                    let min_cz = obs_grid_coord_z(v.pos[2] - pad);
                    let max_cz = obs_grid_coord_z(v.pos[2] + pad);
                    let grid_gen = self.obs_grid_gen;
                    'obs_cells: for cz in min_cz..=max_cz {
                        let row = cz * OBS_GRID_W;
                        for cx in min_cx..=max_cx {
                            let cell = row + cx;
                            if self.obs_grid_stamp[cell] != grid_gen {
                                continue;
                            }
                            let mut cur = self.obs_grid_head[cell];
                            while cur >= 0 {
                                let o_idx = cur as usize;
                                cur = self.obs_grid_next[o_idx];
                                let obs = obstacles[o_idx];
                                let dx = obs[0] - v.pos[0];
                                let dz = obs[2] - v.pos[2];
                                if dx.abs() > pad || dz.abs() > pad {
                                    continue;
                                }
                                if (obs[1] - v.pos[1]).abs() > OBSTACLE_MAX_DY_M {
                                    continue;
                                }
                                let fwd_d = dx * fwd_x + dz * fwd_z - my_half_len;
                                if fwd_d < -0.5 || fwd_d > OBSTACLE_LOOKAHEAD_M {
                                    continue;
                                }
                                let lat_d = (dx * right_x + dz * right_z).abs();
                                if lat_d > half_w {
                                    continue;
                                }
                                let scale = ((fwd_d - OBSTACLE_STOP_DIST_M)
                                    / (OBSTACLE_LOOKAHEAD_M - OBSTACLE_STOP_DIST_M).max(0.5))
                                    .clamp(0.0, 1.0);
                                target = target.min(target * scale);
                                if fwd_d <= OBSTACLE_STOP_DIST_M {
                                    target = 0.0;
                                    break 'obs_cells;
                                }
                            }
                        }
                    }
                }

                self.target_speeds[v_idx] = target.max(0.0);
            }
        }

        // 3. Integrate speed, advance along edges & junctions, and update smooth 3D pose.
        let yaw_alpha = (1.0 - (-YAW_SMOOTH_RATE_HZ * dt).exp()).clamp(0.0, 1.0);
        for idx in 0..self.vehicles.len() {
            if self.vehicles[idx].hijacked || self.vehicles[idx].parked_offroad {
                continue;
            }
            let target = self.target_speeds[idx];
            let v = &mut self.vehicles[idx];
            if target > v.speed_mps {
                v.speed_mps = (v.speed_mps + MAX_ACCEL_MPS2 * dt).min(target);
            } else {
                v.speed_mps = (v.speed_mps - MAX_BRAKE_MPS2 * dt).max(target);
            }

            let step_dist = v.speed_mps * dt;
            self.total_distance_m += step_dist;
            v.dist_m += step_dist;

            // Advance across one or more edge boundaries cleanly (bounded to avoid degenerate loops).
            for _ in 0..4 {
                let edge_len = self.graph.edges[v.edge_idx].length_m;
                if v.dist_m <= edge_len {
                    break;
                }
                let overflow = v.dist_m - edge_len;
                let (next_e, next_fwd) = v.next_move;
                v.edge_idx = next_e;
                v.forward = next_fwd;
                v.dist_m = overflow.min(self.graph.edges[next_e].length_m);
                v.next_move = choose_next_move(&self.graph, v.edge_idx, v.forward, &mut self.rng);
            }

            let edge = &self.graph.edges[v.edge_idx];
            let (xz, tan) = edge.sample_lane_pose(v.dist_m, v.forward);
            let (y, pitch_rad) = edge.sample_cached_y_and_pitch(v.dist_m, v.forward);
            let desired_yaw = tan[0].atan2(tan[1]);
            v.yaw_rad = lerp_angle(v.yaw_rad, desired_yaw, yaw_alpha);
            v.pos = [xz[0], y, xz[1]];
            v.pitch_rad = pitch_rad;
        }
    }

    fn spawn_initial_fleet(&mut self, map: &IslandMap, count: usize) {
        if self.graph.edges.is_empty() || count == 0 {
            return;
        }

        // Priority seed placements `(edge_idx, forced_forward, forced_frac)` so every bay bridge,
        // its approaches, and Urban avenues stay lively and continuously populated.
        let mut candidate_edges: Vec<usize> = Vec::with_capacity(self.graph.edges.len());
        for (i, e) in self.graph.edges.iter().enumerate() {
            if e.class != RoadClass::CulDeSacBulb && e.length_m >= 18.0 {
                candidate_edges.push(i);
            }
        }
        if candidate_edges.is_empty() {
            candidate_edges = (0..self.graph.edges.len()).collect();
        }

        let mut priority_seeds: Vec<(usize, Option<bool>, Option<f32>)> = Vec::new();
        // Guarantee 4 staggered oncoming/outgoing vehicles on each of the 3 bay bridges + 2 inbound feeders.
        for b_idx in 0..3 {
            let Some(&e_idx) = candidate_edges
                .iter()
                .filter(|&&i| self.graph.edges[i].bridge_idx == Some(b_idx))
                .max_by(|&&a, &&b| {
                    self.graph.edges[a]
                        .length_m
                        .total_cmp(&self.graph.edges[b].length_m)
                })
            else {
                continue;
            };
            priority_seeds.push((e_idx, Some(true), Some(0.18)));
            priority_seeds.push((e_idx, Some(true), Some(0.58)));
            priority_seeds.push((e_idx, Some(false), Some(0.18)));
            priority_seeds.push((e_idx, Some(false), Some(0.58)));

            // Seed one inbound feeder vehicle on each shore approach heading onto the bridge.
            let bridge_edge = &self.graph.edges[e_idx];
            for approach_node in [bridge_edge.start_node, bridge_edge.end_node] {
                if let Some(&(adj_e, adj_out_fwd)) = self.graph.nodes[approach_node]
                    .outgoing
                    .iter()
                    .find(|&&(ae, _)| {
                        ae != e_idx
                            && !self.graph.edges[ae].one_way
                            && self.graph.edges[ae].length_m >= 25.0
                    })
                {
                    // Reverse of `adj_out_fwd` drives toward `approach_node` and onto the bridge.
                    priority_seeds.push((adj_e, Some(!adj_out_fwd), Some(0.35)));
                }
            }
        }

        // Guarantee active traffic across standalone river bridges too (prefer main deck span).
        for rb_idx in 0..map.river_bridges.len() {
            if let Some(e_idx) = self
                .graph
                .edges
                .iter()
                .enumerate()
                .filter(|(_, e)| e.river_bridge_idx == Some(rb_idx) && e.length_m >= 18.0)
                .max_by(|(_, a), (_, b)| a.length_m.total_cmp(&b.length_m))
                .map(|(i, _)| i)
            {
                priority_seeds.push((e_idx, Some(true), Some(0.5)));
            }
        }

        // Guarantee lively oncoming/outgoing traffic along Urban avenues (including Harbor Avenue
        // `[913.8, 346.5] -> [822.0, 582.0]` and Museum/Planetarium avenues) plus every drivable district.
        let mut urban_avenues_added = 0usize;
        for &e_idx in &candidate_edges {
            let e = &self.graph.edges[e_idx];
            if e.district == District::Urban && e.class == RoadClass::Secondary && e.bridge_idx.is_none() {
                let mid = sample_polyline_at(&e.points, &e.cum_len, e.length_m * 0.5);
                let is_harbor_corridor = (805.0..=930.0).contains(&mid[0])
                    && (335.0..=595.0).contains(&mid[1]);
                if is_harbor_corridor {
                    priority_seeds.push((e_idx, Some(true), Some(0.22)));
                    priority_seeds.push((e_idx, Some(true), Some(0.65)));
                    priority_seeds.push((e_idx, Some(false), Some(0.22)));
                    priority_seeds.push((e_idx, Some(false), Some(0.65)));
                } else if urban_avenues_added < 10 {
                    priority_seeds.push((e_idx, Some(true), Some(0.35)));
                    priority_seeds.push((e_idx, Some(false), Some(0.45)));
                    urban_avenues_added += 2;
                }
            }
        }
        let target_districts = [
            District::Rural,
            District::Rurban,
            District::Suburban,
            District::PeriUrban,
            District::Urban,
            District::Megalopolis,
        ];
        for dist in target_districts {
            let mut added = 0usize;
            for &e_idx in &candidate_edges {
                if self.graph.edges[e_idx].district == dist && self.graph.edges[e_idx].bridge_idx.is_none() {
                    priority_seeds.push((e_idx, None, None));
                    added += 1;
                    if added >= 5 {
                        break;
                    }
                }
            }
        }

        let mut placed_positions: Vec<[f32; 2]> = Vec::with_capacity(count);
        for slot in 0..count {
            let mut chosen: Option<(usize, bool, f32, [f32; 2], [f32; 2])> = None;
            for attempt in 0..24 {
                let (e_idx, forced_fwd, forced_frac) = if attempt == 0 && slot < priority_seeds.len() {
                    priority_seeds[slot]
                } else {
                    (
                        candidate_edges[self.rng.gen_range(0..candidate_edges.len())],
                        None,
                        None,
                    )
                };
                let edge = &self.graph.edges[e_idx];
                let forward = if edge.one_way {
                    true
                } else {
                    forced_fwd.unwrap_or_else(|| self.rng.gen_bool(0.5))
                };
                let margin = (edge.length_m * 0.10).min(8.0);
                let dist_m = if let Some(frac) = forced_frac {
                    (edge.length_m * frac).clamp(margin, (edge.length_m - margin).max(margin))
                } else if edge.length_m > margin * 2.0 + 1.0 {
                    self.rng.gen_range(margin..(edge.length_m - margin))
                } else {
                    edge.length_m * 0.5
                };
                let (xz, tan) = edge.sample_lane_pose(dist_m, forward);
                let clear = placed_positions.iter().all(|p| {
                    let dx = p[0] - xz[0];
                    let dz = p[1] - xz[1];
                    dx * dx + dz * dz >= SPAWN_MIN_SPACING_M * SPAWN_MIN_SPACING_M
                });
                if clear || attempt == 23 {
                    chosen = Some((e_idx, forward, dist_m, xz, tan));
                    break;
                }
            }

            let Some((e_idx, forward, dist_m, xz, tan)) = chosen else {
                continue;
            };
            placed_positions.push(xz);
            let edge = &self.graph.edges[e_idx];
            let kind = pick_district_vehicle_kind(edge.district, edge.class, &mut self.rng);
            let (y, pitch_rad) = edge.sample_cached_y_and_pitch(dist_m, forward);
            let yaw_rad = tan[0].atan2(tan[1]);
            let cruise_scale = self.rng.gen_range(0.88..1.10);
            let speed_mps = edge.class.speed_limit_mps() * cruise_scale * 0.7;
            let next_move = choose_next_move(&self.graph, e_idx, forward, &mut self.rng);

            self.vehicles.push(TrafficVehicle {
                id: slot as u32,
                kind,
                edge_idx: e_idx,
                forward,
                dist_m,
                next_move,
                speed_mps,
                cruise_scale,
                pos: [xz[0], y, xz[1]],
                yaw_rad,
                pitch_rad,
                hijacked: false,
                parked_offroad: false,
            });
        }
    }
}

/// Sample terrain/bridge pitch angle along heading `yaw_rad` (clamped to `±MAX_PITCH_RAD`).
pub fn sample_surface_pitch(map: &IslandMap, x: f32, z: f32, yaw_rad: f32) -> f32 {
    let fx = yaw_rad.sin() * PITCH_SAMPLE_LOOKAHEAD_M;
    let fz = yaw_rad.cos() * PITCH_SAMPLE_LOOKAHEAD_M;
    let y_back = road_surface_y(map, x - fx, z - fz);
    let y_fwd = road_surface_y(map, x + fx, z + fz);
    -((y_fwd - y_back).atan2(PITCH_SAMPLE_LOOKAHEAD_M * 2.0)).clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD)
}

fn pick_district_vehicle_kind(
    district: District,
    class: RoadClass,
    rng: &mut StdRng,
) -> RoadVehicleKind {
    let pool: &[RoadVehicleKind] = match (district, class) {
        (District::Suburban, RoadClass::CulDeSacStem | RoadClass::Collector) => &[
            RoadVehicleKind::CompactBlueSedan,
            RoadVehicleKind::IceCreamTruck,
            RoadVehicleKind::GarbageTruck,
            RoadVehicleKind::GolfCart,
            RoadVehicleKind::MintConvertible,
            RoadVehicleKind::CamperVan,
        ],
        (District::Frontier | District::Rural, _) => &[
            RoadVehicleKind::RedVintagePickup,
            RoadVehicleKind::CamperVan,
            RoadVehicleKind::DumpTruck,
            RoadVehicleKind::CompactBlueSedan,
            RoadVehicleKind::YellowDeliveryVan,
        ],
        (District::Rurban, _) => &[
            RoadVehicleKind::RedVintagePickup,
            RoadVehicleKind::CamperVan,
            RoadVehicleKind::CompactBlueSedan,
            RoadVehicleKind::IceCreamTruck,
            RoadVehicleKind::YellowDeliveryVan,
            RoadVehicleKind::MintConvertible,
        ],
        (District::Suburban, _) => &[
            RoadVehicleKind::CompactBlueSedan,
            RoadVehicleKind::IceCreamTruck,
            RoadVehicleKind::GarbageTruck,
            RoadVehicleKind::GolfCart,
            RoadVehicleKind::MintConvertible,
            RoadVehicleKind::YellowDeliveryVan,
            RoadVehicleKind::CamperVan,
        ],
        (District::PeriUrban, _) => &[
            RoadVehicleKind::YellowDeliveryVan,
            RoadVehicleKind::DumpTruck,
            RoadVehicleKind::GarbageTruck,
            RoadVehicleKind::CompactBlueSedan,
            RoadVehicleKind::RedVintagePickup,
            RoadVehicleKind::PoliceSuv,
        ],
        (District::Urban, _) => &[
            RoadVehicleKind::YellowRetroTaxi,
            RoadVehicleKind::YellowDeliveryVan,
            RoadVehicleKind::PoliceSuv,
            RoadVehicleKind::FireTruck,
            RoadVehicleKind::MintConvertible,
            RoadVehicleKind::CompactBlueSedan,
            RoadVehicleKind::IceCreamTruck,
            RoadVehicleKind::GarbageTruck,
        ],
        (District::Megalopolis | District::Ocean, _) => &[
            RoadVehicleKind::YellowRetroTaxi,
            RoadVehicleKind::PoliceSuv,
            RoadVehicleKind::FireTruck,
            RoadVehicleKind::MintConvertible,
            RoadVehicleKind::YellowDeliveryVan,
            RoadVehicleKind::CompactBlueSedan,
            RoadVehicleKind::GarbageTruck,
            RoadVehicleKind::DumpTruck,
        ],
    };
    pool[rng.gen_range(0..pool.len())]
}

fn choose_next_move(
    graph: &RoadGraph,
    edge_idx: usize,
    forward: bool,
    rng: &mut StdRng,
) -> (usize, bool) {
    let edge = &graph.edges[edge_idx];
    let arrival_node_idx = if forward {
        edge.end_node
    } else {
        edge.start_node
    };
    let node = &graph.nodes[arrival_node_idx];
    let in_tan = edge.arrival_tangent(forward);

    // Filter out reversing immediately back onto the same edge unless it's a dead end.
    let mut options: [((usize, bool), f32); 16] = [((0, true), 0.0); 16];
    let mut opt_len = 0usize;
    let mut weight_sum = 0.0_f32;

    for &(cand_e, cand_fwd) in &node.outgoing {
        if cand_e == edge_idx && cand_fwd == !forward {
            continue;
        }
        if cand_e == edge_idx && edge.one_way {
            // After completing a bulb turnaround loop, exit onto the stem rather than looping forever.
            continue;
        }
        let cand_edge = &graph.edges[cand_e];
        let out_tan = cand_edge.departure_tangent(cand_fwd);
        let align = in_tan[0] * out_tan[0] + in_tan[1] * out_tan[1];
        // Favor forward/gentle turns and staying on major roads, while still exploring turns.
        let mut w = (align + 1.15).max(0.15).powi(2);
        if cand_edge.class == edge.class {
            w *= 1.45;
        }
        if cand_edge.class == RoadClass::Bridge {
            w *= 1.75;
        }
        if cand_edge.class == RoadClass::CulDeSacBulb {
            w *= 2.0;
        }
        if opt_len < options.len() {
            options[opt_len] = ((cand_e, cand_fwd), w);
            opt_len += 1;
            weight_sum += w;
        }
    }

    if opt_len == 0 {
        // Dead end: perform a clean U-turn into the opposite lane of this edge (or re-loop if one-way).
        return (edge_idx, if edge.one_way { true } else { !forward });
    }

    let mut pick = rng.gen_range(0.0..weight_sum);
    for &(mv, w) in &options[..opt_len] {
        pick -= w;
        if pick <= 0.0 {
            return mv;
        }
    }
    options[opt_len - 1].0
}

fn upcoming_turn_speed_limit(graph: &RoadGraph, v: &TrafficVehicle) -> f32 {
    let cur = &graph.edges[v.edge_idx];
    let (next_e, next_fwd) = v.next_move;
    if next_e == v.edge_idx && next_fwd != v.forward {
        return UTURN_MIN_SPEED_MPS;
    }
    let next = &graph.edges[next_e];
    let in_tan = cur.arrival_tangent(v.forward);
    let out_tan = next.departure_tangent(next_fwd);
    let dot = (in_tan[0] * out_tan[0] + in_tan[1] * out_tan[1]).clamp(-1.0, 1.0);
    let next_limit = next.class.speed_limit_mps() * v.cruise_scale;
    if dot > 0.85 {
        next_limit
    } else if dot > 0.25 {
        next_limit.min(lerp(TURN_MIN_SPEED_MPS, next_limit, (dot - 0.25) / 0.6))
    } else {
        TURN_MIN_SPEED_MPS
    }
}

#[inline]
fn lerp_angle(current: f32, target: f32, alpha: f32) -> f32 {
    let mut diff = (target - current) % TAU;
    if diff > PI {
        diff -= TAU;
    } else if diff < -PI {
        diff += TAU;
    }
    current + diff * alpha
}

fn push_raw_poly(
    out: &mut Vec<RawPolyline>,
    pts: &[[f32; 2]],
    class: RoadClass,
    one_way: bool,
    bridge_idx: Option<usize>,
    river_bridge_idx: Option<usize>,
) {
    let resampled = resample_polyline(pts, GRAPH_RESAMPLE_MAX_SEG_M);
    if resampled.len() < 2 {
        return;
    }
    let cum_len = compute_cum_len(&resampled);
    if *cum_len.last().unwrap_or(&0.0) < MIN_EDGE_LEN_M {
        return;
    }
    out.push(RawPolyline {
        class,
        one_way,
        bridge_idx,
        river_bridge_idx,
        points: resampled,
        cum_len,
    });
}

fn orient_span_endpoints(ref_pt: [f32; 2], sp: BridgeSpan) -> ([f32; 2], [f32; 2]) {
    let d_start = (ref_pt[0] - sp.start[0]).hypot(ref_pt[1] - sp.start[1]);
    let d_end = (ref_pt[0] - sp.end[0]).hypot(ref_pt[1] - sp.end[1]);
    if d_start <= d_end {
        (sp.start, sp.end)
    } else {
        (sp.end, sp.start)
    }
}

/// Split a resampled polyline into dry runs strictly outside every bay/river bridge deck span,
/// snapping run endpoints cleanly onto the exact bridge abutment `start` / `end` points.
fn split_polyline_outside_spans(pts: &[[f32; 2]], spans: &[BridgeSpan]) -> Vec<Vec<[f32; 2]>> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let mut runs: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let mut active_span: Option<usize> = None;
    let mut exit_ep: [f32; 2] = [0.0, 0.0];

    for &pt in pts {
        let hit = spans.iter().position(|sp| point_inside_span_interior(pt, *sp));
        match (active_span, hit) {
            (None, None) => cur.push(pt),
            (None, Some(sp_idx)) => {
                let ref_pt = cur.last().copied().unwrap_or(pt);
                let (entry_ep, next_exit) = orient_span_endpoints(ref_pt, spans[sp_idx]);
                exit_ep = next_exit;
                if !cur.is_empty() {
                    let last = cur[cur.len() - 1];
                    if (last[0] - entry_ep[0]).hypot(last[1] - entry_ep[1]) > 0.25 {
                        cur.push(entry_ep);
                    }
                    if cur.len() >= 2 {
                        runs.push(std::mem::take(&mut cur));
                    } else {
                        cur.clear();
                    }
                }
                active_span = Some(sp_idx);
            }
            (Some(cur_sp), Some(next_sp)) if cur_sp == next_sp => {}
            (Some(_), Some(next_sp)) => {
                let (_, next_exit) = orient_span_endpoints(pt, spans[next_sp]);
                exit_ep = next_exit;
                active_span = Some(next_sp);
            }
            (Some(_), None) => {
                cur.push(exit_ep);
                if (pt[0] - exit_ep[0]).hypot(pt[1] - exit_ep[1]) > 0.25 {
                    cur.push(pt);
                }
                active_span = None;
            }
        }
    }
    if cur.len() >= 2 {
        runs.push(cur);
    }
    runs
}

fn point_inside_span_interior(pt: [f32; 2], sp: BridgeSpan) -> bool {
    let dx = sp.end[0] - sp.start[0];
    let dz = sp.end[1] - sp.start[1];
    let span_len = dx.hypot(dz).max(1.0);
    let ux = dx / span_len;
    let uz = dz / span_len;
    let rx = pt[0] - sp.start[0];
    let rz = pt[1] - sp.start[1];
    let s_m = rx * ux + rz * uz;
    if s_m <= 0.5 || s_m >= span_len - 0.5 {
        return false;
    }
    let lat_m = (rx * (-uz) + rz * ux).abs();
    lat_m < sp.half_clear_w_m
}

fn resample_polyline(pts: &[[f32; 2]], max_seg_m: f32) -> Vec<[f32; 2]> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 2);
    out.push(pts[0]);
    for w in pts.windows(2) {
        let a = w[0];
        let b = w[1];
        let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
        if dist < 0.05 {
            continue;
        }
        let steps = (dist / max_seg_m).ceil().max(1.0) as usize;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            out.push([lerp(a[0], b[0], t), lerp(a[1], b[1], t)]);
        }
    }
    out
}

fn resample_straight(start: [f32; 2], end: [f32; 2], max_seg_m: f32) -> Vec<[f32; 2]> {
    resample_polyline(&[start, end], max_seg_m)
}

fn build_turnaround_loop(throat: [f32; 2], highway_dir: [f32; 2], radius_m: f32) -> Vec<[f32; 2]> {
    // Center sits ahead of `throat` along `-highway_dir` so cars arriving along `-highway_dir`
    // loop counter-clockwise (right-hand side) around the turnaround bulb and exit along `+highway_dir`.
    let center = [
        throat[0] - highway_dir[0] * radius_m,
        throat[1] - highway_dir[1] * radius_m,
    ];
    build_bulb_loop(center, throat, radius_m)
}

fn build_bulb_loop(center: [f32; 2], throat: [f32; 2], radius_m: f32) -> Vec<[f32; 2]> {
    let start_ang = (throat[1] - center[1]).atan2(throat[0] - center[0]);
    let mut pts = Vec::with_capacity(BULB_LOOP_SEGS + 1);
    pts.push(throat);
    for i in 1..BULB_LOOP_SEGS {
        let frac = i as f32 / BULB_LOOP_SEGS as f32;
        // Sweep right-hand circular loop (`-TAU` around +Y in XZ plane).
        let ang = start_ang - frac * TAU;
        pts.push([
            center[0] + ang.cos() * radius_m,
            center[1] + ang.sin() * radius_m,
        ]);
    }
    pts.push(throat);
    pts
}

fn trim_polyline_to_point(pts: &[[f32; 2]], target: [f32; 2]) -> Vec<[f32; 2]> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut best_seg = pts.len() - 2;
    let mut best_t = 1.0_f32;
    let mut best_d_sq = f32::MAX;
    for (i, w) in pts.windows(2).enumerate() {
        let (t, _, d_sq) = project_point_to_segment(target, w[0], w[1]);
        if d_sq < best_d_sq {
            best_d_sq = d_sq;
            best_seg = i;
            best_t = t;
        }
    }
    let mut out = pts[..=best_seg].to_vec();
    let a = pts[best_seg];
    let b = pts[best_seg + 1];
    let end = [lerp(a[0], b[0], best_t), lerp(a[1], b[1], best_t)];
    if let Some(&last) = out.last()
        && (end[0] - last[0]).hypot(end[1] - last[1]) > 0.25
    {
        out.push(end);
    }
    out
}

fn compute_cum_len(pts: &[[f32; 2]]) -> Vec<f32> {
    let mut cum = Vec::with_capacity(pts.len());
    let mut acc = 0.0_f32;
    cum.push(0.0);
    for w in pts.windows(2) {
        acc += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        cum.push(acc);
    }
    cum
}

fn polyline_len(pts: &[[f32; 2]]) -> f32 {
    pts.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

fn sample_polyline_at(pts: &[[f32; 2]], cum: &[f32], s_m: f32) -> [f32; 2] {
    let n = pts.len();
    if n < 2 {
        return pts.first().copied().unwrap_or([0.0, 0.0]);
    }
    let total = *cum.last().unwrap_or(&0.0);
    let s = s_m.clamp(0.0, total);
    let idx = match cum.binary_search_by(|v| v.partial_cmp(&s).unwrap_or(std::cmp::Ordering::Equal))
    {
        Ok(i) => i.min(n - 2),
        Err(i) => i.saturating_sub(1).min(n - 2),
    };
    let span = (cum[idx + 1] - cum[idx]).max(1e-4);
    let t = ((s - cum[idx]) / span).clamp(0.0, 1.0);
    [
        lerp(pts[idx][0], pts[idx + 1][0], t),
        lerp(pts[idx][1], pts[idx + 1][1], t),
    ]
}

fn extract_subpolyline(pts: &[[f32; 2]], cum: &[f32], s0: f32, s1: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    let p_start = sample_polyline_at(pts, cum, s0);
    out.push(p_start);
    for (i, &c) in cum.iter().enumerate() {
        if c > s0 + 0.25 && c < s1 - 0.25 {
            out.push(pts[i]);
        }
    }
    let p_end = sample_polyline_at(pts, cum, s1);
    if out
        .last()
        .is_none_or(|&last| (p_end[0] - last[0]).hypot(p_end[1] - last[1]) > 0.25)
    {
        out.push(p_end);
    }
    out
}

fn normalize_splits(raw: &mut Vec<f32>, total_len: f32) -> Vec<f32> {
    raw.sort_unstable_by(|a, b| a.total_cmp(b));
    let mut out = Vec::with_capacity(raw.len() + 2);
    out.push(0.0);
    for &d in raw.iter() {
        if d <= MIN_SPLIT_SPACING_M || d >= total_len - MIN_SPLIT_SPACING_M {
            continue;
        }
        if let Some(&prev) = out.last()
            && d - prev < MIN_SPLIT_SPACING_M
        {
            continue;
        }
        out.push(d);
    }
    out.push(total_len);
    out
}

fn anchor_endpoint(pts: &mut Vec<[f32; 2]>, is_start: bool, node_pos: [f32; 2]) {
    let Some(&end_pt) = (if is_start { pts.first() } else { pts.last() }) else {
        return;
    };
    let dist = (node_pos[0] - end_pt[0]).hypot(node_pos[1] - end_pt[1]);
    if dist < 0.05 {
        return;
    }
    if dist <= 3.0 {
        if is_start {
            pts[0] = node_pos;
        } else if let Some(last) = pts.last_mut() {
            *last = node_pos;
        }
    } else if is_start {
        pts.insert(0, node_pos);
    } else {
        pts.push(node_pos);
    }
}

fn point_inside_pond(map: &IslandMap, x: f32, z: f32, margin_m: f32) -> bool {
    for pond in &map.ponds {
        let rx = (pond.rx_m + margin_m).max(1.0);
        let rz = (pond.rz_m + margin_m).max(1.0);
        let dx = (x - pond.x) / rx;
        let dz = (z - pond.z) / rz;
        if dx * dx + dz * dz < 1.0 {
            return true;
        }
    }
    false
}

fn span_is_clear_land(map: &IslandMap, a: [f32; 2], b: [f32; 2]) -> bool {
    let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
    let steps = (dist / 6.0).ceil().max(2.0) as usize;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = lerp(a[0], b[0], t);
        let z = lerp(a[1], b[1], t);
        if !map.is_land(x, z) {
            return false;
        }
        let (rd, rw, _) = map.river_dist(x, z);
        if rd < rw + 2.0 {
            return false;
        }
        if point_inside_pond(map, x, z, POND_CLEAR_MARGIN_M) {
            return false;
        }
        if map.rail_dist(x, z) < 12.0 {
            return false;
        }
    }
    true
}

fn mark_reachable_nodes(nodes: &[RoadNode], edges: &[RoadEdge], seed: usize) -> Vec<bool> {
    let mut seen = vec![false; nodes.len()];
    if seed >= nodes.len() {
        return seen;
    }
    let mut q = VecDeque::new();
    seen[seed] = true;
    q.push_back(seed);
    while let Some(u) = q.pop_front() {
        for &(e_idx, fwd) in &nodes[u].outgoing {
            let e = &edges[e_idx];
            let v = if fwd { e.end_node } else { e.start_node };
            if !seen[v] {
                seen[v] = true;
                q.push_back(v);
            }
        }
    }
    seen
}

fn split_edge_at(
    nodes: &mut Vec<RoadNode>,
    edges: &mut Vec<RoadEdge>,
    edge_idx: usize,
    split_s_m: f32,
) -> usize {
    let orig = edges[edge_idx].clone();
    let split_s_m = split_s_m.clamp(MIN_EDGE_LEN_M, orig.length_m - MIN_EDGE_LEN_M);
    let split_pos = sample_polyline_at(&orig.points, &orig.cum_len, split_s_m);

    // If very close to an existing endpoint, reuse that endpoint instead of creating a tiny stub.
    if split_s_m <= MIN_EDGE_LEN_M + 1.0 {
        return orig.start_node;
    }
    if orig.length_m - split_s_m <= MIN_EDGE_LEN_M + 1.0 {
        return orig.end_node;
    }

    let mut pts_a = extract_subpolyline(&orig.points, &orig.cum_len, 0.0, split_s_m);
    let mut pts_b = extract_subpolyline(&orig.points, &orig.cum_len, split_s_m, orig.length_m);
    anchor_endpoint(&mut pts_a, false, split_pos);
    anchor_endpoint(&mut pts_b, true, split_pos);
    let cum_a = compute_cum_len(&pts_a);
    let cum_b = compute_cum_len(&pts_b);
    let len_a = *cum_a.last().unwrap_or(&0.0);
    let len_b = *cum_b.last().unwrap_or(&0.0);

    let new_node_idx = nodes.len();
    let mut new_outgoing = vec![(edge_idx, false)];
    let new_edge_idx = edges.len();
    new_outgoing.push((new_edge_idx, true));
    nodes.push(RoadNode {
        pos: split_pos,
        outgoing: new_outgoing,
    });

    // Update old end node's backward reference from `edge_idx` -> `new_edge_idx`.
    for entry in &mut nodes[orig.end_node].outgoing {
        if *entry == (edge_idx, false) {
            *entry = (new_edge_idx, false);
        }
    }

    edges[edge_idx] = RoadEdge {
        end_node: new_node_idx,
        points: pts_a,
        cum_len: cum_a,
        length_m: len_a,
        ..orig.clone()
    };
    edges.push(RoadEdge {
        start_node: new_node_idx,
        points: pts_b,
        cum_len: cum_b,
        length_m: len_b,
        ..orig
    });
    new_node_idx
}

/// Bridge any isolated Suburban collector component onto the nearest reachable dry road
/// segment (creating a proper T-junction split) within `COLLECTOR_RECONNECT_MAX_M` when
/// the entire span clears water, ponds, and rail.
fn reconnect_isolated_collectors(
    map: &IslandMap,
    nodes: &mut Vec<RoadNode>,
    edges: &mut Vec<RoadEdge>,
) {
    let Some(seed) = edges
        .iter()
        .find(|e| e.class == RoadClass::Highway)
        .map(|e| e.start_node)
    else {
        return;
    };

    loop {
        let reachable = mark_reachable_nodes(nodes, edges, seed);
        let mut best: Option<(usize, usize, f32, [f32; 2], f32)> = None;

        for e in edges.iter() {
            if e.class != RoadClass::Collector || (reachable[e.start_node] && reachable[e.end_node])
            {
                continue;
            }
            for col_n in [e.start_node, e.end_node] {
                if reachable[col_n] || nodes[col_n].outgoing.len() != 1 {
                    continue;
                }
                let cp = nodes[col_n].pos;
                for (r_e_idx, r_edge) in edges.iter().enumerate() {
                    if r_edge.one_way
                        || r_edge.class == RoadClass::Bridge
                        || !reachable[r_edge.start_node]
                    {
                        continue;
                    }
                    for s_idx in 0..r_edge.points.len().saturating_sub(1) {
                        let a = r_edge.points[s_idx];
                        let b = r_edge.points[s_idx + 1];
                        let (t, proj, d_sq) = project_point_to_segment(cp, a, b);
                        let d = d_sq.sqrt();
                        if d > COLLECTOR_RECONNECT_MAX_M || d < MIN_EDGE_LEN_M {
                            continue;
                        }
                        if best.is_none_or(|hit| d < hit.4) && span_is_clear_land(map, cp, proj) {
                            let s_m = lerp(r_edge.cum_len[s_idx], r_edge.cum_len[s_idx + 1], t);
                            best = Some((col_n, r_e_idx, s_m, proj, d));
                        }
                    }
                }
            }
        }

        let Some((col_n, target_edge_idx, split_s_m, _, _)) = best else {
            break;
        };
        let target_n = split_edge_at(nodes, edges, target_edge_idx, split_s_m);
        let sub_pts = resample_straight(nodes[col_n].pos, nodes[target_n].pos, GRAPH_RESAMPLE_MAX_SEG_M);
        let cum_len = compute_cum_len(&sub_pts);
        let length_m = *cum_len.last().unwrap_or(&0.0);
        if length_m < MIN_EDGE_LEN_M {
            break;
        }
        let mid = sample_polyline_at(&sub_pts, &cum_len, length_m * 0.5);
        let edge_idx = edges.len();
        edges.push(RoadEdge {
            class: RoadClass::Collector,
            start_node: col_n,
            end_node: target_n,
            one_way: false,
            points: sub_pts,
            cum_len,
            length_m,
            district: resolve_edge_district(map, mid[0], mid[1], None),
            bridge_idx: None,
            river_bridge_idx: None,
            surface_y_samples: Vec::new(),
        });
        nodes[col_n].outgoing.push((edge_idx, true));
        nodes[target_n].outgoing.push((edge_idx, false));
    }
}

fn find_or_insert_node(
    map: &IslandMap,
    nodes: &mut Vec<RoadNode>,
    node_grid: &mut HashMap<(i32, i32), Vec<usize>>,
    pos: [f32; 2],
    allow_water: bool,
) -> usize {
    let cx = (pos[0] / NODE_MERGE_TOL_M).floor() as i32;
    let cz = (pos[1] / NODE_MERGE_TOL_M).floor() as i32;
    let mut best: Option<(usize, f32)> = None;
    let tol_sq = NODE_MERGE_TOL_M * NODE_MERGE_TOL_M;

    for dx in -1..=1 {
        for dz in -1..=1 {
            let Some(cands) = node_grid.get(&(cx + dx, cz + dz)) else {
                continue;
            };
            for &n_idx in cands {
                let np = nodes[n_idx].pos;
                let d_sq = (np[0] - pos[0]).powi(2) + (np[1] - pos[1]).powi(2);
                if d_sq > tol_sq {
                    continue;
                }
                if !allow_water {
                    let mid = [(np[0] + pos[0]) * 0.5, (np[1] + pos[1]) * 0.5];
                    if !map.is_land(mid[0], mid[1]) && !point_on_any_bridge(map, mid[0], mid[1]) {
                        continue;
                    }
                }
                if best.is_none_or(|b| d_sq < b.1) {
                    best = Some((n_idx, d_sq));
                }
            }
        }
    }

    if let Some((n_idx, _)) = best {
        return n_idx;
    }

    let n_idx = nodes.len();
    nodes.push(RoadNode {
        pos,
        outgoing: Vec::new(),
    });
    node_grid.entry((cx, cz)).or_default().push(n_idx);
    n_idx
}

fn can_connect_at(map: &IslandMap, a: RoadClass, b: RoadClass, pos: [f32; 2]) -> bool {
    if point_on_any_bridge(map, pos[0], pos[1]) {
        // Only bridge-approach / highway / secondary edges join onto bridges — never grid roads underneath.
        let is_bridge_compatible = |c: RoadClass| {
            matches!(c, RoadClass::Bridge | RoadClass::Highway | RoadClass::Secondary)
        };
        return is_bridge_compatible(a) && is_bridge_compatible(b);
    }
    map.is_land(pos[0], pos[1])
}

fn point_inside_bridge_box(
    start: [f32; 2],
    end: [f32; 2],
    half_width: f32,
    approach_half_m: f32,
    x: f32,
    z: f32,
) -> bool {
    let dx = end[0] - start[0];
    let dz = end[1] - start[1];
    let span_len = dx.hypot(dz).max(1.0);
    let ux = dx / span_len;
    let uz = dz / span_len;
    let rx = x - start[0];
    let rz = z - start[1];
    let s_m = rx * ux + rz * uz;
    if s_m < -approach_half_m || s_m > span_len + approach_half_m {
        return false;
    }
    let lat_m = (rx * (-uz) + rz * ux).abs();
    lat_m <= half_width + BRIDGE_LATERAL_PAD_M
}

fn point_on_bay_bridge(map: &IslandMap, x: f32, z: f32) -> Option<usize> {
    for (idx, spec) in map.bridges.iter().enumerate() {
        if point_inside_bridge_box(
            spec.start,
            spec.end,
            spec.half_width,
            BRIDGE_APPROACH_LEN_M * 0.5,
            x,
            z,
        ) {
            return Some(idx);
        }
    }
    None
}

fn point_on_river_bridge(map: &IslandMap, x: f32, z: f32) -> Option<usize> {
    for (idx, spec) in map.river_bridges.iter().enumerate() {
        if point_inside_bridge_box(
            spec.start,
            spec.end,
            spec.half_width,
            spec.approach_len_m * 0.5,
            x,
            z,
        ) {
            return Some(idx);
        }
    }
    None
}

fn point_on_any_bridge(map: &IslandMap, x: f32, z: f32) -> bool {
    point_on_bay_bridge(map, x, z).is_some() || point_on_river_bridge(map, x, z).is_some()
}

fn resolve_edge_district(
    map: &IslandMap,
    x: f32,
    z: f32,
    bridge_idx: Option<usize>,
) -> District {
    let d = map.district_at(x, z);
    if d != District::Ocean {
        return d;
    }
    if bridge_idx.is_some() {
        return District::Urban;
    }
    d
}

fn project_point_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, [f32; 2], f32) {
    let abx = b[0] - a[0];
    let abz = b[1] - a[1];
    let len_sq = (abx * abx + abz * abz).max(1e-6);
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * abz) / len_sq).clamp(0.0, 1.0);
    let proj = [a[0] + abx * t, a[1] + abz * t];
    let dx = p[0] - proj[0];
    let dz = p[1] - proj[1];
    (t, proj, dx * dx + dz * dz)
}

fn segment_crossing_xz(
    a0: [f32; 2],
    a1: [f32; 2],
    b0: [f32; 2],
    b1: [f32; 2],
    near_tol_m: f32,
) -> Option<(f32, f32, [f32; 2])> {
    let dax = a1[0] - a0[0];
    let daz = a1[1] - a0[1];
    let dbx = b1[0] - b0[0];
    let dbz = b1[1] - b0[1];
    let denom = dax * dbz - daz * dbx;
    if denom.abs() > 1e-4 {
        let qpx = b0[0] - a0[0];
        let qpz = b0[1] - a0[1];
        let ta = (qpx * dbz - qpz * dbx) / denom;
        let tb = (qpx * daz - qpz * dax) / denom;
        if (0.0..=1.0).contains(&ta) && (0.0..=1.0).contains(&tb) {
            let hit = [a0[0] + dax * ta, a0[1] + daz * ta];
            return Some((ta, tb, hit));
        }
    }
    // Check near-touching crossing within `near_tol_m` for slightly non-overlapping grid corners.
    let tol_sq = near_tol_m * near_tol_m;
    for (p, is_a_end, ta_end) in [(a0, true, 0.0_f32), (a1, true, 1.0_f32)] {
        let (tb, proj, d_sq) = project_point_to_segment(p, b0, b1);
        if is_a_end && d_sq <= tol_sq {
            return Some((ta_end, tb, [(p[0] + proj[0]) * 0.5, (p[1] + proj[1]) * 0.5]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn bfs_reachable_nodes(graph: &RoadGraph, start_node: usize) -> Vec<bool> {
        let mut seen = vec![false; graph.nodes.len()];
        let mut q = VecDeque::new();
        seen[start_node] = true;
        q.push_back(start_node);
        while let Some(u) = q.pop_front() {
            for &(e_idx, fwd) in &graph.nodes[u].outgoing {
                let e = &graph.edges[e_idx];
                let v = if fwd { e.end_node } else { e.start_node };
                if !seen[v] {
                    seen[v] = true;
                    q.push_back(v);
                }
            }
        }
        seen
    }

    #[test]
    fn graph_connects_all_bay_and_river_bridges_and_excludes_frontier_trails() {
        let map = IslandMap::new();
        let graph = RoadGraph::from_map(&map);
        assert!(graph.nodes.len() > 40, "expected rich road graph nodes, got {}", graph.nodes.len());
        assert!(graph.edges.len() > 60, "expected rich road graph edges, got {}", graph.edges.len());

        // All 3 bay bridges must be represented as drivable edges and mutually reachable.
        let mut bridge_edges: [Option<usize>; 3] = [None; 3];
        for (i, e) in graph.edges.iter().enumerate() {
            if let Some(bi) = e.bridge_idx {
                bridge_edges[bi] = Some(i);
            }
        }
        for (bi, opt) in bridge_edges.iter().enumerate() {
            assert!(opt.is_some(), "missing drivable road edge for bay bridge {bi}");
        }

        let b0_node = graph.edges[bridge_edges[0].unwrap()].start_node;
        let reachable = bfs_reachable_nodes(&graph, b0_node);
        for (bi, opt) in bridge_edges.iter().enumerate() {
            let e = &graph.edges[opt.unwrap()];
            assert!(
                reachable[e.start_node] && reachable[e.end_node],
                "bay bridge {bi} is not connected to Northern Highway Bridge component"
            );
        }

        // All standalone river bridges must be represented and reachable from the main highway network.
        for (ri, rb) in map.river_bridges.iter().enumerate() {
            let rb_edge = graph
                .edges
                .iter()
                .find(|e| e.river_bridge_idx == Some(ri))
                .unwrap_or_else(|| panic!("missing drivable edge for river bridge {}", rb.slug));
            assert!(
                reachable[rb_edge.start_node] && reachable[rb_edge.end_node],
                "river bridge {} is disconnected from Northern Highway Bridge component",
                rb.slug
            );
        }

        // Every collector loop (including South Suburban coastal loop) must connect to the main component.
        let mut collector_count = 0usize;
        for (ci, col) in map.culdesac_collectors.iter().enumerate() {
            let sample = col[col.len() / 2];
            let hit = graph.find_nearest_edge(sample[0], sample[1], 0.0, 20.0);
            let Some((e_idx, _, _, _)) = hit else {
                panic!("suburban collector {ci} missing from road graph at {sample:?}");
            };
            let e = &graph.edges[e_idx];
            assert!(
                reachable[e.start_node] && reachable[e.end_node],
                "suburban collector {ci} disconnected from main highway component"
            );
            collector_count += 1;
        }
        assert_eq!(collector_count, map.culdesac_collectors.len());

        // Every paved secondary road (excluding FrontierTrail) must be present and reachable.
        let mut paved_secondary_count = 0usize;
        for (idx, road) in map.secondary_roads.iter().enumerate() {
            if map.secondary_road_kind(idx) == RoadCorridorKind::FrontierTrail {
                continue;
            }
            let sample = road[road.len() / 2];
            let Some((e_idx, _, _, _)) = graph.find_nearest_edge(sample[0], sample[1], 0.0, 20.0)
            else {
                panic!("paved secondary road {idx} missing from road graph at {sample:?}");
            };
            let e = &graph.edges[e_idx];
            assert!(
                reachable[e.start_node] && reachable[e.end_node],
                "paved secondary road {idx} disconnected from main highway component"
            );
            paved_secondary_count += 1;
        }
        assert!(paved_secondary_count > 0);

        // Every UrbanGrid and MegaGrid edge must connect to the main highway component.
        for (ei, e) in graph.edges.iter().enumerate() {
            if matches!(e.class, RoadClass::UrbanGrid | RoadClass::MegaGrid) {
                assert!(
                    reachable[e.start_node] && reachable[e.end_node],
                    "grid edge {ei} ({:?}) disconnected from main highway component",
                    e.class
                );
            }
        }

        // Canonically verify zero edges originate from `RoadCorridorKind::FrontierTrail` polylines.
        let paved_roads: Vec<&Vec<[f32; 2]>> = map
            .secondary_roads
            .iter()
            .enumerate()
            .filter(|(idx, _)| map.secondary_road_kind(*idx) != RoadCorridorKind::FrontierTrail)
            .map(|(_, r)| r)
            .collect();
        for (idx, trail) in map.secondary_roads.iter().enumerate() {
            if map.secondary_road_kind(idx) != RoadCorridorKind::FrontierTrail {
                continue;
            }
            for w in trail.windows(2) {
                let mx = (w[0][0] + w[1][0]) * 0.5;
                let mz = (w[0][1] + w[1][1]) * 0.5;
                let near_paved = paved_roads.iter().any(|r| {
                    r.windows(2)
                        .any(|rw| project_point_to_segment([mx, mz], rw[0], rw[1]).2 < 28.0 * 28.0)
                }) || map
                    .highway
                    .windows(2)
                    .any(|hw| project_point_to_segment([mx, mz], hw[0], hw[1]).2 < 28.0 * 28.0);
                if near_paved {
                    continue;
                }
                assert!(
                    graph.find_nearest_edge(mx, mz, 0.0, 12.0).is_none(),
                    "unexpected drivable edge along FrontierTrail {idx} at ({mx:.1}, {mz:.1})"
                );
            }
        }
        eprintln!(
            "ROAD_GRAPH_STATS nodes={} edges={} river_bridges={} collectors={}",
            graph.nodes.len(),
            graph.edges.len(),
            map.river_bridges.len(),
            collector_count
        );
    }

    #[test]
    fn road_surface_y_keeps_bridges_and_covered_bridge_dry() {
        let map = IslandMap::new();
        for (bi, spec) in map.bridges.iter().enumerate() {
            let (touch_s, touch_e) = bridge_touchdown_points(spec);
            for i in 0..=20 {
                let t = i as f32 / 20.0;
                let x = lerp(touch_s[0], touch_e[0], t);
                let z = lerp(touch_s[1], touch_e[1], t);
                let y = road_surface_y(&map, x, z);
                assert!(y.is_finite(), "bridge {bi} produced non-finite y");
                assert!(
                    y > SEA_LEVEL + 0.4,
                    "bridge {bi} dipped near sea level at t={t:.2}: y={y:.2}"
                );
            }
            let mid_x = (spec.start[0] + spec.end[0]) * 0.5;
            let mid_z = (spec.start[1] + spec.end[1]) * 0.5;
            let mid_y = road_surface_y(&map, mid_x, mid_z);
            let expected = IslandMap::bridge_deck_y(spec, 0.5) + BRIDGE_DECK_TOP_OFFSET_M;
            assert!(
                (mid_y - expected).abs() < 0.05,
                "bridge {bi} midpoint y={mid_y:.2} != expected deck {expected:.2}"
            );
        }

        // All standalone inland river bridges must match arched deck top and clear water.
        for rb in &map.river_bridges {
            let (touch_s, touch_e) = IslandMap::river_bridge_touchdown_points(rb);
            for i in 0..=20 {
                let t = i as f32 / 20.0;
                let x = lerp(touch_s[0], touch_e[0], t);
                let z = lerp(touch_s[1], touch_e[1], t);
                let y = road_surface_y(&map, x, z);
                assert!(y.is_finite(), "river bridge {} produced non-finite y", rb.slug);
                let (rd, rw, _) = map.river_dist(x, z);
                if rd < rw {
                    let wy = map.river_water_y(x, z);
                    assert!(
                        y > wy + 1.5,
                        "river bridge {} too close to water at t={t:.2}: y={y:.2}, wy={wy:.2}",
                        rb.slug
                    );
                }
            }
            let mid_x = (rb.start[0] + rb.end[0]) * 0.5;
            let mid_z = (rb.start[1] + rb.end[1]) * 0.5;
            let mid_y = road_surface_y(&map, mid_x, mid_z);
            let expected = IslandMap::river_bridge_deck_y(rb, 0.5) + RIVER_BRIDGE_DECK_TOP_OFFSET_M;
            assert!(
                (mid_y - expected).abs() < 0.05,
                "river bridge {} midpoint y={mid_y:.2} != expected deck {expected:.2}",
                rb.slug
            );
        }

        // Covered bridge over river_main must match dry pad elevation, clear water, and meet banks seamlessly.
        let cb = LandmarkId::CoveredBridge.spec();
        let cb_pad = map.landmark_pad_heights[LandmarkId::CoveredBridge as usize];
        let cb_y = road_surface_y(&map, cb.x, cb.z);
        let river_y = map.river_water_y(cb.x, cb.z);
        assert!(
            (cb_y - (cb_pad + COVERED_BRIDGE_DECK_TOP_LOCAL_M)).abs() < 0.02,
            "CoveredBridge deck y={cb_y:.3} != pad+deck {:.3}",
            cb_pad + COVERED_BRIDGE_DECK_TOP_LOCAL_M
        );
        assert!(
            cb_y > river_y + 2.5,
            "CoveredBridge surface {cb_y:.2} must clear river_main water {river_y:.2} generously"
        );
        for sign in [-1.0_f32, 1.0_f32] {
            let deck_edge = road_surface_y(&map, cb.x + sign * COVERED_BRIDGE_DECK_HALF_LEN_M, cb.z);
            assert!((deck_edge - cb_y).abs() < 0.02, "CoveredBridge deck edge step at sign={sign}");
            let mid_ramp = road_surface_y(&map, cb.x + sign * 27.0, cb.z);
            let exp_mid = cb_pad + 0.5 * (COVERED_BRIDGE_RAMP_FOOT_LOCAL_M + COVERED_BRIDGE_DECK_TOP_LOCAL_M);
            assert!((mid_ramp - exp_mid).abs() < 0.02, "CoveredBridge ramp mid {mid_ramp:.3} != {exp_mid:.3}");
            let ramp_toe = road_surface_y(&map, cb.x + sign * COVERED_BRIDGE_RAMP_OUTER_M, cb.z);
            let road_y = map.height(cb.x + sign * 36.2, cb.z)
                + corridor_profile(RoadCorridorKind::SecondaryPaved).surface_offset_m;
            assert!(
                (ramp_toe - road_y).abs() < 0.08,
                "CoveredBridge ramp toe {ramp_toe:.3} mismatches road {road_y:.3} at sign={sign}"
            );
        }
    }

    #[test]
    fn traffic_sim_is_deterministic_dry_finite_and_moves_smoothly_for_600_ticks() {
        let map = IslandMap::new();
        let mut sim_a = RoadTrafficSim::new(&map);
        let mut sim_b = RoadTrafficSim::new(&map);
        assert_eq!(sim_a.vehicles().len(), DEFAULT_TRAFFIC_VEHICLE_COUNT);

        // Verify all 3 bay bridges start with active traffic in both directions.
        for b_idx in 0..3 {
            let on_bridge = sim_a
                .vehicles()
                .iter()
                .filter(|v| sim_a.graph().edges[v.edge_idx].bridge_idx == Some(b_idx))
                .count();
            assert!(
                on_bridge >= 4,
                "bridge {b_idx} should start with >= 4 vehicles, got {on_bridge}"
            );
        }

        let dt = 1.0 / 60.0;
        for tick in 0..600 {
            sim_a.step(dt, &map, &[]);
            sim_b.step(dt, &map, &[]);
            for (idx, v) in sim_a.vehicles().iter().enumerate() {
                assert!(
                    v.pos.iter().all(|c| c.is_finite())
                        && v.yaw_rad.is_finite()
                        && v.pitch_rad.is_finite()
                        && v.speed_mps.is_finite(),
                    "non-finite state on vehicle {idx} at tick {tick}"
                );
                assert!(
                    v.pitch_rad.abs() <= MAX_PITCH_RAD + 1e-4,
                    "vehicle {idx} pitch out of bounds: {}",
                    v.pitch_rad
                );
                assert!(
                    v.pos[1] > SEA_LEVEL + 0.25,
                    "vehicle {idx} dipped below/into sea at tick {tick}: pos={:?}",
                    v.pos
                );
                let (rd, rw, _) = map.river_dist(v.pos[0], v.pos[2]);
                if rd < rw {
                    let wy = map.river_water_y(v.pos[0], v.pos[2]);
                    assert!(
                        v.pos[1] > wy + 0.4,
                        "vehicle {idx} wet in river at tick {tick}: y={:.2} <= river={wy:.2}",
                        v.pos[1]
                    );
                }
                for pond in &map.ponds {
                    let dx = (v.pos[0] - pond.x) / pond.rx_m;
                    let dz = (v.pos[2] - pond.z) / pond.rz_m;
                    if dx * dx + dz * dz < 1.0 {
                        assert!(
                            v.pos[1] > pond.water_y_m + 0.4,
                            "vehicle {idx} wet in pond {} at tick {tick}: y={:.2} <= pond={:.2}",
                            pond.slug,
                            v.pos[1],
                            pond.water_y_m
                        );
                    }
                }
            }
        }

        // Determinism check: identical seed produces bit-identical final poses.
        for (a, b) in sim_a.vehicles().iter().zip(sim_b.vehicles().iter()) {
            assert_eq!(a.pos, b.pos, "traffic simulation not deterministic");
            assert_eq!(a.yaw_rad, b.yaw_rad);
            assert_eq!(a.kind, b.kind);
        }

        assert!(
            sim_a.total_distance_m() > 3000.0,
            "fleet barely moved over 10s: total_distance_m={:.1}",
            sim_a.total_distance_m()
        );
    }

    #[test]
    fn following_vehicles_maintain_safe_separation_and_yield_to_obstacles() {
        let map = IslandMap::new();
        let mut sim = RoadTrafficSim::with_seed_and_count(&map, ROAD_TRAFFIC_SEED, 2);
        // Place both vehicles on the longest highway edge in the same direction.
        let longest_edge = sim
            .graph()
            .edges
            .iter()
            .enumerate()
            .filter(|(_, e)| e.class == RoadClass::Highway && e.length_m > 80.0)
            .max_by(|a, b| a.1.length_m.total_cmp(&b.1.length_m))
            .map(|(i, _)| i)
            .expect("highway edge exists");

        sim.vehicles[0].edge_idx = longest_edge;
        sim.vehicles[0].forward = true;
        sim.vehicles[0].dist_m = 45.0;
        sim.vehicles[0].speed_mps = 0.0;
        sim.vehicles[0].hijacked = true; // Stopped car acting as stationary leader? No: test non-hijacked slow leader.
        sim.vehicles[0].hijacked = false;
        sim.vehicles[0].cruise_scale = 0.25;

        sim.vehicles[1].edge_idx = longest_edge;
        sim.vehicles[1].forward = true;
        sim.vehicles[1].dist_m = 30.0;
        sim.vehicles[1].speed_mps = 16.0;
        sim.vehicles[1].cruise_scale = 1.05;

        let half_sum = (sim.vehicles[0].kind.target_dimensions_m()[2]
            + sim.vehicles[1].kind.target_dimensions_m()[2])
            * 0.5;
        for _ in 0..180 {
            sim.step(1.0 / 60.0, &map, &[]);
            if sim.vehicles[0].edge_idx == sim.vehicles[1].edge_idx
                && sim.vehicles[0].forward == sim.vehicles[1].forward
            {
                let gap = (sim.vehicles[0].dist_m - sim.vehicles[1].dist_m) - half_sum;
                assert!(gap > 1.5, "trailing car collided with leader: gap={gap:.2} m");
            }
        }

        // Obstacle yield check: place a pedestrian directly ahead of vehicle 0 and verify it brakes.
        let v0 = &sim.vehicles[0];
        let obs = [
            v0.pos[0] + v0.yaw_rad.sin() * 6.0,
            v0.pos[1],
            v0.pos[2] + v0.yaw_rad.cos() * 6.0,
        ];
        for _ in 0..90 {
            sim.step(1.0 / 60.0, &map, &[obs]);
        }
        assert!(
            sim.vehicles[0].speed_mps < 0.5,
            "vehicle failed to yield to obstacle ahead: speed={:.2}",
            sim.vehicles[0].speed_mps
        );
    }

    #[test]
    fn cached_road_heights_and_pitch_match_analytic_surface_and_step_cleanly() {
        let map = IslandMap::new();
        let mut sim = RoadTrafficSim::new(&map);

        for (ei, edge) in sim.graph().edges.iter().enumerate() {
            assert!(
                edge.surface_y_samples.len() >= 2,
                "edge {ei} missing pre-sampled surface elevations"
            );
            for frac in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
                let s = edge.length_m * frac;
                let (center_xz, _) = edge.sample_at(s);
                let exact_y = road_surface_y(&map, center_xz[0], center_xz[1]);
                let cached_y = edge.sample_cached_surface_y(s);
                assert!(
                    cached_y.is_finite() && (cached_y - exact_y).abs() < 0.45,
                    "edge {ei} ({:?}) frac={frac}: cached_y={cached_y:.3} diverged from exact_y={exact_y:.3}",
                    edge.class
                );
                let (y_fwd, pitch_fwd) = edge.sample_cached_y_and_pitch(s, true);
                let (_, pitch_rev) = edge.sample_cached_y_and_pitch(edge.length_m - s, false);
                assert!(y_fwd.is_finite() && pitch_fwd.is_finite() && pitch_rev.is_finite());
                assert!(pitch_fwd.abs() <= MAX_PITCH_RAD + 1e-5);
                assert!(
                    (pitch_fwd + pitch_rev).abs() < 1e-3,
                    "forward/reverse pitch signs should mirror cleanly: {pitch_fwd} vs {pitch_rev}"
                );
            }
        }

        // Verify dense obstacle grid stepping stays finite and fast.
        let obstacles: Vec<[f32; 3]> = (0..200)
            .map(|i| [-1500.0 + i as f32 * 15.0, 4.0, -400.0 + (i % 25) as f32 * 32.0])
            .collect();
        for _ in 0..60 {
            sim.step(1.0 / 60.0, &map, &obstacles);
        }
        for v in sim.vehicles() {
            assert!(v.pos.iter().all(|c| c.is_finite()) && v.pitch_rad.is_finite());
        }
    }
}
