//! Sculpted terrain elevation, layered Frontier mountain ridges, natural valleys, SW waterfall cliff amphitheater, pond basins, and monotonic river profiles (Godot-free).

use crate::world::caves::geometry::cave_interior_floor_local_bounds;
use crate::world::caves::registry::{SECRET_SITE_COUNT, SECRET_SITES};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::coastline::{
    ShoreKind, channel_center_x, classify_shore_kind, fbm2, land_mask, landmark_coast_anchors,
    lerp, ridged_fbm, smoothstep,
};
use crate::world::map::{District, IslandMap, PondSpec};
use std::sync::OnceLock;

const FRONTIER_TERRACE_START_M: f32 = 16.0;
const FRONTIER_TERRACE_STEP_M: f32 = 7.0;
const RIVER_MAIN_BED_DEPTH_M: f32 = 2.6;
const RIVER_TRIB_BED_DEPTH_M: f32 = 1.6;
const BLUFF_RIDGE_MAX_GAIN_M: f32 = 40.0;
const MUSEUM_TERRACE_MIN_H_M: f32 = 9.0;
const EAST_BASE_ELEV_M: f32 = 7.2;
const LOW_BASIN_DATUM_M: f32 = 4.6;
const RIVER_MAIN_CONFLUENCE_MIN_Y_M: f32 = 9.8;
const INLAND_MIN_HEIGHT_M: f32 = 2.8;
const FRONTIER_MIN_HEIGHT_M: f32 = 6.0;
const URBAN_LIFT_M: f32 = 1.4;
const MEGA_LIFT_M: f32 = 2.0;
/// Flat pad margin beyond rotated cave interior chamber bounds so every vertex of any `6.25 m`
/// terrain quad intersecting a cave floor (`diag = 8.84 m`) stays strictly locked at `pad_y`.
const CAVE_PAD_FLAT_MARGIN_M: f32 = 9.0;
/// Smoothstep blend skirt outside `CAVE_PAD_FLAT_MARGIN_M` grading the flat cave pad back into hills.
const CAVE_PAD_BLEND_RING_M: f32 = 14.0;
/// Extra `+Z` pad clearance extending past the entrance ramp and fast-travel threshold.
const CAVE_PAD_ENTRANCE_EXTRA_M: f32 = 2.6;

#[derive(Clone, Copy)]
struct CavePadSpec {
    cx: f32,
    cz: f32,
    sin_yaw: f32,
    cos_yaw: f32,
    min_x: f32,
    max_x: f32,
    min_z: f32,
    max_z: f32,
    bound_r_sq: f32,
    pad_y: f32,
}

static CAVE_PAD_SPECS: OnceLock<[CavePadSpec; SECRET_SITE_COUNT]> = OnceLock::new();

fn cave_pad_specs() -> &'static [CavePadSpec; SECRET_SITE_COUNT] {
    CAVE_PAD_SPECS.get_or_init(|| {
        std::array::from_fn(|i| {
            let spec = &SECRET_SITES[i];
            let (lmin, lmax) = cave_interior_floor_local_bounds(spec);
            let min_x = lmin[0];
            let max_x = lmax[0];
            let min_z = lmin[1];
            let max_z = lmax[1] + CAVE_PAD_ENTRANCE_EXTRA_M;
            let far_x = min_x.abs().max(max_x.abs());
            let far_z = min_z.abs().max(max_z.abs());
            let bound_r = far_x.hypot(far_z) + CAVE_PAD_FLAT_MARGIN_M + CAVE_PAD_BLEND_RING_M;
            let (sin_yaw, cos_yaw) = spec.yaw_rad.sin_cos();
            let center_mask = land_mask(spec.x_m, spec.z_m);
            let pad_y = raw_height_base(spec.x_m, spec.z_m, center_mask).max(INLAND_MIN_HEIGHT_M);
            CavePadSpec {
                cx: spec.x_m,
                cz: spec.z_m,
                sin_yaw,
                cos_yaw,
                min_x,
                max_x,
                min_z,
                max_z,
                bound_r_sq: bound_r * bound_r,
                pad_y,
            }
        })
    })
}

/// Flatten terrain beneath every authored cave's rotated exterior + interior footprint and `+Z`
/// entrance threshold so zero `6.25 m` terrain triangles ever poke through cave floors or pools.
fn apply_cave_pad_blends(x: f32, z: f32, mask: f32, mut h: f32) -> f32 {
    let shore_gate = smoothstep(-0.01, 0.06, mask);
    if shore_gate <= 0.001 {
        return h;
    }
    let outer_sdf = CAVE_PAD_FLAT_MARGIN_M + CAVE_PAD_BLEND_RING_M;
    for pad in cave_pad_specs() {
        let dx = x - pad.cx;
        let dz = z - pad.cz;
        if dx * dx + dz * dz >= pad.bound_r_sq {
            continue;
        }
        // Inverse of `local_to_world_arr`: local +Z faces (sin(yaw), cos(yaw)).
        let lx = dx * pad.cos_yaw - dz * pad.sin_yaw;
        let lz = dx * pad.sin_yaw + dz * pad.cos_yaw;
        let qx = (pad.min_x - lx).max(lx - pad.max_x).max(0.0);
        let qz = (pad.min_z - lz).max(lz - pad.max_z).max(0.0);
        let dist = qx.hypot(qz);
        if dist < outer_sdf {
            let t = smoothstep(outer_sdf, CAVE_PAD_FLAT_MARGIN_M, dist) * shore_gate;
            h = lerp(h, pad.pad_y, t);
        }
    }
    h
}

/// Oriented elliptical topographic landform (`gain_m > 0` hill/ridge, `gain_m < 0` valley/bowl).
/// All radii stay `>= 95 m` so rolling terrain reads naturally with zero blotchy pimple bumps.
#[derive(Clone, Copy)]
struct LandformSpec {
    x_m: f32,
    z_m: f32,
    rx_m: f32,
    rz_m: f32,
    yaw_rad: f32,
    gain_m: f32,
    power: f32,
}

const FRONTIER_LANDFORMS: &[LandformSpec] = &[
    // Main NW Fire Lookout alpine peak & northern shoulder
    LandformSpec { x_m: -1290.0, z_m: -560.0, rx_m: 440.0, rz_m: 380.0, yaw_rad: 0.25, gain_m: 56.0, power: 1.90 },
    // High NW-west ridge crest
    LandformSpec { x_m: -1520.0, z_m: -380.0, rx_m: 340.0, rz_m: 400.0, yaw_rad: -0.30, gain_m: 50.0, power: 2.00 },
    // Central-west jagged crag spine
    LandformSpec { x_m: -1560.0, z_m: 10.0, rx_m: 330.0, rz_m: 340.0, yaw_rad: 0.18, gain_m: 42.0, power: 1.90 },
    // North-central Frontier spur above Y-confluence
    LandformSpec { x_m: -1020.0, z_m: -640.0, rx_m: 300.0, rz_m: 250.0, yaw_rad: -0.22, gain_m: 30.0, power: 1.80 },
    // SW alpine plateau & lookout shoulder overlooking SW cove waterfall
    LandformSpec { x_m: -1490.0, z_m: 480.0, rx_m: 360.0, rz_m: 320.0, yaw_rad: 0.35, gain_m: 40.0, power: 1.85 },
    // South Frontier headland west of south estuary
    LandformSpec { x_m: -940.0, z_m: 700.0, rx_m: 270.0, rz_m: 240.0, yaw_rad: -0.15, gain_m: 24.0, power: 1.75 },
    // Deepened alpine saddles, valleys, and glacial cirque bowls
    LandformSpec { x_m: -1095.0, z_m: -535.0, rx_m: 165.0, rz_m: 145.0, yaw_rad: 0.40, gain_m: -18.0, power: 1.85 }, // Pine Ridge Pass
    LandformSpec { x_m: -1095.0, z_m: 290.0, rx_m: 175.0, rz_m: 145.0, yaw_rad: -0.35, gain_m: -16.0, power: 1.85 },  // Timber Creek hollow
    LandformSpec { x_m: -1285.0, z_m: 290.0, rx_m: 165.0, rz_m: 150.0, yaw_rad: 0.22, gain_m: -24.0, power: 2.00 },  // Alpine Tarn cirque
    LandformSpec { x_m: -1685.0, z_m: 45.0, rx_m: 115.0, rz_m: 165.0, yaw_rad: 0.12, gain_m: -20.0, power: 1.90 },   // Mine Gorge
    // Layered foothills along Frontier/Rural seam (north & south of AppleOrchard -> FireLookout LOS and confluence)
    LandformSpec { x_m: -845.0, z_m: -620.0, rx_m: 165.0, rz_m: 140.0, yaw_rad: 0.35, gain_m: 14.0, power: 1.85 },
    LandformSpec { x_m: -895.0, z_m: 255.0, rx_m: 150.0, rz_m: 165.0, yaw_rad: 0.20, gain_m: 14.0, power: 1.85 },
    LandformSpec { x_m: -865.0, z_m: 455.0, rx_m: 160.0, rz_m: 150.0, yaw_rad: -0.30, gain_m: 13.0, power: 1.85 },
];

/// Oriented elliptical hills, ridges, saddles, bowls, and valleys east of Frontier (`rx_m, rz_m >= 95 m`).
const EAST_LANDFORMS: &[LandformSpec] = &[
    // --- Rural (hills, ridges, terraced pasture spurs, pastoral valley) ---
    LandformSpec { x_m: -520.0, z_m: -610.0, rx_m: 220.0, rz_m: 175.0, yaw_rad: 0.25, gain_m: 36.0, power: 1.85 }, // North Fairground Hill
    LandformSpec { x_m: -360.0, z_m: -510.0, rx_m: 135.0, rz_m: 120.0, yaw_rad: -0.35, gain_m: 15.0, power: 1.80 }, // North Meadow Knoll
    LandformSpec { x_m: -440.0, z_m: -350.0, rx_m: 155.0, rz_m: 125.0, yaw_rad: 0.30, gain_m: -8.5, power: 1.80 },  // North Pastoral Valley
    LandformSpec { x_m: -695.0, z_m: -145.0, rx_m: 150.0, rz_m: 120.0, yaw_rad: 0.18, gain_m: 14.0, power: 1.85 }, // West Barn pasture spur
    LandformSpec { x_m: -520.0, z_m: 20.0, rx_m: 125.0, rz_m: 100.0, yaw_rad: -0.25, gain_m: 10.5, power: 1.85 },  // North river bench
    LandformSpec { x_m: -700.0, z_m: 380.0, rx_m: 215.0, rz_m: 175.0, yaw_rad: -0.28, gain_m: 34.0, power: 1.85 }, // SW Ranch Hill N
    LandformSpec { x_m: -620.0, z_m: 620.0, rx_m: 220.0, rz_m: 165.0, yaw_rad: 0.18, gain_m: 28.0, power: 1.85 },  // SW Ranch Hill S
    LandformSpec { x_m: -510.0, z_m: 455.0, rx_m: 105.0, rz_m: 150.0, yaw_rad: 0.25, gain_m: 20.0, power: 1.85 },  // SE Pasture Ridge (west of river_main)
    // --- Rurban (conservatory glen, glowshroom ridge, amphitheater bowl, fairway swales) ---
    LandformSpec { x_m: -150.0, z_m: -720.0, rx_m: 185.0, rz_m: 140.0, yaw_rad: -0.18, gain_m: 26.5, power: 1.85 }, // Botanical North Ridge
    LandformSpec { x_m: -145.0, z_m: -510.0, rx_m: 135.0, rz_m: 115.0, yaw_rad: 0.22, gain_m: -8.0, power: 1.80 },  // Conservatory Garden Glen
    LandformSpec { x_m: -205.0, z_m: -360.0, rx_m: 155.0, rz_m: 190.0, yaw_rad: 0.15, gain_m: 21.0, power: 1.85 },  // Glowshroom Ridge
    LandformSpec { x_m: -185.0, z_m: -145.0, rx_m: 135.0, rz_m: 130.0, yaw_rad: 0.10, gain_m: -9.0, power: 1.80 },  // Amphitheater Hillside Bowl
    LandformSpec { x_m: -155.0, z_m: 165.0, rx_m: 130.0, rz_m: 115.0, yaw_rad: 0.40, gain_m: 13.0, power: 1.85 },   // Golf Fairway North Knoll
    LandformSpec { x_m: -175.0, z_m: 290.0, rx_m: 135.0, rz_m: 110.0, yaw_rad: -0.30, gain_m: -8.5, power: 1.80 },  // Golf Fairway Central Swale
    LandformSpec { x_m: -110.0, z_m: 445.0, rx_m: 140.0, rz_m: 125.0, yaw_rad: 0.25, gain_m: 14.0, power: 1.85 },   // Golf Fairway South Knoll
    LandformSpec { x_m: -120.0, z_m: 620.0, rx_m: 175.0, rz_m: 150.0, yaw_rad: -0.20, gain_m: 24.5, power: 1.85 },  // South Estate Overlook Hill
    // --- Suburban (north pond glen, water tower crown, central park bowl & sledding hills) ---
    LandformSpec { x_m: 260.0, z_m: -680.0, rx_m: 160.0, rz_m: 125.0, yaw_rad: -0.18, gain_m: 19.0, power: 1.85 },  // North Ridge Hill
    LandformSpec { x_m: 398.0, z_m: -618.0, rx_m: 125.0, rz_m: 115.0, yaw_rad: 0.15, gain_m: -8.0, power: 1.80 },   // North Pond Valley Glen
    LandformSpec { x_m: 440.0, z_m: -490.0, rx_m: 130.0, rz_m: 115.0, yaw_rad: 0.30, gain_m: 15.0, power: 1.85 },   // NE Overlook
    LandformSpec { x_m: 125.0, z_m: -345.0, rx_m: 175.0, rz_m: 160.0, yaw_rad: 0.20, gain_m: 20.5, power: 1.85 },   // Water Tower Hill
    LandformSpec { x_m: 225.0, z_m: -195.0, rx_m: 280.0, rz_m: 230.0, yaw_rad: 0.05, gain_m: 13.5, power: 1.85 },   // Central Park upland terrace (keeps pond >10 m)
    LandformSpec { x_m: 65.0, z_m: -160.0, rx_m: 115.0, rz_m: 145.0, yaw_rad: -0.20, gain_m: 16.0, power: 1.85 },   // Central Park West Sledding Hill
    LandformSpec { x_m: 225.0, z_m: -185.0, rx_m: 135.0, rz_m: 115.0, yaw_rad: 0.05, gain_m: -7.5, power: 1.80 },   // Central Park Valley Bowl
    LandformSpec { x_m: 375.0, z_m: -170.0, rx_m: 115.0, rz_m: 140.0, yaw_rad: 0.22, gain_m: 15.0, power: 1.85 },   // Central Park East Sledding Hill
    LandformSpec { x_m: 70.0, z_m: 320.0, rx_m: 150.0, rz_m: 150.0, yaw_rad: 0.30, gain_m: 17.5, power: 1.85 },     // South Greenbelt Ridge W
    LandformSpec { x_m: 340.0, z_m: 370.0, rx_m: 145.0, rz_m: 135.0, yaw_rad: -0.28, gain_m: 15.5, power: 1.85 },   // South Greenbelt Ridge E
    LandformSpec { x_m: 235.0, z_m: 425.0, rx_m: 145.0, rz_m: 130.0, yaw_rad: 0.10, gain_m: -7.5, power: 1.80 },    // Strip Mall / Skate Park Swale
    LandformSpec { x_m: 120.0, z_m: 670.0, rx_m: 170.0, rz_m: 125.0, yaw_rad: 0.15, gain_m: 17.5, power: 1.85 },    // South Coast Bluff
    // --- Peri-Urban (north ridge, freight valley saddle, midtown shoulder) ---
    LandformSpec { x_m: 520.0, z_m: -480.0, rx_m: 135.0, rz_m: 170.0, yaw_rad: 0.15, gain_m: 19.0, power: 1.85 },   // Northern Ridge
    LandformSpec { x_m: 500.0, z_m: -180.0, rx_m: 125.0, rz_m: 155.0, yaw_rad: -0.10, gain_m: -8.0, power: 1.80 },  // Central Freight Valley Saddle
    LandformSpec { x_m: 495.0, z_m: 220.0, rx_m: 130.0, rz_m: 175.0, yaw_rad: 0.20, gain_m: 17.5, power: 1.85 },    // Southern Midtown Shoulder
    // --- Urban (smooth grid-friendly grades <= 0.20) ---
    LandformSpec { x_m: 740.0, z_m: -120.0, rx_m: 185.0, rz_m: 175.0, yaw_rad: -0.22, gain_m: 20.5, power: 1.85 },  // Planetarium Heights
    LandformSpec { x_m: 810.0, z_m: 40.0, rx_m: 155.0, rz_m: 135.0, yaw_rad: 0.45, gain_m: -9.5, power: 1.80 },     // Midtown Valley Corridor
    LandformSpec { x_m: 725.0, z_m: 160.0, rx_m: 220.0, rz_m: 210.0, yaw_rad: 0.25, gain_m: 27.5, power: 1.85 },    // Midtown Crown Hill
    LandformSpec { x_m: 790.0, z_m: 315.0, rx_m: 165.0, rz_m: 155.0, yaw_rad: -0.35, gain_m: 12.5, power: 1.85 },   // Museum & Fountain Scenic Terrace
    LandformSpec { x_m: 680.0, z_m: 560.0, rx_m: 165.0, rz_m: 145.0, yaw_rad: 0.20, gain_m: 16.5, power: 1.85 },    // South Urban Lookout Knoll
    // --- Megalopolis (headlands, dome crown peak, civic valley, angled skyline plateau) ---
    LandformSpec { x_m: 1070.0, z_m: -730.0, rx_m: 200.0, rz_m: 175.0, yaw_rad: 0.30, gain_m: 23.0, power: 1.85 },  // Lighthouse Northern Cliff
    LandformSpec { x_m: 1555.0, z_m: -670.0, rx_m: 215.0, rz_m: 205.0, yaw_rad: -0.25, gain_m: 34.0, power: 1.85 }, // Observation Dome Crown Peak
    LandformSpec { x_m: 1315.0, z_m: -490.0, rx_m: 190.0, rz_m: 170.0, yaw_rad: 0.32, gain_m: -11.5, power: 1.80 }, // North-Central Civic Valley
    LandformSpec { x_m: 1490.0, z_m: -130.0, rx_m: 230.0, rz_m: 265.0, yaw_rad: 0.52, gain_m: 23.0, power: 1.85 },  // Skyline Plateau Ridge
    LandformSpec { x_m: 1715.0, z_m: -15.0, rx_m: 155.0, rz_m: 155.0, yaw_rad: 0.00, gain_m: 18.5, power: 1.85 },   // Star Fort Promontory
    LandformSpec { x_m: 1660.0, z_m: 210.0, rx_m: 165.0, rz_m: 145.0, yaw_rad: -0.20, gain_m: 14.0, power: 1.85 },  // South Peninsula Bluff
];

/// Low-grade floodplain & harbor basins `(center_xz, inner_r_m, outer_r_m, target_datum_m)`
/// damping broad relief along rivers (graded downhill), showcase lots, and waterfronts.
const BASIN_DAMPERS: &[([f32; 2], f32, f32, f32)] = &[
    ([-400.0, -104.0], 85.0, 210.0, LOW_BASIN_DATUM_M), // Rural Auto Showcase & orchard meadow
    ([-630.0, 80.0], 70.0, 175.0, 8.2),                 // RuralHighwayRiverBridge (upper valley)
    ([-425.0, 225.0], 80.0, 200.0, 6.8),                // CoveredBridge (mid valley banks > water)
    ([-292.0, 565.0], 75.0, 185.0, LOW_BASIN_DATUM_M),  // SouthRiverMouthBridge
    ([-317.0, 690.0], 85.0, 210.0, LOW_BASIN_DATUM_M),  // RiverKayakPicnic
    ([1045.0, 275.0], 85.0, 205.0, LOW_BASIN_DATUM_M),  // Urban marina & harbor edge
    ([1520.0, 265.0], 75.0, 175.0, LOW_BASIN_DATUM_M),  // Carnival Pier waterfront
];

/// Evaluate oriented smooth-bell landforms with zero apex kink and C1+ rim blend.
fn eval_landforms(forms: &[LandformSpec], x: f32, z: f32) -> f32 {
    let mut sum = 0.0_f32;
    for f in forms {
        let dx_w = x - f.x_m;
        let dz_w = z - f.z_m;
        let max_r = f.rx_m.max(f.rz_m);
        if dx_w * dx_w + dz_w * dz_w >= max_r * max_r {
            continue;
        }
        let (s, c) = f.yaw_rad.sin_cos();
        let lx = (dx_w * c + dz_w * s) / f.rx_m;
        let lz = (-dx_w * s + dz_w * c) / f.rz_m;
        let r_sq = lx * lx + lz * lz;
        if r_sq < 1.0 {
            sum += (1.0 - r_sq).powf(f.power) * f.gain_m;
        }
    }
    sum
}

/// Evaluate oriented hill/valley relief east of Frontier while damping harbor and bridge basins.
fn eval_east_elevation(x: f32, z: f32) -> f32 {
    let landforms = eval_landforms(EAST_LANDFORMS, x, z);
    let macro_roll = (fbm2(x * 0.0022 + 1.3, z * 0.0022 - 2.1, 3) - 0.35) * 6.0;
    let gentle_mid = (fbm2(x * 0.0052 - 3.6, z * 0.0052 + 4.9, 2) - 0.5) * 2.4;
    let raw_elev = EAST_BASE_ELEV_M + landforms + macro_roll + gentle_mid;

    let mut damp = 1.0_f32;
    let mut datum_num = 0.0_f32;
    let mut datum_den = 0.0_f32;
    for &(center, inner_r, outer_r, target_datum) in BASIN_DAMPERS {
        let d_sq = (x - center[0]).powi(2) + (z - center[1]).powi(2);
        if d_sq < outer_r * outer_r {
            let t = smoothstep(inner_r, outer_r, d_sq.sqrt());
            let d = 0.18 + 0.82 * t;
            let w = 1.0 - d;
            datum_num += target_datum * w;
            datum_den += w;
            damp = damp.min(d);
        }
    }
    let datum = if datum_den > 1.0e-4 {
        datum_num / datum_den
    } else {
        LOW_BASIN_DATUM_M
    };
    let damped = datum + (raw_elev - datum) * damp;
    damped.max(INLAND_MIN_HEIGHT_M)
}

/// Evaluate unflattened terrain elevation from a pre-evaluated `land_mask(x, z)` value,
/// including canonical flattened terrain pads beneath all 12 authored secret caves.
pub fn raw_height_with_mask(x: f32, z: f32, mask: f32) -> f32 {
    let h = raw_height_base(x, z, mask);
    if mask <= -0.04 {
        return h;
    }
    apply_cave_pad_blends(x, z, mask, h)
}

/// Evaluate unflattened terrain elevation prior to cave pad flattening.
fn raw_height_base(x: f32, z: f32, mask: f32) -> f32 {
    let seabed = lerp(0.0, -14.0, smoothstep(0.0, -0.22, mask));
    if mask <= -0.04 {
        return seabed;
    }

    let district_rough = approx_district_for_height(x, z);
    let shore_kind = classify_shore_kind(x, z, district_rough, if x < -1080.0 { 0.28 } else { 0.08 });
    let shore_ramp = match shore_kind {
        ShoreKind::Sand => smoothstep(-0.04, 0.13, mask),
        ShoreKind::Seawall => smoothstep(-0.025, 0.045, mask),
        ShoreKind::Basalt => smoothstep(-0.03, 0.055, mask),
        ShoreKind::Cliff => smoothstep(-0.03, 0.055, mask),
    };

    // Sculpted Frontier mountain amphitheater draining naturally toward the Y-confluence (-950, 50).
    let frontier_t = smoothstep(-740.0, -1080.0, x);
    let ridge_noise = ridged_fbm(x * 0.0021 + 2.4, z * 0.0021 - 1.2, 4);
    let fine_ridge = (ridged_fbm(x * 0.0052 - 1.8, z * 0.0052 + 3.1, 2) - 0.5) * 9.0;
    let peak_sum = eval_landforms(FRONTIER_LANDFORMS, x, z);

    // Subtle dendritic valley bowl around the Frontier confluence so streams sit in natural ravines.
    let conf_dx = (x + 1020.0) / 360.0;
    let conf_dz = (z - 20.0) / 290.0;
    let conf_bowl = smoothstep(1.15, 0.0, (conf_dx * conf_dx + conf_dz * conf_dz).sqrt()) * 26.0;

    let mut frontier_h =
        10.0 + frontier_t * 28.0 + ridge_noise * 32.0 * frontier_t + peak_sum + fine_ridge * frontier_t - conf_bowl;

    // Carve an amphitheater notch along the SW cove waterfall drop (`30 m -> 12 m -> 0 m`).
    let sw_ledge = sw_waterfall_elevation_override(x, z);
    if let Some((override_h, weight)) = sw_ledge {
        frontier_h = lerp(frontier_h, override_h, weight);
    }

    // East-facing Rural valley bluff ridge framing the west edge of RedBarnWindmill & Orchard.
    let bluff_gain = eval_rural_bluff_ridge(x, z);

    let gentle = eval_east_elevation(x, z);
    let urban_lift = smoothstep(540.0, 720.0, x) * URBAN_LIFT_M;
    let mega_lift = smoothstep(channel_center_x(z) - 20.0, channel_center_x(z) + 60.0, x) * MEGA_LIFT_M;
    let mut h_land = lerp(
        gentle + urban_lift + mega_lift,
        frontier_h.max(FRONTIER_MIN_HEIGHT_M),
        frontier_t,
    );

    h_land = h_land.max(4.8 + bluff_gain);
    let bluff_cap_t = smoothstep(-740.0, -880.0, x)
        * smoothstep(-1220.0, -1060.0, x)
        * smoothstep(-580.0, -400.0, z)
        * smoothstep(140.0, -20.0, z);
    if bluff_cap_t > 0.01 {
        let cap_target = 44.0 + fbm2(x * 0.006 + 1.9, z * 0.006 - 2.3, 2) * 9.0;
        h_land = lerp(h_land, h_land.min(cap_target), bluff_cap_t * 0.86);
    }

    // Keep the LOS valley trough open from Rural Orchard toward FireLookout.
    let branch_dip = smoothstep(145.0, 32.0, (z - 25.0 + (x + 1020.0) * 0.25).abs());
    h_land -= branch_dip * smoothstep(-1240.0, -860.0, x) * smoothstep(-740.0, -900.0, x) * 14.0;
    h_land = h_land.max(INLAND_MIN_HEIGHT_M);

    // Gentle layered Frontier contour strata terracing above 16 m.
    if frontier_t > 0.18 && h_land > FRONTIER_TERRACE_START_M && sw_ledge.is_none() {
        let terraced = apply_strata_terracing(h_land, FRONTIER_TERRACE_START_M, FRONTIER_TERRACE_STEP_M);
        h_land = lerp(h_land, terraced, frontier_t * 0.36);
    }

    lerp(seabed, h_land, shore_ramp)
}

/// Dramatic east-facing Rural valley bluff ridge framing west of Red Barn & Orchard.
fn eval_rural_bluff_ridge(x: f32, z: f32) -> f32 {
    if z < -620.0 || z > 320.0 || x < -1240.0 || x > -690.0 {
        return 0.0;
    }
    let ridge_center_x = -995.0 + (z * 0.0052).sin() * 48.0;
    let east_face = smoothstep(ridge_center_x + 210.0, ridge_center_x + 35.0, x);
    let west_back = smoothstep(ridge_center_x - 220.0, ridge_center_x - 40.0, x);
    let north_fade = smoothstep(-620.0, -390.0, z);
    let south_fade = smoothstep(320.0, 110.0, z);
    let river_gap = 1.0 - smoothstep(135.0, 42.0, (z + 40.0).abs()) * 0.68;
    let n = fbm2(x * 0.007 + 3.2, z * 0.007 - 1.7, 2) * 0.22 + 0.86;
    east_face * west_back * north_fade * south_fade * river_gap * BLUFF_RIDGE_MAX_GAIN_M * n
}

const SW_WF_UPPER_START_DZ_M: f32 = -188.0;
const SW_WF_UPPER_END_DZ_M: f32 = -162.0;
const SW_WF_LOWER_START_DZ_M: f32 = -66.0;
const SW_WF_LOWER_END_DZ_M: f32 = -42.0;
const SW_WF_UPPER_H_M: f32 = 32.0;
const SW_WF_MID_TOP_H_M: f32 = 14.0;
const SW_WF_MID_BOT_H_M: f32 = 12.5;
const SW_WF_COVE_H_M: f32 = 0.2;
const SW_WF_BLEND_WEIGHT: f32 = 0.96;

/// Steep S-curve (`smoothstep` composed twice) so SW waterfall escarpment faces cross
/// `terrain.gdshader`'s `cliff_normal_threshold` (`0.78`) cleanly on `6.25 m` terrain tiles.
#[inline]
fn steep_smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = smoothstep(edge0, edge1, x);
    t * t * (3.0 - 2.0 * t)
}

/// Canonical two-step rocky cliff profile relative to `wf_cove.z` (shared by terrain and water profile).
#[inline]
fn eval_sw_waterfall_ledge_h(dz_rel: f32) -> f32 {
    let upper_to_mid = steep_smoothstep(SW_WF_UPPER_START_DZ_M, SW_WF_UPPER_END_DZ_M, dz_rel);
    let mid_slope = smoothstep(SW_WF_UPPER_END_DZ_M, SW_WF_LOWER_START_DZ_M, dz_rel);
    let mid_to_cove = steep_smoothstep(SW_WF_LOWER_START_DZ_M, SW_WF_LOWER_END_DZ_M, dz_rel);
    let mut h = lerp(SW_WF_UPPER_H_M, SW_WF_MID_TOP_H_M, upper_to_mid);
    h = lerp(h, SW_WF_MID_BOT_H_M, mid_slope);
    lerp(h, SW_WF_COVE_H_M, mid_to_cove)
}

/// Smooth radial cliff amphitheater aligned strictly to the digitized SW waterfall cove `(-1165, 705)`.
fn sw_waterfall_elevation_override(x: f32, z: f32) -> Option<(f32, f32)> {
    let (_, _, _, _, wf_cove) = landmark_coast_anchors();
    let dx = (x - wf_cove[0]) / 235.0;
    let dz = (z - (wf_cove[1] - 165.0)) / 270.0;
    let r = (dx * dx + dz * dz).sqrt();
    if r >= 1.15 {
        return None;
    }
    let weight = smoothstep(1.15, 0.42, r);
    let dz_rel = z - wf_cove[1];
    Some((eval_sw_waterfall_ledge_h(dz_rel), weight * SW_WF_BLEND_WEIGHT))
}

#[inline]
fn apply_strata_terracing(h: f32, start_h: f32, step_h: f32) -> f32 {
    let rel = h - start_h;
    let band = (rel / step_h).floor();
    let f = (rel / step_h).fract();
    let shaped = smoothstep(0.20, 0.74, f);
    start_h + (band + shaped) * step_h
}

#[inline]
fn approx_district_for_height(x: f32, z: f32) -> District {
    if x > channel_center_x(z) {
        District::Megalopolis
    } else if x > 560.0 {
        District::Urban
    } else if x < -760.0 {
        District::Frontier
    } else {
        District::Rural
    }
}

/// Carve a smooth natural pond basin below `pond.water_y_m` while leaving dry shoreline outside `1.38×` radius.
pub fn apply_pond_carve(h: f32, x: f32, z: f32, ponds: &[PondSpec]) -> f32 {
    let mut out = h;
    for p in ponds {
        let dx = (x - p.x) / p.rx_m;
        let dz = (z - p.z) / p.rz_m;
        let r_sq = dx * dx + dz * dz;
        if r_sq >= 1.38 * 1.38 {
            continue;
        }
        let r = r_sq.sqrt();
        let basin_t = smoothstep(1.38, 0.65, r);
        let floor_y = (p.water_y_m - 1.8).min(out - 0.5);
        out = lerp(out, floor_y, basin_t);
    }
    out
}

/// Compute unified cached pad elevations for all 33 hero landmarks (including unified Museum/Fountain terrace).
pub fn compute_landmark_pad_heights(map: &IslandMap) -> [f32; LandmarkId::COUNT] {
    let mut heights = [0.0_f32; LandmarkId::COUNT];
    for (i, spec) in LANDMARKS.iter().enumerate() {
        if i < LandmarkId::COUNT {
            heights[i] = map.raw_height(spec.x, spec.z).max(4.5);
        }
    }
    // Keep Fire Lookout high on its NW alpine peak commanding LOS across the Rural valley.
    let fl_idx = LandmarkId::FireLookout as usize;
    heights[fl_idx] = heights[fl_idx].max(82.0);
    // Keep Scenic Falls viewpoint overlooking the SW cove waterfall rim cleanly.
    let sf_idx = LandmarkId::ScenicFallsViewpoint as usize;
    heights[sf_idx] = heights[sf_idx].max(22.0);
    // Unify City Art Museum and Fountain Square onto one shared terrace elevation.
    let mu_idx = LandmarkId::CityArtMuseum as usize;
    let fs_idx = LandmarkId::FountainSquare as usize;
    let shared_terrace = heights[mu_idx].max(heights[fs_idx]).max(MUSEUM_TERRACE_MIN_H_M);
    heights[mu_idx] = shared_terrace;
    heights[fs_idx] = shared_terrace;
    heights
}

/// Build strictly monotonically downhill water surface elevations along every river and waterfall polyline.
pub fn build_river_water_profiles(
    map: &IslandMap,
) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
    // Main river: flows from Y-confluence (~9.8 m min) down to ocean sea level (0.08 m).
    let mut main_y = Vec::with_capacity(map.river_main.len());
    for (i, p) in map.river_main.iter().enumerate() {
        let t = i as f32 / (map.river_main.len().saturating_sub(1).max(1)) as f32;
        let sample = map.raw_height(p[0], p[1]) - 1.1;
        let target_min = lerp(RIVER_MAIN_CONFLUENCE_MIN_Y_M, 0.08, t.powf(0.85));
        main_y.push(sample.max(target_min));
    }
    if let Some(last) = main_y.last_mut() {
        *last = 0.08;
    }
    enforce_monotonic_downhill_to_end(&mut main_y, 0.08);
    let confluence_y = main_y.first().copied().unwrap_or(RIVER_MAIN_CONFLUENCE_MIN_Y_M);

    let branch_n_y = build_tributary_profile(map, &map.river_branch_n, confluence_y, 0.25, 1.0);
    let branch_s_y = build_tributary_profile(map, &map.river_branch_s, confluence_y, 0.25, 1.0);

    // Ridge cascade waterfall: ties directly into river_branch_n elevation at its foot.
    let rc_foot = map.ridge_cascade.last().copied().unwrap_or([-1020.0, -80.0]);
    let foot_y = sample_profile_y_on_polyline(&map.river_branch_n, &branch_n_y, rc_foot[0], rc_foot[1]);
    let mut ridge_cascade_y = vec![foot_y; map.ridge_cascade.len()];
    let n_rc = map.ridge_cascade.len();
    for i in (0..n_rc.saturating_sub(1)).rev() {
        let p = map.ridge_cascade[i];
        let raw_y = map.raw_height(p[0], p[1]) - 0.35;
        ridge_cascade_y[i] = raw_y.max(ridge_cascade_y[i + 1] + 0.15);
    }
    if n_rc >= 5 {
        for i in 0..=8.min(n_rc - 1) {
            ridge_cascade_y[i] = ridge_cascade_y[i].clamp(44.0, 62.0);
        }
        ridge_cascade_y[0] = ridge_cascade_y[0].max(50.0);
        for i in (0..n_rc - 1).rev() {
            ridge_cascade_y[i] = ridge_cascade_y[i].max(ridge_cascade_y[i + 1] + 0.12);
        }
    }

    // SW waterfall streams tumbling into the new SW cove (-1165, 705).
    let wf_west_y = build_sw_waterfall_profile(&map.waterfall_west);
    let wf_east_y = build_sw_waterfall_profile(&map.waterfall_east);

    (main_y, branch_n_y, branch_s_y, wf_west_y, wf_east_y, ridge_cascade_y)
}

fn build_tributary_profile(
    map: &IslandMap,
    pts: &[[f32; 2]],
    end_y: f32,
    min_step_m: f32,
    depth_below_raw_m: f32,
) -> Vec<f32> {
    let n = pts.len();
    let mut ys = vec![end_y; n];
    for i in (0..n.saturating_sub(1)).rev() {
        let p = pts[i];
        let sample = map.raw_height(p[0], p[1]) - depth_below_raw_m;
        ys[i] = sample.max(ys[i + 1] + min_step_m);
    }
    ys
}

fn build_sw_waterfall_profile(pts: &[[f32; 2]]) -> Vec<f32> {
    let n = pts.len();
    let mut ys = vec![0.08_f32; n];
    if n < 2 {
        return ys;
    }
    let (_, _, _, _, wf_cove) = landmark_coast_anchors();
    for (i, p) in pts.iter().enumerate() {
        let dz_rel = p[1] - wf_cove[1];
        let h = if dz_rel <= SW_WF_UPPER_START_DZ_M {
            let t = ((dz_rel + 400.0) / (400.0 + SW_WF_UPPER_START_DZ_M)).clamp(0.0, 1.0);
            lerp(34.0, SW_WF_UPPER_H_M, t)
        } else if dz_rel <= -5.0 {
            eval_sw_waterfall_ledge_h(dz_rel)
        } else {
            0.08
        };
        ys[i] = h;
    }
    if let Some(last) = ys.last_mut() {
        *last = 0.08;
    }
    enforce_monotonic_downhill_to_end(&mut ys, 0.08);
    ys
}

fn enforce_monotonic_downhill_to_end(ys: &mut [f32], end_y: f32) {
    if ys.is_empty() {
        return;
    }
    let last = ys.len() - 1;
    ys[last] = end_y;
    for i in (0..last).rev() {
        ys[i] = ys[i].max(ys[i + 1] + 0.01);
    }
}

/// Sample water surface Y along a polyline profile using nearest segment projection.
pub fn sample_profile_y_on_polyline(pts: &[[f32; 2]], ys: &[f32], x: f32, z: f32) -> f32 {
    if pts.len() < 2 || ys.len() != pts.len() {
        return ys.first().copied().unwrap_or(0.08);
    }
    let mut best_d_sq = f32::MAX;
    let mut best_y = ys[0];
    for i in 0..pts.len() - 1 {
        let a = pts[i];
        let b = pts[i + 1];
        let abx = b[0] - a[0];
        let abz = b[1] - a[1];
        let len_sq = (abx * abx + abz * abz).max(0.0001);
        let t = (((x - a[0]) * abx + (z - a[1]) * abz) / len_sq).clamp(0.0, 1.0);
        let dx = x - (a[0] + abx * t);
        let dz = z - (a[1] + abz * t);
        let d_sq = dx * dx + dz * dz;
        if d_sq < best_d_sq {
            best_d_sq = d_sq;
            best_y = lerp(ys[i], ys[i + 1], t);
        }
    }
    best_y
}

/// Carve riverbeds cleanly below `water_y` while preserving dry banks outside `rw + 14 m`.
pub fn apply_river_carve(
    h: f32,
    rd: f32,
    rw: f32,
    is_main: bool,
    water_y: f32,
) -> f32 {
    let bank_outer = rw + 14.0;
    if rd >= bank_outer {
        return h;
    }
    let carve_t = smoothstep(bank_outer, rw * 0.55, rd);
    let bed_depth = if is_main {
        RIVER_MAIN_BED_DEPTH_M
    } else {
        RIVER_TRIB_BED_DEPTH_M
    };
    let target_bed = (water_y - bed_depth).min(h - 0.65);
    let bank_floor = if is_main { -1.9 } else { -0.4 };
    lerp(h, target_bed.max(bank_floor), carve_t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::caves::geometry::{CAVE_FLOOR_TOP_Y_M, cave_interior_floor_local_bounds};
    use crate::world::caves::registry::{SECRET_SITES, local_to_world_arr};
    use crate::world::road_mesh::sample_terrain_mesh_y;

    const MIN_FLOOR_CLEARANCE_M: f32 = 0.15;

    #[test]
    fn all_twelve_caves_keep_terrain_mesh_strictly_below_interior_floors() {
        let map = IslandMap::new();
        let mut failures = Vec::new();
        for spec in &SECRET_SITES {
            let origin_y = map.height(spec.x_m, spec.z_m);
            let floor_world_y = origin_y + CAVE_FLOOR_TOP_Y_M;
            let (lmin, lmax) = cave_interior_floor_local_bounds(spec);
            let mut max_intrusion = f32::NEG_INFINITY;
            let mut worst_pt = [0.0_f32; 2];

            // Sample dense grid across the entire rotated chamber floor footprint (step 1.0 m).
            let mut lx = lmin[0];
            while lx <= lmax[0] + 0.01 {
                let cx = lx.min(lmax[0]);
                let mut lz = lmin[1];
                while lz <= lmax[1] + 0.01 {
                    let cz = lz.min(lmax[1]);
                    let w = local_to_world_arr([spec.x_m, origin_y, spec.z_m], spec.yaw_rad, [cx, 0.0, cz]);
                    let terr_y = sample_terrain_mesh_y(&map, w[0], w[2]);
                    let intrusion = terr_y - floor_world_y;
                    if intrusion > max_intrusion {
                        max_intrusion = intrusion;
                        worst_pt = [w[0], w[2]];
                    }
                    lz += 1.0;
                }
                lx += 1.0;
            }
            if max_intrusion > -MIN_FLOOR_CLEARANCE_M {
                failures.push(format!(
                    "{:?} ({:.1},{:.1}): terr-floor={max_intrusion:+.3} m at ({:.1},{:.1}) (floor_y={floor_world_y:.2}, origin_y={origin_y:.2})",
                    spec.id, spec.x_m, spec.z_m, worst_pt[0], worst_pt[1]
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "Terrain intrudes within {MIN_FLOOR_CLEARANCE_M:.2} m of cave floor:\n{}",
            failures.join("\n")
        );
    }
}
