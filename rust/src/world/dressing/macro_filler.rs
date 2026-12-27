//! Deterministic biome-authored macro filler placement across the `4.0 × 2.2 km` island.
//!
//! Places large-scale groves, granite outcrops, coastal sea-stack crags, hedgerow belts,
//! stacked haystack mounds, and mossy fallen logs targeted directly at barren ridges, greenbelts,
//! farm pastures, twin waterfall rims, and outer shorelines while preserving hero sightlines.

use crate::world::dressing::biome_layouts::RURAL_FIELD_YAW_RAD;
use crate::world::dressing::spatial::{
    ExclusionIndex, MACRO_GRID_CELL_M, Obb2, SpatialDiskGrid, validate_coastal_crag_footprint,
    validate_land_footprint,
};
use crate::world::dressing::{DressingInstance, DressingKind, WorldDressingLayout};
use crate::world::map::{District, IslandMap, SEA_LEVEL};
use rand::Rng;
use rand::rngs::StdRng;
use std::f32::consts::TAU;

// Macro filler target counts tuned to fill every vista & sculpted hill/valley while batched per tile.
const FRONTIER_PINE_GROVE_TARGET: usize = 620;
const RURAL_RURBAN_PINE_GROVE_TARGET: usize = 220;
const SUBURBAN_PINE_GROVE_TARGET: usize = 155;
const CITY_BLUFF_PINE_GROVE_TARGET: usize = 105;

const RURAL_OAK_GROVE_TARGET: usize = 230;
const RURBAN_OAK_GROVE_TARGET: usize = 195;
const SUBURBAN_OAK_GROVE_TARGET: usize = 240;
const CITY_PARK_OAK_GROVE_TARGET: usize = 145;

// Trunk-spacing disk factor against `tree_grid` so groves nestle into continuous stands without trunk overlap.
const GROVE_TREE_DISK_SCALE_M: f32 = 6.2;
const MAX_TREE_GRID_RADIUS_M: f32 = 9.0;

const FRONTIER_OUTCROP_TARGET: usize = 195;
const ISLAND_OUTCROP_TARGET: usize = 115;
const COASTAL_CRAG_TARGET: usize = 150;

const RURAL_HEDGEROW_TARGET: usize = 145;
const SUBURBAN_HEDGEROW_TARGET: usize = 115;
const HAYSTACK_MOUND_TARGET: usize = 110;
const FALLEN_LOG_TARGET: usize = 180;

// Small downward embed so macro foundation skirts vanish into slopes with zero floating edges.
const GROVE_MIN_Y_SINK_M: f32 = 0.25;
const OUTCROP_MIN_Y_SINK_M: f32 = 0.55;
const CRAG_MIN_Y_SINK_M: f32 = 0.85;
const CRAG_MAX_BASE_Y_M: f32 = 1.65;
const HEDGEROW_MIN_Y_SINK_M: f32 = 0.25;
const HAYSTACK_MIN_Y_SINK_M: f32 = 0.20;
const FALLEN_LOG_MIN_Y_SINK_M: f32 = 0.22;

/// Grove anchors handed to `scatter.rs` so single trees cluster organically around grove edges.
pub(crate) struct GroveAnchors {
    pub(crate) pine_groves: Vec<[f32; 2]>,
    pub(crate) oak_groves: Vec<[f32; 2]>,
    pub(crate) outcrops: Vec<[f32; 2]>,
}

fn grove_tint(rng: &mut StdRng, district: District, kind: DressingKind) -> [f32; 4] {
    match kind {
        DressingKind::PineGrove => match district {
            District::Frontier => [
                rng.gen_range(0.80..1.04),
                rng.gen_range(0.90..1.12),
                rng.gen_range(0.88..1.14),
                0.62,
            ],
            _ => [
                rng.gen_range(0.86..1.08),
                rng.gen_range(0.94..1.12),
                rng.gen_range(0.86..1.08),
                0.50,
            ],
        },
        DressingKind::OakGrove => match district {
            District::Rural => [
                rng.gen_range(0.95..1.16),
                rng.gen_range(0.94..1.12),
                rng.gen_range(0.76..0.95),
                0.56,
            ],
            District::Rurban | District::Suburban => [
                rng.gen_range(0.90..1.14),
                rng.gen_range(0.95..1.14),
                rng.gen_range(0.78..0.98),
                0.52,
            ],
            _ => [
                rng.gen_range(0.88..1.10),
                rng.gen_range(0.92..1.12),
                rng.gen_range(0.80..1.00),
                0.48,
            ],
        },
        DressingKind::HedgerowBelt => match district {
            District::Rural => [
                rng.gen_range(0.90..1.12),
                rng.gen_range(0.93..1.10),
                rng.gen_range(0.78..0.96),
                0.38,
            ],
            _ => [
                rng.gen_range(0.88..1.10),
                rng.gen_range(0.94..1.12),
                rng.gen_range(0.82..1.00),
                0.34,
            ],
        },
        _ => [1.0, 1.0, 1.0, 0.0],
    }
}

/// Place all 7 macro filler dressing layers and append anchors for organic edge clustering.
pub(crate) fn scatter_macro_filler(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    layout: &mut WorldDressingLayout,
) {
    // 1. Pine groves: Frontier ridges/valleys/falls rims, Rural/Rurban crests, Suburban & City bluffs.
    scatter_groves(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        layout,
        &mut anchors.pine_groves,
        DressingKind::PineGrove,
        [-1900.0, -690.0, -920.0, 920.0],
        FRONTIER_PINE_GROVE_TARGET,
        48000,
        15.5,
        0.48,
        (0.88, 1.34),
        true,
        |d| d == District::Frontier,
    );
    scatter_groves(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        layout,
        &mut anchors.pine_groves,
        DressingKind::PineGrove,
        [-860.0, 60.0, -860.0, 860.0],
        RURAL_RURBAN_PINE_GROVE_TARGET,
        28000,
        18.0,
        0.56,
        (0.84, 1.24),
        true,
        |d| matches!(d, District::Rural | District::Rurban),
    );
    scatter_groves(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        layout,
        &mut anchors.pine_groves,
        DressingKind::PineGrove,
        [-100.0, 580.0, -840.0, 860.0],
        SUBURBAN_PINE_GROVE_TARGET,
        26000,
        17.5,
        0.58,
        (0.82, 1.18),
        false,
        |d| d == District::Suburban,
    );
    scatter_groves(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        layout,
        &mut anchors.pine_groves,
        DressingKind::PineGrove,
        [460.0, 1940.0, -880.0, 840.0],
        CITY_BLUFF_PINE_GROVE_TARGET,
        26000,
        18.5,
        0.56,
        (0.80, 1.16),
        false,
        |d| matches!(d, District::PeriUrban | District::Urban | District::Megalopolis),
    );

    // 2. Oak groves: Rural hillsides, Rurban estates, Suburban greenbelt bowl, City pocket parks.
    scatter_groves(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        layout,
        &mut anchors.oak_groves,
        DressingKind::OakGrove,
        [-850.0, -90.0, -850.0, 860.0],
        RURAL_OAK_GROVE_TARGET,
        30000,
        17.5,
        0.58,
        (0.86, 1.26),
        true,
        |d| d == District::Rural,
    );
    scatter_groves(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        layout,
        &mut anchors.oak_groves,
        DressingKind::OakGrove,
        [-360.0, 80.0, -860.0, 850.0],
        RURBAN_OAK_GROVE_TARGET,
        28000,
        16.8,
        0.58,
        (0.84, 1.22),
        false,
        |d| d == District::Rurban,
    );
    scatter_groves(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        layout,
        &mut anchors.oak_groves,
        DressingKind::OakGrove,
        [-100.0, 580.0, -840.0, 860.0],
        SUBURBAN_OAK_GROVE_TARGET,
        34000,
        16.2,
        0.58,
        (0.82, 1.20),
        false,
        |d| d == District::Suburban,
    );
    scatter_groves(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        layout,
        &mut anchors.oak_groves,
        DressingKind::OakGrove,
        [460.0, 1940.0, -880.0, 840.0],
        CITY_PARK_OAK_GROVE_TARGET,
        30000,
        17.5,
        0.58,
        (0.80, 1.16),
        false,
        |d| matches!(d, District::PeriUrban | District::Urban | District::Megalopolis),
    );

    // 3. Stratified granite rock outcrops (SOLID colliders) on ridges, bluffs, slopes, and gorges.
    scatter_rock_outcrops(map, rng, excl, macro_grid, &mut anchors.outcrops, layout);

    // 4. Coastal sea-stack crags (SOLID colliders) along outer rocky shores and headlands.
    scatter_coastal_crags(map, rng, excl, macro_grid, layout);

    // 5. Lush hedgerow windbreak belts dividing farmland, Rurban estates, and Suburban greenbelts.
    scatter_hedgerow_belts(
        map,
        rng,
        excl,
        macro_grid,
        layout,
        [-860.0, 60.0, -860.0, 860.0],
        RURAL_HEDGEROW_TARGET,
        14000,
        true,
        |d| matches!(d, District::Rural | District::Rurban),
    );
    scatter_hedgerow_belts(
        map,
        rng,
        excl,
        macro_grid,
        layout,
        [-100.0, 620.0, -840.0, 840.0],
        SUBURBAN_HEDGEROW_TARGET,
        13000,
        false,
        |d| matches!(d, District::Suburban | District::PeriUrban),
    );

    // 6. Golden stacked hay-bale mounds (SOLID colliders) across Rural farmland & Rurban pastures.
    scatter_haystack_mounds(map, rng, excl, macro_grid, layout);

    // 7. Mossy fallen old-growth timber logs (SOLID colliders) in Frontier/Rural/Rurban woods.
    scatter_fallen_logs(map, rng, excl, macro_grid, layout);
}

#[allow(clippy::too_many_arguments)]
fn scatter_groves(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    anchors_out: &mut Vec<[f32; 2]>,
    kind: DressingKind,
    rect: [f32; 4],
    target: usize,
    attempts: usize,
    min_spacing_m: f32,
    min_normal_y: f32,
    scale_range: (f32, f32),
    avoid_rural_los: bool,
    district_ok: impl Fn(District) -> bool,
) {
    let he = kind.footprint_half_extents_m();
    let mut placed = 0usize;
    for _ in 0..attempts {
        if placed >= target {
            break;
        }
        let x = rng.gen_range(rect[0]..rect[1]);
        let z = rng.gen_range(rect[2]..rect[3]);
        let dist = map.district_at(x, z);
        if !district_ok(dist) {
            continue;
        }
        if map.normal(x, z)[1] < min_normal_y {
            continue;
        }
        let yaw = rng.gen_range(0.0..TAU);
        let s_xz = rng.gen_range(scale_range.0..scale_range.1);
        let s_y = s_xz * rng.gen_range(0.90..1.14);
        let tree_disk_m = GROVE_TREE_DISK_SCALE_M * s_xz;
        if macro_grid.overlaps(x, z, min_spacing_m * 0.5, 16.0)
            || tree_grid.overlaps(x, z, tree_disk_m, MAX_TREE_GRID_RADIUS_M)
        {
            continue;
        }
        let Some((min_y, _max_y)) = validate_land_footprint(
            map,
            excl,
            x,
            z,
            yaw,
            he,
            s_xz,
            true,
            false,
            avoid_rural_los,
            6.5,
            2.4,
        ) else {
            continue;
        };
        let tint = grove_tint(rng, dist, kind);
        excl.insert_obb(Obb2 {
            cx: x,
            cz: z,
            hx: he[0] * s_xz,
            hz: he[1] * s_xz,
            yaw,
        });
        macro_grid.insert(x, z, min_spacing_m * 0.5);
        tree_grid.insert(x, z, tree_disk_m);
        anchors_out.push([x, z]);
        layout.push(DressingInstance {
            kind,
            x,
            y: min_y - GROVE_MIN_Y_SINK_M,
            z,
            yaw_rad: yaw,
            scale_xz: s_xz,
            scale_y: s_y,
            custom_tint: tint,
        });
        placed += 1;
    }
}

fn scatter_rock_outcrops(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    macro_grid: &mut SpatialDiskGrid,
    outcrops_out: &mut Vec<[f32; 2]>,
    layout: &mut WorldDressingLayout,
) {
    let he = DressingKind::RockOutcrop.footprint_half_extents_m();
    let bands: [([f32; 4], usize, usize, bool); 2] = [
        ([-1920.0, -720.0, -940.0, 940.0], FRONTIER_OUTCROP_TARGET, 24000, true),
        ([-780.0, 620.0, -920.0, 920.0], ISLAND_OUTCROP_TARGET, 28000, false),
    ];
    for (rect, target, attempts, frontier_only) in bands {
        let mut placed = 0usize;
        for _ in 0..attempts {
            if placed >= target {
                break;
            }
            let x = rng.gen_range(rect[0]..rect[1]);
            let z = rng.gen_range(rect[2]..rect[3]);
            let dist = map.district_at(x, z);
            if matches!(
                dist,
                District::Ocean | District::PeriUrban | District::Urban | District::Megalopolis
            ) {
                continue;
            }
            if frontier_only && dist != District::Frontier {
                continue;
            }
            let h = map.height(x, z);
            let ny = map.normal(x, z)[1];
            let (rd, rw, _) = map.river_dist(x, z);
            let near_frontier_gorge =
                dist == District::Frontier && rd >= rw + 5.0 && rd <= rw + 24.0;
            // Keep Rural farmland fields and flat riverbanks clear of giant granite outcrops;
            // restrict non-Frontier outcrops strictly to rocky hillsides and ridge rims.
            if dist == District::Rural && (ny >= 0.88 || h < 22.0 || rd < rw + 18.0) {
                continue;
            }
            if !frontier_only && ny >= 0.94 && h <= 20.0 && !near_frontier_gorge {
                continue;
            }
            let yaw = rng.gen_range(0.0..TAU);
            let s_xz = rng.gen_range(0.84..1.38);
            let s_y = s_xz * rng.gen_range(0.76..1.10);
            if macro_grid.overlaps(x, z, 11.5 * s_xz, 16.0) {
                continue;
            }
            let Some((min_y, _max_y)) = validate_land_footprint(
                map,
                excl,
                x,
                z,
                yaw,
                he,
                s_xz,
                true,
                near_frontier_gorge,
                true,
                16.0,
                3.2,
            ) else {
                continue;
            };
            excl.insert_obb(Obb2 {
                cx: x,
                cz: z,
                hx: he[0] * s_xz,
                hz: he[1] * s_xz,
                yaw,
            });
            macro_grid.insert(x, z, 10.0 * s_xz);
            outcrops_out.push([x, z]);
            layout.push(DressingInstance {
                kind: DressingKind::RockOutcrop,
                x,
                y: min_y - OUTCROP_MIN_Y_SINK_M * s_y,
                z,
                yaw_rad: yaw,
                scale_xz: s_xz,
                scale_y: s_y,
                custom_tint: [1.0, 1.0, 1.0, 0.0],
            });
            placed += 1;
        }
    }
}

fn scatter_coastal_crags(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    macro_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
) {
    let he = DressingKind::CoastalCrag.footprint_half_extents_m();
    let mut crag_grid = SpatialDiskGrid::new(MACRO_GRID_CELL_M);
    let mut placed = 0usize;
    for _ in 0..32000 {
        if placed >= COASTAL_CRAG_TARGET {
            break;
        }
        let x = rng.gen_range(-1960.0..1960.0);
        let z = rng.gen_range(-1040.0..1040.0);
        let yaw = rng.gen_range(0.0..TAU);
        let s_xz = rng.gen_range(0.86..1.45);
        let s_y = s_xz * rng.gen_range(0.82..1.28);
        if crag_grid.overlaps(x, z, 16.0, 16.0) || macro_grid.overlaps(x, z, 10.0, 16.0) {
            continue;
        }
        let Some(min_y) = validate_coastal_crag_footprint(map, excl, x, z, yaw, he, s_xz) else {
            continue;
        };
        let base_y = min_y.min(CRAG_MAX_BASE_Y_M).max(SEA_LEVEL - 1.2) - CRAG_MIN_Y_SINK_M * s_y;
        excl.insert_obb(Obb2 {
            cx: x,
            cz: z,
            hx: he[0] * s_xz,
            hz: he[1] * s_xz,
            yaw,
        });
        crag_grid.insert(x, z, 16.0);
        macro_grid.insert(x, z, 8.0);
        layout.push(DressingInstance {
            kind: DressingKind::CoastalCrag,
            x,
            y: base_y,
            z,
            yaw_rad: yaw,
            scale_xz: s_xz,
            scale_y: s_y,
            custom_tint: [1.0, 1.0, 1.0, 0.0],
        });
        placed += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn scatter_hedgerow_belts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    macro_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    rect: [f32; 4],
    target: usize,
    attempts: usize,
    avoid_rural_los: bool,
    district_ok: impl Fn(District) -> bool,
) {
    let he = DressingKind::HedgerowBelt.footprint_half_extents_m();
    let mut placed = 0usize;
    for _ in 0..attempts {
        if placed >= target {
            break;
        }
        let x = rng.gen_range(rect[0]..rect[1]);
        let z = rng.gen_range(rect[2]..rect[3]);
        let dist = map.district_at(x, z);
        if !district_ok(dist) || map.normal(x, z)[1] < 0.72 {
            continue;
        }
        // Align Rural hedgerows along the canonical 26.4 deg patchwork field axes with gentle jitter.
        let yaw = if dist == District::Rural {
            let base = RURAL_FIELD_YAW_RAD
                + if rng.gen_bool(0.5) {
                    0.0
                } else {
                    std::f32::consts::FRAC_PI_2
                };
            base + rng.gen_range(-0.14..0.14)
        } else {
            rng.gen_range(0.0..TAU)
        };
        let s_xz = rng.gen_range(0.90..1.30);
        let s_y = s_xz * rng.gen_range(0.86..1.16);
        if macro_grid.overlaps(x, z, 11.0, 16.0) {
            continue;
        }
        let Some((min_y, _max_y)) = validate_land_footprint(
            map,
            excl,
            x,
            z,
            yaw,
            he,
            s_xz,
            false,
            false,
            avoid_rural_los,
            4.0,
            1.6,
        ) else {
            continue;
        };
        let tint = grove_tint(rng, dist, DressingKind::HedgerowBelt);
        excl.insert_obb(Obb2 {
            cx: x,
            cz: z,
            hx: he[0] * s_xz,
            hz: he[1] * s_xz,
            yaw,
        });
        macro_grid.insert(x, z, 10.5);
        layout.push(DressingInstance {
            kind: DressingKind::HedgerowBelt,
            x,
            y: min_y - HEDGEROW_MIN_Y_SINK_M,
            z,
            yaw_rad: yaw,
            scale_xz: s_xz,
            scale_y: s_y,
            custom_tint: tint,
        });
        placed += 1;
    }
}

fn scatter_haystack_mounds(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    macro_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
) {
    let he = DressingKind::HaystackMound.footprint_half_extents_m();
    let mut placed = 0usize;
    for _ in 0..14000 {
        if placed >= HAYSTACK_MOUND_TARGET {
            break;
        }
        let x = rng.gen_range(-850.0..60.0);
        let z = rng.gen_range(-840.0..840.0);
        let dist = map.district_at(x, z);
        if !matches!(dist, District::Rural | District::Rurban) {
            continue;
        }
        if map.normal(x, z)[1] < 0.80 {
            continue;
        }
        let yaw = rng.gen_range(0.0..TAU);
        let s_xz = rng.gen_range(0.86..1.24);
        let s_y = s_xz * rng.gen_range(0.90..1.14);
        if macro_grid.overlaps(x, z, 11.0, 16.0) {
            continue;
        }
        let Some((min_y, _max_y)) = validate_land_footprint(
            map,
            excl,
            x,
            z,
            yaw,
            he,
            s_xz,
            false,
            false,
            true,
            5.0,
            2.0,
        ) else {
            continue;
        };
        excl.insert_obb(Obb2 {
            cx: x,
            cz: z,
            hx: he[0] * s_xz,
            hz: he[1] * s_xz,
            yaw,
        });
        macro_grid.insert(x, z, 9.0);
        layout.push(DressingInstance {
            kind: DressingKind::HaystackMound,
            x,
            y: min_y - HAYSTACK_MIN_Y_SINK_M,
            z,
            yaw_rad: yaw,
            scale_xz: s_xz,
            scale_y: s_y,
            custom_tint: [1.0, 1.0, 1.0, 0.0],
        });
        placed += 1;
    }
}

fn scatter_fallen_logs(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    macro_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
) {
    let he = DressingKind::FallenLog.footprint_half_extents_m();
    let mut placed = 0usize;
    for _ in 0..18000 {
        if placed >= FALLEN_LOG_TARGET {
            break;
        }
        let x = rng.gen_range(-1900.0..540.0);
        let z = rng.gen_range(-900.0..900.0);
        let dist = map.district_at(x, z);
        if !matches!(
            dist,
            District::Frontier | District::Rural | District::Rurban | District::Suburban
        ) {
            continue;
        }
        let (rd, rw, _) = map.river_dist(x, z);
        let near_riverbank = rd >= rw + 1.5 && rd <= rw + 16.0;
        if map.normal(x, z)[1] < 0.68 {
            continue;
        }
        let yaw = rng.gen_range(0.0..TAU);
        let s_xz = rng.gen_range(0.84..1.28);
        let s_y = s_xz * rng.gen_range(0.88..1.16);
        if macro_grid.overlaps(x, z, 9.5, 16.0) {
            continue;
        }
        let Some((min_y, _max_y)) = validate_land_footprint(
            map,
            excl,
            x,
            z,
            yaw,
            he,
            s_xz,
            false,
            near_riverbank,
            false,
            4.5,
            1.8,
        ) else {
            continue;
        };
        excl.insert_obb(Obb2 {
            cx: x,
            cz: z,
            hx: he[0] * s_xz,
            hz: he[1] * s_xz,
            yaw,
        });
        macro_grid.insert(x, z, 8.0);
        layout.push(DressingInstance {
            kind: DressingKind::FallenLog,
            x,
            y: min_y - FALLEN_LOG_MIN_Y_SINK_M,
            z,
            yaw_rad: yaw,
            scale_xz: s_xz,
            scale_y: s_y,
            custom_tint: [1.0, 1.0, 1.0, 0.0],
        });
        placed += 1;
    }
}
