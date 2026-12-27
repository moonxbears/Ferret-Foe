//! Sculpted terrain elevation, layered Frontier mountain ridges, natural valleys, SW waterfall cliff amphitheater, pond basins, and monotonic river profiles (Godot-free).

use crate::world::caves::geometry::cave_interior_floor_local_bounds;
use crate::world::caves::registry::{SECRET_SITE_COUNT, SECRET_SITES};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::coastline::{
    ShoreKind, channel_center_x, classify_shore_kind, fbm2, land_mask, landmark_coast_anchors,
    lerp, ridged_fbm, smoothstep,
};
use crate::world::map::{District, IslandMap};
use std::sync::OnceLock;

const FRONTIER_TERRACE_START_M: f32 = 16.0;
const FRONTIER_TERRACE_STEP_M: f32 = 7.0;
const BLUFF_RIDGE_MAX_GAIN_M: f32 = 40.0;
const MUSEUM_TERRACE_MIN_H_M: f32 = 9.0;
const EAST_BASE_ELEV_M: f32 = 7.2;
const LOW_BASIN_DATUM_M: f32 = 4.6;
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
    LandformSpec { x_m: -1095.0, z_m: 290.0, rx_m: 175.0, rz_m: 145.0, yaw_rad: -0.35, gain_m: -4.0, power: 1.85 },   // Timber Creek upland hollow (drains downhill onto 32m shelf)
    LandformSpec { x_m: -1285.0, z_m: 290.0, rx_m: 165.0, rz_m: 150.0, yaw_rad: 0.22, gain_m: -5.0, power: 2.00 },   // Alpine Tarn high cirque (~33-35m feeding WaterfallWest)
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

    // Subtle dendritic valley bowl aligned to the Frontier Y-confluence (-910, 48) so streams
    // sit inside a continuous downhill valley rather than hovering above a displaced northern trough.
    let conf_dx = (x + 940.0) / 340.0;
    let conf_dz = (z - 48.0) / 270.0;
    let conf_bowl = smoothstep(1.15, 0.0, (conf_dx * conf_dx + conf_dz * conf_dz).sqrt()) * 16.0;

    let mut frontier_h =
        10.0 + frontier_t * 28.0 + ridge_noise * 32.0 * frontier_t + peak_sum + fine_ridge * frontier_t - conf_bowl;

    // Carve an amphitheater notch along the SW cove waterfall drop (`31.5 m -> 14 m -> -2.2 m cove`).
    let sw_ledge = sw_waterfall_elevation_override(x, z);
    let mut sw_cove_t = 0.0_f32;
    if let Some((override_h, weight, cove_t)) = sw_ledge {
        frontier_h = lerp(frontier_h, override_h, weight);
        sw_cove_t = cove_t * weight;
    }

    // East-facing Rural valley bluff ridge framing the west edge of RedBarnWindmill & Orchard.
    let bluff_gain = eval_rural_bluff_ridge(x, z);

    let gentle = eval_east_elevation(x, z);
    let urban_lift = smoothstep(540.0, 720.0, x) * URBAN_LIFT_M;
    let mega_lift = smoothstep(channel_center_x(z) - 20.0, channel_center_x(z) + 60.0, x) * MEGA_LIFT_M;
    let frontier_floor = lerp(FRONTIER_MIN_HEIGHT_M, SW_WF_COVE_H_M, sw_cove_t);
    let mut h_land = lerp(
        gentle + urban_lift + mega_lift,
        frontier_h.max(frontier_floor),
        frontier_t,
    );

    // Sculpt the bluff ridge outside the SW cove plunge amphitheater.
    if sw_cove_t < 0.01 {
        h_land = h_land.max(4.8 + bluff_gain);
    }
    let bluff_cap_t = smoothstep(-740.0, -880.0, x)
        * smoothstep(-1220.0, -1060.0, x)
        * smoothstep(-580.0, -400.0, z)
        * smoothstep(140.0, -20.0, z);
    if bluff_cap_t > 0.01 {
        let cap_target = 44.0 + fbm2(x * 0.006 + 1.9, z * 0.006 - 2.3, 2) * 9.0;
        h_land = lerp(h_land, h_land.min(cap_target), bluff_cap_t * 0.86);
    }

    // Sculpt a genuine steep rocky cliff escarpment for RidgeCascade along the east-facing bluff
    // (67+ m east of WildernessLodge so the lodge pad stays completely untouched).
    let rc_cliff = ridge_cascade_cliff_override(x, z);
    if let Some((cliff_h, cliff_w)) = rc_cliff {
        h_land = lerp(h_land, cliff_h, cliff_w);
    }

    // Gentle valley depression guiding RiverBranchNorth cleanly down to the Y-confluence (-910, 48).
    let branch_dip = smoothstep(135.0, 28.0, (z - 48.0 + (x + 910.0) * 0.72).abs());
    h_land -= branch_dip * smoothstep(-1200.0, -890.0, x) * smoothstep(-780.0, -910.0, x) * 6.0;
    let land_floor = lerp(INLAND_MIN_HEIGHT_M, SW_WF_COVE_H_M, sw_cove_t);
    h_land = h_land.max(land_floor);

    // Gentle layered Frontier contour strata terracing above 16 m (skipped on sculpted waterfall cliffs).
    if frontier_t > 0.18 && h_land > FRONTIER_TERRACE_START_M && sw_ledge.is_none() && rc_cliff.is_none() {
        let terraced = apply_strata_terracing(h_land, FRONTIER_TERRACE_START_M, FRONTIER_TERRACE_STEP_M);
        h_land = lerp(h_land, terraced, frontier_t * 0.36);
    }

    // Inside the carved SW cove pocket, keep floor strictly submerged beneath SEA_LEVEL (zero shore berm).
    if sw_cove_t > 0.01 {
        lerp(lerp(seabed, h_land, shore_ramp), h_land.min(seabed.max(SW_WF_COVE_H_M)), sw_cove_t)
    } else {
        lerp(seabed, h_land, shore_ramp)
    }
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
    // Align the bluff river pass directly onto the Y-confluence (-910, 48) and RiverBranchSouth.
    let river_gap = 1.0 - smoothstep(155.0, 48.0, (z - 48.0).abs()) * 0.78;
    let n = fbm2(x * 0.007 + 3.2, z * 0.007 - 1.7, 2) * 0.22 + 0.86;
    east_face * west_back * north_fade * south_fade * river_gap * BLUFF_RIDGE_MAX_GAIN_M * n
}

pub(crate) const SW_WF_UPPER_START_DZ_M: f32 = -188.0;
pub(crate) const SW_WF_UPPER_END_DZ_M: f32 = -162.0;
pub(crate) const SW_WF_LOWER_START_DZ_M: f32 = -66.0;
pub(crate) const SW_WF_LOWER_END_DZ_M: f32 = -42.0;
pub(crate) const SW_WF_UPPER_H_M: f32 = 31.5;
pub(crate) const SW_WF_MID_TOP_H_M: f32 = 14.0;
pub(crate) const SW_WF_MID_BOT_H_M: f32 = 12.5;
const SW_WF_COVE_H_M: f32 = -2.2;
const SW_WF_BLEND_WEIGHT: f32 = 0.96;

/// Canonical sculpted rocky cliff escarpment for `RidgeCascade` east of `WildernessLodge`.
pub(crate) const RIDGE_CASCADE_DROP_A_XZ: [f32; 2] = [-1065.0, -358.0];
pub(crate) const RIDGE_CASCADE_DROP_B_XZ: [f32; 2] = [-955.0, -255.0];
pub(crate) const RIDGE_CASCADE_CLIFF_START_S_M: f32 = 30.0;
pub(crate) const RIDGE_CASCADE_CLIFF_END_S_M: f32 = 58.0;
pub(crate) const RIDGE_CASCADE_CLIFF_TOP_M: f32 = 51.0;
pub(crate) const RIDGE_CASCADE_CLIFF_BOT_M: f32 = 25.0;

/// Steep S-curve (`smoothstep` composed twice) so waterfall escarpment faces cross
/// `terrain.gdshader`'s `cliff_normal_threshold` (`0.78`) cleanly on `6.25 m` terrain tiles.
#[inline]
fn steep_smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = smoothstep(edge0, edge1, x);
    t * t * (3.0 - 2.0 * t)
}

/// Canonical two-step rocky cliff profile relative to `wf_cove.z` (shared by terrain and water profile).
#[inline]
pub(crate) fn eval_sw_waterfall_ledge_h(dz_rel: f32) -> f32 {
    let upper_to_mid = steep_smoothstep(SW_WF_UPPER_START_DZ_M, SW_WF_UPPER_END_DZ_M, dz_rel);
    let mid_slope = smoothstep(SW_WF_UPPER_END_DZ_M, SW_WF_LOWER_START_DZ_M, dz_rel);
    let mid_to_cove = steep_smoothstep(SW_WF_LOWER_START_DZ_M, SW_WF_LOWER_END_DZ_M, dz_rel);
    let mut h = lerp(SW_WF_UPPER_H_M, SW_WF_MID_TOP_H_M, upper_to_mid);
    h = lerp(h, SW_WF_MID_BOT_H_M, mid_slope);
    lerp(h, SW_WF_COVE_H_M, mid_to_cove)
}

/// Smooth radial cliff amphitheater aligned strictly to the digitized SW waterfall cove `(-1165, 705)`.
/// Returns `(override_h, blend_weight, cove_submerge_weight)`.
fn sw_waterfall_elevation_override(x: f32, z: f32) -> Option<(f32, f32, f32)> {
    let (_, _, _, _, wf_cove) = landmark_coast_anchors();
    let dx = (x - wf_cove[0]) / 235.0;
    let dz = (z - (wf_cove[1] - 155.0)) / 285.0;
    let r = (dx * dx + dz * dz).sqrt();
    if r >= 1.15 {
        return None;
    }
    let weight = smoothstep(1.15, 0.42, r) * SW_WF_BLEND_WEIGHT;
    let dz_rel = z - wf_cove[1];
    let cove_t = smoothstep(SW_WF_LOWER_START_DZ_M + 4.0, SW_WF_LOWER_END_DZ_M + 2.0, dz_rel)
        * smoothstep(135.0, 68.0, (x - wf_cove[0]).abs());
    Some((eval_sw_waterfall_ledge_h(dz_rel), weight, cove_t))
}

/// Sculpt a localized rocky bluff escarpment along `RidgeCascade`'s east-facing drop segment,
/// keeping `WildernessLodge` (`(-1020, -240)`, `flatten_radius=36 m`) completely undisturbed.
fn ridge_cascade_cliff_override(x: f32, z: f32) -> Option<(f32, f32)> {
    let abx = RIDGE_CASCADE_DROP_B_XZ[0] - RIDGE_CASCADE_DROP_A_XZ[0];
    let abz = RIDGE_CASCADE_DROP_B_XZ[1] - RIDGE_CASCADE_DROP_A_XZ[1];
    let len = abx.hypot(abz).max(1.0);
    let ux = abx / len;
    let uz = abz / len;
    let rx = x - RIDGE_CASCADE_DROP_A_XZ[0];
    let rz = z - RIDGE_CASCADE_DROP_A_XZ[1];
    let s = rx * ux + rz * uz;
    if !(-18.0..=len + 18.0).contains(&s) {
        return None;
    }
    let lat = (rx * (-uz) + rz * ux).abs();
    if lat >= 42.0 {
        return None;
    }
    // Keep strictly clear of WildernessLodge's 36 m pad.
    if (x + 1020.0).hypot(z + 240.0) < 42.0 {
        return None;
    }
    let s_w = smoothstep(-18.0, 10.0, s) * smoothstep(len + 18.0, len - 18.0, s);
    let lat_w = smoothstep(42.0, 18.0, lat);
    let w = s_w * lat_w * 0.94;
    if w <= 0.001 {
        return None;
    }
    let drop_t = steep_smoothstep(RIDGE_CASCADE_CLIFF_START_S_M, RIDGE_CASCADE_CLIFF_END_S_M, s);
    let upper_grad = smoothstep(-10.0, RIDGE_CASCADE_CLIFF_START_S_M, s) * 1.5;
    let lower_grad = smoothstep(RIDGE_CASCADE_CLIFF_END_S_M, len + 12.0, s) * 2.5;
    let h = lerp(RIDGE_CASCADE_CLIFF_TOP_M - upper_grad, RIDGE_CASCADE_CLIFF_BOT_M - lower_grad, drop_t);
    Some((h, w))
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
