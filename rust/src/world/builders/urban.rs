//! Urban (T4) hero landmark builders: City Art Museum, Fountain Square, Planetarium,
//! Clock Tower, Marina, Seafood Market, Aquarium, and Arcade Bazaar.

use crate::world::builders::{
    AirVentDuctSpec, GagKind, GagTrigger, HoardDenInfo, LandmarkGameplaySpawns, NpcActivity,
    NpcRole, NpcSpawn, PropKind, PropSpawn, SpinnerSpec, VENT_WALL_THICK_M, VIS_RANGE_BUILDING_M,
    VIS_RANGE_DETAIL_M, VIS_RANGE_INTERIOR_M, VentFanSpec, VentGrateSpec, VentSegmentSpec,
    add_air_vent_duct, add_box_part, add_cached_mesh, add_cyl_part, add_enterable_room,
    add_enterable_room_with_vis, add_geyser_pad, add_interior_lighting, add_pedestal,
    add_ramp_part, add_trampoline_pad, build_hoard_den_node, local_dir_to_world, local_to_world,
    mat_ref, place_with_companions,
};
use crate::world::catalog::companions::{MARKET_STALL_RECIPE, OUTDOOR_CAFE_TABLE_RECIPE};
use crate::world::catalog::{CatalogAssetId, CatalogLibrary};
use crate::world::interiors::builder::{
    attach_landmark_room_interior, collect_interior_prop_spawns,
};
use crate::world::interiors::{BuildingArchetype, ExclusionBox, InteriorSpec, generate_interior};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::DEFAULT_CYL_SEGS;
use crate::world::mesh_cache::MeshCache;
use godot::classes::{Material, Node3D};
use godot::prelude::*;
use std::f32::consts::TAU;

const ROOM_FLOOR_TOP_Y_M: f32 = 0.24;
#[cfg(test)]
const PLANETARIUM_HALL_HALF_DEPTH_M: f32 = 9.0;
#[cfg(test)]
const PLANETARIUM_ROOF_TOP_Y_M: f32 = 5.96;
const PLANETARIUM_DRUM_Y_M: f32 = 6.51;
const PLANETARIUM_DRUM_R_TOP_M: f32 = 8.35;
const PLANETARIUM_DRUM_R_BOT_M: f32 = 8.45;
const PLANETARIUM_DRUM_HEIGHT_M: f32 = 1.10;
const PLANETARIUM_TRIM_Y_M: f32 = 7.06;
const PLANETARIUM_TRIM_R_M: f32 = 8.50;
const PLANETARIUM_TRIM_HEIGHT_M: f32 = 0.16;
const PLANETARIUM_DOME_BASE_Y_M: f32 = 7.04;
const PLANETARIUM_DOME_RADIUS_M: f32 = 8.30;
const PLANETARIUM_DOME_HEIGHT_M: f32 = 7.40;
const DOME_RADIAL_SEGS: i32 = 24;

/// Pure-Rust hollow circular basin geometry specification for `FountainSquare`.
/// Keeps the `r = 8.1 m` exterior footprint clear of `pedestrian_paths` (`r = 11.4 m`) while
/// opening a true hollow marble bowl (`inner_r = 7.1 m`) so `FountainWater` sits visibly and
/// strictly below the `1.30 m` basin rim (`0.20 m` freeboard) rather than entombed under a solid cap.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FountainBasinSpec {
    outer_r_m: f32,
    inner_r_m: f32,
    floor_base_y_m: f32,
    floor_top_y_m: f32,
    rim_base_y_m: f32,
    rim_top_y_m: f32,
    water_top_y_m: f32,
    rim_segments: usize,
}

const FOUNTAIN_BASIN_SPEC: FountainBasinSpec = FountainBasinSpec {
    outer_r_m: 8.10,
    inner_r_m: 7.10,
    floor_base_y_m: 0.24,
    floor_top_y_m: 0.50,
    rim_base_y_m: 0.45,
    rim_top_y_m: 1.30,
    water_top_y_m: 1.10,
    rim_segments: 24,
};

fn build_hollow_fountain_basin(
    root: &mut Gd<Node3D>,
    marble: &Gd<Material>,
    marble_dark: &Gd<Material>,
    pool_mat: &Gd<Material>,
) {
    let f = FOUNTAIN_BASIN_SPEC;
    let wall_thick = f.outer_r_m - f.inner_r_m;
    let mid_r = (f.outer_r_m + f.inner_r_m) * 0.5;
    let wall_h = f.rim_top_y_m - f.rim_base_y_m;
    let wall_cy = f.rim_base_y_m + wall_h * 0.5;
    let half_step = std::f32::consts::PI / f.rim_segments as f32;
    // Slight chord overlap seals outer miter corners cleanly with zero radial gaps.
    let seg_len = 2.0 * f.outer_r_m * half_step.tan() + 0.08;

    let mut basin = Node3D::new_alloc();
    basin.set_name("FountainBasin");

    // Recessed solid inner floor slab beneath the water volume.
    let floor_h = f.floor_top_y_m - f.floor_base_y_m;
    add_cyl_part(
        &mut basin,
        "FountainBasinFloor",
        Vector3::new(0.0, f.floor_base_y_m + floor_h * 0.5, 0.0),
        f.outer_r_m - 0.15,
        f.outer_r_m,
        floor_h,
        f.rim_segments as i32,
        Vector3::ZERO,
        marble_dark,
        false,
        true,
        VIS_RANGE_BUILDING_M,
    );

    // 24-segment hollow circular marble rim wall enclosing the water basin.
    for i in 0..f.rim_segments {
        let ang = (i as f32 / f.rim_segments as f32) * TAU;
        let (sa, ca) = ang.sin_cos();
        add_box_part(
            &mut basin,
            &format!("RimWall_{:02}", i + 1),
            Vector3::new(ca * mid_r, wall_cy, sa * mid_r),
            Vector3::new(wall_thick, wall_h, seg_len),
            Vector3::new(0.0, -ang, 0.0),
            marble,
            true,
            true,
            VIS_RANGE_BUILDING_M,
        );
    }
    root.add_child(&basin);

    // Visible water disc recessed strictly below the 1.30 m marble coping lip and tucked into inner walls.
    let water_h = f.water_top_y_m - f.floor_top_y_m;
    add_cyl_part(
        root,
        "FountainWater",
        Vector3::new(0.0, f.floor_top_y_m + water_h * 0.5, 0.0),
        f.inner_r_m + 0.04,
        f.inner_r_m + 0.04,
        water_h,
        f.rim_segments as i32,
        Vector3::ZERO,
        pool_mat,
        false,
        false,
        VIS_RANGE_BUILDING_M,
    );
}

fn planetarium_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::PlanetariumHall,
        20.0,
        5.6 - ROOM_FLOOR_TOP_Y_M,
        18.0,
        0.40,
        4.8,
        3.6,
        true,
        0x4C4D_0010,
    )
    .with_exclusions(vec![
        ExclusionBox::from_center_size([0.0, 1.5, 2.0], [6.4, 3.0, 6.4]),
        ExclusionBox::from_center_size([0.0, 1.5, -5.0], [3.0, 3.0, 3.0]),
        ExclusionBox::from_center_size([-5.8, 0.9, -5.8], [2.6, 2.2, 2.6]),
    ])
}

fn clock_tower_interior_spec() -> InteriorSpec {
    // Cap ground-floor clear height at 3.6 m cleanly beneath upper stair flights and clock gears.
    InteriorSpec::new(
        BuildingArchetype::ClockTowerGround,
        10.0,
        3.6,
        10.0,
        0.50,
        3.6,
        3.2,
        true,
        0x4C4D_0013,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 2.0, 3.0],
        [8.4, 4.0, 3.0],
    )])
}

fn seafood_market_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::SeafoodMarket,
        20.0,
        4.6 - ROOM_FLOOR_TOP_Y_M,
        10.0,
        0.35,
        5.4,
        3.4,
        true,
        0x4C4D_0014,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [-6.5, 0.9, -1.0],
        [2.6, 2.2, 2.6],
    )])
}

fn harbor_office_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::HarborOffice,
        11.0,
        4.2 - ROOM_FLOOR_TOP_Y_M,
        8.0,
        0.35,
        3.2,
        2.8,
        true,
        0x4C4D_0015,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, 0.0],
        [2.6, 2.2, 2.6],
    )])
}

fn aquarium_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::AquariumHall,
        22.0,
        6.4 - ROOM_FLOOR_TOP_Y_M,
        18.0,
        0.40,
        5.0,
        3.6,
        true,
        0x4C4D_0016,
    )
    .with_exclusions(vec![
        ExclusionBox::from_center_size([0.0, 2.6, -2.0], [11.2, 5.6, 6.2]),
        ExclusionBox::from_center_size([7.2, 0.9, -5.8], [2.6, 2.2, 2.6]),
    ])
}

fn arcade_hall_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::ArcadeHall,
        14.0,
        5.0 - ROOM_FLOOR_TOP_Y_M,
        10.0,
        0.35,
        4.4,
        3.4,
        true,
        0x4C4D_001F,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [-3.0, 0.9, 0.0],
        [2.6, 2.2, 2.6],
    )])
}

const MUSEUM_BUSTS: [(f32, f32, f32); 3] = [
    (0.0, 0.0, 1.35),
    (-4.2, -1.8, 1.15),
    (4.4, -1.6, 1.15),
];

/// Canonical local-space name for the spinning `PastelMint` exhaust fan inside `CityArtMuseum`'s east vent.
pub const MUSEUM_VENT_FAN_NAME: &str = "MuseumVentFan";
/// Local-space mouth center of `CityArtMuseum`'s east intake air vent.
pub const MUSEUM_EAST_VENT_LOCAL_M: [f32; 3] = [14.0, 1.5, 0.0];
/// Local-space upper elbow where the museum vent reaches mezzanine elevation and enters the vault alcove.
pub const MUSEUM_VENT_MEZZANINE_LOCAL_M: [f32; 3] = [2.4, 4.6, -13.4];
/// Local-space center of the breakaway vault grate doorway in `BackWall`.
pub const MUSEUM_VAULT_GRATE_LOCAL_M: [f32; 3] = [0.0, 1.48, -11.0];
/// Local-space center of the recessed vault alcove behind `BackWall`.
pub const MUSEUM_VAULT_LOCAL_M: [f32; 3] = [0.0, 1.5, -13.4];
/// Local-space resting center for the `Old Photo` Shiny pedestal inside the vault alcove.
pub const MUSEUM_PHOTO_LOCAL_M: [f32; 3] = [0.0, 1.25, -13.6];
/// Local-space gallery staging spot for the `MuseumCurator` (`PersonKind::BeretArtist`).
pub const MUSEUM_CURATOR_LOCAL_M: [f32; 3] = [0.0, 0.28, -4.5];
/// Local-space patrol center for the two Polite Cleaning Bots in the museum lobby.
pub const MUSEUM_LOBBY_BOTS_LOCAL_M: [f32; 3] = [0.0, 0.28, 4.5];
/// Local-space resting top surfaces matching `Pedestal_01..03`.
pub const MUSEUM_PEDESTAL_SOCKETS_LOCAL_M: [[f32; 3]; 3] = [
    [0.0, ROOM_FLOOR_TOP_Y_M + 0.04 + 1.35, 0.0],
    [-4.2, ROOM_FLOOR_TOP_Y_M + 0.04 + 1.15, -1.8],
    [4.4, ROOM_FLOOR_TOP_Y_M + 0.04 + 1.15, -1.6],
];
/// Two tight local AABBs `(min, max)` covering the horizontal east/low leg and sloped upper vault leg.
pub const MUSEUM_VENT_AABS_LOCAL_M: [([f32; 3], [f32; 3]); 2] = [
    ([10.9, 0.4, -14.5], [14.2, 2.6, 1.1]),
    ([0.9, 0.4, -14.5], [13.1, 5.7, -12.3]),
];

const MUSEUM_VENT_SEGMENTS: [VentSegmentSpec; 3] = [
    VentSegmentSpec {
        name: "EastIntake",
        start: [14.5, 1.5, 0.0],
        end: [11.0, 1.5, 0.0],
        inner_width_m: 2.0,
        inner_height_m: 2.0,
        wall_thick_m: VENT_WALL_THICK_M,
    },
    VentSegmentSpec {
        name: "EastWallLowTube",
        start: [12.0, 1.5, 1.0],
        end: [12.0, 1.5, -14.4],
        inner_width_m: 2.0,
        inner_height_m: 2.0,
        wall_thick_m: VENT_WALL_THICK_M,
    },
    VentSegmentSpec {
        name: "NorthVaultClimb",
        start: [13.0, 1.5, -13.4],
        end: [2.4, 4.6, -13.4],
        inner_width_m: 2.0,
        inner_height_m: 2.0,
        wall_thick_m: VENT_WALL_THICK_M,
    },
];

const MUSEUM_VENT_FANS: [VentFanSpec; 1] = [VentFanSpec {
    name: MUSEUM_VENT_FAN_NAME,
    pos: [13.2, 1.5, 0.0],
    axis: [1.0, 0.0, 0.0],
    radius_m: 0.78,
    spin_rad_s: 3.2,
    bounce_radius_m: 0.95,
}];

const MUSEUM_VENT_GRATES: [VentGrateSpec; 1] = [VentGrateSpec {
    name: "VaultBreakawayGrateFrame",
    pos: MUSEUM_VAULT_GRATE_LOCAL_M,
    size: [2.4, 2.4, 0.28],
    yaw_rad: 0.0,
    breakaway: true,
}];

/// Declarative playable air-vent duct spec for `CityArtMuseum` (shared by builder, spawns, and tests).
pub const fn city_art_museum_vent_spec() -> AirVentDuctSpec<'static> {
    AirVentDuctSpec {
        root_name: "MuseumAirVentDuct",
        segments: &MUSEUM_VENT_SEGMENTS,
        fans: &MUSEUM_VENT_FANS,
        grates: &MUSEUM_VENT_GRATES,
    }
}

fn attach_museum_vault_and_vent(
    root: &mut Gd<Node3D>,
    museum_arch: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let cream = mat_ref(mats, MaterialKey::CreamWall);
    let marble = mat_ref(mats, MaterialKey::Marble);
    let vent_mat = mat_ref(mats, MaterialKey::VentMetal);
    let w = 28.0_f32;
    let h = 11.2_f32;
    let d = 22.0_f32;

    // BackWall split cleanly for the breakaway vault doorway (x=-1.2..+1.2, y=0..2.7)
    // and the east low-vent back passage (x=11.0..13.0, y=0.5..2.5).
    add_box_part(museum_arch, "BackWallWest", Vector3::new(-7.6, h * 0.5, -d * 0.5), Vector3::new(12.8, h, 0.6), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(museum_arch, "BackWallVaultLintel", Vector3::new(0.0, 6.95, -d * 0.5), Vector3::new(2.4, 8.5, 0.6), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(museum_arch, "BackWallCenter", Vector3::new(6.1, h * 0.5, -d * 0.5), Vector3::new(9.8, h, 0.6), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(museum_arch, "BackWallVentSill", Vector3::new(12.0, 0.25, -d * 0.5), Vector3::new(2.0, 0.5, 0.6), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(museum_arch, "BackWallVentLintel", Vector3::new(12.0, 6.85, -d * 0.5), Vector3::new(2.0, 8.7, 0.6), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(museum_arch, "BackWallEast", Vector3::new(13.5, h * 0.5, -d * 0.5), Vector3::new(1.0, h, 0.6), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);

    // Framed east intake surround replacing the raw bay beneath EastVentLintel (x=+14.0, y=0..5.2, z=-3..+3).
    add_box_part(museum_arch, "EastVentWallLeft", Vector3::new(w * 0.5, 2.6, 2.09), Vector3::new(0.6, 5.2, 1.82), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(museum_arch, "EastVentWallRight", Vector3::new(w * 0.5, 2.6, -2.09), Vector3::new(0.6, 5.2, 1.82), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(museum_arch, "EastVentWallSill", Vector3::new(w * 0.5, 0.25, 0.0), Vector3::new(0.6, 0.50, 2.36), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(museum_arch, "EastVentWallTop", Vector3::new(w * 0.5, 3.85, 0.0), Vector3::new(0.6, 2.70, 2.36), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);

    // Shadowless non-blocking VentMetal surround trim around the intake opening plus exterior jetpack ramp lip.
    add_box_part(museum_arch, "EastIntakeTrimTop", Vector3::new(w * 0.5 + 0.12, 2.58, 0.0), Vector3::new(0.76, 0.16, 2.32), Vector3::ZERO, &vent_mat, false, false, VIS_RANGE_DETAIL_M);
    add_box_part(museum_arch, "EastIntakeTrimBottom", Vector3::new(w * 0.5 + 0.12, 0.42, 0.0), Vector3::new(0.76, 0.16, 2.32), Vector3::ZERO, &vent_mat, false, false, VIS_RANGE_DETAIL_M);
    add_box_part(museum_arch, "EastIntakeTrimNorth", Vector3::new(w * 0.5 + 0.12, 1.5, -1.08), Vector3::new(0.76, 2.16, 0.16), Vector3::ZERO, &vent_mat, false, false, VIS_RANGE_DETAIL_M);
    add_box_part(museum_arch, "EastIntakeTrimSouth", Vector3::new(w * 0.5 + 0.12, 1.5, 1.08), Vector3::new(0.76, 2.16, 0.16), Vector3::ZERO, &vent_mat, false, false, VIS_RANGE_DETAIL_M);
    add_ramp_part(museum_arch, "EastVentRamp", Vector3::new(17.4, 0.0, 0.0), Vector3::new(14.3, 0.36, 0.0), 2.3, &vent_mat, VIS_RANGE_BUILDING_M);

    // Seal the far north end of EastWallLowTube behind the elbow turning west into NorthVaultClimb.
    add_box_part(museum_arch, "EastVentEndCap", Vector3::new(12.0, 1.5, -14.49), Vector3::new(2.36, 2.36, 0.18), Vector3::ZERO, &vent_mat, true, true, VIS_RANGE_BUILDING_M);

    // Recessed vault alcove behind BackWall (z=-11.0..-15.6) comfortably inside flatten_radius=34.0.
    let mut vault = Node3D::new_alloc();
    vault.set_name("VaultAlcove");
    add_box_part(&mut vault, "VaultFloor", Vector3::new(0.0, 0.14, -13.4), Vector3::new(5.2, 0.28, 4.8), Vector3::ZERO, &marble, false, true, VIS_RANGE_INTERIOR_M);
    add_box_part(&mut vault, "VaultRoof", Vector3::new(0.0, 6.55, -13.4), Vector3::new(5.6, 0.30, 4.8), Vector3::ZERO, &marble, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(&mut vault, "VaultBackWall", Vector3::new(0.0, 3.2, -15.6), Vector3::new(5.6, 6.4, 0.4), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(&mut vault, "VaultWestWall", Vector3::new(-2.6, 3.2, -13.4), Vector3::new(0.4, 6.4, 4.8), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(&mut vault, "VaultEastWallLower", Vector3::new(2.6, 1.8, -13.4), Vector3::new(0.4, 3.6, 4.8), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(&mut vault, "VaultEastWallFront", Vector3::new(2.6, 5.0, -11.7), Vector3::new(0.4, 2.8, 1.4), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(&mut vault, "VaultEastWallBack", Vector3::new(2.6, 5.0, -15.1), Vector3::new(0.4, 2.8, 1.4), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_box_part(&mut vault, "VaultEastWallTop", Vector3::new(2.6, 6.0, -13.4), Vector3::new(0.4, 0.8, 2.0), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
    add_interior_lighting(&mut vault, Vector3::new(0.0, 3.2, -13.4), Vector3::new(4.8, 5.4, 4.2), 1.1);
    add_pedestal(&mut vault, "VaultPhotoPedestal", Vector3::new(0.0, 0.28, -13.6), 0.76, catalog)?;
    root.add_child(&vault);

    let _ = add_air_vent_duct(root, &city_art_museum_vent_spec(), mats, mesh_cache, VIS_RANGE_BUILDING_M)?;
    Ok(())
}

pub fn build_urban_static(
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
        LandmarkId::Planetarium => {
            let hall_origin = Vector3::ZERO;
            let mut planetarium = add_enterable_room(
                &mut root,
                "PlanetariumHall",
                hall_origin,
                0.0,
                20.0,
                5.6,
                18.0,
                0.4,
                4.8,
                3.6,
                MaterialKey::CreamWall,
                MaterialKey::MarbleDark,
                MaterialKey::SteelDark,
                MaterialKey::VentMetal,
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut planetarium,
                hall_origin,
                0.0,
                "Interior",
                "PlanetariumHallObjects",
                &planetarium_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let cream = mat_ref(mats, MaterialKey::CreamWall);
            let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
            add_cyl_part(
                &mut root,
                "PlanetariumDomeDrum",
                Vector3::new(0.0, PLANETARIUM_DRUM_Y_M, 0.0),
                PLANETARIUM_DRUM_R_TOP_M,
                PLANETARIUM_DRUM_R_BOT_M,
                PLANETARIUM_DRUM_HEIGHT_M,
                DOME_RADIAL_SEGS,
                Vector3::ZERO,
                &cream,
                true,
                true,
                0.0,
            );
            add_cyl_part(
                &mut root,
                "PlanetariumDomeTrim",
                Vector3::new(0.0, PLANETARIUM_TRIM_Y_M, 0.0),
                PLANETARIUM_TRIM_R_M,
                PLANETARIUM_TRIM_R_M,
                PLANETARIUM_TRIM_HEIGHT_M,
                DOME_RADIAL_SEGS,
                Vector3::ZERO,
                &steel_dark,
                true,
                false,
                0.0,
            );
            add_cached_mesh(
                &mut root,
                "PlanetariumDome",
                &mesh_cache.hemisphere_24x10,
                Vector3::new(0.0, PLANETARIUM_DOME_BASE_Y_M, 0.0),
                Vector3::new(
                    PLANETARIUM_DOME_RADIUS_M * 2.0,
                    PLANETARIUM_DOME_HEIGHT_M,
                    PLANETARIUM_DOME_RADIUS_M * 2.0,
                ),
                Vector3::ZERO,
                &steel_dark,
                true,
                0.0,
            );
            add_trampoline_pad(&mut root, "MoonBounce", Vector3::new(0.0, 0.2, 2.0), 2.8, catalog)?;
        }
        LandmarkId::CityArtMuseum => {
            let w = 28.0_f32;
            let h = 11.2_f32;
            let d = 22.0_f32;
            let floor_mat = mat_ref(mats, MaterialKey::MuseumFloor);
            let marble = mat_ref(mats, MaterialKey::Marble);
            let marble_dark = mat_ref(mats, MaterialKey::MarbleDark);
            let cream = mat_ref(mats, MaterialKey::CreamWall);

            add_interior_lighting(
                &mut root,
                Vector3::new(0.0, 6.2, 0.5),
                Vector3::new(w, h + 1.0, d),
                1.8,
            );

            let mut museum_arch = Node3D::new_alloc();
            museum_arch.set_name("MuseumArchitecture");
            add_box_part(&mut museum_arch, "GalleryFloor", Vector3::new(0.0, 0.14, 0.0), Vector3::new(w, 0.28, d), Vector3::ZERO, &floor_mat, false, true, VIS_RANGE_INTERIOR_M);
            add_box_part(&mut museum_arch, "GalleryRoof", Vector3::new(0.0, h, 0.0), Vector3::new(w + 1.2, 0.5, d + 1.2), Vector3::ZERO, &marble, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut museum_arch, "WestWall", Vector3::new(-w * 0.5, h * 0.5, 0.0), Vector3::new(0.6, h, d), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut museum_arch, "EastWallFront", Vector3::new(w * 0.5, h * 0.5, 7.0), Vector3::new(0.6, h, 8.0), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut museum_arch, "EastWallBack", Vector3::new(w * 0.5, h * 0.5, -7.0), Vector3::new(0.6, h, 8.0), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut museum_arch, "EastVentLintel", Vector3::new(w * 0.5, 8.2, 0.0), Vector3::new(0.6, 6.0, 6.0), Vector3::ZERO, &cream, true, true, VIS_RANGE_BUILDING_M);
            attach_museum_vault_and_vent(&mut root, &mut museum_arch, mats, mesh_cache, catalog)?;

            add_box_part(&mut museum_arch, "FrontFacadeLeft", Vector3::new(-11.5, h * 0.5, d * 0.5), Vector3::new(5.0, h, 0.7), Vector3::ZERO, &marble, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut museum_arch, "FrontFacadeRight", Vector3::new(11.5, h * 0.5, d * 0.5), Vector3::new(5.0, h, 0.7), Vector3::ZERO, &marble, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut museum_arch, "FrontFacadeHeader", Vector3::new(0.0, h - 1.1, d * 0.5), Vector3::new(18.0, 2.2, 0.7), Vector3::ZERO, &marble, true, true, VIS_RANGE_BUILDING_M);

            for (i, mx) in [-6.0_f32, -2.0, 2.0, 6.0].into_iter().enumerate() {
                add_box_part(
                    &mut museum_arch,
                    &format!("MullionV_{:02}", i + 1),
                    Vector3::new(mx, h * 0.5, d * 0.5),
                    Vector3::new(0.22, h - 2.0, 0.22),
                    Vector3::ZERO,
                    &marble_dark,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
            }
            for (i, my) in [4.2_f32, 7.2].into_iter().enumerate() {
                add_box_part(
                    &mut museum_arch,
                    &format!("MullionH_{:02}", i + 1),
                    Vector3::new(0.0, my, d * 0.5),
                    Vector3::new(18.2, 0.20, 0.22),
                    Vector3::ZERO,
                    &marble_dark,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
            }

            let mut col_idx = 0_usize;
            for cx in [-10.0_f32, -6.2, 6.2, 10.0] {
                for cz in [-7.6_f32, 2.2] {
                    col_idx += 1;
                    let col = catalog.instantiate_at(
                        CatalogAssetId::MuseumColumn,
                        &format!("Column_{col_idx:02}"),
                        Vector3::new(cx, 0.0, cz),
                        Vector3::ZERO,
                        Vector3::ONE,
                    )?;
                    museum_arch.add_child(&col);
                }
            }

            add_box_part(&mut museum_arch, "MezzanineDeck", Vector3::new(-9.5, 4.5, -5.0), Vector3::new(8.2, 0.4, 11.2), Vector3::ZERO, &marble, true, true, VIS_RANGE_INTERIOR_M);
            add_box_part(&mut museum_arch, "MezzanineRail", Vector3::new(-5.6, 5.2, -5.0), Vector3::new(0.3, 1.1, 11.2), Vector3::ZERO, &marble_dark, false, false, VIS_RANGE_DETAIL_M);
            add_ramp_part(&mut museum_arch, "MezzanineRamp", Vector3::new(-11.5, 0.28, 7.8), Vector3::new(-11.5, 4.5, 0.6), 2.4, &marble, VIS_RANGE_INTERIOR_M);
            root.add_child(&museum_arch);

            // Separated sibling furnishings & display fixtures under `MuseumObjects`.
            let mut museum_objects = Node3D::new_alloc();
            museum_objects.set_name("MuseumObjects");
            for (i, (px, py, pz, ry)) in [
                (-8.0, 3.2, -10.55, 0.0),
                (-3.0, 3.4, -10.55, 0.0),
                (3.0, 3.2, -10.55, 0.0),
                (8.5, 3.4, -10.55, 0.0),
                (-13.55, 3.0, -3.5, std::f32::consts::FRAC_PI_2),
                (-13.55, 3.0, 3.5, std::f32::consts::FRAC_PI_2),
            ]
            .into_iter()
            .enumerate()
            {
                let painting = catalog.instantiate_at(
                    CatalogAssetId::MuseumPainting,
                    &format!("Painting_{:02}", i + 1),
                    Vector3::new(px, py, pz),
                    Vector3::new(0.0, ry, 0.0),
                    Vector3::ONE,
                )?;
                museum_objects.add_child(&painting);
            }

            for (i, (bx, bz, bh)) in MUSEUM_BUSTS.into_iter().enumerate() {
                add_pedestal(
                    &mut museum_objects,
                    &format!("Pedestal_{:02}", i + 1),
                    Vector3::new(bx, 0.28, bz),
                    bh,
                    catalog,
                )?;
            }

            // Static marble pedestals supporting separated movable `PropKind::GlassCase` display hoods.
            for (i, (gx, gz)) in [(-8.6_f32, 4.4_f32), (8.6, 4.2)].into_iter().enumerate() {
                let case_pedestal = catalog.instantiate_at(
                    CatalogAssetId::MuseumPedestal,
                    &format!("GlassCasePedestal_{:02}", i + 1),
                    Vector3::new(gx, 0.28, gz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                museum_objects.add_child(&case_pedestal);
            }

            // Separated velvet ropes at the original stanchion rope positions (stanchion props carry no rigid rope).
            for (i, (sx, sz)) in [(-2.4_f32, -1.8_f32), (2.4, -1.8), (-2.4, 2.2), (2.4, 2.2)]
                .into_iter()
                .enumerate()
            {
                let rope = catalog.instantiate_at(
                    CatalogAssetId::VelvetRope,
                    &format!("VelvetRope_{:02}", i + 1),
                    Vector3::new(sx + 0.65, 0.88, sz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                museum_objects.add_child(&rope);
            }
            root.add_child(&museum_objects);
        }
        LandmarkId::FountainSquare => {
            let cobble = mat_ref(mats, MaterialKey::Cobble);
            let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
            let marble = mat_ref(mats, MaterialKey::Marble);
            let marble_dark = mat_ref(mats, MaterialKey::MarbleDark);
            let pool_mat: Gd<Material> = mats.water_pool.clone().upcast();
            add_box_part(&mut root, "PlazaFloor", Vector3::new(0.0, 0.12, 0.0), Vector3::new(34.0, 0.24, 34.0), Vector3::ZERO, &cobble, false, true, VIS_RANGE_BUILDING_M);
            for (cname, cpos, csize) in [
                ("PlazaCurbN", Vector3::new(0.0, 0.13, -17.2), Vector3::new(34.8, 0.26, 0.50)),
                ("PlazaCurbS", Vector3::new(0.0, 0.13, 17.2), Vector3::new(34.8, 0.26, 0.50)),
                ("PlazaCurbW", Vector3::new(-17.2, 0.13, 0.0), Vector3::new(0.50, 0.26, 34.8)),
                ("PlazaCurbE", Vector3::new(17.2, 0.13, 0.0), Vector3::new(0.50, 0.26, 34.8)),
            ] {
                add_box_part(&mut root, cname, cpos, csize, Vector3::ZERO, &sidewalk, false, false, VIS_RANGE_BUILDING_M);
            }
            add_cyl_part(&mut root, "FountainBasinCollar", Vector3::new(0.0, 0.32, 0.0), 8.65, 8.85, 0.36, 24, Vector3::ZERO, &sidewalk, false, false, VIS_RANGE_BUILDING_M);
            build_hollow_fountain_basin(&mut root, &marble, &marble_dark, &pool_mat);
            add_cyl_part(&mut root, "FountainCore", Vector3::new(0.0, 2.5, 0.0), 1.4, 2.0, 3.6, DEFAULT_CYL_SEGS as i32, Vector3::ZERO, &marble_dark, true, true, VIS_RANGE_BUILDING_M);
            for (i, (tx, tz, tyaw)) in [
                (-13.8_f32, -13.8_f32, 0.78_f32),
                (13.8, -13.8, -0.78),
                (-13.8, 13.8, 2.35),
                (13.8, 13.8, -2.35),
            ]
            .into_iter()
            .enumerate()
            {
                place_with_companions(
                    &mut root,
                    catalog,
                    CatalogAssetId::CafeBistroTable,
                    &format!("SquareCafeTable_{:02}", i + 1),
                    Vector3::new(tx, 0.24, tz),
                    tyaw,
                    1.0,
                    OUTDOOR_CAFE_TABLE_RECIPE,
                )?;
            }
            for (i, (lx, lz)) in [
                (-15.5_f32, -6.5_f32),
                (15.5, -6.5),
                (-15.5, 6.5),
                (15.5, 6.5),
            ]
            .into_iter()
            .enumerate()
            {
                let lamp = catalog.instantiate_at(
                    CatalogAssetId::StreetLamp,
                    &format!("SquareLamp_{:02}", i + 1),
                    Vector3::new(lx, 0.24, lz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&lamp);
            }
            for (i, (px, pz)) in [
                (-6.0_f32, -15.2_f32),
                (6.0, -15.2),
                (-6.0, 15.2),
                (6.0, 15.2),
            ]
            .into_iter()
            .enumerate()
            {
                let planter = catalog.instantiate_at(
                    CatalogAssetId::FlowerPlanter,
                    &format!("SquarePlanter_{:02}", i + 1),
                    Vector3::new(px, 0.24, pz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&planter);
            }
            add_geyser_pad(&mut root, "FountainGeyser", Vector3::new(0.0, 2.0, 0.0), 2.4, catalog)?;
        }
        LandmarkId::ClockTowerPlaza => {
            let cobble = mat_ref(mats, MaterialKey::Cobble);
            let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
            let roof_slate = mat_ref(mats, MaterialKey::RoofSlate);
            let cream = mat_ref(mats, MaterialKey::CreamWall);
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            add_box_part(&mut root, "PlazaFloor", Vector3::new(0.0, 0.12, 0.0), Vector3::new(28.0, 0.24, 28.0), Vector3::ZERO, &cobble, false, true, VIS_RANGE_BUILDING_M);
            for (cname, cpos, csize) in [
                ("PlazaCurbN", Vector3::new(0.0, 0.13, -14.2), Vector3::new(28.8, 0.26, 0.50)),
                ("PlazaCurbS", Vector3::new(0.0, 0.13, 14.2), Vector3::new(28.8, 0.26, 0.50)),
                ("PlazaCurbW", Vector3::new(-14.2, 0.13, 0.0), Vector3::new(0.50, 0.26, 28.8)),
                ("PlazaCurbE", Vector3::new(14.2, 0.13, 0.0), Vector3::new(0.50, 0.26, 28.8)),
            ] {
                add_box_part(&mut root, cname, cpos, csize, Vector3::ZERO, &sidewalk, false, false, VIS_RANGE_BUILDING_M);
            }
            let tower_origin = Vector3::ZERO;
            let mut tower_shaft = add_enterable_room_with_vis(
                &mut root,
                "TowerShaft",
                tower_origin,
                0.0,
                10.0,
                14.0,
                10.0,
                0.5,
                3.6,
                3.2,
                MaterialKey::Brick,
                MaterialKey::Stone,
                MaterialKey::RoofSlate,
                MaterialKey::VentMetal,
                mats,
                0.0,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut tower_shaft,
                tower_origin,
                0.0,
                "Interior",
                "TowerShaftObjects",
                &clock_tower_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            add_cyl_part(&mut root, "TowerSpire", Vector3::new(0.0, 18.8, 0.0), 0.3, 6.2, 9.0, 12, Vector3::ZERO, &roof_slate, true, false, 0.0);
            for (name, frame_name, fx, fz, ry) in [
                ("ClockFaceSouth", "ClockFrameSouth", 0.0, 5.3, 0.0),
                ("ClockFaceNorth", "ClockFrameNorth", 0.0, -5.3, 0.0),
                ("ClockFaceEast", "ClockFrameEast", 5.3, 0.0, 1.57),
                ("ClockFaceWest", "ClockFrameWest", -5.3, 0.0, 1.57),
            ] {
                add_box_part(
                    &mut root,
                    frame_name,
                    Vector3::new(fx, 11.4, fz),
                    Vector3::new(4.1, 4.1, 0.20),
                    Vector3::new(0.0, ry, 0.0),
                    &wood_dark,
                    false,
                    false,
                    0.0,
                );
                add_box_part(
                    &mut root,
                    name,
                    Vector3::new(fx, 11.4, fz),
                    Vector3::new(3.6, 3.6, 0.28),
                    Vector3::new(0.0, ry, 0.0),
                    &cream,
                    false,
                    false,
                    0.0,
                );
            }
            for (i, (tx, tz, tyaw)) in [(-11.8_f32, -4.5_f32, 1.57_f32), (11.8, -4.5, -1.57)]
                .into_iter()
                .enumerate()
            {
                place_with_companions(
                    &mut root,
                    catalog,
                    CatalogAssetId::CafeBistroTable,
                    &format!("ClockCafeTable_{:02}", i + 1),
                    Vector3::new(tx, 0.24, tz),
                    tyaw,
                    1.0,
                    OUTDOOR_CAFE_TABLE_RECIPE,
                )?;
            }
            for (i, (lx, lz)) in [
                (-12.4_f32, -12.4_f32),
                (12.4, -12.4),
                (-12.4, 12.4),
                (12.4, 12.4),
            ]
            .into_iter()
            .enumerate()
            {
                let lamp = catalog.instantiate_at(
                    CatalogAssetId::StreetLamp,
                    &format!("ClockLamp_{:02}", i + 1),
                    Vector3::new(lx, 0.24, lz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&lamp);
            }
            for (i, (px, pz)) in [
                (-3.4_f32, 6.2_f32),
                (3.4, 6.2),
                (-3.4, -6.2),
                (3.4, -6.2),
            ]
            .into_iter()
            .enumerate()
            {
                let planter = catalog.instantiate_at(
                    CatalogAssetId::FlowerPlanter,
                    &format!("ClockPlanter_{:02}", i + 1),
                    Vector3::new(px, 0.24, pz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&planter);
            }
            add_ramp_part(&mut root, "StairFlight1", Vector3::new(-3.0, 0.3, 3.0), Vector3::new(3.0, 6.2, 3.0), 2.2, &wood_plank, VIS_RANGE_INTERIOR_M);
            add_box_part(&mut root, "ClockMidLanding", Vector3::new(3.0, 6.05, 0.0), Vector3::new(3.2, 0.3, 8.2), Vector3::ZERO, &wood_dark, true, true, VIS_RANGE_INTERIOR_M);
            add_box_part(&mut root, "ClockMidLandingRail", Vector3::new(1.55, 6.65, 0.0), Vector3::new(0.18, 0.9, 3.6), Vector3::ZERO, &wood_dark, false, false, VIS_RANGE_DETAIL_M);
            add_ramp_part(&mut root, "StairFlight2", Vector3::new(3.0, 6.2, -3.0), Vector3::new(-3.0, 12.0, -3.0), 2.2, &wood_plank, VIS_RANGE_INTERIOR_M);
            add_box_part(&mut root, "BelfryPlatform", Vector3::new(0.0, 11.9, -2.5), Vector3::new(8.8, 0.3, 4.0), Vector3::ZERO, &wood_dark, true, true, VIS_RANGE_INTERIOR_M);
            add_box_part(&mut root, "BelfryRail", Vector3::new(0.0, 12.5, -0.65), Vector3::new(6.2, 0.9, 0.18), Vector3::ZERO, &wood_dark, false, false, VIS_RANGE_DETAIL_M);

            let mut gear = Node3D::new_alloc();
            gear.set_name("ClockGearHub");
            gear.set_position(Vector3::new(0.0, 9.2, 0.0));
            add_cached_mesh(
                &mut gear,
                "Gear",
                &mesh_cache.box_unit,
                Vector3::ZERO,
                Vector3::new(4.8, 0.6, 0.6),
                Vector3::ZERO,
                &mats.gold.clone().upcast(),
                false,
                VIS_RANGE_INTERIOR_M,
            );
            root.add_child(&gear);
        }
        LandmarkId::SeafoodMarket => {
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            add_box_part(&mut root, "MarketDeck", Vector3::new(0.0, 0.25, 0.0), Vector3::new(30.0, 0.5, 22.0), Vector3::ZERO, &wood_plank, true, true, VIS_RANGE_BUILDING_M);
            let market_origin = Vector3::new(0.0, 0.4, -4.5);
            let mut market_hall = add_enterable_room(
                &mut root,
                "MarketHall",
                market_origin,
                0.0,
                20.0,
                4.6,
                10.0,
                0.35,
                5.4,
                3.4,
                MaterialKey::PastelBlue,
                MaterialKey::Stone,
                MaterialKey::RoofRed,
                MaterialKey::VentMetal,
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut market_hall,
                market_origin,
                0.0,
                "Interior",
                "MarketHallObjects",
                &seafood_market_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
        }
        LandmarkId::BoardwalkMarina => {
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            // Primary boardwalk deck and finger slips render at unlimited range so the marina reads crisply from altitude.
            add_box_part(&mut root, "BoardwalkDeck", Vector3::new(0.0, 0.35, 0.0), Vector3::new(38.0, 0.7, 16.0), Vector3::ZERO, &wood_plank, true, true, 0.0);
            add_box_part(&mut root, "FingerSlipApron", Vector3::new(0.0, 0.25, 10.75), Vector3::new(30.8, 0.5, 5.5), Vector3::ZERO, &wood_dark, true, true, 0.0);
            for (i, px) in [-17.0_f32, -8.5, 0.0, 8.5, 17.0].into_iter().enumerate() {
                add_cyl_part(
                    &mut root,
                    &format!("BoardwalkPiling_{:02}", i + 1),
                    Vector3::new(px, -6.0, 7.0),
                    0.44,
                    0.48,
                    12.0,
                    8,
                    Vector3::ZERO,
                    &wood_dark,
                    false,
                    true,
                    0.0,
                );
            }
            let office_origin = Vector3::new(-8.0, 0.5, -5.0);
            let mut harbor_office = add_enterable_room(
                &mut root,
                "HarborOffice",
                office_origin,
                0.0,
                11.0,
                4.2,
                8.0,
                0.35,
                3.2,
                2.8,
                MaterialKey::CreamWall,
                MaterialKey::WoodPlank,
                MaterialKey::RoofSlate,
                MaterialKey::VentMetal,
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut harbor_office,
                office_origin,
                0.0,
                "Interior",
                "HarborOfficeObjects",
                &harbor_office_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            for (pi, (name, sx)) in [
                ("PierOuterWest", -13.5_f32),
                ("PierInnerWest", -4.5),
                ("PierInnerEast", 4.5),
                ("PierOuterEast", 13.5),
            ]
            .into_iter()
            .enumerate()
            {
                add_box_part(&mut root, name, Vector3::new(sx, 0.25, 21.0), Vector3::new(3.8, 0.5, 28.0), Vector3::ZERO, &wood_dark, true, true, 0.0);
                // Side boarding finger stubs keeping wide navigable boat slips between piers.
                let stub_x = if pi < 3 { sx + 2.45 } else { sx - 2.45 };
                add_box_part(&mut root, &format!("{name}Stub"), Vector3::new(stub_x, 0.25, 22.0), Vector3::new(1.1, 0.45, 2.2), Vector3::ZERO, &wood_plank, false, true, 0.0);
                for (rz_idx, pz) in [14.0_f32, 24.0, 34.0].into_iter().enumerate() {
                    for (side_idx, ox) in [-1.45_f32, 1.45].into_iter().enumerate() {
                        add_cyl_part(
                            &mut root,
                            &format!("{name}Piling_{rz_idx}_{side_idx}"),
                            Vector3::new(sx + ox, -6.0, pz),
                            0.38,
                            0.42,
                            12.0,
                            8,
                            Vector3::ZERO,
                            &wood_dark,
                            false,
                            true,
                            0.0,
                        );
                    }
                }
                for (bi, bz) in [18.0_f32, 26.0, 33.5].into_iter().enumerate() {
                    let bollard = catalog.instantiate_at(
                        CatalogAssetId::MooringBollard,
                        &format!("{name}Bollard_{bi}"),
                        Vector3::new(sx, 0.50, bz),
                        Vector3::ZERO,
                        Vector3::ONE,
                    )?;
                    root.add_child(&bollard);
                }
            }
            add_trampoline_pad(&mut root, "MarinaSpringboard", Vector3::new(11.0, 0.7, 4.0), 2.2, catalog)?;
        }
        LandmarkId::Aquarium => {
            let hall_origin = Vector3::ZERO;
            let mut aquarium = add_enterable_room(
                &mut root,
                "AquariumHall",
                hall_origin,
                0.0,
                22.0,
                6.4,
                18.0,
                0.4,
                5.0,
                3.6,
                MaterialKey::PastelBlue,
                MaterialKey::MarbleDark,
                MaterialKey::SteelDark,
                MaterialKey::VentMetal,
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut aquarium,
                hall_origin,
                0.0,
                "Interior",
                "AquariumHallObjects",
                &aquarium_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                false,
                mats,
                catalog,
            )?;
            add_interior_lighting(
                &mut root,
                Vector3::new(0.0, 3.6, 0.0),
                Vector3::new(22.0, 8.0, 18.0),
                1.35,
            );

            let glass_cyan = mat_ref(mats, MaterialKey::GlassCyan);
            let pool_mat: Gd<Material> = mats.water_pool.clone().upcast();
            add_box_part(&mut root, "MainTankGlass", Vector3::new(0.0, 2.8, -2.5), Vector3::new(10.0, 5.2, 4.4), Vector3::ZERO, &glass_cyan, false, true, VIS_RANGE_INTERIOR_M);
            add_box_part(&mut root, "MainTankWater", Vector3::new(0.0, 2.8, -2.5), Vector3::new(9.2, 4.6, 3.8), Vector3::ZERO, &pool_mat, false, false, VIS_RANGE_INTERIOR_M);
        }
        LandmarkId::ArcadeBazaar => {
            let stone = mat_ref(mats, MaterialKey::Stone);
            add_box_part(&mut root, "BazaarFloor", Vector3::new(0.0, 0.12, 0.0), Vector3::new(32.0, 0.24, 28.0), Vector3::ZERO, &stone, false, true, VIS_RANGE_BUILDING_M);
            let arcade_origin = Vector3::new(-4.5, 0.24, -7.5);
            let mut arcade_hall = add_enterable_room(
                &mut root,
                "ArcadeHall",
                arcade_origin,
                0.0,
                14.0,
                5.0,
                10.0,
                0.35,
                4.4,
                3.4,
                MaterialKey::PastelCoral,
                MaterialKey::MarbleDark,
                MaterialKey::SteelDark,
                MaterialKey::VentMetal,
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut arcade_hall,
                arcade_origin,
                0.0,
                "Interior",
                "ArcadeHallObjects",
                &arcade_hall_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                false,
                mats,
                catalog,
            )?;
            add_interior_lighting(
                &mut root,
                Vector3::new(-4.5, 2.8, -7.5),
                Vector3::new(13.0, 4.8, 9.5),
                1.4,
            );
            for (i, (sx, sz, syaw)) in [
                (9.0_f32, -4.5_f32, -0.55_f32),
                (10.5, 3.5, -1.57),
                (-10.5, 5.0, 1.1),
            ]
            .into_iter()
            .enumerate()
            {
                place_with_companions(
                    &mut root,
                    catalog,
                    CatalogAssetId::MarketStall,
                    &format!("MarketStall_{:02}", i + 1),
                    Vector3::new(sx, 0.24, sz),
                    syaw,
                    1.0,
                    MARKET_STALL_RECIPE,
                )?;
            }
            let bumper = catalog.instantiate_at(
                CatalogAssetId::PinballBumper,
                "PinballBumper",
                Vector3::new(1.5, 0.24, 4.5),
                Vector3::ZERO,
                Vector3::ONE,
            )?;
            root.add_child(&bumper);
            let jukebox = catalog.instantiate_at(
                CatalogAssetId::JukeboxAmp,
                "JukeboxAmp",
                Vector3::new(-4.5, 0.24, -1.5),
                Vector3::ZERO,
                Vector3::ONE,
            )?;
            root.add_child(&jukebox);
        }
        _ => {}
    }

    build_hoard_den_node(&mut root, hoard_local, catalog)?;
    Ok(root)
}

pub fn collect_urban_spawns(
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

    match id {
        LandmarkId::Planetarium => {
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(0.0, 0.6, 2.0)),
                dir: Vector3::UP,
                radius: 3.0,
                power: 24.0,
                label: "MOON BOUNCE!",
                landmark: id,
            });
            for (px, pz, sc) in [(-5.0, -2.0, 1.3), (0.0, -5.0, 1.6), (5.0, -2.0, 1.1), (4.0, 3.0, 0.9)] {
                props.push(PropSpawn { kind: PropKind::PlanetOrb, pos: wpos(Vector3::new(px, 1.4, pz)), yaw, scale: sc, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-7.5, 0.5, 10.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(8.5, 0.6, 10.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(2.5, 0.55, 11.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Skateboard, pos: wpos(Vector3::new(-4.5, 0.45, 13.5)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&planetarium_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::ZERO,
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(-7.4, 0.24, -1.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(7.4, 0.24, -1.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.08, 12.2)), yaw + 0.5, id));
            npcs.push(NpcSpawn::new(NpcRole::Skater, wpos(Vector3::new(8.5, 0.3, 13.0)), yaw - 0.6, id));
        }
        LandmarkId::CityArtMuseum => {
            for fan in city_art_museum_vent_spec().fans {
                spinners.push(SpinnerSpec {
                    node_name: fan.name,
                    axis: Vector3::new(fan.axis[0], fan.axis[1], fan.axis[2]).normalized(),
                    speed: fan.spin_rad_s,
                });
            }
            // Minimalist Blank White Cubes crown Pedestal_01..03; MarbleBusts sit cleanly on side plinths.
            for sock in MUSEUM_PEDESTAL_SOCKETS_LOCAL_M {
                props.push(PropSpawn {
                    kind: PropKind::BlankWhiteCube,
                    pos: wpos(Vector3::new(sock[0], sock[1] + 0.32, sock[2])),
                    yaw,
                    scale: 1.0,
                    landmark: id,
                });
            }
            props.push(PropSpawn {
                kind: PropKind::StoryOldPhoto,
                pos: wpos(Vector3::new(
                    MUSEUM_PHOTO_LOCAL_M[0],
                    MUSEUM_PHOTO_LOCAL_M[1],
                    MUSEUM_PHOTO_LOCAL_M[2],
                )),
                yaw,
                scale: 1.0,
                landmark: id,
            });
            props.push(PropSpawn {
                kind: PropKind::TrafficCone,
                pos: wpos(Vector3::new(3.2, 0.4, 12.2)),
                yaw,
                scale: 1.0,
                landmark: id,
            });
            for (bx, by, bz) in [(-7.2_f32, 0.80_f32, -4.8_f32), (7.2, 0.80, -4.8), (-9.2, 5.22, -2.2)] {
                props.push(PropSpawn {
                    kind: PropKind::MarbleBust,
                    pos: wpos(Vector3::new(bx, by, bz)),
                    yaw: yaw + 0.3,
                    scale: 1.15,
                    landmark: id,
                });
            }
            for (sx, sz) in [(-2.4, -1.8), (2.4, -1.8), (-2.4, 2.2), (2.4, 2.2)] {
                props.push(PropSpawn { kind: PropKind::VelvetStanchion, pos: wpos(Vector3::new(sx, 0.72, sz)), yaw, scale: 1.0, landmark: id });
            }
            for (gx, gz) in [(-8.6, 4.4), (8.6, 4.2)] {
                props.push(PropSpawn { kind: PropKind::GlassCase, pos: wpos(Vector3::new(gx, 1.83, gz)), yaw, scale: 1.0, landmark: id });
            }
            for (cx, cz) in [(1.8, 3.6), (-5.2, 2.8)] {
                props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(cx, 0.55, cz)), yaw, scale: 1.0, landmark: id });
            }
            for px in [-9.8_f32, 9.8] {
                props.push(PropSpawn { kind: PropKind::PottedPlant, pos: wpos(Vector3::new(px, 0.8, 8.6)), yaw, scale: 1.0, landmark: id });
            }
            // Off-axis suitcase & trash can keep the hero bay-vista camera sightline unobstructed.
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-11.2, 0.5, 9.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(11.4, 0.6, 9.2)), yaw, scale: 1.0, landmark: id });
            npcs.push(NpcSpawn::new(NpcRole::MuseumGuard, wpos(Vector3::new(5.8, 0.28, 3.2)), yaw - 0.8, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.0, 0.28, 5.8)), yaw + 0.6, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(4.0, 0.28, 6.2)), yaw - 1.2, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-3.0, 0.28, -8.5)), yaw + 0.2, id));
            // Index 4 gives variant_seed = (17 * 31 + 4) = 531, 531 % 3 == 0 -> PersonKind::BeretArtist (MuseumCurator).
            npcs.push(NpcSpawn::with_activity(
                NpcRole::Musician,
                NpcActivity::Hangout,
                wpos(Vector3::new(
                    MUSEUM_CURATOR_LOCAL_M[0],
                    MUSEUM_CURATOR_LOCAL_M[1],
                    MUSEUM_CURATOR_LOCAL_M[2],
                )),
                yaw,
                id,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-11.5, 4.70, -3.6)), yaw + 1.4, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(8.2, 0.28, -8.5)), yaw - 0.5, id));
        }
        LandmarkId::FountainSquare => {
            gags.push(GagTrigger {
                kind: GagKind::Geyser,
                pos: wpos(Vector3::new(0.0, 1.4, 0.0)),
                dir: Vector3::UP,
                radius: 5.5,
                power: 30.0,
                label: "FOUNTAIN GEYSER!",
                landmark: id,
            });
            for (cx, cz) in [(-11.0, -8.0), (11.0, -8.0), (-11.0, 8.0), (11.0, 8.0)] {
                props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(cx, 0.65, cz)), yaw, scale: 1.1, landmark: id });
                props.push(PropSpawn { kind: PropKind::PottedPlant, pos: wpos(Vector3::new(cx + 2.0, 0.8, cz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-13.5, 0.6, 0.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(9.5, 0.5, 9.8)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(-8.5, 0.55, 10.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Skateboard, pos: wpos(Vector3::new(4.5, 0.45, 11.0)), yaw, scale: 1.0, landmark: id });
            for (tx, tz) in [(-11.4, 0.0), (11.4, 0.0), (0.0, 11.4)] {
                npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(tx, 0.24, tz)), yaw, id));
            }
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, -11.4)), yaw + 0.4, id));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(6.5, 0.3, -10.5)), yaw - 0.5, id));
        }
        LandmarkId::ClockTowerPlaza => {
            spinners.push(SpinnerSpec {
                node_name: "ClockGearHub",
                axis: Vector3::BACK,
                speed: 1.2,
            });
            gags.push(GagTrigger {
                kind: GagKind::BellShockwave,
                pos: wpos(Vector3::new(0.0, 12.6, 0.0)),
                dir: Vector3::UP,
                radius: 14.0,
                power: 28.0,
                label: "BELFRY BELL BONG!",
                landmark: id,
            });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(8.0, 0.6, 8.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-6.5, 0.5, 8.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(10.5, 0.6, 4.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(-10.5, 0.4, 9.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(6.2, 0.55, 9.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PottedPlant, pos: wpos(Vector3::new(-8.5, 0.8, 10.5)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&clock_tower_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::ZERO,
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, 0.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(-9.5, 0.24, 9.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(9.5, 0.24, 9.5)), yaw - 0.5, id));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(9.5, 0.3, -2.0)), yaw + 0.8, id));
        }
        LandmarkId::SeafoodMarket => {
            for cx in [-6.5_f32, -2.0, 2.5, 7.0] {
                props.push(PropSpawn { kind: PropKind::SeafoodCrate, pos: wpos(Vector3::new(cx, 1.0, 4.5)), yaw, scale: 1.0, landmark: id });
                props.push(PropSpawn { kind: PropKind::FloppyFish, pos: wpos(Vector3::new(cx, 1.75, 4.5)), yaw, scale: 1.2, landmark: id });
                props.push(PropSpawn { kind: PropKind::FloppyFish, pos: wpos(Vector3::new(cx + 0.6, 1.9, 4.8)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-11.5, 0.8, 5.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(9.8, 0.8, 4.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(11.5, 0.6, 7.5)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&seafood_market_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(0.0, 0.4, -4.5),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(-7.2, 0.64, -2.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(7.2, 0.64, -7.2)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Fisherman, NpcActivity::BuildingRoam, wpos(Vector3::new(-3.5, 0.50, 8.0)), yaw + 0.8, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(1.5, 0.6, 7.2)), yaw, id));
        }
        LandmarkId::BoardwalkMarina => {
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(11.0, 1.1, 4.0)),
                dir: Vector3::UP,
                radius: 2.6,
                power: 26.0,
                label: "MARINA SPRINGBOARD!",
                landmark: id,
            });
            props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(3.0, 1.1, 2.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::SeafoodCrate, pos: wpos(Vector3::new(5.5, 1.1, 2.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::BeachBall, pos: wpos(Vector3::new(-2.0, 1.2, 4.0)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-10.5, 0.9, 3.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-12.5, 0.9, 0.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(8.5, 0.8, 5.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(-4.5, 0.9, 2.5)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&harbor_office_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-8.0, 0.5, -5.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-8.0, 0.74, -3.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Fisherman, NpcActivity::BuildingRoam, wpos(Vector3::new(-8.0, 0.50, 12.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Fisherman, NpcActivity::BuildingRoam, wpos(Vector3::new(8.0, 0.50, 12.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.70, 2.5)), yaw + 0.5, id));
        }
        LandmarkId::Aquarium => {
            gags.push(GagTrigger {
                kind: GagKind::AquariumValve,
                pos: wpos(Vector3::new(0.0, 1.0, 0.5)),
                dir: local_dir_to_world(yaw, Vector3::new(0.0, 0.8, 1.0)),
                radius: 4.5,
                power: 28.0,
                label: "TANK VALVE BURST!",
                landmark: id,
            });
            for i in 0..8 {
                let fx = -4.0 + (i % 4) as f32 * 2.6;
                let fz = 2.0 + (i / 4) as f32 * 2.4;
                props.push(PropSpawn { kind: PropKind::FloppyFish, pos: wpos(Vector3::new(fx, 1.2, fz)), yaw, scale: 1.3, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(8.5, 0.6, 11.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-8.0, 0.5, 11.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::BeachBall, pos: wpos(Vector3::new(3.0, 1.1, 11.8)), yaw, scale: 1.15, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&aquarium_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::ZERO,
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(-7.8, 0.24, -2.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(7.8, 0.24, -2.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Fisherman, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, -6.8)), yaw + 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.08, 12.0)), yaw - 0.3, id));
        }
        LandmarkId::ArcadeBazaar => {
            gags.push(GagTrigger {
                kind: GagKind::PinballBumper,
                pos: wpos(Vector3::new(1.5, 1.0, 4.5)),
                dir: Vector3::UP,
                radius: 3.2,
                power: 34.0,
                label: "PINBALL BUMPER BLAST!",
                landmark: id,
            });
            gags.push(GagTrigger {
                kind: GagKind::SonicAmp,
                pos: wpos(Vector3::new(-4.5, 1.4, -1.5)),
                dir: local_dir_to_world(yaw, Vector3::new(0.0, 0.5, 1.0)),
                radius: 12.0,
                power: 28.0,
                label: "JUKEBOX BASS DROP!",
                landmark: id,
            });
            for (px, pz) in [(8.5, -2.5), (9.5, 5.5), (-9.2, 6.2)] {
                props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(px, 0.65, pz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::Skateboard, pos: wpos(Vector3::new(-1.5, 0.45, 7.2)), yaw: yaw + 0.7, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(7.5, 0.55, 2.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(9.2, 0.6, 1.8)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-11.5, 0.55, 1.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Balloon, pos: wpos(Vector3::new(5.5, 1.6, 7.5)), yaw, scale: 1.2, landmark: id });
            props.push(PropSpawn { kind: PropKind::Balloon, pos: wpos(Vector3::new(-6.0, 1.6, 8.2)), yaw, scale: 1.2, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-12.5, 0.6, 9.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(12.5, 0.4, 9.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Instrument, pos: wpos(Vector3::new(-3.2, 0.7, 0.5)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&arcade_hall_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-4.5, 0.24, -7.5),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.5, 0.48, -6.2)), yaw + 0.4, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(7.8, 0.3, 3.5)), yaw - 1.2, id));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(-3.8, 0.3, 2.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(6.5, 0.24, 4.5)), yaw - 0.6, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(-8.2, 0.24, 8.2)), yaw + 0.8, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(4.5, 0.24, 10.5)), yaw, id));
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
    fn planetarium_hemisphere_dome_seats_above_roof_within_hall_footprint() {
        assert!(PLANETARIUM_DOME_BASE_Y_M >= PLANETARIUM_ROOF_TOP_Y_M - 0.10);
        assert!(PLANETARIUM_DOME_RADIUS_M <= PLANETARIUM_HALL_HALF_DEPTH_M);
        assert!(PLANETARIUM_DRUM_Y_M - PLANETARIUM_DRUM_HEIGHT_M * 0.5 >= PLANETARIUM_ROOF_TOP_Y_M - 0.01);
        assert!(PLANETARIUM_DOME_RADIUS_M <= PLANETARIUM_DRUM_R_TOP_M);
    }

    #[test]
    fn fountain_square_basin_is_hollow_and_contains_visible_recessed_water() {
        let f = FOUNTAIN_BASIN_SPEC;
        assert!(f.rim_segments >= 16);
        assert!(f.outer_r_m > f.inner_r_m + 0.5, "basin rim wall too thin");
        assert!(
            f.outer_r_m <= 8.25,
            "basin outer radius {:.2}m must stay clear of plaza promenade",
            f.outer_r_m
        );
        assert!(
            f.water_top_y_m > f.floor_top_y_m + 0.35,
            "fountain water must sit cleanly above recessed basin floor"
        );
        assert!(
            f.rim_top_y_m - f.water_top_y_m >= 0.15,
            "fountain water ({:.2}m) must sit strictly below marble rim lip ({:.2}m)",
            f.water_top_y_m,
            f.rim_top_y_m
        );
        // Inner cavity radius must easily clear FountainCore base (r = 2.0 m) for open visible water ring.
        assert!(f.inner_r_m > 2.0 + 4.0);
    }
}
