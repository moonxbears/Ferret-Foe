//! Urban (T4) hero landmark builders: City Art Museum, Fountain Square, Planetarium,
//! Clock Tower, Marina, Seafood Market, and Aquarium.

use crate::world::builders::*;
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::{DEFAULT_CYL_SEGS, StaticMeshBatcher};
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;

pub fn build_urban_landmark(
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
    let mut spinners = Vec::new();

    let spec = id.spec();
    let hoard_local = Vector3::new(spec.hoard_offset[0], spec.hoard_offset[1], spec.hoard_offset[2]);
    let wpos = |l: Vector3| local_to_world(origin, yaw, l);
    let id_xf = RoomTransform::IDENTITY;

    match id {
        LandmarkId::Planetarium => {
            batch_enterable_room(
                &mut batch,
                id_xf,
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
            );
            add_cached_mesh(
                &mut root,
                "PlanetariumDome",
                &mesh_cache.sphere_16x8,
                Vector3::new(0.0, 6.2, 0.0),
                Vector3::new(20.4, 12.0, 20.4),
                Vector3::ZERO,
                &mats.steel_dark.clone().upcast(),
                true,
            );
            batch_trampoline_pad(&mut batch, [0.0, 0.2, 2.0], 2.8);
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
            npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(-3.0, 0.3, 12.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(4.0, 0.3, 12.0)), yaw, landmark: id });
        }
        LandmarkId::CityArtMuseum => {
            let w = 28.0_f32;
            let h = 11.2_f32;
            let d = 22.0_f32;

            add_interior_lighting(&mut root, Vector3::new(0.0, 6.2, 0.5), Vector3::new(w, h + 1.0, d), 1.8);

            id_xf.add_box(&mut batch, [0.0, 0.14, 0.0], [w, 0.28, d], [0.0; 3], MaterialKey::MuseumFloor, false, true);
            id_xf.add_box(&mut batch, [0.0, h, 0.0], [w + 1.2, 0.5, d + 1.2], [0.0; 3], MaterialKey::Marble, true, true);
            id_xf.add_box(&mut batch, [0.0, h * 0.5, -d * 0.5], [w, h, 0.6], [0.0; 3], MaterialKey::CreamWall, true, true);
            id_xf.add_box(&mut batch, [-w * 0.5, h * 0.5, 0.0], [0.6, h, d], [0.0; 3], MaterialKey::CreamWall, true, true);
            id_xf.add_box(&mut batch, [w * 0.5, h * 0.5, 7.0], [0.6, h, 8.0], [0.0; 3], MaterialKey::CreamWall, true, true);
            id_xf.add_box(&mut batch, [w * 0.5, h * 0.5, -7.0], [0.6, h, 8.0], [0.0; 3], MaterialKey::CreamWall, true, true);
            id_xf.add_box(&mut batch, [w * 0.5, 8.2, 0.0], [0.6, 6.0, 6.0], [0.0; 3], MaterialKey::CreamWall, true, true);

            id_xf.add_box(&mut batch, [-11.5, h * 0.5, d * 0.5], [5.0, h, 0.7], [0.0; 3], MaterialKey::Marble, true, true);
            id_xf.add_box(&mut batch, [11.5, h * 0.5, d * 0.5], [5.0, h, 0.7], [0.0; 3], MaterialKey::Marble, true, true);
            id_xf.add_box(&mut batch, [0.0, h - 1.1, d * 0.5], [18.0, 2.2, 0.7], [0.0; 3], MaterialKey::Marble, true, true);

            // Thin window mullions skip shadow casting
            for mx in [-6.0_f32, -2.0, 2.0, 6.0] {
                id_xf.add_box(&mut batch, [mx, h * 0.5, d * 0.5], [0.22, h - 2.0, 0.22], [0.0; 3], MaterialKey::MarbleDark, false, false);
            }
            for my in [4.2_f32, 7.2] {
                id_xf.add_box(&mut batch, [0.0, my, d * 0.5], [18.2, 0.20, 0.22], [0.0; 3], MaterialKey::MarbleDark, false, false);
            }

            for cx in [-10.0_f32, -6.2, 6.2, 10.0] {
                for cz in [-7.6_f32, 2.2] {
                    id_xf.add_cyl(&mut batch, [cx, 5.2, cz], 0.55, 0.62, 10.4, DEFAULT_CYL_SEGS, [0.0; 3], MaterialKey::Marble, true, true);
                    id_xf.add_box(&mut batch, [cx, 10.2, cz], [1.5, 0.5, 1.5], [0.0; 3], MaterialKey::MarbleDark, false, false);
                }
            }

            id_xf.add_box(&mut batch, [-9.5, 4.5, -5.0], [8.2, 0.4, 11.2], [0.0; 3], MaterialKey::Marble, true, true);
            id_xf.add_box(&mut batch, [-5.6, 5.2, -5.0], [0.3, 1.1, 11.2], [0.0; 3], MaterialKey::MarbleDark, false, false);
            batch_ramp(&mut batch, [-11.5, 0.28, 7.8], [-11.5, 4.5, 0.6], 2.4, MaterialKey::Marble);

            // Framed paintings (thin wall trims -> shadow OFF)
            for (px, py, pz, ry, pkey) in [
                (-8.0, 3.2, -10.55, 0.0, MaterialKey::PastelYellow),
                (-3.0, 3.4, -10.55, 0.0, MaterialKey::PastelCoral),
                (3.0, 3.2, -10.55, 0.0, MaterialKey::PastelBlue),
                (8.5, 3.4, -10.55, 0.0, MaterialKey::PastelMint),
                (-13.55, 3.0, -3.5, std::f32::consts::FRAC_PI_2, MaterialKey::PastelCoral),
                (-13.55, 3.0, 3.5, std::f32::consts::FRAC_PI_2, MaterialKey::PastelBlue),
            ] {
                id_xf.add_box(&mut batch, [px, py, pz], [2.8, 3.2, 0.16], [0.0, ry, 0.0], MaterialKey::Gold, false, false);
                id_xf.add_box(
                    &mut batch,
                    [px, py, pz + if ry == 0.0 { 0.06 } else { 0.0 }],
                    [2.3, 2.7, 0.14],
                    [0.0, ry, 0.0],
                    pkey,
                    false,
                    false,
                );
            }

            for (bx, bz, bh) in [(0.0, 0.0, 1.35), (-4.2, -1.8, 1.15), (4.4, -1.6, 1.15)] {
                batch_pedestal(&mut batch, [bx, 0.28, bz], bh);
                props.push(PropSpawn {
                    kind: PropKind::MarbleBust,
                    pos: wpos(Vector3::new(bx, 0.28 + bh + 0.55, bz)),
                    yaw: yaw + 0.3,
                    scale: 1.15,
                    landmark: id,
                });
            }

            for (sx, sz) in [(-2.4, -1.8), (2.4, -1.8), (-2.4, 2.2), (2.4, 2.2)] {
                props.push(PropSpawn { kind: PropKind::VelvetStanchion, pos: wpos(Vector3::new(sx, 0.72, sz)), yaw, scale: 1.0, landmark: id });
            }
            for (gx, gz) in [(-8.6, 4.4), (8.6, 4.2)] {
                props.push(PropSpawn { kind: PropKind::GlassCase, pos: wpos(Vector3::new(gx, 0.9, gz)), yaw, scale: 1.0, landmark: id });
            }
            for (cx, cz) in [(1.8, 3.6), (-5.2, 2.8)] {
                props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(cx, 0.55, cz)), yaw, scale: 1.0, landmark: id });
            }
            for px in [-9.8_f32, 9.8] {
                props.push(PropSpawn { kind: PropKind::PottedPlant, pos: wpos(Vector3::new(px, 0.8, 8.6)), yaw, scale: 1.0, landmark: id });
            }

            npcs.push(NpcSpawn { role: NpcRole::MuseumGuard, pos: wpos(Vector3::new(5.8, 0.35, 3.2)), yaw: yaw - 0.8, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(-5.8, 0.35, 4.0)), yaw: yaw + 0.6, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(4.2, 0.35, 6.2)), yaw: yaw - 1.2, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(-1.8, 0.35, -5.6)), yaw: yaw + 0.2, landmark: id });
        }
        LandmarkId::FountainSquare => {
            id_xf.add_box(&mut batch, [0.0, 0.12, 0.0], [34.0, 0.24, 34.0], [0.0; 3], MaterialKey::Marble, false, true);
            id_xf.add_cyl(&mut batch, [0.0, 0.7, 0.0], 7.8, 8.2, 1.2, 20, [0.0; 3], MaterialKey::Marble, true, true);
            id_xf.add_shader_cyl(&mut batch, [0.0, 0.85, 0.0], 7.0, 7.0, 0.8, 16, SHADER_WATER_POOL_SLOT, false);
            id_xf.add_cyl(&mut batch, [0.0, 2.5, 0.0], 1.4, 2.0, 3.6, DEFAULT_CYL_SEGS, [0.0; 3], MaterialKey::MarbleDark, true, true);
            batch_geyser_pad(&mut batch, [0.0, 2.0, 0.0], 2.4);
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
            for (tx, tz) in [(-9.5, 0.0), (9.5, 0.0), (0.0, 10.5)] {
                npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(tx, 0.3, tz)), yaw, landmark: id });
            }
        }
        LandmarkId::ClockTowerPlaza => {
            id_xf.add_box(&mut batch, [0.0, 0.12, 0.0], [28.0, 0.24, 28.0], [0.0; 3], MaterialKey::Stone, false, true);
            batch_enterable_room(
                &mut batch,
                id_xf,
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
            );
            id_xf.add_cyl(&mut batch, [0.0, 18.8, 0.0], 0.3, 6.2, 9.0, 12, [0.0; 3], MaterialKey::RoofSlate, true, false);
            for (fx, fz, ry) in [(0.0, 5.3, 0.0), (0.0, -5.3, 0.0), (5.3, 0.0, 1.57), (-5.3, 0.0, 1.57)] {
                id_xf.add_box(&mut batch, [fx, 11.4, fz], [3.6, 3.6, 0.25], [0.0, ry, 0.0], MaterialKey::CreamWall, false, false);
            }
            batch_ramp(&mut batch, [-3.0, 0.3, 3.0], [3.0, 6.2, 3.0], 2.2, MaterialKey::WoodPlank);
            batch_ramp(&mut batch, [3.0, 6.2, -3.0], [-3.0, 12.0, -3.0], 2.2, MaterialKey::WoodPlank);
            id_xf.add_box(&mut batch, [0.0, 11.9, -2.5], [8.8, 0.3, 4.0], [0.0; 3], MaterialKey::WoodDark, true, true);

            let mut gear = Node3D::new_alloc();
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
            );
            root.add_child(&gear);
            spinners.push(SpinTarget {
                node: gear,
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
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(0.0, 0.3, 10.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(-8.0, 0.3, 6.0)), yaw, landmark: id });
        }
        LandmarkId::SeafoodMarket => {
            id_xf.add_box(&mut batch, [0.0, 0.25, 0.0], [30.0, 0.5, 22.0], [0.0; 3], MaterialKey::WoodPlank, true, true);
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([0.0, 0.4, -4.5], 0.0),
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
            );
            for cx in [-6.5_f32, -2.0, 2.5, 7.0] {
                props.push(PropSpawn { kind: PropKind::SeafoodCrate, pos: wpos(Vector3::new(cx, 1.0, 4.5)), yaw, scale: 1.0, landmark: id });
                props.push(PropSpawn { kind: PropKind::FloppyFish, pos: wpos(Vector3::new(cx, 1.75, 4.5)), yaw, scale: 1.2, landmark: id });
                props.push(PropSpawn { kind: PropKind::FloppyFish, pos: wpos(Vector3::new(cx + 0.6, 1.9, 4.8)), yaw, scale: 1.0, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Shopper, pos: wpos(Vector3::new(-5.0, 0.6, 8.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(6.0, 0.6, 8.0)), yaw, landmark: id });
        }
        LandmarkId::BoardwalkMarina => {
            id_xf.add_box(&mut batch, [0.0, 0.35, 0.0], [32.0, 0.7, 16.0], [0.0; 3], MaterialKey::WoodPlank, true, true);
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([-8.0, 0.5, -5.0], 0.0),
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
            );
            for sx in [-8.0_f32, 0.0, 8.0] {
                id_xf.add_box(&mut batch, [sx, 0.25, 13.0], [2.2, 0.5, 12.0], [0.0; 3], MaterialKey::WoodDark, true, true);
            }
            batch_trampoline_pad(&mut batch, [11.0, 0.7, 4.0], 2.2);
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
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(0.0, 0.8, 4.0)), yaw, landmark: id });
        }
        LandmarkId::Aquarium => {
            batch_enterable_room(
                &mut batch,
                id_xf,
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
            );
            add_interior_lighting(&mut root, Vector3::new(0.0, 3.6, 0.0), Vector3::new(22.0, 8.0, 18.0), 1.35);

            id_xf.add_box(&mut batch, [0.0, 2.8, -2.5], [10.0, 5.2, 4.4], [0.0; 3], MaterialKey::GlassCyan, false, true);
            id_xf.add_shader_box(&mut batch, [0.0, 2.8, -2.5], [9.2, 4.6, 3.8], [0.0; 3], SHADER_WATER_POOL_SLOT, false);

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
            npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(-6.0, 0.3, 4.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(6.0, 0.3, 4.0)), yaw, landmark: id });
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
