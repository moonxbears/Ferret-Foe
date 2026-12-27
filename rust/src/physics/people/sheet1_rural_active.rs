//! Pure-Rust stylized 3D character builders for Reference Sheet 1: Rural, Outdoors & Active.
//!
//! Builds 6 grounded, vertex-colored, Pixar/chibi islander figures facing `+Z` (`+Y` up,
//! `+X` character LEFT / viewer RIGHT, `-X` character RIGHT / viewer LEFT, `Y = 0.0` ground):
//! 1. [`build_orchard_farmer`] — Straw sun hat, plaid rolled-sleeve shirt, denim overalls, woven apple basket.
//! 2. [`build_park_ranger`] — Campaign hat, khaki badge uniform, cargo shorts, bedroll backpack with strap grip.
//! 3. [`build_garden_grandma`] — Wide sun hat, silver curls, floral cream cardigan & skirt, waving + watering can.
//! 4. [`build_bbq_dad`] — Combed hair, thick mustache, tan polo, cream BBQ apron, brushed-silver grill tongs.
//! 5. [`build_teal_jogger`] — Mid-jog stride, spiky hair with sweatband, striped turquoise tracksuit & sneakers.
//! 6. [`build_striped_kid`] — Laughing squint eyes, tangerine-striped tee, denim shorts, enthusiastic wave.

use crate::physics::people::primitives::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Palette constants (perceptual sRGB)
// ---------------------------------------------------------------------------

// Orchard Farmer
const FARMER_SKIN: [f32; 4] = [0.97, 0.77, 0.65, 1.0];
const FARMER_HAIR_BROWN: [f32; 4] = [0.34, 0.20, 0.12, 1.0];
const FARMER_MUSTACHE_BROWN: [f32; 4] = [0.30, 0.17, 0.10, 1.0];
const FARMER_STRAW_CROWN: [f32; 4] = [0.89, 0.74, 0.45, 1.0];
const FARMER_STRAW_BAND: [f32; 4] = [0.44, 0.27, 0.16, 1.0];
const FARMER_SHIRT_RED: [f32; 4] = [0.78, 0.22, 0.19, 1.0];
const FARMER_PLAID_DARK: [f32; 4] = [0.42, 0.11, 0.11, 1.0];
const FARMER_DENIM_BLUE: [f32; 4] = [0.27, 0.43, 0.63, 1.0];
const FARMER_DENIM_CUFF: [f32; 4] = [0.42, 0.57, 0.74, 1.0];
const FARMER_BOOT_TAN: [f32; 4] = [0.72, 0.49, 0.25, 1.0];
const FARMER_BOOT_RIM: [f32; 4] = [0.58, 0.38, 0.19, 1.0];
const WICKER_BASE: [f32; 4] = [0.76, 0.56, 0.32, 1.0];
const WICKER_WEAVE_DARK: [f32; 4] = [0.60, 0.42, 0.22, 1.0];
const WICKER_WEAVE_LIGHT: [f32; 4] = [0.84, 0.66, 0.40, 1.0];
const WICKER_INTERIOR: [f32; 4] = [0.36, 0.24, 0.13, 1.0];
const APPLE_RED_BRIGHT: [f32; 4] = [0.88, 0.15, 0.15, 1.0];
const APPLE_RED_DEEP: [f32; 4] = [0.76, 0.12, 0.13, 1.0];
const APPLE_RED_WARM: [f32; 4] = [0.93, 0.22, 0.16, 1.0];
const APPLE_LEAF_GREEN: [f32; 4] = [0.30, 0.66, 0.25, 1.0];
const APPLE_STEM_BROWN: [f32; 4] = [0.36, 0.22, 0.12, 1.0];

// Park Ranger
const RANGER_HAIR_BROWN: [f32; 4] = [0.38, 0.23, 0.14, 1.0];
const RANGER_HAT_OLIVE: [f32; 4] = [0.56, 0.53, 0.36, 1.0];
const RANGER_HAT_BAND: [f32; 4] = [0.35, 0.23, 0.14, 1.0];
const RANGER_SHIRT_KHAKI: [f32; 4] = [0.80, 0.72, 0.54, 1.0];
const RANGER_SHIRT_TRIM: [f32; 4] = [0.68, 0.60, 0.44, 1.0];
const RANGER_SHORTS_OLIVE: [f32; 4] = [0.42, 0.48, 0.30, 1.0];
const RANGER_BELT_BROWN: [f32; 4] = [0.40, 0.27, 0.16, 1.0];
const RANGER_SOCK_BEIGE: [f32; 4] = [0.84, 0.77, 0.62, 1.0];
const RANGER_BOOT_BROWN: [f32; 4] = [0.52, 0.37, 0.24, 1.0];
const RANGER_BOOT_TRIM: [f32; 4] = [0.41, 0.28, 0.18, 1.0];
const RANGER_PACK_OLIVE: [f32; 4] = [0.48, 0.47, 0.31, 1.0];
const RANGER_STRAP_BROWN: [f32; 4] = [0.42, 0.31, 0.20, 1.0];
const RANGER_BEDROLL_TAN: [f32; 4] = [0.75, 0.69, 0.51, 1.0];
const RANGER_WATCH_DARK: [f32; 4] = [0.22, 0.18, 0.16, 1.0];

// Garden Grandma
const GRANDMA_HAIR_SILVER: [f32; 4] = [0.88, 0.88, 0.90, 1.0];
const GRANDMA_BROW_SILVER: [f32; 4] = [0.72, 0.72, 0.75, 1.0];
const GRANDMA_HAT_CREAM: [f32; 4] = [0.91, 0.84, 0.70, 1.0];
const GRANDMA_HAT_BAND: [f32; 4] = [0.81, 0.66, 0.58, 1.0];
const GRANDMA_CARDIGAN_CREAM: [f32; 4] = [0.93, 0.88, 0.77, 1.0];
const GRANDMA_DRESS_SAGE: [f32; 4] = [0.78, 0.82, 0.74, 1.0];
const GRANDMA_FLOWER_CORAL: [f32; 4] = [0.92, 0.40, 0.36, 1.0];
const GRANDMA_FLOWER_GOLD: [f32; 4] = [0.98, 0.82, 0.28, 1.0];
const GRANDMA_LEAF_SAGE: [f32; 4] = [0.34, 0.58, 0.33, 1.0];
const GRANDMA_FLAT_TAUPE: [f32; 4] = [0.56, 0.42, 0.38, 1.0];
const GRANDMA_PEARL: [f32; 4] = [0.96, 0.95, 0.92, 1.0];
const WATERCAN_SAGE: [f32; 4] = [0.44, 0.65, 0.40, 1.0];
const WATERCAN_SAGE_DARK: [f32; 4] = [0.34, 0.52, 0.31, 1.0];
const WATERCAN_NOZZLE_DOT: [f32; 4] = [0.20, 0.30, 0.18, 1.0];

// BBQ Grill Dad
const BBQ_HAIR_BROWN: [f32; 4] = [0.38, 0.23, 0.14, 1.0];
const BBQ_MUSTACHE_BROWN: [f32; 4] = [0.30, 0.17, 0.10, 1.0];
const BBQ_POLO_TAN: [f32; 4] = [0.72, 0.49, 0.34, 1.0];
const BBQ_POLO_COLLAR: [f32; 4] = [0.64, 0.42, 0.28, 1.0];
const BBQ_APRON_CREAM: [f32; 4] = [0.94, 0.91, 0.84, 1.0];
const BBQ_APRON_POCKET: [f32; 4] = [0.88, 0.84, 0.77, 1.0];
const BBQ_SHORTS_KHAKI: [f32; 4] = [0.64, 0.57, 0.45, 1.0];
const BBQ_SOCK_CREAM: [f32; 4] = [0.93, 0.91, 0.86, 1.0];
const BBQ_LOAFER_BROWN: [f32; 4] = [0.48, 0.30, 0.18, 1.0];
const TONGS_GRIP_DARK: [f32; 4] = [0.34, 0.37, 0.41, 1.0];

// Teal Tracksuit Jogger
const JOGGER_HAIR_BROWN: [f32; 4] = [0.42, 0.25, 0.14, 1.0];
const JOGGER_TEAL: [f32; 4] = [0.16, 0.68, 0.72, 1.0];
const JOGGER_TEAL_CUFF: [f32; 4] = [0.13, 0.56, 0.60, 1.0];
const JOGGER_WHITE: [f32; 4] = [0.97, 0.98, 0.98, 1.0];
const JOGGER_CORAL: [f32; 4] = [0.98, 0.30, 0.38, 1.0];
const JOGGER_YELLOW: [f32; 4] = [0.99, 0.82, 0.16, 1.0];

// Striped-Shirt Kid
const KID_HAIR_BROWN: [f32; 4] = [0.48, 0.30, 0.18, 1.0];
const KID_TEE_CREAM: [f32; 4] = [0.97, 0.94, 0.87, 1.0];
const KID_TEE_TANGERINE: [f32; 4] = [0.94, 0.56, 0.24, 1.0];
const KID_SHORTS_DENIM: [f32; 4] = [0.30, 0.47, 0.68, 1.0];
const KID_SOCK_WHITE: [f32; 4] = [0.97, 0.96, 0.94, 1.0];
const KID_SNEAKER_ORANGE: [f32; 4] = [0.92, 0.44, 0.22, 1.0];

// Shared prop dimension constants
const BASKET_TOP_RADIUS_M: f32 = 0.114;
const BASKET_BOT_RADIUS_M: f32 = 0.086;
const BASKET_HEIGHT_M: f32 = 0.152;
const BASKET_HANDLE_DROP_M: f32 = 0.092;

const WATERCAN_RADIUS_M: f32 = 0.072;
const WATERCAN_HEIGHT_M: f32 = 0.144;
const WATERCAN_HANDLE_DROP_M: f32 = 0.088;

const TONGS_LENGTH_M: f32 = 0.365;
const TONGS_HINGE_OFFSET_M: f32 = 0.068;

// ---------------------------------------------------------------------------
// 1. Orchard Farmer (Top-Left)
// ---------------------------------------------------------------------------

/// Build the Orchard Farmer character (Sheet 1, Top-Left), grounded at `Y = 0.0`.
pub fn build_orchard_farmer() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Adult,
        skin_color: FARMER_SKIN,
        torso_color: FARMER_SHIRT_RED,
        pants_color: FARMER_DENIM_BLUE,
        pants_accent_color: Some(FARMER_DENIM_CUFF),
        pants_style: PantsStyle::Overalls,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::WorkBoot,
        shoe_color: FARMER_BOOT_TAN,
        shoe_accent_color: FARMER_BOOT_RIM,
        socks_color: None,
        // Left hand (+X / viewer right) holds woven apple basket down at his side.
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.14,
            shoulder_abduct_rad: 0.34,
            elbow_bend_rad: 0.26,
            forearm_inward_rad: 0.0,
            sleeve: SleeveLength::Short,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        // Right hand (-X / viewer left) hangs relaxed at his side.
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.06,
            shoulder_abduct_rad: 0.26,
            elbow_bend_rad: 0.16,
            forearm_inward_rad: 0.04,
            sleeve: SleeveLength::Short,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            mustache: MustacheStyle::ThickBrown,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: FARMER_HAIR_BROWN,
            mustache_color: FARMER_MUSTACHE_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::ShortUnderHat, FARMER_HAIR_BROWN);
    add_hat(
        &mut set,
        &rig,
        HatStyle::StrawSunHat {
            crown_color: FARMER_STRAW_CROWN,
            band_color: FARMER_STRAW_BAND,
        },
    );
    add_solid_straw_hat_brim(&mut set, &rig, FARMER_STRAW_CROWN);
    add_plump_mustache_boost(&mut set, &rig, FARMER_MUSTACHE_BROWN);
    add_collar(&mut set, &rig, FARMER_SHIRT_RED);
    add_plaid_shirt_accents(&mut set, &rig, FARMER_PLAID_DARK);
    add_farmer_plaid_grid(&mut set, &rig);
    add_rolled_plaid_sleeves(&mut set, &rig);
    add_overalls_bib_and_straps(&mut set, &rig, FARMER_DENIM_BLUE, COLOR_GOLD_METAL);
    set.with_bone(PersonBone::ForearmL, |set| {
        add_wicker_apple_basket(set, rig.left_hand_pos);
    });

    set.ground_to_zero();
    set
}

fn add_solid_straw_hat_brim(set: &mut PersonMeshSet, rig: &CharacterRig, straw_color: [f32; 4]) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let brim_y = c[1] + r * 0.56;
    let underside_col = shade_color(straw_color, 0.88);
    // Double-sided solid inner & outer straw brim tiers bridging seamlessly from crown to rim
    // so viewing from below/front never shows a single-sided culled halo gap.
    add_cylinder(
        &mut set.matte,
        [c[0], brim_y + 0.012, c[2]],
        r * 1.38,
        r * 1.46,
        0.026,
        24,
        [0.0; 3],
        true,
        true,
        straw_color,
    );
    add_cylinder(
        &mut set.matte,
        [c[0], brim_y - 0.014, c[2]],
        r * 1.44,
        r * 1.69,
        0.028,
        24,
        [0.0; 3],
        true,
        true,
        underside_col,
    );
    // Subtle woven straw texture rings on top surface of brim
    for &(rad_mul, y_off) in &[(1.18_f32, 0.024_f32), (1.44, 0.002)] {
        add_torus(
            &mut set.matte,
            [c[0], brim_y + y_off, c[2]],
            r * rad_mul,
            0.009,
            24,
            6,
            [0.0; 3],
            shade_color(straw_color, 0.93),
        );
    }
}

fn add_farmer_plaid_grid(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Crisp vertical dark-red plaid lines across chest, sides, and back so the flannel reads
    // unmistakably as woven check plaid rather than horizontal stripes.
    let (y_bot, hw_b, hd_b, cz_b) = torso_ellipse_at(rig, 0.30);
    let (y_mid, hw_m, hd_m, cz_m) = torso_ellipse_at(rig, 0.62);
    let (y_top, hw_t, hd_t, cz_t) = torso_ellipse_at(rig, 0.90);
    let angles_rad: [f32; 8] = [0.25, 0.85, 1.35, 1.79, 2.29, 2.89, -0.75, -2.39];
    for a in angles_rad {
        let (sa, ca) = a.sin_cos();
        let p0 = [ca * (hw_b + 0.007), y_bot, cz_b + sa * (hd_b + 0.007)];
        let p1 = [ca * (hw_m + 0.007), y_mid, cz_m + sa * (hd_m + 0.007)];
        let p2 = [ca * (hw_t + 0.006), y_top, cz_t + sa * (hd_t + 0.006)];
        add_tube_path(
            &mut set.matte,
            &[p0, p1, p2],
            0.0085,
            6,
            false,
            true,
            FARMER_PLAID_DARK,
        );
    }
}

fn add_rolled_plaid_sleeves(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let skel = set
        .skeleton()
        .copied()
        .unwrap_or_else(|| rig.to_skeleton_spec());
    let cuff_r = 0.064_f32;
    for (side, shoulder, elbow) in [
        (1.0_f32, rig.left_shoulder_pos, rig.left_elbow_pos),
        (-1.0_f32, rig.right_shoulder_pos, rig.right_elbow_pos),
    ] {
        let is_left = side > 0.0;
        let sleeve_start = set.vertex_counts();
        let dir = normalize3(sub3(elbow, shoulder));
        let (u_out, u_fwd) = ortho_basis_with_hint(dir, [side, 0.0, 0.0]);
        // Two horizontal dark-red plaid bands wrapping upper sleeve
        for &(t0, t1) in &[(0.18_f32, 0.30_f32), (0.46, 0.58)] {
            let a = lerp3(shoulder, elbow, t0);
            let b = lerp3(shoulder, elbow, t1);
            add_cylinder_between(&mut set.matte, a, b, 0.062, 12, true, FARMER_PLAID_DARK);
        }
        // Lengthwise vertical plaid stripes running down front/outer/back of each sleeve
        let s_start = lerp3(shoulder, elbow, 0.06);
        let s_end = lerp3(shoulder, elbow, 0.68);
        for &(cu, cf) in &[(1.0_f32, 0.0_f32), (0.35, 0.94), (0.35, -0.94)] {
            let off = add3(mul3(u_out, cu * 0.058), mul3(u_fwd, cf * 0.058));
            add_capsule_between(
                &mut set.matte,
                add3(s_start, off),
                add3(s_end, off),
                0.008,
                6,
                2,
                FARMER_PLAID_DARK,
            );
        }
        // Rolled sleeve cuff near sleeve hem
        let cuff_a = lerp3(shoulder, elbow, 0.68);
        let cuff_b = add3(cuff_a, mul3(dir, 0.032));
        add_cylinder_between(
            &mut set.matte,
            cuff_a,
            cuff_b,
            cuff_r,
            14,
            true,
            shade_color(FARMER_SHIRT_RED, 0.88),
        );
        set.skin_since(sleeve_start, |p| skin_arm_vertex(p, &skel, is_left));
    }
}

fn add_wicker_apple_basket(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    let bx = hand_pos[0] + 0.014;
    let bz = hand_pos[2] + 0.008;
    let rim_y = hand_pos[1] - BASKET_HANDLE_DROP_M;
    let center_y = rim_y - BASKET_HEIGHT_M * 0.5;
    let bot_y = rim_y - BASKET_HEIGHT_M;

    // Tapered wicker shell
    add_cylinder(
        &mut set.matte,
        [bx, center_y, bz],
        BASKET_TOP_RADIUS_M,
        BASKET_BOT_RADIUS_M,
        BASKET_HEIGHT_M,
        18,
        [0.0; 3],
        true,
        true,
        WICKER_BASE,
    );
    // Dark recessed basket bed right below the apples
    add_cylinder(
        &mut set.matte,
        [bx, rim_y - 0.006, bz],
        BASKET_TOP_RADIUS_M * 0.90,
        BASKET_TOP_RADIUS_M * 0.88,
        0.018,
        16,
        [0.0; 3],
        true,
        false,
        WICKER_INTERIOR,
    );

    // Horizontal woven wicker bands
    for (i, frac) in [0.16_f32, 0.38, 0.60, 0.82].into_iter().enumerate() {
        let r = BASKET_BOT_RADIUS_M + (BASKET_TOP_RADIUS_M - BASKET_BOT_RADIUS_M) * frac;
        let y = bot_y + BASKET_HEIGHT_M * frac;
        let col = if i % 2 == 0 {
            WICKER_WEAVE_DARK
        } else {
            WICKER_WEAVE_LIGHT
        };
        add_torus(&mut set.matte, [bx, y, bz], r, 0.0085, 18, 6, [0.0; 3], col);
    }

    // Braided thick wicker top rim & bottom foot ring
    add_torus(
        &mut set.matte,
        [bx, rim_y, bz],
        BASKET_TOP_RADIUS_M + 0.004,
        0.013,
        20,
        7,
        [0.0; 3],
        WICKER_WEAVE_DARK,
    );
    add_torus(
        &mut set.matte,
        [bx, bot_y + 0.006, bz],
        BASKET_BOT_RADIUS_M + 0.002,
        0.010,
        18,
        6,
        [0.0; 3],
        WICKER_WEAVE_DARK,
    );

    // Vertical wicker ribs around circumference
    let rib_count = 10usize;
    for i in 0..rib_count {
        let a = (i as f32 / rib_count as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        let p0 = [
            bx + ca * (BASKET_BOT_RADIUS_M + 0.003),
            bot_y + 0.008,
            bz + sa * (BASKET_BOT_RADIUS_M + 0.003),
        ];
        let p1 = [
            bx + ca * (BASKET_TOP_RADIUS_M + 0.003),
            rim_y,
            bz + sa * (BASKET_TOP_RADIUS_M + 0.003),
        ];
        add_capsule_between(&mut set.matte, p0, p1, 0.006, 6, 2, WICKER_WEAVE_DARK);
    }

    // Arched woven handle sweeping from -X rim up through hand_pos to +X rim
    let handle_segs = 10usize;
    let mut handle_pts = Vec::with_capacity(handle_segs + 1);
    for i in 0..=handle_segs {
        let u = i as f32 / handle_segs as f32;
        let ang = PI * (1.0 - u); // PI (-X) -> 0 (+X)
        let (sa, ca) = ang.sin_cos();
        // Pull peak gently toward exact hand_pos so farmer's fist wraps cleanly around it.
        let peak_blend = sa * sa;
        let px = bx + ca * (BASKET_TOP_RADIUS_M + 0.002) + (hand_pos[0] - bx) * peak_blend;
        let py = rim_y + sa * BASKET_HANDLE_DROP_M;
        let pz = bz + (hand_pos[2] - bz) * peak_blend;
        handle_pts.push([px, py, pz]);
    }
    add_tube_path(
        &mut set.matte,
        &handle_pts,
        0.0115,
        8,
        false,
        true,
        WICKER_WEAVE_DARK,
    );

    // Overflowing glossy red apples piled inside the basket!
    let apples: [([f32; 3], f32, [f32; 4]); 9] = [
        ([0.056, 0.014, 0.016], 0.036, APPLE_RED_BRIGHT),
        ([0.024, 0.012, 0.055], 0.035, APPLE_RED_WARM),
        ([-0.036, 0.014, 0.046], 0.036, APPLE_RED_DEEP),
        ([-0.060, 0.012, -0.006], 0.035, APPLE_RED_BRIGHT),
        ([-0.028, 0.012, -0.052], 0.035, APPLE_RED_WARM),
        ([0.038, 0.012, -0.044], 0.035, APPLE_RED_DEEP),
        ([0.024, 0.040, 0.020], 0.035, APPLE_RED_WARM),
        ([-0.028, 0.042, 0.006], 0.036, APPLE_RED_BRIGHT),
        ([0.004, 0.046, -0.024], 0.034, APPLE_RED_DEEP),
    ];
    for (idx, (off, rad, col)) in apples.into_iter().enumerate() {
        let ap = [bx + off[0], rim_y + off[1], bz + off[2]];
        add_sphere(
            &mut set.glossy,
            ap,
            [rad, rad * 0.90, rad],
            12,
            7,
            [0.0; 3],
            col,
        );
        // Tiny stem on upper & front apples
        if idx >= 5 || idx == 1 {
            let s0 = [ap[0], ap[1] + rad * 0.78, ap[2]];
            let s1 = [ap[0] + 0.005, ap[1] + rad * 1.18, ap[2] + 0.003];
            add_capsule_between(&mut set.matte, s0, s1, 0.0035, 6, 2, APPLE_STEM_BROWN);
        }
    }

    // Crisp green orchard leaves tucked around the apple mound
    let leaves: [([f32; 3], [f32; 3]); 4] = [
        ([0.062, 0.032, 0.040], [0.22, 0.55, -0.35]),
        ([-0.058, 0.030, 0.032], [0.18, -0.50, 0.40]),
        ([0.002, 0.064, 0.034], [0.35, 0.20, -0.15]),
        ([-0.016, 0.066, -0.010], [-0.25, -0.35, 0.28]),
    ];
    for (off, rot) in leaves {
        add_sphere(
            &mut set.matte,
            [bx + off[0], rim_y + off[1], bz + off[2]],
            [0.022, 0.006, 0.012],
            8,
            5,
            rot,
            APPLE_LEAF_GREEN,
        );
    }
}

// ---------------------------------------------------------------------------
// 2. Park Ranger (Top-Center)
// ---------------------------------------------------------------------------

/// Build the Park Ranger character (Sheet 1, Top-Center), grounded at `Y = 0.0`.
pub fn build_park_ranger() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Adult,
        skin_color: SKIN_PEACH,
        torso_color: RANGER_SHIRT_KHAKI,
        pants_color: RANGER_SHORTS_OLIVE,
        pants_accent_color: None,
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::WorkBoot,
        shoe_color: RANGER_BOOT_BROWN,
        shoe_accent_color: RANGER_BOOT_TRIM,
        socks_color: Some(RANGER_SOCK_BEIGE),
        // Left arm (+X / viewer right) relaxed at his side.
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.06,
            shoulder_abduct_rad: 0.25,
            elbow_bend_rad: 0.18,
            forearm_inward_rad: 0.04,
            sleeve: SleeveLength::Short,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        // Right arm (-X / viewer left) bent up to grip the right backpack shoulder strap!
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.22,
            shoulder_abduct_rad: 0.36,
            elbow_bend_rad: 1.56,
            forearm_inward_rad: 0.66,
            sleeve: SleeveLength::Short,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: RANGER_HAIR_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::ShortUnderHat, RANGER_HAIR_BROWN);
    add_hat(
        &mut set,
        &rig,
        HatStyle::RangerCampaignHat {
            color: RANGER_HAT_OLIVE,
            band_color: RANGER_HAT_BAND,
        },
    );
    add_collar(&mut set, &rig, RANGER_SHIRT_KHAKI);
    add_belt_and_pouches(&mut set, &rig, RANGER_BELT_BROWN, COLOR_GOLD_METAL, false);
    add_backpack(
        &mut set,
        &rig,
        RANGER_PACK_OLIVE,
        RANGER_STRAP_BROWN,
        Some(RANGER_BEDROLL_TAN),
    );
    add_ranger_uniform_details(&mut set, &rig);

    set.ground_to_zero();
    set
}

fn add_ranger_uniform_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Center front button placket & 3 neat buttons
    let (y_bot, _, hd_b, cz_b) = torso_ellipse_at(rig, 0.28);
    let (y_top, _, hd_t, cz_t) = torso_ellipse_at(rig, 0.88);
    let placket_y = (y_bot + y_top) * 0.5;
    let placket_z = (cz_b + hd_b + cz_t + hd_t) * 0.5 + 0.008;
    add_rounded_box(
        &mut set.matte,
        [0.0, placket_y, placket_z],
        [0.032, (y_top - y_bot).max(0.10), 0.012],
        0.004,
        1,
        [0.0; 3],
        RANGER_SHIRT_TRIM,
    );
    for fy in [0.36_f32, 0.54, 0.72] {
        let (by, _, bhd, bcz) = torso_ellipse_at(rig, fy);
        add_sphere(
            &mut set.matte,
            [0.0, by, bcz + bhd + 0.016],
            [0.009; 3],
            8,
            5,
            [0.0; 3],
            RANGER_BELT_BROWN,
        );
    }

    // Two buttoned chest flap pockets
    let (py, phw, phd, pcz) = torso_ellipse_at(rig, 0.58);
    for side in [-1.0_f32, 1.0] {
        let px = side * phw * 0.44;
        let pz = pcz + phd * 0.92 + 0.010;
        let yaw = side * 0.30;
        add_rounded_box(
            &mut set.matte,
            [px, py, pz],
            [0.068, 0.066, 0.014],
            0.005,
            1,
            [0.0, yaw, 0.0],
            RANGER_SHIRT_TRIM,
        );
        // Pocket top flap
        add_rounded_box(
            &mut set.matte,
            [px, py + 0.022, pz + 0.005],
            [0.072, 0.022, 0.014],
            0.004,
            1,
            [0.0, yaw, 0.0],
            shade_color(RANGER_SHIRT_KHAKI, 0.90),
        );
    }

    // Small gleaming gold ranger shield badge above left chest pocket (+X / viewer right)
    let (by, bhw, bhd, bcz) = torso_ellipse_at(rig, 0.74);
    let badge_p = [bhw * 0.44, by, bcz + bhd * 0.92 + 0.014];
    add_rounded_box(
        &mut set.metal,
        badge_p,
        [0.036, 0.044, 0.014],
        0.006,
        1,
        [0.0, 0.30, 0.0],
        COLOR_GOLD_METAL,
    );
    add_sphere(
        &mut set.metal,
        [badge_p[0], badge_p[1] - 0.018, badge_p[2] + 0.002],
        [0.014, 0.012, 0.008],
        8,
        5,
        [0.0; 3],
        COLOR_GOLD_METAL,
    );

    // Side leather hip pouch on left hip (+X / viewer right)
    let (wy, whw, whd, wcz) = torso_ellipse_at(rig, 0.20);
    add_rounded_box(
        &mut set.matte,
        [whw + 0.024, wy - 0.012, wcz + whd * 0.28],
        [0.048, 0.072, 0.056],
        0.010,
        2,
        [0.0; 3],
        shade_color(RANGER_BELT_BROWN, 0.90),
    );
    add_rounded_box(
        &mut set.metal,
        [whw + 0.046, wy - 0.002, wcz + whd * 0.28],
        [0.010, 0.016, 0.018],
        0.003,
        1,
        [0.0; 3],
        COLOR_GOLD_METAL,
    );

    // Subtle olive cargo thigh pockets on outer shorts
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [side * 0.168, rig.pelvis_pos[1] - 0.082, 0.006],
            [0.026, 0.068, 0.072],
            0.008,
            1,
            [0.0; 3],
            shade_color(RANGER_SHORTS_OLIVE, 0.90),
        );
    }

    // Wristwatch on left wrist (+X / viewer right)
    let watch_p = lerp3(rig.left_elbow_pos, rig.left_hand_pos, 0.72);
    let arm_dir = normalize3(sub3(rig.left_hand_pos, rig.left_elbow_pos));
    add_cylinder_between(
        &mut set.matte,
        sub3(watch_p, mul3(arm_dir, 0.012)),
        add3(watch_p, mul3(arm_dir, 0.012)),
        0.050,
        12,
        true,
        RANGER_WATCH_DARK,
    );
    add_sphere(
        &mut set.metal,
        add3(watch_p, [0.032, 0.0, 0.022]),
        [0.014, 0.016, 0.010],
        8,
        5,
        [0.0; 3],
        COLOR_SILVER_METAL,
    );

    // Wider, higher olive hiking backpack + chunky rolled sleeping pad framing his shoulders
    // clearly from the front view (matching Reference Sheet 1 top-center!).
    let pack_w = rig.torso_half_width * 2.26;
    let pack_h = rig.torso_height * 0.86;
    let pack_d = rig.torso_half_depth * 1.06;
    let pack_c = [
        rig.back_pos[0],
        rig.chest_pos[1] + 0.015,
        rig.back_pos[2] - pack_d * 0.44,
    ];
    add_rounded_box(
        &mut set.matte,
        pack_c,
        [pack_w, pack_h, pack_d],
        0.056,
        2,
        [0.0; 3],
        RANGER_PACK_OLIVE,
    );
    // Plump left & right olive side utility pouches framing torso silhouette from front view
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [
                pack_c[0] + side * (pack_w * 0.50),
                pack_c[1] - pack_h * 0.16,
                pack_c[2] + pack_d * 0.08,
            ],
            [0.082, pack_h * 0.52, pack_d * 0.72],
            0.026,
            2,
            [0.0; 3],
            shade_color(RANGER_PACK_OLIVE, 0.90),
        );
    }
    // Chunky, wide, high-mounted rolled tan sleeping pad across top of pack behind shoulders!
    let roll_y = rig.neck_pos[1] - 0.008;
    let roll_z = pack_c[2] + 0.008;
    let roll_r = 0.090_f32;
    let roll_len = rig.torso_half_width * 2.76;
    let roll_half_len = roll_len * 0.5;
    add_cylinder(
        &mut set.matte,
        [pack_c[0], roll_y, roll_z],
        roll_r,
        roll_r,
        roll_len,
        18,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        RANGER_BEDROLL_TAN,
    );
    // Twin leather cinch straps wrapping the high sleeping pad + rolled spiral end-rings
    for side in [-1.0_f32, 1.0] {
        add_torus(
            &mut set.matte,
            [pack_c[0] + side * (roll_half_len * 0.56), roll_y, roll_z],
            roll_r + 0.004,
            0.013,
            16,
            6,
            [0.0, 0.0, FRAC_PI_2],
            RANGER_STRAP_BROWN,
        );
        add_torus(
            &mut set.matte,
            [pack_c[0] + side * (roll_half_len + 0.003), roll_y, roll_z],
            roll_r * 0.64,
            0.010,
            14,
            6,
            [0.0, 0.0, FRAC_PI_2],
            shade_color(RANGER_BEDROLL_TAN, 0.74),
        );
        add_sphere(
            &mut set.matte,
            [pack_c[0] + side * (roll_half_len + 0.004), roll_y, roll_z],
            [0.010, roll_r * 0.30, roll_r * 0.30],
            8,
            5,
            [0.0; 3],
            shade_color(RANGER_BEDROLL_TAN, 0.60),
        );
    }

    // Anchor the right backpack shoulder strap cleanly through his gripping right hand (-X)!
    let (y_top, hw_t, hd_t, cz_t) = torso_ellipse_at(rig, 0.90);
    let (y_bot, hw_b, hd_b, cz_b) = torso_ellipse_at(rig, 0.24);
    let grip_strap = [
        [-hw_t * 0.76, rig.neck_pos[1] - 0.006, 0.02],
        [-hw_t * 0.76, y_top, cz_t + hd_t + 0.022],
        rig.right_hand_pos,
        [-hw_b * 0.80, y_bot + 0.04, cz_b + hd_b + 0.020],
    ];
    add_tube_path(
        &mut set.matte,
        &grip_strap,
        0.020,
        8,
        false,
        true,
        RANGER_STRAP_BROWN,
    );
}

// ---------------------------------------------------------------------------
// 3. Garden Grandma (Top-Right)
// ---------------------------------------------------------------------------

/// Build the Garden Grandma character (Sheet 1, Top-Right), grounded at `Y = 0.0`.
pub fn build_garden_grandma() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Elder,
        skin_color: SKIN_FAIR,
        torso_color: GRANDMA_CARDIGAN_CREAM,
        pants_color: GRANDMA_DRESS_SAGE,
        // Keep `None` so legs stay fair skin beneath the flared dress skirt!
        pants_accent_color: None,
        pants_style: PantsStyle::Skirt,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Flat,
        shoe_color: GRANDMA_FLAT_TAUPE,
        shoe_accent_color: shade_color(GRANDMA_FLAT_TAUPE, 0.85),
        socks_color: None,
        // Left arm (+X / viewer right) raised in canonical upright friendly wave.
        left_arm: ArmPoseSpec::waving(SleeveLength::Long),
        // Right arm (-X / viewer left) lowered holding the sage-green watering can.
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.14,
            shoulder_abduct_rad: 0.36,
            elbow_bend_rad: 0.28,
            forearm_inward_rad: 0.0,
            sleeve: SleeveLength::Long,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: GRANDMA_BROW_SILVER,
            eyelashes: true,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(shade_color(GRANDMA_CARDIGAN_CREAM, 0.92)),
        skirt_length_scale: 1.08,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::CurlyElderBun,
        GRANDMA_HAIR_SILVER,
    );
    add_hat(
        &mut set,
        &rig,
        HatStyle::WideBrimSunHat {
            color: GRANDMA_HAT_CREAM,
            band_color: GRANDMA_HAT_BAND,
        },
    );
    add_earrings(&mut set, &rig, false, GRANDMA_PEARL);
    add_open_jacket_lapels(
        &mut set,
        &rig,
        GRANDMA_CARDIGAN_CREAM,
        GRANDMA_DRESS_SAGE,
        LapelStyle::Cardigan,
    );
    add_grandma_floral_embroidery(&mut set, &rig);
    set.with_bone(PersonBone::ForearmR, |set| {
        add_sage_watering_can(set, rig.right_hand_pos);
    });

    set.ground_to_zero();
    set
}

fn add_grandma_floral_embroidery(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Rich embroidered coral 4-petal rosettes + vivid sage leaves down both cardigan panels
    let cardigan_fracs: [f32; 3] = [0.28, 0.50, 0.72];
    for side in [-1.0_f32, 1.0] {
        for &fy in &cardigan_fracs {
            let (y, hw, hd, cz) = torso_ellipse_at(rig, fy);
            let fx = side * hw * 0.56;
            let fz = cz + hd * 0.85 + 0.016;
            let yaw = side * 0.42;
            // Four-petal coral flower rosette + bright golden center
            for (px_off, py_off) in [(0.011_f32, 0.0), (-0.011, 0.0), (0.0, 0.011), (0.0, -0.011)] {
                add_sphere(
                    &mut set.matte,
                    [fx + px_off, y + py_off, fz],
                    [0.012, 0.012, 0.007],
                    8,
                    5,
                    [0.0, yaw, 0.0],
                    GRANDMA_FLOWER_CORAL,
                );
            }
            add_sphere(
                &mut set.matte,
                [fx + side * 0.002, y, fz + 0.006],
                [0.008, 0.008, 0.006],
                7,
                4,
                [0.0; 3],
                GRANDMA_FLOWER_GOLD,
            );
            // Twin rich sage leaves tucked beside each blossom
            for (lx, ly, tilt) in [(0.017_f32, -0.018_f32, -0.50_f32), (-0.016, 0.017, 0.45)] {
                add_sphere(
                    &mut set.matte,
                    [fx + side * lx, y + ly, fz - 0.001],
                    [0.015, 0.008, 0.006],
                    7,
                    4,
                    [0.0, yaw, side * tilt],
                    GRANDMA_LEAF_SAGE,
                );
            }
        }
    }

    // Subtle coral & sage floral motif resting cleanly ON the upper/mid skirt surface
    // (strictly above bottom skirt hem `bot_y = top_y - skirt_drop`, zero stray hanging dots!).
    let (top_y, top_hw, top_hd, top_cz) = torso_ellipse_at(rig, 0.34);
    let skirt_drop = (rig.pelvis_pos[1] - 0.098 * 1.15) * 0.72 * 1.08;
    let skirt_blooms: [(f32, f32, bool); 4] = [
        (-0.46, 0.42, true),
        (0.02, 0.64, true),
        (0.46, 0.44, true),
        (-0.22, 0.68, false),
    ];
    for (ang_off, frac_drop, is_coral) in skirt_blooms {
        let drop_m = skirt_drop * frac_drop;
        let flare = 1.0 + 0.46 * frac_drop;
        let a = FRAC_PI_2 + ang_off;
        let (sa, ca) = a.sin_cos();
        let px = ca * (top_hw * flare + 0.015);
        let py = top_y - drop_m;
        let pz = top_cz + sa * (top_hd * flare + 0.015);
        add_sphere(
            &mut set.matte,
            [px, py, pz],
            [0.017, 0.017, 0.007],
            8,
            5,
            [0.0, ang_off, 0.0],
            if is_coral {
                GRANDMA_FLOWER_CORAL
            } else {
                GRANDMA_LEAF_SAGE
            },
        );
        if is_coral {
            add_sphere(
                &mut set.matte,
                [px, py, pz + 0.005],
                [0.007, 0.007, 0.005],
                6,
                4,
                [0.0; 3],
                GRANDMA_FLOWER_GOLD,
            );
        }
    }
}

fn add_sage_watering_can(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    let cx = hand_pos[0] - 0.016;
    let cz = hand_pos[2] + 0.006;
    let top_y = hand_pos[1] - WATERCAN_HANDLE_DROP_M;
    let center_y = top_y - WATERCAN_HEIGHT_M * 0.5;
    let bot_y = top_y - WATERCAN_HEIGHT_M;

    // Cylindrical matte sage-green watering can tank
    add_cylinder(
        &mut set.matte,
        [cx, center_y, cz],
        WATERCAN_RADIUS_M,
        WATERCAN_RADIUS_M * 1.04,
        WATERCAN_HEIGHT_M,
        18,
        [0.0; 3],
        true,
        true,
        WATERCAN_SAGE,
    );
    // Crisp top & bottom rolled metal rims
    add_torus(
        &mut set.matte,
        [cx, top_y, cz],
        WATERCAN_RADIUS_M + 0.002,
        0.009,
        18,
        6,
        [0.0; 3],
        WATERCAN_SAGE_DARK,
    );
    add_torus(
        &mut set.matte,
        [cx, bot_y + 0.005, cz],
        WATERCAN_RADIUS_M * 1.04,
        0.008,
        18,
        6,
        [0.0; 3],
        WATERCAN_SAGE_DARK,
    );
    // Dark recessed fill opening on top
    add_cylinder(
        &mut set.matte,
        [cx - 0.010, top_y + 0.002, cz],
        WATERCAN_RADIUS_M * 0.56,
        WATERCAN_RADIUS_M * 0.56,
        0.008,
        14,
        [0.0; 3],
        true,
        false,
        WATERCAN_NOZZLE_DOT,
    );
    // Half-lid splash guard on the inner (+X) top edge
    add_rounded_box(
        &mut set.matte,
        [cx + WATERCAN_RADIUS_M * 0.42, top_y + 0.006, cz],
        [WATERCAN_RADIUS_M * 0.72, 0.012, WATERCAN_RADIUS_M * 1.24],
        0.005,
        1,
        [0.0; 3],
        WATERCAN_SAGE,
    );

    // Sweeping arched curved handle: inner top rim -> right through hand_pos -> outer lower wall
    let handle_pts: [[f32; 3]; 9] = [
        [cx + WATERCAN_RADIUS_M * 0.62, top_y + 0.004, cz],
        [
            cx + WATERCAN_RADIUS_M * 0.48,
            top_y + WATERCAN_HANDLE_DROP_M * 0.66,
            cz,
        ],
        [hand_pos[0] + 0.022, hand_pos[1] - 0.004, hand_pos[2]],
        hand_pos,
        [hand_pos[0] - 0.036, hand_pos[1] - 0.008, hand_pos[2]],
        [cx - WATERCAN_RADIUS_M * 1.48, top_y + 0.018, cz],
        [cx - WATERCAN_RADIUS_M * 1.62, center_y + 0.016, cz],
        [cx - WATERCAN_RADIUS_M * 1.44, bot_y + 0.042, cz],
        [cx - WATERCAN_RADIUS_M * 0.92, bot_y + 0.028, cz],
    ];
    add_tube_path(
        &mut set.matte,
        &handle_pts,
        0.011,
        8,
        false,
        true,
        WATERCAN_SAGE_DARK,
    );

    // Angled tapered pouring spout extending forward-and-inward (+X, +Y, +Z), clear of skirt
    let spout_base = [cx + WATERCAN_RADIUS_M * 0.82, bot_y + 0.042, cz + 0.018];
    let spout_mid = [cx + WATERCAN_RADIUS_M + 0.044, center_y + 0.034, cz + 0.064];
    let spout_neck = [cx + WATERCAN_RADIUS_M + 0.084, top_y + 0.022, cz + 0.106];
    let spout_dir = normalize3(sub3(spout_neck, spout_base));
    let rose_tip = add3(spout_neck, mul3(spout_dir, 0.030));

    add_variable_tube_path(
        &mut set.matte,
        &[
            (spout_base, 0.022, WATERCAN_SAGE),
            (spout_mid, 0.016, WATERCAN_SAGE),
            (spout_neck, 0.011, WATERCAN_SAGE),
            (
                add3(spout_neck, mul3(spout_dir, 0.008)),
                0.017,
                WATERCAN_SAGE_DARK,
            ),
            (rose_tip, 0.030, WATERCAN_SAGE),
        ],
        12,
        true,
    );

    // Perforated sprinkler rose face & dark spray holes
    let face_c = add3(rose_tip, mul3(spout_dir, 0.003));
    let (u_axis, v_axis) = ortho_basis(spout_dir);
    add_sphere(
        &mut set.matte,
        face_c,
        [0.016, 0.016, 0.016],
        10,
        6,
        [0.0; 3],
        WATERCAN_SAGE_DARK,
    );
    // Center + 6 ring sprinkler perforation dots on the rose head
    let dot_center = add3(rose_tip, mul3(spout_dir, 0.014));
    add_sphere(
        &mut set.matte,
        dot_center,
        [0.0045; 3],
        6,
        4,
        [0.0; 3],
        WATERCAN_NOZZLE_DOT,
    );
    for k in 0..6 {
        let a = (k as f32 / 6.0) * TAU;
        let (sa, ca) = a.sin_cos();
        let dot_p = add3(
            add3(rose_tip, mul3(spout_dir, 0.010)),
            add3(mul3(u_axis, ca * 0.015), mul3(v_axis, sa * 0.015)),
        );
        add_sphere(
            &mut set.matte,
            dot_p,
            [0.0042; 3],
            6,
            4,
            [0.0; 3],
            WATERCAN_NOZZLE_DOT,
        );
    }
}

// ---------------------------------------------------------------------------
// 4. BBQ Grill Dad (Bottom-Left)
// ---------------------------------------------------------------------------

/// Build the BBQ Grill Dad character (Sheet 1, Bottom-Left), grounded at `Y = 0.0`.
pub fn build_bbq_dad() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::StockyAdult,
        skin_color: SKIN_PEACH,
        torso_color: BBQ_POLO_TAN,
        pants_color: BBQ_SHORTS_KHAKI,
        pants_accent_color: None,
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Loafer,
        shoe_color: BBQ_LOAFER_BROWN,
        shoe_accent_color: shade_color(BBQ_LOAFER_BROWN, 0.84),
        socks_color: Some(BBQ_SOCK_CREAM),
        // Left arm (+X / viewer right) raised holding the gleaming silver BBQ grill tongs!
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.24,
            shoulder_abduct_rad: 0.66,
            elbow_bend_rad: 1.38,
            forearm_inward_rad: -0.06,
            sleeve: SleeveLength::Short,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        // Right arm (-X / viewer left) relaxed down at his side.
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.05,
            shoulder_abduct_rad: 0.25,
            elbow_bend_rad: 0.16,
            forearm_inward_rad: 0.04,
            sleeve: SleeveLength::Short,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::Grin,
            mustache: MustacheStyle::ThickBrown,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: BBQ_HAIR_BROWN,
            mustache_color: BBQ_MUSTACHE_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::CombedSidePart, BBQ_HAIR_BROWN);
    add_plump_mustache_boost(&mut set, &rig, BBQ_MUSTACHE_BROWN);
    add_collar(&mut set, &rig, BBQ_POLO_COLLAR);
    add_bbq_polo_placket(&mut set, &rig);
    add_apron(&mut set, &rig, BBQ_APRON_CREAM, BBQ_APRON_POCKET);
    set.with_bone(PersonBone::ForearmL, |set| {
        add_metal_bbq_tongs(set, rig.left_hand_pos);
    });

    set.ground_to_zero();
    set
}

fn add_bbq_polo_placket(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let (y_top, _, hd_t, cz_t) = torso_ellipse_at(rig, 0.90);
    // Crisp polo button placket peeking neatly between collar points above apron bib
    add_rounded_box(
        &mut set.matte,
        [0.0, y_top - 0.022, cz_t + hd_t + 0.008],
        [0.036, 0.066, 0.014],
        0.004,
        1,
        [0.0; 3],
        BBQ_POLO_COLLAR,
    );
    add_sphere(
        &mut set.matte,
        [0.0, y_top - 0.020, cz_t + hd_t + 0.017],
        [0.008; 3],
        7,
        4,
        [0.0; 3],
        BBQ_APRON_CREAM,
    );
    // Crisp darker caramel sleeve-hem ribs separating short polo sleeves from skin
    for (shoulder, elbow) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos),
        (rig.right_shoulder_pos, rig.right_elbow_pos),
    ] {
        let hem_a = lerp3(shoulder, elbow, 0.68);
        let hem_b = lerp3(shoulder, elbow, 0.80);
        add_cylinder_between(
            &mut set.matte,
            hem_a,
            hem_b,
            0.070,
            14,
            true,
            BBQ_POLO_COLLAR,
        );
    }
}

fn add_metal_bbq_tongs(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    // Bold silver BBQ tongs pointing upward and slightly outward (+X) in a jaunty cookout silhouette
    let axis_up = normalize3([0.14, 0.985, 0.08]);
    let (axis_spread, axis_depth) = ortho_basis_with_hint(axis_up, [1.0, 0.0, 0.0]);
    let hinge_pos = sub3(hand_pos, mul3(axis_up, TONGS_HINGE_OFFSET_M));
    let metal_dark = shade_color(COLOR_SILVER_METAL, 0.78);

    // Bottom hinged U-bend cap + hanging loop ring
    add_sphere(
        &mut set.metal,
        hinge_pos,
        [0.020, 0.020, 0.020],
        10,
        6,
        [0.0; 3],
        metal_dark,
    );
    let loop_center = sub3(hinge_pos, mul3(axis_up, 0.026));
    add_torus(
        &mut set.metal,
        loop_center,
        0.020,
        0.0055,
        14,
        6,
        [FRAC_PI_2, 0.0, -0.14],
        COLOR_SILVER_METAL,
    );

    // Hinged V-arms diverging upward into bold scalloped gripping paddles!
    for side in [-1.0_f32, 1.0] {
        let p_hinge = add3(hinge_pos, mul3(axis_spread, side * 0.010));
        let p_grip = add3(
            add3(hinge_pos, mul3(axis_up, TONGS_HINGE_OFFSET_M + 0.022)),
            mul3(axis_spread, side * 0.020),
        );
        let p_mid = add3(
            add3(hinge_pos, mul3(axis_up, TONGS_LENGTH_M * 0.56)),
            mul3(axis_spread, side * 0.044),
        );
        let p_neck = add3(
            add3(hinge_pos, mul3(axis_up, TONGS_LENGTH_M * 0.80)),
            mul3(axis_spread, side * 0.066),
        );
        let p_tip = add3(
            add3(hinge_pos, mul3(axis_up, TONGS_LENGTH_M)),
            mul3(axis_spread, side * 0.054),
        );

        // Brushed-silver V-arm shaft
        add_variable_tube_path(
            &mut set.metal,
            &[
                (p_hinge, 0.0110, metal_dark),
                (p_grip, 0.0135, COLOR_SILVER_METAL),
                (p_mid, 0.0120, COLOR_SILVER_METAL),
                (p_neck, 0.0105, COLOR_SILVER_METAL),
            ],
            8,
            true,
        );

        // Dark textured grip inlay along the handle held by his fist
        add_capsule_between(
            &mut set.matte,
            add3(
                lerp3(p_hinge, p_grip, 0.38),
                mul3(axis_spread, side * 0.005),
            ),
            add3(lerp3(p_grip, p_mid, 0.36), mul3(axis_spread, side * 0.005)),
            0.0095,
            6,
            2,
            TONGS_GRIP_DARK,
        );

        // Bold cupped scalloped gripping paddle at top of each V-arm
        let paddle_c = lerp3(p_neck, p_tip, 0.52);
        add_sphere(
            &mut set.metal,
            paddle_c,
            [0.015, 0.048, 0.028],
            10,
            6,
            [0.08, 0.0, -0.14 + side * 0.18],
            COLOR_SILVER_METAL,
        );
        // Three scalloped inner gripping teeth along each paddle edge
        for k in 0..3 {
            let u = 0.22 + k as f32 * 0.29;
            let scallop_p = add3(
                lerp3(p_neck, p_tip, u),
                add3(mul3(axis_spread, -side * 0.012), mul3(axis_depth, 0.005)),
            );
            add_sphere(
                &mut set.metal,
                scallop_p,
                [0.0085, 0.010, 0.020],
                7,
                4,
                [0.0; 3],
                metal_dark,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Teal Tracksuit Jogger (Bottom-Center)
// ---------------------------------------------------------------------------

/// Build the Teal Tracksuit Jogger character (Sheet 1, Bottom-Center), grounded at `Y = 0.0`.
pub fn build_teal_jogger() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Teen,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: JOGGER_TEAL,
        pants_color: JOGGER_TEAL,
        pants_accent_color: Some(JOGGER_WHITE),
        pants_style: PantsStyle::TrackPants,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: JOGGER_TEAL,
        shoe_accent_color: JOGGER_WHITE,
        socks_color: Some(JOGGER_WHITE),
        // Left arm (+X / viewer right) pumping high & forward in energetic mid-jog!
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.62,
            shoulder_abduct_rad: 0.42,
            elbow_bend_rad: 1.62,
            forearm_inward_rad: 0.20,
            sleeve: SleeveLength::Long,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        // Right arm (-X / viewer left) driving dynamically back & out in counter-stride!
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: -0.48,
            shoulder_abduct_rad: 0.48,
            elbow_bend_rad: 1.38,
            forearm_inward_rad: 0.12,
            sleeve: SleeveLength::Long,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: JOGGER_HAIR_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(JOGGER_TEAL_CUFF),
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::SpikyShort, JOGGER_HAIR_BROWN);
    add_hat(
        &mut set,
        &rig,
        HatStyle::Sweatband {
            color: JOGGER_TEAL,
            stripe_color: JOGGER_WHITE,
        },
    );
    add_jogger_tracksuit_details(&mut set, &rig);

    set.ground_to_zero();
    set
}

fn add_jogger_tracksuit_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let ny = rig.neck_pos[1];

    // Stand-up zip tracksuit collar with crisp white upper trim
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.014, 0.004],
        0.076,
        0.022,
        18,
        6,
        [0.10, 0.0, 0.0],
        JOGGER_TEAL,
    );
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.028, 0.006],
        0.078,
        0.008,
        18,
        6,
        [0.10, 0.0, 0.0],
        JOGGER_WHITE,
    );

    // Center front white zipper seam + gleaming silver zipper pull
    let mut zip_pts = Vec::with_capacity(5);
    for fy in [0.18_f32, 0.36, 0.54, 0.72, 0.90] {
        let (y, _, hd, cz) = torso_ellipse_at(rig, fy);
        zip_pts.push([0.0, y, cz + hd + 0.010]);
    }
    add_tube_path(
        &mut set.matte,
        &zip_pts,
        0.0085,
        6,
        false,
        true,
        JOGGER_WHITE,
    );
    let zip_top = zip_pts[4];
    add_rounded_box(
        &mut set.metal,
        [0.0, zip_top[1] - 0.010, zip_top[2] + 0.008],
        [0.014, 0.024, 0.008],
        0.003,
        1,
        [0.0; 3],
        COLOR_SILVER_METAL,
    );

    // Two angled white front jacket pocket welts
    let (py, phw, phd, pcz) = torso_ellipse_at(rig, 0.32);
    for side in [-1.0_f32, 1.0] {
        let p0 = [side * phw * 0.36, py - 0.024, pcz + phd * 0.92 + 0.010];
        let p1 = [side * phw * 0.62, py + 0.024, pcz + phd * 0.80 + 0.010];
        add_capsule_between(&mut set.matte, p0, p1, 0.008, 6, 2, JOGGER_WHITE);
    }

    // Crisp double white athletic stripes along the visible front-outer edge of both sleeves,
    // explicitly skinned via `skin_arm_vertex` so they track arm swing cleanly during Jog!
    let skel = set
        .skeleton()
        .copied()
        .unwrap_or_else(|| rig.to_skeleton_spec());
    let sleeve_radius = 0.053_f32;
    for (side, shoulder, elbow, hand) in [
        (
            1.0_f32,
            rig.left_shoulder_pos,
            rig.left_elbow_pos,
            rig.left_hand_pos,
        ),
        (
            -1.0_f32,
            rig.right_shoulder_pos,
            rig.right_elbow_pos,
            rig.right_hand_pos,
        ),
    ] {
        let is_left = side > 0.0;
        let arm_stripe_start = set.vertex_counts();
        let cuff = lerp3(elbow, hand, 0.74);
        let u_dir = normalize3(sub3(elbow, shoulder));
        let f_dir = normalize3(sub3(cuff, elbow));
        // Bias outward normal toward +Z front so both parallel stripes read clearly from front view.
        let hint = [side * 0.70, 0.42, 0.58];
        let (u_out, u_side) = ortho_basis_with_hint(u_dir, hint);
        let (f_out, f_side) = ortho_basis_with_hint(f_dir, hint);

        for twin in [-1.0_f32, 1.0] {
            let offset_twin = 0.013 * twin;
            let p0 = add3(
                shoulder,
                add3(mul3(u_out, sleeve_radius), mul3(u_side, offset_twin)),
            );
            let p1 = add3(
                elbow,
                add3(mul3(u_out, sleeve_radius), mul3(u_side, offset_twin)),
            );
            let p2 = add3(
                cuff,
                add3(mul3(f_out, sleeve_radius * 0.92), mul3(f_side, offset_twin)),
            );
            add_tube_path(
                &mut set.matte,
                &[p0, p1, p2],
                0.0080,
                6,
                false,
                true,
                JOGGER_WHITE,
            );
        }
        set.skin_since(arm_stripe_start, |p| skin_arm_vertex(p, &skel, is_left));
    }

    // Second parallel white athletic stripe anchored directly to `rig` standing leg segments and
    // skinned cleanly via `skin_leg_vertex` so both stripes bend seamlessly along his legs!
    for (side, hip, knee, ankle) in [
        (1.0_f32, rig.left_hip_pos, rig.left_knee_pos, rig.left_ankle_pos),
        (
            -1.0_f32,
            rig.right_hip_pos,
            rig.right_knee_pos,
            rig.right_ankle_pos,
        ),
    ] {
        let is_left = side > 0.0;
        let leg_stripe_start = set.vertex_counts();
        let p0 = [hip[0] + side * 0.056, hip[1] - 0.022, hip[2] + 0.032];
        let p1 = [knee[0] + side * 0.050, knee[1], knee[2] + 0.028];
        let p2 = [ankle[0] + side * 0.044, ankle[1] + 0.022, ankle[2] + 0.022];
        add_tube_path(
            &mut set.matte,
            &[p0, p1, p2],
            0.0085,
            6,
            false,
            true,
            JOGGER_WHITE,
        );
        set.skin_since(leg_stripe_start, |p| skin_leg_vertex(p, &skel, is_left));
    }

    // Vivid coral-pink & sunshine-yellow athletic accents aligned with standing sneakers (rigid ShinL/R).
    let foot_configs: [(f32, [f32; 3], f32, f32, PersonBone); 2] = [
        (1.0_f32, rig.left_foot_pos, 0.0, 0.10, PersonBone::ShinL),
        (-1.0_f32, rig.right_foot_pos, 0.0, -0.10, PersonBone::ShinR),
    ];
    for (side, foot, pitch, yaw, shin_bone) in foot_configs {
        let rot = [pitch, yaw, 0.0];
        set.with_bone(shin_bone, |set| {
            // Bright coral racing stripe on BOTH outer & front-side midsole so it pops from front view
            add_rounded_box(
                &mut set.matte,
                [foot[0] + side * 0.055, foot[1] + 0.044, foot[2] + 0.004],
                [0.018, 0.028, 0.115],
                0.006,
                1,
                rot,
                JOGGER_CORAL,
            );
            add_rounded_box(
                &mut set.matte,
                [foot[0], foot[1] + 0.034, foot[2] + 0.088],
                [0.092, 0.020, 0.034],
                0.006,
                1,
                rot,
                JOGGER_CORAL,
            );
            // Coral heel bumper + bright sunny-yellow tongue & lace accent
            add_sphere(
                &mut set.matte,
                [foot[0], foot[1] + 0.056, foot[2] - 0.078],
                [0.050, 0.034, 0.034],
                10,
                6,
                rot,
                JOGGER_CORAL,
            );
            add_sphere(
                &mut set.matte,
                [foot[0], foot[1] + 0.090, foot[2] + 0.016],
                [0.034, 0.022, 0.028],
                8,
                5,
                rot,
                JOGGER_YELLOW,
            );
            add_rounded_box(
                &mut set.matte,
                [foot[0], foot[1] + 0.064, foot[2] + 0.062],
                [0.062, 0.016, 0.026],
                0.005,
                1,
                rot,
                JOGGER_YELLOW,
            );
        });
    }
}

// ---------------------------------------------------------------------------
// 6. Striped-Shirt Kid (Bottom-Right)
// ---------------------------------------------------------------------------

/// Build the Striped-Shirt Kid character (Sheet 1, Bottom-Right), grounded at `Y = 0.0`.
pub fn build_striped_kid() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Kid,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: KID_TEE_CREAM,
        pants_color: KID_SHORTS_DENIM,
        pants_accent_color: None,
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: KID_SNEAKER_ORANGE,
        shoe_accent_color: COLOR_WHITE_SOLE,
        socks_color: Some(KID_SOCK_WHITE),
        // Left arm (+X / viewer right) happily outstretched downward-sideways.
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.08,
            shoulder_abduct_rad: 0.46,
            elbow_bend_rad: 0.14,
            forearm_inward_rad: 0.0,
            sleeve: SleeveLength::Short,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        // Right arm (-X / viewer left) raised high in canonical upright joyful wave!
        right_arm: ArmPoseSpec::waving(SleeveLength::Short),
        face: FaceSpec {
            eyes: EyeStyle::SquintHappy,
            mouth: MouthStyle::OpenLaugh,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: KID_HAIR_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::MessyKidTufts, KID_HAIR_BROWN);
    add_striped_torso_bands(
        &mut set,
        &rig,
        &[
            KID_TEE_TANGERINE,
            KID_TEE_TANGERINE,
            KID_TEE_TANGERINE,
            KID_TEE_TANGERINE,
        ],
    );
    add_kid_tee_accents(&mut set, &rig);
    add_kid_extra_wide_laugh_boost(&mut set, &rig);

    set.ground_to_zero();
    set
}

fn add_kid_extra_wide_laugh_boost(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let r = rig.head_radius;
    let mouth_ny = -0.34_f32;
    // Extra-wide beaming kid open-laugh cavity + bright curved upper teeth bar + rosy tongue
    let (cav_p, n) = head_surface_point(rig, 0.0, mouth_ny - 0.015, -r * 0.014);
    add_sphere(
        &mut set.matte,
        cav_p,
        [r * 0.265, r * 0.160, r * 0.070],
        16,
        8,
        [0.0; 3],
        COLOR_MOUTH_DARK,
    );
    let mut teeth_pts = Vec::with_capacity(7);
    for k in 0..=6 {
        let t = (k as f32 / 6.0) * 2.0 - 1.0;
        let tx = t * 0.215;
        let ty = mouth_ny + 0.056 - 0.012 * t * t;
        let (tp, _) = head_surface_point(rig, tx, ty, r * 0.036);
        teeth_pts.push(tp);
    }
    add_tube_path(
        &mut set.glossy,
        &teeth_pts,
        r * 0.032,
        7,
        false,
        true,
        COLOR_TEETH_WHITE,
    );
    let tongue_p = add3(cav_p, add3(mul3(n, r * 0.042), [0.0, -r * 0.072, 0.0]));
    add_sphere(
        &mut set.matte,
        tongue_p,
        [r * 0.140, r * 0.072, r * 0.052],
        12,
        6,
        [0.0; 3],
        COLOR_TONGUE_PINK,
    );
}

fn add_plump_mustache_boost(set: &mut PersonMeshSet, rig: &CharacterRig, color: [f32; 4]) {
    let r = rig.head_radius;
    let hi = shade_color(color, 1.08);
    // Lush full two-lobed cheerful mustache sitting snugly under the button nose
    for side in [-1.0_f32, 1.0] {
        let (p0, _) = head_surface_point(rig, side * 0.04, -0.20, r * 0.062);
        let (p1, _) = head_surface_point(rig, side * 0.17, -0.21, r * 0.070);
        let (p2, _) = head_surface_point(rig, side * 0.30, -0.26, r * 0.054);
        add_variable_tube_path(
            &mut set.matte,
            &[
                (p0, r * 0.088, color),
                (p1, r * 0.098, hi),
                (p2, r * 0.054, color),
            ],
            9,
            true,
        );
    }
}

fn add_kid_tee_accents(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Crisp crew-neck rib collar
    add_torus(
        &mut set.matte,
        [0.0, rig.neck_pos[1] + 0.005, 0.0],
        0.068,
        0.014,
        18,
        6,
        [0.10, 0.0, 0.0],
        KID_TEE_CREAM,
    );
    // Matching tangerine stripe wrapping each short sleeve
    for (shoulder, elbow) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos),
        (rig.right_shoulder_pos, rig.right_elbow_pos),
    ] {
        let p0 = lerp3(shoulder, elbow, 0.34);
        let p1 = lerp3(shoulder, elbow, 0.58);
        add_cylinder_between(&mut set.matte, p0, p1, 0.051, 12, true, KID_TEE_TANGERINE);
    }
}

// ---------------------------------------------------------------------------
// Small pure-Rust vector math helpers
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
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    add3(a, mul3(sub3(b, a), t))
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

/// Build an orthonormal pair `(u, v)` perpendicular to unit `axis`.
fn ortho_basis(axis: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let hint = if axis[1].abs() < 0.85 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    ortho_basis_with_hint(axis, hint)
}

/// Build an orthonormal pair `(u, v)` perpendicular to unit `axis` with `u` aligned toward `hint`.
fn ortho_basis_with_hint(axis: [f32; 3], hint: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let a = normalize3(axis);
    let proj = sub3(hint, mul3(a, dot3(hint, a)));
    let u = if dot3(proj, proj) > 1e-6 {
        normalize3(proj)
    } else {
        let fallback = if a[0].abs() < 0.85 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        normalize3(cross3(fallback, a))
    };
    let v = normalize3(cross3(a, u));
    (u, v)
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (winding, unit normals, grounding, heights, handedness)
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
            "{label}: normals mismatch"
        );
        assert_eq!(buf.positions.len(), buf.uvs.len(), "{label}: uvs mismatch");
        assert_eq!(
            buf.positions.len(),
            buf.colors.len(),
            "{label}: colors mismatch"
        );
        assert_eq!(
            buf.indices.len() % 3,
            0,
            "{label}: indices not multiple of 3"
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
                "{label}: out-of-bounds index {tri:?}"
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
    ) {
        let names = ["matte", "glossy", "metal", "glass"];
        let mut non_empty = 0usize;
        for (buf, ch) in set.buffers().iter().zip(names) {
            if !buf.is_empty() {
                non_empty += 1;
                assert_valid_mesh_buffer(buf, &format!("{label}.{ch}"));
            }
        }
        assert!(non_empty >= 2, "{label}: expected matte + detail channels");

        let (bmin, bmax) = set.aabb().expect("character must have non-empty AABB");
        assert!(
            bmin[1].abs() < 1e-5,
            "{label}: expected grounded min_y == 0.0, got {}",
            bmin[1]
        );
        let height_m = bmax[1] - bmin[1];
        assert!(
            height_m >= min_height_m && height_m <= max_height_m,
            "{label}: height {height_m:.3}m outside expected [{min_height_m}, {max_height_m}]"
        );
    }

    #[test]
    fn all_sheet1_characters_are_valid_grounded_and_correctly_sized() {
        let cases: [(&str, fn() -> PersonMeshSet, f32, f32); 6] = [
            ("orchard_farmer", build_orchard_farmer, 1.38, 1.72),
            ("park_ranger", build_park_ranger, 1.40, 1.74),
            ("garden_grandma", build_garden_grandma, 1.30, 1.62),
            ("bbq_dad", build_bbq_dad, 1.32, 1.62),
            ("teal_jogger", build_teal_jogger, 1.32, 1.64),
            ("striped_kid", build_striped_kid, 1.08, 1.34),
        ];

        for (name, builder, min_h, max_h) in cases {
            let set = builder();
            assert_valid_character(&set, name, min_h, max_h);
        }
    }

    #[test]
    fn sheet1_props_and_handedness_match_reference_silhouette() {
        // Orchard Farmer: glossy apples sit on char LEFT (+X / viewer right) in the basket.
        let farmer = build_orchard_farmer();
        let (_, glossy_max) = farmer.glossy.aabb().expect("farmer glossy apples + eyes");
        assert!(
            glossy_max[0] > 0.25,
            "expected apple basket glossy apples on +X (char LEFT), got max_x={}",
            glossy_max[0]
        );
        assert!(!farmer.metal.is_empty(), "expected brass overall buttons");

        // Park Ranger: gold chest badge + belt buckle on metal channel and wide shoulder-framing pack.
        let ranger = build_park_ranger();
        assert!(
            !ranger.metal.is_empty(),
            "expected ranger gold badge & buckle"
        );
        let (rmin, rmax) = ranger.aabb().expect("ranger aabb");
        assert!(
            rmin[0] < -0.26 && rmax[0] > 0.26,
            "expected wide ranger pack/bedroll framing shoulders, got [{}, {}]",
            rmin[0],
            rmax[0]
        );

        // Garden Grandma: watering can extends on char RIGHT (-X / viewer left) while waving on +X.
        let grandma = build_garden_grandma();
        let (gmin, gmax) = grandma.aabb().expect("grandma aabb");
        assert!(
            gmin[0] < -0.35 && gmax[0] > 0.32,
            "expected watering can on -X and wave on +X, got [{}, {}]",
            gmin[0],
            gmax[0]
        );
        assert!(!grandma.metal.is_empty(), "expected pearl stud earrings");

        // BBQ Dad: gleaming silver metal tongs raised on char LEFT (+X / viewer right).
        let bbq = build_bbq_dad();
        let (_, metal_max) = bbq.metal.aabb().expect("bbq metal tongs");
        assert!(
            metal_max[0] > 0.30 && metal_max[1] > 0.92,
            "expected enlarged raised BBQ tongs on +X, got max={metal_max:?}"
        );

        // Teal Jogger: metal zipper pull + energetic stride depth in Z.
        let jogger = build_teal_jogger();
        assert!(!jogger.metal.is_empty(), "expected metallic zipper pull");
        let (jmin, jmax) = jogger.aabb().expect("jogger aabb");
        assert!(
            (jmax[2] - jmin[2]) > 0.45,
            "expected jogging stride depth in Z, got span={}",
            jmax[2] - jmin[2]
        );

        // Striped Kid: waving right arm (-X / viewer left) reaches cleanly out on -X.
        let kid = build_striped_kid();
        let (kmin, _) = kid.aabb().expect("kid aabb");
        assert!(
            kmin[0] < -0.25,
            "expected waving right arm extending on -X, got min_x={}",
            kmin[0]
        );
    }
}
