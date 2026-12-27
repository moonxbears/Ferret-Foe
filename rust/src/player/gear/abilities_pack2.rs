//! Pure-Rust (Godot-free) tuning constants, clamped 60 Hz physics math helpers, and unit tests
//! for Pack 2 wearables (indices `30..50`: `FerretzillaHood` through `CheckoutScanner`).
//!
//! All constants carry explicit SI unit suffixes (`_M`, `_MPS`, `_SECS`, `_DEG`, `_RAD`, `_KG`)
//! and every spatial/velocity helper is NaN-safe, zero-allocation, and velocity-clamped against
//! the canonical ability ceilings in [`super::abilities`].

use crate::physics::tuning::{clamp_vec3_len, wrap_angle_rad};
use crate::player::gear::abilities::{
    ABILITY_MAX_FERRET_SPEED_MPS, ABILITY_MAX_PROP_IMPULSE_MPS, is_finite_vec3, len_sq,
    normalize_or, sanitize_vec3, sub,
};
use std::f32::consts::TAU;

// ---------------------------------------------------------------------------
// Pack 2 canonical tuning constants (SI units)
// ---------------------------------------------------------------------------

/// Active Kaiju growth duration of `FerretzillaHood` (`Kaiju Growth Spurt`).
pub const ABILITY_FERRETZILLA_DURATION_SECS: f32 = 6.5;
/// Peak uniform visual/physics scale during `FerretzillaHood`.
pub const ABILITY_FERRETZILLA_MAX_SCALE: f32 = 3.2;
/// Smooth ease-in and ease-out ramp duration for `FerretzillaHood` scaling.
pub const ABILITY_FERRETZILLA_EASE_SECS: f32 = 0.55;
/// Bass roar shockwave radius on `FerretzillaHood` activation.
pub const ABILITY_FERRETZILLA_ROAR_RADIUS_M: f32 = 13.0;
/// Bass roar radial impulse speed on `FerretzillaHood` activation.
pub const ABILITY_FERRETZILLA_ROAR_POWER_MPS: f32 = 25.0;
/// Footstep stomp shockwave radius while giant in `FerretzillaHood`.
pub const ABILITY_FERRETZILLA_STOMP_RADIUS_M: f32 = 6.5;
/// Footstep stomp impulse speed while giant in `FerretzillaHood`.
pub const ABILITY_FERRETZILLA_STOMP_POWER_MPS: f32 = 19.0;
/// Locomotion speed multiplier while giant in `FerretzillaHood`.
pub const ABILITY_FERRETZILLA_SPEED_MULT: f32 = 1.22;

/// Maximum simultaneous solid glass walls placed by `MimeBeret` (`Invisible Mime Wall`).
pub const ABILITY_MIME_WALL_MAX_LIVE: usize = 3;
/// Lifetime of each placed `MimeBeret` glass wall.
pub const ABILITY_MIME_WALL_DURATION_SECS: f32 = 10.0;
/// Forward placement offset in front of the ferret for `MimeBeret`.
pub const ABILITY_MIME_WALL_PLACE_DIST_M: f32 = 3.6;
/// Width of each solid `MimeBeret` glass wall.
pub const ABILITY_MIME_WALL_WIDTH_M: f32 = 4.2;
/// Height of each solid `MimeBeret` glass wall.
pub const ABILITY_MIME_WALL_HEIGHT_M: f32 = 2.8;
/// Collision thickness of each solid `MimeBeret` glass wall.
pub const ABILITY_MIME_WALL_THICKNESS_M: f32 = 0.35;
/// Rebound impulse speed imparted when bodies bonk a `MimeBeret` wall.
pub const ABILITY_MIME_WALL_REBOUND_MPS: f32 = 16.0;

/// Telekinetic hold duration of `PsiCraneVisor` (`Telekinetic Lift & Slam`).
pub const ABILITY_PSI_CRANE_DURATION_SECS: f32 = 3.5;
/// Forward target acquisition range for `PsiCraneVisor`.
pub const ABILITY_PSI_CRANE_RANGE_M: f32 = 16.0;
/// Acquisition cone half-angle in degrees for `PsiCraneVisor`.
pub const ABILITY_PSI_CRANE_HALF_ANGLE_DEG: f32 = 32.0;
/// Maximum simultaneous props/NPCs hoisted by `PsiCraneVisor`.
pub const ABILITY_PSI_CRANE_MAX_TARGETS: usize = 6;
/// Forward hover distance ahead of the ferret while holding targets with `PsiCraneVisor`.
pub const ABILITY_PSI_CRANE_HOLD_DIST_M: f32 = 5.5;
/// Vertical hover altitude above ferret origin while holding targets with `PsiCraneVisor`.
pub const ABILITY_PSI_CRANE_HOLD_HEIGHT_M: f32 = 3.6;
/// Proportional spring pull gain used to hover targets toward crane hold slots.
pub const ABILITY_PSI_CRANE_PULL_GAIN: f32 = 8.5;
/// Downward-and-forward slam speed when `PsiCraneVisor` releases or slams early.
pub const ABILITY_PSI_CRANE_SLAM_POWER_MPS: f32 = 28.0;

/// Active frost-cone visual/beam burst duration for `CryoBreathMask`.
pub const ABILITY_CRYO_BEAM_SECS: f32 = 0.55;
/// Cone reach of `CryoBreathMask` (`Sub-Zero Frost Breath`).
pub const ABILITY_CRYO_RANGE_M: f32 = 13.0;
/// Cone half-angle in degrees for `CryoBreathMask`.
pub const ABILITY_CRYO_HALF_ANGLE_DEG: f32 = 30.0;
/// Forward curling slide push imparted to freshly frozen targets.
pub const ABILITY_CRYO_SLIDE_POWER_MPS: f32 = 15.5;
/// Duration frozen props and NPCs keep icy low-friction physics.
pub const ABILITY_CRYO_FREEZE_DURATION_SECS: f32 = 6.0;

/// Radius of `MassScramblerMonocle` (`Physics Mass Flip`).
pub const ABILITY_MASS_FLIP_RADIUS_M: f32 = 14.0;
/// Duration props retain inverted mass and gravity under `MassScramblerMonocle`.
pub const ABILITY_MASS_FLIP_DURATION_SECS: f32 = 7.0;

/// Number of floating trap bubbles blown per `BubbleWandRing` activation.
pub const ABILITY_BUBBLE_COUNT: usize = 3;
/// Maximum live floating trap bubbles simultaneously in the world.
pub const ABILITY_BUBBLE_MAX_LIVE: usize = 6;
/// Lifetime of each `BubbleWandRing` trap bubble before popping.
pub const ABILITY_BUBBLE_DURATION_SECS: f32 = 4.5;
/// Forward launch speed of each newly blown trap bubble.
pub const ABILITY_BUBBLE_LAUNCH_SPEED_MPS: f32 = 9.5;
/// Gentle upward buoyancy climb speed of each floating trap bubble.
pub const ABILITY_BUBBLE_LIFT_SPEED_MPS: f32 = 2.4;
/// Capture radius around each floating soap bubble.
pub const ABILITY_BUBBLE_TRAP_RADIUS_M: f32 = 1.65;
/// Outward bouncy suds impulse speed when a bubble pops.
pub const ABILITY_BUBBLE_POP_POWER_MPS: f32 = 16.5;

/// Active laser-dot projection duration of `RedDotSpecs` (`Unstoppable Red Dot`).
pub const ABILITY_RED_DOT_DURATION_SECS: f32 = 4.5;
/// Default forward projection distance of `RedDotSpecs` when no closer hit is set.
pub const ABILITY_RED_DOT_CAST_DIST_M: f32 = 11.0;
/// Radius within which NPCs and chickens chase and dive-tackle the red laser dot.
pub const ABILITY_RED_DOT_ATTRACT_RADIUS_M: f32 = 16.0;

/// Active energy-sphere roll duration of `HoloHamsterPack` (`Plasma-Ball Ricochet`).
pub const ABILITY_HAMSTER_DURATION_SECS: f32 = 4.5;
/// Locomotion speed multiplier while rolling inside `HoloHamsterPack`.
pub const ABILITY_HAMSTER_SPEED_MULT: f32 = 1.75;
/// Visual/physical radius of the glowing hamster-ball sphere.
pub const ABILITY_HAMSTER_BALL_RADIUS_M: f32 = 1.55;
/// Pinball knockback radius around the rolling `HoloHamsterPack` sphere.
pub const ABILITY_HAMSTER_KNOCKBACK_RADIUS_M: f32 = 3.2;
/// Pinball knockback speed imparted to struck props and NPCs.
pub const ABILITY_HAMSTER_KNOCKBACK_POWER_MPS: f32 = 24.0;

/// Forward cartoon fart-jet speed for `WhoopeeCushionPack` (`Whoopee Rocket Blast`).
pub const ABILITY_WHOOPEE_JET_FWD_MPS: f32 = 22.0;
/// Upward cartoon fart-jet boost for `WhoopeeCushionPack`.
pub const ABILITY_WHOOPEE_JET_UP_MPS: f32 = 10.5;
/// Lime-green stink-panic shockwave radius left behind by `WhoopeeCushionPack`.
pub const ABILITY_WHOOPEE_STINK_RADIUS_M: f32 = 9.5;
/// Panic knockback speed inside `WhoopeeCushionPack`'s stink cloud.
pub const ABILITY_WHOOPEE_STINK_POWER_MPS: f32 = 18.0;

/// Maximum simultaneous dropped vending machines from `VendingMachinePack`.
pub const ABILITY_VENDING_MAX_LIVE: usize = 2;
/// Simulated rigid-body mass of each dropped mystery vending machine.
pub const ABILITY_VENDING_MASS_KG: f32 = 180.0;
/// Forward aim offset ahead of the ferret where the vending machine drops.
pub const ABILITY_VENDING_DROP_DIST_M: f32 = 5.5;
/// Spawn height above the ground target for the cartoon sky-drop.
pub const ABILITY_VENDING_DROP_HEIGHT_M: f32 = 7.5;
/// Lifetime of each dropped vending machine before despawning.
pub const ABILITY_VENDING_LIFETIME_SECS: f32 = 10.0;
/// Impact shockwave radius when the vending machine slams the ground.
pub const ABILITY_VENDING_IMPACT_RADIUS_M: f32 = 7.0;
/// Impact shockwave knockback speed on vending machine touchdown.
pub const ABILITY_VENDING_IMPACT_POWER_MPS: f32 = 26.0;

/// Active speedster dash duration of `MachSneakers` (`Supersonic Slipstream`).
pub const ABILITY_MACH_DURATION_SECS: f32 = 2.4;
/// Locomotion speed multiplier during `MachSneakers`.
pub const ABILITY_MACH_SPEED_MULT: f32 = 2.20;
/// Instant forward burst speed on `MachSneakers` activation.
pub const ABILITY_MACH_DASH_SPEED_MPS: f32 = 28.0;
/// Vacuum slipstream wake radius trailing behind the ferret during `MachSneakers`.
pub const ABILITY_MACH_WAKE_RADIUS_M: f32 = 7.5;
/// Vacuum pull speed imparted to props and crowds in `MachSneakers`'s wake.
pub const ABILITY_MACH_WAKE_PULL_MPS: f32 = 16.0;

/// Maximum simultaneous stone stunt ramps erected by `TectonicGreaves` (`Earth-Pillar Erupt`).
pub const ABILITY_TECTONIC_MAX_LIVE: usize = 3;
/// Lifetime of each erupted `TectonicGreaves` stone pillar.
pub const ABILITY_TECTONIC_DURATION_SECS: f32 = 9.0;
/// Forward placement distance ahead of the ferret for `TectonicGreaves`.
pub const ABILITY_TECTONIC_PLACE_DIST_M: f32 = 3.8;
/// Height of each erupted angled stone ramp-pillar.
pub const ABILITY_TECTONIC_HEIGHT_M: f32 = 3.6;
/// Width of each erupted angled stone ramp-pillar.
pub const ABILITY_TECTONIC_WIDTH_M: f32 = 2.6;
/// Upward eruption launch radius around each emerging stone pillar.
pub const ABILITY_TECTONIC_LAUNCH_RADIUS_M: f32 = 4.5;
/// Upward launch speed imparted to props and NPCs above the erupting pillar.
pub const ABILITY_TECTONIC_LAUNCH_POWER_MPS: f32 = 24.0;

/// Forward honk-punt cone reach of `ClownShoes` (`Mega Honk-Kick`).
pub const ABILITY_CLOWN_RANGE_M: f32 = 8.5;
/// Forward honk-punt cone half-angle in degrees for `ClownShoes`.
pub const ABILITY_CLOWN_HALF_ANGLE_DEG: f32 = 42.0;
/// Forward somersault kick speed of `ClownShoes`.
pub const ABILITY_CLOWN_PUNT_POWER_MPS: f32 = 25.0;
/// Upward slapstick flip lift speed of `ClownShoes`.
pub const ABILITY_CLOWN_UP_LIFT_MPS: f32 = 10.5;

/// Number of painful plastic bricks scattered per `SnapBrickSlippers` activation.
pub const ABILITY_BRICK_DROP_COUNT: usize = 8;
/// Maximum simultaneous live toy bricks on the ground.
pub const ABILITY_BRICK_MAX_LIVE: usize = 16;
/// Step-on trigger radius around each scattered plastic brick.
pub const ABILITY_BRICK_TRIGGER_RADIUS_M: f32 = 1.05;
/// Cartoon *YOWCH!* upward hop-topple speed when an NPC steps on a brick.
pub const ABILITY_BRICK_HOP_POWER_MPS: f32 = 16.5;

/// Active autonomous cruise duration of `RoombaPaws` (`Autonomous Bump-Turbo`).
pub const ABILITY_ROOMBA_DURATION_SECS: f32 = 3.8;
/// Locomotion speed multiplier during `RoombaPaws`.
pub const ABILITY_ROOMBA_SPEED_MULT: f32 = 1.65;
/// Forward autonomous cruise speed during `RoombaPaws`.
pub const ABILITY_ROOMBA_CRUISE_SPEED_MPS: f32 = 18.5;
/// Bump-punt collision radius around the cruising ferret.
pub const ABILITY_ROOMBA_BUMP_RADIUS_M: f32 = 2.8;
/// Sideways punt speed when bumping props or NPCs during `RoombaPaws`.
pub const ABILITY_ROOMBA_BUMP_POWER_MPS: f32 = 21.0;
/// Default robot-vacuum ricochet pivot angle in degrees on obstacle contact.
pub const ABILITY_ROOMBA_PIVOT_DEG: f32 = 110.0;

/// Crowd tie-up radius of `ShoelaceSneakers` (`Double-Knot Own-Laces`).
pub const ABILITY_SHOELACE_RADIUS_M: f32 = 9.5;
/// Duration nearby NPCs remain stuck in stiff bunny-hop mode.
pub const ABILITY_SHOELACE_DURATION_SECS: f32 = 5.0;
/// Cheeky zip-through dash speed on `ShoelaceSneakers` activation.
pub const ABILITY_SHOELACE_DASH_SPEED_MPS: f32 = 21.0;

/// Maximum placement cast distance for `WormholeWand` (`Dual-Link Wormhole`).
pub const ABILITY_PORTAL_CAST_RANGE_M: f32 = 24.0;
/// Trigger capture radius of each Orange or Teal wormhole hoop.
pub const ABILITY_PORTAL_RADIUS_M: f32 = 1.65;
/// Clearance distance ahead of the exit portal hoop so bodies never re-trigger immediately.
pub const ABILITY_PORTAL_EXIT_OFFSET_M: f32 = 2.0;
/// Minimum exit pop speed so stationary/slow entries emerge crisply from the linked hoop.
pub const ABILITY_PORTAL_MIN_EXIT_SPEED_MPS: f32 = 7.5;
/// Per-body anti-oscillation cooldown after warping through a wormhole pair.
pub const ABILITY_PORTAL_COOLDOWN_SECS: f32 = 0.85;

/// Forward throw speed of `MjolnirHammer` (`Unworthy Pin & Recall`).
pub const ABILITY_MJOLNIR_LAUNCH_SPEED_MPS: f32 = 28.0;
/// Flavor/canonical cosmic pin weight applied to unworthy struck targets.
pub const ABILITY_MJOLNIR_PIN_MASS_KG: f32 = 10_000.0;
/// Swept hit detection radius of the thrown plush-hammer.
pub const ABILITY_MJOLNIR_HIT_RADIUS_M: f32 = 1.35;
/// Return flight speed when recalling `MjolnirHammer` back to the ferret's paw.
pub const ABILITY_MJOLNIR_RECALL_SPEED_MPS: f32 = 32.0;
/// Crowd bowling sweep radius along `MjolnirHammer`'s thunder recall flight path.
pub const ABILITY_MJOLNIR_RECALL_SWEEP_RADIUS_M: f32 = 2.8;
/// Knockback impulse speed dealt by the returning `MjolnirHammer`.
pub const ABILITY_MJOLNIR_RECALL_POWER_MPS: f32 = 24.0;

/// Active roll-up duration of `KatamariCone` (`Sugar-Swirl Roll-Up`).
pub const ABILITY_KATAMARI_DURATION_SECS: f32 = 5.0;
/// Starting sticky cotton-candy ball radius with zero items glued.
pub const ABILITY_KATAMARI_BASE_RADIUS_M: f32 = 0.95;
/// Maximum grown cotton-candy ball radius ceiling.
pub const ABILITY_KATAMARI_MAX_RADIUS_M: f32 = 2.65;
/// Radius added per glued prop or NPC on the Katamari ball.
pub const ABILITY_KATAMARI_GROWTH_PER_ITEM_M: f32 = 0.16;
/// Maximum simultaneous props/NPCs glued to the rolling Katamari ball.
pub const ABILITY_KATAMARI_MAX_STUCK: usize = 10;
/// Forward lead distance ahead of the ferret's paws where the Katamari core rolls.
pub const ABILITY_KATAMARI_LEAD_DIST_M: f32 = 2.35;
/// Outward finale fling speed when `KatamariCone` expires.
pub const ABILITY_KATAMARI_FLING_POWER_MPS: f32 = 24.0;

/// Active barcode-sweep duration of `CheckoutScanner` (`Unexpected Item Eject`).
pub const ABILITY_CHECKOUT_DURATION_SECS: f32 = 2.2;
/// Forward scan cone reach of `CheckoutScanner`.
pub const ABILITY_CHECKOUT_RANGE_M: f32 = 15.0;
/// Forward scan cone half-angle in degrees for `CheckoutScanner`.
pub const ABILITY_CHECKOUT_HALF_ANGLE_DEG: f32 = 28.0;
/// Maximum targets tagged and sky-ejected per `CheckoutScanner` sweep.
pub const ABILITY_CHECKOUT_MAX_TARGETS: usize = 4;
/// Upward sky-ejection velocity imparted to each scanned unexpected item.
pub const ABILITY_CHECKOUT_EJECT_Y_MPS: f32 = 22.0;
/// Outward radial scatter velocity imparted to each scanned unexpected item.
pub const ABILITY_CHECKOUT_EJECT_OUT_MPS: f32 = 9.5;

const GOLDEN_ANGLE_RAD: f32 = 2.399_963_2;
const ROOMBA_WALL_BIAS_DEG: f32 = 18.0;
const ROOMBA_PIVOT_JITTER_DEG: f32 = 12.0;

// ---------------------------------------------------------------------------
// Pack 2 pure-Rust 60 Hz physics & spatial math helpers (NaN-safe & clamped)
// ---------------------------------------------------------------------------

/// Compute smoothstep eased Kaiju scale (`1.0..=ABILITY_FERRETZILLA_MAX_SCALE`) from the
/// remaining and total duration timers of `FerretzillaHood`.
///
/// Smoothly eases in over the first `ABILITY_FERRETZILLA_EASE_SECS`, holds full `3.2x` scale
/// across the middle plateau, and smoothly eases back down to `1.0x` over the final ramp.
pub fn compute_ferretzilla_scale(remaining_secs: f32, total_duration_secs: f32) -> f32 {
    if !remaining_secs.is_finite()
        || !total_duration_secs.is_finite()
        || remaining_secs <= 0.0
        || total_duration_secs <= 0.0
    {
        return 1.0;
    }
    let clamped_rem = remaining_secs.min(total_duration_secs);
    let elapsed = (total_duration_secs - clamped_rem).max(0.0);
    let ease = ABILITY_FERRETZILLA_EASE_SECS.min(total_duration_secs * 0.45).max(1e-4);
    let t_in = (elapsed / ease).clamp(0.0, 1.0);
    let t_out = (clamped_rem / ease).clamp(0.0, 1.0);
    let t = t_in.min(t_out);
    let smooth = t * t * (3.0 - 2.0 * t);
    1.0 + (ABILITY_FERRETZILLA_MAX_SCALE - 1.0) * smooth
}

/// Compute exit world position and velocity for any body (ferret, prop, or NPC) warping out
/// of a `WormholeWand` exit hoop.
///
/// Places the body `ABILITY_PORTAL_EXIT_OFFSET_M` clear along `exit_normal` (with slight
/// vertical ground clearance) and redirects incoming speed along `exit_normal` with a minimum
/// pop-out velocity of `ABILITY_PORTAL_MIN_EXIT_SPEED_MPS`, clamped to `ABILITY_MAX_FERRET_SPEED_MPS`.
pub fn compute_portal_exit_transform(
    exit_portal_pos_m: [f32; 3],
    exit_normal: [f32; 3],
    incoming_vel_mps: [f32; 3],
) -> ([f32; 3], [f32; 3]) {
    let exit_pos = sanitize_vec3(exit_portal_pos_m);
    let n = normalize_or(exit_normal, [0.0, 0.0, 1.0]);
    let vel_in = sanitize_vec3(incoming_vel_mps);
    let in_speed = len_sq(vel_in).sqrt();
    let exit_speed = in_speed.clamp(
        ABILITY_PORTAL_MIN_EXIT_SPEED_MPS,
        ABILITY_MAX_FERRET_SPEED_MPS,
    );

    let out_pos = [
        exit_pos[0] + n[0] * ABILITY_PORTAL_EXIT_OFFSET_M,
        exit_pos[1] + n[1] * ABILITY_PORTAL_EXIT_OFFSET_M + 0.25,
        exit_pos[2] + n[2] * ABILITY_PORTAL_EXIT_OFFSET_M,
    ];
    let lift_y = (n[1] * exit_speed).max(vel_in[1].clamp(0.0, 6.0)) + 1.6;
    let raw_vel = [n[0] * exit_speed, lift_y, n[2] * exit_speed];
    let out_vel = clamp_vec3_len(raw_vel, ABILITY_MAX_FERRET_SPEED_MPS);
    (out_pos, out_vel)
}

/// Compute current sticky cotton-candy ball radius for `KatamariCone` given `stuck_count` glued items.
pub fn compute_katamari_radius(stuck_count: usize) -> f32 {
    let clamped = stuck_count.min(ABILITY_KATAMARI_MAX_STUCK) as f32;
    (ABILITY_KATAMARI_BASE_RADIUS_M + clamped * ABILITY_KATAMARI_GROWTH_PER_ITEM_M)
        .min(ABILITY_KATAMARI_MAX_RADIUS_M)
}

/// Compute a rolling surface-offset vector from the `KatamariCone` core center for glued item
/// `item_index` at rolling angle `spin_angle_rad`.
///
/// Uses a golden-angle Fibonacci sphere distribution rotated smoothly by `spin_angle_rad` so
/// up to `ABILITY_KATAMARI_MAX_STUCK` glued props and NPCs ride evenly around the ball without
/// overlapping.
pub fn compute_katamari_orbit_offset(
    ball_radius_m: f32,
    item_index: usize,
    spin_angle_rad: f32,
) -> [f32; 3] {
    let r = if ball_radius_m.is_finite() {
        ball_radius_m.clamp(0.4, ABILITY_KATAMARI_MAX_RADIUS_M)
    } else {
        ABILITY_KATAMARI_BASE_RADIUS_M
    };
    let spin = if spin_angle_rad.is_finite() {
        spin_angle_rad
    } else {
        0.0
    };
    let slot = item_index % ABILITY_KATAMARI_MAX_STUCK;
    let n = ABILITY_KATAMARI_MAX_STUCK as f32;
    let y0 = 1.0 - 2.0 * ((slot as f32 + 0.5) / n);
    let r_xz = (1.0 - y0 * y0).max(0.0).sqrt();
    let theta = (slot as f32) * GOLDEN_ANGLE_RAD;
    let (st, ct) = theta.sin_cos();
    let p0 = [r_xz * ct, y0, r_xz * st];

    // Roll pitch around local X axis, then gentle yaw twist around Y axis.
    let (sx, cx) = spin.sin_cos();
    let p1 = [p0[0], p0[1] * cx - p0[2] * sx, p0[1] * sx + p0[2] * cx];
    let (sy, cy) = (spin * 0.35).sin_cos();
    let p2 = [p1[0] * cy + p1[2] * sy, p1[1], -p1[0] * sy + p1[2] * cy];

    [p2[0] * r, p2[1] * r, p2[2] * r]
}

/// Compute the next Roomba heading yaw (radians, matching ferret `atan2(x, z)` convention)
/// after bumping into a wall/obstacle with horizontal normal `hit_normal_xz`.
///
/// When `hit_normal_xz` is valid (non-zero), reflects the current heading across the surface
/// normal with a small alternating Roomba zig-zag bias so it never stalls between parallel walls.
/// When `hit_normal_xz` is near-zero (open-floor prop bump), pivots by `ABILITY_ROOMBA_PIVOT_DEG`
/// with slight deterministic variation per `bounce_count`.
pub fn compute_roomba_ricochet_yaw(
    current_yaw_rad: f32,
    hit_normal_xz: [f32; 2],
    bounce_count: usize,
) -> f32 {
    let yaw = if current_yaw_rad.is_finite() {
        current_yaw_rad
    } else {
        0.0
    };
    let (sy, cy) = yaw.sin_cos();
    let fwd = [sy, cy];

    let n_finite = hit_normal_xz[0].is_finite() && hit_normal_xz[1].is_finite();
    let n_len_sq = if n_finite {
        hit_normal_xz[0] * hit_normal_xz[0] + hit_normal_xz[1] * hit_normal_xz[1]
    } else {
        0.0
    };

    if n_len_sq > 1e-6 {
        let inv = n_len_sq.sqrt().recip();
        let n = [hit_normal_xz[0] * inv, hit_normal_xz[1] * inv];
        let d = fwd[0] * n[0] + fwd[1] * n[1];
        let refl = if d < 0.0 {
            [fwd[0] - 2.0 * d * n[0], fwd[1] - 2.0 * d * n[1]]
        } else {
            n
        };
        let bias_sign = if bounce_count.is_multiple_of(2) {
            1.0_f32
        } else {
            -1.0_f32
        };
        let base_yaw = refl[0].atan2(refl[1]);
        wrap_angle_rad(base_yaw + bias_sign * ROOMBA_WALL_BIAS_DEG.to_radians())
    } else {
        let jitter_step = (bounce_count % 3) as f32 - 1.0;
        let pivot_rad =
            (ABILITY_ROOMBA_PIVOT_DEG + jitter_step * ROOMBA_PIVOT_JITTER_DEG).to_radians();
        wrap_angle_rad(yaw + pivot_rad)
    }
}

/// Compute 8 fanned world-space drop positions ahead and beside `origin_m` for
/// `SnapBrickSlippers` (`Midnight Brick Spill`).
pub fn compute_brick_scatter_offsets(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> [[f32; 3]; ABILITY_BRICK_DROP_COUNT] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    // (lateral_m, forward_m) staggered two-row scatter fan right across pedestrian paths.
    const BRICK_FAN_M: [(f32, f32); ABILITY_BRICK_DROP_COUNT] = [
        (-1.65, 1.35),
        (-0.55, 1.55),
        (0.55, 1.55),
        (1.65, 1.35),
        (-1.25, 2.55),
        (-0.35, 2.85),
        (0.35, 2.85),
        (1.25, 2.55),
    ];
    std::array::from_fn(|i| {
        let (lat, forward) = BRICK_FAN_M[i];
        [
            origin[0] + right[0] * lat + fwd[0] * forward,
            origin[1] + 0.04,
            origin[2] + right[2] * lat + fwd[2] * forward,
        ]
    })
}

/// Compute 3 fanned gentle launch velocities for `BubbleWandRing` (`Iridescent Bubble Lift`).
pub fn compute_bubble_spawn_velocities(
    forward_dir: [f32; 3],
) -> [[f32; 3]; ABILITY_BUBBLE_COUNT] {
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    const SPREAD_ANGLES_RAD: [f32; ABILITY_BUBBLE_COUNT] = [-0.28, 0.0, 0.28];
    std::array::from_fn(|i| {
        let (s, c) = SPREAD_ANGLES_RAD[i].sin_cos();
        let dir = [fwd[0] * c + right[0] * s, 0.0, fwd[2] * c + right[2] * s];
        let raw = [
            dir[0] * ABILITY_BUBBLE_LAUNCH_SPEED_MPS,
            ABILITY_BUBBLE_LIFT_SPEED_MPS + (i as f32) * 0.25,
            dir[2] * ABILITY_BUBBLE_LAUNCH_SPEED_MPS,
        ];
        clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS)
    })
}

/// Compute the levitated world-space hover target position for one `PsiCraneVisor` held target
/// so up to `ABILITY_PSI_CRANE_MAX_TARGETS` targets orbit smoothly in a raised magenta cluster.
pub fn compute_psi_crane_hold_slot(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
    slot_index: usize,
    total_held: usize,
    time_secs: f32,
) -> [f32; 3] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let t = if time_secs.is_finite() { time_secs } else { 0.0 };
    let count = total_held.clamp(1, ABILITY_PSI_CRANE_MAX_TARGETS);
    let idx = slot_index % count;
    let center = [
        origin[0] + fwd[0] * ABILITY_PSI_CRANE_HOLD_DIST_M,
        origin[1] + ABILITY_PSI_CRANE_HOLD_HEIGHT_M,
        origin[2] + fwd[2] * ABILITY_PSI_CRANE_HOLD_DIST_M,
    ];
    let ring_r = if count == 1 { 0.0 } else { 1.45 };
    let angle = t * 1.9 + (idx as f32) * (TAU / count as f32);
    let (sa, ca) = angle.sin_cos();
    let bob_y = (t * 3.2 + (idx as f32) * 1.1).sin() * 0.28;
    [
        center[0] + right[0] * (ca * ring_r) + fwd[0] * (sa * ring_r * 0.65),
        center[1] + bob_y,
        center[2] + right[2] * (ca * ring_r) + fwd[2] * (sa * ring_r * 0.65),
    ]
}

/// Compute the center position and facing yaw (radians) for a placed `MimeBeret` glass wall.
pub fn compute_mime_wall_transform(origin_m: [f32; 3], forward_dir: [f32; 3]) -> ([f32; 3], f32) {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let pos = [
        origin[0] + fwd[0] * ABILITY_MIME_WALL_PLACE_DIST_M,
        origin[1] + ABILITY_MIME_WALL_HEIGHT_M * 0.5,
        origin[2] + fwd[2] * ABILITY_MIME_WALL_PLACE_DIST_M,
    ];
    let yaw = fwd[0].atan2(fwd[2]);
    (pos, yaw)
}

/// Compute the base position and facing yaw (radians) for an erupted `TectonicGreaves` ramp pillar.
pub fn compute_tectonic_pillar_transform(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> ([f32; 3], f32) {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let pos = [
        origin[0] + fwd[0] * ABILITY_TECTONIC_PLACE_DIST_M,
        origin[1],
        origin[2] + fwd[2] * ABILITY_TECTONIC_PLACE_DIST_M,
    ];
    let yaw = fwd[0].atan2(fwd[2]);
    (pos, yaw)
}

/// Compute `(sky_spawn_pos_m, ground_target_pos_m)` for `VendingMachinePack`'s sky-drop.
pub fn compute_vending_drop_positions(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> ([f32; 3], [f32; 3]) {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let ground = [
        origin[0] + fwd[0] * ABILITY_VENDING_DROP_DIST_M,
        origin[1],
        origin[2] + fwd[2] * ABILITY_VENDING_DROP_DIST_M,
    ];
    let sky = [
        ground[0],
        ground[1] + ABILITY_VENDING_DROP_HEIGHT_M,
        ground[2],
    ];
    (sky, ground)
}

/// Compute clamped upward-and-outward sky-ejection velocity for `CheckoutScanner` targets.
pub fn compute_checkout_eject_vel(
    origin_m: [f32; 3],
    target_pos_m: [f32; 3],
    eject_y_mps: f32,
    eject_out_mps: f32,
) -> [f32; 3] {
    if !is_finite_vec3(origin_m)
        || !is_finite_vec3(target_pos_m)
        || !eject_y_mps.is_finite()
        || !eject_out_mps.is_finite()
    {
        return [0.0, ABILITY_CHECKOUT_EJECT_Y_MPS, 0.0];
    }
    let diff = sub(target_pos_m, origin_m);
    let out = normalize_or([diff[0], 0.0, diff[2]], [0.0, 0.0, 1.0]);
    let safe_y = eject_y_mps.clamp(4.0, ABILITY_MAX_PROP_IMPULSE_MPS);
    let safe_out = eject_out_mps.clamp(0.0, ABILITY_MAX_PROP_IMPULSE_MPS);
    clamp_vec3_len(
        [out[0] * safe_out, safe_y, out[2] * safe_out],
        ABILITY_MAX_PROP_IMPULSE_MPS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tuning::FIXED_PHYSICS_DT_SECS;
    use crate::player::gear::abilities::{AbilityEffectKind, AbilityRuntimeState};
    use crate::player::gear::catalog::GearKind;
    use std::f32::consts::PI;

    #[test]
    fn ferretzilla_scale_eases_smoothly_and_handles_invalid_inputs() {
        // Expired / zero / NaN returns 1.0 cleanly.
        assert!((compute_ferretzilla_scale(0.0, 6.5) - 1.0).abs() < 1e-6);
        assert!((compute_ferretzilla_scale(-1.0, 6.5) - 1.0).abs() < 1e-6);
        assert!((compute_ferretzilla_scale(f32::NAN, 6.5) - 1.0).abs() < 1e-6);
        assert!((compute_ferretzilla_scale(3.0, 0.0) - 1.0).abs() < 1e-6);

        // Start of ease-in (`remaining == total`) starts at 1.0, rises mid-ramp, plateaus at 3.2,
        // and symmetrically shrinks back to 1.0 near expiry.
        let s_start = compute_ferretzilla_scale(6.5, 6.5);
        let s_mid_in = compute_ferretzilla_scale(6.5 - ABILITY_FERRETZILLA_EASE_SECS * 0.5, 6.5);
        let s_plateau = compute_ferretzilla_scale(3.25, 6.5);
        let s_mid_out = compute_ferretzilla_scale(ABILITY_FERRETZILLA_EASE_SECS * 0.5, 6.5);
        assert!((s_start - 1.0).abs() < 1e-5);
        assert!(s_mid_in > 1.5 && s_mid_in < ABILITY_FERRETZILLA_MAX_SCALE);
        assert!((s_plateau - ABILITY_FERRETZILLA_MAX_SCALE).abs() < 1e-5);
        assert!((s_mid_in - s_mid_out).abs() < 1e-4);
    }

    #[test]
    fn portal_exit_transform_conserves_speed_clears_hoop_and_clamps() {
        let (pos, vel) =
            compute_portal_exit_transform([10.0, 1.0, 20.0], [0.0, 0.0, 1.0], [0.0, -22.0, 0.0]);
        assert!((pos[2] - (20.0 + ABILITY_PORTAL_EXIT_OFFSET_M)).abs() < 1e-4);
        assert!(pos[1] > 1.0);
        assert!(vel[2] >= 20.0, "falling speed must redirect out of exit normal");
        assert!(len_sq(vel).sqrt() <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-4);

        // Stationary entry still gets minimum pop speed, and NaN inputs stay safe.
        let (_, gentle_vel) =
            compute_portal_exit_transform([0.0; 3], [1.0, 0.0, 0.0], [0.0; 3]);
        assert!(gentle_vel[0] >= ABILITY_PORTAL_MIN_EXIT_SPEED_MPS - 0.5);
        let (nan_pos, nan_vel) = compute_portal_exit_transform(
            [f32::NAN, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [f32::INFINITY, 0.0, 0.0],
        );
        assert!(is_finite_vec3(nan_pos) && is_finite_vec3(nan_vel));
        assert!(len_sq(nan_vel).sqrt() <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-4);
    }

    #[test]
    fn katamari_radius_and_orbit_offsets_grow_and_sit_on_sphere_surface() {
        assert!((compute_katamari_radius(0) - ABILITY_KATAMARI_BASE_RADIUS_M).abs() < 1e-5);
        assert!(compute_katamari_radius(5) > compute_katamari_radius(0));
        assert!(compute_katamari_radius(999) <= ABILITY_KATAMARI_MAX_RADIUS_M + 1e-5);

        let r = compute_katamari_radius(6);
        let mut pts = Vec::new();
        for idx in 0..ABILITY_KATAMARI_MAX_STUCK {
            let off = compute_katamari_orbit_offset(r, idx, 1.35);
            assert!(is_finite_vec3(off));
            let mag = len_sq(off).sqrt();
            assert!((mag - r).abs() < 1e-3, "orbit offset must sit on sphere surface");
            pts.push(off);
        }
        // Distinct slots must not collapse onto each other.
        for i in 0..pts.len() {
            for j in (i + 1)..pts.len() {
                assert!(len_sq(sub(pts[i], pts[j])).sqrt() > 0.25);
            }
        }
        assert!(is_finite_vec3(compute_katamari_orbit_offset(f32::NAN, 0, f32::NAN)));
    }

    #[test]
    fn roomba_ricochet_yaw_reflects_walls_and_pivots_on_open_bumps() {
        // Heading +Z (`yaw = 0`), hitting wall whose normal points -Z -> reflects to ~±PI.
        let refl_yaw = compute_roomba_ricochet_yaw(0.0, [0.0, -1.0], 0);
        assert!(refl_yaw.is_finite() && refl_yaw > -PI && refl_yaw <= PI);
        assert!(refl_yaw.cos() < -0.7, "must bounce back away from wall");

        // Open-ground bump pivots near 110 deg and varies deterministically across bounces.
        let p0 = compute_roomba_ricochet_yaw(0.0, [0.0, 0.0], 0);
        let p1 = compute_roomba_ricochet_yaw(0.0, [0.0, 0.0], 1);
        assert!((p0 - p1).abs() > 0.05);
        assert!(compute_roomba_ricochet_yaw(f32::NAN, [f32::NAN, 0.0], 2).is_finite());
    }

    #[test]
    fn scatter_spawn_and_placement_helpers_are_finite_distinct_and_clamped() {
        let bricks = compute_brick_scatter_offsets([5.0, 1.0, 5.0], [0.0, 0.0, 1.0]);
        assert_eq!(bricks.len(), ABILITY_BRICK_DROP_COUNT);
        for (i, b) in bricks.iter().enumerate() {
            assert!(is_finite_vec3(*b));
            assert!(b[2] > 5.0, "bricks scatter ahead along +Z");
            for (j, other) in bricks.iter().enumerate() {
                if i != j {
                    assert!(len_sq(sub(*b, *other)).sqrt() > 0.3);
                }
            }
        }

        let bubbles = compute_bubble_spawn_velocities([0.0, 0.0, 1.0]);
        assert_eq!(bubbles.len(), ABILITY_BUBBLE_COUNT);
        // Right-handed Y-up (`fwd = +Z`, `right = -X`): index 0 fans left (+X), 1 straight, 2 right (-X).
        assert!(bubbles[0][0] > 0.0 && bubbles[1][0].abs() < 1e-4 && bubbles[2][0] < 0.0);
        assert!((bubbles[0][0] + bubbles[2][0]).abs() < 1e-4);
        for v in &bubbles {
            assert!(v[1] > 0.0 && v[2] > 0.0);
            assert!(len_sq(*v).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);
        }

        let slot0 = compute_psi_crane_hold_slot([0.0; 3], [0.0, 0.0, 1.0], 0, 4, 0.5);
        let slot1 = compute_psi_crane_hold_slot([0.0; 3], [0.0, 0.0, 1.0], 1, 4, 0.5);
        assert!(slot0[1] > 2.5 && slot0[2] > 3.5);
        assert!(len_sq(sub(slot0, slot1)).sqrt() > 1.0);

        let (wall_pos, wall_yaw) = compute_mime_wall_transform([0.0; 3], [1.0, 0.0, 0.0]);
        assert!((wall_pos[0] - ABILITY_MIME_WALL_PLACE_DIST_M).abs() < 1e-4);
        assert!((wall_yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-4);

        let (pillar_pos, _) = compute_tectonic_pillar_transform([0.0; 3], [0.0, 0.0, 1.0]);
        assert!((pillar_pos[2] - ABILITY_TECTONIC_PLACE_DIST_M).abs() < 1e-4);

        let (sky, ground) = compute_vending_drop_positions([0.0; 3], [0.0, 0.0, 1.0]);
        assert!((sky[1] - (ground[1] + ABILITY_VENDING_DROP_HEIGHT_M)).abs() < 1e-4);

        let ej = compute_checkout_eject_vel([0.0; 3], [3.0, 0.0, 4.0], 22.0, 9.5);
        assert!(ej[1] > 15.0 && len_sq(ej).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);
    }

    #[test]
    fn pack2_runtime_states_retriggers_portals_and_speed_mults_work_end_to_end() {
        let dt = FIXED_PHYSICS_DT_SECS;

        // 1. PsiCraneVisor re-trigger slams early without double-firing on step(); natural expiry fires once.
        let mut rt = AbilityRuntimeState::new();
        let hoist = rt
            .try_trigger(GearKind::PsiCraneVisor, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("psi crane hoist");
        assert!(matches!(hoist.effect, AbilityEffectKind::TelekineticLiftSlam { .. }));
        assert!(rt.can_toggle_early(GearKind::PsiCraneVisor));
        let early_slam = rt
            .try_trigger(GearKind::PsiCraneVisor, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("psi crane early slam");
        assert!(matches!(early_slam.effect, AbilityEffectKind::PsiCraneSlamEarly { .. }));
        assert_eq!(early_slam.chaos_points, 0);
        let after_early = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(!after_early.psi_crane_active);
        assert!(!after_early.psi_crane_just_slammed);

        let mut rt_nat = AbilityRuntimeState::new();
        rt_nat.try_trigger(GearKind::PsiCraneVisor, [0.0; 3], [0.0, 0.0, 1.0]);
        let mut slams = 0_usize;
        for _ in 0..230 {
            if rt_nat
                .step(dt, [0.0; 3], [0.0, 0.0, 1.0], true)
                .psi_crane_just_slammed
            {
                slams += 1;
            }
        }
        assert_eq!(slams, 1);

        // 2. MjolnirHammer sets mjolnir_out on hurl, allows immediate recall on [V], and respects set_mjolnir_out.
        let mut rt = AbilityRuntimeState::new();
        let hurl = rt
            .try_trigger(GearKind::MjolnirHammer, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("mjolnir hurl");
        assert!(matches!(hurl.effect, AbilityEffectKind::UnworthyPinHurl { .. }));
        assert!(rt.mjolnir_out);
        assert!(rt.can_toggle_early(GearKind::MjolnirHammer));
        let recall = rt
            .try_trigger(GearKind::MjolnirHammer, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("mjolnir recall");
        assert!(matches!(recall.effect, AbilityEffectKind::MjolnirRecall { .. }));
        assert!(!rt.mjolnir_out);
        assert!(rt.try_trigger(GearKind::MjolnirHammer, [0.0; 3], [0.0, 0.0, 1.0]).is_none());
        rt.set_mjolnir_out(true);
        assert!(rt.mjolnir_out);

        // 3. WormholeWand alternates Orange (false) -> Teal (true) -> Orange (false).
        let mut rt = AbilityRuntimeState::new();
        let p1 = rt
            .try_trigger(GearKind::WormholeWand, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("orange portal");
        assert!(matches!(p1.effect, AbilityEffectKind::DualLinkWormhole { is_teal: false, .. }));
        for _ in 0..80 {
            rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        }
        let p2 = rt
            .try_trigger(GearKind::WormholeWand, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("teal portal");
        assert!(matches!(p2.effect, AbilityEffectKind::DualLinkWormhole { is_teal: true, .. }));

        // 4. Speed multipliers for Ferretzilla (1.22x), Roomba (1.65x), Hamster (1.75x), MachBlur (2.20x).
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::FerretzillaHood, [0.0; 3], [0.0, 0.0, 1.0]);
        let out_z = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(out_z.ferretzilla_active);
        assert!((out_z.active_speed_mult - ABILITY_FERRETZILLA_SPEED_MULT).abs() < 1e-4);

        rt.try_trigger(GearKind::RoombaPaws, [0.0; 3], [0.0, 0.0, 1.0]);
        let out_r = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(out_r.roomba_active);
        assert!((out_r.active_speed_mult - ABILITY_ROOMBA_SPEED_MULT).abs() < 1e-4);

        rt.try_trigger(GearKind::HoloHamsterPack, [0.0; 3], [0.0, 0.0, 1.0]);
        let out_h = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(out_h.hamster_ball_active);
        assert!((out_h.active_speed_mult - ABILITY_HAMSTER_SPEED_MULT).abs() < 1e-4);

        rt.try_trigger(GearKind::MachSneakers, [0.0; 3], [0.0, 0.0, 1.0]);
        let out_m = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(out_m.mach_blur_active);
        assert!((out_m.active_speed_mult - ABILITY_MACH_SPEED_MULT).abs() < 1e-4);

        // 5. Katamari fires finale fling exactly once; Cryo, RedDot, and CheckoutScanner report active flags.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::KatamariCone, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::CryoBreathMask, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::RedDotSpecs, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::CheckoutScanner, [0.0; 3], [0.0, 0.0, 1.0]);
        let first = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(first.katamari_active);
        assert!(first.cryo_beam_active);
        assert!(first.red_dot_active);
        assert!(first.checkout_scan_active);

        let mut katamari_flings = 0_usize;
        for _ in 0..320 {
            if rt
                .step(dt, [0.0; 3], [0.0, 0.0, 1.0], true)
                .katamari_just_ended_fling
            {
                katamari_flings += 1;
            }
        }
        assert_eq!(katamari_flings, 1);
    }
}
