//! Rurban belt hero landmark builders: Botanical Garden, Heritage Amphitheater, and Golf Course Clubhouse.

use crate::world::builders::{
    GagKind, GagTrigger, HoardDenInfo, LandmarkGameplaySpawns, NpcActivity, NpcRole, NpcSpawn,
    PropKind, PropSpawn, VIS_RANGE_BUILDING_M, add_box_part, add_cached_mesh, add_cyl_part,
    add_enterable_room, add_geyser_pad, add_interior_lighting, attach_landmark_room_interior,
    build_hoard_den_node, local_dir_to_world, local_to_world, mat_ref,
};
use crate::world::catalog::{CatalogAssetId, CatalogLibrary, CatalogPlacement};
use crate::world::interiors::builder::collect_interior_prop_spawns;
use crate::world::interiors::{BuildingArchetype, ExclusionBox, InteriorSpec, generate_interior};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;

const ROOM_FLOOR_TOP_Y_M: f32 = 0.24;
const STAGE_DECK_TOP_Y_M: f32 = 1.4;
const PUTTING_GREEN_TOP_Y_M: f32 = 0.16;
#[cfg(test)]
const CONSERVATORY_HALF_EXTENT_M: f32 = 9.0;
#[cfg(test)]
const CONSERVATORY_ROOF_TOP_Y_M: f32 = 5.56;
const CONSERVATORY_RING_Y_M: f32 = 5.81;
const CONSERVATORY_RING_R_TOP_M: f32 = 8.55;
const CONSERVATORY_RING_R_BOT_M: f32 = 8.65;
const CONSERVATORY_RING_HEIGHT_M: f32 = 0.50;
const CONSERVATORY_DOME_BASE_Y_M: f32 = 6.02;
const CONSERVATORY_DOME_RADIUS_M: f32 = 8.50;
const CONSERVATORY_DOME_HEIGHT_M: f32 = 8.20;
const CONSERVATORY_DOME_RADIAL_SEGS: i32 = 24;

fn add_socket_marker(parent: &mut Gd<Node3D>, name: &str, local_pos: Vector3) {
    let mut marker = Node3D::new_alloc();
    marker.set_name(name);
    marker.set_position(local_pos);
    parent.add_child(&marker);
}

fn conservatory_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::BotanicalConservatory,
        18.0,
        5.2 - ROOM_FLOOR_TOP_Y_M,
        18.0,
        0.35,
        4.2,
        3.6,
        true,
        0x4C4D_000A,
    )
    .with_exclusions(vec![
        ExclusionBox::from_center_size([0.0, 1.5, 0.0], [4.4, 3.0, 4.4]),
        ExclusionBox::from_center_size([6.0, 0.9, -7.0], [2.6, 2.2, 2.6]),
    ])
}

fn backstage_hall_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::BackstageHall,
        16.0,
        5.4 - ROOM_FLOOR_TOP_Y_M,
        7.5,
        0.35,
        4.2,
        3.2,
        true,
        0x4C4D_000B,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, 0.0],
        [2.6, 2.2, 2.6],
    )])
}

fn clubhouse_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::GolfClubhouse,
        14.0,
        4.8 - ROOM_FLOOR_TOP_Y_M,
        11.0,
        0.35,
        3.6,
        3.0,
        true,
        0x4C4D_000C,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [-2.0, 0.9, -1.0],
        [2.6, 2.2, 2.6],
    )])
}

pub fn build_rurban_static(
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
        LandmarkId::BotanicalGarden => {
            let mut conservatory = add_enterable_room(
                &mut root,
                "ConservatoryBase",
                Vector3::ZERO,
                0.0,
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
                mats,
            );
            let conservatory_spec = conservatory_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut conservatory,
                Vector3::ZERO,
                0.0,
                "Interior",
                "ConservatoryBaseObjects",
                &conservatory_spec,
                ROOM_FLOOR_TOP_Y_M,
                false,
                mats,
                catalog,
            )?;
            let stone = mat_ref(mats, MaterialKey::Stone);
            add_cyl_part(
                &mut root,
                "ConservatoryDomeRing",
                Vector3::new(0.0, CONSERVATORY_RING_Y_M, 0.0),
                CONSERVATORY_RING_R_TOP_M,
                CONSERVATORY_RING_R_BOT_M,
                CONSERVATORY_RING_HEIGHT_M,
                CONSERVATORY_DOME_RADIAL_SEGS,
                Vector3::ZERO,
                &stone,
                true,
                true,
                0.0,
            );
            add_cached_mesh(
                &mut root,
                "ConservatoryDome",
                &mesh_cache.hemisphere_24x10,
                Vector3::new(0.0, CONSERVATORY_DOME_BASE_Y_M, 0.0),
                Vector3::new(
                    CONSERVATORY_DOME_RADIUS_M * 2.0,
                    CONSERVATORY_DOME_HEIGHT_M,
                    CONSERVATORY_DOME_RADIUS_M * 2.0,
                ),
                Vector3::ZERO,
                &mats.glass_dome.clone().upcast(),
                false,
                0.0,
            );
            add_interior_lighting(
                &mut root,
                Vector3::new(0.0, 5.2, 0.0),
                Vector3::new(20.0, 14.0, 20.0),
                1.4,
            );
            add_geyser_pad(&mut root, "CenterSprinkler", Vector3::ZERO, 1.5, catalog)?;
            add_socket_marker(&mut root, "TieInSocket_SprinklerPlaza", Vector3::new(0.0, 0.2, 11.5));
        }
        LandmarkId::HeritageAmphitheater => {
            let mut backstage = add_enterable_room(
                &mut root,
                "BackstageHall",
                Vector3::new(0.0, 0.0, -10.5),
                0.0,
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
                mats,
            );
            let backstage_spec = backstage_hall_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut backstage,
                Vector3::new(0.0, 0.0, -10.5),
                0.0,
                "Interior",
                "BackstageHallObjects",
                &backstage_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            let meadow = mat_ref(mats, MaterialKey::FoliageMeadow);
            add_box_part(
                &mut root,
                "StageDeck",
                Vector3::new(0.0, 0.7, -2.0),
                Vector3::new(18.0, 1.4, 9.5),
                Vector3::ZERO,
                &wood_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            for (name, sx) in [("SpeakerStackWest", -7.5_f32), ("SpeakerStackEast", 7.5_f32)] {
                let stack = catalog.instantiate(
                    &CatalogPlacement::new(
                        CatalogAssetId::StageSpeakerStack,
                        [sx, STAGE_DECK_TOP_Y_M, -1.0],
                        0.0,
                    ),
                    name,
                )?;
                root.add_child(&stack);
            }
            for r in 0..4 {
                let d = 7.0 + r as f32 * 4.2;
                add_box_part(
                    &mut root,
                    &format!("BleacherRow_{:02}", r + 1),
                    Vector3::new(0.0, 0.25 + r as f32 * 0.45, d),
                    Vector3::new(24.0 + r as f32 * 3.0, 0.5 + r as f32 * 0.9, 3.2),
                    Vector3::ZERO,
                    &meadow,
                    true,
                    true,
                    VIS_RANGE_BUILDING_M,
                );
            }
            add_socket_marker(&mut root, "TieInSocket_MegaAmp", Vector3::new(0.0, 1.6, -1.5));
        }
        LandmarkId::GolfCourseClubhouse => {
            let mut clubhouse = add_enterable_room(
                &mut root,
                "ClubhouseBuilding",
                Vector3::new(-6.0, 0.0, -8.0),
                0.0,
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
                mats,
            );
            let clubhouse_spec = clubhouse_interior_spec();
            attach_landmark_room_interior(
                &mut root,
                &mut clubhouse,
                Vector3::new(-6.0, 0.0, -8.0),
                0.0,
                "Interior",
                "ClubhouseBuildingObjects",
                &clubhouse_spec,
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            let meadow = mat_ref(mats, MaterialKey::FoliageMeadow);
            add_cyl_part(
                &mut root,
                "PuttingGreen",
                Vector3::new(12.0, 0.08, 6.0),
                14.0,
                14.0,
                0.16,
                16,
                Vector3::ZERO,
                &meadow,
                false,
                false,
                VIS_RANGE_BUILDING_M,
            );
            let flagstick = catalog.instantiate(
                &CatalogPlacement::new(
                    CatalogAssetId::GolfFlagstick,
                    [12.0, PUTTING_GREEN_TOP_Y_M, 6.0],
                    0.0,
                ),
                "GolfFlagstick",
            )?;
            root.add_child(&flagstick);
            add_socket_marker(&mut root, "TieInSocket_CartPath", Vector3::new(4.5, 0.08, 12.0));
        }
        _ => {}
    }

    build_hoard_den_node(&mut root, hoard_local, catalog)?;
    Ok(root)
}

pub fn collect_rurban_spawns(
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
        LandmarkId::BotanicalGarden => {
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
            props.push(PropSpawn { kind: PropKind::PicnicBasket, pos: wpos(Vector3::new(-8.0, 0.5, 11.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(9.5, 0.6, 11.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(7.5, 0.55, 12.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-3.5, 0.5, 12.0)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&conservatory_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::ZERO,
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(-6.8, 0.24, 0.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(6.8, 0.24, -6.4)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.08, 12.2)), yaw + 0.6, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(6.8, 0.24, 6.2)), yaw - 0.5, id));
        }
        LandmarkId::HeritageAmphitheater => {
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
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-10.0, 0.6, 4.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(-4.0, 0.65, 6.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::RedSoloCupProp, pos: wpos(Vector3::new(4.2, 0.6, 6.0)), yaw, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::Balloon, pos: wpos(Vector3::new(-9.0, 1.6, -1.0)), yaw, scale: 1.2, landmark: id });
            props.push(PropSpawn { kind: PropKind::Balloon, pos: wpos(Vector3::new(9.0, 1.6, -1.0)), yaw, scale: 1.2, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&backstage_hall_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(0.0, 0.0, -10.5),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(-2.0, 1.6, -3.5)), yaw, id));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(2.5, 1.6, -3.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, -9.2)), yaw, id));
            for (tx, tz) in [(-5.0, 8.0), (0.0, 8.0), (5.0, 8.0), (-3.0, 12.5), (3.0, 12.5)] {
                npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::Hangout, wpos(Vector3::new(tx, 1.2, tz)), yaw, id));
            }
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.08, 4.8)), yaw - 0.8, id));
        }
        LandmarkId::GolfCourseClubhouse => {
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
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-0.5, 0.6, -1.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(-5.5, 0.6, -1.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::SoccerBall, pos: wpos(Vector3::new(15.5, 0.6, 12.0)), yaw, scale: 1.1, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&clubhouse_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-6.0, 0.0, -8.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Patron, NpcActivity::BuildingRoam, wpos(Vector3::new(-6.0, 0.24, -6.2)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(16.0, 0.16, 12.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(-5.0, 0.2, 0.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(2.0, 0.08, 4.0)), yaw - 0.6, id));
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
    fn conservatory_hemisphere_dome_seats_above_roof_within_base_footprint() {
        assert!(CONSERVATORY_DOME_BASE_Y_M >= CONSERVATORY_ROOF_TOP_Y_M - 0.10);
        assert!(CONSERVATORY_DOME_RADIUS_M <= CONSERVATORY_HALF_EXTENT_M);
        assert!(CONSERVATORY_RING_Y_M - CONSERVATORY_RING_HEIGHT_M * 0.5 >= CONSERVATORY_ROOF_TOP_Y_M - 0.01);
        assert!(CONSERVATORY_DOME_RADIUS_M <= CONSERVATORY_RING_R_TOP_M);
    }

    #[test]
    fn rurban_interior_specs_populate_rooms_furniture_and_props() {
        let cases = [
            ("BotanicalGarden", conservatory_interior_spec()),
            ("HeritageAmphitheater", backstage_hall_interior_spec()),
            ("GolfCourseClubhouse", clubhouse_interior_spec()),
        ];
        for (label, spec) in cases {
            let plan = generate_interior(&spec);
            assert!(!plan.rooms.is_empty(), "{label}: empty rooms");
            assert!(!plan.placements.is_empty(), "{label}: empty placements");
            assert!(!plan.prop_slots.is_empty(), "{label}: empty prop slots");
        }
    }
}
