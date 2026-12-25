//! Frontier (PLSS) hero landmark builders: Fire Lookout, Campground, Lodge, Cave Mine, and Scenic Falls.

use crate::world::builders::*;
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::{LOW_POLY_CYL_SEGS, StaticMeshBatcher};
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;

pub fn build_frontier_landmark(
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
    let wdir = |l: Vector3| local_dir_to_world(yaw, l);
    let id_xf = RoomTransform::IDENTITY;

    match id {
        LandmarkId::FireLookout => {
            for (sx, sz) in [(-3.0, -3.0), (3.0, -3.0), (-3.0, 3.0), (3.0, 3.0)] {
                id_xf.add_box(&mut batch, [sx, 5.5, sz], [0.65, 11.0, 0.65], [0.0; 3], MaterialKey::WoodDark, true, true);
            }
            batch_ramp(&mut batch, [-4.5, 0.2, 6.0], [4.5, 5.5, 6.0], 2.4, MaterialKey::WoodPlank);
            batch_ramp(&mut batch, [4.5, 5.5, 4.2], [-4.5, 11.0, 4.2], 2.4, MaterialKey::WoodPlank);
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([0.0, 11.0, 0.0], 0.0),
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
            );
            id_xf.add_box(&mut batch, [0.0, 11.0, 0.0], [9.6, 0.25, 9.6], [0.0; 3], MaterialKey::WoodDark, false, false);
            batch_ramp(&mut batch, [8.5, 0.0, -6.0], [8.5, 4.4, 8.0], 3.6, MaterialKey::WoodPlank);
            batch_trampoline_pad(&mut batch, [8.5, 0.1, -9.0], 2.4);

            for (px, pz) in [(-14.0, -10.0), (14.0, -8.0), (-12.0, 12.0), (15.0, 10.0)] {
                spawn_batched_tree(&mut root, &mut batch, Vector3::new(px, 0.0, pz), 1.35, true, None, mats, mesh_cache);
            }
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
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(1.5, 0.2, 10.0)), yaw, landmark: id });
        }
        LandmarkId::PineRidgeCampground => {
            for (cx, cz, cyaw) in [(-12.0, -8.0, 0.6), (12.0, -8.0, -0.6), (0.0, -15.0, 0.0)] {
                batch_enterable_room(
                    &mut batch,
                    RoomTransform::new([cx, 0.0, cz], cyaw),
                    7.4,
                    3.4,
                    6.4,
                    0.35,
                    2.2,
                    2.4,
                    MaterialKey::WoodLog,
                    MaterialKey::WoodPlank,
                    MaterialKey::RoofSlate,
                    MaterialKey::VentMetal,
                );
            }
            id_xf.add_cyl(&mut batch, [0.0, 0.35, 0.0], 2.0, 2.2, 0.7, 12, [0.0; 3], MaterialKey::StoneDark, true, true);
            add_cached_mesh(
                &mut root,
                "Ember",
                &mesh_cache.sphere_12x6,
                Vector3::new(0.0, 0.85, 0.0),
                Vector3::new(2.2, 1.8, 2.2),
                Vector3::ZERO,
                &mats.apple_red.clone().upcast(),
                false,
            );
            for (tx, tz, key) in [(-8.0, 7.0, MaterialKey::PastelBlue), (8.0, 7.0, MaterialKey::PastelYellow)] {
                id_xf.add_cyl(&mut batch, [tx, 1.4, tz], 0.1, 2.4, 2.8, LOW_POLY_CYL_SEGS, [0.0; 3], key, true, false);
            }
            for (px, pz) in [(-20.0, -4.0), (20.0, -4.0), (-18.0, 14.0), (18.0, 14.0), (-6.0, -24.0), (6.0, -24.0)] {
                spawn_batched_tree(&mut root, &mut batch, Vector3::new(px, 0.0, pz), 1.25, true, None, mats, mesh_cache);
            }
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
            for (tx, tz) in [(-5.0, 9.0), (5.0, 9.0), (0.0, 12.0)] {
                npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(tx, 0.2, tz)), yaw, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Chicken, pos: wpos(Vector3::new(2.5, 0.2, 5.5)), yaw, landmark: id });
        }
        LandmarkId::WildernessLodge => {
            batch_enterable_room(
                &mut batch,
                id_xf,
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
            );
            id_xf.add_box(&mut batch, [-5.0, 8.8, 0.0], [11.5, 0.5, 16.0], [0.0, 0.0, 0.48], MaterialKey::RoofSlate, true, true);
            id_xf.add_box(&mut batch, [5.0, 8.8, 0.0], [11.5, 0.5, 16.0], [0.0, 0.0, -0.48], MaterialKey::RoofSlate, true, true);
            id_xf.add_box(&mut batch, [0.0, 3.2, -5.8], [4.2, 6.4, 1.8], [0.0; 3], MaterialKey::Stone, true, true);
            id_xf.add_box(&mut batch, [0.0, 0.2, 9.0], [15.0, 0.4, 4.5], [0.0; 3], MaterialKey::WoodDark, true, true);
            for (px, pz) in [(-14.0, 6.0), (14.0, 6.0), (-15.0, -9.0), (15.0, -9.0)] {
                spawn_batched_tree(&mut root, &mut batch, Vector3::new(px, 0.0, pz), 1.3, true, None, mats, mesh_cache);
            }
            for (px, pz) in [(-4.0, 0.0), (0.0, 0.0), (4.0, 0.0), (-4.0, 3.0), (4.0, 3.0)] {
                props.push(PropSpawn { kind: PropKind::HayBale, pos: wpos(Vector3::new(px, 0.8, pz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::MarbleBust, pos: wpos(Vector3::new(0.0, 1.8, -3.5)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(2.5, 1.2, 8.5)), yaw, scale: 1.0, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Farmer, pos: wpos(Vector3::new(3.0, 0.4, 12.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(-3.0, 0.4, 13.0)), yaw, landmark: id });
        }
        LandmarkId::HistoricCaveMine => {
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([0.0, 0.0, -6.0], 0.0),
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
            );
            for (cx, cy, cz, h) in [
                (-4.2, 1.2, -10.0, 2.8),
                (4.1, 1.4, -8.0, 3.2),
                (-3.8, 1.0, -3.0, 2.2),
                (4.0, 1.1, -13.0, 2.6),
            ] {
                id_xf.add_cyl(
                    &mut batch,
                    [cx, cy, cz],
                    0.08,
                    0.55,
                    h,
                    6,
                    [0.18, 0.0, cx.signum() * 0.28],
                    MaterialKey::CrystalCyan,
                    false,
                    false,
                );
            }
            for sx in [-0.75_f32, 0.75_f32] {
                id_xf.add_box(&mut batch, [sx, 0.34, 4.0], [0.14, 0.14, 34.0], [0.0; 3], MaterialKey::Steel, false, false);
            }
            id_xf.add_box(&mut batch, [-3.8, 2.4, 5.2], [0.9, 4.8, 0.9], [0.0; 3], MaterialKey::WoodDark, true, true);
            id_xf.add_box(&mut batch, [3.8, 2.4, 5.2], [0.9, 4.8, 0.9], [0.0; 3], MaterialKey::WoodDark, true, true);
            id_xf.add_box(&mut batch, [0.0, 4.8, 5.2], [8.8, 0.9, 1.0], [0.0; 3], MaterialKey::WoodDark, true, true);

            for (bx, bz) in [(-2.6, 8.0), (2.6, 9.0), (0.0, 14.0), (2.8, -4.0)] {
                props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(bx, 0.8, bz)), yaw, scale: 1.0, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(4.5, 0.2, 12.0)), yaw, landmark: id });
        }
        LandmarkId::ScenicFallsViewpoint => {
            id_xf.add_box(&mut batch, [0.0, 0.4, 0.0], [16.0, 0.8, 12.0], [0.0; 3], MaterialKey::WoodPlank, true, true);
            batch_fence_line(&mut batch, Vector3::new(-8.0, 0.6, 6.0), Vector3::new(8.0, 0.6, 6.0));
            for (fx, w) in [(-10.0_f32, 7.5_f32), (10.0_f32, 8.2_f32)] {
                id_xf.add_box(&mut batch, [fx, 10.0, -14.0], [w + 4.0, 24.0, 5.0], [0.0; 3], MaterialKey::StoneDark, true, true);
                id_xf.add_shader_box(&mut batch, [fx, 10.5, -10.8], [w, 22.0, 0.8], [0.0; 3], SHADER_WATER_WATERFALL_SLOT, false);
            }
            id_xf.add_shader_cyl(&mut batch, [0.0, 0.12, -8.0], 14.0, 14.0, 0.3, 16, SHADER_WATER_POOL_SLOT, false);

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
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(0.0, 0.8, 3.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(4.5, 0.8, 2.0)), yaw, landmark: id });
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
