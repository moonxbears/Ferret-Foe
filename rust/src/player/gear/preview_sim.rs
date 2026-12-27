//! Pure-Rust (Godot-free) looping 3D choreography engine for the Wardrobe Live Ability Studio.
//!
//! Produces deterministic, frame-rate-independent [`PreviewFrame`] snapshots for all 150 wearables,
//! driving the preview ferret's transform, uniform scale, and [`FerretAnimInput`], 4 stage props,
//! 1 target dummy, 3 pooled sticky/marker nodes, 3D VFX primitives (beam, ring, dome, projectile,
//! tether, cone, particle bursts), viewport temporal tint mode, phase progress, and subtle impact
//! camera shake (with Pack 2, Pack 3, and Pack 4 choreographies modularized in
//! [`super::preview_pack2`], [`super::preview_pack3a`], [`super::preview_pack3b`],
//! [`super::preview_pack4a`], and [`super::preview_pack4b`]).

use crate::player::ferret::animation::FerretAnimInput;
use crate::player::gear::abilities::ABILITY_SHRINK_SCALE;
use crate::player::gear::catalog::GearKind;
use crate::player::gear::preview_pack2::{eval_pack2_preview, pack2_phase_labels};
use crate::player::gear::preview_pack3a::{eval_pack3a_preview, pack3a_phase_labels};
use crate::player::gear::preview_pack3b::{eval_pack3b_preview, pack3b_phase_labels};
use crate::player::gear::preview_pack4a::{eval_pack4a_preview, pack4a_phase_labels};
use crate::player::gear::preview_pack4b::{eval_pack4b_preview, pack4b_phase_labels};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Number of chaos props staged around the preview arena.
pub const PREVIEW_PROP_COUNT: usize = 4;

/// Number of pooled sticky/marker preview nodes (Splatiens, deferred Time-Freeze impact stacks,
/// banana peels, and spiraling fireworks).
pub const PREVIEW_STICKY_COUNT: usize = 3;

/// Recommended studio camera eye position framing the entire preview arena.
pub const PREVIEW_CAM_POS_M: [f32; 3] = [0.0, 1.48, 4.35];

/// Recommended studio camera focus target inside the preview arena.
pub const PREVIEW_CAM_LOOK_AT_M: [f32; 3] = [0.0, 0.56, 0.0];

/// Standard looping choreography duration in seconds across wearables.
pub const PREVIEW_CYCLE_DURATION_SECS: f32 = 3.6;

/// Maximum ferret Y elevation kept comfortably inside the `492x264` studio camera frustum.
const PREVIEW_MAX_FERRET_Y_M: f32 = 1.00;
/// Lower Y bound allowing `MoleMinerHelmet` to dip shallowly underground while burrowing.
const PREVIEW_MIN_FERRET_BURROW_Y_M: f32 = -0.22;
/// Lower bound for preview ferret uniform scale (`PreviewFrame::ferret_scale`).
const PREVIEW_MIN_FERRET_SCALE: f32 = 0.30;
/// Upper bound for preview ferret uniform scale (`PreviewFrame::ferret_scale`).
const PREVIEW_MAX_FERRET_SCALE: f32 = 2.30;

const PHASE_1_END_FRAC: f32 = 0.28;
const PHASE_2_END_FRAC: f32 = 0.68;

/// Stage-local pose of one preview prop (`0..4`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewPropPose {
    pub pos_m: [f32; 3],
    pub rot_euler_rad: [f32; 3],
    pub scale: f32,
    pub visible: bool,
}

impl Default for PreviewPropPose {
    fn default() -> Self {
        Self {
            pos_m: [0.0; 3],
            rot_euler_rad: [0.0; 3],
            scale: 1.0,
            visible: true,
        }
    }
}

/// Stage-local pose and reaction state of the preview target dummy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewDummyPose {
    pub pos_m: [f32; 3],
    pub rot_euler_rad: [f32; 3],
    pub lean_rad: f32,
    pub scale: f32,
    pub panicked: bool,
    pub visible: bool,
}

impl Default for PreviewDummyPose {
    fn default() -> Self {
        Self {
            pos_m: [1.15, 0.0, 0.0],
            rot_euler_rad: [0.0, -FRAC_PI_2, 0.0],
            lean_rad: 0.0,
            scale: 1.0,
            panicked: false,
            visible: true,
        }
    }
}

/// Stage-local pose & pulse state for one pooled preview sticky/marker node (`0..3`).
///
/// Reused for cute sticky Splatiens riding on targets, glowing deferred impact-charge stacks
/// during `ChronoStopwatch` Time Freeze, yellow `BananaPeelBelt` peels, and flying `FireworksPack`
/// skyrockets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewStickyPose {
    pub visible: bool,
    pub pos_m: [f32; 3],
    pub scale: f32,
    pub pulse_t: f32,
    pub color_rgb: [f32; 3],
}

impl Default for PreviewStickyPose {
    fn default() -> Self {
        Self {
            visible: false,
            pos_m: [0.0; 3],
            scale: 1.0,
            pulse_t: 0.0,
            color_rgb: [0.96, 0.28, 0.78],
        }
    }
}

/// Temporal screen-tint & badge mode applied over the Wardrobe 3D preview viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewTimeTint {
    #[default]
    None,
    SlowMo,
    Frozen,
}

/// One-shot particle burst request emitted on ability climax frames.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewBurst {
    pub pos_m: [f32; 3],
    pub color_rgb: [f32; 3],
    pub count: usize,
    pub speed_mps: f32,
    pub size_m: f32,
}

/// Full set of 3D studio VFX transforms & visibility flags for one preview frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewVfxState {
    pub beam_visible: bool,
    pub beam_start_m: [f32; 3],
    pub beam_end_m: [f32; 3],
    pub beam_radius_m: f32,
    pub beam_color_rgb: [f32; 3],

    pub ring_visible: bool,
    pub ring_center_m: [f32; 3],
    pub ring_radius_m: f32,
    pub ring_color_rgb: [f32; 3],

    pub dome_visible: bool,
    pub dome_center_m: [f32; 3],
    pub dome_radius_m: f32,
    pub dome_color_rgb: [f32; 3],

    pub projectile_visible: bool,
    pub projectile_pos_m: [f32; 3],
    pub projectile_radius_m: f32,
    pub projectile_color_rgb: [f32; 3],

    pub tether_visible: bool,
    pub tether_start_m: [f32; 3],
    pub tether_end_m: [f32; 3],
    pub tether_color_rgb: [f32; 3],

    pub cone_visible: bool,
    pub cone_origin_m: [f32; 3],
    pub cone_dir: [f32; 3],
    pub cone_length_m: f32,
    pub cone_radius_m: f32,
    pub cone_color_rgb: [f32; 3],

    pub sticky_nodes: [PreviewStickyPose; PREVIEW_STICKY_COUNT],
    pub time_tint_mode: PreviewTimeTint,

    pub burst_trigger: Option<PreviewBurst>,
}

impl Default for PreviewVfxState {
    fn default() -> Self {
        Self {
            beam_visible: false,
            beam_start_m: [0.0; 3],
            beam_end_m: [1.0, 0.0, 0.0],
            beam_radius_m: 0.06,
            beam_color_rgb: [1.0, 0.2, 0.25],

            ring_visible: false,
            ring_center_m: [0.0; 3],
            ring_radius_m: 0.5,
            ring_color_rgb: [1.0, 0.85, 0.25],

            dome_visible: false,
            dome_center_m: [0.0; 3],
            dome_radius_m: 1.0,
            dome_color_rgb: [0.35, 0.88, 1.0],

            projectile_visible: false,
            projectile_pos_m: [0.0; 3],
            projectile_radius_m: 0.16,
            projectile_color_rgb: [0.22, 0.24, 0.28],

            tether_visible: false,
            tether_start_m: [0.0; 3],
            tether_end_m: [1.0, 0.0, 0.0],
            tether_color_rgb: [0.92, 0.86, 0.72],

            cone_visible: false,
            cone_origin_m: [0.0; 3],
            cone_dir: [1.0, 0.0, 0.0],
            cone_length_m: 1.5,
            cone_radius_m: 0.55,
            cone_color_rgb: [0.75, 0.94, 1.0],

            sticky_nodes: [PreviewStickyPose::default(); PREVIEW_STICKY_COUNT],
            time_tint_mode: PreviewTimeTint::None,

            burst_trigger: None,
        }
    }
}

/// Complete studio stage snapshot for one tick of the Wardrobe Live Ability Preview.
#[derive(Debug, Clone, Copy)]
pub struct PreviewFrame {
    pub kind: GearKind,
    pub phase_idx: usize,
    pub phase_label: &'static str,
    pub cycle_progress: f32,
    pub cycle_time_secs: f32,
    pub ferret_pos_m: [f32; 3],
    pub ferret_yaw_rad: f32,
    pub ferret_pitch_rad: f32,
    pub ferret_roll_rad: f32,
    pub ferret_scale: f32,
    pub ferret_anim_input: FerretAnimInput,
    pub gear_anim_active: bool,
    pub gear_attack_timer_secs: f32,
    pub props: [PreviewPropPose; PREVIEW_PROP_COUNT],
    pub dummy: PreviewDummyPose,
    pub vfx: PreviewVfxState,
    pub camera_shake_m: [f32; 3],
}

/// Looping state machine advancing a selected wearable's 3-phase ability demonstration.
#[derive(Debug, Clone)]
pub struct AbilityPreviewSim {
    kind: GearKind,
    elapsed_secs: f32,
    prev_phase_idx: Option<usize>,
}

impl AbilityPreviewSim {
    /// Create a preview simulator initialized at `t = 0` for `kind`.
    pub fn new(kind: GearKind) -> Self {
        Self {
            kind,
            elapsed_secs: 0.0,
            prev_phase_idx: None,
        }
    }

    /// Currently previewed wearable.
    pub fn kind(&self) -> GearKind {
        self.kind
    }

    /// Switch to `kind` and restart the choreography from phase 1.
    pub fn set_kind(&mut self, kind: GearKind) {
        self.kind = kind;
        self.replay();
    }

    /// Restart the current wearable's looping choreography from `t = 0`.
    pub fn replay(&mut self) {
        self.elapsed_secs = 0.0;
        self.prev_phase_idx = None;
    }

    /// Current elapsed time within the loop (`0.0..cycle_duration_secs`).
    pub fn elapsed_secs(&self) -> f32 {
        self.elapsed_secs
    }

    /// Full loop duration in seconds.
    pub fn cycle_duration_secs(&self) -> f32 {
        PREVIEW_CYCLE_DURATION_SECS
    }

    /// Advance the preview clock by `dt_secs` and return the resulting [`PreviewFrame`].
    pub fn step(&mut self, dt_secs: f32) -> PreviewFrame {
        let safe_dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, 0.1)
        } else {
            0.0
        };
        self.elapsed_secs = (self.elapsed_secs + safe_dt) % PREVIEW_CYCLE_DURATION_SECS;
        let phase = phase_index_for_progress(self.elapsed_secs / PREVIEW_CYCLE_DURATION_SECS);
        let entered_new_phase = self.prev_phase_idx != Some(phase);
        self.prev_phase_idx = Some(phase);
        Self::sample_at(self.kind, self.elapsed_secs, entered_new_phase)
    }

    /// Statelessly evaluate `kind`'s choreography at `cycle_time_secs` (`0..cycle_duration_secs`).
    pub fn sample_at(kind: GearKind, cycle_time_secs: f32, entered_phase: bool) -> PreviewFrame {
        let safe_t = if cycle_time_secs.is_finite() {
            cycle_time_secs.rem_euclid(PREVIEW_CYCLE_DURATION_SECS)
        } else {
            0.0
        };
        if let Some(mut frame) = eval_pack3a_preview(kind, safe_t, entered_phase) {
            clamp_preview_frame(&mut frame);
            return frame;
        }
        if let Some(mut frame) = eval_pack3b_preview(kind, safe_t, entered_phase) {
            clamp_preview_frame(&mut frame);
            return frame;
        }
        let p = (safe_t / PREVIEW_CYCLE_DURATION_SECS).clamp(0.0, 1.0);
        let phase_idx = phase_index_for_progress(p);
        let phase_t = local_phase_t(p, phase_idx);

        let mut frame = PreviewFrame {
            kind,
            phase_idx,
            phase_label: phase_label(kind, phase_idx),
            cycle_progress: p,
            cycle_time_secs: safe_t,
            ferret_pos_m: [0.0, 0.0, 0.0],
            ferret_yaw_rad: FRAC_PI_2 - 0.18,
            ferret_pitch_rad: 0.0,
            ferret_roll_rad: 0.0,
            ferret_scale: 1.0,
            ferret_anim_input: FerretAnimInput {
                on_floor: true,
                ..Default::default()
            },
            gear_anim_active: phase_idx == 1,
            gear_attack_timer_secs: 0.0,
            props: radial_rest_props(),
            dummy: PreviewDummyPose::default(),
            vfx: PreviewVfxState::default(),
            camera_shake_m: [0.0; 3],
        };

        if eval_pack4a_preview(kind, safe_t, &mut frame)
            || eval_pack4b_preview(kind, safe_t, &mut frame)
        {
            clamp_preview_frame(&mut frame);
            return frame;
        }

        match kind {
            GearKind::RedSoloCup => {
                eval_party_popper(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::YellowRollerSkates => {
                eval_turbo_carve(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::GoldenLadle => {
                eval_grand_slam_whack(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::HardHat => eval_wrecking_ram(&mut frame, phase_idx, phase_t, entered_phase),
            GearKind::SpaceHelmet => {
                eval_zero_g_bubble(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::SodaJetpack => eval_fizz_boost(&mut frame, phase_idx, phase_t, entered_phase),
            GearKind::CaptainHat => {
                eval_broadside_barrage(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::WizardHat => eval_arcane_blink(&mut frame, phase_idx, phase_t, entered_phase),
            GearKind::CrownOfChaos => {
                eval_royal_edict(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::LaserVisor => {
                eval_cyclops_zapper(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::GooglyGlasses => {
                eval_hypno_dook(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::SnorkelMask => {
                eval_tidal_geyser(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::RubberDuckFloatie => {
                eval_mega_bounce(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::MagnetPack => {
                eval_ferret_singularity(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::GliderWings => {
                eval_thermal_soar(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::SpringBoots => eval_pogo_slam(&mut frame, phase_idx, phase_t, entered_phase),
            GearKind::MoonFlippers => {
                eval_hydro_dash(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::LeafBlower => eval_gale_force(&mut frame, phase_idx, phase_t, entered_phase),
            GearKind::TubaHorn => {
                eval_honk_shockwave(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::GrapplePlunger => {
                eval_plunger_yoink(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::ChronoGoggles => {
                eval_bullet_time(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::ChronoStopwatch => {
                eval_time_freeze(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::SplatienBlaster => {
                eval_splatien_launcher(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::FireworksPack => {
                eval_skyrocket_salvo(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::DiscoAfro => eval_funky_fever(&mut frame, phase_idx, phase_t, entered_phase),
            GearKind::BananaPeelBelt => {
                eval_slip_n_slide(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::BowlingHelmet => {
                eval_ferret_strike(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::GravityBoots => {
                eval_stomp_quake(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::ShrinkRayGoggles => {
                eval_shrinky_zapper(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::TornadoTail => {
                eval_ferret_twister(&mut frame, phase_idx, phase_t, entered_phase)
            }
            GearKind::FerretzillaHood
            | GearKind::MimeBeret
            | GearKind::PsiCraneVisor
            | GearKind::CryoBreathMask
            | GearKind::MassScramblerMonocle
            | GearKind::BubbleWandRing
            | GearKind::RedDotSpecs
            | GearKind::HoloHamsterPack
            | GearKind::WhoopeeCushionPack
            | GearKind::VendingMachinePack
            | GearKind::MachSneakers
            | GearKind::TectonicGreaves
            | GearKind::ClownShoes
            | GearKind::SnapBrickSlippers
            | GearKind::RoombaPaws
            | GearKind::ShoelaceSneakers
            | GearKind::WormholeWand
            | GearKind::MjolnirHammer
            | GearKind::KatamariCone
            | GearKind::CheckoutScanner => {
                eval_pack2_preview(&mut frame, phase_idx, phase_t, entered_phase)
            }
            // Pack 3A (`50..75`) and Pack 3B (`75..100`) return early above via
            // `eval_pack3a_preview` / `eval_pack3b_preview`.
            GearKind::NanoNoodleHelmet
            | GearKind::ShadowDookHeadband
            | GearKind::TeslaStaticHelmet
            | GearKind::RoosterCrown
            | GearKind::PinataSombrero
            | GearKind::ConductorCap
            | GearKind::BeehiveWig
            | GearKind::WifiRouterCrown
            | GearKind::TinfoilHat
            | GearKind::TrafficWardenCap
            | GearKind::QuantumSwapShades
            | GearKind::PhaseShiftVisor
            | GearKind::WatermelonSmile
            | GearKind::PartyKazooMask
            | GearKind::FrogTongueSnout
            | GearKind::SpaghettiMustache
            | GearKind::BedsheetGhostMask
            | GearKind::SnoozeSleepMask
            | GearKind::RingLightShades
            | GearKind::HoaReadingGlasses
            | GearKind::RecallLoopThruster
            | GearKind::ElasticNoodleRig
            | GearKind::JumpPadDispenser
            | GearKind::PocketVoidPack
            | GearKind::PopcornKettlePack
            | GearKind::TubeManPack
            | GearKind::BubbleWrapCape
            | GearKind::EspressoIvPack
            | GearKind::SockThiefCape
            | GearKind::VelvetRopeBelt
            | GearKind::MagClingWalkers
            | GearKind::HorizonFlipperPaws
            | GearKind::ZeroFrictionBooties
            | GearKind::HardLightPaws
            | GearKind::SharkChompSlippers
            | GearKind::JackInBoxClogs
            | GearKind::WaffleIronStompers
            | GearKind::DadSocksSandals
            | GearKind::WetCementBoots
            | GearKind::DiggingPaws
            | GearKind::BoomerangDisc
            | GearKind::HyperWinchCoupler
            | GearKind::HeliumBalloonBunch
            | GearKind::CustardPiePlatter
            | GearKind::RubberChicken
            | GearKind::GiantFoamFinger
            | GearKind::DadBbqTongs
            | GearKind::KaraokeMic
            | GearKind::TaxAuditBriefcase
            | GearKind::EndlessReceipt => {}
            // Pack 4A (`100..125`) and Pack 4B (`125..150`) return early above via
            // `eval_pack4a_preview` / `eval_pack4b_preview`.
            GearKind::PinballBumperCrown
            | GearKind::StormcloudBeanie
            | GearKind::DominoTopHat
            | GearKind::JugglerJesterCap
            | GearKind::CuckooClockHelm
            | GearKind::MoleMinerHelmet
            | GearKind::OrbitalDishBeanie
            | GearKind::PuppeteerBeret
            | GearKind::ChopperBeanie
            | GearKind::VolcanoTikiCrown
            | GearKind::KaleidoscopeGoggles
            | GearKind::XRayBlueprintSpecs
            | GearKind::AuctioneerMonocle
            | GearKind::PeriscopeVisor
            | GearKind::Cinema3DGlasses
            | GearKind::ArcWelderMask
            | GearKind::OperaSniperGlasses
            | GearKind::SudsFoamBeard
            | GearKind::HypnoParadeSpecs
            | GearKind::ThermalLockNvgs
            | GearKind::SeesawPlankPack
            | GearKind::ConveyorBeltPack
            | GearKind::ChromeToasterPack
            | GearKind::StuntKitePack
            | GearKind::ZiplineSpoolPack
            | GearKind::PaintballSentryPack
            | GearKind::StuntRampPack
            | GearKind::BouncyCastlePack
            | GearKind::HotPotatoBombPack
            | GearKind::RailCannonPack
            | GearKind::IceRinkBlades
            | GearKind::SuctionOctoPaws
            | GearKind::QuicksandSandals
            | GearKind::VelcroStackSocks
            | GearKind::MeteorCraterBoots
            | GearKind::TapDanceOxfords
            | GearKind::CoasterLoopSkates
            | GearKind::CircusStiltPaws
            | GearKind::PinballFlipperShoes
            | GearKind::BubbleElevatorBoots
            | GearKind::AnglerFishingRod
            | GearKind::WreckingBallCrane
            | GearKind::CometYoYo
            | GearKind::AlpineCheeseWheel
            | GearKind::BoxingGloveTrap
            | GearKind::MaestroBaton
            | GearKind::PartyDroneRemote
            | GearKind::CartoonPaintRoller
            | GearKind::TitanSlingshot
            | GearKind::ChaosSnowglobe => {}
        }

        clamp_preview_frame(&mut frame);
        frame
    }
}

fn clamp_preview_frame(frame: &mut PreviewFrame) {
    // Guarantee the preview ferret never clips above the 492x264 studio camera frustum, while
    // allowing `MoleMinerHelmet` to dip shallowly into the floor during burrow choreography.
    let min_y_m = if frame.kind == GearKind::MoleMinerHelmet {
        PREVIEW_MIN_FERRET_BURROW_Y_M
    } else {
        0.0
    };
    frame.ferret_pos_m[1] = if frame.ferret_pos_m[1].is_finite() {
        frame.ferret_pos_m[1].clamp(min_y_m, PREVIEW_MAX_FERRET_Y_M)
    } else {
        0.0
    };
    frame.ferret_scale = if frame.ferret_scale.is_finite() {
        frame
            .ferret_scale
            .clamp(PREVIEW_MIN_FERRET_SCALE, PREVIEW_MAX_FERRET_SCALE)
    } else {
        1.0
    };
}

fn phase_index_for_progress(p: f32) -> usize {
    if p < PHASE_1_END_FRAC {
        0
    } else if p < PHASE_2_END_FRAC {
        1
    } else {
        2
    }
}

fn local_phase_t(p: f32, phase_idx: usize) -> f32 {
    match phase_idx {
        0 => (p / PHASE_1_END_FRAC).clamp(0.0, 1.0),
        1 => ((p - PHASE_1_END_FRAC) / (PHASE_2_END_FRAC - PHASE_1_END_FRAC)).clamp(0.0, 1.0),
        _ => ((p - PHASE_2_END_FRAC) / (1.0 - PHASE_2_END_FRAC)).clamp(0.0, 1.0),
    }
}

fn phase_label(kind: GearKind, phase_idx: usize) -> &'static str {
    let labels: [&'static str; 3] = match kind {
        GearKind::RedSoloCup => [
            "1/3: War-dancing to build party hype...",
            "2/3: POP! Confetti shockwave blasts outward!",
            "3/3: Props & bystander bounce in celebration!",
        ],
        GearKind::YellowRollerSkates => [
            "1/3: Crouching into turbo skate stance...",
            "2/3: Carving an S-curve at full drift speed!",
            "3/3: Clutter scattered sideways in your wake!",
        ],
        GearKind::GoldenLadle => [
            "1/3: Play-bow winding up the Golden Ladle...",
            "2/3: 360-degree Grand Slam whirlwind spin!",
            "3/3: Every prop & dummy batted skyward!",
        ],
        GearKind::HardHat => [
            "1/3: Lowering Hard Hat for a bull-rush...",
            "2/3: Wrecking Ram plowing straight across!",
            "3/3: Target dummy bowled cleanly off its feet!",
        ],
        GearKind::SpaceHelmet => [
            "1/3: Pressurizing lunar helmet coils...",
            "2/3: Zero-G Bubble expanding around arena!",
            "3/3: Everything floats & tumbles weightlessly!",
        ],
        GearKind::SodaJetpack => [
            "1/3: Shaking twin two-liter soda thrusters...",
            "2/3: Fizz Boost rocketing sky-high!",
            "3/3: Exhaust blast knocks nearby props wide!",
        ],
        GearKind::CaptainHat => [
            "1/3: Aiming broadside cannon salute...",
            "2/3: Firing iron cannonball salvo across!",
            "3/3: Direct hit—target explodes into tumble!",
        ],
        GearKind::WizardHat => [
            "1/3: Channeling arcane starlight runes...",
            "2/3: BLINK! Teleporting through the vortex!",
            "3/3: Arrival shockwave scatters the crowd!",
        ],
        GearKind::CrownOfChaos => [
            "1/3: Raising royal snout to issue edict...",
            "2/3: Golden Royal Edict sweeping the stage!",
            "3/3: Instant mass panic and rattling props!",
        ],
        GearKind::LaserVisor => [
            "1/3: Locking ruby optics onto target...",
            "2/3: Cyclops Zapper beam firing straight across!",
            "3/3: Target & props blasted cleanly backward!",
        ],
        GearKind::GooglyGlasses => [
            "1/3: Wiggling oversized plastic pupils...",
            "2/3: Hypno-Dook spiral pulling crowd inward!",
            "3/3: Dizzy bystander wobbles right into reach!",
        ],
        GearKind::SnorkelMask => [
            "1/3: Summoning pressurized water ripples...",
            "2/3: Tidal Geyser erupting sky-high!",
            "3/3: Ferret & clutter surf the water spout!",
        ],
        GearKind::RubberDuckFloatie => [
            "1/3: Inflating squeaky elastic armor...",
            "2/3: SQUEAK! Mega Bounce pulse expanding!",
            "3/3: Everything ricochets like a pinball!",
        ],
        GearKind::MagnetPack => [
            "1/3: Powering up horseshoe electromagnet...",
            "2/3: Ferret Singularity orbiting all clutter!",
            "3/3: Finale polarity flip flings the swarm!",
        ],
        GearKind::GliderWings => [
            "1/3: Spreading canvas wings on updraft...",
            "2/3: Thermal Soar banking smoothly overhead!",
            "3/3: Wing wake scatters startled spectators!",
        ],
        GearKind::SpringBoots => [
            "1/3: Compressing four mega coil springs...",
            "2/3: Vaulting sky-high with mid-air flip!",
            "3/3: POGO SLAM! Touchdown crater shockwave!",
        ],
        GearKind::MoonFlippers => [
            "1/3: Coiling flippers for aquatic launch...",
            "2/3: Hydro Dash jetting across at full thrust!",
            "3/3: Splash wake bowls props and bystander!",
        ],
        GearKind::LeafBlower => [
            "1/3: Revving two-stroke blower turbine...",
            "2/3: Sustained Gale Force wind cone blasting!",
            "3/3: Clutter & dummy swept clear off stage!",
        ],
        GearKind::TubaHorn => [
            "1/3: Taking a massive deep breath...",
            "2/3: BWAAAMP! Brass cone shockwave blasts!",
            "3/3: Acoustic boom flips target backward!",
        ],
        GearKind::GrapplePlunger => [
            "1/3: Lining up tactical rubber plunger...",
            "2/3: THWACK! Suction tether latches on!",
            "3/3: YOINK! Target yanked right across stage!",
        ],
        GearKind::ChronoGoggles => [
            "1/3: Shifting world time down to 0.22x slow-mo!",
            "2/3: BULLET TIME! Ferret zooms at full 1.0x speed!",
            "3/3: Time snaps back—slow-mo hits rocket away!",
        ],
        GearKind::ChronoStopwatch => [
            "1/3: CLICK! Time Freeze halts the entire world!",
            "2/3: Stacking deferred whacks on frozen targets!",
            "3/3: RESUME! Queued hits detonate ALL AT ONCE!",
        ],
        GearKind::SplatienBlaster => [
            "1/3: Aiming Splatien Blaster at targets...",
            "2/3: 3 cute neon Splatiens stick & wiggle on!",
            "3/3: [H] CHAIN POP! Sticky octopuses detonate!",
        ],
        GearKind::FireworksPack => [
            "1/3: Lighting fuses on 5 festival bottle-rockets...",
            "2/3: WHOOSH! Wild spiraling skyrockets streak!",
            "3/3: BOOM! Multi-color chaos fireworks burst!",
        ],
        GearKind::DiscoAfro => [
            "1/3: Dropping the 13 m rainbow disco floor...",
            "2/3: FUNKY FEVER! Crowd boogies & props hop!",
            "3/3: BEAT DROP! Disco pop launches everyone!",
        ],
        GearKind::BananaPeelBelt => [
            "1/3: Dropping 4 giant banana peels & hopping!",
            "2/3: WHOOPS! Bystander slips in cartoon spin!",
            "3/3: Wipeout! Peels send clutter skidding wide!",
        ],
        GearKind::BowlingHelmet => [
            "1/3: Curling into 16-lb Bowling Helmet shell...",
            "2/3: FERRET STRIKE! Turbo roll plows the pins!",
            "3/3: STRIKE! Props & bystander scatter cleanly!",
        ],
        GearKind::GravityBoots => [
            "1/3: Charging lead-core seismic Gravity Boots...",
            "2/3: PULSE 1! Seismic stomp lifts targets 4 m up!",
            "3/3: PULSE 2! Delayed shockwave slams outward!",
        ],
        GearKind::ShrinkRayGoggles => [
            "1/3: Calibrating emerald Shrink Ray optics...",
            "2/3: ZZZAP! 18 m beam miniaturizes targets to 0.4x!",
            "3/3: SQUEAK! Pocket-sized toy crowd scatters!",
        ],
        GearKind::TornadoTail => [
            "1/3: Spinning Tornado Tail into a cyclone...",
            "2/3: FERRET TWISTER! Funnel whips targets upward!",
            "3/3: SKY FLING! Cyclone ejects the swarm high!",
        ],
        GearKind::FerretzillaHood
        | GearKind::MimeBeret
        | GearKind::PsiCraneVisor
        | GearKind::CryoBreathMask
        | GearKind::MassScramblerMonocle
        | GearKind::BubbleWandRing
        | GearKind::RedDotSpecs
        | GearKind::HoloHamsterPack
        | GearKind::WhoopeeCushionPack
        | GearKind::VendingMachinePack
        | GearKind::MachSneakers
        | GearKind::TectonicGreaves
        | GearKind::ClownShoes
        | GearKind::SnapBrickSlippers
        | GearKind::RoombaPaws
        | GearKind::ShoelaceSneakers
        | GearKind::WormholeWand
        | GearKind::MjolnirHammer
        | GearKind::KatamariCone
        | GearKind::CheckoutScanner => pack2_phase_labels(kind),
        GearKind::NanoNoodleHelmet
        | GearKind::ShadowDookHeadband
        | GearKind::TeslaStaticHelmet
        | GearKind::RoosterCrown
        | GearKind::PinataSombrero
        | GearKind::ConductorCap
        | GearKind::BeehiveWig
        | GearKind::WifiRouterCrown
        | GearKind::TinfoilHat
        | GearKind::TrafficWardenCap
        | GearKind::QuantumSwapShades
        | GearKind::PhaseShiftVisor
        | GearKind::WatermelonSmile
        | GearKind::PartyKazooMask
        | GearKind::FrogTongueSnout
        | GearKind::SpaghettiMustache
        | GearKind::BedsheetGhostMask
        | GearKind::SnoozeSleepMask
        | GearKind::RingLightShades
        | GearKind::HoaReadingGlasses
        | GearKind::RecallLoopThruster
        | GearKind::ElasticNoodleRig
        | GearKind::JumpPadDispenser
        | GearKind::PocketVoidPack
        | GearKind::PopcornKettlePack => pack3a_phase_labels(kind).unwrap_or([
            "1/3: Charging...",
            "2/3: Triggering...",
            "3/3: Chaos!",
        ]),
        GearKind::TubeManPack
        | GearKind::BubbleWrapCape
        | GearKind::EspressoIvPack
        | GearKind::SockThiefCape
        | GearKind::VelvetRopeBelt
        | GearKind::MagClingWalkers
        | GearKind::HorizonFlipperPaws
        | GearKind::ZeroFrictionBooties
        | GearKind::HardLightPaws
        | GearKind::SharkChompSlippers
        | GearKind::JackInBoxClogs
        | GearKind::WaffleIronStompers
        | GearKind::DadSocksSandals
        | GearKind::WetCementBoots
        | GearKind::DiggingPaws
        | GearKind::BoomerangDisc
        | GearKind::HyperWinchCoupler
        | GearKind::HeliumBalloonBunch
        | GearKind::CustardPiePlatter
        | GearKind::RubberChicken
        | GearKind::GiantFoamFinger
        | GearKind::DadBbqTongs
        | GearKind::KaraokeMic
        | GearKind::TaxAuditBriefcase
        | GearKind::EndlessReceipt => pack3b_phase_labels(kind).unwrap_or([
            "1/3: Charging...",
            "2/3: Triggering...",
            "3/3: Chaos!",
        ]),
        GearKind::PinballBumperCrown
        | GearKind::StormcloudBeanie
        | GearKind::DominoTopHat
        | GearKind::JugglerJesterCap
        | GearKind::CuckooClockHelm
        | GearKind::MoleMinerHelmet
        | GearKind::OrbitalDishBeanie
        | GearKind::PuppeteerBeret
        | GearKind::ChopperBeanie
        | GearKind::VolcanoTikiCrown
        | GearKind::KaleidoscopeGoggles
        | GearKind::XRayBlueprintSpecs
        | GearKind::AuctioneerMonocle
        | GearKind::PeriscopeVisor
        | GearKind::Cinema3DGlasses
        | GearKind::ArcWelderMask
        | GearKind::OperaSniperGlasses
        | GearKind::SudsFoamBeard
        | GearKind::HypnoParadeSpecs
        | GearKind::ThermalLockNvgs
        | GearKind::SeesawPlankPack
        | GearKind::ConveyorBeltPack
        | GearKind::ChromeToasterPack
        | GearKind::StuntKitePack
        | GearKind::ZiplineSpoolPack => pack4a_phase_labels(kind).unwrap_or([
            "1/3: Charging...",
            "2/3: Triggering...",
            "3/3: Chaos!",
        ]),
        GearKind::PaintballSentryPack
        | GearKind::StuntRampPack
        | GearKind::BouncyCastlePack
        | GearKind::HotPotatoBombPack
        | GearKind::RailCannonPack
        | GearKind::IceRinkBlades
        | GearKind::SuctionOctoPaws
        | GearKind::QuicksandSandals
        | GearKind::VelcroStackSocks
        | GearKind::MeteorCraterBoots
        | GearKind::TapDanceOxfords
        | GearKind::CoasterLoopSkates
        | GearKind::CircusStiltPaws
        | GearKind::PinballFlipperShoes
        | GearKind::BubbleElevatorBoots
        | GearKind::AnglerFishingRod
        | GearKind::WreckingBallCrane
        | GearKind::CometYoYo
        | GearKind::AlpineCheeseWheel
        | GearKind::BoxingGloveTrap
        | GearKind::MaestroBaton
        | GearKind::PartyDroneRemote
        | GearKind::CartoonPaintRoller
        | GearKind::TitanSlingshot
        | GearKind::ChaosSnowglobe => pack4b_phase_labels(kind).unwrap_or([
            "1/3: Charging...",
            "2/3: Triggering...",
            "3/3: Chaos!",
        ]),
    };
    labels[phase_idx.min(2)]
}

pub(super) const RADIAL_PROP_REST: [[f32; 3]; PREVIEW_PROP_COUNT] = [
    [-1.05, 0.0, 0.52],
    [1.05, 0.0, 0.56],
    [-0.95, 0.0, -0.58],
    [0.95, 0.0, -0.54],
];

pub(super) const RIGHT_SIDE_PROP_REST: [[f32; 3]; PREVIEW_PROP_COUNT] = [
    [0.32, 0.0, 0.52],
    [0.68, 0.0, -0.46],
    [1.04, 0.0, 0.56],
    [1.36, 0.0, -0.44],
];

fn radial_rest_props() -> [PreviewPropPose; PREVIEW_PROP_COUNT] {
    std::array::from_fn(|i| PreviewPropPose {
        pos_m: RADIAL_PROP_REST[i],
        rot_euler_rad: [0.0, i as f32 * 0.7, 0.0],
        scale: 1.0,
        visible: true,
    })
}

pub(super) fn right_side_rest_props() -> [PreviewPropPose; PREVIEW_PROP_COUNT] {
    std::array::from_fn(|i| PreviewPropPose {
        pos_m: RIGHT_SIDE_PROP_REST[i],
        rot_euler_rad: [0.0, i as f32 * 0.6, 0.0],
        scale: 1.0,
        visible: true,
    })
}

#[inline]
pub(super) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
pub(super) fn ease_out(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u
}

#[inline]
pub(super) fn shake_pulse(t: f32, amp_m: f32) -> [f32; 3] {
    let decay = (1.0 - t.clamp(0.0, 1.0)).powi(2) * amp_m;
    [
        (t * 44.0).sin() * decay,
        (t * 57.0).cos() * decay * 0.8,
        0.0,
    ]
}

fn eval_party_popper(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::RedSoloCup.accent_rgb();
    f.ferret_yaw_rad = 0.25 + (f.cycle_time_secs * 1.4).sin() * 0.2;
    f.dummy.pos_m = [1.32, 0.0, 0.10];
    match phase {
        0 => {
            f.ferret_anim_input.dook_timer_secs = 0.45 * (1.0 - t);
            f.ferret_pos_m = [0.0, (t * PI).sin() * 0.14, 0.0];
        }
        1 => {
            f.ferret_anim_input.dook_timer_secs = 0.55;
            f.ferret_pos_m = [0.0, (t * PI).sin() * 0.34, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.18, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.95, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.045);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.55, 0.0],
                    color_rgb: accent,
                    count: 18,
                    speed_mps: 4.5,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let out = ease_out(t);
                prop.pos_m = [
                    base[0] * (1.0 + out * 0.55),
                    (t * PI).sin() * (0.75 + i as f32 * 0.12),
                    base[2] * (1.0 + out * 0.55),
                ];
                prop.rot_euler_rad = [t * 4.5, t * 3.0 + i as f32, -t * 3.8];
            }
            f.dummy.pos_m = [1.32 + ease_out(t) * 0.38, (t * PI).sin() * 0.55, 0.10];
            f.dummy.lean_rad = -0.55 * (t * PI).sin();
            f.dummy.panicked = true;
        }
        _ => {
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let settle = 1.0 - ease_out(t) * 0.35;
                prop.pos_m = [
                    base[0] * (1.0 + 0.55 * settle),
                    ((1.0 - t) * PI).sin().abs() * 0.18,
                    base[2] * (1.0 + 0.55 * settle),
                ];
                prop.rot_euler_rad = [1.2 * settle, i as f32, -0.8 * settle];
            }
            f.dummy.pos_m = [1.62, ((t * TAU).sin().abs()) * 0.18, 0.10];
            f.dummy.panicked = true;
        }
    }
}

fn eval_turbo_carve(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::YellowRollerSkates.accent_rgb();
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.28, 0.0, 0.05];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.30, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = true;
        }
        1 => {
            let x = lerp(-1.30, 1.18, ease_out(t));
            let z = (t * TAU).sin() * 0.58;
            let slope = (t * TAU).cos() * 0.45;
            f.ferret_pos_m = [x, 0.0, z];
            f.ferret_yaw_rad = FRAC_PI_2 - slope * 0.55;
            f.ferret_roll_rad = -slope * 0.52;
            f.ferret_anim_input.horiz_speed_mps = 14.0;
            f.ferret_anim_input.is_sprinting = true;
            f.ferret_anim_input.turn_rate_rad_s = -slope * 5.0;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-1.1, 0.15, 0.0],
                    color_rgb: accent,
                    count: 14,
                    speed_mps: 3.6,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let hit = ((t - 0.25 - i as f32 * 0.10) / 0.55).clamp(0.0, 1.0);
                if hit > 0.0 {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        base[0] + hit * 0.48,
                        (hit * PI).sin() * 0.65,
                        base[2] + side * hit * 0.62,
                    ];
                    prop.rot_euler_rad = [hit * 5.0, hit * 2.5, side * hit * 4.5];
                }
            }
            let d_hit = ((t - 0.62) / 0.38).clamp(0.0, 1.0);
            if d_hit > 0.0 {
                f.dummy.pos_m = [1.28 + d_hit * 0.48, (d_hit * PI).sin() * 0.45, 0.25 * d_hit];
                f.dummy.lean_rad = -0.65 * d_hit;
                f.dummy.panicked = true;
            }
        }
        _ => {
            f.ferret_pos_m = [1.18, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.4;
            f.ferret_anim_input.just_startled = entered;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.48, 0.0, base[2] + side * 0.62];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.1];
            }
            f.dummy.pos_m = [1.74, 0.0, 0.25];
            f.dummy.lean_rad = -0.65 * (1.0 - t * 0.5);
            f.dummy.panicked = true;
        }
    }
}

fn eval_grand_slam_whack(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::GoldenLadle.accent_rgb();
    f.dummy.pos_m = [1.18, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_yaw_rad = FRAC_PI_2 - 0.3;
            f.ferret_anim_input.attack_timer_secs = 0.28;
            f.gear_attack_timer_secs = 0.22;
        }
        1 => {
            f.ferret_yaw_rad = FRAC_PI_2 - 0.3 + t * TAU * 1.5;
            f.ferret_pos_m = [0.0, (t * PI).sin() * 0.26, 0.0];
            f.ferret_anim_input.attack_timer_secs = 0.34 * (1.0 - t * 0.4);
            f.gear_attack_timer_secs = 0.34;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.32, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.85, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.06);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.42, 0.0],
                    color_rgb: accent,
                    count: 16,
                    speed_mps: 5.0,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let o = ease_out(t);
                prop.pos_m = [
                    base[0] * (1.0 + o * 0.72),
                    (t * PI).sin() * 1.10,
                    base[2] * (1.0 + o * 0.72),
                ];
                prop.rot_euler_rad = [t * 7.2, t * 5.4, -t * 6.0];
            }
            f.dummy.pos_m = [1.18 + ease_out(t) * 0.68, (t * PI).sin() * 0.95, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 2.2];
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_yaw_rad = FRAC_PI_2 - 0.2;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.72, 0.0, base[2] * 1.72];
                prop.rot_euler_rad = [1.5, i as f32, -1.2];
            }
            f.dummy.pos_m = [1.86, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.45];
            f.dummy.panicked = true;
        }
    }
}

fn eval_wrecking_ram(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::HardHat.accent_rgb();
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.08, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.35, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = 0.22;
            f.ferret_anim_input.is_crouching = true;
        }
        1 => {
            let x = lerp(-1.35, 1.15, ease_out(t));
            f.ferret_pos_m = [x, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = 0.28;
            f.ferret_anim_input.horiz_speed_mps = 16.0;
            f.ferret_anim_input.is_sprinting = true;
            let hit_t = ((t - 0.45) / 0.55).clamp(0.0, 1.0);
            if hit_t > 0.0 {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.95, 0.45, 0.0];
                f.vfx.ring_radius_m = lerp(0.25, 1.55, hit_t);
                f.vfx.ring_color_rgb = accent;
                f.camera_shake_m = shake_pulse(hit_t, 0.085);
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.95, 0.48, 0.0],
                    color_rgb: accent,
                    count: 16,
                    speed_mps: 5.5,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let u = ((t - 0.28 - i as f32 * 0.08) / 0.65).clamp(0.0, 1.0);
                prop.pos_m = [
                    base[0] + u * 0.82,
                    (u * PI).sin() * 0.92,
                    base[2] + side * u * 0.55,
                ];
                prop.rot_euler_rad = [u * 5.0, i as f32, -u * 6.2];
            }
            if hit_t > 0.0 {
                f.dummy.pos_m = [1.08 + hit_t * 0.95, (hit_t * PI).sin() * 1.15, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -hit_t * 2.5];
                f.dummy.panicked = true;
            }
        }
        _ => {
            f.ferret_pos_m = [1.15, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.25;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.82, 0.0, base[2] + side * 0.55];
                prop.rot_euler_rad = [1.5, i as f32, -1.5];
            }
            f.dummy.pos_m = [2.03, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_zero_g_bubble(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::SpaceHelmet.accent_rgb();
    f.ferret_yaw_rad = 0.22;
    f.dummy.pos_m = [1.22, 0.0, 0.05];
    match phase {
        0 => {
            f.ferret_anim_input.is_crouching = true;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.0, 0.50, 0.0];
            f.vfx.dome_radius_m = lerp(0.18, 0.55, t);
            f.vfx.dome_color_rgb = accent;
        }
        1 => {
            let lift = ease_out(t);
            f.ferret_pos_m = [0.0, lift * 0.72 + (t * TAU).sin() * 0.07, 0.0];
            f.ferret_pitch_rad = (t * PI).sin() * 0.20;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.vert_vel_mps = 3.5;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.0, 0.78, 0.0];
            f.vfx.dome_radius_m = lerp(0.55, 1.92, lift);
            f.vfx.dome_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.55, 0.0],
                    color_rgb: accent,
                    count: 14,
                    speed_mps: 2.8,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 - lift * 0.10),
                    lift * (0.85 + (i as f32) * 0.16) + (t * 4.0 + i as f32).sin() * 0.10,
                    base[2],
                ];
                prop.rot_euler_rad = [t * 2.2 + i as f32, t * 1.8, t * 2.6];
            }
            f.dummy.pos_m = [1.22, lift * 0.92 + (t * 3.0).sin() * 0.08, 0.05];
            f.dummy.rot_euler_rad = [t * 1.4, -FRAC_PI_2, (t * 2.5).sin() * 0.65];
            f.dummy.panicked = true;
        }
        _ => {
            let fade = 1.0 - t;
            f.ferret_pos_m = [0.0, fade * 0.72, 0.0];
            f.ferret_anim_input.on_floor = fade < 0.12;
            f.vfx.dome_visible = fade > 0.08;
            f.vfx.dome_center_m = [0.0, 0.78, 0.0];
            f.vfx.dome_radius_m = 1.92 * (0.4 + 0.6 * fade);
            f.vfx.dome_color_rgb = accent;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0], fade * (0.85 + i as f32 * 0.16), base[2]];
                prop.rot_euler_rad = [fade * 2.4, i as f32, fade * 2.0];
            }
            f.dummy.pos_m = [1.22, fade * 0.92, 0.05];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, fade * 0.5];
            f.dummy.panicked = fade > 0.2;
        }
    }
}

fn eval_fizz_boost(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::SodaJetpack.accent_rgb();
    f.dummy.pos_m = [1.26, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35;
            f.ferret_anim_input.is_crouching = true;
        }
        1 => {
            let h = ease_out(t) * 1.00;
            f.ferret_pos_m = [lerp(-0.25, 0.25, t), h, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35;
            f.ferret_pitch_rad = -0.26;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.jetpack_active = true;
            f.ferret_anim_input.vert_vel_mps = 10.0;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.25, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.70, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.055);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.25, 0.20, 0.0],
                    color_rgb: [0.98, 0.95, 0.88],
                    count: 20,
                    speed_mps: 4.8,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let o = ease_out(t);
                prop.pos_m = [
                    base[0] * (1.0 + o * 0.55),
                    (t * PI).sin() * 0.60,
                    base[2] * (1.0 + o * 0.55),
                ];
                prop.rot_euler_rad = [t * 4.2, i as f32, t * 3.8];
            }
            f.dummy.pos_m = [1.26 + ease_out(t) * 0.34, 0.0, 0.0];
            f.dummy.lean_rad = -0.35 * (t * PI).sin();
            f.dummy.panicked = true;
        }
        _ => {
            let y = lerp(1.00, 0.0, ease_out(t));
            f.ferret_pos_m = [lerp(0.25, 0.0, t), y, 0.0];
            f.ferret_anim_input.on_floor = y < 0.08;
            f.ferret_anim_input.jetpack_active = t < 0.45;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.55, 0.0, base[2] * 1.55];
                prop.rot_euler_rad = [0.9, i as f32, 0.8];
            }
            f.dummy.pos_m = [1.60, 0.0, 0.0];
            f.dummy.panicked = true;
        }
    }
}

fn eval_broadside_barrage(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::CaptainHat.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.12, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.10 * t;
        }
        1 => {
            f.vfx.projectile_visible = true;
            let px = lerp(-0.72, 1.12, t);
            let py = 0.52 + (t * PI).sin() * 0.42;
            f.vfx.projectile_pos_m = [px, py, 0.0];
            f.vfx.projectile_radius_m = 0.18;
            f.vfx.projectile_color_rgb = [0.16, 0.18, 0.22];
            f.vfx.cone_visible = t < 0.35;
            f.vfx.cone_origin_m = [-0.72, 0.52, 0.0];
            f.vfx.cone_dir = [1.0, 0.05, 0.0];
            f.vfx.cone_length_m = 0.85;
            f.vfx.cone_radius_m = 0.38;
            f.vfx.cone_color_rgb = [1.0, 0.68, 0.22];
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.68, 0.52, 0.0],
                    color_rgb: [1.0, 0.72, 0.28],
                    count: 14,
                    speed_mps: 4.5,
                    size_m: 0.14,
                });
            }
            f.ferret_pos_m = [-1.22 - (1.0 - t) * 0.14, 0.0, 0.0];
        }
        _ => {
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.12, 0.25, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.55, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.085);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.12, 0.48, 0.0],
                    color_rgb: [1.0, 0.58, 0.18],
                    count: 20,
                    speed_mps: 5.8,
                    size_m: 0.15,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let o = ease_out(t);
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + o * 0.58,
                    (t * PI).sin() * 1.05,
                    base[2] + side * o * 0.65,
                ];
                prop.rot_euler_rad = [t * 6.0, i as f32, -t * 5.2];
            }
            f.dummy.pos_m = [1.12 + ease_out(t) * 0.78, (t * PI).sin() * 1.25, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 2.8];
            f.dummy.panicked = true;
        }
    }
}

fn eval_arcane_blink(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::WizardHat.accent_rgb();
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.22, 0.0, 0.05];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.18, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.18, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.95, 0.22, t);
            f.vfx.ring_color_rgb = accent;
        }
        1 => {
            let blinked = t >= 0.22;
            if blinked {
                let bt = ((t - 0.22) / 0.78).clamp(0.0, 1.0);
                let out = ease_out(bt);
                f.ferret_pos_m = [0.40, (bt * PI).sin() * 0.24, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2 - 0.35;
                f.vfx.dome_visible = true;
                f.vfx.dome_center_m = [0.40, 0.50, 0.0];
                f.vfx.dome_radius_m = lerp(0.55, 1.35, out);
                f.vfx.dome_color_rgb = accent;
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.40, 0.20, 0.0];
                f.vfx.ring_radius_m = lerp(0.45, 1.75, out);
                f.vfx.ring_color_rgb = accent;
                f.camera_shake_m = shake_pulse(bt, 0.055);
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        base[0] + out * 0.36,
                        (bt * PI).sin() * 0.70,
                        base[2] + side * out * 0.44,
                    ];
                    prop.rot_euler_rad = [bt * 3.8, i as f32, bt * 3.4];
                }
                f.dummy.pos_m = [1.22 + out * 0.38, (bt * PI).sin() * 0.56, 0.05];
                f.dummy.lean_rad = -0.45 * out;
                f.dummy.panicked = true;
            } else {
                f.ferret_pos_m = [-1.18, 0.16, 0.0];
                f.vfx.projectile_visible = true;
                f.vfx.projectile_pos_m = [lerp(-1.18, 0.40, t / 0.22), 0.55, 0.0];
                f.vfx.projectile_radius_m = 0.22;
                f.vfx.projectile_color_rgb = accent;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.40, 0.48, 0.0],
                    color_rgb: accent,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.13,
                });
            }
        }
        _ => {
            f.ferret_pos_m = [0.40, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.45;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.40, 0.20, 0.0];
            f.vfx.ring_radius_m = lerp(0.50, 1.95, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.40, 0.45, 0.0],
                    color_rgb: [0.95, 0.80, 1.0],
                    count: 18,
                    speed_mps: 5.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let o = lerp(0.36, 0.62, ease_out(t));
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + o,
                    ((1.0 - t) * PI * 0.5).sin() * 0.32,
                    base[2] + side * lerp(0.44, 0.68, ease_out(t)),
                ];
                prop.rot_euler_rad = [3.8 + t * 1.8, i as f32, 3.4 + t * 1.6];
            }
            f.dummy.pos_m = [
                1.22 + lerp(0.38, 0.64, ease_out(t)),
                ((1.0 - t) * PI * 0.5).sin() * 0.28,
                0.05,
            ];
            f.dummy.panicked = true;
        }
    }
}

fn eval_royal_edict(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::CrownOfChaos.accent_rgb();
    f.ferret_yaw_rad = 0.15;
    f.dummy.pos_m = [1.25, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.18 * t;
            f.ferret_pos_m = [0.0, 0.06 * t, 0.0];
        }
        1 => {
            f.ferret_anim_input.dook_timer_secs = 0.50;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 2.15, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.05);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.62, 0.0],
                    color_rgb: accent,
                    count: 18,
                    speed_mps: 4.6,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + ease_out(t) * 0.35),
                    (t * TAU).sin().abs() * 0.36,
                    base[2] * (1.0 + ease_out(t) * 0.35),
                ];
                prop.rot_euler_rad = [
                    (t * 8.0).sin() * 0.5,
                    i as f32 + t * 4.0,
                    (t * 7.0).cos() * 0.5,
                ];
            }
            f.dummy.pos_m = [
                1.25 + t * 0.45,
                (t * TAU * 1.5).sin().abs() * 0.52,
                (t * TAU).sin() * 0.35,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, 0.0];
            f.dummy.panicked = true;
        }
        _ => {
            f.dummy.pos_m = [
                1.70,
                (t * TAU * 2.0).sin().abs() * 0.42,
                (t * PI).sin() * 0.45,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 1.5, 0.2 * (t * 14.0).sin()];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.35, 0.0, base[2] * 1.35];
            }
        }
    }
}

fn eval_cyclops_zapper(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::LaserVisor.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.08 * t;
            f.vfx.beam_visible = t > 0.65;
            f.vfx.beam_start_m = [-0.82, 0.56, 0.0];
            f.vfx.beam_end_m = [-0.52, 0.56, 0.0];
            f.vfx.beam_radius_m = 0.025;
            f.vfx.beam_color_rgb = accent;
        }
        1 => {
            let sweep_z = (t * PI).sin() * 0.24;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.82, 0.56, 0.0];
            f.vfx.beam_end_m = [1.95, 0.56, sweep_z];
            f.vfx.beam_radius_m = 0.075 + (t * 28.0).sin().abs() * 0.025;
            f.vfx.beam_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.045);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.14, 0.56, 0.0],
                    color_rgb: accent,
                    count: 18,
                    speed_mps: 5.5,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let o = ease_out(t);
                prop.pos_m = [base[0] + o * 0.72, (t * PI).sin() * 0.68, base[2]];
                prop.rot_euler_rad = [t * 5.0, i as f32, -t * 6.5];
            }
            f.dummy.pos_m = [
                1.14 + ease_out(t) * 0.76,
                (t * PI).sin() * 0.78,
                sweep_z * 0.4,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -ease_out(t) * 1.9];
            f.dummy.panicked = true;
        }
        _ => {
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + 0.72, 0.0, base[2]];
                prop.rot_euler_rad = [1.2, i as f32, -1.5];
            }
            f.dummy.pos_m = [1.90, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.5];
            f.dummy.panicked = true;
        }
    }
}

fn eval_hypno_dook(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::GooglyGlasses.accent_rgb();
    f.ferret_yaw_rad = 0.25;
    f.dummy.pos_m = [1.38, 0.0, 0.08];
    match phase {
        0 => {
            f.ferret_anim_input.dook_timer_secs = 0.48;
            f.ferret_roll_rad = (t * TAU * 2.0).sin() * 0.18;
        }
        1 => {
            f.ferret_anim_input.dook_timer_secs = 0.55;
            f.ferret_yaw_rad = 0.25 + (t * TAU).sin() * 0.55;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.30, 0.0];
            // Contracting hypnotic spiral ring pulling inward!
            f.vfx.ring_radius_m = lerp(1.90, 0.35, t);
            f.vfx.ring_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.55, 0.0],
                    color_rgb: accent,
                    count: 14,
                    speed_mps: 3.4,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let ang = t * 2.4;
                let (s, c) = ang.sin_cos();
                let shrink = lerp(1.0, 0.48, ease_out(t));
                prop.pos_m = [
                    (base[0] * c - base[2] * s) * shrink,
                    (t * PI).sin() * 0.32,
                    (base[0] * s + base[2] * c) * shrink,
                ];
                prop.rot_euler_rad = [0.0, t * 6.0 + i as f32, (t * 8.0).sin() * 0.4];
            }
            f.dummy.pos_m = [
                lerp(1.38, 0.72, ease_out(t)),
                (t * TAU).sin().abs() * 0.22,
                (t * TAU).sin() * 0.32,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 2.0, (t * 10.0).sin() * 0.38];
            f.dummy.panicked = true;
        }
        _ => {
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 0.48, 0.0, base[2] * 0.48];
                prop.rot_euler_rad = [0.0, i as f32 + t * 3.0, 0.25 * (t * 9.0).sin()];
            }
            f.dummy.pos_m = [0.72, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, 0.35 * (t * 10.0).sin()];
            f.dummy.panicked = true;
        }
    }
}

fn eval_tidal_geyser(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::SnorkelMask.accent_rgb();
    f.ferret_yaw_rad = 0.28;
    f.dummy.pos_m = [1.18, 0.0, 0.0];
    match phase {
        0 => {
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.05, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.15, t);
            f.vfx.ring_color_rgb = accent;
            f.ferret_anim_input.in_water = true;
        }
        1 => {
            let h = (t * PI).sin() * 1.00;
            f.ferret_pos_m = [0.0, h, 0.0];
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.vert_vel_mps = 10.0 * (1.0 - t);
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [0.0, 0.0, 0.0];
            f.vfx.cone_dir = [0.0, 1.0, 0.0];
            f.vfx.cone_length_m = lerp(0.35, 1.35, ease_out(t));
            f.vfx.cone_radius_m = 0.56;
            f.vfx.cone_color_rgb = accent;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(0.45, 1.80, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.055);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.30, 0.0],
                    color_rgb: [0.72, 0.96, 1.0],
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + t * 0.25),
                    (t * PI).sin() * 0.95,
                    base[2] * (1.0 + t * 0.25),
                ];
                prop.rot_euler_rad = [t * 4.5, i as f32, t * 5.0];
            }
            f.dummy.pos_m = [1.18 + t * 0.28, (t * PI).sin() * 0.88, 0.0];
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_pos_m = [0.0, ((1.0 - t) * PI * 0.5).sin() * 0.35, 0.0];
            f.ferret_anim_input.on_floor = t > 0.35;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.25, 0.0, base[2] * 1.25];
            }
            f.dummy.pos_m = [1.46, 0.0, 0.0];
            f.dummy.panicked = true;
        }
    }
}

fn eval_mega_bounce(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::RubberDuckFloatie.accent_rgb();
    f.ferret_yaw_rad = 0.22;
    f.dummy.pos_m = [1.22, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_anim_input.is_crouching = true;
        }
        1 => {
            let b1 = (t * TAU).sin().abs();
            f.ferret_pos_m = [0.0, b1 * 0.92, 0.0];
            f.ferret_anim_input.on_floor = b1 < 0.08;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.85, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.045);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.35, 0.0],
                    color_rgb: accent,
                    count: 16,
                    speed_mps: 4.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let hb = ((t * 2.5 + i as f32 * 0.22) * PI).sin().abs();
                prop.pos_m = [
                    base[0] * (1.0 + t * 0.45),
                    hb * 0.95,
                    base[2] * (1.0 + t * 0.45),
                ];
                prop.rot_euler_rad = [t * 5.0, i as f32, -t * 4.5];
            }
            let db = (t * 2.5 * PI).sin().abs();
            f.dummy.pos_m = [1.22 + t * 0.42, db * 0.88, 0.0];
            f.dummy.panicked = true;
        }
        _ => {
            let damp = 1.0 - t;
            f.ferret_pos_m = [0.0, (t * TAU).sin().abs() * 0.45 * damp, 0.0];
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * 1.45,
                    (t * TAU).sin().abs() * 0.35 * damp,
                    base[2] * 1.45,
                ];
            }
            f.dummy.pos_m = [1.64, (t * TAU).sin().abs() * 0.30 * damp, 0.0];
            f.dummy.panicked = true;
        }
    }
}

fn eval_ferret_singularity(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::MagnetPack.accent_rgb();
    f.ferret_yaw_rad = 0.25;
    f.dummy.pos_m = [1.35, 0.0, 0.0];
    match phase {
        0 => {
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.0, 0.55, 0.0];
            f.vfx.dome_radius_m = lerp(0.25, 0.85, t);
            f.vfx.dome_color_rgb = accent;
        }
        1 => {
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.0, 0.72, 0.0];
            f.vfx.dome_radius_m = 1.10 + (t * 16.0).sin() * 0.06;
            f.vfx.dome_color_rgb = accent;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.72, 0.0];
            f.vfx.ring_radius_m = 1.28;
            f.vfx.ring_color_rgb = accent;
            f.ferret_pos_m = [0.0, 0.14 + (t * 8.0).sin() * 0.04, 0.0];
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = t * TAU * 1.8 + (i as f32) * FRAC_PI_2;
                let r = lerp(1.30, 0.92, ease_out(t));
                prop.pos_m = [
                    ang.cos() * r,
                    0.65 + (ang * 2.0).sin() * 0.22,
                    ang.sin() * r,
                ];
                prop.rot_euler_rad = [t * 7.0, ang, t * 5.0];
            }
            let dang = t * TAU * 1.4;
            let dr = lerp(1.35, 1.05, ease_out(t));
            f.dummy.pos_m = [dang.cos() * dr, 0.68, dang.sin() * dr];
            f.dummy.rot_euler_rad = [0.4, -dang, 0.6];
            f.dummy.panicked = true;
        }
        _ => {
            // Polarity flip fling!
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.65, 0.0];
            f.vfx.ring_radius_m = lerp(0.55, 2.25, ease_out(t));
            f.vfx.ring_color_rgb = [1.0, 0.35, 0.30];
            f.camera_shake_m = shake_pulse(t, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.65, 0.0],
                    color_rgb: accent,
                    count: 22,
                    speed_mps: 6.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = (i as f32) * FRAC_PI_2 + 0.4;
                let r = lerp(0.92, 2.10, ease_out(t));
                prop.pos_m = [
                    ang.cos() * r,
                    (1.0 - t) * 0.95 + (t * PI).sin() * 0.55,
                    ang.sin() * r,
                ];
                prop.rot_euler_rad = [t * 9.0, ang, -t * 7.5];
            }
            f.dummy.pos_m = [lerp(1.05, 2.05, ease_out(t)), (t * PI).sin() * 1.05, 0.15];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 2.6];
            f.dummy.panicked = true;
        }
    }
}

fn eval_thermal_soar(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::GliderWings.accent_rgb();
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.18, 0.0, 0.15];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.25, lerp(0.0, 0.98, ease_out(t)), 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = -0.35 * (1.0 - t);
            f.ferret_anim_input.on_floor = t < 0.15;
            f.ferret_anim_input.vert_vel_mps = 8.0;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.25, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.20, t);
            f.vfx.ring_color_rgb = accent;
        }
        1 => {
            let x = lerp(-1.25, 1.25, t);
            let y = (lerp(0.98, 0.48, t) + (t * PI).sin() * 0.10).min(0.98);
            let z = (t * PI).sin() * 0.45;
            f.ferret_pos_m = [x, y, z];
            f.ferret_yaw_rad = FRAC_PI_2 - (t * PI).cos() * 0.28;
            f.ferret_pitch_rad = 0.10;
            f.ferret_roll_rad = -(t * PI).sin() * 0.42;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.vert_vel_mps = -1.5;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-1.10, 0.92, 0.0],
                    color_rgb: accent,
                    count: 12,
                    speed_mps: 3.2,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let gust = ((t - 0.35) / 0.65).clamp(0.0, 1.0);
                prop.pos_m = [base[0] + gust * 0.36, (gust * PI).sin() * 0.32, base[2]];
                prop.rot_euler_rad = [0.0, i as f32 + gust * 3.0, -gust * 1.4];
            }
            f.dummy.lean_rad = -0.35 * (t * PI).sin();
            f.dummy.panicked = t > 0.45;
        }
        _ => {
            f.ferret_pos_m = [lerp(1.25, 1.05, t), lerp(0.48, 0.0, ease_out(t)), 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35;
            f.ferret_anim_input.on_floor = t > 0.55;
            f.dummy.panicked = true;
        }
    }
}

fn eval_pogo_slam(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::SpringBoots.accent_rgb();
    f.ferret_yaw_rad = 0.25;
    f.dummy.pos_m = [1.24, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_anim_input.is_crouching = true;
        }
        1 => {
            let y = (t * PI).sin() * 0.95;
            f.ferret_pos_m = [0.0, y, 0.0];
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.air_flipped = t > 0.22 && t < 0.78;
            f.ferret_anim_input.vert_vel_mps = (t * PI).cos() * 11.0;
            // Visible spring-coil launch & slam-target ring directly beneath the flipping ferret.
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.42, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.12, 0.0],
                    color_rgb: accent,
                    count: 14,
                    speed_mps: 3.8,
                    size_m: 0.12,
                });
            }
        }
        _ => {
            f.ferret_pos_m = [0.0, 0.0, 0.0];
            f.ferret_anim_input.just_landed_speed_mps = if entered { 16.0 } else { 0.0 };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 2.15, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.095);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.18, 0.0],
                    color_rgb: accent,
                    count: 22,
                    speed_mps: 5.8,
                    size_m: 0.15,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let o = ease_out(t);
                prop.pos_m = [
                    base[0] * (1.0 + o * 0.65),
                    (t * PI).sin() * 1.25,
                    base[2] * (1.0 + o * 0.65),
                ];
                prop.rot_euler_rad = [t * 7.5, i as f32, -t * 6.0];
            }
            f.dummy.pos_m = [1.24 + ease_out(t) * 0.62, (t * PI).sin() * 1.18, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 2.4];
            f.dummy.panicked = true;
        }
    }
}

fn eval_hydro_dash(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::MoonFlippers.accent_rgb();
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.32, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.in_water = true;
        }
        1 => {
            let x = lerp(-1.32, 1.22, ease_out(t));
            f.ferret_pos_m = [x, 0.14 + (t * PI).sin() * 0.12, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.in_water = true;
            f.ferret_anim_input.horiz_speed_mps = 15.0;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [x - 0.35, 0.25, 0.0];
            f.vfx.cone_dir = [-1.0, 0.08, 0.0];
            f.vfx.cone_length_m = 1.25;
            f.vfx.cone_radius_m = 0.42;
            f.vfx.cone_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-1.15, 0.22, 0.0],
                    color_rgb: [0.68, 0.96, 1.0],
                    count: 16,
                    speed_mps: 4.6,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let u = ((t - 0.22 - i as f32 * 0.09) / 0.65).clamp(0.0, 1.0);
                prop.pos_m = [
                    base[0] + u * 0.68,
                    (u * PI).sin() * 0.72,
                    base[2] + side * u * 0.52,
                ];
                prop.rot_euler_rad = [u * 5.0, i as f32, side * u * 4.5];
            }
            let d = ((t - 0.55) / 0.45).clamp(0.0, 1.0);
            if d > 0.0 {
                f.dummy.pos_m = [1.14 + d * 0.75, (d * PI).sin() * 0.85, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -d * 2.0];
                f.dummy.panicked = true;
            }
        }
        _ => {
            f.ferret_pos_m = [1.22, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.3;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.68, 0.0, base[2] + side * 0.52];
            }
            f.dummy.pos_m = [1.89, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.5];
            f.dummy.panicked = true;
        }
    }
}

fn eval_gale_force(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::LeafBlower.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.20, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.00, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_anim_input.is_crouching = true;
        }
        1 => {
            f.ferret_pos_m = [-1.24 - (t * 28.0).sin() * 0.025, 0.0, 0.0];
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.50, 0.34, 0.0];
            f.vfx.cone_dir = [1.0, 0.02, 0.0];
            f.vfx.cone_length_m = 2.25;
            f.vfx.cone_radius_m = 0.78 + (t * 22.0).sin() * 0.06;
            f.vfx.cone_color_rgb = [0.78, 0.96, 1.0];
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.48, 0.34, 0.0],
                    color_rgb: [0.85, 0.97, 1.0],
                    count: 14,
                    speed_mps: 5.0,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let push = ease_out(t);
                prop.pos_m = [
                    base[0] + push * (0.95 + i as f32 * 0.08),
                    (t * PI).sin() * 0.55 + (t * 10.0 + i as f32).sin().abs() * 0.14,
                    base[2] * (1.0 + push * 0.30),
                ];
                prop.rot_euler_rad = [t * 7.5, i as f32, -t * 8.5];
            }
            f.dummy.pos_m = [1.00 + ease_out(t) * 0.95, (t * PI).sin() * 0.35, 0.0];
            f.dummy.lean_rad = -0.68;
            f.dummy.panicked = true;
        }
        _ => {
            f.vfx.cone_visible = t < 0.30;
            f.vfx.cone_origin_m = [-0.50, 0.34, 0.0];
            f.vfx.cone_dir = [1.0, 0.02, 0.0];
            f.vfx.cone_length_m = 2.25 * (1.0 - t * 2.5).max(0.1);
            f.vfx.cone_radius_m = 0.72;
            f.vfx.cone_color_rgb = accent;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + 0.95 + i as f32 * 0.08, 0.0, base[2] * 1.30];
                prop.rot_euler_rad = [1.5, i as f32, -1.5];
            }
            f.dummy.pos_m = [1.95, 0.0, 0.0];
            f.dummy.lean_rad = -0.55;
            f.dummy.panicked = true;
        }
    }
}

fn eval_honk_shockwave(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::TubaHorn.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.06, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.18 * t;
        }
        1 => {
            f.ferret_pos_m = [-1.18 - (1.0 - t) * 0.16, 0.0, 0.0];
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.60, 0.56, 0.0];
            f.vfx.cone_dir = [1.0, 0.08, 0.0];
            f.vfx.cone_length_m = lerp(0.50, 2.45, ease_out(t));
            f.vfx.cone_radius_m = lerp(0.35, 1.05, ease_out(t));
            f.vfx.cone_color_rgb = accent;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [lerp(-0.40, 1.45, ease_out(t)), 0.58, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.10, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.08);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.45, 0.58, 0.0],
                    color_rgb: accent,
                    count: 18,
                    speed_mps: 5.4,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let o = ease_out(t);
                prop.pos_m = [base[0] + o * 0.85, (t * PI).sin() * 0.96, base[2]];
                prop.rot_euler_rad = [t * 6.2, i as f32, -t * 7.2];
            }
            f.dummy.pos_m = [1.06 + ease_out(t) * 0.88, (t * PI).sin() * 1.12, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 3.1];
            f.dummy.panicked = true;
        }
        _ => {
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + 0.85, 0.0, base[2]];
                prop.rot_euler_rad = [1.4, i as f32, -1.5];
            }
            f.dummy.pos_m = [1.94, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_plunger_yoink(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::GrapplePlunger.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.26, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_anim_input.attack_timer_secs = 0.24 * t;
        }
        1 => {
            // Shoot plunger across to latch onto dummy!
            let tip_x = lerp(-0.68, 1.18, ease_out(t));
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-0.74, 0.48, 0.0];
            f.vfx.tether_end_m = [tip_x, 0.56, 0.0];
            f.vfx.tether_color_rgb = [0.92, 0.84, 0.66];
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [tip_x, 0.56, 0.0];
            f.vfx.projectile_radius_m = 0.14;
            f.vfx.projectile_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.68, 0.48, 0.0],
                    color_rgb: accent,
                    count: 10,
                    speed_mps: 3.8,
                    size_m: 0.10,
                });
            }
        }
        _ => {
            // YOINK! Retract taut rope pulling dummy and nearest prop straight toward the ferret!
            let pull = ease_out(t);
            let dummy_x = lerp(1.26, -0.32, pull);
            let dummy_y = (t * PI).sin() * 0.52;
            f.vfx.tether_visible = pull < 0.92;
            f.vfx.tether_start_m = [-0.74, 0.48, 0.0];
            f.vfx.tether_end_m = [dummy_x, 0.56 + dummy_y, 0.0];
            f.vfx.tether_color_rgb = [0.92, 0.84, 0.66];
            f.vfx.projectile_visible = pull < 0.92;
            f.vfx.projectile_pos_m = [dummy_x, 0.56 + dummy_y, 0.0];
            f.vfx.projectile_radius_m = 0.14;
            f.vfx.projectile_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.05);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.18, 0.56, 0.0],
                    color_rgb: accent,
                    count: 14,
                    speed_mps: 4.4,
                    size_m: 0.12,
                });
            }
            f.dummy.pos_m = [dummy_x, dummy_y, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, pull * 1.15];
            f.dummy.panicked = true;
            // Front prop gets dragged along too!
            let base0 = RIGHT_SIDE_PROP_REST[0];
            f.props[0].pos_m = [
                lerp(base0[0], -0.45, pull),
                (t * PI).sin() * 0.45,
                base0[2] * (1.0 - pull * 0.5),
            ];
            f.props[0].rot_euler_rad = [-t * 5.0, 0.0, t * 4.2];
        }
    }
}

fn eval_bullet_time(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::ChronoGoggles.accent_rgb();
    f.props = radial_rest_props();
    match phase {
        0 => {
            f.vfx.time_tint_mode = PreviewTimeTint::SlowMo;
            f.ferret_pos_m = [-0.95, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.95, 0.35, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.95, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            // World barely crawls at 0.22x speed while goggles engage.
            let slow = t * 0.22;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0], slow * 0.45, base[2]];
                prop.rot_euler_rad = [slow * 1.2, i as f32 + slow, 0.0];
            }
            f.dummy.pos_m = [1.18, slow * 0.35, 0.0];
            f.dummy.lean_rad = -0.14 * slow;
        }
        1 => {
            f.vfx.time_tint_mode = PreviewTimeTint::SlowMo;
            // Ferret zips fast in a brisk full-speed loop whacking slow-mo targets!
            let ang = t * TAU * 1.5;
            let fx = ang.cos() * 0.92;
            let fz = ang.sin() * 0.58;
            f.ferret_pos_m = [fx, (t * TAU * 2.0).sin().abs() * 0.24, fz];
            f.ferret_yaw_rad = (-ang.sin()).atan2(ang.cos()) + FRAC_PI_2;
            f.ferret_anim_input.horiz_speed_mps = 15.0;
            f.ferret_anim_input.is_sprinting = true;
            f.ferret_anim_input.attack_timer_secs = 0.25;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.0, 0.65, 0.0];
            f.vfx.dome_radius_m = 1.95;
            f.vfx.dome_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.50, 0.0],
                    color_rgb: accent,
                    count: 14,
                    speed_mps: 2.2,
                    size_m: 0.11,
                });
            }
            // Props & dummy drift sluggishly at 0.22x speed!
            let slow = 0.22 + t * 0.22;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + slow * 0.30),
                    0.18 + slow * 0.85,
                    base[2] * (1.0 + slow * 0.30),
                ];
                prop.rot_euler_rad = [slow * 1.8, i as f32 + slow * 1.4, -slow * 1.6];
            }
            f.dummy.pos_m = [1.18 + slow * 0.32, 0.15 + slow * 0.72, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -slow * 0.85];
            f.dummy.panicked = true;
        }
        _ => {
            // Bullet Time ends -> normal 1.0x speed snaps back and flings everything outward!
            f.vfx.time_tint_mode = PreviewTimeTint::None;
            f.ferret_pos_m = [0.0, 0.0, 0.0];
            f.ferret_yaw_rad = 0.35;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.30, 0.0];
            f.vfx.ring_radius_m = lerp(0.40, 2.05, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.055);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.50, 0.0],
                    color_rgb: [0.65, 0.96, 1.0],
                    count: 18,
                    speed_mps: 5.4,
                    size_m: 0.12,
                });
            }
            let snap = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.13 + snap * 0.65),
                    ((1.0 - t) * PI * 0.65).sin().max(0.0) * 0.95,
                    base[2] * (1.13 + snap * 0.65),
                ];
                prop.rot_euler_rad = [0.8 + t * 6.5, i as f32, -0.7 - t * 5.8];
            }
            f.dummy.pos_m = [1.32 + snap * 0.68, (t * PI).sin() * 0.82, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -0.4 - snap * 1.4];
            f.dummy.panicked = true;
        }
    }
}

fn eval_time_freeze(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::ChronoStopwatch.accent_rgb();
    let charge_gold = [1.0, 0.84, 0.24];
    f.props = right_side_rest_props();
    // Keep frozen prop & dummy positions rock-solid during phases 0 & 1!
    let frozen_dummy = [1.14, 0.26, 0.0];
    let frozen_prop0 = [RIGHT_SIDE_PROP_REST[0][0], 0.34, RIGHT_SIDE_PROP_REST[0][2]];
    let frozen_prop1 = [RIGHT_SIDE_PROP_REST[1][0], 0.42, RIGHT_SIDE_PROP_REST[1][2]];
    match phase {
        0 => {
            f.vfx.time_tint_mode = PreviewTimeTint::Frozen;
            f.ferret_pos_m = [-1.18, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.18, 0.42, 0.0];
            f.vfx.ring_radius_m = lerp(0.20, 2.25, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.90, 0.50, 0.0],
                    color_rgb: accent,
                    count: 14,
                    speed_mps: 3.4,
                    size_m: 0.12,
                });
            }
            f.props[0].pos_m = frozen_prop0;
            f.props[0].rot_euler_rad = [0.35, 0.5, -0.22];
            f.props[1].pos_m = frozen_prop1;
            f.props[1].rot_euler_rad = [-0.28, 1.1, 0.40];
            f.dummy.pos_m = frozen_dummy;
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, 0.12];
        }
        1 => {
            // World frozen dead while ferret zooms back & forth stacking glowing deferred hits!
            f.vfx.time_tint_mode = PreviewTimeTint::Frozen;
            let dash_x = lerp(-1.12, 0.72, (t * PI * 2.5).sin().abs());
            let dash_z = (t * TAU * 1.5).sin() * 0.44;
            f.ferret_pos_m = [dash_x, (t * TAU * 3.0).sin().abs() * 0.18, dash_z];
            f.ferret_yaw_rad = FRAC_PI_2 - dash_z * 0.55;
            f.ferret_anim_input.horiz_speed_mps = 14.5;
            f.ferret_anim_input.is_sprinting = true;
            f.ferret_anim_input.attack_timer_secs = 0.28;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.0, 0.70, 0.0];
            f.vfx.dome_radius_m = 2.05;
            f.vfx.dome_color_rgb = accent;

            f.props[0].pos_m = frozen_prop0;
            f.props[0].rot_euler_rad = [0.35, 0.5, -0.22];
            f.props[1].pos_m = frozen_prop1;
            f.props[1].rot_euler_rad = [-0.28, 1.1, 0.40];
            f.dummy.pos_m = frozen_dummy;
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, 0.12];

            // 3 glowing deferred impact-charge orbs stack sequentially onto frozen targets!
            let targets = [
                [frozen_prop0[0], frozen_prop0[1] + 0.24, frozen_prop0[2]],
                [frozen_prop1[0], frozen_prop1[1] + 0.24, frozen_prop1[2]],
                [
                    frozen_dummy[0] - 0.06,
                    frozen_dummy[1] + 0.54,
                    frozen_dummy[2],
                ],
            ];
            for i in 0..PREVIEW_STICKY_COUNT {
                let unlock_t = i as f32 * 0.24;
                if t >= unlock_t {
                    let charge = ((t - unlock_t) / (1.0 - unlock_t)).clamp(0.0, 1.0);
                    f.vfx.sticky_nodes[i] = PreviewStickyPose {
                        visible: true,
                        pos_m: targets[i],
                        scale: 0.75 + charge * 0.55,
                        pulse_t: (t * 16.0 + i as f32 * 1.4).sin() * 0.5 + 0.5,
                        color_rgb: if i == 2 { charge_gold } else { accent },
                    };
                }
            }
        }
        _ => {
            // RESUME! Every queued deferred hit detonates simultaneously in one huge boom!
            f.vfx.time_tint_mode = PreviewTimeTint::None;
            f.ferret_pos_m = [-0.95, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.18;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.95, 0.40, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 2.20, ease_out(t));
            f.vfx.ring_color_rgb = charge_gold;
            f.camera_shake_m = shake_pulse(t, 0.095);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.05, 0.55, 0.0],
                    color_rgb: charge_gold,
                    count: 26,
                    speed_mps: 6.4,
                    size_m: 0.15,
                });
            }
            let blast = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + blast * 1.05,
                    (t * PI).sin() * 1.30,
                    base[2] + side * blast * 0.72,
                ];
                prop.rot_euler_rad = [t * 9.0, i as f32, -t * 8.2];
            }
            f.dummy.pos_m = [frozen_dummy[0] + blast * 1.05, (t * PI).sin() * 1.38, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 3.4];
            f.dummy.panicked = true;
        }
    }
}

fn eval_splatien_launcher(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let magenta = GearKind::SplatienBlaster.accent_rgb();
    let teal = [0.18, 0.92, 0.86];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.ferret_pitch_rad = 0.0; // Level directional blaster aim!
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    let muzzle = [-0.62, 0.44, 0.0];
    let stick_targets = [
        [RIGHT_SIDE_PROP_REST[0][0], 0.34, RIGHT_SIDE_PROP_REST[0][2]],
        [RIGHT_SIDE_PROP_REST[2][0], 0.34, RIGHT_SIDE_PROP_REST[2][2]],
        [1.00, 0.58, 0.06],
    ];
    match phase {
        0 => {
            // Rapid-fire first 2 sticky Splatiens flying across to latch on!
            let shot_idx = if t < 0.50 { 0 } else { 1 };
            let shot_u = if shot_idx == 0 {
                (t / 0.50).clamp(0.0, 1.0)
            } else {
                ((t - 0.50) / 0.50).clamp(0.0, 1.0)
            };
            let target = stick_targets[shot_idx];
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [
                lerp(muzzle[0], target[0], ease_out(shot_u)),
                lerp(muzzle[1], target[1], shot_u) + (shot_u * PI).sin() * 0.24,
                lerp(muzzle[2], target[2], shot_u),
            ];
            f.vfx.projectile_radius_m = 0.14;
            f.vfx.projectile_color_rgb = if shot_idx == 0 { magenta } else { teal };
            if shot_idx >= 1 {
                f.vfx.sticky_nodes[0] = PreviewStickyPose {
                    visible: true,
                    pos_m: stick_targets[0],
                    scale: 1.0,
                    pulse_t: (t * 10.0).sin() * 0.5 + 0.5,
                    color_rgb: magenta,
                };
            }
        }
        1 => {
            // 3rd Splatien latches onto the dummy chest, then all 3 wiggle cutely while arming!
            let fly_done = t >= 0.28;
            let dummy_wobble_z = if fly_done {
                (t * 14.0).sin() * 0.12
            } else {
                0.0
            };
            let dummy_hop_y = if fly_done {
                (t * 12.0).sin().abs() * 0.16
            } else {
                0.0
            };
            f.dummy.pos_m = [1.14, dummy_hop_y, dummy_wobble_z];
            f.dummy.panicked = fly_done;
            f.dummy.lean_rad = if fly_done {
                (t * 16.0).sin() * 0.22
            } else {
                0.0
            };

            if !fly_done {
                let u = (t / 0.28).clamp(0.0, 1.0);
                f.vfx.projectile_visible = true;
                f.vfx.projectile_pos_m = [
                    lerp(muzzle[0], stick_targets[2][0], ease_out(u)),
                    lerp(muzzle[1], stick_targets[2][1], u) + (u * PI).sin() * 0.24,
                    lerp(muzzle[2], stick_targets[2][2], u),
                ];
                f.vfx.projectile_radius_m = 0.14;
                f.vfx.projectile_color_rgb = magenta;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: muzzle,
                    color_rgb: teal,
                    count: 10,
                    speed_mps: 3.4,
                    size_m: 0.10,
                });
            }
            // All latched Splatiens wiggle & pulse faster approaching chain-detonation!
            let arm_pulse = (t * (12.0 + t * 18.0)).sin() * 0.5 + 0.5;
            for i in 0..PREVIEW_STICKY_COUNT {
                if i == 2 && !fly_done {
                    continue;
                }
                let mut pos = stick_targets[i];
                if i == 2 {
                    pos[1] += dummy_hop_y;
                    pos[2] += dummy_wobble_z;
                }
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: pos,
                    scale: 0.96 + arm_pulse * 0.28,
                    pulse_t: arm_pulse,
                    color_rgb: if i == 1 { teal } else { magenta },
                };
            }
        }
        _ => {
            // [H] Chain-detonate all 3 sticky Splatiens in neon magenta/teal chaos!
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.95, 0.38, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 2.05, ease_out(t));
            f.vfx.ring_color_rgb = magenta;
            f.camera_shake_m = shake_pulse(t, 0.085);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.00, 0.56, 0.0],
                    color_rgb: magenta,
                    count: 24,
                    speed_mps: 6.0,
                    size_m: 0.14,
                });
            }
            let o = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + o * 0.85,
                    (t * PI).sin() * 1.18,
                    base[2] + side * o * 0.70,
                ];
                prop.rot_euler_rad = [t * 7.5, i as f32, -t * 6.8];
            }
            f.dummy.pos_m = [1.14 + o * 0.88, (t * PI).sin() * 1.24, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 3.1];
            f.dummy.panicked = true;
        }
    }
}

fn eval_skyrocket_salvo(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::FireworksPack.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.16, 0.0, 0.0];
    let colors = [[1.0, 0.26, 0.22], [0.98, 0.86, 0.18], [0.24, 0.90, 0.98]];
    match phase {
        0 => {
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.22, 0.18, 0.0];
            f.vfx.ring_radius_m = lerp(0.85, 0.28, t);
            f.vfx.ring_color_rgb = accent;
        }
        1 => {
            // 3 spiraling rockets (sticky_nodes) + lead rocket (projectile) streak wildly forward!
            f.ferret_pos_m = [-1.22, (t * PI).sin() * 0.28, 0.0];
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-1.00, 0.45, 0.0],
                    color_rgb: [1.0, 0.80, 0.25],
                    count: 16,
                    speed_mps: 4.5,
                    size_m: 0.11,
                });
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                let u = (t + i as f32 * 0.08).clamp(0.0, 1.0);
                let helix = u * TAU * 2.2 + i as f32 * 2.1;
                let rx = lerp(-0.95, 1.25, u);
                let ry = 0.55 + helix.sin() * 0.34 + u * 0.35;
                let rz = helix.cos() * 0.46 + (i as f32 - 1.0) * 0.24;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [rx, ry, rz],
                    scale: 0.72,
                    pulse_t: (u * 18.0).sin() * 0.5 + 0.5,
                    color_rgb: colors[i],
                };
            }
            let lead_helix = t * TAU * 2.6;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [
                lerp(-0.95, 1.18, t),
                0.62 + lead_helix.cos() * 0.30,
                lead_helix.sin() * 0.32,
            ];
            f.vfx.projectile_radius_m = 0.13;
            f.vfx.projectile_color_rgb = accent;
        }
        _ => {
            // Multi-color festival fireworks explosions scatter props & dummy!
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.10, 0.55, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 2.05, ease_out(t));
            f.vfx.ring_color_rgb = if t < 0.5 { colors[1] } else { colors[2] };
            f.camera_shake_m = shake_pulse(t, 0.085);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.14, 0.72, 0.0],
                    color_rgb: accent,
                    count: 26,
                    speed_mps: 6.2,
                    size_m: 0.15,
                });
            }
            let o = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + o * 0.76,
                    (t * PI).sin() * 1.22,
                    base[2] + side * o * 0.75,
                ];
                prop.rot_euler_rad = [t * 8.0, i as f32, -t * 7.2];
            }
            f.dummy.pos_m = [1.16 + o * 0.84, (t * PI).sin() * 1.28, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 3.0];
            f.dummy.panicked = true;
        }
    }
}

fn eval_funky_fever(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let rainbow = [
        [0.98, 0.30, 0.86],
        [0.24, 0.90, 0.98],
        [0.98, 0.86, 0.22],
        [0.42, 0.96, 0.44],
    ];
    let color_idx = ((f.cycle_time_secs * 5.0) as usize) % rainbow.len();
    let beat_color = rainbow[color_idx];
    f.dummy.pos_m = [1.24, 0.0, 0.04];
    match phase {
        0 => {
            f.ferret_yaw_rad = (t * TAU).sin() * 0.45;
            f.ferret_pos_m = [0.0, (t * TAU).sin().abs() * 0.16, 0.0];
            f.ferret_anim_input.dook_timer_secs = 0.45;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.85, ease_out(t));
            f.vfx.ring_color_rgb = beat_color;
        }
        1 => {
            // Rainbow disco dance floor: ferret boogies, dummy spins/dances, props hop on beat!
            let beat = (t * TAU * 3.0).sin().abs();
            f.ferret_pos_m = [(t * TAU * 1.5).sin() * 0.32, beat * 0.26, 0.0];
            f.ferret_yaw_rad = 0.25 + (t * TAU * 2.0).sin() * 0.85;
            f.ferret_roll_rad = (t * TAU * 3.0).cos() * 0.20;
            f.ferret_anim_input.dook_timer_secs = 0.55;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.08, 0.0];
            f.vfx.ring_radius_m = 1.85 + beat * 0.16;
            f.vfx.ring_color_rgb = beat_color;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.0, 0.72, 0.0];
            f.vfx.dome_radius_m = 1.75;
            f.vfx.dome_color_rgb = rainbow[(color_idx + 1) % rainbow.len()];
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.80, 0.0],
                    color_rgb: beat_color,
                    count: 16,
                    speed_mps: 3.8,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let hop = ((t * 3.0 + (i as f32) * 0.5) * PI).sin().abs();
                prop.pos_m = [base[0], hop * 0.58, base[2]];
                prop.rot_euler_rad = [0.0, t * TAU * 1.5 + i as f32, (t * TAU * 3.0).sin() * 0.35];
            }
            f.dummy.pos_m = [1.24, beat * 0.44, (t * TAU * 1.5).sin() * 0.26];
            f.dummy.rot_euler_rad = [
                0.0,
                -FRAC_PI_2 + t * TAU * 2.5,
                (t * TAU * 3.0).sin() * 0.34,
            ];
            f.dummy.panicked = true;
        }
        _ => {
            // Beat-drop finale pop!
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.45, 2.20, ease_out(t));
            f.vfx.ring_color_rgb = beat_color;
            f.camera_shake_m = shake_pulse(t, 0.065);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.55, 0.0],
                    color_rgb: [1.0, 0.42, 0.94],
                    count: 22,
                    speed_mps: 5.5,
                    size_m: 0.13,
                });
            }
            let o = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + o * 0.62),
                    (t * PI).sin() * 1.05,
                    base[2] * (1.0 + o * 0.62),
                ];
                prop.rot_euler_rad = [t * 6.0, i as f32 + t * 5.0, -t * 5.0];
            }
            f.dummy.pos_m = [1.24 + o * 0.58, (t * PI).sin() * 0.96, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, -t * 1.8];
            f.dummy.panicked = true;
        }
    }
}

fn eval_slip_n_slide(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let banana_yellow = GearKind::BananaPeelBelt.accent_rgb();
    f.props = right_side_rest_props();
    let peel_spots = [[-0.30, 0.08, 0.36], [0.10, 0.08, -0.34], [0.48, 0.08, 0.04]];
    match phase {
        0 => {
            // Ferret does a cheeky forward hop dropping bright yellow banana peels behind!
            let fx = lerp(-1.18, -0.58, ease_out(t));
            f.ferret_pos_m = [fx, (t * PI).sin() * 0.56, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.on_floor = t < 0.1 || t > 0.9;
            f.dummy.pos_m = [1.28, 0.0, 0.04];
            for i in 0..PREVIEW_STICKY_COUNT {
                if t >= i as f32 * 0.25 {
                    f.vfx.sticky_nodes[i] = PreviewStickyPose {
                        visible: true,
                        pos_m: peel_spots[i],
                        scale: 0.88,
                        pulse_t: 0.3,
                        color_rgb: banana_yellow,
                    };
                }
            }
        }
        1 => {
            // Bystander rushes in, hits peel #2, and flips feet-over-head in a cartoon slip-spin!
            f.ferret_pos_m = [-0.62, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.15;
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: peel_spots[i],
                    scale: 0.90 + (t * 8.0 + i as f32).sin() * 0.06,
                    pulse_t: (t * 8.0).sin() * 0.5 + 0.5,
                    color_rgb: banana_yellow,
                };
            }
            let slip_u = ((t - 0.26) / 0.74).clamp(0.0, 1.0);
            if slip_u <= 0.0 {
                let walk = (t / 0.26).clamp(0.0, 1.0);
                f.dummy.pos_m = [
                    lerp(1.28, 0.52, walk),
                    (walk * PI * 2.0).sin().abs() * 0.08,
                    0.04,
                ];
            } else {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.48, 0.12, 0.04];
                f.vfx.ring_radius_m = lerp(0.22, 1.45, ease_out(slip_u));
                f.vfx.ring_color_rgb = banana_yellow;
                f.camera_shake_m = shake_pulse(slip_u, 0.055);
                f.dummy.pos_m = [
                    lerp(0.52, 1.62, ease_out(slip_u)),
                    (slip_u * PI).sin() * 1.32,
                    0.04,
                ];
                f.dummy.rot_euler_rad = [slip_u * TAU * 1.5, -FRAC_PI_2, -slip_u * TAU * 1.2];
                f.dummy.panicked = true;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.48, 0.22, 0.04],
                    color_rgb: banana_yellow,
                    count: 14,
                    speed_mps: 4.4,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + slip_u * 0.58,
                    (slip_u * PI).sin() * 0.85,
                    base[2] + side * slip_u * 0.52,
                ];
                prop.rot_euler_rad = [slip_u * 7.5, i as f32, side * slip_u * 6.0];
            }
        }
        _ => {
            f.ferret_pos_m = [-0.62, (t * TAU).sin().abs() * 0.14, 0.0];
            f.ferret_anim_input.dook_timer_secs = 0.40;
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: peel_spots[i],
                    scale: 0.88,
                    pulse_t: 0.2,
                    color_rgb: banana_yellow,
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.58, 0.0, base[2] + side * 0.52];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.3];
            }
            f.dummy.pos_m = [1.62 + t * 0.28, 0.0, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_ferret_strike(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::BowlingHelmet.accent_rgb();
    // Arrange the 4 props like bowling pins on the right alley!
    let pin_rest = [
        [0.42, 0.0, 0.0],
        [0.74, 0.0, 0.34],
        [0.74, 0.0, -0.34],
        [1.06, 0.0, 0.24],
    ];
    for (i, prop) in f.props.iter_mut().enumerate() {
        prop.pos_m = pin_rest[i];
    }
    f.dummy.pos_m = [1.18, 0.0, -0.14];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.38, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = 0.32 * t;
            f.ferret_anim_input.is_crouching = true;
        }
        1 => {
            // Curl into a fast spinning bowling ball rolling straight through the pin formation!
            let x = lerp(-1.38, 1.24, ease_out(t));
            f.ferret_pos_m = [x, 0.16, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = t * TAU * 3.0;
            f.ferret_anim_input.horiz_speed_mps = 17.0;
            f.ferret_anim_input.is_sprinting = true;
            let impact = ((t - 0.36) / 0.64).clamp(0.0, 1.0);
            if impact > 0.0 {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.68, 0.26, 0.0];
                f.vfx.ring_radius_m = lerp(0.28, 1.85, ease_out(impact));
                f.vfx.ring_color_rgb = accent;
                f.camera_shake_m = shake_pulse(impact, 0.09);
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.68, 0.34, 0.0],
                    color_rgb: [1.0, 0.86, 0.26],
                    count: 20,
                    speed_mps: 6.0,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let u = ((t - 0.28 - i as f32 * 0.06) / 0.62).clamp(0.0, 1.0);
                if u > 0.0 {
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        pin_rest[i][0] + u * 0.92,
                        (u * PI).sin() * 1.12,
                        pin_rest[i][2] + side * u * 0.88,
                    ];
                    prop.rot_euler_rad = [u * 8.5, i as f32, side * u * 7.8];
                }
            }
            let d_u = ((t - 0.52) / 0.48).clamp(0.0, 1.0);
            if d_u > 0.0 {
                f.dummy.pos_m = [
                    1.18 + d_u * 0.90,
                    (d_u * PI).sin() * 1.18,
                    -0.14 - d_u * 0.35,
                ];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -d_u * 3.0];
                f.dummy.panicked = true;
            }
        }
        _ => {
            f.ferret_pos_m = [1.24, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.24, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.45, ease_out(t));
            f.vfx.ring_color_rgb = [1.0, 0.84, 0.24];
            for (i, prop) in f.props.iter_mut().enumerate() {
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [pin_rest[i][0] + 0.92, 0.0, pin_rest[i][2] + side * 0.88];
                prop.rot_euler_rad = [1.5, i as f32, side * 1.5];
            }
            f.dummy.pos_m = [2.08, 0.0, -0.49];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_stomp_quake(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::GravityBoots.accent_rgb();
    f.ferret_yaw_rad = 0.22;
    f.dummy.pos_m = [1.20, 0.0, 0.0];
    match phase {
        0 => {
            // Heavy seismic boot windup hop.
            f.ferret_pos_m = [0.0, (t * PI).sin() * 0.58, 0.0];
            f.ferret_anim_input.on_floor = t < 0.1 || t > 0.9;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(1.10, 0.32, t);
            f.vfx.ring_color_rgb = accent;
        }
        1 => {
            // PULSE 1: Seismic stomp lifts every prop & dummy straight up (~4 m scaled to stage)!
            f.ferret_pos_m = [0.0, 0.0, 0.0];
            f.ferret_anim_input.just_landed_speed_mps = if entered { 16.0 } else { 0.0 };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.95, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.15, 0.0],
                    color_rgb: accent,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.13,
                });
            }
            let lift = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0], lift * (1.05 + i as f32 * 0.08), base[2]];
                prop.rot_euler_rad = [t * 2.5, i as f32, t * 2.2];
            }
            f.dummy.pos_m = [1.20, lift * 1.12, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, (t * 8.0).sin() * 0.25];
            f.dummy.panicked = true;
        }
        _ => {
            // PULSE 2: 0.35 s delayed shockwave slams lifted props & dummy outward!
            f.ferret_pos_m = [0.0, 0.0, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.55, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 2.30, ease_out(t));
            f.vfx.ring_color_rgb = [0.95, 0.58, 1.0];
            f.camera_shake_m = shake_pulse(t, 0.095);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.55, 0.0],
                    color_rgb: [0.95, 0.58, 1.0],
                    count: 24,
                    speed_mps: 6.4,
                    size_m: 0.15,
                });
            }
            let slam = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + slam * 0.85),
                    lerp(1.08, 0.0, slam),
                    base[2] * (1.0 + slam * 0.85),
                ];
                prop.rot_euler_rad = [2.5 + t * 7.0, i as f32, -t * 6.5];
            }
            f.dummy.pos_m = [1.20 + slam * 0.86, lerp(1.12, 0.0, slam), 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -slam * 1.65];
            f.dummy.panicked = true;
        }
    }
}

fn eval_shrinky_zapper(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let emerald = GearKind::ShrinkRayGoggles.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    match phase {
        0 => {
            f.vfx.beam_visible = t > 0.55;
            f.vfx.beam_start_m = [-0.80, 0.54, 0.0];
            f.vfx.beam_end_m = [-0.46, 0.54, 0.0];
            f.vfx.beam_radius_m = 0.028;
            f.vfx.beam_color_rgb = emerald;
        }
        1 => {
            // Neon emerald shrink beam sweeps across, miniaturizing props & dummy to 0.40x!
            let shrink_s = lerp(1.0, ABILITY_SHRINK_SCALE, ease_out(t));
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.80, 0.54, 0.0];
            f.vfx.beam_end_m = [1.85, 0.48, (t * PI).sin() * 0.18];
            f.vfx.beam_radius_m = 0.085 + (t * 26.0).sin().abs() * 0.025;
            f.vfx.beam_color_rgb = emerald;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.14, 0.32, 0.0];
            f.vfx.ring_radius_m = lerp(0.85, 0.25, ease_out(t));
            f.vfx.ring_color_rgb = emerald;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.14, 0.50, 0.0],
                    color_rgb: emerald,
                    count: 18,
                    speed_mps: 3.8,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.scale = shrink_s;
                prop.pos_m = [base[0], (t * PI * 2.0).sin().abs() * 0.24, base[2]];
                prop.rot_euler_rad = [0.0, i as f32 + t * 5.0, 0.0];
            }
            f.dummy.scale = shrink_s;
            f.dummy.pos_m = [1.14, (t * PI * 2.0).sin().abs() * 0.30, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, 0.0];
            f.dummy.panicked = true;
        }
        _ => {
            // Squeaky miniaturized 0.40x toy crowd hops & scatters in panic!
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.scale = ABILITY_SHRINK_SCALE;
                prop.pos_m = [
                    base[0] + t * 0.28,
                    ((t * 3.0 + i as f32 * 0.4) * PI).sin().abs() * 0.26,
                    base[2],
                ];
            }
            f.dummy.scale = ABILITY_SHRINK_SCALE;
            f.dummy.pos_m = [
                1.14 + (t * TAU).sin() * 0.36,
                (t * TAU * 3.0).sin().abs() * 0.32,
                (t * TAU).cos() * 0.28,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 2.0, 0.0];
            f.dummy.panicked = true;
        }
    }
}

fn eval_ferret_twister(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::TornadoTail.accent_rgb();
    f.dummy.pos_m = [1.34, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_yaw_rad = t * TAU * 2.0;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [0.0, 0.08, 0.0];
            f.vfx.cone_dir = [0.0, 1.0, 0.0];
            f.vfx.cone_length_m = lerp(0.30, 1.15, t);
            f.vfx.cone_radius_m = lerp(0.28, 0.65, t);
            f.vfx.cone_color_rgb = accent;
        }
        1 => {
            // Cyclone funnel whips props & dummy upward in an expanding rising spiral!
            f.ferret_pos_m = [0.0, 0.16 + (t * 10.0).sin().abs() * 0.12, 0.0];
            f.ferret_yaw_rad = t * TAU * 6.0;
            f.ferret_anim_input.on_floor = false;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [0.0, 0.06, 0.0];
            f.vfx.cone_dir = [0.0, 1.0, 0.0];
            f.vfx.cone_length_m = 1.65;
            f.vfx.cone_radius_m = 0.88 + (t * 20.0).sin() * 0.08;
            f.vfx.cone_color_rgb = accent;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, lerp(0.20, 1.25, t), 0.0];
            f.vfx.ring_radius_m = lerp(0.65, 1.40, t);
            f.vfx.ring_color_rgb = accent;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.40, 0.0],
                    color_rgb: [0.80, 0.96, 1.0],
                    count: 16,
                    speed_mps: 4.2,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = t * TAU * 2.4 + (i as f32) * FRAC_PI_2;
                let h = 0.25 + ease_out(t) * (0.95 + (i as f32) * 0.12);
                let r = 0.68 + h * 0.42;
                prop.pos_m = [ang.cos() * r, h, ang.sin() * r];
                prop.rot_euler_rad = [t * 9.0, ang, t * 7.5];
            }
            let dang = t * TAU * 2.0;
            let dh = 0.30 + ease_out(t) * 0.92;
            let dr = 0.78 + dh * 0.40;
            f.dummy.pos_m = [dang.cos() * dr, dh, dang.sin() * dr];
            f.dummy.rot_euler_rad = [0.55, -dang, 0.75];
            f.dummy.panicked = true;
        }
        _ => {
            // Sky-high cyclone ejection!
            f.ferret_pos_m = [0.0, 0.0, 0.0];
            f.ferret_yaw_rad = 0.25;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.90, 0.0];
            f.vfx.ring_radius_m = lerp(0.75, 2.25, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.90, 0.0],
                    color_rgb: accent,
                    count: 22,
                    speed_mps: 6.0,
                    size_m: 0.14,
                });
            }
            let o = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = (i as f32) * FRAC_PI_2 + 0.65;
                let r = lerp(1.15, 2.20, o);
                prop.pos_m = [
                    ang.cos() * r,
                    (1.0 - t) * 1.25 + (t * PI).sin() * 0.45,
                    ang.sin() * r,
                ];
                prop.rot_euler_rad = [t * 9.5, ang, -t * 8.0];
            }
            f.dummy.pos_m = [
                lerp(1.15, 2.10, o),
                (1.0 - t) * 1.20 + (t * PI).sin() * 0.50,
                0.15,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 3.0];
            f.dummy.panicked = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::gear::preview_pack3a::PREVIEW_NANO_NOODLE_MIN_SCALE;

    fn vec3_is_finite(v: [f32; 3]) -> bool {
        v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
    }

    #[test]
    fn all_150_wearables_produce_finite_transforms_and_visit_all_3_phases() {
        assert_eq!(GearKind::ALL.len(), 150);
        for kind in GearKind::ALL {
            let mut sim = AbilityPreviewSim::new(kind);
            let mut visited = [false; 3];
            let mut saw_burst = false;
            let mut saw_vfx = false;
            let mut min_dummy_scale = f32::INFINITY;
            let mut min_ferret_scale = f32::INFINITY;
            let mut max_ferret_scale = 0.0_f32;
            let mut saw_slow_tint = false;
            let mut saw_frozen_tint = false;
            let mut max_sticky_visible = 0_usize;
            let mut saw_dome = false;

            // Step through one complete 3.6 s loop at 60 Hz (216 frames + margin).
            for _ in 0..230 {
                let frame = sim.step(1.0 / 60.0);
                assert_eq!(frame.kind, kind);
                assert!(frame.phase_idx < 3);
                visited[frame.phase_idx] = true;
                assert!(!frame.phase_label.is_empty());
                assert!((0.0..=1.0).contains(&frame.cycle_progress));
                assert!(vec3_is_finite(frame.ferret_pos_m));
                assert!(
                    frame.ferret_pos_m[1] <= PREVIEW_MAX_FERRET_Y_M + 1e-4,
                    "{kind:?} ferret_pos_m[1]={} exceeded studio frustum cap {PREVIEW_MAX_FERRET_Y_M}",
                    frame.ferret_pos_m[1]
                );
                assert!(
                    frame.ferret_scale.is_finite()
                        && (PREVIEW_MIN_FERRET_SCALE..=PREVIEW_MAX_FERRET_SCALE)
                            .contains(&frame.ferret_scale),
                    "{kind:?} ferret_scale={} out of studio bounds",
                    frame.ferret_scale
                );
                min_ferret_scale = min_ferret_scale.min(frame.ferret_scale);
                max_ferret_scale = max_ferret_scale.max(frame.ferret_scale);
                assert!(frame.ferret_yaw_rad.is_finite());
                assert!(frame.ferret_pitch_rad.is_finite());
                assert!(frame.ferret_roll_rad.is_finite());
                if matches!(
                    kind,
                    GearKind::WormholeWand
                        | GearKind::MjolnirHammer
                        | GearKind::KatamariCone
                        | GearKind::CheckoutScanner
                        | GearKind::BoomerangDisc
                        | GearKind::HyperWinchCoupler
                        | GearKind::HeliumBalloonBunch
                        | GearKind::CustardPiePlatter
                        | GearKind::RubberChicken
                        | GearKind::GiantFoamFinger
                        | GearKind::DadBbqTongs
                        | GearKind::KaraokeMic
                        | GearKind::TaxAuditBriefcase
                        | GearKind::EndlessReceipt
                        | GearKind::AnglerFishingRod
                        | GearKind::WreckingBallCrane
                        | GearKind::CometYoYo
                        | GearKind::AlpineCheeseWheel
                        | GearKind::BoxingGloveTrap
                        | GearKind::MaestroBaton
                        | GearKind::PartyDroneRemote
                        | GearKind::CartoonPaintRoller
                        | GearKind::TitanSlingshot
                        | GearKind::ChaosSnowglobe
                ) {
                    assert_eq!(
                        frame.gear_attack_timer_secs, 0.0,
                        "Directional hand tool {kind:?} must never pitch skyward with gear_attack_timer_secs"
                    );
                }
                assert!(vec3_is_finite(frame.camera_shake_m));
                assert!(vec3_is_finite(frame.dummy.pos_m));
                assert!(vec3_is_finite(frame.dummy.rot_euler_rad));
                assert!(frame.dummy.scale.is_finite() && frame.dummy.scale > 0.0);
                min_dummy_scale = min_dummy_scale.min(frame.dummy.scale);
                for prop in &frame.props {
                    assert!(vec3_is_finite(prop.pos_m));
                    assert!(vec3_is_finite(prop.rot_euler_rad));
                    assert!(prop.scale.is_finite() && prop.scale > 0.0);
                }
                assert!(vec3_is_finite(frame.vfx.beam_start_m));
                assert!(vec3_is_finite(frame.vfx.beam_end_m));
                assert!(vec3_is_finite(frame.vfx.ring_center_m));
                assert!(vec3_is_finite(frame.vfx.dome_center_m));
                assert!(vec3_is_finite(frame.vfx.projectile_pos_m));
                assert!(vec3_is_finite(frame.vfx.tether_start_m));
                assert!(vec3_is_finite(frame.vfx.tether_end_m));
                assert!(vec3_is_finite(frame.vfx.cone_origin_m));
                assert!(vec3_is_finite(frame.vfx.cone_dir));
                let mut visible_stickies = 0_usize;
                for st in &frame.vfx.sticky_nodes {
                    assert!(vec3_is_finite(st.pos_m));
                    assert!(st.scale.is_finite() && st.scale > 0.0);
                    assert!(st.pulse_t.is_finite());
                    assert!(vec3_is_finite(st.color_rgb));
                    if st.visible {
                        visible_stickies += 1;
                    }
                }
                max_sticky_visible = max_sticky_visible.max(visible_stickies);
                if frame.vfx.dome_visible {
                    saw_dome = true;
                }
                match frame.vfx.time_tint_mode {
                    PreviewTimeTint::SlowMo => saw_slow_tint = true,
                    PreviewTimeTint::Frozen => saw_frozen_tint = true,
                    PreviewTimeTint::None => {}
                }
                if frame.vfx.burst_trigger.is_some() {
                    saw_burst = true;
                }
                if frame.vfx.beam_visible
                    || frame.vfx.ring_visible
                    || frame.vfx.dome_visible
                    || frame.vfx.projectile_visible
                    || frame.vfx.tether_visible
                    || frame.vfx.cone_visible
                    || visible_stickies > 0
                {
                    saw_vfx = true;
                }
            }

            assert_eq!(
                visited,
                [true, true, true],
                "{kind:?} failed to advance through all 3 preview phases"
            );
            assert!(
                saw_burst || saw_vfx,
                "{kind:?} preview must display visible VFX or particle bursts"
            );
            if kind == GearKind::ShrinkRayGoggles {
                assert!(
                    min_dummy_scale <= ABILITY_SHRINK_SCALE + 0.02,
                    "ShrinkRayGoggles must visibly shrink dummy scale to {ABILITY_SHRINK_SCALE}"
                );
            }
            if kind == GearKind::FerretzillaHood {
                assert!(
                    max_ferret_scale >= 2.0,
                    "FerretzillaHood must visibly grow ferret_scale >= 2.0 (got {max_ferret_scale})"
                );
            } else if kind == GearKind::NanoNoodleHelmet {
                assert!(
                    min_ferret_scale <= PREVIEW_NANO_NOODLE_MIN_SCALE + 0.02,
                    "NanoNoodleHelmet must visibly shrink ferret_scale to {PREVIEW_NANO_NOODLE_MIN_SCALE} (got {min_ferret_scale})"
                );
            } else {
                assert!(
                    (max_ferret_scale - 1.0).abs() < 1e-4 && (min_ferret_scale - 1.0).abs() < 1e-4,
                    "Standard wearable {kind:?} should stay at 1.0 scale (min={min_ferret_scale}, max={max_ferret_scale})"
                );
            }
            if kind == GearKind::ChronoGoggles {
                assert!(
                    saw_slow_tint,
                    "ChronoGoggles must emit SlowMo time_tint_mode"
                );
            }
            if kind == GearKind::ChronoStopwatch {
                assert!(
                    saw_frozen_tint,
                    "ChronoStopwatch must emit Frozen time_tint_mode"
                );
                assert_eq!(
                    max_sticky_visible, PREVIEW_STICKY_COUNT,
                    "ChronoStopwatch must display all 3 stacked deferred hit orbs"
                );
            }
            if matches!(
                kind,
                GearKind::SplatienBlaster
                    | GearKind::CryoBreathMask
                    | GearKind::BubbleWandRing
                    | GearKind::SnapBrickSlippers
                    | GearKind::RoosterCrown
                    | GearKind::PinataSombrero
                    | GearKind::SpaghettiMustache
                    | GearKind::BedsheetGhostMask
                    | GearKind::PopcornKettlePack
                    | GearKind::HardLightPaws
                    | GearKind::DiggingPaws
                    | GearKind::HeliumBalloonBunch
            ) {
                assert_eq!(
                    max_sticky_visible, PREVIEW_STICKY_COUNT,
                    "{kind:?} must display all 3 pooled sticky/gizmo preview nodes"
                );
            }
            if matches!(
                kind,
                GearKind::WormholeWand | GearKind::VelvetRopeBelt | GearKind::WetCementBoots
            ) {
                assert_eq!(
                    max_sticky_visible, 2,
                    "{kind:?} must display 2 pooled gizmo preview nodes"
                );
            }
            if matches!(
                kind,
                GearKind::TinfoilHat
                    | GearKind::JumpPadDispenser
                    | GearKind::TubeManPack
                    | GearKind::BoomerangDisc
                    | GearKind::CustardPiePlatter
            ) {
                assert!(
                    max_sticky_visible >= 1,
                    "{kind:?} must display its dedicated gizmo node"
                );
            }
            if matches!(
                kind,
                GearKind::HoloHamsterPack
                    | GearKind::KatamariCone
                    | GearKind::PocketVoidPack
                    | GearKind::BubbleWrapCape
                    | GearKind::HorizonFlipperPaws
                    | GearKind::ChaosSnowglobe
            ) {
                assert!(saw_dome, "{kind:?} must display its translucent dome");
            }
            if kind == GearKind::MjolnirHammer {
                assert!(
                    min_dummy_scale < 0.75,
                    "MjolnirHammer must visibly squish the pinned dummy"
                );
            }
        }
    }

    #[test]
    fn all_150_wearables_have_distinct_preview_choreographies() {
        assert_eq!(GearKind::ALL.len(), 150);
        // Compute a compact signature vector across 6 sample timestamps for each wearable.
        let sample_times = [0.2, 0.8, 1.4, 2.0, 2.6, 3.2];
        let mut signatures: Vec<(GearKind, Vec<f32>, &'static str)> = Vec::new();
        for kind in GearKind::ALL {
            let mut sig = Vec::new();
            for &t in &sample_times {
                let f = AbilityPreviewSim::sample_at(kind, t, false);
                sig.extend_from_slice(&f.ferret_pos_m);
                sig.push(f.ferret_yaw_rad);
                sig.push(f.ferret_scale);
                sig.extend_from_slice(&f.dummy.pos_m);
                sig.push(f.dummy.scale);
                sig.extend_from_slice(&f.props[0].pos_m);
                sig.push(if f.vfx.beam_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.ring_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.dome_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.projectile_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.tether_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.cone_visible { 1.0 } else { 0.0 });
                sig.push(f.vfx.sticky_nodes.iter().filter(|s| s.visible).count() as f32);
                sig.push(match f.vfx.time_tint_mode {
                    PreviewTimeTint::None => 0.0,
                    PreviewTimeTint::SlowMo => 1.0,
                    PreviewTimeTint::Frozen => 2.0,
                });
            }
            let action_label = AbilityPreviewSim::sample_at(kind, 1.6, false).phase_label;
            signatures.push((kind, sig, action_label));
        }

        for i in 0..signatures.len() {
            for j in (i + 1)..signatures.len() {
                assert_ne!(
                    signatures[i].2, signatures[j].2,
                    "{:?} and {:?} share identical action label",
                    signatures[i].0, signatures[j].0
                );
                let diff_sq: f32 = signatures[i]
                    .1
                    .iter()
                    .zip(&signatures[j].1)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum();
                assert!(
                    diff_sq > 0.15,
                    "{:?} and {:?} preview choreography is too similar (diff_sq={diff_sq:.4})",
                    signatures[i].0,
                    signatures[j].0
                );
            }
        }
    }
}
