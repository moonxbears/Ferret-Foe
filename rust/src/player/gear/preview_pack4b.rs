//! Pure-Rust (Godot-free) looping 3D preview choreographies for Pack 4B wearables
//! (indices `125..150`: `PaintballSentryPack` through `ChaosSnowglobe`).
//!
//! Invoked by [`super::preview_sim::AbilityPreviewSim::sample_at`] so all 150 wearables share
//! one canonical 3-phase Wardrobe Live Ability Studio pipeline while keeping file sizes modular.
//!
//! # Invariants
//! - All spatial fields use SI units (`_M`, `_MPS`, `_SECS`, `_RAD`) and remain strictly finite
//!   even for non-finite input timestamps.
//! - Preview ferret elevation stays within `0.0..=PREVIEW_MAX_FERRET_Y_M` (`1.00 m`) so the
//!   ferret never clips above the `492x264` studio camera frustum.
//! - All Pack 4B held hand tools (`140..150`) keep `gear_attack_timer_secs = 0.0` so directional
//!   tools and handheld props maintain level, readable studio aim.

use crate::player::ferret::animation::FerretAnimInput;
use crate::player::gear::catalog::GearKind;
use crate::player::gear::preview_sim::{
    PREVIEW_CYCLE_DURATION_SECS, PREVIEW_PROP_COUNT, PreviewBurst, PreviewDummyPose, PreviewFrame,
    PreviewPropPose, PreviewStickyPose, PreviewVfxState, RADIAL_PROP_REST, RIGHT_SIDE_PROP_REST,
    ease_out, lerp, right_side_rest_props, shake_pulse,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Maximum preview ferret Y elevation keeping the rig inside the studio camera frustum.
const PREVIEW_MAX_FERRET_Y_M: f32 = 1.00;
/// Normalized cycle fraction where phase 0 (setup/windup) ends.
const PHASE_1_END_FRAC: f32 = 0.28;
/// Normalized cycle fraction where phase 1 (climax/action) ends.
const PHASE_2_END_FRAC: f32 = 0.68;
/// Width in normalized phase time (`0..1`) that triggers a crisp one-shot burst at 60 Hz.
const BURST_WINDOW_WIDTH: f32 = 0.024;
/// Vertical loop center Y (`m`) and radius (`m`) keeping the 360-deg coaster top at `0.96 m`.
const COASTER_LOOP_CENTER_Y_M: f32 = 0.50;
const COASTER_LOOP_RADIUS_M: f32 = 0.46;
/// Vertical spacing (`m`) between stacked stories in the 4-prop Velcro Jenga tower.
const VELCRO_STORY_STEP_M: f32 = 0.34;

/// Return the 3 phase banner strings for any Pack 4B wearable (`indices 125..150`), or `None`
/// for wearables outside Pack 4B.
pub(crate) fn pack4b_phase_labels(kind: GearKind) -> Option<[&'static str; 3]> {
    let labels = match kind {
        // Back (125..130)
        GearKind::PaintballSentryPack => [
            "1/3: Deploying tripod Auto-Aim Paintball Sentry...",
            "2/3: SPLAT-SPLAT! Swiveling turret sprays rainbow paint!",
            "3/3: Technicolor paintball salvo bowls over bystander!",
        ],
        GearKind::StuntRampPack => [
            "1/3: Unfolding 6 m striped booster stunt ramp...",
            "2/3: FULL SEND! Boosting skyward off glowing ramp lip!",
            "3/3: Rooftop stunt touchdown scatters startled crowd!",
        ],
        GearKind::BouncyCastlePack => [
            "1/3: Inflating 5 m bouncy-castle trampoline floor...",
            "2/3: BOING x1.25! Compounding rebounds climb higher!",
            "3/3: Hyper-bouncy castle finale launches crowd wide!",
        ],
        GearKind::HotPotatoBombPack => [
            "1/3: Tossing blinking Hot-Potato bomb onto target...",
            "2/3: PASS IT! Panicked hot-potato relay escalates!",
            "3/3: BOOM!! Confetti supernova detonates the plaza!",
        ],
        GearKind::RailCannonPack => [
            "1/3: Charging twin orbital rail-cannon coils...",
            "2/3: KRAK-BOOM! Piercing 36 m rail slug tears through!",
            "3/3: VACUUM IMPLOSION! Corridor sucks clutter inward!",
        ],
        // Paws (130..140)
        GearKind::IceRinkBlades => [
            "1/3: Gliding into figure-eight ice-rink stance...",
            "2/3: CARVE! Painting glistening cyan ice tiles in loops!",
            "3/3: SPIN-OUT! Bystander & props pirouette on ice!",
        ],
        GearKind::SuctionOctoPaws => [
            "1/3: Priming 8 sticky neon pinball suction plungers...",
            "2/3: POP-PING-ZAP! 5-bounce accelerating wall ricochet!",
            "3/3: Supersonic final pinball bounce clears the studio!",
        ],
        GearKind::QuicksandSandals => [
            "1/3: Stamping a swirling 6 m golden quicksand pit...",
            "2/3: SINKING! Vortex spirals crowd waist-deep inside!",
            "3/3: SAND BURP!! Quicksand erupts tossing crowd skyward!",
        ],
        GearKind::VelcroStackSocks => [
            "1/3: Ripping fuzzy Velcro socks to magnetize clutter...",
            "2/3: JENGA STACK! Swaying 4-story Velcro prop tower!",
            "3/3: BASE KICK!! Toppling the tower straight into crowd!",
        ],
        GearKind::MeteorCraterBoots => [
            "1/3: Rocketing upward on molten obsidian boot vents...",
            "2/3: COMET HOVER! Locking fiery reticle -> DIVE-BOMB!",
            "3/3: METEOR CRATER!! Blazing impact shockwave blasts out!",
        ],
        GearKind::TapDanceOxfords => [
            "1/3: Striking Broadway spotlight stance in tap oxfords...",
            "2/3: TAP-2-3! 3 rhythmic shock-lines make crowd hop!",
            "3/3: BEAT 4 JAZZ HANDS!! Golden finale blast!",
        ],
        GearKind::CoasterLoopSkates => [
            "1/3: Summoning glowing 360-deg neon coaster loop...",
            "2/3: LOOP-DE-LOOP! Riding upside-down at full G-force!",
            "3/3: 26 m/s EXIT LAUNCH! Rocket wake clears the track!",
        ],
        GearKind::CircusStiltPaws => [
            "1/3: Extending telescoping red-gold circus stilts...",
            "2/3: GIANT STRIDE! Towering stilts sweep crowds aside!",
            "3/3: Big-top bow as swept clutter tumbles away!",
        ],
        GearKind::PinballFlipperShoes => [
            "1/3: Planting twin 3.5 m neon arcade flipper paddles...",
            "2/3: FLIP-WHIP!! Twin paddles snap targets downrange!",
            "3/3: MULTIBALL BONUS! Pinball chaos ricochets wide!",
        ],
        GearKind::BubbleElevatorBoots => [
            "1/3: Charging shimmering hydro-tube bubble emitters...",
            "2/3: GOING UP! Glassy bubble shaft lifts everyone high!",
            "3/3: Penthouse splash-down cascades across the stage!",
        ],
        // Hand (140..150)
        GearKind::AnglerFishingRod => [
            "1/3: Casting ballistic red-white bobber across stage...",
            "2/3: HOOKED!! Taut fishing line snags the bystander!",
            "3/3: FURY REEL-IN! Yanking catch tumbling to your paws!",
        ],
        GearKind::WreckingBallCrane => [
            "1/3: Raising overhead gantry & heavy steel cable...",
            "2/3: SWING!! Giant wrecking ball sweeps the full arc!",
            "3/3: DEMOLITION GONG! Heavy pendulum scatters clutter!",
        ],
        GearKind::CometYoYo => [
            "1/3: Flicking glowing Comet Yo-Yo out on neon string...",
            "2/3: SLEEPER SWEEP! Strafe-sweeping spinning yo-yo!",
            "3/3: SNAP-BACK!! Dragging hooked props cleanly home!",
        ],
        GearKind::AlpineCheeseWheel => [
            "1/3: Rolling giant 1.8 m golden Swiss cheese wheel...",
            "2/3: CHEESE CHASE!! Dummy dives head-over-heels after it!",
            "3/3: COOPER'S HILL PILEUP! Cheese wheel bowls the lane!",
        ],
        GearKind::BoxingGloveTrap => [
            "1/3: Planting disguised red proximity ambush box...",
            "2/3: POW!! Accordion spring fires boxing-glove haymaker!",
            "3/3: KNOCKOUT! Dummy & clutter sent flying from ambush!",
        ],
        GearKind::MaestroBaton => [
            "1/3: Raising ivory baton to summon musical staff...",
            "2/3: ALLEGRO! Props & dummy float in rhythmic sine wave!",
            "3/3: FORTISSIMO CRESCENDO!! All targets slam together!",
        ],
        GearKind::PartyDroneRemote => [
            "1/3: Launching autonomous quad-rotor Party Drone...",
            "2/3: DART & FLASH! Drone orbits & spotlights targets!",
            "3/3: CONFETTI POP! Party drone lights up the whole stage!",
        ],
        GearKind::CartoonPaintRoller => [
            "1/3: Rolling out glowing magenta bounce-paint strip...",
            "2/3: BOING-BOING! Rubberized paint turns crowd bouncy!",
            "3/3: Turbo rubber boost launches ferret & props skyward!",
        ],
        GearKind::TitanSlingshot => [
            "1/3: Anchoring giant wooden Y-slingshot & loading prop...",
            "2/3: DRAW BACK -> TWANG!! Elastic slingshot launches prop!",
            "3/3: 35 m SKY-TWANG! Direct hit bowls over bystander!",
        ],
        GearKind::ChaosSnowglobe => [
            "1/3: Shaking Pocket Snowglobe—crystal dome seals stage!",
            "2/3: BLIZZARD SHAKE!! Swirling snow updrafts & crosswinds!",
            "3/3: CRYSTAL CHIME POP!! Winter burst clears the dome!",
        ],
        _ => return None,
    };
    Some(labels)
}

/// Evaluate one Pack 4B wearable choreography frame (`indices 125..150`) at cycle time `t`
/// (in seconds, `0.0..PREVIEW_CYCLE_DURATION_SECS`) into `frame`, returning `true` when handled
/// and `false` (leaving `frame` untouched) for wearables outside `125..150`.
pub(crate) fn eval_pack4b_preview(kind: GearKind, t: f32, frame: &mut PreviewFrame) -> bool {
    let Some(labels) = pack4b_phase_labels(kind) else {
        return false;
    };
    let safe_t = if t.is_finite() {
        t.rem_euclid(PREVIEW_CYCLE_DURATION_SECS)
    } else {
        0.0
    };
    let p = (safe_t / PREVIEW_CYCLE_DURATION_SECS).clamp(0.0, 1.0);
    let phase_idx = phase_index_for_progress(p);
    let phase_t = local_phase_t(p, phase_idx);

    *frame = base_frame(kind, safe_t, p, phase_idx, labels[phase_idx.min(2)]);

    match kind {
        // Back (125..130)
        GearKind::PaintballSentryPack => eval_paintball_sentry_pack(frame, phase_idx, phase_t),
        GearKind::StuntRampPack => eval_stunt_ramp_pack(frame, phase_idx, phase_t),
        GearKind::BouncyCastlePack => eval_bouncy_castle_pack(frame, phase_idx, phase_t),
        GearKind::HotPotatoBombPack => eval_hot_potato_bomb_pack(frame, phase_idx, phase_t),
        GearKind::RailCannonPack => eval_rail_cannon_pack(frame, phase_idx, phase_t),
        // Paws (130..140)
        GearKind::IceRinkBlades => eval_ice_rink_blades(frame, phase_idx, phase_t),
        GearKind::SuctionOctoPaws => eval_suction_octo_paws(frame, phase_idx, phase_t),
        GearKind::QuicksandSandals => eval_quicksand_sandals(frame, phase_idx, phase_t),
        GearKind::VelcroStackSocks => eval_velcro_stack_socks(frame, phase_idx, phase_t),
        GearKind::MeteorCraterBoots => eval_meteor_crater_boots(frame, phase_idx, phase_t),
        GearKind::TapDanceOxfords => eval_tap_dance_oxfords(frame, phase_idx, phase_t),
        GearKind::CoasterLoopSkates => eval_coaster_loop_skates(frame, phase_idx, phase_t),
        GearKind::CircusStiltPaws => eval_circus_stilt_paws(frame, phase_idx, phase_t),
        GearKind::PinballFlipperShoes => eval_pinball_flipper_shoes(frame, phase_idx, phase_t),
        GearKind::BubbleElevatorBoots => eval_bubble_elevator_boots(frame, phase_idx, phase_t),
        // Hand (140..150)
        GearKind::AnglerFishingRod => eval_angler_fishing_rod(frame, phase_idx, phase_t),
        GearKind::WreckingBallCrane => eval_wrecking_ball_crane(frame, phase_idx, phase_t),
        GearKind::CometYoYo => eval_comet_yoyo(frame, phase_idx, phase_t),
        GearKind::AlpineCheeseWheel => eval_alpine_cheese_wheel(frame, phase_idx, phase_t),
        GearKind::BoxingGloveTrap => eval_boxing_glove_trap(frame, phase_idx, phase_t),
        GearKind::MaestroBaton => eval_maestro_baton(frame, phase_idx, phase_t),
        GearKind::PartyDroneRemote => eval_party_drone_remote(frame, phase_idx, phase_t),
        GearKind::CartoonPaintRoller => eval_cartoon_paint_roller(frame, phase_idx, phase_t),
        GearKind::TitanSlingshot => eval_titan_slingshot(frame, phase_idx, phase_t),
        GearKind::ChaosSnowglobe => eval_chaos_snowglobe(frame, phase_idx, phase_t),
        _ => return false,
    }

    frame.ferret_pos_m[1] = frame.ferret_pos_m[1].clamp(0.0, PREVIEW_MAX_FERRET_Y_M);
    true
}

#[inline]
fn phase_index_for_progress(p: f32) -> usize {
    if p < PHASE_1_END_FRAC {
        0
    } else if p < PHASE_2_END_FRAC {
        1
    } else {
        2
    }
}

#[inline]
fn local_phase_t(p: f32, phase_idx: usize) -> f32 {
    match phase_idx {
        0 => (p / PHASE_1_END_FRAC).clamp(0.0, 1.0),
        1 => ((p - PHASE_1_END_FRAC) / (PHASE_2_END_FRAC - PHASE_1_END_FRAC)).clamp(0.0, 1.0),
        _ => ((p - PHASE_2_END_FRAC) / (1.0 - PHASE_2_END_FRAC)).clamp(0.0, 1.0),
    }
}

#[inline]
fn smoothstep(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

#[inline]
fn lerp_vec3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

#[inline]
fn burst_hit(phase_t: f32, at_t: f32) -> bool {
    phase_t >= at_t && phase_t < at_t + BURST_WINDOW_WIDTH
}

fn radial_rest_props() -> [PreviewPropPose; PREVIEW_PROP_COUNT] {
    std::array::from_fn(|i| PreviewPropPose {
        pos_m: RADIAL_PROP_REST[i],
        rot_euler_rad: [0.0, i as f32 * 0.7, 0.0],
        scale: 1.0,
        visible: true,
    })
}

fn base_frame(
    kind: GearKind,
    safe_t: f32,
    p: f32,
    phase_idx: usize,
    phase_label: &'static str,
) -> PreviewFrame {
    PreviewFrame {
        kind,
        phase_idx,
        phase_label,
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
    }
}

// ---------------------------------------------------------------------------
// Back Wearables (indices 125..130)
// ---------------------------------------------------------------------------

/// 125. `PaintballSentryPack` — deployed tripod sentry swiveling its laser sight and firing
/// rainbow paintball salvos across right-side props and the startled dummy.
fn eval_paintball_sentry_pack(f: &mut PreviewFrame, phase: usize, t: f32) {
    let magenta = GearKind::PaintballSentryPack.accent_rgb();
    let cyan = [0.16, 0.90, 1.0];
    let gold = [0.98, 0.84, 0.18];
    let turret_base = [-0.52_f32, 0.34_f32, 0.02_f32];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.22, 0.0, 0.04];

    match phase {
        0 => {
            let step_back = smoothstep(t);
            f.ferret_pos_m = [
                lerp(-0.68, -1.26, step_back),
                (t * PI).sin() * 0.16,
                lerp(0.02, -0.26, step_back),
            ];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.12;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: turret_base,
                scale: lerp(0.25, 0.95, ease_out(t)),
                pulse_t: t * 0.5,
                color_rgb: magenta,
            };
            let scan_z = (t * TAU).sin() * 0.55;
            f.vfx.beam_visible = t > 0.30;
            f.vfx.beam_start_m = turret_base;
            f.vfx.beam_end_m = [1.15, 0.42, scan_z];
            f.vfx.beam_radius_m = 0.028;
            f.vfx.beam_color_rgb = cyan;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.52, 0.06, 0.02];
            f.vfx.ring_radius_m = lerp(0.24, 0.68, ease_out(t));
            f.vfx.ring_color_rgb = magenta;
        }
        1 => {
            let shot_idx = ((t * 3.0).floor() as usize).min(2);
            let shot_t = (t * 3.0).fract();
            let targets = [
                [RIGHT_SIDE_PROP_REST[0][0], 0.32, RIGHT_SIDE_PROP_REST[0][2]],
                [RIGHT_SIDE_PROP_REST[2][0], 0.34, RIGHT_SIDE_PROP_REST[2][2]],
                [1.22, 0.56, 0.04],
            ];
            let shot_colors = [magenta, cyan, gold];
            let tgt = targets[shot_idx];
            let col = shot_colors[shot_idx];

            f.ferret_pos_m = [-1.26, (t * TAU * 3.0).sin().abs() * 0.12, -0.26];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.16;
            f.ferret_anim_input.dook_timer_secs = 0.42;

            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: turret_base,
                scale: 0.95 + (shot_t * PI).sin() * 0.14,
                pulse_t: shot_t,
                color_rgb: col,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = turret_base;
            f.vfx.beam_end_m = tgt;
            f.vfx.beam_radius_m = 0.032;
            f.vfx.beam_color_rgb = col;

            // Rainbow paintball mid-flight along the swivel line!
            let flight = ease_out((shot_t * 1.35).min(1.0));
            let ball_pos = lerp_vec3(turret_base, tgt, flight);
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [
                ball_pos[0],
                ball_pos[1] + (flight * PI).sin() * 0.18,
                ball_pos[2],
            ];
            f.vfx.projectile_radius_m = 0.15;
            f.vfx.projectile_color_rgb = col;

            // Paint splat markers sticking to tagged targets.
            if t > 0.25 {
                f.vfx.sticky_nodes[1] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        RIGHT_SIDE_PROP_REST[0][0] + 0.12,
                        0.36,
                        RIGHT_SIDE_PROP_REST[0][2],
                    ],
                    scale: 0.55,
                    pulse_t: (t * 4.0).fract(),
                    color_rgb: magenta,
                };
            }
            if t > 0.58 {
                f.vfx.sticky_nodes[2] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        RIGHT_SIDE_PROP_REST[2][0] + 0.18,
                        0.38,
                        RIGHT_SIDE_PROP_REST[2][2],
                    ],
                    scale: 0.58,
                    pulse_t: (t * 5.0).fract(),
                    color_rgb: cyan,
                };
            }

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [tgt[0], 0.10, tgt[2]];
            f.vfx.ring_radius_m = lerp(0.18, 0.78, shot_t);
            f.vfx.ring_color_rgb = col;
            f.camera_shake_m = shake_pulse(shot_t, 0.042);

            if burst_hit(t, 0.02) || burst_hit(t, 0.36) || burst_hit(t, 0.70) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: tgt,
                    color_rgb: col,
                    count: 16,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((t - (i as f32) * 0.14) / 0.55).clamp(0.0, 1.0);
                let out = ease_out(hit);
                prop.pos_m = [
                    base[0] + out * 0.36,
                    (hit * PI).sin() * 0.62,
                    base[2] + (if i % 2 == 0 { 0.24 } else { -0.24 }) * out,
                ];
                prop.rot_euler_rad = [hit * 5.2, i as f32 + hit * 3.4, -hit * 4.6];
            }
            let d_hit = ((t - 0.58) / 0.42).clamp(0.0, 1.0);
            f.dummy.pos_m = [
                1.22 + ease_out(d_hit) * 0.32,
                (d_hit * PI).sin() * 0.48,
                0.04,
            ];
            f.dummy.lean_rad = -0.45 * d_hit;
            f.dummy.panicked = t > 0.28;
        }
        _ => {
            let splat = ease_out(t);
            f.ferret_pos_m = [-1.22, (t * PI).sin() * 0.18, -0.22];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.10;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: turret_base,
                scale: 0.90,
                pulse_t: 0.2,
                color_rgb: magenta,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: [1.54 + splat * 0.22, 0.34, 0.04],
                scale: 0.64,
                pulse_t: 1.0 - t,
                color_rgb: gold,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.52, 0.14, 0.04];
            f.vfx.ring_radius_m = lerp(0.35, 1.65, splat);
            f.vfx.ring_color_rgb = magenta;
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.45, 0.52, 0.04],
                    color_rgb: gold,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.38 } else { -0.38 };
                prop.pos_m = [base[0] + 0.42, (1.0 - splat) * 0.16, base[2] + side];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
            f.dummy.pos_m = [1.54 + splat * 0.34, (t * PI).sin() * 0.52, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.48 * splat];
            f.dummy.panicked = true;
        }
    }
}

/// 126. `StuntRampPack` — unfolding striped booster stunt ramp launching the sprinting ferret
/// through a sleek rooftop stunt flip (`y <= 0.96 m`) over the crowd!
fn eval_stunt_ramp_pack(f: &mut PreviewFrame, phase: usize, t: f32) {
    let ramp_red = GearKind::StuntRampPack.accent_rgb();
    let boost_cyan = [0.18, 0.92, 1.0];
    let ramp_start = [-0.52_f32, 0.06_f32, 0.0_f32];
    let ramp_end = [0.42_f32, 0.56_f32, 0.0_f32];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.18, 0.0, 0.06];

    match phase {
        0 => {
            let unfold = smoothstep(t);
            let cur_end = [
                lerp(-0.10, ramp_end[0], unfold),
                lerp(0.08, ramp_end[1], unfold),
                0.0,
            ];
            f.ferret_pos_m = [lerp(-0.72, -1.42, unfold), 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = t > 0.45;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = ramp_start;
            f.vfx.beam_end_m = cur_end;
            f.vfx.beam_radius_m = 0.14;
            f.vfx.beam_color_rgb = boost_cyan;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [ramp_start[0], ramp_start[1] + 0.08, 0.16];
            f.vfx.tether_end_m = [cur_end[0], cur_end[1] + 0.08, 0.16];
            f.vfx.tether_color_rgb = ramp_red;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: unfold > 0.15,
                pos_m: [-0.05, 0.0, 0.0],
                scale: lerp(0.18, 0.78, unfold),
                pulse_t: t,
                color_rgb: boost_cyan,
            };
        }
        1 => {
            // Ramp visual stays locked solidly in place as ferret sprints up & launches!
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = ramp_start;
            f.vfx.beam_end_m = ramp_end;
            f.vfx.beam_radius_m = 0.14;
            f.vfx.beam_color_rgb = boost_cyan;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [ramp_start[0], ramp_start[1] + 0.08, 0.16];
            f.vfx.tether_end_m = [ramp_end[0], ramp_end[1] + 0.08, 0.16];
            f.vfx.tether_color_rgb = ramp_red;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [-0.05, 0.0, 0.0],
                scale: 0.78,
                pulse_t: (t * 4.0).fract(),
                color_rgb: boost_cyan,
            };

            if t < 0.45 {
                let u = t / 0.45;
                let fx = lerp(-1.42, ramp_end[0], u);
                let ramp_u = ((fx - ramp_start[0]) / (ramp_end[0] - ramp_start[0])).clamp(0.0, 1.0);
                let fy = lerp(0.0, ramp_end[1], ramp_u);
                f.ferret_pos_m = [fx, fy, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2;
                f.ferret_pitch_rad = -0.46 * ramp_u;
                f.ferret_anim_input.horiz_speed_mps = 22.0;
                f.ferret_anim_input.is_sprinting = true;
                f.vfx.cone_visible = ramp_u > 0.15;
                f.vfx.cone_origin_m = [fx - 0.15, fy + 0.16, 0.0];
                f.vfx.cone_dir = [-0.88, -0.46, 0.0];
                f.vfx.cone_length_m = 0.95;
                f.vfx.cone_radius_m = 0.34;
                f.vfx.cone_color_rgb = boost_cyan;
            } else {
                let air = (t - 0.45) / 0.55;
                let fx = lerp(ramp_end[0], 1.24, air);
                // Smooth launch parabola starting at 0.56 m, peaking at 0.96 m <= 1.00 m!
                let fy = (ramp_end[1] * (1.0 - air) + (air * PI).sin() * 0.68).clamp(0.0, 0.96);
                f.ferret_pos_m = [fx, fy, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2;
                f.ferret_pitch_rad = lerp(-0.52, 0.42, air);
                f.ferret_roll_rad = (air * TAU).sin() * 0.42;
                f.ferret_anim_input.on_floor = false;
                f.ferret_anim_input.air_flipped = true;
                f.ferret_anim_input.horiz_speed_mps = 20.0;
                f.vfx.cone_visible = true;
                f.vfx.cone_origin_m = [ramp_end[0], ramp_end[1] + 0.08, 0.0];
                f.vfx.cone_dir = [0.85, 0.52, 0.0];
                f.vfx.cone_length_m = 1.05;
                f.vfx.cone_radius_m = 0.40;
                f.vfx.cone_color_rgb = boost_cyan;
            }

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [ramp_end[0], 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.35, ease_out(t));
            f.vfx.ring_color_rgb = ramp_red;
            f.camera_shake_m = shake_pulse(((t - 0.35).max(0.0) / 0.65).clamp(0.0, 1.0), 0.055);

            if burst_hit(t, 0.36) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [ramp_end[0], ramp_end[1] + 0.12, 0.0],
                    color_rgb: boost_cyan,
                    count: 20,
                    speed_mps: 5.4,
                    size_m: 0.13,
                });
            }

            let wake = ((t - 0.45) / 0.55).clamp(0.0, 1.0);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.46 } else { -0.46 };
                prop.pos_m = [
                    base[0] + ease_out(wake) * 0.32,
                    (wake * PI).sin() * 0.72,
                    base[2] + side * ease_out(wake),
                ];
                prop.rot_euler_rad = [wake * 6.4, i as f32, side * wake * 5.2];
            }
            f.dummy.pos_m = [1.18 + ease_out(wake) * 0.42, (wake * PI).sin() * 0.58, 0.06];
            f.dummy.lean_rad = -0.62 * wake;
            f.dummy.panicked = wake > 0.0;
        }
        _ => {
            let land = ease_out(t);
            f.ferret_pos_m = [1.24, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.42;
            f.ferret_anim_input.just_landed_speed_mps = if t < 0.15 { 14.0 } else { 0.0 };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = ramp_start;
            f.vfx.beam_end_m = ramp_end;
            f.vfx.beam_radius_m = 0.12;
            f.vfx.beam_color_rgb = boost_cyan;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.24, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.90, land);
            f.vfx.ring_color_rgb = ramp_red;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.24, 0.24, 0.0],
                    color_rgb: ramp_red,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.72 } else { -0.72 };
                prop.pos_m = [
                    base[0] + 0.36 + land * 0.28,
                    (t * PI).sin() * 0.65,
                    base[2] + side,
                ];
                prop.rot_euler_rad = [1.4 + t * 3.0, i as f32, side * 1.5];
            }
            f.dummy.pos_m = [1.60 + land * 0.36, (t * PI).sin() * 0.82, 0.22 * land];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * land];
            f.dummy.panicked = true;
        }
    }
}

/// 127. `BouncyCastlePack` — inflatable 5 m rainbow castle trampoline compounding every rebound
/// 1.25x higher across 3 cheerful bounces!
fn eval_bouncy_castle_pack(f: &mut PreviewFrame, phase: usize, t: f32) {
    let castle_blue = GearKind::BouncyCastlePack.accent_rgb();
    let turret_cols = [[0.98, 0.24, 0.52], [0.98, 0.82, 0.18], [0.22, 0.90, 0.56]];
    let pad_center = [0.08_f32, 0.06_f32, 0.0_f32];
    let turret_pos = [
        [0.08_f32, 0.0_f32, 0.0_f32],
        [-0.78_f32, 0.0_f32, 0.48_f32],
        [0.86_f32, 0.0_f32, -0.44_f32],
    ];

    match phase {
        0 => {
            let inflate = smoothstep(t);
            f.ferret_pos_m = [-0.36, (t * PI).sin() * 0.20, 0.0];
            f.ferret_yaw_rad = 0.45;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = pad_center;
            f.vfx.ring_radius_m = lerp(0.32, 1.42, inflate);
            f.vfx.ring_color_rgb = castle_blue;
            for i in 0..3 {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        turret_pos[i][0],
                        turret_pos[i][1] * inflate,
                        turret_pos[i][2],
                    ],
                    scale: lerp(0.22, 0.88, inflate),
                    pulse_t: inflate * 0.5,
                    color_rgb: turret_cols[i],
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * lerp(1.0, 0.72, inflate),
                    0.0,
                    base[2] * lerp(1.0, 0.72, inflate),
                ];
            }
            f.dummy.pos_m = [lerp(1.15, 0.76, inflate), 0.0, 0.06];
        }
        1 => {
            // 3 compounding bounces: peak heights grow 0.40 -> 0.68 -> 0.96 m!
            let b_idx = ((t * 3.0).floor() as usize).min(2);
            let b_u = (t * 3.0).fract();
            let ferret_peaks = [0.40_f32, 0.68_f32, 0.96_f32];
            let prop_peaks = [0.48_f32, 0.86_f32, 1.32_f32];
            let dummy_peaks = [0.54_f32, 0.96_f32, 1.42_f32];

            let fy = (b_u * PI).sin() * ferret_peaks[b_idx];
            f.ferret_pos_m = [-0.30 + (t * TAU).sin() * 0.14, fy, (t * PI).sin() * 0.12];
            f.ferret_yaw_rad = 0.40 + t * TAU * 0.75;
            f.ferret_roll_rad = (b_u * TAU).sin() * 0.25;
            f.ferret_anim_input.on_floor = fy < 0.08;
            f.ferret_anim_input.dook_timer_secs = 0.52;

            let squash = (1.0 - (b_u * PI).sin()).clamp(0.0, 1.0);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = pad_center;
            f.vfx.ring_radius_m = 1.40 + squash * 0.24;
            f.vfx.ring_color_rgb = turret_cols[b_idx];
            f.vfx.dome_visible = squash > 0.65;
            f.vfx.dome_center_m = [pad_center[0], 0.16, pad_center[2]];
            f.vfx.dome_radius_m = 0.78 + squash * 0.26;
            f.vfx.dome_color_rgb = castle_blue;

            for i in 0..3 {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: turret_pos[i],
                    scale: (if i == 0 { 1.35 } else { 0.72 }) + squash * 0.14,
                    pulse_t: b_u,
                    color_rgb: turret_cols[i],
                };
            }
            f.camera_shake_m = shake_pulse(b_u, 0.04 + b_idx as f32 * 0.015);

            if burst_hit(t, 0.02) || burst_hit(t, 0.35) || burst_hit(t, 0.68) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.08, 0.28, 0.0],
                    color_rgb: turret_cols[b_idx],
                    count: 18,
                    speed_mps: 4.6 + b_idx as f32 * 0.8,
                    size_m: 0.12,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let p_u = ((t * 3.0) + i as f32 * 0.08).fract();
                prop.pos_m = [
                    base[0] * 0.72,
                    (p_u * PI).sin() * prop_peaks[b_idx],
                    base[2] * 0.72,
                ];
                prop.rot_euler_rad = [t * 7.5, i as f32 + t * 5.0, -t * 6.2];
            }
            f.dummy.pos_m = [0.76, (b_u * PI).sin() * dummy_peaks[b_idx], 0.06];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + b_u * PI, (b_u * PI).sin() * -0.55];
            f.dummy.panicked = true;
        }
        _ => {
            let fling = ease_out(t);
            f.ferret_pos_m = [-0.26, (t * PI * 2.0).sin().abs() * 0.36, 0.0];
            f.ferret_yaw_rad = 0.28;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = pad_center;
            f.vfx.ring_radius_m = lerp(1.48, 1.98, fling);
            f.vfx.ring_color_rgb = castle_blue;
            for i in 0..3 {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: turret_pos[i],
                    scale: lerp(0.92, 0.60, fling),
                    pulse_t: 1.0 - t,
                    color_rgb: turret_cols[i],
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (0.72 + fling * 1.05),
                    (t * PI).sin() * 1.05,
                    base[2] * (0.72 + fling * 1.05),
                ];
                prop.rot_euler_rad = [1.8 + t * 5.0, i as f32, -1.6];
            }
            f.dummy.pos_m = [
                0.76 + fling * 1.08,
                (t * PI).sin() * 1.25,
                0.06 + fling * 0.25,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.2 * fling];
            f.dummy.panicked = true;
        }
    }
}

/// 128. `HotPotatoBombPack` — ticking smiley hot-potato bomb passed frantically across targets
/// with escalating pass counters before erupting in a confetti supernova!
fn eval_hot_potato_bomb_pack(f: &mut PreviewFrame, phase: usize, t: f32) {
    let bomb_orange = GearKind::HotPotatoBombPack.accent_rgb();
    let fuse_red = [1.0, 0.16, 0.16];
    let confetti_gold = [1.0, 0.86, 0.22];
    f.ferret_pos_m = [-1.24, 0.0, 0.16];
    f.ferret_yaw_rad = FRAC_PI_2 - 0.14;

    match phase {
        0 => {
            let lob = ease_out(t);
            f.ferret_pos_m = [-1.24, (t * PI).sin() * 0.22, 0.16];
            let start = [-0.90, 0.42, 0.12];
            let end = [1.14, 0.62, 0.0];
            let pos = lerp_vec3(start, end, lob);
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [pos[0], pos[1] + (lob * PI).sin() * 0.56, pos[2]];
            f.vfx.projectile_radius_m = 0.18;
            f.vfx.projectile_color_rgb = bomb_orange;
            f.vfx.tether_visible = lob < 0.85;
            f.vfx.tether_start_m = start;
            f.vfx.tether_end_m = f.vfx.projectile_pos_m;
            f.vfx.tether_color_rgb = confetti_gold;
            f.dummy.pos_m = [1.14, 0.0, 0.0];
            f.dummy.panicked = lob > 0.65;
        }
        1 => {
            // 3 escalating panic passes: Dummy -> Prop 1 -> Prop 3 -> Dummy!
            let pass_idx = ((t * 3.0).floor() as usize).min(2);
            let pass_u = (t * 3.0).fract();
            let stops = [
                [1.08_f32, 0.58_f32, 0.04_f32],
                [
                    RADIAL_PROP_REST[0][0] * 0.55,
                    0.44,
                    RADIAL_PROP_REST[0][2] * 0.95,
                ],
                [
                    RADIAL_PROP_REST[3][0] * 0.72,
                    0.44,
                    RADIAL_PROP_REST[3][2] * 0.95,
                ],
                [0.82_f32, 0.62_f32, 0.0_f32],
            ];
            let from = stops[pass_idx];
            let to = stops[pass_idx + 1];
            let bomb = lerp_vec3(from, to, ease_out(pass_u));
            let bomb_y = bomb[1] + (pass_u * PI).sin() * 0.48;
            let blink = (t * (18.0 + pass_idx as f32 * 14.0)).sin() > 0.0;

            f.ferret_pos_m = [-1.24, (t * TAU * 2.5).sin().abs() * 0.14, 0.16];
            f.ferret_anim_input.dook_timer_secs = 0.45;

            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [bomb[0], bomb_y, bomb[2]];
            f.vfx.projectile_radius_m =
                0.19 + (pass_idx as f32) * 0.045 + if blink { 0.03 } else { 0.0 };
            f.vfx.projectile_color_rgb = if blink { fuse_red } else { bomb_orange };

            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = from;
            f.vfx.tether_end_m = f.vfx.projectile_pos_m;
            f.vfx.tether_color_rgb = confetti_gold;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [bomb[0], 0.10, bomb[2]];
            f.vfx.ring_radius_m = 0.42 + (pass_idx as f32) * 0.22 + (pass_u * PI).sin() * 0.24;
            f.vfx.ring_color_rgb = if blink { fuse_red } else { bomb_orange };

            // Escalating pass-counter sparks lighting up overhead (1 -> 2 -> 3)!
            for i in 0..=pass_idx {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [-0.15 + i as f32 * 0.45, 1.18, -0.25],
                    scale: 0.48 + (i as f32) * 0.10,
                    pulse_t: pass_u,
                    color_rgb: if i == 2 { fuse_red } else { confetti_gold },
                };
            }

            if burst_hit(t, 0.34) || burst_hit(t, 0.67) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [bomb[0], bomb_y, bomb[2]],
                    color_rgb: bomb_orange,
                    count: 14,
                    speed_mps: 4.4,
                    size_m: 0.11,
                });
            }

            // Panicked dummy sprints frantically trying to dodge the pass!
            f.dummy.pos_m = [
                lerp(1.14, 0.82, t) + (t * 22.0).sin() * 0.12,
                (t * 18.0).sin().abs() * 0.22,
                (t * 12.0).cos() * 0.32,
            ];
            f.dummy.lean_rad = (t * 24.0).sin() * 0.36;
            f.dummy.panicked = true;

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * 0.86,
                    (t * 16.0 + i as f32 * 1.4).sin().abs() * 0.20,
                    base[2] * 0.92,
                ];
                prop.rot_euler_rad = [(t * 12.0).sin() * 0.25, i as f32 + t * 2.0, 0.0];
            }
        }
        _ => {
            // BOOM!! Confetti supernova detonates from the escalated hot potato!
            let boom = ease_out(t);
            let epic = [0.76_f32, 0.42_f32, 0.0_f32];
            f.ferret_pos_m = [-1.24, (t * PI * 2.0).sin().abs() * 0.34, 0.16];
            f.ferret_anim_input.dook_timer_secs = 0.55;
            f.vfx.dome_visible = t < 0.72;
            f.vfx.dome_center_m = epic;
            f.vfx.dome_radius_m = lerp(0.28, 1.56, boom);
            f.vfx.dome_color_rgb = bomb_orange;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [epic[0], 0.14, epic[2]];
            f.vfx.ring_radius_m = lerp(0.30, 2.15, boom);
            f.vfx.ring_color_rgb = confetti_gold;
            f.camera_shake_m = shake_pulse(t, 0.10);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: epic,
                    color_rgb: confetti_gold,
                    count: 26,
                    speed_mps: 6.4,
                    size_m: 0.15,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (0.86 + boom * 0.92),
                    (t * PI).sin() * 1.24,
                    base[2] * (0.92 + boom * 0.92),
                ];
                prop.rot_euler_rad = [t * 9.5, i as f32 + t * 5.0, -t * 8.2];
            }
            f.dummy.pos_m = [0.82 + boom * 1.05, (t * PI).sin() * 1.32, boom * 0.34];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, -2.6 * boom];
            f.dummy.panicked = true;
        }
    }
}

/// 129. `RailCannonPack` — instant 36 m piercing cyan railgun beam followed by a violent inward
/// vacuum-tunnel implosion slamming flanking props & dummy into the corridor centerline!
fn eval_rail_cannon_pack(f: &mut PreviewFrame, phase: usize, t: f32) {
    let rail_cyan = GearKind::RailCannonPack.accent_rgb();
    let vacuum_violet = [0.58, 0.24, 0.98];
    let corridor_props: [[f32; 3]; PREVIEW_PROP_COUNT] = [
        [-0.08, 0.0, 0.86],
        [0.44, 0.0, -0.84],
        [0.92, 0.0, 0.88],
        [1.34, 0.0, -0.82],
    ];
    let muzzle = [-0.94_f32, 0.42_f32, 0.0_f32];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.08, 0.0, 0.0];

    match phase {
        0 => {
            let charge = smoothstep(t);
            f.ferret_pos_m = [-1.28, 0.0, 0.0];
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.20, 0.32, 0.0];
            f.vfx.ring_radius_m = lerp(0.95, 0.26, charge);
            f.vfx.ring_color_rgb = rail_cyan;
            for i in 0..3 {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t > 0.20,
                    pos_m: [-0.88 + i as f32 * 0.24, 0.42, 0.0],
                    scale: lerp(0.20, 0.56, charge),
                    pulse_t: ((t * 6.0) + i as f32 * 0.3).fract(),
                    color_rgb: rail_cyan,
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                prop.pos_m = corridor_props[i];
                prop.rot_euler_rad = [0.0, i as f32 * 0.6, 0.0];
            }
        }
        1 => {
            // Instant piercing supersonic rail slug + shock cone!
            let recoil = (1.0 - ease_out(t)) * 0.24;
            f.ferret_pos_m = [-1.28 - recoil, 0.0, 0.0];
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = muzzle;
            f.vfx.beam_end_m = [2.05, 0.42, 0.0];
            f.vfx.beam_radius_m = lerp(0.13, 0.07, t);
            f.vfx.beam_color_rgb = rail_cyan;

            let slug_x = lerp(-0.80, 1.98, ease_out((t * 1.45).min(1.0)));
            f.vfx.projectile_visible = t < 0.78;
            f.vfx.projectile_pos_m = [slug_x, 0.42, 0.0];
            f.vfx.projectile_radius_m = 0.16;
            f.vfx.projectile_color_rgb = rail_cyan;

            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = muzzle;
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 2.40;
            f.vfx.cone_radius_m = lerp(0.28, 0.62, ease_out(t));
            f.vfx.cone_color_rgb = rail_cyan;

            f.camera_shake_m = shake_pulse(t, 0.09);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.45, 0.42, 0.0],
                    color_rgb: rail_cyan,
                    count: 24,
                    speed_mps: 6.4,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = corridor_props[i];
                let z_sign = base[2].signum();
                let bump = (t * PI).sin();
                prop.pos_m = [base[0], bump * 0.34, base[2] + z_sign * bump * 0.22];
                prop.rot_euler_rad = [bump * 2.4, i as f32, -z_sign * bump * 1.8];
            }
            let push = ease_out(t);
            f.dummy.pos_m = [1.08 + push * 0.56, (t * PI).sin() * 0.48, 0.0];
            f.dummy.lean_rad = -0.68 * push;
            f.dummy.panicked = true;
        }
        _ => {
            // VACUUM IMPLOSION: corridor violently sucks flanking clutter & dummy straight to z=0!
            let suck = ease_out(t);
            f.ferret_pos_m = [-1.28, 0.0, 0.0];
            f.vfx.beam_visible = t < 0.78;
            f.vfx.beam_start_m = muzzle;
            f.vfx.beam_end_m = [1.85, 0.42, 0.0];
            f.vfx.beam_radius_m = lerp(0.15, 0.025, suck);
            f.vfx.beam_color_rgb = vacuum_violet;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.62, 0.34, 0.0];
            f.vfx.ring_radius_m = lerp(1.88, 0.20, suck);
            f.vfx.ring_color_rgb = vacuum_violet;
            f.camera_shake_m = shake_pulse(((t - 0.52).max(0.0) / 0.48).clamp(0.0, 1.0), 0.08);
            if burst_hit(t, 0.54) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.65, 0.42, 0.0],
                    color_rgb: vacuum_violet,
                    count: 22,
                    speed_mps: 5.5,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = corridor_props[i];
                let z_sign = base[2].signum();
                prop.pos_m = [
                    lerp(base[0], 0.52 + (i as f32 - 1.5) * 0.24, suck),
                    (t * PI).sin() * 0.78,
                    lerp(base[2], z_sign * 0.10, suck),
                ];
                prop.rot_euler_rad = [t * 8.0, i as f32, z_sign * t * 7.2];
            }
            f.dummy.pos_m = [lerp(1.64, 0.88, suck), (t * PI).sin() * 0.88, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, suck * 1.45];
            f.dummy.panicked = true;
        }
    }
}

// ---------------------------------------------------------------------------
// Paws Wearables (indices 130..140)
// ---------------------------------------------------------------------------

/// 130. `IceRinkBlades` — graceful figure-eight ice-skating carve dropping glistening cyan
/// ice tiles that send the bystander and props spinning uncontrollably!
fn eval_ice_rink_blades(f: &mut PreviewFrame, phase: usize, t: f32) {
    let ice_cyan = GearKind::IceRinkBlades.accent_rgb();
    let tile_spots = [
        [-0.68_f32, 0.05_f32, 0.34_f32],
        [0.02_f32, 0.05_f32, -0.32_f32],
        [0.72_f32, 0.05_f32, 0.32_f32],
    ];
    f.dummy.pos_m = [1.14, 0.0, 0.08];

    match phase {
        0 => {
            let glide = smoothstep(t);
            f.ferret_pos_m = [lerp(-1.26, -0.78, glide), 0.0, lerp(-0.42, 0.14, glide)];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35;
            f.ferret_roll_rad = -0.22 * glide;
            f.ferret_anim_input.has_skates = true;
            f.ferret_anim_input.horiz_speed_mps = 9.0;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [f.ferret_pos_m[0] - 0.14, 0.14, f.ferret_pos_m[2]];
            f.vfx.cone_dir = [-0.90, 0.15, -0.40];
            f.vfx.cone_length_m = 0.72;
            f.vfx.cone_radius_m = 0.28;
            f.vfx.cone_color_rgb = ice_cyan;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.05, 0.0];
            f.vfx.ring_radius_m = lerp(0.40, 1.38, glide);
            f.vfx.ring_color_rgb = ice_cyan;
        }
        1 => {
            // Smooth figure-8 ice-rink carve leaving 3 glistening cyan ice-tile markers!
            let ang = t * TAU;
            let fx = ang.sin() * 0.92;
            let fz = (ang * 2.0).sin() * 0.48;
            let vx = ang.cos() * 0.92;
            let vz = (ang * 2.0).cos() * 0.96;
            f.ferret_pos_m = [fx, 0.02, fz];
            f.ferret_yaw_rad = vx.atan2(vz);
            f.ferret_roll_rad = -(ang * 2.0).sin() * 0.42;
            f.ferret_anim_input.has_skates = true;
            f.ferret_anim_input.horiz_speed_mps = 15.5;
            f.ferret_anim_input.is_sprinting = true;
            f.ferret_anim_input.turn_rate_rad_s = (ang * 2.0).cos() * 4.2;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.05, 0.0];
            f.vfx.ring_radius_m = 1.44;
            f.vfx.ring_color_rgb = ice_cyan;

            for i in 0..3 {
                let reveal = ((t - i as f32 * 0.18) / 0.25).clamp(0.0, 1.0);
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: reveal > 0.0,
                    pos_m: tile_spots[i],
                    scale: lerp(0.16, 0.72, ease_out(reveal)),
                    pulse_t: ((t * 4.0) + i as f32 * 0.33).fract(),
                    color_rgb: ice_cyan,
                };
            }
            if burst_hit(t, 0.18) || burst_hit(t, 0.56) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [fx, 0.18, fz],
                    color_rgb: ice_cyan,
                    count: 16,
                    speed_mps: 3.8,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let spin = t * (5.2 + i as f32 * 1.1);
                prop.pos_m = [
                    base[0] + spin.cos() * 0.28,
                    0.04,
                    base[2] + spin.sin() * 0.24,
                ];
                prop.rot_euler_rad = [0.0, spin * 2.2, 0.18 * spin.sin()];
            }
            // Dummy hits the fresh cyan ice and begins spinning out!
            f.dummy.pos_m = [
                1.14 - (t * PI).sin() * 0.24,
                (t * TAU * 2.0).sin().abs() * 0.10,
                0.08 + (t * TAU).sin() * 0.34,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 2.5, (t * TAU).sin() * 0.32];
            f.dummy.panicked = true;
        }
        _ => {
            let slide = ease_out(t);
            f.ferret_pos_m = [-0.68, (t * PI).sin() * 0.32, -0.10];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.22 + t * TAU;
            f.ferret_anim_input.has_skates = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.05, 0.0];
            f.vfx.ring_radius_m = lerp(1.44, 1.72, slide);
            f.vfx.ring_color_rgb = ice_cyan;
            for i in 0..3 {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: tile_spots[i],
                    scale: lerp(0.72, 0.42, slide),
                    pulse_t: 1.0 - t,
                    color_rgb: ice_cyan,
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.15 + slide * 0.55),
                    0.02,
                    base[2] * (1.15 + slide * 0.55),
                ];
                prop.rot_euler_rad = [0.0, i as f32 + t * 10.0, 0.0];
            }
            f.dummy.pos_m = [
                1.14 + slide * 0.72,
                (t * PI).sin() * 0.34,
                0.08 + slide * 0.48,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 3.0, -1.35 * slide];
            f.dummy.panicked = true;
        }
    }
}

/// 131. `SuctionOctoPaws` — accelerating 5-bounce pinball wall-ricochet chain leaving neon
/// suction pop markers at every ricochet vertex!
fn eval_suction_octo_paws(f: &mut PreviewFrame, phase: usize, t: f32) {
    let octo_pink = GearKind::SuctionOctoPaws.accent_rgb();
    let pop_cyan = [0.24, 0.90, 1.0];
    let pts: [[f32; 3]; 6] = [
        [-1.24, 0.06, 0.46],
        [-0.36, 0.24, -0.68],
        [0.44, 0.34, 0.64],
        [1.12, 0.22, -0.34],
        [-0.42, 0.40, -0.44],
        [1.04, 0.14, 0.16],
    ];
    f.dummy.pos_m = [1.22, 0.0, 0.12];

    match phase {
        0 => {
            f.ferret_pos_m = pts[0];
            f.ferret_yaw_rad = FRAC_PI_2 + 0.55;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [pts[0][0], 0.08, pts[0][2]];
            f.vfx.ring_radius_m = lerp(0.86, 0.28, ease_out(t));
            f.vfx.ring_color_rgb = octo_pink;
        }
        1 => {
            // Accelerating 5-segment zig-zag pinball ricochet!
            let seg_f = (t * 5.0).min(4.999);
            let seg = seg_f.floor() as usize;
            let u = seg_f.fract();
            let p_from = pts[seg];
            let p_to = pts[seg + 1];
            let cur = lerp_vec3(p_from, p_to, u);
            let dx = p_to[0] - p_from[0];
            let dz = p_to[2] - p_from[2];

            f.ferret_pos_m = [cur[0], (cur[1] + (u * PI).sin() * 0.24).min(0.92), cur[2]];
            f.ferret_yaw_rad = dx.atan2(dz);
            f.ferret_roll_rad = (if seg % 2 == 0 { 0.48 } else { -0.48 }) * (u * PI).sin();
            f.ferret_anim_input.horiz_speed_mps = 16.0 + seg as f32 * 3.0;
            f.ferret_anim_input.is_sprinting = true;
            f.ferret_anim_input.on_floor = false;

            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = p_from;
            f.vfx.tether_end_m = f.ferret_pos_m;
            f.vfx.tether_color_rgb = octo_pink;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [p_from[0], 0.14, p_from[2]];
            f.vfx.ring_radius_m = lerp(0.20, 0.92, ease_out(u));
            f.vfx.ring_color_rgb = if seg % 2 == 0 { octo_pink } else { pop_cyan };

            // Recent 3 suction-pop markers clinging to ricochet points.
            for slot in 0..3 {
                if seg >= slot {
                    let pt = pts[seg - slot];
                    f.vfx.sticky_nodes[slot] = PreviewStickyPose {
                        visible: true,
                        pos_m: [pt[0], pt[1] + 0.12, pt[2]],
                        scale: 0.68 - slot as f32 * 0.12,
                        pulse_t: (1.0 - u).clamp(0.0, 1.0),
                        color_rgb: if slot == 0 { octo_pink } else { pop_cyan },
                    };
                }
            }

            f.camera_shake_m = shake_pulse(u, 0.048);
            if burst_hit(t, 0.20) || burst_hit(t, 0.60) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: p_from,
                    color_rgb: octo_pink,
                    count: 16,
                    speed_mps: 5.0,
                    size_m: 0.12,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let hit = ((t - 0.18 * i as f32) / 0.45).clamp(0.0, 1.0);
                let out = ease_out(hit);
                prop.pos_m = [
                    base[0] * (1.0 + out * 0.58),
                    (hit * PI).sin() * 0.86,
                    base[2] * (1.0 + out * 0.58),
                ];
                prop.rot_euler_rad = [hit * 7.5, i as f32, -hit * 6.8];
            }
            let d_hit = ((t - 0.56) / 0.44).clamp(0.0, 1.0);
            f.dummy.pos_m = [
                1.22 + ease_out(d_hit) * 0.42,
                (d_hit * PI).sin() * 0.72,
                0.12,
            ];
            f.dummy.panicked = d_hit > 0.0;
        }
        _ => {
            let clear = ease_out(t);
            f.ferret_pos_m = [lerp(1.04, 0.42, clear), (t * PI).sin() * 0.24, 0.16];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.28;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.18, 0.14, 0.12];
            f.vfx.ring_radius_m = lerp(0.32, 1.88, clear);
            f.vfx.ring_color_rgb = octo_pink;
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.18, 0.44, 0.12],
                    color_rgb: octo_pink,
                    count: 20,
                    speed_mps: 5.8,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.62, (1.0 - clear) * 0.22, base[2] * 1.62];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
            f.dummy.pos_m = [
                1.64 + clear * 0.32,
                (t * PI).sin() * 0.62,
                0.12 + clear * 0.30,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, -1.55 * clear];
            f.dummy.panicked = true;
        }
    }
}

/// 132. `QuicksandSandals` — swirling golden quicksand vortex spiraling targets inward &
/// waist-deep before an explosive upward sand-fountain burp!
fn eval_quicksand_sandals(f: &mut PreviewFrame, phase: usize, t: f32) {
    let sand_gold = GearKind::QuicksandSandals.accent_rgb();
    let pit = [0.34_f32, 0.05_f32, 0.0_f32];
    f.ferret_pos_m = [-1.14, 0.0, 0.16];
    f.ferret_yaw_rad = FRAC_PI_2 - 0.16;

    match phase {
        0 => {
            let stomp = ease_out(t);
            f.ferret_pos_m = [-1.14, (t * PI).sin() * 0.32, 0.16];
            f.ferret_anim_input.just_landed_speed_mps = if t > 0.78 { 12.0 } else { 0.0 };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = pit;
            f.vfx.ring_radius_m = lerp(0.24, 1.46, stomp);
            f.vfx.ring_color_rgb = sand_gold;
            f.dummy.pos_m = [1.26, 0.0, 0.06];
        }
        1 => {
            // Spiral inward & sink waist-deep into the swirling golden sand vortex!
            let sink = smoothstep(t);
            f.ferret_pos_m = [-1.14, (t * TAU * 2.0).sin().abs() * 0.10, 0.16];
            f.ferret_anim_input.dook_timer_secs = 0.40;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = pit;
            f.vfx.ring_radius_m = lerp(1.46, 0.78, sink) + (t * 14.0).sin() * 0.06;
            f.vfx.ring_color_rgb = sand_gold;

            // 3 golden sand-vortex spiral orbs pulling inward.
            for i in 0..3 {
                let ang = t * TAU * 2.2 + i as f32 * (TAU / 3.0);
                let rad = lerp(1.24, 0.28, sink);
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        pit[0] + ang.cos() * rad,
                        0.14,
                        pit[2] + ang.sin() * rad * 0.78,
                    ],
                    scale: 0.56,
                    pulse_t: ((t * 4.0) + i as f32 * 0.33).fract(),
                    color_rgb: sand_gold,
                };
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = t * TAU * 1.8 + i as f32 * FRAC_PI_2;
                let r = lerp(1.18, 0.26, sink);
                prop.pos_m = [
                    pit[0] + ang.cos() * r,
                    lerp(0.0, -0.18, sink),
                    pit[2] + ang.sin() * r * 0.76,
                ];
                prop.rot_euler_rad = [0.22 * sink, ang * 1.4, -0.22 * sink];
            }
            let d_ang = t * TAU * 1.4;
            let d_r = lerp(0.92, 0.16, sink);
            f.dummy.pos_m = [
                pit[0] + d_ang.cos() * d_r,
                lerp(0.0, -0.34, sink),
                pit[2] + d_ang.sin() * d_r * 0.65,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 1.6, (t * 20.0).sin() * 0.22];
            f.dummy.panicked = true;
        }
        _ => {
            // SAND BURP!! Upward golden sand fountain launches every sunken target skyward!
            let burp = ease_out(t);
            f.ferret_pos_m = [-1.14, (t * PI).sin() * 0.24, 0.16];
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [pit[0], 0.04, pit[2]];
            f.vfx.cone_dir = [0.0, 1.0, 0.0];
            f.vfx.cone_length_m = lerp(0.45, 1.65, burp);
            f.vfx.cone_radius_m = 0.62;
            f.vfx.cone_color_rgb = sand_gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = pit;
            f.vfx.ring_radius_m = lerp(0.35, 2.02, burp);
            f.vfx.ring_color_rgb = sand_gold;
            f.camera_shake_m = shake_pulse(t, 0.08);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [pit[0], 0.30, pit[2]],
                    color_rgb: sand_gold,
                    count: 24,
                    speed_mps: 6.2,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = i as f32 * FRAC_PI_2 + 0.45;
                prop.pos_m = [
                    pit[0] + ang.cos() * (0.28 + burp * 1.15),
                    (t * PI).sin() * 1.38,
                    pit[2] + ang.sin() * (0.24 + burp * 0.85),
                ];
                prop.rot_euler_rad = [t * 9.0, ang, -t * 7.5];
            }
            f.dummy.pos_m = [pit[0] + burp * 1.18, (t * PI).sin() * 1.48, burp * 0.22];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, -2.4 * burp];
            f.dummy.panicked = true;
        }
    }
}

/// 133. `VelcroStackSocks` — vertically stacking all 4 stage props into a swaying 4-story
/// Jenga tower before base-kicking block #0 straight into the startled dummy!
fn eval_velcro_stack_socks(f: &mut PreviewFrame, phase: usize, t: f32) {
    let velcro_purple = GearKind::VelcroStackSocks.accent_rgb();
    let spark_magenta = [0.98, 0.24, 0.82];
    let tower_x = 0.08_f32;
    f.dummy.pos_m = [1.22, 0.0, 0.0];

    match phase {
        0 => {
            let gather = smoothstep(t);
            f.ferret_pos_m = [
                -0.98 + (t * 28.0).sin() * 0.04,
                (t * 16.0).sin().abs() * 0.08,
                0.0,
            ];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [tower_x, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(1.48, 0.42, gather);
            f.vfx.ring_color_rgb = velcro_purple;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let target = [tower_x, i as f32 * VELCRO_STORY_STEP_M, 0.0];
                prop.pos_m = lerp_vec3(RADIAL_PROP_REST[i], target, gather);
                prop.rot_euler_rad = [0.0, (1.0 - gather) * i as f32, 0.0];
            }
        }
        1 => {
            // Towering vertical 4-story Jenga stack swaying dramatically while ferret winds up a kick!
            let sway_phase = t * TAU * 2.0;
            let top_sway = sway_phase.sin() * 0.16;
            f.ferret_pos_m = [lerp(-0.98, -0.78, smoothstep(t)), 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = t > 0.55;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [tower_x, 0.06, 0.0];
            f.vfx.beam_end_m = [tower_x + top_sway, VELCRO_STORY_STEP_M * 3.4, 0.0];
            f.vfx.beam_radius_m = 0.048;
            f.vfx.beam_color_rgb = velcro_purple;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [tower_x, 0.08, 0.0];
            f.vfx.ring_radius_m = 0.58 + (t * 12.0).sin().abs() * 0.14;
            f.vfx.ring_color_rgb = spark_magenta;

            // 3 glowing Velcro adhesive bonds between stories 0-1, 1-2, 2-3!
            for s in 0..3 {
                let frac = (s as f32 + 1.0) / 3.0;
                f.vfx.sticky_nodes[s] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        tower_x + top_sway * frac,
                        (s as f32 + 0.55) * VELCRO_STORY_STEP_M,
                        0.16,
                    ],
                    scale: 0.44,
                    pulse_t: ((t * 5.0) + s as f32 * 0.33).fract(),
                    color_rgb: spark_magenta,
                };
            }

            if burst_hit(t, 0.04) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [tower_x, 0.72, 0.0],
                    color_rgb: velcro_purple,
                    count: 16,
                    speed_mps: 3.8,
                    size_m: 0.11,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let story = i as f32;
                let story_sway = sway_phase.sin() * story * 0.055;
                prop.pos_m = [tower_x + story_sway, story * VELCRO_STORY_STEP_M, 0.0];
                prop.rot_euler_rad = [0.0, 0.0, -story_sway * 0.85];
            }
            f.dummy.pos_m = [1.22, 0.0, 0.0];
            f.dummy.lean_rad = -0.18 * sway_phase.sin().abs();
            f.dummy.panicked = true;
        }
        _ => {
            // BASE KICK!! Ferret kicks block #0 straight forward toppling the entire tower onto dummy!
            let kick = ease_out(t);
            f.ferret_pos_m = [
                lerp(-0.78, -0.22, ease_out((t * 1.8).min(1.0))),
                (t * PI).sin() * 0.18,
                0.0,
            ];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.attack_timer_secs = 0.30 * (1.0 - t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [tower_x + 0.22, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.95, kick);
            f.vfx.ring_color_rgb = velcro_purple;
            f.camera_shake_m = shake_pulse(t, 0.085);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [tower_x, 0.34, 0.0],
                    color_rgb: spark_magenta,
                    count: 22,
                    speed_mps: 5.8,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let delay = (i as f32) * 0.06;
                let u = ((t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
                let start_y = i as f32 * VELCRO_STORY_STEP_M;
                let x_fly = if i == 0 { 1.48 } else { 0.85 + i as f32 * 0.24 };
                prop.pos_m = [
                    tower_x + ease_out(u) * x_fly,
                    (start_y * (1.0 - u) + (u * PI).sin() * 0.65).max(0.0),
                    (if i % 2 == 0 { 0.28 } else { -0.28 }) * ease_out(u),
                ];
                prop.rot_euler_rad = [u * 7.8, i as f32, -u * 8.4];
            }
            let d_hit = ((t - 0.22) / 0.78).clamp(0.0, 1.0);
            f.dummy.pos_m = [
                1.22 + ease_out(d_hit) * 0.72,
                (d_hit * PI).sin() * 1.08,
                0.0,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.3 * d_hit];
            f.dummy.panicked = true;
        }
    }
}

/// 134. `MeteorCraterBoots` — obsidian rocket hover (`y <= 0.96 m`) locking a glowing ground
/// reticle before dive-bombing like a blazing comet into a fiery crater blast!
fn eval_meteor_crater_boots(f: &mut PreviewFrame, phase: usize, t: f32) {
    let magma = GearKind::MeteorCraterBoots.accent_rgb();
    let crimson = [1.0, 0.16, 0.08];
    let target = [0.22_f32, 0.06_f32, 0.0_f32];
    f.dummy.pos_m = [1.24, 0.0, 0.04];

    match phase {
        0 => {
            let climb = ease_out(t);
            let fx = lerp(-0.92, 0.14, climb);
            let fy = lerp(0.0, 0.94, climb);
            f.ferret_pos_m = [fx, fy, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = -0.35 * (1.0 - climb);
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.jetpack_active = true;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [fx, (fy - 0.04).max(0.05), 0.0];
            f.vfx.cone_dir = [0.0, -1.0, 0.0];
            f.vfx.cone_length_m = 0.85;
            f.vfx.cone_radius_m = 0.34;
            f.vfx.cone_color_rgb = magma;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.92, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.15, climb);
            f.vfx.ring_color_rgb = magma;
        }
        1 => {
            if t < 0.56 {
                // Steerable comet hover at y = 0.96 m <= PREVIEW_MAX_FERRET_Y_M locking molten reticle!
                let hover_u = t / 0.56;
                let fx = 0.16 + (hover_u * TAU).sin() * 0.14;
                let fy = 0.94 + (hover_u * TAU * 2.0).sin() * 0.03;
                f.ferret_pos_m = [fx, fy, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2;
                f.ferret_pitch_rad = 0.58;
                f.ferret_anim_input.on_floor = false;
                f.ferret_anim_input.jetpack_active = true;
                f.vfx.beam_visible = true;
                f.vfx.beam_start_m = [fx, fy, 0.0];
                f.vfx.beam_end_m = [target[0], 0.06, target[2]];
                f.vfx.beam_radius_m = 0.045;
                f.vfx.beam_color_rgb = crimson;
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = target;
                f.vfx.ring_radius_m = lerp(1.38, 0.48, hover_u);
                f.vfx.ring_color_rgb = crimson;
                f.vfx.dome_visible = true;
                f.vfx.dome_center_m = [fx, fy, 0.0];
                f.vfx.dome_radius_m = 0.42;
                f.vfx.dome_color_rgb = magma;
                f.dummy.panicked = true;
                f.dummy.lean_rad = -0.25;
            } else {
                // Blazing comet DIVE-BOMB straight down onto the molten reticle!
                let dive = ((t - 0.56) / 0.44).clamp(0.0, 1.0);
                let dive_sq = dive * dive;
                let fx = lerp(0.16, target[0], dive);
                let fy = lerp(0.95, 0.0, dive_sq);
                f.ferret_pos_m = [fx, fy, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2;
                f.ferret_pitch_rad = 1.08 * (1.0 - dive * 0.4);
                f.ferret_anim_input.on_floor = dive > 0.92;
                f.ferret_anim_input.vert_vel_mps = -22.0;
                f.vfx.dome_visible = true;
                f.vfx.dome_center_m = [fx, fy + 0.16, 0.0];
                f.vfx.dome_radius_m = lerp(0.46, 0.72, dive);
                f.vfx.dome_color_rgb = crimson;
                f.vfx.cone_visible = true;
                f.vfx.cone_origin_m = [fx, fy + 0.22, 0.0];
                f.vfx.cone_dir = [-0.15, 0.98, 0.0];
                f.vfx.cone_length_m = 1.15;
                f.vfx.cone_radius_m = 0.44;
                f.vfx.cone_color_rgb = magma;
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = target;
                f.vfx.ring_radius_m = lerp(0.48, 1.40, dive_sq);
                f.vfx.ring_color_rgb = crimson;
                f.camera_shake_m = shake_pulse((1.0 - dive).max(0.0), 0.075);
                if burst_hit(t, 0.92) {
                    f.vfx.burst_trigger = Some(PreviewBurst {
                        pos_m: [target[0], 0.24, target[2]],
                        color_rgb: magma,
                        count: 26,
                        speed_mps: 6.8,
                        size_m: 0.15,
                    });
                }
                f.dummy.panicked = true;
            }
        }
        _ => {
            // Fiery crater shockwave blasts all 4 props & dummy flying outward!
            let blast = ease_out(t);
            f.ferret_pos_m = [target[0], 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.18;
            f.ferret_anim_input.just_landed_speed_mps = if t < 0.18 { 20.0 } else { 0.0 };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = target;
            f.vfx.ring_radius_m = lerp(0.40, 2.22, blast);
            f.vfx.ring_color_rgb = crimson;
            for i in 0..3 {
                let ang = i as f32 * (TAU / 3.0) + 0.5;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [target[0] + ang.cos() * 0.72, 0.14, ang.sin() * 0.62],
                    scale: lerp(0.68, 0.25, blast),
                    pulse_t: 1.0 - t,
                    color_rgb: magma,
                };
            }
            f.camera_shake_m = shake_pulse(t, 0.105);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [target[0], 0.30, 0.0],
                    color_rgb: crimson,
                    count: 26,
                    speed_mps: 6.5,
                    size_m: 0.15,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + blast * 0.90),
                    (t * PI).sin() * 1.32,
                    base[2] * (1.0 + blast * 0.90),
                ];
                prop.rot_euler_rad = [t * 9.5, i as f32, -t * 8.2];
            }
            f.dummy.pos_m = [
                1.24 + blast * 0.82,
                (t * PI).sin() * 1.38,
                0.04 + blast * 0.25,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.6 * blast];
            f.dummy.panicked = true;
        }
    }
}

/// 135. `TapDanceOxfords` — 4-beat Broadway tap sequencer firing left/right/forward golden
/// shock-lines on beats 1–3 making targets hop in unison before a beat-4 jazz-hands finale!
fn eval_tap_dance_oxfords(f: &mut PreviewFrame, phase: usize, t: f32) {
    let gold = GearKind::TapDanceOxfords.accent_rgb();
    let cream = [0.98, 0.95, 0.84];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.20, 0.0, 0.02];

    match phase {
        0 => {
            let prance = smoothstep(t);
            f.ferret_pos_m = [
                lerp(-1.12, -0.62, prance),
                (t * PI * 4.0).sin().abs() * 0.14,
                0.0,
            ];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.14;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [f.ferret_pos_m[0], 0.06, 0.0];
            f.vfx.ring_radius_m = 0.68;
            f.vfx.ring_color_rgb = gold;
        }
        1 => {
            // Beats 1, 2, 3: left, right, forward synchronized tap shock-lines!
            let beat_idx = ((t * 3.0).floor() as usize).min(2);
            let beat_u = (t * 3.0).fract();
            let step_z = match beat_idx {
                0 => -0.22,
                1 => 0.22,
                _ => 0.0,
            };
            let beam_targets = [
                [1.12_f32, 0.14_f32, -0.68_f32],
                [1.12_f32, 0.14_f32, 0.68_f32],
                [1.46_f32, 0.14_f32, 0.0_f32],
            ];
            let hop_y = (beat_u * PI).sin() * 0.26;
            f.ferret_pos_m = [-0.62 + (beat_u * PI).sin() * 0.10, hop_y, step_z];
            f.ferret_yaw_rad = FRAC_PI_2 - step_z * 1.1;
            f.ferret_roll_rad = step_z * 0.95;
            f.ferret_anim_input.dook_timer_secs = 0.45;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.58, 0.14, step_z];
            f.vfx.beam_end_m = lerp_vec3(
                [-0.58, 0.14, step_z],
                beam_targets[beat_idx],
                ease_out((beat_u * 1.5).min(1.0)),
            );
            f.vfx.beam_radius_m = 0.068;
            f.vfx.beam_color_rgb = gold;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.62, 0.06, step_z];
            f.vfx.ring_radius_m = lerp(0.30, 1.18, ease_out(beat_u));
            f.vfx.ring_color_rgb = gold;

            // Beat meter notes lighting up 1 -> 2 -> 3 overhead!
            for i in 0..=beat_idx {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        -0.88 + i as f32 * 0.36,
                        1.06 + (beat_u * PI).sin() * 0.12,
                        -0.20,
                    ],
                    scale: 0.48,
                    pulse_t: beat_u,
                    color_rgb: if i == beat_idx { gold } else { cream },
                };
            }

            if burst_hit(t, 0.02) || burst_hit(t, 0.35) || burst_hit(t, 0.68) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.56, 0.18, step_z],
                    color_rgb: gold,
                    count: 14,
                    speed_mps: 4.2,
                    size_m: 0.11,
                });
            }

            // Props & dummy hop cheerfully in exact rhythm on every beat!
            let crowd_hop = (beat_u * PI).sin();
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    base[0],
                    crowd_hop * (0.42 + beat_idx as f32 * 0.14),
                    base[2],
                ];
                prop.rot_euler_rad = [0.0, i as f32 + beat_u * PI, crowd_hop * 0.35];
            }
            f.dummy.pos_m = [1.20, crowd_hop * (0.46 + beat_idx as f32 * 0.16), 0.02];
            f.dummy.lean_rad = (if beat_idx % 2 == 0 { 0.32 } else { -0.32 }) * crowd_hop;
            f.dummy.panicked = true;
        }
        _ => {
            // BEAT 4 JAZZ HANDS!! Gold starburst spins ferret and launches rhythmic crowd!
            let boom = ease_out(t);
            f.ferret_pos_m = [-0.56, (t * PI).sin() * 0.56, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 + t * TAU;
            f.ferret_anim_input.dook_timer_secs = 0.60;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.56, 0.18, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 2.15, boom);
            f.vfx.ring_color_rgb = gold;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.46, 0.36, 0.0];
            f.vfx.cone_dir = [1.0, 0.18, 0.0];
            f.vfx.cone_length_m = 2.05;
            f.vfx.cone_radius_m = 0.68;
            f.vfx.cone_color_rgb = gold;
            f.camera_shake_m = shake_pulse(t, 0.07);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.46, 0.45, 0.0],
                    color_rgb: gold,
                    count: 24,
                    speed_mps: 5.8,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + boom * 0.54, (t * PI).sin() * 1.12, base[2] * 1.42];
                prop.rot_euler_rad = [t * 8.0, i as f32, -t * 7.5];
            }
            f.dummy.pos_m = [1.20 + boom * 0.68, (t * PI).sin() * 1.22, 0.02];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.5 * boom];
            f.dummy.panicked = true;
        }
    }
}

/// 136. `CoasterLoopSkates` — glowing 360-degree vertical neon roller-coaster loop (apex at
/// `0.96 m <= 1.00 m`) with upside-down loop ride and 26 m/s slingshot exit!
fn eval_coaster_loop_skates(f: &mut PreviewFrame, phase: usize, t: f32) {
    let neon_pink = GearKind::CoasterLoopSkates.accent_rgb();
    let neon_cyan = [0.16, 0.94, 1.0];
    let loop_z = -0.04_f32;
    let loop_center = [0.0_f32, COASTER_LOOP_CENTER_Y_M, loop_z];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.26, 0.0, 0.04];

    match phase {
        0 => {
            let build = smoothstep(t);
            f.ferret_pos_m = [lerp(-1.38, -0.78, build), 0.0, loop_z];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.has_skates = true;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.06, loop_z];
            f.vfx.ring_radius_m = lerp(0.28, 0.96, build);
            f.vfx.ring_color_rgb = neon_pink;
            // Slot 1 renders `PortalHoop` upright vertically as the glowing neon coaster loop!
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: build > 0.10,
                pos_m: loop_center,
                scale: lerp(0.20, 1.08, build),
                pulse_t: t,
                color_rgb: neon_cyan,
            };
        }
        1 => {
            // Full 360-degree vertical neon loop! Top stays at 0.50 + 0.46 = 0.96 m <= 1.00 m!
            let theta = -FRAC_PI_2 + t * TAU;
            let fx = theta.cos() * COASTER_LOOP_RADIUS_M;
            let fy =
                (COASTER_LOOP_CENTER_Y_M + theta.sin() * COASTER_LOOP_RADIUS_M).clamp(0.0, 0.96);
            let prev_theta = theta - 0.55;
            let px = prev_theta.cos() * COASTER_LOOP_RADIUS_M;
            let py = (COASTER_LOOP_CENTER_Y_M + prev_theta.sin() * COASTER_LOOP_RADIUS_M)
                .clamp(0.04, 0.96);

            f.ferret_pos_m = [fx, fy, loop_z];
            f.ferret_yaw_rad = FRAC_PI_2;
            // Pitch follows the full 360° vertical loop cleanly (upside-down across apex!).
            f.ferret_pitch_rad = -(t * TAU);
            f.ferret_anim_input.has_skates = true;
            f.ferret_anim_input.horiz_speed_mps = 24.0;
            f.ferret_anim_input.is_sprinting = true;
            f.ferret_anim_input.on_floor = false;

            // Neon coaster rail spark segment tracing behind skates!
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [px, py, loop_z];
            f.vfx.beam_end_m = [fx, fy, loop_z];
            f.vfx.beam_radius_m = 0.062;
            f.vfx.beam_color_rgb = neon_pink;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.06, loop_z];
            f.vfx.ring_radius_m = 0.98 + (t * 16.0).sin().abs() * 0.14;
            f.vfx.ring_color_rgb = neon_cyan;

            // Trailing neon spark cone tangent to loop!
            let tx = theta.sin();
            let ty = -theta.cos();
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [fx, fy, loop_z];
            f.vfx.cone_dir = [tx, ty, 0.0];
            f.vfx.cone_length_m = 0.72;
            f.vfx.cone_radius_m = 0.28;
            f.vfx.cone_color_rgb = neon_pink;

            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: loop_center,
                scale: 1.12 + (t * 12.0).sin().abs() * 0.06,
                pulse_t: (t * 6.0).fract(),
                color_rgb: neon_cyan,
            };
            if burst_hit(t, 0.48) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.96, loop_z],
                    color_rgb: neon_cyan,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0], (t * 14.0 + i as f32).sin().abs() * 0.12, base[2]];
            }
            f.dummy.panicked = true;
            f.dummy.lean_rad = -0.22;
        }
        _ => {
            // 26 m/s slingshot exit blasting cleanly through props & dummy!
            let zoom = ease_out(t);
            let fx = lerp(0.0, 1.46, zoom);
            f.ferret_pos_m = [fx, 0.04, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.has_skates = true;
            f.ferret_anim_input.horiz_speed_mps = 26.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.20, 0.16, 0.0];
            f.vfx.beam_end_m = [fx, 0.16, 0.0];
            f.vfx.beam_radius_m = 0.075;
            f.vfx.beam_color_rgb = neon_pink;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.85, zoom);
            f.vfx.ring_color_rgb = neon_cyan;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.35, 0.22, 0.0],
                    color_rgb: neon_pink,
                    count: 22,
                    speed_mps: 6.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.72 } else { -0.72 };
                prop.pos_m = [
                    base[0] + zoom * 0.56,
                    (t * PI).sin() * 1.08,
                    base[2] + side * zoom,
                ];
                prop.rot_euler_rad = [t * 8.5, i as f32, side * t * 7.2];
            }
            f.dummy.pos_m = [
                1.26 + zoom * 0.72,
                (t * PI).sin() * 1.18,
                0.04 - zoom * 0.34,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.5 * zoom];
            f.dummy.panicked = true;
        }
    }
}

/// 137. `CircusStiltPaws` — telescoping red-gold circus stilts lifting the ferret cleanly to
/// `y = 0.82..0.92 m <= 1.00 m` for booming giant strides sweeping props & dummy aside!
fn eval_circus_stilt_paws(f: &mut PreviewFrame, phase: usize, t: f32) {
    let stilt_red = GearKind::CircusStiltPaws.accent_rgb();
    let circus_gold = [0.98, 0.82, 0.20];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.14, 0.0, 0.04];

    match phase {
        0 => {
            let ext = smoothstep(t);
            let fx = -0.96_f32;
            let fy = lerp(0.0, 0.82, ext);
            f.ferret_pos_m = [fx, fy, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.beam_visible = ext > 0.08;
            f.vfx.beam_start_m = [fx, fy + 0.02, -0.14];
            f.vfx.beam_end_m = [fx, 0.02, -0.14];
            f.vfx.beam_radius_m = 0.042;
            f.vfx.beam_color_rgb = stilt_red;
            f.vfx.tether_visible = ext > 0.08;
            f.vfx.tether_start_m = [fx, fy + 0.02, 0.14];
            f.vfx.tether_end_m = [fx, 0.02, 0.14];
            f.vfx.tether_color_rgb = circus_gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(0.26, 0.85, ext);
            f.vfx.ring_color_rgb = circus_gold;
        }
        1 => {
            // Giant towering circus strides stepping straight over props & sweeping crowds!
            let stride_ang = t * TAU * 2.0;
            let fx = lerp(-0.96, 0.78, smoothstep(t));
            let fy = (0.78 + stride_ang.sin().abs() * 0.14).min(0.92);
            let leg_l_dx = stride_ang.sin() * 0.34;
            let leg_r_dx = -stride_ang.sin() * 0.34;

            f.ferret_pos_m = [fx, fy, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_roll_rad = stride_ang.cos() * 0.14;
            f.ferret_anim_input.horiz_speed_mps = 12.0;
            f.ferret_anim_input.on_floor = true;

            // Twin visible telescoping red & gold stilt legs extending to the floor!
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [fx, fy + 0.04, -0.14];
            f.vfx.beam_end_m = [fx + leg_l_dx, 0.02, -0.16];
            f.vfx.beam_radius_m = 0.046;
            f.vfx.beam_color_rgb = stilt_red;

            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [fx, fy + 0.04, 0.14];
            f.vfx.tether_end_m = [fx + leg_r_dx, 0.02, 0.16];
            f.vfx.tether_color_rgb = circus_gold;

            let step_u = (t * 4.0).fract();
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx + 0.18, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.24, ease_out(step_u));
            f.vfx.ring_color_rgb = circus_gold;

            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [fx + leg_l_dx, 0.0, -0.16],
                scale: 0.85,
                pulse_t: step_u,
                color_rgb: circus_gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: [fx + leg_r_dx, 0.0, 0.16],
                scale: 0.85,
                pulse_t: (step_u + 0.5).fract(),
                color_rgb: stilt_red,
            };

            f.camera_shake_m = shake_pulse(step_u, 0.04);
            if burst_hit(t, 0.25) || burst_hit(t, 0.75) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [fx + 0.20, 0.18, 0.0],
                    color_rgb: circus_gold,
                    count: 16,
                    speed_mps: 4.6,
                    size_m: 0.12,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((fx - base[0] + 0.42) / 0.72).clamp(0.0, 1.0);
                let side = if i % 2 == 0 { 0.68 } else { -0.68 };
                prop.pos_m = [
                    base[0] + ease_out(hit) * 0.42,
                    (hit * PI).sin() * 0.78,
                    base[2] + side * ease_out(hit),
                ];
                prop.rot_euler_rad = [hit * 6.8, i as f32, side * hit * 6.2];
            }
            let d_hit = ((t - 0.55) / 0.45).clamp(0.0, 1.0);
            f.dummy.pos_m = [
                1.14 + ease_out(d_hit) * 0.62,
                (d_hit * PI).sin() * 0.92,
                0.04,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.8 * d_hit];
            f.dummy.panicked = d_hit > 0.0;
        }
        _ => {
            let retract = smoothstep(t);
            let fx = 0.78_f32;
            let fy = lerp(0.82, 0.0, retract);
            f.ferret_pos_m = [fx, fy, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.42;
            f.vfx.beam_visible = fy > 0.08;
            f.vfx.beam_start_m = [fx, fy + 0.02, -0.14];
            f.vfx.beam_end_m = [fx, 0.02, -0.14];
            f.vfx.beam_radius_m = 0.042;
            f.vfx.beam_color_rgb = stilt_red;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.55, retract);
            f.vfx.ring_color_rgb = stilt_red;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.78 } else { -0.78 };
                prop.pos_m = [base[0] + 0.46, 0.0, base[2] + side];
                prop.rot_euler_rad = [1.4, i as f32, side];
            }
            f.dummy.pos_m = [1.76, 0.0, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 138. `PinballFlipperShoes` — twin 3.5 m glowing neon pinball flipper paddles snapping
/// forward in arcade clicks to whip props & dummy downrange!
fn eval_pinball_flipper_shoes(f: &mut PreviewFrame, phase: usize, t: f32) {
    let flip_cyan = GearKind::PinballFlipperShoes.accent_rgb();
    let gold = [0.98, 0.84, 0.20];
    let hinge_l = [-0.36_f32, 0.20_f32, -0.66_f32];
    let hinge_r = [-0.36_f32, 0.20_f32, 0.66_f32];
    let pad_l = [-0.36_f32, 0.0_f32, -0.66_f32];
    let pad_r = [-0.36_f32, 0.0_f32, 0.66_f32];
    let paddle_len = 0.84_f32;
    f.ferret_pos_m = [-1.14, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;

    let paddle_tip = |hinge: [f32; 3], z_sign: f32, ang_rad: f32| -> [f32; 3] {
        [
            hinge[0] + ang_rad.sin() * paddle_len,
            hinge[1],
            hinge[2] - z_sign * ang_rad.cos() * paddle_len,
        ]
    };

    match phase {
        0 => {
            let plant = smoothstep(t);
            let ang = -0.45_f32;
            f.ferret_pos_m = [lerp(-0.92, -1.14, plant), (t * PI).sin() * 0.14, 0.0];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: pad_l,
                scale: lerp(0.18, 0.68, plant),
                pulse_t: 0.2,
                color_rgb: gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: pad_r,
                scale: lerp(0.18, 0.68, plant),
                pulse_t: 0.2,
                color_rgb: gold,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = hinge_l;
            f.vfx.beam_end_m = paddle_tip(hinge_l, -1.0, ang);
            f.vfx.beam_radius_m = 0.095;
            f.vfx.beam_color_rgb = flip_cyan;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = hinge_r;
            f.vfx.tether_end_m = paddle_tip(hinge_r, 1.0, ang);
            f.vfx.tether_color_rgb = flip_cyan;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let target = [0.06 + (i as f32 - 1.5) * 0.12, 0.0, (i as f32 - 1.5) * 0.26];
                prop.pos_m = lerp_vec3(RIGHT_SIDE_PROP_REST[i], target, plant);
            }
            f.dummy.pos_m = [lerp(1.18, 0.32, plant), 0.0, 0.0];
        }
        1 => {
            // Double crisp arcade flipper snap (-0.45 -> +0.88 rad)!
            let snap_u = (t * 2.0).fract();
            let snap = (snap_u * PI).sin();
            let ang = lerp(-0.45, 0.88, ease_out(snap));

            f.ferret_pos_m = [-1.14, snap * 0.18, 0.0];
            f.ferret_anim_input.dook_timer_secs = 0.44;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: pad_l,
                scale: 0.72 + snap * 0.12,
                pulse_t: snap_u,
                color_rgb: gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: pad_r,
                scale: 0.72 + snap * 0.12,
                pulse_t: snap_u,
                color_rgb: gold,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = hinge_l;
            f.vfx.beam_end_m = paddle_tip(hinge_l, -1.0, ang);
            f.vfx.beam_radius_m = 0.10;
            f.vfx.beam_color_rgb = flip_cyan;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = hinge_r;
            f.vfx.tether_end_m = paddle_tip(hinge_r, 1.0, ang);
            f.vfx.tether_color_rgb = flip_cyan;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.22, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.48, ease_out(snap_u));
            f.vfx.ring_color_rgb = flip_cyan;
            f.camera_shake_m = shake_pulse(snap_u, 0.065);

            if burst_hit(t, 0.10) || burst_hit(t, 0.60) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.28, 0.34, 0.0],
                    color_rgb: flip_cyan,
                    count: 20,
                    speed_mps: 6.2,
                    size_m: 0.13,
                });
            }

            let launch = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let side = if i % 2 == 0 { 0.66 } else { -0.66 };
                prop.pos_m = [
                    lerp(0.06, 1.56, launch) + (i as f32 * 0.06),
                    (t * PI).sin() * (0.92 + i as f32 * 0.08),
                    side * launch,
                ];
                prop.rot_euler_rad = [t * 10.0, i as f32 + t * 6.0, side * t * 9.0];
            }
            f.dummy.pos_m = [lerp(0.32, 1.62, launch), (t * PI).sin() * 1.18, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 1.5, -2.4 * launch];
            f.dummy.panicked = true;
        }
        _ => {
            let settle = ease_out(t);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: pad_l,
                scale: 0.62,
                pulse_t: 1.0 - t,
                color_rgb: gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: pad_r,
                scale: 0.62,
                pulse_t: 1.0 - t,
                color_rgb: gold,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = hinge_l;
            f.vfx.beam_end_m = paddle_tip(hinge_l, -1.0, -0.35);
            f.vfx.beam_radius_m = 0.09;
            f.vfx.beam_color_rgb = flip_cyan;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = hinge_r;
            f.vfx.tether_end_m = paddle_tip(hinge_r, 1.0, -0.35);
            f.vfx.tether_color_rgb = flip_cyan;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.55, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.60, settle);
            f.vfx.ring_color_rgb = gold;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let side = if i % 2 == 0 { 0.84 } else { -0.84 };
                prop.pos_m = [1.60, ((1.0 - t) * PI).sin().abs() * 0.36, side];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.4];
            }
            f.dummy.pos_m = [
                1.62 + settle * 0.32,
                ((1.0 - t) * PI).sin().abs() * 0.42,
                0.0,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 139. `BubbleElevatorBoots` — shimmering translucent vertical hydro-tube water-bubble column
/// ascending ferret (`y <= 0.94 m`), props, and dummy gracefully toward rooftop height!
fn eval_bubble_elevator_boots(f: &mut PreviewFrame, phase: usize, t: f32) {
    let aqua = GearKind::BubbleElevatorBoots.accent_rgb();
    let pearl = [0.80, 0.98, 1.0];
    let col_x = 0.06_f32;
    f.dummy.pos_m = [0.76, 0.0, 0.04];

    match phase {
        0 => {
            let charge = smoothstep(t);
            f.ferret_pos_m = [lerp(-0.56, col_x, charge), 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.25;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [col_x, 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.12, charge);
            f.vfx.ring_color_rgb = aqua;
            f.vfx.beam_visible = t > 0.35;
            f.vfx.beam_start_m = [col_x, 0.02, 0.0];
            f.vfx.beam_end_m = [
                col_x,
                lerp(0.18, 0.92, ((t - 0.35) / 0.65).clamp(0.0, 1.0)),
                0.0,
            ];
            f.vfx.beam_radius_m = 0.42;
            f.vfx.beam_color_rgb = aqua;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * lerp(1.0, 0.62, charge) + col_x * charge,
                    0.0,
                    base[2] * lerp(1.0, 0.62, charge),
                ];
            }
            f.dummy.pos_m = [lerp(1.12, 0.66, charge), 0.0, 0.04];
        }
        1 => {
            // Shimmering glassy water column smoothly elevating ferret (<= 0.94 m), props & dummy!
            let rise = smoothstep(t);
            let fy = (lerp(0.18, 0.94, rise) + (t * TAU * 2.0).sin() * 0.03).clamp(0.0, 0.96);
            f.ferret_pos_m = [col_x - 0.14, fy, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.25 + (t * TAU).sin() * 0.35;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.in_water = true;
            f.ferret_anim_input.vert_vel_mps = 5.5;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [col_x, 0.02, 0.0];
            f.vfx.beam_end_m = [col_x, 1.56, 0.0];
            f.vfx.beam_radius_m = 0.46;
            f.vfx.beam_color_rgb = aqua;

            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [col_x, lerp(0.45, 1.15, rise), 0.0];
            f.vfx.dome_radius_m = 0.68;
            f.vfx.dome_color_rgb = pearl;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [col_x, 0.08, 0.0];
            f.vfx.ring_radius_m = 1.14 + (t * 14.0).sin() * 0.08;
            f.vfx.ring_color_rgb = aqua;

            // 3 ascending iridescent bubble markers streaming steadily upward inside the tube!
            for i in 0..3 {
                let u = (t * 1.4 + i as f32 * 0.33).fract();
                let ang = u * TAU + i as f32 * 2.1;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [col_x + ang.cos() * 0.36, 0.14 + u * 1.38, ang.sin() * 0.36],
                    scale: 0.44 + (u * PI).sin() * 0.16,
                    pulse_t: u,
                    color_rgb: pearl,
                };
            }

            if burst_hit(t, 0.04) || burst_hit(t, 0.64) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [col_x, fy + 0.18, 0.0],
                    color_rgb: pearl,
                    count: 18,
                    speed_mps: 3.8,
                    size_m: 0.12,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = t * TAU * 0.8 + i as f32 * FRAC_PI_2;
                prop.pos_m = [
                    col_x + ang.cos() * 0.56,
                    lerp(0.16, 1.24, rise) + (t * 8.0 + i as f32).sin() * 0.10,
                    ang.sin() * 0.48,
                ];
                prop.rot_euler_rad = [t * 2.6, ang, -t * 2.2];
            }
            f.dummy.pos_m = [col_x + 0.58, lerp(0.12, 1.28, rise), 0.06];
            f.dummy.rot_euler_rad = [
                0.0,
                -FRAC_PI_2 + (t * TAU).sin() * 0.45,
                (t * 8.0).sin() * 0.25,
            ];
            f.dummy.panicked = true;
        }
        _ => {
            // Penthouse splash-down pop!
            let pop = ease_out(t);
            f.ferret_pos_m = [col_x - 0.14, lerp(0.94, 0.0, pop), 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.18;
            f.ferret_anim_input.on_floor = t > 0.82;
            f.ferret_anim_input.just_exited_water = t < 0.35;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [col_x, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.55, 2.04, pop);
            f.vfx.ring_color_rgb = aqua;
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [col_x, 1.10, 0.0],
                    color_rgb: pearl,
                    count: 24,
                    speed_mps: 5.4,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (0.65 + pop * 0.85),
                    (1.0 - pop) * 1.10,
                    base[2] * (0.65 + pop * 0.85),
                ];
                prop.rot_euler_rad = [t * 6.0, i as f32, -t * 5.2];
            }
            f.dummy.pos_m = [lerp(col_x + 0.58, 1.66, pop), (1.0 - pop) * 1.18, 0.06];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * pop];
            f.dummy.panicked = true;
        }
    }
}

// ---------------------------------------------------------------------------
// Hand Wearables (indices 140..150) — CRITICAL: keep `gear_attack_timer_secs = 0.0`
// ---------------------------------------------------------------------------

/// 140. `AnglerFishingRod` — ballistic cast of a red-white bobber hooking the target dummy,
/// followed by a taut fishing-line fury reel-in tumbling the catch straight to ferret's paws!
fn eval_angler_fishing_rod(f: &mut PreviewFrame, phase: usize, t: f32) {
    let bobber_red = GearKind::AnglerFishingRod.accent_rgb();
    let line_cream = [0.96, 0.94, 0.84];
    let water_cyan = [0.22, 0.88, 1.0];
    let rod_tip = [-0.76_f32, 0.62_f32, 0.0_f32];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            // Ballistic cast arc from rod tip straight onto the dummy!
            let cast = ease_out(t);
            let target = [1.18_f32, 0.56_f32, 0.0_f32];
            let p = lerp_vec3(rod_tip, target, cast);
            let bobber = [p[0], p[1] + (cast * PI).sin() * 0.66, p[2]];
            f.ferret_pitch_rad = lerp(-0.18, 0.14, cast);
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = bobber;
            f.vfx.projectile_radius_m = 0.14;
            f.vfx.projectile_color_rgb = bobber_red;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = rod_tip;
            f.vfx.tether_end_m = bobber;
            f.vfx.tether_color_rgb = line_cream;
            f.dummy.pos_m = [1.18, 0.0, 0.0];
            f.dummy.panicked = cast > 0.78;
        }
        1 => {
            // HOOKED! Taut fishing line vibrates as ferret braces & reels dummy struggling inward!
            let yank = smoothstep(t);
            let dx = lerp(1.18, 0.54, yank);
            let bobber = [dx - 0.12, 0.54 + (t * 22.0).sin() * 0.08, 0.0];
            f.ferret_pos_m = [-1.24 - (t * 14.0).sin().abs() * 0.06, 0.0, 0.0];
            f.ferret_pitch_rad = -0.22;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = bobber;
            f.vfx.projectile_radius_m = 0.15;
            f.vfx.projectile_color_rgb = bobber_red;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = rod_tip;
            f.vfx.tether_end_m = bobber;
            f.vfx.tether_color_rgb = line_cream;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [dx, 0.96, 0.0],
                scale: 0.72,
                pulse_t: (t * 5.0).fract(),
                color_rgb: bobber_red,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [dx, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.15, (t * 2.0).fract());
            f.vfx.ring_color_rgb = water_cyan;
            f.camera_shake_m = shake_pulse(t, 0.04);
            if burst_hit(t, 0.04) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.12, 0.56, 0.0],
                    color_rgb: water_cyan,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            f.dummy.pos_m = [
                dx,
                (t * TAU * 3.0).sin().abs() * 0.18,
                (t * 18.0).sin() * 0.08,
            ];
            f.dummy.lean_rad = 0.42;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((base[0] - dx + 0.25) / 0.65).clamp(0.0, 1.0);
                let side = if i % 2 == 0 { 0.48 } else { -0.48 };
                prop.pos_m = [base[0], (hit * PI).sin() * 0.46, base[2] + side * hit];
                prop.rot_euler_rad = [hit * 3.8, i as f32, side * hit * 3.4];
            }
        }
        _ => {
            // FURY REEL-IN! Catch tumbles right up to ferret's paws!
            let reel = ease_out(t);
            let dx = lerp(0.54, -0.34, reel);
            let bobber = [dx - 0.10, 0.48 + (t * PI).sin() * 0.45, 0.0];
            f.ferret_pos_m = [-1.24, (t * PI).sin() * 0.22, 0.0];
            f.ferret_anim_input.dook_timer_secs = 0.50;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = bobber;
            f.vfx.projectile_radius_m = 0.14;
            f.vfx.projectile_color_rgb = bobber_red;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = rod_tip;
            f.vfx.tether_end_m = bobber;
            f.vfx.tether_color_rgb = line_cream;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.34, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.56, reel);
            f.vfx.ring_color_rgb = water_cyan;
            if burst_hit(t, 0.55) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.34, 0.42, 0.0],
                    color_rgb: bobber_red,
                    count: 20,
                    speed_mps: 5.0,
                    size_m: 0.13,
                });
            }
            f.dummy.pos_m = [dx, (t * PI).sin() * 0.72, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, reel * 1.52];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.62 } else { -0.62 };
                prop.pos_m = [base[0] - 0.24 * reel, 0.0, base[2] + side];
                prop.rot_euler_rad = [1.3, i as f32, side * 1.2];
            }
        }
    }
}

/// 141. `WreckingBallCrane` — overhead crane gantry mast & taut steel cable swinging a heavy
/// steel wrecking ball in a wide harmonic demolition pendulum across the studio!
fn eval_wrecking_ball_crane(f: &mut PreviewFrame, phase: usize, t: f32) {
    let crane_gold = GearKind::WreckingBallCrane.accent_rgb();
    let steel_dark = [0.22, 0.24, 0.28];
    let pivot = [0.16_f32, 1.62_f32, -0.04_f32];
    let cable_len = 1.18_f32;
    f.ferret_pos_m = [-1.28, 0.0, 0.24];
    f.ferret_yaw_rad = FRAC_PI_2 - 0.22;
    f.gear_attack_timer_secs = 0.0;

    let ball_at = |ang: f32| -> [f32; 3] {
        [
            pivot[0] + ang.sin() * cable_len,
            pivot[1] - ang.cos() * cable_len,
            pivot[2],
        ]
    };

    match phase {
        0 => {
            let raise = smoothstep(t);
            let ang = lerp(-0.10, -0.96, raise);
            let ball = ball_at(ang);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [pivot[0], 0.0, -0.58],
                scale: lerp(0.35, 1.45, raise),
                pulse_t: 0.2,
                color_rgb: crane_gold,
            };
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = pivot;
            f.vfx.tether_end_m = ball;
            f.vfx.tether_color_rgb = steel_dark;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = ball;
            f.vfx.projectile_radius_m = 0.28;
            f.vfx.projectile_color_rgb = steel_dark;
            f.dummy.pos_m = [1.06, 0.0, 0.0];
        }
        1 => {
            // Wide harmonic demolition pendulum swinging full-arc left -> right -> left!
            let ang = -0.98 * (t * PI * 1.5).cos();
            let ball = ball_at(ang);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [pivot[0], 0.0, -0.58],
                scale: 1.45,
                pulse_t: (t * 4.0).fract(),
                color_rgb: crane_gold,
            };
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = pivot;
            f.vfx.tether_end_m = ball;
            f.vfx.tether_color_rgb = steel_dark;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = ball;
            f.vfx.projectile_radius_m = 0.30;
            f.vfx.projectile_color_rgb = steel_dark;

            let hit = ((t - 0.24) / 0.56).clamp(0.0, 1.0);
            f.vfx.ring_visible = hit > 0.0;
            f.vfx.ring_center_m = [0.68, 0.26, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.75, ease_out(hit));
            f.vfx.ring_color_rgb = crane_gold;
            f.camera_shake_m = shake_pulse(((t - 0.28).max(0.0) / 0.45).clamp(0.0, 1.0), 0.095);

            if burst_hit(t, 0.32) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.68, 0.50, 0.0],
                    color_rgb: crane_gold,
                    count: 24,
                    speed_mps: 6.4,
                    size_m: 0.14,
                });
            }

            let out = ease_out(hit);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] + out * (if base[0] >= 0.0 { 0.85 } else { 0.45 }),
                    (hit * PI).sin() * 1.18,
                    base[2] * (1.0 + out * 0.65),
                ];
                prop.rot_euler_rad = [hit * 9.0, i as f32 + hit * 5.0, -hit * 8.4];
            }
            f.dummy.pos_m = [1.06 + out * 0.78, (hit * PI).sin() * 1.24, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.5 * out];
            f.dummy.panicked = hit > 0.0;
        }
        _ => {
            let damp = 1.0 - smoothstep(t);
            let ang = 0.85 * damp * (t * TAU).cos();
            let ball = ball_at(ang);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [pivot[0], 0.0, -0.58],
                scale: 1.38,
                pulse_t: 0.1,
                color_rgb: crane_gold,
            };
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = pivot;
            f.vfx.tether_end_m = ball;
            f.vfx.tether_color_rgb = steel_dark;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = ball;
            f.vfx.projectile_radius_m = 0.28;
            f.vfx.projectile_color_rgb = steel_dark;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] + 0.72, 0.0, base[2] * 1.65];
                prop.rot_euler_rad = [1.5, i as f32, -1.3];
            }
            f.dummy.pos_m = [1.84, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 142. `CometYoYo` — neon sleeping comet yo-yo spinning at the end of a luminous magenta string,
/// strafe-sweeping the stage before violently snapping back with hooked clutter!
fn eval_comet_yoyo(f: &mut PreviewFrame, phase: usize, t: f32) {
    let mint_cyan = GearKind::CometYoYo.accent_rgb();
    let neon_mag = [0.98, 0.20, 0.84];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.20, 0.0, 0.0];
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            let throw = ease_out(t);
            let paw = [-0.88_f32, 0.36_f32, 0.0_f32];
            let yoyo = [lerp(-0.78, 0.86, throw), 0.24, 0.0];
            f.ferret_pos_m = [-1.18, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = paw;
            f.vfx.beam_end_m = yoyo;
            f.vfx.beam_radius_m = 0.032;
            f.vfx.beam_color_rgb = neon_mag;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: yoyo,
                scale: 0.82,
                pulse_t: throw,
                color_rgb: mint_cyan,
            };
        }
        1 => {
            // Sleeper sweep: ferret strafes lively in Z sweeping the hyper-spinning comet yo-yo!
            let strafe = (t * TAU * 1.5).sin();
            let fz = strafe * 0.44;
            let paw = [-0.88_f32, 0.36_f32, fz];
            let yoyo = [0.88, 0.22, strafe * 0.78];

            f.ferret_pos_m = [-1.18, (t * TAU * 3.0).sin().abs() * 0.08, fz];
            f.ferret_yaw_rad = FRAC_PI_2 - strafe * 0.32;
            f.ferret_anim_input.horiz_speed_mps = 11.0;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = paw;
            f.vfx.beam_end_m = yoyo;
            f.vfx.beam_radius_m = 0.036;
            f.vfx.beam_color_rgb = neon_mag;

            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: yoyo,
                scale: 0.92 + (t * 24.0).sin() * 0.08,
                pulse_t: (t * 8.0).fract(),
                color_rgb: mint_cyan,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [yoyo[0], 0.14, yoyo[2]];
            f.vfx.ring_radius_m = 0.48 + (t * 18.0).sin().abs() * 0.18;
            f.vfx.ring_color_rgb = mint_cyan;

            if burst_hit(t, 0.25) || burst_hit(t, 0.72) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: yoyo,
                    color_rgb: mint_cyan,
                    count: 16,
                    speed_mps: 4.8,
                    size_m: 0.11,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let swirl = ((t - i as f32 * 0.12) / 0.55).clamp(0.0, 1.0);
                prop.pos_m = [
                    base[0],
                    (swirl * PI).sin() * 0.52,
                    lerp(base[2], yoyo[2] * 0.75, swirl * 0.65),
                ];
                prop.rot_euler_rad = [swirl * 6.5, i as f32 + t * 8.0, -swirl * 5.8];
            }
            f.dummy.pos_m = [1.20, (t * TAU * 2.0).sin().abs() * 0.24, strafe * 0.28];
            f.dummy.lean_rad = -strafe * 0.45;
            f.dummy.panicked = true;
        }
        _ => {
            // SNAP-BACK!! Yo-yo zips violently back to paw dragging hooked props tumbling home!
            let snap = ease_out(t);
            let paw = [-0.88_f32, 0.36_f32, 0.0_f32];
            let yoyo = [lerp(0.88, -0.74, snap), 0.28 + (t * PI).sin() * 0.22, 0.0];
            f.ferret_pos_m = [-1.18, (t * PI).sin() * 0.18, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.beam_visible = snap < 0.90;
            f.vfx.beam_start_m = paw;
            f.vfx.beam_end_m = yoyo;
            f.vfx.beam_radius_m = 0.032;
            f.vfx.beam_color_rgb = neon_mag;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: yoyo,
                scale: 0.84,
                pulse_t: 1.0 - t,
                color_rgb: mint_cyan,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.30, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.65, snap);
            f.vfx.ring_color_rgb = neon_mag;
            f.camera_shake_m = shake_pulse(t, 0.06);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.40, 0.34, 0.0],
                    color_rgb: neon_mag,
                    count: 20,
                    speed_mps: 5.5,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    lerp(base[0], -0.25 + i as f32 * 0.22, snap),
                    (t * PI).sin() * 0.88,
                    base[2] * (1.0 - snap * 0.55),
                ];
                prop.rot_euler_rad = [t * 9.0, i as f32, t * 8.2];
            }
            f.dummy.pos_m = [lerp(1.20, 0.18, snap), (t * PI).sin() * 0.92, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, snap * 1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 143. `AlpineCheeseWheel` — giant golden 1.8 m Swiss cheese wheel barrelling across the studio
/// lane while the target dummy dives head-over-heels chasing it in a Cooper's Hill pileup!
fn eval_alpine_cheese_wheel(f: &mut PreviewFrame, phase: usize, t: f32) {
    let cheese_gold = GearKind::AlpineCheeseWheel.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.30, 0.0, -0.20];
    f.ferret_yaw_rad = FRAC_PI_2 - 0.12;
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            let shove = smoothstep(t);
            let wx = lerp(-0.88, -0.46, shove);
            f.ferret_pos_m = [lerp(-1.36, -1.24, shove), 0.0, -0.18];
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [wx, 0.34, 0.0];
            f.vfx.projectile_radius_m = 0.32;
            f.vfx.projectile_color_rgb = cheese_gold;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [wx, 0.34, 0.0],
                scale: 1.08,
                pulse_t: shove,
                color_rgb: cheese_gold,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [wx, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 0.85, shove);
            f.vfx.ring_color_rgb = cheese_gold;
            f.dummy.pos_m = [-0.04, 0.0, 0.44];
            f.dummy.rot_euler_rad = [0.0, FRAC_PI_2, 0.0];
        }
        1 => {
            // Giant cheese wheel barrels right while dummy DIVES head-over-heels chasing it!
            let roll = smoothstep(t);
            let wx = lerp(-0.46, 1.32, roll);
            let wy = 0.34 + (t * PI * 4.0).sin().abs() * 0.12;
            f.ferret_pos_m = [-1.30, (t * TAU * 2.0).sin().abs() * 0.14, -0.20];
            f.ferret_anim_input.dook_timer_secs = 0.45;

            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [wx, wy, 0.0];
            f.vfx.projectile_radius_m = 0.33;
            f.vfx.projectile_color_rgb = cheese_gold;

            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [wx, wy, 0.0],
                scale: 1.12,
                pulse_t: (t * 6.0).fract(),
                color_rgb: cheese_gold,
            };

            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [wx - 0.18, wy, 0.0];
            f.vfx.cone_dir = [-1.0, 0.10, 0.0];
            f.vfx.cone_length_m = 1.05;
            f.vfx.cone_radius_m = 0.38;
            f.vfx.cone_color_rgb = cheese_gold;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [wx, 0.08, 0.0];
            f.vfx.ring_radius_m = 0.65 + (t * 14.0).sin().abs() * 0.16;
            f.vfx.ring_color_rgb = cheese_gold;

            if burst_hit(t, 0.38) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [wx, 0.36, 0.0],
                    color_rgb: cheese_gold,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }

            // Cooper's Hill head-over-heels diving chase!
            let dive_x = lerp(-0.18, 0.88, roll);
            f.dummy.pos_m = [
                dive_x,
                (t * PI * 2.0).sin().abs() * 0.56,
                lerp(0.42, 0.06, roll),
            ];
            f.dummy.rot_euler_rad = [0.0, FRAC_PI_2, -1.25 - t * TAU];
            f.dummy.panicked = true;

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((wx - base[0] + 0.35) / 0.65).clamp(0.0, 1.0);
                let side = if i % 2 == 0 { 0.64 } else { -0.64 };
                prop.pos_m = [
                    base[0] + ease_out(hit) * 0.38,
                    (hit * PI).sin() * 0.86,
                    base[2] + side * ease_out(hit),
                ];
                prop.rot_euler_rad = [hit * 7.5, i as f32, side * hit * 6.8];
            }
        }
        _ => {
            // Cooper's Hill pileup crash at far right!
            let crash = ease_out(t);
            let wx = 1.32 + crash * 0.36;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [wx, 0.34 + ((1.0 - t) * PI).sin().abs() * 0.24, 0.0];
            f.vfx.projectile_radius_m = 0.32;
            f.vfx.projectile_color_rgb = cheese_gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.46, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.92, crash);
            f.vfx.ring_color_rgb = cheese_gold;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.42, 0.42, 0.0],
                    color_rgb: cheese_gold,
                    count: 22,
                    speed_mps: 5.6,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.78 } else { -0.78 };
                prop.pos_m = [base[0] + 0.44, (1.0 - crash) * 0.24, base[2] + side];
                prop.rot_euler_rad = [1.5, i as f32, side * 1.4];
            }
            f.dummy.pos_m = [lerp(0.88, 1.62, crash), (t * PI).sin() * 0.65, 0.12];
            f.dummy.rot_euler_rad = [0.0, FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 144. `BoxingGloveTrap` — disguised red proximity ambush box firing a giant red leather boxing
/// glove straight forward on a silver accordion spring for a POW! haymaker!
fn eval_boxing_glove_trap(f: &mut PreviewFrame, phase: usize, t: f32) {
    let glove_red = GearKind::BoxingGloveTrap.accent_rgb();
    let spring_silver = [0.88, 0.92, 0.96];
    let trap_base = [-0.14_f32, 0.04_f32, 0.0_f32];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2 - 0.16;
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            let sneak = smoothstep(t);
            f.ferret_pos_m = [lerp(-0.34, -1.24, sneak), 0.0, lerp(0.0, 0.24, sneak)];
            f.ferret_anim_input.is_crouching = true;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: trap_base,
                scale: 0.85,
                pulse_t: (t * 3.0).fract(),
                color_rgb: glove_red,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [trap_base[0], 0.08, 0.0];
            f.vfx.ring_radius_m = 0.62;
            f.vfx.ring_color_rgb = glove_red;
            // Curious dummy strolls right into the proximity ambush zone!
            f.dummy.pos_m = [
                lerp(1.26, 0.56, sneak),
                (t * PI * 4.0).sin().abs() * 0.08,
                0.0,
            ];
        }
        1 => {
            // POW!! Accordion spring rockets the giant red boxing glove straight into the dummy!
            let punch = ease_out((t * 1.75).min(1.0));
            let glove_x = lerp(-0.04, 1.02, punch);
            let glove_pos = [glove_x, 0.50, 0.0];
            f.ferret_pos_m = [-1.24, (t * PI * 2.0).sin().abs() * 0.18, 0.24];
            f.ferret_anim_input.dook_timer_secs = 0.48;

            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: trap_base,
                scale: 0.88,
                pulse_t: punch,
                color_rgb: glove_red,
            };
            // Telescoping accordion arm + giant red boxing glove!
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.14, 0.44, 0.0];
            f.vfx.beam_end_m = glove_pos;
            f.vfx.beam_radius_m = 0.068;
            f.vfx.beam_color_rgb = glove_red;

            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-0.14, 0.52, 0.08];
            f.vfx.tether_end_m = [glove_x - 0.14, 0.52, 0.08];
            f.vfx.tether_color_rgb = spring_silver;

            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = glove_pos;
            f.vfx.projectile_radius_m = 0.26;
            f.vfx.projectile_color_rgb = glove_red;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.76, 0.46, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.56, ease_out(((t - 0.18) / 0.82).clamp(0.0, 1.0)));
            f.vfx.ring_color_rgb = glove_red;
            f.camera_shake_m = shake_pulse(((t - 0.18).max(0.0) / 0.82).clamp(0.0, 1.0), 0.095);

            if burst_hit(t, 0.22) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.82, 0.54, 0.0],
                    color_rgb: glove_red,
                    count: 24,
                    speed_mps: 6.4,
                    size_m: 0.14,
                });
            }

            let ko = ((t - 0.22) / 0.78).clamp(0.0, 1.0);
            let ko_out = ease_out(ko);
            f.dummy.pos_m = [0.56 + ko_out * 1.18, (ko * PI).sin() * 1.16, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.6 * ko_out];
            f.dummy.panicked = true;

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.54 } else { -0.54 };
                prop.pos_m = [
                    base[0] + ko_out * 0.48,
                    (ko * PI).sin() * 0.88,
                    base[2] + side * ko_out,
                ];
                prop.rot_euler_rad = [ko * 7.8, i as f32, side * ko * 7.2];
            }
        }
        _ => {
            // Accordion boings back into the box while knocked-out dummy lands far right!
            let recoil = smoothstep(t);
            let glove_x = lerp(1.02, -0.04, recoil);
            f.ferret_pos_m = [-1.24, 0.0, 0.24];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: trap_base,
                scale: 0.82,
                pulse_t: 1.0 - t,
                color_rgb: glove_red,
            };
            f.vfx.beam_visible = recoil < 0.85;
            f.vfx.beam_start_m = [-0.14, 0.44, 0.0];
            f.vfx.beam_end_m = [glove_x, 0.48, 0.0];
            f.vfx.beam_radius_m = 0.052;
            f.vfx.beam_color_rgb = glove_red;
            f.vfx.projectile_visible = recoil < 0.90;
            f.vfx.projectile_pos_m = [glove_x, 0.48, 0.0];
            f.vfx.projectile_radius_m = 0.24;
            f.vfx.projectile_color_rgb = glove_red;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.62 } else { -0.62 };
                prop.pos_m = [base[0] + 0.54, 0.0, base[2] + side];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.2];
            }
            f.dummy.pos_m = [1.74 + recoil * 0.14, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 145. `MaestroBaton` — levitating all 4 props & dummy into an undulating musical-staff sine
/// wave before a thunderous fortissimo crescendo slam!
fn eval_maestro_baton(f: &mut PreviewFrame, phase: usize, t: f32) {
    let baton_gold = GearKind::MaestroBaton.accent_rgb();
    let note_pink = [0.98, 0.34, 0.86];
    let staff_xs = [-0.30_f32, 0.10_f32, 0.50_f32, 0.90_f32];
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            let lift = smoothstep(t);
            f.ferret_yaw_rad = FRAC_PI_2 + (t * PI).sin() * 0.24;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.46, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.45, 1.56, lift);
            f.vfx.ring_color_rgb = baton_gold;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-0.82, 0.42, 0.0];
            f.vfx.tether_end_m = [-0.46, 0.68 + (t * TAU).sin() * 0.16, 0.0];
            f.vfx.tether_color_rgb = baton_gold;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let target = [staff_xs[i], 0.68, 0.0];
                prop.pos_m = lerp_vec3(RADIAL_PROP_REST[i], target, lift);
            }
            f.dummy.pos_m = [lerp(1.18, 1.28, lift), lerp(0.0, 0.68, lift), 0.0];
        }
        1 => {
            // Musical-staff traveling sine wave!
            let conduct = (t * TAU * 2.0).sin();
            f.ferret_pos_m = [-1.18, conduct.abs() * 0.10, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 + conduct * 0.34;
            f.ferret_roll_rad = conduct * 0.16;

            // Golden musical staff beam threading cleanly across the floating orchestra!
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.46, 0.72 + conduct * 0.18, 0.0];
            f.vfx.beam_end_m = [1.34, 0.72 - conduct * 0.18, 0.0];
            f.vfx.beam_radius_m = 0.044;
            f.vfx.beam_color_rgb = note_pink;

            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-0.82, 0.44, 0.0];
            f.vfx.tether_end_m = [-0.46, 0.72 + conduct * 0.18, 0.0];
            f.vfx.tether_color_rgb = baton_gold;

            // 3 sparkling musical notes bobbing along the top harmonic line!
            for n in 0..3 {
                let nx = -0.10 + n as f32 * 0.56;
                let ny = 1.24 + (t * TAU * 2.0 - n as f32 * 1.2).sin() * 0.16;
                f.vfx.sticky_nodes[n] = PreviewStickyPose {
                    visible: true,
                    pos_m: [nx, ny, -0.18],
                    scale: 0.48,
                    pulse_t: ((t * 4.0) + n as f32 * 0.33).fract(),
                    color_rgb: if n == 1 { note_pink } else { baton_gold },
                };
            }

            if burst_hit(t, 0.36) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.46, 0.92, 0.0],
                    color_rgb: baton_gold,
                    count: 16,
                    speed_mps: 3.6,
                    size_m: 0.11,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let wave_y = 0.74 + (t * TAU * 2.0 - i as f32 * 1.1).sin() * 0.36;
                prop.pos_m = [staff_xs[i], wave_y, (t * TAU + i as f32).cos() * 0.14];
                prop.rot_euler_rad = [
                    t * 2.2,
                    i as f32 + t * 3.0,
                    (t * TAU - i as f32).sin() * 0.45,
                ];
            }
            let dummy_y = 0.74 + (t * TAU * 2.0 - 4.4).sin() * 0.36;
            f.dummy.pos_m = [1.28, dummy_y, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, (t * TAU * 2.0).cos() * 0.28];
            f.dummy.panicked = true;
        }
        _ => {
            // FORTISSIMO CRESCENDO SLAM!! All 5 floating targets slam straight together!
            let slam = ease_out(t);
            let focus = [0.62_f32, 0.16_f32, 0.0_f32];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = 0.24 * (1.0 - slam);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [focus[0], 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 2.08, slam);
            f.vfx.ring_color_rgb = baton_gold;
            f.camera_shake_m = shake_pulse(t, 0.095);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: focus,
                    color_rgb: baton_gold,
                    count: 26,
                    speed_mps: 6.2,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let side = if i % 2 == 0 { 0.52 } else { -0.52 };
                prop.pos_m = [
                    lerp(staff_xs[i], focus[0] + (i as f32 - 1.5) * 0.28, slam),
                    (1.0 - slam) * 0.68 + (t * PI).sin() * 0.32,
                    side * slam,
                ];
                prop.rot_euler_rad = [t * 8.5, i as f32, side * t * 7.8];
            }
            f.dummy.pos_m = [lerp(1.28, 1.02, slam), (1.0 - slam) * 0.68, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * slam];
            f.dummy.panicked = true;
        }
    }
}

/// 146. `PartyDroneRemote` — autonomous hovering quad-rotor party drone (`UfoSaucer`) orbiting
/// ferret's shoulder before darting overhead to spotlight-flash and confetti-pop targets!
fn eval_party_drone_remote(f: &mut PreviewFrame, phase: usize, t: f32) {
    let drone_cyan = GearKind::PartyDroneRemote.accent_rgb();
    let party_gold = [1.0, 0.84, 0.22];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-0.94, 0.0, 0.12];
    f.ferret_yaw_rad = FRAC_PI_2 - 0.12;
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            let launch = smoothstep(t);
            let drone = [
                lerp(-0.84, -0.58, launch),
                lerp(0.54, 1.18, launch),
                lerp(0.10, -0.06, launch),
            ];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: drone,
                scale: lerp(0.45, 0.92, launch),
                pulse_t: (t * 6.0).fract(),
                color_rgb: drone_cyan,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [drone[0], 0.08, drone[2]];
            f.vfx.ring_radius_m = lerp(0.24, 0.82, launch);
            f.vfx.ring_color_rgb = drone_cyan;
            f.dummy.pos_m = [1.14, 0.0, 0.04];
        }
        1 => {
            // Drone darts smoothly out to spotlight & confetti-flash the dummy & props!
            let dart = smoothstep((t * 1.45).min(1.0));
            let dx = lerp(-0.58, 1.04, dart) + (t * TAU * 2.0).sin() * 0.14;
            let dy = 1.26 + (t * TAU * 3.0).cos() * 0.06;
            let dz = (t * TAU).sin() * 0.22;
            let drone = [dx, dy, dz];

            f.ferret_pos_m = [-0.94, (t * TAU * 2.0).sin().abs() * 0.08, 0.12];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: drone,
                scale: 0.96,
                pulse_t: (t * 8.0).fract(),
                color_rgb: drone_cyan,
            };

            // Downward disco spotlight cone beaming straight from drone onto target!
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [dx, dy - 0.08, dz];
            f.vfx.cone_dir = [0.06, -0.99, 0.0];
            f.vfx.cone_length_m = 1.24;
            f.vfx.cone_radius_m = 0.56;
            f.vfx.cone_color_rgb = party_gold;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [dx, 0.08, dz];
            f.vfx.ring_radius_m = 0.72 + (t * 18.0).sin().abs() * 0.24;
            f.vfx.ring_color_rgb = drone_cyan;

            if burst_hit(t, 0.36) || burst_hit(t, 0.72) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [dx, dy - 0.18, dz],
                    color_rgb: party_gold,
                    count: 20,
                    speed_mps: 5.0,
                    size_m: 0.12,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hop = ((t * 2.5 + i as f32 * 0.22) * PI).sin().abs();
                prop.pos_m = [base[0], hop * 0.54, base[2]];
                prop.rot_euler_rad = [hop * 0.6, i as f32 + t * 5.0, -hop * 0.5];
            }
            f.dummy.pos_m = [1.14, (t * TAU * 3.0).sin().abs() * 0.42, 0.04];
            f.dummy.rot_euler_rad = [
                0.0,
                -FRAC_PI_2 + (t * TAU * 2.0).sin() * 0.65,
                (t * 14.0).sin() * 0.28,
            ];
            f.dummy.panicked = true;
        }
        _ => {
            // Confetti pop finale as drone zips back to ferret's shoulder!
            let ret = smoothstep(t);
            let drone = [lerp(1.04, -0.68, ret), 1.22, lerp(0.0, 0.08, ret)];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: drone,
                scale: 0.90,
                pulse_t: 1.0 - t,
                color_rgb: drone_cyan,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.14, 0.14, 0.04];
            f.vfx.ring_radius_m = lerp(0.38, 1.88, ease_out(t));
            f.vfx.ring_color_rgb = party_gold;
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.14, 0.86, 0.04],
                    color_rgb: party_gold,
                    count: 24,
                    speed_mps: 5.8,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 0.58 } else { -0.58 };
                prop.pos_m = [
                    base[0] + ret * 0.42,
                    (t * PI).sin() * 0.78,
                    base[2] + side * ret,
                ];
                prop.rot_euler_rad = [t * 7.0, i as f32, side * t * 6.5];
            }
            f.dummy.pos_m = [1.14 + ret * 0.64, (t * PI).sin() * 0.92, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * ret];
            f.dummy.panicked = true;
        }
    }
}

/// 147. `CartoonPaintRoller` — painting an 8 m glowing magenta bounce-paint road strip that turns
/// stepping props & dummy into hyper-springy rubber balls and boosts the ferret skyward!
fn eval_cartoon_paint_roller(f: &mut PreviewFrame, phase: usize, t: f32) {
    let paint_mag = GearKind::CartoonPaintRoller.accent_rgb();
    let strip_start = [-0.82_f32, 0.05_f32, 0.0_f32];
    let strip_end = [1.26_f32, 0.05_f32, 0.0_f32];
    let pad_xs = [-0.52_f32, 0.24_f32, 1.00_f32];
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            // Ferret sprints across painting the vivid glowing magenta bounce-paint strip!
            let roll = smoothstep(t);
            let cur_x = lerp(strip_start[0], strip_end[0], roll);
            f.ferret_pos_m = [cur_x - 0.16, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.horiz_speed_mps = 14.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.beam_visible = roll > 0.06;
            f.vfx.beam_start_m = strip_start;
            f.vfx.beam_end_m = [cur_x, 0.05, 0.0];
            f.vfx.beam_radius_m = 0.20;
            f.vfx.beam_color_rgb = paint_mag;
            for i in 0..3 {
                if cur_x >= pad_xs[i] {
                    f.vfx.sticky_nodes[i] = PreviewStickyPose {
                        visible: true,
                        pos_m: [pad_xs[i], 0.0, 0.0],
                        scale: 0.72,
                        pulse_t: 0.15,
                        color_rgb: paint_mag,
                    };
                }
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                prop.pos_m = [
                    -0.46 + i as f32 * 0.44,
                    0.0,
                    if i % 2 == 0 { 0.34 } else { -0.34 },
                ];
            }
            f.dummy.pos_m = [1.08, 0.0, 0.04];
        }
        1 => {
            // BOING-BOING! Rubberized bounce-paint strip launches props & dummy like rubber balls!
            let b_u = (t * 2.5).fract();
            let fy = (b_u * PI).sin() * 0.68;
            f.ferret_pos_m = [lerp(-0.96, -0.58, t), fy, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.on_floor = fy < 0.08;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = strip_start;
            f.vfx.beam_end_m = strip_end;
            f.vfx.beam_radius_m = 0.22;
            f.vfx.beam_color_rgb = paint_mag;

            for i in 0..3 {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [pad_xs[i], 0.0, 0.0],
                    scale: 0.76,
                    pulse_t: ((t * 3.0) + i as f32 * 0.33).fract(),
                    color_rgb: paint_mag,
                };
            }

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.42, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.54, ease_out(b_u));
            f.vfx.ring_color_rgb = paint_mag;

            if burst_hit(t, 0.04) || burst_hit(t, 0.44) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.42, 0.22, 0.0],
                    color_rgb: paint_mag,
                    count: 18,
                    speed_mps: 5.0,
                    size_m: 0.12,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let pu = ((t * 2.5) + i as f32 * 0.22).fract();
                let x_slot = -0.34 + i as f32 * 0.42;
                let z_slot = if i % 2 == 0 { 0.26 } else { -0.26 };
                prop.pos_m = [x_slot, (pu * PI).sin() * 1.10, z_slot];
                prop.rot_euler_rad = [t * 8.0, i as f32, -t * 7.2];
            }
            let du = (t * 2.5 + 0.15).fract();
            f.dummy.pos_m = [1.08, (du * PI).sin() * 1.24, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, (du * PI).sin() * -0.65];
            f.dummy.panicked = true;
        }
        _ => {
            // Turbo rubber boost leap across the painted strip (y <= 0.88 m <= 1.00 m)!
            let leap = ease_out(t);
            f.ferret_pos_m = [lerp(-0.58, 1.18, leap), (t * PI).sin() * 0.88, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.on_floor = t > 0.88;
            f.ferret_anim_input.air_flipped = t > 0.20 && t < 0.78;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = strip_start;
            f.vfx.beam_end_m = strip_end;
            f.vfx.beam_radius_m = 0.20;
            f.vfx.beam_color_rgb = paint_mag;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.95, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.90, leap);
            f.vfx.ring_color_rgb = paint_mag;
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.20, 0.30, 0.0],
                    color_rgb: paint_mag,
                    count: 22,
                    speed_mps: 5.8,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let side = if i % 2 == 0 { 0.82 } else { -0.82 };
                prop.pos_m = [0.10 + i as f32 * 0.36, (t * PI).sin() * 0.92, side * leap];
                prop.rot_euler_rad = [t * 7.5, i as f32, side * t * 6.5];
            }
            f.dummy.pos_m = [1.08 + leap * 0.72, (t * PI).sin() * 1.15, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.2 * leap];
            f.dummy.panicked = true;
        }
    }
}

/// 148. `TitanSlingshot` — grounded twin-post wooden Y-slingshot drawing a live prop back in
/// stretched crimson elastic bands before TWANG-launching it across the studio into the dummy!
fn eval_titan_slingshot(f: &mut PreviewFrame, phase: usize, t: f32) {
    let wood_tan = GearKind::TitanSlingshot.accent_rgb();
    let elastic_red = [0.98, 0.16, 0.18];
    let prong_l = [-0.36_f32, 0.70_f32, -0.38_f32];
    let prong_r = [-0.36_f32, 0.70_f32, 0.38_f32];
    f.dummy.pos_m = [1.24, 0.0, 0.0];
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            // Anchor twin Y-slingshot fork posts and magnetically seat Prop 0 into the pouch!
            let setup = smoothstep(t);
            let pouch = [-0.36_f32, 0.62_f32, 0.0_f32];
            f.ferret_pos_m = [lerp(-0.96, -0.78, setup), 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [prong_l[0], 0.0, prong_l[2]],
                scale: lerp(0.30, 1.05, setup),
                pulse_t: 0.15,
                color_rgb: wood_tan,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: [prong_r[0], 0.0, prong_r[2]],
                scale: lerp(0.30, 1.05, setup),
                pulse_t: 0.15,
                color_rgb: wood_tan,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = prong_l;
            f.vfx.beam_end_m = pouch;
            f.vfx.beam_radius_m = 0.042;
            f.vfx.beam_color_rgb = elastic_red;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = prong_r;
            f.vfx.tether_end_m = pouch;
            f.vfx.tether_color_rgb = elastic_red;
            f.props[0].pos_m = lerp_vec3(RADIAL_PROP_REST[0], pouch, setup);
        }
        1 => {
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [prong_l[0], 0.0, prong_l[2]],
                scale: 1.05,
                pulse_t: (t * 4.0).fract(),
                color_rgb: wood_tan,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: [prong_r[0], 0.0, prong_r[2]],
                scale: 1.05,
                pulse_t: (t * 4.0).fract(),
                color_rgb: wood_tan,
            };

            if t < 0.56 {
                // TENSE DRAW-BACK! Active cleanly across showcase frame t = 1.55 s (phase_t ~ 0.38)!
                let draw = smoothstep(t / 0.56);
                let vib = (t * 64.0).sin() * 0.025 * draw;
                let pouch = [lerp(-0.36, -1.12, draw), 0.60 + vib, 0.0];
                f.ferret_pos_m = [pouch[0] - 0.24, 0.0, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2;
                f.ferret_pitch_rad = -0.22 * draw;
                f.vfx.beam_visible = true;
                f.vfx.beam_start_m = prong_l;
                f.vfx.beam_end_m = pouch;
                f.vfx.beam_radius_m = 0.048;
                f.vfx.beam_color_rgb = elastic_red;
                f.vfx.tether_visible = true;
                f.vfx.tether_start_m = prong_r;
                f.vfx.tether_end_m = pouch;
                f.vfx.tether_color_rgb = elastic_red;
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [pouch[0], 0.10, 0.0];
                f.vfx.ring_radius_m = lerp(0.95, 0.34, draw);
                f.vfx.ring_color_rgb = elastic_red;
                f.props[0].pos_m = pouch;
                f.props[0].rot_euler_rad = [vib * 8.0, 0.0, vib * 6.0];
                f.dummy.panicked = draw > 0.45;
                f.dummy.lean_rad = -0.24 * draw;
            } else {
                // TWANG!! Prop 0 rockets out of the Y-slingshot straight into the dummy!
                let fly = ((t - 0.56) / 0.44).clamp(0.0, 1.0);
                let band_x = lerp(-1.12, -0.32, ease_out((fly * 3.0).min(1.0)));
                let pouch_snap = [band_x, 0.68, 0.0];
                f.ferret_pos_m = [-1.18, (fly * PI).sin() * 0.22, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2;
                f.vfx.beam_visible = true;
                f.vfx.beam_start_m = prong_l;
                f.vfx.beam_end_m = pouch_snap;
                f.vfx.beam_radius_m = 0.036;
                f.vfx.beam_color_rgb = elastic_red;
                f.vfx.tether_visible = true;
                f.vfx.tether_start_m = prong_r;
                f.vfx.tether_end_m = pouch_snap;
                f.vfx.tether_color_rgb = elastic_red;

                let shot_x = lerp(-0.36, 1.38, ease_out(fly));
                let shot_y = 0.62 + (fly * PI).sin() * 0.62;
                f.props[0].pos_m = [shot_x, shot_y, 0.0];
                f.props[0].rot_euler_rad = [fly * 12.0, fly * 8.0, -fly * 11.0];

                f.vfx.cone_visible = fly < 0.72;
                f.vfx.cone_origin_m = [-0.30, 0.64, 0.0];
                f.vfx.cone_dir = [0.95, 0.30, 0.0];
                f.vfx.cone_length_m = 1.45;
                f.vfx.cone_radius_m = 0.38;
                f.vfx.cone_color_rgb = elastic_red;
                f.camera_shake_m = shake_pulse(fly, 0.075);

                if burst_hit(t, 0.58) {
                    f.vfx.burst_trigger = Some(PreviewBurst {
                        pos_m: [-0.30, 0.66, 0.0],
                        color_rgb: wood_tan,
                        count: 20,
                        speed_mps: 5.8,
                        size_m: 0.13,
                    });
                }

                let d_hit = ((fly - 0.55) / 0.45).clamp(0.0, 1.0);
                f.dummy.pos_m = [
                    1.24 + ease_out(d_hit) * 0.58,
                    (d_hit * PI).sin() * 0.92,
                    0.0,
                ];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -2.0 * d_hit];
                f.dummy.panicked = true;
            }
        }
        _ => {
            // Direct hit blast sends dummy & surrounding props tumbling!
            let boom = ease_out(t);
            f.ferret_pos_m = [-1.18, (t * PI).sin() * 0.16, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [prong_l[0], 0.0, prong_l[2]],
                scale: 1.0,
                pulse_t: 0.1,
                color_rgb: wood_tan,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: [prong_r[0], 0.0, prong_r[2]],
                scale: 1.0,
                pulse_t: 0.1,
                color_rgb: wood_tan,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.38, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.88, boom);
            f.vfx.ring_color_rgb = elastic_red;
            f.camera_shake_m = shake_pulse(t, 0.08);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.36, 0.54, 0.0],
                    color_rgb: elastic_red,
                    count: 24,
                    speed_mps: 6.2,
                    size_m: 0.14,
                });
            }
            f.props[0].pos_m = [1.38 + boom * 0.52, (1.0 - boom) * 0.58, boom * 0.28];
            f.props[0].rot_euler_rad = [t * 9.0, 1.4, -t * 8.0];
            for i in 1..PREVIEW_PROP_COUNT {
                let base = RADIAL_PROP_REST[i];
                f.props[i].pos_m = [
                    base[0] * (1.0 + boom * 0.55),
                    (t * PI).sin() * 0.72,
                    base[2] * (1.0 + boom * 0.55),
                ];
                f.props[i].rot_euler_rad = [t * 6.0, i as f32, -t * 5.2];
            }
            f.dummy.pos_m = [1.82, (1.0 - boom) * 0.45, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 149. `ChaosSnowglobe` — glittering crystal snowglobe dome enclosing the entire studio while
/// camera-shaking blizzard updrafts swirl props, dummy, and snowflakes before a crystal chime pop!
fn eval_chaos_snowglobe(f: &mut PreviewFrame, phase: usize, t: f32) {
    let frost_cyan = GearKind::ChaosSnowglobe.accent_rgb();
    let snow_white = [0.94, 0.98, 1.0];
    let center = [0.06_f32, 0.76_f32, 0.0_f32];
    f.gear_attack_timer_secs = 0.0;

    match phase {
        0 => {
            let bloom = smoothstep(t);
            f.ferret_pos_m = [-0.46, (t * PI * 2.0).sin().abs() * 0.14, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.30;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = center;
            f.vfx.dome_radius_m = lerp(0.28, 1.54, bloom);
            f.vfx.dome_color_rgb = frost_cyan;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [center[0], 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.52, bloom);
            f.vfx.ring_color_rgb = snow_white;
            for i in 0..3 {
                let ang = i as f32 * (TAU / 3.0) + t * 2.5;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: bloom > 0.30,
                    pos_m: [
                        center[0] + ang.cos() * 0.85,
                        0.32 + bloom * 0.56,
                        ang.sin() * 0.65,
                    ],
                    scale: lerp(0.14, 0.44, bloom),
                    pulse_t: t,
                    color_rgb: snow_white,
                };
            }
            f.dummy.pos_m = [1.02, 0.0, 0.06];
        }
        1 => {
            // BLIZZARD SHAKE!! Alternating crosswind gusts & updrafts swirl everything inside the dome!
            let gust = (t * TAU * 2.0).sin();
            let fx = -0.46 + gust * 0.18;
            let fy = ((t * TAU * 2.0).sin().abs() * 0.38).min(0.46);
            f.ferret_pos_m = [fx, fy, (t * TAU).cos() * 0.12];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.25 + gust * 0.45;
            f.ferret_roll_rad = gust * 0.24;
            f.ferret_anim_input.dook_timer_secs = 0.50;

            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [center[0] + gust * 0.05, center[1], 0.0];
            f.vfx.dome_radius_m = 1.56;
            f.vfx.dome_color_rgb = frost_cyan;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [center[0], 0.08, 0.0];
            f.vfx.ring_radius_m = 1.54;
            f.vfx.ring_color_rgb = frost_cyan;

            // Alternating blizzard crosswind cone blowing across the crystal dome!
            let dir_x = if gust >= 0.0 { 0.96 } else { -0.96 };
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [center[0] - dir_x * 0.95, 0.72, 0.0];
            f.vfx.cone_dir = [dir_x, 0.24, 0.0];
            f.vfx.cone_length_m = 1.85;
            f.vfx.cone_radius_m = 0.58;
            f.vfx.cone_color_rgb = snow_white;

            // 3 sparkling snowflakes swirling gracefully inside the globe!
            for i in 0..3 {
                let ang = t * TAU * 1.8 + i as f32 * (TAU / 3.0);
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        center[0] + ang.cos() * 0.88,
                        0.76 + (t * TAU * 2.0 + i as f32 * 2.0).sin() * 0.44,
                        ang.sin() * 0.68,
                    ],
                    scale: 0.46,
                    pulse_t: ((t * 5.0) + i as f32 * 0.33).fract(),
                    color_rgb: snow_white,
                };
            }

            // Shaken-snowglobe camera shudder!
            f.camera_shake_m = [gust * 0.055, (t * TAU * 4.0).cos() * 0.032, 0.0];

            if burst_hit(t, 0.06) || burst_hit(t, 0.54) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: center,
                    color_rgb: snow_white,
                    count: 22,
                    speed_mps: 4.4,
                    size_m: 0.12,
                });
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = t * TAU * 1.4 + i as f32 * FRAC_PI_2;
                prop.pos_m = [
                    center[0] + ang.cos() * 0.88 + gust * 0.18,
                    0.56 + (t * TAU * 2.0 + i as f32 * 1.5).sin().abs() * 0.68,
                    ang.sin() * 0.64,
                ];
                prop.rot_euler_rad = [t * 5.5, ang, -t * 5.0];
            }
            f.dummy.pos_m = [
                center[0] + 0.72 + gust * 0.28,
                0.42 + (t * TAU * 2.0).cos().abs() * 0.76,
                (t * TAU).sin() * 0.36,
            ];
            f.dummy.rot_euler_rad = [gust * 0.45, -FRAC_PI_2 + t * TAU * 1.2, gust * 0.55];
            f.dummy.panicked = true;
        }
        _ => {
            // CRYSTAL CHIME POP!! Dome bursts in a sparkling winter cascade!
            let pop = ease_out(t);
            f.ferret_pos_m = [-0.46, (1.0 - pop) * 0.26, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.22;
            f.vfx.dome_visible = t < 0.32;
            f.vfx.dome_center_m = center;
            f.vfx.dome_radius_m = lerp(1.56, 2.05, (t / 0.32).clamp(0.0, 1.0));
            f.vfx.dome_color_rgb = snow_white;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [center[0], 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.45, 2.20, pop);
            f.vfx.ring_color_rgb = frost_cyan;
            f.camera_shake_m = shake_pulse(t, 0.07);
            if burst_hit(t, 0.02) {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: center,
                    color_rgb: snow_white,
                    count: 26,
                    speed_mps: 5.8,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (0.95 + pop * 0.80),
                    (1.0 - pop) * 0.85,
                    base[2] * (0.95 + pop * 0.80),
                ];
                prop.rot_euler_rad = [1.3, i as f32 + t * 4.0, -1.2];
            }
            f.dummy.pos_m = [lerp(0.86, 1.72, pop), (1.0 - pop) * 0.90, 0.06];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * pop];
            f.dummy.panicked = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::gear::catalog::GearSlot;

    fn vec3_is_finite(v: [f32; 3]) -> bool {
        v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
    }

    fn blank_frame(kind: GearKind) -> PreviewFrame {
        base_frame(kind, 0.0, 0.0, 0, "")
    }

    #[test]
    fn pack4b_handles_exact_125_to_150_range_and_returns_false_elsewhere() {
        assert_eq!(GearKind::ALL.len(), 150);
        for (idx, &kind) in GearKind::ALL.iter().enumerate() {
            let labels = pack4b_phase_labels(kind);
            let mut frame = blank_frame(kind);
            let handled = eval_pack4b_preview(kind, 1.55, &mut frame);
            if idx >= 125 {
                assert!(
                    labels.is_some(),
                    "Pack 4B item {kind:?} (idx {idx}) must return Some phase labels"
                );
                assert!(
                    handled,
                    "Pack 4B item {kind:?} (idx {idx}) must return true from eval_pack4b_preview"
                );
                assert_eq!(frame.kind, kind);
                assert_eq!(
                    frame.phase_idx, 1,
                    "{kind:?} at t=1.55s must be in action phase 1"
                );
            } else {
                assert!(
                    labels.is_none(),
                    "Non-Pack-4B item {kind:?} (idx {idx}) must return None labels"
                );
                assert!(
                    !handled,
                    "Non-Pack-4B item {kind:?} (idx {idx}) must return false"
                );
            }
        }
    }

    #[test]
    fn all_25_pack4b_wearables_respect_studio_invariants_and_hand_aim() {
        for &kind in &GearKind::ALL[125..150] {
            let labels = pack4b_phase_labels(kind).expect("Pack 4B labels present");
            assert_ne!(
                labels[0], labels[1],
                "{kind:?} phase 0 & 1 labels must differ"
            );
            assert_ne!(
                labels[1], labels[2],
                "{kind:?} phase 1 & 2 labels must differ"
            );
            assert_ne!(
                labels[0], labels[2],
                "{kind:?} phase 0 & 2 labels must differ"
            );

            let mut visited = [false; 3];
            let mut saw_burst = false;
            let mut saw_vfx = false;
            let mut saw_dome = false;
            let mut saw_tether = false;
            let mut saw_beam = false;
            let mut saw_ring = false;
            let mut saw_proj = false;
            let mut max_sticky = 0_usize;
            let mut max_ferret_y = 0.0_f32;
            let mut min_dummy_y = f32::INFINITY;
            let mut max_prop_y = 0.0_f32;

            let mut frame = blank_frame(kind);
            for step_i in 0..220 {
                let t = (step_i as f32 / 60.0) % PREVIEW_CYCLE_DURATION_SECS;
                assert!(eval_pack4b_preview(kind, t, &mut frame));
                assert_eq!(frame.kind, kind);
                assert!(frame.phase_idx < 3);
                assert_eq!(frame.phase_label, labels[frame.phase_idx]);
                visited[frame.phase_idx] = true;

                assert!(vec3_is_finite(frame.ferret_pos_m));
                assert!(
                    (0.0..=PREVIEW_MAX_FERRET_Y_M + 1e-4).contains(&frame.ferret_pos_m[1]),
                    "{kind:?} ferret_pos_m[1]={} exceeded studio cap {PREVIEW_MAX_FERRET_Y_M}",
                    frame.ferret_pos_m[1]
                );
                max_ferret_y = max_ferret_y.max(frame.ferret_pos_m[1]);
                assert!((frame.ferret_scale - 1.0).abs() < 1e-4);
                assert!(frame.ferret_yaw_rad.is_finite());
                assert!(frame.ferret_pitch_rad.is_finite());
                assert!(frame.ferret_roll_rad.is_finite());

                if kind.slot() == GearSlot::Hand {
                    assert_eq!(
                        frame.gear_attack_timer_secs, 0.0,
                        "Pack 4B Hand wearable {kind:?} must keep gear_attack_timer_secs == 0.0"
                    );
                }

                assert!(vec3_is_finite(frame.camera_shake_m));
                assert!(vec3_is_finite(frame.dummy.pos_m));
                assert!(vec3_is_finite(frame.dummy.rot_euler_rad));
                assert!(frame.dummy.scale.is_finite() && frame.dummy.scale > 0.0);
                min_dummy_y = min_dummy_y.min(frame.dummy.pos_m[1]);

                for prop in &frame.props {
                    assert!(vec3_is_finite(prop.pos_m));
                    assert!(vec3_is_finite(prop.rot_euler_rad));
                    assert!(prop.scale.is_finite() && prop.scale > 0.0);
                    max_prop_y = max_prop_y.max(prop.pos_m[1]);
                }

                let v = &frame.vfx;
                assert!(vec3_is_finite(v.beam_start_m));
                assert!(vec3_is_finite(v.beam_end_m));
                assert!(vec3_is_finite(v.ring_center_m));
                assert!(vec3_is_finite(v.dome_center_m));
                assert!(vec3_is_finite(v.projectile_pos_m));
                assert!(vec3_is_finite(v.tether_start_m));
                assert!(vec3_is_finite(v.tether_end_m));
                assert!(vec3_is_finite(v.cone_origin_m));
                assert!(vec3_is_finite(v.cone_dir));

                let mut visible_stickies = 0_usize;
                for st in &v.sticky_nodes {
                    assert!(vec3_is_finite(st.pos_m));
                    assert!(st.scale.is_finite() && st.scale > 0.0);
                    assert!(st.pulse_t.is_finite());
                    assert!(vec3_is_finite(st.color_rgb));
                    if st.visible {
                        visible_stickies += 1;
                    }
                }
                max_sticky = max_sticky.max(visible_stickies);
                saw_dome |= v.dome_visible;
                saw_tether |= v.tether_visible;
                saw_beam |= v.beam_visible;
                saw_ring |= v.ring_visible;
                saw_proj |= v.projectile_visible;
                if v.burst_trigger.is_some() {
                    saw_burst = true;
                }
                if v.beam_visible
                    || v.ring_visible
                    || v.dome_visible
                    || v.projectile_visible
                    || v.tether_visible
                    || v.cone_visible
                    || visible_stickies > 0
                {
                    saw_vfx = true;
                }
            }

            assert_eq!(visited, [true, true, true], "{kind:?} missed a phase");
            assert!(
                saw_burst,
                "{kind:?} must trigger at least one particle burst"
            );
            assert!(saw_vfx, "{kind:?} must display visible 3D VFX");

            match kind {
                GearKind::QuicksandSandals => {
                    assert!(
                        min_dummy_y <= -0.25,
                        "QuicksandSandals must sink dummy waist-deep"
                    );
                }
                GearKind::VelcroStackSocks => {
                    assert!(
                        max_prop_y >= 1.00,
                        "VelcroStackSocks must build a tall 4-prop stack"
                    );
                }
                GearKind::MeteorCraterBoots
                | GearKind::CoasterLoopSkates
                | GearKind::BubbleElevatorBoots => {
                    assert!(
                        (0.85..=PREVIEW_MAX_FERRET_Y_M).contains(&max_ferret_y),
                        "{kind:?} peak elevation {max_ferret_y} should climb near studio ceiling"
                    );
                }
                GearKind::CircusStiltPaws => {
                    assert!(
                        saw_beam && saw_tether,
                        "CircusStiltPaws must show twin stilt legs"
                    );
                }
                GearKind::ChaosSnowglobe => {
                    assert!(
                        saw_dome && max_sticky == 3,
                        "ChaosSnowglobe must show dome & 3 snow markers"
                    );
                }
                GearKind::WreckingBallCrane
                | GearKind::AnglerFishingRod
                | GearKind::TitanSlingshot => {
                    assert!(saw_tether, "{kind:?} must show its taut tether/cable");
                }
                GearKind::RailCannonPack | GearKind::CometYoYo | GearKind::CartoonPaintRoller => {
                    assert!(saw_beam, "{kind:?} must show its signature beam/strip");
                }
                GearKind::AlpineCheeseWheel
                | GearKind::BoxingGloveTrap
                | GearKind::HotPotatoBombPack => {
                    assert!(saw_proj, "{kind:?} must show its signature projectile");
                }
                GearKind::TapDanceOxfords => {
                    assert!(
                        saw_beam && saw_ring,
                        "TapDanceOxfords must emit beat shock-lines & ring"
                    );
                }
                _ => {}
            }
        }
    }

    #[test]
    fn all_25_pack4b_wearables_have_distinct_choreographies_and_clean_showcase_frame() {
        let sample_times = [0.2, 0.8, 1.4, 2.0, 2.6, 3.2];
        let mut sigs: Vec<(GearKind, Vec<f32>, &'static str)> = Vec::new();

        for &kind in &GearKind::ALL[125..150] {
            let mut f = blank_frame(kind);
            for edge_t in [
                f32::NAN,
                f32::INFINITY,
                -3.5,
                0.0,
                PREVIEW_CYCLE_DURATION_SECS,
            ] {
                assert!(eval_pack4b_preview(kind, edge_t, &mut f));
                assert!(vec3_is_finite(f.ferret_pos_m));
                assert!(vec3_is_finite(f.dummy.pos_m));
            }

            // Verify showcase capture frame t = 1.55 s is lively and framed inside the studio.
            assert!(eval_pack4b_preview(kind, 1.55, &mut f));
            assert_eq!(f.phase_idx, 1);
            assert!(
                f.ferret_pos_m[0].abs() <= 1.85 && f.ferret_pos_m[1] <= PREVIEW_MAX_FERRET_Y_M,
                "{kind:?} ferret out of showcase framing at t=1.55s: {:?}",
                f.ferret_pos_m
            );
            assert!(
                f.dummy.pos_m[0].abs() <= 1.85 && f.dummy.pos_m[1] <= 1.55,
                "{kind:?} dummy out of showcase framing at t=1.55s: {:?}",
                f.dummy.pos_m
            );
            for (pi, prop) in f.props.iter().enumerate() {
                assert!(
                    prop.pos_m[0].abs() <= 1.85 && prop.pos_m[1] <= 1.55,
                    "{kind:?} prop[{pi}] out of showcase framing at t=1.55s: {:?}",
                    prop.pos_m
                );
            }
            let has_showcase_vfx = f.vfx.beam_visible
                || f.vfx.ring_visible
                || f.vfx.dome_visible
                || f.vfx.projectile_visible
                || f.vfx.tether_visible
                || f.vfx.cone_visible
                || f.vfx.sticky_nodes.iter().any(|s| s.visible);
            assert!(
                has_showcase_vfx,
                "{kind:?} must display visible signature VFX at showcase frame t=1.55s"
            );

            let mut sig = Vec::new();
            for &t in &sample_times {
                assert!(eval_pack4b_preview(kind, t, &mut f));
                sig.extend_from_slice(&f.ferret_pos_m);
                sig.push(f.ferret_yaw_rad);
                sig.push(f.ferret_pitch_rad);
                sig.extend_from_slice(&f.dummy.pos_m);
                sig.extend_from_slice(&f.props[0].pos_m);
                sig.push(if f.vfx.beam_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.ring_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.dome_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.projectile_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.tether_visible { 1.0 } else { 0.0 });
                sig.push(if f.vfx.cone_visible { 1.0 } else { 0.0 });
                sig.push(f.vfx.sticky_nodes.iter().filter(|s| s.visible).count() as f32);
            }
            assert!(eval_pack4b_preview(kind, 1.6, &mut f));
            sigs.push((kind, sig, f.phase_label));
        }

        for i in 0..sigs.len() {
            for j in (i + 1)..sigs.len() {
                assert_ne!(
                    sigs[i].2, sigs[j].2,
                    "{:?} and {:?} share action label",
                    sigs[i].0, sigs[j].0
                );
                let diff_sq: f32 = sigs[i]
                    .1
                    .iter()
                    .zip(&sigs[j].1)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum();
                assert!(
                    diff_sq > 0.50,
                    "{:?} and {:?} choreographies are too close (diff_sq={diff_sq:.4})",
                    sigs[i].0,
                    sigs[j].0
                );
            }
        }
    }
}
