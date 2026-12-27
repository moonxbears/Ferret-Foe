//! Rural (T2) hero landmark builders: Red Barn, Apple Orchard, Ranch, River Kayak, Covered Bridge, and Country Fairground.

use crate::world::baker::{attach_mesh_buffer_part, push_cw_quad};
use crate::world::builders::{
    GagKind, GagTrigger, HoardDenInfo, LandmarkGameplaySpawns, NpcActivity, NpcRole, NpcSpawn,
    PropKind, PropSpawn, SpinnerSpec, VIS_RANGE_BUILDING_M, VIS_RANGE_DETAIL_M,
    VIS_RANGE_INTERIOR_M, add_box_part, add_cached_mesh, add_cyl_part, add_enterable_room,
    add_fence_line, add_ramp_part, add_trampoline_pad, add_tree_part,
    attach_landmark_room_interior, build_hoard_den_node, local_dir_to_world, local_to_world,
    mat_ref,
};
use crate::world::catalog::{CatalogAssetId, CatalogLibrary, CatalogPlacement};
use crate::world::interiors::builder::collect_interior_prop_spawns;
use crate::world::interiors::{BuildingArchetype, ExclusionBox, InteriorSpec, generate_interior};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::{DEFAULT_CYL_SEGS, MeshBuffer};
use crate::world::mesh_cache::MeshCache;
use godot::classes::{Material, Node3D};
use godot::prelude::*;
use std::f32::consts::FRAC_PI_2;

const ROOM_FLOOR_TOP_Y_M: f32 = 0.24;
const HAYLOFT_FLOOR_TOP_Y_M: f32 = 4.975;
const HAY_BALE_STANDARD_HEIGHT_M: f32 = 0.94;
const COVERED_BRIDGE_DECK_W_M: f32 = 10.5;
const COVERED_BRIDGE_DECK_Y_M: f32 = 1.8;
const COVERED_BRIDGE_DECK_THICK_M: f32 = 0.7;
const COVERED_BRIDGE_DECK_TOP_Y_M: f32 =
    COVERED_BRIDGE_DECK_Y_M + COVERED_BRIDGE_DECK_THICK_M * 0.5;
const COVERED_BRIDGE_DECK_BOT_Y_M: f32 =
    COVERED_BRIDGE_DECK_Y_M - COVERED_BRIDGE_DECK_THICK_M * 0.5;
const COVERED_BRIDGE_DECK_HALF_LEN_M: f32 = 18.0;
const COVERED_BRIDGE_RAMP_OUTER_M: f32 = 36.0;
const COVERED_BRIDGE_RAMP_FOOT_TOP_Y_M: f32 = 0.10;
const COVERED_BRIDGE_RAMP_HALF_THICK_M: f32 = 0.15;
const COVERED_BRIDGE_PIER_BOTTOM_Y_M: f32 = -6.0;
const COVERED_BRIDGE_PIER_DEPTH_M: f32 = 4.0;
const COVERED_BRIDGE_WINGWALL_WIDTH_M: f32 = COVERED_BRIDGE_DECK_W_M - 0.10;
const COVERED_BRIDGE_WINGWALL_INNER_Z_M: f32 = COVERED_BRIDGE_DECK_HALF_LEN_M - 0.05;
const COVERED_BRIDGE_WINGWALL_UV_TILE_M: f32 = 3.5;

/// Build a watertight CW dressed-stone wingwall wedge prism filling directly under one
/// `CoveredBridge` approach ramp from its plank centerline down to `COVERED_BRIDGE_PIER_BOTTOM_Y_M`.
fn covered_bridge_ramp_wingwall_buffer(sign: f32) -> MeshBuffer {
    let ramp_foot_cy = COVERED_BRIDGE_RAMP_FOOT_TOP_Y_M - COVERED_BRIDGE_RAMP_HALF_THICK_M;
    let ramp_top_cy = COVERED_BRIDGE_DECK_TOP_Y_M - COVERED_BRIDGE_RAMP_HALF_THICK_M;
    let inner_z = sign * COVERED_BRIDGE_WINGWALL_INNER_Z_M;
    let outer_z = sign * COVERED_BRIDGE_RAMP_OUTER_M;
    let (z0, top_z0, z1, top_z1) = if inner_z < outer_z {
        (inner_z, ramp_top_cy, outer_z, ramp_foot_cy)
    } else {
        (outer_z, ramp_foot_cy, inner_z, ramp_top_cy)
    };
    let hw = COVERED_BRIDGE_WINGWALL_WIDTH_M * 0.5;
    let bot = COVERED_BRIDGE_PIER_BOTTOM_Y_M;
    let uv = |u: f32, v: f32| {
        [
            u / COVERED_BRIDGE_WINGWALL_UV_TILE_M,
            v / COVERED_BRIDGE_WINGWALL_UV_TILE_M,
        ]
    };

    let b_w0 = [-hw, bot, z0];
    let b_e0 = [hw, bot, z0];
    let b_w1 = [-hw, bot, z1];
    let b_e1 = [hw, bot, z1];
    let t_w0 = [-hw, top_z0, z0];
    let t_e0 = [hw, top_z0, z0];
    let t_w1 = [-hw, top_z1, z1];
    let t_e1 = [hw, top_z1, z1];

    let mut buf = MeshBuffer::new();
    // Top sloped face tucked squarely along the ramp slab centerline.
    push_cw_quad(&mut buf, t_w0, t_e0, t_e1, t_w1, uv(t_w0[0], t_w0[2]), uv(t_e0[0], t_e0[2]), uv(t_e1[0], t_e1[2]), uv(t_w1[0], t_w1[2]), [0.0, 1.0, 0.0]);
    // Bottom foundation face anchored into the riverbed and shore bank.
    push_cw_quad(&mut buf, b_w0, b_w1, b_e1, b_e0, uv(b_w0[0], b_w0[2]), uv(b_w1[0], b_w1[2]), uv(b_e1[0], b_e1[2]), uv(b_e0[0], b_e0[2]), [0.0, -1.0, 0.0]);
    // West (-X) and east (+X) masonry cheek walls.
    push_cw_quad(&mut buf, b_w0, t_w0, t_w1, b_w1, uv(b_w0[2], b_w0[1]), uv(t_w0[2], t_w0[1]), uv(t_w1[2], t_w1[1]), uv(b_w1[2], b_w1[1]), [-1.0, 0.0, 0.0]);
    push_cw_quad(&mut buf, b_e0, b_e1, t_e1, t_e0, uv(b_e0[2], b_e0[1]), uv(b_e1[2], b_e1[1]), uv(t_e1[2], t_e1[1]), uv(t_e0[2], t_e0[1]), [1.0, 0.0, 0.0]);
    // North (-Z) and south (+Z) end caps.
    push_cw_quad(&mut buf, b_w0, b_e0, t_e0, t_w0, uv(b_w0[0], b_w0[1]), uv(b_e0[0], b_e0[1]), uv(t_e0[0], t_e0[1]), uv(t_w0[0], t_w0[1]), [0.0, 0.0, -1.0]);
    push_cw_quad(&mut buf, b_w1, t_w1, t_e1, b_e1, uv(b_w1[0], b_w1[1]), uv(t_w1[0], t_w1[1]), uv(t_e1[0], t_e1[1]), uv(b_e1[0], b_e1[1]), [0.0, 0.0, 1.0]);
    buf
}

fn add_socket_marker(parent: &mut Gd<Node3D>, name: &str, local_pos: Vector3) {
    let mut marker = Node3D::new_alloc();
    marker.set_name(name);
    marker.set_position(local_pos);
    parent.add_child(&marker);
}

fn red_barn_interior_spec() -> InteriorSpec {
    // Cap ground-floor clear height to 4.2 m so all partitions & lights stay beneath HayLoftFloor (y = 4.8).
    InteriorSpec::new(
        BuildingArchetype::RedBarn,
        16.0,
        4.2,
        20.0,
        0.40,
        5.4,
        5.0,
        true,
        0x4C4D_0005,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [5.2, 2.2, 2.4],
        [3.4, 4.5, 7.6],
    )])
}

fn orchard_market_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::FarmMarket,
        12.0,
        4.2 - ROOM_FLOOR_TOP_Y_M,
        9.0,
        0.35,
        4.6,
        3.2,
        true,
        0x4C4D_0006,
    )
    .with_exclusions(vec![
        ExclusionBox::from_center_size([-5.0, 1.5, -3.0], [3.6, 3.2, 3.6]),
        ExclusionBox::from_center_size([0.0, 0.9, -0.2], [2.6, 2.2, 2.6]),
    ])
}

fn stable_barn_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::StableBarn,
        16.0,
        5.0 - ROOM_FLOOR_TOP_Y_M,
        10.0,
        0.35,
        4.4,
        3.6,
        true,
        0x4C4D_0007,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, -0.5],
        [2.6, 2.2, 2.6],
    )])
}

fn boat_house_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::BoatHouse,
        10.0,
        4.2 - ROOM_FLOOR_TOP_Y_M,
        8.0,
        0.35,
        3.2,
        2.8,
        true,
        0x4C4D_0008,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, -0.2],
        [2.6, 2.2, 2.6],
    )])
}

fn fair_pavilion_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::FairPavilion,
        14.0,
        4.8 - ROOM_FLOOR_TOP_Y_M,
        11.0,
        0.35,
        4.8,
        3.4,
        true,
        0x4C4D_001C,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, 0.0],
        [2.6, 2.2, 2.6],
    )])
}

pub fn build_rural_static(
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
        LandmarkId::RedBarnWindmill => {
            let mut barn = add_enterable_room(
                &mut root,
                "BarnHall",
                Vector3::ZERO,
                0.0,
                16.0,
                9.2,
                20.0,
                0.4,
                5.4,
                5.0,
                MaterialKey::RedBarn,
                MaterialKey::WoodPlank,
                MaterialKey::RoofSlate,
                MaterialKey::VentMetal,
                mats,
            );
            let barn_spec = red_barn_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut barn,
                Vector3::ZERO,
                0.0,
                "Interior",
                "BarnHallObjects",
                &barn_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let roof_slate = mat_ref(mats, MaterialKey::RoofSlate);
            let cream_wall = mat_ref(mats, MaterialKey::CreamWall);
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
            add_box_part(
                &mut root,
                "BarnGambrelRoof",
                Vector3::new(0.0, 10.6, 0.0),
                Vector3::new(11.0, 2.6, 21.0),
                Vector3::ZERO,
                &roof_slate,
                true,
                true,
                0.0,
            );
            add_box_part(
                &mut root,
                "DoorTrimLeft",
                Vector3::new(-3.06, 2.66, 10.22),
                Vector3::new(0.28, 5.32, 0.18),
                Vector3::ZERO,
                &cream_wall,
                false,
                false,
                VIS_RANGE_DETAIL_M,
            );
            add_box_part(
                &mut root,
                "DoorTrimRight",
                Vector3::new(3.06, 2.66, 10.22),
                Vector3::new(0.28, 5.32, 0.18),
                Vector3::ZERO,
                &cream_wall,
                false,
                false,
                VIS_RANGE_DETAIL_M,
            );
            add_box_part(
                &mut root,
                "DoorTrimTop",
                Vector3::new(0.0, 5.42, 10.22),
                Vector3::new(6.40, 0.28, 0.18),
                Vector3::ZERO,
                &cream_wall,
                false,
                false,
                VIS_RANGE_DETAIL_M,
            );
            for (i, (px, pz)) in [(-4.2_f32, 10.9_f32), (4.2, 10.9)].into_iter().enumerate() {
                let planter = catalog.instantiate_at(
                    CatalogAssetId::FlowerPlanter,
                    &format!("BarnPlanter_{:02}", i + 1),
                    Vector3::new(px, 0.0, pz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&planter);
            }
            for (i, lx) in [-6.2_f32, 6.2_f32].into_iter().enumerate() {
                let lamp = catalog.instantiate_at(
                    CatalogAssetId::StreetLamp,
                    &format!("BarnLamp_{:02}", i + 1),
                    Vector3::new(lx, 0.0, 12.8),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&lamp);
            }
            add_box_part(
                &mut root,
                "HayLoftFloor",
                Vector3::new(0.0, 4.8, -5.0),
                Vector3::new(15.2, 0.35, 8.8),
                Vector3::ZERO,
                &wood_plank,
                true,
                true,
                VIS_RANGE_INTERIOR_M,
            );
            add_box_part(
                &mut root,
                "HayLoftRail",
                Vector3::new(-1.95, 5.45, -0.75),
                Vector3::new(10.8, 0.9, 0.22),
                Vector3::ZERO,
                &wood_plank,
                false,
                false,
                VIS_RANGE_DETAIL_M,
            );
            for (i, (asset, pos, yaw_rad)) in [
                (
                    CatalogAssetId::HayBaleBlock,
                    [-5.6_f32, HAYLOFT_FLOOR_TOP_Y_M, -8.1_f32],
                    0.0_f32,
                ),
                (
                    CatalogAssetId::HayBaleBlock,
                    [-5.6, HAYLOFT_FLOOR_TOP_Y_M, -6.0],
                    0.0,
                ),
                (
                    CatalogAssetId::HayBaleBlockSmall,
                    [-5.6, HAYLOFT_FLOOR_TOP_Y_M + HAY_BALE_STANDARD_HEIGHT_M, -7.05],
                    FRAC_PI_2,
                ),
                (
                    CatalogAssetId::HayBaleBlockLarge,
                    [1.4, HAYLOFT_FLOOR_TOP_Y_M, -8.0],
                    0.0,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let bale = catalog.instantiate(
                    &CatalogPlacement::new(asset, pos, yaw_rad),
                    &format!("HayLoftBale_{:02}", i + 1),
                )?;
                root.add_child(&bale);
            }
            add_ramp_part(
                &mut root,
                "HayLoftRamp",
                Vector3::new(5.2, 0.2, 5.5),
                Vector3::new(5.2, 4.8, -1.0),
                2.6,
                &wood_plank,
                VIS_RANGE_INTERIOR_M,
            );

            add_cyl_part(
                &mut root,
                "WindmillTower",
                Vector3::new(13.0, 7.5, -5.0),
                1.0,
                2.2,
                15.0,
                DEFAULT_CYL_SEGS as i32,
                Vector3::ZERO,
                &steel_dark,
                true,
                true,
                0.0,
            );
            let mut hub = Node3D::new_alloc();
            hub.set_name("WindmillBlades");
            hub.set_position(Vector3::new(13.0, 14.5, -3.4));
            let steel_mat: Gd<Material> = mats.steel.clone().upcast();
            for i in 0..8 {
                let ang = (i as f32 / 8.0) * std::f32::consts::TAU;
                add_cached_mesh(
                    &mut hub,
                    &format!("Blade_{:02}", i + 1),
                    &mesh_cache.box_unit,
                    Vector3::new(-ang.sin() * 2.5, ang.cos() * 2.5, 0.0),
                    Vector3::new(0.75, 4.8, 0.12),
                    Vector3::new(0.0, 0.0, ang),
                    &steel_mat,
                    false,
                    0.0,
                );
            }
            root.add_child(&hub);

            add_fence_line(
                &mut root,
                "WestFence",
                Vector3::new(-18.0, 0.0, 14.0),
                Vector3::new(-5.0, 0.0, 14.0),
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "EastFence",
                Vector3::new(5.0, 0.0, 14.0),
                Vector3::new(18.0, 0.0, 14.0),
                catalog,
            )?;
            add_socket_marker(&mut root, "TieInSocket_BarnWindmill", Vector3::new(13.0, 1.2, -3.4));
            add_socket_marker(&mut root, "TieInSocket_BarnYard", Vector3::new(0.0, 0.0, 14.0));
        }
        LandmarkId::AppleOrchardMarket => {
            let mut stand = add_enterable_room(
                &mut root,
                "MarketStand",
                Vector3::new(-9.0, 0.0, -7.0),
                0.0,
                12.0,
                4.2,
                9.0,
                0.35,
                4.6,
                3.2,
                MaterialKey::WoodPlank,
                MaterialKey::WoodDark,
                MaterialKey::RoofRed,
                MaterialKey::VentMetal,
                mats,
            );
            let market_spec = orchard_market_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut stand,
                Vector3::new(-9.0, 0.0, -7.0),
                0.0,
                "Interior",
                "MarketStandObjects",
                &market_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let carnival_stripe = mat_ref(mats, MaterialKey::CarnivalStripe);
            let cobble = mat_ref(mats, MaterialKey::Cobble);
            let walnut = mat_ref(mats, MaterialKey::WoodDark);
            add_box_part(
                &mut root,
                "MarketForecourt",
                Vector3::new(-9.0, 0.05, 1.5),
                Vector3::new(14.0, 0.10, 9.0),
                Vector3::ZERO,
                &cobble,
                false,
                false,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "MarketAwning",
                Vector3::new(-9.0, 3.6, -1.5),
                Vector3::new(12.4, 0.3, 3.2),
                Vector3::new(0.26, 0.0, 0.0),
                &carnival_stripe,
                true,
                false,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "MarketAwningFascia",
                Vector3::new(-9.0, 3.20, 0.02),
                Vector3::new(12.5, 0.22, 0.18),
                Vector3::ZERO,
                &walnut,
                false,
                false,
                VIS_RANGE_DETAIL_M,
            );
            for (pname, px) in [("AwningPostLeft", -14.7_f32), ("AwningPostRight", -3.3_f32)] {
                add_box_part(
                    &mut root,
                    pname,
                    Vector3::new(px, 1.62, -0.08),
                    Vector3::new(0.24, 3.24, 0.24),
                    Vector3::ZERO,
                    &walnut,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
            }
            for (i, px) in [-13.2_f32, -4.8_f32].into_iter().enumerate() {
                let planter = catalog.instantiate_at(
                    CatalogAssetId::FlowerPlanter,
                    &format!("OrchardPlanter_{:02}", i + 1),
                    Vector3::new(px, 0.10, -1.7),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&planter);
            }
            let lamp = catalog.instantiate_at(
                CatalogAssetId::StreetLamp,
                "MarketLamp_01",
                Vector3::new(-2.2, 0.0, 2.2),
                Vector3::ZERO,
                Vector3::ONE,
            )?;
            root.add_child(&lamp);

            for (i, (tx, tz)) in [
                (8.0, -10.0),
                (15.0, -10.0),
                (22.0, -10.0),
                (8.0, -2.0),
                (15.0, -2.0),
                (22.0, -2.0),
                (10.0, 7.0),
                (18.0, 7.0),
            ]
            .into_iter()
            .enumerate()
            {
                add_tree_part(
                    &mut root,
                    &format!("AppleTree_{:02}", i + 1),
                    Vector3::new(tx, 0.0, tz),
                    1.15,
                    false,
                    true,
                    catalog,
                )?;
            }

            add_fence_line(
                &mut root,
                "FenceNorthWest",
                Vector3::new(-22.0, 0.0, 11.0),
                Vector3::new(2.0, 0.0, 11.0),
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "FenceNorthEast",
                Vector3::new(6.0, 0.0, 11.0),
                Vector3::new(26.0, 0.0, 11.0),
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "FenceSouth",
                Vector3::new(-22.0, 0.0, 21.0),
                Vector3::new(26.0, 0.0, 21.0),
                catalog,
            )?;
            let cider_vat = catalog.instantiate(
                &CatalogPlacement::new(CatalogAssetId::WoodenCiderVat, [-14.0, 0.0, -10.0], 0.0),
                "CiderVat",
            )?;
            root.add_child(&cider_vat);
            add_socket_marker(&mut root, "TieInSocket_OrchardCider", Vector3::new(-14.0, 0.0, -7.8));
            add_socket_marker(&mut root, "TieInSocket_OrchardGate", Vector3::new(4.0, 0.0, 11.0));
        }
        LandmarkId::EquestrianRanch => {
            let mut stable = add_enterable_room(
                &mut root,
                "StableBarn",
                Vector3::new(-8.0, 0.0, -8.0),
                0.0,
                16.0,
                5.0,
                10.0,
                0.35,
                4.4,
                3.6,
                MaterialKey::WoodPlank,
                MaterialKey::HayGold,
                MaterialKey::RoofRed,
                MaterialKey::VentMetal,
                mats,
            );
            let stable_spec = stable_barn_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut stable,
                Vector3::new(-8.0, 0.0, -8.0),
                0.0,
                "Interior",
                "StableBarnObjects",
                &stable_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "PaddockFenceNorth",
                Vector3::new(-14.0, 0.0, 4.0),
                Vector3::new(16.0, 0.0, 4.0),
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "PaddockFenceSouth",
                Vector3::new(-14.0, 0.0, 20.0),
                Vector3::new(16.0, 0.0, 20.0),
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "PaddockFenceWest",
                Vector3::new(-14.0, 0.0, 4.0),
                Vector3::new(-14.0, 0.0, 20.0),
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "PaddockFenceEast",
                Vector3::new(16.0, 0.0, 4.0),
                Vector3::new(16.0, 0.0, 20.0),
                catalog,
            )?;
        }
        LandmarkId::RiverKayakPicnic => {
            let mut boat_house = add_enterable_room(
                &mut root,
                "BoatHouse",
                Vector3::new(-10.0, 0.0, -5.0),
                0.0,
                10.0,
                4.2,
                8.0,
                0.35,
                3.2,
                2.8,
                MaterialKey::PastelBlue,
                MaterialKey::WoodPlank,
                MaterialKey::RoofSlate,
                MaterialKey::VentMetal,
                mats,
            );
            let boat_spec = boat_house_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut boat_house,
                Vector3::new(-10.0, 0.0, -5.0),
                0.0,
                "Interior",
                "BoatHouseObjects",
                &boat_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            add_box_part(
                &mut root,
                "LaunchDock",
                Vector3::new(4.0, 0.4, 2.0),
                Vector3::new(16.0, 0.6, 5.5),
                Vector3::ZERO,
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_trampoline_pad(
                &mut root,
                "DockSpringboard",
                Vector3::new(10.0, 0.7, 2.0),
                1.8,
                catalog,
            )?;
            for (name, tx) in [("PicnicTable_01", -6.0_f32), ("PicnicTable_02", 0.0_f32)] {
                let table = catalog.instantiate_at(
                    CatalogAssetId::PicnicTable,
                    name,
                    Vector3::new(tx, 0.0, 8.0),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&table);
            }
        }
        LandmarkId::CoveredBridge => {
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            let stone = mat_ref(mats, MaterialKey::Stone);
            add_box_part(
                &mut root,
                "BridgeDeck",
                Vector3::new(0.0, COVERED_BRIDGE_DECK_Y_M, 0.0),
                Vector3::new(
                    COVERED_BRIDGE_DECK_W_M,
                    COVERED_BRIDGE_DECK_THICK_M,
                    COVERED_BRIDGE_DECK_HALF_LEN_M * 2.0,
                ),
                Vector3::ZERO,
                &wood_plank,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            let ramp_foot_cy = COVERED_BRIDGE_RAMP_FOOT_TOP_Y_M - COVERED_BRIDGE_RAMP_HALF_THICK_M;
            let ramp_top_cy = COVERED_BRIDGE_DECK_TOP_Y_M - COVERED_BRIDGE_RAMP_HALF_THICK_M;
            let ramp_span_z = COVERED_BRIDGE_RAMP_OUTER_M - COVERED_BRIDGE_DECK_HALF_LEN_M;
            let ramp_dy = ramp_top_cy - ramp_foot_cy;
            let ramp_len = ramp_span_z.hypot(ramp_dy);
            let ramp_pitch_abs = ramp_dy.atan2(ramp_span_z);
            let pier_h = COVERED_BRIDGE_DECK_BOT_Y_M - COVERED_BRIDGE_PIER_BOTTOM_Y_M;

            for (ramp_name, abut_prefix, sign) in [
                ("NorthApproachRamp", "North", -1.0_f32),
                ("SouthApproachRamp", "South", 1.0_f32),
            ] {
                let foot_z = sign * COVERED_BRIDGE_RAMP_OUTER_M;
                let deck_z = sign * COVERED_BRIDGE_DECK_HALF_LEN_M;
                add_ramp_part(
                    &mut root,
                    ramp_name,
                    Vector3::new(0.0, ramp_foot_cy, foot_z),
                    Vector3::new(0.0, ramp_top_cy, deck_z),
                    COVERED_BRIDGE_DECK_W_M,
                    &wood_plank,
                    VIS_RANGE_BUILDING_M,
                );
                // Solid stone abutment pier + stepped cap anchored deep into the riverbed.
                let pier_z = sign * (COVERED_BRIDGE_DECK_HALF_LEN_M + 0.2);
                add_box_part(
                    &mut root,
                    &format!("{abut_prefix}AbutmentPier"),
                    Vector3::new(0.0, COVERED_BRIDGE_PIER_BOTTOM_Y_M + pier_h * 0.5, pier_z),
                    Vector3::new(COVERED_BRIDGE_DECK_W_M + 0.9, pier_h, COVERED_BRIDGE_PIER_DEPTH_M),
                    Vector3::ZERO,
                    &stone,
                    true,
                    true,
                    VIS_RANGE_BUILDING_M,
                );
                add_box_part(
                    &mut root,
                    &format!("{abut_prefix}AbutmentCap"),
                    Vector3::new(0.0, COVERED_BRIDGE_DECK_BOT_Y_M - 0.225, pier_z),
                    Vector3::new(COVERED_BRIDGE_DECK_W_M + 1.5, 0.45, COVERED_BRIDGE_PIER_DEPTH_M + 0.6),
                    Vector3::ZERO,
                    &stone,
                    true,
                    true,
                    VIS_RANGE_BUILDING_M,
                );
                // Continuous sloped stone wingwall wedge sealing the entire ramp underside into both banks.
                let wingwall = covered_bridge_ramp_wingwall_buffer(sign);
                attach_mesh_buffer_part(
                    &mut root,
                    &format!("{abut_prefix}RampWingwall"),
                    wingwall,
                    &stone,
                    true,
                    true,
                    VIS_RANGE_BUILDING_M,
                );
                // Low timber ramp curbs aligned with main parapet lines.
                let curb_mid_z = sign * (COVERED_BRIDGE_DECK_HALF_LEN_M + ramp_span_z * 0.5);
                let curb_mid_y = (COVERED_BRIDGE_RAMP_FOOT_TOP_Y_M + COVERED_BRIDGE_DECK_TOP_Y_M) * 0.5 + 0.25;
                let curb_pitch = sign * ramp_pitch_abs;
                for (side_lbl, cx) in [("West", -4.9_f32), ("East", 4.9_f32)] {
                    add_box_part(
                        &mut root,
                        &format!("{abut_prefix}RampCurb{side_lbl}"),
                        Vector3::new(cx, curb_mid_y, curb_mid_z),
                        Vector3::new(0.45, 0.55, ramp_len),
                        Vector3::new(curb_pitch, 0.0, 0.0),
                        &wood_dark,
                        true,
                        true,
                        VIS_RANGE_BUILDING_M,
                    );
                }
            }
            for (side_name, post_prefix, side) in [
                ("WestParapet", "WestPost", -4.9_f32),
                ("EastParapet", "EastPost", 4.9_f32),
            ] {
                add_box_part(
                    &mut root,
                    side_name,
                    Vector3::new(side, 3.2, 0.0),
                    Vector3::new(0.45, 2.2, 35.0),
                    Vector3::ZERO,
                    &wood_dark,
                    true,
                    true,
                    VIS_RANGE_BUILDING_M,
                );
                for (i, z) in [-14.0_f32, -7.0, 0.0, 7.0, 14.0].into_iter().enumerate() {
                    add_box_part(
                        &mut root,
                        &format!("{post_prefix}_{:02}", i + 1),
                        Vector3::new(side, 5.2, z),
                        Vector3::new(0.5, 6.2, 0.5),
                        Vector3::ZERO,
                        &wood_dark,
                        true,
                        true,
                        VIS_RANGE_BUILDING_M,
                    );
                }
            }
            add_box_part(
                &mut root,
                "RoofSlopeWest",
                Vector3::new(-3.2, 8.8, 0.0),
                Vector3::new(7.4, 0.45, 38.0),
                Vector3::new(0.0, 0.0, 0.46),
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "RoofSlopeEast",
                Vector3::new(3.2, 8.8, 0.0),
                Vector3::new(7.4, 0.45, 38.0),
                Vector3::new(0.0, 0.0, -0.46),
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_box_part(
                &mut root,
                "LoftCatwalk",
                Vector3::new(0.0, 6.0, 0.0),
                Vector3::new(9.0, 0.3, 4.8),
                Vector3::ZERO,
                &wood_plank,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_ramp_part(
                &mut root,
                "LoftRamp",
                Vector3::new(-3.8, 2.1, -10.0),
                Vector3::new(-3.8, 6.0, -1.5),
                1.6,
                &wood_plank,
                VIS_RANGE_BUILDING_M,
            );
        }
        LandmarkId::CountryFairground => {
            let mut pavilion = add_enterable_room(
                &mut root,
                "FairPavilion",
                Vector3::new(-10.0, 0.0, -8.5),
                0.0,
                14.0,
                4.8,
                11.0,
                0.35,
                4.8,
                3.4,
                MaterialKey::CarnivalStripe,
                MaterialKey::WoodPlank,
                MaterialKey::RoofRed,
                MaterialKey::VentMetal,
                mats,
            );
            let fair_spec = fair_pavilion_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut pavilion,
                Vector3::new(-10.0, 0.0, -8.5),
                0.0,
                "Interior",
                "FairPavilionObjects",
                &fair_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            add_box_part(
                &mut root,
                "FairStage",
                Vector3::new(8.0, 0.55, -8.0),
                Vector3::new(13.0, 1.1, 8.5),
                Vector3::ZERO,
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            let high_striker = catalog.instantiate(
                &CatalogPlacement::new(CatalogAssetId::HighStrikerGame, [11.5, 0.0, 5.0], 0.0),
                "HighStrikerGame",
            )?;
            root.add_child(&high_striker);
            add_trampoline_pad(
                &mut root,
                "HayBouncer",
                Vector3::new(-2.0, 0.12, 8.5),
                2.7,
                catalog,
            )?;
            for (name, tx, tz) in [
                ("PicnicTable_01", -12.0_f32, 6.5_f32),
                ("PicnicTable_02", -12.0_f32, 13.0_f32),
            ] {
                let table = catalog.instantiate_at(
                    CatalogAssetId::PicnicTable,
                    name,
                    Vector3::new(tx, 0.0, tz),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&table);
            }
            add_fence_line(
                &mut root,
                "FairFenceWest",
                Vector3::new(-20.0, 0.0, 18.0),
                Vector3::new(-4.0, 0.0, 18.0),
                catalog,
            )?;
            add_fence_line(
                &mut root,
                "FairFenceEast",
                Vector3::new(4.0, 0.0, 18.0),
                Vector3::new(20.0, 0.0, 18.0),
                catalog,
            )?;
            add_socket_marker(&mut root, "TieInSocket_HighStrikerBell", Vector3::new(11.5, 1.4, 5.0));
            add_socket_marker(&mut root, "TieInSocket_HayBouncer", Vector3::new(-2.0, 0.12, 8.5));
            add_socket_marker(&mut root, "TieInSocket_FairStage", Vector3::new(8.0, 1.1, -8.0));
        }
        _ => {}
    }

    build_hoard_den_node(&mut root, hoard_local, catalog)?;
    Ok(root)
}

pub fn collect_rural_spawns(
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
        LandmarkId::RedBarnWindmill => {
            spinners.push(SpinnerSpec {
                node_name: "WindmillBlades",
                axis: Vector3::BACK,
                speed: 0.9,
            });
            for (hx, hy, hz) in [
                (-4.0, 0.9, -2.0),
                (-4.0, 2.1, -2.0),
                (-2.5, 0.9, -2.0),
                (3.0, 0.9, 13.0),
                (-5.5, 5.7, -6.0),
            ] {
                props.push(PropSpawn { kind: PropKind::HayBale, pos: wpos(Vector3::new(hx, hy, hz)), yaw, scale: 1.0, landmark: id });
            }
            for (mx, mz) in [(-1.5, 13.0), (1.5, 13.0), (-3.0, 6.0)] {
                props.push(PropSpawn { kind: PropKind::MilkCan, pos: wpos(Vector3::new(mx, 0.7, mz)), yaw, scale: 1.0, landmark: id });
            }
            for (px, pz) in [(-7.5, 12.5), (7.5, 11.0)] {
                props.push(PropSpawn { kind: PropKind::Pumpkin, pos: wpos(Vector3::new(px, 0.55, pz)), yaw, scale: 1.15, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(10.0, 0.6, 5.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-9.0, 0.6, 8.0)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&red_barn_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::ZERO,
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, 6.2)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 4.98, -6.5)), yaw + 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.5, 0.08, 17.0)), yaw - 0.4, id));
            for (cx, cz) in [(-3.5, 16.0), (-1.5, 18.0), (2.0, 17.5), (6.0, 13.0)] {
                npcs.push(NpcSpawn::new(NpcRole::Chicken, wpos(Vector3::new(cx, 0.2, cz)), yaw, id));
            }
        }
        LandmarkId::AppleOrchardMarket => {
            for (bx, bz) in [(-4.0, 13.0), (1.0, 13.0), (7.5, 13.0), (13.0, 13.5), (-6.0, -3.5)] {
                props.push(PropSpawn { kind: PropKind::AppleBasket, pos: wpos(Vector3::new(bx, 0.65, bz)), yaw, scale: 1.0, landmark: id });
            }
            for i in 0..16 {
                let ax = -5.0 + (i % 8) as f32 * 2.4;
                let az = 14.5 + (i / 8) as f32 * 2.1;
                props.push(PropSpawn { kind: PropKind::Apple, pos: wpos(Vector3::new(ax, 0.6, az)), yaw, scale: 1.1, landmark: id });
            }
            for (cx, cz) in [(-2.0, -5.0), (2.0, -5.0)] {
                props.push(PropSpawn { kind: PropKind::CiderBarrel, pos: wpos(Vector3::new(cx, 0.85, cz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::Pumpkin, pos: wpos(Vector3::new(-12.5, 0.55, -2.5)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(-7.5, 0.6, -2.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(-11.0, 0.5, 6.2)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&orchard_market_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-9.0, 0.0, -7.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(-9.0, 0.24, -6.8)), yaw + 0.2, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-9.0, 0.24, -4.2)), yaw - 0.3, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.2, 0.12, 1.4)), yaw + 0.4, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(11.5, 0.08, 2.5)), yaw - 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(4.0, 0.08, 15.5)), yaw - 0.2, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(-12.5, 0.24, -9.0)), yaw + 0.2, id));
            for (cx, cz) in [(-1.5, 18.2), (6.8, 17.8), (11.5, 15.0), (15.0, 18.5)] {
                npcs.push(NpcSpawn::new(NpcRole::Chicken, wpos(Vector3::new(cx, 0.2, cz)), yaw, id));
            }
        }
        LandmarkId::EquestrianRanch => {
            for (hx, hy, hz) in [(-2.0, 0.9, 12.0), (4.0, 0.9, 12.0), (10.0, 0.9, 12.0), (4.0, 2.1, 12.0)] {
                props.push(PropSpawn { kind: PropKind::HayBale, pos: wpos(Vector3::new(hx, hy, hz)), yaw, scale: 1.0, landmark: id });
            }
            for (mx, mz) in [(-6.0, 8.0), (0.0, 15.0)] {
                props.push(PropSpawn { kind: PropKind::MilkCan, pos: wpos(Vector3::new(mx, 0.7, mz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::SoccerBall, pos: wpos(Vector3::new(6.0, 0.6, 8.5)), yaw, scale: 1.15, landmark: id });
            props.push(PropSpawn { kind: PropKind::Pumpkin, pos: wpos(Vector3::new(-10.5, 0.55, 8.0)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(12.5, 0.4, 8.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(-12.0, 0.6, -1.5)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&stable_barn_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-8.0, 0.0, -8.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(-8.0, 0.24, -7.2)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(2.0, 0.08, 0.8)), yaw + 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(18.5, 0.08, 4.0)), yaw - 0.6, id));
            npcs.push(NpcSpawn::new(NpcRole::Chicken, wpos(Vector3::new(8.0, 0.2, 16.0)), yaw, id));
        }
        LandmarkId::RiverKayakPicnic => {
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(10.0, 1.0, 2.0)),
                dir: wdir(Vector3::new(0.8, 1.0, 0.0)),
                radius: 2.2,
                power: 24.0,
                label: "DOCK SPRINGBOARD!",
                landmark: id,
            });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(-6.0, 1.3, 8.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(-2.0, 0.8, 1.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::BeachBall, pos: wpos(Vector3::new(2.0, 1.1, 8.5)), yaw, scale: 1.25, landmark: id });
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(0.0, 1.1, 8.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-10.2, 0.6, 8.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::SoccerBall, pos: wpos(Vector3::new(4.5, 0.6, 10.5)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(-5.2, 1.3, 8.4)), yaw: yaw + 0.3, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&boat_house_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-10.0, 0.0, -5.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-10.0, 0.24, -3.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-2.5, 0.08, 11.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Fisherman, NpcActivity::BuildingRoam, wpos(Vector3::new(6.2, 0.70, 2.0)), yaw + 1.4, id));
            npcs.push(NpcSpawn::new(NpcRole::Hiker, wpos(Vector3::new(-8.5, 0.2, 12.0)), yaw - 0.5, id));
        }
        LandmarkId::CoveredBridge => {
            for (bx, bz) in [(-3.0, -12.0), (3.0, 12.0)] {
                props.push(PropSpawn { kind: PropKind::AppleBasket, pos: wpos(Vector3::new(bx, 2.6, bz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::Pumpkin, pos: wpos(Vector3::new(-3.0, 2.4, 10.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(3.2, 2.3, -15.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::LogBundle, pos: wpos(Vector3::new(-3.2, 2.4, -2.5)), yaw, scale: 0.9, landmark: id });
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(3.2, 2.15, 0.0)), yaw, id));
            npcs.push(NpcSpawn::new(NpcRole::Fisherman, wpos(Vector3::new(-2.8, 2.2, 4.0)), yaw - 1.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 6.15, 0.0)), yaw, id));
            npcs.push(NpcSpawn::new(NpcRole::Chicken, wpos(Vector3::new(-1.5, 2.2, 6.0)), yaw, id));
        }
        LandmarkId::CountryFairground => {
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(-2.0, 0.7, 8.5)),
                dir: Vector3::UP,
                radius: 3.1,
                power: 29.0,
                label: "HAY BALE BOUNCER!",
                landmark: id,
            });
            gags.push(GagTrigger {
                kind: GagKind::BellShockwave,
                pos: wpos(Vector3::new(11.5, 1.4, 5.0)),
                dir: Vector3::UP,
                radius: 13.0,
                power: 30.0,
                label: "HIGH-STRIKER BELL!",
                landmark: id,
            });
            for (px, pz) in [(-6.0, 3.0), (2.5, 3.5), (8.0, -4.5)] {
                props.push(PropSpawn { kind: PropKind::Pumpkin, pos: wpos(Vector3::new(px, 0.55, pz)), yaw, scale: 1.2, landmark: id });
            }
            for (tx, tz) in [(-12.0, 6.5), (-12.0, 13.0)] {
                props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(tx, 1.2, tz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(-10.8, 1.2, 6.8)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::HayBale, pos: wpos(Vector3::new(4.5, 0.9, 10.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Balloon, pos: wpos(Vector3::new(7.5, 1.6, 8.5)), yaw, scale: 1.2, landmark: id });
            props.push(PropSpawn { kind: PropKind::Balloon, pos: wpos(Vector3::new(-8.5, 1.6, 2.5)), yaw, scale: 1.2, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(-11.4, 1.2, 13.2)), yaw: yaw + 0.5, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(1.5, 0.6, 15.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(10.0, 0.4, 15.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Instrument, pos: wpos(Vector3::new(6.0, 1.5, -7.2)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&fair_pavilion_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-10.0, 0.0, -8.5),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Farmer, NpcActivity::BuildingRoam, wpos(Vector3::new(-10.0, 0.24, -6.2)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(-9.5, 0.2, 6.0)), yaw + 0.5, id));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(8.0, 1.2, -6.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(6.5, 0.08, 2.0)), yaw - 0.8, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.08, 14.0)), yaw + 0.3, id));
            npcs.push(NpcSpawn::new(NpcRole::Chicken, wpos(Vector3::new(-5.5, 0.2, 16.0)), yaw, id));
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
    fn rural_interior_specs_populate_rooms_furniture_and_props() {
        let cases = [
            ("RedBarnWindmill", red_barn_interior_spec()),
            ("AppleOrchardMarket", orchard_market_interior_spec()),
            ("EquestrianRanch", stable_barn_interior_spec()),
            ("RiverKayakPicnic", boat_house_interior_spec()),
            ("CountryFairground", fair_pavilion_interior_spec()),
        ];
        for (label, spec) in cases {
            let plan = generate_interior(&spec);
            assert!(!plan.rooms.is_empty(), "{label}: empty rooms");
            assert!(!plan.placements.is_empty(), "{label}: empty placements");
            assert!(!plan.prop_slots.is_empty(), "{label}: empty prop slots");
        }
    }

    #[test]
    fn covered_bridge_ramps_and_piers_align_flush_with_deck_and_banks() {
        let ramp_foot_cy = COVERED_BRIDGE_RAMP_FOOT_TOP_Y_M - COVERED_BRIDGE_RAMP_HALF_THICK_M;
        let ramp_top_cy = COVERED_BRIDGE_DECK_TOP_Y_M - COVERED_BRIDGE_RAMP_HALF_THICK_M;
        let ramp_foot_top = ramp_foot_cy + COVERED_BRIDGE_RAMP_HALF_THICK_M;
        let ramp_deck_top = ramp_top_cy + COVERED_BRIDGE_RAMP_HALF_THICK_M;
        assert!((ramp_deck_top - COVERED_BRIDGE_DECK_TOP_Y_M).abs() <= 1e-5);
        assert!((ramp_foot_top - 0.10).abs() <= 1e-5);
        assert!((COVERED_BRIDGE_RAMP_OUTER_M - 36.0).abs() <= 1e-5);
        assert!(COVERED_BRIDGE_PIER_BOTTOM_Y_M <= -5.0);

        let ramp_span_z = COVERED_BRIDGE_RAMP_OUTER_M - COVERED_BRIDGE_DECK_HALF_LEN_M;
        let ramp_pitch = (ramp_top_cy - ramp_foot_cy).atan2(ramp_span_z);
        let vert_half_thick = COVERED_BRIDGE_RAMP_HALF_THICK_M / ramp_pitch.cos();

        for sign in [-1.0_f32, 1.0_f32] {
            let buf = covered_bridge_ramp_wingwall_buffer(sign);
            assert_eq!(buf.triangle_count(), 12, "wingwall wedge must be a closed 6-quad prism");
            assert_eq!(buf.vertex_count(), 24);
            let (bmin, bmax) = buf.aabb().expect("non-empty wingwall buffer");
            assert!((bmin[0] + COVERED_BRIDGE_WINGWALL_WIDTH_M * 0.5).abs() <= 1e-5);
            assert!((bmax[0] - COVERED_BRIDGE_WINGWALL_WIDTH_M * 0.5).abs() <= 1e-5);
            assert!((bmin[1] - COVERED_BRIDGE_PIER_BOTTOM_Y_M).abs() <= 1e-5);
            assert!((bmax[1] - ramp_top_cy).abs() <= 1e-5);
            assert!(
                (bmax[2] - bmin[2]) >= ramp_span_z + 0.04,
                "wingwall must tuck under deck and reach outer ramp foot"
            );

            // Verify CW outward winding on every triangle (`dot((p1 - p0) x (p2 - p0), n) < 0`).
            for tri in buf.indices.chunks_exact(3) {
                let p0 = buf.positions[tri[0] as usize];
                let p1 = buf.positions[tri[1] as usize];
                let p2 = buf.positions[tri[2] as usize];
                let n = buf.normals[tri[0] as usize];
                let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                let c = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let dot = c[0] * n[0] + c[1] * n[1] + c[2] * n[2];
                assert!(dot < -1e-4, "sign={sign}: triangle not CW outward (dot={dot})");
            }

            // Verify all 6 outward face orientations are present on the emitted mesh.
            let mut has_face = [false; 6];
            for n in buf.normals.iter() {
                if n[1] > 0.9 { has_face[0] = true; }
                if n[1] < -0.9 { has_face[1] = true; }
                if n[0] < -0.9 { has_face[2] = true; }
                if n[0] > 0.9 { has_face[3] = true; }
                if n[2] < -0.9 { has_face[4] = true; }
                if n[2] > 0.9 { has_face[5] = true; }
            }
            assert!(has_face.iter().all(|&ok| ok), "sign={sign}: missing outward face: {has_face:?}");

            // Sample actual emitted top-face vertices: must sit strictly inside the ramp plank slab.
            let mut top_inner_z = 0.0_f32;
            let mut top_inner_y = 0.0_f32;
            let mut top_outer_z = 0.0_f32;
            let mut top_outer_y = 0.0_f32;
            let mut found_inner = false;
            let mut found_outer = false;
            for (p, n) in buf.positions.iter().zip(buf.normals.iter()) {
                if n[1] > 0.9 {
                    if (p[2].abs() - COVERED_BRIDGE_WINGWALL_INNER_Z_M).abs() <= 1e-4 {
                        top_inner_z = p[2];
                        top_inner_y = p[1];
                        found_inner = true;
                    }
                    if (p[2].abs() - COVERED_BRIDGE_RAMP_OUTER_M).abs() <= 1e-4 {
                        top_outer_z = p[2];
                        top_outer_y = p[1];
                        found_outer = true;
                    }
                }
            }
            assert!(found_inner && found_outer, "sign={sign}: top face missing inner/outer edges");
            for sample in 0..=4 {
                let t = sample as f32 / 4.0;
                let z = sign * (COVERED_BRIDGE_DECK_HALF_LEN_M + t * ramp_span_z);
                let frac = (z - top_inner_z) / (top_outer_z - top_inner_z);
                let wedge_top = top_inner_y + (top_outer_y - top_inner_y) * frac;
                let ramp_cy = ramp_top_cy + (ramp_foot_cy - ramp_top_cy) * t;
                let ramp_bot = ramp_cy - vert_half_thick;
                let ramp_top = ramp_cy + vert_half_thick;
                assert!(
                    wedge_top > ramp_bot && wedge_top < ramp_top,
                    "sign={sign} z={z}: wedge_top={wedge_top} outside slab [{ramp_bot}, {ramp_top}]"
                );
            }
        }
    }
}
