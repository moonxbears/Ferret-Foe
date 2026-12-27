//! Pure-Rust (Godot-free) outdoor pedestrian path network, building interior waypoint navigation,
//! and fixed-tick deterministic pedestrian traversal simulation across all 7 island districts.
//!
//! Units: meters (`_M`), meters/second (`_MPS`), seconds (`_SECS`), radians (`_RAD`).
//! Every building interior graph routes indoor-to-outdoor transitions strictly through authored
//! doorway thresholds (`FrontWall` at `+depth * 0.5` in `builders/mod.rs`) and matches baked
//! floor, ramp, and mezzanine elevations.

use crate::physics::tuning::wrap_angle_rad;
use crate::world::builders::NpcRole;
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::networks::{BRIDGE_APPROACH_LEN_M, bridge_touchdown_points};
use crate::world::map::{
    CURB_ONLY_W_M, District, IslandMap, RAIL_BALLAST_HALF_W_M, RoadCorridorKind, SEA_LEVEL,
    SIDEWALK_SURFACE_Y_M, corridor_profile, lerp, smoothstep,
};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Fixed RNG seed ensuring reproducible outdoor pedestrian traversal across platforms and tests.
pub const PEDESTRIAN_TRAFFIC_SEED: u64 = 0x5045_4453_5452_4146;

/// Target total outdoor path-traversing pedestrians distributed across all 7 land districts.
pub const TARGET_PEDESTRIAN_COUNT: usize = 260;

/// Distance threshold (meters) within which nearby path junctions snap into shared graph nodes.
const JUNCTION_SNAP_RADIUS_M: f32 = 4.6;
const JUNCTION_MAX_DELTA_Y_M: f32 = 3.2;
const JUNCTION_HASH_CELL_M: f32 = 5.0;
const PATH_RESAMPLE_STEP_M: f32 = 14.0;
const MIN_EDGE_LEN_M: f32 = 1.2;

// Road / bridge / boardwalk geometry constants derived from canonical `map::road_spec` & `baker.rs`.
const ROAD_SURFACE_OFFSET_M: f32 = corridor_profile(RoadCorridorKind::Highway).surface_offset_m;
/// Surface offset for paved secondary approach ramps matching `map::road_spec`.
const SECONDARY_SURFACE_OFFSET_M: f32 =
    corridor_profile(RoadCorridorKind::SecondaryPaved).surface_offset_m;
const BRIDGE_DECK_HALF_THICK_M: f32 = 0.45;
/// Top asphalt offset above `IslandMap::river_bridge_deck_y` matching `river_bridge_mesh.rs`.
const RIVER_BRIDGE_DECK_TOP_OFFSET_M: f32 = 0.0;
const BRIDGE_WALKWAY_INSET_M: f32 = 1.10;
const HIGHWAY_CLEAR_M: f32 = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m() + 1.5;
const RAIL_CLEAR_M: f32 = RAIL_BALLAST_HALF_W_M + 2.05;
const RIVER_CLEAR_MARGIN_M: f32 = 2.0;
const POND_CLEAR_MARGIN_M: f32 = 2.5;
const MIN_OUTDOOR_GROUND_Y_M: f32 = 0.85;
const MIN_OUTDOOR_LAND_MASK: f32 = 0.05;
const COVERED_BRIDGE_HALF_W_M: f32 = 5.4;
const COVERED_BRIDGE_DECK_HALF_LEN_M: f32 = 18.0;
const COVERED_BRIDGE_RAMP_END_M: f32 = 36.0;
const COVERED_BRIDGE_RAMP_FOOT_TOP_Y_M: f32 = 0.10;
const COVERED_BRIDGE_DECK_TOP_Y_M: f32 = 2.15;

// Urban bayfront seawall & boardwalk constants matching `road_mesh.rs`.
const SEAWALL_WIDTH_M: f32 = 2.6;
const SEAWALL_TOP_MIN_M: f32 = 2.35;
const BOARDWALK_Z_MIN_M: f32 = 60.0;
const BOARDWALK_Z_MAX_M: f32 = 700.0;
const BOARDWALK_WIDTH_M: f32 = 5.2;
const BOARDWALK_CENTER_INLAND_M: f32 = 4.8;
const BOARDWALK_STEP_M: f32 = 14.0;
/// Fast-reject west/east bounds relative to `channel_center_x(z) - channel_half_width(z)`
/// covering the full digitized SW curve of the Urban bayfront (`-335.5..+20.8 m`).
const BOARDWALK_SHORE_WEST_MARGIN_M: f32 = 380.0;
const BOARDWALK_SHORE_EAST_MARGIN_M: f32 = 60.0;

// Sidewalk lateral offsets derived directly from canonical `corridor_profile` dimensions.
const TRAIL_OFFSET_M: f32 = 1.5;
const URBAN_GRID_SIDEWALK_OFFSET_M: f32 =
    match corridor_profile(RoadCorridorKind::UrbanGrid).sidewalk_center_offset_m() {
        Some(v) => v,
        None => 4.365,
    };
const MEGA_GRID_SIDEWALK_OFFSET_M: f32 =
    match corridor_profile(RoadCorridorKind::MegaGrid).sidewalk_center_offset_m() {
        Some(v) => v,
        None => 4.565,
    };
const COLLECTOR_SIDEWALK_OFFSET_M: f32 =
    match corridor_profile(RoadCorridorKind::Collector).sidewalk_center_offset_m() {
        Some(v) => v,
        None => 5.02,
    };
const STEM_SIDEWALK_OFFSET_M: f32 = corridor_profile(RoadCorridorKind::Stem).outer_half_w_m() + 0.75;
const BULB_WALK_EXTRA_R_M: f32 = CURB_ONLY_W_M + 0.85;

// Vehicle interaction & movement tuning.
const VEHICLE_DODGE_RADIUS_M: f32 = 4.5;
const VEHICLE_YIELD_RADIUS_M: f32 = 2.4;
const MAX_DODGE_OFFSET_M: f32 = 1.15;
const DODGE_LERP_RATE: f32 = 5.0;
const CORNER_PAUSE_MIN_SECS: f32 = 1.1;
const CORNER_PAUSE_MAX_SECS: f32 = 3.2;

// Order-mode crowd discipline multipliers (tighter lines, crisp turns, reduced corner idling).
const ORDER_MODE_DODGE_SCALE: f32 = 0.25;
const ORDER_MODE_CORNER_PAUSE_CHANCE_MULT: f32 = 0.10;
const ORDER_MODE_CORNER_PAUSE_DUR_MULT: f32 = 0.35;
const ORDER_MODE_TURN_RATE_PER_S: f32 = 14.0;
const ORDER_MODE_UNISON_CADENCE_RAD_PER_S: f32 = 6.45;
const NORMAL_TURN_RATE_PER_S: f32 = 7.0;
const NORMAL_CORNER_PAUSE_CHANCE: f32 = 0.28;

// Generation-stamped coarse spatial grid constants for O(1) vehicle proximity checks.
const VEH_GRID_CELL_M: f32 = 32.0;
const VEH_GRID_HALF_W_M: f32 = 2048.0;
const VEH_GRID_HALF_D_M: f32 = 1152.0;
const VEH_GRID_W: usize = 128;
const VEH_GRID_H: usize = 72;
const VEH_GRID_CELLS: usize = VEH_GRID_W * VEH_GRID_H;

#[inline]
fn veh_grid_coord_x(x: f32) -> usize {
    (((x + VEH_GRID_HALF_W_M) / VEH_GRID_CELL_M).floor() as isize)
        .clamp(0, (VEH_GRID_W - 1) as isize) as usize
}

#[inline]
fn veh_grid_coord_z(z: f32) -> usize {
    (((z + VEH_GRID_HALF_D_M) / VEH_GRID_CELL_M).floor() as isize)
        .clamp(0, (VEH_GRID_H - 1) as isize) as usize
}

/// O(1) piecewise-linear surface elevation along a [`PedestrianEdge`] from pre-sampled endpoints
/// and midpoint (zero 60 Hz `IslandMap::height` calls).
#[inline]
fn sample_edge_surface_y(y_a: f32, y_mid: f32, y_b: f32, frac: f32) -> f32 {
    let t = frac.clamp(0.0, 1.0);
    if t <= 0.5 {
        lerp(y_a, y_mid, t * 2.0)
    } else {
        lerp(y_mid, y_b, (t - 0.5) * 2.0)
    }
}

/// Semantic category of an outdoor pedestrian path edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathKind {
    HikingTrail,
    Sidewalk,
    BridgeWalkway,
    Boardwalk,
    NeighborhoodLoop,
    StationApron,
}

/// Single vertex in the outdoor [`PedestrianGraph`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedestrianNode {
    /// World-space `[x, y, z]` position in meters.
    pub pos: [f32; 3],
    /// Land district owning this junction (bridge spans inherit nearest endpoint district).
    pub district: District,
    /// True at plazas, bridge overlooks, or major intersections where walkers may briefly pause.
    pub is_plaza_or_corner: bool,
}

/// Undirected walkable segment connecting two [`PedestrianNode`]s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedestrianEdge {
    pub a: usize,
    pub b: usize,
    pub length_m: f32,
    /// Pre-sampled walking surface elevation (meters) at the edge midpoint for O(1) height lookup.
    pub mid_y_m: f32,
    pub kind: PathKind,
}

/// Connected outdoor pedestrian network spanning trails, sidewalks, bridges, boardwalk,
/// suburban neighborhood loops, and rail station aprons.
#[derive(Debug, Clone)]
pub struct PedestrianGraph {
    pub nodes: Vec<PedestrianNode>,
    pub edges: Vec<PedestrianEdge>,
    /// Per-node adjacency list storing `(neighbor_node_idx, edge_idx)`.
    pub adj: Vec<Vec<(usize, usize)>>,
}

/// Single navigable waypoint inside a hero landmark building or courtyard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteriorWaypoint {
    /// Landmark-local `[x, y, z]` coordinate in meters (transformed via `local_to_world`).
    pub local_pos: [f32; 3],
    /// True when this waypoint lies inside an enclosed building or covered hall.
    pub is_indoor: bool,
    /// Min/max pause duration in seconds when an NPC arrives at this browsing point.
    pub dwell_secs_range: [f32; 2],
}

/// Pure-Rust landmark-local or world-space navigation graph for building interiors & courtyards.
#[derive(Debug, Clone)]
pub struct BuildingInteriorNav {
    pub landmark: LandmarkId,
    /// Local-space waypoints (authored in landmark coordinates).
    pub waypoints: Vec<InteriorWaypoint>,
    /// World-space transformed `[x, y, z]` positions corresponding 1:1 with `waypoints`.
    pub world_positions: Vec<[f32; 3]>,
    /// Undirected navigable edges `(idx_a, idx_b)`.
    pub edges: Vec<(usize, usize)>,
    /// Per-waypoint adjacency list for O(1) neighbor selection.
    pub adj: Vec<Vec<usize>>,
}

/// Single deterministic outdoor path-traversing pedestrian agent.
#[derive(Debug, Clone)]
pub struct SimPedestrian {
    pub id: usize,
    pub role: NpcRole,
    pub district: District,
    pub from_node: usize,
    pub to_node: usize,
    pub edge_idx: usize,
    pub edge_dist_m: f32,
    pub speed_mps: f32,
    pub pause_secs: f32,
    pub pos: [f32; 3],
    pub yaw_rad: f32,
    pub dodge_offset_m: f32,
    pub total_distance_m: f32,
    /// True while ragdolled or actively panicking under `NpcWorld` override.
    pub externally_controlled: bool,
    rng_state: u64,
}

/// Pure-Rust fixed-tick outdoor pedestrian traffic simulator.
#[derive(Debug, Clone)]
pub struct PedestrianTrafficSim {
    pub graph: PedestrianGraph,
    pub pedestrians: Vec<SimPedestrian>,
    pub total_distance_m: f32,
    /// Per-district Order-mode flag indexed by `District as usize`.
    pub district_order_mode: [bool; 8],
    /// Shared unison march phase in `[0, TAU)` for disciplined Order-mode districts.
    pub unison_phase_rad: f32,
    veh_grid_head: Vec<i32>,
    veh_grid_stamp: Vec<u32>,
    veh_grid_next: Vec<i32>,
    veh_grid_gen: u32,
}

struct DistrictPedPlan {
    district: District,
    target_count: usize,
    roles: &'static [NpcRole],
}

const DISTRICT_PED_PLANS: [DistrictPedPlan; 7] = [
    DistrictPedPlan {
        district: District::Frontier,
        target_count: 28,
        roles: &[NpcRole::Hiker, NpcRole::Tourist],
    },
    DistrictPedPlan {
        district: District::Rural,
        target_count: 34,
        roles: &[NpcRole::Farmer, NpcRole::Tourist, NpcRole::Hiker],
    },
    DistrictPedPlan {
        district: District::Rurban,
        target_count: 26,
        roles: &[NpcRole::Tourist, NpcRole::Musician, NpcRole::Commuter, NpcRole::Patron],
    },
    DistrictPedPlan {
        district: District::Suburban,
        target_count: 42,
        roles: &[NpcRole::Shopper, NpcRole::Skater, NpcRole::Patron, NpcRole::Commuter],
    },
    DistrictPedPlan {
        district: District::PeriUrban,
        target_count: 24,
        roles: &[NpcRole::Commuter, NpcRole::Chef, NpcRole::Shopper, NpcRole::Tourist],
    },
    DistrictPedPlan {
        district: District::Urban,
        target_count: 60,
        roles: &[
            NpcRole::Commuter,
            NpcRole::Shopper,
            NpcRole::Musician,
            NpcRole::Fisherman,
            NpcRole::Tourist,
            NpcRole::Patron,
        ],
    },
    DistrictPedPlan {
        district: District::Megalopolis,
        target_count: 46,
        roles: &[
            NpcRole::Commuter,
            NpcRole::Tourist,
            NpcRole::MuseumGuard,
            NpcRole::Skater,
            NpcRole::Shopper,
        ],
    },
];

/// Transform a landmark-local `[x, y, z]` offset by `(origin, yaw_rad)` matching `builders::local_to_world`.
#[inline]
pub fn landmark_local_to_world(origin: [f32; 3], yaw_rad: f32, local: [f32; 3]) -> [f32; 3] {
    let (s, c) = yaw_rad.sin_cos();
    [
        origin[0] + local[0] * c + local[2] * s,
        origin[1] + local[1],
        origin[2] - local[0] * s + local[2] * c,
    ]
}

struct ArchBridgeWalkParams {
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
}

fn sample_arch_bridge_walk_surface_y(
    map: &IslandMap,
    p: ArchBridgeWalkParams,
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
    if s_m < -p.approach_len_m - 1.0 || s_m > span_len + p.approach_len_m + 1.0 {
        return None;
    }
    let lat_m = (rx * (-uz) + rz * ux).abs();
    if lat_m > p.half_width + 0.5 {
        return None;
    }
    if (0.0..=span_len).contains(&s_m) {
        let s = (s_m / span_len).clamp(0.0, 1.0);
        let deck_y = p.deck_height + p.arch_extra * (s * PI).sin();
        return Some(deck_y + p.deck_top_offset_m);
    }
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
    let ground_td = map.height(touch[0], touch[1]).max(SEA_LEVEL + 0.5);
    let top_start = ground_td + p.approach_surface_offset_m;
    let top_end = p.deck_height + p.deck_top_offset_m;
    let y = lerp(top_start, top_end, smoothstep(0.0, 1.0, t));
    Some(y.max(map.height(x, z) + p.approach_surface_offset_m))
}

/// Compute bay bridge deck or approach ramp walking elevation if `(x, z)` lies on a bay bridge.
fn sample_bay_bridge_surface_y(map: &IslandMap, x: f32, z: f32) -> Option<f32> {
    for b in &map.bridges {
        let (touch_start, touch_end) = bridge_touchdown_points(b);
        if let Some(y) = sample_arch_bridge_walk_surface_y(
            map,
            ArchBridgeWalkParams {
                start: b.start,
                end: b.end,
                deck_height: b.deck_height,
                arch_extra: b.arch_extra,
                deck_top_offset_m: BRIDGE_DECK_HALF_THICK_M,
                half_width: b.half_width,
                approach_len_m: BRIDGE_APPROACH_LEN_M,
                touch_start,
                touch_end,
                approach_surface_offset_m: ROAD_SURFACE_OFFSET_M,
            },
            x,
            z,
        ) {
            return Some(y);
        }
    }
    None
}

/// Compute standalone river bridge deck or approach ramp walking elevation if `(x, z)` lies on one.
fn sample_river_bridge_surface_y(map: &IslandMap, x: f32, z: f32) -> Option<f32> {
    for rb in &map.river_bridges {
        let (touch_start, touch_end) = IslandMap::river_bridge_touchdown_points(rb);
        let surface_off = if rb.is_highway {
            ROAD_SURFACE_OFFSET_M
        } else {
            SECONDARY_SURFACE_OFFSET_M
        };
        if let Some(y) = sample_arch_bridge_walk_surface_y(
            map,
            ArchBridgeWalkParams {
                start: rb.start,
                end: rb.end,
                deck_height: rb.deck_height,
                arch_extra: rb.arch_extra,
                deck_top_offset_m: RIVER_BRIDGE_DECK_TOP_OFFSET_M,
                half_width: rb.half_width,
                approach_len_m: rb.approach_len_m,
                touch_start,
                touch_end,
                approach_surface_offset_m: surface_off,
            },
            x,
            z,
        ) {
            return Some(y);
        }
    }
    None
}

/// Compute `CoveredBridge` timber deck or ramp elevation if `(x, z)` lies on the covered bridge.
fn sample_covered_bridge_surface_y(map: &IslandMap, x: f32, z: f32) -> Option<f32> {
    let spec = LandmarkId::CoveredBridge.spec();
    let dx = x - spec.x;
    let dz = z - spec.z;
    if dx * dx + dz * dz > (COVERED_BRIDGE_RAMP_END_M + 6.0).powi(2) {
        return None;
    }
    let (s, c) = spec.yaw.sin_cos();
    let lx = dx * c - dz * s;
    let lz = dx * s + dz * c;
    if lx.abs() > COVERED_BRIDGE_HALF_W_M || lz.abs() > COVERED_BRIDGE_RAMP_END_M {
        return None;
    }
    let pad_y = map.landmark_pad_heights[LandmarkId::CoveredBridge as usize];
    let abs_z = lz.abs();
    let local_y = if abs_z <= COVERED_BRIDGE_DECK_HALF_LEN_M {
        COVERED_BRIDGE_DECK_TOP_Y_M
    } else {
        let t = ((COVERED_BRIDGE_RAMP_END_M - abs_z)
            / (COVERED_BRIDGE_RAMP_END_M - COVERED_BRIDGE_DECK_HALF_LEN_M))
            .clamp(0.0, 1.0);
        lerp(COVERED_BRIDGE_RAMP_FOOT_TOP_Y_M, COVERED_BRIDGE_DECK_TOP_Y_M, t)
    };
    Some((pad_y + local_y).max(map.height(x, z) + ROAD_SURFACE_OFFSET_M))
}

/// Compute Urban Bayfront Boardwalk deck elevation if `(x, z)` lies on the bayfront promenade.
fn sample_boardwalk_surface_y(map: &IslandMap, x: f32, z: f32) -> Option<f32> {
    if !(BOARDWALK_Z_MIN_M - 4.0..=BOARDWALK_Z_MAX_M + 4.0).contains(&z) {
        return None;
    }
    let approx_west_shore = IslandMap::channel_center_x(z) - IslandMap::channel_half_width(z);
    if x < approx_west_shore - BOARDWALK_SHORE_WEST_MARGIN_M
        || x > approx_west_shore + BOARDWALK_SHORE_EAST_MARGIN_M
    {
        return None;
    }
    let sx = map.urban_west_channel_shore_x(z)?;
    let inner_x = sx - (SEAWALL_WIDTH_M - 0.4 + BOARDWALK_WIDTH_M + 0.8);
    let outer_x = sx + 0.6;
    if !(inner_x..=outer_x).contains(&x) {
        return None;
    }
    let h_shore = map.height(sx - 2.0, z);
    let h_inland = map.height(sx - (SEAWALL_WIDTH_M + BOARDWALK_WIDTH_M * 0.8), z);
    let top_y = h_shore
        .max(h_inland.min(h_shore + 2.5))
        .max(SEAWALL_TOP_MIN_M)
        + 0.26;
    Some(top_y.max(map.height(x, z) + ROAD_SURFACE_OFFSET_M))
}

/// Canonical outdoor walking surface elevation (meters) matching terrain, bay bridge decks/ramps,
/// standalone river bridge decks/ramps, `CoveredBridge`, and the Urban bayfront boardwalk.
pub fn pedestrian_surface_y(map: &IslandMap, x: f32, z: f32) -> f32 {
    if let Some(by) = sample_bay_bridge_surface_y(map, x, z) {
        return by;
    }
    if let Some(ry) = sample_river_bridge_surface_y(map, x, z) {
        return ry;
    }
    if let Some(cy) = sample_covered_bridge_surface_y(map, x, z) {
        return cy;
    }
    if let Some(wy) = sample_boardwalk_surface_y(map, x, z) {
        return wy;
    }
    let ground_y = map.height(x, z);
    let (clr_asph, kind) = map.road_corridor.query_asphalt_clearance(x, z, 2.5);
    let prof = corridor_profile(kind);
    if prof.sidewalk_w_m > 0.0 && clr_asph >= 0.0 && clr_asph <= prof.outer_half_w_m() - prof.asphalt_half_w_m() {
        return ground_y + prof.surface_offset_m + SIDEWALK_SURFACE_Y_M;
    }
    ground_y + ROAD_SURFACE_OFFSET_M
}

fn point_inside_span_footprint(
    start: [f32; 2],
    end: [f32; 2],
    half_width: f32,
    approach_len_m: f32,
    x: f32,
    z: f32,
    lat_pad_m: f32,
) -> bool {
    let dx = end[0] - start[0];
    let dz = end[1] - start[1];
    let span_len = dx.hypot(dz).max(1.0);
    let ux = dx / span_len;
    let uz = dz / span_len;
    let rx = x - start[0];
    let rz = z - start[1];
    let s_m = rx * ux + rz * uz;
    if s_m < -approach_len_m || s_m > span_len + approach_len_m {
        return false;
    }
    let lat_m = (rx * (-uz) + rz * ux).abs();
    lat_m < half_width + lat_pad_m
}

/// Returns true if `(x, z)` lies inside a bay or standalone river bridge deck or approach footprint.
fn is_inside_bridge_footprint(map: &IslandMap, x: f32, z: f32, lat_pad_m: f32) -> bool {
    for b in &map.bridges {
        if point_inside_span_footprint(
            b.start,
            b.end,
            b.half_width,
            BRIDGE_APPROACH_LEN_M,
            x,
            z,
            lat_pad_m,
        ) {
            return true;
        }
    }
    for rb in &map.river_bridges {
        if point_inside_span_footprint(
            rb.start,
            rb.end,
            rb.half_width,
            rb.approach_len_m,
            x,
            z,
            lat_pad_m,
        ) {
            return true;
        }
    }
    false
}

/// Returns true if `(x, z)` encroaches on any non-bridge landmark's core building footprint.
fn is_inside_landmark_core(x: f32, z: f32) -> bool {
    for spec in LANDMARKS.iter() {
        if spec.id == LandmarkId::CoveredBridge {
            continue;
        }
        let r = (spec.id.building_clear_radius_m() - 1.0).max(0.0);
        if r <= 0.0 {
            continue;
        }
        let dx = x - spec.x;
        let dz = z - spec.z;
        if dx * dx + dz * dz < r * r {
            return true;
        }
    }
    false
}

/// Check if an outdoor non-bridge, non-boardwalk point is dry, flat enough, and clear of hazards.
fn is_safe_ground_sidewalk_point(map: &IslandMap, x: f32, z: f32, check_highway: bool) -> bool {
    if map.land_mask(x, z) < MIN_OUTDOOR_LAND_MASK {
        return false;
    }
    if map.height(x, z) <= MIN_OUTDOOR_GROUND_Y_M {
        return false;
    }
    if is_inside_bridge_footprint(map, x, z, 2.5) {
        return false;
    }
    if is_inside_landmark_core(x, z) {
        return false;
    }
    let (rd, rw, _) = map.river_dist(x, z);
    if rd < rw + RIVER_CLEAR_MARGIN_M {
        return false;
    }
    for pond in &map.ponds {
        let rx = (pond.rx_m + POND_CLEAR_MARGIN_M).max(1.0);
        let rz = (pond.rz_m + POND_CLEAR_MARGIN_M).max(1.0);
        let dx = (x - pond.x) / rx;
        let dz = (z - pond.z) / rz;
        if dx * dx + dz * dz < 1.0 {
            return false;
        }
    }
    if map.rail_dist(x, z) < RAIL_CLEAR_M {
        return false;
    }
    if check_highway && map.highway_dist(x, z) < HIGHWAY_CLEAR_M {
        return false;
    }
    true
}

/// Resample a 2D polyline so consecutive points are at most `max_step_m` meters apart.
fn resample_2d(pts: &[[f32; 2]], max_step_m: f32) -> Vec<[f32; 2]> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 2);
    out.push(pts[0]);
    for w in pts.windows(2) {
        let a = w[0];
        let b = w[1];
        let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
        if dist < 0.1 {
            continue;
        }
        let steps = (dist / max_step_m).ceil().max(1.0) as usize;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            out.push([lerp(a[0], b[0], t), lerp(a[1], b[1], t)]);
        }
    }
    out
}

/// Compute a laterally offset copy of a 2D polyline (`offset_right_m > 0` shifts to right normal `(-tz, tx)`).
fn offset_polyline_2d(pts: &[[f32; 2]], offset_right_m: f32) -> Vec<[f32; 2]> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[i.saturating_sub(1)];
        let next = pts[(i + 1).min(n - 1)];
        let dx = next[0] - prev[0];
        let dz = next[1] - prev[1];
        let len = dx.hypot(dz).max(1e-4);
        let rx = -dz / len;
        let rz = dx / len;
        out.push([pts[i][0] + rx * offset_right_m, pts[i][1] + rz * offset_right_m]);
    }
    out
}

#[inline]
fn hash_cell(x: f32, z: f32) -> (i32, i32) {
    (
        (x / JUNCTION_HASH_CELL_M).floor() as i32,
        (z / JUNCTION_HASH_CELL_M).floor() as i32,
    )
}

struct GraphBuilder<'a> {
    map: &'a IslandMap,
    nodes: Vec<PedestrianNode>,
    edges: Vec<PedestrianEdge>,
    adj: Vec<Vec<(usize, usize)>>,
    spatial_hash: HashMap<(i32, i32), Vec<usize>>,
}

impl<'a> GraphBuilder<'a> {
    fn new(map: &'a IslandMap) -> Self {
        Self {
            map,
            nodes: Vec::with_capacity(4096),
            edges: Vec::with_capacity(5120),
            adj: Vec::with_capacity(4096),
            spatial_hash: HashMap::with_capacity(2048),
        }
    }

    /// O(1) expected junction snap using a 2D spatial hash grid (zero O(N^2) scans).
    fn add_or_snap_node(
        &mut self,
        x: f32,
        z: f32,
        y_override: Option<f32>,
        district_hint: Option<District>,
        is_plaza_or_corner: bool,
    ) -> usize {
        let y = y_override.unwrap_or_else(|| pedestrian_surface_y(self.map, x, z));
        let (cx, cz) = hash_cell(x, z);
        let snap_sq = JUNCTION_SNAP_RADIUS_M * JUNCTION_SNAP_RADIUS_M;
        let mut best: Option<(usize, f32)> = None;

        for dz in -1..=1 {
            for dx in -1..=1 {
                let Some(bucket) = self.spatial_hash.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for &idx in bucket {
                    let n = &self.nodes[idx];
                    if (n.pos[1] - y).abs() > JUNCTION_MAX_DELTA_Y_M {
                        continue;
                    }
                    let ddx = n.pos[0] - x;
                    let ddz = n.pos[2] - z;
                    let d_sq = ddx * ddx + ddz * ddz;
                    if d_sq <= snap_sq && best.is_none_or(|(_, bd)| d_sq < bd) {
                        best = Some((idx, d_sq));
                    }
                }
            }
        }

        if let Some((idx, _)) = best {
            if is_plaza_or_corner {
                self.nodes[idx].is_plaza_or_corner = true;
            }
            return idx;
        }

        let mut district = self.map.district_at(x, z);
        if district == District::Ocean {
            district = district_hint.unwrap_or(District::Urban);
        }
        let idx = self.nodes.len();
        self.nodes.push(PedestrianNode {
            pos: [x, y, z],
            district,
            is_plaza_or_corner,
        });
        self.adj.push(Vec::new());
        self.spatial_hash.entry((cx, cz)).or_default().push(idx);
        idx
    }

    fn add_edge(&mut self, a: usize, b: usize, kind: PathKind) {
        if a == b {
            return;
        }
        if self.adj[a].iter().any(|&(nbr, _)| nbr == b) {
            return;
        }
        let pa = self.nodes[a].pos;
        let pb = self.nodes[b].pos;
        let dx = pb[0] - pa[0];
        let dy = pb[1] - pa[1];
        let dz = pb[2] - pa[2];
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if !len.is_finite() || len < MIN_EDGE_LEN_M {
            return;
        }
        let mid_y_m = pedestrian_surface_y(self.map, (pa[0] + pb[0]) * 0.5, (pa[2] + pb[2]) * 0.5);
        let eidx = self.edges.len();
        self.edges.push(PedestrianEdge {
            a,
            b,
            length_m: len,
            mid_y_m,
            kind,
        });
        self.adj[a].push((b, eidx));
        self.adj[b].push((a, eidx));
    }

    fn add_filtered_polyline(
        &mut self,
        pts: &[[f32; 2]],
        kind: PathKind,
        check_highway: bool,
        closed: bool,
        mark_ends_corner: bool,
    ) {
        let resampled = resample_2d(pts, PATH_RESAMPLE_STEP_M);
        let mut prev_node: Option<usize> = None;
        let mut first_node: Option<usize> = None;
        let last_idx = resampled.len().saturating_sub(1);

        for (i, p) in resampled.iter().enumerate() {
            if !is_safe_ground_sidewalk_point(self.map, p[0], p[1], check_highway) {
                prev_node = None;
                continue;
            }
            let is_corner = mark_ends_corner && (i == 0 || i == last_idx);
            let nid = self.add_or_snap_node(p[0], p[1], None, None, is_corner);
            if first_node.is_none() {
                first_node = Some(nid);
            }
            if let Some(prev) = prev_node {
                let pa = self.nodes[prev].pos;
                let pb = self.nodes[nid].pos;
                let mx = (pa[0] + pb[0]) * 0.5;
                let mz = (pa[2] + pb[2]) * 0.5;
                if is_safe_ground_sidewalk_point(self.map, mx, mz, check_highway) {
                    self.add_edge(prev, nid, kind);
                }
            }
            prev_node = Some(nid);
        }

        if closed
            && let (Some(first), Some(last)) = (first_node, prev_node)
            && first != last
        {
            let pa = self.nodes[last].pos;
            let pb = self.nodes[first].pos;
            let dist = (pb[0] - pa[0]).hypot(pb[2] - pa[2]);
            let mx = (pa[0] + pb[0]) * 0.5;
            let mz = (pa[2] + pb[2]) * 0.5;
            if dist <= PATH_RESAMPLE_STEP_M * 1.8
                && is_safe_ground_sidewalk_point(self.map, mx, mz, check_highway)
            {
                self.add_edge(last, first, kind);
            }
        }
    }

    fn add_arch_bridge_walkways(
        &mut self,
        start: [f32; 2],
        end: [f32; 2],
        half_width: f32,
        approach_len_m: f32,
    ) {
        let dx = end[0] - start[0];
        let dz = end[1] - start[1];
        let span_len = dx.hypot(dz).max(1.0);
        let ux = dx / span_len;
        let uz = dz / span_len;
        let rx = -uz;
        let rz = ux;
        let walk_lat = (half_width - BRIDGE_WALKWAY_INSET_M).max(2.0);
        let total_len = span_len + approach_len_m * 2.0;
        let steps = (total_len / PATH_RESAMPLE_STEP_M).ceil().max(6.0) as usize;
        let start_dist = self.map.district_at(start[0], start[1]);
        let end_dist = self.map.district_at(end[0], end[1]);

        for side in [-1.0_f32, 1.0_f32] {
            let mut prev: Option<usize> = None;
            for i in 0..=steps {
                let frac = i as f32 / steps as f32;
                let s_m = -approach_len_m + frac * total_len;
                let x = start[0] + ux * s_m + rx * side * walk_lat;
                let z = start[1] + uz * s_m + rz * side * walk_lat;
                let y = pedestrian_surface_y(self.map, x, z);
                let hint = if frac < 0.5 { start_dist } else { end_dist };
                let is_overlook = i == 0 || i == steps || i == steps / 2;
                let nid = self.add_or_snap_node(x, z, Some(y), Some(hint), is_overlook);
                if let Some(p) = prev {
                    self.add_edge(p, nid, PathKind::BridgeWalkway);
                }
                prev = Some(nid);
            }
        }
    }

    fn add_bridge_walkways(&mut self) {
        for b in &self.map.bridges {
            self.add_arch_bridge_walkways(b.start, b.end, b.half_width, BRIDGE_APPROACH_LEN_M);
        }
    }

    fn add_river_bridge_walkways(&mut self) {
        for rb in &self.map.river_bridges {
            self.add_arch_bridge_walkways(rb.start, rb.end, rb.half_width, rb.approach_len_m);
        }
    }

    fn add_covered_bridge_walkway(&mut self) {
        let spec = LandmarkId::CoveredBridge.spec();
        let origin = [spec.x, 0.0, spec.z];
        let zs = [-37.0_f32, -30.0, -24.0, -18.0, -9.0, 0.0, 9.0, 18.0, 24.0, 30.0, 37.0];
        for side_x in [-3.8_f32, 3.8_f32] {
            let mut prev: Option<usize> = None;
            for (i, &lz) in zs.iter().enumerate() {
                let w = landmark_local_to_world(origin, spec.yaw, [side_x, 0.0, lz]);
                let y = pedestrian_surface_y(self.map, w[0], w[2]);
                let nid = self.add_or_snap_node(
                    w[0],
                    w[2],
                    Some(y),
                    Some(District::Rural),
                    i == 0 || i + 1 == zs.len(),
                );
                if let Some(p) = prev {
                    self.add_edge(p, nid, PathKind::BridgeWalkway);
                }
                prev = Some(nid);
            }
        }
    }

    fn add_urban_boardwalk(&mut self) {
        let mut prev: Option<usize> = None;
        let mut z = BOARDWALK_Z_MIN_M;
        while z <= BOARDWALK_Z_MAX_M {
            if let Some(sx) = self.map.urban_west_channel_shore_x(z) {
                let bx = sx - BOARDWALK_CENTER_INLAND_M;
                if is_inside_bridge_footprint(self.map, bx, z, 2.0) || is_inside_landmark_core(bx, z)
                {
                    prev = None;
                } else {
                    let y = pedestrian_surface_y(self.map, bx, z);
                    let is_node_spot = ((z - BOARDWALK_Z_MIN_M) as i32) % 84 == 0;
                    let nid =
                        self.add_or_snap_node(bx, z, Some(y), Some(District::Urban), is_node_spot);
                    if let Some(p) = prev {
                        let pa = self.nodes[p].pos;
                        if (bx - pa[0]).hypot(z - pa[2]) <= BOARDWALK_STEP_M * 2.5 {
                            self.add_edge(p, nid, PathKind::Boardwalk);
                        }
                    }
                    prev = Some(nid);
                }
            } else {
                prev = None;
            }
            z += BOARDWALK_STEP_M;
        }
    }

    fn add_suburban_neighborhood_loops(&mut self) {
        // Circular walkways around every cul-de-sac turnaround bulb.
        const BULB_SEGS: usize = 10;
        for bulb in &self.map.culdesac_bulbs {
            let r = bulb.radius_m + BULB_WALK_EXTRA_R_M;
            let mut ring = Vec::with_capacity(BULB_SEGS);
            for k in 0..BULB_SEGS {
                let ang = (k as f32 / BULB_SEGS as f32) * TAU;
                ring.push([bulb.x + ang.cos() * r, bulb.z + ang.sin() * r]);
            }
            self.add_filtered_polyline(&ring, PathKind::NeighborhoodLoop, true, true, false);
        }

        // Front-yard & driveway walkway segments linking suburban cul-de-sac lots.
        for (i, lot) in self.map.culdesac_lots.iter().enumerate() {
            if i % 2 != 0 {
                continue;
            }
            let (sy, cy) = lot.yaw_rad.sin_cos();
            let fx = lot.x + sy * 6.8;
            let fz = lot.z + cy * 6.8;
            let rx = cy;
            let rz = -sy;
            let p0 = [fx - rx * 5.0, fz - rz * 5.0];
            let p1 = [fx, fz];
            let p2 = [fx + rx * 5.0, fz + rz * 5.0];
            self.add_filtered_polyline(&[p0, p1, p2], PathKind::NeighborhoodLoop, true, false, false);
        }
    }

    fn add_station_aprons(&mut self) {
        for st in &self.map.stations {
            let (_, dir) = self.map.sample_rail_loop(st.loop_id, st.t);
            let tx = dir[0];
            let tz = dir[1];
            let rx = -tz;
            let rz = tx;

            // Pick the outward side (clearer of rail track & inland).
            let mut chosen_side = None;
            for side in [1.0_f32, -1.0_f32] {
                let cx = st.x + rx * side * 7.8;
                let cz = st.z + rz * side * 7.8;
                if is_safe_ground_sidewalk_point(self.map, cx, cz, true) {
                    chosen_side = Some(side);
                    break;
                }
            }
            let Some(side) = chosen_side else {
                continue;
            };
            let cx = st.x + rx * side * 7.8;
            let cz = st.z + rz * side * 7.8;
            let pts = [
                [cx - tx * 12.0, cz - tz * 12.0],
                [cx, cz],
                [cx + tx * 12.0, cz + tz * 12.0],
            ];
            self.add_filtered_polyline(&pts, PathKind::StationApron, true, false, true);
        }
    }

    fn add_district_promenade_verges(&mut self) {
        // Peri-Urban arterial frontage walkway (safely offset west of the highway spine).
        let mut peri_west = Vec::new();
        let hw = resample_2d(&self.map.highway, PATH_RESAMPLE_STEP_M);
        let hw_offset = offset_polyline_2d(&hw, -(HIGHWAY_CLEAR_M + 2.2));
        for p in hw_offset {
            let d = self.map.district_at(p[0], p[1]);
            if matches!(d, District::PeriUrban | District::Rural | District::Rurban) {
                peri_west.push(p);
            } else if peri_west.len() >= 2 {
                self.add_filtered_polyline(&peri_west, PathKind::Sidewalk, true, false, true);
                peri_west.clear();
            } else {
                peri_west.clear();
            }
        }
        if peri_west.len() >= 2 {
            self.add_filtered_polyline(&peri_west, PathKind::Sidewalk, true, false, true);
        }

        // AppleOrchardMarket scenic Rural perimeter lane connecting start orchard to RuralOrchardLane.
        let orch = LandmarkId::AppleOrchardMarket.spec();
        let orch_r = orch.id.building_clear_radius_m() + 2.5;
        let mut orch_ring = Vec::with_capacity(14);
        for k in 0..14 {
            let ang = (k as f32 / 14.0) * TAU;
            orch_ring.push([orch.x + ang.cos() * orch_r, orch.z + ang.sin() * orch_r]);
        }
        self.add_filtered_polyline(&orch_ring, PathKind::Sidewalk, true, true, true);
    }

    fn finish(self) -> PedestrianGraph {
        PedestrianGraph {
            nodes: self.nodes,
            edges: self.edges,
            adj: self.adj,
        }
    }
}

impl PedestrianGraph {
    /// Build the complete outdoor pedestrian path graph from `IslandMap` using O(N) spatial snapping.
    pub fn build(map: &IslandMap) -> Self {
        let mut gb = GraphBuilder::new(map);

        // 1. Frontier & wilderness hiking trails (`FrontierTrail`).
        // 2. Paved secondary road sidewalks aligned to canonical curb/brick sidewalk center offsets.
        for (idx, road) in map.secondary_roads.iter().enumerate() {
            let kind = map.secondary_road_kind(idx);
            if kind == RoadCorridorKind::FrontierTrail {
                let off = offset_polyline_2d(road, TRAIL_OFFSET_M);
                gb.add_filtered_polyline(&off, PathKind::HikingTrail, true, false, true);
                continue;
            }
            let prof = corridor_profile(kind);
            let sw_off = prof
                .sidewalk_center_offset_m()
                .unwrap_or(prof.outer_half_w_m() + 0.85);
            for side in [-1.0_f32, 1.0_f32] {
                let off = offset_polyline_2d(road, side * sw_off);
                gb.add_filtered_polyline(&off, PathKind::Sidewalk, true, false, true);
            }
        }

        // 3. Urban rotated street-grid sidewalks.
        for street in &map.urban_grid_roads {
            for side in [-1.0_f32, 1.0_f32] {
                let off = offset_polyline_2d(street, side * URBAN_GRID_SIDEWALK_OFFSET_M);
                gb.add_filtered_polyline(&off, PathKind::Sidewalk, true, false, true);
            }
        }

        // 4. Megalopolis rotated street-grid sidewalks.
        for street in &map.mega_grid_roads {
            for side in [-1.0_f32, 1.0_f32] {
                let off = offset_polyline_2d(street, side * MEGA_GRID_SIDEWALK_OFFSET_M);
                gb.add_filtered_polyline(&off, PathKind::Sidewalk, true, false, true);
            }
        }

        // 5. Suburban cul-de-sac collector & stem sidewalks + bulb & front-yard loops.
        for col in &map.culdesac_collectors {
            for side in [-1.0_f32, 1.0_f32] {
                let off = offset_polyline_2d(col, side * COLLECTOR_SIDEWALK_OFFSET_M);
                gb.add_filtered_polyline(&off, PathKind::Sidewalk, true, false, true);
            }
        }
        for stem in &map.culdesac_stems {
            let off = offset_polyline_2d(stem, STEM_SIDEWALK_OFFSET_M);
            gb.add_filtered_polyline(&off, PathKind::Sidewalk, true, false, false);
        }
        gb.add_suburban_neighborhood_loops();

        // 6. Bay bridges, standalone river bridges, CoveredBridge, Urban Bayfront Boardwalk, rail station aprons & verges.
        gb.add_bridge_walkways();
        gb.add_river_bridge_walkways();
        gb.add_covered_bridge_walkway();
        gb.add_urban_boardwalk();
        gb.add_station_aprons();
        gb.add_district_promenade_verges();

        gb.finish()
    }
}

#[inline]
fn wp(x: f32, y: f32, z: f32, is_indoor: bool, dwell_min: f32, dwell_max: f32) -> InteriorWaypoint {
    InteriorWaypoint {
        local_pos: [x, y, z],
        is_indoor,
        dwell_secs_range: [dwell_min, dwell_max],
    }
}

/// Build an undirected `BuildingInteriorNav` in world space for `landmark` at `(origin, yaw_rad)`.
pub fn building_interior_nav(
    landmark: LandmarkId,
    origin: [f32; 3],
    yaw_rad: f32,
) -> BuildingInteriorNav {
    let (waypoints, edges) = local_interior_layout(landmark);
    let n = waypoints.len();
    let mut world_positions = Vec::with_capacity(n);
    for w in &waypoints {
        world_positions.push(landmark_local_to_world(origin, yaw_rad, w.local_pos));
    }
    let mut adj = vec![Vec::new(); n];
    for &(a, b) in &edges {
        if a < n && b < n && a != b {
            if !adj[a].contains(&b) {
                adj[a].push(b);
            }
            if !adj[b].contains(&a) {
                adj[b].push(a);
            }
        }
    }
    BuildingInteriorNav {
        landmark,
        waypoints,
        world_positions,
        edges,
        adj,
    }
}

impl BuildingInteriorNav {
    /// Return the index of the waypoint nearest to `world_pos` in 3D.
    pub fn nearest_waypoint(&self, world_pos: [f32; 3]) -> usize {
        let mut best_idx = 0;
        let mut best_sq = f32::MAX;
        for (i, p) in self.world_positions.iter().enumerate() {
            let dx = p[0] - world_pos[0];
            let dy = p[1] - world_pos[1];
            let dz = p[2] - world_pos[2];
            let d_sq = dx * dx + dy * dy + dz * dz;
            if d_sq < best_sq {
                best_sq = d_sq;
                best_idx = i;
            }
        }
        best_idx
    }
}

/// Authored landmark-local waypoint graphs matching every building's true geometry & doorways.
fn local_interior_layout(id: LandmarkId) -> (Vec<InteriorWaypoint>, Vec<(usize, usize)>) {
    match id {
        LandmarkId::AppleOrchardMarket => {
            // MarketStand: origin=(-9,0,-7), 12x9, doorway at (-9, 0.24, -2.5).
            // Fence gate at x=4, z=11; apple trees at (8/15/22, -10/-2) & (10/18, 7).
            let wps = vec![
                wp(-13.0, 0.24, -9.2, true, 1.8, 4.2),  // 0: stand back-west
                wp(-5.2, 0.24, -9.2, true, 1.8, 4.2),   // 1: stand back-east
                wp(-9.0, 0.24, -6.8, true, 1.5, 3.6),   // 2: stand center counter
                wp(-9.0, 0.24, -4.2, true, 0.3, 0.9),   // 3: stand vestibule
                wp(-9.0, 0.24, -2.5, true, 0.0, 0.2),   // 4: doorway threshold (+Z)
                wp(-9.0, 0.12, -0.3, false, 1.2, 2.8),  // 5: front porch under awning
                wp(-13.5, 0.12, 1.2, false, 1.0, 2.5),  // 6: porch west cider side
                wp(-4.2, 0.12, 1.4, false, 1.0, 2.6),   // 7: porch east
                wp(2.5, 0.08, 3.0, false, 0.8, 2.0),    // 8: courtyard hub
                wp(11.5, 0.08, 2.5, false, 1.5, 3.5),   // 9: orchard aisle west-south
                wp(18.5, 0.08, 2.5, false, 1.5, 3.5),   // 10: orchard aisle east-south
                wp(11.5, 0.08, -6.0, false, 1.8, 4.0),  // 11: orchard aisle west-north
                wp(18.5, 0.08, -6.0, false, 1.8, 4.0),  // 12: orchard aisle east-north
                wp(4.0, 0.08, 11.0, false, 0.0, 0.3),   // 13: fence gate
                wp(-5.5, 0.08, 15.5, false, 1.4, 3.2),  // 14: south yard west
                wp(4.0, 0.08, 15.5, false, 1.2, 2.8),   // 15: south yard center
                wp(13.5, 0.08, 15.5, false, 1.4, 3.2),  // 16: south yard east
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (4, 5),
                (5, 6), (5, 7), (6, 7), (7, 8),
                (8, 9), (9, 10), (9, 11), (10, 12), (11, 12),
                (8, 13), (13, 15), (14, 15), (15, 16),
            ];
            (wps, edges)
        }
        LandmarkId::CityArtMuseum => {
            // GalleryFloor 28x22 (y=0.28), open front bays at x=0 (±2 mullions), columns at ±6.2/±10 x (-7.6, 2.2),
            // MezzanineRamp (-11.5, 0.28, 7.8) -> (-11.5, 4.5, 0.6), MezzanineDeck (-9.5, 4.70, -5.0).
            let wps = vec![
                wp(0.0, 0.12, 14.5, false, 1.0, 2.5),   // 0: exterior plaza entry
                wp(0.0, 0.28, 11.0, true, 0.0, 0.2),    // 1: center front entrance threshold
                wp(0.0, 0.28, 7.5, true, 0.8, 2.0),     // 2: main foyer
                wp(4.0, 0.28, 6.2, true, 1.5, 3.5),     // 3: east-south gallery
                wp(8.2, 0.28, 6.2, true, 1.5, 3.5),     // 4: east glass case view
                wp(11.8, 0.28, 4.2, true, 1.2, 3.0),    // 5: east aisle south
                wp(11.8, 0.28, -2.5, true, 1.5, 3.5),   // 6: east aisle mid
                wp(8.2, 0.28, -8.5, true, 2.2, 4.8),    // 7: back painting east
                wp(3.0, 0.28, -8.5, true, 2.2, 4.8),    // 8: back painting center-east
                wp(-3.0, 0.28, -8.5, true, 2.2, 4.8),   // 9: back painting center-west
                wp(-3.4, 0.28, -4.4, true, 1.6, 3.8),   // 10: bust gallery north-west
                wp(3.4, 0.28, -4.4, true, 1.6, 3.8),    // 11: bust gallery north-east
                wp(0.0, 0.28, 4.0, true, 1.8, 3.8),     // 12: central bust viewing
                wp(-4.0, 0.28, 5.8, true, 1.5, 3.5),    // 13: west-south gallery
                wp(-8.2, 0.28, 7.8, true, 0.4, 1.0),    // 14: ramp approach
                wp(-11.5, 0.28, 7.8, true, 0.0, 0.2),   // 15: MezzanineRamp bottom
                wp(-11.5, 2.50, 4.2, true, 0.0, 0.1),   // 16: MezzanineRamp mid
                wp(-11.5, 4.70, 0.6, true, 0.2, 0.6),   // 17: MezzanineRamp top
                wp(-11.5, 4.70, -3.6, true, 1.8, 4.2),  // 18: MezzanineDeck west-mid
                wp(-11.5, 4.70, -8.2, true, 2.0, 4.5),  // 19: MezzanineDeck NW
                wp(-7.4, 4.70, -8.2, true, 2.2, 4.8),   // 20: MezzanineDeck balcony north
                wp(-7.4, 4.70, -2.5, true, 2.2, 4.8),   // 21: MezzanineDeck balcony overlook
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (2, 12), (2, 13),
                (3, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9),
                (8, 11), (9, 10), (10, 11), (3, 12), (12, 13),
                (13, 14), (14, 15), (15, 16), (16, 17),
                (17, 18), (18, 19), (19, 20), (20, 21), (21, 17),
            ];
            (wps, edges)
        }
        LandmarkId::RedBarnWindmill => {
            // BarnHall (0,0,0) 16x20, door at (0, 0.24, 10.0), HayLoftRamp (5.2,0.2,5.5)->(5.2,4.8,-1.0),
            // HayLoftFloor (0, 4.98, -5.0). Fence gate at x=0, z=14.
            let wps = vec![
                wp(-4.5, 0.08, 17.0, false, 1.2, 3.0), // 0: barnyard west
                wp(4.5, 0.08, 17.0, false, 1.2, 3.0),  // 1: barnyard east
                wp(0.0, 0.08, 14.0, false, 0.2, 0.6),  // 2: fence gate
                wp(0.0, 0.08, 11.8, false, 0.2, 0.5),  // 3: barn apron
                wp(0.0, 0.24, 10.0, true, 0.0, 0.2),   // 4: barn doorway
                wp(0.0, 0.24, 6.2, true, 1.0, 2.5),    // 5: barn foyer
                wp(-5.0, 0.24, 4.0, true, 1.5, 3.2),   // 6: west stall
                wp(-5.0, 0.24, -4.0, true, 1.5, 3.2),  // 7: back-west floor
                wp(1.5, 0.24, -4.0, true, 1.5, 3.2),   // 8: back-center floor
                wp(5.2, 0.24, 5.5, true, 0.0, 0.2),    // 9: HayLoftRamp bottom
                wp(5.2, 2.60, 2.25, true, 0.0, 0.1),   // 10: HayLoftRamp mid
                wp(5.2, 4.98, -1.0, true, 0.2, 0.6),   // 11: HayLoftRamp top
                wp(5.2, 4.98, -5.8, true, 1.8, 3.8),   // 12: HayLoft east
                wp(0.0, 4.98, -6.5, true, 1.8, 3.8),   // 13: HayLoft center
                wp(-5.0, 4.98, -5.8, true, 1.8, 3.8),  // 14: HayLoft west
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (4, 5),
                (5, 6), (6, 7), (7, 8), (8, 5),
                (5, 9), (9, 10), (10, 11), (11, 12), (12, 13), (13, 14), (14, 11),
            ];
            (wps, edges)
        }
        LandmarkId::FireLookout => {
            // StairFlight1 (-4.5,0.2,6)->(4.5,5.5,6), StairFlight2 (4.5,5.5,4.2)->(-4.5,11,4.2),
            // LookoutCab (0,11,0) 7.6x7.6 door at (0, 11.24, 3.8).
            let wps = vec![
                wp(-4.5, 0.08, 10.5, false, 1.2, 3.0),  // 0: base yard west
                wp(4.5, 0.08, 10.5, false, 1.2, 3.0),   // 1: base yard east
                wp(-4.5, 0.25, 6.0, false, 0.2, 0.6),   // 2: stair1 bottom
                wp(4.5, 5.65, 6.0, false, 0.2, 0.5),    // 3: stair1 top
                wp(4.5, 5.65, 4.2, false, 0.1, 0.3),    // 4: stair2 bottom
                wp(-4.5, 11.15, 4.2, false, 0.4, 1.0),  // 5: deck landing
                wp(0.0, 11.15, 4.2, false, 1.2, 3.0),   // 6: observation deck front
                wp(0.0, 11.24, 3.8, true, 0.0, 0.2),    // 7: cab doorway
                wp(0.0, 11.24, 0.8, true, 1.6, 3.6),    // 8: cab center
                wp(-2.0, 11.24, -1.8, true, 1.6, 3.6),  // 9: cab NW
                wp(2.0, 11.24, -1.8, true, 1.6, 3.6),   // 10: cab NE
            ];
            let edges = vec![
                (0, 1), (0, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (8, 10), (9, 10),
            ];
            (wps, edges)
        }
        LandmarkId::PineRidgeCampground => {
            // CabinNorth (0,0,-15) yaw=0 door (0,0.24,-11.8); CabinWest (-12,0,-8) yaw=0.6; CabinEast (12,0,-8) yaw=-0.6.
            let cw_door = landmark_local_to_world([-12.0, 0.0, -8.0], 0.6, [0.0, 0.24, 3.2]);
            let cw_out = landmark_local_to_world([-12.0, 0.0, -8.0], 0.6, [0.0, 0.08, 5.2]);
            let ce_door = landmark_local_to_world([12.0, 0.0, -8.0], -0.6, [0.0, 0.24, 3.2]);
            let ce_out = landmark_local_to_world([12.0, 0.0, -8.0], -0.6, [0.0, 0.08, 5.2]);
            let wps = vec![
                wp(0.0, 0.08, 5.2, false, 1.4, 3.2),              // 0: campfire south
                wp(-5.0, 0.08, 1.5, false, 1.4, 3.2),             // 1: campfire west
                wp(0.0, 0.08, -5.2, false, 1.2, 2.8),             // 2: campfire north
                wp(5.0, 0.08, 1.5, false, 1.4, 3.2),              // 3: campfire east
                wp(0.0, 0.08, -9.2, false, 0.3, 0.8),             // 4: CabinNorth apron
                wp(0.0, 0.24, -11.8, true, 0.0, 0.2),             // 5: CabinNorth door
                wp(0.0, 0.24, -15.0, true, 1.8, 4.0),             // 6: CabinNorth interior
                wp(cw_out[0], cw_out[1], cw_out[2], false, 0.4, 1.0),   // 7: CabinWest apron
                wp(cw_door[0], cw_door[1], cw_door[2], true, 0.0, 0.2), // 8: CabinWest door
                wp(-12.0, 0.24, -8.0, true, 1.8, 4.0),            // 9: CabinWest interior
                wp(ce_out[0], ce_out[1], ce_out[2], false, 0.4, 1.0),   // 10: CabinEast apron
                wp(ce_door[0], ce_door[1], ce_door[2], true, 0.0, 0.2), // 11: CabinEast door
                wp(12.0, 0.24, -8.0, true, 1.8, 4.0),             // 12: CabinEast interior
                wp(0.0, 0.08, 11.5, false, 1.2, 2.8),             // 13: campground entry
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (3, 0), (0, 13),
                (2, 4), (4, 5), (5, 6),
                (1, 7), (7, 8), (8, 9),
                (3, 10), (10, 11), (11, 12),
            ];
            (wps, edges)
        }
        LandmarkId::WildernessLodge => {
            // LodgeHall (0,0,0) 16x14, door (0,0.24,7.0), Chimney (0,3.2,-5.8), FrontPorch (0,0.40,9.0).
            let wps = vec![
                wp(-4.5, 0.08, 13.5, false, 1.2, 3.0), // 0: yard west
                wp(4.5, 0.08, 13.5, false, 1.2, 3.0),  // 1: yard east
                wp(0.0, 0.40, 11.0, false, 0.2, 0.6),  // 2: porch steps
                wp(-5.0, 0.40, 9.0, false, 1.4, 3.2),  // 3: porch west
                wp(5.0, 0.40, 9.0, false, 1.4, 3.2),   // 4: porch east
                wp(0.0, 0.40, 8.8, false, 0.2, 0.6),   // 5: porch front door
                wp(0.0, 0.28, 7.0, true, 0.0, 0.2),    // 6: lodge doorway
                wp(0.0, 0.24, 4.5, true, 1.0, 2.5),    // 7: lodge lobby
                wp(-5.2, 0.24, 2.0, true, 1.6, 3.8),   // 8: west lounge
                wp(5.2, 0.24, 2.0, true, 1.6, 3.8),    // 9: east lounge
                wp(-5.2, 0.24, -2.5, true, 1.6, 3.8),  // 10: NW lounge
                wp(5.2, 0.24, -2.5, true, 1.6, 3.8),   // 11: NE lounge
                wp(0.0, 0.24, -3.2, true, 2.0, 4.5),   // 12: fireplace hearth
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 5), (3, 5), (4, 5),
                (5, 6), (6, 7), (7, 8), (7, 9), (8, 10), (9, 11), (10, 12), (11, 12),
            ];
            (wps, edges)
        }
        LandmarkId::HistoricCaveMine => {
            // MineTunnel (0,0,-6) 12x22, door (0,0.24,5.0), rails x=±0.75.
            let wps = vec![
                wp(-5.0, 0.08, 13.0, false, 1.2, 3.0), // 0: yard west
                wp(5.0, 0.08, 13.0, false, 1.2, 3.0),  // 1: yard east
                wp(0.0, 0.08, 9.5, false, 0.6, 1.5),   // 2: mine portal apron
                wp(0.0, 0.24, 5.2, true, 0.0, 0.2),    // 3: portal doorway
                wp(2.2, 0.24, 2.0, true, 1.0, 2.4),    // 4: tunnel east front
                wp(2.2, 0.24, -5.0, true, 1.5, 3.5),   // 5: tunnel east mid
                wp(2.2, 0.24, -12.0, true, 1.8, 4.0),  // 6: tunnel east deep
                wp(-2.2, 0.24, -12.0, true, 1.8, 4.0), // 7: tunnel west deep
                wp(-2.2, 0.24, -5.0, true, 1.5, 3.5),  // 8: tunnel west mid
                wp(-2.2, 0.24, 2.0, true, 1.0, 2.4),   // 9: tunnel west front
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (3, 9),
                (4, 5), (5, 6), (6, 7), (7, 8), (8, 9),
            ];
            (wps, edges)
        }
        LandmarkId::ScenicFallsViewpoint => {
            let wps = vec![
                wp(-5.5, 0.80, -3.5, false, 2.0, 4.5), // 0: deck NW overlook
                wp(0.0, 0.80, -4.2, false, 2.2, 5.0),  // 1: deck center overlook
                wp(5.5, 0.80, -3.5, false, 2.0, 4.5),  // 2: deck NE overlook
                wp(5.5, 0.80, 3.5, false, 1.2, 3.0),   // 3: deck SE
                wp(0.0, 0.80, 3.8, false, 1.2, 3.0),   // 4: deck south
                wp(-5.5, 0.80, 3.5, false, 1.2, 3.0),  // 5: deck SW
            ];
            let edges = vec![(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0), (1, 4)];
            (wps, edges)
        }
        LandmarkId::TimberMill => {
            // SawmillHall (-4,0,-5) 16x12 door (-4,0.24,1.0); LogChuteRamp (9,0.25,11)->(9,5.32,-5)->(9,5.32,-8).
            let wps = vec![
                wp(-4.0, 0.08, 11.5, false, 1.2, 2.8), // 0: yard south
                wp(3.5, 0.08, 11.5, false, 1.2, 2.8),  // 1: yard east
                wp(-4.0, 0.08, 4.0, false, 0.4, 1.0),  // 2: sawmill apron
                wp(-4.0, 0.24, 1.0, true, 0.0, 0.2),   // 3: sawmill doorway
                wp(-4.0, 0.24, -2.2, true, 1.0, 2.4),  // 4: sawmill center
                wp(-9.5, 0.24, -3.2, true, 1.5, 3.4),  // 5: sawmill west
                wp(-9.5, 0.24, -8.5, true, 1.5, 3.4),  // 6: sawmill NW
                wp(1.2, 0.24, -8.5, true, 1.5, 3.4),   // 7: sawmill NE
                wp(1.2, 0.24, -3.2, true, 1.5, 3.4),   // 8: sawmill east
                wp(9.0, 0.25, 11.0, false, 0.2, 0.5),  // 9: chute ramp foot
                wp(9.0, 2.80, 3.0, false, 0.0, 0.1),   // 10: chute ramp mid
                wp(9.0, 5.32, -5.0, false, 0.4, 1.0),  // 11: chute ramp top
                wp(9.0, 5.32, -8.0, false, 1.8, 4.0),  // 12: chute platform
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4),
                (4, 5), (5, 6), (6, 7), (7, 8), (8, 4),
                (1, 9), (9, 10), (10, 11), (11, 12),
            ];
            (wps, edges)
        }
        LandmarkId::EquestrianRanch => {
            // StableBarn (-8,0,-8) 16x10 door (-8,0.24,-3.0); paddock fences surround x=-14..16, z=4..20.
            let wps = vec![
                wp(-13.5, 0.24, -10.5, true, 1.6, 3.6), // 0: stable NW
                wp(-2.5, 0.24, -10.5, true, 1.6, 3.6),  // 1: stable NE
                wp(-8.0, 0.24, -7.2, true, 1.2, 2.8),   // 2: stable center
                wp(-8.0, 0.24, -3.0, true, 0.0, 0.2),   // 3: stable doorway
                wp(-8.0, 0.08, 0.8, false, 1.0, 2.5),   // 4: stable apron
                wp(2.0, 0.08, 0.8, false, 1.2, 2.8),    // 5: yard north
                wp(12.0, 0.08, 0.8, false, 1.2, 2.8),   // 6: yard east
                wp(18.5, 0.08, 4.0, false, 1.2, 2.8),   // 7: outer paddock trail N
                wp(18.5, 0.08, 16.0, false, 1.4, 3.2),  // 8: outer paddock trail S
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8),
            ];
            (wps, edges)
        }
        LandmarkId::RiverKayakPicnic => {
            // BoatHouse (-10,0,-5) 10x8 door (-10,0.24,-1.0); LaunchDock (4,0.4,2) top=0.70.
            let wps = vec![
                wp(-12.5, 0.24, -7.0, true, 1.5, 3.5), // 0: boathouse NW
                wp(-7.5, 0.24, -7.0, true, 1.5, 3.5),  // 1: boathouse NE
                wp(-10.0, 0.24, -3.5, true, 0.8, 2.0), // 2: boathouse center
                wp(-10.0, 0.24, -1.0, true, 0.0, 0.2), // 3: boathouse doorway
                wp(-10.0, 0.08, 2.5, false, 1.0, 2.4), // 4: yard
                wp(-4.5, 0.35, 2.0, false, 0.2, 0.6),  // 5: dock step
                wp(-0.5, 0.70, 2.0, false, 1.4, 3.2),  // 6: dock mid
                wp(6.2, 0.70, 2.0, false, 1.8, 4.0),   // 7: dock overlook
                wp(-9.0, 0.08, 11.5, false, 1.4, 3.2), // 8: picnic west
                wp(-2.5, 0.08, 11.5, false, 1.4, 3.2), // 9: picnic center
                wp(4.0, 0.08, 11.5, false, 1.4, 3.2),  // 10: picnic east
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4),
                (4, 5), (5, 6), (6, 7),
                (4, 8), (8, 9), (9, 10), (9, 5),
            ];
            (wps, edges)
        }
        LandmarkId::CoveredBridge => {
            // BridgeDeck top=2.15 z=-18..18, ramps z=±36 (foot y=0.10), LoftRamp (-3.8,2.1,-10)->(-3.8,6.15,-1.5).
            let wps = vec![
                wp(3.2, 0.214, -35.0, false, 0.5, 1.2), // 0: north ramp foot
                wp(3.2, 2.15, -18.0, true, 0.4, 1.0),   // 1: north deck
                wp(3.2, 2.15, 0.0, true, 1.2, 2.8),     // 2: mid deck east
                wp(3.2, 2.15, 18.0, true, 0.4, 1.0),    // 3: south deck
                wp(3.2, 0.214, 35.0, false, 0.5, 1.2),  // 4: south ramp foot
                wp(-3.2, 2.15, -14.0, true, 0.6, 1.5), // 5: west deck north
                wp(-3.8, 2.15, -10.0, true, 0.0, 0.2), // 6: loft ramp bottom
                wp(-3.8, 6.15, -1.5, true, 0.4, 1.0),  // 7: loft ramp top
                wp(0.0, 6.15, 0.0, true, 1.8, 4.0),    // 8: loft catwalk center
                wp(3.0, 6.15, 0.0, true, 1.6, 3.5),    // 9: loft catwalk east
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (3, 4),
                (1, 5), (5, 6), (6, 7), (7, 8), (8, 9),
            ];
            (wps, edges)
        }
        LandmarkId::CountryFairground => {
            // FairPavilion (-10,0,-8.5) 14x11 door (-10,0.24,-3.0).
            let wps = vec![
                wp(-14.5, 0.24, -11.5, true, 1.5, 3.5), // 0: pavilion NW
                wp(-5.5, 0.24, -11.5, true, 1.5, 3.5),  // 1: pavilion NE
                wp(-10.0, 0.24, -6.2, true, 1.0, 2.4),  // 2: pavilion center
                wp(-10.0, 0.24, -3.0, true, 0.0, 0.2),  // 3: pavilion door
                wp(-10.0, 0.08, 1.5, false, 1.0, 2.5),  // 4: pavilion apron
                wp(-2.0, 0.08, 2.0, false, 1.2, 2.8),   // 5: fair center
                wp(6.5, 0.08, 2.0, false, 1.5, 3.2),    // 6: stage front
                wp(7.5, 0.08, 10.5, false, 1.2, 2.8),   // 7: striker viewing
                wp(0.0, 0.08, 14.0, false, 1.2, 2.8),   // 8: south midway
                wp(-6.5, 0.08, 13.5, false, 1.2, 2.8),  // 9: picnic side
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4),
                (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 4),
            ];
            (wps, edges)
        }
        LandmarkId::BotanicalGarden => {
            // ConservatoryBase (0,0,0) 18x18 door (0,0.24,9.0); CenterSprinkler r=1.8 at (0,0).
            let wps = vec![
                wp(-11.0, 0.08, 12.5, false, 1.2, 3.0), // 0: exterior SW
                wp(0.0, 0.08, 12.2, false, 1.0, 2.4),   // 1: exterior entrance
                wp(11.0, 0.08, 12.5, false, 1.2, 3.0),  // 2: exterior SE
                wp(0.0, 0.24, 9.0, true, 0.0, 0.2),     // 3: conservatory doorway
                wp(0.0, 0.24, 6.4, true, 0.8, 2.0),     // 4: foyer
                wp(-6.8, 0.24, 6.2, true, 1.6, 3.8),    // 5: SW glass aisle
                wp(-6.8, 0.24, 0.0, true, 1.8, 4.0),    // 6: W glass aisle
                wp(-6.8, 0.24, -6.4, true, 1.8, 4.0),   // 7: NW glass aisle
                wp(0.0, 0.24, -6.6, true, 1.8, 4.0),    // 8: N glass aisle
                wp(6.8, 0.24, -6.4, true, 1.8, 4.0),    // 9: NE glass aisle
                wp(6.8, 0.24, 0.0, true, 1.8, 4.0),     // 10: E glass aisle
                wp(6.8, 0.24, 6.2, true, 1.6, 3.8),     // 11: SE glass aisle
            ];
            let edges = vec![
                (0, 1), (1, 2), (1, 3), (3, 4), (4, 5), (4, 11),
                (5, 6), (6, 7), (7, 8), (8, 9), (9, 10), (10, 11),
            ];
            (wps, edges)
        }
        LandmarkId::HeritageAmphitheater => {
            // BackstageHall (0,0,-10.5) 16x7.5 door (0,0.24,-6.75); StageDeck (0,0.7,-2) top=1.40.
            let wps = vec![
                wp(-5.2, 0.24, -12.0, true, 1.5, 3.5),  // 0: backstage W
                wp(5.2, 0.24, -12.0, true, 1.5, 3.5),   // 1: backstage E
                wp(0.0, 0.24, -9.2, true, 1.0, 2.4),    // 2: backstage center
                wp(0.0, 0.80, -6.75, true, 0.0, 0.2),   // 3: stage door
                wp(-4.2, 1.40, -3.5, false, 1.8, 4.0),  // 4: stage left
                wp(4.2, 1.40, -3.5, false, 1.8, 4.0),   // 5: stage right
                wp(-12.5, 0.08, 4.5, false, 1.2, 2.8),  // 6: front promenade W
                wp(0.0, 0.08, 4.8, false, 1.4, 3.2),    // 7: front promenade center
                wp(12.5, 0.08, 4.5, false, 1.2, 2.8),   // 8: front promenade E
                wp(13.5, 0.08, -3.5, false, 1.2, 2.8),  // 9: side lawn E
                wp(-13.5, 0.08, -3.5, false, 1.2, 2.8), // 10: side lawn W
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (3, 5), (4, 5),
                (6, 7), (7, 8), (8, 9), (6, 10),
            ];
            (wps, edges)
        }
        LandmarkId::GolfCourseClubhouse => {
            // ClubhouseBuilding (-6,0,-8) 14x11 door (-6,0.24,-2.5); PuttingGreen (12,0.16,6) r=14.
            let wps = vec![
                wp(-10.5, 0.24, -11.0, true, 1.6, 3.8), // 0: clubhouse NW
                wp(-1.5, 0.24, -11.0, true, 1.6, 3.8),  // 1: clubhouse NE
                wp(-6.0, 0.24, -6.2, true, 1.2, 2.8),   // 2: clubhouse lounge
                wp(-6.0, 0.24, -2.5, true, 0.0, 0.2),   // 3: clubhouse door
                wp(-6.0, 0.08, 1.5, false, 1.0, 2.4),   // 4: patio
                wp(2.0, 0.08, 4.0, false, 1.0, 2.4),    // 5: green approach
                wp(6.0, 0.16, 12.5, false, 1.6, 3.6),   // 6: green SW
                wp(16.0, 0.16, 12.5, false, 1.6, 3.6),  // 7: green SE
                wp(19.0, 0.16, 3.0, false, 1.6, 3.6),   // 8: green E
                wp(9.5, 0.16, -2.0, false, 1.6, 3.6),   // 9: green N
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (4, 5),
                (5, 6), (6, 7), (7, 8), (8, 9), (9, 5),
            ];
            (wps, edges)
        }
        LandmarkId::WaterTower => {
            // PumpHouse (10,0,-5) 7.6x6.8 door (10,0.24,-1.6).
            let wps = vec![
                wp(8.0, 0.24, -6.5, true, 1.5, 3.5),   // 0: pump house NW
                wp(12.0, 0.24, -6.5, true, 1.5, 3.5),  // 1: pump house NE
                wp(10.0, 0.24, -3.5, true, 0.8, 2.0),  // 2: pump house center
                wp(10.0, 0.24, -1.6, true, 0.0, 0.2),  // 3: pump house door
                wp(10.0, 0.08, 2.0, false, 1.0, 2.4),  // 4: yard E
                wp(6.5, 0.08, 10.5, false, 1.2, 2.8),  // 5: yard SE
                wp(0.0, 0.08, 12.2, false, 1.2, 2.8),  // 6: yard S
                wp(-7.5, 0.08, 10.0, false, 1.2, 2.8), // 7: yard SW
                wp(-8.5, 0.08, 0.0, false, 1.2, 2.8),  // 8: yard W
                wp(0.0, 0.08, -8.5, false, 1.2, 2.8),  // 9: yard N
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4),
                (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 4),
            ];
            (wps, edges)
        }
        LandmarkId::CulDeSacsPools => {
            // HouseYellow (-19,0,-14) yaw=0.65, HouseBlue (19,0,-14) yaw=-0.65, HouseMint (0,0,-24) yaw=0.0.
            // Each SuburbanHouse is 10x8.5 with door at local (0, 0.24, 4.25).
            let hy_door = landmark_local_to_world([-19.0, 0.0, -14.0], 0.65, [0.0, 0.24, 4.25]);
            let hy_out = landmark_local_to_world([-19.0, 0.0, -14.0], 0.65, [0.0, 0.08, 6.8]);
            let hb_door = landmark_local_to_world([19.0, 0.0, -14.0], -0.65, [0.0, 0.24, 4.25]);
            let hb_out = landmark_local_to_world([19.0, 0.0, -14.0], -0.65, [0.0, 0.08, 6.8]);
            let wps = vec![
                wp(-8.0, 0.14, 4.0, false, 1.0, 2.4),             // 0: turnaround SW
                wp(0.0, 0.14, 9.0, false, 1.0, 2.4),              // 1: turnaround S
                wp(8.0, 0.14, 4.0, false, 1.0, 2.4),              // 2: turnaround SE
                wp(8.0, 0.14, -6.0, false, 1.0, 2.4),             // 3: turnaround NE
                wp(0.0, 0.14, -10.5, false, 1.0, 2.4),            // 4: turnaround N
                wp(-8.0, 0.14, -6.0, false, 1.0, 2.4),            // 5: turnaround NW
                wp(0.0, 0.08, -16.5, false, 0.4, 1.0),            // 6: HouseMint driveway
                wp(0.0, 0.24, -19.75, true, 0.0, 0.2),            // 7: HouseMint door
                wp(0.0, 0.24, -24.0, true, 1.8, 4.0),             // 8: HouseMint interior
                wp(hy_out[0], hy_out[1], hy_out[2], false, 0.4, 1.0),   // 9: HouseYellow driveway
                wp(hy_door[0], hy_door[1], hy_door[2], true, 0.0, 0.2), // 10: HouseYellow door
                wp(-19.0, 0.24, -14.0, true, 1.8, 4.0),           // 11: HouseYellow interior
                wp(hb_out[0], hb_out[1], hb_out[2], false, 0.4, 1.0),   // 12: HouseBlue driveway
                wp(hb_door[0], hb_door[1], hb_door[2], true, 0.0, 0.2), // 13: HouseBlue door
                wp(19.0, 0.24, -14.0, true, 1.8, 4.0),            // 14: HouseBlue interior
                wp(-6.2, 0.28, 14.8, false, 1.5, 3.2),            // 15: pool deck W
                wp(6.2, 0.28, 14.8, false, 1.5, 3.2),             // 16: pool deck E
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0),
                (4, 6), (6, 7), (7, 8),
                (5, 9), (9, 10), (10, 11),
                (3, 12), (12, 13), (13, 14),
                (1, 15), (1, 16), (15, 16),
            ];
            (wps, edges)
        }
        LandmarkId::StripMall => {
            // 3 shops at x=-15, 0, 15, z=-8 (13.5x11.5), doors at (sx, 0.24, -2.25).
            let wps = vec![
                wp(-15.0, 0.12, 1.5, false, 0.8, 2.0),  // 0: ShopBlue sidewalk
                wp(-15.0, 0.24, -2.25, true, 0.0, 0.2), // 1: ShopBlue door
                wp(-15.0, 0.24, -5.8, true, 1.4, 3.2),  // 2: ShopBlue front
                wp(-18.5, 0.24, -10.8, true, 1.8, 4.0), // 3: ShopBlue back-W
                wp(-11.5, 0.24, -10.8, true, 1.8, 4.0), // 4: ShopBlue back-E
                wp(0.0, 0.12, 1.5, false, 0.8, 2.0),    // 5: ShopYellow sidewalk
                wp(0.0, 0.24, -2.25, true, 0.0, 0.2),   // 6: ShopYellow door
                wp(0.0, 0.24, -5.8, true, 1.4, 3.2),    // 7: ShopYellow front
                wp(-3.8, 0.24, -10.8, true, 1.8, 4.0),  // 8: ShopYellow back-W
                wp(3.8, 0.24, -10.8, true, 1.8, 4.0),   // 9: ShopYellow back-E
                wp(15.0, 0.12, 1.5, false, 0.8, 2.0),   // 10: ShopCoral sidewalk
                wp(15.0, 0.24, -2.25, true, 0.0, 0.2),  // 11: ShopCoral door
                wp(15.0, 0.24, -5.8, true, 1.4, 3.2),   // 12: ShopCoral front
                wp(11.5, 0.24, -10.8, true, 1.8, 4.0),  // 13: ShopCoral back-W
                wp(18.5, 0.24, -10.8, true, 1.8, 4.0),  // 14: ShopCoral back-E
                wp(-12.0, 0.12, 9.5, false, 1.0, 2.5),  // 15: lot W
                wp(0.0, 0.12, 9.5, false, 1.0, 2.5),    // 16: lot center
                wp(12.0, 0.12, 9.5, false, 1.0, 2.5),   // 17: lot E
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (2, 4), (3, 4),
                (5, 6), (6, 7), (7, 8), (7, 9), (8, 9),
                (10, 11), (11, 12), (12, 13), (12, 14), (13, 14),
                (0, 5), (5, 10),
                (0, 15), (5, 16), (10, 17), (15, 16), (16, 17),
            ];
            (wps, edges)
        }
        LandmarkId::SuburbanSkatePark => {
            let wps = vec![
                wp(-14.0, 0.24, 11.0, false, 1.0, 2.5), // 0: SW deck
                wp(0.0, 0.24, 11.2, false, 1.2, 2.8),   // 1: S deck
                wp(14.0, 0.24, 11.0, false, 1.0, 2.5),  // 2: SE deck
                wp(14.0, 0.24, 5.8, false, 1.0, 2.5),   // 3: E spectator
                wp(4.2, 0.24, 5.8, false, 0.8, 2.0),    // 4: center-E
                wp(-4.2, 0.24, 5.8, false, 0.8, 2.0),   // 5: center-W
                wp(-14.0, 0.24, 5.8, false, 1.0, 2.5),  // 6: W spectator
                wp(-8.5, 0.24, -9.5, false, 1.2, 2.8),  // 7: NW splash pad
                wp(8.5, 0.24, -9.5, false, 1.2, 2.8),   // 8: NE splash pad
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 0),
                (4, 8), (5, 7), (7, 8),
            ];
            (wps, edges)
        }
        LandmarkId::FoodTruckPlaza => {
            let wps = vec![
                wp(-9.5, 0.20, -2.0, false, 1.8, 4.0),  // 0: Truck 1 counter
                wp(-4.5, 0.20, -2.8, false, 1.0, 2.4),  // 1: aisle W
                wp(0.0, 0.20, -3.2, false, 1.8, 4.0),   // 2: Truck 2 counter
                wp(4.5, 0.20, -2.8, false, 1.0, 2.4),   // 3: aisle E
                wp(9.5, 0.20, -2.0, false, 1.8, 4.0),   // 4: Truck 3 counter
                wp(11.5, 0.20, 3.0, false, 1.2, 2.8),   // 5: court E
                wp(11.5, 0.20, 10.5, false, 1.2, 2.8),  // 6: court SE
                wp(0.0, 0.20, 11.0, false, 1.4, 3.2),   // 7: court S
                wp(-11.5, 0.20, 10.5, false, 1.2, 2.8), // 8: court SW
                wp(-11.5, 0.20, 3.0, false, 1.2, 2.8),  // 9: court W
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 0),
            ];
            (wps, edges)
        }
        LandmarkId::Planetarium => {
            // PlanetariumHall (0,0,0) 20x18 door (0,0.24,9.0); MoonBounce at (0,0.2,2.0) r=2.8.
            let wps = vec![
                wp(-8.5, 0.08, 12.5, false, 1.2, 2.8), // 0: plaza SW
                wp(0.0, 0.08, 12.2, false, 0.8, 2.0),  // 1: plaza entrance
                wp(8.5, 0.08, 12.5, false, 1.2, 2.8),  // 2: plaza SE
                wp(0.0, 0.24, 9.0, true, 0.0, 0.2),    // 3: doorway
                wp(0.0, 0.24, 6.5, true, 0.6, 1.6),    // 4: foyer
                wp(-6.8, 0.24, 5.5, true, 1.6, 3.6),   // 5: SW gallery
                wp(-7.4, 0.24, -1.5, true, 1.8, 4.0),  // 6: W exhibit
                wp(-5.8, 0.24, -6.6, true, 1.8, 4.0),  // 7: NW exhibit
                wp(0.0, 0.24, -6.8, true, 1.8, 4.0),   // 8: N exhibit
                wp(5.8, 0.24, -6.6, true, 1.8, 4.0),   // 9: NE exhibit
                wp(7.4, 0.24, -1.5, true, 1.8, 4.0),   // 10: E exhibit
                wp(6.8, 0.24, 5.5, true, 1.6, 3.6),    // 11: SE gallery
            ];
            let edges = vec![
                (0, 1), (1, 2), (1, 3), (3, 4), (4, 5), (4, 11),
                (5, 6), (6, 7), (7, 8), (8, 9), (9, 10), (10, 11),
            ];
            (wps, edges)
        }
        LandmarkId::FountainSquare => {
            // PlazaFloor 34x34 (y=0.24), FountainBasin r=8.2 centered at (0,0).
            let r = 11.4_f32;
            let mut wps = Vec::with_capacity(8);
            for k in 0..8 {
                let a = (k as f32 / 8.0) * TAU;
                wps.push(wp(a.cos() * r, 0.24, a.sin() * r, false, 1.2, 3.4));
            }
            let edges = vec![(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 0)];
            (wps, edges)
        }
        LandmarkId::ClockTowerPlaza => {
            // PlazaFloor 28x28 (y=0.24); TowerShaft (0,0,0) 10x10 door (0,0.24,5.0).
            let wps = vec![
                wp(-9.5, 0.24, 9.5, false, 1.2, 2.8),  // 0: plaza SW
                wp(0.0, 0.24, 10.2, false, 1.2, 2.8),  // 1: plaza S
                wp(9.5, 0.24, 9.5, false, 1.2, 2.8),   // 2: plaza SE
                wp(10.2, 0.24, 0.0, false, 1.2, 2.8),  // 3: plaza E
                wp(9.5, 0.24, -9.5, false, 1.2, 2.8),  // 4: plaza NE
                wp(-9.5, 0.24, -9.5, false, 1.2, 2.8), // 5: plaza NW
                wp(-10.2, 0.24, 0.0, false, 1.2, 2.8), // 6: plaza W
                wp(0.0, 0.24, 7.2, false, 0.3, 0.8),   // 7: tower apron
                wp(0.0, 0.24, 5.0, true, 0.0, 0.2),    // 8: tower doorway
                wp(0.0, 0.24, 0.5, true, 1.4, 3.2),    // 9: tower lobby
                wp(-2.6, 0.24, -2.5, true, 1.4, 3.2),  // 10: tower NW
                wp(2.6, 0.24, -2.5, true, 1.4, 3.2),   // 11: tower NE
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 0),
                (1, 7), (7, 8), (8, 9), (9, 10), (9, 11), (10, 11),
            ];
            (wps, edges)
        }
        LandmarkId::SeafoodMarket => {
            // MarketDeck 30x22 (top 0.50); MarketHall (0,0.4,-4.5) 20x10 floor top 0.64 door (0,0.64,0.5).
            let wps = vec![
                wp(-11.0, 0.50, 8.0, false, 1.2, 2.8),  // 0: deck SW
                wp(-3.5, 0.50, 8.0, false, 1.4, 3.2),  // 1: deck S-W
                wp(3.5, 0.50, 8.0, false, 1.4, 3.2),   // 2: deck S-E
                wp(11.0, 0.50, 8.0, false, 1.2, 2.8),  // 3: deck SE
                wp(11.0, 0.50, 2.2, false, 1.0, 2.4),  // 4: deck E
                wp(-11.0, 0.50, 2.2, false, 1.0, 2.4), // 5: deck W
                wp(0.0, 0.56, 2.2, false, 0.4, 1.0),   // 6: hall apron
                wp(0.0, 0.64, 0.5, true, 0.0, 0.2),    // 7: MarketHall door
                wp(0.0, 0.64, -2.5, true, 1.2, 2.8),   // 8: hall center
                wp(-7.2, 0.64, -2.5, true, 1.6, 3.6),  // 9: hall SW
                wp(-7.2, 0.64, -7.2, true, 1.6, 3.6),  // 10: hall NW
                wp(0.0, 0.64, -7.2, true, 1.6, 3.6),   // 11: hall N
                wp(7.2, 0.64, -7.2, true, 1.6, 3.6),   // 12: hall NE
                wp(7.2, 0.64, -2.5, true, 1.6, 3.6),   // 13: hall SE
            ];
            let edges = vec![
                (0, 1), (1, 2), (2, 3), (3, 4), (4, 6), (6, 5), (5, 0),
                (6, 7), (7, 8), (8, 9), (9, 10), (10, 11), (11, 12), (12, 13), (13, 8),
            ];
            (wps, edges)
        }
        LandmarkId::BoardwalkMarina => {
            // BoardwalkDeck 32x16 top=0.70; HarborOffice (-8,0.5,-5) 11x8 top=0.74 door (-8,0.74,-1.0); Piers at x=-8,0,8.
            let wps = vec![
                wp(-11.2, 0.74, -7.0, true, 1.5, 3.5), // 0: office NW
                wp(-4.8, 0.74, -7.0, true, 1.5, 3.5),  // 1: office NE
                wp(-8.0, 0.74, -3.5, true, 0.8, 2.0),  // 2: office center
                wp(-8.0, 0.74, -1.0, true, 0.0, 0.2),  // 3: office door
                wp(-8.0, 0.70, 2.5, false, 1.0, 2.5),  // 4: boardwalk W
                wp(0.0, 0.70, 2.5, false, 1.2, 2.8),   // 5: boardwalk center
                wp(8.0, 0.70, 2.5, false, 1.0, 2.5),   // 6: boardwalk E
                wp(8.0, 0.70, -4.5, false, 1.2, 2.8),  // 7: deck NE
                wp(1.5, 0.70, -4.5, false, 1.2, 2.8),  // 8: deck N
                wp(-8.0, 0.50, 12.0, false, 2.0, 4.5), // 9: PierWest
                wp(0.0, 0.50, 12.5, false, 2.0, 4.5),  // 10: PierCenter
                wp(8.0, 0.50, 12.0, false, 2.0, 4.5),  // 11: PierEast
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4),
                (4, 5), (5, 6), (6, 7), (7, 8), (8, 5),
                (4, 9), (5, 10), (6, 11),
            ];
            (wps, edges)
        }
        LandmarkId::Aquarium => {
            // AquariumHall (0,0,0) 22x18 door (0,0.24,9.0); MainTankGlass (0,2.8,-2.5) 10x4.4.
            let wps = vec![
                wp(-8.0, 0.08, 12.5, false, 1.2, 2.8), // 0: plaza W
                wp(0.0, 0.08, 12.0, false, 0.8, 2.0),  // 1: plaza center
                wp(8.0, 0.08, 12.5, false, 1.2, 2.8),  // 2: plaza E
                wp(0.0, 0.24, 9.0, true, 0.0, 0.2),    // 3: doorway
                wp(0.0, 0.24, 6.0, true, 1.2, 2.8),    // 4: foyer
                wp(-7.8, 0.24, 5.2, true, 1.6, 3.8),   // 5: tank view SW
                wp(-7.8, 0.24, -2.5, true, 2.0, 4.5),  // 6: tank view W
                wp(-7.2, 0.24, -6.8, true, 2.0, 4.5),  // 7: tank view NW
                wp(0.0, 0.24, -6.8, true, 2.2, 4.8),   // 8: tank view N
                wp(7.2, 0.24, -6.8, true, 2.0, 4.5),   // 9: tank view NE
                wp(7.8, 0.24, -2.5, true, 2.0, 4.5),   // 10: tank view E
                wp(7.8, 0.24, 5.2, true, 1.6, 3.8),    // 11: tank view SE
            ];
            let edges = vec![
                (0, 1), (1, 2), (1, 3), (3, 4), (4, 5), (4, 11),
                (5, 6), (6, 7), (7, 8), (8, 9), (9, 10), (10, 11),
            ];
            (wps, edges)
        }
        LandmarkId::ArcadeBazaar => {
            // ArcadeHall (-4.5,0.24,-7.5) 14x10 floor top=0.48 door (-4.5,0.48,-2.5); JukeboxAmp (-4.5,1.45,-1.5).
            let wps = vec![
                wp(-9.2, 0.48, -10.5, true, 1.6, 3.8), // 0: arcade NW
                wp(-0.2, 0.48, -10.5, true, 1.6, 3.8), // 1: arcade NE
                wp(-4.5, 0.48, -6.2, true, 1.4, 3.2),  // 2: arcade center
                wp(-4.5, 0.48, -2.5, true, 0.0, 0.2),  // 3: arcade door
                wp(-1.8, 0.24, -0.5, false, 0.4, 1.0), // 4: bypass jukebox E
                wp(-7.2, 0.24, -0.5, false, 0.4, 1.0), // 5: bypass jukebox W
                wp(4.5, 0.24, -1.5, false, 1.4, 3.2),  // 6: stall 1
                wp(6.5, 0.24, 4.5, false, 1.4, 3.2),   // 7: stall 2
                wp(4.5, 0.24, 10.5, false, 1.2, 2.8),  // 8: bazaar SE
                wp(-3.5, 0.24, 10.5, false, 1.2, 2.8), // 9: bazaar S
                wp(-8.2, 0.24, 8.2, false, 1.4, 3.2),  // 10: stall 3
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (3, 5),
                (4, 6), (6, 7), (7, 8), (8, 9), (9, 10), (10, 5),
            ];
            (wps, edges)
        }
        LandmarkId::CoastalLighthouse => {
            // MaritimeMuseum (16.5,0,4.0) 12x10 door (16.5,0.24,9.0); LighthouseTower (0,0) r=5.2.
            let wps = vec![
                wp(12.5, 0.24, 1.5, true, 1.6, 3.8),   // 0: museum NW
                wp(20.5, 0.24, 1.5, true, 1.6, 3.8),   // 1: museum NE
                wp(16.5, 0.24, 5.5, true, 1.2, 2.8),   // 2: museum center
                wp(16.5, 0.24, 9.0, true, 0.0, 0.2),   // 3: museum door
                wp(16.5, 0.08, 12.5, false, 1.0, 2.4), // 4: museum apron
                wp(8.0, 0.08, 12.0, false, 1.2, 2.8),  // 5: south walk E
                wp(-1.0, 0.08, 12.0, false, 1.2, 2.8), // 6: south walk W
                wp(-8.5, 0.08, 7.0, false, 1.4, 3.2),  // 7: tower SW
                wp(-8.5, 0.08, -4.5, false, 1.6, 3.6), // 8: coastal overlook NW
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8),
            ];
            (wps, edges)
        }
        LandmarkId::ObservationDome => {
            // ObservatoryCore (0,0,0) 14x14 door (0,0.24,7.0); GalleryRamp (-10,0.4,12)->(-10,9.05,-4); UpperGallery r=15.5.
            let wps = vec![
                wp(-4.5, 0.24, -4.5, true, 1.6, 3.8),  // 0: core NW
                wp(4.5, 0.24, -4.5, true, 1.6, 3.8),   // 1: core NE
                wp(0.0, 0.24, 2.5, true, 1.0, 2.5),    // 2: core center
                wp(0.0, 0.24, 7.0, true, 0.0, 0.2),    // 3: core door
                wp(0.0, 0.35, 13.0, false, 1.0, 2.4),  // 4: lower court S
                wp(7.0, 0.35, 13.2, false, 1.2, 2.8),  // 5: lower court SE
                wp(-6.0, 0.35, 12.5, false, 0.4, 1.0), // 6: ramp approach
                wp(-10.0, 0.40, 12.0, true, 0.0, 0.2), // 7: ramp bottom
                wp(-10.0, 4.70, 4.0, true, 0.0, 0.1),  // 8: ramp mid
                wp(-10.0, 9.05, -4.0, true, 0.4, 1.0), // 9: ramp top
                wp(-8.0, 9.05, -10.5, true, 1.8, 4.2), // 10: gallery NW
                wp(0.0, 9.05, -12.0, true, 2.0, 4.5),  // 11: gallery N
                wp(8.5, 9.05, -8.0, true, 1.8, 4.2),   // 12: gallery NE
                wp(10.5, 9.05, 2.0, true, 1.8, 4.2),   // 13: gallery E
                wp(5.5, 9.05, 9.5, true, 1.8, 4.2),    // 14: gallery SE
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4), (4, 5), (4, 6),
                (6, 7), (7, 8), (8, 9), (9, 10), (10, 11), (11, 12), (12, 13), (13, 14),
            ];
            (wps, edges)
        }
        LandmarkId::HistoricFort => {
            // FortCourtyard 26x26 top=0.60; Barracks (0,0.5,-8.5) 12x7.5 top=0.74 door (0,0.74,-4.75).
            let wps = vec![
                wp(-4.0, 0.74, -10.2, true, 1.5, 3.5), // 0: barracks W
                wp(4.0, 0.74, -10.2, true, 1.5, 3.5),  // 1: barracks E
                wp(0.0, 0.74, -7.2, true, 1.0, 2.4),   // 2: barracks center
                wp(0.0, 0.74, -4.75, true, 0.0, 0.2),  // 3: barracks door
                wp(0.0, 0.60, -1.5, false, 1.0, 2.5),  // 4: courtyard N
                wp(-6.5, 0.60, -1.5, false, 1.4, 3.2), // 5: courtyard NW
                wp(-6.5, 0.60, 6.5, false, 1.4, 3.2),  // 6: courtyard SW
                wp(0.0, 0.60, 6.5, false, 1.2, 2.8),   // 7: courtyard S
                wp(7.5, 0.60, 6.5, false, 1.4, 3.2),   // 8: courtyard SE
                wp(7.5, 0.60, -1.5, false, 1.4, 3.2),  // 9: courtyard NE
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4),
                (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 4),
            ];
            (wps, edges)
        }
        LandmarkId::CarnivalPier => {
            // PierDeck 36x30 top=0.70; MidwayBooth (-12,0.5,4) 9.5x8 top=0.74 door (-12,0.74,8.0).
            let wps = vec![
                wp(-14.5, 0.74, 2.0, true, 1.5, 3.5),  // 0: booth NW
                wp(-9.5, 0.74, 2.0, true, 1.5, 3.5),   // 1: booth NE
                wp(-12.0, 0.74, 5.5, true, 1.0, 2.4),  // 2: booth center
                wp(-12.0, 0.74, 8.0, true, 0.0, 0.2),  // 3: booth door
                wp(-12.0, 0.70, 11.5, false, 1.2, 2.8), // 4: pier SW
                wp(-4.0, 0.70, 11.5, false, 1.2, 2.8), // 5: pier S-W
                wp(4.5, 0.70, 11.5, false, 1.2, 2.8),  // 6: pier S-E
                wp(6.2, 0.70, 4.5, false, 1.4, 3.2),   // 7: midway E
                wp(0.0, 0.70, 2.0, false, 1.6, 3.6),   // 8: Ferris wheel plaza
                wp(-4.5, 0.70, 4.5, false, 1.4, 3.2),  // 9: midway W
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4),
                (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 5),
            ];
            (wps, edges)
        }
        LandmarkId::MetroSkybridgePlaza => {
            // MetroConcourse (-7.5,0.28,-6.5) 14x12 floor top=0.52 door (-7.5,0.52,-0.5);
            // HelipadRamp (10.5,0.28,10.0)->(10.5,5.68,-2.5); HelipadDeck (10.5,5.68,-7.0).
            let wps = vec![
                wp(-12.2, 0.52, -10.0, true, 1.5, 3.5), // 0: concourse NW
                wp(-2.8, 0.52, -10.0, true, 1.5, 3.5),  // 1: concourse NE
                wp(-7.5, 0.52, -5.5, true, 1.2, 2.8),   // 2: concourse center
                wp(-7.5, 0.52, -0.5, true, 0.0, 0.2),   // 3: concourse door
                wp(-7.5, 0.28, 4.0, false, 1.0, 2.4),   // 4: plaza W
                wp(-1.0, 0.28, 10.5, false, 1.0, 2.4),  // 5: plaza S
                wp(5.5, 0.28, 10.5, false, 1.0, 2.4),   // 6: plaza SE
                wp(5.5, 0.28, 3.5, false, 1.0, 2.4),    // 7: plaza center-E
                wp(10.5, 0.28, 10.0, false, 0.0, 0.2),  // 8: helipad ramp bottom
                wp(10.5, 3.00, 3.75, false, 0.0, 0.1),  // 9: helipad ramp mid
                wp(10.5, 5.68, -2.5, false, 0.4, 1.0),  // 10: helipad ramp top
                wp(6.8, 5.68, -7.0, false, 1.8, 4.0),   // 11: helipad rim W
                wp(14.2, 5.68, -7.0, false, 1.8, 4.0),  // 12: helipad rim E
            ];
            let edges = vec![
                (0, 1), (0, 2), (1, 2), (2, 3), (3, 4),
                (4, 5), (5, 6), (6, 7), (7, 4),
                (6, 8), (8, 9), (9, 10), (10, 11), (10, 12),
            ];
            (wps, edges)
        }
    }
}

#[inline]
fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

#[inline]
fn next_unit_f32(state: &mut u64) -> f32 {
    ((xorshift64(state) >> 40) as f32) * (1.0 / ((1_u32 << 24) as f32))
}

fn speed_for_role(role: NpcRole, rng: &mut StdRng) -> f32 {
    match role {
        NpcRole::Skater => rng.gen_range(2.35..=2.95),
        NpcRole::Hiker | NpcRole::Commuter => rng.gen_range(1.65..=2.25),
        NpcRole::MuseumGuard => rng.gen_range(1.30..=1.70),
        NpcRole::Shopper | NpcRole::Patron | NpcRole::Tourist | NpcRole::Farmer => {
            rng.gen_range(1.15..=1.75)
        }
        NpcRole::Chef | NpcRole::Musician | NpcRole::Fisherman => rng.gen_range(1.05..=1.55),
        NpcRole::Chicken => rng.gen_range(1.10..=1.60),
    }
}

fn spawn_ped_on_edge(
    graph: &PedestrianGraph,
    eidx: usize,
    district: District,
    role: NpcRole,
    reverse: bool,
    frac: f32,
    rng: &mut StdRng,
    out: &mut Vec<SimPedestrian>,
) {
    let edge = graph.edges[eidx];
    let (from_node, to_node) = if reverse {
        (edge.b, edge.a)
    } else {
        (edge.a, edge.b)
    };
    let frac = frac.clamp(0.05, 0.95);
    let edge_dist_m = frac * edge.length_m;
    let pa = graph.nodes[from_node].pos;
    let pb = graph.nodes[to_node].pos;
    let x = lerp(pa[0], pb[0], frac);
    let z = lerp(pa[2], pb[2], frac);
    let y = sample_edge_surface_y(pa[1], edge.mid_y_m, pb[1], frac);
    let yaw_rad = (pb[0] - pa[0]).atan2(pb[2] - pa[2]);
    let speed_mps = speed_for_role(role, rng);
    let id = out.len();
    let seed_mix =
        PEDESTRIAN_TRAFFIC_SEED ^ ((id as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));

    out.push(SimPedestrian {
        id,
        role,
        district,
        from_node,
        to_node,
        edge_idx: eidx,
        edge_dist_m,
        speed_mps,
        pause_secs: rng.gen_range(0.0..0.35),
        pos: [x, y, z],
        yaw_rad,
        dodge_offset_m: 0.0,
        total_distance_m: 0.0,
        externally_controlled: false,
        rng_state: seed_mix,
    });
}

fn edge_midpoint_xz(graph: &PedestrianGraph, eidx: usize) -> [f32; 2] {
    let e = graph.edges[eidx];
    let pa = graph.nodes[e.a].pos;
    let pb = graph.nodes[e.b].pos;
    [(pa[0] + pb[0]) * 0.5, (pa[2] + pb[2]) * 0.5]
}

fn edge_near_bay_bridge(graph: &PedestrianGraph, map: &IslandMap, eidx: usize, bridge_idx: usize) -> bool {
    if graph.edges[eidx].kind != PathKind::BridgeWalkway {
        return false;
    }
    let b = &map.bridges[bridge_idx];
    let [mx, mz] = edge_midpoint_xz(graph, eidx);
    let dx = b.end[0] - b.start[0];
    let dz = b.end[1] - b.start[1];
    let span_len = dx.hypot(dz).max(1.0);
    let ux = dx / span_len;
    let uz = dz / span_len;
    let rx = mx - b.start[0];
    let rz = mz - b.start[1];
    let s_m = rx * ux + rz * uz;
    let lat_m = (rx * (-uz) + rz * ux).abs();
    s_m >= -BRIDGE_APPROACH_LEN_M && s_m <= span_len + BRIDGE_APPROACH_LEN_M && lat_m <= b.half_width + 2.0
}

fn seed_priority_corridor(
    graph: &PedestrianGraph,
    edges: &[usize],
    count: usize,
    district: District,
    roles: &[NpcRole],
    rng: &mut StdRng,
    out: &mut Vec<SimPedestrian>,
) -> usize {
    if edges.is_empty() || count == 0 {
        return 0;
    }
    let n = edges.len();
    for i in 0..count {
        let eidx = edges[(i * n) / count];
        let role = roles[rng.gen_range(0..roles.len())];
        let reverse = i % 2 == 1;
        let frac = rng.gen_range(0.2..=0.8);
        spawn_ped_on_edge(graph, eidx, district, role, reverse, frac, rng, out);
    }
    count
}

impl PedestrianTrafficSim {
    /// Build the outdoor `PedestrianGraph` and deterministically seed ~200 traversing pedestrians
    /// across all 7 island districts, ensuring lively bridge walkways, Urban avenues, and boardwalks.
    pub fn new(map: &IslandMap) -> Self {
        let graph = PedestrianGraph::build(map);
        let mut rng = StdRng::seed_from_u64(PEDESTRIAN_TRAFFIC_SEED);

        // Bucket traversable edges by district for balanced district-level spawning.
        let mut district_edges: [Vec<usize>; 8] = std::array::from_fn(|_| Vec::new());
        let mut bridge_edges: [Vec<usize>; 3] = std::array::from_fn(|_| Vec::new());
        let mut boardwalk_edges: Vec<usize> = Vec::new();
        let mut harbor_avenue_edges: Vec<usize> = Vec::new();
        let mut urban_plaza_corridor_edges: Vec<usize> = Vec::new();

        let fs = LandmarkId::FountainSquare.spec();
        let mu = LandmarkId::CityArtMuseum.spec();
        let aq = LandmarkId::Aquarium.spec();

        for (eidx, e) in graph.edges.iter().enumerate() {
            let da = graph.nodes[e.a].district;
            if da != District::Ocean {
                district_edges[da as usize].push(eidx);
            }
            let db = graph.nodes[e.b].district;
            if db != District::Ocean && db != da {
                district_edges[db as usize].push(eidx);
            }
            for bidx in 0..3 {
                if edge_near_bay_bridge(&graph, map, eidx, bidx) {
                    bridge_edges[bidx].push(eidx);
                }
            }
            if e.kind == PathKind::Boardwalk {
                boardwalk_edges.push(eidx);
            }
            if e.kind == PathKind::Sidewalk && (da == District::Urban || db == District::Urban) {
                let [mx, mz] = edge_midpoint_xz(&graph, eidx);
                // Urban Harbor Avenue corridor: ug(13,-5) [913.8,346.5] -> [821.0,451.3] -> [822.0,582.0].
                let harbor_segs = [
                    ([913.8_f32, 346.5_f32], [821.0_f32, 451.3_f32]),
                    ([821.0_f32, 451.3_f32], [822.0_f32, 582.0_f32]),
                ];
                let on_harbor_ave = harbor_segs.iter().any(|&(a, b)| {
                    let seg_dx = b[0] - a[0];
                    let seg_dz = b[1] - a[1];
                    let seg_len_sq = (seg_dx * seg_dx + seg_dz * seg_dz).max(1.0);
                    let t = (((mx - a[0]) * seg_dx + (mz - a[1]) * seg_dz) / seg_len_sq)
                        .clamp(0.0, 1.0);
                    let px = a[0] + seg_dx * t;
                    let pz = a[1] + seg_dz * t;
                    (mx - px).hypot(mz - pz) <= 22.0
                });
                if on_harbor_ave {
                    harbor_avenue_edges.push(eidx);
                }
                let d_fs = (mx - fs.x).hypot(mz - fs.z);
                let d_mu = (mx - mu.x).hypot(mz - mu.z);
                let d_aq = (mx - aq.x).hypot(mz - aq.z);
                if d_fs <= 125.0 || d_mu <= 125.0 || d_aq <= 95.0 {
                    urban_plaza_corridor_edges.push(eidx);
                }
            }
        }

        let mut pedestrians = Vec::with_capacity(TARGET_PEDESTRIAN_COUNT);
        for plan in &DISTRICT_PED_PLANS {
            let candidates = &district_edges[plan.district as usize];
            if candidates.is_empty() {
                continue;
            }
            let mut seeded = 0_usize;

            // Guarantee visible foot traffic on iconic bay bridges, Urban avenues, and bayfront boardwalk.
            if plan.district == District::Urban {
                seeded += seed_priority_corridor(
                    &graph,
                    &bridge_edges[1],
                    6,
                    District::Urban,
                    plan.roles,
                    &mut rng,
                    &mut pedestrians,
                );
                seeded += seed_priority_corridor(
                    &graph,
                    &bridge_edges[0],
                    2,
                    District::Urban,
                    plan.roles,
                    &mut rng,
                    &mut pedestrians,
                );
                seeded += seed_priority_corridor(
                    &graph,
                    &bridge_edges[2],
                    2,
                    District::Urban,
                    plan.roles,
                    &mut rng,
                    &mut pedestrians,
                );
                seeded += seed_priority_corridor(
                    &graph,
                    &boardwalk_edges,
                    6,
                    District::Urban,
                    plan.roles,
                    &mut rng,
                    &mut pedestrians,
                );
                seeded += seed_priority_corridor(
                    &graph,
                    &harbor_avenue_edges,
                    8,
                    District::Urban,
                    plan.roles,
                    &mut rng,
                    &mut pedestrians,
                );
                seeded += seed_priority_corridor(
                    &graph,
                    &urban_plaza_corridor_edges,
                    6,
                    District::Urban,
                    plan.roles,
                    &mut rng,
                    &mut pedestrians,
                );
            } else if plan.district == District::Megalopolis {
                seeded += seed_priority_corridor(
                    &graph,
                    &bridge_edges[1],
                    2,
                    District::Megalopolis,
                    plan.roles,
                    &mut rng,
                    &mut pedestrians,
                );
                seeded += seed_priority_corridor(
                    &graph,
                    &bridge_edges[2],
                    2,
                    District::Megalopolis,
                    plan.roles,
                    &mut rng,
                    &mut pedestrians,
                );
            }

            let remaining = plan.target_count.saturating_sub(seeded);
            let n_cand = candidates.len();
            for i in 0..remaining {
                // Stratified stride across candidate edges so pedestrians cover the entire district.
                let base = (i * n_cand) / remaining.max(1);
                let jitter = rng.gen_range(0..=(n_cand / remaining.max(1)).min(3));
                let eidx = candidates[(base + jitter) % n_cand];
                let reverse = rng.gen_bool(0.5);
                let frac = rng.gen_range(0.1..=0.9);
                let role = plan.roles[rng.gen_range(0..plan.roles.len())];
                spawn_ped_on_edge(
                    &graph,
                    eidx,
                    plan.district,
                    role,
                    reverse,
                    frac,
                    &mut rng,
                    &mut pedestrians,
                );
            }
        }

        Self {
            graph,
            pedestrians,
            total_distance_m: 0.0,
            district_order_mode: [false; 8],
            unison_phase_rad: 0.0,
            veh_grid_head: vec![-1; VEH_GRID_CELLS],
            veh_grid_stamp: vec![0; VEH_GRID_CELLS],
            veh_grid_next: Vec::with_capacity(128),
            veh_grid_gen: 0,
        }
    }

    /// Enable or disable crisp Order-mode marching/line discipline for `district`.
    #[inline]
    pub fn set_district_order_mode(&mut self, district: District, order_mode: bool) {
        self.district_order_mode[district as usize] = order_mode;
    }

    /// Query whether `district` is currently in disciplined Order-mode traversal.
    #[inline]
    pub fn district_order_mode(&self, district: District) -> bool {
        self.district_order_mode[district as usize]
    }

    /// Shared unison march phase (radians in `[0, TAU)`) advanced on the fixed tick.
    #[inline]
    pub fn unison_phase_rad(&self) -> f32 {
        self.unison_phase_rad
    }

    /// Advance all outdoor path-traversing pedestrians by fixed step `dt`.
    ///
    /// Runs in O(N + M) using pre-sampled edge heights (zero 60 Hz `IslandMap::height` calls) and
    /// a reused generation-stamped 32 m vehicle spatial grid (zero per-tick heap allocations).
    pub fn step(&mut self, dt: f32, _map: &IslandMap, vehicle_positions: &[[f32; 3]]) {
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }
        self.unison_phase_rad =
            (self.unison_phase_rad + ORDER_MODE_UNISON_CADENCE_RAD_PER_S * dt).rem_euclid(TAU);
        let dodge_sq = VEHICLE_DODGE_RADIUS_M * VEHICLE_DODGE_RADIUS_M;
        let yield_sq = VEHICLE_YIELD_RADIUS_M * VEHICLE_YIELD_RADIUS_M;

        // Index active vehicles into generation-stamped 32 m grid in O(M) (zero allocs).
        let has_vehicles = !vehicle_positions.is_empty();
        if has_vehicles {
            self.veh_grid_gen = self.veh_grid_gen.wrapping_add(1);
            if self.veh_grid_gen == 0 {
                self.veh_grid_stamp.fill(0);
                self.veh_grid_gen = 1;
            }
            let grid_gen = self.veh_grid_gen;
            self.veh_grid_next.resize(vehicle_positions.len(), -1);
            for (v_idx, vpos) in vehicle_positions.iter().enumerate() {
                if !vpos[0].is_finite() || !vpos[2].is_finite() {
                    continue;
                }
                let cell = veh_grid_coord_z(vpos[2]) * VEH_GRID_W + veh_grid_coord_x(vpos[0]);
                if self.veh_grid_stamp[cell] != grid_gen {
                    self.veh_grid_stamp[cell] = grid_gen;
                    self.veh_grid_head[cell] = -1;
                }
                self.veh_grid_next[v_idx] = self.veh_grid_head[cell];
                self.veh_grid_head[cell] = v_idx as i32;
            }
        }
        let veh_gen = self.veh_grid_gen;

        for ped in &mut self.pedestrians {
            if ped.externally_controlled {
                continue;
            }
            if ped.pause_secs > 0.0 {
                ped.pause_secs = (ped.pause_secs - dt).max(0.0);
                continue;
            }

            let order_mode = self.district_order_mode[ped.district as usize];
            let max_dodge = if order_mode {
                MAX_DODGE_OFFSET_M * ORDER_MODE_DODGE_SCALE
            } else {
                MAX_DODGE_OFFSET_M
            };

            let edge = self.graph.edges[ped.edge_idx];
            let pa = self.graph.nodes[ped.from_node].pos;
            let pb = self.graph.nodes[ped.to_node].pos;
            let edx = pb[0] - pa[0];
            let edz = pb[2] - pa[2];
            let horiz_len = edx.hypot(edz).max(1e-4);
            let tx = edx / horiz_len;
            let tz = edz / horiz_len;
            let rx = -tz;
            let rz = tx;

            // Check nearby vehicles via O(1) coarse grid so pedestrians step aside or yield.
            let mut target_dodge = 0.0_f32;
            let mut yielding = false;
            if has_vehicles {
                let min_cx = veh_grid_coord_x(ped.pos[0] - VEHICLE_DODGE_RADIUS_M);
                let max_cx = veh_grid_coord_x(ped.pos[0] + VEHICLE_DODGE_RADIUS_M);
                let min_cz = veh_grid_coord_z(ped.pos[2] - VEHICLE_DODGE_RADIUS_M);
                let max_cz = veh_grid_coord_z(ped.pos[2] + VEHICLE_DODGE_RADIUS_M);
                'veh_cells: for cz in min_cz..=max_cz {
                    let row = cz * VEH_GRID_W;
                    for cx in min_cx..=max_cx {
                        let cell = row + cx;
                        if self.veh_grid_stamp[cell] != veh_gen {
                            continue;
                        }
                        let mut cur = self.veh_grid_head[cell];
                        while cur >= 0 {
                            let v_idx = cur as usize;
                            cur = self.veh_grid_next[v_idx];
                            let vpos = vehicle_positions[v_idx];
                            let vx = vpos[0] - ped.pos[0];
                            let vz = vpos[2] - ped.pos[2];
                            let d_sq = vx * vx + vz * vz;
                            if d_sq < dodge_sq {
                                if d_sq < yield_sq {
                                    yielding = true;
                                }
                                // Step laterally away from the vehicle centerline.
                                let side = vx * rx + vz * rz;
                                target_dodge = if side >= 0.0 { -max_dodge } else { max_dodge };
                                break 'veh_cells;
                            }
                        }
                    }
                }
            }
            let dodge_alpha = (DODGE_LERP_RATE * dt).clamp(0.0, 1.0);
            ped.dodge_offset_m = lerp(ped.dodge_offset_m, target_dodge, dodge_alpha);

            let move_dist = if yielding {
                0.0
            } else {
                ped.speed_mps * dt
            };
            ped.edge_dist_m += move_dist;

            // Handle arriving at `to_node` and choosing next connected edge.
            let mut cur_len = edge.length_m.max(0.01);
            let mut hops = 0_u8;
            let pause_chance = if order_mode {
                NORMAL_CORNER_PAUSE_CHANCE * ORDER_MODE_CORNER_PAUSE_CHANCE_MULT
            } else {
                NORMAL_CORNER_PAUSE_CHANCE
            };
            let pause_mult = if order_mode {
                ORDER_MODE_CORNER_PAUSE_DUR_MULT
            } else {
                1.0
            };
            while ped.edge_dist_m >= cur_len && hops < 3 {
                ped.edge_dist_m -= cur_len;
                let arrived = ped.to_node;
                let prev = ped.from_node;
                let nbrs = &self.graph.adj[arrived];
                if nbrs.is_empty() {
                    ped.edge_dist_m = 0.0;
                    break;
                }
                let chosen = pick_next_edge(nbrs, prev, &mut ped.rng_state);
                ped.from_node = arrived;
                ped.to_node = chosen.0;
                ped.edge_idx = chosen.1;
                cur_len = self.graph.edges[ped.edge_idx].length_m.max(0.01);
                if self.graph.nodes[arrived].is_plaza_or_corner
                    && next_unit_f32(&mut ped.rng_state) < pause_chance
                {
                    ped.pause_secs = lerp(
                        CORNER_PAUSE_MIN_SECS * pause_mult,
                        CORNER_PAUSE_MAX_SECS * pause_mult,
                        next_unit_f32(&mut ped.rng_state),
                    );
                    ped.edge_dist_m = 0.0;
                    break;
                }
                hops += 1;
            }

            let cur_edge = self.graph.edges[ped.edge_idx];
            let na = self.graph.nodes[ped.from_node].pos;
            let nb = self.graph.nodes[ped.to_node].pos;
            let frac = (ped.edge_dist_m / cur_edge.length_m.max(0.01)).clamp(0.0, 1.0);
            let ndx = nb[0] - na[0];
            let ndz = nb[2] - na[2];
            let nlen = ndx.hypot(ndz).max(1e-4);
            let nrx = -ndz / nlen;
            let nrz = ndx / nlen;

            let mut nx = lerp(na[0], nb[0], frac) + nrx * ped.dodge_offset_m;
            let mut nz = lerp(na[2], nb[2], frac) + nrz * ped.dodge_offset_m;
            // On bridges/boardwalk, suppress dodge if it would push off the walkway edge.
            if matches!(cur_edge.kind, PathKind::BridgeWalkway | PathKind::Boardwalk) {
                nx = lerp(na[0], nb[0], frac);
                nz = lerp(na[2], nb[2], frac);
            }
            let ny = sample_edge_surface_y(na[1], cur_edge.mid_y_m, nb[1], frac);

            let step_d = (nx - ped.pos[0]).hypot(nz - ped.pos[2]);
            ped.total_distance_m += step_d;
            self.total_distance_m += step_d;
            ped.pos = [nx, ny, nz];

            let target_yaw = ndx.atan2(ndz);
            let diff = wrap_angle_rad(target_yaw - ped.yaw_rad);
            let turn_rate = if order_mode {
                ORDER_MODE_TURN_RATE_PER_S
            } else {
                NORMAL_TURN_RATE_PER_S
            };
            ped.yaw_rad = wrap_angle_rad(ped.yaw_rad + diff * (turn_rate * dt).clamp(0.0, 1.0));
        }
    }
}

fn pick_next_edge(nbrs: &[(usize, usize)], prev_node: usize, rng_state: &mut u64) -> (usize, usize) {
    let mut forward_count = 0_usize;
    for &(nbr, _) in nbrs {
        if nbr != prev_node {
            forward_count += 1;
        }
    }
    if forward_count == 0 {
        return nbrs[0];
    }
    let pick = (xorshift64(rng_state) as usize) % forward_count;
    let mut seen = 0_usize;
    for &entry in nbrs {
        if entry.0 != prev_node {
            if seen == pick {
                return entry;
            }
            seen += 1;
        }
    }
    nbrs[0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, VecDeque};

    #[test]
    fn pedestrian_sim_deterministic_and_all_seven_districts_populated() {
        let map = IslandMap::new();
        let sim_a = PedestrianTrafficSim::new(&map);
        let sim_b = PedestrianTrafficSim::new(&map);

        assert_eq!(sim_a.pedestrians.len(), sim_b.pedestrians.len());
        assert!(
            (235..=285).contains(&sim_a.pedestrians.len()),
            "expected 235..=285 pedestrians, got {}",
            sim_a.pedestrians.len()
        );
        for (a, b) in sim_a.pedestrians.iter().zip(sim_b.pedestrians.iter()) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.role, b.role);
            assert_eq!(a.pos, b.pos);
            assert_eq!(a.yaw_rad, b.yaw_rad);
        }

        let mut counts: HashMap<District, usize> = HashMap::new();
        for p in &sim_a.pedestrians {
            *counts.entry(p.district).or_insert(0) += 1;
        }
        for plan in &DISTRICT_PED_PLANS {
            let c = counts.get(&plan.district).copied().unwrap_or(0);
            assert_eq!(
                c, plan.target_count,
                "district {:?} pedestrian count mismatch: {c} != {}",
                plan.district, plan.target_count
            );
        }
    }

    #[test]
    fn outdoor_pedestrians_stay_dry_finite_and_move_over_600_ticks() {
        let map = IslandMap::new();
        let mut sim = PedestrianTrafficSim::new(&map);
        let dt = 1.0 / 60.0;

        for tick in 0..600 {
            sim.step(dt, &map, &[]);
            if tick % 60 == 59 {
                for p in &sim.pedestrians {
                    assert!(
                        p.pos.iter().all(|v| v.is_finite()) && p.yaw_rad.is_finite(),
                        "non-finite pedestrian {} at tick {tick}: {:?}",
                        p.id,
                        p.pos
                    );
                    assert!(
                        p.pos[1] > SEA_LEVEL + 0.5,
                        "pedestrian {} fell near/below water y={:.2} at ({:.1}, {:.1})",
                        p.id,
                        p.pos[1],
                        p.pos[0],
                        p.pos[2]
                    );
                    for pond in &map.ponds {
                        let dx = (p.pos[0] - pond.x) / pond.rx_m;
                        let dz = (p.pos[2] - pond.z) / pond.rz_m;
                        if dx * dx + dz * dz < 1.0 {
                            assert!(
                                p.pos[1] > pond.water_y_m + 0.25,
                                "pedestrian {} wet in pond {} at tick {tick}: y={:.2} <= pond={:.2}",
                                p.id,
                                pond.slug,
                                p.pos[1],
                                pond.water_y_m
                            );
                        }
                    }
                }
            }
        }

        let moved_count = sim
            .pedestrians
            .iter()
            .filter(|p| p.total_distance_m > 3.0)
            .count();
        assert!(
            moved_count >= sim.pedestrians.len() * 9 / 10,
            "expected >=90% of pedestrians to traverse >3 m over 10s, got {moved_count}/{}",
            sim.pedestrians.len()
        );
        assert!(sim.total_distance_m > 1500.0);
    }

    #[test]
    fn bridge_walkways_and_boardwalk_exist_and_stay_elevated() {
        let map = IslandMap::new();
        let graph = PedestrianGraph::build(&map);

        let bridge_edges: Vec<&PedestrianEdge> = graph
            .edges
            .iter()
            .filter(|e| e.kind == PathKind::BridgeWalkway)
            .collect();
        let boardwalk_edges: Vec<&PedestrianEdge> = graph
            .edges
            .iter()
            .filter(|e| e.kind == PathKind::Boardwalk)
            .collect();

        assert!(
            bridge_edges.len() >= 30,
            "expected bridge walkway edges across all bridges, got {}",
            bridge_edges.len()
        );
        assert!(
            boardwalk_edges.len() >= 20,
            "expected urban boardwalk edges, got {}",
            boardwalk_edges.len()
        );

        for e in bridge_edges {
            let ya = graph.nodes[e.a].pos[1];
            let yb = graph.nodes[e.b].pos[1];
            assert!(ya > SEA_LEVEL + 1.0 && yb > SEA_LEVEL + 1.0);
        }
        for e in boardwalk_edges {
            let ya = graph.nodes[e.a].pos[1];
            let yb = graph.nodes[e.b].pos[1];
            assert!(ya >= SEAWALL_TOP_MIN_M && yb >= SEAWALL_TOP_MIN_M);
        }
    }

    #[test]
    fn every_landmark_interior_nav_has_connected_valid_waypoints_and_doorways() {
        let map = IslandMap::new();
        for id in LandmarkId::ALL {
            let spec = id.spec();
            let pad_y = map.landmark_pad_heights[id as usize];
            let nav = building_interior_nav(id, [spec.x, pad_y, spec.z], spec.yaw);

            assert!(
                nav.waypoints.len() >= 6,
                "landmark {id:?} has too few waypoints: {}",
                nav.waypoints.len()
            );
            assert!(
                !nav.edges.is_empty(),
                "landmark {id:?} has zero navigation edges"
            );

            for (i, (w, wp_world)) in nav
                .waypoints
                .iter()
                .zip(nav.world_positions.iter())
                .enumerate()
            {
                assert!(
                    w.local_pos.iter().all(|v| v.is_finite())
                        && wp_world.iter().all(|v| v.is_finite()),
                    "landmark {id:?} waypoint {i} has non-finite coord"
                );
                assert!(
                    w.dwell_secs_range[0] >= 0.0
                        && w.dwell_secs_range[1] >= w.dwell_secs_range[0],
                    "landmark {id:?} waypoint {i} invalid dwell range"
                );
            }

            // Check every waypoint has at least one neighbor (no dead orphans).
            for (i, nbrs) in nav.adj.iter().enumerate() {
                assert!(
                    !nbrs.is_empty(),
                    "landmark {id:?} waypoint {i} is isolated"
                );
            }

            // For key enterable hero landmarks, verify single connected component bridging indoor & outdoor.
            if matches!(
                id,
                LandmarkId::AppleOrchardMarket
                    | LandmarkId::CityArtMuseum
                    | LandmarkId::RedBarnWindmill
                    | LandmarkId::StripMall
                    | LandmarkId::Aquarium
                    | LandmarkId::Planetarium
                    | LandmarkId::BotanicalGarden
                    | LandmarkId::WildernessLodge
                    | LandmarkId::SeafoodMarket
                    | LandmarkId::ObservationDome
            ) {
                let has_indoor = nav.waypoints.iter().any(|w| w.is_indoor);
                let has_outdoor = nav.waypoints.iter().any(|w| !w.is_indoor);
                assert!(has_indoor && has_outdoor, "{id:?} must bridge indoor & outdoor");

                let mut visited = vec![false; nav.waypoints.len()];
                let mut q = VecDeque::new();
                visited[0] = true;
                q.push_back(0);
                while let Some(u) = q.pop_front() {
                    for &v in &nav.adj[u] {
                        if !visited[v] {
                            visited[v] = true;
                            q.push_back(v);
                        }
                    }
                }
                assert!(
                    visited.iter().all(|&v| v),
                    "landmark {id:?} interior graph is disconnected"
                );
            }
        }
    }

    #[test]
    fn hero_landmarks_have_nearby_path_walkers_and_bridge_grounding() {
        let map = IslandMap::new();
        let sim = PedestrianTrafficSim::new(&map);

        for id in [
            LandmarkId::AppleOrchardMarket,
            LandmarkId::CityArtMuseum,
            LandmarkId::FountainSquare,
        ] {
            let spec = id.spec();
            let nearby = sim
                .pedestrians
                .iter()
                .filter(|p| (p.pos[0] - spec.x).hypot(p.pos[2] - spec.z) <= 135.0)
                .count();
            assert!(
                nearby >= 1,
                "expected >=1 outdoor path walker within 135 m of {id:?}, got {nearby}"
            );
        }

        // Verify Central Suspension Bridge (`bridges[1]`) walkway and Urban plaza/boardwalk corridors are lively.
        let bridge1_walkers = sim
            .pedestrians
            .iter()
            .filter(|p| edge_near_bay_bridge(&sim.graph, &map, p.edge_idx, 1))
            .count();
        assert!(
            bridge1_walkers >= 4,
            "expected >=4 walkers on Central Suspension Bridge walkway, got {bridge1_walkers}"
        );
        let boardwalk_walkers = sim
            .pedestrians
            .iter()
            .filter(|p| sim.graph.edges[p.edge_idx].kind == PathKind::Boardwalk)
            .count();
        assert!(
            boardwalk_walkers >= 5,
            "expected >=5 walkers on Urban Bayfront Boardwalk, got {boardwalk_walkers}"
        );
        let fs = LandmarkId::FountainSquare.spec();
        let fs_walkers = sim
            .pedestrians
            .iter()
            .filter(|p| (p.pos[0] - fs.x).hypot(p.pos[2] - fs.z) <= 130.0)
            .count();
        assert!(
            fs_walkers >= 5,
            "expected >=5 sidewalk walkers within 130 m of FountainSquare/Museum corridor, got {fs_walkers}"
        );
        let harbor_ave_walkers = sim
            .pedestrians
            .iter()
            .filter(|p| (p.pos[0] - 821.0).hypot(p.pos[2] - 451.0) <= 95.0)
            .count();
        assert!(
            harbor_ave_walkers >= 5,
            "expected >=5 sidewalk walkers along Urban Harbor Avenue near (821, 451), got {harbor_ave_walkers}"
        );

        // Verify elevated pedestrian_surface_y at the midpoint of all 3 bay bridges.
        for b in &map.bridges {
            let mx = (b.start[0] + b.end[0]) * 0.5;
            let mz = (b.start[1] + b.end[1]) * 0.5;
            let sy = pedestrian_surface_y(&map, mx, mz);
            let expected = IslandMap::bridge_deck_y(b, 0.5) + BRIDGE_DECK_HALF_THICK_M;
            assert!(
                (sy - expected).abs() < 0.05,
                "bridge {} midpoint surface_y={sy:.2} != {expected:.2}",
                b.name
            );
        }

        // Verify elevated pedestrian_surface_y and BridgeWalkway edges for all standalone river bridges.
        for rb in &map.river_bridges {
            let mx = (rb.start[0] + rb.end[0]) * 0.5;
            let mz = (rb.start[1] + rb.end[1]) * 0.5;
            let sy = pedestrian_surface_y(&map, mx, mz);
            let expected = IslandMap::river_bridge_deck_y(rb, 0.5) + RIVER_BRIDGE_DECK_TOP_OFFSET_M;
            assert!(
                (sy - expected).abs() < 0.05,
                "river bridge {} midpoint surface_y={sy:.2} != {expected:.2}",
                rb.name
            );
            let has_walkway = sim.graph.edges.iter().enumerate().any(|(idx, e)| {
                if e.kind != PathKind::BridgeWalkway {
                    return false;
                }
                let [ex, ez] = edge_midpoint_xz(&sim.graph, idx);
                point_inside_span_footprint(rb.start, rb.end, rb.half_width, rb.approach_len_m, ex, ez, 2.0)
            });
            assert!(has_walkway, "missing BridgeWalkway edges on river bridge {}", rb.slug);
        }

        // Verify all 10 relocated rail stations emit nearby StationApron edges.
        let station_apron_edges: Vec<[f32; 2]> = sim
            .graph
            .edges
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == PathKind::StationApron)
            .map(|(idx, _)| edge_midpoint_xz(&sim.graph, idx))
            .collect();
        let mut missing_stations = Vec::new();
        for st in &map.stations {
            let has_apron = station_apron_edges
                .iter()
                .any(|p| (p[0] - st.x).hypot(p[1] - st.z) <= 25.0);
            if !has_apron {
                missing_stations.push(format!("{} ({:.1},{:.1})", st.name, st.x, st.z));
            }
        }
        assert!(
            missing_stations.is_empty(),
            "stations missing StationApron walkway: {:?}",
            missing_stations
        );
        eprintln!(
            "PED_GRAPH_STATS nodes={} edges={} river_bridges={} stations={} station_aprons={}",
            sim.graph.nodes.len(),
            sim.graph.edges.len(),
            map.river_bridges.len(),
            map.stations.len(),
            station_apron_edges.len()
        );
    }

    #[test]
    fn order_mode_tightens_dodge_and_advances_unison_phase() {
        let map = IslandMap::new();
        let mut sim = PedestrianTrafficSim::new(&map);
        let p0 = sim.pedestrians[0].pos;
        let d0 = sim.pedestrians[0].district;
        sim.set_district_order_mode(d0, true);
        assert!(sim.district_order_mode(d0));
        let phase_before = sim.unison_phase_rad();
        for _ in 0..30 {
            sim.step(1.0 / 60.0, &map, &[p0]);
        }
        assert_ne!(sim.unison_phase_rad(), phase_before);
        let max_order_dodge = MAX_DODGE_OFFSET_M * ORDER_MODE_DODGE_SCALE + 1e-4;
        assert!(
            sim.pedestrians[0].dodge_offset_m.abs() <= max_order_dodge,
            "order_mode dodge {} exceeded {}",
            sim.pedestrians[0].dodge_offset_m,
            max_order_dodge
        );
    }

    #[test]
    fn cached_pedestrian_heights_match_surface_and_step_survives_non_finite_yaw() {
        let map = IslandMap::new();
        let mut sim = PedestrianTrafficSim::new(&map);

        // Verify cached edge midpoints and interpolated heights track pedestrian_surface_y cleanly.
        for (ei, e) in sim.graph.edges.iter().enumerate().step_by(5) {
            let pa = sim.graph.nodes[e.a].pos;
            let pb = sim.graph.nodes[e.b].pos;
            let mid_x = (pa[0] + pb[0]) * 0.5;
            let mid_z = (pa[2] + pb[2]) * 0.5;
            let exact_mid = pedestrian_surface_y(&map, mid_x, mid_z);
            let cached_mid = sample_edge_surface_y(pa[1], e.mid_y_m, pb[1], 0.5);
            assert!(
                cached_mid.is_finite() && (cached_mid - exact_mid).abs() < 0.55,
                "ped edge {ei} ({:?}): cached_mid={cached_mid:.3} vs exact_mid={exact_mid:.3}",
                e.kind
            );
        }

        // Verify canonical wrap_angle_rad prevents hangs on Inf / huge yaw values.
        sim.pedestrians[0].pause_secs = 0.0;
        sim.pedestrians[0].yaw_rad = f32::INFINITY;
        if sim.pedestrians.len() > 1 {
            sim.pedestrians[1].pause_secs = 0.0;
            sim.pedestrians[1].yaw_rad = 1.0e12;
        }
        let vehicles: Vec<[f32; 3]> = (0..112)
            .map(|i| [-1600.0 + i as f32 * 28.0, 2.0, -500.0 + (i % 16) as f32 * 60.0])
            .collect();
        for _ in 0..10 {
            sim.step(1.0 / 60.0, &map, &vehicles);
        }
        assert!(sim.pedestrians[0].yaw_rad.is_finite());
        if sim.pedestrians.len() > 1 {
            assert!(sim.pedestrians[1].yaw_rad.is_finite());
        }
    }
}
