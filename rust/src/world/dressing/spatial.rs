//! Footprint-aware spatial validation and exclusion indexing for island natural dressing.
//!
//! Pure-Rust module checking center and perimeter points of rotated, scaled dressing footprints
//! against terrain land mask, roads, cul-de-sacs, rails, stations, turnaround, Urban
//! seawall/boardwalk, rivers, freshwater ponds, bridges, landmarks, `SKYLINE_SPIRES`, parked
//! vehicles, district item OBBs (including building front doors), and hero vista corridors.

use crate::physics::vehicles::{SHOWCASE_ANCHOR_XZ, SHOWCASE_LOT_YAW_RAD};
use crate::world::caves::SECRET_SITES;
use crate::world::districts::{DistrictItemKind, DistrictLayouts, SKYLINE_SPIRES};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::main_hoard_den::{in_main_hoard_den_clearing, in_main_hoard_den_pad};
use crate::world::map::coastline::{channel_center_x, segment_dist, value_noise2};
use crate::world::map::networks::bridge_touchdown_points;
use crate::world::map::{
    District, IslandMap, RAIL_BALLAST_HALF_W_M, RoadCorridorKind, SKYLINE_SPIRE_PLINTH_EXTRA_M,
    SKYLINE_SPIRE_YAW_RAD, ShoreKind,
};
use crate::world::terrain_chunk::in_museum_bay_sightline_wedge;
use std::collections::HashMap;

pub(crate) const BUILDING_GRID_CELL_M: f32 = 32.0;
pub(crate) const TREE_GRID_CELL_M: f32 = 18.0;
pub(crate) const MACRO_GRID_CELL_M: f32 = 28.0;

pub(crate) const GROUND_MIN_LAND_MASK: f32 = 0.06;
pub(crate) const GROUND_MIN_HEIGHT_M: f32 = 0.85;

const SHOWCASE_CLEAR_RADIUS_M: f32 = 42.0;
const SECRET_SITE_CLEAR_PAD_M: f32 = 3.0;
const SECRET_CONE_START_Z_M: f32 = 0.0;
const SECRET_CONE_EXTRA_LEN_M: f32 = 12.0;
const SECRET_CONE_MOUTH_HALF_W_M: f32 = 4.5;
const SECRET_CONE_FAR_HALF_W_M: f32 = 9.0;
const PARKED_VEHICLE_CLEAR_TALL_M: f32 = 7.0;
const PARKED_VEHICLE_CLEAR_LOW_M: f32 = 4.2;

const LOOKOUT_LOS_CORRIDOR_M: f32 = 54.0;
const CASCADE_LOS_CORRIDOR_M: f32 = 46.0;
const RIDGE_CASCADE_CREST_IDX: usize = 8;

// Margins added outside canonical `RoadCorridorIndex::query_outer_clearance` (carriageway + shoulder + curb + sidewalk).
const ROAD_OUTER_CLEAR_TALL_M: f32 = 2.4;
const ROAD_OUTER_CLEAR_LOW_M: f32 = 0.95;
const HIGHWAY_OUTER_CLEAR_TALL_M: f32 = 3.2;
const HIGHWAY_OUTER_CLEAR_LOW_M: f32 = 1.05;
const RAIL_CLEAR_TALL_M: f32 = RAIL_BALLAST_HALF_W_M + 4.8;
const RAIL_CLEAR_LOW_M: f32 = RAIL_BALLAST_HALF_W_M + 2.4;
const BRIDGE_CLEAR_TALL_M: f32 = 15.0;
const BRIDGE_CLEAR_LOW_M: f32 = 11.0;
const POND_CLEAR_TALL_M: f32 = 6.0;
const POND_CLEAR_LOW_M: f32 = 2.5;
/// Matches stepped abutment footing width (`spec.half_width * 2.42`) in `river_bridge_mesh.rs`.
const RIVER_BRIDGE_FOOTING_HALF_W_FACTOR: f32 = 1.22;

const COASTAL_CRAG_MIN_MASK: f32 = -0.14;
const COASTAL_CRAG_MAX_MASK: f32 = 0.14;
const COASTAL_CRAG_CHANNEL_CLEAR_M: f32 = 34.0;

// Mirror canonical terrain.gdshader & grass_maps.rs surface rules for tree planter placement.
const SHOWCASE_LOT_LOCAL_CX_M: f32 = 1.5;
const SHOWCASE_LOT_HX_M: f32 = 22.5;
const SHOWCASE_LOT_HZ_M: f32 = 9.5;
const CULDESAC_APRON_RADIUS_M: f32 = 14.65;
const CULDESAC_POOL_DECK_LOCAL_Z_M: f32 = 19.0;
const CULDESAC_POOL_DECK_HX_M: f32 = 7.4;
const CULDESAC_POOL_DECK_HZ_M: f32 = 5.4;
const URBAN_PARK_NOISE_SCALE: f32 = 0.012;
const URBAN_PARK_NOISE_OFFSET_XZ: [f32; 2] = [3.1, -2.4];
/// Midpoint of `grass_maps.rs` `smoothstep(0.56, 0.78, park_n)` pocket-park grass boost.
const URBAN_PARK_NOISE_MIN: f32 = 0.67;
/// Returns `true` when an Urban `value_noise2` sample clears the pocket-park grass threshold.
/// Note: `coastline::hash2i` currently caps at `< 0.5` due to signed `i32` shift, so live Urban
/// tiles all evaluate as cobblestone (`false`), matching `grass_maps.rs:1025-1026`.
#[inline]
fn urban_park_noise_is_natural(park_n: f32) -> bool {
    park_n >= URBAN_PARK_NOISE_MIN
}
/// Midpoint-plus-feather of `terrain.gdshader` `dome_park` (`80..135 m`) and `grass_maps.rs` (`80..125 m`).
const MEGA_DOME_PARK_NATURAL_R_M: f32 = 115.0;
/// Midpoint of `grass_maps.rs` `MEGA_FORT_PARK_INNER_R_M..OUTER_R_M` (48..80 m).
const MEGA_FORT_PARK_NATURAL_R_M: f32 = 64.0;
/// `LAND_BEACH_MASK_SPAN` in `map_render.rs` (normalizes `land_mask` to `water_sdf`).
const LAND_BEACH_MASK_SPAN: f32 = 0.11;
const MEGA_BLUFF_MAX_WATER_SDF: f32 = 0.62;
const MEGA_BLUFF_MAX_NORMAL_Y: f32 = 0.84;
const SEAWALL_APRON_MAX_HEIGHT_M: f32 = 10.5;
const TREE_ROAD_OUTER_CLEAR_M: f32 = 0.25;
const TREE_RAIL_CLEAR_M: f32 = RAIL_BALLAST_HALF_W_M + 0.5;
const TREE_SEAWALL_CLEAR_M: f32 = 0.5;
const TREE_STATION_CLEAR_M: f32 = 0.5;
const TREE_BRIDGE_CLEAR_M: f32 = 1.0;

/// Paved inner courtyard radius (meters) matching `grass_maps.rs::landmark_clear_spec`.
/// Returns `None` for natural green/dirt landmarks (orchard, barn, ranch, lodge, etc.).
pub fn paved_landmark_plaza_radius_m(id: LandmarkId) -> Option<f32> {
    match id {
        LandmarkId::CityArtMuseum => Some(28.0),
        LandmarkId::FountainSquare => Some(26.0),
        LandmarkId::ClockTowerPlaza => Some(22.0),
        LandmarkId::StripMall => Some(32.0),
        LandmarkId::BoardwalkMarina => Some(26.0),
        LandmarkId::SeafoodMarket => Some(24.0),
        LandmarkId::Aquarium => Some(25.0),
        LandmarkId::CarnivalPier => Some(28.0),
        LandmarkId::FoodTruckPlaza => Some(24.0),
        LandmarkId::ArcadeBazaar => Some(24.0),
        LandmarkId::MetroSkybridgePlaza => Some(26.0),
        LandmarkId::Planetarium => Some(22.0),
        LandmarkId::SuburbanSkatePark => Some(22.0),
        LandmarkId::HistoricFort => Some(28.0),
        LandmarkId::ObservationDome => Some(25.0),
        _ => None,
    }
}

/// True if `(x, z)` lies on a paved landmark courtyard/plaza, `CulDeSacsPools` apron/pool deck,
/// Auto Showcase asphalt lot, or a `SKYLINE_SPIRES` podium plinth.
pub fn is_paved_landmark_plaza(x: f32, z: f32) -> bool {
    for spec in LANDMARKS.iter() {
        if let Some(radius_m) = paved_landmark_plaza_radius_m(spec.id) {
            let dx = x - spec.x;
            let dz = z - spec.z;
            if dx * dx + dz * dz <= radius_m * radius_m {
                return true;
            }
        } else if spec.id == LandmarkId::CulDeSacsPools {
            let dx = x - spec.x;
            let dz = z - spec.z;
            if dx * dx + dz * dz <= CULDESAC_APRON_RADIUS_M * CULDESAC_APRON_RADIUS_M {
                return true;
            }
            let [px, pz] = landmark_local_xz(spec.id, 0.0, CULDESAC_POOL_DECK_LOCAL_Z_M);
            let pool_obb = Obb2 {
                cx: px,
                cz: pz,
                hx: CULDESAC_POOL_DECK_HX_M,
                hz: CULDESAC_POOL_DECK_HZ_M,
                yaw: spec.yaw,
            };
            if pool_obb.contains_point_within(x, z, 0.0) {
                return true;
            }
        }
    }

    let (sy, cy) = SHOWCASE_LOT_YAW_RAD.sin_cos();
    let lot_obb = Obb2 {
        cx: SHOWCASE_ANCHOR_XZ[0] + SHOWCASE_LOT_LOCAL_CX_M * cy,
        cz: SHOWCASE_ANCHOR_XZ[1] - SHOWCASE_LOT_LOCAL_CX_M * sy,
        hx: SHOWCASE_LOT_HX_M,
        hz: SHOWCASE_LOT_HZ_M,
        yaw: SHOWCASE_LOT_YAW_RAD,
    };
    if lot_obb.contains_point_within(x, z, 0.0) {
        return true;
    }

    for &(sx, sz, sw, _) in SKYLINE_SPIRES {
        let half = (sw + SKYLINE_SPIRE_PLINTH_EXTRA_M) * 0.5 + 1.0;
        let spire_obb = Obb2 {
            cx: sx,
            cz: sz,
            hx: half,
            hz: half,
            yaw: SKYLINE_SPIRE_YAW_RAD,
        };
        if spire_obb.contains_point_within(x, z, 0.0) {
            return true;
        }
    }
    false
}

/// Canonical pure-Rust classifier mirroring `terrain.gdshader` and `grass_maps.rs` surface rules.
///
/// Returns `true` when `(x, z)` sits on natural grass, meadow, dirt, Rural parcels, Urban green
/// pocket parks, or Megalopolis park hills (`ObservationDome` / `HistoricFort` hillsides and
/// bluff slopes), so trees stay bare-rooted. Returns `false` for non-grass/non-dirt paved surfaces
/// (Megalopolis concrete tiles, Urban cobblestone plazas, sidewalks, boardwalks, seawall aprons,
/// roads, rails/stations, bridges, and paved landmark courtyards) requiring a `TreePlanter`.
pub fn is_natural_tree_ground(map: &IslandMap, x: f32, z: f32) -> bool {
    let mask = map.land_mask(x, z);
    if mask <= 0.0 {
        return false;
    }
    if is_paved_landmark_plaza(x, z)
        || map.road_corridor.query_outer_clearance(x, z, 0.5).0 < TREE_ROAD_OUTER_CLEAR_M
        || map.rail_dist(x, z) < TREE_RAIL_CLEAR_M
        || map.near_rail_station(x, z, TREE_STATION_CLEAR_M)
        || map.near_urban_seawall_or_boardwalk(x, z, TREE_SEAWALL_CLEAR_M)
        || near_any_bridge_or_approach(map, x, z, TREE_BRIDGE_CLEAR_M)
    {
        return false;
    }

    match map.district_at(x, z) {
        District::Ocean => false,
        District::Frontier
        | District::Rural
        | District::Rurban
        | District::Suburban
        | District::PeriUrban => true,
        District::Urban => {
            let park_n = value_noise2(
                x * URBAN_PARK_NOISE_SCALE + URBAN_PARK_NOISE_OFFSET_XZ[0],
                z * URBAN_PARK_NOISE_SCALE + URBAN_PARK_NOISE_OFFSET_XZ[1],
            );
            urban_park_noise_is_natural(park_n)
        }
        District::Megalopolis => {
            let dome = LandmarkId::ObservationDome.spec();
            if (x - dome.x).hypot(z - dome.z) <= MEGA_DOME_PARK_NATURAL_R_M {
                return true;
            }
            let fort = LandmarkId::HistoricFort.spec();
            if (x - fort.x).hypot(z - fort.z) <= MEGA_FORT_PARK_NATURAL_R_M {
                return true;
            }
            let water_sdf = (mask / LAND_BEACH_MASK_SPAN).clamp(0.0, 1.0);
            let is_seawall_apron = map.height(x, z) < SEAWALL_APRON_MAX_HEIGHT_M
                && map.shore_kind_at(x, z) == ShoreKind::Seawall;
            !is_seawall_apron
                && mask > 0.02
                && water_sdf < MEGA_BLUFF_MAX_WATER_SDF
                && map.normal(x, z)[1] < MEGA_BLUFF_MAX_NORMAL_Y
        }
    }
}

/// Minimal 2D oriented bounding box for fast exact SAT overlap and point containment checks.
#[derive(Debug, Clone, Copy)]
pub struct Obb2 {
    pub cx: f32,
    pub cz: f32,
    pub hx: f32,
    pub hz: f32,
    pub yaw: f32,
}

impl Obb2 {
    /// Orthonormal local `(x_axis, z_axis)` vectors in world XZ.
    #[inline]
    pub fn axes(self) -> ([f32; 2], [f32; 2]) {
        let (s, c) = self.yaw.sin_cos();
        ([c, -s], [s, c])
    }

    /// Transform a local `(lx, lz)` offset into world XZ.
    #[inline]
    pub fn world_pt(self, lx: f32, lz: f32) -> [f32; 2] {
        let (ax, az) = self.axes();
        [
            self.cx + lx * ax[0] + lz * az[0],
            self.cz + lx * ax[1] + lz * az[1],
        ]
    }

    /// True if `(x, z)` lies within this OBB expanded by `pad_m` on both axes.
    #[inline]
    pub fn contains_point_within(self, x: f32, z: f32, pad_m: f32) -> bool {
        let dx = x - self.cx;
        let dz = z - self.cz;
        let (ax, az) = self.axes();
        let lx = (dx * ax[0] + dz * ax[1]).abs();
        let lz = (dx * az[0] + dz * az[1]).abs();
        lx < self.hx + pad_m && lz < self.hz + pad_m
    }

    /// Exact separating-axis overlap test with optional margin `margin_m` added to `self`.
    pub fn overlaps(self, other: Obb2, margin_m: f32) -> bool {
        let a_hx = (self.hx + margin_m).max(0.05);
        let a_hz = (self.hz + margin_m).max(0.05);
        let b_hx = other.hx.max(0.05);
        let b_hz = other.hz.max(0.05);
        let dx = other.cx - self.cx;
        let dz = other.cz - self.cz;
        let max_r = a_hx.hypot(a_hz) + b_hx.hypot(b_hz);
        if dx * dx + dz * dz >= max_r * max_r {
            return false;
        }
        let (ax, az) = self.axes();
        let (bx, bz) = other.axes();
        let dot = |u: [f32; 2], v: [f32; 2]| u[0] * v[0] + u[1] * v[1];
        for axis in [ax, az, bx, bz] {
            let dist = (dx * axis[0] + dz * axis[1]).abs();
            let ra = a_hx * dot(ax, axis).abs() + a_hz * dot(az, axis).abs();
            let rb = b_hx * dot(bx, axis).abs() + b_hz * dot(bz, axis).abs();
            if dist >= ra + rb {
                return false;
            }
        }
        true
    }
}

/// Sample center, 4 corners, and 4 edge midpoints of a rotated, scaled dressing footprint.
pub fn footprint_sample_points(
    x: f32,
    z: f32,
    yaw_rad: f32,
    half_extents_m: [f32; 2],
    scale_xz: f32,
) -> [[f32; 2]; 9] {
    let obb = Obb2 {
        cx: x,
        cz: z,
        hx: half_extents_m[0] * scale_xz,
        hz: half_extents_m[1] * scale_xz,
        yaw: yaw_rad,
    };
    let hx = obb.hx;
    let hz = obb.hz;
    [
        [x, z],
        obb.world_pt(-hx, -hz),
        obb.world_pt(hx, -hz),
        obb.world_pt(hx, hz),
        obb.world_pt(-hx, hz),
        obb.world_pt(0.0, -hz),
        obb.world_pt(0.0, hz),
        obb.world_pt(-hx, 0.0),
        obb.world_pt(hx, 0.0),
    ]
}

/// Lowest terrain elevation across all sample points of a footprint (anchors buried skirts cleanly).
#[inline]
pub fn min_ground_y(map: &IslandMap, samples: &[[f32; 2]]) -> f32 {
    samples
        .iter()
        .map(|&[px, pz]| map.height(px, pz))
        .fold(f32::INFINITY, f32::min)
}

#[inline]
fn landmark_local_xz(id: LandmarkId, lx: f32, lz: f32) -> [f32; 2] {
    let sp = id.spec();
    let (sy, cy) = sp.yaw.sin_cos();
    [sp.x + lx * cy + lz * sy, sp.z - lx * sy + lz * cy]
}

/// Canonical coordinates of all 14 parked/hero vehicles shared by dressing & placement audit.
pub fn parked_vehicle_positions() -> [(&'static str, [f32; 2]); 14] {
    [
        (
            "GolfCart",
            [
                LandmarkId::GolfCourseClubhouse.spec().x + 8.0,
                LandmarkId::GolfCourseClubhouse.spec().z + 14.0,
            ],
        ),
        (
            "NeighborhoodCart",
            [
                LandmarkId::SuburbanSkatePark.spec().x + 16.0,
                LandmarkId::SuburbanSkatePark.spec().z + 18.0,
            ],
        ),
        (
            "FarmTractor",
            [
                LandmarkId::CountryFairground.spec().x + 18.0,
                LandmarkId::CountryFairground.spec().z + 16.0,
            ],
        ),
        (
            "CityMoped",
            [
                LandmarkId::FoodTruckPlaza.spec().x - 14.0,
                LandmarkId::FoodTruckPlaza.spec().z + 16.0,
            ],
        ),
        (
            "BarnPickup",
            landmark_local_xz(LandmarkId::RedBarnWindmill, -10.0, 20.0),
        ),
        (
            "CampgroundCamper",
            landmark_local_xz(LandmarkId::PineRidgeCampground, -6.0, 19.0),
        ),
        (
            "MarinaCamper",
            landmark_local_xz(LandmarkId::BoardwalkMarina, 4.0, -14.0),
        ),
        (
            "StripMallPolice",
            landmark_local_xz(LandmarkId::StripMall, 15.0, 12.5),
        ),
        (
            "StripMallGarbage",
            landmark_local_xz(LandmarkId::StripMall, -17.0, 13.5),
        ),
        (
            "CulDeSacSedan",
            landmark_local_xz(LandmarkId::CulDeSacsPools, -8.5, -4.5),
        ),
        (
            "CulDeSacConvertible",
            landmark_local_xz(LandmarkId::CulDeSacsPools, 8.5, -4.5),
        ),
        (
            "ClockTowerTaxi",
            landmark_local_xz(LandmarkId::ClockTowerPlaza, 0.0, 18.0),
        ),
        (
            "MuseumFireTruck",
            landmark_local_xz(LandmarkId::CityArtMuseum, -18.5, 6.0),
        ),
        (
            "PierIceCream",
            landmark_local_xz(LandmarkId::CarnivalPier, 10.0, 22.0),
        ),
    ]
}

/// Fast spatial-hashed 2D disk grid for O(1) expected spacing checks.
pub(crate) struct SpatialDiskGrid {
    cell_m: f32,
    buckets: HashMap<(i32, i32), Vec<[f32; 3]>>, // [x, z, radius]
}

impl SpatialDiskGrid {
    pub(crate) fn new(cell_m: f32) -> Self {
        Self {
            cell_m,
            buckets: HashMap::new(),
        }
    }

    #[inline]
    fn key(&self, x: f32, z: f32) -> (i32, i32) {
        (
            (x / self.cell_m).floor() as i32,
            (z / self.cell_m).floor() as i32,
        )
    }

    pub(crate) fn insert(&mut self, x: f32, z: f32, radius_m: f32) {
        self.buckets
            .entry(self.key(x, z))
            .or_default()
            .push([x, z, radius_m]);
    }

    pub(crate) fn overlaps(&self, x: f32, z: f32, query_r_m: f32, max_stored_r_m: f32) -> bool {
        let reach = ((query_r_m + max_stored_r_m) / self.cell_m).ceil() as i32;
        let (cx, cz) = self.key(x, z);
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let Some(items) = self.buckets.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for p in items {
                    let min_d = query_r_m + p[2];
                    let rx = x - p[0];
                    let rz = z - p[1];
                    if rx * rx + rz * rz < min_d * min_d {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Combined static exclusion index holding district OBBs (plus building doors), rotated spire plinth OBBs, and vehicles.
pub(crate) struct ExclusionIndex {
    cell_m: f32,
    obb_buckets: HashMap<(i32, i32), Vec<usize>>,
    obbs: Vec<Obb2>,
    door_grid: SpatialDiskGrid,
    vehicle_grid: SpatialDiskGrid,
}

impl ExclusionIndex {
    pub(crate) fn build(districts: &DistrictLayouts) -> Self {
        let mut idx = Self {
            cell_m: BUILDING_GRID_CELL_M,
            obb_buckets: HashMap::new(),
            obbs: Vec::new(),
            door_grid: SpatialDiskGrid::new(BUILDING_GRID_CELL_M),
            vehicle_grid: SpatialDiskGrid::new(BUILDING_GRID_CELL_M),
        };
        for (_, _, items) in districts.as_scenes() {
            for it in items {
                let he = it.kind.footprint_half_extents();
                let obb = Obb2 {
                    cx: it.x,
                    cz: it.z,
                    hx: he[0] * it.scale,
                    hz: he[1] * it.scale,
                    yaw: it.yaw_rad,
                };
                idx.insert_obb(obb);
                if it.kind.is_building() {
                    let door = obb.world_pt(0.0, obb.hz + 2.2);
                    idx.door_grid.insert(door[0], door[1], 3.2);
                }
                if let Some(cavity) = it.kind.shell_cavity() {
                    let ramp_d = cavity.ramp_depth_m * it.scale;
                    let ramp_hw = (cavity.door_w_m + 0.40) * 0.5 * it.scale;
                    let [rcx, rcz] = obb.world_pt(0.0, obb.hz + ramp_d * 0.5);
                    idx.insert_obb(Obb2 {
                        cx: rcx,
                        cz: rcz,
                        hx: ramp_hw,
                        hz: ramp_d * 0.5,
                        yaw: it.yaw_rad,
                    });
                }
                if it.kind == DistrictItemKind::FarmSiloShed {
                    let [scx, scz] = obb.world_pt(5.05 * it.scale, -0.40 * it.scale);
                    let r = 1.85 * it.scale;
                    idx.insert_obb(Obb2 {
                        cx: scx,
                        cz: scz,
                        hx: r,
                        hz: r,
                        yaw: it.yaw_rad,
                    });
                }
            }
        }
        for &(sx, sz, sw, _) in SKYLINE_SPIRES {
            let hs = sw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5 + 1.5;
            idx.insert_obb(Obb2 {
                cx: sx,
                cz: sz,
                hx: hs,
                hz: hs,
                yaw: SKYLINE_SPIRE_YAW_RAD,
            });
        }
        for (_, [vx, vz]) in parked_vehicle_positions() {
            idx.vehicle_grid.insert(vx, vz, 2.5);
        }
        idx
    }

    pub(crate) fn insert_obb(&mut self, obb: Obb2) {
        let id = self.obbs.len();
        self.obbs.push(obb);
        let r = obb.hx.hypot(obb.hz);
        let x0 = ((obb.cx - r) / self.cell_m).floor() as i32;
        let x1 = ((obb.cx + r) / self.cell_m).floor() as i32;
        let z0 = ((obb.cz - r) / self.cell_m).floor() as i32;
        let z1 = ((obb.cz + r) / self.cell_m).floor() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                self.obb_buckets.entry((cx, cz)).or_default().push(id);
            }
        }
    }

    /// True if `obb` overlaps any district item OBB, building front door, spire, or vehicle.
    pub(crate) fn overlaps_obb(&self, obb: Obb2, pad_m: f32, is_tall: bool) -> bool {
        let r = obb.hx.hypot(obb.hz) + pad_m;
        let x0 = ((obb.cx - r) / self.cell_m).floor() as i32;
        let x1 = ((obb.cx + r) / self.cell_m).floor() as i32;
        let z0 = ((obb.cz - r) / self.cell_m).floor() as i32;
        let z1 = ((obb.cz + r) / self.cell_m).floor() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                let Some(ids) = self.obb_buckets.get(&(cx, cz)) else {
                    continue;
                };
                for &id in ids {
                    if self.obbs[id].overlaps(obb, pad_m) {
                        return true;
                    }
                }
            }
        }
        if self.door_grid.overlaps(obb.cx, obb.cz, r * 0.72, 3.2) {
            return true;
        }
        let v_pad = if is_tall {
            PARKED_VEHICLE_CLEAR_TALL_M
        } else {
            PARKED_VEHICLE_CLEAR_LOW_M
        };
        self.vehicle_grid
            .overlaps(obb.cx, obb.cz, obb.hx.max(obb.hz) + v_pad, 2.5)
    }

    /// Lightweight disk check for small foliage (bushes, grass, wildflowers, reeds).
    pub(crate) fn overlaps_disk(&self, x: f32, z: f32, radius_m: f32) -> bool {
        let obb = Obb2 {
            cx: x,
            cz: z,
            hx: radius_m,
            hz: radius_m,
            yaw: 0.0,
        };
        self.overlaps_obb(obb, 0.25, false)
    }

    /// Water/coastal-crag check against district piers/marinas and spires.
    pub(crate) fn overlaps_coastal_obb(&self, obb: Obb2, pad_m: f32) -> bool {
        let r = obb.hx.hypot(obb.hz) + pad_m;
        let x0 = ((obb.cx - r) / self.cell_m).floor() as i32;
        let x1 = ((obb.cx + r) / self.cell_m).floor() as i32;
        let z0 = ((obb.cz - r) / self.cell_m).floor() as i32;
        let z1 = ((obb.cz + r) / self.cell_m).floor() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                let Some(ids) = self.obb_buckets.get(&(cx, cz)) else {
                    continue;
                };
                for &id in ids {
                    if self.obbs[id].overlaps(obb, pad_m) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// True if `(x, z)` lies within `margin_m` of any bay bridge or standalone river bridge deck, abutment, or approach ramp.
pub(crate) fn near_any_bridge_or_approach(map: &IslandMap, x: f32, z: f32, margin_m: f32) -> bool {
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

/// Canonical Rural orchard -> Fire Lookout / twin cascade line-of-sight vista corridor.
pub fn in_rural_vista_corridor(map: &IslandMap, x: f32, z: f32) -> bool {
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
    in_main_hoard_den_clearing(x, z)
}

/// True if `(x, z)` clears all 12 authored cave/secret exterior footprints and `+Z` entrance mouth cones.
pub(crate) fn clears_secret_sites(x: f32, z: f32, extra_m: f32) -> bool {
    let pad = extra_m.max(0.0);
    for spec in SECRET_SITES.iter() {
        let dx = x - spec.x_m;
        let dz = z - spec.z_m;
        let clear_r = spec.exterior_radius_m + SECRET_SITE_CLEAR_PAD_M + pad;
        if dx * dx + dz * dz < clear_r * clear_r {
            return false;
        }
        // Entrance mouth clearance cone extending along local +Z so dressing never blocks cave mouths.
        let (sy, cy) = spec.yaw_rad.sin_cos();
        let lx = dx * cy - dz * sy;
        let lz = dx * sy + dz * cy;
        let cone_len = spec.exterior_radius_m + SECRET_CONE_EXTRA_LEN_M + pad;
        if lz >= SECRET_CONE_START_Z_M && lz <= cone_len {
            let t = (lz / cone_len.max(1.0)).clamp(0.0, 1.0);
            let cone_hw = SECRET_CONE_MOUTH_HALF_W_M
                + (SECRET_CONE_FAR_HALF_W_M - SECRET_CONE_MOUTH_HALF_W_M) * t
                + pad * 0.5;
            if lx.abs() < cone_hw {
                return false;
            }
        }
    }
    true
}

/// True if `(x, z)` clears all 33 landmark footprints, all 12 secret sites, and the vehicle showcase lot.
pub(crate) fn clears_landmarks(x: f32, z: f32, extra_m: f32) -> bool {
    for spec in LANDMARKS.iter() {
        let r = spec.id.building_clear_radius_m() + extra_m;
        let dx = x - spec.x;
        let dz = z - spec.z;
        if dx * dx + dz * dz < r * r {
            return false;
        }
    }
    if !clears_secret_sites(x, z, extra_m) || in_main_hoard_den_pad(x, z) {
        return false;
    }
    let sdx = x - SHOWCASE_ANCHOR_XZ[0];
    let sdz = z - SHOWCASE_ANCHOR_XZ[1];
    let sr = SHOWCASE_CLEAR_RADIUS_M + extra_m.max(0.0) * 0.25;
    sdx * sdx + sdz * sdz >= sr * sr
}

/// True if `(x, z)` lies within any freshwater pond oval expanded by `margin_m`.
#[inline]
pub fn in_any_pond(map: &IslandMap, x: f32, z: f32, margin_m: f32) -> bool {
    for p in &map.ponds {
        let rx = (p.rx_m + margin_m).max(0.5);
        let rz = (p.rz_m + margin_m).max(0.5);
        let dx = (x - p.x) / rx;
        let dz = (z - p.z) / rz;
        if dx * dx + dz * dz < 1.0 {
            return true;
        }
    }
    false
}

/// True if `(x, z)` clears roads, cul-de-sacs, rails, stations, turnaround, seawall, bridges, ponds, and rivers.
pub(crate) fn clears_transport_and_water(
    map: &IslandMap,
    x: f32,
    z: f32,
    is_tall: bool,
    allow_riverbank: bool,
) -> bool {
    let (road_c, hwy_c, rail_c, br_c, st_m, turn_m, sea_m, riv_m, pond_m) = if is_tall {
        (
            ROAD_OUTER_CLEAR_TALL_M,
            HIGHWAY_OUTER_CLEAR_TALL_M,
            RAIL_CLEAR_TALL_M,
            BRIDGE_CLEAR_TALL_M,
            3.5,
            3.5,
            2.5,
            6.5,
            POND_CLEAR_TALL_M,
        )
    } else {
        (
            ROAD_OUTER_CLEAR_LOW_M,
            HIGHWAY_OUTER_CLEAR_LOW_M,
            RAIL_CLEAR_LOW_M,
            BRIDGE_CLEAR_LOW_M,
            2.0,
            2.0,
            1.5,
            2.5,
            POND_CLEAR_LOW_M,
        )
    };
    let (road_clr, road_kind) = map.road_corridor.query_outer_clearance(x, z, hwy_c + 1.0);
    let min_road_clr = match road_kind {
        RoadCorridorKind::Highway | RoadCorridorKind::Turnaround => hwy_c,
        _ => road_c,
    };
    if road_clr < min_road_clr
        || map.rail_dist(x, z) < rail_c
        || map.near_rail_station(x, z, st_m)
        || map.near_north_turnaround(x, z, turn_m)
        || map.near_urban_seawall_or_boardwalk(x, z, sea_m)
        || near_any_bridge_or_approach(map, x, z, br_c)
        || in_any_pond(map, x, z, pond_m)
    {
        return false;
    }
    if !allow_riverbank {
        let (rd, rw, _) = map.river_dist(x, z);
        if rd < rw + riv_m || map.hydrology.in_any_plunge_pool(x, z, riv_m) {
            return false;
        }
    } else if map.hydrology.in_any_plunge_pool(x, z, 1.5) {
        return false;
    }
    true
}

/// Validate every sample point of a land macro dressing footprint and return `(min_ground_y, max_ground_y)` if clear.
#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_land_footprint(
    map: &IslandMap,
    excl: &ExclusionIndex,
    x: f32,
    z: f32,
    yaw_rad: f32,
    half_extents_m: [f32; 2],
    scale_xz: f32,
    is_tall: bool,
    allow_riverbank: bool,
    avoid_rural_los: bool,
    landmark_extra_m: f32,
    obb_pad_m: f32,
) -> Option<(f32, f32)> {
    let samples = footprint_sample_points(x, z, yaw_rad, half_extents_m, scale_xz);
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &[px, pz] in &samples {
        if map.land_mask(px, pz) <= GROUND_MIN_LAND_MASK {
            return None;
        }
        let h = map.height(px, pz);
        if h <= GROUND_MIN_HEIGHT_M + 0.15 {
            return None;
        }
        if is_tall && in_museum_bay_sightline_wedge(px, pz) {
            return None;
        }
        if avoid_rural_los && in_rural_vista_corridor(map, px, pz) {
            return None;
        }
        if !clears_landmarks(px, pz, landmark_extra_m)
            || !clears_transport_and_water(map, px, pz, is_tall, allow_riverbank)
        {
            return None;
        }
        min_y = min_y.min(h);
        max_y = max_y.max(h);
    }
    let obb = Obb2 {
        cx: x,
        cz: z,
        hx: half_extents_m[0] * scale_xz,
        hz: half_extents_m[1] * scale_xz,
        yaw: yaw_rad,
    };
    if excl.overlaps_obb(obb, obb_pad_m, is_tall) {
        return None;
    }
    Some((min_y, max_y))
}

/// Validate a `CoastalCrag` along outer rocky shorelines, headlands, and shallow coves.
pub(crate) fn validate_coastal_crag_footprint(
    map: &IslandMap,
    excl: &ExclusionIndex,
    x: f32,
    z: f32,
    yaw_rad: f32,
    half_extents_m: [f32; 2],
    scale_xz: f32,
) -> Option<f32> {
    let center_mask = map.land_mask(x, z);
    if !(COASTAL_CRAG_MIN_MASK..=COASTAL_CRAG_MAX_MASK).contains(&center_mask) {
        return None;
    }
    let samples = footprint_sample_points(x, z, yaw_rad, half_extents_m, scale_xz);
    let mut min_y = f32::INFINITY;
    for &[px, pz] in &samples {
        if (px - channel_center_x(pz)).abs() < COASTAL_CRAG_CHANNEL_CLEAR_M {
            return None;
        }
        if in_museum_bay_sightline_wedge(px, pz) {
            return None;
        }
        if !clears_landmarks(px, pz, 8.0)
            || near_any_bridge_or_approach(map, px, pz, 24.0)
            || map.near_urban_seawall_or_boardwalk(px, pz, 5.0)
            || in_any_pond(map, px, pz, 2.0)
            || map.hydrology.in_any_plunge_pool(px, pz, 2.0)
            || map.rail_dist(px, pz) < 12.0
            || map.road_corridor.query_outer_clearance(px, pz, 5.0).0 < 3.5
        {
            return None;
        }
        let h = map.height(px, pz);
        min_y = min_y.min(h);
    }
    let obb = Obb2 {
        cx: x,
        cz: z,
        hx: half_extents_m[0] * scale_xz,
        hz: half_extents_m[1] * scale_xz,
        yaw: yaw_rad,
    };
    if excl.overlaps_coastal_obb(obb, 5.5) {
        return None;
    }
    Some(min_y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::districts::compute_district_layouts;

    #[test]
    fn natural_tree_ground_classifies_megalopolis_urban_parks_and_plazas() {
        let map = IslandMap::new();

        // Megalopolis concrete city-block tiles require planters.
        for &(x, z) in &[(1320.0_f32, -260.0_f32), (1420.0, -140.0), (1380.0, 20.0)] {
            if map.district_at(x, z) == District::Megalopolis
                && !is_paved_landmark_plaza(x, z)
                && map.road_corridor.query_outer_clearance(x, z, 0.5).0 >= TREE_ROAD_OUTER_CLEAR_M
                && map.rail_dist(x, z) >= TREE_RAIL_CLEAR_M
            {
                assert!(
                    !is_natural_tree_ground(&map, x, z),
                    "expected Megalopolis concrete tile at ({x}, {z}) to require TreePlanter"
                );
            }
        }

        // Megalopolis park hills outside paved landmark pads stay bare-rooted.
        let dome = LandmarkId::ObservationDome.spec();
        assert!(
            !is_natural_tree_ground(&map, dome.x, dome.z),
            "ObservationDome paved courtyard must require TreePlanter"
        );
        let dome_hill = (0..16)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 16.0;
                (dome.x + a.cos() * 58.0, dome.z + a.sin() * 58.0)
            })
            .find(|&(x, z)| {
                map.district_at(x, z) == District::Megalopolis
                    && map.road_corridor.query_outer_clearance(x, z, 0.5).0
                        >= TREE_ROAD_OUTER_CLEAR_M
                    && map.rail_dist(x, z) >= TREE_RAIL_CLEAR_M
            })
            .expect("expected clear ObservationDome hillside point");
        assert!(
            is_natural_tree_ground(&map, dome_hill.0, dome_hill.1),
            "ObservationDome park hill at {dome_hill:?} should be natural ground"
        );

        let fort = LandmarkId::HistoricFort.spec();
        assert!(
            !is_natural_tree_ground(&map, fort.x, fort.z),
            "HistoricFort paved courtyard must require TreePlanter"
        );
        let fort_hill = (0..16)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 16.0;
                (fort.x + a.cos() * 46.0, fort.z + a.sin() * 46.0)
            })
            .find(|&(x, z)| {
                map.district_at(x, z) == District::Megalopolis
                    && map.road_corridor.query_outer_clearance(x, z, 0.5).0
                        >= TREE_ROAD_OUTER_CLEAR_M
                    && map.rail_dist(x, z) >= TREE_RAIL_CLEAR_M
            })
            .expect("expected clear HistoricFort hillside point");
        assert!(
            is_natural_tree_ground(&map, fort_hill.0, fort_hill.1),
            "HistoricFort park hill at {fort_hill:?} should be natural ground"
        );

        // Scan inland Urban samples to confirm live cobblestone plazas return false.
        // Because `coastline::hash2i` currently returns `[0.0, 0.5)`, `grass_maps.rs`'s pocket-park
        // threshold (`>= 0.56`) is never hit on the live map; verify the threshold helper directly too.
        let mut urban_cobble_count = 0usize;
        let mut z = -780.0_f32;
        while z <= 860.0 {
            let mut x = 460.0_f32;
            while x <= 1280.0 {
                if map.district_at(x, z) == District::Urban
                    && !is_paved_landmark_plaza(x, z)
                    && map.road_corridor.query_outer_clearance(x, z, 0.5).0
                        >= TREE_ROAD_OUTER_CLEAR_M
                    && map.rail_dist(x, z) >= TREE_RAIL_CLEAR_M
                    && !map.near_urban_seawall_or_boardwalk(x, z, TREE_SEAWALL_CLEAR_M)
                    && !map.near_rail_station(x, z, TREE_STATION_CLEAR_M)
                    && !near_any_bridge_or_approach(&map, x, z, TREE_BRIDGE_CLEAR_M)
                {
                    assert!(
                        !is_natural_tree_ground(&map, x, z),
                        "Urban cobblestone at ({x}, {z}) must require TreePlanter"
                    );
                    urban_cobble_count += 1;
                }
                x += 20.0;
            }
            z += 20.0;
        }
        assert!(urban_cobble_count >= 50, "expected >= 50 Urban cobblestone probes, got {urban_cobble_count}");
        assert!(!urban_park_noise_is_natural(0.45), "low Urban park noise must require planter");
        assert!(urban_park_noise_is_natural(0.72), "high Urban park noise must stay bare-rooted");

        // All paved landmark plazas must return false.
        for id in [
            LandmarkId::CityArtMuseum,
            LandmarkId::FountainSquare,
            LandmarkId::ClockTowerPlaza,
            LandmarkId::StripMall,
            LandmarkId::BoardwalkMarina,
            LandmarkId::SeafoodMarket,
            LandmarkId::Aquarium,
            LandmarkId::CarnivalPier,
            LandmarkId::FoodTruckPlaza,
            LandmarkId::ArcadeBazaar,
            LandmarkId::MetroSkybridgePlaza,
            LandmarkId::Planetarium,
            LandmarkId::SuburbanSkatePark,
            LandmarkId::HistoricFort,
            LandmarkId::ObservationDome,
        ] {
            let sp = id.spec();
            assert!(is_paved_landmark_plaza(sp.x, sp.z), "{id:?} plaza center not marked paved");
            assert!(
                !is_natural_tree_ground(&map, sp.x, sp.z),
                "{id:?} plaza center must require TreePlanter"
            );
        }

        // Suburban, Rural, and Frontier grass & dirt sites stay bare-rooted.
        let districts = compute_district_layouts(&map);
        for (label, items) in [
            ("Frontier", &districts.frontier_forest),
            ("Rural", &districts.rural_farmland),
            ("Suburban", &districts.suburban_neighborhood),
        ] {
            let mut natural_trees = 0usize;
            for it in items.iter().filter(|it| {
                matches!(
                    it.kind,
                    DistrictItemKind::TreeOakPark
                        | DistrictItemKind::TreePineForest
                        | DistrictItemKind::TreeApple
                )
            }) {
                if !is_paved_landmark_plaza(it.x, it.z) {
                    assert!(
                        is_natural_tree_ground(&map, it.x, it.z),
                        "{label} tree at ({:.1}, {:.1}) unexpectedly flagged for planter",
                        it.x,
                        it.z
                    );
                    natural_trees += 1;
                }
            }
            assert!(natural_trees >= 40, "expected >= 40 natural {label} trees, got {natural_trees}");
        }

        // Confirm Auto Showcase asphalt lot and CulDeSacsPools apron return false.
        let (sy, cy) = SHOWCASE_LOT_YAW_RAD.sin_cos();
        let lot_x = SHOWCASE_ANCHOR_XZ[0] + SHOWCASE_LOT_LOCAL_CX_M * cy;
        let lot_z = SHOWCASE_ANCHOR_XZ[1] - SHOWCASE_LOT_LOCAL_CX_M * sy;
        assert!(!is_natural_tree_ground(&map, lot_x, lot_z), "Showcase asphalt lot must require planter");
        let cds = LandmarkId::CulDeSacsPools.spec();
        assert!(!is_natural_tree_ground(&map, cds.x, cds.z), "CulDeSacsPools apron must require planter");
    }
}
