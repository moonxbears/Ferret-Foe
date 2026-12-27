//! Pure-Rust, Godot-free stylized 3D character builders for Reference Sheet 2
//! (Professions & City Roles):
//!
//! 1. [`build_police_officer`] — Stocky smiling officer waving with a pink sprinkled donut.
//! 2. [`build_chef`] — Joyful mustachioed chef in pleated toque holding a slotted wooden spatula.
//! 3. [`build_construction_worker`] — Hard-hat builder in safety vest cradling blueprints & thumbs-up.
//! 4. [`build_office_commuter`] — Brisk walking commuter in coral blazer with briefcase & coffee cup.
//! 5. [`build_beret_artist`] — Teal beret & knit-sweater artist with paint palette & red-tipped brush.
//! 6. [`build_camera_tourist`] — Straw-hat tourist in Hawaiian shirt flashing peace sign with retro camera.
//!
//! # Coordinate & Winding Convention
//! - `+Y` up (`Y = 0.0` grounded shoe bottom via `set.ground_to_zero()`), `+Z` forward (face),
//!   `+X` character LEFT (viewer right), `-X` character RIGHT (viewer left).
//! - All distances in meters (`_M`), angles in radians (`_RAD`), colors in perceptual sRGB.
//! - Front faces follow Godot clockwise (CW) winding via the canonical `people::primitives` kit.

use crate::physics::people::primitives::*;
use crate::world::mesh_batch::transform_point_yxz;
use std::f32::consts::{FRAC_PI_2, TAU};

// ---------------------------------------------------------------------------
// Sheet 2 shared palette & dimension constants
// ---------------------------------------------------------------------------

const COLOR_HAIR_DARK_BROWN: [f32; 4] = [0.30, 0.18, 0.11, 1.0];
const COLOR_HAIR_ESPRESSO: [f32; 4] = [0.24, 0.14, 0.09, 1.0];
const COLOR_HAIR_CHESTNUT: [f32; 4] = [0.40, 0.25, 0.15, 1.0];

const COLOR_POLICE_NAVY: [f32; 4] = [0.20, 0.30, 0.48, 1.0];
const COLOR_POLICE_NAVY_DARK: [f32; 4] = [0.16, 0.24, 0.40, 1.0];
const COLOR_VISOR_BLACK: [f32; 4] = [0.11, 0.12, 0.15, 1.0];
const COLOR_BELT_BLACK: [f32; 4] = [0.16, 0.16, 0.19, 1.0];
const COLOR_BOOT_BLACK: [f32; 4] = [0.17, 0.18, 0.20, 1.0];
const COLOR_DONUT_DOUGH: [f32; 4] = [0.87, 0.64, 0.37, 1.0];
const COLOR_DONUT_ICING: [f32; 4] = [0.97, 0.56, 0.70, 1.0];

const COLOR_CHEF_WHITE: [f32; 4] = [0.97, 0.96, 0.93, 1.0];
const COLOR_CHEF_STRIPE: [f32; 4] = [0.82, 0.81, 0.78, 1.0];
const COLOR_CHEF_RED: [f32; 4] = [0.88, 0.18, 0.16, 1.0];
const COLOR_CHEF_TROUSERS: [f32; 4] = [0.36, 0.23, 0.15, 1.0];
const COLOR_LOAFER_BROWN: [f32; 4] = [0.45, 0.28, 0.17, 1.0];
const COLOR_SPATULA_WOOD: [f32; 4] = [0.76, 0.52, 0.30, 1.0];

const COLOR_HARD_HAT_YELLOW: [f32; 4] = [0.99, 0.78, 0.10, 1.0];
const COLOR_FLANNEL_RUST: [f32; 4] = [0.78, 0.40, 0.20, 1.0];
const COLOR_FLANNEL_CHECK: [f32; 4] = [0.32, 0.13, 0.08, 1.0];
const COLOR_FLANNEL_GOLD: [f32; 4] = [0.92, 0.64, 0.26, 1.0];
const COLOR_SAFETY_ORANGE: [f32; 4] = [0.96, 0.46, 0.12, 1.0];
const COLOR_REFLECTIVE_YELLOW: [f32; 4] = [0.96, 0.94, 0.26, 1.0];
const COLOR_DENIM_BLUE: [f32; 4] = [0.26, 0.40, 0.56, 1.0];
const COLOR_DENIM_CUFF: [f32; 4] = [0.36, 0.50, 0.64, 1.0];
const COLOR_TAN_BOOT: [f32; 4] = [0.72, 0.50, 0.27, 1.0];
const COLOR_BLUEPRINT_PAPER: [f32; 4] = [0.96, 0.94, 0.89, 1.0];
const COLOR_BLUEPRINT_CORE: [f32; 4] = [0.42, 0.47, 0.52, 1.0];

const COLOR_BLAZER_CORAL: [f32; 4] = [0.90, 0.60, 0.53, 1.0];
const COLOR_SHIRT_CREAM: [f32; 4] = [0.96, 0.89, 0.81, 1.0];
const COLOR_KHAKI_SLACKS: [f32; 4] = [0.74, 0.66, 0.54, 1.0];
const COLOR_TORTOISESHELL: [f32; 4] = [0.36, 0.21, 0.12, 1.0];
const COLOR_BRIEFCASE_TAN: [f32; 4] = [0.70, 0.43, 0.20, 1.0];
const COLOR_COFFEE_CUP: [f32; 4] = [0.95, 0.92, 0.86, 1.0];
const COLOR_COFFEE_SLEEVE: [f32; 4] = [0.48, 0.31, 0.18, 1.0];

const COLOR_BERET_TEAL: [f32; 4] = [0.18, 0.42, 0.46, 1.0];
const COLOR_SWEATER_TEAL: [f32; 4] = [0.16, 0.48, 0.52, 1.0];
const COLOR_SCARF_MUSTARD: [f32; 4] = [0.92, 0.68, 0.18, 1.0];
const COLOR_SCARF_STRIPE: [f32; 4] = [0.76, 0.54, 0.13, 1.0];
const COLOR_CORDUROY_BROWN: [f32; 4] = [0.54, 0.36, 0.22, 1.0];
const COLOR_PALETTE_WOOD: [f32; 4] = [0.80, 0.58, 0.36, 1.0];
const COLOR_BRUSH_HANDLE: [f32; 4] = [0.56, 0.35, 0.19, 1.0];
const COLOR_PAINT_RED: [f32; 4] = [0.90, 0.22, 0.20, 1.0];
const COLOR_PAINT_YELLOW: [f32; 4] = [0.98, 0.82, 0.16, 1.0];
const COLOR_PAINT_GREEN: [f32; 4] = [0.24, 0.72, 0.34, 1.0];
const COLOR_PAINT_BLUE: [f32; 4] = [0.22, 0.54, 0.88, 1.0];
const COLOR_PAINT_PURPLE: [f32; 4] = [0.58, 0.30, 0.76, 1.0];

const COLOR_STRAW_TAN: [f32; 4] = [0.91, 0.80, 0.58, 1.0];
const COLOR_STRAW_BAND: [f32; 4] = [0.58, 0.42, 0.28, 1.0];
const COLOR_ALOHA_CREAM: [f32; 4] = [0.96, 0.89, 0.62, 1.0];
const COLOR_ALOHA_CORAL: [f32; 4] = [0.94, 0.36, 0.24, 1.0];
const COLOR_ALOHA_LEAF: [f32; 4] = [0.14, 0.52, 0.42, 1.0];
const COLOR_KHAKI_SHORTS: [f32; 4] = [0.76, 0.66, 0.50, 1.0];
const COLOR_SANDAL_TAN: [f32; 4] = [0.64, 0.44, 0.28, 1.0];
const COLOR_CAMERA_BODY: [f32; 4] = [0.24, 0.25, 0.28, 1.0];
const COLOR_CAMERA_LENS: [f32; 4] = [0.12, 0.17, 0.24, 1.0];
const COLOR_CAMERA_STRAP: [f32; 4] = [0.22, 0.18, 0.16, 1.0];

const DONUT_MAJOR_R_M: f32 = 0.062;
const DONUT_MINOR_R_M: f32 = 0.032;
const BLUEPRINT_RADIUS_M: f32 = 0.038;
const BLUEPRINT_LEN_M: f32 = 0.450;

// ---------------------------------------------------------------------------
// 1. Police Officer (Top-Left)
// ---------------------------------------------------------------------------

/// Build the Sheet 2 Top-Left **Police Officer** (`StockyAdult`), waving with his left arm
/// (`+X`) and gripping a plump pink-frosted sprinkled donut in front of his chest (`-X`).
pub fn build_police_officer() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::StockyAdult,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: COLOR_POLICE_NAVY,
        pants_color: COLOR_POLICE_NAVY_DARK,
        pants_style: PantsStyle::Slacks,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::WorkBoot,
        shoe_color: COLOR_BOOT_BLACK,
        shoe_accent_color: [0.22, 0.23, 0.26, 1.0],
        socks_color: None,
        left_arm: ArmPoseSpec::waving(SleeveLength::Short),
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.44,
            shoulder_abduct_rad: 0.16,
            elbow_bend_rad: 1.32,
            forearm_inward_rad: 0.64,
            sleeve: SleeveLength::Short,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_HAIR_DARK_BROWN,
            ..FaceSpec::default()
        },
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::ShortUnderHat,
        COLOR_HAIR_DARK_BROWN,
    );
    add_hat(
        &mut set,
        &rig,
        HatStyle::PolicePeakedCap {
            cap_color: COLOR_POLICE_NAVY,
            visor_color: COLOR_VISOR_BLACK,
            badge_color: COLOR_GOLD_METAL,
        },
    );
    add_police_uniform_details(&mut set, &rig);
    set.with_bone(PersonBone::ForearmR, |set| {
        add_sprinkled_donut(set, rig.right_hand_pos);
    });

    set.ground_to_zero();
    set
}

fn add_police_uniform_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Crisp uniform collar, front button placket, and utility belt with pouches
    add_collar(set, rig, COLOR_POLICE_NAVY);
    add_belt_and_pouches(set, rig, COLOR_BELT_BLACK, COLOR_SILVER_METAL, true);

    // Subtle cap chinstrap buttons on either side of the peaked cap band
    let c = rig.head_center;
    let r = rig.head_radius;
    for side in [-1.0_f32, 1.0] {
        add_sphere(
            &mut set.metal,
            [c[0] + side * r * 1.00, c[1] + r * 0.62, c[2] + r * 0.28],
            [0.012; 3],
            8,
            5,
            [0.0; 3],
            COLOR_GOLD_METAL,
        );
    }

    // Center shirt placket seam and 3 shiny brass uniform buttons
    let (y_bot, _, hd_b, cz_b) = torso_ellipse_at(rig, 0.28);
    let (y_top, _, hd_t, cz_t) = torso_ellipse_at(rig, 0.86);
    add_capsule_between(
        &mut set.matte,
        [0.0, y_bot, cz_b + hd_b + 0.008],
        [0.0, y_top, cz_t + hd_t + 0.008],
        0.010,
        6,
        2,
        shade_color(COLOR_POLICE_NAVY, 0.88),
    );
    for &fy in &[0.38_f32, 0.56, 0.74] {
        let (by, _, bhd, bcz) = torso_ellipse_at(rig, fy);
        add_sphere(
            &mut set.metal,
            [0.0, by, bcz + bhd + 0.015],
            [0.010, 0.010, 0.006],
            8,
            5,
            [0.0; 3],
            COLOR_GOLD_METAL,
        );
    }

    // Twin buttoned chest pockets + shoulder epaulettes + sleeve patches
    let (py, phw, phd, pcz) = torso_ellipse_at(rig, 0.64);
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [side * phw * 0.46, py, pcz + phd * 0.90 + 0.010],
            [0.072, 0.068, 0.016],
            0.006,
            1,
            [0.0, side * 0.30, 0.0],
            shade_color(COLOR_POLICE_NAVY, 0.90),
        );
        // Gold pocket flap button
        add_sphere(
            &mut set.metal,
            [side * phw * 0.46, py + 0.016, pcz + phd * 0.90 + 0.020],
            [0.008; 3],
            6,
            4,
            [0.0; 3],
            COLOR_GOLD_METAL,
        );
    }

    // Shiny gold shield chest badge on character's left chest (+X / viewer right)
    let (badge_y, bhw, bhd, bcz) = torso_ellipse_at(rig, 0.75);
    let badge_pos = [bhw * 0.46, badge_y, bcz + bhd * 0.90 + 0.018];
    add_rounded_box(
        &mut set.metal,
        badge_pos,
        [0.050, 0.058, 0.014],
        0.009,
        2,
        [0.0, 0.30, 0.0],
        COLOR_GOLD_METAL,
    );
    add_sphere(
        &mut set.metal,
        [badge_pos[0] + 0.004, badge_pos[1], badge_pos[2] + 0.007],
        [0.016, 0.016, 0.008],
        8,
        5,
        [0.0; 3],
        shade_color(COLOR_GOLD_METAL, 1.08),
    );

    // Shoulder sleeve patches projected cleanly onto the outer sleeve normal of each arm
    for (sh, el, side) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos, 1.0_f32),
        (rig.right_shoulder_pos, rig.right_elbow_pos, -1.0_f32),
    ] {
        let mid = lerp3(sh, el, 0.34);
        let arm_dir = normalize3(sub3(el, sh));
        let hint = [side * 0.85, 0.35, 0.40];
        let proj = dot3(hint, arm_dir);
        let patch_n = normalize3([
            hint[0] - arm_dir[0] * proj,
            hint[1] - arm_dir[1] * proj,
            hint[2] - arm_dir[2] * proj,
        ]);
        let patch_pos = [
            mid[0] + patch_n[0] * 0.067,
            mid[1] + patch_n[1] * 0.067,
            mid[2] + patch_n[2] * 0.067,
        ];
        add_sphere(
            &mut set.matte,
            patch_pos,
            [0.020, 0.024, 0.020],
            10,
            6,
            [0.0; 3],
            COLOR_POLICE_NAVY_DARK,
        );
        add_sphere(
            &mut set.metal,
            [
                patch_pos[0] + patch_n[0] * 0.015,
                patch_pos[1] + patch_n[1] * 0.015,
                patch_pos[2] + patch_n[2] * 0.015,
            ],
            [0.010, 0.012, 0.010],
            8,
            5,
            [0.0; 3],
            COLOR_GOLD_METAL,
        );
    }

    // Glossy black duty holster on right hip (-X)
    let (wy, whw, whd, wcz) = torso_ellipse_at(rig, 0.16);
    add_rounded_box(
        &mut set.glossy,
        [-(whw + 0.032), wy - 0.032, wcz + whd * 0.05],
        [0.048, 0.105, 0.068],
        0.014,
        2,
        [0.0, 0.0, 0.12],
        COLOR_VISOR_BLACK,
    );
}

fn add_sprinkled_donut(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    let center = [
        hand_pos[0] + 0.026,
        hand_pos[1] + 0.044,
        hand_pos[2] + 0.030,
    ];
    let rot = [FRAC_PI_2 - 0.10, -0.10, 0.0];

    // Plump golden-fried dough ring
    add_torus(
        &mut set.matte,
        center,
        DONUT_MAJOR_R_M,
        DONUT_MINOR_R_M,
        22,
        10,
        rot,
        COLOR_DONUT_DOUGH,
    );

    // Glossy pastel-pink strawberry icing hugging the front (+local Y) face of the donut
    let icing_center = transform_point_yxz(center, rot, [0.0, 0.009, 0.0]);
    add_torus(
        &mut set.glossy,
        icing_center,
        DONUT_MAJOR_R_M,
        DONUT_MINOR_R_M * 0.84,
        22,
        10,
        rot,
        COLOR_DONUT_ICING,
    );

    // Soft scalloped icing drips around outer rim
    for i in 0..8 {
        let a = (i as f32 / 8.0) * TAU + 0.20;
        let (sa, ca) = a.sin_cos();
        let drip_r = DONUT_MAJOR_R_M + DONUT_MINOR_R_M * 0.56;
        let p = transform_point_yxz(center, rot, [ca * drip_r, 0.003, sa * drip_r]);
        add_sphere(
            &mut set.glossy,
            p,
            [0.013, 0.012, 0.013],
            8,
            5,
            rot,
            COLOR_DONUT_ICING,
        );
    }

    // 14 cheerful rainbow sprinkles scattered on the glossy pink icing
    let sprinkle_palette: [[f32; 4]; 5] = [
        COLOR_TEETH_WHITE,
        COLOR_PAINT_YELLOW,
        [0.42, 0.78, 0.96, 1.0],
        [0.44, 0.86, 0.58, 1.0],
        [0.96, 0.36, 0.36, 1.0],
    ];
    for i in 0..14 {
        let a = (i as f32 / 14.0) * TAU + 0.14;
        let radial_jitter = if i % 2 == 0 { 0.009 } else { -0.008 };
        let r = DONUT_MAJOR_R_M + radial_jitter;
        let (sa, ca) = a.sin_cos();
        let p = transform_point_yxz(center, rot, [ca * r, DONUT_MINOR_R_M * 0.95, sa * r]);
        let s_rot = [rot[0], rot[1] + a * 0.7, (i as f32) * 0.55];
        add_capsule(
            &mut set.glossy,
            p,
            0.0048,
            0.013,
            6,
            2,
            s_rot,
            sprinkle_palette[i % sprinkle_palette.len()],
        );
    }
}

// ---------------------------------------------------------------------------
// 2. Chef (Top-Center)
// ---------------------------------------------------------------------------

/// Build the Sheet 2 Top-Center **Chef** (`StockyAdult`), sporting a thick curled mustache,
/// tall pleated white toque, red knotted neckerchief, crisp apron, welcoming right arm (`-X`),
/// and raised left hand (`+X`) holding a wooden slotted spatula.
pub fn build_chef() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::StockyAdult,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: COLOR_CHEF_WHITE,
        pants_color: COLOR_CHEF_TROUSERS,
        pants_style: PantsStyle::Slacks,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Loafer,
        shoe_color: COLOR_LOAFER_BROWN,
        shoe_accent_color: COLOR_DARK_SOLE,
        socks_color: None,
        left_arm: ArmPoseSpec::holding_high(SleeveLength::ThreeQuarter),
        right_arm: ArmPoseSpec::palm_out(SleeveLength::ThreeQuarter),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            mustache: MustacheStyle::Handlebar,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_HAIR_ESPRESSO,
            mustache_color: COLOR_HAIR_ESPRESSO,
            ..FaceSpec::default()
        },
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::ShortUnderHat,
        COLOR_HAIR_ESPRESSO,
    );
    add_hat(
        &mut set,
        &rig,
        HatStyle::ChefToque {
            color: COLOR_CHEF_WHITE,
        },
    );
    add_chef_outfit_details(&mut set, &rig);
    set.with_bone(PersonBone::ForearmL, |set| {
        add_wooden_spatula(set, rig.left_hand_pos);
    });

    set.ground_to_zero();
    set
}

fn add_chef_outfit_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Crisp white wraparound apron skirt covering lower hips cleanly (zero brown hip bulge)
    let wrap_segs = 22usize;
    let wrap_levels: [f32; 4] = [-0.08, 0.04, 0.20, 0.36];
    let mut wrap_rings = Vec::with_capacity(wrap_levels.len());
    for fy in wrap_levels {
        let clamped = fy.clamp(0.0, 1.0);
        let (y_base, hw, hd, cz) = torso_ellipse_at(rig, clamped);
        let y = if fy < 0.0 {
            y_base + fy * rig.torso_height
        } else {
            y_base
        };
        let mut ring = Vec::with_capacity(wrap_segs);
        for i in 0..wrap_segs {
            let a = (i as f32 / wrap_segs as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            ring.push([ca * (hw + 0.017), y, cz + sa * (hd + 0.017)]);
        }
        wrap_rings.push(ring);
    }
    let wrap_refs: Vec<&[[f32; 3]]> = wrap_rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &wrap_refs, true, COLOR_CHEF_WHITE);

    // Front bib apron & pocket, followed by prominent knotted bright-red neckerchief on top
    add_apron(
        set,
        rig,
        COLOR_CHEF_WHITE,
        shade_color(COLOR_CHEF_WHITE, 0.94),
    );
    add_neckerchief(set, rig, COLOR_CHEF_RED);
    add_chef_red_neckerchief_bow(set, rig);

    // Subtle vertical pinstripe bars on upper shoulders/chest peeking beside the apron
    let (y0, hw0, hd0, cz0) = torso_ellipse_at(rig, 0.44);
    let (y1, hw1, hd1, cz1) = torso_ellipse_at(rig, 0.88);
    for side in [-1.0_f32, 1.0] {
        for &frac in &[0.62_f32, 0.80] {
            let x0 = side * hw0 * frac;
            let x1 = side * hw1 * frac;
            let z0 = cz0 + hd0 * (1.0 - frac * frac * 0.55).sqrt() + 0.008;
            let z1 = cz1 + hd1 * (1.0 - frac * frac * 0.55).sqrt() + 0.008;
            add_capsule_between(
                &mut set.matte,
                [x0, y0, z0],
                [x1, y1, z1],
                0.006,
                6,
                2,
                COLOR_CHEF_STRIPE,
            );
        }
    }

    // Subtle grey stripe bands & rolled cuffs on 3/4 chef sleeves
    for (sh, el, hand) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos, rig.left_hand_pos),
        (
            rig.right_shoulder_pos,
            rig.right_elbow_pos,
            rig.right_hand_pos,
        ),
    ] {
        let mid_a = lerp3(sh, el, 0.42);
        let mid_b = lerp3(sh, el, 0.50);
        add_cylinder_between(
            &mut set.matte,
            mid_a,
            mid_b,
            0.069,
            12,
            true,
            COLOR_CHEF_STRIPE,
        );
        let cuff_a = lerp3(el, hand, 0.28);
        let cuff_b = lerp3(el, hand, 0.38);
        add_cylinder_between(
            &mut set.matte,
            cuff_a,
            cuff_b,
            0.068,
            12,
            true,
            shade_color(COLOR_CHEF_WHITE, 0.94),
        );
    }

    // Double-breasted white chef jacket buttons along upper chest
    for &fy in &[0.60_f32, 0.72] {
        let (by, bhw, bhd, bcz) = torso_ellipse_at(rig, fy);
        for side in [-1.0_f32, 1.0] {
            add_sphere(
                &mut set.glossy,
                [side * bhw * 0.34, by, bcz + bhd + 0.022],
                [0.011, 0.011, 0.007],
                8,
                5,
                [0.0; 3],
                COLOR_CHEF_WHITE,
            );
        }
    }
}

fn add_chef_red_neckerchief_bow(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let (y_top, hw_top, hd_top, cz_top) = torso_ellipse_at(rig, 0.92);
    let (y_mid, _, hd_mid, cz_mid) = torso_ellipse_at(rig, 0.74);
    let red_shade = shade_color(COLOR_CHEF_RED, 0.84);
    let knot_pos = [0.0, y_top - 0.028, cz_top + hd_top + 0.044];

    // Draped red collar scarf wrapping from neck sides forward into the prominent front knot
    for side in [-1.0_f32, 1.0] {
        let p_neck = [side * hw_top * 0.62, rig.neck_pos[1] - 0.004, 0.020];
        let p_clav = [
            side * hw_top * 0.56,
            y_top - 0.010,
            cz_top + hd_top * 0.78 + 0.026,
        ];
        let p_knot = [side * 0.018, knot_pos[1] + 0.004, knot_pos[2] - 0.004];
        add_variable_tube_path(
            &mut set.matte,
            &[
                (p_neck, 0.026, red_shade),
                (p_clav, 0.030, COLOR_CHEF_RED),
                (p_knot, 0.026, COLOR_CHEF_RED),
            ],
            10,
            true,
        );
    }

    // Plump sculpted central red neckerchief knot sitting proud of the white apron bib
    add_sphere(
        &mut set.matte,
        knot_pos,
        [0.042, 0.036, 0.032],
        12,
        7,
        [0.0; 3],
        red_shade,
    );

    // Twin jaunty flared pointed red scarf tails draping down across the upper chest
    for side in [-1.0_f32, 1.0] {
        let t0 = [side * 0.016, knot_pos[1] - 0.012, knot_pos[2] - 0.002];
        let t1 = [
            side * 0.056,
            (knot_pos[1] + y_mid) * 0.5 - 0.010,
            cz_mid + hd_mid + 0.036,
        ];
        let t2 = [side * 0.094, y_mid - 0.038, cz_mid + hd_mid + 0.032];
        add_variable_tube_path(
            &mut set.matte,
            &[
                (t0, 0.022, red_shade),
                (t1, 0.030, COLOR_CHEF_RED),
                (t2, 0.010, COLOR_CHEF_RED),
            ],
            10,
            true,
        );
    }
}

fn add_wooden_spatula(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    let origin = [hand_pos[0], hand_pos[1], hand_pos[2] + 0.012];
    let rot = [0.06, -0.10, -0.08];
    let wood_dark = shade_color(COLOR_SPATULA_WOOD, 0.82);

    // Tapered rounded wooden handle passing cleanly through the gripped fist
    let h_bot = transform_point_yxz(origin, rot, [0.0, -0.088, 0.0]);
    let h_mid = transform_point_yxz(origin, rot, [0.0, 0.020, 0.0]);
    let h_neck = transform_point_yxz(origin, rot, [0.0, 0.172, 0.0]);
    add_variable_tube_path(
        &mut set.matte,
        &[
            (h_bot, 0.018, wood_dark),
            (h_mid, 0.015, COLOR_SPATULA_WOOD),
            (h_neck, 0.012, COLOR_SPATULA_WOOD),
        ],
        10,
        true,
    );

    // Cute hanging hole dimple near the bottom end of the handle
    let hole_pos = transform_point_yxz(origin, rot, [0.0, -0.068, 0.015]);
    add_sphere(
        &mut set.matte,
        hole_pos,
        [0.006, 0.008, 0.005],
        8,
        5,
        rot,
        shade_color(COLOR_SPATULA_WOOD, 0.45),
    );

    // Flared lower throat connecting handle into the slotted paddle
    let throat_pos = transform_point_yxz(origin, rot, [0.0, 0.194, 0.0]);
    add_rounded_box(
        &mut set.matte,
        throat_pos,
        [0.102, 0.036, 0.016],
        0.006,
        2,
        rot,
        COLOR_SPATULA_WOOD,
    );

    // Solid rounded top lip of the spatula paddle
    let top_bar_pos = transform_point_yxz(origin, rot, [0.0, 0.324, 0.0]);
    add_rounded_box(
        &mut set.matte,
        top_bar_pos,
        [0.114, 0.024, 0.014],
        0.006,
        2,
        rot,
        COLOR_SPATULA_WOOD,
    );

    // Four parallel vertical wooden slats forming 3 true open cutouts in the spatula head
    let slat_xs: [f32; 4] = [-0.047, -0.016, 0.016, 0.047];
    for &sx in &slat_xs {
        let slat_pos = transform_point_yxz(origin, rot, [sx, 0.260, 0.0]);
        add_rounded_box(
            &mut set.matte,
            slat_pos,
            [0.017, 0.122, 0.014],
            0.004,
            1,
            rot,
            COLOR_SPATULA_WOOD,
        );
    }
}

// ---------------------------------------------------------------------------
// 3. Construction Worker (Top-Right)
// ---------------------------------------------------------------------------

/// Build the Sheet 2 Top-Right **Construction Worker** (`StockyAdult`), wearing a glossy yellow
/// ribbed hard hat, orange/brown plaid flannel shirt, high-vis safety vest with twin reflective
/// bands, cuffed jeans, tan work boots, rolled blueprints in his right arm (`-X`), and a
/// cheerful thumbs-up with his left hand (`+X`).
pub fn build_construction_worker() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::StockyAdult,
        skin_color: SKIN_PEACH,
        torso_color: COLOR_FLANNEL_RUST,
        pants_color: COLOR_DENIM_BLUE,
        pants_accent_color: Some(COLOR_DENIM_CUFF),
        pants_style: PantsStyle::CuffedJeans,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::WorkBoot,
        shoe_color: COLOR_TAN_BOOT,
        shoe_accent_color: [0.54, 0.34, 0.17, 1.0],
        socks_color: None,
        left_arm: ArmPoseSpec::thumbs_up(SleeveLength::ThreeQuarter),
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.26,
            shoulder_abduct_rad: 0.34,
            elbow_bend_rad: 0.85,
            forearm_inward_rad: 0.16,
            sleeve: SleeveLength::ThreeQuarter,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_HAIR_CHESTNUT,
            ..FaceSpec::default()
        },
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::ShortUnderHat,
        COLOR_HAIR_CHESTNUT,
    );
    add_hat(
        &mut set,
        &rig,
        HatStyle::YellowHardHat {
            color: COLOR_HARD_HAT_YELLOW,
        },
    );
    add_construction_outfit_details(&mut set, &rig);
    set.with_bone(PersonBone::ForearmR, |set| {
        add_rolled_blueprints(set, rig.right_hand_pos);
    });

    set.ground_to_zero();
    set
}

fn add_construction_outfit_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Extra side stiffening ribs flanking the hard hat crown ridge
    let c = rig.head_center;
    let r = rig.head_radius;
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.glossy,
            [c[0] + side * r * 0.44, c[1] + r * 1.08, c[2] - r * 0.02],
            [r * 0.12, r * 0.24, r * 1.32],
            r * 0.04,
            1,
            [0.0, 0.0, -side * 0.30],
            shade_color(COLOR_HARD_HAT_YELLOW, 0.96),
        );
    }

    // High-contrast orange/brown plaid flannel collar, torso checks, and checkered sleeves
    add_collar(set, rig, COLOR_FLANNEL_RUST);
    add_plaid_shirt_accents(set, rig, COLOR_FLANNEL_CHECK);
    for (sh, el, hand) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos, rig.left_hand_pos),
        (
            rig.right_shoulder_pos,
            rig.right_elbow_pos,
            rig.right_hand_pos,
        ),
    ] {
        // Bold dark-brown & warm golden-amber horizontal flannel check bands along upper sleeves
        for &(t, half_w, col) in &[
            (0.24_f32, 0.07_f32, COLOR_FLANNEL_CHECK),
            (0.46, 0.05, COLOR_FLANNEL_GOLD),
            (0.68, 0.07, COLOR_FLANNEL_CHECK),
            (0.88, 0.05, COLOR_FLANNEL_GOLD),
        ] {
            let p0 = lerp3(sh, el, t - half_w);
            let p1 = lerp3(sh, el, t + half_w);
            add_cylinder_between(&mut set.matte, p0, p1, 0.072, 12, true, col);
        }
        // Dark check band on 3/4 forearm cuff + front vertical plaid seam line
        let fc0 = lerp3(el, hand, 0.14);
        let fc1 = lerp3(el, hand, 0.26);
        add_cylinder_between(
            &mut set.matte,
            fc0,
            fc1,
            0.068,
            12,
            true,
            COLOR_FLANNEL_CHECK,
        );
        let seam_a = [sh[0], sh[1] - 0.020, sh[2] + 0.066];
        let seam_b = [el[0], el[1], el[2] + 0.066];
        add_capsule_between(
            &mut set.matte,
            seam_a,
            seam_b,
            0.009,
            6,
            2,
            COLOR_FLANNEL_CHECK,
        );
    }

    // High-visibility safety-orange vest with twin reflective yellow horizontal & shoulder bands
    add_safety_vest(set, rig, COLOR_SAFETY_ORANGE, COLOR_REFLECTIVE_YELLOW);
}

fn add_rolled_blueprints(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    let center = [
        hand_pos[0] - 0.012,
        hand_pos[1] + 0.056,
        hand_pos[2] + 0.028,
    ];
    let rot = [0.14, 0.10, 0.44];
    let half_len = BLUEPRINT_LEN_M * 0.5;
    let paper_shade = shade_color(COLOR_BLUEPRINT_PAPER, 0.91);

    // Main rolled white paper tube (open ends so hollow scroll interiors show)
    add_cylinder(
        &mut set.matte,
        center,
        BLUEPRINT_RADIUS_M,
        BLUEPRINT_RADIUS_M,
        BLUEPRINT_LEN_M,
        18,
        rot,
        false,
        false,
        COLOR_BLUEPRINT_PAPER,
    );

    // Subtle overlapping paper seam lip running down the front edge of the scroll
    let seam_a = transform_point_yxz(
        center,
        rot,
        [BLUEPRINT_RADIUS_M * 0.96, -half_len + 0.008, 0.008],
    );
    let seam_b = transform_point_yxz(
        center,
        rot,
        [BLUEPRINT_RADIUS_M * 0.96, half_len - 0.008, 0.008],
    );
    add_capsule_between(&mut set.matte, seam_a, seam_b, 0.0045, 6, 2, paper_shade);

    // Elastic band wrapping the center where the worker holds the plans
    add_torus(
        &mut set.matte,
        center,
        BLUEPRINT_RADIUS_M + 0.002,
        0.0045,
        16,
        6,
        rot,
        COLOR_FLANNEL_CHECK,
    );

    // Hollow-ended scrolled spiral edges at both top and bottom ends
    for &sign_y in &[-1.0_f32, 1.0] {
        let end_p = transform_point_yxz(center, rot, [0.0, sign_y * half_len, 0.0]);
        let inner_p = transform_point_yxz(center, rot, [0.0, sign_y * (half_len - 0.014), 0.0]);
        // Outer rolled edge lip
        add_torus(
            &mut set.matte,
            end_p,
            BLUEPRINT_RADIUS_M * 0.96,
            0.0045,
            18,
            6,
            rot,
            COLOR_BLUEPRINT_PAPER,
        );
        // Inner spiral paper coil lip
        add_torus(
            &mut set.matte,
            transform_point_yxz(center, rot, [0.003, sign_y * (half_len - 0.004), 0.002]),
            BLUEPRINT_RADIUS_M * 0.62,
            0.0038,
            14,
            6,
            rot,
            paper_shade,
        );
        // Shadowed recessed blueprint core inside the hollow tube
        add_cylinder(
            &mut set.matte,
            inner_p,
            BLUEPRINT_RADIUS_M * 0.56,
            BLUEPRINT_RADIUS_M * 0.56,
            0.014,
            12,
            rot,
            true,
            true,
            COLOR_BLUEPRINT_CORE,
        );
    }
}

// ---------------------------------------------------------------------------
// 4. Office Commuter (Bottom-Left)
// ---------------------------------------------------------------------------

/// Build the Sheet 2 Bottom-Left **Office Commuter** (`Adult`) in a brisk walking stride,
/// wearing round tortoiseshell glasses, a pastel coral tailored blazer over a cream shirt,
/// khaki slacks, brown loafers, carrying a tan leather briefcase (`-X`) and takeaway coffee (`+X`).
pub fn build_office_commuter() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Adult,
        skin_color: SKIN_FAIR,
        torso_color: COLOR_BLAZER_CORAL,
        pants_color: COLOR_KHAKI_SLACKS,
        pants_style: PantsStyle::Slacks,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Loafer,
        shoe_color: COLOR_LOAFER_BROWN,
        shoe_accent_color: COLOR_DARK_SOLE,
        socks_color: None,
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.44,
            shoulder_abduct_rad: 0.28,
            elbow_bend_rad: 1.48,
            forearm_inward_rad: 0.10,
            sleeve: SleeveLength::Long,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        right_arm: ArmPoseSpec::holding_side(SleeveLength::Long),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_HAIR_CHESTNUT,
            ..FaceSpec::default()
        },
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::CombedSidePart,
        COLOR_HAIR_CHESTNUT,
    );
    add_glasses(
        &mut set,
        &rig,
        GlassesStyle::ThickRoundGlasses,
        COLOR_TORTOISESHELL,
    );
    add_commuter_blazer_details(&mut set, &rig);
    set.with_bone(PersonBone::ForearmR, |set| {
        add_leather_briefcase(set, rig.right_hand_pos);
    });
    set.with_bone(PersonBone::ForearmL, |set| {
        add_takeaway_coffee_cup(set, rig.left_hand_pos);
    });

    set.ground_to_zero();
    set
}

fn add_commuter_blazer_details(set: &mut PersonMeshSet, rig: &CharacterRig) {
    add_collar(set, rig, COLOR_SHIRT_CREAM);

    let (y_bot, hw_b, hd_b, cz_b) = torso_ellipse_at(rig, 0.14);
    let (y_mid, hw_m, hd_m, cz_m) = torso_ellipse_at(rig, 0.50);
    let (y_top, hw_t, hd_t, cz_t) = torso_ellipse_at(rig, 0.90);
    let h = (y_top - y_bot).max(0.18);
    let lapel_hi = shade_color(COLOR_BLAZER_CORAL, 1.07);
    let lapel_lo = shade_color(COLOR_BLAZER_CORAL, 0.88);

    // Narrow tapered cream dress-shirt front visible inside the blazer V-opening
    let (y_vtop, _, hd_vt, cz_vt) = torso_ellipse_at(rig, 0.78);
    add_rounded_box(
        &mut set.matte,
        [0.0, y_vtop, cz_vt + hd_vt + 0.008],
        [hw_t * 0.54, h * 0.36, 0.022],
        0.008,
        1,
        [0.0; 3],
        COLOR_SHIRT_CREAM,
    );
    add_rounded_box(
        &mut set.matte,
        [0.0, y_mid - 0.02, cz_m + hd_m + 0.007],
        [hw_m * 0.34, h * 0.64, 0.022],
        0.008,
        1,
        [0.0; 3],
        COLOR_SHIRT_CREAM,
    );

    // Subtle cream shirt placket & buttons down the narrow open V
    for &fy in &[0.38_f32, 0.54, 0.70] {
        let (by, _, bhd, bcz) = torso_ellipse_at(rig, fy);
        add_sphere(
            &mut set.glossy,
            [0.0, by, bcz + bhd + 0.022],
            [0.008, 0.008, 0.005],
            6,
            4,
            [0.0; 3],
            shade_color(COLOR_SHIRT_CREAM, 0.88),
        );
    }

    // Crisp angled V-notch coral blazer lapels meeting cleanly toward waist center
    for side in [-1.0_f32, 1.0] {
        // Upper angled notched lapel sweeping diagonally inward from collarbone to mid-waist
        let p_collar = [side * hw_t * 0.44, y_top + 0.004, cz_t + hd_t + 0.018];
        let p_notch = [side * hw_m * 0.36, y_top - h * 0.24, cz_m + hd_m + 0.028];
        let p_waist = [side * hw_m * 0.16, y_mid - h * 0.14, cz_m + hd_m + 0.024];
        add_variable_tube_path(
            &mut set.matte,
            &[
                (p_collar, 0.020, lapel_hi),
                (p_notch, 0.026, lapel_hi),
                (p_waist, 0.018, COLOR_BLAZER_CORAL),
            ],
            8,
            true,
        );
        // Folded notched lapel blade angled cleanly off the V-line
        add_rounded_box(
            &mut set.matte,
            [side * (hw_m * 0.34), y_top - h * 0.26, cz_m + hd_m + 0.022],
            [0.068, h * 0.42, 0.020],
            0.007,
            2,
            [0.08, side * 0.22, side * 0.36],
            lapel_hi,
        );
        // Sculpted lower coral blazer front panels flaring slightly apart below waist button
        add_rounded_box(
            &mut set.matte,
            [side * hw_b * 0.44, y_bot + h * 0.18, cz_b + hd_b + 0.015],
            [0.095, h * 0.38, 0.024],
            0.010,
            2,
            [0.0, side * 0.26, -side * 0.08],
            COLOR_BLAZER_CORAL,
        );
        // Tailored hip flap pockets
        add_rounded_box(
            &mut set.matte,
            [
                side * hw_b * 0.58,
                y_bot + h * 0.14,
                cz_b + hd_b * 0.84 + 0.018,
            ],
            [0.072, 0.022, 0.014],
            0.005,
            1,
            [0.0, side * 0.36, 0.0],
            lapel_lo,
        );
    }

    // Blazer waist closure button
    let (btn_y, _, btn_hd, btn_cz) = torso_ellipse_at(rig, 0.34);
    add_sphere(
        &mut set.matte,
        [0.018, btn_y, btn_cz + btn_hd + 0.028],
        [0.012, 0.012, 0.007],
        8,
        5,
        [0.0; 3],
        lapel_lo,
    );

    // Brown leather trouser belt & brass buckle visible across the open lower blazer V
    let (wy, whw, whd, wcz) = torso_ellipse_at(rig, 0.17);
    add_rounded_box(
        &mut set.matte,
        [0.0, wy, wcz + whd + 0.018],
        [whw * 0.50, 0.036, 0.016],
        0.005,
        1,
        [0.0; 3],
        COLOR_LOAFER_BROWN,
    );
    add_rounded_box(
        &mut set.metal,
        [0.0, wy, wcz + whd + 0.026],
        [0.044, 0.038, 0.012],
        0.004,
        1,
        [0.0; 3],
        COLOR_GOLD_METAL,
    );
}

fn add_leather_briefcase(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    let body_center = [
        hand_pos[0] - 0.014,
        hand_pos[1] - 0.160,
        hand_pos[2] + 0.014,
    ];
    let rot = [0.06, 0.56, 0.04];
    let flap_col = shade_color(COLOR_BRIEFCASE_TAN, 1.09);
    let trim_col = shade_color(COLOR_BRIEFCASE_TAN, 0.78);

    // Enlarged rounded warm tan leather briefcase body
    add_rounded_box(
        &mut set.matte,
        body_center,
        [0.096, 0.222, 0.300],
        0.020,
        2,
        rot,
        COLOR_BRIEFCASE_TAN,
    );

    // Overlapping front envelope flap facing viewer-left (+Z/-X)
    let flap_pos = transform_point_yxz(body_center, rot, [-0.045, 0.040, 0.0]);
    add_rounded_box(
        &mut set.matte,
        flap_pos,
        [0.022, 0.122, 0.292],
        0.010,
        2,
        rot,
        flap_col,
    );

    // Twin vertical leather trim straps + bold shiny brass front clasp
    for &sz in &[-0.080_f32, 0.080] {
        let strap_pos = transform_point_yxz(body_center, rot, [-0.054, -0.008, sz]);
        add_rounded_box(
            &mut set.matte,
            strap_pos,
            [0.012, 0.184, 0.022],
            0.004,
            1,
            rot,
            trim_col,
        );
    }
    let clasp_pos = transform_point_yxz(body_center, rot, [-0.058, -0.018, 0.0]);
    add_rounded_box(
        &mut set.metal,
        clasp_pos,
        [0.016, 0.036, 0.034],
        0.005,
        1,
        rot,
        COLOR_GOLD_METAL,
    );

    // Curved leather arch handle rising cleanly through the gripped right fist
    let h0 = transform_point_yxz(body_center, rot, [0.0, 0.110, -0.068]);
    let h1 = transform_point_yxz(body_center, rot, [0.0, 0.156, -0.050]);
    let h2 = hand_pos;
    let h3 = transform_point_yxz(body_center, rot, [0.0, 0.156, 0.050]);
    let h4 = transform_point_yxz(body_center, rot, [0.0, 0.110, 0.068]);
    add_tube_path(
        &mut set.matte,
        &[h0, h1, h2, h3, h4],
        0.012,
        8,
        false,
        true,
        trim_col,
    );

    // Brass handle attachment rings on top edge
    for &sz in &[-0.068_f32, 0.068] {
        let lug = transform_point_yxz(body_center, rot, [0.0, 0.114, sz]);
        add_sphere(&mut set.metal, lug, [0.013; 3], 8, 5, rot, COLOR_GOLD_METAL);
    }
}

fn add_takeaway_coffee_cup(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    let center = [
        hand_pos[0] + 0.008,
        hand_pos[1] + 0.022,
        hand_pos[2] + 0.016,
    ];
    let rot = [0.04, 0.0, -0.04];

    // Prominent tapered cream takeaway paper cup at chest height
    add_cylinder(
        &mut set.matte,
        center,
        0.046,
        0.034,
        0.142,
        18,
        rot,
        true,
        true,
        COLOR_COFFEE_CUP,
    );

    // Rich roasted-kraft cardboard heat sleeve around the gripped middle
    let sleeve_pos = transform_point_yxz(center, rot, [0.0, -0.002, 0.0]);
    add_cylinder(
        &mut set.matte,
        sleeve_pos,
        0.045,
        0.039,
        0.064,
        18,
        rot,
        false,
        false,
        COLOR_COFFEE_SLEEVE,
    );

    // Glossy white snap-on plastic lid (rolled rim + domed sip top)
    let lid_rim_pos = transform_point_yxz(center, rot, [0.0, 0.072, 0.0]);
    add_torus(
        &mut set.glossy,
        lid_rim_pos,
        0.047,
        0.008,
        18,
        6,
        rot,
        COLOR_TEETH_WHITE,
    );
    let lid_cap_pos = transform_point_yxz(center, rot, [0.0, 0.082, 0.0]);
    add_cylinder(
        &mut set.glossy,
        lid_cap_pos,
        0.039,
        0.047,
        0.018,
        18,
        rot,
        true,
        true,
        COLOR_TEETH_WHITE,
    );
    // Tiny sip-hole dimple on front edge of lid
    let sip_pos = transform_point_yxz(center, rot, [0.0, 0.091, 0.028]);
    add_rounded_box(
        &mut set.matte,
        sip_pos,
        [0.018, 0.006, 0.011],
        0.002,
        1,
        rot,
        COLOR_DARK_SOLE,
    );
}

// ---------------------------------------------------------------------------
// 5. Beret Artist (Bottom-Center)
// ---------------------------------------------------------------------------

/// Build the Sheet 2 Bottom-Center **Beret Artist** (`Teen`), featuring wavy brown hair under a
/// tilted deep-teal French beret, cute cheek paint smudge, mustard-yellow knit scarf, teal knit
/// sweater dotted with glossy paint splatters, corduroy trousers, and a wooden rainbow paint
/// palette & red-dipped paintbrush held in her left hand (`+X`).
pub fn build_beret_artist() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Teen,
        skin_color: SKIN_FAIR,
        torso_color: COLOR_SWEATER_TEAL,
        hem_trim_color: Some(shade_color(COLOR_SWEATER_TEAL, 0.84)),
        pants_color: COLOR_CORDUROY_BROWN,
        pants_accent_color: Some(shade_color(COLOR_CORDUROY_BROWN, 0.88)),
        pants_style: PantsStyle::CuffedJeans,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Flat,
        shoe_color: COLOR_LOAFER_BROWN,
        shoe_accent_color: COLOR_DARK_SOLE,
        socks_color: None,
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.30,
            shoulder_abduct_rad: 0.44,
            elbow_bend_rad: 0.92,
            forearm_inward_rad: -0.06,
            sleeve: SleeveLength::Long,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        right_arm: ArmPoseSpec::relaxed(SleeveLength::Long),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_HAIR_CHESTNUT,
            eyelashes: true,
            ..FaceSpec::default()
        },
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::WavyBob, COLOR_HAIR_CHESTNUT);
    add_hat(
        &mut set,
        &rig,
        HatStyle::FrenchBeret {
            color: COLOR_BERET_TEAL,
        },
    );
    add_scarf(&mut set, &rig, COLOR_SCARF_MUSTARD, COLOR_SCARF_STRIPE);
    add_artist_chunky_scarf_collar(&mut set, &rig);
    add_artist_cheek_smudge_and_splatters(&mut set, &rig);
    set.with_bone(PersonBone::ForearmL, |set| {
        add_paint_palette_and_brush(set, rig.left_hand_pos);
    });

    set.ground_to_zero();
    set
}

fn add_artist_chunky_scarf_collar(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Extra-cozy chunky ribbed mustard knit cowl layered smoothly over the base scarf wrap
    let ny = rig.neck_pos[1];
    let collar_r = rig.torso_half_width * 0.64;
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.014, 0.014],
        collar_r,
        0.052,
        22,
        9,
        [0.10, 0.0, 0.0],
        COLOR_SCARF_MUSTARD,
    );
    add_torus(
        &mut set.matte,
        [0.0, ny - 0.030, 0.020],
        collar_r * 1.08,
        0.048,
        22,
        9,
        [0.12, 0.0, 0.0],
        shade_color(COLOR_SCARF_MUSTARD, 0.94),
    );
    // Subtle chunky knit vertical rib ridges around the front cowl
    for i in 0..10 {
        let a = -0.35 + (i as f32 / 9.0) * (std::f32::consts::PI + 0.70);
        let (sa, ca) = a.sin_cos();
        let rx = ca * (collar_r + 0.046);
        let rz = 0.018 + sa * (collar_r + 0.046);
        add_capsule(
            &mut set.matte,
            [rx, ny - 0.008, rz],
            0.011,
            0.056,
            6,
            2,
            [0.08, -a, 0.0],
            COLOR_SCARF_STRIPE,
        );
    }
}

fn add_artist_cheek_smudge_and_splatters(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Cute tiny sky-blue paint smudge on her left cheek (+X / viewer right)
    let r = rig.head_radius;
    let (smudge_p, _) = head_surface_point(rig, 0.56, -0.14, r * 0.016);
    add_sphere(
        &mut set.glossy,
        smudge_p,
        [r * 0.072, r * 0.045, r * 0.022],
        10,
        6,
        [0.0, 0.44, 0.28],
        [0.54, 0.78, 0.92, 1.0],
    );

    // Bold glossy red, yellow, and sky-blue paint splatters across the front of the teal sweater
    let splatters: [(f32, f32, f32, [f32; 4]); 5] = [
        (0.56, 0.14, 0.024, COLOR_PAINT_YELLOW),
        (0.36, -0.02, 0.028, COLOR_PAINT_RED),
        (0.46, 0.40, 0.021, [0.44, 0.78, 0.96, 1.0]),
        (0.26, 0.30, 0.018, COLOR_PAINT_YELLOW),
        (0.60, -0.24, 0.019, COLOR_PAINT_RED),
    ];
    for (fy, x_frac, rad, col) in splatters {
        let (y, hw, hd, cz) = torso_ellipse_at(rig, fy);
        let sx = hw * x_frac;
        let sz = cz + hd * (1.0 - (x_frac * 0.85).powi(2)).max(0.20).sqrt() + 0.008;
        add_sphere(
            &mut set.glossy,
            [sx, y, sz],
            [rad, rad * 0.92, 0.007],
            10,
            6,
            [0.0, x_frac * 0.45, 0.0],
            col,
        );
        // Two tiny satellite paint droplets for organic splash charm
        for (dx, dy) in [(rad * 1.15, rad * 0.70), (-rad * 0.95, -rad * 0.80)] {
            add_sphere(
                &mut set.glossy,
                [sx + dx, y + dy, sz - 0.002],
                [rad * 0.38, rad * 0.38, 0.006],
                6,
                4,
                [0.0; 3],
                col,
            );
        }
    }
}

fn add_paint_palette_and_brush(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    // 1) Oval wooden artist's paint palette anchored cleanly to the left hand
    let pal_center = [
        hand_pos[0] + 0.056,
        hand_pos[1] + 0.008,
        hand_pos[2] + 0.032,
    ];
    let pal_rot = [0.22, -0.26, 0.28];

    // Main flattened oval birch wood board
    add_sphere(
        &mut set.matte,
        pal_center,
        [0.112, 0.088, 0.012],
        22,
        8,
        pal_rot,
        COLOR_PALETTE_WOOD,
    );
    // Dark recessed thumb cutout hole near the hand grip corner (aligned cleanly with `pal_rot`)
    let thumb_hole = transform_point_yxz(pal_center, pal_rot, [-0.048, -0.022, 0.0]);
    add_sphere(
        &mut set.matte,
        thumb_hole,
        [0.019, 0.017, 0.0135],
        12,
        6,
        pal_rot,
        shade_color(COLOR_PALETTE_WOOD, 0.36),
    );

    // 5 glossy rainbow paint blobs arrayed around the upper rim of the palette
    let blobs: [([f32; 2], [f32; 4]); 5] = [
        ([-0.032, 0.046], COLOR_PAINT_RED),
        ([0.016, 0.054], COLOR_PAINT_YELLOW),
        ([0.058, 0.034], COLOR_PAINT_GREEN),
        ([0.068, -0.008], COLOR_PAINT_BLUE),
        ([0.036, -0.042], COLOR_PAINT_PURPLE),
    ];
    for ([bx, by], col) in blobs {
        let p = transform_point_yxz(pal_center, pal_rot, [bx, by, 0.012]);
        add_sphere(
            &mut set.glossy,
            p,
            [0.019, 0.016, 0.009],
            10,
            6,
            pal_rot,
            col,
        );
    }

    // 2) Wooden paintbrush gripped diagonally upright right through `hand_pos`
    let b_bot = [
        hand_pos[0] - 0.032,
        hand_pos[1] - 0.110,
        hand_pos[2] + 0.010,
    ];
    let b_mid = [
        hand_pos[0] + 0.002,
        hand_pos[1] + 0.010,
        hand_pos[2] + 0.018,
    ];
    let b_ferrule_a = [
        hand_pos[0] + 0.036,
        hand_pos[1] + 0.130,
        hand_pos[2] + 0.026,
    ];
    let b_ferrule_b = [
        hand_pos[0] + 0.046,
        hand_pos[1] + 0.162,
        hand_pos[2] + 0.028,
    ];
    let b_bristle_mid = [
        hand_pos[0] + 0.054,
        hand_pos[1] + 0.192,
        hand_pos[2] + 0.030,
    ];
    let b_tip = [
        hand_pos[0] + 0.062,
        hand_pos[1] + 0.220,
        hand_pos[2] + 0.032,
    ];

    add_variable_tube_path(
        &mut set.matte,
        &[
            (b_bot, 0.0055, shade_color(COLOR_BRUSH_HANDLE, 0.85)),
            (b_mid, 0.0105, COLOR_BRUSH_HANDLE),
            (b_ferrule_a, 0.0115, COLOR_BRUSH_HANDLE),
        ],
        8,
        true,
    );
    add_cylinder_between(
        &mut set.metal,
        b_ferrule_a,
        b_ferrule_b,
        0.0125,
        10,
        true,
        COLOR_SILVER_METAL,
    );
    // Natural tan bristle base transitioning into a glossy red paint-dipped tip
    add_variable_tube_path(
        &mut set.matte,
        &[
            (b_ferrule_b, 0.012, [0.82, 0.72, 0.58, 1.0]),
            (b_bristle_mid, 0.016, [0.82, 0.72, 0.58, 1.0]),
        ],
        10,
        true,
    );
    add_variable_tube_path(
        &mut set.glossy,
        &[
            (b_bristle_mid, 0.015, COLOR_PAINT_RED),
            (b_tip, 0.004, COLOR_PAINT_RED),
        ],
        10,
        true,
    );
}

// ---------------------------------------------------------------------------
// 6. Camera Tourist (Bottom-Right)
// ---------------------------------------------------------------------------

/// Build the Sheet 2 Bottom-Right **Camera Tourist** (`Teen`), beaming under a wide-brim straw
/// sun hat and big round dark sunglasses, wearing a breezy cream floral Hawaiian aloha shirt,
/// khaki shorts, strappy sandals, a retro silver-and-charcoal camera on a neck strap, and
/// flashing a cheerful peace sign with his right hand (`-X`).
pub fn build_camera_tourist() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Teen,
        skin_color: SKIN_PEACH,
        torso_color: COLOR_ALOHA_CREAM,
        pants_color: COLOR_KHAKI_SHORTS,
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sandal,
        shoe_color: COLOR_SANDAL_TAN,
        shoe_accent_color: COLOR_LOAFER_BROWN,
        socks_color: None,
        left_arm: ArmPoseSpec::relaxed(SleeveLength::Short),
        right_arm: ArmPoseSpec::peace_sign(SleeveLength::Short),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_HAIR_CHESTNUT,
            ..FaceSpec::default()
        },
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::ShortUnderHat,
        COLOR_HAIR_CHESTNUT,
    );
    add_hat(
        &mut set,
        &rig,
        HatStyle::StrawSunHat {
            crown_color: COLOR_STRAW_TAN,
            band_color: COLOR_STRAW_BAND,
        },
    );
    // Soften the straw hat crown into a gently rounded woven dome (less cylindrical edge)
    let hc = rig.head_center;
    let hr = rig.head_radius;
    let brim_y = hc[1] + hr * 0.56;
    add_sphere(
        &mut set.matte,
        [hc[0], brim_y + hr * 0.38, hc[2]],
        [hr * 0.96, hr * 0.44, hr * 0.96],
        20,
        10,
        [0.0; 3],
        COLOR_STRAW_TAN,
    );
    add_glasses(
        &mut set,
        &rig,
        GlassesStyle::BigRoundSunglasses,
        COLOR_TORTOISESHELL,
    );
    add_hawaiian_aloha_shirt(&mut set, &rig);
    add_retro_camera_on_strap(&mut set, &rig);

    set.ground_to_zero();
    set
}

fn add_hawaiian_aloha_shirt(set: &mut PersonMeshSet, rig: &CharacterRig) {
    add_collar(set, rig, COLOR_ALOHA_CREAM);

    // Breezy open aloha shirt front over crisp white inner beach tee
    let (y_bot, _, hd_b, cz_b) = torso_ellipse_at(rig, 0.16);
    let (y_mid, hw_m, hd_m, cz_m) = torso_ellipse_at(rig, 0.54);
    let (y_top, _, hd_t, cz_t) = torso_ellipse_at(rig, 0.88);
    let h = (y_top - y_bot).max(0.16);

    add_rounded_box(
        &mut set.matte,
        [0.0, y_mid, cz_m + hd_m + 0.005],
        [hw_m * 0.54, h * 0.94, 0.024],
        0.008,
        1,
        [0.0; 3],
        COLOR_TEETH_WHITE,
    );
    for side in [-1.0_f32, 1.0] {
        let edge_x = side * (hw_m * 0.33);
        add_capsule_between(
            &mut set.matte,
            [edge_x, y_bot, cz_b + hd_b + 0.015],
            [edge_x, y_top, cz_t + hd_t + 0.015],
            0.012,
            7,
            2,
            shade_color(COLOR_ALOHA_CREAM, 0.92),
        );
    }

    // Bold tropical coral hibiscus blossoms & deep-teal palm leaves across front shirt panels
    let flowers: [(f32, f32); 6] = [
        (0.74, -0.58),
        (0.74, 0.58),
        (0.46, -0.68),
        (0.46, 0.68),
        (0.24, -0.54),
        (0.24, 0.54),
    ];
    for &(fy, x_frac) in &flowers {
        let (y, hw, hd, cz) = torso_ellipse_at(rig, fy);
        let fx = hw * x_frac;
        let fz = cz + hd * (1.0 - (x_frac * 0.84).powi(2)).max(0.18).sqrt() + 0.011;
        let yaw = x_frac * 0.62;
        add_tropical_flower(set, [fx, y, fz], yaw, 1.0);
    }

    // Matching tropical hibiscus accents on both short sleeves
    for (sh, el, side) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos, 1.0_f32),
        (rig.right_shoulder_pos, rig.right_elbow_pos, -1.0_f32),
    ] {
        let mid = lerp3(sh, el, 0.40);
        add_tropical_flower(set, [mid[0], mid[1], mid[2] + 0.056], side * 0.25, 0.82);
    }
}

fn add_tropical_flower(set: &mut PersonMeshSet, center: [f32; 3], yaw_rad: f32, scale: f32) {
    let rot = [0.0, yaw_rad, 0.0];
    // 5 bold coral-orange hibiscus petals around a sunny gold center
    for k in 0..5 {
        let a = (k as f32 / 5.0) * TAU;
        let (sa, ca) = a.sin_cos();
        let p = transform_point_yxz(center, rot, [ca * 0.021 * scale, sa * 0.021 * scale, 0.0]);
        add_sphere(
            &mut set.matte,
            p,
            [0.014 * scale, 0.014 * scale, 0.006],
            8,
            4,
            rot,
            COLOR_ALOHA_CORAL,
        );
    }
    add_sphere(
        &mut set.matte,
        transform_point_yxz(center, rot, [0.0, 0.0, 0.004]),
        [0.010 * scale, 0.010 * scale, 0.006],
        8,
        4,
        rot,
        COLOR_PAINT_YELLOW,
    );
    // Twin lush deep-teal tropical palm fronds fanning behind the blossom
    for &(dx, dy, tilt) in &[(0.028_f32, -0.020_f32, -0.55_f32), (-0.026, -0.022, 0.55)] {
        let leaf_p = transform_point_yxz(center, rot, [dx * scale, dy * scale, -0.001]);
        add_sphere(
            &mut set.matte,
            leaf_p,
            [0.024 * scale, 0.011 * scale, 0.006],
            8,
            4,
            [0.0, yaw_rad, tilt],
            COLOR_ALOHA_LEAF,
        );
    }
}

fn add_retro_camera_on_strap(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let (cy, hw, hd, cz) = torso_ellipse_at(rig, 0.50);
    let cam_c = [0.0, cy, cz + hd + 0.048];

    // Main charcoal leatherette camera body (slightly bolder for clear front readability)
    add_rounded_box(
        &mut set.matte,
        cam_c,
        [0.160, 0.098, 0.062],
        0.014,
        2,
        [0.0; 3],
        COLOR_CAMERA_BODY,
    );
    // Brushed silver metal top & bottom plates
    add_rounded_box(
        &mut set.metal,
        [cam_c[0], cam_c[1] + 0.039, cam_c[2]],
        [0.162, 0.025, 0.064],
        0.008,
        2,
        [0.0; 3],
        COLOR_SILVER_METAL,
    );
    add_rounded_box(
        &mut set.metal,
        [cam_c[0], cam_c[1] - 0.043, cam_c[2]],
        [0.162, 0.016, 0.064],
        0.005,
        1,
        [0.0; 3],
        COLOR_SILVER_METAL,
    );
    // Center pentaprism viewfinder hump + shutter release & rewind dial
    add_rounded_box(
        &mut set.metal,
        [cam_c[0], cam_c[1] + 0.060, cam_c[2]],
        [0.060, 0.027, 0.048],
        0.008,
        2,
        [0.0; 3],
        COLOR_SILVER_METAL,
    );
    add_cylinder(
        &mut set.metal,
        [cam_c[0] - 0.053, cam_c[1] + 0.057, cam_c[2] + 0.006],
        0.011,
        0.012,
        0.016,
        10,
        [0.0; 3],
        true,
        true,
        COLOR_SILVER_METAL,
    );
    add_cylinder(
        &mut set.metal,
        [cam_c[0] + 0.053, cam_c[1] + 0.056, cam_c[2]],
        0.013,
        0.013,
        0.014,
        10,
        [0.0; 3],
        true,
        true,
        COLOR_SILVER_METAL,
    );
    // Small glossy rangefinder window on upper front face
    add_rounded_box(
        &mut set.glossy,
        [cam_c[0] + 0.049, cam_c[1] + 0.031, cam_c[2] + 0.033],
        [0.024, 0.015, 0.006],
        0.002,
        1,
        [0.0; 3],
        COLOR_CAMERA_LENS,
    );

    // Stepped protruding metallic lens barrel facing +Z
    let lens_rot = [FRAC_PI_2, 0.0, 0.0];
    add_cylinder(
        &mut set.metal,
        [cam_c[0], cam_c[1] - 0.004, cam_c[2] + 0.040],
        0.038,
        0.040,
        0.022,
        18,
        lens_rot,
        true,
        true,
        COLOR_SILVER_METAL,
    );
    add_cylinder(
        &mut set.matte,
        [cam_c[0], cam_c[1] - 0.004, cam_c[2] + 0.055],
        0.034,
        0.036,
        0.020,
        18,
        lens_rot,
        true,
        true,
        COLOR_CAMERA_BODY,
    );
    add_torus(
        &mut set.metal,
        [cam_c[0], cam_c[1] - 0.004, cam_c[2] + 0.065],
        0.031,
        0.005,
        18,
        6,
        lens_rot,
        COLOR_SILVER_METAL,
    );
    // Glossy dark coated glass lens dome + tiny bright specular glint
    add_sphere(
        &mut set.glossy,
        [cam_c[0], cam_c[1] - 0.004, cam_c[2] + 0.064],
        [0.027, 0.027, 0.010],
        14,
        7,
        [0.0; 3],
        COLOR_CAMERA_LENS,
    );
    add_sphere(
        &mut set.glossy,
        [cam_c[0] + 0.009, cam_c[1] + 0.005, cam_c[2] + 0.073],
        [0.006; 3],
        6,
        4,
        [0.0; 3],
        COLOR_TEETH_WHITE,
    );

    // Metallic side strap lugs + continuous black neck strap looping cleanly around the neck
    let (_, _, hd_top, cz_top) = torso_ellipse_at(rig, 0.86);
    let ny = rig.neck_pos[1];
    let strap_pts: [[f32; 3]; 7] = [
        [cam_c[0] - 0.080, cam_c[1] + 0.031, cam_c[2]],
        [-hw * 0.44, ny - 0.075, cz_top + hd_top + 0.018],
        [-0.088, ny + 0.010, 0.015],
        [0.0, ny + 0.016, -0.078],
        [0.088, ny + 0.010, 0.015],
        [hw * 0.44, ny - 0.075, cz_top + hd_top + 0.018],
        [cam_c[0] + 0.080, cam_c[1] + 0.031, cam_c[2]],
    ];
    add_tube_path(
        &mut set.matte,
        &strap_pts,
        0.009,
        7,
        false,
        true,
        COLOR_CAMERA_STRAP,
    );
    for side in [-1.0_f32, 1.0] {
        add_sphere(
            &mut set.metal,
            [cam_c[0] + side * 0.082, cam_c[1] + 0.031, cam_c[2]],
            [0.010; 3],
            8,
            5,
            [0.0; 3],
            COLOR_SILVER_METAL,
        );
    }
}

// ---------------------------------------------------------------------------
// Local vector utilities
// ---------------------------------------------------------------------------

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = dot3(v, v).sqrt();
    if len <= 1e-12 {
        return [0.0, 1.0, 0.0];
    }
    [v[0] / len, v[1] / len, v[2] / len]
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (non-empty, CW winding, unit normals, grounded, height)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::MeshBuffer;

    fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
    }

    fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn assert_valid_buffer(buf: &MeshBuffer, label: &str) {
        assert!(!buf.positions.is_empty(), "{label}: positions empty");
        assert_eq!(
            buf.positions.len(),
            buf.normals.len(),
            "{label}: normals len"
        );
        assert_eq!(buf.positions.len(), buf.uvs.len(), "{label}: uvs len");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{label}: colors len");
        assert_eq!(buf.indices.len() % 3, 0, "{label}: indices not triangles");

        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite vertex {i}: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            let len = dot3(*n, *n).sqrt();
            assert!(
                n[0].is_finite()
                    && n[1].is_finite()
                    && n[2].is_finite()
                    && (len - 1.0).abs() < 1e-2,
                "{label}: non-unit normal {i}: {n:?} (len={len})"
            );
        }
        for tri in buf.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            assert!(
                i0 < buf.positions.len() && i1 < buf.positions.len() && i2 < buf.positions.len(),
                "{label}: index out of bounds {tri:?}"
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

    #[test]
    fn sheet2_all_six_characters_are_grounded_cw_and_properly_proportioned() {
        let cases: [(&str, fn() -> PersonMeshSet, f32, f32, bool, bool); 6] = [
            // (label, builder, min_h_m, max_h_m, expects_metal, expects_glass)
            (
                "police_officer",
                build_police_officer,
                1.45,
                1.78,
                true,
                false,
            ),
            ("chef", build_chef, 1.50, 1.88, false, false),
            (
                "construction_worker",
                build_construction_worker,
                1.45,
                1.78,
                true,
                false,
            ),
            (
                "office_commuter",
                build_office_commuter,
                1.35,
                1.66,
                true,
                true,
            ),
            ("beret_artist", build_beret_artist, 1.35, 1.70, true, false),
            (
                "camera_tourist",
                build_camera_tourist,
                1.38,
                1.72,
                true,
                true,
            ),
        ];

        let channel_names = ["matte", "glossy", "metal", "glass"];
        for (label, builder, min_h, max_h, expects_metal, expects_glass) in cases {
            let set = builder();
            assert!(!set.matte.is_empty(), "{label}: matte buffer empty");
            assert!(!set.glossy.is_empty(), "{label}: glossy buffer empty");
            if expects_metal {
                assert!(!set.metal.is_empty(), "{label}: expected metal geometry");
            }
            if expects_glass {
                assert!(!set.glass.is_empty(), "{label}: expected glass lenses");
            }

            for (buf, ch) in set.buffers().iter().zip(channel_names) {
                if !buf.is_empty() {
                    assert_valid_buffer(buf, &format!("{label}.{ch}"));
                }
            }

            let (bmin, bmax) = set.aabb().expect("character mesh must have AABB");
            assert!(
                bmin[1].abs() < 1e-5,
                "{label}: expected grounded min_y == 0.0, got {}",
                bmin[1]
            );
            let height_m = bmax[1] - bmin[1];
            assert!(
                height_m >= min_h && height_m <= max_h,
                "{label}: height {height_m:.3}m outside expected [{min_h}, {max_h}]"
            );
        }
    }
}
