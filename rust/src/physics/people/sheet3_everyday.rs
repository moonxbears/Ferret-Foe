//! Reference Sheet 3 ("Everyday Islanders") stylized 3D character builders for Frizzy Foe.
//!
//! Pure-Rust, Godot-free builders producing 6 grounded (`Y = 0.0`), `+Z`-facing [`PersonMeshSet`]
//! figures using the shared proportion-aware sculpting primitives in [`super::primitives`]:
//! 1. [`build_lavender_shopper`] — Pastel lavender ribbed sweater, cuffed jeans, lilac sneakers, canvas tote bag.
//! 2. [`build_mustard_hoodie_teen`] — Navy ribbed beanie, mustard pullover hoodie, navy shorts, high-top sneakers.
//! 3. [`build_vest_grandpa`] — Silver hair, round wire glasses, sage collared shirt, brown tweed vest, khaki slacks, loafers.
//! 4. [`build_headphone_girl`] — Rich brown skin, voluminous afro curls, gold hoops, olive utility jacket, neck headphones, work boots.
//! 5. [`build_sunglasses_guy`] — Stocky cheerful build, forehead sunglasses, bright teal tee, khaki cargo shorts, thumbs-up pose.
//! 6. [`build_ponytail_overalls_girl`] — High right-side ponytail, coral-and-cream striped tee, cuffed denim overalls, white sneakers, happy wave.
//!
//! # Coordinate & Winding Convention
//! - Right-handed Godot Y-Up space (`+Y` up, `+Z` forward, `+X` character LEFT / viewer RIGHT, `-X` character RIGHT / viewer LEFT).
//! - All front faces use Godot clockwise (CW) winding; all dimensions are in meters (`_M`) and radians (`_RAD`).

use crate::physics::people::primitives::{
    ArmPoseSpec, BodyProportion, COLOR_DARK_SOLE, COLOR_EYE_BROWN, COLOR_GOLD_METAL,
    COLOR_SILVER_METAL, COLOR_WHITE_SOLE, CharacterBaseSpec, CharacterRig, EyeStyle, FaceSpec,
    GlassesStyle, HairStyle, HandPose, HatStyle, LapelStyle, LegPose, MouthStyle, PantsStyle,
    PersonBone, PersonMeshSet, SKIN_BROWN, SKIN_FAIR, SKIN_LIGHT_WARM, SKIN_PEACH, ShoeStyle,
    SleeveLength,
    add_buttoned_vest, add_capsule_between, add_collar, add_cylinder, add_cylinder_between,
    add_earrings, add_glasses, add_hair, add_hat, add_hoodie_pocket_and_strings,
    add_lofted_sections, add_open_jacket_lapels, add_overalls_bib_and_straps, add_rounded_box,
    add_sphere, add_torus, add_tube_path, add_variable_tube_path, build_base_character,
    head_surface_point, shade_color, torso_ellipse_at,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Sheet 3 perceptual sRGB color palettes
// ---------------------------------------------------------------------------

// 1) Lavender Sweater Shopper
const COLOR_SHOPPER_HAIR: [f32; 4] = [0.42, 0.25, 0.16, 1.0];
const COLOR_SHOPPER_BROW: [f32; 4] = [0.34, 0.20, 0.13, 1.0];
const COLOR_LAVENDER_KNIT: [f32; 4] = [0.74, 0.61, 0.84, 1.0];
const COLOR_LAVENDER_RIB: [f32; 4] = [0.66, 0.53, 0.77, 1.0];
const COLOR_MEDIUM_DENIM: [f32; 4] = [0.30, 0.47, 0.66, 1.0];
const COLOR_DENIM_CUFF: [f32; 4] = [0.63, 0.74, 0.86, 1.0];
const COLOR_LILAC_SNEAKER: [f32; 4] = [0.72, 0.59, 0.83, 1.0];
const COLOR_TOTE_CREAM: [f32; 4] = [0.93, 0.89, 0.82, 1.0];
const COLOR_TOTE_TAN: [f32; 4] = [0.75, 0.66, 0.54, 1.0];
const COLOR_TOTE_INTERIOR: [f32; 4] = [0.44, 0.38, 0.31, 1.0];

// 2) Mustard Hoodie Teen
const COLOR_TEEN_HAIR: [f32; 4] = [0.21, 0.13, 0.09, 1.0];
const COLOR_BEANIE_NAVY: [f32; 4] = [0.22, 0.28, 0.42, 1.0];
const COLOR_BEANIE_CUFF: [f32; 4] = [0.18, 0.23, 0.36, 1.0];
const COLOR_MUSTARD_HOODIE: [f32; 4] = [0.91, 0.69, 0.25, 1.0];
const COLOR_MUSTARD_RIB: [f32; 4] = [0.82, 0.60, 0.20, 1.0];
const COLOR_CREAM_STRING: [f32; 4] = [0.96, 0.94, 0.88, 1.0];
const COLOR_NAVY_SHORTS: [f32; 4] = [0.19, 0.24, 0.36, 1.0];
const COLOR_NAVY_SNEAKER: [f32; 4] = [0.21, 0.27, 0.41, 1.0];
const COLOR_CREAM_SOCK: [f32; 4] = [0.96, 0.95, 0.92, 1.0];

// 3) Vest Grandpa
const COLOR_SILVER_HAIR: [f32; 4] = [0.84, 0.85, 0.87, 1.0];
const COLOR_GRANDPA_WIRE: [f32; 4] = [0.64, 0.62, 0.60, 1.0];
const COLOR_SAGE_SHIRT: [f32; 4] = [0.64, 0.72, 0.56, 1.0];
const COLOR_TWEED_VEST: [f32; 4] = [0.54, 0.39, 0.27, 1.0];
const COLOR_VEST_BUTTON: [f32; 4] = [0.28, 0.18, 0.11, 1.0];
const COLOR_KHAKI_SLACKS: [f32; 4] = [0.68, 0.60, 0.47, 1.0];
const COLOR_LOAFER_BROWN: [f32; 4] = [0.50, 0.31, 0.18, 1.0];

// 4) Headphone Girl
const COLOR_AFRO_HAIR: [f32; 4] = [0.20, 0.12, 0.08, 1.0];
const COLOR_DARK_IRIS: [f32; 4] = [0.20, 0.12, 0.08, 1.0];
const COLOR_OLIVE_JACKET: [f32; 4] = [0.46, 0.52, 0.33, 1.0];
const COLOR_CRISP_WHITE: [f32; 4] = [0.97, 0.97, 0.95, 1.0];
const COLOR_CHARCOAL_JEANS: [f32; 4] = [0.24, 0.26, 0.29, 1.0];
const COLOR_CHARCOAL_CUFF: [f32; 4] = [0.38, 0.40, 0.44, 1.0];
const COLOR_BOOT_BROWN: [f32; 4] = [0.56, 0.36, 0.21, 1.0];
const COLOR_BOOT_COLLAR: [f32; 4] = [0.40, 0.25, 0.14, 1.0];
const COLOR_HEADPHONE_CHARCOAL: [f32; 4] = [0.24, 0.25, 0.29, 1.0];
const COLOR_HEADPHONE_PAD: [f32; 4] = [0.14, 0.15, 0.18, 1.0];
const COLOR_HEADPHONE_CAP: [f32; 4] = [0.18, 0.19, 0.23, 1.0];

// 5) Sunglasses Casual Guy
const COLOR_SPIKY_HAIR: [f32; 4] = [0.42, 0.25, 0.14, 1.0];
const COLOR_SUNGLASSES_FRAME: [f32; 4] = [0.11, 0.11, 0.13, 1.0];
const COLOR_SUNGLASSES_LENS: [f32; 4] = [0.06, 0.06, 0.08, 0.92];
const COLOR_TEAL_TEE: [f32; 4] = [0.24, 0.62, 0.72, 1.0];
const COLOR_CARGO_KHAKI: [f32; 4] = [0.68, 0.59, 0.44, 1.0];
const COLOR_GREY_SNEAKER: [f32; 4] = [0.48, 0.48, 0.46, 1.0];
const COLOR_CREAM_SOLE: [f32; 4] = [0.94, 0.92, 0.86, 1.0];

// 6) Ponytail Overalls Girl
const COLOR_PONYTAIL_HAIR: [f32; 4] = [0.45, 0.27, 0.17, 1.0];
const COLOR_CREAM_TEE: [f32; 4] = [0.97, 0.94, 0.88, 1.0];
const COLOR_CORAL_STRIPE: [f32; 4] = [0.93, 0.45, 0.33, 1.0];
const COLOR_OVERALLS_DENIM: [f32; 4] = [0.31, 0.49, 0.70, 1.0];
const COLOR_CANVAS_WHITE: [f32; 4] = [0.96, 0.96, 0.95, 1.0];
const COLOR_SNEAKER_RED_STRIPE: [f32; 4] = [0.84, 0.24, 0.22, 1.0];

// ---------------------------------------------------------------------------
// Sculpting dimension constants
// ---------------------------------------------------------------------------

const SWEATER_RIB_COUNT: usize = 16;
const SWEATER_RIB_RADIUS_M: f32 = 0.0085;
const SWEATER_CUFF_RADIUS_M: f32 = 0.056;

const TOTE_WIDTH_M: f32 = 0.186;
const TOTE_HEIGHT_M: f32 = 0.218;
const TOTE_DEPTH_M: f32 = 0.106;
const TOTE_HANDLE_DROP_M: f32 = 0.088;
const TOTE_YAW_RAD: f32 = 0.18;

const BEANIE_RIB_COUNT: usize = 14;
const TEEN_HIGHTOP_COLLAR_R_M: f32 = 0.056;
const TEEN_HIGHTOP_COLLAR_H_M: f32 = 0.052;
const TEEN_SHOE_ANKLE_Z_OFFSET_M: f32 = 0.029;
const TEEN_SHOE_YAW_RAD: f32 = 0.10;

const HEADPHONE_ARC_POINTS: usize = 11;
const HEADPHONE_NECK_RX_M: f32 = 0.122;
const HEADPHONE_NECK_RZ_M: f32 = 0.118;
const HEADPHONE_BAND_RADIUS_M: f32 = 0.015;
const HEADPHONE_CUP_RX_M: f32 = 0.058;
const HEADPHONE_CUP_RY_M: f32 = 0.036;
const HEADPHONE_CUP_RZ_M: f32 = 0.068;

const CARGO_POCKET_WIDTH_M: f32 = 0.030;
const CARGO_POCKET_HEIGHT_M: f32 = 0.086;
const CARGO_POCKET_DEPTH_M: f32 = 0.082;

const SLEEVE_STRIPE_RADIUS_M: f32 = 0.057;
const SNEAKER_STRIPE_HEIGHT_M: f32 = 0.011;

// ---------------------------------------------------------------------------
// Public Sheet 3 character builders
// ---------------------------------------------------------------------------

/// Build the Lavender Sweater Shopper (Reference Sheet 3, Top-Left).
pub fn build_lavender_shopper() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Adult,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: COLOR_LAVENDER_KNIT,
        pants_color: COLOR_MEDIUM_DENIM,
        pants_accent_color: Some(COLOR_DENIM_CUFF),
        pants_style: PantsStyle::CuffedJeans,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: COLOR_LILAC_SNEAKER,
        shoe_accent_color: COLOR_WHITE_SOLE,
        socks_color: None,
        // Left hand (+X / viewer right) holds the shopping tote bag; right arm (-X) relaxed.
        left_arm: ArmPoseSpec::holding_side(SleeveLength::Long),
        right_arm: ArmPoseSpec::relaxed(SleeveLength::Long),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::Grin,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_SHOPPER_BROW,
            eyelashes: true,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(COLOR_LAVENDER_RIB),
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::WavyBob, COLOR_SHOPPER_HAIR);
    add_ribbed_sweater_details(&mut set, &rig, COLOR_LAVENDER_KNIT, COLOR_LAVENDER_RIB);
    set.with_bone(PersonBone::ForearmL, |set| {
        add_canvas_tote_bag(set, rig.left_hand_pos);
    });
    set.ground_to_zero();
    set
}

/// Build the Mustard Hoodie Teen (Reference Sheet 3, Top-Center).
pub fn build_mustard_hoodie_teen() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Teen,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: COLOR_MUSTARD_HOODIE,
        pants_color: COLOR_NAVY_SHORTS,
        pants_accent_color: None,
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: COLOR_NAVY_SNEAKER,
        shoe_accent_color: COLOR_WHITE_SOLE,
        socks_color: Some(COLOR_CREAM_SOCK),
        // Right hand (-X / viewer left) tucked toward hoodie pocket; left arm (+X) relaxed.
        left_arm: ArmPoseSpec::relaxed(SleeveLength::Long),
        right_arm: ArmPoseSpec::pocket(SleeveLength::Long),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_TEEN_HAIR,
            eyelashes: false,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(COLOR_MUSTARD_RIB),
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::ShortUnderHat, COLOR_TEEN_HAIR);
    add_tousled_beanie_bangs(&mut set, &rig, COLOR_TEEN_HAIR);
    add_hat(
        &mut set,
        &rig,
        HatStyle::RibbedBeanie {
            color: COLOR_BEANIE_NAVY,
            cuff_color: COLOR_BEANIE_CUFF,
        },
    );
    add_beanie_cuff_ribs(&mut set, &rig, COLOR_BEANIE_NAVY);
    add_hoodie_pocket_and_strings(&mut set, &rig, COLOR_MUSTARD_HOODIE, COLOR_CREAM_STRING);
    add_hoodie_draped_back_hood(&mut set, &rig, COLOR_MUSTARD_HOODIE);
    add_high_top_sneaker_collars(&mut set, &rig, COLOR_NAVY_SNEAKER, COLOR_WHITE_SOLE);
    set.ground_to_zero();
    set
}

/// Build the Vest Grandpa (Reference Sheet 3, Top-Right).
pub fn build_vest_grandpa() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    // Warm welcoming storyteller gesture: elbows bent forward ~85 deg with upturned open palms!
    let left_arm = ArmPoseSpec {
        shoulder_pitch_rad: 0.12,
        shoulder_abduct_rad: 0.40,
        elbow_bend_rad: 1.52,
        forearm_inward_rad: -0.20,
        sleeve: SleeveLength::Long,
        hand: HandPose::OpenPalmUp,
        sleeve_color_override: None,
    };
    let right_arm = ArmPoseSpec {
        shoulder_pitch_rad: 0.08,
        shoulder_abduct_rad: 0.44,
        elbow_bend_rad: 1.44,
        forearm_inward_rad: -0.38,
        sleeve: SleeveLength::Long,
        hand: HandPose::OpenPalmUp,
        sleeve_color_override: None,
    };

    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Elder,
        skin_color: SKIN_FAIR,
        torso_color: COLOR_SAGE_SHIRT,
        pants_color: COLOR_KHAKI_SLACKS,
        pants_accent_color: None,
        pants_style: PantsStyle::Slacks,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Loafer,
        shoe_color: COLOR_LOAFER_BROWN,
        shoe_accent_color: COLOR_DARK_SOLE,
        socks_color: None,
        left_arm,
        right_arm,
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_SILVER_HAIR,
            eyelashes: false,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::CombedSidePart, COLOR_SILVER_HAIR);
    add_glasses(
        &mut set,
        &rig,
        GlassesStyle::RoundWireGlasses,
        COLOR_GRANDPA_WIRE,
    );
    add_collar(&mut set, &rig, COLOR_SAGE_SHIRT);
    add_buttoned_vest(&mut set, &rig, COLOR_TWEED_VEST, COLOR_VEST_BUTTON);
    add_vest_vneck_and_welt_pockets(&mut set, &rig, COLOR_TWEED_VEST, COLOR_SAGE_SHIRT);
    add_loafer_straps(&mut set, &rig, COLOR_LOAFER_BROWN);
    set.ground_to_zero();
    set
}

/// Build the Headphone Girl (Reference Sheet 3, Bottom-Left).
pub fn build_headphone_girl() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Teen,
        skin_color: SKIN_BROWN,
        torso_color: COLOR_OLIVE_JACKET,
        pants_color: COLOR_CHARCOAL_JEANS,
        pants_accent_color: Some(COLOR_CHARCOAL_CUFF),
        pants_style: PantsStyle::CuffedJeans,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::WorkBoot,
        shoe_color: COLOR_BOOT_BROWN,
        shoe_accent_color: COLOR_BOOT_COLLAR,
        socks_color: None,
        left_arm: ArmPoseSpec::relaxed(SleeveLength::Long),
        right_arm: ArmPoseSpec::relaxed(SleeveLength::Long),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::Grin,
            eye_color: COLOR_DARK_IRIS,
            eyebrow_color: COLOR_AFRO_HAIR,
            eyelashes: true,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(shade_color(COLOR_OLIVE_JACKET, 0.88)),
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(
        &mut set,
        &rig,
        HairStyle::VoluminousAfroCurls,
        COLOR_AFRO_HAIR,
    );
    add_organic_afro_curl_layers(&mut set, &rig, COLOR_AFRO_HAIR);
    add_earrings(&mut set, &rig, true, COLOR_GOLD_METAL);
    add_open_jacket_lapels(
        &mut set,
        &rig,
        COLOR_OLIVE_JACKET,
        COLOR_CRISP_WHITE,
        LapelStyle::UtilityJacket,
    );
    add_utility_jacket_details(&mut set, &rig, COLOR_OLIVE_JACKET);
    add_neck_headphones(&mut set, &rig);
    add_boot_lace_accents(&mut set, &rig, COLOR_BOOT_COLLAR);
    set.ground_to_zero();
    set
}

/// Build the Sunglasses Casual Guy (Reference Sheet 3, Bottom-Center).
pub fn build_sunglasses_guy() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::StockyAdult,
        skin_color: SKIN_PEACH,
        torso_color: COLOR_TEAL_TEE,
        pants_color: COLOR_CARGO_KHAKI,
        pants_accent_color: None,
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: COLOR_GREY_SNEAKER,
        shoe_accent_color: COLOR_CREAM_SOLE,
        socks_color: Some(COLOR_CREAM_SOCK),
        // Left hand (+X / viewer right) raised giving a hearty thumbs-up; right arm (-X) relaxed.
        left_arm: ArmPoseSpec::thumbs_up(SleeveLength::Short),
        right_arm: ArmPoseSpec::relaxed(SleeveLength::Short),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_SPIKY_HAIR,
            eyelashes: false,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(shade_color(COLOR_TEAL_TEE, 0.94)),
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::SpikyShort, COLOR_SPIKY_HAIR);
    add_sleek_forehead_sunglasses(
        &mut set,
        &rig,
        COLOR_SUNGLASSES_FRAME,
        COLOR_SUNGLASSES_LENS,
    );
    add_crew_neck_collar(&mut set, &rig, shade_color(COLOR_TEAL_TEE, 0.90), 0.018);
    add_cargo_shorts_pockets(&mut set, &rig, COLOR_CARGO_KHAKI);
    set.ground_to_zero();
    set
}

/// Build the Ponytail Overalls Girl (Reference Sheet 3, Bottom-Right).
pub fn build_ponytail_overalls_girl() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let mut left_arm = ArmPoseSpec::relaxed(SleeveLength::Short);
    left_arm.shoulder_abduct_rad = 0.36;

    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Teen,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: COLOR_CREAM_TEE,
        pants_color: COLOR_OVERALLS_DENIM,
        pants_accent_color: Some(COLOR_DENIM_CUFF),
        pants_style: PantsStyle::Overalls,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: COLOR_CANVAS_WHITE,
        shoe_accent_color: COLOR_WHITE_SOLE,
        socks_color: Some(COLOR_CANVAS_WHITE),
        // Right arm (-X / viewer left) raised waving happily; left arm (+X) relaxed slightly out.
        left_arm,
        right_arm: ArmPoseSpec::waving(SleeveLength::Short),
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: COLOR_PONYTAIL_HAIR,
            eyelashes: true,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        ..CharacterBaseSpec::default()
    };

    let rig = build_base_character(&mut set, &spec);
    add_right_side_high_ponytail(&mut set, &rig, COLOR_PONYTAIL_HAIR, COLOR_CORAL_STRIPE);
    add_upper_striped_tee_bands(&mut set, &rig, COLOR_CORAL_STRIPE);
    add_striped_short_sleeves(&mut set, &rig, COLOR_CORAL_STRIPE);
    add_overalls_bib_and_straps(&mut set, &rig, COLOR_OVERALLS_DENIM, COLOR_GOLD_METAL);
    add_overalls_hip_buttons(&mut set, &rig, COLOR_GOLD_METAL);
    add_sneaker_red_stripe(&mut set, &rig, COLOR_SNEAKER_RED_STRIPE);
    set.ground_to_zero();
    set
}

// ---------------------------------------------------------------------------
// Bespoke garment & prop sculpting helpers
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
fn rotate_y_offset(offset: [f32; 3], yaw_rad: f32) -> [f32; 3] {
    let (sy, cy) = yaw_rad.sin_cos();
    [
        offset[0] * cy + offset[2] * sy,
        offset[1],
        -offset[0] * sy + offset[2] * cy,
    ]
}

fn ellipse_ring_xz(y: f32, hw: f32, hd: f32, cz: f32, segs: usize) -> Vec<[f32; 3]> {
    let mut ring = Vec::with_capacity(segs);
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        ring.push([ca * hw, y, cz + sa * hd]);
    }
    ring
}

fn add_crew_neck_collar(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    color: [f32; 4],
    tube_radius_m: f32,
) {
    let major_r = rig.torso_half_width * 0.42;
    add_torus(
        &mut set.matte,
        [0.0, rig.neck_pos[1] - 0.004, 0.004],
        major_r,
        tube_radius_m,
        20,
        7,
        [0.14, 0.0, 0.0],
        color,
    );
}

/// Chunky ribbed knit texture ridges, crew-neck collar, and thick ribbed wrist cuffs.
fn add_ribbed_sweater_details(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    knit_color: [f32; 4],
    rib_color: [f32; 4],
) {
    add_crew_neck_collar(set, rig, rib_color, 0.024);

    let (y_bot, hw_bot, hd_bot, cz_bot) = torso_ellipse_at(rig, 0.21);
    let (y_mid, hw_mid, hd_mid, cz_mid) = torso_ellipse_at(rig, 0.54);
    let (y_top, hw_top, hd_top, cz_top) = torso_ellipse_at(rig, 0.85);
    let highlight = shade_color(knit_color, 1.04);

    for i in 0..SWEATER_RIB_COUNT {
        let angle = (i as f32 / SWEATER_RIB_COUNT as f32) * TAU;
        let (sa, ca) = angle.sin_cos();
        let col = if i % 2 == 0 { highlight } else { rib_color };
        let p0 = [ca * (hw_bot + 0.005), y_bot, cz_bot + sa * (hd_bot + 0.005)];
        let p1 = [ca * (hw_mid + 0.006), y_mid, cz_mid + sa * (hd_mid + 0.006)];
        let p2 = [ca * (hw_top + 0.005), y_top, cz_top + sa * (hd_top + 0.005)];
        add_tube_path(
            &mut set.matte,
            &[p0, p1, p2],
            SWEATER_RIB_RADIUS_M,
            6,
            false,
            true,
            col,
        );
    }

    for (elbow, hand) in [
        (rig.left_elbow_pos, rig.left_hand_pos),
        (rig.right_elbow_pos, rig.right_hand_pos),
    ] {
        let cuff_start = lerp3(elbow, hand, 0.56);
        let cuff_end = lerp3(elbow, hand, 0.72);
        add_cylinder_between(
            &mut set.matte,
            cuff_start,
            cuff_end,
            SWEATER_CUFF_RADIUS_M,
            12,
            true,
            rib_color,
        );
        // Subtle knit cuff edge ring right before the wrist
        add_cylinder_between(
            &mut set.matte,
            lerp3(elbow, hand, 0.69),
            lerp3(elbow, hand, 0.74),
            SWEATER_CUFF_RADIUS_M * 1.04,
            12,
            true,
            shade_color(rib_color, 0.94),
        );
    }
}

/// Cream-and-tan canvas shopping tote bag hanging cleanly from `hand_pos` by twin cloth loop handles.
fn add_canvas_tote_bag(set: &mut PersonMeshSet, hand_pos: [f32; 3]) {
    let bag_top_y = hand_pos[1] - TOTE_HANDLE_DROP_M;
    let bag_center = [
        hand_pos[0] + 0.022,
        bag_top_y - TOTE_HEIGHT_M * 0.5,
        hand_pos[2] + 0.006,
    ];
    let rot = [0.0, TOTE_YAW_RAD, 0.0];

    // Main cream canvas upper bag body
    add_rounded_box(
        &mut set.matte,
        bag_center,
        [TOTE_WIDTH_M, TOTE_HEIGHT_M, TOTE_DEPTH_M],
        0.016,
        2,
        rot,
        COLOR_TOTE_CREAM,
    );

    // Reinforced tan bottom base panel wrapping the lower third of the tote
    let base_h = TOTE_HEIGHT_M * 0.34;
    add_rounded_box(
        &mut set.matte,
        [
            bag_center[0],
            bag_center[1] - TOTE_HEIGHT_M * 0.5 + base_h * 0.5,
            bag_center[2],
        ],
        [TOTE_WIDTH_M + 0.006, base_h, TOTE_DEPTH_M + 0.006],
        0.014,
        2,
        rot,
        COLOR_TOTE_TAN,
    );

    // Stitched top rim collar + dark recessed interior opening
    add_rounded_box(
        &mut set.matte,
        [bag_center[0], bag_top_y - 0.008, bag_center[2]],
        [TOTE_WIDTH_M + 0.005, 0.018, TOTE_DEPTH_M + 0.005],
        0.007,
        1,
        rot,
        shade_color(COLOR_TOTE_CREAM, 0.95),
    );
    add_rounded_box(
        &mut set.matte,
        [bag_center[0], bag_top_y + 0.001, bag_center[2]],
        [TOTE_WIDTH_M * 0.84, 0.008, TOTE_DEPTH_M * 0.68],
        0.003,
        1,
        rot,
        COLOR_TOTE_INTERIOR,
    );

    // Twin curved cloth loop handles rising from front & back bag rim up into the gripped hand
    let handle_dx = TOTE_WIDTH_M * 0.28;
    let handle_dz = TOTE_DEPTH_M * 0.42;
    for face_sign in [-1.0_f32, 1.0] {
        let a_loc = rotate_y_offset([-handle_dx, 0.0, face_sign * handle_dz], TOTE_YAW_RAD);
        let b_loc = rotate_y_offset([handle_dx, 0.0, face_sign * handle_dz], TOTE_YAW_RAD);
        let p_a = [
            bag_center[0] + a_loc[0],
            bag_top_y - 0.006,
            bag_center[2] + a_loc[2],
        ];
        let p_b = [
            bag_center[0] + b_loc[0],
            bag_top_y - 0.006,
            bag_center[2] + b_loc[2],
        ];
        let p_mid_a = [
            (p_a[0] + hand_pos[0]) * 0.5,
            bag_top_y + TOTE_HANDLE_DROP_M * 0.58,
            (p_a[2] + hand_pos[2]) * 0.5 + face_sign * 0.008,
        ];
        let p_grip_a = [
            hand_pos[0] - 0.012,
            hand_pos[1] + 0.006,
            hand_pos[2] + face_sign * 0.011,
        ];
        let p_grip_b = [
            hand_pos[0] + 0.012,
            hand_pos[1] + 0.006,
            hand_pos[2] + face_sign * 0.011,
        ];
        let p_mid_b = [
            (p_b[0] + hand_pos[0]) * 0.5,
            bag_top_y + TOTE_HANDLE_DROP_M * 0.58,
            (p_b[2] + hand_pos[2]) * 0.5 + face_sign * 0.008,
        ];
        add_tube_path(
            &mut set.matte,
            &[p_a, p_mid_a, p_grip_a, p_grip_b, p_mid_b, p_b],
            0.0095,
            7,
            false,
            true,
            COLOR_TOTE_CREAM,
        );
    }
}

/// Extra tousled bangs peeking playfully beneath the front cuff of the teen's beanie.
fn add_tousled_beanie_bangs(set: &mut PersonMeshSet, rig: &CharacterRig, hair_color: [f32; 4]) {
    let r = rig.head_radius;
    let hi = shade_color(hair_color, 1.12);
    let tufts: [(f32, f32, f32, f32); 3] = [
        (-0.24, 0.56, -0.34, 0.36),
        (0.04, 0.58, -0.04, 0.37),
        (0.30, 0.55, 0.42, 0.35),
    ];
    for (idx, (x0, y0, x1, y1)) in tufts.into_iter().enumerate() {
        let (p0, _) = head_surface_point(rig, x0, y0, r * 0.02);
        let (p1, _) = head_surface_point(rig, x1, y1, r * 0.055);
        add_variable_tube_path(
            &mut set.matte,
            &[
                (p0, r * 0.125, hair_color),
                (
                    lerp3(p0, p1, 0.55),
                    r * 0.095,
                    if idx == 1 { hi } else { hair_color },
                ),
                (p1, r * 0.032, hi),
            ],
            7,
            true,
        );
    }
}

/// Subtle vertical ribbed knit ridges around the navy beanie cuff.
fn add_beanie_cuff_ribs(set: &mut PersonMeshSet, rig: &CharacterRig, beanie_color: [f32; 4]) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let base_y = c[1] + r * 0.47;
    let rib_col = shade_color(beanie_color, 1.08);
    let cuff_r = r * 1.16;

    for i in 0..BEANIE_RIB_COUNT {
        let a = (i as f32 / BEANIE_RIB_COUNT as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        let tilt_y = -sa * 0.14 * r;
        let p0 = [
            c[0] + ca * cuff_r,
            base_y + tilt_y - r * 0.04,
            c[2] - r * 0.05 + sa * cuff_r,
        ];
        let p1 = [
            c[0] + ca * (cuff_r * 0.96),
            base_y + tilt_y + r * 0.18,
            c[2] - r * 0.05 + sa * (cuff_r * 0.96),
        ];
        add_capsule_between(&mut set.matte, p0, p1, 0.0085, 6, 2, rib_col);
    }
}

/// Soft draped hood fold behind the teen's neck plus crisp kangaroo pocket opening shadows.
fn add_hoodie_draped_back_hood(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    hoodie_color: [f32; 4],
) {
    let (top_y, hw, hd, cz) = torso_ellipse_at(rig, 0.86);
    add_sphere(
        &mut set.matte,
        [0.0, top_y - 0.015, cz - hd - 0.024],
        [hw * 0.72, 0.072, 0.056],
        14,
        8,
        [0.18, 0.0, 0.0],
        shade_color(hoodie_color, 0.92),
    );

    // Subtle shaded side pocket entry trim bars on the front kangaroo pocket
    let (py, phw, phd, pcz) = torso_ellipse_at(rig, 0.28);
    let slit_col = shade_color(hoodie_color, 0.76);
    for side in [-1.0_f32, 1.0] {
        let p0 = [
            side * phw * 0.56,
            py + rig.torso_height * 0.08,
            pcz + phd + 0.032,
        ];
        let p1 = [
            side * phw * 0.62,
            py - rig.torso_height * 0.08,
            pcz + phd + 0.028,
        ];
        add_capsule_between(&mut set.matte, p0, p1, 0.008, 6, 2, slit_col);
    }
}

/// Navy-and-white high-top ankle collars rising cleanly above the teen's base sneakers.
fn add_high_top_sneaker_collars(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    shoe_color: [f32; 4],
    trim_color: [f32; 4],
) {
    for (foot, yaw) in [
        (rig.left_foot_pos, TEEN_SHOE_YAW_RAD),
        (rig.right_foot_pos, -TEEN_SHOE_YAW_RAD),
    ] {
        let collar_pos = [
            foot[0],
            foot[1] + 0.094,
            foot[2] - TEEN_SHOE_ANKLE_Z_OFFSET_M,
        ];
        add_cylinder(
            &mut set.matte,
            collar_pos,
            TEEN_HIGHTOP_COLLAR_R_M,
            TEEN_HIGHTOP_COLLAR_R_M * 1.04,
            TEEN_HIGHTOP_COLLAR_H_M,
            14,
            [0.0, yaw, 0.0],
            true,
            true,
            shoe_color,
        );
        add_torus(
            &mut set.matte,
            [
                collar_pos[0],
                collar_pos[1] + TEEN_HIGHTOP_COLLAR_H_M * 0.48,
                collar_pos[2],
            ],
            TEEN_HIGHTOP_COLLAR_R_M * 0.98,
            0.009,
            14,
            6,
            [0.0, yaw, 0.0],
            trim_color,
        );
    }
}

/// Tailored V-neck opening, tweed V-piping, and twin lower welt pockets on Grandpa's vest.
fn add_vest_vneck_and_welt_pockets(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    vest_color: [f32; 4],
    shirt_color: [f32; 4],
) {
    let (y_top, hw_top, hd_top, cz_top) = torso_ellipse_at(rig, 0.88);
    let (y_v, hw_v, hd_v, cz_v) = torso_ellipse_at(rig, 0.72);
    let (y_pock, hw_p, hd_p, cz_p) = torso_ellipse_at(rig, 0.28);

    // Visible sage-green collared shirt V-opening nestled cleanly at upper chest
    add_rounded_box(
        &mut set.matte,
        [
            0.0,
            (y_top + y_v) * 0.5 + 0.010,
            (cz_top + hd_top + cz_v + hd_v) * 0.5 + 0.015,
        ],
        [hw_top * 0.48, (y_top - y_v) * 1.05, 0.018],
        0.007,
        1,
        [0.16, 0.0, 0.0],
        shirt_color,
    );

    // Twin angled tweed V-neck trim strips framing the shirt collar down to the top button
    let trim_col = shade_color(vest_color, 0.86);
    let v_apex = [0.0, y_v - 0.004, cz_v + hd_v + 0.022];
    for side in [-1.0_f32, 1.0] {
        let v_shoulder = [side * hw_top * 0.42, y_top + 0.006, cz_top + hd_top + 0.018];
        add_capsule_between(&mut set.matte, v_apex, v_shoulder, 0.012, 7, 2, trim_col);

        // Lower front welt pockets
        add_rounded_box(
            &mut set.matte,
            [side * hw_p * 0.48, y_pock, cz_p + hd_p + 0.018],
            [hw_v * 0.46, 0.022, 0.014],
            0.005,
            1,
            [0.0, side * 0.28, 0.0],
            trim_col,
        );
    }
}

/// Subtle glossy penny-loafer saddle straps on Grandpa's brown loafers.
fn add_loafer_straps(set: &mut PersonMeshSet, rig: &CharacterRig, loafer_color: [f32; 4]) {
    let strap_col = shade_color(loafer_color, 0.82);
    for (foot, yaw) in [
        (rig.left_foot_pos, TEEN_SHOE_YAW_RAD),
        (rig.right_foot_pos, -TEEN_SHOE_YAW_RAD),
    ] {
        add_rounded_box(
            &mut set.glossy,
            [foot[0], foot[1] + 0.074, foot[2] + 0.016],
            [0.084, 0.015, 0.036],
            0.005,
            1,
            [0.14, yaw, 0.0],
            strap_col,
        );
    }
}

/// Organic varied-size secondary curl clusters breaking up uniform spheres on Headphone Girl's hair.
fn add_organic_afro_curl_layers(set: &mut PersonMeshSet, rig: &CharacterRig, hair_color: [f32; 4]) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let hi = shade_color(hair_color, 1.22);
    let mid = shade_color(hair_color, 1.06);
    let lo = shade_color(hair_color, 0.82);

    // Varied crown, hairline, and outer halo curl tufts (keeping earlobes/gold hoops clearly visible!)
    let tufts: [([f32; 3], [f32; 3], u8); 24] = [
        // Upper crown & forehead-framing wispy curls
        ([-0.34, 1.12, 0.24], [0.22, 0.18, 0.20], 0),
        ([0.06, 1.18, 0.18], [0.24, 0.20, 0.22], 1),
        ([0.42, 1.08, 0.22], [0.20, 0.17, 0.19], 2),
        ([-0.68, 0.94, 0.28], [0.21, 0.18, 0.19], 1),
        ([0.70, 0.92, 0.26], [0.22, 0.19, 0.20], 0),
        ([-0.20, 0.82, 0.64], [0.16, 0.14, 0.15], 0),
        ([0.22, 0.84, 0.62], [0.17, 0.14, 0.15], 1),
        ([-0.54, 0.72, 0.56], [0.17, 0.15, 0.16], 2),
        ([0.56, 0.70, 0.54], [0.16, 0.14, 0.15], 0),
        // Lush asymmetric outer side halo curls
        ([-1.18, 0.54, 0.14], [0.22, 0.19, 0.20], 0),
        ([1.20, 0.50, 0.12], [0.20, 0.18, 0.19], 1),
        ([-1.28, 0.14, 0.08], [0.19, 0.17, 0.18], 2),
        ([1.26, 0.18, 0.10], [0.23, 0.19, 0.20], 0),
        ([-1.14, -0.02, 0.30], [0.16, 0.14, 0.15], 1),
        ([1.14, 0.02, 0.28], [0.16, 0.14, 0.15], 2),
        // Lower cascading curls behind ears (clearing front gold hoop earrings)
        ([-1.16, -0.44, -0.22], [0.22, 0.18, 0.20], 0),
        ([1.18, -0.42, -0.20], [0.21, 0.19, 0.20], 1),
        ([-0.92, -0.64, -0.34], [0.20, 0.17, 0.19], 2),
        ([0.94, -0.62, -0.32], [0.19, 0.17, 0.18], 0),
        // Smaller accent coils along the upper-outer silhouette
        ([-0.94, 0.78, -0.14], [0.17, 0.15, 0.16], 0),
        ([0.96, 0.76, -0.12], [0.18, 0.15, 0.16], 2),
        ([-0.54, 1.06, -0.34], [0.21, 0.18, 0.20], 1),
        ([0.52, 1.08, -0.32], [0.22, 0.19, 0.20], 0),
        ([0.0, 1.12, -0.46], [0.24, 0.20, 0.22], 2),
    ];

    for (idx, (off, rad, shade_idx)) in tufts.into_iter().enumerate() {
        let col = match shade_idx {
            0 => hi,
            1 => mid,
            _ => lo,
        };
        let tilt = [
            0.12 * ((idx % 3) as f32 - 1.0),
            0.20 * ((idx % 2) as f32 - 0.5),
            0.15 * ((idx % 4) as f32 - 1.5),
        ];
        add_sphere(
            &mut set.matte,
            [c[0] + off[0] * r, c[1] + off[1] * r, c[2] + off[2] * r],
            [rad[0] * r, rad[1] * r, rad[2] * r],
            10,
            6,
            tilt,
            col,
        );
    }
}

/// Extra utility jacket hip pockets, collar flaps, and brass snap buttons for Headphone Girl.
fn add_utility_jacket_details(set: &mut PersonMeshSet, rig: &CharacterRig, jacket_color: [f32; 4]) {
    let (y_hip, hw_h, hd_h, cz_h) = torso_ellipse_at(rig, 0.24);
    let pocket_col = shade_color(jacket_color, 0.88);

    for side in [-1.0_f32, 1.0] {
        // Lower side hip utility pockets
        add_rounded_box(
            &mut set.matte,
            [side * hw_h * 0.62, y_hip, cz_h + hd_h + 0.016],
            [0.068, 0.068, 0.018],
            0.006,
            1,
            [0.0, side * 0.40, 0.0],
            pocket_col,
        );

        // Brass snap buttons along front jacket placket
        for k in 0..3 {
            let fy = 0.26 + k as f32 * 0.22;
            let (by, bhw, bhd, bcz) = torso_ellipse_at(rig, fy);
            add_sphere(
                &mut set.metal,
                [side * (bhw * 0.34 + 0.018), by, bcz + bhd + 0.028],
                [0.008; 3],
                7,
                4,
                [0.0; 3],
                COLOR_GOLD_METAL,
            );
        }
    }
}

/// Prominent chunky charcoal-and-silver over-ear headphones resting boldly on top of the jacket collar.
fn add_neck_headphones(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let ny = rig.neck_pos[1];
    let mut band_pts = Vec::with_capacity(HEADPHONE_ARC_POINTS);
    let mut pad_pts = Vec::with_capacity(7);

    for i in 0..HEADPHONE_ARC_POINTS {
        let t = i as f32 / (HEADPHONE_ARC_POINTS - 1) as f32;
        // Sweep from front-left (+X, +Z) around the back (-Z) to front-right (-X, +Z).
        let a = 0.64 - t * (PI + 1.28);
        let (sa, ca) = a.sin_cos();
        let back_lift = (-sa).max(0.0) * 0.022;
        let pt = [
            ca * HEADPHONE_NECK_RX_M,
            ny + 0.008 + back_lift,
            sa * HEADPHONE_NECK_RZ_M,
        ];
        band_pts.push(pt);
        if (2..=8).contains(&i) {
            pad_pts.push(pt);
        }
    }

    // Bold metallic curved headband + chunky padded charcoal outer cushion
    add_tube_path(
        &mut set.metal,
        &band_pts,
        HEADPHONE_BAND_RADIUS_M,
        9,
        false,
        true,
        COLOR_SILVER_METAL,
    );
    add_tube_path(
        &mut set.matte,
        &pad_pts,
        HEADPHONE_BAND_RADIUS_M * 1.46,
        9,
        false,
        true,
        COLOR_HEADPHONE_CHARCOAL,
    );

    // Large chunky padded oval earcups sitting proudly on the front collarbones above the olive jacket
    for side in [-1.0_f32, 1.0] {
        let yoke_top = [side * 0.104, ny + 0.008, 0.068];
        let yoke_mid = [side * 0.108, ny - 0.010, 0.102];
        let cup_center = [side * 0.092, ny - 0.024, 0.128];
        let cup_rot = [0.22, side * 0.42, side * 1.15];

        // Brushed metallic slider yoke bracket connecting headband to earcup
        add_tube_path(
            &mut set.metal,
            &[yoke_top, yoke_mid, cup_center],
            0.012,
            8,
            false,
            true,
            COLOR_SILVER_METAL,
        );

        // Chunky sculpted oval charcoal earcup housing
        add_sphere(
            &mut set.matte,
            cup_center,
            [HEADPHONE_CUP_RX_M, HEADPHONE_CUP_RY_M, HEADPHONE_CUP_RZ_M],
            16,
            9,
            cup_rot,
            COLOR_HEADPHONE_CHARCOAL,
        );

        // Prominent brushed silver metallic trim bezel ring
        add_torus(
            &mut set.metal,
            [
                cup_center[0] + side * 0.012,
                cup_center[1] + 0.002,
                cup_center[2] + 0.010,
            ],
            HEADPHONE_CUP_RX_M * 0.94,
            0.010,
            18,
            7,
            cup_rot,
            COLOR_SILVER_METAL,
        );

        // Glossy outer acoustic dome cap
        add_sphere(
            &mut set.glossy,
            [
                cup_center[0] + side * 0.020,
                cup_center[1] + 0.003,
                cup_center[2] + 0.015,
            ],
            [
                HEADPHONE_CUP_RX_M * 0.66,
                HEADPHONE_CUP_RY_M * 0.56,
                HEADPHONE_CUP_RZ_M * 0.66,
            ],
            14,
            7,
            cup_rot,
            COLOR_HEADPHONE_CAP,
        );

        // Thick plush padded dark foam ear cushion resting inward toward neck/collarbone
        add_torus(
            &mut set.matte,
            [
                cup_center[0] - side * 0.016,
                cup_center[1] - 0.004,
                cup_center[2] - 0.008,
            ],
            HEADPHONE_CUP_RX_M * 0.88,
            0.019,
            18,
            8,
            cup_rot,
            COLOR_HEADPHONE_PAD,
        );
    }
}

/// Neat lace bars along the front of brown lace-up work boots.
fn add_boot_lace_accents(set: &mut PersonMeshSet, rig: &CharacterRig, lace_color: [f32; 4]) {
    for (foot, yaw) in [
        (rig.left_foot_pos, TEEN_SHOE_YAW_RAD),
        (rig.right_foot_pos, -TEEN_SHOE_YAW_RAD),
    ] {
        for (ky, kz) in [(0.072_f32, 0.020_f32), (0.092, 0.014)] {
            add_rounded_box(
                &mut set.matte,
                [foot[0], foot[1] + ky, foot[2] + kz],
                [0.056, 0.009, 0.012],
                0.003,
                1,
                [0.0, yaw, 0.0],
                lace_color,
            );
        }
    }
}

/// Sleek dark rounded Wayfarer-style sunglasses perched snugly into Sunglasses Guy's spiky hair.
fn add_sleek_forehead_sunglasses(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    frame_color: [f32; 4],
    lens_color: [f32; 4],
) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let fy = c[1] + r * 0.58;
    let fz = c[2] + r * 0.78;
    let pitch = -0.40_f32;

    for side in [-1.0_f32, 1.0] {
        let lc = [c[0] + side * r * 0.32, fy, fz - r * 0.04];
        let lens_rot = [pitch, side * 0.16, -side * 0.05];

        // Sleek rounded dark frame outer shell hugging forehead curvature
        add_rounded_box(
            &mut set.glossy,
            lc,
            [r * 0.50, r * 0.30, 0.028],
            0.022,
            2,
            lens_rot,
            frame_color,
        );
        // Dark smoke tinted lens flush in front face of frame
        add_rounded_box(
            &mut set.glass,
            [lc[0], lc[1] + 0.003, lc[2] + 0.009],
            [r * 0.40, r * 0.21, 0.018],
            0.016,
            2,
            lens_rot,
            lens_color,
        );

        // Smooth curved temple arm tucking cleanly back into the brown hair
        let t0 = [c[0] + side * r * 0.56, fy + r * 0.05, fz - r * 0.08];
        let t1 = [c[0] + side * r * 0.90, fy - r * 0.02, c[2] + r * 0.34];
        let t2 = [c[0] + side * r * 0.94, fy - r * 0.14, c[2] - r * 0.08];
        add_tube_path(
            &mut set.glossy,
            &[t0, t1, t2],
            0.009,
            6,
            false,
            true,
            frame_color,
        );
    }

    // Continuous sleek top brow bar & nose bridge linking both frames
    add_rounded_box(
        &mut set.glossy,
        [c[0], fy + r * 0.06, fz - r * 0.01],
        [r * 0.30, r * 0.068, 0.026],
        0.009,
        1,
        [pitch, 0.0, 0.0],
        frame_color,
    );
}

/// Sculpted outer-thigh cargo pockets with top flaps on Sunglasses Guy's khaki shorts.
fn add_cargo_shorts_pockets(set: &mut PersonMeshSet, rig: &CharacterRig, shorts_color: [f32; 4]) {
    let pocket_col = shade_color(shorts_color, 0.93);
    let flap_col = shade_color(shorts_color, 0.87);
    let pocket_y = rig.pelvis_pos[1] * 0.78;
    let outer_x = rig.torso_half_width * 0.85;

    for side in [-1.0_f32, 1.0] {
        let pc = [side * outer_x, pocket_y, 0.010];
        add_rounded_box(
            &mut set.matte,
            pc,
            [
                CARGO_POCKET_WIDTH_M,
                CARGO_POCKET_HEIGHT_M,
                CARGO_POCKET_DEPTH_M,
            ],
            0.008,
            1,
            [0.0, 0.0, side * 0.06],
            pocket_col,
        );
        // Folded top pocket flap
        add_rounded_box(
            &mut set.matte,
            [
                pc[0] + side * 0.004,
                pc[1] + CARGO_POCKET_HEIGHT_M * 0.34,
                pc[2],
            ],
            [
                CARGO_POCKET_WIDTH_M * 0.90,
                0.022,
                CARGO_POCKET_DEPTH_M * 1.04,
            ],
            0.005,
            1,
            [0.0, 0.0, side * 0.06],
            flap_col,
        );
    }
}

/// Bouncy high ponytail on viewer-right (`+X` / character's LEFT) with soft parted bangs
/// matching Reference Sheet 3 bottom-right (keeping waving `-X` arm completely clear).
fn add_right_side_high_ponytail(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    hair_color: [f32; 4],
    tie_color: [f32; 4],
) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let hi = shade_color(hair_color, 1.09);
    let lo = shade_color(hair_color, 0.88);

    // Smooth cranial hair cap + nape cushion
    add_sphere(
        &mut set.matte,
        [c[0], c[1] + r * 0.13, c[2] - r * 0.14],
        [r * 1.04, r * 0.98, r * 0.96],
        20,
        12,
        [0.0; 3],
        hair_color,
    );
    add_sphere(
        &mut set.matte,
        [c[0], c[1] - r * 0.24, c[2] - r * 0.42],
        [r * 0.84, r * 0.62, r * 0.62],
        16,
        9,
        [0.0; 3],
        lo,
    );

    // Soft side-parted sweeping bangs framing her forehead (parted slightly toward +X)
    add_variable_tube_path(
        &mut set.matte,
        &[
            (
                [c[0] + r * 0.24, c[1] + r * 0.82, c[2] + r * 0.56],
                r * 0.22,
                hi,
            ),
            (
                [c[0] - r * 0.22, c[1] + r * 0.68, c[2] + r * 0.68],
                r * 0.25,
                hair_color,
            ),
            (
                [c[0] - r * 0.68, c[1] + r * 0.46, c[2] + r * 0.58],
                r * 0.21,
                hair_color,
            ),
            (
                [c[0] - r * 0.92, c[1] + r * 0.12, c[2] + r * 0.30],
                r * 0.14,
                lo,
            ),
        ],
        10,
        true,
    );
    add_variable_tube_path(
        &mut set.matte,
        &[
            (
                [c[0] + r * 0.28, c[1] + r * 0.82, c[2] + r * 0.54],
                r * 0.20,
                hi,
            ),
            (
                [c[0] + r * 0.68, c[1] + r * 0.58, c[2] + r * 0.56],
                r * 0.23,
                hair_color,
            ),
            (
                [c[0] + r * 0.94, c[1] + r * 0.16, c[2] + r * 0.28],
                r * 0.16,
                lo,
            ),
        ],
        10,
        true,
    );

    // Coral scrunchie hair tie on upper `+X` (viewer-right / character's left)
    let tie_pos = [c[0] + r * 0.54, c[1] + r * 0.84, c[2] - r * 0.36];
    add_torus(
        &mut set.matte,
        tie_pos,
        r * 0.22,
        r * 0.085,
        14,
        6,
        [0.42, 0.0, -0.50],
        tie_color,
    );

    // Lush bouncy high ponytail cascading gracefully down viewer-right (`+X`) with flicked curl tip
    let stations: [([f32; 3], f32, [f32; 4]); 6] = [
        (tie_pos, r * 0.21, hair_color),
        (
            [c[0] + r * 0.90, c[1] + r * 0.92, c[2] - r * 0.40],
            r * 0.35,
            hi,
        ),
        (
            [c[0] + r * 1.16, c[1] + r * 0.50, c[2] - r * 0.36],
            r * 0.42,
            hair_color,
        ),
        (
            [c[0] + r * 1.18, c[1] - r * 0.06, c[2] - r * 0.26],
            r * 0.37,
            hair_color,
        ),
        (
            [c[0] + r * 1.08, c[1] - r * 0.50, c[2] - r * 0.16],
            r * 0.26,
            lo,
        ),
        (
            [c[0] + r * 1.30, c[1] - r * 0.62, c[2] - r * 0.06],
            r * 0.10,
            hi,
        ),
    ];
    add_variable_tube_path(&mut set.matte, &stations, 12, true);
}

/// Coral horizontal tee stripes confined cleanly above the denim overalls waistline (`f = 0.36..0.88`).
fn add_upper_striped_tee_bands(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    stripe_color: [f32; 4],
) {
    let segs = 20usize;
    let bands: [(f32, f32); 4] = [(0.36, 0.43), (0.50, 0.57), (0.64, 0.71), (0.78, 0.85)];
    for (f0, f1) in bands {
        let (y0, hw0, hd0, cz0) = torso_ellipse_at(rig, f0);
        let (y1, hw1, hd1, cz1) = torso_ellipse_at(rig, f1);
        let r0 = ellipse_ring_xz(y0, hw0 + 0.008, hd0 + 0.008, cz0, segs);
        let r1 = ellipse_ring_xz(y1, hw1 + 0.008, hd1 + 0.008, cz1, segs);
        add_lofted_sections(&mut set.matte, &[&r0, &r1], false, stripe_color);
    }
}

/// Matching coral horizontal stripes wrapping both short sleeves of the striped tee.
fn add_striped_short_sleeves(set: &mut PersonMeshSet, rig: &CharacterRig, stripe_color: [f32; 4]) {
    for (shoulder, elbow) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos),
        (rig.right_shoulder_pos, rig.right_elbow_pos),
    ] {
        for (t0, t1) in [(0.24_f32, 0.40_f32), (0.54, 0.70)] {
            let p0 = lerp3(shoulder, elbow, t0);
            let p1 = lerp3(shoulder, elbow, t1);
            add_cylinder_between(
                &mut set.matte,
                p0,
                p1,
                SLEEVE_STRIPE_RADIUS_M,
                12,
                true,
                stripe_color,
            );
        }
    }
}

/// Metallic brass side waist buttons on Ponytail Overalls Girl's denim overalls.
fn add_overalls_hip_buttons(set: &mut PersonMeshSet, rig: &CharacterRig, button_color: [f32; 4]) {
    let (wy, hw, _hd, cz) = torso_ellipse_at(rig, 0.28);
    for side in [-1.0_f32, 1.0] {
        add_cylinder(
            &mut set.metal,
            [side * (hw + 0.015), wy, cz + 0.014],
            0.014,
            0.014,
            0.010,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
            button_color,
        );
    }
}

/// Subtle crisp red foxing stripe wrapping the white canvas sneaker midsoles.
fn add_sneaker_red_stripe(set: &mut PersonMeshSet, rig: &CharacterRig, stripe_color: [f32; 4]) {
    for (foot, yaw) in [
        (rig.left_foot_pos, TEEN_SHOE_YAW_RAD),
        (rig.right_foot_pos, -TEEN_SHOE_YAW_RAD),
    ] {
        add_rounded_box(
            &mut set.matte,
            [foot[0], foot[1] + 0.030, foot[2]],
            [0.126, SNEAKER_STRIPE_HEIGHT_M, 0.219],
            0.004,
            1,
            [0.0, yaw, 0.0],
            stripe_color,
        );
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (CW winding, finite unit normals, grounding, heights)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::MeshBuffer;

    fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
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
                "{label}: invalid normal at {i}: {n:?} (len={len})"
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
            let sum_n = add3(add3(buf.normals[i0], buf.normals[i1]), buf.normals[i2]);
            let sum_len = dot3(sum_n, sum_n).sqrt().max(1e-12);
            let avg_n = [sum_n[0] / sum_len, sum_n[1] / sum_len, sum_n[2] / sum_len];
            let d = dot3(face, avg_n);
            assert!(
                d < -1e-7,
                "{label}: triangle {tri:?} is not Godot CW front-facing (dot={d})"
            );
        }
    }

    #[test]
    fn sheet3_all_six_characters_are_valid_grounded_and_proportioned() {
        let builders: [(&str, fn() -> PersonMeshSet, f32, f32); 6] = [
            ("lavender_shopper", build_lavender_shopper, 1.32, 1.65),
            ("mustard_hoodie_teen", build_mustard_hoodie_teen, 1.35, 1.68),
            ("vest_grandpa", build_vest_grandpa, 1.24, 1.56),
            ("headphone_girl", build_headphone_girl, 1.35, 1.66),
            ("sunglasses_guy", build_sunglasses_guy, 1.35, 1.68),
            (
                "ponytail_overalls_girl",
                build_ponytail_overalls_girl,
                1.32,
                1.66,
            ),
        ];

        for (name, build_fn, min_h_m, max_h_m) in builders {
            let set = build_fn();
            assert!(!set.matte.is_empty(), "{name}: matte buffer empty");
            assert!(!set.glossy.is_empty(), "{name}: glossy buffer empty");

            for (buf, ch) in set
                .buffers()
                .iter()
                .zip(["matte", "glossy", "metal", "glass"])
            {
                if !buf.is_empty() {
                    assert_valid_mesh_buffer(buf, &format!("{name}.{ch}"));
                }
            }

            let (bmin, bmax) = set.aabb().expect("non-empty character AABB");
            assert!(
                bmin[1].abs() < 1e-5,
                "{name}: expected min_y == 0.0, got {}",
                bmin[1]
            );
            let height_m = bmax[1] - bmin[1];
            assert!(
                height_m >= min_h_m && height_m <= max_h_m,
                "{name}: height {height_m:.3}m outside expected [{min_h_m}, {max_h_m}]"
            );
        }
    }

    #[test]
    fn sheet3_characters_populate_expected_special_material_channels() {
        // Vest Grandpa & Sunglasses Guy use glass lenses.
        assert!(!build_vest_grandpa().glass.is_empty());
        assert!(!build_vest_grandpa().metal.is_empty());
        assert!(!build_sunglasses_guy().glass.is_empty());

        // Headphone Girl uses metallic gold hoops, snap buttons, and silver headphone parts.
        assert!(!build_headphone_girl().metal.is_empty());

        // Ponytail Overalls Girl uses metallic brass overall buttons.
        assert!(!build_ponytail_overalls_girl().metal.is_empty());
    }

    #[test]
    fn ponytail_overalls_girl_ponytail_sweeps_toward_positive_x() {
        let set = build_ponytail_overalls_girl();
        let (bmin, bmax) = set.aabb().expect("non-empty Ponytail Overalls Girl");
        // Ponytail sweeps over +X (viewer-right / character-left) at head height.
        let high_x_extent = set
            .matte
            .positions
            .iter()
            .filter(|p| p[1] > 1.05)
            .map(|p| p[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let low_x_extent = set
            .matte
            .positions
            .iter()
            .filter(|p| p[1] > 1.05)
            .map(|p| p[0])
            .fold(f32::INFINITY, f32::min);
        assert!(
            high_x_extent > low_x_extent.abs() + 0.04,
            "expected ponytail on +X (high_x={high_x_extent:.3}, low_x={low_x_extent:.3}, aabb=({bmin:?}, {bmax:?}))"
        );
    }
}
