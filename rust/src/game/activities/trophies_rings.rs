//! Deterministic placement of 30 Golden Ferret Trophies and 24 Aerial Stunt Rings (Godot-free).
//!
//! Coordinates are in Godot world meters (`+Y` up, `SEA_LEVEL = 0.0`). All 30 Golden Ferret
//! Trophies are guaranteed to sit over strictly dry land (`height > 0.8 m`) using curated landmark
//! perches plus 6 seeded wilderness placements driven by [`ACTIVITIES_SEED`]. All 24 Aerial Stunt
//! Rings span curated landmark ramps, geysers, waterfalls, coastal headlands, and bay bridges.

use crate::game::activities::{is_strictly_dry, resolve_dry_pos};
use crate::world::map::coastline::segment_dist;
use crate::world::map::{IslandMap, RAIL_BALLAST_HALF_W_M, WORLD_HALF_D, WORLD_HALF_W};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// Explicit deterministic RNG seed for seeded wilderness trophy placement.
pub const ACTIVITIES_SEED: u64 = 0x4652_495A_5A59_3031;

/// Total number of collectible Golden Ferret Trophies across the island.
pub const GOLDEN_TROPHY_COUNT: usize = 30;
/// Total number of Aerial Stunt Rings above landmarks, ramps, coasts, and bay bridges.
pub const STUNT_RING_COUNT: usize = 24;

/// 3D sphere radius (meters) within which the ferret collects a Golden Ferret Trophy.
pub const TROPHY_PICKUP_RADIUS_M: f32 = 3.2;
/// 3D sphere radius (meters) within which the ferret clears an Aerial Stunt Ring.
pub const RING_PASS_RADIUS_M: f32 = 5.4;

/// Chaos score bonus awarded when collecting a Golden Ferret Trophy.
pub const TROPHY_REWARD_POINTS: u32 = 400;
/// Chaos score bonus awarded when clearing an Aerial Stunt Ring.
pub const STUNT_RING_REWARD_POINTS: u32 = 350;

const TROPHY_HOVER_Y_M: f32 = 1.45;
const TROPHY_MIN_SPACING_M: f32 = 35.0;
const SEEDED_RIVER_CLEARANCE_M: f32 = 6.0;
const SEEDED_POND_CLEARANCE_M: f32 = 4.0;
const SEEDED_HIGHWAY_CLEARANCE_M: f32 = 9.5;
const SEEDED_RAIL_CLEARANCE_M: f32 = RAIL_BALLAST_HALF_W_M + 2.0;
const SEEDED_STATION_CLEARANCE_M: f32 = 2.5;
const SEEDED_RIVER_BRIDGE_MARGIN_M: f32 = 3.0;
const SEEDED_RIVER_BRIDGE_FOOTING_FACTOR: f32 = 1.22;
const SEEDED_MARGIN_X_M: f32 = 220.0;
const SEEDED_MARGIN_Z_M: f32 = 200.0;
const MAX_SEEDED_ATTEMPTS: usize = 4096;

/// Collectible Golden Ferret Trophy placement in world meters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrophyPlacement {
    /// Zero-based trophy index (`0..GOLDEN_TROPHY_COUNT`).
    pub id: usize,
    /// Human-readable location name shown in toasts and journals.
    pub label: &'static str,
    /// World-space `[x, y, z]` hover position in meters.
    pub pos: [f32; 3],
}

/// Aerial Stunt Ring placement in world meters (`yaw_rad` around `+Y`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StuntRingPlacement {
    /// Zero-based stunt ring index (`0..STUNT_RING_COUNT`).
    pub id: usize,
    /// Human-readable stunt spot name shown in toasts and journals.
    pub label: &'static str,
    /// World-space `[x, y, z]` ring center in meters.
    pub pos: [f32; 3],
    /// Facing yaw around `+Y` in radians.
    pub yaw_rad: f32,
}

struct CuratedTrophyDef {
    label: &'static str,
    x_m: f32,
    z_m: f32,
}

struct CuratedRingDef {
    label: &'static str,
    x_m: f32,
    z_m: f32,
    height_above_ground_m: f32,
    yaw_rad: f32,
}

const CURATED_TROPHIES: [CuratedTrophyDef; 24] = [
    // Frontier (5)
    CuratedTrophyDef { label: "Lookout Ridge Crest", x_m: -1275.0, z_m: -565.0 },
    CuratedTrophyDef { label: "Pine Ridge Stash", x_m: -864.0, z_m: -555.0 },
    CuratedTrophyDef { label: "Timber Mill Flume", x_m: -1011.0, z_m: 357.0 },
    CuratedTrophyDef { label: "Twin Falls Overlook", x_m: -1162.0, z_m: 511.0 },
    CuratedTrophyDef { label: "Mine Portal Ledge", x_m: -1552.0, z_m: 30.0 },
    // Rural (4)
    CuratedTrophyDef { label: "Windmill Loft", x_m: -618.0, z_m: 12.0 },
    CuratedTrophyDef { label: "Orchard Cider Crate", x_m: -348.0, z_m: -118.0 },
    CuratedTrophyDef { label: "Fairground Midway", x_m: -446.0, z_m: -448.0 },
    CuratedTrophyDef { label: "Equestrian Paddock", x_m: -610.0, z_m: 452.0 },
    // Rurban (3)
    CuratedTrophyDef { label: "Conservatory Terrace", x_m: -115.0, z_m: -596.0 },
    CuratedTrophyDef { label: "Amphitheater Arch", x_m: -163.0, z_m: -145.0 },
    CuratedTrophyDef { label: "Clubhouse Green", x_m: -125.0, z_m: 343.0 },
    // Suburban (4)
    CuratedTrophyDef { label: "Water Tower Valve", x_m: 135.0, z_m: -317.0 },
    CuratedTrophyDef { label: "Cul-de-Sac Cabana", x_m: 225.0, z_m: 34.0 },
    CuratedTrophyDef { label: "Skate Bowl Lip", x_m: 240.0, z_m: 290.0 },
    CuratedTrophyDef { label: "Mall Plaza Corner", x_m: 225.0, z_m: 587.0 },
    // Peri-Urban (1)
    CuratedTrophyDef { label: "Food Truck Alley", x_m: 487.0, z_m: -120.0 },
    // Urban (4)
    CuratedTrophyDef { label: "Planetarium Plaza", x_m: 758.0, z_m: -25.0 },
    CuratedTrophyDef { label: "Museum Steps", x_m: 819.0, z_m: 317.0 },
    CuratedTrophyDef { label: "Arcade Marquee", x_m: 686.0, z_m: 472.0 },
    CuratedTrophyDef { label: "Clock Tower Terrace", x_m: 884.0, z_m: 460.0 },
    // Megalopolis (3)
    CuratedTrophyDef { label: "Lighthouse Cape", x_m: 1048.0, z_m: -772.0 },
    CuratedTrophyDef { label: "Obs. Dome Esplanade", x_m: 1527.0, z_m: -683.0 },
    CuratedTrophyDef { label: "Skybridge Concourse", x_m: 1368.0, z_m: -255.0 },
];

const SEEDED_TROPHY_LABELS: [&str; 6] = [
    "West Cliff Relic",
    "Riverbank Nugget",
    "Meadow Idol",
    "Ridgeback Cache",
    "Harbor Driftwood",
    "Promenade Medallion",
];

const CURATED_LAND_RINGS: [CuratedRingDef; 21] = [
    // Frontier (5)
    CuratedRingDef { label: "Lookout Flare Jump", x_m: -1290.0, z_m: -560.0, height_above_ground_m: 12.5, yaw_rad: 1.9 },
    CuratedRingDef { label: "Campground Geyser", x_m: -880.0, z_m: -540.0, height_above_ground_m: 7.5, yaw_rad: 2.35 },
    CuratedRingDef { label: "Timber Flume Drop", x_m: -1030.0, z_m: 350.0, height_above_ground_m: 8.0, yaw_rad: 1.2 },
    CuratedRingDef { label: "Twin Falls Plunge", x_m: -1165.0, z_m: 505.0, height_above_ground_m: 9.5, yaw_rad: 0.2 },
    CuratedRingDef { label: "Wilderness Lodge Leap", x_m: -1010.0, z_m: -230.0, height_above_ground_m: 8.5, yaw_rad: 1.57 },
    // Rural (4)
    CuratedRingDef { label: "Barn Hayloft Vault", x_m: -630.0, z_m: 7.0, height_above_ground_m: 8.5, yaw_rad: 1.57 },
    CuratedRingDef { label: "Fairground Booster", x_m: -465.0, z_m: -451.0, height_above_ground_m: 9.0, yaw_rad: 0.0 },
    CuratedRingDef { label: "Covered Bridge Arch", x_m: -425.0, z_m: 225.0, height_above_ground_m: 9.5, yaw_rad: 1.57 },
    CuratedRingDef { label: "Equestrian Hurdle Arc", x_m: -618.0, z_m: 462.0, height_above_ground_m: 8.0, yaw_rad: 1.2 },
    // Rurban (3)
    CuratedRingDef { label: "Amphitheater Wave", x_m: -172.0, z_m: -145.0, height_above_ground_m: 8.5, yaw_rad: 1.57 },
    CuratedRingDef { label: "Golf Fairway Launch", x_m: -135.0, z_m: 345.0, height_above_ground_m: 8.0, yaw_rad: 1.2 },
    CuratedRingDef { label: "Botanical Conservatory Vault", x_m: -115.0, z_m: -610.0, height_above_ground_m: 9.0, yaw_rad: 0.0 },
    // Suburban (3)
    CuratedRingDef { label: "Water Tower Geyser", x_m: 135.0, z_m: -335.0, height_above_ground_m: 14.5, yaw_rad: 0.0 },
    CuratedRingDef { label: "Poolside Trampoline", x_m: 225.0, z_m: 10.0, height_above_ground_m: 8.5, yaw_rad: 0.0 },
    CuratedRingDef { label: "Skate Park Spine", x_m: 240.0, z_m: 270.0, height_above_ground_m: 7.5, yaw_rad: 0.0 },
    // Peri-Urban (1)
    CuratedRingDef { label: "Food Truck Ramp", x_m: 505.0, z_m: -120.0, height_above_ground_m: 8.0, yaw_rad: -1.57 },
    // Urban (2)
    CuratedRingDef { label: "Fountain Geyser Arc", x_m: 835.0, z_m: 285.0, height_above_ground_m: 10.5, yaw_rad: 2.62 },
    CuratedRingDef { label: "Clock Tower Belfry Loop", x_m: 870.5, z_m: 448.3, height_above_ground_m: 11.5, yaw_rad: 0.85 },
    // Megalopolis (3)
    CuratedRingDef { label: "Skybridge Vault", x_m: 1384.8, z_m: -244.7, height_above_ground_m: 11.0, yaw_rad: -2.11 },
    CuratedRingDef { label: "Lighthouse Cape Draft", x_m: 1035.0, z_m: -760.0, height_above_ground_m: 12.0, yaw_rad: 2.35 },
    CuratedRingDef { label: "Carnival Ferris Jump", x_m: 1520.0, z_m: 285.0, height_above_ground_m: 10.0, yaw_rad: 0.0 },
];

const BRIDGE_RING_SPECS: [(usize, &str, f32, f32); 3] = [
    (0, "North Bridge Approach", 0.22, 5.5),
    (1, "Suspension Span Hoop", 0.50, 6.5),
    (2, "South Crossing Approach", 0.26, 5.5),
];

fn near_any_pond(map: &IslandMap, x_m: f32, z_m: f32, margin_m: f32) -> bool {
    map.ponds.iter().any(|p| {
        let rx = (p.rx_m + margin_m).max(1.0);
        let rz = (p.rz_m + margin_m).max(1.0);
        let dx = (x_m - p.x) / rx;
        let dz = (z_m - p.z) / rz;
        dx * dx + dz * dz < 1.0
    })
}

fn is_spaced_from_trophies(existing: &[TrophyPlacement], x_m: f32, z_m: f32) -> bool {
    let min_sq = TROPHY_MIN_SPACING_M * TROPHY_MIN_SPACING_M;
    for trophy in existing {
        let dx = trophy.pos[0] - x_m;
        let dz = trophy.pos[2] - z_m;
        if dx * dx + dz * dz < min_sq {
            return false;
        }
    }
    true
}

/// Deterministically places all 30 Golden Ferret Trophies on strictly dry land.
pub(crate) fn build_trophies(map: &IslandMap) -> Vec<TrophyPlacement> {
    let mut trophies = Vec::with_capacity(GOLDEN_TROPHY_COUNT);
    for def in &CURATED_TROPHIES {
        let (x_m, ground_y_m, z_m) = resolve_dry_pos(map, def.x_m, def.z_m);
        trophies.push(TrophyPlacement {
            id: trophies.len(),
            label: def.label,
            pos: [x_m, ground_y_m + TROPHY_HOVER_Y_M, z_m],
        });
    }

    let mut rng = StdRng::seed_from_u64(ACTIVITIES_SEED);
    let min_x = -WORLD_HALF_W + SEEDED_MARGIN_X_M;
    let max_x = WORLD_HALF_W - SEEDED_MARGIN_X_M;
    let min_z = -WORLD_HALF_D + SEEDED_MARGIN_Z_M;
    let max_z = WORLD_HALF_D - SEEDED_MARGIN_Z_M;
    let mut attempts = 0_usize;

    while trophies.len() < GOLDEN_TROPHY_COUNT && attempts < MAX_SEEDED_ATTEMPTS {
        attempts += 1;
        let x_m = rng.gen_range(min_x..=max_x);
        let z_m = rng.gen_range(min_z..=max_z);
        if !is_strictly_dry(map, x_m, z_m) {
            continue;
        }
        let (rd_m, rw_m, _) = map.river_dist(x_m, z_m);
        if rd_m <= rw_m + SEEDED_RIVER_CLEARANCE_M {
            continue;
        }
        if near_any_pond(map, x_m, z_m, SEEDED_POND_CLEARANCE_M) {
            continue;
        }
        if map.highway_dist(x_m, z_m) < SEEDED_HIGHWAY_CLEARANCE_M
            || map.rail_dist(x_m, z_m) < SEEDED_RAIL_CLEARANCE_M
            || map.near_rail_station(x_m, z_m, SEEDED_STATION_CLEARANCE_M)
        {
            continue;
        }
        let near_river_bridge = map.river_bridges.iter().any(|rb| {
            let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
            segment_dist(ts, te, x_m, z_m)
                < rb.half_width * SEEDED_RIVER_BRIDGE_FOOTING_FACTOR + SEEDED_RIVER_BRIDGE_MARGIN_M
        });
        if near_river_bridge {
            continue;
        }
        if !is_spaced_from_trophies(&trophies, x_m, z_m) {
            continue;
        }
        let label_idx = trophies.len() - CURATED_TROPHIES.len();
        let label = SEEDED_TROPHY_LABELS
            .get(label_idx)
            .copied()
            .unwrap_or("Golden Ferret Relic");
        trophies.push(TrophyPlacement {
            id: trophies.len(),
            label,
            pos: [x_m, map.height(x_m, z_m) + TROPHY_HOVER_Y_M, z_m],
        });
    }
    trophies
}

/// Deterministically places all 24 Aerial Stunt Rings (21 landmark/coastal hoops + 3 bridge hoops).
pub(crate) fn build_stunt_rings(map: &IslandMap) -> Vec<StuntRingPlacement> {
    let mut rings = Vec::with_capacity(STUNT_RING_COUNT);
    for def in &CURATED_LAND_RINGS {
        let ground_y_m = map.height(def.x_m, def.z_m).max(0.0);
        rings.push(StuntRingPlacement {
            id: rings.len(),
            label: def.label,
            pos: [def.x_m, ground_y_m + def.height_above_ground_m, def.z_m],
            yaw_rad: def.yaw_rad,
        });
    }

    for &(bridge_idx, label, s, clearance_m) in &BRIDGE_RING_SPECS {
        if let Some(spec) = map.bridges.get(bridge_idx) {
            let x_m = spec.start[0] + (spec.end[0] - spec.start[0]) * s;
            let z_m = spec.start[1] + (spec.end[1] - spec.start[1]) * s;
            let dx = spec.end[0] - spec.start[0];
            let dz = spec.end[1] - spec.start[1];
            let y_m = IslandMap::bridge_deck_y(spec, s) + clearance_m;
            rings.push(StuntRingPlacement {
                id: rings.len(),
                label,
                pos: [x_m, y_m, z_m],
                yaw_rad: dx.atan2(dz),
            });
        }
    }
    rings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::activities::MIN_DRY_HEIGHT_M;
    use std::collections::HashSet;

    #[test]
    fn trophies_and_rings_match_counts_are_unique_and_dry() {
        let map = IslandMap::new();
        let trophies_a = build_trophies(&map);
        let trophies_b = build_trophies(&map);
        assert_eq!(trophies_a.len(), GOLDEN_TROPHY_COUNT);
        assert_eq!(trophies_a, trophies_b);

        let mut trophy_labels = HashSet::new();
        for (i, trophy) in trophies_a.iter().enumerate() {
            assert_eq!(trophy.id, i);
            assert!(trophy_labels.insert(trophy.label));
            let h = map.height(trophy.pos[0], trophy.pos[2]);
            assert!(
                map.is_land(trophy.pos[0], trophy.pos[2]) && h > MIN_DRY_HEIGHT_M,
                "Trophy {} ({:?}) is not strictly dry (h={h:.2})",
                trophy.label,
                trophy.pos
            );
            assert!(
                !near_any_pond(&map, trophy.pos[0], trophy.pos[2], 1.0),
                "Trophy {} ({:?}) overlaps a pond",
                trophy.label,
                trophy.pos
            );
            assert!(trophy.pos[1] > h + 0.5);
        }

        let rings_a = build_stunt_rings(&map);
        let rings_b = build_stunt_rings(&map);
        assert_eq!(rings_a.len(), STUNT_RING_COUNT);
        assert_eq!(rings_a, rings_b);

        let mut ring_labels = HashSet::new();
        for (i, ring) in rings_a.iter().enumerate() {
            assert_eq!(ring.id, i);
            assert!(ring_labels.insert(ring.label));
            assert!(
                ring.pos[1] > 5.0,
                "Ring {} ({:?}) should hover well above sea level",
                ring.label,
                ring.pos
            );
        }
    }
}
