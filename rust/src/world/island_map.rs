//! Deterministic 4.0 x 2.2 km master island terrain, districts, water, roads, rail loops, and bridges (Godot-free).

use crate::world::landmarks::{LANDMARKS, LandmarkId};
use std::collections::HashMap;

pub const WORLD_HALF_W: f32 = 2000.0;
pub const WORLD_HALF_D: f32 = 1100.0;
pub const WORLD_W: f32 = 4000.0;
pub const WORLD_D: f32 = 2200.0;
pub const SEA_LEVEL: f32 = 0.0;
/// Width/depth of one streamed terrain chunk in meters (canonical single source for map bucketing & chunk builder).
pub const TERRAIN_CHUNK_SIZE_M: f32 = 160.0;

const RAIL_MAIN_SAMPLE_COUNT: usize = 220;
const RAIL_MEGA_SAMPLE_COUNT: usize = 150;
const RAIL_TIE_MIN_Y_ABOVE_SEA_M: f32 = 1.0;
const RAIL_TIE_Y_OFFSET_M: f32 = 0.14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum District {
    Ocean,
    Frontier,
    Rural,
    Rurban,
    Suburban,
    PeriUrban,
    Urban,
    Megalopolis,
}

impl District {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailLoopId {
    MainLoop = 0,
    MegalopolisLoop = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaterBodyKind {
    None,
    Ocean,
    River,
}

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

#[derive(Debug, Clone, Copy)]
pub struct RailStation {
    pub name: &'static str,
    pub loop_id: RailLoopId,
    pub t: f32,
    pub x: f32,
    pub z: f32,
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

#[derive(Debug, Clone)]
pub struct IslandMap {
    pub river_main: Vec<[f32; 2]>,
    pub river_branch_n: Vec<[f32; 2]>,
    pub river_branch_s: Vec<[f32; 2]>,
    pub waterfall_west: Vec<[f32; 2]>,
    pub waterfall_east: Vec<[f32; 2]>,
    pub highway: Vec<[f32; 2]>,
    pub secondary_roads: Vec<Vec<[f32; 2]>>,
    pub rail_main: Vec<[f32; 2]>,
    pub rail_mega: Vec<[f32; 2]>,
    pub rail_main_len: f32,
    pub rail_mega_len: f32,
    pub bridges: [BridgeSpec; 3],
    pub stations: Vec<RailStation>,
    /// Cached flattened pad elevations for all 27 landmarks indexed by `LandmarkId as usize`.
    pub landmark_pad_heights: [f32; LandmarkId::COUNT],
    /// Pre-bucketed rail tie placements keyed by `(cx, cz)` terrain chunk coordinates.
    pub rail_tie_buckets: HashMap<(i32, i32), Vec<RailTiePlacement>>,
}

impl Default for IslandMap {
    fn default() -> Self {
        Self::new()
    }
}

impl IslandMap {
    pub fn new() -> Self {
        // Branching Frontier headwaters flowing West -> East into Rural main river
        let river_branch_n = vec![
            [-1450.0, -290.0],
            [-1310.0, -180.0],
            [-1160.0, -80.0],
            [-980.0, 20.0],
            [-840.0, 120.0],
        ];
        let river_branch_s = vec![
            [-1580.0, 190.0],
            [-1400.0, 140.0],
            [-1210.0, 110.0],
            [-1020.0, 130.0],
            [-840.0, 120.0],
        ];
        // Main river winding through Rural -> Covered Bridge -> Kayak -> South Coast Mouth
        let river_main = vec![
            [-840.0, 120.0],
            [-690.0, 150.0],
            [-530.0, 195.0],
            [-410.0, 285.0],
            [-335.0, 410.0],
            [-320.0, 520.0], // Covered Bridge crossing!
            [-300.0, 650.0],
            [-275.0, 790.0],
            [-245.0, 960.0],
        ];
        // Twin southern Frontier waterfall streams
        let waterfall_west = vec![
            [-1460.0, 340.0],
            [-1490.0, 470.0],
            [-1500.0, 600.0],
            [-1500.0, 740.0],
        ];
        let waterfall_east = vec![
            [-1290.0, 380.0],
            [-1330.0, 500.0],
            [-1340.0, 620.0],
            [-1340.0, 760.0],
        ];

        // Orange Main Highway / Arterial Spine spanning West to Megalopolis
        let highway = vec![
            [-1020.0, -240.0], // Wilderness Lodge
            [-950.0, -50.0],
            [-890.0, 210.0],
            [-790.0, 440.0],
            [-630.0, 540.0],   // Near Equestrian Ranch
            [-450.0, 545.0],
            [-320.0, 520.0],   // Covered Bridge
            [-150.0, 535.0],
            [60.0, 560.0],
            [260.0, 595.0],    // Strip Mall southern edge
            [470.0, 540.0],
            [590.0, 380.0],    // Peri-Urban curve
            [660.0, 140.0],
            [700.0, -110.0],
            [760.0, -270.0],   // Planetarium approach
            [980.0, -340.0],   // Northern Highway Bridge west abutment
            [1420.0, -490.0],  // Northern Highway Bridge east abutment
            [1560.0, -430.0],
            [1640.0, -250.0],
            [1680.0, -50.0],
            [1660.0, 190.0],
        ];

        // Secondary connector roads & scenic trails
        let secondary_roads = vec![
            // Frontier trail loop
            vec![
                [-1460.0, -520.0],
                [-1280.0, -410.0],
                [-1020.0, -240.0],
                [-910.0, -430.0],
                [-860.0, -580.0],
            ],
            // Frontier west slope to mine & falls
            vec![
                [-1460.0, -520.0],
                [-1590.0, -240.0],
                [-1680.0, 40.0],
                [-1560.0, 390.0],
                [-1420.0, 650.0],
            ],
            // Rural central connector
            vec![
                [-860.0, -580.0],
                [-680.0, -390.0],
                [-400.0, -220.0],
                [-560.0, -10.0],
                [-630.0, 470.0],
            ],
            // Rural north to Botanical Garden
            vec![
                [-400.0, -220.0],
                [-290.0, -440.0],
                [-160.0, -640.0],
                [80.0, -620.0],
            ],
            // Rural kayak spur
            vec![
                [-630.0, 470.0],
                [-510.0, 610.0],
                [-420.0, 690.0],
            ],
            // Suburban internal arterial spine
            vec![
                [170.0, -560.0],
                [170.0, -260.0],
                [210.0, -80.0],
                [310.0, -80.0],
                [310.0, 220.0],
                [260.0, 540.0],
            ],
            // Rurban connector through Amphitheater & Golf
            vec![
                [-160.0, -640.0],
                [-160.0, -160.0],
                [-150.0, 340.0],
                [-150.0, 535.0],
            ],
            // Urban bayfront boulevard
            vec![
                [830.0, -260.0],
                [830.0, 20.0],
                [820.0, 180.0],
                [960.0, 190.0],
                [1130.0, 290.0],
            ],
            // Urban south boulevard to Clock Tower, Marina, Seafood
            vec![
                [820.0, 180.0],
                [890.0, 460.0],
                [800.0, 720.0],
            ],
            vec![
                [890.0, 460.0],
                [1060.0, 560.0],
                [1130.0, 290.0],
            ],
            // Megalopolis connectors
            vec![
                [1430.0, -680.0],
                [1560.0, -560.0],
                [1730.0, -520.0],
                [1790.0, -290.0],
                [1810.0, -50.0],
                [1740.0, 200.0],
                [1640.0, 390.0],
            ],
        ];

        // Main closed dark rail loop (Rurban -> Suburban -> Urban seam)
        let mut rail_main = Vec::with_capacity(48);
        let cx = 250.0_f32;
        let cz = 10.0_f32;
        let rx = 450.0_f32;
        let rz = 570.0_f32;
        for i in 0..48 {
            let a = (i as f32 / 48.0) * std::f32::consts::TAU;
            // Subtle organic shaping matching the master map ellipse hugging Rurban & Peri-Urban
            let x = cx + a.cos() * rx + (a * 2.0).sin() * 20.0;
            let z = cz + a.sin() * rz - (a.cos() * 25.0);
            rail_main.push([x, z]);
        }

        // Megalopolis perimeter rail loop
        let mut rail_mega = Vec::with_capacity(36);
        let mcx = 1615.0_f32;
        let mcz = -90.0_f32;
        let mrx = 235.0_f32;
        let mrz = 435.0_f32;
        for i in 0..36 {
            let a = (i as f32 / 36.0) * std::f32::consts::TAU;
            let x = mcx + a.cos() * mrx;
            let z = mcz + a.sin() * mrz;
            rail_mega.push([x, z]);
        }

        let rail_main_len = closed_polyline_len(&rail_main);
        let rail_mega_len = closed_polyline_len(&rail_mega);

        let bridges = [
            BridgeSpec {
                name: "Northern Highway Bridge",
                start: [980.0, -340.0],
                end: [1420.0, -490.0],
                deck_height: 15.5,
                arch_extra: 5.5,
                half_width: 9.5,
                has_suspension_towers: false,
            },
            BridgeSpec {
                name: "Central Suspension Bridge",
                start: [1120.0, 150.0],
                end: [1480.0, 10.0],
                deck_height: 17.5,
                arch_extra: 6.0,
                half_width: 10.5,
                has_suspension_towers: true,
            },
            BridgeSpec {
                name: "Southern Coastal Crossing",
                start: [1215.0, 380.0],
                end: [1545.0, 290.0],
                deck_height: 12.0,
                arch_extra: 3.5,
                half_width: 8.5,
                has_suspension_towers: false,
            },
        ];

        let station_defs = [
            ("Rurban North (Botanical)", RailLoopId::MainLoop, 0.72),
            ("Amphitheater Crossing", RailLoopId::MainLoop, 0.56),
            ("Golf Course Station", RailLoopId::MainLoop, 0.42),
            ("Strip Mall South", RailLoopId::MainLoop, 0.25),
            ("Peri-Urban Art Museum", RailLoopId::MainLoop, 0.05),
            ("Planetarium Junction", RailLoopId::MainLoop, 0.88),
            ("Lighthouse Terminal", RailLoopId::MegalopolisLoop, 0.70),
            ("Observation Dome Stop", RailLoopId::MegalopolisLoop, 0.90),
            ("Star Fort Overlook", RailLoopId::MegalopolisLoop, 0.06),
            ("Carnival Pier Express", RailLoopId::MegalopolisLoop, 0.27),
        ];

        let mut map = Self {
            river_main,
            river_branch_n,
            river_branch_s,
            waterfall_west,
            waterfall_east,
            highway,
            secondary_roads,
            rail_main,
            rail_mega,
            rail_main_len,
            rail_mega_len,
            bridges,
            stations: Vec::with_capacity(station_defs.len()),
            landmark_pad_heights: [0.0; LandmarkId::COUNT],
            rail_tie_buckets: HashMap::new(),
        };

        for (i, spec) in LANDMARKS.iter().enumerate() {
            if i < LandmarkId::COUNT {
                map.landmark_pad_heights[i] = map.raw_height(spec.x, spec.z).max(4.5);
            }
        }

        for (name, loop_id, t) in station_defs {
            let (p, _) = map.sample_rail_loop(loop_id, t);
            map.stations.push(RailStation {
                name,
                loop_id,
                t,
                x: p[0],
                z: p[1],
            });
        }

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
                let u = t * n as f32;
                let i0 = (u.floor() as usize) % n;
                let i1 = (i0 + 1) % n;
                let f = u - u.floor();
                let p0 = loop_pts[i0];
                let p1 = loop_pts[i1];
                let rx = p0[0] + (p1[0] - p0[0]) * f;
                let rz = p0[1] + (p1[1] - p0[1]) * f;
                let dx = p1[0] - p0[0];
                let dz = p1[1] - p0[1];
                let yaw_rad = dx.atan2(dz);
                let ry = self.height(rx, rz).max(SEA_LEVEL + RAIL_TIE_MIN_Y_ABOVE_SEA_M)
                    + RAIL_TIE_Y_OFFSET_M;
                let key = (
                    (rx / TERRAIN_CHUNK_SIZE_M).floor() as i32,
                    (rz / TERRAIN_CHUNK_SIZE_M).floor() as i32,
                );
                buckets.entry(key).or_default().push(RailTiePlacement {
                    x: rx,
                    y: ry,
                    z: rz,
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
        // Flows slightly NW -> SE so Planetarium/Museum/Aquarium sit cleanly west,
        // and Lighthouse/Dome/Fort/Carnival sit cleanly east.
        let t = (z + 800.0) / 1600.0;
        1040.0 + t * 380.0 + (z * 0.0028).sin() * 48.0
    }

    /// Half-width of the bay channel separating Urban and Megalopolis.
    #[inline]
    pub fn channel_half_width(z: f32) -> f32 {
        let base = 112.0;
        let widen = ((z.abs() - 400.0).max(0.0) / 450.0).powi(2) * 55.0;
        base + widen
    }

    /// Signed distance-like island land mask (> 0 = land, < 0 = ocean/bay).
    pub fn land_mask(&self, x: f32, z: f32) -> f32 {
        // Main western+central island ellipse covering Frontier..Urban
        let mc_x = -340.0;
        let mc_z = 30.0;
        let nx = (x - mc_x) / 1560.0;
        let nz = (z - mc_z) / 890.0;
        let wobble = fbm2(x * 0.0021 + 11.3, z * 0.0021 - 5.7, 3) * 0.16;
        let mut main_land = 1.0 - (nx * nx + nz * nz).sqrt() + wobble;

        // North Bay carve around Botanical Garden / north Rural coast
        let nb_dx = (x + 280.0) / 360.0;
        let nb_dz = (z + 940.0) / 280.0;
        let north_bay = (nb_dx * nb_dx + nb_dz * nb_dz).sqrt();
        if north_bay < 1.0 {
            main_land -= (1.0 - north_bay) * 0.85;
        }

        // SW Waterfall cove carve so Scenic Falls drops into the coastal bay
        let sw_dx = (x + 1440.0) / 260.0;
        let sw_dz = (z - 900.0) / 230.0;
        let sw_cove = (sw_dx * sw_dx + sw_dz * sw_dz).sqrt();
        if sw_cove < 1.0 {
            main_land -= (1.0 - sw_cove) * 0.9;
        }

        // Cut west side of Bay Channel cleanly
        let ch_x = Self::channel_center_x(z);
        let ch_hw = Self::channel_half_width(z);
        if x > ch_x - ch_hw - 120.0 {
            let edge = ((ch_x - ch_hw) - x) / 180.0;
            main_land = main_land.min(edge);
        }

        // East bulge for Urban south pier / Seafood / Marina / Aquarium
        let ub_dx = (x - 940.0) / 380.0;
        let ub_dz = (z - 420.0) / 480.0;
        let urban_bulge = 1.0 - (ub_dx * ub_dx + ub_dz * ub_dz).sqrt();
        let urban_side = urban_bulge.min(((ch_x - ch_hw) - x) / 150.0);
        main_land = main_land.max(urban_side);

        // Megalopolis peninsula (east of bay channel)
        let px = (x - 1615.0) / 340.0;
        let pz = (z + 90.0) / 720.0;
        let pwobble = fbm2(x * 0.003 + 3.1, z * 0.003 + 7.4, 2) * 0.09;
        let mut mega_land = 1.0 - (px * px + pz * pz).sqrt() + pwobble;

        // Slight star headland bulge for Historic Fort at (1810, -50)
        let fdx = (x - 1810.0) / 160.0;
        let fdz = (z + 50.0) / 150.0;
        mega_land = mega_land.max(1.0 - (fdx * fdx + fdz * fdz).sqrt());

        // Lighthouse northern tip bulge
        let ldx = (x - 1440.0) / 190.0;
        let ldz = (z + 670.0) / 170.0;
        mega_land = mega_land.max(1.0 - (ldx * ldx + ldz * ldz).sqrt());

        // Carnival Pier southern bulge
        let cdx = (x - 1640.0) / 190.0;
        let cdz = (z - 390.0) / 190.0;
        mega_land = mega_land.max(1.0 - (cdx * cdx + cdz * cdz).sqrt());

        // Cut east side of Bay Channel cleanly
        if x < ch_x + ch_hw + 120.0 {
            let edge = (x - (ch_x + ch_hw)) / 150.0;
            mega_land = mega_land.min(edge);
        }

        // Ensure strict border ocean margin
        let border = (WORLD_HALF_W - 70.0 - x.abs()).min(WORLD_HALF_D - 60.0 - z.abs()) / 120.0;
        main_land.max(mega_land).min(border)
    }

    pub fn is_land(&self, x: f32, z: f32) -> bool {
        self.land_mask(x, z) > 0.0
    }

    /// Distance to nearest river centerline, nominal half-width, and whether it is `river_main`.
    pub fn river_dist(&self, x: f32, z: f32) -> (f32, f32, bool) {
        let mut best_d_sq = polyline_dist_sq(&self.river_main, x, z, false);
        let mut best_w = 22.0;
        let mut is_main = true;

        let d_bn_sq = polyline_dist_sq(&self.river_branch_n, x, z, false);
        if d_bn_sq < best_d_sq {
            best_d_sq = d_bn_sq;
            best_w = 10.0;
            is_main = false;
        }
        let d_bs_sq = polyline_dist_sq(&self.river_branch_s, x, z, false);
        if d_bs_sq < best_d_sq {
            best_d_sq = d_bs_sq;
            best_w = 10.0;
            is_main = false;
        }
        let d_wfw_sq = polyline_dist_sq(&self.waterfall_west, x, z, false);
        if d_wfw_sq < best_d_sq {
            best_d_sq = d_wfw_sq;
            best_w = 9.0;
            is_main = false;
        }
        let d_wfe_sq = polyline_dist_sq(&self.waterfall_east, x, z, false);
        if d_wfe_sq < best_d_sq {
            best_d_sq = d_wfe_sq;
            best_w = 9.0;
            is_main = false;
        }
        (best_d_sq.sqrt(), best_w, is_main)
    }

    pub fn water_kind_at(&self, x: f32, z: f32) -> WaterBodyKind {
        if !self.is_land(x, z) {
            return WaterBodyKind::Ocean;
        }
        let (rd, rw, _) = self.river_dist(x, z);
        if rd < rw {
            return WaterBodyKind::River;
        }
        WaterBodyKind::None
    }

    pub fn highway_dist(&self, x: f32, z: f32) -> f32 {
        polyline_dist(&self.highway, x, z, false)
    }

    pub fn secondary_road_dist(&self, x: f32, z: f32) -> f32 {
        let mut best_sq = f32::MAX;
        for road in &self.secondary_roads {
            let d_sq = polyline_dist_sq(road, x, z, false);
            if d_sq < best_sq {
                best_sq = d_sq;
            }
        }
        best_sq.sqrt()
    }

    pub fn rail_dist(&self, x: f32, z: f32) -> f32 {
        let d1_sq = polyline_dist_sq(&self.rail_main, x, z, true);
        let d2_sq = polyline_dist_sq(&self.rail_mega, x, z, true);
        d1_sq.min(d2_sq).sqrt()
    }

    pub fn district_at(&self, x: f32, z: f32) -> District {
        if !self.is_land(x, z) {
            return District::Ocean;
        }
        let ch_x = Self::channel_center_x(z);
        if x > ch_x {
            return District::Megalopolis;
        }

        // Elliptical distance to Suburban center (250, 10) for smooth concentric belt matching the map
        let sx = (x - 250.0) / 450.0;
        let sz = (z - 10.0) / 570.0;
        let sr = (sx * sx + sz * sz).sqrt();

        // Subtle organic boundary jitter
        let jitter = fbm2(x * 0.0025 + 4.2, z * 0.0025 - 1.9, 2) * 0.06;

        // West Frontier / Rural seam around X ≈ -790 curving slightly east in north
        let frontier_x = -790.0 + (z * 0.0014).sin() * 40.0 + jitter * 450.0;
        if x < frontier_x {
            return District::Frontier;
        }

        // Rurban curved belt hugging the western arc of the rail loop (including Botanical Garden north coast)
        if x < 45.0 && ((sr >= 0.72 && sr <= 1.24) || (x >= -240.0 && z < -450.0 && sr <= 1.56)) {
            return District::Rurban;
        }

        // Suburban inside the rail loop
        if sr < 0.99 && x >= -100.0 && x <= 575.0 {
            return District::Suburban;
        }

        // Peri-Urban narrow arterial buffer hugging eastern rail seam & highway curve
        if x >= 470.0 && x <= 685.0 && sr >= 0.80 && sr <= 1.32 && z > -640.0 && z < 720.0 {
            return District::PeriUrban;
        }

        // Urban eastern bayfront grid
        if x >= 600.0 {
            return District::Urban;
        }

        // Remaining west-central patchwork land is Rural
        if x < -100.0 {
            District::Rural
        } else {
            District::Suburban
        }
    }

    /// Terrain surface height at (x, z) in meters (sea level = 0.0).
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let mask = self.land_mask(x, z);
        let mut h = self.raw_height_with_mask(x, z, mask);

        // Smoothly flatten pads around all 27 hero landmarks using cached pad heights and dist_sq cull.
        for (i, spec) in LANDMARKS.iter().enumerate() {
            let outer = spec.flatten_radius + 28.0;
            let dx = x - spec.x;
            let dz = z - spec.z;
            let dist_sq = dx * dx + dz * dz;
            if dist_sq < outer * outer {
                let dist = dist_sq.sqrt();
                let target_h = self.landmark_pad_heights[i];
                let t = smoothstep(outer, spec.flatten_radius * 0.82, dist);
                h = lerp(h, target_h, t);
            }
        }

        // Slightly carve river channels below adjacent banks (while staying above ocean in uplands).
        if mask > 0.05 {
            let (rd, rw, is_main) = self.river_dist(x, z);
            if rd < rw + 14.0 {
                // Keep Covered Bridge deck cleanly above river
                let carve_t = smoothstep(rw + 14.0, rw * 0.55, rd);
                let bed_depth = if is_main { 3.2 } else { 2.0 };
                let bank_floor = if is_main { -1.4 } else { h - 2.4 };
                h = lerp(h, (h - bed_depth).max(bank_floor), carve_t);
            }
        }

        h
    }

    fn raw_height(&self, x: f32, z: f32) -> f32 {
        let mask = self.land_mask(x, z);
        self.raw_height_with_mask(x, z, mask)
    }

    /// Unflattened terrain elevation computed from a pre-evaluated `land_mask(x, z)` value.
    pub fn raw_height_with_mask(&self, x: f32, z: f32, mask: f32) -> f32 {
        if mask <= 0.0 {
            return (mask * 18.0).clamp(-16.0, -0.6);
        }

        // Shoreline ramp-up from 0m to flat ground
        let shore_ramp = smoothstep(0.0, 0.14, mask);

        // Frontier mountainous elevation contours (west of X = -780)
        let frontier_t = smoothstep(-700.0, -1120.0, x);
        let mtn_base = 8.0 + frontier_t * 58.0;
        let ridge = ridged_fbm(x * 0.0024 + 2.1, z * 0.0024 - 1.4, 4);
        let peak_nw = (1.0 - (((x + 1460.0) / 480.0).powi(2) + ((z + 520.0) / 400.0).powi(2)).sqrt()).max(0.0);
        let peak_w = (1.0 - (((x + 1600.0) / 380.0).powi(2) + ((z - 40.0) / 420.0).powi(2)).sqrt()).max(0.0);
        let frontier_h = mtn_base + ridge * 46.0 * frontier_t + peak_nw * 46.0 + peak_w * 20.0;

        // Gentle rolling meadow / urban grades elsewhere
        let gentle = 5.6 + fbm2(x * 0.0028, z * 0.0028, 3) * 4.2;
        let urban_lift = if x > 620.0 { 1.4 } else { 0.0 };
        let mega_lift = if x > Self::channel_center_x(z) { 2.4 } else { 0.0 };

        let h_land = lerp(gentle + urban_lift + mega_lift, frontier_h, frontier_t);

        // Keep Scenic Falls viewpoint cliff high (~28m) dropping abruptly at SW cove
        h_land * shore_ramp + (1.0 - shore_ramp) * 0.4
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

    /// Stylized vertex color for terrain chunks & the master map texture.
    pub fn terrain_color(&self, x: f32, z: f32, include_map_overlays: bool) -> [f32; 3] {
        let mask = self.land_mask(x, z);
        if mask <= 0.0 {
            let depth = (-mask).clamp(0.0, 1.0);
            return lerp_rgb([0.28, 0.72, 0.84], [0.08, 0.36, 0.62], depth);
        }

        let h = self.height(x, z);
        let n = self.normal(x, z);
        let slope = 1.0 - n[1].clamp(0.0, 1.0);

        // Beach shoreline band
        if mask < 0.045 || h < 1.9 {
            return [0.90, 0.84, 0.66];
        }

        let dist = self.district_at(x, z);
        let mut col = match dist {
            District::Ocean => [0.22, 0.58, 0.78],
            District::Frontier => {
                // Contour bands + rocky cliffs + faint PLSS 200m section grid
                let elev_t = ((h - 8.0) / 115.0).clamp(0.0, 1.0);
                let mut c = lerp_rgb([0.44, 0.66, 0.36], [0.64, 0.73, 0.54], elev_t);
                if include_map_overlays {
                    // Contour lines every 12m
                    let frac = (h / 12.0).fract();
                    if frac < 0.08 {
                        c = lerp_rgb(c, [0.30, 0.44, 0.28], 0.35);
                    }
                }
                if slope > 0.22 || h > 95.0 {
                    let rt = ((slope - 0.16) * 3.2).max((h - 90.0) / 40.0).clamp(0.0, 1.0);
                    c = lerp_rgb(c, [0.58, 0.56, 0.52], rt);
                }
                // Faint PLSS section grid every 200m
                let gx = (x.rem_euclid(200.0)).min(200.0 - x.rem_euclid(200.0));
                let gz = (z.rem_euclid(200.0)).min(200.0 - z.rem_euclid(200.0));
                if gx < 2.8 || gz < 2.8 {
                    c = lerp_rgb(c, [0.34, 0.44, 0.30], 0.32);
                }
                c
            }
            District::Rural => {
                // Patchwork crop fields (wheat, bright clover, hay gold, tilled earth)
                let fx = (x / 110.0).floor() as i32;
                let fz = (z / 95.0).floor() as i32;
                let cell = hash2i(fx, fz);
                let field_col = if cell < 0.30 {
                    [0.86, 0.78, 0.39] // wheat gold
                } else if cell < 0.58 {
                    [0.61, 0.77, 0.38] // fresh pasture
                } else if cell < 0.80 {
                    [0.77, 0.81, 0.44] // hay clover
                } else {
                    [0.67, 0.58, 0.40] // tilled soil
                };
                // Plow stripe pattern
                let stripe = ((x * 0.16 + z * 0.08).sin() * 0.5 + 0.5) * 0.06;
                let bx = x.rem_euclid(110.0).min(110.0 - x.rem_euclid(110.0));
                let bz = z.rem_euclid(95.0).min(95.0 - z.rem_euclid(95.0));
                if bx < 2.5 || bz < 2.5 {
                    [0.48, 0.60, 0.32]
                } else {
                    [
                        (field_col[0] + stripe).min(1.0),
                        (field_col[1] + stripe).min(1.0),
                        field_col[2],
                    ]
                }
            }
            District::Rurban => {
                let n2 = fbm2(x * 0.01, z * 0.01, 2);
                lerp_rgb([0.52, 0.74, 0.40], [0.70, 0.80, 0.48], n2)
            }
            District::Suburban => {
                // Manicured lawns with soft curved cul-de-sac street hints
                let rx = (x - 250.0).abs();
                let rz = (z - 10.0).abs();
                let loop_line = ((rx * 0.032).sin() + (rz * 0.028).cos()).abs();
                if loop_line < 0.22 && (x - 250.0).hypot(z - 10.0) > 65.0 {
                    [0.76, 0.73, 0.64] // suburban residential lane
                } else {
                    [0.54, 0.76, 0.42]
                }
            }
            District::PeriUrban => [0.76, 0.67, 0.58],
            District::Urban => {
                // Tight orthogonal grid streets & warm sidewalk blocks
                let gx = x.rem_euclid(82.0);
                let gz = z.rem_euclid(82.0);
                if gx < 14.0 || gz < 14.0 {
                    [0.34, 0.36, 0.40] // city asphalt street
                } else if gx < 19.0 || gz < 19.0 {
                    [0.78, 0.75, 0.69] // stone sidewalk
                } else {
                    [0.72, 0.62, 0.55] // warm brick block pad
                }
            }
            District::Megalopolis => {
                // Dense high-rise peninsula grid
                let gx = x.rem_euclid(68.0);
                let gz = z.rem_euclid(68.0);
                if gx < 13.0 || gz < 13.0 {
                    [0.27, 0.30, 0.35]
                } else if gx < 17.5 || gz < 17.5 {
                    [0.70, 0.72, 0.75]
                } else {
                    [0.56, 0.59, 0.64]
                }
            }
        };

        // River water / cobblestone banks
        let (rd, rw, _) = self.river_dist(x, z);
        if rd < rw {
            col = [0.22, 0.68, 0.84];
        } else if rd < rw + 6.0 {
            col = lerp_rgb([0.78, 0.73, 0.56], col, (rd - rw) / 6.0);
        }

        // Secondary roads / dirt trails
        let sd = self.secondary_road_dist(x, z);
        if sd < 6.2 {
            let road_c = if dist == District::Frontier {
                [0.68, 0.56, 0.41] // dirt trail
            } else {
                [0.50, 0.49, 0.47] // gravel / asphalt connector
            };
            col = lerp_rgb(road_c, col, smoothstep(4.0, 6.2, sd));
        }

        // Dark rail loop
        let rail_d = self.rail_dist(x, z);
        if rail_d < 5.5 {
            col = lerp_rgb([0.23, 0.23, 0.26], col, smoothstep(2.6, 5.5, rail_d));
        }

        // Orange main highway / arterial spine
        let hd = self.highway_dist(x, z);
        if hd < 11.5 {
            if hd < 8.5 {
                let c = if include_map_overlays {
                    [0.92, 0.56, 0.22]
                } else if hd < 0.9 {
                    [0.96, 0.82, 0.26] // yellow center stripe
                } else if hd > 7.1 {
                    [0.90, 0.54, 0.22] // orange highway shoulder
                } else {
                    [0.32, 0.33, 0.36] // dark asphalt driving surface
                };
                col = c;
            } else {
                col = lerp_rgb([0.86, 0.52, 0.22], col, smoothstep(8.5, 11.5, hd));
            }
        }

        col
    }

    /// Sample position & tangent unit vector on one of the two closed rail loops (t ∈ [0, 1)).
    pub fn sample_rail_loop(&self, loop_id: RailLoopId, t: f32) -> ([f32; 2], [f32; 2]) {
        let pts = match loop_id {
            RailLoopId::MainLoop => &self.rail_main,
            RailLoopId::MegalopolisLoop => &self.rail_mega,
        };
        let n = pts.len();
        let u = t.rem_euclid(1.0) * n as f32;
        let i0 = (u.floor() as usize) % n;
        let i1 = (i0 + 1) % n;
        let f = u - u.floor();
        let p0 = pts[i0];
        let p1 = pts[i1];
        let x = lerp(p0[0], p1[0], f);
        let z = lerp(p0[1], p1[1], f);
        let dx = p1[0] - p0[0];
        let dz = p1[1] - p0[1];
        let len = (dx * dx + dz * dz).sqrt().max(0.0001);
        ([x, z], [dx / len, dz / len])
    }

    pub fn rail_loop_length(&self, loop_id: RailLoopId) -> f32 {
        match loop_id {
            RailLoopId::MainLoop => self.rail_main_len,
            RailLoopId::MegalopolisLoop => self.rail_mega_len,
        }
    }

    pub fn bridge_deck_y(spec: &BridgeSpec, s: f32) -> f32 {
        let s = s.clamp(0.0, 1.0);
        spec.deck_height + (s * std::f32::consts::PI).sin() * spec.arch_extra
    }

    /// Check if (x, z) is near any landmark pad (for clearing random trees/buildings).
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

    /// Check if (x, z) is near any bridge deck abutment.
    pub fn near_bridge(&self, x: f32, z: f32, margin: f32) -> bool {
        for b in &self.bridges {
            let d = segment_dist(b.start, b.end, x, z);
            if d < b.half_width + margin {
                return true;
            }
        }
        false
    }

    /// Render an RGBA top-down island image; set `draw_map_overlays` to `false` for 3D terrain albedo.
    pub fn render_island_rgba(&self, width: u32, height: u32, draw_map_overlays: bool) -> Vec<u8> {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for py in 0..height {
            let v = (py as f32 + 0.5) / height as f32;
            let z = -WORLD_HALF_D + v * WORLD_D;
            for px in 0..width {
                let u = (px as f32 + 0.5) / width as f32;
                let x = -WORLD_HALF_W + u * WORLD_W;

                let mut col = self.terrain_color(x, z, draw_map_overlays);

                if draw_map_overlays {
                    // Draw bridges clearly on the 2D master map only (3D bridges span the water above).
                    for b in &self.bridges {
                        let d = segment_dist(b.start, b.end, x, z);
                        if d < b.half_width * 1.4 {
                            col = if b.has_suspension_towers {
                                [0.86, 0.30, 0.22]
                            } else {
                                [0.88, 0.62, 0.26]
                            };
                        }
                    }

                    // Subtle latitude/longitude grid matching master map feel
                    if ((x + WORLD_HALF_W).rem_euclid(500.0) < 4.0)
                        || ((z + WORLD_HALF_D).rem_euclid(550.0) < 4.0)
                    {
                        col = lerp_rgb(col, [0.16, 0.22, 0.26], 0.16);
                    }
                }

                rgba.push((col[0].clamp(0.0, 1.0) * 255.0) as u8);
                rgba.push((col[1].clamp(0.0, 1.0) * 255.0) as u8);
                rgba.push((col[2].clamp(0.0, 1.0) * 255.0) as u8);
                rgba.push(255);
            }
        }
        rgba
    }

    /// Render an RGBA top-down Master Island Map image (used by the interactive [M] map overlay).
    pub fn render_master_map_rgba(&self, width: u32, height: u32) -> Vec<u8> {
        self.render_island_rgba(width, height, true)
    }

    /// Render an RGBA terrain albedo texture without 2D bridge streaks or map grid overlays.
    pub fn render_terrain_albedo_rgba(&self, width: u32, height: u32) -> Vec<u8> {
        self.render_island_rgba(width, height, false)
    }
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn hash2i(x: i32, y: i32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n = n ^ (n >> 16);
    ((n as u32) as f32) / (u32::MAX as f32)
}

fn value_noise2(x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - x.floor();
    let fy = y - y.floor();
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2i(ix, iy);
    let b = hash2i(ix + 1, iy);
    let c = hash2i(ix, iy + 1);
    let d = hash2i(ix + 1, iy + 1);
    lerp(lerp(a, b, ux), lerp(c, d, ux), uy)
}

fn fbm2(x: f32, y: f32, octaves: usize) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for _ in 0..octaves {
        sum += value_noise2(x * freq, y * freq) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm
}

fn ridged_fbm(x: f32, y: f32, octaves: usize) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for _ in 0..octaves {
        let n = value_noise2(x * freq, y * freq) * 2.0 - 1.0;
        let r = 1.0 - n.abs();
        sum += r * r * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.1;
    }
    sum / norm
}

fn segment_dist_sq(a: [f32; 2], b: [f32; 2], x: f32, z: f32) -> f32 {
    let abx = b[0] - a[0];
    let abz = b[1] - a[1];
    let apx = x - a[0];
    let apz = z - a[1];
    let ab_len_sq = (abx * abx + abz * abz).max(0.0001);
    let t = ((apx * abx + apz * abz) / ab_len_sq).clamp(0.0, 1.0);
    let dx = x - (a[0] + abx * t);
    let dz = z - (a[1] + abz * t);
    dx * dx + dz * dz
}

fn segment_dist(a: [f32; 2], b: [f32; 2], x: f32, z: f32) -> f32 {
    segment_dist_sq(a, b, x, z).sqrt()
}

fn polyline_dist_sq(pts: &[[f32; 2]], x: f32, z: f32, closed: bool) -> f32 {
    if pts.len() < 2 {
        return f32::MAX;
    }
    let mut best = f32::MAX;
    let count = if closed { pts.len() } else { pts.len() - 1 };
    for i in 0..count {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        let d_sq = segment_dist_sq(a, b, x, z);
        if d_sq < best {
            best = d_sq;
        }
    }
    best
}

fn polyline_dist(pts: &[[f32; 2]], x: f32, z: f32, closed: bool) -> f32 {
    polyline_dist_sq(pts, x, z, closed).sqrt()
}

fn closed_polyline_len(pts: &[[f32; 2]]) -> f32 {
    let mut len = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        len += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "Open land (Frontier+Rural) unexpected: {open_pct:.1}% (F={:.1}%, R={:.1}%, Ru={:.1}%, S={:.1}%, P={:.1}%, U={:.1}%, M={:.1}%)",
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
            assert!(counts[d as usize] > 40, "District {d:?} too small: {}", counts[d as usize]);
        }
    }

    #[test]
    fn river_flows_downhill_and_bridges_span_channel() {
        let map = IslandMap::new();
        let h_start = map.raw_height(map.river_branch_n[0][0], map.river_branch_n[0][1]);
        let h_end = map.raw_height(
            map.river_main.last().unwrap()[0],
            map.river_main.last().unwrap()[1],
        );
        assert!(h_start > h_end, "River should flow downhill: {h_start} -> {h_end}");

        for b in &map.bridges {
            assert!(
                map.is_land(b.start[0], b.start[1]),
                "Bridge {} start not on land",
                b.name
            );
            assert!(
                map.is_land(b.end[0], b.end[1]),
                "Bridge {} end not on land",
                b.name
            );
            let mid_x = (b.start[0] + b.end[0]) * 0.5;
            let mid_z = (b.start[1] + b.end[1]) * 0.5;
            assert!(
                !map.is_land(mid_x, mid_z),
                "Bridge {} midpoint should cross water channel",
                b.name
            );
        }
    }

    #[test]
    fn rail_loops_closed_and_sampled() {
        let map = IslandMap::new();
        assert!(map.rail_loop_length(RailLoopId::MainLoop) > 2000.0);
        assert!(map.rail_loop_length(RailLoopId::MegalopolisLoop) > 1000.0);
        let (p0, _) = map.sample_rail_loop(RailLoopId::MainLoop, 0.0);
        let (p1, _) = map.sample_rail_loop(RailLoopId::MainLoop, 1.0);
        assert!((p0[0] - p1[0]).abs() < 0.01 && (p0[1] - p1[1]).abs() < 0.01);
        assert_eq!(map.stations.len(), 10);
    }

    #[test]
    fn render_master_map_rgba_produces_expected_bytes() {
        let map = IslandMap::new();
        let buf = map.render_master_map_rgba(64, 36);
        assert_eq!(buf.len(), 64 * 36 * 4);
    }

    #[test]
    fn landmark_pad_cache_and_mask_height_match_unoptimized() {
        let map = IslandMap::new();
        assert_eq!(LANDMARKS.len(), LandmarkId::COUNT);

        for (i, spec) in LANDMARKS.iter().enumerate() {
            let expected = map.raw_height(spec.x, spec.z).max(4.5);
            assert!(
                (map.landmark_pad_heights[i] - expected).abs() < 1e-5,
                "Cached pad height mismatch for {:?}: {} vs {}",
                spec.id,
                map.landmark_pad_heights[i],
                expected
            );
            let h_pad = map.height(spec.x, spec.z);
            let (rd, rw, _) = map.river_dist(spec.x, spec.z);
            if rd >= rw + 14.0 {
                assert!(
                    (h_pad - expected).abs() < 1e-4,
                    "Flattened pad center mismatch for {:?}: {} vs {}",
                    spec.id,
                    h_pad,
                    expected
                );
            }
        }

        for iz in 0..15 {
            let z = -WORLD_HALF_D + (iz as f32 + 0.5) * (WORLD_D / 15.0);
            for ix in 0..20 {
                let x = -WORLD_HALF_W + (ix as f32 + 0.5) * (WORLD_W / 20.0);
                let mask = map.land_mask(x, z);
                let h_with_mask = map.raw_height_with_mask(x, z, mask);
                let h_direct = map.raw_height(x, z);
                assert!((h_with_mask - h_direct).abs() < 1e-6);

                let mut ref_h = h_direct;
                for spec in LANDMARKS.iter() {
                    let dx = x - spec.x;
                    let dz = z - spec.z;
                    let dist = (dx * dx + dz * dz).sqrt();
                    let outer = spec.flatten_radius + 28.0;
                    if dist < outer {
                        let target_h = map.raw_height(spec.x, spec.z).max(4.5);
                        let t = smoothstep(outer, spec.flatten_radius * 0.82, dist);
                        ref_h = lerp(ref_h, target_h, t);
                    }
                }
                if mask > 0.05 {
                    let (rd, rw, is_main) = map.river_dist(x, z);
                    if rd < rw + 14.0 {
                        let carve_t = smoothstep(rw + 14.0, rw * 0.55, rd);
                        let bed_depth = if is_main { 3.2 } else { 2.0 };
                        let bank_floor = if is_main { -1.4 } else { ref_h - 2.4 };
                        ref_h = lerp(ref_h, (ref_h - bed_depth).max(bank_floor), carve_t);
                    }
                }
                assert!(
                    (map.height(x, z) - ref_h).abs() < 1e-4,
                    "height({x}, {z}) drifted from naive formula: {} vs {}",
                    map.height(x, z),
                    ref_h
                );
            }
        }
    }

    #[test]
    fn river_dist_reports_main_vs_tributary() {
        let map = IslandMap::new();
        let (d_main, w_main, is_main) = map.river_dist(-320.0, 520.0);
        assert!(d_main < 0.01 && (w_main - 22.0).abs() < 1e-4 && is_main);

        let (d_bn, w_bn, is_main_bn) = map.river_dist(-1310.0, -180.0);
        assert!(d_bn < 0.01 && (w_bn - 10.0).abs() < 1e-4 && !is_main_bn);

        let (d_wf, w_wf, is_main_wf) = map.river_dist(-1500.0, 600.0);
        assert!(d_wf < 0.01 && (w_wf - 9.0).abs() < 1e-4 && !is_main_wf);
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
                assert!(
                    tie.x >= x0 && tie.x < x0 + TERRAIN_CHUNK_SIZE_M,
                    "tie.x={} outside chunk cx={cx} [{x0}, {})",
                    tie.x,
                    x0 + TERRAIN_CHUNK_SIZE_M
                );
                assert!(
                    tie.z >= z0 && tie.z < z0 + TERRAIN_CHUNK_SIZE_M,
                    "tie.z={} outside chunk cz={cz} [{z0}, {})",
                    tie.z,
                    z0 + TERRAIN_CHUNK_SIZE_M
                );
                assert!(tie.y >= SEA_LEVEL + RAIL_TIE_MIN_Y_ABOVE_SEA_M + RAIL_TIE_Y_OFFSET_M - 1e-4);
                assert!(tie.yaw_rad.is_finite());
            }
            total += ties.len();
        }
        assert_eq!(total, RAIL_MAIN_SAMPLE_COUNT + RAIL_MEGA_SAMPLE_COUNT);
        assert!(map.rail_ties_in_chunk(99, 99).is_empty());
    }
}
