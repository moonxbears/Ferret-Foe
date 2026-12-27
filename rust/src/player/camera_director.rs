//! Pure-Rust cinematography camera director state machine (Godot-free).
//!
//! Manages priority-ordered camera beats (Modes `0..=5`) with smooth cubic Hermite
//! cross-fades, player-friendly skip/hit-release rules, zero-UI-text Mode 4 reveals,
//! Mode 5 bullet-time scale management, and zero-frame bypass for automated/headless runs.
//! All positions are plain `[f32; 3]` meters, angles are radians (except `_DEG` FOV),
//! and steady-state ticking performs zero heap allocations.

use crate::game::story::events::CameraBeatKind;
use crate::physics::tuning::wrap_angle_rad;

const COMPLETED_RING_CAP: usize = 8;

/// Mode 1: soft look-at bias (`<= 22%` toward POI so `>= 78%` player control remains).
pub const SOFT_LOOK_MAX_BIAS_FRACTION: f32 = 0.22;
/// Mode 1: maximum gentle FOV punch in degrees (`0..+2°`).
pub const SOFT_LOOK_FOV_PUNCH_DEG: f32 = 2.0;
/// Mode 1: exponential damping rate (`5.0 /s`).
pub const SOFT_LOOK_DAMP_PER_SEC: f32 = 5.0;
/// Mode 1: normalized look input magnitude above which bias cancels immediately.
pub const SOFT_LOOK_FLICK_CANCEL_NORM: f32 = 0.35;

/// Mode 2: biome bloom postcard duration (`2.8 s`, within `2.6–3.4 s`).
pub const BIOME_BLOOM_DURATION_SECS: f32 = 2.8;
/// Mode 2: cubic ease-out duration entering the postcard.
pub const BIOME_BLOOM_EASE_OUT_SECS: f32 = 0.55;
/// Mode 2: cubic ease-back duration returning to gameplay.
pub const BIOME_BLOOM_EASE_BACK_SECS: f32 = 0.65;
/// Mode 2: postcard camera FOV in degrees.
pub const BIOME_BLOOM_FOV_DEG: f32 = 58.0;
/// Mode 2: wide orbit multiplier relative to the player's arm distance.
pub const BIOME_BLOOM_ARM_MULT: f32 = 1.2;
const BIOME_BLOOM_MIN_BASE_ARM_M: f32 = 6.2;
const BIOME_BLOOM_SWEEP_RAD: f32 = 1.1;
const BIOME_BLOOM_PITCH_RAD: f32 = 0.28;
const BIOME_BLOOM_SECONDARY_LOOK_BLEND: f32 = 0.25;

/// Mode 3: den deposit framing duration (`1.8 s`).
pub const DEN_DEPOSIT_DURATION_SECS: f32 = 1.8;
/// Mode 3: low 3/4 camera arm length (`4.8 m`).
pub const DEN_DEPOSIT_ARM_M: f32 = 4.8;
/// Mode 3: low 3/4 camera pitch (`+0.18 rad`).
pub const DEN_DEPOSIT_PITCH_RAD: f32 = 0.18;
/// Mode 3: framing FOV (`60.0°`).
pub const DEN_DEPOSIT_FOV_DEG: f32 = 60.0;
const DEN_DEPOSIT_YAW_OFFSET_RAD: f32 = 0.42;
const DEN_DEPOSIT_BLEND_IN_SECS: f32 = 0.35;
const DEN_DEPOSIT_BLEND_OUT_SECS: f32 = 0.40;

/// Mode 4: pull-back duration (`0.9 s`).
pub const DEN_REVEAL_PULL_SECS: f32 = 0.9;
/// Mode 4: hold duration (`2.6 s`; `0.9 + 2.6 = 3.5 s` core reveal).
pub const DEN_REVEAL_HOLD_SECS: f32 = 2.6;
/// Mode 4: return cross-fade duration (`0.7 s`).
pub const DEN_REVEAL_RETURN_SECS: f32 = 0.7;
/// Mode 4: total duration (`4.2 s` including `0.7 s` return tail).
pub const DEN_REVEAL_TOTAL_SECS: f32 =
    DEN_REVEAL_PULL_SECS + DEN_REVEAL_HOLD_SECS + DEN_REVEAL_RETURN_SECS;
/// Mode 4: minimum elapsed seconds before skipping is allowed (`1.5 s`).
pub const DEN_REVEAL_SKIP_LOCK_SECS: f32 = 1.5;
/// Mode 4: starting pull-back arm (`4.2 m`).
pub const DEN_REVEAL_ARM_START_M: f32 = 4.2;
/// Mode 4: peak pull-back arm (`11.8 m`).
pub const DEN_REVEAL_ARM_END_M: f32 = 11.8;
/// Mode 4: target pitch (`+0.12 rad`).
pub const DEN_REVEAL_PITCH_RAD: f32 = 0.12;
/// Mode 4: target yaw offset (`-0.35 rad`).
pub const DEN_REVEAL_YAW_OFFSET_RAD: f32 = -0.35;
/// Mode 4: starting FOV (`66.0°`).
pub const DEN_REVEAL_FOV_START_DEG: f32 = 66.0;
/// Mode 4: peak reveal FOV (`54.0°`).
pub const DEN_REVEAL_FOV_END_DEG: f32 = 54.0;
const DEN_REVEAL_DOME_LEAD_M: f32 = 12.0;
const DEN_REVEAL_DOME_LOOK_BLEND: f32 = 0.22;

/// Mode 5: climax bullet-time orbit real-time duration (`3.0 s`).
pub const CLIMAX_DURATION_SECS: f32 = 3.0;
/// Mode 5: story time dilation scale (`0.18`).
pub const CLIMAX_TIME_SCALE: f32 = 0.18;
/// Mode 5: total orbit sweep angle (`65°`).
pub const CLIMAX_ARC_RAD: f32 = 65.0_f32 * std::f32::consts::PI / 180.0;
/// Mode 5: starting orbit arm (`4.4 m`).
pub const CLIMAX_ARM_START_M: f32 = 4.4;
/// Mode 5: ending orbit arm (`3.6 m`).
pub const CLIMAX_ARM_END_M: f32 = 3.6;
/// Mode 5: starting dolly-zoom FOV (`66.0°`).
pub const CLIMAX_FOV_START_DEG: f32 = 66.0;
/// Mode 5: ending dolly-zoom FOV (`50.0°`).
pub const CLIMAX_FOV_END_DEG: f32 = 50.0;
/// Mode 5: `screen_fx.gdshader` time mode index active during bullet-time orbit.
pub const CLIMAX_SCREEN_FX_TIME_MODE: i32 = 1;
const CLIMAX_PITCH_START_RAD: f32 = 0.14;
const CLIMAX_PITCH_END_RAD: f32 = 0.08;
const CLIMAX_BLEND_IN_SECS: f32 = 0.25;
const CLIMAX_BLEND_OUT_SECS: f32 = 0.20;

const NORMAL_TIME_SCALE: f32 = 1.0;
const NORMAL_SCREEN_FX_TIME_MODE: i32 = 0;
const MIN_DIR_LEN_SQ: f32 = 1.0e-6;
const TARGET_EYE_OFFSET_Y_M: f32 = 1.15;

/// Priority-ordered cinematography director modes inside canonical `OrbitCamera`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum DirectorMode {
    #[default]
    GameplayFollow = 0,
    SoftLookAtBias = 1,
    BiomeBloomPostcard = 2,
    DenDepositFraming = 3,
    DenTreehouseReveal = 4,
    ClimaxBulletTimeOrbit = 5,
}

impl DirectorMode {
    /// Stable lowercase identifier for diagnostics, debug dictionaries, and tests.
    pub const fn id(self) -> &'static str {
        match self {
            Self::GameplayFollow => "gameplay_follow",
            Self::SoftLookAtBias => "soft_look_at_bias",
            Self::BiomeBloomPostcard => "biome_bloom_postcard",
            Self::DenDepositFraming => "den_deposit_framing",
            Self::DenTreehouseReveal => "den_treehouse_reveal",
            Self::ClimaxBulletTimeOrbit => "climax_bullet_time_orbit",
        }
    }

    /// Numeric preemption priority (`0` lowest, `5` highest).
    pub const fn priority(self) -> u8 {
        self as u8
    }

    /// Map a story `CameraBeatKind` to its canonical `DirectorMode`.
    pub const fn from_beat_kind(kind: CameraBeatKind) -> Self {
        match kind {
            CameraBeatKind::SoftLookAtBias => Self::SoftLookAtBias,
            CameraBeatKind::BiomeBloomPostcard => Self::BiomeBloomPostcard,
            CameraBeatKind::DenDepositFraming => Self::DenDepositFraming,
            CameraBeatKind::DenTreehouseReveal => Self::DenTreehouseReveal,
            CameraBeatKind::ClimaxBulletTimeOrbit => Self::ClimaxBulletTimeOrbit,
        }
    }

    /// True for full cinematic beats (`2..=5`) that bypass in 0 frames when automated/skipped.
    pub const fn is_cinematic_beat(self) -> bool {
        self.priority() >= Self::BiomeBloomPostcard.priority()
    }
}

/// Request payload submitted to [`CameraDirector::request_beat`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraBeatRequest {
    pub kind: CameraBeatKind,
    pub focus_pos: [f32; 3],
    pub secondary_pos: Option<[f32; 3]>,
    pub yaw_rad: f32,
    pub bypass: bool,
}

/// Per-frame output computed by [`CameraDirector::step`] for `OrbitCamera` and `app.rs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectorOutput {
    pub mode: DirectorMode,
    pub blend_alpha: f32,
    pub cam_pos_override: Option<[f32; 3]>,
    pub look_target_override: Option<[f32; 3]>,
    pub soft_yaw_bias_rad: f32,
    pub soft_pitch_bias_rad: f32,
    pub fov_target_deg: Option<f32>,
    pub suppress_hud: bool,
    pub story_time_scale: f32,
    pub screen_fx_time_mode: i32,
    pub completed_beat: Option<CameraBeatKind>,
}

impl Default for DirectorOutput {
    fn default() -> Self {
        Self {
            mode: DirectorMode::GameplayFollow,
            blend_alpha: 0.0,
            cam_pos_override: None,
            look_target_override: None,
            soft_yaw_bias_rad: 0.0,
            soft_pitch_bias_rad: 0.0,
            fov_target_deg: None,
            suppress_hud: false,
            story_time_scale: NORMAL_TIME_SCALE,
            screen_fx_time_mode: NORMAL_SCREEN_FX_TIME_MODE,
            completed_beat: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ActiveBeat {
    kind: CameraBeatKind,
    mode: DirectorMode,
    focus_pos: [f32; 3],
    secondary_pos: Option<[f32; 3]>,
    yaw_rad: f32,
    elapsed_secs: f32,
}

/// Zero-allocation cinematography director embedded inside `OrbitCamera`.
#[derive(Debug, Clone)]
pub struct CameraDirector {
    active_beat: Option<ActiveBeat>,
    soft_poi: Option<[f32; 3]>,
    soft_cancelled_for_poi: bool,
    soft_blend: f32,
    soft_yaw_bias_rad: f32,
    soft_pitch_bias_rad: f32,
    automated_run: bool,
    skip_cinematics: bool,
    last_output: DirectorOutput,
    completed_ring: [CameraBeatKind; COMPLETED_RING_CAP],
    completed_head: usize,
    completed_len: usize,
    completed_beats_count: u32,
}

impl Default for CameraDirector {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraDirector {
    /// Construct a fresh director in `GameplayFollow` mode with normal time scale.
    pub const fn new() -> Self {
        Self {
            active_beat: None,
            soft_poi: None,
            soft_cancelled_for_poi: false,
            soft_blend: 0.0,
            soft_yaw_bias_rad: 0.0,
            soft_pitch_bias_rad: 0.0,
            automated_run: false,
            skip_cinematics: false,
            last_output: DirectorOutput {
                mode: DirectorMode::GameplayFollow,
                blend_alpha: 0.0,
                cam_pos_override: None,
                look_target_override: None,
                soft_yaw_bias_rad: 0.0,
                soft_pitch_bias_rad: 0.0,
                fov_target_deg: None,
                suppress_hud: false,
                story_time_scale: NORMAL_TIME_SCALE,
                screen_fx_time_mode: NORMAL_SCREEN_FX_TIME_MODE,
                completed_beat: None,
            },
            completed_ring: [CameraBeatKind::SoftLookAtBias; COMPLETED_RING_CAP],
            completed_head: 0,
            completed_len: 0,
            completed_beats_count: 0,
        }
    }

    /// Enable or disable automated/headless bypass mode (disables Mode 1 and 0-frame-completes Modes 2..=5).
    pub fn set_automated_run(&mut self, automated: bool) {
        self.automated_run = automated;
        if automated {
            self.clear_soft_state();
            if let Some(beat) = self.active_beat.take() {
                self.record_completed(beat.kind);
            }
            self.reset_output_to_gameplay();
        }
    }

    /// Enable or disable `--skip-cinematics` bypass (0-frame-completes Modes 2..=5).
    pub fn set_skip_cinematics(&mut self, skip: bool) {
        self.skip_cinematics = skip;
        if skip {
            if let Some(beat) = self.active_beat.take() {
                self.record_completed(beat.kind);
            }
            self.reset_output_to_gameplay();
        }
    }

    pub const fn is_automated_run(&self) -> bool {
        self.automated_run
    }

    pub const fn is_skip_cinematics(&self) -> bool {
        self.skip_cinematics
    }

    /// Submit a camera beat request, enforcing priority preemption and 0-frame bypass rules.
    ///
    /// Returns `true` if the beat was accepted (or bypassed immediately as completed),
    /// or `false` if rejected by a higher-priority active beat or disabled Mode 1 state.
    pub fn request_beat(&mut self, req: CameraBeatRequest) -> bool {
        let mode = DirectorMode::from_beat_kind(req.kind);
        let focus = sanitize_vec3(req.focus_pos);
        let secondary = req.secondary_pos.map(sanitize_vec3);
        let yaw = sanitize_f32(req.yaw_rad, 0.0);

        if mode == DirectorMode::SoftLookAtBias {
            if self.automated_run || req.bypass {
                self.clear_soft_state();
                return false;
            }
            self.set_soft_poi(Some(focus));
            return true;
        }

        if self.automated_run || self.skip_cinematics || req.bypass {
            self.record_completed(req.kind);
            self.last_output.story_time_scale = NORMAL_TIME_SCALE;
            self.last_output.suppress_hud = false;
            self.last_output.screen_fx_time_mode = NORMAL_SCREEN_FX_TIME_MODE;
            self.last_output.completed_beat = Some(req.kind);
            return true;
        }

        let current_prio = self
            .active_beat
            .map_or(DirectorMode::GameplayFollow.priority(), |b| b.mode.priority());
        if mode.priority() < current_prio {
            return false;
        }

        if let Some(prev) = self.active_beat.take() {
            if prev.mode == DirectorMode::ClimaxBulletTimeOrbit
                && mode != DirectorMode::ClimaxBulletTimeOrbit
            {
                self.last_output.story_time_scale = NORMAL_TIME_SCALE;
                self.last_output.screen_fx_time_mode = NORMAL_SCREEN_FX_TIME_MODE;
            }
            if prev.mode == DirectorMode::DenTreehouseReveal
                && mode != DirectorMode::DenTreehouseReveal
            {
                self.last_output.suppress_hud = false;
            }
        }

        // Entering any cinematic beat cleanly drops soft look-at bias until gameplay resumes.
        self.soft_blend = 0.0;
        self.soft_yaw_bias_rad = 0.0;
        self.soft_pitch_bias_rad = 0.0;

        self.active_beat = Some(ActiveBeat {
            kind: req.kind,
            mode,
            focus_pos: focus,
            secondary_pos: secondary,
            yaw_rad: yaw,
            elapsed_secs: 0.0,
        });

        self.sync_immediate_flags_for_active();
        true
    }

    /// Set or clear the Mode 1 soft look-at point of interest.
    pub fn set_soft_poi(&mut self, pos: Option<[f32; 3]>) {
        if self.automated_run {
            self.clear_soft_state();
            return;
        }
        match pos.map(sanitize_vec3) {
            Some(next) => {
                if self.soft_poi != Some(next) {
                    self.soft_poi = Some(next);
                    self.soft_cancelled_for_poi = false;
                }
            }
            None => {
                self.clear_soft_state();
            }
        }
    }

    /// Notify the director of normalized player look input magnitude (`>= 0.0`).
    /// Input `> 0.35` cancels Mode 1 soft look-at bias immediately.
    pub fn notify_look_input(&mut self, norm_mag: f32) {
        if !norm_mag.is_finite() {
            return;
        }
        if norm_mag > SOFT_LOOK_FLICK_CANCEL_NORM {
            self.soft_cancelled_for_poi = true;
            self.soft_blend = 0.0;
            self.soft_yaw_bias_rad = 0.0;
            self.soft_pitch_bias_rad = 0.0;
            if self.active_beat.is_none() {
                self.last_output.mode = DirectorMode::GameplayFollow;
                self.last_output.blend_alpha = 0.0;
                self.last_output.soft_yaw_bias_rad = 0.0;
                self.last_output.soft_pitch_bias_rad = 0.0;
            }
        }
    }

    /// Attempt to skip the active cinematic beat according to per-mode skip rules.
    ///
    /// - Mode 2 (`BiomeBloomPostcard`): skippable immediately.
    /// - Mode 3 (`DenDepositFraming`): skippable immediately.
    /// - Mode 4 (`DenTreehouseReveal`): skippable only after `1.5 s`.
    /// - Mode 5 (`ClimaxBulletTimeOrbit`): exits only on Console impact or timer.
    pub fn request_skip(&mut self) -> bool {
        let Some(beat) = self.active_beat else {
            return false;
        };
        let allowed = match beat.mode {
            DirectorMode::BiomeBloomPostcard | DirectorMode::DenDepositFraming => true,
            DirectorMode::DenTreehouseReveal => beat.elapsed_secs >= DEN_REVEAL_SKIP_LOCK_SECS,
            DirectorMode::ClimaxBulletTimeOrbit
            | DirectorMode::SoftLookAtBias
            | DirectorMode::GameplayFollow => false,
        };
        if !allowed {
            return false;
        }
        self.finish_active_beat(beat.kind);
        true
    }

    /// Notify the director that the player took a hit (auto-releases Mode 2 postcard).
    pub fn notify_player_hit(&mut self) {
        if let Some(beat) = self.active_beat
            && beat.mode == DirectorMode::BiomeBloomPostcard
        {
            self.finish_active_beat(beat.kind);
        }
    }

    /// Notify the director that the Trophy hit the Observation Dome Console (exits Mode 5
    /// and unconditionally resets `story_time_scale` to `1.0`).
    pub fn notify_console_impact(&mut self) {
        if let Some(beat) = self.active_beat
            && beat.mode == DirectorMode::ClimaxBulletTimeOrbit
        {
            self.finish_active_beat(beat.kind);
        }
        self.last_output.story_time_scale = NORMAL_TIME_SCALE;
        self.last_output.screen_fx_time_mode = NORMAL_SCREEN_FX_TIME_MODE;
    }

    /// Step the director forward using **unscaled real-time** delta seconds.
    pub fn step(
        &mut self,
        real_dt_secs: f32,
        player_target_pos: [f32; 3],
        player_yaw_rad: f32,
        player_pitch_rad: f32,
        player_arm_m: f32,
    ) -> DirectorOutput {
        let dt = if real_dt_secs.is_finite() {
            real_dt_secs.max(0.0)
        } else {
            0.0
        };
        let target = sanitize_vec3(player_target_pos);
        let yaw = sanitize_f32(player_yaw_rad, 0.0);
        let pitch = sanitize_f32(player_pitch_rad, 0.0);
        let arm_m = sanitize_f32(player_arm_m, BIOME_BLOOM_MIN_BASE_ARM_M).max(1.0);

        if let Some(mut beat) = self.active_beat {
            beat.elapsed_secs += dt;
            let (out, finished) = evaluate_active_beat(&beat, arm_m);
            if finished {
                self.active_beat = None;
                self.record_completed(beat.kind);
                let mut exit_out = DirectorOutput::default();
                exit_out.completed_beat = Some(beat.kind);
                self.last_output = exit_out;
                return exit_out;
            }
            self.active_beat = Some(beat);
            self.last_output = out;
            return out;
        }

        let out = self.step_soft_look_at(dt, target, yaw, pitch);
        self.last_output = out;
        out
    }

    /// Currently active director mode (`GameplayFollow` when idle).
    pub const fn mode(&self) -> DirectorMode {
        self.last_output.mode
    }

    /// True only while Mode 4 (`DenTreehouseReveal`) is actively suppressing HUD text.
    pub const fn suppress_hud(&self) -> bool {
        self.last_output.suppress_hud
    }

    /// Story time dilation multiplier (`0.18` during Mode 5, `1.0` otherwise).
    pub const fn story_time_scale(&self) -> f32 {
        self.last_output.story_time_scale
    }

    /// `screen_fx.gdshader` time mode index (`1` during Mode 5, `0` otherwise).
    pub const fn screen_fx_time_mode(&self) -> i32 {
        self.last_output.screen_fx_time_mode
    }

    /// Gentle additive FOV punch for Mode 1 (`0.0..=+2.0 deg`).
    pub const fn soft_fov_punch_deg(&self) -> f32 {
        if matches!(self.last_output.mode, DirectorMode::SoftLookAtBias) {
            SOFT_LOOK_FOV_PUNCH_DEG * self.soft_blend
        } else {
            0.0
        }
    }

    /// Pop the oldest completed beat in FIFO order without heap allocation.
    pub fn take_completed_beat(&mut self) -> Option<CameraBeatKind> {
        if self.completed_len == 0 {
            return None;
        }
        let kind = self.completed_ring[self.completed_head];
        self.completed_head = (self.completed_head + 1) % COMPLETED_RING_CAP;
        self.completed_len -= 1;
        Some(kind)
    }

    /// Total number of beats completed (via timer, skip, hit release, console impact, or bypass).
    pub const fn completed_beats_count(&self) -> u32 {
        self.completed_beats_count
    }

    fn step_soft_look_at(
        &mut self,
        dt: f32,
        player_target_pos: [f32; 3],
        player_yaw_rad: f32,
        player_pitch_rad: f32,
    ) -> DirectorOutput {
        let wants_soft = !self.automated_run && !self.soft_cancelled_for_poi && self.soft_poi.is_some();
        let target_blend = if wants_soft { 1.0 } else { 0.0 };
        let alpha = 1.0 - (-SOFT_LOOK_DAMP_PER_SEC * dt).exp();
        self.soft_blend += (target_blend - self.soft_blend) * alpha;

        if !wants_soft && self.soft_blend < 1.0e-3 {
            self.soft_blend = 0.0;
            self.soft_yaw_bias_rad = 0.0;
            self.soft_pitch_bias_rad = 0.0;
            return DirectorOutput::default();
        }

        if let Some(poi) = self.soft_poi
            && wants_soft
        {
            let eye_target = [
                player_target_pos[0],
                player_target_pos[1] + TARGET_EYE_OFFSET_Y_M,
                player_target_pos[2],
            ];
            let dx = poi[0] - eye_target[0];
            let dy = poi[1] - eye_target[1];
            let dz = poi[2] - eye_target[2];
            let dist_sq = dx * dx + dy * dy + dz * dz;
            if dist_sq > MIN_DIR_LEN_SQ {
                let desired_yaw = (-dx).atan2(-dz);
                let horiz = (dx * dx + dz * dz).sqrt();
                let desired_pitch = (-dy).atan2(horiz);
                let raw_yaw_bias = wrap_angle_rad(desired_yaw - player_yaw_rad) * SOFT_LOOK_MAX_BIAS_FRACTION;
                let raw_pitch_bias = (desired_pitch - player_pitch_rad) * SOFT_LOOK_MAX_BIAS_FRACTION;
                self.soft_yaw_bias_rad += (raw_yaw_bias - self.soft_yaw_bias_rad) * alpha;
                self.soft_pitch_bias_rad += (raw_pitch_bias - self.soft_pitch_bias_rad) * alpha;
            }
        } else {
            self.soft_yaw_bias_rad *= 1.0 - alpha;
            self.soft_pitch_bias_rad *= 1.0 - alpha;
        }

        DirectorOutput {
            mode: DirectorMode::SoftLookAtBias,
            blend_alpha: self.soft_blend.clamp(0.0, 1.0),
            cam_pos_override: None,
            look_target_override: None,
            soft_yaw_bias_rad: self.soft_yaw_bias_rad,
            soft_pitch_bias_rad: self.soft_pitch_bias_rad,
            fov_target_deg: None,
            suppress_hud: false,
            story_time_scale: NORMAL_TIME_SCALE,
            screen_fx_time_mode: NORMAL_SCREEN_FX_TIME_MODE,
            completed_beat: None,
        }
    }

    fn sync_immediate_flags_for_active(&mut self) {
        let Some(beat) = self.active_beat else {
            self.reset_output_to_gameplay();
            return;
        };
        let (out, _) = evaluate_active_beat(&beat, BIOME_BLOOM_MIN_BASE_ARM_M);
        self.last_output = out;
    }

    fn finish_active_beat(&mut self, kind: CameraBeatKind) {
        self.active_beat = None;
        self.record_completed(kind);
        self.reset_output_to_gameplay();
        self.last_output.completed_beat = Some(kind);
    }

    fn record_completed(&mut self, kind: CameraBeatKind) {
        self.completed_beats_count = self.completed_beats_count.saturating_add(1);
        if self.completed_len == COMPLETED_RING_CAP {
            self.completed_head = (self.completed_head + 1) % COMPLETED_RING_CAP;
            self.completed_len -= 1;
        }
        let tail = (self.completed_head + self.completed_len) % COMPLETED_RING_CAP;
        self.completed_ring[tail] = kind;
        self.completed_len += 1;
    }

    fn clear_soft_state(&mut self) {
        self.soft_poi = None;
        self.soft_cancelled_for_poi = false;
        self.soft_blend = 0.0;
        self.soft_yaw_bias_rad = 0.0;
        self.soft_pitch_bias_rad = 0.0;
    }

    fn reset_output_to_gameplay(&mut self) {
        self.last_output = DirectorOutput::default();
    }
}

fn evaluate_active_beat(beat: &ActiveBeat, player_arm_m: f32) -> (DirectorOutput, bool) {
    match beat.mode {
        DirectorMode::BiomeBloomPostcard => eval_biome_bloom(beat, player_arm_m),
        DirectorMode::DenDepositFraming => eval_den_deposit(beat),
        DirectorMode::DenTreehouseReveal => eval_den_treehouse_reveal(beat),
        DirectorMode::ClimaxBulletTimeOrbit => eval_climax_bullet_time(beat),
        DirectorMode::SoftLookAtBias | DirectorMode::GameplayFollow => {
            (DirectorOutput::default(), true)
        }
    }
}

fn eval_biome_bloom(beat: &ActiveBeat, player_arm_m: f32) -> (DirectorOutput, bool) {
    let t = beat.elapsed_secs;
    if t >= BIOME_BLOOM_DURATION_SECS {
        return (DirectorOutput::default(), true);
    }
    let blend = if t < BIOME_BLOOM_EASE_OUT_SECS {
        cubic_smoothstep(t / BIOME_BLOOM_EASE_OUT_SECS)
    } else if t > BIOME_BLOOM_DURATION_SECS - BIOME_BLOOM_EASE_BACK_SECS {
        let back_t = (t - (BIOME_BLOOM_DURATION_SECS - BIOME_BLOOM_EASE_BACK_SECS))
            / BIOME_BLOOM_EASE_BACK_SECS;
        1.0 - cubic_smoothstep(back_t)
    } else {
        1.0
    };

    let progress = (t / BIOME_BLOOM_DURATION_SECS).clamp(0.0, 1.0);
    let pan_u = cubic_smoothstep(progress);
    let yaw = beat.yaw_rad + (pan_u - 0.5) * BIOME_BLOOM_SWEEP_RAD;
    let pitch = BIOME_BLOOM_PITCH_RAD + (progress * std::f32::consts::PI).sin() * 0.08;
    let arm_m = player_arm_m.max(BIOME_BLOOM_MIN_BASE_ARM_M) * BIOME_BLOOM_ARM_MULT;
    let look = match beat.secondary_pos {
        Some(sec) => lerp_vec3(beat.focus_pos, sec, BIOME_BLOOM_SECONDARY_LOOK_BLEND * pan_u),
        None => beat.focus_pos,
    };
    let cam_pos = orbit_offset_pos(look, yaw, pitch, arm_m);

    (
        DirectorOutput {
            mode: DirectorMode::BiomeBloomPostcard,
            blend_alpha: blend,
            cam_pos_override: Some(cam_pos),
            look_target_override: Some(look),
            soft_yaw_bias_rad: 0.0,
            soft_pitch_bias_rad: 0.0,
            fov_target_deg: Some(BIOME_BLOOM_FOV_DEG),
            suppress_hud: false,
            story_time_scale: NORMAL_TIME_SCALE,
            screen_fx_time_mode: NORMAL_SCREEN_FX_TIME_MODE,
            completed_beat: None,
        },
        false,
    )
}

fn eval_den_deposit(beat: &ActiveBeat) -> (DirectorOutput, bool) {
    let t = beat.elapsed_secs;
    if t >= DEN_DEPOSIT_DURATION_SECS {
        return (DirectorOutput::default(), true);
    }
    let blend = if t < DEN_DEPOSIT_BLEND_IN_SECS {
        cubic_smoothstep(t / DEN_DEPOSIT_BLEND_IN_SECS)
    } else if t > DEN_DEPOSIT_DURATION_SECS - DEN_DEPOSIT_BLEND_OUT_SECS {
        let out_t = (t - (DEN_DEPOSIT_DURATION_SECS - DEN_DEPOSIT_BLEND_OUT_SECS))
            / DEN_DEPOSIT_BLEND_OUT_SECS;
        1.0 - cubic_smoothstep(out_t)
    } else {
        1.0
    };

    let progress = (t / DEN_DEPOSIT_DURATION_SECS).clamp(0.0, 1.0);
    let yaw = beat.yaw_rad + DEN_DEPOSIT_YAW_OFFSET_RAD + (progress - 0.5) * 0.16;
    let cam_pos = orbit_offset_pos(beat.focus_pos, yaw, DEN_DEPOSIT_PITCH_RAD, DEN_DEPOSIT_ARM_M);

    (
        DirectorOutput {
            mode: DirectorMode::DenDepositFraming,
            blend_alpha: blend,
            cam_pos_override: Some(cam_pos),
            look_target_override: Some(beat.focus_pos),
            soft_yaw_bias_rad: 0.0,
            soft_pitch_bias_rad: 0.0,
            fov_target_deg: Some(DEN_DEPOSIT_FOV_DEG),
            suppress_hud: false,
            story_time_scale: NORMAL_TIME_SCALE,
            screen_fx_time_mode: NORMAL_SCREEN_FX_TIME_MODE,
            completed_beat: None,
        },
        false,
    )
}

fn eval_den_treehouse_reveal(beat: &ActiveBeat) -> (DirectorOutput, bool) {
    let t = beat.elapsed_secs;
    if t >= DEN_REVEAL_TOTAL_SECS {
        return (DirectorOutput::default(), true);
    }
    let core_end = DEN_REVEAL_PULL_SECS + DEN_REVEAL_HOLD_SECS;
    let (reveal_u, blend) = if t < DEN_REVEAL_PULL_SECS {
        let u = cubic_smoothstep(t / DEN_REVEAL_PULL_SECS);
        (u, u)
    } else if t <= core_end {
        (1.0, 1.0)
    } else {
        let back_u = cubic_smoothstep((t - core_end) / DEN_REVEAL_RETURN_SECS);
        (1.0, 1.0 - back_u)
    };

    let arm_m = lerp_f32(DEN_REVEAL_ARM_START_M, DEN_REVEAL_ARM_END_M, reveal_u);
    let yaw = beat.yaw_rad + DEN_REVEAL_YAW_OFFSET_RAD * reveal_u;
    let pitch = DEN_REVEAL_PITCH_RAD;
    let fov_deg = lerp_f32(DEN_REVEAL_FOV_START_DEG, DEN_REVEAL_FOV_END_DEG, reveal_u);

    let look = match beat.secondary_pos {
        Some(dome_pos) => {
            let dx = dome_pos[0] - beat.focus_pos[0];
            let dy = dome_pos[1] - beat.focus_pos[1];
            let dz = dome_pos[2] - beat.focus_pos[2];
            let len_sq = dx * dx + dy * dy + dz * dz;
            if len_sq > MIN_DIR_LEN_SQ {
                let inv_len = 1.0 / len_sq.sqrt();
                let sight = [
                    beat.focus_pos[0] + dx * inv_len * DEN_REVEAL_DOME_LEAD_M,
                    beat.focus_pos[1] + dy * inv_len * DEN_REVEAL_DOME_LEAD_M,
                    beat.focus_pos[2] + dz * inv_len * DEN_REVEAL_DOME_LEAD_M,
                ];
                lerp_vec3(beat.focus_pos, sight, DEN_REVEAL_DOME_LOOK_BLEND * reveal_u)
            } else {
                beat.focus_pos
            }
        }
        None => beat.focus_pos,
    };

    let cam_pos = orbit_offset_pos(beat.focus_pos, yaw, pitch, arm_m);

    (
        DirectorOutput {
            mode: DirectorMode::DenTreehouseReveal,
            blend_alpha: blend,
            cam_pos_override: Some(cam_pos),
            look_target_override: Some(look),
            soft_yaw_bias_rad: 0.0,
            soft_pitch_bias_rad: 0.0,
            fov_target_deg: Some(fov_deg),
            suppress_hud: true,
            story_time_scale: NORMAL_TIME_SCALE,
            screen_fx_time_mode: NORMAL_SCREEN_FX_TIME_MODE,
            completed_beat: None,
        },
        false,
    )
}

fn eval_climax_bullet_time(beat: &ActiveBeat) -> (DirectorOutput, bool) {
    let t = beat.elapsed_secs;
    if t >= CLIMAX_DURATION_SECS {
        return (DirectorOutput::default(), true);
    }
    let blend = if t < CLIMAX_BLEND_IN_SECS {
        cubic_smoothstep(t / CLIMAX_BLEND_IN_SECS)
    } else if t > CLIMAX_DURATION_SECS - CLIMAX_BLEND_OUT_SECS {
        let out_t = (t - (CLIMAX_DURATION_SECS - CLIMAX_BLEND_OUT_SECS)) / CLIMAX_BLEND_OUT_SECS;
        1.0 - cubic_smoothstep(out_t)
    } else {
        1.0
    };

    let progress = (t / CLIMAX_DURATION_SECS).clamp(0.0, 1.0);
    let eased = cubic_smoothstep(progress);
    let yaw = beat.yaw_rad + (eased - 0.5) * CLIMAX_ARC_RAD;
    let pitch = lerp_f32(CLIMAX_PITCH_START_RAD, CLIMAX_PITCH_END_RAD, eased);
    let arm_m = lerp_f32(CLIMAX_ARM_START_M, CLIMAX_ARM_END_M, eased);
    let fov_deg = lerp_f32(CLIMAX_FOV_START_DEG, CLIMAX_FOV_END_DEG, eased);
    let look = match beat.secondary_pos {
        Some(sec) => lerp_vec3(beat.focus_pos, sec, 0.30 * eased),
        None => beat.focus_pos,
    };
    let cam_pos = orbit_offset_pos(look, yaw, pitch, arm_m);

    (
        DirectorOutput {
            mode: DirectorMode::ClimaxBulletTimeOrbit,
            blend_alpha: blend,
            cam_pos_override: Some(cam_pos),
            look_target_override: Some(look),
            soft_yaw_bias_rad: 0.0,
            soft_pitch_bias_rad: 0.0,
            fov_target_deg: Some(fov_deg),
            suppress_hud: false,
            story_time_scale: CLIMAX_TIME_SCALE,
            screen_fx_time_mode: CLIMAX_SCREEN_FX_TIME_MODE,
            completed_beat: None,
        },
        false,
    )
}

#[inline]
fn cubic_smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[inline]
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp_vec3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp_f32(a[0], b[0], t),
        lerp_f32(a[1], b[1], t),
        lerp_f32(a[2], b[2], t),
    ]
}

#[inline]
fn orbit_offset_pos(pivot: [f32; 3], yaw_rad: f32, pitch_rad: f32, arm_m: f32) -> [f32; 3] {
    let cp = pitch_rad.cos();
    [
        pivot[0] + yaw_rad.sin() * cp * arm_m,
        pivot[1] + pitch_rad.sin() * arm_m,
        pivot[2] + yaw_rad.cos() * cp * arm_m,
    ]
}

#[inline]
fn sanitize_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

#[inline]
fn sanitize_vec3(v: [f32; 3]) -> [f32; 3] {
    [
        sanitize_f32(v[0], 0.0),
        sanitize_f32(v[1], 0.0),
        sanitize_f32(v[2], 0.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beat_req(kind: CameraBeatKind) -> CameraBeatRequest {
        CameraBeatRequest {
            kind,
            focus_pos: [10.0, 2.0, -5.0],
            secondary_pos: Some([100.0, 20.0, -10.0]),
            yaw_rad: 0.5,
            bypass: false,
        }
    }

    #[test]
    fn priority_preemption_allows_higher_and_rejects_lower() {
        let mut dir = CameraDirector::new();
        assert_eq!(dir.mode(), DirectorMode::GameplayFollow);

        assert!(dir.request_beat(beat_req(CameraBeatKind::BiomeBloomPostcard)));
        assert_eq!(dir.mode(), DirectorMode::BiomeBloomPostcard);

        // Equal priority replaces; higher preempts.
        assert!(dir.request_beat(beat_req(CameraBeatKind::DenDepositFraming)));
        assert_eq!(dir.mode(), DirectorMode::DenDepositFraming);

        // Lower priority rejected while DenDepositFraming is active.
        assert!(!dir.request_beat(beat_req(CameraBeatKind::BiomeBloomPostcard)));
        assert_eq!(dir.mode(), DirectorMode::DenDepositFraming);

        // Mode 4 preempts Mode 3 and suppresses HUD.
        assert!(dir.request_beat(beat_req(CameraBeatKind::DenTreehouseReveal)));
        assert_eq!(dir.mode(), DirectorMode::DenTreehouseReveal);
        assert!(dir.suppress_hud());

        // Mode 5 preempts Mode 4, clears HUD suppression, and enables bullet-time scale.
        assert!(dir.request_beat(beat_req(CameraBeatKind::ClimaxBulletTimeOrbit)));
        assert_eq!(dir.mode(), DirectorMode::ClimaxBulletTimeOrbit);
        assert!(!dir.suppress_hud());
        assert!((dir.story_time_scale() - CLIMAX_TIME_SCALE).abs() < 1e-6);
        assert_eq!(dir.screen_fx_time_mode(), CLIMAX_SCREEN_FX_TIME_MODE);

        // Lower priority rejected during Mode 5.
        assert!(!dir.request_beat(beat_req(CameraBeatKind::DenTreehouseReveal)));
        assert_eq!(dir.mode(), DirectorMode::ClimaxBulletTimeOrbit);
    }

    #[test]
    fn soft_look_at_stays_within_22_percent_and_cancels_on_flick_or_automation() {
        let mut dir = CameraDirector::new();
        dir.set_soft_poi(Some([0.0, 1.15, -20.0]));

        // Player looking 1.0 rad away from POI.
        let mut out = DirectorOutput::default();
        for _ in 0..120 {
            out = dir.step(1.0 / 60.0, [0.0, 0.0, 0.0], 1.0, 0.2, 6.2);
        }
        assert_eq!(out.mode, DirectorMode::SoftLookAtBias);
        assert!(out.soft_yaw_bias_rad.abs() <= 1.0 * SOFT_LOOK_MAX_BIAS_FRACTION + 1e-4);
        assert!(out.soft_yaw_bias_rad.abs() > 0.15);
        assert!(dir.soft_fov_punch_deg() > 0.0 && dir.soft_fov_punch_deg() <= SOFT_LOOK_FOV_PUNCH_DEG + 1e-4);

        // Look flick > 0.35 cancels immediately.
        dir.notify_look_input(0.36);
        let after_flick = dir.step(1.0 / 60.0, [0.0, 0.0, 0.0], 1.0, 0.2, 6.2);
        assert_eq!(after_flick.mode, DirectorMode::GameplayFollow);
        assert_eq!(after_flick.soft_yaw_bias_rad, 0.0);

        // Disabled entirely under automated_run.
        dir.set_automated_run(true);
        dir.set_soft_poi(Some([20.0, 1.15, 0.0]));
        let auto_out = dir.step(0.1, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert_eq!(auto_out.mode, DirectorMode::GameplayFollow);
        assert_eq!(auto_out.soft_yaw_bias_rad, 0.0);
    }

    #[test]
    fn mode2_skip_and_hit_release_and_mode3_skip() {
        let mut dir = CameraDirector::new();
        assert!(dir.request_beat(beat_req(CameraBeatKind::BiomeBloomPostcard)));
        let mid = dir.step(1.0, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert_eq!(mid.mode, DirectorMode::BiomeBloomPostcard);
        assert_eq!(mid.fov_target_deg, Some(BIOME_BLOOM_FOV_DEG));
        assert!(mid.cam_pos_override.is_some());

        // Hit release exits Mode 2.
        dir.notify_player_hit();
        assert_eq!(dir.mode(), DirectorMode::GameplayFollow);
        assert_eq!(dir.take_completed_beat(), Some(CameraBeatKind::BiomeBloomPostcard));

        // Skip exits Mode 2.
        assert!(dir.request_beat(beat_req(CameraBeatKind::BiomeBloomPostcard)));
        assert!(dir.request_skip());
        assert_eq!(dir.mode(), DirectorMode::GameplayFollow);
        assert_eq!(dir.take_completed_beat(), Some(CameraBeatKind::BiomeBloomPostcard));

        // Skip exits Mode 3.
        assert!(dir.request_beat(beat_req(CameraBeatKind::DenDepositFraming)));
        let den_out = dir.step(0.5, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert_eq!(den_out.fov_target_deg, Some(DEN_DEPOSIT_FOV_DEG));
        assert!(dir.request_skip());
        assert_eq!(dir.mode(), DirectorMode::GameplayFollow);
        assert_eq!(dir.take_completed_beat(), Some(CameraBeatKind::DenDepositFraming));
        assert_eq!(dir.completed_beats_count(), 3);
    }

    #[test]
    fn den_treehouse_reveal_suppresses_hud_and_locks_skip_until_1_5s() {
        let mut dir = CameraDirector::new();
        assert!(dir.request_beat(beat_req(CameraBeatKind::DenTreehouseReveal)));
        assert!(dir.suppress_hud());

        let early = dir.step(0.9, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert_eq!(early.mode, DirectorMode::DenTreehouseReveal);
        assert!(early.suppress_hud);
        assert!((early.fov_target_deg.unwrap_or(0.0) - DEN_REVEAL_FOV_END_DEG).abs() < 1e-3);

        // Skip denied before 1.5 s.
        assert!(!dir.request_skip());
        assert_eq!(dir.mode(), DirectorMode::DenTreehouseReveal);
        assert!(dir.suppress_hud());

        // Advance past 1.5 s; skip succeeds and clears suppress_hud.
        let held = dir.step(0.7, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert!(held.suppress_hud);
        assert!(dir.request_skip());
        assert_eq!(dir.mode(), DirectorMode::GameplayFollow);
        assert!(!dir.suppress_hud());
        assert_eq!(dir.take_completed_beat(), Some(CameraBeatKind::DenTreehouseReveal));

        // Natural expiry after 4.2 s also clears suppress_hud.
        assert!(dir.request_beat(beat_req(CameraBeatKind::DenTreehouseReveal)));
        let end = dir.step(DEN_REVEAL_TOTAL_SECS + 0.05, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert_eq!(end.mode, DirectorMode::GameplayFollow);
        assert!(!end.suppress_hud);
        assert_eq!(end.completed_beat, Some(CameraBeatKind::DenTreehouseReveal));
    }

    #[test]
    fn climax_bullet_time_resets_time_scale_on_impact_and_timer() {
        let mut dir = CameraDirector::new();
        assert!(dir.request_beat(beat_req(CameraBeatKind::ClimaxBulletTimeOrbit)));

        let mid = dir.step(1.5, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert_eq!(mid.mode, DirectorMode::ClimaxBulletTimeOrbit);
        assert!((mid.story_time_scale - CLIMAX_TIME_SCALE).abs() < 1e-6);
        assert_eq!(mid.screen_fx_time_mode, CLIMAX_SCREEN_FX_TIME_MODE);
        // Mode 5 does not allow manual skip.
        assert!(!dir.request_skip());
        assert_eq!(dir.mode(), DirectorMode::ClimaxBulletTimeOrbit);

        // Console impact exits immediately and resets story_time_scale to 1.0.
        dir.notify_console_impact();
        assert_eq!(dir.mode(), DirectorMode::GameplayFollow);
        assert!((dir.story_time_scale() - 1.0).abs() < 1e-6);
        assert_eq!(dir.screen_fx_time_mode(), 0);
        assert_eq!(dir.take_completed_beat(), Some(CameraBeatKind::ClimaxBulletTimeOrbit));

        // Natural timer expiry reaches FOV 50.0 near end and resets story_time_scale to 1.0.
        assert!(dir.request_beat(beat_req(CameraBeatKind::ClimaxBulletTimeOrbit)));
        let late = dir.step(CLIMAX_DURATION_SECS - 0.05, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert!(late.fov_target_deg.unwrap_or(99.0) <= 50.2);
        let done = dir.step(0.1, [0.0, 0.0, 0.0], 0.0, 0.0, 6.2);
        assert_eq!(done.mode, DirectorMode::GameplayFollow);
        assert!((done.story_time_scale - 1.0).abs() < 1e-6);
        assert_eq!(done.screen_fx_time_mode, 0);
        assert_eq!(done.completed_beat, Some(CameraBeatKind::ClimaxBulletTimeOrbit));
    }

    #[test]
    fn bypass_and_automated_modes_complete_cinematics_in_zero_frames() {
        let mut dir = CameraDirector::new();

        // Explicit bypass flag on Mode 5.
        let mut req = beat_req(CameraBeatKind::ClimaxBulletTimeOrbit);
        req.bypass = true;
        assert!(dir.request_beat(req));
        assert_eq!(dir.mode(), DirectorMode::GameplayFollow);
        assert!((dir.story_time_scale() - 1.0).abs() < 1e-6);
        assert!(!dir.suppress_hud());
        assert_eq!(dir.take_completed_beat(), Some(CameraBeatKind::ClimaxBulletTimeOrbit));

        // Automated run bypasses all Modes 2..=5 in 0 frames.
        dir.set_automated_run(true);
        for kind in [
            CameraBeatKind::BiomeBloomPostcard,
            CameraBeatKind::DenDepositFraming,
            CameraBeatKind::DenTreehouseReveal,
            CameraBeatKind::ClimaxBulletTimeOrbit,
        ] {
            assert!(dir.request_beat(beat_req(kind)));
            assert_eq!(dir.mode(), DirectorMode::GameplayFollow);
            assert!((dir.story_time_scale() - 1.0).abs() < 1e-6);
            assert!(!dir.suppress_hud());
            assert_eq!(dir.take_completed_beat(), Some(kind));
        }

        // Activating skip_cinematics while a beat is running resets state cleanly.
        dir.set_automated_run(false);
        assert!(dir.request_beat(beat_req(CameraBeatKind::ClimaxBulletTimeOrbit)));
        dir.set_skip_cinematics(true);
        assert_eq!(dir.mode(), DirectorMode::GameplayFollow);
        assert!((dir.story_time_scale() - 1.0).abs() < 1e-6);
        assert_eq!(dir.screen_fx_time_mode(), 0);
        assert_eq!(dir.completed_beats_count(), 6);
    }

    #[test]
    fn director_mode_ids_and_priorities_are_unique_and_ordered() {
        let modes = [
            DirectorMode::GameplayFollow,
            DirectorMode::SoftLookAtBias,
            DirectorMode::BiomeBloomPostcard,
            DirectorMode::DenDepositFraming,
            DirectorMode::DenTreehouseReveal,
            DirectorMode::ClimaxBulletTimeOrbit,
        ];
        for (i, &mode) in modes.iter().enumerate() {
            assert_eq!(mode.priority() as usize, i);
            assert!(!mode.id().is_empty());
            assert_eq!(mode.is_cinematic_beat(), i >= 2);
        }
    }
}
