//! Rurban belt hero landmark builders: Botanical Garden, Heritage Amphitheater, and Golf Course Clubhouse.

use crate::world::builders::*;
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::StaticMeshBatcher;
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;

pub fn build_rurban_landmark(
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
        LandmarkId::BotanicalGarden => {
            batch_enterable_room(
                &mut batch,
                id_xf,
                18.0,
                5.2,
                18.0,
                0.35,
                4.2,
                3.6,
                MaterialKey::GlassCyan,
                MaterialKey::Stone,
                MaterialKey::GlassDome,
                MaterialKey::VentMetal,
            );
            add_cached_mesh(
                &mut root,
                "ConservatoryDome",
                &mesh_cache.sphere_16x8,
                Vector3::new(0.0, 5.5, 0.0),
                Vector3::new(21.0, 15.0, 21.0),
                Vector3::ZERO,
                &mats.glass_dome.clone().upcast(),
                false,
            );
            add_interior_lighting(&mut root, Vector3::new(0.0, 5.2, 0.0), Vector3::new(20.0, 14.0, 20.0), 1.4);

            batch_geyser_pad(&mut batch, [0.0; 3], 1.5);
            gags.push(GagTrigger {
                kind: GagKind::Geyser,
                pos: wpos(Vector3::new(0.0, 0.6, 0.0)),
                dir: Vector3::UP,
                radius: 3.2,
                power: 24.0,
                label: "MEGA SPRINKLER BLAST!",
                landmark: id,
            });
            for (px, pz) in [(-5.0, -4.0), (5.0, -4.0), (-5.0, 4.0), (5.0, 4.0), (-14.0, 0.0), (14.0, 0.0)] {
                props.push(PropSpawn { kind: PropKind::PottedPlant, pos: wpos(Vector3::new(px, 0.8, pz)), yaw, scale: 1.2, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(2.0, 0.3, 12.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(-3.0, 0.3, 14.0)), yaw, landmark: id });
        }
        LandmarkId::HeritageAmphitheater => {
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([0.0, 0.0, -10.5], 0.0),
                16.0,
                5.4,
                7.5,
                0.35,
                4.2,
                3.2,
                MaterialKey::WoodPlank,
                MaterialKey::WoodDark,
                MaterialKey::RoofSlate,
                MaterialKey::VentMetal,
            );
            id_xf.add_box(&mut batch, [0.0, 0.7, -2.0], [18.0, 1.4, 9.5], [0.0; 3], MaterialKey::WoodDark, true, true);
            for sx in [-7.5_f32, 7.5_f32] {
                id_xf.add_box(&mut batch, [sx, 3.2, -1.0], [2.6, 4.2, 2.2], [0.0; 3], MaterialKey::SteelDark, true, true);
            }
            for r in 0..4 {
                let d = 7.0 + r as f32 * 4.2;
                id_xf.add_box(
                    &mut batch,
                    [0.0, 0.25 + r as f32 * 0.45, d],
                    [24.0 + r as f32 * 3.0, 0.5 + r as f32 * 0.9, 3.2],
                    [0.0; 3],
                    MaterialKey::FoliageMeadow,
                    true,
                    true,
                );
            }
            gags.push(GagTrigger {
                kind: GagKind::SonicAmp,
                pos: wpos(Vector3::new(0.0, 1.6, -1.5)),
                dir: local_dir_to_world(yaw, Vector3::new(0.0, 0.5, 1.0)),
                radius: 16.0,
                power: 32.0,
                label: "SONIC BOOM CONCERT CRASH!",
                landmark: id,
            });
            for (ix, iz) in [(-3.0, -1.0), (0.0, -1.0), (3.0, -1.0)] {
                props.push(PropSpawn { kind: PropKind::Instrument, pos: wpos(Vector3::new(ix, 2.0, iz)), yaw, scale: 1.0, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Musician, pos: wpos(Vector3::new(-2.0, 1.6, -3.5)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Musician, pos: wpos(Vector3::new(2.5, 1.6, -3.5)), yaw, landmark: id });
            for (tx, tz) in [(-5.0, 8.0), (0.0, 8.0), (5.0, 8.0), (-3.0, 12.5), (3.0, 12.5)] {
                npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(tx, 1.2, tz)), yaw, landmark: id });
            }
        }
        LandmarkId::GolfCourseClubhouse => {
            batch_enterable_room(
                &mut batch,
                RoomTransform::new([-6.0, 0.0, -8.0], 0.0),
                14.0,
                4.8,
                11.0,
                0.35,
                3.6,
                3.0,
                MaterialKey::CreamWall,
                MaterialKey::WoodPlank,
                MaterialKey::RoofRed,
                MaterialKey::VentMetal,
            );
            id_xf.add_cyl(&mut batch, [12.0, 0.08, 6.0], 14.0, 14.0, 0.16, 16, [0.0; 3], MaterialKey::FoliageMeadow, false, false);
            id_xf.add_box(&mut batch, [12.0, 2.5, 6.0], [0.12, 5.0, 0.12], [0.0; 3], MaterialKey::Steel, false, false);
            id_xf.add_box(&mut batch, [12.6, 4.4, 6.0], [1.2, 0.8, 0.08], [0.0; 3], MaterialKey::VelvetRed, false, false);

            for row in 0..3 {
                let count = 3 - row;
                for i in 0..count {
                    props.push(PropSpawn {
                        kind: PropKind::GolfBall,
                        pos: wpos(Vector3::new(6.0 + i as f32 * 0.95 + row as f32 * 0.48, 0.6 + row as f32 * 0.8, 6.0)),
                        yaw,
                        scale: 1.5,
                        landmark: id,
                    });
                }
            }
            for (gx, gz) in [(10.0, 9.0), (14.0, 4.0)] {
                props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(gx, 0.5, gz)), yaw, scale: 1.0, landmark: id });
            }
            npcs.push(NpcSpawn { role: NpcRole::Patron, pos: wpos(Vector3::new(3.0, 0.2, 10.0)), yaw, landmark: id });
            npcs.push(NpcSpawn { role: NpcRole::Tourist, pos: wpos(Vector3::new(14.0, 0.2, 11.0)), yaw, landmark: id });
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
