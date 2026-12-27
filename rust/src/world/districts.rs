//! Deterministic static district prefab layouts and scene builder for all 7 island zones.
//!
//! Pure-Rust layout logic (`compute_district_layouts`) populates Frontier, Rural, Rurban,
//! Suburban, Peri-Urban, Urban, and Megalopolis using an explicit seeded `StdRng`, clearing
//! landmarks, roads, angled city grids, rails, rivers, bridges, `SKYLINE_SPIRES`, and key
//! sightlines. `build_district_scene` is a thin Godot bridge instantiating baked `.tscn` prefabs.

use crate::physics::vehicles::SHOWCASE_ANCHOR_XZ;
use crate::world::buildings::{BusinessBuildingStyle, business_building_spec};
use crate::world::catalog::companions::{
    APPLE_TREE_RECIPE, CAMPFIRE_RECIPE, FARM_SHED_SILO_COMPANIONS, HAY_WAGON_RECIPE,
    LOG_PILE_RECIPE, MARKET_STALL_RECIPE, NEIGHBORHOOD_HOUSE_COMPANIONS, OUTDOOR_CAFE_TABLE_RECIPE,
    compose_anchor_transform,
};
use crate::world::catalog::defs::TREE_PLANTER_TRUNK_SEAT_Y_M;
use crate::world::catalog::{CatalogAssetId, CatalogLibrary};
use crate::world::caves::registry::SECRET_SITES;
use crate::world::dressing::spatial::is_natural_tree_ground;
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::main_hoard_den::{in_main_hoard_den_clearing, in_main_hoard_den_pad};
use crate::world::map::building_pads::BuildingPadSpec;
use crate::world::map::coastline::segment_dist;
use crate::world::map::networks::bridge_touchdown_points;
use crate::world::map::{
    District, IslandMap, MEGA_GRID_ANGLE_RAD, MEGA_GRID_PERIOD_M, MEGA_GRID_PHASE_M,
    RAIL_BALLAST_HALF_W_M, RoadCorridorKind, SEA_LEVEL, SKYLINE_SPIRE_PLINTH_EXTRA_M,
    SKYLINE_SPIRE_YAW_RAD, URBAN_GRID_ANGLE_RAD, URBAN_GRID_PERIOD_M, URBAN_GRID_PHASE_M,
    corridor_profile, lerp, rotate_grid_xz,
};
use crate::world::mesh_cache::{
    DistrictShellCavity, FARM_SHED_CAVITY, FARM_SILO_OFFSET_M, MEGA_BLOCK_CAVITY,
    NEIGHBORHOOD_HOUSE_CAVITY, URBAN_MIDRISE_CAVITY,
};
use crate::world::road_mesh::sample_terrain_mesh_y;
use crate::world::terrain_chunk::{
    STATIC_TILE_RES, STATIC_TILE_SIZE_M, in_museum_bay_sightline_wedge,
};
use godot::builtin::Vector3;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{MeshInstance3D, Node3D};
use godot::obj::{Gd, NewAlloc};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Curated Megalopolis skyline spires centered on 9 distinct `31.0 deg / 64 m` grid blocks
/// (rotated by `SKYLINE_SPIRE_YAW_RAD = -MEGA_GRID_ANGLE_RAD` in `baker.rs`), strictly inside
/// `rail_mega`, verified dry across full `w + 5.4 m` podium plinths, outside the Museum -> Dome
/// sightline wedge, and clear of roads, rails, bridges, and landmarks.
pub const SKYLINE_SPIRES: &[(f32, f32, f32, f32)] = &[
    (1516.448, -90.964, 24.0, 168.0),   // block (19, -14) - peak central spire
    (1538.581, -376.324, 28.0, 122.0),  // block (17, -18) - north crown tower
    (1560.241, 84.678, 26.0, 108.0),    // block (21, -12) - southeast tower
    (1483.486, -36.105, 30.0, 148.0),   // block (19, -13) - central twin
    (1406.731, -156.889, 26.0, 134.0),  // block (17, -14) - west-mid tower
    (1571.307, -58.001, 24.0, 124.0),   // block (20, -14) - east-mid tower
    (1527.515, -233.644, 28.0, 152.0),  // block (18, -16) - north-center tower
    (1450.524, 18.753, 28.0, 102.0),    // block (19, -12) - south-center tower
    (1461.590, -123.926, 26.0, 96.0),   // block (18, -14) - west-north shoulder
];

/// Fixed RNG seed ensuring reproducible baked layouts across platforms and tests.
pub const DISTRICT_LAYOUT_SEED: u64 = 0x4652_495A_5A59_3037;

/// Minimum center-to-center distance keeping Megalopolis block towers clear of `SKYLINE_SPIRES`.
pub const MEGA_TOWER_SPIRE_CLEAR_M: f32 = 38.0;

/// Extra clearance (meters) keeping district buildings outside `CityArtMuseum` interior visibility.
const MUSEUM_BUILDING_EXTRA_CLEAR_M: f32 = 12.0;

// Target item counts per district scaling static world density to ~3,000–3,450 cohesive prefab
// instances organized into geographic clusters (complemented by batched MultiMesh dressing).
const FRONTIER_PINE_TARGET: usize = 290;
const FRONTIER_BOULDER_TARGET: usize = 72;
const FRONTIER_LOG_PILE_TARGET: usize = 48;
const FRONTIER_SIGNPOST_TARGET: usize = 34;
const FRONTIER_TENT_TARGET: usize = 36;
const FRONTIER_CAMPFIRE_TARGET: usize = 20;
const FRONTIER_PICNIC_TARGET: usize = 22;
const RURAL_HEDGEROW_TARGET: usize = 84;
const RURAL_OAK_TARGET: usize = 76;
const RURAL_APPLE_TREE_TARGET: usize = 72;
const RURAL_SILO_TARGET: usize = 24;
const RURAL_HAY_WAGON_TARGET: usize = 36;
const RURAL_MARKET_STALL_TARGET: usize = 26;
const RURAL_MAILBOX_TARGET: usize = 30;
const RURAL_PICNIC_TARGET: usize = 24;
const RURAL_FOOD_TRUCK_TARGET: usize = 6;
const RURBAN_TREE_TARGET: usize = 94;
const RURBAN_APPLE_TREE_TARGET: usize = 28;
const RURBAN_HOUSE_TARGET: usize = 56;
const RURBAN_BENCH_TARGET: usize = 38;
const RURBAN_PLANTER_TARGET: usize = 38;
const RURBAN_SIGNPOST_TARGET: usize = 20;
const RURBAN_MARKET_STALL_TARGET: usize = 22;
const RURBAN_PICNIC_TARGET: usize = 28;
const RURBAN_LAMP_TARGET: usize = 28;
const SUBURBAN_HOUSE_MAX: usize = 256;
const SUBURBAN_HILLSIDE_HOUSE_EXTRA: usize = 56;
const SUBURBAN_OAK_TARGET: usize = 104;
const SUBURBAN_POOL_TARGET: usize = 40;
const SUBURBAN_MAILBOX_TARGET: usize = 88;
const SUBURBAN_LAMP_TARGET: usize = 64;
const SUBURBAN_BENCH_TARGET: usize = 48;
const SUBURBAN_HYDRANT_TARGET: usize = 36;
const SUBURBAN_PLANTER_TARGET: usize = 44;
const SUBURBAN_PICNIC_TARGET: usize = 32;
const SUBURBAN_FOOD_TRUCK_TARGET: usize = 6;
const PERI_URBAN_MIDRISE_TARGET: usize = 28;
const PERI_URBAN_HOUSE_TARGET: usize = 22;
const PERI_URBAN_OAK_TARGET: usize = 34;
const PERI_URBAN_LAMP_TARGET: usize = 30;
const PERI_URBAN_CAFE_TARGET: usize = 30;
const PERI_URBAN_NEWSSTAND_TARGET: usize = 18;
const PERI_URBAN_FOOD_TRUCK_TARGET: usize = 10;
const PERI_URBAN_MARKET_STALL_TARGET: usize = 18;
const PERI_URBAN_BENCH_TARGET: usize = 24;
const PERI_URBAN_PLANTER_TARGET: usize = 24;
const URBAN_MIDRISE_TARGET: usize = 178;
const URBAN_PIER_TARGET: usize = 14;
const URBAN_SAILBOAT_TARGET: usize = 14;
const URBAN_LAMP_TARGET: usize = 68;
const URBAN_CAFE_TARGET: usize = 64;
const URBAN_BENCH_TARGET: usize = 52;
const URBAN_PLANTER_TARGET: usize = 52;
const URBAN_HYDRANT_TARGET: usize = 34;
const URBAN_NEWSSTAND_TARGET: usize = 28;
const URBAN_OAK_TARGET: usize = 48;
const URBAN_FOOD_TRUCK_TARGET: usize = 14;
const URBAN_MARKET_STALL_TARGET: usize = 26;
const MEGA_BLOCK_TARGET: usize = 216;
const MEGA_LAMP_TARGET: usize = 60;
const MEGA_PLANTER_TARGET: usize = 52;
const MEGA_BENCH_TARGET: usize = 46;
const MEGA_CAFE_TARGET: usize = 44;
const MEGA_NEWSSTAND_TARGET: usize = 28;
const MEGA_HYDRANT_TARGET: usize = 30;
const MEGA_OAK_TARGET: usize = 58;
const MEGA_FOOD_TRUCK_TARGET: usize = 12;
const MEGA_MARKET_STALL_TARGET: usize = 22;

// Full district bounding rectangles spanning curved seams in `map/mod.rs` (meters).
const FRONTIER_RECT_M: [f32; 4] = [-1920.0, -700.0, -960.0, 960.0];
const RURAL_RECT_M: [f32; 4] = [-920.0, -140.0, -960.0, 960.0];
const RURBAN_RECT_M: [f32; 4] = [-340.0, 80.0, -920.0, 920.0];
const SUBURBAN_RECT_M: [f32; 4] = [-120.0, 580.0, -860.0, 900.0];
const PERI_URBAN_RECT_M: [f32; 4] = [360.0, 740.0, -860.0, 700.0];
const URBAN_SCATTER_RECT_M: [f32; 4] = [460.0, 1280.0, -780.0, 860.0];
const MEGA_SCATTER_RECT_M: [f32; 4] = [900.0, 1950.0, -880.0, 560.0];

// Key Suburban pond centers for greenbelt park clusters (matching `ISLAND_PONDS`).
const CENTRAL_PARK_POND_XZ_M: [f32; 2] = [225.0, -195.0];
const NORTH_POND_XZ_M: [f32; 2] = [398.0, -618.0];
const RURAL_LOT_BASE_YAW_RAD: f32 = 0.14;
const FURNITURE_ROAD_MAX_M: f32 = 9.5;
const NEWSSTAND_BLDG_MAX_M: f32 = 16.0;

// Grounding sinks, height floors, and slope tolerances (meters).
const LAND_MASK_MIN_DRY: f32 = 0.06;
const WATER_MASK_MAX_BOAT: f32 = -0.015;
const LAND_MIN_HEIGHT_M: f32 = 0.9;
const TREE_GROUND_SINK_M: f32 = 0.18;
const BOULDER_GROUND_SINK_M: f32 = 0.25;
const HEDGEROW_GROUND_SINK_M: f32 = 0.25;
const DISTRICT_FLOOR_TERRAIN_CLEAR_M: f32 = 0.15;
const DISTRICT_SKIRT_BURY_MIN_M: f32 = 0.15;
pub(crate) const RAMP_TOE_BURY_MIN_M: f32 = 0.05;
const STREET_FURNITURE_GROUND_SINK_M: f32 = 0.08;
const STREET_FURNITURE_MAX_SLOPE_M: f32 = 0.85;
const POOL_SLOPE_SINK_M: f32 = 0.05;
const PIER_SEABED_OFFSET_M: f32 = -4.30;
const SAILBOAT_WATERLINE_OFFSET_M: f32 = -0.35;

// Canonical outer corridor clearances derived from `map::road_spec` (meters).
const HIGHWAY_CLEAR_MARGIN_M: f32 = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m() + 3.0;
const SECONDARY_CLEAR_MARGIN_M: f32 =
    corridor_profile(RoadCorridorKind::SecondaryUrban).outer_half_w_m() + 1.09;
const CULDESAC_CLEAR_MARGIN_M: f32 =
    corridor_profile(RoadCorridorKind::Collector).outer_half_w_m() + 0.5;
const RAIL_CLEAR_MARGIN_M: f32 = 10.5;
const RIVER_CLEAR_MARGIN_M: f32 = 6.5;
const POND_CLEAR_MARGIN_M: f32 = 4.0;
const BRIDGE_CLEAR_MARGIN_M: f32 = 12.0;
/// Matches stepped abutment footing width (`spec.half_width * 2.42`) in `river_bridge_mesh.rs`.
const RIVER_BRIDGE_FOOTING_HALF_W_FACTOR: f32 = 1.22;
const RAIL_STATION_CLEAR_MARGIN_M: f32 = 2.5;
const TURNAROUND_CLEAR_MARGIN_M: f32 = 2.5;
const SEAWALL_CLEAR_MARGIN_M: f32 = 1.5;
const SHOWCASE_CLEAR_RADIUS_M: f32 = 38.0;
const OBB_CLEAR_PAD_M: f32 = 0.6;
const OBB_CELL_SIZE_M: f32 = 32.0;
const FOOTPRINT_INTERIOR_STEP_M: f32 = 3.0;
const BUILDING_FOOTPRINT_STEP_M: f32 = 1.0;
const TERRAIN_GRID_STEP_M: f32 = STATIC_TILE_SIZE_M / STATIC_TILE_RES as f32;
const FARM_SILO_CLEAR_RADIUS_M: f32 = 1.85;
const ACCESSORY_CLEAR_RADIUS_M: f32 = 0.65;
const ACCESSORY_GROUND_SINK_M: f32 = 0.04;
const ACCESSORY_RAIL_CLEAR_M: f32 = RAIL_BALLAST_HALF_W_M + 2.0;
const LOOKOUT_LOS_CORRIDOR_M: f32 = 52.0;
const CASCADE_LOS_CORRIDOR_M: f32 = 44.0;
const RIDGE_CASCADE_CREST_IDX: usize = 8;
const RAMP_SIDE_PAD_M: f32 = 0.4;
// Street-facing perimeter block setbacks keeping front entry ramps clear behind outer sidewalks.
// Urban 70 m pitch: 35.0 - 5.31 outer_hw - 0.45 pad - 2.95 ramp - 5.5 half_depth = 20.79 m max.
const URBAN_BLOCK_SETBACK_M: f32 = 20.0;
const URBAN_BLOCK_FLANK_M: f32 = 14.0;
// Megalopolis 64 m pitch: 32.0 - 5.51 outer_hw - 0.45 pad - 3.70 ramp - 9.5 half_depth = 12.84 m max.
const MEGA_BLOCK_MID_SETBACK_M: f32 = 11.4;
const MEGA_BLOCK_CORNER_SETBACK_M: f32 = 12.0;

// Marina shoreline raymarch settings aligned to `BoardwalkMarina (1005, 420)` bayfront.
const MARINA_Z_MIN_M: f32 = 340.0;
const MARINA_Z_MAX_M: f32 = 620.0;
const MARINA_Z_FALLBACK_MIN_M: f32 = 260.0;
const MARINA_Z_FALLBACK_MAX_M: f32 = 690.0;
const MARINA_SCAN_START_X_M: f32 = 760.0;
const MARINA_SCAN_STEP_M: f32 = 4.0;
const MARINA_PIER_CENTER_OFFSHORE_M: f32 = 12.5;
const MARINA_PIER_HALF_LEN_M: f32 = 12.0;
const MARINA_CHANNEL_BUFFER_M: f32 = 18.0;
const SAILBOAT_CHANNEL_BUFFER_M: f32 = 22.0;

// Spatial hash bucket size covering worst-case item spacing queries in O(1) expected time.
const SPATIAL_CELL_SIZE_M: f32 = 64.0;

/// Canonical prefab kind placed into static district scenes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DistrictItemKind {
    TreePineForest,
    TreeOakPark,
    TreeApple,
    BoulderGranite,
    FarmHedgerow,
    FarmSiloShed,
    NeighborhoodHouseCream,
    NeighborhoodHouseYellow,
    NeighborhoodHouseBlue,
    NeighborhoodHouseMint,
    BackyardPool,
    UrbanMidriseBrick,
    UrbanMidriseCream,
    UrbanMidriseEco,
    MarinaFingerPier,
    SailboatMoored,
    MegaBlockArtDeco,
    MegaBlockSlate,
    MegaBlockGlass,
    StreetLamp,
    ParkBench,
    PicnicTable,
    CampfireRing,
    CampTentBlue,
    CampTentYellow,
    CafeUmbrellaTable,
    MarketStall,
    FoodTruck,
    MailboxPost,
    FireHydrant,
    FlowerPlanter,
    HayWagon,
    LogPile,
    TrailSignpost,
    NewsstandKiosk,
}

impl DistrictItemKind {
    /// Human-readable PascalCase node name prefix used in saved `.tscn` district scenes.
    pub fn node_prefix(self) -> &'static str {
        match self {
            Self::TreePineForest => "Pine",
            Self::TreeOakPark => "Oak",
            Self::TreeApple => "AppleTree",
            Self::BoulderGranite => "Boulder",
            Self::FarmHedgerow => "Hedgerow",
            Self::FarmSiloShed => "SiloShed",
            Self::NeighborhoodHouseCream => "HouseCream",
            Self::NeighborhoodHouseYellow => "HouseYellow",
            Self::NeighborhoodHouseBlue => "HouseBlue",
            Self::NeighborhoodHouseMint => "HouseMint",
            Self::BackyardPool => "Pool",
            Self::UrbanMidriseBrick => "MidriseBrick",
            Self::UrbanMidriseCream => "MidriseCream",
            Self::UrbanMidriseEco => "MidriseEco",
            Self::MarinaFingerPier => "FingerPier",
            Self::SailboatMoored => "Sailboat",
            Self::MegaBlockArtDeco => "MegaArtDeco",
            Self::MegaBlockSlate => "MegaSlate",
            Self::MegaBlockGlass => "MegaGlass",
            Self::StreetLamp => "StreetLamp",
            Self::ParkBench => "ParkBench",
            Self::PicnicTable => "PicnicTable",
            Self::CampfireRing => "Campfire",
            Self::CampTentBlue => "CampTentBlue",
            Self::CampTentYellow => "CampTentYellow",
            Self::CafeUmbrellaTable => "CafeTable",
            Self::MarketStall => "MarketStall",
            Self::FoodTruck => "FoodTruck",
            Self::MailboxPost => "Mailbox",
            Self::FireHydrant => "Hydrant",
            Self::FlowerPlanter => "Planter",
            Self::HayWagon => "HayWagon",
            Self::LogPile => "LogPile",
            Self::TrailSignpost => "Signpost",
            Self::NewsstandKiosk => "Newsstand",
        }
    }

    /// Axis-aligned half-extents `(half_w_x, half_d_z)` used for footprint clearance checks.
    pub fn footprint_half_extents(self) -> [f32; 2] {
        match self {
            Self::TreePineForest | Self::TreeOakPark | Self::TreeApple => [2.2, 2.2],
            Self::BoulderGranite => [1.5, 1.3],
            Self::FarmHedgerow => [1.4, 7.0],
            Self::FarmSiloShed => [5.6, 2.9],
            Self::NeighborhoodHouseCream
            | Self::NeighborhoodHouseYellow
            | Self::NeighborhoodHouseBlue
            | Self::NeighborhoodHouseMint => [4.9, 4.3],
            Self::BackyardPool => [4.0, 2.6],
            Self::UrbanMidriseBrick | Self::UrbanMidriseCream | Self::UrbanMidriseEco => {
                [6.7, 5.7]
            }
            Self::MarinaFingerPier => [1.9, 12.0],
            Self::SailboatMoored => [1.3, 4.3],
            Self::MegaBlockArtDeco | Self::MegaBlockSlate | Self::MegaBlockGlass => [11.0, 9.5],
            Self::StreetLamp => [0.35, 0.35],
            Self::ParkBench => [1.1, 0.4],
            Self::PicnicTable => [1.2, 0.9],
            Self::CampfireRing => [0.95, 0.95],
            Self::CampTentBlue | Self::CampTentYellow => [1.5, 1.8],
            Self::CafeUmbrellaTable => [1.4, 1.0],
            Self::MarketStall => [2.0, 1.2],
            Self::FoodTruck => [1.5, 3.1],
            Self::MailboxPost => [0.3, 0.4],
            Self::FireHydrant => [0.35, 0.35],
            Self::FlowerPlanter => [0.85, 0.5],
            Self::HayWagon => [1.4, 2.5],
            Self::LogPile => [1.4, 2.3],
            Self::TrailSignpost => [0.5, 0.5],
            Self::NewsstandKiosk => [1.5, 1.2],
        }
    }

    /// True for marina piers and sailboats that belong strictly on bay water.
    pub fn is_water_item(self) -> bool {
        matches!(self, Self::MarinaFingerPier | Self::SailboatMoored)
    }

    /// True for architectural footprints requiring corner grounding & slope checks.
    pub fn is_building(self) -> bool {
        self.shell_cavity().is_some()
    }

    /// Canonical ground-floor enterable shell cavity for architectural district prefabs.
    pub const fn shell_cavity(self) -> Option<DistrictShellCavity> {
        match self {
            Self::FarmSiloShed => Some(FARM_SHED_CAVITY),
            Self::NeighborhoodHouseCream
            | Self::NeighborhoodHouseYellow
            | Self::NeighborhoodHouseBlue
            | Self::NeighborhoodHouseMint => Some(NEIGHBORHOOD_HOUSE_CAVITY),
            Self::UrbanMidriseBrick | Self::UrbanMidriseCream | Self::UrbanMidriseEco => {
                Some(URBAN_MIDRISE_CAVITY)
            }
            Self::MegaBlockArtDeco | Self::MegaBlockSlate | Self::MegaBlockGlass => {
                Some(MEGA_BLOCK_CAVITY)
            }
            _ => None,
        }
    }
}

/// Compute the grounded origin Y for an enterable district building so its raised interior floor
/// ALWAYS clears the highest terrain point across the footprint (`max_gy + 0.12 m`). Foundation
/// skirt burial (`<= min_gy - 0.15 m`) is guaranteed upstream by `eval_land_placement`.
fn district_building_y(kind: DistrictItemKind, min_gy: f32, max_gy: f32, fallback_sink_m: f32) -> f32 {
    let Some(c) = kind.shell_cavity() else {
        let sink_m = if is_street_furniture(kind) {
            fallback_sink_m.max(STREET_FURNITURE_GROUND_SINK_M)
        } else {
            fallback_sink_m
        };
        return min_gy - sink_m;
    };
    max_gy - c.floor_y_m + DISTRICT_FLOOR_TERRAIN_CLEAR_M
}

const fn is_street_furniture(kind: DistrictItemKind) -> bool {
    matches!(
        kind,
        DistrictItemKind::StreetLamp
            | DistrictItemKind::FireHydrant
            | DistrictItemKind::FlowerPlanter
            | DistrictItemKind::ParkBench
            | DistrictItemKind::NewsstandKiosk
            | DistrictItemKind::MarketStall
            | DistrictItemKind::MailboxPost
            | DistrictItemKind::PicnicTable
            | DistrictItemKind::CafeUmbrellaTable
            | DistrictItemKind::FoodTruck
            | DistrictItemKind::TrailSignpost
    )
}

/// Deterministic placement record for a single static district prefab instance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistrictItemPlacement {
    pub kind: DistrictItemKind,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw_rad: f32,
    pub scale: f32,
}

/// All 7 baked static district prefab layouts covering the entire `4.0 × 2.2 km` island.
#[derive(Debug, Clone, PartialEq)]
pub struct DistrictLayouts {
    pub frontier_forest: Vec<DistrictItemPlacement>,
    pub rural_farmland: Vec<DistrictItemPlacement>,
    pub rurban_estates: Vec<DistrictItemPlacement>,
    pub suburban_neighborhood: Vec<DistrictItemPlacement>,
    pub peri_urban_strip: Vec<DistrictItemPlacement>,
    pub urban_city_blocks: Vec<DistrictItemPlacement>,
    pub megalopolis_city_blocks: Vec<DistrictItemPlacement>,
}

impl DistrictLayouts {
    /// Return all 7 districts paired with their canonical `(slug, NodeName, items)` metadata.
    pub fn as_scenes(&self) -> [(&'static str, &'static str, &[DistrictItemPlacement]); 7] {
        [
            ("frontier_forest", "FrontierForest", &self.frontier_forest),
            ("rural_farmland", "RuralFarmland", &self.rural_farmland),
            ("rurban_estates", "RurbanEstates", &self.rurban_estates),
            (
                "suburban_neighborhood",
                "SuburbanNeighborhood",
                &self.suburban_neighborhood,
            ),
            ("peri_urban_strip", "PeriUrbanStrip", &self.peri_urban_strip),
            (
                "urban_city_blocks",
                "UrbanCityBlocks",
                &self.urban_city_blocks,
            ),
            (
                "megalopolis_city_blocks",
                "MegalopolisCityBlocks",
                &self.megalopolis_city_blocks,
            ),
        ]
    }
}

struct SpatialGrid {
    cell_m: f32,
    buckets: HashMap<(i32, i32), Vec<[f32; 2]>>,
}

impl SpatialGrid {
    fn new(cell_m: f32) -> Self {
        Self {
            cell_m,
            buckets: HashMap::new(),
        }
    }

    fn key(&self, x: f32, z: f32) -> (i32, i32) {
        (
            (x / self.cell_m).floor() as i32,
            (z / self.cell_m).floor() as i32,
        )
    }

    fn insert(&mut self, x: f32, z: f32) {
        self.buckets.entry(self.key(x, z)).or_default().push([x, z]);
    }

    fn has_within(&self, x: f32, z: f32, min_dist_m: f32) -> bool {
        let min_sq = min_dist_m * min_dist_m;
        let reach = (min_dist_m / self.cell_m).ceil() as i32;
        let (cx, cz) = self.key(x, z);
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let Some(pts) = self.buckets.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for p in pts {
                    let rx = x - p[0];
                    let rz = z - p[1];
                    if rx * rx + rz * rz < min_sq {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[derive(Clone, Copy)]
struct FootprintParams {
    allowed_district: District,
    max_slope_delta_m: f32,
    min_normal_y: f32,
    landmark_extra_m: f32,
    highway_clear_m: f32,
    secondary_clear_m: f32,
    culdesac_clear_m: f32,
    road_outer_pad_m: f32,
    rail_clear_m: f32,
    river_clear_m: f32,
    bridge_clear_m: f32,
    avoid_museum_wedge: bool,
    avoid_los_corridors: bool,
    avoid_skyline_spires: bool,
    skip_ramp_toe: bool,
}

/// Oriented 2D bounding box in world XZ for cross-district exact SAT overlap rejection.
#[derive(Clone, Copy)]
struct PlacedObb {
    x: f32,
    z: f32,
    ax_x: f32,
    ax_z: f32,
    az_x: f32,
    az_z: f32,
    hw: f32,
    hd: f32,
    rad: f32,
}

impl PlacedObb {
    fn from_item(kind: DistrictItemKind, x: f32, z: f32, yaw_rad: f32, scale: f32) -> Self {
        let he = kind.footprint_half_extents();
        let hw = he[0] * scale;
        let hd = he[1] * scale;
        let c = yaw_rad.cos();
        let s = yaw_rad.sin();
        Self {
            x,
            z,
            ax_x: c,
            ax_z: -s,
            az_x: s,
            az_z: c,
            hw,
            hd,
            rad: hw.hypot(hd),
        }
    }

    fn contains_point_within(&self, px: f32, pz: f32, pad_m: f32) -> bool {
        let dx = px - self.x;
        let dz = pz - self.z;
        let lx = dx * self.ax_x + dz * self.ax_z;
        let lz = dx * self.az_x + dz * self.az_z;
        let ox = (lx.abs() - self.hw).max(0.0);
        let oz = (lz.abs() - self.hd).max(0.0);
        ox * ox + oz * oz <= pad_m * pad_m
    }

    fn overlaps(&self, other: &Self, pad_m: f32) -> bool {
        let dx = other.x - self.x;
        let dz = other.z - self.z;
        let r_sum = self.rad + other.rad + pad_m;
        if dx * dx + dz * dz >= r_sum * r_sum {
            return false;
        }
        let hp = pad_m * 0.5;
        let ahw = self.hw + hp;
        let ahd = self.hd + hp;
        let bhw = other.hw + hp;
        let bhd = other.hd + hp;
        for (ux, uz) in [
            (self.ax_x, self.ax_z),
            (self.az_x, self.az_z),
            (other.ax_x, other.ax_z),
            (other.az_x, other.az_z),
        ] {
            let proj_c = (dx * ux + dz * uz).abs();
            let proj_a = ahw * (self.ax_x * ux + self.ax_z * uz).abs()
                + ahd * (self.az_x * ux + self.az_z * uz).abs();
            let proj_b = bhw * (other.ax_x * ux + other.ax_z * uz).abs()
                + bhd * (other.az_x * ux + other.az_z * uz).abs();
            if proj_c >= proj_a + proj_b {
                return false;
            }
        }
        true
    }
}

/// Spatial hash of every placed district item OBB across the entire island (O(1) expected queries).
struct WorldObbRegistry {
    cell_m: f32,
    max_rad: f32,
    buckets: HashMap<(i32, i32), Vec<PlacedObb>>,
}

impl WorldObbRegistry {
    fn new() -> Self {
        Self {
            cell_m: OBB_CELL_SIZE_M,
            max_rad: 0.0,
            buckets: HashMap::new(),
        }
    }

    fn key(&self, x: f32, z: f32) -> (i32, i32) {
        (
            (x / self.cell_m).floor() as i32,
            (z / self.cell_m).floor() as i32,
        )
    }

    fn insert(&mut self, obb: PlacedObb) {
        self.max_rad = self.max_rad.max(obb.rad);
        self.buckets.entry(self.key(obb.x, obb.z)).or_default().push(obb);
    }

    fn overlaps_any(&self, obb: &PlacedObb, pad_m: f32) -> bool {
        let reach = ((obb.rad + self.max_rad + pad_m) / self.cell_m).ceil() as i32;
        let (cx, cz) = self.key(obb.x, obb.z);
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let Some(items) = self.buckets.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for other in items {
                    if obb.overlaps(other, pad_m) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn farm_silo_obb(x: f32, z: f32, yaw_rad: f32, scale: f32) -> PlacedObb {
    let (sx, sz) = local_to_world_xz(
        x,
        z,
        yaw_rad,
        FARM_SILO_OFFSET_M[0] * scale,
        FARM_SILO_OFFSET_M[2] * scale,
    );
    let r = FARM_SILO_CLEAR_RADIUS_M * scale;
    let c = yaw_rad.cos();
    let s = yaw_rad.sin();
    PlacedObb {
        x: sx,
        z: sz,
        ax_x: c,
        ax_z: -s,
        az_x: s,
        az_z: c,
        hw: r,
        hd: r,
        rad: r.hypot(r),
    }
}

/// Front doorway entry ramp OBB matching `placement_audit.rs::building_ramp_obb`, keeping props,
/// tables, benches, and tree planters out of every enterable building's `+Z` entrance ramp
/// (outer clearance margin is supplied by `OBB_CLEAR_PAD_M` in `item_overlaps_any`).
fn building_ramp_clear_obb(
    kind: DistrictItemKind,
    x: f32,
    z: f32,
    yaw_rad: f32,
    scale: f32,
) -> Option<PlacedObb> {
    let c = kind.shell_cavity()?;
    let he = kind.footprint_half_extents();
    let hd = he[1] * scale;
    let ramp_d = c.ramp_depth_m * scale;
    let ramp_hw = (c.door_w_m + 0.40) * 0.5 * scale;
    let (rcx, rcz) = local_to_world_xz(x, z, yaw_rad, 0.0, hd + ramp_d * 0.5);
    let cos_y = yaw_rad.cos();
    let sin_y = yaw_rad.sin();
    let rhd = ramp_d * 0.5;
    Some(PlacedObb {
        x: rcx,
        z: rcz,
        ax_x: cos_y,
        ax_z: -sin_y,
        az_x: sin_y,
        az_z: cos_y,
        hw: ramp_hw,
        hd: rhd,
        rad: ramp_hw.hypot(rhd),
    })
}

fn insert_shell_obbs(
    obb_reg: &mut WorldObbRegistry,
    kind: DistrictItemKind,
    x: f32,
    z: f32,
    yaw_rad: f32,
    scale: f32,
) {
    obb_reg.insert(PlacedObb::from_item(kind, x, z, yaw_rad, scale));
    if kind == DistrictItemKind::FarmSiloShed {
        obb_reg.insert(farm_silo_obb(x, z, yaw_rad, scale));
    }
}

fn insert_item_obbs(
    obb_reg: &mut WorldObbRegistry,
    kind: DistrictItemKind,
    x: f32,
    z: f32,
    yaw_rad: f32,
    scale: f32,
) {
    insert_shell_obbs(obb_reg, kind, x, z, yaw_rad, scale);
    if let Some(ramp_obb) = building_ramp_clear_obb(kind, x, z, yaw_rad, scale) {
        obb_reg.insert(ramp_obb);
    }
}

fn item_overlaps_any(
    obb_reg: &WorldObbRegistry,
    kind: DistrictItemKind,
    x: f32,
    z: f32,
    yaw_rad: f32,
    scale: f32,
    pad_m: f32,
) -> bool {
    let obb = PlacedObb::from_item(kind, x, z, yaw_rad, scale);
    if obb_reg.overlaps_any(&obb, pad_m) {
        return true;
    }
    if let Some(ramp_obb) = building_ramp_clear_obb(kind, x, z, yaw_rad, scale)
        && obb_reg.overlaps_any(&ramp_obb, 0.0)
    {
        return true;
    }
    kind == DistrictItemKind::FarmSiloShed
        && obb_reg.overlaps_any(&farm_silo_obb(x, z, yaw_rad, scale), pad_m)
}

/// Spatial hash of every placed enterable district building and skyline tower plinth OBB
/// used to keep ground-level exterior accessories clear of neighboring buildings.
pub struct BuildingFootprintIndex {
    reg: WorldObbRegistry,
}

impl BuildingFootprintIndex {
    /// Build a spatial index from all district buildings and `SKYLINE_SPIRES` podium plinths.
    pub fn from_world(layouts: &DistrictLayouts) -> Self {
        let mut reg = WorldObbRegistry::new();
        for (_, _, items) in layouts.as_scenes() {
            for it in items {
                if it.kind.is_building() {
                    insert_shell_obbs(&mut reg, it.kind, it.x, it.z, it.yaw_rad, it.scale);
                }
            }
        }
        let (sy, cy) = SKYLINE_SPIRE_YAW_RAD.sin_cos();
        for &(sx, sz, sw, _) in SKYLINE_SPIRES {
            let half = (sw + SKYLINE_SPIRE_PLINTH_EXTRA_M) * 0.5;
            reg.insert(PlacedObb {
                x: sx,
                z: sz,
                ax_x: cy,
                ax_z: -sy,
                az_x: sy,
                az_z: cy,
                hw: half,
                hd: half,
                rad: half.hypot(half),
            });
        }
        Self { reg }
    }

    fn hits_other_building(&self, owner_xz: [f32; 2], wx: f32, wz: f32, pad_m: f32) -> bool {
        let reach = ((pad_m + self.reg.max_rad) / self.reg.cell_m).ceil() as i32;
        let (cx, cz) = self.reg.key(wx, wz);
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let Some(items) = self.reg.buckets.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for obb in items {
                    if (obb.x - owner_xz[0]).hypot(obb.z - owner_xz[1]) < 0.05 {
                        continue;
                    }
                    if obb.contains_point_within(wx, wz, pad_m) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Ground a ground-level decorative exterior accessory (`PottedMiniTree`, `PottedShrub`,
/// `CafeBistroTable`) to `sample_terrain_mesh_y - 0.04 m` and return `None` if its `r = 0.65 m`
/// footprint would clip any road outer corridor, rail corridor, seawall/boardwalk, rail station,
/// water body, or neighboring building OBB. Non-ground-level accessories keep exact building Y.
pub fn ground_and_check_exterior_accessory(
    map: &IslandMap,
    buildings: &BuildingFootprintIndex,
    owner_xz: [f32; 2],
    is_ground_level: bool,
    wx: f32,
    wz: f32,
    wy: f32,
) -> Option<f32> {
    if !is_ground_level {
        return Some(wy);
    }
    if buildings.hits_other_building(owner_xz, wx, wz, ACCESSORY_CLEAR_RADIUS_M) {
        return None;
    }
    let mut clear = true;
    let check_pt = |px: f32, pz: f32| -> bool {
        if map.land_mask(px, pz) <= LAND_MASK_MIN_DRY || map.height(px, pz) <= LAND_MIN_HEIGHT_M {
            return false;
        }
        if map.road_corridor.query_outer_clearance(px, pz, 0.25).0 < 0.25 {
            return false;
        }
        if map.rail_dist(px, pz) < ACCESSORY_RAIL_CLEAR_M {
            return false;
        }
        if map.near_urban_seawall_or_boardwalk(px, pz, 0.2) {
            return false;
        }
        if map.near_rail_station(px, pz, 0.5) {
            return false;
        }
        let (rd, rw, _) = map.river_dist(px, pz);
        if rd < rw + 1.5 || near_any_pond(map, px, pz, 1.0) {
            return false;
        }
        true
    };
    if !check_pt(wx, wz) {
        clear = false;
    } else {
        for i in 0..8 {
            let a = i as f32 * (TAU / 8.0);
            if !check_pt(
                wx + a.cos() * ACCESSORY_CLEAR_RADIUS_M,
                wz + a.sin() * ACCESSORY_CLEAR_RADIUS_M,
            ) {
                clear = false;
                break;
            }
        }
    }
    if !clear {
        return None;
    }
    Some(sample_terrain_mesh_y(map, wx, wz) - ACCESSORY_GROUND_SINK_M)
}

/// Sample the full interior grid (spacing `<= max_step_m`), perimeter, AND every `6.25 m`
/// baked terrain grid vertex lying inside the rotated rectangle centered at `(x, z, yaw_rad)`.
pub fn for_each_rect_terrain_sample(
    x: f32,
    z: f32,
    yaw_rad: f32,
    half_extents: [f32; 2],
    max_step_m: f32,
    mut visit: impl FnMut(f32, f32) -> bool,
) -> bool {
    if !visit(x, z) {
        return false;
    }
    let hw = half_extents[0];
    let hd = half_extents[1];
    let (s, c) = yaw_rad.sin_cos();
    let nx = ((2.0 * hw / max_step_m).ceil() as usize).max(1);
    let nz = ((2.0 * hd / max_step_m).ceil() as usize).max(1);
    for iz in 0..=nz {
        let lz = -hd + 2.0 * hd * (iz as f32 / nz as f32);
        for ix in 0..=nx {
            let lx = -hw + 2.0 * hw * (ix as f32 / nx as f32);
            if !visit(x + lx * c + lz * s, z - lx * s + lz * c) {
                return false;
            }
        }
    }
    // Also visit every 6.25 m terrain mesh vertex inside the rotated rectangle OBB.
    let ext_x = hw * c.abs() + hd * s.abs();
    let ext_z = hw * s.abs() + hd * c.abs();
    let gx0 = ((x - ext_x) / TERRAIN_GRID_STEP_M).ceil() as i32;
    let gx1 = ((x + ext_x) / TERRAIN_GRID_STEP_M).floor() as i32;
    let gz0 = ((z - ext_z) / TERRAIN_GRID_STEP_M).ceil() as i32;
    let gz1 = ((z + ext_z) / TERRAIN_GRID_STEP_M).floor() as i32;
    for gz in gz0..=gz1 {
        let pz = gz as f32 * TERRAIN_GRID_STEP_M;
        let dz = pz - z;
        for gx in gx0..=gx1 {
            let px = gx as f32 * TERRAIN_GRID_STEP_M;
            let dx = px - x;
            let lx = dx * c - dz * s;
            let lz = dx * s + dz * c;
            if lx.abs() <= hw && lz.abs() <= hd && !visit(px, pz) {
                return false;
            }
        }
    }
    true
}

/// Candidate roadside or building-frontage placement anchor.
#[derive(Clone, Copy)]
struct PlacementAnchor {
    x: f32,
    z: f32,
    /// Yaw aligning local `+Z` parallel to the road or building wall.
    yaw_along: f32,
    /// Yaw aligning local `+Z` directly toward the road or away from the building facade.
    yaw_facing: f32,
}

fn for_each_footprint_sample(
    x: f32,
    z: f32,
    yaw_rad: f32,
    half_extents: [f32; 2],
    scale: f32,
    visit: impl FnMut(f32, f32) -> bool,
) -> bool {
    for_each_rect_terrain_sample(
        x,
        z,
        yaw_rad,
        [half_extents[0] * scale, half_extents[1] * scale],
        FOOTPRINT_INTERIOR_STEP_M,
        visit,
    )
}

fn closest_point_on_segment(a: [f32; 2], b: [f32; 2], x: f32, z: f32) -> ([f32; 2], f32) {
    let abx = b[0] - a[0];
    let abz = b[1] - a[1];
    let len_sq = abx * abx + abz * abz;
    let t = if len_sq < 1e-6 {
        0.0
    } else {
        (((x - a[0]) * abx + (z - a[1]) * abz) / len_sq).clamp(0.0, 1.0)
    };
    let px = a[0] + abx * t;
    let pz = a[1] + abz * t;
    ([px, pz], (x - px).hypot(z - pz))
}

fn nearest_road_facing_yaw(map: &IslandMap, x: f32, z: f32, fallback_yaw: f32) -> f32 {
    let mut best_d = 140.0_f32;
    let mut best_pt = [x, z];
    let mut scan_poly = |poly: &[[f32; 2]]| {
        for seg in poly.windows(2) {
            let (pt, d) = closest_point_on_segment(seg[0], seg[1], x, z);
            if d < best_d {
                best_d = d;
                best_pt = pt;
            }
        }
    };
    scan_poly(&map.highway);
    for r in &map.secondary_roads {
        scan_poly(r);
    }
    for c in &map.culdesac_collectors {
        scan_poly(c);
    }
    for s in &map.culdesac_stems {
        scan_poly(s);
    }
    for b in &map.culdesac_bulbs {
        let d = (x - b.x).hypot(z - b.z);
        if d < best_d {
            best_d = d;
            best_pt = [b.x, b.z];
        }
    }
    if best_d < 139.0 {
        (best_pt[0] - x).atan2(best_pt[1] - z)
    } else {
        fallback_yaw
    }
}

fn collect_polyline_curbs(
    map: &IslandMap,
    polylines: &[&[[f32; 2]]],
    step_m: f32,
    offsets_m: &[f32],
    allowed: District,
) -> Vec<PlacementAnchor> {
    let mut out = Vec::new();
    for &poly in polylines {
        if poly.len() < 2 {
            continue;
        }
        let mut next_sample = step_m * 0.5;
        let mut accum = 0.0_f32;
        for seg in poly.windows(2) {
            let dx = seg[1][0] - seg[0][0];
            let dz = seg[1][1] - seg[0][1];
            let len = dx.hypot(dz);
            if len < 1e-3 {
                continue;
            }
            let tx = dx / len;
            let tz = dz / len;
            let nx = -tz;
            let nz = tx;
            let yaw_along = tx.atan2(tz);
            while next_sample <= accum + len {
                let frac = (next_sample - accum) / len;
                let px = seg[0][0] + dx * frac;
                let pz = seg[0][1] + dz * frac;
                for &off in offsets_m {
                    for side in [-1.0_f32, 1.0_f32] {
                        let ax = px + nx * side * off;
                        let az = pz + nz * side * off;
                        if map.district_at(ax, az) == allowed
                            && map.land_mask(ax, az) > LAND_MASK_MIN_DRY
                        {
                            let yaw_facing = (-side * nx).atan2(-side * nz);
                            out.push(PlacementAnchor {
                                x: ax,
                                z: az,
                                yaw_along: if side > 0.0 { yaw_along } else { yaw_along + PI },
                                yaw_facing,
                            });
                        }
                    }
                }
                next_sample += step_m;
            }
            accum += len;
        }
    }
    out
}

fn collect_culdesac_curbs(
    map: &IslandMap,
    step_m: f32,
    collector_offs: &[f32],
    stem_offs: &[f32],
    bulb_extras: &[f32],
) -> Vec<PlacementAnchor> {
    let coll_refs: Vec<&[[f32; 2]]> = map.culdesac_collectors.iter().map(Vec::as_slice).collect();
    let stem_refs: Vec<&[[f32; 2]]> = map.culdesac_stems.iter().map(Vec::as_slice).collect();
    let mut out = collect_polyline_curbs(map, &coll_refs, step_m, collector_offs, District::Suburban);
    out.extend(collect_polyline_curbs(
        map,
        &stem_refs,
        step_m,
        stem_offs,
        District::Suburban,
    ));
    for bulb in &map.culdesac_bulbs {
        for &extra in bulb_extras {
            let r = bulb.radius_m + extra;
            let count = ((TAU * r / step_m).round() as usize).clamp(6, 20);
            for i in 0..count {
                let a = (i as f32 / count as f32) * TAU;
                let ux = a.cos();
                let uz = a.sin();
                let ax = bulb.x + ux * r;
                let az = bulb.z + uz * r;
                if map.district_at(ax, az) == District::Suburban
                    && map.land_mask(ax, az) > LAND_MASK_MIN_DRY
                {
                    let yaw_facing = (-ux).atan2(-uz);
                    let yaw_along = (-uz).atan2(ux);
                    out.push(PlacementAnchor {
                        x: ax,
                        z: az,
                        yaw_along,
                        yaw_facing,
                    });
                }
            }
        }
    }
    out
}

fn collect_building_front_anchors(
    map: &IslandMap,
    buildings: &[DistrictItemPlacement],
    forward_offs: &[f32],
    side_offs: &[f32],
    allowed: District,
) -> Vec<PlacementAnchor> {
    let mut out = Vec::new();
    for b in buildings {
        let fx = b.yaw_rad.sin();
        let fz = b.yaw_rad.cos();
        let rx = b.yaw_rad.cos();
        let rz = -b.yaw_rad.sin();
        for &fwd in forward_offs {
            for &side in side_offs {
                let ax = b.x + fx * fwd + rx * side;
                let az = b.z + fz * fwd + rz * side;
                if map.district_at(ax, az) == allowed && map.land_mask(ax, az) > LAND_MASK_MIN_DRY {
                    out.push(PlacementAnchor {
                        x: ax,
                        z: az,
                        yaw_along: b.yaw_rad + FRAC_PI_2,
                        yaw_facing: b.yaw_rad,
                    });
                }
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn place_from_anchors(
    map: &IslandMap,
    rng: &mut StdRng,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    kind_grid: &mut SpatialGrid,
    anchors: &[PlacementAnchor],
    target: usize,
    min_spacing_m: f32,
    sink_m: f32,
    kind: DistrictItemKind,
    use_along_yaw: bool,
    params: FootprintParams,
) -> usize {
    if anchors.is_empty() || target == 0 {
        return 0;
    }
    let mut order: Vec<usize> = (0..anchors.len()).collect();
    order.shuffle(rng);
    let mut added = 0usize;
    for idx in order {
        if added >= target {
            break;
        }
        let a = anchors[idx];
        if kind_grid.has_within(a.x, a.z, min_spacing_m) {
            continue;
        }
        let yaw = if use_along_yaw { a.yaw_along } else { a.yaw_facing };
        if item_overlaps_any(obb_reg, kind, a.x, a.z, yaw, 1.0, OBB_CLEAR_PAD_M) {
            continue;
        }
        let Some((min_gy, max_gy)) = eval_land_placement(map, kind, a.x, a.z, yaw, 1.0, params)
        else {
            continue;
        };
        insert_item_obbs(obb_reg, kind, a.x, a.z, yaw, 1.0);
        kind_grid.insert(a.x, a.z);
        out.push(DistrictItemPlacement {
            kind,
            x: a.x,
            y: district_building_y(kind, min_gy, max_gy, sink_m),
            z: a.z,
            yaw_rad: yaw,
            scale: 1.0,
        });
        added += 1;
    }
    added
}

fn near_any_pond(map: &IslandMap, x: f32, z: f32, margin_m: f32) -> bool {
    for p in &map.ponds {
        let rx = (p.rx_m + margin_m).max(1.0);
        let rz = (p.rz_m + margin_m).max(1.0);
        let dx = (x - p.x) / rx;
        let dz = (z - p.z) / rz;
        if dx * dx + dz * dz < 1.0 {
            return true;
        }
    }
    false
}

fn near_any_bridge_or_approach(map: &IslandMap, x: f32, z: f32, margin_m: f32) -> bool {
    for b in &map.bridges {
        let (t_start, t_end) = bridge_touchdown_points(b);
        if segment_dist(t_start, t_end, x, z) < b.half_width + margin_m {
            return true;
        }
    }
    for rb in &map.river_bridges {
        let (t_start, t_end) = IslandMap::river_bridge_touchdown_points(rb);
        let clear_hw = rb.half_width * RIVER_BRIDGE_FOOTING_HALF_W_FACTOR + margin_m;
        if segment_dist(t_start, t_end, x, z) < clear_hw {
            return true;
        }
    }
    false
}

fn in_rural_vista_corridor(map: &IslandMap, x: f32, z: f32) -> bool {
    let orchard = LandmarkId::AppleOrchardMarket.spec();
    let lookout = LandmarkId::FireLookout.spec();
    let origin = [orchard.x, orchard.z];
    if segment_dist(origin, [lookout.x, lookout.z], x, z) < LOOKOUT_LOS_CORRIDOR_M {
        return true;
    }
    if let Some(&crest) = map.ridge_cascade.get(RIDGE_CASCADE_CREST_IDX)
        && segment_dist(origin, crest, x, z) < CASCADE_LOS_CORRIDOR_M
    {
        return true;
    }
    false
}

fn for_each_building_footprint_sample(
    x: f32,
    z: f32,
    yaw_rad: f32,
    kind: DistrictItemKind,
    scale: f32,
    mut visit: impl FnMut(f32, f32) -> bool,
) -> bool {
    let half_extents = kind.footprint_half_extents();
    let Some(c) = kind.shell_cavity() else {
        return for_each_footprint_sample(x, z, yaw_rad, half_extents, scale, &mut visit);
    };
    if !for_each_rect_terrain_sample(
        x,
        z,
        yaw_rad,
        [half_extents[0] * scale, half_extents[1] * scale],
        BUILDING_FOOTPRINT_STEP_M,
        &mut visit,
    ) {
        return false;
    }
    // Full front entry ramp footprint extending past `+depth * 0.5` along local `+Z`.
    let ramp_half_w = (c.door_w_m * 0.5 + RAMP_SIDE_PAD_M) * scale;
    let ramp_half_d = (c.ramp_depth_m * 0.5) * scale;
    let (rx, rz) = local_to_world_xz(
        x,
        z,
        yaw_rad,
        0.0,
        (c.depth_m * 0.5 + c.ramp_depth_m * 0.5) * scale,
    );
    for_each_rect_terrain_sample(
        rx,
        rz,
        yaw_rad,
        [ramp_half_w, ramp_half_d],
        BUILDING_FOOTPRINT_STEP_M,
        &mut visit,
    )
}

fn for_each_detached_silo_sample(
    x: f32,
    z: f32,
    yaw_rad: f32,
    scale: f32,
    mut visit: impl FnMut(f32, f32) -> bool,
) -> bool {
    let (sx, sz) = local_to_world_xz(
        x,
        z,
        yaw_rad,
        FARM_SILO_OFFSET_M[0] * scale,
        FARM_SILO_OFFSET_M[2] * scale,
    );
    let r = FARM_SILO_CLEAR_RADIUS_M * scale;
    for_each_rect_terrain_sample(sx, sz, yaw_rad, [r, r], 1.8, &mut visit)
}

fn clears_skyline_spires(x: f32, z: f32, item_half_diag_m: f32) -> bool {
    let (sa, ca) = MEGA_GRID_ANGLE_RAD.sin_cos();
    for &(sx, sz, sw, _) in SKYLINE_SPIRES {
        let dist = (x - sx).hypot(z - sz);
        let plinth_half = sw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5;
        let min_d = MEGA_TOWER_SPIRE_CLEAR_M.max(plinth_half + item_half_diag_m + 2.5);
        if dist < min_d {
            return false;
        }
        let dx = x - sx;
        let dz = z - sz;
        let lu = (dx * ca + dz * sa).abs();
        let lv = (-dx * sa + dz * ca).abs();
        if lu < plinth_half + item_half_diag_m + 1.0 && lv < plinth_half + item_half_diag_m + 1.0 {
            return false;
        }
    }
    true
}

fn has_facing_street(map: &IslandMap, x: f32, z: f32, yaw_rad: f32, probe_dist_m: f32) -> bool {
    let (s, c) = yaw_rad.sin_cos();
    let fx = x + s * probe_dist_m;
    let fz = z + c * probe_dist_m;
    map.road_corridor.query_asphalt_clearance(fx, fz, 6.0).0 <= 5.5
}

fn eval_land_placement(
    map: &IslandMap,
    kind: DistrictItemKind,
    x: f32,
    z: f32,
    yaw_rad: f32,
    scale: f32,
    params: FootprintParams,
) -> Option<(f32, f32)> {
    if map.district_at(x, z) != params.allowed_district {
        return None;
    }
    let he = kind.footprint_half_extents();
    let half_diag = (he[0] * scale).hypot(he[1] * scale);
    let showcase_r = SHOWCASE_CLEAR_RADIUS_M + half_diag;
    let sdx = x - SHOWCASE_ANCHOR_XZ[0];
    let sdz = z - SHOWCASE_ANCHOR_XZ[1];
    if sdx * sdx + sdz * sdz < showcase_r * showcase_r {
        return None;
    }
    if params.avoid_skyline_spires && !clears_skyline_spires(x, z, half_diag) {
        return None;
    }
    if in_main_hoard_den_pad(x, z) {
        return None;
    }
    if params.avoid_los_corridors
        && (in_rural_vista_corridor(map, x, z) || in_main_hoard_den_clearing(x, z))
    {
        return None;
    }
    if kind.is_building() {
        let obb = PlacedObb::from_item(kind, x, z, yaw_rad, scale);
        if SECRET_SITES
            .iter()
            .any(|s| obb.contains_point_within(s.x_m, s.z_m, s.exterior_radius_m + 1.5))
        {
            return None;
        }
    }
    for spec in LANDMARKS.iter() {
        let museum_extra = if kind.is_building() && spec.id == LandmarkId::CityArtMuseum {
            MUSEUM_BUILDING_EXTRA_CLEAR_M
        } else {
            0.0
        };
        let min_r =
            spec.id.building_clear_radius_m() + half_diag + params.landmark_extra_m + museum_extra;
        let dx = x - spec.x;
        let dz = z - spec.z;
        if dx * dx + dz * dz < min_r * min_r {
            return None;
        }
    }
    if map.normal(x, z)[1] < params.min_normal_y {
        return None;
    }

    let mut min_gy = f32::INFINITY;
    let mut max_gy = f32::NEG_INFINITY;
    let mut check_sample = |px: f32, pz: f32, track_height: bool| -> bool {
        if map.land_mask(px, pz) <= LAND_MASK_MIN_DRY {
            return false;
        }
        let h = sample_terrain_mesh_y(map, px, pz).max(map.height(px, pz));
        if h <= LAND_MIN_HEIGHT_M {
            return false;
        }
        if track_height {
            min_gy = min_gy.min(h);
            max_gy = max_gy.max(h);
        }
        if params.avoid_museum_wedge && in_museum_bay_sightline_wedge(px, pz) {
            return false;
        }
        if map
            .road_corridor
            .query_outer_clearance(px, pz, params.road_outer_pad_m)
            .0
            < params.road_outer_pad_m
        {
            return false;
        }
        if map.highway_dist(px, pz) < params.highway_clear_m {
            return false;
        }
        if map.secondary_road_dist(px, pz) < params.secondary_clear_m {
            return false;
        }
        if params.culdesac_clear_m > 0.0 && map.culdesac_dist(px, pz) < params.culdesac_clear_m {
            return false;
        }
        if map.rail_dist(px, pz) < params.rail_clear_m {
            return false;
        }
        if map.near_rail_station(px, pz, RAIL_STATION_CLEAR_MARGIN_M) {
            return false;
        }
        if map.near_north_turnaround(px, pz, TURNAROUND_CLEAR_MARGIN_M) {
            return false;
        }
        if map.near_urban_seawall_or_boardwalk(px, pz, SEAWALL_CLEAR_MARGIN_M) {
            return false;
        }
        let (rd, rw, _) = map.river_dist(px, pz);
        if rd < rw + params.river_clear_m {
            return false;
        }
        if near_any_pond(map, px, pz, POND_CLEAR_MARGIN_M) {
            return false;
        }
        if near_any_bridge_or_approach(map, px, pz, params.bridge_clear_m) {
            return false;
        }
        true
    };
    let ok = for_each_building_footprint_sample(x, z, yaw_rad, kind, scale, |px, pz| {
        check_sample(px, pz, true)
    }) && (kind != DistrictItemKind::FarmSiloShed
        || for_each_detached_silo_sample(x, z, yaw_rad, scale, |px, pz| {
            check_sample(px, pz, false)
        }));
    let max_allowed_slope = match kind.shell_cavity() {
        Some(c) => {
            let max_foundation_slope = (c.floor_y_m - c.foundation_bottom_y_m)
                - DISTRICT_FLOOR_TERRAIN_CLEAR_M
                - DISTRICT_SKIRT_BURY_MIN_M;
            params.max_slope_delta_m.min(max_foundation_slope)
        }
        None => params.max_slope_delta_m,
    };
    if !ok || max_gy - min_gy > max_allowed_slope {
        return None;
    }
    // Enforce walkable ramp-toe grounding on every enterable building so zero drop-offs form
    // where the front entry ramp meets sidewalk or plaza terrain.
    if !params.skip_ramp_toe
        && let Some(c) = kind.shell_cavity()
    {
        let toe_lz = (c.depth_m * 0.5 + c.ramp_depth_m) * scale;
        let hw_door = c.door_w_m * 0.5 * scale;
        let mut toe_min_gy = f32::INFINITY;
        for lx in [-hw_door, 0.0, hw_door] {
            let (tx, tz) = local_to_world_xz(x, z, yaw_rad, lx, toe_lz);
            toe_min_gy = toe_min_gy.min(sample_terrain_mesh_y(map, tx, tz));
        }
        let building_y = district_building_y(kind, min_gy, max_gy, 0.0);
        let world_ramp_toe_y = building_y + c.ramp_bottom_y_m * scale;
        if world_ramp_toe_y > toe_min_gy - RAMP_TOE_BURY_MIN_M {
            return None;
        }
    }
    Some((min_gy, max_gy))
}

fn house_variant(idx: usize) -> DistrictItemKind {
    match idx % 4 {
        0 => DistrictItemKind::NeighborhoodHouseCream,
        1 => DistrictItemKind::NeighborhoodHouseYellow,
        2 => DistrictItemKind::NeighborhoodHouseBlue,
        _ => DistrictItemKind::NeighborhoodHouseMint,
    }
}

fn midrise_variant(idx: usize) -> DistrictItemKind {
    match idx % 3 {
        0 => DistrictItemKind::UrbanMidriseBrick,
        1 => DistrictItemKind::UrbanMidriseCream,
        _ => DistrictItemKind::UrbanMidriseEco,
    }
}

fn grid_cell_world_xz(
    iu: i32,
    iv: i32,
    sub_u: f32,
    sub_v: f32,
    angle_rad: f32,
    period_m: f32,
    phase_m: f32,
) -> [f32; 2] {
    let u = (iu as f32 + 0.5) * period_m + phase_m + sub_u;
    let v = (iv as f32 + 0.5) * period_m + phase_m + sub_v;
    let c = angle_rad.cos();
    let s = angle_rad.sin();
    [u * c - v * s, u * s + v * c]
}

struct ScatterSpec {
    rect: [f32; 4],
    target: usize,
    attempts: usize,
    min_spacing_m: f32,
    sink_m: f32,
    scale_range: (f32, f32),
    params: FootprintParams,
}

#[allow(clippy::too_many_arguments)]
fn scatter_in_rect(
    map: &IslandMap,
    rng: &mut StdRng,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    grid: &mut SpatialGrid,
    spec: ScatterSpec,
    pick_kind: impl Fn(usize) -> DistrictItemKind,
    pick_yaw: impl Fn(&mut StdRng, usize, f32, f32) -> f32,
) {
    let mut added = 0usize;
    for _ in 0..spec.attempts {
        if added >= spec.target {
            break;
        }
        let x = rng.gen_range(spec.rect[0]..spec.rect[1]);
        let z = rng.gen_range(spec.rect[2]..spec.rect[3]);
        if grid.has_within(x, z, spec.min_spacing_m) {
            continue;
        }
        let kind = pick_kind(added);
        let yaw = pick_yaw(rng, added, x, z);
        let scale = if (spec.scale_range.1 - spec.scale_range.0).abs() < 1e-4 {
            spec.scale_range.0
        } else {
            rng.gen_range(spec.scale_range.0..spec.scale_range.1)
        };
        if item_overlaps_any(obb_reg, kind, x, z, yaw, scale, OBB_CLEAR_PAD_M) {
            continue;
        }
        let Some((min_gy, max_gy)) = eval_land_placement(map, kind, x, z, yaw, scale, spec.params)
        else {
            continue;
        };
        insert_item_obbs(obb_reg, kind, x, z, yaw, scale);
        grid.insert(x, z);
        out.push(DistrictItemPlacement {
            kind,
            x,
            y: district_building_y(kind, min_gy, max_gy, spec.sink_m),
            z,
            yaw_rad: yaw,
            scale,
        });
        added += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn scatter_avoiding(
    map: &IslandMap,
    rng: &mut StdRng,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    own_grid: &mut SpatialGrid,
    avoid_grid: &SpatialGrid,
    avoid_dist_m: f32,
    spec: ScatterSpec,
    kind: DistrictItemKind,
    pick_yaw: impl Fn(&mut StdRng, usize, f32, f32) -> f32,
) {
    let mut added = 0usize;
    for _ in 0..spec.attempts {
        if added >= spec.target {
            break;
        }
        let x = rng.gen_range(spec.rect[0]..spec.rect[1]);
        let z = rng.gen_range(spec.rect[2]..spec.rect[3]);
        if own_grid.has_within(x, z, spec.min_spacing_m)
            || avoid_grid.has_within(x, z, avoid_dist_m)
        {
            continue;
        }
        let yaw = pick_yaw(rng, added, x, z);
        let obb = PlacedObb::from_item(kind, x, z, yaw, 1.0);
        if obb_reg.overlaps_any(&obb, OBB_CLEAR_PAD_M) {
            continue;
        }
        let Some((min_gy, _)) = eval_land_placement(map, kind, x, z, yaw, 1.0, spec.params) else {
            continue;
        };
        obb_reg.insert(obb);
        own_grid.insert(x, z);
        out.push(DistrictItemPlacement {
            kind,
            x,
            y: min_gy - spec.sink_m,
            z,
            yaw_rad: yaw,
            scale: 1.0,
        });
        added += 1;
    }
}

/// Transform local `(lx, lz)` inside an anchor frame at `(ox, oz, yaw_rad)` into world XZ.
#[inline]
fn local_to_world_xz(ox: f32, oz: f32, yaw_rad: f32, lx: f32, lz: f32) -> (f32, f32) {
    let (s, c) = yaw_rad.sin_cos();
    (ox + lx * c + lz * s, oz - lx * s + lz * c)
}

/// Canonical validated placement helper shared by every district scatter and cluster builder.
#[allow(clippy::too_many_arguments)]
fn try_place_item(
    map: &IslandMap,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    kind: DistrictItemKind,
    x: f32,
    z: f32,
    yaw_rad: f32,
    scale: f32,
    sink_m: f32,
    obb_pad_m: f32,
    params: FootprintParams,
) -> Option<DistrictItemPlacement> {
    if item_overlaps_any(obb_reg, kind, x, z, yaw_rad, scale, obb_pad_m) {
        return None;
    }
    let (min_gy, max_gy) = eval_land_placement(map, kind, x, z, yaw_rad, scale, params)?;
    insert_item_obbs(obb_reg, kind, x, z, yaw_rad, scale);
    let p = DistrictItemPlacement {
        kind,
        x,
        y: district_building_y(kind, min_gy, max_gy, sink_m),
        z,
        yaw_rad,
        scale,
    };
    out.push(p);
    Some(p)
}

/// Collect roadside anchors specifically spaced wide enough for a `FoodTruck` (`half_w = 1.5 m`)
/// aligned parallel to the road while staying strictly within `9.5 m` of the outer road edge.
fn collect_food_truck_curbs(
    map: &IslandMap,
    allowed: District,
    include_grid: Option<&[&[[f32; 2]]]>,
    include_collectors: bool,
) -> Vec<PlacementAnchor> {
    let hwy_outer = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m();
    let sec_kind = match allowed {
        District::Suburban => RoadCorridorKind::SecondarySuburban,
        District::PeriUrban | District::Urban | District::Megalopolis => {
            RoadCorridorKind::SecondaryUrban
        }
        _ => RoadCorridorKind::SecondaryPaved,
    };
    let sec_outer = corridor_profile(sec_kind).outer_half_w_m();
    let sec_refs: Vec<&[[f32; 2]]> = map
        .secondary_roads
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            let meta = &map.secondary_road_meta[*i];
            !matches!(meta.kind, RoadCorridorKind::FrontierTrail)
        })
        .map(|(_, r)| r.as_slice())
        .collect();
    let mut out = collect_polyline_curbs(
        map,
        &sec_refs,
        14.0,
        &[sec_outer + 3.0, sec_outer + 4.3],
        allowed,
    );
    out.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        18.0,
        &[hwy_outer + 4.9, hwy_outer + 6.2],
        allowed,
    ));
    if let Some(grid_refs) = include_grid {
        let g_kind = if allowed == District::Megalopolis {
            RoadCorridorKind::MegaGrid
        } else {
            RoadCorridorKind::UrbanGrid
        };
        let g_outer = corridor_profile(g_kind).outer_half_w_m();
        out.extend(collect_polyline_curbs(
            map,
            grid_refs,
            12.0,
            &[g_outer + 2.5, g_outer + 3.7],
            allowed,
        ));
    }
    if include_collectors {
        let coll_outer = corridor_profile(RoadCorridorKind::Collector).outer_half_w_m();
        let coll_refs: Vec<&[[f32; 2]]> =
            map.culdesac_collectors.iter().map(Vec::as_slice).collect();
        out.extend(collect_polyline_curbs(
            map,
            &coll_refs,
            14.0,
            &[coll_outer + 2.4, coll_outer + 3.6],
            allowed,
        ));
    }
    out
}

/// Place paired roadside `MarketStall` farm/market stands at curb anchors while honoring spacing.
#[allow(clippy::too_many_arguments)]
fn place_paired_market_stalls(
    map: &IslandMap,
    rng: &mut StdRng,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    stall_grid: &mut SpatialGrid,
    anchors: &[PlacementAnchor],
    target: usize,
    min_pair_gap_m: f32,
    sink_m: f32,
    params: FootprintParams,
) -> usize {
    if anchors.is_empty() || target == 0 {
        return 0;
    }
    let mut order: Vec<usize> = (0..anchors.len()).collect();
    order.shuffle(rng);
    let mut added = 0usize;
    for idx in order {
        if added >= target {
            break;
        }
        let a = anchors[idx];
        if stall_grid.has_within(a.x, a.z, min_pair_gap_m) {
            continue;
        }
        let Some(first) = try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::MarketStall,
            a.x,
            a.z,
            a.yaw_facing,
            1.0,
            sink_m,
            OBB_CLEAR_PAD_M,
            params,
        ) else {
            continue;
        };
        stall_grid.insert(first.x, first.z);
        added += 1;
        if added < target {
            for side in [5.0_f32, -5.0_f32] {
                let (sx, sz) = local_to_world_xz(first.x, first.z, first.yaw_rad, side, 0.0);
                if try_place_item(
                    map,
                    out,
                    obb_reg,
                    DistrictItemKind::MarketStall,
                    sx,
                    sz,
                    first.yaw_rad,
                    1.0,
                    sink_m,
                    OBB_CLEAR_PAD_M,
                    params,
                )
                .is_some()
                {
                    stall_grid.insert(sx, sz);
                    added += 1;
                    break;
                }
            }
        }
    }
    added
}

/// Shared Urban/Megalopolis courtyard & plaza cluster builder anchoring cafes, planters, benches,
/// market stalls, and shade oaks right around street-facing building pads (away from front doors).
#[allow(clippy::too_many_arguments)]
fn place_city_courtyard_clusters(
    map: &IslandMap,
    rng: &mut StdRng,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    anchors: &[PlacementAnchor],
    cafe_grid: &mut SpatialGrid,
    bench_grid: &mut SpatialGrid,
    planter_grid: &mut SpatialGrid,
    stall_grid: &mut SpatialGrid,
    oak_grid: &mut SpatialGrid,
    cafe_left: &mut usize,
    bench_left: &mut usize,
    planter_left: &mut usize,
    stall_left: &mut usize,
    oak_left: &mut usize,
    params: FootprintParams,
) {
    let mut order: Vec<usize> = (0..anchors.len()).collect();
    order.shuffle(rng);
    let mut cluster_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    for (ci, idx) in order.into_iter().enumerate() {
        if *cafe_left == 0
            && *bench_left == 0
            && *planter_left == 0
            && *stall_left == 0
            && *oak_left == 0
        {
            break;
        }
        let a = anchors[idx];
        if cluster_grid.has_within(a.x, a.z, 22.0) {
            continue;
        }
        let mode = ci % 3;
        let mut any_placed = false;
        if mode == 0 && *cafe_left >= 2 {
            // Courtyard cafe seating pair + flanking planter + bench.
            if let Some(c1) = try_place_item(
                map,
                out,
                obb_reg,
                DistrictItemKind::CafeUmbrellaTable,
                a.x,
                a.z,
                a.yaw_facing,
                1.0,
                0.05,
                OBB_CLEAR_PAD_M,
                params,
            ) {
                cafe_grid.insert(c1.x, c1.z);
                *cafe_left -= 1;
                any_placed = true;
                for off_x in [3.8_f32, -3.8_f32] {
                    let (cx, cz) = local_to_world_xz(a.x, a.z, a.yaw_facing, off_x, 0.0);
                    if try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::CafeUmbrellaTable,
                        cx,
                        cz,
                        a.yaw_facing + 0.25,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                    {
                        cafe_grid.insert(cx, cz);
                        *cafe_left -= 1;
                        break;
                    }
                }
                if *planter_left > 0 {
                    let (px, pz) = local_to_world_xz(a.x, a.z, a.yaw_facing, 0.0, -2.5);
                    if try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::FlowerPlanter,
                        px,
                        pz,
                        a.yaw_facing,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                    {
                        planter_grid.insert(px, pz);
                        *planter_left -= 1;
                    }
                }
                if *bench_left > 0 {
                    let (bx, bz) = local_to_world_xz(a.x, a.z, a.yaw_facing, -2.6, -2.4);
                    if try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::ParkBench,
                        bx,
                        bz,
                        a.yaw_facing,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                    {
                        bench_grid.insert(bx, bz);
                        *bench_left -= 1;
                    }
                }
            }
        } else if mode == 1 && *stall_left >= 2 {
            // Paired market stalls + bench/planter pocket.
            if let Some(s1) = try_place_item(
                map,
                out,
                obb_reg,
                DistrictItemKind::MarketStall,
                a.x,
                a.z,
                a.yaw_facing,
                1.0,
                0.06,
                OBB_CLEAR_PAD_M,
                params,
            ) {
                stall_grid.insert(s1.x, s1.z);
                *stall_left -= 1;
                any_placed = true;
                for off_x in [5.0_f32, -5.0_f32] {
                    let (sx, sz) = local_to_world_xz(a.x, a.z, a.yaw_facing, off_x, 0.0);
                    if try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::MarketStall,
                        sx,
                        sz,
                        a.yaw_facing,
                        1.0,
                        0.06,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                    {
                        stall_grid.insert(sx, sz);
                        *stall_left -= 1;
                        break;
                    }
                }
                if *planter_left > 0 {
                    let (px, pz) = local_to_world_xz(a.x, a.z, a.yaw_facing, 2.5, -2.5);
                    if try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::FlowerPlanter,
                        px,
                        pz,
                        a.yaw_facing,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                    {
                        planter_grid.insert(px, pz);
                        *planter_left -= 1;
                    }
                }
            }
        } else if *oak_left > 0 {
            // Shaded plaza tree pocket flanked by seating & floral planter.
            if let Some(t) = try_place_item(
                map,
                out,
                obb_reg,
                DistrictItemKind::TreeOakPark,
                a.x,
                a.z,
                rng.gen_range(0.0..TAU),
                rng.gen_range(0.88..1.10),
                TREE_GROUND_SINK_M,
                OBB_CLEAR_PAD_M,
                params,
            ) {
                oak_grid.insert(t.x, t.z);
                *oak_left -= 1;
                any_placed = true;
                if *bench_left > 0 {
                    let (bx, bz) = local_to_world_xz(a.x, a.z, a.yaw_facing, 3.6, 0.0);
                    if try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::ParkBench,
                        bx,
                        bz,
                        a.yaw_facing + FRAC_PI_2,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                    {
                        bench_grid.insert(bx, bz);
                        *bench_left -= 1;
                    }
                }
                if *planter_left > 0 {
                    let (px, pz) = local_to_world_xz(a.x, a.z, a.yaw_facing, -3.6, 0.0);
                    if try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::FlowerPlanter,
                        px,
                        pz,
                        a.yaw_facing,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                    {
                        planter_grid.insert(px, pz);
                        *planter_left -= 1;
                    }
                }
            }
        }
        if any_placed {
            cluster_grid.insert(a.x, a.z);
        }
    }
}

/// Populate vibrant commuter forecourts just outside rail stations in the given district.
#[allow(clippy::too_many_arguments)]
fn place_station_forecourt_clusters(
    map: &IslandMap,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    allowed: District,
    news_grid: &mut SpatialGrid,
    cafe_grid: &mut SpatialGrid,
    bench_grid: &mut SpatialGrid,
    planter_grid: &mut SpatialGrid,
    news_left: &mut usize,
    cafe_left: &mut usize,
    bench_left: &mut usize,
    planter_left: &mut usize,
    params: FootprintParams,
) {
    for st in &map.stations {
        if map.district_at(st.plat_x, st.plat_z) != allowed {
            continue;
        }
        for side in [-1.0_f32, 1.0_f32] {
            for lz in [-10.0_f32, 0.0_f32, 10.0_f32] {
                let (px, pz) = local_to_world_xz(st.plat_x, st.plat_z, st.plat_yaw_rad, side * 9.5, lz);
                let yaw = st.plat_yaw_rad + if side > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
                let (road_clr, _) = map.road_corridor.query_outer_clearance(px, pz, FURNITURE_ROAD_MAX_M + 1.0);
                let near_bldg = out.iter().any(|it| {
                    it.kind.is_building() && (px - it.x).hypot(pz - it.z) <= NEWSSTAND_BLDG_MAX_M
                });
                if *news_left > 0
                    && (road_clr <= FURNITURE_ROAD_MAX_M || near_bldg)
                    && !news_grid.has_within(px, pz, 14.0)
                    && try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::NewsstandKiosk,
                        px,
                        pz,
                        yaw,
                        1.0,
                        0.06,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                {
                    news_grid.insert(px, pz);
                    *news_left -= 1;
                    continue;
                }
                if *cafe_left > 0
                    && !cafe_grid.has_within(px, pz, 10.0)
                    && try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::CafeUmbrellaTable,
                        px,
                        pz,
                        yaw,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                {
                    cafe_grid.insert(px, pz);
                    *cafe_left -= 1;
                    continue;
                }
                if *bench_left > 0
                    && !bench_grid.has_within(px, pz, 9.0)
                    && try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::ParkBench,
                        px,
                        pz,
                        yaw,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                {
                    bench_grid.insert(px, pz);
                    *bench_left -= 1;
                } else if *planter_left > 0
                    && !planter_grid.has_within(px, pz, 8.0)
                    && try_place_item(
                        map,
                        out,
                        obb_reg,
                        DistrictItemKind::FlowerPlanter,
                        px,
                        pz,
                        yaw,
                        1.0,
                        0.05,
                        OBB_CLEAR_PAD_M,
                        params,
                    )
                    .is_some()
                {
                    planter_grid.insert(px, pz);
                    *planter_left -= 1;
                }
            }
        }
    }
}

fn build_frontier_forest(
    map: &IslandMap,
    rng: &mut StdRng,
    obb_reg: &mut WorldObbRegistry,
) -> Vec<DistrictItemPlacement> {
    let mut items = Vec::with_capacity(
        FRONTIER_PINE_TARGET
            + FRONTIER_BOULDER_TARGET
            + FRONTIER_LOG_PILE_TARGET
            + FRONTIER_SIGNPOST_TARGET
            + FRONTIER_TENT_TARGET
            + FRONTIER_CAMPFIRE_TARGET
            + FRONTIER_PICNIC_TARGET,
    );
    let mut pines_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut boulders_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut logs_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut sign_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut camp_hub_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);

    let pine_params = FootprintParams {
        allowed_district: District::Frontier,
        max_slope_delta_m: 12.0,
        min_normal_y: 0.62,
        landmark_extra_m: 14.0,
        highway_clear_m: 13.0,
        secondary_clear_m: 9.0,
        culdesac_clear_m: 0.0,
        road_outer_pad_m: 2.0,
        rail_clear_m: 12.0,
        river_clear_m: 8.5,
        bridge_clear_m: 16.0,
        avoid_museum_wedge: false,
        avoid_los_corridors: true,
        avoid_skyline_spires: false,
        skip_ramp_toe: false,
    };
    let prop_params = FootprintParams {
        max_slope_delta_m: 4.0,
        min_normal_y: 0.72,
        landmark_extra_m: 8.0,
        highway_clear_m: HIGHWAY_CLEAR_MARGIN_M + 0.5,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M + 0.5,
        road_outer_pad_m: 0.4,
        river_clear_m: RIVER_CLEAR_MARGIN_M + 1.0,
        bridge_clear_m: BRIDGE_CLEAR_MARGIN_M + 2.0,
        ..pine_params
    };
    let camp_params = FootprintParams {
        max_slope_delta_m: 2.4,
        min_normal_y: 0.80,
        ..prop_params
    };

    // Reserve trailhead camp clearings FIRST along Frontier hiking trails and highway valleys
    // so dense hillside pines never crowd out structured trailhead campsites.
    let sec_refs: Vec<&[[f32; 2]]> = map.secondary_roads.iter().map(Vec::as_slice).collect();
    let mut trail_anchors = collect_polyline_curbs(
        map,
        &sec_refs,
        16.0,
        &[8.0, 9.2],
        District::Frontier,
    );
    trail_anchors.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        22.0,
        &[12.0, 13.2],
        District::Frontier,
    ));
    let mut trailhead_order: Vec<usize> = (0..trail_anchors.len()).collect();
    trailhead_order.shuffle(rng);

    let mut campfires = Vec::with_capacity(FRONTIER_CAMPFIRE_TARGET);
    let mut signs_placed = 0usize;
    for idx in trailhead_order {
        if campfires.len() >= (FRONTIER_CAMPFIRE_TARGET * 3) / 5 {
            break;
        }
        let a = trail_anchors[idx];
        // Step outward away from road (`yaw_facing` points toward road, so `-lz` points inland).
        let (cx, cz) = local_to_world_xz(a.x, a.z, a.yaw_facing, 0.0, -rng.gen_range(12.0..20.0));
        if camp_hub_grid.has_within(cx, cz, 40.0) {
            continue;
        }
        let Some(fire) = try_place_item(
            map,
            &mut items,
            obb_reg,
            DistrictItemKind::CampfireRing,
            cx,
            cz,
            rng.gen_range(0.0..TAU),
            1.0,
            0.06,
            2.0,
            camp_params,
        ) else {
            continue;
        };
        camp_hub_grid.insert(cx, cz);
        campfires.push(fire);
        if signs_placed < FRONTIER_SIGNPOST_TARGET
            && !sign_grid.has_within(a.x, a.z, 18.0)
            && try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::TrailSignpost,
                a.x,
                a.z,
                a.yaw_facing,
                1.0,
                0.08,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
        {
            sign_grid.insert(a.x, a.z);
            signs_placed += 1;
        }
    }
    for _ in 0..5500 {
        if campfires.len() >= FRONTIER_CAMPFIRE_TARGET {
            break;
        }
        let x = rng.gen_range(FRONTIER_RECT_M[0] + 40.0..FRONTIER_RECT_M[1] - 20.0);
        let z = rng.gen_range(FRONTIER_RECT_M[2] + 40.0..FRONTIER_RECT_M[3] - 40.0);
        if camp_hub_grid.has_within(x, z, 36.0) {
            continue;
        }
        if let Some(fire) = try_place_item(
            map,
            &mut items,
            obb_reg,
            DistrictItemKind::CampfireRing,
            x,
            z,
            rng.gen_range(0.0..TAU),
            1.0,
            0.06,
            2.0,
            camp_params,
        ) {
            camp_hub_grid.insert(x, z);
            campfires.push(fire);
        }
    }

    // Populate every campsite clearing: 2 tents facing the fire + picnic table + stacked log pile.
    let mut tents_placed = 0usize;
    let mut picnics_placed = 0usize;
    let mut logs_placed = 0usize;
    for fire in &campfires {
        let base_ang = rng.gen_range(0.0..TAU);
        let mut local_tents = 0usize;
        for step in 0..10 {
            if tents_placed >= FRONTIER_TENT_TARGET || local_tents >= 2 {
                break;
            }
            let ang = base_ang + step as f32 * (TAU / 10.0) + rng.gen_range(-0.14..0.14);
            let rad = rng.gen_range(4.6..6.8);
            let tx = fire.x + ang.cos() * rad;
            let tz = fire.z + ang.sin() * rad;
            let yaw = (fire.x - tx).atan2(fire.z - tz);
            let kind = if tents_placed % 2 == 0 {
                DistrictItemKind::CampTentBlue
            } else {
                DistrictItemKind::CampTentYellow
            };
            if try_place_item(map, &mut items, obb_reg, kind, tx, tz, yaw, 1.0, 0.08, OBB_CLEAR_PAD_M, camp_params).is_some() {
                tents_placed += 1;
                local_tents += 1;
            }
        }
        for step in 0..8 {
            if picnics_placed >= FRONTIER_PICNIC_TARGET {
                break;
            }
            let ang = base_ang + PI + step as f32 * (TAU / 8.0);
            let rad = rng.gen_range(5.4..7.2);
            let px = fire.x + ang.cos() * rad;
            let pz = fire.z + ang.sin() * rad;
            let yaw = (fire.x - px).atan2(fire.z - pz);
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::PicnicTable,
                px,
                pz,
                yaw,
                1.0,
                0.06,
                OBB_CLEAR_PAD_M,
                camp_params,
            )
            .is_some()
            {
                picnics_placed += 1;
                break;
            }
        }
        for step in 0..8 {
            if logs_placed >= FRONTIER_LOG_PILE_TARGET {
                break;
            }
            let ang = base_ang + FRAC_PI_2 + step as f32 * (TAU / 8.0);
            let rad = rng.gen_range(5.2..7.8);
            let lx = fire.x + ang.cos() * rad;
            let lz = fire.z + ang.sin() * rad;
            let yaw = ang + FRAC_PI_2;
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::LogPile,
                lx,
                lz,
                yaw,
                1.0,
                0.12,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
            {
                logs_grid.insert(lx, lz);
                logs_placed += 1;
                break;
            }
        }
    }

    // Finish TrailSignposts along Frontier trails and PicnicTables at pull-offs.
    if signs_placed < FRONTIER_SIGNPOST_TARGET {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut sign_grid,
            &trail_anchors,
            FRONTIER_SIGNPOST_TARGET - signs_placed,
            20.0,
            0.08,
            DistrictItemKind::TrailSignpost,
            false,
            prop_params,
        );
    }
    if picnics_placed < FRONTIER_PICNIC_TARGET {
        let mut picnic_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut picnic_grid,
            &trail_anchors,
            FRONTIER_PICNIC_TARGET - picnics_placed,
            24.0,
            0.06,
            DistrictItemKind::PicnicTable,
            false,
            camp_params,
        );
    }

    // Dense multi-pass alpine & valley pine forest covering the full Frontier rect.
    let mut pines_placed = 0usize;
    for (min_spacing_m, attempts, scale_range) in [
        (25.0_f32, 5500usize, (0.90, 1.32)),
        (19.5_f32, 5500usize, (0.86, 1.26)),
        (16.0_f32, 5500usize, (0.82, 1.20)),
    ] {
        if pines_placed >= FRONTIER_PINE_TARGET {
            break;
        }
        let before = items.len();
        scatter_in_rect(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut pines_grid,
            ScatterSpec {
                rect: FRONTIER_RECT_M,
                target: FRONTIER_PINE_TARGET - pines_placed,
                attempts,
                min_spacing_m,
                sink_m: TREE_GROUND_SINK_M,
                scale_range,
                params: pine_params,
            },
            |_| DistrictItemKind::TreePineForest,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
        pines_placed += items.len() - before;
    }

    // Granite boulders placed in rugged hillside/ridge outcrop clusters plus lone erratics.
    let boulder_params = FootprintParams {
        max_slope_delta_m: 6.0,
        min_normal_y: 0.58,
        landmark_extra_m: 12.0,
        ..pine_params
    };
    let mut boulders_placed = 0usize;
    for _ in 0..4500 {
        if boulders_placed >= FRONTIER_BOULDER_TARGET {
            break;
        }
        let x = rng.gen_range(FRONTIER_RECT_M[0]..FRONTIER_RECT_M[1]);
        let z = rng.gen_range(FRONTIER_RECT_M[2]..FRONTIER_RECT_M[3]);
        if boulders_grid.has_within(x, z, 28.0) {
            continue;
        }
        let Some(first) = try_place_item(
            map,
            &mut items,
            obb_reg,
            DistrictItemKind::BoulderGranite,
            x,
            z,
            rng.gen_range(0.0..TAU),
            rng.gen_range(0.92..1.40),
            BOULDER_GROUND_SINK_M,
            OBB_CLEAR_PAD_M,
            boulder_params,
        ) else {
            continue;
        };
        boulders_grid.insert(first.x, first.z);
        boulders_placed += 1;
        if boulders_placed < FRONTIER_BOULDER_TARGET && rng.gen_bool(0.55) {
            let ang = rng.gen_range(0.0..TAU);
            let rad = rng.gen_range(4.4..7.2);
            let bx = first.x + ang.cos() * rad;
            let bz = first.z + ang.sin() * rad;
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::BoulderGranite,
                bx,
                bz,
                rng.gen_range(0.0..TAU),
                rng.gen_range(0.84..1.18),
                BOULDER_GROUND_SINK_M,
                OBB_CLEAR_PAD_M,
                boulder_params,
            )
            .is_some()
            {
                boulders_grid.insert(bx, bz);
                boulders_placed += 1;
            }
        }
    }

    if logs_placed < FRONTIER_LOG_PILE_TARGET {
        scatter_avoiding(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut logs_grid,
            &boulders_grid,
            6.0,
            ScatterSpec {
                rect: FRONTIER_RECT_M,
                target: FRONTIER_LOG_PILE_TARGET - logs_placed,
                attempts: 4500,
                min_spacing_m: 22.0,
                sink_m: 0.12,
                scale_range: (1.0, 1.0),
                params: prop_params,
            },
            DistrictItemKind::LogPile,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }
    items
}

/// Populate a structured Rural farmstead complex anchored to a `FarmSiloShed`:
/// paired `HayWagon`s, flanking `FarmHedgerow`s, short `TreeApple` orchard row, and yard `PicnicTable`.
#[allow(clippy::too_many_arguments)]
fn place_rural_farmstead_complex(
    map: &IslandMap,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    all_grid: &mut SpatialGrid,
    wagon_grid: &mut SpatialGrid,
    props_grid: &mut SpatialGrid,
    silo: DistrictItemPlacement,
    hedges_left: &mut usize,
    wagons_left: &mut usize,
    apples_left: &mut usize,
    picnics_left: &mut usize,
    hedge_params: FootprintParams,
    oak_params: FootprintParams,
    prop_params: FootprintParams,
) {
    // 1. Paired HayWagons parked along the shed's barnyard apron.
    for &(lx, lz, extra_yaw) in &[(-9.0_f32, 1.5_f32, 0.0), (9.4, -1.5, 0.0), (0.0, 9.2, FRAC_PI_2)] {
        if *wagons_left == 0 {
            break;
        }
        let (wx, wz) = local_to_world_xz(silo.x, silo.z, silo.yaw_rad, lx, lz);
        if wagon_grid.has_within(wx, wz, 5.5) {
            continue;
        }
        if try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::HayWagon,
            wx,
            wz,
            silo.yaw_rad + extra_yaw,
            1.0,
            0.12,
            OBB_CLEAR_PAD_M,
            prop_params,
        )
        .is_some()
        {
            wagon_grid.insert(wx, wz);
            all_grid.insert(wx, wz);
            *wagons_left -= 1;
        }
    }
    // 2. Flanking FarmHedgerows bordering the paddock sides & rear.
    let mut local_hedges = 0usize;
    for &(lx, lz, extra_yaw) in &[
        (-13.8_f32, -1.0_f32, 0.0),
        (14.2, -1.0, 0.0),
        (0.0, -10.8, FRAC_PI_2),
    ] {
        if *hedges_left == 0 || local_hedges >= 2 {
            break;
        }
        let (hx, hz) = local_to_world_xz(silo.x, silo.z, silo.yaw_rad, lx, lz);
        if try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::FarmHedgerow,
            hx,
            hz,
            silo.yaw_rad + extra_yaw,
            1.0,
            HEDGEROW_GROUND_SINK_M,
            OBB_CLEAR_PAD_M,
            hedge_params,
        )
        .is_some()
        {
            all_grid.insert(hx, hz);
            *hedges_left -= 1;
            local_hedges += 1;
        }
    }
    // 3. Short orderly orchard row of TreeApple trees tucked behind/beside the farmstead.
    for i in 0..3 {
        if *apples_left == 0 {
            break;
        }
        let (ax, az) = local_to_world_xz(silo.x, silo.z, silo.yaw_rad, -7.0 + i as f32 * 7.0, -16.5);
        if try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::TreeApple,
            ax,
            az,
            silo.yaw_rad + i as f32 * 1.1,
            0.96 + (i as f32) * 0.05,
            TREE_GROUND_SINK_M,
            OBB_CLEAR_PAD_M,
            oak_params,
        )
        .is_some()
        {
            all_grid.insert(ax, az);
            *apples_left -= 1;
        }
    }
    // 4. Shaded farmstead yard PicnicTable offset clear of the front entry ramp.
    if *picnics_left > 0 {
        for &(lx, lz) in &[(-6.2_f32, 7.6_f32), (6.2, 7.6)] {
            let (px, pz) = local_to_world_xz(silo.x, silo.z, silo.yaw_rad, lx, lz);
            if try_place_item(
                map,
                out,
                obb_reg,
                DistrictItemKind::PicnicTable,
                px,
                pz,
                silo.yaw_rad,
                1.0,
                0.06,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
            {
                props_grid.insert(px, pz);
                *picnics_left -= 1;
                break;
            }
        }
    }
}

fn build_rural_farmland(
    map: &IslandMap,
    rng: &mut StdRng,
    obb_reg: &mut WorldObbRegistry,
    pad_prepass: bool,
) -> Vec<DistrictItemPlacement> {
    let mut items = Vec::with_capacity(
        RURAL_HEDGEROW_TARGET
            + RURAL_OAK_TARGET
            + RURAL_APPLE_TREE_TARGET
            + RURAL_SILO_TARGET
            + RURAL_HAY_WAGON_TARGET
            + RURAL_MARKET_STALL_TARGET
            + RURAL_MAILBOX_TARGET
            + RURAL_PICNIC_TARGET
            + RURAL_FOOD_TRUCK_TARGET,
    );
    let mut all_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut props_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut wagon_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);

    let silo_params = FootprintParams {
        allowed_district: District::Rural,
        max_slope_delta_m: if pad_prepass { 2.8 } else { 2.20 },
        min_normal_y: 0.85,
        landmark_extra_m: 18.0,
        highway_clear_m: 15.0,
        secondary_clear_m: 12.0,
        culdesac_clear_m: 0.0,
        road_outer_pad_m: 1.5,
        rail_clear_m: 14.0,
        river_clear_m: 10.0,
        bridge_clear_m: 18.0,
        avoid_museum_wedge: false,
        avoid_los_corridors: true,
        avoid_skyline_spires: false,
        skip_ramp_toe: pad_prepass,
    };
    let hedge_params = FootprintParams {
        max_slope_delta_m: 4.5,
        min_normal_y: 0.78,
        landmark_extra_m: 12.0,
        highway_clear_m: 12.0,
        secondary_clear_m: 8.5,
        river_clear_m: 7.5,
        avoid_los_corridors: false,
        ..silo_params
    };
    let oak_params = FootprintParams {
        max_slope_delta_m: 6.5,
        min_normal_y: 0.72,
        landmark_extra_m: 13.0,
        avoid_los_corridors: true,
        ..hedge_params
    };
    let prop_params = FootprintParams {
        max_slope_delta_m: STREET_FURNITURE_MAX_SLOPE_M,
        min_normal_y: 0.80,
        landmark_extra_m: 7.0,
        highway_clear_m: HIGHWAY_CLEAR_MARGIN_M,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M,
        road_outer_pad_m: 0.4,
        river_clear_m: RIVER_CLEAR_MARGIN_M + 1.0,
        bridge_clear_m: BRIDGE_CLEAR_MARGIN_M + 2.0,
        avoid_los_corridors: false,
        ..oak_params
    };

    let silo_start = items.len();
    let rural_sec_refs: Vec<&[[f32; 2]]> = map
        .secondary_roads
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            let meta = &map.secondary_road_meta[*i];
            meta.kind == RoadCorridorKind::SecondaryPaved && meta.slug != "rurban_parkway"
        })
        .map(|(_, r)| r.as_slice())
        .collect();
    let mut farm_lot_anchors = collect_polyline_curbs(
        map,
        &rural_sec_refs,
        46.0,
        &[19.0, 23.0],
        District::Rural,
    );
    farm_lot_anchors.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        52.0,
        &[22.0, 26.0],
        District::Rural,
    ));
    let mut silo_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let roadside_silos = place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut silo_grid,
        &farm_lot_anchors,
        RURAL_SILO_TARGET / 2,
        58.0,
        0.0,
        DistrictItemKind::FarmSiloShed,
        false,
        silo_params,
    );
    for it in &items[silo_start..] {
        all_grid.insert(it.x, it.z);
    }
    scatter_in_rect(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut all_grid,
        ScatterSpec {
            rect: RURAL_RECT_M,
            target: RURAL_SILO_TARGET.saturating_sub(roadside_silos),
            attempts: 5000,
            min_spacing_m: 62.0,
            sink_m: 0.0,
            scale_range: (1.0, 1.0),
            params: silo_params,
        },
        |_| DistrictItemKind::FarmSiloShed,
        |r, _, _, _| r.gen_range(0..4) as f32 * FRAC_PI_2 + RURAL_LOT_BASE_YAW_RAD,
    );
    let silos: Vec<DistrictItemPlacement> = items[silo_start..].to_vec();
    if pad_prepass {
        return items;
    }

    let mut hedges_left = RURAL_HEDGEROW_TARGET;
    let mut wagons_left = RURAL_HAY_WAGON_TARGET;
    let mut apples_left = RURAL_APPLE_TREE_TARGET;
    let mut picnics_left = RURAL_PICNIC_TARGET;
    for silo in &silos {
        place_rural_farmstead_complex(
            map,
            &mut items,
            obb_reg,
            &mut all_grid,
            &mut wagon_grid,
            &mut props_grid,
            *silo,
            &mut hedges_left,
            &mut wagons_left,
            &mut apples_left,
            &mut picnics_left,
            hedge_params,
            oak_params,
            prop_params,
        );
    }

    // Extra orderly 4-tree apple orchard rows in open N/S Rural valleys.
    let mut orchard_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    for _ in 0..3200 {
        if apples_left < 3 {
            break;
        }
        let x = rng.gen_range(RURAL_RECT_M[0]..RURAL_RECT_M[1]);
        let z = rng.gen_range(RURAL_RECT_M[2]..RURAL_RECT_M[3]);
        if orchard_grid.has_within(x, z, 36.0) {
            continue;
        }
        let yaw = RURAL_LOT_BASE_YAW_RAD + if rng.gen_bool(0.5) { 0.0 } else { FRAC_PI_2 };
        let mut row_count = 0usize;
        for step in 0..4 {
            if apples_left == 0 {
                break;
            }
            let (ax, az) = local_to_world_xz(x, z, yaw, step as f32 * 6.8, 0.0);
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::TreeApple,
                ax,
                az,
                rng.gen_range(0.0..TAU),
                rng.gen_range(0.90..1.14),
                TREE_GROUND_SINK_M,
                OBB_CLEAR_PAD_M,
                oak_params,
            )
            .is_some()
            {
                all_grid.insert(ax, az);
                apples_left -= 1;
                row_count += 1;
            }
        }
        if row_count > 0 {
            orchard_grid.insert(x, z);
        }
    }

    scatter_in_rect(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut all_grid,
        ScatterSpec {
            rect: RURAL_RECT_M,
            target: hedges_left,
            attempts: 5500,
            min_spacing_m: 28.0,
            sink_m: HEDGEROW_GROUND_SINK_M,
            scale_range: (1.0, 1.0),
            params: hedge_params,
        },
        |_| DistrictItemKind::FarmHedgerow,
        |_, idx, _, _| {
            if idx % 2 == 0 {
                RURAL_LOT_BASE_YAW_RAD
            } else {
                FRAC_PI_2 + RURAL_LOT_BASE_YAW_RAD
            }
        },
    );
    scatter_in_rect(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut all_grid,
        ScatterSpec {
            rect: RURAL_RECT_M,
            target: RURAL_OAK_TARGET,
            attempts: 5500,
            min_spacing_m: 20.0,
            sink_m: TREE_GROUND_SINK_M,
            scale_range: (0.88, 1.24),
            params: oak_params,
        },
        |_| DistrictItemKind::TreeOakPark,
        |r, _, _, _| r.gen_range(0.0..TAU),
    );
    if apples_left > 0 {
        scatter_in_rect(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut all_grid,
            ScatterSpec {
                rect: RURAL_RECT_M,
                target: apples_left,
                attempts: 4000,
                min_spacing_m: 16.0,
                sink_m: TREE_GROUND_SINK_M,
                scale_range: (0.88, 1.18),
                params: oak_params,
            },
            |_| DistrictItemKind::TreeApple,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }

    if wagons_left > 0 {
        scatter_avoiding(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut wagon_grid,
            &all_grid,
            7.0,
            ScatterSpec {
                rect: RURAL_RECT_M,
                target: wagons_left,
                attempts: 4500,
                min_spacing_m: 22.0,
                sink_m: 0.12,
                scale_range: (1.0, 1.0),
                params: prop_params,
            },
            DistrictItemKind::HayWagon,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }

    // Rural roadside mailboxes, paired farm-stand market stalls, food trucks, and picnic tables.
    let mut road_curbs = collect_polyline_curbs(
        map,
        &rural_sec_refs,
        12.0,
        &[8.0, 9.4],
        District::Rural,
    );
    road_curbs.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        16.0,
        &[12.0, 13.6],
        District::Rural,
    ));
    let mut pulloff_curbs = collect_polyline_curbs(
        map,
        &rural_sec_refs,
        14.0,
        &[9.0, 10.6],
        District::Rural,
    );
    pulloff_curbs.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        18.0,
        &[12.8, 14.4],
        District::Rural,
    ));
    let truck_curbs = collect_food_truck_curbs(map, District::Rural, None, false);

    let mut mail_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut mail_grid,
        &road_curbs,
        RURAL_MAILBOX_TARGET,
        20.0,
        0.06,
        DistrictItemKind::MailboxPost,
        false,
        prop_params,
    );
    let mut stall_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_paired_market_stalls(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut stall_grid,
        &pulloff_curbs,
        RURAL_MARKET_STALL_TARGET,
        24.0,
        0.10,
        prop_params,
    );
    let mut truck_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut truck_grid,
        &truck_curbs,
        RURAL_FOOD_TRUCK_TARGET,
        38.0,
        0.08,
        DistrictItemKind::FoodTruck,
        true,
        prop_params,
    );
    if picnics_left > 0 {
        let silo_yard_anchors = collect_building_front_anchors(
            map,
            &silos,
            &[8.0, -8.0, 12.0],
            &[-6.0, 0.0, 6.0],
            District::Rural,
        );
        let mut picnic_anchors = pulloff_curbs;
        picnic_anchors.extend(silo_yard_anchors);
        let added = place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut props_grid,
            &picnic_anchors,
            picnics_left,
            18.0,
            0.06,
            DistrictItemKind::PicnicTable,
            false,
            prop_params,
        );
        picnics_left -= added;
    }
    if picnics_left > 0 {
        scatter_avoiding(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut props_grid,
            &all_grid,
            6.5,
            ScatterSpec {
                rect: RURAL_RECT_M,
                target: picnics_left,
                attempts: 3000,
                min_spacing_m: 18.0,
                sink_m: 0.06,
                scale_range: (1.0, 1.0),
                params: prop_params,
            },
            DistrictItemKind::PicnicTable,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }
    items
}

/// Furnish a Rurban estate homestead with paired shade/apple trees, symmetric front planters,
/// garden bench, and occasional side-lawn picnic table (keeping the front entry ramp unobstructed).
#[allow(clippy::too_many_arguments)]
fn furnish_rurban_estate(
    map: &IslandMap,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    all_grid: &mut SpatialGrid,
    bench_grid: &mut SpatialGrid,
    planter_grid: &mut SpatialGrid,
    picnic_grid: &mut SpatialGrid,
    house: DistrictItemPlacement,
    house_idx: usize,
    trees_left: &mut usize,
    apples_left: &mut usize,
    benches_left: &mut usize,
    planters_left: &mut usize,
    picnics_left: &mut usize,
    tree_params: FootprintParams,
    prop_params: FootprintParams,
) {
    // Symmetric front FlowerPlanter pair flanking the front door/ramp.
    for side in [-3.8_f32, 3.8_f32] {
        if *planters_left == 0 {
            break;
        }
        let (px, pz) = local_to_world_xz(house.x, house.z, house.yaw_rad, side, 6.2);
        if try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::FlowerPlanter,
            px,
            pz,
            house.yaw_rad,
            1.0,
            0.06,
            OBB_CLEAR_PAD_M,
            prop_params,
        )
        .is_some()
        {
            planter_grid.insert(px, pz);
            *planters_left -= 1;
        }
    }
    // Paired shade/orchard trees framing the homestead flanks.
    let pair_kind = if house_idx % 3 == 0 && *apples_left >= 2 {
        DistrictItemKind::TreeApple
    } else {
        DistrictItemKind::TreeOakPark
    };
    for side in [-9.2_f32, 9.2_f32] {
        let count_ref = if pair_kind == DistrictItemKind::TreeApple {
            &mut *apples_left
        } else {
            &mut *trees_left
        };
        if *count_ref == 0 {
            continue;
        }
        let (tx, tz) = local_to_world_xz(house.x, house.z, house.yaw_rad, side, -1.5);
        if try_place_item(
            map,
            out,
            obb_reg,
            pair_kind,
            tx,
            tz,
            house.yaw_rad + side * 0.4,
            1.0,
            TREE_GROUND_SINK_M,
            OBB_CLEAR_PAD_M,
            tree_params,
        )
        .is_some()
        {
            all_grid.insert(tx, tz);
            *count_ref -= 1;
        }
    }
    // Garden bench facing out from the side yard.
    if *benches_left > 0 {
        for &(lx, lz) in &[(6.8_f32, 6.4_f32), (-6.8, 6.4), (0.0, -7.8)] {
            let (bx, bz) = local_to_world_xz(house.x, house.z, house.yaw_rad, lx, lz);
            if try_place_item(
                map,
                out,
                obb_reg,
                DistrictItemKind::ParkBench,
                bx,
                bz,
                house.yaw_rad,
                1.0,
                0.06,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
            {
                bench_grid.insert(bx, bz);
                *benches_left -= 1;
                break;
            }
        }
    }
    if house_idx % 2 == 0 && *picnics_left > 0 {
        let (px, pz) = local_to_world_xz(house.x, house.z, house.yaw_rad, -5.8, -8.8);
        if try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::PicnicTable,
            px,
            pz,
            house.yaw_rad,
            1.0,
            0.06,
            OBB_CLEAR_PAD_M,
            prop_params,
        )
        .is_some()
        {
            picnic_grid.insert(px, pz);
            *picnics_left -= 1;
        }
    }
}

fn build_rurban_estates(
    map: &IslandMap,
    rng: &mut StdRng,
    obb_reg: &mut WorldObbRegistry,
    pad_prepass: bool,
) -> Vec<DistrictItemPlacement> {
    let mut items = Vec::with_capacity(
        RURBAN_HOUSE_TARGET
            + RURBAN_TREE_TARGET
            + RURBAN_APPLE_TREE_TARGET
            + RURBAN_BENCH_TARGET
            + RURBAN_PLANTER_TARGET
            + RURBAN_SIGNPOST_TARGET
            + RURBAN_MARKET_STALL_TARGET
            + RURBAN_PICNIC_TARGET
            + RURBAN_LAMP_TARGET,
    );
    let mut all_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);

    let house_params = FootprintParams {
        allowed_district: District::Rurban,
        max_slope_delta_m: if pad_prepass { 3.0 } else { 2.20 },
        min_normal_y: 0.84,
        landmark_extra_m: 14.0,
        highway_clear_m: 13.0,
        secondary_clear_m: 9.0,
        culdesac_clear_m: 6.5,
        road_outer_pad_m: 0.8,
        rail_clear_m: 13.0,
        river_clear_m: 8.0,
        bridge_clear_m: 14.0,
        avoid_museum_wedge: false,
        avoid_los_corridors: false,
        avoid_skyline_spires: false,
        skip_ramp_toe: pad_prepass,
    };
    let tree_params = FootprintParams {
        max_slope_delta_m: 7.5,
        min_normal_y: 0.70,
        landmark_extra_m: 10.0,
        ..house_params
    };
    let prop_params = FootprintParams {
        max_slope_delta_m: STREET_FURNITURE_MAX_SLOPE_M,
        min_normal_y: 0.80,
        landmark_extra_m: 5.0,
        highway_clear_m: HIGHWAY_CLEAR_MARGIN_M,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M,
        road_outer_pad_m: 0.4,
        river_clear_m: RIVER_CLEAR_MARGIN_M + 0.5,
        bridge_clear_m: BRIDGE_CLEAR_MARGIN_M + 1.0,
        ..tree_params
    };

    let house_start = items.len();
    let parkway_refs: Vec<&[[f32; 2]]> = map
        .secondary_roads
        .iter()
        .enumerate()
        .filter(|(i, _)| map.secondary_road_meta[*i].slug == "rurban_parkway")
        .map(|(_, r)| r.as_slice())
        .collect();
    let rurban_sec_refs: Vec<&[[f32; 2]]> = map
        .secondary_roads
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            matches!(
                map.secondary_road_meta[*i].kind,
                RoadCorridorKind::SecondaryPaved | RoadCorridorKind::SecondarySuburban
            )
        })
        .map(|(_, r)| r.as_slice())
        .collect();
    let mut lot_anchors = collect_polyline_curbs(
        map,
        &parkway_refs,
        22.0,
        &[16.5, 20.5],
        District::Rurban,
    );
    lot_anchors.extend(collect_polyline_curbs(
        map,
        &rurban_sec_refs,
        28.0,
        &[17.0, 21.0],
        District::Rurban,
    ));
    let mut house_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut lane_placed = 0usize;
    for lot in &lot_anchors {
        if lane_placed >= RURBAN_HOUSE_TARGET {
            break;
        }
        if house_grid.has_within(lot.x, lot.z, 21.0) {
            continue;
        }
        let kind = house_variant(lane_placed);
        if try_place_item(
            map,
            &mut items,
            obb_reg,
            kind,
            lot.x,
            lot.z,
            lot.yaw_facing,
            1.0,
            0.0,
            OBB_CLEAR_PAD_M,
            house_params,
        )
        .is_some()
        {
            house_grid.insert(lot.x, lot.z);
            all_grid.insert(lot.x, lot.z);
            lane_placed += 1;
        }
    }
    if lane_placed < RURBAN_HOUSE_TARGET {
        scatter_in_rect(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut all_grid,
            ScatterSpec {
                rect: RURBAN_RECT_M,
                target: RURBAN_HOUSE_TARGET - lane_placed,
                attempts: 5000,
                min_spacing_m: 32.0,
                sink_m: 0.0,
                scale_range: (1.0, 1.0),
                params: house_params,
            },
            |i| house_variant(lane_placed + i),
            |r, _, x, z| nearest_road_facing_yaw(map, x, z, r.gen_range(0.0..TAU)),
        );
    }
    let houses: Vec<DistrictItemPlacement> = items[house_start..].to_vec();
    if pad_prepass {
        return items;
    }

    let mut trees_left = RURBAN_TREE_TARGET;
    let mut apples_left = RURBAN_APPLE_TREE_TARGET;
    let mut benches_left = RURBAN_BENCH_TARGET;
    let mut planters_left = RURBAN_PLANTER_TARGET;
    let mut picnics_left = RURBAN_PICNIC_TARGET;
    let mut bench_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut planter_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut picnic_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);

    for (hi, house) in houses.iter().enumerate() {
        furnish_rurban_estate(
            map,
            &mut items,
            obb_reg,
            &mut all_grid,
            &mut bench_grid,
            &mut planter_grid,
            &mut picnic_grid,
            *house,
            hi,
            &mut trees_left,
            &mut apples_left,
            &mut benches_left,
            &mut planters_left,
            &mut picnics_left,
            tree_params,
            prop_params,
        );
    }

    // Cohesive Rurban picnic groves filling open meadow pockets across the belt.
    let mut grove_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    for _ in 0..3200 {
        if picnics_left == 0 {
            break;
        }
        let x = rng.gen_range(RURBAN_RECT_M[0]..RURBAN_RECT_M[1]);
        let z = rng.gen_range(RURBAN_RECT_M[2]..RURBAN_RECT_M[3]);
        if grove_grid.has_within(x, z, 48.0) || house_grid.has_within(x, z, 18.0) {
            continue;
        }
        let yaw = rng.gen_range(0.0..TAU);
        let Some(tbl) = try_place_item(
            map,
            &mut items,
            obb_reg,
            DistrictItemKind::PicnicTable,
            x,
            z,
            yaw,
            1.0,
            0.06,
            OBB_CLEAR_PAD_M,
            prop_params,
        ) else {
            continue;
        };
        grove_grid.insert(x, z);
        picnic_grid.insert(x, z);
        picnics_left -= 1;
        if picnics_left > 0 {
            let (tx, tz) = local_to_world_xz(tbl.x, tbl.z, yaw, 4.2, 0.0);
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::PicnicTable,
                tx,
                tz,
                yaw + 0.15,
                1.0,
                0.06,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
            {
                picnic_grid.insert(tx, tz);
                picnics_left -= 1;
            }
        }
        if benches_left > 0 {
            let (bx, bz) = local_to_world_xz(tbl.x, tbl.z, yaw, 2.0, -4.0);
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::ParkBench,
                bx,
                bz,
                yaw,
                1.0,
                0.06,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
            {
                bench_grid.insert(bx, bz);
                benches_left -= 1;
            }
        }
        for ang_off in [-0.7_f32, 2.3_f32] {
            if trees_left == 0 {
                break;
            }
            let ang = yaw + ang_off;
            let tx = tbl.x + ang.cos() * 6.8;
            let tz = tbl.z + ang.sin() * 6.8;
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::TreeOakPark,
                tx,
                tz,
                rng.gen_range(0.0..TAU),
                rng.gen_range(0.92..1.18),
                TREE_GROUND_SINK_M,
                OBB_CLEAR_PAD_M,
                tree_params,
            )
            .is_some()
            {
                all_grid.insert(tx, tz);
                trees_left -= 1;
            }
        }
    }

    if trees_left > 0 {
        scatter_in_rect(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut all_grid,
            ScatterSpec {
                rect: RURBAN_RECT_M,
                target: trees_left,
                attempts: 5000,
                min_spacing_m: 18.0,
                sink_m: TREE_GROUND_SINK_M,
                scale_range: (0.86, 1.22),
                params: tree_params,
            },
            |i| {
                if i % 3 == 0 {
                    DistrictItemKind::TreePineForest
                } else {
                    DistrictItemKind::TreeOakPark
                }
            },
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }
    if apples_left > 0 {
        scatter_in_rect(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut all_grid,
            ScatterSpec {
                rect: RURBAN_RECT_M,
                target: apples_left,
                attempts: 3500,
                min_spacing_m: 16.0,
                sink_m: TREE_GROUND_SINK_M,
                scale_range: (0.86, 1.16),
                params: tree_params,
            },
            |_| DistrictItemKind::TreeApple,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }

    let mut road_curbs = collect_polyline_curbs(
        map,
        &rurban_sec_refs,
        12.0,
        &[8.0, 9.2],
        District::Rurban,
    );
    road_curbs.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        14.0,
        &[12.0, 13.4],
        District::Rurban,
    ));
    let house_front = collect_building_front_anchors(
        map,
        &houses,
        &[7.5, 10.5, -8.5],
        &[-5.5, 0.0, 5.5],
        District::Rurban,
    );
    let mut estate_anchors = road_curbs.clone();
    estate_anchors.extend(house_front);

    let mut lamp_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut lamp_grid,
        &road_curbs,
        RURBAN_LAMP_TARGET,
        18.0,
        0.05,
        DistrictItemKind::StreetLamp,
        false,
        prop_params,
    );
    let mut sign_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut sign_grid,
        &road_curbs,
        RURBAN_SIGNPOST_TARGET,
        22.0,
        0.06,
        DistrictItemKind::TrailSignpost,
        false,
        prop_params,
    );
    let mut stall_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_paired_market_stalls(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut stall_grid,
        &road_curbs,
        RURBAN_MARKET_STALL_TARGET,
        22.0,
        0.08,
        prop_params,
    );
    if benches_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut bench_grid,
            &estate_anchors,
            benches_left,
            14.0,
            0.06,
            DistrictItemKind::ParkBench,
            false,
            prop_params,
        );
    }
    if planters_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut planter_grid,
            &estate_anchors,
            planters_left,
            14.0,
            0.06,
            DistrictItemKind::FlowerPlanter,
            false,
            prop_params,
        );
    }
    items
}

/// Place a cohesive Suburban greenbelt park nook: PicnicTable + flanking ParkBench + FlowerPlanter
/// + 1–2 shade TreeOakPark trees (all validated strictly against pond/road/cul-de-sac/OBB rules).
#[allow(clippy::too_many_arguments)]
fn place_suburban_park_nook(
    map: &IslandMap,
    rng: &mut StdRng,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
    tree_grid: &mut SpatialGrid,
    bench_grid: &mut SpatialGrid,
    planter_grid: &mut SpatialGrid,
    picnic_grid: &mut SpatialGrid,
    x: f32,
    z: f32,
    yaw: f32,
    oaks_left: &mut usize,
    benches_left: &mut usize,
    planters_left: &mut usize,
    picnics_left: &mut usize,
    oak_params: FootprintParams,
    prop_params: FootprintParams,
) -> bool {
    let mut placed_any = false;
    let anchor = if *picnics_left > 0 {
        if let Some(p) = try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::PicnicTable,
            x,
            z,
            yaw,
            1.0,
            0.06,
            OBB_CLEAR_PAD_M,
            prop_params,
        ) {
            picnic_grid.insert(x, z);
            *picnics_left -= 1;
            placed_any = true;
            Some((p.x, p.z))
        } else {
            None
        }
    } else {
        None
    };
    let (ax, az) = anchor.unwrap_or((x, z));
    if *benches_left > 0 {
        let (bx, bz) = local_to_world_xz(ax, az, yaw, 3.6, 0.0);
        if try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::ParkBench,
            bx,
            bz,
            yaw + FRAC_PI_2,
            1.0,
            0.05,
            OBB_CLEAR_PAD_M,
            prop_params,
        )
        .is_some()
        {
            bench_grid.insert(bx, bz);
            *benches_left -= 1;
            placed_any = true;
        }
    }
    if *planters_left > 0 {
        let (px, pz) = local_to_world_xz(ax, az, yaw, -3.2, 0.0);
        if try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::FlowerPlanter,
            px,
            pz,
            yaw,
            1.0,
            0.05,
            OBB_CLEAR_PAD_M,
            prop_params,
        )
        .is_some()
        {
            planter_grid.insert(px, pz);
            *planters_left -= 1;
            placed_any = true;
        }
    }
    for ang_off in [-0.65_f32, 2.35_f32] {
        if *oaks_left == 0 {
            break;
        }
        let ang = yaw + ang_off;
        let tx = ax + ang.cos() * 6.4;
        let tz = az + ang.sin() * 6.4;
        if tree_grid.has_within(tx, tz, 8.0) {
            continue;
        }
        if try_place_item(
            map,
            out,
            obb_reg,
            DistrictItemKind::TreeOakPark,
            tx,
            tz,
            rng.gen_range(0.0..TAU),
            rng.gen_range(0.86..1.14),
            TREE_GROUND_SINK_M,
            OBB_CLEAR_PAD_M,
            oak_params,
        )
        .is_some()
        {
            tree_grid.insert(tx, tz);
            *oaks_left -= 1;
            placed_any = true;
        }
    }
    placed_any
}

fn build_suburban_neighborhood(
    map: &IslandMap,
    rng: &mut StdRng,
    obb_reg: &mut WorldObbRegistry,
    pad_prepass: bool,
) -> Vec<DistrictItemPlacement> {
    let mut items = Vec::with_capacity(
        SUBURBAN_HOUSE_MAX
            + SUBURBAN_HILLSIDE_HOUSE_EXTRA
            + SUBURBAN_OAK_TARGET
            + SUBURBAN_POOL_TARGET
            + SUBURBAN_MAILBOX_TARGET
            + SUBURBAN_LAMP_TARGET
            + SUBURBAN_BENCH_TARGET
            + SUBURBAN_HYDRANT_TARGET
            + SUBURBAN_PLANTER_TARGET
            + SUBURBAN_PICNIC_TARGET
            + SUBURBAN_FOOD_TRUCK_TARGET,
    );
    let mut house_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut pool_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut tree_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut houses = Vec::with_capacity(SUBURBAN_HOUSE_MAX + SUBURBAN_HILLSIDE_HOUSE_EXTRA);

    let house_params = FootprintParams {
        allowed_district: District::Suburban,
        max_slope_delta_m: if pad_prepass { 2.8 } else { 2.20 },
        min_normal_y: 0.85,
        landmark_extra_m: 4.0,
        highway_clear_m: HIGHWAY_CLEAR_MARGIN_M,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M,
        culdesac_clear_m: CULDESAC_CLEAR_MARGIN_M,
        road_outer_pad_m: 0.4,
        rail_clear_m: RAIL_CLEAR_MARGIN_M,
        river_clear_m: RIVER_CLEAR_MARGIN_M,
        bridge_clear_m: BRIDGE_CLEAR_MARGIN_M,
        avoid_museum_wedge: false,
        avoid_los_corridors: false,
        avoid_skyline_spires: false,
        skip_ramp_toe: pad_prepass,
    };

    let mut valid_lots = Vec::new();
    for lot in &map.culdesac_lots {
        let kind = house_variant(valid_lots.len());
        // Nudge cul-de-sac houses back 0.55 m along -forward if needed so the deeper 2.95 m front
        // entry ramp clears `CULDESAC_CLEAR_MARGIN_M` without weakening any clearance invariant.
        let (sx, sz) = local_to_world_xz(lot.x, lot.z, lot.yaw_rad, 0.0, -0.55);
        let placed = eval_land_placement(map, kind, lot.x, lot.z, lot.yaw_rad, 1.0, house_params)
            .map(|(min_gy, max_gy)| (*lot, min_gy, max_gy))
            .or_else(|| {
                eval_land_placement(map, kind, sx, sz, lot.yaw_rad, 1.0, house_params).map(
                    |(min_gy, max_gy)| {
                        let mut shifted = *lot;
                        shifted.x = sx;
                        shifted.z = sz;
                        (shifted, min_gy, max_gy)
                    },
                )
            });
        if let Some(entry) = placed {
            valid_lots.push(entry);
        }
    }

    let chosen_count = valid_lots.len().min(SUBURBAN_HOUSE_MAX);
    for slot in 0..chosen_count {
        let src_idx = if valid_lots.len() > SUBURBAN_HOUSE_MAX {
            (slot * valid_lots.len()) / SUBURBAN_HOUSE_MAX
        } else {
            slot
        };
        let (lot, min_gy, max_gy) = valid_lots[src_idx];
        if house_grid.has_within(lot.x, lot.z, 11.2) {
            continue;
        }
        let kind = house_variant(slot);
        let obb = PlacedObb::from_item(kind, lot.x, lot.z, lot.yaw_rad, 1.0);
        if obb_reg.overlaps_any(&obb, OBB_CLEAR_PAD_M) {
            continue;
        }
        let p = DistrictItemPlacement {
            kind,
            x: lot.x,
            y: district_building_y(kind, min_gy, max_gy, 0.0),
            z: lot.z,
            yaw_rad: lot.yaw_rad,
            scale: 1.0,
        };
        insert_item_obbs(obb_reg, kind, lot.x, lot.z, lot.yaw_rad, 1.0);
        house_grid.insert(lot.x, lot.z);
        tree_grid.insert(lot.x, lot.z);
        houses.push(p);
        items.push(p);
    }

    // Additional hillside & greenbelt-edge infill homes oriented toward their nearest road.
    let mut extra_houses = 0usize;
    for _ in 0..9000 {
        if extra_houses >= SUBURBAN_HILLSIDE_HOUSE_EXTRA {
            break;
        }
        let x = rng.gen_range(SUBURBAN_RECT_M[0]..SUBURBAN_RECT_M[1]);
        let z = rng.gen_range(SUBURBAN_RECT_M[2]..SUBURBAN_RECT_M[3]);
        if house_grid.has_within(x, z, 19.5) {
            continue;
        }
        let kind = house_variant(houses.len() + extra_houses);
        let yaw = nearest_road_facing_yaw(
            map,
            x,
            z,
            rng.gen_range(0..8) as f32 * (FRAC_PI_2 * 0.5),
        );
        if let Some(p) = try_place_item(
            map,
            &mut items,
            obb_reg,
            kind,
            x,
            z,
            yaw,
            1.0,
            0.0,
            OBB_CLEAR_PAD_M,
            house_params,
        ) {
            house_grid.insert(x, z);
            tree_grid.insert(x, z);
            houses.push(p);
            extra_houses += 1;
        }
    }
    if pad_prepass {
        return items;
    }

    // Place backyard pools strictly behind or in the side-back yard of real houses (<= 14 m).
    let pool_params = FootprintParams {
        max_slope_delta_m: 0.90,
        min_normal_y: 0.90,
        landmark_extra_m: 5.0,
        ..house_params
    };
    let mut pools_placed = 0usize;
    let mut house_has_pool = vec![false; houses.len()];
    let mut house_order: Vec<usize> = (0..houses.len()).collect();
    house_order.shuffle(rng);
    let yard_offsets: [([f32; 2], f32, f32); 3] = [
        ([0.0, -10.6], 0.0, 22.0),
        ([9.8, -4.5], FRAC_PI_2, 19.0),
        ([-9.8, -4.5], FRAC_PI_2, 19.0),
    ];
    for &(local_off, yaw_extra, min_pool_gap) in &yard_offsets {
        for &idx in &house_order {
            if pools_placed >= SUBURBAN_POOL_TARGET {
                break;
            }
            if house_has_pool[idx] {
                continue;
            }
            let h = houses[idx];
            let (bx, bz) = local_to_world_xz(h.x, h.z, h.yaw_rad, local_off[0], local_off[1]);
            if pool_grid.has_within(bx, bz, min_pool_gap) {
                continue;
            }
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::BackyardPool,
                bx,
                bz,
                h.yaw_rad + yaw_extra,
                1.0,
                POOL_SLOPE_SINK_M,
                OBB_CLEAR_PAD_M,
                pool_params,
            )
            .is_some()
            {
                pool_grid.insert(bx, bz);
                tree_grid.insert(bx, bz);
                house_has_pool[idx] = true;
                pools_placed += 1;
            }
        }
    }

    let oak_params = FootprintParams {
        max_slope_delta_m: 4.5,
        min_normal_y: 0.78,
        landmark_extra_m: 6.0,
        culdesac_clear_m: 7.0,
        ..house_params
    };
    let prop_params = FootprintParams {
        max_slope_delta_m: STREET_FURNITURE_MAX_SLOPE_M,
        min_normal_y: 0.84,
        landmark_extra_m: 3.0,
        culdesac_clear_m: CULDESAC_CLEAR_MARGIN_M - 0.1,
        road_outer_pad_m: 0.35,
        ..house_params
    };

    // Seed greenbelt park furniture clusters ringing Central Park, North Pond, and open pockets.
    let mut oaks_left = SUBURBAN_OAK_TARGET;
    let mut benches_left = SUBURBAN_BENCH_TARGET;
    let mut planters_left = SUBURBAN_PLANTER_TARGET;
    let mut picnics_left = SUBURBAN_PICNIC_TARGET;
    let mut bench_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut planter_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut picnic_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut nook_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);

    for (center, radii) in [
        (CENTRAL_PARK_POND_XZ_M, &[48.0_f32, 66.0, 88.0][..]),
        (NORTH_POND_XZ_M, &[44.0_f32, 60.0, 78.0][..]),
    ] {
        for &rad in radii {
            for step in 0..10 {
                if picnics_left == 0 {
                    break;
                }
                let ang = step as f32 * (TAU / 10.0) + rng.gen_range(-0.18..0.18);
                let nx = center[0] + ang.cos() * rad;
                let nz = center[1] + ang.sin() * rad;
                if nook_grid.has_within(nx, nz, 28.0) {
                    continue;
                }
                let yaw = (center[0] - nx).atan2(center[1] - nz);
                if place_suburban_park_nook(
                    map,
                    rng,
                    &mut items,
                    obb_reg,
                    &mut tree_grid,
                    &mut bench_grid,
                    &mut planter_grid,
                    &mut picnic_grid,
                    nx,
                    nz,
                    yaw,
                    &mut oaks_left,
                    &mut benches_left,
                    &mut planters_left,
                    &mut picnics_left,
                    oak_params,
                    prop_params,
                ) {
                    nook_grid.insert(nx, nz);
                }
            }
        }
    }
    for _ in 0..3200 {
        if picnics_left <= SUBURBAN_PICNIC_TARGET / 3 {
            break;
        }
        let x = rng.gen_range(SUBURBAN_RECT_M[0]..SUBURBAN_RECT_M[1]);
        let z = rng.gen_range(SUBURBAN_RECT_M[2]..SUBURBAN_RECT_M[3]);
        if nook_grid.has_within(x, z, 46.0) || house_grid.has_within(x, z, 15.0) {
            continue;
        }
        let yaw = rng.gen_range(0.0..TAU);
        if place_suburban_park_nook(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut tree_grid,
            &mut bench_grid,
            &mut planter_grid,
            &mut picnic_grid,
            x,
            z,
            yaw,
            &mut oaks_left,
            &mut benches_left,
            &mut planters_left,
            &mut picnics_left,
            oak_params,
            prop_params,
        ) {
            nook_grid.insert(x, z);
        }
    }

    if oaks_left > 0 {
        scatter_in_rect(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut tree_grid,
            ScatterSpec {
                rect: SUBURBAN_RECT_M,
                target: oaks_left,
                attempts: 6500,
                min_spacing_m: 12.5,
                sink_m: TREE_GROUND_SINK_M,
                scale_range: (0.84, 1.15),
                params: oak_params,
            },
            |_| DistrictItemKind::TreeOakPark,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }

    // Suburban curbs along cul-de-sacs, neighborhood secondary lanes, and highway verges outside sidewalks.
    let coll_outer = corridor_profile(RoadCorridorKind::Collector).outer_half_w_m();
    let stem_outer = corridor_profile(RoadCorridorKind::Stem).outer_half_w_m();
    let sec_sub_outer = corridor_profile(RoadCorridorKind::SecondarySuburban).outer_half_w_m();
    let hwy_outer = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m();
    let bulb_curb = corridor_profile(RoadCorridorKind::Bulb).inner_curb_w_m;
    let sec_refs: Vec<&[[f32; 2]]> = map.secondary_roads.iter().map(Vec::as_slice).collect();
    let mut street_curbs = collect_culdesac_curbs(
        map,
        10.0,
        &[coll_outer + 1.1, coll_outer + 2.2],
        &[stem_outer + 1.1, stem_outer + 2.2],
        &[bulb_curb + 1.4, bulb_curb + 2.5],
    );
    street_curbs.extend(collect_polyline_curbs(
        map,
        &sec_refs,
        12.0,
        &[sec_sub_outer + 1.6, sec_sub_outer + 2.8],
        District::Suburban,
    ));
    let mut wider_curbs = street_curbs.clone();
    wider_curbs.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        18.0,
        &[hwy_outer + 3.2, hwy_outer + 4.4],
        District::Suburban,
    ));

    // Mailboxes: place right at house front driveways first, then along cul-de-sac curbs.
    let driveway_anchors = collect_building_front_anchors(
        map,
        &houses,
        &[6.8, 8.2],
        &[2.8, -2.8],
        District::Suburban,
    );
    let mut mail_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mail_drive = place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut mail_grid,
        &driveway_anchors,
        SUBURBAN_MAILBOX_TARGET,
        9.5,
        0.05,
        DistrictItemKind::MailboxPost,
        false,
        prop_params,
    );
    if mail_drive < SUBURBAN_MAILBOX_TARGET {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut mail_grid,
            &street_curbs,
            SUBURBAN_MAILBOX_TARGET - mail_drive,
            10.5,
            0.05,
            DistrictItemKind::MailboxPost,
            false,
            prop_params,
        );
    }

    let mut lamp_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut lamp_grid,
        &wider_curbs,
        SUBURBAN_LAMP_TARGET,
        17.0,
        0.05,
        DistrictItemKind::StreetLamp,
        false,
        prop_params,
    );
    let mut hydrant_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut hydrant_grid,
        &street_curbs,
        SUBURBAN_HYDRANT_TARGET,
        20.0,
        0.04,
        DistrictItemKind::FireHydrant,
        false,
        prop_params,
    );
    let truck_curbs = collect_food_truck_curbs(map, District::Suburban, None, true);
    let mut truck_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut truck_grid,
        &truck_curbs,
        SUBURBAN_FOOD_TRUCK_TARGET,
        34.0,
        0.08,
        DistrictItemKind::FoodTruck,
        true,
        prop_params,
    );

    let yard_anchors = collect_building_front_anchors(
        map,
        &houses,
        &[7.5, -8.5],
        &[-4.0, 0.0, 4.0],
        District::Suburban,
    );
    let mut neighborhood_anchors = wider_curbs;
    neighborhood_anchors.extend(yard_anchors);
    if benches_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut bench_grid,
            &neighborhood_anchors,
            benches_left,
            15.0,
            0.05,
            DistrictItemKind::ParkBench,
            false,
            prop_params,
        );
    }
    if planters_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut planter_grid,
            &neighborhood_anchors,
            planters_left,
            14.0,
            0.05,
            DistrictItemKind::FlowerPlanter,
            false,
            prop_params,
        );
    }
    if picnics_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut picnic_grid,
            &neighborhood_anchors,
            picnics_left,
            18.0,
            0.06,
            DistrictItemKind::PicnicTable,
            false,
            prop_params,
        );
    }
    items
}

fn build_peri_urban_strip(
    map: &IslandMap,
    rng: &mut StdRng,
    obb_reg: &mut WorldObbRegistry,
    pad_prepass: bool,
) -> Vec<DistrictItemPlacement> {
    let mut items = Vec::with_capacity(
        PERI_URBAN_MIDRISE_TARGET
            + PERI_URBAN_HOUSE_TARGET
            + PERI_URBAN_OAK_TARGET
            + PERI_URBAN_LAMP_TARGET
            + PERI_URBAN_CAFE_TARGET
            + PERI_URBAN_NEWSSTAND_TARGET
            + PERI_URBAN_FOOD_TRUCK_TARGET
            + PERI_URBAN_MARKET_STALL_TARGET
            + PERI_URBAN_BENCH_TARGET
            + PERI_URBAN_PLANTER_TARGET,
    );
    let mut all_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);

    let mid_params = FootprintParams {
        allowed_district: District::PeriUrban,
        max_slope_delta_m: if pad_prepass { 3.5 } else { 2.15 },
        min_normal_y: 0.82,
        landmark_extra_m: 10.0,
        highway_clear_m: 13.0,
        secondary_clear_m: 8.5,
        culdesac_clear_m: 8.0,
        road_outer_pad_m: 0.6,
        rail_clear_m: 13.0,
        river_clear_m: 8.0,
        bridge_clear_m: 16.0,
        avoid_museum_wedge: true,
        avoid_los_corridors: false,
        avoid_skyline_spires: false,
        skip_ramp_toe: pad_prepass,
    };
    let bldg_start = items.len();
    let sec_refs: Vec<&[[f32; 2]]> = map.secondary_roads.iter().map(Vec::as_slice).collect();
    let grid_refs: Vec<&[[f32; 2]]> = map.urban_grid_roads.iter().map(Vec::as_slice).collect();
    let mut peri_lot_anchors = collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        30.0,
        &[24.0, 28.0],
        District::PeriUrban,
    );
    peri_lot_anchors.extend(collect_polyline_curbs(
        map,
        &sec_refs,
        28.0,
        &[21.0, 25.0],
        District::PeriUrban,
    ));
    let mut peri_placed = 0usize;
    for a in &peri_lot_anchors {
        if peri_placed >= PERI_URBAN_MIDRISE_TARGET {
            break;
        }
        if all_grid.has_within(a.x, a.z, 24.0) {
            continue;
        }
        let kind = midrise_variant(peri_placed);
        let rel = (a.yaw_facing + URBAN_GRID_ANGLE_RAD) / FRAC_PI_2;
        let yaw = -URBAN_GRID_ANGLE_RAD + rel.round() * FRAC_PI_2;
        if try_place_item(
            map,
            &mut items,
            obb_reg,
            kind,
            a.x,
            a.z,
            yaw,
            1.0,
            0.0,
            OBB_CLEAR_PAD_M,
            mid_params,
        )
        .is_some()
        {
            all_grid.insert(a.x, a.z);
            peri_placed += 1;
        }
    }
    if peri_placed < PERI_URBAN_MIDRISE_TARGET {
        scatter_in_rect(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut all_grid,
            ScatterSpec {
                rect: PERI_URBAN_RECT_M,
                target: PERI_URBAN_MIDRISE_TARGET - peri_placed,
                attempts: 5000,
                min_spacing_m: 22.0,
                sink_m: 0.0,
                scale_range: (1.0, 1.0),
                params: mid_params,
            },
            |i| midrise_variant(peri_placed + i),
            |_, _, x, z| {
                let raw = nearest_road_facing_yaw(map, x, z, -URBAN_GRID_ANGLE_RAD);
                let rel = (raw + URBAN_GRID_ANGLE_RAD) / FRAC_PI_2;
                -URBAN_GRID_ANGLE_RAD + rel.round() * FRAC_PI_2
            },
        );
    }

    let house_params = FootprintParams {
        landmark_extra_m: 8.0,
        ..mid_params
    };
    scatter_in_rect(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut all_grid,
        ScatterSpec {
            rect: PERI_URBAN_RECT_M,
            target: PERI_URBAN_HOUSE_TARGET,
            attempts: 5000,
            min_spacing_m: 19.0,
            sink_m: 0.0,
            scale_range: (1.0, 1.0),
            params: house_params,
        },
        house_variant,
        |r, _, x, z| {
            nearest_road_facing_yaw(
                map,
                x,
                z,
                -URBAN_GRID_ANGLE_RAD + r.gen_range(0..4) as f32 * FRAC_PI_2,
            )
        },
    );
    let buildings: Vec<DistrictItemPlacement> = items[bldg_start..].to_vec();
    if pad_prepass {
        return items;
    }

    let oak_params = FootprintParams {
        max_slope_delta_m: 5.5,
        min_normal_y: 0.76,
        landmark_extra_m: 6.0,
        ..mid_params
    };
    scatter_in_rect(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut all_grid,
        ScatterSpec {
            rect: PERI_URBAN_RECT_M,
            target: PERI_URBAN_OAK_TARGET,
            attempts: 4500,
            min_spacing_m: 13.5,
            sink_m: TREE_GROUND_SINK_M,
            scale_range: (0.84, 1.15),
            params: oak_params,
        },
        |_| DistrictItemKind::TreeOakPark,
        |r, _, _, _| r.gen_range(0.0..TAU),
    );

    let prop_params = FootprintParams {
        max_slope_delta_m: STREET_FURNITURE_MAX_SLOPE_M,
        min_normal_y: 0.80,
        landmark_extra_m: 4.0,
        highway_clear_m: HIGHWAY_CLEAR_MARGIN_M,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M,
        culdesac_clear_m: CULDESAC_CLEAR_MARGIN_M - 0.1,
        road_outer_pad_m: 0.35,
        rail_clear_m: RAIL_CLEAR_MARGIN_M,
        river_clear_m: RIVER_CLEAR_MARGIN_M + 0.5,
        bridge_clear_m: BRIDGE_CLEAR_MARGIN_M + 1.0,
        ..mid_params
    };

    let sec_u_outer = corridor_profile(RoadCorridorKind::SecondaryUrban).outer_half_w_m();
    let urban_outer = corridor_profile(RoadCorridorKind::UrbanGrid).outer_half_w_m();
    let hwy_outer = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m();
    let mut road_curbs = collect_polyline_curbs(
        map,
        &sec_refs,
        10.0,
        &[sec_u_outer + 1.8, sec_u_outer + 2.9],
        District::PeriUrban,
    );
    road_curbs.extend(collect_polyline_curbs(
        map,
        &grid_refs,
        10.0,
        &[urban_outer + 1.8, urban_outer + 2.9],
        District::PeriUrban,
    ));
    road_curbs.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        12.0,
        &[hwy_outer + 3.4, hwy_outer + 4.8],
        District::PeriUrban,
    ));
    let truck_curbs = collect_food_truck_curbs(map, District::PeriUrban, Some(&grid_refs), false);
    let bldg_fronts = collect_building_front_anchors(
        map,
        &buildings,
        &[8.5, 11.0, -8.5],
        &[-5.0, 0.0, 5.0],
        District::PeriUrban,
    );
    let mut plaza_anchors = road_curbs.clone();
    plaza_anchors.extend(bldg_fronts);

    let mut lamp_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut lamp_grid,
        &road_curbs,
        PERI_URBAN_LAMP_TARGET,
        11.5,
        0.05,
        DistrictItemKind::StreetLamp,
        false,
        prop_params,
    );
    let mut news_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut news_grid,
        &plaza_anchors,
        PERI_URBAN_NEWSSTAND_TARGET,
        15.0,
        0.06,
        DistrictItemKind::NewsstandKiosk,
        false,
        prop_params,
    );

    // Commercial food-truck dining courts: FoodTruck along curb + paired CafeUmbrellaTables,
    // FlowerPlanter, and ParkBench seated on the inland side away from the road.
    let mut truck_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut cafe_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut bench_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut planter_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut cafes_left = PERI_URBAN_CAFE_TARGET;
    let mut benches_left = PERI_URBAN_BENCH_TARGET;
    let mut planters_left = PERI_URBAN_PLANTER_TARGET;
    let mut trucks_placed = 0usize;

    let mut truck_order: Vec<usize> = (0..truck_curbs.len()).collect();
    truck_order.shuffle(rng);
    for idx in truck_order {
        if trucks_placed >= PERI_URBAN_FOOD_TRUCK_TARGET {
            break;
        }
        let a = truck_curbs[idx];
        if truck_grid.has_within(a.x, a.z, 15.0) {
            continue;
        }
        let Some(truck) = try_place_item(
            map,
            &mut items,
            obb_reg,
            DistrictItemKind::FoodTruck,
            a.x,
            a.z,
            a.yaw_along,
            1.0,
            0.08,
            OBB_CLEAR_PAD_M,
            prop_params,
        ) else {
            continue;
        };
        truck_grid.insert(truck.x, truck.z);
        trucks_placed += 1;
        // `yaw_facing` points toward road, so `lz = -4.2` is safely on the inland plaza side.
        for &(lx, lz) in &[(-2.2_f32, -4.4_f32), (2.2, -4.4)] {
            if cafes_left == 0 {
                break;
            }
            let (cx, cz) = local_to_world_xz(a.x, a.z, a.yaw_facing, lx, lz);
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::CafeUmbrellaTable,
                cx,
                cz,
                a.yaw_facing,
                1.0,
                0.05,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
            {
                cafe_grid.insert(cx, cz);
                cafes_left -= 1;
            }
        }
        if planters_left > 0 {
            let (px, pz) = local_to_world_xz(a.x, a.z, a.yaw_facing, 0.0, -6.6);
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::FlowerPlanter,
                px,
                pz,
                a.yaw_facing,
                1.0,
                0.05,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
            {
                planter_grid.insert(px, pz);
                planters_left -= 1;
            }
        }
        if benches_left > 0 {
            let (bx, bz) = local_to_world_xz(a.x, a.z, a.yaw_facing, 4.4, -3.6);
            if try_place_item(
                map,
                &mut items,
                obb_reg,
                DistrictItemKind::ParkBench,
                bx,
                bz,
                a.yaw_facing + FRAC_PI_2,
                1.0,
                0.05,
                OBB_CLEAR_PAD_M,
                prop_params,
            )
            .is_some()
            {
                bench_grid.insert(bx, bz);
                benches_left -= 1;
            }
        }
    }

    let mut stall_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_paired_market_stalls(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut stall_grid,
        &plaza_anchors,
        PERI_URBAN_MARKET_STALL_TARGET,
        16.0,
        0.06,
        prop_params,
    );
    if cafes_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut cafe_grid,
            &plaza_anchors,
            cafes_left,
            11.0,
            0.05,
            DistrictItemKind::CafeUmbrellaTable,
            false,
            prop_params,
        );
    }
    if benches_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut bench_grid,
            &plaza_anchors,
            benches_left,
            11.0,
            0.05,
            DistrictItemKind::ParkBench,
            false,
            prop_params,
        );
    }
    if planters_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut planter_grid,
            &plaza_anchors,
            planters_left,
            11.0,
            0.05,
            DistrictItemKind::FlowerPlanter,
            false,
            prop_params,
        );
    }
    items
}

fn find_bay_shoreline_point(map: &IslandMap, z: f32) -> Option<([f32; 2], [f32; 2])> {
    let max_x = IslandMap::channel_center_x(z) - MARINA_CHANNEL_BUFFER_M;
    let mut x = MARINA_SCAN_START_X_M;
    let mut was_land = map.land_mask(x, z) > 0.0;
    while x < max_x {
        x += MARINA_SCAN_STEP_M;
        let is_land = map.land_mask(x, z) > 0.0;
        if was_land && !is_land {
            let mut lo = x - MARINA_SCAN_STEP_M;
            let mut hi = x;
            for _ in 0..4 {
                let mid = (lo + hi) * 0.5;
                if map.land_mask(mid, z) > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let eps = 3.0_f32;
            let gx = map.land_mask(hi - eps, z) - map.land_mask(hi + eps, z);
            let gz = map.land_mask(hi, z - eps) - map.land_mask(hi, z + eps);
            let len = gx.hypot(gz).max(1e-4);
            let nx = gx / len;
            let nz = gz / len;
            if nx > 0.25 {
                return Some(([hi, z], [nx, nz]));
            }
        }
        was_land = is_land;
    }
    None
}

fn place_marina_piers_and_boats(
    map: &IslandMap,
    rng: &mut StdRng,
    out: &mut Vec<DistrictItemPlacement>,
    obb_reg: &mut WorldObbRegistry,
) {
    let mut pier_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut boat_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut piers = Vec::with_capacity(URBAN_PIER_TARGET);

    for (z_lo, z_hi, z_step, min_pier_spacing) in [
        (MARINA_Z_MIN_M, MARINA_Z_MAX_M, 8.0_f32, 18.0_f32),
        (MARINA_Z_FALLBACK_MIN_M, MARINA_Z_FALLBACK_MAX_M, 6.0_f32, 13.0_f32),
    ] {
        let mut z = z_lo;
        while z <= z_hi && piers.len() < URBAN_PIER_TARGET {
            let Some(([sx, sz], [nx, nz])) = find_bay_shoreline_point(map, z) else {
                z += z_step;
                continue;
            };
            let mut off = MARINA_PIER_CENTER_OFFSHORE_M;
            let mut placed = None;
            for _ in 0..4 {
                let px = sx + nx * off;
                let pz = sz + nz * off;
                let tip_x = px + nx * (MARINA_PIER_HALF_LEN_M - 0.5);
                let tip_z = pz + nz * (MARINA_PIER_HALF_LEN_M - 0.5);
                if px < IslandMap::channel_center_x(pz) - MARINA_CHANNEL_BUFFER_M
                    && !map.is_land(px, pz)
                    && !map.is_land(tip_x, tip_z)
                {
                    placed = Some((px, pz));
                    break;
                }
                off += 2.5;
            }
            let Some((px, pz)) = placed else {
                z += z_step;
                continue;
            };
            let clear_landmarks = LANDMARKS.iter().all(|sp| {
                let d = (px - sp.x).hypot(pz - sp.z);
                d >= sp.id.building_clear_radius_m() + 10.0
            });
            let yaw = nx.atan2(nz);
            let obb = PlacedObb::from_item(DistrictItemKind::MarinaFingerPier, px, pz, yaw, 1.0);
            if !clear_landmarks
                || near_any_bridge_or_approach(map, px, pz, 24.0)
                || pier_grid.has_within(px, pz, min_pier_spacing)
                || obb_reg.overlaps_any(&obb, OBB_CLEAR_PAD_M)
            {
                z += z_step;
                continue;
            }
            obb_reg.insert(obb);
            pier_grid.insert(px, pz);
            piers.push(([px, pz], [nx, nz], yaw));
            out.push(DistrictItemPlacement {
                kind: DistrictItemKind::MarinaFingerPier,
                x: px,
                y: SEA_LEVEL + PIER_SEABED_OFFSET_M,
                z: pz,
                yaw_rad: yaw,
                scale: 1.0,
            });
            z += z_step;
        }
    }

    let mut boats = 0usize;
    let mut pier_indices: Vec<usize> = (0..piers.len()).collect();
    pier_indices.shuffle(rng);
    for pass in 0..2 {
        for &pi in &pier_indices {
            if boats >= URBAN_SAILBOAT_TARGET {
                break;
            }
            let ([px, pz], [nx, nz], base_yaw) = piers[pi];
            let lat_x = -nz;
            let lat_z = nx;
            let dist_out = if pass == 0 {
                rng.gen_range(24.0..38.0)
            } else {
                rng.gen_range(28.0..52.0)
            };
            let lat_off = if pass == 0 {
                rng.gen_range(-6.0..6.0)
            } else {
                rng.gen_range(-16.0..16.0)
            };
            let bx = px + nx * dist_out + lat_x * lat_off;
            let bz = pz + nz * dist_out + lat_z * lat_off;
            let yaw = base_yaw + FRAC_PI_2 + rng.gen_range(-0.45..0.45);
            let obb = PlacedObb::from_item(DistrictItemKind::SailboatMoored, bx, bz, yaw, 1.0);
            if bx >= IslandMap::channel_center_x(bz) - SAILBOAT_CHANNEL_BUFFER_M
                || map.land_mask(bx, bz) >= WATER_MASK_MAX_BOAT
                || near_any_bridge_or_approach(map, bx, bz, 28.0)
                || pier_grid.has_within(bx, bz, 14.5)
                || boat_grid.has_within(bx, bz, 15.0)
                || obb_reg.overlaps_any(&obb, OBB_CLEAR_PAD_M)
            {
                continue;
            }
            obb_reg.insert(obb);
            boat_grid.insert(bx, bz);
            out.push(DistrictItemPlacement {
                kind: DistrictItemKind::SailboatMoored,
                x: bx,
                y: SEA_LEVEL + SAILBOAT_WATERLINE_OFFSET_M,
                z: bz,
                yaw_rad: yaw,
                scale: 1.0,
            });
            boats += 1;
        }
    }
}

fn build_urban_city_blocks(
    map: &IslandMap,
    rng: &mut StdRng,
    obb_reg: &mut WorldObbRegistry,
    pad_prepass: bool,
) -> Vec<DistrictItemPlacement> {
    let mut items = Vec::with_capacity(
        URBAN_MIDRISE_TARGET
            + URBAN_PIER_TARGET
            + URBAN_SAILBOAT_TARGET
            + URBAN_LAMP_TARGET
            + URBAN_CAFE_TARGET
            + URBAN_BENCH_TARGET
            + URBAN_PLANTER_TARGET
            + URBAN_HYDRANT_TARGET
            + URBAN_NEWSSTAND_TARGET
            + URBAN_OAK_TARGET
            + URBAN_FOOD_TRUCK_TARGET
            + URBAN_MARKET_STALL_TARGET,
    );
    let mut grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);

    let mid_params = FootprintParams {
        allowed_district: District::Urban,
        max_slope_delta_m: if pad_prepass { 4.5 } else { 2.15 },
        min_normal_y: 0.80,
        landmark_extra_m: 5.0,
        highway_clear_m: HIGHWAY_CLEAR_MARGIN_M,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M - 0.5,
        culdesac_clear_m: 0.0,
        road_outer_pad_m: 0.45,
        rail_clear_m: 11.0,
        river_clear_m: 8.0,
        bridge_clear_m: 14.0,
        avoid_museum_wedge: true,
        avoid_los_corridors: false,
        avoid_skyline_spires: false,
        skip_ramp_toe: pad_prepass,
    };

    // 12 street-facing perimeter lots per Urban `70 x 70 m` block (`setback = 20.0 m`),
    // putting every front doorway & 2.95 m entry ramp cleanly outside outer brick sidewalks.
    // Remember: forward(yaw) = (sin(yaw), cos(yaw)); `+v = -angle`, `-v = -angle + PI`,
    // `+u = -angle + FRAC_PI_2`, `-u = -angle - FRAC_PI_2`.
    let urban_lot_groups: [&[([f32; 2], f32)]; 3] = [
        // Pass 0: balanced mid-block frontages on all 4 sides
        &[
            ([0.0, URBAN_BLOCK_SETBACK_M], 0.0),
            ([0.0, -URBAN_BLOCK_SETBACK_M], PI),
            ([URBAN_BLOCK_SETBACK_M, 0.0], FRAC_PI_2),
            ([-URBAN_BLOCK_SETBACK_M, 0.0], -FRAC_PI_2),
        ],
        // Pass 1: alternating corner-flanking streetfront lots
        &[
            ([-URBAN_BLOCK_FLANK_M, URBAN_BLOCK_SETBACK_M], 0.0),
            ([URBAN_BLOCK_FLANK_M, -URBAN_BLOCK_SETBACK_M], PI),
            ([URBAN_BLOCK_SETBACK_M, -URBAN_BLOCK_FLANK_M], FRAC_PI_2),
            ([-URBAN_BLOCK_SETBACK_M, URBAN_BLOCK_FLANK_M], -FRAC_PI_2),
        ],
        // Pass 2: remaining corner-flanking streetfront lots
        &[
            ([URBAN_BLOCK_FLANK_M, URBAN_BLOCK_SETBACK_M], 0.0),
            ([-URBAN_BLOCK_FLANK_M, -URBAN_BLOCK_SETBACK_M], PI),
            ([URBAN_BLOCK_SETBACK_M, URBAN_BLOCK_FLANK_M], FRAC_PI_2),
            ([-URBAN_BLOCK_SETBACK_M, -URBAN_BLOCK_FLANK_M], -FRAC_PI_2),
        ],
    ];

    let mut midrises = Vec::with_capacity(URBAN_MIDRISE_TARGET);
    let mut placed_midrises = 0usize;
    for slots in urban_lot_groups {
        for iu in -14..30 {
            for iv in -26..24 {
                if placed_midrises >= URBAN_MIDRISE_TARGET {
                    break;
                }
                let probe = grid_cell_world_xz(
                    iu,
                    iv,
                    0.0,
                    0.0,
                    URBAN_GRID_ANGLE_RAD,
                    URBAN_GRID_PERIOD_M,
                    URBAN_GRID_PHASE_M,
                );
                if probe[0] < URBAN_SCATTER_RECT_M[0]
                    || probe[0] > URBAN_SCATTER_RECT_M[1]
                    || probe[1] < URBAN_SCATTER_RECT_M[2]
                    || probe[1] > URBAN_SCATTER_RECT_M[3]
                {
                    continue;
                }
                for &(off, rot_extra) in slots {
                    if placed_midrises >= URBAN_MIDRISE_TARGET {
                        break;
                    }
                    let [x, z] = grid_cell_world_xz(
                        iu,
                        iv,
                        off[0],
                        off[1],
                        URBAN_GRID_ANGLE_RAD,
                        URBAN_GRID_PERIOD_M,
                        URBAN_GRID_PHASE_M,
                    );
                    if grid.has_within(x, z, 14.0) {
                        continue;
                    }
                    let kind = midrise_variant(placed_midrises);
                    let yaw = -URBAN_GRID_ANGLE_RAD + rot_extra;
                    if !has_facing_street(map, x, z, yaw, 16.0) {
                        continue;
                    }
                    let obb = PlacedObb::from_item(kind, x, z, yaw, 1.0);
                    if obb_reg.overlaps_any(&obb, OBB_CLEAR_PAD_M) {
                        continue;
                    }
                    let Some((min_gy, max_gy)) =
                        eval_land_placement(map, kind, x, z, yaw, 1.0, mid_params)
                    else {
                        continue;
                    };
                    insert_item_obbs(obb_reg, kind, x, z, yaw, 1.0);
                    grid.insert(x, z);
                    let p = DistrictItemPlacement {
                        kind,
                        x,
                        y: district_building_y(kind, min_gy, max_gy, 0.0),
                        z,
                        yaw_rad: yaw,
                        scale: 1.0,
                    };
                    midrises.push(p);
                    items.push(p);
                    placed_midrises += 1;
                }
            }
        }
    }

    if pad_prepass {
        return items;
    }
    place_marina_piers_and_boats(map, rng, &mut items, obb_reg);

    let prop_params = FootprintParams {
        max_slope_delta_m: STREET_FURNITURE_MAX_SLOPE_M,
        min_normal_y: 0.80,
        landmark_extra_m: 2.5,
        highway_clear_m: HIGHWAY_CLEAR_MARGIN_M,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M,
        road_outer_pad_m: 0.30,
        rail_clear_m: RAIL_CLEAR_MARGIN_M,
        river_clear_m: RIVER_CLEAR_MARGIN_M,
        bridge_clear_m: BRIDGE_CLEAR_MARGIN_M,
        ..mid_params
    };

    // Urban street sidewalks along rotated city grid streets, secondary streets, highway, and midrise facades.
    let urban_outer = corridor_profile(RoadCorridorKind::UrbanGrid).outer_half_w_m();
    let sec_u_outer = corridor_profile(RoadCorridorKind::SecondaryUrban).outer_half_w_m();
    let hwy_outer = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m();
    let grid_refs: Vec<&[[f32; 2]]> = map.urban_grid_roads.iter().map(Vec::as_slice).collect();
    let sec_refs: Vec<&[[f32; 2]]> = map.secondary_roads.iter().map(Vec::as_slice).collect();
    let mut street_curbs = collect_polyline_curbs(
        map,
        &grid_refs,
        9.0,
        &[urban_outer + 1.8, urban_outer + 2.9],
        District::Urban,
    );
    street_curbs.extend(collect_polyline_curbs(
        map,
        &sec_refs,
        10.0,
        &[sec_u_outer + 1.8, sec_u_outer + 2.9],
        District::Urban,
    ));
    street_curbs.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        14.0,
        &[hwy_outer + 3.2, hwy_outer + 4.4],
        District::Urban,
    ));
    let midrise_fronts = collect_building_front_anchors(
        map,
        &midrises,
        &[8.2, 10.6, -8.2],
        &[-4.5, 0.0, 4.5],
        District::Urban,
    );
    let mut plaza_anchors = street_curbs.clone();
    plaza_anchors.extend(midrise_fronts);

    let truck_curbs = collect_food_truck_curbs(map, District::Urban, Some(&grid_refs), false);
    let mut lamp_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut lamp_grid,
        &street_curbs,
        URBAN_LAMP_TARGET,
        15.0,
        0.05,
        DistrictItemKind::StreetLamp,
        false,
        prop_params,
    );
    let mut hydrant_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut hydrant_grid,
        &street_curbs,
        URBAN_HYDRANT_TARGET,
        18.0,
        0.04,
        DistrictItemKind::FireHydrant,
        false,
        prop_params,
    );
    let mut news_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut news_left = URBAN_NEWSSTAND_TARGET;
    let mut cafe_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut bench_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut planter_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut stall_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut oak_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut cafes_left = URBAN_CAFE_TARGET;
    let mut benches_left = URBAN_BENCH_TARGET;
    let mut planters_left = URBAN_PLANTER_TARGET;
    let mut stalls_left = URBAN_MARKET_STALL_TARGET;
    let mut oaks_left = URBAN_OAK_TARGET;

    place_station_forecourt_clusters(
        map,
        &mut items,
        obb_reg,
        District::Urban,
        &mut news_grid,
        &mut cafe_grid,
        &mut bench_grid,
        &mut planter_grid,
        &mut news_left,
        &mut cafes_left,
        &mut benches_left,
        &mut planters_left,
        prop_params,
    );
    if news_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut news_grid,
            &street_curbs,
            news_left,
            18.0,
            0.06,
            DistrictItemKind::NewsstandKiosk,
            false,
            prop_params,
        );
    }
    let mut truck_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut truck_grid,
        &truck_curbs,
        URBAN_FOOD_TRUCK_TARGET,
        22.0,
        0.08,
        DistrictItemKind::FoodTruck,
        true,
        prop_params,
    );
    place_city_courtyard_clusters(
        map,
        rng,
        &mut items,
        obb_reg,
        &plaza_anchors,
        &mut cafe_grid,
        &mut bench_grid,
        &mut planter_grid,
        &mut stall_grid,
        &mut oak_grid,
        &mut cafes_left,
        &mut benches_left,
        &mut planters_left,
        &mut stalls_left,
        &mut oaks_left,
        prop_params,
    );
    if cafes_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut cafe_grid,
            &plaza_anchors,
            cafes_left,
            11.0,
            0.05,
            DistrictItemKind::CafeUmbrellaTable,
            false,
            prop_params,
        );
    }
    if benches_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut bench_grid,
            &plaza_anchors,
            benches_left,
            11.0,
            0.05,
            DistrictItemKind::ParkBench,
            false,
            prop_params,
        );
    }
    if planters_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut planter_grid,
            &plaza_anchors,
            planters_left,
            11.0,
            0.05,
            DistrictItemKind::FlowerPlanter,
            false,
            prop_params,
        );
    }
    if stalls_left > 0 {
        place_paired_market_stalls(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut stall_grid,
            &plaza_anchors,
            stalls_left,
            16.0,
            0.06,
            prop_params,
        );
    }
    if oaks_left > 0 {
        let added = place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut oak_grid,
            &plaza_anchors,
            oaks_left,
            15.0,
            TREE_GROUND_SINK_M,
            DistrictItemKind::TreeOakPark,
            false,
            prop_params,
        );
        oaks_left -= added;
    }
    if oaks_left > 0 {
        scatter_avoiding(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut oak_grid,
            &grid,
            12.0,
            ScatterSpec {
                rect: URBAN_SCATTER_RECT_M,
                target: oaks_left,
                attempts: 4000,
                min_spacing_m: 14.0,
                sink_m: TREE_GROUND_SINK_M,
                scale_range: (1.0, 1.0),
                params: prop_params,
            },
            DistrictItemKind::TreeOakPark,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }
    items
}

fn build_megalopolis_city_blocks(
    map: &IslandMap,
    rng: &mut StdRng,
    obb_reg: &mut WorldObbRegistry,
    pad_prepass: bool,
) -> Vec<DistrictItemPlacement> {
    let mut items = Vec::with_capacity(
        MEGA_BLOCK_TARGET
            + MEGA_LAMP_TARGET
            + MEGA_PLANTER_TARGET
            + MEGA_BENCH_TARGET
            + MEGA_CAFE_TARGET
            + MEGA_NEWSSTAND_TARGET
            + MEGA_HYDRANT_TARGET
            + MEGA_OAK_TARGET
            + MEGA_FOOD_TRUCK_TARGET
            + MEGA_MARKET_STALL_TARGET,
    );
    let mut grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);

    let block_params = FootprintParams {
        allowed_district: District::Megalopolis,
        max_slope_delta_m: if pad_prepass { 6.5 } else { 2.50 },
        min_normal_y: if pad_prepass { 0.62 } else { 0.72 },
        landmark_extra_m: 4.0,
        // `road_outer_pad_m` already enforces exact per-class outer edge + 0.45 m across building & ramp.
        highway_clear_m: corridor_profile(RoadCorridorKind::Highway).outer_half_w_m() + 0.4,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M - 0.5,
        culdesac_clear_m: 0.0,
        road_outer_pad_m: 0.45,
        rail_clear_m: 10.5,
        river_clear_m: 8.0,
        bridge_clear_m: 14.0,
        avoid_museum_wedge: true,
        avoid_los_corridors: false,
        avoid_skyline_spires: true,
        skip_ramp_toe: pad_prepass,
    };

    // Street-facing perimeter tower lots per Megalopolis `64 x 64 m` block (zero `[0,0]` center
    // obstructions and zero arbitrary `placed % 4` yaws; every doorway/ramp opens toward its street).
    // Round-robin slot passes fill EVERY valid grid cell across NW, central, and south Megalopolis
    // before adding 3rd/4th corner towers, preventing early cell saturation from starving the NW half.
    let mut blocks = Vec::with_capacity(MEGA_BLOCK_TARGET);
    let mut placed = 0usize;
    for pass in 0..2 {
        let probe_d = if pass == 0 { 19.5 } else { 19.0 };
        for slot in 0..4 {
            if placed >= MEGA_BLOCK_TARGET {
                break;
            }
            for iu in -4..40 {
                if placed >= MEGA_BLOCK_TARGET {
                    break;
                }
                for iv in -38..22 {
                    if placed >= MEGA_BLOCK_TARGET {
                        break;
                    }
                    let probe = grid_cell_world_xz(
                        iu,
                        iv,
                        0.0,
                        0.0,
                        MEGA_GRID_ANGLE_RAD,
                        MEGA_GRID_PERIOD_M,
                        MEGA_GRID_PHASE_M,
                    );
                    if probe[0] < MEGA_SCATTER_RECT_M[0]
                        || probe[0] > MEGA_SCATTER_RECT_M[1]
                        || probe[1] < MEGA_SCATTER_RECT_M[2]
                        || probe[1] > MEGA_SCATTER_RECT_M[3]
                    {
                        continue;
                    }
                    let axis_pair = (iu + iv).rem_euclid(2) == 0;
                    // Pass 0 fills 2x2 street-facing corner towers (26 m spacing, 4 m alley, 7 m courtyard,
                    // ramp toes behind MegaGrid sidewalks and the u=23 highway).
                    // Each corner tries its alternating primary street first, then its orthogonal street,
                    // guaranteeing every tower's front door & ramp open onto a real built street.
                    // Pass 1 fills mid-face opposing pairs on partial/irregular blocks.
                    let candidates: [([f32; 2], f32, f32); 4] = if pass == 0 {
                        if axis_pair {
                            [
                                ([-MEGA_BLOCK_CORNER_SETBACK_M, MEGA_BLOCK_CORNER_SETBACK_M], 0.0, -FRAC_PI_2),
                                ([MEGA_BLOCK_CORNER_SETBACK_M, MEGA_BLOCK_CORNER_SETBACK_M], 0.0, FRAC_PI_2),
                                ([-MEGA_BLOCK_CORNER_SETBACK_M, -MEGA_BLOCK_CORNER_SETBACK_M], PI, -FRAC_PI_2),
                                ([MEGA_BLOCK_CORNER_SETBACK_M, -MEGA_BLOCK_CORNER_SETBACK_M], PI, FRAC_PI_2),
                            ]
                        } else {
                            [
                                ([MEGA_BLOCK_CORNER_SETBACK_M, -MEGA_BLOCK_CORNER_SETBACK_M], FRAC_PI_2, PI),
                                ([MEGA_BLOCK_CORNER_SETBACK_M, MEGA_BLOCK_CORNER_SETBACK_M], FRAC_PI_2, 0.0),
                                ([-MEGA_BLOCK_CORNER_SETBACK_M, -MEGA_BLOCK_CORNER_SETBACK_M], -FRAC_PI_2, PI),
                                ([-MEGA_BLOCK_CORNER_SETBACK_M, MEGA_BLOCK_CORNER_SETBACK_M], -FRAC_PI_2, 0.0),
                            ]
                        }
                    } else {
                        [
                            ([0.0, MEGA_BLOCK_MID_SETBACK_M], 0.0, 0.0),
                            ([0.0, -MEGA_BLOCK_MID_SETBACK_M], PI, PI),
                            ([MEGA_BLOCK_MID_SETBACK_M, 0.0], FRAC_PI_2, FRAC_PI_2),
                            ([-MEGA_BLOCK_MID_SETBACK_M, 0.0], -FRAC_PI_2, -FRAC_PI_2),
                        ]
                    };
                    let (off, rot_a, rot_b) = candidates[slot];
                    let [x, z] = grid_cell_world_xz(
                        iu,
                        iv,
                        off[0],
                        off[1],
                        MEGA_GRID_ANGLE_RAD,
                        MEGA_GRID_PERIOD_M,
                        MEGA_GRID_PHASE_M,
                    );
                    if grid.has_within(x, z, 20.0) {
                        continue;
                    }
                    let kind = match placed % 3 {
                        0 => DistrictItemKind::MegaBlockArtDeco,
                        1 => DistrictItemKind::MegaBlockGlass,
                        _ => DistrictItemKind::MegaBlockSlate,
                    };
                    let yaw_a = -MEGA_GRID_ANGLE_RAD + rot_a;
                    let yaw_b = -MEGA_GRID_ANGLE_RAD + rot_b;
                    let mut chosen = None;
                    for yaw in [yaw_a, yaw_b] {
                        if !has_facing_street(map, x, z, yaw, probe_d) {
                            continue;
                        }
                        let obb = PlacedObb::from_item(kind, x, z, yaw, 1.0);
                        if obb_reg.overlaps_any(&obb, OBB_CLEAR_PAD_M) {
                            continue;
                        }
                        if let Some((min_gy, max_gy)) =
                            eval_land_placement(map, kind, x, z, yaw, 1.0, block_params)
                        {
                            chosen = Some((yaw, obb, min_gy, max_gy));
                            break;
                        }
                    }
                    let Some((yaw, _obb, min_gy, max_gy)) = chosen else {
                        continue;
                    };
                    insert_item_obbs(obb_reg, kind, x, z, yaw, 1.0);
                    grid.insert(x, z);
                    let p = DistrictItemPlacement {
                        kind,
                        x,
                        y: district_building_y(kind, min_gy, max_gy, 0.0),
                        z,
                        yaw_rad: yaw,
                        scale: 1.0,
                    };
                    blocks.push(p);
                    items.push(p);
                    placed += 1;
                }
            }
        }
    }
    if placed < MEGA_BLOCK_TARGET {
        let mega_sec_refs: Vec<&[[f32; 2]]> = map
            .secondary_roads
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                matches!(
                    map.secondary_road_meta[*i].slug.as_str(),
                    "mega_north_spine" | "mega_coast_road" | "mega_pier_connector"
                )
            })
            .map(|(_, r)| r.as_slice())
            .collect();
        let mega_dome_refs: Vec<&[[f32; 2]]> = map
            .secondary_roads
            .iter()
            .enumerate()
            .filter(|(i, _)| map.secondary_road_meta[*i].slug == "mega_dome_connector")
            .map(|(_, r)| r.as_slice())
            .collect();
        let mut blvd_anchors = collect_polyline_curbs(
            map,
            &mega_sec_refs,
            24.0,
            &[19.5, 23.0, 26.5],
            District::Megalopolis,
        );
        blvd_anchors.extend(collect_polyline_curbs(
            map,
            &[map.highway.as_slice()],
            24.0,
            &[23.5, 27.0],
            District::Megalopolis,
        ));
        blvd_anchors.extend(collect_polyline_curbs(
            map,
            &mega_dome_refs,
            20.0,
            &[18.0, 19.5, 21.5, 23.0, 26.5],
            District::Megalopolis,
        ));
        blvd_anchors.extend(collect_polyline_curbs(
            map,
            &mega_sec_refs,
            16.0,
            &[18.0, 21.5, 24.5, 28.0],
            District::Megalopolis,
        ));
        blvd_anchors.extend(collect_polyline_curbs(
            map,
            &[map.highway.as_slice()],
            16.0,
            &[22.0, 25.0, 28.5],
            District::Megalopolis,
        ));
        for a in &blvd_anchors {
            if placed >= MEGA_BLOCK_TARGET {
                break;
            }
            if grid.has_within(a.x, a.z, 20.0) {
                continue;
            }
            let kind = match placed % 3 {
                0 => DistrictItemKind::MegaBlockArtDeco,
                1 => DistrictItemKind::MegaBlockGlass,
                _ => DistrictItemKind::MegaBlockSlate,
            };
            let rel = (a.yaw_facing + MEGA_GRID_ANGLE_RAD) / FRAC_PI_2;
            let yaw = -MEGA_GRID_ANGLE_RAD + rel.round() * FRAC_PI_2;
            if !has_facing_street(map, a.x, a.z, yaw, 19.5) {
                continue;
            }
            let obb = PlacedObb::from_item(kind, a.x, a.z, yaw, 1.0);
            if obb_reg.overlaps_any(&obb, OBB_CLEAR_PAD_M) {
                continue;
            }
            let Some((min_gy, max_gy)) =
                eval_land_placement(map, kind, a.x, a.z, yaw, 1.0, block_params)
            else {
                continue;
            };
            insert_item_obbs(obb_reg, kind, a.x, a.z, yaw, 1.0);
            grid.insert(a.x, a.z);
            let p = DistrictItemPlacement {
                kind,
                x: a.x,
                y: district_building_y(kind, min_gy, max_gy, 0.0),
                z: a.z,
                yaw_rad: yaw,
                scale: 1.0,
            };
            blocks.push(p);
            items.push(p);
            placed += 1;
        }
    }
    if pad_prepass {
        return items;
    }

    let prop_params = FootprintParams {
        max_slope_delta_m: STREET_FURNITURE_MAX_SLOPE_M,
        min_normal_y: 0.78,
        landmark_extra_m: 2.5,
        highway_clear_m: HIGHWAY_CLEAR_MARGIN_M,
        secondary_clear_m: SECONDARY_CLEAR_MARGIN_M,
        road_outer_pad_m: 0.30,
        rail_clear_m: RAIL_CLEAR_MARGIN_M,
        river_clear_m: RIVER_CLEAR_MARGIN_M,
        bridge_clear_m: BRIDGE_CLEAR_MARGIN_M,
        ..block_params
    };

    // Megalopolis boulevard sidewalks along mega grid streets, secondary streets, highway, and tower plazas.
    let mega_outer = corridor_profile(RoadCorridorKind::MegaGrid).outer_half_w_m();
    let sec_u_outer = corridor_profile(RoadCorridorKind::SecondaryUrban).outer_half_w_m();
    let hwy_outer = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m();
    let grid_refs: Vec<&[[f32; 2]]> = map.mega_grid_roads.iter().map(Vec::as_slice).collect();
    let sec_refs: Vec<&[[f32; 2]]> = map.secondary_roads.iter().map(Vec::as_slice).collect();
    let mut street_curbs = collect_polyline_curbs(
        map,
        &grid_refs,
        9.0,
        &[mega_outer + 1.8, mega_outer + 2.9],
        District::Megalopolis,
    );
    street_curbs.extend(collect_polyline_curbs(
        map,
        &sec_refs,
        10.0,
        &[sec_u_outer + 1.8, sec_u_outer + 2.9],
        District::Megalopolis,
    ));
    street_curbs.extend(collect_polyline_curbs(
        map,
        &[map.highway.as_slice()],
        14.0,
        &[hwy_outer + 3.2, hwy_outer + 4.4],
        District::Megalopolis,
    ));
    let tower_fronts = collect_building_front_anchors(
        map,
        &blocks,
        &[12.5, 14.5, -12.5],
        &[-6.0, 0.0, 6.0],
        District::Megalopolis,
    );
    let mut plaza_anchors = street_curbs.clone();
    plaza_anchors.extend(tower_fronts);

    let truck_curbs = collect_food_truck_curbs(map, District::Megalopolis, Some(&grid_refs), false);
    let mut lamp_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut lamp_grid,
        &street_curbs,
        MEGA_LAMP_TARGET,
        15.0,
        0.05,
        DistrictItemKind::StreetLamp,
        false,
        prop_params,
    );
    let mut hydrant_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut hydrant_grid,
        &street_curbs,
        MEGA_HYDRANT_TARGET,
        18.0,
        0.04,
        DistrictItemKind::FireHydrant,
        false,
        prop_params,
    );
    let mut news_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut planter_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut bench_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut cafe_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut stall_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut oak_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    let mut news_left = MEGA_NEWSSTAND_TARGET;
    let mut planters_left = MEGA_PLANTER_TARGET;
    let mut benches_left = MEGA_BENCH_TARGET;
    let mut cafes_left = MEGA_CAFE_TARGET;
    let mut stalls_left = MEGA_MARKET_STALL_TARGET;
    let mut oaks_left = MEGA_OAK_TARGET;

    place_station_forecourt_clusters(
        map,
        &mut items,
        obb_reg,
        District::Megalopolis,
        &mut news_grid,
        &mut cafe_grid,
        &mut bench_grid,
        &mut planter_grid,
        &mut news_left,
        &mut cafes_left,
        &mut benches_left,
        &mut planters_left,
        prop_params,
    );
    if news_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut news_grid,
            &street_curbs,
            news_left,
            18.0,
            0.06,
            DistrictItemKind::NewsstandKiosk,
            false,
            prop_params,
        );
    }
    let mut truck_grid = SpatialGrid::new(SPATIAL_CELL_SIZE_M);
    place_from_anchors(
        map,
        rng,
        &mut items,
        obb_reg,
        &mut truck_grid,
        &truck_curbs,
        MEGA_FOOD_TRUCK_TARGET,
        22.0,
        0.08,
        DistrictItemKind::FoodTruck,
        true,
        prop_params,
    );
    place_city_courtyard_clusters(
        map,
        rng,
        &mut items,
        obb_reg,
        &plaza_anchors,
        &mut cafe_grid,
        &mut bench_grid,
        &mut planter_grid,
        &mut stall_grid,
        &mut oak_grid,
        &mut cafes_left,
        &mut benches_left,
        &mut planters_left,
        &mut stalls_left,
        &mut oaks_left,
        prop_params,
    );
    if planters_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut planter_grid,
            &plaza_anchors,
            planters_left,
            11.0,
            0.05,
            DistrictItemKind::FlowerPlanter,
            false,
            prop_params,
        );
    }
    if benches_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut bench_grid,
            &plaza_anchors,
            benches_left,
            11.0,
            0.05,
            DistrictItemKind::ParkBench,
            false,
            prop_params,
        );
    }
    if cafes_left > 0 {
        place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut cafe_grid,
            &plaza_anchors,
            cafes_left,
            11.0,
            0.05,
            DistrictItemKind::CafeUmbrellaTable,
            false,
            prop_params,
        );
    }
    if stalls_left > 0 {
        place_paired_market_stalls(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut stall_grid,
            &plaza_anchors,
            stalls_left,
            16.0,
            0.06,
            prop_params,
        );
    }
    // Seed slope/crown park oaks on steep N/NW Megalopolis blocks (e.g. Dome shoulder) that
    // cannot fit 22×19 m MegaBlock footprints under strict foundation slope bounds.
    if oaks_left > 0 {
        let crown_params = FootprintParams {
            max_slope_delta_m: 6.0,
            min_normal_y: 0.72,
            ..prop_params
        };
        let before = items.len();
        scatter_avoiding(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut oak_grid,
            &grid,
            15.0,
            ScatterSpec {
                rect: [1340.0, 1620.0, -780.0, -500.0],
                target: oaks_left.min(18),
                attempts: 2500,
                min_spacing_m: 16.0,
                sink_m: TREE_GROUND_SINK_M,
                scale_range: (0.90, 1.18),
                params: crown_params,
            },
            DistrictItemKind::TreeOakPark,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
        oaks_left -= items.len() - before;
    }
    if oaks_left > 0 {
        let added = place_from_anchors(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut oak_grid,
            &plaza_anchors,
            oaks_left,
            15.0,
            TREE_GROUND_SINK_M,
            DistrictItemKind::TreeOakPark,
            false,
            prop_params,
        );
        oaks_left -= added;
    }
    if oaks_left > 0 {
        scatter_avoiding(
            map,
            rng,
            &mut items,
            obb_reg,
            &mut oak_grid,
            &grid,
            16.2,
            ScatterSpec {
                rect: MEGA_SCATTER_RECT_M,
                target: oaks_left,
                attempts: 4000,
                min_spacing_m: 14.0,
                sink_m: TREE_GROUND_SINK_M,
                scale_range: (1.0, 1.0),
                params: prop_params,
            },
            DistrictItemKind::TreeOakPark,
            |r, _, _, _| r.gen_range(0.0..TAU),
        );
    }
    // Reference helper import explicitly so grid rotation stays verified alongside inverse math.
    debug_assert!(rotate_grid_xz(0.0, 0.0, MEGA_GRID_ANGLE_RAD) == [0.0, 0.0]);
    items
}

#[inline]
fn district_rng(salt: u64) -> StdRng {
    StdRng::seed_from_u64(DISTRICT_LAYOUT_SEED.wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15)))
}

/// Collect deterministic level terrace pad specs for all enterable district buildings using the
/// exact same per-district RNG seeds and building placement passes as [`compute_district_layouts`].
pub(crate) fn collect_enterable_building_pads(map: &IslandMap) -> Vec<BuildingPadSpec> {
    let mut obb_reg = WorldObbRegistry::new();
    let mut placements = Vec::with_capacity(640);
    for (salt, builder) in [
        (
            2_u64,
            build_rural_farmland
                as fn(&IslandMap, &mut StdRng, &mut WorldObbRegistry, bool) -> Vec<DistrictItemPlacement>,
        ),
        (3, build_rurban_estates),
        (4, build_suburban_neighborhood),
        (5, build_peri_urban_strip),
        (6, build_urban_city_blocks),
        (7, build_megalopolis_city_blocks),
    ] {
        let mut rng = district_rng(salt);
        placements.extend(builder(map, &mut rng, &mut obb_reg, true));
    }

    let mut pads = Vec::with_capacity(placements.len());
    for p in placements {
        let Some(c) = p.kind.shell_cavity() else {
            continue;
        };
        let (tx, tz) = local_to_world_xz(
            p.x,
            p.z,
            p.yaw_rad,
            0.0,
            (c.depth_m * 0.5 + c.ramp_depth_m) * p.scale,
        );
        let front_toe_gy = sample_terrain_mesh_y(map, tx, tz);
        let center_gy = sample_terrain_mesh_y(map, p.x, p.z);
        let target_y_m = lerp(front_toe_gy, center_gy, 0.30)
            .clamp(center_gy - 2.2, center_gy + 2.2)
            .max(LAND_MIN_HEIGHT_M + 0.4);
        pads.push(BuildingPadSpec {
            x: p.x,
            z: p.z,
            yaw_rad: p.yaw_rad,
            half_w_m: c.width_m * 0.5 * p.scale,
            half_d_m: c.depth_m * 0.5 * p.scale,
            ramp_depth_m: c.ramp_depth_m * p.scale,
            target_y_m,
        });
    }
    pads
}

/// Compute all 7 deterministic static district layouts against the authored `IslandMap`.
pub fn compute_district_layouts(map: &IslandMap) -> DistrictLayouts {
    let mut obb_reg = WorldObbRegistry::new();
    DistrictLayouts {
        frontier_forest: build_frontier_forest(map, &mut district_rng(1), &mut obb_reg),
        rural_farmland: build_rural_farmland(map, &mut district_rng(2), &mut obb_reg, false),
        rurban_estates: build_rurban_estates(map, &mut district_rng(3), &mut obb_reg, false),
        suburban_neighborhood: build_suburban_neighborhood(
            map,
            &mut district_rng(4),
            &mut obb_reg,
            false,
        ),
        peri_urban_strip: build_peri_urban_strip(map, &mut district_rng(5), &mut obb_reg, false),
        urban_city_blocks: build_urban_city_blocks(map, &mut district_rng(6), &mut obb_reg, false),
        megalopolis_city_blocks: build_megalopolis_city_blocks(
            map,
            &mut district_rng(7),
            &mut obb_reg,
            false,
        ),
    }
}

const DISTRICT_TREE_PINE_FOREST_VIS_RANGE_M: f32 = 600.0;
const DISTRICT_TREE_OAK_PARK_VIS_RANGE_M: f32 = 240.0;

fn apply_district_tree_overrides(node: &mut Gd<Node3D>, vis_range_end_m: f32) {
    if let Some(mut mi) = node.try_get_node_as::<MeshInstance3D>("Mesh") {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        mi.set_visibility_range_end(vis_range_end_m);
    }
}

/// Resolve whether a district tree sits inside a [`CatalogAssetId::TreePlanter`] and return
/// `(needs_planter, planter_ground_y, tree_base_y)`.
fn resolve_district_tree_placement(map: &IslandMap, item: &DistrictItemPlacement) -> (bool, f32, f32) {
    if is_natural_tree_ground(map, item.x, item.z) {
        return (false, item.y, item.y);
    }
    let surface_y = sample_terrain_mesh_y(map, item.x, item.z);
    (true, surface_y, surface_y + TREE_PLANTER_TRUNK_SEAT_Y_M)
}

fn instantiate_district_tree(
    root: &mut Gd<Node3D>,
    item: &DistrictItemPlacement,
    prefix: &str,
    catalog: &CatalogLibrary,
    map: &IslandMap,
    asset: CatalogAssetId,
    vis_override_m: Option<f32>,
    companions: &[crate::world::catalog::CompanionOffset],
) -> Result<(), String> {
    let rot = Vector3::new(0.0, item.yaw_rad, 0.0);
    let scale = Vector3::splat(item.scale);
    let (needs_planter, planter_y, tree_y) = resolve_district_tree_placement(map, item);
    if needs_planter {
        let planter = catalog.instantiate_at(
            CatalogAssetId::TreePlanter,
            &format!("{prefix}_Planter"),
            Vector3::new(item.x, planter_y, item.z),
            rot,
            Vector3::ONE,
        )?;
        root.add_child(&planter);
    }
    let tree_pos = Vector3::new(item.x, tree_y, item.z);
    let mut child = catalog.instantiate_at(asset, prefix, tree_pos, rot, scale)?;
    if let Some(vis_m) = vis_override_m {
        apply_district_tree_overrides(&mut child, vis_m);
    }
    root.add_child(&child);
    if !companions.is_empty() {
        catalog.instantiate_companions(root, prefix, tree_pos, item.yaw_rad, item.scale, companions)?;
    }
    Ok(())
}

fn instantiate_district_item(
    root: &mut Gd<Node3D>,
    item: &DistrictItemPlacement,
    prefix: &str,
    catalog: &CatalogLibrary,
    map: &IslandMap,
    buildings: &BuildingFootprintIndex,
) -> Result<(), String> {
    let pos = Vector3::new(item.x, item.y, item.z);
    let rot = Vector3::new(0.0, item.yaw_rad, 0.0);
    let scale = Vector3::splat(item.scale);

    match item.kind {
        DistrictItemKind::TreePineForest => {
            instantiate_district_tree(
                root,
                item,
                prefix,
                catalog,
                map,
                CatalogAssetId::TreePine,
                Some(DISTRICT_TREE_PINE_FOREST_VIS_RANGE_M),
                &[],
            )?;
        }
        DistrictItemKind::TreeOakPark => {
            instantiate_district_tree(
                root,
                item,
                prefix,
                catalog,
                map,
                CatalogAssetId::TreeOak,
                Some(DISTRICT_TREE_OAK_PARK_VIS_RANGE_M),
                &[],
            )?;
        }
        DistrictItemKind::TreeApple => {
            instantiate_district_tree(
                root,
                item,
                prefix,
                catalog,
                map,
                CatalogAssetId::TreeOak,
                None,
                &APPLE_TREE_RECIPE[1..],
            )?;
        }
        DistrictItemKind::NeighborhoodHouseCream
        | DistrictItemKind::NeighborhoodHouseYellow
        | DistrictItemKind::NeighborhoodHouseBlue
        | DistrictItemKind::NeighborhoodHouseMint => {
            let asset = match item.kind {
                DistrictItemKind::NeighborhoodHouseCream => CatalogAssetId::NeighborhoodHouseCream,
                DistrictItemKind::NeighborhoodHouseYellow => {
                    CatalogAssetId::NeighborhoodHouseYellow
                }
                DistrictItemKind::NeighborhoodHouseBlue => CatalogAssetId::NeighborhoodHouseBlue,
                _ => CatalogAssetId::NeighborhoodHouseMint,
            };
            let child = catalog.instantiate_at(asset, prefix, pos, rot, scale)?;
            root.add_child(&child);
            catalog.instantiate_companions(
                root,
                prefix,
                pos,
                item.yaw_rad,
                item.scale,
                NEIGHBORHOOD_HOUSE_COMPANIONS,
            )?;
        }
        DistrictItemKind::FarmSiloShed => {
            let child =
                catalog.instantiate_at(CatalogAssetId::FarmShed, prefix, pos, rot, scale)?;
            root.add_child(&child);
            for off in FARM_SHED_SILO_COMPANIONS {
                let (mut wpos, wyaw, wscale) = compose_anchor_transform(
                    [pos.x, pos.y, pos.z],
                    item.yaw_rad,
                    [item.scale; 3],
                    off.local_pos_m,
                    off.local_yaw_rad,
                    off.local_scale,
                );
                wpos[1] = sample_terrain_mesh_y(map, wpos[0], wpos[2]) - ACCESSORY_GROUND_SINK_M;
                let silo_child = catalog.instantiate_at(
                    off.asset,
                    &format!("{prefix}_{}", off.label),
                    Vector3::new(wpos[0], wpos[1], wpos[2]),
                    Vector3::new(0.0, wyaw, 0.0),
                    Vector3::new(wscale[0], wscale[1], wscale[2]),
                )?;
                root.add_child(&silo_child);
            }
        }
        DistrictItemKind::UrbanMidriseBrick
        | DistrictItemKind::UrbanMidriseCream
        | DistrictItemKind::UrbanMidriseEco
        | DistrictItemKind::MegaBlockArtDeco
        | DistrictItemKind::MegaBlockSlate
        | DistrictItemKind::MegaBlockGlass => {
            let (asset, style) = match item.kind {
                DistrictItemKind::UrbanMidriseBrick => (
                    CatalogAssetId::UrbanMidriseBrick,
                    BusinessBuildingStyle::UrbanMidriseBrick,
                ),
                DistrictItemKind::UrbanMidriseCream => (
                    CatalogAssetId::UrbanMidriseCream,
                    BusinessBuildingStyle::UrbanMidriseCream,
                ),
                DistrictItemKind::UrbanMidriseEco => (
                    CatalogAssetId::UrbanMidriseEco,
                    BusinessBuildingStyle::UrbanMidriseEco,
                ),
                DistrictItemKind::MegaBlockArtDeco => (
                    CatalogAssetId::MegaBlockArtDeco,
                    BusinessBuildingStyle::MegaBlockArtDeco,
                ),
                DistrictItemKind::MegaBlockSlate => (
                    CatalogAssetId::MegaBlockSlate,
                    BusinessBuildingStyle::MegaBlockSlate,
                ),
                _ => (
                    CatalogAssetId::MegaBlockGlass,
                    BusinessBuildingStyle::MegaBlockGlass,
                ),
            };
            let child = catalog.instantiate_at(asset, prefix, pos, rot, scale)?;
            root.add_child(&child);
            let spec = business_building_spec(style);
            catalog.instantiate_exterior_accessories(
                root,
                prefix,
                pos,
                item.yaw_rad,
                &spec,
                map,
                buildings,
            )?;
        }
        DistrictItemKind::CafeUmbrellaTable => {
            catalog.instantiate_companions(
                root,
                prefix,
                pos,
                item.yaw_rad,
                item.scale,
                OUTDOOR_CAFE_TABLE_RECIPE,
            )?;
        }
        DistrictItemKind::MarketStall => {
            catalog.instantiate_companions(
                root,
                prefix,
                pos,
                item.yaw_rad,
                item.scale,
                MARKET_STALL_RECIPE,
            )?;
        }
        DistrictItemKind::HayWagon => {
            catalog.instantiate_companions(
                root,
                prefix,
                pos,
                item.yaw_rad,
                item.scale,
                HAY_WAGON_RECIPE,
            )?;
        }
        DistrictItemKind::LogPile => {
            catalog.instantiate_companions(
                root,
                prefix,
                pos,
                item.yaw_rad,
                item.scale,
                LOG_PILE_RECIPE,
            )?;
        }
        DistrictItemKind::CampfireRing => {
            catalog.instantiate_companions(
                root,
                prefix,
                pos,
                item.yaw_rad,
                item.scale,
                CAMPFIRE_RECIPE,
            )?;
        }
        atomic => {
            let asset = match atomic {
                DistrictItemKind::BoulderGranite => CatalogAssetId::BoulderGranite,
                DistrictItemKind::FarmHedgerow => CatalogAssetId::FarmHedgerow,
                DistrictItemKind::BackyardPool => CatalogAssetId::BackyardPool,
                DistrictItemKind::MarinaFingerPier => CatalogAssetId::MarinaFingerPier,
                DistrictItemKind::SailboatMoored => CatalogAssetId::SailboatMoored,
                DistrictItemKind::StreetLamp => CatalogAssetId::StreetLamp,
                DistrictItemKind::ParkBench => CatalogAssetId::ParkBench,
                DistrictItemKind::PicnicTable => CatalogAssetId::PicnicTable,
                DistrictItemKind::CampTentBlue => CatalogAssetId::CampTentBlue,
                DistrictItemKind::CampTentYellow => CatalogAssetId::CampTentYellow,
                DistrictItemKind::FoodTruck => CatalogAssetId::FoodTruck,
                DistrictItemKind::MailboxPost => CatalogAssetId::MailboxPost,
                DistrictItemKind::FireHydrant => CatalogAssetId::FireHydrant,
                DistrictItemKind::FlowerPlanter => CatalogAssetId::FlowerPlanter,
                DistrictItemKind::TrailSignpost => CatalogAssetId::TrailSignpost,
                DistrictItemKind::NewsstandKiosk => CatalogAssetId::NewsstandKiosk,
                other => {
                    return Err(format!(
                        "Unhandled DistrictItemKind::{other:?} in build_district_scene"
                    ));
                }
            };
            let child = catalog.instantiate_at(asset, prefix, pos, rot, scale)?;
            root.add_child(&child);
        }
    }
    Ok(())
}

/// Build one editor-editable static district `Node3D` populated with standalone `.tscn` catalogue
/// instances, expanding every building shell and composite item into independent sibling instances
/// at exact original world transforms.
pub fn build_district_scene(
    node_name: &str,
    items: &[DistrictItemPlacement],
    catalog: &CatalogLibrary,
    map: &IslandMap,
    buildings: &BuildingFootprintIndex,
) -> Result<Gd<Node3D>, String> {
    let mut root = Node3D::new_alloc();
    root.set_name(node_name);
    for (idx, item) in items.iter().enumerate() {
        let prefix = format!("{}_{:03}", item.kind.node_prefix(), idx + 1);
        if let Err(err) = instantiate_district_item(&mut root, item, &prefix, catalog, map, buildings) {
            root.free();
            return Err(err);
        }
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_kind(items: &[DistrictItemPlacement], pred: impl Fn(DistrictItemKind) -> bool) -> usize {
        items.iter().filter(|it| pred(it.kind)).count()
    }

    struct CoverageReport {
        dry_cells: usize,
        within_60m: usize,
        within_90m: usize,
        max_nearest_m: f32,
        void_samples: Vec<(f32, f32, f32)>,
    }

    fn compute_coverage(map: &IslandMap, district: District, items: &[DistrictItemPlacement]) -> CoverageReport {
        let step_m = 40.0_f32;
        let mut dry_cells = 0usize;
        let mut within_60m = 0usize;
        let mut within_90m = 0usize;
        let mut max_nearest_m = 0.0_f32;
        let mut voids: Vec<(f32, f32, f32)> = Vec::new();
        let mut z = -980.0_f32;
        while z <= 980.0 {
            let mut x = -1920.0_f32;
            while x <= 1980.0 {
                if map.district_at(x, z) == district
                    && map.land_mask(x, z) > LAND_MASK_MIN_DRY
                    && map.height(x, z) > LAND_MIN_HEIGHT_M
                {
                    let (rd, rw, _) = map.river_dist(x, z);
                    let in_river = rd < rw + RIVER_CLEAR_MARGIN_M;
                    let in_pond = near_any_pond(map, x, z, POND_CLEAR_MARGIN_M);
                    let in_landmark = LANDMARKS.iter().any(|sp| {
                        let d = (x - sp.x).hypot(z - sp.z);
                        d < sp.id.building_clear_radius_m() + 6.0
                    });
                    if !in_river && !in_pond && !in_landmark {
                        dry_cells += 1;
                        let nearest = items
                            .iter()
                            .filter(|it| !it.kind.is_water_item())
                            .map(|it| (x - it.x).hypot(z - it.z))
                            .fold(f32::INFINITY, f32::min);
                        if nearest <= 60.0 {
                            within_60m += 1;
                        }
                        if nearest <= 90.0 {
                            within_90m += 1;
                        }
                        if nearest > max_nearest_m {
                            max_nearest_m = nearest;
                        }
                        if nearest > 90.0 {
                            voids.push((nearest, x, z));
                        }
                    }
                }
                x += step_m;
            }
            z += step_m;
        }
        voids.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        voids.truncate(12);
        CoverageReport {
            dry_cells,
            within_60m,
            within_90m,
            max_nearest_m,
            void_samples: voids,
        }
    }

    fn print_district_breakdown(map: &IslandMap, layouts: &DistrictLayouts) {
        let map_pairs: [(&'static str, District, &[DistrictItemPlacement]); 7] = [
            ("frontier_forest", District::Frontier, &layouts.frontier_forest),
            ("rural_farmland", District::Rural, &layouts.rural_farmland),
            ("rurban_estates", District::Rurban, &layouts.rurban_estates),
            ("suburban_neighborhood", District::Suburban, &layouts.suburban_neighborhood),
            ("peri_urban_strip", District::PeriUrban, &layouts.peri_urban_strip),
            ("urban_city_blocks", District::Urban, &layouts.urban_city_blocks),
            ("megalopolis_city_blocks", District::Megalopolis, &layouts.megalopolis_city_blocks),
        ];
        let mut grand = 0usize;
        for (slug, dist, items) in map_pairs {
            grand += items.len();
            let cov = compute_coverage(map, dist, items);
            let p60 = 100.0 * cov.within_60m as f32 / cov.dry_cells.max(1) as f32;
            let p90 = 100.0 * cov.within_90m as f32 / cov.dry_cells.max(1) as f32;
            let mut by_kind: HashMap<&'static str, usize> = HashMap::new();
            for it in items {
                *by_kind.entry(it.kind.node_prefix()).or_default() += 1;
            }
            let mut pairs: Vec<_> = by_kind.into_iter().collect();
            pairs.sort_by_key(|(k, _)| *k);
            let kinds_str = pairs
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "DISTRICT {slug}: total={} | cov60={p60:.1}% cov90={p90:.1}% ({}/{} cells) max_gap={:.1}m",
                items.len(),
                cov.within_90m,
                cov.dry_cells,
                cov.max_nearest_m
            );
            println!("  kinds: {kinds_str}");
            if !cov.void_samples.is_empty() {
                let vs = cov
                    .void_samples
                    .iter()
                    .map(|(d, x, z)| format!("({x:.0},{z:.0}):{d:.0}m"))
                    .collect::<Vec<_>>()
                    .join(" ");
                println!("  top_voids: {vs}");
            }
        }
        println!("GRAND_TOTAL={grand}");
    }

    #[test]
    fn district_layouts_are_deterministic_and_hit_expected_counts() {
        let map = IslandMap::new();
        let a = compute_district_layouts(&map);
        let b = compute_district_layouts(&map);
        assert_eq!(a, b, "compute_district_layouts must be deterministic");
        print_district_breakdown(&map, &a);

        let f_pines = count_kind(&a.frontier_forest, |k| k == DistrictItemKind::TreePineForest);
        let f_boulders = count_kind(&a.frontier_forest, |k| k == DistrictItemKind::BoulderGranite);
        let f_logs = count_kind(&a.frontier_forest, |k| k == DistrictItemKind::LogPile);
        let f_signs = count_kind(&a.frontier_forest, |k| k == DistrictItemKind::TrailSignpost);
        let f_fires = count_kind(&a.frontier_forest, |k| k == DistrictItemKind::CampfireRing);
        let f_tents = count_kind(&a.frontier_forest, |k| {
            matches!(k, DistrictItemKind::CampTentBlue | DistrictItemKind::CampTentYellow)
        });
        assert!((260..=300).contains(&f_pines), "frontier pines={f_pines}");
        assert!((60..=78).contains(&f_boulders), "frontier boulders={f_boulders}");
        assert!((40..=52).contains(&f_logs), "frontier logs={f_logs}");
        assert!((28..=38).contains(&f_signs), "frontier signs={f_signs}");
        assert!((16..=22).contains(&f_fires), "frontier campfires={f_fires}");
        assert!((30..=40).contains(&f_tents), "frontier tents={f_tents}");
        assert!(
            (470..=560).contains(&a.frontier_forest.len()),
            "frontier total={}",
            a.frontier_forest.len()
        );

        let r_hedges = count_kind(&a.rural_farmland, |k| k == DistrictItemKind::FarmHedgerow);
        let r_oaks = count_kind(&a.rural_farmland, |k| k == DistrictItemKind::TreeOakPark);
        let r_apples = count_kind(&a.rural_farmland, |k| k == DistrictItemKind::TreeApple);
        let r_silos = count_kind(&a.rural_farmland, |k| k == DistrictItemKind::FarmSiloShed);
        let r_wagons = count_kind(&a.rural_farmland, |k| k == DistrictItemKind::HayWagon);
        let r_stalls = count_kind(&a.rural_farmland, |k| k == DistrictItemKind::MarketStall);
        let r_mail = count_kind(&a.rural_farmland, |k| k == DistrictItemKind::MailboxPost);
        assert!((70..=90).contains(&r_hedges), "rural hedges={r_hedges}");
        assert!((62..=82).contains(&r_oaks), "rural oaks={r_oaks}");
        assert!((58..=78).contains(&r_apples), "rural apples={r_apples}");
        assert!((18..=26).contains(&r_silos), "rural silos={r_silos}");
        assert!((28..=40).contains(&r_wagons), "rural wagons={r_wagons}");
        assert!((20..=30).contains(&r_stalls), "rural stalls={r_stalls}");
        assert!((24..=34).contains(&r_mail), "rural mail={r_mail}");
        assert!(
            (330..=420).contains(&a.rural_farmland.len()),
            "rural total={}",
            a.rural_farmland.len()
        );

        let ru_trees = count_kind(&a.rurban_estates, |k| {
            matches!(
                k,
                DistrictItemKind::TreeOakPark
                    | DistrictItemKind::TreePineForest
                    | DistrictItemKind::TreeApple
            )
        });
        let ru_houses = count_kind(&a.rurban_estates, DistrictItemKind::is_building);
        assert!((90..=125).contains(&ru_trees), "rurban trees={ru_trees}");
        assert!((44..=62).contains(&ru_houses), "rurban houses={ru_houses}");
        for variant in [
            DistrictItemKind::NeighborhoodHouseCream,
            DistrictItemKind::NeighborhoodHouseYellow,
            DistrictItemKind::NeighborhoodHouseBlue,
            DistrictItemKind::NeighborhoodHouseMint,
        ] {
            assert!(
                count_kind(&a.rurban_estates, |k| k == variant) >= 6,
                "rurban missing balanced house variant {variant:?}"
            );
        }
        assert!(
            (290..=390).contains(&a.rurban_estates.len()),
            "rurban total={}",
            a.rurban_estates.len()
        );

        let s_houses = count_kind(&a.suburban_neighborhood, DistrictItemKind::is_building);
        let s_oaks = count_kind(&a.suburban_neighborhood, |k| k == DistrictItemKind::TreeOakPark);
        let s_pools = count_kind(&a.suburban_neighborhood, |k| k == DistrictItemKind::BackyardPool);
        let s_mail = count_kind(&a.suburban_neighborhood, |k| k == DistrictItemKind::MailboxPost);
        assert!((215..=295).contains(&s_houses), "suburban houses={s_houses}");
        assert!((84..=114).contains(&s_oaks), "suburban oaks={s_oaks}");
        assert!((30..=44).contains(&s_pools), "suburban pools={s_pools}");
        assert!((72..=96).contains(&s_mail), "suburban mail={s_mail}");
        assert!(
            (600..=780).contains(&a.suburban_neighborhood.len()),
            "suburban total={}",
            a.suburban_neighborhood.len()
        );

        let p_trucks = count_kind(&a.peri_urban_strip, |k| k == DistrictItemKind::FoodTruck);
        assert!(p_trucks >= 6, "peri food trucks={p_trucks}");
        assert!(
            (185..=275).contains(&a.peri_urban_strip.len()),
            "peri={}",
            a.peri_urban_strip.len()
        );

        let u_mid = count_kind(&a.urban_city_blocks, DistrictItemKind::is_building);
        let u_piers = count_kind(&a.urban_city_blocks, |k| k == DistrictItemKind::MarinaFingerPier);
        let u_boats = count_kind(&a.urban_city_blocks, |k| k == DistrictItemKind::SailboatMoored);
        assert!((120..=185).contains(&u_mid), "urban midrises={u_mid}");
        assert!((10..=16).contains(&u_piers), "urban piers={u_piers}");
        assert!((10..=16).contains(&u_boats), "urban boats={u_boats}");
        assert!(
            (490..=640).contains(&a.urban_city_blocks.len()),
            "urban total={}",
            a.urban_city_blocks.len()
        );

        let m_blocks = count_kind(&a.megalopolis_city_blocks, DistrictItemKind::is_building);
        let m_nw_blocks = a
            .megalopolis_city_blocks
            .iter()
            .filter(|it| it.kind.is_building() && it.z < -300.0)
            .count();
        let grand_total: usize = a.as_scenes().iter().map(|(_, _, items)| items.len()).sum();
        assert!((155..=220).contains(&m_blocks), "mega blocks={m_blocks}");
        assert!(m_nw_blocks >= 28, "mega NW blocks (z < -300)={m_nw_blocks} expected >= 28");
        assert!(
            (440..=590).contains(&a.megalopolis_city_blocks.len()),
            "mega total={}",
            a.megalopolis_city_blocks.len()
        );

        assert!(
            (2900..=3650).contains(&grand_total),
            "grand_total={grand_total} outside 2900..=3650"
        );

        // Enforce improved spatial coverage (low empty-void ratio) across every district.
        for (slug, dist, items, min_cov60_pct, min_cov90_pct) in [
            ("frontier_forest", District::Frontier, &a.frontier_forest[..], 93.0_f32, 98.5_f32),
            ("rural_farmland", District::Rural, &a.rural_farmland[..], 86.0, 97.0),
            ("rurban_estates", District::Rurban, &a.rurban_estates[..], 92.0, 97.5),
            ("suburban_neighborhood", District::Suburban, &a.suburban_neighborhood[..], 98.0, 99.5),
            ("peri_urban_strip", District::PeriUrban, &a.peri_urban_strip[..], 97.0, 100.0),
            ("urban_city_blocks", District::Urban, &a.urban_city_blocks[..], 90.0, 96.0),
            ("megalopolis_city_blocks", District::Megalopolis, &a.megalopolis_city_blocks[..], 87.0, 97.0),
        ] {
            let cov = compute_coverage(&map, dist, items);
            let p60 = 100.0 * cov.within_60m as f32 / cov.dry_cells.max(1) as f32;
            let p90 = 100.0 * cov.within_90m as f32 / cov.dry_cells.max(1) as f32;
            assert!(
                p60 >= min_cov60_pct,
                "{slug} cov60={p60:.1}% < {min_cov60_pct:.1}%"
            );
            assert!(
                p90 >= min_cov90_pct,
                "{slug} cov90={p90:.1}% < {min_cov90_pct:.1}%"
            );
        }
    }

    #[test]
    fn district_items_respect_dry_water_landmarks_roads_rails_bridges_spires_and_wedge() {
        let map = IslandMap::new();
        let layouts = compute_district_layouts(&map);
        let orchard = LandmarkId::AppleOrchardMarket.spec();
        let lookout = LandmarkId::FireLookout.spec();

        for (slug, _node, items) in layouts.as_scenes() {
            let mut bldg_count = 0usize;
            let mut min_toe_bury = f32::INFINITY;
            let mut max_toe_bury = f32::NEG_INFINITY;
            let mut floor_fails = 0usize;
            for (i, item) in items.iter().enumerate() {
                if let Some(c) = item.kind.shell_cavity() {
                    let he = item.kind.footprint_half_extents();
                    let mut m25 = f32::NEG_INFINITY;
                    let mut m10 = f32::NEG_INFINITY;
                    for_each_rect_terrain_sample(item.x, item.z, item.yaw_rad, [he[0] * item.scale, he[1] * item.scale], 2.5, |px, pz| {
                        m25 = m25.max(sample_terrain_mesh_y(&map, px, pz));
                        true
                    });
                    for_each_rect_terrain_sample(item.x, item.z, item.yaw_rad, [he[0] * item.scale, he[1] * item.scale], 1.0, |px, pz| {
                        m10 = m10.max(sample_terrain_mesh_y(&map, px, pz));
                        true
                    });
                    let fy = item.y + c.floor_y_m * item.scale;
                    if fy < m25 + 0.10 || fy < m10 + 0.10 {
                        floor_fails += 1;
                        if floor_fails <= 5 {
                            println!("  FLOOR_LOW {slug}[{i}] {:?}@({:.1},{:.1}) fy={fy:.3} m25={m25:.3} m10={m10:.3}", item.kind, item.x, item.z);
                        }
                    }
                    let toe_lz = (c.depth_m * 0.5 + c.ramp_depth_m) * item.scale;
                    let hw_door = c.door_w_m * 0.5 * item.scale;
                    let mut toe_min_gy = f32::INFINITY;
                    for lx in [-hw_door, 0.0, hw_door] {
                        let (tx, tz) = local_to_world_xz(item.x, item.z, item.yaw_rad, lx, toe_lz);
                        toe_min_gy = toe_min_gy.min(sample_terrain_mesh_y(&map, tx, tz));
                    }
                    let ramp_toe_y = item.y + c.ramp_bottom_y_m * item.scale;
                    let bury_m = toe_min_gy - ramp_toe_y;
                    bldg_count += 1;
                    min_toe_bury = min_toe_bury.min(bury_m);
                    max_toe_bury = max_toe_bury.max(bury_m);
                    assert!(
                        ramp_toe_y <= toe_min_gy - RAMP_TOE_BURY_MIN_M + 1e-4,
                        "{slug}[{i}] {:?} ramp toe {ramp_toe_y:.3} above toe_min_gy={toe_min_gy:.3} (bury={bury_m:.3}m)",
                        item.kind
                    );
                }
                assert!(item.x.is_finite() && item.y.is_finite() && item.z.is_finite());
                if item.kind.is_water_item() {
                    assert!(
                        !map.is_land(item.x, item.z),
                        "{slug}[{i}] {:?} expected water at ({:.1},{:.1})",
                        item.kind,
                        item.x,
                        item.z
                    );
                    assert!(
                        !near_any_bridge_or_approach(&map, item.x, item.z, 20.0),
                        "{slug}[{i}] water item near bridge"
                    );
                    continue;
                }

                assert!(
                    map.is_land(item.x, item.z) && map.height(item.x, item.z) > LAND_MIN_HEIGHT_M,
                    "{slug}[{i}] {:?} not dry at ({:.1},{:.1}) h={:.2}",
                    item.kind,
                    item.x,
                    item.z,
                    map.height(item.x, item.z)
                );
                let min_hwy_clear = if matches!(
                    item.kind,
                    DistrictItemKind::MegaBlockArtDeco
                    | DistrictItemKind::MegaBlockSlate
                    | DistrictItemKind::MegaBlockGlass
                ) {
                    corridor_profile(RoadCorridorKind::Highway).outer_half_w_m() + 0.35
                } else {
                    HIGHWAY_CLEAR_MARGIN_M - 0.5
                };
                assert!(
                    map.highway_dist(item.x, item.z) >= min_hwy_clear,
                    "{slug}[{i}] too close to highway"
                );
                assert!(
                    map.secondary_road_dist(item.x, item.z) >= SECONDARY_CLEAR_MARGIN_M - 1.0,
                    "{slug}[{i}] too close to secondary/grid road"
                );
                let (outer_clr, outer_kind) = map.road_corridor.query_outer_clearance(item.x, item.z, 2.0);
                assert!(
                    outer_clr >= 0.25,
                    "{slug}[{i}] {:?} inside {outer_kind:?} outer corridor at ({:.1},{:.1}): clr={outer_clr:.2}m",
                    item.kind,
                    item.x,
                    item.z
                );
                if item.kind.is_building() {
                    let ok_ramp = for_each_building_footprint_sample(
                        item.x,
                        item.z,
                        item.yaw_rad,
                        item.kind,
                        item.scale,
                        |px, pz| map.road_corridor.query_outer_clearance(px, pz, 2.0).0 >= 0.35,
                    );
                    assert!(
                        ok_ramp,
                        "{slug}[{i}] {:?} building or front ramp penetrates road/sidewalk at ({:.1},{:.1})",
                        item.kind,
                        item.x,
                        item.z
                    );
                }
                assert!(
                    map.rail_dist(item.x, item.z) >= RAIL_CLEAR_MARGIN_M - 0.5,
                    "{slug}[{i}] too close to rail"
                );
                let (rd, rw, _) = map.river_dist(item.x, item.z);
                assert!(rd >= rw + RIVER_CLEAR_MARGIN_M - 0.5, "{slug}[{i}] too close to river");
                assert!(
                    !near_any_pond(&map, item.x, item.z, POND_CLEAR_MARGIN_M - 0.5),
                    "{slug}[{i}] {:?} too close to pond at ({:.1},{:.1})",
                    item.kind,
                    item.x,
                    item.z
                );
                assert!(
                    !near_any_bridge_or_approach(&map, item.x, item.z, BRIDGE_CLEAR_MARGIN_M - 0.5),
                    "{slug}[{i}] too close to bridge"
                );
                for sp in LANDMARKS.iter() {
                    let museum_extra =
                        if item.kind.is_building() && sp.id == LandmarkId::CityArtMuseum {
                            MUSEUM_BUILDING_EXTRA_CLEAR_M
                        } else {
                            0.0
                        };
                    let min_r = sp.id.building_clear_radius_m() + museum_extra;
                    let d = (item.x - sp.x).hypot(item.z - sp.z);
                    assert!(
                        d >= min_r,
                        "{slug}[{i}] inside {:?} clear radius ({d:.1} < {min_r:.1})",
                        sp.id
                    );
                }

                if slug == "frontier_forest" && item.kind == DistrictItemKind::TreePineForest {
                    let d_los = segment_dist(
                        [orchard.x, orchard.z],
                        [lookout.x, lookout.z],
                        item.x,
                        item.z,
                    );
                    assert!(d_los >= LOOKOUT_LOS_CORRIDOR_M - 0.5, "Frontier pine blocks LOS: {d_los:.1}");
                    let rc_crest = map.ridge_cascade[RIDGE_CASCADE_CREST_IDX];
                    let d_rc = segment_dist([orchard.x, orchard.z], rc_crest, item.x, item.z);
                    assert!(
                        d_rc >= CASCADE_LOS_CORRIDOR_M - 0.5,
                        "Frontier pine blocks cascade crest LOS: {d_rc:.1}"
                    );
                    assert!(
                        !in_main_hoard_den_clearing(item.x, item.z),
                        "Frontier pine blocks MainHoardDen clearing or LOS wedge: ({:.1}, {:.1})",
                        item.x,
                        item.z
                    );
                }

                if slug == "megalopolis_city_blocks" {
                    for &(sx, sz, _, _) in SKYLINE_SPIRES {
                        let d = (item.x - sx).hypot(item.z - sz);
                        assert!(
                            d >= MEGA_TOWER_SPIRE_CLEAR_M - 0.1,
                            "MegaBlock too close to spire: {d:.1} m"
                        );
                    }
                    assert!(
                        !in_museum_bay_sightline_wedge(item.x, item.z),
                        "MegaBlock enters Museum->Dome sightline wedge"
                    );
                }

                if matches!(slug, "urban_city_blocks" | "peri_urban_strip") {
                    assert!(
                        !in_museum_bay_sightline_wedge(item.x, item.z),
                        "{slug}[{i}] enters Museum->Dome sightline wedge"
                    );
                }
            }
            if bldg_count > 0 {
                println!(
                    "DISTRICT_RAMP_TOE {slug}: buildings={bldg_count} min_bury={min_toe_bury:.3}m max_bury={max_toe_bury:.3}m floor_fails={floor_fails}"
                );
                assert_eq!(floor_fails, 0, "{slug} had {floor_fails} buildings failing floor_y >= max_gy + 0.10");
            }
        }
    }

    #[test]
    fn grid_cell_world_xz_inverts_rotate_grid_xz() {
        for (iu, iv, angle, period, phase) in [
            (3, -2, URBAN_GRID_ANGLE_RAD, URBAN_GRID_PERIOD_M, URBAN_GRID_PHASE_M),
            (-4, 5, MEGA_GRID_ANGLE_RAD, MEGA_GRID_PERIOD_M, MEGA_GRID_PHASE_M),
        ] {
            let [x, z] = grid_cell_world_xz(iu, iv, 0.0, 0.0, angle, period, phase);
            let [u, v] = rotate_grid_xz(x, z, angle);
            let expect_u = (iu as f32 + 0.5) * period + phase;
            let expect_v = (iv as f32 + 0.5) * period + phase;
            assert!((u - expect_u).abs() < 1e-3 && (v - expect_v).abs() < 1e-3);
        }
    }

    #[test]
    fn scene_slugs_and_node_names_are_unique() {
        let map = IslandMap::new();
        let layouts = compute_district_layouts(&map);
        let scenes = layouts.as_scenes();
        assert_eq!(scenes.len(), 7);
        let mut slugs = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for (slug, node, _) in scenes {
            assert!(slugs.insert(slug));
            assert!(names.insert(node));
        }
    }

    #[test]
    fn district_building_y_prevents_floor_poke_through_and_skirt_float() {
        for kind in [
            DistrictItemKind::FarmSiloShed,
            DistrictItemKind::NeighborhoodHouseCream,
            DistrictItemKind::UrbanMidriseBrick,
            DistrictItemKind::MegaBlockSlate,
        ] {
            let c = kind.shell_cavity().expect("building must have cavity");
            for slope in [0.0_f32, 0.8, 1.6, 2.2, 3.6, 4.6] {
                let min_gy = 10.0;
                let max_gy = min_gy + slope;
                let y = district_building_y(kind, min_gy, max_gy, 0.0);
                let floor_world_y = y + c.floor_y_m;
                let skirt_bot_world_y = y + c.foundation_bottom_y_m;
                assert!(
                    floor_world_y >= max_gy + DISTRICT_FLOOR_TERRAIN_CLEAR_M - 1e-4,
                    "{kind:?} slope={slope}: floor {floor_world_y:.2} poked by max_gy={max_gy:.2}"
                );
        assert!(
            skirt_bot_world_y <= min_gy - DISTRICT_SKIRT_BURY_MIN_M + 1e-4,
            "{kind:?} slope={slope}: skirt {skirt_bot_world_y:.2} floats above min_gy={min_gy:.2}"
        );
            }
        }
    }

    #[test]
    fn paved_district_trees_get_planters_and_clear_roads_and_doors() {
        use crate::world::catalog::defs::{
            TREE_PLANTER_RIM_W_M, TREE_PLANTER_SKIRT_BOTTOM_M, TREE_PLANTER_TRUNK_SEAT_Y_M,
        };
        let map = IslandMap::new();
        let layouts = compute_district_layouts(&map);
        let planter_half = TREE_PLANTER_RIM_W_M * 0.5;
        let mut planter_count = 0usize;
        let mut mega_planters = 0usize;
        let mut urban_planters = 0usize;

        for (slug, _, items) in layouts.as_scenes() {
            for (i, item) in items.iter().enumerate() {
                if !matches!(
                    item.kind,
                    DistrictItemKind::TreePineForest
                        | DistrictItemKind::TreeOakPark
                        | DistrictItemKind::TreeApple
                ) {
                    continue;
                }
                let (needs_planter, planter_y, tree_y) = resolve_district_tree_placement(&map, item);
                if !needs_planter {
                    continue;
                }
                planter_count += 1;
                if slug == "megalopolis_city_blocks" {
                    mega_planters += 1;
                } else if slug == "urban_city_blocks" {
                    urban_planters += 1;
                }
                assert!(
                    (tree_y - (planter_y + TREE_PLANTER_TRUNK_SEAT_Y_M)).abs() < 1e-4,
                    "{slug}[{i}] tree_y={tree_y} != planter_y + seat"
                );
                // Confirm planter coping rim stays strictly clear of road/sidewalk outer corridor & rails.
                let (sy, cy) = item.yaw_rad.sin_cos();
                for lx in [-planter_half, 0.0, planter_half] {
                    for lz in [-planter_half, 0.0, planter_half] {
                        let wx = item.x + lx * cy + lz * sy;
                        let wz = item.z - lx * sy + lz * cy;
                        let gy = sample_terrain_mesh_y(&map, wx, wz);
                        assert!(
                            planter_y + TREE_PLANTER_SKIRT_BOTTOM_M <= gy,
                            "{slug}[{i}] planter skirt floats at ({wx:.1},{wz:.1}) planter_y={planter_y:.3} gy={gy:.3}"
                        );
                        let (road_clr, road_kind) = map.road_corridor.query_outer_clearance(wx, wz, 1.0);
                        assert!(
                            road_clr >= 0.05,
                            "{slug}[{i}] planter corner clips {road_kind:?} at ({wx:.1},{wz:.1}) clr={road_clr:.2}"
                        );
                    }
                }
            }
        }
        assert!(planter_count >= 40, "expected >= 40 district trees in planters, got {planter_count}");
        assert!(mega_planters >= 20, "expected >= 20 Megalopolis trees in planters, got {mega_planters}");
        assert!(urban_planters >= 10, "expected >= 10 Urban trees in planters, got {urban_planters}");

        // Confirm zero non-building props or tree planters block any enterable building's +Z entry ramp.
        for (slug, _, items) in layouts.as_scenes() {
            let ramps: Vec<(usize, PlacedObb)> = items
                .iter()
                .enumerate()
                .filter_map(|(i, it)| {
                    building_ramp_clear_obb(it.kind, it.x, it.z, it.yaw_rad, it.scale)
                        .map(|obb| (i, obb))
                })
                .collect();
            for (pi, prop) in items.iter().enumerate() {
                if prop.kind.is_building() || prop.kind.is_water_item() {
                    continue;
                }
                let p_obb = PlacedObb::from_item(prop.kind, prop.x, prop.z, prop.yaw_rad, prop.scale);
                for &(bi, ref r_obb) in &ramps {
                    assert!(
                        !p_obb.overlaps(r_obb, 0.0),
                        "{slug}[{pi}] {:?} at ({:.1},{:.1}) blocks building[{bi}] entry ramp",
                        prop.kind,
                        prop.x,
                        prop.z
                    );
                }
            }
        }
    }
}
