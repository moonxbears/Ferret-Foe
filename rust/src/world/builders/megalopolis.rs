//! Megalopolis (T5/T6) hero landmark builders: Coastal Lighthouse, Observation Dome, Historic Fort, and Carnival Pier.

use crate::world::builders::*;
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::{DEFAULT_CYL_SEGS, StaticMeshBatcher};
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;

pub fn build_megalopolis_landmark(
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
        LandmarkId::CoastalLighthouse => {
            id_xf.add_cyl(&mut batch, [0.0, 12.0, 0.0], 3.4, 5.2, 24.0, 16, [0.0; 3], MaterialKey::LighthouseStripe, true, true);
            id_xf.add_cyl(&mut batch, [0.0, 22.0, 0.0], 5.6, 5.6, 0.6, 16, [0.0; 3], MaterialKey::SteelDark, true, true);
            id_xf.add_cyl(&mut batch, [0.0, 24.0, 0.0], 2.8, 2.8, 3.6, DEFAULT_CYL_SEGS, [0.0; 3], MaterialKey::LampGlow, false, false);

            // Rotating light beam (shadow OFF)
            let mut beam_hub = Node3D::new_alloc();
            beam_hub.set_position(Vector3::new(0.0, 24.0, 0.0));
            add_cached_mesh(
                &mut beam_hub,
                "Beam",
                &mesh_cache.box_unit,
                Vector3::new(0.0, 0.0, 22.0),
                Vector3::new(2.8, 2.8, 44.0),
                Vector3::ZERO,
                &mats.hoard_glow.clone().upcast(),
                false,
            );
            root.add_child(&beam_hub);
            spinners.push(SpinTarget {
                node: beam_hub,
                axis: Vector3::UP,
                speed: 0.7,
            });

            batch_ramp(&mut batch, [-7.0, 0.2, 6.0], [7.0, 11.0, 6.0], 2.4, MaterialKey::Steel);
            batch_ramp(&mut batch, [7.0, 11.0, -5.0], [-5.0, 22.0, -5.0], 2.4, MaterialKey::Steel);
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([13.0, 0.0, 4.0], 0.0),
                12.0,
                4.6,
                10.0,
                0.35,
                3.8,
                3.2,
                MaterialKey::CreamWall,
                MaterialKey::WoodPlank,
                MaterialKey::RoofRed,
                MaterialKey::VentMetal,
            );
            for (mx, mz) in [(11.0, 3.0), (15.0, 3.0), (13.0, 6.0)] {
                props.push(PropSpawn { kind: PropKind::ModelShip, pos: wpos(Vector3::new(mx, 1.0, mz)), yaw, scale: 1.2, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(10.0, 0.3, 12.0)), yaw, landmark: id });
        }
        LandmarkId::ObservationDome => {
            id_xf.add_cyl(&mut batch, [0.0, 1.2, 0.0], 22.0, 23.0, 2.4, 24, [0.0; 3], MaterialKey::Marble, true, true);
            add_cached_mesh(
                &mut root,
                "ObservationDomeGlass",
                &mesh_cache.sphere_16x8,
                Vector3::new(0.0, 12.0, 0.0),
                Vector3::new(44.0, 42.0, 44.0),
                Vector3::ZERO,
                &mats.glass_dome.clone().upcast(),
                false,
            );
            add_interior_lighting(&mut root, Vector3::new(0.0, 7.0, 0.0), Vector3::new(38.0, 22.0, 38.0), 1.5);

            batch_enterable_room(
                &mut batch,
                id_xf,
                14.0,
                4.8,
                14.0,
                0.35,
                4.2,
                3.4,
                MaterialKey::CreamWall,
                MaterialKey::Marble,
                MaterialKey::Steel,
                MaterialKey::VentMetal,
            );
            id_xf.add_cyl(&mut batch, [0.0, 8.8, 0.0], 15.5, 15.5, 0.5, 20, [0.0; 3], MaterialKey::Steel, true, true);
            batch_ramp(&mut batch, [-10.0, 0.4, 12.0], [-10.0, 8.8, -4.0], 2.8, MaterialKey::Steel);

            let mut scope_hub = Node3D::new_alloc();
            scope_hub.set_position(Vector3::new(0.0, 13.0, 0.0));
            add_cached_mesh(
                &mut scope_hub,
                "Telescope",
                &mesh_cache.box_unit,
                Vector3::new(0.0, 1.0, 4.0),
                Vector3::new(2.2, 2.2, 12.0),
                Vector3::new(-0.4, 0.0, 0.0),
                &mats.gold.clone().upcast(),
                false,
            );
            root.add_child(&scope_hub);
            spinners.push(SpinTarget {
                node: scope_hub,
                axis: Vector3::UP,
                speed: 0.35,
            });
            batch_trampoline_pad(&mut batch, [10.0, 0.5, 10.0], 2.4);
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(10.0, 0.9, 10.0)),
                dir: Vector3::UP,
                radius: 2.8,
                power: 30.0,
                label: "DOME SKY LAUNCH!",
                landmark: id,
            });
            for (px, pz) in [(-4.0, 4.0), (4.0, 4.0), (0.0, -5.0)] {
                props.push(PropSpawn { kind: PropKind::PlanetOrb, pos: wpos(Vector3::new(px, 1.2, pz)), yaw, scale: 1.0, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(0.0, 0.4, 16.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(-6.0, 9.2, -4.0)), yaw, landmark: id });
        }
        LandmarkId::HistoricFort => {
            id_xf.add_box(&mut batch, [0.0, 0.3, 0.0], [26.0, 0.6, 26.0], [0.0; 3], MaterialKey::Stone, true, true);
            id_xf.add_box(&mut batch, [0.0, 2.6, 13.0], [18.0, 4.6, 2.6], [0.0; 3], MaterialKey::StoneDark, true, true);
            id_xf.add_box(&mut batch, [0.0, 2.6, -13.0], [18.0, 4.6, 2.6], [0.0; 3], MaterialKey::StoneDark, true, true);
            id_xf.add_box(&mut batch, [13.0, 2.6, 0.0], [2.6, 4.6, 18.0], [0.0; 3], MaterialKey::StoneDark, true, true);
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([0.0, 0.5, -8.5], 0.0),
                12.0,
                4.2,
                7.5,
                0.5,
                3.6,
                2.8,
                MaterialKey::StoneDark,
                MaterialKey::Stone,
                MaterialKey::Stone,
                MaterialKey::VentMetal,
            );
            for (cx, cz, cyaw) in [(-10.0, -5.0, -1.57), (-10.0, 5.0, -1.57), (0.0, 10.5, 0.0)] {
                batch_cannon(&mut batch, [cx, 0.6, cz], cyaw);
                gags.push(GagTrigger {
                    kind: GagKind::Cannon,
                    pos: wpos(Vector3::new(cx, 1.4, cz)),
                    dir: local_dir_to_world(yaw + cyaw, Vector3::new(0.0, 0.62, 1.0)),
                    radius: 3.4,
                    power: 56.0,
                    label: "CANNONBALL FERRET!",
                    landmark: id,
                });
            }
            for (bx, bz) in [(-6.0, 2.0), (-5.0, 3.0), (5.0, 4.0), (6.0, 4.5)] {
                props.push(PropSpawn { kind: PropKind::Cannonball, pos: wpos(Vector3::new(bx, 1.1, bz)), yaw, scale: 1.2, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(2.0, 0.7, 2.0)), yaw, landmark: id });
        }
        LandmarkId::CarnivalPier => {
            id_xf.add_box(&mut batch, [0.0, 0.35, 0.0], [36.0, 0.7, 30.0], [0.0; 3], MaterialKey::WoodPlank, true, true);
            id_xf.add_box(&mut batch, [-4.0, 10.0, -6.0], [1.2, 20.0, 1.4], [0.0, 0.0, -0.22], MaterialKey::BridgeRed, true, true);
            id_xf.add_box(&mut batch, [4.0, 10.0, -6.0], [1.2, 20.0, 1.4], [0.0, 0.0, 0.22], MaterialKey::BridgeRed, true, true);

            let mut wheel = Node3D::new_alloc();
            wheel.set_name("FerrisWheelHub");
            wheel.set_position(Vector3::new(0.0, 19.0, -6.0));
            add_cached_mesh(
                &mut wheel,
                "FerrisRim",
                &mesh_cache.torus_12x6,
                Vector3::ZERO,
                Vector3::new(28.4, 8.5, 28.4),
                Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
                &mats.gold.clone().upcast(),
                false,
            );
            let spoke_mat: Gd<godot::classes::Material> = mats.cream_wall.clone().upcast();
            let blue_mat: Gd<godot::classes::Material> = mats.pastel_blue.clone().upcast();
            let stripe_mat: Gd<godot::classes::Material> = mats.carnival_stripe.clone().upcast();
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                add_cached_mesh(
                    &mut wheel,
                    "Spoke",
                    &mesh_cache.box_unit,
                    Vector3::ZERO,
                    Vector3::new(0.35, 27.6, 0.35),
                    Vector3::new(0.0, 0.0, a),
                    &spoke_mat,
                    false,
                );
                add_cached_mesh(
                    &mut wheel,
                    "Gondola",
                    &mesh_cache.box_unit,
                    Vector3::new(a.cos() * 13.7, a.sin() * 13.7, 0.0),
                    Vector3::new(2.6, 2.2, 2.6),
                    Vector3::ZERO,
                    if i % 2 == 0 { &blue_mat } else { &stripe_mat },
                    false,
                );
            }
            root.add_child(&wheel);
            spinners.push(SpinTarget {
                node: wheel,
                axis: Vector3::BACK,
                speed: 0.42,
            });

            batch_enterable_room(
                &mut batch,
                RoomTransform::new([-12.0, 0.5, 4.0], 0.0),
                9.5,
                4.2,
                8.0,
                0.35,
                3.0,
                2.8,
                MaterialKey::CarnivalStripe,
                MaterialKey::WoodPlank,
                MaterialKey::Gold,
                MaterialKey::VentMetal,
            );
            batch_trampoline_pad(&mut batch, [11.0, 0.7, 6.0], 2.8);
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(11.0, 1.1, 6.0)),
                dir: Vector3::UP,
                radius: 3.2,
                power: 32.0,
                label: "CARNIVAL MEGA BOUNCE!",
                landmark: id,
            });
            for (bx, bz) in [(4.0, 8.0), (6.0, 8.5), (0.0, 10.0), (-4.0, 9.0)] {
                props.push(PropSpawn { kind: PropKind::Balloon, pos: wpos(Vector3::new(bx, 1.8, bz)), yaw, scale: 1.25, landmark: id });
            }
            for (tx, tz) in [(-4.0, 5.0), (4.0, 5.0), (0.0, 12.0)] {
                npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(tx, 0.8, tz)), yaw, landmark: id });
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
