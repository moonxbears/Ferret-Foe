//! Suburban (T3) hero landmark builders: Water Tower, Cul-de-Sacs & Pools, and Strip Mall.

use crate::world::builders::*;
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::StaticMeshBatcher;
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;

pub fn build_suburban_landmark(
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
    let mut props = Vec::new();
    let mut npcs = Vec::new();
    let mut gags = Vec::new();
    let spinners = Vec::new();

    let spec = id.spec();
    let hoard_local = Vector3::new(spec.hoard_offset[0], spec.hoard_offset[1], spec.hoard_offset[2]);
    let wpos = |l: Vector3| local_to_world(origin, yaw, l);
    let id_xf = RoomTransform::IDENTITY;

    match id {
        LandmarkId::WaterTower => {
            for (lx, lz) in [(-3.6, -3.6), (3.6, -3.6), (-3.6, 3.6), (3.6, 3.6)] {
                id_xf.add_box(&mut batch, [lx, 9.5, lz], [0.7, 19.0, 0.7], [0.0; 3], MaterialKey::SteelDark, true, true);
            }
            id_xf.add_cyl(&mut batch, [0.0, 22.0, 0.0], 5.6, 5.6, 9.5, 16, [0.0; 3], MaterialKey::PastelBlue, true, true);
            id_xf.add_cyl(&mut batch, [0.0, 28.5, 0.0], 0.2, 6.2, 3.6, 16, [0.0; 3], MaterialKey::SteelDark, true, false);
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([10.0, 0.0, -5.0], 0.0),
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
            );
            batch_geyser_pad(&mut batch, [0.0, 0.2, 6.0], 2.0);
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
            npcs.push(NpcSpawn { role: NpcRole::Shopper, pos: wpos(Vector3::new(4.0, 0.2, 10.0)), yaw, landmark: id });
        }
        LandmarkId::CulDeSacsPools => {
            id_xf.add_cyl(&mut batch, [0.0, 0.07, 0.0], 13.5, 13.5, 0.14, 20, [0.0; 3], MaterialKey::Asphalt, false, false);

            let houses = [
                (-19.0, -14.0, 0.65, MaterialKey::PastelYellow, MaterialKey::RoofRed),
                (19.0, -14.0, -0.65, MaterialKey::PastelBlue, MaterialKey::RoofSlate),
                (0.0, -24.0, 0.0, MaterialKey::PastelMint, MaterialKey::RoofRed),
            ];
            for (hx, hz, hyaw, wkey, rkey) in houses {
                batch_enterable_room(
                    &mut batch,
                    RoomTransform::new([hx, 0.0, hz], hyaw),
                    10.0,
                    4.2,
                    8.5,
                    0.35,
                    2.6,
                    2.8,
                    wkey,
                    MaterialKey::WoodPlank,
                    rkey,
                    MaterialKey::VentMetal,
                );
            }

            id_xf.add_box(&mut batch, [0.0, 0.14, 19.0], [14.0, 0.28, 10.0], [0.0; 3], MaterialKey::Marble, false, true);
            id_xf.add_shader_box(&mut batch, [0.0, 0.18, 19.0], [10.5, 0.36, 7.0], [0.0; 3], SHADER_WATER_POOL_SLOT, false);

            batch_trampoline_pad(&mut batch, [-12.0, 0.1, 16.0], 2.6);
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(-12.0, 0.6, 16.0)),
                dir: local_dir_to_world(yaw, Vector3::new(0.3, 1.0, 0.0)),
                radius: 3.0,
                power: 26.0,
                label: "BACKYARD TRAMPOLINE!",
                landmark: id,
            });
            batch_geyser_pad(&mut batch, [12.0, 0.2, 16.0], 0.9);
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

            for (nx, nz) in [(-6.0, 12.0), (6.0, 12.0), (0.0, -5.0), (-8.0, -2.0)] {
                npcs.push(NpcSpawn { role: NpcRole::Shopper, pos: wpos(Vector3::new(nx, 0.2, nz)), yaw, landmark: id });
            }
        }
        LandmarkId::StripMall => {
            for (sx, key) in [
                (-15.0, MaterialKey::PastelBlue),
                (0.0, MaterialKey::PastelYellow),
                (15.0, MaterialKey::PastelCoral),
            ] {
                batch_enterable_room(
                    &mut batch,
                    RoomTransform::new([sx, 0.0, -8.0], 0.0),
                    13.5,
                    5.2,
                    11.5,
                    0.35,
                    4.2,
                    3.2,
                    key,
                    MaterialKey::Marble,
                    MaterialKey::RoofSlate,
                    MaterialKey::VentMetal,
                );
            }
            id_xf.add_box(&mut batch, [0.0, 0.06, 9.0], [46.0, 0.12, 16.0], [0.0; 3], MaterialKey::Asphalt, false, true);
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
            for (nx, nz) in [(-8.0, 8.0), (0.0, 9.0), (8.0, 8.0), (15.0, 2.0)] {
                npcs.push(NpcSpawn { role: NpcRole::Shopper, pos: wpos(Vector3::new(nx, 0.2, nz)), yaw, landmark: id });
            }
        }
        _ => {}
    }

    flush_landmark_batch(&batch, &mut root, &format!("{id:?}"), mats);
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
