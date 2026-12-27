//! Pure-Rust sculpted 3D mesh builders and calibrated geometry constants for Frizzy Foe's
//! articulated trick rides:
//!
//! 1. [`build_trick_scooter_parts`] / [`build_trick_scooter_combined`] — Pro-street anodized teal
//!    & coral stunt scooter with beveled deck, grip tape, rear flex brake, SCS clamp collar,
//!    swept Y-bar riser stem, ribbed grips, front LED accent, and 5-spoke PU wheels.
//! 2. [`build_bmx_bike_parts`] / [`build_bmx_bike_combined`] — Freestyle sunburst-orange &
//!    electric-yellow BMX bike with tubular diamond frame, pivotal saddle, front/rear chrome
//!    grind pegs, top-load CNC stem, 2-piece crossbar handlebars, 3-piece crank/sprocket/pedals,
//!    rear U-brake, drive chain, and knobby spoked wheels.
//!
//! # Coordinate & Rotation Sign Convention (Godot Right-Handed Y-Up)
//! - `+Y` = Up (`Y = 0.0` is ground / bottom of tires).
//! - `+Z` = Forward (front wheel).
//! - `+X` = Left (vehicle left).
//! - `EulerOrder::YXZ` (`Ry * Rx * Rz`):
//!   - `+X` pitch tilts `+Z` nose downward (`-X` lifts `+Z` nose upward).
//!   - `+Y` yaw turns left.
//!   - `+Z` roll tilts `+X` left side upward.
//! - **BMX crank rotation sign**: Under right-handed rotation around `+X`, a point `(0, y, z)`
//!   rotates by angle `alpha` to `(0, y * cos(alpha) - z * sin(alpha), y * sin(alpha) + z * cos(alpha))`.
//!   At `crank_angle_rad == 0.0`, the left pedal starts at `[+BMX_PEDAL_X_M, 0.0, +BMX_CRANK_RADIUS_M]`
//!   and the right pedal at `[-BMX_PEDAL_X_M, 0.0, -BMX_CRANK_RADIUS_M]` relative to `BMX_CRANK_POS_M`.
//!   Therefore, rotating the `crank_pedals` mesh around `+X` by **`-crank_angle_rad`**
//!   ([`BMX_CRANK_MESH_ROT_SIGN`]) places:
//!   - Left pedal at `[+0.13, 0.29 + 0.055 * sin(theta), -0.15 + 0.055 * cos(theta)]`
//!   - Right pedal at `[-0.13, 0.29 - 0.055 * sin(theta), -0.15 - 0.055 * cos(theta)]`
//!
//! # Pivot Invariants
//! - Scooter `frame_deck` and `bars_fork` are authored in headtube-pivot-relative coordinates
//!   (origin at `[0.0, 0.0, SCOOTER_HEADTUBE_Z_M]`) so rotating around local `Y` executes clean
//!   360-degree tailwhips and barspins.
//! - BMX `frame` and `bars_fork` are authored in headtube-pivot-relative coordinates
//!   (origin at `[0.0, 0.0, BMX_HEADTUBE_Z_M]`) so rotating around local `Y` executes clean
//!   360-degree BMX tailwhips and barspins.
//! - All wheels and `crank_pedals` are centered at local `[0.0, 0.0, 0.0]`.
//! - Pure Rust (zero Godot engine imports); testable directly under `cargo test`.

use super::primitives::{
    COLOR_ALUMINUM, COLOR_CHROME, COLOR_DARK_METAL, COLOR_DARK_TRIM,
    COLOR_HEADLIGHT, COLOR_TAILLIGHT, COLOR_TIRE_RUBBER, COLOR_TIRE_SIDEWALL, VehicleMeshSet,
    add_box, add_cylinder, add_cylinder_between, add_extruded_profile_x, add_hemisphere,
    add_rounded_box, add_sphere, add_torus, add_tube_path,
};
use crate::world::mesh_batch::MeshBuffer;
use std::f32::consts::{FRAC_PI_2, TAU};

// ---------------------------------------------------------------------------
// Calibrated Trick Scooter geometry constants
// ---------------------------------------------------------------------------

pub const SCOOTER_WHEEL_RADIUS_M: f32 = 0.11;
pub const SCOOTER_REAR_AXLE_Z_M: f32 = -0.38;
pub const SCOOTER_FRONT_AXLE_Z_M: f32 = 0.36;
pub const SCOOTER_DECK_TOP_Y_M: f32 = 0.13;
pub const SCOOTER_DECK_Z_MIN_M: f32 = -0.34;
pub const SCOOTER_DECK_Z_MAX_M: f32 = 0.22;
pub const SCOOTER_DECK_WIDTH_M: f32 = 0.24;
pub const SCOOTER_HEADTUBE_Z_M: f32 = 0.28;
pub const SCOOTER_HEADTUBE_RAKE_RAD: f32 = 0.15;
pub const SCOOTER_GRIP_LOCAL_L: [f32; 3] = [0.20, 0.68, 0.22];
pub const SCOOTER_GRIP_LOCAL_R: [f32; 3] = [-0.20, 0.68, 0.22];
pub const SCOOTER_BAR_HALF_SPAN_M: f32 = 0.27;
pub const SCOOTER_RIDER_ORIGIN_M: [f32; 3] = [0.0, 0.13, 0.04];
pub const SCOOTER_COLLIDER_HALF_EXTENTS_M: [f32; 3] = [0.28, 0.42, 0.52];

// ---------------------------------------------------------------------------
// Calibrated BMX Bike geometry constants
// ---------------------------------------------------------------------------

pub const BMX_WHEEL_RADIUS_M: f32 = 0.24;
pub const BMX_REAR_AXLE_Z_M: f32 = -0.44;
pub const BMX_FRONT_AXLE_Z_M: f32 = 0.44;
pub const BMX_CRANK_POS_M: [f32; 3] = [0.0, 0.29, -0.15];
pub const BMX_CRANK_RADIUS_M: f32 = 0.055;
pub const BMX_PEDAL_X_M: f32 = 0.13;
/// Multiply `crank_angle_rad` by this sign when setting `CrankPedalsMesh` Godot `rotation.x`.
pub const BMX_CRANK_MESH_ROT_SIGN: f32 = -1.0;
pub const BMX_SADDLE_POS_M: [f32; 3] = [0.0, 0.43, -0.22];
pub const BMX_HEADTUBE_Z_M: f32 = 0.34;
pub const BMX_HEADTUBE_RAKE_RAD: f32 = 0.20;
pub const BMX_GRIP_LOCAL_L: [f32; 3] = [0.21, 0.76, 0.21];
pub const BMX_GRIP_LOCAL_R: [f32; 3] = [-0.21, 0.76, 0.21];
pub const BMX_BAR_HALF_SPAN_M: f32 = 0.29;
pub const BMX_RIDER_ORIGIN_M: [f32; 3] = [0.0, 0.24, 0.02];
pub const BMX_COLLIDER_HALF_EXTENTS_M: [f32; 3] = [0.30, 0.48, 0.70];

// ---------------------------------------------------------------------------
// Stylized palette constants
// ---------------------------------------------------------------------------

const COLOR_SCOOTER_TEAL: [f32; 4] = [0.10, 0.78, 0.76, 1.0];
const COLOR_SCOOTER_TEAL_DARK: [f32; 4] = [0.06, 0.56, 0.58, 1.0];
const COLOR_SCOOTER_CORAL: [f32; 4] = [0.97, 0.36, 0.29, 1.0];
const COLOR_SCOOTER_GRIP_TAPE: [f32; 4] = [0.12, 0.13, 0.15, 1.0];
const COLOR_SCOOTER_STRIPE_CREAM: [f32; 4] = [0.98, 0.94, 0.80, 1.0];

const COLOR_BMX_ORANGE: [f32; 4] = [0.97, 0.43, 0.11, 1.0];
const COLOR_BMX_ORANGE_DARK: [f32; 4] = [0.78, 0.28, 0.07, 1.0];
const COLOR_BMX_YELLOW: [f32; 4] = [1.0, 0.83, 0.16, 1.0];
const COLOR_BMX_GRIP_RUBBER: [f32; 4] = [0.14, 0.15, 0.17, 1.0];
const COLOR_BMX_SADDLE: [f32; 4] = [0.17, 0.18, 0.21, 1.0];

// ---------------------------------------------------------------------------
// Public geometry spec & articulated part containers
// ---------------------------------------------------------------------------

/// Shared geometric contract describing a trick ride's pivot, contact, and rider-mount points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrickRideGeometrySpec {
    pub wheel_radius_m: f32,
    pub rear_axle_z_m: f32,
    pub front_axle_z_m: f32,
    pub headtube_z_m: f32,
    pub headtube_rake_rad: f32,
    pub grip_local_l: [f32; 3],
    pub grip_local_r: [f32; 3],
    pub bar_half_span_m: f32,
    pub rider_origin_m: [f32; 3],
    pub collider_half_extents_m: [f32; 3],
    pub deck_top_y_m: Option<f32>,
    pub deck_z_range_m: Option<[f32; 2]>,
    pub deck_width_m: Option<f32>,
    pub crank_pos_m: Option<[f32; 3]>,
    pub crank_radius_m: Option<f32>,
    pub pedal_x_m: Option<f32>,
    pub saddle_pos_m: Option<[f32; 3]>,
}

/// Canonical geometry specification for the Trick Scooter.
pub const SCOOTER_GEOMETRY_SPEC: TrickRideGeometrySpec = TrickRideGeometrySpec {
    wheel_radius_m: SCOOTER_WHEEL_RADIUS_M,
    rear_axle_z_m: SCOOTER_REAR_AXLE_Z_M,
    front_axle_z_m: SCOOTER_FRONT_AXLE_Z_M,
    headtube_z_m: SCOOTER_HEADTUBE_Z_M,
    headtube_rake_rad: SCOOTER_HEADTUBE_RAKE_RAD,
    grip_local_l: SCOOTER_GRIP_LOCAL_L,
    grip_local_r: SCOOTER_GRIP_LOCAL_R,
    bar_half_span_m: SCOOTER_BAR_HALF_SPAN_M,
    rider_origin_m: SCOOTER_RIDER_ORIGIN_M,
    collider_half_extents_m: SCOOTER_COLLIDER_HALF_EXTENTS_M,
    deck_top_y_m: Some(SCOOTER_DECK_TOP_Y_M),
    deck_z_range_m: Some([SCOOTER_DECK_Z_MIN_M, SCOOTER_DECK_Z_MAX_M]),
    deck_width_m: Some(SCOOTER_DECK_WIDTH_M),
    crank_pos_m: None,
    crank_radius_m: None,
    pedal_x_m: None,
    saddle_pos_m: None,
};

/// Canonical geometry specification for the BMX Bike.
pub const BMX_GEOMETRY_SPEC: TrickRideGeometrySpec = TrickRideGeometrySpec {
    wheel_radius_m: BMX_WHEEL_RADIUS_M,
    rear_axle_z_m: BMX_REAR_AXLE_Z_M,
    front_axle_z_m: BMX_FRONT_AXLE_Z_M,
    headtube_z_m: BMX_HEADTUBE_Z_M,
    headtube_rake_rad: BMX_HEADTUBE_RAKE_RAD,
    grip_local_l: BMX_GRIP_LOCAL_L,
    grip_local_r: BMX_GRIP_LOCAL_R,
    bar_half_span_m: BMX_BAR_HALF_SPAN_M,
    rider_origin_m: BMX_RIDER_ORIGIN_M,
    collider_half_extents_m: BMX_COLLIDER_HALF_EXTENTS_M,
    deck_top_y_m: None,
    deck_z_range_m: None,
    deck_width_m: None,
    crank_pos_m: Some(BMX_CRANK_POS_M),
    crank_radius_m: Some(BMX_CRANK_RADIUS_M),
    pedal_x_m: Some(BMX_PEDAL_X_M),
    saddle_pos_m: Some(BMX_SADDLE_POS_M),
};

/// Articulated mesh parts for the Trick Scooter.
///
/// `frame_deck` and `bars_fork` sit in headtube-pivot-relative coordinates
/// (origin at `[0.0, 0.0, SCOOTER_HEADTUBE_Z_M]`). Both wheels are centered at `[0.0, 0.0, 0.0]`.
#[derive(Debug, Clone)]
pub struct TrickScooterParts {
    pub frame_deck: VehicleMeshSet,
    pub bars_fork: VehicleMeshSet,
    pub front_wheel: VehicleMeshSet,
    pub rear_wheel: VehicleMeshSet,
}

/// Articulated mesh parts for the BMX Bike.
///
/// `frame` and `bars_fork` sit in headtube-pivot-relative coordinates
/// (origin at `[0.0, 0.0, BMX_HEADTUBE_Z_M]`). `crank_pedals` and both wheels
/// are centered at `[0.0, 0.0, 0.0]`.
#[derive(Debug, Clone)]
pub struct BmxBikeParts {
    pub frame: VehicleMeshSet,
    pub bars_fork: VehicleMeshSet,
    pub crank_pedals: VehicleMeshSet,
    pub front_wheel: VehicleMeshSet,
    pub rear_wheel: VehicleMeshSet,
}

/// Return `(left_pedal, right_pedal)` in BMX vehicle-local coordinates for `crank_angle_rad`.
pub fn bmx_pedal_positions_local(crank_angle_rad: f32) -> ([f32; 3], [f32; 3]) {
    let (sa, ca) = crank_angle_rad.sin_cos();
    let dy = BMX_CRANK_RADIUS_M * sa;
    let dz = BMX_CRANK_RADIUS_M * ca;
    let left = [BMX_PEDAL_X_M, BMX_CRANK_POS_M[1] + dy, BMX_CRANK_POS_M[2] + dz];
    let right = [
        -BMX_PEDAL_X_M,
        BMX_CRANK_POS_M[1] - dy,
        BMX_CRANK_POS_M[2] - dz,
    ];
    (left, right)
}

// ---------------------------------------------------------------------------
// Internal constants for detailed part sizing
// ---------------------------------------------------------------------------

const SCOOTER_WHEEL_WIDTH_M: f32 = 0.048;
const SCOOTER_DECK_HEIGHT_M: f32 = 0.042;
const SCOOTER_FORK_HALF_SPACING_M: f32 = 0.038;
const SCOOTER_REAR_DROPOUT_HALF_X_M: f32 = 0.038;
const SCOOTER_GRIP_LEN_M: f32 = 0.128;

const BMX_WHEEL_WIDTH_M: f32 = 0.088;
const BMX_TIRE_CROWN_RADIUS_M: f32 = 0.226;
const BMX_LUG_HEIGHT_M: f32 = 0.014;
const BMX_LUG_ARC_M: f32 = 0.028;
const BMX_SPOKE_COUNT: usize = 16;
const BMX_FORK_HALF_SPACING_M: f32 = 0.058;
const BMX_REAR_DROPOUT_HALF_X_M: f32 = 0.058;
const BMX_PEG_RADIUS_M: f32 = 0.021;
const BMX_PEG_LENGTH_M: f32 = 0.095;
const BMX_GRIP_LEN_M: f32 = 0.130;
const BMX_CRANK_ARM_X_M: f32 = 0.082;
const BMX_SPROCKET_X_M: f32 = -0.062;
const BMX_SPROCKET_RADIUS_M: f32 = 0.068;

// ---------------------------------------------------------------------------
// Trick Scooter builders
// ---------------------------------------------------------------------------

/// Build all articulated mesh parts for the Trick Scooter.
pub fn build_trick_scooter_parts() -> TrickScooterParts {
    TrickScooterParts {
        frame_deck: build_scooter_frame_deck(),
        bars_fork: build_scooter_bars_fork(),
        front_wheel: build_scooter_wheel(),
        rear_wheel: build_scooter_wheel(),
    }
}

/// Build the Trick Scooter assembled into a single vehicle-local `VehicleMeshSet` grounded at `Y = 0`.
pub fn build_trick_scooter_combined() -> VehicleMeshSet {
    let parts = build_trick_scooter_parts();
    let mut combined = VehicleMeshSet::new();
    append_set_offset(&mut combined, &parts.frame_deck, [0.0, 0.0, SCOOTER_HEADTUBE_Z_M]);
    append_set_offset(&mut combined, &parts.bars_fork, [0.0, 0.0, SCOOTER_HEADTUBE_Z_M]);
    append_set_offset(
        &mut combined,
        &parts.front_wheel,
        [0.0, SCOOTER_WHEEL_RADIUS_M, SCOOTER_FRONT_AXLE_Z_M],
    );
    append_set_offset(
        &mut combined,
        &parts.rear_wheel,
        [0.0, SCOOTER_WHEEL_RADIUS_M, SCOOTER_REAR_AXLE_Z_M],
    );
    combined
}

fn build_scooter_frame_deck() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();
    let z_off = SCOOTER_HEADTUBE_Z_M;
    let deck_z_min = SCOOTER_DECK_Z_MIN_M - z_off;
    let deck_z_max = SCOOTER_DECK_Z_MAX_M - z_off;
    let deck_z_mid = (deck_z_min + deck_z_max) * 0.5;
    let deck_len = deck_z_max - deck_z_min;
    let deck_bot_y = SCOOTER_DECK_TOP_Y_M - SCOOTER_DECK_HEIGHT_M;
    let deck_mid_y = deck_bot_y + SCOOTER_DECK_HEIGHT_M * 0.5;

    // Beveled anodized stunt deck extruded as a sleek low-profile slab.
    add_rounded_box(
        &mut set.paint,
        [0.0, deck_mid_y - 0.002, deck_z_mid],
        [SCOOTER_DECK_WIDTH_M, SCOOTER_DECK_HEIGHT_M - 0.004, deck_len],
        0.011,
        2,
        [0.0; 3],
        COLOR_SCOOTER_TEAL,
    );
    // Anodized coral side rail trim bars along deck edges.
    for sx in [-1.0_f32, 1.0_f32] {
        add_rounded_box(
            &mut set.paint,
            [
                sx * (SCOOTER_DECK_WIDTH_M * 0.5 - 0.012),
                deck_mid_y - 0.002,
                deck_z_mid,
            ],
            [0.020, 0.018, deck_len - 0.06],
            0.006,
            1,
            [0.0; 3],
            COLOR_SCOOTER_CORAL,
        );
    }

    // Textured matte grip tape pad flush with SCOOTER_DECK_TOP_Y_M.
    let tape_h = 0.006;
    add_rounded_box(
        &mut set.matte,
        [0.0, SCOOTER_DECK_TOP_Y_M - tape_h * 0.5 - 0.001, deck_z_mid],
        [SCOOTER_DECK_WIDTH_M - 0.022, tape_h, deck_len - 0.026],
        0.003,
        1,
        [0.0; 3],
        COLOR_SCOOTER_GRIP_TAPE,
    );
    // Crisp graphic racing stripes recessed cleanly on grip tape surface.
    add_box(
        &mut set.paint,
        [0.0, SCOOTER_DECK_TOP_Y_M - 0.0005, deck_z_mid - 0.04],
        [0.036, 0.002, deck_len * 0.62],
        [0.0; 3],
        COLOR_SCOOTER_CORAL,
    );
    add_box(
        &mut set.paint,
        [0.042, SCOOTER_DECK_TOP_Y_M - 0.0005, deck_z_mid + 0.02],
        [0.014, 0.002, deck_len * 0.44],
        [0.0; 3],
        COLOR_SCOOTER_STRIPE_CREAM,
    );

    // Forged downtube neck, welded gusset, and CNC headtube sleeve centered at pivot X/Z = 0.
    let neck_prof: [[f32; 2]; 5] = [
        [deck_z_max - 0.055, deck_bot_y + 0.006],
        [deck_z_max - 0.005, deck_bot_y + 0.008],
        [-0.002, 0.215],
        [-0.018, 0.268],
        [deck_z_max - 0.075, SCOOTER_DECK_TOP_Y_M - 0.006],
    ];
    add_extruded_profile_x(&mut set.paint, &neck_prof, -0.026, 0.026, 0.006, COLOR_SCOOTER_TEAL_DARK);
    // Coral side gusset plates framing neck weld.
    for sx in [-1.0_f32, 1.0_f32] {
        add_box(
            &mut set.paint,
            [sx * 0.027, 0.168, deck_z_max - 0.02],
            [0.006, 0.036, 0.088],
            [-0.78, 0.0, 0.0],
            COLOR_SCOOTER_CORAL,
        );
    }
    // Headtube bearing sleeve centered squarely on the steering axis (local X = 0, Z = 0).
    add_cylinder(
        &mut set.chrome,
        [0.0, 0.242, 0.0],
        0.027,
        0.027,
        0.088,
        14,
        [0.0; 3],
        true,
        true,
        COLOR_CHROME,
    );
    for cy in [0.198_f32, 0.286] {
        add_torus(
            &mut set.paint,
            [0.0, cy, 0.0],
            0.029,
            0.006,
            14,
            6,
            [0.0; 3],
            COLOR_SCOOTER_CORAL,
        );
    }

    // Rear dropouts straddling rear wheel + stunt pegs & axle bolt.
    let rear_z = SCOOTER_REAR_AXLE_Z_M - z_off;
    for sx in [-1.0_f32, 1.0_f32] {
        add_rounded_box(
            &mut set.paint,
            [
                sx * (SCOOTER_REAR_DROPOUT_HALF_X_M + 0.008),
                SCOOTER_WHEEL_RADIUS_M,
                (deck_z_min + rear_z) * 0.5,
            ],
            [0.022, 0.044, (deck_z_min - rear_z).abs() + 0.055],
            0.006,
            1,
            [0.0; 3],
            COLOR_SCOOTER_TEAL_DARK,
        );
        // Compact chrome rear stunt peg.
        add_cylinder(
            &mut set.chrome,
            [
                sx * (SCOOTER_REAR_DROPOUT_HALF_X_M + 0.042),
                SCOOTER_WHEEL_RADIUS_M,
                rear_z,
            ],
            0.015,
            0.015,
            0.046,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_CHROME,
        );
    }
    add_cylinder(
        &mut set.chrome,
        [0.0, SCOOTER_WHEEL_RADIUS_M, rear_z],
        0.009,
        0.009,
        0.098,
        8,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_DARK_METAL,
    );

    // Curved rear flex fender brake arching cleanly over the rear wheel down to the reflector.
    let fender_r = SCOOTER_WHEEL_RADIUS_M + 0.016;
    let fender_segs = 12usize;
    let mut fender_pts = Vec::with_capacity(fender_segs + 1);
    for i in 0..=fender_segs {
        let a = 0.25 + (i as f32 / fender_segs as f32) * 2.20;
        let (sa, ca) = a.sin_cos();
        fender_pts.push([
            0.0,
            SCOOTER_WHEEL_RADIUS_M + sa * fender_r,
            rear_z + ca * fender_r,
        ]);
    }
    add_tube_path(&mut set.chrome, &fender_pts, 0.014, 8, false, true, COLOR_CHROME);
    add_rounded_box(
        &mut set.matte,
        [0.0, SCOOTER_WHEEL_RADIUS_M + fender_r + 0.006, rear_z + 0.025],
        [0.046, 0.010, 0.068],
        0.003,
        1,
        [-0.22, 0.0, 0.0],
        COLOR_DARK_TRIM,
    );
    // Tiny glowing rear brake reflector accent mounted on the rear fender tail.
    let ref_a = 2.38_f32;
    let (ref_sa, ref_ca) = ref_a.sin_cos();
    add_rounded_box(
        &mut set.emissive,
        [
            0.0,
            SCOOTER_WHEEL_RADIUS_M + ref_sa * (fender_r + 0.010),
            rear_z + ref_ca * (fender_r + 0.010),
        ],
        [0.028, 0.014, 0.012],
        0.004,
        1,
        [0.75, 0.0, 0.0],
        COLOR_TAILLIGHT,
    );

    set
}

fn build_scooter_bars_fork() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();
    let z_off = SCOOTER_HEADTUBE_Z_M;
    let front_z = SCOOTER_FRONT_AXLE_Z_M - z_off;
    let grip_z = SCOOTER_GRIP_LOCAL_L[2] - z_off;
    let grip_y = SCOOTER_GRIP_LOCAL_L[1];

    // Twin CNC fork blades from front axle up to crown below headtube sleeve.
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder_between(
            &mut set.chrome,
            [sx * SCOOTER_FORK_HALF_SPACING_M, SCOOTER_WHEEL_RADIUS_M, front_z],
            [sx * 0.028, 0.212, 0.0],
            0.013,
            8,
            true,
            COLOR_ALUMINUM,
        );
        // Anodized coral fork accent stripe.
        add_cylinder_between(
            &mut set.paint,
            [sx * 0.036, 0.145, front_z * 0.65],
            [sx * 0.032, 0.195, front_z * 0.18],
            0.015,
            8,
            true,
            COLOR_SCOOTER_CORAL,
        );
    }
    add_rounded_box(
        &mut set.chrome,
        [0.0, 0.205, 0.006],
        [0.078, 0.032, 0.044],
        0.009,
        1,
        [0.0; 3],
        COLOR_CHROME,
    );
    add_cylinder(
        &mut set.chrome,
        [0.0, SCOOTER_WHEEL_RADIUS_M, front_z],
        0.009,
        0.009,
        0.098,
        8,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_DARK_METAL,
    );

    // 3-bolt SCS compression clamp collar on top of headtube sleeve.
    add_cylinder(
        &mut set.chrome,
        [0.0, 0.322, 0.0],
        0.029,
        0.029,
        0.068,
        14,
        [0.0; 3],
        true,
        true,
        COLOR_CHROME,
    );
    for by in [0.300_f32, 0.322, 0.344] {
        add_cylinder(
            &mut set.matte,
            [0.022, by, -0.024],
            0.007,
            0.007,
            0.014,
            6,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_DARK_TRIM,
        );
    }

    // Swept Y-bar riser stem matching SCOOTER_HEADTUBE_RAKE_RAD to exact grip Z at Y = 0.68.
    let stem_base = [0.0, 0.34, 0.0];
    let stem_top = [0.0, grip_y, grip_z];
    add_cylinder_between(
        &mut set.paint,
        stem_base,
        stem_top,
        0.018,
        12,
        true,
        COLOR_SCOOTER_TEAL,
    );
    // Twin angled Y-bar gusset arms stiffening the wide stunt bar.
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder_between(
            &mut set.chrome,
            [0.0, 0.555, grip_z * 0.64],
            [sx * 0.125, grip_y, grip_z],
            0.011,
            8,
            true,
            COLOR_CHROME,
        );
    }

    // Horizontal crossbar reaching full span [-SCOOTER_BAR_HALF_SPAN_M, +SCOOTER_BAR_HALF_SPAN_M].
    let half_span = SCOOTER_BAR_HALF_SPAN_M;
    add_cylinder_between(
        &mut set.paint,
        [-half_span + 0.01, grip_y, grip_z],
        [half_span - 0.01, grip_y, grip_z],
        0.014,
        12,
        true,
        COLOR_SCOOTER_TEAL,
    );

    // Ribbed matte rubber grips centered strictly at SCOOTER_GRIP_LOCAL_L / R + coral bar-end plugs.
    for grip_world in [SCOOTER_GRIP_LOCAL_L, SCOOTER_GRIP_LOCAL_R] {
        let sx = grip_world[0].signum();
        let gx = grip_world[0];
        let grip_center = [gx, grip_y, grip_z];
        add_cylinder(
            &mut set.matte,
            grip_center,
            0.021,
            0.021,
            SCOOTER_GRIP_LEN_M,
            12,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_SCOOTER_GRIP_TAPE,
        );
        // Sculpted grip ribs and inner flange collar.
        for rib in [-0.044_f32, -0.022, 0.0, 0.022, 0.044] {
            add_torus(
                &mut set.matte,
                [gx + rib, grip_y, grip_z],
                0.021,
                0.0035,
                12,
                5,
                [0.0, 0.0, FRAC_PI_2],
                COLOR_DARK_TRIM,
            );
        }
        add_cylinder(
            &mut set.paint,
            [gx - sx * (SCOOTER_GRIP_LEN_M * 0.5 + 0.006), grip_y, grip_z],
            0.026,
            0.026,
            0.012,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_SCOOTER_CORAL,
        );
        // Bar end plug finishing exactly at +/- SCOOTER_BAR_HALF_SPAN_M.
        add_hemisphere(
            &mut set.paint,
            [sx * (half_span - 0.008), grip_y, grip_z],
            0.022,
            0.008,
            10,
            3,
            [0.0, 0.0, -sx * FRAC_PI_2],
            true,
            COLOR_SCOOTER_CORAL,
        );
    }

    // Front stem LED accent badge facing +Z.
    let led_pos = [0.0, 0.56, grip_z * 0.55 + 0.026];
    add_rounded_box(
        &mut set.chrome,
        led_pos,
        [0.046, 0.032, 0.024],
        0.008,
        1,
        [0.0; 3],
        COLOR_CHROME,
    );
    add_hemisphere(
        &mut set.emissive,
        [led_pos[0], led_pos[1], led_pos[2] + 0.010],
        0.013,
        0.008,
        10,
        3,
        [FRAC_PI_2, 0.0, 0.0],
        false,
        COLOR_HEADLIGHT,
    );

    set
}

fn build_scooter_wheel() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();
    let major_r = SCOOTER_WHEEL_RADIUS_M - 0.024;
    let minor_r = 0.024;
    let rim_outer_r = major_r - 0.006;

    // Chunky matte PU tire whose exact outer radius is SCOOTER_WHEEL_RADIUS_M (0.11 m).
    add_torus(
        &mut set.matte,
        [0.0; 3],
        major_r,
        minor_r,
        24,
        10,
        [0.0, 0.0, FRAC_PI_2],
        COLOR_TIRE_RUBBER,
    );
    // Anodized coral outer rim ring for bold contrast.
    add_torus(
        &mut set.paint,
        [0.0; 3],
        rim_outer_r,
        0.010,
        20,
        6,
        [0.0, 0.0, FRAC_PI_2],
        COLOR_SCOOTER_CORAL,
    );
    // 5-spoke CNC alloy core with 1 contrasting cream marker spoke so spin reads clearly.
    for i in 0..5 {
        let ang = (i as f32 / 5.0) * TAU;
        let (sa, ca) = ang.sin_cos();
        let spoke_color = if i == 0 {
            COLOR_SCOOTER_STRIPE_CREAM
        } else {
            COLOR_SCOOTER_TEAL
        };
        add_box(
            &mut set.paint,
            [0.0, ca * (rim_outer_r * 0.52), sa * (rim_outer_r * 0.52)],
            [SCOOTER_WHEEL_WIDTH_M * 0.62, rim_outer_r * 0.88, 0.017],
            [ang, 0.0, 0.0],
            spoke_color,
        );
    }
    // Chrome center bearing hub & axle spacers.
    add_cylinder(
        &mut set.chrome,
        [0.0; 3],
        0.026,
        0.026,
        SCOOTER_WHEEL_WIDTH_M * 0.90,
        14,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_CHROME,
    );
    add_cylinder(
        &mut set.chrome,
        [0.0; 3],
        0.011,
        0.011,
        SCOOTER_WHEEL_WIDTH_M * 1.18,
        10,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_ALUMINUM,
    );
    set
}

// ---------------------------------------------------------------------------
// BMX Bike builders
// ---------------------------------------------------------------------------

/// Build all articulated mesh parts for the BMX Bike.
pub fn build_bmx_bike_parts() -> BmxBikeParts {
    BmxBikeParts {
        frame: build_bmx_frame(),
        bars_fork: build_bmx_bars_fork(),
        crank_pedals: build_bmx_crank_pedals(),
        front_wheel: build_bmx_wheel(false),
        rear_wheel: build_bmx_wheel(true),
    }
}

/// Build the BMX Bike assembled into a single vehicle-local `VehicleMeshSet` grounded at `Y = 0`.
pub fn build_bmx_bike_combined() -> VehicleMeshSet {
    let parts = build_bmx_bike_parts();
    let mut combined = VehicleMeshSet::new();
    append_set_offset(&mut combined, &parts.frame, [0.0, 0.0, BMX_HEADTUBE_Z_M]);
    append_set_offset(&mut combined, &parts.bars_fork, [0.0, 0.0, BMX_HEADTUBE_Z_M]);
    append_set_offset(&mut combined, &parts.crank_pedals, BMX_CRANK_POS_M);
    append_set_offset(
        &mut combined,
        &parts.front_wheel,
        [0.0, BMX_WHEEL_RADIUS_M, BMX_FRONT_AXLE_Z_M],
    );
    append_set_offset(
        &mut combined,
        &parts.rear_wheel,
        [0.0, BMX_WHEEL_RADIUS_M, BMX_REAR_AXLE_Z_M],
    );
    combined
}

fn build_bmx_frame() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();
    let z_off = BMX_HEADTUBE_Z_M;
    let rear_z = BMX_REAR_AXLE_Z_M - z_off;
    let bb_pos = [0.0, BMX_CRANK_POS_M[1], BMX_CRANK_POS_M[2] - z_off];
    let saddle_pos = [0.0, BMX_SADDLE_POS_M[1], BMX_SADDLE_POS_M[2] - z_off];
    let seat_cluster = [0.0, 0.398, saddle_pos[2] + 0.006];

    // Integrated CNC headtube raked rearward toward -Z (bottom clears front tire crown).
    let headtube_bot = [0.0, 0.495, 0.008];
    let headtube_top = [0.0, 0.600, -0.013];
    add_cylinder_between(
        &mut set.paint,
        headtube_bot,
        headtube_top,
        0.025,
        14,
        true,
        COLOR_BMX_YELLOW,
    );
    for cup in [headtube_bot, headtube_top] {
        add_torus(
            &mut set.chrome,
            cup,
            0.028,
            0.006,
            14,
            6,
            [-BMX_HEADTUBE_RAKE_RAD, 0.0, 0.0],
            COLOR_CHROME,
        );
    }

    // Main front triangle: top tube, down tube, seat tube + gusset plates.
    let tt_front = [0.0, 0.582, -0.009];
    let dt_front = [0.0, 0.508, 0.004];
    add_cylinder_between(&mut set.paint, tt_front, seat_cluster, 0.017, 12, true, COLOR_BMX_ORANGE);
    add_cylinder_between(&mut set.paint, dt_front, bb_pos, 0.020, 12, true, COLOR_BMX_ORANGE);
    add_cylinder_between(&mut set.paint, bb_pos, seat_cluster, 0.018, 12, true, COLOR_BMX_ORANGE_DARK);

    // Welded electric-yellow freestyle gusset collar behind headtube.
    let gusset_prof: [[f32; 2]; 4] = [
        [tt_front[2], tt_front[1] - 0.012],
        [dt_front[2], dt_front[1] + 0.008],
        [-0.088, 0.488],
        [-0.095, 0.548],
    ];
    add_extruded_profile_x(&mut set.paint, &gusset_prof, -0.011, 0.011, 0.004, COLOR_BMX_YELLOW);

    // Bottom bracket shell & chrome bearing flange cups.
    add_cylinder(
        &mut set.paint,
        bb_pos,
        0.032,
        0.032,
        0.104,
        14,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_BMX_ORANGE_DARK,
    );
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder(
            &mut set.chrome,
            [sx * 0.056, bb_pos[1], bb_pos[2]],
            0.030,
            0.030,
            0.012,
            14,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_CHROME,
        );
    }

    // Twin chainstays and seatstays clearing fat rear tire sidewalls.
    for sx in [-1.0_f32, 1.0_f32] {
        let chainstay = [
            [sx * 0.036, bb_pos[1], bb_pos[2]],
            [sx * 0.056, 0.268, bb_pos[2] - 0.11],
            [sx * BMX_REAR_DROPOUT_HALF_X_M, BMX_WHEEL_RADIUS_M, rear_z],
        ];
        add_tube_path(&mut set.paint, &chainstay, 0.013, 10, false, true, COLOR_BMX_ORANGE);

        let seatstay = [
            [sx * 0.022, seat_cluster[1] - 0.004, seat_cluster[2]],
            [sx * 0.056, 0.340, rear_z + 0.125],
            [sx * BMX_REAR_DROPOUT_HALF_X_M, BMX_WHEEL_RADIUS_M, rear_z],
        ];
        add_tube_path(&mut set.paint, &seatstay, 0.011, 10, false, true, COLOR_BMX_ORANGE);

        // Rear axle dropout plate & chrome grind peg.
        add_rounded_box(
            &mut set.paint,
            [sx * BMX_REAR_DROPOUT_HALF_X_M, BMX_WHEEL_RADIUS_M, rear_z + 0.014],
            [0.012, 0.044, 0.056],
            0.004,
            1,
            [0.0; 3],
            COLOR_BMX_ORANGE_DARK,
        );
        add_bmx_grind_peg(&mut set, sx, BMX_REAR_DROPOUT_HALF_X_M, BMX_WHEEL_RADIUS_M, rear_z);
    }

    // Drive chain loop connecting right-side (-X) chainring to rear hub cog.
    let chain_x = BMX_SPROCKET_X_M;
    add_cylinder_between(
        &mut set.chrome,
        [chain_x, bb_pos[1] + 0.050, bb_pos[2]],
        [-0.048, BMX_WHEEL_RADIUS_M + 0.026, rear_z],
        0.0055,
        6,
        true,
        COLOR_DARK_METAL,
    );
    add_cylinder_between(
        &mut set.chrome,
        [chain_x, bb_pos[1] - 0.050, bb_pos[2]],
        [-0.048, BMX_WHEEL_RADIUS_M - 0.026, rear_z],
        0.0055,
        6,
        true,
        COLOR_DARK_METAL,
    );

    // Seatstay bridge, rear U-brake caliper arms, pads, and glowing red reflector.
    add_cylinder_between(
        &mut set.paint,
        [-0.052, 0.352, rear_z + 0.140],
        [0.052, 0.352, rear_z + 0.140],
        0.009,
        8,
        true,
        COLOR_BMX_ORANGE_DARK,
    );
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder_between(
            &mut set.chrome,
            [sx * 0.048, 0.352, rear_z + 0.140],
            [sx * 0.042, 0.398, rear_z + 0.115],
            0.007,
            6,
            true,
            COLOR_CHROME,
        );
        add_rounded_box(
            &mut set.matte,
            [sx * 0.042, 0.372, rear_z + 0.125],
            [0.014, 0.014, 0.036],
            0.003,
            1,
            [0.0; 3],
            COLOR_DARK_TRIM,
        );
    }

    // Chrome seatpost clamp, pivotal seatpost, and padded BMX saddle centered at BMX_SADDLE_POS_M.
    add_cylinder(
        &mut set.chrome,
        seat_cluster,
        0.022,
        0.022,
        0.024,
        12,
        [-0.45, 0.0, 0.0],
        true,
        true,
        COLOR_CHROME,
    );
    add_cylinder_between(
        &mut set.chrome,
        seat_cluster,
        [saddle_pos[0], saddle_pos[1] - 0.016, saddle_pos[2]],
        0.014,
        10,
        true,
        COLOR_CHROME,
    );
    // Saddle chrome rails beneath cushion.
    for sx in [-0.026_f32, 0.026] {
        add_cylinder_between(
            &mut set.chrome,
            [sx, saddle_pos[1] - 0.022, saddle_pos[2] - 0.068],
            [sx, saddle_pos[1] - 0.018, saddle_pos[2] + 0.058],
            0.0045,
            6,
            true,
            COLOR_CHROME,
        );
    }
    // Contoured pivotal saddle pad centered exactly at BMX_SADDLE_POS_M.
    add_rounded_box(
        &mut set.matte,
        saddle_pos,
        [0.132, 0.038, 0.210],
        0.016,
        2,
        [-0.08, 0.0, 0.0],
        COLOR_BMX_SADDLE,
    );
    add_rounded_box(
        &mut set.paint,
        [saddle_pos[0], saddle_pos[1] - 0.004, saddle_pos[2] - 0.010],
        [0.136, 0.012, 0.168],
        0.005,
        1,
        [-0.08, 0.0, 0.0],
        COLOR_BMX_YELLOW,
    );
    // Rear red LED reflector tucked cleanly behind the saddle tail.
    add_rounded_box(
        &mut set.emissive,
        [0.0, saddle_pos[1] - 0.010, saddle_pos[2] - 0.108],
        [0.038, 0.018, 0.014],
        0.004,
        1,
        [0.0; 3],
        COLOR_TAILLIGHT,
    );

    set
}

fn build_bmx_bars_fork() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();
    let z_off = BMX_HEADTUBE_Z_M;
    let front_z = BMX_FRONT_AXLE_Z_M - z_off;
    let grip_z = BMX_GRIP_LOCAL_L[2] - z_off;
    let grip_y = BMX_GRIP_LOCAL_L[1];

    // Twin tubular BMX fork blades with forged offset dropouts + front chrome grind pegs.
    for sx in [-1.0_f32, 1.0_f32] {
        let fork_blade = [
            [sx * BMX_FORK_HALF_SPACING_M, BMX_WHEEL_RADIUS_M, front_z],
            [sx * BMX_FORK_HALF_SPACING_M, 0.355, front_z * 0.56],
            [sx * 0.056, 0.470, 0.014],
            [sx * 0.022, 0.488, 0.008],
        ];
        add_tube_path(&mut set.paint, &fork_blade, 0.014, 10, false, true, COLOR_BMX_ORANGE);
        add_rounded_box(
            &mut set.paint,
            [sx * BMX_FORK_HALF_SPACING_M, BMX_WHEEL_RADIUS_M, front_z - 0.008],
            [0.012, 0.042, 0.044],
            0.004,
            1,
            [0.0; 3],
            COLOR_BMX_ORANGE_DARK,
        );
        add_bmx_grind_peg(&mut set, sx, BMX_FORK_HALF_SPACING_M, BMX_WHEEL_RADIUS_M, front_z);
    }

    // Inner steerer column + top-load CNC chrome BMX stem.
    add_cylinder_between(
        &mut set.chrome,
        [0.0, 0.488, 0.008],
        [0.0, 0.625, -0.020],
        0.017,
        12,
        true,
        COLOR_CHROME,
    );
    add_rounded_box(
        &mut set.chrome,
        [0.0, 0.625, -0.010],
        [0.056, 0.036, 0.072],
        0.009,
        2,
        [0.0; 3],
        COLOR_CHROME,
    );
    // Four CNC stem top bolts.
    for sx in [-0.016_f32, 0.016] {
        for sz in [-0.028_f32, 0.010] {
            add_cylinder(
                &mut set.matte,
                [sx, 0.644, sz],
                0.0055,
                0.0055,
                0.008,
                6,
                [0.0; 3],
                true,
                true,
                COLOR_DARK_TRIM,
            );
        }
    }

    // Classic 2-piece BMX riser handlebars sweeping cleanly to exact grip line (Y=0.76, Z=0.21).
    let bar_path = [
        [-BMX_BAR_HALF_SPAN_M + 0.01, grip_y, grip_z],
        [-0.145, grip_y, grip_z],
        [-0.120, 0.742, grip_z + 0.016],
        [-0.068, 0.625, -0.018],
        [0.0, 0.625, -0.012],
        [0.068, 0.625, -0.018],
        [0.120, 0.742, grip_z + 0.016],
        [0.145, grip_y, grip_z],
        [BMX_BAR_HALF_SPAN_M - 0.01, grip_y, grip_z],
    ];
    add_tube_path(&mut set.chrome, &bar_path, 0.013, 10, false, true, COLOR_CHROME);

    // Signature electric-yellow BMX crossbar tying left & right risers cleanly.
    add_cylinder_between(
        &mut set.paint,
        [-0.107, 0.712, -0.089],
        [0.107, 0.712, -0.089],
        0.011,
        10,
        true,
        COLOR_BMX_YELLOW,
    );

    // Flanged ribbed rubber grips centered strictly at BMX_GRIP_LOCAL_L / R + bar-end plugs.
    for grip_world in [BMX_GRIP_LOCAL_L, BMX_GRIP_LOCAL_R] {
        let sx = grip_world[0].signum();
        let gx = grip_world[0];
        add_cylinder(
            &mut set.matte,
            [gx, grip_y, grip_z],
            0.020,
            0.020,
            BMX_GRIP_LEN_M,
            12,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_BMX_GRIP_RUBBER,
        );
        for rib in [-0.046_f32, -0.023, 0.0, 0.023, 0.046] {
            add_torus(
                &mut set.matte,
                [gx + rib, grip_y, grip_z],
                0.020,
                0.0035,
                12,
                5,
                [0.0, 0.0, FRAC_PI_2],
                COLOR_DARK_TRIM,
            );
        }
        // Thick BMX inner flange ring.
        add_cylinder(
            &mut set.matte,
            [gx - sx * (BMX_GRIP_LEN_M * 0.5 + 0.005), grip_y, grip_z],
            0.032,
            0.032,
            0.009,
            14,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_BMX_GRIP_RUBBER,
        );
        // Sunburst orange bar-end plug capping at +/- BMX_BAR_HALF_SPAN_M.
        add_hemisphere(
            &mut set.paint,
            [sx * (BMX_BAR_HALF_SPAN_M - 0.008), grip_y, grip_z],
            0.021,
            0.008,
            10,
            3,
            [0.0, 0.0, -sx * FRAC_PI_2],
            true,
            COLOR_BMX_ORANGE,
        );
    }

    // Compact rear brake lever on right (-X) bar.
    add_rounded_box(
        &mut set.chrome,
        [-0.132, grip_y - 0.012, grip_z + 0.028],
        [0.014, 0.024, 0.036],
        0.005,
        1,
        [0.0; 3],
        COLOR_CHROME,
    );
    add_cylinder_between(
        &mut set.chrome,
        [-0.134, grip_y - 0.014, grip_z + 0.040],
        [-0.205, grip_y - 0.018, grip_z + 0.056],
        0.005,
        6,
        true,
        COLOR_ALUMINUM,
    );

    // Front stem LED badge facing +Z.
    let led_pos = [0.0, 0.625, 0.030];
    add_rounded_box(
        &mut set.chrome,
        led_pos,
        [0.046, 0.030, 0.020],
        0.008,
        1,
        [0.0; 3],
        COLOR_CHROME,
    );
    add_hemisphere(
        &mut set.emissive,
        [led_pos[0], led_pos[1], led_pos[2] + 0.008],
        0.012,
        0.008,
        10,
        3,
        [FRAC_PI_2, 0.0, 0.0],
        false,
        COLOR_HEADLIGHT,
    );

    set
}

fn add_bmx_grind_peg(set: &mut VehicleMeshSet, sx: f32, dropout_x: f32, axle_y: f32, axle_z: f32) {
    let peg_x = sx * (dropout_x + 0.012 + BMX_PEG_LENGTH_M * 0.5);
    add_cylinder(
        &mut set.chrome,
        [peg_x, axle_y, axle_z],
        BMX_PEG_RADIUS_M,
        BMX_PEG_RADIUS_M,
        BMX_PEG_LENGTH_M,
        14,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_CHROME,
    );
    // Subtle dark end cap recess inside peg tip.
    add_torus(
        &mut set.matte,
        [sx * (dropout_x + 0.012 + BMX_PEG_LENGTH_M - 0.004), axle_y, axle_z],
        BMX_PEG_RADIUS_M * 0.72,
        0.004,
        12,
        5,
        [0.0, 0.0, FRAC_PI_2],
        COLOR_DARK_METAL,
    );
}

fn build_bmx_crank_pedals() -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();

    // Chromoly bottom-bracket spindle centered at [0, 0, 0].
    add_cylinder(
        &mut set.chrome,
        [0.0; 3],
        0.014,
        0.014,
        0.180,
        12,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_CHROME,
    );

    // Toothed CNC BMX sprocket/chainring on right drive side (x = BMX_SPROCKET_X_M).
    add_cylinder(
        &mut set.chrome,
        [BMX_SPROCKET_X_M, 0.0, 0.0],
        BMX_SPROCKET_RADIUS_M - 0.008,
        BMX_SPROCKET_RADIUS_M - 0.008,
        0.010,
        24,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_ALUMINUM,
    );
    let teeth_count = 20usize;
    for i in 0..teeth_count {
        let a = (i as f32 / teeth_count as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        let tr = BMX_SPROCKET_RADIUS_M - 0.003;
        add_box(
            &mut set.chrome,
            [BMX_SPROCKET_X_M, ca * tr, sa * tr],
            [0.009, 0.012, 0.009],
            [a, 0.0, 0.0],
            COLOR_CHROME,
        );
    }
    // 5 electric-yellow spider accents on outer chainring face for readable rotation.
    for i in 0..5 {
        let a = (i as f32 / 5.0) * TAU;
        let (sa, ca) = a.sin_cos();
        add_box(
            &mut set.paint,
            [BMX_SPROCKET_X_M - 0.006, ca * 0.032, sa * 0.032],
            [0.005, 0.044, 0.013],
            [a, 0.0, 0.0],
            COLOR_BMX_YELLOW,
        );
    }

    // 3-piece tubular crank arms: left (+X) forward (+Z) at theta=0, right (-X) rear (-Z).
    for (sx, z_dir) in [(1.0_f32, 1.0_f32), (-1.0_f32, -1.0_f32)] {
        let arm_x = sx * BMX_CRANK_ARM_X_M;
        let pedal_z = z_dir * BMX_CRANK_RADIUS_M;
        let pedal_x = sx * BMX_PEDAL_X_M;

        add_cylinder_between(
            &mut set.chrome,
            [arm_x, 0.0, 0.0],
            [arm_x, 0.0, pedal_z],
            0.012,
            10,
            true,
            COLOR_CHROME,
        );
        // Crank boss & pedal spindle.
        add_sphere(&mut set.chrome, [arm_x, 0.0, 0.0], [0.018; 3], 10, 6, [0.0; 3], COLOR_CHROME);
        add_cylinder_between(
            &mut set.chrome,
            [arm_x, 0.0, pedal_z],
            [pedal_x, 0.0, pedal_z],
            0.008,
            8,
            true,
            COLOR_ALUMINUM,
        );

        // Chunky platform BMX pedal centered strictly at [+/- BMX_PEDAL_X_M, 0.0, +/- BMX_CRANK_RADIUS_M].
        add_rounded_box(
            &mut set.matte,
            [pedal_x, 0.0, pedal_z],
            [0.072, 0.022, 0.078],
            0.006,
            1,
            [0.0; 3],
            COLOR_BMX_GRIP_RUBBER,
        );
        add_box(
            &mut set.paint,
            [pedal_x, 0.0, pedal_z + z_dir * 0.036],
            [0.056, 0.010, 0.008],
            [0.0; 3],
            COLOR_BMX_YELLOW,
        );
        // Grip pins along pedal top/bottom edges.
        for px in [-0.022_f32, 0.022] {
            for pz in [-0.024_f32, 0.024] {
                add_cylinder(
                    &mut set.chrome,
                    [pedal_x + px, 0.0, pedal_z + pz],
                    0.003,
                    0.003,
                    0.026,
                    5,
                    [0.0; 3],
                    true,
                    true,
                    COLOR_CHROME,
                );
            }
        }
    }

    set
}

fn build_bmx_wheel(is_rear: bool) -> VehicleMeshSet {
    let mut set = VehicleMeshSet::new();
    let tube_r = BMX_WHEEL_WIDTH_M * 0.48;
    let tire_major_r = BMX_TIRE_CROWN_RADIUS_M - tube_r;

    // Fat matte BMX tire carcass.
    add_torus(
        &mut set.matte,
        [0.0; 3],
        tire_major_r,
        tube_r,
        28,
        10,
        [0.0, 0.0, FRAC_PI_2],
        COLOR_TIRE_RUBBER,
    );

    // 20 staggered knobby lugs whose outermost corners reach exact BMX_WHEEL_RADIUS_M (0.24 m).
    let lug_count = 20usize;
    let lug_outer_r = (BMX_WHEEL_RADIUS_M.powi(2) - (BMX_LUG_ARC_M * 0.5).powi(2)).sqrt();
    let lug_r = lug_outer_r - BMX_LUG_HEIGHT_M * 0.5;
    for i in 0..lug_count {
        let a = (i as f32 / lug_count as f32) * TAU;
        for row in [-1.0_f32, 1.0_f32] {
            let a_off = a + row * 0.06;
            let (so, co) = a_off.sin_cos();
            add_box(
                &mut set.matte,
                [row * 0.020, co * lug_r, so * lug_r],
                [0.032, BMX_LUG_HEIGHT_M, BMX_LUG_ARC_M],
                [a_off, 0.0, 0.0],
                COLOR_TIRE_SIDEWALL,
            );
        }
    }

    // Deep-section anodized electric-yellow BMX rim + dual chrome brake tracks.
    let rim_r = 0.168_f32;
    add_torus(
        &mut set.paint,
        [0.0; 3],
        rim_r,
        0.017,
        24,
        8,
        [0.0, 0.0, FRAC_PI_2],
        COLOR_BMX_YELLOW,
    );
    for sx in [-1.0_f32, 1.0_f32] {
        add_torus(
            &mut set.chrome,
            [sx * 0.018, 0.0, 0.0],
            rim_r + 0.008,
            0.0055,
            24,
            5,
            [0.0, 0.0, FRAC_PI_2],
            COLOR_CHROME,
        );
    }

    // Flanged BMX hub + axle.
    add_cylinder(
        &mut set.chrome,
        [0.0; 3],
        0.022,
        0.022,
        0.072,
        14,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_ALUMINUM,
    );
    for sx in [-1.0_f32, 1.0_f32] {
        add_cylinder(
            &mut set.paint,
            [sx * 0.028, 0.0, 0.0],
            0.030,
            0.030,
            0.008,
            14,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_BMX_ORANGE,
        );
    }
    add_cylinder(
        &mut set.chrome,
        [0.0; 3],
        0.010,
        0.010,
        0.132,
        10,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_CHROME,
    );

    if is_rear {
        // Drive-side (-X) freewheel cassette driver cog aligning with chain.
        add_cylinder(
            &mut set.chrome,
            [-0.044, 0.0, 0.0],
            0.028,
            0.028,
            0.014,
            12,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            COLOR_DARK_METAL,
        );
    }

    // 16 alternating-flange chrome radial spokes + 2 sunburst-orange marker spokes.
    for i in 0..BMX_SPOKE_COUNT {
        let a = (i as f32 / BMX_SPOKE_COUNT as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        let flange_x = if i % 2 == 0 { 0.027_f32 } else { -0.027_f32 };
        let hub_pt = [flange_x, ca * 0.025, sa * 0.025];
        let rim_pt = [0.0, ca * (rim_r - 0.010), sa * (rim_r - 0.010)];
        if i == 0 || i == BMX_SPOKE_COUNT / 2 {
            add_cylinder_between(&mut set.paint, hub_pt, rim_pt, 0.0045, 6, false, COLOR_BMX_ORANGE);
        } else {
            add_cylinder_between(&mut set.chrome, hub_pt, rim_pt, 0.0030, 5, false, COLOR_CHROME);
        }
    }

    set
}

// ---------------------------------------------------------------------------
// Shared assembly helper
// ---------------------------------------------------------------------------

fn append_buf_offset(dst: &mut MeshBuffer, src: &MeshBuffer, offset: [f32; 3]) {
    if src.is_empty() {
        return;
    }
    let start = dst.positions.len();
    dst.append(src);
    for p in &mut dst.positions[start..] {
        p[0] += offset[0];
        p[1] += offset[1];
        p[2] += offset[2];
    }
}

fn append_set_offset(dst: &mut VehicleMeshSet, src: &VehicleMeshSet, offset: [f32; 3]) {
    append_buf_offset(&mut dst.paint, &src.paint, offset);
    append_buf_offset(&mut dst.chrome, &src.chrome, offset);
    append_buf_offset(&mut dst.matte, &src.matte, offset);
    append_buf_offset(&mut dst.glass, &src.glass, offset);
    append_buf_offset(&mut dst.emissive, &src.emissive, offset);
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::rotate_yxz;
    use std::f32::consts::PI;

    fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn len3(v: [f32; 3]) -> f32 {
        dot3(v, v).sqrt()
    }

    fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
        len3(sub3(a, b))
    }

    fn assert_valid_buffer(buf: &MeshBuffer, label: &str) {
        assert!(!buf.is_empty(), "{label}: buffer unexpectedly empty");
        assert_eq!(buf.indices.len() % 3, 0, "{label}: non-triangle index count");
        assert_eq!(buf.positions.len(), buf.normals.len(), "{label}: normal mismatch");
        assert_eq!(buf.positions.len(), buf.uvs.len(), "{label}: uv mismatch");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{label}: color mismatch");

        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite vertex at {i}: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            assert!(
                n[0].is_finite() && n[1].is_finite() && n[2].is_finite(),
                "{label}: non-finite normal at {i}: {n:?}"
            );
            let l = len3(*n);
            assert!((l - 1.0).abs() < 1e-3, "{label}: non-unit normal at {i}: {l}");
        }
        for tri in buf.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            assert!(
                i0 < buf.positions.len() && i1 < buf.positions.len() && i2 < buf.positions.len(),
                "{label}: index out of bounds: {tri:?}"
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
                dot3(face, avg_n) < -1e-7,
                "{label}: triangle {tri:?} is not Godot CW front-facing"
            );
        }
    }

    fn assert_valid_ride_channels(set: &VehicleMeshSet, label: &str) {
        assert_valid_buffer(&set.paint, &format!("{label}.paint"));
        assert_valid_buffer(&set.chrome, &format!("{label}.chrome"));
        assert_valid_buffer(&set.matte, &format!("{label}.matte"));
        assert_valid_buffer(&set.emissive, &format!("{label}.emissive"));
        assert!(set.total_triangle_count() > 200, "{label}: triangle count too low");
    }

    fn assert_wheel_centered(wheel: &VehicleMeshSet, expected_radius_m: f32, label: &str) {
        let (min, max) = wheel.aabb().expect("wheel AABB");
        assert!(
            (min[0] + max[0]).abs() < 0.015,
            "{label}: wheel not X-centered: [{}, {}]",
            min[0],
            max[0]
        );
        assert!(
            (min[1] + max[1]).abs() < 0.005,
            "{label}: wheel not Y-centered: [{}, {}]",
            min[1],
            max[1]
        );
        assert!(
            (min[2] + max[2]).abs() < 0.005,
            "{label}: wheel not Z-centered: [{}, {}]",
            min[2],
            max[2]
        );
        let ry = (max[1] - min[1]) * 0.5;
        let rz = (max[2] - min[2]) * 0.5;
        assert!(
            (ry - expected_radius_m).abs() < 0.010,
            "{label}: wheel Y radius {ry} != {expected_radius_m}"
        );
        assert!(
            (rz - expected_radius_m).abs() < 0.010,
            "{label}: wheel Z radius {rz} != {expected_radius_m}"
        );
    }

    fn filtered_aabb_center(
        buf: &MeshBuffer,
        pred: impl Fn([f32; 3]) -> bool,
    ) -> Option<([f32; 3], [f32; 3], [f32; 3])> {
        let mut iter = buf.positions.iter().copied().filter(|&p| pred(p));
        let first = iter.next()?;
        let mut min = first;
        let mut max = first;
        for p in iter {
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        let center = [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ];
        Some((min, max, center))
    }

    #[test]
    fn trick_scooter_parts_validity_grounding_and_alignment() {
        let parts = build_trick_scooter_parts();
        assert_wheel_centered(&parts.front_wheel, SCOOTER_WHEEL_RADIUS_M, "scooter.front_wheel");
        assert_wheel_centered(&parts.rear_wheel, SCOOTER_WHEEL_RADIUS_M, "scooter.rear_wheel");
        assert_valid_ride_channels(&parts.frame_deck, "scooter.frame_deck");
        assert_valid_ride_channels(&parts.bars_fork, "scooter.bars_fork");

        let combined = build_trick_scooter_combined();
        assert_valid_ride_channels(&combined, "scooter");

        let (min, max) = combined.aabb().expect("scooter AABB");
        assert!(
            min[1] >= -0.015 && min[1] <= 0.015,
            "scooter min_y out of ground range: {}",
            min[1]
        );
        assert!(
            (max[0] - SCOOTER_BAR_HALF_SPAN_M).abs() < 0.010
                && (min[0] + SCOOTER_BAR_HALF_SPAN_M).abs() < 0.010,
            "scooter handlebar span mismatch: x in [{}, {}]",
            min[0],
            max[0]
        );

        // Verify standing deck grip tape top height and Z span in vehicle coordinates.
        let mut deck_world = VehicleMeshSet::new();
        append_set_offset(&mut deck_world, &parts.frame_deck, [0.0, 0.0, SCOOTER_HEADTUBE_Z_M]);
        let (tape_min, tape_max, _) = filtered_aabb_center(&deck_world.matte, |p| {
            p[1] < 0.18 && p[2] >= SCOOTER_DECK_Z_MIN_M - 0.02 && p[2] <= SCOOTER_DECK_Z_MAX_M + 0.02
        })
        .expect("scooter grip tape AABB");
        assert!(
            (tape_max[1] - SCOOTER_DECK_TOP_Y_M).abs() < 0.008,
            "scooter deck top y mismatch: {}",
            tape_max[1]
        );
        assert!(tape_min[2] <= SCOOTER_DECK_Z_MIN_M + 0.03);
        assert!(tape_max[2] >= SCOOTER_DECK_Z_MAX_M - 0.03);
        assert!(
            (tape_max[0] - tape_min[0] - (SCOOTER_DECK_WIDTH_M - 0.022)).abs() < 0.01,
            "scooter grip tape width mismatch: [{}, {}]",
            tape_min[0],
            tape_max[0]
        );

        // Verify left/right grips center cleanly on SCOOTER_GRIP_LOCAL_L and SCOOTER_GRIP_LOCAL_R.
        let mut bars_world = VehicleMeshSet::new();
        append_set_offset(&mut bars_world, &parts.bars_fork, [0.0, 0.0, SCOOTER_HEADTUBE_Z_M]);
        for grip in [SCOOTER_GRIP_LOCAL_L, SCOOTER_GRIP_LOCAL_R] {
            let sx = grip[0].signum();
            let (_, _, center) = filtered_aabb_center(&bars_world.matte, |p| {
                p[1] > 0.60 && p[0] * sx > 0.10
            })
            .expect("scooter grip AABB");
            assert!(
                dist3(center, grip) < 0.010,
                "scooter grip center mismatch: {center:?} vs {grip:?}"
            );
        }
    }

    #[test]
    fn bmx_bike_parts_validity_grounding_and_alignment() {
        let parts = build_bmx_bike_parts();
        assert_wheel_centered(&parts.front_wheel, BMX_WHEEL_RADIUS_M, "bmx.front_wheel");
        assert_wheel_centered(&parts.rear_wheel, BMX_WHEEL_RADIUS_M, "bmx.rear_wheel");
        assert_valid_ride_channels(&parts.frame, "bmx.frame");
        assert_valid_ride_channels(&parts.bars_fork, "bmx.bars_fork");
        assert_valid_buffer(&parts.crank_pedals.paint, "bmx.crank_pedals.paint");
        assert_valid_buffer(&parts.crank_pedals.chrome, "bmx.crank_pedals.chrome");
        assert_valid_buffer(&parts.crank_pedals.matte, "bmx.crank_pedals.matte");

        let combined = build_bmx_bike_combined();
        assert_valid_ride_channels(&combined, "bmx");

        let (min, max) = combined.aabb().expect("bmx AABB");
        assert!(
            min[1] >= -0.015 && min[1] <= 0.015,
            "bmx min_y out of ground range: {}",
            min[1]
        );
        assert!(
            (max[0] - BMX_BAR_HALF_SPAN_M).abs() < 0.010
                && (min[0] + BMX_BAR_HALF_SPAN_M).abs() < 0.010,
            "bmx handlebar span mismatch: x in [{}, {}]",
            min[0],
            max[0]
        );

        // Verify saddle AABB center aligns with BMX_SADDLE_POS_M.
        let mut frame_world = VehicleMeshSet::new();
        append_set_offset(&mut frame_world, &parts.frame, [0.0, 0.0, BMX_HEADTUBE_Z_M]);
        let (_, _, saddle_center) = filtered_aabb_center(&frame_world.matte, |p| {
            p[1] > 0.39 && p[2] > -0.35 && p[2] < -0.09
        })
        .expect("bmx saddle AABB");
        assert!(
            dist3(saddle_center, BMX_SADDLE_POS_M) < 0.012,
            "bmx saddle center misaligned: {saddle_center:?} vs {BMX_SADDLE_POS_M:?}"
        );

        // Verify left/right grips center cleanly on BMX_GRIP_LOCAL_L and BMX_GRIP_LOCAL_R.
        let mut bars_world = VehicleMeshSet::new();
        append_set_offset(&mut bars_world, &parts.bars_fork, [0.0, 0.0, BMX_HEADTUBE_Z_M]);
        for grip in [BMX_GRIP_LOCAL_L, BMX_GRIP_LOCAL_R] {
            let sx = grip[0].signum();
            let (_, _, center) = filtered_aabb_center(&bars_world.matte, |p| {
                p[1] > 0.70 && p[0] * sx > 0.140
            })
            .expect("bmx grip AABB");
            assert!(
                dist3(center, grip) < 0.012,
                "bmx grip center mismatch: {center:?} vs {grip:?}"
            );
        }

        // Verify crank/pedal geometry matches BMX_CRANK_POS_M and rotation sign (-theta around +X).
        let (left_0, right_0) = bmx_pedal_positions_local(0.0);
        assert!(dist3(left_0, [BMX_PEDAL_X_M, BMX_CRANK_POS_M[1], BMX_CRANK_POS_M[2] + BMX_CRANK_RADIUS_M]) < 1e-5);
        assert!(dist3(right_0, [-BMX_PEDAL_X_M, BMX_CRANK_POS_M[1], BMX_CRANK_POS_M[2] - BMX_CRANK_RADIUS_M]) < 1e-5);

        let left_local_0 = [BMX_PEDAL_X_M, 0.0, BMX_CRANK_RADIUS_M];
        let right_local_0 = [-BMX_PEDAL_X_M, 0.0, -BMX_CRANK_RADIUS_M];
        let (_, _, left_center) =
            filtered_aabb_center(&parts.crank_pedals.matte, |p| p[0] > 0.08).expect("left pedal");
        let (_, _, right_center) =
            filtered_aabb_center(&parts.crank_pedals.matte, |p| p[0] < -0.08).expect("right pedal");
        assert!(
            dist3(left_center, left_local_0) < 0.005,
            "left BMX pedal center mismatch: {left_center:?} vs {left_local_0:?}"
        );
        assert!(
            dist3(right_center, right_local_0) < 0.005,
            "right BMX pedal center mismatch: {right_center:?} vs {right_local_0:?}"
        );

        for theta in [0.0_f32, FRAC_PI_2, PI, 3.0 * FRAC_PI_2, 0.73] {
            let (exp_l, exp_r) = bmx_pedal_positions_local(theta);
            let rot_l = rotate_yxz([BMX_CRANK_MESH_ROT_SIGN * theta, 0.0, 0.0], left_local_0);
            let rot_r = rotate_yxz([BMX_CRANK_MESH_ROT_SIGN * theta, 0.0, 0.0], right_local_0);
            let actual_l = [
                BMX_CRANK_POS_M[0] + rot_l[0],
                BMX_CRANK_POS_M[1] + rot_l[1],
                BMX_CRANK_POS_M[2] + rot_l[2],
            ];
            let actual_r = [
                BMX_CRANK_POS_M[0] + rot_r[0],
                BMX_CRANK_POS_M[1] + rot_r[1],
                BMX_CRANK_POS_M[2] + rot_r[2],
            ];
            assert!(
                dist3(actual_l, exp_l) < 1e-5,
                "left pedal mismatch at theta={theta}: {actual_l:?} vs {exp_l:?}"
            );
            assert!(
                dist3(actual_r, exp_r) < 1e-5,
                "right pedal mismatch at theta={theta}: {actual_r:?} vs {exp_r:?}"
            );
        }
    }

    #[test]
    fn geometry_specs_match_constants() {
        assert_eq!(SCOOTER_GEOMETRY_SPEC.wheel_radius_m, SCOOTER_WHEEL_RADIUS_M);
        assert_eq!(SCOOTER_GEOMETRY_SPEC.headtube_z_m, SCOOTER_HEADTUBE_Z_M);
        assert_eq!(SCOOTER_GEOMETRY_SPEC.deck_top_y_m, Some(SCOOTER_DECK_TOP_Y_M));
        assert_eq!(SCOOTER_GEOMETRY_SPEC.deck_z_range_m, Some([SCOOTER_DECK_Z_MIN_M, SCOOTER_DECK_Z_MAX_M]));
        assert_eq!(SCOOTER_GEOMETRY_SPEC.deck_width_m, Some(SCOOTER_DECK_WIDTH_M));
        assert_eq!(BMX_GEOMETRY_SPEC.wheel_radius_m, BMX_WHEEL_RADIUS_M);
        assert_eq!(BMX_GEOMETRY_SPEC.headtube_z_m, BMX_HEADTUBE_Z_M);
        assert_eq!(BMX_GEOMETRY_SPEC.crank_pos_m, Some(BMX_CRANK_POS_M));
        assert_eq!(BMX_GEOMETRY_SPEC.crank_radius_m, Some(BMX_CRANK_RADIUS_M));
        assert_eq!(BMX_GEOMETRY_SPEC.pedal_x_m, Some(BMX_PEDAL_X_M));
        assert_eq!(BMX_GEOMETRY_SPEC.saddle_pos_m, Some(BMX_SADDLE_POS_M));
    }
}
