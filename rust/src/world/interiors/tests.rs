//! Pure-Rust unit tests verifying determinism, bounds, keep-out exclusions, room semantics,
//! archway clearance, separated catalogue placement invariants, architecture/object isolation,
//! and grid-based BFS ferret reachability across all 41 building archetypes.

use super::{
    ALL_ARCHETYPES, ARCHWAY_CEILING_THRESHOLD_M, BuildingArchetype, CEILING_LINER_THICK_M,
    CEILING_LINER_TOP_GAP_M, ExclusionBox, FLOOR_INLAY_BOTTOM_M, FLOOR_INLAY_TOP_M,
    FLOOR_MAT_BOTTOM_Y_M, InteriorSpec, MIN_DOORWAY_HEIGHT_M, RoomKind, generate_interior,
    is_floor_mat_or_rug,
};
use crate::world::buildings::stairwell::{
    stairwell_cutout_exclusion_in_tier_space, stairwell_exclusion_box_in_tier_space,
};
use crate::world::buildings::{BusinessBuildingStyle, business_building_spec, skyline_tower_spec};
use crate::world::catalog::{CatalogAssetId, CatalogCategory};
use crate::world::districts::SKYLINE_SPIRES;
use crate::world::interiors::builder::{batch_interior_meshes, business_floor_archetype};
use std::collections::VecDeque;

const FERRET_RADIUS_M: f32 = 0.35;
const GRID_CELL_M: f32 = 0.25;
const BOUNDS_EPS_M: f32 = 1e-4;
const FERRET_WALK_HEIGHT_M: f32 = 1.05;

fn canonical_spec(archetype: BuildingArchetype, seed: u64) -> InteriorSpec {
    match archetype {
        // Residential
        BuildingArchetype::SuburbanHouse => {
            InteriorSpec::new(archetype, 10.0, 3.96, 8.5, 0.35, 2.6, 2.8, true, seed)
        }
        BuildingArchetype::NeighborhoodHouse => {
            InteriorSpec::new(archetype, 9.8, 3.60, 8.6, 0.35, 2.4, 2.6, true, seed)
        }
        BuildingArchetype::LogCabin => {
            InteriorSpec::new(archetype, 7.4, 3.16, 6.4, 0.35, 2.2, 2.4, true, seed)
        }
        BuildingArchetype::Barracks => {
            InteriorSpec::new(archetype, 12.0, 3.96, 7.5, 0.35, 3.6, 2.8, true, seed)
        }
        // Retail & Businesses
        BuildingArchetype::StripShopGrocery
        | BuildingArchetype::StripShopCafe
        | BuildingArchetype::StripShopBoutique => {
            InteriorSpec::new(archetype, 13.5, 4.96, 11.5, 0.35, 4.2, 3.2, true, seed)
        }
        BuildingArchetype::UrbanMidriseRetail
        | BuildingArchetype::UrbanMidriseOffice
        | BuildingArchetype::UrbanMidriseCafe => {
            InteriorSpec::new(archetype, 13.0, 3.80, 11.0, 0.35, 3.4, 2.8, true, seed)
        }
        BuildingArchetype::MegaBlockCorporateLobby
        | BuildingArchetype::MegaBlockCommercialAtrium => {
            InteriorSpec::new(archetype, 22.0, 5.00, 19.0, 0.40, 4.4, 3.4, true, seed)
        }
        BuildingArchetype::BusinessBankHall => {
            InteriorSpec::new(archetype, 13.0, 3.80, 11.0, 0.40, 3.6, 3.0, true, seed)
        }
        BuildingArchetype::BusinessOfficeFloor
        | BuildingArchetype::BusinessExecutiveSuite
        | BuildingArchetype::BusinessLoftStudio
        | BuildingArchetype::BusinessPenthouseLounge
        | BuildingArchetype::BusinessEcoWorkspace => {
            InteriorSpec::new(archetype, 13.0, 3.45, 11.0, 0.40, 3.6, 2.8, false, seed)
        }
        BuildingArchetype::FarmMarket => {
            InteriorSpec::new(archetype, 12.0, 3.96, 9.0, 0.35, 4.6, 3.2, true, seed)
        }
        BuildingArchetype::SeafoodMarket => {
            InteriorSpec::new(archetype, 20.0, 4.36, 10.0, 0.35, 5.4, 3.4, true, seed)
        }
        BuildingArchetype::MidwayBooth => {
            InteriorSpec::new(archetype, 9.5, 3.96, 8.0, 0.35, 3.0, 2.8, true, seed)
        }
        BuildingArchetype::ArcadeHall => {
            InteriorSpec::new(archetype, 14.0, 4.76, 10.0, 0.35, 4.4, 3.4, true, seed)
        }
        // Hospitality / Civic / Transit
        BuildingArchetype::WildernessLodge => {
            InteriorSpec::new(archetype, 16.0, 6.16, 14.0, 0.35, 4.2, 3.6, true, seed)
                .with_exclusions(vec![ExclusionBox::from_center_size(
                    [0.0, 3.0, -5.8],
                    [2.8, 6.0, 2.2],
                )])
        }
        BuildingArchetype::GolfClubhouse => {
            InteriorSpec::new(archetype, 14.0, 4.56, 11.0, 0.35, 3.6, 3.0, true, seed)
        }
        BuildingArchetype::BackstageHall => {
            InteriorSpec::new(archetype, 16.0, 5.16, 7.5, 0.35, 4.2, 3.2, true, seed)
        }
        BuildingArchetype::HarborOffice => {
            InteriorSpec::new(archetype, 11.0, 3.96, 8.0, 0.35, 3.2, 2.8, true, seed)
        }
        BuildingArchetype::MetroConcourse => {
            InteriorSpec::new(archetype, 14.0, 5.16, 12.0, 0.35, 4.8, 3.6, true, seed)
        }
        BuildingArchetype::FairPavilion => {
            InteriorSpec::new(archetype, 14.0, 4.56, 11.0, 0.35, 4.8, 3.4, true, seed)
        }
        // Farm / Industrial / Utility
        BuildingArchetype::RedBarn => {
            InteriorSpec::new(archetype, 16.0, 8.96, 20.0, 0.35, 4.6, 4.0, true, seed)
                .with_exclusions(vec![ExclusionBox::from_center_size(
                    [5.2, 2.4, -1.0],
                    [3.0, 4.8, 9.0],
                )])
        }
        BuildingArchetype::StableBarn => {
            InteriorSpec::new(archetype, 16.0, 4.76, 10.0, 0.35, 4.4, 3.6, true, seed)
        }
        BuildingArchetype::SawmillHall => {
            InteriorSpec::new(archetype, 16.0, 5.36, 12.0, 0.35, 4.4, 3.4, true, seed)
        }
        BuildingArchetype::FarmSiloShed => {
            InteriorSpec::new(archetype, 6.6, 3.40, 4.8, 0.30, 2.2, 2.5, true, seed)
        }
        BuildingArchetype::PumpHouse => {
            InteriorSpec::new(archetype, 7.6, 3.36, 6.8, 0.35, 2.2, 2.5, true, seed)
        }
        BuildingArchetype::BoatHouse => {
            InteriorSpec::new(archetype, 10.0, 3.96, 8.0, 0.35, 3.2, 2.8, true, seed)
        }
        // Exhibition / Observatory / Special
        BuildingArchetype::MaritimeMuseum => {
            InteriorSpec::new(archetype, 12.0, 4.36, 10.0, 0.35, 3.8, 3.2, true, seed)
        }
        BuildingArchetype::ObservatoryCore => {
            InteriorSpec::new(archetype, 14.0, 4.56, 14.0, 0.35, 4.2, 3.4, true, seed)
        }
        BuildingArchetype::AquariumHall => {
            InteriorSpec::new(archetype, 22.0, 6.16, 18.0, 0.35, 4.8, 3.6, true, seed)
                .with_exclusions(vec![ExclusionBox::from_center_size(
                    [0.0, 2.6, -2.5],
                    [10.0, 5.2, 4.4],
                )])
        }
        BuildingArchetype::PlanetariumHall => {
            InteriorSpec::new(archetype, 20.0, 5.36, 18.0, 0.35, 4.6, 3.6, true, seed)
                .with_exclusions(vec![ExclusionBox::from_center_size(
                    [0.0, 1.5, 2.0],
                    [6.0, 3.0, 6.0],
                )])
        }
        BuildingArchetype::BotanicalConservatory => {
            InteriorSpec::new(archetype, 18.0, 4.96, 18.0, 0.35, 4.8, 3.6, false, seed)
                .with_exclusions(vec![ExclusionBox::from_center_size(
                    [0.0, 2.0, 0.0],
                    [4.4, 4.0, 4.4],
                )])
        }
        BuildingArchetype::LookoutCab => {
            InteriorSpec::new(archetype, 7.6, 3.36, 7.6, 0.35, 2.2, 2.5, true, seed)
        }
        BuildingArchetype::ClockTowerGround => {
            InteriorSpec::new(archetype, 10.0, 13.76, 10.0, 0.35, 3.0, 3.0, true, seed)
                .with_exclusions(vec![ExclusionBox::from_center_size(
                    [-2.4, 3.0, -2.2],
                    [2.8, 6.0, 4.2],
                )])
        }
    }
}

#[test]
fn all_archetypes_are_deterministic_and_seeded() {
    for &archetype in ALL_ARCHETYPES {
        let spec = canonical_spec(archetype, 0xF0E_1234);
        let plan_a = generate_interior(&spec);
        let plan_b = generate_interior(&spec);
        assert_eq!(plan_a, plan_b, "{archetype:?} must be deterministic for identical seed");
    }

    // Seeded archetypes must vary across seeds.
    let varied_archetypes = [
        BuildingArchetype::SuburbanHouse,
        BuildingArchetype::NeighborhoodHouse,
        BuildingArchetype::StripShopGrocery,
        BuildingArchetype::UrbanMidriseOffice,
        BuildingArchetype::ArcadeHall,
    ];
    for archetype in varied_archetypes {
        let plans: Vec<_> = (1..=8)
            .map(|s| generate_interior(&canonical_spec(archetype, s * 7919)))
            .collect();
        let all_identical = plans.windows(2).all(|w| w[0] == w[1]);
        assert!(!all_identical, "{archetype:?} should exhibit seeded variation");
    }
}

#[test]
fn all_archetypes_stay_strictly_within_interior_bounds() {
    for &archetype in ALL_ARCHETYPES {
        for seed in [101_u64, 2026_u64] {
            let spec = canonical_spec(archetype, seed);
            let plan = generate_interior(&spec);
            let hw = spec.inner_half_w_m() + BOUNDS_EPS_M;
            let hd = spec.inner_half_d_m() + BOUNDS_EPS_M;
            let ch = spec.clear_height_m + BOUNDS_EPS_M;

            for (i, wall) in plan.partitions.iter().enumerate() {
                let (min, max) = wall.aabb();
                assert!(
                    min[0] >= -hw && max[0] <= hw && min[1] >= -BOUNDS_EPS_M && max[1] <= ch && min[2] >= -hd && max[2] <= hd,
                    "{archetype:?} seed {seed} partition #{i} out of bounds: min={min:?} max={max:?} vs ({hw}, {ch}, {hd})"
                );
            }
            for (i, patch) in plan.floor_patches.iter().enumerate() {
                let (min, max) = patch.aabb();
                assert!(
                    min[0] >= -hw && max[0] <= hw && min[1] >= -BOUNDS_EPS_M && max[1] <= ch && min[2] >= -hd && max[2] <= hd,
                    "{archetype:?} seed {seed} floor_patch #{i} out of bounds: min={min:?} max={max:?}"
                );
            }
            for (i, trim) in plan.arch_trim.iter().enumerate() {
                assert!(
                    !trim.collidable,
                    "{archetype:?} seed {seed} arch_trim #{i} must stay visual-only (non-collidable)"
                );
                let (min, max) = trim.aabb();
                assert!(
                    min[0] >= -hw && max[0] <= hw && min[1] >= -BOUNDS_EPS_M && max[1] <= ch && min[2] >= -hd && max[2] <= hd,
                    "{archetype:?} seed {seed} arch_trim #{i} out of bounds: min={min:?} max={max:?}"
                );
            }
            for (i, pl) in plan.placements.iter().enumerate() {
                let (min, max) = pl.world_aabb();
                assert!(
                    min[0] >= -hw && max[0] <= hw && min[1] >= -BOUNDS_EPS_M && max[1] <= ch && min[2] >= -hd && max[2] <= hd,
                    "{archetype:?} seed {seed} placement #{i} ({:?}) out of bounds: min={min:?} max={max:?} vs ({hw}, {ch}, {hd})",
                    pl.asset
                );
            }
            for (i, prop) in plan.prop_slots.iter().enumerate() {
                let [x, y, z] = prop.pos;
                assert!(
                    x >= -hw && x <= hw && y >= -BOUNDS_EPS_M && y <= ch && z >= -hd && z <= hd,
                    "{archetype:?} seed {seed} prop #{i} out of bounds: pos={:?}",
                    prop.pos
                );
            }
        }
    }
}

#[test]
fn zero_overlap_with_door_vent_and_custom_exclusions() {
    for &archetype in ALL_ARCHETYPES {
        for seed in [7_u64, 42_u64, 999_u64] {
            let spec = canonical_spec(archetype, seed);
            let plan = generate_interior(&spec);
            let keepouts = spec.all_keepouts();

            for (i, wall) in plan.partitions.iter().enumerate() {
                let (min, max) = wall.aabb();
                for (ki, k) in keepouts.iter().enumerate() {
                    assert!(
                        !k.intersects_aabb(min, max),
                        "{archetype:?} seed {seed} partition #{i} ({min:?}..{max:?}) overlaps keepout #{ki} ({k:?})"
                    );
                }
            }

            for (i, pl) in plan.placements.iter().enumerate() {
                if !pl.spec().is_collidable() {
                    continue;
                }
                for col in pl.world_colliders() {
                    for (ki, k) in keepouts.iter().enumerate() {
                        assert!(
                            !k.intersects_aabb(col.min_m, col.max_m),
                            "{archetype:?} seed {seed} collidable placement #{i} ({:?}, {:?}..{:?}) overlaps keepout #{ki} ({k:?})",
                            pl.asset,
                            col.min_m,
                            col.max_m
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn bfs_ferret_can_reach_every_room_from_front_door() {
    for &archetype in ALL_ARCHETYPES {
        for seed in [11_u64, 55_u64] {
            let spec = canonical_spec(archetype, seed);
            let plan = generate_interior(&spec);
            let hw = spec.inner_half_w_m();
            let hd = spec.inner_half_d_m();

            let nx = ((spec.inner_width_m() / GRID_CELL_M).ceil() as usize).max(4);
            let nz = ((spec.inner_depth_m() / GRID_CELL_M).ceil() as usize).max(4);
            let mut blocked = vec![false; nx * nz];

            // Collect all low-height solid obstacles that impede a walking ferret.
            let mut obstacles: Vec<([f32; 2], [f32; 2])> = Vec::new();
            for wall in &plan.partitions {
                if !wall.collidable {
                    continue;
                }
                let (min, max) = wall.aabb();
                if min[1] < FERRET_WALK_HEIGHT_M && max[1] > 0.05 {
                    obstacles.push(([min[0], min[2]], [max[0], max[2]]));
                }
            }
            for pl in &plan.placements {
                if !pl.spec().is_collidable() {
                    continue;
                }
                for col in pl.world_colliders() {
                    if col.min_m[1] < FERRET_WALK_HEIGHT_M && col.max_m[1] > 0.05 {
                        obstacles.push(([col.min_m[0], col.min_m[2]], [col.max_m[0], col.max_m[2]]));
                    }
                }
            }
            for ex in &spec.exclusions {
                if ex.min[1] < FERRET_WALK_HEIGHT_M && ex.max[1] > 0.05 {
                    obstacles.push(([ex.min[0], ex.min[2]], [ex.max[0], ex.max[2]]));
                }
            }

            let cell_world = |ix: usize, iz: usize| -> (f32, f32) {
                (
                    -hw + (ix as f32 + 0.5) * GRID_CELL_M,
                    -hd + (iz as f32 + 0.5) * GRID_CELL_M,
                )
            };

            for iz in 0..nz {
                for ix in 0..nx {
                    let (wx, wz) = cell_world(ix, iz);
                    if wx - FERRET_RADIUS_M < -hw - 0.01
                        || wx + FERRET_RADIUS_M > hw + 0.01
                        || wz - FERRET_RADIUS_M < -hd - 0.01
                        || wz + FERRET_RADIUS_M > hd + 0.01
                    {
                        blocked[iz * nx + ix] = true;
                        continue;
                    }
                    let hits_obstacle = obstacles.iter().any(|&(omin, omax)| {
                        wx + FERRET_RADIUS_M > omin[0]
                            && wx - FERRET_RADIUS_M < omax[0]
                            && wz + FERRET_RADIUS_M > omin[1]
                            && wz - FERRET_RADIUS_M < omax[1]
                    });
                    blocked[iz * nx + ix] = hits_obstacle;
                }
            }

            // Start BFS at front door landing center `(0.0, half_d - 0.65)`.
            let start_ix = (((0.0 + hw) / GRID_CELL_M).floor() as isize).clamp(0, nx as isize - 1) as usize;
            let start_iz = (((hd - 0.65 + hd) / GRID_CELL_M).floor() as isize).clamp(0, nz as isize - 1) as usize;
            assert!(
                !blocked[start_iz * nx + start_ix],
                "{archetype:?} seed {seed}: front door landing cell is blocked!"
            );

            let mut visited = vec![false; nx * nz];
            let mut queue = VecDeque::new();
            visited[start_iz * nx + start_ix] = true;
            queue.push_back((start_ix, start_iz));

            while let Some((cx, cz)) = queue.pop_front() {
                let neighbors = [
                    (cx.wrapping_sub(1), cz),
                    (cx + 1, cz),
                    (cx, cz.wrapping_sub(1)),
                    (cx, cz + 1),
                ];
                for (nx_i, nz_i) in neighbors {
                    if nx_i < nx && nz_i < nz {
                        let idx = nz_i * nx + nx_i;
                        if !blocked[idx] && !visited[idx] {
                            visited[idx] = true;
                            queue.push_back((nx_i, nz_i));
                        }
                    }
                }
            }

            for room in &plan.rooms {
                let mut reached_cells = 0_usize;
                for iz in 0..nz {
                    for ix in 0..nx {
                        if !visited[iz * nx + ix] {
                            continue;
                        }
                        let (wx, wz) = cell_world(ix, iz);
                        if room.contains_xz(wx, wz) {
                            reached_cells += 1;
                        }
                    }
                }
                assert!(
                    reached_cells >= 2,
                    "{archetype:?} seed {seed}: ferret cannot reach room '{}' ({:?}); reached_cells={reached_cells}",
                    room.name,
                    room.kind
                );
            }
        }
    }
}

#[test]
fn non_empty_content_and_logical_room_compositions() {
    for &archetype in ALL_ARCHETYPES {
        let plan = generate_interior(&canonical_spec(archetype, 1337));
        assert!(!plan.rooms.is_empty(), "{archetype:?} must have rooms");
        assert!(!plan.floor_patches.is_empty(), "{archetype:?} must have floor patches");
        assert!(
            plan.placements.len() >= 4,
            "{archetype:?} must emit individual catalogue placements (got {})",
            plan.placements.len()
        );
        assert!(
            plan.placements
                .iter()
                .any(|p| p.spec().category == CatalogCategory::Lighting),
            "{archetype:?} must emit standalone ceiling/wall lighting catalogue placements"
        );
        assert!(!plan.prop_slots.is_empty(), "{archetype:?} must have logical chaos prop slots");
    }

    let assert_has_kinds = |archetype: BuildingArchetype, expected: &[RoomKind]| {
        let plan = generate_interior(&canonical_spec(archetype, 42));
        for &kind in expected {
            assert!(
                plan.rooms.iter().any(|r| r.kind == kind),
                "{archetype:?} missing expected room kind {kind:?}; got {:?}",
                plan.rooms.iter().map(|r| r.kind).collect::<Vec<_>>()
            );
        }
    };

    assert_has_kinds(
        BuildingArchetype::SuburbanHouse,
        &[RoomKind::LivingRoom, RoomKind::Kitchen, RoomKind::Bedroom, RoomKind::Bathroom],
    );
    assert_has_kinds(
        BuildingArchetype::NeighborhoodHouse,
        &[RoomKind::LivingRoom, RoomKind::Kitchen, RoomKind::Bedroom, RoomKind::Bathroom],
    );
    assert_has_kinds(
        BuildingArchetype::StripShopGrocery,
        &[RoomKind::RetailFloor, RoomKind::Checkout, RoomKind::StorageRoom, RoomKind::Office],
    );
    assert_has_kinds(
        BuildingArchetype::StripShopCafe,
        &[RoomKind::CafeSeating, RoomKind::ServiceCounter, RoomKind::Kitchen, RoomKind::StorageRoom],
    );
    assert_has_kinds(
        BuildingArchetype::UrbanMidriseOffice,
        &[RoomKind::Office, RoomKind::Reception, RoomKind::ConferenceRoom, RoomKind::BreakRoom],
    );
    assert_has_kinds(
        BuildingArchetype::MegaBlockCorporateLobby,
        &[RoomKind::Lobby, RoomKind::Reception, RoomKind::Office, RoomKind::ConferenceRoom, RoomKind::StorageRoom],
    );
    assert_has_kinds(
        BuildingArchetype::WildernessLodge,
        &[RoomKind::HearthLounge, RoomKind::Reception, RoomKind::DiningHall, RoomKind::Kitchen, RoomKind::Bedroom],
    );
    assert_has_kinds(
        BuildingArchetype::AquariumHall,
        &[RoomKind::Reception, RoomKind::RetailFloor, RoomKind::ExhibitHall, RoomKind::PumpRoom],
    );
    assert_has_kinds(
        BuildingArchetype::RedBarn,
        &[RoomKind::BarnStalls, RoomKind::TackRoom, RoomKind::FeedStorage],
    );
    assert_has_kinds(
        BuildingArchetype::LookoutCab,
        &[RoomKind::LookoutDeck, RoomKind::ControlRoom, RoomKind::Bedroom],
    );
}

#[test]
fn archway_and_lintel_height_invariants_hold() {
    for &archetype in ALL_ARCHETYPES {
        let spec = canonical_spec(archetype, 77);
        let plan = generate_interior(&spec);
        for wall in &plan.partitions {
            let (min, _max) = wall.aabb();
            if spec.clear_height_m <= ARCHWAY_CEILING_THRESHOLD_M {
                assert!(
                    min[1] <= BOUNDS_EPS_M,
                    "{archetype:?} (clear_h={}) should use full open archways with no lintels, found min_y={}",
                    spec.clear_height_m,
                    min[1]
                );
            } else if min[1] > 0.05 {
                assert!(
                    min[1] >= MIN_DOORWAY_HEIGHT_M - BOUNDS_EPS_M,
                    "{archetype:?} lintel min_y={} is below MIN_DOORWAY_HEIGHT_M={MIN_DOORWAY_HEIGHT_M}",
                    min[1]
                );
            }
        }
    }
}

#[test]
fn real_landmark_exclusions_and_vent_reachability_pass() {
    // Exact room-local specs & exclusions for landmark buildings containing HoardDens,
    // central features, ramps, chimneys, vats, and tanks.
    let landmark_cases: Vec<(&str, InteriorSpec)> = vec![
        (
            "FireLookout",
            InteriorSpec::new(BuildingArchetype::LookoutCab, 7.6, 3.36, 7.6, 0.35, 2.2, 2.5, true, 0x4C4D_0001)
                .with_exclusions(vec![
                    ExclusionBox::from_center_size([-1.5, 0.9, -1.5], [2.6, 2.2, 2.6]),
                    ExclusionBox::from_center_size([2.0, 0.9, 0.0], [1.6, 1.8, 1.6]),
                ]),
        ),
        (
            "WildernessLodge",
            InteriorSpec::new(BuildingArchetype::WildernessLodge, 16.0, 6.16, 14.0, 0.45, 4.2, 3.6, true, 0x4C4D_0003)
                .with_exclusions(vec![
                    ExclusionBox::from_center_size([0.0, 3.0, -5.8], [4.8, 6.2, 2.4]),
                    ExclusionBox::from_center_size([0.0, 1.1, -3.5], [2.4, 2.2, 2.0]),
                    ExclusionBox::from_center_size([4.5, 0.9, -4.0], [2.6, 2.2, 2.6]),
                ]),
        ),
        (
            "RedBarn",
            InteriorSpec::new(BuildingArchetype::RedBarn, 16.0, 4.20, 20.0, 0.40, 5.4, 5.0, true, 0x4C4D_0005)
                .with_exclusions(vec![ExclusionBox::from_center_size([5.2, 2.2, 2.4], [3.4, 4.5, 7.6])]),
        ),
        (
            "AppleOrchardMarket",
            InteriorSpec::new(BuildingArchetype::FarmMarket, 12.0, 3.96, 9.0, 0.35, 4.6, 3.2, true, 0x4C4D_0006)
                .with_exclusions(vec![
                    ExclusionBox::from_center_size([-5.0, 1.5, -3.0], [3.6, 3.2, 3.6]),
                    ExclusionBox::from_center_size([0.0, 0.9, -0.2], [2.6, 2.2, 2.6]),
                ]),
        ),
        (
            "WaterTowerPumpHouse",
            InteriorSpec::new(BuildingArchetype::PumpHouse, 7.6, 3.36, 6.8, 0.35, 2.2, 2.5, true, 0x4C4D_000D)
                .with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.6, 2.2, 2.6])]),
        ),
        (
            "PlanetariumHall",
            InteriorSpec::new(BuildingArchetype::PlanetariumHall, 20.0, 5.36, 18.0, 0.40, 4.8, 3.6, true, 0x4C4D_0010)
                .with_exclusions(vec![
                    ExclusionBox::from_center_size([0.0, 1.5, 2.0], [6.4, 3.0, 6.4]),
                    ExclusionBox::from_center_size([0.0, 1.5, -5.0], [3.0, 3.0, 3.0]),
                    ExclusionBox::from_center_size([-5.8, 0.9, -5.8], [2.6, 2.2, 2.6]),
                ]),
        ),
        (
            "AquariumHall",
            InteriorSpec::new(BuildingArchetype::AquariumHall, 22.0, 6.16, 18.0, 0.40, 5.0, 3.6, true, 0x4C4D_0016)
                .with_exclusions(vec![
                    ExclusionBox::from_center_size([0.0, 2.6, -2.0], [11.2, 5.6, 6.2]),
                    ExclusionBox::from_center_size([7.2, 0.9, -5.8], [2.6, 2.2, 2.6]),
                ]),
        ),
        (
            "SuburbanHouseYellow",
            InteriorSpec::new(BuildingArchetype::SuburbanHouse, 10.0, 3.96, 8.5, 0.35, 2.6, 2.8, true, 0x5052_0101)
                .with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.4, 2.2, 2.4])]),
        ),
        (
            "LogCabinWest",
            InteriorSpec::new(BuildingArchetype::LogCabin, 7.4, 3.16, 6.4, 0.35, 2.2, 2.4, true, 0x5052_0001)
                .with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.4, 2.2, 2.4])]),
        ),
        (
            "StripShopBlue",
            InteriorSpec::new(BuildingArchetype::StripShopGrocery, 13.5, 4.96, 11.5, 0.35, 4.2, 3.2, true, 0x5052_0201)
                .with_exclusions(vec![
                    ExclusionBox::from_center_size([-3.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                    ExclusionBox::from_center_size([2.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                    ExclusionBox::from_center_size([0.0, 0.9, 2.0], [1.6, 1.8, 1.8]),
                ]),
        ),
        (
            "MidwayBooth",
            InteriorSpec::new(BuildingArchetype::MidwayBooth, 9.5, 3.96, 8.0, 0.35, 3.0, 2.8, true, 0x4C4D_001A)
                .with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.6, 2.2, 2.6])]),
        ),
        (
            "HarborOffice",
            InteriorSpec::new(BuildingArchetype::HarborOffice, 11.0, 3.96, 8.0, 0.35, 3.2, 2.8, true, 0x4C4D_0015)
                .with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.6, 2.2, 2.6])]),
        ),
    ];

    for (label, spec) in &landmark_cases {
        let plan = generate_interior(spec);
        let keepouts = spec.all_keepouts();
        assert!(
            plan.placements.len() >= 4,
            "{label} produced too few catalogue placements ({})",
            plan.placements.len()
        );
        for (i, wall) in plan.partitions.iter().enumerate() {
            let (min, max) = wall.aabb();
            for (ki, k) in keepouts.iter().enumerate() {
                assert!(
                    !k.intersects_aabb(min, max),
                    "{label} partition #{i} overlaps keepout #{ki}"
                );
            }
        }
        for (i, pl) in plan.placements.iter().enumerate() {
            if !pl.spec().is_collidable() {
                continue;
            }
            for col in pl.world_colliders() {
                for (ki, k) in keepouts.iter().enumerate() {
                    assert!(
                        !k.intersects_aabb(col.min_m, col.max_m),
                        "{label} placement #{i} ({:?}) overlaps keepout #{ki}",
                        pl.asset
                    );
                }
            }
        }

        // Verify left vent landing is also reachable from the front door via BFS.
        let hw = spec.inner_half_w_m();
        let hd = spec.inner_half_d_m();
        let nx = ((spec.inner_width_m() / GRID_CELL_M).ceil() as usize).max(4);
        let nz = ((spec.inner_depth_m() / GRID_CELL_M).ceil() as usize).max(4);
        let mut obstacles: Vec<([f32; 2], [f32; 2])> = Vec::new();
        for wall in &plan.partitions {
            if wall.collidable {
                let (min, max) = wall.aabb();
                if min[1] < FERRET_WALK_HEIGHT_M && max[1] > 0.05 {
                    obstacles.push(([min[0], min[2]], [max[0], max[2]]));
                }
            }
        }
        for pl in &plan.placements {
            if pl.spec().is_collidable() {
                for col in pl.world_colliders() {
                    if col.min_m[1] < FERRET_WALK_HEIGHT_M && col.max_m[1] > 0.05 {
                        obstacles.push(([col.min_m[0], col.min_m[2]], [col.max_m[0], col.max_m[2]]));
                    }
                }
            }
        }
        let mut blocked = vec![false; nx * nz];
        for iz in 0..nz {
            for ix in 0..nx {
                let wx = -hw + (ix as f32 + 0.5) * GRID_CELL_M;
                let wz = -hd + (iz as f32 + 0.5) * GRID_CELL_M;
                if wx - FERRET_RADIUS_M < -hw - 0.01
                    || wx + FERRET_RADIUS_M > hw + 0.01
                    || wz - FERRET_RADIUS_M < -hd - 0.01
                    || wz + FERRET_RADIUS_M > hd + 0.01
                {
                    blocked[iz * nx + ix] = true;
                    continue;
                }
                blocked[iz * nx + ix] = obstacles.iter().any(|&(omin, omax)| {
                    wx + FERRET_RADIUS_M > omin[0]
                        && wx - FERRET_RADIUS_M < omax[0]
                        && wz + FERRET_RADIUS_M > omin[1]
                        && wz - FERRET_RADIUS_M < omax[1]
                });
            }
        }
        let start_ix = (((0.0 + hw) / GRID_CELL_M).floor() as isize).clamp(0, nx as isize - 1) as usize;
        let start_iz = (((hd - 0.65 + hd) / GRID_CELL_M).floor() as isize).clamp(0, nz as isize - 1) as usize;
        let mut visited = vec![false; nx * nz];
        let mut q = VecDeque::new();
        visited[start_iz * nx + start_ix] = true;
        q.push_back((start_ix, start_iz));
        while let Some((cx, cz)) = q.pop_front() {
            for (nx_i, nz_i) in [
                (cx.wrapping_sub(1), cz),
                (cx + 1, cz),
                (cx, cz.wrapping_sub(1)),
                (cx, cz + 1),
            ] {
                if nx_i < nx && nz_i < nz {
                    let idx = nz_i * nx + nx_i;
                    if !blocked[idx] && !visited[idx] {
                        visited[idx] = true;
                        q.push_back((nx_i, nz_i));
                    }
                }
            }
        }
        let vent_ix = (((-hw + 0.65 + hw) / GRID_CELL_M).floor() as isize).clamp(0, nx as isize - 1) as usize;
        let vent_iz = (((0.0 + hd) / GRID_CELL_M).floor() as isize).clamp(0, nz as isize - 1) as usize;
        assert!(
            visited[vent_iz * nx + vent_ix],
            "{label}: ferret cannot reach left vent landing from front door!"
        );
    }
}

#[test]
fn catalog_placements_enforce_unit_scale_lean_colliders_and_populated_rooms() {
    const MAX_COLLIDABLE_PER_ROOM: usize = 45;
    let mut max_room_collidable = 0usize;
    let mut max_building_placements = 0usize;
    let mut min_building_placements = usize::MAX;

    for &archetype in ALL_ARCHETYPES {
        let spec = canonical_spec(archetype, 2026);
        let plan = generate_interior(&spec);

        let total_placements = plan.placements.len();
        let total_collidable = plan
            .placements
            .iter()
            .filter(|p| p.spec().is_collidable())
            .count();
        let total_visual_only = total_placements.saturating_sub(total_collidable);
        max_building_placements = max_building_placements.max(total_placements);
        min_building_placements = min_building_placements.min(total_placements);

        assert!(
            total_collidable >= 1 && total_visual_only >= 1,
            "{archetype:?} must emit both collidable objects and visual-only lighting/decor (collidable={total_collidable}, visual_only={total_visual_only})"
        );

        for pl in &plan.placements {
            let asset_spec = pl.spec();
            if asset_spec.is_collidable() {
                assert!(
                    pl.has_unit_scale(),
                    "{archetype:?}: collidable placement {:?} has non-unit scale {:?}",
                    pl.asset,
                    pl.scale
                );
                assert!(
                    pl.is_upright(),
                    "{archetype:?}: collidable placement {:?} must stay upright, got {:?}",
                    pl.asset,
                    pl.rot_xz_rad
                );
            }
        }

        for room in &plan.rooms {
            let room_collidable = plan
                .placements
                .iter()
                .filter(|p| p.spec().is_collidable() && room.contains_xz(p.pos_m[0], p.pos_m[2]))
                .count();
            max_room_collidable = max_room_collidable.max(room_collidable);
            assert!(
                room_collidable <= MAX_COLLIDABLE_PER_ROOM,
                "{archetype:?} room '{}' ({:?}) exceeded collidable budget: {room_collidable} > {MAX_COLLIDABLE_PER_ROOM}",
                room.name,
                room.kind
            );
        }
    }

    // Verify flagship buildings have populated rooms across the board (no empty foregrounds/conference rooms).
    for flagship in [
        BuildingArchetype::SuburbanHouse,
        BuildingArchetype::StripShopGrocery,
        BuildingArchetype::StripShopCafe,
        BuildingArchetype::UrbanMidriseOffice,
        BuildingArchetype::MegaBlockCorporateLobby,
        BuildingArchetype::WildernessLodge,
    ] {
        let plan = generate_interior(&canonical_spec(flagship, 2026));
        for room in &plan.rooms {
            let rc = plan
                .placements
                .iter()
                .filter(|p| p.spec().is_collidable() && room.contains_xz(p.pos_m[0], p.pos_m[2]))
                .count();
            assert!(
                rc >= 1,
                "{flagship:?} room '{}' ({:?}) has zero collidable catalogue objects!",
                room.name,
                room.kind
            );
        }
    }
    assert!(
        max_room_collidable <= MAX_COLLIDABLE_PER_ROOM
            && min_building_placements >= 4
            && max_building_placements >= min_building_placements
    );
}

#[test]
fn architecture_mesh_batch_excludes_all_furniture_and_lighting_placements() {
    for &archetype in ALL_ARCHETYPES {
        let plan = generate_interior(&canonical_spec(archetype, 9001));
        assert!(
            !plan.placements.is_empty(),
            "{archetype:?} should emit separated catalogue placements"
        );
        let full_batch = batch_interior_meshes(&plan);
        let mut arch_only = plan.clone();
        arch_only.placements.clear();
        arch_only.prop_slots.clear();
        let stripped_batch = batch_interior_meshes(&arch_only);

        assert_eq!(full_batch.surface_count(), stripped_batch.surface_count());
        for ((m1, b1), (m2, b2)) in full_batch
            .iter_surfaces()
            .zip(stripped_batch.iter_surfaces())
        {
            assert_eq!(m1, m2);
            assert_eq!(b1.positions.len(), b2.positions.len());
            assert_eq!(b1.indices.len(), b2.indices.len());
        }
    }
}

#[test]
fn all_business_floors_with_stairwell_exclusions_pass_bounds_cutouts_and_reachability() {
    for &style in BusinessBuildingStyle::ALL {
        let bspec = business_building_spec(style);
        let floors = bspec.floor_count();
        for f in 0..floors {
            let tier = bspec.tier_for_floor(f).expect("valid tier");
            let arch = business_floor_archetype(style, f, floors);
            let stair_ex = stairwell_exclusion_box_in_tier_space(&bspec, f);
            let cutout_ex = stairwell_cutout_exclusion_in_tier_space(&bspec, f);
            let spec = InteriorSpec::new(
                arch,
                tier.width_m,
                tier.clear_height_m,
                tier.depth_m,
                tier.wall_thick_m,
                bspec.door_w_m,
                bspec.door_h_m,
                f == 0,
                0xB151_0000 + (f as u64 * 37),
            )
            .with_exclusions(vec![stair_ex])
            .with_floor_cutouts(vec![cutout_ex]);

            let plan = generate_interior(&spec);
            let keepouts = spec.all_keepouts();
            for (i, wall) in plan.partitions.iter().enumerate() {
                let (min, max) = wall.aabb();
                for k in &keepouts {
                    assert!(
                        !k.intersects_aabb(min, max),
                        "{} floor {f} partition #{i} overlaps keepout {k:?}",
                        bspec.slug
                    );
                }
            }
            for (i, pl) in plan.placements.iter().enumerate() {
                if !pl.spec().is_collidable() {
                    continue;
                }
                for col in pl.world_colliders() {
                    for k in &keepouts {
                        assert!(
                            !k.intersects_aabb(col.min_m, col.max_m),
                            "{} floor {f} placement #{i} ({:?}) overlaps keepout {k:?}",
                            bspec.slug,
                            pl.asset
                        );
                    }
                }
            }
            if f >= 1 {
                let cutout_inner = cutout_ex.expanded_xz(-BOUNDS_EPS_M);
                for (i, patch) in plan.floor_patches.iter().enumerate() {
                    let (min, max) = patch.aabb();
                    assert!(
                        !cutout_inner.intersects_xz(min[0], max[0], min[2], max[2]),
                        "{} floor {f} floor_patch #{i} ({min:?}..{max:?}) covers stairwell cutout {cutout_ex:?}",
                        bspec.slug
                    );
                }
                // Floor immediately outside the west, east, and south edges of the cutout must have
                // textured FloorPatch coverage instead of exposing bare ConcreteSlab.
                let west_x = cutout_ex.min[0] - 0.35;
                let east_x = cutout_ex.max[0] + 0.35;
                let mid_z = (cutout_ex.min[2] + cutout_ex.max[2]) * 0.5;
                let south_x = (cutout_ex.min[0] + cutout_ex.max[0]) * 0.5;
                let south_z = cutout_ex.max[2] + 0.35;
                for (label, px, pz) in [
                    ("west", west_x, mid_z),
                    ("east", east_x, mid_z),
                    ("south", south_x, south_z),
                ] {
                    let covered = plan.floor_patches.iter().any(|patch| {
                        let (min, max) = patch.aabb();
                        px >= min[0] && px <= max[0] && pz >= min[2] && pz <= max[2]
                    });
                    assert!(
                        covered,
                        "{} floor {f} missing textured FloorPatch on {label} stairwell surround ({px:.2}, {pz:.2})",
                        bspec.slug
                    );
                }
            } else {
                // Ground floor has a solid slab beneath the stairs; textured floor inlays must stay continuous.
                let under_stair_x =
                    bspec.stair_core.center_x_m - tier.offset_x_m + bspec.stair_core.width_m * 0.25;
                let under_stair_z = bspec.stair_core.center_z_m - tier.offset_z_m;
                let covered = plan.floor_patches.iter().any(|patch| {
                    let (min, max) = patch.aabb();
                    under_stair_x >= min[0]
                        && under_stair_x <= max[0]
                        && under_stair_z >= min[2]
                        && under_stair_z <= max[2]
                });
                assert!(
                    covered,
                    "{} ground floor 0 is missing textured floor inlay under Flight 2 ({under_stair_x}, {under_stair_z})",
                    bspec.slug
                );
            }
            assert!(
                !plan.placements.is_empty(),
                "{} floor {f} must have separated catalogue placements",
                bspec.slug
            );
            // Top floor (no ascending stairs) must keep a continuous ceiling liner in arch_trim directly over the stairwell.
            if f + 1 == floors {
                let stair_cx = bspec.stair_core.center_x_m - tier.offset_x_m;
                let stair_cz = bspec.stair_core.center_z_m - tier.offset_z_m;
                let ceil_min_y = tier.clear_height_m - 0.08;
                let covered = plan.arch_trim.iter().any(|p| {
                    let (pmin, pmax) = p.aabb();
                    pmin[1] >= ceil_min_y
                        && stair_cx >= pmin[0]
                        && stair_cx <= pmax[0]
                        && stair_cz >= pmin[2]
                        && stair_cz <= pmax[2]
                });
                assert!(
                    covered,
                    "{} top floor {f} is missing continuous ceiling liner in arch_trim over stairwell ({stair_cx}, {stair_cz})",
                    bspec.slug
                );
            }
        }
    }
}

fn aabb_overlap_depth(a_min: [f32; 3], a_max: [f32; 3], b_min: [f32; 3], b_max: [f32; 3]) -> f32 {
    let ox = a_max[0].min(b_max[0]) - a_min[0].max(b_min[0]);
    let oy = a_max[1].min(b_max[1]) - a_min[1].max(b_min[1]);
    let oz = a_max[2].min(b_max[2]) - a_min[2].max(b_min[2]);
    ox.min(oy).min(oz)
}

fn is_wall_decor_asset(asset: CatalogAssetId) -> bool {
    matches!(
        asset,
        CatalogAssetId::WallArtLandscape01
            | CatalogAssetId::WallArtLandscape02
            | CatalogAssetId::WallArtLandscape03
            | CatalogAssetId::WallArtLandscape04
            | CatalogAssetId::WallArtPortrait01
            | CatalogAssetId::WallArtPortrait02
            | CatalogAssetId::WallArtPortrait03
            | CatalogAssetId::WallArtPortrait04
            | CatalogAssetId::WallSconceBrass
            | CatalogAssetId::WallSconceIron
            | CatalogAssetId::WindowCurtainsBlue
            | CatalogAssetId::WindowCurtainsWarm
            | CatalogAssetId::WindowCurtainsFabric
    )
}

fn is_ceiling_light_asset(asset: CatalogAssetId) -> bool {
    matches!(
        asset,
        CatalogAssetId::CeilingPendantBrass
            | CatalogAssetId::CeilingPendantIron
            | CatalogAssetId::CeilingLantern
            | CatalogAssetId::CeilingTrofferSteel
            | CatalogAssetId::CeilingTrofferBrass
            | CatalogAssetId::CeilingRecessedSteel
            | CatalogAssetId::CeilingRecessedBrass
    )
}

fn is_welcome_mat_asset(asset: CatalogAssetId) -> bool {
    matches!(
        asset,
        CatalogAssetId::WelcomeMatRug
            | CatalogAssetId::WelcomeMatOffice
            | CatalogAssetId::WelcomeMatVelvet
    )
}

fn assert_plan_clipping_invariants(label: &str, spec: &InteriorSpec) {
    let plan = generate_interior(spec);
    let keepouts = spec.all_keepouts();
    let ceiling_underside_y =
        spec.clear_height_m - CEILING_LINER_THICK_M - CEILING_LINER_TOP_GAP_M;

    // 1. Zero collidable furniture-vs-furniture interpenetration (> 0.01 m).
    let mut cols: Vec<(CatalogAssetId, [f32; 3], [f32; 3])> = Vec::new();
    for pl in &plan.placements {
        if pl.spec().is_collidable() {
            for c in pl.world_colliders() {
                cols.push((pl.asset, c.min_m, c.max_m));
            }
        }
    }
    for i in 0..cols.len() {
        for j in (i + 1)..cols.len() {
            let depth = aabb_overlap_depth(cols[i].1, cols[i].2, cols[j].1, cols[j].2);
            assert!(
                depth <= 0.01,
                "{label}: collidable furniture {:?} overlaps {:?} by {depth:.4} m",
                cols[i].0,
                cols[j].0
            );
        }
    }

    // 2. Zero wall-decor vs furniture, decor vs decor, decor vs keepouts, decor vs partitions.
    let furn_vis: Vec<(CatalogAssetId, [f32; 3], [f32; 3])> = plan
        .placements
        .iter()
        .filter(|p| {
            !is_floor_mat_or_rug(p.asset)
                && !is_wall_decor_asset(p.asset)
                && !is_ceiling_light_asset(p.asset)
        })
        .map(|p| {
            let (mn, mx) = p.world_aabb();
            (p.asset, mn, mx)
        })
        .collect();
    let decor: Vec<(CatalogAssetId, [f32; 3], [f32; 3])> = plan
        .placements
        .iter()
        .filter(|p| is_wall_decor_asset(p.asset))
        .map(|p| {
            let (mn, mx) = p.world_aabb();
            (p.asset, mn, mx)
        })
        .collect();
    for i in 0..decor.len() {
        let (da, dmin, dmax) = decor[i];
        // Mantel art sits intentionally mounted to HearthFireplace chimney breast.
        for &(fa, fmin, fmax) in &furn_vis {
            if da == CatalogAssetId::WallArtLandscape02 && fa == CatalogAssetId::HearthFireplace {
                continue;
            }
            let depth = aabb_overlap_depth(dmin, dmax, fmin, fmax);
            assert!(
                depth <= 0.01,
                "{label}: wall decor {da:?} clips furniture {fa:?} by {depth:.4} m"
            );
        }
        for j in (i + 1)..decor.len() {
            let depth = aabb_overlap_depth(dmin, dmax, decor[j].1, decor[j].2);
            assert!(
                depth <= 0.01,
                "{label}: wall decor {da:?} overlaps wall decor {:?} by {depth:.4} m",
                decor[j].0
            );
        }
        for (ki, k) in keepouts.iter().enumerate() {
            let depth = aabb_overlap_depth(dmin, dmax, k.min, k.max);
            assert!(
                depth <= 0.01,
                "{label}: wall decor {da:?} clips keepout #{ki} by {depth:.4} m"
            );
        }
        for (pi, w) in plan.partitions.iter().enumerate() {
            let (wmin, wmax) = w.aabb();
            let depth = aabb_overlap_depth(dmin, dmax, wmin, wmax);
            assert!(
                depth <= 0.005,
                "{label}: wall decor {da:?} clips partition #{pi} by {depth:.4} m"
            );
        }
    }

    // 3. Ceiling beams/ribs and ceiling lights clear floor_cutouts; lights clear partitions.
    for (ti, trim) in plan.arch_trim.iter().enumerate() {
        let (tmin, tmax) = trim.aabb();
        if tmin[1] >= spec.clear_height_m - 0.35 && tmin[1] < ceiling_underside_y - 0.005 {
            for (ci, cut) in spec.floor_cutouts.iter().enumerate() {
                let depth = aabb_overlap_depth(tmin, tmax, cut.min, cut.max);
                assert!(
                    depth <= 0.005,
                    "{label}: ceiling beam/trim #{ti} clips floor_cutout #{ci} by {depth:.4} m"
                );
            }
        }
    }
    for pl in plan.placements.iter().filter(|p| is_ceiling_light_asset(p.asset)) {
        let (lmin, lmax) = pl.world_aabb();
        for (ci, cut) in spec.floor_cutouts.iter().enumerate() {
            if cut.max[1] > ceiling_underside_y - 0.15 {
                let depth = aabb_overlap_depth(lmin, lmax, cut.min, cut.max);
                assert!(
                    depth <= 0.005,
                    "{label}: ceiling light {:?} clips floor_cutout #{ci} by {depth:.4} m",
                    pl.asset
                );
            }
        }
        for (pi, w) in plan.partitions.iter().enumerate() {
            let (wmin, wmax) = w.aabb();
            let depth = aabb_overlap_depth(lmin, lmax, wmin, wmax);
            assert!(
                depth <= 0.005,
                "{label}: ceiling light {:?} clips partition #{pi} by {depth:.4} m",
                pl.asset
            );
        }
    }

    // 4. Strict monotonic floor Y layering: FloorPatch above 0.0; thresholds >= FloorPatch top;
    //    WelcomeMat & AreaRug bottom strictly above FloorPatch top (0.012 m).
    for (fi, patch) in plan.floor_patches.iter().enumerate() {
        let (pmin, pmax) = patch.aabb();
        if pmin[1] < 0.010 {
            assert!(
                pmin[1] >= FLOOR_INLAY_BOTTOM_M - 0.0005 && pmax[1] <= FLOOR_INLAY_TOP_M + 0.0005,
                "{label}: FloorPatch #{fi} y=[{:.4}, {:.4}] violates [{FLOOR_INLAY_BOTTOM_M:.4}, {FLOOR_INLAY_TOP_M:.4}]",
                pmin[1], pmax[1]
            );
        } else {
            assert!(
                pmin[1] >= FLOOR_INLAY_TOP_M - 0.0005,
                "{label}: threshold strip #{fi} bottom {:.4} overlaps FloorPatch top {FLOOR_INLAY_TOP_M:.4}",
                pmin[1]
            );
        }
    }
    for pl in &plan.placements {
        if is_welcome_mat_asset(pl.asset) || pl.asset == CatalogAssetId::AreaRug {
            let (mmin, _mmax) = pl.world_aabb();
            assert!(
                mmin[1] >= FLOOR_MAT_BOTTOM_Y_M - 0.0005,
                "{label}: {:?} bottom y={:.4} must sit at or above FLOOR_MAT_BOTTOM_Y_M ({FLOOR_MAT_BOTTOM_Y_M:.4})",
                pl.asset, mmin[1]
            );
            assert!(
                mmin[1] > FLOOR_INLAY_TOP_M,
                "{label}: {:?} bottom y={:.4} must sit strictly above FloorPatch top {FLOOR_INLAY_TOP_M:.4}",
                pl.asset, mmin[1]
            );
        }
    }

    // 5. Zero perpendicular partition T-junction coplanar overlap (> 0.005 m).
    for i in 0..plan.partitions.len() {
        let a = &plan.partitions[i];
        let (amin, amax) = a.aabb();
        let a_along_x = a.size[0] > a.size[2];
        for j in (i + 1)..plan.partitions.len() {
            let b = &plan.partitions[j];
            let b_along_x = b.size[0] > b.size[2];
            if a_along_x == b_along_x {
                continue;
            }
            let (bmin, bmax) = b.aabb();
            let depth = aabb_overlap_depth(amin, amax, bmin, bmax);
            assert!(
                depth <= 0.005,
                "{label}: perpendicular partitions #{i} and #{j} overlap by {depth:.4} m ({amin:?}..{amax:?} vs {bmin:?}..{bmax:?})"
            );
        }
    }
}

#[test]
fn exhaustive_clipping_and_layering_audit_across_all_buildings_and_landmarks() {
    // 1. All 41 canonical archetypes.
    for &arch in ALL_ARCHETYPES {
        let spec = canonical_spec(arch, 2026);
        assert_plan_clipping_invariants(&format!("arch:{arch:?}"), &spec);
    }

    // 2. All 6 multi-floor business specs (every floor).
    for &style in BusinessBuildingStyle::ALL {
        let bspec = business_building_spec(style);
        let floors = bspec.floor_count();
        for f in 0..floors {
            let tier = bspec.tier_for_floor(f).expect("valid tier");
            let arch = business_floor_archetype(style, f, floors);
            let spec = InteriorSpec::new(
                arch,
                tier.width_m,
                tier.clear_height_m,
                tier.depth_m,
                tier.wall_thick_m,
                bspec.door_w_m,
                bspec.door_h_m,
                f == 0,
                0xC11F_0000 + (f as u64 * 97),
            )
            .with_exclusions(vec![stairwell_exclusion_box_in_tier_space(&bspec, f)])
            .with_floor_cutouts(vec![stairwell_cutout_exclusion_in_tier_space(&bspec, f)]);
            assert_plan_clipping_invariants(&format!("business:{}:f{f}", bspec.slug), &spec);
        }
    }

    // 3. All 9 skyline towers (ground, representative intermediate per tier, and crown).
    for (i, &(_x, _z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
        let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
        let bspec = skyline_tower_spec(i + 1, style, w, h);
        let floors = bspec.floor_count();
        let mut sample_floors = vec![0usize, floors.saturating_sub(1)];
        for tier in &bspec.tiers {
            sample_floors.push(tier.start_floor);
            if tier.floor_count > 1 {
                sample_floors.push(tier.start_floor + 1);
            }
        }
        sample_floors.sort_unstable();
        sample_floors.dedup();
        for f in sample_floors {
            let tier = bspec.tier_for_floor(f).expect("valid tier");
            let arch = business_floor_archetype(style, f, floors);
            let spec = InteriorSpec::new(
                arch,
                tier.width_m,
                tier.clear_height_m,
                tier.depth_m,
                tier.wall_thick_m,
                bspec.door_w_m,
                bspec.door_h_m,
                f == 0,
                0x5F10_0000 + ((i * 100 + f) as u64),
            )
            .with_exclusions(vec![stairwell_exclusion_box_in_tier_space(&bspec, f)])
            .with_floor_cutouts(vec![stairwell_cutout_exclusion_in_tier_space(&bspec, f)]);
            assert_plan_clipping_invariants(&format!("skyline:{}:f{f}", bspec.slug), &spec);
        }
    }

    // 4. All 12 hero landmark exclusion cases.
    let landmarks: Vec<(&str, InteriorSpec)> = vec![
        ("FireLookout", InteriorSpec::new(BuildingArchetype::LookoutCab, 7.6, 3.36, 7.6, 0.35, 2.2, 2.5, true, 0x4C4D_0001).with_exclusions(vec![ExclusionBox::from_center_size([-1.5, 0.9, -1.5], [2.6, 2.2, 2.6]), ExclusionBox::from_center_size([2.0, 0.9, 0.0], [1.6, 1.8, 1.6])])),
        ("WildernessLodge", InteriorSpec::new(BuildingArchetype::WildernessLodge, 16.0, 6.16, 14.0, 0.45, 4.2, 3.6, true, 0x4C4D_0003).with_exclusions(vec![ExclusionBox::from_center_size([0.0, 3.0, -5.8], [4.8, 6.2, 2.4]), ExclusionBox::from_center_size([0.0, 1.1, -3.5], [2.4, 2.2, 2.0]), ExclusionBox::from_center_size([4.5, 0.9, -4.0], [2.6, 2.2, 2.6])])),
        ("RedBarn", InteriorSpec::new(BuildingArchetype::RedBarn, 16.0, 4.20, 20.0, 0.40, 5.4, 5.0, true, 0x4C4D_0005).with_exclusions(vec![ExclusionBox::from_center_size([5.2, 2.2, 2.4], [3.4, 4.5, 7.6])])),
        ("AppleOrchardMarket", InteriorSpec::new(BuildingArchetype::FarmMarket, 12.0, 3.96, 9.0, 0.35, 4.6, 3.2, true, 0x4C4D_0006).with_exclusions(vec![ExclusionBox::from_center_size([-5.0, 1.5, -3.0], [3.6, 3.2, 3.6]), ExclusionBox::from_center_size([0.0, 0.9, -0.2], [2.6, 2.2, 2.6])])),
        ("WaterTowerPumpHouse", InteriorSpec::new(BuildingArchetype::PumpHouse, 7.6, 3.36, 6.8, 0.35, 2.2, 2.5, true, 0x4C4D_000D).with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.6, 2.2, 2.6])])),
        ("PlanetariumHall", InteriorSpec::new(BuildingArchetype::PlanetariumHall, 20.0, 5.36, 18.0, 0.40, 4.8, 3.6, true, 0x4C4D_0010).with_exclusions(vec![ExclusionBox::from_center_size([0.0, 1.5, 2.0], [6.4, 3.0, 6.4]), ExclusionBox::from_center_size([0.0, 1.5, -5.0], [3.0, 3.0, 3.0]), ExclusionBox::from_center_size([-5.8, 0.9, -5.8], [2.6, 2.2, 2.6])])),
        ("AquariumHall", InteriorSpec::new(BuildingArchetype::AquariumHall, 22.0, 6.16, 18.0, 0.40, 5.0, 3.6, true, 0x4C4D_0016).with_exclusions(vec![ExclusionBox::from_center_size([0.0, 2.6, -2.0], [11.2, 5.6, 6.2]), ExclusionBox::from_center_size([7.2, 0.9, -5.8], [2.6, 2.2, 2.6])])),
        ("SuburbanHouseYellow", InteriorSpec::new(BuildingArchetype::SuburbanHouse, 10.0, 3.96, 8.5, 0.35, 2.6, 2.8, true, 0x5052_0101).with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.4, 2.2, 2.4])])),
        ("LogCabinWest", InteriorSpec::new(BuildingArchetype::LogCabin, 7.4, 3.16, 6.4, 0.35, 2.2, 2.4, true, 0x5052_0001).with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.4, 2.2, 2.4])])),
        ("StripShopBlue", InteriorSpec::new(BuildingArchetype::StripShopGrocery, 13.5, 4.96, 11.5, 0.35, 4.2, 3.2, true, 0x5052_0201).with_exclusions(vec![ExclusionBox::from_center_size([-3.0, 1.2, 0.5], [1.4, 2.4, 1.4]), ExclusionBox::from_center_size([2.0, 1.2, 0.5], [1.4, 2.4, 1.4]), ExclusionBox::from_center_size([0.0, 0.9, 2.0], [1.6, 1.8, 1.8])])),
        ("MidwayBooth", InteriorSpec::new(BuildingArchetype::MidwayBooth, 9.5, 3.96, 8.0, 0.35, 3.0, 2.8, true, 0x4C4D_001A).with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.6, 2.2, 2.6])])),
        ("HarborOffice", InteriorSpec::new(BuildingArchetype::HarborOffice, 11.0, 3.96, 8.0, 0.35, 3.2, 2.8, true, 0x4C4D_0015).with_exclusions(vec![ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.6, 2.2, 2.6])])),
    ];
    for (label, spec) in &landmarks {
        assert_plan_clipping_invariants(&format!("landmark:{label}"), spec);
    }
}
