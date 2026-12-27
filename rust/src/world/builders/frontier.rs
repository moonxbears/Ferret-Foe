//! Frontier (PLSS) hero landmark builders: Fire Lookout, Campground, Lodge, Cave Mine, Scenic Falls, and Timber Mill.

use crate::world::builders::{
    GagKind, GagTrigger, HoardDenInfo, LandmarkGameplaySpawns, NpcActivity, NpcRole, NpcSpawn,
    PropKind, PropSpawn, SpinnerSpec, VIS_RANGE_BUILDING_M, VIS_RANGE_DETAIL_M, add_box_part,
    add_cached_mesh, add_cyl_part, add_enterable_room, add_enterable_room_with_vis, add_fence_line,
    add_geyser_pad, add_ramp_part, add_trampoline_pad, add_tree_part,
    attach_landmark_room_interior, build_hoard_den_node, local_dir_to_world, local_to_world,
    mat_ref, place_with_companions,
};
use crate::world::catalog::companions::{CAMPFIRE_RECIPE, LOG_CABIN_COMPANIONS};
use crate::world::catalog::{CatalogAssetId, CatalogLibrary, CatalogPlacement};
use crate::world::interiors::builder::collect_interior_prop_spawns;
use crate::world::interiors::{BuildingArchetype, ExclusionBox, InteriorSpec, generate_interior};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;
use std::f32::consts::FRAC_PI_2;

const ROOM_FLOOR_TOP_Y_M: f32 = 0.24;
const MINE_CRYSTAL_BASE_RADIUS_M: f32 = 0.40;
const MINE_CRYSTAL_BASE_HEIGHT_M: f32 = 2.0;
const MINE_LANTERN_BEAM_UNDERSIDE_Y_M: f32 = 4.075;
const TIMBER_LOG_RADIUS_M: f32 = 0.55;
const FIRE_LOOKOUT_CAB_Y_M: f32 = 11.0;
const FIRE_LOOKOUT_DECK_TOP_Y_M: f32 = 11.125;
const FIRE_LOOKOUT_POST_SIZE_M: f32 = 0.45;
const FIRE_LOOKOUT_POST_HEIGHT_M: f32 = 2.3;

/// Local offset of the Fire Lookout brass foghorn mount base on `ObservationDeck`.
pub const FIRE_LOOKOUT_FOGHORN_MOUNT_LOCAL_M: [f32; 3] = [3.6, FIRE_LOOKOUT_DECK_TOP_Y_M, 4.35];
/// Local offset of the Fire Lookout brass foghorn jam socket target on `ObservationDeck`.
pub const FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M: [f32; 3] = [3.6, FIRE_LOOKOUT_DECK_TOP_Y_M + 1.05, 5.03];
/// Local offset of the Fire Lookout tidy checklist stash alcove inside `LookoutCab`.
pub const FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M: [f32; 3] = [2.4, FIRE_LOOKOUT_CAB_Y_M + ROOM_FLOOR_TOP_Y_M, -2.65];
/// Local offset of the *Rusty Soup Ladle* resting inside the `LookoutCab` stash alcove.
pub const FIRE_LOOKOUT_LADLE_LOCAL_M: [f32; 3] = [2.4, FIRE_LOOKOUT_CAB_Y_M + ROOM_FLOOR_TOP_Y_M + 0.62, -2.65];
/// Local staging position for the Lookout Ranger ground staging position behind the treeline dog gate.
pub const FIRE_LOOKOUT_RANGER_LOCAL_M: [f32; 3] = [0.0, 0.0, 9.2];
/// Local offset of the Stray Dog treeline lurk position beyond the closed dog gate.
pub const FIRE_LOOKOUT_DOG_START_LOCAL_M: [f32; 3] = [-2.8, 0.0, 18.2];
/// Local center of the Fire Lookout treeline dog gate gap flanked by `DogGatePost_{L,R}`.
pub const FIRE_LOOKOUT_DOG_GATE_LOCAL_M: [f32; 3] = [0.0, 0.0, 12.8];
/// Clear ground-level opening width between `DogGatePost_L` and `DogGatePost_R` (meters).
pub const FIRE_LOOKOUT_DOG_GATE_GAP_W_M: f32 = 4.6;

/// Pure-Rust layout specification for `ScenicFallsViewpoint` overlook deck and mist launch pad.
/// Real twin waterfalls (`waterfall_west`, `waterfall_east`) frame the overlook; zero duplicate
/// cliff/waterfall primitives or floating unrimmed plunge-pool discs are emitted here.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScenicFallsOverlookSpec {
    deck_center_m: [f32; 3],
    deck_size_m: [f32; 3],
    foundation_center_m: [f32; 3],
    foundation_size_m: [f32; 3],
    geyser_pos_m: [f32; 3],
    geyser_radius_m: f32,
    has_standalone_water_sheet: bool,
}

const SCENIC_FALLS_OVERLOOK: ScenicFallsOverlookSpec = ScenicFallsOverlookSpec {
    deck_center_m: [0.0, 0.4, 0.0],
    deck_size_m: [16.0, 0.8, 12.0],
    foundation_center_m: [0.0, -0.45, 0.0],
    foundation_size_m: [16.4, 0.9, 12.4],
    geyser_pos_m: [-10.0, 0.0, -8.5],
    geyser_radius_m: 1.4,
    has_standalone_water_sheet: false,
};

fn attach_fire_lookout_story_mounts(root: &mut Gd<Node3D>, mats: &MaterialPalette) {
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let brass = mat_ref(mats, MaterialKey::BrassTrim);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
    let wood_log = mat_ref(mats, MaterialKey::WoodLog);

    // Brass foghorn + jam socket on the front-east corner of ObservationDeck.
    let mut horn_mount = Node3D::new_alloc();
    horn_mount.set_name("FoghornMount");
    horn_mount.set_position(Vector3::new(
        FIRE_LOOKOUT_FOGHORN_MOUNT_LOCAL_M[0],
        FIRE_LOOKOUT_FOGHORN_MOUNT_LOCAL_M[1],
        FIRE_LOOKOUT_FOGHORN_MOUNT_LOCAL_M[2],
    ));
    add_cyl_part(
        &mut horn_mount,
        "FoghornPedestal",
        Vector3::new(0.0, 0.475, 0.0),
        0.10,
        0.14,
        0.95,
        8,
        Vector3::ZERO,
        &steel_dark,
        true,
        false,
        VIS_RANGE_DETAIL_M,
    );
    add_box_part(
        &mut horn_mount,
        "FoghornElbow",
        Vector3::new(0.0, 1.02, 0.04),
        Vector3::new(0.24, 0.24, 0.28),
        Vector3::ZERO,
        &brass,
        true,
        false,
        VIS_RANGE_DETAIL_M,
    );
    add_cyl_part(
        &mut horn_mount,
        "FoghornBell",
        Vector3::new(0.0, 1.05, 0.42),
        0.30,
        0.11,
        0.62,
        10,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        &brass,
        true,
        false,
        VIS_RANGE_DETAIL_M,
    );
    add_cyl_part(
        &mut horn_mount,
        "FoghornRim",
        Vector3::new(0.0, 1.05, 0.72),
        0.32,
        0.30,
        0.06,
        10,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        &gold,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    let mut horn_socket = Node3D::new_alloc();
    horn_socket.set_name("FoghornSocket");
    horn_socket.set_position(Vector3::new(
        FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[0] - FIRE_LOOKOUT_FOGHORN_MOUNT_LOCAL_M[0],
        FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[1] - FIRE_LOOKOUT_FOGHORN_MOUNT_LOCAL_M[1],
        FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[2] - FIRE_LOOKOUT_FOGHORN_MOUNT_LOCAL_M[2],
    ));
    horn_mount.add_child(&horn_socket);
    root.add_child(&horn_mount);

    // Tidy checklist stash alcove inside LookoutCab (non-colliding frame clear of interior exclusions).
    let mut stash = Node3D::new_alloc();
    stash.set_name("ChecklistStashMount");
    stash.set_position(Vector3::new(
        FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[0],
        FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[1],
        FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[2],
    ));
    add_box_part(
        &mut stash,
        "StashBackPanel",
        Vector3::new(0.0, 0.55, -0.30),
        Vector3::new(1.06, 1.10, 0.08),
        Vector3::ZERO,
        &wood_dark,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    add_box_part(
        &mut stash,
        "StashShelf",
        Vector3::new(0.0, 0.58, 0.0),
        Vector3::new(1.02, 0.08, 0.64),
        Vector3::ZERO,
        &wood_dark,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    add_box_part(
        &mut stash,
        "StashTrim",
        Vector3::new(0.0, 1.08, 0.02),
        Vector3::new(1.08, 0.06, 0.66),
        Vector3::ZERO,
        &brass,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    let mut stash_socket = Node3D::new_alloc();
    stash_socket.set_name("StashSocket");
    stash_socket.set_position(Vector3::new(0.0, 0.62, 0.0));
    stash.add_child(&stash_socket);
    root.add_child(&stash);

    // Treeline stray-dog gate posts flanking the ground-level gap.
    let half_gap = FIRE_LOOKOUT_DOG_GATE_GAP_W_M * 0.5;
    let gate_z = FIRE_LOOKOUT_DOG_GATE_LOCAL_M[2];
    for (name, px) in [("DogGatePost_L", -half_gap), ("DogGatePost_R", half_gap)] {
        add_box_part(
            root,
            name,
            Vector3::new(px, FIRE_LOOKOUT_POST_HEIGHT_M * 0.5, gate_z),
            Vector3::new(
                FIRE_LOOKOUT_POST_SIZE_M,
                FIRE_LOOKOUT_POST_HEIGHT_M,
                FIRE_LOOKOUT_POST_SIZE_M,
            ),
            Vector3::ZERO,
            &wood_log,
            true,
            true,
            VIS_RANGE_BUILDING_M,
        );
        add_box_part(
            root,
            &format!("{name}Cap"),
            Vector3::new(px, FIRE_LOOKOUT_POST_HEIGHT_M + 0.06, gate_z),
            Vector3::new(
                FIRE_LOOKOUT_POST_SIZE_M + 0.10,
                0.12,
                FIRE_LOOKOUT_POST_SIZE_M + 0.10,
            ),
            Vector3::ZERO,
            &steel_dark,
            false,
            false,
            VIS_RANGE_DETAIL_M,
        );
    }
}
const CAMPGROUND_CABINS: [(&str, f32, f32, f32); 3] = [
    ("CabinWest", -12.0, -8.0, 0.6),
    ("CabinEast", 12.0, -8.0, -0.6),
    ("CabinNorth", 0.0, -15.0, 0.0),
];

fn fire_lookout_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::LookoutCab,
        7.6,
        3.6 - ROOM_FLOOR_TOP_Y_M,
        7.6,
        0.35,
        2.2,
        2.5,
        true,
        0x4C4D_0001,
    )
    .with_exclusions(vec![
        ExclusionBox::from_center_size([-1.5, 0.9, -1.5], [2.6, 2.2, 2.6]),
        ExclusionBox::from_center_size([2.0, 0.9, 0.0], [1.6, 1.8, 1.6]),
    ])
}

fn log_cabin_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::LogCabin,
        7.4,
        3.4 - ROOM_FLOOR_TOP_Y_M,
        6.4,
        0.35,
        2.2,
        2.4,
        true,
        0x5052_0001,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, 0.0],
        [2.4, 2.2, 2.4],
    )])
}

fn wilderness_lodge_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::WildernessLodge,
        16.0,
        6.4 - ROOM_FLOOR_TOP_Y_M,
        14.0,
        0.45,
        4.2,
        3.6,
        true,
        0x4C4D_0003,
    )
    .with_exclusions(vec![
        ExclusionBox::from_center_size([0.0, 3.0, -5.8], [4.8, 6.2, 2.4]),
        ExclusionBox::from_center_size([0.0, 1.1, -3.5], [2.4, 2.2, 2.0]),
        ExclusionBox::from_center_size([4.5, 0.9, -4.0], [2.6, 2.2, 2.6]),
    ])
}

fn timber_mill_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::SawmillHall,
        16.0,
        5.6 - ROOM_FLOOR_TOP_Y_M,
        12.0,
        0.40,
        4.6,
        3.4,
        true,
        0x4C4D_001B,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [-4.5, 0.9, -1.5],
        [2.6, 2.2, 2.6],
    )])
}

pub fn build_frontier_static(
    id: LandmarkId,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    catalog: &CatalogLibrary,
) -> Result<Gd<Node3D>, String> {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("LM_{id:?}"));

    let spec = id.spec();
    let hoard_local = Vector3::new(spec.hoard_offset[0], spec.hoard_offset[1], spec.hoard_offset[2]);

    match id {
        LandmarkId::FireLookout => {
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            for (name, sx, sz) in [
                ("SupportLeg_NW", -3.0, -3.0),
                ("SupportLeg_NE", 3.0, -3.0),
                ("SupportLeg_SW", -3.0, 3.0),
                ("SupportLeg_SE", 3.0, 3.0),
            ] {
                add_box_part(
                    &mut root,
                    name,
                    Vector3::new(sx, 5.5, sz),
                    Vector3::new(0.65, 11.0, 0.65),
                    Vector3::ZERO,
                    &wood_dark,
                    true,
                    true,
                    0.0,
                );
            }
            add_ramp_part(
                &mut root,
                "StairFlight1",
                Vector3::new(-4.5, 0.2, 6.0),
                Vector3::new(4.5, 5.5, 6.0),
                2.4,
                &wood_plank,
                VIS_RANGE_BUILDING_M,
            );
            add_ramp_part(
                &mut root,
                "StairFlight2",
                Vector3::new(4.5, 5.5, 4.2),
                Vector3::new(-4.5, 11.0, 4.2),
                2.4,
                &wood_plank,
                VIS_RANGE_BUILDING_M,
            );
            let mut cab = add_enterable_room_with_vis(
                &mut root,
                "LookoutCab",
                Vector3::new(0.0, 11.0, 0.0),
                0.0,
                7.6,
                3.6,
                7.6,
                0.35,
                2.2,
                2.5,
                MaterialKey::WoodPlank,
                MaterialKey::WoodDark,
                MaterialKey::RoofRed,
                MaterialKey::VentMetal,
                mats,
                0.0,
            );
            let cab_spec = fire_lookout_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut cab,
                Vector3::new(0.0, 11.0, 0.0),
                0.0,
                "Interior",
                "LookoutCabObjects",
                &cab_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            add_box_part(
                &mut root,
                "ObservationDeck",
                Vector3::new(0.0, 11.0, 0.0),
                Vector3::new(9.6, 0.25, 9.6),
                Vector3::ZERO,
                &wood_dark,
                false,
                false,
                0.0,
            );
            add_ramp_part(
                &mut root,
                "AccessRamp",
                Vector3::new(8.5, 0.0, -6.0),
                Vector3::new(8.5, 4.4, 8.0),
                3.6,
                &wood_plank,
                VIS_RANGE_BUILDING_M,
            );
            add_trampoline_pad(
                &mut root,
                "LaunchTrampoline",
                Vector3::new(8.5, 0.1, -9.0),
                2.4,
                catalog,
            )?;
            attach_fire_lookout_story_mounts(&mut root, mats);
            for (i, (px, pz)) in [(-14.0, -10.0), (14.0, -8.0), (-12.0, 12.0), (15.0, 10.0)]
                .into_iter()
                .enumerate()
            {
                add_tree_part(
                    &mut root,
                    &format!("PineTree_{:02}", i + 1),
                    Vector3::new(px, 0.0, pz),
                    1.35,
                    true,
                    false,
                    catalog,
                )?;
            }
        }
        LandmarkId::PineRidgeCampground => {
            for (name, cx, cz, cyaw) in CAMPGROUND_CABINS {
                place_with_companions(
                    &mut root,
                    catalog,
                    CatalogAssetId::LogCabin,
                    name,
                    Vector3::new(cx, 0.0, cz),
                    cyaw,
                    1.0,
                    LOG_CABIN_COMPANIONS,
                )?;
            }
            place_with_companions(
                &mut root,
                catalog,
                CatalogAssetId::CampfireStoneRing,
                "CampfireRing",
                Vector3::ZERO,
                0.0,
                1.0,
                CAMPFIRE_RECIPE,
            )?;
            let tent_blue = catalog.instantiate_at(
                CatalogAssetId::CampTentBlue,
                "TentBlue",
                Vector3::new(-8.0, 0.0, 7.0),
                Vector3::ZERO,
                Vector3::ONE,
            )?;
            root.add_child(&tent_blue);
            let tent_yellow = catalog.instantiate_at(
                CatalogAssetId::CampTentYellow,
                "TentYellow",
                Vector3::new(8.0, 0.0, 7.0),
                Vector3::ZERO,
                Vector3::ONE,
            )?;
            root.add_child(&tent_yellow);
            for (i, (px, pz)) in [
                (-20.0, -4.0),
                (20.0, -4.0),
                (-18.0, 14.0),
                (18.0, 14.0),
                (-6.0, -24.0),
                (6.0, -24.0),
            ]
            .into_iter()
            .enumerate()
            {
                add_tree_part(
                    &mut root,
                    &format!("PineTree_{:02}", i + 1),
                    Vector3::new(px, 0.0, pz),
                    1.25,
                    true,
                    false,
                    catalog,
                )?;
            }
        }
        LandmarkId::WildernessLodge => {
            let mut hall = add_enterable_room(
                &mut root,
                "LodgeHall",
                Vector3::ZERO,
                0.0,
                16.0,
                6.4,
                14.0,
                0.45,
                4.2,
                3.6,
                MaterialKey::WoodLog,
                MaterialKey::WoodPlank,
                MaterialKey::RoofSlate,
                MaterialKey::VentMetal,
                mats,
            );
            let lodge_spec = wilderness_lodge_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut hall,
                Vector3::ZERO,
                0.0,
                "Interior",
                "LodgeHallObjects",
                &lodge_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let roof_slate = mat_ref(mats, MaterialKey::RoofSlate);
            let stone = mat_ref(mats, MaterialKey::Stone);
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            add_box_part(
                &mut root,
                "RoofSlopeWest",
                Vector3::new(-5.0, 8.8, 0.0),
                Vector3::new(11.5, 0.5, 16.0),
                Vector3::new(0.0, 0.0, 0.48),
                &roof_slate,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "RoofSlopeEast",
                Vector3::new(5.0, 8.8, 0.0),
                Vector3::new(11.5, 0.5, 16.0),
                Vector3::new(0.0, 0.0, -0.48),
                &roof_slate,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "StoneChimney",
                Vector3::new(0.0, 3.2, -5.8),
                Vector3::new(4.2, 6.4, 1.8),
                Vector3::ZERO,
                &stone,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "FrontPorch",
                Vector3::new(0.0, 0.2, 9.0),
                Vector3::new(15.0, 0.4, 4.5),
                Vector3::ZERO,
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            for (i, (px, pz)) in [(-14.0, 6.0), (14.0, 6.0), (-15.0, -9.0), (15.0, -9.0)]
                .into_iter()
                .enumerate()
            {
                add_tree_part(
                    &mut root,
                    &format!("PineTree_{:02}", i + 1),
                    Vector3::new(px, 0.0, pz),
                    1.3,
                    true,
                    false,
                    catalog,
                )?;
            }
        }
        LandmarkId::HistoricCaveMine => {
            add_enterable_room(
                &mut root,
                "MineTunnel",
                Vector3::new(0.0, 0.0, -6.0),
                0.0,
                12.0,
                5.4,
                22.0,
                1.4,
                7.2,
                4.2,
                MaterialKey::StoneDark,
                MaterialKey::Stone,
                MaterialKey::StoneDark,
                MaterialKey::VentMetal,
                mats,
            );
            for (i, (cx, cy, cz, h)) in [
                (-4.2_f32, 1.2_f32, -10.0_f32, 2.8_f32),
                (4.1, 1.4, -8.0, 3.2),
                (-3.8, 1.0, -3.0, 2.2),
                (4.0, 1.1, -13.0, 2.6),
            ]
            .into_iter()
            .enumerate()
            {
                let r_scale = 0.55 / MINE_CRYSTAL_BASE_RADIUS_M;
                let placement = CatalogPlacement::new(
                    CatalogAssetId::CaveCrystalCyan,
                    [cx, cy - h * 0.5, cz],
                    0.0,
                )
                .with_tilt(0.18, cx.signum() * 0.28)
                .with_scale([r_scale, h / MINE_CRYSTAL_BASE_HEIGHT_M, r_scale]);
                let crystal = catalog.instantiate(&placement, &format!("Crystal_{:02}", i + 1))?;
                root.add_child(&crystal);
            }
            let steel = mat_ref(mats, MaterialKey::Steel);
            for (name, sx) in [("RailLeft", -0.75_f32), ("RailRight", 0.75_f32)] {
                add_box_part(
                    &mut root,
                    name,
                    Vector3::new(sx, 0.34, 4.0),
                    Vector3::new(0.14, 0.14, 34.0),
                    Vector3::ZERO,
                    &steel,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
            }
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            for (i, az) in [-13.5_f32, -8.5, -3.5, 1.5].into_iter().enumerate() {
                add_box_part(
                    &mut root,
                    &format!("MineArchLeft_{:02}", i + 1),
                    Vector3::new(-4.3, 2.2, az),
                    Vector3::new(0.55, 4.4, 0.55),
                    Vector3::ZERO,
                    &wood_dark,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
                add_box_part(
                    &mut root,
                    &format!("MineArchRight_{:02}", i + 1),
                    Vector3::new(4.3, 2.2, az),
                    Vector3::new(0.55, 4.4, 0.55),
                    Vector3::ZERO,
                    &wood_dark,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
                add_box_part(
                    &mut root,
                    &format!("MineArchBeam_{:02}", i + 1),
                    Vector3::new(0.0, 4.35, az),
                    Vector3::new(9.2, 0.55, 0.55),
                    Vector3::ZERO,
                    &wood_dark,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
                let lx = if i % 2 == 0 { -3.85_f32 } else { 3.85_f32 };
                let lantern_placement = CatalogPlacement::new(
                    CatalogAssetId::HangingLanternWarm,
                    [lx, MINE_LANTERN_BEAM_UNDERSIDE_Y_M, az],
                    0.0,
                );
                let lantern =
                    catalog.instantiate(&lantern_placement, &format!("MineLantern_{:02}", i + 1))?;
                root.add_child(&lantern);
            }
            add_box_part(
                &mut root,
                "PortalPostLeft",
                Vector3::new(-3.8, 2.4, 5.2),
                Vector3::new(0.9, 4.8, 0.9),
                Vector3::ZERO,
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "PortalPostRight",
                Vector3::new(3.8, 2.4, 5.2),
                Vector3::new(0.9, 4.8, 0.9),
                Vector3::ZERO,
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "PortalHeader",
                Vector3::new(0.0, 4.8, 5.2),
                Vector3::new(8.8, 0.9, 1.0),
                Vector3::ZERO,
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
        }
        LandmarkId::ScenicFallsViewpoint => {
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            let stone_dark = mat_ref(mats, MaterialKey::StoneDark);
            let spec = SCENIC_FALLS_OVERLOOK;
            add_box_part(
                &mut root,
                "DeckFoundation",
                Vector3::new(
                    spec.foundation_center_m[0],
                    spec.foundation_center_m[1],
                    spec.foundation_center_m[2],
                ),
                Vector3::new(
                    spec.foundation_size_m[0],
                    spec.foundation_size_m[1],
                    spec.foundation_size_m[2],
                ),
                Vector3::ZERO,
                &stone_dark,
                false,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "ViewingDeck",
                Vector3::new(
                    spec.deck_center_m[0],
                    spec.deck_center_m[1],
                    spec.deck_center_m[2],
                ),
                Vector3::new(
                    spec.deck_size_m[0],
                    spec.deck_size_m[1],
                    spec.deck_size_m[2],
                ),
                Vector3::ZERO,
                &wood_plank,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_fence_line(
                &mut root,
                "FrontRailing",
                Vector3::new(-8.0, 0.6, 6.0),
                Vector3::new(8.0, 0.6, 6.0),
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "BackRailing",
                Vector3::new(-8.0, 0.6, -6.0),
                Vector3::new(8.0, 0.6, -6.0),
                catalog,
            )?;
            for (idx, (px, pz)) in [
                (-7.75_f32, 5.75_f32),
                (7.75, 5.75),
                (-7.75, -5.75),
                (7.75, -5.75),
            ]
            .into_iter()
            .enumerate()
            {
                add_box_part(
                    &mut root,
                    &format!("OverlookPost_{:02}", idx + 1),
                    Vector3::new(px, 1.35, pz),
                    Vector3::new(0.42, 2.7, 0.42),
                    Vector3::ZERO,
                    &wood_dark,
                    true,
                    false,
                    VIS_RANGE_BUILDING_M,
                );
            }
            // Recessed stone-collared geyser pad marking the "WATERFALL LAUNCH!" trigger clear of HoardDen.
            add_geyser_pad(
                &mut root,
                "MistLaunchGeyser",
                Vector3::new(
                    spec.geyser_pos_m[0],
                    spec.geyser_pos_m[1],
                    spec.geyser_pos_m[2],
                ),
                spec.geyser_radius_m,
                catalog,
            )?;
        }
        LandmarkId::TimberMill => {
            let mut mill = add_enterable_room(
                &mut root,
                "SawmillHall",
                Vector3::new(-4.0, 0.0, -5.0),
                0.0,
                16.0,
                5.6,
                12.0,
                0.4,
                4.6,
                3.4,
                MaterialKey::WoodLog,
                MaterialKey::WoodPlank,
                MaterialKey::RoofSlate,
                MaterialKey::VentMetal,
                mats,
            );
            let mill_spec = timber_mill_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut mill,
                Vector3::new(-4.0, 0.0, -5.0),
                0.0,
                "Interior",
                "SawmillHallObjects",
                &mill_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            let wood_log = mat_ref(mats, MaterialKey::WoodLog);
            let steel = mat_ref(mats, MaterialKey::Steel);
            add_ramp_part(
                &mut root,
                "LogChuteRamp",
                Vector3::new(9.0, 0.25, 11.0),
                Vector3::new(9.0, 5.2, -5.0),
                3.4,
                &wood_plank,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "ChutePlatform",
                Vector3::new(9.0, 5.1, -8.0),
                Vector3::new(5.6, 0.45, 6.2),
                Vector3::ZERO,
                &wood_plank,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "ChutePostLeft",
                Vector3::new(6.8, 2.55, -8.0),
                Vector3::new(0.55, 5.1, 0.55),
                Vector3::ZERO,
                &wood_log,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "ChutePostRight",
                Vector3::new(11.2, 2.55, -8.0),
                Vector3::new(0.55, 5.1, 0.55),
                Vector3::ZERO,
                &wood_log,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );

            let mut saw_hub = Node3D::new_alloc();
            saw_hub.set_name("SawWheelHub");
            saw_hub.set_position(Vector3::new(4.3, 2.9, -4.5));
            add_cyl_part(
                &mut saw_hub,
                "SawHubCore",
                Vector3::ZERO,
                0.7,
                0.7,
                0.5,
                10,
                Vector3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2),
                &steel,
                false,
                false,
                VIS_RANGE_BUILDING_M,
            );
            for i in 0..8 {
                let ang = (i as f32 / 8.0) * std::f32::consts::TAU;
                add_cached_mesh(
                    &mut saw_hub,
                    &format!("SawTooth_{:02}", i + 1),
                    &mesh_cache.box_unit,
                    Vector3::new(0.0, ang.cos() * 2.1, ang.sin() * 2.1),
                    Vector3::new(0.18, 1.8, 0.55),
                    Vector3::new(ang, 0.0, 0.0),
                    &steel,
                    false,
                    VIS_RANGE_BUILDING_M,
                );
            }
            root.add_child(&saw_hub);

            for (i, (lx, ly, lz)) in [
                (-13.5_f32, 0.55_f32, 4.5_f32),
                (-13.5, 0.55, 6.2),
                (-13.5, 1.5, 5.35),
                (-13.5, 0.55, 11.5),
            ]
            .into_iter()
            .enumerate()
            {
                let log_placement = CatalogPlacement::new(
                    CatalogAssetId::TimberLog,
                    [lx, ly - TIMBER_LOG_RADIUS_M, lz],
                    FRAC_PI_2,
                );
                let log = catalog.instantiate(&log_placement, &format!("LogStack_{:02}", i + 1))?;
                root.add_child(&log);
            }
            add_trampoline_pad(
                &mut root,
                "LogFlumePad",
                Vector3::new(9.0, 0.12, 13.8),
                2.3,
                catalog,
            )?;
            for (i, (px, pz)) in [(-18.0, -9.0), (16.0, -9.0), (-16.0, 14.0), (17.0, 10.0)]
                .into_iter()
                .enumerate()
            {
                add_tree_part(
                    &mut root,
                    &format!("PineTree_{:02}", i + 1),
                    Vector3::new(px, 0.0, pz),
                    1.3,
                    true,
                    false,
                    catalog,
                )?;
            }
        }
        _ => {}
    }

    build_hoard_den_node(&mut root, hoard_local, catalog)?;
    Ok(root)
}

pub fn collect_frontier_spawns(
    id: LandmarkId,
    origin: Vector3,
    yaw: f32,
) -> LandmarkGameplaySpawns {
    let mut props = Vec::new();
    let mut npcs = Vec::new();
    let mut gags = Vec::new();
    let mut spinners = Vec::new();

    let spec = id.spec();
    let hoard_local = Vector3::new(spec.hoard_offset[0], spec.hoard_offset[1], spec.hoard_offset[2]);
    let wpos = |l: Vector3| local_to_world(origin, yaw, l);
    let wdir = |l: Vector3| local_dir_to_world(yaw, l);

    match id {
        LandmarkId::FireLookout => {
            gags.push(GagTrigger {
                kind: GagKind::FireAlarm,
                pos: wpos(Vector3::new(2.0, 12.0, 0.0)),
                dir: wdir(Vector3::new(0.0, 1.0, 0.5)),
                radius: 4.5,
                power: 34.0,
                label: "FIREWORK FLARE LAUNCH!",
                landmark: id,
            });
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(8.5, 0.6, -9.0)),
                dir: wdir(Vector3::new(0.0, 1.0, 0.6)),
                radius: 2.8,
                power: 28.0,
                label: "LOOKOUT CATAPULT!",
                landmark: id,
            });
            for (bx, bz) in [(-1.8, 1.2), (1.8, 1.2), (0.0, 7.5)] {
                props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(bx, 11.6, bz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(0.0, 11.5, -1.2)), yaw, scale: 1.2, landmark: id });
            props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(-6.0, 0.6, 8.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(6.8, 0.4, -7.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-5.5, 0.6, 1.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(2.8, 0.5, 11.2)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&fire_lookout_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(0.0, 11.0, 0.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 11.24, 0.8)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.5, 0.25, 6.0)), yaw + 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::Hangout, wpos(Vector3::new(5.5, 0.2, 8.5)), yaw - 0.6, id));
        }
        LandmarkId::PineRidgeCampground => {
            gags.push(GagTrigger {
                kind: GagKind::Geyser,
                pos: wpos(Vector3::new(0.0, 0.8, 0.0)),
                dir: Vector3::UP,
                radius: 3.4,
                power: 28.0,
                label: "CAMPFIRE STOVE BLAST!",
                landmark: id,
            });
            for (bx, bz) in [(-4.0, 2.0), (4.0, 2.0), (-3.0, -3.5), (3.5, -3.0), (0.0, 4.2)] {
                props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(bx, 0.8, bz)), yaw, scale: 0.95, landmark: id });
            }
            for (px, pz) in [(-9.5, 4.5), (9.5, 4.5)] {
                props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(px, 0.6, pz)), yaw: yaw + 0.4, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(-5.2, 0.5, 6.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(5.4, 0.5, 6.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(10.5, 0.6, 1.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-7.5, 0.5, 9.2)), yaw: yaw + 0.8, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::SoccerBall, pos: wpos(Vector3::new(1.5, 0.6, 9.8)), yaw, scale: 1.1, landmark: id });
            let cabin_plan = generate_interior(&log_cabin_interior_spec());
            for (_name, cx, cz, cyaw) in CAMPGROUND_CABINS {
                props.extend(collect_interior_prop_spawns(
                    &cabin_plan,
                    id,
                    origin,
                    yaw,
                    Vector3::new(cx, 0.0, cz),
                    ROOM_FLOOR_TOP_Y_M,
                    cyaw,
                ));
            }
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, -15.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-5.0, 0.08, 1.5)), yaw + 0.4, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(5.0, 0.08, 1.5)), yaw - 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.08, 5.2)), yaw + 0.9, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(2.2, 0.2, -2.5)), yaw, id));
            npcs.push(NpcSpawn::new(NpcRole::Chicken, wpos(Vector3::new(2.5, 0.2, 5.5)), yaw, id));
        }
        LandmarkId::WildernessLodge => {
            for (px, pz) in [(-4.0, 0.0), (0.0, 0.0), (4.0, 0.0), (-4.0, 3.0), (4.0, 3.0)] {
                props.push(PropSpawn { kind: PropKind::HayBale, pos: wpos(Vector3::new(px, 0.8, pz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::MarbleBust, pos: wpos(Vector3::new(0.0, 1.8, -3.5)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(2.5, 1.2, 8.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(-10.5, 0.6, 5.5)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(10.5, 0.6, 5.5)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-4.5, 0.7, 9.2)), yaw: yaw + 0.3, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(6.8, 0.6, 9.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(-2.0, 1.1, 8.6)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&wilderness_lodge_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::ZERO,
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(-5.2, 0.24, 2.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(5.2, 0.24, -2.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.40, 9.0)), yaw - 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(-4.5, 0.40, 9.0)), yaw, id));
        }
        LandmarkId::HistoricCaveMine => {
            for (bx, bz) in [(-2.6, 8.0), (2.6, 9.0), (0.0, 14.0), (2.8, -4.0)] {
                props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(bx, 0.8, bz)), yaw, scale: 1.0, landmark: id });
            }
            for (cx, cz) in [(-4.2, 6.8), (4.2, 6.8)] {
                props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(cx, 0.4, cz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(-6.2, 0.6, 10.5)), yaw: yaw + 0.5, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(6.0, 0.6, 10.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(-1.8, 0.55, 11.2)), yaw, scale: 1.0, landmark: id });
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(2.2, 0.24, -5.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(-2.2, 0.24, 2.0)), yaw + 0.4, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::Hangout, wpos(Vector3::new(2.2, 0.2, 15.0)), yaw, id));
        }
        LandmarkId::ScenicFallsViewpoint => {
            gags.push(GagTrigger {
                kind: GagKind::Geyser,
                pos: wpos(Vector3::new(-10.0, 0.8, -8.5)),
                dir: wdir(Vector3::new(0.0, 1.0, 0.4)),
                radius: 4.0,
                power: 30.0,
                label: "WATERFALL LAUNCH!",
                landmark: id,
            });
            for (bx, bz) in [(-4.0, 1.0), (-2.0, 1.0), (2.0, 1.0), (4.0, 1.0)] {
                props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(bx, 1.4, bz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(-5.5, 1.1, 3.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(5.8, 1.1, 3.2)), yaw: yaw - 0.4, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(6.8, 1.1, -2.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(-12.0, 0.6, 4.5)), yaw, scale: 1.0, landmark: id });
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::Hangout, wpos(Vector3::new(0.0, 0.8, 3.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(5.5, 0.80, -3.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(-5.5, 0.80, 3.5)), yaw + 0.3, id));
            npcs.push(NpcSpawn::new(NpcRole::Fisherman, wpos(Vector3::new(9.5, 0.2, -3.5)), yaw, id));
        }
        LandmarkId::TimberMill => {
            spinners.push(SpinnerSpec {
                node_name: "SawWheelHub",
                axis: Vector3::RIGHT,
                speed: 2.2,
            });
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(9.0, 0.7, 13.8)),
                dir: wdir(Vector3::new(0.0, 1.0, 0.55)),
                radius: 2.8,
                power: 30.0,
                label: "LOG CHUTE LAUNCH!",
                landmark: id,
            });
            for (lx, lz) in [(-10.5, 7.5), (-6.5, 9.5), (1.5, 8.5), (4.5, 11.0), (13.0, 2.0)] {
                props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(lx, 0.6, lz)), yaw: yaw + 0.3, scale: 1.05, landmark: id });
            }
            for (bx, bz) in [(-2.0, 3.0), (1.2, 3.5), (12.5, -4.5)] {
                props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(bx, 0.8, bz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(6.8, 0.4, 12.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(11.2, 0.4, 12.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-9.0, 0.6, 2.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(-4.0, 0.6, 2.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(0.5, 0.5, 14.2)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&timber_mill_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-4.0, 0.0, -5.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.0, 0.24, -2.2)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(9.0, 5.32, -8.0)), yaw - 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::Hangout, wpos(Vector3::new(-7.5, 0.2, 12.0)), yaw + 0.4, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.0, 0.08, 4.0)), yaw - 0.8, id));
            npcs.push(NpcSpawn::new(NpcRole::Chicken, wpos(Vector3::new(-1.5, 0.2, 15.5)), yaw, id));
        }
        _ => {}
    }

    LandmarkGameplaySpawns {
        props,
        npcs,
        gags,
        hoard_den: HoardDenInfo {
            landmark: id,
            pos: wpos(hoard_local),
        },
        spinners,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontier_interior_specs_populate_rooms_furniture_and_props() {
        let cases = [
            ("FireLookout", fire_lookout_interior_spec()),
            ("LogCabin", log_cabin_interior_spec()),
            ("WildernessLodge", wilderness_lodge_interior_spec()),
            ("TimberMill", timber_mill_interior_spec()),
        ];
        for (label, spec) in cases {
            let plan = generate_interior(&spec);
            assert!(!plan.rooms.is_empty(), "{label}: empty rooms");
            assert!(!plan.placements.is_empty(), "{label}: empty placements");
            assert!(!plan.prop_slots.is_empty(), "{label}: empty prop slots");
        }
        let camp = collect_frontier_spawns(LandmarkId::PineRidgeCampground, Vector3::ZERO, 0.0);
        let cabin_props = generate_interior(&log_cabin_interior_spec()).prop_slots.len();
        assert!(camp.props.len() >= 12 + 3 * cabin_props);
    }

    #[test]
    fn scenic_falls_viewpoint_has_no_floating_plunge_pool_and_clears_hoard_and_deck() {
        let ov = SCENIC_FALLS_OVERLOOK;
        assert!(
            !ov.has_standalone_water_sheet,
            "ScenicFallsViewpoint must not spawn a floating standalone PlungePool or fake waterfall boxes"
        );
        // ViewingDeck top sits at 0.80 m matching pedestrian waypoints, barrels, and story mounts.
        let deck_top = ov.deck_center_m[1] + ov.deck_size_m[1] * 0.5;
        assert!((deck_top - 0.80).abs() < 1e-4, "deck_top={deck_top}");
        assert!(
            ov.foundation_center_m[1] - ov.foundation_size_m[1] * 0.5 <= -0.8,
            "deck foundation must skirt below pad"
        );

        // MistLaunchGeyser sits grounded at y = 0, outside ViewingDeck, and clear of HoardDen.
        assert_eq!(ov.geyser_pos_m[1], 0.0);
        let deck_hx = ov.deck_size_m[0] * 0.5;
        let deck_hz = ov.deck_size_m[2] * 0.5;
        let dx_deck = (ov.geyser_pos_m[0].abs() - deck_hx).max(0.0);
        let dz_deck = (ov.geyser_pos_m[2].abs() - deck_hz).max(0.0);
        assert!(
            dx_deck.hypot(dz_deck) > ov.geyser_radius_m,
            "MistLaunchGeyser overlaps ViewingDeck"
        );
        let hoard = LandmarkId::ScenicFallsViewpoint.spec().hoard_offset;
        let hoard_dist = (ov.geyser_pos_m[0] - hoard[0]).hypot(ov.geyser_pos_m[2] - hoard[2]);
        assert!(
            hoard_dist > ov.geyser_radius_m + 1.15,
            "MistLaunchGeyser ({hoard_dist:.2}m) overlaps HoardDen"
        );
    }
}
