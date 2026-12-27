//! Pure-Rust, Godot-free sculpted 3D mesh builders for Frizzy Foe's 3 stylized heavy
//! utility road vehicles: Garbage Truck, Ice Cream Truck, and Dump Truck.
//!
//! # Coordinate & Material Invariants
//! - `+Z` forward (front bumper), `+Y` up (`Y = 0.0` ground contact via `.ground_to_zero()`),
//!   `+X` vehicle left (LHD driver side; `-X` passenger side).
//! - Populates all 5 channels of [`VehicleMeshSet`] (`paint`, `chrome`, `matte`, `glass`,
//!   `emissive`) with Godot CW front-face winding enforced by [`super::primitives`].
//! - All geometry is pure Rust (`cargo test` runnable without Godot) and free of runtime panics.

use super::primitives::{
    COLOR_ALUMINUM, COLOR_AMBER_LIGHT, COLOR_CHASSIS_DARK, COLOR_CHROME, COLOR_DARK_METAL,
    COLOR_DARK_TRIM, COLOR_GLASS_TINT, COLOR_INTERIOR_DARK, COLOR_SEAT_CHARCOAL, MirrorStyle,
    TreadStyle, VehicleMeshSet, WheelSpec, add_axle_wheels, add_beacon, add_box, add_bumper,
    add_cylinder, add_cylinder_between, add_dashboard, add_door_handle, add_extruded_profile_x,
    add_extruded_profile_z, add_headlight_rect, add_headlight_round, add_hemisphere,
    add_lofted_sections, add_rounded_box, add_seat, add_side_mirror, add_slatted_grille,
    add_sphere, add_steering_wheel, add_swirl_cone, add_taillight, add_torus, add_tube_path,
    add_turn_signal, add_wheel_arch_well, add_window_pane, add_wiper, rounded_rect_ring_xy,
};
use crate::world::mesh_batch::MeshBuffer;
use std::f32::consts::{FRAC_PI_2, PI};

// ---------------------------------------------------------------------------
// Palette constants
// ---------------------------------------------------------------------------

const COLOR_GARBAGE_GREEN: [f32; 4] = [0.44, 0.72, 0.28, 1.0];
const COLOR_GARBAGE_GREEN_DARK: [f32; 4] = [0.34, 0.58, 0.21, 1.0];
const COLOR_GARBAGE_CAB_WHITE: [f32; 4] = [0.95, 0.96, 0.94, 1.0];
const COLOR_GARBAGE_HOPPER_WHITE: [f32; 4] = [0.93, 0.94, 0.92, 1.0];
const COLOR_GARBAGE_BUMPER_GREY: [f32; 4] = [0.76, 0.78, 0.80, 1.0];

const COLOR_IC_CREAM: [f32; 4] = [0.97, 0.95, 0.88, 1.0];
const COLOR_IC_CREAM_SHADE: [f32; 4] = [0.89, 0.86, 0.78, 1.0];
const COLOR_IC_PINK: [f32; 4] = [0.96, 0.72, 0.78, 1.0];
const COLOR_IC_STRIPE_PINK: [f32; 4] = [0.95, 0.58, 0.68, 1.0];
const COLOR_IC_SEAT_CORAL: [f32; 4] = [0.84, 0.44, 0.48, 1.0];
const COLOR_IC_SWIRL_PINK: [f32; 4] = [0.98, 0.56, 0.72, 1.0];
const COLOR_IC_SWIRL_YELLOW: [f32; 4] = [0.99, 0.88, 0.46, 1.0];
const COLOR_IC_SWIRL_MINT: [f32; 4] = [0.52, 0.88, 0.82, 1.0];
const COLOR_IC_SWIRL_CREAM: [f32; 4] = [0.98, 0.94, 0.84, 1.0];
const COLOR_CONDIMENT_RED: [f32; 4] = [0.88, 0.20, 0.22, 1.0];
const COLOR_CONDIMENT_YELLOW: [f32; 4] = [0.96, 0.82, 0.22, 1.0];
const COLOR_CONDIMENT_BERRY: [f32; 4] = [0.92, 0.42, 0.58, 1.0];

const COLOR_DUMP_ORANGE: [f32; 4] = [0.95, 0.54, 0.14, 1.0];
const COLOR_DUMP_ORANGE_DARK: [f32; 4] = [0.82, 0.44, 0.10, 1.0];
const COLOR_DUMP_STEEL: [f32; 4] = [0.46, 0.48, 0.52, 1.0];

// ---------------------------------------------------------------------------
// Shared heavy-vehicle sub-assembly helpers
// ---------------------------------------------------------------------------

/// Append a horizontal cylindrical metallic fuel/air tank with twin dark mounting straps.
fn add_side_fuel_tank(set: &mut VehicleMeshSet, center: [f32; 3], radius_m: f32, length_m: f32) {
    add_cylinder(
        &mut set.chrome,
        center,
        radius_m,
        radius_m,
        length_m,
        14,
        [FRAC_PI_2, 0.0, 0.0],
        true,
        true,
        COLOR_ALUMINUM,
    );
    // Slightly domed metallic end caps.
    for sz in [-1.0_f32, 1.0_f32] {
        let cap_rot = if sz > 0.0 {
            [FRAC_PI_2, 0.0, 0.0]
        } else {
            [-FRAC_PI_2, 0.0, 0.0]
        };
        add_hemisphere(
            &mut set.chrome,
            [center[0], center[1], center[2] + sz * length_m * 0.5],
            radius_m,
            radius_m * 0.32,
            12,
            3,
            cap_rot,
            false,
            COLOR_ALUMINUM,
        );
    }
    // Twin dark-metal mounting straps.
    for dz in [-length_m * 0.28, length_m * 0.28] {
        add_torus(
            &mut set.matte,
            [center[0], center[1], center[2] + dz],
            radius_m * 1.01,
            radius_m * 0.09,
            14,
            6,
            [FRAC_PI_2, 0.0, 0.0],
            COLOR_DARK_TRIM,
        );
    }
}

struct ChassisSpec {
    z_rear_m: f32,
    z_front_m: f32,
    y_rail_m: f32,
    rail_half_x_m: f32,
    front_axle_z_m: f32,
    rear_axle_z_m: f32,
    wheel_radius_m: f32,
}

/// Append a twin-rail heavy truck ladder chassis frame with axles and crossmembers.
fn add_truck_chassis(set: &mut VehicleMeshSet, spec: ChassisSpec) {
    let len_m = spec.z_front_m - spec.z_rear_m;
    let z_mid_m = 0.5 * (spec.z_rear_m + spec.z_front_m);
    for sx in [-spec.rail_half_x_m, spec.rail_half_x_m] {
        add_rounded_box(
            &mut set.matte,
            [sx, spec.y_rail_m, z_mid_m],
            [0.14, 0.20, len_m],
            0.025,
            1,
            [0.0; 3],
            COLOR_CHASSIS_DARK,
        );
    }
    // Crossmembers along frame length.
    for frac in [0.10_f32, 0.35, 0.62, 0.88] {
        let z = spec.z_rear_m + frac * len_m;
        add_box(
            &mut set.matte,
            [0.0, spec.y_rail_m, z],
            [spec.rail_half_x_m * 2.0, 0.14, 0.14],
            [0.0; 3],
            COLOR_CHASSIS_DARK,
        );
    }
    // Solid front & rear axle beams + rear differential pumpkin.
    for az in [spec.front_axle_z_m, spec.rear_axle_z_m] {
        add_cylinder(
            &mut set.matte,
            [0.0, spec.wheel_radius_m, az],
            0.075,
            0.075,
            spec.rail_half_x_m * 3.6,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_CHASSIS_DARK,
        );
    }
    add_sphere(
        &mut set.matte,
        [0.0, spec.wheel_radius_m, spec.rear_axle_z_m],
        [0.18, 0.17, 0.19],
        10,
        6,
        [0.0; 3],
        COLOR_DARK_METAL,
    );
}

/// Append a 3-dot row of warm amber cab roof clearance marker lights.
fn add_roof_clearance_dots(
    set: &mut VehicleMeshSet,
    y_base_m: f32,
    z_m: f32,
    spread_x_m: f32,
    radius_m: f32,
) {
    for sx in [-spread_x_m, 0.0, spread_x_m] {
        add_cylinder(
            &mut set.chrome,
            [sx, y_base_m + radius_m * 0.22, z_m],
            radius_m * 1.10,
            radius_m * 1.18,
            radius_m * 0.44,
            10,
            [0.0; 3],
            true,
            true,
            COLOR_CHROME,
        );
        add_hemisphere(
            &mut set.emissive,
            [sx, y_base_m + radius_m * 0.42, z_m],
            radius_m,
            radius_m * 0.82,
            10,
            3,
            [0.0; 3],
            false,
            COLOR_AMBER_LIGHT,
        );
    }
}

/// Append a dark rubber frame perimeter around a 4-corner window opening.
fn add_window_rubber_frame(buf: &mut MeshBuffer, corners: &[[f32; 3]; 4], tube_radius_m: f32) {
    add_tube_path(buf, corners, tube_radius_m, 6, true, false, COLOR_DARK_TRIM);
}

// ===========================================================================
// 1. GARBAGE TRUCK (target approx [W=2.35, H=2.85, L=5.55] m)
// ===========================================================================

const GARBAGE_WHEEL_RADIUS_M: f32 = 0.47;
const GARBAGE_FRONT_AXLE_Z_M: f32 = 1.72;
const GARBAGE_REAR_AXLE_Z_M: f32 = -1.16;

/// Build the stylized leaf-green & white municipal garbage truck (`[W≈2.35, H≈2.85, L≈5.55]` m).
///
/// Features a rounded COE cab with white side door panels, clear greenhouse with interior seats
/// and steering wheel, roof amber beacon & clearance dots, twin vertical chrome exhaust stacks
/// with perforated heat-shield sleeves, ribbed green compactor body, curved white rear hopper
/// tailgate with hydraulic lift rails, underside silver tank, and dual rear wheels.
pub fn build_garbage_truck() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    build_garbage_chassis_and_wheels(&mut set);
    build_garbage_cab(&mut set);
    build_garbage_exhaust_stacks(&mut set);
    build_garbage_compactor_body(&mut set);
    build_garbage_rear_hopper(&mut set);

    set.ground_to_zero();
    set
}

fn build_garbage_chassis_and_wheels(set: &mut VehicleMeshSet) {
    let front_spec = WheelSpec {
        radius_m: GARBAGE_WHEEL_RADIUS_M,
        width_m: 0.28,
        tread: TreadStyle::Ribbed,
        whitewall: false,
        rim_color: COLOR_ALUMINUM,
        rim_is_chrome: true,
        hubcap_color: COLOR_DARK_METAL,
        hubcap_is_chrome: false,
        lug_count: 6,
    };
    let rear_spec = WheelSpec {
        width_m: 0.24,
        ..front_spec
    };

    add_axle_wheels(set, 0.88, GARBAGE_FRONT_AXLE_Z_M, front_spec, false);
    add_axle_wheels(set, 0.94, GARBAGE_REAR_AXLE_Z_M, rear_spec, true);

    add_truck_chassis(
        set,
        ChassisSpec {
            z_rear_m: -2.20,
            z_front_m: 2.56,
            y_rail_m: 0.58,
            rail_half_x_m: 0.44,
            front_axle_z_m: GARBAGE_FRONT_AXLE_Z_M,
            rear_axle_z_m: GARBAGE_REAR_AXLE_Z_M,
            wheel_radius_m: GARBAGE_WHEEL_RADIUS_M,
        },
    );

    // Sculpted wheel arch wells framing front & rear axles.
    for side in [1.0_f32, -1.0_f32] {
        add_wheel_arch_well(
            set,
            [side * 0.88, GARBAGE_WHEEL_RADIUS_M, GARBAGE_FRONT_AXLE_Z_M],
            GARBAGE_WHEEL_RADIUS_M + 0.08,
            0.30,
            0.09,
            side,
            COLOR_GARBAGE_GREEN,
            false,
        );
        add_wheel_arch_well(
            set,
            [side * 0.94, GARBAGE_WHEEL_RADIUS_M, GARBAGE_REAR_AXLE_Z_M],
            GARBAGE_WHEEL_RADIUS_M + 0.09,
            0.48,
            0.075,
            side,
            COLOR_DARK_TRIM,
            true,
        );
        // Underside silver cylindrical air/fuel tank tucked between axles.
        add_side_fuel_tank(set, [side * 0.82, 0.62, 0.24], 0.19, 0.86);
        // Rear black mudflap behind dualie tires.
        add_box(
            &mut set.matte,
            [side * 0.82, 0.56, GARBAGE_REAR_AXLE_Z_M - 0.56],
            [0.52, 0.44, 0.04],
            [0.0; 3],
            COLOR_DARK_TRIM,
        );
    }
}

fn build_garbage_cab(set: &mut VehicleMeshSet) {
    // Lower cab apron cleanly ahead of front wheels (Z = 2.20..2.64 > wheel front 2.19).
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.00, 2.42],
        [1.96, 0.78, 0.44],
        0.12,
        2,
        [0.0; 3],
        COLOR_GARBAGE_GREEN,
    );
    // Main upper-belt cab cowling above front tires (clear of tire top at Y=0.94).
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.24, 1.85],
        [1.96, 0.52, 1.56],
        0.12,
        2,
        [0.0; 3],
        COLOR_GARBAGE_GREEN,
    );
    // Narrow engine tunnel & floorpan between front wheels.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.84, 1.62],
        [1.30, 0.36, 1.18],
        0.06,
        1,
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );
    // Cab rear bulkhead wall (green exterior shell + dark interior liner).
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.86, 1.12],
        [1.94, 1.14, 0.16],
        0.07,
        2,
        [0.0; 3],
        COLOR_GARBAGE_GREEN,
    );
    // Rounded green cab roof cap.
    add_rounded_box(
        &mut set.paint,
        [0.0, 2.34, 1.77],
        [1.90, 0.22, 1.44],
        0.10,
        2,
        [0.0; 3],
        COLOR_GARBAGE_GREEN,
    );

    // Crisp white side door shell wrapping continuously around the window surround & lower door.
    for side in [1.0_f32, -1.0_f32] {
        // Unified white door panel extending cleanly across the door width above the wheel arch.
        add_rounded_box(
            &mut set.paint,
            [side * 0.945, 1.28, 1.74],
            [0.10, 0.54, 1.22],
            0.036,
            2,
            [0.0; 3],
            COLOR_GARBAGE_CAB_WHITE,
        );
        // White lower door flank dropping smoothly behind the front wheel arch to the entry step.
        add_rounded_box(
            &mut set.paint,
            [side * 0.945, 0.96, 1.18],
            [0.10, 0.36, 0.28],
            0.035,
            2,
            [0.0; 3],
            COLOR_GARBAGE_CAB_WHITE,
        );
        // Chrome cab entry step tucked below the white door.
        add_rounded_box(
            &mut set.chrome,
            [side * 0.92, 0.64, 1.16],
            [0.18, 0.05, 0.28],
            0.015,
            1,
            [0.0; 3],
            COLOR_ALUMINUM,
        );
        // Thick white front A-pillar frame (gently raked back) wrapping up into the door header.
        add_cylinder_between(
            &mut set.paint,
            [side * 0.935, 1.44, 2.46],
            [side * 0.91, 2.28, 2.32],
            0.078,
            10,
            true,
            COLOR_GARBAGE_CAB_WHITE,
        );
        // Thick white rear B-pillar framing the back edge of the side window.
        add_rounded_box(
            &mut set.paint,
            [side * 0.945, 1.88, 1.20],
            [0.10, 0.88, 0.17],
            0.035,
            2,
            [0.0; 3],
            COLOR_GARBAGE_CAB_WHITE,
        );
        // Thick white upper door header framing the top of the side window.
        add_rounded_box(
            &mut set.paint,
            [side * 0.925, 2.26, 1.77],
            [0.10, 0.13, 1.24],
            0.038,
            2,
            [0.0; 3],
            COLOR_GARBAGE_CAB_WHITE,
        );
        // Crisp white lower window sill accent strip along bottom of side window.
        add_rounded_box(
            &mut set.paint,
            [side * 0.95, 1.52, 1.82],
            [0.09, 0.08, 1.18],
            0.025,
            1,
            [0.0; 3],
            COLOR_GARBAGE_CAB_WHITE,
        );
        // Side door glass pane + black rubber window gasket.
        let win = [
            [side * 0.96, 1.55, 2.34],
            [side * 0.935, 2.20, 2.22],
            [side * 0.935, 2.20, 1.31],
            [side * 0.96, 1.55, 1.31],
        ];
        add_window_pane(
            set,
            win[0],
            win[1],
            win[2],
            win[3],
            [side, 0.0, 0.0],
            COLOR_GLASS_TINT,
        );
        add_window_rubber_frame(&mut set.matte, &win, 0.024);

        add_door_handle(set, [side * 0.99, 1.28, 1.36], side, false);
        add_side_mirror(set, [side * 0.91, 1.88, 2.20], side, MirrorStyle::TruckTall);
    }

    // Front windshield glass + black rubber gasket + dual wipers.
    let ws = [
        [0.82, 1.50, 2.55],
        [0.78, 2.24, 2.41],
        [-0.78, 2.24, 2.41],
        [-0.82, 1.50, 2.55],
    ];
    add_window_pane(
        set,
        ws[0],
        ws[1],
        ws[2],
        ws[3],
        [0.0, 0.18, 1.0],
        COLOR_GLASS_TINT,
    );
    add_window_rubber_frame(&mut set.matte, &ws, 0.028);
    add_wiper(set, [0.42, 1.50, 2.57], 0.44, 0.18, 0.78);
    add_wiper(set, [-0.14, 1.50, 2.57], 0.44, 0.18, 0.78);

    // Cab interior (dashboard, steering wheel on +X LHD driver side, 2 charcoal seats).
    add_dashboard(
        set,
        [0.0, 1.38, 2.24],
        1.56,
        0.34,
        0.24,
        COLOR_INTERIOR_DARK,
    );
    add_steering_wheel(set, [0.44, 1.56, 1.98], 0.19, 0.56);
    add_seat(
        set,
        [0.44, 1.04, 1.54],
        0.48,
        0.0,
        COLOR_SEAT_CHARCOAL,
        true,
    );
    add_seat(
        set,
        [-0.44, 1.04, 1.54],
        0.48,
        0.0,
        COLOR_SEAT_CHARCOAL,
        true,
    );

    // Front fascia: slatted grille, rectangular headlights with amber corners, chunky grey bumper.
    add_slatted_grille(
        set,
        [0.0, 1.08, 2.63],
        0.86,
        0.46,
        0.10,
        4,
        false,
        true,
        1.0,
    );
    add_headlight_rect(set, [0.69, 0.93, 2.63], 0.34, 0.18, 0.08, 1.0, 1.0);
    add_headlight_rect(set, [-0.69, 0.93, 2.63], 0.34, 0.18, 0.08, 1.0, -1.0);
    add_bumper(
        set,
        [0.0, 0.57, 2.71],
        2.06,
        0.24,
        0.18,
        -0.28,
        false,
        false,
        COLOR_GARBAGE_BUMPER_GREY,
    );
    // Recessed dark center step/vent opening in front bumper.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.57, 2.785],
        [0.54, 0.11, 0.05],
        0.025,
        1,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );

    // Roof 3 amber clearance dots + chunky amber rotating beacon.
    add_roof_clearance_dots(set, 2.44, 2.28, 0.46, 0.042);
    add_beacon(set, [0.0, 2.44, 1.92], 0.105, 0.22, COLOR_AMBER_LIGHT);
}

fn build_garbage_exhaust_stacks(set: &mut VehicleMeshSet) {
    for side in [1.0_f32, -1.0_f32] {
        let x = side * 0.99;
        let z = 0.96;
        // Main chrome vertical stack curving outward/back at the tip.
        let path = [
            [x - side * 0.18, 0.88, z],
            [x, 0.98, z],
            [x, 2.54, z],
            [x + side * 0.04, 2.70, z - 0.04],
            [x + side * 0.10, 2.74, z - 0.11],
        ];
        add_tube_path(&mut set.chrome, &path, 0.052, 10, false, true, COLOR_CHROME);

        // Perforated heat-shield outer sleeve along mid-section.
        add_cylinder(
            &mut set.chrome,
            [x, 1.66, z],
            0.084,
            0.084,
            0.96,
            12,
            [0.0; 3],
            true,
            true,
            COLOR_ALUMINUM,
        );
        // Dark recessed perforation slots around the heat-shield sleeve.
        for row in 0..6 {
            let py = 1.28 + row as f32 * 0.15;
            for deg_idx in 0..4 {
                let ang = (deg_idx as f32 / 4.0) * PI * 2.0 + (row as f32 * 0.35);
                let (sa, ca) = ang.sin_cos();
                add_sphere(
                    &mut set.matte,
                    [x + ca * 0.080, py, z + sa * 0.080],
                    [0.017, 0.017, 0.017],
                    6,
                    4,
                    [0.0; 3],
                    COLOR_CHASSIS_DARK,
                );
            }
        }
        // Upper and lower chrome collar clamps.
        for cy in [1.19_f32, 2.13] {
            add_torus(
                &mut set.chrome,
                [x, cy, z],
                0.082,
                0.016,
                12,
                6,
                [0.0; 3],
                COLOR_CHROME,
            );
        }
    }
}

fn build_garbage_compactor_body(set: &mut VehicleMeshSet) {
    // Tapered-top sculpted compactor shell cross-section in (X, Y), extruded along Z.
    let body_xy: [[f32; 2]; 10] = [
        [-1.02, 1.00],
        [1.02, 1.00],
        [1.06, 1.18],
        [1.05, 2.16],
        [0.97, 2.52],
        [0.78, 2.74],
        [0.00, 2.78],
        [-0.78, 2.74],
        [-0.97, 2.52],
        [-1.05, 2.16],
    ];
    add_extruded_profile_z(
        &mut set.paint,
        &body_xy,
        -1.64,
        0.90,
        0.08,
        COLOR_GARBAGE_GREEN,
    );

    // Lower horizontal green body skirt rail along both sides.
    for side in [1.0_f32, -1.0_f32] {
        add_rounded_box(
            &mut set.paint,
            [side * 1.03, 1.03, -0.37],
            [0.10, 0.14, 2.50],
            0.035,
            1,
            [0.0; 3],
            COLOR_GARBAGE_GREEN_DARK,
        );
    }

    // 4 prominent vertical rounded structural ribs wrapping up both sides & across the roof shoulder.
    let rib_zs = [0.58_f32, -0.02, -0.62, -1.22];
    for &rz in &rib_zs {
        let rib_arch: [[f32; 3]; 10] = [
            [-1.06, 1.04, rz],
            [-1.08, 1.62, rz],
            [-1.06, 2.20, rz],
            [-0.96, 2.56, rz],
            [-0.76, 2.78, rz],
            [0.76, 2.78, rz],
            [0.96, 2.56, rz],
            [1.06, 2.20, rz],
            [1.08, 1.62, rz],
            [1.06, 1.04, rz],
        ];
        add_tube_path(
            &mut set.paint,
            &rib_arch,
            0.056,
            8,
            false,
            true,
            COLOR_GARBAGE_GREEN,
        );
    }

    // Top rear hinge knuckles where the white hopper pivots.
    for side in [1.0_f32, -1.0_f32] {
        add_rounded_box(
            &mut set.paint,
            [side * 0.72, 2.77, -1.56],
            [0.14, 0.15, 0.24],
            0.04,
            1,
            [0.0; 3],
            COLOR_GARBAGE_GREEN_DARK,
        );
    }
}

fn build_garbage_rear_hopper(set: &mut VehicleMeshSet) {
    // Sculpted curved white rear compactor hopper / tailgate in (Z, Y) extruded across X.
    let hopper_zy: [[f32; 2]; 10] = [
        [-1.60, 0.86],
        [-2.74, 0.80],
        [-2.74, 0.94],
        [-2.62, 1.12],
        [-2.58, 1.56],
        [-2.42, 2.02],
        [-2.14, 2.40],
        [-1.80, 2.66],
        [-1.56, 2.72],
        [-1.56, 1.00],
    ];
    add_extruded_profile_x(
        &mut set.paint,
        &hopper_zy,
        -0.98,
        0.98,
        0.08,
        COLOR_GARBAGE_HOPPER_WHITE,
    );

    // Curved rear structural ribs on the back face of the white hopper.
    let back_ribs: [(f32, f32); 3] = [(-2.55, 1.48), (-2.38, 1.96), (-2.08, 2.38)];
    for (rz, ry) in back_ribs {
        add_rounded_box(
            &mut set.paint,
            [0.0, ry, rz - 0.035],
            [1.82, 0.10, 0.09],
            0.035,
            2,
            [0.0; 3],
            COLOR_GARBAGE_BUMPER_GREY,
        );
    }

    // Darker heavy-duty rear loader bumper & step lip grounding the white rear tailgate.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.80, -2.66],
        [1.98, 0.13, 0.24],
        0.035,
        2,
        [0.0; 3],
        COLOR_DUMP_STEEL,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.89, -2.62],
        [1.92, 0.05, 0.20],
        0.015,
        1,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );

    // Chunky sculpted curved hydraulic side rails & ribs flanking the white hopper.
    let side_rib_zy: [[f32; 2]; 8] = [
        [-1.60, 2.68],
        [-1.82, 2.66],
        [-2.14, 2.40],
        [-2.42, 2.00],
        [-2.56, 1.48],
        [-2.58, 1.06],
        [-2.42, 1.08],
        [-1.60, 2.44],
    ];
    for side in [1.0_f32, -1.0_f32] {
        let (rx_lo, rx_hi) = if side > 0.0 {
            (0.95, 1.07)
        } else {
            (-1.07, -0.95)
        };
        add_extruded_profile_x(
            &mut set.paint,
            &side_rib_zy,
            rx_lo,
            rx_hi,
            0.035,
            COLOR_GARBAGE_BUMPER_GREY,
        );
        // Chunky curved hydraulic lift arm tube hugging the outer edge of the hopper.
        let arm_path = [
            [side * 1.01, 2.60, -1.68],
            [side * 1.05, 2.26, -1.96],
            [side * 1.05, 1.78, -2.26],
            [side * 1.04, 1.20, -2.44],
        ];
        add_tube_path(
            &mut set.paint,
            &arm_path,
            0.068,
            10,
            false,
            true,
            COLOR_GARBAGE_BUMPER_GREY,
        );
        // Dark pivot bosses at top & bottom of the hydraulic lift rail.
        for &(py, pz) in &[(2.56_f32, -1.70_f32), (1.20, -2.44)] {
            add_cylinder(
                &mut set.matte,
                [side * 1.05, py, pz],
                0.056,
                0.056,
                0.10,
                10,
                [0.0, 0.0, FRAC_PI_2],
                true,
                true,
                COLOR_DARK_METAL,
            );
        }
        // Beefy chrome hydraulic actuator rod parallel to lift rail.
        add_cylinder_between(
            &mut set.chrome,
            [side * 1.02, 2.38, -1.76],
            [side * 1.02, 1.56, -2.22],
            0.036,
            10,
            true,
            COLOR_CHROME,
        );
        // Rear chrome vertical grab handle for loader crew.
        add_tube_path(
            &mut set.chrome,
            &[
                [side * 0.94, 1.72, -2.44],
                [side * 1.04, 1.72, -2.52],
                [side * 1.04, 1.18, -2.58],
                [side * 0.94, 1.18, -2.52],
            ],
            0.022,
            6,
            false,
            true,
            COLOR_CHROME,
        );
        // Rear glowing red taillights + amber corner indicators.
        add_taillight(set, [side * 0.72, 1.04, -2.63], 0.22, 0.11, -1.0);
        add_turn_signal(set, [side * 0.88, 1.04, -2.63], 0.045, -1.0);
    }
}

// ===========================================================================
// 2. ICE CREAM TRUCK (target approx [W=2.10, H=3.45, L=4.65] m)
// ===========================================================================

const IC_WHEEL_RADIUS_M: f32 = 0.39;
const IC_FRONT_AXLE_Z_M: f32 = 1.24;
const IC_REAR_AXLE_Z_M: f32 = -1.26;
const IC_HALF_WIDTH_M: f32 = 0.91;

/// Build the charming retro two-tone strawberry-pink & vanilla-cream ice cream step-van
/// (`[W≈2.10, H≈3.45, L≈4.65]` m).
///
/// Features whitewall tires with pink rims & chrome hubcaps, sloped pink hood with cream slatted
/// grille & round headlights, split twin-pane front windshield with 3 amber roof dots, coral
/// cabin seats & steering wheel, open left-side (`+X`) serving window with striped pink-and-white
/// awning, serving counter, cash register monitor, colorful condiment bottles, and a giant tilted
/// pastel-rainbow soft-serve waffle cone mounted on the roof.
pub fn build_ice_cream_truck() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    build_ice_cream_chassis_and_wheels(&mut set);
    build_ice_cream_lower_body_and_nose(&mut set);
    build_ice_cream_upper_body_and_cab(&mut set);
    build_ice_cream_serving_bay_and_awning(&mut set);
    build_ice_cream_rooftop_cone(&mut set);

    set.ground_to_zero();
    set
}

fn build_ice_cream_chassis_and_wheels(set: &mut VehicleMeshSet) {
    let spec = WheelSpec::whitewall(IC_WHEEL_RADIUS_M, 0.25, COLOR_IC_PINK);
    add_axle_wheels(set, 0.79, IC_FRONT_AXLE_Z_M, spec, false);
    add_axle_wheels(set, 0.79, IC_REAR_AXLE_Z_M, spec, false);

    add_truck_chassis(
        set,
        ChassisSpec {
            z_rear_m: -2.05,
            z_front_m: 2.05,
            y_rail_m: 0.44,
            rail_half_x_m: 0.42,
            front_axle_z_m: IC_FRONT_AXLE_Z_M,
            rear_axle_z_m: IC_REAR_AXLE_Z_M,
            wheel_radius_m: IC_WHEEL_RADIUS_M,
        },
    );

    // Sculpted pink fender flares framing all 4 whitewall tires cleanly.
    for side in [1.0_f32, -1.0_f32] {
        for az in [IC_FRONT_AXLE_Z_M, IC_REAR_AXLE_Z_M] {
            add_wheel_arch_well(
                set,
                [side * 0.79, IC_WHEEL_RADIUS_M, az],
                IC_WHEEL_RADIUS_M + 0.06,
                0.24,
                0.08,
                side,
                COLOR_IC_PINK,
                false,
            );
        }
    }
}

fn build_ice_cream_lower_body_and_nose(set: &mut VehicleMeshSet) {
    let full_w = IC_HALF_WIDTH_M * 2.0;

    // Upper continuous pink lower-belt section cleanly above tires (Y = 0.82..1.30).
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.06, -0.34],
        [full_w, 0.48, 3.68],
        0.10,
        2,
        [0.0; 3],
        COLOR_IC_PINK,
    );
    // Mid-rocker pink skirt blending smoothly between front & rear wheel arches (Z = -0.86..+0.84).
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.68, -0.01],
        [full_w, 0.50, 1.66],
        0.07,
        2,
        [0.0; 3],
        COLOR_IC_PINK,
    );
    // Rear overhang lower pink skirt behind rear wheel well (Z = -2.18..-1.66).
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.68, -1.92],
        [full_w, 0.50, 0.52],
        0.07,
        2,
        [0.0; 3],
        COLOR_IC_PINK,
    );
    // Narrow floorpan between axles so zero body geometry clips the tires.
    add_box(
        &mut set.matte,
        [0.0, 0.62, -0.10],
        [1.16, 0.24, 3.80],
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );

    // Smoothly curved rounded pink front nose/hood blending softly into the beltline & cowl.
    let hood_zy: [[f32; 2]; 12] = [
        [1.66, 0.44],
        [2.14, 0.44],
        [2.24, 0.58],
        [2.24, 0.90],
        [2.16, 1.06],
        [1.98, 1.18],
        [1.72, 1.26],
        [1.42, 1.30],
        [1.22, 1.30],
        [1.22, 0.84],
        [1.64, 0.84],
        [1.66, 0.60],
    ];
    add_extruded_profile_x(
        &mut set.paint,
        &hood_zy,
        -IC_HALF_WIDTH_M,
        IC_HALF_WIDTH_M,
        0.15,
        COLOR_IC_PINK,
    );
    // Soft rounded hood-to-windshield cowl fillet smoothing the crease at the beltline.
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.27, 1.38],
        [full_w - 0.04, 0.14, 0.34],
        0.065,
        2,
        [0.0; 3],
        COLOR_IC_PINK,
    );

    // Crisp cream horizontal beltline trim strip wrapping sides & rear.
    for side in [1.0_f32, -1.0_f32] {
        add_rounded_box(
            &mut set.paint,
            [side * (IC_HALF_WIDTH_M + 0.015), 1.28, -0.44],
            [0.05, 0.075, 3.44],
            0.02,
            1,
            [0.0; 3],
            COLOR_IC_CREAM,
        );
        // Cute small amber fender side marker light on pink front nose flank.
        add_sphere(
            &mut set.emissive,
            [side * (IC_HALF_WIDTH_M + 0.01), 0.78, 1.84],
            [0.025, 0.042, 0.042],
            8,
            5,
            [0.0; 3],
            COLOR_AMBER_LIGHT,
        );
    }

    // Custom cream-framed horizontal slatted front grille matching the reference.
    add_cream_slatted_grille(set, [0.0, 0.84, 2.23], 0.78, 0.36, 0.075, 4);

    // Twin round warm headlights + lower amber turn signals + cream bumpers.
    for side in [1.0_f32, -1.0_f32] {
        add_headlight_round(set, [side * 0.66, 0.89, 2.20], 0.13, 1.0);
        add_turn_signal(set, [side * 0.66, 0.65, 2.21], 0.046, 1.0);
        add_taillight(set, [side * 0.72, 0.90, -2.19], 0.22, 0.12, -1.0);
        add_turn_signal(set, [side * 0.72, 0.72, -2.19], 0.042, -1.0);
    }
    add_bumper(
        set,
        [0.0, 0.44, 2.28],
        full_w + 0.06,
        0.19,
        0.16,
        -0.26,
        false,
        false,
        COLOR_IC_CREAM,
    );
    add_bumper(
        set,
        [0.0, 0.44, -2.23],
        full_w + 0.06,
        0.19,
        0.15,
        0.24,
        false,
        false,
        COLOR_IC_CREAM,
    );
}

fn add_cream_slatted_grille(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    width_m: f32,
    height_m: f32,
    depth_m: f32,
    slats: usize,
) {
    let border = 0.036_f32;
    let ring = rounded_rect_ring_xy(
        center[0],
        center[1],
        center[2] + depth_m * 0.25,
        width_m,
        height_m,
        0.09,
        3,
    );
    add_tube_path(
        &mut set.paint,
        &ring,
        border * 0.62,
        8,
        true,
        false,
        COLOR_IC_CREAM,
    );
    add_rounded_box(
        &mut set.matte,
        [center[0], center[1], center[2] - depth_m * 0.18],
        [width_m - border, height_m - border, depth_m * 0.65],
        0.06,
        2,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    for i in 0..slats {
        let t = (i as f32 + 1.0) / (slats as f32 + 1.0) - 0.5;
        let sy = center[1] + t * (height_m - border * 2.0);
        add_rounded_box(
            &mut set.paint,
            [center[0], sy, center[2] + depth_m * 0.20],
            [width_m - border * 1.4, 0.026, depth_m * 0.55],
            0.010,
            1,
            [0.0; 3],
            COLOR_IC_CREAM,
        );
    }
}

fn build_ice_cream_upper_body_and_cab(set: &mut VehicleMeshSet) {
    let full_w = IC_HALF_WIDTH_M * 2.0;

    // Rounded cream roof shell.
    add_rounded_box(
        &mut set.paint,
        [0.0, 2.26, -0.44],
        [full_w - 0.04, 0.24, 3.52],
        0.11,
        2,
        [0.0; 3],
        COLOR_IC_CREAM,
    );
    // Rear cream wall (Z = -2.18..-2.04) + rear decorative window frame.
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.72, -2.10],
        [full_w - 0.02, 1.02, 0.16],
        0.08,
        2,
        [0.0; 3],
        COLOR_IC_CREAM,
    );
    // Rear window glass + dark gasket.
    let rear_win = [
        [-0.56, 1.46, -2.19],
        [-0.56, 2.04, -2.19],
        [0.56, 2.04, -2.19],
        [0.56, 1.46, -2.19],
    ];
    add_window_pane(
        set,
        rear_win[0],
        rear_win[1],
        rear_win[2],
        rear_win[3],
        [0.0, 0.0, -1.0],
        COLOR_GLASS_TINT,
    );
    add_window_rubber_frame(&mut set.matte, &rear_win, 0.022);

    // Right (-X) rear wall: solid cream panel with decorative menu plaque (360-deg finish).
    add_rounded_box(
        &mut set.paint,
        [-(IC_HALF_WIDTH_M - 0.06), 1.74, -0.94],
        [0.14, 0.96, 2.38],
        0.05,
        2,
        [0.0; 3],
        COLOR_IC_CREAM,
    );
    add_rounded_box(
        &mut set.paint,
        [-IC_HALF_WIDTH_M - 0.01, 1.74, -0.92],
        [0.03, 0.58, 1.38],
        0.015,
        1,
        [0.0; 3],
        COLOR_IC_STRIPE_PINK,
    );
    add_rounded_box(
        &mut set.paint,
        [-IC_HALF_WIDTH_M - 0.022, 1.74, -0.92],
        [0.02, 0.48, 1.26],
        0.012,
        1,
        [0.0; 3],
        COLOR_IC_CREAM,
    );

    // Front cab A-pillars, B-pillars, center windshield divider pillar, and cab side windows.
    // Center split-windshield pillar (signature retro step-van detail!).
    add_cylinder_between(
        &mut set.paint,
        [0.0, 1.28, 1.40],
        [0.0, 2.22, 1.24],
        0.042,
        8,
        true,
        COLOR_IC_CREAM,
    );

    for side in [1.0_f32, -1.0_f32] {
        // Outer A-pillar (cream, gently raked back).
        add_cylinder_between(
            &mut set.paint,
            [side * 0.86, 1.28, 1.38],
            [side * 0.84, 2.22, 1.22],
            0.062,
            8,
            true,
            COLOR_IC_CREAM,
        );
        // B-pillar separating cab door window from rear body / serving window.
        add_rounded_box(
            &mut set.paint,
            [side * 0.85, 1.74, 0.24],
            [0.12, 0.96, 0.16],
            0.04,
            1,
            [0.0; 3],
            COLOR_IC_CREAM,
        );
        // Thin vertical cab-window mullion splitting cab door glass into 2 tall panes like reference.
        add_cylinder_between(
            &mut set.paint,
            [side * 0.88, 1.34, 0.80],
            [side * 0.86, 2.14, 0.80],
            0.025,
            6,
            true,
            COLOR_IC_CREAM,
        );
        // Cab side window glass + dark gasket.
        let cab_win = [
            [side * 0.89, 1.36, 1.26],
            [side * 0.87, 2.13, 1.14],
            [side * 0.87, 2.13, 0.34],
            [side * 0.89, 1.36, 0.34],
        ];
        add_window_pane(
            set,
            cab_win[0],
            cab_win[1],
            cab_win[2],
            cab_win[3],
            [side, 0.0, 0.0],
            COLOR_GLASS_TINT,
        );
        add_window_rubber_frame(&mut set.matte, &cab_win, 0.022);

        // Twin split front windshield panes (left & right of center pillar).
        let x_out = side * 0.79;
        let x_in = side * 0.045;
        let pane = [
            [x_out, 1.34, 1.40],
            [x_out * 0.97, 2.14, 1.26],
            [x_in, 2.14, 1.26],
            [x_in, 1.34, 1.40],
        ];
        add_window_pane(
            set,
            pane[0],
            pane[1],
            pane[2],
            pane[3],
            [0.0, 0.16, 1.0],
            COLOR_GLASS_TINT,
        );
        add_window_rubber_frame(&mut set.matte, &pane, 0.022);

        add_door_handle(set, [side * 0.92, 1.18, 0.42], side, true);
        // Taller retro bus-style side mirrors on curved chrome stalks outside the A-pillar.
        add_ice_cream_bus_mirror(set, [side * 0.90, 1.58, 1.18], side);
    }

    // Twin windshield wipers + 3 warm amber roof marker lights above windshield.
    add_wiper(set, [0.44, 1.33, 1.42], 0.35, 0.17, 0.72);
    add_wiper(set, [-0.16, 1.33, 1.42], 0.35, 0.17, 0.72);
    add_roof_clearance_dots(set, 2.34, 1.20, 0.34, 0.048);

    // Cab interior: cream floor, dashboard, steering wheel (+X), and coral/pink bucket seats!
    add_box(
        &mut set.matte,
        [0.0, 0.74, 0.68],
        [1.62, 0.08, 1.26],
        [0.0; 3],
        COLOR_IC_CREAM_SHADE,
    );
    add_dashboard(
        set,
        [0.0, 1.24, 1.16],
        1.54,
        0.30,
        0.22,
        COLOR_IC_CREAM_SHADE,
    );
    add_steering_wheel(set, [0.42, 1.44, 0.94], 0.18, 0.56);
    add_seat(
        set,
        [0.42, 0.80, 0.56],
        0.44,
        0.0,
        COLOR_IC_SEAT_CORAL,
        false,
    );
    add_seat(
        set,
        [-0.42, 0.80, 0.56],
        0.44,
        0.0,
        COLOR_IC_SEAT_CORAL,
        false,
    );
}

/// Append a tall retro rounded vertical bus-style side mirror on curved chrome brackets.
fn add_ice_cream_bus_mirror(set: &mut VehicleMeshSet, mount_pos: [f32; 3], side_sign_x: f32) {
    let s = if side_sign_x >= 0.0 {
        1.0_f32
    } else {
        -1.0_f32
    };
    let out_x = mount_pos[0] + s * 0.13;
    add_tube_path(
        &mut set.chrome,
        &[
            [mount_pos[0], mount_pos[1] - 0.10, mount_pos[2]],
            [out_x, mount_pos[1] - 0.08, mount_pos[2] + 0.03],
            [out_x, mount_pos[1] + 0.12, mount_pos[2] + 0.03],
            [mount_pos[0], mount_pos[1] + 0.14, mount_pos[2]],
        ],
        0.014,
        6,
        false,
        true,
        COLOR_CHROME,
    );
    add_rounded_box(
        &mut set.paint,
        [out_x + s * 0.018, mount_pos[1] + 0.04, mount_pos[2] + 0.03],
        [0.065, 0.25, 0.11],
        0.028,
        2,
        [0.0; 3],
        COLOR_GARBAGE_BUMPER_GREY,
    );
    // Crisp dark glass mirror face looking rearward (-Z).
    add_box(
        &mut set.matte,
        [out_x + s * 0.018, mount_pos[1] + 0.04, mount_pos[2] - 0.022],
        [0.045, 0.20, 0.012],
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
}

fn build_ice_cream_serving_bay_and_awning(set: &mut VehicleMeshSet) {
    // Left (+X) side structural pillars framing the wide open serving window (Z = -1.78..+0.06).
    add_rounded_box(
        &mut set.paint,
        [IC_HALF_WIDTH_M - 0.06, 1.74, -1.96],
        [0.14, 0.96, 0.36],
        0.05,
        2,
        [0.0; 3],
        COLOR_IC_CREAM,
    );
    add_rounded_box(
        &mut set.paint,
        [IC_HALF_WIDTH_M - 0.06, 2.13, -0.86],
        [0.14, 0.14, 1.96],
        0.04,
        1,
        [0.0; 3],
        COLOR_IC_CREAM,
    );

    // Recessed warm interior serving bay walls & counter deck so depth reads clearly.
    add_box(
        &mut set.paint,
        [-0.70, 1.74, -0.88],
        [0.08, 0.92, 1.96],
        [0.0; 3],
        COLOR_IC_CREAM_SHADE,
    );
    add_box(
        &mut set.paint,
        [0.06, 1.74, 0.16],
        [1.54, 0.92, 0.08],
        [0.0; 3],
        COLOR_IC_CREAM_SHADE,
    );
    add_box(
        &mut set.paint,
        [0.06, 1.74, -1.82],
        [1.54, 0.92, 0.08],
        [0.0; 3],
        COLOR_IC_CREAM_SHADE,
    );

    // Inner counter table + protruding exterior serving ledge on +X.
    add_rounded_box(
        &mut set.paint,
        [0.40, 1.32, -0.86],
        [0.94, 0.10, 1.92],
        0.03,
        1,
        [0.0; 3],
        COLOR_IC_CREAM,
    );
    add_rounded_box(
        &mut set.paint,
        [IC_HALF_WIDTH_M + 0.05, 1.32, -0.86],
        [0.22, 0.08, 1.88],
        0.025,
        1,
        [0.0; 3],
        COLOR_IC_CREAM,
    );

    // Interior counter props: small grey POS / cash register monitor (front of serving window).
    add_rounded_box(
        &mut set.matte,
        [0.60, 1.40, -0.18],
        [0.20, 0.06, 0.24],
        0.015,
        1,
        [0.0; 3],
        COLOR_DUMP_STEEL,
    );
    add_rounded_box(
        &mut set.matte,
        [0.58, 1.52, -0.18],
        [0.07, 0.20, 0.26],
        0.018,
        1,
        [0.0, 0.0, 0.24],
        COLOR_DARK_METAL,
    );
    // Subtle glowing screen bezel on the POS monitor.
    add_box(
        &mut set.glass,
        [0.615, 1.52, -0.18],
        [0.01, 0.14, 0.20],
        [0.0, 0.0, 0.24],
        COLOR_GLASS_TINT,
    );

    // 3 colorful syrup / condiment squeeze bottles toward rear of serving counter.
    let bottles: [(f32, f32, [f32; 4]); 3] = [
        (0.62, -1.16, COLOR_CONDIMENT_RED),
        (0.62, -1.32, COLOR_CONDIMENT_YELLOW),
        (0.56, -1.46, COLOR_CONDIMENT_BERRY),
    ];
    for (bx, bz, col) in bottles {
        add_cylinder(
            &mut set.paint,
            [bx, 1.46, bz],
            0.042,
            0.044,
            0.18,
            10,
            [0.0; 3],
            true,
            true,
            col,
        );
        // Pointed squeeze nozzle cap.
        add_cylinder(
            &mut set.paint,
            [bx, 1.58, bz],
            0.008,
            0.036,
            0.07,
            8,
            [0.0; 3],
            true,
            false,
            COLOR_IC_CREAM,
        );
    }

    // Pink-and-white striped awning over the serving window (+X side) with cute scalloped fringe.
    let stripe_count = 9usize;
    let awning_z_start = -1.78_f32;
    let awning_z_end = 0.08_f32;
    let stripe_w = (awning_z_end - awning_z_start) / stripe_count as f32;
    for i in 0..stripe_count {
        let zc = awning_z_start + (i as f32 + 0.5) * stripe_w;
        let col = if i % 2 == 0 {
            COLOR_IC_STRIPE_PINK
        } else {
            COLOR_IC_CREAM
        };
        // Sloped canopy panel projecting cleanly to X ≈ +1.10 (total van width ~2.16 m).
        add_rounded_box(
            &mut set.paint,
            [IC_HALF_WIDTH_M + 0.06, 2.02, zc],
            [0.30, 0.055, stripe_w * 0.99],
            0.016,
            1,
            [0.0, 0.0, -0.56],
            col,
        );
        // Cute scalloped hanging front valance (upper strip + rounded semicircular scallop lobe!).
        let val_x = IC_HALF_WIDTH_M + 0.165;
        add_rounded_box(
            &mut set.paint,
            [val_x, 1.94, zc],
            [0.044, 0.075, stripe_w * 0.96],
            0.015,
            1,
            [0.0; 3],
            col,
        );
        add_cylinder(
            &mut set.paint,
            [val_x, 1.895, zc],
            stripe_w * 0.48,
            stripe_w * 0.48,
            0.044,
            12,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            col,
        );
    }
    // Slender metallic diagonal awning support struts at front & rear corners.
    for az in [awning_z_start + 0.05, awning_z_end - 0.05] {
        add_cylinder_between(
            &mut set.chrome,
            [IC_HALF_WIDTH_M - 0.02, 1.82, az],
            [IC_HALF_WIDTH_M + 0.15, 1.94, az],
            0.014,
            6,
            true,
            COLOR_ALUMINUM,
        );
    }
}

fn build_ice_cream_rooftop_cone(set: &mut VehicleMeshSet) {
    // Slim hidden mounting collar tucked cleanly underneath the reclining cone belly (no boxy slab).
    add_cylinder(
        &mut set.paint,
        [0.0, 2.40, -0.42],
        0.24,
        0.28,
        0.08,
        14,
        [0.0; 3],
        true,
        true,
        COLOR_IC_CREAM,
    );

    // Hero giant diagonally-reclining golden waffle cone + plump pastel rainbow soft-serve swirl!
    // Golden waffle cone extends prominently back-right (-Z); huge plump pastel swirl rises forward-left (+Z).
    let swirl_palette: [[f32; 4]; 4] = [
        COLOR_IC_SWIRL_PINK,
        COLOR_IC_SWIRL_YELLOW,
        COLOR_IC_SWIRL_MINT,
        COLOR_IC_SWIRL_CREAM,
    ];
    add_swirl_cone(
        &mut set.paint,
        [-0.10, 2.41, -1.22],
        [1.20, 0.14, -0.05],
        0.48,
        1.16,
        0.96,
        &swirl_palette,
    );
}

// ===========================================================================
// 3. DUMP TRUCK (target approx [W=2.35, H=2.75, L=5.20] m)
// ===========================================================================

const DUMP_WHEEL_RADIUS_M: f32 = 0.56;
const DUMP_FRONT_AXLE_Z_M: f32 = 1.48;
const DUMP_REAR_AXLE_Z_M: f32 = -1.24;

/// Build the stylized construction-orange heavy dump truck (`[W≈2.35, H≈2.75, L≈5.20]` m).
///
/// Features oversized knobby off-road tires with orange painted rims (single front, dual rear),
/// rugged conventional cab with tall vertical-slat chrome grille, flared orange front fenders with
/// round headlights, hood louvers, side silver fuel tank, clear cab interior, and a sculpted
/// open-top trapezoidal orange dump bed with forward cab-guard canopy lip, prominent external
/// vertical strengthening ribs, hinged rear tailgate, and hydraulic lift cylinders.
pub fn build_dump_truck() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    build_dump_chassis_and_wheels(&mut set);
    build_dump_cab_and_hood(&mut set);
    build_dump_bed(&mut set);

    set.ground_to_zero();
    set
}

fn build_dump_chassis_and_wheels(set: &mut VehicleMeshSet) {
    let front_spec = WheelSpec::knobby(DUMP_WHEEL_RADIUS_M, 0.38, COLOR_DUMP_ORANGE, false);
    let rear_spec = WheelSpec::knobby(DUMP_WHEEL_RADIUS_M, 0.30, COLOR_DUMP_ORANGE, false);

    add_axle_wheels(set, 0.94, DUMP_FRONT_AXLE_Z_M, front_spec, false);
    add_axle_wheels(set, 0.98, DUMP_REAR_AXLE_Z_M, rear_spec, true);

    add_truck_chassis(
        set,
        ChassisSpec {
            z_rear_m: -2.06,
            z_front_m: 2.44,
            y_rail_m: 0.68,
            rail_half_x_m: 0.42,
            front_axle_z_m: DUMP_FRONT_AXLE_Z_M,
            rear_axle_z_m: DUMP_REAR_AXLE_Z_M,
            wheel_radius_m: DUMP_WHEEL_RADIUS_M,
        },
    );

    // Twin silver cylindrical fuel tanks mounted under the cab doors on both sides + step bars.
    for side in [1.0_f32, -1.0_f32] {
        add_side_fuel_tank(set, [side * 0.84, 0.72, 0.22], 0.20, 0.82);
        // Dark steel side step bar tucked just below the fuel tank.
        add_rounded_box(
            &mut set.matte,
            [side * 0.94, 0.48, 0.22],
            [0.16, 0.06, 0.68],
            0.02,
            1,
            [0.0; 3],
            COLOR_DUMP_STEEL,
        );
        // Rear chassis light pod & taillights beneath dump bed overhang.
        add_taillight(set, [side * 0.66, 1.06, -2.14], 0.22, 0.11, -1.0);
        add_turn_signal(set, [side * 0.84, 1.06, -2.14], 0.045, -1.0);
    }

    // Rear heavy steel underride bar.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.82, -2.10],
        [1.76, 0.16, 0.14],
        0.03,
        1,
        [0.0; 3],
        COLOR_DUMP_STEEL,
    );
}

fn build_dump_cab_and_hood(set: &mut VehicleMeshSet) {
    // Lofted rounded-square long engine hood blending seamlessly from cab cowl forward to grille.
    let hood_back = rounded_rect_ring_xy(0.0, 1.28, 0.94, 1.26, 0.68, 0.17, 3);
    let hood_mid = rounded_rect_ring_xy(0.0, 1.27, 1.68, 1.20, 0.66, 0.17, 3);
    let hood_front = rounded_rect_ring_xy(0.0, 1.23, 2.38, 1.08, 0.64, 0.16, 3);
    add_lofted_sections(
        &mut set.paint,
        &[&hood_back, &hood_mid, &hood_front],
        true,
        COLOR_DUMP_ORANGE,
    );

    // Iconic tall vertical-slat metallic radiator grille on the front nose.
    add_slatted_grille(set, [0.0, 1.23, 2.39], 0.84, 0.66, 0.12, 6, true, true, 1.0);

    // Smoothly rounded sculpted orange front fenders arching cleanly over the massive knobby tires.
    let fender_zy: [[f32; 2]; 18] = [
        [0.74, 0.98],
        [0.80, 1.18],
        [0.92, 1.35],
        [1.08, 1.46],
        [1.28, 1.52],
        [1.50, 1.53],
        [1.72, 1.49],
        [1.94, 1.41],
        [2.14, 1.32],
        [2.28, 1.24],
        [2.34, 1.12],
        [2.34, 0.96],
        [2.10, 0.95],
        [1.94, 1.16],
        [1.72, 1.24],
        [1.48, 1.26],
        [1.16, 1.22],
        [0.90, 1.04],
    ];
    for side in [1.0_f32, -1.0_f32] {
        let (x_lo, x_hi) = if side > 0.0 {
            (0.52, 1.11)
        } else {
            (-1.11, -0.52)
        };
        add_extruded_profile_x(
            &mut set.paint,
            &fender_zy,
            x_lo,
            x_hi,
            0.12,
            COLOR_DUMP_ORANGE,
        );
        // Sculpted wheel arch lip lining inside the rounded orange fender.
        add_wheel_arch_well(
            set,
            [side * 0.94, DUMP_WHEEL_RADIUS_M, DUMP_FRONT_AXLE_Z_M],
            DUMP_WHEEL_RADIUS_M + 0.09,
            0.34,
            0.075,
            side,
            COLOR_DUMP_ORANGE,
            false,
        );
        // Round warm headlight molded neatly into the rounded front face of each orange fender.
        add_headlight_round(set, [side * 0.85, 1.11, 2.31], 0.14, 1.0);
        // 4 crisp vertical recessed hood side vent louvers on the orange engine hood flanks.
        for k in 0..4 {
            let lz = 1.10 + k as f32 * 0.10;
            add_rounded_box(
                &mut set.matte,
                [side * 0.615, 1.42, lz],
                [0.032, 0.17, 0.030],
                0.008,
                1,
                [0.0; 3],
                COLOR_DARK_TRIM,
            );
        }
    }

    // Chunky dark-grey heavy steel front bumper + bolt bosses.
    add_bumper(
        set,
        [0.0, 0.80, 2.52],
        2.16,
        0.28,
        0.22,
        -0.22,
        false,
        false,
        COLOR_DUMP_STEEL,
    );
    for sx in [-0.52_f32, 0.52] {
        add_rounded_box(
            &mut set.matte,
            [sx, 0.80, 2.63],
            [0.14, 0.12, 0.04],
            0.02,
            1,
            [0.0; 3],
            COLOR_DARK_TRIM,
        );
    }

    // Rugged orange conventional cab body behind hood (Z = -0.04..+1.04).
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.28, 0.50],
        [1.82, 0.72, 1.08],
        0.11,
        2,
        [0.0; 3],
        COLOR_DUMP_ORANGE,
    );
    // Cab rear wall (Z = -0.02) + rounded orange cab roof cap.
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.94, 0.04],
        [1.80, 0.72, 0.16],
        0.06,
        2,
        [0.0; 3],
        COLOR_DUMP_ORANGE,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, 2.32, 0.44],
        [1.76, 0.18, 1.00],
        0.08,
        2,
        [0.0; 3],
        COLOR_DUMP_ORANGE,
    );

    // Cab pillars, side windows, door handles, and tall commercial truck side mirrors.
    for side in [1.0_f32, -1.0_f32] {
        add_cylinder_between(
            &mut set.paint,
            [side * 0.85, 1.58, 1.00],
            [side * 0.82, 2.28, 0.86],
            0.058,
            8,
            true,
            COLOR_DUMP_ORANGE,
        );
        add_rounded_box(
            &mut set.paint,
            [side * 0.85, 1.94, 0.08],
            [0.10, 0.70, 0.14],
            0.03,
            1,
            [0.0; 3],
            COLOR_DUMP_ORANGE,
        );
        let side_win = [
            [side * 0.88, 1.64, 0.90],
            [side * 0.85, 2.22, 0.78],
            [side * 0.85, 2.22, 0.18],
            [side * 0.88, 1.64, 0.18],
        ];
        add_window_pane(
            set,
            side_win[0],
            side_win[1],
            side_win[2],
            side_win[3],
            [side, 0.0, 0.0],
            COLOR_GLASS_TINT,
        );
        add_window_rubber_frame(&mut set.matte, &side_win, 0.022);

        add_door_handle(set, [side * 0.91, 1.44, 0.24], side, true);
        add_side_mirror(set, [side * 0.89, 1.96, 0.78], side, MirrorStyle::TruckTall);
    }

    // Front windshield + wipers + 3 roof clearance dots.
    let ws = [
        [0.74, 1.64, 0.99],
        [0.72, 2.22, 0.87],
        [-0.72, 2.22, 0.87],
        [-0.74, 1.64, 0.99],
    ];
    add_window_pane(
        set,
        ws[0],
        ws[1],
        ws[2],
        ws[3],
        [0.0, 0.20, 1.0],
        COLOR_GLASS_TINT,
    );
    add_window_rubber_frame(&mut set.matte, &ws, 0.024);
    add_wiper(set, [0.36, 1.63, 1.01], 0.34, 0.19, 0.74);
    add_wiper(set, [-0.14, 1.63, 1.01], 0.34, 0.19, 0.74);
    add_roof_clearance_dots(set, 2.40, 0.84, 0.36, 0.036);

    // Cab interior: dashboard, steering wheel (+X), and 2 charcoal seats.
    add_dashboard(
        set,
        [0.0, 1.54, 0.82],
        1.46,
        0.28,
        0.22,
        COLOR_INTERIOR_DARK,
    );
    add_steering_wheel(set, [0.40, 1.68, 0.62], 0.17, 0.56);
    add_seat(
        set,
        [0.40, 1.18, 0.32],
        0.44,
        0.0,
        COLOR_SEAT_CHARCOAL,
        true,
    );
    add_seat(
        set,
        [-0.40, 1.18, 0.32],
        0.44,
        0.0,
        COLOR_SEAT_CHARCOAL,
        true,
    );
}

fn build_dump_bed(set: &mut VehicleMeshSet) {
    // 1) Recessed underside steel subframe & twin chrome telescoping hydraulic lift cylinders.
    for sx in [-0.42_f32, 0.42] {
        add_box(
            &mut set.matte,
            [sx, 1.10, -1.10],
            [0.14, 0.16, 1.92],
            [0.0; 3],
            COLOR_CHASSIS_DARK,
        );
        // Hydraulic lift barrel (dark steel lower) + gleaming chrome piston rod.
        add_cylinder_between(
            &mut set.matte,
            [sx * 0.75, 0.76, -0.78],
            [sx * 0.75, 1.00, -0.46],
            0.058,
            8,
            true,
            COLOR_DARK_METAL,
        );
        add_cylinder_between(
            &mut set.chrome,
            [sx * 0.75, 0.98, -0.48],
            [sx * 0.75, 1.24, -0.22],
            0.038,
            8,
            true,
            COLOR_CHROME,
        );
    }

    // 2) Hollow open-top sculpted trapezoidal dump bed floor (angled upward at rear tail!).
    let floor_zy: [[f32; 2]; 6] = [
        [-0.12, 1.20],
        [-1.66, 1.20],
        [-2.38, 1.52],
        [-2.38, 1.68],
        [-1.66, 1.38],
        [-0.12, 1.38],
    ];
    add_extruded_profile_x(
        &mut set.paint,
        &floor_zy,
        -1.04,
        1.04,
        0.04,
        COLOR_DUMP_ORANGE_DARK,
    );

    // 3) Sculpted left & right trapezoidal dump box walls + thick boxy top rail.
    let wall_zy: [[f32; 2]; 5] = [
        [-0.10, 1.22],
        [-1.66, 1.22],
        [-2.38, 1.54],
        [-2.54, 2.34],
        [-0.10, 2.34],
    ];
    for side in [1.0_f32, -1.0_f32] {
        let (x_lo, x_hi) = if side > 0.0 {
            (0.94, 1.10)
        } else {
            (-1.10, -0.94)
        };
        add_extruded_profile_x(
            &mut set.paint,
            &wall_zy,
            x_lo,
            x_hi,
            0.03,
            COLOR_DUMP_ORANGE,
        );

        // Thick overhanging top steel channel rail along side wall.
        add_rounded_box(
            &mut set.paint,
            [side * 1.08, 2.34, -1.32],
            [0.16, 0.14, 2.48],
            0.035,
            2,
            [0.0; 3],
            COLOR_DUMP_ORANGE,
        );

        // 5 prominent external vertical steel strengthening ribs along outer wall!
        let rib_specs: [(f32, f32, f32); 5] = [
            (-0.34, 1.26, 2.32),
            (-0.80, 1.26, 2.32),
            (-1.26, 1.26, 2.32),
            (-1.72, 1.30, 2.32),
            (-2.18, 1.48, 2.32),
        ];
        for (rz, y_bot, y_top) in rib_specs {
            let h = y_top - y_bot;
            add_rounded_box(
                &mut set.paint,
                [side * 1.11, y_bot + h * 0.5, rz],
                [0.11, h, 0.13],
                0.025,
                1,
                [0.0; 3],
                COLOR_DUMP_ORANGE,
            );
        }
    }

    // 4) Front headboard + sleek tapered cab-guard canopy visor projecting over the cab roof.
    let headboard_and_canopy_zy: [[f32; 2]; 9] = [
        [-0.22, 1.24],
        [-0.08, 1.24],
        [-0.08, 2.48],
        [0.24, 2.55],
        [0.84, 2.58],
        [0.86, 2.66],
        [0.68, 2.71],
        [-0.22, 2.69],
        [-0.22, 2.32],
    ];
    add_extruded_profile_x(
        &mut set.paint,
        &headboard_and_canopy_zy,
        -1.06,
        1.06,
        0.04,
        COLOR_DUMP_ORANGE,
    );
    // Sleek tapered side gusset flanges along the cab-guard canopy edges.
    let canopy_gusset_zy: [[f32; 2]; 5] = [
        [-0.20, 2.38],
        [0.12, 2.50],
        [0.82, 2.58],
        [0.72, 2.70],
        [-0.20, 2.68],
    ];
    for side in [1.0_f32, -1.0_f32] {
        let (gx_lo, gx_hi) = if side > 0.0 {
            (1.01, 1.09)
        } else {
            (-1.09, -1.01)
        };
        add_extruded_profile_x(
            &mut set.paint,
            &canopy_gusset_zy,
            gx_lo,
            gx_hi,
            0.025,
            COLOR_DUMP_ORANGE,
        );
    }

    // 5) Rear hinged tailgate angled cleanly with the dump bed rear profile + hinge pins.
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.94, -2.42],
        [2.08, 0.84, 0.12],
        0.035,
        2,
        [-0.18, 0.0, 0.0],
        COLOR_DUMP_ORANGE,
    );
    for sx in [-0.54_f32, 0.54] {
        add_rounded_box(
            &mut set.paint,
            [sx, 1.94, -2.48],
            [0.12, 0.76, 0.08],
            0.025,
            1,
            [-0.18, 0.0, 0.0],
            COLOR_DUMP_ORANGE_DARK,
        );
    }
    // Upper tailgate pivot hinge pins.
    for side in [1.0_f32, -1.0_f32] {
        add_cylinder(
            &mut set.chrome,
            [side * 1.12, 2.32, -2.48],
            0.048,
            0.048,
            0.14,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_DARK_METAL,
        );
    }
}

// ===========================================================================
// Pure-Rust unit tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_mesh_buffer(buf: &MeshBuffer, label: &str) {
        assert!(!buf.is_empty(), "{label}: buffer is empty");
        assert_eq!(
            buf.indices.len() % 3,
            0,
            "{label}: index count not a multiple of 3"
        );
        assert_eq!(
            buf.positions.len(),
            buf.normals.len(),
            "{label}: normals len"
        );
        assert_eq!(buf.positions.len(), buf.uvs.len(), "{label}: uvs len");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{label}: colors len");

        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite pos at {i}: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            assert!(
                n[0].is_finite() && n[1].is_finite() && n[2].is_finite(),
                "{label}: non-finite normal at {i}: {n:?}"
            );
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!(
                (len - 1.0).abs() < 1e-3,
                "{label}: non-unit normal at {i}: len={len}"
            );
        }
        for tri in buf.indices.chunks_exact(3) {
            let i0 = tri[0] as usize;
            let i1 = tri[1] as usize;
            let i2 = tri[2] as usize;
            assert!(
                i0 < buf.positions.len() && i1 < buf.positions.len() && i2 < buf.positions.len(),
                "{label}: out-of-bounds tri {tri:?}"
            );
            let p0 = buf.positions[i0];
            let p1 = buf.positions[i1];
            let p2 = buf.positions[i2];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let face = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let n0 = buf.normals[i0];
            let n1 = buf.normals[i1];
            let n2 = buf.normals[i2];
            let an = [
                n0[0] + n1[0] + n2[0],
                n0[1] + n1[1] + n2[1],
                n0[2] + n1[2] + n2[2],
            ];
            let dot = face[0] * an[0] + face[1] * an[1] + face[2] * an[2];
            assert!(
                dot < -1e-7,
                "{label}: triangle {tri:?} is not Godot CW front-facing (dot={dot})"
            );
        }
    }

    fn verify_vehicle(set: &VehicleMeshSet, label: &str, target_whl_m: [f32; 3]) {
        let channels = ["paint", "chrome", "matte", "glass", "emissive"];
        for (buf, ch) in set.buffers().iter().zip(channels) {
            assert_valid_mesh_buffer(buf, &format!("{label}.{ch}"));
        }

        let Some((min, max)) = set.aabb() else {
            panic!("{label}: empty AABB");
        };
        assert!(
            min[1].abs() < 1e-4,
            "{label}: expected grounded min_y ≈ 0.0, got {}",
            min[1]
        );

        let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        let tol = 0.25_f32;
        for (axis, name) in [(0, "width"), (1, "height"), (2, "length")] {
            let err = (size[axis] - target_whl_m[axis]).abs();
            assert!(
                err <= tol,
                "{label}: {name} {:.3}m deviates from target {:.3}m by {:.3}m (tol={tol})",
                size[axis],
                target_whl_m[axis],
                err
            );
        }
    }

    #[test]
    fn garbage_truck_builds_valid_grounded_geometry() {
        let set = build_garbage_truck();
        verify_vehicle(&set, "garbage_truck", [2.35, 2.85, 5.55]);
    }

    #[test]
    fn ice_cream_truck_builds_valid_grounded_geometry() {
        let set = build_ice_cream_truck();
        verify_vehicle(&set, "ice_cream_truck", [2.10, 3.45, 4.65]);
    }

    #[test]
    fn dump_truck_builds_valid_grounded_geometry() {
        let set = build_dump_truck();
        verify_vehicle(&set, "dump_truck", [2.35, 2.75, 5.20]);
    }
}
