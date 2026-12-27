//! Pure-Rust, zero-allocation procedural humanoid animation solver for Frizzy Foe's 30 stylized
//! islander characters.
//!
//! # Invariants
//! - **100% Godot-free**: Uses only standard library math so all kinematics and unit tests run
//!   directly under `cargo test` without an engine context.
//! - **Zero per-frame heap allocations**: All poses, state accumulators, and blend accumulators
//!   are fixed-size stack `Copy` values.
//! - **Coordinate & rotation convention (Godot right-handed)**:
//!   - Character local space: `+Z` forward, `+Y` up, `+X` character's left (`-X` right).
//!   - Quaternions are unit-length `[x, y, z, w]` matching `godot::builtin::Quaternion::new`.
//!   - `+X` pitch rotates `+Y -> +Z` and `+Z -> -Y` (downward thighs/arms swing forward with `-X`
//!     pitch and backward with `+X` pitch; downward shins bend backward at the knee with `+X`
//!     pitch; head nods chin down with `+X` pitch).
//!   - `+Y` yaw turns left (`+Z -> +X`); `-Y` turns right.
//!   - `+Z` roll tilts `+X` upward toward `+Y` (left shoulder rises / torso leans right).
//! - **Rest-pose relativity**: Skeleton rest transforms encode each character's sculpted bind pose,
//!   so identity rotations reproduce the exact sculpted R3 character and animations apply clean
//!   biomechanical deltas around that rest pose.

use std::f32::consts::{PI, TAU};

use crate::game::story::BiomeMood;
use crate::physics::people::PersonKind;
use crate::physics::people::skeleton::{PERSON_BONE_COUNT, PersonBone};

// ---------------------------------------------------------------------------
// Canonical biomechanical & timing constants
// ---------------------------------------------------------------------------

/// Reference adult standing height used to normalize per-character bounce/sway amplitudes.
const REF_ADULT_HEIGHT_M: f32 = 1.52;

/// Minimum allowed delta time per animation step to guard against zero/negative inputs.
const MIN_DT_SECS: f32 = 0.0;

/// Maximum allowed delta time per animation step to prevent phase explosions on hitches.
const MAX_DT_SECS: f32 = 0.10;

/// Exponential blend speed when transitioning between calm states (`Idle` / `Walk` / `Jog`).
const CALM_BLEND_RATE_PER_S: f32 = 7.5;

/// Faster exponential blend speed when startled into `Panic`.
const PANIC_BLEND_RATE_PER_S: f32 = 13.0;

/// Exponential smoothing rate for head look-at tracking toward the player ferret.
const LOOK_SMOOTH_RATE_PER_S: f32 = 8.5;

/// Maximum comfortable horizontal head+neck look-at yaw (`±35°`).
const LOOK_MAX_YAW_RAD: f32 = 35.0 * PI / 180.0;

/// Maximum comfortable vertical head+neck look-at pitch (`±18°`).
const LOOK_MAX_PITCH_RAD: f32 = 18.0 * PI / 180.0;

/// Fraction of look-at rotation distributed to the neck (remainder goes to the head).
const NECK_LOOK_SHARE: f32 = 0.35;

/// Fraction of look-at rotation distributed to the head.
const HEAD_LOOK_SHARE: f32 = 0.65;

/// Base breathing angular frequency (~0.26 Hz, ~3.8 s cycle).
const BREATH_FREQ_RAD_PER_S: f32 = 1.65;

/// Minimum speed floor used to advance gait phase while walking/jogging if speed briefly dips.
const WALK_MIN_SPEED_MPS: f32 = 0.35;

/// Minimum speed floor used to keep jog motion lively even during tight turns.
const JOG_MIN_SPEED_MPS: f32 = 1.80;

/// Minimum effective speed floor during `Panic` so startled NPCs scramble even if cornered.
const PANIC_MIN_SPEED_MPS: f32 = 3.40;

/// Cadence multiplier during `Panic` for frantic high-knee leg churn.
const PANIC_CADENCE_MULT: f32 = 1.32;

/// Minimum blend weight worth evaluating in the hot path.
const ACTIVE_WEIGHT_EPS: f32 = 1.0e-4;

/// Crisp unison forward torso lean during Megalopolis `OrderMarch` (radians).
const ORDER_MARCH_LEAN_RAD: f32 = 0.02;

/// Minimum march speed floor used to keep `OrderMarch` unison lockstep advancing (m/s).
const ORDER_MARCH_MIN_SPEED_MPS: f32 = 1.45;

/// Shared cadence (radians per meter) keeping `OrderMarch` crowds synchronized across heights.
const ORDER_MARCH_STRIDE_FREQ_PER_M: f32 = 4.45;

/// Canonical rhythmic clapping frequency during [`AnimLocomotionState::Clap`] (Hz).
const CLAP_FREQ_HZ: f32 = 3.4;

/// Identity quaternion `[x, y, z, w]`.
pub const QUAT_IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

// ---------------------------------------------------------------------------
// Per-character metadata & personality profiles
// ---------------------------------------------------------------------------

/// How an arm behaves across idle, locomotion, and panic states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArmAnimMode {
    /// Unencumbered arm with full natural counter-swing during walk/jog and flail in panic.
    FreeSwing,
    /// Cheerfully raised waving arm that oscillates gently even while strolling.
    Wave,
    /// Carrying a handheld front/elevated prop or resting on a strap/hip/pocket; uses steady damped bob.
    PropCarry,
    /// Carrying a hanging side prop (briefcase, basket, watering can, tote bag) with natural pendulum swing.
    SideCarry,
    /// Hugging an object or gripping backpack straps close to the chest; minimal sway.
    ChestHug,
    /// Expressively raised hero/thumbs-up/peace/aim arm with proud buoyant bounce.
    OverheadRaise,
}

/// Distinct biomechanical walk/stride style tailored to character age and archetype.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GaitStyle {
    /// Relaxed everyday island stroll.
    CasualWalk,
    /// Purposeful, slightly longer commuter/ranger stride.
    BriskWalk,
    /// Springy, energetic athletic stride.
    AthleticJog,
    /// Gentle, shorter, steady elder stroll with lower bounce.
    ElderStroll,
    /// Bouncy, playful kid stride with extra vertical pep.
    KidSkipBounce,
    /// Cute wide-stance toddler waddle with pronounced lateral hip roll.
    ToddlerWaddle,
}

/// Signature idle gesture layered over breathing and weight-shifting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdleGesture {
    /// Subtle natural relaxed idle with breathing and curious look-around.
    None,
    /// Cheerful left-hand wave oscillation.
    WaveLeft,
    /// Cheerful right-hand wave oscillation.
    WaveRight,
    /// Rhythmic superhero right-hand fist pump with proud chest lift.
    HeroFistPump,
    /// Upbeat left-hand thumbs-up bob.
    ThumbsUpLeft,
    /// Playful right-hand peace sign tilt & bob.
    PeaceRight,
    /// BBQ Dad classic silver-tongs double-click bounce on the left hand.
    TongsBobLeft,
    /// Chef rhythmic spatula flip-bob on the left hand.
    SpatulaBobLeft,
    /// Varsity teen periodic soda-straw sip nod with left cup lift.
    SipSodaLeft,
    /// Paper Plane Boy excited right-arm launch aim rock.
    PaperPlaneAimRight,
    /// Vest Grandpa warm double-palm storytelling gesture.
    StorytellerPalms,
    /// Cozy bilateral chest-hugging cradle sway (teddy bear / stack of books).
    CradleChest,
    /// Teal Jogger light athletic warm-up jog-in-place bounce.
    JogInPlace,
}

/// Tailored animation profile for each of Frizzy Foe's 30 stylized islander characters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersonAnimProfile {
    /// Animation mode for the character's left arm (`+X`).
    pub left_arm: ArmAnimMode,
    /// Animation mode for the character's right arm (`-X`).
    pub right_arm: ArmAnimMode,
    /// Base biomechanical walk cadence and silhouette style.
    pub gait: GaitStyle,
    /// Character-specific idle gesture layered on top of breathing & gaze.
    pub idle_gesture: IdleGesture,
    /// Standing height normalized to `REF_ADULT_HEIGHT_M` (scales translational hip bounce/sway).
    pub height_scale: f32,
    /// Gait phase advance in radians per meter of ground travel (higher for shorter legs).
    pub stride_freq_per_m: f32,
    /// Personality liveliness scalar (`0.80..1.20`) modulating idle breathing, gaze, and gestures.
    pub energy: f32,
}

impl PersonAnimProfile {
    /// Construct a profile with height-calibrated stride cadence.
    const fn new(
        kind: PersonKind,
        left_arm: ArmAnimMode,
        right_arm: ArmAnimMode,
        gait: GaitStyle,
        idle_gesture: IdleGesture,
        energy: f32,
    ) -> Self {
        let height_scale = kind.target_height_m() / REF_ADULT_HEIGHT_M;
        let base_freq_per_m = match gait {
            GaitStyle::CasualWalk => 4.35,
            GaitStyle::BriskWalk => 4.55,
            GaitStyle::AthleticJog => 4.75,
            GaitStyle::ElderStroll => 4.20,
            GaitStyle::KidSkipBounce => 5.30,
            GaitStyle::ToddlerWaddle => 6.40,
        };
        Self {
            left_arm,
            right_arm,
            gait,
            idle_gesture,
            height_scale,
            stride_freq_per_m: base_freq_per_m,
            energy,
        }
    }

    /// Return the canonical procedural animation profile for any of the 30 [`PersonKind`]s.
    pub const fn for_kind(kind: PersonKind) -> Self {
        use ArmAnimMode as Arm;
        use GaitStyle as Gait;
        use IdleGesture as Gest;

        match kind {
            // Sheet 1 — Rural / Outdoors / Active
            PersonKind::OrchardFarmer => Self::new(
                kind,
                Arm::SideCarry,
                Arm::FreeSwing,
                Gait::CasualWalk,
                Gest::None,
                0.94,
            ),
            PersonKind::ParkRanger => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::PropCarry,
                Gait::BriskWalk,
                Gest::None,
                1.02,
            ),
            PersonKind::GardenGrandma => Self::new(
                kind,
                Arm::Wave,
                Arm::SideCarry,
                Gait::ElderStroll,
                Gest::WaveLeft,
                0.92,
            ),
            PersonKind::BbqDad => Self::new(
                kind,
                Arm::PropCarry,
                Arm::FreeSwing,
                Gait::CasualWalk,
                Gest::TongsBobLeft,
                1.04,
            ),
            PersonKind::TealJogger => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::FreeSwing,
                Gait::AthleticJog,
                Gest::JogInPlace,
                1.18,
            ),
            PersonKind::StripedKid => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::Wave,
                Gait::KidSkipBounce,
                Gest::WaveRight,
                1.16,
            ),

            // Sheet 2 — Professions / City
            PersonKind::PoliceOfficer => Self::new(
                kind,
                Arm::Wave,
                Arm::PropCarry,
                Gait::BriskWalk,
                Gest::WaveLeft,
                1.00,
            ),
            PersonKind::Chef => Self::new(
                kind,
                Arm::PropCarry,
                Arm::FreeSwing,
                Gait::CasualWalk,
                Gest::SpatulaBobLeft,
                1.05,
            ),
            PersonKind::ConstructionWorker => Self::new(
                kind,
                Arm::OverheadRaise,
                Arm::PropCarry,
                Gait::BriskWalk,
                Gest::ThumbsUpLeft,
                1.04,
            ),
            PersonKind::OfficeCommuter => Self::new(
                kind,
                Arm::PropCarry,
                Arm::SideCarry,
                Gait::BriskWalk,
                Gest::None,
                0.98,
            ),
            PersonKind::BeretArtist => Self::new(
                kind,
                Arm::PropCarry,
                Arm::FreeSwing,
                Gait::CasualWalk,
                Gest::None,
                1.02,
            ),
            PersonKind::CameraTourist => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::OverheadRaise,
                Gait::CasualWalk,
                Gest::PeaceRight,
                1.10,
            ),

            // Sheet 3 — Everyday Islanders
            PersonKind::LavenderShopper => Self::new(
                kind,
                Arm::SideCarry,
                Arm::FreeSwing,
                Gait::CasualWalk,
                Gest::None,
                0.96,
            ),
            PersonKind::MustardHoodieTeen => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::PropCarry,
                Gait::CasualWalk,
                Gest::None,
                0.94,
            ),
            PersonKind::VestGrandpa => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::FreeSwing,
                Gait::ElderStroll,
                Gest::StorytellerPalms,
                0.88,
            ),
            PersonKind::HeadphoneGirl => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::FreeSwing,
                Gait::CasualWalk,
                Gest::None,
                1.08,
            ),
            PersonKind::SunglassesGuy => Self::new(
                kind,
                Arm::OverheadRaise,
                Arm::FreeSwing,
                Gait::CasualWalk,
                Gest::ThumbsUpLeft,
                1.05,
            ),
            PersonKind::PonytailOverallsGirl => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::Wave,
                Gait::KidSkipBounce,
                Gest::WaveRight,
                1.12,
            ),

            // Sheet 4 — Neighborhood / Summer
            PersonKind::SkaterBoy => Self::new(
                kind,
                Arm::PropCarry,
                Arm::FreeSwing,
                Gait::BriskWalk,
                Gest::None,
                1.10,
            ),
            PersonKind::YellowRaincoatGirl => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::FreeSwing,
                Gait::KidSkipBounce,
                Gest::None,
                1.14,
            ),
            PersonKind::MintTracksuitGrandma => Self::new(
                kind,
                Arm::Wave,
                Arm::FreeSwing,
                Gait::ElderStroll,
                Gest::WaveLeft,
                0.96,
            ),
            PersonKind::VarsityJacketTeen => Self::new(
                kind,
                Arm::ChestHug,
                Arm::PropCarry,
                Gait::CasualWalk,
                Gest::SipSodaLeft,
                1.00,
            ),
            PersonKind::BackpackGlassesKid => Self::new(
                kind,
                Arm::ChestHug,
                Arm::ChestHug,
                Gait::KidSkipBounce,
                Gest::None,
                1.08,
            ),
            PersonKind::SunhatSundressWoman => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::FreeSwing,
                Gait::CasualWalk,
                Gest::None,
                0.96,
            ),

            // Sheet 5 — Kids & Cozy
            PersonKind::DinoOnesieKid => Self::new(
                kind,
                Arm::OverheadRaise,
                Arm::FreeSwing,
                Gait::KidSkipBounce,
                Gest::None,
                1.18,
            ),
            PersonKind::BraidsBookwormGirl => Self::new(
                kind,
                Arm::ChestHug,
                Arm::ChestHug,
                Gait::KidSkipBounce,
                Gest::CradleChest,
                1.00,
            ),
            PersonKind::PaperPlaneBoy => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::OverheadRaise,
                Gait::KidSkipBounce,
                Gest::PaperPlaneAimRight,
                1.16,
            ),
            PersonKind::TeddyBearToddler => Self::new(
                kind,
                Arm::ChestHug,
                Arm::ChestHug,
                Gait::ToddlerWaddle,
                Gest::CradleChest,
                1.06,
            ),
            PersonKind::WinterPufferGirl => Self::new(
                kind,
                Arm::FreeSwing,
                Arm::FreeSwing,
                Gait::KidSkipBounce,
                Gest::None,
                1.06,
            ),
            PersonKind::SuperheroCapeKid => Self::new(
                kind,
                Arm::PropCarry,
                Arm::OverheadRaise,
                Gait::KidSkipBounce,
                Gest::HeroFistPump,
                1.20,
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// Locomotion state, inputs, and zero-alloc pose output
// ---------------------------------------------------------------------------

/// One-shot / looping named story-local acting beats driven by [`AnimLocomotionState::StoryAct`].
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoryActKind {
    FoghornPull = 0,
    ClipboardDrop = 1,
    FetchToss = 2,
    ProtractorSweat = 3,
    SheepishGrin = 4,
    SkateOllieWhoop = 5,
    WhiteGlovePose = 6,
    CrayonSlipAndLaugh = 7,
    CardiganBackStep = 8,
    ClipboardDropReveal = 9,
    PostGameTrophySit = 10,
}

impl StoryActKind {
    /// Total number of named story acting clips.
    pub const COUNT: usize = 11;

    /// Canonical order of all story acting clips.
    pub const ALL: [Self; Self::COUNT] = [
        Self::FoghornPull,
        Self::ClipboardDrop,
        Self::FetchToss,
        Self::ProtractorSweat,
        Self::SheepishGrin,
        Self::SkateOllieWhoop,
        Self::WhiteGlovePose,
        Self::CrayonSlipAndLaugh,
        Self::CardiganBackStep,
        Self::ClipboardDropReveal,
        Self::PostGameTrophySit,
    ];

    /// Zero-based index (`0..11`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Stable snake_case identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::FoghornPull => "foghorn_pull",
            Self::ClipboardDrop => "clipboard_drop",
            Self::FetchToss => "fetch_toss",
            Self::ProtractorSweat => "protractor_sweat",
            Self::SheepishGrin => "sheepish_grin",
            Self::SkateOllieWhoop => "skate_ollie_whoop",
            Self::WhiteGlovePose => "white_glove_pose",
            Self::CrayonSlipAndLaugh => "crayon_slip_and_laugh",
            Self::CardiganBackStep => "cardigan_back_step",
            Self::ClipboardDropReveal => "clipboard_drop_reveal",
            Self::PostGameTrophySit => "post_game_trophy_sit",
        }
    }
}

/// High-level procedural locomotion and story mood state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimLocomotionState {
    Idle,
    Walk,
    Jog,
    Panic,
    OrderMarch,
    OrderIdle,
    CheerWave,
    Clap,
    Dance,
    Lounge,
    PaperPlaneToss,
    StoryAct(StoryActKind),
}

impl AnimLocomotionState {
    /// Total number of locomotion/mood slots in the blend machine.
    pub const COUNT: usize = 12;

    /// Canonical order matching [`PersonAnimState::blend_weights`].
    pub const ALL: [AnimLocomotionState; Self::COUNT] = [
        Self::Idle,
        Self::Walk,
        Self::Jog,
        Self::Panic,
        Self::OrderMarch,
        Self::OrderIdle,
        Self::CheerWave,
        Self::Clap,
        Self::Dance,
        Self::Lounge,
        Self::PaperPlaneToss,
        Self::StoryAct(StoryActKind::FoghornPull),
    ];

    /// Zero-based blend-slot index (`0..12`).
    #[inline]
    pub const fn index(self) -> usize {
        match self {
            Self::Idle => 0,
            Self::Walk => 1,
            Self::Jog => 2,
            Self::Panic => 3,
            Self::OrderMarch => 4,
            Self::OrderIdle => 5,
            Self::CheerWave => 6,
            Self::Clap => 7,
            Self::Dance => 8,
            Self::Lounge => 9,
            Self::PaperPlaneToss => 10,
            Self::StoryAct(_) => 11,
        }
    }

    /// Classify an NPC's horizontal travel speed and panic flag into a locomotion state.
    #[inline]
    pub fn from_motion(speed_mps: f32, is_panicking: bool) -> Self {
        if is_panicking {
            Self::Panic
        } else if speed_mps >= 2.25 {
            Self::Jog
        } else if speed_mps >= 0.20 {
            Self::Walk
        } else {
            Self::Idle
        }
    }
}

/// Per-frame inputs supplied to [`PersonAnimState::step`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimInputs {
    /// Frame delta time in seconds.
    pub dt_secs: f32,
    /// Target locomotion state to smoothly cross-fade toward.
    pub state: AnimLocomotionState,
    /// Ground speed in meters per second (speed-locks the gait stride cycle).
    pub speed_mps: f32,
    /// Desired look-at yaw in character local space (`+Y` left, `-Y` right), radians.
    pub look_target_yaw_rad: f32,
    /// Desired look-at pitch in character local space (`+X` chin down, `-X` chin up), radians.
    pub look_target_pitch_rad: f32,
    /// Blend weight `[0.0, 1.0]` toward the look-at target (e.g., player ferret proximity).
    pub look_target_weight: f32,
}

impl Default for AnimInputs {
    fn default() -> Self {
        Self {
            dt_secs: 1.0 / 60.0,
            state: AnimLocomotionState::Idle,
            speed_mps: 0.0,
            look_target_yaw_rad: 0.0,
            look_target_pitch_rad: 0.0,
            look_target_weight: 0.0,
        }
    }
}

/// Pure-Rust evaluated pose for all 13 skeleton bones plus additive hips offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersonPose {
    /// Additive pelvic bounce/sway `[x, y, z]` in meters around rest hips.
    pub hips_offset_m: [f32; 3],
    /// Local unit quaternions `[x, y, z, w]` indexed by `PersonBone as usize`.
    pub bone_rotations: [[f32; 4]; PERSON_BONE_COUNT],
}

impl Default for PersonPose {
    fn default() -> Self {
        Self::identity()
    }
}

impl PersonPose {
    /// Exact rest pose (zero hips offset, identity quaternion on every bone).
    #[inline]
    pub const fn identity() -> Self {
        Self {
            hips_offset_m: [0.0, 0.0, 0.0],
            bone_rotations: [QUAT_IDENTITY; PERSON_BONE_COUNT],
        }
    }

    /// Read a bone's local unit quaternion `[x, y, z, w]`.
    #[inline]
    pub const fn bone_rotation(&self, bone: PersonBone) -> [f32; 4] {
        self.bone_rotations[bone as usize]
    }

    /// Set a bone's local unit quaternion `[x, y, z, w]`.
    #[inline]
    pub fn set_bone_rotation(&mut self, bone: PersonBone, q: [f32; 4]) {
        self.bone_rotations[bone as usize] = q;
    }
}

/// Stateful per-NPC animation driver with continuous phases and smooth cross-fading.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersonAnimState {
    /// Continuous idle/gesture timer in seconds (seeded per NPC).
    pub idle_time_secs: f32,
    /// Unseeded synchronized clock in seconds used by Megalopolis unison `OrderMarch`.
    pub order_time_secs: f32,
    /// Speed-locked gait cycle phase in `[0, TAU)` radians.
    pub gait_phase_rad: f32,
    /// Unseeded synchronized march phase in `[0, TAU)` radians (ignores `seed_phase_rad`).
    pub order_phase_rad: f32,
    /// Active cross-fade weights indexed by [`AnimLocomotionState::index`] (sum = 1.0).
    pub blend_weights: [f32; AnimLocomotionState::COUNT],
    /// Smoothed look-at yaw in radians.
    pub look_yaw_rad: f32,
    /// Smoothed look-at pitch in radians.
    pub look_pitch_rad: f32,
    /// Unique deterministic phase offset in `[0, TAU)` so crowds never move in lockstep.
    pub seed_phase_rad: f32,
    /// Current biome story mood driving Order vs. Madness/Celebration animation behavior.
    pub biome_mood: BiomeMood,
    /// Currently selected story-local acting clip for the `StoryAct` blend slot.
    pub active_story_act: StoryActKind,
}

impl PersonAnimState {
    /// Create a fresh animation state starting in `Idle` with deterministic crowd desync.
    pub fn new(seed: u32) -> Self {
        Self::new_in_state(seed, AnimLocomotionState::Idle)
    }

    /// Create a fresh animation state starting cleanly at full weight in `initial_state`.
    pub fn new_in_state(seed: u32, initial_state: AnimLocomotionState) -> Self {
        let seed_phase_rad = deterministic_seed_phase_rad(seed);
        let mut blend_weights = [0.0; AnimLocomotionState::COUNT];
        blend_weights[initial_state.index()] = 1.0;
        let active_story_act = match initial_state {
            AnimLocomotionState::StoryAct(act) => act,
            _ => StoryActKind::FoghornPull,
        };

        Self {
            idle_time_secs: seed_phase_rad * 2.1,
            order_time_secs: 0.0,
            gait_phase_rad: seed_phase_rad,
            order_phase_rad: 0.0,
            blend_weights,
            look_yaw_rad: 0.0,
            look_pitch_rad: 0.0,
            seed_phase_rad,
            biome_mood: BiomeMood::Order,
            active_story_act,
        }
    }

    /// Advance phase accumulators, smooth cross-fade weights and look-at gaze, and evaluate the
    /// final blended [`PersonPose`] with zero heap allocations.
    pub fn step(&mut self, profile: &PersonAnimProfile, input: &AnimInputs) -> PersonPose {
        let dt = sanitize_finite(input.dt_secs).clamp(MIN_DT_SECS, MAX_DT_SECS);
        let speed = sanitize_finite(input.speed_mps).max(0.0);

        if let AnimLocomotionState::StoryAct(act) = input.state {
            self.active_story_act = act;
        }

        // Advance continuous clocks.
        self.idle_time_secs += dt;
        self.order_time_secs += dt;

        // Exponentially smooth cross-fade weights toward `input.state`.
        let blend_rate = if input.state == AnimLocomotionState::Panic {
            PANIC_BLEND_RATE_PER_S
        } else {
            CALM_BLEND_RATE_PER_S
        };
        let alpha = exp_smooth_alpha(blend_rate, dt);
        let target_idx = input.state.index();
        let mut weight_sum = 0.0_f32;
        for (i, w) in self.blend_weights.iter_mut().enumerate() {
            let target = if i == target_idx { 1.0 } else { 0.0 };
            *w += (target - *w) * alpha;
            if *w < 0.0 {
                *w = 0.0;
            }
            weight_sum += *w;
        }
        if weight_sum > 1.0e-6 {
            let inv = 1.0 / weight_sum;
            for w in &mut self.blend_weights {
                *w *= inv;
            }
        } else {
            self.blend_weights = [0.0; AnimLocomotionState::COUNT];
            self.blend_weights[target_idx] = 1.0;
        }

        // Advance speed-locked gait phase whenever any locomotion weight is active.
        let walk_w = self.blend_weights[AnimLocomotionState::Walk.index()];
        let jog_w = self.blend_weights[AnimLocomotionState::Jog.index()];
        let panic_w = self.blend_weights[AnimLocomotionState::Panic.index()];
        let loco_w = walk_w + jog_w + panic_w;
        if loco_w > ACTIVE_WEIGHT_EPS && dt > 0.0 {
            let min_speed = (walk_w * WALK_MIN_SPEED_MPS
                + jog_w * JOG_MIN_SPEED_MPS
                + panic_w * PANIC_MIN_SPEED_MPS)
                / loco_w;
            let cadence_mult = 1.0 + (PANIC_CADENCE_MULT - 1.0) * (panic_w / loco_w);
            let effective_speed = speed.max(min_speed);
            let d_phase = effective_speed * profile.stride_freq_per_m * cadence_mult * dt;
            self.gait_phase_rad = (self.gait_phase_rad + d_phase).rem_euclid(TAU);
        }

        // Advance unseeded unison march phase so Megalopolis `OrderMarch` ignores `seed_phase_rad`.
        let order_march_w = self.blend_weights[AnimLocomotionState::OrderMarch.index()];
        if order_march_w > ACTIVE_WEIGHT_EPS && dt > 0.0 {
            let march_speed = speed.max(ORDER_MARCH_MIN_SPEED_MPS);
            let d_phase = march_speed * ORDER_MARCH_STRIDE_FREQ_PER_M * dt;
            self.order_phase_rad = (self.order_phase_rad + d_phase).rem_euclid(TAU);
        }

        // Smoothly update look-at yaw/pitch clamped to comfortable anatomical range.
        let look_weight = sanitize_finite(input.look_target_weight).clamp(0.0, 1.0);
        let target_yaw = sanitize_finite(input.look_target_yaw_rad)
            .clamp(-LOOK_MAX_YAW_RAD, LOOK_MAX_YAW_RAD)
            * look_weight;
        let target_pitch = sanitize_finite(input.look_target_pitch_rad)
            .clamp(-LOOK_MAX_PITCH_RAD, LOOK_MAX_PITCH_RAD)
            * look_weight;
        let look_alpha = exp_smooth_alpha(LOOK_SMOOTH_RATE_PER_S, dt);
        self.look_yaw_rad += (target_yaw - self.look_yaw_rad) * look_alpha;
        self.look_pitch_rad += (target_pitch - self.look_pitch_rad) * look_alpha;

        // Evaluate only active states and blend cleanly via shortest-arc quaternion nlerp.
        let mut active_poses = [PersonPose::identity(); AnimLocomotionState::COUNT];
        for state in AnimLocomotionState::ALL {
            let idx = state.index();
            if self.blend_weights[idx] > ACTIVE_WEIGHT_EPS {
                let resolved_state = match state {
                    AnimLocomotionState::StoryAct(_) => {
                        AnimLocomotionState::StoryAct(self.active_story_act)
                    }
                    other => other,
                };
                let (phase_rad, eval_time, seed_phase) =
                    if resolved_state == AnimLocomotionState::OrderMarch
                        && self.biome_mood == BiomeMood::Order
                    {
                        (self.order_phase_rad, self.order_time_secs, 0.0)
                    } else {
                        (self.gait_phase_rad, self.idle_time_secs, self.seed_phase_rad)
                    };
                active_poses[idx] = eval_state_pose(
                    profile,
                    resolved_state,
                    phase_rad,
                    eval_time,
                    seed_phase,
                    self.look_yaw_rad,
                    self.look_pitch_rad,
                    look_weight,
                );
            }
        }

        blend_weighted_poses(&active_poses, &self.blend_weights)
    }
}

/// Deterministically sample a pure pose for a single locomotion state at `(phase_rad, idle_time_secs)`.
///
/// Ideal for unit tests, studio animation keyframe captures, and deterministic pose previews.
pub fn sample_pose(
    profile: &PersonAnimProfile,
    state: AnimLocomotionState,
    phase_rad: f32,
    idle_time_secs: f32,
) -> PersonPose {
    let phase = sanitize_finite(phase_rad).rem_euclid(TAU);
    let idle_t = sanitize_finite(idle_time_secs);
    eval_state_pose(profile, state, phase, idle_t, 0.0, 0.0, 0.0, 0.0)
}

// ---------------------------------------------------------------------------
// Per-state biomechanical pose evaluators
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn eval_state_pose(
    profile: &PersonAnimProfile,
    state: AnimLocomotionState,
    phase_rad: f32,
    idle_time_secs: f32,
    seed_phase_rad: f32,
    look_yaw_rad: f32,
    look_pitch_rad: f32,
    look_weight: f32,
) -> PersonPose {
    match state {
        AnimLocomotionState::Idle => eval_idle_pose(
            profile,
            idle_time_secs,
            seed_phase_rad,
            look_yaw_rad,
            look_pitch_rad,
            look_weight,
        ),
        AnimLocomotionState::Walk => eval_walk_pose(
            profile,
            phase_rad,
            idle_time_secs,
            look_yaw_rad,
            look_pitch_rad,
            look_weight,
        ),
        AnimLocomotionState::Jog => eval_jog_pose(
            profile,
            phase_rad,
            look_yaw_rad,
            look_pitch_rad,
            look_weight,
        ),
        AnimLocomotionState::Panic => eval_panic_pose(profile, phase_rad, idle_time_secs),
        AnimLocomotionState::OrderMarch => {
            eval_order_march_pose(profile, phase_rad, look_yaw_rad, look_pitch_rad, look_weight)
        }
        AnimLocomotionState::OrderIdle => eval_order_idle_pose(
            profile,
            idle_time_secs,
            seed_phase_rad,
            look_yaw_rad,
            look_pitch_rad,
        ),
        AnimLocomotionState::CheerWave => {
            eval_cheer_wave_pose(profile, idle_time_secs, seed_phase_rad)
        }
        AnimLocomotionState::Clap => eval_clap_pose(profile, idle_time_secs, seed_phase_rad),
        AnimLocomotionState::Dance => eval_dance_pose(profile, idle_time_secs, seed_phase_rad),
        AnimLocomotionState::Lounge => eval_lounge_pose(profile, idle_time_secs, seed_phase_rad),
        AnimLocomotionState::PaperPlaneToss => {
            eval_paper_plane_toss_pose(profile, idle_time_secs, seed_phase_rad)
        }
        AnimLocomotionState::StoryAct(act) => {
            eval_story_act_pose(profile, act, idle_time_secs, seed_phase_rad)
        }
    }
}

/// Euler rotation angles `[pitch_x, yaw_y, roll_z]` in radians for clean bone accumulation.
#[derive(Debug, Clone, Copy, Default)]
struct BoneEuler {
    pitch_x: f32,
    yaw_y: f32,
    roll_z: f32,
}

impl BoneEuler {
    #[inline]
    fn add(&mut self, pitch_x: f32, yaw_y: f32, roll_z: f32) {
        self.pitch_x += pitch_x;
        self.yaw_y += yaw_y;
        self.roll_z += roll_z;
    }

    #[inline]
    fn to_quat(self) -> [f32; 4] {
        quat_from_euler_yxz(self.pitch_x, self.yaw_y, self.roll_z)
    }
}

/// Convert a 13-bone Euler accumulator and hips offset into a normalized [`PersonPose`].
#[inline]
fn finalize_euler_pose(
    hips_offset_m: [f32; 3],
    bones: &[BoneEuler; PERSON_BONE_COUNT],
) -> PersonPose {
    let mut pose = PersonPose {
        hips_offset_m,
        bone_rotations: [QUAT_IDENTITY; PERSON_BONE_COUNT],
    };
    for (dst, euler) in pose.bone_rotations.iter_mut().zip(bones.iter()) {
        *dst = euler.to_quat();
    }
    pose
}

/// Evaluate natural grounded idle: breathing, organic weight shift, curious gaze, and gesture.
fn eval_idle_pose(
    profile: &PersonAnimProfile,
    idle_time_secs: f32,
    seed_phase_rad: f32,
    look_yaw_rad: f32,
    look_pitch_rad: f32,
    look_weight: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let t = idle_time_secs;
    let h = profile.height_scale;
    let e = profile.energy;

    // 1. Soft chest breathing & rib-cage arm float.
    let breath = (t * BREATH_FREQ_RAD_PER_S * (0.90 + 0.12 * e) + seed_phase_rad).sin();
    b[PersonBone::Chest as usize].add(-0.024 * e * breath, 0.0, 0.0);
    b[PersonBone::Spine as usize].add(-0.010 * e * breath, 0.0, 0.0);
    b[PersonBone::UpperArmL as usize].add(0.0, 0.0, 0.026 * e * breath);
    b[PersonBone::UpperArmR as usize].add(0.0, 0.0, -0.026 * e * breath);

    // 2. Organic weight shift across hips with counter-balanced spine and micro knee softening.
    let sway = 0.70 * (t * 0.72 + seed_phase_rad).sin()
        + 0.30 * (t * 0.31 + seed_phase_rad * 1.7 + 1.1).sin();
    let twist = 0.65 * (t * 0.54 + seed_phase_rad * 0.6).sin() + 0.35 * (t * 0.27 + 2.0).sin();

    let mut hips_offset_m = [
        sway * 0.014 * h,
        0.0028 * h * breath - (sway * sway) * 0.0045 * h,
        0.003 * h * (t * 0.61 + seed_phase_rad).cos(),
    ];

    b[PersonBone::Hips as usize].add(0.010 * breath, 0.028 * twist, 0.032 * sway);
    b[PersonBone::Spine as usize].add(-0.006 * breath, -0.016 * twist, -0.022 * sway);
    b[PersonBone::Chest as usize].add(0.0, -0.010 * twist, -0.012 * sway);

    // Subtle grounded knee softening (unloaded leg softens slightly more; never hyperextends).
    let left_knee_soft = (0.045 + 0.042 * (-sway).max(0.0)).max(0.0);
    let right_knee_soft = (0.045 + 0.042 * sway.max(0.0)).max(0.0);
    b[PersonBone::ThighL as usize].add(-0.48 * left_knee_soft, 0.0, -0.018 * sway);
    b[PersonBone::ShinL as usize].add(left_knee_soft, 0.0, 0.0);
    b[PersonBone::ThighR as usize].add(-0.48 * right_knee_soft, 0.0, -0.018 * sway);
    b[PersonBone::ShinR as usize].add(right_knee_soft, 0.0, 0.0);

    // 3. Gentle idle arm drift scaled by ArmAnimMode.
    let arm_drift = (t * 0.85 + seed_phase_rad * 0.9).sin();
    apply_idle_arm_drift(&mut b, true, profile.left_arm, arm_drift, e);
    apply_idle_arm_drift(&mut b, false, profile.right_arm, -arm_drift, e);

    // 4. Multi-harmonic organic head look-around blended cleanly with player ferret look-at.
    let organic_yaw = (0.145 * (t * 0.68 + seed_phase_rad).sin()
        + 0.085 * (t * 1.19 + 0.8).sin()
        + 0.045 * (t * 0.34 + 2.1).sin())
        * e;
    let organic_pitch =
        (0.042 * (t * 0.53 + 0.4 + seed_phase_rad).sin() + 0.024 * (t * 0.97 + 1.7).sin()) * e;
    let organic_roll = 0.036 * (t * 0.47 + 1.3 + seed_phase_rad).sin() * e;

    let organic_scale = 1.0 - 0.80 * look_weight;
    // Keep VarsityJacketTeen's head aligned with his raised drinking straw during idle sipping.
    let (gesture_yaw_damp, gesture_pitch_damp, gesture_roll_damp) =
        if profile.idle_gesture == IdleGesture::SipSodaLeft {
            (0.15, 0.30, 0.15)
        } else {
            (1.0, 1.0, 1.0)
        };
    let total_yaw = (organic_yaw * organic_scale * gesture_yaw_damp + look_yaw_rad)
        .clamp(-LOOK_MAX_YAW_RAD, LOOK_MAX_YAW_RAD);
    let total_pitch = (organic_pitch * organic_scale * gesture_pitch_damp + look_pitch_rad)
        .clamp(-LOOK_MAX_PITCH_RAD, LOOK_MAX_PITCH_RAD);
    let total_roll = organic_roll * (1.0 - 0.50 * look_weight) * gesture_roll_damp;

    b[PersonBone::Neck as usize].add(
        total_pitch * NECK_LOOK_SHARE,
        total_yaw * NECK_LOOK_SHARE,
        total_roll * 0.35,
    );
    b[PersonBone::Head as usize].add(
        total_pitch * HEAD_LOOK_SHARE,
        total_yaw * HEAD_LOOK_SHARE,
        total_roll * 0.65,
    );

    // 5. Layer cheerful character-specific idle gesture.
    apply_idle_gesture(&mut b, &mut hips_offset_m, profile, t, seed_phase_rad);

    // Enforce knee flexion invariant after gestures (e.g., JogInPlace).
    clamp_knees_non_hyperextended(&mut b);

    finalize_euler_pose(hips_offset_m, &b)
}

fn apply_idle_arm_drift(
    b: &mut [BoneEuler; PERSON_BONE_COUNT],
    is_left: bool,
    mode: ArmAnimMode,
    wave: f32,
    energy: f32,
) {
    let (upper, fore) = arm_bones(is_left);
    let side = if is_left { 1.0 } else { -1.0 };
    match mode {
        ArmAnimMode::FreeSwing => {
            b[upper].add(0.040 * energy * wave, 0.0, side * 0.025 * wave);
            b[fore].add(-0.045 * energy * (0.5 + 0.5 * wave), 0.0, 0.0);
        }
        ArmAnimMode::PropCarry => {
            b[upper].add(0.015 * wave, 0.0, side * 0.010 * wave);
            b[fore].add(-0.018 * wave, 0.0, 0.0);
        }
        ArmAnimMode::SideCarry => {
            b[upper].add(0.022 * wave, 0.0, side * 0.014 * wave);
            b[fore].add(-0.016 * wave, 0.0, 0.0);
        }
        ArmAnimMode::ChestHug => {
            b[upper].add(0.008 * wave, 0.0, side * 0.008 * wave);
            b[fore].add(-0.010 * wave, 0.0, 0.0);
        }
        ArmAnimMode::Wave | ArmAnimMode::OverheadRaise => {
            b[upper].add(-0.018 * wave, 0.0, side * 0.018 * wave);
        }
    }
}

fn apply_idle_gesture(
    b: &mut [BoneEuler; PERSON_BONE_COUNT],
    hips_offset_m: &mut [f32; 3],
    profile: &PersonAnimProfile,
    t: f32,
    seed_phase_rad: f32,
) {
    let e = profile.energy;
    let h = profile.height_scale;

    match profile.idle_gesture {
        IdleGesture::None => {}
        IdleGesture::WaveLeft => {
            let wave = (t * 6.2 + seed_phase_rad).sin();
            let envelope = 0.65 + 0.35 * (t * 1.15 + seed_phase_rad).sin();
            b[PersonBone::UpperArmL as usize].add(-0.05 * envelope, 0.0, 0.075 * wave * envelope);
            b[PersonBone::ForearmL as usize].add(
                -0.06 * wave.abs() * envelope,
                0.0,
                0.28 * wave * envelope,
            );
            b[PersonBone::Chest as usize].add(0.0, -0.03 * envelope, -0.025 * wave * envelope);
        }
        IdleGesture::WaveRight => {
            let wave = (t * 6.6 + seed_phase_rad).sin();
            let envelope = 0.65 + 0.35 * (t * 1.2 + seed_phase_rad).sin();
            b[PersonBone::UpperArmR as usize].add(-0.05 * envelope, 0.0, -0.075 * wave * envelope);
            b[PersonBone::ForearmR as usize].add(
                -0.06 * wave.abs() * envelope,
                0.0,
                -0.28 * wave * envelope,
            );
            b[PersonBone::Chest as usize].add(0.0, 0.03 * envelope, 0.025 * wave * envelope);
        }
        IdleGesture::HeroFistPump => {
            let pulse = (0.5 + 0.5 * (t * 4.4 + seed_phase_rad).sin()).powf(1.8);
            b[PersonBone::UpperArmR as usize].add(-0.15 * pulse, 0.0, -0.10 * pulse);
            b[PersonBone::ForearmR as usize].add(-0.13 * pulse, 0.0, -0.05 * pulse);
            b[PersonBone::Chest as usize].add(-0.045 * pulse, 0.035 * pulse, 0.025 * pulse);
            b[PersonBone::Head as usize].add(-0.04 * pulse, 0.0, 0.0);
            hips_offset_m[1] += 0.008 * h * pulse;
        }
        IdleGesture::ThumbsUpLeft => {
            let bob = (0.5 + 0.5 * (t * 3.8 + seed_phase_rad).sin()).powf(1.6);
            b[PersonBone::UpperArmL as usize].add(-0.08 * bob, 0.0, 0.05 * bob);
            b[PersonBone::ForearmL as usize].add(-0.11 * bob, 0.0, 0.06 * bob);
            b[PersonBone::Head as usize].add(0.035 * bob, 0.0, -0.02 * bob);
        }
        IdleGesture::PeaceRight => {
            let tilt = (t * 3.6 + seed_phase_rad).sin();
            let bounce = (t * 7.2 + seed_phase_rad).sin();
            b[PersonBone::UpperArmR as usize].add(-0.04 * bounce, 0.0, -0.05 * tilt);
            b[PersonBone::ForearmR as usize].add(-0.05 * bounce, 0.0, -0.14 * tilt);
            b[PersonBone::Head as usize].add(0.0, 0.03 * tilt, 0.055 * tilt);
        }
        IdleGesture::TongsBobLeft => {
            // Double-click BBQ tongs bounce on a relaxed cadence.
            let click = (t * 5.8 + seed_phase_rad).sin().max(0.0).powf(2.0);
            let burst = 0.5 + 0.5 * (t * 1.45 + seed_phase_rad).sin();
            let amt = click * burst;
            b[PersonBone::UpperArmL as usize].add(-0.045 * amt, 0.0, 0.02 * amt);
            b[PersonBone::ForearmL as usize].add(-0.12 * amt, 0.03 * amt, 0.04 * amt);
        }
        IdleGesture::SpatulaBobLeft => {
            let flip = (t * 4.5 + seed_phase_rad).sin();
            let lift = (0.5 + 0.5 * flip).powf(1.5);
            b[PersonBone::UpperArmL as usize].add(-0.05 * lift, 0.0, 0.025 * lift);
            b[PersonBone::ForearmL as usize].add(-0.12 * lift, 0.08 * flip, 0.03 * flip);
            b[PersonBone::Chest as usize].add(0.0, -0.025 * flip, 0.0);
        }
        IdleGesture::SipSodaLeft => {
            // Subtle synchronized chin-meet-straw sip every ~4.5 seconds (zero stray yaw so the
            // drinking straw stays cleanly aligned with his OpenO mouth instead of his nose).
            let sip_gate = (0.5 + 0.5 * (t * 1.38 + seed_phase_rad).sin()).powf(4.0);
            b[PersonBone::UpperArmL as usize].add(-0.026 * sip_gate, 0.0, 0.012 * sip_gate);
            b[PersonBone::ForearmL as usize].add(-0.030 * sip_gate, 0.0, 0.014 * sip_gate);
            b[PersonBone::Head as usize].add(0.038 * sip_gate, 0.0, 0.0);
        }
        IdleGesture::PaperPlaneAimRight => {
            let aim = (t * 3.4 + seed_phase_rad).sin();
            b[PersonBone::UpperArmR as usize].add(-0.14 * aim, 0.0, -0.06 * aim.abs());
            b[PersonBone::ForearmR as usize].add(-0.09 * aim, 0.0, -0.04 * aim);
            b[PersonBone::Chest as usize].add(0.02 * aim, 0.06 * aim, 0.03 * aim);
            b[PersonBone::Head as usize].add(-0.03 * aim, -0.05 * aim, 0.0);
        }
        IdleGesture::StorytellerPalms => {
            let g_l = (t * 2.3 + seed_phase_rad).sin();
            let g_r = (t * 2.3 + seed_phase_rad + 0.95).sin();
            b[PersonBone::UpperArmL as usize].add(-0.05 * g_l, 0.0, 0.04 * g_l);
            b[PersonBone::ForearmL as usize].add(-0.10 * g_l, 0.07 * g_l, 0.05 * g_l);
            b[PersonBone::UpperArmR as usize].add(-0.05 * g_r, 0.0, -0.04 * g_r);
            b[PersonBone::ForearmR as usize].add(-0.10 * g_r, -0.07 * g_r, -0.05 * g_r);
            b[PersonBone::Head as usize].add(0.04 * (t * 2.3 + seed_phase_rad).cos(), 0.0, 0.0);
        }
        IdleGesture::CradleChest => {
            let rock = (t * 2.1 + seed_phase_rad).sin();
            b[PersonBone::Spine as usize].add(0.0, 0.035 * rock, 0.048 * rock);
            b[PersonBone::Chest as usize].add(0.015 * rock.abs(), 0.03 * rock, 0.03 * rock);
            b[PersonBone::UpperArmL as usize].add(-0.025 * rock, 0.0, -0.015 * rock.abs());
            b[PersonBone::UpperArmR as usize].add(0.025 * rock, 0.0, 0.015 * rock.abs());
            b[PersonBone::Head as usize].add(0.02, 0.0, -0.045 * rock);
        }
        IdleGesture::JogInPlace => {
            let phase = (t * 7.8 + seed_phase_rad).rem_euclid(TAU);
            let bounce = (2.0 * phase).cos().abs();
            hips_offset_m[1] += 0.018 * h * bounce;
            let l_lift = (0.5 + 0.5 * phase.sin()).powf(1.8);
            let r_lift = (0.5 - 0.5 * phase.sin()).powf(1.8);
            b[PersonBone::ThighL as usize].add(-0.20 * l_lift, 0.0, 0.0);
            b[PersonBone::ShinL as usize].add(0.32 * l_lift, 0.0, 0.0);
            b[PersonBone::ThighR as usize].add(-0.20 * r_lift, 0.0, 0.0);
            b[PersonBone::ShinR as usize].add(0.32 * r_lift, 0.0, 0.0);
            let arm_s = phase.sin();
            b[PersonBone::UpperArmL as usize].add(0.24 * e * arm_s, 0.0, 0.03);
            b[PersonBone::ForearmL as usize].add(-0.26 - 0.10 * (-arm_s).max(0.0), 0.0, 0.0);
            b[PersonBone::UpperArmR as usize].add(-0.24 * e * arm_s, 0.0, -0.03);
            b[PersonBone::ForearmR as usize].add(-0.26 - 0.10 * arm_s.max(0.0), 0.0, 0.0);
            b[PersonBone::Chest as usize].add(0.055, 0.06 * arm_s, 0.0);
        }
    }
}

/// Biomechanical parameter bundle for each [`GaitStyle`].
#[derive(Debug, Clone, Copy)]
struct WalkGaitParams {
    thigh_amp_rad: f32,
    knee_swing_peak_rad: f32,
    knee_stance_cushion_rad: f32,
    bounce_m: f32,
    hip_sway_m: f32,
    hip_roll_rad: f32,
    pelvis_yaw_rad: f32,
    torso_twist_rad: f32,
    forward_lean_rad: f32,
    arm_swing_rad: f32,
    thigh_abduct_rad: f32,
}

const fn walk_gait_params(gait: GaitStyle) -> WalkGaitParams {
    match gait {
        GaitStyle::CasualWalk => WalkGaitParams {
            thigh_amp_rad: 0.48,
            knee_swing_peak_rad: 0.90,
            knee_stance_cushion_rad: 0.12,
            bounce_m: 0.024,
            hip_sway_m: 0.018,
            hip_roll_rad: 0.055,
            pelvis_yaw_rad: 0.075,
            torso_twist_rad: 0.090,
            forward_lean_rad: 0.048,
            arm_swing_rad: 0.38,
            thigh_abduct_rad: 0.0,
        },
        GaitStyle::BriskWalk => WalkGaitParams {
            thigh_amp_rad: 0.56,
            knee_swing_peak_rad: 0.98,
            knee_stance_cushion_rad: 0.14,
            bounce_m: 0.028,
            hip_sway_m: 0.016,
            hip_roll_rad: 0.060,
            pelvis_yaw_rad: 0.090,
            torso_twist_rad: 0.110,
            forward_lean_rad: 0.078,
            arm_swing_rad: 0.48,
            thigh_abduct_rad: 0.0,
        },
        GaitStyle::AthleticJog => WalkGaitParams {
            thigh_amp_rad: 0.60,
            knee_swing_peak_rad: 1.06,
            knee_stance_cushion_rad: 0.16,
            bounce_m: 0.034,
            hip_sway_m: 0.014,
            hip_roll_rad: 0.065,
            pelvis_yaw_rad: 0.095,
            torso_twist_rad: 0.120,
            forward_lean_rad: 0.095,
            arm_swing_rad: 0.54,
            thigh_abduct_rad: 0.0,
        },
        GaitStyle::ElderStroll => WalkGaitParams {
            thigh_amp_rad: 0.38,
            knee_swing_peak_rad: 0.74,
            knee_stance_cushion_rad: 0.10,
            bounce_m: 0.015,
            hip_sway_m: 0.020,
            hip_roll_rad: 0.050,
            pelvis_yaw_rad: 0.055,
            torso_twist_rad: 0.065,
            forward_lean_rad: 0.072,
            arm_swing_rad: 0.26,
            thigh_abduct_rad: 0.015,
        },
        GaitStyle::KidSkipBounce => WalkGaitParams {
            thigh_amp_rad: 0.54,
            knee_swing_peak_rad: 1.04,
            knee_stance_cushion_rad: 0.14,
            bounce_m: 0.036,
            hip_sway_m: 0.022,
            hip_roll_rad: 0.075,
            pelvis_yaw_rad: 0.095,
            torso_twist_rad: 0.115,
            forward_lean_rad: 0.058,
            arm_swing_rad: 0.48,
            thigh_abduct_rad: 0.012,
        },
        GaitStyle::ToddlerWaddle => WalkGaitParams {
            thigh_amp_rad: 0.40,
            knee_swing_peak_rad: 0.82,
            knee_stance_cushion_rad: 0.12,
            bounce_m: 0.026,
            hip_sway_m: 0.032,
            hip_roll_rad: 0.118,
            pelvis_yaw_rad: 0.085,
            torso_twist_rad: 0.100,
            forward_lean_rad: 0.068,
            arm_swing_rad: 0.34,
            thigh_abduct_rad: 0.065,
        },
    }
}

/// Evaluate natural speed-locked walking with asymmetric knee flexion and arm mode handling.
fn eval_walk_pose(
    profile: &PersonAnimProfile,
    phase_rad: f32,
    idle_time_secs: f32,
    look_yaw_rad: f32,
    look_pitch_rad: f32,
    look_weight: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let p = walk_gait_params(profile.gait);
    let h = profile.height_scale;
    let sin_p = phase_rad.sin();
    let cos_p = phase_rad.cos();
    let cos_2p = (2.0 * phase_rad).cos();

    // Inverted-pendulum vertical bounce (highest at mid-stance phi=0, pi) + lateral weight shift.
    let hips_offset_m = [
        -p.hip_sway_m * h * cos_p,
        p.bounce_m * h * (0.5 + 0.5 * cos_2p) - 0.008 * h,
        0.006 * h * cos_2p,
    ];

    // Pelvis yaw/roll counter-balanced by spine + chest counter-twist and forward walk lean.
    let hips_yaw = -p.pelvis_yaw_rad * sin_p;
    let hips_roll = -p.hip_roll_rad * cos_p;
    b[PersonBone::Hips as usize].add(0.022 * cos_2p, hips_yaw, hips_roll);

    b[PersonBone::Spine as usize].add(
        p.forward_lean_rad * 0.55 - 0.014 * cos_2p,
        (p.pelvis_yaw_rad + p.torso_twist_rad) * 0.52 * sin_p,
        -hips_roll * 0.55,
    );
    b[PersonBone::Chest as usize].add(
        p.forward_lean_rad * 0.45 - 0.010 * cos_2p,
        (p.pelvis_yaw_rad + p.torso_twist_rad) * 0.48 * sin_p,
        -hips_roll * 0.30,
    );

    // Opposite-phase legs with asymmetric swing-phase knee flexion (never hyperextending).
    apply_leg_cycle(
        &mut b,
        true,
        phase_rad,
        p.thigh_amp_rad,
        p.knee_swing_peak_rad,
        p.knee_stance_cushion_rad,
        p.thigh_abduct_rad,
    );
    apply_leg_cycle(
        &mut b,
        false,
        phase_rad + PI,
        p.thigh_amp_rad,
        p.knee_swing_peak_rad,
        p.knee_stance_cushion_rad,
        p.thigh_abduct_rad,
    );

    // Opposite-phase arm swing respecting each character's prop/wave/hug mode.
    apply_walk_arm(
        &mut b,
        true,
        profile.left_arm,
        phase_rad,
        p.arm_swing_rad,
        idle_time_secs,
    );
    apply_walk_arm(
        &mut b,
        false,
        profile.right_arm,
        phase_rad + PI,
        p.arm_swing_rad,
        idle_time_secs,
    );

    // Stabilize head against torso twist and blend smoothly with look-at.
    let stab_yaw = -p.torso_twist_rad * 0.45 * sin_p;
    let stab_pitch = -p.forward_lean_rad * 0.45 + 0.018 * cos_2p;
    let total_yaw = (stab_yaw * (1.0 - 0.65 * look_weight) + look_yaw_rad)
        .clamp(-LOOK_MAX_YAW_RAD, LOOK_MAX_YAW_RAD);
    let total_pitch = (stab_pitch + look_pitch_rad).clamp(-LOOK_MAX_PITCH_RAD, LOOK_MAX_PITCH_RAD);
    let stab_roll = -hips_roll * 0.15;

    b[PersonBone::Neck as usize].add(
        total_pitch * NECK_LOOK_SHARE,
        total_yaw * NECK_LOOK_SHARE,
        stab_roll * 0.4,
    );
    b[PersonBone::Head as usize].add(
        total_pitch * HEAD_LOOK_SHARE,
        total_yaw * HEAD_LOOK_SHARE,
        stab_roll * 0.6,
    );

    finalize_euler_pose(hips_offset_m, &b)
}

fn apply_walk_arm(
    b: &mut [BoneEuler; PERSON_BONE_COUNT],
    is_left: bool,
    mode: ArmAnimMode,
    same_side_leg_phase_rad: f32,
    swing_amp_rad: f32,
    idle_time_secs: f32,
) {
    let (upper, fore) = arm_bones(is_left);
    let side = if is_left { 1.0 } else { -1.0 };
    // When same-side leg swings forward (`sin > 0`), arm swings backward (`+X` pitch > 0).
    let swing = same_side_leg_phase_rad.sin();
    let forward_factor = (-swing).max(0.0);
    let step_bob = (2.0 * same_side_leg_phase_rad).cos();

    match mode {
        ArmAnimMode::FreeSwing => {
            b[upper].add(
                swing_amp_rad * swing,
                -0.05 * side * forward_factor,
                side * 0.045,
            );
            b[fore].add(-0.22 - 0.22 * forward_factor, 0.0, 0.0);
        }
        ArmAnimMode::PropCarry => {
            // Soft damped bob so front-held coffee cups/donuts/tongs/spatulas stay steady.
            b[upper].add(0.20 * swing_amp_rad * swing, 0.0, side * 0.025);
            b[fore].add(-0.050 * step_bob - 0.035, 0.0, 0.0);
        }
        ArmAnimMode::SideCarry => {
            // Natural weighted pendulum swing for hanging briefcases, baskets, watering cans, totes.
            b[upper].add(0.44 * swing_amp_rad * swing, 0.0, side * 0.042);
            b[fore].add(-0.06 * step_bob - 0.045 * forward_factor, 0.0, 0.0);
        }
        ArmAnimMode::ChestHug => {
            // Minimal torso-coupled settle so hugged books/teddy bear never clip chest.
            b[upper].add(0.10 * swing_amp_rad * swing, 0.0, side * 0.012);
            b[fore].add(-0.035 * step_bob, 0.0, 0.0);
        }
        ArmAnimMode::Wave => {
            let wave = (idle_time_secs * 5.8).sin();
            b[upper].add(
                0.16 * swing_amp_rad * swing - 0.04,
                0.0,
                side * (0.05 * wave),
            );
            b[fore].add(-0.04 * step_bob, 0.0, side * 0.17 * wave);
        }
        ArmAnimMode::OverheadRaise => {
            b[upper].add(
                0.20 * swing_amp_rad * swing - 0.04,
                0.0,
                side * 0.04 * step_bob,
            );
            b[fore].add(-0.07 * step_bob, 0.0, 0.0);
        }
    }
}

/// Evaluate energetic athletic jog: ~12° forward lean, deep knee lift, flight bounce, flexed pump.
fn eval_jog_pose(
    profile: &PersonAnimProfile,
    phase_rad: f32,
    look_yaw_rad: f32,
    look_pitch_rad: f32,
    look_weight: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let h = profile.height_scale;
    let sin_p = phase_rad.sin();
    let cos_p = phase_rad.cos();
    let cos_2p = (2.0 * phase_rad - 0.35).cos();

    // Energetic ballistic flight bounce + tighter lateral sway.
    let hips_offset_m = [
        -0.014 * h * cos_p,
        0.046 * h * (0.5 + 0.5 * cos_2p) - 0.016 * h,
        0.012 * h * cos_2p,
    ];

    let hips_yaw = -0.11 * sin_p;
    let hips_roll = -0.070 * cos_p;
    b[PersonBone::Hips as usize].add(0.045 + 0.025 * cos_2p, hips_yaw, hips_roll);
    b[PersonBone::Spine as usize].add(0.105 - 0.018 * cos_2p, 0.145 * sin_p, -hips_roll * 0.55);
    b[PersonBone::Chest as usize].add(0.105 - 0.015 * cos_2p, 0.140 * sin_p, -hips_roll * 0.30);

    // Bigger thigh sweep (~41°) and deeper swing knee lift (~72°).
    apply_leg_cycle(&mut b, true, phase_rad, 0.72, 1.26, 0.24, 0.01);
    apply_leg_cycle(&mut b, false, phase_rad + PI, 0.72, 1.26, 0.24, 0.01);

    // Athletic flexed-elbow arm pump (braced bob for prop/hug arms).
    apply_jog_arm(&mut b, true, profile.left_arm, phase_rad);
    apply_jog_arm(&mut b, false, profile.right_arm, phase_rad + PI);

    // Forward-focused stabilized gaze with look-at blend.
    let stab_yaw = -0.13 * sin_p * (1.0 - 0.65 * look_weight) + look_yaw_rad;
    let stab_pitch = -0.13 + 0.022 * cos_2p + look_pitch_rad;
    let total_yaw = stab_yaw.clamp(-LOOK_MAX_YAW_RAD, LOOK_MAX_YAW_RAD);
    let total_pitch = stab_pitch.clamp(-LOOK_MAX_PITCH_RAD, LOOK_MAX_PITCH_RAD);

    b[PersonBone::Neck as usize].add(
        total_pitch * NECK_LOOK_SHARE,
        total_yaw * NECK_LOOK_SHARE,
        0.0,
    );
    b[PersonBone::Head as usize].add(
        total_pitch * HEAD_LOOK_SHARE,
        total_yaw * HEAD_LOOK_SHARE,
        -hips_roll * 0.15,
    );

    finalize_euler_pose(hips_offset_m, &b)
}

fn apply_jog_arm(
    b: &mut [BoneEuler; PERSON_BONE_COUNT],
    is_left: bool,
    mode: ArmAnimMode,
    same_side_leg_phase_rad: f32,
) {
    let (upper, fore) = arm_bones(is_left);
    let side = if is_left { 1.0 } else { -1.0 };
    let swing = same_side_leg_phase_rad.sin();
    let forward_factor = (-swing).max(0.0);
    let step_bob = (2.0 * same_side_leg_phase_rad).cos();

    match mode {
        ArmAnimMode::FreeSwing => {
            b[upper].add(0.72 * swing, -0.09 * side * forward_factor, side * 0.085);
            b[fore].add(-0.68 - 0.28 * forward_factor, 0.0, 0.0);
        }
        ArmAnimMode::PropCarry => {
            b[upper].add(0.26 * swing - 0.08, 0.0, side * 0.05);
            b[fore].add(-0.16 - 0.08 * step_bob, 0.0, 0.0);
        }
        ArmAnimMode::SideCarry => {
            b[upper].add(0.42 * swing - 0.06, 0.0, side * 0.065);
            b[fore].add(-0.14 - 0.08 * step_bob, 0.0, 0.0);
        }
        ArmAnimMode::ChestHug => {
            b[upper].add(0.14 * swing - 0.04, 0.0, side * 0.02);
            b[fore].add(-0.08 - 0.05 * step_bob, 0.0, 0.0);
        }
        ArmAnimMode::Wave | ArmAnimMode::OverheadRaise => {
            b[upper].add(0.32 * swing - 0.08, 0.0, side * 0.08 * step_bob);
            b[fore].add(-0.16 - 0.10 * step_bob, 0.0, side * 0.06 * swing);
        }
    }
}

/// Evaluate crisp unison Megalopolis `OrderMarch`: `0.02 rad` lean, zero hip sway/roll, and
/// suppressed `seed_phase_rad` desync.
fn eval_order_march_pose(
    profile: &PersonAnimProfile,
    phase_rad: f32,
    look_yaw_rad: f32,
    look_pitch_rad: f32,
    look_weight: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let h = profile.height_scale;
    let cos_2p = (2.0 * phase_rad).cos();

    // Strictly zero lateral hip sway and zero hip roll.
    let hips_offset_m = [0.0, 0.012 * h * (0.5 + 0.5 * cos_2p), 0.0];
    b[PersonBone::Hips as usize].add(0.0, 0.0, 0.0);
    b[PersonBone::Spine as usize].add(ORDER_MARCH_LEAN_RAD * 0.5, 0.0, 0.0);
    b[PersonBone::Chest as usize].add(ORDER_MARCH_LEAN_RAD * 0.5, 0.0, 0.0);

    apply_leg_cycle(&mut b, true, phase_rad, 0.44, 0.80, 0.08, 0.0);
    apply_leg_cycle(&mut b, false, phase_rad + PI, 0.44, 0.80, 0.08, 0.0);

    // Rigid synchronized arm swing.
    let swing = phase_rad.sin();
    b[PersonBone::UpperArmL as usize].add(0.32 * swing, 0.0, 0.03);
    b[PersonBone::ForearmL as usize].add(-0.18, 0.0, 0.0);
    b[PersonBone::UpperArmR as usize].add(-0.32 * swing, 0.0, -0.03);
    b[PersonBone::ForearmR as usize].add(-0.18, 0.0, 0.0);

    let damped_yaw = (look_yaw_rad * 0.25 * look_weight).clamp(-0.20, 0.20);
    let damped_pitch = (look_pitch_rad * 0.25 * look_weight).clamp(-0.12, 0.12);
    b[PersonBone::Neck as usize].add(damped_pitch * NECK_LOOK_SHARE, damped_yaw * NECK_LOOK_SHARE, 0.0);
    b[PersonBone::Head as usize].add(damped_pitch * HEAD_LOOK_SHARE, damped_yaw * HEAD_LOOK_SHARE, 0.0);

    clamp_knees_non_hyperextended(&mut b);
    finalize_euler_pose(hips_offset_m, &b)
}

/// Evaluate disciplined `OrderIdle` (watch-check / clipboard tick / hushed posture).
fn eval_order_idle_pose(
    profile: &PersonAnimProfile,
    idle_time_secs: f32,
    seed_phase_rad: f32,
    look_yaw_rad: f32,
    look_pitch_rad: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let t = idle_time_secs;
    let tick = (t * 2.2 + seed_phase_rad).sin().max(0.0).powf(4.0);
    let breath = (t * 1.4 + seed_phase_rad).sin();

    b[PersonBone::Spine as usize].add(0.02 + 0.008 * breath, 0.0, 0.0);
    b[PersonBone::Chest as usize].add(0.015 + 0.01 * breath, 0.0, 0.0);
    // Watch-check / clipboard tap rhythm.
    b[PersonBone::UpperArmL as usize].add(-0.42 - 0.12 * tick, 0.16, 0.08);
    b[PersonBone::ForearmL as usize].add(-0.78 - 0.18 * tick, 0.0, -0.18);
    b[PersonBone::UpperArmR as usize].add(-0.16, 0.0, -0.05);
    b[PersonBone::ForearmR as usize].add(-0.34 - 0.14 * tick, 0.0, 0.0);

    let yaw = (look_yaw_rad * 0.4).clamp(-0.35, 0.35);
    let pitch = (0.14 * tick + look_pitch_rad * 0.35).clamp(-0.20, 0.30);
    b[PersonBone::Neck as usize].add(pitch * NECK_LOOK_SHARE, yaw * NECK_LOOK_SHARE, 0.0);
    b[PersonBone::Head as usize].add(pitch * HEAD_LOOK_SHARE, yaw * HEAD_LOOK_SHARE, 0.0);

    b[PersonBone::ShinL as usize].add(0.02, 0.0, 0.0);
    b[PersonBone::ShinR as usize].add(0.02, 0.0, 0.0);
    clamp_knees_non_hyperextended(&mut b);
    finalize_euler_pose([0.0, 0.002 * profile.height_scale * breath, 0.0], &b)
}

/// Evaluate joyful overhead cheering wave (`Madness` / `Celebration`).
fn eval_cheer_wave_pose(
    profile: &PersonAnimProfile,
    idle_time_secs: f32,
    seed_phase_rad: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let t = idle_time_secs + seed_phase_rad * 0.3;
    let bounce = (t * 6.4).sin().abs();
    let wave = (t * 7.8).sin();

    let hips_offset_m = [0.0, 0.032 * profile.height_scale * bounce, 0.0];
    b[PersonBone::Spine as usize].add(-0.05 * bounce, 0.0, 0.05 * wave);
    b[PersonBone::Chest as usize].add(-0.08, 0.06 * wave, 0.04 * wave);
    b[PersonBone::UpperArmL as usize].add(-2.35, 0.0, 0.25 + 0.24 * wave);
    b[PersonBone::ForearmL as usize].add(-0.22, 0.0, 0.22 * wave);
    b[PersonBone::UpperArmR as usize].add(-2.25, 0.0, -0.25 + 0.24 * wave);
    b[PersonBone::ForearmR as usize].add(-0.22, 0.0, -0.22 * wave);
    b[PersonBone::Head as usize].add(-0.14 - 0.05 * bounce, 0.08 * wave, 0.06 * wave);
    b[PersonBone::ShinL as usize].add(0.08 + 0.14 * (1.0 - bounce), 0.0, 0.0);
    b[PersonBone::ShinR as usize].add(0.08 + 0.14 * (1.0 - bounce), 0.0, 0.0);

    clamp_knees_non_hyperextended(&mut b);
    finalize_euler_pose(hips_offset_m, &b)
}

/// Evaluate rhythmic clapping at [`CLAP_FREQ_HZ`] (`3.4 Hz`).
fn eval_clap_pose(
    profile: &PersonAnimProfile,
    idle_time_secs: f32,
    seed_phase_rad: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let clap_phase = (idle_time_secs * TAU * CLAP_FREQ_HZ) + seed_phase_rad * 0.2;
    let clap = 0.5 + 0.5 * clap_phase.sin();
    let bounce = (clap_phase * 0.5).cos().abs();

    let hips_offset_m = [0.0, 0.018 * profile.height_scale * bounce, 0.0];
    b[PersonBone::Spine as usize].add(0.02, 0.0, 0.0);
    b[PersonBone::Chest as usize].add(-0.04 * clap, 0.0, 0.0);
    b[PersonBone::UpperArmL as usize].add(-0.88, -0.25 * clap, 0.22 - 0.26 * clap);
    b[PersonBone::ForearmL as usize].add(-0.76, -0.45 * clap, -0.18 * clap);
    b[PersonBone::UpperArmR as usize].add(-0.88, 0.25 * clap, -0.22 + 0.26 * clap);
    b[PersonBone::ForearmR as usize].add(-0.76, 0.45 * clap, 0.18 * clap);
    b[PersonBone::Head as usize].add(0.04 * clap - 0.03, 0.0, 0.04 * (clap_phase * 0.5).sin());
    b[PersonBone::ShinL as usize].add(0.06 * bounce, 0.0, 0.0);
    b[PersonBone::ShinR as usize].add(0.06 * bounce, 0.0, 0.0);

    clamp_knees_non_hyperextended(&mut b);
    finalize_euler_pose(hips_offset_m, &b)
}

/// Evaluate joyful hip-sway groove dance.
fn eval_dance_pose(
    profile: &PersonAnimProfile,
    idle_time_secs: f32,
    seed_phase_rad: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let p = idle_time_secs * 5.2 + seed_phase_rad;
    let sway = p.sin();
    let bob = (2.0 * p).cos().abs();
    let h = profile.height_scale;

    let hips_offset_m = [0.042 * h * sway, 0.032 * h * bob, 0.0];
    b[PersonBone::Hips as usize].add(0.04 * bob, 0.20 * sway, -0.14 * sway);
    b[PersonBone::Spine as usize].add(-0.04 * bob, -0.22 * sway, 0.12 * sway);
    b[PersonBone::Chest as usize].add(-0.05, -0.16 * sway, 0.10 * sway);
    b[PersonBone::UpperArmL as usize].add(-1.10 + 0.45 * sway, 0.0, 0.42 + 0.18 * bob);
    b[PersonBone::ForearmL as usize].add(-0.45, 0.0, 0.28 * sway);
    b[PersonBone::UpperArmR as usize].add(-1.10 - 0.45 * sway, 0.0, -0.42 - 0.18 * bob);
    b[PersonBone::ForearmR as usize].add(-0.45, 0.0, 0.28 * sway);
    b[PersonBone::ThighL as usize].add(-0.18 * bob, 0.0, -0.05 * sway);
    b[PersonBone::ShinL as usize].add(0.28 * bob, 0.0, 0.0);
    b[PersonBone::ThighR as usize].add(-0.18 * bob, 0.0, -0.05 * sway);
    b[PersonBone::ShinR as usize].add(0.28 * bob, 0.0, 0.0);
    b[PersonBone::Head as usize].add(-0.06 * bob, 0.12 * sway, -0.10 * sway);

    clamp_knees_non_hyperextended(&mut b);
    finalize_euler_pose(hips_offset_m, &b)
}

/// Evaluate relaxed laid-back lounge posture.
fn eval_lounge_pose(
    profile: &PersonAnimProfile,
    idle_time_secs: f32,
    seed_phase_rad: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let breath = (idle_time_secs * 1.2 + seed_phase_rad).sin();
    let sway = (idle_time_secs * 0.55 + seed_phase_rad).sin();

    let hips_offset_m = [0.014 * profile.height_scale * sway, -0.018 * profile.height_scale, 0.0];
    b[PersonBone::Hips as usize].add(-0.10, 0.08 * sway, 0.06 * sway);
    b[PersonBone::Spine as usize].add(-0.12 - 0.02 * breath, 0.0, -0.04 * sway);
    b[PersonBone::Chest as usize].add(-0.08 - 0.02 * breath, 0.0, 0.0);
    b[PersonBone::UpperArmL as usize].add(-0.18, 0.0, 0.24);
    b[PersonBone::ForearmL as usize].add(-0.46, 0.0, 0.0);
    b[PersonBone::UpperArmR as usize].add(-0.18, 0.0, -0.24);
    b[PersonBone::ForearmR as usize].add(-0.46, 0.0, 0.0);
    b[PersonBone::ThighL as usize].add(-0.18, 0.0, 0.05);
    b[PersonBone::ShinL as usize].add(0.22, 0.0, 0.0);
    b[PersonBone::ThighR as usize].add(-0.14, 0.0, -0.05);
    b[PersonBone::ShinR as usize].add(0.18, 0.0, 0.0);
    b[PersonBone::Head as usize].add(0.12, 0.14 * sway, 0.08 * sway);

    clamp_knees_non_hyperextended(&mut b);
    finalize_euler_pose(hips_offset_m, &b)
}

/// Evaluate cheerful wind-up and release toss for paper airplanes.
fn eval_paper_plane_toss_pose(
    profile: &PersonAnimProfile,
    idle_time_secs: f32,
    seed_phase_rad: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let cycle = (idle_time_secs * 1.1 + seed_phase_rad * 0.25).rem_euclid(1.0);
    // 0..0.55 wind back, 0.55..0.75 crisp throw forward, 0.75..1.0 follow-through.
    let throw_t = if cycle < 0.55 {
        -(cycle / 0.55)
    } else if cycle < 0.75 {
        -1.0 + 2.0 * ((cycle - 0.55) / 0.20)
    } else {
        1.0 - ((cycle - 0.75) / 0.25)
    };

    let hips_offset_m = [0.0, 0.014 * profile.height_scale * throw_t.max(0.0), 0.0];
    b[PersonBone::Spine as usize].add(0.12 * throw_t, 0.28 * throw_t, 0.0);
    b[PersonBone::Chest as usize].add(0.10 * throw_t, 0.26 * throw_t, 0.0);
    b[PersonBone::UpperArmR as usize].add(-1.45 - 0.55 * throw_t, -0.22 * throw_t, -0.28);
    b[PersonBone::ForearmR as usize].add(-0.35 + 0.25 * throw_t, 0.0, 0.0);
    b[PersonBone::UpperArmL as usize].add(-0.22 * throw_t, 0.0, 0.22);
    b[PersonBone::Head as usize].add(-0.18 * throw_t.max(0.0), -0.18 * throw_t, 0.0);
    b[PersonBone::ThighL as usize].add(-0.14, 0.0, 0.0);
    b[PersonBone::ShinL as usize].add(0.18, 0.0, 0.0);
    b[PersonBone::ShinR as usize].add(0.10, 0.0, 0.0);

    clamp_knees_non_hyperextended(&mut b);
    finalize_euler_pose(hips_offset_m, &b)
}

/// Evaluate signature acting beats for the 5 named story locals.
fn eval_story_act_pose(
    profile: &PersonAnimProfile,
    act: StoryActKind,
    idle_time_secs: f32,
    seed_phase_rad: f32,
) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let t = idle_time_secs;
    let h = profile.height_scale;
    let mut hips_offset_m = [0.0, 0.0, 0.0];

    match act {
        StoryActKind::FoghornPull => {
            let pull = 0.5 + 0.5 * (t * 2.4).sin();
            b[PersonBone::Spine as usize].add(0.14 * pull, 0.0, 0.0);
            b[PersonBone::UpperArmR as usize].add(-1.65 + 0.85 * pull, 0.0, -0.15);
            b[PersonBone::ForearmR as usize].add(-0.45 - 0.35 * pull, 0.0, 0.0);
            b[PersonBone::Head as usize].add(-0.18 + 0.14 * pull, 0.0, 0.0);
        }
        StoryActKind::ClipboardDrop => {
            let gasp = (t * 5.0).sin().abs() * 0.2;
            b[PersonBone::Spine as usize].add(-0.08, 0.0, 0.0);
            b[PersonBone::UpperArmL as usize].add(-0.85, 0.0, 0.52 + gasp);
            b[PersonBone::UpperArmR as usize].add(-0.85, 0.0, -0.52 - gasp);
            b[PersonBone::Head as usize].add(0.24, 0.0, 0.0);
        }
        StoryActKind::FetchToss => {
            let toss = (t * 1.9).sin();
            b[PersonBone::Spine as usize].add(0.12 * toss, 0.24 * toss, 0.0);
            b[PersonBone::UpperArmR as usize].add(-1.25 - 0.65 * toss, 0.0, -0.18);
            b[PersonBone::ForearmR as usize].add(-0.32 + 0.20 * toss, 0.0, 0.0);
            b[PersonBone::Head as usize].add(-0.10, -0.15 * toss, 0.0);
        }
        StoryActKind::ProtractorSweat => {
            let wipe = (t * 5.2).sin();
            b[PersonBone::Spine as usize].add(0.06, 0.0, 0.05 * wipe);
            b[PersonBone::UpperArmR as usize].add(-1.35, -0.25, -0.20 + 0.24 * wipe);
            b[PersonBone::ForearmR as usize].add(-0.92, 0.0, 0.30 * wipe);
            b[PersonBone::UpperArmL as usize].add(-0.48, 0.12, 0.10);
            b[PersonBone::Head as usize].add(0.12, 0.10 * wipe, 0.06 * wipe);
        }
        StoryActKind::SheepishGrin => {
            let rub = (t * 3.0).sin();
            hips_offset_m[1] = -0.015 * h;
            b[PersonBone::Spine as usize].add(0.08, 0.0, 0.04 * rub);
            b[PersonBone::UpperArmL as usize].add(-1.10, 0.15, 0.28 + 0.12 * rub);
            b[PersonBone::ForearmL as usize].add(-0.88, 0.0, -0.16);
            b[PersonBone::Head as usize].add(0.14, -0.16, 0.12);
        }
        StoryActKind::SkateOllieWhoop => {
            let pop = (t * 3.6).sin().max(0.0);
            hips_offset_m[1] = 0.095 * h * pop;
            b[PersonBone::Spine as usize].add(-0.14 * pop, 0.0, 0.10 * pop);
            b[PersonBone::UpperArmL as usize].add(-1.85 * pop - 0.3, 0.0, 0.45);
            b[PersonBone::UpperArmR as usize].add(-1.85 * pop - 0.3, 0.0, -0.45);
            b[PersonBone::ThighL as usize].add(-0.45 * pop, 0.0, 0.0);
            b[PersonBone::ShinL as usize].add(0.65 * pop, 0.0, 0.0);
            b[PersonBone::ThighR as usize].add(-0.35 * pop, 0.0, 0.0);
            b[PersonBone::ShinR as usize].add(0.55 * pop, 0.0, 0.0);
        }
        StoryActKind::WhiteGlovePose => {
            let tilt = (t * 1.4 + seed_phase_rad).sin();
            b[PersonBone::Spine as usize].add(-0.04, 0.06 * tilt, 0.0);
            b[PersonBone::UpperArmL as usize].add(-0.72, 0.18, 0.36);
            b[PersonBone::ForearmL as usize].add(-0.68, 0.0, 0.18 * tilt);
            b[PersonBone::UpperArmR as usize].add(-0.72, -0.18, -0.36);
            b[PersonBone::ForearmR as usize].add(-0.68, 0.0, -0.18 * tilt);
            b[PersonBone::Head as usize].add(-0.08, 0.12 * tilt, 0.10 * tilt);
        }
        StoryActKind::CrayonSlipAndLaugh => {
            let laugh = (t * 8.2).sin();
            hips_offset_m[1] = 0.025 * h * laugh.abs();
            b[PersonBone::Spine as usize].add(-0.18 + 0.08 * laugh, 0.0, 0.06 * laugh);
            b[PersonBone::Chest as usize].add(-0.14 + 0.06 * laugh, 0.0, 0.0);
            b[PersonBone::UpperArmL as usize].add(-0.55, 0.18, 0.25);
            b[PersonBone::UpperArmR as usize].add(-0.55, -0.18, -0.25);
            b[PersonBone::ThighL as usize].add(-0.42 * (0.5 + 0.5 * laugh), 0.0, 0.0);
            b[PersonBone::ShinL as usize].add(0.32, 0.0, 0.0);
            b[PersonBone::Head as usize].add(-0.22 + 0.10 * laugh, 0.0, 0.10 * laugh);
        }
        StoryActKind::CardiganBackStep => {
            let tremble = (t * 11.0).sin();
            hips_offset_m[2] = -0.04 * (0.5 + 0.5 * (t * 2.0).sin());
            b[PersonBone::Spine as usize].add(-0.06, 0.0, 0.03 * tremble);
            b[PersonBone::UpperArmL as usize].add(-0.65, 0.22, 0.22);
            b[PersonBone::ForearmL as usize].add(-0.72, 0.0, 0.0);
            b[PersonBone::UpperArmR as usize].add(-0.65, -0.22, -0.22);
            b[PersonBone::ForearmR as usize].add(-0.72, 0.0, 0.0);
            b[PersonBone::Head as usize].add(-0.05, 0.08 * tremble, 0.0);
        }
        StoryActKind::ClipboardDropReveal => {
            let gasp = (t * 3.2).sin();
            b[PersonBone::Spine as usize].add(-0.10, 0.0, 0.03 * gasp);
            b[PersonBone::UpperArmL as usize].add(-0.52, 0.0, 0.44);
            b[PersonBone::UpperArmR as usize].add(-0.52, 0.0, -0.44);
            b[PersonBone::Head as usize].add(-0.12 + 0.05 * gasp, 0.0, 0.08 * gasp);
        }
        StoryActKind::PostGameTrophySit => {
            let toss = (t * 2.0).sin();
            hips_offset_m[1] = -0.14 * h;
            b[PersonBone::ThighL as usize].add(-1.15, 0.0, 0.10);
            b[PersonBone::ShinL as usize].add(1.18, 0.0, 0.0);
            b[PersonBone::ThighR as usize].add(-1.15, 0.0, -0.10);
            b[PersonBone::ShinR as usize].add(1.18, 0.0, 0.0);
            b[PersonBone::Spine as usize].add(0.06, 0.08 * toss, 0.0);
            b[PersonBone::UpperArmR as usize].add(-0.65 - 0.30 * toss, 0.0, -0.14);
            b[PersonBone::UpperArmL as usize].add(-0.42, 0.0, 0.20);
            b[PersonBone::Head as usize].add(-0.06, 0.10 * toss, 0.06);
        }
    }

    clamp_knees_non_hyperextended(&mut b);
    finalize_euler_pose(hips_offset_m, &b)
}

/// Evaluate frantic panic flee: high-knee scramble, arms flung high & flailing, frightened glances.
fn eval_panic_pose(profile: &PersonAnimProfile, phase_rad: f32, idle_time_secs: f32) -> PersonPose {
    let mut b = [BoneEuler::default(); PERSON_BONE_COUNT];
    let h = profile.height_scale;
    let sin_p = phase_rad.sin();
    let cos_p = phase_rad.cos();
    let sin_2p = (2.0 * phase_rad).sin();
    let cos_2p = (2.0 * phase_rad).cos();

    // Frantic bouncy scramble with pronounced forward flee lean.
    let hips_offset_m = [
        -0.026 * h * cos_p,
        0.056 * h * (0.5 + 0.5 * cos_2p) - 0.018 * h,
        0.016 * h * cos_2p,
    ];

    let hips_yaw = -0.15 * sin_p;
    let hips_roll = -0.105 * cos_p;
    b[PersonBone::Hips as usize].add(0.065 + 0.03 * cos_2p, hips_yaw, hips_roll);
    b[PersonBone::Spine as usize].add(0.150 - 0.025 * cos_2p, 0.19 * sin_p, -hips_roll * 0.45);
    b[PersonBone::Chest as usize].add(0.160 - 0.020 * cos_2p, 0.18 * sin_p, -hips_roll * 0.25);

    // High-knee frantic scramble (~47° thigh, ~80° swing knee).
    apply_leg_cycle(&mut b, true, phase_rad, 0.82, 1.40, 0.28, 0.035);
    apply_leg_cycle(&mut b, false, phase_rad + PI, 0.82, 1.40, 0.28, 0.035);

    // Arms flung high & flailing side-to-side (even prop/hug arms shake excitedly!).
    apply_panic_arm(&mut b, true, profile.left_arm, phase_rad, sin_2p, cos_2p);
    apply_panic_arm(
        &mut b,
        false,
        profile.right_arm,
        phase_rad + PI,
        -sin_2p,
        cos_2p,
    );

    // Rapid frightened head glances left-right while fleeing.
    let glance_yaw =
        0.32 * (idle_time_secs * 7.4).sin() + 0.14 * (idle_time_secs * 12.1 + 1.2).sin();
    let glance_pitch = -0.10 + 0.06 * (idle_time_secs * 9.3).cos();
    let glance_roll = 0.11 * (idle_time_secs * 6.8 + 0.5).sin();

    b[PersonBone::Neck as usize].add(
        glance_pitch * NECK_LOOK_SHARE,
        glance_yaw * NECK_LOOK_SHARE,
        glance_roll * 0.35,
    );
    b[PersonBone::Head as usize].add(
        glance_pitch * HEAD_LOOK_SHARE,
        glance_yaw * HEAD_LOOK_SHARE,
        glance_roll * 0.65,
    );

    finalize_euler_pose(hips_offset_m, &b)
}

fn apply_panic_arm(
    b: &mut [BoneEuler; PERSON_BONE_COUNT],
    is_left: bool,
    mode: ArmAnimMode,
    leg_phase_rad: f32,
    flail_sin: f32,
    flail_cos: f32,
) {
    let (upper, fore) = arm_bones(is_left);
    let side = if is_left { 1.0 } else { -1.0 };
    let swing = leg_phase_rad.sin();

    match mode {
        ArmAnimMode::FreeSwing => {
            // Flung high overhead and flailing wildly side-to-side!
            b[upper].add(
                -1.22 + 0.34 * flail_sin,
                -0.15 * side * flail_cos,
                side * (0.72 + 0.28 * flail_cos),
            );
            b[fore].add(-0.55 + 0.26 * swing, 0.0, side * 0.36 * flail_sin);
        }
        ArmAnimMode::Wave | ArmAnimMode::OverheadRaise => {
            // Already raised — wave frantically side-to-side!
            b[upper].add(
                -0.28 + 0.26 * flail_sin,
                0.0,
                side * (0.28 + 0.26 * flail_cos),
            );
            b[fore].add(-0.18 + 0.20 * swing, 0.0, side * 0.44 * flail_sin);
        }
        ArmAnimMode::PropCarry | ArmAnimMode::SideCarry => {
            // Excitedly shaking/bobbing the held prop while fleeing!
            b[upper].add(
                -0.42 + 0.26 * flail_sin,
                0.0,
                side * (0.22 + 0.16 * flail_cos),
            );
            b[fore].add(-0.34 + 0.22 * swing, 0.0, side * 0.20 * flail_sin);
        }
        ArmAnimMode::ChestHug => {
            // Tightly clutching prop while bouncing & shaking side-to-side in fright!
            b[upper].add(
                -0.18 + 0.14 * flail_sin,
                0.0,
                side * (0.10 + 0.09 * flail_cos),
            );
            b[fore].add(-0.16 + 0.14 * swing, 0.0, side * 0.12 * flail_sin);
        }
    }
}

/// Apply one leg's thigh sweep and asymmetric non-hyperextending knee flexion.
fn apply_leg_cycle(
    b: &mut [BoneEuler; PERSON_BONE_COUNT],
    is_left: bool,
    leg_phase_rad: f32,
    thigh_amp_rad: f32,
    knee_swing_peak_rad: f32,
    knee_stance_cushion_rad: f32,
    thigh_abduct_rad: f32,
) {
    let (thigh, shin) = leg_bones(is_left);
    let side = if is_left { 1.0 } else { -1.0 };

    // Forward swing at leg_phase = PI/2 (`-X` pitch), backward toe-off at 3*PI/2 (`+X` pitch).
    let thigh_pitch = -thigh_amp_rad * (leg_phase_rad.sin() + 0.10 * (2.0 * leg_phase_rad).sin());

    // Asymmetric knee flexion: peaks cleanly during mid-swing (`leg_phase ≈ 0`), nearly straight
    // during stance (`leg_phase ≈ PI`) with subtle post-heel-strike shock absorption.
    let swing_gate = (0.5 * (1.0 + leg_phase_rad.cos())).powf(1.6);
    let heel_cushion = (0.5 * (1.0 + (leg_phase_rad - 1.95).cos())).powf(3.0);
    let knee_flex =
        (knee_swing_peak_rad * swing_gate + knee_stance_cushion_rad * heel_cushion).max(0.0);

    b[thigh].add(thigh_pitch, 0.0, side * thigh_abduct_rad);
    b[shin].add(knee_flex, 0.0, 0.0);
}

#[inline]
const fn arm_bones(is_left: bool) -> (usize, usize) {
    if is_left {
        (
            PersonBone::UpperArmL as usize,
            PersonBone::ForearmL as usize,
        )
    } else {
        (
            PersonBone::UpperArmR as usize,
            PersonBone::ForearmR as usize,
        )
    }
}

#[inline]
const fn leg_bones(is_left: bool) -> (usize, usize) {
    if is_left {
        (PersonBone::ThighL as usize, PersonBone::ShinL as usize)
    } else {
        (PersonBone::ThighR as usize, PersonBone::ShinR as usize)
    }
}

#[inline]
fn clamp_knees_non_hyperextended(b: &mut [BoneEuler; PERSON_BONE_COUNT]) {
    let sl = PersonBone::ShinL as usize;
    let sr = PersonBone::ShinR as usize;
    if b[sl].pitch_x < 0.0 {
        b[sl].pitch_x = 0.0;
    }
    if b[sr].pitch_x < 0.0 {
        b[sr].pitch_x = 0.0;
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust quaternion & blending math (zero heap allocations)
// ---------------------------------------------------------------------------

/// Build a unit quaternion `[x, y, z, w]` from Godot-standard `YXZ` Euler angles `(pitch_x, yaw_y, roll_z)`.
#[inline]
pub fn quat_from_euler_yxz(pitch_x_rad: f32, yaw_y_rad: f32, roll_z_rad: f32) -> [f32; 4] {
    let (sp, cp) = (0.5 * pitch_x_rad).sin_cos();
    let (sy, cy) = (0.5 * yaw_y_rad).sin_cos();
    let (sr, cr) = (0.5 * roll_z_rad).sin_cos();

    // q = q_y * q_x * q_z
    let q = [
        cy * sp * cr + sy * cp * sr,
        sy * cp * cr - cy * sp * sr,
        cy * cp * sr - sy * sp * cr,
        cy * cp * cr + sy * sp * sr,
    ];
    quat_normalize(q)
}

/// Normalize a quaternion `[x, y, z, w]` safely, returning [`QUAT_IDENTITY`] on degenerate input.
#[inline]
pub fn quat_normalize(q: [f32; 4]) -> [f32; 4] {
    let len_sq = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    if !len_sq.is_finite() || len_sq <= 1.0e-12 {
        return QUAT_IDENTITY;
    }
    let inv = len_sq.sqrt().recip();
    [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
}

/// Shortest-arc dot product of two quaternions.
#[inline]
pub fn quat_dot(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

/// Shortest-arc spherical linear interpolation between two unit quaternions.
#[inline]
pub fn quat_slerp(a: [f32; 4], mut b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    let mut dot = quat_dot(a, b);
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if dot > 0.9995 {
        return quat_normalize([
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ]);
    }
    let theta = dot.clamp(-1.0, 1.0).acos();
    let inv_sin = theta.sin().recip();
    let wa = ((1.0 - t) * theta).sin() * inv_sin;
    let wb = (t * theta).sin() * inv_sin;
    quat_normalize([
        a[0] * wa + b[0] * wb,
        a[1] * wa + b[1] * wb,
        a[2] * wa + b[2] * wb,
        a[3] * wa + b[3] * wb,
    ])
}

/// Blend up to 4 state poses using hemisphere-aligned weighted normalized linear blending.
fn blend_weighted_poses(
    poses: &[PersonPose; AnimLocomotionState::COUNT],
    weights: &[f32; AnimLocomotionState::COUNT],
) -> PersonPose {
    // Fast path: if one state has effectively full weight, return it verbatim.
    for (i, &w) in weights.iter().enumerate() {
        if w >= 1.0 - ACTIVE_WEIGHT_EPS {
            return poses[i];
        }
    }

    // Choose the dominant active state as the hemisphere reference to prevent sign flips.
    let mut ref_idx = 0usize;
    let mut max_w = -1.0_f32;
    for (i, &w) in weights.iter().enumerate() {
        if w > max_w {
            max_w = w;
            ref_idx = i;
        }
    }

    let mut out = PersonPose::identity();
    for (i, &w) in weights.iter().enumerate() {
        if w <= ACTIVE_WEIGHT_EPS {
            continue;
        }
        let off = poses[i].hips_offset_m;
        out.hips_offset_m[0] += off[0] * w;
        out.hips_offset_m[1] += off[1] * w;
        out.hips_offset_m[2] += off[2] * w;
    }

    for bone_idx in 0..PERSON_BONE_COUNT {
        let q_ref = poses[ref_idx].bone_rotations[bone_idx];
        let mut acc = [0.0_f32; 4];
        for (i, &w) in weights.iter().enumerate() {
            if w <= ACTIVE_WEIGHT_EPS {
                continue;
            }
            let q = poses[i].bone_rotations[bone_idx];
            let sign = if quat_dot(q_ref, q) < 0.0 { -1.0 } else { 1.0 };
            let ws = w * sign;
            acc[0] += q[0] * ws;
            acc[1] += q[1] * ws;
            acc[2] += q[2] * ws;
            acc[3] += q[3] * ws;
        }
        out.bone_rotations[bone_idx] = quat_normalize(acc);
    }

    out
}

#[inline]
fn exp_smooth_alpha(rate_per_s: f32, dt_secs: f32) -> f32 {
    if dt_secs <= 0.0 {
        0.0
    } else {
        1.0 - (-rate_per_s * dt_secs).exp()
    }
}

#[inline]
fn sanitize_finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// Deterministic low-discrepancy phase offset in `[0, TAU)` from an integer NPC seed.
///
/// Uses the golden-ratio conjugate (golden angle ~137.5°) so consecutive crowd indices standing
/// next to each other are maximally desynchronized without accidental hash collisions.
#[inline]
fn deterministic_seed_phase_rad(seed: u32) -> f32 {
    const GOLDEN_RATIO_CONJUGATE: f64 = 0.618_033_988_749_894_9;
    let frac = ((seed as f64 + 1.0) * GOLDEN_RATIO_CONJUGATE).fract() as f32;
    frac * TAU
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Extract the signed X-pitch angle (radians) from a pure/dominant X-axis quaternion.
    fn approx_x_pitch_rad(q: [f32; 4]) -> f32 {
        // For YXZ Euler, sin(pitch_x) = 2 * (w * x - y * z).
        let sin_p = (2.0 * (q[3] * q[0] - q[1] * q[2])).clamp(-1.0, 1.0);
        sin_p.asin()
    }

    /// Angular difference in radians between two unit quaternions.
    fn quat_angle_diff_rad(a: [f32; 4], b: [f32; 4]) -> f32 {
        let d = quat_dot(a, b).abs().clamp(0.0, 1.0);
        2.0 * d.acos()
    }

    fn assert_valid_pose(pose: &PersonPose, label: &str) {
        for (axis, &v) in pose.hips_offset_m.iter().enumerate() {
            assert!(
                v.is_finite(),
                "{label}: hips_offset_m[{axis}] is not finite: {v}"
            );
            assert!(
                v.abs() <= 0.18,
                "{label}: hips_offset_m[{axis}] out of bounds: {v}"
            );
        }
        for (bone_idx, &q) in pose.bone_rotations.iter().enumerate() {
            for c in q {
                assert!(
                    c.is_finite(),
                    "{label}: bone {bone_idx} has non-finite component {c}"
                );
            }
            let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
            assert!(
                (len - 1.0).abs() <= 1.0e-4,
                "{label}: bone {bone_idx} quaternion not unit length ({len})"
            );
        }
        // Biomechanical invariant: shins bend backward (+X pitch) and never hyperextend forward.
        let left_knee = approx_x_pitch_rad(pose.bone_rotation(PersonBone::ShinL));
        let right_knee = approx_x_pitch_rad(pose.bone_rotation(PersonBone::ShinR));
        assert!(
            left_knee >= -0.05,
            "{label}: ShinL hyperextended ({left_knee} rad)"
        );
        assert!(
            right_knee >= -0.05,
            "{label}: ShinR hyperextended ({right_knee} rad)"
        );
    }

    #[test]
    fn all_30_person_kinds_have_valid_profiles() {
        for kind in PersonKind::ALL {
            let p = PersonAnimProfile::for_kind(kind);
            assert!(
                p.height_scale > 0.60 && p.height_scale < 1.25,
                "{}: unexpected height_scale {}",
                kind.slug(),
                p.height_scale
            );
            assert!(
                p.stride_freq_per_m > 3.5 && p.stride_freq_per_m < 8.0,
                "{}: unexpected stride_freq_per_m {}",
                kind.slug(),
                p.stride_freq_per_m
            );
            assert!(
                p.energy >= 0.80 && p.energy <= 1.25,
                "{}: unexpected energy {}",
                kind.slug(),
                p.energy
            );
        }
    }

    #[test]
    fn all_states_and_characters_produce_valid_unit_poses_without_knee_hyperextension() {
        for kind in PersonKind::ALL {
            let profile = PersonAnimProfile::for_kind(kind);
            for state in AnimLocomotionState::ALL {
                for step in 0..24 {
                    let phase = (step as f32 / 24.0) * TAU;
                    let idle_t = step as f32 * 0.25;
                    let pose = sample_pose(&profile, state, phase, idle_t);
                    assert_valid_pose(&pose, kind.slug());
                }
            }
        }
    }

    #[test]
    fn adjacent_60hz_frames_are_smooth_including_state_cross_fades() {
        let profile = PersonAnimProfile::for_kind(PersonKind::GardenGrandma);
        let mut anim = PersonAnimState::new(42);
        let dt = 1.0 / 60.0;

        let schedule = [
            (AnimLocomotionState::Idle, 0.0, 0.35, -0.10, 0.8),
            (AnimLocomotionState::Walk, 1.35, 0.25, 0.0, 0.5),
            (AnimLocomotionState::Jog, 2.60, 0.0, 0.0, 0.0),
            (AnimLocomotionState::Panic, 4.20, 0.0, 0.0, 0.0),
            (AnimLocomotionState::Idle, 0.0, -0.40, 0.12, 1.0),
        ];

        let mut prev = anim.step(
            &profile,
            &AnimInputs {
                dt_secs: dt,
                state: AnimLocomotionState::Idle,
                ..Default::default()
            },
        );

        for (state, speed, look_yaw, look_pitch, look_w) in schedule {
            for _ in 0..45 {
                let curr = anim.step(
                    &profile,
                    &AnimInputs {
                        dt_secs: dt,
                        state,
                        speed_mps: speed,
                        look_target_yaw_rad: look_yaw,
                        look_target_pitch_rad: look_pitch,
                        look_target_weight: look_w,
                    },
                );
                assert_valid_pose(&curr, "60hz_step");

                let hip_jump = ((curr.hips_offset_m[0] - prev.hips_offset_m[0]).powi(2)
                    + (curr.hips_offset_m[1] - prev.hips_offset_m[1]).powi(2)
                    + (curr.hips_offset_m[2] - prev.hips_offset_m[2]).powi(2))
                .sqrt();
                assert!(
                    hip_jump < 0.035,
                    "hips discontinuity ({hip_jump} m) during state {state:?}"
                );

                for bone_idx in 0..PERSON_BONE_COUNT {
                    let ang = quat_angle_diff_rad(
                        prev.bone_rotations[bone_idx],
                        curr.bone_rotations[bone_idx],
                    );
                    assert!(
                        ang < 0.45,
                        "bone {bone_idx} snapped by {ang} rad in 1/60s during {state:?}"
                    );
                }

                prev = curr;
            }
        }
    }

    #[test]
    fn states_produce_distinct_nontrivial_motion_and_proper_biomechanics() {
        let profile = PersonAnimProfile::for_kind(PersonKind::TealJogger);

        let idle_a = sample_pose(&profile, AnimLocomotionState::Idle, 0.0, 0.0);
        let idle_b = sample_pose(&profile, AnimLocomotionState::Idle, 0.0, 1.2);
        let walk_mid = sample_pose(&profile, AnimLocomotionState::Walk, 0.0, 0.0);
        let walk_stride = sample_pose(&profile, AnimLocomotionState::Walk, PI * 0.5, 0.0);
        let jog_mid = sample_pose(&profile, AnimLocomotionState::Jog, 0.0, 0.0);
        let panic_mid = sample_pose(&profile, AnimLocomotionState::Panic, 0.0, 0.4);

        // Idle moves over time even for characters with IdleGesture::None (breathing + gaze).
        let farmer = PersonAnimProfile::for_kind(PersonKind::OrchardFarmer);
        let farmer_a = sample_pose(&farmer, AnimLocomotionState::Idle, 0.0, 0.0);
        let farmer_b = sample_pose(&farmer, AnimLocomotionState::Idle, 0.0, 1.5);
        let farmer_delta = (0..PERSON_BONE_COUNT)
            .map(|i| quat_angle_diff_rad(farmer_a.bone_rotations[i], farmer_b.bone_rotations[i]))
            .fold(0.0_f32, f32::max);
        assert!(
            farmer_delta > 0.04,
            "idle breathing/gaze appeared frozen ({farmer_delta})"
        );

        // Idle moves over time (not frozen).
        let idle_delta = (0..PERSON_BONE_COUNT)
            .map(|i| quat_angle_diff_rad(idle_a.bone_rotations[i], idle_b.bone_rotations[i]))
            .fold(0.0_f32, f32::max);
        assert!(
            idle_delta > 0.05,
            "idle pose appeared frozen ({idle_delta})"
        );

        // Walk mid-swing bends left knee visibly backward (+X pitch > 0.5 rad).
        let walk_knee_l = approx_x_pitch_rad(walk_mid.bone_rotation(PersonBone::ShinL));
        assert!(
            walk_knee_l > 0.55,
            "walk mid-swing knee should flex cleanly ({walk_knee_l})"
        );

        // Walk stride swings thighs in opposite directions (left forward -X, right backward +X).
        let thigh_l = approx_x_pitch_rad(walk_stride.bone_rotation(PersonBone::ThighL));
        let thigh_r = approx_x_pitch_rad(walk_stride.bone_rotation(PersonBone::ThighR));
        assert!(
            thigh_l < -0.35,
            "left thigh should swing forward ({thigh_l})"
        );
        assert!(
            thigh_r > 0.35,
            "right thigh should swing backward ({thigh_r})"
        );

        // Jog bends swing knee deeper than walk and leans chest further forward.
        let jog_knee_l = approx_x_pitch_rad(jog_mid.bone_rotation(PersonBone::ShinL));
        assert!(
            jog_knee_l > walk_knee_l + 0.10,
            "jog knee ({jog_knee_l}) should exceed walk knee ({walk_knee_l})"
        );

        // Panic raises arms much higher than walk/idle.
        let walk_arm_l = approx_x_pitch_rad(walk_mid.bone_rotation(PersonBone::UpperArmL));
        let panic_arm_l = approx_x_pitch_rad(panic_mid.bone_rotation(PersonBone::UpperArmL));
        assert!(
            panic_arm_l < walk_arm_l - 0.5,
            "panic should fling free-swing arms high ({panic_arm_l} vs {walk_arm_l})"
        );
    }

    #[test]
    fn crowd_seeds_desynchronize_initial_phases() {
        for seed in 0..29_u32 {
            let a = PersonAnimState::new(seed).seed_phase_rad;
            let b = PersonAnimState::new(seed + 1).seed_phase_rad;
            let raw_diff = (a - b).abs();
            let circular_diff = raw_diff.min(TAU - raw_diff);
            assert!(
                circular_diff > 2.0,
                "adjacent crowd seeds {seed} and {} too close ({circular_diff} rad)",
                seed + 1
            );
        }
    }

    #[test]
    fn look_at_clamps_to_anatomical_limits() {
        let profile = PersonAnimProfile::for_kind(PersonKind::OrchardFarmer);
        let mut anim = PersonAnimState::new(7);
        for _ in 0..120 {
            anim.step(
                &profile,
                &AnimInputs {
                    dt_secs: 1.0 / 60.0,
                    state: AnimLocomotionState::Idle,
                    look_target_yaw_rad: 2.5,
                    look_target_pitch_rad: -1.8,
                    look_target_weight: 1.0,
                    ..Default::default()
                },
            );
        }
        assert!(anim.look_yaw_rad <= LOOK_MAX_YAW_RAD + 1.0e-4);
        assert!(anim.look_yaw_rad >= LOOK_MAX_YAW_RAD * 0.95);
        assert!(anim.look_pitch_rad >= -LOOK_MAX_PITCH_RAD - 1.0e-4);
        assert!(anim.look_pitch_rad <= -LOOK_MAX_PITCH_RAD * 0.95);
    }

    #[test]
    fn sip_soda_keeps_head_aligned_and_briefcase_swings_more_than_coffee() {
        let teen = PersonAnimProfile::for_kind(PersonKind::VarsityJacketTeen);
        for step in 0..32 {
            let t = step as f32 * 0.25;
            let pose = sample_pose(&teen, AnimLocomotionState::Idle, 0.0, t);
            // Total head + neck rotation away from identity stays compact so the straw stays at his mouth.
            let head_ang = quat_angle_diff_rad(QUAT_IDENTITY, pose.bone_rotation(PersonBone::Head));
            let neck_ang = quat_angle_diff_rad(QUAT_IDENTITY, pose.bone_rotation(PersonBone::Neck));
            assert!(
                head_ang + neck_ang < 0.14,
                "VarsityJacketTeen idle head+neck rotated too far ({}) away from straw at t={t}",
                head_ang + neck_ang
            );
        }

        let commuter = PersonAnimProfile::for_kind(PersonKind::OfficeCommuter);
        let walk_stride = sample_pose(&commuter, AnimLocomotionState::Walk, PI * 0.5, 0.0);
        let coffee_swing =
            approx_x_pitch_rad(walk_stride.bone_rotation(PersonBone::UpperArmL)).abs();
        let briefcase_swing =
            approx_x_pitch_rad(walk_stride.bone_rotation(PersonBone::UpperArmR)).abs();
        assert!(
            briefcase_swing > coffee_swing * 1.8,
            "briefcase arm ({briefcase_swing} rad) should swing livelier than coffee arm ({coffee_swing} rad)"
        );
    }

    #[test]
    fn all_m2_story_states_produce_valid_unit_quats_and_safe_knees() {
        let profile = PersonAnimProfile::for_kind(PersonKind::ParkRanger);
        let mut states = vec![
            AnimLocomotionState::OrderMarch,
            AnimLocomotionState::OrderIdle,
            AnimLocomotionState::CheerWave,
            AnimLocomotionState::Clap,
            AnimLocomotionState::Dance,
            AnimLocomotionState::Lounge,
            AnimLocomotionState::PaperPlaneToss,
        ];
        for act in StoryActKind::ALL {
            states.push(AnimLocomotionState::StoryAct(act));
        }

        for state in states {
            for step in 0..16 {
                let phase = (step as f32 / 16.0) * TAU;
                let t = step as f32 * 0.15;
                let pose = sample_pose(&profile, state, phase, t);
                assert_valid_pose(&pose, "m2_state");
            }
        }
    }

    #[test]
    fn megalopolis_order_march_ignores_seed_desync_and_holds_lean_and_zero_sway() {
        let profile = PersonAnimProfile::for_kind(PersonKind::OfficeCommuter);
        let mut a = PersonAnimState::new_in_state(1, AnimLocomotionState::OrderMarch);
        let mut b = PersonAnimState::new_in_state(999, AnimLocomotionState::OrderMarch);
        a.biome_mood = BiomeMood::Order;
        b.biome_mood = BiomeMood::Order;
        assert_ne!(a.seed_phase_rad, b.seed_phase_rad);

        let inputs = AnimInputs {
            dt_secs: 1.0 / 60.0,
            state: AnimLocomotionState::OrderMarch,
            speed_mps: 1.6,
            ..Default::default()
        };

        let mut pose_a = PersonPose::identity();
        let mut pose_b = PersonPose::identity();
        for _ in 0..30 {
            pose_a = a.step(&profile, &inputs);
            pose_b = b.step(&profile, &inputs);
        }

        assert!(pose_a.hips_offset_m[0].abs() <= 1.0e-6);
        assert!(pose_b.hips_offset_m[0].abs() <= 1.0e-6);
        for axis in 0..3 {
            assert!((pose_a.hips_offset_m[axis] - pose_b.hips_offset_m[axis]).abs() <= 1.0e-5);
        }
        for bone_idx in 0..PERSON_BONE_COUNT {
            let diff = quat_angle_diff_rad(
                pose_a.bone_rotations[bone_idx],
                pose_b.bone_rotations[bone_idx],
            );
            assert!(
                diff <= 1.0e-4,
                "OrderMarch bone {bone_idx} drifted between seeds: {diff} rad"
            );
        }
        let spine_pitch = approx_x_pitch_rad(pose_a.bone_rotation(PersonBone::Spine));
        let chest_pitch = approx_x_pitch_rad(pose_a.bone_rotation(PersonBone::Chest));
        assert!((spine_pitch + chest_pitch - ORDER_MARCH_LEAN_RAD).abs() <= 1.0e-3);
    }

    #[test]
    fn clap_state_oscillates_at_3_4_hz() {
        let profile = PersonAnimProfile::for_kind(PersonKind::SkaterBoy);
        // Peak open vs peak closed half a period apart at 3.4 Hz.
        let half_period = 0.5 / CLAP_FREQ_HZ;
        let open = sample_pose(&profile, AnimLocomotionState::Clap, 0.0, 0.25 / CLAP_FREQ_HZ);
        let closed = sample_pose(
            &profile,
            AnimLocomotionState::Clap,
            0.0,
            0.25 / CLAP_FREQ_HZ + half_period,
        );
        let arm_diff = quat_angle_diff_rad(
            open.bone_rotation(PersonBone::UpperArmL),
            closed.bone_rotation(PersonBone::UpperArmL),
        );
        assert!(arm_diff > 0.20, "clap arms should move strongly ({arm_diff} rad)");
    }
}
