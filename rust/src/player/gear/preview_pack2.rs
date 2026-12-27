//! Pure-Rust (Godot-free) looping 3D preview choreographies for Pack 2 wearables
//! (indices `30..50`: `FerretzillaHood` through `CheckoutScanner`).
//!
//! Invoked by [`super::preview_sim::AbilityPreviewSim::sample_at`] so all 50 wearables share
//! one canonical 3-phase Wardrobe Live Ability Studio pipeline while keeping file sizes tight.

use crate::player::gear::catalog::GearKind;
use crate::player::gear::preview_sim::{
    PREVIEW_PROP_COUNT, PREVIEW_STICKY_COUNT, PreviewBurst, PreviewFrame, PreviewStickyPose,
    RADIAL_PROP_REST, RIGHT_SIDE_PROP_REST, ease_out, lerp, right_side_rest_props, shake_pulse,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Peak `ferret_scale` reached inside the Wardrobe preview studio during `FerretzillaHood`
/// (framed comfortably inside the `492x264` studio frustum without clipping the top).
pub const PREVIEW_FERRETZILLA_PEAK_SCALE: f32 = 2.15;

/// Return the 3 phase banner strings for any Pack 2 wearable (`30..50`).
pub(super) fn pack2_phase_labels(kind: GearKind) -> [&'static str; 3] {
    match kind {
        GearKind::FerretzillaHood => [
            "1/3: Inhaling deeply to trigger Kaiju Growth Spurt...",
            "2/3: ROAR! 2.15x Giant Ferretzilla stomps the stage!",
            "3/3: Clutter scattered—shrinking cleanly back down!",
        ],
        GearKind::MimeBeret => [
            "1/3: Patting down an invisible solid glass wall...",
            "2/3: THUNK! Charging dummy & props rebound off thin air!",
            "3/3: Smug mime leans on glass as clutter tumbles back!",
        ],
        GearKind::PsiCraneVisor => [
            "1/3: Locking magenta Psi-Crane telekinetic beam...",
            "2/3: Hoisting all 4 props & dummy high in mid-air!",
            "3/3: CRATER SLAM! Crashing everything back down!",
        ],
        GearKind::CryoBreathMask => [
            "1/3: Inhaling sparkling sub-zero frost breath...",
            "2/3: FREEZE! Frost cone encases targets in sliding ice!",
            "3/3: CURLING! Frozen cubes glide smoothly off-stage!",
        ],
        GearKind::MassScramblerMonocle => [
            "1/3: Adjusting Mass-Scrambler Monocle optics...",
            "2/3: MASS FLIP! Heavy props float while light cone slams!",
            "3/3: Tiny 200 kg anvil-cone launches the dummy!",
        ],
        GearKind::BubbleWandRing => [
            "1/3: Puffing cheeks into the Bubble-Wand Ring...",
            "2/3: 3 iridescent soap bubbles trap & lift targets skyward!",
            "3/3: BLOOP-POP! Bubbles burst in a bouncy suds shower!",
        ],
        GearKind::RedDotSpecs => [
            "1/3: Powering crimson Red-Dot Cat-Eye laser...",
            "2/3: ZZZT! Jittery red dot paints the floor—DOGPILE!",
            "3/3: Dummy & clutter dive-tackle straight onto the dot!",
        ],
        GearKind::HoloHamsterPack => [
            "1/3: Inflating glowing Holo-Hamster plasma sphere...",
            "2/3: PINBALL! Ricocheting back & forth across the stage!",
            "3/3: Energy rebounds knock props & dummy flying!",
        ],
        GearKind::WhoopeeCushionPack => [
            "1/3: Squatting onto the Giant Whoopee Cushion...",
            "2/3: PFFFRRRBT! Cartoon fart-jet rockets forward!",
            "3/3: Lime-green stink cloud sends dummy fainting back!",
        ],
        GearKind::VendingMachinePack => [
            "1/3: Locking target reticle for Exact-Change Sky-Drop...",
            "2/3: WHISTLE—CLANG! 180 kg vending machine drops from sky!",
            "3/3: Golden soda-can burst flattens props & dummy!",
        ],
        GearKind::MachSneakers => [
            "1/3: Revving golden lightning Mach-Blur Sneakers...",
            "2/3: SUPERSONIC! 2.2x speedster loop whips vacuum wake!",
            "3/3: Props & dummy sucked spinning into the slipstream!",
        ],
        GearKind::TectonicGreaves => [
            "1/3: Charging glowing cyan rune in Tectonic Greaves...",
            "2/3: ERUPT! Solid stone stunt ramp shoots under dummy!",
            "3/3: Sky-high launch off the instant rock ramp!",
        ],
        GearKind::ClownShoes => [
            "1/3: Winding up oversized Squeaky Clown Shoes...",
            "2/3: HONK-PUNT! Giant slapstick kick blasts the crowd!",
            "3/3: Dummy & clutter somersault head-over-heels!",
        ],
        GearKind::SnapBrickSlippers => [
            "1/3: Scattering 3 bright painful Snap-Bricks ahead...",
            "2/3: YOWCH! Bystander steps on bricks & hops sky-high!",
            "3/3: Toe-clutching hop-dance topples straight into clutter!",
        ],
        GearKind::RoombaPaws => [
            "1/3: Docking into Dual Roomba Paws cruise mode...",
            "2/3: BOOP-PIVOT! Bumps clutter & pivots 110 degrees!",
            "3/3: Autonomous vacuum sweep pulls & punts the stage!",
        ],
        GearKind::ShoelaceSneakers => [
            "1/3: Zipping through with glowing neon shoelaces...",
            "2/3: DOUBLE-KNOT! Golden lace ring ties crowd ankles!",
            "3/3: Potato-sack bunny-hop stampede ends in faceplant!",
        ],
        GearKind::WormholeWand => [
            "1/3: Opening linked Orange & Teal Wormhole hoops...",
            "2/3: WARP! Dummy & props drop into Orange & exit Teal!",
            "3/3: Momentum conserved—rocketing clear across stage!",
        ],
        GearKind::MjolnirHammer => [
            "1/3: Hurling Mjolnir Plush-Hammer across the stage...",
            "2/3: 10,000 KG PIN! Unworthy dummy squished flat!",
            "3/3: THUNDER RECALL! Hammer whistles back through clutter!",
        ],
        GearKind::KatamariCone => [
            "1/3: Spinning up a sticky Cotton-Candy Katamari ball...",
            "2/3: ROLL-UP! Growing ball glues all 4 props & dummy!",
            "3/3: SUGAR FLING! Giant candy clump bursts forward!",
        ],
        GearKind::CheckoutScanner => [
            "1/3: Aiming crimson Self-Checkout barcode laser...",
            "2/3: BEEP-BEEP-BEEP! Unexpected items tagged in red!",
            "3/3: BAGGING AREA EJECT! Catapulting targets skyward!",
        ],
        _ => ["1/3: Charging...", "2/3: Triggering...", "3/3: Chaos!"],
    }
}

/// Evaluate one Pack 2 wearable choreography frame (`indices 30..50`).
pub(super) fn eval_pack2_preview(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    match f.kind {
        GearKind::FerretzillaHood => eval_ferretzilla(f, phase, t, entered),
        GearKind::MimeBeret => eval_mime_wall(f, phase, t, entered),
        GearKind::PsiCraneVisor => eval_psi_crane(f, phase, t, entered),
        GearKind::CryoBreathMask => eval_cryo_breath(f, phase, t, entered),
        GearKind::MassScramblerMonocle => eval_mass_flip(f, phase, t, entered),
        GearKind::BubbleWandRing => eval_bubble_lift(f, phase, t, entered),
        GearKind::RedDotSpecs => eval_red_dot(f, phase, t, entered),
        GearKind::HoloHamsterPack => eval_holo_hamster(f, phase, t, entered),
        GearKind::WhoopeeCushionPack => eval_whoopee_blast(f, phase, t, entered),
        GearKind::VendingMachinePack => eval_vending_drop(f, phase, t, entered),
        GearKind::MachSneakers => eval_mach_slipstream(f, phase, t, entered),
        GearKind::TectonicGreaves => eval_tectonic_pillar(f, phase, t, entered),
        GearKind::ClownShoes => eval_clown_kick(f, phase, t, entered),
        GearKind::SnapBrickSlippers => eval_snap_bricks(f, phase, t, entered),
        GearKind::RoombaPaws => eval_roomba_paws(f, phase, t, entered),
        GearKind::ShoelaceSneakers => eval_shoelace_bandit(f, phase, t, entered),
        GearKind::WormholeWand => eval_wormhole_wand(f, phase, t, entered),
        GearKind::MjolnirHammer => eval_mjolnir_hammer(f, phase, t, entered),
        GearKind::KatamariCone => eval_katamari_cone(f, phase, t, entered),
        GearKind::CheckoutScanner => eval_checkout_scanner(f, phase, t, entered),
        _ => {}
    }
}

fn eval_ferretzilla(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let accent = GearKind::FerretzillaHood.accent_rgb();
    f.ferret_yaw_rad = 0.28 + (f.cycle_time_secs * 1.1).sin() * 0.14;
    f.dummy.pos_m = [1.34, 0.0, 0.08];
    match phase {
        0 => {
            f.ferret_scale = lerp(1.0, 1.38, ease_out(t));
            f.ferret_anim_input.is_crouching = t < 0.65;
            f.ferret_anim_input.dook_timer_secs = 0.35 * t;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(1.18, 0.42, t);
            f.vfx.ring_color_rgb = accent;
        }
        1 => {
            let grow = ease_out((t * 2.4).min(1.0));
            f.ferret_scale = lerp(1.38, PREVIEW_FERRETZILLA_PEAK_SCALE, grow);
            let stomp = (t * TAU).sin().abs();
            f.ferret_pos_m = [0.0, stomp * 0.14, 0.0];
            f.ferret_anim_input.dook_timer_secs = 0.60;
            f.ferret_anim_input.just_landed_speed_mps = if stomp < 0.15 { 14.0 } else { 0.0 };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.12, 0.0];
            f.vfx.ring_radius_m = lerp(0.45, 2.25, ease_out((t * 1.4).min(1.0)));
            f.vfx.ring_color_rgb = accent;
            f.camera_shake_m = shake_pulse(t, 0.09);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.0, 0.42, 0.0],
                    color_rgb: accent,
                    count: 20,
                    speed_mps: 5.4,
                    size_m: 0.14,
                });
            }
            let out = ease_out(t);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [
                    base[0] * (1.0 + out * 0.78),
                    (t * PI).sin() * (0.95 + (i as f32) * 0.12),
                    base[2] * (1.0 + out * 0.78),
                ];
                prop.rot_euler_rad = [t * 6.4, i as f32 + t * 4.0, -t * 5.6];
            }
            f.dummy.pos_m = [1.34 + out * 0.68, (t * PI).sin() * 0.88, 0.08];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -out * 1.85];
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_scale = lerp(PREVIEW_FERRETZILLA_PEAK_SCALE, 1.0, ease_out(t));
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.78, 0.0, base[2] * 1.78];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
            f.dummy.pos_m = [2.02, 0.0, 0.08];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_mime_wall(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let glass_rgb = [0.80, 0.92, 1.0];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    let wall_x = -0.18_f32;
    match phase {
        0 => {
            f.ferret_pos_m = [
                -0.68,
                (t * TAU).sin().abs() * 0.07,
                (t * TAU).sin() * 0.20,
            ];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [wall_x, 0.56, 0.0],
                scale: lerp(0.25, 1.0, ease_out(t)),
                pulse_t: t * 0.5,
                color_rgb: glass_rgb,
            };
            f.dummy.pos_m = [1.36, 0.0, 0.0];
        }
        1 => {
            f.ferret_pos_m = [-0.96, 0.0, 0.0];
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [wall_x, 0.56, 0.0],
                scale: 1.0,
                pulse_t: t,
                color_rgb: glass_rgb,
            };
            let hit_frac = 0.42_f32;
            if t < hit_frac {
                let charge = (t / hit_frac).clamp(0.0, 1.0);
                f.dummy.pos_m = [lerp(1.36, wall_x + 0.24, charge), (charge * TAU * 2.0).sin().abs() * 0.09, 0.0];
                f.dummy.lean_rad = 0.28;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    prop.pos_m = [
                        lerp(base[0], wall_x + 0.28 + (i as f32) * 0.14, charge),
                        (charge * PI).sin() * 0.22,
                        base[2],
                    ];
                }
            } else {
                let reb = ease_out(((t - hit_frac) / (1.0 - hit_frac)).clamp(0.0, 1.0));
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [wall_x + 0.05, 0.52, 0.0];
                f.vfx.ring_radius_m = lerp(0.22, 1.48, reb);
                f.vfx.ring_color_rgb = glass_rgb;
                f.camera_shake_m = shake_pulse(reb, 0.075);
                f.dummy.pos_m = [
                    lerp(wall_x + 0.24, 1.66, reb),
                    (reb * PI).sin() * 0.92,
                    0.0,
                ];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -reb * 2.4];
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        lerp(wall_x + 0.28 + (i as f32) * 0.14, base[0] + 0.56, reb),
                        (reb * PI).sin() * 0.78,
                        base[2] + side * reb * 0.36,
                    ];
                    prop.rot_euler_rad = [reb * 6.5, i as f32, -reb * 5.8];
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [wall_x + 0.06, 0.55, 0.0],
                    color_rgb: glass_rgb,
                    count: 14,
                    speed_mps: 4.4,
                    size_m: 0.11,
                });
            }
        }
        _ => {
            f.ferret_pos_m = [-0.62, 0.0, 0.0];
            f.ferret_roll_rad = -0.18;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [wall_x, 0.56, 0.0],
                scale: 1.0,
                pulse_t: 0.2,
                color_rgb: glass_rgb,
            };
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.56, 0.0, base[2] + side * 0.36];
                prop.rot_euler_rad = [1.4, i as f32, -1.3];
            }
            f.dummy.pos_m = [1.66, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_psi_crane(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let psi = GearKind::PsiCraneVisor.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.18, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.82, 0.52, 0.0];
            f.vfx.beam_end_m = [0.82, 0.45, 0.0];
            f.vfx.beam_radius_m = lerp(0.025, 0.068, t);
            f.vfx.beam_color_rgb = psi;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.82, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(1.10, 0.65, t);
            f.vfx.ring_color_rgb = psi;
            f.dummy.pos_m = [0.92, (t * 24.0).sin().abs() * 0.05, 0.0];
        }
        1 => {
            let swing_x = 0.78 + (t * TAU).sin() * 0.44;
            let lift = ease_out((t * 2.2).min(1.0));
            let hover_y = lerp(0.20, 1.12, lift);
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.82, 0.52, 0.0];
            f.vfx.beam_end_m = [swing_x, hover_y, 0.0];
            f.vfx.beam_radius_m = 0.075 + (t * 20.0).sin().abs() * 0.02;
            f.vfx.beam_color_rgb = psi;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [swing_x, hover_y - 0.18, 0.0];
            f.vfx.ring_radius_m = 0.88;
            f.vfx.ring_color_rgb = psi;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.82, 0.75, 0.0],
                    color_rgb: psi,
                    count: 16,
                    speed_mps: 3.6,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = t * TAU * 0.8 + (i as f32) * FRAC_PI_2;
                let (sa, ca) = ang.sin_cos();
                prop.pos_m = [
                    swing_x + ca * 0.56,
                    hover_y + 0.14 + (t * 5.0 + i as f32).sin() * 0.08,
                    sa * 0.50,
                ];
                prop.rot_euler_rad = [t * 2.8, ang, t * 2.2];
            }
            f.dummy.pos_m = [swing_x, hover_y + 0.04, 0.0];
            f.dummy.rot_euler_rad = [0.22, -FRAC_PI_2 + (t * 6.0).sin() * 0.45, (t * 8.0).sin() * 0.35];
            f.dummy.panicked = true;
        }
        _ => {
            let slam_t = (t / 0.30).clamp(0.0, 1.0);
            let bounce_t = ((t - 0.30) / 0.70).clamp(0.0, 1.0);
            if t < 0.30 {
                let y = lerp(1.15, 0.0, slam_t * slam_t);
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let ang = (i as f32) * FRAC_PI_2;
                    prop.pos_m = [0.78 + ang.cos() * 0.56, y, ang.sin() * 0.50];
                    prop.rot_euler_rad = [slam_t * 3.0, ang, -slam_t * 3.0];
                }
                f.dummy.pos_m = [0.78, y, 0.0];
                f.dummy.panicked = true;
            } else {
                let out = ease_out(bounce_t);
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.78, 0.12, 0.0];
                f.vfx.ring_radius_m = lerp(0.32, 2.05, out);
                f.vfx.ring_color_rgb = psi;
                f.camera_shake_m = shake_pulse(bounce_t, 0.095);
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let ang = (i as f32) * FRAC_PI_2 + 0.35;
                    let r = lerp(0.56, 1.38, out);
                    prop.pos_m = [0.78 + ang.cos() * r, (bounce_t * PI).sin() * 0.72, ang.sin() * r];
                    prop.rot_euler_rad = [3.0 + bounce_t * 6.5, ang, -3.0 - bounce_t * 5.0];
                }
                f.dummy.pos_m = [0.78 + out * 0.85, (bounce_t * PI).sin() * 0.65, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
                f.dummy.panicked = true;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.78, 0.25, 0.0],
                    color_rgb: psi,
                    count: 22,
                    speed_mps: 6.2,
                    size_m: 0.14,
                });
            }
        }
    }
}

fn eval_cryo_breath(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let frost = GearKind::CryoBreathMask.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [0.96, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_anim_input.is_crouching = true;
            f.vfx.cone_visible = t > 0.45;
            f.vfx.cone_origin_m = [-0.82, 0.46, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = lerp(0.35, 0.95, t);
            f.vfx.cone_radius_m = 0.36;
            f.vfx.cone_color_rgb = frost;
        }
        1 => {
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [-0.82, 0.46, 0.0];
            f.vfx.cone_dir = [1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 2.15;
            f.vfx.cone_radius_m = 0.74;
            f.vfx.cone_color_rgb = frost;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.68, 0.45, 0.0],
                    color_rgb: frost,
                    count: 18,
                    speed_mps: 4.0,
                    size_m: 0.12,
                });
            }
            let freeze_s = lerp(0.25, 1.0, ease_out(t));
            let slide = ease_out((t - 0.35).max(0.0) / 0.65) * 0.42;
            f.dummy.pos_m = [0.96 + slide, 0.0, 0.0];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + slide, 0.0, base[2]];
            }
            let ice_targets = [
                [f.dummy.pos_m[0], 0.46, f.dummy.pos_m[2]],
                [f.props[0].pos_m[0], 0.28, f.props[0].pos_m[2]],
                [f.props[1].pos_m[0], 0.28, f.props[1].pos_m[2]],
            ];
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: ice_targets[i],
                    scale: if i == 0 { freeze_s * 1.15 } else { freeze_s * 0.78 },
                    pulse_t: t,
                    color_rgb: frost,
                };
            }
        }
        _ => {
            let curl = ease_out(t);
            let slide = 0.42 + curl * 1.12;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.80 + curl * 0.85, 0.08, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 1.25, curl);
            f.vfx.ring_color_rgb = frost;
            f.dummy.pos_m = [0.96 + slide, 0.0, (curl * PI).sin() * 0.18];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2 + curl * TAU * 0.85, 0.0];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                prop.pos_m = [base[0] + slide, 0.0, base[2]];
                prop.rot_euler_rad = [0.0, i as f32 + curl * TAU, 0.0];
            }
            let ice_targets = [
                [f.dummy.pos_m[0], 0.46, f.dummy.pos_m[2]],
                [f.props[0].pos_m[0], 0.28, f.props[0].pos_m[2]],
                [f.props[1].pos_m[0], 0.28, f.props[1].pos_m[2]],
            ];
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: ice_targets[i],
                    scale: if i == 0 { 1.15 } else { 0.78 },
                    pulse_t: 0.3,
                    color_rgb: frost,
                };
            }
        }
    }
}

fn eval_mass_flip(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let gold = GearKind::MassScramblerMonocle.accent_rgb();
    let violet = [0.70, 0.34, 0.98];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.14, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.18, 0.0, 0.0];
    match phase {
        0 => {
            f.vfx.beam_visible = t > 0.35;
            f.vfx.beam_start_m = [-0.78, 0.54, 0.0];
            f.vfx.beam_end_m = [0.95, 0.44, 0.0];
            f.vfx.beam_radius_m = 0.04;
            f.vfx.beam_color_rgb = gold;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.65, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.35, t);
            f.vfx.ring_color_rgb = violet;
        }
        1 => {
            let flip = ease_out(t);
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.55, 0.16, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 2.05, flip);
            f.vfx.ring_color_rgb = gold;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [0.65, 0.65, 0.0];
            f.vfx.dome_radius_m = lerp(0.65, 1.55, flip);
            f.vfx.dome_color_rgb = violet;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.65, 0.55, 0.0],
                    color_rgb: gold,
                    count: 18,
                    speed_mps: 4.2,
                    size_m: 0.12,
                });
            }
            // Heavy props (0, 2, 3) invert to featherlight balloons floating high; tiny prop 1 hovers poised!
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                if i == 1 {
                    prop.pos_m = [lerp(base[0], 1.02, flip), lerp(0.0, 0.85, (t * PI).sin()), 0.0];
                    prop.rot_euler_rad = [t * 2.0, 0.0, 0.0];
                } else {
                    prop.pos_m = [
                        base[0],
                        flip * (0.95 + (i as f32) * 0.12) + (t * 4.5 + i as f32).sin() * 0.08,
                        base[2],
                    ];
                    prop.rot_euler_rad = [t * 2.2, t * 1.8 + i as f32, t * 2.5];
                }
            }
            f.dummy.panicked = true;
        }
        _ => {
            // Tiny anvil-heavy prop 1 slams straight onto the floor beside the dummy, launching it skyward!
            let drop = (t / 0.28).clamp(0.0, 1.0);
            let launch = ease_out(((t - 0.28) / 0.72).clamp(0.0, 1.0));
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                if i == 1 {
                    prop.pos_m = [1.02, lerp(0.85, 0.0, drop * drop), 0.0];
                    prop.rot_euler_rad = [0.0, 0.0, 0.0];
                } else {
                    prop.pos_m = [
                        base[0],
                        1.05 + (t * 4.0 + i as f32).sin() * 0.10,
                        base[2],
                    ];
                    prop.rot_euler_rad = [2.2 + t * 2.0, i as f32, 2.5 + t * 1.8];
                }
            }
            if t >= 0.28 {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [1.02, 0.10, 0.0];
                f.vfx.ring_radius_m = lerp(0.20, 1.65, launch);
                f.vfx.ring_color_rgb = gold;
                f.camera_shake_m = shake_pulse(launch, 0.085);
                f.dummy.pos_m = [1.18 + launch * 0.78, (launch * PI).sin() * 1.28, 0.0];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -launch * 2.9];
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.02, 0.20, 0.0],
                    color_rgb: gold,
                    count: 18,
                    speed_mps: 5.2,
                    size_m: 0.13,
                });
            }
            f.dummy.panicked = true;
        }
    }
}

fn eval_bubble_lift(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let soap = GearKind::BubbleWandRing.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.02, 0.0, 0.0];
    let bubble_targets = [
        [0.44_f32, 0.98_f32, 0.48_f32],
        [1.02_f32, 1.12_f32, 0.0_f32],
        [0.86_f32, 1.02_f32, -0.46_f32],
    ];
    match phase {
        0 => {
            f.ferret_pitch_rad = -0.14 * t;
            for i in 0..PREVIEW_STICKY_COUNT {
                let s = lerp(0.18, 0.72, ease_out(t));
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        lerp(-0.78, -0.25 + (i as f32) * 0.18, t),
                        0.46 + (i as f32 - 1.0) * 0.08,
                        (i as f32 - 1.0) * 0.22 * t,
                    ],
                    scale: s,
                    pulse_t: t,
                    color_rgb: soap,
                };
            }
        }
        1 => {
            let drift = ease_out(t);
            let lift = ease_out(((t - 0.22) / 0.78).clamp(0.0, 1.0));
            for i in 0..PREVIEW_STICKY_COUNT {
                let target = bubble_targets[i];
                let bx = lerp(-0.20, target[0], drift);
                let by = lerp(0.46, target[1], lift) + (t * 5.0 + i as f32).sin() * 0.07;
                let bz = lerp((i as f32 - 1.0) * 0.22, target[2], drift);
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [bx, by, bz],
                    scale: lerp(0.75, 1.18, lift),
                    pulse_t: t,
                    color_rgb: soap,
                };
            }
            // Bubble 0 lifts prop 0, bubble 1 lifts dummy, bubble 2 lifts prop 1.
            f.props[0].pos_m = [bubble_targets[0][0], lerp(0.0, bubble_targets[0][1] - 0.12, lift), bubble_targets[0][2]];
            f.props[0].rot_euler_rad = [t * 2.2, t * 2.6, t * 1.8];
            f.props[1].pos_m = [bubble_targets[2][0], lerp(0.0, bubble_targets[2][1] - 0.12, lift), bubble_targets[2][2]];
            f.props[1].rot_euler_rad = [-t * 2.0, t * 2.4, t * 2.2];
            f.dummy.pos_m = [bubble_targets[1][0], lerp(0.0, bubble_targets[1][1] - 0.36, lift), 0.0];
            f.dummy.rot_euler_rad = [0.18, -FRAC_PI_2 + (t * 4.5).sin() * 0.5, (t * 6.0).sin() * 0.28];
            f.dummy.panicked = true;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.65, 0.50, 0.0],
                    color_rgb: soap,
                    count: 14,
                    speed_mps: 3.0,
                    size_m: 0.11,
                });
            }
        }
        _ => {
            let popped = t >= 0.22;
            let drop = ease_out(((t - 0.22) / 0.78).clamp(0.0, 1.0));
            if !popped {
                let swell = 1.18 + (t / 0.22) * 0.22;
                for i in 0..PREVIEW_STICKY_COUNT {
                    f.vfx.sticky_nodes[i] = PreviewStickyPose {
                        visible: true,
                        pos_m: bubble_targets[i],
                        scale: swell,
                        pulse_t: 1.0,
                        color_rgb: soap,
                    };
                }
            } else {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.92, 0.92, 0.0];
                f.vfx.ring_radius_m = lerp(0.35, 1.75, drop);
                f.vfx.ring_color_rgb = soap;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.02, 1.05, 0.0],
                    color_rgb: [0.85, 0.96, 1.0],
                    count: 20,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            let y_bounce = lerp(0.90, 0.0, drop) + (drop * PI).sin() * 0.26;
            f.props[0].pos_m = [bubble_targets[0][0] + drop * 0.28, y_bounce, bubble_targets[0][2]];
            f.props[0].rot_euler_rad = [drop * 5.0, 1.0, drop * 4.0];
            f.props[1].pos_m = [bubble_targets[2][0] + drop * 0.34, y_bounce, bubble_targets[2][2]];
            f.props[1].rot_euler_rad = [-drop * 4.5, 2.0, drop * 4.8];
            f.dummy.pos_m = [bubble_targets[1][0] + drop * 0.42, lerp(0.76, 0.0, drop) + (drop * PI).sin() * 0.34, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -drop * 1.6];
            f.dummy.panicked = true;
        }
    }
}

fn eval_red_dot(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let crimson = GearKind::RedDotSpecs.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.26, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    let base_dot = [0.44_f32, 0.06_f32, 0.0_f32];
    match phase {
        0 => {
            f.vfx.beam_visible = t > 0.28;
            f.vfx.beam_start_m = [-0.88, 0.52, 0.0];
            f.vfx.beam_end_m = base_dot;
            f.vfx.beam_radius_m = 0.022;
            f.vfx.beam_color_rgb = crimson;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: t > 0.28,
                pos_m: base_dot,
                scale: lerp(0.4, 1.0, t),
                pulse_t: t,
                color_rgb: crimson,
            };
            f.dummy.pos_m = [1.38, 0.0, 0.0];
        }
        1 => {
            let dot_pos = [
                base_dot[0] + (t * 14.0).sin() * 0.30,
                0.06,
                (t * 18.0).cos() * 0.32,
            ];
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.88, 0.52, 0.0];
            f.vfx.beam_end_m = dot_pos;
            f.vfx.beam_radius_m = 0.026;
            f.vfx.beam_color_rgb = crimson;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: dot_pos,
                scale: 1.05,
                pulse_t: t,
                color_rgb: crimson,
            };
            let rush = ease_out(t);
            f.dummy.pos_m = [
                lerp(1.38, dot_pos[0] + 0.14, rush),
                (t * PI).sin() * 0.42,
                lerp(0.0, dot_pos[2], rush),
            ];
            f.dummy.lean_rad = 0.85 * rush;
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let ang = (i as f32) * FRAC_PI_2 + 0.4;
                prop.pos_m = [
                    lerp(base[0], dot_pos[0] + ang.cos() * 0.36, rush),
                    (t * PI * 2.0).sin().abs() * 0.28,
                    lerp(base[2], dot_pos[2] + ang.sin() * 0.36, rush),
                ];
                prop.rot_euler_rad = [rush * 4.0, i as f32, rush * 3.5];
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: base_dot,
                    color_rgb: crimson,
                    count: 14,
                    speed_mps: 3.4,
                    size_m: 0.10,
                });
            }
        }
        _ => {
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: base_dot,
                scale: 0.95,
                pulse_t: t,
                color_rgb: crimson,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [base_dot[0], 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.25, 1.55, ease_out(t));
            f.vfx.ring_color_rgb = crimson;
            f.camera_shake_m = shake_pulse(t, 0.06);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [base_dot[0], 0.35, 0.0],
                    color_rgb: crimson,
                    count: 18,
                    speed_mps: 4.5,
                    size_m: 0.12,
                });
            }
            f.dummy.pos_m = [base_dot[0] + 0.10, (1.0 - t) * 0.24, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, 1.48];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = (i as f32) * FRAC_PI_2 + 0.4;
                let r = lerp(0.36, 0.68, ease_out(t));
                prop.pos_m = [base_dot[0] + ang.cos() * r, (t * PI).sin() * 0.36, ang.sin() * r];
                prop.rot_euler_rad = [4.0 + t * 3.0, ang, -3.5];
            }
        }
    }
}

fn eval_holo_hamster(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let cyan = GearKind::HoloHamsterPack.accent_rgb();
    f.dummy.pos_m = [1.22, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.05, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-1.05, 0.48, 0.0];
            f.vfx.dome_radius_m = lerp(0.20, 0.72, ease_out(t));
            f.vfx.dome_color_rgb = cyan;
        }
        1 => {
            // Pinball ricochet back and forth inside the glowing plasma sphere!
            let x = if t < 0.48 {
                lerp(-1.05, 1.08, t / 0.48)
            } else if t < 0.78 {
                lerp(1.08, -0.72, (t - 0.48) / 0.30)
            } else {
                lerp(-0.72, 0.84, (t - 0.78) / 0.22)
            };
            let z = (t * TAU * 1.5).sin() * 0.44;
            let moving_right = t < 0.48 || t >= 0.78;
            f.ferret_pos_m = [x, 0.14, z];
            f.ferret_yaw_rad = if moving_right { FRAC_PI_2 } else { -FRAC_PI_2 };
            f.ferret_pitch_rad = t * TAU * 2.5;
            f.ferret_anim_input.horiz_speed_mps = 16.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [x, 0.52, z];
            f.vfx.dome_radius_m = 0.72;
            f.vfx.dome_color_rgb = cyan;
            let hit = ((t - 0.36) / 0.64).clamp(0.0, 1.0);
            if hit > 0.0 {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [1.02, 0.42, 0.0];
                f.vfx.ring_radius_m = lerp(0.28, 1.65, ease_out(hit));
                f.vfx.ring_color_rgb = cyan;
                f.camera_shake_m = shake_pulse(hit, 0.07);
                f.dummy.pos_m = [1.22 + hit * 0.76, (hit * PI).sin() * 1.05, hit * 0.25];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -hit * 2.6];
                f.dummy.panicked = true;
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.90, 0.48, 0.0],
                    color_rgb: cyan,
                    count: 16,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let u = ((t - 0.20 - (i as f32) * 0.10) / 0.65).clamp(0.0, 1.0);
                prop.pos_m = [
                    base[0] * (1.0 + u * 0.72),
                    (u * PI).sin() * 0.88,
                    base[2] * (1.0 + u * 0.72),
                ];
                prop.rot_euler_rad = [u * 7.0, i as f32, u * 6.0];
            }
        }
        _ => {
            f.ferret_pos_m = [0.25, 0.0, 0.0];
            f.ferret_yaw_rad = 0.35 + t * TAU;
            f.vfx.dome_visible = t < 0.75;
            f.vfx.dome_center_m = [0.25, 0.48, 0.0];
            f.vfx.dome_radius_m = lerp(0.72, 0.24, t);
            f.vfx.dome_color_rgb = cyan;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] * 1.72, 0.0, base[2] * 1.72];
                prop.rot_euler_rad = [1.4, i as f32, 1.2];
            }
            f.dummy.pos_m = [1.98, 0.0, 0.25];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_whoopee_blast(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let stink = [0.46, 0.92, 0.22];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.15, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.08, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = true;
            f.ferret_roll_rad = (t * 22.0).sin() * 0.14;
        }
        1 => {
            let zip = ease_out(t);
            f.ferret_pos_m = [
                lerp(-1.08, 0.78, zip),
                (t * PI).sin() * 0.56,
                (t * TAU * 1.5).sin() * 0.26,
            ];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_roll_rad = (t * TAU * 2.0).sin() * 0.55;
            f.ferret_anim_input.on_floor = false;
            f.ferret_anim_input.horiz_speed_mps = 15.0;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-0.95, 0.26, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.88, zip);
            f.vfx.ring_color_rgb = stink;
            f.vfx.cone_visible = t < 0.65;
            f.vfx.cone_origin_m = [f.ferret_pos_m[0] - 0.35, f.ferret_pos_m[1] + 0.28, f.ferret_pos_m[2]];
            f.vfx.cone_dir = [-1.0, 0.0, 0.0];
            f.vfx.cone_length_m = 1.05;
            f.vfx.cone_radius_m = 0.48;
            f.vfx.cone_color_rgb = stink;
            f.camera_shake_m = shake_pulse(t, 0.065);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.98, 0.32, 0.0],
                    color_rgb: stink,
                    count: 22,
                    speed_mps: 4.8,
                    size_m: 0.15,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + zip * 0.45,
                    (t * PI).sin() * 0.62,
                    base[2] + side * zip * 0.48,
                ];
                prop.rot_euler_rad = [t * 5.2, i as f32, side * t * 4.6];
            }
            f.dummy.pos_m = [1.15 + zip * 0.52, (t * TAU).sin().abs() * 0.26, 0.0];
            f.dummy.lean_rad = -0.58 * zip;
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_pos_m = [0.78, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-0.55, 0.48, 0.0];
            f.vfx.dome_radius_m = lerp(0.95, 1.38, t);
            f.vfx.dome_color_rgb = stink;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.45, 0.0, base[2] + side * 0.48];
                prop.rot_euler_rad = [1.3, i as f32, side * 1.1];
            }
            f.dummy.pos_m = [1.67 + t * 0.18, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -lerp(0.58, 1.52, ease_out(t))];
            f.dummy.panicked = true;
        }
    }
}

fn eval_vending_drop(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let red = GearKind::VendingMachinePack.accent_rgb();
    let gold = [1.0, 0.84, 0.24];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.20, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    let drop_x = 0.92_f32;
    match phase {
        0 => {
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [drop_x, 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(1.12, 0.52, t);
            f.vfx.ring_color_rgb = red;
            f.dummy.pos_m = [drop_x + 0.14, 0.0, 0.0];
            f.dummy.lean_rad = -0.22 * t;
        }
        1 => {
            let impact_t = 0.42_f32;
            let fall = (t / impact_t).clamp(0.0, 1.0);
            let after = ease_out(((t - impact_t) / (1.0 - impact_t)).clamp(0.0, 1.0));
            let vm_y = lerp(1.75, 0.0, fall * fall);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [drop_x, vm_y, 0.0],
                scale: 1.0,
                pulse_t: if t >= impact_t { 1.0 - after } else { 0.0 },
                color_rgb: red,
            };
            if t < impact_t {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [drop_x, 0.06, 0.0];
                f.vfx.ring_radius_m = 0.52;
                f.vfx.ring_color_rgb = red;
                f.dummy.pos_m = [drop_x + 0.14, 0.0, 0.0];
                f.dummy.panicked = true;
            } else {
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [drop_x, 0.12, 0.0];
                f.vfx.ring_radius_m = lerp(0.35, 2.05, after);
                f.vfx.ring_color_rgb = gold;
                f.camera_shake_m = shake_pulse(after, 0.105);
                f.dummy.pos_m = [drop_x + 0.14 + after * 0.96, (after * PI).sin() * 1.15, 0.20 * after];
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -after * 2.8];
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        base[0] + after * 0.72,
                        (after * PI).sin() * 0.95,
                        base[2] + side * after * 0.64,
                    ];
                    prop.rot_euler_rad = [after * 7.5, i as f32, side * after * 6.4];
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [drop_x, 0.45, 0.0],
                    color_rgb: gold,
                    count: 22,
                    speed_mps: 5.8,
                    size_m: 0.13,
                });
            }
        }
        _ => {
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [drop_x, 0.0, 0.0],
                scale: 1.0,
                pulse_t: 0.1,
                color_rgb: red,
            };
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.72, 0.0, base[2] + side * 0.64];
                prop.rot_euler_rad = [1.5, i as f32, side * 1.4];
            }
            f.dummy.pos_m = [drop_x + 1.10, 0.0, 0.20];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_mach_slipstream(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let gold = GearKind::MachSneakers.accent_rgb();
    let wake_cyan = [0.22, 0.90, 1.0];
    f.dummy.pos_m = [1.22, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-1.20, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_anim_input.is_crouching = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [-1.20, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.90, 0.28, t);
            f.vfx.ring_color_rgb = gold;
        }
        1 => {
            let ang = t * TAU * 2.0;
            let fx = -ang.cos() * 1.18;
            let fz = (ang * 2.0).sin() * 0.48;
            let vx = ang.sin() * 1.18;
            let vz = (ang * 2.0).cos() * 0.96;
            f.ferret_pos_m = [fx, 0.08, fz];
            f.ferret_yaw_rad = vx.atan2(vz);
            f.ferret_roll_rad = -(ang * 2.0).sin() * 0.42;
            f.ferret_anim_input.horiz_speed_mps = 22.0;
            f.ferret_anim_input.is_sprinting = true;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx * 0.45, 0.22, fz * 0.45];
            f.vfx.ring_radius_m = 0.55 + (t * 18.0).sin().abs() * 0.75;
            f.vfx.ring_color_rgb = wake_cyan;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-1.0, 0.28, 0.0],
                    color_rgb: gold,
                    count: 18,
                    speed_mps: 5.5,
                    size_m: 0.12,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let p_ang = t * TAU * 1.8 + (i as f32) * FRAC_PI_2;
                let r = lerp(1.10, 0.62, ease_out(t));
                prop.pos_m = [p_ang.cos() * r, 0.28 + (t * 8.0 + i as f32).sin().abs() * 0.48, p_ang.sin() * r];
                prop.rot_euler_rad = [t * 9.0, p_ang, t * 8.0];
            }
            let d_ang = t * TAU * 1.5;
            f.dummy.pos_m = [lerp(1.22, 0.35, ease_out(t)) + d_ang.cos() * 0.35, 0.22 + (t * 6.0).sin().abs() * 0.42, d_ang.sin() * 0.45];
            f.dummy.rot_euler_rad = [0.35, -FRAC_PI_2 + d_ang, 0.55];
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_pos_m = [1.05, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.55;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.0, 0.24, 0.0];
            f.vfx.ring_radius_m = lerp(0.65, 1.95, ease_out(t));
            f.vfx.ring_color_rgb = wake_cyan;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let ang = (i as f32) * FRAC_PI_2 + 0.5;
                let r = lerp(0.65, 1.58, ease_out(t));
                prop.pos_m = [ang.cos() * r, (1.0 - t) * 0.55, ang.sin() * r];
                prop.rot_euler_rad = [1.4, ang, -1.2];
            }
            f.dummy.pos_m = [lerp(0.55, 1.72, ease_out(t)), (t * PI).sin() * 0.45, 0.22];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.52];
            f.dummy.panicked = true;
        }
    }
}

fn eval_tectonic_pillar(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let stone = GearKind::TectonicGreaves.accent_rgb();
    let rune = [0.24, 0.88, 0.96];
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.08, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    let pillar_x = 0.80_f32;
    match phase {
        0 => {
            f.ferret_pos_m = [-1.08, (t * PI).sin() * 0.32, 0.0];
            f.ferret_anim_input.on_floor = t < 0.15 || t > 0.85;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [pillar_x, 0.06, 0.0];
            f.vfx.ring_radius_m = lerp(1.05, 0.40, t);
            f.vfx.ring_color_rgb = rune;
            f.dummy.pos_m = [pillar_x + 0.08, 0.0, 0.0];
        }
        1 => {
            let erupt = ease_out((t / 0.38).clamp(0.0, 1.0));
            let flight = ease_out(((t - 0.12) / 0.88).clamp(0.0, 1.0));
            f.ferret_anim_input.just_landed_speed_mps = if entered { 16.0 } else { 0.0 };
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [pillar_x, lerp(-0.85, 0.0, erupt), 0.0],
                scale: lerp(0.35, 1.0, erupt),
                pulse_t: 1.0 - erupt,
                color_rgb: stone,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [pillar_x, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.30, 1.80, ease_out(t));
            f.vfx.ring_color_rgb = rune;
            f.camera_shake_m = shake_pulse(t, 0.09);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [pillar_x, 0.25, 0.0],
                    color_rgb: stone,
                    count: 20,
                    speed_mps: 5.4,
                    size_m: 0.14,
                });
            }
            f.dummy.pos_m = [
                pillar_x + 0.08 + flight * 0.85,
                (flight * PI).sin() * 1.48,
                0.0,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -flight * 3.1];
            f.dummy.panicked = true;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + flight * 0.62,
                    (flight * PI).sin() * 1.24,
                    base[2] + side * flight * 0.45,
                ];
                prop.rot_euler_rad = [flight * 7.2, i as f32, side * flight * 6.5];
            }
        }
        _ => {
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [pillar_x, 0.0, 0.0],
                scale: 1.0,
                pulse_t: 0.15,
                color_rgb: stone,
            };
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.62, 0.0, base[2] + side * 0.45];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.3];
            }
            f.dummy.pos_m = [pillar_x + 0.93, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_clown_kick(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let red = GearKind::ClownShoes.accent_rgb();
    let yellow = [1.0, 0.84, 0.16];
    f.props = right_side_rest_props();
    f.dummy.pos_m = [1.06, 0.0, 0.0];
    match phase {
        0 => {
            f.ferret_pos_m = [-0.94, (t * PI).sin() * 0.24, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = -0.24 * t;
            f.ferret_anim_input.on_floor = t < 0.2;
        }
        1 => {
            let kick = ease_out(t);
            f.ferret_pos_m = [lerp(-0.94, -0.18, kick), (t * PI).sin() * 0.20, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.ferret_pitch_rad = lerp(-0.24, 0.26, kick);
            f.vfx.cone_visible = true;
            f.vfx.cone_origin_m = [0.08, 0.34, 0.0];
            f.vfx.cone_dir = [1.0, 0.16, 0.0];
            f.vfx.cone_length_m = lerp(0.55, 1.92, kick);
            f.vfx.cone_radius_m = 0.78;
            f.vfx.cone_color_rgb = yellow;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.15, 0.30, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.70, kick);
            f.vfx.ring_color_rgb = red;
            f.camera_shake_m = shake_pulse(t, 0.07);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.22, 0.38, 0.0],
                    color_rgb: yellow,
                    count: 20,
                    speed_mps: 5.4,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    base[0] + kick * 0.88,
                    (t * PI).sin() * 1.18,
                    base[2] + side * kick * 0.56,
                ];
                prop.rot_euler_rad = [t * TAU * 2.0, i as f32, -t * TAU * 1.8];
            }
            f.dummy.pos_m = [1.06 + kick * 0.94, (t * PI).sin() * 1.24, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * TAU * 1.65];
            f.dummy.panicked = true;
        }
        _ => {
            f.ferret_pos_m = [-0.18, (t * TAU).sin().abs() * 0.10, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.35;
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.88, 0.0, base[2] + side * 0.56];
                prop.rot_euler_rad = [1.5, i as f32, -1.4];
            }
            f.dummy.pos_m = [2.00, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_snap_bricks(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let brick_colors = [
        [0.96, 0.22, 0.20],
        [0.98, 0.80, 0.14],
        [0.20, 0.56, 0.98],
    ];
    let brick_spots = [
        [0.14_f32, 0.05_f32, -0.32_f32],
        [0.44_f32, 0.05_f32, 0.04_f32],
        [0.24_f32, 0.05_f32, 0.36_f32],
    ];
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.ferret_pos_m = [-1.08, (t * PI).sin() * 0.18, 0.0];
            let toss = ease_out(t);
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: [
                        lerp(-0.68, brick_spots[i][0], toss),
                        0.05 + (t * PI).sin() * 0.36,
                        lerp(0.0, brick_spots[i][2], toss),
                    ],
                    scale: 1.0,
                    pulse_t: 0.0,
                    color_rgb: brick_colors[i],
                };
            }
            f.dummy.pos_m = [1.34, 0.0, 0.04];
        }
        1 => {
            f.ferret_pos_m = [-1.08, 0.0, 0.0];
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: brick_spots[i],
                    scale: 1.0,
                    pulse_t: if i == 1 { t } else { 0.0 },
                    color_rgb: brick_colors[i],
                };
            }
            let step_t = 0.28_f32;
            if t < step_t {
                let walk = (t / step_t).clamp(0.0, 1.0);
                f.dummy.pos_m = [lerp(1.34, 0.46, walk), (walk * TAU).sin().abs() * 0.08, 0.04];
            } else {
                let yowch = ((t - step_t) / (1.0 - step_t)).clamp(0.0, 1.0);
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [0.44, 0.10, 0.04];
                f.vfx.ring_radius_m = lerp(0.22, 1.50, ease_out(yowch));
                f.vfx.ring_color_rgb = brick_colors[0];
                f.camera_shake_m = shake_pulse(yowch, 0.065);
                f.dummy.pos_m = [
                    lerp(0.46, 1.42, ease_out(yowch)),
                    (yowch * PI * 2.0).sin().abs() * 1.15,
                    0.04 + (yowch * TAU).sin() * 0.24,
                ];
                f.dummy.rot_euler_rad = [(yowch * 14.0).sin() * 0.45, -FRAC_PI_2 + yowch * TAU, -yowch * 1.8];
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let base = RIGHT_SIDE_PROP_REST[i];
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        base[0] + yowch * 0.52,
                        (yowch * PI).sin() * 0.70,
                        base[2] + side * yowch * 0.44,
                    ];
                    prop.rot_euler_rad = [yowch * 6.0, i as f32, side * yowch * 5.2];
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.44, 0.24, 0.04],
                    color_rgb: brick_colors[1],
                    count: 16,
                    speed_mps: 4.4,
                    size_m: 0.11,
                });
            }
        }
        _ => {
            f.ferret_pos_m = [-0.60, (t * TAU).sin().abs() * 0.14, 0.0];
            for i in 0..PREVIEW_STICKY_COUNT {
                f.vfx.sticky_nodes[i] = PreviewStickyPose {
                    visible: true,
                    pos_m: brick_spots[i],
                    scale: 1.0,
                    pulse_t: 0.1,
                    color_rgb: brick_colors[i],
                };
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [base[0] + 0.52, 0.0, base[2] + side * 0.44];
                prop.rot_euler_rad = [1.4, i as f32, side * 1.3];
            }
            f.dummy.pos_m = [1.56, 0.0, 0.04];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_roomba_paws(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let cyan = GearKind::RoombaPaws.accent_rgb();
    let p_a = [-1.18_f32, 0.0_f32, -0.45_f32];
    let p_b = [0.08_f32, 0.0_f32, 0.44_f32];
    let p_c = [1.14_f32, 0.0_f32, -0.24_f32];
    let yaw_ab = (p_b[0] - p_a[0]).atan2(p_b[2] - p_a[2]);
    let yaw_bc = (p_c[0] - p_b[0]).atan2(p_c[2] - p_b[2]);
    f.dummy.pos_m = [1.26, 0.0, -0.28];
    match phase {
        0 => {
            f.ferret_pos_m = p_a;
            f.ferret_yaw_rad = yaw_ab;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [p_a[0], 0.06, p_a[2]];
            f.vfx.ring_radius_m = 0.42;
            f.vfx.ring_color_rgb = cyan;
        }
        1 => {
            let split = 0.46_f32;
            if t < split {
                let u = (t / split).clamp(0.0, 1.0);
                let fx = lerp(p_a[0], p_b[0], u);
                let fz = lerp(p_a[2], p_b[2], u);
                f.ferret_pos_m = [fx, 0.0, fz];
                f.ferret_yaw_rad = yaw_ab;
                f.ferret_anim_input.horiz_speed_mps = 14.0;
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [fx, 0.07, fz];
                f.vfx.ring_radius_m = 0.48;
                f.vfx.ring_color_rgb = cyan;
            } else {
                let u = ((t - split) / (1.0 - split)).clamp(0.0, 1.0);
                let fx = lerp(p_b[0], p_c[0], u);
                let fz = lerp(p_b[2], p_c[2], u);
                f.ferret_pos_m = [fx, 0.0, fz];
                // Crisp 110 deg autonomous bump-pivot onto segment B -> C!
                f.ferret_yaw_rad = yaw_bc;
                f.ferret_anim_input.horiz_speed_mps = 15.0;
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = [p_b[0], 0.14, p_b[2]];
                f.vfx.ring_radius_m = lerp(0.32, 1.42, ease_out(u));
                f.vfx.ring_color_rgb = cyan;
                f.camera_shake_m = shake_pulse(u, 0.055);
                // Prop 0 punts away from the first Roomba bump; prop 2 & 3 pull toward trail.
                let base0 = RADIAL_PROP_REST[0];
                f.props[0].pos_m = [base0[0] + u * 0.45, (u * PI).sin() * 0.72, base0[2] + u * 0.68];
                f.props[0].rot_euler_rad = [u * 6.0, 0.5, u * 5.0];
                let d_hit = ((u - 0.55) / 0.45).clamp(0.0, 1.0);
                if d_hit > 0.0 {
                    f.dummy.pos_m = [1.26 + d_hit * 0.65, (d_hit * PI).sin() * 0.74, -0.28 - d_hit * 0.22];
                    f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -d_hit * 2.1];
                    f.dummy.panicked = true;
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [p_b[0], 0.22, p_b[2]],
                    color_rgb: cyan,
                    count: 14,
                    speed_mps: 4.0,
                    size_m: 0.11,
                });
            }
        }
        _ => {
            // Third autonomous pivot gliding back toward center!
            let u = ease_out(t);
            let fx = lerp(p_c[0], 0.15, u);
            let fz = lerp(p_c[2], 0.12, u);
            f.ferret_pos_m = [fx, 0.0, fz];
            f.ferret_yaw_rad = (0.15 - p_c[0]).atan2(0.12 - p_c[2]);
            f.ferret_anim_input.horiz_speed_mps = 12.0;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [fx, 0.08, fz];
            f.vfx.ring_radius_m = 0.52;
            f.vfx.ring_color_rgb = cyan;
            let base0 = RADIAL_PROP_REST[0];
            f.props[0].pos_m = [base0[0] + 0.45, 0.0, base0[2] + 0.68];
            f.dummy.pos_m = [1.91, 0.0, -0.50];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_shoelace_bandit(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let lime = GearKind::ShoelaceSneakers.accent_rgb();
    let lace_gold = [1.0, 0.86, 0.20];
    f.dummy.pos_m = [1.18, 0.0, 0.0];
    match phase {
        0 => {
            let ang = t * TAU;
            f.ferret_pos_m = [ang.cos() * 0.85, 0.0, ang.sin() * 0.42];
            f.ferret_yaw_rad = (-ang.sin()).atan2(ang.cos() * 0.5);
            f.ferret_anim_input.horiz_speed_mps = 15.0;
            f.ferret_anim_input.is_sprinting = true;
        }
        1 => {
            f.ferret_pos_m = [-0.72, 0.0, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.25, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.28, 1.98, ease_out(t));
            f.vfx.ring_color_rgb = lace_gold;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.35, 0.22, 0.0],
                    color_rgb: lime,
                    count: 16,
                    speed_mps: 4.2,
                    size_m: 0.11,
                });
            }
            // Stiff-legged potato-sack bunny hops!
            let hop = (t * PI * 3.0).sin().abs();
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                let p_hop = ((t * 3.0 + (i as f32) * 0.2) * PI).sin().abs();
                prop.pos_m = [base[0] + t * 0.22, p_hop * 0.48, base[2]];
                prop.rot_euler_rad = [0.24 * p_hop, i as f32, 0.18 * (t * TAU * 3.0).sin()];
            }
            f.dummy.pos_m = [lerp(1.18, 0.62, t), hop * 0.52, 0.0];
            f.dummy.lean_rad = 0.26 * hop;
            f.dummy.panicked = true;
        }
        _ => {
            let fall = ease_out(t);
            f.ferret_pos_m = [-0.72, (t * TAU).sin().abs() * 0.14, 0.0];
            f.ferret_yaw_rad = FRAC_PI_2 - 0.22;
            f.camera_shake_m = shake_pulse(t, 0.05);
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RADIAL_PROP_REST[i];
                prop.pos_m = [base[0] + 0.22 + fall * 0.36, (1.0 - fall) * 0.18, base[2]];
                prop.rot_euler_rad = [fall * 1.5, i as f32, fall * 1.2];
            }
            f.dummy.pos_m = [0.62 - fall * 0.22, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, fall * 1.52];
            f.dummy.panicked = true;
        }
    }
}

fn eval_wormhole_wand(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let orange = [0.98, 0.52, 0.14];
    let teal = [0.14, 0.88, 0.94];
    let portal_a = [-0.22_f32, 0.58_f32, 0.0_f32];
    let portal_b = [1.12_f32, 0.72_f32, 0.0_f32];
    f.ferret_pos_m = [-1.26, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            let open = ease_out(t);
            f.vfx.beam_visible = t < 0.75;
            f.vfx.beam_start_m = [-0.82, 0.48, 0.0];
            f.vfx.beam_end_m = if t < 0.45 { portal_a } else { portal_b };
            f.vfx.beam_radius_m = 0.036;
            f.vfx.beam_color_rgb = if t < 0.45 { orange } else { teal };
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: portal_a,
                scale: lerp(0.18, 1.0, open),
                pulse_t: t,
                color_rgb: orange,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: t > 0.35,
                pos_m: portal_b,
                scale: lerp(0.18, 1.0, ((t - 0.35) / 0.65).clamp(0.0, 1.0)),
                pulse_t: t,
                color_rgb: teal,
            };
            f.dummy.pos_m = [-0.22, 1.38, 0.0];
            for (i, prop) in f.props.iter_mut().enumerate() {
                prop.pos_m = [-0.22 + (i as f32 - 1.5) * 0.22, 1.25, (i as f32 - 1.5) * 0.16];
            }
        }
        1 => {
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: portal_a,
                scale: 1.0,
                pulse_t: t,
                color_rgb: orange,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: portal_b,
                scale: 1.0,
                pulse_t: t,
                color_rgb: teal,
            };
            let warp_split = 0.45_f32;
            if t < warp_split {
                let u = (t / warp_split).clamp(0.0, 1.0);
                f.dummy.pos_m = [portal_a[0], lerp(1.38, portal_a[1], u), 0.0];
                f.dummy.scale = lerp(1.0, 0.22, u * u);
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    prop.pos_m = [
                        lerp(portal_a[0] + (i as f32 - 1.5) * 0.22, portal_a[0], u),
                        lerp(1.25, portal_a[1], u),
                        lerp((i as f32 - 1.5) * 0.16, 0.0, u),
                    ];
                    prop.scale = lerp(1.0, 0.25, u * u);
                }
            } else {
                let u = ease_out(((t - warp_split) / (1.0 - warp_split)).clamp(0.0, 1.0));
                f.vfx.ring_visible = true;
                f.vfx.ring_center_m = portal_b;
                f.vfx.ring_radius_m = lerp(0.28, 1.48, u);
                f.vfx.ring_color_rgb = teal;
                f.dummy.pos_m = [lerp(portal_b[0], 2.02, u), portal_b[1] + (u * PI).sin() * 0.42 - u * 0.55, 0.0];
                f.dummy.scale = lerp(0.25, 1.0, (u * 3.0).min(1.0));
                f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -u * 2.5];
                f.dummy.panicked = true;
                for (i, prop) in f.props.iter_mut().enumerate() {
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    prop.pos_m = [
                        lerp(portal_b[0], 1.75 + (i as f32) * 0.16, u),
                        portal_b[1] + (u * PI).sin() * 0.36 - u * 0.58,
                        side * u * (0.28 + (i as f32) * 0.12),
                    ];
                    prop.scale = lerp(0.25, 1.0, (u * 3.0).min(1.0));
                    prop.rot_euler_rad = [u * 7.0, i as f32, -u * 6.0];
                }
            }
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: portal_b,
                    color_rgb: teal,
                    count: 18,
                    speed_mps: 5.0,
                    size_m: 0.12,
                });
            }
        }
        _ => {
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: portal_a,
                scale: 1.0,
                pulse_t: 0.25,
                color_rgb: orange,
            };
            f.vfx.sticky_nodes[1] = PreviewStickyPose {
                visible: true,
                pos_m: portal_b,
                scale: 1.0,
                pulse_t: 0.25,
                color_rgb: teal,
            };
            for (i, prop) in f.props.iter_mut().enumerate() {
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [1.75 + (i as f32) * 0.16, 0.0, side * (0.28 + (i as f32) * 0.12)];
                prop.rot_euler_rad = [1.4, i as f32, -1.2];
            }
            f.dummy.pos_m = [2.04, 0.0, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -1.55];
            f.dummy.panicked = true;
        }
    }
}

fn eval_mjolnir_hammer(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let thunder = GearKind::MjolnirHammer.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.22, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            let hx = lerp(-0.78, 1.12, ease_out(t));
            let hy = 0.56 + (t * PI).sin() * 0.26;
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [hx, hy, 0.0],
                scale: 1.0,
                pulse_t: t,
                color_rgb: thunder,
            };
            f.dummy.pos_m = [1.14, 0.0, 0.0];
        }
        1 => {
            // Hammer pins unworthy dummy squished flat under 10,000 kg!
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: true,
                pos_m: [1.14, 0.44, 0.0],
                scale: 1.08,
                pulse_t: t,
                color_rgb: thunder,
            };
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.14, 0.10, 0.0];
            f.vfx.ring_radius_m = lerp(0.26, 1.55, ease_out(t));
            f.vfx.ring_color_rgb = thunder;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.14, 0.46, 0.0],
                    color_rgb: thunder,
                    count: 18,
                    speed_mps: 4.8,
                    size_m: 0.12,
                });
            }
            f.dummy.pos_m = [1.14, 0.0, 0.0];
            f.dummy.scale = 0.62;
            f.dummy.lean_rad = 0.36 + (t * 24.0).sin() * 0.08;
            f.dummy.panicked = true;
        }
        _ => {
            // Thunder Recall rockets hammer whistling straight back through all 4 props!
            let recall = ease_out(t);
            let hx = lerp(1.14, -0.82, recall);
            f.vfx.sticky_nodes[0] = PreviewStickyPose {
                visible: t < 0.92,
                pos_m: [hx, 0.50, 0.0],
                scale: 1.05,
                pulse_t: 1.0 - t,
                color_rgb: thunder,
            };
            f.vfx.beam_visible = t < 0.48;
            f.vfx.beam_start_m = [-0.82, 0.50, 0.0];
            f.vfx.beam_end_m = [hx, 0.50, 0.0];
            f.vfx.beam_radius_m = 0.055;
            f.vfx.beam_color_rgb = [0.76, 0.94, 1.0];
            f.camera_shake_m = shake_pulse(t, 0.08);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.45, 0.50, 0.0],
                    color_rgb: [0.80, 0.94, 1.0],
                    count: 22,
                    speed_mps: 6.2,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let u = ((t - (PREVIEW_PROP_COUNT - 1 - i) as f32 * 0.08) / 0.65).clamp(0.0, 1.0);
                prop.pos_m = [
                    base[0] - u * 0.32,
                    (u * PI).sin() * 1.12,
                    base[2] + side * u * 0.68,
                ];
                prop.rot_euler_rad = [u * 8.0, i as f32, side * u * 7.2];
            }
            f.dummy.scale = lerp(0.62, 1.0, (t * 2.5).min(1.0));
            f.dummy.pos_m = [1.14 + recall * 0.62, (t * PI).sin() * 0.92, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -recall * 2.4];
            f.dummy.panicked = true;
        }
    }
}

fn eval_katamari_cone(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let pink = GearKind::KatamariCone.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_yaw_rad = FRAC_PI_2;
    match phase {
        0 => {
            f.ferret_pos_m = [-1.24, 0.0, 0.0];
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = [-0.58, 0.42, 0.0];
            f.vfx.dome_radius_m = lerp(0.22, 0.48, ease_out(t));
            f.vfx.dome_color_rgb = pink;
            f.dummy.pos_m = [1.16, 0.0, 0.0];
        }
        1 => {
            let roll = ease_out(t);
            let fx = lerp(-1.24, 0.36, roll);
            let ball_r = lerp(0.48, 0.84, roll);
            let ball_c = [fx + 0.78, ball_r * 0.82, 0.0];
            f.ferret_pos_m = [fx, 0.0, 0.0];
            f.ferret_anim_input.horiz_speed_mps = 11.5;
            f.vfx.dome_visible = true;
            f.vfx.dome_center_m = ball_c;
            f.vfx.dome_radius_m = ball_r;
            f.vfx.dome_color_rgb = pink;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [-0.46, 0.44, 0.0],
                    color_rgb: pink,
                    count: 14,
                    speed_mps: 3.4,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let stick = ((t - (i as f32) * 0.12) / 0.30).clamp(0.0, 1.0);
                let ang = t * TAU * 2.2 + (i as f32) * FRAC_PI_2;
                let orbit = [
                    ball_c[0] + ang.cos() * ball_r * 0.88,
                    ball_c[1] + ang.sin() * ball_r * 0.72,
                    if i % 2 == 0 { 0.34 } else { -0.34 },
                ];
                prop.pos_m = [
                    lerp(base[0], orbit[0], stick),
                    lerp(base[1], orbit[1].max(0.12), stick),
                    lerp(base[2], orbit[2], stick),
                ];
                prop.rot_euler_rad = [ang, i as f32, ang * 0.8];
            }
            let d_stick = ((t - 0.45) / 0.35).clamp(0.0, 1.0);
            let d_ang = t * TAU * 2.2 + 0.9;
            f.dummy.pos_m = [
                lerp(1.16, ball_c[0] + d_ang.cos() * ball_r * 0.85, d_stick),
                lerp(0.0, (ball_c[1] + d_ang.sin() * ball_r * 0.65).max(0.15), d_stick),
                0.0,
            ];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -d_ang * d_stick];
            f.dummy.panicked = d_stick > 0.0;
        }
        _ => {
            let fling = ease_out(t);
            f.ferret_pos_m = [0.36, 0.0, 0.0];
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [1.14, 0.62, 0.0];
            f.vfx.ring_radius_m = lerp(0.55, 2.05, fling);
            f.vfx.ring_color_rgb = pink;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [1.14, 0.65, 0.0],
                    color_rgb: pink,
                    count: 22,
                    speed_mps: 5.8,
                    size_m: 0.14,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                prop.pos_m = [
                    lerp(1.14, 1.88 + (i as f32) * 0.14, fling),
                    (1.0 - t) * 0.85 + (t * PI).sin() * 0.45,
                    side * lerp(0.32, 0.96, fling),
                ];
                prop.rot_euler_rad = [t * 8.5, i as f32, -t * 7.5];
            }
            f.dummy.pos_m = [lerp(1.14, 2.08, fling), (1.0 - t) * 0.78 + (t * PI).sin() * 0.50, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -t * 2.8];
            f.dummy.panicked = true;
        }
    }
}

fn eval_checkout_scanner(f: &mut PreviewFrame, phase: usize, t: f32, entered: bool) {
    let laser = GearKind::CheckoutScanner.accent_rgb();
    f.props = right_side_rest_props();
    f.ferret_pos_m = [-1.24, 0.0, 0.0];
    f.ferret_yaw_rad = FRAC_PI_2;
    f.dummy.pos_m = [1.18, 0.0, 0.0];
    match phase {
        0 => {
            f.vfx.beam_visible = t > 0.30;
            f.vfx.beam_start_m = [-0.80, 0.48, 0.0];
            f.vfx.beam_end_m = [lerp(0.10, 0.90, t), 0.32, 0.0];
            f.vfx.beam_radius_m = 0.032;
            f.vfx.beam_color_rgb = laser;
        }
        1 => {
            let sweep = (t * 4.0).floor().min(3.0) as usize;
            let target = if sweep < 3 {
                RIGHT_SIDE_PROP_REST[sweep]
            } else {
                [1.18, 0.45, 0.0]
            };
            f.vfx.beam_visible = true;
            f.vfx.beam_start_m = [-0.80, 0.48, 0.0];
            f.vfx.beam_end_m = [target[0], target[1].max(0.36), target[2]];
            f.vfx.beam_radius_m = 0.052 + (t * 30.0).sin().abs() * 0.018;
            f.vfx.beam_color_rgb = laser;
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [target[0], 0.08, target[2]];
            f.vfx.ring_radius_m = 0.46 + (t * 24.0).sin().abs() * 0.16;
            f.vfx.ring_color_rgb = laser;
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.68, 0.42, 0.0],
                    color_rgb: laser,
                    count: 14,
                    speed_mps: 3.6,
                    size_m: 0.11,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let buzz = if i <= sweep { (t * 36.0 + i as f32).sin().abs() * 0.10 } else { 0.0 };
                prop.pos_m = [base[0], buzz, base[2]];
            }
            f.dummy.pos_m = [1.18, if sweep >= 3 { (t * 32.0).sin().abs() * 0.14 } else { 0.0 }, 0.0];
            f.dummy.panicked = true;
        }
        _ => {
            // Popcorn-catapult all 4 props & dummy skyward one by one!
            f.vfx.ring_visible = true;
            f.vfx.ring_center_m = [0.88, 0.14, 0.0];
            f.vfx.ring_radius_m = lerp(0.35, 2.05, ease_out(t));
            f.vfx.ring_color_rgb = laser;
            f.camera_shake_m = shake_pulse(t, 0.075);
            if entered {
                f.vfx.burst_trigger = Some(PreviewBurst {
                    pos_m: [0.95, 0.45, 0.0],
                    color_rgb: laser,
                    count: 20,
                    speed_mps: 5.8,
                    size_m: 0.13,
                });
            }
            for (i, prop) in f.props.iter_mut().enumerate() {
                let base = RIGHT_SIDE_PROP_REST[i];
                let u = ((t - (i as f32) * 0.11) / 0.56).clamp(0.0, 1.0);
                let pop = ease_out(u);
                prop.pos_m = [
                    base[0] + pop * 0.42,
                    (u * PI).sin() * 1.42,
                    base[2],
                ];
                prop.rot_euler_rad = [u * 9.0, i as f32, -u * 8.0];
            }
            let d_u = ((t - 0.22) / 0.78).clamp(0.0, 1.0);
            f.dummy.pos_m = [1.18 + ease_out(d_u) * 0.56, (d_u * PI).sin() * 1.48, 0.0];
            f.dummy.rot_euler_rad = [0.0, -FRAC_PI_2, -d_u * 3.0];
            f.dummy.panicked = true;
        }
    }
}
