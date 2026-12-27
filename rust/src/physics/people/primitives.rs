//! Pure-Rust, Godot-free stylized Pixar/chibi 3D character sculpting kit for Frizzy Foe.
//!
//! Re-exports core sculpted geometry primitives from `vehicles::primitives` and layers
//! high-level, proportion-aware character builders (rigged bodies, expressive faces,
//! articulated hands, shoes, hair, hats, eyewear, and clothing details) so all 5 parallel
//! sheet builders produce uniform, adorable, high-fidelity figures with zero floating parts.
//!
//! # Coordinate & Winding Convention
//! ```text
//!          +Y (Up; Y = 0.0 is ground / bottom of shoes)
//!          |
//!          |   +Z (Character Forward / face direction)
//!          |  /
//!          | /
//! +X <-----+----- -X
//! (Char LEFT)       (Char RIGHT)
//! ```
//! - Right-handed Godot Y-Up space (`+X × +Y = +Z`), `EulerOrder::YXZ`.
//! - Front faces use Godot clockwise (CW) winding (`dot((p1-p0)×(p2-p0), n) < 0`).
//! - All dimensions in meters (`_m`), angles in radians (`_rad`).

pub use crate::physics::people::materials::{PersonMeshSet, SkinnedMeshBuffer};
pub use crate::physics::people::skeleton::{
    PERSON_BONE_COUNT, PersonBone, PersonSkeletonSpec, skin_arm_vertex, skin_leg_vertex,
    skin_torso_vertex,
};
pub use crate::physics::vehicles::primitives::{
    add_box, add_capsule, add_capsule_between, add_cylinder, add_cylinder_between,
    add_extruded_profile_x, add_extruded_profile_z, add_hemisphere, add_lofted_colored,
    add_lofted_sections, add_rounded_box, add_sphere, add_torus, add_tube_path,
    add_variable_tube_path, rounded_rect_2d, rounded_rect_ring_xy, rounded_rect_ring_zy,
};

use crate::physics::people::skeleton::{skin_clavicle_vertex, skin_neck_vertex, skin_skirt_vertex};
use crate::world::mesh_batch::MeshBuffer;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Shared skin-tone & character palette constants (perceptual sRGB)
// ---------------------------------------------------------------------------

pub const SKIN_FAIR: [f32; 4] = [0.99, 0.86, 0.78, 1.0];
pub const SKIN_LIGHT_WARM: [f32; 4] = [0.97, 0.80, 0.69, 1.0];
pub const SKIN_PEACH: [f32; 4] = [0.96, 0.76, 0.63, 1.0];
pub const SKIN_TAN: [f32; 4] = [0.85, 0.63, 0.48, 1.0];
pub const SKIN_BROWN: [f32; 4] = [0.62, 0.41, 0.29, 1.0];
pub const SKIN_DEEP_BROWN: [f32; 4] = [0.43, 0.27, 0.18, 1.0];

pub const COLOR_EYE_WHITE: [f32; 4] = [0.99, 0.99, 0.98, 1.0];
pub const COLOR_EYE_BROWN: [f32; 4] = [0.25, 0.14, 0.08, 1.0];
pub const COLOR_EYE_DARK: [f32; 4] = [0.05, 0.04, 0.05, 1.0];
pub const COLOR_LASH_DARK: [f32; 4] = [0.16, 0.10, 0.08, 1.0];
pub const COLOR_MOUTH_DARK: [f32; 4] = [0.36, 0.12, 0.14, 1.0];
pub const COLOR_SMILE_LINE: [f32; 4] = [0.38, 0.18, 0.15, 1.0];
pub const COLOR_TONGUE_PINK: [f32; 4] = [0.92, 0.46, 0.50, 1.0];
pub const COLOR_TEETH_WHITE: [f32; 4] = [0.99, 0.98, 0.96, 1.0];
pub const COLOR_GOLD_METAL: [f32; 4] = [0.94, 0.76, 0.28, 1.0];
pub const COLOR_SILVER_METAL: [f32; 4] = [0.84, 0.87, 0.91, 1.0];
pub const COLOR_DARK_SOLE: [f32; 4] = [0.24, 0.20, 0.18, 1.0];
pub const COLOR_WHITE_SOLE: [f32; 4] = [0.95, 0.94, 0.91, 1.0];
pub const COLOR_GLASS_CLEAR: [f32; 4] = [0.84, 0.93, 0.98, 0.24];
pub const COLOR_GLASS_SUN: [f32; 4] = [0.12, 0.11, 0.14, 0.84];

/// Compute a warm rosy cheek blush color harmonized to `skin`.
pub fn cheek_blush_color(skin: [f32; 4]) -> [f32; 4] {
    blend_color(skin, [0.95, 0.46, 0.46, 1.0], 0.36)
}

/// Compute a subtly warmer/rosier button-nose tint harmonized to `skin`.
pub fn nose_tint(skin: [f32; 4]) -> [f32; 4] {
    blend_color(skin, [0.93, 0.52, 0.44, 1.0], 0.20)
}

/// Scale RGB brightness of an sRGB color while preserving alpha.
pub fn shade_color(col: [f32; 4], factor: f32) -> [f32; 4] {
    [
        (col[0] * factor).clamp(0.0, 1.0),
        (col[1] * factor).clamp(0.0, 1.0),
        (col[2] * factor).clamp(0.0, 1.0),
        col[3],
    ]
}

/// Linearly blend two sRGB colors by `t ∈ [0.0, 1.0]`.
pub fn blend_color(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let u = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * u,
        a[1] + (b[1] - a[1]) * u,
        a[2] + (b[2] - a[2]) * u,
        a[3] + (b[3] - a[3]) * u,
    ]
}

// ---------------------------------------------------------------------------
// Internal vector helpers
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
fn rotate_around_axis(v: [f32; 3], axis: [f32; 3], angle_rad: f32) -> [f32; 3] {
    let k = normalize3(axis);
    let (sa, ca) = angle_rad.sin_cos();
    let term1 = mul3(v, ca);
    let term2 = mul3(cross3(k, v), sa);
    let term3 = mul3(k, dot3(k, v) * (1.0 - ca));
    add3(add3(term1, term2), term3)
}

// ---------------------------------------------------------------------------
// Proportion presets & metric tables
// ---------------------------------------------------------------------------

/// Stylized Pixar/chibi proportion presets matching the 5 reference sheets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyProportion {
    /// Standard adult (~1.46m head top, ~1.58m with hat).
    Adult,
    /// Wider torso and plump belly for BBQ Dad, Chef, Police Officer, Sunglasses Guy.
    StockyAdult,
    /// Warm slightly shorter elder proportions (Garden Grandma, Vest Grandpa, Mint Grandma).
    Elder,
    /// Slightly slimmer, sprightly teen/young-adult proportions (~1.44-1.50m).
    Teen,
    /// Adorable oversized-head kid proportions (~1.22-1.28m).
    Kid,
    /// Extra-chubby toddler proportions with oversized head & cheeks (~1.04m).
    Toddler,
}

#[derive(Debug, Clone, Copy)]
struct ProportionMetrics {
    shoe_h_m: f32,
    shoe_len_m: f32,
    shoe_w_m: f32,
    hip_y_m: f32,
    hip_half_x_m: f32,
    thigh_r_m: f32,
    ankle_r_m: f32,
    torso_h_m: f32,
    torso_hw_m: f32,
    torso_hd_m: f32,
    belly_bulge_m: f32,
    neck_h_m: f32,
    neck_r_m: f32,
    head_r_m: f32,
    cheek_puff: f32,
    shoulder_x_m: f32,
    upper_arm_len_m: f32,
    forearm_len_m: f32,
    arm_r_m: f32,
    hand_r_m: f32,
}

impl BodyProportion {
    fn metrics(self) -> ProportionMetrics {
        match self {
            Self::Adult => ProportionMetrics {
                shoe_h_m: 0.105,
                shoe_len_m: 0.215,
                shoe_w_m: 0.125,
                hip_y_m: 0.39,
                hip_half_x_m: 0.098,
                thigh_r_m: 0.074,
                ankle_r_m: 0.056,
                torso_h_m: 0.45,
                torso_hw_m: 0.195,
                torso_hd_m: 0.145,
                belly_bulge_m: 0.015,
                neck_h_m: 0.055,
                neck_r_m: 0.068,
                head_r_m: 0.262,
                cheek_puff: 1.0,
                shoulder_x_m: 0.180,
                upper_arm_len_m: 0.175,
                forearm_len_m: 0.165,
                arm_r_m: 0.052,
                hand_r_m: 0.056,
            },
            Self::StockyAdult => ProportionMetrics {
                shoe_h_m: 0.108,
                shoe_len_m: 0.225,
                shoe_w_m: 0.132,
                hip_y_m: 0.38,
                hip_half_x_m: 0.112,
                thigh_r_m: 0.084,
                ankle_r_m: 0.060,
                torso_h_m: 0.46,
                torso_hw_m: 0.238,
                torso_hd_m: 0.182,
                belly_bulge_m: 0.048,
                neck_h_m: 0.050,
                neck_r_m: 0.076,
                head_r_m: 0.265,
                cheek_puff: 1.08,
                shoulder_x_m: 0.220,
                upper_arm_len_m: 0.175,
                forearm_len_m: 0.165,
                arm_r_m: 0.060,
                hand_r_m: 0.060,
            },
            Self::Elder => ProportionMetrics {
                shoe_h_m: 0.098,
                shoe_len_m: 0.205,
                shoe_w_m: 0.120,
                hip_y_m: 0.36,
                hip_half_x_m: 0.095,
                thigh_r_m: 0.072,
                ankle_r_m: 0.054,
                torso_h_m: 0.43,
                torso_hw_m: 0.202,
                torso_hd_m: 0.155,
                belly_bulge_m: 0.025,
                neck_h_m: 0.050,
                neck_r_m: 0.066,
                head_r_m: 0.256,
                cheek_puff: 1.05,
                shoulder_x_m: 0.185,
                upper_arm_len_m: 0.168,
                forearm_len_m: 0.158,
                arm_r_m: 0.050,
                hand_r_m: 0.054,
            },
            Self::Teen => ProportionMetrics {
                shoe_h_m: 0.100,
                shoe_len_m: 0.210,
                shoe_w_m: 0.118,
                hip_y_m: 0.40,
                hip_half_x_m: 0.090,
                thigh_r_m: 0.068,
                ankle_r_m: 0.050,
                torso_h_m: 0.43,
                torso_hw_m: 0.178,
                torso_hd_m: 0.132,
                belly_bulge_m: 0.008,
                neck_h_m: 0.055,
                neck_r_m: 0.062,
                head_r_m: 0.254,
                cheek_puff: 1.0,
                shoulder_x_m: 0.164,
                upper_arm_len_m: 0.172,
                forearm_len_m: 0.162,
                arm_r_m: 0.047,
                hand_r_m: 0.052,
            },
            Self::Kid => ProportionMetrics {
                shoe_h_m: 0.084,
                shoe_len_m: 0.180,
                shoe_w_m: 0.108,
                hip_y_m: 0.29,
                hip_half_x_m: 0.078,
                thigh_r_m: 0.060,
                ankle_r_m: 0.044,
                torso_h_m: 0.34,
                torso_hw_m: 0.156,
                torso_hd_m: 0.122,
                belly_bulge_m: 0.016,
                neck_h_m: 0.042,
                neck_r_m: 0.056,
                head_r_m: 0.246,
                cheek_puff: 1.08,
                shoulder_x_m: 0.144,
                upper_arm_len_m: 0.142,
                forearm_len_m: 0.135,
                arm_r_m: 0.042,
                hand_r_m: 0.048,
            },
            Self::Toddler => ProportionMetrics {
                shoe_h_m: 0.072,
                shoe_len_m: 0.155,
                shoe_w_m: 0.098,
                hip_y_m: 0.23,
                hip_half_x_m: 0.070,
                thigh_r_m: 0.056,
                ankle_r_m: 0.042,
                torso_h_m: 0.28,
                torso_hw_m: 0.144,
                torso_hd_m: 0.122,
                belly_bulge_m: 0.026,
                neck_h_m: 0.034,
                neck_r_m: 0.052,
                head_r_m: 0.240,
                cheek_puff: 1.15,
                shoulder_x_m: 0.134,
                upper_arm_len_m: 0.118,
                forearm_len_m: 0.112,
                arm_r_m: 0.040,
                hand_r_m: 0.045,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Face, pose, limb, shoe, pants, hair, hat, glasses, and clothing specs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EyeStyle {
    /// Big glossy Pixar eyes with white sclera, warm iris, pupil, and double catchlights.
    OpenBright,
    /// Adorable upturned `^ ^` squinting laugh arcs.
    SquintHappy,
    /// Gentle downward-curved peaceful closed smile eyes.
    ClosedSmile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouthStyle {
    /// Joyful D-shaped open laugh with white upper teeth bar and pink tongue.
    OpenLaugh,
    /// Warm curved closed smile arc.
    GentleSmile,
    /// Cute rounded 'o' mouth (e.g. sipping through a straw).
    OpenO,
    /// Wide happy grin showing bright white teeth strip.
    Grin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MustacheStyle {
    None,
    /// Plump rounded caterpillar mustache (Orchard Farmer, BBQ Dad).
    ThickBrown,
    /// Jaunty curled-tip handlebar mustache (Chef).
    Handlebar,
}

/// Complete facial expression specification.
#[derive(Debug, Clone, Copy)]
pub struct FaceSpec {
    pub eyes: EyeStyle,
    pub mouth: MouthStyle,
    pub mustache: MustacheStyle,
    pub eye_color: [f32; 4],
    pub eyebrow_color: [f32; 4],
    pub mustache_color: [f32; 4],
    /// Subtle feminine outer-corner eyelash flick.
    pub eyelashes: bool,
    /// Cute warm dot freckles across cheeks/nose.
    pub freckles: bool,
    /// Eyebrow tilt in radians (positive = heroic/determined inward dip, negative = surprised/soft).
    pub eyebrow_tilt_rad: f32,
}

impl Default for FaceSpec {
    fn default() -> Self {
        Self {
            eyes: EyeStyle::OpenBright,
            mouth: MouthStyle::GentleSmile,
            mustache: MustacheStyle::None,
            eye_color: COLOR_EYE_BROWN,
            eyebrow_color: [0.30, 0.18, 0.11, 1.0],
            mustache_color: [0.28, 0.16, 0.10, 1.0],
            eyelashes: false,
            freckles: false,
            eyebrow_tilt_rad: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegPose {
    /// Natural standing stance with toes turned slightly outward.
    Standing,
    /// Confident wider heroic stance.
    WideStance,
    /// Mid-stride walking pose (Office Commuter).
    WalkingStride,
    /// Energetic dynamic jogging stride with bent knees (Teal Jogger).
    JoggingStride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PantsStyle {
    Jeans,
    CuffedJeans,
    Shorts,
    Slacks,
    TrackPants,
    Skirt,
    Overalls,
    Onesie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShoeStyle {
    Sneaker,
    WorkBoot,
    Loafer,
    Flat,
    Sandal,
    RainBoot,
    Slipper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleeveLength {
    Sleeveless,
    Short,
    ThreeQuarter,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandPose {
    OpenWave,
    FistGrip,
    ThumbsUp,
    PeaceSign,
    OpenRelaxed,
    OpenPalmUp,
}

/// Articulated arm & hand pose specification.
#[derive(Debug, Clone, Copy)]
pub struct ArmPoseSpec {
    /// Forward/backward shoulder swing in radians (`+` forward `+Z`, `-` back `-Z`).
    pub shoulder_pitch_rad: f32,
    /// Outward abduction from vertical down in radians (`0` = straight down, `PI/2` = T-pose, `>PI/2` = raised).
    pub shoulder_abduct_rad: f32,
    /// Elbow flexion forward/upward in radians (`0` = straight, `PI/2` = 90 deg bent).
    pub elbow_bend_rad: f32,
    /// Inward forearm sweep toward chest centerline in radians (`+` toward `X = 0`).
    pub forearm_inward_rad: f32,
    pub sleeve: SleeveLength,
    pub hand: HandPose,
    /// Optional separate sleeve color override (e.g., cream varsity jacket sleeves).
    pub sleeve_color_override: Option<[f32; 4]>,
}

impl Default for ArmPoseSpec {
    fn default() -> Self {
        Self::relaxed(SleeveLength::Short)
    }
}

impl ArmPoseSpec {
    pub fn relaxed(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.05,
            shoulder_abduct_rad: 0.24,
            elbow_bend_rad: 0.18,
            forearm_inward_rad: 0.04,
            sleeve,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        }
    }

    pub fn waving(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.16,
            shoulder_abduct_rad: 1.12,
            elbow_bend_rad: 1.48,
            forearm_inward_rad: -0.06,
            sleeve,
            hand: HandPose::OpenWave,
            sleeve_color_override: None,
        }
    }

    pub fn holding_front(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.36,
            shoulder_abduct_rad: 0.24,
            elbow_bend_rad: 1.15,
            forearm_inward_rad: 0.34,
            sleeve,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        }
    }

    pub fn holding_side(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.14,
            shoulder_abduct_rad: 0.32,
            elbow_bend_rad: 0.36,
            forearm_inward_rad: 0.0,
            sleeve,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        }
    }

    pub fn holding_high(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.30,
            shoulder_abduct_rad: 0.85,
            elbow_bend_rad: 1.35,
            forearm_inward_rad: 0.10,
            sleeve,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        }
    }

    pub fn thumbs_up(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.38,
            shoulder_abduct_rad: 0.56,
            elbow_bend_rad: 1.22,
            forearm_inward_rad: 0.10,
            sleeve,
            hand: HandPose::ThumbsUp,
            sleeve_color_override: None,
        }
    }

    pub fn peace_sign(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.25,
            shoulder_abduct_rad: 1.18,
            elbow_bend_rad: 1.25,
            forearm_inward_rad: -0.05,
            sleeve,
            hand: HandPose::PeaceSign,
            sleeve_color_override: None,
        }
    }

    pub fn palm_out(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.28,
            shoulder_abduct_rad: 0.62,
            elbow_bend_rad: 0.65,
            forearm_inward_rad: -0.10,
            sleeve,
            hand: HandPose::OpenPalmUp,
            sleeve_color_override: None,
        }
    }

    pub fn hand_on_hip(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.06,
            shoulder_abduct_rad: 0.66,
            elbow_bend_rad: 0.42,
            forearm_inward_rad: 0.82,
            sleeve,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        }
    }

    pub fn pocket(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.16,
            shoulder_abduct_rad: 0.48,
            elbow_bend_rad: 0.55,
            forearm_inward_rad: 0.68,
            sleeve,
            hand: HandPose::FistGrip,
            sleeve_color_override: None,
        }
    }

    pub fn hugging_chest(sleeve: SleeveLength) -> Self {
        Self {
            shoulder_pitch_rad: 0.42,
            shoulder_abduct_rad: 0.30,
            elbow_bend_rad: 1.25,
            forearm_inward_rad: 0.62,
            sleeve,
            hand: HandPose::OpenRelaxed,
            sleeve_color_override: None,
        }
    }

    pub fn jogging(sleeve: SleeveLength, forward: bool) -> Self {
        if forward {
            Self {
                shoulder_pitch_rad: 0.55,
                shoulder_abduct_rad: 0.32,
                elbow_bend_rad: 1.48,
                forearm_inward_rad: 0.18,
                sleeve,
                hand: HandPose::FistGrip,
                sleeve_color_override: None,
            }
        } else {
            Self {
                shoulder_pitch_rad: -0.45,
                shoulder_abduct_rad: 0.34,
                elbow_bend_rad: 1.25,
                forearm_inward_rad: 0.10,
                sleeve,
                hand: HandPose::FistGrip,
                sleeve_color_override: None,
            }
        }
    }

    pub fn with_sleeve_color(mut self, color: [f32; 4]) -> Self {
        self.sleeve_color_override = Some(color);
        self
    }

    pub fn with_hand(mut self, hand: HandPose) -> Self {
        self.hand = hand;
        self
    }
}

/// Complete specification for building the sculpted base character rig.
#[derive(Debug, Clone)]
pub struct CharacterBaseSpec {
    pub proportion: BodyProportion,
    pub skin_color: [f32; 4],
    pub torso_color: [f32; 4],
    pub pants_color: [f32; 4],
    pub pants_accent_color: Option<[f32; 4]>,
    pub pants_style: PantsStyle,
    pub leg_pose: LegPose,
    pub shoe_style: ShoeStyle,
    pub shoe_color: [f32; 4],
    pub shoe_accent_color: [f32; 4],
    pub socks_color: Option<[f32; 4]>,
    pub left_arm: ArmPoseSpec,
    pub right_arm: ArmPoseSpec,
    pub face: FaceSpec,
    /// Optional waist hem band / sweater rib color.
    pub hem_trim_color: Option<[f32; 4]>,
    /// Optional flared dress/coat skirt length factor (`0.85..1.25`, default `1.0`).
    pub skirt_length_scale: f32,
}

impl Default for CharacterBaseSpec {
    fn default() -> Self {
        Self {
            proportion: BodyProportion::Adult,
            skin_color: SKIN_LIGHT_WARM,
            torso_color: [0.36, 0.62, 0.78, 1.0],
            pants_color: [0.27, 0.42, 0.62, 1.0],
            pants_accent_color: None,
            pants_style: PantsStyle::CuffedJeans,
            leg_pose: LegPose::Standing,
            shoe_style: ShoeStyle::Sneaker,
            shoe_color: [0.32, 0.40, 0.56, 1.0],
            shoe_accent_color: COLOR_WHITE_SOLE,
            socks_color: Some([0.96, 0.95, 0.92, 1.0]),
            left_arm: ArmPoseSpec::relaxed(SleeveLength::Short),
            right_arm: ArmPoseSpec::relaxed(SleeveLength::Short),
            face: FaceSpec::default(),
            hem_trim_color: None,
            skirt_length_scale: 1.0,
        }
    }
}

/// Exact world-space anchor coordinates returned by [`build_base_character`] so sheet builders
/// attach hats, hair, glasses, clothing, and handheld props with zero guesswork or floating,
/// plus exact anatomical skeleton joint pivots for [`PersonSkeletonSpec`].
#[derive(Debug, Clone, Copy)]
pub struct CharacterRig {
    pub proportion: BodyProportion,
    pub head_center: [f32; 3],
    pub head_pivot_pos: [f32; 3],
    pub head_radius: f32,
    pub neck_pos: [f32; 3],
    pub chest_pivot_pos: [f32; 3],
    pub chest_pos: [f32; 3],
    pub spine_pos: [f32; 3],
    pub waist_pos: [f32; 3],
    pub pelvis_pos: [f32; 3],
    pub torso_half_width: f32,
    pub torso_half_depth: f32,
    pub torso_height: f32,
    pub left_shoulder_pos: [f32; 3],
    pub right_shoulder_pos: [f32; 3],
    pub left_elbow_pos: [f32; 3],
    pub right_elbow_pos: [f32; 3],
    pub left_hand_pos: [f32; 3],
    pub right_hand_pos: [f32; 3],
    pub left_hip_pos: [f32; 3],
    pub right_hip_pos: [f32; 3],
    pub left_knee_pos: [f32; 3],
    pub right_knee_pos: [f32; 3],
    pub left_ankle_pos: [f32; 3],
    pub right_ankle_pos: [f32; 3],
    pub left_foot_pos: [f32; 3],
    pub right_foot_pos: [f32; 3],
    pub back_pos: [f32; 3],
    pub skin_color: [f32; 4],
}

impl CharacterRig {
    /// Derive the exact 13-bone [`PersonSkeletonSpec`] matching this character's sculpted joints.
    pub fn to_skeleton_spec(&self) -> PersonSkeletonSpec {
        let m = self.proportion.metrics();
        PersonSkeletonSpec {
            joint_positions_m: [
                self.pelvis_pos,         // 0: Hips
                self.spine_pos,          // 1: Spine
                self.chest_pivot_pos,    // 2: Chest
                self.neck_pos,           // 3: Neck
                self.head_pivot_pos,     // 4: Head
                self.left_shoulder_pos,  // 5: UpperArmL
                self.left_elbow_pos,     // 6: ForearmL
                self.right_shoulder_pos, // 7: UpperArmR
                self.right_elbow_pos,    // 8: ForearmR
                self.left_hip_pos,       // 9: ThighL
                self.left_knee_pos,      // 10: ShinL
                self.right_hip_pos,      // 11: ThighR
                self.right_knee_pos,     // 12: ShinR
            ],
            head_center_m: self.head_center,
            head_radius_m: self.head_radius,
            left_hand_pos_m: self.left_hand_pos,
            right_hand_pos_m: self.right_hand_pos,
            left_ankle_pos_m: self.left_ankle_pos,
            right_ankle_pos_m: self.right_ankle_pos,
            torso_half_width_m: self.torso_half_width,
            torso_half_depth_m: self.torso_half_depth,
            arm_radius_m: m.arm_r_m,
            thigh_radius_m: m.thigh_r_m,
            neck_radius_m: m.neck_r_m,
        }
    }
}

/// Apply smooth `Hips <-> Spine <-> Chest` torso skinning to newly added unassigned overlay vertices.
fn skin_torso_overlay(set: &mut PersonMeshSet, rig: &CharacterRig, start_counts: [usize; 4]) {
    let skel = set
        .skeleton()
        .copied()
        .unwrap_or_else(|| rig.to_skeleton_spec());
    set.skin_unassigned_since(start_counts, |p| skin_torso_vertex(p, &skel));
}

// ---------------------------------------------------------------------------
// Surface-query helpers (exact head & torso contour projection)
// ---------------------------------------------------------------------------

/// Shared smooth Pixar lower-cheek & chin fullness deformation used by both the 17-ring
/// sculpted head mesh and [`head_surface_point`] so facial features always sit flush on skin.
#[inline]
fn pixar_head_puff(cheek_puff: f32, y_n: f32, x_n: f32, z_n: f32) -> (f32, f32) {
    let cheek_band = (-((y_n + 0.25) / 0.36).powi(2)).exp();
    let chin_band = (-((y_n + 0.70) / 0.28).powi(2)).exp();
    let front_w = (0.55 + 0.45 * z_n).clamp(0.0, 1.0);
    let puff = 1.0 + 0.085 * cheek_puff * cheek_band * (0.65 + 0.35 * x_n * x_n) * front_w;
    let z_chin_ratio = 0.036 * chin_band * z_n.max(0.0);
    (puff, z_chin_ratio)
}

/// Compute a point and outward unit normal on the exact front (`+Z`) surface of the sculpted
/// Pixar head given normalized `(nx, ny)` coordinates (in `[-0.95, 0.95]`) and outward clearance `extra_m`.
pub fn head_surface_point(
    rig: &CharacterRig,
    nx: f32,
    ny: f32,
    extra_m: f32,
) -> ([f32; 3], [f32; 3]) {
    let m = rig.proportion.metrics();
    let r = rig.head_radius;
    let rx = r * 1.00;
    let ry = r * 0.96;
    let rz = r * 0.95;
    let rad_sq = (nx * nx + ny * ny).min(0.96);
    let nz = (1.0 - rad_sq).max(0.04).sqrt();
    let sp = (1.0 - ny * ny).max(1e-4).sqrt();
    let x_n = (nx / sp).clamp(-1.0, 1.0);
    let z_n = (nz / sp).clamp(-1.0, 1.0);
    let (puff, z_chin_ratio) = pixar_head_puff(m.cheek_puff, ny, x_n, z_n);
    let base = [
        rig.head_center[0] + nx * rx * puff,
        rig.head_center[1] + ny * ry,
        rig.head_center[2] + nz * rz * puff + z_chin_ratio * r,
    ];
    let normal = normalize3([nx / (rx * puff), ny / ry, nz / (rz * puff)]);
    (add3(base, mul3(normal, extra_m)), normal)
}

/// Query `(y_m, half_width_x, half_depth_z, center_z)` of the sculpted torso ellipse at
/// normalized height `frac_y ∈ [0.0, 1.0]` (`0.0` = pelvis, `1.0` = shoulders).
pub fn torso_ellipse_at(rig: &CharacterRig, frac_y: f32) -> (f32, f32, f32, f32) {
    let t = frac_y.clamp(0.0, 1.0);
    let m = rig.proportion.metrics();
    let y = rig.pelvis_pos[1] + t * rig.torso_height;

    // Soft Pixar pear/bean profile: rounded hip/belly fullness around t = 0.25..0.55,
    // staying full through the shoulder line (t = 0.86) and rounding smoothly into the neck.
    let width_scale = if t < 0.35 {
        0.95 + 0.09 * (t / 0.35)
    } else if t < 0.84 {
        1.04 - 0.06 * ((t - 0.35) / 0.49)
    } else {
        0.98 - 0.34 * ((t - 0.84) / 0.16).powi(2)
    };
    let belly_curve = (t * PI).sin().max(0.0).powf(1.3);
    let depth_scale = 0.92 + 0.14 * belly_curve;

    let hw = m.torso_hw_m * width_scale;
    let hd = m.torso_hd_m * depth_scale + m.belly_bulge_m * 0.5 * belly_curve;
    let cz = m.belly_bulge_m * 0.55 * belly_curve;
    (y, hw, hd, cz)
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
// Core Character Builder: Base Body, Torso, Legs, Shoes, Arms, Hands, Head
// ---------------------------------------------------------------------------

/// Build the complete sculpted base character (shoes, legs, torso, neck, arms, sculpted hands,
/// soft-cheeked head, and expressive face) and return exact [`CharacterRig`] anchors.
pub fn build_base_character(set: &mut PersonMeshSet, spec: &CharacterBaseSpec) -> CharacterRig {
    let m = spec.proportion.metrics();
    let pelvis_y = m.hip_y_m;
    let waist_y = pelvis_y + m.torso_h_m * 0.40;
    let chest_y = pelvis_y + m.torso_h_m * 0.72;
    let shoulder_y = pelvis_y + m.torso_h_m * 0.82;
    let neck_y = pelvis_y + m.torso_h_m;
    let head_pivot_y = neck_y + m.neck_h_m * 0.65;
    let head_center_y = neck_y + m.neck_h_m * 0.55 + m.head_r_m * 0.88;

    let mut rig = CharacterRig {
        proportion: spec.proportion,
        head_center: [0.0, head_center_y, 0.0],
        head_pivot_pos: [0.0, head_pivot_y, 0.0],
        head_radius: m.head_r_m,
        neck_pos: [0.0, neck_y, 0.0],
        chest_pivot_pos: [0.0, chest_y, 0.0],
        chest_pos: [0.0, chest_y, m.torso_hd_m + m.belly_bulge_m * 0.4],
        spine_pos: [0.0, waist_y, 0.0],
        waist_pos: [0.0, waist_y, m.torso_hd_m + m.belly_bulge_m * 0.5],
        pelvis_pos: [0.0, pelvis_y, 0.0],
        torso_half_width: m.torso_hw_m,
        torso_half_depth: m.torso_hd_m,
        torso_height: m.torso_h_m,
        left_shoulder_pos: [m.shoulder_x_m, shoulder_y, 0.0],
        right_shoulder_pos: [-m.shoulder_x_m, shoulder_y, 0.0],
        left_elbow_pos: [m.shoulder_x_m, shoulder_y - m.upper_arm_len_m, 0.0],
        right_elbow_pos: [-m.shoulder_x_m, shoulder_y - m.upper_arm_len_m, 0.0],
        left_hand_pos: [
            m.shoulder_x_m,
            shoulder_y - m.upper_arm_len_m - m.forearm_len_m,
            0.0,
        ],
        right_hand_pos: [
            -m.shoulder_x_m,
            shoulder_y - m.upper_arm_len_m - m.forearm_len_m,
            0.0,
        ],
        left_hip_pos: [m.hip_half_x_m, pelvis_y + 0.02, 0.0],
        right_hip_pos: [-m.hip_half_x_m, pelvis_y + 0.02, 0.0],
        left_knee_pos: [m.hip_half_x_m * 1.04, pelvis_y * 0.56, 0.012],
        right_knee_pos: [-m.hip_half_x_m * 1.04, pelvis_y * 0.56, 0.012],
        left_ankle_pos: [m.hip_half_x_m * 1.06, m.shoe_h_m * 0.72, 0.0],
        right_ankle_pos: [-m.hip_half_x_m * 1.06, m.shoe_h_m * 0.72, 0.0],
        left_foot_pos: [m.hip_half_x_m, 0.0, 0.0],
        right_foot_pos: [-m.hip_half_x_m, 0.0, 0.0],
        back_pos: [0.0, chest_y - 0.02, -(m.torso_hd_m + 0.02)],
        skin_color: spec.skin_color,
    };

    // 1) Legs & shoes (smooth Hips <-> Thigh <-> Shin blend on legs; rigid ShinL/R on shoes)
    build_legs_and_shoes(set, spec, &m, pelvis_y, &mut rig);

    // 2) Sculpted lofted torso + optional skirt/hem
    build_torso(set, spec, &rig, &m);

    // 3) Smooth neck cylinder (smooth Chest <-> Neck <-> Head blend)
    let neck_start = set.vertex_counts();
    add_cylinder(
        &mut set.matte,
        [0.0, neck_y + m.neck_h_m * 0.55, 0.0],
        m.neck_r_m * 0.94,
        m.neck_r_m * 1.05,
        m.neck_h_m * 1.65,
        14,
        [0.0; 3],
        true,
        true,
        shade_color(spec.skin_color, 0.95),
    );
    let neck_skel = rig.to_skeleton_spec();
    set.skin_since(neck_start, |p| skin_neck_vertex(p, &neck_skel));

    // 4) Articulated arms & sculpted hands (smooth Chest <-> UpperArm <-> Forearm; rigid Forearm on hands)
    let (le, lh) = build_arm(set, spec, &m, &rig, rig.left_shoulder_pos, 1.0, &spec.left_arm);
    let (re, rh) = build_arm(set, spec, &m, &rig, rig.right_shoulder_pos, -1.0, &spec.right_arm);
    rig.left_elbow_pos = le;
    rig.left_hand_pos = lh;
    rig.right_elbow_pos = re;
    rig.right_hand_pos = rh;

    // 5) Soft-cheeked Pixar head + ears + expressive face (strictly rigid PersonBone::Head)
    set.with_bone(PersonBone::Head, |set| {
        build_head_and_face(set, &rig, &m, &spec.face);
    });

    // Record exact finalized 13-bone bind skeleton on the mesh set.
    set.set_skeleton(rig.to_skeleton_spec());

    rig
}

fn build_torso(
    set: &mut PersonMeshSet,
    spec: &CharacterBaseSpec,
    rig: &CharacterRig,
    m: &ProportionMetrics,
) {
    let segs = 20usize;
    let skel = rig.to_skeleton_spec();
    let torso_start = set.vertex_counts();

    // Emit lower pelvis/waist separately from upper shirt so vertex colors NEVER bleed into a
    // blurry gradient across the waist on untucked tees (`SunglassesGuy`, `SkaterBoy`, etc.).
    let emit_band = |buf: &mut MeshBuffer, fracs: &[f32], inflate: f32, col: [f32; 4]| {
        let mut rings = Vec::with_capacity(fracs.len());
        for (i, &f) in fracs.iter().enumerate() {
            let (y, hw, hd, cz) = torso_ellipse_at(rig, f);
            let cap_scale = if f <= 0.001 && i == 0 {
                0.84
            } else if f >= 0.995 && i + 1 == fracs.len() {
                0.62
            } else {
                1.0
            };
            rings.push(ellipse_ring_xz(
                y,
                (hw + inflate) * cap_scale,
                (hd + inflate) * cap_scale,
                cz,
                segs,
            ));
        }
        let refs: Vec<&[[f32; 3]]> = rings.iter().map(|r| r.as_slice()).collect();
        add_lofted_sections(buf, &refs, true, col);
    };

    match spec.pants_style {
        PantsStyle::Onesie => {
            emit_band(
                &mut set.matte,
                &[0.0, 0.14, 0.30, 0.50, 0.72, 0.88, 1.0],
                0.0,
                spec.torso_color,
            );
        }
        PantsStyle::Skirt => {
            emit_band(
                &mut set.matte,
                &[0.0, 0.18, 0.34, 0.52, 0.72, 0.88, 1.0],
                0.0,
                spec.torso_color,
            );
        }
        PantsStyle::Overalls => {
            emit_band(&mut set.matte, &[0.0, 0.15, 0.30], 0.0, spec.pants_color);
            emit_band(
                &mut set.matte,
                &[0.29, 0.50, 0.72, 0.88, 1.0],
                0.002,
                spec.torso_color,
            );
        }
        _ => {
            // Lower pants/shorts pelvis + crisp slightly overhanging rounded shirt hem!
            emit_band(&mut set.matte, &[0.0, 0.12, 0.24], 0.0, spec.pants_color);
            emit_band(
                &mut set.matte,
                &[0.17, 0.22, 0.36, 0.54, 0.74, 0.88, 1.0],
                0.008,
                spec.torso_color,
            );
        }
    }

    // Smooth pelvis dome underneath so legs join cleanly with zero gap.
    let pelvis_col = match spec.pants_style {
        PantsStyle::Onesie => spec.torso_color,
        _ => spec.pants_color,
    };
    add_sphere(
        &mut set.matte,
        [0.0, rig.pelvis_pos[1] + 0.015, 0.0],
        [m.torso_hw_m * 0.90, m.thigh_r_m * 1.05, m.torso_hd_m * 0.90],
        16,
        8,
        [0.0; 3],
        pelvis_col,
    );

    // Optional sweater / hoodie / jacket ribbed bottom hem band.
    if let Some(trim_col) = spec.hem_trim_color {
        let (hy, hw, hd, cz) = torso_ellipse_at(rig, 0.16);
        let r0 = ellipse_ring_xz(hy - 0.026, hw + 0.008, hd + 0.008, cz, segs);
        let r1 = ellipse_ring_xz(hy + 0.026, hw + 0.010, hd + 0.010, cz, segs);
        add_lofted_sections(&mut set.matte, &[&r0, &r1], true, trim_col);
    }

    // Smooth Hips <-> Spine <-> Chest blend across main torso, pelvis dome, and hem band.
    set.skin_since(torso_start, |p| skin_torso_vertex(p, &skel));

    // Flared A-line skirt / coat hem for `PantsStyle::Skirt`.
    if spec.pants_style == PantsStyle::Skirt {
        let skirt_start = set.vertex_counts();
        let len_s = spec.skirt_length_scale.clamp(0.75, 1.35);
        let (top_y, top_hw, top_hd, top_cz) = torso_ellipse_at(rig, 0.34);
        let skirt_drop = (rig.pelvis_pos[1] - m.shoe_h_m * 1.15) * 0.72 * len_s;
        let bot_y = (top_y - skirt_drop).max(m.shoe_h_m * 1.15);
        let mid_y = (top_y + bot_y) * 0.5;
        let r_top = ellipse_ring_xz(top_y, top_hw + 0.008, top_hd + 0.008, top_cz, 22);
        let r_mid = ellipse_ring_xz(
            mid_y,
            top_hw * 1.24 + 0.012,
            top_hd * 1.24 + 0.012,
            top_cz,
            22,
        );
        let r_bot = ellipse_ring_xz(
            bot_y,
            top_hw * 1.46 + 0.018,
            top_hd * 1.46 + 0.018,
            top_cz,
            22,
        );
        add_lofted_sections(&mut set.matte, &[&r_top, &r_mid, &r_bot], true, spec.pants_color);
        if let Some(acc) = spec.pants_accent_color {
            let r_hem0 = ellipse_ring_xz(
                bot_y + 0.024,
                top_hw * 1.44 + 0.020,
                top_hd * 1.44 + 0.020,
                top_cz,
                22,
            );
            let r_hem1 = ellipse_ring_xz(
                bot_y - 0.006,
                top_hw * 1.49 + 0.022,
                top_hd * 1.49 + 0.022,
                top_cz,
                22,
            );
            add_lofted_sections(&mut set.matte, &[&r_hem0, &r_hem1], false, acc);
        }
        set.skin_since(skirt_start, |p| skin_skirt_vertex(p, &skel, bot_y));
    }
}

fn build_legs_and_shoes(
    set: &mut PersonMeshSet,
    spec: &CharacterBaseSpec,
    m: &ProportionMetrics,
    pelvis_y: f32,
    rig: &mut CharacterRig,
) {
    // Compute left (+1) and right (-1) hip, knee, ankle, and shoe yaw/pitch.
    let (l_pose, r_pose) = match spec.leg_pose {
        LegPose::Standing => (
            (
                [m.hip_half_x_m, pelvis_y + 0.02, 0.0],
                [m.hip_half_x_m * 1.04, pelvis_y * 0.56, 0.012],
                [m.hip_half_x_m * 1.06, m.shoe_h_m * 0.72, 0.0],
                0.10_f32,
                0.0_f32,
            ),
            (
                [-m.hip_half_x_m, pelvis_y + 0.02, 0.0],
                [-m.hip_half_x_m * 1.04, pelvis_y * 0.56, 0.012],
                [-m.hip_half_x_m * 1.06, m.shoe_h_m * 0.72, 0.0],
                -0.10_f32,
                0.0_f32,
            ),
        ),
        LegPose::WideStance => (
            (
                [m.hip_half_x_m, pelvis_y + 0.02, 0.0],
                [m.hip_half_x_m * 1.24, pelvis_y * 0.56, 0.015],
                [m.hip_half_x_m * 1.38, m.shoe_h_m * 0.72, 0.01],
                0.20_f32,
                0.0_f32,
            ),
            (
                [-m.hip_half_x_m, pelvis_y + 0.02, 0.0],
                [-m.hip_half_x_m * 1.24, pelvis_y * 0.56, 0.015],
                [-m.hip_half_x_m * 1.38, m.shoe_h_m * 0.72, -0.01],
                -0.20_f32,
                0.0_f32,
            ),
        ),
        LegPose::WalkingStride => (
            (
                [m.hip_half_x_m, pelvis_y + 0.02, 0.0],
                [m.hip_half_x_m * 1.02, pelvis_y * 0.58, 0.075],
                [m.hip_half_x_m * 1.04, m.shoe_h_m * 0.78, 0.125],
                0.08_f32,
                -0.12_f32,
            ),
            (
                [-m.hip_half_x_m, pelvis_y + 0.02, 0.0],
                [-m.hip_half_x_m * 1.02, pelvis_y * 0.58, -0.045],
                [-m.hip_half_x_m * 1.04, m.shoe_h_m * 0.88, -0.115],
                -0.08_f32,
                0.24_f32,
            ),
        ),
        LegPose::JoggingStride => (
            (
                [m.hip_half_x_m, pelvis_y + 0.02, 0.0],
                [m.hip_half_x_m * 1.02, pelvis_y * 0.62, 0.115],
                [m.hip_half_x_m * 1.04, m.shoe_h_m * 0.85, 0.165],
                0.06_f32,
                -0.18_f32,
            ),
            (
                [-m.hip_half_x_m, pelvis_y + 0.02, 0.0],
                [-m.hip_half_x_m * 1.02, pelvis_y * 0.54, -0.055],
                [-m.hip_half_x_m * 1.04, m.shoe_h_m * 1.45, -0.165],
                -0.06_f32,
                0.48_f32,
            ),
        ),
    };

    rig.left_hip_pos = l_pose.0;
    rig.left_knee_pos = l_pose.1;
    rig.left_ankle_pos = l_pose.2;
    rig.right_hip_pos = r_pose.0;
    rig.right_knee_pos = r_pose.1;
    rig.right_ankle_pos = r_pose.2;
    let leg_skel = rig.to_skeleton_spec();

    let mut feet = [[0.0_f32; 3]; 2];
    for (idx, (side, (hip, knee, ankle, yaw, pitch))) in
        [(1.0_f32, l_pose), (-1.0_f32, r_pose)].into_iter().enumerate()
    {
        let is_left = side > 0.0;
        let leg_start = set.vertex_counts();
        let leg_r_top = m.thigh_r_m;
        let leg_r_mid = (m.thigh_r_m + m.ankle_r_m) * 0.5;
        let leg_r_bot = m.ankle_r_m;

        match spec.pants_style {
            PantsStyle::Shorts => {
                // Shorts upper leg cylinder/capsule + bare skin lower leg.
                let shorts_end = add3(hip, mul3(sub3(knee, hip), 0.92));
                add_capsule_between(&mut set.matte, hip, shorts_end, leg_r_top * 1.05, 14, 3, spec.pants_color);
                // Crisp hem cuff at bottom of shorts.
                add_cylinder_between(
                    &mut set.matte,
                    add3(hip, mul3(sub3(shorts_end, hip), 0.78)),
                    shorts_end,
                    leg_r_top * 1.09,
                    14,
                    true,
                    shade_color(spec.pants_color, 0.92),
                );
                add_capsule_between(&mut set.matte, knee, ankle, leg_r_bot * 0.92, 12, 3, spec.skin_color);
                if let Some(sock_col) = spec.socks_color {
                    let sock_top = add3(ankle, mul3(sub3(knee, ankle), 0.42));
                    add_capsule_between(&mut set.matte, sock_top, ankle, leg_r_bot * 0.98, 12, 2, sock_col);
                }
            }
            PantsStyle::Skirt => {
                // Smooth bare/tight legs beneath skirt.
                let leg_col = spec.pants_accent_color.unwrap_or(spec.skin_color);
                let upper_col = if spec.pants_accent_color.is_some() {
                    leg_col
                } else {
                    spec.skin_color
                };
                add_capsule_between(&mut set.matte, hip, knee, leg_r_mid * 0.92, 12, 3, upper_col);
                add_capsule_between(&mut set.matte, knee, ankle, leg_r_bot * 0.88, 12, 3, upper_col);
                if let Some(sock_col) = spec.socks_color {
                    let sock_top = add3(ankle, mul3(sub3(knee, ankle), 0.48));
                    add_capsule_between(&mut set.matte, sock_top, ankle, leg_r_bot * 0.96, 12, 2, sock_col);
                }
            }
            PantsStyle::CuffedJeans | PantsStyle::Overalls => {
                let cuff_top = add3(ankle, mul3(sub3(knee, ankle), 0.28));
                add_capsule_between(&mut set.matte, hip, knee, leg_r_top, 14, 3, spec.pants_color);
                add_capsule_between(&mut set.matte, knee, cuff_top, leg_r_mid * 0.98, 14, 3, spec.pants_color);
                let cuff_col = spec
                    .pants_accent_color
                    .unwrap_or_else(|| blend_color(spec.pants_color, [0.85, 0.90, 0.96, 1.0], 0.35));
                add_capsule_between(&mut set.matte, cuff_top, ankle, leg_r_bot * 1.15, 14, 3, cuff_col);
            }
            PantsStyle::TrackPants => {
                add_capsule_between(&mut set.matte, hip, knee, leg_r_top, 14, 3, spec.pants_color);
                add_capsule_between(&mut set.matte, knee, ankle, leg_r_mid * 0.94, 14, 3, spec.pants_color);
                let stripe_col = spec.pants_accent_color.unwrap_or([0.96, 0.97, 0.98, 1.0]);
                let p0 = [hip[0] + side * leg_r_top * 0.95, hip[1] - 0.02, hip[2]];
                let p1 = [knee[0] + side * leg_r_mid * 0.92, knee[1], knee[2]];
                let p2 = [ankle[0] + side * leg_r_bot * 0.92, ankle[1] + 0.02, ankle[2]];
                add_tube_path(&mut set.matte, &[p0, p1, p2], 0.011, 6, false, true, stripe_col);
            }
            PantsStyle::Onesie => {
                let onesie_col = spec.torso_color;
                add_capsule_between(&mut set.matte, hip, knee, leg_r_top * 1.04, 14, 3, onesie_col);
                add_capsule_between(&mut set.matte, knee, ankle, leg_r_mid * 0.98, 14, 3, onesie_col);
            }
            PantsStyle::Jeans | PantsStyle::Slacks => {
                // Slightly slim lower-leg capsule when tucked inside tall glossy rubber rain boots
                // so dark leggings never poke through the boot shaft under high-knee Panic flex.
                let lower_r = if spec.shoe_style == ShoeStyle::RainBoot {
                    leg_r_bot * 0.84
                } else {
                    leg_r_mid * 0.95
                };
                add_capsule_between(&mut set.matte, hip, knee, leg_r_top, 14, 3, spec.pants_color);
                add_capsule_between(&mut set.matte, knee, ankle, lower_r, 14, 3, spec.pants_color);
            }
        }

        set.skin_since(leg_start, |p| skin_leg_vertex(p, &leg_skel, is_left));

        let foot_center = [ankle[0], (ankle[1] - m.shoe_h_m * 0.72).max(0.0), ankle[2] + m.shoe_len_m * 0.14];
        let shin_bone = if is_left {
            PersonBone::ShinL
        } else {
            PersonBone::ShinR
        };
        set.with_bone(shin_bone, |set| {
            build_shoe(set, spec, m, foot_center, yaw, pitch);
        });
        feet[idx] = foot_center;
    }

    rig.left_foot_pos = feet[0];
    rig.right_foot_pos = feet[1];
}

fn build_shoe(
    set: &mut PersonMeshSet,
    spec: &CharacterBaseSpec,
    m: &ProportionMetrics,
    foot_ground: [f32; 3],
    yaw: f32,
    pitch: f32,
) {
    let rot = [pitch, yaw, 0.0];
    let w = m.shoe_w_m;
    let h = m.shoe_h_m;
    let l = m.shoe_len_m;
    let cy = foot_ground[1] + h * 0.50;
    let center = [foot_ground[0], cy, foot_ground[2]];

    match spec.shoe_style {
        ShoeStyle::Sneaker => {
            // Thick white rubber outsole
            add_rounded_box(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.18, center[2]],
                [w * 1.04, h * 0.34, l * 1.02],
                h * 0.12,
                2,
                rot,
                spec.shoe_accent_color,
            );
            // Plump rounded sneaker upper
            add_sphere(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.52, center[2] + l * 0.02],
                [w * 0.50, h * 0.42, l * 0.50],
                14,
                8,
                rot,
                spec.shoe_color,
            );
            // Crisp contrasting toe cap
            add_sphere(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.40, center[2] + l * 0.34],
                [w * 0.43, h * 0.28, l * 0.20],
                12,
                6,
                rot,
                spec.shoe_accent_color,
            );
            // Two neat lace bars across top of shoe
            for kz in [0.06_f32, 0.18] {
                add_rounded_box(
                    &mut set.matte,
                    [center[0], foot_ground[1] + h * 0.80, center[2] + l * kz],
                    [w * 0.44, 0.012, 0.016],
                    0.004,
                    1,
                    rot,
                    spec.shoe_accent_color,
                );
            }
        }
        ShoeStyle::WorkBoot => {
            // Chunky lugged dark sole
            add_rounded_box(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.20, center[2]],
                [w * 1.08, h * 0.38, l * 1.05],
                h * 0.10,
                2,
                rot,
                COLOR_DARK_SOLE,
            );
            // Plump rounded leather toe & vamp
            add_sphere(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.56, center[2] + l * 0.04],
                [w * 0.52, h * 0.46, l * 0.50],
                14,
                8,
                rot,
                spec.shoe_color,
            );
            // Padded ankle collar rising slightly above the boot
            add_cylinder(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.98, center[2] - l * 0.12],
                w * 0.48,
                w * 0.50,
                h * 0.52,
                14,
                rot,
                true,
                true,
                shade_color(spec.shoe_color, 0.88),
            );
            // Padded collar rim
            add_torus(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 1.22, center[2] - l * 0.12],
                w * 0.46,
                0.015,
                14,
                6,
                rot,
                spec.shoe_accent_color,
            );
        }
        ShoeStyle::Loafer => {
            add_rounded_box(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.15, center[2]],
                [w * 1.00, h * 0.28, l * 1.00],
                h * 0.09,
                2,
                rot,
                COLOR_DARK_SOLE,
            );
            add_sphere(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.48, center[2] + l * 0.02],
                [w * 0.49, h * 0.40, l * 0.50],
                14,
                8,
                rot,
                spec.shoe_color,
            );
        }
        ShoeStyle::Flat => {
            add_rounded_box(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.13, center[2]],
                [w * 0.96, h * 0.22, l * 0.96],
                h * 0.08,
                2,
                rot,
                COLOR_DARK_SOLE,
            );
            add_sphere(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.40, center[2] + l * 0.03],
                [w * 0.47, h * 0.34, l * 0.48],
                14,
                8,
                rot,
                spec.shoe_color,
            );
            // Mary-Jane top strap
            add_rounded_box(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.68, center[2] + l * 0.04],
                [w * 0.72, 0.014, 0.022],
                0.005,
                1,
                rot,
                shade_color(spec.shoe_color, 0.85),
            );
        }
        ShoeStyle::Sandal => {
            // Contoured cork/leather sandal footbed
            add_rounded_box(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.16, center[2]],
                [w * 0.98, h * 0.28, l * 0.98],
                h * 0.09,
                2,
                rot,
                spec.shoe_color,
            );
            // Cute rounded bare foot inside sandal
            add_sphere(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.44, center[2] + l * 0.02],
                [w * 0.43, h * 0.32, l * 0.44],
                12,
                6,
                rot,
                spec.skin_color,
            );
            // Two soft leather straps
            for kz in [-0.04_f32, 0.22] {
                add_rounded_box(
                    &mut set.matte,
                    [center[0], foot_ground[1] + h * 0.56, center[2] + l * kz],
                    [w * 0.92, h * 0.32, 0.026],
                    0.008,
                    1,
                    rot,
                    spec.shoe_accent_color,
                );
            }
        }
        ShoeStyle::RainBoot => {
            // Glossy rubber rain boot!
            add_rounded_box(
                &mut set.glossy,
                [center[0], foot_ground[1] + h * 0.18, center[2]],
                [w * 1.04, h * 0.32, l * 1.02],
                h * 0.10,
                2,
                rot,
                shade_color(spec.shoe_color, 0.88),
            );
            add_sphere(
                &mut set.glossy,
                [center[0], foot_ground[1] + h * 0.50, center[2] + l * 0.04],
                [w * 0.50, h * 0.42, l * 0.50],
                14,
                8,
                rot,
                spec.shoe_color,
            );
            add_cylinder(
                &mut set.glossy,
                [center[0], foot_ground[1] + h * 1.06, center[2] - l * 0.14],
                w * 0.56,
                w * 0.52,
                h * 0.96,
                14,
                rot,
                true,
                true,
                spec.shoe_color,
            );
            add_torus(
                &mut set.glossy,
                [center[0], foot_ground[1] + h * 1.54, center[2] - l * 0.14],
                w * 0.56,
                0.014,
                14,
                6,
                rot,
                spec.shoe_accent_color,
            );
        }
        ShoeStyle::Slipper => {
            // Chunky plush critter/dino slipper with cute white front claws!
            add_sphere(
                &mut set.matte,
                [center[0], foot_ground[1] + h * 0.46, center[2] + l * 0.05],
                [w * 0.56, h * 0.46, l * 0.54],
                14,
                8,
                rot,
                spec.shoe_color,
            );
            for cx in [-0.26_f32, 0.0, 0.26] {
                add_sphere(
                    &mut set.matte,
                    [
                        center[0] + cx * w,
                        foot_ground[1] + h * 0.34,
                        center[2] + l * 0.52,
                    ],
                    [0.015, 0.016, 0.020],
                    8,
                    5,
                    rot,
                    spec.shoe_accent_color,
                );
            }
        }
    }
}

fn build_arm(
    set: &mut PersonMeshSet,
    spec: &CharacterBaseSpec,
    m: &ProportionMetrics,
    rig: &CharacterRig,
    shoulder: [f32; 3],
    side: f32,
    arm: &ArmPoseSpec,
) -> ([f32; 3], [f32; 3]) {
    let (sa, ca) = arm.shoulder_abduct_rad.sin_cos();
    let (sp, cp) = arm.shoulder_pitch_rad.sin_cos();
    let in_xy = [side * sa, -ca, 0.0];
    let upper_dir = normalize3([in_xy[0] * cp, in_xy[1] * cp, sp]);
    let elbow = add3(shoulder, mul3(upper_dir, m.upper_arm_len_m));

    // Flex forearm smoothly forward when arm hangs down, and UPWARD toward head height (+Y)
    // when arm is abducted outward (waving, peace sign, heroic fist-pump)!
    let abduct_w = ((arm.shoulder_abduct_rad - 0.48) / 0.65).clamp(0.0, 1.0);
    let bend_ref = normalize3([
        -side * 0.14 * abduct_w,
        0.35 + 0.63 * abduct_w,
        0.94 - 0.72 * abduct_w,
    ]);
    let hinge_raw = cross3(upper_dir, bend_ref);
    let hinge = if dot3(hinge_raw, hinge_raw) > 1e-4 {
        normalize3(hinge_raw)
    } else {
        [-1.0, 0.0, 0.0]
    };
    let flexed = rotate_around_axis(upper_dir, hinge, arm.elbow_bend_rad);
    // Sweep forearm inward toward torso center (-side X) when forearm_inward_rad > 0.
    let mut forearm_dir = rotate_around_axis(flexed, [0.0, 1.0, 0.0], -side * arm.forearm_inward_rad);
    // Also nudge inward slightly in X when arm is hanging down (hand_on_hip / pocket).
    if arm.forearm_inward_rad > 0.35 && flexed[1] < -0.25 {
        forearm_dir = normalize3(add3(forearm_dir, [-side * arm.forearm_inward_rad * 0.55, 0.0, 0.12]));
    }
    let wrist = add3(elbow, mul3(forearm_dir, m.forearm_len_m));

    let sleeve_col = arm.sleeve_color_override.unwrap_or(spec.torso_color);
    let cuff_col = shade_color(sleeve_col, 0.90);

    // Seamless sloped clavicle-to-deltoid blend tucked inside the upper torso shoulder line
    // (no detached vertical hot-dog shoulder caps!).
    let shoulder_cap_col = if arm.sleeve == SleeveLength::Sleeveless {
        spec.skin_color
    } else {
        sleeve_col
    };
    let is_left = side > 0.0;
    let fore_bone = if is_left {
        PersonBone::ForearmL
    } else {
        PersonBone::ForearmR
    };
    let clav_start = set.vertex_counts();
    let clav_anchor = [
        side * m.torso_hw_m * 0.54,
        shoulder[1] + m.arm_r_m * 0.12,
        shoulder[2],
    ];
    let arm_start = add3(shoulder, mul3(upper_dir, m.arm_r_m * 0.25));
    add_capsule_between(
        &mut set.matte,
        clav_anchor,
        arm_start,
        m.arm_r_m * 0.94,
        12,
        3,
        shoulder_cap_col,
    );
    set.skin_since(clav_start, |p| {
        skin_clavicle_vertex(p, clav_anchor, arm_start, is_left)
    });

    let limb_start = set.vertex_counts();
    match arm.sleeve {
        SleeveLength::Sleeveless => {
            add_capsule_between(&mut set.matte, shoulder, elbow, m.arm_r_m * 0.88, 12, 3, spec.skin_color);
            add_capsule_between(&mut set.matte, elbow, wrist, m.arm_r_m * 0.78, 12, 3, spec.skin_color);
        }
        SleeveLength::Short => {
            let sleeve_end = add3(shoulder, mul3(upper_dir, m.upper_arm_len_m * 0.76));
            add_capsule_between(&mut set.matte, shoulder, sleeve_end, m.arm_r_m * 1.02, 12, 3, sleeve_col);
            add_capsule_between(&mut set.matte, sleeve_end, elbow, m.arm_r_m * 0.86, 12, 3, spec.skin_color);
            add_capsule_between(&mut set.matte, elbow, wrist, m.arm_r_m * 0.78, 12, 3, spec.skin_color);
        }
        SleeveLength::ThreeQuarter => {
            let sleeve_end = add3(elbow, mul3(forearm_dir, m.forearm_len_m * 0.45));
            add_capsule_between(&mut set.matte, shoulder, elbow, m.arm_r_m * 1.00, 12, 3, sleeve_col);
            add_capsule_between(&mut set.matte, elbow, sleeve_end, m.arm_r_m * 0.96, 12, 3, sleeve_col);
            add_capsule_between(&mut set.matte, sleeve_end, wrist, m.arm_r_m * 0.78, 12, 3, spec.skin_color);
        }
        SleeveLength::Long => {
            let cuff_start = add3(elbow, mul3(forearm_dir, m.forearm_len_m * 0.78));
            add_capsule_between(&mut set.matte, shoulder, elbow, m.arm_r_m * 1.00, 12, 3, sleeve_col);
            add_capsule_between(&mut set.matte, elbow, cuff_start, m.arm_r_m * 0.94, 12, 3, sleeve_col);
            add_capsule_between(&mut set.matte, cuff_start, wrist, m.arm_r_m * 0.90, 12, 2, cuff_col);
        }
    }

    let mut arm_skel = rig.to_skeleton_spec();
    if is_left {
        arm_skel.joint_positions_m[PersonBone::UpperArmL.index()] = shoulder;
        arm_skel.joint_positions_m[PersonBone::ForearmL.index()] = elbow;
        arm_skel.left_hand_pos_m = wrist;
    } else {
        arm_skel.joint_positions_m[PersonBone::UpperArmR.index()] = shoulder;
        arm_skel.joint_positions_m[PersonBone::ForearmR.index()] = elbow;
        arm_skel.right_hand_pos_m = wrist;
    }
    set.skin_since(limb_start, |p| skin_arm_vertex(p, &arm_skel, is_left));

    let hand_center = set.with_bone(fore_bone, |set| {
        build_hand(set, wrist, forearm_dir, side, m.hand_r_m, arm.hand, spec.skin_color)
    });
    (elbow, hand_center)
}

fn build_hand(
    set: &mut PersonMeshSet,
    wrist: [f32; 3],
    dir: [f32; 3],
    side: f32,
    hand_r: f32,
    pose: HandPose,
    skin: [f32; 4],
) -> [f32; 3] {
    let fwd = normalize3(dir);
    // When waving/peace-signing with forearm raised upward, orient the palm broadside toward +Z
    // so fingers splay cleanly left-to-right facing the viewer!
    let ref_up = if (pose == HandPose::OpenWave || pose == HandPose::PeaceSign) && fwd[1] > 0.42 {
        [0.0, 0.0, 1.0]
    } else if fwd[1].abs() < 0.88 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let across = normalize3(cross3(ref_up, fwd));
    let palm_n = normalize3(cross3(fwd, across));
    let palm_center = add3(wrist, mul3(fwd, hand_r * 0.85));

    // Plump rounded Pixar palm
    add_sphere(
        &mut set.matte,
        palm_center,
        [hand_r * 0.92, hand_r * 0.88, hand_r * 0.88],
        12,
        7,
        [0.0; 3],
        skin,
    );

    let f_r = hand_r * 0.25;
    let f_len = hand_r * 0.95;

    match pose {
        HandPose::OpenWave | HandPose::OpenRelaxed | HandPose::OpenPalmUp => {
            let splay = if pose == HandPose::OpenWave { 0.45 } else { 0.22 };
            for (k, off) in [-0.62_f32, -0.22, 0.18, 0.56].iter().enumerate() {
                let len_k = f_len * if k == 3 { 0.78 } else if k == 1 { 1.05 } else { 0.94 };
                let base = add3(
                    palm_center,
                    add3(mul3(fwd, hand_r * 0.45), mul3(across, side * off * hand_r * 0.78)),
                );
                let f_dir = normalize3(add3(fwd, mul3(across, side * off * splay)));
                let tip = add3(base, mul3(f_dir, len_k));
                add_capsule_between(&mut set.matte, base, tip, f_r, 8, 2, skin);
            }
            // Cute thumb angled out
            let t_base = add3(palm_center, mul3(across, -side * hand_r * 0.62));
            let t_dir = normalize3(add3(mul3(fwd, 0.55), mul3(across, -side * 0.82)));
            let t_tip = add3(t_base, mul3(t_dir, f_len * 0.88));
            add_capsule_between(&mut set.matte, t_base, t_tip, f_r * 1.12, 8, 2, skin);
        }
        HandPose::FistGrip => {
            // Curled rounded fingers forming a clean grip pad
            for off in [-0.46_f32, -0.15, 0.16, 0.46] {
                let knuckle = add3(
                    palm_center,
                    add3(
                        mul3(fwd, hand_r * 0.58),
                        add3(mul3(across, side * off * hand_r * 0.70), mul3(palm_n, hand_r * 0.22)),
                    ),
                );
                add_sphere(&mut set.matte, knuckle, [f_r * 1.15; 3], 8, 5, [0.0; 3], skin);
            }
            // Wrapped thumb over curled fingers
            let t0 = add3(palm_center, mul3(across, -side * hand_r * 0.55));
            let t1 = add3(
                palm_center,
                add3(mul3(fwd, hand_r * 0.48), mul3(palm_n, hand_r * 0.45)),
            );
            add_capsule_between(&mut set.matte, t0, t1, f_r * 1.12, 8, 2, skin);
        }
        HandPose::ThumbsUp => {
            // Curled fingers + prominent upright sculpted thumb!
            for off in [-0.40_f32, -0.12, 0.16, 0.42] {
                let knuckle = add3(
                    palm_center,
                    add3(mul3(fwd, hand_r * 0.52), mul3(across, side * off * hand_r * 0.62)),
                );
                add_sphere(&mut set.matte, knuckle, [f_r * 1.12; 3], 8, 5, [0.0; 3], skin);
            }
            let t_base = add3(palm_center, [0.0, hand_r * 0.42, 0.0]);
            let t_tip = add3(t_base, [0.0, f_len * 1.35, 0.02]);
            add_capsule_between(&mut set.matte, t_base, t_tip, f_r * 1.25, 10, 3, skin);
        }
        HandPose::PeaceSign => {
            // Two curled fingers + prominent V-splayed index & middle fingers pointing up!
            for off in [0.22_f32, 0.50] {
                let curl = add3(
                    palm_center,
                    add3(mul3(fwd, hand_r * 0.42), mul3(across, side * off * hand_r * 0.65)),
                );
                add_sphere(&mut set.matte, curl, [f_r * 1.12; 3], 8, 5, [0.0; 3], skin);
            }
            let v_up = [0.0, 1.0, 0.14];
            let v1_base = add3(palm_center, [side * hand_r * 0.18, hand_r * 0.42, 0.0]);
            let v1_tip = add3(v1_base, mul3(normalize3([side * 0.30, v_up[1], v_up[2]]), f_len * 1.35));
            let v2_base = add3(palm_center, [-side * hand_r * 0.18, hand_r * 0.42, 0.0]);
            let v2_tip = add3(v2_base, mul3(normalize3([-side * 0.30, v_up[1], v_up[2]]), f_len * 1.35));
            add_capsule_between(&mut set.matte, v1_base, v1_tip, f_r * 1.05, 8, 2, skin);
            add_capsule_between(&mut set.matte, v2_base, v2_tip, f_r * 1.05, 8, 2, skin);
        }
    }

    palm_center
}

fn build_head_and_face(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    m: &ProportionMetrics,
    face: &FaceSpec,
) {
    let c = rig.head_center;
    let r = rig.head_radius;
    let skin = rig.skin_color;

    // 1) Single continuous C-infinity smooth soft-cheeked Pixar chibi head (zero intersecting
    // sphere seams or concave jaw shadow creases!).
    let lat_rings = 16usize;
    let lon_segs = 28usize;
    let mut head_rings = Vec::with_capacity(lat_rings + 1);
    for k in 0..=lat_rings {
        let v = k as f32 / lat_rings as f32;
        let phi = (0.04 + 0.92 * v) * PI;
        let (sp, cp) = phi.sin_cos();
        let y_n = cp;
        let mut ring = Vec::with_capacity(lon_segs);
        for s in 0..lon_segs {
            let theta = (s as f32 / lon_segs as f32) * TAU;
            let (z_n, x_n) = theta.sin_cos();
            let (puff, z_chin_ratio) = pixar_head_puff(m.cheek_puff, y_n, x_n, z_n);
            ring.push([
                c[0] + r * 1.00 * sp * x_n * puff,
                c[1] + r * 0.96 * y_n,
                c[2] + r * 0.95 * sp * z_n * puff + z_chin_ratio * r,
            ]);
        }
        head_rings.push(ring);
    }
    let head_refs: Vec<&[[f32; 3]]> = head_rings.iter().map(|rg| rg.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &head_refs, true, skin);

    // 3) Cute rounded cup ears with warm shaded inner dimple
    let ear_inner = shade_color(nose_tint(skin), 0.88);
    for side in [-1.0_f32, 1.0] {
        add_sphere(
            &mut set.matte,
            [c[0] + side * r * 0.97, c[1] - r * 0.06, c[2] - r * 0.02],
            [r * 0.16, r * 0.21, r * 0.14],
            12,
            7,
            [0.0, 0.0, -side * 0.12],
            skin,
        );
        add_sphere(
            &mut set.matte,
            [c[0] + side * r * 1.01, c[1] - r * 0.07, c[2] + r * 0.05],
            [r * 0.08, r * 0.11, r * 0.06],
            8,
            5,
            [0.0; 3],
            ear_inner,
        );
    }

    // 4) Soft rosy cheek blush patches hugging the lower cheek contour
    let blush = cheek_blush_color(skin);
    for side in [-1.0_f32, 1.0] {
        let (bp, _) = head_surface_point(rig, side * 0.50, -0.22, -r * 0.015);
        add_sphere(
            &mut set.matte,
            bp,
            [r * 0.16, r * 0.105, r * 0.055],
            12,
            6,
            [0.0, side * 0.42, 0.0],
            blush,
        );
        if face.freckles {
            let f_col = shade_color(skin, 0.72);
            for (fx, fy) in [(0.44_f32, -0.15_f32), (0.52, -0.18), (0.47, -0.24)] {
                let (fp, _) = head_surface_point(rig, side * fx, fy, r * 0.012);
                add_sphere(&mut set.matte, fp, [r * 0.018; 3], 6, 4, [0.0; 3], f_col);
            }
        }
    }

    // 5) Cute plump button nose
    let (nose_p, _) = head_surface_point(rig, 0.0, -0.07, r * 0.055);
    add_sphere(
        &mut set.matte,
        nose_p,
        [r * 0.155, r * 0.115, r * 0.135],
        14,
        8,
        [0.0; 3],
        nose_tint(skin),
    );

    // 6) Expressive stylized eyes + sculpted eyebrows
    build_eyes_and_brows(set, rig, face);

    // 7) Optional mustache (sits cleanly between nose and mouth)
    build_mustache(set, rig, face);

    // 8) Expressive sculpted mouth
    build_mouth(set, rig, face);
}

fn build_eyes_and_brows(set: &mut PersonMeshSet, rig: &CharacterRig, face: &FaceSpec) {
    let r = rig.head_radius;

    for side in [-1.0_f32, 1.0] {
        let eye_nx = side * 0.33;
        let eye_ny = 0.09;
        let yaw = side * 0.26;

        match face.eyes {
            EyeStyle::OpenBright => {
                let (sclera_p, n) = head_surface_point(rig, eye_nx, eye_ny, -r * 0.022);
                // Soft glossy white sclera (warm friendly proportions, not startled wide ring)
                add_sphere(
                    &mut set.glossy,
                    sclera_p,
                    [r * 0.168, r * 0.194, r * 0.088],
                    16,
                    9,
                    [0.0, yaw, 0.0],
                    COLOR_EYE_WHITE,
                );
                // Large warm dark-chocolate glossy iris filling ~76% of the eye oval!
                let iris_p = add3(
                    sclera_p,
                    add3(mul3(n, r * 0.036), [-side * r * 0.010, -r * 0.006, 0.0]),
                );
                add_sphere(
                    &mut set.glossy,
                    iris_p,
                    [r * 0.144, r * 0.164, r * 0.076],
                    14,
                    8,
                    [0.0, yaw, 0.0],
                    face.eye_color,
                );
                // Deep dark pupil
                let pupil_p = add3(iris_p, mul3(n, r * 0.028));
                add_sphere(
                    &mut set.glossy,
                    pupil_p,
                    [r * 0.098, r * 0.114, r * 0.058],
                    12,
                    7,
                    [0.0, yaw, 0.0],
                    COLOR_EYE_DARK,
                );
                // Crisp primary & tiny secondary Pixar specular catchlights!
                let hl1 = add3(pupil_p, add3(mul3(n, r * 0.040), [r * 0.044, r * 0.056, 0.0]));
                add_sphere(
                    &mut set.glossy,
                    hl1,
                    [r * 0.044, r * 0.046, r * 0.030],
                    8,
                    5,
                    [0.0; 3],
                    COLOR_EYE_WHITE,
                );
                let hl2 = add3(pupil_p, add3(mul3(n, r * 0.038), [-r * 0.042, -r * 0.050, 0.0]));
                add_sphere(
                    &mut set.glossy,
                    hl2,
                    [r * 0.020, r * 0.021, r * 0.016],
                    6,
                    4,
                    [0.0; 3],
                    COLOR_EYE_WHITE,
                );
                // Soft curved upper eyelid/lash rim hugging top of sclera
                let mut lash_pts = Vec::with_capacity(7);
                for k in 0..=6 {
                    let u = k as f32 / 6.0;
                    let ang = PI * (0.12 + 0.76 * u);
                    let lx = eye_nx + ang.cos() * 0.178;
                    let ly = eye_ny + ang.sin() * 0.194;
                    let (lp, _) = head_surface_point(rig, lx, ly, r * 0.034);
                    lash_pts.push(lp);
                }
                add_tube_path(&mut set.matte, &lash_pts, r * 0.025, 6, false, true, COLOR_LASH_DARK);

                if face.eyelashes {
                    // Subtle outer eyelash flick
                    let (p0, _) = head_surface_point(rig, eye_nx + side * 0.15, eye_ny + 0.08, r * 0.038);
                    let (p1, _) = head_surface_point(rig, eye_nx + side * 0.22, eye_ny + 0.13, r * 0.042);
                    add_capsule_between(&mut set.matte, p0, p1, r * 0.018, 6, 2, COLOR_LASH_DARK);
                }
            }
            EyeStyle::SquintHappy => {
                // Adorable curved upturned `^ ^` squinting laugh arcs
                let mut pts = Vec::with_capacity(7);
                for k in 0..=6 {
                    let t = (k as f32 / 6.0) * 2.0 - 1.0;
                    let lx = eye_nx + t * 0.165;
                    let ly = eye_ny + 0.08 * (1.0 - t * t) - 0.02;
                    let (lp, _) = head_surface_point(rig, lx, ly, r * 0.028);
                    pts.push(lp);
                }
                add_tube_path(&mut set.matte, &pts, r * 0.032, 7, false, true, COLOR_LASH_DARK);
            }
            EyeStyle::ClosedSmile => {
                let mut pts = Vec::with_capacity(7);
                for k in 0..=6 {
                    let t = (k as f32 / 6.0) * 2.0 - 1.0;
                    let lx = eye_nx + t * 0.155;
                    let ly = eye_ny - 0.06 * (1.0 - t * t) + 0.03;
                    let (lp, _) = head_surface_point(rig, lx, ly, r * 0.026);
                    pts.push(lp);
                }
                add_tube_path(&mut set.matte, &pts, r * 0.026, 7, false, true, COLOR_LASH_DARK);
            }
        }

        // Sculpted curved eyebrows
        let mut brow_pts = Vec::with_capacity(6);
        for k in 0..=5 {
            let t = (k as f32 / 5.0) * 2.0 - 1.0; // -1..1 in X
            let lx = eye_nx + t * 0.16;
            let tilt_y = -side * t * face.eyebrow_tilt_rad.sin() * 0.14;
            let ly = eye_ny + 0.29 + 0.048 * (1.0 - t * t) + tilt_y;
            let (bp, _) = head_surface_point(rig, lx, ly, r * 0.035);
            brow_pts.push(bp);
        }
        add_tube_path(&mut set.matte, &brow_pts, r * 0.034, 7, false, true, face.eyebrow_color);
    }
}

fn build_mustache(set: &mut PersonMeshSet, rig: &CharacterRig, face: &FaceSpec) {
    let r = rig.head_radius;
    match face.mustache {
        MustacheStyle::None => {}
        MustacheStyle::ThickBrown => {
            // Plump two-lobed bushy mustache sitting right under the button nose
            for side in [-1.0_f32, 1.0] {
                let (p0, _) = head_surface_point(rig, side * 0.05, -0.20, r * 0.055);
                let (p1, _) = head_surface_point(rig, side * 0.16, -0.22, r * 0.060);
                let (p2, _) = head_surface_point(rig, side * 0.27, -0.27, r * 0.045);
                add_variable_tube_path(
                    &mut set.matte,
                    &[
                        (p0, r * 0.072, face.mustache_color),
                        (p1, r * 0.078, face.mustache_color),
                        (p2, r * 0.042, face.mustache_color),
                    ],
                    8,
                    true,
                );
            }
        }
        MustacheStyle::Handlebar => {
            // Classic playful upturned chef handlebar mustache
            for side in [-1.0_f32, 1.0] {
                let (p0, _) = head_surface_point(rig, side * 0.04, -0.20, r * 0.060);
                let (p1, _) = head_surface_point(rig, side * 0.16, -0.22, r * 0.068);
                let (p2, _) = head_surface_point(rig, side * 0.30, -0.24, r * 0.058);
                let (p3, _) = head_surface_point(rig, side * 0.39, -0.17, r * 0.038);
                add_variable_tube_path(
                    &mut set.matte,
                    &[
                        (p0, r * 0.068, face.mustache_color),
                        (p1, r * 0.076, face.mustache_color),
                        (p2, r * 0.052, face.mustache_color),
                        (p3, r * 0.026, face.mustache_color),
                    ],
                    8,
                    true,
                );
            }
        }
    }
}

fn build_mouth(set: &mut PersonMeshSet, rig: &CharacterRig, face: &FaceSpec) {
    let r = rig.head_radius;
    let mouth_ny = if face.mustache == MustacheStyle::None {
        -0.34
    } else {
        -0.39
    };

    match face.mouth {
        MouthStyle::OpenLaugh => {
            // Wide joyful D-shaped laugh cavity + bright white upper teeth + cute pink tongue!
            let (cav_p, n) = head_surface_point(rig, 0.0, mouth_ny - 0.02, -r * 0.008);
            add_sphere(
                &mut set.matte,
                cav_p,
                [r * 0.242, r * 0.156, r * 0.072],
                16,
                8,
                [0.0; 3],
                COLOR_MOUTH_DARK,
            );
            // Curved white upper teeth bar across the top of the open laugh
            let mut teeth_pts = Vec::with_capacity(7);
            for k in 0..=6 {
                let t = (k as f32 / 6.0) * 2.0 - 1.0;
                let tx = t * 0.190;
                let ty = mouth_ny + 0.052 - 0.014 * t * t;
                let (tp, _) = head_surface_point(rig, tx, ty, r * 0.042);
                teeth_pts.push(tp);
            }
            add_tube_path(&mut set.glossy, &teeth_pts, r * 0.032, 7, false, true, COLOR_TEETH_WHITE);

            // Cute rosy-pink tongue nestled inside lower half of mouth
            let tongue_p = add3(cav_p, add3(mul3(n, r * 0.040), [0.0, -r * 0.068, 0.0]));
            add_sphere(
                &mut set.matte,
                tongue_p,
                [r * 0.132, r * 0.068, r * 0.050],
                12,
                6,
                [0.0; 3],
                COLOR_TONGUE_PINK,
            );

            // Soft upper lip edge keeping the D-shape crisp
            let mut lip_pts = Vec::with_capacity(7);
            for k in 0..=6 {
                let t = (k as f32 / 6.0) * 2.0 - 1.0;
                let lx = t * 0.245;
                let ly = mouth_ny + 0.094 + 0.012 * t * t;
                let (lp, _) = head_surface_point(rig, lx, ly, r * 0.030);
                lip_pts.push(lp);
            }
            add_tube_path(&mut set.matte, &lip_pts, r * 0.024, 6, false, true, rig.skin_color);
        }
        MouthStyle::GentleSmile => {
            let mut pts = Vec::with_capacity(9);
            for k in 0..=8 {
                let t = (k as f32 / 8.0) * 2.0 - 1.0;
                let mx = t * 0.205;
                let my = mouth_ny + 0.078 * t * t - 0.02;
                let (mp, _) = head_surface_point(rig, mx, my, r * 0.026);
                pts.push(mp);
            }
            add_tube_path(&mut set.matte, &pts, r * 0.030, 8, false, true, COLOR_SMILE_LINE);
        }
        MouthStyle::Grin => {
            // Wide cheerful teeth-showing grin
            let mut dark_pts = Vec::with_capacity(9);
            let mut teeth_pts = Vec::with_capacity(7);
            for k in 0..=8 {
                let t = (k as f32 / 8.0) * 2.0 - 1.0;
                let mx = t * 0.225;
                let my = mouth_ny + 0.078 * t * t - 0.02;
                let (mp, _) = head_surface_point(rig, mx, my, r * 0.024);
                dark_pts.push(mp);
            }
            for k in 0..=6 {
                let t = (k as f32 / 6.0) * 2.0 - 1.0;
                let mx = t * 0.185;
                let my = mouth_ny + 0.068 * t * t - 0.015;
                let (mp, _) = head_surface_point(rig, mx, my, r * 0.038);
                teeth_pts.push(mp);
            }
            add_tube_path(&mut set.matte, &dark_pts, r * 0.044, 7, false, true, COLOR_MOUTH_DARK);
            add_tube_path(&mut set.glossy, &teeth_pts, r * 0.028, 7, false, true, COLOR_TEETH_WHITE);
        }
        MouthStyle::OpenO => {
            let (op, _) = head_surface_point(rig, 0.0, mouth_ny + 0.01, r * 0.024);
            add_sphere(
                &mut set.matte,
                op,
                [r * 0.068, r * 0.068, r * 0.045],
                12,
                6,
                [0.0; 3],
                COLOR_MOUTH_DARK,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Hair Library (`HairStyle` + `add_hair`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HairStyle {
    CombedSidePart,
    SpikyShort,
    WavyBob,
    CurlyElderBun,
    VoluminousAfroCurls,
    HighPonytail,
    TwinPigtails,
    TwinBraids,
    MessyKidTufts,
    Pompadour,
    ToddlerWisps,
    /// Neat sideburns, nape, and peeking front bangs tailored to fit cleanly under hats/hoods.
    ShortUnderHat,
}

/// Sculpt lush stylized hair onto `rig.head_center` (strictly bound to `PersonBone::Head`).
pub fn add_hair(set: &mut PersonMeshSet, rig: &CharacterRig, style: HairStyle, color: [f32; 4]) {
    set.push_bone(PersonBone::Head);
    let c = rig.head_center;
    let r = rig.head_radius;
    let hi = shade_color(color, 1.08);
    let lo = shade_color(color, 0.88);

    // Helper for base cranial hair cap covering crown + back + sides (leaving face open).
    let add_skull_cap = |buf: &mut MeshBuffer, lift: f32| {
        add_sphere(
            buf,
            [c[0], c[1] + r * lift, c[2] - r * 0.14],
            [r * 1.04, r * 0.98, r * 0.96],
            20,
            12,
            [0.0; 3],
            color,
        );
        // Rear nape fullness
        add_sphere(
            buf,
            [c[0], c[1] - r * 0.24, c[2] - r * 0.42],
            [r * 0.84, r * 0.62, r * 0.62],
            16,
            9,
            [0.0; 3],
            lo,
        );
    };

    match style {
        HairStyle::CombedSidePart => {
            add_skull_cap(&mut set.matte, 0.14);
            // Swept side-parted wave across forehead
            for k in 0..5 {
                let t = k as f32 / 4.0;
                let x = -r * 0.56 + t * r * 1.12;
                let y = c[1] + r * (0.72 + 0.14 * (t * PI).sin());
                let z = c[2] + r * (0.48 + 0.24 * (1.0 - (t - 0.35).abs()));
                add_sphere(
                    &mut set.matte,
                    [c[0] + x, y, z],
                    [r * 0.32, r * 0.24, r * 0.30],
                    12,
                    7,
                    [0.0, 0.0, -0.22],
                    if k % 2 == 0 { color } else { hi },
                );
            }
            // Crisp tapered sideburns above ears
            for side in [-1.0_f32, 1.0] {
                add_capsule_between(
                    &mut set.matte,
                    [c[0] + side * r * 0.90, c[1] + r * 0.42, c[2] + r * 0.16],
                    [c[0] + side * r * 0.92, c[1] + r * 0.02, c[2] + r * 0.18],
                    r * 0.12,
                    8,
                    2,
                    lo,
                );
            }
        }
        HairStyle::SpikyShort => {
            add_skull_cap(&mut set.matte, 0.14);
            // Layered energetic spiky hair tufts sweeping upward!
            let spikes: [([f32; 3], [f32; 3], f32); 9] = [
                ([0.0, 0.82, 0.36], [0.06, 1.24, 0.44], 0.18),
                ([-0.34, 0.78, 0.32], [-0.42, 1.20, 0.34], 0.17),
                ([0.34, 0.78, 0.32], [0.44, 1.18, 0.34], 0.17),
                ([-0.64, 0.64, 0.20], [-0.82, 0.98, 0.22], 0.15),
                ([0.64, 0.64, 0.20], [0.82, 0.98, 0.22], 0.15),
                ([0.0, 0.88, -0.10], [0.04, 1.28, -0.16], 0.19),
                ([-0.38, 0.82, -0.16], [-0.48, 1.18, -0.24], 0.17),
                ([0.38, 0.82, -0.16], [0.48, 1.18, -0.24], 0.17),
                ([0.0, 0.76, -0.52], [0.0, 1.05, -0.78], 0.16),
            ];
            for (idx, (b, t, rad)) in spikes.into_iter().enumerate() {
                let p0 = [c[0] + b[0] * r, c[1] + b[1] * r, c[2] + b[2] * r];
                let p1 = [c[0] + t[0] * r, c[1] + t[1] * r, c[2] + t[2] * r];
                let mid = mul3(add3(p0, p1), 0.5);
                add_variable_tube_path(
                    &mut set.matte,
                    &[
                        (p0, rad * r, color),
                        (mid, rad * 0.76 * r, if idx % 2 == 0 { hi } else { color }),
                        (p1, rad * 0.18 * r, hi),
                    ],
                    8,
                    true,
                );
            }
            for side in [-1.0_f32, 1.0] {
                add_capsule_between(
                    &mut set.matte,
                    [c[0] + side * r * 0.90, c[1] + r * 0.44, c[2] + r * 0.14],
                    [c[0] + side * r * 0.92, c[1] + r * 0.04, c[2] + r * 0.14],
                    r * 0.11,
                    8,
                    2,
                    lo,
                );
            }
        }
        HairStyle::WavyBob => {
            add_skull_cap(&mut set.matte, 0.14);
            // Soft parted front swooping bangs & gently rounded wavy shoulder curls
            // (hugging softly around the cheeks & jaw instead of flat trapezoidal flaps!)
            for side in [-1.0_f32, 1.0] {
                add_variable_tube_path(
                    &mut set.matte,
                    &[
                        ([c[0] + side * r * 0.08, c[1] + r * 0.86, c[2] + r * 0.54], r * 0.24, hi),
                        ([c[0] + side * r * 0.56, c[1] + r * 0.68, c[2] + r * 0.58], r * 0.28, color),
                        ([c[0] + side * r * 0.94, c[1] + r * 0.24, c[2] + r * 0.30], r * 0.26, color),
                        ([c[0] + side * r * 0.98, c[1] - r * 0.24, c[2] + r * 0.12], r * 0.25, color),
                        ([c[0] + side * r * 0.88, c[1] - r * 0.66, c[2] + r * 0.08], r * 0.22, lo),
                    ],
                    10,
                    true,
                );
                // Layered S-curved rounded shoulder wave puffs hugging the jaw & neck
                let waves: [([f32; 3], [f32; 3], [f32; 4]); 5] = [
                    ([0.96, 0.36, -0.06], [0.28, 0.32, 0.30], hi),
                    ([1.02, -0.02, -0.14], [0.30, 0.34, 0.32], color),
                    ([0.98, -0.40, -0.16], [0.32, 0.32, 0.32], hi),
                    ([0.86, -0.68, -0.10], [0.30, 0.26, 0.28], color),
                    ([0.62, -0.66, -0.48], [0.34, 0.32, 0.32], lo),
                ];
                for (off, rad, col) in waves {
                    add_sphere(
                        &mut set.matte,
                        [c[0] + side * off[0] * r, c[1] + off[1] * r, c[2] + off[2] * r],
                        [rad[0] * r, rad[1] * r, rad[2] * r],
                        12,
                        8,
                        [0.0, 0.0, -side * 0.14],
                        col,
                    );
                }
            }
            // Full soft rounded back curtain
            add_sphere(
                &mut set.matte,
                [c[0], c[1] - r * 0.38, c[2] - r * 0.56],
                [r * 0.96, r * 0.58, r * 0.48],
                16,
                9,
                [0.0; 3],
                lo,
            );
        }
        HairStyle::CurlyElderBun => {
            add_skull_cap(&mut set.matte, 0.12);
            // Soft scalloped wavy elder curls framing temples & ears
            for side in [-1.0_f32, 1.0] {
                let curls: [([f32; 3], f32); 5] = [
                    ([0.36, 0.74, 0.56], 0.26),
                    ([0.74, 0.54, 0.44], 0.27),
                    ([0.98, 0.24, 0.24], 0.26),
                    ([1.02, -0.08, 0.14], 0.24),
                    ([0.86, -0.34, -0.18], 0.24),
                ];
                for (i, (off, rad)) in curls.into_iter().enumerate() {
                    add_sphere(
                        &mut set.matte,
                        [c[0] + side * off[0] * r, c[1] + off[1] * r, c[2] + off[2] * r],
                        [rad * r * 1.05, rad * r * 0.95, rad * r],
                        12,
                        7,
                        [0.0; 3],
                        if i % 2 == 0 { hi } else { color },
                    );
                }
            }
            // Cozy plump back bun
            add_sphere(
                &mut set.matte,
                [c[0], c[1] - r * 0.08, c[2] - r * 1.06],
                [r * 0.44, r * 0.40, r * 0.36],
                14,
                8,
                [0.0; 3],
                color,
            );
        }
        HairStyle::VoluminousAfroCurls => {
            add_skull_cap(&mut set.matte, 0.16);
            // Lush 44-puff halo of overlapping plump curls framing the face!
            let rings: [(f32, f32, usize, f32); 4] = [
                (0.95, 0.36, 6, 0.28),
                (0.62, 0.90, 12, 0.30),
                (0.16, 1.14, 14, 0.30),
                (-0.34, 1.06, 12, 0.29),
            ];
            for (ring_idx, (ny, rad_xz, count, puff_r)) in rings.into_iter().enumerate() {
                for i in 0..count {
                    let a = (i as f32 / count as f32) * TAU + ring_idx as f32 * 0.35;
                    let (sa, ca) = a.sin_cos();
                    let z_norm = sa * rad_xz;
                    let x_norm = ca * rad_xz;
                    // Leave the front face nicely framed without blocking eyes/nose/mouth!
                    if z_norm > 0.38 && ny < 0.62 && x_norm.abs() < 0.72 {
                        continue;
                    }
                    let col = if (i + ring_idx) % 3 == 0 {
                        hi
                    } else if (i + ring_idx) % 3 == 1 {
                        color
                    } else {
                        lo
                    };
                    add_sphere(
                        &mut set.matte,
                        [c[0] + x_norm * r, c[1] + ny * r, c[2] + (z_norm - 0.12) * r],
                        [puff_r * r, puff_r * r * 0.95, puff_r * r],
                        10,
                        6,
                        [0.0; 3],
                        col,
                    );
                }
            }
        }
        HairStyle::HighPonytail => {
            add_skull_cap(&mut set.matte, 0.12);
            // Neat side-swept front bangs
            for k in 0..5 {
                let t = k as f32 / 4.0;
                let x = -r * 0.58 + t * r * 1.16;
                let y = c[1] + r * (0.64 + 0.12 * (1.0 - (t - 0.4).abs()));
                let z = c[2] + r * (0.62 - 0.16 * (t - 0.5).abs());
                add_sphere(
                    &mut set.matte,
                    [c[0] + x, y, z],
                    [r * 0.28, r * 0.22, r * 0.24],
                    10,
                    6,
                    [0.0; 3],
                    if k % 2 == 0 { color } else { hi },
                );
            }
            // Hair tie scrunchie on upper-left/back crown
            let tie_pos = [c[0] - r * 0.52, c[1] + r * 0.86, c[2] - r * 0.54];
            add_torus(
                &mut set.matte,
                tie_pos,
                r * 0.22,
                r * 0.08,
                14,
                6,
                [0.45, 0.0, 0.45],
                [0.92, 0.40, 0.36, 1.0],
            );
            // Swooping lush high ponytail cascading over shoulder!
            let p_stations: [([f32; 3], f32, [f32; 4]); 6] = [
                (tie_pos, r * 0.20, color),
                ([c[0] - r * 0.86, c[1] + r * 0.94, c[2] - r * 0.60], r * 0.34, hi),
                ([c[0] - r * 1.12, c[1] + r * 0.52, c[2] - r * 0.56], r * 0.40, color),
                ([c[0] - r * 1.14, c[1] - r * 0.04, c[2] - r * 0.44], r * 0.36, color),
                ([c[0] - r * 1.06, c[1] - r * 0.48, c[2] - r * 0.28], r * 0.26, lo),
                ([c[0] - r * 1.24, c[1] - r * 0.62, c[2] - r * 0.16], r * 0.10, hi),
            ];
            add_variable_tube_path(&mut set.matte, &p_stations, 12, true);
        }
        HairStyle::TwinPigtails => {
            add_skull_cap(&mut set.matte, 0.08);
            // Cute peeking bangs under raincoat hood or bare head
            for k in 0..4 {
                let t = k as f32 / 3.0;
                let x = -r * 0.45 + t * r * 0.90;
                add_sphere(
                    &mut set.matte,
                    [c[0] + x, c[1] + r * 0.64, c[2] + r * 0.62],
                    [r * 0.24, r * 0.22, r * 0.20],
                    10,
                    6,
                    [0.0; 3],
                    if k % 2 == 0 { color } else { hi },
                );
            }
            // Two adorable bouncy side pigtails
            for side in [-1.0_f32, 1.0] {
                let tie = [c[0] + side * r * 0.96, c[1] - r * 0.48, c[2] - r * 0.16];
                add_torus(
                    &mut set.matte,
                    tie,
                    r * 0.14,
                    r * 0.055,
                    12,
                    5,
                    [0.0, 0.0, side * 0.65],
                    [0.92, 0.32, 0.32, 1.0],
                );
                add_variable_tube_path(
                    &mut set.matte,
                    &[
                        (tie, r * 0.16, color),
                        ([c[0] + side * r * 1.22, c[1] - r * 0.62, c[2] - r * 0.12], r * 0.26, hi),
                        ([c[0] + side * r * 1.38, c[1] - r * 0.88, c[2] - r * 0.06], r * 0.20, color),
                        ([c[0] + side * r * 1.48, c[1] - r * 0.98, c[2] + r * 0.04], r * 0.08, lo),
                    ],
                    10,
                    true,
                );
            }
        }
        HairStyle::TwinBraids => {
            add_skull_cap(&mut set.matte, 0.12);
            // Center-parted swooping bangs
            for side in [-1.0_f32, 1.0] {
                add_variable_tube_path(
                    &mut set.matte,
                    &[
                        ([c[0] + side * r * 0.05, c[1] + r * 0.82, c[2] + r * 0.56], r * 0.20, hi),
                        ([c[0] + side * r * 0.54, c[1] + r * 0.62, c[2] + r * 0.62], r * 0.24, color),
                        ([c[0] + side * r * 0.92, c[1] + r * 0.16, c[2] + r * 0.32], r * 0.20, lo),
                    ],
                    10,
                    true,
                );
                // Sculpted overlapping braid plaits cascading over front shoulders
                for seg in 0..6 {
                    let f = seg as f32 / 5.0;
                    let zig = if seg % 2 == 0 { 0.06 } else { -0.06 };
                    let bx = c[0] + side * r * (0.92 + f * 0.20 + zig);
                    let by = c[1] - r * (0.34 + f * 0.96);
                    let bz = c[2] + r * (0.04 + f * 0.18);
                    add_sphere(
                        &mut set.matte,
                        [bx, by, bz],
                        [r * 0.15, r * 0.16, r * 0.14],
                        10,
                        6,
                        [0.0; 3],
                        if seg % 2 == 0 { color } else { hi },
                    );
                }
                // Little ribbon tie + tapered tassel tip
                let end_p = [c[0] + side * r * 1.12, c[1] - r * 1.38, c[2] + r * 0.24];
                add_torus(
                    &mut set.matte,
                    end_p,
                    r * 0.10,
                    r * 0.04,
                    10,
                    5,
                    [0.0; 3],
                    [0.86, 0.36, 0.34, 1.0],
                );
                add_sphere(
                    &mut set.matte,
                    [end_p[0], end_p[1] - r * 0.11, end_p[2]],
                    [r * 0.10, r * 0.15, r * 0.10],
                    8,
                    5,
                    [0.0; 3],
                    lo,
                );
            }
        }
        HairStyle::MessyKidTufts => {
            add_skull_cap(&mut set.matte, 0.13);
            // Playful tousled forehead wisps + top cowlick tufts
            let bangs: [([f32; 3], [f32; 3], f32); 6] = [
                ([-0.46, 0.72, 0.52], [-0.62, 0.42, 0.72], 0.15),
                ([-0.20, 0.78, 0.56], [-0.28, 0.46, 0.80], 0.16),
                ([0.08, 0.80, 0.56], [0.02, 0.48, 0.82], 0.16),
                ([0.36, 0.74, 0.54], [0.46, 0.44, 0.76], 0.15),
                ([-0.14, 0.90, 0.10], [-0.34, 1.24, 0.22], 0.17),
                ([0.22, 0.88, 0.06], [0.48, 1.20, 0.18], 0.16),
            ];
            for (idx, (b, t, rad)) in bangs.into_iter().enumerate() {
                let p0 = [c[0] + b[0] * r, c[1] + b[1] * r, c[2] + b[2] * r];
                let p1 = [c[0] + t[0] * r, c[1] + t[1] * r, c[2] + t[2] * r];
                add_variable_tube_path(
                    &mut set.matte,
                    &[
                        (p0, rad * r, color),
                        (mul3(add3(p0, p1), 0.5), rad * 0.75 * r, if idx % 2 == 0 { hi } else { color }),
                        (p1, rad * 0.22 * r, hi),
                    ],
                    8,
                    true,
                );
            }
            for side in [-1.0_f32, 1.0] {
                add_capsule_between(
                    &mut set.matte,
                    [c[0] + side * r * 0.90, c[1] + r * 0.40, c[2] + r * 0.18],
                    [c[0] + side * r * 0.92, c[1] + r * 0.02, c[2] + r * 0.16],
                    r * 0.12,
                    8,
                    2,
                    lo,
                );
            }
        }
        HairStyle::Pompadour => {
            add_skull_cap(&mut set.matte, 0.12);
            // Retro swept-up stylish quiff wave!
            add_variable_tube_path(
                &mut set.matte,
                &[
                    ([c[0] - r * 0.52, c[1] + r * 0.72, c[2] + r * 0.46], r * 0.26, color),
                    ([c[0] - r * 0.10, c[1] + r * 0.96, c[2] + r * 0.54], r * 0.34, hi),
                    ([c[0] + r * 0.36, c[1] + r * 1.06, c[2] + r * 0.36], r * 0.32, hi),
                    ([c[0] + r * 0.56, c[1] + r * 0.86, c[2] - r * 0.06], r * 0.24, color),
                ],
                12,
                true,
            );
            for side in [-1.0_f32, 1.0] {
                add_capsule_between(
                    &mut set.matte,
                    [c[0] + side * r * 0.92, c[1] + r * 0.44, c[2] + r * 0.12],
                    [c[0] + side * r * 0.92, c[1] + r * 0.04, c[2] + r * 0.14],
                    r * 0.11,
                    8,
                    2,
                    lo,
                );
            }
        }
        HairStyle::ToddlerWisps => {
            // Soft baby-fine cap + adorable curling forehead wisps
            add_sphere(
                &mut set.matte,
                [c[0], c[1] + r * 0.16, c[2] - r * 0.12],
                [r * 1.01, r * 0.94, r * 0.94],
                18,
                10,
                [0.0; 3],
                color,
            );
            let wisps: [([f32; 3], [f32; 3], f32); 5] = [
                ([-0.34, 0.74, 0.56], [-0.46, 0.44, 0.78], 0.12),
                ([-0.08, 0.78, 0.60], [-0.14, 0.50, 0.84], 0.13),
                ([0.22, 0.76, 0.58], [0.34, 0.48, 0.78], 0.12),
                ([-0.10, 0.92, 0.12], [-0.26, 1.14, 0.24], 0.12),
                ([0.16, 0.92, 0.08], [0.34, 1.12, 0.18], 0.11),
            ];
            for (b, t, rad) in wisps {
                let p0 = [c[0] + b[0] * r, c[1] + b[1] * r, c[2] + b[2] * r];
                let p1 = [c[0] + t[0] * r, c[1] + t[1] * r, c[2] + t[2] * r];
                add_variable_tube_path(
                    &mut set.matte,
                    &[(p0, rad * r, color), (p1, rad * 0.28 * r, hi)],
                    7,
                    true,
                );
            }
        }
        HairStyle::ShortUnderHat => {
            // Low nape hair, sideburns, and peeking brow bangs that stay cleanly inside any hat!
            add_sphere(
                &mut set.matte,
                [c[0], c[1] - r * 0.10, c[2] - r * 0.34],
                [r * 0.90, r * 0.70, r * 0.68],
                14,
                8,
                [0.0; 3],
                lo,
            );
            for side in [-1.0_f32, 1.0] {
                add_capsule_between(
                    &mut set.matte,
                    [c[0] + side * r * 0.90, c[1] + r * 0.40, c[2] + r * 0.18],
                    [c[0] + side * r * 0.92, c[1] + r * 0.02, c[2] + r * 0.16],
                    r * 0.12,
                    8,
                    2,
                    color,
                );
            }
            for kx in [-0.36_f32, -0.10, 0.18, 0.42] {
                let (p0, _) = head_surface_point(rig, kx, 0.66, r * 0.01);
                let (p1, _) = head_surface_point(rig, kx * 1.05, 0.48, r * 0.03);
                add_variable_tube_path(
                    &mut set.matte,
                    &[(p0, r * 0.13, color), (p1, r * 0.04, hi)],
                    7,
                    true,
                );
            }
        }
    }
    set.pop_bone();
}

// ---------------------------------------------------------------------------
// Hat & Eyewear Library (`HatStyle`, `GlassesStyle`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub enum HatStyle {
    StrawSunHat {
        crown_color: [f32; 4],
        band_color: [f32; 4],
    },
    RangerCampaignHat {
        color: [f32; 4],
        band_color: [f32; 4],
    },
    WideBrimSunHat {
        color: [f32; 4],
        band_color: [f32; 4],
    },
    PolicePeakedCap {
        cap_color: [f32; 4],
        visor_color: [f32; 4],
        badge_color: [f32; 4],
    },
    ChefToque {
        color: [f32; 4],
    },
    YellowHardHat {
        color: [f32; 4],
    },
    FrenchBeret {
        color: [f32; 4],
    },
    RibbedBeanie {
        color: [f32; 4],
        cuff_color: [f32; 4],
    },
    PomPomBeanie {
        color: [f32; 4],
        cuff_color: [f32; 4],
        pom_color: [f32; 4],
    },
    BackwardsBaseballCap {
        color: [f32; 4],
        visor_color: [f32; 4],
    },
    SunVisor {
        color: [f32; 4],
        trim_color: [f32; 4],
    },
    DinoOnesieHood {
        color: [f32; 4],
        crest_color: [f32; 4],
        tooth_color: [f32; 4],
    },
    RaincoatHood {
        color: [f32; 4],
        lining_color: [f32; 4],
    },
    Sweatband {
        color: [f32; 4],
        stripe_color: [f32; 4],
    },
}

/// Sculpt and attach headgear anchored cleanly to `rig.head_center` (strictly bound to `PersonBone::Head`).
pub fn add_hat(set: &mut PersonMeshSet, rig: &CharacterRig, style: HatStyle) {
    set.push_bone(PersonBone::Head);
    let c = rig.head_center;
    let r = rig.head_radius;

    match style {
        HatStyle::StrawSunHat {
            crown_color,
            band_color,
        } => {
            let brim_y = c[1] + r * 0.56;
            // Solid double-sided gently drooping wide woven straw brim (zero see-through gap!)
            add_cylinder(
                &mut set.matte,
                [c[0], brim_y - 0.008, c[2]],
                r * 1.66,
                r * 1.72,
                0.032,
                24,
                [0.0; 3],
                true,
                true,
                crown_color,
            );
            add_torus(
                &mut set.matte,
                [c[0], brim_y - 0.016, c[2]],
                r * 1.68,
                0.020,
                24,
                6,
                [0.0; 3],
                shade_color(crown_color, 0.92),
            );
            // Domed woven straw crown
            add_cylinder(
                &mut set.matte,
                [c[0], brim_y + r * 0.28, c[2]],
                r * 0.84,
                r * 1.00,
                r * 0.56,
                20,
                [0.0; 3],
                true,
                true,
                crown_color,
            );
            add_hemisphere(
                &mut set.matte,
                [c[0], brim_y + r * 0.54, c[2]],
                r * 0.84,
                r * 0.26,
                20,
                6,
                [0.0; 3],
                false,
                shade_color(crown_color, 1.04),
            );
            // Hat band
            add_cylinder(
                &mut set.matte,
                [c[0], brim_y + r * 0.11, c[2]],
                r * 1.01,
                r * 1.02,
                r * 0.14,
                20,
                [0.0; 3],
                false,
                false,
                band_color,
            );
        }
        HatStyle::RangerCampaignHat { color, band_color } => {
            let brim_y = c[1] + r * 0.58;
            // Crisp flat ranger brim
            add_cylinder(
                &mut set.matte,
                [c[0], brim_y, c[2]],
                r * 1.66,
                r * 1.68,
                0.030,
                24,
                [0.0; 3],
                true,
                true,
                color,
            );
            add_torus(
                &mut set.matte,
                [c[0], brim_y, c[2]],
                r * 1.66,
                0.016,
                24,
                6,
                [0.0; 3],
                shade_color(color, 0.92),
            );
            // Classic peaked four-dent Smokey campaign crown
            add_cylinder(
                &mut set.matte,
                [c[0], brim_y + r * 0.34, c[2]],
                r * 0.62,
                r * 1.00,
                r * 0.68,
                20,
                [0.0; 3],
                true,
                true,
                color,
            );
            add_hemisphere(
                &mut set.matte,
                [c[0], brim_y + r * 0.66, c[2]],
                r * 0.62,
                r * 0.30,
                16,
                5,
                [0.0; 3],
                false,
                shade_color(color, 1.05),
            );
            // Leather hatband
            add_cylinder(
                &mut set.matte,
                [c[0], brim_y + r * 0.11, c[2]],
                r * 1.00,
                r * 1.02,
                r * 0.14,
                20,
                [0.0; 3],
                false,
                false,
                band_color,
            );
        }
        HatStyle::WideBrimSunHat { color, band_color } => {
            let brim_y = c[1] + r * 0.56;
            // Wide soft sunhat brim tilted subtly backward so the face shines clearly
            let tilt = [-0.14, 0.0, 0.0];
            add_cylinder(
                &mut set.matte,
                [c[0], brim_y, c[2] - r * 0.06],
                r * 1.76,
                r * 1.82,
                0.028,
                24,
                tilt,
                true,
                true,
                color,
            );
            add_torus(
                &mut set.matte,
                [c[0], brim_y, c[2] - r * 0.06],
                r * 1.78,
                0.018,
                24,
                6,
                tilt,
                shade_color(color, 0.94),
            );
            add_hemisphere(
                &mut set.matte,
                [c[0], brim_y + 0.01, c[2] - r * 0.08],
                r * 0.98,
                r * 0.70,
                20,
                8,
                tilt,
                true,
                color,
            );
            add_torus(
                &mut set.matte,
                [c[0], brim_y + r * 0.08, c[2] - r * 0.07],
                r * 0.99,
                0.022,
                20,
                6,
                tilt,
                band_color,
            );
        }
        HatStyle::PolicePeakedCap {
            cap_color,
            visor_color,
            badge_color,
        } => {
            let base_y = c[1] + r * 0.54;
            let tilt = [-0.08, 0.0, 0.0];
            // Navy band
            add_cylinder(
                &mut set.matte,
                [c[0], base_y + r * 0.14, c[2] - r * 0.04],
                r * 1.02,
                r * 1.00,
                r * 0.28,
                20,
                tilt,
                true,
                true,
                shade_color(cap_color, 0.82),
            );
            // Flared peaked crown
            add_cylinder(
                &mut set.matte,
                [c[0], base_y + r * 0.44, c[2] - r * 0.04],
                r * 1.24,
                r * 1.02,
                r * 0.36,
                20,
                tilt,
                true,
                true,
                cap_color,
            );
            add_hemisphere(
                &mut set.matte,
                [c[0], base_y + r * 0.60, c[2] - r * 0.02],
                r * 1.24,
                r * 0.24,
                20,
                6,
                tilt,
                false,
                cap_color,
            );
            // Glossy curved black visor projecting forward (+Z)
            add_sphere(
                &mut set.glossy,
                [c[0], base_y + r * 0.04, c[2] + r * 0.72],
                [r * 0.92, r * 0.09, r * 0.56],
                16,
                6,
                [0.24, 0.0, 0.0],
                visor_color,
            );
            // Gold shield emblem on front crown
            add_rounded_box(
                &mut set.metal,
                [c[0], base_y + r * 0.46, c[2] + r * 1.12],
                [r * 0.34, r * 0.38, r * 0.09],
                0.014,
                2,
                [-0.18, 0.0, 0.0],
                badge_color,
            );
        }
        HatStyle::ChefToque { color } => {
            let base_y = c[1] + r * 0.56;
            // Crisp white pleated headband
            add_cylinder(
                &mut set.matte,
                [c[0], base_y + r * 0.24, c[2] - r * 0.04],
                r * 1.00,
                r * 0.98,
                r * 0.48,
                20,
                [-0.08, 0.0, 0.0],
                true,
                true,
                shade_color(color, 0.96),
            );
            // Billowy cloud of overlapping chef toque puffs!
            add_sphere(
                &mut set.matte,
                [c[0], base_y + r * 0.82, c[2] - r * 0.08],
                [r * 0.96, r * 0.62, r * 0.92],
                18,
                10,
                [0.0; 3],
                color,
            );
            for i in 0..7 {
                let a = (i as f32 / 7.0) * TAU;
                let (sa, ca) = a.sin_cos();
                add_sphere(
                    &mut set.matte,
                    [
                        c[0] + ca * r * 0.62,
                        base_y + r * (0.86 + 0.08 * (i % 2) as f32),
                        c[2] - r * 0.08 + sa * r * 0.58,
                    ],
                    [r * 0.56, r * 0.52, r * 0.54],
                    14,
                    8,
                    [0.0; 3],
                    color,
                );
            }
        }
        HatStyle::YellowHardHat { color } => {
            let base_y = c[1] + r * 0.46;
            // Glossy dome shell
            add_hemisphere(
                &mut set.glossy,
                [c[0], base_y, c[2] - r * 0.02],
                r * 1.12,
                r * 0.88,
                22,
                10,
                [0.0; 3],
                true,
                color,
            );
            // Iconic center crown stiffening ridge
            add_rounded_box(
                &mut set.glossy,
                [c[0], base_y + r * 0.72, c[2] - r * 0.02],
                [r * 0.34, r * 0.36, r * 1.56],
                r * 0.12,
                2,
                [0.0; 3],
                shade_color(color, 1.04),
            );
            // Rounded brim ring + front bill
            add_torus(
                &mut set.glossy,
                [c[0], base_y + 0.01, c[2] - r * 0.02],
                r * 1.12,
                0.024,
                22,
                6,
                [0.0; 3],
                color,
            );
            add_sphere(
                &mut set.glossy,
                [c[0], base_y + 0.01, c[2] + r * 0.82],
                [r * 0.90, r * 0.09, r * 0.54],
                16,
                6,
                [0.14, 0.0, 0.0],
                color,
            );
        }
        HatStyle::FrenchBeret { color } => {
            let tilt = [-0.12, 0.0, -0.34];
            let pos = [c[0] + r * 0.18, c[1] + r * 0.82, c[2] - r * 0.08];
            add_sphere(
                &mut set.matte,
                pos,
                [r * 1.24, r * 0.46, r * 1.16],
                20,
                10,
                tilt,
                color,
            );
            // Cute little beret stem nub on top
            add_capsule(
                &mut set.matte,
                [pos[0] + r * 0.16, pos[1] + r * 0.44, pos[2]],
                0.016,
                0.040,
                8,
                2,
                tilt,
                shade_color(color, 0.82),
            );
        }
        HatStyle::RibbedBeanie { color, cuff_color } => {
            let base_y = c[1] + r * 0.46;
            let tilt = [-0.14, 0.0, 0.0];
            add_hemisphere(
                &mut set.matte,
                [c[0], base_y, c[2] - r * 0.06],
                r * 1.08,
                r * 0.94,
                22,
                10,
                tilt,
                true,
                color,
            );
            // Thick folded ribbed cuff
            add_torus(
                &mut set.matte,
                [c[0], base_y + r * 0.06, c[2] - r * 0.05],
                r * 1.04,
                r * 0.15,
                22,
                8,
                tilt,
                cuff_color,
            );
        }
        HatStyle::PomPomBeanie {
            color,
            cuff_color,
            pom_color,
        } => {
            add_hat(set, rig, HatStyle::RibbedBeanie { color, cuff_color });
            // Fluffy sculpted knit pom-pom on crown
            let pom_c = [c[0], c[1] + r * 1.46, c[2] - r * 0.22];
            add_sphere(&mut set.matte, pom_c, [r * 0.34; 3], 14, 8, [0.0; 3], pom_color);
            for i in 0..8 {
                let a = (i as f32 / 8.0) * TAU;
                let (sa, ca) = a.sin_cos();
                add_sphere(
                    &mut set.matte,
                    [pom_c[0] + ca * r * 0.18, pom_c[1] + (i % 2) as f32 * 0.02 - 0.01, pom_c[2] + sa * r * 0.18],
                    [r * 0.19; 3],
                    8,
                    5,
                    [0.0; 3],
                    shade_color(pom_color, if i % 2 == 0 { 1.04 } else { 0.95 }),
                );
            }
        }
        HatStyle::BackwardsBaseballCap { color, visor_color } => {
            let base_y = c[1] + r * 0.44;
            add_hemisphere(
                &mut set.matte,
                [c[0], base_y, c[2] - r * 0.02],
                r * 1.08,
                r * 0.86,
                20,
                9,
                [0.0; 3],
                true,
                color,
            );
            // Top crown button
            add_sphere(
                &mut set.matte,
                [c[0], base_y + r * 0.87, c[2] - r * 0.02],
                [r * 0.09, r * 0.05, r * 0.09],
                10,
                5,
                [0.0; 3],
                visor_color,
            );
            // Backwards-facing curved bill projecting toward -Z!
            add_sphere(
                &mut set.matte,
                [c[0], base_y + r * 0.02, c[2] - r * 0.92],
                [r * 0.86, r * 0.09, r * 0.58],
                16,
                6,
                [-0.12, 0.0, 0.0],
                visor_color,
            );
            // Front snapback plastic strap detail above forehead
            add_rounded_box(
                &mut set.matte,
                [c[0], base_y + r * 0.12, c[2] + r * 1.02],
                [r * 0.58, r * 0.10, 0.024],
                0.008,
                1,
                [0.0; 3],
                shade_color(color, 0.72),
            );
        }
        HatStyle::SunVisor { color, trim_color } => {
            let vy = c[1] + r * 0.52;
            let tilt = [-0.10, 0.0, 0.0];
            add_torus(
                &mut set.matte,
                [c[0], vy, c[2]],
                r * 1.04,
                r * 0.11,
                22,
                7,
                tilt,
                color,
            );
            add_sphere(
                &mut set.matte,
                [c[0], vy - 0.01, c[2] + r * 0.86],
                [r * 0.96, r * 0.08, r * 0.58],
                16,
                6,
                [0.14, 0.0, 0.0],
                color,
            );
            add_torus(
                &mut set.matte,
                [c[0], vy + r * 0.07, c[2]],
                r * 1.06,
                0.014,
                22,
                5,
                tilt,
                trim_color,
            );
        }
        HatStyle::DinoOnesieHood {
            color,
            crest_color,
            tooth_color,
        } => {
            // True open-front plush hood dome extending ONLY backward (-Z) from z = c[2] + 0.22r
            // so the warm peach face sits 100% unobstructed in front with ZERO green bleed!
            let open_z = c[2] + r * 0.22;
            add_hemisphere(
                &mut set.matte,
                [c[0], c[1] + r * 0.06, open_z],
                r * 1.24,
                r * 1.38,
                24,
                10,
                [-FRAC_PI_2, 0.0, 0.0],
                false,
                color,
            );
            // Thick plush rounded hood lip framing the face cleanly around cheeks & brow
            add_torus(
                &mut set.matte,
                [c[0], c[1] + r * 0.06, open_z],
                r * 1.08,
                r * 0.17,
                24,
                8,
                [FRAC_PI_2, 0.0, 0.0],
                color,
            );
            // Cute row of crisp white triangular dino teeth along upper brow arch (above bangs)!
            for k in 0..7 {
                let a = PI * (0.26 + 0.48 * (k as f32 / 6.0));
                let tx = c[0] + a.cos() * r * 0.94;
                let ty = c[1] + r * 0.08 + a.sin() * r * 0.96;
                add_cylinder(
                    &mut set.matte,
                    [tx, ty, open_z + r * 0.14],
                    0.004,
                    r * 0.095,
                    r * 0.18,
                    6,
                    [0.0, 0.0, PI - (a - FRAC_PI_2)],
                    true,
                    true,
                    tooth_color,
                );
            }
            // Prominent dino dorsal spine crests arching along the top & back of hood!
            for k in 0..5 {
                let ang = 0.20 + k as f32 * 0.44;
                let cy_k = c[1] + r * (0.06 + ang.cos() * 1.34);
                let cz_k = open_z - r * (0.18 + ang.sin() * 1.26);
                add_cylinder(
                    &mut set.matte,
                    [c[0], cy_k, cz_k],
                    0.008,
                    r * 0.19,
                    r * 0.38,
                    8,
                    [-ang, 0.0, 0.0],
                    true,
                    true,
                    crest_color,
                );
            }
            // Tiny glossy dino eyes perched cleanly on top brow of hood
            for side in [-1.0_f32, 1.0] {
                add_sphere(
                    &mut set.glossy,
                    [c[0] + side * r * 0.44, c[1] + r * 1.12, open_z + r * 0.06],
                    [r * 0.085; 3],
                    10,
                    6,
                    [0.0; 3],
                    COLOR_EYE_DARK,
                );
            }
        }
        HatStyle::RaincoatHood {
            color,
            lining_color,
        } => {
            // True open-front glossy yellow raincoat hood extending ONLY backward (-Z) from
            // z = c[2] + 0.24r so the face sits 100% cleanly in front with ZERO yellow tint!
            let open_z = c[2] + r * 0.24;
            add_hemisphere(
                &mut set.glossy,
                [c[0], c[1] + r * 0.06, open_z],
                r * 1.20,
                r * 1.36,
                24,
                10,
                [-FRAC_PI_2, 0.0, 0.0],
                false,
                color,
            );
            // Smooth glossy rounded hood rim framing the face
            add_torus(
                &mut set.glossy,
                [c[0], c[1] + r * 0.06, open_z],
                r * 1.06,
                r * 0.15,
                24,
                8,
                [FRAC_PI_2, 0.0, 0.0],
                color,
            );
            // Subtle inner warm lining tucked behind the front rim
            add_torus(
                &mut set.matte,
                [c[0], c[1] + r * 0.06, open_z - r * 0.05],
                r * 1.00,
                r * 0.07,
                22,
                6,
                [FRAC_PI_2, 0.0, 0.0],
                lining_color,
            );
        }
        HatStyle::Sweatband {
            color,
            stripe_color,
        } => {
            let sy = c[1] + r * 0.56;
            let tilt = [-0.12, 0.0, 0.0];
            add_cylinder(
                &mut set.matte,
                [c[0], sy, c[2] - r * 0.04],
                r * 1.04,
                r * 1.05,
                r * 0.24,
                22,
                tilt,
                false,
                false,
                color,
            );
            add_cylinder(
                &mut set.matte,
                [c[0], sy, c[2] - r * 0.04],
                r * 1.06,
                r * 1.06,
                r * 0.09,
                22,
                tilt,
                false,
                false,
                stripe_color,
            );
        }
    }
    set.pop_bone();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassesStyle {
    RoundWireGlasses,
    ThickRoundGlasses,
    BigRoundSunglasses,
    ForeheadSunglasses,
}

/// Sculpt and attach stylized eyeglasses or sunglasses onto `rig` (strictly bound to `PersonBone::Head`).
pub fn add_glasses(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    style: GlassesStyle,
    frame_color: [f32; 4],
) {
    set.push_bone(PersonBone::Head);
    let c = rig.head_center;
    let r = rig.head_radius;

    match style {
        GlassesStyle::RoundWireGlasses
        | GlassesStyle::ThickRoundGlasses
        | GlassesStyle::BigRoundSunglasses => {
            let (lens_r, rim_thick, is_metal, lens_col) = match style {
                GlassesStyle::RoundWireGlasses => (r * 0.26, r * 0.022, true, COLOR_GLASS_CLEAR),
                GlassesStyle::ThickRoundGlasses => (r * 0.27, r * 0.040, false, COLOR_GLASS_CLEAR),
                GlassesStyle::BigRoundSunglasses => (r * 0.32, r * 0.044, false, COLOR_GLASS_SUN),
                GlassesStyle::ForeheadSunglasses => unreachable!(),
            };
            let z_front = c[2] + r * 1.02;
            let eye_y = c[1] + r * 0.08;
            let eye_x = r * 0.35;

            let frame_buf: &mut MeshBuffer = if is_metal {
                &mut set.metal.mesh
            } else {
                &mut set.glossy.mesh
            };

            for side in [-1.0_f32, 1.0] {
                let lc = [c[0] + side * eye_x, eye_y, z_front];
                // Rim torus oriented in XY plane (rotate torus around X by PI/2)
                add_torus(
                    frame_buf,
                    lc,
                    lens_r,
                    rim_thick,
                    20,
                    7,
                    [FRAC_PI_2, side * 0.10, 0.0],
                    frame_color,
                );
                // Side temple arm reaching back over ear
                let t0 = [c[0] + side * (eye_x + lens_r * 0.95), eye_y + r * 0.04, z_front - 0.01];
                let t1 = [c[0] + side * r * 1.03, eye_y + r * 0.02, c[2] + r * 0.04];
                let t2 = [c[0] + side * r * 1.02, eye_y - r * 0.14, c[2] - r * 0.16];
                add_tube_path(frame_buf, &[t0, t1, t2], rim_thick * 0.85, 6, false, true, frame_color);

                // Translucent lens disc in `glass` channel
                add_cylinder(
                    &mut set.glass,
                    [lc[0], lc[1], lc[2] - 0.004],
                    lens_r * 0.96,
                    lens_r * 0.96,
                    0.008,
                    18,
                    [FRAC_PI_2, side * 0.10, 0.0],
                    true,
                    true,
                    lens_col,
                );
            }

            // Nose bridge bar connecting the two rims
            let bridge_x = (eye_x - lens_r * 0.95).max(0.01);
            add_tube_path(
                frame_buf,
                &[
                    [c[0] - bridge_x, eye_y + r * 0.04, z_front],
                    [c[0], eye_y + r * 0.08, z_front + 0.015],
                    [c[0] + bridge_x, eye_y + r * 0.04, z_front],
                ],
                rim_thick * 0.90,
                6,
                false,
                true,
                frame_color,
            );
        }
        GlassesStyle::ForeheadSunglasses => {
            // Cool sunglasses perched jauntily up on the forehead!
            let fy = c[1] + r * 0.64;
            let fz = c[2] + r * 0.78;
            let tilt = [-0.48, 0.0, 0.0];
            for side in [-1.0_f32, 1.0] {
                let lc = [c[0] + side * r * 0.34, fy, fz];
                add_rounded_box(
                    &mut set.glossy,
                    lc,
                    [r * 0.56, r * 0.34, 0.036],
                    0.024,
                    2,
                    tilt,
                    frame_color,
                );
                add_rounded_box(
                    &mut set.glass,
                    [lc[0], lc[1] + 0.004, lc[2] + 0.010],
                    [r * 0.44, r * 0.24, 0.022],
                    0.018,
                    2,
                    tilt,
                    COLOR_GLASS_SUN,
                );
            }
            add_rounded_box(
                &mut set.glossy,
                [c[0], fy + r * 0.04, fz + 0.006],
                [r * 0.28, r * 0.08, 0.032],
                0.010,
                1,
                tilt,
                frame_color,
            );
        }
    }
    set.pop_bone();
}

// ---------------------------------------------------------------------------
// Clothing Detail Helpers (all proportion-aware via `torso_ellipse_at`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LapelStyle {
    Cardigan,
    Blazer,
    UtilityJacket,
    Varsity,
}

/// Crisp folded shirt collar around the neck (bound to `PersonBone::Chest`).
pub fn add_collar(set: &mut PersonMeshSet, rig: &CharacterRig, color: [f32; 4]) {
    set.push_bone(PersonBone::Chest);
    let ny = rig.neck_pos[1];
    let m = rig.proportion.metrics();
    let nr = m.neck_r_m * 1.18;
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.010, 0.0],
        nr,
        0.020,
        18,
        6,
        [0.12, 0.0, 0.0],
        color,
    );
    // Two folded V-collar points on front chest
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [side * nr * 0.62, ny - 0.020, nr * 0.92],
            [0.068, 0.056, 0.024],
            0.008,
            1,
            [0.24, side * 0.28, -side * 0.42],
            shade_color(color, 1.04),
        );
    }
    set.pop_bone();
}

/// Cozy wrapped knit scarf around the neck with a hanging fringed tail (bound to `PersonBone::Chest`).
pub fn add_scarf(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    color: [f32; 4],
    stripe_color: [f32; 4],
) {
    set.push_bone(PersonBone::Chest);
    let ny = rig.neck_pos[1];
    let m = rig.proportion.metrics();
    let nr = m.neck_r_m * 1.48;
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.018, 0.008],
        nr,
        0.044,
        20,
        8,
        [0.10, 0.0, 0.0],
        color,
    );
    add_torus(
        &mut set.matte,
        [0.0, ny - 0.022, 0.012],
        nr * 1.06,
        0.040,
        20,
        8,
        [0.12, 0.0, 0.0],
        shade_color(color, 0.96),
    );
    // Hanging scarf tail draping down the front chest
    let (_, hw, hd, cz) = torso_ellipse_at(rig, 0.56);
    let tx = -hw * 0.34;
    let tz = cz + hd + 0.024;
    add_rounded_box(
        &mut set.matte,
        [tx, ny - rig.torso_height * 0.32, tz],
        [0.088, rig.torso_height * 0.54, 0.036],
        0.014,
        2,
        [-0.06, -0.10, 0.05],
        color,
    );
    // Accent stripe + fringe near bottom of tail
    let tail_bot_y = ny - rig.torso_height * 0.56;
    add_rounded_box(
        &mut set.matte,
        [tx, tail_bot_y + 0.04, tz + 0.004],
        [0.090, 0.022, 0.038],
        0.006,
        1,
        [-0.06, -0.10, 0.05],
        stripe_color,
    );
    for k in -2..=2 {
        add_capsule(
            &mut set.matte,
            [tx + k as f32 * 0.017, tail_bot_y - 0.018, tz + 0.006],
            0.006,
            0.028,
            6,
            2,
            [0.0; 3],
            stripe_color,
        );
    }
    set.pop_bone();
}

/// Classic tied chef's neckerchief with front knot and two fluttering tips (bound to `PersonBone::Chest`).
pub fn add_neckerchief(set: &mut PersonMeshSet, rig: &CharacterRig, color: [f32; 4]) {
    set.push_bone(PersonBone::Chest);
    let ny = rig.neck_pos[1];
    let m = rig.proportion.metrics();
    let nr = m.neck_r_m * 1.32;
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.005, 0.006],
        nr,
        0.028,
        18,
        7,
        [0.14, 0.0, 0.0],
        color,
    );
    // Front knot
    let knot_p = [0.0, ny - 0.022, nr + 0.022];
    add_sphere(&mut set.matte, knot_p, [0.034, 0.030, 0.028], 10, 6, [0.0; 3], shade_color(color, 0.90));
    // Two jaunty triangular tails
    for side in [-1.0_f32, 1.0] {
        add_rounded_box(
            &mut set.matte,
            [side * 0.044, ny - 0.072, nr + 0.030],
            [0.046, 0.092, 0.020],
            0.008,
            1,
            [0.14, 0.0, side * 0.42],
            color,
        );
    }
    set.pop_bone();
}

/// Bib apron wrapping torso front with neck strap, waist tie, and front utility pocket.
pub fn add_apron(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    color: [f32; 4],
    pocket_color: [f32; 4],
) {
    let start = set.vertex_counts();
    let m = rig.proportion.metrics();
    // Neck loop strap
    add_torus(
        &mut set.matte,
        [0.0, rig.neck_pos[1] - 0.005, 0.01],
        m.neck_r_m * 1.24,
        0.012,
        18,
        5,
        [0.24, 0.0, 0.0],
        shade_color(color, 0.92),
    );
    // Curved front apron panel hugging torso from chest down past hips
    let levels: [(f32, f32); 5] = [
        (0.82, 0.55),
        (0.58, 0.72),
        (0.36, 0.94),
        (0.10, 1.02),
        (-0.26, 1.08),
    ];
    let segs = 12usize;
    let mut rings = Vec::with_capacity(levels.len());
    for (fy, span) in levels {
        let clamped = fy.clamp(0.0, 1.0);
        let (y_base, hw, hd, cz) = torso_ellipse_at(rig, clamped);
        let y = if fy < 0.0 {
            y_base + fy * rig.torso_height
        } else {
            y_base
        };
        let mut ring = Vec::with_capacity(segs * 2);
        let half_ang = 0.72 * span;
        // Front outer arc (+Z) + thin inner backing arc so apron is solid & double-sided
        for i in 0..segs {
            let t = i as f32 / (segs - 1) as f32;
            let a = FRAC_PI_2 - half_ang + t * 2.0 * half_ang;
            let (sa, ca) = a.sin_cos();
            ring.push([ca * (hw + 0.018), y, cz + sa * (hd + 0.018)]);
        }
        for i in (0..segs).rev() {
            let t = i as f32 / (segs - 1) as f32;
            let a = FRAC_PI_2 - half_ang + t * 2.0 * half_ang;
            let (sa, ca) = a.sin_cos();
            ring.push([ca * (hw + 0.004), y, cz + sa * (hd + 0.004)]);
        }
        rings.push(ring);
    }
    let refs: Vec<&[[f32; 3]]> = rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &refs, true, color);

    // Waist tie wrapping full torso
    let (wy, whw, whd, wcz) = torso_ellipse_at(rig, 0.36);
    let tie0 = ellipse_ring_xz(wy - 0.012, whw + 0.016, whd + 0.016, wcz, 20);
    let tie1 = ellipse_ring_xz(wy + 0.012, whw + 0.016, whd + 0.016, wcz, 20);
    add_lofted_sections(&mut set.matte, &[&tie0, &tie1], false, shade_color(color, 0.92));

    // Front pocket
    let (py, phw, phd, pcz) = torso_ellipse_at(rig, 0.14);
    add_rounded_box(
        &mut set.matte,
        [0.0, py, pcz + phd + 0.022],
        [phw * 0.95, rig.torso_height * 0.24, 0.018],
        0.008,
        1,
        [0.0; 3],
        pocket_color,
    );
    skin_torso_overlay(set, rig, start);
}

/// Denim overalls front bib, chest pocket, over-the-shoulder straps, and shiny metallic buttons.
pub fn add_overalls_bib_and_straps(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    denim_color: [f32; 4],
    button_color: [f32; 4],
) {
    let start = set.vertex_counts();
    let (y0, hw0, hd0, cz0) = torso_ellipse_at(rig, 0.28);
    let (y1, _hw1, hd1, cz1) = torso_ellipse_at(rig, 0.78);
    let bib_y = (y0 + y1) * 0.5;
    let bib_h = (y1 - y0).max(0.10);
    let bib_w = hw0 * 1.18;
    let bib_z = (cz0 + hd0 + cz1 + hd1) * 0.5 + 0.014;

    // Front bib panel
    add_rounded_box(
        &mut set.matte,
        [0.0, bib_y, bib_z],
        [bib_w, bib_h, 0.032],
        0.014,
        2,
        [0.0; 3],
        denim_color,
    );
    // Front chest pocket on bib
    add_rounded_box(
        &mut set.matte,
        [0.0, bib_y + bib_h * 0.04, bib_z + 0.016],
        [bib_w * 0.62, bib_h * 0.44, 0.016],
        0.006,
        1,
        [0.0; 3],
        shade_color(denim_color, 0.92),
    );
    // Waist band join around torso
    let w0 = ellipse_ring_xz(y0 - 0.022, hw0 + 0.012, hd0 + 0.012, cz0, 20);
    let w1 = ellipse_ring_xz(y0 + 0.022, hw0 + 0.012, hd0 + 0.012, cz0, 20);
    add_lofted_sections(&mut set.matte, &[&w0, &w1], true, denim_color);

    // Over-the-shoulder straps + metallic brass buttons
    for side in [-1.0_f32, 1.0] {
        let sx = side * bib_w * 0.40;
        let front_pt = [sx, y1 - 0.01, cz1 + hd1 + 0.018];
        let top_pt = [sx * 1.04, rig.neck_pos[1] - 0.005, 0.0];
        let back_pt = [sx * 0.95, y0 + 0.04, -(hd0 + 0.012)];
        add_tube_path(
            &mut set.matte,
            &[front_pt, top_pt, back_pt],
            0.020,
            7,
            false,
            true,
            denim_color,
        );
        // Brass overall button
        add_cylinder(
            &mut set.metal,
            [sx, y1 - 0.018, cz1 + hd1 + 0.030],
            0.018,
            0.018,
            0.012,
            10,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            button_color,
        );
    }
    skin_torso_overlay(set, rig, start);
}

/// Hi-vis sleeveless safety vest with crisp horizontal and vertical reflective stripes.
pub fn add_safety_vest(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    vest_color: [f32; 4],
    stripe_color: [f32; 4],
) {
    let start = set.vertex_counts();
    let segs = 22usize;
    let fracs: [f32; 5] = [0.16, 0.36, 0.56, 0.76, 0.92];
    let mut rings = Vec::with_capacity(fracs.len());
    for &f in &fracs {
        let (y, hw, hd, cz) = torso_ellipse_at(rig, f);
        rings.push(ellipse_ring_xz(y, hw + 0.016, hd + 0.016, cz, segs));
    }
    let refs: Vec<&[[f32; 3]]> = rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &refs, true, vest_color);

    // Two bright reflective horizontal bands
    for &fy in &[0.30_f32, 0.54] {
        let (y, hw, hd, cz) = torso_ellipse_at(rig, fy);
        let r0 = ellipse_ring_xz(y - 0.024, hw + 0.021, hd + 0.021, cz, segs);
        let r1 = ellipse_ring_xz(y + 0.024, hw + 0.021, hd + 0.021, cz, segs);
        add_lofted_sections(&mut set.glossy, &[&r0, &r1], false, stripe_color);
    }

    // Vertical reflective shoulder stripes
    for side in [-1.0_f32, 1.0] {
        let (y0, hw0, hd0, cz0) = torso_ellipse_at(rig, 0.54);
        let (y1, _, hd1, cz1) = torso_ellipse_at(rig, 0.90);
        let sx = side * hw0 * 0.52;
        add_tube_path(
            &mut set.glossy,
            &[
                [sx, y0, cz0 + hd0 + 0.020],
                [sx, y1, cz1 + hd1 + 0.016],
                [sx, rig.neck_pos[1] - 0.01, 0.0],
                [sx, y0, -(hd0 + 0.020)],
            ],
            0.019,
            6,
            false,
            true,
            stripe_color,
        );
    }

    // Center front zip line
    let (y_bot, _, hd_b, cz_b) = torso_ellipse_at(rig, 0.16);
    let (y_top, _, hd_t, cz_t) = torso_ellipse_at(rig, 0.86);
    add_capsule_between(
        &mut set.metal,
        [0.0, y_bot, cz_b + hd_b + 0.020],
        [0.0, y_top, cz_t + hd_t + 0.020],
        0.008,
        6,
        2,
        [0.25, 0.26, 0.28, 1.0],
    );
    skin_torso_overlay(set, rig, start);
}

/// Open jacket, cardigan, blazer, or varsity jacket front panels, lapels, inner shirt strip, and buttons.
pub fn add_open_jacket_lapels(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    jacket_color: [f32; 4],
    shirt_color: [f32; 4],
    style: LapelStyle,
) {
    let start = set.vertex_counts();
    let (y_bot, hw_b, hd_b, cz_b) = torso_ellipse_at(rig, 0.14);
    let (y_mid, hw_m, hd_m, cz_m) = torso_ellipse_at(rig, 0.52);
    let (y_top, _hw_t, hd_t, cz_t) = torso_ellipse_at(rig, 0.90);
    let h = (y_top - y_bot).max(0.18);

    // Visible inner shirt panel down front center
    let inner_w = match style {
        LapelStyle::Varsity => hw_m * 0.62,
        LapelStyle::UtilityJacket => hw_m * 0.58,
        _ => hw_m * 0.52,
    };
    add_rounded_box(
        &mut set.matte,
        [0.0, y_mid, cz_m + hd_m + 0.006],
        [inner_w, h * 0.96, 0.026],
        0.010,
        1,
        [0.0; 3],
        shirt_color,
    );

    // Left & right sculpted open front edges / lapels
    let trim_col = shade_color(jacket_color, 0.90);
    for side in [-1.0_f32, 1.0] {
        let edge_x = side * (inner_w * 0.52 + 0.024);
        add_rounded_box(
            &mut set.matte,
            [edge_x, y_mid, cz_m + hd_m + 0.016],
            [0.048, h * 0.98, 0.028],
            0.012,
            2,
            [0.0, side * 0.22, 0.0],
            jacket_color,
        );

        match style {
            LapelStyle::Blazer => {
                // Crisp angled notched blazer lapels
                add_rounded_box(
                    &mut set.matte,
                    [side * (inner_w * 0.44 + 0.032), y_top - h * 0.22, cz_t + hd_t + 0.024],
                    [0.068, h * 0.36, 0.022],
                    0.008,
                    1,
                    [0.08, side * 0.20, side * 0.24],
                    shade_color(jacket_color, 1.06),
                );
            }
            LapelStyle::Varsity => {
                // Ribbed varsity collar + white stripe trim along front hem & placket
                add_capsule_between(
                    &mut set.matte,
                    [edge_x - side * 0.018, y_bot, cz_b + hd_b + 0.022],
                    [edge_x - side * 0.018, y_top, cz_t + hd_t + 0.022],
                    0.010,
                    6,
                    2,
                    COLOR_WHITE_SOLE,
                );
                // Snap buttons
                for k in 0..4 {
                    let fy = 0.25 + k as f32 * 0.19;
                    let (by, _, bhd, bcz) = torso_ellipse_at(rig, fy);
                    add_sphere(
                        &mut set.glossy,
                        [edge_x, by, bcz + bhd + 0.028],
                        [0.011; 3],
                        8,
                        5,
                        [0.0; 3],
                        COLOR_WHITE_SOLE,
                    );
                }
            }
            LapelStyle::UtilityJacket => {
                // Chest flap pockets + buttons
                add_rounded_box(
                    &mut set.matte,
                    [side * hw_m * 0.56, y_mid + h * 0.14, cz_m + hd_m + 0.018],
                    [0.068, 0.064, 0.018],
                    0.006,
                    1,
                    [0.0, side * 0.35, 0.0],
                    trim_col,
                );
            }
            LapelStyle::Cardigan => {
                // Cute cardigan buttons down one side
                if side > 0.0 {
                    for k in 0..4 {
                        let fy = 0.24 + k as f32 * 0.18;
                        let (by, _, bhd, bcz) = torso_ellipse_at(rig, fy);
                        add_sphere(
                            &mut set.matte,
                            [edge_x, by, bcz + bhd + 0.028],
                            [0.012; 3],
                            8,
                            5,
                            [0.0; 3],
                            trim_col,
                        );
                    }
                }
            }
        }
    }

    if style == LapelStyle::Varsity {
        // Striped varsity hem & neck rib
        let r0 = ellipse_ring_xz(y_bot - 0.015, hw_b + 0.016, hd_b + 0.016, cz_b, 20);
        let r1 = ellipse_ring_xz(y_bot + 0.020, hw_b + 0.016, hd_b + 0.016, cz_b, 20);
        add_lofted_sections(&mut set.matte, &[&r0, &r1], false, COLOR_WHITE_SOLE);
    }
    skin_torso_overlay(set, rig, start);
}

/// Cozy buttoned V-neck vest over a collared shirt (Vest Grandpa).
pub fn add_buttoned_vest(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    vest_color: [f32; 4],
    button_color: [f32; 4],
) {
    let start = set.vertex_counts();
    let segs = 22usize;
    let fracs: [f32; 4] = [0.16, 0.42, 0.68, 0.88];
    let mut rings = Vec::with_capacity(fracs.len());
    for &f in &fracs {
        let (y, hw, hd, cz) = torso_ellipse_at(rig, f);
        rings.push(ellipse_ring_xz(y, hw + 0.014, hd + 0.014, cz, segs));
    }
    let refs: Vec<&[[f32; 3]]> = rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &refs, true, vest_color);

    // Center placket seam + 4 neat buttons
    for k in 0..4 {
        let fy = 0.24 + k as f32 * 0.16;
        let (by, _, bhd, bcz) = torso_ellipse_at(rig, fy);
        add_cylinder(
            &mut set.matte,
            [0.0, by, bcz + bhd + 0.018],
            0.013,
            0.013,
            0.010,
            10,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            button_color,
        );
    }
    skin_torso_overlay(set, rig, start);
}

/// Plush hoodie draped collar hood, front kangaroo pocket, and two drawstrings.
pub fn add_hoodie_pocket_and_strings(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    hoodie_color: [f32; 4],
    string_color: [f32; 4],
) {
    let start = set.vertex_counts();
    let m = rig.proportion.metrics();
    let ny = rig.neck_pos[1];
    // Plush folded hood collar around back/sides of neck
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.018, -0.025],
        m.neck_r_m * 1.62,
        0.044,
        20,
        8,
        [0.24, 0.0, 0.0],
        shade_color(hoodie_color, 0.94),
    );
    // Front kangaroo pocket
    let (py, phw, phd, pcz) = torso_ellipse_at(rig, 0.28);
    add_rounded_box(
        &mut set.matte,
        [0.0, py, pcz + phd + 0.016],
        [phw * 1.18, rig.torso_height * 0.26, 0.036],
        0.014,
        2,
        [0.0; 3],
        shade_color(hoodie_color, 0.93),
    );
    // Two cute hanging hoodie drawstrings with aglet tips
    let (cy, _, chd, ccz) = torso_ellipse_at(rig, 0.72);
    for side in [-1.0_f32, 1.0] {
        let p0 = [side * 0.042, ny - 0.005, ccz + chd + 0.016];
        let p1 = [side * 0.052, cy - 0.055, ccz + chd + 0.026];
        add_capsule_between(&mut set.matte, p0, p1, 0.008, 6, 2, string_color);
        add_sphere(&mut set.glossy, p1, [0.011; 3], 6, 4, [0.0; 3], string_color);
    }
    skin_torso_overlay(set, rig, start);
}

/// Waist belt with metallic center buckle and optional duty utility pouches.
pub fn add_belt_and_pouches(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    belt_color: [f32; 4],
    buckle_color: [f32; 4],
    utility_pouches: bool,
) {
    let start = set.vertex_counts();
    let (wy, hw, hd, cz) = torso_ellipse_at(rig, 0.20);
    let r0 = ellipse_ring_xz(wy - 0.024, hw + 0.015, hd + 0.015, cz, 22);
    let r1 = ellipse_ring_xz(wy + 0.024, hw + 0.015, hd + 0.015, cz, 22);
    add_lofted_sections(&mut set.matte, &[&r0, &r1], true, belt_color);

    // Metallic belt buckle
    add_rounded_box(
        &mut set.metal,
        [0.0, wy, cz + hd + 0.020],
        [0.068, 0.054, 0.018],
        0.006,
        1,
        [0.0; 3],
        buckle_color,
    );

    if utility_pouches {
        for side in [-1.0_f32, 1.0] {
            add_rounded_box(
                &mut set.matte,
                [side * (hw + 0.028), wy - 0.010, cz + hd * 0.28],
                [0.052, 0.072, 0.064],
                0.012,
                2,
                [0.0; 3],
                shade_color(belt_color, 0.85),
            );
            add_rounded_box(
                &mut set.matte,
                [side * (hw + 0.014), wy - 0.006, cz - hd * 0.45],
                [0.058, 0.064, 0.056],
                0.012,
                2,
                [0.0; 3],
                shade_color(belt_color, 0.85),
            );
        }
    }
    skin_torso_overlay(set, rig, start);
}

/// Heroic billowing cape tied around the neck with a cute bow (Superhero Cape Kid, bound to `PersonBone::Chest`).
pub fn add_cape(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    cape_color: [f32; 4],
    tie_color: [f32; 4],
) {
    set.push_bone(PersonBone::Chest);
    let ny = rig.neck_pos[1];
    let m = rig.proportion.metrics();
    // Neck collar wrap + front tie bow
    add_torus(
        &mut set.matte,
        [0.0, ny + 0.005, 0.0],
        m.neck_r_m * 1.32,
        0.024,
        18,
        6,
        [0.14, 0.0, 0.0],
        tie_color,
    );
    for side in [-1.0_f32, 1.0] {
        add_sphere(
            &mut set.matte,
            [side * 0.036, ny - 0.015, m.neck_r_m * 1.44],
            [0.034, 0.022, 0.020],
            8,
            5,
            [0.0, 0.0, side * 0.35],
            tie_color,
        );
    }

    // Billowing multi-section swept cape flowing gracefully behind the character!
    let cape_h = rig.torso_height + rig.pelvis_pos[1] * 0.62;
    let levels: [(f32, f32, f32, f32); 5] = [
        (ny - 0.01, rig.torso_half_width * 0.92, -rig.torso_half_depth * 0.72, 0.018),
        (ny - cape_h * 0.25, rig.torso_half_width * 1.26, -rig.torso_half_depth * 1.24, 0.022),
        (ny - cape_h * 0.55, rig.torso_half_width * 1.64, -rig.torso_half_depth * 1.72, 0.024),
        (ny - cape_h * 0.82, rig.torso_half_width * 2.02, -rig.torso_half_depth * 2.26, 0.024),
        (ny - cape_h * 1.00, rig.torso_half_width * 2.26, -rig.torso_half_depth * 2.68, 0.020),
    ];
    let segs = 10usize;
    let mut rings = Vec::with_capacity(levels.len());
    for (y, hw, cz, thick) in levels {
        let mut ring = Vec::with_capacity(segs * 2);
        for i in 0..segs {
            let t = i as f32 / (segs - 1) as f32 * 2.0 - 1.0;
            let wave = (t * PI).cos() * 0.035;
            ring.push([t * hw, y, cz - wave - thick]);
        }
        for i in (0..segs).rev() {
            let t = i as f32 / (segs - 1) as f32 * 2.0 - 1.0;
            let wave = (t * PI).cos() * 0.035;
            ring.push([t * hw, y, cz - wave + thick]);
        }
        rings.push(ring);
    }
    let refs: Vec<&[[f32; 3]]> = rings.iter().map(|r| r.as_slice()).collect();
    add_lofted_sections(&mut set.matte, &refs, true, cape_color);
    set.pop_bone();
}

/// Contoured horizontal stripes wrapping the torso (Striped Kid, Paper Plane Boy, Ponytail Girl).
pub fn add_striped_torso_bands(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    stripe_colors: &[[f32; 4]],
) {
    if stripe_colors.is_empty() {
        return;
    }
    let start = set.vertex_counts();
    let count = stripe_colors.len();
    let segs = 20usize;
    let band_span = 0.72 / count as f32;
    for (i, &col) in stripe_colors.iter().enumerate() {
        let f0 = 0.16 + i as f32 * band_span;
        let f1 = (f0 + band_span * 0.56).min(0.92);
        let (y0, hw0, hd0, cz0) = torso_ellipse_at(rig, f0);
        let (y1, hw1, hd1, cz1) = torso_ellipse_at(rig, f1);
        let r0 = ellipse_ring_xz(y0, hw0 + 0.008, hd0 + 0.008, cz0, segs);
        let r1 = ellipse_ring_xz(y1, hw1 + 0.008, hd1 + 0.008, cz1, segs);
        add_lofted_sections(&mut set.matte, &[&r0, &r1], false, col);
    }
    skin_torso_overlay(set, rig, start);
}

/// Crisp plaid check accent stripes wrapping the shirt torso (Orchard Farmer, Construction Worker).
pub fn add_plaid_shirt_accents(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    stripe_color: [f32; 4],
) {
    let start = set.vertex_counts();
    let segs = 20usize;
    for &fy in &[0.32_f32, 0.54, 0.76] {
        let (y, hw, hd, cz) = torso_ellipse_at(rig, fy);
        let r0 = ellipse_ring_xz(y - 0.010, hw + 0.007, hd + 0.007, cz, segs);
        let r1 = ellipse_ring_xz(y + 0.010, hw + 0.007, hd + 0.007, cz, segs);
        add_lofted_sections(&mut set.matte, &[&r0, &r1], false, stripe_color);
    }
    // Vertical plaid bars on upper shoulders/chest
    for side in [-1.0_f32, 1.0] {
        let (y0, hw0, hd0, cz0) = torso_ellipse_at(rig, 0.30);
        let (y1, _, hd1, cz1) = torso_ellipse_at(rig, 0.86);
        let x = side * hw0 * 0.65;
        add_capsule_between(
            &mut set.matte,
            [x, y0, cz0 + hd0 * 0.78 + 0.008],
            [x, y1, cz1 + hd1 * 0.78 + 0.008],
            0.009,
            6,
            2,
            stripe_color,
        );
    }
    skin_torso_overlay(set, rig, start);
}

/// Plump horizontal quilted puffer coat baffles + cozy trim (Winter Puffer Girl).
pub fn add_puffer_quilting(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    coat_color: [f32; 4],
    trim_color: [f32; 4],
) {
    let start = set.vertex_counts();
    let segs = 22usize;
    // Four plump horizontal quilted puffer baffle rings around the torso
    for &fy in &[0.12_f32, 0.34, 0.56, 0.78] {
        let (y, hw, hd, cz) = torso_ellipse_at(rig, fy);
        let r_bot = ellipse_ring_xz(y - 0.038, hw + 0.012, hd + 0.012, cz, segs);
        let r_mid = ellipse_ring_xz(y, hw + 0.036, hd + 0.036, cz, segs);
        let r_top = ellipse_ring_xz(y + 0.038, hw + 0.012, hd + 0.012, cz, segs);
        add_lofted_sections(&mut set.matte, &[&r_bot, &r_mid, &r_top], false, coat_color);
    }
    // Center front zip line + plush hood rim behind neck
    let (y0, _, hd0, cz0) = torso_ellipse_at(rig, 0.08);
    let (y1, _, hd1, cz1) = torso_ellipse_at(rig, 0.86);
    add_capsule_between(
        &mut set.metal,
        [0.0, y0, cz0 + hd0 + 0.038],
        [0.0, y1, cz1 + hd1 + 0.038],
        0.008,
        6,
        2,
        trim_color,
    );
    skin_torso_overlay(set, rig, start);
}

/// Rounded backpack hugging `rig.back_pos` with over-shoulder straps and optional rolled bedroll.
/// The rigid pack shell and bedroll bind to `PersonBone::Chest`, while the over-shoulder torso
/// straps deform smoothly with `Hips <-> Spine <-> Chest` so they stay flush during Jog/Panic twist.
pub fn add_backpack(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    bag_color: [f32; 4],
    strap_color: [f32; 4],
    bedroll_color: Option<[f32; 4]>,
) {
    let w = rig.torso_half_width * 1.48;
    let h = rig.torso_height * 0.76;
    let d = rig.torso_half_depth * 0.92;
    let center = [rig.back_pos[0], rig.back_pos[1], rig.back_pos[2] - d * 0.52];

    set.with_bone(PersonBone::Chest, |set| {
        // Main rounded pack shell
        add_rounded_box(
            &mut set.matte,
            center,
            [w, h, d],
            0.048,
            2,
            [0.0; 3],
            bag_color,
        );
        // Front/rear outer pocket pouch
        add_rounded_box(
            &mut set.matte,
            [center[0], center[1] - h * 0.14, center[2] - d * 0.44],
            [w * 0.74, h * 0.44, d * 0.36],
            0.026,
            2,
            [0.0; 3],
            shade_color(bag_color, 0.92),
        );

        // Optional rolled sleeping bag / bedroll strapped across top of backpack (Park Ranger!)
        if let Some(roll_col) = bedroll_color {
            let roll_y = center[1] + h * 0.58;
            add_cylinder(
                &mut set.matte,
                [center[0], roll_y, center[2]],
                0.068,
                0.068,
                w * 1.12,
                16,
                [0.0, 0.0, FRAC_PI_2],
                true,
                true,
                roll_col,
            );
            for side in [-1.0_f32, 1.0] {
                add_torus(
                    &mut set.matte,
                    [center[0] + side * w * 0.34, roll_y, center[2]],
                    0.070,
                    0.011,
                    14,
                    5,
                    [0.0, 0.0, FRAC_PI_2],
                    strap_color,
                );
            }
        }
    });

    // Over-shoulder backpack straps hugging chest & ribs, skinned smoothly to torso
    // so lower straps never detach or jut out during Jog/Panic torso twist & lean.
    let strap_start = set.vertex_counts();
    let (y_bot, hw_b, hd_b, cz_b) = torso_ellipse_at(rig, 0.34);
    let (y_top, hw_t, hd_t, cz_t) = torso_ellipse_at(rig, 0.88);
    for side in [-1.0_f32, 1.0] {
        let sx_t = side * hw_t * 0.74;
        let sx_b = side * hw_b * 0.78;
        add_tube_path(
            &mut set.matte,
            &[
                [sx_t, center[1] + h * 0.34, center[2] + d * 0.36],
                [sx_t, rig.neck_pos[1] - 0.005, 0.02],
                [sx_t, y_top, cz_t + hd_t + 0.018],
                [sx_b, y_bot + 0.02, cz_b + hd_b + 0.012],
                [sx_b, center[1] - h * 0.22, center[2] + d * 0.34],
            ],
            0.019,
            7,
            false,
            true,
            strap_color,
        );
    }
    skin_torso_overlay(set, rig, strap_start);
}

/// Cute metallic hoop or stud earrings attached cleanly beneath `rig` ears (strictly bound to `PersonBone::Head`).
pub fn add_earrings(
    set: &mut PersonMeshSet,
    rig: &CharacterRig,
    hoop: bool,
    color: [f32; 4],
) {
    set.push_bone(PersonBone::Head);
    let c = rig.head_center;
    let r = rig.head_radius;
    for side in [-1.0_f32, 1.0] {
        if hoop {
            add_torus(
                &mut set.metal,
                [c[0] + side * r * 1.04, c[1] - r * 0.28, c[2] - r * 0.02],
                r * 0.11,
                r * 0.024,
                14,
                6,
                [0.0, 0.0, FRAC_PI_2],
                color,
            );
        } else {
            add_sphere(
                &mut set.metal,
                [c[0] + side * r * 1.03, c[1] - r * 0.18, c[2] + r * 0.04],
                [r * 0.042; 3],
                8,
                5,
                [0.0; 3],
                color,
            );
        }
    }
    set.pop_bone();
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (winding, finite unit normals, grounding, anchors)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::people::{PersonKind, build_person_mesh_set};

    fn assert_valid_mesh_buffer(buf: &MeshBuffer, label: &str) {
        assert!(!buf.positions.is_empty(), "{label}: positions empty");
        assert_eq!(buf.positions.len(), buf.normals.len(), "{label}: normals mismatch");
        assert_eq!(buf.positions.len(), buf.uvs.len(), "{label}: uvs mismatch");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{label}: colors mismatch");
        assert_eq!(buf.indices.len() % 3, 0, "{label}: indices not multiple of 3");

        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite position at {i}: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            let len = dot3(*n, *n).sqrt();
            assert!(
                n[0].is_finite() && n[1].is_finite() && n[2].is_finite() && (len - 1.0).abs() < 1e-2,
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

    fn assert_valid_person_set(set: &PersonMeshSet, label: &str) {
        let names = ["matte", "glossy", "metal", "glass"];
        let mut non_empty = 0;
        for (buf, ch) in set.buffers().iter().zip(names) {
            if !buf.is_empty() {
                non_empty += 1;
                assert_valid_mesh_buffer(buf, &format!("{label}.{ch}"));
            }
        }
        assert!(non_empty > 0, "{label}: all 4 channels empty");
    }

    #[test]
    fn all_proportions_ground_cleanly_and_produce_ordered_anchors() {
        let presets = [
            (BodyProportion::Adult, 1.32, 1.54),
            (BodyProportion::StockyAdult, 1.32, 1.56),
            (BodyProportion::Elder, 1.24, 1.48),
            (BodyProportion::Teen, 1.30, 1.52),
            (BodyProportion::Kid, 1.05, 1.28),
            (BodyProportion::Toddler, 0.90, 1.12),
        ];

        for (prop, min_h, max_h) in presets {
            let mut set = PersonMeshSet::new();
            let spec = CharacterBaseSpec {
                proportion: prop,
                ..CharacterBaseSpec::default()
            };
            let rig = build_base_character(&mut set, &spec);
            set.ground_to_zero();

            assert_valid_person_set(&set, &format!("{prop:?}"));
            let (bmin, bmax) = set.aabb().expect("non-empty character");
            assert!(
                bmin[1].abs() < 1e-5,
                "{prop:?}: expected grounded min_y == 0.0, got {}",
                bmin[1]
            );
            let h = bmax[1] - bmin[1];
            assert!(
                h >= min_h && h <= max_h,
                "{prop:?}: base height {h:.3}m outside expected [{min_h}, {max_h}]"
            );

            // Anchor vertical ordering & left/right symmetry sanity
            assert!(rig.pelvis_pos[1] < rig.waist_pos[1]);
            assert!(rig.waist_pos[1] < rig.chest_pos[1]);
            assert!(rig.chest_pos[1] < rig.neck_pos[1]);
            assert!(rig.neck_pos[1] < rig.head_center[1]);
            assert!(rig.left_shoulder_pos[0] > 0.0 && rig.right_shoulder_pos[0] < 0.0);
            assert!(rig.left_hand_pos[0] > 0.0 && rig.right_hand_pos[0] < 0.0);
            assert!(rig.back_pos[2] < 0.0 && rig.chest_pos[2] > 0.0);
        }
    }

    #[test]
    fn all_hair_hat_glasses_face_and_clothing_helpers_pass_cw_validation() {
        let hair_styles = [
            HairStyle::CombedSidePart,
            HairStyle::SpikyShort,
            HairStyle::WavyBob,
            HairStyle::CurlyElderBun,
            HairStyle::VoluminousAfroCurls,
            HairStyle::HighPonytail,
            HairStyle::TwinPigtails,
            HairStyle::TwinBraids,
            HairStyle::MessyKidTufts,
            HairStyle::Pompadour,
            HairStyle::ToddlerWisps,
            HairStyle::ShortUnderHat,
        ];
        for hs in hair_styles {
            let mut set = PersonMeshSet::new();
            let rig = build_base_character(&mut set, &CharacterBaseSpec::default());
            add_hair(&mut set, &rig, hs, [0.35, 0.22, 0.14, 1.0]);
            set.ground_to_zero();
            assert_valid_person_set(&set, &format!("hair_{hs:?}"));
        }

        let hats = [
            HatStyle::StrawSunHat {
                crown_color: [0.88, 0.74, 0.46, 1.0],
                band_color: [0.38, 0.24, 0.16, 1.0],
            },
            HatStyle::RangerCampaignHat {
                color: [0.56, 0.54, 0.36, 1.0],
                band_color: [0.34, 0.22, 0.14, 1.0],
            },
            HatStyle::WideBrimSunHat {
                color: [0.90, 0.80, 0.62, 1.0],
                band_color: [0.76, 0.54, 0.44, 1.0],
            },
            HatStyle::PolicePeakedCap {
                cap_color: [0.18, 0.26, 0.44, 1.0],
                visor_color: [0.12, 0.13, 0.16, 1.0],
                badge_color: COLOR_GOLD_METAL,
            },
            HatStyle::ChefToque {
                color: [0.97, 0.96, 0.93, 1.0],
            },
            HatStyle::YellowHardHat {
                color: [0.98, 0.80, 0.14, 1.0],
            },
            HatStyle::FrenchBeret {
                color: [0.18, 0.42, 0.46, 1.0],
            },
            HatStyle::RibbedBeanie {
                color: [0.22, 0.28, 0.44, 1.0],
                cuff_color: [0.18, 0.23, 0.38, 1.0],
            },
            HatStyle::PomPomBeanie {
                color: [0.30, 0.56, 0.78, 1.0],
                cuff_color: [0.24, 0.48, 0.70, 1.0],
                pom_color: [0.32, 0.58, 0.80, 1.0],
            },
            HatStyle::BackwardsBaseballCap {
                color: [0.84, 0.24, 0.22, 1.0],
                visor_color: [0.74, 0.20, 0.18, 1.0],
            },
            HatStyle::SunVisor {
                color: [0.95, 0.96, 0.95, 1.0],
                trim_color: [0.68, 0.84, 0.76, 1.0],
            },
            HatStyle::DinoOnesieHood {
                color: [0.56, 0.78, 0.52, 1.0],
                crest_color: [0.38, 0.62, 0.36, 1.0],
                tooth_color: COLOR_TEETH_WHITE,
            },
            HatStyle::RaincoatHood {
                color: [0.98, 0.82, 0.16, 1.0],
                lining_color: [0.95, 0.88, 0.48, 1.0],
            },
            HatStyle::Sweatband {
                color: [0.22, 0.72, 0.76, 1.0],
                stripe_color: COLOR_WHITE_SOLE,
            },
        ];
        for (i, hat) in hats.into_iter().enumerate() {
            let mut set = PersonMeshSet::new();
            let rig = build_base_character(&mut set, &CharacterBaseSpec::default());
            add_hat(&mut set, &rig, hat);
            set.ground_to_zero();
            assert_valid_person_set(&set, &format!("hat_{i}"));
        }

        // Glasses + all clothing helpers combined
        let mut set = PersonMeshSet::new();
        let spec = CharacterBaseSpec {
            proportion: BodyProportion::StockyAdult,
            pants_style: PantsStyle::Skirt,
            shoe_style: ShoeStyle::RainBoot,
            leg_pose: LegPose::JoggingStride,
            left_arm: ArmPoseSpec::waving(SleeveLength::Long),
            right_arm: ArmPoseSpec::peace_sign(SleeveLength::ThreeQuarter),
            face: FaceSpec {
                eyes: EyeStyle::OpenBright,
                mouth: MouthStyle::OpenLaugh,
                mustache: MustacheStyle::Handlebar,
                eyelashes: true,
                freckles: true,
                ..FaceSpec::default()
            },
            ..CharacterBaseSpec::default()
        };
        let rig = build_base_character(&mut set, &spec);
        for g in [
            GlassesStyle::RoundWireGlasses,
            GlassesStyle::ThickRoundGlasses,
            GlassesStyle::BigRoundSunglasses,
            GlassesStyle::ForeheadSunglasses,
        ] {
            add_glasses(&mut set, &rig, g, [0.20, 0.16, 0.14, 1.0]);
        }
        add_collar(&mut set, &rig, [0.95, 0.94, 0.90, 1.0]);
        add_scarf(&mut set, &rig, [0.90, 0.68, 0.24, 1.0], [0.80, 0.56, 0.18, 1.0]);
        add_neckerchief(&mut set, &rig, [0.84, 0.20, 0.18, 1.0]);
        add_apron(&mut set, &rig, [0.94, 0.92, 0.86, 1.0], [0.88, 0.86, 0.80, 1.0]);
        add_overalls_bib_and_straps(&mut set, &rig, [0.28, 0.44, 0.66, 1.0], COLOR_GOLD_METAL);
        add_safety_vest(&mut set, &rig, [0.96, 0.48, 0.14, 1.0], [0.94, 0.96, 0.28, 1.0]);
        add_open_jacket_lapels(&mut set, &rig, [0.82, 0.22, 0.20, 1.0], COLOR_WHITE_SOLE, LapelStyle::Varsity);
        add_buttoned_vest(&mut set, &rig, [0.52, 0.38, 0.26, 1.0], [0.30, 0.20, 0.12, 1.0]);
        add_hoodie_pocket_and_strings(&mut set, &rig, [0.92, 0.72, 0.24, 1.0], COLOR_WHITE_SOLE);
        add_belt_and_pouches(&mut set, &rig, [0.20, 0.18, 0.16, 1.0], COLOR_SILVER_METAL, true);
        add_cape(&mut set, &rig, [0.84, 0.22, 0.20, 1.0], [0.76, 0.18, 0.16, 1.0]);
        add_striped_torso_bands(&mut set, &rig, &[[0.94, 0.62, 0.28, 1.0], COLOR_WHITE_SOLE]);
        add_plaid_shirt_accents(&mut set, &rig, [0.34, 0.14, 0.12, 1.0]);
        add_puffer_quilting(&mut set, &rig, [0.60, 0.82, 0.76, 1.0], COLOR_SILVER_METAL);
        add_backpack(
            &mut set,
            &rig,
            [0.52, 0.50, 0.34, 1.0],
            [0.36, 0.24, 0.16, 1.0],
            Some([0.74, 0.70, 0.54, 1.0]),
        );
        add_earrings(&mut set, &rig, true, COLOR_GOLD_METAL);

        set.ground_to_zero();
        assert_valid_person_set(&set, "all_helpers_combined");
        for buf in set.buffers() {
            assert!(!buf.is_empty(), "expected all 4 channels populated");
        }
    }

    #[test]
    fn person_kind_catalog_covers_all_30_characters_across_5_sheets() {
        assert_eq!(PersonKind::ALL.len(), PersonKind::COUNT);
        assert_eq!(PersonKind::COUNT, 30);

        for (i, &kind) in PersonKind::ALL.iter().enumerate() {
            assert_eq!(kind.index(), i);
            assert_eq!(kind.sheet_index(), i / 6);
            assert!(!kind.slug().is_empty());
            assert!(!kind.display_name().is_empty());
            assert!(kind.target_height_m() >= 1.0 && kind.target_height_m() <= 1.75);

            let set = build_person_mesh_set(kind);
            assert_valid_person_set(&set, kind.slug());
            let (bmin, _) = set.aabb().unwrap();
            assert!(bmin[1].abs() < 1e-5, "{}: not grounded", kind.slug());
        }

        for sheet in 0..PersonKind::SHEET_COUNT {
            let kinds = PersonKind::sheet_kinds(sheet);
            for (slot, k) in kinds.iter().enumerate() {
                assert_eq!(k.sheet_index(), sheet);
                assert_eq!(k.index(), sheet * 6 + slot);
            }
        }
    }

    #[test]
    fn all_arm_poses_shoes_pants_legs_faces_and_lapels_are_valid() {
        let arm_poses = [
            ArmPoseSpec::relaxed(SleeveLength::Sleeveless),
            ArmPoseSpec::waving(SleeveLength::Short),
            ArmPoseSpec::holding_front(SleeveLength::ThreeQuarter),
            ArmPoseSpec::holding_side(SleeveLength::Long),
            ArmPoseSpec::holding_high(SleeveLength::Short),
            ArmPoseSpec::thumbs_up(SleeveLength::Short),
            ArmPoseSpec::peace_sign(SleeveLength::Short),
            ArmPoseSpec::palm_out(SleeveLength::Long),
            ArmPoseSpec::hand_on_hip(SleeveLength::Long),
            ArmPoseSpec::pocket(SleeveLength::Long),
            ArmPoseSpec::hugging_chest(SleeveLength::Long),
            ArmPoseSpec::jogging(SleeveLength::Long, true),
            ArmPoseSpec::jogging(SleeveLength::Long, false),
        ];
        for (i, arm) in arm_poses.into_iter().enumerate() {
            let mut set = PersonMeshSet::new();
            let spec = CharacterBaseSpec {
                left_arm: arm,
                right_arm: arm,
                ..CharacterBaseSpec::default()
            };
            let rig = build_base_character(&mut set, &spec);
            assert_valid_person_set(&set, &format!("arm_pose_{i}"));
            assert!(rig.left_hand_pos[0].is_finite() && rig.right_hand_pos[0].is_finite());
        }

        let shoes = [
            ShoeStyle::Sneaker,
            ShoeStyle::WorkBoot,
            ShoeStyle::Loafer,
            ShoeStyle::Flat,
            ShoeStyle::Sandal,
            ShoeStyle::RainBoot,
            ShoeStyle::Slipper,
        ];
        let pants = [
            PantsStyle::Jeans,
            PantsStyle::CuffedJeans,
            PantsStyle::Shorts,
            PantsStyle::Slacks,
            PantsStyle::TrackPants,
            PantsStyle::Skirt,
            PantsStyle::Overalls,
            PantsStyle::Onesie,
        ];
        let legs = [
            LegPose::Standing,
            LegPose::WideStance,
            LegPose::WalkingStride,
            LegPose::JoggingStride,
        ];
        for (i, &p) in pants.iter().enumerate() {
            let mut set = PersonMeshSet::new();
            let spec = CharacterBaseSpec {
                pants_style: p,
                shoe_style: shoes[i % shoes.len()],
                leg_pose: legs[i % legs.len()],
                hem_trim_color: Some([0.90, 0.88, 0.84, 1.0]),
                face: FaceSpec {
                    eyes: match i % 3 {
                        0 => EyeStyle::OpenBright,
                        1 => EyeStyle::SquintHappy,
                        _ => EyeStyle::ClosedSmile,
                    },
                    mouth: match i % 4 {
                        0 => MouthStyle::OpenLaugh,
                        1 => MouthStyle::GentleSmile,
                        2 => MouthStyle::Grin,
                        _ => MouthStyle::OpenO,
                    },
                    mustache: match i % 3 {
                        0 => MustacheStyle::None,
                        1 => MustacheStyle::ThickBrown,
                        _ => MustacheStyle::Handlebar,
                    },
                    ..FaceSpec::default()
                },
                ..CharacterBaseSpec::default()
            };
            let rig = build_base_character(&mut set, &spec);
            let lapel = match i % 4 {
                0 => LapelStyle::Cardigan,
                1 => LapelStyle::Blazer,
                2 => LapelStyle::UtilityJacket,
                _ => LapelStyle::Varsity,
            };
            add_open_jacket_lapels(
                &mut set,
                &rig,
                [0.42, 0.48, 0.34, 1.0],
                COLOR_WHITE_SOLE,
                lapel,
            );
            set.ground_to_zero();
            assert_valid_person_set(&set, &format!("combo_{p:?}"));
        }
    }

    #[test]
    fn hoods_leave_front_face_cavity_completely_unobstructed() {
        let mut base = PersonMeshSet::new();
        let rig = build_base_character(
            &mut base,
            &CharacterBaseSpec {
                proportion: BodyProportion::Kid,
                ..CharacterBaseSpec::default()
            },
        );
        let c = rig.head_center;
        let r = rig.head_radius;

        for (label, hat) in [
            (
                "RaincoatHood",
                HatStyle::RaincoatHood {
                    color: [0.98, 0.82, 0.16, 1.0],
                    lining_color: [0.95, 0.88, 0.48, 1.0],
                },
            ),
            (
                "DinoOnesieHood",
                HatStyle::DinoOnesieHood {
                    color: [0.56, 0.78, 0.52, 1.0],
                    crest_color: [0.38, 0.62, 0.36, 1.0],
                    tooth_color: COLOR_TEETH_WHITE,
                },
            ),
        ] {
            let mut hood_only = PersonMeshSet::new();
            add_hat(&mut hood_only, &rig, hat);
            assert_valid_person_set(&hood_only, label);
            for buf in hood_only.buffers() {
                for p in &buf.positions {
                    let in_face = (p[0] - c[0]).abs() < r * 0.72
                        && (p[1] - c[1]).abs() < r * 0.62
                        && p[2] > c[2] + r * 0.42;
                    assert!(
                        !in_face,
                        "{label}: hood vertex {p:?} clips into front face cavity (head={c:?}, r={r})"
                    );
                }
            }
        }
    }

    #[test]
    fn waving_arm_raises_hand_cheerfully_above_shoulder() {
        let mut set = PersonMeshSet::new();
        let rig = build_base_character(
            &mut set,
            &CharacterBaseSpec {
                left_arm: ArmPoseSpec::waving(SleeveLength::Short),
                right_arm: ArmPoseSpec::waving(SleeveLength::Short),
                ..CharacterBaseSpec::default()
            },
        );
        assert!(
            rig.left_hand_pos[1] > rig.left_shoulder_pos[1] + 0.08,
            "left waving hand {:?} must rise above shoulder {:?}",
            rig.left_hand_pos,
            rig.left_shoulder_pos
        );
        assert!(
            rig.right_hand_pos[1] > rig.right_shoulder_pos[1] + 0.08,
            "right waving hand {:?} must rise above shoulder {:?}",
            rig.right_hand_pos,
            rig.right_shoulder_pos
        );
    }

    #[test]
    fn gentle_smile_sits_proud_of_puffed_pixar_head_surface() {
        for prop in [
            BodyProportion::Adult,
            BodyProportion::StockyAdult,
            BodyProportion::Elder,
            BodyProportion::Teen,
            BodyProportion::Kid,
            BodyProportion::Toddler,
        ] {
            let mut set = PersonMeshSet::new();
            let rig = build_base_character(
                &mut set,
                &CharacterBaseSpec {
                    proportion: prop,
                    face: FaceSpec {
                        mouth: MouthStyle::GentleSmile,
                        ..FaceSpec::default()
                    },
                    ..CharacterBaseSpec::default()
                },
            );
            let (skin_pt, _) = head_surface_point(&rig, 0.0, -0.36, 0.0);
            let (smile_pt, _) = head_surface_point(&rig, 0.0, -0.36, rig.head_radius * 0.026);
            assert!(
                smile_pt[2] > skin_pt[2] + 0.004,
                "{prop:?}: smile must protrude cleanly beyond sculpted chin surface"
            );
        }
    }
}
