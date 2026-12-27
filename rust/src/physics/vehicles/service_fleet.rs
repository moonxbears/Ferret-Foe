//! Pure-Rust, Godot-free sculpted 3D mesh builders for Frizzy Foe's 3 stylized
//! service and emergency road vehicles:
//! - [`build_fire_truck`] (`FireTruck`, target `[W=2.35, H=3.10, L=5.60]` m)
//! - [`build_police_suv`] (`PoliceSuv`, target `[W=2.02, H=2.18, L=4.35]` m)
//! - [`build_yellow_delivery_van`] (`YellowDeliveryVan`, target `[W=2.00, H=2.25, L=4.30]` m)
//!
//! # Invariants
//! - Coordinate space: `+Z` forward, `+Y` up (`Y = 0.0` ground plane via `.ground_to_zero()`),
//!   `+X` vehicle left (LHD driver side; hero 3/4 reference side).
//! - All geometry uses [`crate::physics::vehicles::primitives`] with automatic Godot CW
//!   front-face winding across all 5 [`VehicleMeshSet`] channels (`paint`, `chrome`, `matte`,
//!   `glass`, `emissive`).
//! - Pure-Rust, panic-free, all dimensions in meters (`_M`) and angles in radians (`_RAD`).

use crate::physics::vehicles::primitives::{
    COLOR_ALUMINUM, COLOR_AMBER_LIGHT, COLOR_CHASSIS_DARK, COLOR_CHROME, COLOR_DARK_METAL,
    COLOR_DARK_TRIM, COLOR_GLASS_TINT, COLOR_HEADLIGHT, COLOR_INTERIOR_DARK, COLOR_SEAT_CHARCOAL,
    COLOR_SIREN_BLUE, COLOR_SIREN_RED, MirrorStyle, TreadStyle, VehicleMeshSet, WheelSpec,
    add_axle_wheels, add_beacon, add_bench_seat, add_box, add_bumper, add_cylinder,
    add_cylinder_between, add_dashboard, add_door_handle, add_extruded_profile_x,
    add_headlight_rect, add_headlight_round, add_hemisphere, add_rounded_box, add_seat,
    add_side_mirror, add_slatted_grille, add_sphere, add_steering_wheel, add_taillight, add_torus,
    add_tube_path, add_turn_signal, add_wheel, add_wheel_arch_well, add_window_pane, add_wiper,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Palette constants (matching reference bottom row)
// ---------------------------------------------------------------------------

const FIRE_RED: [f32; 4] = [0.86, 0.17, 0.16, 1.0];
const FIRE_RED_DARK: [f32; 4] = [0.66, 0.12, 0.12, 1.0];
const FIRE_HOSE_YELLOW: [f32; 4] = [0.96, 0.78, 0.16, 1.0];
const FIRE_SUCTION_GREY: [f32; 4] = [0.27, 0.29, 0.33, 1.0];
const FIRE_GAUGE_FACE: [f32; 4] = [0.94, 0.95, 0.96, 1.0];

const POLICE_NAVY: [f32; 4] = [0.16, 0.27, 0.48, 1.0];
const POLICE_WHITE: [f32; 4] = [0.96, 0.97, 0.98, 1.0];
const POLICE_BADGE_GREY: [f32; 4] = [0.72, 0.75, 0.80, 1.0];

const VAN_YELLOW: [f32; 4] = [0.97, 0.78, 0.20, 1.0];
const VAN_YELLOW_SHADOW: [f32; 4] = [0.84, 0.65, 0.13, 1.0];
const VAN_ROOF_WHITE: [f32; 4] = [0.96, 0.96, 0.94, 1.0];
const VAN_BUMPER_GREY: [f32; 4] = [0.58, 0.60, 0.63, 1.0];
const VAN_MIRROR_SILVER: [f32; 4] = [0.76, 0.78, 0.81, 1.0];

// ---------------------------------------------------------------------------
// Shared profile helper: smooth wheel-well arch cutout along increasing Z
// ---------------------------------------------------------------------------

/// Append a semicircular wheel-well arch cutout into a 2D `(Z, Y)` side profile moving along
/// increasing `Z` at baseline `bottom_y_m`, so extruded bodywork cleanly clears tires.
fn push_arch_cutout(
    pts: &mut Vec<[f32; 2]>,
    cz_m: f32,
    cy_m: f32,
    radius_m: f32,
    bottom_y_m: f32,
    segs: usize,
) {
    let dy = (bottom_y_m - cy_m).clamp(-radius_m * 0.85, radius_m * 0.85);
    let dz = (radius_m * radius_m - dy * dy).max(1e-4).sqrt();
    let end_a = dy.atan2(dz);
    let start_a = PI - end_a;
    let steps = segs.max(4);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_a + t * (end_a - start_a);
        let (sa, ca) = a.sin_cos();
        pts.push([cz_m + radius_m * ca, cy_m + radius_m * sa]);
    }
}

// ---------------------------------------------------------------------------
// 1. Fire Truck (target W=2.35, H=3.10, L=5.60 m)
// ---------------------------------------------------------------------------

const FT_FRONT_AXLE_Z_M: f32 = 1.74;
const FT_REAR_AXLE_Z_M: f32 = -1.42;
const FT_FRONT_WHEEL_R_M: f32 = 0.46;
const FT_FRONT_WHEEL_W_M: f32 = 0.30;
const FT_REAR_WHEEL_R_M: f32 = 0.46;
const FT_REAR_WHEEL_W_M: f32 = 0.27;
const FT_FRONT_HALF_TRACK_M: f32 = 0.94;
const FT_REAR_HALF_TRACK_M: f32 = 0.96;

/// Build the stylized cab-over cherry-red Fire Truck with dual rear wheels, 3 roof beacons
/// (blue `-X`, red center, red `+X`), midship silver pump control panel, coiled yellow hose
/// reel, twin stacked dark suction hoses with chrome couplings, and angled roof truss ladder.
pub fn build_fire_truck() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    add_fire_truck_chassis_and_wheels(&mut set);
    add_fire_truck_cab(&mut set);
    add_fire_truck_apparatus_body(&mut set);
    add_fire_truck_pump_panels(&mut set);
    add_fire_truck_hose_reels(&mut set);
    add_fire_truck_suction_hoses(&mut set);
    add_fire_truck_roof_ladder(&mut set);
    add_fire_truck_rear_details(&mut set);

    set.ground_to_zero();
    set
}

fn add_fire_truck_chassis_and_wheels(set: &mut VehicleMeshSet) {
    let front_spec = WheelSpec {
        radius_m: FT_FRONT_WHEEL_R_M,
        width_m: FT_FRONT_WHEEL_W_M,
        tread: TreadStyle::Ribbed,
        whitewall: false,
        rim_color: COLOR_ALUMINUM,
        rim_is_chrome: true,
        hubcap_color: COLOR_CHROME,
        hubcap_is_chrome: true,
        lug_count: 6,
    };
    let rear_spec = WheelSpec {
        radius_m: FT_REAR_WHEEL_R_M,
        width_m: FT_REAR_WHEEL_W_M,
        ..front_spec
    };

    add_axle_wheels(set, FT_FRONT_HALF_TRACK_M, FT_FRONT_AXLE_Z_M, front_spec, false);
    add_axle_wheels(set, FT_REAR_HALF_TRACK_M, FT_REAR_AXLE_Z_M, rear_spec, true);

    // Dark chassis frame rails, inner wheel-well backing core, and live axles.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.56, 0.05],
        [0.98, 0.42, 4.90],
        0.04,
        1,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    add_cylinder(
        &mut set.matte,
        [0.0, FT_FRONT_WHEEL_R_M, FT_FRONT_AXLE_Z_M],
        0.075,
        0.075,
        1.78,
        8,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_CHASSIS_DARK,
    );
    add_cylinder(
        &mut set.matte,
        [0.0, FT_REAR_WHEEL_R_M, FT_REAR_AXLE_Z_M],
        0.095,
        0.095,
        1.78,
        8,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_CHASSIS_DARK,
    );

    // Front brushed-chrome wrap-around bumper with recessed step slot and tow bolts.
    add_bumper(
        set,
        [0.0, 0.43, 2.74],
        2.22,
        0.24,
        0.22,
        -0.30,
        false,
        true,
        COLOR_ALUMINUM,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.43, 2.84],
        [0.64, 0.09, 0.04],
        0.02,
        1,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    for sx in [-0.66_f32, 0.66] {
        add_cylinder(
            &mut set.chrome,
            [sx, 0.43, 2.85],
            0.032,
            0.032,
            0.04,
            8,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            COLOR_CHROME,
        );
    }

    // Lower chrome/silver running-board side skirt rails + sculpted front/rear wheel arches.
    for sx in [-1.0_f32, 1.0_f32] {
        // Cab entry step between front wheel and apparatus seam.
        add_rounded_box(
            &mut set.chrome,
            [sx * 1.05, 0.46, 0.98],
            [0.14, 0.11, 0.36],
            0.028,
            2,
            [0.0; 3],
            COLOR_ALUMINUM,
        );
        // Apparatus lower diamond-plate running board ahead of rear wheel.
        add_rounded_box(
            &mut set.chrome,
            [sx * 1.06, 0.47, -0.02],
            [0.14, 0.11, 1.66],
            0.028,
            2,
            [0.0; 3],
            COLOR_ALUMINUM,
        );
        // Apparatus lower running board behind rear wheel.
        add_rounded_box(
            &mut set.chrome,
            [sx * 1.06, 0.47, -2.35],
            [0.14, 0.11, 0.72],
            0.028,
            2,
            [0.0; 3],
            COLOR_ALUMINUM,
        );

        // Front wheel arch flare & inner tub backing.
        add_wheel_arch_well(
            set,
            [sx * 0.94, FT_FRONT_WHEEL_R_M, FT_FRONT_AXLE_Z_M],
            FT_FRONT_WHEEL_R_M + 0.09,
            0.28,
            0.070,
            sx,
            FIRE_RED,
            false,
        );

        // Rear dualie wheel arch: dark recessed wheel-well ceiling + bright chrome half-arch flare
        // (keeps dualie tires completely unobstructed with zero inner-drum clipping).
        let rear_arch_r = FT_REAR_WHEEL_R_M + 0.10;
        let segs = 12usize;
        let mut arch_pts = Vec::with_capacity(segs + 1);
        for i in 0..=segs {
            let a = -0.06 + (i as f32 / segs as f32) * (PI + 0.12);
            let (sa, ca) = a.sin_cos();
            arch_pts.push([
                sx * 1.09,
                FT_REAR_WHEEL_R_M + sa * rear_arch_r,
                FT_REAR_AXLE_Z_M + ca * rear_arch_r,
            ]);
        }
        add_tube_path(&mut set.chrome, &arch_pts, 0.040, 8, false, true, COLOR_CHROME);
        // Dark matte splash inner liner behind the inner dualie tire.
        add_cylinder(
            &mut set.matte,
            [sx * 0.44, FT_REAR_WHEEL_R_M + 0.05, FT_REAR_AXLE_Z_M],
            rear_arch_r * 0.92,
            rear_arch_r * 0.92,
            0.14,
            12,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_CHASSIS_DARK,
        );
    }

    // Rear chrome/aluminum step bumper.
    add_bumper(
        set,
        [0.0, 0.46, -2.67],
        2.22,
        0.16,
        0.22,
        0.22,
        false,
        true,
        COLOR_ALUMINUM,
    );
}

fn add_fire_truck_cab(set: &mut VehicleMeshSet) {
    // Chunky curved lower cab-over body with sculpted front wheel-well cutout (Z in [0.94, 2.70]).
    let mut cab_lower_zy = Vec::with_capacity(14);
    cab_lower_zy.push([0.94, 0.50]);
    push_arch_cutout(&mut cab_lower_zy, FT_FRONT_AXLE_Z_M, FT_FRONT_WHEEL_R_M, 0.54, 0.50, 6);
    cab_lower_zy.extend_from_slice(&[
        [2.64, 0.50],
        [2.71, 0.64],
        [2.71, 1.24],
        [2.62, 1.42],
        [0.94, 1.42],
    ]);
    add_extruded_profile_x(&mut set.paint, &cab_lower_zy, -1.06, 1.06, 0.12, FIRE_RED);

    // Subtle dark cab floor & rear interior bulkhead so cab greenhouse looks genuinely hollow.
    add_rounded_box(
        &mut set.matte,
        [0.0, 1.24, 1.66],
        [1.86, 0.14, 1.38],
        0.03,
        1,
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.88, 1.00],
        [2.10, 1.04, 0.16],
        0.07,
        2,
        [0.0; 3],
        FIRE_RED,
    );
    add_box(
        &mut set.matte,
        [0.0, 1.86, 1.09],
        [1.84, 0.92, 0.04],
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );

    // Sculpted glossy red cab roof cap (smooth single rounded crown, Y in [2.30, 2.50]).
    add_rounded_box(
        &mut set.paint,
        [0.0, 2.40, 1.76],
        [2.10, 0.24, 1.68],
        0.11,
        3,
        [0.0; 3],
        FIRE_RED,
    );

    // Rounded A-pillars and B-pillars framing the open cab greenhouse.
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.97, 1.36, 2.58],
            [sx * 0.93, 2.38, 2.44],
            0.088,
            10,
            true,
            FIRE_RED,
        );
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.93, 2.38, 2.44],
            [sx * 0.95, 2.38, 1.04],
            0.084,
            10,
            true,
            FIRE_RED,
        );
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.97, 1.34, 1.04],
            [sx * 0.95, 2.38, 1.04],
            0.092,
            10,
            true,
            FIRE_RED,
        );
        // Vertical chrome grab handle & door handle on cab doors.
        add_cylinder_between(
            &mut set.chrome,
            [sx * 1.07, 1.18, 1.14],
            [sx * 1.07, 1.62, 1.14],
            0.018,
            6,
            true,
            COLOR_CHROME,
        );
        add_door_handle(set, [sx * 1.05, 1.24, 1.36], sx, true);
    }

    // Cab interior: dashboard, steering wheel (+X driver), two dark charcoal seats.
    add_dashboard(set, [0.0, 1.46, 2.30], 1.70, 0.36, 0.24, COLOR_INTERIOR_DARK);
    add_steering_wheel(set, [0.50, 1.66, 2.02], 0.21, 0.56);
    add_seat(set, [0.50, 1.32, 1.54], 0.52, 0.0, COLOR_SEAT_CHARCOAL, true);
    add_seat(set, [-0.50, 1.32, 1.54], 0.52, 0.0, COLOR_SEAT_CHARCOAL, true);

    // Front windshield glass + dark rubber border + twin wipers.
    let ws_ring: [[f32; 3]; 4] = [
        [0.91, 1.44, 2.56],
        [0.87, 2.28, 2.43],
        [-0.87, 2.28, 2.43],
        [-0.91, 1.44, 2.56],
    ];
    add_tube_path(&mut set.matte, &ws_ring, 0.032, 6, true, false, COLOR_DARK_TRIM);
    add_window_pane(
        set,
        ws_ring[0],
        ws_ring[1],
        ws_ring[2],
        ws_ring[3],
        [0.0, 0.16, 1.0],
        COLOR_GLASS_TINT,
    );
    add_wiper(set, [0.48, 1.45, 2.58], 0.44, 0.15, 0.85);
    add_wiper(set, [-0.14, 1.45, 2.58], 0.44, 0.15, 0.85);

    // Cab side door windows on both +X and -X + tall commercial chrome-backed mirrors.
    for sx in [-1.0_f32, 1.0_f32] {
        let side_ring: [[f32; 3]; 4] = [
            [sx * 0.98, 1.42, 1.14],
            [sx * 0.95, 2.28, 1.14],
            [sx * 0.93, 2.28, 2.36],
            [sx * 0.98, 1.42, 2.46],
        ];
        add_tube_path(&mut set.matte, &side_ring, 0.028, 6, true, false, COLOR_DARK_TRIM);
        add_window_pane(
            set,
            side_ring[0],
            side_ring[1],
            side_ring[2],
            side_ring[3],
            [sx, 0.0, 0.0],
            COLOR_GLASS_TINT,
        );

        // Tucked tall commercial truck side mirror (outer X ~= +/-1.19 m -> W ~= 2.38 m).
        add_side_mirror(set, [sx * 0.94, 1.84, 2.18], sx, MirrorStyle::TruckTall);
        add_rounded_box(
            &mut set.chrome,
            [sx * 1.16, 1.85, 2.24],
            [0.04, 0.31, 0.12],
            0.018,
            2,
            [0.0; 3],
            COLOR_CHROME,
        );
    }

    // Front face: slatted radiator grille with chrome surround, big chunky round headlights,
    // and clearly visible round amber turn lamps proud of the Z = 2.71 curved cab nose.
    add_slatted_grille(set, [0.0, 0.88, 2.725], 0.92, 0.42, 0.09, 4, false, true, 1.0);
    for sx in [-1.0_f32, 1.0_f32] {
        add_headlight_round(set, [sx * 0.76, 0.94, 2.735], 0.155, 1.0);
        add_turn_signal(set, [sx * 0.76, 0.67, 2.740], 0.056, 1.0);
        add_cylinder(
            &mut set.emissive,
            [sx * 1.06, 0.76, 2.42],
            0.036,
            0.036,
            0.03,
            8,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_AMBER_LIGHT,
        );
    }

    // 3 roof emergency beacons across cab front roof:
    // -X (cab right / viewer-left) = BLUE, center = RED, +X (cab left / viewer-right) = RED.
    add_beacon(set, [-0.64, 2.50, 2.22], 0.125, 0.27, COLOR_SIREN_BLUE);
    add_beacon(set, [0.0, 2.50, 2.24], 0.130, 0.28, COLOR_SIREN_RED);
    add_beacon(set, [0.64, 2.50, 2.22], 0.125, 0.27, COLOR_SIREN_RED);
}

fn add_fire_truck_apparatus_body(set: &mut VehicleMeshSet) {
    // Midship lower apparatus core behind cab (Z in [-0.72, 0.96], Y in [0.54, 1.56]).
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.05, 0.12],
        [2.04, 1.02, 1.66],
        0.09,
        2,
        [0.0; 3],
        FIRE_RED,
    );
    // Midship narrow upper core between left/right hose reel alcoves (Z in [0.16, 0.94], Y in [1.50, 2.22]).
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.86, 0.55],
        [1.34, 0.74, 0.78],
        0.08,
        2,
        [0.0; 3],
        FIRE_RED,
    );
    // Red arch cowling cap over hose reel bay.
    add_rounded_box(
        &mut set.paint,
        [0.0, 2.20, 0.55],
        [2.08, 0.14, 0.80],
        0.06,
        2,
        [0.0; 3],
        FIRE_RED,
    );

    // Main rear glossy red apparatus body with real sculpted rear wheel-well cutout!
    let mut rear_body_zy = Vec::with_capacity(14);
    rear_body_zy.push([-2.62, 0.54]);
    push_arch_cutout(&mut rear_body_zy, FT_REAR_AXLE_Z_M, FT_REAR_WHEEL_R_M, 0.55, 0.54, 6);
    rear_body_zy.extend_from_slice(&[
        [0.18, 0.54],
        [0.18, 2.24],
        [-2.54, 2.24],
        [-2.62, 2.14],
    ]);
    add_extruded_profile_x(&mut set.paint, &rear_body_zy, -1.05, 1.05, 0.08, FIRE_RED);

    // Raised side roof parapet rails & decorative chrome trim strips along apparatus flanks.
    for sx in [-1.0_f32, 1.0_f32] {
        add_rounded_box(
            &mut set.paint,
            [sx * 0.93, 2.27, -1.22],
            [0.20, 0.12, 2.74],
            0.04,
            2,
            [0.0; 3],
            FIRE_RED,
        );
        // Horizontal chrome molding rib below the suction hoses.
        add_rounded_box(
            &mut set.chrome,
            [sx * 1.05, 1.36, -1.44],
            [0.04, 0.055, 2.26],
            0.016,
            1,
            [0.0; 3],
            COLOR_CHROME,
        );
        // Rear side equipment locker door recess & chrome latch behind rear wheel.
        add_rounded_box(
            &mut set.paint,
            [sx * 1.05, 0.94, -2.28],
            [0.03, 0.62, 0.54],
            0.015,
            1,
            [0.0; 3],
            FIRE_RED_DARK,
        );
        add_rounded_box(
            &mut set.paint,
            [sx * 1.06, 0.94, -2.28],
            [0.025, 0.54, 0.46],
            0.012,
            1,
            [0.0; 3],
            FIRE_RED,
        );
        add_door_handle(set, [sx * 1.06, 0.98, -2.28], sx, true);
    }
}

fn add_fire_truck_pump_panels(set: &mut VehicleMeshSet) {
    // Midship silver/aluminum recessed pump control panels on BOTH +X and -X sides.
    for sx in [-1.0_f32, 1.0_f32] {
        let px = sx * 1.03;
        add_rounded_box(
            &mut set.matte,
            [px, 1.04, 0.24],
            [0.07, 0.92, 1.06],
            0.028,
            1,
            [0.0; 3],
            COLOR_DARK_METAL,
        );
        add_rounded_box(
            &mut set.chrome,
            [px + sx * 0.02, 1.04, 0.24],
            [0.05, 0.84, 0.98],
            0.022,
            1,
            [0.0; 3],
            COLOR_ALUMINUM,
        );

        // Top row: 4 round chrome pressure gauges with crisp light dial faces.
        for gz in [0.58_f32, 0.36, 0.14, -0.08] {
            let gx = px + sx * 0.055;
            let gy = 1.32;
            add_torus(
                &mut set.chrome,
                [gx, gy, gz],
                0.068,
                0.014,
                12,
                5,
                [0.0, 0.0, FRAC_PI_2],
                COLOR_CHROME,
            );
            add_cylinder(
                &mut set.paint,
                [gx - sx * 0.006, gy, gz],
                0.062,
                0.062,
                0.02,
                10,
                [0.0, 0.0, FRAC_PI_2],
                true,
                true,
                FIRE_GAUGE_FACE,
            );
            add_cylinder(
                &mut set.matte,
                [gx + sx * 0.008, gy, gz],
                0.014,
                0.014,
                0.016,
                6,
                [0.0, 0.0, FRAC_PI_2],
                true,
                true,
                COLOR_DARK_TRIM,
            );
        }

        // Middle row: alternating red & chrome T-handle pump valve levers.
        for (idx, &lz) in [0.54_f32, 0.34, 0.14, -0.06].iter().enumerate() {
            let lx = px + sx * 0.05;
            let ly = 1.06;
            add_cylinder(
                &mut set.chrome,
                [lx + sx * 0.025, ly, lz],
                0.016,
                0.016,
                0.07,
                8,
                [0.0, 0.0, FRAC_PI_2],
                true,
                true,
                COLOR_CHROME,
            );
            let knob_col = if idx % 2 == 0 { FIRE_RED } else { COLOR_CHROME };
            let knob_buf = if idx % 2 == 0 {
                &mut set.paint
            } else {
                &mut set.chrome
            };
            add_rounded_box(
                knob_buf,
                [lx + sx * 0.065, ly, lz],
                [0.032, 0.088, 0.036],
                0.012,
                1,
                [0.0; 3],
                knob_col,
            );
        }

        // Lower row: 2 chunky chrome hose discharge outlets with dark hollow bores.
        for &(oz, rad) in &[(0.46_f32, 0.095_f32), (0.04_f32, 0.085_f32)] {
            let ox = px + sx * 0.06;
            let oy = 0.78;
            add_cylinder(
                &mut set.chrome,
                [ox, oy, oz],
                rad,
                rad * 1.08,
                0.10,
                12,
                [0.0, 0.0, FRAC_PI_2],
                true,
                true,
                COLOR_CHROME,
            );
            add_torus(
                &mut set.chrome,
                [ox + sx * 0.045, oy, oz],
                rad * 0.92,
                0.018,
                12,
                5,
                [0.0, 0.0, FRAC_PI_2],
                COLOR_ALUMINUM,
            );
            add_cylinder(
                &mut set.matte,
                [ox + sx * 0.055, oy, oz],
                rad * 0.58,
                rad * 0.58,
                0.025,
                10,
                [0.0, 0.0, FRAC_PI_2],
                true,
                true,
                COLOR_CHASSIS_DARK,
            );
        }
    }
}

fn add_fire_truck_hose_reels(set: &mut VehicleMeshSet) {
    // Bright coiled yellow fire hose reels nestled right behind the cab seam on BOTH sides.
    // Drum axis runs along Z so parallel curved yellow coils read cleanly from the side view.
    for sx in [-1.0_f32, 1.0_f32] {
        let cx = sx * 0.84;
        let cy = 1.84;
        let z_front = 0.84;
        let z_rear = 0.24;
        let z_mid = (z_front + z_rear) * 0.5;

        add_cylinder(
            &mut set.matte,
            [cx, cy, z_mid],
            0.16,
            0.16,
            0.60,
            12,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            COLOR_DARK_METAL,
        );

        for fz in [z_front, z_rear] {
            add_cylinder(
                &mut set.chrome,
                [cx, cy, fz],
                0.285,
                0.285,
                0.036,
                18,
                [FRAC_PI_2, 0.0, 0.0],
                true,
                true,
                COLOR_CHROME,
            );
            add_torus(
                &mut set.chrome,
                [cx, cy, fz],
                0.285,
                0.020,
                18,
                6,
                [FRAC_PI_2, 0.0, 0.0],
                COLOR_ALUMINUM,
            );
        }

        let wraps = 7usize;
        for i in 0..wraps {
            let frac = (i as f32 + 0.5) / wraps as f32;
            let hz = z_rear + 0.03 + frac * (z_front - z_rear - 0.06);
            add_torus(
                &mut set.paint,
                [cx, cy, hz],
                0.215,
                0.046,
                18,
                8,
                [FRAC_PI_2, 0.0, 0.0],
                FIRE_HOSE_YELLOW,
            );
        }

        add_cylinder(
            &mut set.chrome,
            [cx + sx * 0.24, cy + 0.14, z_front - 0.12],
            0.036,
            0.044,
            0.16,
            10,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            COLOR_CHROME,
        );
    }
}

fn add_fire_truck_suction_hoses(set: &mut VehicleMeshSet) {
    // Two long stacked dark-grey suction hoses with chunky chrome couplings along BOTH upper sides.
    let z_front = -0.34;
    let z_rear = -2.48;
    let z_mid = (z_front + z_rear) * 0.5;
    let hose_len = z_front - z_rear;
    let hose_r = 0.086;

    for sx in [-1.0_f32, 1.0_f32] {
        let hx = sx * 1.05;
        for &hy in &[1.94_f32, 1.66_f32] {
            add_cylinder(
                &mut set.matte,
                [hx, hy, z_mid],
                hose_r,
                hose_r,
                hose_len,
                14,
                [FRAC_PI_2, 0.0, 0.0],
                true,
                true,
                FIRE_SUCTION_GREY,
            );

            for &(cz, cap_sign) in &[(z_front, 1.0_f32), (z_rear, -1.0_f32)] {
                add_cylinder(
                    &mut set.chrome,
                    [hx, hy, cz],
                    hose_r * 1.24,
                    hose_r * 1.24,
                    0.16,
                    14,
                    [FRAC_PI_2, 0.0, 0.0],
                    true,
                    true,
                    COLOR_CHROME,
                );
                add_torus(
                    &mut set.chrome,
                    [hx, hy, cz + cap_sign * 0.055],
                    hose_r * 1.24,
                    0.020,
                    14,
                    6,
                    [FRAC_PI_2, 0.0, 0.0],
                    COLOR_ALUMINUM,
                );
                add_cylinder(
                    &mut set.matte,
                    [hx, hy, cz + cap_sign * 0.082],
                    hose_r * 0.78,
                    hose_r * 0.78,
                    0.02,
                    12,
                    [FRAC_PI_2, 0.0, 0.0],
                    true,
                    true,
                    COLOR_CHASSIS_DARK,
                );
            }

            for &mz in &[-0.86_f32, -1.96_f32] {
                add_torus(
                    &mut set.chrome,
                    [hx, hy, mz],
                    hose_r * 1.08,
                    0.020,
                    12,
                    6,
                    [FRAC_PI_2, 0.0, 0.0],
                    COLOR_CHROME,
                );
                add_box(
                    &mut set.chrome,
                    [hx - sx * 0.06, hy, mz],
                    [0.10, 0.05, 0.06],
                    [0.0; 3],
                    COLOR_ALUMINUM,
                );
            }
        }
    }
}

fn add_fire_truck_roof_ladder(set: &mut VehicleMeshSet) {
    // Extending aluminum lattice truss ladder angled gently up toward the front of the truck.
    // Spans Z from -2.30 (Y=2.42) up to +1.96 (Y=2.86 + truss_h 0.22 -> top ~3.10 m).
    let z0 = -2.30_f32;
    let z1 = 1.96_f32;
    let y0 = 2.42_f32;
    let y1 = 2.86_f32;
    let truss_h = 0.22_f32;
    let half_w = 0.34_f32;
    let rail_r = 0.026_f32;

    let lerp_z = |t: f32| z0 + (z1 - z0) * t;
    let lerp_y = |t: f32| y0 + (y1 - y0) * t;

    // Roof support brackets: rear pedestal and front red/chrome gantry cradle.
    for &tz in &[0.14_f32, 0.64_f32] {
        let bz = lerp_z(tz);
        let by_top = lerp_y(tz);
        let by_base = 2.24;
        for sx in [-1.0_f32, 1.0_f32] {
            add_cylinder_between(
                &mut set.paint,
                [sx * (half_w + 0.06), by_base, bz],
                [sx * half_w, by_top, bz],
                0.042,
                8,
                true,
                FIRE_RED,
            );
        }
        add_cylinder_between(
            &mut set.chrome,
            [-half_w, by_top - 0.03, bz],
            [half_w, by_top - 0.03, bz],
            0.030,
            8,
            true,
            COLOR_ALUMINUM,
        );
    }

    // Left and right lattice truss side frames (bottom chord, top chord, posts, Warren diagonals).
    let bays = 10usize;
    for sx in [-1.0_f32, 1.0_f32] {
        let lx = sx * half_w;
        add_cylinder_between(
            &mut set.chrome,
            [lx, y0, z0],
            [lx, y1, z1],
            rail_r,
            8,
            true,
            COLOR_ALUMINUM,
        );
        add_cylinder_between(
            &mut set.chrome,
            [lx, y0 + truss_h, z0],
            [lx, y1 + truss_h, z1],
            rail_r,
            8,
            true,
            COLOR_ALUMINUM,
        );

        for b in 0..=bays {
            let t = b as f32 / bays as f32;
            let bz = lerp_z(t);
            let by = lerp_y(t);
            add_cylinder_between(
                &mut set.chrome,
                [lx, by, bz],
                [lx, by + truss_h, bz],
                rail_r * 0.72,
                6,
                false,
                COLOR_ALUMINUM,
            );
            if b < bays {
                let t_next = (b + 1) as f32 / bays as f32;
                let bz_n = lerp_z(t_next);
                let by_n = lerp_y(t_next);
                let (p_a, p_b) = if b % 2 == 0 {
                    ([lx, by, bz], [lx, by_n + truss_h, bz_n])
                } else {
                    ([lx, by + truss_h, bz], [lx, by_n, bz_n])
                };
                add_cylinder_between(&mut set.chrome, p_a, p_b, rail_r * 0.65, 6, false, COLOR_CHROME);
            }
        }
    }

    // Cross rungs spanning between the two lattice side frames.
    let rungs = 13usize;
    for r in 0..=rungs {
        let t = r as f32 / rungs as f32;
        let rz = lerp_z(t);
        let ry = lerp_y(t) + 0.02;
        add_cylinder_between(
            &mut set.chrome,
            [-half_w, ry, rz],
            [half_w, ry, rz],
            0.020,
            6,
            false,
            COLOR_CHROME,
        );
    }
}

fn add_fire_truck_rear_details(set: &mut VehicleMeshSet) {
    // Silver roll-up equipment shutter door on rear apparatus face.
    add_rounded_box(
        &mut set.chrome,
        [0.0, 1.38, -2.62],
        [1.16, 1.34, 0.06],
        0.03,
        1,
        [0.0; 3],
        COLOR_ALUMINUM,
    );
    for i in 0..7 {
        let sy = 0.84 + i as f32 * 0.18;
        add_box(
            &mut set.matte,
            [0.0, sy, -2.655],
            [1.08, 0.018, 0.015],
            [0.0; 3],
            COLOR_DARK_METAL,
        );
    }

    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder_between(
            &mut set.chrome,
            [sx * 0.88, 0.86, -2.66],
            [sx * 0.88, 1.76, -2.66],
            0.020,
            6,
            true,
            COLOR_CHROME,
        );
        add_taillight(set, [sx * 0.82, 0.72, -2.63], 0.24, 0.14, -1.0);
        add_turn_signal(set, [sx * 0.82, 0.90, -2.64], 0.048, -1.0);
        add_beacon(set, [sx * 0.86, 2.32, -2.44], 0.075, 0.15, COLOR_SIREN_RED);
    }
}

// ---------------------------------------------------------------------------
// 2. Police SUV (target W=2.02, H=2.18, L=4.35 m)
// ---------------------------------------------------------------------------

const PS_FRONT_AXLE_Z_M: f32 = 1.30;
const PS_REAR_AXLE_Z_M: f32 = -1.32;
const PS_WHEEL_R_M: f32 = 0.40;
const PS_WHEEL_W_M: f32 = 0.28;
const PS_HALF_TRACK_M: f32 = 0.81;

/// Build the stylized two-tone navy-and-white Police SUV with 5-spoke silver alloys, heavy matte
/// black push bumper + red/blue grille flashers, white doors with relief police shield badges,
/// 3-bay greenhouse, A-pillar spotlight, roof red/blue lightbar, and tall whip antenna.
pub fn build_police_suv() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    add_police_suv_wheels_and_undercarriage(&mut set);
    add_police_suv_body(&mut set);
    add_police_suv_greenhouse_and_interior(&mut set);
    add_police_suv_front_and_pushbar(&mut set);
    add_police_suv_roof_equipment(&mut set);
    add_police_suv_rear_details(&mut set);

    set.ground_to_zero();
    set
}

fn add_five_spoke_suv_wheel(set: &mut VehicleMeshSet, center: [f32; 3], outer_side_sign: f32) {
    let spec = WheelSpec {
        radius_m: PS_WHEEL_R_M,
        width_m: PS_WHEEL_W_M,
        tread: TreadStyle::Ribbed,
        whitewall: false,
        rim_color: COLOR_DARK_METAL,
        rim_is_chrome: false,
        hubcap_color: COLOR_ALUMINUM,
        hubcap_is_chrome: true,
        lug_count: 5,
    };
    add_wheel(set, center, spec, outer_side_sign);

    let side = if outer_side_sign >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let rim_r = PS_WHEEL_R_M * 0.55;
    let face_x = center[0] + side * (PS_WHEEL_W_M * 0.34);

    // Bright silver outer alloy rim ring.
    add_torus(
        &mut set.chrome,
        [center[0] + side * (PS_WHEEL_W_M * 0.38), center[1], center[2]],
        rim_r * 0.96,
        0.024,
        18,
        6,
        [0.0, 0.0, FRAC_PI_2],
        COLOR_ALUMINUM,
    );

    // 5 chunky sculpted silver alloy spokes radiating from hub to outer rim.
    for i in 0..5 {
        let a = (i as f32 / 5.0) * TAU + 0.18;
        let (sa, ca) = a.sin_cos();
        let p_in = [face_x, center[1] + ca * (rim_r * 0.24), center[2] + sa * (rim_r * 0.24)];
        let p_out = [
            face_x + side * 0.015,
            center[1] + ca * (rim_r * 0.92),
            center[2] + sa * (rim_r * 0.92),
        ];
        add_cylinder_between(&mut set.chrome, p_in, p_out, 0.032, 6, true, COLOR_ALUMINUM);
    }
}

fn add_police_suv_wheels_and_undercarriage(set: &mut VehicleMeshSet) {
    for &az in &[PS_FRONT_AXLE_Z_M, PS_REAR_AXLE_Z_M] {
        for side in [1.0_f32, -1.0_f32] {
            add_five_spoke_suv_wheel(set, [side * PS_HALF_TRACK_M, PS_WHEEL_R_M, az], side);
            add_wheel_arch_well(
                set,
                [side * PS_HALF_TRACK_M, PS_WHEEL_R_M, az],
                PS_WHEEL_R_M + 0.075,
                0.28,
                0.080,
                side,
                COLOR_DARK_TRIM,
                true,
            );
        }
    }

    // Dark chassis skid tray & inner wheel-well spine + matte black lower rocker sills.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.48, 0.00],
        [1.24, 0.34, 3.84],
        0.04,
        1,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    for sx in [-1.0_f32, 1.0_f32] {
        add_rounded_box(
            &mut set.matte,
            [sx * 0.89, 0.42, 0.00],
            [0.12, 0.14, 1.66],
            0.035,
            2,
            [0.0; 3],
            COLOR_DARK_TRIM,
        );
    }

    // Matte black lower front & rear bumpers.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.45, 2.02],
        [1.80, 0.24, 0.26],
        0.07,
        2,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.46, -2.02],
        [1.80, 0.26, 0.26],
        0.07,
        2,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
}

fn add_police_suv_body(set: &mut VehicleMeshSet) {
    // 1) Smoothly rounded deep-navy front hood & fenders with real front wheel-well arch cutout.
    let mut hood_zy = Vec::with_capacity(18);
    hood_zy.push([0.76, 0.48]);
    push_arch_cutout(&mut hood_zy, PS_FRONT_AXLE_Z_M, PS_WHEEL_R_M, 0.47, 0.48, 6);
    hood_zy.extend_from_slice(&[
        [1.98, 0.48],
        [2.05, 0.60],
        [2.07, 0.86],
        [2.02, 0.99],
        [1.90, 1.08],
        [1.62, 1.14],
        [1.18, 1.18],
        [0.76, 1.20],
    ]);
    add_extruded_profile_x(&mut set.paint, &hood_zy, -0.905, 0.905, 0.12, POLICE_NAVY);

    // Smoothly blended hood center crown (no harsh stepped rectangular slab).
    let hood_crown_zy: [[f32; 2]; 6] = [
        [0.84, 1.14],
        [1.90, 1.04],
        [1.82, 1.11],
        [1.50, 1.18],
        [1.08, 1.21],
        [0.84, 1.21],
    ];
    add_extruded_profile_x(&mut set.paint, &hood_crown_zy, -0.52, 0.52, 0.07, POLICE_NAVY);

    // 2) Crisp glossy-white front & rear doors section (Z in [-0.86, +0.84], Y in [0.46, 1.18]).
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.83, -0.01],
        [1.84, 0.72, 1.70],
        0.08,
        2,
        [0.0; 3],
        POLICE_WHITE,
    );

    // 3) Deep-navy rear quarter panels & lower tailgate with real rear wheel-well arch cutout.
    let mut rear_qtr_zy = Vec::with_capacity(14);
    rear_qtr_zy.push([-2.06, 0.48]);
    push_arch_cutout(&mut rear_qtr_zy, PS_REAR_AXLE_Z_M, PS_WHEEL_R_M, 0.47, 0.48, 6);
    rear_qtr_zy.extend_from_slice(&[
        [-0.78, 0.48],
        [-0.78, 1.18],
        [-1.98, 1.18],
        [-2.06, 1.06],
    ]);
    add_extruded_profile_x(&mut set.paint, &rear_qtr_zy, -0.905, 0.905, 0.09, POLICE_NAVY);

    // Crisp relief police shield emblem polygon (in ZY plane, centered on front white door).
    let badge_zy: [[f32; 2]; 8] = [
        [0.42, 0.64], // bottom shield point
        [0.53, 0.72], // lower front curve
        [0.55, 0.91], // upper front shoulder
        [0.48, 0.96], // top-front crown
        [0.42, 0.98], // top center peak
        [0.36, 0.96], // top-rear crown
        [0.29, 0.91], // upper rear shoulder
        [0.31, 0.72], // lower rear curve
    ];

    for sx in [-1.0_f32, 1.0_f32] {
        // Subtle vertical door shut lines.
        for &dz in &[0.83_f32, -0.02, -0.84] {
            add_box(
                &mut set.matte,
                [sx * 0.922, 0.83, dz],
                [0.012, 0.66, 0.014],
                [0.0; 3],
                COLOR_DARK_TRIM,
            );
        }
        // Matte black door handles on front and rear white doors.
        add_door_handle(set, [sx * 0.91, 1.02, 0.14], sx, false);
        add_door_handle(set, [sx * 0.91, 1.02, -0.68], sx, false);

        // Light-grey police shield emblem in subtle relief on front white door.
        let (bx0, bx1) = if sx > 0.0 {
            (0.912, 0.936)
        } else {
            (-0.936, -0.912)
        };
        add_extruded_profile_x(&mut set.paint, &badge_zy, bx0, bx1, 0.005, POLICE_BADGE_GREY);
    }
}

fn add_police_suv_greenhouse_and_interior(set: &mut VehicleMeshSet) {
    // Dark interior floor & cargo deck.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.78, -0.25],
        [1.52, 0.14, 2.36],
        0.03,
        1,
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );

    // Interior seats, dashboard (tucked cleanly behind windshield), and steering wheel.
    add_dashboard(set, [0.0, 1.12, 0.64], 1.44, 0.26, 0.18, COLOR_INTERIOR_DARK);
    add_steering_wheel(set, [0.40, 1.29, 0.45], 0.18, 0.54);
    add_seat(set, [0.40, 0.88, 0.14], 0.46, 0.0, COLOR_SEAT_CHARCOAL, true);
    add_seat(set, [-0.40, 0.88, 0.14], 0.46, 0.0, COLOR_SEAT_CHARCOAL, true);
    add_bench_seat(set, [0.0, 0.90, -0.74], 1.32, COLOR_SEAT_CHARCOAL, 0.46);

    // Deep police navy blue roof cap & rear roof spoiler (only center doors are white).
    add_rounded_box(
        &mut set.paint,
        [0.0, 1.79, -0.74],
        [1.52, 0.14, 2.38],
        0.068,
        3,
        [0.0; 3],
        POLICE_NAVY,
    );

    // Greenhouse pillars with realistic SUV tumblehome.
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.85, 1.16, 0.92],
            [sx * 0.73, 1.78, 0.40],
            0.064,
            8,
            true,
            POLICE_NAVY,
        );
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.86, 1.16, -0.02],
            [sx * 0.73, 1.78, -0.04],
            0.062,
            8,
            true,
            POLICE_WHITE,
        );
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.86, 1.16, -0.86],
            [sx * 0.73, 1.78, -0.90],
            0.070,
            8,
            true,
            POLICE_WHITE,
        );
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.85, 1.16, -0.93],
            [sx * 0.73, 1.78, -0.96],
            0.064,
            8,
            true,
            POLICE_NAVY,
        );
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.84, 1.16, -1.94],
            [sx * 0.73, 1.78, -1.76],
            0.086,
            8,
            true,
            POLICE_NAVY,
        );
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.73, 1.78, 0.40],
            [sx * 0.73, 1.78, -1.76],
            0.058,
            8,
            true,
            POLICE_NAVY,
        );

        // 3 side window bays (front door, rear door, rear cargo quarter) with dark rubber trim.
        let bays: [([f32; 3], [f32; 3], [f32; 3], [f32; 3]); 3] = [
            (
                [sx * 0.85, 1.20, 0.04],
                [sx * 0.73, 1.73, 0.02],
                [sx * 0.73, 1.73, 0.36],
                [sx * 0.85, 1.20, 0.84],
            ),
            (
                [sx * 0.85, 1.20, -0.80],
                [sx * 0.73, 1.73, -0.84],
                [sx * 0.73, 1.73, -0.08],
                [sx * 0.85, 1.20, -0.08],
            ),
            (
                [sx * 0.84, 1.22, -1.82],
                [sx * 0.73, 1.72, -1.68],
                [sx * 0.73, 1.72, -1.02],
                [sx * 0.84, 1.22, -1.00],
            ),
        ];
        for (p_bl, p_tl, p_tr, p_br) in bays {
            add_tube_path(
                &mut set.matte,
                &[p_bl, p_tl, p_tr, p_br],
                0.024,
                6,
                true,
                false,
                COLOR_DARK_TRIM,
            );
            add_window_pane(set, p_bl, p_tl, p_tr, p_br, [sx, 0.16, 0.0], COLOR_GLASS_TINT);
        }

        // Chunkier modern navy-capped SUV side mirrors (outer X ~= +/-1.04 m -> W ~= 2.08 m).
        let mir_base = [sx * 0.84, 1.18, 0.64];
        let mir_head = [sx * 0.96, 1.24, 0.60];
        add_cylinder_between(&mut set.matte, mir_base, mir_head, 0.024, 6, true, COLOR_DARK_TRIM);
        add_rounded_box(
            &mut set.paint,
            mir_head,
            [0.16, 0.145, 0.11],
            0.038,
            2,
            [0.0; 3],
            POLICE_NAVY,
        );
        add_box(
            &mut set.chrome,
            [mir_head[0], mir_head[1], mir_head[2] - 0.050],
            [0.125, 0.105, 0.014],
            [0.0; 3],
            COLOR_CHROME,
        );
    }

    // Raked front windshield + dark gasket + twin wipers.
    let ws: [[f32; 3]; 4] = [
        [0.79, 1.20, 0.90],
        [0.69, 1.75, 0.42],
        [-0.69, 1.75, 0.42],
        [-0.79, 1.20, 0.90],
    ];
    add_tube_path(&mut set.matte, &ws, 0.026, 6, true, false, COLOR_DARK_TRIM);
    add_window_pane(set, ws[0], ws[1], ws[2], ws[3], [0.0, 0.66, 0.75], COLOR_GLASS_TINT);
    add_wiper(set, [0.40, 1.21, 0.91], 0.42, 0.72, 0.82);
    add_wiper(set, [-0.14, 1.21, 0.91], 0.40, 0.72, 0.82);

    // Rear tailgate window.
    let rear_win: [[f32; 3]; 4] = [
        [-0.75, 1.22, -1.94],
        [-0.67, 1.72, -1.78],
        [0.67, 1.72, -1.78],
        [0.75, 1.22, -1.94],
    ];
    add_tube_path(&mut set.matte, &rear_win, 0.026, 6, true, false, COLOR_DARK_TRIM);
    add_window_pane(
        set,
        rear_win[0],
        rear_win[1],
        rear_win[2],
        rear_win[3],
        [0.0, 0.30, -1.0],
        COLOR_GLASS_TINT,
    );
}

fn add_police_suv_front_and_pushbar(set: &mut VehicleMeshSet) {
    // Recessed dark slatted radiator grille proud of rounded nose between headlights.
    add_slatted_grille(set, [0.0, 0.83, 2.065], 0.76, 0.28, 0.08, 3, false, false, 1.0);

    // Enlarged wrapped rectangular clear headlights with prominent outer amber corners.
    add_headlight_rect(set, [0.64, 0.84, 2.055], 0.40, 0.22, 0.11, 1.0, 1.0);
    add_headlight_rect(set, [-0.64, 0.84, 2.055], 0.40, 0.22, 0.11, 1.0, -1.0);

    // Heavy matte-black police push bumper / bull bar wrapping the grille.
    let upright_zy: [[f32; 2]; 6] = [
        [2.02, 0.36],
        [2.16, 0.36],
        [2.21, 0.68],
        [2.16, 1.04],
        [2.06, 1.04],
        [2.02, 0.72],
    ];
    for sx in [-1.0_f32, 1.0_f32] {
        let ux = sx * 0.40;
        add_extruded_profile_x(
            &mut set.matte,
            &upright_zy,
            ux - 0.042,
            ux + 0.042,
            0.016,
            COLOR_DARK_TRIM,
        );
    }
    add_cylinder_between(
        &mut set.matte,
        [-0.42, 0.96, 2.13],
        [0.42, 0.96, 2.13],
        0.036,
        10,
        true,
        COLOR_DARK_TRIM,
    );
    add_cylinder_between(
        &mut set.matte,
        [-0.42, 0.64, 2.16],
        [0.42, 0.64, 2.16],
        0.038,
        10,
        true,
        COLOR_DARK_TRIM,
    );
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder_between(
            &mut set.matte,
            [sx * 0.40, 0.56, 2.14],
            [sx * 0.76, 0.56, 2.06],
            0.028,
            8,
            true,
            COLOR_DARK_TRIM,
        );
    }

    // Mini red & blue flashing grille strobe lights nested inside the push bar
    // (blue on -X / viewer-left, red on +X / viewer-right matching reference).
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.84, 2.12],
        [0.54, 0.09, 0.06],
        0.018,
        1,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    add_rounded_box(
        &mut set.emissive,
        [-0.14, 0.84, 2.155],
        [0.21, 0.068, 0.045],
        0.016,
        1,
        [0.0; 3],
        COLOR_SIREN_BLUE,
    );
    add_rounded_box(
        &mut set.emissive,
        [0.14, 0.84, 2.155],
        [0.21, 0.068, 0.045],
        0.016,
        1,
        [0.0; 3],
        COLOR_SIREN_RED,
    );

    // Round black-and-chrome A-pillar spotlight mounted on the -X A-pillar (viewer-left hero side).
    let spot_mount = [-0.82, 1.24, 0.82];
    let spot_head = [-0.91, 1.36, 0.88];
    add_cylinder_between(&mut set.chrome, spot_mount, spot_head, 0.020, 6, true, COLOR_CHROME);
    add_hemisphere(
        &mut set.matte,
        spot_head,
        0.092,
        0.105,
        14,
        4,
        [-FRAC_PI_2, 0.0, 0.0],
        true,
        COLOR_DARK_TRIM,
    );
    add_torus(
        &mut set.chrome,
        [spot_head[0], spot_head[1], spot_head[2] + 0.008],
        0.092,
        0.016,
        14,
        5,
        [FRAC_PI_2, 0.0, 0.0],
        COLOR_CHROME,
    );
    add_hemisphere(
        &mut set.emissive,
        [spot_head[0], spot_head[1], spot_head[2] + 0.010],
        0.082,
        0.032,
        12,
        3,
        [FRAC_PI_2, 0.0, 0.0],
        false,
        COLOR_HEADLIGHT,
    );
}

fn add_police_suv_roof_equipment(set: &mut VehicleMeshSet) {
    // Black roof luggage/utility side rails.
    for sx in [-1.0_f32, 1.0_f32] {
        let rail_pts: [[f32; 3]; 4] = [
            [sx * 0.63, 1.84, 0.24],
            [sx * 0.63, 1.89, 0.14],
            [sx * 0.63, 1.89, -1.52],
            [sx * 0.63, 1.84, -1.64],
        ];
        add_tube_path(&mut set.matte, &rail_pts, 0.022, 6, false, true, COLOR_DARK_TRIM);
    }

    // Sculpted Police SUV Roof Lightbar:
    // Blue on -X (viewer-left), chrome/white center speaker housing, Red on +X (viewer-right).
    let lb_z = -0.02_f32;
    let lb_base_y = 1.85_f32;
    let bar_h = 0.16_f32;
    let bar_d = 0.28_f32;
    let bar_y = lb_base_y + 0.055 + bar_h * 0.5;

    for sx in [-0.42_f32, 0.42] {
        add_rounded_box(
            &mut set.matte,
            [sx, lb_base_y + 0.03, lb_z],
            [0.09, 0.08, bar_d * 0.78],
            0.018,
            1,
            [0.0; 3],
            COLOR_DARK_TRIM,
        );
    }
    add_rounded_box(
        &mut set.matte,
        [0.0, lb_base_y + 0.055, lb_z],
        [1.04, 0.036, bar_d * 0.90],
        0.014,
        1,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    add_rounded_box(
        &mut set.chrome,
        [0.0, bar_y, lb_z],
        [0.26, bar_h * 0.96, bar_d * 0.94],
        0.045,
        2,
        [0.0; 3],
        COLOR_CHROME,
    );
    add_rounded_box(
        &mut set.emissive,
        [-0.33, bar_y, lb_z],
        [0.42, bar_h, bar_d],
        0.062,
        2,
        [0.0; 3],
        COLOR_SIREN_BLUE,
    );
    add_rounded_box(
        &mut set.emissive,
        [0.33, bar_y, lb_z],
        [0.42, bar_h, bar_d],
        0.062,
        2,
        [0.0; 3],
        COLOR_SIREN_RED,
    );

    // Tall thin black radio whip antenna mounted behind the lightbar (top reaches Y ~ 2.18 m).
    add_cylinder(
        &mut set.matte,
        [0.0, 1.86, -0.96],
        0.028,
        0.036,
        0.045,
        8,
        [0.0; 3],
        true,
        true,
        COLOR_DARK_TRIM,
    );
    add_cylinder_between(
        &mut set.matte,
        [0.0, 1.88, -0.96],
        [0.0, 2.165, -1.03],
        0.0085,
        6,
        true,
        COLOR_CHASSIS_DARK,
    );
    add_sphere(
        &mut set.matte,
        [0.0, 2.167, -1.03],
        [0.015; 3],
        8,
        4,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
}

fn add_police_suv_rear_details(set: &mut VehicleMeshSet) {
    for sx in [-1.0_f32, 1.0_f32] {
        add_taillight(set, [sx * 0.78, 0.96, -2.05], 0.16, 0.34, -1.0);
    }
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.84, -2.06],
        [0.36, 0.18, 0.03],
        0.012,
        1,
        [0.0; 3],
        POLICE_WHITE,
    );
    add_cylinder(
        &mut set.chrome,
        [-0.56, 0.35, -2.09],
        0.038,
        0.038,
        0.14,
        10,
        [FRAC_PI_2, 0.0, 0.0],
        true,
        true,
        COLOR_CHROME,
    );
}

// ---------------------------------------------------------------------------
// 3. Yellow Delivery Van (target W=2.00, H=2.25, L=4.30 m)
// ---------------------------------------------------------------------------

const YV_FRONT_AXLE_Z_M: f32 = 1.18;
const YV_REAR_AXLE_Z_M: f32 = -1.26;
const YV_WHEEL_R_M: f32 = 0.38;
const YV_WHEEL_W_M: f32 = 0.26;
const YV_HALF_TRACK_M: f32 = 0.80;

/// Build the cheerful chunky sunshine-yellow commercial Delivery Van with clean raised white
/// rounded roof cap, gently sloped short nose, round headlights, recessed dark slatted grille,
/// matte grey bumpers, recessed cargo side panel framing, and compact silver mirrors.
pub fn build_yellow_delivery_van() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    add_delivery_van_wheels_and_bumpers(&mut set);
    add_delivery_van_body_and_roof(&mut set);
    add_delivery_van_greenhouse_and_interior(&mut set);
    add_delivery_van_front_and_rear(&mut set);

    set.ground_to_zero();
    set
}

fn add_delivery_van_wheels_and_bumpers(set: &mut VehicleMeshSet) {
    let van_wheel = WheelSpec {
        radius_m: YV_WHEEL_R_M,
        width_m: YV_WHEEL_W_M,
        tread: TreadStyle::Ribbed,
        whitewall: false,
        rim_color: COLOR_DARK_METAL,
        rim_is_chrome: false,
        hubcap_color: COLOR_ALUMINUM,
        hubcap_is_chrome: true,
        lug_count: 5,
    };

    add_axle_wheels(set, YV_HALF_TRACK_M, YV_FRONT_AXLE_Z_M, van_wheel, false);
    add_axle_wheels(set, YV_HALF_TRACK_M, YV_REAR_AXLE_Z_M, van_wheel, false);

    // Dark chassis floor pan & inner wheel-well backing spine underneath.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.46, -0.02],
        [1.24, 0.32, 3.84],
        0.04,
        1,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );

    // Flared yellow wheel arches & inner dark wheel wells.
    for &az in &[YV_FRONT_AXLE_Z_M, YV_REAR_AXLE_Z_M] {
        for sx in [-1.0_f32, 1.0_f32] {
            add_wheel_arch_well(
                set,
                [sx * YV_HALF_TRACK_M, YV_WHEEL_R_M, az],
                YV_WHEEL_R_M + 0.075,
                0.26,
                0.076,
                sx,
                VAN_YELLOW,
                false,
            );
        }
    }

    // Chunky matte grey wrap-around front bumper (Z front ~ +2.18) & rear bumper (Z rear ~ -2.12).
    add_matte_wrap_bumper(set, [0.0, 0.43, 2.09], 1.92, 0.19, 0.18, -0.26, VAN_BUMPER_GREY);
    add_matte_wrap_bumper(set, [0.0, 0.43, -2.04], 1.92, 0.19, 0.16, 0.24, VAN_BUMPER_GREY);
}

fn add_matte_wrap_bumper(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    width_m: f32,
    height_m: f32,
    depth_m: f32,
    wrap_z_m: f32,
    color: [f32; 4],
) {
    let bevel = (height_m.min(depth_m) * 0.36).min(0.055);
    add_rounded_box(&mut set.matte, center, [width_m, height_m, depth_m], bevel, 2, [0.0; 3], color);
    let end_len = wrap_z_m.abs();
    let end_z = center[2] + wrap_z_m * 0.5;
    let hw = width_m * 0.5;
    for sx in [-1.0_f32, 1.0_f32] {
        add_rounded_box(
            &mut set.matte,
            [center[0] + sx * (hw - depth_m * 0.42), center[1], end_z],
            [depth_m * 0.88, height_m * 0.96, end_len + depth_m * 0.48],
            bevel * 0.90,
            2,
            [0.0; 3],
            color,
        );
    }
}

fn add_delivery_van_body_and_roof(set: &mut VehicleMeshSet) {
    // 1) Short plump gently sloped rounded nose & lower cab beltline with front wheel-well cutout.
    let mut nose_zy = Vec::with_capacity(18);
    nose_zy.push([0.24, 0.42]);
    push_arch_cutout(&mut nose_zy, YV_FRONT_AXLE_Z_M, YV_WHEEL_R_M, 0.45, 0.42, 6);
    nose_zy.extend_from_slice(&[
        [2.02, 0.42],
        [2.07, 0.56],
        [2.07, 0.90],
        [2.01, 1.03],
        [1.86, 1.12],
        [1.64, 1.16],
        [1.44, 1.19],
        [0.24, 1.19],
    ]);
    add_extruded_profile_x(&mut set.paint, &nose_zy, -0.934, 0.934, 0.11, VAN_YELLOW);

    // 2) Solid rounded yellow rear cargo box with real rear wheel-well cutout.
    let mut cargo_zy = Vec::with_capacity(14);
    cargo_zy.push([-2.05, 0.42]);
    push_arch_cutout(&mut cargo_zy, YV_REAR_AXLE_Z_M, YV_WHEEL_R_M, 0.45, 0.42, 6);
    cargo_zy.extend_from_slice(&[
        [0.28, 0.42],
        [0.28, 2.04],
        [-1.98, 2.04],
        [-2.05, 1.94],
    ]);
    add_extruded_profile_x(&mut set.paint, &cargo_zy, -0.94, 0.94, 0.11, VAN_YELLOW);

    // 3) Flush, softly crowned white/off-white roof cap blended seamlessly into the yellow walls
    //    (no puffy overhanging mattress slab; top at Y = 2.24 m).
    let white_roof_zy: [[f32; 2]; 8] = [
        [-2.02, 1.98],
        [1.16, 1.98],
        [1.18, 2.08],
        [1.08, 2.19],
        [0.92, 2.24],
        [-1.84, 2.24],
        [-1.98, 2.18],
        [-2.02, 2.08],
    ];
    add_extruded_profile_x(&mut set.paint, &white_roof_zy, -0.925, 0.925, 0.11, VAN_ROOF_WHITE);

    // 4) Recessed cargo side panel framing, horizontal waist crease, sliding door seam & handles.
    for sx in [-1.0_f32, 1.0_f32] {
        // Horizontal lower beltline molding strip running from cab door to rear corner.
        add_rounded_box(
            &mut set.paint,
            [sx * 0.944, 0.93, -0.88],
            [0.020, 0.036, 2.18],
            0.008,
            1,
            [0.0; 3],
            VAN_YELLOW_SHADOW,
        );
        // Subtle recessed cargo panel border on solid yellow side flanks.
        let panel_frame: [[f32; 3]; 4] = [
            [sx * 0.941, 1.04, 0.04],
            [sx * 0.941, 1.88, 0.04],
            [sx * 0.941, 1.88, -1.84],
            [sx * 0.941, 1.04, -1.84],
        ];
        add_tube_path(&mut set.paint, &panel_frame, 0.014, 6, true, false, VAN_YELLOW_SHADOW);

        // Subtle vertical sliding-door and cab-door seam grooves.
        for &dz in &[0.28_f32, 0.14] {
            add_box(
                &mut set.paint,
                [sx * 0.942, 1.24, dz],
                [0.008, 1.48, 0.014],
                [0.0; 3],
                VAN_YELLOW_SHADOW,
            );
        }

        // Compact vertical cab & sliding cargo door handles.
        add_rounded_box(
            &mut set.matte,
            [sx * 0.955, 1.04, 0.42],
            [0.032, 0.125, 0.036],
            0.012,
            1,
            [0.0; 3],
            COLOR_DARK_TRIM,
        );
        add_rounded_box(
            &mut set.matte,
            [sx * 0.955, 1.04, 0.02],
            [0.032, 0.115, 0.036],
            0.012,
            1,
            [0.0; 3],
            COLOR_DARK_TRIM,
        );

        // Small round amber side marker lights on front fender and rear flank.
        add_cylinder(
            &mut set.emissive,
            [sx * 0.945, 0.70, 1.78],
            0.038,
            0.038,
            0.028,
            8,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_AMBER_LIGHT,
        );
        add_cylinder(
            &mut set.emissive,
            [sx * 0.945, 0.66, -1.84],
            0.038,
            0.038,
            0.028,
            8,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_AMBER_LIGHT,
        );
    }
}

fn add_delivery_van_greenhouse_and_interior(set: &mut VehicleMeshSet) {
    // Dark cab floor & cargo bulkhead behind seats.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.90, 0.88],
        [1.62, 0.14, 1.16],
        0.03,
        1,
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );
    add_box(
        &mut set.matte,
        [0.0, 1.54, 0.30],
        [1.64, 1.08, 0.05],
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );

    // Interior: compact dashboard tucked cleanly BEHIND windshield (Z front <= 1.29 < 1.46),
    // tilted steering wheel (+X driver), and two dark charcoal bucket seats.
    add_dashboard(set, [0.0, 1.18, 1.16], 1.46, 0.24, 0.16, COLOR_INTERIOR_DARK);
    add_steering_wheel(set, [0.43, 1.38, 0.98], 0.19, 0.54);
    add_seat(set, [0.44, 1.00, 0.68], 0.48, 0.0, COLOR_SEAT_CHARCOAL, true);
    add_seat(set, [-0.44, 1.00, 0.68], 0.48, 0.0, COLOR_SEAT_CHARCOAL, true);

    // Yellow upper windshield header rail & raked A-pillars.
    add_rounded_box(
        &mut set.paint,
        [0.0, 2.00, 1.12],
        [1.76, 0.12, 0.18],
        0.045,
        2,
        [0.0; 3],
        VAN_YELLOW,
    );
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.88, 1.16, 1.48],
            [sx * 0.84, 2.00, 1.14],
            0.068,
            8,
            true,
            VAN_YELLOW,
        );
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.84, 2.00, 1.14],
            [sx * 0.86, 2.00, 0.28],
            0.066,
            8,
            true,
            VAN_YELLOW,
        );

        // Tall cab side door window framed in black rubber trim.
        let side_win: [[f32; 3]; 4] = [
            [sx * 0.90, 1.20, 0.36],
            [sx * 0.86, 1.94, 0.36],
            [sx * 0.86, 1.94, 1.08],
            [sx * 0.90, 1.20, 1.38],
        ];
        add_tube_path(&mut set.matte, &side_win, 0.026, 6, true, false, COLOR_DARK_TRIM);
        add_window_pane(
            set,
            side_win[0],
            side_win[1],
            side_win[2],
            side_win[3],
            [sx, 0.06, 0.0],
            COLOR_GLASS_TINT,
        );

        // Compact vertical silver/grey van side mirror tucked neatly beside A-pillar
        // (outer X ~= +/-1.00 m -> W ~= 2.00 m).
        let m_base = [sx * 0.89, 1.26, 1.28];
        let m_head = [sx * 0.97, 1.38, 1.26];
        add_cylinder_between(&mut set.matte, m_base, m_head, 0.016, 6, true, COLOR_DARK_TRIM);
        add_rounded_box(
            &mut set.paint,
            m_head,
            [0.064, 0.24, 0.11],
            0.024,
            2,
            [0.0; 3],
            VAN_MIRROR_SILVER,
        );
        add_box(
            &mut set.chrome,
            [m_head[0], m_head[1], m_head[2] - 0.052],
            [0.048, 0.20, 0.012],
            [0.0; 3],
            COLOR_CHROME,
        );
    }

    // Large slightly raked front windshield + black rubber gasket + twin wipers.
    let ws: [[f32; 3]; 4] = [
        [0.82, 1.20, 1.46],
        [0.78, 1.95, 1.15],
        [-0.78, 1.95, 1.15],
        [-0.82, 1.20, 1.46],
    ];
    add_tube_path(&mut set.matte, &ws, 0.028, 6, true, false, COLOR_DARK_TRIM);
    add_window_pane(set, ws[0], ws[1], ws[2], ws[3], [0.0, 0.38, 0.92], COLOR_GLASS_TINT);
    add_wiper(set, [0.42, 1.22, 1.47], 0.42, 0.38, 0.80);
    add_wiper(set, [-0.14, 1.22, 1.47], 0.42, 0.38, 0.80);
}

fn add_delivery_van_front_and_rear(set: &mut VehicleMeshSet) {
    // Front face: recessed dark horizontal-slatted grille, chunky round chrome-bezeled headlights,
    // and clearly visible round amber markers sitting cleanly proud of the Z = 2.07 rounded nose.
    add_slatted_grille(set, [0.0, 0.77, 2.075], 0.76, 0.34, 0.08, 4, false, false, 1.0);
    for sx in [-1.0_f32, 1.0_f32] {
        add_headlight_round(set, [sx * 0.67, 0.84, 2.088], 0.145, 1.0);
        add_turn_signal(set, [sx * 0.69, 0.59, 2.088], 0.052, 1.0);
    }

    // Rear face: split double-door vertical seam, door handle, license plate, vertical taillights.
    add_box(
        &mut set.paint,
        [0.0, 1.26, -2.055],
        [0.020, 1.50, 0.016],
        [0.0; 3],
        VAN_YELLOW_SHADOW,
    );
    for sx in [-1.0_f32, 1.0_f32] {
        add_taillight(set, [sx * 0.78, 0.96, -2.04], 0.14, 0.36, -1.0);
        add_turn_signal(set, [sx * 0.78, 0.72, -2.05], 0.040, -1.0);
    }
    add_rounded_box(
        &mut set.matte,
        [0.10, 1.04, -2.065],
        [0.036, 0.13, 0.032],
        0.012,
        1,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.72, -2.06],
        [0.34, 0.16, 0.025],
        0.010,
        1,
        [0.0; 3],
        VAN_ROOF_WHITE,
    );
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (geometry validity, CW winding, ground contact, scale)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::MeshBuffer;

    fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    fn assert_valid_buffer(buf: &MeshBuffer, label: &str) {
        assert!(!buf.is_empty(), "{label}: buffer is empty");
        assert_eq!(buf.indices.len() % 3, 0, "{label}: indices not multiple of 3");
        assert_eq!(buf.positions.len(), buf.normals.len(), "{label}: normals mismatch");
        assert_eq!(buf.positions.len(), buf.uvs.len(), "{label}: uvs mismatch");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{label}: colors mismatch");

        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite pos at {i}: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            let l = dot3(*n, *n).sqrt();
            assert!(
                n[0].is_finite() && n[1].is_finite() && n[2].is_finite() && (l - 1.0).abs() < 1e-3,
                "{label}: invalid normal at {i}: {n:?} (len={l})"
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
            let face = cross3(sub3(p1, p0), sub3(p2, p0));
            let avg_n = [
                buf.normals[i0][0] + buf.normals[i1][0] + buf.normals[i2][0],
                buf.normals[i0][1] + buf.normals[i1][1] + buf.normals[i2][1],
                buf.normals[i0][2] + buf.normals[i1][2] + buf.normals[i2][2],
            ];
            let d = dot3(face, avg_n);
            assert!(
                d < -1e-7,
                "{label}: triangle {tri:?} is not Godot CW front-facing (dot={d})"
            );
        }
    }

    fn assert_vehicle_spec(
        set: &VehicleMeshSet,
        name: &str,
        target_whl_m: [f32; 3],
        tol_whl_m: [f32; 3],
    ) {
        let channels = ["paint", "chrome", "matte", "glass", "emissive"];
        for (buf, ch) in set.buffers().iter().zip(channels) {
            assert_valid_buffer(buf, &format!("{name}.{ch}"));
        }

        let (min, max) = set.aabb().expect("vehicle AABB must exist");
        assert!(
            min[1].abs() < 1e-4,
            "{name}: expected grounded min_y ~= 0.0, got {}",
            min[1]
        );
        let dims = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        for axis in 0..3 {
            let err = (dims[axis] - target_whl_m[axis]).abs();
            assert!(
                err <= tol_whl_m[axis],
                "{name}: axis {axis} dim {:.3} m outside target {:.3} +/- {:.3} m (min={min:?}, max={max:?})",
                dims[axis],
                target_whl_m[axis],
                tol_whl_m[axis]
            );
        }
        assert!(
            set.total_triangle_count() >= 1500,
            "{name}: expected rich stylized geometry, got {} tris",
            set.total_triangle_count()
        );
    }

    #[test]
    fn fire_truck_is_valid_grounded_and_scaled() {
        let set = build_fire_truck();
        assert_vehicle_spec(&set, "fire_truck", [2.35, 3.10, 5.60], [0.20, 0.15, 0.20]);
    }

    #[test]
    fn police_suv_is_valid_grounded_and_scaled() {
        let set = build_police_suv();
        assert_vehicle_spec(&set, "police_suv", [2.02, 2.18, 4.35], [0.16, 0.12, 0.18]);
    }

    #[test]
    fn yellow_delivery_van_is_valid_grounded_and_scaled() {
        let set = build_yellow_delivery_van();
        assert_vehicle_spec(&set, "yellow_delivery_van", [2.00, 2.25, 4.30], [0.15, 0.12, 0.18]);
    }
}
