//! Zero-allocation damped 2nd-order spring physics, terrain slope alignment, wet fur helical
//! shake-off, idle personality micro-behaviors, blinking, ear twitches, and eye-leads-head gaze.
//!
//! Pure-Rust (Godot-free). All springs sub-step safely for numerical stability and reject NaN/Inf.

use crate::player::ferret::animation::{
    FerretAnimInput, FerretMountKind, MAX_SLOPE_ALIGN_RAD, MAX_TURN_LEAN_RAD, SHAKE_DURATION_SECS,
    finite_or,
};
use crate::player::ferret::skeleton::{FerretBone, FerretPose, Quat};
use std::f32::consts::{PI, TAU};

const SPRING_MAX_SUBSTEP_SECS: f32 = 1.0 / 120.0;
const SHAKE_FREQ_RAD_S: f32 = TAU * 9.5;
const SHAKE_MAX_ROLL_RAD: f32 = 0.62;
const TAIL_BONES: [FerretBone; 4] = [
    FerretBone::Tail0,
    FerretBone::Tail1,
    FerretBone::Tail2,
    FerretBone::Tail3,
];

/// Critically/under-damped scalar 2nd-order spring with bounded sub-stepping and NaN guard.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Spring2 {
    pub value: f32,
    pub vel: f32,
}

impl Spring2 {
    /// Advance spring toward `target` using semi-implicit Euler sub-steps, clamped to `[min, max]`.
    pub fn step(
        &mut self,
        target: f32,
        stiffness: f32,
        damping: f32,
        dt: f32,
        min: f32,
        max: f32,
    ) -> f32 {
        if !self.value.is_finite() || !self.vel.is_finite() {
            self.value = 0.0;
            self.vel = 0.0;
        }
        let safe_dt = finite_or(dt, 0.0).clamp(0.0, 0.05);
        if safe_dt <= 0.0 {
            return self.value.clamp(min, max);
        }
        let safe_target = finite_or(target, 0.0).clamp(min, max);
        let k = finite_or(stiffness, 80.0).max(0.0);
        let c = finite_or(damping, 12.0).max(0.0);

        let steps = (safe_dt / SPRING_MAX_SUBSTEP_SECS).ceil().max(1.0) as usize;
        let h = safe_dt / steps as f32;
        for _ in 0..steps {
            let acc = -k * (self.value - safe_target) - c * self.vel;
            self.vel += acc * h;
            self.value += self.vel * h;
            if self.value < min {
                self.value = min;
                if self.vel < 0.0 {
                    self.vel = 0.0;
                }
            } else if self.value > max {
                self.value = max;
                if self.vel > 0.0 {
                    self.vel = 0.0;
                }
            }
        }
        if !self.value.is_finite() || !self.vel.is_finite() {
            self.value = 0.0;
            self.vel = 0.0;
        }
        self.value
    }

    pub fn add_impulse(&mut self, delta_vel: f32, max_abs_vel: f32) {
        let dv = finite_or(delta_vel, 0.0);
        let cap = max_abs_vel.abs().max(0.1);
        self.vel = finite_or(self.vel + dv, 0.0).clamp(-cap, cap);
    }
}

/// Instantaneous idle micro-behavior overlay before the 7.5 s `SleepySploot`.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct IdleMicroSample {
    pub pelvis_shift_x_m: f32,
    pub head_pitch_rad: f32,
    pub head_yaw_rad: f32,
    pub head_roll_rad: f32,
    pub ear_perk_rad: f32,
    pub tail_swish_rad: f32,
    pub whisker_perk_rad: f32,
    pub brow_lift_add: f32,
    pub eye_lead_yaw_rad: f32,
}

/// Compute subtle alive idle micro-behaviors from `idle_secs` (`0.0..7.5 s`).
pub(super) fn sample_idle_micro_behaviors(idle_secs: f32, side_sign: f32) -> IdleMicroSample {
    let mut m = IdleMicroSample::default();
    let s = side_sign;

    // 1. Curious double nose-sniff with whisker perk (1.0..2.3 s).
    if (1.0..2.3).contains(&idle_secs) {
        let u = (idle_secs - 1.0) / 1.3;
        let env = (u * PI).sin();
        let sniff = ((u * TAU * 2.0).sin().max(0.0)).powf(0.8) * env;
        m.head_pitch_rad -= sniff * 0.14;
        m.whisker_perk_rad += sniff * 0.14;
        m.ear_perk_rad += env * 0.08;
        m.brow_lift_add += env * 0.10;
    }
    // 2. Inquisitive head-cock & IK lateral weight shift (2.5..4.1 s).
    else if (2.5..4.1).contains(&idle_secs) {
        let u = (idle_secs - 2.5) / 1.6;
        let env = (u * PI).sin();
        m.pelvis_shift_x_m = s * 0.022 * env;
        m.head_roll_rad = s * 0.28 * env;
        m.head_yaw_rad = s * 0.18 * env;
        m.ear_perk_rad = env * 0.10;
        m.brow_lift_add = env * 0.14;
    }
    // 3. Eye-leads-head saccade (4.3..5.7 s): eyes jump ahead before head tracks!
    else if (4.3..5.7).contains(&idle_secs) {
        let u = (idle_secs - 4.3) / 1.4;
        let eye_u = (u * 1.35).clamp(0.0, 1.0);
        let head_u = ((u - 0.16) * 1.35).clamp(0.0, 1.0);
        let eye_env = (eye_u * PI).sin();
        let head_env = (head_u * PI).sin();
        m.eye_lead_yaw_rad = -s * 0.24 * eye_env;
        m.head_yaw_rad = -s * 0.26 * head_env;
        m.head_pitch_rad = -0.06 * head_env;
    }
    // 4. Quick happy tail-swish before settling into sleepy sploot (5.8..7.0 s).
    else if (5.8..7.0).contains(&idle_secs) {
        let u = (idle_secs - 5.8) / 1.2;
        let env = (u * PI).sin();
        m.tail_swish_rad = (u * TAU * 3.0).sin() * 0.34 * env;
        m.ear_perk_rad = env * 0.09;
        m.brow_lift_add = env * 0.12;
    }
    m
}

/// Stateful secondary-motion springs, slope filter, shake-off controller, blink, and gaze.
#[derive(Debug, Clone)]
pub(super) struct SecondaryMotionState {
    pub turn_curve: f32,
    pub slope_pitch_rad: f32,
    pub slope_roll_rad: f32,
    pub tail_pitch_springs: [Spring2; 4],
    pub tail_yaw_springs: [Spring2; 4],
    pub ear_pitch_spring: Spring2,
    pub ear_roll_spring: Spring2,
    pub squash_spring: Spring2,
    pub shake_timer: f32,
    pub pending_shake: bool,
    pub shake_phase: f32,
    prev_vert_vel: f32,
    blink_cooldown: f32,
    blink_progress: f32,
    ear_twitch_cooldown: f32,
    ear_twitch_progress: f32,
    ear_twitch_left: bool,
    gaze_timer: f32,
    gaze_target: [f32; 2],
    pub gaze_current: [f32; 2],
    pub idle_side_sign: f32,
    rng_state: u32,
}

impl SecondaryMotionState {
    pub fn new() -> Self {
        Self {
            turn_curve: 0.0,
            slope_pitch_rad: 0.0,
            slope_roll_rad: 0.0,
            tail_pitch_springs: [Spring2::default(); 4],
            tail_yaw_springs: [Spring2::default(); 4],
            ear_pitch_spring: Spring2::default(),
            ear_roll_spring: Spring2::default(),
            squash_spring: Spring2::default(),
            shake_timer: 0.0,
            pending_shake: false,
            shake_phase: 0.0,
            prev_vert_vel: 0.0,
            blink_cooldown: 2.4,
            blink_progress: 0.0,
            ear_twitch_cooldown: 1.8,
            ear_twitch_progress: 0.0,
            ear_twitch_left: true,
            gaze_timer: 1.4,
            gaze_target: [0.0, 0.0],
            gaze_current: [0.0, 0.0],
            idle_side_sign: 1.0,
            rng_state: 0xF322_E711,
        }
    }

    fn next_rand01(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng_state >> 8) as f32) / ((1_u32 << 24) as f32)
    }

    /// Instantaneous wet-fur shake intensity in `[0.0, 1.0]`.
    pub fn shake_amp(&self) -> f32 {
        if self.shake_timer <= 0.0 {
            return 0.0;
        }
        let progress = (1.0 - self.shake_timer / SHAKE_DURATION_SECS).clamp(0.0, 1.0);
        // Quick ramp-in (0..0.10), strong plateau (0.10..0.62), smooth tail decay (0.62..1.0).
        if progress < 0.10 {
            (progress / 0.10).clamp(0.0, 1.0)
        } else if progress < 0.62 {
            1.0
        } else {
            ((1.0 - progress) / 0.38).clamp(0.0, 1.0)
        }
    }

    /// Update wet-fur shake-off lifecycle (immediate cancellation on jump, attack, sprint, etc.).
    pub fn step_shake(&mut self, dt: f32, input: FerretAnimInput) {
        let cancel = !input.on_floor
            || input.in_water
            || input.is_mounted
            || input.is_sprinting
            || input.is_grabbing
            || input.is_crouching
            || input.is_sliding
            || input.attack_timer_secs > 0.0
            || input.dook_timer_secs > 0.0;

        if input.in_water || input.is_mounted || input.is_sprinting || input.attack_timer_secs > 0.0 || input.dook_timer_secs > 0.0 {
            self.pending_shake = false;
        }

        if input.just_exited_water {
            if !cancel {
                self.shake_timer = SHAKE_DURATION_SECS;
                self.shake_phase = 0.0;
                self.pending_shake = false;
            } else if !input.on_floor && !input.in_water && !input.is_mounted && !input.is_sprinting {
                // Breached into air: wait until paws touch dry ground to shake off!
                self.pending_shake = true;
            }
        } else if self.pending_shake && !cancel {
            self.shake_timer = SHAKE_DURATION_SECS;
            self.shake_phase = 0.0;
            self.pending_shake = false;
        }

        if cancel {
            self.shake_timer = 0.0;
            return;
        }

        if self.shake_timer > 0.0 {
            self.shake_timer = (self.shake_timer - dt).max(0.0);
            self.shake_phase = (self.shake_phase + dt * SHAKE_FREQ_RAD_S) % (TAU * 16.0);
        }
    }

    /// Step all 2nd-order springs, slope alignment, blinking, ear twitches, and eye gaze.
    pub fn step_all(
        &mut self,
        dt: f32,
        input: FerretAnimInput,
        is_calm_idle: bool,
        prev_calm_idle: bool,
    ) -> (f32, f32, f32) {
        if is_calm_idle && !prev_calm_idle {
            self.idle_side_sign = if self.next_rand01() >= 0.5 { 1.0 } else { -1.0 };
        }

        // Smooth terrain slope alignment (clamped ±0.42 rad; zeroed airborne/swimming/mounted).
        let (target_slope_pitch, target_slope_roll) =
            if input.on_floor && !input.in_water && !input.is_mounted {
                (
                    finite_or(input.slope_pitch_rad, 0.0)
                        .clamp(-MAX_SLOPE_ALIGN_RAD, MAX_SLOPE_ALIGN_RAD),
                    finite_or(input.slope_roll_rad, 0.0)
                        .clamp(-MAX_SLOPE_ALIGN_RAD, MAX_SLOPE_ALIGN_RAD),
                )
            } else {
                (0.0, 0.0)
            };
        let slope_rate = 1.0 - (-9.0 * dt).exp();
        self.slope_pitch_rad += (target_slope_pitch - self.slope_pitch_rad) * slope_rate;
        self.slope_roll_rad += (target_slope_roll - self.slope_roll_rad) * slope_rate;

        // Turn curvature filter.
        let safe_turn = finite_or(input.turn_rate_rad_s, 0.0);
        let target_turn = (safe_turn * 0.14).clamp(-MAX_TURN_LEAN_RAD, MAX_TURN_LEAN_RAD);
        self.turn_curve += (target_turn - self.turn_curve) * (1.0 - (-10.0 * dt).exp());

        // Landing squash + jump stretch spring (`> 0` squash, `< 0` stretch).
        let landed = finite_or(input.just_landed_speed_mps, 0.0);
        if landed > 2.2 {
            self.squash_spring.add_impulse((landed * 0.15).min(2.6), 4.5);
            self.ear_pitch_spring.add_impulse((landed * 0.35).min(5.0), 8.0);
            for (i, sp) in self.tail_pitch_springs.iter_mut().enumerate() {
                sp.add_impulse((landed * (0.10 + i as f32 * 0.05)).min(2.8), 6.0);
            }
        }
        let vy = finite_or(input.vert_vel_mps, 0.0);
        let dvy = vy - self.prev_vert_vel;
        self.prev_vert_vel = vy;

        let stretch_target = if !input.on_floor && !input.in_water && !input.is_mounted {
            -(vy.abs() / 12.0).clamp(0.0, 0.14)
        } else {
            0.0
        };
        self.squash_spring
            .step(stretch_target, 150.0, 17.0, dt, -0.18, 0.28);

        // Ear bounce springs driven by vertical acceleration & shake-off!
        let speed = finite_or(input.horiz_speed_mps, 0.0).max(0.0);
        let ear_target_pitch = (-vy * 0.028 - speed * 0.012).clamp(-0.32, 0.24);
        self.ear_pitch_spring.add_impulse((-dvy * 0.14).clamp(-3.5, 3.5), 8.0);
        self.ear_pitch_spring
            .step(ear_target_pitch, 165.0, 13.0, dt, -0.45, 0.45);
        let ear_roll_target = (self.turn_curve * 0.35).clamp(-0.28, 0.28);
        self.ear_roll_spring
            .step(ear_roll_target, 145.0, 12.0, dt, -0.45, 0.45);

        // 4-segment chained damped 2nd-order tail pitch + yaw springs.
        let mut prev_yaw = -self.turn_curve * 0.82;
        let mut prev_pitch = (-vy * 0.032 - (speed / 22.0).clamp(0.0, 1.0) * 0.08).clamp(-0.35, 0.35);
        for i in 0..4 {
            let stiffness = (118.0 - i as f32 * 16.0).max(52.0);
            let damping = (13.5 - i as f32 * 1.4).max(7.0);
            prev_yaw = self.tail_yaw_springs[i].step(prev_yaw, stiffness, damping, dt, -0.65, 0.65);
            prev_pitch =
                self.tail_pitch_springs[i].step(prev_pitch, stiffness, damping, dt, -0.55, 0.55);
        }

        let blink_val = self.step_blink(dt);
        let (ear_twitch_l, ear_twitch_r) = self.step_ear_twitch(dt);
        self.step_gaze(dt, safe_turn, is_calm_idle);
        (blink_val, ear_twitch_l, ear_twitch_r)
    }

    fn step_blink(&mut self, dt: f32) -> f32 {
        if self.blink_progress > 0.0 {
            self.blink_progress += dt / 0.14;
            if self.blink_progress >= 1.0 {
                self.blink_progress = 0.0;
                self.blink_cooldown = if self.next_rand01() < 0.18 {
                    0.18
                } else {
                    2.6 + self.next_rand01() * 2.8
                };
                return 0.0;
            }
            return (self.blink_progress * PI).sin();
        }
        self.blink_cooldown -= dt;
        if self.blink_cooldown <= 0.0 {
            self.blink_progress = 0.001;
        }
        0.0
    }

    fn step_ear_twitch(&mut self, dt: f32) -> (f32, f32) {
        if self.ear_twitch_progress > 0.0 {
            self.ear_twitch_progress += dt / 0.18;
            if self.ear_twitch_progress >= 1.0 {
                self.ear_twitch_progress = 0.0;
                self.ear_twitch_cooldown = 2.0 + self.next_rand01() * 3.5;
                return (0.0, 0.0);
            }
            let flick = (self.ear_twitch_progress * TAU).sin() * 0.24;
            return if self.ear_twitch_left {
                (flick, 0.0)
            } else {
                (0.0, flick)
            };
        }
        self.ear_twitch_cooldown -= dt;
        if self.ear_twitch_cooldown <= 0.0 {
            self.ear_twitch_progress = 0.001;
            self.ear_twitch_left = self.next_rand01() > 0.5;
        }
        (0.0, 0.0)
    }

    fn step_gaze(&mut self, dt: f32, turn_rate: f32, is_idle: bool) {
        if !is_idle {
            self.gaze_target = [(turn_rate * 0.08).clamp(-0.22, 0.22), 0.03];
        } else {
            self.gaze_timer -= dt;
            if self.gaze_timer <= 0.0 {
                self.gaze_timer = 1.2 + self.next_rand01() * 2.2;
                self.gaze_target = [
                    (self.next_rand01() - 0.5) * 0.34,
                    (self.next_rand01() - 0.42) * 0.18,
                ];
            }
        }
        let rate = 1.0 - (-10.5 * dt).exp();
        self.gaze_current[0] += (self.gaze_target[0] - self.gaze_current[0]) * rate;
        self.gaze_current[1] += (self.gaze_target[1] - self.gaze_current[1]) * rate;
    }

    /// Apply phase-lagged nose-to-tail helical wet-fur shake-off overlay onto a grounded pose.
    pub fn apply_wet_shake_overlay(&self, pose: &mut FerretPose) {
        let amp = self.shake_amp();
        if amp <= 0.005 {
            return;
        }
        let ph = self.shake_phase;
        // Phase lag travels cleanly nose -> neck -> chest -> mid -> pelvis -> tail tip!
        let chain: [(FerretBone, f32, f32); 9] = [
            (FerretBone::Head, 0.0, 1.00),
            (FerretBone::Neck, 0.45, 0.88),
            (FerretBone::Chest, 0.90, 0.78),
            (FerretBone::SpineMid, 1.35, 0.65),
            (FerretBone::Pelvis, 1.80, 0.42),
            (FerretBone::Tail0, 2.25, 0.68),
            (FerretBone::Tail1, 2.75, 0.82),
            (FerretBone::Tail2, 3.25, 0.96),
            (FerretBone::Tail3, 3.75, 1.10),
        ];
        for (bone, lag, weight) in chain {
            let roll = (ph - lag).sin() * SHAKE_MAX_ROLL_RAD * amp * weight;
            let pitch = (ph - lag).cos() * 0.06 * amp * weight;
            let q = Quat::from_euler_yxz([pitch, 0.0, roll]);
            pose.rot[bone.idx()] = pose.rot[bone.idx()].mul(q).normalized();
        }
        // Subtle lateral torso shake keeping paws planted visually sturdy.
        pose.delta_pos_m[FerretBone::Pelvis.idx()][0] += (ph - 1.35).sin() * 0.018 * amp;
        // Floppy whipped ears during shake-off.
        let ear_whip = (ph - 0.15).sin() * 0.55 * amp;
        pose.rot[FerretBone::EarL.idx()] = pose.rot[FerretBone::EarL.idx()]
            .mul(Quat::from_euler_yxz([0.08 * amp, 0.0, ear_whip]))
            .normalized();
        pose.rot[FerretBone::EarR.idx()] = pose.rot[FerretBone::EarR.idx()]
            .mul(Quat::from_euler_yxz([0.08 * amp, 0.0, ear_whip]))
            .normalized();
        // Squinted happy grimace while slinging droplets!
        pose.face.upper_lid_close = pose.face.upper_lid_close.max(0.78 * amp);
        pose.face.lower_lid_raise = pose.face.lower_lid_raise.max(0.68 * amp);
        pose.face.brow_furrow = pose.face.brow_furrow.max(0.38 * amp);
        pose.face.whisker_twitch_rad = (ph * 1.2).sin() * 0.14 * amp;
    }

    /// Layer terrain slope tilt, squash-and-stretch, turn banking, chained tail springs,
    /// ear bounce/twitch, wet shake-off, blinking, and jaw/tongue bones onto `pose`.
    pub fn apply_to_pose(
        &self,
        pose: &mut FerretPose,
        blink_val: f32,
        ear_twitch_l: f32,
        ear_twitch_r: f32,
        input: FerretAnimInput,
    ) {
        let is_trick_mount =
            input.is_mounted && input.mount.kind != FerretMountKind::GenericSeated;

        // 1. Terrain slope pitch/roll alignment on pelvis (rotates whole rig flush with hillside).
        if !is_trick_mount
            && !input.in_water
            && input.on_floor
            && (self.slope_pitch_rad.abs() > 0.002 || self.slope_roll_rad.abs() > 0.002)
        {
            let q_slope =
                Quat::from_euler_yxz([self.slope_pitch_rad, 0.0, self.slope_roll_rad]);
            pose.rot[FerretBone::Pelvis.idx()] =
                q_slope.mul(pose.rot[FerretBone::Pelvis.idx()]).normalized();
        }

        // 2. Jump stretch + landing squash-and-rebound spring (skip on trick mounts for IK lock).
        if !is_trick_mount && self.squash_spring.value.abs() > 0.002 {
            let sq = self.squash_spring.value;
            if input.on_floor && sq > 0.0 {
                pose.delta_pos_m[FerretBone::Pelvis.idx()][1] -= sq * 0.18;
            }
            let sy = (1.0 - sq * 0.42).clamp(0.76, 1.16);
            let sx = (1.0 + sq * 0.24).clamp(0.90, 1.18);
            let sz = (1.0 - sq * 0.16).clamp(0.88, 1.16);
            pose.scale[FerretBone::Pelvis.idx()] = [sx, sy, sz];
        }

        // 3. Smooth turn curvature along spine, neck, head.
        if !is_trick_mount && self.turn_curve.abs() > 0.002 {
            let tc = self.turn_curve;
            let q_mid = Quat::from_euler_yxz([0.0, tc * 0.35, -tc * 0.22]);
            let q_chest = Quat::from_euler_yxz([0.0, tc * 0.40, -tc * 0.26]);
            let q_neck = Quat::from_euler_yxz([0.0, tc * 0.32, -tc * 0.14]);
            let q_head = Quat::from_euler_yxz([0.0, tc * 0.30, 0.0]);
            pose.rot[FerretBone::SpineMid.idx()] =
                pose.rot[FerretBone::SpineMid.idx()].mul(q_mid).normalized();
            pose.rot[FerretBone::Chest.idx()] =
                pose.rot[FerretBone::Chest.idx()].mul(q_chest).normalized();
            pose.rot[FerretBone::Neck.idx()] =
                pose.rot[FerretBone::Neck.idx()].mul(q_neck).normalized();
            pose.rot[FerretBone::Head.idx()] =
                pose.rot[FerretBone::Head.idx()].mul(q_head).normalized();
        }

        // 4. 4-segment damped 2nd-order tail pitch + yaw springs.
        for (i, &tb) in TAIL_BONES.iter().enumerate() {
            let tp = self.tail_pitch_springs[i].value * 0.45;
            let ty = self.tail_yaw_springs[i].value * 0.42;
            if tp.abs() > 1e-4 || ty.abs() > 1e-4 {
                let q_lag = Quat::from_euler_yxz([tp, ty, 0.0]);
                pose.rot[tb.idx()] = pose.rot[tb.idx()].mul(q_lag).normalized();
            }
        }

        // 5. Ear bounce springs + playful twitch.
        let ep = self.ear_pitch_spring.value * 0.55;
        let er = self.ear_roll_spring.value * 0.45;
        if ep.abs() > 1e-4 || er.abs() > 1e-4 || ear_twitch_l.abs() > 1e-4 {
            let ql = Quat::from_euler_yxz([ep, 0.0, er + ear_twitch_l]);
            pose.rot[FerretBone::EarL.idx()] =
                pose.rot[FerretBone::EarL.idx()].mul(ql).normalized();
        }
        if ep.abs() > 1e-4 || er.abs() > 1e-4 || ear_twitch_r.abs() > 1e-4 {
            let qr = Quat::from_euler_yxz([ep, 0.0, er - ear_twitch_r]);
            pose.rot[FerretBone::EarR.idx()] =
                pose.rot[FerretBone::EarR.idx()].mul(qr).normalized();
        }

        // 6. Wet-fur helical shake-off overlay (only when active).
        self.apply_wet_shake_overlay(pose);

        // 7. Blinking overrides upper lid gently (skip while tightly squinted biting).
        if !input.is_grabbing && blink_val > 0.01 {
            pose.face.upper_lid_close = pose.face.upper_lid_close.max(blink_val);
        }
    }
}
