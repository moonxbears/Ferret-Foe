//! Pure-Rust (Godot-free) looping 3D preview choreographies for Pack 3B wearables
//! (indices `75..100`: `TubeManPack` through `EndlessReceipt`).
//!
//! Invoked by [`super::preview_sim::AbilityPreviewSim::sample_at`] so all 100 wearables share
//! one canonical 3-phase Wardrobe Live Ability Studio pipeline while keeping file sizes modular.
//!
//! # Invariants
//! - All spatial fields use SI units (`_M`, `_MPS`, `_SECS`, `_RAD`) and remain strictly finite
//!   even for non-finite input timestamps.
//! - Preview ferret elevation stays within `0.0..=PREVIEW_MAX_FERRET_Y_M` (`1.00 m`) so the
//!   ferret never clips above the `492x264` studio camera frustum.
//! - All Pack 3B held hand tools (`90..100`) keep `gear_attack_timer_secs = 0.0` so directional
//!   tools and handheld props maintain level, readable studio aim.

use crate::player::ferret::animation::FerretAnimInput;
use crate::player::gear::catalog::GearKind;
use crate::player::gear::preview_sim::{
    PREVIEW_CYCLE_DURATION_SECS, PREVIEW_PROP_COUNT, PREVIEW_STICKY_COUNT, PreviewBurst,
    PreviewDummyPose, PreviewFrame, PreviewPropPose, PreviewStickyPose, PreviewVfxState,
    RADIAL_PROP_REST, RIGHT_SIDE_PROP_REST, ease_out, lerp, right_side_rest_props, shake_pulse,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Maximum preview ferret Y elevation keeping the rig inside the studio camera frustum.
const PREVIEW_MAX_FERRET_Y_M: f32 = 1.00;
/// Normalized cycle fraction where phase 0 (setup/windup) ends.
const PHASE_1_END_FRAC: f32 = 0.28;
/// Normalized cycle fraction where phase 1 (climax/action) ends.
const PHASE_2_END_FRAC: f32 = 0.68;
/// Target dummy scale when pressed 2D-flat by `WaffleIronStompers`.
const WAFFLE_FLATTEN_DUMMY_SCALE: f32 = 0.45;
/// Target prop scale when pressed 2D-flat by `WaffleIronStompers`.
const WAFFLE_FLATTEN_PROP_SCALE: f32 = 0.48;

/// Return the 3 phase banner strings for any Pack 3B wearable (`indices 75..100`), or `None`
/// for wearables owned by earlier packs.
pub(crate) fn pack3b_phase_labels(kind: GearKind) -> Option<[&'static str; 3]> {
    let labels = match kind {
        // Back (75..80)
        GearKind::TubeManPack => [
            "1/3: Firing up the car-lot air blower...",
            "2/3: FLAIL! Towering 3.5 m tube-man swats 360 degrees!",
            "3/3: Car-lot victory wiggle as clutter rains down!",
        ],
        GearKind::BubbleWrapCape => [
            "1/3: Wrapping up in glossy bubble-wrap armor...",
            "2/3: POP-POP-POP! Every bump detonates shockwaves!",
            "3/3: Crisp tactile pops send everything tumbling!",
        ],
        GearKind::EspressoIvPack => [
            "1/3: Brewing triple-shot espresso steam pressure...",
            "2/3: HISS! 1.9x hyper-caffeine zoom & jitter frenzy!",
            "3/3: Overcaffeinated crowd pinballs across stage!",
        ],
        GearKind::SockThiefCape => [
            "1/3: Swooping thief cape wide for a stealthy heist...",
            "2/3: SWOOSH! Vacuuming clutter into a loot swirl!",
            "3/3: DUMP! Tumbling sock-pile trap trips bystander!",
        ],
        GearKind::VelvetRopeBelt => [
            "1/3: Dropping brass stanchions & crimson VIP rope...",
            "2/3: VIP QUEUE! Crowd & props line up single-file...",
            "3/3: VIP STRIKE! Ferret bowls clean down the queue!",
        ],
        // Paws (80..90)
        GearKind::MagClingWalkers => [
            "1/3: Magnetizing cobalt soles for vertical surge...",
            "2/3: MAG-SURGE! Tilted wall-climb leap & metal tug!",
            "3/3: DROP SLAM! Magnetic touchdown scatters clutter!",
        ],
        GearKind::HorizonFlipperPaws => [
            "1/3: Charging tilted violet gravity-flip dome...",
            "2/3: HORIZON FLIP! Sideways gravity sweeps the stage!",
            "3/3: Gravity snaps back—sideways avalanche crash!",
        ],
        GearKind::ZeroFrictionBooties => [
            "1/3: Coating studio floor in zero-friction glaze...",
            "2/3: HYDROPLANE! Oil-slick rings spin props & dummy!",
            "3/3: Frictionless spin-out clears the entire rink!",
        ],
        GearKind::HardLightPaws => [
            "1/3: Igniting synthwave hard-light paw emitters...",
            "2/3: TRON WALL! 3 cyan light-ribbons clothesline crowd!",
            "3/3: Neon walls hum as ricocheted clutter tumbles!",
        ],
        GearKind::SharkChompSlippers => [
            "1/3: Dropping low into menacing dorsal-fin prowl...",
            "2/3: FIN SKIM! High-speed lunge & plush shark CHOMP!",
            "3/3: CHOMP LAUNCH! Startled bystander splashes wide!",
        ],
        GearKind::JackInBoxClogs => [
            "1/3: Winding the toy-box crank... wait for the pop...",
            "2/3: BOING!! Surprise spring uppercut shockwave!",
            "3/3: Springy bounce-landing while crowd tumbles!",
        ],
        GearKind::WaffleIronStompers => [
            "1/3: Preheating steaming chrome waffle-iron soles...",
            "2/3: SIZZLE-CLAMP! Flattens targets 2D + waffle disc!",
            "3/3: Crispy flat pancakes & spinning golden waffle!",
        ],
        GearKind::DadSocksSandals => [
            "1/3: Strapping velcro sandals over white tube socks...",
            "2/3: MOW & CRINGE! Blasts props into neat straight rows!",
            "3/3: Immaculate stripes—bystander collapses in cringe!",
        ],
        GearKind::WetCementBoots => [
            "1/3: Stomping out 2 quick-dry wet cement puddles...",
            "2/3: SQUELCH—LOCKED! Concrete cures solid on ankles!",
            "3/3: TIMBER!! Rigid concrete-booted dummy faceplants!",
        ],
        GearKind::DiggingPaws => [
            "1/3: Sinking floral garden claws into the turf...",
            "2/3: DIG-DIG-DIG! Back-kicking 3 flying dirt clods!",
            "3/3: Rooster-tail clod barrage bowls the crowd!",
        ],
        // Hand (90..100)
        GearKind::BoomerangDisc => [
            "1/3: Winding up star-spangled boomerang disc...",
            "2/3: CLANG-CLANG! Disc ricochets off 4 props & dummy!",
            "3/3: Smooth return curve—clean catch back in paw!",
        ],
        GearKind::HyperWinchCoupler => [
            "1/3: Tagging two targets with plasma winch hooks...",
            "2/3: SNAP-REEL! Taut plasma tether slams targets shut!",
            "3/3: High-voltage clonk scatters everything outward!",
        ],
        GearKind::HeliumBalloonBunch => [
            "1/3: Tying 3 glossy helium balloons onto targets...",
            "2/3: UP, UP & AWAY! Buoyancy floats them skyward!",
            "3/3: Serene rooftop float—targets drift overhead!",
        ],
        GearKind::CustardPiePlatter => [
            "1/3: Balancing a towering whipped-cream custard pie...",
            "2/3: SPLAT!! Pie arcs straight into bystander's face!",
            "3/3: Blind spin pratfall wipes out the whole crowd!",
        ],
        GearKind::RubberChicken => [
            "1/3: Raising floppy yellow Screaming Rubber Chicken...",
            "2/3: BWWAAAAK!! Slap triggers pinball squawk-bounces!",
            "3/3: Contagious bounce chaos ricochets across stage!",
        ],
        GearKind::GiantFoamFinger => [
            "1/3: Leaning gently forward with the #1 Foam Finger...",
            "2/3: BOINK!! Gentle poke blasts a 34 m/s home run!",
            "3/3: IT'S OUTTA HERE! Stadium gold burst celebrates!",
        ],
        GearKind::DadBbqTongs => [
            "1/3: CLACK-CLACK! Mandatory double test-click...",
            "2/3: SIZZLE FLIP! Launches crowd in 720-deg somersaults!",
            "3/3: Medium-rare touchdown—perfectly flipped over!",
        ],
        GearKind::KaraokeMic => [
            "1/3: Clearing throat for an 11 PM power ballad...",
            "2/3: AUTO-TUNE BELT! Neon soundwave rings rattle stage!",
            "3/3: High-note crescendo shatters the crowd outward!",
        ],
        GearKind::TaxAuditBriefcase => [
            "1/3: Clicking brass latches on Tax-Audit Briefcase...",
            "2/3: AUDITED!! Briefcase bursts in golden paperwork!",
            "3/3: SEIZED! Fluttering tax forms & scattered assets!",
        ],
        GearKind::EndlessReceipt => [
            "1/3: Unspooling 10 meters of pharmacy coupons...",
            "2/3: CRACK!! 10 m white paper ribbon whips the stage!",
            "3/3: Coupon-whipped clutter tangled across the aisle!",
        ],
        _ => return None,
    };
    Some(labels)
}

/// Evaluate one Pack 3B wearable choreography frame (`indices 75..100`) at cycle time `t`
/// (in seconds, `0.0..PREVIEW_CYCLE_DURATION_SECS`), returning `None` for wearables outside
/// Pack 3B.
pub(crate) fn eval_pack3b_preview(
    kind: GearKind,
    t: f32,
    entered_phase: bool,
) -> Option<PreviewFrame> {
    let labels = pack3b_phase_labels(kind)?;
    let safe_t = if t.is_finite() {
        t.rem_euclid(PREVIEW_CYCLE_DURATION_SECS)
    } else {
        0.0
    };
    let p = (safe_t / PREVIEW_CYCLE_DURATION_SECS).clamp(0.0, 1.0);
    let phase_idx = phase_index_for_progress(p);
    let phase_t = local_phase_t(p, phase_idx);

    let mut frame = base_frame(kind, safe_t, p, phase_idx, labels[phase_idx.min(2)]);

    match kind {
        // Back (75..80)
        GearKind::TubeManPack => eval_tube_man_pack(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::BubbleWrapCape => {
            eval_bubble_wrap_cape(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::EspressoIvPack => {
            eval_espresso_iv_pack(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::SockThiefCape => {
            eval_sock_thief_cape(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::VelvetRopeBelt => {
            eval_velvet_rope_belt(&mut frame, phase_idx, phase_t, entered_phase)
        }
        // Paws (80..90)
        GearKind::MagClingWalkers => {
            eval_mag_cling_walkers(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::HorizonFlipperPaws => {
            eval_horizon_flipper_paws(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::ZeroFrictionBooties => {
            eval_zero_friction_booties(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::HardLightPaws => {
            eval_hard_light_paws(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::SharkChompSlippers => {
            eval_shark_chomp_slippers(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::JackInBoxClogs => {
            eval_jack_in_box_clogs(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::WaffleIronStompers => {
            eval_waffle_iron_stompers(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::DadSocksSandals => {
            eval_dad_socks_sandals(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::WetCementBoots => {
            eval_wet_cement_boots(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::DiggingPaws => eval_digging_paws(&mut frame, phase_idx, phase_t, entered_phase),
        // Hand (90..100)
        GearKind::BoomerangDisc => {
            eval_boomerang_disc(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::HyperWinchCoupler => {
            eval_hyper_winch_coupler(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::HeliumBalloonBunch => {
            eval_helium_balloon_bunch(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::CustardPiePlatter => {
            eval_custard_pie_platter(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::RubberChicken => {
            eval_rubber_chicken(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::GiantFoamFinger => {
            eval_giant_foam_finger(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::DadBbqTongs => eval_dad_bbq_tongs(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::KaraokeMic => eval_karaoke_mic(&mut frame, phase_idx, phase_t, entered_phase),
        GearKind::TaxAuditBriefcase => {
            eval_tax_audit_briefcase(&mut frame, phase_idx, phase_t, entered_phase)
        }
        GearKind::EndlessReceipt => {
            eval_endless_receipt(&mut frame, phase_idx, phase_t, entered_phase)
        }
        _ => return None,
    }

    frame.ferret_pos_m[1] = frame.ferret_pos_m[1].clamp(0.0, PREVIEW_MAX_FERRET_Y_M);
    Some(frame)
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
// Back Wearables (indices 75..80)
// ---------------------------------------------------------------------------

/// 75. `TubeManPack` — towering flailing tube-man `sticky_nodes[0]` (grounded `y = 0`) swatting
/// all 4 props and the target dummy 360 degrees around the studio.
fn eval_tube_man_pack(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let tube_orange = [0.98, 0.56, 0.12];
    let accent = GearKind::TubeManPack.accent_rgb();
    f.dummy.pos_m = [1.26, 0.0, 0.08];
    match phase {
        0 => {
            let inflate = smoothstep(t);
            f.ferret_pos_m = [-0.28, (t * TAU).sin().abs() * 0.06, 0.0];
            f.ferret_yaw_rad = 0.35;
            f.ferret_anim_input.is_crouching = t < 0.65;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [-0.42, 0.0, -0.14],
                scale: lerp(0.18, 0.90, inflate),
                pulse_t: t * 0.6,
                color_rgb: tube_orange,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.36, 0.08, -0.10];
            f.vfx.ring_radius_m = lerp(0.30, 0.95, inflate);
            f.vfx.ring_color_rgb = accent;
        }
        1 => {
            let orbit = t * TAU * 1.5;
            let fx = -0.18 + orbit.cos() * 0.30;
            let fz = orbit.sin() * 0.24;
            f.ferret_pos_m = [fx, (t * TAU * 2.5).sin().abs() * 0.18, fz];
            f.ferret_yaw_rad = 0.35 + (t * TAU * 2.0).sin() * 0.95;
            f.ferret_roll_rad = (t * TAU * 3.0).cos() * 0.24;
            f.ferret_anim_input.dook_timer_secs = 0.55;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [fx - 0.14, 0.0, fz - 0.16],
                scale: 1.06 + (t * 18.0).sin() * 0.08,
                pulse_t: (t * 6.0).fract(),
                color_rgb: tube_orange,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.42, fz];
            f.vfx.ring_radius_m = lerp(0.55, 1.92, ease_out(t));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.06);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.20, 0.85, -0.12],
                    color_rgb: accent,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let hit = ((t - (i as f32) * 0.10) / 0.65).clamp(0.0, 1.0);
                let out = ease_out(hit);
                prop.pos_m = [
                    base[0] * (1.0 + out * 0.82),
                    (hit * PI).sin() * (0.95 + (i as f32) * 0.08),
                    base[2] * (1.0 + out * 0.82),
                ];
                prop.rot_euler_rad = [hit * 7.8, i as f32 + hit * 4.5, -hit * 6.4];
            }
            let d_hit = ease_out(((t - 0.25) / 0.75).clamp(0.0, 1.0));
            f.dummy.pos_m = [
                1.26 + d_hit * 0.72,
                (d_hit * PI).sin() * 1.02,
                0.08 + d_hit * 0.34,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + d_hit * TAU, -d_hit * 2.2];
            f.dummy.panicked = d_hit > 0.0;
        }
        _ => {
            let relax = smoothstep(t);
            f.ferret_pos_m = [-0.18, (t * TAU).sin().abs() * 0.08, 0.0];
            f.ferret_yaw_rad = 0.28 + (t * TAU).sin() * 0.22;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [-0.32, 0.0, -0.16],
                scale: lerp(1.06, 0.62, relax),
                pulse_t: 0.35 + (t * 8.0).sin() * 0.2,
                color_rgb: tube_orange,
            };
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * 1.82,
                    ((1.0 - t) * PI).sin().abs() * 0.16,
                    base[2] * 1.82,
                ];
                prop.rot_euler_rad = [1.45, i as f32, -1.25];
            }
            f.dummy.pos_m = [1.98, 0.0, 0.42];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 76. `BubbleWrapCape` — bouncy translucent bubble-wrap `dome` popping props & dummy outward
/// with rapid tactile shockwave bursts.
fn eval_bubble_wrap_cape(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let wrap_cyan = GearKind::BubbleWrapCape.accent_rgb();
    let pop_white = [0.92, 0.98, 1.0];
    f.dummy.pos_m = [1.18, 0.0, 0.0];
    match phase {
        0 => {
            let swell = smoothstep(t);
            f.ferret_pos_m = [-0.18, (t * PI).sin() * 0.16, 0.0];
            f.ferret_yaw_rad = 0.42;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-0.18, 0.44, 0.0];
            f.vfx.dome_radius_m = lerp(0.24, 0.78, swell);
            f.vfx.dome_color_rgb = wrap_cyan;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * lerp(1.0, 0.82, swell),
                    0.0,
                    base[2] * lerp(1.0, 0.82, swell),
                ];
            }
            f.dummy.pos_m = [lerp(1.18, 0.84, swell), 0.0, 0.0];
            f.dummy.lean_rad = 0.22 * swell;
        }
        1 => {
            let pop_cycle = (t * 3.0).fract();
            let bounce_y = (t * PI * 3.0).sin().abs() * 0.44;
            let fx = -0.18 + (t * TAU * 1.5).sin() * 0.34;
            f.ferret_pos_m = [fx, bounce_y, 0.0];
            f.ferret_yaw_rad = 0.42 + t * TAU;
            f.ferret_anim_input.on_floor = bounce_y < 0.06;
            f.ferret_anim_input.dook_timer_secs = 0.48;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [fx, bounce_y + 0.44, 0.0];
            f.vfx.dome_radius_m = 0.76 + (pop_cycle * PI).sin() * 0.22;
            f.vfx.dome_color_rgb = wrap_cyan;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.28, 0.0];
            f.vfx.ring_radius_m = lerp(0.45, 1.88, ease_out(pop_cycle));
            f.vfx.ring_color_rgb = pop_white;
            f.camera_shake_m = shake_pulse(pop_cycle, 0.055);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [fx, 0.48, 0.0],
                    color_rgb: pop_white,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.12,
                });
            }
            let out = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let hop = ((t * 2.5 + (i as f32) * 0.25) * PI).sin().abs();
                prop.pos_m = [
                    base[0] * (0.82 + out * 0.92),
                    hop * 0.86,
                    base[2] * (0.82 + out * 0.92),
                ];
                prop.rot_euler_rad = [t * 7.2, i as f32 + t * 3.5, -t * 6.5];
            }
            f.dummy.pos_m = [
                lerp(0.84, 1.88, out),
                (t * PI * 2.0).sin().abs() * 0.96,
                (t * PI).sin() * 0.24,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -out * 2.3];
            f.dummy.panicked = true;
        }
        _ => {
            let fade = ease_out(t);
            f.ferret_pos_m = [-0.18, ((1.0 - t) * PI).sin().abs() * 0.20, 0.0];
            f.ferret_yaw_rad = 0.25;
            f.vfx.dome_visible = t < 0.65;
            f.vfx.dome_center_m = [-0.18, 0.44, 0.0];
            f.vfx.dome_radius_m = lerp(0.84, 0.22, fade);
            f.vfx.dome_color_rgb = wrap_cyan;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.18, 0.18, 0.0];
            f.vfx.ring_radius_m = lerp(0.60, 2.15, fade);
            f.vfx.ring_color_rgb = wrap_cyan;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.18, 0.50, 0.0],
                    color_rgb: wrap_cyan,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.74, (1.0 - fade) * 0.24, base[2] * 1.74];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
            f.dummy.pos_m = [1.88 + fade * 0.14, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 77. `EspressoIvPack` — hissing espresso steam cloud + hyper-speed jittering ferret & dummy.
fn eval_espresso_iv_pack(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let roast = GearKind::EspressoIvPack.accent_rgb();
    let steam = [0.94, 0.88, 0.78];
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    match phase {
        0 => {
            let vib = t * 0.045;
            let jx = (t * 68.0).sin() * vib;
            let jz = (t * 79.0).cos() * vib;
            f.ferret_pos_m = [-1.06 + jx, (t * 52.0).sin().abs() * t * 0.08, jz];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.cone_visible = t > 0.25;
            f.vfx.cone_origin_m = [-1.14, 0.44, 0.0];
            f.vfx.cone_dir = [-0.40, 0.91, 0.0];
            f.vfx.cone_length_m = lerp(0.32, 1.05, t);
            f.vfx.cone_radius_m = 0.34;
            f.vfx.cone_color_rgb = steam;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.06, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.86, 0.32, t);
            f.vfx.ring_color_rgb = roast;
        }
        1 => {
            // Frantic figure-8 caffeinated blur with rapid jitter & steam plume!
            let ang = t * TAU * 2.5;
            let fx = -ang.cos() * 1.12 + (t * 90.0).sin() * 0.05;
            let fz = (ang * 2.0).sin() * 0.46 + (t * 84.0).cos() * 0.05;
            let vx = ang.sin() * 1.12;
            let vz = (ang * 2.0).cos() * 0.92;
            f.ferret_pos_m = [fx, (t * 48.0).sin().abs() * 0.16, fz];
            f.ferret_yaw_rad = vx.atan2(vz);
            f.ferret_roll_rad = (t * 60.0).sin() * 0.34;
            f.ferret_anim_input.horiz_speed_mps = 24.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [fx, 0.46, fz];
            f.vfx.cone_dir = [-vx.signum() * 0.65, 0.76, 0.0];
            f.vfx.cone_length_m = 0.95;
            f.vfx.cone_radius_m = 0.38;
            f.vfx.cone_color_rgb = steam;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.12, 0.0];
            f.vfx.ring_radius_m = 1.10 + (t * 26.0).sin().abs() * 0.72;
            f.vfx.ring_color_rgb = roast;
            f.camera_shake_m = shake_pulse(t, 0.045);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.90, 0.48, 0.0],
                    color_rgb: steam,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let jitter = (t * 58.0 + (i as f32) * 1.7).sin();
                prop.pos_m = [
                    base[0] * (1.0 + t * 0.36) + jitter * 0.14,
                    (t * 28.0 + (i as f32) * 1.2).sin().abs() * 0.56,
                    base[2] * (1.0 + t * 0.36) - jitter * 0.12,
                ];
                prop.rot_euler_rad = [t * 11.0, i as f32 + t * 9.0, -t * 10.0];
            }
            f.dummy.pos_m = [
                1.14 + (t * 36.0).sin() * 0.28 + t * 0.22,
                (t * 34.0).sin().abs() * 0.54,
                (t * 42.0).cos() * 0.32,
            ];
            f.dummy.rot_euler_rad = [
                (t * 52.0).sin() * 0.35,
                -FRAC_PI_2 + (t * 28.0).cos() * 0.95,
                (t * 44.0).sin() * 0.45,
            ];
            f.dummy.panicked = true;
        }
        _ => {
            let decay = 1.0 - ease_out(t);
            f.ferret_pos_m = [0.68 + (t * 72.0).sin() * 0.04 * decay, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.55;
            f.ferret_anim_input.just_startled = t < 0.35;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.68, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.42, 1.85, ease_out(t));
            f.vfx.ring_color_rgb = steam;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.36 + ease_out(t) * 0.34),
                    ((1.0 - t) * 14.0 + i as f32).sin().abs() * 0.22 * decay,
                    base[2] * (1.36 + ease_out(t) * 0.34),
                ];
                prop.rot_euler_rad = [1.5, i as f32, -1.3];
            }
            f.dummy.pos_m = [
                1.36 + ease_out(t) * 0.72,
                (t * PI * 3.0).sin().abs() * 0.48 * decay,
                (t * 24.0).sin() * 0.26 * decay,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 1.5, -ease_out(t) * 1.48];
            f.dummy.panicked = true;
        }
    }
}

/// 78. `SockThiefCape` — vacuuming all 4 props into a swirling cape heist then dumping a tumbling
/// sock-pile trap that trips the chasing dummy.
fn eval_sock_thief_cape(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let berry = GearKind::SockThiefCape.accent_rgb();
    let sock_cream = [0.96, 0.90, 0.80];
    f.dummy.pos_m = [1.32, 0.0, 0.08];
    match phase {
        0 => {
            let prowl = smoothstep(t);
            f.ferret_pos_m = [lerp(-1.26, -0.32, prowl), 0.0, lerp(-0.34, 0.0, prowl)];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.24;
            f.ferret_anim_input.is_crouching = true;
            f.ferret_anim_input.horiz_speed_mps = 7.5;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(1.85, 1.15, prowl);
            f.vfx.ring_color_rgb = berry;
        }
        1 => {
            // Sweeping loop vacuuming all 4 props tightly into a loot swirl!
            let ang = t * TAU * 1.6;
            let fx = ang.cos() * 0.52;
            let fz = ang.sin() * 0.36;
            f.ferret_pos_m = [fx, 0.06, fz];
            f.ferret_yaw_rad = (-ang.sin()).atan2(ang.cos());
            f.ferret_anim_input.horiz_speed_mps = 16.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.14, fz];
            f.vfx.ring_radius_m = lerp(1.75, 0.58, ease_out(t));
            f.vfx.ring_color_rgb = berry;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [fx, 0.45, fz];
            f.vfx.dome_radius_m = lerp(0.95, 0.62, ease_out(t));
            f.vfx.dome_color_rgb = berry;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.36, 0.0],
                    color_rgb: berry,
                    count: 16,
                    speed_mps: 3.6,
                    size_m: 0.11,
                });
            }
            let suck = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let p_ang = ang + (i as f32) * FRAC_PI_2;
                let swirl = [
                    fx + p_ang.cos() * 0.44,
                    0.34 + (t * 8.0 + i as f32).sin().abs() * 0.18,
                    fz + p_ang.sin() * 0.38,
                ];
                prop.pos_m = lerp_vec3(base, swirl, suck);
                prop.rot_euler_rad = [t * 7.0, p_ang, -t * 6.0];
            }
            f.dummy.pos_m = [
                lerp(1.32, 0.72, suck),
                (t * TAU * 3.0).sin().abs() * 0.12,
                0.04,
            ];
            f.dummy.lean_rad = 0.32;
            f.dummy.panicked = true;
        }
        _ => {
            // Dump the swirling loot pile in front of the chasing dummy and leap clean!
            let dump = ease_out(t);
            let pile = [0.40_f32, 0.0_f32, 0.0_f32];
            f.ferret_pos_m = [
                lerp(0.20, -1.04, dump),
                (t * PI).sin() * 0.48,
                lerp(0.0, -0.18, dump),
            ];
            f.ferret_yaw_rad = -FRAC_PI_2 + 0.32;
            f.ferret_anim_input.on_floor = t > 0.85;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [pile[0], 0.14, pile[2]];
            f.vfx.ring_radius_m = lerp(0.32, 1.72, dump);
            f.vfx.ring_color_rgb = sock_cream;
            f.camera_shake_m = shake_pulse(t, 0.06);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [pile[0], 0.36, pile[2]],
                    color_rgb: sock_cream,
                    count: 22,
                    speed_mps: 4.8,
                    size_m: 0.13,
                });
            }
            let heap_offsets = [
                [-0.22, 0.0, 0.18],
                [0.18, 0.0, -0.16],
                [-0.14, 0.24, -0.10],
                [0.24, 0.0, 0.20],
            ];
            for (i, prop) in f.props.iter_mut().enumerate() {
                let target = [
                    pile[0] + heap_offsets[i][0],
                    heap_offsets[i][1] + (t * PI).sin() * 0.42,
                    pile[2] + heap_offsets[i][2],
                ];
                prop.pos_m = target;
                prop.rot_euler_rad = [1.2 + t * 3.0, i as f32, -1.1];
            }
            // Chasing dummy trips straight over the dumped sock-pile trap!
            f.dummy.pos_m = [lerp(0.72, 0.12, dump), (t * PI).sin() * 0.72, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, dump * 1.54];
            f.dummy.panicked = true;
        }
    }
}

/// 79. `VelvetRopeBelt` — 2 grounded brass stanchion posts (`sticky_nodes[0..2]`) + crimson velvet
/// `tether` lining up props & dummy single-file before bowling straight through the queue!
fn eval_velvet_rope_belt(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let crimson = GearKind::VelvetRopeBelt.accent_rgb();
    let gold = [0.98, 0.80, 0.20];
    let post_a = [0.16_f32, 0.0_f32, 0.48_f32];
    let post_b = [1.34_f32, 0.0_f32, 0.48_f32];
    let queue_xs = [0.18_f32, 0.48_f32, 0.78_f32, 1.08_f32];
    let queue_z = -0.06_f32;
    f.props = right_side_rest_props();
    match phase {
        0 => {
            let plant = smoothstep(t);
            f.ferret_pos_m = [
                lerp(-1.18, -0.82, plant),
                (t * PI).sin() * 0.12,
                0.24 * (1.0 - plant),
            ];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: post_a,
                scale: lerp(0.25, 1.0, ease_out((t * 1.6).min(1.0))),
                pulse_t: 0.2,
                color_rgb: gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: t > 0.30,
                pos_m: post_b,
                scale: lerp(0.25, 1.0, ease_out(((t - 0.30) / 0.70).clamp(0.0, 1.0))),
                pulse_t: 0.2,
                color_rgb: gold,
            };
            f.vfx.tether_visible = t > 0.45;
            f.vfx.tether_start_m = [post_a[0], 0.50, post_a[2]];
            f.vfx.tether_end_m = [
                lerp(post_a[0], post_b[0], ((t - 0.45) / 0.55).clamp(0.0, 1.0)),
                0.50,
                post_b[2],
            ];
            f.vfx.tether_color_rgb = crimson;
            f.dummy.pos_m = [1.46, 0.0, -0.34];
        }
        1 => {
            // Props & dummy obediently shuffle into a crisp single-file VIP queue behind the rope!
            let align = smoothstep((t * 1.55).min(1.0));
            f.ferret_pos_m = [-1.18, 0.0, queue_z];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: post_a,
                scale: 1.0,
                pulse_t: 0.15,
                color_rgb: gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: post_b,
                scale: 1.0,
                pulse_t: 0.15,
                color_rgb: gold,
            };
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [post_a[0], 0.50, post_a[2]];
            f.vfx.tether_end_m = [post_b[0], 0.50, post_b[2]];
            f.vfx.tether_color_rgb = crimson;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.76, 0.08, queue_z];
            f.vfx.ring_radius_m = lerp(1.30, 0.85, align);
            f.vfx.ring_color_rgb = gold;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.75, 0.50, 0.48],
                    color_rgb: gold,
                    count: 14,
                    speed_mps: 3.4,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let slot = [queue_xs[i], 0.0, queue_z];
                prop.pos_m = lerp_vec3(base, slot, align);
                prop.rot_euler_rad = [0.0, 0.0, 0.0];
            }
            f.dummy.pos_m = [
                lerp(1.46, 1.42, align),
                (t * TAU * 2.0).sin().abs() * 0.06,
                lerp(-0.34, queue_z, align),
            ];
            f.dummy.lean_rad = (t * 8.0).sin() * 0.08;
        }
        _ => {
            // STRIKE! Ferret rockets straight down the single-file VIP queue!
            let rush = ease_out(t);
            let fx = lerp(-1.18, 1.44, rush);
            f.ferret_pos_m = [fx, 0.05, queue_z];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.horiz_speed_mps = 19.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: post_a,
                scale: 1.0,
                pulse_t: (1.0 - t) * 0.9,
                color_rgb: gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: post_b,
                scale: 1.0,
                pulse_t: (1.0 - t) * 0.9,
                color_rgb: gold,
            };
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [post_a[0], 0.50, post_a[2]];
            f.vfx.tether_end_m = [post_b[0], 0.50, post_b[2]];
            f.vfx.tether_color_rgb = crimson;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.85, 0.22, queue_z];
            f.vfx.ring_radius_m = lerp(0.32, 2.05, rush);
            f.vfx.ring_color_rgb = crimson;
            f.camera_shake_m = shake_pulse(t, 0.085);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.60, 0.42, queue_z],
                    color_rgb: crimson,
                    count: 22,
                    speed_mps: 5.8,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let hit = ((t - 0.14 - (i as f32) * 0.08) / 0.58).clamp(0.0, 1.0);
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let o = ease_out(hit);
                prop.pos_m = [
                    queue_xs[i] + o * 0.52,
                    (hit * PI).sin() * 1.16,
                    queue_z + side * o * 0.78,
                ];
                prop.rot_euler_rad = [hit * 8.5, i as f32, side * hit * 7.6];
            }
            let d_hit = ((t - 0.36) / 0.64).clamp(0.0, 1.0);
            let do_out = ease_out(d_hit);
            f.dummy.pos_m = [
                1.42 + do_out * 0.80,
                (d_hit * PI).sin() * 1.24,
                queue_z - do_out * 0.35,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -d_hit * 3.1];
            f.dummy.panicked = d_hit > 0.0;
        }
    }
}

// ---------------------------------------------------------------------------
// Paws Wearables (indices 80..90)
// ---------------------------------------------------------------------------

/// 80. `MagClingWalkers` — electric cobalt magnetic glow ring + tilted vertical wall-climb surge
/// peaking under `1.00 m` followed by a magnetic drop-slam shockwave.
fn eval_mag_cling_walkers(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let cobalt = GearKind::MagClingWalkers.accent_rgb();
    f.dummy.pos_m = [1.20, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.02, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.02, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.92, 0.34, ease_out(t));
            f.vfx.ring_color_rgb = cobalt;
            // Nearby props rattle & tug lightly toward the magnetized soles.
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    lerp(base[0], base[0] * 0.88, t),
                    (t * 28.0 + i as f32).sin().abs() * 0.05,
                    base[2],
                ];
            }
        }
        1 => {
            // Tilted magnetic wall-climb surge peaking cleanly at 0.96 m <= PREVIEW_MAX_FERRET_Y_M.
            let climb = smoothstep(t);
            let fx = lerp(-1.02, 0.14, climb);
            let fy = (t * PI).sin() * 0.96;
            f.ferret_pos_m = [fx, fy, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = -0.78 * (t * PI).sin();
            f.ferret_roll_rad = 0.36 * (t * PI).sin();
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.horiz_speed_mps = 14.0;
            f.ferret_anim_input.vert_vel_mps = (t * PI).cos() * 10.0;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, (fy - 0.10).max(0.06), 0.0];
            f.vfx.ring_radius_m = 0.56 + (t * 16.0).sin().abs() * 0.18;
            f.vfx.ring_color_rgb = cobalt;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    lerp(base[0] * 0.88, fx + (i as f32 - 1.5) * 0.45, climb * 0.55),
                    (t * PI).sin() * (0.48 + (i as f32) * 0.08),
                    base[2] * (1.0 - climb * 0.22),
                ];
                prop.rot_euler_rad = [t * 4.5, i as f32 + t * 3.0, t * 4.0];
            }
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [fx, fy + 0.14, 0.0];
            f.vfx.beam_end_m = [
                f.props[0].pos_m[0],
                f.props[0].pos_m[1] + 0.24,
                f.props[0].pos_m[2],
            ];
            f.vfx.beam_radius_m = 0.042;
            f.vfx.beam_color_rgb = cobalt;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.95, 0.24, 0.0],
                    color_rgb: cobalt,
                    count: 16,
                    speed_mps: 4.4,
                    size_m: 0.11,
                });
            }
            f.dummy.pos_m = [1.20, 0.0, 0.0];
            f.dummy.lean_rad = -0.32 * (t * PI).sin();
            f.dummy.panicked = true;
        }
        _ => {
            // Magnetic drop slam scatters every prop & dummy outward!
            let slam = ease_out(t);
            f.ferret_pos_m = [0.14, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.16;
            f.ferret_anim_input.just_landed_speed_mps = if entered { 16.0 } else { 0.0 };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.14, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 2.15, slam);
            f.vfx.ring_color_rgb = cobalt;
            f.camera_shake_m = shake_pulse(t, 0.09);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.14, 0.20, 0.0],
                    color_rgb: cobalt,
                    count: 22,
                    speed_mps: 5.8,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + slam * 0.80),
                    (t * PI).sin() * 1.10,
                    base[2] * (1.0 + slam * 0.80),
                ];
                prop.rot_euler_rad = [t * 8.0, i as f32, -t * 7.0];
            }
            f.dummy.pos_m = [1.20 + slam * 0.78, (t * PI).sin() * 1.15, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -slam * 2.5];
            f.dummy.panicked = true;
        }
    }
}

/// 81. `HorizonFlipperPaws` — tilted violet gravity `dome` sweeping all 4 props & dummy sideways
/// across the studio stage in a horizontal avalanche!
fn eval_horizon_flipper_paws(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let violet = [0.64, 0.28, 0.98];
    let amber = GearKind::HorizonFlipperPaws.accent_rgb();
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [0.36, 0.0, 0.0];
    match phase {
        0 => {
            let charge = smoothstep(t);
            f.ferret_roll_rad = -0.22 * charge;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.22, 0.72, 0.0];
            f.vfx.dome_radius_m = lerp(0.32, 1.60, charge);
            f.vfx.dome_color_rgb = violet;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.22, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.40, 1.55, charge);
            f.vfx.ring_color_rgb = amber;
        }
        1 => {
            // Sideways gravity sweeps every prop & the dummy horizontally toward +X!
            let sweep = ease_out(t);
            f.ferret_roll_rad = -0.38;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.32, 0.76, 0.0];
            f.vfx.dome_radius_m = 1.72 + (t * 14.0).sin() * 0.08;
            f.vfx.dome_color_rgb = violet;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.72, 0.62, 0.0];
            f.vfx.cone_dir = [1.0, 0.05, 0.0];
            f.vfx.cone_length_m = 2.25;
            f.vfx.cone_radius_m = 0.78;
            f.vfx.cone_color_rgb = amber;
            f.camera_shake_m = shake_pulse(t, 0.05);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.22, 0.68, 0.0],
                    color_rgb: violet,
                    count: 18,
                    speed_mps: 4.6,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    lerp(base[0], 1.55 + (i as f32) * 0.12, sweep),
                    0.46 + (i as f32) * 0.14 + (t * PI).sin() * 0.24,
                    base[2] * 0.85,
                ];
                prop.rot_euler_rad = [t * 5.0, i as f32, -FRAC_PI_2 - t * 4.5];
            }
            f.dummy.pos_m = [lerp(0.36, 1.88, sweep), 0.64 + (t * PI).sin() * 0.22, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -FRAC_PI_2 - sweep * 0.45];
            f.dummy.panicked = true;
        }
        _ => {
            let drop = ease_out(t);
            f.ferret_roll_rad = lerp(-0.38, 0.0, drop);
            f.vfx.dome_visible = t < 0.45;
            f.vfx.dome_center_m = [0.32, 0.76, 0.0];
            f.vfx.dome_radius_m = lerp(1.72, 0.22, (t / 0.45).clamp(0.0, 1.0));
            f.vfx.dome_color_rgb = violet;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.72, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.75, drop);
            f.vfx.ring_color_rgb = amber;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.72, 0.35, 0.0],
                    color_rgb: amber,
                    count: 18,
                    speed_mps: 5.0,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    1.55 + (i as f32) * 0.12,
                    lerp(0.55 + (i as f32) * 0.10, 0.0, drop) + (t * PI).sin() * 0.20,
                    base[2] * 0.85,
                ];
                prop.rot_euler_rad = [1.4, i as f32, -1.5];
            }
            f.dummy.pos_m = [1.88, lerp(0.64, 0.0, drop) + (t * PI).sin() * 0.22, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 82. `ZeroFrictionBooties` — gleaming cyan oil-slick rings sending all 4 props & dummy spinning
/// and hydroplaning wildly across the stage.
fn eval_zero_friction_booties(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let slick_cyan = GearKind::ZeroFrictionBooties.accent_rgb();
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    match phase {
        0 => {
            let glide = smoothstep(t);
            f.ferret_pos_m = [lerp(-1.32, -0.35, glide), 0.0, (t * PI).sin() * 0.30];
            f.ferret_yaw_rad = FRAC_PI_2 - (t * PI).cos() * 0.32;
            f.ferret_roll_rad = -(t * PI).sin() * 0.28;
            f.ferret_anim_input.horiz_speed_mps = 14.0;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [lerp(-0.85, 0.10, glide), 0.05, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.38, glide);
            f.vfx.ring_color_rgb = slick_cyan;
        }
        1 => {
            // Effortless speed-skater glide loop while props & dummy hydroplane in wild spins!
            let ang = t * TAU * 1.5;
            let fx = ang.cos() * 0.92;
            let fz = ang.sin() * 0.56;
            f.ferret_pos_m = [fx, 0.0, fz];
            f.ferret_yaw_rad = (-ang.sin()).atan2(ang.cos());
            f.ferret_roll_rad = -0.36;
            f.ferret_anim_input.horiz_speed_mps = 18.5;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.22, 0.05, 0.0];
            f.vfx.ring_radius_m = lerp(1.15, 2.02, ease_out(t));
            f.vfx.ring_color_rgb = slick_cyan;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-1.15, 0.05, 0.0];
            f.vfx.beam_end_m = [1.55, 0.05, 0.0];
            f.vfx.beam_radius_m = 0.09;
            f.vfx.beam_color_rgb = [0.68, 0.98, 1.0];
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.20, 0.16, 0.0],
                    color_rgb: slick_cyan,
                    count: 18,
                    speed_mps: 4.5,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let slide_ang = t * TAU * 1.4 + (i as f32) * FRAC_PI_2;
                let r = 0.95 + ease_out(t) * 0.65;
                prop.pos_m = [
                    lerp(base[0], slide_ang.cos() * r, ease_out(t)),
                    0.0,
                    lerp(base[2], slide_ang.sin() * r * 0.65, ease_out(t)),
                ];
                prop.rot_euler_rad = [0.0, t * TAU * 5.0 + i as f32, (t * 16.0).sin() * 0.25];
            }
            f.dummy.pos_m = [
                1.14 + (t * TAU).sin() * 0.45 + ease_out(t) * 0.35,
                (t * TAU * 2.0).sin().abs() * 0.14,
                (t * TAU * 1.5).cos() * 0.44,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 4.5, (t * 12.0).sin() * 0.38];
            f.dummy.panicked = true;
        }
        _ => {
            let coast = ease_out(t);
            f.ferret_pos_m = [lerp(0.92, -0.32, coast), 0.0, 0.0];
            f.ferret_yaw_rad = 0.30 + t * TAU * 1.5;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.25, 0.05, 0.0];
            f.vfx.ring_radius_m = lerp(2.02, 1.65, coast);
            f.vfx.ring_color_rgb = slick_cyan;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = (i as f32) * FRAC_PI_2 + 0.8 + coast * 1.2;
                let r = lerp(1.60, 1.98, coast);
                prop.pos_m = [ang.cos() * r, 0.0, ang.sin() * r * 0.62];
                prop.rot_euler_rad = [0.0, t * TAU * 3.0 + i as f32, 0.35];
            }
            f.dummy.pos_m = [lerp(1.48, 2.06, coast), 0.0, (1.0 - coast) * 0.35];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 3.0, -coast * 1.52];
            f.dummy.panicked = true;
        }
    }
}

/// 83. `HardLightPaws` — 3 solid glowing cyan Tron light-wall segments (`sticky_nodes[0..3]`,
/// grounded `y = 0`) laid on a camera-facing diagonal so all 3 form a broadside glowing ribbon
/// wall clotheslining & rebounding the dummy while the ferret clears cleanly left.
fn eval_hard_light_paws(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let tron_cyan = GearKind::HardLightPaws.accent_rgb();
    let wall_slots = [
        [0.36_f32, 0.0_f32, -0.34_f32],
        [0.06_f32, 0.0_f32, 0.0_f32],
        [-0.24_f32, 0.0_f32, 0.34_f32],
    ];
    f.props = right_side_rest_props();
    match phase {
        0 => {
            let cut = smoothstep(t);
            f.ferret_pos_m = [lerp(-1.05, 0.36, cut), 0.0, lerp(-0.56, -0.34, cut)];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.16;
            f.ferret_anim_input.horiz_speed_mps = 16.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: t > 0.35,
                pos_m: wall_slots[0],
                scale: lerp(0.25, 1.0, ((t - 0.35) / 0.65).clamp(0.0, 1.0)),
                pulse_t: t,
                color_rgb: tron_cyan,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [f.ferret_pos_m[0], 0.08, f.ferret_pos_m[2]];
            f.vfx.ring_radius_m = 0.48;
            f.vfx.ring_color_rgb = tron_cyan;
            f.dummy.pos_m = [1.46, 0.0, 0.0];
        }
        1 => {
            // Zip along the diagonal laying all 3 glowing Tron walls by t = 0.20, then clear left!
            if t < 0.16 {
                let u = smoothstep(t / 0.16);
                f.ferret_pos_m = [lerp(0.36, -0.34, u), 0.0, lerp(-0.34, 0.40, u)];
                f.ferret_yaw_rad = (-0.70_f32).atan2(0.74);
                f.ferret_anim_input.horiz_speed_mps = 20.0;
                f.ferret_anim_input.is_sprinting = true;
            } else if t < 0.30 {
                let u = smoothstep((t - 0.16) / 0.14);
                f.ferret_pos_m = [lerp(-0.34, -0.98, u), 0.0, 0.40];
                f.ferret_yaw_rad = -FRAC_PI_2;
                f.ferret_anim_input.horiz_speed_mps = 18.0;
                f.ferret_anim_input.is_sprinting = true;
            } else {
                let pose_u = smoothstep(((t - 0.30) / 0.18).clamp(0.0, 1.0));
                f.ferret_pos_m = [-0.98, 0.0, 0.40];
                f.ferret_yaw_rad = lerp(-FRAC_PI_2, FRAC_PI_2 - 0.22, pose_u);
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                let spawn_t = (i as f32) * 0.06;
                if t >= spawn_t {
                    let s = lerp(0.25, 1.0, ease_out(((t - spawn_t) / 0.08).clamp(0.0, 1.0)));
                    f.vfx.sticky_nodes[i] = PreviewStickyPose {
                        visible: true,
                        pos_m: wall_slots[i],
                        scale: s,
                        pulse_t: (t * 8.0 + i as f32).sin() * 0.5 + 0.5,
                        color_rgb: tron_cyan,
                    };
                }
            }
            let hit_frac = 0.28_f32;
            if t < hit_frac {
                let charge = (t / hit_frac).clamp(0.0, 1.0);
                f.dummy.pos_m = [
                    lerp(1.46, 0.36, charge),
                    (charge * TAU * 2.0).sin().abs() * 0.08,
                    0.0,
                ];
                f.dummy.lean_rad = 0.30;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    prop.pos_m = [
                        lerp(base[0], 0.42 + (i as f32) * 0.10, charge),
                        0.12 * (charge * PI).sin(),
                        base[2],
                    ];
                }
            } else {
                let reb = ease_out(((t - hit_frac) / (1.0 - hit_frac)).clamp(0.0, 1.0));
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.16, 0.55, 0.0];
                f.vfx.ring_radius_m = lerp(0.24, 1.72, reb);
                f.vfx.ring_color_rgb = tron_cyan;
                f.camera_shake_m = shake_pulse(reb, 0.08);
                f.dummy.pos_m = [lerp(0.36, 1.84, reb), (reb * PI).sin() * 1.02, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -reb * 2.6];
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        lerp(0.42 + (i as f32) * 0.10, base[0] + 0.65, reb),
                        (reb * PI).sin() * 0.88,
                        base[2] + side * reb * 0.42,
                    ];
                    prop.rot_euler_rad = [reb * 7.2, i as f32, -reb * 6.5];
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.14, 0.56, 0.0],
                    color_rgb: tron_cyan,
                    count: 18,
                    speed_mps: 5.0,
                    size_m: 0.12,
                });
            }
        }
        _ => {
            f.ferret_pos_m = [-0.98, 0.0, 0.40];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.22;
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: wall_slots[i],
                    scale: 1.0,
                    pulse_t: 0.35 + (t * 6.0 + i as f32).sin() * 0.2,
                    color_rgb: tron_cyan,
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.65, 0.0, base[2] + side * 0.42];
                prop.rot_euler_rad = [1.4, i as f32, -1.3];
            }
            f.dummy.pos_m = [1.84, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 84. `SharkChompSlippers` — low dorsal-fin belly-skim lunge across the studio + plush shark
/// ankle chomp launching dummy & props sideways.
fn eval_shark_chomp_slippers(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let shark_blue = GearKind::SharkChompSlippers.accent_rgb();
    let foam = [0.70, 0.96, 1.0];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.08, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.26, 0.0, (t * TAU * 1.5).sin() * 0.22];
            f.ferret_yaw_rad = FRAC_PI_2 - (t * TAU * 1.5).cos() * 0.22;
            f.ferret_anim_input.is_crouching = true;
            f.ferret_anim_input.in_water = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.26, 0.06, f.ferret_pos_m[2]];
            f.vfx.ring_radius_m = lerp(0.32, 0.82, t);
            f.vfx.ring_color_rgb = foam;
        }
        1 => {
            let skim = ease_out(t);
            let fx = lerp(-1.26, 0.90, skim);
            f.ferret_pos_m = [fx, 0.04, (t * PI * 2.0).sin() * 0.14];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.in_water = true;
            f.ferret_anim_input.is_swim_boosting = true;
            f.ferret_anim_input.horiz_speed_mps = 19.0;
            f.ferret_anim_input.attack_timer_secs = if t > 0.55 { 0.35 } else { 0.0 };
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [fx - 0.34, 0.18, f.ferret_pos_m[2]];
            f.vfx.cone_dir = [-1.0, 0.06, 0.0];
            f.vfx.cone_length_m = 1.25;
            f.vfx.cone_radius_m = 0.44;
            f.vfx.cone_color_rgb = foam;
            let chomp = ((t - 0.56) / 0.44).clamp(0.0, 1.0);
            if chomp > 0.0 {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.98, 0.24, 0.0];
                f.vfx.ring_radius_m = lerp(0.28, 1.78, ease_out(chomp));
                f.vfx.ring_color_rgb = shark_blue;
                f.camera_shake_m = shake_pulse(chomp, 0.075);
                f.dummy.pos_m = [
                    1.08 + ease_out(chomp) * 0.84,
                    (chomp * PI).sin() * 1.18,
                    ease_out(chomp) * 0.42,
                ];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -chomp * 2.7];
                f.dummy.panicked = true;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.95, 0.18, 0.0],
                    color_rgb: foam,
                    count: 16,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let u = ((t - 0.20 - (i as f32) * 0.09) / 0.62).clamp(0.0, 1.0);
                prop.pos_m = [
                    base[0] + u * 0.52,
                    (u * PI).sin() * 0.84,
                    base[2] + side * u * 0.62,
                ];
                prop.rot_euler_rad = [u * 6.4, i as f32, side * u * 5.8];
            }
        }
        _ => {
            let turn = smoothstep(t);
            f.ferret_pos_m = [lerp(0.90, 0.35, turn), 0.0, (t * PI).sin() * 0.28];
            f.ferret_yaw_rad = lerp(FRAC_PI_2, -0.35, turn);
            f.ferret_anim_input.dook_timer_secs = 0.42;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.10, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.85, 1.95, ease_out(t));
            f.vfx.ring_color_rgb = foam;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.08, 0.36, 0.0],
                    color_rgb: foam,
                    count: 18,
                    speed_mps: 5.0,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.52, 0.0, base[2] + side * 0.62];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.2];
            }
            f.dummy.pos_m = [1.92, 0.0, 0.42];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 85. `JackInBoxClogs` — springy coiled toy-box windup enticing the dummy closer, erupting into
/// a surprise `0.98 m <= 1.00 m` *BOING!* uppercut shockwave!
fn eval_jack_in_box_clogs(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let toy_red = GearKind::JackInBoxClogs.accent_rgb();
    let gold = [1.0, 0.84, 0.18];
    match phase {
        0 => {
            let creep = smoothstep(t);
            f.ferret_pos_m = [0.0, 0.0, 0.0];
            f.ferret_yaw_rad = 0.32;
            f.ferret_roll_rad = (t * TAU * 3.0).sin() * 0.20;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(1.18, 0.30, creep);
            f.vfx.ring_color_rgb = gold;
            // Curious bystander leans in right over the coiled toy box!
            f.dummy.pos_m = [lerp(1.26, 0.74, creep), 0.0, 0.0];
            f.dummy.lean_rad = 0.28 * creep;
        }
        1 => {
            // Surprise BOING uppercut peaking at 0.98 m (safely inside PREVIEW_MAX_FERRET_Y_M)!
            let y = (t * PI).sin() * 0.98;
            f.ferret_pos_m = [0.0, y, 0.0];
            f.ferret_yaw_rad = 0.32 + t * TAU;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.air_flipped = t > 0.18 && t < 0.74;
            f.ferret_anim_input.vert_vel_mps = (t * PI).cos() * 13.0;
            f.ferret_anim_input.dook_timer_secs = 0.60;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 2.20, ease_out(t));
            f.vfx.ring_color_rgb = toy_red;
            f.camera_shake_m = shake_pulse(t, 0.09);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.36, 0.0],
                    color_rgb: gold,
                    count: 24,
                    speed_mps: 6.0,
                    size_m: 0.14,
                });
            }
            let launch = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + launch * 0.68),
                    (t * PI).sin() * 1.38,
                    base[2] * (1.0 + launch * 0.68),
                ];
                prop.rot_euler_rad = [t * 9.0, i as f32, -t * 8.0];
            }
            f.dummy.pos_m = [lerp(0.74, 1.72, launch), (t * PI).sin() * 1.46, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * TAU * 1.4];
            f.dummy.panicked = true;
        }
        _ => {
            // Springy decreasing rebounds on touchdown!
            let hop = (t * PI * 2.0).sin().abs() * (1.0 - t) * 0.36;
            f.ferret_pos_m = [0.0, hop, 0.0];
            f.ferret_yaw_rad = 0.28;
            f.ferret_anim_input.on_floor = hop < 0.04;
            f.ferret_anim_input.just_landed_speed_mps = if entered { 14.0 } else { 0.0 };
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.68, 0.0, base[2] * 1.68];
                prop.rot_euler_rad = [1.4, i as f32, -1.3];
            }
            f.dummy.pos_m = [1.72, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 86. `WaffleIronStompers` — stomps dummy & props 2D-flat (`dummy.scale = 0.45`) and launches a
/// spinning golden waffle `projectile` across the studio.
fn eval_waffle_iron_stompers(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let waffle_gold = GearKind::WaffleIronStompers.accent_rgb();
    let butter = [1.0, 0.90, 0.42];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [0.96, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-0.90, (t * PI).sin() * 0.26, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.on_floor = t < 0.25 || t > 0.85;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.90, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.82, 0.34, t);
            f.vfx.ring_color_rgb = waffle_gold;
        }
        1 => {
            let stomp_t = 0.34_f32;
            if t < stomp_t {
                let u = (t / stomp_t).clamp(0.0, 1.0);
                f.ferret_pos_m = [lerp(-0.90, 0.44, u), (u * PI).sin() * 0.78, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2;
                f.ferret_anim_input.on_floor = false;
            } else {
                let u = ease_out(((t - stomp_t) / (1.0 - stomp_t)).clamp(0.0, 1.0));
                f.ferret_pos_m = [0.44, 0.0, 0.0];
                f.ferret_yaw_rad = FRAC_PI_2;
                f.ferret_anim_input.just_landed_speed_mps =
                    if t < stomp_t + 0.08 { 17.0 } else { 0.0 };
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.44, 0.10, 0.0];
                f.vfx.ring_radius_m = lerp(0.30, 1.95, u);
                f.vfx.ring_color_rgb = waffle_gold;
                f.camera_shake_m = shake_pulse(u, 0.09);
                // Flatten dummy to 0.45 scale and props to 0.48 scale!
                let sq = (u * 3.0).min(1.0);
                f.dummy.scale = lerp(1.0, WAFFLE_FLATTEN_DUMMY_SCALE, sq);
                f.dummy.pos_m = [0.96, 0.0, 0.0];
                f.dummy.panicked = true;
                for prop in &mut f.props {
                    prop.scale = lerp(1.0, WAFFLE_FLATTEN_PROP_SCALE, sq);
                }
                // Launch spinning golden waffle projectile across the right side!
                f.vfx.projectile_visible = true;
                f.vfx.projectile_pos_m = [
                    lerp(0.56, 1.98, u),
                    0.46 + (u * PI).sin() * 0.46,
                    (u * TAU).sin() * 0.24,
                ];
                f.vfx.projectile_radius_m = 0.20;
                f.vfx.projectile_color_rgb = waffle_gold;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.84, 0.20, 0.0],
                    color_rgb: butter,
                    count: 14,
                    speed_mps: 4.0,
                    size_m: 0.11,
                });
            }
        }
        _ => {
            let hop_back = smoothstep(t);
            f.ferret_pos_m = [lerp(0.44, -0.42, hop_back), (t * PI).sin() * 0.22, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.22;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.68, 0.34, 0.0],
                    color_rgb: waffle_gold,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.13,
                });
            }
            f.dummy.pos_m = [0.96, (t * 14.0).sin().abs() * 0.05, 0.0];
            f.dummy.scale = WAFFLE_FLATTEN_DUMMY_SCALE;
            f.dummy.lean_rad = (t * 10.0).sin() * 0.24;
            f.dummy.panicked = true;
            for prop in &mut f.props {
                prop.scale = WAFFLE_FLATTEN_PROP_SCALE;
            }
            f.vfx.projectile_visible = t < 0.72;
            f.vfx.projectile_pos_m = [lerp(1.98, 2.38, t), lerp(0.46, 0.16, t), 0.10];
            f.vfx.projectile_radius_m = 0.20;
            f.vfx.projectile_color_rgb = waffle_gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.96, 0.08, 0.0];
            f.vfx.ring_radius_m = 0.72 + (t * 10.0).sin().abs() * 0.16;
            f.vfx.ring_color_rgb = butter;
        }
    }
}

/// 87. `DadSocksSandals` — power-stride blasts messy clutter into an immaculate straight row while
/// the bystander recoils in sheer dad-joke cringe!
fn eval_dad_socks_sandals(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let sandal_brown = GearKind::DadSocksSandals.accent_rgb();
    let lawn_green = [0.32, 0.84, 0.30];
    let messy_rest = [
        [0.34_f32, 0.0_f32, 0.64_f32],
        [0.86_f32, 0.0_f32, -0.56_f32],
        [0.52_f32, 0.0_f32, -0.22_f32],
        [1.18_f32, 0.0_f32, 0.44_f32],
    ];
    let neat_row = [
        [0.88_f32, 0.0_f32, -0.54_f32],
        [0.88_f32, 0.0_f32, -0.18_f32],
        [0.88_f32, 0.0_f32, 0.18_f32],
        [0.88_f32, 0.0_f32, 0.54_f32],
    ];
    for (i, prop) in f.props.iter_mut().enumerate() {
        prop.pos_m = messy_rest[i];
        prop.rot_euler_rad = [0.42, i as f32 * 1.1, -0.36];
    }
    f.dummy.pos_m = [1.26, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.18, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = -0.10 * t;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.18, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.84, 0.36, t);
            f.vfx.ring_color_rgb = sandal_brown;
        }
        1 => {
            let stride = ease_out(t);
            let fx = lerp(-1.18, -0.14, stride);
            f.ferret_pos_m = [fx, (t * PI * 3.0).sin().abs() * 0.09, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.horiz_speed_mps = 10.5;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [fx + 0.36, 0.34, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = lerp(0.75, 2.20, stride);
            f.vfx.cone_radius_m = 0.76;
            f.vfx.cone_color_rgb = lawn_green;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.88, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.55, stride);
            f.vfx.ring_color_rgb = sandal_brown;
            f.camera_shake_m = shake_pulse(t, 0.055);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.25, 0.34, 0.0],
                    color_rgb: lawn_green,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            // All 4 messy props snap cleanly upright into one immaculate straight row!
            for (i, prop) in f.props.iter_mut().enumerate() {
                let p_lerp = lerp_vec3(messy_rest[i], neat_row[i], stride);
                prop.pos_m = [p_lerp[0], (t * PI).sin() * 0.34, p_lerp[2]];
                prop.rot_euler_rad = [
                    lerp(0.42, 0.0, stride),
                    lerp(i as f32 * 1.1, 0.0, stride),
                    lerp(-0.36, 0.0, stride),
                ];
            }
            // Bystander recoils backward in visceral dad-joke cringe!
            f.dummy.pos_m = [lerp(1.26, 1.84, stride), (t * TAU).sin().abs() * 0.14, 0.0];
            f.dummy.lean_rad = -0.82 * stride;
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_pos_m = [-0.14, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.16;
            f.ferret_pitch_rad = (t * TAU).sin() * 0.12;
            for (i, prop) in f.props.iter_mut().enumerate() {
                prop.pos_m = neat_row[i];
                prop.rot_euler_rad = [0.0, 0.0, 0.0];
            }
            let flop = ease_out(t);
            f.dummy.pos_m = [1.84 + flop * 0.10, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -lerp(0.82, 1.55, flop)];
            f.dummy.panicked = true;
        }
    }
}

/// 88. `WetCementBoots` — 2 grounded grey wet-cement puddles (`sticky_nodes[0..2]`) locking the
/// dummy's ankles solid before a stiff-as-a-board timber-fall faceplant.
fn eval_wet_cement_boots(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let cement = GearKind::WetCementBoots.accent_rgb();
    let puddle_a = [0.34_f32, 0.0_f32, 0.32_f32];
    let puddle_b = [0.96_f32, 0.0_f32, 0.0_f32];
    f.props = right_side_rest_props();
    match phase {
        0 => {
            let stomp = smoothstep(t);
            f.ferret_pos_m = [
                lerp(-0.62, 0.16, stomp),
                (t * PI * 2.0).sin().abs() * 0.24,
                0.0,
            ];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: puddle_a,
                scale: lerp(0.22, 1.04, ease_out((t * 1.6).min(1.0))),
                pulse_t: 1.0,
                color_rgb: cement,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: t > 0.35,
                pos_m: puddle_b,
                scale: lerp(0.22, 1.08, ease_out(((t - 0.35) / 0.65).clamp(0.0, 1.0))),
                pulse_t: 1.0,
                color_rgb: cement,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [puddle_b[0], 0.06, puddle_b[2]];
            f.vfx.ring_radius_m = lerp(0.24, 0.92, stomp);
            f.vfx.ring_color_rgb = cement;
            f.dummy.pos_m = [1.54, 0.0, 0.0];
        }
        1 => {
            f.ferret_pos_m = [-0.94, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            let step_t = 0.34_f32;
            let cure = ((t - step_t) / (1.0 - step_t)).clamp(0.0, 1.0);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: puddle_a,
                scale: 1.04,
                pulse_t: 1.0 - cure,
                color_rgb: cement,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: puddle_b,
                scale: 1.08,
                pulse_t: 1.0 - cure,
                color_rgb: cement,
            };
            if t < step_t {
                let walk = (t / step_t).clamp(0.0, 1.0);
                f.dummy.pos_m = [
                    lerp(1.54, puddle_b[0], walk),
                    (walk * TAU).sin().abs() * 0.07,
                    0.0,
                ];
            } else {
                // Ankles cast solid in concrete — dummy strains & rocks wildly in place!
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [puddle_b[0], 0.08, 0.0];
                f.vfx.ring_radius_m = lerp(0.26, 1.18, ease_out(cure));
                f.vfx.ring_color_rgb = [0.76, 0.78, 0.80];
                f.dummy.pos_m = [puddle_b[0], 0.0, 0.0];
                f.dummy.lean_rad = (cure * 22.0).sin() * 0.36;
                f.dummy.panicked = true;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [puddle_b[0], 0.16, 0.0],
                    color_rgb: cement,
                    count: 16,
                    speed_mps: 3.4,
                    size_m: 0.12,
                });
            }
            f.props[0].pos_m = [puddle_a[0], 0.0, puddle_a[2]];
        }
        _ => {
            // TIMBER!! Stiff-legged concrete-booted bystander tips cleanly face-first!
            f.ferret_pos_m = [-0.94, (t * TAU).sin().abs() * 0.10, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.18;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: puddle_a,
                scale: 1.04,
                pulse_t: 0.0,
                color_rgb: cement,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: puddle_b,
                scale: 1.08,
                pulse_t: 0.0,
                color_rgb: cement,
            };
            let fall = (t / 0.56).clamp(0.0, 1.0);
            let tilt = fall * fall * 1.54;
            f.dummy.pos_m = [puddle_b[0], 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, tilt];
            f.dummy.panicked = true;
            if t >= 0.54 {
                let thud = ((t - 0.54) / 0.46).clamp(0.0, 1.0);
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [puddle_b[0] - 0.42, 0.08, 0.0];
                f.vfx.ring_radius_m = lerp(0.24, 1.58, ease_out(thud));
                f.vfx.ring_color_rgb = cement;
                f.camera_shake_m = shake_pulse(thud, 0.085);
                for (i, prop) in f.props.iter_mut().enumerate().skip(1) {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    prop.pos_m = [base[0] + thud * 0.24, (thud * PI).sin() * 0.44, base[2]];
                    prop.rot_euler_rad = [thud * 4.0, i as f32, -thud * 3.5];
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [puddle_b[0] - 0.35, 0.18, 0.0],
                    color_rgb: [0.78, 0.80, 0.82],
                    count: 18,
                    speed_mps: 4.2,
                    size_m: 0.12,
                });
            }
            f.props[0].pos_m = [puddle_a[0], 0.0, puddle_a[2]];
        }
    }
}

/// 89. `DiggingPaws` — ferret faces left and rapidly back-kicks 3 flying dirt clods
/// (`sticky_nodes[0..3]`) backward (`+X`) straight into all 4 props & the dummy.
fn eval_digging_paws(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let dirt = [0.46, 0.30, 0.16];
    let turf_green = GearKind::DiggingPaws.accent_rgb();
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.18, 0.0, 0.0];
    let kick_origin = [-0.60_f32, 0.22_f32, 0.0_f32];
    match phase {
        0 => {
            // Turn rear toward targets & sink garden claws into the turf!
            f.ferret_pos_m = [-0.90, 0.0, 0.0];
            f.ferret_yaw_rad = -FRAC_PI_2;
            f.ferret_pitch_rad = 0.24 * t;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.88, 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 0.68, t);
            f.vfx.ring_color_rgb = turf_green;
        }
        1 => {
            // Frenzied digging back-kick spraying 3 staggered airborne dirt clods toward +X!
            f.ferret_pos_m = [-0.90, (t * TAU * 4.5).sin().abs() * 0.14, 0.0];
            f.ferret_yaw_rad = -FRAC_PI_2;
            f.ferret_pitch_rad = 0.28 + (t * TAU * 4.5).sin() * 0.10;
            f.ferret_anim_input.horiz_speed_mps = 16.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = kick_origin;
            f.vfx.cone_dir = [0.95, 0.30, 0.0];
            f.vfx.cone_length_m = 1.65;
            f.vfx.cone_radius_m = 0.56;
            f.vfx.cone_color_rgb = dirt;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: kick_origin,
                    color_rgb: dirt,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            let clod_targets = [
                [0.48_f32, 0.30_f32, 0.44_f32],
                [1.16_f32, 0.58_f32, 0.0_f32],
                [0.84_f32, 0.32_f32, -0.44_f32],
            ];
            for i in 0..PREVIEW_STICKY_COUNT {
                let u = (t * 1.85 + (i as f32) * 0.33).fract();
                let target = clod_targets[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        lerp(kick_origin[0], target[0], u),
                        lerp(kick_origin[1], target[1], u) + (u * PI).sin() * 0.58,
                        lerp(kick_origin[2], target[2], u),
                    ],
                    scale: 0.92 + (i as f32) * 0.10,
                    pulse_t: u,
                    color_rgb: dirt,
                };
            }
            let pelt = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + pelt * 0.58,
                    (t * PI * 2.0 + i as f32).sin().abs() * 0.62,
                    base[2] + side * pelt * 0.34,
                ];
                prop.rot_euler_rad = [t * 7.2, i as f32, side * t * 6.0];
            }
            f.dummy.pos_m = [1.18 + pelt * 0.58, (t * PI * 2.0).sin().abs() * 0.52, 0.0];
            f.dummy.lean_rad = -0.52 * pelt;
            f.dummy.panicked = true;
        }
        _ => {
            let finish = ease_out(t);
            f.ferret_pos_m = [-0.90, 0.0, 0.0];
            f.ferret_yaw_rad = lerp(-FRAC_PI_2, FRAC_PI_2 - 0.35, smoothstep(t));
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.26, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.72, finish);
            f.vfx.ring_color_rgb = dirt;
            f.camera_shake_m = shake_pulse(t, 0.06);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.35, 0.45, 0.0],
                    color_rgb: dirt,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.12,
                });
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                let x = 1.15 + (i as f32) * 0.24 + finish * 0.32;
                let z = (i as f32 - 1.0) * 0.36;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t < 0.85,
                    pos_m: [x, (1.0 - finish) * 0.52, z],
                    scale: 0.88,
                    pulse_t: 0.1,
                    color_rgb: dirt,
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.58 + finish * 0.24, 0.0, base[2] + side * 0.34];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.3];
            }
            f.dummy.pos_m = [1.76 + finish * 0.24, (t * PI).sin() * 0.48, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -lerp(0.52, 1.55, finish)];
            f.dummy.panicked = true;
        }
    }
}

// ---------------------------------------------------------------------------
// Hand Wearables (indices 90..100) — all preserve `gear_attack_timer_secs = 0.0`
// ---------------------------------------------------------------------------

/// 90. `BoomerangDisc` — gleaming boomerang disc (`sticky_nodes[0]`, centered at origin)
/// ricocheting cleanly across all 4 props & the target dummy before curving back into paw.
fn eval_boomerang_disc(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let hero_blue = GearKind::BoomerangDisc.accent_rgb();
    let star_gold = [1.0, 0.84, 0.20];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.34, 0.0, 0.10];
    let hand_pos = [-0.78_f32, 0.50_f32, 0.0_f32];
    let waypoints = [
        hand_pos,
        [RIGHT_SIDE_PROP_REST[0][0], 0.46, RIGHT_SIDE_PROP_REST[0][2]],
        [RIGHT_SIDE_PROP_REST[1][0], 0.48, RIGHT_SIDE_PROP_REST[1][2]],
        [RIGHT_SIDE_PROP_REST[2][0], 0.50, RIGHT_SIDE_PROP_REST[2][2]],
        [RIGHT_SIDE_PROP_REST[3][0], 0.52, RIGHT_SIDE_PROP_REST[3][2]],
        [1.34, 0.62, 0.10],
    ];
    match phase {
        0 => {
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35 * (t * PI).sin();
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [
                    hand_pos[0] - 0.10 * (t * PI).sin(),
                    hand_pos[1],
                    -0.14 * (t * PI).sin(),
                ],
                scale: 1.0,
                pulse_t: t * 0.4,
                color_rgb: hero_blue,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = hand_pos;
            f.vfx.ring_radius_m = lerp(0.56, 0.24, t);
            f.vfx.ring_color_rgb = star_gold;
        }
        1 => {
            // Piecewise-linear 5-bounce ricochet chain: hand -> prop0..3 -> dummy!
            let seg_count = 5_usize;
            let scaled = (t * seg_count as f32).min(seg_count as f32 - 1e-4);
            let seg = scaled as usize;
            let seg_u = scaled - seg as f32;
            let disc_pos = lerp_vec3(waypoints[seg], waypoints[seg + 1], seg_u);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: disc_pos,
                scale: 1.04,
                pulse_t: (t * 14.0).fract(),
                color_rgb: hero_blue,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = waypoints[seg + 1];
            f.vfx.ring_radius_m = lerp(0.18, 0.84, ease_out(seg_u));
            f.vfx.ring_color_rgb = if seg % 2 == 0 { star_gold } else { hero_blue };
            f.camera_shake_m = shake_pulse(seg_u, 0.04);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: hand_pos,
                    color_rgb: hero_blue,
                    count: 16,
                    speed_mps: 4.8,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit_start = (i as f32 + 0.85) / seg_count as f32;
                let u = ((t - hit_start) / (1.0 - hit_start).max(0.15)).clamp(0.0, 1.0);
                if u > 0.0 {
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        base[0] + ease_out(u) * 0.42,
                        (u * PI).sin() * 0.82,
                        base[2] + side * ease_out(u) * 0.44,
                    ];
                    prop.rot_euler_rad = [u * 8.0, i as f32, side * u * 7.2];
                }
            }
            let d_u = ((t - 0.82) / 0.18).clamp(0.0, 1.0);
            if d_u > 0.0 {
                f.dummy.pos_m = [1.34 + d_u * 0.42, (d_u * PI).sin() * 0.65, 0.10];
                f.dummy.lean_rad = -0.68 * d_u;
                f.dummy.panicked = true;
            }
        }
        _ => {
            // Sweeping curved return straight back into the ferret's outstretched paw!
            let ret = smoothstep(t);
            let mut pos = lerp_vec3(waypoints[5], hand_pos, ret);
            pos[2] -= (ret * PI).sin() * 0.64;
            pos[1] += (ret * PI).sin() * 0.22;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: pos,
                scale: 1.0,
                pulse_t: 1.0 - ret,
                color_rgb: hero_blue,
            };
            f.vfx.ring_visible = t > 0.72;
            f.vfx.ring_center_m = hand_pos;
            f.vfx.ring_radius_m = lerp(0.18, 0.92, ((t - 0.72) / 0.28).clamp(0.0, 1.0));
            f.vfx.ring_color_rgb = star_gold;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: waypoints[5],
                    color_rgb: star_gold,
                    count: 18,
                    speed_mps: 5.2,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.42, 0.0, base[2] + side * 0.44];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.2];
            }
            let d_settle = ease_out(t);
            f.dummy.pos_m = [1.76 + d_settle * 0.24, (1.0 - d_settle) * 0.42, 0.10];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -lerp(0.68, 1.55, d_settle)];
            f.dummy.panicked = true;
        }
    }
}

/// 91. `HyperWinchCoupler` — taut glowing plasma `tether` linking a prop and the dummy, violently
/// reeling both straight into each other in a midair high-voltage clonk!
fn eval_hyper_winch_coupler(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let plasma = GearKind::HyperWinchCoupler.accent_rgb();
    let spark_white = [0.84, 0.98, 1.0];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.28, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    let start_prop = [0.16_f32, 0.0_f32, 0.56_f32];
    let start_dummy = [1.38_f32, 0.0_f32, -0.44_f32];
    let clash_pt = [0.76_f32, 0.48_f32, 0.06_f32];
    f.props[0].pos_m = start_prop;
    f.dummy.pos_m = start_dummy;
    match phase {
        0 => {
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.82, 0.46, 0.0];
            f.vfx.beam_end_m = if t < 0.50 {
                [start_prop[0], 0.34, start_prop[2]]
            } else {
                [start_dummy[0], 0.54, start_dummy[2]]
            };
            f.vfx.beam_radius_m = 0.036;
            f.vfx.beam_color_rgb = plasma;
            f.vfx.tether_visible = t > 0.55;
            f.vfx.tether_start_m = [start_prop[0], 0.34, start_prop[2]];
            f.vfx.tether_end_m = [start_dummy[0], 0.54, start_dummy[2]];
            f.vfx.tether_color_rgb = plasma;
        }
        1 => {
            let slam_frac = 0.66_f32;
            if t < slam_frac {
                let reel = (t / slam_frac).clamp(0.0, 1.0);
                let accel = reel * reel;
                let pa = lerp_vec3(
                    start_prop,
                    [clash_pt[0] - 0.12, clash_pt[1], clash_pt[2] + 0.08],
                    accel,
                );
                let pb = lerp_vec3(
                    start_dummy,
                    [clash_pt[0] + 0.12, clash_pt[1] - 0.14, clash_pt[2] - 0.08],
                    accel,
                );
                f.props[0].pos_m = pa;
                f.props[0].rot_euler_rad = [accel * 5.0, 0.4, -accel * 4.0];
                f.dummy.pos_m = pb;
                f.dummy.lean_rad = 0.55 * accel;
                f.dummy.panicked = true;
                f.vfx.tether_visible = true;
                f.vfx.tether_start_m = [pa[0], pa[1] + 0.24, pa[2]];
                f.vfx.tether_end_m = [pb[0], pb[1] + 0.48, pb[2]];
                f.vfx.tether_color_rgb = plasma;
            } else {
                let reb = ease_out(((t - slam_frac) / (1.0 - slam_frac)).clamp(0.0, 1.0));
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = clash_pt;
                f.vfx.ring_radius_m = lerp(0.24, 1.98, reb);
                f.vfx.ring_color_rgb = plasma;
                f.camera_shake_m = shake_pulse(reb, 0.095);
                f.props[0].pos_m = [
                    clash_pt[0] - 0.12 - reb * 0.72,
                    clash_pt[1] + (reb * PI).sin() * 0.48 - reb * 0.44,
                    clash_pt[2] + reb * 0.56,
                ];
                f.props[0].rot_euler_rad = [5.0 + reb * 8.0, 1.0, -4.0 - reb * 7.5];
                f.dummy.pos_m = [
                    clash_pt[0] + 0.12 + reb * 1.02,
                    clash_pt[1] + (reb * PI).sin() * 0.56 - reb * 0.42,
                    clash_pt[2] - reb * 0.42,
                ];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -reb * 2.8];
                f.dummy.panicked = true;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.74, 0.46, 0.0],
                    color_rgb: plasma,
                    count: 14,
                    speed_mps: 4.2,
                    size_m: 0.11,
                });
            }
        }
        _ => {
            let scatter = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [clash_pt[0], 0.14, clash_pt[2]];
            f.vfx.ring_radius_m = lerp(0.80, 2.05, scatter);
            f.vfx.ring_color_rgb = plasma;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: clash_pt,
                    color_rgb: spark_white,
                    count: 24,
                    speed_mps: 6.0,
                    size_m: 0.13,
                });
            }
            f.props[0].pos_m = [-0.08 - scatter * 0.18, 0.0, 0.64];
            f.props[0].rot_euler_rad = [1.5, 1.0, -1.4];
            for (i, prop) in f.props.iter_mut().enumerate().skip(1) {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + scatter * 0.42,
                    (t * PI).sin() * 0.45,
                    base[2] + side * scatter * 0.34,
                ];
                prop.rot_euler_rad = [t * 5.0, i as f32, side * t * 4.5];
            }
            f.dummy.pos_m = [1.90 + scatter * 0.14, 0.0, -0.36];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 92. `HeliumBalloonBunch` — 3 glossy colorful helium balloons (`sticky_nodes[0..3]`, string base
/// `y = 0`) lifting prop 0, dummy, and prop 1 serenely skyward with real buoyancy sway.
fn eval_helium_balloon_bunch(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let balloon_colors = [[0.98, 0.26, 0.40], [0.20, 0.78, 0.98], [0.99, 0.84, 0.18]];
    f.props = right_side_rest_props();
    let p0_rest = [0.28_f32, 0.0_f32, 0.46_f32];
    let p1_rest = [0.76_f32, 0.0_f32, -0.44_f32];
    let dummy_rest = [1.08_f32, 0.0_f32, 0.06_f32];
    f.props[0].pos_m = p0_rest;
    f.props[1].pos_m = p1_rest;
    f.dummy.pos_m = dummy_rest;
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            let tie = smoothstep(t);
            f.ferret_pos_m = [lerp(-1.18, -0.68, tie), 0.0, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.72, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.38, tie);
            f.vfx.ring_color_rgb = balloon_colors[0];
            let anchors = [
                [p0_rest[0], 0.22, p0_rest[2]],
                [dummy_rest[0], 0.62, dummy_rest[2]],
                [p1_rest[0], 0.22, p1_rest[2]],
            ];
            for i in 0..PREVIEW_STICKY_COUNT {
                let s = lerp(0.20, 1.0, ((t - (i as f32) * 0.15) / 0.55).clamp(0.0, 1.0));
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t >= (i as f32) * 0.15,
                    pos_m: anchors[i],
                    scale: s.max(0.20),
                    pulse_t: t,
                    color_rgb: balloon_colors[i],
                };
            }
        }
        1 => {
            // Serene skyward buoyancy lift!
            let lift = smoothstep(t);
            f.ferret_pos_m = [lerp(-0.68, -1.10, lift), 0.0, 0.0];
            f.ferret_pitch_rad = -0.22 * lift;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.82, 0.65, 0.0],
                    color_rgb: balloon_colors[1],
                    count: 16,
                    speed_mps: 3.4,
                    size_m: 0.11,
                });
            }
            let y0 = lerp(0.0, 1.12, lift) + (t * 4.2).sin() * 0.05;
            let yd = lerp(0.0, 1.18, lift) + (t * 3.8 + 1.0).sin() * 0.06;
            let y1 = lerp(0.0, 1.06, lift) + (t * 4.5 + 2.0).sin() * 0.05;
            let sway0 = (t * 3.6).sin() * 0.12;
            let swayd = (t * 3.2 + 0.8).sin() * 0.14;
            let sway1 = (t * 3.9 + 1.7).sin() * 0.12;

            f.props[0].pos_m = [p0_rest[0] + sway0, y0, p0_rest[2]];
            f.props[0].rot_euler_rad = [0.22 * sway0, t * 2.0, -0.20 * sway0];
            f.props[1].pos_m = [p1_rest[0] + sway1, y1, p1_rest[2]];
            f.props[1].rot_euler_rad = [-0.20 * sway1, -t * 1.8, 0.22 * sway1];
            f.dummy.pos_m = [dummy_rest[0] + swayd, yd, dummy_rest[2]];
            f.dummy.rot_euler_rad = [
                0.16,
                -FRAC_PI_2 + (t * 3.5).sin() * 0.55,
                (t * 5.0).sin() * 0.22,
            ];
            f.dummy.panicked = true;

            let anchors = [
                [
                    f.props[0].pos_m[0],
                    f.props[0].pos_m[1] + 0.20,
                    f.props[0].pos_m[2],
                ],
                [f.dummy.pos_m[0], f.dummy.pos_m[1] + 0.58, f.dummy.pos_m[2]],
                [
                    f.props[1].pos_m[0],
                    f.props[1].pos_m[1] + 0.20,
                    f.props[1].pos_m[2],
                ],
            ];
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: anchors[i],
                    scale: 1.04,
                    pulse_t: t,
                    color_rgb: balloon_colors[i],
                };
            }
        }
        _ => {
            // Peaceful rooftop-altitude drift while props 2 & 3 bounce below!
            f.ferret_pos_m = [-1.10, (t * TAU).sin().abs() * 0.12, 0.0];
            f.ferret_pitch_rad = -0.24;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.82, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.55, 1.55, ease_out(t));
            f.vfx.ring_color_rgb = balloon_colors[2];
            let y0 = 1.12 + t * 0.18 + (t * 5.0).sin() * 0.06;
            let yd = 1.18 + t * 0.20 + (t * 4.4 + 1.0).sin() * 0.07;
            let y1 = 1.06 + t * 0.18 + (t * 4.8 + 2.0).sin() * 0.06;

            f.props[0].pos_m = [p0_rest[0] + t * 0.22, y0, p0_rest[2]];
            f.props[0].rot_euler_rad = [0.15, 2.0 + t * 2.2, 0.15];
            f.props[1].pos_m = [p1_rest[0] + t * 0.20, y1, p1_rest[2]];
            f.props[1].rot_euler_rad = [-0.15, -1.8 - t * 2.0, -0.15];
            f.dummy.pos_m = [dummy_rest[0] + t * 0.28, yd, dummy_rest[2]];
            f.dummy.rot_euler_rad = [0.18, -FRAC_PI_2 + t * TAU * 0.65, (t * 6.0).sin() * 0.26];
            f.dummy.panicked = true;

            let anchors = [
                [
                    f.props[0].pos_m[0],
                    f.props[0].pos_m[1] + 0.20,
                    f.props[0].pos_m[2],
                ],
                [f.dummy.pos_m[0], f.dummy.pos_m[1] + 0.58, f.dummy.pos_m[2]],
                [
                    f.props[1].pos_m[0],
                    f.props[1].pos_m[1] + 0.20,
                    f.props[1].pos_m[2],
                ],
            ];
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: anchors[i],
                    scale: 1.04,
                    pulse_t: 0.4 + t * 0.5,
                    color_rgb: balloon_colors[i],
                };
            }
        }
    }
}

/// 93. `CustardPiePlatter` — towering white custard pie (`sticky_nodes[0]`) arcing straight into
/// the dummy's face, sparking a blind spin stumble and classic cartoon pratfall!
fn eval_custard_pie_platter(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let cream = GearKind::CustardPiePlatter.accent_rgb();
    let cherry_red = [0.96, 0.20, 0.26];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    let throw_origin = [-0.76_f32, 0.46_f32, 0.0_f32];
    let face_target = [1.06_f32, 0.68_f32, 0.0_f32];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.12 * t;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [throw_origin[0] - 0.08 * t, throw_origin[1], 0.0],
                scale: 1.0,
                pulse_t: 0.0,
                color_rgb: cream,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.14, 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(0.88, 0.42, t);
            f.vfx.ring_color_rgb = cherry_red;
        }
        1 => {
            let impact_t = 0.42_f32;
            if t < impact_t {
                let u = (t / impact_t).clamp(0.0, 1.0);
                f.vfx.sticky_nodes[0] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        lerp(throw_origin[0], face_target[0], u),
                        lerp(throw_origin[1], face_target[1], u) + (u * PI).sin() * 0.56,
                        0.0,
                    ],
                    scale: 1.04,
                    pulse_t: u,
                    color_rgb: cream,
                };
            } else {
                // BULLSEYE SPLAT -> blind staggering spin across the stage!
                let spin = ((t - impact_t) / (1.0 - impact_t)).clamp(0.0, 1.0);
                f.vfx.sticky_nodes[0] = PreviewStickyPose {
                    visible: spin < 0.25,
                    pos_m: face_target,
                    scale: lerp(1.04, 1.40, (spin / 0.25).clamp(0.0, 1.0)),
                    pulse_t: 1.0,
                    color_rgb: cream,
                };
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [1.10, 0.64, 0.0];
                f.vfx.ring_radius_m = lerp(0.24, 1.65, ease_out(spin));
                f.vfx.ring_color_rgb = cream;
                f.camera_shake_m = shake_pulse(spin, 0.065);
                f.dummy.pos_m = [
                    1.14 + (spin * TAU).sin() * 0.34,
                    (spin * PI * 2.0).sin().abs() * 0.16,
                    (spin * TAU).cos() * 0.32,
                ];
                f.dummy.rot_euler_rad = [
                    (spin * 12.0).sin() * 0.28,
                    -FRAC_PI_2 + spin * TAU * 2.5,
                    (spin * 10.0).cos() * 0.34,
                ];
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        base[0] + spin * 0.36,
                        (spin * PI).sin() * 0.45,
                        base[2] + side * spin * 0.32,
                    ];
                    prop.rot_euler_rad = [spin * 5.0, i as f32, side * spin * 4.5];
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: throw_origin,
                    color_rgb: cream,
                    count: 12,
                    speed_mps: 3.4,
                    size_m: 0.10,
                });
            }
        }
        _ => {
            // Classic banana-style blind spin pratfall wiping out the props!
            let fall = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.26, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.72, fall);
            f.vfx.ring_color_rgb = cream;
            f.camera_shake_m = shake_pulse(t, 0.06);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: face_target,
                    color_rgb: cream,
                    count: 24,
                    speed_mps: 4.8,
                    size_m: 0.14,
                });
            }
            f.dummy.pos_m = [1.14 + fall * 0.56, (t * PI).sin() * 0.54, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -lerp(0.35, 1.56, fall)];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + 0.36 + fall * 0.42,
                    (t * PI).sin() * 0.64,
                    base[2] + side * 0.54,
                ];
                prop.rot_euler_rad = [1.5 + t * 4.0, i as f32, side * 1.4];
            }
        }
    }
}

/// 94. `RubberChicken` — floppy yellow slap infects dummy & all 4 props with contagious high-bounce
/// pinball squawks ricocheting back & forth across the studio!
fn eval_rubber_chicken(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let chicken_yellow = GearKind::RubberChicken.accent_rgb();
    let beak_orange = [0.98, 0.46, 0.12];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [0.92, 0.0, 0.0];
    match phase {
        0 => {
            let step = smoothstep(t);
            f.ferret_pos_m = [lerp(-1.12, -0.46, step), (t * PI).sin() * 0.12, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.46, 0.28, 0.0];
            f.vfx.ring_radius_m = lerp(0.84, 0.32, step);
            f.vfx.ring_color_rgb = chicken_yellow;
        }
        1 => {
            let lunge = ease_out((t * 2.4).min(1.0));
            f.ferret_pos_m = [lerp(-0.46, 0.16, lunge), (lunge * PI).sin() * 0.22, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.dook_timer_secs = 0.52;
            let sq_cycle = (t * 3.0).fract();
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.92 + (t * TAU).sin() * 0.48, 0.26, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.85, ease_out(sq_cycle));
            f.vfx.ring_color_rgb = if (t * 3.0) as usize % 2 == 0 {
                chicken_yellow
            } else {
                beak_orange
            };
            f.camera_shake_m = shake_pulse(sq_cycle, 0.065);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.76, 0.52, 0.0],
                    color_rgb: chicken_yellow,
                    count: 22,
                    speed_mps: 5.4,
                    size_m: 0.13,
                });
            }
            // Pinball zig-zagging super-bounces!
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let ph = t * 3.0 + (i as f32) * 0.35;
                let bounce_y = (ph * PI).sin().abs() * 1.12;
                let zig_x = base[0] + (ph * 1.4).sin() * 0.65;
                let zig_z = base[2] + (ph * 1.9).cos() * 0.52;
                prop.pos_m = [zig_x, bounce_y, zig_z];
                prop.rot_euler_rad = [t * 9.5, i as f32 + t * 6.0, -t * 8.5];
            }
            f.dummy.pos_m = [
                0.92 + (t * PI * 3.0).cos() * -0.58 + t * 0.46,
                (t * PI * 3.0).sin().abs() * 1.24,
                (t * TAU * 1.5).sin() * 0.48,
            ];
            f.dummy.rot_euler_rad = [(t * 8.0).sin() * 0.45, -FRAC_PI_2 + t * TAU * 2.0, -t * 3.2];
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_pos_m = [-0.24, (t * TAU * 2.0).sin().abs() * 0.18, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.25;
            f.ferret_anim_input.dook_timer_secs = 0.45;
            let hop = (t * PI * 2.0).sin().abs();
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.22, 0.18, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.92, ease_out((t * 2.0).fract()));
            f.vfx.ring_color_rgb = chicken_yellow;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.32, 0.38, 0.0],
                    color_rgb: beak_orange,
                    count: 16,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let decay = 1.0 - t * 0.55;
                prop.pos_m = [
                    base[0] + 0.55 + (t * PI * 2.0 + i as f32).cos() * 0.25,
                    ((t * 2.0 + i as f32 * 0.3) * PI).sin().abs() * 0.82 * decay,
                    base[2] + side * 0.48,
                ];
                prop.rot_euler_rad = [t * 7.0, i as f32, -t * 6.0];
            }
            f.dummy.pos_m = [
                1.46 + ease_out(t) * 0.52,
                hop * 0.92 * (1.0 - t * 0.4),
                0.18,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 95. `GiantFoamFinger` — comically gentle exaggerated forward lean *BOINK!* blasting the dummy
/// horizontally clear off the stage in a 34 m/s grand-slam home run with stadium gold burst!
fn eval_giant_foam_finger(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let foam_red = GearKind::GiantFoamFinger.accent_rgb();
    let stadium_gold = [1.0, 0.84, 0.16];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            // Exaggeratedly polite, slow forward tip-toe lean!
            let creep = smoothstep(t);
            f.ferret_pos_m = [lerp(-0.98, -0.18, creep), 0.0, 0.0];
            f.ferret_pitch_rad = 0.26 * creep;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.76, 0.52, 0.0];
            f.vfx.ring_radius_m = lerp(0.68, 0.20, creep);
            f.vfx.ring_color_rgb = foam_red;
            f.dummy.pos_m = [0.84, 0.0, 0.0];
        }
        1 => {
            // Gentle nudge BOINK -> massive horizontal grand-slam home run!
            let boink = ease_out((t * 3.0).min(1.0));
            let launch = ease_out(t);
            f.ferret_pos_m = [lerp(-0.18, 0.08, boink), 0.0, 0.0];
            f.ferret_pitch_rad = lerp(0.26, 0.34, boink);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.78, 0.50, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 2.30, launch);
            f.vfx.ring_color_rgb = stadium_gold;
            f.vfx.cone_visible = t < 0.65;
            f.vfx.cone_origin_m = [0.58, 0.50, 0.0];
            f.vfx.cone_dir = [1.0, 0.10, 0.0];
            f.vfx.cone_length_m = lerp(0.65, 2.45, launch);
            f.vfx.cone_radius_m = 0.72;
            f.vfx.cone_color_rgb = stadium_gold;
            f.camera_shake_m = shake_pulse(t, 0.105);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.84, 0.56, 0.0],
                    color_rgb: stadium_gold,
                    count: 26,
                    speed_mps: 6.5,
                    size_m: 0.15,
                });
            }
            // Dummy launches horizontally clear off stage right!
            f.dummy.pos_m = [lerp(0.84, 2.66, launch), (t * PI).sin() * 0.78, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * TAU * 1.8];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + launch * 0.62,
                    (t * PI).sin() * 0.68,
                    base[2] + side * launch * 0.52,
                ];
                prop.rot_euler_rad = [t * 6.5, i as f32, side * t * 5.8];
            }
        }
        _ => {
            // Heroic #1 stadium celebration while dummy stays way out in left field!
            f.ferret_pos_m = [0.0, (t * TAU).sin().abs() * 0.16, 0.0];
            f.ferret_yaw_rad = 0.25 + (t * TAU).sin() * 0.28;
            f.ferret_anim_input.dook_timer_secs = 0.45;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.45, 1.95, ease_out(t));
            f.vfx.ring_color_rgb = stadium_gold;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.72, 0.0],
                    color_rgb: foam_red,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.62, 0.0, base[2] + side * 0.52];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.3];
            }
            f.dummy.pos_m = [2.68, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 96. `DadBbqTongs` — mandatory double *CLACK-CLACK!* test pulse followed by a sizzling upward
/// burger-flip sending the dummy and all 4 props into exact 720-degree double somersaults!
fn eval_dad_bbq_tongs(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let steel = GearKind::DadBbqTongs.accent_rgb();
    let grill_orange = [0.98, 0.48, 0.14];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.02, 0.0, 0.0];
    match phase {
        0 => {
            // Mandatory double CLACK-CLACK test pulse!
            let click1 = (0.18..0.46).contains(&t);
            let click2 = (0.58..0.86).contains(&t);
            let click_u = if click1 {
                (t - 0.18) / 0.28
            } else if click2 {
                (t - 0.58) / 0.28
            } else {
                0.0
            };
            f.ferret_pos_m = [
                -0.88,
                if click1 || click2 {
                    (click_u * PI).sin() * 0.10
                } else {
                    0.0
                },
                0.0,
            ];
            f.vfx.ring_visible = click1 || click2;
            f.vfx.ring_center_m = [-0.34, 0.44, 0.0];
            f.vfx.ring_radius_m = lerp(0.18, 0.72, ease_out(click_u));
            f.vfx.ring_color_rgb = steel;
        }
        1 => {
            // Sizzling 720-degree burger flip!
            let flip = ease_out(t);
            f.ferret_pos_m = [
                lerp(-0.88, -0.10, (t * 2.2).min(1.0)),
                (t * PI).sin() * 0.16,
                0.0,
            ];
            f.ferret_pitch_rad = -0.24 * (t * PI).sin();
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.68, 0.28, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.92, flip);
            f.vfx.ring_color_rgb = grill_orange;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.68, 0.42, 0.0],
                    color_rgb: grill_orange,
                    count: 20,
                    speed_mps: 5.4,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + flip * 0.36, (t * PI).sin() * 1.38, base[2]];
                // Crisp full 720-degree (2 * TAU) somersault!
                prop.rot_euler_rad = [0.0, i as f32 * 0.4, -t * TAU * 2.0];
            }
            f.dummy.pos_m = [1.02 + flip * 0.42, (t * PI).sin() * 1.44, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * TAU * 2.0];
            f.dummy.panicked = true;
        }
        _ => {
            // Slap-down upside-down medium-rare landing!
            let settle = ease_out(t);
            f.ferret_pos_m = [-0.10, (t * TAU).sin().abs() * 0.08, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.22;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.02, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.42, 1.56, settle);
            f.vfx.ring_color_rgb = steel;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + 0.36, ((1.0 - t) * PI).sin().abs() * 0.16, base[2]];
                prop.rot_euler_rad = [0.0, i as f32 * 0.4, -PI];
            }
            f.dummy.pos_m = [1.44, ((1.0 - t) * PI).sin().abs() * 0.20, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -PI];
            f.dummy.panicked = true;
        }
    }
}

/// 97. `KaraokeMic` — expanding neon hot-pink & cyan soundwave `ring` bursts rattling all 4 props
/// and sending the overwhelmed bystander spinning in circles!
fn eval_karaoke_mic(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let neon_pink = GearKind::KaraokeMic.accent_rgb();
    let neon_cyan = [0.22, 0.94, 0.98];
    f.dummy.pos_m = [1.22, 0.0, 0.06];
    match phase {
        0 => {
            f.ferret_pos_m = [-0.54, 0.0, 0.0];
            f.ferret_yaw_rad = 0.56;
            f.ferret_pitch_rad = -0.14 * t;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.54, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 0.96, t);
            f.vfx.ring_color_rgb = neon_pink;
        }
        1 => {
            let pulse_idx = (t * 2.0) as usize;
            let pulse_u = (t * 2.0).fract();
            f.ferret_pos_m = [
                -0.54,
                (t * TAU * 2.0).sin().abs() * 0.12,
                (t * TAU).sin() * 0.10,
            ];
            f.ferret_yaw_rad = 0.56 + (t * TAU * 1.5).sin() * 0.38;
            f.ferret_pitch_rad = -0.24;
            f.ferret_anim_input.dook_timer_secs = 0.60;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.36, 0.52, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 2.18, ease_out(pulse_u));
            f.vfx.ring_color_rgb = if pulse_idx % 2 == 0 {
                neon_pink
            } else {
                neon_cyan
            };
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.26, 0.52, 0.0];
            f.vfx.cone_dir = [0.96, 0.24, 0.0];
            f.vfx.cone_length_m = 1.95;
            f.vfx.cone_radius_m = 0.84 + (t * 24.0).sin() * 0.08;
            f.vfx.cone_color_rgb = neon_pink;
            f.camera_shake_m = shake_pulse(pulse_u, 0.05);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.24, 0.56, 0.0],
                    color_rgb: neon_pink,
                    count: 20,
                    speed_mps: 5.0,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let rattle = ((t * 5.0 + (i as f32) * 0.4) * PI).sin().abs();
                prop.pos_m = [
                    base[0] * (1.0 + t * 0.28),
                    rattle * 0.48,
                    base[2] * (1.0 + t * 0.28),
                ];
                prop.rot_euler_rad = [
                    (t * 18.0).sin() * 0.4,
                    i as f32 + t * 6.0,
                    (t * 16.0).cos() * 0.4,
                ];
            }
            f.dummy.pos_m = [
                1.22 + t * 0.24,
                (t * TAU * 3.0).sin().abs() * 0.22,
                (t * TAU).sin() * 0.26,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 3.2, (t * 14.0).sin() * 0.30];
            f.dummy.panicked = true;
        }
        _ => {
            // High-note crescendo finale!
            let shatter = ease_out(t);
            f.ferret_pos_m = [-0.54, 0.0, 0.0];
            f.ferret_yaw_rad = 0.42;
            f.ferret_pitch_rad = lerp(-0.24, 0.0, shatter);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.20, 0.50, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 2.30, shatter);
            f.vfx.ring_color_rgb = neon_cyan;
            f.camera_shake_m = shake_pulse(t, 0.08);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.18, 0.58, 0.0],
                    color_rgb: neon_cyan,
                    count: 24,
                    speed_mps: 6.0,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.28 + shatter * 0.52),
                    (t * PI).sin() * 0.92,
                    base[2] * (1.28 + shatter * 0.52),
                ];
                prop.rot_euler_rad = [t * 7.5, i as f32, -t * 6.8];
            }
            f.dummy.pos_m = [1.46 + shatter * 0.56, (t * PI).sin() * 0.88, 0.06];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU, -shatter * 1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 98. `TaxAuditBriefcase` — briefcase pops open in a golden-white paperwork blizzard & booming
/// asset-seizure shockwave blasting props & dummy outward.
fn eval_tax_audit_briefcase(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let leather = GearKind::TaxAuditBriefcase.accent_rgb();
    let paper_gold = [1.0, 0.95, 0.74];
    f.dummy.pos_m = [1.24, 0.0, 0.0];
    match phase {
        0 => {
            let march = smoothstep(t);
            f.ferret_pos_m = [
                lerp(-0.98, -0.20, march),
                (t * PI * 2.0).sin().abs() * 0.08,
                0.0,
            ];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.18;
            f.ferret_anim_input.horiz_speed_mps = 8.0;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.20, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(1.38, 0.36, march);
            f.vfx.ring_color_rgb = leather;
        }
        1 => {
            let boom = ease_out(t);
            f.ferret_pos_m = [-0.20, (t * PI).sin() * 0.24, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.18;
            f.ferret_anim_input.dook_timer_secs = 0.50;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.10, 0.28, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 2.22, boom);
            f.vfx.ring_color_rgb = paper_gold;
            f.vfx.dome_visible = t < 0.72;
            f.vfx.dome_center_m = [-0.10, 0.56, 0.0];
            f.vfx.dome_radius_m = lerp(0.35, 1.50, ease_out((t / 0.72).clamp(0.0, 1.0)));
            f.vfx.dome_color_rgb = paper_gold;
            f.camera_shake_m = shake_pulse(t, 0.09);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.05, 0.48, 0.0],
                    color_rgb: paper_gold,
                    count: 26,
                    speed_mps: 6.0,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + boom * 0.84),
                    (t * PI).sin() * (1.12 + (i as f32) * 0.08),
                    base[2] * (1.0 + boom * 0.84),
                ];
                prop.rot_euler_rad = [t * 8.4, i as f32 + t * 5.0, -t * 7.6];
            }
            f.dummy.pos_m = [1.24 + boom * 0.76, (t * PI).sin() * 1.18, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -boom * 2.5];
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_pos_m = [-0.20, 0.0, 0.0];
            f.ferret_yaw_rad = 0.25;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.10, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.55, 1.85, ease_out(t));
            f.vfx.ring_color_rgb = leather;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.35, 0.78, 0.0],
                    color_rgb: [1.0, 0.98, 0.90],
                    count: 18,
                    speed_mps: 3.2,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.84, 0.0, base[2] * 1.84];
                prop.rot_euler_rad = [1.45, i as f32, -1.3];
            }
            f.dummy.pos_m = [2.00, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

/// 99. `EndlessReceipt` — sweeping 10 m white pharmacy receipt ribbon (`beam` + `tether`) cracking
/// in a wide arc that whips all 4 props & the bystander sideways!
fn eval_endless_receipt(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let paper_white = [0.97, 0.98, 0.93];
    let coupon_tint = GearKind::EndlessReceipt.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.dummy.pos_m = [1.14, 0.0, 0.0];
    let grip = [-0.76_f32, 0.44_f32, 0.0_f32];
    match phase {
        0 => {
            let unspool = smoothstep(t);
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35 * unspool;
            let tip = [lerp(-0.40, 0.36, unspool), 0.36, lerp(0.0, -0.58, unspool)];
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = grip;
            f.vfx.tether_end_m = tip;
            f.vfx.tether_color_rgb = paper_white;
        }
        1 => {
            // Sweeping 120-degree receipt ribbon crack using segmented `beam` + `tether`!
            let sweep = ease_out(t);
            let arc_ang = lerp(-0.98, 1.05, sweep);
            f.ferret_yaw_rad = FRAC_PI_2 - arc_ang * 0.45;
            let mid = [
                grip[0] + arc_ang.cos() * 1.25,
                0.48 + (t * PI * 2.0).sin() * 0.16,
                arc_ang.sin() * 0.72,
            ];
            let tip = [
                grip[0] + arc_ang.cos() * 2.48,
                0.44 - (t * PI * 2.0).sin() * 0.14,
                arc_ang.sin() * 1.12,
            ];
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = grip;
            f.vfx.beam_end_m = mid;
            f.vfx.beam_radius_m = 0.055;
            f.vfx.beam_color_rgb = paper_white;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = mid;
            f.vfx.tether_end_m = tip;
            f.vfx.tether_color_rgb = coupon_tint;
            f.camera_shake_m = shake_pulse(((t - 0.42).max(0.0) / 0.58).clamp(0.0, 1.0), 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.92, 0.48, 0.0],
                    color_rgb: paper_white,
                    count: 20,
                    speed_mps: 5.2,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((t - 0.18 - (i as f32) * 0.08) / 0.62).clamp(0.0, 1.0);
                let out = ease_out(hit);
                prop.pos_m = [
                    base[0] + out * 0.46,
                    (hit * PI).sin() * 0.94,
                    base[2] + out * 0.78,
                ];
                prop.rot_euler_rad = [hit * 8.2, i as f32, hit * 7.4];
            }
            let d_hit = ((t - 0.42) / 0.58).clamp(0.0, 1.0);
            let do_out = ease_out(d_hit);
            f.dummy.pos_m = [
                1.14 + do_out * 0.56,
                (d_hit * PI).sin() * 1.08,
                do_out * 0.62,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + d_hit * TAU, -d_hit * 2.4];
            f.dummy.panicked = d_hit > 0.0;
        }
        _ => {
            // Long white receipt drapes across the aisle over tangled clutter!
            let drape = smoothstep(t);
            f.ferret_yaw_rad = FRAC_PI_2 - 0.25;
            let mid = [0.35, lerp(0.42, 0.10, drape), 0.28];
            let end = [1.56, lerp(0.32, 0.06, drape), 0.58];
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = grip;
            f.vfx.beam_end_m = mid;
            f.vfx.beam_radius_m = 0.045;
            f.vfx.beam_color_rgb = paper_white;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = mid;
            f.vfx.tether_end_m = end;
            f.vfx.tether_color_rgb = coupon_tint;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.22, 0.08, 0.44];
            f.vfx.ring_radius_m = lerp(0.35, 1.48, ease_out(t));
            f.vfx.ring_color_rgb = paper_white;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + 0.46, 0.0, base[2] + 0.78];
                prop.rot_euler_rad = [1.4, i as f32, 1.3];
            }
            f.dummy.pos_m = [1.70, 0.0, 0.62];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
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

    #[test]
    fn pack3b_handles_exact_75_to_100_range_and_returns_none_elsewhere() {
        for (idx, &kind) in GearKind::ALL.iter().enumerate() {
            let res = eval_pack3b_preview(kind, 1.5, false);
            if (75..100).contains(&idx) {
                assert!(
                    res.is_some(),
                    "Pack 3B item {kind:?} (idx {idx}) must return Some(PreviewFrame)"
                );
            } else {
                assert!(
                    res.is_none(),
                    "Non-Pack-3B item {kind:?} (idx {idx}) must return None"
                );
            }
        }
    }

    #[test]
    fn all_25_pack3b_wearables_respect_studio_invariants_and_signature_vfx() {
        for &kind in &GearKind::ALL[75..100] {
            let labels = pack3b_phase_labels(kind).expect("Pack 3B labels present");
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
            let mut min_dummy_scale = f32::INFINITY;
            let mut max_dummy_y = 0.0_f32;
            let mut max_dummy_x = f32::NEG_INFINITY;
            let mut max_ferret_y = 0.0_f32;

            let mut prev_phase: Option<usize> = None;
            for step_i in 0..220 {
                let t = (step_i as f32 / 60.0) % PREVIEW_CYCLE_DURATION_SECS;
                let p = (t / PREVIEW_CYCLE_DURATION_SECS).clamp(0.0, 1.0);
                let cur_phase = phase_index_for_progress(p);
                let entered = prev_phase != Some(cur_phase);
                prev_phase = Some(cur_phase);

                let f = eval_pack3b_preview(kind, t, entered).expect("Pack 3B frame");
                assert_eq!(f.kind, kind);
                assert_eq!(f.phase_idx, cur_phase);
                assert_eq!(f.phase_label, labels[cur_phase]);
                visited[cur_phase] = true;

                assert!(vec3_is_finite(f.ferret_pos_m));
                assert!(
                    (0.0..=PREVIEW_MAX_FERRET_Y_M + 1e-4).contains(&f.ferret_pos_m[1]),
                    "{kind:?} ferret_pos_m[1]={} exceeded cap {PREVIEW_MAX_FERRET_Y_M}",
                    f.ferret_pos_m[1]
                );
                max_ferret_y = max_ferret_y.max(f.ferret_pos_m[1]);
                assert!((f.ferret_scale - 1.0).abs() < 1e-4);
                assert!(f.ferret_yaw_rad.is_finite());
                assert!(f.ferret_pitch_rad.is_finite());
                assert!(f.ferret_roll_rad.is_finite());
                if kind.slot() == GearSlot::Hand {
                    assert_eq!(
                        f.gear_attack_timer_secs, 0.0,
                        "Pack 3B Hand item {kind:?} must keep level aim (gear_attack_timer_secs == 0.0)"
                    );
                }

                assert!(vec3_is_finite(f.camera_shake_m));
                assert!(vec3_is_finite(f.dummy.pos_m));
                assert!(vec3_is_finite(f.dummy.rot_euler_rad));
                assert!(f.dummy.scale.is_finite() && f.dummy.scale > 0.0);
                min_dummy_scale = min_dummy_scale.min(f.dummy.scale);
                max_dummy_y = max_dummy_y.max(f.dummy.pos_m[1]);
                max_dummy_x = max_dummy_x.max(f.dummy.pos_m[0]);

                for prop in &f.props {
                    assert!(vec3_is_finite(prop.pos_m));
                    assert!(vec3_is_finite(prop.rot_euler_rad));
                    assert!(prop.scale.is_finite() && prop.scale > 0.0);
                }

                assert!(vec3_is_finite(f.vfx.beam_start_m));
                assert!(vec3_is_finite(f.vfx.beam_end_m));
                assert!(vec3_is_finite(f.vfx.ring_center_m));
                assert!(vec3_is_finite(f.vfx.dome_center_m));
                assert!(vec3_is_finite(f.vfx.projectile_pos_m));
                assert!(vec3_is_finite(f.vfx.tether_start_m));
                assert!(vec3_is_finite(f.vfx.tether_end_m));
                assert!(vec3_is_finite(f.vfx.cone_origin_m));
                assert!(vec3_is_finite(f.vfx.cone_dir));

                let mut visible_stickies = 0_usize;
                for st in &f.vfx.sticky_nodes {
                    assert!(vec3_is_finite(st.pos_m));
                    assert!(st.scale.is_finite() && st.scale > 0.0);
                    assert!(st.pulse_t.is_finite());
                    assert!(vec3_is_finite(st.color_rgb));
                    if st.visible {
                        visible_stickies += 1;
                    }
                }
                max_sticky = max_sticky.max(visible_stickies);
                saw_dome |= f.vfx.dome_visible;
                saw_tether |= f.vfx.tether_visible;
                saw_beam |= f.vfx.beam_visible;
                saw_ring |= f.vfx.ring_visible;
                saw_proj |= f.vfx.projectile_visible;
                if f.vfx.burst_trigger.is_some() {
                    saw_burst = true;
                }
                if f.vfx.beam_visible
                    || f.vfx.ring_visible
                    || f.vfx.dome_visible
                    || f.vfx.projectile_visible
                    || f.vfx.tether_visible
                    || f.vfx.cone_visible
                    || visible_stickies > 0
                {
                    saw_vfx = true;
                }
            }

            assert_eq!(visited, [true, true, true], "{kind:?} missed a phase");
            assert!(
                saw_burst,
                "{kind:?} should trigger at least one particle burst"
            );
            assert!(saw_vfx, "{kind:?} should display visible 3D VFX");

            match kind {
                GearKind::TubeManPack | GearKind::BoomerangDisc | GearKind::CustardPiePlatter => {
                    assert_eq!(max_sticky, 1, "{kind:?} must use sticky_nodes[0]");
                }
                GearKind::VelvetRopeBelt => {
                    assert_eq!(max_sticky, 2, "VelvetRopeBelt must show 2 stanchion posts");
                    assert!(saw_tether, "VelvetRopeBelt must show crimson velvet tether");
                }
                GearKind::WetCementBoots => {
                    assert_eq!(
                        max_sticky, 2,
                        "WetCementBoots must show 2 wet-cement puddles"
                    );
                }
                GearKind::HardLightPaws | GearKind::DiggingPaws => {
                    assert_eq!(max_sticky, 3, "{kind:?} must show all 3 sticky_nodes");
                }
                GearKind::HeliumBalloonBunch => {
                    assert_eq!(
                        max_sticky, 3,
                        "HeliumBalloonBunch must show 3 helium balloons"
                    );
                    assert!(
                        max_dummy_y >= 1.10,
                        "HeliumBalloonBunch must float dummy skyward"
                    );
                }
                GearKind::BubbleWrapCape | GearKind::HorizonFlipperPaws => {
                    assert!(saw_dome, "{kind:?} must display its translucent dome");
                }
                GearKind::JackInBoxClogs => {
                    assert!(
                        (0.90..=PREVIEW_MAX_FERRET_Y_M).contains(&max_ferret_y),
                        "JackInBoxClogs uppercut peak {max_ferret_y} should hit ~0.98 m"
                    );
                }
                GearKind::WaffleIronStompers => {
                    assert!(
                        min_dummy_scale <= WAFFLE_FLATTEN_DUMMY_SCALE + 0.01,
                        "WaffleIronStompers must flatten dummy to {WAFFLE_FLATTEN_DUMMY_SCALE}"
                    );
                    assert!(
                        saw_proj,
                        "WaffleIronStompers must launch golden waffle projectile"
                    );
                }
                GearKind::HyperWinchCoupler => {
                    assert!(saw_tether, "HyperWinchCoupler must show taut plasma tether");
                }
                GearKind::GiantFoamFinger => {
                    assert!(
                        max_dummy_x >= 2.5,
                        "GiantFoamFinger must blast dummy off stage"
                    );
                }
                GearKind::KaraokeMic => {
                    assert!(saw_ring, "KaraokeMic must pulse neon soundwave rings");
                }
                GearKind::EndlessReceipt => {
                    assert!(
                        saw_beam && saw_tether,
                        "EndlessReceipt must whip beam+tether ribbon"
                    );
                }
                _ => {}
            }
        }
    }

    #[test]
    fn all_25_pack3b_wearables_have_distinct_choreographies_and_finite_edge_times() {
        let sample_times = [0.2, 0.8, 1.4, 2.0, 2.6, 3.2];
        let mut sigs: Vec<(GearKind, Vec<f32>, &'static str)> = Vec::new();
        for &kind in &GearKind::ALL[75..100] {
            for edge_t in [
                f32::NAN,
                f32::INFINITY,
                -2.5,
                0.0,
                PREVIEW_CYCLE_DURATION_SECS,
            ] {
                let f = eval_pack3b_preview(kind, edge_t, true).expect("edge frame");
                assert!(vec3_is_finite(f.ferret_pos_m));
                assert!(vec3_is_finite(f.dummy.pos_m));
            }
            let mut sig = Vec::new();
            for &t in &sample_times {
                let f = eval_pack3b_preview(kind, t, false).expect("sample frame");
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
            }
            let action_label = eval_pack3b_preview(kind, 1.6, false)
                .expect("action frame")
                .phase_label;
            sigs.push((kind, sig, action_label));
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

    #[test]
    fn hard_light_paws_clears_ferret_from_diagonal_wall_by_capture_frame() {
        let f = eval_pack3b_preview(GearKind::HardLightPaws, 1.55, false).expect("HardLight frame");
        assert_eq!(f.phase_idx, 1);
        assert!(
            f.ferret_pos_m[0] <= -0.90,
            "Ferret must clear cleanly left of the Tron wall by t=1.55s (got x={})",
            f.ferret_pos_m[0]
        );
        assert!(
            f.dummy.panicked && f.vfx.ring_visible,
            "Dummy clothesline rebound and impact ring must be active at t=1.55s"
        );
        for (i, st) in f.vfx.sticky_nodes.iter().enumerate() {
            assert!(
                st.visible && (st.scale - 1.0).abs() < 1e-4,
                "Wall segment {i} must be fully deployed at t=1.55s"
            );
            let dx = f.ferret_pos_m[0] - st.pos_m[0];
            let dz = f.ferret_pos_m[2] - st.pos_m[2];
            let dist = (dx * dx + dz * dz).sqrt();
            assert!(
                dist >= 0.65,
                "Ferret clipped too close to wall segment {i} (dist={dist:.3} m)"
            );
        }
    }
}
