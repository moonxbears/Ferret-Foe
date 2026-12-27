//! Pure-Rust (Godot-free) looping 3D preview choreographies for Pack 3A wearables
//! (indices `50..75`: all 10 new Head + 10 new Face + first 5 new Back wearables,
//! `NanoNoodleHelmet` through `PopcornKettlePack`).
//!
//! Invoked by [`super::preview_sim::AbilityPreviewSim::sample_at`] so all 100 wearables share
//! one canonical 3-phase Wardrobe Live Ability Studio pipeline while keeping file sizes tight.

use crate::player::ferret::animation::FerretAnimInput;
use crate::player::gear::catalog::GearKind;
use crate::player::gear::preview_sim::{
    PREVIEW_CYCLE_DURATION_SECS, PREVIEW_PROP_COUNT, PREVIEW_STICKY_COUNT, PreviewBurst,
    PreviewDummyPose, PreviewFrame, PreviewPropPose, PreviewStickyPose, PreviewVfxState,
    RADIAL_PROP_REST, RIGHT_SIDE_PROP_REST, ease_out, lerp, right_side_rest_props, shake_pulse,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Target preview scale reached inside the Wardrobe studio during `NanoNoodleHelmet`.
pub const PREVIEW_NANO_NOODLE_MIN_SCALE: f32 = 0.35;

const PHASE_1_END_FRAC: f32 = 0.28;
const PHASE_2_END_FRAC: f32 = 0.68;

/// Evaluate one Pack 3A wearable preview frame (`indices 50..75`) at cycle time `t`
/// (`0.0..PREVIEW_CYCLE_DURATION_SECS`), returning `None` for wearables outside `50..75`.
pub(crate) fn eval_pack3a_preview(
    kind: GearKind,
    t: f32,
    entered_phase: bool,
) -> Option<PreviewFrame> {
    let labels = pack3a_phase_labels(kind)?;
    let safe_t = if t.is_finite() {
        t.rem_euclid(PREVIEW_CYCLE_DURATION_SECS)
    } else {
        0.0
    };
    let p = (safe_t / PREVIEW_CYCLE_DURATION_SECS).clamp(0.0, 1.0);
    let (phase_idx, phase_t) = if p < PHASE_1_END_FRAC {
        (0, (p / PHASE_1_END_FRAC).clamp(0.0, 1.0))
    } else if p < PHASE_2_END_FRAC {
        (
            1,
            ((p - PHASE_1_END_FRAC) / (PHASE_2_END_FRAC - PHASE_1_END_FRAC)).clamp(0.0, 1.0),
        )
    } else {
        (
            2,
            ((p - PHASE_2_END_FRAC) / (1.0 - PHASE_2_END_FRAC)).clamp(0.0, 1.0),
        )
    };

    let mut frame = PreviewFrame {
        kind,
        phase_idx,
        phase_label: labels[phase_idx],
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
        props: radial_props(),
        dummy: PreviewDummyPose::default(),
        vfx: PreviewVfxState::default(),
        camera_shake_m: [0.0; 3],
    };

    match kind {
        GearKind::NanoNoodleHelmet => eval_nano_noodle(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::ShadowDookHeadband => {
            eval_shadow_dook(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::TeslaStaticHelmet => {
            eval_tesla_static(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::RoosterCrown => eval_rooster_crown(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::PinataSombrero => {
            eval_pinata_sombrero(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::ConductorCap => eval_conductor_cap(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::BeehiveWig => eval_beehive_wig(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::WifiRouterCrown => {
            eval_wifi_router(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::TinfoilHat => eval_tinfoil_hat(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::TrafficWardenCap => {
            eval_traffic_warden(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::QuantumSwapShades => {
            eval_quantum_swap(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::PhaseShiftVisor => {
            eval_phase_shift(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::WatermelonSmile => {
            eval_watermelon_smile(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::PartyKazooMask => eval_party_kazoo(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::FrogTongueSnout => {
            eval_frog_tongue(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::SpaghettiMustache => {
            eval_spaghetti_mustache(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::BedsheetGhostMask => {
            eval_bedsheet_ghost(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::SnoozeSleepMask => {
            eval_snooze_sleep(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::RingLightShades => eval_ring_light(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::HoaReadingGlasses => {
            eval_hoa_glasses(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::RecallLoopThruster => {
            eval_recall_thruster(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::ElasticNoodleRig => {
            eval_elastic_noodle(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::JumpPadDispenser => {
            eval_jump_pad(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::PocketVoidPack => eval_pocket_void(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::PopcornKettlePack => {
            eval_popcorn_kettle(&mut frame, phase_idx, phase_t, entered_phase)
        }
        _ => return None,
    }

    Some(frame)
}

/// Return the 3 phase banner strings for any Pack 3A wearable (`50..75`).
pub(crate) fn pack3a_phase_labels(kind: GearKind) -> Option<[&'static str; 3]> {
    let labels = match kind {
        GearKind::NanoNoodleHelmet => [
            "1/3: Visor snaps shut—shrinking to 0.35x Nano-Noodle!",
            "2/3: TINY CANNONBALL! Ant-sized ferret launches dummy!",
            "3/3: PWOOM! Popping back to full size in the wreckage!",
        ],
        GearKind::ShadowDookHeadband => [
            "1/3: Crossing paws for Multi-Fuzz Clone Jutsu...",
            "2/3: POOF! Shadow-clone ferret squad dogpiles the stage!",
            "3/3: Smoke clears—ninja ferret poses over tumbled crowd!",
        ],
        GearKind::TeslaStaticHelmet => [
            "1/3: Rubbing fur on rug to charge static dandelion...",
            "2/3: BZZZAP! Chain-lightning arcs across every target!",
            "3/3: Frizzled hair upright—electro-jolted crowd topples!",
        ],
        GearKind::RoosterCrown => [
            "1/3: Puffing chest—COCK-A-DOODLE-DOO!",
            "2/3: STAMPEDE! 7 frantic physics chickens charge ahead!",
            "3/3: Feathers flying—poultry pandemonium clears stage!",
        ],
        GearKind::PinataSombrero => [
            "1/3: Cracking Fiesta Pinata Sombrero wide open...",
            "2/3: CANDY BURST! Rainbow jawbreakers rain across floor!",
            "3/3: RUGBY PILEUP! Bystanders dive-tackle for sweets!",
        ],
        GearKind::ConductorCap => [
            "1/3: CHOO-CHOO! Coupling targets into Conga Express!",
            "2/3: ALL ABOARD! Hauling coupled train around tight bends!",
            "3/3: WHIP-CRACK! Sharp corner flings caboose skyward!",
        ],
        GearKind::BeehiveWig => [
            "1/3: Flicking sticky golden honey glob onto target...",
            "2/3: BZZZZT! Angry bee swarm chases honeyed bystander!",
            "3/3: Human pinball—swarmed victim bolts off-stage!",
        ],
        GearKind::WifiRouterCrown => [
            "1/3: Cutting Wi-Fi Router Crown down to zero bars...",
            "2/3: NO SIGNAL! Distracted bystander spins blindly 360°!",
            "3/3: Buffering wipeout—phone zombie trips into clutter!",
        ],
        GearKind::TinfoilHat => [
            "1/3: Warbling theremin ping—summoning mini neon UFO!",
            "2/3: TRACTOR BEAM! Green saucer slurps target skyward!",
            "3/3: ABDUCTION DROP! UFO spits spinning victim back!",
        ],
        GearKind::TrafficWardenCap => [
            "1/3: Snapping crisp Traffic Warden salute & whistle...",
            "2/3: ALL-WAY GRIDLOCK! STOP wave locks traffic brakes!",
            "3/3: Accordion fender-bender tips startled crowd over!",
        ],
        GearKind::QuantumSwapShades => [
            "1/3: Locking cyan Quantum Swap-Shades mid-leap...",
            "2/3: VWOOP! Swapping exact position & speed with target!",
            "3/3: Swapped bystander inherits your sky-dive velocity!",
        ],
        GearKind::PhaseShiftVisor => [
            "1/3: Turning shimmering holographic-cyan intangible...",
            "2/3: PHASE-WALK! Ghosting straight through solid clutter!",
            "3/3: MATTER POP! Re-solidifying blasts overlap sky-high!",
        ],
        GearKind::WatermelonSmile => [
            "1/3: Puffing chipmunk cheeks full of glossy seeds...",
            "2/3: PTOO-PTOO! 24-seed gatling juggles targets mid-air!",
            "3/3: Summer picnic mowed down—dizzy targets drop!",
        ],
        GearKind::PartyKazooMask => [
            "1/3: Taking a mischievous breath into Kazoo Mask...",
            "2/3: FWEET-BZZZ-POP! 6.5m polka-dot horn pokes ribs!",
            "3/3: Giggle-flop! Tickled target collapses kicking!",
        ],
        GearKind::FrogTongueSnout => [
            "1/3: Lining up stretchy Sticky Frog-Tongue Snout...",
            "2/3: THWIP! 16m sticky tongue lashes & whip-swings!",
            "3/3: SPLORT! Whip-flung target bowls through clutter!",
        ],
        GearKind::SpaghettiMustache => [
            "1/3: Slurping hanging pasta—SCHLRRRP!",
            "2/3: MAMA MIA! 3 giant 1.2m bouncy meatballs roll out!",
            "3/3: Marinara avalanche bowls crowd into saucy spins!",
        ],
        GearKind::BedsheetGhostMask => [
            "1/3: Shivering budget bedsheet—WOOOOO-OOOOO!",
            "2/3: POLTERGEIST! Haunted props hop-chase the crowd!",
            "3/3: B-movie panic—possessed clutter dogpiles target!",
        ],
        GearKind::SnoozeSleepMask => [
            "1/3: Chiming lullaby—dropping nearby crowds to sleep...",
            "2/3: Zzz... Cozy naptime as twin alarm bells wind up!",
            "3/3: RRRRING!! Alarm rockets every sleeper sky-high!",
        ],
        GearKind::RingLightShades => [
            "1/3: Centering Influencer Ring-Light for peak flash...",
            "2/3: CLICK! Viral Freeze-Frame locks rigid selfie pose!",
            "3/3: DOMINO! Ferret taps stiff statue clean over!",
        ],
        GearKind::HoaReadingGlasses => [
            "1/3: Glaring sternly down HOA Reading Glasses...",
            "2/3: VIOLATION! 6 heavy orange fine tickets rain down!",
            "3/3: Crushed by citations—clutter sinks under fines!",
        ],
        GearKind::RecallLoopThruster => [
            "1/3: Sprinting forward laying glowing recall trail...",
            "2/3: VHS-REWIND! Zipping back + dropping echo decoy!",
            "3/3: BOOM! Temporal decoy blasts pursuers skyward!",
        ],
        GearKind::ElasticNoodleRig => [
            "1/3: Anchoring hind paws & stretching plush noodle...",
            "2/3: TWANG! Slingshot Noodle Snap rockets across stage!",
            "3/3: Elastic recoil clears clutter in a plush blur!",
        ],
        GearKind::JumpPadDispenser => [
            "1/3: Deploying glowing Kinetic Stunt Jump-Pad ahead...",
            "2/3: BOING-BWOMP! Jump-Pad catapults target sky-high!",
            "3/3: Involuntary space program—ferret vaults up too!",
        ],
        GearKind::PocketVoidPack => [
            "1/3: Opening dark-violet Pocket-Void black hole...",
            "2/3: SCHLURP! Pocket black hole inhales all clutter!",
            "3/3: SUPERNOVA BELCH! Blasting stored pile at 28 m/s!",
        ],
        GearKind::PopcornKettlePack => [
            "1/3: Heating red-striped Popcorn Kettle—kernels rattle!",
            "2/3: POP-POP-POP! Exploding buttered popcorn trail!",
            "3/3: Hot-skillet bounce frenzy pops crowd skyward!",
        ],
        _ => return None,
    };
    Some(labels)
}

fn radial_props() -> [PreviewPropPose; PREVIEW_PROP_COUNT] {
    std::array::from_fn(|i| PreviewPropPose {
        pos_m: RADIAL_PROP_REST[i],
        rot_euler_rad: [0.0, i as f32 * 0.7, 0.0],
        scale: 1.0,
        visible: true,
    })
}

// ---------------------------------------------------------------------------
// Head (50..60)
// ---------------------------------------------------------------------------

fn eval_nano_noodle(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let cyan = GearKind::NanoNoodleHelmet.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [0.98, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.06, 0.0, 0.0];
            f.ferret_scale = lerp(1.0, PREVIEW_NANO_NOODLE_MIN_SCALE, ease_out(t));
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.06, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(1.12, 0.24, ease_out(t));
            f.vfx.ring_color_rgb = cyan;
        }
        1 => {
            f.ferret_scale = PREVIEW_NANO_NOODLE_MIN_SCALE;
            let hit_t = 0.26_f32;
            if t < hit_t {
                let dash = ease_out((t / hit_t).clamp(0.0, 1.0));
                f.ferret_pos_m = [
                    lerp(-1.06, 0.62, dash),
                    (dash * PI).sin() * 0.24,
                    lerp(0.0, 0.22, dash),
                ];
                f.ferret_anim_input.horiz_speed_mps = 18.0;
                f.ferret_anim_input.is_sprinting = true;
            } else {
                let post = ease_out(((t - hit_t) / (1.0 - hit_t)).clamp(0.0, 1.0));
                f.ferret_pos_m = [
                    lerp(0.42, 0.16, post),
                    (post * PI).sin() * 0.18,
                    lerp(0.22, 0.26, post),
                ];
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.82, 0.22, 0.0];
                f.vfx.ring_radius_m = lerp(0.30, 2.05, post);
                f.vfx.ring_color_rgb = cyan;
                f.camera_shake_m = shake_pulse(post, 0.085);
                f.dummy.pos_m = [0.98 + post * 0.92, (post * PI).sin() * 1.38, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -post * 3.4];
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        base[0] + post * 0.85,
                        (post * PI).sin() * 1.02,
                        base[2] + side * post * 0.44,
                    ];
                    prop.rot_euler_rad = [post * 7.2, i as f32, -post * 6.0];
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.82, 0.32, 0.0],
                    color_rgb: cyan,
                    count: 18,
                    speed_mps: 5.4,
                    size_m: 0.12,
                });
            }
        }
        _ => {
            let pop = ease_out(t);
            f.ferret_pos_m = [0.16, (t * PI).sin() * 0.16, 0.26];
            f.ferret_scale = lerp(PREVIEW_NANO_NOODLE_MIN_SCALE, 1.0, pop);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.16, 0.14, 0.26];
            f.vfx.ring_radius_m = lerp(0.22, 1.28, pop);
            f.vfx.ring_color_rgb = cyan;
            f.dummy.pos_m = [1.88, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.85, 0.0, base[2] + side * 0.44];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

fn eval_shadow_dook(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let indigo = GearKind::ShadowDookHeadband.accent_rgb();
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.05, (t * PI).sin() * 0.14, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.05, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.25, ease_out(t));
            f.vfx.ring_color_rgb = indigo;
        }
        1 => {
            let x = lerp(-1.05, 1.02, ease_out(t));
            let z = (t * TAU * 1.5).sin() * 0.44;
            f.ferret_pos_m = [x, (t * TAU * 2.0).sin().abs() * 0.28, z];
            f.ferret_yaw_rad = FRAC_PI_2 - (t * TAU * 1.5).cos() * 0.35;
            f.ferret_anim_input.horiz_speed_mps = 16.0;
            f.ferret_anim_input.is_sprinting = true;
            // Fluttering ninja ribbon trail + flanking shadow smoke dome.
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [x - 0.58, 0.46, z - 0.22];
            f.vfx.tether_end_m = [x, 0.42, z];
            f.vfx.tether_color_rgb = indigo;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [x - 0.18, 0.45, -z * 0.75];
            f.vfx.dome_radius_m = 0.62;
            f.vfx.dome_color_rgb = indigo;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.85, 0.42, 0.0],
                    color_rgb: [0.88, 0.90, 0.98],
                    count: 20,
                    speed_mps: 4.6,
                    size_m: 0.14,
                });
            }
            let hit = ease_out(((t - 0.38) / 0.62).clamp(0.0, 1.0));
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + hit * 0.52,
                    (hit * PI).sin() * (0.72 + (i as f32) * 0.08),
                    base[2] + side * hit * 0.48,
                ];
                prop.rot_euler_rad = [hit * 5.8, i as f32, -hit * 4.8];
            }
            if hit > 0.0 {
                f.dummy.pos_m = [1.14 + hit * 0.56, (hit * PI).sin() * 0.85, -0.25 * hit];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -hit * 2.1];
                f.dummy.panicked = true;
            }
        }
        _ => {
            f.ferret_pos_m = [0.22, 0.0, 0.18];
            f.ferret_yaw_rad = 0.35;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.22, 0.12, 0.18];
            f.vfx.ring_radius_m = lerp(0.30, 1.40, ease_out(t));
            f.vfx.ring_color_rgb = [0.85, 0.88, 0.96];
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.95, 0.40, 0.0],
                    color_rgb: [0.88, 0.90, 0.98],
                    count: 16,
                    speed_mps: 3.8,
                    size_m: 0.13,
                });
            }
            f.dummy.pos_m = [1.70, 0.0, -0.25];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.52];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.52, 0.0, base[2] + side * 0.48];
                prop.rot_euler_rad = [1.3, i as f32, -1.1];
            }
        }
    }
}

fn eval_tesla_static(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let bolt = GearKind::TeslaStaticHelmet.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.14, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_roll_rad = (t * TAU * 3.0).sin() * 0.42;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-1.14, 0.42, 0.0];
            f.vfx.dome_radius_m = lerp(0.36, 0.72, ease_out(t));
            f.vfx.dome_color_rgb = bolt;
        }
        1 => {
            let jitter = (t * 48.0).sin() * 0.08;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.84, 0.56, 0.0];
            f.vfx.beam_end_m = [0.42, 0.42 + jitter, 0.36];
            f.vfx.beam_radius_m = 0.065;
            f.vfx.beam_color_rgb = bolt;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [0.42, 0.42 + jitter, 0.36];
            f.vfx.tether_end_m = [1.14, 0.62 - jitter, 0.0];
            f.vfx.tether_color_rgb = [0.85, 0.96, 1.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.14, 0.14, 0.0];
            f.vfx.ring_radius_m = 0.45 + (t * 28.0).sin().abs() * 0.55;
            f.vfx.ring_color_rgb = bolt;
            f.camera_shake_m = shake_pulse(t, 0.065);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.14, 0.62, 0.0],
                    color_rgb: bolt,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.12,
                });
            }
            f.dummy.pos_m = [1.14 + (t * 52.0).sin() * 0.07, (t * 40.0).cos().abs() * 0.16, 0.0];
            f.dummy.lean_rad = (t * 44.0).sin() * 0.38;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    base[0] + (t * 38.0 + i as f32).sin() * 0.08,
                    (t * 32.0 + i as f32).cos().abs() * 0.24,
                    base[2],
                ];
                prop.rot_euler_rad = [(t * 30.0).sin() * 0.5, i as f32, (t * 28.0).cos() * 0.5];
            }
        }
        _ => {
            let pop = ease_out(t);
            f.dummy.pos_m = [1.14 + pop * 0.62, (pop * PI).sin() * 0.72, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -pop * 1.65];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + pop * 0.44,
                    (pop * PI).sin() * 0.52,
                    base[2] + side * pop * 0.36,
                ];
                prop.rot_euler_rad = [pop * 4.5, i as f32, -pop * 3.8];
            }
        }
    }
}

fn eval_rooster_crown(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let crimson = GearKind::RoosterCrown.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.10, 0.0, 0.0];
    let chicken_z = [-0.46_f32, 0.0_f32, 0.46_f32];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.32 * (t * PI).sin();
            f.ferret_anim_input.dook_timer_secs = 0.55;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.18, 0.48, 0.0];
            f.vfx.ring_radius_m = lerp(0.20, 1.32, ease_out(t));
            f.vfx.ring_color_rgb = crimson;
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t > 0.35,
                    pos_m: [-1.58 + (i == 1) as u8 as f32 * 0.16, 0.06, chicken_z[i]],
                    scale: lerp(0.4, 1.0, t),
                    pulse_t: t,
                    color_rgb: [0.98, 0.96, 0.92],
                };
            }
        }
        1 => {
            let run = ease_out(t);
            for i in 0..PREVIEW_STICKY_COUNT {
                let lead = if i == 1 { 0.34 } else { 0.0 };
                let x = lerp(-1.55, 1.65, run) + lead;
                let hop = (t * TAU * 4.5 + i as f32 * 1.3).sin().abs() * 0.36;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [x, hop + 0.04, chicken_z[i]],
                    scale: 1.0,
                    pulse_t: t,
                    color_rgb: [0.98, 0.96, 0.92],
                };
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.90, 0.35, 0.0],
                    color_rgb: [0.98, 0.94, 0.86],
                    count: 18,
                    speed_mps: 4.5,
                    size_m: 0.12,
                });
            }
            let hit = ease_out(((t - 0.32) / 0.68).clamp(0.0, 1.0));
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + hit * 0.58,
                    (hit * PI).sin() * 0.86,
                    base[2] + side * hit * 0.42,
                ];
                prop.rot_euler_rad = [hit * 6.0, i as f32, -hit * 5.2];
            }
            if hit > 0.18 {
                let dh = ((hit - 0.18) / 0.82).clamp(0.0, 1.0);
                f.dummy.pos_m = [1.10 + dh * 0.72, (dh * PI).sin() * 1.05, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -dh * 2.5];
                f.dummy.panicked = true;
                f.camera_shake_m = shake_pulse(dh, 0.065);
            }
        }
        _ => {
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t < 0.35,
                    pos_m: [1.75 + t * 0.8, 0.18, chicken_z[i]],
                    scale: (1.0 - t * 2.2).max(0.25),
                    pulse_t: t,
                    color_rgb: [0.98, 0.96, 0.92],
                };
            }
            f.dummy.pos_m = [1.82, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.58, 0.0, base[2] + side * 0.42];
                prop.rot_euler_rad = [1.3, i as f32, -1.1];
            }
        }
    }
}

fn eval_pinata_sombrero(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let fiesta = GearKind::PinataSombrero.accent_rgb();
    let candy_colors = [[0.98, 0.30, 0.70], [0.99, 0.84, 0.16], [0.22, 0.90, 0.96]];
    let candy_land = [
        [0.18_f32, 0.14_f32, 0.34_f32],
        [0.44_f32, 0.14_f32, -0.06_f32],
        [0.24_f32, 0.14_f32, -0.38_f32],
    ];
    f.ferret_pos_m = [-0.96, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.34, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-0.96, (t * PI).sin() * 0.24, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.96, 0.52, 0.0];
            f.vfx.ring_radius_m = lerp(0.18, 1.05, ease_out(t));
            f.vfx.ring_color_rgb = fiesta;
        }
        1 => {
            let arc = ease_out(t);
            for i in 0..PREVIEW_STICKY_COUNT {
                let dst = candy_land[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        lerp(-0.92, dst[0], arc),
                        lerp(0.68, dst[1], arc) + (arc * PI).sin() * (0.62 + i as f32 * 0.08),
                        lerp(0.0, dst[2], arc),
                    ],
                    scale: 1.0,
                    pulse_t: t,
                    color_rgb: candy_colors[i],
                };
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.88, 0.68, 0.0],
                    color_rgb: fiesta,
                    count: 22,
                    speed_mps: 4.8,
                    size_m: 0.13,
                });
            }
            let dive = ease_out(((t - 0.34) / 0.66).clamp(0.0, 1.0));
            f.dummy.pos_m = [lerp(1.34, 0.48, dive), (dive * PI).sin() * 0.46, 0.0];
            f.dummy.lean_rad = 0.85 * dive;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    lerp(base[0], 0.32 + (i as f32 - 1.5) * 0.22, dive * 0.72),
                    (dive * TAU).sin().abs() * 0.28,
                    lerp(base[2], (i % 2) as f32 * 0.30 - 0.15, dive * 0.72),
                ];
                prop.rot_euler_rad = [dive * 4.2, i as f32, -dive * 3.6];
            }
        }
        _ => {
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: candy_land[i],
                    scale: 1.0,
                    pulse_t: t,
                    color_rgb: candy_colors[i],
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.36, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.68, ease_out(t));
            f.vfx.ring_color_rgb = fiesta;
            f.camera_shake_m = shake_pulse(t, 0.06);
            f.dummy.pos_m = [0.46, (t * TAU * 1.5).sin().abs() * 0.22, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, 1.48];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = (i as f32) * FRAC_PI_2 + t * 2.0;
                prop.pos_m = [0.36 + ang.cos() * 0.56, (t * PI).sin() * 0.38, ang.sin() * 0.50];
                prop.rot_euler_rad = [4.0 + t * 4.0, ang, -3.5];
            }
        }
    }
}

fn eval_conductor_cap(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let steam = [0.88, 0.94, 1.0];
    let blue = GearKind::ConductorCap.accent_rgb();
    match phase {
        0 => {
            f.ferret_pos_m = [-1.02, 0.0, -0.32];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.dook_timer_secs = 0.45;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.02, 0.55, -0.32];
            f.vfx.ring_radius_m = lerp(0.18, 1.22, ease_out(t));
            f.vfx.ring_color_rgb = steam;
            f.dummy.pos_m = [-0.25, 0.0, -0.32];
        }
        1 => {
            let ang = lerp(-PI * 0.85, PI * 0.65, t);
            let fx = ang.cos() * 1.12;
            let fz = ang.sin() * 0.58;
            f.ferret_pos_m = [fx, (t * TAU * 3.0).sin().abs() * 0.10, fz];
            f.ferret_yaw_rad = (-ang.sin()).atan2(ang.cos());
            f.ferret_anim_input.horiz_speed_mps = 14.0;
            f.ferret_anim_input.is_sprinting = true;
            let lag_d = ang - 0.58;
            let dx = lag_d.cos() * 1.12;
            let dz = lag_d.sin() * 0.58;
            f.dummy.pos_m = [dx, (t * TAU * 3.0).cos().abs() * 0.14, dz];
            f.dummy.lean_rad = -0.32;
            f.dummy.panicked = true;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [fx, 0.34, fz];
            f.vfx.tether_end_m = [dx, 0.45, dz];
            f.vfx.tether_color_rgb = blue;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let lag = ang - 0.95 - (i as f32) * 0.34;
                prop.pos_m = [lag.cos() * 1.06, 0.10, lag.sin() * 0.54];
                prop.rot_euler_rad = [0.0, lag, (t * 8.0 + i as f32).sin() * 0.35];
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [fx, 0.62, fz],
                    color_rgb: steam,
                    count: 14,
                    speed_mps: 3.4,
                    size_m: 0.13,
                });
            }
        }
        _ => {
            let whip = ease_out(t);
            f.ferret_pos_m = [-0.52, 0.0, 0.52];
            f.ferret_yaw_rad = 0.25;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.68, 0.28, 0.12];
            f.vfx.ring_radius_m = lerp(0.28, 1.65, whip);
            f.vfx.ring_color_rgb = blue;
            f.dummy.pos_m = [lerp(0.10, 1.88, whip), (whip * PI).sin() * 1.15, lerp(0.50, -0.35, whip)];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -whip * 3.2];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                prop.pos_m = [
                    lerp(0.45, 1.72, whip),
                    (whip * PI).sin() * (0.78 + (i as f32) * 0.08),
                    (i as f32 - 1.5) * 0.42,
                ];
                prop.rot_euler_rad = [whip * 6.5, i as f32, -whip * 5.2];
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.65, 0.45, 0.15],
                    color_rgb: blue,
                    count: 16,
                    speed_mps: 5.0,
                    size_m: 0.12,
                });
            }
        }
    }
}

fn eval_beehive_wig(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let honey = GearKind::BeehiveWig.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.20, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [lerp(-0.82, 0.92, t), 0.50 + (t * PI).sin() * 0.44, 0.0];
            f.vfx.projectile_radius_m = 0.15;
            f.vfx.projectile_color_rgb = honey;
            f.dummy.pos_m = [0.96, 0.0, 0.0];
        }
        1 => {
            let dx = 0.85 + (t * TAU * 1.5).sin() * 0.55;
            let dz = (t * TAU * 2.0).cos() * 0.48;
            f.dummy.pos_m = [dx, (t * TAU * 4.0).sin().abs() * 0.28, dz];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + (t * TAU * 3.0), (t * 14.0).sin() * 0.35];
            f.dummy.panicked = true;
            // Orbiting cartoon bee swarm halo + chasing bee projectile around dummy!
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [dx, 0.62, dz];
            f.vfx.dome_radius_m = 0.68;
            f.vfx.dome_color_rgb = honey;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [
                dx + (t * TAU * 4.0).cos() * 0.58,
                0.76 + (t * 18.0).sin() * 0.18,
                dz + (t * TAU * 4.0).sin() * 0.58,
            ];
            f.vfx.projectile_radius_m = 0.12;
            f.vfx.projectile_color_rgb = [0.16, 0.14, 0.10];
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.96, 0.56, 0.0],
                    color_rgb: honey,
                    count: 16,
                    speed_mps: 3.8,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((t - (i as f32) * 0.16) / 0.55).clamp(0.0, 1.0);
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + hit * 0.38,
                    (hit * PI).sin() * 0.55,
                    base[2] + side * hit * 0.42,
                ];
                prop.rot_euler_rad = [hit * 4.8, i as f32, -hit * 4.2];
            }
        }
        _ => {
            let bolt = ease_out(t);
            f.dummy.pos_m = [lerp(0.85, 1.98, bolt), (bolt * PI).sin() * 0.62, 0.28];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -bolt * 1.9];
            f.dummy.panicked = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.45, 0.35, 0.20];
            f.vfx.ring_radius_m = lerp(0.35, 1.35, bolt);
            f.vfx.ring_color_rgb = honey;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.38, 0.0, base[2] + side * 0.42];
                prop.rot_euler_rad = [1.2, i as f32, -1.0];
            }
        }
    }
}

fn eval_wifi_router(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let wifi = GearKind::WifiRouterCrown.accent_rgb();
    let dead_red = [0.98, 0.24, 0.24];
    f.ferret_pos_m = [-0.94, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [0.92, 0.0, 0.0];
    match phase {
        0 => {
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.94, 0.56, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 1.65, ease_out(t));
            f.vfx.ring_color_rgb = wifi;
        }
        1 => {
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.14, 0.0];
            f.vfx.ring_radius_m = 1.65 + (t * 16.0).sin() * 0.18;
            f.vfx.ring_color_rgb = if (t * 10.0) as usize % 2 == 0 { dead_red } else { wifi };
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.15, 0.55, 0.0];
            f.vfx.dome_radius_m = 1.45;
            f.vfx.dome_color_rgb = dead_red;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.94, 0.58, 0.0],
                    color_rgb: dead_red,
                    count: 14,
                    speed_mps: 3.6,
                    size_m: 0.11,
                });
            }
            // Phone-staring dummy spins frantically 360° drifting blindly into props!
            f.dummy.pos_m = [0.92 + (t * TAU).cos() * 0.34, 0.0, (t * TAU).sin() * 0.38];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 3.2, (t * 10.0).sin() * 0.22];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0], (t * 18.0 + i as f32).sin().abs() * 0.12, base[2]];
            }
        }
        _ => {
            let trip = ease_out(t);
            f.dummy.pos_m = [1.18 + trip * 0.42, (trip * PI).sin() * 0.44, 0.22];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + 1.2, 1.52 * trip];
            f.dummy.panicked = true;
            f.camera_shake_m = shake_pulse(t, 0.055);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + trip * 0.42),
                    (trip * PI).sin() * 0.56,
                    base[2] * (1.0 + trip * 0.42),
                ];
                prop.rot_euler_rad = [trip * 4.8, i as f32, -trip * 4.0];
            }
        }
    }
}

fn eval_tinfoil_hat(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let beam_green = [0.22, 0.98, 0.46];
    let foil = GearKind::TinfoilHat.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    let ufo_x = 0.92_f32;
    let ufo_y = 1.56_f32;
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.25 * t;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.18, 0.62, 0.0];
            f.vfx.ring_radius_m = lerp(0.15, 0.92, ease_out(t));
            f.vfx.ring_color_rgb = beam_green;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [lerp(1.92, ufo_x, ease_out(t)), lerp(1.98, ufo_y, ease_out(t)), 0.0],
                scale: 1.0,
                pulse_t: t,
                color_rgb: foil,
            };
            f.dummy.pos_m = [ufo_x, 0.0, 0.0];
        }
        1 => {
            let hover_y = ufo_y + (t * TAU * 1.5).sin() * 0.06;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [ufo_x, hover_y, 0.0],
                scale: 1.0,
                pulse_t: t,
                color_rgb: foil,
            };
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [ufo_x, hover_y - 0.12, 0.0];
            f.vfx.cone_dir = [0.0, -1.0, 0.0];
            f.vfx.cone_length_m = hover_y - 0.08;
            f.vfx.cone_radius_m = 0.68;
            f.vfx.cone_color_rgb = beam_green;
            let hoist = ease_out(t);
            f.dummy.pos_m = [ufo_x, lerp(0.0, 0.96, hoist), 0.0];
            f.dummy.rot_euler_rad = [0.22, -FRAC_PI_2 + t * TAU * 2.4, (t * 8.0).sin() * 0.35];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let ang = t * TAU * 1.4 + i as f32 * FRAC_PI_2;
                prop.pos_m = [
                    lerp(base[0], ufo_x + ang.cos() * 0.42, hoist),
                    lerp(0.0, 0.68 + (i as f32) * 0.12, hoist),
                    lerp(base[2], ang.sin() * 0.42, hoist),
                ];
                prop.rot_euler_rad = [t * 3.8, ang, -t * 3.0];
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [ufo_x, 0.25, 0.0],
                    color_rgb: beam_green,
                    count: 16,
                    speed_mps: 3.4,
                    size_m: 0.12,
                });
            }
        }
        _ => {
            let drop = ease_out(t);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: t < 0.72,
                pos_m: [ufo_x + t * 0.95, ufo_y + t * 0.75, 0.0],
                scale: 1.0,
                pulse_t: t,
                color_rgb: foil,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [ufo_x, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.75, drop);
            f.vfx.ring_color_rgb = beam_green;
            f.camera_shake_m = shake_pulse(drop, 0.07);
            f.dummy.pos_m = [ufo_x + drop * 0.56, lerp(0.96, 0.0, drop) + (drop * PI).sin() * 0.26, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + drop * TAU, -1.52 * drop];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = i as f32 * FRAC_PI_2 + 0.4;
                let r = lerp(0.42, 1.15, drop);
                prop.pos_m = [ufo_x + ang.cos() * r, (drop * PI).sin() * 0.45, ang.sin() * r];
                prop.rot_euler_rad = [drop * 5.0, ang, -drop * 4.5];
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [ufo_x, 0.35, 0.0],
                    color_rgb: beam_green,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
        }
    }
}

fn eval_traffic_warden(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let amber = GearKind::TrafficWardenCap.accent_rgb();
    let stop_red = [0.98, 0.18, 0.18];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.10, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.ferret_anim_input.dook_timer_secs = 0.40;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.10, 0.52, 0.0];
            f.vfx.ring_radius_m = lerp(0.20, 0.96, t);
            f.vfx.ring_color_rgb = amber;
            f.dummy.pos_m = [lerp(1.52, 0.85, t), (t * TAU * 2.0).sin().abs() * 0.08, 0.0];
        }
        1 => {
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.74, 0.48, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 2.25;
            f.vfx.cone_radius_m = 0.78;
            f.vfx.cone_color_rgb = stop_red;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.65, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.95, ease_out(t));
            f.vfx.ring_color_rgb = amber;
            f.camera_shake_m = shake_pulse(t, 0.065);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.65, 0.55, 0.0],
                    color_rgb: stop_red,
                    count: 16,
                    speed_mps: 4.2,
                    size_m: 0.12,
                });
            }
            // Instant screeching brake nose-stand freeze then tip!
            f.dummy.pos_m = [0.85 - (t * 0.16), 0.0, 0.0];
            f.dummy.lean_rad = 0.72 * ease_out(t);
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] - 0.18 * ease_out(t), (t * PI).sin() * 0.22, base[2]];
                prop.rot_euler_rad = [0.0, i as f32, 0.65 * ease_out(t)];
            }
        }
        _ => {
            let lurch = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.65, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.40, 1.65, lurch);
            f.vfx.ring_color_rgb = [0.22, 0.92, 0.36];
            f.dummy.pos_m = [0.69 + lurch * 0.85, (lurch * PI).sin() * 0.56, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * lurch];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + lurch * 0.58, (lurch * PI).sin() * 0.50, base[2]];
                prop.rot_euler_rad = [lurch * 5.2, i as f32, -lurch * 4.5];
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Face (60..70)
// ---------------------------------------------------------------------------

fn eval_quantum_swap(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let cyan = GearKind::QuantumSwapShades.accent_rgb();
    f.props = right_side_rest_props();
    match phase {
        0 => {
            // Ferret mid-sky-dive on the left locking cyan beam onto standing dummy on the right.
            f.ferret_pos_m = [-1.06, 0.78 * ease_out(t), 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = 0.28 * t;
            f.ferret_anim_input.on_floor = t < 0.2;
            f.dummy.pos_m = [1.14, 0.0, 0.0];
            f.vfx.beam_visible = t > 0.25;
            f.vfx.beam_start_m = [-0.74, f.ferret_pos_m[1] + 0.44, 0.0];
            f.vfx.beam_end_m = [1.14, 0.52, 0.0];
            f.vfx.beam_radius_m = 0.048;
            f.vfx.beam_color_rgb = cyan;
        }
        1 => {
            let fly = ease_out(t);
            // Instant swap! Ferret stands safely at [1.14, 0.0, 0.0] while dummy inherits sky-dive!
            f.ferret_pos_m = [1.14, 0.0, 0.0];
            f.ferret_yaw_rad = -FRAC_PI_2;
            f.dummy.pos_m = [lerp(-1.06, 0.56, fly), lerp(0.78, 0.0, fly) + (fly * PI).sin() * 0.55, 0.0];
            f.dummy.rot_euler_rad = [0.0, FRAC_PI_2, -fly * 3.1];
            f.dummy.panicked = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.14, 0.24, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.42, fly);
            f.vfx.ring_color_rgb = cyan;
            f.camera_shake_m = shake_pulse(fly, 0.065);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-1.06, 0.78, 0.0],
                    color_rgb: cyan,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((t - 0.48) / 0.52).clamp(0.0, 1.0);
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + hit * 0.35,
                    (hit * PI).sin() * 0.62,
                    base[2] + side * hit * 0.45,
                ];
                prop.rot_euler_rad = [hit * 5.2, i as f32, -hit * 4.4];
            }
        }
        _ => {
            f.ferret_pos_m = [1.14, 0.0, 0.0];
            f.ferret_yaw_rad = -FRAC_PI_2 + 0.25;
            f.dummy.pos_m = [0.56, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.35, 0.0, base[2] + side * 0.45];
                prop.rot_euler_rad = [1.3, i as f32, -1.1];
            }
        }
    }
}

fn eval_phase_shift(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let holo = GearKind::PhaseShiftVisor.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [0.76, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.24, 0.0, 0.0];
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-1.24, 0.42, 0.0];
            f.vfx.dome_radius_m = lerp(0.28, 0.62, ease_out(t));
            f.vfx.dome_color_rgb = holo;
        }
        1 => {
            let x = lerp(-1.24, 0.74, ease_out(t));
            f.ferret_pos_m = [x, 0.0, 0.0];
            f.ferret_anim_input.horiz_speed_mps = 12.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [x, 0.42, 0.0];
            f.vfx.dome_radius_m = 0.62 + (t * 24.0).sin() * 0.05;
            f.vfx.dome_color_rgb = holo;
            // Props & dummy stay untouched as ferret phases straight through them!
            f.dummy.panicked = t > 0.65;
        }
        _ => {
            let pop = ease_out(t);
            f.ferret_pos_m = [0.74, (t * PI).sin() * 0.16, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.74, 0.24, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 2.15, pop);
            f.vfx.ring_color_rgb = holo;
            f.camera_shake_m = shake_pulse(pop, 0.09);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.74, 0.46, 0.0],
                    color_rgb: holo,
                    count: 22,
                    speed_mps: 6.0,
                    size_m: 0.14,
                });
            }
            f.dummy.pos_m = [0.76 + pop * 1.12, (pop * PI).sin() * 1.32, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -pop * 3.2];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + (base[0] - 0.74).signum() * pop * 0.78,
                    (pop * PI).sin() * 0.96,
                    base[2] + side * pop * 0.56,
                ];
                prop.rot_euler_rad = [pop * 6.8, i as f32, -pop * 6.0];
            }
        }
    }
}

fn eval_watermelon_smile(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let melon = GearKind::WatermelonSmile.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.02, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.18 * t;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.90, 0.44, 0.0];
            f.vfx.ring_radius_m = lerp(0.14, 0.58, t);
            f.vfx.ring_color_rgb = melon;
        }
        1 => {
            let pip_cycle = (t * 7.0).fract();
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [
                lerp(-0.86, 1.02, pip_cycle),
                0.48 + (pip_cycle * PI).sin() * 0.14,
                ((t * 14.0).sin()) * 0.12,
            ];
            f.vfx.projectile_radius_m = 0.09;
            f.vfx.projectile_color_rgb = [0.10, 0.10, 0.12];
            f.ferret_pos_m = [-1.22 - (t * 42.0).sin().abs() * 0.08, 0.0, 0.0];
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.82, 0.48, 0.0],
                    color_rgb: melon,
                    count: 14,
                    speed_mps: 4.5,
                    size_m: 0.10,
                });
            }
            // Rapid seed micro-impulses juggle dummy & props bouncing continuously in mid-air!
            f.dummy.pos_m = [1.02 + t * 0.42, 0.42 + (t * TAU * 4.5).sin().abs() * 0.56, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 2.8, (t * 20.0).sin() * 0.42];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    base[0] + t * 0.35,
                    0.22 + (t * TAU * 3.5 + i as f32).sin().abs() * 0.65,
                    base[2],
                ];
                prop.rot_euler_rad = [t * 8.0, i as f32 + t * 5.0, -t * 7.2];
            }
        }
        _ => {
            let fall = ease_out(t);
            f.dummy.pos_m = [1.44 + fall * 0.32, lerp(0.58, 0.0, fall), 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * fall];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + 0.35, lerp(0.45, 0.0, fall), base[2]];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

fn eval_party_kazoo(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let pink = GearKind::PartyKazooMask.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.06, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.88, 0.44, 0.0];
            f.vfx.ring_radius_m = lerp(0.12, 0.46, t);
            f.vfx.ring_color_rgb = pink;
        }
        1 => {
            // Unfurls fast out to dummy ribs then snaps back!
            let ext = if t < 0.45 {
                ease_out(t / 0.45)
            } else {
                1.0 - ease_out((t - 0.45) / 0.55)
            };
            f.vfx.beam_visible = ext > 0.05;
            f.vfx.beam_start_m = [-0.86, 0.48, 0.0];
            f.vfx.beam_end_m = [lerp(-0.76, 1.06, ext), 0.56, 0.0];
            f.vfx.beam_radius_m = 0.085;
            f.vfx.beam_color_rgb = pink;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.02, 0.56, 0.0],
                    color_rgb: pink,
                    count: 16,
                    speed_mps: 4.2,
                    size_m: 0.12,
                });
            }
            let tickle = ((t - 0.28) / 0.72).clamp(0.0, 1.0);
            f.dummy.pos_m = [1.06 + tickle * 0.24, (tickle * TAU * 2.5).sin().abs() * 0.26, 0.0];
            f.dummy.lean_rad = -0.68 * tickle;
            f.dummy.panicked = tickle > 0.0;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0], (tickle * PI).sin() * 0.48, base[2]];
                prop.rot_euler_rad = [tickle * 3.2, i as f32, -tickle * 3.0];
            }
        }
        _ => {
            // Giggle-flop on the floor kicking helplessly!
            f.dummy.pos_m = [1.30, (t * TAU * 3.0).sin().abs() * 0.14, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.46 + (t * TAU * 3.0).sin() * 0.24];
            f.dummy.panicked = true;
        }
    }
}

fn eval_frog_tongue(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let frog = GearKind::FrogTongueSnout.accent_rgb();
    let tongue_pink = [0.98, 0.42, 0.62];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.08, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.ferret_anim_input.is_crouching = true;
            f.dummy.pos_m = [1.18, 0.0, 0.0];
            f.vfx.tether_visible = t > 0.45;
            f.vfx.tether_start_m = [-0.74, 0.44, 0.0];
            f.vfx.tether_end_m = [lerp(-0.74, 1.18, ((t - 0.45) / 0.55).clamp(0.0, 1.0)), 0.52, 0.0];
            f.vfx.tether_color_rgb = tongue_pink;
        }
        1 => {
            // Sticky tongue yanks & whip-swings dummy in a giant overhead arc!
            let swing = ease_out(t);
            let arc_x = lerp(1.18, -0.25, swing);
            let arc_y = (swing * PI).sin() * 1.18;
            let arc_z = (swing * PI).sin() * 0.42;
            f.dummy.pos_m = [arc_x, arc_y, arc_z];
            f.dummy.rot_euler_rad = [swing * 3.5, -FRAC_PI_2, -swing * 2.8];
            f.dummy.panicked = true;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-0.74, 0.44, 0.0];
            f.vfx.tether_end_m = [arc_x, arc_y + 0.42, arc_z];
            f.vfx.tether_color_rgb = tongue_pink;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.18, 0.52, 0.0],
                    color_rgb: frog,
                    count: 14,
                    speed_mps: 3.8,
                    size_m: 0.11,
                });
            }
        }
        _ => {
            let fling = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.65, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 1.72, fling);
            f.vfx.ring_color_rgb = frog;
            f.dummy.pos_m = [lerp(-0.25, 1.74, fling), (fling * PI).sin() * 0.72, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 - fling * 1.6];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + fling * 0.56,
                    (fling * PI).sin() * 0.76,
                    base[2] + side * fling * 0.44,
                ];
                prop.rot_euler_rad = [fling * 5.8, i as f32, -fling * 5.0];
            }
        }
    }
}

fn eval_spaghetti_mustache(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let marinara = GearKind::SpaghettiMustache.accent_rgb();
    let ball_z = [-0.48_f32, 0.0_f32, 0.48_f32];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.12, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.22 * (t * PI).sin();
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.88, 0.42, 0.0];
            f.vfx.ring_radius_m = lerp(0.18, 0.85, t);
            f.vfx.ring_color_rgb = marinara;
        }
        1 => {
            let roll = ease_out(t);
            for i in 0..PREVIEW_STICKY_COUNT {
                let x = lerp(-0.78, 1.56, roll);
                let bounce = (t * TAU * 2.5 + i as f32 * 0.9).sin().abs() * 0.36;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [x, 0.34 + bounce, ball_z[i]],
                    scale: 0.62,
                    pulse_t: t,
                    color_rgb: marinara,
                };
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.74, 0.45, 0.0],
                    color_rgb: marinara,
                    count: 16,
                    speed_mps: 4.4,
                    size_m: 0.13,
                });
            }
            let hit = ease_out(((t - 0.34) / 0.66).clamp(0.0, 1.0));
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + hit * 0.62,
                    (hit * PI).sin() * 0.88,
                    base[2] + side * hit * 0.42,
                ];
                prop.rot_euler_rad = [hit * 6.5, i as f32, -hit * 5.8];
            }
            if hit > 0.16 {
                let dh = ((hit - 0.16) / 0.84).clamp(0.0, 1.0);
                f.dummy.pos_m = [1.12 + dh * 0.72, (dh * PI).sin() * 0.98, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -dh * 2.8];
                f.dummy.panicked = true;
                f.camera_shake_m = shake_pulse(dh, 0.075);
            }
        }
        _ => {
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [1.56 - t * 0.24, 0.34 + (t * TAU).sin().abs() * 0.16, ball_z[i]],
                    scale: 0.62,
                    pulse_t: t,
                    color_rgb: marinara,
                };
            }
            f.dummy.pos_m = [1.84, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.62, 0.0, base[2] + side * 0.42];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

fn eval_bedsheet_ghost(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let ghost = GearKind::BedsheetGhostMask.accent_rgb();
    let spooky_cyan = [0.68, 0.96, 1.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.ferret_pos_m = [-1.12, 0.18 + (t * TAU).sin() * 0.08, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.12, 0.32, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 1.45, ease_out(t));
            f.vfx.ring_color_rgb = spooky_cyan;
            f.dummy.pos_m = [0.76, 0.0, 0.0];
        }
        1 => {
            f.ferret_pos_m = [-1.12, 0.22 + (t * TAU * 1.5).sin() * 0.08, 0.0];
            let chase = ease_out(t);
            let dummy_x = lerp(0.76, 1.66, chase);
            f.dummy.pos_m = [dummy_x, (t * TAU * 3.0).sin().abs() * 0.22, 0.0];
            f.dummy.lean_rad = 0.45;
            f.dummy.panicked = true;
            for i in 0..PREVIEW_STICKY_COUNT {
                let z_off = (i as f32 - 1.0) * 0.42;
                let hop = (t * TAU * 4.0 + i as f32 * 1.2).sin().abs() * 0.44;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [lerp(-0.48, dummy_x - 0.24, chase), 0.24 + hop, z_off],
                    scale: 0.92,
                    pulse_t: t,
                    color_rgb: ghost,
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    lerp(base[0], dummy_x - 0.18, chase * 0.65),
                    (t * TAU * 3.0 + i as f32).sin().abs() * 0.34,
                    base[2] * 0.72,
                ];
                prop.rot_euler_rad = [(t * 8.0).sin() * 0.5, i as f32, (t * 8.0).cos() * 0.5];
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.92, 0.52, 0.0],
                    color_rgb: spooky_cyan,
                    count: 16,
                    speed_mps: 3.6,
                    size_m: 0.12,
                });
            }
        }
        _ => {
            f.ferret_pos_m = [-1.12, 0.16, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.52, 0.18, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.48, ease_out(t));
            f.vfx.ring_color_rgb = spooky_cyan;
            for i in 0..PREVIEW_STICKY_COUNT {
                let ang = t * 4.0 + i as f32 * (TAU / 3.0);
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [1.52 + ang.cos() * 0.44, 0.26 + (t * TAU * 2.0).sin().abs() * 0.22, ang.sin() * 0.40],
                    scale: 0.92,
                    pulse_t: t,
                    color_rgb: ghost,
                };
            }
            f.dummy.pos_m = [1.66, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_snooze_sleep(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let lavender = GearKind::SnoozeSleepMask.accent_rgb();
    let alarm_red = [0.98, 0.26, 0.22];
    f.ferret_pos_m = [-1.06, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [0.96, 0.0, 0.0];
    match phase {
        0 => {
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.85, ease_out(t));
            f.vfx.ring_color_rgb = lavender;
            f.dummy.lean_rad = 0.75 * ease_out(t);
        }
        1 => {
            let warn = t > 0.72;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.96, 0.48, 0.0];
            f.vfx.dome_radius_m = 0.95 + (t * TAU * 2.0).sin() * 0.08;
            f.vfx.dome_color_rgb = if warn { alarm_red } else { lavender };
            // Curled peacefully napping until alarm rattles!
            f.dummy.pos_m = [0.96, (t * TAU).sin().abs() * 0.05, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.35];
            f.dummy.panicked = false;
            if warn {
                f.camera_shake_m = shake_pulse((t - 0.72) / 0.28, 0.04);
            }
        }
        _ => {
            let launch = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.96, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 2.20, launch);
            f.vfx.ring_color_rgb = alarm_red;
            f.camera_shake_m = shake_pulse(launch, 0.095);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.96, 0.42, 0.0],
                    color_rgb: alarm_red,
                    count: 22,
                    speed_mps: 6.0,
                    size_m: 0.14,
                });
            }
            f.dummy.pos_m = [0.96 + launch * 0.42, (launch * PI).sin() * 1.42, 0.0];
            f.dummy.rot_euler_rad = [launch * 2.6, -FRAC_PI_2, -1.35 + launch * 4.2];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + launch * 0.45),
                    (launch * PI).sin() * 1.12,
                    base[2] * (1.0 + launch * 0.45),
                ];
                prop.rot_euler_rad = [launch * 6.0, i as f32, -launch * 5.2];
            }
        }
    }
}

fn eval_ring_light(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let flash = GearKind::RingLightShades.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.ferret_pos_m = [-1.18, 0.0, 0.0];
            f.dummy.pos_m = [0.94, 0.0, 0.0];
            f.vfx.cone_visible = t > 0.35;
            f.vfx.cone_origin_m = [-0.82, 0.50, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 2.05;
            f.vfx.cone_radius_m = 0.68;
            f.vfx.cone_color_rgb = flash;
        }
        1 => {
            f.ferret_pos_m = [-1.18, 0.0, 0.0];
            f.vfx.cone_visible = t < 0.42;
            f.vfx.cone_origin_m = [-0.82, 0.50, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 2.25;
            f.vfx.cone_radius_m = 0.85;
            f.vfx.cone_color_rgb = [1.0, 0.98, 0.92];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.94, 0.14, 0.0];
            f.vfx.ring_radius_m = 0.62;
            f.vfx.ring_color_rgb = flash;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.75, 0.54, 0.0],
                    color_rgb: [1.0, 0.98, 0.92],
                    count: 20,
                    speed_mps: 5.0,
                    size_m: 0.13,
                });
            }
            // Rigid viral selfie-pose statue frozen at cheeky angle!
            f.dummy.pos_m = [0.94, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + 0.48, 0.0];
            f.dummy.lean_rad = -0.34;
            f.dummy.panicked = false;
        }
        _ => {
            let nudge = ease_out(t);
            f.ferret_pos_m = [lerp(-1.18, 0.46, (t * 2.0).min(1.0)), 0.0, 0.0];
            f.ferret_anim_input.horiz_speed_mps = if t < 0.5 { 11.0 } else { 0.0 };
            let tip = ease_out(((t - 0.35) / 0.65).clamp(0.0, 1.0));
            f.dummy.pos_m = [0.94 + tip * 0.48, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + 0.48, -1.56 * tip];
            f.dummy.panicked = tip > 0.2;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + tip * 0.46, (tip * PI).sin() * 0.44, base[2]];
                prop.rot_euler_rad = [tip * 4.5, i as f32, -tip * 3.8 * nudge];
            }
        }
    }
}

fn eval_hoa_glasses(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let orange = GearKind::HoaReadingGlasses.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.02, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pitch_rad = 0.14 * t;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.90, 0.48, 0.0];
            f.vfx.ring_radius_m = lerp(0.16, 0.72, t);
            f.vfx.ring_color_rgb = orange;
        }
        1 => {
            let ticket_t = (t * 5.0).fract();
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [lerp(-0.84, 1.02, ticket_t), 0.56 - ticket_t * 0.12, 0.0];
            f.vfx.projectile_radius_m = 0.14;
            f.vfx.projectile_color_rgb = orange;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.02, 0.56, 0.0],
                    color_rgb: orange,
                    count: 16,
                    speed_mps: 4.0,
                    size_m: 0.12,
                });
            }
            // Heavy orange violation citations progressively squish target under dead weight!
            f.dummy.scale = lerp(1.0, 0.66, ease_out(t));
            f.dummy.lean_rad = 0.36 * t;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0], 0.0, base[2]];
                prop.scale = lerp(1.0, 0.74, ease_out(t));
            }
        }
        _ => {
            let slam = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.02, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.78, slam);
            f.vfx.ring_color_rgb = orange;
            f.camera_shake_m = shake_pulse(slam, 0.07);
            f.dummy.scale = 0.66;
            f.dummy.pos_m = [1.02 + slam * 0.42, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.52 * slam];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.scale = 0.74;
                prop.pos_m = [base[0] + slam * 0.36, 0.0, base[2]];
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Back (70..75)
// ---------------------------------------------------------------------------

fn eval_recall_thruster(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let cyan = GearKind::RecallLoopThruster.accent_rgb();
    f.props = right_side_rest_props();
    match phase {
        0 => {
            let x = lerp(-1.22, 0.84, ease_out(t));
            f.ferret_pos_m = [x, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.horiz_speed_mps = 14.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-1.22, 0.30, 0.0];
            f.vfx.tether_end_m = [x, 0.30, 0.0];
            f.vfx.tether_color_rgb = cyan;
            f.dummy.pos_m = [lerp(1.42, 1.02, t), 0.0, 0.0];
        }
        1 => {
            // VHS-rewind zip straight backward leaving glowing echo decoy behind!
            let rev = ease_out(t);
            let x = lerp(0.84, -1.22, rev);
            f.ferret_pos_m = [x, (rev * PI).sin() * 0.22, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [x, 0.32, 0.0];
            f.vfx.tether_end_m = [0.84, 0.38, 0.0];
            f.vfx.tether_color_rgb = cyan;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [0.84, 0.38, 0.0];
            f.vfx.projectile_radius_m = 0.22 + (t * 20.0).sin().abs() * 0.08;
            f.vfx.projectile_color_rgb = cyan;
            f.dummy.pos_m = [lerp(1.02, 0.88, rev), 0.0, 0.0];
            f.dummy.panicked = true;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.84, 0.38, 0.0],
                    color_rgb: cyan,
                    count: 14,
                    speed_mps: 3.6,
                    size_m: 0.12,
                });
            }
        }
        _ => {
            let boom = ease_out(t);
            f.ferret_pos_m = [-1.22, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.84, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 2.08, boom);
            f.vfx.ring_color_rgb = cyan;
            f.camera_shake_m = shake_pulse(boom, 0.085);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.84, 0.42, 0.0],
                    color_rgb: cyan,
                    count: 22,
                    speed_mps: 5.8,
                    size_m: 0.14,
                });
            }
            f.dummy.pos_m = [0.88 + boom * 0.92, (boom * PI).sin() * 1.24, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -boom * 3.0];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + boom * 0.62,
                    (boom * PI).sin() * 0.88,
                    base[2] + side * boom * 0.46,
                ];
                prop.rot_euler_rad = [boom * 6.2, i as f32, -boom * 5.2];
            }
        }
    }
}

fn eval_elastic_noodle(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let noodle = GearKind::ElasticNoodleRig.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    match phase {
        0 => {
            let pull = ease_out(t);
            let x = lerp(-0.52, -1.32, pull);
            f.ferret_pos_m = [x, 0.0, 0.0];
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-0.20, 0.24, 0.0];
            f.vfx.tether_end_m = [x, 0.34, 0.0];
            f.vfx.tether_color_rgb = noodle;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.20, 0.08, 0.0];
            f.vfx.ring_radius_m = 0.36;
            f.vfx.ring_color_rgb = noodle;
        }
        1 => {
            let snap = ease_out(t);
            let x = lerp(-1.32, 1.32, snap);
            f.ferret_pos_m = [x, (snap * PI).sin() * 0.44, 0.0];
            f.ferret_anim_input.horiz_speed_mps = 20.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.tether_visible = t < 0.45;
            f.vfx.tether_start_m = [-0.20, 0.24, 0.0];
            f.vfx.tether_end_m = [x, 0.34, 0.0];
            f.vfx.tether_color_rgb = noodle;
            f.camera_shake_m = shake_pulse(t, 0.07);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.20, 0.32, 0.0],
                    color_rgb: noodle,
                    count: 18,
                    speed_mps: 5.0,
                    size_m: 0.13,
                });
            }
            let hit = ease_out(((t - 0.36) / 0.64).clamp(0.0, 1.0));
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + hit * 0.68,
                    (hit * PI).sin() * 0.96,
                    base[2] + side * hit * 0.50,
                ];
                prop.rot_euler_rad = [hit * 7.0, i as f32, -hit * 6.0];
            }
            if hit > 0.15 {
                let dh = ((hit - 0.15) / 0.85).clamp(0.0, 1.0);
                f.dummy.pos_m = [1.14 + dh * 0.78, (dh * PI).sin() * 1.12, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -dh * 3.0];
                f.dummy.panicked = true;
            }
        }
        _ => {
            f.ferret_pos_m = [lerp(1.32, 0.48, ease_out(t)), (t * TAU).sin().abs() * 0.20, 0.0];
            f.dummy.pos_m = [1.92, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.68, 0.0, base[2] + side * 0.50];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

fn eval_jump_pad(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let neon = GearKind::JumpPadDispenser.accent_rgb();
    let pad_pos = [0.16_f32, 0.04_f32, 0.0_f32];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.ferret_pos_m = [-1.14, 0.0, 0.0];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: pad_pos,
                scale: lerp(0.30, 1.0, ease_out(t)),
                pulse_t: t,
                color_rgb: neon,
            };
            f.dummy.pos_m = [lerp(1.34, 0.26, ease_out(t)), 0.0, 0.0];
        }
        1 => {
            let launch = ease_out(t);
            f.ferret_pos_m = [-1.14, 0.0, 0.0];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: pad_pos,
                scale: 1.0 + (t * PI).sin() * 0.16,
                pulse_t: t,
                color_rgb: neon,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [pad_pos[0], 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.92, launch);
            f.vfx.ring_color_rgb = neon;
            f.camera_shake_m = shake_pulse(launch, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [pad_pos[0], 0.24, 0.0],
                    color_rgb: neon,
                    count: 20,
                    speed_mps: 5.5,
                    size_m: 0.13,
                });
            }
            f.dummy.pos_m = [lerp(0.26, 1.72, launch), (launch * PI).sin() * 1.48, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -launch * 3.4];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    base[0] + launch * 0.55,
                    (launch * PI).sin() * (0.96 + (i as f32) * 0.10),
                    base[2],
                ];
                prop.rot_euler_rad = [launch * 6.0, i as f32, -launch * 5.0];
            }
        }
        _ => {
            // Ferret bounds onto its own stunt pad cleanly (capped <= 1.00 m).
            let hop = ease_out(t);
            f.ferret_pos_m = [lerp(-1.14, 0.82, hop), (hop * PI).sin() * 0.92, 0.0];
            f.ferret_anim_input.on_floor = hop < 0.08 || hop > 0.92;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: pad_pos,
                scale: 1.0,
                pulse_t: t,
                color_rgb: neon,
            };
            f.dummy.pos_m = [1.72, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + 0.55, 0.0, base[2]];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

fn eval_pocket_void(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let void_violet = GearKind::PocketVoidPack.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-0.94, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.18, 0.0, 0.0];
    match phase {
        0 => {
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-0.94, 0.48, 0.0];
            f.vfx.dome_radius_m = lerp(0.24, 0.92, ease_out(t));
            f.vfx.dome_color_rgb = void_violet;
        }
        1 => {
            let gulp = ease_out(t);
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-0.94, 0.50, 0.0];
            f.vfx.dome_radius_m = 1.05 + (t * 16.0).sin() * 0.08;
            f.vfx.dome_color_rgb = void_violet;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.94, 0.46, 0.0];
            f.vfx.ring_radius_m = lerp(1.75, 0.28, (t * 2.0).fract());
            f.vfx.ring_color_rgb = void_violet;
            // All 4 props spiral and shrink straight into the backpack black hole!
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    lerp(base[0], -0.94, gulp),
                    lerp(0.0, 0.52, gulp) + (gulp * PI).sin() * 0.25,
                    lerp(base[2], 0.0, gulp),
                ];
                prop.scale = lerp(1.0, 0.28, gulp);
                prop.rot_euler_rad = [gulp * 8.0, i as f32 + gulp * 6.0, -gulp * 7.0];
            }
            f.dummy.lean_rad = -0.35 * gulp;
            f.dummy.panicked = true;
        }
        _ => {
            // Supernova belch rockets all 4 stored props horizontally smashing through dummy!
            let belch = ease_out(t);
            f.vfx.cone_visible = t < 0.55;
            f.vfx.cone_origin_m = [-0.62, 0.50, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 2.35;
            f.vfx.cone_radius_m = 0.82;
            f.vfx.cone_color_rgb = void_violet;
            f.camera_shake_m = shake_pulse(belch, 0.095);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.62, 0.52, 0.0],
                    color_rgb: void_violet,
                    count: 24,
                    speed_mps: 6.4,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let spread_z = (i as f32 - 1.5) * 0.36;
                prop.scale = lerp(0.35, 1.0, (belch * 3.0).min(1.0));
                prop.pos_m = [
                    lerp(-0.62, 1.92, belch),
                    0.50 + (belch * PI).sin() * (0.42 + (i as f32) * 0.08),
                    spread_z * belch,
                ];
                prop.rot_euler_rad = [belch * 9.0, i as f32, -belch * 8.0];
            }
            let hit = ((t - 0.22) / 0.78).clamp(0.0, 1.0);
            f.dummy.pos_m = [1.18 + hit * 0.85, (hit * PI).sin() * 1.18, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -hit * 3.2];
            f.dummy.panicked = true;
        }
    }
}

fn eval_popcorn_kettle(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let butter = GearKind::PopcornKettlePack.accent_rgb();
    let pop_cream = [1.0, 0.96, 0.78];
    let pop_spots = [
        [-0.45_f32, 0.22_f32, 0.26_f32],
        [0.24_f32, 0.24_f32, -0.24_f32],
        [0.86_f32, 0.22_f32, 0.16_f32],
    ];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.08, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.14 + (t * 36.0).sin() * 0.04, 0.0, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.14, 0.44, 0.0];
            f.vfx.ring_radius_m = lerp(0.18, 0.84, t);
            f.vfx.ring_color_rgb = butter;
        }
        1 => {
            let x = lerp(-1.14, 0.96, ease_out(t));
            f.ferret_pos_m = [x, (t * TAU * 3.0).sin().abs() * 0.16, (t * TAU).sin() * 0.26];
            f.ferret_anim_input.horiz_speed_mps = 14.0;
            f.ferret_anim_input.is_sprinting = true;
            for i in 0..PREVIEW_STICKY_COUNT {
                let start = (i as f32) * 0.24;
                let local = ((t - start) / 0.42).clamp(0.0, 1.0);
                let pt = pop_spots[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t >= start,
                    pos_m: [pt[0], pt[1] + (local * PI).sin() * 0.48, pt[2]],
                    scale: lerp(0.28, 1.16, ease_out(local)),
                    pulse_t: local,
                    color_rgb: pop_cream,
                };
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.45, 0.34, 0.26],
                    color_rgb: butter,
                    count: 18,
                    speed_mps: 4.6,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let pop = ((t - (i as f32) * 0.14) / 0.65).clamp(0.0, 1.0);
                prop.pos_m = [base[0] + pop * 0.28, (pop * PI * 2.0).sin().abs() * 0.78, base[2]];
                prop.rot_euler_rad = [pop * 6.0, i as f32, -pop * 5.2];
            }
            let d_pop = ((t - 0.48) / 0.52).clamp(0.0, 1.0);
            if d_pop > 0.0 {
                f.dummy.pos_m = [1.08 + d_pop * 0.48, (d_pop * PI).sin() * 0.92, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -d_pop * 2.2];
                f.dummy.panicked = true;
            }
        }
        _ => {
            f.ferret_pos_m = [0.96, 0.0, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.55, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.85, ease_out(t));
            f.vfx.ring_color_rgb = butter;
            for i in 0..PREVIEW_STICKY_COUNT {
                let pt = pop_spots[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [pt[0], pt[1] + (t * TAU * 2.0 + i as f32).sin().abs() * 0.32, pt[2]],
                    scale: 1.12,
                    pulse_t: t,
                    color_rgb: pop_cream,
                };
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.86, 0.36, 0.16],
                    color_rgb: butter,
                    count: 18,
                    speed_mps: 5.0,
                    size_m: 0.13,
                });
            }
            f.dummy.pos_m = [1.56, (t * PI).sin() * 0.44, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + 0.28, (t * TAU + i as f32).sin().abs() * 0.30, base[2]];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}
