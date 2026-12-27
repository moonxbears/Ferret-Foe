//! Pure-Rust sculpted 3D geometry builders for Frizzy Foe's 3 stylized retro compact cars:
//!
//! 1. [`build_compact_blue_sedan`] — pastel sky-blue 1960s micro-sedan with chrome roof rack
//!    and strapped beige vintage suitcase (`[W=1.75, H=1.88, L=3.45]` m).
//! 2. [`build_mint_convertible`] — pastel mint-green open-top roadster with wrap-around chrome
//!    windshield, caramel leather bucket seats, folded soft-top tonneau, and mint body-colored
//!    wheel rims (`[W=1.78, H=1.38, L=3.60]` m).
//! 3. [`build_yellow_retro_taxi`] — cheerful bright-yellow retro compact taxi with staggered
//!    black-and-yellow checkered flank stripes, bold black rubber window gaskets, winged chrome
//!    hood badge, and glowing yellow trapezoidal TAXI roof sign (`[W=1.75, H=1.82, L=3.45]` m).
//!
//! # Coordinate & Grounding Invariants
//! - `+Z` forward (front bumper), `+Y` up (`Y = 0.0` ground plane via `.ground_to_zero()`),
//!   `+X` vehicle left (LHD driver side).
//! - All 3 builders are Godot-free and emit valid Godot CW triangles across all 5 channels of
//!   [`VehicleMeshSet`] (`paint`, `chrome`, `matte`, `glass`, `emissive`).

use crate::physics::vehicles::primitives::{
    COLOR_ALUMINUM, COLOR_AMBER_LIGHT, COLOR_CHASSIS_DARK, COLOR_CHROME, COLOR_DARK_TRIM,
    COLOR_GLASS_TINT, COLOR_INTERIOR_DARK, COLOR_SEAT_CHARCOAL, COLOR_SEAT_CREAM,
    COLOR_TAILLIGHT, MirrorStyle, TreadStyle, VehicleMeshSet, WheelSpec, add_axle_wheels,
    add_bench_seat, add_bumper, add_capsule_between, add_cylinder, add_cylinder_between,
    add_dashboard, add_door_handle, add_extruded_profile_z,
    add_headlight_round, add_lofted_sections, add_roof_rack, add_rounded_box,
    add_seat, add_side_mirror, add_sphere, add_steering_wheel, add_torus, add_tube_path,
    add_turn_signal, add_variable_tube_path, add_wheel_arch_well, add_window_pane, add_wiper,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Retro compact car palette & shared dimensional constants
// ---------------------------------------------------------------------------

const COLOR_PASTEL_BLUE: [f32; 4] = [0.54, 0.74, 0.87, 1.0];
const COLOR_MINT_GREEN: [f32; 4] = [0.60, 0.86, 0.72, 1.0];
const COLOR_TAXI_YELLOW: [f32; 4] = [0.98, 0.80, 0.22, 1.0];
const COLOR_TAXI_SIGN_GLOW: [f32; 4] = [1.0, 0.82, 0.16, 1.0];
const COLOR_TAXI_RIM_GUNMETAL: [f32; 4] = [0.36, 0.38, 0.42, 1.0];
const COLOR_CHECKER_BLACK: [f32; 4] = [0.11, 0.12, 0.14, 1.0];
const COLOR_RUBBER_GASKET: [f32; 4] = [0.14, 0.15, 0.18, 1.0];

const COLOR_SEDAN_TRIM_TAN: [f32; 4] = [0.76, 0.65, 0.52, 1.0];
const COLOR_SEDAN_SEAT_BROWN: [f32; 4] = [0.64, 0.45, 0.31, 1.0];
const COLOR_SUITCASE_BEIGE: [f32; 4] = [0.82, 0.75, 0.64, 1.0];
const COLOR_SUITCASE_TRIM: [f32; 4] = [0.66, 0.55, 0.42, 1.0];
const COLOR_STRAP_BROWN: [f32; 4] = [0.42, 0.27, 0.16, 1.0];

const COLOR_CARAMEL_LEATHER: [f32; 4] = [0.73, 0.51, 0.30, 1.0];
const COLOR_CARAMEL_DARK: [f32; 4] = [0.62, 0.42, 0.23, 1.0];
const COLOR_CONVERTIBLE_DASH: [f32; 4] = [0.88, 0.80, 0.66, 1.0];

const COLOR_LICENSE_PLATE: [f32; 4] = [0.94, 0.92, 0.86, 1.0];

const RING_SEGS: usize = 24;
const WHEEL_RADIUS_M: f32 = 0.34;
const SEDAN_WHEEL_WIDTH_M: f32 = 0.21;
const ROADSTER_WHEEL_WIDTH_M: f32 = 0.22;
const WHEEL_WELL_CLEARANCE_M: f32 = 0.04;
const CHASSIS_FLOOR_Y_M: f32 = 0.26;
const INTERIOR_FLOOR_Y_M: f32 = 0.38;

// ---------------------------------------------------------------------------
// Public vehicle mesh builders
// ---------------------------------------------------------------------------

/// Build the pastel sky-blue 1960s compact micro-sedan with chrome roof rack and
/// strapped beige vintage suitcase (target approx `[W=1.75, H=1.88, L=3.45]` m).
pub fn build_compact_blue_sedan() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    let body = RetroBodySpec {
        body_color: COLOR_PASTEL_BLUE,
        interior_trim_color: COLOR_SEDAN_TRIM_TAN,
        wheel_radius_m: WHEEL_RADIUS_M,
        wheel_width_m: SEDAN_WHEEL_WIDTH_M,
        half_track_m: 0.72,
        front_axle_z_m: 1.04,
        rear_axle_z_m: -1.00,
        nose_z_m: 1.60,
        tail_z_m: -1.58,
        cowl_z_m: 0.56,
        rear_bulkhead_z_m: -0.82,
        beltline_y_m: 0.95,
        hood_peak_y_m: 0.92,
        nose_y_m: 0.76,
        tail_deck_y_m: 0.91,
        half_width_mid_m: 0.79,
        headlight_x_m: 0.55,
        headlight_y_m: 0.75,
        headlight_z_m: 1.52,
    };

    // 1) Wheels: compact retro dark tires with silver dished rims & domed chrome hubcaps.
    let wheel_spec = WheelSpec {
        radius_m: body.wheel_radius_m,
        width_m: body.wheel_width_m,
        tread: TreadStyle::Smooth,
        whitewall: false,
        rim_color: COLOR_ALUMINUM,
        rim_is_chrome: true,
        hubcap_color: COLOR_CHROME,
        hubcap_is_chrome: true,
        lug_count: 5,
    };
    add_axle_wheels(&mut set, body.half_track_m, body.front_axle_z_m, wheel_spec, false);
    add_axle_wheels(&mut set, body.half_track_m, body.rear_axle_z_m, wheel_spec, false);

    // 2) Sculpted 3-zone curvy body shell (hood, hollow cabin sides, rear haunches, wheel arches).
    add_retro_body_shell(&mut set, &body);

    // 3) Front face: oval chrome slatted grille, round chrome headlights, amber turn signals,
    //    hood crest + chrome center spear, wrap-around chrome front & rear bumpers w/ overriders.
    add_retro_oval_grille(&mut set, [0.0, 0.54, 1.595], 0.72, 0.25, 0.08, 4);
    for side in [1.0_f32, -1.0_f32] {
        add_headlight_round(
            &mut set,
            [side * body.headlight_x_m, body.headlight_y_m, body.headlight_z_m],
            0.125,
            1.0,
        );
        add_turn_signal(
            &mut set,
            [side * 0.54, 0.52, 1.58],
            0.042,
            1.0,
        );
    }
    add_retro_hood_crest(&mut set, [0.0, 0.83, 1.40], false);
    add_capsule_between(
        &mut set.chrome,
        [0.0, 0.90, 0.88],
        [0.0, 0.84, 1.35],
        0.012,
        6,
        2,
        COLOR_CHROME,
    );

    add_bumper(
        &mut set,
        [0.0, 0.36, 1.64],
        1.62,
        0.11,
        0.10,
        -0.22,
        true,
        true,
        COLOR_CHROME,
    );
    add_bumper(
        &mut set,
        [0.0, 0.36, -1.62],
        1.60,
        0.11,
        0.10,
        0.22,
        true,
        true,
        COLOR_CHROME,
    );

    // 4) Rear taillights, license plate, trunk handle, and exhaust tip.
    add_retro_taillights_and_plate(&mut set, -1.53, 0.56, 0.64, 0.52, false);

    // 5) Visible warm tan/brown cabin interior (dashboard, steering wheel, front & rear seats).
    add_dashboard(&mut set, [0.0, 0.83, 0.43], 1.30, 0.26, 0.17, COLOR_SEDAN_TRIM_TAN);
    add_steering_wheel(&mut set, [0.30, 0.91, 0.21], 0.16, 0.52);
    for sx in [-0.30_f32, 0.30_f32] {
        add_seat(&mut set, [sx, INTERIOR_FLOOR_Y_M + 0.02, -0.06], 0.44, 0.0, COLOR_SEDAN_SEAT_BROWN, false);
    }
    add_bench_seat(&mut set, [0.0, INTERIOR_FLOOR_Y_M + 0.02, -0.62], 1.14, COLOR_SEDAN_SEAT_BROWN, 0.46);

    // 6) Curvy domed greenhouse with arched windshield, two-bay side windows, and clear glass.
    let greenhouse = RetroGreenhouseSpec {
        body_color: COLOR_PASTEL_BLUE,
        belt_y_m: body.beltline_y_m,
        roof_y_m: 1.54,
        roof_crown_y_m: 1.58,
        cowl_z_m: 0.58,
        windshield_top_z_m: 0.30,
        b_pillar_z_m: -0.18,
        roof_rear_z_m: -0.80,
        rear_deck_z_m: -1.18,
        belt_half_w_m: 0.72,
        roof_half_w_m: 0.54,
        gasket_radius_m: 0.017,
        gasket_color: COLOR_RUBBER_GASKET,
        chrome_window_accent: true,
        extra_rounded_rear: false,
    };
    add_retro_greenhouse(&mut set, &greenhouse);

    // 7) Exterior side trim: round chrome mirrors, chrome door handles, subtle rocker trim.
    for side in [1.0_f32, -1.0_f32] {
        add_side_mirror(&mut set, [side * 0.67, 0.96, 0.44], side, MirrorStyle::RoundChrome);
        add_door_handle(&mut set, [side * 0.785, 0.86, -0.04], side, true);
        add_door_handle(&mut set, [side * 0.780, 0.86, -0.56], side, true);
        add_capsule_between(
            &mut set.chrome,
            [side * 0.785, 0.32, -0.56],
            [side * 0.785, 0.32, 0.58],
            0.014,
            6,
            2,
            COLOR_CHROME,
        );
    }

    // 8) Signature chrome tubular roof rack + vintage beige suitcase cinched with leather straps!
    add_vintage_suitcase_and_rack(&mut set, 1.545, -0.22);

    set.ground_to_zero();
    set
}

/// Build the pastel mint-green retro open-top convertible roadster with wrap-around chrome
/// windshield, caramel leather bucket seats, folded soft-top tonneau, and mint body-colored
/// wheel rims with chrome moon hubcaps (target approx `[W=1.78, H=1.38, L=3.60]` m).
pub fn build_mint_convertible() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    let body = RetroBodySpec {
        body_color: COLOR_MINT_GREEN,
        interior_trim_color: COLOR_SEAT_CREAM,
        wheel_radius_m: WHEEL_RADIUS_M,
        wheel_width_m: ROADSTER_WHEEL_WIDTH_M,
        half_track_m: 0.73,
        front_axle_z_m: 1.10,
        rear_axle_z_m: -1.06,
        nose_z_m: 1.68,
        tail_z_m: -1.66,
        cowl_z_m: 0.52,
        rear_bulkhead_z_m: -0.76,
        beltline_y_m: 0.85,
        hood_peak_y_m: 0.86,
        nose_y_m: 0.71,
        tail_deck_y_m: 0.84,
        half_width_mid_m: 0.80,
        headlight_x_m: 0.57,
        headlight_y_m: 0.69,
        headlight_z_m: 1.59,
    };

    // 1) Signature wheels: mint-green painted wheel rims + bright chrome domed moon hubcaps.
    let wheel_spec = WheelSpec {
        radius_m: body.wheel_radius_m,
        width_m: body.wheel_width_m,
        tread: TreadStyle::Smooth,
        whitewall: false,
        rim_color: COLOR_MINT_GREEN,
        rim_is_chrome: false,
        hubcap_color: COLOR_CHROME,
        hubcap_is_chrome: true,
        lug_count: 5,
    };
    add_axle_wheels(&mut set, body.half_track_m, body.front_axle_z_m, wheel_spec, false);
    add_axle_wheels(&mut set, body.half_track_m, body.rear_axle_z_m, wheel_spec, false);

    // 2) Sculpted low sleek rounded roadster body shell (open cockpit in the center!).
    add_retro_body_shell(&mut set, &body);

    // 3) Front face: wide smiling oval chrome grille, fender-integrated round chrome headlights,
    //    amber turn signals, subtle hood badge, chrome wrap-around bumpers with overriders.
    add_retro_oval_grille(&mut set, [0.0, 0.49, 1.675], 0.76, 0.24, 0.08, 4);
    for side in [1.0_f32, -1.0_f32] {
        add_headlight_round(
            &mut set,
            [side * body.headlight_x_m, body.headlight_y_m, body.headlight_z_m],
            0.125,
            1.0,
        );
        add_turn_signal(&mut set, [side * 0.56, 0.47, 1.65], 0.040, 1.0);
    }
    add_retro_hood_crest(&mut set, [0.0, 0.76, 1.46], false);

    add_bumper(
        &mut set,
        [0.0, 0.34, 1.72],
        1.64,
        0.105,
        0.095,
        -0.24,
        true,
        true,
        COLOR_CHROME,
    );
    add_bumper(
        &mut set,
        [0.0, 0.34, -1.71],
        1.62,
        0.105,
        0.095,
        0.24,
        true,
        true,
        COLOR_CHROME,
    );

    // 4) Rear vertical oval taillights, license plate, and twin sporty chrome exhaust tips.
    add_retro_taillights_and_plate(&mut set, -1.61, 0.57, 0.62, 0.50, true);

    // 5) Open-top raked wrap-around chrome-framed windshield with center rearview mirror & wipers.
    add_convertible_windshield(&mut set, 0.54, body.beltline_y_m, 1.355);

    // 6) Open cockpit interior: cream/tan lining, cream dashboard, steering wheel, two sculpted
    //    caramel leather bucket seats, and folded caramel leather soft-top tonneau cover!
    add_convertible_interior_and_tonneau(&mut set, INTERIOR_FLOOR_Y_M, body.beltline_y_m);

    // 7) Chrome round door mirrors, door handles, and sleek chrome door molding trim.
    for side in [1.0_f32, -1.0_f32] {
        add_side_mirror(&mut set, [side * 0.68, 0.86, 0.42], side, MirrorStyle::RoundChrome);
        add_door_handle(&mut set, [side * 0.795, 0.76, -0.18], side, true);
        add_capsule_between(
            &mut set.chrome,
            [side * 0.798, 0.72, -0.60],
            [side * 0.798, 0.72, 0.62],
            0.012,
            6,
            2,
            COLOR_CHROME,
        );
        // Chrome cockpit rim trim along top of door beltline.
        add_capsule_between(
            &mut set.chrome,
            [side * 0.72, body.beltline_y_m + 0.01, -0.44],
            [side * 0.72, body.beltline_y_m + 0.01, 0.44],
            0.012,
            6,
            2,
            COLOR_CHROME,
        );
    }

    set.ground_to_zero();
    set
}

/// Build the cheerful bright-yellow retro compact taxi with staggered black-and-yellow
/// checkered flank stripes, bold black rubber window gaskets, winged chrome hood badge,
/// and glowing yellow trapezoidal TAXI roof sign (target approx `[W=1.75, H=1.82, L=3.45]` m).
pub fn build_yellow_retro_taxi() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    let body = RetroBodySpec {
        body_color: COLOR_TAXI_YELLOW,
        interior_trim_color: COLOR_INTERIOR_DARK,
        wheel_radius_m: WHEEL_RADIUS_M,
        wheel_width_m: SEDAN_WHEEL_WIDTH_M,
        half_track_m: 0.72,
        front_axle_z_m: 1.04,
        rear_axle_z_m: -1.00,
        nose_z_m: 1.60,
        tail_z_m: -1.58,
        cowl_z_m: 0.56,
        rear_bulkhead_z_m: -0.82,
        beltline_y_m: 0.95,
        hood_peak_y_m: 0.91,
        nose_y_m: 0.75,
        tail_deck_y_m: 0.90,
        half_width_mid_m: 0.79,
        headlight_x_m: 0.55,
        headlight_y_m: 0.74,
        headlight_z_m: 1.52,
    };

    // 1) Compact retro wheels with dark rubber tires, gunmetal dished rims & silver hubcaps.
    let wheel_spec = WheelSpec {
        radius_m: body.wheel_radius_m,
        width_m: body.wheel_width_m,
        tread: TreadStyle::Smooth,
        whitewall: false,
        rim_color: COLOR_TAXI_RIM_GUNMETAL,
        rim_is_chrome: false,
        hubcap_color: COLOR_ALUMINUM,
        hubcap_is_chrome: true,
        lug_count: 5,
    };
    add_axle_wheels(&mut set, body.half_track_m, body.front_axle_z_m, wheel_spec, false);
    add_axle_wheels(&mut set, body.half_track_m, body.rear_axle_z_m, wheel_spec, false);

    // 2) Sculpted rounded compact yellow body shell.
    add_retro_body_shell(&mut set, &body);

    // 3) Signature 2-row staggered black-and-yellow checkered stripe along BOTH flanks!
    add_taxi_checker_stripes(&mut set, &body);

    // 4) Front face: oval chrome slatted grille, tiny winged chrome hood badge, protruding round
    //    chrome headlights, amber turn signals, sleek chrome front & rear bumpers with overriders.
    add_retro_oval_grille(&mut set, [0.0, 0.53, 1.595], 0.72, 0.24, 0.08, 4);
    for side in [1.0_f32, -1.0_f32] {
        add_headlight_round(
            &mut set,
            [side * body.headlight_x_m, body.headlight_y_m, body.headlight_z_m],
            0.125,
            1.0,
        );
        add_turn_signal(&mut set, [side * 0.54, 0.51, 1.58], 0.042, 1.0);
    }
    add_retro_hood_crest(&mut set, [0.0, 0.81, 1.42], true);

    add_bumper(
        &mut set,
        [0.0, 0.35, 1.645],
        1.60,
        0.095,
        0.090,
        -0.21,
        true,
        true,
        COLOR_CHROME,
    );
    add_bumper(
        &mut set,
        [0.0, 0.35, -1.625],
        1.58,
        0.095,
        0.090,
        0.21,
        true,
        true,
        COLOR_CHROME,
    );

    // 5) Rear taillights, license plate, and chrome exhaust tip.
    add_retro_taillights_and_plate(&mut set, -1.53, 0.56, 0.64, 0.52, false);

    // 6) Visible dark charcoal interior (seats with headrests, rear bench, dashboard, wheel).
    add_dashboard(&mut set, [0.0, 0.83, 0.43], 1.30, 0.26, 0.17, COLOR_INTERIOR_DARK);
    add_steering_wheel(&mut set, [0.30, 0.91, 0.21], 0.16, 0.52);
    for sx in [-0.30_f32, 0.30_f32] {
        add_seat(&mut set, [sx, INTERIOR_FLOOR_Y_M + 0.02, -0.06], 0.44, 0.0, COLOR_SEAT_CHARCOAL, true);
    }
    add_bench_seat(&mut set, [0.0, INTERIOR_FLOOR_Y_M + 0.02, -0.62], 1.14, COLOR_SEAT_CHARCOAL, 0.46);

    // 7) Perky extra-rounded greenhouse framed in bold dark black rubber window gaskets!
    let greenhouse = RetroGreenhouseSpec {
        body_color: COLOR_TAXI_YELLOW,
        belt_y_m: body.beltline_y_m,
        roof_y_m: 1.56,
        roof_crown_y_m: 1.60,
        cowl_z_m: 0.58,
        windshield_top_z_m: 0.28,
        b_pillar_z_m: -0.16,
        roof_rear_z_m: -0.76,
        rear_deck_z_m: -1.20,
        belt_half_w_m: 0.72,
        roof_half_w_m: 0.52,
        gasket_radius_m: 0.024,
        gasket_color: COLOR_CHECKER_BLACK,
        chrome_window_accent: false,
        extra_rounded_rear: true,
    };
    add_retro_greenhouse(&mut set, &greenhouse);

    // 8) Round yellow/chrome side mirrors and chrome door handles.
    for side in [1.0_f32, -1.0_f32] {
        add_painted_retro_mirror(&mut set, [side * 0.67, 0.96, 0.44], side, COLOR_TAXI_YELLOW);
        add_door_handle(&mut set, [side * 0.785, 0.74, -0.04], side, true);
        add_door_handle(&mut set, [side * 0.780, 0.74, -0.56], side, true);
    }

    // 9) Signature glowing yellow rounded trapezoidal TAXI roof sign!
    add_taxi_roof_sign(&mut set, 1.59, 0.02);

    set.ground_to_zero();
    set
}

// ---------------------------------------------------------------------------
// Shared sculpted 3-zone retro body shell (zero wheel clipping, hollow cabin)
// ---------------------------------------------------------------------------

struct RetroBodySpec {
    body_color: [f32; 4],
    interior_trim_color: [f32; 4],
    wheel_radius_m: f32,
    wheel_width_m: f32,
    half_track_m: f32,
    front_axle_z_m: f32,
    rear_axle_z_m: f32,
    nose_z_m: f32,
    tail_z_m: f32,
    cowl_z_m: f32,
    rear_bulkhead_z_m: f32,
    beltline_y_m: f32,
    hood_peak_y_m: f32,
    nose_y_m: f32,
    tail_deck_y_m: f32,
    half_width_mid_m: f32,
    headlight_x_m: f32,
    headlight_y_m: f32,
    headlight_z_m: f32,
}

impl RetroBodySpec {
    /// Smooth lateral half-width contour of the upper flank/beltline at longitudinal station `z_m`.
    fn flank_half_width_at_z(&self, z_m: f32) -> f32 {
        let mid_z = 0.5 * (self.nose_z_m + self.tail_z_m);
        let half_len = (0.5 * (self.nose_z_m - self.tail_z_m)).max(0.5);
        let u = ((z_m - mid_z) / half_len).clamp(-1.0, 1.0);
        // Plump mid-body tapering smoothly toward nose & tail.
        let taper = 1.0 - 0.14 * u * u * u * u;
        self.half_width_mid_m * taper
    }
}

/// Build a fixed-vertex-count (`RING_SEGS`) smooth rounded cross-section ring in the XY plane at `z_m`
/// with independent lower/mid/upper widths and a softly arched top crown.
#[allow(clippy::too_many_arguments)]
fn sculpted_ring_xy(
    z_m: f32,
    y_bot_m: f32,
    y_top_m: f32,
    hw_bot_m: f32,
    hw_mid_m: f32,
    hw_top_m: f32,
    crown_h_m: f32,
) -> Vec<[f32; 3]> {
    let yc = 0.5 * (y_bot_m + y_top_m);
    let hy = (0.5 * (y_top_m - y_bot_m)).max(0.02);
    let mut ring = Vec::with_capacity(RING_SEGS);
    for i in 0..RING_SEGS {
        let a = (i as f32 / RING_SEGS as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        // Superellipse shaping (exponent ~0.68) gives plump rounded shoulders without sharp corners.
        let sx = ca.signum() * ca.abs().powf(0.66);
        let sy = sa.signum() * sa.abs().powf(0.66);
        let hw = if sy >= 0.0 {
            hw_mid_m + (hw_top_m - hw_mid_m) * (sy * sy)
        } else {
            hw_mid_m + (hw_bot_m - hw_mid_m) * (sy * sy)
        };
        let crown = if sy > 0.0 {
            crown_h_m * (1.0 - sx * sx).max(0.0) * sy
        } else {
            0.0
        };
        ring.push([sx * hw, yc + sy * hy + crown, z_m]);
    }
    ring
}

/// Build a fixed-vertex-count smooth circular/elliptical ring in the XY plane around `(cx, cy, z)`.
fn ellipse_ring_xy(cx: f32, cy: f32, z_m: f32, rx: f32, ry: f32) -> Vec<[f32; 3]> {
    let mut ring = Vec::with_capacity(RING_SEGS);
    for i in 0..RING_SEGS {
        let a = (i as f32 / RING_SEGS as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        ring.push([cx + ca * rx, cy + sa * ry, z_m]);
    }
    ring
}

/// Build the 3-zone sculpted retro body shell:
/// - Narrow dark chassis underbody floorpan (strictly inboard of all 4 tires),
/// - Sculpted lofted front hood dome + nose apron + twin bulging front fender/headlight pods,
/// - Hollow open-top cabin tub (curved left/right door flanks + interior trim panels + firewall),
/// - Sculpted lofted rear deck/haunches + tail apron,
/// - 4 body-colored rounded wheel-arch flares with dark recessed wheel wells.
fn add_retro_body_shell(set: &mut VehicleMeshSet, spec: &RetroBodySpec) {
    let inner_tire_x = spec.half_track_m - spec.wheel_width_m * 0.5;
    let chassis_w = (inner_tire_x - 0.05) * 2.0;
    let wheel_top_clear_y = spec.wheel_radius_m * 2.0 + WHEEL_WELL_CLEARANCE_M;
    let z_behind_front = spec.front_axle_z_m - spec.wheel_radius_m - 0.05;
    let z_ahead_rear = spec.rear_axle_z_m + spec.wheel_radius_m + 0.05;
    let z_ahead_front = spec.front_axle_z_m + spec.wheel_radius_m + 0.05;
    let z_behind_rear = spec.rear_axle_z_m - spec.wheel_radius_m - 0.05;

    // 1) Narrow dark underbody frame & cabin floorpan (completely clear of all 4 wheel wells).
    let core_len = (spec.nose_z_m - spec.tail_z_m) - 0.16;
    let core_mid_z = 0.5 * (spec.nose_z_m + spec.tail_z_m);
    add_rounded_box(
        &mut set.matte,
        [0.0, CHASSIS_FLOOR_Y_M + 0.06, core_mid_z],
        [chassis_w, 0.14, core_len],
        0.04,
        1,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    // Wider carpeted cabin floor spanning cleanly between front & rear wheel wells.
    let cabin_floor_len = (z_behind_front - z_ahead_rear).max(0.90);
    let cabin_floor_mid_z = 0.5 * (z_behind_front + z_ahead_rear);
    add_rounded_box(
        &mut set.matte,
        [0.0, CHASSIS_FLOOR_Y_M + 0.07, cabin_floor_mid_z],
        [spec.half_width_mid_m * 1.88, 0.13, cabin_floor_len],
        0.04,
        2,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );
    // Interior cabin floor carpet mat.
    add_rounded_box(
        &mut set.matte,
        [0.0, INTERIOR_FLOOR_Y_M - 0.02, cabin_floor_mid_z],
        [1.30, 0.05, cabin_floor_len - 0.08],
        0.018,
        1,
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );

    // 2) Front Zone: sculpted rounded center hood dome & front nose valance.
    //    Center engine-bay core stays inboard of the front tires (`hw <= inner_tire_x - 0.04`) below
    //    `wheel_top_clear_y`, while the upper curved hood shell spans cleanly above the wheels!
    let front_core_z0 = spec.cowl_z_m - 0.06;
    let front_core_z1 = spec.nose_z_m - 0.06;
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.56, 0.5 * (front_core_z0 + front_core_z1)],
        [chassis_w, 0.44, (front_core_z1 - front_core_z0).max(0.5)],
        0.10,
        2,
        [0.0; 3],
        spec.body_color,
    );
    // Front apron ahead of front tires (supports grille & bumper cleanly down to Y=0.33).
    let r_apron0 = sculpted_ring_xy(z_ahead_front, 0.34, spec.nose_y_m + 0.06, 0.58, 0.69, 0.62, 0.04);
    let r_apron1 = sculpted_ring_xy(spec.nose_z_m - 0.06, 0.35, spec.nose_y_m, 0.54, 0.66, 0.58, 0.035);
    let r_apron2 = sculpted_ring_xy(spec.nose_z_m, 0.40, spec.nose_y_m - 0.08, 0.42, 0.52, 0.45, 0.02);
    add_lofted_sections(&mut set.paint, &[&r_apron0, &r_apron1, &r_apron2], true, spec.body_color);

    // Sculpted upper hood dome loft sweeping smoothly from cowl forward to nose (above tires!).
    let r_hood0 = sculpted_ring_xy(
        spec.cowl_z_m - 0.04,
        wheel_top_clear_y - 0.02,
        spec.beltline_y_m - 0.02,
        spec.half_width_mid_m * 0.96,
        spec.half_width_mid_m * 0.99,
        spec.half_width_mid_m * 0.88,
        0.045,
    );
    let r_hood1 = sculpted_ring_xy(
        spec.cowl_z_m + 0.24,
        wheel_top_clear_y,
        spec.hood_peak_y_m,
        spec.half_width_mid_m * 0.93,
        spec.half_width_mid_m * 0.97,
        spec.half_width_mid_m * 0.84,
        0.060,
    );
    let r_hood2 = sculpted_ring_xy(
        spec.front_axle_z_m,
        wheel_top_clear_y,
        spec.hood_peak_y_m - 0.04,
        spec.half_width_mid_m * 0.89,
        spec.half_width_mid_m * 0.94,
        spec.half_width_mid_m * 0.78,
        0.058,
    );
    let r_hood3 = sculpted_ring_xy(
        spec.front_axle_z_m + 0.30,
        wheel_top_clear_y - 0.06,
        spec.nose_y_m + 0.07,
        spec.half_width_mid_m * 0.82,
        spec.half_width_mid_m * 0.88,
        spec.half_width_mid_m * 0.70,
        0.050,
    );
    let r_hood4 = sculpted_ring_xy(
        spec.nose_z_m - 0.04,
        0.48,
        spec.nose_y_m - 0.02,
        0.54,
        0.64,
        0.52,
        0.032,
    );
    add_lofted_sections(
        &mut set.paint,
        &[&r_hood0, &r_hood1, &r_hood2, &r_hood3, &r_hood4],
        true,
        spec.body_color,
    );

    // 3) Twin sculpted bulging front fender / headlight pods (signature 1960s micro-car curves!).
    //    Keep pod2 strictly above `wheel_top_clear_y` so it arches cleanly over the front tires.
    let pod2_top = spec.beltline_y_m + 0.005;
    let pod2_bot = wheel_top_clear_y;
    let pod2_cy = 0.5 * (pod2_top + pod2_bot);
    let pod2_ry = (0.5 * (pod2_top - pod2_bot)).max(0.065);
    let pod3_bot = (wheel_top_clear_y - 0.04).max(0.66);
    let pod3_cy = 0.5 * (spec.beltline_y_m + pod3_bot);
    let pod3_ry = (0.5 * (spec.beltline_y_m - pod3_bot)).max(0.085);

    for side in [1.0_f32, -1.0_f32] {
        let pod0 = ellipse_ring_xy(
            side * spec.headlight_x_m,
            spec.headlight_y_m,
            spec.headlight_z_m - 0.01,
            0.138,
            0.138,
        );
        let pod1 = ellipse_ring_xy(
            side * (spec.headlight_x_m + 0.045),
            spec.headlight_y_m + 0.025,
            spec.headlight_z_m - 0.14,
            0.165,
            0.145,
        );
        let pod2 = ellipse_ring_xy(
            side * (spec.half_width_mid_m - 0.18),
            pod2_cy,
            spec.front_axle_z_m + 0.04,
            0.170,
            pod2_ry,
        );
        let pod3 = ellipse_ring_xy(
            side * (spec.half_width_mid_m - 0.17),
            pod3_cy,
            spec.cowl_z_m + 0.02,
            0.165,
            pod3_ry,
        );
        add_lofted_sections(
            &mut set.paint,
            &[&pod0, &pod1, &pod2, &pod3],
            true,
            spec.body_color,
        );
    }

    // 4) Middle Cabin Zone: HOLLOW sculpted curved left & right door flanks + inner trim cards.
    //    Spans strictly between the front & rear wheel wells so tires never clip the doors!
    let door_z_pts: [f32; 5] = [
        z_ahead_rear,
        z_ahead_rear + (z_behind_front - z_ahead_rear) * 0.25,
        0.5 * (z_ahead_rear + z_behind_front),
        z_ahead_rear + (z_behind_front - z_ahead_rear) * 0.75,
        z_behind_front,
    ];
    for side in [1.0_f32, -1.0_f32] {
        let mut rings: Vec<Vec<[f32; 3]>> = Vec::with_capacity(door_z_pts.len());
        for &zm in &door_z_pts {
            let outer_x = spec.flank_half_width_at_z(zm);
            let inner_x = outer_x - 0.135;
            let cx = side * 0.5 * (outer_x + inner_x);
            let rx = 0.5 * (outer_x - inner_x);
            let cy = 0.5 * (CHASSIS_FLOOR_Y_M + 0.04 + spec.beltline_y_m);
            let ry = 0.5 * (spec.beltline_y_m - (CHASSIS_FLOOR_Y_M + 0.04));
            let mut ring = Vec::with_capacity(RING_SEGS);
            for i in 0..RING_SEGS {
                let a = (i as f32 / RING_SEGS as f32) * TAU;
                let (sa, ca) = a.sin_cos();
                let sx = ca.signum() * ca.abs().powf(0.62);
                let sy = sa.signum() * sa.abs().powf(0.58);
                // Subtle outward bulge on outer door face for toy-like plumpness.
                let bulge = if sx * side > 0.0 {
                    0.018 * (1.0 - sy * sy).max(0.0) * side
                } else {
                    0.0
                };
                ring.push([cx + sx * rx + bulge, cy + sy * ry, zm]);
            }
            rings.push(ring);
        }
        let ring_refs: Vec<&[[f32; 3]]> = rings.iter().map(|r| r.as_slice()).collect();
        add_lofted_sections(&mut set.paint, &ring_refs, true, spec.body_color);

        // Warm interior door-card trim panel inside the hollow cabin.
        add_rounded_box(
            &mut set.matte,
            [
                side * (spec.half_width_mid_m - 0.145),
                0.5 * (INTERIOR_FLOOR_Y_M + spec.beltline_y_m - 0.04),
                cabin_floor_mid_z,
            ],
            [0.04, (spec.beltline_y_m - INTERIOR_FLOOR_Y_M - 0.08).max(0.28), cabin_floor_len - 0.06],
            0.015,
            1,
            [0.0; 3],
            spec.interior_trim_color,
        );
    }

    // Interior front firewall bulkhead & rear cabin divider wall (closes off engine bay & trunk).
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.5 * (INTERIOR_FLOOR_Y_M + spec.beltline_y_m - 0.06), spec.cowl_z_m - 0.04],
        [1.32, (spec.beltline_y_m - INTERIOR_FLOOR_Y_M - 0.06).max(0.32), 0.08],
        0.025,
        1,
        [0.0; 3],
        spec.interior_trim_color,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, 0.5 * (INTERIOR_FLOOR_Y_M + spec.beltline_y_m - 0.06), spec.rear_bulkhead_z_m + 0.04],
        [1.30, (spec.beltline_y_m - INTERIOR_FLOOR_Y_M - 0.06).max(0.32), 0.08],
        0.025,
        1,
        [0.0; 3],
        spec.interior_trim_color,
    );

    // 5) Rear Zone: sculpted rounded trunk deck, curved rear haunches (above tires!), and tail apron.
    let rear_core_z0 = spec.tail_z_m + 0.08;
    let rear_core_z1 = spec.rear_bulkhead_z_m + 0.04;
    add_rounded_box(
        &mut set.paint,
        [0.0, 0.56, 0.5 * (rear_core_z0 + rear_core_z1)],
        [chassis_w, 0.44, (rear_core_z1 - rear_core_z0).max(0.45)],
        0.10,
        2,
        [0.0; 3],
        spec.body_color,
    );
    // Upper rear deck/haunches starting cleanly overlapped inside the rear door flank (`z_ahead_rear + 0.08`)
    // so there is ZERO slit or gap between the cabin doors and the rear wheel arch!
    let r_rear0 = sculpted_ring_xy(
        z_ahead_rear + 0.08,
        wheel_top_clear_y - 0.03,
        spec.beltline_y_m - 0.005,
        spec.half_width_mid_m * 0.97,
        spec.half_width_mid_m * 1.00,
        spec.half_width_mid_m * 0.90,
        0.035,
    );
    let r_rear_mid = sculpted_ring_xy(
        spec.rear_bulkhead_z_m + 0.06,
        wheel_top_clear_y - 0.02,
        spec.beltline_y_m - 0.005,
        spec.half_width_mid_m * 0.95,
        spec.half_width_mid_m * 0.99,
        spec.half_width_mid_m * 0.88,
        0.042,
    );
    let r_rear1 = sculpted_ring_xy(
        spec.rear_axle_z_m,
        wheel_top_clear_y - 0.015,
        spec.tail_deck_y_m + 0.01,
        spec.half_width_mid_m * 0.92,
        spec.half_width_mid_m * 0.97,
        spec.half_width_mid_m * 0.84,
        0.052,
    );
    let r_rear2 = sculpted_ring_xy(
        z_behind_rear,
        0.38,
        spec.tail_deck_y_m - 0.08,
        0.58,
        0.72,
        0.62,
        0.040,
    );
    let r_rear3 = sculpted_ring_xy(
        spec.tail_z_m + 0.06,
        0.36,
        spec.tail_deck_y_m - 0.16,
        0.54,
        0.66,
        0.56,
        0.032,
    );
    let r_rear4 = sculpted_ring_xy(
        spec.tail_z_m,
        0.42,
        spec.tail_deck_y_m - 0.24,
        0.42,
        0.52,
        0.44,
        0.020,
    );
    add_lofted_sections(
        &mut set.paint,
        &[&r_rear0, &r_rear_mid, &r_rear1, &r_rear2, &r_rear3, &r_rear4],
        true,
        spec.body_color,
    );

    // Sculpted rear fender arch shoulders on both sides seamlessly tying door flank -> rear arch -> tail.
    let rear_pod_top = spec.beltline_y_m;
    let rear_pod_bot = wheel_top_clear_y - 0.01;
    let rear_pod_cy = 0.5 * (rear_pod_top + rear_pod_bot);
    let rear_pod_ry = (0.5 * (rear_pod_top - rear_pod_bot)).max(0.075);
    for side in [1.0_f32, -1.0_f32] {
        let rp0 = ellipse_ring_xy(
            side * (spec.half_width_mid_m - 0.16),
            rear_pod_cy,
            z_ahead_rear + 0.06,
            0.165,
            rear_pod_ry,
        );
        let rp1 = ellipse_ring_xy(
            side * (spec.half_width_mid_m - 0.165),
            rear_pod_cy,
            spec.rear_axle_z_m,
            0.175,
            rear_pod_ry,
        );
        let rp2 = ellipse_ring_xy(
            side * (spec.half_width_mid_m - 0.20),
            rear_pod_cy - 0.04,
            z_behind_rear - 0.02,
            0.155,
            rear_pod_ry + 0.04,
        );
        add_lofted_sections(&mut set.paint, &[&rp0, &rp1, &rp2], true, spec.body_color);
    }

    // 6) Rounded body-colored wheel-arch flares, corner spandrel fills & dark wheel wells on all 4 corners.
    let arch_r = spec.wheel_radius_m + 0.045;
    for axle_z in [spec.front_axle_z_m, spec.rear_axle_z_m] {
        for side in [1.0_f32, -1.0_f32] {
            add_wheel_arch_well(
                set,
                [side * spec.half_track_m, spec.wheel_radius_m, axle_z],
                arch_r,
                spec.wheel_width_m * 0.95,
                0.064,
                side,
                spec.body_color,
                false,
            );
            // Smooth body-colored spandrel fills sealing the curved upper-fore and upper-aft corners
            // between the circular wheel arch flare and the upper fender (strictly outside tire radius!).
            for dz_sign in [-1.0_f32, 1.0_f32] {
                add_sphere(
                    &mut set.paint,
                    [
                        side * (spec.half_width_mid_m - 0.12),
                        spec.wheel_radius_m + 0.315,
                        axle_z + dz_sign * 0.365,
                    ],
                    [0.12, 0.125, 0.125],
                    10,
                    6,
                    [0.0; 3],
                    spec.body_color,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Shared retro front/rear trim sub-assemblies
// ---------------------------------------------------------------------------

/// Append a classic smiling wide-oval chrome-framed horizontal-slat radiator grille.
fn add_retro_oval_grille(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    width_m: f32,
    height_m: f32,
    depth_m: f32,
    slat_count: usize,
) {
    let rx = width_m * 0.5;
    let ry = height_m * 0.5;
    let tube_r = (height_m * 0.085).clamp(0.016, 0.028);

    // 1) Smooth stadium/oval chrome outer frame ring.
    let segs = 28usize;
    let mut ring = Vec::with_capacity(segs);
    let mut back_poly = Vec::with_capacity(segs);
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        // Gently flattened oval (superellipse p=0.82) matching the reference grille smile.
        let ex = ca.signum() * ca.abs().powf(0.84) * rx;
        let ey = sa.signum() * sa.abs().powf(0.84) * ry;
        // Slight wrap-back at outer X corners so the grille hugs the curved nose.
        let z_curve = -0.025 * (ex / rx.max(1e-4)).powi(2);
        ring.push([center[0] + ex, center[1] + ey, center[2] + depth_m * 0.25 + z_curve]);
        back_poly.push([center[0] + ex * 0.96, center[1] + ey * 0.94]);
    }
    add_tube_path(&mut set.chrome, &ring, tube_r, 8, true, false, COLOR_CHROME);

    // 2) Dark recessed oval grille backing cavity.
    add_extruded_profile_z(
        &mut set.matte,
        &back_poly,
        center[2] - depth_m * 0.45,
        center[2] + depth_m * 0.08,
        0.012,
        COLOR_CHASSIS_DARK,
    );

    // 3) Length-matched horizontal chrome slats curving smoothly inside the oval.
    let slats = slat_count.max(1);
    for i in 0..slats {
        let frac = (i as f32 + 1.0) / (slats as f32 + 1.0) * 2.0 - 1.0;
        let sy = center[1] + frac * (ry - tube_r * 1.15);
        let y_norm = (frac.abs()).clamp(0.0, 0.96);
        let half_span = rx * (1.0 - y_norm.powf(2.2)).max(0.08).sqrt() - tube_r * 0.7;
        if half_span <= 0.04 {
            continue;
        }
        let z_mid = center[2] + depth_m * 0.22;
        let z_edge = z_mid - 0.022 * (half_span / rx.max(1e-4)).powi(2);
        let pts = [
            [center[0] - half_span, sy, z_edge],
            [center[0] - half_span * 0.45, sy, z_mid - 0.004],
            [center[0], sy, z_mid],
            [center[0] + half_span * 0.45, sy, z_mid - 0.004],
            [center[0] + half_span, sy, z_edge],
        ];
        add_tube_path(&mut set.chrome, &pts, tube_r * 0.46, 6, false, true, COLOR_CHROME);
    }
}

/// Append a miniature chrome hood badge (simple retro crest or tiny winged taxi emblem).
fn add_retro_hood_crest(set: &mut VehicleMeshSet, pos: [f32; 3], winged: bool) {
    add_sphere(
        &mut set.chrome,
        pos,
        [0.036, 0.018, 0.048],
        10,
        5,
        [0.18, 0.0, 0.0],
        COLOR_CHROME,
    );
    if winged {
        for side in [1.0_f32, -1.0_f32] {
            add_capsule_between(
                &mut set.chrome,
                [pos[0] + side * 0.024, pos[1] + 0.004, pos[2] - 0.005],
                [pos[0] + side * 0.115, pos[1] + 0.012, pos[2] - 0.022],
                0.012,
                6,
                2,
                COLOR_CHROME,
            );
            add_capsule_between(
                &mut set.chrome,
                [pos[0] + side * 0.024, pos[1] - 0.004, pos[2] + 0.006],
                [pos[0] + side * 0.090, pos[1] + 0.002, pos[2] - 0.010],
                0.009,
                6,
                2,
                COLOR_CHROME,
            );
        }
    }
}

/// Append vertical oval chrome-bezeled red/amber taillights, rear license plate, and chrome exhaust.
fn add_retro_taillights_and_plate(
    set: &mut VehicleMeshSet,
    tail_z_m: f32,
    light_x_m: f32,
    light_y_m: f32,
    plate_y_m: f32,
    dual_exhaust: bool,
) {
    for side in [1.0_f32, -1.0_f32] {
        let lx = side * light_x_m;
        // Chrome vertical oval bezel housing
        add_sphere(
            &mut set.chrome,
            [lx, light_y_m, tail_z_m + 0.02],
            [0.056, 0.110, 0.048],
            12,
            6,
            [0.0; 3],
            COLOR_CHROME,
        );
        // Upper red brake/tail lens
        add_sphere(
            &mut set.emissive,
            [lx, light_y_m + 0.032, tail_z_m - 0.010],
            [0.042, 0.056, 0.034],
            10,
            5,
            [0.0; 3],
            COLOR_TAILLIGHT,
        );
        // Lower amber turn indicator lens
        add_sphere(
            &mut set.emissive,
            [lx, light_y_m - 0.044, tail_z_m - 0.008],
            [0.038, 0.036, 0.030],
            10,
            5,
            [0.0; 3],
            COLOR_AMBER_LIGHT,
        );
    }

    // Rear license plate + chrome frame + little chrome trunk latch above it.
    add_rounded_box(
        &mut set.chrome,
        [0.0, plate_y_m, tail_z_m - 0.012],
        [0.34, 0.15, 0.024],
        0.012,
        1,
        [0.0; 3],
        COLOR_CHROME,
    );
    add_rounded_box(
        &mut set.paint,
        [0.0, plate_y_m, tail_z_m - 0.022],
        [0.30, 0.115, 0.016],
        0.006,
        1,
        [0.0; 3],
        COLOR_LICENSE_PLATE,
    );
    add_rounded_box(
        &mut set.chrome,
        [0.0, plate_y_m + 0.13, tail_z_m - 0.010],
        [0.14, 0.032, 0.036],
        0.012,
        1,
        [0.0; 3],
        COLOR_CHROME,
    );

    // Chrome exhaust pipe(s) peeking cleanly under the rear bumper.
    let exhaust_xs: &[f32] = if dual_exhaust { &[-0.38, 0.38] } else { &[-0.40] };
    for &ex in exhaust_xs {
        add_cylinder(
            &mut set.chrome,
            [ex, 0.25, tail_z_m - 0.02],
            0.032,
            0.032,
            0.22,
            10,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            COLOR_CHROME,
        );
        add_cylinder(
            &mut set.matte,
            [ex, 0.25, tail_z_m - 0.125],
            0.023,
            0.023,
            0.02,
            8,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            COLOR_CHASSIS_DARK,
        );
    }
}

// ---------------------------------------------------------------------------
// Curvy hollow greenhouse builder (Compact Blue Sedan & Yellow Retro Taxi)
// ---------------------------------------------------------------------------

struct RetroGreenhouseSpec {
    body_color: [f32; 4],
    belt_y_m: f32,
    roof_y_m: f32,
    roof_crown_y_m: f32,
    cowl_z_m: f32,
    windshield_top_z_m: f32,
    b_pillar_z_m: f32,
    roof_rear_z_m: f32,
    rear_deck_z_m: f32,
    belt_half_w_m: f32,
    roof_half_w_m: f32,
    gasket_radius_m: f32,
    gasket_color: [f32; 4],
    chrome_window_accent: bool,
    extra_rounded_rear: bool,
}

/// Build the curvy hollow micro-sedan/taxi greenhouse:
/// - Sculpted domed roof loft,
/// - Curved A/B/C pillars and arched roof side rails,
/// - Curved multi-segment windshield & rear window glass + two-bay side windows,
/// - Continuous rubber/chrome window gaskets, center rearview mirror, and wipers.
fn add_retro_greenhouse(set: &mut VehicleMeshSet, g: &RetroGreenhouseSpec) {
    let roof_thick = 0.068_f32;
    let crown_h = (g.roof_crown_y_m - g.roof_y_m).max(0.02);

    // 1) Sculpted domed roof shell lofted smoothly front-to-back.
    let z0 = g.windshield_top_z_m + 0.03;
    let z1 = g.windshield_top_z_m - 0.16;
    let z2 = 0.5 * (g.windshield_top_z_m + g.roof_rear_z_m);
    let z3 = g.roof_rear_z_m + 0.14;
    let z4 = g.roof_rear_z_m - 0.04;
    let r0 = sculpted_ring_xy(z0, g.roof_y_m - roof_thick * 0.8, g.roof_y_m - 0.02, g.roof_half_w_m * 0.90, g.roof_half_w_m * 0.92, g.roof_half_w_m * 0.78, crown_h * 0.55);
    let r1 = sculpted_ring_xy(z1, g.roof_y_m - roof_thick, g.roof_y_m + 0.005, g.roof_half_w_m * 0.98, g.roof_half_w_m * 1.02, g.roof_half_w_m * 0.88, crown_h * 0.92);
    let r2 = sculpted_ring_xy(z2, g.roof_y_m - roof_thick, g.roof_y_m + 0.010, g.roof_half_w_m * 1.00, g.roof_half_w_m * 1.04, g.roof_half_w_m * 0.90, crown_h);
    let r3 = sculpted_ring_xy(z3, g.roof_y_m - roof_thick, g.roof_y_m + 0.002, g.roof_half_w_m * 0.98, g.roof_half_w_m * 1.02, g.roof_half_w_m * 0.86, crown_h * 0.88);
    let r4 = sculpted_ring_xy(z4, g.roof_y_m - roof_thick * 0.85, g.roof_y_m - 0.035, g.roof_half_w_m * 0.88, g.roof_half_w_m * 0.90, g.roof_half_w_m * 0.74, crown_h * 0.45);
    add_lofted_sections(&mut set.paint, &[&r0, &r1, &r2, &r3, &r4], true, g.body_color);

    // 2) Curved painted A-pillars, B-pillars, SOLID sculpted C-pillar sail panels, and roof rails.
    for side in [1.0_f32, -1.0_f32] {
        // Plump curved A-pillar sweeping gently from cowl up into the roof rail.
        let a_pts = [
            [side * (g.belt_half_w_m - 0.01), g.belt_y_m - 0.02, g.cowl_z_m],
            [side * (g.belt_half_w_m - 0.06), g.belt_y_m + 0.22, g.cowl_z_m - 0.10],
            [side * (g.roof_half_w_m + 0.05), g.roof_y_m - 0.14, g.windshield_top_z_m + 0.07],
            [side * (g.roof_half_w_m - 0.01), g.roof_y_m - 0.03, g.windshield_top_z_m - 0.03],
        ];
        add_tube_path(&mut set.paint, &a_pts, 0.042, 8, false, true, g.body_color);

        // Slim tumblehome B-pillar separating front & rear door windows.
        let b_pts = [
            [side * (g.belt_half_w_m + 0.01), g.belt_y_m - 0.02, g.b_pillar_z_m],
            [side * (0.5 * (g.belt_half_w_m + g.roof_half_w_m) + 0.02), 0.5 * (g.belt_y_m + g.roof_y_m), g.b_pillar_z_m],
            [side * (g.roof_half_w_m + 0.01), g.roof_y_m - 0.03, g.b_pillar_z_m],
        ];
        add_tube_path(&mut set.paint, &b_pts, 0.032, 8, false, true, g.body_color);

        // SOLID sculpted curved C-pillar sail panel wrapping cleanly from rear side window
        // around the rear corner to the rear window, flowing seamlessly into roof & rear haunch!
        add_solid_c_pillar_sail(set, g, side);

        // Continuous arched roof gutter / side rail tying A -> B -> C pillars cleanly.
        let rail_pts = [
            [side * g.roof_half_w_m, g.roof_y_m - 0.04, g.windshield_top_z_m - 0.02],
            [side * (g.roof_half_w_m + 0.02), g.roof_y_m - 0.02, 0.05],
            [side * (g.roof_half_w_m + 0.02), g.roof_y_m - 0.02, -0.40],
            [side * g.roof_half_w_m, g.roof_y_m - 0.045, g.roof_rear_z_m + 0.02],
        ];
        add_tube_path(&mut set.paint, &rail_pts, 0.036, 8, false, true, g.body_color);
        if g.chrome_window_accent {
            let gutter_pts: Vec<[f32; 3]> = rail_pts
                .iter()
                .map(|&[x, y, z]| [x + side * 0.028, y + 0.008, z])
                .collect();
            add_tube_path(&mut set.chrome, &gutter_pts, 0.011, 6, false, true, COLOR_CHROME);
        }
    }

    // Smooth painted rear beltline deck collar tying the two C-pillar bases cleanly across the rear.
    let rear_collar_pts = [
        [-g.belt_half_w_m, g.belt_y_m - 0.01, g.rear_deck_z_m - 0.04],
        [-g.belt_half_w_m * 0.5, g.belt_y_m - 0.005, g.rear_deck_z_m - 0.08],
        [0.0, g.belt_y_m, g.rear_deck_z_m - 0.09],
        [g.belt_half_w_m * 0.5, g.belt_y_m - 0.005, g.rear_deck_z_m - 0.08],
        [g.belt_half_w_m, g.belt_y_m - 0.01, g.rear_deck_z_m - 0.04],
    ];
    add_tube_path(&mut set.paint, &rear_collar_pts, 0.058, 8, false, true, g.body_color);

    // 3) Curved 4-segment front windshield glass + full perimeter rubber/chrome gasket.
    let ws_segs = 4usize;
    let ws_bot_w = g.belt_half_w_m - 0.04;
    let ws_top_w = g.roof_half_w_m - 0.03;
    let ws_bot_y = g.belt_y_m - 0.01;
    let ws_top_y = g.roof_y_m - 0.05;
    let ws_bow_z = 0.050_f32;
    let mut ws_bot_pts = Vec::with_capacity(ws_segs + 1);
    let mut ws_top_pts = Vec::with_capacity(ws_segs + 1);
    for i in 0..=ws_segs {
        let u = (i as f32 / ws_segs as f32) * 2.0 - 1.0; // -1..+1
        let bow = ws_bow_z * (1.0 - u * u);
        let y_arch = 0.022 * (1.0 - u * u);
        ws_bot_pts.push([u * ws_bot_w, ws_bot_y, g.cowl_z_m + bow]);
        ws_top_pts.push([u * ws_top_w, ws_top_y + y_arch, g.windshield_top_z_m + bow]);
    }
    for i in 0..ws_segs {
        add_window_pane(
            set,
            ws_bot_pts[i],
            ws_top_pts[i],
            ws_top_pts[i + 1],
            ws_bot_pts[i + 1],
            [0.0, 0.45, 1.0],
            COLOR_GLASS_TINT,
        );
    }
    let mut ws_loop = Vec::with_capacity(2 * (ws_segs + 1));
    ws_loop.extend_from_slice(&ws_bot_pts);
    ws_loop.extend(ws_top_pts.iter().rev().copied());
    add_tube_path(&mut set.matte, &ws_loop, g.gasket_radius_m, 8, true, false, g.gasket_color);
    if g.chrome_window_accent {
        let chrome_ws: Vec<[f32; 3]> = ws_loop
            .iter()
            .map(|&[x, y, z]| [x * 0.99, y, z + 0.008])
            .collect();
        add_tube_path(&mut set.chrome, &chrome_ws, 0.009, 6, true, false, COLOR_CHROME);
    }

    // 4) Curved 4-segment rear window glass + perimeter gasket (tucked cleanly into the C-pillar sail panels!).
    let rw_bot_w = g.belt_half_w_m - 0.15;
    let rw_top_w = g.roof_half_w_m - 0.09;
    let rw_bot_y = g.belt_y_m + 0.02;
    let rw_top_y = g.roof_y_m - 0.06;
    let rw_bow_z = -0.045_f32;
    let mut rw_bot_pts = Vec::with_capacity(ws_segs + 1);
    let mut rw_top_pts = Vec::with_capacity(ws_segs + 1);
    for i in 0..=ws_segs {
        let u = (i as f32 / ws_segs as f32) * 2.0 - 1.0;
        let bow = rw_bow_z * (1.0 - u * u);
        let y_arch = 0.020 * (1.0 - u * u);
        rw_bot_pts.push([u * rw_bot_w, rw_bot_y, g.rear_deck_z_m - 0.04 + bow]);
        rw_top_pts.push([u * rw_top_w, rw_top_y + y_arch, g.roof_rear_z_m + bow]);
    }
    for i in 0..ws_segs {
        add_window_pane(
            set,
            rw_bot_pts[i],
            rw_top_pts[i],
            rw_top_pts[i + 1],
            rw_bot_pts[i + 1],
            [0.0, 0.45, -1.0],
            COLOR_GLASS_TINT,
        );
    }
    let mut rw_loop = Vec::with_capacity(2 * (ws_segs + 1));
    rw_loop.extend_from_slice(&rw_bot_pts);
    rw_loop.extend(rw_top_pts.iter().rev().copied());
    add_tube_path(&mut set.matte, &rw_loop, g.gasket_radius_m, 8, true, false, g.gasket_color);

    // 5) Two-bay side windows (front door + rounded rear door) on BOTH +X and -X sides!
    let x_bot = g.belt_half_w_m - 0.005;
    let x_top = g.roof_half_w_m + 0.005;
    let y_bot = g.belt_y_m + 0.01;
    let y_top = g.roof_y_m - 0.06;
    let y_mid_hi = g.belt_y_m + (g.roof_y_m - g.belt_y_m) * 0.62;
    let x_mid_hi = x_bot + (x_top - x_bot) * 0.62;

    for side in [1.0_f32, -1.0_f32] {
        // Front side window bay (follows raked A-pillar to B-pillar).
        let f_bl = [side * x_bot, y_bot, g.b_pillar_z_m + 0.03];
        let f_br = [side * x_bot, y_bot, g.cowl_z_m - 0.05];
        let f_tr = [side * x_top, y_top, g.windshield_top_z_m - 0.02];
        let f_tl = [side * x_top, y_top, g.b_pillar_z_m + 0.03];
        add_window_pane(set, f_bl, f_tl, f_tr, f_br, [side, 0.25, 0.0], COLOR_GLASS_TINT);
        let front_frame = [f_bl, f_tl, f_tr, f_br];
        add_tube_path(&mut set.matte, &front_frame, g.gasket_radius_m * 0.92, 7, true, false, g.gasket_color);

        // Rear side window bay (tucked snugly into the front edge of the solid sculpted C-pillar!).
        let rear_z_bot = g.rear_deck_z_m + 0.22;
        let rear_z_top = g.roof_rear_z_m + 0.14;
        let rear_z_mid = 0.5 * (rear_z_bot + rear_z_top)
            - if g.extra_rounded_rear { 0.07 } else { 0.04 };
        let r_front_bot = [side * x_bot, y_bot, g.b_pillar_z_m - 0.03];
        let r_front_top = [side * x_top, y_top, g.b_pillar_z_m - 0.03];
        let r_rear_top = [side * x_top, y_top - 0.02, rear_z_top];
        let r_rear_mid = [side * (x_mid_hi + 0.01), y_mid_hi, rear_z_mid];
        let r_rear_bot = [side * x_bot, y_bot, rear_z_bot];
        let r_mid_bot = [side * x_bot, y_bot, 0.5 * (g.b_pillar_z_m - 0.03 + rear_z_bot)];

        // Emit rear side window as two clean non-degenerate quads preserving the curved C-pillar arch.
        add_window_pane(
            set,
            r_front_bot,
            r_front_top,
            r_rear_top,
            r_mid_bot,
            [side, 0.25, 0.0],
            COLOR_GLASS_TINT,
        );
        add_window_pane(
            set,
            r_mid_bot,
            r_rear_top,
            r_rear_mid,
            r_rear_bot,
            [side, 0.25, 0.0],
            COLOR_GLASS_TINT,
        );
        let rear_frame = [r_front_bot, r_front_top, r_rear_top, r_rear_mid, r_rear_bot];
        add_tube_path(&mut set.matte, &rear_frame, g.gasket_radius_m * 0.92, 7, true, false, g.gasket_color);
    }

    // 6) Interior center rearview mirror hanging beneath the windshield header.
    add_cylinder_between(
        &mut set.chrome,
        [0.0, g.roof_y_m - 0.05, g.windshield_top_z_m + 0.02],
        [0.0, g.roof_y_m - 0.14, g.windshield_top_z_m + 0.01],
        0.008,
        6,
        true,
        COLOR_CHROME,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, g.roof_y_m - 0.155, g.windshield_top_z_m + 0.01],
        [0.16, 0.052, 0.026],
        0.012,
        1,
        [0.0; 3],
        COLOR_DARK_TRIM,
    );

    // 7) Twin windshield wipers resting neatly at the base of the windshield.
    let rake_rad = (g.cowl_z_m - g.windshield_top_z_m).atan2(g.roof_y_m - g.belt_y_m);
    for pivot_x in [0.24_f32, -0.18_f32] {
        add_wiper(
            set,
            [pivot_x, g.belt_y_m - 0.01, g.cowl_z_m + ws_bow_z * 0.85 + 0.015],
            0.34,
            rake_rad,
            1.12,
        );
    }
}

/// Append a solid, plump sculpted rear C-pillar & quarter sail panel wrapping smoothly from
/// the rear side window around the curved corner to the rear window, flowing seamlessly into
/// both the domed roof above and the rounded rear haunch below.
fn add_solid_c_pillar_sail(set: &mut VehicleMeshSet, g: &RetroGreenhouseSpec, side: f32) {
    let steps = 5usize;
    let mut rings: Vec<Vec<[f32; 3]>> = Vec::with_capacity(steps);
    let rear_side_z_bot = g.rear_deck_z_m + 0.23;
    let rear_side_z_top = g.roof_rear_z_m + 0.15;
    let extra_bulge = if g.extra_rounded_rear { 0.055 } else { 0.028 };

    for k in 0..steps {
        let t = k as f32 / (steps - 1) as f32;
        let arch = (t * PI).sin();
        let y = (g.belt_y_m - 0.04) + t * ((g.roof_y_m - 0.015) - (g.belt_y_m - 0.04));

        // Smooth curved tumblehome + subtle C-pillar sail bow matching the roof and haunch.
        let x_side = (g.belt_half_w_m + 0.01) + t * ((g.roof_half_w_m + 0.01) - (g.belt_half_w_m + 0.01)) + 0.022 * arch;
        let x_back = (g.belt_half_w_m - 0.16) + t * ((g.roof_half_w_m - 0.10) - (g.belt_half_w_m - 0.16));
        let z_front = rear_side_z_bot + t * (rear_side_z_top - rear_side_z_bot) - extra_bulge * arch;
        let z_corner = (g.rear_deck_z_m - 0.06) + t * ((g.roof_rear_z_m - 0.03) - (g.rear_deck_z_m - 0.06)) - (0.045 + extra_bulge) * arch;
        let z_back = (g.rear_deck_z_m - 0.05) + t * ((g.roof_rear_z_m - 0.01) - (g.rear_deck_z_m - 0.05)) - 0.04 * arch;

        let x_mid = x_side * 0.62 + x_back * 0.38;
        let z_mid_side = z_front * 0.45 + z_corner * 0.55;

        // 8-vertex closed curved L-shell cross-section (4 outer skin pts + 4 inner cabin pts).
        let ring = vec![
            [side * x_side, y, z_front],
            [side * (x_side - 0.015), y, z_mid_side],
            [side * x_mid, y, z_corner],
            [side * x_back, y, z_back],
            [side * (x_back - 0.015), y, z_back + 0.085],
            [side * (x_mid - 0.075), y, z_corner + 0.085],
            [side * (x_side - 0.085), y, z_mid_side + 0.045],
            [side * (x_side - 0.085), y, z_front + 0.015],
        ];
        rings.push(ring);
    }

    let refs: Vec<&[[f32; 3]]> = rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.paint, &refs, true, g.body_color);
}

// ---------------------------------------------------------------------------
// Compact Blue Sedan signature: Chrome roof rack + strapped vintage suitcase
// ---------------------------------------------------------------------------

/// Append the chrome tubular roof rack and rounded beige vintage suitcase cinched down
/// with two brown leather luggage straps and tiny chrome buckles.
fn add_vintage_suitcase_and_rack(set: &mut VehicleMeshSet, roof_y_m: f32, z_center_m: f32) {
    // 1) Delicate chrome tubular roof rack resting on 4 stanchions on the domed roof.
    add_roof_rack(set, [0.0, roof_y_m - 0.02, z_center_m], 0.90, 0.96, 0.12, 4);

    // 2) Rounded tan/beige vintage suitcase nestled cleanly on the rack cross-slats.
    let case_w = 0.72_f32;
    let case_h = 0.26_f32;
    let case_l = 0.56_f32;
    let case_cy = roof_y_m + 0.04 + case_h * 0.5;
    add_rounded_box(
        &mut set.matte,
        [0.0, case_cy, z_center_m],
        [case_w, case_h, case_l],
        0.052,
        2,
        [0.0; 3],
        COLOR_SUITCASE_BEIGE,
    );

    // Subtle vintage center lid seam trim ring around the suitcase equator.
    add_rounded_box(
        &mut set.matte,
        [0.0, case_cy, z_center_m],
        [case_w + 0.008, 0.018, case_l + 0.008],
        0.006,
        1,
        [0.0; 3],
        COLOR_SUITCASE_TRIM,
    );

    // 4 stitched leather corner reinforcement patches on the upper corners.
    for sx in [-1.0_f32, 1.0_f32] {
        for sz in [-1.0_f32, 1.0_f32] {
            add_sphere(
                &mut set.matte,
                [
                    sx * (case_w * 0.5 - 0.032),
                    case_cy + case_h * 0.5 - 0.032,
                    z_center_m + sz * (case_l * 0.5 - 0.032),
                ],
                [0.034, 0.032, 0.034],
                8,
                4,
                [0.0; 3],
                COLOR_SUITCASE_TRIM,
            );
        }
    }

    // Leather carry handle on the forward face of the suitcase (+Z).
    let handle_z = z_center_m + case_l * 0.5 + 0.026;
    let handle_pts = [
        [-0.085, case_cy, z_center_m + case_l * 0.5 - 0.01],
        [-0.075, case_cy, handle_z],
        [0.0, case_cy + 0.006, handle_z + 0.01],
        [0.075, case_cy, handle_z],
        [0.085, case_cy, z_center_m + case_l * 0.5 - 0.01],
    ];
    add_tube_path(&mut set.matte, &handle_pts, 0.014, 6, false, true, COLOR_STRAP_BROWN);

    // 3) Two brown leather cinch straps wrapping over the suitcase and tying down to the rack,
    //    complete with shiny chrome top buckles!
    let half_h = case_h * 0.5 + 0.012;
    let half_l = case_l * 0.5 + 0.012;
    for strap_x in [-0.20_f32, 0.20_f32] {
        // Top strap bar
        add_rounded_box(
            &mut set.matte,
            [strap_x, case_cy + half_h, z_center_m],
            [0.046, 0.018, case_l + 0.024],
            0.007,
            1,
            [0.0; 3],
            COLOR_STRAP_BROWN,
        );
        // Front & back vertical strap drops cinching down to the roof rack slats.
        for sz in [-1.0_f32, 1.0_f32] {
            add_rounded_box(
                &mut set.matte,
                [strap_x, case_cy - 0.01, z_center_m + sz * half_l],
                [0.046, case_h + 0.03, 0.018],
                0.007,
                1,
                [0.0; 3],
                COLOR_STRAP_BROWN,
            );
        }
        // Shiny chrome buckle centered on top of each strap.
        add_rounded_box(
            &mut set.chrome,
            [strap_x, case_cy + half_h + 0.008, z_center_m + 0.06],
            [0.056, 0.018, 0.046],
            0.006,
            1,
            [0.0; 3],
            COLOR_CHROME,
        );
    }
}

// ---------------------------------------------------------------------------
// Mint Convertible signature: Chrome wrap-around windshield, caramel seats & tonneau
// ---------------------------------------------------------------------------

/// Append the sleek raked wrap-around chrome-framed windshield for the Mint Convertible.
fn add_convertible_windshield(
    set: &mut VehicleMeshSet,
    cowl_z_m: f32,
    cowl_y_m: f32,
    top_y_m: f32,
) {
    let segs = 4usize;
    let bot_w = 0.69_f32;
    let top_w = 0.58_f32;
    let top_z_center = cowl_z_m - 0.34;
    let wrap_z = 0.11_f32;

    let mut bot_pts = Vec::with_capacity(segs + 1);
    let mut top_pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let u = (i as f32 / segs as f32) * 2.0 - 1.0;
        let z_off = wrap_z * (1.0 - u * u);
        let y_arch = 0.018 * (1.0 - u * u);
        bot_pts.push([u * bot_w, cowl_y_m - 0.01, cowl_z_m - wrap_z + z_off]);
        top_pts.push([u * top_w, top_y_m - 0.018 + y_arch, top_z_center - wrap_z * 0.55 + z_off * 0.55]);
    }

    // Translucent curved wrap-around glass panes.
    for i in 0..segs {
        add_window_pane(
            set,
            bot_pts[i],
            top_pts[i],
            top_pts[i + 1],
            bot_pts[i + 1],
            [0.0, 0.52, 1.0],
            COLOR_GLASS_TINT,
        );
    }

    // Polished tubular chrome wrap-around frame with softly rounded upper corners.
    let mut frame_loop = Vec::with_capacity(segs * 2 + 6);
    frame_loop.extend_from_slice(&bot_pts);
    // Smooth corner transition from right-top to top header
    let rt_mid = [
        top_pts[segs][0] + 0.025,
        top_pts[segs][1] - 0.045,
        top_pts[segs][2] + 0.03,
    ];
    let lt_mid = [
        top_pts[0][0] - 0.025,
        top_pts[0][1] - 0.045,
        top_pts[0][2] + 0.03,
    ];
    frame_loop.push(rt_mid);
    frame_loop.extend(top_pts.iter().rev().copied());
    frame_loop.push(lt_mid);
    add_tube_path(&mut set.chrome, &frame_loop, 0.024, 10, true, false, COLOR_CHROME);

    // Cute small chrome rearview mirror mounted at the top center of the windshield frame.
    let header_mid = top_pts[segs / 2];
    add_cylinder_between(
        &mut set.chrome,
        header_mid,
        [0.0, header_mid[1] - 0.075, header_mid[2] - 0.01],
        0.008,
        6,
        true,
        COLOR_CHROME,
    );
    add_rounded_box(
        &mut set.chrome,
        [0.0, header_mid[1] - 0.09, header_mid[2] - 0.012],
        [0.145, 0.048, 0.024],
        0.012,
        1,
        [0.0; 3],
        COLOR_CHROME,
    );

    // Twin delicate wipers resting at the base of the chrome cowl frame.
    let rake_rad = (cowl_z_m - top_z_center).atan2(top_y_m - cowl_y_m);
    for pivot_x in [0.24_f32, -0.18_f32] {
        add_wiper(set, [pivot_x, cowl_y_m, cowl_z_m - 0.01], 0.34, rake_rad, 1.15);
    }
}

/// Append the Mint Convertible's open recessed cockpit: cream/tan dashboard, steering wheel,
/// center console & gearshift, two sculpted caramel leather bucket seats with curved bolsters,
/// and the plush folded caramel leather soft-top tonneau cover behind the seats!
fn add_convertible_interior_and_tonneau(
    set: &mut VehicleMeshSet,
    floor_y_m: f32,
    belt_y_m: f32,
) {
    // 1) Cream/tan sculpted retro dashboard + tilted steering wheel + center console & gearstick.
    add_dashboard(set, [0.0, 0.75, 0.40], 1.32, 0.25, 0.16, COLOR_CONVERTIBLE_DASH);
    add_steering_wheel(set, [0.32, 0.86, 0.19], 0.16, 0.54);

    // Cream/tan center transmission tunnel + chrome gearshift stick with caramel knob.
    add_rounded_box(
        &mut set.matte,
        [0.0, floor_y_m + 0.09, -0.02],
        [0.20, 0.18, 0.86],
        0.05,
        2,
        [0.0; 3],
        COLOR_SEAT_CREAM,
    );
    add_cylinder_between(
        &mut set.chrome,
        [0.0, floor_y_m + 0.16, 0.12],
        [0.0, floor_y_m + 0.36, 0.07],
        0.010,
        6,
        true,
        COLOR_CHROME,
    );
    add_sphere(
        &mut set.matte,
        [0.0, floor_y_m + 0.38, 0.065],
        [0.026, 0.026, 0.026],
        8,
        4,
        [0.0; 3],
        COLOR_CARAMEL_DARK,
    );

    // 2) Two sculpted caramel leather vintage bucket seats with curved side bolsters.
    for sx in [-0.32_f32, 0.32_f32] {
        // Cushion base
        add_rounded_box(
            &mut set.matte,
            [sx, floor_y_m + 0.10, -0.10],
            [0.48, 0.16, 0.46],
            0.052,
            2,
            [0.0; 3],
            COLOR_CARAMEL_LEATHER,
        );
        // Sculpted reclined backrest peeking above the mint beltline
        add_rounded_box(
            &mut set.matte,
            [sx, floor_y_m + 0.42, -0.30],
            [0.45, 0.54, 0.15],
            0.062,
            2,
            [-0.22, 0.0, 0.0],
            COLOR_CARAMEL_LEATHER,
        );
        // Rounded plush side bolsters on each seat back for authentic roadster sports-seat vibe!
        for bx in [-0.19_f32, 0.19_f32] {
            add_capsule_between(
                &mut set.matte,
                [sx + bx, floor_y_m + 0.22, -0.22],
                [sx + bx * 0.92, floor_y_m + 0.62, -0.32],
                0.055,
                8,
                3,
                COLOR_CARAMEL_DARK,
            );
        }
        // Soft rounded upper shoulder bolster crest across top of each bucket seat
        add_capsule_between(
            &mut set.matte,
            [sx - 0.14, floor_y_m + 0.66, -0.35],
            [sx + 0.14, floor_y_m + 0.66, -0.35],
            0.058,
            8,
            3,
            COLOR_CARAMEL_LEATHER,
        );
    }

    // 3) Folded caramel/tan soft-top tonneau cover tucked neatly in a U-shape behind the seats!
    let tonneau_y = belt_y_m + 0.035;
    let stations: [([f32; 3], f32, [f32; 4]); 9] = [
        ([-0.68, tonneau_y - 0.02, -0.36], 0.052, COLOR_CARAMEL_LEATHER),
        ([-0.68, tonneau_y + 0.01, -0.56], 0.072, COLOR_CARAMEL_LEATHER),
        ([-0.54, tonneau_y + 0.035, -0.74], 0.090, COLOR_CARAMEL_LEATHER),
        ([-0.28, tonneau_y + 0.045, -0.82], 0.098, COLOR_CARAMEL_LEATHER),
        ([0.00, tonneau_y + 0.048, -0.84], 0.100, COLOR_CARAMEL_LEATHER),
        ([0.28, tonneau_y + 0.045, -0.82], 0.098, COLOR_CARAMEL_LEATHER),
        ([0.54, tonneau_y + 0.035, -0.74], 0.090, COLOR_CARAMEL_LEATHER),
        ([0.68, tonneau_y + 0.01, -0.56], 0.072, COLOR_CARAMEL_LEATHER),
        ([0.68, tonneau_y - 0.02, -0.36], 0.052, COLOR_CARAMEL_LEATHER),
    ];
    add_variable_tube_path(&mut set.matte, &stations, 10, true);

    // Secondary tucked leather fold ridge nestled just inside the main folded top roll.
    let inner_fold: [[f32; 3]; 5] = [
        [-0.50, tonneau_y + 0.02, -0.62],
        [-0.26, tonneau_y + 0.03, -0.70],
        [0.00, tonneau_y + 0.032, -0.72],
        [0.26, tonneau_y + 0.03, -0.70],
        [0.50, tonneau_y + 0.02, -0.62],
    ];
    add_tube_path(&mut set.matte, &inner_fold, 0.058, 8, false, true, COLOR_CARAMEL_DARK);

    // Rear tonneau shelf cushion filling cleanly behind the seat backs.
    add_rounded_box(
        &mut set.matte,
        [0.0, belt_y_m - 0.02, -0.68],
        [1.24, 0.12, 0.34],
        0.045,
        2,
        [0.0; 3],
        COLOR_CARAMEL_LEATHER,
    );

    // Miniature chrome snap fasteners along the rear rim of the folded tonneau cover.
    for sx in [-0.46_f32, -0.24, 0.0, 0.24, 0.46] {
        let sz = -0.92 + 0.22 * sx * sx;
        add_sphere(
            &mut set.chrome,
            [sx, tonneau_y + 0.01, sz],
            [0.015, 0.015, 0.015],
            6,
            4,
            [0.0; 3],
            COLOR_CHROME,
        );
    }
}

// ---------------------------------------------------------------------------
// Yellow Retro Taxi signatures: Checkered stripes, painted mirror, glowing roof sign
// ---------------------------------------------------------------------------

/// Append crisp 2-row staggered black-and-yellow checkered taxi stripes hugging BOTH `+X` and `-X`
/// flanks cleanly along the solid curved body from behind the front wheel arch to the rear haunch
/// (never protruding past the curved rear body corner!).
fn add_taxi_checker_stripes(set: &mut VehicleMeshSet, spec: &RetroBodySpec) {
    let z_front = 0.80_f32;
    let z_rear = -1.24_f32;
    let col_count = 22usize;
    let total_len = z_front - z_rear;
    let tile_z = total_len / col_count as f32;
    let tile_h = 0.062_f32;
    let tile_thick = 0.020_f32;
    let y_rows = [0.870_f32, 0.808_f32]; // upper row, lower row (strictly above tire arches!)

    // Tightly track the actual upper-flank contour so front & rear ends tuck cleanly into the curve.
    let stripe_x_at_z = |z: f32| -> f32 {
        let base = spec.flank_half_width_at_z(z);
        // Gentle extra inward wrap past the rear wheel axle & near front fender taper.
        let rear_wrap = if z < -0.96 {
            let t = ((-0.96 - z) / 0.32).clamp(0.0, 1.0);
            0.038 * t * t
        } else {
            0.0
        };
        let front_wrap = if z > 0.64 {
            let t = ((z - 0.64) / 0.24).clamp(0.0, 1.0);
            0.018 * t * t
        } else {
            0.0
        };
        base - rear_wrap - front_wrap
    };

    for side in [1.0_f32, -1.0_f32] {
        for col in 0..col_count {
            let zc = z_front - (col as f32 + 0.5) * tile_z;
            let base_x = stripe_x_at_z(zc);
            let x_fwd = stripe_x_at_z(zc + 0.04);
            let x_aft = stripe_x_at_z(zc - 0.04);
            let yaw = ((x_fwd - x_aft) * side).atan2(0.08);

            for (row_idx, &yc) in y_rows.iter().enumerate() {
                let is_black = (col + row_idx) % 2 == 0;
                // Slightly tuck the upper row inward for tumblehome while keeping tiles crisp & proud.
                let row_in = if row_idx == 0 { 0.004 } else { 0.0 };
                let pos = [side * (base_x + 0.005 - row_in), yc, zc];
                let size = [tile_thick, tile_h * 0.96, tile_z * 0.96];
                if is_black {
                    add_rounded_box(
                        &mut set.matte,
                        pos,
                        size,
                        0.004,
                        1,
                        [0.0, yaw, 0.0],
                        COLOR_CHECKER_BLACK,
                    );
                } else {
                    add_rounded_box(
                        &mut set.paint,
                        pos,
                        size,
                        0.004,
                        1,
                        [0.0, yaw, 0.0],
                        COLOR_TAXI_YELLOW,
                    );
                }
            }
        }
    }
}

/// Append a cute round body-colored retro side mirror with chrome stalk & mirror trim ring.
fn add_painted_retro_mirror(
    set: &mut VehicleMeshSet,
    mount_pos: [f32; 3],
    side_sign_x: f32,
    shell_color: [f32; 4],
) {
    let s = if side_sign_x >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let head = [mount_pos[0] + s * 0.14, mount_pos[1] + 0.08, mount_pos[2] - 0.02];
    add_cylinder_between(&mut set.chrome, mount_pos, head, 0.013, 6, true, COLOR_CHROME);
    add_sphere(&mut set.paint, head, [0.068, 0.062, 0.042], 12, 6, [0.0; 3], shell_color);
    add_torus(
        &mut set.chrome,
        [head[0], head[1], head[2] - 0.028],
        0.052,
        0.009,
        12,
        5,
        [FRAC_PI_2, 0.0, 0.0],
        COLOR_CHROME,
    );
}

/// Append the glowing warm-yellow rounded trapezoidal TAXI sign centered on the roof crown
/// (tapered smoothly on both X and Z via lofted rounded rings to match the reference silhouette).
fn add_taxi_roof_sign(set: &mut VehicleMeshSet, roof_y_m: f32, z_center_m: f32) {
    // Slim dark rubber mounting gasket hugging the domed roof.
    add_rounded_box(
        &mut set.matte,
        [0.0, roof_y_m + 0.008, z_center_m],
        [0.56, 0.032, 0.22],
        0.014,
        1,
        [0.0; 3],
        COLOR_CHECKER_BLACK,
    );

    // Smoothly tapered rounded trapezoid glowing in warm taxi yellow (`set.emissive`).
    let ring_xz = |y_m: f32, hw: f32, hd: f32| -> Vec<[f32; 3]> {
        let mut pts = Vec::with_capacity(RING_SEGS);
        for i in 0..RING_SEGS {
            let a = (i as f32 / RING_SEGS as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            let sx = ca.signum() * ca.abs().powf(0.55);
            let sz = sa.signum() * sa.abs().powf(0.55);
            pts.push([sx * hw, y_m, z_center_m + sz * hd]);
        }
        pts
    };

    let s0 = ring_xz(roof_y_m + 0.018, 0.280, 0.108);
    let s1 = ring_xz(roof_y_m + 0.065, 0.268, 0.102);
    let s2 = ring_xz(roof_y_m + 0.155, 0.228, 0.082);
    let s3 = ring_xz(roof_y_m + 0.195, 0.196, 0.064);
    let s4 = ring_xz(roof_y_m + 0.212, 0.140, 0.040);
    add_lofted_sections(&mut set.emissive, &[&s0, &s1, &s2, &s3, &s4], true, COLOR_TAXI_SIGN_GLOW);
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (all 5 channels, CW winding, grounding, target dims)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::MeshBuffer;

    fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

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

    fn assert_valid_buffer(buf: &MeshBuffer, label: &str) {
        assert!(!buf.is_empty(), "{label}: buffer must not be empty");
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
            let l = dot3(*n, *n).sqrt();
            assert!(
                l.is_finite() && (l - 1.0).abs() < 1e-3,
                "{label}: invalid normal at {i}: len={l}, n={n:?}"
            );
        }
        for tri in buf.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            assert!(
                i0 < buf.positions.len() && i1 < buf.positions.len() && i2 < buf.positions.len(),
                "{label}: out-of-bounds triangle index {tri:?}"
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
            assert!(
                dot3(face, avg_n) < -1e-7,
                "{label}: triangle {tri:?} violates Godot CW front-face winding"
            );
        }
    }

    fn verify_vehicle(set: &VehicleMeshSet, label: &str, target_whl: [f32; 3], tol_whl: [f32; 3]) {
        let names = ["paint", "chrome", "matte", "glass", "emissive"];
        for (buf, ch) in set.buffers().iter().zip(names) {
            assert_valid_buffer(buf, &format!("{label}.{ch}"));
        }
        let (min, max) = set.aabb().expect("vehicle AABB must exist");
        assert!(
            min[1].abs() < 1e-4,
            "{label}: expected grounded min_y ~= 0.0, got {}",
            min[1]
        );
        let dims = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        for axis in 0..3 {
            let diff = (dims[axis] - target_whl[axis]).abs();
            assert!(
                diff <= tol_whl[axis],
                "{label}: axis {axis} dim {:.3}m outside target {:.3}m ± {:.3}m (full dims={dims:?})",
                dims[axis],
                target_whl[axis],
                tol_whl[axis]
            );
        }
    }

    #[test]
    fn compact_blue_sedan_builds_valid_grounded_geometry_near_target_dims() {
        let set = build_compact_blue_sedan();
        verify_vehicle(&set, "compact_blue_sedan", [1.75, 1.88, 3.45], [0.12, 0.10, 0.15]);
        assert!(set.total_triangle_count() > 1500);
    }

    #[test]
    fn mint_convertible_builds_valid_grounded_geometry_near_target_dims() {
        let set = build_mint_convertible();
        verify_vehicle(&set, "mint_convertible", [1.78, 1.38, 3.60], [0.12, 0.10, 0.15]);
        assert!(set.total_triangle_count() > 1500);
    }

    #[test]
    fn yellow_retro_taxi_builds_valid_grounded_geometry_near_target_dims() {
        let set = build_yellow_retro_taxi();
        verify_vehicle(&set, "yellow_retro_taxi", [1.75, 1.82, 3.45], [0.12, 0.10, 0.15]);
        assert!(set.total_triangle_count() > 2000);
    }
}
