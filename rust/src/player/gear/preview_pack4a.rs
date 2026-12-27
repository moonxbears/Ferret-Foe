//! Pure-Rust (Godot-free) looping 3D preview choreographies for Pack 4A wearables
//! (indices `100..125`: all 10 new Head + 10 new Face + first 5 new Back wearables,
//! `PinballBumperCrown` through `ZiplineSpoolPack`).
//!
//! Invoked by [`super::preview_sim::AbilityPreviewSim::sample_at`] so all 150 wearables share
//! one canonical 3-phase Wardrobe Live Ability Studio pipeline while keeping file sizes tight.
//!
//! # Invariants
//! - All spatial fields use SI units (`_M`, `_MPS`, `_SECS`, `_RAD`) and remain strictly finite
//!   even for non-finite input timestamps.
//! - Preview ferret elevation stays within `PREVIEW_MIN_FERRET_BURROW_Y_M..=PREVIEW_MAX_FERRET_Y_M`
//!   (`-0.20..=1.00 m`, with only `MoleMinerHelmet` dipping cleanly to `-0.18 m` during burrow and
//!   all other wearables staying in `0.0..=1.00 m`) so the ferret never clips above the studio
//!   camera frustum.
//! - At the `t = 1.55 s` showcase frame (`phase_idx = 1`, `phase_t ≈ 0.376`), every prop and the
//!   target dummy remain cleanly inside the studio frame (`|x| <= 1.85 m`, `y <= 1.55 m`) with the
//!   wearable's unique mechanic vividly active.

use crate::player::ferret::animation::FerretAnimInput;
use crate::player::gear::catalog::GearKind;
use crate::player::gear::preview_sim::{
    PREVIEW_CYCLE_DURATION_SECS, PREVIEW_PROP_COUNT, PREVIEW_STICKY_COUNT, PreviewBurst,
    PreviewDummyPose, PreviewFrame, PreviewPropPose, PreviewStickyPose, PreviewVfxState,
    RADIAL_PROP_REST, RIGHT_SIDE_PROP_REST, ease_out, lerp, right_side_rest_props, shake_pulse,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Maximum preview ferret Y elevation keeping the rig inside the `492x264` studio frustum.
const PREVIEW_MAX_FERRET_Y_M: f32 = 1.00;
/// Lower Y bound allowing `MoleMinerHelmet` to dip cleanly into the studio floor while burrowing.
const PREVIEW_MIN_FERRET_BURROW_Y_M: f32 = -0.20;
/// Normalized cycle fraction where phase 0 (setup/windup) ends.
const PHASE_1_END_FRAC: f32 = 0.28;
/// Normalized cycle fraction where phase 1 (climax/action) ends.
const PHASE_2_END_FRAC: f32 = 0.68;
/// Half-width of stateless burst trigger windows in normalized phase time (1-2 frames at 60 Hz).
const BURST_WINDOW_WIDTH_FRAC: f32 = 0.022;

/// Return the 3 phase banner strings for any Pack 4A wearable (`indices 100..125`), or `None`
/// for wearables outside `100..125`.
pub(crate) fn pack4a_phase_labels(kind: GearKind) -> Option<[&'static str; 3]> {
    let labels = match kind {
        // Head (100..110)
        GearKind::PinballBumperCrown => [
            "1/3: Dropping 3 glowing neon arcade pinball bumpers...",
            "2/3: DING-DING-DING! Bumper-to-bumper hyper-ricochet!",
            "3/3: HIGH SCORE! Final mega-ding launches the dummy!",
        ],
        GearKind::StormcloudBeanie => [
            "1/3: Brewing an autonomous mini thunderhead overhead...",
            "2/3: KRAK-ZAP! Roaming stormcloud drops jagged lightning!",
            "3/3: Localized storm patrol leaves jolted crowd sizzling!",
        ],
        GearKind::DominoTopHat => [
            "1/3: Lining up towering glossy dominoes in a smooth arc...",
            "2/3: CLACK-CLACK-CLACK! Rolling kinetic domino cascade!",
            "3/3: MEGA-DOMINO BLAST! Golden finale bowls the stage!",
        ],
        GearKind::JugglerJesterCap => [
            "1/3: Scooping nearby clutter into an overhead juggle...",
            "2/3: FIGURE-8 ORBIT! Three props loop smoothly aloft!",
            "3/3: ACE SPIKE! Volleyball slam rockets prop at dummy!",
        ],
        GearKind::CuckooClockHelm => [
            "1/3: Planting wooden chalet cuckoo belfry on the hour...",
            "2/3: CUCKOO-POW! Spring-loaded bird punches on the beat!",
            "3/3: BRASS GONG! Beat-5 chime blast uppercuts the stage!",
        ],
        GearKind::MoleMinerHelmet => [
            "1/3: Diving nose-first underground into a dirt tunnel...",
            "2/3: MOUND PROWL! Speeding dirt fin kicks up turf clods!",
            "3/3: TURF GEYSER! Erupting cleanly up under the dummy!",
        ],
        GearKind::OrbitalDishBeanie => [
            "1/3: Painting shrinking cyan beacon—curious crowd gathers!",
            "2/3: ORBITAL STRIKE! Towering ion sky-laser slams down!",
            "3/3: Crater hums cyan as blasted clutter tumbles wide!",
        ],
        GearKind::PuppeteerBeret => [
            "1/3: Tying glowing golden marionette cords to bystander...",
            "2/3: MIRROR MIME! Dummy copies every hop, sway & spin!",
            "3/3: CURTAIN CALL! Playful bow flops marionette away!",
        ],
        GearKind::ChopperBeanie => [
            "1/3: Spooling twin beanie rotors for vertical liftoff...",
            "2/3: VTOL HOVER! Rotor downwash ring blasts clutter wide!",
            "3/3: Cleared to land—smooth touchdown over tumbled stage!",
        ],
        GearKind::VolcanoTikiCrown => [
            "1/3: Rumbling molten lava chamber inside Tiki Crown...",
            "2/3: MAGMA MORTARS! Arcing boulders leave hot-foot puddles!",
            "3/3: FLOOR IS LAVA! Sizzling puddles hop-launch everyone!",
        ],
        // Face (110..120)
        GearKind::KaleidoscopeGoggles => [
            "1/3: Locking clutter into twin tilted planetary bands...",
            "2/3: SATURN RINGS! Inner CW & outer CCW counter-orbit!",
            "3/3: SLINGSHOT! Opposite tangential release flings all!",
        ],
        GearKind::XRayBlueprintSpecs => [
            "1/3: Powering emerald-cyan comic X-ray scan optics...",
            "2/3: RIBCAGE JOLT! Scan shocks dummy & pops hidden loot!",
            "3/3: Bonus treasures rain around the startled bystander!",
        ],
        GearKind::AuctioneerMonocle => [
            "1/3: Crowning glowing LOT #1 under the golden spotlight...",
            "2/3: BIDDING WAR! Crowd scrambles into a central scrum!",
            "3/3: SOLD!! Giant golden gavel blasts every bidder wide!",
        ],
        GearKind::PeriscopeVisor => [
            "1/3: Up periscope—sonar ping locks onto distant target...",
            "2/3: HOMING TORPEDO! Clockwork wake curves across stage!",
            "3/3: WATERSPOUT! Towering aqua geyser launches the crowd!",
        ],
        GearKind::Cinema3DGlasses => [
            "1/3: Flashing retro red-and-cyan stereoscopic optics...",
            "2/3: DOUBLE VISION! Red & cyan ghost echoes pull wide!",
            "3/3: ECHO SNAP! Clapping back together sky-pops targets!",
        ],
        GearKind::ArcWelderMask => [
            "1/3: Plasma-welding 4 props into one rigid contraption...",
            "2/3: CLUSTER SPIN! Smacking one piece whips the whole rig!",
            "3/3: 40,000-volt welded sculpture bowls the dummy clean!",
        ],
        GearKind::OperaSniperGlasses => [
            "1/3: Zooming gold opera sightline onto distant target...",
            "2/3: WATCH ABOVE! Whistling 500 kg iron anvil plummets!",
            "3/3: CLANG!! Flattened target pops out from heavy iron!",
        ],
        GearKind::SudsFoamBeard => [
            "1/3: Firehosing frothy soap suds across the studio floor...",
            "2/3: FOAM HILLS! Puffy iridescent domes inflate & buoy!",
            "3/3: EXTRA LATHER! Cushioned mega-rebound pops everyone!",
        ],
        GearKind::HypnoParadeSpecs => [
            "1/3: Pulsing pied-piper spiral—crowd snaps to attention!",
            "2/3: MARCHING BAND! High-stepping along your breadcrumb!",
            "3/3: STAR-BURST! Confetti dismissal scatters the parade!",
        ],
        GearKind::ThermalLockNvgs => [
            "1/3: Scanning thermal cone—painting neon lock diamonds...",
            "2/3: MICRO-DART RIPPLE! Curving homing darts streak out!",
            "3/3: Six-target salvo pops clutter in crisp bursts!",
        ],
        // Back (120..125)
        GearKind::SeesawPlankPack => [
            "1/3: Dropping 5 m fulcrum seesaw—hopping over Side B...",
            "2/3: CATAPULT SLAM! Crushing Side B rockets Side A high!",
            "3/3: Simple lever, absurd altitude—dummy tumbles down!",
        ],
        GearKind::ConveyorBeltPack => [
            "1/3: Unrolling motorized chevron conveyor strip ahead...",
            "2/3: EXPRESS SHIPPING! 16 m/s treadmill whisks the crowd!",
            "3/3: Rollers shoot clutter & bystander cleanly off-end!",
        ],
        GearKind::ChromeToasterPack => [
            "1/3: Heating chrome toaster coils—glowing orange warm...",
            "2/3: DING!! Twin giant buttered toast fly as you sky-pop!",
            "3/3: Lightly browned slices bowl dummy on clean landing!",
        ],
        GearKind::StuntKitePack => [
            "1/3: Catching the breeze with a tethered diamond kite...",
            "2/3: FIGURE-8 SWOOP! Kite surf-pulls as tail clotheslines!",
            "3/3: Smooth glide touchdown over a clotheslined stage!",
        ],
        GearKind::ZiplineSpoolPack => [
            "1/3: Anchoring Post A & Post B—spanning glowing steel line!",
            "2/3: ZIPLINE 22 m/s! Riding sparks across the steel cable!",
            "3/3: Crisp dismount at Post B while cable hums overhead!",
        ],
        _ => return None,
    };
    Some(labels)
}

/// Evaluate one Pack 4A wearable preview frame (`indices 100..125`) at cycle time `t`
/// (`0.0..=PREVIEW_CYCLE_DURATION_SECS`) into `frame`, returning `true` if `kind` belongs to
/// Pack 4A and `false` (leaving `frame` unchanged) for all other wearables.
pub(crate) fn eval_pack4a_preview(kind: GearKind, t: f32, frame: &mut PreviewFrame) -> bool {
    let Some(labels) = pack4a_phase_labels(kind) else {
        return false;
    };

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

    *frame = PreviewFrame {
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
        GearKind::PinballBumperCrown => eval_pinball_bumper(frame, phase_idx, phase_t),
        GearKind::StormcloudBeanie => eval_stormcloud(frame, phase_idx, phase_t),
        GearKind::DominoTopHat => eval_domino_cascade(frame, phase_idx, phase_t),
        GearKind::JugglerJesterCap => eval_juggler_orbit(frame, phase_idx, phase_t),
        GearKind::CuckooClockHelm => eval_cuckoo_punch(frame, phase_idx, phase_t),
        GearKind::MoleMinerHelmet => eval_mole_burrow(frame, phase_idx, phase_t),
        GearKind::OrbitalDishBeanie => eval_orbital_strike(frame, phase_idx, phase_t),
        GearKind::PuppeteerBeret => eval_puppeteer_strings(frame, phase_idx, phase_t),
        GearKind::ChopperBeanie => eval_chopper_hover(frame, phase_idx, phase_t),
        GearKind::VolcanoTikiCrown => eval_volcano_mortars(frame, phase_idx, phase_t),
        GearKind::KaleidoscopeGoggles => eval_saturn_rings(frame, phase_idx, phase_t),
        GearKind::XRayBlueprintSpecs => eval_xray_scan(frame, phase_idx, phase_t),
        GearKind::AuctioneerMonocle => eval_auction_scrum(frame, phase_idx, phase_t),
        GearKind::PeriscopeVisor => eval_homing_torpedo(frame, phase_idx, phase_t),
        GearKind::Cinema3DGlasses => eval_anaglyph_snap(frame, phase_idx, phase_t),
        GearKind::ArcWelderMask => eval_arc_welder(frame, phase_idx, phase_t),
        GearKind::OperaSniperGlasses => eval_anvil_snipe(frame, phase_idx, phase_t),
        GearKind::SudsFoamBeard => eval_foam_hills(frame, phase_idx, phase_t),
        GearKind::HypnoParadeSpecs => eval_hypno_parade(frame, phase_idx, phase_t),
        GearKind::ThermalLockNvgs => eval_thermal_darts(frame, phase_idx, phase_t),
        GearKind::SeesawPlankPack => eval_seesaw_catapult(frame, phase_idx, phase_t),
        GearKind::ConveyorBeltPack => eval_conveyor_strip(frame, phase_idx, phase_t),
        GearKind::ChromeToasterPack => eval_chrome_toaster(frame, phase_idx, phase_t),
        GearKind::StuntKitePack => eval_stunt_kite(frame, phase_idx, phase_t),
        GearKind::ZiplineSpoolPack => eval_zipline_spool(frame, phase_idx, phase_t),
        _ => return false,
    }

    let min_y = if kind == GearKind::MoleMinerHelmet {
        PREVIEW_MIN_FERRET_BURROW_Y_M
    } else {
        0.0
    };
    frame.ferret_pos_m[1] = frame.ferret_pos_m[1].clamp(min_y, PREVIEW_MAX_FERRET_Y_M);
    true
}

// ---------------------------------------------------------------------------
// Shared pure-Rust helpers
// ---------------------------------------------------------------------------

#[inline]
fn radial_props() -> [PreviewPropPose; PREVIEW_PROP_COUNT] {
    std::array::from_fn(|i| PreviewPropPose {
        pos_m: RADIAL_PROP_REST[i],
        rot_euler_rad: [0.0, i as f32 * 0.7, 0.0],
        scale: 1.0,
        visible: true,
    })
}

#[inline]
fn in_burst_window(phase_t: f32, start_t: f32) -> bool {
    phase_t >= start_t && phase_t < start_t + BURST_WINDOW_WIDTH_FRAC
}

#[inline]
fn set_burst(f: &mut PreviewFrame, pos_m: [f32; 3], color_rgb: [f32; 3], count: usize, speed: f32) {
    f.vfx.burst_trigger = Some(PreviewBurst {
        pos_m,
        color_rgb,
        count,
        speed_mps: speed,
        size_m: 0.13,
    });
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

#[inline]
fn figure_eight_offset(angle: f32, rx: f32, ry: f32, rz: f32) -> [f32; 3] {
    [angle.sin() * rx, (angle * 2.0).sin() * ry, angle.cos() * rz]
}

// ---------------------------------------------------------------------------
// Head (100..110)
// ---------------------------------------------------------------------------

/// 100. `PinballBumperCrown` — 3 glowing arcade bumpers (`sticky_nodes[0..3]`) pinballing the
/// dummy and props bumper-to-bumper with flashing neon dings.
fn eval_pinball_bumper(f: &mut PreviewFrame, phase: usize, t: f32) {
    let neon = GearKind::PinballBumperCrown.accent_rgb();
    let bumpers = [
        [-0.56_f32, 0.0, 0.44_f32],
        [0.24_f32, 0.0, -0.44_f32],
        [0.92_f32, 0.0, 0.34_f32],
    ];
    let bumper_colors = [neon, [0.18, 0.90, 1.0], [1.0, 0.84, 0.18]];
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();

    match phase {
        0 => {
            let pop = ease_out(t);
            f.ferret_pos_m = [-1.24, (t * PI).sin() * 0.24, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.24, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.20, 1.15, pop);
            f.vfx.ring_color_rgb = neon;
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: bumpers[i],
                    scale: lerp(0.24, 0.96, pop),
                    pulse_t: t * 0.35,
                    color_rgb: bumper_colors[i],
                };
            }
            f.dummy.pos_m = [-0.56, 0.0, 0.44];
        }
        1 => {
            // 3 rapid ricochet legs: Bumper 0 -> Bumper 1 -> Bumper 2 -> forward bounce.
            let (seg, u) = if t < 0.34 {
                (0_usize, (t / 0.34).clamp(0.0, 1.0))
            } else if t < 0.68 {
                (1_usize, ((t - 0.34) / 0.34).clamp(0.0, 1.0))
            } else {
                (2_usize, ((t - 0.68) / 0.32).clamp(0.0, 1.0))
            };
            let waypoints = [
                [-0.56_f32, 0.0, 0.44_f32],
                [0.24_f32, 0.0, -0.44_f32],
                [0.92_f32, 0.0, 0.34_f32],
                [1.46_f32, 0.0, -0.18_f32],
            ];
            let p0 = waypoints[seg];
            let p1 = waypoints[seg + 1];
            let dpos = lerp3(p0, p1, ease_out(u));
            f.dummy.pos_m = [dpos[0], (u * PI).sin() * 0.72, dpos[2]];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + t * TAU * 2.5, (u * PI).sin() * 0.52];
            f.dummy.panicked = true;

            f.ferret_pos_m = [-1.24, (t * TAU * 2.0).sin().abs() * 0.22, 0.0];
            for i in 0..PREVIEW_STICKY_COUNT {
                let hit_pulse = if i == seg { 1.0 - u } else { 0.15 };
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: bumpers[i],
                    scale: 0.96 + hit_pulse * 0.22,
                    pulse_t: hit_pulse,
                    color_rgb: bumper_colors[i],
                };
            }
            let active_bumper = bumpers[seg];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [active_bumper[0], 0.14, active_bumper[2]];
            f.vfx.ring_radius_m = lerp(0.28, 1.18, ease_out(u));
            f.vfx.ring_color_rgb = bumper_colors[seg];
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [p0[0], 0.36, p0[2]];
            f.vfx.beam_end_m = [dpos[0], 0.36 + (u * PI).sin() * 0.42, dpos[2]];
            f.vfx.beam_radius_m = 0.045;
            f.vfx.beam_color_rgb = bumper_colors[seg];
            f.camera_shake_m = shake_pulse(u, 0.055);
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.34) || in_burst_window(t, 0.68) {
                set_burst(
                    f,
                    [active_bumper[0], 0.38, active_bumper[2]],
                    bumper_colors[seg],
                    18,
                    5.0,
                );
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let b_idx = (i + seg) % PREVIEW_STICKY_COUNT;
                let bp = bumpers[b_idx];
                let ang = t * TAU * 1.4 + (i as f32) * 1.6;
                prop.pos_m = [
                    (bp[0] + ang.cos() * 0.46).clamp(-1.40, 1.50),
                    (t * TAU * 2.5 + i as f32).sin().abs() * 0.64,
                    (bp[2] + ang.sin() * 0.36).clamp(-0.78, 0.78),
                ];
                prop.rot_euler_rad = [t * 6.5, i as f32, -t * 5.4];
            }
        }
        _ => {
            let fin = ease_out(t);
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: bumpers[i],
                    scale: 0.96,
                    pulse_t: (t * 6.0 + i as f32).sin().abs() * 0.5,
                    color_rgb: bumper_colors[i],
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.92, 0.14, 0.34];
            f.vfx.ring_radius_m = lerp(0.32, 1.72, fin);
            f.vfx.ring_color_rgb = neon;
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.92, 0.42, 0.34], neon, 20, 5.6);
            }
            f.dummy.pos_m = [
                lerp(1.46, 1.72, fin),
                (fin * PI).sin() * 0.88,
                lerp(-0.18, 0.0, fin),
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * fin];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + 0.36 * fin).clamp(-1.50, 1.70),
                    (fin * PI).sin() * 0.42,
                    base[2] + side * 0.24,
                ];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

/// 101. `StormcloudBeanie` — drifting overhead stormcloud `dome` dropping jagged cyan lightning
/// bolts (`beam`) and electric shock rings down onto targets.
fn eval_stormcloud(f: &mut PreviewFrame, phase: usize, t: f32) {
    let storm = GearKind::StormcloudBeanie.accent_rgb();
    let bolt_cyan = [0.42, 0.92, 1.0];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.06, 0.0, 0.0];

    match phase {
        0 => {
            let grow = ease_out(t);
            f.ferret_pos_m = [-1.08, 0.0, 0.18];
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-0.72, 1.32, 0.0];
            f.vfx.dome_radius_m = lerp(0.18, 0.44, grow);
            f.vfx.dome_color_rgb = storm;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.72, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.22, 0.85, grow);
            f.vfx.ring_color_rgb = bolt_cyan;
        }
        1 => {
            let drift = ease_out(t);
            let cloud_x = lerp(-0.68, 1.04, drift);
            let cloud_z = (t * TAU).sin() * 0.16;
            f.ferret_pos_m = [
                lerp(-1.08, -0.34, drift),
                (t * TAU * 3.0).sin().abs() * 0.12,
                0.28,
            ];
            f.ferret_anim_input.horiz_speed_mps = 6.5;

            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [cloud_x, 1.34 + (t * TAU * 2.0).sin() * 0.05, cloud_z];
            f.vfx.dome_radius_m = 0.46;
            f.vfx.dome_color_rgb = storm;

            // Jagged vertical lightning bolt striking targets under the roaming cloud.
            let jitter_x = (t * 62.0).sin() * 0.09;
            let strike_x = if t < 0.46 { 0.34 } else { 1.06 };
            let strike_z = if t < 0.46 { 0.38 } else { 0.0 };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [cloud_x, 1.12, cloud_z];
            f.vfx.beam_end_m = [strike_x + jitter_x, 0.16, strike_z];
            f.vfx.beam_radius_m = 0.072;
            f.vfx.beam_color_rgb = bolt_cyan;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [strike_x, 0.10, strike_z];
            f.vfx.ring_radius_m = 0.34 + (t * 20.0).sin().abs() * 0.58;
            f.vfx.ring_color_rgb = bolt_cyan;
            f.camera_shake_m = shake_pulse((t * 2.0).fract(), 0.055);
            if in_burst_window(t, 0.08) || in_burst_window(t, 0.52) {
                set_burst(f, [strike_x, 0.32, strike_z], bolt_cyan, 20, 5.4);
            }

            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let near = (1.0 - (cloud_x - base[0]).abs() * 0.85).clamp(0.0, 1.0);
                prop.pos_m = [
                    base[0] + near * 0.16,
                    near * (t * 28.0 + i as f32).sin().abs() * 0.62,
                    base[2],
                ];
                prop.rot_euler_rad = [near * 2.4, i as f32, -near * 2.1];
            }
            let zapped = ((t - 0.32) / 0.68).clamp(0.0, 1.0);
            f.dummy.pos_m = [
                1.06 + (t * 48.0).sin() * 0.08 * zapped,
                (t * 24.0).sin().abs() * 0.34 * zapped + 0.08 * zapped,
                0.0,
            ];
            f.dummy.lean_rad = (t * 36.0).sin() * 0.42 * zapped;
            f.dummy.panicked = zapped > 0.05;
        }
        _ => {
            let settle = ease_out(t);
            f.ferret_pos_m = [-0.34, 0.0, 0.28];
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [1.06, 1.38 + settle * 0.10, 0.0];
            f.vfx.dome_radius_m = lerp(0.46, 0.26, settle);
            f.vfx.dome_color_rgb = storm;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.06, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.55, settle);
            f.vfx.ring_color_rgb = bolt_cyan;
            if in_burst_window(t, 0.0) {
                set_burst(f, [1.06, 0.52, 0.0], bolt_cyan, 18, 4.8);
            }
            f.dummy.pos_m = [1.06 + settle * 0.58, (settle * PI).sin() * 0.72, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.52 * settle];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + settle * 0.34, 0.0, base[2] + side * settle * 0.28];
                prop.rot_euler_rad = [1.2, i as f32, -1.0];
            }
        }
    }
}

/// 102. `DominoTopHat` — curving row of giant domino blocks (`sticky_nodes[0..3]` + 4 props)
/// tipping sequentially into a golden mega-domino explosion.
fn eval_domino_cascade(f: &mut PreviewFrame, phase: usize, t: f32) {
    let ivory = GearKind::DominoTopHat.accent_rgb();
    let gold = [1.0, 0.82, 0.18];
    let arc_pts = [
        [-0.58_f32, 0.0, 0.34_f32],
        [-0.12_f32, 0.0, 0.12_f32],
        [0.34_f32, 0.0, -0.10_f32],
        [0.78_f32, 0.0, -0.02_f32],
    ];
    let slab_pts = [
        [-0.35_f32, 0.14, 0.22_f32],
        [0.12_f32, 0.14, 0.02_f32],
        [0.56_f32, 0.14, -0.06_f32],
    ];
    f.ferret_pos_m = [-1.18, 0.0, 0.32];
    f.ferret_yaw_rad = FRAC_PI_2 - 0.16;
    f.dummy.pos_m = [1.22, 0.0, 0.0];

    match phase {
        0 => {
            let pop = ease_out(t);
            f.ferret_pos_m = [-1.18, (t * PI).sin() * 0.18, 0.32];
            for (i, prop) in f.props.iter_mut().enumerate() {
                let p = arc_pts[i];
                prop.pos_m = [p[0], 0.0, p[2]];
                prop.scale = lerp(0.35, 1.12, pop);
                prop.rot_euler_rad = [0.0, 0.25 - i as f32 * 0.12, 0.0];
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: slab_pts[i],
                    scale: lerp(0.30, 1.05, pop),
                    pulse_t: 0.0,
                    color_rgb: if i == 2 { gold } else { ivory },
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.58, 0.10, 0.34];
            f.vfx.ring_radius_m = lerp(0.18, 0.78, pop);
            f.vfx.ring_color_rgb = ivory;
        }
        1 => {
            // Ferret nudges domino #0, then sequential clack wave sweeps across the arc!
            let nudge = (t / 0.22).clamp(0.0, 1.0);
            f.ferret_pos_m = [lerp(-1.18, -0.84, ease_out(nudge)), 0.0, 0.32];
            f.ferret_pitch_rad = (nudge * PI).sin() * 0.28;

            let wave_idx = (t * 4.0).min(3.99);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let p = arc_pts[i];
                let fall = ((t - (i as f32) * 0.20) / 0.28).clamp(0.0, 1.0);
                let fall_e = ease_out(fall);
                prop.pos_m = [p[0] + fall_e * 0.22, (fall_e * PI).sin() * 0.18, p[2]];
                prop.scale = 1.12;
                prop.rot_euler_rad = [0.0, 0.20 - i as f32 * 0.10, -fall_e * 1.44];
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                let hit = ((t - 0.12 - (i as f32) * 0.24) / 0.26).clamp(0.0, 1.0);
                let sp = slab_pts[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [sp[0] + hit * 0.18, sp[1] + (hit * PI).sin() * 0.24, sp[2]],
                    scale: 1.05 + (hit * PI).sin() * 0.16,
                    pulse_t: hit,
                    color_rgb: if i == 2 { gold } else { ivory },
                };
            }
            let active = (wave_idx as usize).min(3);
            let ap = arc_pts[active];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [ap[0], 0.12, ap[2]];
            f.vfx.ring_radius_m = 0.34 + (t * 16.0).sin().abs() * 0.44;
            f.vfx.ring_color_rgb = if active == 3 { gold } else { ivory };
            f.camera_shake_m = shake_pulse((t * 3.0).fract(), 0.045);
            if in_burst_window(t, 0.20) || in_burst_window(t, 0.62) {
                set_burst(f, [ap[0], 0.36, ap[2]], gold, 18, 4.8);
            }
            let d_hit = ((t - 0.72) / 0.28).clamp(0.0, 1.0);
            f.dummy.pos_m = [1.22 + d_hit * 0.32, (d_hit * PI).sin() * 0.56, 0.0];
            f.dummy.lean_rad = -0.65 * d_hit;
            f.dummy.panicked = d_hit > 0.05;
        }
        _ => {
            let boom = ease_out(t);
            f.ferret_pos_m = [-0.84, 0.0, 0.32];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.84, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.88, boom);
            f.vfx.ring_color_rgb = gold;
            f.vfx.dome_visible = t < 0.55;
            f.vfx.dome_center_m = [0.84, 0.38, 0.0];
            f.vfx.dome_radius_m = lerp(0.30, 1.05, (t / 0.55).clamp(0.0, 1.0));
            f.vfx.dome_color_rgb = gold;
            f.camera_shake_m = shake_pulse(t, 0.085);
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.84, 0.48, 0.0], gold, 24, 6.2);
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                let sp = slab_pts[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [sp[0] + 0.18, 0.10, sp[2]],
                    scale: 0.95,
                    pulse_t: 0.4,
                    color_rgb: if i == 2 { gold } else { ivory },
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let p = arc_pts[i];
                prop.pos_m = [p[0] + 0.24 + boom * 0.20, (boom * PI).sin() * 0.35, p[2]];
                prop.rot_euler_rad = [0.3, 0.1, -1.44];
            }
            f.dummy.pos_m = [lerp(1.36, 1.74, boom), (boom * PI).sin() * 1.12, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.62 * boom];
            f.dummy.panicked = true;
        }
    }
}

/// 103. `JugglerJesterCap` — scoops 3 stage props into a continuous overhead figure-8 orbit, then
/// volleyball-spikes the top prop straight into the dummy.
fn eval_juggler_orbit(f: &mut PreviewFrame, phase: usize, t: f32) {
    let jester = GearKind::JugglerJesterCap.accent_rgb();
    let center = [-0.54_f32, 0.88_f32, 0.0_f32];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.14, 0.0, 0.0];

    match phase {
        0 => {
            let scoop = ease_out(t);
            f.ferret_pos_m = [-0.54, (t * PI).sin() * 0.20, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.54, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(1.35, 0.52, scoop);
            f.vfx.ring_color_rgb = jester;
            for i in 0..3 {
                let base = RADIAL_PROP_REST[i];
                let slot = figure_eight_offset((i as f32) * (TAU / 3.0), 0.66, 0.32, 0.22);
                f.props[i].pos_m = lerp3(
                    base,
                    [
                        center[0] + slot[0],
                        center[1] + slot[1],
                        center[2] + slot[2],
                    ],
                    scoop,
                );
                f.props[i].rot_euler_rad = [scoop * 3.0, i as f32, -scoop * 2.6];
            }
            f.props[3].pos_m = [0.84, 0.0, -0.46];
        }
        1 => {
            f.ferret_pos_m = [-0.54, (t * TAU * 3.0).sin().abs() * 0.14, 0.0];
            f.ferret_roll_rad = (t * TAU * 1.5).sin() * 0.24;
            for i in 0..3 {
                let ang = t * TAU * 1.65 + (i as f32) * (TAU / 3.0);
                let off = figure_eight_offset(ang, 0.68, 0.32, 0.24);
                f.props[i].pos_m = [center[0] + off[0], center[1] + off[1], center[2] + off[2]];
                f.props[i].rot_euler_rad = [t * 7.5 + i as f32, ang, -t * 6.0];
            }
            f.props[3].pos_m = [0.84, 0.0, -0.46];

            // Glowing juggling orb tracing opposite figure-8 phase + tether guide arc.
            let orb_off = figure_eight_offset(t * TAU * 1.65 + PI, 0.68, 0.32, 0.24);
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [
                center[0] + orb_off[0],
                center[1] + orb_off[1],
                center[2] + orb_off[2],
            ];
            f.vfx.projectile_radius_m = 0.15;
            f.vfx.projectile_color_rgb = jester;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.54, 0.86, 0.0];
            f.vfx.ring_radius_m = 0.74;
            f.vfx.ring_color_rgb = jester;
            if in_burst_window(t, 0.0) {
                set_burst(f, [-0.54, 0.92, 0.0], jester, 16, 4.2);
            }
            f.dummy.lean_rad = (t * 8.0).sin() * 0.18;
        }
        _ => {
            // Volleyball ace spike: ferret hops up (<= 0.72 m) and spikes Prop 0 straight into dummy!
            let spike = ease_out((t / 0.45).clamp(0.0, 1.0));
            let post = ease_out(((t - 0.36) / 0.64).clamp(0.0, 1.0));
            f.ferret_pos_m = [-0.46, ((1.0 - t) * PI).sin().max(0.0) * 0.68, 0.0];
            f.ferret_anim_input.on_floor = t > 0.62;
            f.props[0].pos_m = [lerp(-0.42, 1.42, spike), lerp(1.18, 0.36, spike), 0.0];
            f.props[0].rot_euler_rad = [t * 11.0, 0.4, -t * 10.0];
            for i in 1..3 {
                let side = if i == 1 { 0.48 } else { -0.48 };
                f.props[i].pos_m = [-0.54 + side * 0.65, lerp(0.88, 0.0, ease_out(t)), side];
                f.props[i].rot_euler_rad = [1.2, i as f32, -1.0];
            }
            f.props[3].pos_m = [0.84 + post * 0.45, (post * PI).sin() * 0.55, -0.46];

            f.vfx.beam_visible = t < 0.52;
            f.vfx.beam_start_m = [-0.42, 1.12, 0.0];
            f.vfx.beam_end_m = [1.14, 0.52, 0.0];
            f.vfx.beam_radius_m = 0.055;
            f.vfx.beam_color_rgb = jester;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.14, 0.24, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 1.56, post);
            f.vfx.ring_color_rgb = jester;
            f.camera_shake_m = shake_pulse(post, 0.075);
            if in_burst_window(t, 0.34) {
                set_burst(f, [1.14, 0.55, 0.0], jester, 22, 5.8);
            }
            f.dummy.pos_m = [1.14 + post * 0.58, (post * PI).sin() * 1.10, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -post * 2.2];
            f.dummy.panicked = post > 0.02;
        }
    }
}

/// 104. `CuckooClockHelm` — golden spring-loaded cuckoo (`tether` + `projectile`) punching forward
/// on crisp rhythmic beats before a Beat-5 brass gong blast.
fn eval_cuckoo_punch(f: &mut PreviewFrame, phase: usize, t: f32) {
    let brass = GearKind::CuckooClockHelm.accent_rgb();
    let gold = [1.0, 0.84, 0.20];
    let origin = [-0.84_f32, 0.56_f32, 0.0_f32];
    f.ferret_pos_m = [-1.14, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.06, 0.0, 0.0];

    match phase {
        0 => {
            f.ferret_pos_m = [-1.14, (t * PI).sin() * 0.16, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = origin;
            f.vfx.ring_radius_m = lerp(0.18, 0.86, ease_out(t));
            f.vfx.ring_color_rgb = brass;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [-0.74, 0.56, 0.0];
            f.vfx.projectile_radius_m = 0.16;
            f.vfx.projectile_color_rgb = gold;
        }
        1 => {
            // 3 crisp rhythmic cuckoo punch beats inside Phase 1 (active punch near t=0.376!).
            let beat_phase = (t * 3.0).fract();
            let punch = (beat_phase * PI).sin().powf(0.65);
            let tip_x = lerp(-0.74, 0.90, punch);
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = origin;
            f.vfx.tether_end_m = [tip_x, 0.56, 0.0];
            f.vfx.tether_color_rgb = brass;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [tip_x, 0.56, 0.0];
            f.vfx.projectile_radius_m = 0.21;
            f.vfx.projectile_color_rgb = gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [tip_x, 0.56, 0.0];
            f.vfx.ring_radius_m = 0.24 + punch * 0.58;
            f.vfx.ring_color_rgb = gold;
            f.camera_shake_m = shake_pulse(beat_phase, 0.050);
            if in_burst_window(t, 0.15) || in_burst_window(t, 0.48) || in_burst_window(t, 0.80) {
                set_burst(f, [0.92, 0.58, 0.0], gold, 16, 4.8);
            }
            f.dummy.pos_m = [1.06 + punch * 0.28, punch * 0.34, 0.0];
            f.dummy.lean_rad = -0.58 * punch;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    base[0] + punch * 0.18,
                    punch * (0.28 + i as f32 * 0.06),
                    base[2],
                ];
                prop.rot_euler_rad = [punch * 2.2, i as f32, -punch * 2.0];
            }
        }
        _ => {
            // Beat 5: giant brass gong shockwave uppercutting dummy & props.
            let gong = ease_out(t);
            f.vfx.cone_visible = t < 0.58;
            f.vfx.cone_origin_m = origin;
            f.vfx.cone_dir = [1.0, 0.12, 0.0];
            f.vfx.cone_length_m = 2.25;
            f.vfx.cone_radius_m = 0.82;
            f.vfx.cone_color_rgb = gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.25, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.92, gong);
            f.vfx.ring_color_rgb = gold;
            f.camera_shake_m = shake_pulse(t, 0.085);
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.35, 0.52, 0.0], gold, 22, 5.8);
            }
            f.dummy.pos_m = [1.06 + gong * 0.66, (gong * PI).sin() * 1.18, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -gong * 2.4];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + gong * 0.42).clamp(-1.50, 1.74),
                    (gong * PI).sin() * (0.72 + i as f32 * 0.08),
                    base[2] + side * gong * 0.28,
                ];
                prop.rot_euler_rad = [gong * 5.8, i as f32, -gong * 5.2];
            }
        }
    }
}

/// 105. `MoleMinerHelmet` — dips cleanly to `y = -0.18 m` burrowing across with a raised dirt
/// mound ring and flying clods (`sticky_nodes[0..3]`), then erupts cleanly to `y = 0.85 m`.
fn eval_mole_burrow(f: &mut PreviewFrame, phase: usize, t: f32) {
    let lamp = GearKind::MoleMinerHelmet.accent_rgb();
    let earth = [0.58, 0.38, 0.20];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [0.94, 0.0, 0.0];

    match phase {
        0 => {
            let dive = ease_out(t);
            f.ferret_pos_m = [-1.08, lerp(0.0, -0.18, dive), 0.0];
            f.ferret_pitch_rad = lerp(0.0, 0.68, (t * PI).sin());
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.08, 0.07, 0.0];
            f.vfx.ring_radius_m = lerp(0.20, 0.62, dive);
            f.vfx.ring_color_rgb = lamp;
        }
        1 => {
            let run = ease_out(t);
            let fx = lerp(-1.08, 0.86, run);
            let fz = (t * TAU).sin() * 0.14;
            f.ferret_pos_m = [fx, -0.18, fz];
            f.ferret_pitch_rad = 0.18;
            f.ferret_anim_input.horiz_speed_mps = 15.0;
            f.ferret_anim_input.is_sprinting = true;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.08, fz];
            f.vfx.ring_radius_m = 0.56 + (t * 24.0).sin().abs() * 0.12;
            f.vfx.ring_color_rgb = lamp;
            for i in 0..PREVIEW_STICKY_COUNT {
                let u = ((t * 2.2 + i as f32 * 0.33).fract()).clamp(0.0, 1.0);
                let side = (i as f32 - 1.0) * 0.28;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        (fx - 0.18 - u * 0.62).clamp(-1.60, 1.50),
                        0.12 + (u * PI).sin() * 0.54,
                        fz + side * u,
                    ],
                    scale: 0.92,
                    pulse_t: u,
                    color_rgb: earth,
                };
            }
            if in_burst_window(t, 0.10) || in_burst_window(t, 0.55) {
                set_burst(f, [fx, 0.18, fz], lamp, 16, 4.4);
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let near = (1.0 - (fx - base[0]).abs() * 0.9).clamp(0.0, 1.0);
                prop.pos_m = [base[0], near * 0.28, base[2]];
                prop.rot_euler_rad = [(t * 22.0).sin() * 0.35 * near, i as f32, 0.0];
            }
            f.dummy.lean_rad = (t * 14.0).sin() * 0.18;
            f.dummy.panicked = t > 0.50;
        }
        _ => {
            // Turf-geyser eruption cleanly popping to y = 0.85 m (strictly <= 1.00 m)!
            let pop = ease_out(t);
            let fy = if t < 0.52 {
                lerp(-0.18, 0.85, ease_out((t / 0.52).clamp(0.0, 1.0)))
            } else {
                lerp(0.85, 0.0, ease_out(((t - 0.52) / 0.48).clamp(0.0, 1.0)))
            };
            f.ferret_pos_m = [0.88, fy, 0.0];
            f.ferret_pitch_rad = if t < 0.45 { -0.35 } else { 0.0 };
            f.ferret_anim_input.on_floor = fy <= 0.02;

            f.vfx.cone_visible = t < 0.65;
            f.vfx.cone_origin_m = [0.88, 0.02, 0.0];
            f.vfx.cone_dir = [0.0, 1.0, 0.0];
            f.vfx.cone_length_m = 1.65;
            f.vfx.cone_radius_m = 0.68;
            f.vfx.cone_color_rgb = lamp;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.88, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.85, pop);
            f.vfx.ring_color_rgb = lamp;
            f.camera_shake_m = shake_pulse(t, 0.090);
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.88, 0.36, 0.0], lamp, 24, 6.2);
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                let ang = (i as f32) * (TAU / 3.0) + 0.4;
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        (0.88 + ang.cos() * pop * 0.72).clamp(-1.55, 1.72),
                        0.14 + (pop * PI).sin() * 0.92,
                        ang.sin() * pop * 0.56,
                    ],
                    scale: 0.95,
                    pulse_t: pop,
                    color_rgb: earth,
                };
            }
            f.dummy.pos_m = [0.94 + pop * 0.72, (pop * PI).sin() * 1.28, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -pop * 2.8];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + pop * 0.36).clamp(-1.50, 1.72),
                    (pop * PI).sin() * (0.82 + i as f32 * 0.08),
                    base[2] + side * pop * 0.32,
                ];
                prop.rot_euler_rad = [pop * 6.4, i as f32, -pop * 5.6];
            }
        }
    }
}

/// 106. `OrbitalDishBeanie` — shrinking cyan lure beacon draws dummy inward before a towering
/// vertical orbital ion sky-beam slams down.
fn eval_orbital_strike(f: &mut PreviewFrame, phase: usize, t: f32) {
    let ion = GearKind::OrbitalDishBeanie.accent_rgb();
    let strike_x = 0.64_f32;
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();

    match phase {
        0 => {
            let lock = ease_out(t);
            f.ferret_pitch_rad = -0.18 * (t * PI).sin();
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [strike_x, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(1.38, 0.38, lock);
            f.vfx.ring_color_rgb = ion;
            // Curious dummy walks straight into the shrinking cross-hair!
            f.dummy.pos_m = [
                lerp(1.36, 0.72, lock),
                (t * TAU * 2.0).sin().abs() * 0.08,
                0.0,
            ];
            f.dummy.lean_rad = 0.24 * lock;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    lerp(base[0], strike_x + (base[0] - strike_x) * 0.72, lock),
                    0.0,
                    base[2],
                ];
            }
        }
        1 => {
            let blast = ease_out(t);
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [strike_x, 2.75, 0.0];
            f.vfx.beam_end_m = [strike_x, 0.02, 0.0];
            f.vfx.beam_radius_m = 0.26 + (t * 26.0).sin().abs() * 0.05;
            f.vfx.beam_color_rgb = ion;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [strike_x, 0.24, 0.0];
            f.vfx.dome_radius_m = lerp(0.36, 0.96, blast);
            f.vfx.dome_color_rgb = ion;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [strike_x, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.88, blast);
            f.vfx.ring_color_rgb = ion;
            f.camera_shake_m = shake_pulse(t, 0.095);
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.36) {
                set_burst(f, [strike_x, 0.42, 0.0], ion, 24, 6.2);
            }
            f.dummy.pos_m = [lerp(0.72, 1.68, blast), (blast * PI).sin() * 1.28, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -blast * 2.9];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let dir_x = if base[0] < strike_x { -0.45 } else { 0.48 };
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + dir_x * blast).clamp(-1.45, 1.72),
                    (blast * PI).sin() * (0.94 + i as f32 * 0.08),
                    (base[2] + side * blast * 0.36).clamp(-0.85, 0.85),
                ];
                prop.rot_euler_rad = [blast * 7.2, i as f32, -blast * 6.4];
            }
        }
        _ => {
            let cool = ease_out(t);
            f.vfx.beam_visible = t < 0.35;
            f.vfx.beam_start_m = [strike_x, 2.75, 0.0];
            f.vfx.beam_end_m = [strike_x, 0.02, 0.0];
            f.vfx.beam_radius_m = lerp(0.18, 0.03, (t / 0.35).clamp(0.0, 1.0));
            f.vfx.beam_color_rgb = ion;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [strike_x, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(1.65, 0.55, cool);
            f.vfx.ring_color_rgb = ion;
            f.dummy.pos_m = [1.68, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let dir_x = if base[0] < strike_x { -0.45 } else { 0.48 };
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + dir_x).clamp(-1.45, 1.72),
                    0.0,
                    base[2] + side * 0.36,
                ];
                prop.rot_euler_rad = [1.3, i as f32, -1.1];
            }
        }
    }
}

/// 107. `PuppeteerBeret` — glowing marionette strings (`tether` + overhead `beam`) force the dummy
/// to mirror every hop, sway, spin, and dramatic flop in real time.
fn eval_puppeteer_strings(f: &mut PreviewFrame, phase: usize, t: f32) {
    let velvet = GearKind::PuppeteerBeret.accent_rgb();
    let gold = [1.0, 0.84, 0.28];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [0.84, 0.0, 0.0];

    match phase {
        0 => {
            let link = ease_out(t);
            f.ferret_pos_m = [-0.82, 0.0, 0.0];
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-0.82, 0.88, 0.0];
            f.vfx.tether_end_m = [lerp(-0.82, 0.84, link), 0.88, 0.0];
            f.vfx.tether_color_rgb = gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.84, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.18, 0.92, link);
            f.vfx.ring_color_rgb = velvet;
        }
        1 => {
            let hop = (t * TAU * 2.0).sin().abs() * 0.56;
            let sway_z = (t * TAU).sin() * 0.34;
            let tilt = (t * TAU).cos() * 0.44;
            f.ferret_pos_m = [-0.82, hop, sway_z];
            f.ferret_roll_rad = tilt;
            f.ferret_anim_input.on_floor = hop < 0.05;

            // Dummy mirrors exact live hop, sway, and roll on golden puppet strings!
            f.dummy.pos_m = [0.84, hop, sway_z];
            f.dummy.lean_rad = tilt * 1.15;
            f.dummy.panicked = true;

            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [-0.82, hop + 0.62, sway_z];
            f.vfx.tether_end_m = [0.84, hop + 0.72, sway_z];
            f.vfx.tether_color_rgb = gold;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [0.84, 1.54, sway_z];
            f.vfx.beam_end_m = [0.84, hop + 0.64, sway_z];
            f.vfx.beam_radius_m = 0.032;
            f.vfx.beam_color_rgb = gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.84, 0.10, sway_z];
            f.vfx.ring_radius_m = 0.68;
            f.vfx.ring_color_rgb = velvet;
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.50) {
                set_burst(f, [0.84, hop + 0.72, sway_z], gold, 14, 3.8);
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0], hop * 0.52, base[2] + sway_z * 0.35];
                prop.rot_euler_rad = [0.0, i as f32 + tilt, tilt];
            }
        }
        _ => {
            let flop = ease_out(t);
            f.ferret_pos_m = [-0.82, 0.0, 0.0];
            f.ferret_pitch_rad = (t * PI).sin() * 0.42;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.96, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.55, flop);
            f.vfx.ring_color_rgb = velvet;
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.84, 0.62, 0.0], velvet, 20, 5.2);
            }
            f.dummy.pos_m = [0.84 + flop * 0.76, (flop * PI).sin() * 0.94, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -flop * 1.65];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    (base[0] * (1.0 + flop * 0.30)).clamp(-1.55, 1.62),
                    (flop * PI).sin() * 0.36,
                    base[2],
                ];
                prop.rot_euler_rad = [flop * 3.8, i as f32, -flop * 3.2];
            }
        }
    }
}

/// 108. `ChopperBeanie` — sustained VTOL helicopter hover (strictly `y <= 0.60 m` so the tall
/// twin-blade beanie rotor keeps clear sky headroom) with downward rotor-wash `cone` and pulsing
/// ground blast `ring` pushing clutter radially outward.
fn eval_chopper_hover(f: &mut PreviewFrame, phase: usize, t: f32) {
    let rotor_green = GearKind::ChopperBeanie.accent_rgb();
    let wind_cyan = [0.58, 0.96, 0.88];
    f.gear_anim_active = true;
    f.ferret_yaw_rad = FRAC_PI_2 - 0.14;

    match phase {
        0 => {
            let lift = ease_out(t);
            let fy = lerp(0.0, 0.52, lift);
            f.ferret_pos_m = [-0.36, fy, 0.0];
            f.ferret_anim_input.on_floor = fy < 0.04;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.36, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 1.05, lift);
            f.vfx.ring_color_rgb = rotor_green;
            f.dummy.pos_m = [1.08, 0.0, 0.0];
        }
        1 => {
            let sway = (t * TAU).sin();
            let fx = lerp(-0.36, 0.44, t) + sway * 0.18;
            let fy = 0.54 + (t * TAU * 2.0).sin() * 0.05; // Peak 0.59 m keeps tall rotor cleanly framed
            let fz = (t * TAU).cos() * 0.24;
            f.ferret_pos_m = [fx, fy, fz];
            f.ferret_roll_rad = -sway * 0.26;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.jetpack_active = true;

            // Downward rotor downwash cone + expanding circular ground wash ring!
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [fx, fy + 0.02, fz];
            f.vfx.cone_dir = [0.0, -1.0, 0.0];
            f.vfx.cone_length_m = fy + 0.06;
            f.vfx.cone_radius_m = 0.72;
            f.vfx.cone_color_rgb = wind_cyan;

            let pulse = (t * 2.5).fract();
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.08, fz];
            f.vfx.ring_radius_m = lerp(0.45, 1.56, ease_out(pulse));
            f.vfx.ring_color_rgb = rotor_green;
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.42) {
                set_burst(f, [fx, 0.16, fz], rotor_green, 18, 5.2);
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let out = ease_out(t);
                prop.pos_m = [
                    (base[0] * (1.0 + out * 0.46)).clamp(-1.62, 1.62),
                    (t * TAU * 2.0 + i as f32).sin().abs() * 0.56,
                    (base[2] * (1.0 + out * 0.46)).clamp(-0.92, 0.92),
                ];
                prop.rot_euler_rad = [t * 5.6, i as f32 + t * 3.0, -t * 4.8];
            }
            let push = ease_out(t);
            f.dummy.pos_m = [1.08 + push * 0.58, (push * PI).sin() * 0.52, 0.0];
            f.dummy.lean_rad = -0.62 * push;
            f.dummy.panicked = true;
        }
        _ => {
            let land = ease_out(t);
            let fy = lerp(0.54, 0.0, land);
            f.ferret_pos_m = [lerp(0.44, 0.14, land), fy, 0.0];
            f.ferret_anim_input.on_floor = fy < 0.04;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.14, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(1.38, 0.42, land);
            f.vfx.ring_color_rgb = rotor_green;
            f.dummy.pos_m = [1.66, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.48];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    (base[0] * 1.46).clamp(-1.62, 1.62),
                    0.0,
                    (base[2] * 1.46).clamp(-0.92, 0.92),
                ];
                prop.rot_euler_rad = [1.2, i as f32, -1.1];
            }
        }
    }
}

/// 109. `VolcanoTikiCrown` — lobs parabolic molten magma mortar boulders (`projectile`) that land
/// as 3 sizzling hot-foot lava puddles (`sticky_nodes[0..3]`) making the dummy hop wildly.
fn eval_volcano_mortars(f: &mut PreviewFrame, phase: usize, t: f32) {
    let magma = GearKind::VolcanoTikiCrown.accent_rgb();
    let lava_hot = [1.0, 0.24, 0.06];
    let puddles = [
        [-0.10_f32, 0.06, 0.34_f32],
        [0.48_f32, 0.06, -0.32_f32],
        [1.02_f32, 0.06, 0.14_f32],
    ];
    f.ferret_pos_m = [-1.10, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.02, 0.0, 0.14];

    match phase {
        0 => {
            f.ferret_pos_m = [-1.10 + (t * 38.0).sin() * 0.04, 0.0, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.10, 0.52, 0.0];
            f.vfx.ring_radius_m = lerp(0.18, 0.96, ease_out(t));
            f.vfx.ring_color_rgb = magma;
            f.camera_shake_m = shake_pulse(1.0 - t, 0.040);
        }
        1 => {
            // 3 sequential parabolic mortar arcs landing on puddles 0, 1, 2.
            let seg = ((t * 3.0) as usize).min(2);
            let u = (t * 3.0 - seg as f32).clamp(0.0, 1.0);
            let dst = puddles[seg];
            let arc = lerp3([-1.02, 0.62, 0.0], [dst[0], 0.14, dst[2]], u);
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [arc[0], arc[1] + (u * PI).sin() * 0.88, arc[2]];
            f.vfx.projectile_radius_m = 0.19;
            f.vfx.projectile_color_rgb = magma;

            for i in 0..PREVIEW_STICKY_COUNT {
                let landed = t >= (i as f32 + 0.80) / 3.0 || (i == 0 && t > 0.25);
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: landed,
                    pos_m: puddles[i],
                    scale: 1.15 + (t * 14.0 + i as f32).sin() * 0.12,
                    pulse_t: t,
                    color_rgb: lava_hot,
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [dst[0], 0.08, dst[2]];
            f.vfx.ring_radius_m = lerp(0.22, 0.98, u);
            f.vfx.ring_color_rgb = lava_hot;
            if in_burst_window(t, 0.28) || in_burst_window(t, 0.62) {
                set_burst(f, [dst[0], 0.24, dst[2]], magma, 18, 5.0);
            }
            // Hot-foot frantic hopping over the sizzling lava puddles!
            let hop = (t * TAU * 4.5).sin().abs();
            f.dummy.pos_m = [1.02 + (t * TAU).sin() * 0.22, hop * 0.72, 0.14];
            f.dummy.lean_rad = (t * TAU * 4.5).cos() * 0.34;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    base[0],
                    (t * TAU * 3.5 + i as f32 * 1.1).sin().abs() * 0.66,
                    base[2],
                ];
                prop.rot_euler_rad = [t * 5.2, i as f32, -t * 4.4];
            }
        }
        _ => {
            let pop = ease_out(t);
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: puddles[i],
                    scale: 1.18,
                    pulse_t: t,
                    color_rgb: lava_hot,
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.68, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.34, 1.82, pop);
            f.vfx.ring_color_rgb = lava_hot;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if in_burst_window(t, 0.0) {
                set_burst(f, [1.02, 0.34, 0.14], magma, 22, 5.6);
            }
            f.dummy.pos_m = [1.02 + pop * 0.64, (pop * PI).sin() * 1.16, 0.14];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -pop * 2.4];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + pop * 0.34).clamp(-1.45, 1.72),
                    (pop * PI).sin() * 0.58,
                    base[2] + side * pop * 0.26,
                ];
                prop.rot_euler_rad = [1.5, i as f32, -1.3];
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Face (110..120)
// ---------------------------------------------------------------------------

/// 110. `KaleidoscopeGoggles` — locks props and dummy into two tilted counter-rotating Saturn
/// rings (inner CW, outer CCW) before opposite tangential slingshot release.
fn eval_saturn_rings(f: &mut PreviewFrame, phase: usize, t: f32) {
    let prism = GearKind::KaleidoscopeGoggles.accent_rgb();
    f.ferret_pos_m = [0.0, 0.0, 0.0];

    match phase {
        0 => {
            let lock = ease_out(t);
            f.ferret_yaw_rad = t * PI;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.42, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.44, lock);
            f.vfx.ring_color_rgb = prism;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let r = if i < 2 { 0.76 } else { 1.34 };
                let ang = (i as f32) * FRAC_PI_2;
                prop.pos_m = lerp3(base, [ang.cos() * r, 0.54, ang.sin() * r * 0.62], lock);
            }
            f.dummy.pos_m = lerp3([1.15, 0.0, 0.0], [1.34, 0.62, 0.0], lock);
        }
        1 => {
            // Keep ferret cleanly unobstructed facing front-right so the Kaleidoscope Goggles read
            // crisply above the purple Saturn ring while inner CW & outer CCW bands flank left/right.
            f.ferret_pos_m = [0.0, 0.08 + (t * TAU).sin().abs() * 0.08, 0.0];
            f.ferret_yaw_rad = 0.52 + (t * TAU).sin() * 0.18;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.22, 0.0];
            f.vfx.ring_radius_m = 1.38;
            f.vfx.ring_color_rgb = prism;
            let orb_ang = -t * TAU * 1.15 - 0.85;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [
                orb_ang.cos() * 0.92,
                0.62 + orb_ang.sin() * 0.22,
                orb_ang.sin() * 0.46,
            ];
            f.vfx.projectile_radius_m = 0.13;
            f.vfx.projectile_color_rgb = prism;
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.0, 0.42, 0.0], prism, 18, 4.6);
            }
            // Inner band (props 0, 1): clockwise (-angle), phased so props flank left/right around t=1.55s.
            for i in 0..2 {
                let ang = -t * TAU * 1.15 + 0.15 + (i as f32) * PI;
                f.props[i].pos_m = [ang.cos() * 0.90, 0.56 + ang.sin() * 0.22, ang.sin() * 0.44];
                f.props[i].rot_euler_rad = [t * 6.0, -ang, t * 4.5];
            }
            // Outer band (props 2, 3 + dummy): counter-clockwise (+angle) with opposite vertical tilt.
            for i in 2..4 {
                let ang = t * TAU * 1.0 + 0.35 + ((i - 2) as f32) * PI;
                f.props[i].pos_m = [ang.cos() * 1.40, 0.72 - ang.sin() * 0.28, ang.sin() * 0.56];
                f.props[i].rot_euler_rad = [-t * 5.2, ang, -t * 4.8];
            }
            let d_ang = t * TAU * 1.0 + 1.15;
            f.dummy.pos_m = [
                d_ang.cos() * 1.40,
                0.70 - d_ang.sin() * 0.28,
                d_ang.sin() * 0.56,
            ];
            f.dummy.rot_euler_rad = [0.0, -d_ang, 0.38];
            f.dummy.panicked = true;
        }
        _ => {
            let sling = ease_out(t);
            f.ferret_yaw_rad = FRAC_PI_2 - 0.18;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.42, 0.0];
            f.vfx.ring_radius_m = lerp(1.42, 1.95, sling);
            f.vfx.ring_color_rgb = prism;
            f.camera_shake_m = shake_pulse(t, 0.065);
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.0, 0.58, 0.0], prism, 22, 6.0);
            }
            for i in 0..2 {
                let sign = if i == 0 { -1.0 } else { 1.0 };
                f.props[i].pos_m = [
                    lerp(0.78 * sign, 1.62 * sign, sling),
                    lerp(0.56, 0.0, sling) + (sling * PI).sin() * 0.55,
                    -0.46 * sign,
                ];
                f.props[i].rot_euler_rad = [sling * 7.0, i as f32, -sling * 6.0];
            }
            for i in 2..4 {
                let sign = if i == 2 { 1.0 } else { -1.0 };
                f.props[i].pos_m = [
                    lerp(1.10 * sign, 1.72 * sign, sling),
                    lerp(0.72, 0.0, sling) + (sling * PI).sin() * 0.62,
                    0.56 * sign,
                ];
                f.props[i].rot_euler_rad = [-sling * 6.5, i as f32, sling * 5.8];
            }
            f.dummy.pos_m = [lerp(1.38, 1.76, sling), (sling * PI).sin() * 0.98, 0.24];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -sling * 2.5];
            f.dummy.panicked = true;
        }
    }
}

/// 111. `XRayBlueprintSpecs` — emerald X-ray scan `cone` jolts the dummy skyward and pops 4
/// buried stage props + 3 glowing hidden treasure pops (`sticky_nodes[0..3]`) out of the ground.
fn eval_xray_scan(f: &mut PreviewFrame, phase: usize, t: f32) {
    let xray = GearKind::XRayBlueprintSpecs.accent_rgb();
    let loot_gold = [1.0, 0.88, 0.22];
    let loot_spots = [
        [-0.14_f32, 0.14, 0.42_f32],
        [0.36_f32, 0.14, -0.38_f32],
        [0.74_f32, 0.14, 0.28_f32],
    ];
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.06, 0.0, 0.0];

    match phase {
        0 => {
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.90, 0.44, 0.0];
            f.vfx.ring_radius_m = lerp(0.16, 0.88, ease_out(t));
            f.vfx.ring_color_rgb = xray;
            for prop in &mut f.props {
                prop.scale = 0.32;
            }
        }
        1 => {
            let sweep_z = (t * PI - FRAC_PI_2).sin() * 0.22;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.88, 0.44, 0.0];
            f.vfx.cone_dir = [1.0, 0.04, sweep_z];
            f.vfx.cone_length_m = 2.42;
            f.vfx.cone_radius_m = 0.84;
            f.vfx.cone_color_rgb = xray;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.06, 0.12, 0.0];
            f.vfx.ring_radius_m = 0.42 + (t * 18.0).sin().abs() * 0.42;
            f.vfx.ring_color_rgb = xray;
            if in_burst_window(t, 0.12) || in_burst_window(t, 0.48) {
                set_burst(f, [0.42, 0.36, 0.0], xray, 20, 5.2);
            }
            // Startled ribcage-jolt leap!
            f.dummy.pos_m = [
                1.06 + (t * 44.0).sin() * 0.06,
                (t * TAU * 2.0).sin().abs() * 0.84,
                0.0,
            ];
            f.dummy.lean_rad = (t * 42.0).sin() * 0.38;
            f.dummy.panicked = true;

            // Hidden props & sparkling bonus loot pop out of the ground!
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let p_u = ((t - i as f32 * 0.10) / 0.65).clamp(0.0, 1.0);
                prop.scale = lerp(0.32, 1.08, ease_out(p_u));
                prop.pos_m = [base[0], (p_u * PI).sin() * 0.78, base[2]];
                prop.rot_euler_rad = [p_u * 4.8, i as f32, -p_u * 4.2];
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                let l_u = ((t - i as f32 * 0.12) / 0.60).clamp(0.0, 1.0);
                let sp = loot_spots[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t >= i as f32 * 0.10,
                    pos_m: [sp[0], sp[1] + (l_u * PI).sin() * 0.74, sp[2]],
                    scale: lerp(0.30, 1.16, ease_out(l_u)),
                    pulse_t: l_u,
                    color_rgb: if i == 1 { loot_gold } else { xray },
                };
            }
        }
        _ => {
            let settle = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.42, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.65, settle);
            f.vfx.ring_color_rgb = xray;
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.42, 0.45, 0.0], loot_gold, 18, 4.8);
            }
            for i in 0..PREVIEW_STICKY_COUNT {
                let sp = loot_spots[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        sp[0],
                        sp[1] + (t * TAU * 1.5 + i as f32).sin().abs() * 0.22,
                        sp[2],
                    ],
                    scale: 1.12,
                    pulse_t: t,
                    color_rgb: if i == 1 { loot_gold } else { xray },
                };
            }
            f.dummy.pos_m = [1.06 + settle * 0.52, (settle * PI).sin() * 0.48, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -settle * 1.52];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.scale = 1.08;
                prop.pos_m = [base[0], (t * PI).sin() * 0.22, base[2]];
                prop.rot_euler_rad = [0.8, i as f32, -0.7];
            }
        }
    }
}

/// 112. `AuctioneerMonocle` — crowns Prop 0 as LOT #1 under a golden spotlight `beam`, pulls
/// bidders into a central scrum, then slams a giant golden gavel (`sticky_nodes[0]`) for SOLD!
fn eval_auction_scrum(f: &mut PreviewFrame, phase: usize, t: f32) {
    let gold = GearKind::AuctioneerMonocle.accent_rgb();
    let lot_x = 0.22_f32;
    f.ferret_pos_m = [-1.16, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;

    match phase {
        0 => {
            let crown = ease_out(t);
            f.props[0].pos_m = [lot_x, (t * PI).sin() * 0.14, 0.0];
            f.props[0].scale = lerp(1.0, 1.32, crown);
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [lot_x, 2.35, 0.0];
            f.vfx.beam_end_m = [lot_x, 0.02, 0.0];
            f.vfx.beam_radius_m = 0.16;
            f.vfx.beam_color_rgb = gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [lot_x, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.22, 1.18, crown);
            f.vfx.ring_color_rgb = gold;
            f.dummy.pos_m = [1.34, 0.0, 0.0];
        }
        1 => {
            let rush = ease_out(t);
            f.props[0].pos_m = [lot_x, 0.12 + (t * TAU * 3.0).sin().abs() * 0.12, 0.0];
            f.props[0].scale = 1.32;
            f.props[0].rot_euler_rad = [0.0, t * TAU * 2.0, 0.0];
            for i in 1..PREVIEW_PROP_COUNT {
                let base = RADIAL_PROP_REST[i];
                let ang = t * TAU * 1.4 + i as f32 * 2.1;
                f.props[i].pos_m = lerp3(
                    base,
                    [
                        lot_x + ang.cos() * 0.56,
                        (t * TAU * 3.0 + i as f32).sin().abs() * 0.34,
                        ang.sin() * 0.42,
                    ],
                    rush,
                );
                f.props[i].rot_euler_rad = [t * 4.5, ang, -t * 3.8];
            }
            // Dummy sprints inward wrestling over LOT #1!
            f.dummy.pos_m = [
                lerp(1.34, 0.56, rush),
                (t * TAU * 4.0).sin().abs() * 0.38,
                0.0,
            ];
            f.dummy.lean_rad = 0.52 * rush;
            f.dummy.panicked = true;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [lot_x, 2.35, 0.0];
            f.vfx.beam_end_m = [lot_x, 0.02, 0.0];
            f.vfx.beam_radius_m = 0.18;
            f.vfx.beam_color_rgb = gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [lot_x, 0.10, 0.0];
            f.vfx.ring_radius_m = 0.72 + (t * 14.0).sin().abs() * 0.32;
            f.vfx.ring_color_rgb = gold;
            // Giant golden SOLD! gavel rising overhead poised to slam.
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [lot_x, 1.32 + (t * PI).sin() * 0.12, 0.0],
                scale: 1.05,
                pulse_t: t,
                color_rgb: gold,
            };
            if in_burst_window(t, 0.0) {
                set_burst(f, [lot_x, 0.48, 0.0], gold, 16, 4.4);
            }
        }
        _ => {
            // SOLD!! Giant gavel slams down blasting the entire bidding scrum outward!
            let slam_t = (t / 0.24).clamp(0.0, 1.0);
            let blast = ease_out(((t - 0.18) / 0.82).clamp(0.0, 1.0));
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [lot_x, lerp(1.34, 0.18, ease_out(slam_t)), 0.0],
                scale: 1.18,
                pulse_t: blast,
                color_rgb: gold,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [lot_x, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.92, blast);
            f.vfx.ring_color_rgb = gold;
            f.camera_shake_m = shake_pulse(blast, 0.095);
            if in_burst_window(t, 0.18) {
                set_burst(f, [lot_x, 0.38, 0.0], gold, 24, 6.2);
            }
            f.props[0].pos_m = [lot_x, (blast * PI).sin() * 0.96, 0.0];
            f.props[0].scale = 1.25;
            for i in 1..PREVIEW_PROP_COUNT {
                let ang = (i as f32) * 2.1 + 0.4;
                f.props[i].pos_m = [
                    (lot_x + ang.cos() * (0.52 + blast * 1.10)).clamp(-1.55, 1.72),
                    (blast * PI).sin() * (0.88 + i as f32 * 0.08),
                    (ang.sin() * (0.42 + blast * 0.42)).clamp(-0.88, 0.88),
                ];
                f.props[i].rot_euler_rad = [blast * 7.2, ang, -blast * 6.4];
            }
            f.dummy.pos_m = [lerp(0.56, 1.72, blast), (blast * PI).sin() * 1.24, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -blast * 2.8];
            f.dummy.panicked = true;
        }
    }
}

/// 113. `PeriscopeVisor` — fires a terrain-skimming homing clockwork torpedo (`projectile` + wake
/// `tether`) that curves cleanly into the dummy before a towering cyan waterspout `cone`.
fn eval_homing_torpedo(f: &mut PreviewFrame, phase: usize, t: f32) {
    let aqua = GearKind::PeriscopeVisor.accent_rgb();
    let foam = [0.74, 0.96, 1.0];
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.10, 0.0, -0.20];

    match phase {
        0 => {
            f.ferret_yaw_rad = FRAC_PI_2 + (t * TAU).sin() * 0.38;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.24, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.18, 1.48, ease_out(t));
            f.vfx.ring_color_rgb = aqua;
        }
        1 => {
            let u = ease_out(t);
            let tx = lerp(-0.96, 1.06, u);
            let tz = (u * PI * 1.25).cos() * 0.50 - 0.14 * u;
            let prev_u = (u - 0.16).max(0.0);
            let px = lerp(-0.96, 1.06, prev_u);
            let pz = (prev_u * PI * 1.25).cos() * 0.50 - 0.14 * prev_u;

            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [tx, 0.22, tz];
            f.vfx.projectile_radius_m = 0.19;
            f.vfx.projectile_color_rgb = aqua;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [px, 0.16, pz];
            f.vfx.tether_end_m = [tx, 0.20, tz];
            f.vfx.tether_color_rgb = foam;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [tx, 0.08, tz];
            f.vfx.ring_radius_m = 0.44 + (t * 16.0).sin().abs() * 0.18;
            f.vfx.ring_color_rgb = aqua;
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.45) {
                set_burst(f, [tx, 0.22, tz], foam, 16, 4.4);
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((tx - base[0] + 0.35) / 0.80).clamp(0.0, 1.0);
                let side = if base[2] >= 0.0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + hit * 0.18,
                    (hit * PI).sin() * 0.46,
                    base[2] + side * hit * 0.28,
                ];
                prop.rot_euler_rad = [hit * 3.8, i as f32, -hit * 3.2];
            }
            f.dummy.panicked = t > 0.55;
            f.dummy.lean_rad = if t > 0.55 { -0.25 } else { 0.0 };
        }
        _ => {
            // Towering vertical cyan waterspout detonation!
            let spout = ease_out(t);
            f.vfx.cone_visible = t < 0.72;
            f.vfx.cone_origin_m = [1.10, 0.02, -0.20];
            f.vfx.cone_dir = [0.0, 1.0, 0.0];
            f.vfx.cone_length_m = 2.05;
            f.vfx.cone_radius_m = 0.64;
            f.vfx.cone_color_rgb = aqua;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.10, 0.12, -0.20];
            f.vfx.ring_radius_m = lerp(0.32, 1.84, spout);
            f.vfx.ring_color_rgb = aqua;
            f.camera_shake_m = shake_pulse(t, 0.085);
            if in_burst_window(t, 0.0) {
                set_burst(f, [1.10, 0.42, -0.20], foam, 24, 6.0);
            }
            f.dummy.pos_m = [1.10 + spout * 0.58, (spout * PI).sin() * 1.36, -0.20];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -spout * 3.0];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if base[2] >= 0.0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + 0.18 + spout * 0.22).clamp(-1.45, 1.72),
                    (spout * PI).sin() * 0.86,
                    (base[2] + side * 0.36).clamp(-0.90, 0.90),
                ];
                prop.rot_euler_rad = [spout * 6.2, i as f32, -spout * 5.4];
            }
        }
    }
}

/// 114. `Cinema3DGlasses` — splits the target into offset crimson-red and cyan stereoscopic ghost
/// echoes (`sticky_nodes[0..2]`) linked by a pinch `beam`, then snaps them together sky-popping all.
fn eval_anaglyph_snap(f: &mut PreviewFrame, phase: usize, t: f32) {
    let red = GearKind::Cinema3DGlasses.accent_rgb();
    let cyan = [0.12, 0.92, 0.98];
    let center_x = 0.84_f32;
    f.ferret_pos_m = [-1.14, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [center_x, 0.0, 0.0];

    match phase {
        0 => {
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [center_x, 0.24, 0.0];
            f.vfx.ring_radius_m = lerp(0.18, 1.02, ease_out(t));
            f.vfx.ring_color_rgb = red;
        }
        1 => {
            let split = (t * PI).sin().powf(0.55) * 0.58;
            let red_pos = [center_x - split, 0.44, 0.24];
            let cyan_pos = [center_x + split, 0.44, -0.24];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: red_pos,
                scale: 1.04,
                pulse_t: t,
                color_rgb: red,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: cyan_pos,
                scale: 1.04,
                pulse_t: t,
                color_rgb: cyan,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = red_pos;
            f.vfx.beam_end_m = cyan_pos;
            f.vfx.beam_radius_m = 0.055;
            f.vfx.beam_color_rgb = red;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [center_x, 0.12, 0.0];
            f.vfx.ring_radius_m = 0.45 + split * 0.85;
            f.vfx.ring_color_rgb = red;
            if in_burst_window(t, 0.0) {
                set_burst(f, [center_x, 0.48, 0.0], red, 16, 4.4);
            }
            f.dummy.pos_m = [center_x + (t * 42.0).sin() * 0.06, 0.08 + split * 0.16, 0.0];
            f.dummy.lean_rad = (t * 32.0).sin() * 0.28;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                prop.pos_m = [
                    (base[0] + side * split * 0.28).clamp(-1.45, 1.56),
                    split * 0.34,
                    base[2],
                ];
                prop.rot_euler_rad = [0.0, i as f32 + side * split * 2.0, side * 0.35];
            }
        }
        _ => {
            // Violent stereoscopic SNAP back together sky-popping dummy & clutter!
            let clap = (t / 0.20).clamp(0.0, 1.0);
            let pop = ease_out(((t - 0.16) / 0.84).clamp(0.0, 1.0));
            if t < 0.22 {
                let rem = (1.0 - clap) * 0.42;
                f.vfx.sticky_nodes[0] = PreviewStickyPose {
                    visible: true,
                    pos_m: [center_x - rem, 0.44, 0.12 * (1.0 - clap)],
                    scale: 1.0,
                    pulse_t: clap,
                    color_rgb: red,
                };
                f.vfx.sticky_nodes[1] = PreviewStickyPose {
                    visible: true,
                    pos_m: [center_x + rem, 0.44, -0.12 * (1.0 - clap)],
                    scale: 1.0,
                    pulse_t: clap,
                    color_rgb: cyan,
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [center_x, 0.24, 0.0];
            f.vfx.ring_radius_m = lerp(0.26, 1.84, pop);
            f.vfx.ring_color_rgb = cyan;
            f.camera_shake_m = shake_pulse(pop, 0.085);
            if in_burst_window(t, 0.16) {
                set_burst(f, [center_x, 0.48, 0.0], cyan, 24, 6.0);
            }
            f.dummy.pos_m = [center_x + pop * 0.72, (pop * PI).sin() * 1.38, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -pop * 3.2];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + pop * 0.30).clamp(-1.45, 1.66),
                    (pop * PI).sin() * (0.98 + i as f32 * 0.08),
                    (base[2] + side * pop * 0.34).clamp(-0.90, 0.90),
                ];
                prop.rot_euler_rad = [pop * 7.5, i as f32, -pop * 6.8];
            }
        }
    }
}

/// 115. `ArcWelderMask` — plasma-welds all 4 props into one rigid glowing sculpture cluster that
/// spins as a single rigid contraption when smacked, bowling the dummy.
fn eval_arc_welder(f: &mut PreviewFrame, phase: usize, t: f32) {
    let arc_blue = GearKind::ArcWelderMask.accent_rgb();
    let pivot = [0.38_f32, 0.26_f32, 0.0_f32];
    let local_offsets = [
        [0.48_f32, 0.0_f32, 0.0_f32],
        [-0.48_f32, 0.0_f32, 0.0_f32],
        [0.0_f32, 0.26_f32, 0.44_f32],
        [0.0_f32, 0.12_f32, -0.44_f32],
    ];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.26, 0.0, 0.0];

    match phase {
        0 => {
            let weld = ease_out(t);
            f.ferret_pos_m = [-1.06, 0.0, 0.0];
            for i in 0..PREVIEW_PROP_COUNT {
                let target = [
                    pivot[0] + local_offsets[i][0],
                    pivot[1] + local_offsets[i][1],
                    pivot[2] + local_offsets[i][2],
                ];
                f.props[i].pos_m = lerp3(RADIAL_PROP_REST[i], target, weld);
            }
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.74, 0.46, 0.0];
            f.vfx.beam_end_m = [pivot[0], pivot[1] + 0.18, pivot[2]];
            f.vfx.beam_radius_m = 0.055;
            f.vfx.beam_color_rgb = arc_blue;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [pivot[0], 0.12, pivot[2]];
            f.vfx.ring_radius_m = lerp(0.22, 0.92, weld);
            f.vfx.ring_color_rgb = arc_blue;
        }
        1 => {
            // Ferret darts in smacking one arm -> entire rigid 4-prop sculpture spins as ONE piece!
            let smack = ease_out((t / 0.28).clamp(0.0, 1.0));
            f.ferret_pos_m = [lerp(-1.06, -0.42, smack), (smack * PI).sin() * 0.18, 0.0];
            f.ferret_anim_input.horiz_speed_mps = if t < 0.28 { 14.0 } else { 0.0 };

            let spin_yaw = ease_out(t) * TAU * 1.85;
            let (sin_y, cos_y) = spin_yaw.sin_cos();
            let wobble = (t * TAU * 2.0).sin() * 0.14;
            for i in 0..PREVIEW_PROP_COUNT {
                let off = local_offsets[i];
                let rx = off[0] * cos_y - off[2] * sin_y;
                let rz = off[0] * sin_y + off[2] * cos_y;
                f.props[i].pos_m = [
                    pivot[0] + rx,
                    pivot[1] + off[1] + (t * PI).sin() * 0.18,
                    pivot[2] + rz,
                ];
                f.props[i].rot_euler_rad = [wobble, spin_yaw, -wobble];
            }
            // Glowing plasma weld struts connecting opposite ends of the rigid sculpture!
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = f.props[0].pos_m;
            f.vfx.beam_end_m = f.props[1].pos_m;
            f.vfx.beam_radius_m = 0.048;
            f.vfx.beam_color_rgb = arc_blue;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = f.props[2].pos_m;
            f.vfx.tether_end_m = f.props[3].pos_m;
            f.vfx.tether_color_rgb = [1.0, 0.68, 0.22];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [pivot[0], 0.12, pivot[2]];
            f.vfx.ring_radius_m = 0.72 + (t * 20.0).sin().abs() * 0.22;
            f.vfx.ring_color_rgb = arc_blue;
            if in_burst_window(t, 0.22) || in_burst_window(t, 0.60) {
                set_burst(f, [pivot[0] + 0.45, 0.42, 0.0], arc_blue, 18, 5.2);
            }
            let hit = ((t - 0.32) / 0.68).clamp(0.0, 1.0);
            f.dummy.pos_m = [1.26 + hit * 0.28, (hit * PI).sin() * 0.64, 0.0];
            f.dummy.lean_rad = -0.62 * hit;
            f.dummy.panicked = hit > 0.05;
        }
        _ => {
            let fin = ease_out(t);
            f.ferret_pos_m = [-0.42, 0.0, 0.0];
            let spin_yaw = TAU * 1.85 + fin * 1.8;
            let (sin_y, cos_y) = spin_yaw.sin_cos();
            for i in 0..PREVIEW_PROP_COUNT {
                let off = local_offsets[i];
                let rx = off[0] * cos_y - off[2] * sin_y;
                let rz = off[0] * sin_y + off[2] * cos_y;
                f.props[i].pos_m = [pivot[0] + rx, 0.12 + off[1] * 0.5, pivot[2] + rz];
                f.props[i].rot_euler_rad = [0.2, spin_yaw, -0.2];
            }
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = f.props[0].pos_m;
            f.vfx.beam_end_m = f.props[1].pos_m;
            f.vfx.beam_radius_m = 0.036;
            f.vfx.beam_color_rgb = arc_blue;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.26, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.66, fin);
            f.vfx.ring_color_rgb = arc_blue;
            if in_burst_window(t, 0.0) {
                set_burst(f, [1.26, 0.44, 0.0], arc_blue, 20, 5.4);
            }
            f.dummy.pos_m = [lerp(1.54, 1.74, fin), (fin * PI).sin() * 0.84, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55 * fin];
            f.dummy.panicked = true;
        }
    }
}

/// 116. `OperaSniperGlasses` — golden telescopic aim sightline (`beam`) locks onto the dummy and
/// drops a whistling 500 kg iron anvil (`projectile`) straight onto their head.
fn eval_anvil_snipe(f: &mut PreviewFrame, phase: usize, t: f32) {
    let gold = GearKind::OperaSniperGlasses.accent_rgb();
    let iron = [0.18, 0.20, 0.25];
    let target_x = 1.02_f32;
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [target_x, 0.0, 0.0];

    match phase {
        0 => {
            let zoom = ease_out(t);
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.94, 0.46, 0.0];
            f.vfx.beam_end_m = [target_x, 0.56, 0.0];
            f.vfx.beam_radius_m = 0.026;
            f.vfx.beam_color_rgb = gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [target_x, 0.07, 0.0];
            f.vfx.ring_radius_m = lerp(1.18, 0.42, zoom);
            f.vfx.ring_color_rgb = [0.96, 0.22, 0.18];
            f.dummy.lean_rad = (t * 10.0).sin() * 0.12;
        }
        1 => {
            let drop_end = 0.56_f32;
            if t < drop_end {
                let fall = (t / drop_end).clamp(0.0, 1.0);
                let anvil_y = lerp(1.66, 0.28, fall * fall);
                f.vfx.projectile_visible = true;
                f.vfx.projectile_pos_m = [target_x, anvil_y, 0.0];
                f.vfx.projectile_radius_m = 0.34;
                f.vfx.projectile_color_rgb = iron;
                f.vfx.tether_visible = true;
                f.vfx.tether_start_m = [target_x, (anvil_y + 0.65).min(2.15), 0.0];
                f.vfx.tether_end_m = [target_x, anvil_y, 0.0];
                f.vfx.tether_color_rgb = gold;
                f.vfx.beam_visible = true;
                f.vfx.beam_start_m = [-0.94, 0.46, 0.0];
                f.vfx.beam_end_m = [target_x, 0.52, 0.0];
                f.vfx.beam_radius_m = 0.022;
                f.vfx.beam_color_rgb = gold;
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [target_x, 0.07, 0.0];
                f.vfx.ring_radius_m = lerp(0.54, 0.28, fall);
                f.vfx.ring_color_rgb = [0.96, 0.22, 0.18];
                f.dummy.panicked = true;
                f.dummy.lean_rad = (t * 36.0).sin() * 0.24;
            } else {
                let impact = ease_out(((t - drop_end) / (1.0 - drop_end)).clamp(0.0, 1.0));
                f.vfx.projectile_visible = true;
                f.vfx.projectile_pos_m = [target_x, 0.28, 0.0];
                f.vfx.projectile_radius_m = 0.34;
                f.vfx.projectile_color_rgb = iron;
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [target_x, 0.10, 0.0];
                f.vfx.ring_radius_m = lerp(0.32, 1.82, impact);
                f.vfx.ring_color_rgb = [0.96, 0.22, 0.18];
                f.camera_shake_m = shake_pulse(impact, 0.10);
                if in_burst_window(t, drop_end) {
                    set_burst(f, [target_x, 0.34, 0.0], gold, 24, 6.2);
                }
                f.dummy.scale = 0.48;
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        (base[0] + (base[0] - target_x) * 0.35 * impact).clamp(-1.45, 1.66),
                        (impact * PI).sin() * 0.96,
                        (base[2] + side * impact * 0.36).clamp(-0.90, 0.90),
                    ];
                    prop.rot_euler_rad = [impact * 6.8, i as f32, -impact * 5.8];
                }
            }
        }
        _ => {
            let pop = ease_out(t);
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = [target_x, 0.26, 0.0];
            f.vfx.projectile_radius_m = 0.34;
            f.vfx.projectile_color_rgb = iron;
            f.dummy.pos_m = [target_x + pop * 0.58, (pop * PI).sin() * 0.44, 0.0];
            f.dummy.scale = lerp(0.48, 0.88, pop);
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.48 * pop];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + (base[0] - target_x) * 0.35).clamp(-1.45, 1.66),
                    0.0,
                    base[2] + side * 0.36,
                ];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

/// 117. `SudsFoamBeard` — sprays expanding iridescent soap-foam hills (`sticky_nodes[0..3]` +
/// central puff `dome`) that buoy and cushion bouncy rebounds.
fn eval_foam_hills(f: &mut PreviewFrame, phase: usize, t: f32) {
    let suds = GearKind::SudsFoamBeard.accent_rgb();
    let mounds = [
        [-0.22_f32, 0.16, 0.30_f32],
        [0.38_f32, 0.16, -0.26_f32],
        [0.96_f32, 0.16, 0.20_f32],
    ];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();

    match phase {
        0 => {
            let spray = ease_out(t);
            f.ferret_pos_m = [-1.08, 0.0, 0.0];
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.82, 0.36, 0.0];
            f.vfx.cone_dir = [1.0, -0.06, 0.0];
            f.vfx.cone_length_m = 2.05;
            f.vfx.cone_radius_m = 0.68;
            f.vfx.cone_color_rgb = suds;
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t > i as f32 * 0.22,
                    pos_m: mounds[i],
                    scale: lerp(0.28, 0.64, spray),
                    pulse_t: spray,
                    color_rgb: suds,
                };
            }
            f.dummy.pos_m = [1.06, 0.0, 0.16];
        }
        1 => {
            let swell = ease_out(t);
            // Ferret bounds onto Mound 0 while all foam hills inflate dramatically!
            f.ferret_pos_m = [
                lerp(-1.08, -0.22, swell),
                (t * TAU * 1.5).sin().abs() * 0.68,
                lerp(0.0, 0.28, swell),
            ];
            f.ferret_anim_input.on_floor = false;
            for i in 0..PREVIEW_STICKY_COUNT {
                let m = mounds[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [m[0], lerp(0.18, 0.42, swell), m[2]],
                    scale: lerp(0.64, 1.44, swell),
                    pulse_t: swell,
                    color_rgb: suds,
                };
            }
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.36, 0.32, 0.0];
            f.vfx.dome_radius_m = lerp(0.36, 0.84, swell);
            f.vfx.dome_color_rgb = suds;
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.45) {
                set_burst(f, [0.36, 0.56, 0.0], suds, 18, 4.4);
            }
            f.dummy.pos_m = [1.02, 0.26 + (t * TAU * 2.5).sin().abs() * 0.84, 0.16];
            f.dummy.lean_rad = (t * TAU * 2.5).cos() * 0.36;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [
                    base[0],
                    0.22 + (t * TAU * 2.0 + i as f32 * 1.2).sin().abs() * 0.72,
                    base[2],
                ];
                prop.rot_euler_rad = [t * 4.5, i as f32, -t * 3.8];
            }
        }
        _ => {
            let pop = ease_out(t);
            f.ferret_pos_m = [-0.22, (t * PI).sin() * 0.42, 0.28];
            for i in 0..PREVIEW_STICKY_COUNT {
                let m = mounds[i];
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [m[0], 0.42, m[2]],
                    scale: lerp(1.44, 1.15, pop),
                    pulse_t: 1.0 - pop * 0.4,
                    color_rgb: suds,
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.42, 0.22, 0.0];
            f.vfx.ring_radius_m = lerp(0.38, 1.76, pop);
            f.vfx.ring_color_rgb = suds;
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.42, 0.54, 0.0], suds, 22, 5.4);
            }
            f.dummy.pos_m = [1.02 + pop * 0.68, (pop * PI).sin() * 1.18, 0.16];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -pop * 2.2];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + pop * 0.34).clamp(-1.45, 1.70),
                    (pop * PI).sin() * 0.76,
                    base[2] + side * pop * 0.26,
                ];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

/// 118. `HypnoParadeSpecs` — mesmerizes the dummy and props into a high-stepping breadcrumb
/// marching band actively following the ferret's curved footpath until star-burst dismissal.
fn eval_hypno_parade(f: &mut PreviewFrame, phase: usize, t: f32) {
    let magenta = GearKind::HypnoParadeSpecs.accent_rgb();
    let parade_pt = |s: f32| -> [f32; 3] {
        let u = s.clamp(-0.6, 1.0);
        [
            lerp(-0.96, 0.88, u.clamp(0.0, 1.0)) + u.min(0.0) * 0.95,
            0.0,
            (u * TAU).sin() * 0.42,
        ]
    };

    match phase {
        0 => {
            f.ferret_pos_m = [-1.02, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.02, 0.34, 0.0];
            f.vfx.ring_radius_m = lerp(0.20, 1.48, ease_out(t));
            f.vfx.ring_color_rgb = magenta;
            f.dummy.pos_m = [-0.36, (t * PI).sin() * 0.16, 0.18];
            f.dummy.rot_euler_rad = [0.0, FRAC_PI_2, 0.0];
        }
        1 => {
            let fp = parade_pt(t);
            let f_hop = (t * TAU * 5.0).sin().abs() * 0.18;
            f.ferret_pos_m = [fp[0], f_hop, fp[2]];
            f.ferret_yaw_rad = FRAC_PI_2 - (t * TAU).cos() * 0.36;
            f.ferret_anim_input.horiz_speed_mps = 12.0;
            f.ferret_anim_input.is_sprinting = true;

            let dp = parade_pt(t - 0.22);
            let d_hop = (t * TAU * 5.0 + 0.9).sin().abs() * 0.26;
            f.dummy.pos_m = [dp[0], d_hop, dp[2]];
            f.dummy.rot_euler_rad = [0.0, FRAC_PI_2 - ((t - 0.22) * TAU).cos() * 0.36, 0.0];
            f.dummy.lean_rad = (t * TAU * 5.0).sin() * 0.22;
            f.dummy.panicked = true;

            for (i, prop) in f.props.iter_mut().enumerate() {
                let lag = t - 0.34 - (i as f32) * 0.12;
                let pp = parade_pt(lag);
                let hop = (t * TAU * 5.0 + (i as f32 + 2.0) * 0.8).sin().abs() * 0.24;
                prop.pos_m = [pp[0].clamp(-1.52, 1.48), hop, pp[2]];
                prop.rot_euler_rad = [0.0, (lag * TAU).cos() * 0.4, (t * 14.0).sin() * 0.24];
            }

            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [fp[0], f_hop + 0.34, fp[2]];
            f.vfx.tether_end_m = [dp[0], d_hop + 0.42, dp[2]];
            f.vfx.tether_color_rgb = magenta;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fp[0], 0.12, fp[2]];
            f.vfx.ring_radius_m = 0.58;
            f.vfx.ring_color_rgb = magenta;
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.50) {
                set_burst(f, [fp[0], 0.46, fp[2]], magenta, 14, 3.8);
            }
        }
        _ => {
            let pop = ease_out(t);
            f.ferret_pos_m = [0.88, (t * PI).sin() * 0.26, 0.0];
            f.ferret_yaw_rad = 0.25;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.22, 0.20, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.92, pop);
            f.vfx.ring_color_rgb = magenta;
            if in_burst_window(t, 0.0) {
                set_burst(f, [0.22, 0.52, 0.0], magenta, 24, 5.8);
            }
            f.dummy.pos_m = [
                lerp(0.42, 1.66, pop),
                (pop * PI).sin() * 1.18,
                lerp(-0.34, 0.38, pop),
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -pop * 2.8];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = (i as f32) * FRAC_PI_2 + 0.45;
                prop.pos_m = [
                    (0.18 + ang.cos() * (0.45 + pop * 1.15)).clamp(-1.55, 1.70),
                    (pop * PI).sin() * 0.88,
                    (ang.sin() * (0.35 + pop * 0.48)).clamp(-0.88, 0.88),
                ];
                prop.rot_euler_rad = [pop * 6.8, ang, -pop * 5.8];
            }
        }
    }
}

/// 119. `ThermalLockNvgs` — sweeps a neon-green thermal recon `cone` and ripples 3 curving homing
/// micro-darts (`sticky_nodes[0..3]`) plus a tracer dart (`projectile`) across multiple targets.
fn eval_thermal_darts(f: &mut PreviewFrame, phase: usize, t: f32) {
    let nvg_green = GearKind::ThermalLockNvgs.accent_rgb();
    let launch_origin = [-0.94_f32, 0.50_f32, 0.0_f32];
    let targets = [
        [0.32_f32, 0.32_f32, 0.52_f32],
        [0.68_f32, 0.34_f32, -0.46_f32],
        [1.08_f32, 0.58_f32, 0.0_f32],
    ];
    f.ferret_pos_m = [-1.20, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.08, 0.0, 0.0];

    match phase {
        0 => {
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.92, 0.46, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 2.42;
            f.vfx.cone_radius_m = 0.88;
            f.vfx.cone_color_rgb = nvg_green;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.08, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.95, 0.34, ease_out(t));
            f.vfx.ring_color_rgb = nvg_green;
        }
        1 => {
            // Rapid staggered ripple of 3 curving homing micro-darts!
            let starts = [0.0_f32, 0.14_f32, 0.26_f32];
            for i in 0..PREVIEW_STICKY_COUNT {
                let u = ((t - starts[i]) / 0.56).clamp(0.0, 1.0);
                let dst = targets[i];
                let curve_z = (u * PI).sin() * (if i % 2 == 0 { 0.48 } else { -0.48 });
                let curve_y = (u * PI).sin() * (0.42 + i as f32 * 0.14);
                let p = lerp3(launch_origin, dst, ease_out(u));
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t >= starts[i] && u < 0.98,
                    pos_m: [p[0], p[1] + curve_y, p[2] + curve_z],
                    scale: 0.96,
                    pulse_t: u,
                    color_rgb: nvg_green,
                };
            }
            // Extra rapid 4th dart (`projectile`) + live laser lock `beam` on dummy.
            let p4_u = ((t - 0.18) / 0.52).clamp(0.0, 1.0);
            let p4 = lerp3(launch_origin, [1.04, 0.38, 0.54], ease_out(p4_u));
            f.vfx.projectile_visible = t >= 0.18 && p4_u < 0.98;
            f.vfx.projectile_pos_m = [p4[0], p4[1] + (p4_u * PI).sin() * 0.48, p4[2]];
            f.vfx.projectile_radius_m = 0.12;
            f.vfx.projectile_color_rgb = nvg_green;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = launch_origin;
            f.vfx.beam_end_m = [1.08, 0.56, 0.0];
            f.vfx.beam_radius_m = 0.028;
            f.vfx.beam_color_rgb = nvg_green;
            if in_burst_window(t, 0.54) || in_burst_window(t, 0.78) {
                set_burst(f, [1.08, 0.56, 0.0], nvg_green, 18, 5.4);
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((t - 0.36 - i as f32 * 0.08) / 0.45).clamp(0.0, 1.0);
                prop.pos_m = [base[0] + hit * 0.28, (hit * PI).sin() * 0.64, base[2]];
                prop.rot_euler_rad = [hit * 5.2, i as f32, -hit * 4.5];
            }
            let d_hit = ((t - 0.68) / 0.32).clamp(0.0, 1.0);
            f.dummy.pos_m = [1.08 + d_hit * 0.32, (d_hit * PI).sin() * 0.66, 0.0];
            f.dummy.lean_rad = -0.54 * d_hit;
            f.dummy.panicked = d_hit > 0.05;
        }
        _ => {
            let pop = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.08, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.72, pop);
            f.vfx.ring_color_rgb = nvg_green;
            f.camera_shake_m = shake_pulse(t, 0.065);
            if in_burst_window(t, 0.0) {
                set_burst(f, [1.08, 0.50, 0.0], nvg_green, 20, 5.4);
            }
            f.dummy.pos_m = [lerp(1.40, 1.74, pop), (pop * PI).sin() * 0.92, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.56 * pop];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + 0.32).clamp(-1.45, 1.72),
                    0.0,
                    base[2] + side * 0.28,
                ];
                prop.rot_euler_rad = [1.3, i as f32, -1.1];
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Back (120..125)
// ---------------------------------------------------------------------------

/// 120. `SeesawPlankPack` — deploys a tilting 5 m fulcrum seesaw plank (`beam` + fulcrum `ring`);
/// ferret slams Side B to catapult Side A's dummy and props skyward.
fn eval_seesaw_catapult(f: &mut PreviewFrame, phase: usize, t: f32) {
    let orange = GearKind::SeesawPlankPack.accent_rgb();
    let fulcrum_x = 0.15_f32;
    let left_x = -0.85_f32;
    let right_x = 1.15_f32;
    f.ferret_yaw_rad = FRAC_PI_2;

    match phase {
        0 => {
            let prep = ease_out(t);
            let left_y = 0.52;
            let right_y = 0.08;
            // Ferret hops up directly above Side B (max y = 0.90 <= 1.00 m) ready to slam!
            f.ferret_pos_m = [left_x, lerp(0.56, 0.90, prep), 0.0];
            f.ferret_anim_input.on_floor = false;
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [left_x, left_y, 0.0];
            f.vfx.beam_end_m = [right_x, right_y, 0.0];
            f.vfx.beam_radius_m = 0.095;
            f.vfx.beam_color_rgb = orange;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fulcrum_x, 0.06, 0.0];
            f.vfx.ring_radius_m = 0.34;
            f.vfx.ring_color_rgb = orange;

            f.dummy.pos_m = [1.04, 0.10, 0.0];
            f.props[0].pos_m = [0.84, 0.12, 0.32];
            f.props[1].pos_m = [0.96, 0.10, -0.32];
            f.props[2].pos_m = [-1.24, 0.0, 0.44];
            f.props[3].pos_m = [-1.18, 0.0, -0.44];
        }
        1 => {
            // Fast slam on Side B (0.0..0.20) snaps Side A upward catapulting dummy & props high!
            let slam = ease_out((t / 0.20).clamp(0.0, 1.0));
            let launch = ease_out(((t - 0.12) / 0.88).clamp(0.0, 1.0));
            let left_y = lerp(0.52, 0.08, slam);
            let right_y = lerp(0.08, 0.56, slam);
            f.ferret_pos_m = [left_x, lerp(0.90, 0.12, slam), 0.0];
            f.ferret_anim_input.on_floor = slam > 0.85;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [left_x, left_y, 0.0];
            f.vfx.beam_end_m = [right_x, right_y, 0.0];
            f.vfx.beam_radius_m = 0.095;
            f.vfx.beam_color_rgb = orange;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [right_x, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.56, launch);
            f.vfx.ring_color_rgb = orange;
            f.camera_shake_m = shake_pulse(launch, 0.085);
            if in_burst_window(t, 0.14) {
                set_burst(f, [right_x, 0.56, 0.0], orange, 22, 6.0);
            }
            // Skyward catapult apex stays cleanly <= 1.44 m (inside studio frame)!
            f.dummy.pos_m = [
                lerp(1.04, 1.58, launch),
                0.12 + (launch * PI).sin() * 1.32,
                0.0,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -launch * TAU];
            f.dummy.panicked = true;

            f.props[0].pos_m = [
                lerp(0.84, 1.48, launch),
                0.12 + (launch * PI).sin() * 1.18,
                0.34,
            ];
            f.props[0].rot_euler_rad = [launch * 8.0, 0.4, -launch * 7.2];
            f.props[1].pos_m = [
                lerp(0.96, 1.52, launch),
                0.12 + (launch * PI).sin() * 1.06,
                -0.34,
            ];
            f.props[1].rot_euler_rad = [-launch * 7.2, -0.5, launch * 6.5];
            f.props[2].pos_m = [-1.24, (slam * PI).sin() * 0.24, 0.44];
            f.props[3].pos_m = [-1.18, (slam * PI).sin() * 0.24, -0.44];
        }
        _ => {
            let rock = (t * TAU).sin() * 0.14 * (1.0 - t);
            f.ferret_pos_m = [left_x - 0.24 * ease_out(t), 0.0, 0.0];
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [left_x, 0.30 + rock, 0.0];
            f.vfx.beam_end_m = [right_x, 0.30 - rock, 0.0];
            f.vfx.beam_radius_m = 0.095;
            f.vfx.beam_color_rgb = orange;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fulcrum_x, 0.06, 0.0];
            f.vfx.ring_radius_m = 0.38;
            f.vfx.ring_color_rgb = orange;
            f.dummy.pos_m = [1.62, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            f.props[0].pos_m = [1.50, 0.0, 0.34];
            f.props[0].rot_euler_rad = [1.4, 0.4, -1.2];
            f.props[1].pos_m = [1.54, 0.0, -0.34];
            f.props[1].rot_euler_rad = [-1.3, -0.5, 1.1];
            f.props[2].pos_m = [-1.24, 0.0, 0.44];
            f.props[3].pos_m = [-1.18, 0.0, -0.44];
        }
    }
}

/// 121. `ConveyorBeltPack` — unrolls a motorized treadmill belt (`beam` + 3 pulsing roller pads
/// `sticky_nodes[0..3]`) whisking props, dummy, and sprinting ferret smoothly along `+X`.
fn eval_conveyor_strip(f: &mut PreviewFrame, phase: usize, t: f32) {
    let belt_gold = GearKind::ConveyorBeltPack.accent_rgb();
    let rollers = [-0.68_f32, 0.04_f32, 0.76_f32];
    f.ferret_yaw_rad = FRAC_PI_2;

    match phase {
        0 => {
            let unroll = ease_out(t);
            f.ferret_pos_m = [-1.24, 0.0, 0.0];
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-1.10, 0.08, 0.0];
            f.vfx.beam_end_m = [lerp(-0.85, 1.18, unroll), 0.08, 0.0];
            f.vfx.beam_radius_m = 0.11;
            f.vfx.beam_color_rgb = belt_gold;
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: unroll > i as f32 * 0.25,
                    pos_m: [rollers[i], 0.0, 0.0],
                    scale: lerp(0.25, 0.92, unroll),
                    pulse_t: unroll,
                    color_rgb: belt_gold,
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                prop.pos_m = [
                    -0.72 + (i as f32) * 0.42,
                    0.08,
                    if i % 2 == 0 { 0.22 } else { -0.22 },
                ];
            }
            f.dummy.pos_m = [0.64, 0.08, 0.0];
        }
        1 => {
            // Active 16 m/s treadmill strip whisking everyone steadily right (+X)!
            f.ferret_pos_m = [
                lerp(-1.12, 0.24, ease_out(t)),
                (t * TAU * 3.0).sin().abs() * 0.10,
                0.0,
            ];
            f.ferret_anim_input.horiz_speed_mps = 16.0;
            f.ferret_anim_input.is_sprinting = true;

            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-1.10, 0.08, 0.0];
            f.vfx.beam_end_m = [1.18, 0.08, 0.0];
            f.vfx.beam_radius_m = 0.11;
            f.vfx.beam_color_rgb = belt_gold;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.88, 0.24, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 2.15;
            f.vfx.cone_radius_m = 0.44;
            f.vfx.cone_color_rgb = belt_gold;

            for i in 0..PREVIEW_STICKY_COUNT {
                let wave = ((t * 4.0 - i as f32 * 0.30).fract()).clamp(0.0, 1.0);
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [rollers[i], 0.0, 0.0],
                    scale: 0.92,
                    pulse_t: wave,
                    color_rgb: belt_gold,
                };
            }
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.55) {
                set_burst(f, [1.18, 0.24, 0.0], belt_gold, 16, 5.0);
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let start_x = -0.72 + (i as f32) * 0.42;
                let x = (start_x + t * 1.38).min(1.68);
                let drop = ((x - 1.18) / 0.50).clamp(0.0, 1.0);
                prop.pos_m = [
                    x,
                    0.08 + (drop * PI).sin() * 0.52,
                    if i % 2 == 0 { 0.22 } else { -0.22 },
                ];
                prop.rot_euler_rad = [0.0, i as f32, -t * 6.5];
            }
            let d_x = lerp(0.64, 1.62, ease_out(t));
            let d_drop = ((d_x - 1.18) / 0.44).clamp(0.0, 1.0);
            f.dummy.pos_m = [d_x, 0.08 + (d_drop * PI).sin() * 0.68, 0.0];
            f.dummy.lean_rad = -0.45 - d_drop * 0.55;
            f.dummy.panicked = true;
        }
        _ => {
            let dump = ease_out(t);
            f.ferret_pos_m = [0.24, 0.08, 0.0];
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-1.10, 0.08, 0.0];
            f.vfx.beam_end_m = [1.18, 0.08, 0.0];
            f.vfx.beam_radius_m = 0.11;
            f.vfx.beam_color_rgb = belt_gold;
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [rollers[i], 0.0, 0.0],
                    scale: 0.92,
                    pulse_t: 0.2,
                    color_rgb: belt_gold,
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.26, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.54, dump);
            f.vfx.ring_color_rgb = belt_gold;
            if in_burst_window(t, 0.0) {
                set_burst(f, [1.26, 0.36, 0.0], belt_gold, 18, 5.2);
            }
            f.dummy.pos_m = [lerp(1.62, 1.76, dump), (dump * PI).sin() * 0.42, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    1.46 + (i as f32) * 0.07,
                    0.0,
                    side * (0.28 + (i as f32) * 0.12),
                ];
                prop.rot_euler_rad = [1.3, i as f32, -1.2];
            }
        }
    }
}

/// 122. `ChromeToasterPack` — heats coils warm orange, then *DING!* launches TWO giant spinning
/// buttered-toast frisbees (`sticky_nodes[0..2]`) forward while popping the ferret skyward
/// (strictly `y <= 0.92 m`).
fn eval_chrome_toaster(f: &mut PreviewFrame, phase: usize, t: f32) {
    let heat_orange = [1.0, 0.56, 0.14];
    let toast_gold = [0.96, 0.76, 0.30];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.14, 0.0, 0.0];

    match phase {
        0 => {
            let warm = ease_out(t);
            f.ferret_pos_m = [-0.96 + (t * 42.0).sin() * 0.04, 0.0, 0.0];
            f.ferret_anim_input.is_crouching = true;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-0.96, 0.36, 0.0];
            f.vfx.dome_radius_m = lerp(0.28, 0.52, warm);
            f.vfx.dome_color_rgb = heat_orange;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.96, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.20, 0.96, warm);
            f.vfx.ring_color_rgb = heat_orange;
        }
        1 => {
            // DING!! Ferret pops cleanly skyward (<= 0.92 m) + twin spinning toast frisbees fly!
            let fly = ease_out(t);
            let fy = (t * PI).sin() * 0.92;
            f.ferret_pos_m = [lerp(-0.96, -0.76, fly), fy, 0.0];
            f.ferret_pitch_rad = -t * TAU;
            f.ferret_anim_input.on_floor = fy < 0.04;
            f.ferret_anim_input.air_flipped = true;

            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.88, 0.18, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.72, fly);
            f.vfx.ring_color_rgb = toast_gold;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if in_burst_window(t, 0.0) {
                set_burst(f, [-0.88, 0.52, 0.0], toast_gold, 22, 5.8);
            }
            for i in 0..2 {
                let z_lane = if i == 0 { -0.28_f32 } else { 0.28_f32 };
                let u = ((t - i as f32 * 0.08) / 0.92).clamp(0.0, 1.0);
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        lerp(-0.78, 1.48, ease_out(u)),
                        0.52 + (u * PI).sin() * 0.26,
                        z_lane,
                    ],
                    scale: 1.18,
                    pulse_t: u,
                    color_rgb: toast_gold,
                };
            }
            let hit = ((t - 0.34) / 0.66).clamp(0.0, 1.0);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + hit * 0.42).clamp(-1.45, 1.66),
                    (hit * PI).sin() * (0.76 + i as f32 * 0.08),
                    base[2] + side * hit * 0.34,
                ];
                prop.rot_euler_rad = [hit * 6.4, i as f32, -hit * 5.6];
            }
            if hit > 0.12 {
                let dh = ((hit - 0.12) / 0.88).clamp(0.0, 1.0);
                f.dummy.pos_m = [1.14 + dh * 0.54, (dh * PI).sin() * 1.04, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -dh * 2.4];
                f.dummy.panicked = true;
            }
        }
        _ => {
            let settle = ease_out(t);
            f.ferret_pos_m = [-0.76, 0.0, 0.0];
            for i in 0..2 {
                let z_lane = if i == 0 { -0.28_f32 } else { 0.28_f32 };
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: t < 0.48,
                    pos_m: [lerp(1.48, 1.72, settle), lerp(0.52, 0.18, settle), z_lane],
                    scale: lerp(1.18, 0.72, settle),
                    pulse_t: settle,
                    color_rgb: toast_gold,
                };
            }
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.32, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.32, 1.56, settle);
            f.vfx.ring_color_rgb = toast_gold;
            f.dummy.pos_m = [1.68, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + 0.42).clamp(-1.45, 1.66),
                    0.0,
                    base[2] + side * 0.34,
                ];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
        }
    }
}

/// 123. `StuntKitePack` — tethered overhead diamond kite (`projectile` + taut `tether`) carving
/// figure-8 wind swoops that surf-pull the ferret while its ribbon tail (`beam`) clotheslines all.
fn eval_stunt_kite(f: &mut PreviewFrame, phase: usize, t: f32) {
    let kite_red = GearKind::StuntKitePack.accent_rgb();
    let breeze = [0.84, 0.96, 1.0];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.08, 0.0, 0.0];

    match phase {
        0 => {
            let launch = ease_out(t);
            let fx = -1.04_f32;
            let kite = [lerp(-0.96, -0.34, launch), lerp(0.68, 1.38, launch), 0.0];
            f.ferret_pos_m = [fx, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = kite;
            f.vfx.projectile_radius_m = 0.23;
            f.vfx.projectile_color_rgb = kite_red;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [fx, 0.42, 0.0];
            f.vfx.tether_end_m = kite;
            f.vfx.tether_color_rgb = breeze;
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-1.18, 0.36, 0.0];
            f.vfx.cone_dir = [0.76, 0.65, 0.0];
            f.vfx.cone_length_m = 1.65;
            f.vfx.cone_radius_m = 0.56;
            f.vfx.cone_color_rgb = breeze;
        }
        1 => {
            let ang = t * TAU * 1.4;
            let k_off = figure_eight_offset(ang, 1.08, 0.12, 0.34);
            let kite = [0.12 + k_off[0], 1.38 + k_off[1], k_off[2]];
            let tail = [
                (kite[0] + 0.48).clamp(-1.40, 1.56),
                0.46 + (t * TAU * 2.0).sin() * 0.16,
                -kite[2] * 0.65,
            ];
            let fx = lerp(-0.96, 0.54, ease_out(t));
            let fy = 0.24 + (t * TAU).sin().abs() * 0.52; // Peak 0.76 m <= 1.00 m
            let fz = (t * TAU).sin() * 0.30;
            f.ferret_pos_m = [fx, fy, fz];
            f.ferret_yaw_rad = FRAC_PI_2 - (t * TAU).cos() * 0.28;
            f.ferret_roll_rad = -(t * TAU).sin() * 0.32;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.horiz_speed_mps = 15.0;

            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = kite;
            f.vfx.projectile_radius_m = 0.24;
            f.vfx.projectile_color_rgb = kite_red;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [fx, fy + 0.36, fz];
            f.vfx.tether_end_m = kite;
            f.vfx.tether_color_rgb = breeze;
            // Flowing glowing crimson ribbon tail clotheslining props & dummy!
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = kite;
            f.vfx.beam_end_m = tail;
            f.vfx.beam_radius_m = 0.048;
            f.vfx.beam_color_rgb = kite_red;
            if in_burst_window(t, 0.0) || in_burst_window(t, 0.48) {
                set_burst(f, tail, kite_red, 16, 4.8);
            }
            let sweep = ((t - 0.24) / 0.76).clamp(0.0, 1.0);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + sweep * 0.32).clamp(-1.45, 1.62),
                    (sweep * PI).sin() * (0.76 + i as f32 * 0.08),
                    base[2] + side * sweep * 0.32,
                ];
                prop.rot_euler_rad = [sweep * 6.2, i as f32, -sweep * 5.2];
            }
            if sweep > 0.14 {
                let dh = ((sweep - 0.14) / 0.86).clamp(0.0, 1.0);
                f.dummy.pos_m = [1.08 + dh * 0.56, (dh * PI).sin() * 0.96, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -dh * 2.4];
                f.dummy.panicked = true;
            }
        }
        _ => {
            let land = ease_out(t);
            let fy = lerp(0.32, 0.0, land);
            let fx = lerp(0.54, 0.36, land);
            let kite = [0.58, lerp(1.42, 1.24, land), 0.0];
            f.ferret_pos_m = [fx, fy, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.18;
            f.ferret_anim_input.on_floor = fy < 0.04;
            f.vfx.projectile_visible = true;
            f.vfx.projectile_pos_m = kite;
            f.vfx.projectile_radius_m = 0.22;
            f.vfx.projectile_color_rgb = kite_red;
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [fx, fy + 0.36, 0.0];
            f.vfx.tether_end_m = kite;
            f.vfx.tether_color_rgb = breeze;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.24, 1.38, land);
            f.vfx.ring_color_rgb = kite_red;
            if in_burst_window(t, 0.0) {
                set_burst(f, [1.56, 0.42, 0.0], kite_red, 18, 4.8);
            }
            f.dummy.pos_m = [1.66, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + 0.32).clamp(-1.45, 1.62),
                    0.0,
                    base[2] + side * 0.32,
                ];
                prop.rot_euler_rad = [1.3, i as f32, -1.1];
            }
        }
    }
}

/// 124. `ZiplineSpoolPack` — anchors Post A and Post B (`sticky_nodes[0..2]`), spans a glowing
/// sloped steel cable (`beam`), and zips the ferret cleanly across at high speed (`y <= 0.92 m`).
fn eval_zipline_spool(f: &mut PreviewFrame, phase: usize, t: f32) {
    let spool_gold = GearKind::ZiplineSpoolPack.accent_rgb();
    let cable_cyan = [0.22, 0.92, 1.0];
    let post_a = [-1.22_f32, 0.0_f32, 0.0_f32];
    let post_b = [1.22_f32, 0.0_f32, 0.0_f32];
    let anchor_a = [-1.22_f32, 1.12_f32, 0.0_f32];
    let anchor_b = [1.22_f32, 0.80_f32, 0.0_f32];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.props = right_side_rest_props();
    f.dummy.pos_m = [0.76, 0.0, 0.10];

    match phase {
        0 => {
            let span = ease_out(t);
            f.ferret_pos_m = [-1.18, 0.0, 0.0];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: post_a,
                scale: lerp(0.30, 0.95, (t * 2.5).min(1.0)),
                pulse_t: t,
                color_rgb: spool_gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: t > 0.38,
                pos_m: post_b,
                scale: lerp(0.30, 0.95, ((t - 0.38) / 0.62).clamp(0.0, 1.0)),
                pulse_t: t,
                color_rgb: spool_gold,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = anchor_a;
            f.vfx.beam_end_m = lerp3(anchor_a, anchor_b, span);
            f.vfx.beam_radius_m = 0.042;
            f.vfx.beam_color_rgb = cable_cyan;
        }
        1 => {
            let u = ease_out(t);
            let fx = lerp(-1.10, 1.08, u);
            let cable_y = lerp(anchor_a[1], anchor_b[1], u) - (u * PI).sin() * 0.08;
            let fy = (cable_y - 0.20).clamp(0.0, 0.94); // Always <= 0.94 m <= 1.00 m!
            f.ferret_pos_m = [fx, fy, 0.0];
            f.ferret_pitch_rad = 0.14;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.horiz_speed_mps = 22.0;
            f.ferret_anim_input.is_sprinting = true;

            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: post_a,
                scale: 0.95,
                pulse_t: 0.25,
                color_rgb: spool_gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: post_b,
                scale: 0.95,
                pulse_t: 0.25,
                color_rgb: spool_gold,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = anchor_a;
            f.vfx.beam_end_m = anchor_b;
            f.vfx.beam_radius_m = 0.042;
            f.vfx.beam_color_rgb = cable_cyan;
            // Pulley hanger tether from ferret back up to sliding cable point!
            f.vfx.tether_visible = true;
            f.vfx.tether_start_m = [fx, fy + 0.18, 0.0];
            f.vfx.tether_end_m = [fx, cable_y, 0.0];
            f.vfx.tether_color_rgb = spool_gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, cable_y, 0.0];
            f.vfx.ring_radius_m = 0.34;
            f.vfx.ring_color_rgb = spool_gold;
            if in_burst_window(t, 0.12) || in_burst_window(t, 0.56) {
                set_burst(f, [fx, cable_y, 0.0], spool_gold, 16, 4.8);
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let hit = ((fx - base[0] + 0.30) / 0.72).clamp(0.0, 1.0);
                let side = if base[2] >= 0.0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + hit * 0.26).clamp(-1.45, 1.62),
                    (hit * PI).sin() * 0.62,
                    base[2] + side * hit * 0.32,
                ];
                prop.rot_euler_rad = [hit * 5.6, i as f32, -hit * 4.8];
            }
            let d_hit = ((fx - 0.52) / 0.58).clamp(0.0, 1.0);
            if d_hit > 0.0 {
                f.dummy.pos_m = [0.76 + d_hit * 0.84, (d_hit * PI).sin() * 0.96, 0.10];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -d_hit * 2.2];
                f.dummy.panicked = true;
            }
        }
        _ => {
            let land = ease_out(t);
            f.ferret_pos_m = [lerp(1.08, 1.34, land), lerp(0.56, 0.0, land), 0.0];
            f.ferret_anim_input.on_floor = t > 0.65;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: post_a,
                scale: 0.95,
                pulse_t: 0.15,
                color_rgb: spool_gold,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: post_b,
                scale: 0.95,
                pulse_t: 0.55,
                color_rgb: spool_gold,
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = anchor_a;
            f.vfx.beam_end_m = anchor_b;
            f.vfx.beam_radius_m = 0.040;
            f.vfx.beam_color_rgb = cable_cyan;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.26, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.48, land);
            f.vfx.ring_color_rgb = spool_gold;
            if in_burst_window(t, 0.0) {
                set_burst(f, [1.22, 0.68, 0.0], spool_gold, 18, 5.0);
            }
            f.dummy.pos_m = [1.66, 0.0, 0.10];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if base[2] >= 0.0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    (base[0] + 0.26).clamp(-1.45, 1.62),
                    0.0,
                    base[2] + side * 0.32,
                ];
                prop.rot_euler_rad = [1.3, i as f32, -1.1];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACK4A_START: usize = 100;
    const PACK4A_END: usize = 125;
    const SHOWCASE_TIME_SECS: f32 = 1.55;
    const MAX_SHOWCASE_ABS_X_M: f32 = 1.85;
    const MAX_SHOWCASE_Y_M: f32 = 1.55;

    fn vec3_is_finite(v: [f32; 3]) -> bool {
        v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
    }

    fn blank_frame(kind: GearKind) -> PreviewFrame {
        PreviewFrame {
            kind,
            phase_idx: 0,
            phase_label: "",
            cycle_progress: 0.0,
            cycle_time_secs: 0.0,
            ferret_pos_m: [0.0; 3],
            ferret_yaw_rad: 0.0,
            ferret_pitch_rad: 0.0,
            ferret_roll_rad: 0.0,
            ferret_scale: 1.0,
            ferret_anim_input: FerretAnimInput::default(),
            gear_anim_active: false,
            gear_attack_timer_secs: 0.0,
            props: [PreviewPropPose::default(); PREVIEW_PROP_COUNT],
            dummy: PreviewDummyPose::default(),
            vfx: PreviewVfxState::default(),
            camera_shake_m: [0.0; 3],
        }
    }

    #[test]
    fn exact_pack4a_index_coverage_100_to_125() {
        let mut covered = 0_usize;
        for (idx, &kind) in GearKind::ALL.iter().enumerate() {
            let expected = (PACK4A_START..PACK4A_END).contains(&idx);
            let labels = pack4a_phase_labels(kind);
            let mut frame = blank_frame(kind);
            let handled = eval_pack4a_preview(kind, SHOWCASE_TIME_SECS, &mut frame);

            assert_eq!(
                labels.is_some(),
                expected,
                "pack4a_phase_labels mismatch at index {idx} ({kind:?})"
            );
            assert_eq!(
                handled, expected,
                "eval_pack4a_preview mismatch at index {idx} ({kind:?})"
            );
            if expected {
                covered += 1;
            } else {
                assert_eq!(
                    frame.phase_label, "",
                    "eval_pack4a_preview must leave frame untouched for non-Pack-4A {kind:?}"
                );
            }
        }
        assert_eq!(
            covered, 25,
            "Pack 4A must cover exactly 25 wearables (100..125)"
        );
    }

    #[test]
    fn sticky_node_usage_matches_wardrobe_visual_mappings_exactly() {
        for &kind in &GearKind::ALL[PACK4A_START..PACK4A_END] {
            let expected_sticky = matches!(
                kind,
                GearKind::PinballBumperCrown
                    | GearKind::DominoTopHat
                    | GearKind::MoleMinerHelmet
                    | GearKind::VolcanoTikiCrown
                    | GearKind::XRayBlueprintSpecs
                    | GearKind::AuctioneerMonocle
                    | GearKind::Cinema3DGlasses
                    | GearKind::SudsFoamBeard
                    | GearKind::ThermalLockNvgs
                    | GearKind::ConveyorBeltPack
                    | GearKind::ChromeToasterPack
                    | GearKind::ZiplineSpoolPack
            );
            let mut saw_sticky = false;
            for step in 0..=72 {
                let t = (step as f32 / 72.0) * PREVIEW_CYCLE_DURATION_SECS;
                let mut frame = blank_frame(kind);
                assert!(eval_pack4a_preview(kind, t, &mut frame));
                if frame.vfx.sticky_nodes.iter().any(|s| s.visible) {
                    saw_sticky = true;
                }
            }
            assert_eq!(
                saw_sticky, expected_sticky,
                "{kind:?} sticky_nodes visibility mismatch with wardrobe StickyVisualMode mapping"
            );
        }
    }

    #[test]
    fn all_25_pack4a_previews_have_finite_transforms_banners_and_y_bounds() {
        for &kind in &GearKind::ALL[PACK4A_START..PACK4A_END] {
            let labels = pack4a_phase_labels(kind).expect("Pack 4A wearable must have labels");
            assert!(!labels[0].is_empty() && !labels[1].is_empty() && !labels[2].is_empty());
            assert_ne!(
                labels[0], labels[1],
                "{kind:?} phase 0/1 banners must differ"
            );
            assert_ne!(
                labels[1], labels[2],
                "{kind:?} phase 1/2 banners must differ"
            );
            assert_ne!(
                labels[0], labels[2],
                "{kind:?} phase 0/2 banners must differ"
            );

            let mut visited = [false; 3];
            let mut saw_vfx = false;
            let mut saw_burst = false;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;

            // Step through one complete 3.6 s loop at 60 Hz plus non-finite timestamp checks.
            for step in 0..=216 {
                let t = (step as f32) * (1.0 / 60.0);
                let mut frame = blank_frame(kind);
                assert!(eval_pack4a_preview(kind, t, &mut frame));
                assert_eq!(frame.kind, kind);
                assert!(frame.phase_idx < 3);
                visited[frame.phase_idx] = true;
                assert_eq!(frame.phase_label, labels[frame.phase_idx]);
                assert!(vec3_is_finite(frame.ferret_pos_m));
                assert!(
                    frame.ferret_pos_m[1] <= PREVIEW_MAX_FERRET_Y_M + 1e-4,
                    "{kind:?} ferret_pos_m[1]={} exceeded {PREVIEW_MAX_FERRET_Y_M} at t={t:.2}",
                    frame.ferret_pos_m[1]
                );
                assert!(
                    (frame.ferret_scale - 1.0).abs() < 1e-4,
                    "{kind:?} must remain at 1.0 studio scale (got {})",
                    frame.ferret_scale
                );
                min_y = min_y.min(frame.ferret_pos_m[1]);
                max_y = max_y.max(frame.ferret_pos_m[1]);
                assert!(frame.ferret_yaw_rad.is_finite());
                assert!(frame.ferret_pitch_rad.is_finite());
                assert!(frame.ferret_roll_rad.is_finite());
                assert!(vec3_is_finite(frame.camera_shake_m));
                assert!(vec3_is_finite(frame.dummy.pos_m));
                assert!(vec3_is_finite(frame.dummy.rot_euler_rad));
                assert!(frame.dummy.scale.is_finite() && frame.dummy.scale > 0.0);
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
                for st in &frame.vfx.sticky_nodes {
                    assert!(vec3_is_finite(st.pos_m));
                    assert!(st.scale.is_finite() && st.scale > 0.0);
                    assert!(st.pulse_t.is_finite());
                    assert!(vec3_is_finite(st.color_rgb));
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
                    || frame.vfx.sticky_nodes.iter().any(|s| s.visible)
                {
                    saw_vfx = true;
                }
            }

            assert_eq!(
                visited,
                [true, true, true],
                "{kind:?} must visit all 3 phases"
            );
            assert!(saw_vfx, "{kind:?} must render visible 3D VFX primitives");
            assert!(
                saw_burst,
                "{kind:?} must trigger at least one particle burst"
            );

            if kind == GearKind::MoleMinerHelmet {
                assert!(
                    min_y <= -0.15 && max_y >= 0.80 && max_y <= PREVIEW_MAX_FERRET_Y_M + 1e-4,
                    "MoleMinerHelmet must dip cleanly to ~-0.18 and pop to ~0.85 (min={min_y}, max={max_y})"
                );
            } else {
                assert!(
                    min_y >= -1e-4,
                    "{kind:?} should stay at or above floor y=0 (min_y={min_y})"
                );
            }

            // Non-finite timestamp guard.
            let mut nan_frame = blank_frame(kind);
            assert!(eval_pack4a_preview(kind, f32::NAN, &mut nan_frame));
            assert!(vec3_is_finite(nan_frame.ferret_pos_m));
            let mut inf_frame = blank_frame(kind);
            assert!(eval_pack4a_preview(kind, f32::INFINITY, &mut inf_frame));
            assert!(vec3_is_finite(inf_frame.ferret_pos_m));
        }
    }

    #[test]
    fn showcase_frame_at_1_55s_keeps_props_and_dummy_cleanly_framed() {
        for &kind in &GearKind::ALL[PACK4A_START..PACK4A_END] {
            let mut frame = blank_frame(kind);
            assert!(eval_pack4a_preview(kind, SHOWCASE_TIME_SECS, &mut frame));
            assert_eq!(
                frame.phase_idx, 1,
                "{kind:?} t=1.55s should be in climax phase 1"
            );
            assert!(
                frame.ferret_pos_m[1] <= PREVIEW_MAX_FERRET_Y_M + 1e-4,
                "{kind:?} ferret clipped top at t=1.55s: y={}",
                frame.ferret_pos_m[1]
            );
            assert!(
                frame.dummy.pos_m[0].abs() <= MAX_SHOWCASE_ABS_X_M + 1e-4
                    && frame.dummy.pos_m[1] <= MAX_SHOWCASE_Y_M + 1e-4,
                "{kind:?} dummy out of studio frame at t=1.55s: {:?}",
                frame.dummy.pos_m
            );
            for (i, prop) in frame.props.iter().enumerate() {
                assert!(
                    prop.pos_m[0].abs() <= MAX_SHOWCASE_ABS_X_M + 1e-4
                        && prop.pos_m[1] <= MAX_SHOWCASE_Y_M + 1e-4,
                    "{kind:?} prop[{i}] out of studio frame at t=1.55s: {:?}",
                    prop.pos_m
                );
            }
            if kind == GearKind::ChopperBeanie {
                assert!(
                    frame.ferret_pos_m[1] <= 0.62,
                    "ChopperBeanie must hover <= 0.62 m so twin rotor keeps clear sky headroom (got {})",
                    frame.ferret_pos_m[1]
                );
            }
            if kind == GearKind::KaleidoscopeGoggles {
                assert!(
                    !frame.vfx.dome_visible,
                    "KaleidoscopeGoggles must not hide ferret behind a center dome at t=1.55s"
                );
                for (i, prop) in frame.props.iter().enumerate() {
                    let blocks_face = prop.pos_m[0].abs() < 0.45 && prop.pos_m[2] > 0.0;
                    assert!(
                        !blocks_face,
                        "KaleidoscopeGoggles prop[{i}] obstructed ferret face at t=1.55s: {:?}",
                        prop.pos_m
                    );
                }
            }
            let any_vfx = frame.vfx.beam_visible
                || frame.vfx.ring_visible
                || frame.vfx.dome_visible
                || frame.vfx.projectile_visible
                || frame.vfx.tether_visible
                || frame.vfx.cone_visible
                || frame.vfx.sticky_nodes.iter().any(|s| s.visible);
            assert!(
                any_vfx,
                "{kind:?} must display visible VFX at t=1.55s showcase frame"
            );
        }
    }

    #[test]
    fn all_25_pack4a_choreographies_and_banners_are_pairwise_distinct() {
        let sample_times = [0.2_f32, 0.8, 1.4, 2.0, 2.6, 3.2];
        let mut signatures: Vec<(GearKind, Vec<f32>, [&'static str; 3])> = Vec::new();

        for &kind in &GearKind::ALL[PACK4A_START..PACK4A_END] {
            let labels = pack4a_phase_labels(kind).expect("Pack 4A wearable must have labels");
            let mut sig = Vec::new();
            for &t in &sample_times {
                let mut f = blank_frame(kind);
                assert!(eval_pack4a_preview(kind, t, &mut f));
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
            signatures.push((kind, sig, labels));
        }

        for i in 0..signatures.len() {
            for j in (i + 1)..signatures.len() {
                for p in 0..3 {
                    assert_ne!(
                        signatures[i].2[p], signatures[j].2[p],
                        "{:?} and {:?} share identical phase {p} banner",
                        signatures[i].0, signatures[j].0
                    );
                }
                let diff_sq: f32 = signatures[i]
                    .1
                    .iter()
                    .zip(&signatures[j].1)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum();
                assert!(
                    diff_sq > 0.40,
                    "{:?} and {:?} preview choreography too similar (diff_sq={diff_sq:.4})",
                    signatures[i].0,
                    signatures[j].0
                );
            }
        }
    }
}
