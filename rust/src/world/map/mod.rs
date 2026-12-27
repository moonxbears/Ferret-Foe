//! Deterministic `4.0 × 2.2 km` master island geography facade (Godot-free).
//!
//! Splits terrain generation cleanly across:
//! - [`coastline`]: domain-warped organic coves, 5-bastion Star Fort headland, offshore sea stacks, `ShoreKind`, and math utilities.
//! - [`heightfield`]: Frontier strata terracing, coastal cliffs, Rural bluff ridge, SW twin waterfall amphitheater, and RidgeCascade cliff escarpment.
//! - [`hydrology`]: canonical stream cross-sections, monotonic downhill water profiles, waterfall drops/plunge pools, pond rims, and valley-carve + embankment terrain sculpting.
//! - [`networks`]: Catmull-Rom road/river/rail splines, Suburban cul-de-sac graph, connected angled Urban/Megalopolis grids, flush bridges, and rail stations.
//! - [`road_spec`]: canonical road corridor cross-sections, layering priorities, shared grid constants, and O(1) CSR spatial-hashed roadbed grading/clearance index.
//! - [`map_render`]: spatially accelerated master map RGBA and terrain shader SDF control textures.

pub mod building_pads;
pub mod coastline;
pub mod heightfield;
pub mod hydrology;
pub mod map_render;
pub mod networks;
pub mod road_spec;

pub use building_pads::{BuildingPadIndex, BuildingPadSpec};

pub use coastline::{
    SEA_LEVEL, SEA_STACKS, ShoreKind, WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W, lerp, lerp_rgb,
    smoothstep,
};
pub use hydrology::{
    HydrologyIndex, PlungePoolSpec, StreamHydrologySpec, StreamId, WaterfallDropSpec,
    pond_organic_radius, pond_radius_scale, pond_shape_phase, stream_half_widths_at, stream_spec,
};
pub use map_render::{TerrainControlMaps, render_master_map_rgba, render_terrain_control_maps};
pub use networks::{
    CulDeSacBulb, CulDeSacLot, STATION_HALF_L_M, STATION_HALF_W_M, STATION_LATERAL_OFFSET_M,
    is_angled_grid_road, rotate_grid_xz, station_platform_contains,
};
pub use road_spec::{
    CURB_BEVEL_M, CURB_HEIGHT_M, CURB_ONLY_W_M, CURB_OUTER_BEVEL_M, CorridorDisc, CorridorSegment,
    MEGA_GRID_ANGLE_RAD, MEGA_GRID_PERIOD_M, MEGA_GRID_PHASE_M, RAIL_BALLAST_HALF_W_M,
    RoadCorridorIndex, RoadCorridorKind, RoadCorridorProfile, SIDEWALK_BRICK_W_SUBURBAN_M,
    SIDEWALK_BRICK_W_URBAN_M, SIDEWALK_INNER_CURB_W_M, SIDEWALK_OUTER_CURB_W_M,
    SIDEWALK_SURFACE_Y_M, SKYLINE_SPIRE_PLINTH_EXTRA_M, SKYLINE_SPIRE_YAW_RAD,
    URBAN_GRID_ANGLE_RAD, URBAN_GRID_PERIOD_M, URBAN_GRID_PHASE_M, corridor_profile,
};

use crate::world::landmarks::{LANDMARKS, LandmarkId};
use std::collections::HashMap;

/// Width/depth of one streamed terrain chunk in meters (single canonical source for map bucketing & chunk builder).
pub const TERRAIN_CHUNK_SIZE_M: f32 = 160.0;
/// Alias of [`TERRAIN_CHUNK_SIZE_M`] for concise module imports.
pub const CHUNK_SIZE: f32 = TERRAIN_CHUNK_SIZE_M;

const RAIL_MAIN_SAMPLE_COUNT: usize = 220;
const RAIL_MEGA_SAMPLE_COUNT: usize = 150;
const RAIL_TIE_MIN_Y_ABOVE_SEA_M: f32 = 1.0;
const RAIL_TIE_Y_OFFSET_M: f32 = 0.14;
const SPIRE_PAD_MIN_H_M: f32 = 4.5;
const SPIRE_PAD_EXTRA_M: f32 = 4.2;
const SPIRE_PAD_FEATHER_M: f32 = 12.0;
const SPIRE_PAD_GATE_FEATHER_M: f32 = 3.5;

/// Named inland freshwater pond or alpine tarn rendered on the atlas and carved into terrain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PondSpec {
    pub name: &'static str,
    pub slug: &'static str,
    pub x: f32,
    pub z: f32,
    pub rx_m: f32,
    pub rz_m: f32,
    pub water_y_m: f32,
}

/// Three canonical freshwater ponds digitized directly from the reference master map.
const ISLAND_PONDS: &[(&str, &str, f32, f32, f32, f32)] = &[
    ("Frontier Alpine Tarn", "frontier_alpine_tarn", -1285.0, 290.0, 36.0, 26.0),
    ("Suburban North Pond", "suburban_north_pond", 398.0, -618.0, 26.0, 32.0),
    ("Suburban Central Park Pond", "suburban_central_park_pond", 225.0, -195.0, 34.0, 22.0),
];

/// Piecewise-linear curve evaluator over `(z_m, x_m)` knots.
#[inline]
fn eval_seam_x(knots: &[[f32; 2]], z: f32) -> f32 {
    if z <= knots[0][0] {
        return knots[0][1];
    }
    for w in knots.windows(2) {
        if z <= w[1][0] {
            let t = smoothstep(w[0][0], w[1][0], z);
            return lerp(w[0][1], w[1][1], t);
        }
    }
    knots[knots.len() - 1][1]
}

const FRONTIER_RURAL_SEAM_ZX: &[[f32; 2]] = &[
    [-950.0, -720.0],
    [-650.0, -700.0],
    [-430.0, -765.0],
    [-200.0, -860.0],
    [40.0, -895.0],
    [280.0, -865.0],
    [520.0, -775.0],
    [900.0, -700.0],
];

const RURAL_RURBAN_SEAM_ZX: &[[f32; 2]] = &[
    [-950.0, -210.0],
    [-650.0, -220.0],
    [-450.0, -260.0],
    [-200.0, -295.0],
    [50.0, -300.0],
    [300.0, -260.0],
    [550.0, -185.0],
    [880.0, -170.0],
];

const RURBAN_SUBURBAN_SEAM_ZX: &[[f32; 2]] = &[
    [-850.0, 35.0],
    [-500.0, 30.0],
    [-300.0, -55.0],
    [-80.0, -95.0],
    [180.0, -68.0],
    [420.0, -32.0],
    [580.0, -58.0],
    [880.0, -95.0],
];

const SUBURBAN_PERI_SEAM_ZX: &[[f32; 2]] = &[
    [-850.0, 505.0],
    [-620.0, 515.0],
    [-420.0, 492.0],
    [-200.0, 468.0],
    [40.0, 445.0],
    [250.0, 442.0],
    [410.0, 422.0],
    [515.0, 385.0],
];

const PERI_URBAN_SEAM_ZX: &[[f32; 2]] = &[
    [-850.0, 585.0],
    [-620.0, 580.0],
    [-420.0, 565.0],
    [-200.0, 558.0],
    [20.0, 550.0],
    [240.0, 540.0],
    [410.0, 512.0],
    [510.0, 488.0],
    [605.0, 510.0],
    [690.0, 585.0],
    [820.0, 650.0],
];

/// Canonical pure district classification digitized directly from the curved seams in the reference master map.
pub(crate) fn classify_district_at(x: f32, z: f32) -> District {
    if coastline::land_mask(x, z) <= 0.0 {
        return District::Ocean;
    }
    let ch_x = coastline::channel_center_x(z);
    if x > ch_x {
        return District::Megalopolis;
    }

    if x < eval_seam_x(FRONTIER_RURAL_SEAM_ZX, z) {
        return District::Frontier;
    }
    if x < eval_seam_x(RURAL_RURBAN_SEAM_ZX, z) {
        return District::Rural;
    }

    // South Suburban coastal peninsula south of the highway strip stays Suburban west of Urban.
    let peri_x = eval_seam_x(PERI_URBAN_SEAM_ZX, z);
    if x >= peri_x {
        return District::Urban;
    }

    if x < eval_seam_x(RURBAN_SUBURBAN_SEAM_ZX, z) {
        return District::Rurban;
    }

    // Narrow Peri-Urban commercial belt hugging west of the Orange Highway down to the Strip Mall turn.
    if z <= 515.0 && x >= eval_seam_x(SUBURBAN_PERI_SEAM_ZX, z) {
        return District::PeriUrban;
    }
    if z > 515.0 && z <= 610.0 && x >= peri_x - 75.0 && x >= 440.0 {
        return District::PeriUrban;
    }

    District::Suburban
}

/// Canonical district classification matching `terrain.gdshader` bits `0..2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum District {
    Ocean = 0,
    Frontier = 1,
    Rural = 2,
    Rurban = 3,
    Suburban = 4,
    PeriUrban = 5,
    Urban = 6,
    Megalopolis = 7,
}

impl District {
    /// Full display name of the district.
    pub fn name(self) -> &'static str {
        match self {
            District::Ocean => "Open Bay & Ocean",
            District::Frontier => "Frontier (PLSS)",
            District::Rural => "Rural (T2)",
            District::Rurban => "Rurban Belt",
            District::Suburban => "Suburban (T3)",
            District::PeriUrban => "Peri-Urban Belt",
            District::Urban => "Urban (T4)",
            District::Megalopolis => "Megalopolis (T5/T6)",
        }
    }

    /// Compact map/HUD label.
    pub fn short_label(self) -> &'static str {
        match self {
            District::Ocean => "Ocean",
            District::Frontier => "Frontier",
            District::Rural => "Rural",
            District::Rurban => "Rurban",
            District::Suburban => "Suburban",
            District::PeriUrban => "Peri-Urban",
            District::Urban => "Urban",
            District::Megalopolis => "Megalopolis",
        }
    }

    /// Stylized cartographic tint RGB in linear-friendly `0..1`.
    pub fn map_color(self) -> [f32; 3] {
        match self {
            District::Ocean => [0.34, 0.67, 0.84],
            District::Frontier => [0.54, 0.69, 0.45],
            District::Rural => [0.85, 0.82, 0.48],
            District::Rurban => [0.74, 0.80, 0.56],
            District::Suburban => [0.88, 0.79, 0.58],
            District::PeriUrban => [0.83, 0.66, 0.52],
            District::Urban => [0.79, 0.59, 0.52],
            District::Megalopolis => [0.64, 0.66, 0.70],
        }
    }
}

/// Identifier of one of the two closed rail loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailLoopId {
    MainLoop = 0,
    MegalopolisLoop = 1,
}

/// Surface water body kind at a world `(x, z)` sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WaterBodyKind {
    #[default]
    None,
    Ocean,
    River,
    Pond,
}

/// Canonical surface water sample returned by [`IslandMap::water_surface_at`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterSurfaceSample {
    /// World-space water surface elevation in meters.
    pub surface_y_m: f32,
    /// Horizontal surface current velocity `(vx, vz)` in meters per second.
    pub flow_vel_xz_mps: [f32; 2],
    /// Classification of the water body covering `(x, z)`.
    pub body_kind: WaterBodyKind,
    /// World-space seabed or riverbed elevation in meters.
    pub seabed_y_m: f32,
}

impl Default for WaterSurfaceSample {
    fn default() -> Self {
        Self {
            surface_y_m: SEA_LEVEL,
            flow_vel_xz_mps: [0.0, 0.0],
            body_kind: WaterBodyKind::None,
            seabed_y_m: SEA_LEVEL,
        }
    }
}

const POND_WATER_EDGE_SCALE: f32 = 1.03;
const RIVER_SURFACE_EDGE_TOL_M: f32 = 0.85;
const PLUNGE_POOL_SURFACE_EDGE_TOL_M: f32 = 0.85;
const PLUNGE_POOL_OUTFLOW_SPEED_MPS: f32 = 1.4;
const RIVER_MIN_SWIM_DEPTH_M: f32 = hydrology::RIVER_MIN_SWIM_DEPTH_M;
const OCEAN_MIN_SEABED_Y_M: f32 = -14.2;

/// Structural descriptor for one bay-crossing bridge span.
#[derive(Debug, Clone, Copy)]
pub struct BridgeSpec {
    pub name: &'static str,
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub deck_height: f32,
    pub arch_extra: f32,
    pub half_width: f32,
    pub has_suspension_towers: bool,
}

/// Structural descriptor for one standalone paved river-crossing bridge span (excluding `CoveredBridge`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiverBridgeSpec {
    pub name: &'static str,
    pub slug: &'static str,
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub deck_height: f32,
    pub arch_extra: f32,
    pub half_width: f32,
    pub approach_len_m: f32,
    pub is_highway: bool,
}

/// Metadata descriptor parallel to `IslandMap::secondary_roads` for standalone scene baking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondaryRoadMeta {
    pub name: String,
    pub slug: String,
    pub kind: RoadCorridorKind,
}

/// Named angled street-grid line composed of one or more trimmed connected polylines.
#[derive(Debug, Clone, PartialEq)]
pub struct GridStreetSpec {
    pub name: String,
    pub slug: String,
    pub is_u_line: bool,
    pub grid_k: i32,
    pub spans: Vec<Vec<[f32; 2]>>,
}

/// Pre-snapped station platform descriptor along one of the two closed rail loops.
#[derive(Debug, Clone, Copy)]
pub struct RailStation {
    pub name: &'static str,
    pub loop_id: RailLoopId,
    pub t: f32,
    pub x: f32,
    pub z: f32,
    /// World X center of the station platform (offset laterally from track).
    pub plat_x: f32,
    /// World Z center of the station platform (offset laterally from track).
    pub plat_z: f32,
    /// Platform facing yaw around `+Y` in radians.
    pub plat_yaw_rad: f32,
}

/// Precomputed pure-Rust placement for one rail tie strip inside a terrain chunk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailTiePlacement {
    /// World-space X center in meters.
    pub x: f32,
    /// World-space Y center in meters.
    pub y: f32,
    /// World-space Z center in meters.
    pub z: f32,
    /// Heading around +Y in radians (`dx.atan2(dz)`).
    pub yaw_rad: f32,
}

/// Immutable generated representation of the entire `4.0 × 2.2 km` master island.
#[derive(Debug, Clone)]
pub struct IslandMap {
    pub river_main: Vec<[f32; 2]>,
    pub river_branch_n: Vec<[f32; 2]>,
    pub river_branch_s: Vec<[f32; 2]>,
    pub waterfall_west: Vec<[f32; 2]>,
    pub waterfall_east: Vec<[f32; 2]>,
    pub ridge_cascade: Vec<[f32; 2]>,
    pub river_main_y: Vec<f32>,
    pub river_branch_n_y: Vec<f32>,
    pub river_branch_s_y: Vec<f32>,
    pub waterfall_west_y: Vec<f32>,
    pub waterfall_east_y: Vec<f32>,
    pub ridge_cascade_y: Vec<f32>,
    pub highway: Vec<[f32; 2]>,
    pub secondary_roads: Vec<Vec<[f32; 2]>>,
    /// Parallel metadata (`name`, `slug`, `kind`) for every polyline in `secondary_roads`.
    pub secondary_road_meta: Vec<SecondaryRoadMeta>,
    /// Rotated `39 deg`, `82 m`-pitch Urban street-grid polylines cleared of landmarks, bridges, and highways.
    pub urban_grid_roads: Vec<Vec<[f32; 2]>>,
    /// Rotated `18 deg`, `68 m`-pitch Megalopolis street-grid polylines cleared of landmarks, bridges, highways, and spires.
    pub mega_grid_roads: Vec<Vec<[f32; 2]>>,
    /// Named Urban street-grid lines grouping trimmed connected spans for standalone scene baking.
    pub urban_grid_streets: Vec<GridStreetSpec>,
    /// Named Megalopolis street-grid lines grouping trimmed connected spans for standalone scene baking.
    pub mega_grid_streets: Vec<GridStreetSpec>,
    pub culdesac_collectors: Vec<Vec<[f32; 2]>>,
    pub culdesac_stems: Vec<Vec<[f32; 2]>>,
    pub culdesac_bulbs: Vec<CulDeSacBulb>,
    pub culdesac_lots: Vec<CulDeSacLot>,
    pub rail_main: Vec<[f32; 2]>,
    pub rail_mega: Vec<[f32; 2]>,
    pub rail_cross_bay_link: Vec<[f32; 2]>,
    pub rail_main_len: f32,
    pub rail_mega_len: f32,
    pub bridges: [BridgeSpec; 3],
    /// Standalone paved river-crossing bridges (excluding `CoveredBridge`).
    pub river_bridges: Vec<RiverBridgeSpec>,
    pub stations: Vec<RailStation>,
    /// Cached flattened pad elevations for all 33 landmarks indexed by `LandmarkId as usize`.
    pub landmark_pad_heights: [f32; LandmarkId::COUNT],
    /// Cached flattened plaza pad elevations for all `SKYLINE_SPIRES`.
    pub spire_pad_heights: Vec<f32>,
    /// O(1) CSR spatial-hashed road corridor index driving terrain roadbed grading and full-width clearances.
    pub road_corridor: RoadCorridorIndex,
    /// O(1) CSR spatial-hashed enterable building lot pad index for smooth hillside terracing.
    pub building_pads: BuildingPadIndex,
    /// Precomputed freshwater ponds & alpine tarn visible on the master atlas.
    pub ponds: Vec<PondSpec>,
    /// Canonical unified hydrology index (streams, waterfall drops, plunge pools, ponds, valley sculpting).
    pub hydrology: HydrologyIndex,
    /// Pre-bucketed rail tie placements keyed by `(cx, cz)` terrain chunk coordinates.
    pub rail_tie_buckets: HashMap<(i32, i32), Vec<RailTiePlacement>>,
}

impl Default for IslandMap {
    fn default() -> Self {
        Self::new()
    }
}

impl IslandMap {
    /// Construct the deterministic master island, precomputing pads, river profiles, stations, and rail tie buckets.
    pub fn new() -> Self {
        let net = networks::build_network_layout();

        let mut map = Self {
            river_main: net.river_main,
            river_branch_n: net.river_branch_n,
            river_branch_s: net.river_branch_s,
            waterfall_west: net.waterfall_west,
            waterfall_east: net.waterfall_east,
            ridge_cascade: net.ridge_cascade,
            river_main_y: Vec::new(),
            river_branch_n_y: Vec::new(),
            river_branch_s_y: Vec::new(),
            waterfall_west_y: Vec::new(),
            waterfall_east_y: Vec::new(),
            ridge_cascade_y: Vec::new(),
            highway: net.highway,
            secondary_roads: net.secondary_roads,
            secondary_road_meta: net.secondary_road_meta,
            urban_grid_roads: net.urban_grid_roads,
            mega_grid_roads: net.mega_grid_roads,
            urban_grid_streets: net.urban_grid_streets,
            mega_grid_streets: net.mega_grid_streets,
            culdesac_collectors: net.culdesac_collectors,
            culdesac_stems: net.culdesac_stems,
            culdesac_bulbs: net.culdesac_bulbs,
            culdesac_lots: net.culdesac_lots,
            rail_main: net.rail_main,
            rail_mega: net.rail_mega,
            rail_cross_bay_link: net.rail_cross_bay_link,
            rail_main_len: net.rail_main_len,
            rail_mega_len: net.rail_mega_len,
            bridges: net.bridges,
            river_bridges: net.river_bridges,
            stations: net.stations,
            landmark_pad_heights: [0.0; LandmarkId::COUNT],
            spire_pad_heights: Vec::new(),
            road_corridor: RoadCorridorIndex::empty(),
            building_pads: BuildingPadIndex::empty(),
            ponds: Vec::new(),
            hydrology: HydrologyIndex::empty(),
            rail_tie_buckets: HashMap::new(),
        };

        map.landmark_pad_heights = heightfield::compute_landmark_pad_heights(&map);
        map.spire_pad_heights = crate::world::districts::SKYLINE_SPIRES
            .iter()
            .map(|&(sx, sz, _, _)| map.raw_height(sx, sz).max(SPIRE_PAD_MIN_H_M))
            .collect();
        map.ponds = hydrology::compute_pond_specs(ISLAND_PONDS, |x, z| map.height_base_with_pads(x, z));
        let (main_y, branch_n_y, branch_s_y, wf_west_y, wf_east_y, ridge_y) =
            hydrology::build_all_stream_profiles(
                &map.river_main,
                &map.river_branch_n,
                &map.river_branch_s,
                &map.waterfall_west,
                &map.waterfall_east,
                &map.ridge_cascade,
                &map.ponds,
                &|x, z| map.height_base_with_pads(x, z),
            );
        map.river_main_y = main_y;
        map.river_branch_n_y = branch_n_y;
        map.river_branch_s_y = branch_s_y;
        map.waterfall_west_y = wf_west_y;
        map.waterfall_east_y = wf_east_y;
        map.ridge_cascade_y = ridge_y;
        map.hydrology = HydrologyIndex::build(
            [
                (StreamId::RiverMain, &map.river_main, &map.river_main_y),
                (StreamId::RiverBranchNorth, &map.river_branch_n, &map.river_branch_n_y),
                (StreamId::RiverBranchSouth, &map.river_branch_s, &map.river_branch_s_y),
                (StreamId::WaterfallWest, &map.waterfall_west, &map.waterfall_west_y),
                (StreamId::WaterfallEast, &map.waterfall_east, &map.waterfall_east_y),
                (StreamId::RidgeCascade, &map.ridge_cascade, &map.ridge_cascade_y),
            ],
            map.ponds.clone(),
        );
        networks::finalize_river_bridge_heights(&mut map);
        // Build O(1) roadbed grading & clearance index after landmark pads, spire pads, river profiles, and river bridges settle.
        map.road_corridor = networks::build_road_corridor_index(&map);
        // Build O(1) hillside building lot pad index after roadbed grading settles (roads/rails strictly dominate lots).
        map.building_pads = building_pads::BuildingPadIndex::build(
            crate::world::districts::collect_enterable_building_pads(&map),
        );

        map.rail_tie_buckets = map.build_rail_tie_buckets();
        map
    }

    fn build_rail_tie_buckets(&self) -> HashMap<(i32, i32), Vec<RailTiePlacement>> {
        let mut buckets: HashMap<(i32, i32), Vec<RailTiePlacement>> = HashMap::new();
        for (loop_pts, samples) in [
            (&self.rail_main, RAIL_MAIN_SAMPLE_COUNT),
            (&self.rail_mega, RAIL_MEGA_SAMPLE_COUNT),
        ] {
            let n = loop_pts.len();
            if n < 2 {
                continue;
            }
            for i in 0..samples {
                let t = i as f32 / samples as f32;
                let (p, dir) = networks::sample_closed_polyline(loop_pts, t);
                let yaw_rad = dir[0].atan2(dir[1]);
                let ry = self
                    .height(p[0], p[1])
                    .max(SEA_LEVEL + RAIL_TIE_MIN_Y_ABOVE_SEA_M)
                    + RAIL_TIE_Y_OFFSET_M;
                let key = (
                    (p[0] / TERRAIN_CHUNK_SIZE_M).floor() as i32,
                    (p[1] / TERRAIN_CHUNK_SIZE_M).floor() as i32,
                );
                buckets.entry(key).or_default().push(RailTiePlacement {
                    x: p[0],
                    y: ry,
                    z: p[1],
                    yaw_rad,
                });
            }
        }
        buckets
    }

    /// Return pre-bucketed rail tie placements belonging to terrain chunk `(cx, cz)`.
    #[inline]
    pub fn rail_ties_in_chunk(&self, cx: i32, cz: i32) -> &[RailTiePlacement] {
        self.rail_tie_buckets
            .get(&(cx, cz))
            .map_or(&[], Vec::as_slice)
    }

    /// Channel centerline X coordinate separating Urban (west) and Megalopolis (east).
    #[inline]
    pub fn channel_center_x(z: f32) -> f32 {
        coastline::channel_center_x(z)
    }

    /// Half-width of the bay channel separating Urban and Megalopolis.
    #[inline]
    pub fn channel_half_width(z: f32) -> f32 {
        coastline::channel_half_width(z)
    }

    /// Signed distance-like island land mask (`> 0` land, `< 0` ocean/bay).
    #[inline]
    pub fn land_mask(&self, x: f32, z: f32) -> f32 {
        coastline::land_mask(x, z)
    }

    /// Whether world `(x, z)` lies above sea-level land mask.
    #[inline]
    pub fn is_land(&self, x: f32, z: f32) -> bool {
        self.land_mask(x, z) > 0.0
    }

    /// Classify shoreline geology at `(x, z)`.
    pub fn shore_kind_at(&self, x: f32, z: f32) -> ShoreKind {
        let dist = self.district_at(x, z);
        let n = self.normal(x, z);
        let slope = 1.0 - n[1].clamp(0.0, 1.0);
        coastline::classify_shore_kind(x, z, dist, slope)
    }

    /// Distance to nearest river/waterfall centerline, nominal half-width, and whether it is `river_main`.
    pub fn river_dist(&self, x: f32, z: f32) -> (f32, f32, bool) {
        let (d_sq, rw, is_main, _) = self.hydrology.nearest_stream(x, z);
        (d_sq.sqrt(), rw, is_main)
    }

    /// Monotonic downhill water surface Y for the nearest river or waterfall stream at `(x, z)`.
    pub fn river_water_y(&self, x: f32, z: f32) -> f32 {
        let (_, _, _, id) = self.hydrology.nearest_stream(x, z);
        if let Some(entry) = self.hydrology.streams.get(id as usize) {
            hydrology::project_onto_stream(entry, x, z).1
        } else {
            hydrology::RIVER_MOUTH_Y_M
        }
    }

    /// Canonical water query returning surface elevation, downhill current velocity, body kind, and seabed floor.
    pub fn water_surface_at(&self, x: f32, z: f32) -> WaterSurfaceSample {
        let terrain_y = self.height(x, z);
        let mask = self.land_mask(x, z);

        // 1. Freshwater ponds & alpine tarn (AABB pre-check + exact organic boundary + submerged-bed guard).
        for (idx, p) in self.ponds.iter().enumerate() {
            if let Some(&aabb) = self.hydrology.pond_aabbs.get(idx) {
                if !hydrology::aabb_contains(aabb, x, z) {
                    continue;
                }
            }
            let (q, _) = pond_organic_radius(p, x, z);
            if q <= POND_WATER_EDGE_SCALE && terrain_y < p.water_y_m + 0.08 {
                return WaterSurfaceSample {
                    surface_y_m: p.water_y_m,
                    flow_vel_xz_mps: [0.0, 0.0],
                    body_kind: WaterBodyKind::Pond,
                    seabed_y_m: terrain_y.min(p.water_y_m - 0.5),
                };
            }
        }

        // 2. Carved inland waterfall plunge pools.
        for (idx, pool) in self.hydrology.plunge_pools.iter().enumerate() {
            if pool.is_ocean_pool {
                continue;
            }
            if let Some(&aabb) = self.hydrology.pool_aabbs.get(idx) {
                if !hydrology::aabb_contains(aabb, x, z) {
                    continue;
                }
            }
            let r_limit = pool.wetted_radius_m + PLUNGE_POOL_SURFACE_EDGE_TOL_M;
            let dx = x - pool.cx;
            let dz = z - pool.cz;
            if dx * dx + dz * dz <= r_limit * r_limit && terrain_y < pool.water_y_m + 0.08 {
                return WaterSurfaceSample {
                    surface_y_m: pool.water_y_m,
                    flow_vel_xz_mps: [
                        pool.fwd_xz[0] * PLUNGE_POOL_OUTFLOW_SPEED_MPS,
                        pool.fwd_xz[1] * PLUNGE_POOL_OUTFLOW_SPEED_MPS,
                    ],
                    body_kind: WaterBodyKind::River,
                    seabed_y_m: terrain_y.min(pool.water_y_m - RIVER_MIN_SWIM_DEPTH_M),
                };
            }
        }

        // 3. Flowing rivers, tributaries, cascades, and waterfall streams (AABB pre-check + multi-stream aware + dry-bank guard).
        let mut best_stream: Option<(f32, f32, [f32; 2], StreamId)> = None;
        for entry in &self.hydrology.streams {
            if !hydrology::aabb_contains(entry.aabb, x, z) {
                continue;
            }
            let (d_sq, wy, frac, tangent) = hydrology::project_onto_stream(entry, x, z);
            let (wetted_hw, _) = stream_half_widths_at(entry.id, frac);
            let limit = wetted_hw + RIVER_SURFACE_EDGE_TOL_M;
            if d_sq < limit * limit {
                let surface_y_m = SEA_LEVEL.max(wy);
                if terrain_y < surface_y_m + 0.08 {
                    let better = match best_stream {
                        None => true,
                        Some((best_d_sq, _, _, _)) => d_sq < best_d_sq,
                    };
                    if better {
                        best_stream = Some((d_sq, surface_y_m, tangent, entry.id));
                    }
                }
            }
        }
        if let Some((_, surface_y_m, tangent, id)) = best_stream {
            // Once a coastal outlet has reached open ocean below SEA_LEVEL, classify as Ocean.
            if !(id.has_ocean_outlet() && surface_y_m <= SEA_LEVEL + 0.05 && mask <= 0.0) {
                let speed = stream_spec(id).flow_speed_mps;
                return WaterSurfaceSample {
                    surface_y_m,
                    flow_vel_xz_mps: [tangent[0] * speed, tangent[1] * speed],
                    body_kind: WaterBodyKind::River,
                    seabed_y_m: terrain_y.min(surface_y_m - RIVER_MIN_SWIM_DEPTH_M),
                };
            }
        }

        // 4. Open ocean, bay channel, and carved submerged coastal coves.
        if mask <= 0.0 || (mask < 0.10 && terrain_y < SEA_LEVEL - 0.02) {
            return WaterSurfaceSample {
                surface_y_m: SEA_LEVEL,
                flow_vel_xz_mps: [0.0, 0.0],
                body_kind: WaterBodyKind::Ocean,
                seabed_y_m: terrain_y.max(OCEAN_MIN_SEABED_Y_M),
            };
        }

        WaterSurfaceSample {
            surface_y_m: SEA_LEVEL,
            flow_vel_xz_mps: [0.0, 0.0],
            body_kind: WaterBodyKind::None,
            seabed_y_m: terrain_y,
        }
    }

    /// Water body classification at world `(x, z)`.
    #[inline]
    pub fn water_kind_at(&self, x: f32, z: f32) -> WaterBodyKind {
        self.water_surface_at(x, z).body_kind
    }

    /// Distance from `(x, z)` to main highway centerline in meters.
    pub fn highway_dist(&self, x: f32, z: f32) -> f32 {
        coastline::polyline_dist(&self.highway, x, z, false)
    }

    /// Distance from `(x, z)` to nearest secondary road, Frontier trail, or Urban/Megalopolis grid street centerline in meters.
    pub fn secondary_road_dist(&self, x: f32, z: f32) -> f32 {
        let mut best_sq = f32::MAX;
        for group in [&self.secondary_roads, &self.urban_grid_roads, &self.mega_grid_roads] {
            for road in group {
                let d_sq = coastline::polyline_dist_sq(road, x, z, false);
                if d_sq < best_sq {
                    best_sq = d_sq;
                }
            }
        }
        best_sq.sqrt()
    }

    /// Minimum distance from `(x, z)` to any Suburban cul-de-sac collector, stem, or bulb asphalt edge.
    pub fn culdesac_dist(&self, x: f32, z: f32) -> f32 {
        networks::culdesac_dist_from_graph(
            &self.culdesac_collectors,
            &self.culdesac_stems,
            &self.culdesac_bulbs,
            x,
            z,
        )
    }

    /// Distance from `(x, z)` to nearest rail spline (`rail_main`, `rail_mega`, or cross-bay rail bridge link).
    pub fn rail_dist(&self, x: f32, z: f32) -> f32 {
        let d1_sq = coastline::polyline_dist_sq(&self.rail_main, x, z, true);
        let d2_sq = coastline::polyline_dist_sq(&self.rail_mega, x, z, true);
        let d3_sq = coastline::polyline_dist_sq(&self.rail_cross_bay_link, x, z, false);
        d1_sq.min(d2_sq).min(d3_sq).sqrt()
    }

    /// Canonical district at world `(x, z)`.
    pub fn district_at(&self, x: f32, z: f32) -> District {
        classify_district_at(x, z)
    }

    /// Blend cached landmark pads and skyline spire plaza pads over `h`, returning `(height, pad_gate)`.
    fn apply_pad_blends(&self, x: f32, z: f32, mask: f32, mut h: f32) -> (f32, f32) {
        let mut pad_gate = 1.0_f32;
        for (i, spec) in LANDMARKS.iter().enumerate() {
            let outer = spec.flatten_radius + 28.0;
            let dx = x - spec.x;
            let dz = z - spec.z;
            let dist_sq = dx * dx + dz * dz;
            if dist_sq < outer * outer {
                let dist = dist_sq.sqrt();
                let target_h = self.landmark_pad_heights[i];
                let flat_r = spec.flatten_radius * 0.96;
                let t = smoothstep(outer, flat_r, dist);
                h = lerp(h, target_h, t);
                let bcr = spec.id.building_clear_radius_m();
                if bcr > 0.0 {
                    let gate_r = bcr.max(flat_r);
                    let g = smoothstep(gate_r, gate_r + 4.0, dist);
                    pad_gate = pad_gate.min(g);
                }
            }
        }
        if mask > 0.05 && !self.spire_pad_heights.is_empty() {
            let (sa, ca) = MEGA_GRID_ANGLE_RAD.sin_cos();
            for (i, &(sx, sz, sw, _)) in crate::world::districts::SKYLINE_SPIRES.iter().enumerate() {
                let half_plinth = sw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5;
                let flat_half = half_plinth + SPIRE_PAD_EXTRA_M;
                let max_r = (flat_half + SPIRE_PAD_FEATHER_M) * std::f32::consts::SQRT_2;
                let dx = x - sx;
                let dz = z - sz;
                if dx * dx + dz * dz >= max_r * max_r {
                    continue;
                }
                // Rotated square SDF in the Megalopolis grid frame keeps all 4 plinth corners
                // and the 3.70 m front entry ramp toe level without encroaching on adjacent streets.
                let lu = (dx * ca + dz * sa).abs();
                let lv = (-dx * sa + dz * ca).abs();
                let box_d = (lu - flat_half).max(0.0).hypot((lv - flat_half).max(0.0));
                if box_d < SPIRE_PAD_FEATHER_M {
                    let target_h = self.spire_pad_heights[i];
                    let t = smoothstep(SPIRE_PAD_FEATHER_M, 0.0, box_d);
                    h = lerp(h, target_h, t);
                    let g = smoothstep(0.0, SPIRE_PAD_GATE_FEATHER_M, box_d);
                    pad_gate = pad_gate.min(g);
                }
            }
        }
        (h, pad_gate)
    }

    /// Terrain surface height at `(x, z)` in meters (`SEA_LEVEL = 0.0`).
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let mask = self.land_mask(x, z);
        let base_h = self.raw_height_with_mask(x, z, mask);
        let (h_pads, pad_gate) = self.apply_pad_blends(x, z, mask, base_h);

        // Unified valley-carve + broad-embankment hydrology pass (multi-stream confluences,
        // plunge pools, coastal outlets, and pond rims).
        let mut h = self
            .hydrology
            .sculpt_terrain_height(x, z, mask, h_pads, pad_gate);

        // O(1) spatial-hashed roadbed & building lot grading: runs strictly outside carved
        // water channels, dry river bank crests, plunge pool rims, and pond rims.
        if mask > 0.005 && h > 1.5 && pad_gate > 0.001 {
            let coastal_gate = smoothstep(0.005, 0.030, mask).max(smoothstep(3.0, 8.0, h));
            let hydro_gate = self.hydrology.road_and_lot_gate(x, z);
            let blend_gate = pad_gate * coastal_gate * hydro_gate;
            if blend_gate > 0.001 {
                h = self.road_corridor.grade_terrain_height(x, z, h, blend_gate);
                if self.building_pads.has_nearby(x, z) {
                    let road_clr = self.road_corridor.query_outer_clearance(x, z, 3.0).0;
                    let road_gate = smoothstep(0.15, 2.2, road_clr);
                    if road_gate > 0.001 {
                        let rail_gate = smoothstep(
                            RAIL_BALLAST_HALF_W_M + 0.8,
                            RAIL_BALLAST_HALF_W_M + 3.5,
                            self.rail_dist(x, z),
                        );
                        let lot_gate = blend_gate * road_gate * rail_gate;
                        if lot_gate > 0.001 {
                            h = self.building_pads.grade_terrain_height(x, z, h, lot_gate);
                        }
                    }
                }
            }
        }

        h
    }

    /// Base terrain height including landmark/spire pads and canonical hydrology valley sculpting,
    /// without roadbed or building lot grading (used when sampling bridge & road elevations).
    pub(crate) fn height_with_hydrology(&self, x: f32, z: f32) -> f32 {
        let mask = self.land_mask(x, z);
        let base_h = self.raw_height_with_mask(x, z, mask);
        let (h_pads, pad_gate) = self.apply_pad_blends(x, z, mask, base_h);
        self.hydrology
            .sculpt_terrain_height(x, z, mask, h_pads, pad_gate)
    }

    /// Base terrain height including landmark & spire plaza pad flattening, without river carving or roadbed grading.
    pub(crate) fn height_base_with_pads(&self, x: f32, z: f32) -> f32 {
        let mask = self.land_mask(x, z);
        let base_h = self.raw_height_with_mask(x, z, mask);
        self.apply_pad_blends(x, z, mask, base_h).0
    }

    /// Canonical `RoadCorridorKind` for the `idx`-th spline in `IslandMap::secondary_roads`.
    #[inline]
    pub fn secondary_road_kind(&self, idx: usize) -> RoadCorridorKind {
        self.secondary_road_meta[idx].kind
    }

    /// Unflattened terrain elevation at `(x, z)`.
    pub fn raw_height(&self, x: f32, z: f32) -> f32 {
        let mask = self.land_mask(x, z);
        self.raw_height_with_mask(x, z, mask)
    }

    /// Unflattened terrain elevation computed from a pre-evaluated `land_mask(x, z)` value.
    #[inline]
    pub fn raw_height_with_mask(&self, x: f32, z: f32, mask: f32) -> f32 {
        heightfield::raw_height_with_mask(x, z, mask)
    }

    /// Surface normal estimated by central finite differences.
    pub fn normal(&self, x: f32, z: f32) -> [f32; 3] {
        let eps = 2.0;
        let hl = self.height(x - eps, z);
        let hr = self.height(x + eps, z);
        let hd = self.height(x, z - eps);
        let hu = self.height(x, z + eps);
        let nx = hl - hr;
        let ny = 2.0 * eps;
        let nz = hd - hu;
        let len = (nx * nx + ny * ny + nz * nz).sqrt().max(0.0001);
        [nx / len, ny / len, nz / len]
    }

    /// Sample position and unit tangent on one of the two closed rail loops (`t ∈ [0, 1)`).
    pub fn sample_rail_loop(&self, loop_id: RailLoopId, t: f32) -> ([f32; 2], [f32; 2]) {
        let pts = match loop_id {
            RailLoopId::MainLoop => &self.rail_main,
            RailLoopId::MegalopolisLoop => &self.rail_mega,
        };
        networks::sample_closed_polyline(pts, t)
    }

    /// Sample position and unit tangent along the cross-bay north rail bridge link (`t ∈ [0, 1]`).
    pub fn sample_rail_cross_bay(&self, t: f32) -> ([f32; 2], [f32; 2]) {
        networks::sample_open_polyline(&self.rail_cross_bay_link, t)
    }

    /// Closed arc length of one rail loop in meters.
    pub fn rail_loop_length(&self, loop_id: RailLoopId) -> f32 {
        match loop_id {
            RailLoopId::MainLoop => self.rail_main_len,
            RailLoopId::MegalopolisLoop => self.rail_mega_len,
        }
    }

    /// Bridge deck elevation along span parameter `s ∈ [0, 1]`.
    pub fn bridge_deck_y(spec: &BridgeSpec, s: f32) -> f32 {
        arch_deck_y(spec.deck_height, spec.arch_extra, s)
    }

    /// Standalone river-bridge deck elevation along span parameter `t ∈ [0, 1]`.
    pub fn river_bridge_deck_y(spec: &RiverBridgeSpec, t: f32) -> f32 {
        arch_deck_y(spec.deck_height, spec.arch_extra, t)
    }

    /// World-space XZ touchdown points extending `spec.approach_len_m` inland from both ends of a standalone river bridge.
    pub fn river_bridge_touchdown_points(spec: &RiverBridgeSpec) -> ([f32; 2], [f32; 2]) {
        let dx = spec.end[0] - spec.start[0];
        let dz = spec.end[1] - spec.start[1];
        let len = dx.hypot(dz).max(1.0);
        let ux = dx / len;
        let uz = dz / len;
        (
            [
                spec.start[0] - ux * spec.approach_len_m,
                spec.start[1] - uz * spec.approach_len_m,
            ],
            [
                spec.end[0] + ux * spec.approach_len_m,
                spec.end[1] + uz * spec.approach_len_m,
            ],
        )
    }

    /// Check if `(x, z)` is near any landmark pad (for clearing random trees/buildings).
    pub fn near_landmark_pad(&self, x: f32, z: f32, extra_margin: f32) -> bool {
        for spec in LANDMARKS.iter() {
            let r = spec.flatten_radius + extra_margin;
            let dx = x - spec.x;
            let dz = z - spec.z;
            if dx * dx + dz * dz < r * r {
                return true;
            }
        }
        false
    }

    /// Check if `(x, z)` is near any bridge deck abutment.
    pub fn near_bridge(&self, x: f32, z: f32, margin: f32) -> bool {
        for b in &self.bridges {
            let d = coastline::segment_dist(b.start, b.end, x, z);
            if d < b.half_width + margin {
                return true;
            }
        }
        false
    }

    /// Check if `(x, z)` lies within `margin_m` of any canonical rail station platform OBB.
    pub fn near_rail_station(&self, x: f32, z: f32, margin_m: f32) -> bool {
        self.stations
            .iter()
            .any(|st| networks::station_platform_contains(st, x, z, margin_m))
    }

    /// Check if `(x, z)` lies within `margin_m` of the northern highway turnaround bulb.
    pub fn near_north_turnaround(&self, x: f32, z: f32, margin_m: f32) -> bool {
        let Some(&h0) = self.highway.first() else {
            return false;
        };
        let r = networks::NORTH_HIGHWAY_TURNAROUND_RADIUS_M + margin_m;
        let dx = x - h0[0];
        let dz = z - h0[1];
        dx * dx + dz * dz < r * r
    }

    /// Canonical west bay-channel shoreline X coordinate at `z` (shared by seawall/boardwalk, pedestrians, and districts).
    pub fn urban_west_channel_shore_x(&self, z: f32) -> Option<f32> {
        networks::urban_west_channel_shore_x_pure(z)
    }

    /// Check if `(x, z)` falls within `margin_m` of the Urban bayfront seawall or boardwalk promenade.
    pub fn near_urban_seawall_or_boardwalk(&self, x: f32, z: f32, margin_m: f32) -> bool {
        networks::near_urban_seawall_pure(x, z, margin_m)
    }

    /// Render an RGBA top-down Master Island Map image (`[M]` map & minimap).
    pub fn render_master_map_rgba(&self, width: u32, height: u32) -> Vec<u8> {
        map_render::render_master_map_rgba(self, width, height)
    }

    /// Render linear-filtered `RGBA8` terrain control, biome weight, and shoreline weight maps for `terrain.gdshader`.
    pub fn render_terrain_control_maps(&self, width: u32, height: u32) -> TerrainControlMaps {
        map_render::render_terrain_control_maps(self, width, height)
    }
}

#[inline]
fn arch_deck_y(deck_height: f32, arch_extra: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    deck_height + (t * std::f32::consts::PI).sin() * arch_extra
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dist_to_water_from_land(map: &IslandMap, x: f32, z: f32, max_r: f32) -> f32 {
        let mut best = max_r + 1.0;
        let step = 4.0_f32;
        let mut dy = -max_r;
        while dy <= max_r {
            let mut dx = -max_r;
            while dx <= max_r {
                let d_sq = dx * dx + dy * dy;
                if d_sq < best * best && !map.is_land(x + dx, z + dy) {
                    best = d_sq.sqrt();
                }
                dx += step;
            }
            dy += step;
        }
        best
    }

    #[test]
    fn district_proportions_match_master_map_spirit() {
        let map = IslandMap::new();
        let mut counts = [0usize; 8];
        let mut land = 0usize;
        for iz in 0..55 {
            let z = -WORLD_HALF_D + (iz as f32 + 0.5) * (WORLD_D / 55.0);
            for ix in 0..100 {
                let x = -WORLD_HALF_W + (ix as f32 + 0.5) * (WORLD_W / 100.0);
                let d = map.district_at(x, z);
                if d != District::Ocean {
                    counts[d as usize] += 1;
                    land += 1;
                }
            }
        }
        assert!(land > 2500, "Island land area too small: {land}");
        let pct = |d: District| counts[d as usize] as f32 * 100.0 / land as f32;
        let open_pct = pct(District::Frontier) + pct(District::Rural);
        assert!(
            open_pct > 42.0 && open_pct < 68.0,
            "Open land unexpected: {open_pct:.1}% (F={:.1}%, R={:.1}%, Ru={:.1}%, S={:.1}%, P={:.1}%, U={:.1}%, M={:.1}%)",
            pct(District::Frontier),
            pct(District::Rural),
            pct(District::Rurban),
            pct(District::Suburban),
            pct(District::PeriUrban),
            pct(District::Urban),
            pct(District::Megalopolis)
        );
        for d in [
            District::Frontier,
            District::Rural,
            District::Rurban,
            District::Suburban,
            District::PeriUrban,
            District::Urban,
            District::Megalopolis,
        ] {
            assert!(
                counts[d as usize] > 40,
                "District {d:?} too small: {}",
                counts[d as usize]
            );
        }
    }

    #[test]
    fn river_profiles_monotonic_and_bridges_flush_with_shore() {
        let map = IslandMap::new();
        for (name, ys) in [
            ("river_main", &map.river_main_y),
            ("river_branch_n", &map.river_branch_n_y),
            ("river_branch_s", &map.river_branch_s_y),
            ("waterfall_west", &map.waterfall_west_y),
            ("waterfall_east", &map.waterfall_east_y),
            ("ridge_cascade", &map.ridge_cascade_y),
        ] {
            assert!(ys.len() >= 2, "{name} profile too short");
            for w in ys.windows(2) {
                assert!(
                    w[0] >= w[1],
                    "{name} water profile not monotonic downhill: {} -> {}",
                    w[0],
                    w[1]
                );
            }
        }
        assert!(
            map.river_branch_n_y[0] > *map.river_main_y.last().unwrap(),
            "River system should flow downhill"
        );

        for b in &map.bridges {
            assert!(map.is_land(b.start[0], b.start[1]), "Bridge {} start not on land", b.name);
            assert!(map.is_land(b.end[0], b.end[1]), "Bridge {} end not on land", b.name);
            let ds = dist_to_water_from_land(&map, b.start[0], b.start[1], 60.0);
            let de = dist_to_water_from_land(&map, b.end[0], b.end[1], 60.0);
            assert!(ds <= 50.0, "Bridge {} start {ds:.1} m from shore (>50 m)", b.name);
            assert!(de <= 50.0, "Bridge {} end {de:.1} m from shore (>50 m)", b.name);
            let mid_x = (b.start[0] + b.end[0]) * 0.5;
            let mid_z = (b.start[1] + b.end[1]) * 0.5;
            assert!(!map.is_land(mid_x, mid_z), "Bridge {} midpoint should cross water", b.name);
        }
    }

    #[test]
    fn sw_waterfall_streams_terminate_at_cove_sea_level() {
        let map = IslandMap::new();
        for (name, pts, ys) in [
            ("waterfall_west", &map.waterfall_west, &map.waterfall_west_y),
            ("waterfall_east", &map.waterfall_east, &map.waterfall_east_y),
        ] {
            let end = *pts.last().unwrap();
            let end_y = *ys.last().unwrap();
            assert!(
                end[1] >= 685.0 && end[1] <= 735.0,
                "{name} end z={} outside SW cove 685..735",
                end[1]
            );
            assert!(
                end_y <= 0.25 && ys[0] >= 28.0,
                "{name} drop invalid: {} -> {}",
                ys[0],
                end_y
            );
            let near_water = dist_to_water_from_land(&map, end[0], end[1], 45.0);
            assert!(
                !map.is_land(end[0], end[1]) || near_water <= 30.0,
                "{name} end ({}, {}) not reaching SW cove ocean (dist={near_water:.1} m)",
                end[0],
                end[1]
            );
        }
    }

    #[test]
    fn rural_valley_los_to_fire_lookout_and_ridge_cascade_crest() {
        let map = IslandMap::new();
        let orch = LandmarkId::AppleOrchardMarket.spec();
        let fl = LandmarkId::FireLookout.spec();
        let oy = map.height(orch.x, orch.z) + 4.0;
        let fy = map.height(fl.x, fl.z) + 12.0;
        for i in 1..40 {
            let t = i as f32 / 40.0;
            let x = lerp(orch.x, fl.x, t);
            let z = lerp(orch.z, fl.z, t);
            let ray_y = lerp(oy, fy, t);
            let terr_y = map.height(x, z);
            assert!(
                terr_y < ray_y,
                "LOS blocked from Orchard to FireLookout at t={t:.2} ({x:.0}, {z:.0}): terr={terr_y:.1} >= ray={ray_y:.1}"
            );
        }
        // Check unobstructed LOS to ridge cascade bluff crest (~index 8 = (-1035, -375)).
        let rc_crest = map.ridge_cascade[8];
        let cy = map.ridge_cascade_y[8] + 4.0;
        assert!(cy >= 35.0, "Ridge cascade crest too low: {cy:.1}");
        for i in 1..30 {
            let t = i as f32 / 30.0;
            let x = lerp(orch.x, rc_crest[0], t);
            let z = lerp(orch.z, rc_crest[1], t);
            let ray_y = lerp(oy, cy, t);
            let terr_y = map.height(x, z);
            assert!(
                terr_y < ray_y,
                "LOS blocked to ridge cascade crest at t={t:.2} ({x:.0}, {z:.0}): terr={terr_y:.1} >= ray={ray_y:.1}"
            );
        }
    }

    #[test]
    fn museum_bay_vista_azimuth_and_unified_terrace() {
        let map = IslandMap::new();
        let mu = LandmarkId::CityArtMuseum.spec();
        let fs = LandmarkId::FountainSquare.spec();
        let dome = LandmarkId::ObservationDome.spec();
        let cb = &map.bridges[1]; // Central Suspension Bridge

        let fx = mu.yaw.sin();
        let fz = mu.yaw.cos();
        let rx = -mu.yaw.cos();
        let rz = mu.yaw.sin();
        let az = |tx: f32, tz: f32| {
            let dx = tx - mu.x;
            let dz = tz - mu.z;
            (dx * rx + dz * rz).atan2(dx * fx + dz * fz).to_degrees()
        };

        let f_dist = (fs.x - mu.x).hypot(fs.z - mu.z);
        assert!(
            (48.0..=66.0).contains(&f_dist),
            "FountainSquare distance from Museum expected 48..66 m, got {f_dist:.1}"
        );
        let az_fountain = az(fs.x, fs.z);
        assert!(az_fountain.abs() < 2.0, "FountainSquare off-axis: {az_fountain:.2} deg");

        let pad_mu = map.landmark_pad_heights[LandmarkId::CityArtMuseum as usize];
        let pad_fs = map.landmark_pad_heights[LandmarkId::FountainSquare as usize];
        assert!(
            (pad_mu - pad_fs).abs() < 1e-4,
            "Museum/Fountain terrace mismatch: {pad_mu} vs {pad_fs}"
        );

        let cb_mid = [(cb.start[0] + cb.end[0]) * 0.5, (cb.start[1] + cb.end[1]) * 0.5];
        let az_cb_start = az(cb.start[0], cb.start[1]);
        let az_cb_mid = az(cb_mid[0], cb_mid[1]);
        let az_cb_end = az(cb.end[0], cb.end[1]);
        let az_dome = az(dome.x, dome.z);

        assert!(
            az_cb_start < -2.0 && az_cb_mid < -2.0 && az_cb_end < -2.0,
            "Central Suspension Bridge must be screen-LEFT: start={az_cb_start:.1}, mid={az_cb_mid:.1}, end={az_cb_end:.1}"
        );
        assert!(az_dome > 2.0, "ObservationDome must be screen-RIGHT: {az_dome:.1}");
        assert_eq!(map.district_at(dome.x, dome.z), District::Megalopolis);
        assert!(dome.x > IslandMap::channel_center_x(dome.z));
    }

    #[test]
    fn rail_loops_closed_cross_bay_link_and_stations() {
        let map = IslandMap::new();
        assert!(map.rail_loop_length(RailLoopId::MainLoop) > 2000.0);
        assert!(map.rail_loop_length(RailLoopId::MegalopolisLoop) > 1000.0);
        let (p0, _) = map.sample_rail_loop(RailLoopId::MainLoop, 0.0);
        let (p1, _) = map.sample_rail_loop(RailLoopId::MainLoop, 1.0);
        assert!((p0[0] - p1[0]).abs() < 0.01 && (p0[1] - p1[1]).abs() < 0.01);
        assert_eq!(map.stations.len(), 10);

        let link_start = map.rail_cross_bay_link[0];
        let link_end = *map.rail_cross_bay_link.last().unwrap();
        assert!(coastline::polyline_dist(&map.rail_main, link_start[0], link_start[1], true) < 2.0);
        assert!(coastline::polyline_dist(&map.rail_mega, link_end[0], link_end[1], true) < 2.0);

        // Observation Dome Stop sits reasonably close to relocated Observation Dome.
        let dome_stop = map
            .stations
            .iter()
            .find(|s| s.name == "Observation Dome Stop")
            .unwrap();
        assert!(networks::station_distance_to_landmark(dome_stop, LandmarkId::ObservationDome) < 260.0);
    }

    #[test]
    fn suburban_culdesac_graph_valid() {
        let map = IslandMap::new();
        assert!(map.culdesac_collectors.len() >= 4);
        assert_eq!(map.culdesac_bulbs.len(), 16);
        assert!(
            (140..=260).contains(&map.culdesac_lots.len()),
            "expected 140..=260 suburban lots, got {}",
            map.culdesac_lots.len()
        );
        for b in &map.culdesac_bulbs {
            assert!((14.0..=18.0).contains(&b.radius_m));
            assert!(map.culdesac_dist(b.x, b.z) < 0.01);
        }
        assert!(!map.urban_grid_roads.is_empty());
        assert!(!map.mega_grid_roads.is_empty());
        println!(
            "urban_grid_roads={}, mega_grid_roads={}, culdesac_lots={}",
            map.urban_grid_roads.len(),
            map.mega_grid_roads.len(),
            map.culdesac_lots.len()
        );
    }

    #[test]
    fn city_grids_connected_no_micro_stubs_and_spires_clear_plinths() {
        let map = IslandMap::new();
        for (name, roads, min_len) in [
            ("urban_grid", &map.urban_grid_roads, URBAN_GRID_PERIOD_M - 0.5),
            ("mega_grid", &map.mega_grid_roads, MEGA_GRID_PERIOD_M - 0.5),
        ] {
            assert!(roads.len() >= 8, "{name} too sparse: {}", roads.len());
            for (i, r) in roads.iter().enumerate() {
                let len = coastline::open_polyline_len(r);
                assert!(
                    len >= min_len,
                    "{name}[{i}] stub shorter than one block ({len:.1}m < {min_len:.1}m)"
                );
            }
        }
        // Check all 9 skyline spires clear each other's full plinth boxes (w + 5.4 m).
        let spires = crate::world::districts::SKYLINE_SPIRES;
        let (sa, ca) = MEGA_GRID_ANGLE_RAD.sin_cos();
        for i in 0..spires.len() {
            let (ax, az, aw, _) = spires[i];
            let ah = aw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5;
            for j in (i + 1)..spires.len() {
                let (bx, bz, bw, _) = spires[j];
                let bh = bw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5;
                let dx = bx - ax;
                let dz = bz - az;
                let lu = (dx * ca + dz * sa).abs();
                let lv = (-dx * sa + dz * ca).abs();
                assert!(
                    lu >= ah + bh + 10.0 || lv >= ah + bh + 10.0,
                    "Spire {i} and {j} plinths too close: lu={lu:.1}, lv={lv:.1}, need >= {:.1}",
                    ah + bh + 10.0
                );
            }
            let (outer_clr, kind) = map.road_corridor.query_outer_clearance(ax, az, ah + 6.0);
            assert!(
                outer_clr >= ah,
                "Spire {i} ({ax:.1},{az:.1}, half_plinth={ah:.1}) intrudes into {kind:?}: clr={outer_clr:.2}m"
            );
        }
        // Check grid-snapped inland civic landmarks align to their grid yaw and stay clear of roads.
        for id in [
            LandmarkId::Planetarium,
            LandmarkId::ClockTowerPlaza,
            LandmarkId::ArcadeBazaar,
            LandmarkId::MetroSkybridgePlaza,
        ] {
            let sp = id.spec();
            let (outer_clr, kind) = map
                .road_corridor
                .query_outer_clearance(sp.x, sp.z, id.building_clear_radius_m() + 6.0);
            assert!(
                outer_clr >= id.building_clear_radius_m() - 0.1,
                "{id:?} clear radius {} penetrates {kind:?}: clr={outer_clr:.2}m",
                id.building_clear_radius_m()
            );
        }
        // Check roadbed grading preserves river channel beneath CoveredBridge.
        let cb = LandmarkId::CoveredBridge.spec();
        let bed_y = map.height(cb.x, cb.z);
        let water_y = map.river_water_y(cb.x, cb.z);
        assert!(bed_y < water_y, "CoveredBridge bed ({bed_y:.2}) must remain below river water ({water_y:.2})");
    }

    #[test]
    fn roadbed_grading_levels_dry_urban_street_cross_section() {
        let map = IslandMap::new();
        let seg = map
            .road_corridor
            .segments()
            .iter()
            .find(|s| s.kind == RoadCorridorKind::UrbanGrid && !s.skip_grading)
            .expect("must have at least one gradable UrbanGrid segment");
        let mx = (seg.a[0] + seg.b[0]) * 0.5;
        let mz = (seg.a[1] + seg.b[1]) * 0.5;
        let dx = seg.b[0] - seg.a[0];
        let dz = seg.b[1] - seg.a[1];
        let len = dx.hypot(dz).max(1.0);
        let nx = -dz / len;
        let nz = dx / len;
        let hw = corridor_profile(RoadCorridorKind::UrbanGrid).outer_half_w_m();
        let hl = map.height(mx - nx * hw, mz - nz * hw);
        let hc = map.height(mx, mz);
        let hr = map.height(mx + nx * hw, mz + nz * hw);
        assert!(
            (hl - hc).abs() < 0.35 && (hr - hc).abs() < 0.35,
            "UrbanGrid cross-section not leveled: L={hl:.2}, C={hc:.2}, R={hr:.2}"
        );
    }

    #[test]
    fn render_master_map_and_control_maps_produce_expected_bytes() {
        let map = IslandMap::new();
        let buf = map.render_master_map_rgba(64, 36);
        assert_eq!(buf.len(), 64 * 36 * 4);
        let maps = map.render_terrain_control_maps(64, 36);
        assert_eq!(maps.control_rgba.len(), 64 * 36 * 4);
        assert_eq!(maps.biome_weights_a_rgba.len(), 64 * 36 * 4);
        assert_eq!(maps.biome_weights_b_rgba.len(), 64 * 36 * 4);
        assert_eq!(maps.shore_weights_rgba.len(), 64 * 36 * 4);
    }

    #[test]
    fn landmark_pad_cache_and_mask_height_match() {
        let map = IslandMap::new();
        assert_eq!(LANDMARKS.len(), LandmarkId::COUNT);
        for (i, spec) in LANDMARKS.iter().enumerate() {
            let expected = map.landmark_pad_heights[i];
            assert!(expected >= 4.5);
            let h_pad = map.height(spec.x, spec.z);
            let (rd, rw, _) = map.river_dist(spec.x, spec.z);
            if rd >= rw + 14.0 {
                assert!(
                    (h_pad - expected).abs() < 1e-4,
                    "Pad center mismatch for {:?}: {h_pad} vs {expected}",
                    spec.id
                );
            }
        }
        for iz in 0..10 {
            let z = -WORLD_HALF_D + (iz as f32 + 0.5) * (WORLD_D / 10.0);
            for ix in 0..12 {
                let x = -WORLD_HALF_W + (ix as f32 + 0.5) * (WORLD_W / 12.0);
                let mask = map.land_mask(x, z);
                assert!((map.raw_height_with_mask(x, z, mask) - map.raw_height(x, z)).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn covered_bridge_crosses_river_main_perpendicularly_and_exits_to_dry_banks() {
        let map = IslandMap::new();
        let cb = LandmarkId::CoveredBridge.spec();
        let closest_dir = |pts: &[[f32; 2]]| -> [f32; 2] {
            let mut best_d = f32::MAX;
            let mut dir = [1.0_f32, 0.0_f32];
            for w in pts.windows(2) {
                let d = coastline::segment_dist_sq(w[0], w[1], cb.x, cb.z);
                if d < best_d {
                    best_d = d;
                    let dx = w[1][0] - w[0][0];
                    let dz = w[1][1] - w[0][1];
                    let l = dx.hypot(dz).max(1e-4);
                    dir = [dx / l, dz / l];
                }
            }
            dir
        };
        // The Rural Covered Bridge Road passes E-W perpendicularly across river_main at CoveredBridge.
        let cb_road = map
            .secondary_road_meta
            .iter()
            .position(|m| m.slug == "rural_covered_bridge_road")
            .map(|idx| &map.secondary_roads[idx])
            .expect("rural_covered_bridge_road must exist");
        let cb_dist = coastline::polyline_dist(cb_road, cb.x, cb.z, false);
        assert!(
            cb_dist < 1.0,
            "rural_covered_bridge_road must pass through CoveredBridge ({}, {}), got dist={cb_dist:.2}m",
            cb.x,
            cb.z
        );
        let r_dir = closest_dir(&map.river_main);
        let h_dir = closest_dir(cb_road);
        let dot = (r_dir[0] * h_dir[0] + r_dir[1] * h_dir[1]).abs();
        assert!(
            dot < 0.35,
            "CoveredBridge road {h_dir:?} and river_main {r_dir:?} must cross near-perpendicularly at CoveredBridge (|dot|={dot:.3})"
        );
        // Highway deck approaches at ±55 m along E-W bridge axis must sit clear of river_main channel.
        for dx in [-55.0_f32, 55.0_f32] {
            let (rd, rw, _) = map.river_dist(cb.x + dx, cb.z);
            assert!(
                rd > rw + 12.0,
                "CoveredBridge approach x={} too close to river: rd={rd:.1} rw={rw:.1}",
                cb.x + dx
            );
        }
    }

    #[test]
    fn river_bridges_span_water_with_dry_approaches_and_skip_grading() {
        let map = IslandMap::new();
        assert!(
            map.river_bridges.len() >= 2,
            "expected at least RuralHighwayRiverBridge and SouthRiverMouthBridge"
        );
        for rb in &map.river_bridges {
            let mid_x = (rb.start[0] + rb.end[0]) * 0.5;
            let mid_z = (rb.start[1] + rb.end[1]) * 0.5;
            let (rd, rw, _) = map.river_dist(mid_x, mid_z);
            assert!(
                rd < rw * 0.6,
                "RiverBridge {} midpoint ({mid_x:.1},{mid_z:.1}) not over river (rd={rd:.1}, rw={rw:.1})",
                rb.name
            );
            let water_y = map.river_water_y(mid_x, mid_z);
            assert!(
                IslandMap::river_bridge_deck_y(rb, 0.5) > water_y + 2.5,
                "RiverBridge {} deck too low over water ({water_y:.2})",
                rb.name
            );
            let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
            for (label, p) in [("start_touch", ts), ("end_touch", te)] {
                assert!(
                    map.is_land(p[0], p[1]),
                    "RiverBridge {} {label} ({:.1},{:.1}) not on dry land",
                    rb.name,
                    p[0],
                    p[1]
                );
            }
            let skipped = map
                .road_corridor
                .segments()
                .iter()
                .filter(|s| {
                    let mx = (s.a[0] + s.b[0]) * 0.5;
                    let mz = (s.a[1] + s.b[1]) * 0.5;
                    coastline::segment_dist(rb.start, rb.end, mx, mz) < rb.half_width + 4.0
                })
                .all(|s| s.skip_grading);
            assert!(skipped, "RiverBridge {} corridor must set skip_grading=true", rb.name);
        }
    }

    #[test]
    fn secondary_road_meta_and_grid_streets_match_flattened_roads() {
        let map = IslandMap::new();
        assert_eq!(map.secondary_roads.len(), map.secondary_road_meta.len());
        assert_eq!(map.secondary_road_meta[0].kind, RoadCorridorKind::FrontierTrail);
        assert_eq!(map.secondary_road_meta[1].kind, RoadCorridorKind::FrontierTrail);
        for (idx, meta) in map.secondary_road_meta.iter().enumerate().skip(2) {
            assert_ne!(
                meta.kind,
                RoadCorridorKind::FrontierTrail,
                "secondary_roads[{idx}] ({}) must be paved",
                meta.name
            );
        }
        let u_flat: usize = map.urban_grid_streets.iter().map(|s| s.spans.len()).sum();
        let m_flat: usize = map.mega_grid_streets.iter().map(|s| s.spans.len()).sum();
        assert_eq!(u_flat, map.urban_grid_roads.len());
        assert_eq!(m_flat, map.mega_grid_roads.len());
        // Verify no standalone grid street spans fall below 40 m.
        for s in map
            .urban_grid_streets
            .iter()
            .chain(map.mega_grid_streets.iter())
        {
            for span in &s.spans {
                assert!(
                    coastline::open_polyline_len(span) >= 40.0,
                    "GridStreetSpec {} has micro-stub < 40 m",
                    s.name
                );
            }
        }
    }

    #[test]
    fn river_dist_reports_main_vs_tributary() {
        let map = IslandMap::new();
        let (d_main, w_main, is_main) = map.river_dist(-425.0, 225.0);
        assert!(d_main < 0.05 && (w_main - 22.0).abs() < 1e-4 && is_main);

        let bn_mid = map.river_branch_n[map.river_branch_n.len() / 2];
        let (d_bn, w_bn, is_main_bn) = map.river_dist(bn_mid[0], bn_mid[1]);
        assert!(d_bn < 0.5 && (w_bn - 10.0).abs() < 1e-4 && !is_main_bn);

        let wf_mid = map.waterfall_west[map.waterfall_west.len() / 2];
        let (d_wf, w_wf, is_main_wf) = map.river_dist(wf_mid[0], wf_mid[1]);
        assert!(d_wf < 0.5 && (w_wf - 9.0).abs() < 1e-4 && !is_main_wf);
    }

    #[test]
    fn rail_tie_buckets_cover_both_loops_without_duplicates() {
        let map = IslandMap::new();
        let mut total = 0usize;
        for (&(cx, cz), ties) in &map.rail_tie_buckets {
            assert_eq!(map.rail_ties_in_chunk(cx, cz).len(), ties.len());
            let x0 = cx as f32 * TERRAIN_CHUNK_SIZE_M;
            let z0 = cz as f32 * TERRAIN_CHUNK_SIZE_M;
            for tie in ties {
                assert!(tie.x >= x0 && tie.x < x0 + TERRAIN_CHUNK_SIZE_M);
                assert!(tie.z >= z0 && tie.z < z0 + TERRAIN_CHUNK_SIZE_M);
                assert!(tie.y >= SEA_LEVEL + RAIL_TIE_MIN_Y_ABOVE_SEA_M + RAIL_TIE_Y_OFFSET_M - 1e-4);
                assert!(tie.yaw_rad.is_finite());
            }
            total += ties.len();
        }
        assert_eq!(total, RAIL_MAIN_SAMPLE_COUNT + RAIL_MEGA_SAMPLE_COUNT);
        assert!(map.rail_ties_in_chunk(99, 99).is_empty());
    }

    #[test]
    fn every_land_district_has_meaningful_elevation_variation() {
        let map = IslandMap::new();
        let mut mins = [f32::INFINITY; 8];
        let mut maxs = [f32::NEG_INFINITY; 8];
        for iz in 0..70 {
            let z = -WORLD_HALF_D + (iz as f32 + 0.5) * (WORLD_D / 70.0);
            for ix in 0..120 {
                let x = -WORLD_HALF_W + (ix as f32 + 0.5) * (WORLD_W / 120.0);
                if map.land_mask(x, z) <= 0.10 {
                    continue;
                }
                let d = map.district_at(x, z);
                if d == District::Ocean {
                    continue;
                }
                let h = map.height(x, z);
                let idx = d as usize;
                mins[idx] = mins[idx].min(h);
                maxs[idx] = maxs[idx].max(h);
            }
        }
        let min_required_span: [(District, f32); 7] = [
            (District::Frontier, 55.0),
            (District::Rural, 38.0),
            (District::Rurban, 22.0),
            (District::Suburban, 24.0),
            (District::PeriUrban, 18.0),
            (District::Urban, 24.0),
            (District::Megalopolis, 28.0),
        ];
        let mut failures = Vec::new();
        for (d, min_span) in min_required_span {
            let idx = d as usize;
            let span = maxs[idx] - mins[idx];
            println!(
                "  {d:?}: min={:.1}m max={:.1}m span={:.1}m (req>={min_span:.1}m)",
                mins[idx], maxs[idx], span
            );
            if span < min_span {
                failures.push(format!(
                    "District {d:?} elevation span too flat: min={:.1}m max={:.1}m span={:.1}m < {min_span:.1}m",
                    mins[idx], maxs[idx], span
                ));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn districts_contain_distinct_local_valleys_flanked_by_hills() {
        let map = IslandMap::new();
        // Each tuple: (name, valley_xz, flanking_hills_xz, min_relief_below_each_hill_m).
        let cases: &[(&str, [f32; 2], &[[f32; 2]], f32)] = &[
            (
                "Rural North Pastoral Valley",
                [-440.0, -350.0],
                &[[-520.0, -610.0], [-360.0, -510.0]],
                8.0,
            ),
            (
                "Rurban Conservatory Glen",
                [-145.0, -510.0],
                &[[-150.0, -720.0], [-205.0, -360.0]],
                8.0,
            ),
            (
                "Suburban Central Park Bowl",
                [225.0, -185.0],
                &[[65.0, -160.0], [375.0, -170.0]],
                8.0,
            ),
            (
                "Suburban North Pond Glen",
                [398.0, -618.0],
                &[[260.0, -680.0], [440.0, -490.0]],
                8.0,
            ),
            (
                "Peri-Urban Central Freight Valley",
                [500.0, -180.0],
                &[[520.0, -480.0], [495.0, 220.0]],
                8.0,
            ),
            (
                "Urban Midtown Valley Corridor",
                [810.0, 40.0],
                &[[740.0, -120.0], [725.0, 160.0]],
                8.0,
            ),
            (
                "Megalopolis North-Central Civic Valley",
                [1315.0, -490.0],
                &[[1070.0, -730.0], [1555.0, -670.0]],
                10.0,
            ),
        ];
        for &(name, valley, hills, min_drop_m) in cases {
            let v_h = map.raw_height(valley[0], valley[1]);
            for &hill in hills {
                let h_h = map.raw_height(hill[0], hill[1]);
                let drop_m = h_h - v_h;
                assert!(
                    drop_m >= min_drop_m,
                    "{name}: valley ({:.1},{:.1}) h={v_h:.1}m not >= {min_drop_m:.1}m below hill ({:.1},{:.1}) h={h_h:.1}m (drop={drop_m:.1}m)",
                    valley[0],
                    valley[1],
                    hill[0],
                    hill[1]
                );
            }
            assert!(
                v_h >= 2.2,
                "{name}: valley floor too low before carve: {v_h:.2}m"
            );
        }
    }

    #[test]
    fn city_grid_road_grades_stay_smooth_and_drivable() {
        let map = IslandMap::new();
        for (label, roads) in [
            ("urban_grid", &map.urban_grid_roads),
            ("mega_grid", &map.mega_grid_roads),
        ] {
            let mut max_grade = 0.0_f32;
            let mut max_pt = [0.0_f32; 2];
            for r in roads {
                for w in r.windows(2) {
                    let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                    if d < 1.0 {
                        continue;
                    }
                    let grade = (map.height(w[1][0], w[1][1]) - map.height(w[0][0], w[0][1])).abs() / d;
                    if grade > max_grade {
                        max_grade = grade;
                        max_pt = w[0];
                    }
                }
            }
            println!(
                "  {label}: max_grade={max_grade:.3} ({:.1} deg) at ({:.1}, {:.1})",
                max_grade.atan().to_degrees(),
                max_pt[0],
                max_pt[1]
            );
            assert!(
                max_grade <= 0.30,
                "{label} max grade too steep: {max_grade:.3} ({:.1} deg) at ({:.1}, {:.1})",
                max_grade.atan().to_degrees(),
                max_pt[0],
                max_pt[1]
            );
        }
    }

    #[test]
    fn topology_geometry_and_clearance_audit() {
        let t0 = std::time::Instant::now();
        let map = IslandMap::new();
        let build_ms = t0.elapsed().as_secs_f32() * 1000.0;
        println!(
            "=== ISLAND_MAP_BUILD: {build_ms:.1}ms | building_pads={} | spire_pads={} ===",
            map.building_pads.len(),
            map.spire_pad_heights.len()
        );
        println!("=== RIVER BRIDGES ({}) ===", map.river_bridges.len());
        for rb in &map.river_bridges {
            let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
            println!(
                "  {} ({}): start=({:.1},{:.1}) end=({:.1},{:.1}) deck={:.2} arch={:.2} hw={:.1} hwy={} ts=({:.1},{:.1}) te=({:.1},{:.1})",
                rb.name, rb.slug, rb.start[0], rb.start[1], rb.end[0], rb.end[1], rb.deck_height, rb.arch_extra, rb.half_width, rb.is_highway, ts[0], ts[1], te[0], te[1]
            );
        }
        println!("=== SECONDARY ROADS ({}) ===", map.secondary_road_meta.len());
        for (i, m) in map.secondary_road_meta.iter().enumerate() {
            println!("  [{i:2}] {:36} {:36} {:?}", m.name, m.slug, m.kind);
        }
        println!(
            "=== GRIDS: urban_streets={} ({} spans), mega_streets={} ({} spans) ===",
            map.urban_grid_streets.len(),
            map.urban_grid_roads.len(),
            map.mega_grid_streets.len(),
            map.mega_grid_roads.len()
        );
        for (bi, b) in map.bridges.iter().enumerate() {
            println!("  BAY_BRIDGE[{bi}] {}: start=({:.1},{:.1}) end=({:.1},{:.1})", b.name, b.start[0], b.start[1], b.end[0], b.end[1]);
        }
        println!(
            "  RAIL_MAIN len={:.1}m, RAIL_MEGA len={:.1}m, cross_bay_start=({:.1},{:.1}) end=({:.1},{:.1})",
            map.rail_main_len,
            map.rail_mega_len,
            map.rail_cross_bay_link[0][0],
            map.rail_cross_bay_link[0][1],
            map.rail_cross_bay_link.last().unwrap()[0],
            map.rail_cross_bay_link.last().unwrap()[1]
        );
        // Check stations against full road corridors, water, height > 1.0 m, landmarks, and spire plinths.
        let mut issues = Vec::new();
        let spires = crate::world::districts::SKYLINE_SPIRES;
        let (sa, ca) = MEGA_GRID_ANGLE_RAD.sin_cos();
        for st in &map.stations {
            let (s, c) = st.plat_yaw_rad.sin_cos();
            let mut min_rc = f32::MAX;
            let mut min_rk = RoadCorridorKind::Highway;
            let mut min_mask = f32::MAX;
            let mut min_h = f32::MAX;
            for sx in [-STATION_HALF_W_M, 0.0, STATION_HALF_W_M] {
                for sz in [-STATION_HALF_L_M, 0.0, STATION_HALF_L_M] {
                    let px = st.plat_x + sx * c + sz * s;
                    let pz = st.plat_z - sx * s + sz * c;
                    let m = map.land_mask(px, pz);
                    let h = map.height(px, pz);
                    if m < min_mask { min_mask = m; }
                    if h < min_h { min_h = h; }
                    let (rc, rk) = map.road_corridor.query_outer_clearance(px, pz, 12.0);
                    if rc < min_rc { min_rc = rc; min_rk = rk; }
                }
            }
            for spec in LANDMARKS.iter() {
                let d = (st.plat_x - spec.x).hypot(st.plat_z - spec.z);
                if d < spec.id.building_clear_radius_m() + 2.0 {
                    issues.push(format!("station {} clips {:?} d={d:.1}m", st.name, spec.id));
                }
            }
            for (sid, &(sx, sz, sw, _)) in spires.iter().enumerate() {
                let hp = sw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5;
                let dx = st.plat_x - sx;
                let dz = st.plat_z - sz;
                let lu = (dx * ca + dz * sa).abs() - hp;
                let lv = (-dx * sa + dz * ca).abs() - hp;
                if lu < STATION_HALF_W_M + 0.5 && lv < STATION_HALF_W_M + 0.5 {
                    issues.push(format!("station {} clips spire {sid}", st.name));
                }
            }
            println!(
                "  STATION {:26} t={:.3} xz=({:7.1},{:7.1}) min_h={:4.1}m min_mask={:.3} min_road_clr={:6.2}m ({:?})",
                st.name, st.t, st.x, st.z, min_h, min_mask, min_rc, min_rk
            );
            if min_mask <= 0.0 || min_h <= 1.0 || min_rc < 2.0 {
                issues.push(format!("station {} h={min_h:.2} mask={min_mask:.3} road_clr={min_rc:.2}m ({min_rk:?})", st.name));
            }
        }
        // Check rail loops and cross-bay link against water, landmarks, spires, and ALL bay/river bridge embankments.
        let min_bay_rail_extra_m = RAIL_BALLAST_HALF_W_M + 10.0;
        for (rname, pts) in [
            ("rail_main", &map.rail_main),
            ("rail_mega", &map.rail_mega),
            ("rail_cross_bay_link", &map.rail_cross_bay_link),
        ] {
            let is_link = rname == "rail_cross_bay_link";
            let mut min_bay_clr = f32::MAX;
            for p in pts {
                if !is_link && !map.is_land(p[0], p[1]) {
                    issues.push(format!("{rname} WET at ({:.1},{:.1})", p[0], p[1]));
                }
                for spec in LANDMARKS.iter() {
                    let d = (p[0] - spec.x).hypot(p[1] - spec.z);
                    let min_d = spec.id.building_clear_radius_m() + RAIL_BALLAST_HALF_W_M - 0.5;
                    if d < min_d {
                        issues.push(format!("{rname} clips {:?} at ({:.1},{:.1}) d={d:.1}<{min_d:.1}", spec.id, p[0], p[1]));
                    }
                }
                for (sid, &(sx, sz, sw, _)) in spires.iter().enumerate() {
                    let hp = sw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5;
                    let dx = p[0] - sx;
                    let dz = p[1] - sz;
                    let lu = (dx * ca + dz * sa).abs() - hp;
                    let lv = (-dx * sa + dz * ca).abs() - hp;
                    let d = lu.max(lv).max(0.0);
                    if d < RAIL_BALLAST_HALF_W_M {
                        issues.push(format!("{rname} clips spire {sid} at ({:.1},{:.1}) d={d:.2}", p[0], p[1]));
                    }
                }
                for b in &map.bridges {
                    let (ts, te) = networks::bridge_touchdown_points(b);
                    let d = coastline::segment_dist(ts, te, p[0], p[1]);
                    let req = b.half_width + min_bay_rail_extra_m;
                    if d < min_bay_clr {
                        min_bay_clr = d;
                    }
                    if d < req {
                        issues.push(format!("{rname} too close to bridge {} [ts,te] at ({:.1},{:.1}) d={d:.1}<{req:.1}", b.name, p[0], p[1]));
                    }
                }
                for rb in &map.river_bridges {
                    let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
                    let d = coastline::segment_dist(ts, te, p[0], p[1]);
                    let req = rb.half_width + RAIL_BALLAST_HALF_W_M + 2.0;
                    if d < req {
                        issues.push(format!("{rname} too close to river bridge {} [ts,te] at ({:.1},{:.1}) d={d:.1}<{req:.1}", rb.name, p[0], p[1]));
                    }
                }
            }
            println!("  {rname}: min_bay_bridge_center_dist={min_bay_clr:.2}m");
        }
        // Assert cross-bay rail link clears Lighthouse and Lighthouse Terminal and merges smoothly.
        let lh_spec = LandmarkId::CoastalLighthouse.spec();
        let lh_d = map
            .rail_cross_bay_link
            .iter()
            .map(|p| (p[0] - lh_spec.x).hypot(p[1] - lh_spec.z))
            .fold(f32::MAX, f32::min);
        assert!(lh_d > 35.0, "rail_cross_bay_link clips CoastalLighthouse: d={lh_d:.1}m");
        if let Some(lh_st) = map.stations.iter().find(|s| s.name == "Lighthouse Terminal") {
            let st_d = map
                .rail_cross_bay_link
                .iter()
                .map(|p| (p[0] - lh_st.plat_x).hypot(p[1] - lh_st.plat_z))
                .fold(f32::MAX, f32::min);
            assert!(st_d > 15.0, "rail_cross_bay_link clips Lighthouse Terminal: d={st_d:.1}m");
        }
        assert_eq!(map.spire_pad_heights.len(), spires.len());
        for (i, &(sx, sz, _, _)) in spires.iter().enumerate() {
            let h_sp = map.height(sx, sz);
            assert!(
                (h_sp - map.spire_pad_heights[i]).abs() < 0.05,
                "Spire {i} center height {h_sp:.3} != pad height {:.3}",
                map.spire_pad_heights[i]
            );
        }
        // Check highway & paved secondary roads against water, landmarks, spires, and river bridges.
        let check_road = |issues: &mut Vec<String>, label: &str, pts: &[[f32; 2]], hw: f32, skip_frontier_water: bool| {
            for p in pts {
                let on_bay_bridge = map.bridges.iter().any(|b| coastline::segment_dist(b.start, b.end, p[0], p[1]) < b.half_width + 4.0);
                let on_river_bridge = map.river_bridges.iter().any(|rb| coastline::segment_dist(rb.start, rb.end, p[0], p[1]) < rb.half_width + 4.0);
                let cb = LandmarkId::CoveredBridge.spec();
                let on_cb = (p[0] - cb.x).hypot(p[1] - cb.z) < 34.0;
                if !on_bay_bridge && !on_river_bridge && !on_cb {
                    let mask = map.land_mask(p[0], p[1]);
                    if mask <= 0.02 {
                        issues.push(format!("{label} LOW/WET mask={mask:.3} at ({:.1},{:.1})", p[0], p[1]));
                    }
                    let (rd, rw, _) = map.river_dist(p[0], p[1]);
                    if !skip_frontier_water && rd < rw - 2.0 {
                        issues.push(format!("{label} CROSSES RIVER without bridge at ({:.1},{:.1}) rd={rd:.1} rw={rw:.1}", p[0], p[1]));
                    }
                }
                for spec in LANDMARKS.iter() {
                    let cr = spec.id.building_clear_radius_m();
                    if cr <= 0.0 { continue; }
                    let d = (p[0] - spec.x).hypot(p[1] - spec.z);
                    if d < cr + hw - 0.5 {
                        issues.push(format!("{label} clips {:?} at ({:.1},{:.1}) d={d:.1}<{:.1}", spec.id, p[0], p[1], cr + hw));
                    }
                }
            }
        };
        check_road(&mut issues, "highway", &map.highway, corridor_profile(RoadCorridorKind::Highway).outer_half_w_m(), false);
        for (i, r) in map.secondary_roads.iter().enumerate() {
            let m = &map.secondary_road_meta[i];
            let hw = corridor_profile(m.kind).outer_half_w_m();
            check_road(&mut issues, &m.slug, r, hw, m.kind == RoadCorridorKind::FrontierTrail);
        }
        // Check Suburban bulbs & collectors stay dry and clear of landmarks.
        for (ci, c) in map.culdesac_collectors.iter().enumerate() {
            check_road(&mut issues, &format!("collector_{ci}"), c, corridor_profile(RoadCorridorKind::Collector).outer_half_w_m(), false);
        }
        for (bi, b) in map.culdesac_bulbs.iter().enumerate() {
            let outer_r = b.radius_m + corridor_profile(RoadCorridorKind::Bulb).inner_curb_w_m;
            if map.land_mask(b.x, b.z) <= 0.05 {
                issues.push(format!("bulb[{bi}] wet at ({:.1},{:.1})", b.x, b.z));
            }
            for spec in LANDMARKS.iter() {
                let d = (b.x - spec.x).hypot(b.z - spec.z);
                if d - outer_r < spec.id.building_clear_radius_m() - 0.1 {
                    issues.push(format!("bulb[{bi}] clips {:?} d={d:.1} outer_r={outer_r:.1}", spec.id));
                }
            }
            for (bj, b2) in map.culdesac_bulbs.iter().enumerate().skip(bi + 1) {
                let d = (b.x - b2.x).hypot(b.z - b2.z);
                if d < b.radius_m + b2.radius_m + 2.0 {
                    issues.push(format!("bulb[{bi}] overlaps bulb[{bj}] d={d:.1}"));
                }
            }
        }
        // Check Suburban bulbs clear each other and collectors.
        let coll_outer_hw = corridor_profile(RoadCorridorKind::Collector).outer_half_w_m();
        for (bi, b) in map.culdesac_bulbs.iter().enumerate() {
            for (ci, coll) in map.culdesac_collectors.iter().enumerate() {
                let d = coastline::polyline_dist(coll, b.x, b.z, false);
                if d < b.radius_m + coll_outer_hw - 2.0 {
                    issues.push(format!("bulb[{bi}] overlaps collector[{ci}] d={d:.1}"));
                }
            }
        }
        // Check Urban & Mega grids have 100% backbone connectivity (same tolerance as placement_audit).
        let polylines_connect = |a: &[[f32; 2]], b: &[[f32; 2]], tol_m: f32| -> bool {
            let tol_sq = tol_m * tol_m;
            for p in a {
                if coastline::polyline_dist_sq(b, p[0], p[1], false) <= tol_sq {
                    return true;
                }
            }
            for p in b {
                if coastline::polyline_dist_sq(a, p[0], p[1], false) <= tol_sq {
                    return true;
                }
            }
            false
        };
        for (label, grid_roads, arterial_range, grid_kind) in [
            ("urban_grid", &map.urban_grid_roads, 13..19, RoadCorridorKind::UrbanGrid),
            ("mega_grid", &map.mega_grid_roads, 19..23, RoadCorridorKind::MegaGrid),
        ] {
            let g = grid_roads.len();
            let tol = corridor_profile(grid_kind).outer_half_w_m() + 12.0;
            let mut parent: Vec<usize> = (0..=g).collect();
            let find = |parent: &mut Vec<usize>, mut x: usize| -> usize {
                while parent[x] != x {
                    parent[x] = parent[parent[x]];
                    x = parent[x];
                }
                x
            };
            let mut backbone: Vec<&[[f32; 2]]> = vec![&map.highway[..]];
            for ai in arterial_range {
                backbone.push(&map.secondary_roads[ai][..]);
            }
            for i in 0..g {
                if backbone.iter().any(|bl| polylines_connect(&grid_roads[i], bl, tol + 3.0)) {
                    let ri = find(&mut parent, i);
                    let rb = find(&mut parent, g);
                    parent[ri] = rb;
                }
                for j in (i + 1)..g {
                    if polylines_connect(&grid_roads[i], &grid_roads[j], tol) {
                        let ri = find(&mut parent, i);
                        let rj = find(&mut parent, j);
                        parent[ri] = rj;
                    }
                }
            }
            let root = find(&mut parent, g);
            for i in 0..g {
                if find(&mut parent, i) != root {
                    issues.push(format!("{label}[{i}] disconnected from arterial/highway backbone"));
                }
            }
        }
        // Check Auto Showcase (-400, -104) & People Showcase (-377.5, -96.5) stay well clear of roads.
        let (clr_sc, k_sc) = map.road_corridor.query_outer_clearance(-400.0, -104.0, 40.0);
        assert!(clr_sc > 30.0, "Auto Showcase too close to {k_sc:?}: {clr_sc:.2}m");
        let (clr_p, k_p) = map.road_corridor.query_outer_clearance(-377.5, -96.5, 40.0);
        assert!(clr_p > 30.0, "People Showcase too close to {k_p:?}: {clr_p:.2}m");
        // Check every non-bridge river crossing is covered by CoveredBridge or a standalone RiverBridgeSpec.
        if !issues.is_empty() {
            println!("=== AUDIT ISSUES ({}) ===", issues.len());
            for is in &issues {
                println!("  ! {is}");
            }
        }
        assert!(issues.is_empty(), "{} topology audit issues found", issues.len());
    }

    #[test]
    fn water_surface_at_classifies_ocean_river_ponds_and_dry_land() {
        let map = IslandMap::new();

        // Open ocean far off the east coast.
        let ocean = map.water_surface_at(1950.0, 0.0);
        assert_eq!(ocean.body_kind, WaterBodyKind::Ocean);
        assert!((ocean.surface_y_m - SEA_LEVEL).abs() < 1e-4);
        assert_eq!(ocean.flow_vel_xz_mps, [0.0, 0.0]);
        assert!(ocean.seabed_y_m >= OCEAN_MIN_SEABED_Y_M - 1e-4 && ocean.seabed_y_m < SEA_LEVEL);

        // Main river under CoveredBridge: positive downhill flow speed (~2.2 m/s) aligned with polyline.
        let cb = LandmarkId::CoveredBridge.spec();
        let river = map.water_surface_at(cb.x, cb.z);
        assert_eq!(river.body_kind, WaterBodyKind::River);
        assert!(river.surface_y_m > SEA_LEVEL);
        let flow_spd = river.flow_vel_xz_mps[0].hypot(river.flow_vel_xz_mps[1]);
        let main_spd = stream_spec(StreamId::RiverMain).flow_speed_mps;
        assert!(
            (flow_spd - main_spd).abs() < 1e-3,
            "expected main river flow speed ~{main_spd}, got {flow_spd}"
        );
        assert!(river.seabed_y_m <= river.surface_y_m - RIVER_MIN_SWIM_DEPTH_M + 1e-4);

        // Tributary flow speed (~3.0 m/s).
        let bn_mid = map.river_branch_n[map.river_branch_n.len() / 2];
        let trib = map.water_surface_at(bn_mid[0], bn_mid[1]);
        assert_eq!(trib.body_kind, WaterBodyKind::River);
        let trib_spd = trib.flow_vel_xz_mps[0].hypot(trib.flow_vel_xz_mps[1]);
        let expected_trib_spd = stream_spec(StreamId::RiverBranchNorth).flow_speed_mps;
        assert!(
            (trib_spd - expected_trib_spd).abs() < 1e-3,
            "expected tributary flow speed ~{expected_trib_spd}, got {trib_spd}"
        );

        // Suburban Central Park Pond (225.0, -195.0) stays elevated above 10 m for pond-swim invariant.
        let park_pond = map.water_surface_at(225.0, -195.0);
        assert_eq!(park_pond.body_kind, WaterBodyKind::Pond);
        assert!(
            park_pond.surface_y_m > 10.0,
            "Central Park Pond surface dropped too low: {:.2}m (expected >10.0m)",
            park_pond.surface_y_m
        );
        assert_eq!(park_pond.flow_vel_xz_mps, [0.0, 0.0]);
        assert!(park_pond.seabed_y_m < park_pond.surface_y_m);

        // Frontier Alpine Tarn (-1285.0, 290.0).
        let tarn = map.water_surface_at(-1285.0, 290.0);
        assert_eq!(tarn.body_kind, WaterBodyKind::Pond);
        assert!(tarn.surface_y_m > park_pond.surface_y_m);
        assert_eq!(tarn.flow_vel_xz_mps, [0.0, 0.0]);
        assert!(tarn.seabed_y_m < tarn.surface_y_m);

        // Dry land at AppleOrchardMarket.
        let orch = LandmarkId::AppleOrchardMarket.spec();
        let dry = map.water_surface_at(orch.x, orch.z);
        assert_eq!(dry.body_kind, WaterBodyKind::None);
        assert_eq!(map.water_kind_at(orch.x, orch.z), WaterBodyKind::None);
        assert!((dry.surface_y_m - SEA_LEVEL).abs() < 1e-4);
        assert!(dry.seabed_y_m > SEA_LEVEL);
    }
}
