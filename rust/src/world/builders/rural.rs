//! Rural (T2) hero landmark builders: Red Barn, Apple Orchard, Ranch, River Kayak, and Covered Bridge.

use crate::world::builders::*;
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::{DEFAULT_CYL_SEGS, StaticMeshBatcher};
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;

pub fn build_rural_landmark(
    id: LandmarkId,
    origin: Vector3,
    yaw: f32,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> LandmarkBuildOutput {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("LM_{id:?}"));
    root.set_position(origin);
    root.set_rotation(Vector3::new(0.0, yaw, 0.0));

    let mut batch = StaticMeshBatcher::new();
    let mut apple_transforms = Vec::new();
    let mut props = Vec::new();
    let mut npcs = Vec::new();
    let mut gags = Vec::new();
    let mut spinners = Vec::new();

    let spec = id.spec();
    let hoard_local = Vector3::new(spec.hoard_offset[0], spec.hoard_offset[1], spec.hoard_offset[2]);
    let wpos = |l: Vector3| local_to_world(origin, yaw, l);
    let wdir = |l: Vector3| local_dir_to_world(yaw, l);
    let id_xf = RoomTransform::IDENTITY;

    match id {
        LandmarkId::RedBarnWindmill => {
            batch_enterable_room(
                &mut batch,
                id_xf,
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
            );
            id_xf.add_box(&mut batch, [0.0, 10.6, 0.0], [11.0, 2.6, 21.0], [0.0; 3], MaterialKey::RoofSlate, true, true);
            // Thin white doorway trim (shadow OFF)
            id_xf.add_box(&mut batch, [-2.8, 2.5, 10.2], [0.32, 5.2, 0.2], [0.0; 3], MaterialKey::CreamWall, false, false);
            id_xf.add_box(&mut batch, [2.8, 2.5, 10.2], [0.32, 5.2, 0.2], [0.0; 3], MaterialKey::CreamWall, false, false);
            id_xf.add_box(&mut batch, [0.0, 5.1, 10.2], [5.9, 0.32, 0.2], [0.0; 3], MaterialKey::CreamWall, false, false);
            id_xf.add_box(&mut batch, [0.0, 4.8, -5.0], [15.2, 0.35, 8.8], [0.0; 3], MaterialKey::WoodPlank, true, true);
            batch_ramp(&mut batch, [5.2, 0.2, 5.5], [5.2, 4.8, -1.0], 2.6, MaterialKey::WoodPlank);

            id_xf.add_cyl(&mut batch, [13.0, 7.5, -5.0], 1.0, 2.2, 15.0, DEFAULT_CYL_SEGS, [0.0; 3], MaterialKey::SteelDark, true, true);
            let mut hub = Node3D::new_alloc();
            hub.set_name("WindmillBlades");
            hub.set_position(Vector3::new(13.0, 14.5, -3.4));
            let steel_mat: Gd<godot::classes::Material> = mats.steel.clone().upcast();
            for i in 0..8 {
                let ang = (i as f32 / 8.0) * std::f32::consts::TAU;
                add_cached_mesh(
                    &mut hub,
                    "Blade",
                    &mesh_cache.box_unit,
                    Vector3::new(-ang.sin() * 2.5, ang.cos() * 2.5, 0.0),
                    Vector3::new(0.75, 4.8, 0.12),
                    Vector3::new(0.0, 0.0, ang),
                    &steel_mat,
                    false,
                );
            }
            root.add_child(&hub);
            spinners.push(SpinTarget {
                node: hub,
                axis: Vector3::BACK,
                speed: 0.9,
            });

            batch_fence_line(&mut batch, Vector3::new(-18.0, 0.0, 14.0), Vector3::new(-5.0, 0.0, 14.0));
            batch_fence_line(&mut batch, Vector3::new(5.0, 0.0, 14.0), Vector3::new(18.0, 0.0, 14.0));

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
            npcs.push(NpcSpawn { role: NpcRole::Farmer, pos: wpos(Vector3::new(4.0, 0.2, 16.0)), yaw, landmark: id });
            for (cx, cz) in [(-3.5, 16.0), (-1.5, 18.0), (2.0, 17.5), (6.0, 13.0)] {
                npcs.push(NpcSpawn { role: NpcRole::Chicken, pos: wpos(Vector3::new(cx, 0.2, cz)), yaw, landmark: id });
            }
        }
        LandmarkId::AppleOrchardMarket => {
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([-9.0, 0.0, -7.0], 0.0),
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
            );
            id_xf.add_box(&mut batch, [-9.0, 3.6, -1.5], [12.4, 0.3, 3.2], [0.26, 0.0, 0.0], MaterialKey::CarnivalStripe, true, false);

            for (tx, tz) in [
                (8.0, -10.0),
                (15.0, -10.0),
                (22.0, -10.0),
                (8.0, -2.0),
                (15.0, -2.0),
                (22.0, -2.0),
                (10.0, 7.0),
                (18.0, 7.0),
            ] {
                spawn_batched_tree(
                    &mut root,
                    &mut batch,
                    Vector3::new(tx, 0.0, tz),
                    1.15,
                    false,
                    Some(&mut apple_transforms),
                    mats,
                    mesh_cache,
                );
            }

            batch_fence_line(&mut batch, Vector3::new(-22.0, 0.0, 11.0), Vector3::new(2.0, 0.0, 11.0));
            batch_fence_line(&mut batch, Vector3::new(6.0, 0.0, 11.0), Vector3::new(26.0, 0.0, 11.0));
            batch_fence_line(&mut batch, Vector3::new(-22.0, 0.0, 21.0), Vector3::new(26.0, 0.0, 21.0));
            id_xf.add_cyl(&mut batch, [-14.0, 1.5, -10.0], 1.6, 1.4, 3.0, DEFAULT_CYL_SEGS, [0.0; 3], MaterialKey::WoodDark, true, true);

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
            npcs.push(NpcSpawn { role: NpcRole::Farmer, pos: wpos(Vector3::new(-3.2, 0.2, 16.5)), yaw: yaw + 0.4, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Farmer, pos: wpos(Vector3::new(9.5, 0.2, 16.2)), yaw: yaw - 0.5, landmark: id });
            for (cx, cz) in [(-1.5, 18.2), (6.8, 17.8), (11.5, 15.0), (15.0, 18.5)] {
                npcs.push(NpcSpawn { role: NpcRole::Chicken, pos: wpos(Vector3::new(cx, 0.2, cz)), yaw, landmark: id });
            }
        }
        LandmarkId::EquestrianRanch => {
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([-8.0, 0.0, -8.0], 0.0),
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
            );
            batch_fence_line(&mut batch, Vector3::new(-14.0, 0.0, 4.0), Vector3::new(16.0, 0.0, 4.0));
            batch_fence_line(&mut batch, Vector3::new(-14.0, 0.0, 20.0), Vector3::new(16.0, 0.0, 20.0));
            batch_fence_line(&mut batch, Vector3::new(-14.0, 0.0, 4.0), Vector3::new(-14.0, 0.0, 20.0));
            batch_fence_line(&mut batch, Vector3::new(16.0, 0.0, 4.0), Vector3::new(16.0, 0.0, 20.0));

            for (hx, hy, hz) in [(-2.0, 0.9, 12.0), (4.0, 0.9, 12.0), (10.0, 0.9, 12.0), (4.0, 2.1, 12.0)] {
                props.push(PropSpawn { kind: PropKind::HayBale, pos: wpos(Vector3::new(hx, hy, hz)), yaw, scale: 1.0, landmark: id });
            }
            for (mx, mz) in [(-6.0, 8.0), (0.0, 15.0)] {
                props.push(PropSpawn { kind: PropKind::MilkCan, pos: wpos(Vector3::new(mx, 0.7, mz)), yaw, scale: 1.0, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Farmer, pos: wpos(Vector3::new(1.0, 0.2, 8.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Chicken, pos: wpos(Vector3::new(8.0, 0.2, 16.0)), yaw, landmark: id });
        }
        LandmarkId::RiverKayakPicnic => {
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([-10.0, 0.0, -5.0], 0.0),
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
            );
            id_xf.add_box(&mut batch, [4.0, 0.4, 2.0], [16.0, 0.6, 5.5], [0.0; 3], MaterialKey::WoodDark, true, true);
            batch_trampoline_pad(&mut batch, [10.0, 0.7, 2.0], 1.8);
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(10.0, 1.0, 2.0)),
                dir: wdir(Vector3::new(0.8, 1.0, 0.0)),
                radius: 2.2,
                power: 24.0,
                label: "DOCK SPRINGBOARD!",
                landmark: id,
            });
            for tx in [-6.0_f32, 0.0_f32] {
                id_xf.add_box(&mut batch, [tx, 0.9, 8.0], [2.8, 0.2, 1.6], [0.0; 3], MaterialKey::WoodPlank, true, true);
            }
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(-6.0, 1.3, 8.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(-2.0, 0.8, 1.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::BeachBall, pos: wpos(Vector3::new(2.0, 1.1, 8.5)), yaw, scale: 1.0, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(-3.0, 0.2, 11.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(3.0, 0.2, 9.0)), yaw, landmark: id });
        }
        LandmarkId::CoveredBridge => {
            id_xf.add_box(&mut batch, [0.0, 1.8, 0.0], [10.5, 0.7, 36.0], [0.0; 3], MaterialKey::WoodPlank, true, true);
            batch_ramp(&mut batch, [0.0, 0.0, -28.0], [0.0, 1.8, -18.0], 10.5, MaterialKey::WoodPlank);
            batch_ramp(&mut batch, [0.0, 0.0, 28.0], [0.0, 1.8, 18.0], 10.5, MaterialKey::WoodPlank);
            for side in [-4.9_f32, 4.9_f32] {
                id_xf.add_box(&mut batch, [side, 3.2, 0.0], [0.45, 2.2, 35.0], [0.0; 3], MaterialKey::WoodDark, true, true);
                for z in [-14.0_f32, -7.0, 0.0, 7.0, 14.0] {
                    id_xf.add_box(&mut batch, [side, 5.2, z], [0.5, 6.2, 0.5], [0.0; 3], MaterialKey::WoodDark, true, true);
                }
            }
            id_xf.add_box(&mut batch, [-3.2, 8.8, 0.0], [7.4, 0.45, 38.0], [0.0, 0.0, 0.46], MaterialKey::WoodDark, true, true);
            id_xf.add_box(&mut batch, [3.2, 8.8, 0.0], [7.4, 0.45, 38.0], [0.0, 0.0, -0.46], MaterialKey::WoodDark, true, true);
            id_xf.add_box(&mut batch, [0.0, 6.0, 0.0], [9.0, 0.3, 4.8], [0.0; 3], MaterialKey::WoodPlank, true, true);
            batch_ramp(&mut batch, [-3.8, 2.1, -10.0], [-3.8, 6.0, -1.5], 1.6, MaterialKey::WoodPlank);

            for (bx, bz) in [(-3.0, -12.0), (3.0, 12.0)] {
                props.push(PropSpawn { kind: PropKind::AppleBasket, pos: wpos(Vector3::new(bx, 2.6, bz)), yaw, scale: 1.0, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Farmer, pos: wpos(Vector3::new(2.5, 2.2, 0.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Chicken, pos: wpos(Vector3::new(-1.5, 2.2, 6.0)), yaw, landmark: id });
        }
        _ => {}
    }

    flush_landmark_batch(&batch, &mut root, &format!("{id:?}"), mats);
    spawn_apple_multimesh(&mut root, &apple_transforms, mats, mesh_cache);
    build_hoard_den_node(&mut root, hoard_local, mats, mesh_cache);

    LandmarkBuildOutput {
        root,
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
