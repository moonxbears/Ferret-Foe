//! Organic scatter passes for the 8 base natural dressing kinds across the `4.0 × 2.2 km` island.
//!
//! Clusters single pines/oaks around macro grove edges, scatters talus boulders around outcrops
//! and riverbanks, upgrades shrub size/lushness, packs tight-LOD meadow grass & wildflower tufts
//! into natural patches, lines rivers and coves with cattail reeds, and moors sailboats in bays.

use crate::world::catalog::defs::TREE_PLANTER_TRUNK_SEAT_Y_M;
use crate::world::districts::DistrictLayouts;
use crate::world::dressing::macro_filler::GroveAnchors;
use crate::world::dressing::spatial::{
    ExclusionIndex, GROUND_MIN_HEIGHT_M, GROUND_MIN_LAND_MASK, Obb2, SpatialDiskGrid,
    TREE_GRID_CELL_M, clears_landmarks, clears_transport_and_water, in_rural_vista_corridor,
    is_natural_tree_ground, near_any_bridge_or_approach,
};
use crate::world::dressing::{DressingInstance, DressingKind, WorldDressingLayout};
use crate::world::map::coastline::channel_center_x;
use crate::world::map::{
    District, IslandMap, RAIL_BALLAST_HALF_W_M, RoadCorridorKind, SEA_LEVEL, StreamId,
    corridor_profile, stream_spec,
};
use crate::world::terrain_chunk::in_museum_bay_sightline_wedge;
use rand::Rng;
use rand::rngs::StdRng;
use std::f32::consts::TAU;

// Lush woodland & meadow organic densities (batched per 400 m tile, zero extra draw calls).
const GROVE_EDGE_PINE_TARGET: usize = 1300;
const GROVE_EDGE_OAK_TARGET: usize = 1020;
const GROVE_EDGE_PINE_MIN_RADIUS_M: f32 = 8.5;
const GROVE_EDGE_PINE_MAX_RADIUS_M: f32 = 23.0;
const GROVE_EDGE_PINE_TRUNK_DISK_M: f32 = 3.4;
const GROVE_EDGE_OAK_MIN_RADIUS_M: f32 = 9.0;
const GROVE_EDGE_OAK_MAX_RADIUS_M: f32 = 23.5;
const GROVE_EDGE_OAK_TRUNK_DISK_M: f32 = 3.6;

const FRONTIER_PINE_TARGET: usize = 3200;
const RURAL_TREE_TARGET: usize = 1050;
const RURBAN_TREE_TARGET: usize = 900;
const SUBURBAN_TREE_TARGET: usize = 860;
const CITY_PARK_TREE_TARGET: usize = 620;
const SEAM_BAND_TREE_TARGET: usize = 220;
const RIVER_BANK_TREE_TARGET: usize = 175;
const CENTRAL_PARK_TREE_TARGET: usize = 80;
const SUBURBAN_CENTRAL_PARK_CENTER_XZ: [f32; 2] = [225.0, -195.0];
const CENTRAL_PARK_RING_MIN_M: f32 = 38.0;
const CENTRAL_PARK_RING_MAX_M: f32 = 122.0;

const OUTCROP_TALUS_BOULDER_TARGET: usize = 280;
const HILLSIDE_BOULDER_TARGET: usize = 820;
const GROVE_EDGE_BUSH_TARGET: usize = 1650;
const SHRUB_BUSH_TARGET: usize = 4800;
const GRASS_TUFT_TARGET: usize = 25_000;
const SUBURBAN_LAWN_GRASS_TARGET: usize = 7_000;
const MEADOW_GRASS_TARGET: usize = 9_500;
const SEAM_GRASS_TARGET: usize = GRASS_TUFT_TARGET - SUBURBAN_LAWN_GRASS_TARGET - MEADOW_GRASS_TARGET;
const WILDFLOWER_TARGET: usize = 12_000;
const SUBURBAN_LAWN_FLOWER_TARGET: usize = 3_600;
const MEADOW_FLOWER_TARGET: usize = 4_400;
const SEAM_FLOWER_TARGET: usize = WILDFLOWER_TARGET - SUBURBAN_LAWN_FLOWER_TARGET - MEADOW_FLOWER_TARGET;
const CATTAIL_REED_TARGET: usize = 1_120;
const COASTAL_BOAT_TARGET: usize = 40;

// Seam grass/wildflower offsets derived from canonical `corridor_profile` outer edges (outside curbs & brick sidewalks).
const SEAM_VERGE_MIN_M: f32 = 1.05;
const SEAM_VERGE_MAX_M: f32 = 2.40;
const SEAM_HIGHWAY_OFFSET_MIN_M: f32 =
    corridor_profile(RoadCorridorKind::Highway).outer_half_w_m() + 1.25;
const SEAM_HIGHWAY_OFFSET_MAX_M: f32 =
    corridor_profile(RoadCorridorKind::Highway).outer_half_w_m() + 2.65;
const SEAM_COLLECTOR_OFFSET_MIN_M: f32 =
    corridor_profile(RoadCorridorKind::Collector).outer_half_w_m() + SEAM_VERGE_MIN_M;
const SEAM_COLLECTOR_OFFSET_MAX_M: f32 =
    corridor_profile(RoadCorridorKind::Collector).outer_half_w_m() + SEAM_VERGE_MAX_M;
const SEAM_STEM_OFFSET_MIN_M: f32 =
    corridor_profile(RoadCorridorKind::Stem).outer_half_w_m() + SEAM_VERGE_MIN_M;
const SEAM_STEM_OFFSET_MAX_M: f32 =
    corridor_profile(RoadCorridorKind::Stem).outer_half_w_m() + SEAM_VERGE_MAX_M;
const SEAM_RAIL_OFFSET_MIN_M: f32 = RAIL_BALLAST_HALF_W_M + 2.60;
const SEAM_RAIL_OFFSET_MAX_M: f32 = RAIL_BALLAST_HALF_W_M + 4.00;

const MAX_TREE_GRID_RADIUS_M: f32 = 9.0;
const BUSH_CLUSTER_DISK_RADIUS_M: f32 = 1.3;
const BUSH_BIOME_DISK_RADIUS_M: f32 = 2.1;
const BUSH_MAX_DISK_RADIUS_M: f32 = 2.5;
const BUSH_SINK_M: f32 = 0.20;
const SAILBOAT_WATERLINE_OFFSET_M: f32 = -0.35;
const NATURAL_TREE_SINK_M: f32 = 0.28;

/// Seat trees in the dark soil bed when placed on non-natural paved ground; bare-root otherwise.
#[inline]
fn scattered_tree_y(map: &IslandMap, x: f32, z: f32, ground_y: f32) -> f32 {
    if is_natural_tree_ground(map, x, z) {
        ground_y - NATURAL_TREE_SINK_M
    } else {
        ground_y + TREE_PLANTER_TRUNK_SEAT_Y_M
    }
}

fn foliage_tint(rng: &mut StdRng, district: District, kind: DressingKind) -> [f32; 4] {
    match kind {
        DressingKind::Pine => match district {
            District::Frontier => [
                rng.gen_range(0.84..1.04),
                rng.gen_range(0.94..1.12),
                rng.gen_range(0.86..1.08),
                0.52,
            ],
            _ => [
                rng.gen_range(0.88..1.08),
                rng.gen_range(0.96..1.12),
                rng.gen_range(0.84..1.04),
                0.44,
            ],
        },
        DressingKind::Oak => match district {
            District::Rural => [
                rng.gen_range(0.96..1.16),
                rng.gen_range(0.98..1.14),
                rng.gen_range(0.74..0.92),
                0.52,
            ],
            District::Rurban | District::Suburban | District::PeriUrban => [
                rng.gen_range(0.94..1.14),
                rng.gen_range(0.98..1.14),
                rng.gen_range(0.76..0.94),
                0.46,
            ],
            _ => [
                rng.gen_range(0.90..1.10),
                rng.gen_range(0.96..1.12),
                rng.gen_range(0.78..0.98),
                0.42,
            ],
        },
        // Keep tint blend gentle on bushes so pastel pink/cream/yellow blossoms stay crisp & vibrant.
        DressingKind::Bush => [
            rng.gen_range(0.94..1.10),
            rng.gen_range(0.96..1.10),
            rng.gen_range(0.86..1.02),
            rng.gen_range(0.20..0.34),
        ],
        DressingKind::GrassTuft => match district {
            District::Rural => [
                rng.gen_range(0.98..1.20),
                rng.gen_range(0.98..1.14),
                rng.gen_range(0.66..0.88),
                0.54,
            ],
            District::Frontier => [
                rng.gen_range(0.84..1.04),
                rng.gen_range(0.92..1.10),
                rng.gen_range(0.74..0.94),
                0.48,
            ],
            _ => [
                rng.gen_range(0.92..1.14),
                rng.gen_range(0.96..1.14),
                rng.gen_range(0.76..0.96),
                0.44,
            ],
        },
        DressingKind::Wildflower => [
            rng.gen_range(0.96..1.06),
            rng.gen_range(0.96..1.06),
            rng.gen_range(0.94..1.06),
            rng.gen_range(0.08..0.18),
        ],
        _ => [
            rng.gen_range(0.88..1.08),
            rng.gen_range(0.94..1.12),
            rng.gen_range(0.80..1.00),
            0.40,
        ],
    }
}

/// Scatter all 8 base dressing layers around macro anchors, seams, and across every district biome.
pub(crate) fn scatter_all_foliage_and_props(
    map: &IslandMap,
    districts: &DistrictLayouts,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    anchors: &GroveAnchors,
    layout: &mut WorldDressingLayout,
) {
    let mut tree_anchors = Vec::with_capacity(
        GROVE_EDGE_PINE_TARGET
            + GROVE_EDGE_OAK_TARGET
            + FRONTIER_PINE_TARGET
            + RURAL_TREE_TARGET
            + RURBAN_TREE_TARGET
            + SUBURBAN_TREE_TARGET
            + CITY_PARK_TREE_TARGET
            + SEAM_BAND_TREE_TARGET
            + RIVER_BANK_TREE_TARGET
            + CENTRAL_PARK_TREE_TARGET,
    );

    // 1. Organic grove-edge trees softening silhouettes around macro stands.
    scatter_grove_edge_trees(
        map,
        rng,
        excl,
        tree_grid,
        layout,
        &anchors.pine_groves,
        DressingKind::Pine,
        GROVE_EDGE_PINE_TARGET,
        (GROVE_EDGE_PINE_MIN_RADIUS_M, GROVE_EDGE_PINE_MAX_RADIUS_M),
        GROVE_EDGE_PINE_TRUNK_DISK_M,
        (0.78, 1.38),
        &mut tree_anchors,
    );
    scatter_grove_edge_trees(
        map,
        rng,
        excl,
        tree_grid,
        layout,
        &anchors.oak_groves,
        DressingKind::Oak,
        GROVE_EDGE_OAK_TARGET,
        (GROVE_EDGE_OAK_MIN_RADIUS_M, GROVE_EDGE_OAK_MAX_RADIUS_M),
        GROVE_EDGE_OAK_TRUNK_DISK_M,
        (0.76, 1.24),
        &mut tree_anchors,
    );

    // 2. Standalone biome tree scatter across hills, ridges, greenbelts, and parks.
    scatter_trees(
        map,
        rng,
        excl,
        tree_grid,
        layout,
        [-1900.0, -690.0, -920.0, 920.0],
        FRONTIER_PINE_TARGET,
        88000,
        6.2,
        0.48,
        |d| d == District::Frontier,
        |_, _| DressingKind::Pine,
        (0.84, 1.50),
        true,
        &mut tree_anchors,
    );
    scatter_trees(
        map,
        rng,
        excl,
        tree_grid,
        layout,
        [-840.0, -90.0, -820.0, 860.0],
        RURAL_TREE_TARGET,
        42000,
        8.0,
        0.58,
        |d| d == District::Rural,
        |_, idx| if idx % 4 == 0 { DressingKind::Pine } else { DressingKind::Oak },
        (0.84, 1.34),
        true,
        &mut tree_anchors,
    );
    scatter_trees(
        map,
        rng,
        excl,
        tree_grid,
        layout,
        [-360.0, 65.0, -840.0, 840.0],
        RURBAN_TREE_TARGET,
        38000,
        7.3,
        0.58,
        |d| d == District::Rurban,
        |_, idx| if idx % 3 == 0 { DressingKind::Pine } else { DressingKind::Oak },
        (0.84, 1.30),
        false,
        &mut tree_anchors,
    );
    scatter_trees(
        map,
        rng,
        excl,
        tree_grid,
        layout,
        [-100.0, 580.0, -840.0, 860.0],
        SUBURBAN_TREE_TARGET,
        42000,
        7.2,
        0.60,
        |d| d == District::Suburban,
        |_, idx| if idx % 5 == 0 { DressingKind::Pine } else { DressingKind::Oak },
        (0.82, 1.24),
        false,
        &mut tree_anchors,
    );
    scatter_trees(
        map,
        rng,
        excl,
        tree_grid,
        layout,
        [460.0, 1940.0, -860.0, 820.0],
        CITY_PARK_TREE_TARGET,
        42000,
        7.8,
        0.58,
        |d| matches!(d, District::PeriUrban | District::Urban | District::Megalopolis),
        |d, idx| {
            if d == District::Megalopolis && idx % 2 == 0 {
                DressingKind::Pine
            } else {
                DressingKind::Oak
            }
        },
        (0.78, 1.20),
        false,
        &mut tree_anchors,
    );

    // 2b. Dedicated canopy framing bands matching the illustrated master map (Frontier/Rural seam,
    //     river_main/tributary banks, and Suburban Central Park around (225, -195)).
    scatter_reference_tree_bands(map, rng, excl, tree_grid, layout, &mut tree_anchors);

    // 3. Talus boulders clustered around rock outcrops + hillside/riverbank boulders.
    scatter_boulders(map, rng, excl, tree_grid, &anchors.outcrops, layout);

    // 4. Grove-edge & tree-base flowering bush clusters plus lush biome-wide shrubs.
    let mut bush_grid = SpatialDiskGrid::new(TREE_GRID_CELL_M);
    scatter_grove_and_tree_bushes(
        map,
        rng,
        excl,
        &mut bush_grid,
        anchors,
        &tree_anchors,
        layout,
    );
    scatter_biome_bushes(
        map,
        rng,
        excl,
        &mut bush_grid,
        layout,
        SHRUB_BUSH_TARGET,
        48000,
        (0.85, 1.65),
    );

    // 5. Lush lawn/meadow grass densely clustered across Suburban, Rural, Rurban, Frontier & PeriUrban.
    scatter_clustered_ground_cover(
        map,
        rng,
        excl,
        layout,
        DressingKind::GrassTuft,
        [-420.0, 760.0, -860.0, 820.0],
        SUBURBAN_LAWN_GRASS_TARGET,
        (7, 11),
        (0.25, 4.2),
        (0.82, 1.38),
        |d| matches!(d, District::Suburban | District::Rurban | District::PeriUrban),
    );
    scatter_clustered_ground_cover(
        map,
        rng,
        excl,
        layout,
        DressingKind::GrassTuft,
        [-1880.0, 780.0, -900.0, 900.0],
        MEADOW_GRASS_TARGET,
        (6, 10),
        (0.35, 5.4),
        (0.86, 1.50),
        |d| {
            matches!(
                d,
                District::Frontier
                    | District::Rural
                    | District::Rurban
                    | District::Suburban
                    | District::PeriUrban
            )
        },
    );

    // 6. Colorful pastel wildflower patches densely popping across lawns, verges, and meadows.
    scatter_clustered_ground_cover(
        map,
        rng,
        excl,
        layout,
        DressingKind::Wildflower,
        [-420.0, 920.0, -860.0, 820.0],
        SUBURBAN_LAWN_FLOWER_TARGET,
        (5, 9),
        (0.30, 4.4),
        (1.05, 1.65),
        |d| matches!(d, District::Suburban | District::Rurban | District::PeriUrban),
    );
    scatter_clustered_ground_cover(
        map,
        rng,
        excl,
        layout,
        DressingKind::Wildflower,
        [-1880.0, 860.0, -900.0, 900.0],
        MEADOW_FLOWER_TARGET,
        (5, 9),
        (0.35, 5.0),
        (1.02, 1.60),
        |d| {
            matches!(
                d,
                District::Frontier
                    | District::Rural
                    | District::Rurban
                    | District::Suburban
                    | District::PeriUrban
            )
        },
    );

    // 6b. Seam-tucking grass & wildflowers hugging tree trunks, building bases, and road/rail edges.
    scatter_seam_ground_cover(
        map,
        districts,
        rng,
        excl,
        anchors,
        &tree_anchors,
        SEAM_GRASS_TARGET,
        SEAM_FLOWER_TARGET,
        layout,
    );

    // 7. Richer riverbank & sandy cove cattail reeds.
    scatter_cattail_reeds(map, rng, excl, layout);

    // 8. Bay & coastal moored sailboats dotting outer bays, coves, and shores.
    scatter_coastal_boats(map, rng, excl, layout);
}

#[allow(clippy::too_many_arguments)]
fn scatter_grove_edge_trees(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    anchors: &[[f32; 2]],
    kind: DressingKind,
    target: usize,
    skirt_radius_range_m: (f32, f32),
    trunk_disk_m: f32,
    scale_range: (f32, f32),
    tree_anchors_out: &mut Vec<[f32; 2]>,
) {
    if anchors.is_empty() {
        return;
    }
    let mut placed = 0usize;
    let attempts = target * 8;
    for _ in 0..attempts {
        if placed >= target {
            break;
        }
        let anchor = anchors[rng.gen_range(0..anchors.len())];
        let ang = rng.gen_range(0.0..TAU);
        let rad = rng.gen_range(skirt_radius_range_m.0..skirt_radius_range_m.1);
        let x = anchor[0] + ang.cos() * rad;
        let z = anchor[1] + ang.sin() * rad;
        if map.land_mask(x, z) <= GROUND_MIN_LAND_MASK {
            continue;
        }
        let dist = map.district_at(x, z);
        if dist == District::Ocean {
            continue;
        }
        let h = map.height(x, z);
        if h <= GROUND_MIN_HEIGHT_M + 0.3 || map.normal(x, z)[1] < 0.56 {
            continue;
        }
        if in_museum_bay_sightline_wedge(x, z) || in_rural_vista_corridor(map, x, z) {
            continue;
        }
        if !clears_landmarks(x, z, 7.0)
            || !clears_transport_and_water(map, x, z, true, false)
            || excl.overlaps_disk(x, z, 3.0)
            || tree_grid.overlaps(x, z, trunk_disk_m, MAX_TREE_GRID_RADIUS_M)
        {
            continue;
        }
        let s_xz = rng.gen_range(scale_range.0..scale_range.1);
        let s_y = s_xz * rng.gen_range(0.90..1.18);
        let tint = foliage_tint(rng, dist, kind);
        tree_grid.insert(x, z, trunk_disk_m);
        tree_anchors_out.push([x, z]);
        layout.push(DressingInstance {
            kind,
            x,
            y: scattered_tree_y(map, x, z, h),
            z,
            yaw_rad: rng.gen_range(0.0..TAU),
            scale_xz: s_xz,
            scale_y: s_y,
            custom_tint: tint,
        });
        placed += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn scatter_trees(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    rect: [f32; 4],
    target: usize,
    attempts: usize,
    min_spacing_m: f32,
    min_normal_y: f32,
    district_ok: impl Fn(District) -> bool,
    pick_kind: impl Fn(District, usize) -> DressingKind,
    scale_range: (f32, f32),
    avoid_rural_los: bool,
    tree_anchors_out: &mut Vec<[f32; 2]>,
) {
    let mut placed = 0usize;
    for _ in 0..attempts {
        if placed >= target {
            break;
        }
        let x = rng.gen_range(rect[0]..rect[1]);
        let z = rng.gen_range(rect[2]..rect[3]);
        if map.land_mask(x, z) <= GROUND_MIN_LAND_MASK {
            continue;
        }
        let dist = map.district_at(x, z);
        if !district_ok(dist) {
            continue;
        }
        let h = map.height(x, z);
        if h <= GROUND_MIN_HEIGHT_M + 0.3 || map.normal(x, z)[1] < min_normal_y {
            continue;
        }
        if in_museum_bay_sightline_wedge(x, z) {
            continue;
        }
        if avoid_rural_los && in_rural_vista_corridor(map, x, z) {
            continue;
        }
        if !clears_landmarks(x, z, 7.0)
            || !clears_transport_and_water(map, x, z, true, false)
            || excl.overlaps_disk(x, z, 3.2)
            || tree_grid.overlaps(x, z, min_spacing_m * 0.5, MAX_TREE_GRID_RADIUS_M)
        {
            continue;
        }
        let kind = pick_kind(dist, placed);
        let s_xz = rng.gen_range(scale_range.0..scale_range.1);
        let s_y = s_xz * rng.gen_range(0.90..1.16);
        let tint = foliage_tint(rng, dist, kind);
        tree_grid.insert(x, z, min_spacing_m * 0.5);
        tree_anchors_out.push([x, z]);
        layout.push(DressingInstance {
            kind,
            x,
            y: scattered_tree_y(map, x, z, h),
            z,
            yaw_rad: rng.gen_range(0.0..TAU),
            scale_xz: s_xz,
            scale_y: s_y,
            custom_tint: tint,
        });
        placed += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn try_place_band_tree(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    x: f32,
    z: f32,
    kind: DressingKind,
    min_spacing_m: f32,
    min_normal_y: f32,
    scale_range: (f32, f32),
    avoid_rural_los: bool,
    tree_anchors_out: &mut Vec<[f32; 2]>,
) -> bool {
    if map.land_mask(x, z) <= GROUND_MIN_LAND_MASK {
        return false;
    }
    let dist = map.district_at(x, z);
    if dist == District::Ocean {
        return false;
    }
    let h = map.height(x, z);
    if h <= GROUND_MIN_HEIGHT_M + 0.3 || map.normal(x, z)[1] < min_normal_y {
        return false;
    }
    if in_museum_bay_sightline_wedge(x, z) {
        return false;
    }
    if avoid_rural_los && in_rural_vista_corridor(map, x, z) {
        return false;
    }
    if !clears_landmarks(x, z, 7.0)
        || !clears_transport_and_water(map, x, z, true, false)
        || excl.overlaps_disk(x, z, 3.2)
        || tree_grid.overlaps(x, z, min_spacing_m * 0.5, MAX_TREE_GRID_RADIUS_M)
    {
        return false;
    }
    let s_xz = rng.gen_range(scale_range.0..scale_range.1);
    let s_y = s_xz * rng.gen_range(0.90..1.16);
    let tint = foliage_tint(rng, dist, kind);
    tree_grid.insert(x, z, min_spacing_m * 0.5);
    tree_anchors_out.push([x, z]);
    layout.push(DressingInstance {
        kind,
        x,
        y: scattered_tree_y(map, x, z, h),
        z,
        yaw_rad: rng.gen_range(0.0..TAU),
        scale_xz: s_xz,
        scale_y: s_y,
        custom_tint: tint,
    });
    true
}

/// Reinforce the three iconic canopy bands depicted on the master map:
/// Frontier/Rural seam belt, river banks, and Suburban Central Park framing ring.
fn scatter_reference_tree_bands(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    tree_anchors_out: &mut Vec<[f32; 2]>,
) {
    // 1. Frontier/Rural seam ribbon located dynamically via canonical district classification.
    let mut seam_placed = 0usize;
    for _ in 0..(SEAM_BAND_TREE_TARGET * 14) {
        if seam_placed >= SEAM_BAND_TREE_TARGET {
            break;
        }
        let z = rng.gen_range(-880.0..860.0);
        // Binary search the Frontier -> Rural seam X on this Z row.
        let mut lo = -960.0_f32;
        let mut hi = -640.0_f32;
        if map.district_at(lo, z) != District::Frontier || map.district_at(hi, z) != District::Rural {
            continue;
        }
        for _ in 0..8 {
            let mid = (lo + hi) * 0.5;
            if map.district_at(mid, z) == District::Frontier {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let seam_x = (lo + hi) * 0.5;
        let x = seam_x + rng.gen_range(-44.0..20.0);
        let kind = if seam_placed % 3 == 0 {
            DressingKind::Oak
        } else {
            DressingKind::Pine
        };
        if try_place_band_tree(
            map,
            rng,
            excl,
            tree_grid,
            layout,
            x,
            z,
            kind,
            6.2,
            0.54,
            (0.86, 1.38),
            true,
            tree_anchors_out,
        ) {
            seam_placed += 1;
        }
    }

    // 2. Winding river bank canopy framing along river_main and tributaries.
    let streams: &[(&[[f32; 2]], f32)] = &[
        (&map.river_main, stream_spec(StreamId::RiverMain).wetted_half_w_m),
        (&map.river_branch_n, stream_spec(StreamId::RiverBranchNorth).wetted_half_w_m),
        (&map.river_branch_s, stream_spec(StreamId::RiverBranchSouth).wetted_half_w_m),
    ];
    let mut bank_placed = 0usize;
    for _ in 0..(RIVER_BANK_TREE_TARGET * 14) {
        if bank_placed >= RIVER_BANK_TREE_TARGET {
            break;
        }
        let (pts, half_w) = streams[rng.gen_range(0..streams.len())];
        if pts.len() < 2 {
            continue;
        }
        let si = rng.gen_range(0..(pts.len() - 1));
        let a = pts[si];
        let b = pts[si + 1];
        let dx = b[0] - a[0];
        let dz = b[1] - a[1];
        let len = dx.hypot(dz);
        if len < 0.8 {
            continue;
        }
        let t = rng.gen_range(0.0..1.0);
        let side = if rng.gen_bool(0.5) { 1.0_f32 } else { -1.0_f32 };
        let off = half_w + rng.gen_range(8.5..30.0);
        let x = a[0] + dx * t + (-dz / len) * side * off;
        let z = a[1] + dz * t + (dx / len) * side * off;
        let kind = if bank_placed % 2 == 0 {
            DressingKind::Oak
        } else {
            DressingKind::Pine
        };
        if try_place_band_tree(
            map,
            rng,
            excl,
            tree_grid,
            layout,
            x,
            z,
            kind,
            6.8,
            0.58,
            (0.84, 1.32),
            true,
            tree_anchors_out,
        ) {
            bank_placed += 1;
        }
    }

    // 3. Ornamental Suburban Central Park framing ring around (225, -195), keeping pond open.
    let mut park_placed = 0usize;
    for _ in 0..(CENTRAL_PARK_TREE_TARGET * 16) {
        if park_placed >= CENTRAL_PARK_TREE_TARGET {
            break;
        }
        let ang = rng.gen_range(0.0..TAU);
        let rad = rng.gen_range(CENTRAL_PARK_RING_MIN_M..CENTRAL_PARK_RING_MAX_M);
        let x = SUBURBAN_CENTRAL_PARK_CENTER_XZ[0] + ang.cos() * rad;
        let z = SUBURBAN_CENTRAL_PARK_CENTER_XZ[1] + ang.sin() * rad;
        if map.district_at(x, z) != District::Suburban {
            continue;
        }
        let kind = if park_placed % 4 == 0 {
            DressingKind::Pine
        } else {
            DressingKind::Oak
        };
        if try_place_band_tree(
            map,
            rng,
            excl,
            tree_grid,
            layout,
            x,
            z,
            kind,
            6.6,
            0.66,
            (0.84, 1.24),
            false,
            tree_anchors_out,
        ) {
            park_placed += 1;
        }
    }
}

fn scatter_boulders(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &SpatialDiskGrid,
    outcrops: &[[f32; 2]],
    layout: &mut WorldDressingLayout,
) {
    let mut boulder_grid = SpatialDiskGrid::new(TREE_GRID_CELL_M);
    let mut placed = 0usize;

    // Talus boulders hugging the skirts of macro rock outcrops.
    if !outcrops.is_empty() {
        for _ in 0..(OUTCROP_TALUS_BOULDER_TARGET * 8) {
            if placed >= OUTCROP_TALUS_BOULDER_TARGET {
                break;
            }
            let anchor = outcrops[rng.gen_range(0..outcrops.len())];
            let ang = rng.gen_range(0.0..TAU);
            let rad = rng.gen_range(8.5..15.5);
            let x = anchor[0] + ang.cos() * rad;
            let z = anchor[1] + ang.sin() * rad;
            if map.land_mask(x, z) <= 0.04 {
                continue;
            }
            let h = map.height(x, z);
            if h <= GROUND_MIN_HEIGHT_M {
                continue;
            }
            if !clears_landmarks(x, z, 5.0)
                || !clears_transport_and_water(map, x, z, false, true)
                || excl.overlaps_disk(x, z, 2.4)
                || boulder_grid.overlaps(x, z, 3.8, 4.5)
            {
                continue;
            }
            let s_xz = rng.gen_range(0.75..1.65);
            let s_y = s_xz * rng.gen_range(0.70..1.18);
            let yaw = rng.gen_range(0.0..TAU);
            boulder_grid.insert(x, z, 3.8);
            excl.insert_obb(Obb2 {
                cx: x,
                cz: z,
                hx: 1.3 * s_xz,
                hz: 1.15 * s_xz,
                yaw,
            });
            layout.push(DressingInstance {
                kind: DressingKind::Boulder,
                x,
                y: h - 0.34 * s_y,
                z,
                yaw_rad: yaw,
                scale_xz: s_xz,
                scale_y: s_y,
                custom_tint: [1.0, 1.0, 1.0, 0.0],
            });
            placed += 1;
        }
    }

    let total_target = OUTCROP_TALUS_BOULDER_TARGET + HILLSIDE_BOULDER_TARGET;
    for _ in 0..24000 {
        if placed >= total_target {
            break;
        }
        let x = rng.gen_range(-1900.0..1920.0);
        let z = rng.gen_range(-920.0..920.0);
        if map.land_mask(x, z) <= 0.04 {
            continue;
        }
        let dist = map.district_at(x, z);
        if dist == District::Ocean {
            continue;
        }
        let h = map.height(x, z);
        if h <= GROUND_MIN_HEIGHT_M {
            continue;
        }
        let ny = map.normal(x, z)[1];
        let (rd, rw, _) = map.river_dist(x, z);
        let near_riverbank = rd >= rw - 1.0 && rd <= rw + 13.0;
        let is_hillside = ny < 0.96 || h > 16.0;
        if !near_riverbank
            && !is_hillside
            && matches!(dist, District::Urban | District::Megalopolis | District::Suburban)
        {
            continue;
        }
        if !near_riverbank && !is_hillside && rng.gen_bool(0.75) {
            continue;
        }
        if in_museum_bay_sightline_wedge(x, z) && h > 12.0 {
            continue;
        }
        if !clears_landmarks(x, z, 5.0)
            || !clears_transport_and_water(map, x, z, false, near_riverbank)
            || excl.overlaps_disk(x, z, 2.6)
            || tree_grid.overlaps(x, z, 2.2, 9.0)
            || boulder_grid.overlaps(x, z, 4.5, 4.5)
        {
            continue;
        }
        let s_xz = rng.gen_range(0.72..1.72);
        let s_y = s_xz * rng.gen_range(0.72..1.18);
        let yaw = rng.gen_range(0.0..TAU);
        boulder_grid.insert(x, z, 4.5);
        excl.insert_obb(Obb2 {
            cx: x,
            cz: z,
            hx: 1.3 * s_xz,
            hz: 1.15 * s_xz,
            yaw,
        });
        layout.push(DressingInstance {
            kind: DressingKind::Boulder,
            x,
            y: h - 0.34 * s_y,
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
fn try_place_bush(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    bush_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    x: f32,
    z: f32,
    disk_radius_m: f32,
    scale_range: (f32, f32),
    min_normal_y: f32,
) -> bool {
    if map.land_mask(x, z) <= GROUND_MIN_LAND_MASK {
        return false;
    }
    let dist = map.district_at(x, z);
    if dist == District::Ocean {
        return false;
    }
    let h = map.height(x, z);
    if h <= GROUND_MIN_HEIGHT_M + 0.15 || map.normal(x, z)[1] < min_normal_y {
        return false;
    }
    if !clears_landmarks(x, z, 2.5)
        || !clears_transport_and_water(map, x, z, false, false)
        || excl.overlaps_disk(x, z, 1.6)
        || bush_grid.overlaps(x, z, disk_radius_m, BUSH_MAX_DISK_RADIUS_M)
    {
        return false;
    }
    let s_xz = rng.gen_range(scale_range.0..scale_range.1);
    let s_y = s_xz * rng.gen_range(0.84..1.16);
    let tint = foliage_tint(rng, dist, DressingKind::Bush);
    bush_grid.insert(x, z, disk_radius_m);
    layout.push(DressingInstance {
        kind: DressingKind::Bush,
        x,
        y: h - BUSH_SINK_M,
        z,
        yaw_rad: rng.gen_range(0.0..TAU),
        scale_xz: s_xz,
        scale_y: s_y,
        custom_tint: tint,
    });
    true
}

fn scatter_grove_and_tree_bushes(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    bush_grid: &mut SpatialDiskGrid,
    anchors: &GroveAnchors,
    tree_anchors: &[[f32; 2]],
    layout: &mut WorldDressingLayout,
) {
    let grove_total = anchors.pine_groves.len() + anchors.oak_groves.len();
    if grove_total == 0 && tree_anchors.is_empty() {
        return;
    }
    let mut placed = 0usize;
    let grove_budget = (GROVE_EDGE_BUSH_TARGET * 3) / 5;
    let phases: [(usize, bool); 2] = [
        (grove_budget, true),
        (GROVE_EDGE_BUSH_TARGET, false),
    ];
    for (phase_cap, from_groves) in phases {
        if from_groves && grove_total == 0 {
            continue;
        }
        if !from_groves && tree_anchors.is_empty() {
            continue;
        }
        let max_attempts = phase_cap.saturating_sub(placed) * 6;
        for _ in 0..max_attempts {
            if placed >= phase_cap {
                break;
            }
            let (anchor, rad_range) = if from_groves {
                let idx = rng.gen_range(0..grove_total);
                let pt = if idx < anchors.pine_groves.len() {
                    anchors.pine_groves[idx]
                } else {
                    anchors.oak_groves[idx - anchors.pine_groves.len()]
                };
                (pt, (6.2_f32, 16.0_f32))
            } else {
                let pt = tree_anchors[rng.gen_range(0..tree_anchors.len())];
                (pt, (2.6_f32, 6.8_f32))
            };
            let ang = rng.gen_range(0.0..TAU);
            let rad = rng.gen_range(rad_range.0..rad_range.1);
            let cx = anchor[0] + ang.cos() * rad;
            let cz = anchor[1] + ang.sin() * rad;
            if !try_place_bush(
                map,
                rng,
                excl,
                bush_grid,
                layout,
                cx,
                cz,
                BUSH_CLUSTER_DISK_RADIUS_M,
                (0.85, 1.55),
                0.62,
            ) {
                continue;
            }
            placed += 1;
            let buddies = rng.gen_range(1..=2).min(phase_cap - placed);
            for _ in 0..buddies {
                let ba = rng.gen_range(0.0..TAU);
                let br = rng.gen_range(2.65..4.8);
                let bx = cx + ba.cos() * br;
                let bz = cz + ba.sin() * br;
                if try_place_bush(
                    map,
                    rng,
                    excl,
                    bush_grid,
                    layout,
                    bx,
                    bz,
                    BUSH_CLUSTER_DISK_RADIUS_M,
                    (0.85, 1.38),
                    0.62,
                ) {
                    placed += 1;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn scatter_biome_bushes(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    bush_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    target: usize,
    attempts: usize,
    scale_range: (f32, f32),
) {
    let mut placed = 0usize;
    for _ in 0..attempts {
        if placed >= target {
            break;
        }
        let x = rng.gen_range(-1900.0..1920.0);
        let z = rng.gen_range(-920.0..920.0);
        let dist = map.district_at(x, z);
        if dist == District::Ocean {
            continue;
        }
        if matches!(dist, District::Urban | District::Megalopolis) && rng.gen_bool(0.58) {
            continue;
        }
        if try_place_bush(
            map,
            rng,
            excl,
            bush_grid,
            layout,
            x,
            z,
            BUSH_BIOME_DISK_RADIUS_M,
            scale_range,
            0.66,
        ) {
            placed += 1;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn try_push_ground_cover(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    layout: &mut WorldDressingLayout,
    kind: DressingKind,
    x: f32,
    z: f32,
    disk_pad_m: f32,
    scale_range: (f32, f32),
    override_tint: Option<[f32; 4]>,
) -> bool {
    if map.land_mask(x, z) <= GROUND_MIN_LAND_MASK {
        return false;
    }
    let dist = map.district_at(x, z);
    if dist == District::Ocean {
        return false;
    }
    let h = map.height(x, z);
    if h <= GROUND_MIN_HEIGHT_M || map.normal(x, z)[1] < 0.70 {
        return false;
    }
    if !clears_landmarks(x, z, 1.5)
        || !clears_transport_and_water(map, x, z, false, false)
        || excl.overlaps_disk(x, z, disk_pad_m)
    {
        return false;
    }
    let s_xz = rng.gen_range(scale_range.0..scale_range.1);
    let s_y = s_xz * rng.gen_range(0.82..1.20);
    let tint = override_tint.unwrap_or_else(|| foliage_tint(rng, dist, kind));
    layout.push(DressingInstance {
        kind,
        x,
        y: h - 0.08,
        z,
        yaw_rad: rng.gen_range(0.0..TAU),
        scale_xz: s_xz,
        scale_y: s_y,
        custom_tint: tint,
    });
    true
}

#[allow(clippy::too_many_arguments)]
fn scatter_clustered_ground_cover(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    layout: &mut WorldDressingLayout,
    kind: DressingKind,
    rect: [f32; 4],
    target: usize,
    members_range: (usize, usize),
    member_rad_range_m: (f32, f32),
    scale_range: (f32, f32),
    district_ok: impl Fn(District) -> bool,
) {
    let mut placed = 0usize;
    let avg_members = ((members_range.0 + members_range.1) / 2).max(1);
    let cluster_attempts = (target / avg_members).max(400) * 8;
    for _ in 0..cluster_attempts {
        if placed >= target {
            break;
        }
        let cx = rng.gen_range(rect[0]..rect[1]);
        let cz = rng.gen_range(rect[2]..rect[3]);
        if map.land_mask(cx, cz) <= GROUND_MIN_LAND_MASK {
            continue;
        }
        let dist = map.district_at(cx, cz);
        if !district_ok(dist) {
            continue;
        }
        let ch = map.height(cx, cz);
        if ch <= GROUND_MIN_HEIGHT_M + 0.1 || map.normal(cx, cz)[1] < 0.72 {
            continue;
        }
        if !clears_landmarks(cx, cz, 1.5)
            || !clears_transport_and_water(map, cx, cz, false, false)
            || excl.overlaps_disk(cx, cz, 1.0)
        {
            continue;
        }

        let members = rng.gen_range(members_range.0..=members_range.1).min(target - placed);
        let base_tint = foliage_tint(rng, dist, kind);
        for _ in 0..members {
            let ang = rng.gen_range(0.0..TAU);
            let rad = rng.gen_range(member_rad_range_m.0..member_rad_range_m.1);
            let x = cx + ang.cos() * rad;
            let z = cz + ang.sin() * rad;
            if try_push_ground_cover(
                map,
                rng,
                excl,
                layout,
                kind,
                x,
                z,
                0.75,
                scale_range,
                Some(base_tint),
            ) {
                placed += 1;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn scatter_polyline_edge_seam(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    polylines: &[&[[f32; 2]]],
    offset_range_m: (f32, f32),
    step_m: f32,
    flower_prob: f64,
    grass_cap: usize,
    flower_cap: usize,
    grass_placed: &mut usize,
    flower_placed: &mut usize,
    layout: &mut WorldDressingLayout,
) {
    for &pts in polylines {
        if *grass_placed >= grass_cap && *flower_placed >= flower_cap {
            return;
        }
        for seg in pts.windows(2) {
            let dx = seg[1][0] - seg[0][0];
            let dz = seg[1][1] - seg[0][1];
            let len = dx.hypot(dz);
            if len < 0.8 {
                continue;
            }
            let nx = -dz / len;
            let nz = dx / len;
            let samples = ((len / step_m).ceil() as usize).clamp(1, 10);
            for _ in 0..samples {
                if *grass_placed >= grass_cap && *flower_placed >= flower_cap {
                    return;
                }
                let t = rng.gen_range(0.0..1.0);
                let side = if rng.gen_bool(0.5) { 1.0_f32 } else { -1.0_f32 };
                let off = rng.gen_range(offset_range_m.0..offset_range_m.1);
                let x = seg[0][0] + dx * t + nx * side * off;
                let z = seg[0][1] + dz * t + nz * side * off;
                let dist = map.district_at(x, z);
                if matches!(dist, District::Urban | District::Megalopolis | District::Ocean) {
                    continue;
                }
                let want_flower = *flower_placed < flower_cap && rng.gen_bool(flower_prob);
                if want_flower {
                    if try_push_ground_cover(
                        map,
                        rng,
                        excl,
                        layout,
                        DressingKind::Wildflower,
                        x,
                        z,
                        0.32,
                        (0.76, 1.24),
                        None,
                    ) {
                        *flower_placed += 1;
                    }
                } else if *grass_placed < grass_cap
                    && try_push_ground_cover(
                        map,
                        rng,
                        excl,
                        layout,
                        DressingKind::GrassTuft,
                        x,
                        z,
                        0.30,
                        (0.74, 1.28),
                        None,
                    )
                {
                    *grass_placed += 1;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn scatter_seam_ground_cover(
    map: &IslandMap,
    districts: &DistrictLayouts,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    anchors: &GroveAnchors,
    tree_anchors: &[[f32; 2]],
    grass_target: usize,
    flower_target: usize,
    layout: &mut WorldDressingLayout,
) {
    let mut grass_placed = 0usize;
    let mut flower_placed = 0usize;

    // 1. Building/house perimeter seam tufts (skipping front doorway apron centered at local +Z).
    for (_, _, items) in districts.as_scenes() {
        for it in items {
            if !it.kind.is_building() {
                continue;
            }
            let dist = map.district_at(it.x, it.z);
            if matches!(dist, District::Urban | District::Megalopolis | District::Ocean) {
                continue;
            }
            let he = it.kind.footprint_half_extents();
            let obb = Obb2 {
                cx: it.x,
                cz: it.z,
                hx: he[0] * it.scale,
                hz: he[1] * it.scale,
                yaw: it.yaw_rad,
            };
            for _ in 0..8 {
                if grass_placed >= grass_target && flower_placed >= flower_target {
                    break;
                }
                let side_pick = rng.gen_range(0..4);
                let pad = rng.gen_range(0.55..1.45);
                let (lx, lz) = match side_pick {
                    0 => (-obb.hx - pad, rng.gen_range(-obb.hz..obb.hz)),
                    1 => (obb.hx + pad, rng.gen_range(-obb.hz..obb.hz)),
                    2 => (rng.gen_range(-obb.hx..obb.hx), -obb.hz - pad),
                    _ => {
                        let fx = rng.gen_range(-obb.hx..obb.hx);
                        if fx.abs() < 2.25 {
                            continue;
                        }
                        (fx, obb.hz + pad)
                    }
                };
                let [x, z] = obb.world_pt(lx, lz);
                if flower_placed < flower_target && rng.gen_bool(0.32) {
                    if try_push_ground_cover(
                        map,
                        rng,
                        excl,
                        layout,
                        DressingKind::Wildflower,
                        x,
                        z,
                        0.28,
                        (0.74, 1.18),
                        None,
                    ) {
                        flower_placed += 1;
                    }
                } else if grass_placed < grass_target
                    && try_push_ground_cover(
                        map,
                        rng,
                        excl,
                        layout,
                        DressingKind::GrassTuft,
                        x,
                        z,
                        0.28,
                        (0.72, 1.24),
                        None,
                    )
                {
                    grass_placed += 1;
                }
            }
        }
    }

    // 2. Tree trunk & grove skirt seams anchoring trees naturally into grass carpets.
    let tree_grass_cap = (grass_target * 3) / 5;
    let tree_flower_cap = (flower_target * 2) / 5;
    for anchor in tree_anchors
        .iter()
        .chain(anchors.pine_groves.iter())
        .chain(anchors.oak_groves.iter())
    {
        if grass_placed >= tree_grass_cap && flower_placed >= tree_flower_cap {
            break;
        }
        let dist = map.district_at(anchor[0], anchor[1]);
        if matches!(dist, District::Urban | District::Megalopolis | District::Ocean) {
            continue;
        }
        let count = rng.gen_range(1..=2);
        for _ in 0..count {
            let ang = rng.gen_range(0.0..TAU);
            let rad = rng.gen_range(0.65..2.35);
            let x = anchor[0] + ang.cos() * rad;
            let z = anchor[1] + ang.sin() * rad;
            if flower_placed < tree_flower_cap && rng.gen_bool(0.24) {
                if try_push_ground_cover(
                    map,
                    rng,
                    excl,
                    layout,
                    DressingKind::Wildflower,
                    x,
                    z,
                    0.30,
                    (0.76, 1.24),
                    None,
                ) {
                    flower_placed += 1;
                }
            } else if grass_placed < tree_grass_cap
                && try_push_ground_cover(
                    map,
                    rng,
                    excl,
                    layout,
                    DressingKind::GrassTuft,
                    x,
                    z,
                    0.30,
                    (0.80, 1.32),
                    None,
                )
            {
                grass_placed += 1;
            }
        }
    }

    // 3. Road & rail edge seam tufts tucked cleanly outside canonical full-corridor outer edges.
    let collectors: Vec<&[[f32; 2]]> = map.culdesac_collectors.iter().map(Vec::as_slice).collect();
    let stems: Vec<&[[f32; 2]]> = map.culdesac_stems.iter().map(Vec::as_slice).collect();
    let highway: [&[[f32; 2]]; 1] = [map.highway.as_slice()];
    let rails: [&[[f32; 2]]; 2] = [map.rail_main.as_slice(), map.rail_mega.as_slice()];

    for (polylines, off_range, step_m, flower_p) in [
        (collectors.as_slice(), (SEAM_COLLECTOR_OFFSET_MIN_M, SEAM_COLLECTOR_OFFSET_MAX_M), 4.0, 0.40),
        (stems.as_slice(), (SEAM_STEM_OFFSET_MIN_M, SEAM_STEM_OFFSET_MAX_M), 4.5, 0.38),
        (rails.as_slice(), (SEAM_RAIL_OFFSET_MIN_M, SEAM_RAIL_OFFSET_MAX_M), 4.0, 0.45),
        (highway.as_slice(), (SEAM_HIGHWAY_OFFSET_MIN_M, SEAM_HIGHWAY_OFFSET_MAX_M), 5.5, 0.40),
    ] {
        scatter_polyline_edge_seam(
            map,
            rng,
            excl,
            polylines,
            off_range,
            step_m,
            flower_p,
            grass_target,
            flower_target,
            &mut grass_placed,
            &mut flower_placed,
            layout,
        );
    }
    for (idx, road) in map.secondary_roads.iter().enumerate() {
        let outer_hw = corridor_profile(map.secondary_road_kind(idx)).outer_half_w_m();
        let single = [road.as_slice()];
        scatter_polyline_edge_seam(
            map,
            rng,
            excl,
            &single,
            (outer_hw + SEAM_VERGE_MIN_M, outer_hw + SEAM_VERGE_MAX_M),
            5.0,
            0.38,
            grass_target,
            flower_target,
            &mut grass_placed,
            &mut flower_placed,
            layout,
        );
    }

    // Top up remaining seam budget around lawns if polyline/building seams hit exclusions.
    if grass_placed < grass_target {
        scatter_clustered_ground_cover(
            map,
            rng,
            excl,
            layout,
            DressingKind::GrassTuft,
            [-1400.0, 620.0, -860.0, 820.0],
            grass_target - grass_placed,
            (5, 8),
            (0.3, 3.8),
            (0.82, 1.38),
            |d| matches!(d, District::Suburban | District::Rurban | District::Rural),
        );
    }
    if flower_placed < flower_target {
        scatter_clustered_ground_cover(
            map,
            rng,
            excl,
            layout,
            DressingKind::Wildflower,
            [-1400.0, 620.0, -860.0, 820.0],
            flower_target - flower_placed,
            (3, 6),
            (0.3, 3.6),
            (0.78, 1.28),
            |d| matches!(d, District::Suburban | District::Rurban | District::Rural),
        );
    }
}

fn scatter_cattail_reeds(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    layout: &mut WorldDressingLayout,
) {
    let streams: &[(&[[f32; 2]], f32)] = &[
        (&map.river_main, stream_spec(StreamId::RiverMain).wetted_half_w_m),
        (&map.river_branch_n, stream_spec(StreamId::RiverBranchNorth).wetted_half_w_m),
        (&map.river_branch_s, stream_spec(StreamId::RiverBranchSouth).wetted_half_w_m),
    ];
    let mut placed = 0usize;
    for &(pts, half_w) in streams {
        if pts.len() < 2 {
            continue;
        }
        for seg in pts.windows(2) {
            if placed >= CATTAIL_REED_TARGET {
                break;
            }
            let dx = seg[1][0] - seg[0][0];
            let dz = seg[1][1] - seg[0][1];
            let len = dx.hypot(dz);
            if len < 1.0 {
                continue;
            }
            let nx = -dz / len;
            let nz = dx / len;
            let count = ((len / 1.5).ceil() as usize).clamp(5, 28);
            for _ in 0..count {
                if placed >= CATTAIL_REED_TARGET {
                    break;
                }
                let t = rng.gen_range(0.0..1.0);
                let side = if rng.gen_bool(0.5) { 1.0_f32 } else { -1.0_f32 };
                let bank_off = half_w + rng.gen_range(1.5..13.5);
                let x = seg[0][0] + dx * t + nx * side * bank_off;
                let z = seg[0][1] + dz * t + nz * side * bank_off;
                if map.land_mask(x, z) <= 0.02 {
                    continue;
                }
                let h = map.height(x, z);
                let wy = map.river_water_y(x, z);
                if h < wy - 0.85 || h > wy + 7.5 || h <= 0.15 {
                    continue;
                }
                if !clears_landmarks(x, z, 2.0)
                    || !clears_transport_and_water(map, x, z, false, true)
                    || excl.overlaps_disk(x, z, 1.0)
                {
                    continue;
                }
                let s_xz = rng.gen_range(0.84..1.42);
                let s_y = s_xz * rng.gen_range(0.86..1.26);
                let tint = foliage_tint(rng, District::Rural, DressingKind::CattailReed);
                layout.push(DressingInstance {
                    kind: DressingKind::CattailReed,
                    x,
                    y: h - 0.08,
                    z,
                    yaw_rad: rng.gen_range(0.0..TAU),
                    scale_xz: s_xz,
                    scale_y: s_y,
                    custom_tint: tint,
                });
                placed += 1;
            }
        }
    }

    for _ in 0..11000 {
        if placed >= CATTAIL_REED_TARGET {
            break;
        }
        let x = rng.gen_range(-1780.0..1860.0);
        let z = rng.gen_range(-920.0..940.0);
        let mask = map.land_mask(x, z);
        if !(0.02..=0.11).contains(&mask) {
            continue;
        }
        let h = map.height(x, z);
        if !(0.20..=2.4).contains(&h) || map.normal(x, z)[1] < 0.72 {
            continue;
        }
        if !clears_landmarks(x, z, 2.5)
            || !clears_transport_and_water(map, x, z, false, true)
            || excl.overlaps_disk(x, z, 1.2)
        {
            continue;
        }
        let s_xz = rng.gen_range(0.80..1.35);
        let s_y = s_xz * rng.gen_range(0.82..1.22);
        let tint = foliage_tint(rng, District::Rural, DressingKind::CattailReed);
        layout.push(DressingInstance {
            kind: DressingKind::CattailReed,
            x,
            y: h - 0.08,
            z,
            yaw_rad: rng.gen_range(0.0..TAU),
            scale_xz: s_xz,
            scale_y: s_y,
            custom_tint: tint,
        });
        placed += 1;
    }
}

fn scatter_coastal_boats(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &ExclusionIndex,
    layout: &mut WorldDressingLayout,
) {
    let mut boat_grid = SpatialDiskGrid::new(64.0);
    let mut placed = 0usize;
    for _ in 0..7500 {
        if placed >= COASTAL_BOAT_TARGET {
            break;
        }
        let x = rng.gen_range(-900.0..1920.0);
        let z = rng.gen_range(-1040.0..980.0);
        let mask = map.land_mask(x, z);
        if !(-0.22..=-0.025).contains(&mask) {
            continue;
        }
        if (x - channel_center_x(z)).abs() < 30.0
            || !clears_landmarks(x, z, 12.0)
            || near_any_bridge_or_approach(map, x, z, 38.0)
            || map.rail_dist(x, z) < 28.0
            || excl.overlaps_disk(x, z, 14.0)
            || boat_grid.overlaps(x, z, 38.0, 42.0)
        {
            continue;
        }
        boat_grid.insert(x, z, 38.0);
        layout.push(DressingInstance {
            kind: DressingKind::CoastalBoat,
            x,
            y: SEA_LEVEL + SAILBOAT_WATERLINE_OFFSET_M,
            z,
            yaw_rad: rng.gen_range(0.0..TAU),
            scale_xz: 1.0,
            scale_y: 1.0,
            custom_tint: [1.0, 1.0, 1.0, 0.0],
        });
        placed += 1;
    }
}
