//! Catmull-Rom road/river/rail networks, dense nested Suburban cul-de-sac graph, angled city street grids, flush bridges, and rail stations (Godot-free).

use crate::world::districts::SKYLINE_SPIRES;
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::coastline::{
    catmull_rom_resample, channel_center_x, channel_half_width, closed_polyline_len, land_mask,
    open_polyline_len, polyline_dist, polyline_dist_sq, segment_dist,
};
use crate::world::map::heightfield::raw_height_with_mask;
use crate::world::map::hydrology::{StreamId, stream_spec};
use crate::world::map::road_spec::{
    CorridorDisc, CorridorSegment, MEGA_GRID_ANGLE_RAD, MEGA_GRID_PERIOD_M, MEGA_GRID_PHASE_M,
    RAIL_GRADE_FLAT_HALF_W_M, RAIL_GRADE_OUTER_HALF_W_M, RAIL_GRADE_PRIORITY, RoadCorridorIndex,
    RoadCorridorKind, SKYLINE_SPIRE_PLINTH_EXTRA_M, URBAN_GRID_ANGLE_RAD, URBAN_GRID_PERIOD_M,
    URBAN_GRID_PHASE_M, corridor_profile, smooth_polyline_elevations,
};
use crate::world::map::{
    BridgeSpec, District, GridStreetSpec, IslandMap, RailLoopId, RailStation, RiverBridgeSpec,
    SecondaryRoadMeta, classify_district_at,
};
use std::f32::consts::PI;

/// Solid embankment ramp length extending inland from each bay bridge abutment in meters.
pub const BRIDGE_APPROACH_LEN_M: f32 = 40.0;
/// Outer radius of the skirted northern highway turnaround bulb in meters.
pub const NORTH_HIGHWAY_TURNAROUND_RADIUS_M: f32 = 14.0;
/// Lateral offset from rail centerline to station platform center in meters.
pub const STATION_LATERAL_OFFSET_M: f32 = 4.6;
/// Half-width (perpendicular to track) of the baked rail station platform prefab in meters.
pub const STATION_HALF_W_M: f32 = 2.3;
/// Half-length (parallel to track) of the baked rail station platform prefab in meters.
pub const STATION_HALF_L_M: f32 = 9.0;

const BRIDGE_ABUTMENT_INLAND_M: f32 = 24.0;
const BRIDGE_ALIGN_LEAD_M: f32 = 32.0;
const RIVER_BRIDGE_ALIGN_LEAD_M: f32 = 20.0;
const HIGHWAY_SUBDIVS: usize = 5;
const SECONDARY_SUBDIVS: usize = 4;
const RIVER_SUBDIVS: usize = 5;
const RAIL_SUBDIVS: usize = 3;
const GRID_MARCH_STEP_M: f32 = 4.0;
const GRID_MIN_LAND_MASK: f32 = 0.08;
const GRID_LANDMARK_CLEAR_MARGIN_M: f32 = 2.5;
const GRID_BRIDGE_CLEAR_MARGIN_M: f32 = 5.5;
const GRID_BRIDGE_END_PAD_M: f32 = 18.0;
const GRID_HIGHWAY_CLEAR_M: f32 = 10.5;
const GRID_ARTERIAL_OVERLAP_M: f32 = 3.5;
const GRID_SPIRE_CLEAR_MARGIN_M: f32 = 2.5;
const GRID_STATION_CLEAR_MARGIN_M: f32 = 3.0;
const GRID_SEAWALL_CLEAR_MARGIN_M: f32 = 2.0;
const GRID_MAX_TERRAIN_GRADE: f32 = 0.34;
const GRID_LINEAR_RESAMPLE_STEP_M: f32 = 16.0;
const GRID_MAX_PRUNE_ITERS: usize = 8;
const GRID_ARTERIAL_CONTACT_EXTRA_M: f32 = 4.0;
const ROADBED_SMOOTH_PASSES: usize = 3;
const URBAN_GRID_BOUNDS_X_M: [f32; 2] = [480.0, 1210.0];
const URBAN_GRID_BOUNDS_Z_M: [f32; 2] = [-720.0, 720.0];
const MEGA_GRID_BOUNDS_X_M: [f32; 2] = [940.0, 1820.0];
const MEGA_GRID_BOUNDS_Z_M: [f32; 2] = [-820.0, 360.0];
const CULDESAC_BULB_LOT_COUNT: usize = 5;
const CULDESAC_COLLECTOR_LOT_STEP_M: f32 = 54.0;
const CULDESAC_MIN_LOT_SPACING_M: f32 = 21.0;
const URBAN_ARTERIAL_START_IDX: usize = 13;
const MEGA_ARTERIAL_START_IDX: usize = 19;
const URBAN_RAIL_DIAGONAL_KU: f32 = 12.1;
const RIVER_MAIN_HALF_W_M: f32 = stream_spec(StreamId::RiverMain).wetted_half_w_m;
const WATERFALL_HALF_W_M: f32 = stream_spec(StreamId::WaterfallEast).wetted_half_w_m;
const HIGHWAY_RIVER_BRIDGE_HALF_W_M: f32 = 9.0;
const LOCAL_RIVER_BRIDGE_HALF_W_M: f32 = 5.0;
const RIVER_BRIDGE_ABUTMENT_PAD_M: f32 = 16.0;
const RIVER_BRIDGE_APPROACH_HWY_M: f32 = 28.0;
const RIVER_BRIDGE_APPROACH_LOCAL_M: f32 = 20.0;
const RIVER_BRIDGE_DECK_CLEAR_HWY_M: f32 = 4.2;
const RIVER_BRIDGE_DECK_CLEAR_LOCAL_M: f32 = 3.2;

/// Circular asphalt turnaround bulb terminating a suburban cul-de-sac stem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CulDeSacBulb {
    pub x: f32,
    pub z: f32,
    pub radius_m: f32,
}

/// Driveway-oriented suburban house lot aligned to a cul-de-sac bulb or curved collector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CulDeSacLot {
    pub x: f32,
    pub z: f32,
    pub yaw_rad: f32,
}

/// Complete spline network payload constructed once during `IslandMap::new()`.
pub struct NetworkLayout {
    pub river_main: Vec<[f32; 2]>,
    pub river_branch_n: Vec<[f32; 2]>,
    pub river_branch_s: Vec<[f32; 2]>,
    pub waterfall_west: Vec<[f32; 2]>,
    pub waterfall_east: Vec<[f32; 2]>,
    pub ridge_cascade: Vec<[f32; 2]>,
    pub highway: Vec<[f32; 2]>,
    pub secondary_roads: Vec<Vec<[f32; 2]>>,
    pub secondary_road_meta: Vec<SecondaryRoadMeta>,
    pub urban_grid_roads: Vec<Vec<[f32; 2]>>,
    pub mega_grid_roads: Vec<Vec<[f32; 2]>>,
    pub urban_grid_streets: Vec<GridStreetSpec>,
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
    pub river_bridges: Vec<RiverBridgeSpec>,
    pub stations: Vec<RailStation>,
}

/// Build all smoothed Catmull-Rom road, river, cul-de-sac, rail, bridge, and station definitions.
pub fn build_network_layout() -> NetworkLayout {
    // 1. Three bay bridges aligned flush to the digitized Catmull-Rom shorelines.
    //    Central Suspension Bridge sits strictly screen-LEFT of ObservationDome from CityArtMuseum.
    let bridges = [
        snap_bridge_abutments(BridgeSpec {
            name: "Northern Highway Bridge",
            start: [735.0, -355.0],
            end: [1015.0, -525.0],
            deck_height: 15.0,
            arch_extra: 5.0,
            half_width: 8.0,
            has_suspension_towers: false,
        }),
        snap_bridge_abutments(BridgeSpec {
            name: "Central Suspension Bridge",
            start: [925.0, -140.0],
            end: [1120.0, -265.0],
            deck_height: 17.5,
            arch_extra: 6.2,
            half_width: 7.2,
            has_suspension_towers: true,
        }),
        snap_bridge_abutments(BridgeSpec {
            name: "Southern Coastal Crossing",
            start: [1085.0, 140.0],
            end: [1295.0, 12.0],
            deck_height: 12.5,
            arch_extra: 3.5,
            half_width: 6.2,
            has_suspension_towers: false,
        }),
    ];

    // 2. Dendritic Frontier headwaters -> Y-confluence -> sinuous Rural main river through
    //    CoveredBridge (-425, 225) & RiverKayakPicnic (-292, 690) -> natural south estuary;
    //    twin SW waterfalls tumbling into the compact SW cove (-1165, 705).
    let river_branch_n = catmull_rom_resample(
        &[
            [-1365.0, -395.0],
            [-1255.0, -295.0],
            [-1165.0, -175.0],
            [-1045.0, -65.0],
            [-906.0, 48.0], // Enters cleanly inside river_main's flat Y-confluence mouth
        ],
        RIVER_SUBDIVS,
        false,
    );
    let river_branch_s = catmull_rom_resample(
        &[
            [-1445.0, 130.0],
            [-1305.0, 95.0],
            [-1155.0, 72.0],
            [-1025.0, 65.0],
            [-906.0, 48.0], // Enters cleanly inside river_main's flat Y-confluence mouth
        ],
        RIVER_SUBDIVS,
        false,
    );
    let river_main = catmull_rom_resample(
        &[
            [-914.0, 48.0],  // Flat eastward Y-confluence mouth receiving both branches seamlessly
            [-695.0, 72.0],  // RuralHighwayRiverBridge crossing (E-W river under N-S highway)
            [-555.0, 92.0],
            [-442.0, 142.0],
            [-425.0, 225.0], // CoveredBridge crossing (N-S river under E-W bridge)
            [-418.0, 322.0],
            [-355.0, 435.0],
            [-298.0, 495.0],
            [-290.0, 548.0], // SouthRiverMouthBridge crossing (N-S river under E-W highway)
            [-290.0, 635.0],
            [-292.0, 690.0], // Centered on kayak spawn beside RiverKayakPicnic (-317, 690)
            [-280.0, 765.0], // Empties into natural south estuary
        ],
        RIVER_SUBDIVS,
        false,
    );
    let waterfall_west = catmull_rom_resample(
        &[
            [-1266.0, 306.0], // Spillway outlet seamlessly starting inside Frontier Alpine Tarn (-1285, 290)
            [-1240.0, 385.0],
            [-1260.0, 475.0],
            [-1230.0, 560.0],
            [-1205.0, 645.0],
            [-1186.0, 706.0], // SW cove waterline
        ],
        RIVER_SUBDIVS,
        false,
    );
    let waterfall_east = catmull_rom_resample(
        &[
            [-1095.0, 345.0],
            [-1082.0, 420.0],
            [-1122.0, 490.0],
            [-1115.0, 575.0],
            [-1142.0, 648.0],
            [-1152.0, 704.0], // SW cove waterline
        ],
        RIVER_SUBDIVS,
        false,
    );
    let rc_end = nearest_point_on_polyline(&river_main, [-875.0, 52.0]);
    let ridge_cascade = catmull_rom_resample(
        &[
            [-1175.0, -445.0], // High Frontier alpine shelf below FireLookout (clear of frontier_ridge_trail)
            [-1120.0, -400.0],
            [-1065.0, -358.0], // Bluff crest lip (idx 8: unobstructed LOS from AppleOrchardMarket)
            [-955.0, -255.0],  // East-facing rocky bluff cascade base (55 m clear of WildernessLodge)
            [-915.0, -105.0],  // Lower foothill glen flowing south toward wide flat Rural valley
            rc_end,            // Near-perpendicular flush confluence into wide flat river_main
        ],
        4,
        false,
    );

    // 2b. Standalone paved river bridges anchored perpendicularly onto the true river splines.
    let rural_hwy_bridge = build_perp_river_bridge(
        "Rural Highway River Bridge",
        "rural_highway_river_bridge",
        &river_main,
        [-695.0, 72.0],
        RIVER_MAIN_HALF_W_M + RIVER_BRIDGE_ABUTMENT_PAD_M,
        1.6,
        HIGHWAY_RIVER_BRIDGE_HALF_W_M,
        RIVER_BRIDGE_APPROACH_HWY_M,
        true,
        false,
    );
    let south_mouth_bridge = build_perp_river_bridge(
        "South River Mouth Bridge",
        "south_river_mouth_bridge",
        &river_main,
        [-290.0, 548.0],
        RIVER_MAIN_HALF_W_M + RIVER_BRIDGE_ABUTMENT_PAD_M,
        2.0,
        HIGHWAY_RIVER_BRIDGE_HALF_W_M,
        RIVER_BRIDGE_APPROACH_HWY_M,
        true,
        true,
    );
    let waterfall_east_bridge = build_perp_river_bridge(
        "Waterfall East Creek Bridge",
        "waterfall_east_creek_bridge",
        &waterfall_east,
        [-1128.0, 455.0],
        WATERFALL_HALF_W_M + 10.0,
        1.0,
        LOCAL_RIVER_BRIDGE_HALF_W_M,
        RIVER_BRIDGE_APPROACH_LOCAL_M,
        false,
        false,
    );
    let river_bridges = vec![rural_hwy_bridge, south_mouth_bridge, waterfall_east_bridge];

    // 3. Main Orange Highway following the reference legend map:
    //    dry NW Rural top headland -> SSE/SSW Rural -> RuralHighwayRiverBridge -> SW Rural ridge ->
    //    ENE across SouthRiverMouthBridge -> straight E along Strip Mall -> smooth NE Peri-Urban sweep ->
    //    NorthernHighwayBridge -> gentle E curve along NORTH Megalopolis ONLY (stops at northern boulevard).
    let north_bridge_s = bridges[0].start;
    let north_bridge_e = bridges[0].end;
    let (nb_start_touch, nb_end_touch) = bridge_touchdown_points(&bridges[0]);
    let nb_u = bridge_unit_dir(&bridges[0]);
    let nb_start_lead = [
        nb_start_touch[0] - nb_u[0] * BRIDGE_ALIGN_LEAD_M,
        nb_start_touch[1] - nb_u[1] * BRIDGE_ALIGN_LEAD_M,
    ];
    let nb_end_lead = [
        nb_end_touch[0] + nb_u[0] * BRIDGE_ALIGN_LEAD_M,
        nb_end_touch[1] + nb_u[1] * BRIDGE_ALIGN_LEAD_M,
    ];
    let (rh_ts, rh_te) = river_bridge_touchdown_points_raw(&rural_hwy_bridge);
    let rh_u = river_bridge_unit_dir(&rural_hwy_bridge);
    let rh_start_lead = [
        rh_ts[0] - rh_u[0] * RIVER_BRIDGE_ALIGN_LEAD_M,
        rh_ts[1] - rh_u[1] * RIVER_BRIDGE_ALIGN_LEAD_M,
    ];
    let rh_end_lead = [
        rh_te[0] + rh_u[0] * RIVER_BRIDGE_ALIGN_LEAD_M,
        rh_te[1] + rh_u[1] * RIVER_BRIDGE_ALIGN_LEAD_M,
    ];
    let (sm_ts, sm_te) = river_bridge_touchdown_points_raw(&south_mouth_bridge);
    let sm_u = river_bridge_unit_dir(&south_mouth_bridge);
    let sm_start_lead = [
        sm_ts[0] - sm_u[0] * RIVER_BRIDGE_ALIGN_LEAD_M,
        sm_ts[1] - sm_u[1] * RIVER_BRIDGE_ALIGN_LEAD_M,
    ];
    let sm_end_lead = [
        sm_te[0] + sm_u[0] * RIVER_BRIDGE_ALIGN_LEAD_M,
        sm_te[1] + sm_u[1] * RIVER_BRIDGE_ALIGN_LEAD_M,
    ];
    let ug = |ku: i32, kv: i32| {
        grid_intersection_xz(ku, kv, URBAN_GRID_ANGLE_RAD, URBAN_GRID_PERIOD_M, URBAN_GRID_PHASE_M)
    };
    let mg = |ku: i32, kv: i32| {
        grid_intersection_xz(ku, kv, MEGA_GRID_ANGLE_RAD, MEGA_GRID_PERIOD_M, MEGA_GRID_PHASE_M)
    };
    let highway = catmull_rom_resample(
        &[
            [-600.0, -982.0], // Dry NW Rural rounded coastal headland (turnaround rim mask >= 0.16)
            [-580.0, -895.0],
            [-530.0, -725.0],
            [-525.0, -525.0],
            [-575.0, -325.0],
            [-665.0, -125.0],
            rh_start_lead,     // Straight lead-in & West Farm Lane junction north of RuralHighwayRiverBridge
            rh_ts,
            rural_hwy_bridge.start,
            rural_hwy_bridge.end,
            rh_te,
            rh_end_lead,
            [-692.0, 225.0],   // Junction with RuralCoveredBridgeRoad
            [-708.0, 365.0],
            [-718.0, 515.0],   // West of EquestrianRanch (-630, 470)
            [-635.0, 622.0],   // South Rural sweep
            [-495.0, 616.0],
            [-428.0, 574.0],
            sm_start_lead,
            sm_ts,
            south_mouth_bridge.start,
            south_mouth_bridge.end,
            sm_te,
            sm_end_lead,
            [-115.0, 535.0],   // Junction with RurbanParkway
            [60.0, 520.0],
            [225.0, 508.0],    // Runs cleanly north of StripMall (225, 565) — matches reference legend map!
            [395.0, 476.0],
            [505.0, 385.0],    // Smooth NE Peri-Urban sweep
            [562.0, 215.0],
            [578.0, 25.0],
            [584.0, -155.0],   // East of FoodTruckPlaza (505, -120)
            [612.0, -285.0],
            nb_start_lead,
            nb_start_touch,
            north_bridge_s,
            north_bridge_e,
            nb_end_touch,
            nb_end_lead,
            [1105.0, -578.0],  // Gentle east curve along NORTH Megalopolis ONLY
            [1185.0, -595.0],
            [1265.0, -618.0],  // Joins MegaNorthSpine cleanly along north Megalopolis boulevard
        ],
        HIGHWAY_SUBDIVS,
        false,
    );

    // 4. Secondary connector roads & parallel metadata (0..2 unpaved Frontier trails, 2..13 Rural/Rurban,
    //    13..19 Urban arterials, 19..23 Megalopolis arterials).
    let cb_start = bridges[1].start;
    let cb_end = bridges[1].end;
    let (cb_start_touch, cb_end_touch) = bridge_touchdown_points(&bridges[1]);
    let cb_u = bridge_unit_dir(&bridges[1]);
    let cb_start_lead = [
        cb_start_touch[0] - cb_u[0] * BRIDGE_ALIGN_LEAD_M,
        cb_start_touch[1] - cb_u[1] * BRIDGE_ALIGN_LEAD_M,
    ];
    let cb_end_lead = [
        cb_end_touch[0] + cb_u[0] * BRIDGE_ALIGN_LEAD_M,
        cb_end_touch[1] + cb_u[1] * BRIDGE_ALIGN_LEAD_M,
    ];
    let sc_start = bridges[2].start;
    let sc_end = bridges[2].end;
    let (sc_start_touch, sc_end_touch) = bridge_touchdown_points(&bridges[2]);
    let sc_u = bridge_unit_dir(&bridges[2]);
    let sc_start_lead = [
        sc_start_touch[0] - sc_u[0] * BRIDGE_ALIGN_LEAD_M,
        sc_start_touch[1] - sc_u[1] * BRIDGE_ALIGN_LEAD_M,
    ];
    let sc_end_lead = [
        sc_end_touch[0] + sc_u[0] * BRIDGE_ALIGN_LEAD_M,
        sc_end_touch[1] + sc_u[1] * BRIDGE_ALIGN_LEAD_M,
    ];
    let (wf_ts, wf_te) = river_bridge_touchdown_points_raw(&waterfall_east_bridge);
    let wf_u = river_bridge_unit_dir(&waterfall_east_bridge);
    let wf_start_lead = [
        wf_ts[0] - wf_u[0] * RIVER_BRIDGE_ALIGN_LEAD_M,
        wf_ts[1] - wf_u[1] * RIVER_BRIDGE_ALIGN_LEAD_M,
    ];
    let wf_end_lead = [
        wf_te[0] + wf_u[0] * RIVER_BRIDGE_ALIGN_LEAD_M,
        wf_te[1] + wf_u[1] * RIVER_BRIDGE_ALIGN_LEAD_M,
    ];

    let mut secondary_roads: Vec<Vec<[f32; 2]>> = Vec::with_capacity(23);
    let mut secondary_road_meta: Vec<SecondaryRoadMeta> = Vec::with_capacity(23);
    let mut push_sec = |name: &str, slug: &str, kind: RoadCorridorKind, pts: Vec<[f32; 2]>| {
        secondary_roads.push(pts);
        secondary_road_meta.push(SecondaryRoadMeta {
            name: name.to_string(),
            slug: slug.to_string(),
            kind,
        });
    };

    // 0: Frontier high ridge trail (WildernessLodge -> south of FireLookout -> west of PineRidgeCampground).
    push_sec(
        "Frontier Ridge Trail",
        "frontier_ridge_trail",
        RoadCorridorKind::FrontierTrail,
        catmull_rom_resample(
            &[
                [-1048.0, -240.0],
                [-1155.0, -355.0],
                [-1235.0, -475.0],
                [-1260.0, -532.0],
                [-1180.0, -518.0],
                [-1075.0, -505.0],
                [-965.0, -522.0],
                [-914.0, -535.0],
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 1: Frontier west ridge trail (FireLookout -> HistoricCaveMine -> north overlook above Alpine Tarn -> ScenicFallsViewpoint).
    push_sec(
        "Frontier Mine Trail",
        "frontier_mine_trail",
        RoadCorridorKind::FrontierTrail,
        catmull_rom_resample(
            &[
                [-1305.0, -533.0],
                [-1415.0, -430.0],
                [-1485.0, -240.0],
                [-1535.0, -55.0],
                [-1520.0, 125.0],
                [-1475.0, 185.0],
                [-1395.0, 165.0], // Passes cleanly north of AlpineTarnShrine (-1350,210) & south of river_branch_s
                [-1280.0, 180.0], // Scenic dry ridge overlook north of Frontier Alpine Tarn (-1285,290)
                [-1195.0, 285.0], // Dry saddle between Alpine Tarn & WaterfallEast
                [-1182.0, 385.0], // Dry alpine meadow between WaterfallWest & WaterfallEast
                [-1188.0, 472.0], // Connects cleanly to Rural Scenic Falls Spur & ScenicFallsViewpoint apron
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 2: Rural North Farm Road (west Rural -> north of AppleOrchardMarket & Auto Showcase -> RurbanParkway).
    push_sec(
        "Rural North Farm Road",
        "rural_north_farm_road",
        RoadCorridorKind::SecondaryPaved,
        catmull_rom_resample(
            &[
                [-645.0, -228.0], // Starts cleanly at RuralWestFarmLane T-junction
                [-515.0, -242.0],
                [-365.0, -238.0], // Clears AppleOrchardMarket (-365,-135) & Auto Showcase (-400,-104)
                [-245.0, -245.0], // Grade crossing over rail_main
                [-115.0, -252.0], // T-junction into RurbanParkway
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 3: Rural Orchard Lane (North Farm Road -> BotanicalGarden east apron).
    push_sec(
        "Rural Orchard Lane",
        "rural_orchard_lane",
        RoadCorridorKind::SecondaryPaved,
        catmull_rom_resample(
            &[
                [-335.0, -240.0],
                [-305.0, -355.0],
                [-265.0, -468.0],
                [-195.0, -575.0],
                [-115.0, -582.0],
                [-75.0, -595.0],
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 4: West Rural Farm Lane (PineRidgeCampground -> North Farm Road -> east of RedBarn -> Highway).
    push_sec(
        "Rural West Farm Lane",
        "rural_west_farm_lane",
        RoadCorridorKind::SecondaryPaved,
        catmull_rom_resample(
            &[
                [-845.0, -535.0],
                [-730.0, -375.0],
                [-645.0, -228.0],
                [-615.0, -112.0],
                [-632.0, -62.0], // Sweeps cleanly north of RedBarnWindmill (-640,-5)
                [-675.0, -42.0],
                rh_start_lead, // Merges into Highway at straight lead-in north of RuralHighwayRiverBridge
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 5: Rural Covered Bridge Road (Highway -> straight E-W through CoveredBridge -> RurbanParkway).
    push_sec(
        "Rural Covered Bridge Road",
        "rural_covered_bridge_road",
        RoadCorridorKind::SecondaryPaved,
        catmull_rom_resample(
            &[
                [-692.0, 225.0],
                [-595.0, 225.0],
                [-505.0, 225.0],
                [-425.0, 225.0], // Pure E-W flush across CoveredBridge
                [-345.0, 225.0],
                [-240.0, 225.0],
                [-102.0, 225.0],
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 6: SW Rural Field Cross-Road (angled field spine connecting Highway -> EquestrianRanch -> south Highway).
    push_sec(
        "Rural Field Cross-Road",
        "rural_field_cross_road",
        RoadCorridorKind::SecondaryPaved,
        catmull_rom_resample(
            &[
                [-702.0, 318.0],
                [-612.0, 338.0],
                [-560.0, 420.0],
                [-548.0, 522.0],
                [-522.0, 618.0],
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 7: Rural Scenic Falls Spur (Highway -> TimberMill -> WaterfallEastCreekBridge -> ScenicFallsViewpoint).
    push_sec(
        "Rural Scenic Falls Spur",
        "rural_scenic_falls_spur",
        RoadCorridorKind::SecondaryPaved,
        catmull_rom_resample(
            &[
                [-715.0, 445.0],
                [-865.0, 430.0],
                [-975.0, 468.0],
                [-1025.0, 502.0],
                wf_start_lead,
                wf_ts,
                waterfall_east_bridge.start,
                waterfall_east_bridge.end,
                wf_te,
                wf_end_lead,
                [-1182.0, 426.0],
                [-1202.0, 444.0],
                [-1188.0, 472.0], // Smooth loop terminating at ScenicFallsViewpoint apron (32.5m from landmark)
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 8: Rural Kayak Spur (south Highway -> RiverKayakPicnic west bank).
    push_sec(
        "Rural Kayak Spur",
        "rural_kayak_spur",
        RoadCorridorKind::SecondaryPaved,
        catmull_rom_resample(
            &[
                [-472.0, 612.0],
                [-408.0, 650.0],
                [-348.0, 688.0],
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 9: Rurban Parkway (smooth N-S crescent east of rail_main from BotanicalGarden down to south Highway).
    push_sec(
        "Rurban Parkway",
        "rurban_parkway",
        RoadCorridorKind::SecondaryPaved,
        catmull_rom_resample(
            &[
                [-75.0, -600.0],
                [-108.0, -455.0],
                [-115.0, -252.0],
                [-128.0, -145.0], // East of HeritageAmphitheater (-185,-145)
                [-120.0, 45.0],
                [-102.0, 225.0],  // Junction with RuralCoveredBridgeRoad
                [-92.0, 345.0],   // East of GolfCourseClubhouse (-145,335)
                [-98.0, 465.0],
                [-115.0, 535.0],  // T-junction into south Highway
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 10..13: Gentle Rurban-to-Suburban cross-connectors stopping cleanly at the outer Suburban collector ring.
    push_sec(
        "Rurban North Suburban Connector",
        "rurban_north_suburban_connector",
        RoadCorridorKind::SecondarySuburban,
        catmull_rom_resample(
            &[
                [-108.0, -565.0],
                [-12.0, -578.0],
                [82.0, -585.0],
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    push_sec(
        "Rurban Central Suburban Connector",
        "rurban_central_suburban_connector",
        RoadCorridorKind::SecondarySuburban,
        catmull_rom_resample(
            &[
                [-124.0, -85.0],
                [-68.0, -68.0],
                [-22.0, -25.0],
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    push_sec(
        "Rurban South Suburban Connector",
        "rurban_south_suburban_connector",
        RoadCorridorKind::SecondarySuburban,
        catmull_rom_resample(
            &[
                [-102.0, 225.0],
                [-52.0, 242.0],
                [-10.0, 225.0],
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );

    // 13: Urban North Avenue (connects Orange Highway across northern Urban -> Central Suspension Bridge).
    push_sec(
        "Urban North Avenue",
        "urban_north_avenue",
        RoadCorridorKind::SecondaryUrban,
        build_linear_polyline(&[
            [584.0, -155.0],
            ug(6, -8),
            ug(7, -8),
            cb_start_lead,
            cb_start_touch,
            cb_start,
        ]),
    );
    // 14: Urban Museum Avenue (T-junctions into Urban North Avenue 32 m before Central Suspension Bridge).
    push_sec(
        "Urban Museum Avenue",
        "urban_museum_avenue",
        RoadCorridorKind::SecondaryUrban,
        build_linear_polyline(&[cb_start_lead, ug(8, -8), ug(8, -5), ug(10, -5)]),
    );
    // 15: Urban Aquarium Avenue (east-west link to bayfront Aquarium & Southern Coastal Crossing).
    push_sec(
        "Urban Aquarium Avenue",
        "urban_aquarium_avenue",
        RoadCorridorKind::SecondaryUrban,
        build_linear_polyline(&[ug(10, -7), ug(10, -5), [978.0, 95.0]]),
    );
    // 16: Urban Harbor Avenue (midtown one block east of FountainSquare/CityArtMuseum -> SeafoodMarket apron).
    let mut harbor_ave = build_linear_polyline(&[ug(13, -5), ug(13, -3)]);
    let harbor_tail = catmull_rom_resample(
        &[ug(13, -3), [835.0, 540.0], [817.0, 589.0]],
        SECONDARY_SUBDIVS,
        false,
    );
    harbor_ave.extend_from_slice(&harbor_tail[1..]);
    push_sec(
        "Urban Harbor Avenue",
        "urban_harbor_avenue",
        RoadCorridorKind::SecondaryUrban,
        harbor_ave,
    );
    // 17: Urban South Bridge Approach (connects bayfront boulevard to Southern Coastal Crossing).
    push_sec(
        "Urban South Bridge Approach",
        "urban_south_bridge_approach",
        RoadCorridorKind::SecondaryUrban,
        build_linear_polyline(&[
            ug(11, -6),
            sc_start_lead,
            sc_start_touch,
            sc_start,
        ]),
    );
    // 18: Urban Marina Avenue (SE corridor stopping cleanly west of BoardwalkMarina).
    let mut marina_ave = build_linear_polyline(&[ug(13, -5), ug(14, -5)]);
    append_linear_segment(&mut marina_ave, ug(14, -5), [974.0, 412.0], GRID_LINEAR_RESAMPLE_STEP_M);
    push_sec(
        "Urban Marina Avenue",
        "urban_marina_avenue",
        RoadCorridorKind::SecondaryUrban,
        marina_ave,
    );

    // 19: Mega North Spine (smooth rounded NW headland boulevard connecting Lighthouse -> north rail/hwy -> Dome apron).
    push_sec(
        "Mega North Spine",
        "mega_north_spine",
        RoadCorridorKind::SecondaryUrban,
        catmull_rom_resample(
            &[
                [1055.0, -728.0],
                [1125.0, -645.0],
                [1225.0, -618.0],
                [1265.0, -618.0], // Shared exact knot with MainHighway end
                [1365.0, -618.0],
                [1512.0, -642.0], // Shared exact knot with MegaCoastRoad start
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 20: Mega Dome Connector (Central Bridge east landing straight across north-central Mega).
    push_sec(
        "Mega Dome Connector",
        "mega_dome_connector",
        RoadCorridorKind::SecondaryUrban,
        build_linear_polyline(&[
            cb_end,
            cb_end_touch,
            cb_end_lead,
            mg(14, -15),
            mg(16, -16),
            mg(18, -16),
        ]),
    );
    // 21: Mega Coast Road (east headland scenic arc staying dry & west of Spire 5 (1702.6, -47.7)).
    push_sec(
        "Mega Coast Road",
        "mega_coast_road",
        RoadCorridorKind::SecondaryUrban,
        catmull_rom_resample(
            &[
                [1512.0, -642.0], // Shared exact knot with MegaNorthSpine end
                [1585.0, -545.0],
                [1605.0, -405.0],
                [1632.0, -245.0],
                [1668.0, -95.0],
                [1672.0, 25.0],
                [1642.0, 175.0],
                [1605.0, 236.0],
                [1520.0, 250.0], // Shared exact knot with MegaPierConnector end (clears Carnival Pier Express & StargazerSubVault)
            ],
            SECONDARY_SUBDIVS,
            false,
        ),
    );
    // 22: Mega Pier Connector (Southern Bridge straight lead-in -> smooth forward curve to Carnival Pier boulevard).
    let mut mega_pier_connector = build_linear_polyline(&[sc_end, sc_end_touch, sc_end_lead]);
    let mega_pier_tail = catmull_rom_resample(
        &[
            sc_end_touch,
            sc_end_lead,
            [1358.0, -22.0],
            [1396.0, -2.0],
            [1415.0, 52.0],
            [1458.0, 148.0],
            [1520.0, 250.0],
        ],
        SECONDARY_SUBDIVS,
        false,
    );
    mega_pier_connector.extend_from_slice(&mega_pier_tail[SECONDARY_SUBDIVS + 1..]);
    push_sec(
        "Mega Pier Connector",
        "mega_pier_connector",
        RoadCorridorKind::SecondaryUrban,
        mega_pier_connector,
    );
    drop(push_sec);

    // 5. Closed dual rail loops + cross-bay north rail bridge link + 10 canonical stations.
    //    `rail_main` hugs Rural/Rurban seam -> north Suburban -> NE Peri-Urban -> straight SW diagonal
    //    parallel to 41.5° Urban grid right alongside Fountain Square (835, 285) -> south of StripMall!
    let rail_diag_pt = |kv: f32| {
        let u = URBAN_RAIL_DIAGONAL_KU * URBAN_GRID_PERIOD_M + URBAN_GRID_PHASE_M;
        let v = kv * URBAN_GRID_PERIOD_M + URBAN_GRID_PHASE_M;
        let (s, c) = URBAN_GRID_ANGLE_RAD.sin_cos();
        [u * c - v * s, u * s + v * c]
    };
    let rail_main_ctrl: Vec<[f32; 2]> = vec![
        rail_diag_pt(-6.2), // Upper Urban right beside Fountain Square diagonal corridor
        rail_diag_pt(-4.5),
        rail_diag_pt(-2.8),
        rail_diag_pt(-1.0),
        rail_diag_pt(0.6),
        [455.0, 565.0],
        [345.0, 645.0],
        [185.0, 668.0],     // South of StripMall (225, 565)
        [15.0, 650.0],
        [-135.0, 595.0],
        [-215.0, 485.0],
        [-258.0, 325.0],    // West of GolfCourseClubhouse (-145, 335)
        [-272.0, 120.0],
        [-272.0, -145.0],   // West of HeritageAmphitheater (-185, -145)
        [-248.0, -355.0],
        [-155.0, -478.0],   // NW bend between Rurban & North Suburban
        [55.0, -505.0],
        [265.0, -498.0],
        [465.0, -458.0],
        [585.0, -385.0],    // NE Peri-Urban shoulder
        [675.0, -285.0],
        [755.0, -175.0],
    ];
    let rail_main = catmull_rom_resample(&rail_main_ctrl, RAIL_SUBDIVS, true);

    // True outer-perimeter Megalopolis rail loop encircling ALL of the Mega grid inside the coast.
    let rail_mega_ctrl: [[f32; 2]; 16] = [
        [1265.0, -605.0], // North boulevard terminus meeting the Orange Highway
        [1415.0, -600.0],
        [1545.0, -565.0], // Curves cleanly past ObservationDome (1550, -675)
        [1605.0, -465.0],
        [1638.0, -335.0],
        [1682.0, -185.0],
        [1695.0, -15.0],  // West of HistoricFort (1735, -10)
        [1680.0, 145.0],
        [1602.0, 222.0],  // North of CarnivalPier (1520, 285)
        [1485.0, 228.0],
        [1392.0, 185.0],
        [1350.0, 74.0],   // Clears Southern Coastal Crossing east embankment cleanly
        [1292.0, -55.0],
        [1204.0, -192.0], // Clears Central Suspension Bridge east embankment cleanly
        [1166.0, -342.0],
        [1108.0, -505.0], // Curves behind Northern Highway Bridge east landing into north boulevard
    ];
    let rail_mega = catmull_rom_resample(&rail_mega_ctrl, RAIL_SUBDIVS, true);

    let rail_main_len = closed_polyline_len(&rail_main);
    let rail_mega_len = closed_polyline_len(&rail_mega);

    // Cross-bay north rail bridge link routed cleanly north of Northern Highway Bridge (`bridges[0]`).
    let main_join = sample_closed_polyline(&rail_main, 0.84).0;
    let mega_join = sample_closed_polyline(&rail_mega, 0.00).0;
    let rail_cross_bay_link = catmull_rom_resample(
        &[
            main_join,
            [575.0, -425.0],
            [660.0, -540.0],
            [825.0, -638.0],
            [1015.0, -655.0],
            [1158.0, -622.0],
            mega_join,
        ],
        6,
        false,
    );

    // 6. Dense nested Suburban neighborhood graph matching reference map:
    //    North lobe loops + pond, Central 3 concentric curved streets wrapping green central park + pond,
    //    South Suburban coastal arc, 16 cul-de-sac bulbs, and dense aligned house lots.
    //    Collectors build first so Rurban cross-connectors snap to exact resampled curves before stations & lots.
    let culdesac_collectors = build_suburban_collectors(&highway);
    let rurban_north_start = nearest_point_on_polyline(&secondary_roads[9], [-108.0, -565.0]);
    secondary_roads[10] = catmull_rom_resample(
        &[rurban_north_start, [-12.0, -578.0], [82.0, -585.0]],
        SECONDARY_SUBDIVS,
        false,
    );
    let rurban_central_start = nearest_point_on_polyline(&secondary_roads[9], [-124.0, -85.0]);
    let rurban_central_end = nearest_point_on_polyline(&culdesac_collectors[0], [-22.0, -25.0]);
    secondary_roads[11] = catmull_rom_resample(
        &[rurban_central_start, [-68.0, -68.0], rurban_central_end],
        SECONDARY_SUBDIVS,
        false,
    );
    snap_open_road_junctions(&mut secondary_roads, &highway, &culdesac_collectors);

    // Canonical 10 rail stations placed clear of landmarks, highway, secondary roads, spires, and bridges.
    let station_defs = [
        ("Rurban North (Botanical)", RailLoopId::MainLoop, 0.66),
        ("Amphitheater Crossing", RailLoopId::MainLoop, 0.56),
        ("Golf Course Station", RailLoopId::MainLoop, 0.468),
        ("Strip Mall South", RailLoopId::MainLoop, 0.30),
        ("Peri-Urban Art Museum", RailLoopId::MainLoop, 0.115),
        ("Planetarium Junction", RailLoopId::MainLoop, 0.93),
        ("Lighthouse Terminal", RailLoopId::MegalopolisLoop, 0.96),
        ("Observation Dome Stop", RailLoopId::MegalopolisLoop, 0.11),
        ("Star Fort Overlook", RailLoopId::MegalopolisLoop, 0.37),
        ("Carnival Pier Express", RailLoopId::MegalopolisLoop, 0.54),
    ];
    let stations: Vec<RailStation> = station_defs
        .into_iter()
        .map(|(name, loop_id, t)| {
            let pts = match loop_id {
                RailLoopId::MainLoop => &rail_main,
                RailLoopId::MegalopolisLoop => &rail_mega,
            };
            let (p, dir) = sample_closed_polyline(pts, t);
            let (plat_x, plat_z, plat_yaw_rad) =
                compute_station_platform_pose(p, dir, &highway, &secondary_roads, &bridges);
            RailStation {
                name,
                loop_id,
                t,
                x: p[0],
                z: p[1],
                plat_x,
                plat_z,
                plat_yaw_rad,
            }
        })
        .collect();

    let (culdesac_stems, culdesac_bulbs, culdesac_lots) =
        build_suburban_stems_and_lots(&culdesac_collectors, &rail_main, &highway, &secondary_roads);

    // 6b. Connected, named Urban (`41.5 deg`, `70 m`) and Megalopolis (`31.0 deg`, `64 m`) street grids.
    let (urban_grid_streets, urban_grid_roads) = build_angled_grid_roads(
        "Urban",
        "urban",
        District::Urban,
        RoadCorridorKind::UrbanGrid,
        URBAN_GRID_ANGLE_RAD,
        URBAN_GRID_PERIOD_M,
        URBAN_GRID_PHASE_M,
        URBAN_GRID_BOUNDS_X_M,
        URBAN_GRID_BOUNDS_Z_M,
        &bridges,
        &highway,
        &secondary_roads[URBAN_ARTERIAL_START_IDX..MEGA_ARTERIAL_START_IDX],
        &stations,
    );
    let (mega_grid_streets, mega_grid_roads) = build_angled_grid_roads(
        "Mega",
        "mega",
        District::Megalopolis,
        RoadCorridorKind::MegaGrid,
        MEGA_GRID_ANGLE_RAD,
        MEGA_GRID_PERIOD_M,
        MEGA_GRID_PHASE_M,
        MEGA_GRID_BOUNDS_X_M,
        MEGA_GRID_BOUNDS_Z_M,
        &bridges,
        &highway,
        &secondary_roads[MEGA_ARTERIAL_START_IDX..],
        &stations,
    );

    NetworkLayout {
        river_main,
        river_branch_n,
        river_branch_s,
        waterfall_west,
        waterfall_east,
        ridge_cascade,
        highway,
        secondary_roads,
        secondary_road_meta,
        urban_grid_roads,
        mega_grid_roads,
        urban_grid_streets,
        mega_grid_streets,
        culdesac_collectors,
        culdesac_stems,
        culdesac_bulbs,
        culdesac_lots,
        rail_main,
        rail_mega,
        rail_cross_bay_link,
        rail_main_len,
        rail_mega_len,
        bridges,
        river_bridges,
        stations,
    }
}

#[inline]
fn grid_intersection_xz(ku: i32, kv: i32, angle_rad: f32, period_m: f32, phase_m: f32) -> [f32; 2] {
    let u = ku as f32 * period_m + phase_m;
    let v = kv as f32 * period_m + phase_m;
    let (s, c) = angle_rad.sin_cos();
    [u * c - v * s, u * s + v * c]
}

fn append_linear_segment(out: &mut Vec<[f32; 2]>, a: [f32; 2], b: [f32; 2], step_m: f32) {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let steps = ((len / step_m).ceil() as usize).max(1);
    let start_i = usize::from(!out.is_empty());
    for i in start_i..=steps {
        let t = i as f32 / steps as f32;
        out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
}

fn build_linear_polyline(knots: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    for w in knots.windows(2) {
        append_linear_segment(&mut out, w[0], w[1], GRID_LINEAR_RESAMPLE_STEP_M);
    }
    out
}

/// Build a perpendicular standalone river bridge centered on the closest point of `stream` to `target_xz`.
#[allow(clippy::too_many_arguments)]
fn build_perp_river_bridge(
    name: &'static str,
    slug: &'static str,
    stream: &[[f32; 2]],
    target_xz: [f32; 2],
    half_span_m: f32,
    arch_extra: f32,
    half_width: f32,
    approach_len_m: f32,
    is_highway: bool,
    flip_normal: bool,
) -> RiverBridgeSpec {
    let mut best_d_sq = f32::MAX;
    let mut center = target_xz;
    let mut tang = [1.0_f32, 0.0_f32];
    for w in stream.windows(2) {
        let abx = w[1][0] - w[0][0];
        let abz = w[1][1] - w[0][1];
        let len_sq = (abx * abx + abz * abz).max(1e-4);
        let t = (((target_xz[0] - w[0][0]) * abx + (target_xz[1] - w[0][1]) * abz) / len_sq)
            .clamp(0.0, 1.0);
        let px = w[0][0] + abx * t;
        let pz = w[0][1] + abz * t;
        let d_sq = (target_xz[0] - px).powi(2) + (target_xz[1] - pz).powi(2);
        if d_sq < best_d_sq {
            best_d_sq = d_sq;
            center = [px, pz];
            let l = len_sq.sqrt();
            tang = [abx / l, abz / l];
        }
    }
    let sign = if flip_normal { -1.0_f32 } else { 1.0_f32 };
    let nx = -tang[1] * sign;
    let nz = tang[0] * sign;
    RiverBridgeSpec {
        name,
        slug,
        start: [center[0] - nx * half_span_m, center[1] - nz * half_span_m],
        end: [center[0] + nx * half_span_m, center[1] + nz * half_span_m],
        deck_height: 0.0,
        arch_extra,
        half_width,
        approach_len_m,
        is_highway,
    }
}

#[inline]
fn river_bridge_unit_dir(spec: &RiverBridgeSpec) -> [f32; 2] {
    let dx = spec.end[0] - spec.start[0];
    let dz = spec.end[1] - spec.start[1];
    let len = dx.hypot(dz).max(1.0);
    [dx / len, dz / len]
}

fn river_bridge_touchdown_points_raw(spec: &RiverBridgeSpec) -> ([f32; 2], [f32; 2]) {
    let u = river_bridge_unit_dir(spec);
    (
        [
            spec.start[0] - u[0] * spec.approach_len_m,
            spec.start[1] - u[1] * spec.approach_len_m,
        ],
        [
            spec.end[0] + u[0] * spec.approach_len_m,
            spec.end[1] + u[1] * spec.approach_len_m,
        ],
    )
}

/// Finalize standalone river-bridge deck elevations after `landmark_pad_heights`, river water
/// profiles, and valley hydrology sculpting settle.
pub fn finalize_river_bridge_heights(map: &mut IslandMap) {
    let mut updated = Vec::with_capacity(map.river_bridges.len());
    for mut rb in map.river_bridges.iter().copied() {
        let mid_x = (rb.start[0] + rb.end[0]) * 0.5;
        let mid_z = (rb.start[1] + rb.end[1]) * 0.5;
        let (ts, te) = river_bridge_touchdown_points_raw(&rb);
        let hs = map.height_with_hydrology(rb.start[0], rb.start[1]);
        let he = map.height_with_hydrology(rb.end[0], rb.end[1]);
        let hts = map.height_with_hydrology(ts[0], ts[1]);
        let hte = map.height_with_hydrology(te[0], te[1]);
        let water_y = map.river_water_y(mid_x, mid_z);
        let clear = if rb.is_highway {
            RIVER_BRIDGE_DECK_CLEAR_HWY_M
        } else {
            RIVER_BRIDGE_DECK_CLEAR_LOCAL_M
        };
        rb.deck_height = hs.max(he).max(hts.max(hte)).max(water_y + clear);
        updated.push(rb);
    }
    map.river_bridges = updated;
}

/// Canonical west bay-channel shoreline X coordinate at `z`.
pub fn urban_west_channel_shore_x_pure(z: f32) -> Option<f32> {
    let start_x = channel_center_x(z) - channel_half_width(z) + 18.0;
    let mut x = start_x;
    while x > start_x - 360.0 {
        if land_mask(x, z) > 0.0 {
            let mut lo = x;
            let mut hi = x + 4.0;
            for _ in 0..4 {
                let mid = (lo + hi) * 0.5;
                if land_mask(mid, z) > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return Some(lo);
        }
        x -= 4.0;
    }
    None
}

pub(crate) fn near_urban_seawall_pure(x: f32, z: f32, margin_m: f32) -> bool {
    if !(-460.0..=360.0).contains(&z) {
        return false;
    }
    let approx_west_shore = channel_center_x(z) - channel_half_width(z);
    if x < approx_west_shore - 150.0 || x > approx_west_shore + 35.0 {
        return false;
    }
    let Some(sx) = urban_west_channel_shore_x_pure(z) else {
        return false;
    };
    let inland_w = if (-60.0..=340.0).contains(&z) {
        7.4
    } else {
        2.2
    };
    x >= sx - inland_w - margin_m && x <= sx + 0.8 + margin_m
}

/// Build the O(1) spatial-hashed road corridor index once during `IslandMap::new()`.
pub fn build_road_corridor_index(map: &IslandMap) -> RoadCorridorIndex {
    let mut segs = Vec::with_capacity(2560);
    let mut discs = Vec::with_capacity(map.culdesac_bulbs.len() + 1);

    let push_polyline = |segs: &mut Vec<CorridorSegment>,
                         pts: &[[f32; 2]],
                         kind: RoadCorridorKind,
                         smooth_passes: usize| {
        if pts.len() < 2 {
            return;
        }
        let prof = corridor_profile(kind);
        let base_ys: Vec<f32> = pts
            .iter()
            .map(|p| map.height_with_hydrology(p[0], p[1]).max(map.height_base_with_pads(p[0], p[1])))
            .collect();
        let mut ys = base_ys.clone();
        smooth_polyline_elevations(&mut ys, smooth_passes);
        for (y, base_y) in ys.iter_mut().zip(base_ys.iter()) {
            *y = y.clamp(base_y - 1.5, base_y + 1.5);
        }

        for i in 0..(pts.len() - 1) {
            let a = pts[i];
            let b = pts[i + 1];
            let mx = (a[0] + b[0]) * 0.5;
            let mz = (a[1] + b[1]) * 0.5;
            let mask_mid = land_mask(mx, mz);
            let mask_a = land_mask(a[0], a[1]);
            let mask_b = land_mask(b[0], b[1]);
            let (rd, rw, _) = map.river_dist(mx, mz);
            let near_bridge = map
                .bridges
                .iter()
                .any(|br| segment_dist(br.start, br.end, mx, mz) < br.half_width + 16.0);
            let near_river_bridge = map
                .river_bridges
                .iter()
                .any(|rb| segment_dist(rb.start, rb.end, mx, mz) < rb.half_width + 16.0);
            let near_cb = {
                let cb = LandmarkId::CoveredBridge.spec();
                (mx - cb.x).hypot(mz - cb.z) < 34.0
            };
            let skip_grading = mask_mid <= 0.005
                || mask_a <= 0.005
                || mask_b <= 0.005
                || rd < rw + 14.0
                || map.hydrology.road_and_lot_gate(mx, mz) < 0.25
                || near_bridge
                || near_river_bridge
                || near_cb;
            segs.push(CorridorSegment {
                a,
                b,
                y_a: ys[i],
                y_b: ys[i + 1],
                kind,
                asphalt_half_w_m: prof.asphalt_half_w_m(),
                outer_half_w_m: prof.outer_half_w_m(),
                grade_flat_half_w_m: prof.grade_flat_half_w_m(),
                grade_outer_half_w_m: prof.grade_outer_half_w_m(),
                priority: prof.priority,
                skip_grading,
                grade_only: false,
            });
        }
    };

    let push_rail_grade = |segs: &mut Vec<CorridorSegment>, pts: &[[f32; 2]], closed: bool| {
        let n = pts.len();
        if n < 2 {
            return;
        }
        let base_ys: Vec<f32> = pts
            .iter()
            .map(|p| map.height_with_hydrology(p[0], p[1]).max(map.height_base_with_pads(p[0], p[1])))
            .collect();
        let mut ys = base_ys.clone();
        smooth_polyline_elevations(&mut ys, ROADBED_SMOOTH_PASSES);
        for (y, base_y) in ys.iter_mut().zip(base_ys.iter()) {
            *y = y.clamp(base_y - 1.5, base_y + 1.5);
        }
        let seg_count = if closed { n } else { n - 1 };
        for i in 0..seg_count {
            let j = (i + 1) % n;
            let a = pts[i];
            let b = pts[j];
            let mx = (a[0] + b[0]) * 0.5;
            let mz = (a[1] + b[1]) * 0.5;
            let mask_mid = land_mask(mx, mz);
            let mask_a = land_mask(a[0], a[1]);
            let mask_b = land_mask(b[0], b[1]);
            let (rd, rw, _) = map.river_dist(mx, mz);
            let near_bridge = map
                .bridges
                .iter()
                .any(|br| segment_dist(br.start, br.end, mx, mz) < br.half_width + 16.0);
            let near_river_bridge = map
                .river_bridges
                .iter()
                .any(|rb| segment_dist(rb.start, rb.end, mx, mz) < rb.half_width + 16.0);
            let near_cb = {
                let cb = LandmarkId::CoveredBridge.spec();
                (mx - cb.x).hypot(mz - cb.z) < 34.0
            };
            let skip_grading = mask_mid <= 0.08
                || mask_a <= 0.08
                || mask_b <= 0.08
                || rd < rw + 14.0
                || near_bridge
                || near_river_bridge
                || near_cb;
            if skip_grading {
                continue;
            }
            segs.push(CorridorSegment {
                a,
                b,
                y_a: ys[i],
                y_b: ys[j],
                kind: RoadCorridorKind::FrontierTrail,
                asphalt_half_w_m: 0.0,
                outer_half_w_m: 0.0,
                grade_flat_half_w_m: RAIL_GRADE_FLAT_HALF_W_M,
                grade_outer_half_w_m: RAIL_GRADE_OUTER_HALF_W_M,
                priority: RAIL_GRADE_PRIORITY,
                skip_grading: false,
                grade_only: true,
            });
        }
    };

    push_polyline(&mut segs, &map.highway, RoadCorridorKind::Highway, ROADBED_SMOOTH_PASSES);
    for (idx, road) in map.secondary_roads.iter().enumerate() {
        push_polyline(&mut segs, road, map.secondary_road_meta[idx].kind, ROADBED_SMOOTH_PASSES);
    }
    for road in &map.urban_grid_roads {
        push_polyline(&mut segs, road, RoadCorridorKind::UrbanGrid, ROADBED_SMOOTH_PASSES);
    }
    for road in &map.mega_grid_roads {
        push_polyline(&mut segs, road, RoadCorridorKind::MegaGrid, ROADBED_SMOOTH_PASSES);
    }
    for c in &map.culdesac_collectors {
        push_polyline(&mut segs, c, RoadCorridorKind::Collector, ROADBED_SMOOTH_PASSES);
    }
    for s in &map.culdesac_stems {
        push_polyline(&mut segs, s, RoadCorridorKind::Stem, ROADBED_SMOOTH_PASSES);
    }
    push_rail_grade(&mut segs, &map.rail_main, true);
    push_rail_grade(&mut segs, &map.rail_mega, true);
    push_rail_grade(&mut segs, &map.rail_cross_bay_link, false);

    let bulb_prof = corridor_profile(RoadCorridorKind::Bulb);
    let stem_end_ys: Vec<f32> = map
        .culdesac_stems
        .iter()
        .map(|s| {
            let base_ys: Vec<f32> = s
                .iter()
                .map(|p| map.height_with_hydrology(p[0], p[1]).max(map.height_base_with_pads(p[0], p[1])))
                .collect();
            let mut ys = base_ys.clone();
            smooth_polyline_elevations(&mut ys, ROADBED_SMOOTH_PASSES);
            if let (Some(last_y), Some(last_base)) = (ys.last_mut(), base_ys.last()) {
                *last_y = last_y.clamp(last_base - 1.5, last_base + 1.5);
            }
            ys.last().copied().unwrap_or(0.0)
        })
        .collect();
    for (idx, b) in map.culdesac_bulbs.iter().enumerate() {
        let y = stem_end_ys
            .get(idx)
            .copied()
            .unwrap_or_else(|| map.height_with_hydrology(b.x, b.z).max(map.height_base_with_pads(b.x, b.z)));
        discs.push(CorridorDisc {
            x: b.x,
            z: b.z,
            y,
            kind: RoadCorridorKind::Bulb,
            asphalt_radius_m: b.radius_m,
            outer_radius_m: b.radius_m + bulb_prof.inner_curb_w_m,
            grade_flat_radius_m: b.radius_m + bulb_prof.inner_curb_w_m + bulb_prof.grade_flat_extra_m,
            grade_outer_radius_m: b.radius_m
                + bulb_prof.inner_curb_w_m
                + bulb_prof.grade_flat_extra_m
                + bulb_prof.grade_outer_extra_m,
            priority: bulb_prof.priority,
        });
    }
    if let Some(&h0) = map.highway.first() {
        let turn_prof = corridor_profile(RoadCorridorKind::Turnaround);
        let r = NORTH_HIGHWAY_TURNAROUND_RADIUS_M;
        discs.push(CorridorDisc {
            x: h0[0],
            z: h0[1],
            y: map.height_with_hydrology(h0[0], h0[1]),
            kind: RoadCorridorKind::Turnaround,
            asphalt_radius_m: r,
            outer_radius_m: r + turn_prof.inner_curb_w_m,
            grade_flat_radius_m: r + turn_prof.inner_curb_w_m + turn_prof.grade_flat_extra_m,
            grade_outer_radius_m: r
                + turn_prof.inner_curb_w_m
                + turn_prof.grade_flat_extra_m
                + turn_prof.grade_outer_extra_m,
            priority: turn_prof.priority,
        });
    }

    RoadCorridorIndex::build(segs, discs)
}

/// Unit direction vector pointing from `spec.start` toward `spec.end`.
#[inline]
pub fn bridge_unit_dir(spec: &BridgeSpec) -> [f32; 2] {
    let dx = spec.end[0] - spec.start[0];
    let dz = spec.end[1] - spec.start[1];
    let len = dx.hypot(dz).max(1.0);
    [dx / len, dz / len]
}

/// World-space XZ touchdown points where solid bridge embankment ramps meet ground roads.
#[inline]
pub fn bridge_touchdown_points(spec: &BridgeSpec) -> ([f32; 2], [f32; 2]) {
    let u = bridge_unit_dir(spec);
    (
        [
            spec.start[0] - u[0] * BRIDGE_APPROACH_LEN_M,
            spec.start[1] - u[1] * BRIDGE_APPROACH_LEN_M,
        ],
        [
            spec.end[0] + u[0] * BRIDGE_APPROACH_LEN_M,
            spec.end[1] + u[1] * BRIDGE_APPROACH_LEN_M,
        ],
    )
}

fn snap_bridge_abutments(mut spec: BridgeSpec) -> BridgeSpec {
    let dx = spec.end[0] - spec.start[0];
    let dz = spec.end[1] - spec.start[1];
    let len = dx.hypot(dz).max(1.0);
    let ux = dx / len;
    let uz = dz / len;
    let mid_x = (spec.start[0] + spec.end[0]) * 0.5;
    let mid_z = (spec.start[1] + spec.end[1]) * 0.5;

    let start_shore = find_shore_along_ray(mid_x, mid_z, -ux, -uz, len * 0.95);
    let end_shore = find_shore_along_ray(mid_x, mid_z, ux, uz, len * 0.95);

    if let Some(d) = start_shore {
        let inland = d + BRIDGE_ABUTMENT_INLAND_M;
        spec.start = [mid_x - ux * inland, mid_z - uz * inland];
    }
    if let Some(d) = end_shore {
        let inland = d + BRIDGE_ABUTMENT_INLAND_M;
        spec.end = [mid_x + ux * inland, mid_z + uz * inland];
    }
    spec
}

fn find_shore_along_ray(ox: f32, oz: f32, dx: f32, dz: f32, max_dist: f32) -> Option<f32> {
    let step = 4.0_f32;
    let mut dist = 0.0_f32;
    while dist < max_dist {
        let x = ox + dx * dist;
        let z = oz + dz * dist;
        if land_mask(x, z) > 0.0 {
            let mut lo = (dist - step).max(0.0);
            let mut hi = dist;
            for _ in 0..4 {
                let m = (lo + hi) * 0.5;
                if land_mask(ox + dx * m, oz + dz * m) > 0.0 {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            return Some(hi);
        }
        dist += step;
    }
    None
}

fn snap_open_road_junctions(
    secondary_roads: &mut [Vec<[f32; 2]>],
    highway: &[[f32; 2]],
    collectors: &[Vec<[f32; 2]>],
) {
    const MAX_SNAP_M: f32 = 12.0;
    let snap_end = |pts: &mut Vec<[f32; 2]>, at_start: bool, target: &[[f32; 2]]| {
        let Some(&ep) = (if at_start { pts.first() } else { pts.last() }) else {
            return;
        };
        let snapped = nearest_point_on_polyline(target, ep);
        let d = (snapped[0] - ep[0]).hypot(snapped[1] - ep[1]);
        if d > 0.01 && d <= MAX_SNAP_M {
            if at_start {
                pts[0] = snapped;
            } else if let Some(last) = pts.last_mut() {
                *last = snapped;
            }
        }
    };

    // Rural Orchard Lane: start onto Rural North Farm Road, end onto Rurban Parkway.
    let sec2 = secondary_roads[2].clone();
    let sec9 = secondary_roads[9].clone();
    snap_end(&mut secondary_roads[3], true, &sec2);
    snap_end(&mut secondary_roads[3], false, &sec9);
    // Rural Field Cross-Road, Scenic Falls Spur (start only — keeps creek bridge untouched), Kayak Spur (start only).
    snap_end(&mut secondary_roads[6], true, highway);
    snap_end(&mut secondary_roads[6], false, highway);
    snap_end(&mut secondary_roads[7], true, highway);
    snap_end(&mut secondary_roads[8], true, highway);
    // Rurban South Suburban Connector: snap both ends cleanly onto Rurban Parkway and outer Suburban collector.
    snap_end(&mut secondary_roads[12], true, &sec9);
    snap_end(&mut secondary_roads[12], false, &collectors[0]);
}

fn nearest_point_on_polyline(pts: &[[f32; 2]], target: [f32; 2]) -> [f32; 2] {
    let mut best_d_sq = f32::MAX;
    let mut best = target;
    for w in pts.windows(2) {
        let abx = w[1][0] - w[0][0];
        let abz = w[1][1] - w[0][1];
        let len_sq = (abx * abx + abz * abz).max(1e-6);
        let t = (((target[0] - w[0][0]) * abx + (target[1] - w[0][1]) * abz) / len_sq)
            .clamp(0.0, 1.0);
        let px = w[0][0] + abx * t;
        let pz = w[0][1] + abz * t;
        let d_sq = (target[0] - px).powi(2) + (target[1] - pz).powi(2);
        if d_sq < best_d_sq {
            best_d_sq = d_sq;
            best = [px, pz];
        }
    }
    best
}

fn build_suburban_collectors(highway: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
    // 9 curved residential collectors creating the dense nested Suburban loops from the reference map:
    //   0: Outer west crescent (hugging Rurban/Suburban seam N->S)
    //   1: Mid nested curved residential loop (west & south of Central Park)
    //   2: Inner nested curved street wrapping west/south border of Central Park
    //   3: East Suburban parkside spine (separating Central Park from Peri-Urban commercial strip)
    //   4: Central cross-connector linking west Rurban edge -> Central Park cul-de-sac
    //   5: South inner loop closing the bottom Suburban concentric arcs
    //   6: North coastal outer loop (north of rail_main, enclosing suburban_north_pond)
    //   7: North coastal inner street crossing past suburban_north_pond
    //   8: South Suburban coastal arc south of rail_main
    let c3_end = nearest_point_on_polyline(highway, [345.0, 488.0]);
    let c3 = catmull_rom_resample(
        &[
            [465.0, -458.0], // Joins Collector 7 end cleanly
            [412.0, -395.0],
            [395.0, -310.0],
            [392.0, -135.0],
            [385.0, 65.0],
            [385.0, 240.0],
            [365.0, 420.0],
            c3_end,
        ],
        5,
        false,
    );
    let c0_end = nearest_point_on_polyline(&c3, [385.0, 345.0]);
    let c0 = catmull_rom_resample(
        &[
            [115.0, -490.0],
            [45.0, -345.0],
            [-12.0, -175.0],
            [-28.0, 20.0],
            [-10.0, 225.0],
            [42.0, 395.0],
            [160.0, 448.0],
            [300.0, 425.0],
            c0_end,
        ],
        5,
        false,
    );
    let c1 = catmull_rom_resample(
        &[
            [115.0, -490.0], // Joins Collector 1 / Collector 7 cleanly
            [185.0, -455.0], // Interior knot keeps Stem 5 attached at 0 m
            [95.0, -320.0],
            [38.0, -165.0],
            [24.0, 30.0],
            [48.0, 215.0],
            [105.0, 355.0],
            [215.0, 388.0],
            [325.0, 355.0],
            [385.0, 240.0], // Exact knot on Collector 4
        ],
        5,
        false,
    );
    let c4 = catmull_rom_resample(
        &[
            [-28.0, 20.0],
            [24.0, 30.0],
            [78.0, -10.0],
            [148.0, 12.0],
        ],
        5,
        false,
    );
    let c5_end = nearest_point_on_polyline(&c3, [385.0, 205.0]);
    let c5 = catmull_rom_resample(
        &[
            [48.0, 215.0],
            [145.0, 195.0],
            [285.0, 195.0],
            c5_end,
        ],
        5,
        false,
    );
    let c2_end = nearest_point_on_polyline(&c5, [328.0, 198.0]);
    let c2 = catmull_rom_resample(
        &[
            [395.0, -310.0], // Joins Collector 4 cleanly north of Central Park
            [265.0, -305.0],
            [155.0, -290.0], // Interior knot keeps Stem 6 attached at 0 m
            [92.0, -175.0],
            [78.0, -10.0],
            [105.0, 155.0],
            [185.0, 295.0],
            [295.0, 295.0],
            c2_end,
        ],
        5,
        false,
    );
    let c6 = catmull_rom_resample(
        &[
            [115.0, -490.0],
            [82.0, -585.0],
            [110.0, -688.0],
            [225.0, -765.0],
            [365.0, -745.0],
            [485.0, -675.0],
            [525.0, -565.0],
            [465.0, -458.0],
        ],
        5,
        false,
    );
    let c7 = catmull_rom_resample(
        &[
            [82.0, -585.0],
            [195.0, -650.0],
            [325.0, -685.0],
            [445.0, -660.0],
            [525.0, -565.0],
        ],
        5,
        false,
    );
    let c8_start = nearest_point_on_polyline(highway, [-47.7, 529.1]);
    let c8_end = nearest_point_on_polyline(highway, [458.0, 437.0]);
    let c8 = catmull_rom_resample(
        &[
            c8_start,
            [-45.0, 565.0],
            [-35.0, 685.0],
            [55.0, 765.0],
            [195.0, 795.0],
            [335.0, 768.0],
            [450.0, 695.0],
            [495.0, 585.0],
            [495.0, 500.0],
            c8_end,
        ],
        5,
        false,
    );
    vec![c0, c1, c2, c3, c4, c5, c6, c7, c8]
}

fn build_suburban_stems_and_lots(
    collectors: &[Vec<[f32; 2]>],
    rail_main: &[[f32; 2]],
    highway: &[[f32; 2]],
    secondary_roads: &[Vec<[f32; 2]>],
) -> (Vec<Vec<[f32; 2]>>, Vec<CulDeSacBulb>, Vec<CulDeSacLot>) {
    // 16 cul-de-sac stems terminating in 14–18 m circular bulbs (10 central/parkside, 4 north, 2 south).
    let stem14_start = nearest_point_on_polyline(&collectors[8], [145.0, 785.0]);
    let stem15_start = nearest_point_on_polyline(&collectors[8], [325.0, 768.0]);
    let stem_defs: [([f32; 2], [f32; 2], [f32; 2], f32); 16] = [
        // Central Suburban & parkside pockets (10 bulbs)
        ([148.0, 12.0], [170.0, -25.0], [172.0, -65.0], 15.0),
        ([392.0, -135.0], [348.0, -132.0], [312.0, -125.0], 15.5),
        ([385.0, 65.0], [342.0, 62.0], [308.0, 52.0], 15.0),
        ([395.0, -310.0], [348.0, -315.0], [312.0, -330.0], 15.5),
        ([185.0, -455.0], [225.0, -420.0], [262.0, -412.0], 16.0),
        ([155.0, -290.0], [198.0, -268.0], [235.0, -280.0], 15.0),
        ([105.0, 155.0], [148.0, 132.0], [182.0, 120.0], 15.0),
        ([185.0, 295.0], [185.0, 255.0], [185.0, 232.0], 15.0),
        ([295.0, 295.0], [282.0, 326.0], [268.0, 348.0], 14.5),
        ([215.0, 388.0], [218.0, 412.0], [222.0, 422.0], 14.5),
        // North Suburban coastal lobe (4 bulbs)
        ([110.0, -688.0], [155.0, -695.0], [192.0, -698.0], 15.0),
        ([225.0, -765.0], [232.0, -722.0], [240.0, -695.0], 15.5),
        ([365.0, -745.0], [348.0, -722.0], [328.0, -716.0], 14.5),
        ([485.0, -675.0], [452.0, -645.0], [435.0, -622.0], 14.5),
        // South Suburban coastal arc (2 bulbs, snapped directly onto Collector 9)
        (stem14_start, [148.0, 745.0], [152.0, 718.0], 15.0),
        (stem15_start, [315.0, 728.0], [305.0, 698.0], 15.0),
    ];

    let mut stems = Vec::with_capacity(stem_defs.len());
    let mut bulbs = Vec::with_capacity(stem_defs.len());
    for (p0, p1, p2, radius_m) in stem_defs {
        stems.push(catmull_rom_resample(&[p0, p1, p2], 4, false));
        bulbs.push(CulDeSacBulb {
            x: p2[0],
            z: p2[1],
            radius_m,
        });
    }

    // Generate dense driveway-oriented house lots around bulbs and BOTH sides of every curved collector.
    let mut lots = Vec::new();
    for (stem, bulb) in stems.iter().zip(bulbs.iter()) {
        let prev = stem[stem.len().saturating_sub(2)];
        let entry_ang = (prev[1] - bulb.z).atan2(prev[0] - bulb.x);
        let ring_r = bulb.radius_m + 13.0;
        for i in 0..CULDESAC_BULB_LOT_COUNT {
            let spread = (i as f32 + 0.5) / CULDESAC_BULB_LOT_COUNT as f32;
            let ang = entry_ang + 0.65 + spread * (std::f32::consts::TAU - 1.30);
            let lx = bulb.x + ang.cos() * ring_r;
            let lz = bulb.z + ang.sin() * ring_r;
            if !is_suburban_lot_clear(
                lx,
                lz,
                collectors,
                &stems,
                &bulbs,
                &lots,
                rail_main,
                highway,
                secondary_roads,
            ) {
                continue;
            }
            let yaw_rad = (bulb.x - lx).atan2(bulb.z - lz);
            lots.push(CulDeSacLot {
                x: lx,
                z: lz,
                yaw_rad,
            });
        }
    }

    // Pack aligned houses densely along EVERY curved Suburban collector (skipping the green Central Park lawn interior).
    for c in collectors {
        let mut accum = 0.0_f32;
        for w in c.windows(2) {
            let a = w[0];
            let b = w[1];
            let seg_len = (b[0] - a[0]).hypot(b[1] - a[1]);
            accum += seg_len;
            if accum < CULDESAC_COLLECTOR_LOT_STEP_M || seg_len < 0.1 {
                continue;
            }
            accum = 0.0;
            let tx = (b[0] - a[0]) / seg_len;
            let tz = (b[1] - a[1]) / seg_len;
            let nx = -tz;
            let nz = tx;
            let mx = (a[0] + b[0]) * 0.5;
            let mz = (a[1] + b[1]) * 0.5;
            for side in [-1.0_f32, 1.0_f32] {
                let lx = mx + nx * side * 16.5;
                let lz = mz + nz * side * 16.5;
                // Keep the lush Central Park & pond meadow green and open.
                let park_dx = (lx - 245.0) / 105.0;
                let park_dz = (lz + 105.0) / 145.0;
                if park_dx * park_dx + park_dz * park_dz < 0.85 {
                    continue;
                }
                if is_suburban_lot_clear(
                    lx,
                    lz,
                    collectors,
                    &stems,
                    &bulbs,
                    &lots,
                    rail_main,
                    highway,
                    secondary_roads,
                ) {
                    let yaw_rad = (mx - lx).atan2(mz - lz);
                    lots.push(CulDeSacLot {
                        x: lx,
                        z: lz,
                        yaw_rad,
                    });
                }
            }
        }
    }

    (stems, bulbs, lots)
}

#[allow(clippy::too_many_arguments)]
fn is_suburban_lot_clear(
    x: f32,
    z: f32,
    collectors: &[Vec<[f32; 2]>],
    stems: &[Vec<[f32; 2]>],
    bulbs: &[CulDeSacBulb],
    existing: &[CulDeSacLot],
    rail_main: &[[f32; 2]],
    highway: &[[f32; 2]],
    secondary_roads: &[Vec<[f32; 2]>],
) -> bool {
    if land_mask(x, z) < 0.05 {
        return false;
    }
    // Keep houses clear of the two Suburban ponds.
    for &(px, pz, rx, rz) in &[(398.0_f32, -618.0_f32, 34.0_f32, 40.0_f32), (225.0, -195.0, 42.0, 30.0)] {
        let dx = (x - px) / rx;
        let dz = (z - pz) / rz;
        if dx * dx + dz * dz < 1.0 {
            return false;
        }
    }
    let coll_outer = corridor_profile(RoadCorridorKind::Collector).outer_half_w_m();
    let stem_outer = corridor_profile(RoadCorridorKind::Stem).outer_half_w_m();
    let bulb_curb = corridor_profile(RoadCorridorKind::Bulb).inner_curb_w_m;
    let hwy_outer = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m();
    let sec_outer = corridor_profile(RoadCorridorKind::SecondarySuburban).outer_half_w_m();
    const HOUSE_CLEAR_M: f32 = 6.2;

    if polyline_dist(rail_main, x, z, true) < 10.0
        || polyline_dist(highway, x, z, false) < hwy_outer + HOUSE_CLEAR_M
    {
        return false;
    }
    for r in secondary_roads {
        if polyline_dist(r, x, z, false) < sec_outer + 5.8 {
            return false;
        }
    }
    for spec in LANDMARKS.iter() {
        let min_r = spec.id.building_clear_radius_m() + 10.0;
        let dx = x - spec.x;
        let dz = z - spec.z;
        if dx * dx + dz * dz < min_r * min_r {
            return false;
        }
    }
    for c in collectors {
        if polyline_dist(c, x, z, false) < coll_outer + 5.8 {
            return false;
        }
    }
    for s in stems {
        if polyline_dist(s, x, z, false) < stem_outer + 5.8 {
            return false;
        }
    }
    for b in bulbs {
        let dx = x - b.x;
        let dz = z - b.z;
        let min_r = b.radius_m + bulb_curb + 6.5;
        if dx * dx + dz * dz < min_r * min_r {
            return false;
        }
    }
    for other in existing {
        let dx = x - other.x;
        let dz = z - other.z;
        if dx * dx + dz * dz < CULDESAC_MIN_LOT_SPACING_M * CULDESAC_MIN_LOT_SPACING_M {
            return false;
        }
    }
    true
}

fn compute_station_platform_pose(
    track_xz: [f32; 2],
    dir_xz: [f32; 2],
    highway: &[[f32; 2]],
    secondary_roads: &[Vec<[f32; 2]>],
    bridges: &[BridgeSpec; 3],
) -> (f32, f32, f32) {
    let yaw = dir_xz[0].atan2(dir_xz[1]);
    let right_x = dir_xz[1];
    let right_z = -dir_xz[0];
    let score_side = |side: f32| -> f32 {
        let cx = track_xz[0] + right_x * side * STATION_LATERAL_OFFSET_M;
        let cz = track_xz[1] + right_z * side * STATION_LATERAL_OFFSET_M;
        let mask = land_mask(cx, cz);
        let mut score = mask * 40.0;
        if mask <= 0.06 {
            score -= 500.0;
        }
        let hd = polyline_dist(highway, cx, cz, false);
        if hd < 14.0 {
            score -= (14.0 - hd) * 20.0;
        }
        for r in secondary_roads {
            let sd = polyline_dist(r, cx, cz, false);
            if sd < 10.0 {
                score -= (10.0 - sd) * 20.0;
            }
        }
        for spec in LANDMARKS.iter() {
            let min_r = spec.id.building_clear_radius_m() + 10.5;
            let d = (cx - spec.x).hypot(cz - spec.z);
            if d < min_r {
                score -= (min_r - d) * 25.0;
            }
        }
        for b in bridges {
            let (ts, te) = bridge_touchdown_points(b);
            let bd = segment_dist(ts, te, cx, cz);
            if bd < b.half_width + 12.0 {
                score -= 200.0;
            }
        }
        score
    };
    let side = if score_side(1.0) >= score_side(-1.0) {
        1.0_f32
    } else {
        -1.0_f32
    };
    let cx = track_xz[0] + right_x * side * STATION_LATERAL_OFFSET_M;
    let cz = track_xz[1] + right_z * side * STATION_LATERAL_OFFSET_M;
    let placed_yaw = if side >= 0.0 { yaw } else { yaw + PI };
    (cx, cz, placed_yaw)
}

/// Returns `true` when world `(x, z)` lies within `pad_m` of `station`'s oriented platform footprint.
#[inline]
pub fn station_platform_contains(station: &RailStation, x: f32, z: f32, pad_m: f32) -> bool {
    let dx = x - station.plat_x;
    let dz = z - station.plat_z;
    let (s, c) = station.plat_yaw_rad.sin_cos();
    let lx = (dx * c - dz * s).abs();
    let lz = (dx * s + dz * c).abs();
    lx < STATION_HALF_W_M + pad_m && lz < STATION_HALF_L_M + pad_m
}

#[derive(Clone, Copy)]
struct GridInterval {
    is_u_line: bool,
    k_fixed: i32,
    s_start: f32,
    s_end: f32,
}

#[allow(clippy::too_many_arguments)]
fn build_angled_grid_roads(
    name_prefix: &str,
    slug_prefix: &str,
    target_district: District,
    corridor_kind: RoadCorridorKind,
    angle_rad: f32,
    period_m: f32,
    phase_m: f32,
    bounds_x_m: [f32; 2],
    bounds_z_m: [f32; 2],
    bridges: &[BridgeSpec; 3],
    highway: &[[f32; 2]],
    arterials: &[Vec<[f32; 2]>],
    stations: &[RailStation],
) -> (Vec<GridStreetSpec>, Vec<Vec<[f32; 2]>>) {
    let prof = corridor_profile(corridor_kind);
    let outer_hw = prof.outer_half_w_m();
    let (sin_a, cos_a) = angle_rad.sin_cos();
    let to_world = |u: f32, v: f32| -> [f32; 2] { [u * cos_a - v * sin_a, u * sin_a + v * cos_a] };

    let mut u_min = f32::INFINITY;
    let mut u_max = f32::NEG_INFINITY;
    let mut v_min = f32::INFINITY;
    let mut v_max = f32::NEG_INFINITY;
    for x in bounds_x_m {
        for z in bounds_z_m {
            let p = rotate_grid_xz(x, z, angle_rad);
            u_min = u_min.min(p[0]);
            u_max = u_max.max(p[0]);
            v_min = v_min.min(p[1]);
            v_max = v_max.max(p[1]);
        }
    }

    let mut raw_spans: Vec<GridInterval> = Vec::new();
    for is_u_line in [true, false] {
        let (a_min, a_max, b_min, b_max) = if is_u_line {
            (u_min, u_max, v_min, v_max)
        } else {
            (v_min, v_max, u_min, u_max)
        };
        let k0 = ((a_min - phase_m) / period_m).floor() as i32;
        let k1 = ((a_max - phase_m) / period_m).ceil() as i32;
        for k in k0..=k1 {
            let fixed = k as f32 * period_m + phase_m;
            let (dir_x, dir_z, norm_x, norm_z) = if is_u_line {
                (-sin_a, cos_a, cos_a, sin_a)
            } else {
                (cos_a, sin_a, -sin_a, cos_a)
            };
            let mut span_start: Option<f32> = None;
            let mut prev_s = b_min;
            let mut sweep = b_min;
            while sweep <= b_max {
                let pt = if is_u_line {
                    to_world(fixed, sweep)
                } else {
                    to_world(sweep, fixed)
                };
                let clear = is_grid_corridor_clear(
                    pt[0],
                    pt[1],
                    dir_x,
                    dir_z,
                    norm_x,
                    norm_z,
                    outer_hw,
                    target_district,
                    bridges,
                    highway,
                    arterials,
                    stations,
                );
                if clear {
                    if span_start.is_none() {
                        span_start = Some(sweep);
                    }
                    prev_s = sweep;
                } else if let Some(s0) = span_start.take() {
                    if prev_s - s0 >= period_m {
                        raw_spans.push(GridInterval {
                            is_u_line,
                            k_fixed: k,
                            s_start: s0,
                            s_end: prev_s,
                        });
                    }
                }
                sweep += GRID_MARCH_STEP_M;
            }
            if let Some(s0) = span_start
                && prev_s - s0 >= period_m
            {
                raw_spans.push(GridInterval {
                    is_u_line,
                    k_fixed: k,
                    s_start: s0,
                    s_end: prev_s,
                });
            }
        }
    }

    let contact_tol_m = outer_hw + GRID_ARTERIAL_CONTACT_EXTRA_M;
    let mut trimmed = raw_spans;
    for _ in 0..GRID_MAX_PRUNE_ITERS {
        let next = trim_and_prune_grid_spans(
            &trimmed,
            angle_rad,
            period_m,
            phase_m,
            highway,
            arterials,
            contact_tol_m,
        );
        let changed = next.len() != trimmed.len()
            || next.iter().zip(trimmed.iter()).any(|(a, b)| {
                a.is_u_line != b.is_u_line
                    || a.k_fixed != b.k_fixed
                    || (a.s_start - b.s_start).abs() > 1e-3
                    || (a.s_end - b.s_end).abs() > 1e-3
            });
        trimmed = next;
        if !changed {
            break;
        }
    }

    let asphalt_hw = prof.asphalt_half_w_m();
    let mut flat = Vec::with_capacity(trimmed.len());
    let mut streets: Vec<GridStreetSpec> = Vec::new();
    for sp in trimmed {
        let fixed = sp.k_fixed as f32 * period_m + phase_m;
        let (dir_x, dir_z, norm_x, norm_z) = if sp.is_u_line {
            (-sin_a, cos_a, cos_a, sin_a)
        } else {
            (cos_a, sin_a, -sin_a, cos_a)
        };
        let to_s_world = |s: f32| {
            if sp.is_u_line {
                to_world(fixed, s)
            } else {
                to_world(s, fixed)
            }
        };
        // Extend grid endpoints past perpendicular centerline intersections by asphalt_half_w_m
        // (clamped strictly on dry, obstacle-free land inside target_district) to close L-corner V-notches.
        let mut s_start_ext = sp.s_start;
        let mut s_end_ext = sp.s_end;
        let step_ext = 0.5_f32;
        for (is_start, target) in [(true, &mut s_start_ext), (false, &mut s_end_ext)] {
            let sign = if is_start { -1.0_f32 } else { 1.0_f32 };
            let base_s = *target;
            let mut ext = asphalt_hw;
            while ext > 0.0 {
                let cand_s = base_s + sign * ext;
                let pt = to_s_world(cand_s);
                if is_grid_corridor_clear(
                    pt[0],
                    pt[1],
                    dir_x,
                    dir_z,
                    norm_x,
                    norm_z,
                    outer_hw,
                    target_district,
                    bridges,
                    highway,
                    arterials,
                    stations,
                ) {
                    *target = cand_s;
                    break;
                }
                ext -= step_ext;
            }
        }
        let a = to_s_world(s_start_ext);
        let b = to_s_world(s_end_ext);
        if open_polyline_len(&[a, b]) >= period_m - 0.5 {
            let mut poly = Vec::new();
            append_linear_segment(&mut poly, a, b, GRID_LINEAR_RESAMPLE_STEP_M);
            flat.push(poly.clone());
            if let Some(spec) = streets
                .iter_mut()
                .find(|s| s.is_u_line == sp.is_u_line && s.grid_k == sp.k_fixed)
            {
                spec.spans.push(poly);
            } else {
                let axis = if sp.is_u_line { "U" } else { "V" };
                let axis_slug = if sp.is_u_line { "u" } else { "v" };
                let k_slug = if sp.k_fixed < 0 {
                    format!("m{}", -sp.k_fixed)
                } else {
                    sp.k_fixed.to_string()
                };
                streets.push(GridStreetSpec {
                    name: format!("{name_prefix} {axis} {k}", k = sp.k_fixed),
                    slug: format!("{slug_prefix}_grid_{axis_slug}_{k_slug}"),
                    is_u_line: sp.is_u_line,
                    grid_k: sp.k_fixed,
                    spans: vec![poly],
                });
            }
        }
    }
    (streets, flat)
}

fn trim_and_prune_grid_spans(
    raw_spans: &[GridInterval],
    angle_rad: f32,
    period_m: f32,
    phase_m: f32,
    highway: &[[f32; 2]],
    arterials: &[Vec<[f32; 2]>],
    contact_tol_m: f32,
) -> Vec<GridInterval> {
    let (sin_a, cos_a) = angle_rad.sin_cos();
    let to_world = |u: f32, v: f32| -> [f32; 2] { [u * cos_a - v * sin_a, u * sin_a + v * cos_a] };
    let contact_tol_sq = contact_tol_m * contact_tol_m;
    let mut out = Vec::with_capacity(raw_spans.len());

    for &sp in raw_spans {
        let fixed = sp.k_fixed as f32 * period_m + phase_m;
        let k_perp_lo = ((sp.s_start - phase_m) / period_m).ceil() as i32;
        let k_perp_hi = ((sp.s_end - phase_m) / period_m).floor() as i32;

        let mut hit_min = f32::INFINITY;
        let mut hit_max = f32::NEG_INFINITY;
        let mut hit_count = 0usize;

        for kp in k_perp_lo..=k_perp_hi {
            let s_cross = kp as f32 * period_m + phase_m;
            let has_perp = raw_spans.iter().any(|o| {
                o.is_u_line != sp.is_u_line
                    && o.k_fixed == kp
                    && fixed >= o.s_start - 0.5
                    && fixed <= o.s_end + 0.5
            });
            let wp = if sp.is_u_line {
                to_world(fixed, s_cross)
            } else {
                to_world(s_cross, fixed)
            };
            let touches_road = has_perp
                || polyline_dist_sq(highway, wp[0], wp[1], false) <= contact_tol_sq
                || arterials
                    .iter()
                    .any(|r| polyline_dist_sq(r, wp[0], wp[1], false) <= contact_tol_sq);
            if touches_road {
                hit_min = hit_min.min(s_cross);
                hit_max = hit_max.max(s_cross);
                hit_count += 1;
            }
        }

        if hit_count >= 2 && hit_max - hit_min >= period_m - 0.5 {
            out.push(GridInterval {
                is_u_line: sp.is_u_line,
                k_fixed: sp.k_fixed,
                s_start: hit_min,
                s_end: hit_max,
            });
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn is_grid_corridor_clear(
    x: f32,
    z: f32,
    dir_x: f32,
    dir_z: f32,
    norm_x: f32,
    norm_z: f32,
    outer_hw: f32,
    target_district: District,
    bridges: &[BridgeSpec; 3],
    highway: &[[f32; 2]],
    arterials: &[Vec<[f32; 2]>],
    stations: &[RailStation],
) -> bool {
    for side in [-1.0_f32, 0.0_f32, 1.0_f32] {
        let px = x + norm_x * side * outer_hw;
        let pz = z + norm_z * side * outer_hw;
        if land_mask(px, pz) <= GRID_MIN_LAND_MASK {
            return false;
        }
        if classify_district_at(px, pz) != target_district {
            return false;
        }
        if target_district == District::Urban
            && near_urban_seawall_pure(px, pz, GRID_SEAWALL_CLEAR_MARGIN_M)
        {
            return false;
        }
    }
    let eps = 4.0_f32;
    let hl = raw_height_with_mask(x - eps, z, land_mask(x - eps, z));
    let hr = raw_height_with_mask(x + eps, z, land_mask(x + eps, z));
    let hd = raw_height_with_mask(x, z - eps, land_mask(x, z - eps));
    let hu = raw_height_with_mask(x, z + eps, land_mask(x, z + eps));
    let grade = ((hr - hl) / (2.0 * eps)).hypot((hu - hd) / (2.0 * eps));
    if grade > GRID_MAX_TERRAIN_GRADE {
        return false;
    }
    for st in stations {
        if station_platform_contains(st, x, z, outer_hw + GRID_STATION_CLEAR_MARGIN_M) {
            return false;
        }
    }
    for spec in LANDMARKS.iter() {
        let cr = spec.id.building_clear_radius_m();
        if cr <= 0.0 {
            continue;
        }
        let min_r = cr + outer_hw + GRID_LANDMARK_CLEAR_MARGIN_M;
        let dx = x - spec.x;
        let dz = z - spec.z;
        if dx * dx + dz * dz < min_r * min_r {
            return false;
        }
    }
    for b in bridges {
        let dx = b.end[0] - b.start[0];
        let dz = b.end[1] - b.start[1];
        let span_len = dx.hypot(dz).max(1.0);
        let ux = dx / span_len;
        let uz = dz / span_len;
        let rx = x - b.start[0];
        let rz = z - b.start[1];
        let s_m = rx * ux + rz * uz;
        if s_m < -BRIDGE_APPROACH_LEN_M - GRID_BRIDGE_END_PAD_M
            || s_m > span_len + BRIDGE_APPROACH_LEN_M + GRID_BRIDGE_END_PAD_M
        {
            continue;
        }
        let lat_m = (rx * (-uz) + rz * ux).abs();
        if lat_m < b.half_width + outer_hw + GRID_BRIDGE_CLEAR_MARGIN_M {
            return false;
        }
    }
    if is_overlapping_collinear_polyline(highway, x, z, dir_x, dir_z, GRID_ARTERIAL_OVERLAP_M) {
        return false;
    }
    if target_district == District::Urban
        && polyline_dist_sq(highway, x, z, false) < GRID_HIGHWAY_CLEAR_M * GRID_HIGHWAY_CLEAR_M
    {
        return false;
    }
    for road in arterials {
        if is_overlapping_collinear_polyline(road, x, z, dir_x, dir_z, GRID_ARTERIAL_OVERLAP_M) {
            return false;
        }
    }
    // Keep Megalopolis grid streets cleanly framed south of the NW highway/headland tip (no jagged corner spikes).
    if target_district == District::Megalopolis && z < -582.0 {
        return false;
    }
    if target_district == District::Megalopolis {
        let (sa, ca) = MEGA_GRID_ANGLE_RAD.sin_cos();
        for &(sx, sz, w, _) in SKYLINE_SPIRES {
            let half_plinth =
                w * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5 + outer_hw + GRID_SPIRE_CLEAR_MARGIN_M;
            let dx = x - sx;
            let dz = z - sz;
            let lu = (dx * ca + dz * sa).abs();
            let lv = (-dx * sa + dz * ca).abs();
            if lu < half_plinth && lv < half_plinth {
                return false;
            }
        }
    }
    true
}

fn is_overlapping_collinear_polyline(
    poly: &[[f32; 2]],
    x: f32,
    z: f32,
    dir_x: f32,
    dir_z: f32,
    tol_m: f32,
) -> bool {
    let tol_sq = tol_m * tol_m;
    for w in poly.windows(2) {
        let abx = w[1][0] - w[0][0];
        let abz = w[1][1] - w[0][1];
        let len = abx.hypot(abz);
        if len < 0.1 {
            continue;
        }
        let parallel = ((abx * dir_x + abz * dir_z) / len).abs();
        if parallel < 0.90 {
            continue;
        }
        let len_sq = len * len;
        let t = (((x - w[0][0]) * abx + (z - w[0][1]) * abz) / len_sq).clamp(0.0, 1.0);
        let dx = x - (w[0][0] + abx * t);
        let dz = z - (w[0][1] + abz * t);
        if dx * dx + dz * dz < tol_sq {
            return true;
        }
    }
    false
}

/// Minimum distance from `(x, z)` to any Suburban cul-de-sac collector, stem, or bulb asphalt edge (`0.0` inside bulb).
pub fn culdesac_dist_from_graph(
    collectors: &[Vec<[f32; 2]>],
    stems: &[Vec<[f32; 2]>],
    bulbs: &[CulDeSacBulb],
    x: f32,
    z: f32,
) -> f32 {
    let mut best = f32::MAX;
    for c in collectors {
        let d = polyline_dist_sq(c, x, z, false).sqrt();
        if d < best {
            best = d;
        }
    }
    for s in stems {
        let d = polyline_dist_sq(s, x, z, false).sqrt();
        if d < best {
            best = d;
        }
    }
    for b in bulbs {
        let d = ((x - b.x).hypot(z - b.z) - b.radius_m).max(0.0);
        if d < best {
            best = d;
        }
    }
    best
}

/// Transform world `(x, z)` into rotated Urban/Megalopolis local street-grid coordinates.
#[inline]
pub fn rotate_grid_xz(x: f32, z: f32, angle_rad: f32) -> [f32; 2] {
    let c = angle_rad.cos();
    let s = angle_rad.sin();
    [x * c + z * s, -x * s + z * c]
}

/// Check whether `(x, z)` lies inside an angled city street lane for `Urban` or `Megalopolis`.
#[inline]
pub fn is_angled_grid_road(x: f32, z: f32, angle_rad: f32, period_m: f32, road_w_m: f32) -> bool {
    let p = rotate_grid_xz(x, z, angle_rad);
    p[0].rem_euclid(period_m) < road_w_m || p[1].rem_euclid(period_m) < road_w_m
}

/// Sample position and unit tangent along a closed polyline (`t ∈ [0, 1)`).
pub fn sample_closed_polyline(pts: &[[f32; 2]], t: f32) -> ([f32; 2], [f32; 2]) {
    let n = pts.len();
    if n < 2 {
        return (pts.first().copied().unwrap_or([0.0, 0.0]), [0.0, 1.0]);
    }
    let u = t.rem_euclid(1.0) * n as f32;
    let i0 = (u.floor() as usize) % n;
    let i1 = (i0 + 1) % n;
    let f = u - u.floor();
    let p0 = pts[i0];
    let p1 = pts[i1];
    let x = p0[0] + (p1[0] - p0[0]) * f;
    let z = p0[1] + (p1[1] - p0[1]) * f;
    let dx = p1[0] - p0[0];
    let dz = p1[1] - p0[1];
    let len = dx.hypot(dz).max(0.0001);
    ([x, z], [dx / len, dz / len])
}

/// Sample position and unit tangent along an open polyline (`t ∈ [0, 1]`).
pub fn sample_open_polyline(pts: &[[f32; 2]], t: f32) -> ([f32; 2], [f32; 2]) {
    let n = pts.len();
    if n < 2 {
        return (pts.first().copied().unwrap_or([0.0, 0.0]), [0.0, 1.0]);
    }
    let u = t.clamp(0.0, 1.0) * (n - 1) as f32;
    let i0 = (u.floor() as usize).min(n - 2);
    let i1 = i0 + 1;
    let f = u - i0 as f32;
    let p0 = pts[i0];
    let p1 = pts[i1];
    let x = p0[0] + (p1[0] - p0[0]) * f;
    let z = p0[1] + (p1[1] - p0[1]) * f;
    let dx = p1[0] - p0[0];
    let dz = p1[1] - p0[1];
    let len = dx.hypot(dz).max(0.0001);
    ([x, z], [dx / len, dz / len])
}

/// Check if a station `t` lands squarely in `LandmarkId` reference area (documentation helper).
pub fn station_distance_to_landmark(station: &RailStation, id: LandmarkId) -> f32 {
    let sp = id.spec();
    (station.x - sp.x).hypot(station.z - sp.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_vec(dx: f32, dz: f32) -> [f32; 2] {
        let len = dx.hypot(dz).max(1e-6);
        [dx / len, dz / len]
    }

    fn angle_deg(a: [f32; 2], b: [f32; 2]) -> f32 {
        let dot = (a[0] * b[0] + a[1] * b[1]).clamp(-1.0, 1.0);
        dot.acos().to_degrees()
    }

    fn point_to_polyline_min_dist(pts: &[[f32; 2]], p: [f32; 2]) -> f32 {
        polyline_dist(pts, p[0], p[1], false)
    }

    /// Measure road heading deflection vs `out_dir` at `dist_m` along `pts` moving away from `touch`.
    fn outward_approach_metrics(
        pts: &[[f32; 2]],
        touch: [f32; 2],
        out_dir: [f32; 2],
        lead_m: f32,
    ) -> (f32, f32, f32, f32, f32) {
        let best_i = pts
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = (a[0] - touch[0]).hypot(a[1] - touch[1]);
                let db = (b[0] - touch[0]).hypot(b[1] - touch[1]);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        let d_touch = point_to_polyline_min_dist(pts, touch);
        // Pick traversal step moving outward along `out_dir`.
        let step: isize = {
            let score = |j: usize| -> f32 {
                let dx = pts[j][0] - pts[best_i][0];
                let dz = pts[j][1] - pts[best_i][1];
                let len = dx.hypot(dz).max(1e-6);
                (dx * out_dir[0] + dz * out_dir[1]) / len
            };
            let s_fwd = if best_i + 1 < pts.len() { score(best_i + 1) } else { -2.0 };
            let s_bwd = if best_i > 0 { score(best_i - 1) } else { -2.0 };
            if s_fwd >= s_bwd { 1 } else { -1 }
        };

        let mut samples: Vec<([f32; 2], f32)> = vec![(pts[best_i], 0.0)];
        let mut cur = best_i as isize;
        let mut acc = 0.0_f32;
        while acc < 65.0 {
            let next = cur + step;
            if next < 0 || next >= pts.len() as isize {
                break;
            }
            let a = pts[cur as usize];
            let b = pts[next as usize];
            acc += (b[0] - a[0]).hypot(b[1] - a[1]);
            samples.push((b, acc));
            cur = next;
        }

        let heading_at = |target_s: f32| -> f32 {
            for w in samples.windows(2) {
                if w[1].1 >= target_s {
                    let u = unit_vec(w[1].0[0] - w[0].0[0], w[1].0[1] - w[0].0[1]);
                    return angle_deg(u, out_dir);
                }
            }
            0.0
        };
        let mut max_turn_lead = 0.0_f32;
        let mut max_turn_60 = 0.0_f32;
        for w in samples.windows(3) {
            let u0 = unit_vec(w[1].0[0] - w[0].0[0], w[1].0[1] - w[0].0[1]);
            let u1 = unit_vec(w[2].0[0] - w[1].0[0], w[2].0[1] - w[1].0[1]);
            let turn = angle_deg(u0, u1);
            if w[1].1 <= lead_m + 1.0 {
                max_turn_lead = max_turn_lead.max(turn);
            }
            if w[1].1 <= 60.0 {
                max_turn_60 = max_turn_60.max(turn);
            }
        }
        (
            d_touch,
            heading_at(2.0),
            heading_at((lead_m - 2.0).max(2.0)),
            max_turn_lead,
            max_turn_60,
        )
    }

    #[test]
    fn all_twelve_bridge_ends_aligned_and_approaches_clear_obstacles() {
        let map = IslandMap::new();
        let find_road = |p: [f32; 2]| -> (&str, &[[f32; 2]]) {
            let mut best_name = "Main Highway";
            let mut best_pts: &[[f32; 2]] = &map.highway;
            let mut best_d = point_to_polyline_min_dist(&map.highway, p);
            for (idx, r) in map.secondary_roads.iter().enumerate() {
                let d = point_to_polyline_min_dist(r, p);
                if d < best_d {
                    best_d = d;
                    best_name = map.secondary_road_meta[idx].name.as_str();
                    best_pts = r.as_slice();
                }
            }
            (best_name, best_pts)
        };

        for b in &map.bridges {
            let u = bridge_unit_dir(b);
            let (ts, te) = bridge_touchdown_points(b);
            for (end_name, touch, out_dir) in [("start", ts, [-u[0], -u[1]]), ("end", te, u)] {
                let (rname, pts) = find_road(touch);
                let (d_touch, ang_2, ang_end, turn_lead, turn_60) =
                    outward_approach_metrics(pts, touch, out_dir, BRIDGE_ALIGN_LEAD_M);
                println!(
                    "BAY  {:<28} {:<5} road={:<28} d={d_touch:.3}m ang@2m={ang_2:.2}deg ang@30m={ang_end:.2}deg maxTurnLead={turn_lead:.2}deg maxTurn60={turn_60:.2}deg",
                    b.name, end_name, rname
                );
                assert!(
                    d_touch <= 0.25,
                    "bay bridge {} {end_name} touchdown {d_touch:.3}m from {rname}",
                    b.name
                );
                assert!(
                    ang_2 <= 5.0 && ang_end <= 10.0,
                    "bay bridge {} {end_name} misaligned: ang@2m={ang_2:.2} ang@30m={ang_end:.2}",
                    b.name
                );
            }
        }

        for rb in &map.river_bridges {
            let u = river_bridge_unit_dir(rb);
            let (ts, te) = river_bridge_touchdown_points_raw(rb);
            for (end_name, touch, out_dir) in [("start", ts, [-u[0], -u[1]]), ("end", te, u)] {
                let (rname, pts) = find_road(touch);
                let (d_touch, ang_2, ang_end, turn_lead, turn_60) =
                    outward_approach_metrics(pts, touch, out_dir, RIVER_BRIDGE_ALIGN_LEAD_M);
                println!(
                    "RIV  {:<28} {:<5} road={:<28} d={d_touch:.3}m ang@2m={ang_2:.2}deg ang@18m={ang_end:.2}deg maxTurnLead={turn_lead:.2}deg maxTurn60={turn_60:.2}deg",
                    rb.name, end_name, rname
                );
                assert!(
                    d_touch <= 0.25,
                    "river bridge {} {end_name} touchdown {d_touch:.3}m from {rname}",
                    rb.name
                );
                assert!(
                    ang_2 <= 5.0 && ang_end <= 12.0,
                    "river bridge {} {end_name} misaligned: ang@2m={ang_2:.2} ang@18m={ang_end:.2}",
                    rb.name
                );
            }
        }

        // Urban Museum Avenue starts at Central bridge start lead and stays clear of parapet/deck.
        let cb = &map.bridges[1];
        let cb_u = bridge_unit_dir(cb);
        let cb_span = (cb.end[0] - cb.start[0]).hypot(cb.end[1] - cb.start[1]);
        let (cb_ts, _) = bridge_touchdown_points(cb);
        let cb_lead_s = [
            cb_ts[0] - cb_u[0] * BRIDGE_ALIGN_LEAD_M,
            cb_ts[1] - cb_u[1] * BRIDGE_ALIGN_LEAD_M,
        ];
        let museum = &map.secondary_roads[14];
        let museum_start_d = (museum[0][0] - cb_lead_s[0]).hypot(museum[0][1] - cb_lead_s[1]);
        let mut min_museum_s_deficit = f32::INFINITY;
        for w in museum.windows(2) {
            for k in 0..=8 {
                let t = k as f32 / 8.0;
                let p = [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
                let rx = p[0] - cb.start[0];
                let rz = p[1] - cb.start[1];
                let s = rx * cb_u[0] + rz * cb_u[1];
                let lat = (rx * (-cb_u[1]) + rz * cb_u[0]).abs();
                if lat <= cb.half_width + 4.0 {
                    min_museum_s_deficit =
                        min_museum_s_deficit.min((-BRIDGE_APPROACH_LEN_M) - s);
                }
                assert!(
                    s <= -BRIDGE_APPROACH_LEN_M - 20.0
                        || s >= cb_span + BRIDGE_APPROACH_LEN_M + 20.0
                        || lat > cb.half_width + 2.0,
                    "Urban Museum Ave intrudes near Central bridge parapet at ({:.1},{:.1}) s={s:.1} lat={lat:.1}",
                    p[0],
                    p[1]
                );
            }
        }
        println!(
            "MUSEUM_AVE start_to_cb_lead={museum_start_d:.3}m min_clr_before_touch={min_museum_s_deficit:.2}m"
        );
        assert!(museum_start_d < 0.05);

        // Mega Pier Connector smooth exit & clearances.
        let sc = &map.bridges[2];
        let sc_u = bridge_unit_dir(sc);
        let (_, sc_te) = bridge_touchdown_points(sc);
        let sc_lead_e = [
            sc_te[0] + sc_u[0] * BRIDGE_ALIGN_LEAD_M,
            sc_te[1] + sc_u[1] * BRIDGE_ALIGN_LEAD_M,
        ];
        let pier_conn = &map.secondary_roads[22];
        let mut max_turn_pier = 0.0_f32;
        let mut turn_at_lead = 0.0_f32;
        for w in pier_conn.windows(3) {
            let u0 = unit_vec(w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let u1 = unit_vec(w[2][0] - w[1][0], w[2][1] - w[1][1]);
            let tdeg = angle_deg(u0, u1);
            max_turn_pier = max_turn_pier.max(tdeg);
            if (w[1][0] - sc_lead_e[0]).hypot(w[1][1] - sc_lead_e[1]) < 0.5 {
                turn_at_lead = tdeg;
            }
        }
        let mut min_rail_clr = f32::INFINITY;
        let mut min_spire_clr = f32::INFINITY;
        let mut min_mask = f32::INFINITY;
        let (sa, ca) = MEGA_GRID_ANGLE_RAD.sin_cos();
        for p in pier_conn {
            min_rail_clr = min_rail_clr.min(polyline_dist(&map.rail_mega, p[0], p[1], true));
            for &(sx, sz, w, _) in SKYLINE_SPIRES {
                let half_plinth = w * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5;
                let dx = p[0] - sx;
                let dz = p[1] - sz;
                let lu = (dx * ca + dz * sa).abs() - half_plinth;
                let lv = (-dx * sa + dz * ca).abs() - half_plinth;
                let d_box = lu.max(0.0).hypot(lv.max(0.0));
                min_spire_clr = min_spire_clr.min(d_box);
            }
            if (p[0] - sc.end[0]).hypot(p[1] - sc.end[1]) > 4.0 {
                min_mask = min_mask.min(land_mask(p[0], p[1]));
            }
        }
        let carnival_spec = LandmarkId::CarnivalPier.spec();
        let carnival_d = point_to_polyline_min_dist(pier_conn, [carnival_spec.x, carnival_spec.z]);
        let carnival_st = map
            .stations
            .iter()
            .find(|s| s.name == "Carnival Pier Express")
            .expect("Carnival Pier Express station");
        let st_d = point_to_polyline_min_dist(pier_conn, [carnival_st.plat_x, carnival_st.plat_z]);
        let mut st_hit = false;
        for p in pier_conn {
            if station_platform_contains(carnival_st, p[0], p[1], 0.0) {
                st_hit = true;
            }
        }
        let mut min_grid_d = f32::INFINITY;
        for gr in &map.mega_grid_roads {
            for p in pier_conn {
                min_grid_d = min_grid_d.min(point_to_polyline_min_dist(gr, *p));
            }
        }
        println!(
            "MEGA_PIER turn_at_lead={turn_at_lead:.2}deg max_turn={max_turn_pier:.2}deg min_rail={min_rail_clr:.2}m min_spire_plinth={min_spire_clr:.2}m carnival_d={carnival_d:.2}m st_plat_d={st_d:.2}m st_hit={st_hit} min_grid_d={min_grid_d:.2}m min_mask={min_mask:.3}"
        );
        assert!(turn_at_lead <= 35.0, "Mega Pier turn_at_lead={turn_at_lead:.2} > 35");
        assert!(!st_hit, "Mega Pier Connector intersects Carnival Pier Express platform");
        assert!(min_spire_clr > 10.0, "Mega Pier Connector too close to spire plinth: {min_spire_clr:.2}m");

        // Rural West Farm Lane connects cleanly to Main Highway at 0.0 m.
        let west_lane = &map.secondary_roads[4];
        let wl_end = *west_lane.last().expect("west farm lane non-empty");
        let wl_d = point_to_polyline_min_dist(&map.highway, wl_end);
        println!("WEST_FARM_LANE end_to_hwy={wl_d:.4}m");
        assert!(wl_d < 0.05);

        // Rural Scenic Falls Spur clearances & mask.
        let falls_spur = &map.secondary_roads[7];
        let timber_spec = LandmarkId::TimberMill.spec();
        let scenic_spec = LandmarkId::ScenicFallsViewpoint.spec();
        let timber_d = point_to_polyline_min_dist(falls_spur, [timber_spec.x, timber_spec.z]);
        let scenic_d = point_to_polyline_min_dist(falls_spur, [scenic_spec.x, scenic_spec.z]);
        let mut wf_west_min = f32::INFINITY;
        let mut wf_mask_min = f32::INFINITY;
        let wf_br = &map.river_bridges[2];
        for p in falls_spur {
            wf_west_min = wf_west_min.min(polyline_dist(&map.waterfall_west, p[0], p[1], false));
            if segment_dist(wf_br.start, wf_br.end, p[0], p[1]) > 22.0 {
                wf_mask_min = wf_mask_min.min(land_mask(p[0], p[1]));
            }
        }
        println!(
            "FALLS_SPUR timber_d={timber_d:.2}m scenic_d={scenic_d:.2}m wf_west_d={wf_west_min:.2}m min_land_mask={wf_mask_min:.3}"
        );
        assert!(wf_mask_min > 0.02);

        // CoveredBridge pure E-W alignment.
        let cb_spec = LandmarkId::CoveredBridge.spec();
        assert_eq!(cb_spec.yaw, std::f32::consts::FRAC_PI_2);
    }
}
