//! Suburban (T3) & Peri-Urban hero landmark builders: Water Tower, Cul-de-Sacs & Pools, Strip Mall,
//! Suburban Skate Park, and Food Truck Plaza.

use crate::world::builders::{
    GagKind, GagTrigger, HoardDenInfo, LandmarkGameplaySpawns, NpcActivity, NpcRole, NpcSpawn,
    PropKind, PropSpawn, VIS_RANGE_BUILDING_M, VIS_RANGE_DETAIL_M, VIS_RANGE_INTERIOR_M,
    add_box_part, add_cyl_part, add_enterable_room, add_geyser_pad, add_ramp_part,
    add_trampoline_pad, build_hoard_den_node, local_dir_to_world, local_to_world, mat_ref,
    place_with_companions,
};
use crate::world::catalog::companions::{
    MARKET_STALL_RECIPE, OUTDOOR_CAFE_TABLE_RECIPE, STRIP_SHOP_COMPANIONS,
    SUBURBAN_HOUSE_COMPANIONS,
};
use crate::world::catalog::{CatalogAssetId, CatalogLibrary};
use crate::world::interiors::builder::{
    attach_landmark_room_interior, collect_interior_prop_spawns,
};
use crate::world::interiors::{BuildingArchetype, ExclusionBox, InteriorSpec, generate_interior};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use godot::classes::{Material, Node3D};
use godot::prelude::*;

const ROOM_FLOOR_TOP_Y_M: f32 = 0.24;
const CULDESAC_STAGE_TOP_Y_M: f32 = 0.50;
const SKATE_BARRICADE_POST_SIZE_M: f32 = 0.42;
const SKATE_BARRICADE_POST_HEIGHT_M: f32 = 2.2;

/// Local origin of the `CulDeSacsPools` Perfection Contest stage deck on `TurnaroundApron`.
pub const CULDESAC_STAGE_LOCAL_M: [f32; 3] = [0.0, 0.14, -5.2];
/// Local resting top of the `CulDeSacsPools` velvet cloche pedestal (*"Specimen #0"*).
pub const CULDESAC_CLOCHE_LOCAL_M: [f32; 3] = [0.0, CULDESAC_STAGE_TOP_Y_M + 0.96, -5.2];
/// Local ground-mounted base of the `CulDeSacsPools` decibel meter stand.
pub const CULDESAC_DECIBEL_LOCAL_M: [f32; 3] = [-4.2, 0.14, -1.8];
/// Local staging position for the HOA President facing `+Z` on `TurnaroundApron`.
pub const CULDESAC_HOA_LOCAL_M: [f32; 3] = [2.2, 0.14, -2.1];
/// Local center of the `SuburbanSkatePark` halfpipe symmetry barricade gap outside `SkateDeck`.
pub const SKATE_PARK_BARRICADE_LOCAL_M: [f32; 3] = [0.0, 0.0, 13.6];
/// Clear opening width between `SkateBarricadePost_L` and `SkateBarricadePost_R` (meters).
pub const SKATE_PARK_BARRICADE_GAP_W_M: f32 = 6.4;
/// Local staging position for the Skate-Park Kid just behind the south approach.
pub const SKATE_PARK_KID_LOCAL_M: [f32; 3] = [-2.2, 0.24, 9.8];

/// Pure-Rust recessed swimming pool basin dimensions for `CulDeSacsPools`.
/// Keeps the outer `14.0 x 10.0 m` patio deck footprint and `0.28 m` deck walk height intact while
/// enclosing `PoolWater` strictly below a hollow `0.42 m` marble coping wall (`0.16 m` freeboard).
#[derive(Debug, Clone, Copy, PartialEq)]
struct CulDeSacPoolBasinSpec {
    center_xz_m: [f32; 2],
    outer_w_m: f32,
    outer_d_m: f32,
    inner_w_m: f32,
    inner_d_m: f32,
    deck_top_y_m: f32,
    coping_width_m: f32,
    coping_top_y_m: f32,
    floor_top_y_m: f32,
    water_top_y_m: f32,
}

const CULDESAC_POOL_SPEC: CulDeSacPoolBasinSpec = CulDeSacPoolBasinSpec {
    center_xz_m: [0.0, 19.0],
    outer_w_m: 14.0,
    outer_d_m: 10.0,
    inner_w_m: 10.4,
    inner_d_m: 6.4,
    deck_top_y_m: 0.28,
    coping_width_m: 0.36,
    coping_top_y_m: 0.42,
    floor_top_y_m: 0.06,
    water_top_y_m: 0.26,
};

fn build_culdesac_recessed_pool(
    root: &mut Gd<Node3D>,
    marble: &Gd<Material>,
    tile_liner: &Gd<Material>,
    pool_mat: &Gd<Material>,
) {
    let p = CULDESAC_POOL_SPEC;
    let [cx, cz] = p.center_xz_m;
    let coping_outer_w = p.inner_w_m + p.coping_width_m * 2.0;
    let coping_outer_d = p.inner_d_m + p.coping_width_m * 2.0;
    let apron_z_m = (p.outer_d_m - coping_outer_d) * 0.5;
    let apron_x_m = (p.outer_w_m - coping_outer_w) * 0.5;

    let mut deck = Node3D::new_alloc();
    deck.set_name("PoolDeck");
    deck.set_position(Vector3::new(cx, 0.0, cz));

    // Recessed tile basin floor inside the hollow coping cavity.
    add_box_part(
        &mut deck,
        "PoolFloor",
        Vector3::new(0.0, p.floor_top_y_m * 0.5, 0.0),
        Vector3::new(p.inner_w_m + 0.2, p.floor_top_y_m, p.inner_d_m + 0.2),
        Vector3::ZERO,
        tile_liner,
        false,
        true,
        VIS_RANGE_BUILDING_M,
    );

    // 4-sided marble patio deck aprons surrounding the coping curb (top y = 0.28 m).
    let deck_y = p.deck_top_y_m * 0.5;
    let z_apron_off = (coping_outer_d + apron_z_m) * 0.5;
    let x_apron_off = (coping_outer_w + apron_x_m) * 0.5;
    for (name, pos, size) in [
        (
            "DeckNorth",
            Vector3::new(0.0, deck_y, -z_apron_off),
            Vector3::new(p.outer_w_m, p.deck_top_y_m, apron_z_m),
        ),
        (
            "DeckSouth",
            Vector3::new(0.0, deck_y, z_apron_off),
            Vector3::new(p.outer_w_m, p.deck_top_y_m, apron_z_m),
        ),
        (
            "DeckWest",
            Vector3::new(-x_apron_off, deck_y, 0.0),
            Vector3::new(apron_x_m, p.deck_top_y_m, coping_outer_d),
        ),
        (
            "DeckEast",
            Vector3::new(x_apron_off, deck_y, 0.0),
            Vector3::new(apron_x_m, p.deck_top_y_m, coping_outer_d),
        ),
    ] {
        add_box_part(
            &mut deck,
            name,
            pos,
            size,
            Vector3::ZERO,
            marble,
            false,
            true,
            VIS_RANGE_BUILDING_M,
        );
    }

    // 4-sided raised hollow marble coping walls containing PoolWater (top y = 0.42 m).
    let coping_y = p.coping_top_y_m * 0.5;
    let coping_z_off = (p.inner_d_m + p.coping_width_m) * 0.5;
    let coping_x_off = (p.inner_w_m + p.coping_width_m) * 0.5;
    for (name, pos, size) in [
        (
            "CopingNorth",
            Vector3::new(0.0, coping_y, -coping_z_off),
            Vector3::new(coping_outer_w, p.coping_top_y_m, p.coping_width_m),
        ),
        (
            "CopingSouth",
            Vector3::new(0.0, coping_y, coping_z_off),
            Vector3::new(coping_outer_w, p.coping_top_y_m, p.coping_width_m),
        ),
        (
            "CopingWest",
            Vector3::new(-coping_x_off, coping_y, 0.0),
            Vector3::new(p.coping_width_m, p.coping_top_y_m, p.inner_d_m),
        ),
        (
            "CopingEast",
            Vector3::new(coping_x_off, coping_y, 0.0),
            Vector3::new(p.coping_width_m, p.coping_top_y_m, p.inner_d_m),
        ),
    ] {
        add_box_part(
            &mut deck,
            name,
            pos,
            size,
            Vector3::ZERO,
            marble,
            true,
            true,
            VIS_RANGE_BUILDING_M,
        );
    }
    root.add_child(&deck);

    // Water volume recessed cleanly inside the hollow cavity strictly below both coping & deck.
    let water_h = p.water_top_y_m - p.floor_top_y_m;
    add_box_part(
        root,
        "PoolWater",
        Vector3::new(cx, p.floor_top_y_m + water_h * 0.5, cz),
        Vector3::new(p.inner_w_m + 0.04, water_h, p.inner_d_m + 0.04),
        Vector3::ZERO,
        pool_mat,
        false,
        false,
        VIS_RANGE_INTERIOR_M,
    );
}

fn add_socket_marker(parent: &mut Gd<Node3D>, name: &str, local_pos: Vector3) {
    let mut marker = Node3D::new_alloc();
    marker.set_name(name);
    marker.set_position(local_pos);
    parent.add_child(&marker);
}

fn attach_culdesac_story_mounts(root: &mut Gd<Node3D>, mats: &MaterialPalette) {
    let marble = mat_ref(mats, MaterialKey::Marble);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
    let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
    let drywall_white = mat_ref(mats, MaterialKey::DrywallWhite);
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);

    // Perfection Contest stage deck mounted flush on TurnaroundApron (clear of walkways/props).
    let mut stage = Node3D::new_alloc();
    stage.set_name("PerfectionStageMount");
    stage.set_position(Vector3::new(
        CULDESAC_STAGE_LOCAL_M[0],
        CULDESAC_STAGE_LOCAL_M[1],
        CULDESAC_STAGE_LOCAL_M[2],
    ));
    let deck_h = CULDESAC_STAGE_TOP_Y_M - CULDESAC_STAGE_LOCAL_M[1];
    add_box_part(
        &mut stage,
        "StageDeck",
        Vector3::new(0.0, deck_h * 0.5, 0.0),
        Vector3::new(6.4, deck_h, 3.6),
        Vector3::ZERO,
        &marble,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
    add_box_part(
        &mut stage,
        "StageGoldTrim",
        Vector3::new(0.0, deck_h - 0.04, 0.0),
        Vector3::new(6.58, 0.08, 3.78),
        Vector3::ZERO,
        &gold,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    add_box_part(
        &mut stage,
        "StageFrontStep",
        Vector3::new(0.0, deck_h * 0.25, 2.2),
        Vector3::new(2.4, deck_h * 0.5, 0.8),
        Vector3::ZERO,
        &sidewalk,
        false,
        true,
        VIS_RANGE_BUILDING_M,
    );
    root.add_child(&stage);

    // Judge's scorecard table mount on the east side of the stage deck.
    let mut table = Node3D::new_alloc();
    table.set_name("ScorecardTableMount");
    table.set_position(Vector3::new(2.25, CULDESAC_STAGE_TOP_Y_M, -4.4));
    add_box_part(
        &mut table,
        "TableTop",
        Vector3::new(0.0, 0.78, 0.0),
        Vector3::new(1.4, 0.08, 0.76),
        Vector3::ZERO,
        &drywall_white,
        true,
        true,
        VIS_RANGE_DETAIL_M,
    );
    add_box_part(
        &mut table,
        "TableSkirt",
        Vector3::new(0.0, 0.37, 0.0),
        Vector3::new(1.26, 0.74, 0.64),
        Vector3::ZERO,
        &wood_dark,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    root.add_child(&table);

    // Velvet cloche pedestal socket ("Specimen #0") whose origin is the exact resting top.
    let mut cloche_socket = Node3D::new_alloc();
    cloche_socket.set_name("ClochePedestalSocket");
    cloche_socket.set_position(Vector3::new(
        CULDESAC_CLOCHE_LOCAL_M[0],
        CULDESAC_CLOCHE_LOCAL_M[1],
        CULDESAC_CLOCHE_LOCAL_M[2],
    ));
    let pedestal_h = CULDESAC_CLOCHE_LOCAL_M[1] - CULDESAC_STAGE_TOP_Y_M;
    add_box_part(
        &mut cloche_socket,
        "PedestalBase",
        Vector3::new(0.0, -pedestal_h + 0.09, 0.0),
        Vector3::new(1.06, 0.18, 1.06),
        Vector3::ZERO,
        &marble,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
    add_cyl_part(
        &mut cloche_socket,
        "PedestalColumn",
        Vector3::new(0.0, -pedestal_h * 0.5, 0.0),
        0.34,
        0.38,
        pedestal_h - 0.14,
        10,
        Vector3::ZERO,
        &drywall_white,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
    add_box_part(
        &mut cloche_socket,
        "PedestalCap",
        Vector3::new(0.0, -0.05, 0.0),
        Vector3::new(1.08, 0.10, 1.08),
        Vector3::ZERO,
        &gold,
        false,
        true,
        VIS_RANGE_DETAIL_M,
    );
    root.add_child(&cloche_socket);

    // Mirrored pink flamingo row sockets flanking the turnaround approach.
    add_socket_marker(root, "FlamingoRowSocket_L", Vector3::new(-5.6, 0.14, 0.8));
    add_socket_marker(root, "FlamingoRowSocket_R", Vector3::new(5.6, 0.14, 0.8));

    // Decibel meter base mount on the west front corner of the turnaround apron.
    let mut meter_mount = Node3D::new_alloc();
    meter_mount.set_name("DecibelMeterMount");
    meter_mount.set_position(Vector3::new(
        CULDESAC_DECIBEL_LOCAL_M[0],
        CULDESAC_DECIBEL_LOCAL_M[1],
        CULDESAC_DECIBEL_LOCAL_M[2],
    ));
    add_cyl_part(
        &mut meter_mount,
        "DecibelPad",
        Vector3::new(0.0, 0.04, 0.0),
        0.48,
        0.52,
        0.08,
        10,
        Vector3::ZERO,
        &steel_dark,
        false,
        false,
        VIS_RANGE_DETAIL_M,
    );
    root.add_child(&meter_mount);
}

fn attach_skate_park_story_mounts(root: &mut Gd<Node3D>, mats: &MaterialPalette) {
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    let half_gap = SKATE_PARK_BARRICADE_GAP_W_M * 0.5;
    let bar_z = SKATE_PARK_BARRICADE_LOCAL_M[2];

    for (name, px) in [("SkateBarricadePost_L", -half_gap), ("SkateBarricadePost_R", half_gap)] {
        add_box_part(
            root,
            name,
            Vector3::new(px, SKATE_BARRICADE_POST_HEIGHT_M * 0.5, bar_z),
            Vector3::new(
                SKATE_BARRICADE_POST_SIZE_M,
                SKATE_BARRICADE_POST_HEIGHT_M,
                SKATE_BARRICADE_POST_SIZE_M,
            ),
            Vector3::ZERO,
            &steel_dark,
            true,
            true,
            VIS_RANGE_BUILDING_M,
        );
        add_box_part(
            root,
            &format!("{name}Cap"),
            Vector3::new(px, SKATE_BARRICADE_POST_HEIGHT_M + 0.06, bar_z),
            Vector3::new(
                SKATE_BARRICADE_POST_SIZE_M + 0.10,
                0.12,
                SKATE_BARRICADE_POST_SIZE_M + 0.10,
            ),
            Vector3::ZERO,
            &gold,
            false,
            false,
            VIS_RANGE_DETAIL_M,
        );
    }
}

fn pump_house_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::PumpHouse,
        7.6,
        3.6 - ROOM_FLOOR_TOP_Y_M,
        6.8,
        0.35,
        2.2,
        2.5,
        true,
        0x4C4D_000D,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, 0.0],
        [2.6, 2.2, 2.6],
    )])
}

fn suburban_house_interior_spec(seed: u64, with_center_hoard: bool) -> InteriorSpec {
    let mut spec = InteriorSpec::new(
        BuildingArchetype::SuburbanHouse,
        10.0,
        4.2 - ROOM_FLOOR_TOP_Y_M,
        8.5,
        0.35,
        2.6,
        2.8,
        true,
        seed,
    );
    if with_center_hoard {
        spec = spec.with_exclusions(vec![ExclusionBox::from_center_size(
            [0.0, 0.9, 0.0],
            [2.4, 2.2, 2.4],
        )]);
    }
    spec
}

fn strip_shop_interior_spec(
    archetype: BuildingArchetype,
    seed: u64,
    exclusions: Vec<ExclusionBox>,
) -> InteriorSpec {
    InteriorSpec::new(
        archetype,
        13.5,
        5.2 - ROOM_FLOOR_TOP_Y_M,
        11.5,
        0.35,
        4.2,
        3.2,
        true,
        seed,
    )
    .with_exclusions(exclusions)
}

pub fn build_suburban_static(
    id: LandmarkId,
    mats: &MaterialPalette,
    _mesh_cache: &MeshCache,
    catalog: &CatalogLibrary,
) -> Result<Gd<Node3D>, String> {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("LM_{id:?}"));

    let spec = id.spec();
    let hoard_local = Vector3::new(spec.hoard_offset[0], spec.hoard_offset[1], spec.hoard_offset[2]);

    match id {
        LandmarkId::WaterTower => {
            let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
            let pastel_blue = mat_ref(mats, MaterialKey::PastelBlue);
            for (name, lx, lz) in [
                ("TowerLeg_NW", -3.6, -3.6),
                ("TowerLeg_NE", 3.6, -3.6),
                ("TowerLeg_SW", -3.6, 3.6),
                ("TowerLeg_SE", 3.6, 3.6),
            ] {
                add_box_part(
                    &mut root,
                    name,
                    Vector3::new(lx, 9.5, lz),
                    Vector3::new(0.7, 19.0, 0.7),
                    Vector3::ZERO,
                    &steel_dark,
                    true,
                    true,
                    0.0,
                );
            }
            add_cyl_part(
                &mut root,
                "WaterTank",
                Vector3::new(0.0, 22.0, 0.0),
                5.6,
                5.6,
                9.5,
                16,
                Vector3::ZERO,
                &pastel_blue,
                true,
                true,
                0.0,
            );
            add_cyl_part(
                &mut root,
                "TankRoofCone",
                Vector3::new(0.0, 28.5, 0.0),
                0.2,
                6.2,
                3.6,
                16,
                Vector3::ZERO,
                &steel_dark,
                true,
                false,
                0.0,
            );
            let pump_origin = Vector3::new(10.0, 0.0, -5.0);
            let mut pump_house = add_enterable_room(
                &mut root,
                "PumpHouse",
                pump_origin,
                0.0,
                7.6,
                3.6,
                6.8,
                0.35,
                2.2,
                2.5,
                MaterialKey::Brick,
                MaterialKey::Stone,
                MaterialKey::RoofSlate,
                MaterialKey::VentMetal,
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut pump_house,
                pump_origin,
                0.0,
                "Interior",
                "PumpHouseObjects",
                &pump_house_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            add_geyser_pad(&mut root, "TowerGeyser", Vector3::new(0.0, 0.2, 6.0), 2.0, catalog)?;
        }
        LandmarkId::CulDeSacsPools => {
            let asphalt = mat_ref(mats, MaterialKey::Asphalt);
            let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
            let marble = mat_ref(mats, MaterialKey::Marble);
            let pool_mat: Gd<Material> = mats.water_pool.clone().upcast();
            add_cyl_part(
                &mut root,
                "TurnaroundCurbApron",
                Vector3::new(0.0, 0.055, 0.0),
                14.35,
                14.55,
                0.11,
                24,
                Vector3::ZERO,
                &sidewalk,
                false,
                false,
                VIS_RANGE_BUILDING_M,
            );
            add_cyl_part(
                &mut root,
                "TurnaroundApron",
                Vector3::new(0.0, 0.07, 0.0),
                13.5,
                13.5,
                0.14,
                24,
                Vector3::ZERO,
                &asphalt,
                false,
                false,
                VIS_RANGE_BUILDING_M,
            );
            let houses = [
                ("HouseYellow", "WalkwayYellow", Vector3::new(-19.0, 0.0, -14.0), 0.65_f32, CatalogAssetId::SuburbanHouseYellow),
                ("HouseBlue", "WalkwayBlue", Vector3::new(19.0, 0.0, -14.0), -0.65_f32, CatalogAssetId::SuburbanHouseBlue),
                ("HouseMint", "WalkwayMint", Vector3::new(0.0, 0.0, -24.0), 0.0_f32, CatalogAssetId::SuburbanHouseMint),
            ];
            let mut planter_idx = 0usize;
            for (i, (name, walk_name, hpos, hyaw, asset_id)) in houses.into_iter().enumerate() {
                let walk_center = local_to_world(hpos, hyaw, Vector3::new(0.0, 0.06, 7.9));
                add_box_part(
                    &mut root,
                    walk_name,
                    walk_center,
                    Vector3::new(2.4, 0.12, 5.4),
                    Vector3::new(0.0, hyaw, 0.0),
                    &sidewalk,
                    false,
                    false,
                    VIS_RANGE_BUILDING_M,
                );
                place_with_companions(
                    &mut root,
                    catalog,
                    asset_id,
                    name,
                    hpos,
                    hyaw,
                    1.0,
                    SUBURBAN_HOUSE_COMPANIONS,
                )?;

                let mailbox_pos = local_to_world(hpos, hyaw, Vector3::new(2.05, 0.0, 7.6));
                let mailbox = catalog.instantiate_at(
                    CatalogAssetId::MailboxPost,
                    &format!("Mailbox_{:02}", i + 1),
                    mailbox_pos,
                    Vector3::new(0.0, hyaw, 0.0),
                    Vector3::ONE,
                )?;
                root.add_child(&mailbox);

                for side_x in [-2.65_f32, 2.65_f32] {
                    planter_idx += 1;
                    let planter_pos = local_to_world(hpos, hyaw, Vector3::new(side_x, 0.0, 5.20));
                    let planter = catalog.instantiate_at(
                        CatalogAssetId::FlowerPlanter,
                        &format!("FlowerPlanter_{planter_idx:02}"),
                        planter_pos,
                        Vector3::new(0.0, hyaw, 0.0),
                        Vector3::ONE,
                    )?;
                    root.add_child(&planter);
                }
            }

            for (i, (lx, lz)) in [
                (-11.2_f32, 7.6_f32),
                (11.2, 7.6),
                (-9.5, -10.8),
                (9.5, -10.8),
            ]
            .into_iter()
            .enumerate()
            {
                let lamp = catalog.instantiate_at(
                    CatalogAssetId::StreetLamp,
                    &format!("StreetLamp_{:02}", i + 1),
                    Vector3::new(lx, 0.11, lz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&lamp);
            }

            let pool_liner = mat_ref(mats, MaterialKey::BathroomTile);
            build_culdesac_recessed_pool(&mut root, &marble, &pool_liner, &pool_mat);
            add_trampoline_pad(
                &mut root,
                "BackyardTrampoline",
                Vector3::new(-12.0, 0.1, 16.0),
                2.6,
                catalog,
            )?;
            add_geyser_pad(&mut root, "GrillGeyser", Vector3::new(12.0, 0.2, 16.0), 0.9, catalog)?;
            attach_culdesac_story_mounts(&mut root, mats);
        }
        LandmarkId::StripMall => {
            for (name, sx, asset_id) in [
                ("ShopBlue", -15.0, CatalogAssetId::StripShopBlue),
                ("ShopYellow", 0.0, CatalogAssetId::StripShopYellow),
                ("ShopCoral", 15.0, CatalogAssetId::StripShopCoral),
            ] {
                place_with_companions(
                    &mut root,
                    catalog,
                    asset_id,
                    name,
                    Vector3::new(sx, 0.0, -8.0),
                    0.0,
                    1.0,
                    STRIP_SHOP_COMPANIONS,
                )?;
            }
            let cobble = mat_ref(mats, MaterialKey::Cobble);
            let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
            add_box_part(
                &mut root,
                "ParkingLot",
                Vector3::new(0.0, 0.06, 7.5),
                Vector3::new(48.0, 0.12, 19.0),
                Vector3::ZERO,
                &cobble,
                false,
                true,
                VIS_RANGE_BUILDING_M,
            );
            for (cname, cpos, csize) in [
                ("PlazaCurbSouth", Vector3::new(0.0, 0.08, 17.2), Vector3::new(48.8, 0.16, 0.55)),
                ("PlazaCurbWest", Vector3::new(-24.2, 0.08, 7.5), Vector3::new(0.55, 0.16, 19.6)),
                ("PlazaCurbEast", Vector3::new(24.2, 0.08, 7.5), Vector3::new(0.55, 0.16, 19.6)),
            ] {
                add_box_part(
                    &mut root,
                    cname,
                    cpos,
                    csize,
                    Vector3::ZERO,
                    &sidewalk,
                    false,
                    false,
                    VIS_RANGE_BUILDING_M,
                );
            }

            // Pastel-mint kiosk stall tucked warmly beside the center cafe shop (Image 2).
            place_with_companions(
                &mut root,
                catalog,
                CatalogAssetId::MarketStall,
                "CafeKioskStall",
                Vector3::new(-7.5, 0.12, 0.55),
                0.22,
                1.0,
                MARKET_STALL_RECIPE,
            )?;

            for (i, (px, pz, pyaw)) in [
                (-19.6_f32, -1.2_f32, 0.0_f32),
                (-10.8, -1.2, 0.0),
                (6.8, -1.2, 0.0),
                (19.6, -1.2, 0.0),
                (-21.5, 10.0, 1.57),
                (21.5, 10.0, 1.57),
            ]
            .into_iter()
            .enumerate()
            {
                let planter = catalog.instantiate_at(
                    CatalogAssetId::FlowerPlanter,
                    &format!("PlazaPlanter_{:02}", i + 1),
                    Vector3::new(px, 0.12, pz),
                    Vector3::new(0.0, pyaw, 0.0),
                    Vector3::ONE,
                )?;
                root.add_child(&planter);
            }
            for (i, (tx, tz, tyaw)) in [
                (11.6_f32, 5.2_f32, 0.3_f32),
                (16.8, 6.4, -0.25),
                (-14.6, 8.8, 0.15),
            ]
            .into_iter()
            .enumerate()
            {
                place_with_companions(
                    &mut root,
                    catalog,
                    CatalogAssetId::CafeBistroTable,
                    &format!("CafeTable_{:02}", i + 1),
                    Vector3::new(tx, 0.12, tz),
                    tyaw,
                    1.0,
                    OUTDOOR_CAFE_TABLE_RECIPE,
                )?;
            }
            for (i, (lx, lz)) in [
                (-21.5_f32, 1.5_f32),
                (21.5, 1.5),
                (-21.5, 15.2),
                (21.5, 15.2),
            ]
            .into_iter()
            .enumerate()
            {
                let lamp = catalog.instantiate_at(
                    CatalogAssetId::StreetLamp,
                    &format!("PlazaLamp_{:02}", i + 1),
                    Vector3::new(lx, 0.12, lz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&lamp);
            }
        }
        LandmarkId::SuburbanSkatePark => {
            let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
            let cream_wall = mat_ref(mats, MaterialKey::CreamWall);
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            let pastel_blue = mat_ref(mats, MaterialKey::PastelBlue);
            add_box_part(
                &mut root,
                "SkateDeck",
                Vector3::new(0.0, 0.12, 0.0),
                Vector3::new(34.0, 0.24, 26.0),
                Vector3::ZERO,
                &sidewalk,
                false,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_ramp_part(
                &mut root,
                "HalfpipeWestRamp",
                Vector3::new(-4.5, 0.24, -2.0),
                Vector3::new(-12.5, 3.0, -2.0),
                10.0,
                &pastel_blue,
                VIS_RANGE_BUILDING_M,
            );
            add_ramp_part(
                &mut root,
                "HalfpipeEastRamp",
                Vector3::new(4.5, 0.24, -2.0),
                Vector3::new(12.5, 3.0, -2.0),
                10.0,
                &pastel_blue,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "HalfpipeWestDeck",
                Vector3::new(-14.2, 1.5, -2.0),
                Vector3::new(3.4, 3.0, 10.0),
                Vector3::ZERO,
                &cream_wall,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "HalfpipeEastDeck",
                Vector3::new(14.2, 1.5, -2.0),
                Vector3::new(3.4, 3.0, 10.0),
                Vector3::ZERO,
                &cream_wall,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            for (cname, cx) in [("HalfpipeWestCoping", -12.5_f32), ("HalfpipeEastCoping", 12.5_f32)] {
                add_box_part(
                    &mut root,
                    cname,
                    Vector3::new(cx, 3.04, -2.0),
                    Vector3::new(0.28, 0.16, 10.1),
                    Vector3::ZERO,
                    &wood_dark,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
            }
            add_ramp_part(
                &mut root,
                "FunboxRampNorth",
                Vector3::new(0.0, 0.24, 7.0),
                Vector3::new(0.0, 1.35, 3.2),
                4.2,
                &wood_plank,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "FunboxTop",
                Vector3::new(0.0, 0.79, 1.2),
                Vector3::new(4.2, 1.1, 4.0),
                Vector3::ZERO,
                &wood_plank,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            for (i, bx) in [-9.0_f32, 9.0].into_iter().enumerate() {
                let bench = catalog.instantiate_at(
                    CatalogAssetId::SkateBench,
                    &format!("SkateBench_{:02}", i + 1),
                    Vector3::new(bx, 0.24, 9.5),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&bench);
            }
            for (i, lx) in [-15.5_f32, 15.5_f32].into_iter().enumerate() {
                let lamp = catalog.instantiate_at(
                    CatalogAssetId::StreetLamp,
                    &format!("ParkLamp_{:02}", i + 1),
                    Vector3::new(lx, 0.24, -11.5),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&lamp);
            }
            add_geyser_pad(&mut root, "SplashPad", Vector3::new(0.0, 0.2, -9.5), 2.2, catalog)?;
            attach_skate_park_story_mounts(&mut root, mats);
        }
        LandmarkId::FoodTruckPlaza => {
            let stone = mat_ref(mats, MaterialKey::Stone);
            add_box_part(
                &mut root,
                "FoodCourtPlaza",
                Vector3::new(0.0, 0.1, 0.0),
                Vector3::new(32.0, 0.2, 26.0),
                Vector3::ZERO,
                &stone,
                false,
                true,
                VIS_RANGE_BUILDING_M,
            );
            for (i, (fx, fz, fyaw)) in [
                (-9.5_f32, -6.5_f32, 0.35_f32),
                (0.0, -8.0, 0.0),
                (9.5, -6.5, -0.35),
            ]
            .into_iter()
            .enumerate()
            {
                let truck = catalog.instantiate_at(
                    CatalogAssetId::FoodTruck,
                    &format!("FoodTruck_{:02}", i + 1),
                    Vector3::new(fx, 0.2, fz),
                    Vector3::new(0.0, fyaw, 0.0),
                    Vector3::ONE,
                )?;
                root.add_child(&truck);
            }
            for (i, (tx, tz)) in [(-7.5_f32, 5.5_f32), (0.0, 7.0), (7.5, 5.5)]
                .into_iter()
                .enumerate()
            {
                let table = catalog.instantiate_at(
                    CatalogAssetId::PicnicTable,
                    &format!("PicnicTable_{:02}", i + 1),
                    Vector3::new(tx, 0.2, tz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&table);
            }
            for (name, px, pz) in [
                ("LightPole_NW", -13.0_f32, -10.5_f32),
                ("LightPole_NE", 13.0, -10.5),
                ("LightPole_SW", -13.0, 10.5),
                ("LightPole_SE", 13.0, 10.5),
            ] {
                let pole = catalog.instantiate_at(
                    CatalogAssetId::PlazaLightPole,
                    name,
                    Vector3::new(px, 0.20, pz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&pole);
            }
            add_geyser_pad(&mut root, "SodaGeyserPad", Vector3::new(0.0, 0.2, 0.5), 1.6, catalog)?;
        }
        _ => {}
    }

    build_hoard_den_node(&mut root, hoard_local, catalog)?;
    Ok(root)
}

pub fn collect_suburban_spawns(
    id: LandmarkId,
    origin: Vector3,
    yaw: f32,
) -> LandmarkGameplaySpawns {
    let mut props = Vec::new();
    let mut npcs = Vec::new();
    let mut gags = Vec::new();
    let spinners = Vec::new();

    let spec = id.spec();
    let hoard_local = Vector3::new(spec.hoard_offset[0], spec.hoard_offset[1], spec.hoard_offset[2]);
    let wpos = |l: Vector3| local_to_world(origin, yaw, l);

    match id {
        LandmarkId::WaterTower => {
            gags.push(GagTrigger {
                kind: GagKind::Geyser,
                pos: wpos(Vector3::new(0.0, 0.6, 6.0)),
                dir: Vector3::UP,
                radius: 3.2,
                power: 34.0,
                label: "WATER TOWER GEYSER!",
                landmark: id,
            });
            props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(-5.0, 0.8, 5.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(5.0, 0.8, 5.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(-3.2, 0.4, 8.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(3.2, 0.4, 8.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(7.5, 0.6, 1.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::SoccerBall, pos: wpos(Vector3::new(-6.8, 0.6, 9.5)), yaw, scale: 1.15, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(10.0, 0.55, 0.2)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&pump_house_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(10.0, 0.0, -5.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(10.0, 0.24, -3.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.08, 12.2)), yaw + 0.4, id));
            npcs.push(NpcSpawn::new(NpcRole::Skater, wpos(Vector3::new(0.0, 0.2, 12.5)), yaw - 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(-8.5, 0.08, 0.0)), yaw + 0.8, id));
        }
        LandmarkId::CulDeSacsPools => {
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(-12.0, 0.6, 16.0)),
                dir: local_dir_to_world(yaw, Vector3::new(0.3, 1.0, 0.0)),
                radius: 3.0,
                power: 26.0,
                label: "BACKYARD TRAMPOLINE!",
                landmark: id,
            });
            gags.push(GagTrigger {
                kind: GagKind::Geyser,
                pos: wpos(Vector3::new(12.0, 0.6, 16.0)),
                dir: Vector3::UP,
                radius: 2.8,
                power: 24.0,
                label: "BBQ PROPANE BLAST!",
                landmark: id,
            });
            for (bx, bz) in [(-2.0, 19.0), (2.0, 18.0), (0.0, 6.0)] {
                props.push(PropSpawn { kind: PropKind::BeachBall, pos: wpos(Vector3::new(bx, 1.2, bz)), yaw, scale: 1.25, landmark: id });
            }
            for i in 0..6 {
                props.push(PropSpawn {
                    kind: PropKind::RedSoloCupProp,
                    pos: wpos(Vector3::new(9.5 + (i % 3) as f32 * 0.55, 0.6 + (i / 3) as f32 * 0.5, 13.5)),
                    yaw,
                    scale: 1.1,
                    landmark: id,
                });
            }
            props.push(PropSpawn { kind: PropKind::GrillProp, pos: wpos(Vector3::new(12.0, 0.8, 15.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(-4.0, 0.6, -4.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(8.2, 0.55, 11.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::SoccerBall, pos: wpos(Vector3::new(-6.5, 0.6, 7.2)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(14.5, 0.6, 10.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Skateboard, pos: wpos(Vector3::new(-9.0, 0.45, 2.5)), yaw: yaw + 0.6, scale: 1.0, landmark: id });
            for (hx, hz, hyaw, seed, with_hoard) in [
                (-19.0_f32, -14.0_f32, 0.65_f32, 0x5052_0101_u64, true),
                (19.0, -14.0, -0.65, 0x5052_0102, false),
                (0.0, -24.0, 0.0, 0x5052_0103, false),
            ] {
                let house_spec = suburban_house_interior_spec(seed, with_hoard);
                props.extend(collect_interior_prop_spawns(
                    &generate_interior(&house_spec),
                    id,
                    origin,
                    yaw,
                    Vector3::new(hx, 0.0, hz),
                    ROOM_FLOOR_TOP_Y_M,
                    hyaw,
                ));
            }
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, -24.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(-19.0, 0.24, -14.0)), yaw + 0.65, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(8.0, 0.14, 4.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-6.2, 0.28, 14.8)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(10.8, 0.2, 16.5)), yaw - 1.2, id));
            npcs.push(NpcSpawn::new(NpcRole::Skater, wpos(Vector3::new(-4.0, 0.2, 2.0)), yaw + 0.7, id));
        }
        LandmarkId::StripMall => {
            for (cx, cz) in [(-15.0, 4.0), (-12.0, 5.5), (-15.0, -6.0), (0.0, 4.5)] {
                props.push(PropSpawn { kind: PropKind::ShoppingCart, pos: wpos(Vector3::new(cx, 0.9, cz)), yaw, scale: 1.0, landmark: id });
            }
            for stack in [-18.0_f32, -13.0, -2.0, 2.0, 14.0] {
                for lv in 0..3 {
                    props.push(PropSpawn {
                        kind: PropKind::CanStack,
                        pos: wpos(Vector3::new(stack, 0.65 + lv as f32 * 0.72, -7.5)),
                        yaw,
                        scale: 1.0,
                        landmark: id,
                    });
                }
            }
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-19.5, 0.6, 2.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(19.5, 0.6, 2.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(-5.0, 0.4, 12.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(6.0, 0.5, 3.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(10.5, 0.5, 3.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-8.5, 0.5, 6.2)), yaw, scale: 1.0, landmark: id });
            let shop_specs = [
                (
                    -15.0_f32,
                    strip_shop_interior_spec(
                        BuildingArchetype::StripShopGrocery,
                        0x5052_0201,
                        vec![
                            ExclusionBox::from_center_size([-3.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                            ExclusionBox::from_center_size([2.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                            ExclusionBox::from_center_size([0.0, 0.9, 2.0], [1.6, 1.8, 1.8]),
                        ],
                    ),
                ),
                (
                    0.0,
                    strip_shop_interior_spec(
                        BuildingArchetype::StripShopCafe,
                        0x5052_0202,
                        vec![
                            ExclusionBox::from_center_size([-2.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                            ExclusionBox::from_center_size([2.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                        ],
                    ),
                ),
                (
                    15.0,
                    strip_shop_interior_spec(
                        BuildingArchetype::StripShopBoutique,
                        0x5052_0203,
                        vec![
                            ExclusionBox::from_center_size([0.5, 0.9, -2.0], [2.6, 2.2, 2.6]),
                            ExclusionBox::from_center_size([-1.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                        ],
                    ),
                ),
            ];
            for (sx, shop_spec) in shop_specs {
                props.extend(collect_interior_prop_spawns(
                    &generate_interior(&shop_spec),
                    id,
                    origin,
                    yaw,
                    Vector3::new(sx, 0.0, -8.0),
                    ROOM_FLOOR_TOP_Y_M,
                    0.0,
                ));
            }
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(-15.0, 0.24, -5.8)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, -5.8)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(15.0, 0.24, -5.8)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.12, 1.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(-12.0, 0.12, 9.5)), yaw + 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::Jog, wpos(Vector3::new(11.0, 0.2, 12.0)), yaw - 0.6, id));
        }
        LandmarkId::SuburbanSkatePark => {
            gags.push(GagTrigger {
                kind: GagKind::Geyser,
                pos: wpos(Vector3::new(0.0, 0.6, -9.5)),
                dir: Vector3::UP,
                radius: 3.4,
                power: 28.0,
                label: "SPLASH PAD GEYSER!",
                landmark: id,
            });
            for (sx, sz) in [(-5.5, 2.5), (5.5, 2.5), (0.0, 5.5), (-3.0, -5.0)] {
                props.push(PropSpawn { kind: PropKind::Skateboard, pos: wpos(Vector3::new(sx, 0.45, sz)), yaw: yaw + 0.5, scale: 1.15, landmark: id });
            }
            for (cx, cz) in [(-7.0, 6.0), (7.0, 6.0), (-4.0, -8.5), (4.0, -8.5)] {
                props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(cx, 0.4, cz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::SoccerBall, pos: wpos(Vector3::new(2.5, 0.6, 8.5)), yaw, scale: 1.15, landmark: id });
            props.push(PropSpawn { kind: PropKind::BeachBall, pos: wpos(Vector3::new(-2.0, 0.8, -8.5)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-12.5, 0.6, 9.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(12.5, 0.6, 9.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(9.0, 0.72, 9.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::RedSoloCupProp, pos: wpos(Vector3::new(-9.0, 0.72, 9.5)), yaw, scale: 1.1, landmark: id });
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::BuildingRoam, wpos(Vector3::new(-14.0, 0.24, 11.0)), yaw + 1.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::BuildingRoam, wpos(Vector3::new(14.0, 0.24, 5.8)), yaw - 1.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::Hangout, wpos(Vector3::new(0.0, 0.25, 9.5)), yaw, id));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(-9.0, 0.25, 11.5)), yaw + 0.4, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(8.5, 0.24, -9.5)), yaw - 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, 11.2)), yaw, id));
        }
        LandmarkId::FoodTruckPlaza => {
            gags.push(GagTrigger {
                kind: GagKind::Geyser,
                pos: wpos(Vector3::new(0.0, 0.6, 0.5)),
                dir: Vector3::UP,
                radius: 3.1,
                power: 26.0,
                label: "SODA FOUNTAIN GEYSER!",
                landmark: id,
            });
            for (px, pz) in [(-7.5, 5.5), (0.0, 7.0), (7.5, 5.5)] {
                props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(px - 0.6, 1.35, pz)), yaw, scale: 1.0, landmark: id });
                props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(px + 0.6, 1.3, pz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(-4.5, 0.6, -2.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(4.5, 0.6, -2.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(0.0, 1.35, 7.8)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::RedSoloCupProp, pos: wpos(Vector3::new(6.8, 1.3, 6.2)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-12.5, 0.6, 2.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(12.5, 0.6, 2.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(-12.5, 0.4, 9.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(12.5, 0.4, 9.5)), yaw, scale: 1.0, landmark: id });
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(-8.5, 0.25, -1.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(8.5, 0.25, -1.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.5, 0.20, -2.8)), yaw + 0.3, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(4.5, 0.20, -2.8)), yaw - 0.3, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.20, 11.0)), yaw, id));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(-10.5, 0.25, 8.5)), yaw + 0.7, id));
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
    fn culdesac_pool_water_sits_strictly_recessed_inside_hollow_coping_rim() {
        let p = CULDESAC_POOL_SPEC;
        let coping_outer_w = p.inner_w_m + p.coping_width_m * 2.0;
        let coping_outer_d = p.inner_d_m + p.coping_width_m * 2.0;
        assert!(coping_outer_w < p.outer_w_m, "coping exceeds deck width");
        assert!(coping_outer_d < p.outer_d_m, "coping exceeds deck depth");
        assert!(
            p.water_top_y_m > p.floor_top_y_m + 0.15,
            "pool water depth too shallow"
        );
        assert!(
            p.coping_top_y_m - p.water_top_y_m >= 0.14,
            "pool water ({:.2}m) must sit >= 0.14 m below coping top ({:.2}m)",
            p.water_top_y_m,
            p.coping_top_y_m
        );
        assert!(
            p.water_top_y_m < p.deck_top_y_m,
            "pool water ({:.2}m) must sit below surrounding patio deck ({:.2}m)",
            p.water_top_y_m,
            p.deck_top_y_m
        );
        // Tourist NPC stands on the NW deck apron at (-6.2, 0.28, 14.8) strictly outside coping curb.
        let nx = (-6.2_f32 - p.center_xz_m[0]).abs();
        let nz = (14.8_f32 - p.center_xz_m[1]).abs();
        assert!(
            nx <= p.outer_w_m * 0.5 && nz <= p.outer_d_m * 0.5,
            "deck apron must support NW tourist"
        );
        assert!(
            nx > coping_outer_w * 0.5 || nz > coping_outer_d * 0.5,
            "NW tourist must stand outside raised coping curb"
        );
    }
}
