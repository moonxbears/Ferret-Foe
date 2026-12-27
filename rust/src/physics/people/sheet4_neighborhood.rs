//! Pure-Rust, Godot-free stylized 3D character builders for Reference Sheet 4
//! (Neighborhood, School & Summer):
//!
//! 1. [`build_skater_boy`] — Teen with backwards red cap, graphic tee, cuffed jeans, and skateboard.
//! 2. [`build_yellow_raincoat_girl`] — Kid with twin pigtails, glossy yellow raincoat & hood, navy
//!    leggings, and yellow rubber rain boots.
//! 3. [`build_mint_tracksuit_grandma`] — Elder with curly silver bun, white sun visor, pearl studs,
//!    pastel mint zip-up tracksuit, and cheerful left-hand wave.
//! 4. [`build_varsity_jacket_teen`] — Teen with brown pompadour, red-and-cream varsity letterman
//!    jacket, right hand on hip, and left hand sipping a striped soda cup through a bent straw.
//! 5. [`build_backpack_glasses_kid`] — Kid with messy brown tufts, thick round glasses, kelly-green
//!    pullover hoodie, brown school backpack with chest-gripped straps, denim shorts, and sneakers.
//! 6. [`build_sunhat_sundress_woman`] — Adult with chestnut wavy bob, wide-brim woven straw sunhat,
//!    sleeveless coral scoop-neck A-line sundress, and tan strappy sandals.
//!
//! # Coordinate & Grounding Invariants
//! - `+Z` forward (face direction), `+Y` up, `+X` character LEFT (viewer right), `-X` character
//!   RIGHT (viewer left).
//! - All dimensions in meters (`_M`), angles in radians (`_RAD`), colors in perceptual sRGB.
//! - Every builder finishes with [`PersonMeshSet::ground_to_zero`] so `min_y == 0.0`.

use crate::physics::people::primitives::{
    ArmPoseSpec, BodyProportion, COLOR_EYE_BROWN, COLOR_GOLD_METAL, COLOR_SILVER_METAL,
    COLOR_WHITE_SOLE, CharacterBaseSpec, CharacterRig, EyeStyle, FaceSpec, GlassesStyle, HairStyle,
    HandPose, HatStyle, LapelStyle, LegPose, MouthStyle, PantsStyle, PersonBone, PersonMeshSet,
    SKIN_FAIR,
    SKIN_LIGHT_WARM, ShoeStyle, SleeveLength, add_backpack, add_capsule_between, add_cylinder,
    add_cylinder_between, add_earrings, add_glasses, add_hair, add_hat,
    add_hoodie_pocket_and_strings, add_lofted_sections, add_open_jacket_lapels, add_rounded_box,
    add_sphere, add_torus, add_tube_path, add_variable_tube_path, build_base_character,
    head_surface_point, shade_color, torso_ellipse_at,
};
use std::f32::consts::{FRAC_PI_2, TAU};

// ---------------------------------------------------------------------------
// Sheet 4 Color Palette (perceptual sRGB)
// ---------------------------------------------------------------------------

const COLOR_HAIR_CHESTNUT: [f32; 4] = [0.39, 0.24, 0.14, 1.0];
const COLOR_HAIR_WARM_BROWN: [f32; 4] = [0.43, 0.26, 0.15, 1.0];
const COLOR_HAIR_POMPADOUR: [f32; 4] = [0.36, 0.21, 0.12, 1.0];
const COLOR_HAIR_SILVER: [f32; 4] = [0.87, 0.89, 0.91, 1.0];
const COLOR_BROW_BROWN: [f32; 4] = [0.33, 0.19, 0.11, 1.0];
const COLOR_BROW_SILVER: [f32; 4] = [0.70, 0.72, 0.75, 1.0];

// Skater Boy
const COLOR_CAP_RED: [f32; 4] = [0.85, 0.24, 0.22, 1.0];
const COLOR_CAP_VISOR_RED: [f32; 4] = [0.74, 0.19, 0.18, 1.0];
const COLOR_TEE_CREAM: [f32; 4] = [0.95, 0.94, 0.90, 1.0];
const COLOR_TEE_GRAPHIC_TAUPE: [f32; 4] = [0.73, 0.66, 0.59, 1.0];
const COLOR_JEANS_INDIGO: [f32; 4] = [0.26, 0.41, 0.61, 1.0];
const COLOR_JEANS_CUFF_LIGHT: [f32; 4] = [0.48, 0.60, 0.76, 1.0];
const COLOR_SKATE_SHOE_NAVY: [f32; 4] = [0.24, 0.34, 0.52, 1.0];
const COLOR_DECK_MAPLE: [f32; 4] = [0.78, 0.57, 0.35, 1.0];
const COLOR_DECK_EDGE_PLY: [f32; 4] = [0.58, 0.38, 0.22, 1.0];
const COLOR_GRIP_TAPE: [f32; 4] = [0.20, 0.20, 0.22, 1.0];
const COLOR_WHEEL_URETHANE: [f32; 4] = [0.94, 0.91, 0.82, 1.0];
const COLOR_WHEEL_HUB: [f32; 4] = [0.48, 0.45, 0.41, 1.0];

// Yellow Raincoat Girl
const COLOR_RAINCOAT_YELLOW: [f32; 4] = [0.98, 0.77, 0.08, 1.0];
const COLOR_RAINCOAT_LINING: [f32; 4] = [0.92, 0.69, 0.14, 1.0];
const COLOR_RAINCOAT_BUTTON: [f32; 4] = [0.85, 0.61, 0.06, 1.0];
const COLOR_NAVY_LEGGINGS: [f32; 4] = [0.18, 0.25, 0.39, 1.0];
const COLOR_RAINBOOT_TRIM: [f32; 4] = [0.99, 0.85, 0.24, 1.0];
const COLOR_PIGTAIL_TIE: [f32; 4] = [0.88, 0.30, 0.28, 1.0];

// Mint Tracksuit Grandma
const COLOR_MINT_JACKET: [f32; 4] = [0.62, 0.81, 0.74, 1.0];
const COLOR_MINT_TRIM: [f32; 4] = [0.54, 0.73, 0.66, 1.0];
const COLOR_MINT_PANTS: [f32; 4] = [0.60, 0.79, 0.72, 1.0];
const COLOR_MINT_STRIPE: [f32; 4] = [0.87, 0.94, 0.91, 1.0];
const COLOR_VISOR_WHITE: [f32; 4] = [0.96, 0.97, 0.96, 1.0];
const COLOR_PEARL_WHITE: [f32; 4] = [0.96, 0.95, 0.92, 1.0];

// Varsity Jacket Teen
const COLOR_VARSITY_RED: [f32; 4] = [0.76, 0.21, 0.19, 1.0];
const COLOR_VARSITY_CREAM: [f32; 4] = [0.93, 0.90, 0.82, 1.0];
const COLOR_JEANS_MEDIUM: [f32; 4] = [0.29, 0.44, 0.64, 1.0];
const COLOR_SNEAKER_BLUE: [f32; 4] = [0.28, 0.40, 0.60, 1.0];
const COLOR_SODA_RED: [f32; 4] = [0.86, 0.24, 0.22, 1.0];
const COLOR_SODA_WHITE: [f32; 4] = [0.97, 0.96, 0.94, 1.0];
const COLOR_STRAW_STRIPE: [f32; 4] = [0.92, 0.50, 0.48, 1.0];

// Backpack Glasses Kid
const COLOR_GLASSES_FRAME: [f32; 4] = [0.20, 0.16, 0.14, 1.0];
const COLOR_HOODIE_GREEN: [f32; 4] = [0.27, 0.62, 0.42, 1.0];
const COLOR_HOODIE_RIB_GREEN: [f32; 4] = [0.22, 0.53, 0.36, 1.0];
const COLOR_BACKPACK_BROWN: [f32; 4] = [0.55, 0.39, 0.26, 1.0];
const COLOR_BACKPACK_STRAP: [f32; 4] = [0.46, 0.31, 0.20, 1.0];
const COLOR_SHORTS_DENIM: [f32; 4] = [0.29, 0.40, 0.54, 1.0];
const COLOR_KID_SHOE_BLUE: [f32; 4] = [0.30, 0.43, 0.62, 1.0];
const COLOR_KID_SHOE_YELLOW: [f32; 4] = [0.95, 0.78, 0.22, 1.0];

// Sunhat Sundress Woman
const COLOR_STRAW_HAT: [f32; 4] = [0.88, 0.74, 0.50, 1.0];
const COLOR_STRAW_BAND: [f32; 4] = [0.74, 0.58, 0.38, 1.0];
const COLOR_CORAL_DRESS: [f32; 4] = [0.95, 0.52, 0.45, 1.0];
const COLOR_SANDAL_SOLE: [f32; 4] = [0.68, 0.46, 0.28, 1.0];
const COLOR_SANDAL_STRAP: [f32; 4] = [0.76, 0.54, 0.34, 1.0];

// ---------------------------------------------------------------------------
// Prop & Garment Dimensional Constants
// ---------------------------------------------------------------------------

const SKATE_DECK_LEN_M: f32 = 0.44;
const SKATE_DECK_WIDTH_M: f32 = 0.135;
const SKATE_DECK_THICK_M: f32 = 0.015;
const SKATE_KICK_LIFT_M: f32 = 0.022;
const SKATE_TRUCK_OFFSET_M: f32 = 0.115;
const SKATE_AXLE_HALF_LEN_M: f32 = 0.056;
const SKATE_WHEEL_RADIUS_M: f32 = 0.020;
const SKATE_WHEEL_WIDTH_M: f32 = 0.016;

const SODA_CUP_HEIGHT_M: f32 = 0.132;
const SODA_CUP_TOP_R_M: f32 = 0.046;
const SODA_CUP_BOT_R_M: f32 = 0.033;
const SODA_STRAW_R_M: f32 = 0.0055;

// ---------------------------------------------------------------------------
// Local vector & geometry helpers
// ---------------------------------------------------------------------------

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn mul3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let lsq = dot3(v, v);
    if lsq <= 1e-12 {
        return [0.0, 1.0, 0.0];
    }
    mul3(v, lsq.sqrt().recip())
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    add3(a, mul3(sub3(b, a), t))
}

fn ellipse_ring_xz(y_m: f32, hw_m: f32, hd_m: f32, cz_m: f32, segs: usize) -> Vec<[f32; 3]> {
    let mut ring = Vec::with_capacity(segs);
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        ring.push([ca * hw_m, y_m, cz_m + sa * hd_m]);
    }
    ring
}

// ---------------------------------------------------------------------------
// 1. Skater Boy (Top-Left)
// ---------------------------------------------------------------------------

/// Build the Skater Boy character (Top-Left of Reference Sheet 4): Teen proportion, backwards red
/// snapback cap over tousled brown bangs, relaxed cream graphic tee, loose cuffed jeans, navy/cream
/// skate sneakers, and a sculpted wooden skateboard tucked under his left arm (`+X`).
pub fn build_skater_boy() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let left_arm = ArmPoseSpec {
        shoulder_pitch_rad: 0.14,
        shoulder_abduct_rad: 0.30,
        elbow_bend_rad: 0.56,
        forearm_inward_rad: 0.22,
        sleeve: SleeveLength::Short,
        hand: HandPose::FistGrip,
        sleeve_color_override: None,
    };

    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Teen,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: COLOR_TEE_CREAM,
        pants_color: COLOR_JEANS_INDIGO,
        pants_accent_color: Some(COLOR_JEANS_CUFF_LIGHT),
        pants_style: PantsStyle::CuffedJeans,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: COLOR_SKATE_SHOE_NAVY,
        shoe_accent_color: COLOR_TEE_CREAM,
        socks_color: Some(COLOR_WHITE_SOLE),
        left_arm,
        right_arm: ArmPoseSpec::relaxed(SleeveLength::Short),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_BROW_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::ShortUnderHat,
        COLOR_HAIR_CHESTNUT,
    );
    add_skater_front_bangs(&mut set, &rig, COLOR_HAIR_CHESTNUT);
    add_hat(
        &mut set,
        &rig,
        HatStyle::BackwardsBaseballCap {
            color: COLOR_CAP_RED,
            visor_color: COLOR_CAP_VISOR_RED,
        },
    );
    add_skater_cap_peeking_brim(&mut set, &rig);
    add_skater_tee_details(&mut set, &rig);
    set.with_bone(PersonBone::ForearmL, |set| {
        add_skateboard(set, &rig);
    });

    set.ground_to_zero();
    set
}

fn add_skater_cap_peeking_brim(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let base_y = c[1] + r * 0.44;

    // Slightly angled backwards cap bill peeking cleanly past viewer-left (-X) ear like Ref Sheet 4.
    add_sphere(
        &mut set.matte,
        [c[0] - r * 0.86, base_y - r * 0.02, c[2] - r * 0.56],
        [r * 0.62, r * 0.085, r * 0.54],
        16,
        6,
        [-0.10, 0.42, 0.26],
        COLOR_CAP_VISOR_RED,
    );

    // Cute brown hair tuft peeking through the front snapback arch right above the strap.
    let (p0, _) = head_surface_point(rig, 0.0, 0.64, r * 0.02);
    add_sphere(
        &mut set.matte,
        [p0[0], p0[1], p0[2] + r * 0.025],
        [r * 0.22, r * 0.08, r * 0.06],
        10,
        5,
        [0.0; 3],
        COLOR_HAIR_CHESTNUT,
    );
}

fn add_skater_front_bangs(set: &mut PersonMeshSet, rig: &CharacterRig, hair_color: [f32; 4]) {
    let r = rig.head_radius;
    let hi = shade_color(hair_color, 1.08);
    // Tousled bangs peeking out beneath the front rim of the backwards cap.
    let wisps: [(f32, f32, f32, f32); 5] = [
        (-0.46, 0.50, -0.54, 0.34),
        (-0.22, 0.52, -0.26, 0.33),
        (0.02, 0.52, -0.02, 0.34),
        (0.24, 0.51, 0.28, 0.33),
        (0.46, 0.49, 0.54, 0.35),
    ];
    for (idx, (x0, y0, x1, y1)) in wisps.into_iter().enumerate() {
        let (p0, _) = head_surface_point(rig, x0, y0, r * 0.025);
        let (p1, _) = head_surface_point(rig, x1, y1, r * 0.045);
        add_variable_tube_path(
            &mut set.matte,
            &[
                (p0, r * 0.095, hair_color),
                (p1, r * 0.028, if idx % 2 == 0 { hi } else { hair_color }),
            ],
            7,
            true,
        );
    }
}

fn add_skater_tee_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Crisp slightly-overhanging untucked cream tee bottom hem separating cleanly from jeans.
    let hem_segs = 22usize;
    let (hy0, hw0, hd0, cz0) = torso_ellipse_at(rig, 0.12);
    let (hy1, hw1, hd1, cz1) = torso_ellipse_at(rig, 0.26);
    let r_hem_bot = ellipse_ring_xz(hy0, hw0 + 0.013, hd0 + 0.013, cz0, hem_segs);
    let r_hem_top = ellipse_ring_xz(hy1, hw1 + 0.010, hd1 + 0.010, cz1, hem_segs);
    add_lofted_sections(
        &mut set.matte,
        &[&r_hem_bot, &r_hem_top],
        true,
        COLOR_TEE_CREAM,
    );
    add_tube_path(
        &mut set.matte,
        &r_hem_bot,
        0.007,
        6,
        true,
        false,
        shade_color(COLOR_TEE_CREAM, 0.96),
    );

    // Subtle ribbed crew-neck collar ring.
    add_torus(
        &mut set.matte,
        [0.0, rig.neck_pos[1] - 0.004, 0.004],
        0.070,
        0.014,
        18,
        6,
        [0.10, 0.0, 0.0],
        shade_color(COLOR_TEE_CREAM, 0.94),
    );

    // Subtle sketch graphic emblem hugging the chest center (puffy wave/cloud badge motif).
    let (cy, hw, hd, cz) = torso_ellipse_at(rig, 0.58);
    let front_z = cz + hd + 0.007;
    let outline_col = COLOR_TEE_GRAPHIC_TAUPE;
    let inner_col = shade_color(COLOR_TEE_CREAM, 0.96);

    let top_arc: [[f32; 3]; 7] = [
        [-hw * 0.34, cy + 0.006, front_z - 0.006],
        [-hw * 0.26, cy + 0.046, front_z - 0.002],
        [-hw * 0.10, cy + 0.058, front_z + 0.002],
        [0.0, cy + 0.044, front_z + 0.003],
        [hw * 0.14, cy + 0.056, front_z + 0.002],
        [hw * 0.28, cy + 0.040, front_z - 0.002],
        [hw * 0.34, cy + 0.004, front_z - 0.006],
    ];
    add_tube_path(
        &mut set.matte,
        &top_arc,
        0.0055,
        6,
        false,
        true,
        outline_col,
    );

    let bot_arc: [[f32; 3]; 5] = [
        [-hw * 0.30, cy - 0.010, front_z - 0.004],
        [-hw * 0.14, cy - 0.032, front_z + 0.001],
        [0.0, cy - 0.024, front_z + 0.002],
        [hw * 0.16, cy - 0.030, front_z + 0.001],
        [hw * 0.30, cy - 0.010, front_z - 0.004],
    ];
    add_tube_path(&mut set.matte, &bot_arc, 0.005, 6, false, true, outline_col);

    // Subtle soft fill cushion behind sketch outline.
    add_sphere(
        &mut set.matte,
        [0.0, cy + 0.016, front_z - 0.008],
        [hw * 0.32, 0.042, 0.012],
        12,
        6,
        [0.0; 3],
        inner_col,
    );
}

fn add_skateboard(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Tucked snugly under left arm (+X / viewer right), angled diagonally upward outward,
    // with the underside (silver trucks + cream wheels) facing forward-outward (+Z/+X).
    let hand = rig.left_hand_pos;
    let origin = [hand[0] + 0.028, hand[1] + 0.045, hand[2] - 0.025];

    // Local orthonormal skateboard frame:
    // u_ax: nose-to-tail axis (angled upward toward +X and slightly forward)
    // n_ax: deck underside normal (facing forward +Z and slightly outward +X)
    // v_ax: across board width
    let u_ax = normalize3([0.84, 0.44, 0.32]);
    let n_hint = normalize3([0.32, -0.10, 0.94]);
    let v_ax = normalize3(cross3(n_hint, u_ax));
    let n_ax = normalize3(cross3(u_ax, v_ax));

    let to_world = |u: f32, v: f32, n: f32| -> [f32; 3] {
        add3(
            origin,
            add3(mul3(u_ax, u), add3(mul3(v_ax, v), mul3(n_ax, n))),
        )
    };

    // Sculpted curved wooden deck with kicktail nose and tail via lofted cross-sections.
    let half_l = SKATE_DECK_LEN_M * 0.5;
    let half_w = SKATE_DECK_WIDTH_M * 0.5;
    let half_t = SKATE_DECK_THICK_M * 0.5;

    // Longitudinal stations: (u_frac, width_scale, kick_n_offset)
    let stations: [(f32, f32, f32); 9] = [
        (-1.00, 0.34, -SKATE_KICK_LIFT_M),
        (-0.92, 0.72, -SKATE_KICK_LIFT_M * 0.72),
        (-0.78, 0.94, -SKATE_KICK_LIFT_M * 0.25),
        (-0.56, 1.00, 0.0),
        (0.00, 1.00, 0.0),
        (0.56, 1.00, 0.0),
        (0.78, 0.94, -SKATE_KICK_LIFT_M * 0.25),
        (0.92, 0.72, -SKATE_KICK_LIFT_M * 0.72),
        (1.00, 0.34, -SKATE_KICK_LIFT_M),
    ];

    let ring_segs = 12usize;
    let mut deck_rings = Vec::with_capacity(stations.len());
    let mut grip_rings = Vec::with_capacity(stations.len());
    for (uf, wf, kick_n) in stations {
        let u = uf * half_l;
        let w = wf * half_w;
        let mut ring = Vec::with_capacity(ring_segs);
        let mut grip = Vec::with_capacity(ring_segs);
        for s in 0..ring_segs {
            let a = (s as f32 / ring_segs as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            let v_pt = ca * w;
            let n_pt = kick_n + sa * half_t;
            ring.push(to_world(u, v_pt, n_pt));
            // Slightly offset thinner charcoal grip-tape skin on the -n (top/body) side.
            grip.push(to_world(
                u * 0.96,
                v_pt * 0.94,
                kick_n - half_t * 0.65 + sa * 0.003,
            ));
        }
        deck_rings.push(ring);
        grip_rings.push(grip);
    }

    let deck_refs: Vec<&[[f32; 3]]> = deck_rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &deck_refs, true, COLOR_DECK_MAPLE);

    let grip_refs: Vec<&[[f32; 3]]> = grip_rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &grip_refs, true, COLOR_GRIP_TAPE);

    // Subtle laminated edge trim strip along both long rails.
    for side_v in [-1.0_f32, 1.0] {
        let rail_pts: Vec<[f32; 3]> = stations
            .iter()
            .map(|&(uf, wf, kick_n)| to_world(uf * half_l, side_v * wf * half_w, kick_n))
            .collect();
        add_tube_path(
            &mut set.matte,
            &rail_pts,
            0.0045,
            6,
            false,
            true,
            COLOR_DECK_EDGE_PLY,
        );
    }

    // Twin metallic silver trucks + 4 cream urethane wheels on the underside (+n_ax).
    for u_sign in [-1.0_f32, 1.0] {
        let truck_u = u_sign * SKATE_TRUCK_OFFSET_M;

        // Metallic mounting baseplate bolted to the maple deck.
        let bp_a = to_world(truck_u - 0.022, 0.0, half_t + 0.004);
        let bp_b = to_world(truck_u + 0.022, 0.0, half_t + 0.004);
        add_capsule_between(&mut set.metal, bp_a, bp_b, 0.016, 8, 2, COLOR_SILVER_METAL);

        // Angled kingpin / hanger riser strut projecting outward along +n_ax.
        let hanger_base = to_world(truck_u, 0.0, half_t + 0.005);
        let hanger_top = to_world(truck_u - u_sign * 0.006, 0.0, half_t + 0.032);
        add_cylinder_between(
            &mut set.metal,
            hanger_base,
            hanger_top,
            0.010,
            8,
            true,
            COLOR_SILVER_METAL,
        );

        // Horizontal metal truck axle spanning across the board width.
        let axle_l = to_world(
            truck_u - u_sign * 0.006,
            -SKATE_AXLE_HALF_LEN_M,
            half_t + 0.032,
        );
        let axle_r = to_world(
            truck_u - u_sign * 0.006,
            SKATE_AXLE_HALF_LEN_M,
            half_t + 0.032,
        );
        add_cylinder_between(
            &mut set.metal,
            axle_l,
            axle_r,
            0.0075,
            10,
            true,
            COLOR_SILVER_METAL,
        );

        // Two cream urethane skate wheels + bearing hubs per truck.
        for v_sign in [-1.0_f32, 1.0] {
            let w_in = to_world(
                truck_u - u_sign * 0.006,
                v_sign * (SKATE_AXLE_HALF_LEN_M - SKATE_WHEEL_WIDTH_M * 0.55),
                half_t + 0.032,
            );
            let w_out = to_world(
                truck_u - u_sign * 0.006,
                v_sign * (SKATE_AXLE_HALF_LEN_M + SKATE_WHEEL_WIDTH_M * 0.45),
                half_t + 0.032,
            );
            add_cylinder_between(
                &mut set.glossy,
                w_in,
                w_out,
                SKATE_WHEEL_RADIUS_M,
                14,
                true,
                COLOR_WHEEL_URETHANE,
            );
            // Outer wheel bearing hub cap.
            let hub_end = to_world(
                truck_u - u_sign * 0.006,
                v_sign * (SKATE_AXLE_HALF_LEN_M + SKATE_WHEEL_WIDTH_M * 0.60),
                half_t + 0.032,
            );
            add_cylinder_between(
                &mut set.metal,
                w_out,
                hub_end,
                SKATE_WHEEL_RADIUS_M * 0.38,
                10,
                true,
                COLOR_WHEEL_HUB,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Yellow Raincoat Girl (Top-Center)
// ---------------------------------------------------------------------------

/// Build the Yellow Raincoat Girl character (Top-Center of Reference Sheet 4): Kid proportion,
/// beaming `OpenLaugh`, eyelashes, chestnut bangs & twin pigtails peeking beneath a bright yellow
/// `RaincoatHood`, glossy flared A-line yellow raincoat with placket, buttons, flap pockets &
/// white drawstrings, dark navy leggings, and glossy yellow rubber rain boots.
pub fn build_yellow_raincoat_girl() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let happy_arm = ArmPoseSpec {
        shoulder_pitch_rad: 0.08,
        shoulder_abduct_rad: 0.50,
        elbow_bend_rad: 0.14,
        forearm_inward_rad: -0.04,
        sleeve: SleeveLength::Long,
        hand: HandPose::OpenRelaxed,
        sleeve_color_override: Some(COLOR_RAINCOAT_YELLOW),
    };

    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Kid,
        skin_color: SKIN_FAIR,
        torso_color: COLOR_RAINCOAT_YELLOW,
        pants_color: COLOR_NAVY_LEGGINGS,
        pants_accent_color: None,
        pants_style: PantsStyle::Jeans,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::RainBoot,
        shoe_color: COLOR_RAINCOAT_YELLOW,
        shoe_accent_color: COLOR_RAINBOOT_TRIM,
        socks_color: None,
        left_arm: happy_arm,
        right_arm: happy_arm,
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_BROW_BROWN,
            eyelashes: true,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    set.with_bone(PersonBone::Head, |set| {
        add_raincoat_girl_hair(set, &rig, COLOR_HAIR_WARM_BROWN);
    });
    add_hat(
        &mut set,
        &rig,
        HatStyle::RaincoatHood {
            color: COLOR_RAINCOAT_YELLOW,
            lining_color: COLOR_RAINCOAT_LINING,
        },
    );
    add_raincoat_shell_and_details(&mut set, &rig);

    set.ground_to_zero();
    set
}

fn add_raincoat_girl_hair(set: &mut PersonMeshSet, rig: &CharacterRig, hair_color: [f32; 4]) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let hi = shade_color(hair_color, 1.09);
    let lo = shade_color(hair_color, 0.87);

    // Soft swept side-parted forehead bangs framing her face cleanly inside the yellow hood
    // while keeping both eyes and eyebrows clearly visible (replaces beaded-dot bangs).
    let bang_strands: [([f32; 2], [f32; 2], [f32; 2], f32, f32); 7] = [
        ([-0.14, 0.86], [-0.48, 0.70], [-0.74, 0.36], 0.16, 0.055),
        ([-0.10, 0.88], [-0.30, 0.68], [-0.46, 0.48], 0.16, 0.048),
        ([-0.04, 0.88], [-0.12, 0.68], [-0.18, 0.50], 0.15, 0.045),
        ([0.04, 0.88], [0.10, 0.68], [0.10, 0.50], 0.15, 0.044),
        ([0.12, 0.86], [0.28, 0.68], [0.38, 0.48], 0.16, 0.048),
        ([0.18, 0.84], [0.46, 0.66], [0.64, 0.38], 0.16, 0.052),
        ([0.22, 0.80], [0.62, 0.58], [0.78, 0.26], 0.14, 0.045),
    ];
    for (idx, (a, b, d, r_start, r_end)) in bang_strands.into_iter().enumerate() {
        let (p0, _) = head_surface_point(rig, a[0], a[1], r * 0.015);
        let (p1, _) = head_surface_point(rig, b[0], b[1], r * 0.042);
        let (p2, _) = head_surface_point(rig, d[0], d[1], r * 0.036);
        let mid_col = if idx % 2 == 0 { hi } else { hair_color };
        add_variable_tube_path(
            &mut set.matte,
            &[
                (p0, r * r_start, hair_color),
                (p1, r * (r_start * 0.86), mid_col),
                (p2, r * r_end, lo),
            ],
            8,
            true,
        );
    }

    // Two bouncy chestnut pigtails peeking neatly from beneath the lower sides of the hood.
    for side in [-1.0_f32, 1.0] {
        let tie = [c[0] + side * r * 0.96, c[1] - r * 0.48, c[2] - r * 0.16];
        add_torus(
            &mut set.matte,
            tie,
            r * 0.13,
            r * 0.050,
            12,
            5,
            [0.0, 0.0, side * 0.65],
            COLOR_PIGTAIL_TIE,
        );
        add_variable_tube_path(
            &mut set.matte,
            &[
                (tie, r * 0.16, hair_color),
                (
                    [c[0] + side * r * 1.22, c[1] - r * 0.62, c[2] - r * 0.12],
                    r * 0.26,
                    hi,
                ),
                (
                    [c[0] + side * r * 1.38, c[1] - r * 0.88, c[2] - r * 0.06],
                    r * 0.20,
                    hair_color,
                ),
                (
                    [c[0] + side * r * 1.48, c[1] - r * 0.98, c[2] + r * 0.04],
                    r * 0.08,
                    lo,
                ),
            ],
            10,
            true,
        );
    }
}

fn add_raincoat_shell_and_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let segs = 24usize;
    let coat_col = COLOR_RAINCOAT_YELLOW;
    let coat_hi = shade_color(coat_col, 1.03);

    // Flared A-line glossy/satin raincoat body flowing from shoulders down to mid-thigh,
    // leaving dark navy leggings visible above the yellow rubber rain boots.
    let (y_top, hw_top, hd_top, cz_top) = torso_ellipse_at(rig, 0.94);
    let (y_chest, hw_ch, hd_ch, cz_ch) = torso_ellipse_at(rig, 0.64);
    let (y_waist, hw_wa, hd_wa, cz_wa) = torso_ellipse_at(rig, 0.34);
    let (y_pelv, hw_pl, hd_pl, cz_pl) = torso_ellipse_at(rig, 0.04);
    let hem_y = rig.pelvis_pos[1] * 0.72;

    let r0 = ellipse_ring_xz(y_top, hw_top + 0.010, hd_top + 0.010, cz_top, segs);
    let r1 = ellipse_ring_xz(y_chest, hw_ch + 0.015, hd_ch + 0.015, cz_ch, segs);
    let r2 = ellipse_ring_xz(
        y_waist,
        hw_wa * 1.12 + 0.016,
        hd_wa * 1.12 + 0.016,
        cz_wa,
        segs,
    );
    let r3 = ellipse_ring_xz(
        y_pelv,
        hw_pl * 1.32 + 0.018,
        hd_pl * 1.30 + 0.018,
        cz_pl,
        segs,
    );
    let r4 = ellipse_ring_xz(
        hem_y,
        hw_pl * 1.50 + 0.020,
        hd_pl * 1.44 + 0.020,
        cz_pl,
        segs,
    );
    add_lofted_sections(&mut set.glossy, &[&r0, &r1, &r2, &r3, &r4], true, coat_col);

    // Contoured hem piping hugging the exact elliptical coat hem (no circular overhang!).
    add_tube_path(&mut set.glossy, &r4, 0.0085, 6, true, false, coat_hi);

    // Matching glossy waterproof sleeve shells over both arms so hood, coat, sleeves, and
    // boots share a uniform rain-slicker finish without bulbous protruding shoulder caps.
    for (shoulder, elbow, hand) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos, rig.left_hand_pos),
        (
            rig.right_shoulder_pos,
            rig.right_elbow_pos,
            rig.right_hand_pos,
        ),
    ] {
        let wrist = lerp3(elbow, hand, 0.74);
        let cuff_start = lerp3(elbow, wrist, 0.78);
        let tucked_shoulder = [shoulder[0] * 0.96, shoulder[1] - 0.008, shoulder[2]];
        add_capsule_between(
            &mut set.glossy,
            tucked_shoulder,
            elbow,
            0.049,
            12,
            3,
            coat_col,
        );
        add_capsule_between(&mut set.glossy, elbow, cuff_start, 0.046, 12, 3, coat_col);
        add_capsule_between(&mut set.glossy, cuff_start, wrist, 0.048, 12, 2, coat_hi);
    }

    // Center front button placket strip running from collar to coat hem.
    let placket_top_z = cz_top + hd_top + 0.020;
    let placket_bot_z = cz_pl + hd_pl * 1.44 + 0.026;
    let placket_mid_y = (y_top + hem_y) * 0.5;
    let placket_h = (y_top - hem_y).max(0.20);
    let placket_tilt_x = (placket_bot_z - placket_top_z).atan2(placket_h);
    add_rounded_box(
        &mut set.glossy,
        [0.0, placket_mid_y, (placket_top_z + placket_bot_z) * 0.5],
        [0.036, placket_h * 0.94, 0.014],
        0.005,
        1,
        [-placket_tilt_x, 0.0, 0.0],
        shade_color(coat_col, 0.95),
    );

    // Four round yellow raincoat buttons along the front placket.
    for k in 0..4 {
        let t = 0.18 + k as f32 * 0.21;
        let by = y_top - t * placket_h;
        let bz = placket_top_z + t * (placket_bot_z - placket_top_z) + 0.009;
        add_cylinder(
            &mut set.glossy,
            [0.0, by, bz],
            0.013,
            0.013,
            0.009,
            12,
            [FRAC_PI_2 - placket_tilt_x, 0.0, 0.0],
            true,
            true,
            COLOR_RAINCOAT_BUTTON,
        );
    }

    // Twin front flap pockets on lower left & right coat panels.
    let pocket_y = (y_pelv + hem_y) * 0.5 + 0.018;
    let pocket_rx = hw_pl * 1.38 + 0.018;
    let pocket_rz = hd_pl * 1.36 + 0.022;
    for side in [-1.0_f32, 1.0] {
        let ang = side * 0.44;
        let px = ang.sin() * pocket_rx;
        let pz = cz_pl + ang.cos() * pocket_rz;
        let rot = [-placket_tilt_x, side * 0.44, 0.0];
        add_rounded_box(
            &mut set.glossy,
            [px, pocket_y, pz],
            [0.072, 0.068, 0.016],
            0.006,
            1,
            rot,
            shade_color(coat_col, 0.94),
        );
        // Overlapping top pocket flap.
        add_rounded_box(
            &mut set.glossy,
            [px, pocket_y + 0.028, pz + 0.007],
            [0.076, 0.024, 0.014],
            0.005,
            1,
            rot,
            coat_hi,
        );
    }

    // Twin crisp white hood drawstrings hanging from collar opening with cute knotted bead ends.
    let ny = rig.neck_pos[1];
    for side in [-1.0_f32, 1.0] {
        let p0 = [side * 0.036, ny + 0.006, cz_top + hd_top + 0.024];
        let p1 = [side * 0.044, y_chest + 0.028, cz_ch + hd_ch + 0.028];
        let p2 = [side * 0.048, y_chest - 0.036, cz_ch + hd_ch + 0.034];
        add_tube_path(
            &mut set.matte,
            &[p0, p1, p2],
            0.0065,
            6,
            false,
            true,
            COLOR_WHITE_SOLE,
        );
        add_sphere(
            &mut set.glossy,
            p2,
            [0.010; 3],
            8,
            5,
            [0.0; 3],
            COLOR_WHITE_SOLE,
        );
    }
}

// ---------------------------------------------------------------------------
// 3. Mint Tracksuit Grandma (Top-Right)
// ---------------------------------------------------------------------------

/// Build the Mint Tracksuit Grandma character (Top-Right of Reference Sheet 4): Elder proportion,
/// fair rosy skin, warm gentle smile, small pearl earrings, curly silver-white hair with white
/// sporty sun visor, pastel mint zip-up athletic tracksuit jacket & matching track pants, crisp
/// white sneakers, and left arm (`+X`) raised in a cheerful wave.
pub fn build_mint_tracksuit_grandma() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Elder,
        skin_color: SKIN_FAIR,
        torso_color: COLOR_MINT_JACKET,
        pants_color: COLOR_MINT_PANTS,
        pants_accent_color: Some(COLOR_MINT_STRIPE),
        pants_style: PantsStyle::TrackPants,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: COLOR_VISOR_WHITE,
        shoe_accent_color: [0.88, 0.90, 0.89, 1.0],
        socks_color: Some(COLOR_VISOR_WHITE),
        left_arm: ArmPoseSpec::waving(SleeveLength::Long),
        right_arm: ArmPoseSpec::relaxed(SleeveLength::Long),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_BROW_SILVER,
            eyelashes: true,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(COLOR_MINT_TRIM),
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::CurlyElderBun, COLOR_HAIR_SILVER);
    add_hat(
        &mut set,
        &rig,
        HatStyle::SunVisor {
            color: COLOR_VISOR_WHITE,
            trim_color: COLOR_MINT_JACKET,
        },
    );
    add_earrings(&mut set, &rig, false, COLOR_PEARL_WHITE);
    add_tracksuit_jacket_details(&mut set, &rig);

    set.ground_to_zero();
    set
}

fn add_tracksuit_jacket_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let ny = rig.neck_pos[1];

    // Soft standing athletic zip-collar hugging neck with subtle V-open front.
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.012, -0.004],
        0.082,
        0.024,
        20,
        7,
        [0.14, 0.0, 0.0],
        COLOR_MINT_TRIM,
    );
    // Crisp folded collar lip flaps framing the front zipper top + subtle white inner tee peek.
    add_rounded_box(
        &mut set.matte,
        [0.0, ny - 0.014, 0.072],
        [0.044, 0.036, 0.014],
        0.005,
        1,
        [0.14, 0.0, 0.0],
        COLOR_VISOR_WHITE,
    );
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [side * 0.044, ny - 0.006, 0.086],
            [0.056, 0.044, 0.020],
            0.008,
            1,
            [0.20, side * 0.30, -side * 0.28],
            COLOR_MINT_JACKET,
        );
    }

    // Center front silver metallic zipper track running from collar to ribbed hem.
    let (y_bot, _, hd_b, cz_b) = torso_ellipse_at(rig, 0.14);
    let (y_mid, _, hd_m, cz_m) = torso_ellipse_at(rig, 0.52);
    let (y_top, _, hd_t, cz_t) = torso_ellipse_at(rig, 0.88);
    let zip_pts = [
        [0.0, y_bot, cz_b + hd_b + 0.014],
        [0.0, y_mid, cz_m + hd_m + 0.010],
        [0.0, y_top, cz_t + hd_t + 0.014],
    ];
    add_tube_path(
        &mut set.metal,
        &zip_pts,
        0.0065,
        6,
        false,
        true,
        COLOR_SILVER_METAL,
    );
    // Cute silver zipper pull tab near collar top.
    add_rounded_box(
        &mut set.metal,
        [0.0, y_top - 0.014, cz_t + hd_t + 0.022],
        [0.014, 0.026, 0.008],
        0.003,
        1,
        [0.12, 0.0, 0.0],
        COLOR_SILVER_METAL,
    );

    // Subtle slanted tracksuit welt pocket seams on lower front jacket.
    let (py, phw, phd, pcz) = torso_ellipse_at(rig, 0.28);
    for side in [-1.0_f32, 1.0] {
        let p0 = [side * phw * 0.36, py + 0.036, pcz + phd * 0.94 + 0.010];
        let p1 = [side * phw * 0.64, py - 0.030, pcz + phd * 0.78 + 0.010];
        add_capsule_between(&mut set.matte, p0, p1, 0.007, 6, 2, COLOR_MINT_TRIM);
    }

    // Ribbed mint wrist cuffs encircling both wrists cleanly.
    for (elbow, hand) in [
        (rig.left_elbow_pos, rig.left_hand_pos),
        (rig.right_elbow_pos, rig.right_hand_pos),
    ] {
        let cuff_a = lerp3(elbow, hand, 0.62);
        let cuff_b = lerp3(elbow, hand, 0.76);
        add_capsule_between(
            &mut set.matte,
            cuff_a,
            cuff_b,
            0.056,
            12,
            2,
            COLOR_MINT_TRIM,
        );
    }
}

// ---------------------------------------------------------------------------
// 4. Varsity Jacket Teen (Bottom-Left)
// ---------------------------------------------------------------------------

/// Build the Varsity Jacket Teen character (Bottom-Left of Reference Sheet 4): Teen proportion,
/// expressive eyes with `OpenO` sipping mouth, brown pompadour hair, classic red-and-cream varsity
/// letterman jacket over white tee, medium-blue cuffed jeans, blue-and-white sneakers, right hand
/// (`-X`) on hip, and left hand (`+X`) raised holding a red-and-white striped soda cup with bent
/// straw reaching up to his mouth.
pub fn build_varsity_jacket_teen() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let sipping_left_arm = ArmPoseSpec {
        shoulder_pitch_rad: 0.68,
        shoulder_abduct_rad: 0.42,
        elbow_bend_rad: 1.60,
        forearm_inward_rad: 0.44,
        sleeve: SleeveLength::Long,
        hand: HandPose::FistGrip,
        sleeve_color_override: Some(COLOR_VARSITY_CREAM),
    };

    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Teen,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: COLOR_VARSITY_RED,
        pants_color: COLOR_JEANS_MEDIUM,
        pants_accent_color: Some(COLOR_JEANS_CUFF_LIGHT),
        pants_style: PantsStyle::CuffedJeans,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: COLOR_SNEAKER_BLUE,
        shoe_accent_color: COLOR_SODA_WHITE,
        socks_color: Some(COLOR_SODA_WHITE),
        left_arm: sipping_left_arm,
        right_arm: ArmPoseSpec::hand_on_hip(SleeveLength::Long)
            .with_sleeve_color(COLOR_VARSITY_CREAM),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenO,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_BROW_BROWN,
            eyebrow_tilt_rad: -0.05,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(COLOR_VARSITY_RED),
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::Pompadour, COLOR_HAIR_POMPADOUR);
    add_open_jacket_lapels(
        &mut set,
        &rig,
        COLOR_VARSITY_RED,
        COLOR_SODA_WHITE,
        LapelStyle::Varsity,
    );
    add_varsity_jacket_accents(&mut set, &rig);
    set.with_bone(PersonBone::ForearmL, |set| {
        add_soda_cup_and_straw(set, &rig);
    });

    set.ground_to_zero();
    set
}

fn add_varsity_jacket_accents(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let ny = rig.neck_pos[1];

    // Red-and-white striped ribbed varsity neck collar.
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.008, 0.0],
        0.076,
        0.022,
        18,
        6,
        [0.12, 0.0, 0.0],
        COLOR_VARSITY_RED,
    );
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.012, 0.0],
        0.080,
        0.009,
        18,
        5,
        [0.12, 0.0, 0.0],
        COLOR_SODA_WHITE,
    );

    // Striped red/white ribbed wrist cuffs on both cream sleeves.
    for (elbow, hand) in [
        (rig.left_elbow_pos, rig.left_hand_pos),
        (rig.right_elbow_pos, rig.right_hand_pos),
    ] {
        let cuff_0 = lerp3(elbow, hand, 0.58);
        let cuff_1 = lerp3(elbow, hand, 0.67);
        let cuff_2 = lerp3(elbow, hand, 0.75);
        add_capsule_between(
            &mut set.matte,
            cuff_0,
            cuff_1,
            0.054,
            12,
            2,
            COLOR_VARSITY_RED,
        );
        add_capsule_between(
            &mut set.matte,
            cuff_1,
            cuff_2,
            0.052,
            12,
            2,
            COLOR_SODA_WHITE,
        );
    }

    // Small cream chenille varsity letter patch on right chest (-X / viewer left).
    let (cy, hw, hd, cz) = torso_ellipse_at(rig, 0.68);
    let patch_pos = [-hw * 0.58, cy, cz + hd * 0.88 + 0.014];
    add_rounded_box(
        &mut set.matte,
        patch_pos,
        [0.052, 0.058, 0.012],
        0.008,
        1,
        [0.0, -0.34, 0.0],
        COLOR_VARSITY_CREAM,
    );
    // Crimson inner "V" chevron detail on the chenille patch.
    let v_l = [
        patch_pos[0] - 0.012,
        patch_pos[1] + 0.016,
        patch_pos[2] + 0.008,
    ];
    let v_b = [patch_pos[0], patch_pos[1] - 0.016, patch_pos[2] + 0.010];
    let v_r = [
        patch_pos[0] + 0.012,
        patch_pos[1] + 0.016,
        patch_pos[2] + 0.006,
    ];
    add_tube_path(
        &mut set.matte,
        &[v_l, v_b, v_r],
        0.0045,
        6,
        false,
        true,
        COLOR_VARSITY_RED,
    );

    // Slanted cream leather-trimmed pocket welts on lower red jacket panels.
    let (py, phw, phd, pcz) = torso_ellipse_at(rig, 0.30);
    for side in [-1.0_f32, 1.0] {
        let p0 = [side * phw * 0.48, py + 0.036, pcz + phd * 0.88 + 0.012];
        let p1 = [side * phw * 0.72, py - 0.024, pcz + phd * 0.68 + 0.012];
        add_capsule_between(&mut set.matte, p0, p1, 0.008, 6, 2, COLOR_VARSITY_CREAM);
    }
}

fn add_soda_cup_and_straw(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Anchor cup snugly inside left hand (+X / viewer right), gently tilted toward mouth.
    let hand = rig.left_hand_pos;
    let cup_center = [hand[0] - 0.010, hand[1] + 0.016, hand[2] + 0.014];
    let cup_rot = [-0.04, 0.0, 0.14];

    // Base white tapered diner soda cup.
    add_cylinder(
        &mut set.matte,
        cup_center,
        SODA_CUP_TOP_R_M,
        SODA_CUP_BOT_R_M,
        SODA_CUP_HEIGHT_M,
        18,
        cup_rot,
        true,
        true,
        COLOR_SODA_WHITE,
    );

    // Local cup axis for placing stripes & lid accurately along the tilted cup.
    let (sz, cz_rot) = cup_rot[2].sin_cos();
    let (sx, cx_rot) = cup_rot[0].sin_cos();
    let cup_up = normalize3([-sz, cz_rot * cx_rot, cz_rot * sx]);
    let cup_right = normalize3(cross3(cup_up, [0.0, 0.0, 1.0]));
    let cup_fwd = normalize3(cross3(cup_right, cup_up));

    // Bold red candy-stripe ribs wrapping diagonally around the white cup body.
    let stripe_count = 6usize;
    for k in 0..stripe_count {
        let base_a = (k as f32 / stripe_count as f32) * TAU;
        let mut pts = Vec::with_capacity(5);
        for s in 0..5 {
            let f = s as f32 / 4.0;
            let h_off = (f - 0.5) * SODA_CUP_HEIGHT_M * 0.86;
            let rad = SODA_CUP_BOT_R_M + (SODA_CUP_TOP_R_M - SODA_CUP_BOT_R_M) * f + 0.0015;
            let a = base_a + f * 0.55;
            let (sa, ca) = a.sin_cos();
            let radial = add3(mul3(cup_right, ca * rad), mul3(cup_fwd, sa * rad));
            pts.push(add3(cup_center, add3(mul3(cup_up, h_off), radial)));
        }
        add_tube_path(&mut set.matte, &pts, 0.0055, 6, false, true, COLOR_SODA_RED);
    }

    // Crisp glossy snap-on plastic lid + raised rim.
    let lid_pos = add3(cup_center, mul3(cup_up, SODA_CUP_HEIGHT_M * 0.50));
    add_cylinder(
        &mut set.glossy,
        lid_pos,
        SODA_CUP_TOP_R_M * 1.08,
        SODA_CUP_TOP_R_M * 1.06,
        0.016,
        18,
        cup_rot,
        true,
        true,
        COLOR_SODA_WHITE,
    );
    add_torus(
        &mut set.glossy,
        lid_pos,
        SODA_CUP_TOP_R_M * 1.06,
        0.007,
        18,
        6,
        cup_rot,
        COLOR_SODA_WHITE,
    );

    // Bent drinking straw smoothly curving from the soda lid center directly into his `OpenO` mouth.
    let (mouth_pos, mouth_n) = head_surface_point(rig, 0.0, -0.33, rig.head_radius * 0.022);
    let straw_base = add3(lid_pos, mul3(cup_up, 0.006));
    let straw_knee = [
        lid_pos[0] * 0.68,
        mouth_pos[1] + 0.028,
        (lid_pos[2] + mouth_pos[2]) * 0.5 + 0.016,
    ];
    let straw_bend_a = lerp3(straw_base, straw_knee, 0.78);
    let straw_bend_b = lerp3(straw_knee, mouth_pos, 0.30);
    let straw_tip = add3(mouth_pos, mul3(mouth_n, -0.006));
    add_tube_path(
        &mut set.glossy,
        &[
            straw_base,
            straw_bend_a,
            straw_knee,
            straw_bend_b,
            straw_tip,
        ],
        SODA_STRAW_R_M,
        8,
        false,
        true,
        COLOR_STRAW_STRIPE,
    );
}

// ---------------------------------------------------------------------------
// 5. Backpack Glasses Kid (Bottom-Center)
// ---------------------------------------------------------------------------

/// Build the Backpack Glasses Kid character (Bottom-Center of Reference Sheet 4): Kid proportion,
/// joyful `OpenLaugh`, messy brown hair tufts, thick round dark-rimmed glasses, kelly-green
/// pullover hoodie with kangaroo pocket & cream drawstrings, warm brown school backpack with
/// shoulder straps gripped by both hands, dark denim shorts, white socks, and blue-and-yellow
/// sneakers.
pub fn build_backpack_glasses_kid() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let strap_grip_arm = ArmPoseSpec {
        shoulder_pitch_rad: 0.42,
        shoulder_abduct_rad: 0.24,
        elbow_bend_rad: 1.32,
        forearm_inward_rad: 0.44,
        sleeve: SleeveLength::Long,
        hand: HandPose::FistGrip,
        sleeve_color_override: None,
    };

    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Kid,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: COLOR_HOODIE_GREEN,
        pants_color: COLOR_SHORTS_DENIM,
        pants_accent_color: None,
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: COLOR_KID_SHOE_BLUE,
        shoe_accent_color: COLOR_WHITE_SOLE,
        socks_color: Some(COLOR_WHITE_SOLE),
        left_arm: strap_grip_arm,
        right_arm: strap_grip_arm,
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_BROW_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(COLOR_HOODIE_RIB_GREEN),
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::MessyKidTufts,
        COLOR_HAIR_WARM_BROWN,
    );
    add_glasses(
        &mut set,
        &rig,
        GlassesStyle::ThickRoundGlasses,
        COLOR_GLASSES_FRAME,
    );
    add_hoodie_pocket_and_strings(&mut set, &rig, COLOR_HOODIE_GREEN, COLOR_TEE_CREAM);
    add_backpack(
        &mut set,
        &rig,
        COLOR_BACKPACK_BROWN,
        COLOR_BACKPACK_STRAP,
        None,
    );
    add_school_backpack_accents(&mut set, &rig);
    add_yellow_sneaker_accents(&mut set, &rig);

    set.ground_to_zero();
    set
}

fn add_school_backpack_accents(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let w = rig.torso_half_width * 2.24;
    let h = rig.torso_height * 0.88;
    let d = rig.torso_half_depth * 0.98;
    let center = [
        rig.back_pos[0],
        rig.back_pos[1] + 0.012,
        rig.back_pos[2] - d * 0.50,
    ];

    // Wider rounded school-backpack shell + side pouch bulges so the warm brown pack clearly
    // frames both sides of his green hoodie from the front view (matching Reference Sheet 4).
    add_rounded_box(
        &mut set.matte,
        center,
        [w, h, d],
        0.056,
        2,
        [0.0; 3],
        COLOR_BACKPACK_BROWN,
    );
    for side in [-1.0_f32, 1.0] {
        add_sphere(
            &mut set.matte,
            [
                center[0] + side * (w * 0.46),
                center[1] - h * 0.06,
                center[2] + d * 0.06,
            ],
            [0.056, h * 0.34, d * 0.42],
            12,
            7,
            [0.0; 3],
            shade_color(COLOR_BACKPACK_BROWN, 0.94),
        );
    }

    // Top carry handle loop on the school backpack.
    let handle_pts = [
        [center[0] - 0.040, center[1] + h * 0.46, center[2] + 0.008],
        [center[0] - 0.026, center[1] + h * 0.64, center[2] + 0.004],
        [center[0] + 0.026, center[1] + h * 0.64, center[2] + 0.004],
        [center[0] + 0.040, center[1] + h * 0.46, center[2] + 0.008],
    ];
    add_tube_path(
        &mut set.matte,
        &handle_pts,
        0.012,
        7,
        false,
        true,
        COLOR_BACKPACK_STRAP,
    );

    // Metallic brass zipper line & pull across outer rear pocket.
    add_capsule_between(
        &mut set.metal,
        [
            center[0] - w * 0.28,
            center[1] + h * 0.06,
            center[2] - d * 0.54,
        ],
        [
            center[0] + w * 0.28,
            center[1] + h * 0.06,
            center[2] - d * 0.54,
        ],
        0.006,
        6,
        2,
        COLOR_GOLD_METAL,
    );
}

fn add_yellow_sneaker_accents(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Signature sunny-yellow side swoosh/accent patches on the outer sides of both blue sneakers.
    for (side, foot) in [(1.0_f32, rig.left_foot_pos), (-1.0_f32, rig.right_foot_pos)] {
        add_rounded_box(
            &mut set.matte,
            [foot[0] + side * 0.053, foot[1] + 0.045, foot[2] + 0.002],
            [0.018, 0.028, 0.068],
            0.006,
            1,
            [0.0, side * 0.10, -side * 0.12],
            COLOR_KID_SHOE_YELLOW,
        );
    }
}

// ---------------------------------------------------------------------------
// 6. Sunhat Sundress Woman (Bottom-Right)
// ---------------------------------------------------------------------------

/// Build the Sunhat Sundress Woman character (Bottom-Right of Reference Sheet 4): Adult
/// proportion, warm smile, eyelashes, chestnut-brown wavy bob beneath a large woven straw
/// wide-brim sunhat, sleeveless warm coral/salmon scoop-neck A-line summer sundress, relaxed bare
/// arms, and tan strappy sandals.
pub fn build_sunhat_sundress_woman() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let summer_arm = ArmPoseSpec {
        shoulder_pitch_rad: 0.06,
        shoulder_abduct_rad: 0.34,
        elbow_bend_rad: 0.14,
        forearm_inward_rad: -0.04,
        sleeve: SleeveLength::Sleeveless,
        hand: HandPose::OpenRelaxed,
        sleeve_color_override: None,
    };

    // Keep base upper torso in skin tone so bare shoulders & collarbone flow seamlessly into the
    // sleeveless arms and neck, while the sculpted coral scoop-neck bodice merges cleanly into the
    // flared knee-length coral skirt.
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Adult,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: SKIN_LIGHT_WARM,
        pants_color: COLOR_CORAL_DRESS,
        pants_accent_color: None,
        pants_style: PantsStyle::Skirt,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sandal,
        shoe_color: COLOR_SANDAL_SOLE,
        shoe_accent_color: COLOR_SANDAL_STRAP,
        socks_color: None,
        left_arm: summer_arm,
        right_arm: summer_arm,
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_BROW_BROWN,
            eyelashes: true,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.14,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::WavyBob, COLOR_HAIR_WARM_BROWN);
    add_hat(
        &mut set,
        &rig,
        HatStyle::WideBrimSunHat {
            color: COLOR_STRAW_HAT,
            band_color: COLOR_STRAW_BAND,
        },
    );
    add_sunhat_weave_rings(&mut set, &rig);
    add_sundress_bodice_and_straps(&mut set, &rig);

    set.ground_to_zero();
    set
}

fn add_sunhat_weave_rings(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let brim_y = c[1] + r * 0.56;
    let tilt = [-0.14, 0.0, 0.0];
    let weave_col = shade_color(COLOR_STRAW_HAT, 0.93);

    // Subtle concentric woven-straw texture ribs on brim & crown.
    for (rad_scale, y_off) in [(1.36_f32, 0.014_f32), (1.58, 0.013)] {
        add_torus(
            &mut set.matte,
            [c[0], brim_y + y_off, c[2] - r * 0.06],
            r * rad_scale,
            0.006,
            24,
            5,
            tilt,
            weave_col,
        );
    }
    add_torus(
        &mut set.matte,
        [c[0], brim_y + r * 0.34, c[2] - r * 0.12],
        r * 0.86,
        0.007,
        20,
        5,
        tilt,
        weave_col,
    );
}

fn add_sundress_bodice_and_straps(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let segs = 22usize;
    let coral = COLOR_CORAL_DRESS;
    let coral_shade = shade_color(coral, 0.92);

    // Fitted coral sundress bodice rising from the flared skirt top (fy = 0.33) up to a softly
    // scooped summer neckline (dipping gently at front/back center, rising toward shoulder straps).
    let base_fracs: [f32; 4] = [0.32, 0.48, 0.62, 0.74];
    let mut rings = Vec::with_capacity(base_fracs.len());
    for (idx, &f) in base_fracs.iter().enumerate() {
        let (y_base, hw, hd, cz) = torso_ellipse_at(rig, f);
        let mut ring = Vec::with_capacity(segs);
        for i in 0..segs {
            let a = (i as f32 / segs as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            // On the top neckline ring, sculpt a soft scoop dip in front (+Z) and back (-Z).
            let scoop_drop = if idx == base_fracs.len() - 1 {
                0.036 * (sa * sa)
            } else if idx == base_fracs.len() - 2 {
                0.014 * (sa * sa)
            } else {
                0.0
            };
            ring.push([
                ca * (hw + 0.010),
                y_base - scoop_drop,
                cz + sa * (hd + 0.010),
            ]);
        }
        rings.push(ring);
    }
    let refs: Vec<&[[f32; 3]]> = rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &refs, false, coral);

    // Soft rolled neckline trim hugging the scooped top edge of the sundress bodice.
    add_tube_path(
        &mut set.matte,
        &rings[base_fracs.len() - 1],
        0.009,
        6,
        true,
        false,
        shade_color(coral, 1.04),
    );

    // Delicate gathered waist seam band where bodice flows into the flared A-line skirt.
    let (wy, whw, whd, wcz) = torso_ellipse_at(rig, 0.35);
    let w0 = ellipse_ring_xz(wy - 0.010, whw + 0.014, whd + 0.014, wcz, segs);
    let w1 = ellipse_ring_xz(wy + 0.010, whw + 0.014, whd + 0.014, wcz, segs);
    add_lofted_sections(&mut set.matte, &[&w0, &w1], false, coral_shade);

    // Thin coral sundress shoulder straps hugging the bare upper chest & sloped shoulders cleanly.
    let (y_72, hw_72, hd_72, cz_72) = torso_ellipse_at(rig, 0.72);
    let (y_86, hw_86, hd_86, cz_86) = torso_ellipse_at(rig, 0.86);
    let (y_96, hw_96, _, cz_96) = torso_ellipse_at(rig, 0.96);
    for side in [-1.0_f32, 1.0] {
        let front_attach = [
            side * hw_72 * 0.62,
            y_72 - 0.016,
            cz_72 + hd_72 * 0.79 + 0.006,
        ];
        let front_mid = [side * hw_86 * 0.66, y_86, cz_86 + hd_86 * 0.74 + 0.004];
        let peak_pt = [side * hw_96 * 0.74, y_96 - 0.006, cz_96];
        let back_mid = [side * hw_86 * 0.66, y_86, cz_86 - hd_86 * 0.74 - 0.004];
        let back_attach = [
            side * hw_72 * 0.62,
            y_72 - 0.016,
            cz_72 - hd_72 * 0.79 - 0.006,
        ];
        add_tube_path(
            &mut set.matte,
            &[front_attach, front_mid, peak_pt, back_mid, back_attach],
            0.013,
            7,
            false,
            true,
            coral,
        );
    }

    // Soft sunlit pleated drape ribs along the flared coral skirt front.
    let pleat_col = shade_color(coral, 0.96);
    let skirt_bot_y = (wy - (rig.pelvis_pos[1] - 0.105 * 1.15) * 0.72 * 1.14).max(0.105 * 1.15);
    for k in -2..=2 {
        let ang = k as f32 * 0.36;
        let (sa, ca) = ang.sin_cos();
        let top_p = [sa * (whw + 0.009), wy - 0.014, wcz + ca * (whd + 0.009)];
        let bot_p = [
            sa * (whw * 1.44 + 0.017),
            skirt_bot_y + 0.020,
            wcz + ca * (whd * 1.44 + 0.017),
        ];
        add_capsule_between(&mut set.matte, top_p, bot_p, 0.0055, 6, 2, pleat_col);
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::MeshBuffer;

    fn assert_valid_mesh_buffer(buf: &MeshBuffer, label: &str) {
        assert!(!buf.positions.is_empty(), "{label}: positions empty");
        assert_eq!(
            buf.positions.len(),
            buf.normals.len(),
            "{label}: normals length mismatch"
        );
        assert_eq!(
            buf.positions.len(),
            buf.uvs.len(),
            "{label}: uvs length mismatch"
        );
        assert_eq!(
            buf.positions.len(),
            buf.colors.len(),
            "{label}: colors length mismatch"
        );
        assert_eq!(
            buf.indices.len() % 3,
            0,
            "{label}: indices not a multiple of 3"
        );

        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite position at {i}: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            let len = dot3(*n, *n).sqrt();
            assert!(
                n[0].is_finite()
                    && n[1].is_finite()
                    && n[2].is_finite()
                    && (len - 1.0).abs() < 1e-2,
                "{label}: invalid unit normal at {i}: {n:?} (len={len})"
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
            let avg_n = normalize3(add3(
                add3(buf.normals[i0], buf.normals[i1]),
                buf.normals[i2],
            ));
            let d = dot3(face, avg_n);
            assert!(
                d < -1e-7,
                "{label}: triangle {tri:?} is not Godot CW front-facing (dot={d})"
            );
        }
    }

    fn assert_valid_character(
        set: &PersonMeshSet,
        label: &str,
        min_height_m: f32,
        max_height_m: f32,
    ) -> ([f32; 3], [f32; 3]) {
        assert!(!set.matte.is_empty(), "{label}: matte buffer empty");
        assert!(!set.glossy.is_empty(), "{label}: glossy buffer empty");
        let channel_names = ["matte", "glossy", "metal", "glass"];
        for (buf, ch) in set.buffers().iter().zip(channel_names) {
            if !buf.is_empty() {
                assert_valid_mesh_buffer(buf, &format!("{label}.{ch}"));
            }
        }
        let (bmin, bmax) = set.aabb().expect("character AABB must be present");
        assert!(
            bmin[1].abs() < 1e-5,
            "{label}: expected min_y ~= 0.0, got {}",
            bmin[1]
        );
        let height_m = bmax[1] - bmin[1];
        assert!(
            height_m >= min_height_m && height_m <= max_height_m,
            "{label}: height {height_m:.3}m outside expected [{min_height_m}, {max_height_m}]"
        );
        (bmin, bmax)
    }

    #[test]
    fn sheet4_all_six_characters_are_valid_grounded_and_proportioned() {
        let skater = build_skater_boy();
        let (sk_min, sk_max) = assert_valid_character(&skater, "skater_boy", 1.32, 1.65);
        assert!(
            !skater.metal.is_empty(),
            "skater_boy should have metallic skateboard trucks"
        );
        // Skateboard tucked under left arm (+X / viewer right) extends further in +X than -X.
        assert!(
            sk_max[0] > -sk_min[0] + 0.08,
            "skater_boy skateboard should extend on character left (+X): min_x={:.3}, max_x={:.3}",
            sk_min[0],
            sk_max[0]
        );

        let raincoat = build_yellow_raincoat_girl();
        let (rc_min, rc_max) =
            assert_valid_character(&raincoat, "yellow_raincoat_girl", 1.10, 1.40);
        // Elliptical hem piping hugs coat tightly without circular front/back overhang.
        assert!(
            rc_max[2] - rc_min[2] < 0.64,
            "yellow_raincoat_girl depth unexpectedly large (check hem ring): {:.3}m",
            rc_max[2] - rc_min[2]
        );

        let grandma = build_mint_tracksuit_grandma();
        let (gr_min, gr_max) =
            assert_valid_character(&grandma, "mint_tracksuit_grandma", 1.28, 1.62);
        assert!(
            !grandma.metal.is_empty(),
            "mint_tracksuit_grandma should have metallic zipper and pearl stud channel"
        );
        // Waving left arm (+X / viewer right) extends further in +X than relaxed right arm (-X).
        assert!(
            gr_max[0] > -gr_min[0] + 0.05,
            "mint_tracksuit_grandma waving left arm should extend on +X: min_x={:.3}, max_x={:.3}",
            gr_min[0],
            gr_max[0]
        );

        let varsity = build_varsity_jacket_teen();
        assert_valid_character(&varsity, "varsity_jacket_teen", 1.32, 1.65);

        let backpack_kid = build_backpack_glasses_kid();
        let (bk_min, bk_max) =
            assert_valid_character(&backpack_kid, "backpack_glasses_kid", 1.10, 1.40);
        // Widened brown backpack frames both sides of torso from front view (> 0.44m width).
        assert!(
            bk_max[0] - bk_min[0] > 0.44,
            "backpack_glasses_kid backpack width too narrow to frame shoulders: {:.3}m",
            bk_max[0] - bk_min[0]
        );
        assert!(
            !backpack_kid.glass.is_empty(),
            "backpack_glasses_kid should have translucent glasses lenses"
        );
        assert!(
            !backpack_kid.metal.is_empty(),
            "backpack_glasses_kid should have metallic backpack zipper"
        );

        let sunhat = build_sunhat_sundress_woman();
        let (sh_min, sh_max) = assert_valid_character(&sunhat, "sunhat_sundress_woman", 1.38, 1.75);
        // Wide-brim woven sunhat produces a generous silhouette width (> 0.80m).
        assert!(
            sh_max[0] - sh_min[0] > 0.80,
            "sunhat_sundress_woman wide-brim hat width too small: {:.3}m",
            sh_max[0] - sh_min[0]
        );
    }
}
