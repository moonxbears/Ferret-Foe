//! Stylized 3D character builders for Reference Sheet 5 (Kids & Cozy Costumes):
//!
//! 1. [`build_dino_onesie_kid`] — laughing kid in sage-green dinosaur onesie hood, tail & claw slippers
//! 2. [`build_braids_bookworm_girl`] — bespectacled braided girl in mustard cardigan & plaid skirt holding books
//! 3. [`build_paper_plane_boy`] — cheerful boy in sky-blue pom-pom beanie & striped sweater launching a paper airplane
//! 4. [`build_teddy_bear_toddler`] — chubby toddler in denim shortalls hugging a plush warm-brown teddy bear
//! 5. [`build_winter_puffer_girl`] — cozy girl in blush pom-pom beanie, scarf, mint puffer jacket & fur-trimmed boots
//! 6. [`build_superhero_cape_kid`] — heroic spiky-haired kid in rainbow tie-dye tee & billowing red superhero cape
//!
//! Pure-Rust, Godot-free geometry builders using `crate::physics::people::primitives`.
//! Coordinate convention: `+Z` forward, `+Y` up (`Y = 0.0` grounded), `+X` char LEFT / `-X` char RIGHT.

use crate::physics::people::primitives::{
    ArmPoseSpec, BodyProportion, COLOR_EYE_BROWN, COLOR_EYE_DARK, COLOR_EYE_WHITE,
    COLOR_GOLD_METAL, COLOR_SILVER_METAL, COLOR_TEETH_WHITE, COLOR_WHITE_SOLE, CharacterBaseSpec,
    CharacterRig, EyeStyle, FaceSpec, GlassesStyle, HairStyle, HandPose, HatStyle, LapelStyle,
    LegPose, MouthStyle, PantsStyle, PersonBone, PersonMeshSet, SKIN_FAIR, SKIN_LIGHT_WARM,
    ShoeStyle, SleeveLength, add_cape, add_capsule_between, add_collar, add_cylinder,
    add_cylinder_between, add_glasses, add_hair, add_hat, add_lofted_colored, add_lofted_sections,
    add_open_jacket_lapels, add_overalls_bib_and_straps, add_puffer_quilting, add_rounded_box,
    add_scarf, add_sphere, add_striped_torso_bands, add_torus, add_tube_path,
    add_variable_tube_path, blend_color, build_base_character, head_surface_point, shade_color,
    skin_torso_vertex, torso_ellipse_at,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Shared palette & geometry constants (perceptual sRGB, meters, radians)
// ---------------------------------------------------------------------------

const SKIN_KID_WARM: [f32; 4] = [0.98, 0.82, 0.72, 1.0];
const SKIN_TODDLER_WARM: [f32; 4] = [0.98, 0.84, 0.75, 1.0];
const HAIR_WARM_BROWN: [f32; 4] = [0.43, 0.25, 0.14, 1.0];
const BROW_WARM_BROWN: [f32; 4] = [0.33, 0.20, 0.12, 1.0];

// Dino Onesie Kid palette
const DINO_SAGE: [f32; 4] = [0.54, 0.76, 0.50, 1.0];
const DINO_CREST_GREEN: [f32; 4] = [0.35, 0.58, 0.33, 1.0];
const DINO_BELLY_CREAM: [f32; 4] = [0.83, 0.90, 0.69, 1.0];
const DINO_ZIPPER_GREEN: [f32; 4] = [0.44, 0.64, 0.41, 1.0];

// Braids Bookworm Girl palette
const MUSTARD_CARDIGAN: [f32; 4] = [0.86, 0.64, 0.22, 1.0];
const BLOUSE_WHITE: [f32; 4] = [0.97, 0.96, 0.93, 1.0];
const PLAID_SKIRT_TAN: [f32; 4] = [0.74, 0.56, 0.36, 1.0];
const PLAID_STRIPE_BROWN: [f32; 4] = [0.43, 0.27, 0.16, 1.0];
const PLAID_STRIPE_GOLD: [f32; 4] = [0.88, 0.72, 0.36, 1.0];
const CREAM_SOCK: [f32; 4] = [0.96, 0.94, 0.88, 1.0];
const MARY_JANE_BROWN: [f32; 4] = [0.42, 0.24, 0.14, 1.0];
const GLASSES_TORTOISE: [f32; 4] = [0.36, 0.20, 0.12, 1.0];
const BOOK_TEAL: [f32; 4] = [0.34, 0.68, 0.66, 1.0];
const BOOK_CORAL: [f32; 4] = [0.86, 0.42, 0.40, 1.0];
const BOOK_PAGE_CREAM: [f32; 4] = [0.96, 0.94, 0.86, 1.0];

// Paper-Plane Knit Boy palette
const BEANIE_SKY_BLUE: [f32; 4] = [0.28, 0.56, 0.78, 1.0];
const BEANIE_SKY_CUFF: [f32; 4] = [0.23, 0.48, 0.70, 1.0];
const BEANIE_SKY_POM: [f32; 4] = [0.33, 0.61, 0.83, 1.0];
const SWEATER_BRICK_RED: [f32; 4] = [0.79, 0.27, 0.22, 1.0];
const SWEATER_BRIGHT_BLUE: [f32; 4] = [0.24, 0.53, 0.78, 1.0];
const SWEATER_SUNNY_YELLOW: [f32; 4] = [0.95, 0.78, 0.26, 1.0];
const DENIM_JEANS_BLUE: [f32; 4] = [0.28, 0.46, 0.68, 1.0];
const SNEAKER_SLATE_BLUE: [f32; 4] = [0.33, 0.45, 0.63, 1.0];
const PAPER_PLANE_WHITE: [f32; 4] = [0.98, 0.98, 0.96, 1.0];
const PAPER_PLANE_CREASE: [f32; 4] = [0.89, 0.91, 0.94, 1.0];

// Teddy Bear Toddler palette
const TODDLER_HAIR_BROWN: [f32; 4] = [0.48, 0.30, 0.18, 1.0];
const TODDLER_TEE_YELLOW: [f32; 4] = [0.96, 0.80, 0.28, 1.0];
const TODDLER_DOT_CREAM: [f32; 4] = [0.99, 0.96, 0.86, 1.0];
const OVERALLS_DENIM_BLUE: [f32; 4] = [0.30, 0.48, 0.70, 1.0];
const TODDLER_SNEAKER_GREY: [f32; 4] = [0.50, 0.52, 0.56, 1.0];
const TEDDY_FUR_BROWN: [f32; 4] = [0.74, 0.54, 0.36, 1.0];
const TEDDY_MUZZLE_TAN: [f32; 4] = [0.89, 0.75, 0.57, 1.0];
const TEDDY_NOSE_DARK: [f32; 4] = [0.24, 0.16, 0.12, 1.0];

// Winter Puffer Girl palette
const HAIR_CHOC_BROWN: [f32; 4] = [0.38, 0.23, 0.15, 1.0];
const BEANIE_BLUSH_PINK: [f32; 4] = [0.92, 0.72, 0.74, 1.0];
const BEANIE_BLUSH_CUFF: [f32; 4] = [0.87, 0.65, 0.68, 1.0];
const BEANIE_BLUSH_POM: [f32; 4] = [0.95, 0.78, 0.79, 1.0];
const SCARF_BLUSH_PINK: [f32; 4] = [0.91, 0.70, 0.72, 1.0];
const SCARF_BLUSH_STRIPE: [f32; 4] = [0.83, 0.60, 0.63, 1.0];
const PUFFER_MINT: [f32; 4] = [0.64, 0.85, 0.78, 1.0];
const PUFFER_MINT_TRIM: [f32; 4] = [0.54, 0.76, 0.69, 1.0];
const SNOW_PANTS_MAUVE: [f32; 4] = [0.64, 0.56, 0.60, 1.0];
const WINTER_BOOT_TAUPE: [f32; 4] = [0.74, 0.62, 0.56, 1.0];
const WINTER_BOOT_SHEARLING: [f32; 4] = [0.96, 0.93, 0.87, 1.0];

// Superhero Cape Kid palette
const CAPE_HERO_RED: [f32; 4] = [0.85, 0.22, 0.20, 1.0];
const CAPE_TIE_RED: [f32; 4] = [0.74, 0.16, 0.15, 1.0];
const TIEDYE_SKY_BLUE: [f32; 4] = [0.62, 0.84, 0.96, 1.0];
const TIEDYE_CORAL_PINK: [f32; 4] = [0.96, 0.54, 0.62, 1.0];
const TIEDYE_SUNNY_YELLOW: [f32; 4] = [0.98, 0.87, 0.42, 1.0];
const TIEDYE_TURQUOISE: [f32; 4] = [0.46, 0.85, 0.82, 1.0];
const TIEDYE_LAVENDER: [f32; 4] = [0.76, 0.64, 0.92, 1.0];
const SHORTS_DENIM_BLUE: [f32; 4] = [0.30, 0.47, 0.67, 1.0];
const HERO_SNEAKER_ORANGE: [f32; 4] = [0.88, 0.56, 0.30, 1.0];
const HERO_SNEAKER_TEAL: [f32; 4] = [0.34, 0.68, 0.68, 1.0];

// Shared Kid/Toddler dimensional constants matching `primitives.rs` metrics
const KID_SHOE_H_M: f32 = 0.084;
const KID_SHOE_LEN_M: f32 = 0.180;
const KID_SHOE_W_M: f32 = 0.108;
const KID_ARM_R_M: f32 = 0.045;
const PAPER_PLANE_LEN_M: f32 = 0.295;
const PAPER_PLANE_HALF_SPAN_M: f32 = 0.118;
const PAPER_PLANE_KEEL_DEPTH_M: f32 = 0.056;
const PAPER_PLANE_BANK_RAD: f32 = 0.42;
const TEDDY_SCALE: f32 = 1.22;
const HERO_BROW_TILT_RAD: f32 = -0.22;

// ---------------------------------------------------------------------------
// Public Sheet 5 Character Builders (6 characters)
// ---------------------------------------------------------------------------

/// Build Sheet 5 Top-Left: **Dino Onesie Kid** — laughing child in a plush sage-green
/// dinosaur hood with dorsal spikes and zig-zag teeth, lime-cream belly patch, curved
/// spiked tail, and dino-claw slippers.
pub fn build_dino_onesie_kid() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Kid,
        skin_color: blend_color(SKIN_FAIR, SKIN_KID_WARM, 0.55),
        torso_color: DINO_SAGE,
        pants_color: DINO_SAGE,
        pants_accent_color: None,
        pants_style: PantsStyle::Onesie,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Slipper,
        shoe_color: shade_color(DINO_SAGE, 0.95),
        shoe_accent_color: COLOR_TEETH_WHITE,
        socks_color: None,
        // Left hand (+X / viewer right) raised playfully near giggling cheek
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.34,
            shoulder_abduct_rad: 1.18,
            elbow_bend_rad: 1.88,
            forearm_inward_rad: 0.30,
            sleeve: SleeveLength::Long,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        // Right arm (-X / viewer left) relaxed outward
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.06,
            shoulder_abduct_rad: 0.30,
            elbow_bend_rad: 0.16,
            forearm_inward_rad: 0.02,
            sleeve: SleeveLength::Long,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::SquintHappy,
            mouth: MouthStyle::OpenLaugh,
            eyebrow_color: BROW_WARM_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::ShortUnderHat, HAIR_WARM_BROWN);
    add_hat(
        &mut set,
        &rig,
        HatStyle::DinoOnesieHood {
            color: DINO_SAGE,
            crest_color: DINO_CREST_GREEN,
            tooth_color: COLOR_TEETH_WHITE,
        },
    );
    add_dino_hood_crest_and_teeth(&mut set, &rig);
    add_dino_belly_and_zipper(&mut set, &rig);
    add_dino_tail_and_back_spikes(&mut set, &rig);
    add_dino_slipper_eyes(&mut set, &rig);

    set.ground_to_zero();
    set
}

/// Build Sheet 5 Top-Center: **Braids Bookworm Girl** — smiling child with round
/// tortoiseshell glasses, twin braids, mustard knit cardigan over white collared blouse,
/// tan-and-brown plaid pleated skirt, and two stacked hardcover books hugged to her chest.
pub fn build_braids_bookworm_girl() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    // Extend skirt cleanly below the pelvis dome while keeping bare knees & cream socks visible.
    let skirt_scale = 1.26;
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Kid,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: MUSTARD_CARDIGAN,
        pants_color: PLAID_SKIRT_TAN,
        // Keep `None` so legs below the skirt stay bare skin above cream socks.
        pants_accent_color: None,
        pants_style: PantsStyle::Skirt,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Flat,
        shoe_color: MARY_JANE_BROWN,
        shoe_accent_color: shade_color(MARY_JANE_BROWN, 0.85),
        socks_color: Some(CREAM_SOCK),
        left_arm: ArmPoseSpec::hugging_chest(SleeveLength::Long),
        right_arm: ArmPoseSpec::hugging_chest(SleeveLength::Long),
        face: FaceSpec {
            eyes: EyeStyle::SquintHappy,
            mouth: MouthStyle::OpenLaugh,
            eyebrow_color: BROW_WARM_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(shade_color(MUSTARD_CARDIGAN, 0.90)),
        skirt_length_scale: skirt_scale,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::TwinBraids, HAIR_WARM_BROWN);
    add_glasses(
        &mut set,
        &rig,
        GlassesStyle::ThickRoundGlasses,
        GLASSES_TORTOISE,
    );
    add_open_jacket_lapels(
        &mut set,
        &rig,
        MUSTARD_CARDIGAN,
        BLOUSE_WHITE,
        LapelStyle::Cardigan,
    );
    add_collar(&mut set, &rig, BLOUSE_WHITE);
    add_plaid_skirt_accents(&mut set, &rig, skirt_scale);
    set.with_bone(PersonBone::Chest, |set| {
        add_stacked_books(set, &rig);
    });

    set.ground_to_zero();
    set
}

/// Build Sheet 5 Top-Right: **Paper-Plane Knit Boy** — excited kid in a chunky sky-blue
/// ribbed pom-pom beanie and red/blue/yellow multi-striped knit sweater, extending his
/// right arm (`-X` / viewer left) to launch a crisp folded white origami paper airplane.
pub fn build_paper_plane_boy() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Kid,
        skin_color: SKIN_KID_WARM,
        torso_color: SWEATER_BRICK_RED,
        pants_color: DENIM_JEANS_BLUE,
        pants_accent_color: None,
        pants_style: PantsStyle::CuffedJeans,
        leg_pose: LegPose::WideStance,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: SNEAKER_SLATE_BLUE,
        shoe_accent_color: COLOR_WHITE_SOLE,
        socks_color: Some(COLOR_WHITE_SOLE),
        // Left arm (+X / viewer right) relaxed out for balance
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.06,
            shoulder_abduct_rad: 0.42,
            elbow_bend_rad: 0.16,
            forearm_inward_rad: 0.02,
            sleeve: SleeveLength::Long,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        // Right arm (-X / viewer left) raised ~30° upward launching the paper airplane
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.24,
            shoulder_abduct_rad: 2.02,
            elbow_bend_rad: 0.28,
            forearm_inward_rad: -0.04,
            sleeve: SleeveLength::Long,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: BROW_WARM_BROWN,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(shade_color(SWEATER_BRICK_RED, 0.88)),
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::ShortUnderHat, HAIR_WARM_BROWN);
    add_tousled_beanie_bangs(&mut set, &rig, HAIR_WARM_BROWN);
    add_hat(
        &mut set,
        &rig,
        HatStyle::PomPomBeanie {
            color: BEANIE_SKY_BLUE,
            cuff_color: BEANIE_SKY_CUFF,
            pom_color: BEANIE_SKY_POM,
        },
    );
    add_beanie_knit_ribs(&mut set, &rig, BEANIE_SKY_CUFF);
    add_striped_torso_bands(
        &mut set,
        &rig,
        &[
            SWEATER_BRICK_RED,
            SWEATER_BRIGHT_BLUE,
            SWEATER_SUNNY_YELLOW,
            SWEATER_BRIGHT_BLUE,
        ],
    );
    add_knit_neck_rib(&mut set, &rig, shade_color(SWEATER_BRICK_RED, 0.90));
    add_striped_sleeve_bands(&mut set, &rig);
    set.with_bone(PersonBone::ForearmR, |set| {
        add_paper_airplane(set, &rig);
    });

    set.ground_to_zero();
    set
}

/// Build Sheet 5 Bottom-Left: **Teddy Bear Toddler** — extra-chubby toddler with soft
/// wisps of hair, yellow polka-dot tee under blue denim overalls shortalls, cream socks,
/// grey-and-white sneakers, hugging a plush warm-brown teddy bear.
pub fn build_teddy_bear_toddler() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Toddler,
        skin_color: SKIN_TODDLER_WARM,
        torso_color: TODDLER_TEE_YELLOW,
        pants_color: OVERALLS_DENIM_BLUE,
        pants_accent_color: None,
        // Shorts + overalls bib/waist overlay creates exact denim shortalls with bare knees & socks
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: TODDLER_SNEAKER_GREY,
        shoe_accent_color: COLOR_WHITE_SOLE,
        socks_color: Some(CREAM_SOCK),
        // Left arm (+X / viewer right) hugging warmly around the enlarged teddy bear
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.46,
            shoulder_abduct_rad: 0.40,
            elbow_bend_rad: 1.26,
            forearm_inward_rad: 0.42,
            sleeve: SleeveLength::Short,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        // Right arm (-X / viewer left) reaching across chest to cuddle teddy bear
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.48,
            shoulder_abduct_rad: 0.32,
            elbow_bend_rad: 1.30,
            forearm_inward_rad: 0.68,
            sleeve: SleeveLength::Short,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: shade_color(TODDLER_HAIR_BROWN, 0.82),
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::ToddlerWisps, TODDLER_HAIR_BROWN);
    add_shortalls_waist_and_dots(&mut set, &rig);
    add_overalls_bib_and_straps(&mut set, &rig, OVERALLS_DENIM_BLUE, COLOR_GOLD_METAL);
    set.with_bone(PersonBone::Chest, |set| {
        add_plush_teddy_bear(set, &rig);
    });

    set.ground_to_zero();
    set
}

/// Build Sheet 5 Bottom-Center: **Winter Puffer Girl** — rosy-cheeked child in a chunky
/// blush-pink pom-pom beanie and matching knit scarf, quilted pastel mint puffer jacket,
/// mauve snow pants, and shearling-trimmed taupe winter boots, gesturing cheerfully out.
pub fn build_winter_puffer_girl() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Kid,
        skin_color: SKIN_LIGHT_WARM,
        torso_color: PUFFER_MINT,
        pants_color: SNOW_PANTS_MAUVE,
        pants_accent_color: None,
        pants_style: PantsStyle::Slacks,
        leg_pose: LegPose::Standing,
        shoe_style: ShoeStyle::WorkBoot,
        shoe_color: WINTER_BOOT_TAUPE,
        shoe_accent_color: WINTER_BOOT_SHEARLING,
        socks_color: None,
        // Left arm (+X / viewer right) gesturing cheerfully higher & warmer with upturned palm
        left_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.40,
            shoulder_abduct_rad: 1.86,
            elbow_bend_rad: 0.72,
            forearm_inward_rad: -0.28,
            sleeve: SleeveLength::Long,
            hand: HandPose::OpenPalmUp,
            sleeve_color_override: None,
        },
        // Right arm (-X / viewer left) angled out in a friendly winter stance
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 0.08,
            shoulder_abduct_rad: 0.52,
            elbow_bend_rad: 0.16,
            forearm_inward_rad: 0.0,
            sleeve: SleeveLength::Long,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::OpenLaugh,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: BROW_WARM_BROWN,
            eyelashes: true,
            ..FaceSpec::default()
        },
        hem_trim_color: Some(PUFFER_MINT_TRIM),
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::WavyBob, HAIR_CHOC_BROWN);
    add_hat(
        &mut set,
        &rig,
        HatStyle::PomPomBeanie {
            color: BEANIE_BLUSH_PINK,
            cuff_color: BEANIE_BLUSH_CUFF,
            pom_color: BEANIE_BLUSH_POM,
        },
    );
    add_puffer_quilting(&mut set, &rig, PUFFER_MINT, COLOR_SILVER_METAL);
    add_scarf(&mut set, &rig, SCARF_BLUSH_PINK, SCARF_BLUSH_STRIPE);
    add_puffer_sleeve_baffles(&mut set, &rig);
    add_winter_boot_shearling_cuffs(&mut set, &rig);

    set.ground_to_zero();
    set
}

/// Build Sheet 5 Bottom-Right: **Superhero Cape Kid** — heroic spiky-haired kid with
/// determined angled eyebrows, vibrant pastel rainbow tie-dye t-shirt, cuffed denim
/// shorts, sporty orange/teal sneakers, billowing red cape, right fist-pump (`-X`), and
/// confident left hand on hip (`+X`).
pub fn build_superhero_cape_kid() -> PersonMeshSet {
    let mut set = PersonMeshSet::new();
    let spec = CharacterBaseSpec {
        proportion: BodyProportion::Kid,
        skin_color: SKIN_KID_WARM,
        torso_color: TIEDYE_SKY_BLUE,
        pants_color: SHORTS_DENIM_BLUE,
        pants_accent_color: None,
        pants_style: PantsStyle::Shorts,
        leg_pose: LegPose::WideStance,
        shoe_style: ShoeStyle::Sneaker,
        shoe_color: HERO_SNEAKER_ORANGE,
        shoe_accent_color: COLOR_WHITE_SOLE,
        socks_color: Some(COLOR_WHITE_SOLE),
        // Left hand (+X / viewer right) confidently planted on hip
        left_arm: ArmPoseSpec::hand_on_hip(SleeveLength::Short)
            .with_sleeve_color(TIEDYE_SUNNY_YELLOW),
        // Right arm (-X / viewer left) raised in an iconic heroic bent-elbow fist-pump at cheek height
        right_arm: ArmPoseSpec {
            shoulder_pitch_rad: 1.05,
            shoulder_abduct_rad: 1.18,
            elbow_bend_rad: 1.56,
            forearm_inward_rad: -0.82,
            sleeve: SleeveLength::Short,
            hand: HandPose::FistGrip,
            sleeve_color_override: Some(TIEDYE_TURQUOISE),
        },
        face: FaceSpec {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::Grin,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: BROW_WARM_BROWN,
            eyebrow_tilt_rad: HERO_BROW_TILT_RAD,
            ..FaceSpec::default()
        },
        hem_trim_color: None,
        skirt_length_scale: 1.0,
    };

    let rig = build_base_character(&mut set, &spec);
    add_hair(&mut set, &rig, HairStyle::SpikyShort, HAIR_WARM_BROWN);
    add_tie_dye_swirl_shirt(&mut set, &rig);
    add_cape(&mut set, &rig, CAPE_HERO_RED, CAPE_TIE_RED);
    add_cape_knot_tails(&mut set, &rig);
    add_hero_sneaker_teal_accents(&mut set, &rig);

    set.ground_to_zero();
    set
}

// ---------------------------------------------------------------------------
// Character 1 Helpers: Dino Onesie Kid
// ---------------------------------------------------------------------------

fn add_dino_hood_crest_and_teeth(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let c = rig.head_center;
    let r = rig.head_radius;

    // Prominent darker-green dorsal hood spikes peaking boldly over the top crown & left profile
    let crown_spikes: [([f32; 3], f32, f32, [f32; 3]); 4] = [
        (
            [c[0], c[1] + r * 1.36, c[2] - r * 0.04],
            r * 0.21,
            r * 0.44,
            [-0.14, 0.0, 0.0],
        ),
        (
            [c[0] - r * 0.42, c[1] + r * 1.22, c[2] - r * 0.24],
            r * 0.19,
            r * 0.40,
            [-0.22, 0.0, 0.42],
        ),
        (
            [c[0] - r * 0.86, c[1] + r * 0.86, c[2] - r * 0.34],
            r * 0.18,
            r * 0.38,
            [-0.18, 0.0, 0.88],
        ),
        (
            [c[0] - r * 1.12, c[1] + r * 0.34, c[2] - r * 0.36],
            r * 0.16,
            r * 0.34,
            [-0.14, 0.0, 1.32],
        ),
    ];
    for (pos, base_r, h, rot) in crown_spikes {
        add_cylinder(
            &mut set.matte,
            pos,
            0.008,
            base_r,
            h,
            8,
            rot,
            true,
            true,
            DINO_CREST_GREEN,
        );
    }

    // Crisp, bolder white zig-zag dino teeth framing the upper face opening rim
    for k in 0..7 {
        let a = PI * (0.15 + 0.70 * (k as f32 / 6.0));
        let tx = c[0] + a.cos() * r * 0.84;
        let ty = c[1] + r * 0.06 + a.sin() * r * 0.88;
        add_cylinder(
            &mut set.matte,
            [tx, ty, c[2] + r * 0.62],
            0.004,
            r * 0.120,
            r * 0.215,
            6,
            [0.0, 0.0, PI - (a - FRAC_PI_2)],
            true,
            true,
            COLOR_TEETH_WHITE,
        );
    }
}

fn add_dino_belly_and_zipper(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let (y_mid, hw_m, hd_m, cz_m) = torso_ellipse_at(rig, 0.46);
    // Soft pale lime-cream oval belly patch hugging the onesie front
    add_sphere(
        &mut set.matte,
        [0.0, y_mid, cz_m + hd_m * 0.44],
        [hw_m * 0.64, rig.torso_height * 0.39, hd_m * 0.64],
        18,
        10,
        [0.0; 3],
        DINO_BELLY_CREAM,
    );

    // Subtle vertical front zipper track conforming to torso curvature
    let mut zip_pts = Vec::with_capacity(6);
    for k in 0..=5 {
        let f = 0.14 + (k as f32 / 5.0) * 0.72;
        let (y, _, hd, cz) = torso_ellipse_at(rig, f);
        zip_pts.push([0.0, y, cz + hd + 0.011]);
    }
    add_tube_path(
        &mut set.matte,
        &zip_pts,
        0.005,
        6,
        false,
        true,
        DINO_ZIPPER_GREEN,
    );

    // Tiny metallic zipper pull tab near top of belly patch
    let (y_top, _, hd_top, cz_top) = torso_ellipse_at(rig, 0.84);
    add_rounded_box(
        &mut set.metal,
        [0.0, y_top, cz_top + hd_top + 0.016],
        [0.014, 0.022, 0.009],
        0.003,
        1,
        [0.14, 0.0, 0.0],
        COLOR_SILVER_METAL,
    );
}

fn add_dino_tail_and_back_spikes(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let py = rig.pelvis_pos[1];
    let back_z = -rig.torso_half_depth * 0.72;

    // Bind entire curved green tail and all 4 dorsal tail spikes strictly to Hips so they
    // never split across legs or detach during Panic/Jog.
    set.with_bone(PersonBone::Hips, |set| {
        // Sculpted curved green dinosaur tail sweeping back (-Z) and out to char right (-X / viewer left)
        let tail_stations: [([f32; 3], f32, [f32; 4]); 6] = [
            ([0.0, py + 0.055, back_z], 0.070, DINO_SAGE),
            ([-0.075, py + 0.015, back_z - 0.088], 0.062, DINO_SAGE),
            ([-0.175, py - 0.032, back_z - 0.118], 0.052, DINO_SAGE),
            ([-0.285, py - 0.044, back_z - 0.095], 0.041, DINO_SAGE),
            ([-0.375, py - 0.020, back_z - 0.048], 0.027, DINO_SAGE),
            (
                [-0.435, py + 0.024, back_z - 0.014],
                0.012,
                shade_color(DINO_SAGE, 1.04),
            ),
        ];
        add_variable_tube_path(&mut set.matte, &tail_stations, 12, true);

        // Darker-green triangular dorsal spikes along the curved tail ridge
        let tail_spikes: [([f32; 3], f32, f32, [f32; 3]); 4] = [
            (
                [-0.105, py + 0.058, back_z - 0.105],
                0.028,
                0.064,
                [-0.18, 0.0, 0.28],
            ),
            (
                [-0.215, py + 0.020, back_z - 0.112],
                0.026,
                0.060,
                [-0.14, 0.0, 0.22],
            ),
            (
                [-0.315, py + 0.008, back_z - 0.078],
                0.022,
                0.050,
                [-0.10, 0.0, 0.06],
            ),
            (
                [-0.388, py + 0.026, back_z - 0.038],
                0.017,
                0.040,
                [-0.08, 0.0, -0.22],
            ),
        ];
        for (pos, base_r, h, rot) in tail_spikes {
            add_cylinder(
                &mut set.matte,
                pos,
                0.004,
                base_r,
                h,
                8,
                rot,
                true,
                true,
                DINO_CREST_GREEN,
            );
        }
    });

    // Two mid-back dorsal spikes bridging the dino hood crest down to the tail, skinned with torso.
    let back_start = set.vertex_counts();
    let skel = set
        .skeleton()
        .copied()
        .unwrap_or_else(|| rig.to_skeleton_spec());
    for &fy in &[0.42_f32, 0.70] {
        let (y, _, hd, cz) = torso_ellipse_at(rig, fy);
        add_cylinder(
            &mut set.matte,
            [0.0, y, cz - hd - 0.018],
            0.005,
            0.026,
            0.056,
            8,
            [-FRAC_PI_2 - 0.12, 0.0, 0.0],
            true,
            true,
            DINO_CREST_GREEN,
        );
    }
    set.skin_since(back_start, |p| skin_torso_vertex(p, &skel));
}

fn add_dino_slipper_eyes(set: &mut PersonMeshSet, rig: &CharacterRig) {
    for (foot, yaw) in [
        (rig.left_foot_pos, 0.10_f32),
        (rig.right_foot_pos, -0.10_f32),
    ] {
        let (sy, cy) = yaw.sin_cos();
        for side in [-1.0_f32, 1.0] {
            let lx = side * KID_SHOE_W_M * 0.26;
            let lz = KID_SHOE_LEN_M * 0.22;
            let wx = foot[0] + lx * cy + lz * sy;
            let wz = foot[2] - lx * sy + lz * cy;
            let wy = foot[1] + KID_SHOE_H_M * 0.84;

            // Glossy dark button eye on top of each plush dino slipper
            add_sphere(
                &mut set.glossy,
                [wx, wy, wz],
                [0.011; 3],
                8,
                5,
                [0.0; 3],
                COLOR_EYE_DARK,
            );
            add_sphere(
                &mut set.glossy,
                [wx + 0.003, wy + 0.004, wz + 0.007],
                [0.004; 3],
                6,
                4,
                [0.0; 3],
                COLOR_EYE_WHITE,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Character 2 Helpers: Braids Bookworm Girl
// ---------------------------------------------------------------------------

fn add_plaid_skirt_accents(set: &mut PersonMeshSet, rig: &CharacterRig, skirt_length_scale: f32) {
    let len_s = skirt_length_scale.clamp(0.75, 1.35);
    let (top_y, top_hw, top_hd, top_cz) = torso_ellipse_at(rig, 0.34);
    let skirt_drop = (rig.pelvis_pos[1] - KID_SHOE_H_M * 1.15) * 0.72 * len_s;
    let bot_y = (top_y - skirt_drop).max(KID_SHOE_H_M * 1.15);

    let skirt_radii = |u: f32| -> (f32, f32, f32) {
        let y = top_y + (bot_y - top_y) * u;
        let (hw, hd) = if u <= 0.5 {
            let k = u * 2.0;
            (
                (top_hw + 0.008) + ((top_hw * 1.24 + 0.012) - (top_hw + 0.008)) * k,
                (top_hd + 0.008) + ((top_hd * 1.24 + 0.012) - (top_hd + 0.008)) * k,
            )
        } else {
            let k = (u - 0.5) * 2.0;
            (
                (top_hw * 1.24 + 0.012) + ((top_hw * 1.46 + 0.018) - (top_hw * 1.24 + 0.012)) * k,
                (top_hd * 1.24 + 0.012) + ((top_hd * 1.46 + 0.018) - (top_hd * 1.24 + 0.012)) * k,
            )
        };
        (y, hw, hd)
    };

    // Flush woven horizontal plaid bands hugging the flared skirt cone
    let soft_brown = blend_color(PLAID_SKIRT_TAN, PLAID_STRIPE_BROWN, 0.56);
    let h_bands: [(f32, f32, [f32; 4]); 3] = [
        (0.30, 0.036, soft_brown),
        (0.60, 0.036, soft_brown),
        (0.84, 0.024, PLAID_STRIPE_GOLD),
    ];
    for (u_center, du, col) in h_bands {
        let (y0, hw0, hd0) = skirt_radii((u_center - du).max(0.05));
        let (y1, hw1, hd1) = skirt_radii((u_center + du).min(0.95));
        let r0 = ellipse_ring_xz(y0, hw0 + 0.0018, hd0 + 0.0018, top_cz, 22);
        let r1 = ellipse_ring_xz(y1, hw1 + 0.0018, hd1 + 0.0018, top_cz, 22);
        add_lofted_sections(&mut set.matte, &[&r0, &r1], false, col);
    }

    // Flat, flush vertical woven plaid cloth strips conforming cleanly along the skirt slope
    let strip_count = 10usize;
    let half_ang = 0.042_f32;
    let strip_in = 0.0006_f32;
    let strip_out = 0.0028_f32;
    let (y_top, hw_top, hd_top) = skirt_radii(0.06);
    let (y_mid, hw_mid, hd_mid) = skirt_radii(0.50);
    let (y_bot, hw_bot, hd_bot) = skirt_radii(0.96);
    for i in 0..strip_count {
        let a = (i as f32 / strip_count as f32) * TAU + 0.16;
        let a0 = a - half_ang;
        let a1 = a + half_ang;
        let (sa0, ca0) = a0.sin_cos();
        let (sa1, ca1) = a1.sin_cos();

        let make_ring = |y: f32, hw: f32, hd: f32| -> [[f32; 3]; 4] {
            [
                [ca0 * (hw + strip_out), y, top_cz + sa0 * (hd + strip_out)],
                [ca1 * (hw + strip_out), y, top_cz + sa1 * (hd + strip_out)],
                [ca1 * (hw + strip_in), y, top_cz + sa1 * (hd + strip_in)],
                [ca0 * (hw + strip_in), y, top_cz + sa0 * (hd + strip_in)],
            ]
        };
        let rt = make_ring(y_top, hw_top, hd_top);
        let rm = make_ring(y_mid, hw_mid, hd_mid);
        let rb = make_ring(y_bot, hw_bot, hd_bot);
        add_lofted_sections(&mut set.matte, &[&rt, &rm, &rb], true, soft_brown);
    }
}

fn add_stacked_books(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let mid_hand = mul3(add3(rig.left_hand_pos, rig.right_hand_pos), 0.5);
    let base_y = (rig.chest_pos[1] + mid_hand[1]) * 0.5;
    let base_z = rig.chest_pos[2] + 0.036;

    // Back/viewer-left hardcover book (teal cover + darker spine + cream page edges), gently tilted
    add_single_hardcover_book(
        set,
        [-0.024, base_y + 0.016, base_z],
        [0.126, 0.170, 0.036],
        [0.06, 0.14, 0.10],
        BOOK_TEAL,
    );

    // Front/viewer-right hardcover book (coral-pink cover + darker spine + cream page edges), cozily angled
    add_single_hardcover_book(
        set,
        [0.024, base_y - 0.004, base_z + 0.030],
        [0.120, 0.156, 0.034],
        [0.08, -0.12, -0.08],
        BOOK_CORAL,
    );
}

fn add_single_hardcover_book(
    set: &mut PersonMeshSet,
    center: [f32; 3],
    size_m: [f32; 3],
    rot_rad: [f32; 3],
    cover_color: [f32; 4],
) {
    // Hardcover board jacket
    add_rounded_box(
        &mut set.matte,
        center,
        size_m,
        0.007,
        2,
        rot_rad,
        cover_color,
    );
    // Slightly darker rounded book spine along the -X edge
    add_rounded_box(
        &mut set.matte,
        [center[0] - size_m[0] * 0.46, center[1], center[2]],
        [0.016, size_m[1] * 0.99, size_m[2] * 1.04],
        0.006,
        1,
        rot_rad,
        shade_color(cover_color, 0.84),
    );
    // Crisp cream page block peeking out along the top and +X fore-edge
    add_rounded_box(
        &mut set.matte,
        [
            center[0] + size_m[0] * 0.04,
            center[1] + size_m[1] * 0.03,
            center[2],
        ],
        [size_m[0] * 0.92, size_m[1] * 0.96, size_m[2] * 0.72],
        0.003,
        1,
        rot_rad,
        BOOK_PAGE_CREAM,
    );
}

// ---------------------------------------------------------------------------
// Character 3 Helpers: Paper-Plane Knit Boy
// ---------------------------------------------------------------------------

fn add_tousled_beanie_bangs(set: &mut PersonMeshSet, rig: &CharacterRig, hair_color: [f32; 4]) {
    let r = rig.head_radius;
    let hi = shade_color(hair_color, 1.08);
    let tufts: [(f32, f32, f32, f32); 3] = [
        (-0.26, 0.56, -0.34, 0.36),
        (0.02, 0.58, -0.06, 0.35),
        (0.28, 0.54, 0.38, 0.36),
    ];
    for (x0, y0, x1, y1) in tufts {
        let (p0, _) = head_surface_point(rig, x0, y0, r * 0.025);
        let (p1, _) = head_surface_point(rig, x1, y1, r * 0.055);
        add_variable_tube_path(
            &mut set.matte,
            &[(p0, r * 0.11, hair_color), (p1, r * 0.035, hi)],
            7,
            true,
        );
    }
}

fn add_beanie_knit_ribs(set: &mut PersonMeshSet, rig: &CharacterRig, rib_color: [f32; 4]) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let base_y = c[1] + r * 0.46;
    let base_z = c[2] - r * 0.06;
    let (st, ct) = (-0.14_f32).sin_cos();
    let rib_count = 12usize;

    for i in 0..rib_count {
        let az = (i as f32 / rib_count as f32) * TAU;
        let (saz, caz) = az.sin_cos();
        let mut pts = Vec::with_capacity(5);
        for k in 0..5 {
            let elev = 0.08 + (k as f32 / 4.0) * (FRAC_PI_2 - 0.18);
            let (se, ce) = elev.sin_cos();
            let lx = caz * ce * r * 1.095;
            let ly = se * r * 0.955;
            let lz = saz * ce * r * 1.095;
            // Apply same X-tilt (-0.14 rad) used by `HatStyle::RibbedBeanie`
            let ry = ly * ct - lz * st;
            let rz = ly * st + lz * ct;
            pts.push([c[0] + lx, base_y + ry, base_z + rz]);
        }
        add_tube_path(&mut set.matte, &pts, r * 0.032, 6, false, true, rib_color);
    }
}

fn add_knit_neck_rib(set: &mut PersonMeshSet, rig: &CharacterRig, color: [f32; 4]) {
    add_torus(
        &mut set.matte,
        [0.0, rig.neck_pos[1] + 0.008, 0.0],
        0.068,
        0.020,
        18,
        6,
        [0.10, 0.0, 0.0],
        color,
    );
}

fn add_striped_sleeve_bands(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let arms = [
        (rig.left_shoulder_pos, rig.left_elbow_pos, rig.left_hand_pos),
        (
            rig.right_shoulder_pos,
            rig.right_elbow_pos,
            rig.right_hand_pos,
        ),
    ];

    for (shoulder, elbow, hand) in arms {
        // Upper arm bands: bright blue then sunny yellow over brick-red base
        add_limb_band(
            set,
            shoulder,
            elbow,
            0.28,
            0.54,
            KID_ARM_R_M * 1.13,
            SWEATER_BRIGHT_BLUE,
        );
        add_limb_band(
            set,
            shoulder,
            elbow,
            0.60,
            0.88,
            KID_ARM_R_M * 1.13,
            SWEATER_SUNNY_YELLOW,
        );
        // Forearm band: bright blue above the red ribbed wrist cuff
        add_limb_band(
            set,
            elbow,
            hand,
            0.12,
            0.40,
            KID_ARM_R_M * 1.06,
            SWEATER_BRIGHT_BLUE,
        );
    }
}

fn add_limb_band(
    set: &mut PersonMeshSet,
    p0: [f32; 3],
    p1: [f32; 3],
    t0: f32,
    t1: f32,
    radius_m: f32,
    color: [f32; 4],
) {
    let seg = sub3(p1, p0);
    let a = add3(p0, mul3(seg, t0));
    let b = add3(p0, mul3(seg, t1));
    add_cylinder_between(&mut set.matte, a, b, radius_m, 12, true, color);
}

fn add_paper_airplane(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Perched boldly above the boy's raised right hand (-X / viewer left), banked toward the viewer
    let origin = add3(rig.right_hand_pos, [-0.022, 0.056, 0.018]);
    let fwd = normalize3([-0.84, 0.22, 0.49]);
    let raw_r = normalize3(cross3(fwd, [0.0, 1.0, 0.0]));
    let raw_u = normalize3(cross3(raw_r, fwd));
    // Roll/bank wings slightly toward viewer (+Z) so both delta wings & keel crease read clearly
    let (sb, cb) = PAPER_PLANE_BANK_RAD.sin_cos();
    let wing_r = normalize3(add3(mul3(raw_r, cb), mul3(raw_u, sb)));
    let wing_u = normalize3(sub3(mul3(raw_u, cb), mul3(raw_r, sb)));

    let to_world = |u: f32, v: f32, w: f32| -> [f32; 3] {
        add3(
            origin,
            add3(mul3(wing_r, u), add3(mul3(wing_u, v), mul3(fwd, w))),
        )
    };

    let w_tail = -PAPER_PLANE_LEN_M * 0.40;
    let w_nose = PAPER_PLANE_LEN_M * 0.60;
    let half_t = 0.0042_f32;

    // 1) Central folded vertical keel gripped by the boy's hand
    let keel_tail = [
        to_world(-0.0045, -PAPER_PLANE_KEEL_DEPTH_M, w_tail),
        to_world(0.0045, -PAPER_PLANE_KEEL_DEPTH_M, w_tail),
        to_world(0.0045, 0.0035, w_tail),
        to_world(-0.0045, 0.0035, w_tail),
    ];
    let keel_nose = [
        to_world(-0.0035, -0.005, w_nose),
        to_world(0.0035, -0.005, w_nose),
        to_world(0.0035, 0.0035, w_nose),
        to_world(-0.0035, 0.0035, w_nose),
    ];
    add_lofted_sections(
        &mut set.matte,
        &[&keel_tail, &keel_nose],
        true,
        PAPER_PLANE_CREASE,
    );

    // 2) Left and right swept origami delta wings with crisp upward dihedral
    for side in [-1.0_f32, 1.0] {
        let u_root = side * 0.0035;
        let u_tail_tip = side * PAPER_PLANE_HALF_SPAN_M;
        let v_tail_tip = PAPER_PLANE_HALF_SPAN_M * 0.24;
        let u_nose_tip = side * 0.013;
        let v_nose_tip = 0.003;

        let ring_tail = [
            to_world(u_root, -half_t, w_tail),
            to_world(u_tail_tip, v_tail_tip - half_t, w_tail),
            to_world(u_tail_tip, v_tail_tip + half_t, w_tail),
            to_world(u_root, half_t, w_tail),
        ];
        let ring_nose = [
            to_world(u_root, -half_t, w_nose),
            to_world(u_nose_tip, v_nose_tip - half_t, w_nose),
            to_world(u_nose_tip, v_nose_tip + half_t, w_nose),
            to_world(u_root, half_t, w_nose),
        ];
        add_lofted_sections(
            &mut set.matte,
            &[&ring_tail, &ring_nose],
            true,
            PAPER_PLANE_WHITE,
        );
    }
}

// ---------------------------------------------------------------------------
// Character 4 Helpers: Teddy Bear Toddler
// ---------------------------------------------------------------------------

fn add_shortalls_waist_and_dots(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Bridge denim shorts cleanly into the overalls waistband so zero yellow peeks at the waist
    let (y0, hw0, hd0, cz0) = torso_ellipse_at(rig, 0.08);
    let (y1, hw1, hd1, cz1) = torso_ellipse_at(rig, 0.30);
    let r0 = ellipse_ring_xz(y0, hw0 + 0.010, hd0 + 0.010, cz0, 20);
    let r1 = ellipse_ring_xz(y1, hw1 + 0.010, hd1 + 0.010, cz1, 20);
    add_lofted_sections(&mut set.matte, &[&r0, &r1], true, OVERALLS_DENIM_BLUE);

    // Subtle sunny-yellow cuff accent stripes near top of toddler socks
    for foot in [rig.left_foot_pos, rig.right_foot_pos] {
        add_torus(
            &mut set.matte,
            [foot[0], foot[1] + 0.105, foot[2] - 0.020],
            0.043,
            0.008,
            14,
            5,
            [0.0; 3],
            TODDLER_TEE_YELLOW,
        );
    }

    // Playful clear cream polka dots on the yellow short sleeves
    for (shoulder, elbow, side) in [
        (rig.left_shoulder_pos, rig.left_elbow_pos, 1.0_f32),
        (rig.right_shoulder_pos, rig.right_elbow_pos, -1.0_f32),
    ] {
        let sleeve_mid = add3(shoulder, mul3(sub3(elbow, shoulder), 0.42));
        for &(dx, dy, dz) in &[
            (0.022_f32, 0.016_f32, 0.036_f32),
            (0.036, -0.006, 0.024),
            (0.012, -0.018, 0.040),
            (0.032, 0.010, -0.024),
        ] {
            add_sphere(
                &mut set.matte,
                [
                    sleeve_mid[0] + side * dx,
                    sleeve_mid[1] + dy,
                    sleeve_mid[2] + dz,
                ],
                [0.013; 3],
                7,
                5,
                [0.0; 3],
                TODDLER_DOT_CREAM,
            );
        }
    }
}

fn add_plush_teddy_bear(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Enlarged (~22%) plush teddy nestled higher against the toddler's +X chest in his hugging arms
    let s = TEDDY_SCALE;
    let bear_body = [0.078, rig.chest_pos[1] - 0.032, rig.chest_pos[2] + 0.080];
    let tilt = [0.08, -0.18, -0.14];
    let head_c = [
        bear_body[0] + 0.014 * s,
        bear_body[1] + 0.118 * s,
        bear_body[2] + 0.008 * s,
    ];

    // Plump plush bear torso & lighter tan belly patch
    add_sphere(
        &mut set.matte,
        bear_body,
        [0.062 * s, 0.074 * s, 0.056 * s],
        16,
        10,
        tilt,
        TEDDY_FUR_BROWN,
    );
    add_sphere(
        &mut set.matte,
        [
            bear_body[0],
            bear_body[1] - 0.006 * s,
            bear_body[2] + 0.034 * s,
        ],
        [0.040 * s, 0.048 * s, 0.028 * s],
        12,
        7,
        tilt,
        TEDDY_MUZZLE_TAN,
    );

    // Sculpted round bear head + round ears with tan inner cups
    add_sphere(
        &mut set.matte,
        head_c,
        [0.068 * s, 0.062 * s, 0.060 * s],
        16,
        10,
        tilt,
        TEDDY_FUR_BROWN,
    );
    for side in [-1.0_f32, 1.0] {
        let ear_c = [
            head_c[0] + side * 0.052 * s,
            head_c[1] + 0.050 * s,
            head_c[2] - 0.006 * s,
        ];
        add_sphere(
            &mut set.matte,
            ear_c,
            [0.024 * s, 0.024 * s, 0.018 * s],
            10,
            6,
            [0.0; 3],
            TEDDY_FUR_BROWN,
        );
        add_sphere(
            &mut set.matte,
            [ear_c[0], ear_c[1], ear_c[2] + 0.009 * s],
            [0.014 * s, 0.014 * s, 0.011 * s],
            8,
            5,
            [0.0; 3],
            TEDDY_MUZZLE_TAN,
        );
    }

    // Lighter tan snout muzzle + dark button nose + glossy dark button eyes with catchlights
    let muzzle_c = [
        head_c[0] - 0.006 * s,
        head_c[1] - 0.012 * s,
        head_c[2] + 0.048 * s,
    ];
    add_sphere(
        &mut set.matte,
        muzzle_c,
        [0.028 * s, 0.022 * s, 0.024 * s],
        12,
        7,
        tilt,
        TEDDY_MUZZLE_TAN,
    );
    add_sphere(
        &mut set.glossy,
        [
            muzzle_c[0] - 0.002 * s,
            muzzle_c[1] + 0.008 * s,
            muzzle_c[2] + 0.020 * s,
        ],
        [0.011 * s, 0.008 * s, 0.009 * s],
        8,
        5,
        [0.0; 3],
        TEDDY_NOSE_DARK,
    );
    for side in [-1.0_f32, 1.0] {
        let eye_p = [
            head_c[0] + (side * 0.024 - 0.005) * s,
            head_c[1] + 0.012 * s,
            head_c[2] + 0.050 * s,
        ];
        add_sphere(
            &mut set.glossy,
            eye_p,
            [0.0085 * s; 3],
            8,
            5,
            [0.0; 3],
            COLOR_EYE_DARK,
        );
        add_sphere(
            &mut set.glossy,
            [
                eye_p[0] + 0.003 * s,
                eye_p[1] + 0.003 * s,
                eye_p[2] + 0.006 * s,
            ],
            [0.003 * s; 3],
            6,
            4,
            [0.0; 3],
            COLOR_EYE_WHITE,
        );
    }

    // Stubby plush teddy arms & legs with tan paw pads
    for side in [-1.0_f32, 1.0] {
        let arm_p0 = [
            bear_body[0] + side * 0.052 * s,
            bear_body[1] + 0.026 * s,
            bear_body[2] + 0.006 * s,
        ];
        let arm_p1 = [
            bear_body[0] + side * 0.090 * s,
            bear_body[1] - 0.006 * s,
            bear_body[2] + 0.036 * s,
        ];
        add_capsule_between(
            &mut set.matte,
            arm_p0,
            arm_p1,
            0.022 * s,
            10,
            3,
            TEDDY_FUR_BROWN,
        );

        let leg_p0 = [
            bear_body[0] + side * 0.034 * s,
            bear_body[1] - 0.056 * s,
            bear_body[2] + 0.006 * s,
        ];
        let leg_p1 = [
            bear_body[0] + side * 0.044 * s,
            bear_body[1] - 0.112 * s,
            bear_body[2] + 0.028 * s,
        ];
        add_capsule_between(
            &mut set.matte,
            leg_p0,
            leg_p1,
            0.024 * s,
            10,
            3,
            TEDDY_FUR_BROWN,
        );
        add_sphere(
            &mut set.matte,
            [leg_p1[0], leg_p1[1] - 0.008 * s, leg_p1[2] + 0.015 * s],
            [0.016 * s, 0.018 * s, 0.012 * s],
            8,
            5,
            [0.0; 3],
            TEDDY_MUZZLE_TAN,
        );
    }
}

// ---------------------------------------------------------------------------
// Character 5 Helpers: Winter Puffer Girl
// ---------------------------------------------------------------------------

fn add_puffer_sleeve_baffles(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let arms = [
        (rig.left_shoulder_pos, rig.left_elbow_pos, rig.left_hand_pos),
        (
            rig.right_shoulder_pos,
            rig.right_elbow_pos,
            rig.right_hand_pos,
        ),
    ];
    for (shoulder, elbow, hand) in arms {
        // Plush quilted mint puffer rings along upper arm and forearm
        for t in [0.35_f32, 0.78] {
            let p = add3(shoulder, mul3(sub3(elbow, shoulder), t));
            add_sphere(
                &mut set.matte,
                p,
                [KID_ARM_R_M * 1.38; 3],
                12,
                7,
                [0.0; 3],
                PUFFER_MINT,
            );
        }
        for t in [0.24_f32, 0.58] {
            let p = add3(elbow, mul3(sub3(hand, elbow), t));
            add_sphere(
                &mut set.matte,
                p,
                [KID_ARM_R_M * 1.28; 3],
                12,
                7,
                [0.0; 3],
                PUFFER_MINT,
            );
        }
        // Cozy mint ribbed sleeve cuff right before the wrist
        let wrist_cuff = add3(elbow, mul3(sub3(hand, elbow), 0.78));
        add_sphere(
            &mut set.matte,
            wrist_cuff,
            [KID_ARM_R_M * 1.12; 3],
            10,
            6,
            [0.0; 3],
            PUFFER_MINT_TRIM,
        );
    }

    // Soft mint puffer hood resting folded behind the scarf at the nape
    add_sphere(
        &mut set.matte,
        [0.0, rig.neck_pos[1] + 0.012, -0.095],
        [0.135, 0.068, 0.078],
        14,
        8,
        [0.18, 0.0, 0.0],
        PUFFER_MINT_TRIM,
    );
}

fn add_winter_boot_shearling_cuffs(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let puff_count = 8usize;
    let cuff_r = KID_SHOE_W_M * 0.48;
    for foot in [rig.left_foot_pos, rig.right_foot_pos] {
        let cy = foot[1] + KID_SHOE_H_M * 1.24;
        let cz = foot[2] - KID_SHOE_LEN_M * 0.12;
        for i in 0..puff_count {
            let a = (i as f32 / puff_count as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            let col = if i % 2 == 0 {
                WINTER_BOOT_SHEARLING
            } else {
                shade_color(WINTER_BOOT_SHEARLING, 0.96)
            };
            add_sphere(
                &mut set.matte,
                [foot[0] + ca * cuff_r, cy, cz + sa * cuff_r],
                [0.024, 0.026, 0.024],
                8,
                5,
                [0.0; 3],
                col,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Character 6 Helpers: Superhero Cape Kid
// ---------------------------------------------------------------------------

fn add_tie_dye_swirl_shirt(set: &mut PersonMeshSet, rig: &CharacterRig) {
    // Smooth pastel rainbow multi-color gradient overlay wrapping the full t-shirt torso
    let segs = 22usize;
    let bands: [(f32, [f32; 4]); 6] = [
        (0.18, TIEDYE_TURQUOISE),
        (0.32, TIEDYE_SUNNY_YELLOW),
        (0.48, TIEDYE_CORAL_PINK),
        (0.64, TIEDYE_LAVENDER),
        (0.78, TIEDYE_SKY_BLUE),
        (0.90, TIEDYE_CORAL_PINK),
    ];
    let mut rings = Vec::with_capacity(bands.len());
    for &(f, _) in &bands {
        let (y, hw, hd, cz) = torso_ellipse_at(rig, f);
        rings.push(ellipse_ring_xz(y, hw + 0.005, hd + 0.005, cz, segs));
    }
    let colored_refs: Vec<(&[[f32; 3]], [f32; 4])> = rings
        .iter()
        .zip(bands.iter().map(|&(_, c)| c))
        .map(|(r, c)| (r.as_slice(), c))
        .collect();
    add_lofted_colored(&mut set.matte, &colored_refs, false);

    // Radiating pastel rainbow tie-dye pinwheel spiral across the front chest!
    let spiral_colors = [
        TIEDYE_CORAL_PINK,
        TIEDYE_SUNNY_YELLOW,
        TIEDYE_TURQUOISE,
        TIEDYE_LAVENDER,
        TIEDYE_SKY_BLUE,
    ];
    let center_f = 0.52_f32;
    for (arm_idx, &col) in spiral_colors.iter().enumerate() {
        let base_ang = (arm_idx as f32 / spiral_colors.len() as f32) * TAU;
        let mut stations = Vec::with_capacity(6);
        for k in 0..6 {
            let u = k as f32 / 5.0;
            let rad_ang = base_ang + u * 1.45;
            let fy = (center_f + rad_ang.sin() * u * 0.28).clamp(0.22, 0.84);
            let (y, hw, hd, cz) = torso_ellipse_at(rig, fy);
            let az = FRAC_PI_2 - rad_ang.cos() * u * 0.72;
            let (sa, ca) = az.sin_cos();
            let pt = [ca * (hw + 0.009), y, cz + sa * (hd + 0.009)];
            let tube_r = 0.009 + 0.008 * u;
            stations.push((pt, tube_r, col));
        }
        add_variable_tube_path(&mut set.matte, &stations, 6, true);
    }

    // Bright center tie-dye core dot on chest
    let (cy, _, chd, ccz) = torso_ellipse_at(rig, center_f);
    add_sphere(
        &mut set.matte,
        [0.0, cy, ccz + chd + 0.010],
        [0.022, 0.022, 0.010],
        10,
        6,
        [0.0; 3],
        TIEDYE_SUNNY_YELLOW,
    );

    // Colorful pastel rainbow bands on short sleeves
    add_limb_band(
        set,
        rig.right_shoulder_pos,
        rig.right_elbow_pos,
        0.46,
        0.74,
        KID_ARM_R_M * 1.13,
        TIEDYE_LAVENDER,
    );
    add_limb_band(
        set,
        rig.left_shoulder_pos,
        rig.left_elbow_pos,
        0.46,
        0.74,
        KID_ARM_R_M * 1.13,
        TIEDYE_CORAL_PINK,
    );
}

fn add_cape_knot_tails(set: &mut PersonMeshSet, rig: &CharacterRig) {
    let ny = rig.neck_pos[1];
    let z_front = 0.088_f32;
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [side * 0.032, ny - 0.056, z_front],
            [0.032, 0.072, 0.016],
            0.006,
            1,
            [0.14, 0.0, side * 0.36],
            CAPE_HERO_RED,
        );
    }
}

fn add_hero_sneaker_teal_accents(set: &mut PersonMeshSet, rig: &CharacterRig) {
    for (foot, side, yaw) in [
        (rig.left_foot_pos, 1.0_f32, 0.20_f32),
        (rig.right_foot_pos, -1.0_f32, -0.20_f32),
    ] {
        let (sy, cy) = yaw.sin_cos();
        let lx = side * KID_SHOE_W_M * 0.46;
        let lz = KID_SHOE_LEN_M * 0.04;
        add_rounded_box(
            &mut set.matte,
            [
                foot[0] + lx * cy + lz * sy,
                foot[1] + KID_SHOE_H_M * 0.54,
                foot[2] - lx * sy + lz * cy,
            ],
            [0.016, 0.020, 0.054],
            0.006,
            1,
            [0.0, yaw, 0.0],
            HERO_SNEAKER_TEAL,
        );
    }
}

// ---------------------------------------------------------------------------
// Local pure-math & ring helpers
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

fn ellipse_ring_xz(y: f32, hw: f32, hd: f32, cz: f32, segs: usize) -> Vec<[f32; 3]> {
    let mut ring = Vec::with_capacity(segs);
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        ring.push([ca * hw, y, cz + sa * hd]);
    }
    ring
}

// ---------------------------------------------------------------------------
// Pure-Rust Unit Tests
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

    fn assert_valid_sheet5_character(
        set: &PersonMeshSet,
        label: &str,
        min_height_m: f32,
        max_height_m: f32,
    ) {
        let names = ["matte", "glossy", "metal", "glass"];
        let mut non_empty = 0;
        for (buf, ch) in set.buffers().iter().zip(names) {
            if !buf.is_empty() {
                non_empty += 1;
                assert_valid_mesh_buffer(buf, &format!("{label}.{ch}"));
            }
        }
        assert!(non_empty > 0, "{label}: all 4 channels empty");
        assert!(
            !set.matte.is_empty(),
            "{label}: matte buffer must not be empty"
        );
        assert!(
            !set.glossy.is_empty(),
            "{label}: glossy buffer must not be empty"
        );

        let (bmin, bmax) = set.aabb().expect("non-empty character AABB");
        assert!(
            bmin[1].abs() < 1e-5,
            "{label}: expected grounded min_y == 0.0, got {}",
            bmin[1]
        );
        let height = bmax[1] - bmin[1];
        assert!(
            height >= min_height_m && height <= max_height_m,
            "{label}: height {height:.3}m outside expected [{min_height_m}, {max_height_m}]"
        );
    }

    #[test]
    fn all_six_sheet5_characters_pass_winding_normals_grounding_and_height() {
        let cases: [(&str, PersonMeshSet, f32, f32); 6] = [
            ("dino_onesie_kid", build_dino_onesie_kid(), 1.15, 1.48),
            (
                "braids_bookworm_girl",
                build_braids_bookworm_girl(),
                1.08,
                1.38,
            ),
            ("paper_plane_boy", build_paper_plane_boy(), 1.18, 1.48),
            ("teddy_bear_toddler", build_teddy_bear_toddler(), 0.90, 1.16),
            ("winter_puffer_girl", build_winter_puffer_girl(), 1.18, 1.48),
            ("superhero_cape_kid", build_superhero_cape_kid(), 1.10, 1.42),
        ];

        for (label, set, min_h, max_h) in cases {
            assert_valid_sheet5_character(&set, label, min_h, max_h);
        }
    }

    #[test]
    fn sheet5_special_material_channels_and_handedness_match_reference() {
        // Braids Bookworm Girl must populate translucent glass lenses for her round glasses.
        let bookworm = build_braids_bookworm_girl();
        assert!(
            !bookworm.glass.is_empty(),
            "bookworm should have glass lenses"
        );

        // Teddy Bear Toddler must populate metallic brass overall buttons.
        let toddler = build_teddy_bear_toddler();
        assert!(
            !toddler.metal.is_empty(),
            "toddler should have brass buttons"
        );

        // Winter Puffer Girl must populate metallic center puffer zipper.
        let puffer = build_winter_puffer_girl();
        assert!(
            !puffer.metal.is_empty(),
            "puffer girl should have metal zipper"
        );

        // Paper-Plane Boy extends right arm (-X / viewer left) with the origami plane.
        let plane_boy = build_paper_plane_boy();
        let (pmin, pmax) = plane_boy.aabb().expect("plane boy AABB");
        assert!(
            pmin[0].abs() > pmax[0].abs() + 0.10,
            "paper plane boy should extend further on -X (char right / viewer left): min_x={}, max_x={}",
            pmin[0],
            pmax[0]
        );

        // Dino Onesie Kid tail extends out the back/right (-X, -Z).
        let dino = build_dino_onesie_kid();
        let (dmin, _dmax) = dino.aabb().expect("dino AABB");
        assert!(
            dmin[0] < -0.35 && dmin[2] < -0.25,
            "dino tail should extend out -X and -Z: min={dmin:?}"
        );

        // Superhero Cape Kid's right arm (-X) must reach above shoulder height in a heroic fist-pump.
        let mut hero_set = PersonMeshSet::new();
        let hero_rig = build_base_character(
            &mut hero_set,
            &CharacterBaseSpec {
                proportion: BodyProportion::Kid,
                right_arm: ArmPoseSpec {
                    shoulder_pitch_rad: 1.05,
                    shoulder_abduct_rad: 1.18,
                    elbow_bend_rad: 1.56,
                    forearm_inward_rad: -0.82,
                    sleeve: SleeveLength::Short,
                    hand: HandPose::FistGrip,
                    sleeve_color_override: Some(TIEDYE_TURQUOISE),
                },
                ..CharacterBaseSpec::default()
            },
        );
        assert!(
            hero_rig.right_hand_pos[1] > hero_rig.right_shoulder_pos[1] + 0.08
                && hero_rig.right_hand_pos[0] < -0.20,
            "superhero fist-pump hand should sit high & left of torso: hand={:?}, shoulder={:?}",
            hero_rig.right_hand_pos,
            hero_rig.right_shoulder_pos
        );
    }
}
