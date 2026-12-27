//! Pure-Rust sculpted 3D mesh builders for Frizzy Foe's 3 retro/leisure utility vehicles:
//!
//! 1. [`build_red_vintage_pickup`] — 1950s chunky tomato-red stake-bed farm pickup with flared
//!    pontoon fenders, running boards, horizontal-slat chrome grille, and honey-oak stake rails.
//! 2. [`build_camper_van`] — 1960s two-tone coral & vanilla-cream VW Type-2 surfer camper bus
//!    with deep cream V-nose chevron, 3 side window bays, rear louver vents, chrome roof rack,
//!    and a retro-striped finned rooftop surfboard tied down with leather straps.
//! 3. [`build_golf_cart`] — Modern-retro pastel sky-blue open-air golf cart with dark-bezel
//!    rectangular headlights, 4 roof struts, overhanging white canopy, two-tone contoured seats,
//!    knobby off-road tires, and a hollow grey rear utility cargo basket.
//!
//! # Invariants
//! - Pure Rust (zero Godot engine dependencies); testable directly under `cargo test`.
//! - Coordinates: `+Z` forward, `+Y` up (`Y = 0.0` ground plane via `.ground_to_zero()`),
//!   `+X` vehicle left (LHD driver side).
//! - All geometry delegates to [`super::primitives`] which guarantees unit outward normals and
//!   Godot clockwise (CW) front-face winding.

use super::primitives::{
    COLOR_ALUMINUM, COLOR_AMBER_LIGHT, COLOR_CHASSIS_DARK, COLOR_CHROME, COLOR_DARK_METAL,
    COLOR_DARK_TRIM, COLOR_GLASS_TINT, COLOR_HEADLIGHT, COLOR_INTERIOR_DARK, COLOR_SEAT_CHARCOAL,
    COLOR_SEAT_CREAM, COLOR_SEAT_TAN, MirrorStyle, TreadStyle, VehicleMeshSet, WheelSpec,
    add_axle_wheels, add_bench_seat, add_box, add_bumper, add_capsule_between, add_cylinder,
    add_cylinder_between, add_dashboard, add_door_handle, add_extruded_profile_x,
    add_extruded_profile_z, add_headlight_round, add_lofted_colored, add_lofted_sections,
    add_roof_rack, add_rounded_box, add_seat, add_side_mirror, add_sphere, add_steering_wheel,
    add_taillight, add_torus, add_tube_path, add_turn_signal, add_window_pane, add_wiper,
    rounded_rect_2d,
};
use crate::world::mesh_batch::MeshBuffer;
use std::f32::consts::{FRAC_PI_2, PI};

// ---------------------------------------------------------------------------
// Vehicle-specific palette constants
// ---------------------------------------------------------------------------

const COLOR_PICKUP_RED: [f32; 4] = [0.85, 0.24, 0.18, 1.0];
const COLOR_PICKUP_RED_DARK: [f32; 4] = [0.68, 0.17, 0.13, 1.0];
const COLOR_WOOD_OAK: [f32; 4] = [0.72, 0.50, 0.26, 1.0];
const COLOR_WOOD_OAK_DARK: [f32; 4] = [0.58, 0.38, 0.19, 1.0];

const COLOR_CAMPER_CREAM: [f32; 4] = [0.96, 0.94, 0.87, 1.0];
const COLOR_CAMPER_CORAL: [f32; 4] = [0.92, 0.52, 0.41, 1.0];
const COLOR_CAMPER_CORAL_DARK: [f32; 4] = [0.74, 0.38, 0.29, 1.0];
const COLOR_SURF_TURQUOISE: [f32; 4] = [0.22, 0.78, 0.78, 1.0];
const COLOR_SURF_YELLOW: [f32; 4] = [0.99, 0.80, 0.24, 1.0];
const COLOR_SURF_CREAM: [f32; 4] = [0.98, 0.96, 0.88, 1.0];
const COLOR_SURF_CORAL: [f32; 4] = [0.96, 0.44, 0.30, 1.0];
const COLOR_STRAP_LEATHER: [f32; 4] = [0.54, 0.33, 0.18, 1.0];

const COLOR_GOLF_BLUE: [f32; 4] = [0.64, 0.80, 0.90, 1.0];
const COLOR_GOLF_WHITE: [f32; 4] = [0.97, 0.97, 0.96, 1.0];
const COLOR_GOLF_STRUT: [f32; 4] = [0.88, 0.90, 0.92, 1.0];
const COLOR_GOLF_BASKET: [f32; 4] = [0.66, 0.68, 0.70, 1.0];
const COLOR_GOLF_BASKET_INNER: [f32; 4] = [0.54, 0.56, 0.59, 1.0];

// ---------------------------------------------------------------------------
// 1. Red Vintage Stake-Bed Pickup Truck  (target [W=1.95, H=2.00, L=4.30] m)
// ---------------------------------------------------------------------------

const PICKUP_WHEEL_RADIUS_M: f32 = 0.41;
const PICKUP_WHEEL_WIDTH_M: f32 = 0.28;
const PICKUP_HALF_TRACK_M: f32 = 0.77;
const PICKUP_FRONT_AXLE_Z_M: f32 = 1.30;
const PICKUP_REAR_AXLE_Z_M: f32 = -1.24;

/// Build the stylized 1950s warm vintage tomato-red stake-bed pickup truck, grounded at `Y = 0.0`.
pub fn build_red_vintage_pickup() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    add_pickup_chassis_and_wheels(&mut set);
    add_pickup_hood_and_face(&mut set);
    add_pickup_flared_fenders(&mut set);
    add_pickup_cab_and_interior(&mut set);
    add_pickup_stake_bed(&mut set);

    set.ground_to_zero();
    set
}

fn add_pickup_chassis_and_wheels(set: &mut VehicleMeshSet) {
    let wheel_spec = WheelSpec {
        hubcap_color: COLOR_CHROME,
        hubcap_is_chrome: true,
        ..WheelSpec::knobby(
            PICKUP_WHEEL_RADIUS_M,
            PICKUP_WHEEL_WIDTH_M,
            COLOR_ALUMINUM,
            true,
        )
    };
    add_axle_wheels(set, PICKUP_HALF_TRACK_M, PICKUP_FRONT_AXLE_Z_M, wheel_spec, false);
    add_axle_wheels(set, PICKUP_HALF_TRACK_M, PICKUP_REAR_AXLE_Z_M, wheel_spec, false);

    // Ladder-frame steel chassis rails & axles tucked cleanly beneath body.
    for sx in [-0.46_f32, 0.46] {
        add_box(
            &mut set.matte,
            [sx, 0.44, 0.0],
            [0.12, 0.12, 3.86],
            [0.0; 3],
            COLOR_CHASSIS_DARK,
        );
    }
    for axle_z in [PICKUP_FRONT_AXLE_Z_M, PICKUP_REAR_AXLE_Z_M] {
        add_cylinder(
            &mut set.matte,
            [0.0, PICKUP_WHEEL_RADIUS_M, axle_z],
            0.055,
            0.055,
            PICKUP_HALF_TRACK_M * 1.9,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_CHASSIS_DARK,
        );
    }
    // Rear differential housing + exhaust tailpipe.
    add_sphere(
        &mut set.matte,
        [0.0, PICKUP_WHEEL_RADIUS_M, PICKUP_REAR_AXLE_Z_M],
        [0.14, 0.13, 0.14],
        10,
        6,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    add_cylinder(
        &mut set.chrome,
        [-0.48, 0.36, -1.96],
        0.036,
        0.036,
        0.26,
        10,
        [FRAC_PI_2, 0.0, 0.0],
        true,
        true,
        COLOR_ALUMINUM,
    );

    // Dark matte running boards connecting front and rear flared fenders along both sides.
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [side * 0.82, 0.42, -0.04],
            [0.24, 0.068, 1.34],
            0.022,
            2,
            [0.0; 3],
            COLOR_DARK_TRIM,
        );
        // Subtle anti-slip longitudinal tread ribs on running board top.
        for dx in [-0.045_f32, 0.045] {
            add_box(
                &mut set.matte,
                [side * 0.82 + dx, 0.456, -0.04],
                [0.022, 0.010, 1.24],
                [0.0; 3],
                COLOR_CHASSIS_DARK,
            );
        }
    }

    // Chunky chrome front & rear bumpers.
    add_bumper(
        set,
        [0.0, 0.46, 2.08],
        1.82,
        0.14,
        0.13,
        -0.22,
        false,
        true,
        COLOR_CHROME,
    );
    add_bumper(
        set,
        [0.0, 0.48, -2.08],
        1.68,
        0.13,
        0.11,
        0.16,
        false,
        true,
        COLOR_CHROME,
    );
}

fn add_pickup_hood_and_face(set: &mut VehicleMeshSet) {
    // Plump 1950s clamshell hood lofted with arched convex top crown smoothly tapering to nose.
    let h0 = arched_roof_ring_xy(0.50, 0.56, 0.20, 0.54, 1.38);
    let h1 = arched_roof_ring_xy(0.50, 0.55, 0.19, 0.90, 1.34);
    let h2 = arched_roof_ring_xy(0.50, 0.53, 0.17, 1.30, 1.28);
    let h3 = arched_roof_ring_xy(0.50, 0.50, 0.15, 1.62, 1.22);
    let h4 = arched_roof_ring_xy(0.51, 0.45, 0.12, 1.82, 1.14);
    let h5 = arched_roof_ring_xy(0.53, 0.39, 0.09, 1.93, 1.04);
    let h6 = arched_roof_ring_xy(0.56, 0.32, 0.06, 1.99, 0.90);
    add_lofted_sections(
        &mut set.paint,
        &[&h0, &h1, &h2, &h3, &h4, &h5, &h6],
        true,
        COLOR_PICKUP_RED,
    );

    // Subtle tapered center hood ridge & slender chrome spear running along the curved crown.
    let hood_spear: [[f32; 3]; 5] = [
        [0.0, 1.258, 0.62],
        [0.0, 1.236, 0.98],
        [0.0, 1.196, 1.34],
        [0.0, 1.148, 1.66],
        [0.0, 1.088, 1.84],
    ];
    add_tube_path(&mut set.chrome, &hood_spear, 0.014, 8, false, true, COLOR_CHROME);

    // Winged chrome hood emblem perched cleanly above the front grille.
    add_rounded_box(
        &mut set.chrome,
        [0.0, 1.03, 1.935],
        [0.34, 0.052, 0.06],
        0.020,
        2,
        [0.0; 3],
        COLOR_CHROME,
    );
    add_rounded_box(
        &mut set.chrome,
        [0.0, 1.06, 1.935],
        [0.14, 0.060, 0.072],
        0.024,
        2,
        [0.0; 3],
        COLOR_CHROME,
    );

    // Wide horizontal-slat chrome trapezoid grille inside recessed dark opening.
    add_pickup_trapezoid_grille(set, [0.0, 0.74, 1.96], 0.84, 0.38, 0.08);
}

/// Custom 1950s rounded-trapezoid horizontal-slat chrome pickup grille.
fn add_pickup_trapezoid_grille(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    bottom_w_m: f32,
    height_m: f32,
    depth_m: f32,
) {
    let top_w_m = bottom_w_m * 0.82;
    let hb = bottom_w_m * 0.5;
    let ht = top_w_m * 0.5;
    let hh = height_m * 0.5;
    let cy = center[1];
    let fz = center[2] + depth_m * 0.25;

    // Rounded trapezoid perimeter loop in XY plane.
    let ring: [[f32; 3]; 12] = [
        [-hb * 0.86, cy - hh, fz],
        [hb * 0.86, cy - hh, fz],
        [hb, cy - hh * 0.62, fz],
        [hb * 0.96, cy - hh * 0.10, fz],
        [ht * 1.02, cy + hh * 0.55, fz],
        [ht * 0.82, cy + hh, fz],
        [0.0, cy + hh * 1.04, fz],
        [-ht * 0.82, cy + hh, fz],
        [-ht * 1.02, cy + hh * 0.55, fz],
        [-hb * 0.96, cy - hh * 0.10, fz],
        [-hb, cy - hh * 0.62, fz],
        [-hb * 0.94, cy - hh * 0.92, fz],
    ];
    add_tube_path(&mut set.chrome, &ring, 0.028, 8, true, false, COLOR_CHROME);

    // Dark recessed radiator cavity backing.
    let back_xy: [[f32; 2]; 6] = [
        [-hb * 0.92, cy - hh * 0.92],
        [hb * 0.92, cy - hh * 0.92],
        [hb * 0.96, cy - hh * 0.12],
        [ht * 0.92, cy + hh * 0.92],
        [-ht * 0.92, cy + hh * 0.92],
        [-hb * 0.96, cy - hh * 0.12],
    ];
    add_extruded_profile_z(
        &mut set.matte,
        &back_xy,
        center[2] - depth_m * 0.65,
        center[2] + depth_m * 0.08,
        0.015,
        COLOR_CHASSIS_DARK,
    );

    // 4 chunky horizontal rounded chrome slats tapering gently with the trapezoid height.
    const SLAT_COUNT: usize = 4;
    for i in 0..SLAT_COUNT {
        let frac = (i as f32 + 0.5) / SLAT_COUNT as f32;
        let y = cy - hh * 0.72 + frac * (height_m * 0.74);
        let w = bottom_w_m * (0.90 - frac * 0.14);
        add_rounded_box(
            &mut set.chrome,
            [center[0], y, center[2] + depth_m * 0.24],
            [w, 0.032, depth_m * 0.56],
            0.014,
            1,
            [0.0; 3],
            COLOR_CHROME,
        );
    }
}

fn add_pickup_flared_fenders(set: &mut VehicleMeshSet) {
    // Smooth high-resolution curved pontoon fender contours in (Z, Y) around wheel centers.
    let front_profile = build_arched_fender_profile(
        &[
            [1.90, 0.50],
            [1.95, 0.64],
            [1.96, 0.78],
            [1.94, 0.90],
            [1.87, 0.99],
            [1.76, 1.05],
            [1.60, 1.08],
            [1.42, 1.09],
            [1.24, 1.08],
            [1.06, 1.05],
            [0.90, 0.99],
            [0.77, 0.90],
            [0.67, 0.77],
            [0.61, 0.61],
            [0.58, 0.44],
        ],
        PICKUP_FRONT_AXLE_Z_M,
        PICKUP_WHEEL_RADIUS_M,
        0.48,
    );
    let rear_profile = build_arched_fender_profile(
        &[
            [-0.68, 0.44],
            [-0.71, 0.62],
            [-0.78, 0.78],
            [-0.88, 0.91],
            [-1.02, 0.99],
            [-1.16, 1.03],
            [-1.32, 1.03],
            [-1.48, 0.99],
            [-1.62, 0.90],
            [-1.72, 0.77],
            [-1.78, 0.62],
            [-1.80, 0.48],
        ],
        PICKUP_REAR_AXLE_Z_M,
        PICKUP_WHEEL_RADIUS_M,
        0.48,
    );

    for side in [-1.0_f32, 1.0] {
        // Plump smoothly beveled flared front fender (protruding out to ±0.95 m).
        let (fx0, fx1) = if side > 0.0 { (0.44, 0.95) } else { (-0.95, -0.44) };
        add_extruded_profile_x(&mut set.paint, &front_profile, fx0, fx1, 0.115, COLOR_PICKUP_RED);

        // Rounded headlight pod integrated into the front face of each front fender.
        add_cylinder(
            &mut set.paint,
            [side * 0.72, 0.86, 1.84],
            0.165,
            0.185,
            0.22,
            14,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            COLOR_PICKUP_RED,
        );
        add_headlight_round(set, [side * 0.72, 0.86, 1.94], 0.135, 1.0);
        add_turn_signal(set, [side * 0.71, 0.64, 1.95], 0.046, 1.0);

        // Sculpted dark inner fender arch trim framing the front tire.
        add_fender_arch_lip(
            &mut set.matte,
            [side * 0.89, PICKUP_WHEEL_RADIUS_M, PICKUP_FRONT_AXLE_Z_M],
            0.475,
            0.022,
            COLOR_DARK_TRIM,
        );

        // Plump smoothly beveled flared rear fender flanking the steel pickup bed.
        let (rx0, rx1) = if side > 0.0 { (0.64, 0.95) } else { (-0.95, -0.64) };
        add_extruded_profile_x(&mut set.paint, &rear_profile, rx0, rx1, 0.095, COLOR_PICKUP_RED);

        add_fender_arch_lip(
            &mut set.matte,
            [side * 0.89, PICKUP_WHEEL_RADIUS_M, PICKUP_REAR_AXLE_Z_M],
            0.475,
            0.022,
            COLOR_DARK_TRIM,
        );
    }
}

fn add_pickup_cab_and_interior(set: &mut VehicleMeshSet) {
    // Lower cab floor, firewall, rear cab lower bulkhead, and sculpted side doors.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.56, 0.08],
        [1.40, 0.12, 1.04],
        0.03,
        1,
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.82, 0.56],
        [1.48, 0.66, 0.12],
        0.04,
        2,
        [0.0; 3],
        COLOR_PICKUP_RED,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.84, -0.40],
        [1.50, 0.68, 0.12],
        0.045,
        2,
        [0.0; 3],
        COLOR_PICKUP_RED,
    );
    // Left & right sculpted red cab door lower panels.
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.paint,
            [side * 0.70, 0.82, 0.08],
            [0.12, 0.68, 1.06],
            0.045,
            2,
            [0.0; 3],
            COLOR_PICKUP_RED,
        );
        // Subtle chrome door handle and round chrome side mirror.
        add_door_handle(set, [side * 0.76, 1.01, -0.20], side, true);
        add_side_mirror(set, [side * 0.75, 1.24, 0.44], side, MirrorStyle::RoundChrome);
    }

    // Cab interior visible through clear glass: tan bench seat, dark dashboard, steering wheel.
    add_bench_seat(set, [0.0, 0.62, -0.14], 1.22, COLOR_SEAT_TAN, 0.52);
    add_dashboard(set, [0.0, 1.02, 0.42], 1.28, 0.28, 0.20, COLOR_INTERIOR_DARK);
    add_steering_wheel(set, [0.34, 1.13, 0.22], 0.18, 0.52);

    // Upper cab pillars (rounded A-pillars & chunky rear B-pillars).
    for side in [-1.0_f32, 1.0] {
        add_capsule_between(
            &mut set.paint,
            [side * 0.69, 1.14, 0.54],
            [side * 0.60, 1.84, 0.34],
            0.052,
            8,
            3,
            COLOR_PICKUP_RED,
        );
        add_capsule_between(
            &mut set.paint,
            [side * 0.70, 1.14, -0.38],
            [side * 0.61, 1.84, -0.36],
            0.068,
            8,
            3,
            COLOR_PICKUP_RED,
        );
        // Rear cab upper corner cheek flanking rear cab window.
        add_rounded_box(
            &mut set.paint,
            [side * 0.54, 1.48, -0.39],
            [0.24, 0.68, 0.12],
            0.045,
            2,
            [0.0; 3],
            COLOR_PICKUP_RED,
        );
    }

    // Plump smoothly domed 1950s rounded red cab roof cap (peaking cleanly at Y = 2.00 m).
    let rf0 = arched_roof_ring_xy(1.80, 0.035, 0.055, -0.43, 1.12);
    let rf1 = arched_roof_ring_xy(1.79, 0.070, 0.105, -0.35, 1.28);
    let rf2 = arched_roof_ring_xy(1.79, 0.085, 0.125, -0.18, 1.32);
    let rf3 = arched_roof_ring_xy(1.79, 0.085, 0.125, 0.04, 1.31);
    let rf4 = arched_roof_ring_xy(1.79, 0.075, 0.105, 0.22, 1.27);
    let rf5 = arched_roof_ring_xy(1.79, 0.055, 0.070, 0.34, 1.19);
    let rf6 = arched_roof_ring_xy(1.80, 0.030, 0.040, 0.39, 1.06);
    add_lofted_sections(
        &mut set.paint,
        &[&rf0, &rf1, &rf2, &rf3, &rf4, &rf5, &rf6],
        true,
        COLOR_PICKUP_RED,
    );

    // Front windshield glass + rubber gasket frame + twin wipers.
    let ws_bl = [0.64, 1.16, 0.54];
    let ws_tl = [0.56, 1.80, 0.36];
    let ws_tr = [-0.56, 1.80, 0.36];
    let ws_br = [-0.64, 1.16, 0.54];
    add_window_pane(set, ws_bl, ws_tl, ws_tr, ws_br, [0.0, 0.3, 1.0], COLOR_GLASS_TINT);
    add_tube_path(
        &mut set.matte,
        &[ws_bl, ws_tl, ws_tr, ws_br],
        0.020,
        6,
        true,
        false,
        COLOR_DARK_TRIM,
    );
    add_wiper(set, [0.22, 1.17, 0.56], 0.34, 0.28, 0.72);
    add_wiper(set, [-0.18, 1.17, 0.56], 0.34, 0.28, 0.72);

    // Left & right cab door side windows + dark frames.
    for side in [-1.0_f32, 1.0] {
        let p_bl = [side * 0.69, 1.16, 0.46];
        let p_tl = [side * 0.61, 1.79, 0.28];
        let p_tr = [side * 0.62, 1.79, -0.30];
        let p_br = [side * 0.70, 1.16, -0.32];
        add_window_pane(set, p_bl, p_tl, p_tr, p_br, [side, 0.12, 0.0], COLOR_GLASS_TINT);
        add_tube_path(
            &mut set.matte,
            &[p_bl, p_tl, p_tr, p_br],
            0.018,
            6,
            true,
            false,
            COLOR_DARK_TRIM,
        );
    }

    // Rear cab window + dark frame.
    let rw_bl = [0.42, 1.24, -0.41];
    let rw_tl = [0.40, 1.72, -0.40];
    let rw_tr = [-0.40, 1.72, -0.40];
    let rw_br = [-0.42, 1.24, -0.41];
    add_window_pane(set, rw_bl, rw_tl, rw_tr, rw_br, [0.0, 0.05, -1.0], COLOR_GLASS_TINT);
    add_tube_path(
        &mut set.matte,
        &[rw_bl, rw_tl, rw_tr, rw_br],
        0.018,
        6,
        true,
        false,
        COLOR_DARK_TRIM,
    );
}

fn add_pickup_stake_bed(set: &mut VehicleMeshSet) {
    // Open steel truck bed shell (Z = -2.00..-0.48, X = ±0.74, Y = 0.56..1.14).
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.58, -1.24],
        [1.46, 0.10, 1.50],
        0.025,
        1,
        [0.0; 3],
        COLOR_PICKUP_RED_DARK,
    );

    // Warm honey-oak wooden plank bed floor.
    const PLANK_COUNT: usize = 7;
    for i in 0..PLANK_COUNT {
        let t = (i as f32 + 0.5) / PLANK_COUNT as f32 - 0.5;
        let col = if i % 2 == 0 {
            COLOR_WOOD_OAK
        } else {
            COLOR_WOOD_OAK_DARK
        };
        add_rounded_box(
            &mut set.matte,
            [t * 1.26, 0.648, -1.24],
            [0.165, 0.036, 1.40],
            0.008,
            1,
            [0.0; 3],
            col,
        );
    }

    // Left & right red painted steel bed sidewalls + rolled top lip rails.
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.paint,
            [side * 0.70, 0.86, -1.24],
            [0.09, 0.56, 1.52],
            0.032,
            2,
            [0.0; 3],
            COLOR_PICKUP_RED,
        );
        add_capsule_between(
            &mut set.paint,
            [side * 0.71, 1.14, -1.98],
            [side * 0.71, 1.14, -0.50],
            0.036,
            8,
            2,
            COLOR_PICKUP_RED,
        );
    }
    // Front bed bulkhead & rear red tailgate with embossed rib + chrome latches.
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.86, -0.52],
        [1.44, 0.56, 0.08],
        0.025,
        1,
        [0.0; 3],
        COLOR_PICKUP_RED,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.86, -1.96],
        [1.44, 0.56, 0.085],
        0.030,
        2,
        [0.0; 3],
        COLOR_PICKUP_RED,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.88, -2.00],
        [1.06, 0.24, 0.035],
        0.014,
        1,
        [0.0; 3],
        COLOR_PICKUP_RED_DARK,
    );
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.chrome,
            [side * 0.64, 1.06, -2.01],
            [0.05, 0.08, 0.035],
            0.012,
            1,
            [0.0; 3],
            COLOR_CHROME,
        );
        add_taillight(set, [side * 0.62, 0.78, -2.00], 0.15, 0.10, -1.0);
    }

    // Signature warm honey-oak wooden slatted stake rails standing above the red bed walls!
    let stake_zs = [-0.60_f32, -1.24, -1.88];
    for side in [-1.0_f32, 1.0] {
        for &sz in &stake_zs {
            add_rounded_box(
                &mut set.matte,
                [side * 0.695, 1.35, sz],
                [0.056, 0.48, 0.058],
                0.012,
                1,
                [0.0; 3],
                COLOR_WOOD_OAK_DARK,
            );
        }
        // Two horizontal wooden side slats per side.
        for slat_y in [1.28_f32, 1.48] {
            add_rounded_box(
                &mut set.matte,
                [side * 0.73, slat_y, -1.24],
                [0.036, 0.108, 1.44],
                0.012,
                1,
                [0.0; 3],
                COLOR_WOOD_OAK,
            );
            // Tiny dark carriage bolts fastening slats to each stake.
            for &sz in &stake_zs {
                add_box(
                    &mut set.matte,
                    [side * 0.752, slat_y, sz],
                    [0.012, 0.022, 0.022],
                    [0.0; 3],
                    COLOR_DARK_TRIM,
                );
            }
        }
    }
    // Front & rear horizontal wooden stake rails completing the open wooden cage.
    for slat_y in [1.28_f32, 1.48] {
        add_rounded_box(
            &mut set.matte,
            [0.0, slat_y, -0.56],
            [1.46, 0.105, 0.036],
            0.012,
            1,
            [0.0; 3],
            COLOR_WOOD_OAK,
        );
        add_rounded_box(
            &mut set.matte,
            [0.0, slat_y, -1.92],
            [1.46, 0.105, 0.036],
            0.012,
            1,
            [0.0; 3],
            COLOR_WOOD_OAK,
        );
    }
}

// ---------------------------------------------------------------------------
// 2. Coral & Cream VW Camper Van with Surfboard (target [W=1.90, H=2.55, L=4.15] m)
// ---------------------------------------------------------------------------

const CAMPER_WHEEL_RADIUS_M: f32 = 0.36;
const CAMPER_WHEEL_WIDTH_M: f32 = 0.24;
const CAMPER_HALF_TRACK_M: f32 = 0.77;
const CAMPER_FRONT_AXLE_Z_M: f32 = 1.22;
const CAMPER_REAR_AXLE_Z_M: f32 = -1.16;

/// Build the iconic 1960s two-tone coral & vanilla-cream VW Type-2 surfer camper bus with
/// cream V-nose chevron, 3 side window bays, rear intake louvers, and rooftop striped surfboard.
pub fn build_camper_van() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    add_camper_chassis_and_wheels(&mut set);
    add_camper_lower_body_and_vnose(&mut set);
    add_camper_upper_greenhouse_and_interior(&mut set);
    add_camper_roof_rack_and_surfboard(&mut set);

    set.ground_to_zero();
    set
}

fn add_camper_chassis_and_wheels(set: &mut VehicleMeshSet) {
    let wheel_spec = WheelSpec {
        radius_m: CAMPER_WHEEL_RADIUS_M,
        width_m: CAMPER_WHEEL_WIDTH_M,
        tread: TreadStyle::Ribbed,
        whitewall: true,
        rim_color: COLOR_CAMPER_CREAM,
        rim_is_chrome: false,
        hubcap_color: COLOR_CHROME,
        hubcap_is_chrome: true,
        lug_count: 0,
    };
    add_axle_wheels(set, CAMPER_HALF_TRACK_M, CAMPER_FRONT_AXLE_Z_M, wheel_spec, false);
    add_axle_wheels(set, CAMPER_HALF_TRACK_M, CAMPER_REAR_AXLE_Z_M, wheel_spec, false);

    // Dark recessed underbody pan tucked neatly inside wheel track.
    add_box(
        &mut set.matte,
        [0.0, 0.38, 0.0],
        [1.16, 0.14, 3.68],
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    for axle_z in [CAMPER_FRONT_AXLE_Z_M, CAMPER_REAR_AXLE_Z_M] {
        add_cylinder(
            &mut set.matte,
            [0.0, CAMPER_WHEEL_RADIUS_M, axle_z],
            0.045,
            0.045,
            CAMPER_HALF_TRACK_M * 1.88,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_CHASSIS_DARK,
        );
    }

    // Chunky cream-painted front & rear bumpers with retro vertical overriders.
    add_bumper(
        set,
        [0.0, 0.39, 1.99],
        1.82,
        0.14,
        0.11,
        -0.22,
        true,
        false,
        COLOR_CAMPER_CREAM,
    );
    add_bumper(
        set,
        [0.0, 0.39, -1.99],
        1.82,
        0.14,
        0.11,
        0.22,
        true,
        false,
        COLOR_CAMPER_CREAM,
    );
}

fn add_camper_lower_body_and_vnose(set: &mut VehicleMeshSet) {
    // Inner structural lower tub (inside wheel wells so tires never clip).
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.76, 0.0],
        [1.24, 0.78, 3.84],
        0.08,
        2,
        [0.0; 3],
        COLOR_CAMPER_CORAL,
    );

    // Sculpted left & right pastel coral lower side flanks with crisp twin wheel-arch cutouts.
    let side_profile = build_dual_arch_side_profile(
        -1.94,
        1.94,
        0.34,
        1.16,
        CAMPER_FRONT_AXLE_Z_M,
        CAMPER_REAR_AXLE_Z_M,
        CAMPER_WHEEL_RADIUS_M,
        0.42,
    );
    for side in [-1.0_f32, 1.0] {
        let (x0, x1) = if side > 0.0 { (0.60, 0.90) } else { (-0.90, -0.60) };
        add_extruded_profile_x(&mut set.paint, &side_profile, x0, x1, 0.060, COLOR_CAMPER_CORAL);

        // Subtle coral fender lip flares framing front & rear wheel arches.
        for axle_z in [CAMPER_FRONT_AXLE_Z_M, CAMPER_REAR_AXLE_Z_M] {
            add_fender_arch_lip(
                &mut set.paint,
                [side * 0.885, CAMPER_WHEEL_RADIUS_M, axle_z],
                0.42,
                0.028,
                COLOR_CAMPER_CORAL,
            );
        }

        // Rear lower engine air-intake horizontal louver vents behind rear wheel.
        for row in 0..6 {
            let vy = 0.76 + row as f32 * 0.048;
            add_rounded_box(
                &mut set.matte,
                [side * 0.895, vy, -1.56],
                [0.024, 0.016, 0.34],
                0.006,
                1,
                [0.0; 3],
                COLOR_CAMPER_CORAL_DARK,
            );
        }

        // Chrome door handles (front cab door & middle passenger door).
        add_door_handle(set, [side * 0.89, 1.03, 0.70], side, true);
        add_door_handle(set, [side * 0.89, 1.03, 0.22], side, true);
    }

    // Smoothly rounded coral front & rear lower nose/tail caps.
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.76, 1.78],
        [1.78, 0.80, 0.38],
        0.13,
        2,
        [0.0; 3],
        COLOR_CAMPER_CORAL,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.76, -1.78],
        [1.78, 0.80, 0.38],
        0.13,
        2,
        [0.0; 3],
        COLOR_CAMPER_CORAL,
    );

    // Signature deep vanilla-cream V-shape chevron sweeping down the front nose!
    let v_chevron_xy: [[f32; 2]; 11] = [
        [-0.78, 1.17],
        [0.78, 1.17],
        [0.64, 1.02],
        [0.44, 0.84],
        [0.24, 0.62],
        [0.08, 0.45],
        [0.0, 0.42],
        [-0.08, 0.45],
        [-0.24, 0.62],
        [-0.44, 0.84],
        [-0.64, 1.02],
    ];
    add_extruded_profile_z(
        &mut set.paint,
        &v_chevron_xy,
        1.86,
        1.988,
        0.022,
        COLOR_CAMPER_CREAM,
    );

    // Crisp cream beltline molding sweeping along sides, rear, and framing the front V-chevron.
    let v_trim_pts: [[f32; 3]; 9] = [
        [-0.86, 1.16, 1.84],
        [-0.66, 1.03, 1.97],
        [-0.44, 0.84, 1.988],
        [-0.22, 0.60, 1.992],
        [0.0, 0.42, 1.994],
        [0.22, 0.60, 1.992],
        [0.44, 0.84, 1.988],
        [0.66, 1.03, 1.97],
        [0.86, 1.16, 1.84],
    ];
    add_tube_path(&mut set.paint, &v_trim_pts, 0.020, 8, false, true, COLOR_CAMPER_CREAM);

    for side in [-1.0_f32, 1.0] {
        add_capsule_between(
            &mut set.paint,
            [side * 0.895, 1.16, -1.84],
            [side * 0.895, 1.16, 1.82],
            0.020,
            6,
            2,
            COLOR_CAMPER_CREAM,
        );
    }
    add_capsule_between(
        &mut set.paint,
        [-0.84, 1.16, -1.96],
        [0.84, 1.16, -1.96],
        0.020,
        6,
        2,
        COLOR_CAMPER_CREAM,
    );

    // Large round chrome-bezel headlights on coral cheeks, amber signals, tiny nose badge, taillights.
    for side in [-1.0_f32, 1.0] {
        add_headlight_round(set, [side * 0.60, 0.72, 1.95], 0.135, 1.0);
        add_turn_signal(set, [side * 0.65, 0.95, 1.96], 0.044, 1.0);
        add_taillight(set, [side * 0.72, 0.74, -1.96], 0.13, 0.18, -1.0);
    }
    // Classic circular chrome nose emblem centered in the upper cream V.
    add_torus(
        &mut set.chrome,
        [0.0, 0.94, 1.995],
        0.068,
        0.014,
        14,
        6,
        [FRAC_PI_2, 0.0, 0.0],
        COLOR_CHROME,
    );
    add_cylinder(
        &mut set.chrome,
        [0.0, 0.94, 1.992],
        0.062,
        0.062,
        0.016,
        12,
        [FRAC_PI_2, 0.0, 0.0],
        true,
        true,
        COLOR_ALUMINUM,
    );
}

fn add_camper_upper_greenhouse_and_interior(set: &mut VehicleMeshSet) {
    // Warm cream beltline sill ring.
    let belt_ring = rounded_rect_2d(0.0, 0.0, 1.78, 3.86, 0.24, 3);
    let belt_pts: Vec<[f32; 3]> = belt_ring.iter().map(|&[x, z]| [x, 1.18, z]).collect();
    add_tube_path(&mut set.paint, &belt_pts, 0.042, 8, true, false, COLOR_CAMPER_CREAM);

    // Interior floor deck, dashboard, steering wheel, front tan seats, rear camper bench.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.56, -0.04],
        [1.46, 0.08, 3.36],
        0.02,
        1,
        [0.0; 3],
        COLOR_SEAT_CREAM,
    );
    add_dashboard(set, [0.0, 1.06, 1.56], 1.50, 0.30, 0.22, COLOR_INTERIOR_DARK);
    add_steering_wheel(set, [0.43, 1.18, 1.28], 0.18, 0.54);
    add_seat(set, [0.42, 0.62, 0.94], 0.48, 0.0, COLOR_SEAT_TAN, false);
    add_seat(set, [-0.42, 0.62, 0.94], 0.48, 0.0, COLOR_SEAT_TAN, false);
    add_bench_seat(set, [0.0, 0.62, -0.52], 1.38, COLOR_SEAT_TAN, 0.50);
    // Rear camper cabinet/shelf behind rear bench.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.88, -1.42],
        [1.40, 0.46, 0.52],
        0.04,
        1,
        [0.0; 3],
        COLOR_SEAT_CREAM,
    );

    // Cream window pillars forming front wrap windshield, 3 side bays per side, and rear window.
    for side in [-1.0_f32, 1.0] {
        // Raked A-pillar at front corner.
        add_capsule_between(
            &mut set.paint,
            [side * 0.82, 1.18, 1.82],
            [side * 0.72, 1.86, 1.56],
            0.056,
            8,
            3,
            COLOR_CAMPER_CREAM,
        );
        // Side B-pillar and C-pillar dividing the 3 side window bays cleanly.
        for pz in [0.60_f32, -0.52] {
            add_capsule_between(
                &mut set.paint,
                [side * 0.86, 1.18, pz],
                [side * 0.76, 1.86, pz],
                0.052,
                8,
                2,
                COLOR_CAMPER_CREAM,
            );
        }
        // Chunky rounded rear D-pillar corner.
        add_capsule_between(
            &mut set.paint,
            [side * 0.82, 1.18, -1.82],
            [side * 0.72, 1.86, -1.70],
            0.072,
            8,
            3,
            COLOR_CAMPER_CREAM,
        );
        // Round chrome side mirror mounted neatly near lower A-pillar.
        add_side_mirror(set, [side * 0.745, 1.20, 1.56], side, MirrorStyle::RoundChrome);
    }

    // Smoothly domed vanilla-cream VW loaf roof rolling cleanly into windshield header (Y = 2.02 m).
    let r0 = arched_roof_ring_xy(1.81, 0.035, 0.055, -1.83, 1.28);
    let r1 = arched_roof_ring_xy(1.80, 0.075, 0.105, -1.73, 1.48);
    let r2 = arched_roof_ring_xy(1.80, 0.100, 0.120, -1.48, 1.58);
    let r3 = arched_roof_ring_xy(1.80, 0.100, 0.120, 1.28, 1.58);
    let r4 = arched_roof_ring_xy(1.80, 0.085, 0.100, 1.48, 1.52);
    let r5 = arched_roof_ring_xy(1.80, 0.060, 0.072, 1.58, 1.43);
    let r6 = arched_roof_ring_xy(1.81, 0.032, 0.040, 1.64, 1.30);
    add_lofted_sections(
        &mut set.paint,
        &[&r0, &r1, &r2, &r3, &r4, &r5, &r6],
        true,
        COLOR_CAMPER_CREAM,
    );

    // Wide front windshield + dark rubber frame + twin wipers.
    let f_bl = [0.74, 1.21, 1.82];
    let f_tl = [0.65, 1.81, 1.58];
    let f_tr = [-0.65, 1.81, 1.58];
    let f_br = [-0.74, 1.21, 1.82];
    add_window_pane(set, f_bl, f_tl, f_tr, f_br, [0.0, 0.32, 1.0], COLOR_GLASS_TINT);
    add_tube_path(
        &mut set.matte,
        &[f_bl, f_tl, f_tr, f_br],
        0.020,
        6,
        true,
        false,
        COLOR_DARK_TRIM,
    );
    add_wiper(set, [0.28, 1.21, 1.84], 0.36, 0.34, 0.78);
    add_wiper(set, [-0.24, 1.21, 1.84], 0.36, 0.34, 0.78);

    // 3 framed side window bays per side (cab door + 2 side passenger windows).
    for side in [-1.0_f32, 1.0] {
        let bays: [(f32, f32, f32, f32); 3] = [
            (1.74, 1.48, 0.66, 0.66),    // Bay 1: cab door (front edge follows A-pillar rake)
            (0.54, 0.54, -0.46, -0.46),  // Bay 2: middle passenger bay
            (-0.58, -0.58, -1.68, -1.58), // Bay 3: rear passenger bay
        ];
        for (z_fb, z_ft, z_rb, z_rt) in bays {
            let p_bl = [side * 0.85, 1.22, z_fb];
            let p_tl = [side * 0.75, 1.81, z_ft];
            let p_tr = [side * 0.75, 1.81, z_rt];
            let p_br = [side * 0.85, 1.22, z_rb];
            add_window_pane(set, p_bl, p_tl, p_tr, p_br, [side, 0.14, 0.0], COLOR_GLASS_TINT);
            add_tube_path(
                &mut set.matte,
                &[p_bl, p_tl, p_tr, p_br],
                0.018,
                6,
                true,
                false,
                COLOR_DARK_TRIM,
            );
        }
    }

    // Rear window + dark rubber frame.
    let r_bl = [0.68, 1.24, -1.84];
    let r_tl = [0.62, 1.79, -1.73];
    let r_tr = [-0.62, 1.79, -1.73];
    let r_br = [-0.68, 1.24, -1.84];
    add_window_pane(set, r_bl, r_tl, r_tr, r_br, [0.0, 0.16, -1.0], COLOR_GLASS_TINT);
    add_tube_path(
        &mut set.matte,
        &[r_bl, r_tl, r_tr, r_br],
        0.018,
        6,
        true,
        false,
        COLOR_DARK_TRIM,
    );
}

fn add_camper_roof_rack_and_surfboard(set: &mut VehicleMeshSet) {
    // Classic chrome tubular roof rack on 4 stanchions.
    add_roof_rack(set, [0.0, 2.00, -0.06], 1.24, 2.04, 0.14, 4);

    // Retro striped surfboard lofted across lateral width so stripes run cleanly nose-to-tail!
    add_retro_surfboard(set, [0.0, 2.18, -0.02], 0.68, 2.58, 0.13);

    // Twin brown leather tie-down straps strapping the surfboard to the roof rack side rails.
    for strap_z in [0.36_f32, -0.48] {
        let strap_pts: [[f32; 3]; 7] = [
            [-0.58, 2.09, strap_z],
            [-0.38, 2.20, strap_z],
            [-0.24, 2.25, strap_z],
            [0.0, 2.275, strap_z],
            [0.24, 2.25, strap_z],
            [0.38, 2.20, strap_z],
            [0.58, 2.09, strap_z],
        ];
        add_tube_path(
            &mut set.matte,
            &strap_pts,
            0.020,
            8,
            false,
            true,
            COLOR_STRAP_LEATHER,
        );
    }
}

/// Loft a pointed retro striped surfboard with smooth rocker curve and upright yellow dorsal fin.
fn add_retro_surfboard(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    width_m: f32,
    length_m: f32,
    max_thick_m: f32,
) {
    let hw = width_m * 0.5;
    let hl = length_m * 0.5;
    // Paired sharp color-transition stations so longitudinal retro stripes stay vivid & crisp!
    let lateral_stations: [(f32, [f32; 4]); 14] = [
        (-0.96, COLOR_SURF_TURQUOISE),
        (-0.76, COLOR_SURF_TURQUOISE),
        (-0.73, COLOR_SURF_YELLOW),
        (-0.52, COLOR_SURF_YELLOW),
        (-0.49, COLOR_SURF_CREAM),
        (-0.28, COLOR_SURF_CREAM),
        (-0.25, COLOR_SURF_CORAL),
        (0.25, COLOR_SURF_CORAL),
        (0.28, COLOR_SURF_CREAM),
        (0.49, COLOR_SURF_CREAM),
        (0.52, COLOR_SURF_YELLOW),
        (0.73, COLOR_SURF_YELLOW),
        (0.76, COLOR_SURF_TURQUOISE),
        (0.96, COLOR_SURF_TURQUOISE),
    ];

    const LONG_STEPS: usize = 12;
    let mut rings: Vec<Vec<[f32; 3]>> = Vec::with_capacity(lateral_stations.len());
    for &(u, _) in &lateral_stations {
        let mut ring = Vec::with_capacity(LONG_STEPS * 2);
        let u_thick = (1.0 - 0.72 * u * u).max(0.18);
        // Upper deck from tail (-1) to nose (+1).
        for k in 0..=LONG_STEPS {
            let t = -1.0 + 2.0 * (k as f32 / LONG_STEPS as f32);
            let planform = ((1.0 - t * t).max(0.0)).powf(0.54).max(0.045);
            let rocker = 0.042 * t * t + if t > 0.0 { 0.024 * t * t * t } else { 0.0 };
            let half_h = max_thick_m * 0.5 * u_thick * (0.24 + 0.76 * planform);
            ring.push([
                center[0] + u * hw * planform,
                center[1] + rocker + half_h,
                center[2] + t * hl,
            ]);
        }
        // Lower hull from nose (+1) back to tail (-1), excluding duplicated endpoints.
        for k in (1..LONG_STEPS).rev() {
            let t = -1.0 + 2.0 * (k as f32 / LONG_STEPS as f32);
            let planform = ((1.0 - t * t).max(0.0)).powf(0.54).max(0.045);
            let rocker = 0.042 * t * t + if t > 0.0 { 0.024 * t * t * t } else { 0.0 };
            let half_h = max_thick_m * 0.5 * u_thick * (0.24 + 0.76 * planform);
            ring.push([
                center[0] + u * hw * planform,
                center[1] + rocker - half_h * 0.82,
                center[2] + t * hl,
            ]);
        }
        rings.push(ring);
    }

    let sections: Vec<(&[[f32; 3]], [f32; 4])> = rings
        .iter()
        .zip(lateral_stations.iter())
        .map(|(r, &(_, col))| (r.as_slice(), col))
        .collect();
    add_lofted_colored(&mut set.paint, &sections, true);

    // Swept curved retro dorsal tail fin sticking up at the back (reaching Y ≈ 2.55 m!).
    let fin_base_y = center[1] + 0.03;
    let fin_z = center[2] - hl * 0.72;
    let fin_zy: [[f32; 2]; 8] = [
        [fin_z - 0.14, fin_base_y],
        [fin_z + 0.18, fin_base_y],
        [fin_z + 0.07, fin_base_y + 0.12],
        [fin_z - 0.06, fin_base_y + 0.25],
        [fin_z - 0.18, fin_base_y + 0.34],
        [fin_z - 0.22, fin_base_y + 0.32],
        [fin_z - 0.17, fin_base_y + 0.19],
        [fin_z - 0.14, fin_base_y + 0.08],
    ];
    add_extruded_profile_x(&mut set.paint, &fin_zy, -0.018, 0.018, 0.006, COLOR_SURF_YELLOW);
}

// ---------------------------------------------------------------------------
// 3. Light Blue Open-Air Golf Cart  (target [W=1.45, H=1.95, L=2.55] m)
// ---------------------------------------------------------------------------

const GOLF_WHEEL_RADIUS_M: f32 = 0.28;
const GOLF_WHEEL_WIDTH_M: f32 = 0.22;
const GOLF_HALF_TRACK_M: f32 = 0.585;
const GOLF_FRONT_AXLE_Z_M: f32 = 0.76;
const GOLF_REAR_AXLE_Z_M: f32 = -0.74;

/// Build the stylized pastel sky-blue open-air golf cart with dark-bezel rectangular headlights,
/// 4 roof struts, overhanging white canopy, contoured two-tone seats, knobby tires, and rear
/// grey utility cargo basket, grounded at `Y = 0.0`.
pub fn build_golf_cart() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    add_golf_chassis_and_wheels(&mut set);
    add_golf_blue_body_and_lights(&mut set);
    add_golf_cabin_seats_and_steering(&mut set);
    add_golf_canopy_and_cargo_basket(&mut set);

    set.ground_to_zero();
    set
}

fn add_golf_chassis_and_wheels(set: &mut VehicleMeshSet) {
    let wheel_spec = WheelSpec::knobby(
        GOLF_WHEEL_RADIUS_M,
        GOLF_WHEEL_WIDTH_M,
        COLOR_ALUMINUM,
        true,
    );
    add_axle_wheels(set, GOLF_HALF_TRACK_M, GOLF_FRONT_AXLE_Z_M, wheel_spec, false);
    add_axle_wheels(set, GOLF_HALF_TRACK_M, GOLF_REAR_AXLE_Z_M, wheel_spec, false);

    // Dark matte chassis spine, axles, and recessed step-through floorboard.
    add_box(
        &mut set.matte,
        [0.0, 0.30, 0.0],
        [0.92, 0.08, 2.16],
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    for axle_z in [GOLF_FRONT_AXLE_Z_M, GOLF_REAR_AXLE_Z_M] {
        add_cylinder(
            &mut set.matte,
            [0.0, GOLF_WHEEL_RADIUS_M, axle_z],
            0.038,
            0.038,
            GOLF_HALF_TRACK_M * 1.88,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_CHASSIS_DARK,
        );
    }

    // Recessed matte black step-through floorboard + center tunnel + tread ribs + pedals.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.35, 0.16],
        [1.14, 0.065, 0.94],
        0.022,
        1,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.39, 0.16],
        [0.20, 0.055, 0.88],
        0.020,
        1,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    for sx in [-0.34_f32, -0.20, 0.20, 0.34] {
        add_box(
            &mut set.matte,
            [sx, 0.386, 0.14],
            [0.022, 0.010, 0.72],
            [0.0; 3],
            COLOR_CHASSIS_DARK,
        );
    }
    // Driver-side brake & accelerator pedals.
    for (px, w) in [(0.22_f32, 0.08), (0.35, 0.055)] {
        add_rounded_box(
            &mut set.matte,
            [px, 0.44, 0.50],
            [w, 0.10, 0.025],
            0.008,
            1,
            [0.45, 0.0, 0.0],
            COLOR_DARK_METAL,
        );
    }

    // Matte black front bumper with lower recessed grille intake slats.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.38, 1.19],
        [1.10, 0.16, 0.17],
        0.052,
        2,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.38, 1.25],
        [0.56, 0.10, 0.04],
        0.016,
        1,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    for row in [-1_i32, 0, 1] {
        add_box(
            &mut set.matte,
            [0.0, 0.38 + row as f32 * 0.028, 1.268],
            [0.50, 0.012, 0.020],
            [0.0; 3],
            COLOR_DARK_METAL,
        );
    }

    // Rear matte black bumper bar.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.37, -1.16],
        [1.10, 0.12, 0.12],
        0.040,
        2,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
}

fn add_golf_blue_body_and_lights(set: &mut VehicleMeshSet) {
    // Center pastel sky-blue front cowl/hood shell (smoothly curved downward-sloping nose).
    let front_core_zy: [[f32; 2]; 11] = [
        [0.40, 0.36],
        [1.14, 0.44],
        [1.21, 0.54],
        [1.23, 0.65],
        [1.19, 0.75],
        [1.10, 0.82],
        [0.96, 0.87],
        [0.80, 0.90],
        [0.64, 0.915],
        [0.48, 0.905],
        [0.40, 0.885],
    ];
    add_extruded_profile_x(&mut set.paint, &front_core_zy, -0.44, 0.44, 0.075, COLOR_GOLF_BLUE);

    // Sculpted left & right pastel blue front cowl flanks with smooth shoulders & wheel cutouts.
    let front_side_zy = build_arched_fender_profile(
        &[
            [1.15, 0.46],
            [1.21, 0.56],
            [1.22, 0.66],
            [1.17, 0.76],
            [1.06, 0.83],
            [0.92, 0.875],
            [0.76, 0.895],
            [0.58, 0.90],
            [0.44, 0.885],
            [0.38, 0.86],
            [0.38, 0.34],
        ],
        GOLF_FRONT_AXLE_Z_M,
        GOLF_WHEEL_RADIUS_M,
        0.35,
    );

    // Rear pastel sky-blue seat pedestal core & sculpted rear quarter panels with wheel cutouts.
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.59, -0.64],
        [0.88, 0.46, 0.98],
        0.065,
        2,
        [0.0; 3],
        COLOR_GOLF_BLUE,
    );
    let rear_side_zy = build_arched_fender_profile(
        &[
            [-0.14, 0.36],
            [-0.18, 0.54],
            [-0.25, 0.68],
            [-0.36, 0.77],
            [-0.52, 0.815],
            [-0.74, 0.83],
            [-0.96, 0.815],
            [-1.09, 0.77],
            [-1.15, 0.66],
            [-1.16, 0.52],
            [-1.16, 0.42],
        ],
        GOLF_REAR_AXLE_Z_M,
        GOLF_WHEEL_RADIUS_M,
        0.35,
    );

    for side in [-1.0_f32, 1.0] {
        let (x0, x1) = if side > 0.0 { (0.32, 0.63) } else { (-0.63, -0.32) };
        add_extruded_profile_x(&mut set.paint, &front_side_zy, x0, x1, 0.080, COLOR_GOLF_BLUE);
        add_extruded_profile_x(&mut set.paint, &rear_side_zy, x0, x1, 0.075, COLOR_GOLF_BLUE);

        // Blue side rocker sill bridging front cowl to rear body along floorboard edge.
        add_rounded_box(
            &mut set.paint,
            [side * 0.59, 0.39, 0.14],
            [0.085, 0.10, 0.76],
            0.028,
            2,
            [0.0; 3],
            COLOR_GOLF_BLUE,
        );

        // Subtle dark fender arch trim lips framing all 4 knobby tires.
        for axle_z in [GOLF_FRONT_AXLE_Z_M, GOLF_REAR_AXLE_Z_M] {
            add_fender_arch_lip(
                &mut set.matte,
                [side * 0.61, GOLF_WHEEL_RADIUS_M, axle_z],
                0.35,
                0.018,
                COLOR_DARK_TRIM,
            );
        }

        // Compact rectangular dark-bezel headlights neatly inset into blue front cowl.
        add_dark_bezel_headlight_rect(
            set,
            [side * 0.43, 0.68, 1.18],
            0.21,
            0.105,
            0.068,
            side,
        );

        // Compact rear taillights below the grey utility cargo basket.
        add_taillight(set, [side * 0.45, 0.68, -1.15], 0.14, 0.075, -1.0);
    }
}

/// Compact rectangular matte-dark-bezel headlight with glowing white lens + outer amber marker.
fn add_dark_bezel_headlight_rect(
    set: &mut VehicleMeshSet,
    pos: [f32; 3],
    width_m: f32,
    height_m: f32,
    depth_m: f32,
    outer_sign_x: f32,
) {
    let s = if outer_sign_x >= 0.0 { 1.0_f32 } else { -1.0 };
    add_rounded_box(
        &mut set.matte,
        pos,
        [width_m, height_m, depth_m],
        0.024,
        2,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    let inner_w = width_m * 0.84;
    let inner_h = height_m * 0.72;
    let main_w = inner_w * 0.66;
    let amber_w = inner_w * 0.28;
    let lens_z = pos[2] + depth_m * 0.34;
    add_rounded_box(
        &mut set.emissive,
        [pos[0] - s * amber_w * 0.50, pos[1], lens_z],
        [main_w, inner_h, depth_m * 0.46],
        0.016,
        1,
        [0.0; 3],
        COLOR_HEADLIGHT,
    );
    add_rounded_box(
        &mut set.emissive,
        [pos[0] + s * main_w * 0.52, pos[1], lens_z],
        [amber_w, inner_h, depth_m * 0.46],
        0.016,
        1,
        [0.0; 3],
        COLOR_AMBER_LIGHT,
    );
}

fn add_golf_cabin_seats_and_steering(set: &mut VehicleMeshSet) {
    // Dark textured dashboard cowl & left-hand steering wheel + column.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.88, 0.48],
        [1.10, 0.15, 0.22],
        0.042,
        2,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    add_steering_wheel(set, [0.30, 1.08, 0.24], 0.165, 0.54);

    // Two-tone cream padded bench seat cushion on dark trim base lip.
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.81, -0.34],
        [1.08, 0.055, 0.48],
        0.020,
        1,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.89, -0.34],
        [1.08, 0.14, 0.46],
        0.052,
        2,
        [0.0; 3],
        COLOR_SEAT_CREAM,
    );

    // Curved dark tubular hip-restraint handles flanking the bench seat.
    for side in [-1.0_f32, 1.0] {
        let rail_pts: [[f32; 3]; 5] = [
            [side * 0.55, 0.82, -0.14],
            [side * 0.56, 1.00, -0.18],
            [side * 0.56, 1.02, -0.42],
            [side * 0.56, 0.94, -0.58],
            [side * 0.55, 0.82, -0.60],
        ];
        add_tube_path(&mut set.matte, &rail_pts, 0.020, 8, false, true, COLOR_DARK_TRIM);
    }

    // Two sculpted contoured cream/charcoal seat backrests on dark tubular backrest posts.
    for sx in [-0.255_f32, 0.255] {
        // Cream contoured backrest front cushion.
        add_rounded_box(
            &mut set.matte,
            [sx, 1.21, -0.57],
            [0.45, 0.36, 0.11],
            0.045,
            2,
            [-0.14, 0.0, 0.0],
            COLOR_SEAT_CREAM,
        );
        // Dark charcoal contoured backrest rear shell.
        add_rounded_box(
            &mut set.matte,
            [sx, 1.21, -0.615],
            [0.47, 0.38, 0.065],
            0.030,
            2,
            [-0.14, 0.0, 0.0],
            COLOR_SEAT_CHARCOAL,
        );
        // Twin dark tubular support posts connecting backrest down to seat frame.
        for dx in [-0.12_f32, 0.12] {
            add_cylinder_between(
                &mut set.matte,
                [sx + dx, 0.82, -0.56],
                [sx + dx, 1.08, -0.59],
                0.017,
                6,
                true,
                COLOR_DARK_TRIM,
            );
        }
    }
}

fn add_golf_canopy_and_cargo_basket(set: &mut VehicleMeshSet) {
    // Four slender light-grey/white roof support struts (front angled back, rear vertical).
    for side in [-1.0_f32, 1.0] {
        // Front cowl grommet & gently raked front strut.
        add_cylinder(
            &mut set.matte,
            [side * 0.54, 0.87, 0.72],
            0.036,
            0.042,
            0.05,
            10,
            [0.0; 3],
            true,
            true,
            COLOR_DARK_TRIM,
        );
        add_cylinder_between(
            &mut set.paint,
            [side * 0.54, 0.87, 0.72],
            [side * 0.58, 1.85, 0.56],
            0.024,
            10,
            true,
            COLOR_GOLF_STRUT,
        );

        // Rear vertical roof strut behind seatbacks.
        add_cylinder_between(
            &mut set.paint,
            [side * 0.55, 0.80, -0.66],
            [side * 0.58, 1.85, -0.68],
            0.024,
            10,
            true,
            COLOR_GOLF_STRUT,
        );

        // Longitudinal canopy underside support rail connecting front & rear strut tops.
        add_cylinder_between(
            &mut set.paint,
            [side * 0.58, 1.84, 0.58],
            [side * 0.58, 1.84, -0.70],
            0.020,
            8,
            true,
            COLOR_GOLF_STRUT,
        );
    }
    // Cross-brace behind backrests tying left & right rear struts together.
    add_cylinder_between(
        &mut set.matte,
        [-0.56, 1.18, -0.66],
        [0.56, 1.18, -0.66],
        0.020,
        8,
        true,
        COLOR_DARK_TRIM,
    );

    // Crisp white overhanging molded rounded canopy roof (W = 1.44 m, smooth dome to Y = 1.95 m).
    let c0 = arched_roof_ring_xy(1.848, 0.032, 0.022, -0.89, 1.30);
    let c1 = arched_roof_ring_xy(1.835, 0.058, 0.044, -0.80, 1.44);
    let c2 = arched_roof_ring_xy(1.835, 0.065, 0.050, -0.56, 1.44);
    let c3 = arched_roof_ring_xy(1.835, 0.065, 0.050, 0.44, 1.44);
    let c4 = arched_roof_ring_xy(1.835, 0.058, 0.044, 0.68, 1.44);
    let c5 = arched_roof_ring_xy(1.848, 0.032, 0.022, 0.77, 1.30);
    add_lofted_sections(
        &mut set.paint,
        &[&c0, &c1, &c2, &c3, &c4, &c5],
        true,
        COLOR_GOLF_WHITE,
    );

    // Rear grey hollow utility cargo basket mounted cleanly behind the seats on rear deck.
    add_golf_cargo_basket(set, [0.0, 0.83, -0.945], 1.04, 0.30, 0.56);
}

/// Build a hollow outward-tapered grey utility cargo bin with rolled top rim and underside struts.
fn add_golf_cargo_basket(
    set: &mut VehicleMeshSet,
    base_center: [f32; 3],
    bottom_w_m: f32,
    height_m: f32,
    bottom_l_m: f32,
) {
    let wall_t = 0.034;
    let flare = 0.08_f32;
    let mid_y = base_center[1] + height_m * 0.5;
    let top_y = base_center[1] + height_m;

    // Bin floor plate.
    add_rounded_box(
        &mut set.matte,
        [base_center[0], base_center[1] + 0.02, base_center[2]],
        [bottom_w_m, 0.04, bottom_l_m],
        0.014,
        1,
        [0.0; 3],
        COLOR_GOLF_BASKET_INNER,
    );

    // Left & right slightly outward-flared bin walls.
    let hx = bottom_w_m * 0.5;
    let hz = bottom_l_m * 0.5;
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [base_center[0] + side * (hx + 0.015), mid_y, base_center[2]],
            [wall_t, height_m, bottom_l_m + 0.04],
            0.012,
            1,
            [0.0, 0.0, -side * flare],
            COLOR_GOLF_BASKET,
        );
    }
    // Front & rear slightly outward-flared bin walls.
    for dir in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [base_center[0], mid_y, base_center[2] + dir * (hz + 0.015)],
            [bottom_w_m + 0.04, height_m, wall_t],
            0.012,
            1,
            [dir * flare, 0.0, 0.0],
            COLOR_GOLF_BASKET,
        );
    }

    // Thick rounded top perimeter lip around the open bin rim.
    let rim2 = rounded_rect_2d(
        base_center[0],
        base_center[2],
        bottom_w_m + 0.08,
        bottom_l_m + 0.08,
        0.06,
        2,
    );
    let rim3: Vec<[f32; 3]> = rim2.iter().map(|&[x, z]| [x, top_y, z]).collect();
    add_tube_path(&mut set.matte, &rim3, 0.024, 8, true, false, COLOR_GOLF_BASKET);

    // Diagonal dark support struts beneath rear overhang of the basket.
    for side in [-1.0_f32, 1.0] {
        add_cylinder_between(
            &mut set.matte,
            [side * 0.40, 0.64, -1.10],
            [side * 0.44, base_center[1] + 0.02, -1.20],
            0.018,
            6,
            true,
            COLOR_DARK_TRIM,
        );
    }
}

// ---------------------------------------------------------------------------
// Shared 2D wheel-arch cutout silhouette, domed roof ring & fender lip helpers
// ---------------------------------------------------------------------------

/// Build a fixed-vertex-count convex arched cross-section ring in the XY plane at `z_m`
/// (flat bottom at `y_bot_m`, rounded eaves `eave_h_m`, and smoothly domed crown `+crown_h_m`)
/// for [`add_lofted_sections`].
fn arched_roof_ring_xy(
    y_bot_m: f32,
    eave_h_m: f32,
    crown_h_m: f32,
    z_m: f32,
    width_m: f32,
) -> Vec<[f32; 3]> {
    const TOP_SEGS: usize = 10;
    let hw = width_m * 0.5;
    let mut ring = Vec::with_capacity(TOP_SEGS + 6);

    // Bottom edge (-X -> +X).
    ring.push([-hw * 0.88, y_bot_m, z_m]);
    ring.push([0.0, y_bot_m, z_m]);
    ring.push([hw * 0.88, y_bot_m, z_m]);

    // Right (+X) rounded eave curve.
    ring.push([hw, y_bot_m + eave_h_m * 0.45, z_m]);
    ring.push([hw * 0.96, y_bot_m + eave_h_m, z_m]);

    // Smoothly domed upper arch (+X -> -X).
    for i in 1..TOP_SEGS {
        let theta = (i as f32 / TOP_SEGS as f32) * PI;
        let (st, ct) = theta.sin_cos();
        ring.push([
            ct * (hw * 0.96),
            y_bot_m + eave_h_m + st.powf(0.75) * crown_h_m,
            z_m,
        ]);
    }

    // Left (-X) rounded eave curve.
    ring.push([-hw * 0.96, y_bot_m + eave_h_m, z_m]);
    ring.push([-hw, y_bot_m + eave_h_m * 0.45, z_m]);
    ring
}

/// Sweep a clean semicircular fender lip tube along the upper arch of a wheel well cutout.
fn add_fender_arch_lip(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    arch_r_m: f32,
    tube_r_m: f32,
    color: [f32; 4],
) {
    const SEGS: usize = 12;
    let mut pts = Vec::with_capacity(SEGS + 1);
    for i in 0..=SEGS {
        let a = 0.04 + (i as f32 / SEGS as f32) * (PI - 0.08);
        let (sa, ca) = a.sin_cos();
        pts.push([center[0], center[1] + sa * arch_r_m, center[2] + ca * arch_r_m]);
    }
    add_tube_path(buf, &pts, tube_r_m, 8, false, true, color);
}

/// Append a semicircular wheel-arch cutout (from rear-to-front or front-to-rear depending on
/// outer contour direction) to an upper fender contour in `(Z, Y)` for [`add_extruded_profile_x`].
fn build_arched_fender_profile(
    upper_zy: &[[f32; 2]],
    axle_z_m: f32,
    axle_y_m: f32,
    arch_r_m: f32,
) -> Vec<[f32; 2]> {
    const ARCH_SEGS: usize = 10;
    let mut pts = Vec::with_capacity(upper_zy.len() + ARCH_SEGS + 1);
    pts.extend_from_slice(upper_zy);

    // Determine whether upper_zy ended on the rear (-Z) or front (+Z) side of the wheel arch.
    let last_z = upper_zy.last().map_or(axle_z_m - arch_r_m, |p| p[0]);
    let start_rear = last_z < axle_z_m;
    for i in 0..=ARCH_SEGS {
        let frac = i as f32 / ARCH_SEGS as f32;
        let angle = if start_rear {
            PI - frac * PI
        } else {
            frac * PI
        };
        let (sa, ca) = angle.sin_cos();
        let z = axle_z_m + ca * arch_r_m;
        let y = (axle_y_m + sa * arch_r_m).max(axle_y_m + 0.02);
        pts.push([z, y]);
    }
    pts
}

/// Build a full-length lower body side-panel polygon in `(Z, Y)` with front and rear semicircular
/// wheel-arch cutouts for [`add_extruded_profile_x`].
#[allow(clippy::too_many_arguments)]
fn build_dual_arch_side_profile(
    z_rear_m: f32,
    z_front_m: f32,
    y_bot_m: f32,
    y_top_m: f32,
    front_axle_z_m: f32,
    rear_axle_z_m: f32,
    axle_y_m: f32,
    arch_r_m: f32,
) -> Vec<[f32; 2]> {
    const ARCH_SEGS: usize = 10;
    let mut pts = Vec::with_capacity(6 + 2 * (ARCH_SEGS + 1));

    // Top edge from rear to front, then down front nose to lower skirt.
    pts.push([z_rear_m, y_bot_m + 0.06]);
    pts.push([z_rear_m, y_top_m]);
    pts.push([z_front_m, y_top_m]);
    pts.push([z_front_m, y_bot_m + 0.06]);

    // Front wheel arch cutout (front edge -> top of arch -> rear edge).
    for i in 0..=ARCH_SEGS {
        let angle = (i as f32 / ARCH_SEGS as f32) * PI;
        let (sa, ca) = angle.sin_cos();
        pts.push([
            front_axle_z_m + ca * arch_r_m,
            (axle_y_m + sa * arch_r_m).max(y_bot_m),
        ]);
    }

    // Rear wheel arch cutout (front edge -> top of arch -> rear edge).
    for i in 0..=ARCH_SEGS {
        let angle = (i as f32 / ARCH_SEGS as f32) * PI;
        let (sa, ca) = angle.sin_cos();
        pts.push([
            rear_axle_z_m + ca * arch_r_m,
            (axle_y_m + sa * arch_r_m).max(y_bot_m),
        ]);
    }

    pts
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (winding, finite normals, valid indices, grounding, scale)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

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
                "{label}: non-finite vertex position at {i}: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            let len = dot3(*n, *n).sqrt();
            assert!(
                n[0].is_finite() && n[1].is_finite() && n[2].is_finite() && (len - 1.0).abs() < 1e-3,
                "{label}: invalid normal at {i}: len={len}, n={n:?}"
            );
        }
        for tri in buf.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            assert!(
                i0 < buf.positions.len() && i1 < buf.positions.len() && i2 < buf.positions.len(),
                "{label}: out-of-bounds triangle {tri:?} (verts={})",
                buf.positions.len()
            );
            let face = cross3(
                sub3(buf.positions[i1], buf.positions[i0]),
                sub3(buf.positions[i2], buf.positions[i0]),
            );
            let avg_n = [
                buf.normals[i0][0] + buf.normals[i1][0] + buf.normals[i2][0],
                buf.normals[i0][1] + buf.normals[i1][1] + buf.normals[i2][1],
                buf.normals[i0][2] + buf.normals[i1][2] + buf.normals[i2][2],
            ];
            assert!(
                dot3(face, avg_n) < 0.0,
                "{label}: triangle {tri:?} is not Godot CW front-facing (dot={})",
                dot3(face, avg_n)
            );
        }
    }

    fn assert_vehicle_meets_spec(
        set: &VehicleMeshSet,
        label: &str,
        expect_glass: bool,
        target_whl: [f32; 3],
    ) {
        assert_valid_buffer(&set.paint, &format!("{label}.paint"));
        assert_valid_buffer(&set.chrome, &format!("{label}.chrome"));
        assert_valid_buffer(&set.matte, &format!("{label}.matte"));
        assert_valid_buffer(&set.emissive, &format!("{label}.emissive"));
        if expect_glass {
            assert_valid_buffer(&set.glass, &format!("{label}.glass"));
        }

        let (min, max) = set.aabb().expect("non-empty vehicle AABB");
        assert!(
            min[1].abs() < 1e-4,
            "{label}: expected grounded min_y ≈ 0.0, got {}",
            min[1]
        );

        let w = max[0] - min[0];
        let h = max[1] - min[1];
        let l = max[2] - min[2];
        assert!(
            (w - target_whl[0]).abs() <= 0.16,
            "{label}: width {w:.3} m too far from target {:.3} m",
            target_whl[0]
        );
        assert!(
            (h - target_whl[1]).abs() <= 0.16,
            "{label}: height {h:.3} m too far from target {:.3} m",
            target_whl[1]
        );
        assert!(
            (l - target_whl[2]).abs() <= 0.18,
            "{label}: length {l:.3} m too far from target {:.3} m",
            target_whl[2]
        );
    }

    #[test]
    fn red_vintage_pickup_is_valid_grounded_and_scaled() {
        let mesh = build_red_vintage_pickup();
        assert_vehicle_meets_spec(&mesh, "red_vintage_pickup", true, [1.95, 2.00, 4.30]);
        assert!(mesh.total_triangle_count() > 2500);
    }

    #[test]
    fn camper_van_is_valid_grounded_and_scaled() {
        let mesh = build_camper_van();
        assert_vehicle_meets_spec(&mesh, "camper_van", true, [1.90, 2.55, 4.15]);
        assert!(mesh.total_triangle_count() > 3000);
    }

    #[test]
    fn golf_cart_is_valid_grounded_and_scaled() {
        let mesh = build_golf_cart();
        assert_vehicle_meets_spec(&mesh, "golf_cart", false, [1.45, 1.95, 2.55]);
        assert!(mesh.total_triangle_count() > 2000);
    }
}
