//! Megalopolis (T5/T6) hero landmark builders: Coastal Lighthouse, Observation Dome, Historic Fort,
//! Carnival Pier, and Metro Skybridge Plaza.

use crate::world::builders::{
    AirVentDuctSpec, GagKind, GagTrigger, HoardDenInfo, LandmarkGameplaySpawns, NpcActivity,
    NpcRole, NpcSpawn, PropKind, PropSpawn, SpinnerSpec, VENT_WALL_THICK_M, VIS_RANGE_BUILDING_M,
    VIS_RANGE_DETAIL_M, VIS_RANGE_INTERIOR_M, VentFanSpec, VentGrateSpec, VentSegmentSpec,
    add_air_vent_duct, add_box_part, add_cached_mesh, add_cannon, add_cyl_part,
    add_enterable_room, add_interior_lighting, add_ramp_part, add_trampoline_pad,
    build_hoard_den_node, local_dir_to_world, local_to_world, mat_ref,
};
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

const ROOM_FLOOR_TOP_Y_M: f32 = 0.24;
#[cfg(test)]
const OBSERVATION_DOME_RING_TOP_Y_M: f32 = 2.81;
#[cfg(test)]
const OBSERVATION_DOME_RING_INNER_R_M: f32 = 22.15;
const OBSERVATION_DOME_BASE_Y_M: f32 = 2.75;
const OBSERVATION_DOME_RADIUS_M: f32 = 22.10;
const OBSERVATION_DOME_HEIGHT_M: f32 = 30.25;

/// Canonical spinner node name for `CoastalLighthouse`'s exterior `PastelMint` updraft fan.
pub const LIGHTHOUSE_VENT_FAN_NAME: &str = "LighthouseVentFan";
/// Two tight local AABBs `(min, max)` covering `CoastalLighthouse`'s roof intake + exterior
/// vertical riser + top balcony elbow.
pub const LIGHTHOUSE_VENT_AABS_LOCAL_M: [([f32; 3], [f32; 3]); 2] = [
    ([8.67, 4.97, -1.13], [13.20, 7.23, 1.13]),
    ([5.60, 5.05, -1.13], [10.93, 24.83, 1.13]),
];
/// Canonical spinner node names for `ObservationDome`'s two `PastelMint` vent updraft fans.
pub const DOME_VENT_FAN_NAMES: [&str; 2] = ["DomeVentFan_01", "DomeVentFan_02"];
/// Local-space mouth center of `ObservationDome`'s SW intake bellmouth facing `MetroSkybridgePlaza`.
pub const DOME_INTAKE_VENT_LOCAL_M: [f32; 3] = [-20.5, 4.0, 12.0];
/// Two tight local AABBs `(min, max)` covering `ObservationDome`'s SW intake + sloped riser/exit duct.
pub const DOME_VENT_AABS_LOCAL_M: [([f32; 3], [f32; 3]); 2] = [
    ([-20.60, 2.85, 10.85], [-15.35, 5.15, 13.15]),
    ([-17.65, 2.55, 6.70], [-12.50, 11.45, 13.50]),
];
/// Local-space `UpperGallery` landing right outside `ObservationDome`'s curved duct exit.
pub const DOME_RING_ENTRY_LOCAL_M: [f32; 3] = [-12.5, 9.05, 8.2];
/// Local-space staging spot on `UpperGallery` for the Founder (`PersonKind::VestGrandpa`).
pub const DOME_FOUNDER_LOCAL_M: [f32; 3] = [5.4, 9.05, -2.5];
/// Local-space center of the overhead ceiling vent-dump drop-chute rim collar above `UpperGallery`.
pub const DOME_DUMP_CHUTE_COLLAR_LOCAL_M: [f32; 3] = [0.0, 12.6, 6.2];
/// Local-space center of the plaza turnstile bank in front of `MetroConcourse`.
pub const METRO_TURNSTILE_LOCAL_M: [f32; 3] = [-7.5, 0.28, 2.2];
/// Local-space center of the `MetroSkybridgePlaza` departure board frame mount.
pub const METRO_DEPARTURE_BOARD_LOCAL_M: [f32; 3] = [-1.0, 2.4, 1.5];
/// Local-space aim-guide ring anchor on `MetroSkybridgePlaza`'s `HelipadUpdraft`.
pub const METRO_UPDRAFT_GUIDE_LOCAL_M: [f32; 3] = [10.5, 5.72, -7.0];
/// Local-space center of the sealed Trophy display frame inside `ObservatoryCore`.
pub const DOME_ATRIUM_LOCK_LOCAL_M: [f32; 3] = [0.0, 1.45, 0.0];
/// Local-space resting spot for `StoryGlowingTrophy` inside `ObservatoryCore`.
pub const DOME_TROPHY_LOCAL_M: [f32; 3] = [0.0, 1.52, 0.0];

const LIGHTHOUSE_VENT_SEGMENTS: [VentSegmentSpec; 3] = [
    VentSegmentSpec {
        name: "MuseumRoofIntake",
        start: [13.20, 6.10, 0.0],
        end: [8.67, 6.10, 0.0],
        inner_width_m: 1.9,
        inner_height_m: 1.9,
        wall_thick_m: VENT_WALL_THICK_M,
    },
    VentSegmentSpec {
        name: "ExteriorVerticalRiser",
        start: [9.80, 5.05, 0.0],
        end: [9.80, 24.75, 0.0],
        inner_width_m: 1.9,
        inner_height_m: 1.9,
        wall_thick_m: VENT_WALL_THICK_M,
    },
    VentSegmentSpec {
        name: "BalconyTopElbow",
        start: [10.93, 23.70, 0.0],
        end: [5.60, 23.70, 0.0],
        inner_width_m: 1.9,
        inner_height_m: 1.9,
        wall_thick_m: VENT_WALL_THICK_M,
    },
];

const LIGHTHOUSE_VENT_FANS: [VentFanSpec; 1] = [VentFanSpec {
    name: LIGHTHOUSE_VENT_FAN_NAME,
    pos: [9.80, 6.10, 0.0],
    axis: [0.0, 1.0, 0.0],
    radius_m: 0.78,
    spin_rad_s: 4.5,
    bounce_radius_m: 1.05,
}];

const LIGHTHOUSE_VENT_GRATES: [VentGrateSpec; 2] = [
    VentGrateSpec {
        name: "RoofIntakeCollar",
        pos: [13.20, 6.10, 0.0],
        size: [2.1, 2.1, 0.24],
        yaw_rad: std::f32::consts::FRAC_PI_2,
        breakaway: true,
    },
    VentGrateSpec {
        name: "BalconyExitCollar",
        pos: [5.60, 23.70, 0.0],
        size: [2.1, 2.1, 0.24],
        yaw_rad: std::f32::consts::FRAC_PI_2,
        breakaway: true,
    },
];

const DOME_VENT_SEGMENTS: [VentSegmentSpec; 3] = [
    VentSegmentSpec {
        name: "SwIntake",
        start: DOME_INTAKE_VENT_LOCAL_M,
        end: [-15.37, 4.0, 12.0],
        inner_width_m: 1.9,
        inner_height_m: 1.9,
        wall_thick_m: VENT_WALL_THICK_M,
    },
    VentSegmentSpec {
        name: "SwClimbRiser",
        start: [-16.5, 3.20, 12.51],
        end: [-16.5, 10.80, 7.69],
        inner_width_m: 1.9,
        inner_height_m: 1.9,
        wall_thick_m: VENT_WALL_THICK_M,
    },
    VentSegmentSpec {
        name: "GalleryExitElbow",
        start: [-17.63, 10.0, 8.2],
        end: [-12.5, 10.0, 8.2],
        inner_width_m: 1.9,
        inner_height_m: 1.9,
        wall_thick_m: VENT_WALL_THICK_M,
    },
];

const DOME_VENT_FANS: [VentFanSpec; 2] = [
    VentFanSpec {
        name: DOME_VENT_FAN_NAMES[0],
        pos: [-16.5, 4.0, 12.0],
        axis: [0.0, 1.0, 0.0],
        radius_m: 0.78,
        spin_rad_s: 4.2,
        bounce_radius_m: 1.05,
    },
    VentFanSpec {
        name: DOME_VENT_FAN_NAMES[1],
        pos: [-16.5, 7.0, 10.1],
        axis: [0.0, 1.0, 0.0],
        radius_m: 0.78,
        spin_rad_s: 4.8,
        bounce_radius_m: 1.05,
    },
];

const DOME_VENT_GRATES: [VentGrateSpec; 2] = [
    VentGrateSpec {
        name: "DomeIntakeBellmouth",
        pos: DOME_INTAKE_VENT_LOCAL_M,
        size: [2.2, 2.2, 0.28],
        yaw_rad: std::f32::consts::FRAC_PI_2,
        breakaway: true,
    },
    VentGrateSpec {
        name: "GalleryExitCollar",
        pos: [-12.5, 10.0, 8.2],
        size: [2.1, 2.1, 0.24],
        yaw_rad: std::f32::consts::FRAC_PI_2,
        breakaway: true,
    },
];

/// Declarative SW intake-to-`UpperGallery` air-vent duct spec for `ObservationDome`
/// (shared by builder, spawns, and tests).
pub const fn observation_dome_vent_spec() -> AirVentDuctSpec<'static> {
    AirVentDuctSpec {
        root_name: "DomeAirVentDuct",
        segments: &DOME_VENT_SEGMENTS,
        fans: &DOME_VENT_FANS,
        grates: &DOME_VENT_GRATES,
    }
}

fn add_dome_vent_and_chute(
    root: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Result<(), String> {
    let vent_mat = mat_ref(mats, MaterialKey::VentMetal);
    let _ = add_air_vent_duct(
        root,
        &observation_dome_vent_spec(),
        mats,
        mesh_cache,
        VIS_RANGE_BUILDING_M,
    )?;

    // Flush approach ramp from the outer SW pad up to the intake bellmouth floor (y = 3.05).
    add_ramp_part(
        root,
        "DomeIntakeAccessRamp",
        Vector3::new(-25.0, 0.24, 12.0),
        Vector3::new(DOME_INTAKE_VENT_LOCAL_M[0], 3.05, DOME_INTAKE_VENT_LOCAL_M[2]),
        2.0,
        &vent_mat,
        VIS_RANGE_BUILDING_M,
    );

    // Non-colliding overhead vent-dump drop-chute rim collar above UpperGallery (no shadows).
    let mut collar = Node3D::new_alloc();
    collar.set_name("DomeDumpChuteCollar");
    collar.set_position(Vector3::new(
        DOME_DUMP_CHUTE_COLLAR_LOCAL_M[0],
        DOME_DUMP_CHUTE_COLLAR_LOCAL_M[1],
        DOME_DUMP_CHUTE_COLLAR_LOCAL_M[2],
    ));
    let span = 2.6_f32;
    let wall_t = 0.22_f32;
    let wall_h = 0.72_f32;
    let half = span * 0.5;
    for (name, pos, scale) in [
        ("RimNorth", Vector3::new(0.0, 0.0, -half), Vector3::new(span + wall_t, wall_h, wall_t)),
        ("RimSouth", Vector3::new(0.0, 0.0, half), Vector3::new(span + wall_t, wall_h, wall_t)),
        ("RimWest", Vector3::new(-half, 0.0, 0.0), Vector3::new(wall_t, wall_h, span)),
        ("RimEast", Vector3::new(half, 0.0, 0.0), Vector3::new(wall_t, wall_h, span)),
    ] {
        add_cached_mesh(
            &mut collar,
            name,
            &mesh_cache.box_unit,
            pos,
            scale,
            Vector3::ZERO,
            &vent_mat,
            false,
            VIS_RANGE_INTERIOR_M,
        );
    }
    root.add_child(&collar);
    Ok(())
}

/// Declarative exterior wrap-in air-vent riser spec for `CoastalLighthouse` (shared by builder and tests).
pub const fn coastal_lighthouse_vent_spec() -> AirVentDuctSpec<'static> {
    AirVentDuctSpec {
        root_name: "LighthouseAirVentDuct",
        segments: &LIGHTHOUSE_VENT_SEGMENTS,
        fans: &LIGHTHOUSE_VENT_FANS,
        grates: &LIGHTHOUSE_VENT_GRATES,
    }
}

const LIGHTHOUSE_RISER_BRACKET_YS_M: [f32; 4] = [7.45, 14.8, 18.2, 21.2];
const LIGHTHOUSE_RISER_PIER_CENTER_X_M: f32 = 9.50;
const LIGHTHOUSE_RISER_PIER_WIDTH_M: f32 = 1.65;
const LIGHTHOUSE_INTAKE_RAMP_TOP_Y_M: f32 = 5.00;
#[cfg(test)]
const LIGHTHOUSE_STAIR_FLIGHT_HALF_THICK_M: f32 = 0.15;

/// Tapered outer radius of `LighthouseTower` at local elevation `y_m`.
#[inline]
fn lighthouse_tower_radius_at_y(y_m: f32) -> f32 {
    let t = (y_m / 24.0).clamp(0.0, 1.0);
    5.2 + (3.4 - 5.2) * t
}

/// Add grounded structural steel pier, roof cradles, and tower wall-tie brackets for the
/// exterior `CoastalLighthouse` air-vent riser plus a flush roof intake ramp.
fn add_lighthouse_vent_riser(
    root: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Result<(), String> {
    let vent_mat = mat_ref(mats, MaterialKey::VentMetal);
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
    let _ = add_air_vent_duct(
        root,
        &coastal_lighthouse_vent_spec(),
        mats,
        mesh_cache,
        VIS_RANGE_BUILDING_M,
    )?;
    // Cap bottom and top of the exterior riser shaft.
    add_box_part(
        root,
        "RiserBottomCap",
        Vector3::new(9.80, 5.06, 0.0),
        Vector3::new(2.26, 0.18, 2.26),
        Vector3::ZERO,
        &vent_mat,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
    add_box_part(
        root,
        "RiserTopCap",
        Vector3::new(9.80, 24.74, 0.0),
        Vector3::new(2.26, 0.18, 2.26),
        Vector3::ZERO,
        &vent_mat,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
    // Grounded masonry support pier beneath the overhanging west face of the riser (clears StairFlight2 x <= 8.1
    // and seats flush against MaritimeMuseum's outer west wall at x = 10.325).
    add_box_part(
        root,
        "RiserSupportPier",
        Vector3::new(LIGHTHOUSE_RISER_PIER_CENTER_X_M, 2.38, 0.0),
        Vector3::new(LIGHTHOUSE_RISER_PIER_WIDTH_M, 5.18, 2.20),
        Vector3::ZERO,
        &sidewalk,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
    add_box_part(
        root,
        "RiserPierBaseCollar",
        Vector3::new(LIGHTHOUSE_RISER_PIER_CENTER_X_M, 0.14, 0.0),
        Vector3::new(LIGHTHOUSE_RISER_PIER_WIDTH_M + 0.18, 0.28, 2.44),
        Vector3::ZERO,
        &steel_dark,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
    add_box_part(
        root,
        "RiserPierCapCollar",
        Vector3::new(LIGHTHOUSE_RISER_PIER_CENTER_X_M, 4.91, 0.0),
        Vector3::new(LIGHTHOUSE_RISER_PIER_WIDTH_M + 0.10, 0.16, 2.36),
        Vector3::ZERO,
        &steel_dark,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
    // Roof steel saddles seating MuseumRoofIntake squarely on MaritimeMuseum's roof (y = 4.96).
    for (i, cx) in [11.35_f32, 12.65].into_iter().enumerate() {
        add_box_part(
            root,
            &format!("IntakeRoofCradle_{:02}", i + 1),
            Vector3::new(cx, 4.97, 0.0),
            Vector3::new(0.34, 0.16, 2.46),
            Vector3::ZERO,
            &steel_dark,
            true,
            true,
            VIS_RANGE_BUILDING_M,
        );
    }
    // Steel mounting collars and tower wall-tie brackets (clear above MuseumRoofIntake top y = 7.23,
    // keeping > 3.2 m vertical headroom over StairFlight2 at z = 0, y ≈ 10.9).
    for (i, by) in LIGHTHOUSE_RISER_BRACKET_YS_M.into_iter().enumerate() {
        let idx = i + 1;
        add_box_part(
            root,
            &format!("RiserCollar_{idx:02}"),
            Vector3::new(9.80, by, 0.0),
            Vector3::new(2.46, 0.28, 2.46),
            Vector3::ZERO,
            &steel_dark,
            true,
            true,
            VIS_RANGE_BUILDING_M,
        );
        let x0 = lighthouse_tower_radius_at_y(by) - 0.45;
        let x1 = 8.70_f32;
        let beam_len = (x1 - x0).max(0.4);
        let beam_cx = 0.5 * (x0 + x1);
        for (side_label, sz) in [("S", 0.72_f32), ("N", -0.72_f32)] {
            add_box_part(
                root,
                &format!("RiserWallBracket_{idx:02}_{side_label}"),
                Vector3::new(beam_cx, by, sz),
                Vector3::new(beam_len, 0.26, 0.22),
                Vector3::ZERO,
                &steel_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
        }
    }
    // Flush roof-edge intake ramp (top y = 5.00 + RAMP_THICKNESS_M/2 = 5.15 matches bore floor).
    add_ramp_part(
        root,
        "IntakeAccessRamp",
        Vector3::new(15.60, 4.96, 0.0),
        Vector3::new(13.20, LIGHTHOUSE_INTAKE_RAMP_TOP_Y_M, 0.0),
        2.0,
        &vent_mat,
        VIS_RANGE_BUILDING_M,
    );
    Ok(())
}

/// Add a grounded structural steel column from `y_bot` up to `y_top` at `(x, z)`.
fn add_support_column(
    root: &mut Gd<Node3D>,
    name: &str,
    x: f32,
    z: f32,
    y_bot: f32,
    y_top: f32,
    mat: &Gd<Material>,
) {
    let h = (y_top - y_bot).max(0.2);
    add_box_part(
        root,
        name,
        Vector3::new(x, y_bot + h * 0.5, z),
        Vector3::new(0.32, h, 0.32),
        Vector3::ZERO,
        mat,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );
}

/// Add slim non-colliding exterior safety handrail and posts along one sloped stair edge.
fn add_stair_outer_handrail(
    root: &mut Gd<Node3D>,
    name_prefix: &str,
    bottom: Vector3,
    top: Vector3,
    mat: &Gd<Material>,
) {
    const RAIL_H_M: f32 = 0.95;
    let diff = top - bottom;
    let horiz = (diff.x * diff.x + diff.z * diff.z).sqrt();
    let len = diff.length();
    let yaw = diff.x.atan2(diff.z);
    let pitch = -(diff.y.atan2(horiz.max(0.01)));
    let mid = (bottom + top) * 0.5;
    // Slim dark-steel structural stringer directly underneath the outer stair edge.
    add_box_part(
        root,
        &format!("{name_prefix}_Stringer"),
        Vector3::new(mid.x, mid.y - 0.16, mid.z),
        Vector3::new(0.14, 0.36, len + 0.12),
        Vector3::new(pitch, yaw, 0.0),
        mat,
        false,
        false,
        VIS_RANGE_BUILDING_M,
    );
    add_box_part(
        root,
        &format!("{name_prefix}_TopRail"),
        Vector3::new(mid.x, mid.y + RAIL_H_M, mid.z),
        Vector3::new(0.12, 0.10, len + 0.08),
        Vector3::new(pitch, yaw, 0.0),
        mat,
        false,
        false,
        VIS_RANGE_BUILDING_M,
    );
    for (i, t) in [0.0_f32, 0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
        let p = bottom.lerp(top, t);
        add_box_part(
            root,
            &format!("{name_prefix}_Post_{:02}", i + 1),
            Vector3::new(p.x, p.y + RAIL_H_M * 0.5, p.z),
            Vector3::new(0.10, RAIL_H_M, 0.10),
            Vector3::ZERO,
            mat,
            false,
            false,
            VIS_RANGE_BUILDING_M,
        );
    }
}

/// Build the 3-flight wrap-around exterior steel stair for `CoastalLighthouse` with grounded
/// support columns, cross-braces, tower wall-ties, stringers, and slim outer safety handrails.
fn add_lighthouse_exterior_stairs(
    root: &mut Gd<Node3D>,
    steel: &Gd<Material>,
    steel_dark: &Gd<Material>,
    sidewalk: &Gd<Material>,
) {
    const GROUND_SINK_Y_M: f32 = -0.35;

    add_box_part(
        root,
        "StairFootPad",
        Vector3::new(-5.5, 0.02, 7.0),
        Vector3::new(1.7, 0.36, 2.5),
        Vector3::ZERO,
        sidewalk,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );

    add_ramp_part(root, "StairFlight1", Vector3::new(-5.5, 0.2, 7.0), Vector3::new(6.8, 7.5, 7.0), 2.2, steel, VIS_RANGE_BUILDING_M);
    add_box_part(root, "Landing1", Vector3::new(7.0, 7.45, 7.0), Vector3::new(2.6, 0.3, 2.6), Vector3::ZERO, steel_dark, true, true, VIS_RANGE_BUILDING_M);
    add_ramp_part(root, "StairFlight2", Vector3::new(7.0, 7.5, 5.7), Vector3::new(7.0, 15.0, -6.8), 2.2, steel, VIS_RANGE_BUILDING_M);
    add_box_part(root, "Landing2", Vector3::new(7.0, 14.95, -7.0), Vector3::new(2.6, 0.3, 2.6), Vector3::ZERO, steel_dark, true, true, VIS_RANGE_BUILDING_M);
    add_ramp_part(root, "StairFlight3", Vector3::new(5.7, 15.0, -7.0), Vector3::new(0.0, 22.0, -7.0), 2.2, steel, VIS_RANGE_BUILDING_M);
    add_box_part(root, "BalconyBridge", Vector3::new(0.0, 21.95, -6.1), Vector3::new(2.4, 0.3, 2.2), Vector3::ZERO, steel_dark, true, true, VIS_RANGE_BUILDING_M);

    // Grounded corner legs + cross-bracing under Landing1 and Landing2 (top flush beneath slabs).
    for (i, (lx, lz)) in [
        (6.05_f32, 6.05_f32),
        (7.95, 6.05),
        (6.05, 7.95),
        (7.95, 7.95),
    ]
    .into_iter()
    .enumerate()
    {
        add_support_column(root, &format!("Landing1Col_{:02}", i + 1), lx, lz, GROUND_SINK_Y_M, 7.30, steel_dark);
    }
    add_box_part(root, "Landing1BraceS", Vector3::new(7.0, 3.65, 7.95), Vector3::new(1.9, 0.22, 0.22), Vector3::ZERO, steel_dark, false, false, VIS_RANGE_BUILDING_M);
    add_box_part(root, "Landing1BraceE", Vector3::new(7.95, 3.65, 7.0), Vector3::new(0.22, 0.22, 1.9), Vector3::ZERO, steel_dark, false, false, VIS_RANGE_BUILDING_M);

    for (i, (lx, lz)) in [
        (6.05_f32, -6.05_f32),
        (7.95, -6.05),
        (6.05, -7.95),
        (7.95, -7.95),
    ]
    .into_iter()
    .enumerate()
    {
        add_support_column(root, &format!("Landing2Col_{:02}", i + 1), lx, lz, GROUND_SINK_Y_M, 14.80, steel_dark);
    }
    for (i, by) in [5.0_f32, 10.0].into_iter().enumerate() {
        add_box_part(root, &format!("Landing2BraceN_{:02}", i + 1), Vector3::new(7.0, by, -7.95), Vector3::new(1.9, 0.22, 0.22), Vector3::ZERO, steel_dark, false, false, VIS_RANGE_BUILDING_M);
        add_box_part(root, &format!("Landing2BraceE_{:02}", i + 1), Vector3::new(7.95, by, -7.0), Vector3::new(0.22, 0.22, 1.9), Vector3::ZERO, steel_dark, false, false, VIS_RANGE_BUILDING_M);
    }

    // Mid-flight grounded support frames + horizontal tie beams into LighthouseTower.
    add_support_column(root, "Flight1MidCol", 0.65, 7.95, GROUND_SINK_Y_M, 3.70, steel_dark);
    let f1_z0 = lighthouse_tower_radius_at_y(3.65) - 0.30;
    add_box_part(
        root,
        "Flight1TowerTie",
        Vector3::new(0.65, 3.60, 0.5 * (f1_z0 + 8.05)),
        Vector3::new(0.28, 0.26, 8.05 - f1_z0),
        Vector3::ZERO,
        steel_dark,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );

    for (name, lx) in [("Flight2MidColW", 6.05_f32), ("Flight2MidColE", 7.95)] {
        add_support_column(root, name, lx, -0.55, GROUND_SINK_Y_M, 11.10, steel_dark);
    }
    add_box_part(root, "Flight2MidBrace", Vector3::new(7.0, 5.5, -0.55), Vector3::new(1.9, 0.22, 0.22), Vector3::ZERO, steel_dark, false, false, VIS_RANGE_BUILDING_M);
    let f2_x0 = lighthouse_tower_radius_at_y(11.0) - 0.28;
    add_box_part(
        root,
        "Flight2TowerTie",
        Vector3::new(0.5 * (f2_x0 + 8.05), 11.00, -0.55),
        Vector3::new(8.05 - f2_x0, 0.26, 0.28),
        Vector3::ZERO,
        steel_dark,
        true,
        true,
        VIS_RANGE_BUILDING_M,
    );

    for (name, lz) in [("Flight3MidColN", -7.95_f32), ("Flight3MidColS", -6.05)] {
        add_support_column(root, name, 2.85, lz, GROUND_SINK_Y_M, 18.35, steel_dark);
    }
    for (i, by) in [6.0_f32, 12.0].into_iter().enumerate() {
        add_box_part(root, &format!("Flight3MidBrace_{:02}", i + 1), Vector3::new(2.85, by, -7.0), Vector3::new(0.22, 0.22, 1.9), Vector3::ZERO, steel_dark, false, false, VIS_RANGE_BUILDING_M);
    }
    // Diagonal knee-brace struts tying BalconyBridge underside back into LighthouseTower wall.
    for (name, sx) in [("BalconyStrutW", -0.95_f32), ("BalconyStrutE", 0.95)] {
        add_ramp_part(
            root,
            name,
            Vector3::new(sx, 19.60, -3.50),
            Vector3::new(sx, 21.80, -6.80),
            0.24,
            steel_dark,
            VIS_RANGE_BUILDING_M,
        );
    }

    // Slim non-colliding outer stringers and handrails along all 3 flights and exposed landing edges.
    add_stair_outer_handrail(root, "Flight1Rail", Vector3::new(-5.5, 0.2, 8.05), Vector3::new(6.8, 7.5, 8.05), steel_dark);
    add_stair_outer_handrail(root, "Flight2Rail", Vector3::new(8.05, 7.5, 5.7), Vector3::new(8.05, 15.0, -6.8), steel_dark);
    add_stair_outer_handrail(root, "Flight3Rail", Vector3::new(5.7, 15.0, -8.05), Vector3::new(0.0, 22.0, -8.05), steel_dark);

    for (name, pos, size) in [
        ("Landing1RailS", Vector3::new(7.0, 8.40, 8.20), Vector3::new(2.6, 0.10, 0.12)),
        ("Landing1RailE", Vector3::new(8.20, 8.40, 7.0), Vector3::new(0.12, 0.10, 2.6)),
        ("Landing2RailN", Vector3::new(7.0, 15.90, -8.20), Vector3::new(2.6, 0.10, 0.12)),
        ("Landing2RailE", Vector3::new(8.20, 15.90, -7.0), Vector3::new(0.12, 0.10, 2.6)),
        ("Landing1PostSE", Vector3::new(8.20, 7.98, 8.20), Vector3::new(0.10, 0.95, 0.10)),
        ("Landing2PostNE", Vector3::new(8.20, 15.48, -8.20), Vector3::new(0.10, 0.95, 0.10)),
    ] {
        add_box_part(root, name, pos, size, Vector3::ZERO, steel_dark, false, false, VIS_RANGE_BUILDING_M);
    }
}

fn add_metro_ep4_fixtures(
    root: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) {
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let vent_mat = mat_ref(mats, MaterialKey::VentMetal);
    let gold = mat_ref(mats, MaterialKey::Gold);
    let mint = mat_ref(mats, MaterialKey::PastelMint);

    // Static turnstile housing posts framing the 3 lanes in front of MetroConcourse.
    let ts = METRO_TURNSTILE_LOCAL_M;
    for (i, ox) in [-2.4_f32, -0.8, 0.8, 2.4].into_iter().enumerate() {
        add_box_part(
            root,
            &format!("TurnstilePost_{:02}", i + 1),
            Vector3::new(ts[0] + ox, ts[1] + 0.50, ts[2]),
            Vector3::new(0.28, 1.00, 0.88),
            Vector3::ZERO,
            &steel_dark,
            true,
            true,
            VIS_RANGE_DETAIL_M,
        );
        add_box_part(
            root,
            &format!("TurnstileCap_{:02}", i + 1),
            Vector3::new(ts[0] + ox, ts[1] + 1.03, ts[2]),
            Vector3::new(0.32, 0.06, 0.92),
            Vector3::ZERO,
            &vent_mat,
            false,
            false,
            VIS_RANGE_DETAIL_M,
        );
    }

    // Departure board structural frame mount grounded cleanly to plaza floor (y = 0.28).
    let db = METRO_DEPARTURE_BOARD_LOCAL_M;
    for (name, ox) in [("DepBoardPostL", -1.45_f32), ("DepBoardPostR", 1.45)] {
        add_box_part(
            root,
            name,
            Vector3::new(db[0] + ox, 0.28 + (db[1] - 0.28) * 0.5, db[2]),
            Vector3::new(0.18, db[1] - 0.28, 0.18),
            Vector3::ZERO,
            &steel_dark,
            true,
            true,
            VIS_RANGE_DETAIL_M,
        );
    }
    add_box_part(
        root,
        "DepBoardFrame",
        Vector3::new(db[0], db[1], db[2]),
        Vector3::new(3.2, 1.45, 0.22),
        Vector3::ZERO,
        &vent_mat,
        true,
        true,
        VIS_RANGE_DETAIL_M,
    );

    // Helipad updraft aim-guide ring & chevron oriented toward ObservationDome in local space.
    let metro_spec = LandmarkId::MetroSkybridgePlaza.spec();
    let dome_spec = LandmarkId::ObservationDome.spec();
    let wx = dome_spec.x - metro_spec.x;
    let wz = dome_spec.z - metro_spec.z;
    let c = metro_spec.yaw.cos();
    let s = metro_spec.yaw.sin();
    let lx = wx * c - wz * s;
    let lz = wx * s + wz * c;
    let aim_yaw = lx.atan2(lz);
    let guide = METRO_UPDRAFT_GUIDE_LOCAL_M;
    let mut guide_hub = Node3D::new_alloc();
    guide_hub.set_name("UpdraftAimGuide");
    guide_hub.set_position(Vector3::new(guide[0], guide[1], guide[2]));
    guide_hub.set_rotation(Vector3::new(0.0, aim_yaw, 0.0));
    add_cached_mesh(
        &mut guide_hub,
        "AimRing",
        &mesh_cache.torus_12x6,
        Vector3::new(0.0, 0.9, 1.8),
        Vector3::new(2.2, 2.2, 0.45),
        Vector3::new(0.28, 0.0, 0.0),
        &gold,
        false,
        VIS_RANGE_BUILDING_M,
    );
    add_cached_mesh(
        &mut guide_hub,
        "ChevronLeft",
        &mesh_cache.box_unit,
        Vector3::new(-0.55, 1.15, 2.75),
        Vector3::new(1.35, 0.16, 0.22),
        Vector3::new(0.22, -0.58, 0.0),
        &mint,
        false,
        VIS_RANGE_BUILDING_M,
    );
    add_cached_mesh(
        &mut guide_hub,
        "ChevronRight",
        &mesh_cache.box_unit,
        Vector3::new(0.55, 1.15, 2.75),
        Vector3::new(1.35, 0.16, 0.22),
        Vector3::new(0.22, 0.58, 0.0),
        &mint,
        false,
        VIS_RANGE_BUILDING_M,
    );
    root.add_child(&guide_hub);
}

fn add_dome_trophy_pedestal(root: &mut Gd<Node3D>, mats: &MaterialPalette) {
    let marble = mat_ref(mats, MaterialKey::Marble);
    let gold = mat_ref(mats, MaterialKey::Gold);
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let mut frame = Node3D::new_alloc();
    frame.set_name("TrophyDisplayFrame");
    add_cyl_part(
        &mut frame,
        "TrophyPedestalBase",
        Vector3::new(0.0, ROOM_FLOOR_TOP_Y_M + 0.12, 0.0),
        0.95,
        1.05,
        0.24,
        12,
        Vector3::ZERO,
        &marble,
        false,
        true,
        VIS_RANGE_INTERIOR_M,
    );
    add_cyl_part(
        &mut frame,
        "TrophyPedestalColumn",
        Vector3::new(0.0, ROOM_FLOOR_TOP_Y_M + 0.60, 0.0),
        0.62,
        0.72,
        0.72,
        12,
        Vector3::ZERO,
        &marble,
        false,
        true,
        VIS_RANGE_INTERIOR_M,
    );
    add_cyl_part(
        &mut frame,
        "TrophyPedestalCap",
        Vector3::new(0.0, ROOM_FLOOR_TOP_Y_M + 1.00, 0.0),
        0.76,
        0.76,
        0.08,
        12,
        Vector3::ZERO,
        &gold,
        false,
        true,
        VIS_RANGE_INTERIOR_M,
    );
    // Four slender structural frame posts & top trim wrapping the lockable display volume.
    for (i, (px, pz)) in [(-1.15_f32, -1.15_f32), (1.15, -1.15), (-1.15, 1.15), (1.15, 1.15)]
        .into_iter()
        .enumerate()
    {
        add_box_part(
            &mut frame,
            &format!("FramePost_{:02}", i + 1),
            Vector3::new(px, ROOM_FLOOR_TOP_Y_M + 1.25, pz),
            Vector3::new(0.12, 2.50, 0.12),
            Vector3::ZERO,
            &steel_dark,
            false,
            false,
            VIS_RANGE_INTERIOR_M,
        );
    }
    for (name, pos, size) in [
        ("FrameTopN", Vector3::new(0.0, ROOM_FLOOR_TOP_Y_M + 2.50, -1.15), Vector3::new(2.42, 0.14, 0.14)),
        ("FrameTopS", Vector3::new(0.0, ROOM_FLOOR_TOP_Y_M + 2.50, 1.15), Vector3::new(2.42, 0.14, 0.14)),
        ("FrameTopW", Vector3::new(-1.15, ROOM_FLOOR_TOP_Y_M + 2.50, 0.0), Vector3::new(0.14, 0.14, 2.42)),
        ("FrameTopE", Vector3::new(1.15, ROOM_FLOOR_TOP_Y_M + 2.50, 0.0), Vector3::new(0.14, 0.14, 2.42)),
    ] {
        add_box_part(
            &mut frame,
            name,
            pos,
            size,
            Vector3::ZERO,
            &gold,
            false,
            false,
            VIS_RANGE_INTERIOR_M,
        );
    }
    root.add_child(&frame);
}

fn maritime_museum_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::MaritimeMuseum,
        12.0,
        4.6 - ROOM_FLOOR_TOP_Y_M,
        10.0,
        0.35,
        3.8,
        3.2,
        true,
        0x4C4D_0017,
    )
    .with_exclusions(vec![
        ExclusionBox::from_center_size([-2.0, 0.8, -1.0], [1.4, 1.6, 1.4]),
        ExclusionBox::from_center_size([2.0, 0.8, -1.0], [1.4, 1.6, 1.4]),
        ExclusionBox::from_center_size([0.0, 0.8, 2.0], [1.4, 1.6, 1.4]),
    ])
}

fn observatory_core_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::ObservatoryCore,
        14.0,
        4.8 - ROOM_FLOOR_TOP_Y_M,
        14.0,
        0.35,
        4.2,
        3.4,
        true,
        0x4C4D_0018,
    )
    .with_exclusions(vec![
        ExclusionBox::from_center_size([-4.0, 0.9, 4.0], [1.4, 1.8, 1.4]),
        ExclusionBox::from_center_size([4.0, 0.9, 4.0], [1.4, 1.8, 1.4]),
        ExclusionBox::from_center_size([0.0, 0.9, -5.0], [1.4, 1.8, 1.4]),
    ])
}

fn barracks_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::Barracks,
        12.0,
        4.2 - ROOM_FLOOR_TOP_Y_M,
        7.5,
        0.50,
        3.6,
        2.8,
        true,
        0x4C4D_0019,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, 0.0],
        [2.6, 2.2, 2.6],
    )])
}

fn midway_booth_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::MidwayBooth,
        9.5,
        4.2 - ROOM_FLOOR_TOP_Y_M,
        8.0,
        0.35,
        3.0,
        2.8,
        true,
        0x4C4D_001A,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [0.0, 0.9, 0.0],
        [2.6, 2.2, 2.6],
    )])
}

fn metro_concourse_interior_spec() -> InteriorSpec {
    InteriorSpec::new(
        BuildingArchetype::MetroConcourse,
        14.0,
        5.4 - ROOM_FLOOR_TOP_Y_M,
        12.0,
        0.40,
        4.8,
        3.6,
        true,
        0x4C4D_0020,
    )
    .with_exclusions(vec![ExclusionBox::from_center_size(
        [-0.5, 0.9, -2.0],
        [2.6, 2.2, 2.6],
    )])
}

const FORT_CANNONS: [(f32, f32, f32); 3] = [
    (-10.0, -5.0, -1.57),
    (-10.0, 5.0, -1.57),
    (0.0, 10.5, 0.0),
];

pub fn build_megalopolis_static(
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
        LandmarkId::CoastalLighthouse => {
            let stripe = mat_ref(mats, MaterialKey::LighthouseStripe);
            let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
            let roof_red = mat_ref(mats, MaterialKey::RoofRed);
            let cream = mat_ref(mats, MaterialKey::CreamWall);
            let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
            let steel = mat_ref(mats, MaterialKey::Steel);
            let lamp_glow = mat_ref(mats, MaterialKey::LampGlow);
            add_cyl_part(&mut root, "TowerPlinthCollar", Vector3::new(0.0, 0.55, 0.0), 5.65, 6.15, 1.1, 20, Vector3::ZERO, &sidewalk, true, false, 0.0);
            add_cyl_part(&mut root, "LighthouseTower", Vector3::new(0.0, 12.0, 0.0), 3.4, 5.2, 24.0, 20, Vector3::ZERO, &stripe, true, true, 0.0);
            add_cyl_part(&mut root, "LanternBalcony", Vector3::new(0.0, 22.0, 0.0), 6.2, 6.2, 0.6, 20, Vector3::ZERO, &sidewalk, true, true, 0.0);
            add_cyl_part(&mut root, "LanternBalconyTrim", Vector3::new(0.0, 22.42, 0.0), 6.32, 6.32, 0.24, 20, Vector3::ZERO, &cream, false, false, 0.0);
            add_cyl_part(&mut root, "LanternLamp", Vector3::new(0.0, 24.0, 0.0), 2.4, 2.4, 3.6, DEFAULT_CYL_SEGS as i32, Vector3::ZERO, &lamp_glow, false, false, 0.0);
            add_cyl_part(&mut root, "LanternCapBase", Vector3::new(0.0, 26.05, 0.0), 3.2, 3.4, 0.55, 20, Vector3::ZERO, &roof_red, true, false, 0.0);
            add_cyl_part(&mut root, "LanternCapDome", Vector3::new(0.0, 27.35, 0.0), 0.35, 3.1, 2.2, 20, Vector3::ZERO, &roof_red, true, false, 0.0);

            // Rotating tapered translucent searchlight cone (`cone_10` apex at +Y -> rotated to -Z).
            let mut beam_hub = Node3D::new_alloc();
            beam_hub.set_name("BeamHub");
            beam_hub.set_position(Vector3::new(0.0, 24.0, 0.0));
            add_cached_mesh(
                &mut beam_hub,
                "Beam",
                &mesh_cache.cone_10,
                Vector3::new(0.0, 0.0, 14.0),
                Vector3::new(5.2, 24.0, 5.2),
                Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.0),
                &mats.glass_cyan.clone().upcast(),
                false,
                0.0,
            );
            root.add_child(&beam_hub);

            // Continuous 3-flight wrap-around exterior steel stair clearing the r_base=5.2 tower,
            // fully grounded with structural columns, cross-bracing, tower brackets, and outer rails.
            add_lighthouse_exterior_stairs(&mut root, &steel, &steel_dark, &sidewalk);

            let museum_origin = Vector3::new(16.5, 0.0, 4.0);
            let mut museum = add_enterable_room(
                &mut root,
                "MaritimeMuseum",
                museum_origin,
                0.0,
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
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut museum,
                museum_origin,
                0.0,
                "Interior",
                "MaritimeMuseumObjects",
                &maritime_museum_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            for (i, px) in [13.2_f32, 19.8_f32].into_iter().enumerate() {
                let planter = catalog.instantiate_at(
                    CatalogAssetId::FlowerPlanter,
                    &format!("MuseumPlanter_{:02}", i + 1),
                    Vector3::new(px, 0.0, 9.6),
                    Vector3::ZERO,
                    Vector3::ONE,
                )?;
                root.add_child(&planter);
            }
            add_lighthouse_vent_riser(&mut root, mats, mesh_cache)?;
        }
        LandmarkId::ObservationDome => {
            let marble = mat_ref(mats, MaterialKey::Marble);
            let sidewalk = mat_ref(mats, MaterialKey::Sidewalk);
            let cream = mat_ref(mats, MaterialKey::CreamWall);
            let gold = mat_ref(mats, MaterialKey::Gold);
            let steel = mat_ref(mats, MaterialKey::Steel);
            add_cyl_part(&mut root, "DomePlinthCollar", Vector3::new(0.0, 0.42, 0.0), 23.6, 24.2, 0.84, 28, Vector3::ZERO, &sidewalk, false, false, 0.0);
            add_cyl_part(&mut root, "DomePlinth", Vector3::new(0.0, 1.2, 0.0), 22.0, 23.0, 2.4, 28, Vector3::ZERO, &marble, true, true, 0.0);
            add_cyl_part(&mut root, "DomeBaseRing", Vector3::new(0.0, 2.55, 0.0), 22.15, 22.35, 0.52, 28, Vector3::ZERO, &cream, false, false, 0.0);
            add_cached_mesh(
                &mut root,
                "ObservationDomeGlass",
                &mesh_cache.hemisphere_24x10,
                Vector3::new(0.0, OBSERVATION_DOME_BASE_Y_M, 0.0),
                Vector3::new(
                    OBSERVATION_DOME_RADIUS_M * 2.0,
                    OBSERVATION_DOME_HEIGHT_M,
                    OBSERVATION_DOME_RADIUS_M * 2.0,
                ),
                Vector3::ZERO,
                &mats.glass_dome.clone().upcast(),
                false,
                0.0,
            );
            add_cyl_part(&mut root, "DomeApexFinial", Vector3::new(0.0, 33.4, 0.0), 0.35, 1.65, 2.4, 16, Vector3::ZERO, &gold, false, false, 0.0);
            add_interior_lighting(
                &mut root,
                Vector3::new(0.0, 7.0, 0.0),
                Vector3::new(38.0, 22.0, 38.0),
                1.5,
            );

            let core_origin = Vector3::ZERO;
            let mut observatory_core = add_enterable_room(
                &mut root,
                "ObservatoryCore",
                core_origin,
                0.0,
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
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut observatory_core,
                core_origin,
                0.0,
                "Interior",
                "ObservatoryCoreObjects",
                &observatory_core_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                false,
                mats,
                catalog,
            )?;
            add_cyl_part(&mut root, "UpperGallery", Vector3::new(0.0, 8.8, 0.0), 15.5, 15.5, 0.5, 20, Vector3::ZERO, &steel, true, true, VIS_RANGE_INTERIOR_M);
            let rail_segs = 16usize;
            let rail_r = 15.15_f32;
            let chord = 2.0 * rail_r * (std::f32::consts::PI / rail_segs as f32).sin();
            for s in 0..rail_segs {
                let a = (s as f32 + 0.5) / rail_segs as f32 * std::f32::consts::TAU;
                // Keep the south-west ramp landing gap clear.
                if (a - 2.38).abs() < 0.32 {
                    continue;
                }
                add_box_part(
                    &mut root,
                    &format!("UpperGalleryRail_{:02}", s + 1),
                    Vector3::new(a.cos() * rail_r, 9.65, a.sin() * rail_r),
                    Vector3::new(0.18, 0.14, chord + 0.12),
                    Vector3::new(0.0, -a, 0.0),
                    &gold,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
                add_box_part(
                    &mut root,
                    &format!("UpperGalleryPost_{:02}", s + 1),
                    Vector3::new(a.cos() * rail_r, 9.32, a.sin() * rail_r),
                    Vector3::new(0.14, 0.65, 0.14),
                    Vector3::ZERO,
                    &gold,
                    false,
                    false,
                    VIS_RANGE_DETAIL_M,
                );
            }
            add_ramp_part(&mut root, "GalleryRamp", Vector3::new(-10.0, 0.4, 12.0), Vector3::new(-10.0, 8.8, -4.0), 2.8, &steel, VIS_RANGE_INTERIOR_M);

            let mut scope_hub = Node3D::new_alloc();
            scope_hub.set_name("TelescopeHub");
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
                0.0,
            );
            root.add_child(&scope_hub);
            add_trampoline_pad(&mut root, "DomeLaunchPad", Vector3::new(10.0, 0.5, 10.0), 2.4, catalog)?;
            add_dome_trophy_pedestal(&mut root, mats);
            add_dome_vent_and_chute(&mut root, mats, mesh_cache)?;
        }
        LandmarkId::HistoricFort => {
            let stone = mat_ref(mats, MaterialKey::Stone);
            let stone_dark = mat_ref(mats, MaterialKey::StoneDark);
            add_box_part(&mut root, "FortCourtyard", Vector3::new(0.0, 0.3, 0.0), Vector3::new(26.0, 0.6, 26.0), Vector3::ZERO, &stone, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut root, "WallSouth", Vector3::new(0.0, 2.6, 13.0), Vector3::new(18.0, 4.6, 2.6), Vector3::ZERO, &stone_dark, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut root, "WallNorth", Vector3::new(0.0, 2.6, -13.0), Vector3::new(18.0, 4.6, 2.6), Vector3::ZERO, &stone_dark, true, true, VIS_RANGE_BUILDING_M);
            add_box_part(&mut root, "WallEast", Vector3::new(13.0, 2.6, 0.0), Vector3::new(2.6, 4.6, 18.0), Vector3::ZERO, &stone_dark, true, true, VIS_RANGE_BUILDING_M);
            let barracks_origin = Vector3::new(0.0, 0.5, -8.5);
            let mut barracks = add_enterable_room(
                &mut root,
                "Barracks",
                barracks_origin,
                0.0,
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
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut barracks,
                barracks_origin,
                0.0,
                "Interior",
                "BarracksObjects",
                &barracks_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            for (i, (cx, cz, cyaw)) in FORT_CANNONS.into_iter().enumerate() {
                add_cannon(
                    &mut root,
                    &format!("Cannon_{:02}", i + 1),
                    Vector3::new(cx, 0.6, cz),
                    cyaw,
                    catalog,
                )?;
            }
        }
        LandmarkId::CarnivalPier => {
            let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
            let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
            let bridge_red = mat_ref(mats, MaterialKey::BridgeRed);
            let cream_wall = mat_ref(mats, MaterialKey::CreamWall);
            let carnival_stripe = mat_ref(mats, MaterialKey::CarnivalStripe);
            let gold = mat_ref(mats, MaterialKey::Gold);

            // Primary pier deck + seaward boardwalk extension + L-shaped southern midway plaza apron.
            // Visibility range 0.0 ensures the south-jutting pier silhouette reads from high altitude.
            add_box_part(&mut root, "PierDeck", Vector3::new(0.0, 0.35, 0.0), Vector3::new(36.0, 0.7, 30.0), Vector3::ZERO, &wood_plank, true, true, 0.0);
            add_box_part(&mut root, "SeawardPierDeck", Vector3::new(0.0, 0.35, 38.5), Vector3::new(28.0, 0.7, 47.0), Vector3::ZERO, &wood_plank, true, true, 0.0);
            add_box_part(&mut root, "SouthMidwayApron", Vector3::new(-24.0, 0.35, 51.0), Vector3::new(20.0, 0.7, 22.0), Vector3::ZERO, &wood_plank, true, true, 0.0);

            // Heavy timber fascia skirts beneath outer boardwalk edges.
            for (name, pos, size) in [
                ("PierFasciaEast", Vector3::new(14.0, -0.25, 38.5), Vector3::new(0.7, 0.65, 47.4)),
                ("PierFasciaWestUpper", Vector3::new(-14.0, -0.25, 27.5), Vector3::new(0.7, 0.65, 25.4)),
                ("PierFasciaApronNorth", Vector3::new(-24.0, -0.25, 40.0), Vector3::new(20.4, 0.65, 0.7)),
                ("PierFasciaApronWest", Vector3::new(-34.0, -0.25, 51.0), Vector3::new(0.7, 0.65, 22.4)),
                ("PierFasciaSouth", Vector3::new(-10.0, -0.25, 62.0), Vector3::new(48.4, 0.65, 0.7)),
            ] {
                add_box_part(&mut root, name, pos, size, Vector3::ZERO, &wood_dark, false, false, 0.0);
            }

            // Stout timber pilings extending from y = -14.0 seabed up to deck underside (y = 0.0).
            let mut piling_idx = 0usize;
            for &(px, pz) in &[
                (-16.0_f32, 12.0_f32), (-8.0, 12.0), (0.0, 12.0), (8.0, 12.0), (16.0, 12.0),
                (-12.5, 22.0), (0.0, 22.0), (12.5, 22.0),
                (-12.5, 32.0), (0.0, 32.0), (12.5, 32.0),
                (-12.5, 42.0), (0.0, 42.0), (12.5, 42.0),
                (-12.5, 52.0), (0.0, 52.0), (12.5, 52.0),
                (-12.5, 60.5), (0.0, 60.5), (12.5, 60.5),
                (-32.5, 42.0), (-22.5, 42.0),
                (-32.5, 51.0), (-22.5, 51.0),
                (-32.5, 60.5), (-22.5, 60.5),
            ] {
                piling_idx += 1;
                add_cyl_part(
                    &mut root,
                    &format!("PierPiling_{piling_idx:02}"),
                    Vector3::new(px, -7.0, pz),
                    0.52,
                    0.58,
                    14.0,
                    8,
                    Vector3::ZERO,
                    &wood_dark,
                    false,
                    true,
                    0.0,
                );
            }

            // Chunky perimeter timber railings along seaward drop-offs (open at deck transitions).
            for (name, pos, size) in [
                ("PierRailEast", Vector3::new(13.65, 1.35, 38.5), Vector3::new(0.45, 0.25, 46.8)),
                ("PierRailEastLow", Vector3::new(13.65, 0.95, 38.5), Vector3::new(0.35, 0.16, 46.8)),
                ("PierRailWestUpper", Vector3::new(-13.65, 1.35, 27.5), Vector3::new(0.45, 0.25, 25.0)),
                ("PierRailWestUpperLow", Vector3::new(-13.65, 0.95, 27.5), Vector3::new(0.35, 0.16, 25.0)),
                ("PierRailApronNorth", Vector3::new(-24.0, 1.35, 40.35), Vector3::new(20.0, 0.25, 0.45)),
                ("PierRailApronNorthLow", Vector3::new(-24.0, 0.95, 40.35), Vector3::new(20.0, 0.16, 0.35)),
                ("PierRailApronWest", Vector3::new(-33.65, 1.35, 51.0), Vector3::new(0.45, 0.25, 21.6)),
                ("PierRailApronWestLow", Vector3::new(-33.65, 0.95, 51.0), Vector3::new(0.35, 0.16, 21.6)),
                ("PierRailSouth", Vector3::new(-10.0, 1.35, 61.65), Vector3::new(47.6, 0.25, 0.45)),
                ("PierRailSouthLow", Vector3::new(-10.0, 0.95, 61.65), Vector3::new(47.6, 0.16, 0.35)),
            ] {
                add_box_part(&mut root, name, pos, size, Vector3::ZERO, &wood_dark, false, true, VIS_RANGE_BUILDING_M);
            }
            for (i, &(rx, rz)) in [
                (13.65_f32, 16.0_f32), (13.65, 26.0), (13.65, 36.0), (13.65, 46.0), (13.65, 56.0), (13.65, 61.65),
                (-13.65, 16.0), (-13.65, 26.0), (-13.65, 36.0), (-13.65, 40.35),
                (-23.5, 40.35), (-33.65, 40.35), (-33.65, 51.0), (-33.65, 61.65),
                (-22.0, 61.65), (-10.0, 61.65), (2.0, 61.65),
            ]
            .iter()
            .enumerate()
            {
                add_box_part(&mut root, &format!("PierRailPost_{:02}", i + 1), Vector3::new(rx, 1.10, rz), Vector3::new(0.45, 0.95, 0.45), Vector3::ZERO, &cream_wall, false, false, VIS_RANGE_BUILDING_M);
            }

            // Festive archway framing the entrance onto SeawardPierDeck (tall clearance for camera & players).
            add_box_part(&mut root, "PierArchWest", Vector3::new(-12.2, 4.6, 15.8), Vector3::new(1.1, 7.8, 1.1), Vector3::ZERO, &bridge_red, true, true, 0.0);
            add_box_part(&mut root, "PierArchEast", Vector3::new(12.2, 4.6, 15.8), Vector3::new(1.1, 7.8, 1.1), Vector3::ZERO, &bridge_red, true, true, 0.0);
            add_box_part(&mut root, "PierArchBeam", Vector3::new(0.0, 8.2, 15.8), Vector3::new(26.0, 1.3, 1.4), Vector3::ZERO, &carnival_stripe, true, false, 0.0);
            add_box_part(&mut root, "PierArchTrim", Vector3::new(0.0, 9.0, 15.8), Vector3::new(26.8, 0.35, 1.6), Vector3::ZERO, &gold, false, false, 0.0);

            // Festive striped awning kiosks along seaward boardwalk edges (center walkway & spawn stay wide open).
            for (idx, (kx, kz, kyaw)) in [
                (10.6_f32, 28.0_f32, -std::f32::consts::FRAC_PI_2),
                (10.6, 40.0, -std::f32::consts::FRAC_PI_2),
                (10.6, 52.0, -std::f32::consts::FRAC_PI_2),
                (-28.8, 47.0, std::f32::consts::FRAC_PI_2),
                (-28.8, 55.5, std::f32::consts::FRAC_PI_2),
            ]
            .into_iter()
            .enumerate()
            {
                let kiosk = catalog.instantiate_at(
                    CatalogAssetId::BoardwalkKiosk,
                    &format!("BoardwalkKiosk_{:02}", idx + 1),
                    Vector3::new(kx, 0.70, kz),
                    Vector3::new(0.0, kyaw, 0.0),
                    Vector3::ONE,
                )?;
                root.add_child(&kiosk);
            }

            add_box_part(&mut root, "WheelSupportWest", Vector3::new(-4.0, 10.0, -6.0), Vector3::new(1.2, 20.0, 1.4), Vector3::new(0.0, 0.0, -0.22), &bridge_red, true, true, 0.0);
            add_box_part(&mut root, "WheelSupportEast", Vector3::new(4.0, 10.0, -6.0), Vector3::new(1.2, 20.0, 1.4), Vector3::new(0.0, 0.0, 0.22), &bridge_red, true, true, 0.0);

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
                0.0,
            );
            let spoke_mat: Gd<Material> = mats.cream_wall.clone().upcast();
            let blue_mat: Gd<Material> = mats.pastel_blue.clone().upcast();
            let stripe_mat: Gd<Material> = mats.carnival_stripe.clone().upcast();
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                add_cached_mesh(
                    &mut wheel,
                    &format!("Spoke_{:02}", i + 1),
                    &mesh_cache.box_unit,
                    Vector3::ZERO,
                    Vector3::new(0.35, 27.6, 0.35),
                    Vector3::new(0.0, 0.0, a),
                    &spoke_mat,
                    false,
                    0.0,
                );
                add_cached_mesh(
                    &mut wheel,
                    &format!("Gondola_{:02}", i + 1),
                    &mesh_cache.box_unit,
                    Vector3::new(a.cos() * 13.7, a.sin() * 13.7, 0.0),
                    Vector3::new(2.6, 2.2, 2.6),
                    Vector3::ZERO,
                    if i % 2 == 0 { &blue_mat } else { &stripe_mat },
                    false,
                    0.0,
                );
            }
            root.add_child(&wheel);

            let booth_origin = Vector3::new(-12.0, 0.5, 4.0);
            let mut midway_booth = add_enterable_room(
                &mut root,
                "MidwayBooth",
                booth_origin,
                0.0,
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
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut midway_booth,
                booth_origin,
                0.0,
                "Interior",
                "MidwayBoothObjects",
                &midway_booth_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                true,
                mats,
                catalog,
            )?;
            add_trampoline_pad(&mut root, "CarnivalBouncePad", Vector3::new(11.0, 0.7, 6.0), 2.8, catalog)?;
        }
        LandmarkId::MetroSkybridgePlaza => {
            let stone = mat_ref(mats, MaterialKey::Stone);
            let steel = mat_ref(mats, MaterialKey::Steel);
            let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
            let gold = mat_ref(mats, MaterialKey::Gold);
            add_box_part(&mut root, "MetroPlazaFloor", Vector3::new(0.0, 0.14, 0.0), Vector3::new(34.0, 0.28, 28.0), Vector3::ZERO, &stone, false, true, VIS_RANGE_BUILDING_M);
            let concourse_origin = Vector3::new(-7.5, 0.28, -6.5);
            let mut metro_concourse = add_enterable_room(
                &mut root,
                "MetroConcourse",
                concourse_origin,
                0.0,
                14.0,
                5.4,
                12.0,
                0.4,
                4.8,
                3.6,
                MaterialKey::Steel,
                MaterialKey::MarbleDark,
                MaterialKey::SteelDark,
                MaterialKey::VentMetal,
                mats,
            );
            attach_landmark_room_interior(
                &mut root,
                &mut metro_concourse,
                concourse_origin,
                0.0,
                "Interior",
                "MetroConcourseObjects",
                &metro_concourse_interior_spec(),
                ROOM_FLOOR_TOP_Y_M,
                false,
                mats,
                catalog,
            )?;
            add_interior_lighting(
                &mut root,
                Vector3::new(-7.5, 3.0, -6.5),
                Vector3::new(13.0, 5.0, 11.0),
                1.4,
            );
            add_ramp_part(
                &mut root,
                "HelipadRamp",
                Vector3::new(10.5, 0.28, 10.0),
                Vector3::new(10.5, 5.6, -2.5),
                3.4,
                &steel,
                VIS_RANGE_BUILDING_M,
            );
            add_cyl_part(
                &mut root,
                "HelipadDeck",
                Vector3::new(10.5, 5.4, -7.0),
                6.4,
                6.4,
                0.55,
                16,
                Vector3::ZERO,
                &steel_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            add_cyl_part(
                &mut root,
                "HelipadRing",
                Vector3::new(10.5, 5.72, -7.0),
                5.0,
                5.0,
                0.08,
                16,
                Vector3::ZERO,
                &gold,
                false,
                false,
                VIS_RANGE_DETAIL_M,
            );
            add_box_part(
                &mut root,
                "HelipadSupport",
                Vector3::new(10.5, 2.7, -7.0),
                Vector3::new(4.2, 5.4, 4.2),
                Vector3::ZERO,
                &steel_dark,
                true,
                true,
                VIS_RANGE_BUILDING_M,
            );
            let mut radar_hub = Node3D::new_alloc();
            radar_hub.set_name("RadarDishHub");
            radar_hub.set_position(Vector3::new(-7.5, 6.2, -6.5));
            add_cached_mesh(
                &mut radar_hub,
                "RadarBar",
                &mesh_cache.box_unit,
                Vector3::new(0.0, 0.6, 0.0),
                Vector3::new(5.2, 0.65, 0.8),
                Vector3::ZERO,
                &mats.gold.clone().upcast(),
                false,
                VIS_RANGE_BUILDING_M,
            );
            root.add_child(&radar_hub);
            let horn_post = catalog.instantiate_at(
                CatalogAssetId::ExpressHornPost,
                "ExpressHornPost",
                Vector3::new(-1.0, 0.28, 6.5),
                Vector3::ZERO,
                Vector3::ONE,
            )?;
            root.add_child(&horn_post);
            add_trampoline_pad(&mut root, "HelipadUpdraft", Vector3::new(10.5, 5.72, -7.0), 2.5, catalog)?;
            add_metro_ep4_fixtures(&mut root, mats, mesh_cache);
        }
        _ => {}
    }

    build_hoard_den_node(&mut root, hoard_local, catalog)?;
    Ok(root)
}

pub fn collect_megalopolis_spawns(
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
        LandmarkId::CoastalLighthouse => {
            spinners.push(SpinnerSpec {
                node_name: "BeamHub",
                axis: Vector3::UP,
                speed: 0.7,
            });
            spinners.push(SpinnerSpec {
                node_name: LIGHTHOUSE_VENT_FAN_NAME,
                axis: Vector3::UP,
                speed: 4.5,
            });
            for (mx, mz) in [(14.5, 3.0), (18.5, 3.0), (16.5, 6.0)] {
                props.push(PropSpawn { kind: PropKind::ModelShip, pos: wpos(Vector3::new(mx, 1.0, mz)), yaw, scale: 1.2, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(12.5, 0.5, 10.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(19.5, 0.6, 10.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(-6.0, 0.4, 9.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(14.5, 0.55, 11.2)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&maritime_museum_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(16.5, 0.0, 4.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(16.5, 0.24, 5.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Fisherman, NpcActivity::BuildingRoam, wpos(Vector3::new(-8.5, 0.08, 7.0)), yaw + 1.2, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(8.0, 0.08, 12.0)), yaw - 0.5, id));
            npcs.push(NpcSpawn::new(NpcRole::Commuter, wpos(Vector3::new(16.0, 0.3, 14.0)), yaw, id));
        }
        LandmarkId::ObservationDome => {
            spinners.push(SpinnerSpec {
                node_name: "TelescopeHub",
                axis: Vector3::UP,
                speed: 0.35,
            });
            for fan in observation_dome_vent_spec().fans {
                spinners.push(SpinnerSpec {
                    node_name: fan.name,
                    axis: Vector3::new(fan.axis[0], fan.axis[1], fan.axis[2]),
                    speed: fan.spin_rad_s,
                });
            }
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
            props.push(PropSpawn {
                kind: PropKind::StoryGlowingTrophy,
                pos: wpos(Vector3::new(
                    DOME_TROPHY_LOCAL_M[0],
                    DOME_TROPHY_LOCAL_M[1],
                    DOME_TROPHY_LOCAL_M[2],
                )),
                yaw,
                scale: 1.0,
                landmark: id,
            });
            props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(-6.5, 0.6, 14.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(6.5, 0.6, 14.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(3.0, 0.55, 13.0)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&observatory_core_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::ZERO,
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            // Index 0 gives variant_seed = (24 * 31 + 0) = 744, 744 % 6 == 0 -> PersonKind::VestGrandpa (StoryLocalId::Founder).
            npcs.push(NpcSpawn::with_activity(
                NpcRole::Patron,
                NpcActivity::Hangout,
                wpos(Vector3::new(
                    DOME_FOUNDER_LOCAL_M[0],
                    DOME_FOUNDER_LOCAL_M[1],
                    DOME_FOUNDER_LOCAL_M[2],
                )),
                yaw,
                id,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-8.0, 9.05, -10.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(8.5, 9.05, -8.0)), yaw - 0.8, id));
            npcs.push(NpcSpawn::new(NpcRole::MuseumGuard, wpos(Vector3::new(-5.0, 0.4, 11.5)), yaw + 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.35, 13.0)), yaw - 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Shopper, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.24, 2.5)), yaw, id));
        }
        LandmarkId::HistoricFort => {
            for (cx, cz, cyaw) in FORT_CANNONS {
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
            props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(-8.5, 0.8, 0.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Barrel, pos: wpos(Vector3::new(8.0, 1.0, -3.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(9.5, 0.9, 8.5)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&barracks_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(0.0, 0.5, -8.5),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.74, -7.2)), yaw, id));
            npcs.push(NpcSpawn::new(NpcRole::MuseumGuard, wpos(Vector3::new(-4.0, 0.7, -2.0)), yaw + 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Fisherman, NpcActivity::BuildingRoam, wpos(Vector3::new(7.5, 0.60, 6.5)), yaw - 0.8, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Hiker, NpcActivity::BuildingRoam, wpos(Vector3::new(-6.5, 0.60, 6.5)), yaw, id));
        }
        LandmarkId::CarnivalPier => {
            spinners.push(SpinnerSpec {
                node_name: "FerrisWheelHub",
                axis: Vector3::BACK,
                speed: 0.42,
            });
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
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(-6.0, 0.85, 8.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PieTray, pos: wpos(Vector3::new(-8.5, 0.85, 10.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(12.5, 1.0, 11.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::BeachBall, pos: wpos(Vector3::new(2.0, 1.1, 12.0)), yaw, scale: 1.1, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&midway_booth_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-12.0, 0.5, 4.0),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-12.0, 0.74, 5.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(0.0, 0.70, 2.0)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(4.5, 0.70, 11.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(-7.5, 0.8, 10.0)), yaw + 0.5, id));
            npcs.push(NpcSpawn::new(NpcRole::Musician, wpos(Vector3::new(7.5, 0.8, 10.0)), yaw - 0.5, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::BuildingRoam, wpos(Vector3::new(-4.0, 0.70, 11.5)), yaw, id));
        }
        LandmarkId::MetroSkybridgePlaza => {
            spinners.push(SpinnerSpec {
                node_name: "RadarDishHub",
                axis: Vector3::UP,
                speed: 1.1,
            });
            gags.push(GagTrigger {
                kind: GagKind::Trampoline,
                pos: wpos(Vector3::new(10.5, 6.2, -7.0)),
                dir: local_dir_to_world(yaw, Vector3::new(-0.35, 1.0, 0.25)),
                radius: 3.1,
                power: 34.0,
                label: "HELIPAD UPDRAFT!",
                landmark: id,
            });
            gags.push(GagTrigger {
                kind: GagKind::BellShockwave,
                pos: wpos(Vector3::new(-1.0, 2.2, 6.5)),
                dir: Vector3::UP,
                radius: 13.0,
                power: 28.0,
                label: "EXPRESS HORN BLAST!",
                landmark: id,
            });
            for (sx, sz) in [(-11.0, 2.5), (-8.5, 4.0), (2.5, 5.5), (5.5, 7.5)] {
                props.push(PropSpawn { kind: PropKind::Suitcase, pos: wpos(Vector3::new(sx, 0.55, sz)), yaw, scale: 1.0, landmark: id });
            }
            for (cx, cz) in [(8.5, 11.2), (12.5, 11.2), (2.5, 10.5)] {
                props.push(PropSpawn { kind: PropKind::TrafficCone, pos: wpos(Vector3::new(cx, 0.45, cz)), yaw, scale: 1.0, landmark: id });
            }
            props.push(PropSpawn { kind: PropKind::CoffeeCup, pos: wpos(Vector3::new(-4.5, 0.58, 3.2)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::PizzaBox, pos: wpos(Vector3::new(-2.8, 0.58, 3.5)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::Skateboard, pos: wpos(Vector3::new(4.0, 0.48, 2.5)), yaw: yaw + 0.5, scale: 1.1, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(-14.0, 0.65, 5.0)), yaw, scale: 1.0, landmark: id });
            props.push(PropSpawn { kind: PropKind::TrashCan, pos: wpos(Vector3::new(14.0, 0.65, 5.0)), yaw, scale: 1.0, landmark: id });
            props.extend(collect_interior_prop_spawns(
                &generate_interior(&metro_concourse_interior_spec()),
                id,
                origin,
                yaw,
                Vector3::new(-7.5, 0.28, -6.5),
                ROOM_FLOOR_TOP_Y_M,
                0.0,
            ));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(-7.5, 0.52, -5.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Commuter, NpcActivity::BuildingRoam, wpos(Vector3::new(10.5, 5.68, -2.5)), yaw + 0.6, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Skater, NpcActivity::BuildingRoam, wpos(Vector3::new(5.5, 0.28, 3.5)), yaw - 0.8, id));
            npcs.push(NpcSpawn::new(NpcRole::MuseumGuard, wpos(Vector3::new(-10.5, 0.35, 7.5)), yaw + 0.3, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Tourist, NpcActivity::BuildingRoam, wpos(Vector3::new(-1.0, 0.28, 10.5)), yaw, id));
            npcs.push(NpcSpawn::with_activity(NpcRole::Chef, NpcActivity::Hangout, wpos(Vector3::new(-3.5, 0.35, 2.5)), yaw, id));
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
    use crate::world::builders::vents::{
        SegmentFrame, compute_segment_frame, compute_segment_wall_slabs,
        point_inside_segment_bore, validate_vent_duct_spec,
    };

    #[test]
    fn coastal_lighthouse_vent_spec_validates_and_clears_tower_stairs_and_museum() {
        let spec = coastal_lighthouse_vent_spec();
        validate_vent_duct_spec(&spec).expect("CoastalLighthouse vent spec must validate");
        assert!(spec.segments.len() >= 3);
        for seg in spec.segments {
            assert!(seg.inner_width_m >= 1.8);
            assert!(seg.inner_height_m >= 1.8);
        }

        let slabs = compute_segment_wall_slabs(spec.segments).expect("slab carving succeeds");
        let frames: Vec<SegmentFrame> = spec
            .segments
            .iter()
            .map(|s| compute_segment_frame(s).expect("frame"))
            .collect();
        for slab in &slabs {
            for (j, other_seg) in spec.segments.iter().enumerate() {
                if j == slab.segment_index {
                    continue;
                }
                assert!(
                    !point_inside_segment_bore(slab.center, &frames[j], other_seg, 0.05),
                    "Slab {}_{} blocks segment '{}'",
                    spec.segments[slab.segment_index].name,
                    slab.wall_label,
                    other_seg.name
                );
            }
        }

        // Verify exterior riser outer face clears StairFlight2 (x <= 8.1) and sits above MaritimeMuseum roof (y = 4.96).
        let (a_min, a_max) = LIGHTHOUSE_VENT_AABS_LOCAL_M[0];
        let (b_min, b_max) = LIGHTHOUSE_VENT_AABS_LOCAL_M[1];
        assert!(a_min[1] >= 4.96, "Intake must clear MaritimeMuseum roof top");
        assert!(b_min[1] >= 4.96, "Riser must clear MaritimeMuseum roof top");
        // Lower vertical riser centerline at x=9.8 with outer half-width 1.13 -> min_x=8.67 > 8.1.
        let riser = &spec.segments[1];
        let riser_half_outer = riser.inner_width_m * 0.5 + riser.wall_thick_m;
        assert!(riser.start[0] - riser_half_outer > 8.1);
        assert!(a_max[0] < 32.0 && b_max[1] < 32.0);

        // Verify riser support pier clears StairFlight2 (x <= 8.1) and MaritimeMuseum's west wall outer face (x = 10.325).
        let pier_min_x = LIGHTHOUSE_RISER_PIER_CENTER_X_M - LIGHTHOUSE_RISER_PIER_WIDTH_M * 0.5;
        let pier_max_x = LIGHTHOUSE_RISER_PIER_CENTER_X_M + LIGHTHOUSE_RISER_PIER_WIDTH_M * 0.5;
        assert!(pier_min_x > 8.1, "pier_min_x={pier_min_x} must clear StairFlight2");
        assert!((pier_max_x - 10.325).abs() < 1e-3, "pier_max_x={pier_max_x} must meet museum west wall");

        // Verify IntakeAccessRamp top surface meets MuseumRoofIntake bore floor (y = 5.15) flush.
        let intake = &spec.segments[0];
        let intake_bore_floor_y = intake.start[1] - intake.inner_height_m * 0.5;
        let ramp_top_y = LIGHTHOUSE_INTAKE_RAMP_TOP_Y_M + LIGHTHOUSE_STAIR_FLIGHT_HALF_THICK_M;
        assert!((ramp_top_y - intake_bore_floor_y).abs() < 1e-3, "ramp_top={ramp_top_y} != bore={intake_bore_floor_y}");

        // Verify every riser wall-tie bracket clears MuseumRoofIntake top (7.23) and maintains > 2.8 m
        // vertical clearance from StairFlight2 across z ∈ [-0.72, +0.72].
        let intake_top_y = intake.start[1] + intake.inner_height_m * 0.5 + intake.wall_thick_m;
        for by in LIGHTHOUSE_RISER_BRACKET_YS_M {
            assert!(by - 0.14 > intake_top_y, "bracket y={by} overlaps MuseumRoofIntake top={intake_top_y}");
            for sz in [-0.72_f32, 0.72] {
                let stair_t = (5.7 - sz) / (5.7 - (-6.8));
                let stair_y = 7.5 + stair_t * (15.0 - 7.5);
                assert!((by - stair_y).abs() > 2.8, "bracket y={by} intrudes on StairFlight2 y={stair_y} at z={sz}");
            }
        }
    }

    #[test]
    fn observation_dome_vent_spec_validates_and_clears_ramp_and_pad() {
        let spec = observation_dome_vent_spec();
        validate_vent_duct_spec(&spec).expect("ObservationDome vent spec must validate");
        assert_eq!(spec.segments.len(), 3);
        assert_eq!(spec.fans.len(), DOME_VENT_FAN_NAMES.len());
        for seg in spec.segments {
            assert!(seg.inner_width_m >= 1.8);
            assert!(seg.inner_height_m >= 1.8);
        }

        let slabs = compute_segment_wall_slabs(spec.segments).expect("slab carving succeeds");
        let frames: Vec<SegmentFrame> = spec
            .segments
            .iter()
            .map(|s| compute_segment_frame(s).expect("frame"))
            .collect();
        for slab in &slabs {
            for (j, other_seg) in spec.segments.iter().enumerate() {
                if j == slab.segment_index {
                    continue;
                }
                assert!(
                    !point_inside_segment_bore(slab.center, &frames[j], other_seg, 0.05),
                    "Slab {}_{} blocks segment '{}'",
                    spec.segments[slab.segment_index].name,
                    slab.wall_label,
                    other_seg.name
                );
            }
        }

        // Verify vent AABBs strictly stay west of GalleryRamp (x >= -11.4) and away from DomeLaunchPad (x = 10, z = 10).
        let (a_min, a_max) = DOME_VENT_AABS_LOCAL_M[0];
        let (b_min, b_max) = DOME_VENT_AABS_LOCAL_M[1];
        assert!(a_max[0] < -11.4, "Intake must stay west of GalleryRamp");
        assert!(b_max[0] < -11.4, "Riser/exit must stay west of GalleryRamp");
        assert!(a_min[0] > -40.0 && b_min[0] > -40.0);

        // Ensure ring entry sits cleanly on UpperGallery (r < 15.5) and clear of GalleryRamp.
        let ring_r = (DOME_RING_ENTRY_LOCAL_M[0].powi(2) + DOME_RING_ENTRY_LOCAL_M[2].powi(2)).sqrt();
        assert!(ring_r < 15.5, "DOME_RING_ENTRY_LOCAL_M must land on UpperGallery, r={ring_r}");
        assert!(DOME_RING_ENTRY_LOCAL_M[0] < -11.4, "Ring entry must clear GalleryRamp");

        // Ensure Founder sits cleanly on UpperGallery.
        let founder_r = (DOME_FOUNDER_LOCAL_M[0].powi(2) + DOME_FOUNDER_LOCAL_M[2].powi(2)).sqrt();
        assert!(founder_r < 15.5);

        // Verify access ramp and intake mouth stay inside ObservationDome flatten_radius = 40.0.
        let dome_r = LandmarkId::ObservationDome.spec().flatten_radius;
        for pt in [
            DOME_INTAKE_VENT_LOCAL_M,
            [-25.0, 0.24, 12.0],
            DOME_RING_ENTRY_LOCAL_M,
            DOME_FOUNDER_LOCAL_M,
            DOME_DUMP_CHUTE_COLLAR_LOCAL_M,
        ] {
            let horiz = (pt[0] * pt[0] + pt[2] * pt[2]).sqrt();
            assert!(horiz < dome_r, "Point {pt:?} exceeds dome flatten_radius {dome_r}");
        }
        assert!(b_max[1] < 12.5);
    }

    #[test]
    fn observation_dome_founder_spawn_resolves_to_vest_grandpa() {
        let spawns = collect_megalopolis_spawns(LandmarkId::ObservationDome, Vector3::ZERO, 0.0);
        let founder_matches: Vec<(usize, &NpcSpawn)> = spawns
            .npcs
            .iter()
            .enumerate()
            .filter(|(idx, sp)| {
                let seed = (LandmarkId::ObservationDome as usize)
                    .wrapping_mul(31)
                    .wrapping_add(*idx);
                crate::physics::people::PersonKind::for_npc_role(sp.role, seed)
                    == Some(crate::physics::people::PersonKind::VestGrandpa)
            })
            .collect();
        assert_eq!(
            founder_matches.len(),
            1,
            "Exactly one ObservationDome NPC should resolve to PersonKind::VestGrandpa (Founder)"
        );
        let (idx, sp) = founder_matches[0];
        assert_eq!(idx, 0);
        assert_eq!(sp.activity, NpcActivity::Hangout);
        let expected = Vector3::new(
            DOME_FOUNDER_LOCAL_M[0],
            DOME_FOUNDER_LOCAL_M[1],
            DOME_FOUNDER_LOCAL_M[2],
        );
        assert!((sp.pos - expected).length() < 1e-4);
    }

    #[test]
    fn megalopolis_ep4_constants_stay_within_flatten_radii() {
        let metro_r = LandmarkId::MetroSkybridgePlaza.spec().flatten_radius;
        for pt in [
            METRO_TURNSTILE_LOCAL_M,
            METRO_DEPARTURE_BOARD_LOCAL_M,
            METRO_UPDRAFT_GUIDE_LOCAL_M,
        ] {
            let horiz = (pt[0] * pt[0] + pt[2] * pt[2]).sqrt();
            assert!(horiz + 4.5 <= metro_r, "Point {pt:?} too close to metro flatten_radius {metro_r}");
        }

        let dome_r = LandmarkId::ObservationDome.spec().flatten_radius;
        for pt in [
            DOME_ATRIUM_LOCK_LOCAL_M,
            DOME_TROPHY_LOCAL_M,
            DOME_INTAKE_VENT_LOCAL_M,
            DOME_RING_ENTRY_LOCAL_M,
            DOME_FOUNDER_LOCAL_M,
        ] {
            let horiz = (pt[0] * pt[0] + pt[2] * pt[2]).sqrt();
            assert!(horiz < dome_r);
        }
    }

    #[test]
    fn observation_dome_hemisphere_seats_on_ring_and_meets_finial() {
        assert!(OBSERVATION_DOME_BASE_Y_M >= OBSERVATION_DOME_RING_TOP_Y_M - 0.10);
        assert!(OBSERVATION_DOME_RADIUS_M <= OBSERVATION_DOME_RING_INNER_R_M);
        let apex_y = OBSERVATION_DOME_BASE_Y_M + OBSERVATION_DOME_HEIGHT_M;
        assert!((32.2..=33.4).contains(&apex_y), "apex_y={apex_y}");
    }
}
