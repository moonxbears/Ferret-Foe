//! Third-person orbit camera with asymmetric spring-arm wall pull-in, dynamic speed FOV,
//! spring-damped FOV punch kicks, zoom, quadratic trauma impact shake, and in-place
//! cinematography `CameraDirector` (Modes `0..=5`).

use crate::game::story::events::CameraBeatKind;
use crate::physics::godot_math::{is_finite_vec3, safe_look_at_from_position};
use crate::physics::tuning::CAMERA_COLLISION_MASK;
use crate::player::camera_director::{CameraBeatRequest, CameraDirector, DirectorMode};
use godot::classes::{Camera3D, Node3D, PhysicsRayQueryParameters3D};
use godot::prelude::*;

const DEFAULT_ARM_DISTANCE_M: f32 = 6.2;
const MIN_ARM_DISTANCE_M: f32 = 3.2;
const MAX_ARM_DISTANCE_M: f32 = 16.0;
const ZOOM_PRESETS_M: [f32; 3] = [4.2, 6.2, 10.5];
const STICK_LOOK_YAW_RATE_RAD_S: f32 = 2.6;
const STICK_LOOK_PITCH_RATE_RAD_S: f32 = 1.9;
const WALL_CLEARANCE_M: f32 = 0.35;
const MIN_HIT_DIST_M: f32 = 0.8;
const ARM_PULL_IN_RATE_PER_SEC: f32 = 22.0;
const ARM_SPRING_BACK_RATE_PER_SEC: f32 = 6.5;
const TARGET_FOLLOW_RATE_PER_SEC: f32 = 12.0;
const BASE_FOV_DEG: f32 = 66.0;
const MAX_FOV_DEG: f32 = 74.0;
const UNDERWATER_BASE_FOV_DEG: f32 = 63.0;
const UNDERWATER_MAX_FOV_DEG: f32 = 70.0;
const DRY_MIN_PITCH_RAD: f32 = -0.35;
const UNDERWATER_MIN_PITCH_RAD: f32 = -0.85;
const MAX_PITCH_RAD: f32 = 1.15;
const PITCH_EMERGE_SMOOTH_RATE_PER_SEC: f32 = 6.0;
const FOV_SPEED_MIN_MPS: f32 = 8.0;
const FOV_SPEED_MAX_MPS: f32 = 32.0;
const FOV_SMOOTH_RATE_PER_SEC: f32 = 6.0;
const FOV_PUNCH_MIN_DEG: f32 = -8.0;
const FOV_PUNCH_MAX_DEG: f32 = 14.0;
const FOV_PUNCH_DECAY_PER_SEC: f32 = 9.5;
const FOV_PUNCH_SETTLE_EPS_DEG: f32 = 1.0e-4;
const FOV_PUNCH_CHASE_RATE_PER_SEC: f32 = 18.0;
const FOV_TOTAL_MIN_DEG: f32 = 50.0;
const FOV_TOTAL_MAX_DEG: f32 = 88.0;
const DIRECTOR_EXIT_BLEND_RATE_PER_SEC: f32 = 5.5;
const SHAKE_DECAY_PER_SEC: f32 = 2.1;
const SHAKE_MAX_OFFSET_M: f32 = 0.32;
const SHAKE_FREQ_X_RAD_S: f32 = 37.0;
const SHAKE_FREQ_Y_RAD_S: f32 = 53.0;
const SHAKE_SUB_FREQ_RAD_S: f32 = 23.0;

pub struct OrbitCamera {
    pub camera: Gd<Camera3D>,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub shake: f32,
    pub fov_punch_deg: f32,
    pub smooth_target: Vector3,
    pub override_pose: Option<(Vector3, Vector3)>,
    pub is_underwater: bool,
    current_distance_m: f32,
    ray_target_arm_m: f32,
    current_fov_deg: f32,
    shake_phase_rad: f32,
    director: CameraDirector,
    last_director_active: bool,
    last_written_cam_pos: Vector3,
    last_written_look_target: Vector3,
    exit_blend_alpha: f32,
    exit_cam_pos: Vector3,
    exit_look_target: Vector3,
    ray_query: Gd<PhysicsRayQueryParameters3D>,
    last_excluded_rid: Option<Rid>,
    exclude_arr: Array<Rid>,
}

impl OrbitCamera {
    pub fn new(parent: &mut Gd<Node3D>, initial_target: Vector3, initial_yaw: f32) -> Self {
        let mut cam = Camera3D::new_alloc();
        cam.set_name("MainCamera");
        cam.set_fov(BASE_FOV_DEG);
        cam.set_near(0.12);
        cam.set_far(3800.0); // Never clip across the 4.0 km master island!
        cam.make_current();
        parent.add_child(&cam);

        let mut ray_query = PhysicsRayQueryParameters3D::new_gd();
        ray_query.set_collision_mask(CAMERA_COLLISION_MASK);
        ray_query.set_hit_from_inside(false);

        let smooth_target = initial_target + Vector3::new(0.0, 1.0, 0.0);
        Self {
            camera: cam,
            yaw: initial_yaw,
            pitch: 0.28,
            distance: DEFAULT_ARM_DISTANCE_M,
            shake: 0.0,
            fov_punch_deg: 0.0,
            smooth_target,
            override_pose: None,
            is_underwater: false,
            current_distance_m: DEFAULT_ARM_DISTANCE_M,
            ray_target_arm_m: DEFAULT_ARM_DISTANCE_M,
            current_fov_deg: BASE_FOV_DEG,
            shake_phase_rad: 0.0,
            director: CameraDirector::new(),
            last_director_active: false,
            last_written_cam_pos: smooth_target,
            last_written_look_target: smooth_target,
            exit_blend_alpha: 0.0,
            exit_cam_pos: smooth_target,
            exit_look_target: smooth_target,
            ray_query,
            last_excluded_rid: None,
            exclude_arr: Array::new(),
        }
    }

    /// Toggle underwater camera pitch bounds (wider upward look for Snell's window) and softer FOV.
    pub fn set_underwater(&mut self, submerged: bool) {
        self.is_underwater = submerged;
    }

    /// Return current world-space camera position.
    pub fn camera_pos(&self) -> Vector3 {
        if self.camera.is_instance_valid() && self.camera.is_inside_tree() {
            let p = self.camera.get_global_position();
            if is_finite_vec3(p) {
                return p;
            }
        }
        self.last_written_cam_pos
    }

    #[inline]
    fn min_pitch_rad(&self) -> f32 {
        if self.is_underwater {
            UNDERWATER_MIN_PITCH_RAD
        } else {
            DRY_MIN_PITCH_RAD
        }
    }

    pub fn add_mouse_look(&mut self, rel: Vector2) {
        if !rel.x.is_finite() || !rel.y.is_finite() {
            return;
        }
        if !self.yaw.is_finite() {
            self.yaw = 0.0;
        }
        if !self.pitch.is_finite() {
            self.pitch = 0.28;
        }
        self.yaw -= rel.x * 0.0038;
        self.pitch = (self.pitch + rel.y * 0.0034).clamp(self.min_pitch_rad(), MAX_PITCH_RAD);
    }

    /// Apply analog right-stick camera orbit look scaled by frame delta and user sensitivity.
    pub fn add_stick_look(
        &mut self,
        stick: Vector2,
        dt: f32,
        sensitivity: f32,
        invert_x: bool,
        invert_y: bool,
    ) {
        let dt_safe = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let sens = if sensitivity.is_finite() {
            sensitivity.max(0.0)
        } else {
            1.0
        };
        let sx = if invert_x { -stick.x } else { stick.x };
        let sy = if invert_y { -stick.y } else { stick.y };
        if !sx.is_finite() || !sy.is_finite() {
            return;
        }
        self.yaw -= sx * STICK_LOOK_YAW_RATE_RAD_S * sens * dt_safe;
        self.pitch = (self.pitch + sy * STICK_LOOK_PITCH_RATE_RAD_S * sens * dt_safe)
            .clamp(self.min_pitch_rad(), MAX_PITCH_RAD);
    }

    pub fn add_zoom(&mut self, delta: f32) {
        if !delta.is_finite() {
            return;
        }
        let base = if self.distance.is_finite() {
            self.distance
        } else {
            DEFAULT_ARM_DISTANCE_M
        };
        self.distance = (base + delta).clamp(MIN_ARM_DISTANCE_M, MAX_ARM_DISTANCE_M);
    }

    /// Cycle camera arm distance across the close, default, and wide presets (4.2 / 6.2 / 10.5 m).
    pub fn cycle_zoom_preset(&mut self) {
        let mut nearest_idx = 0usize;
        let mut best_dist = f32::INFINITY;
        for (i, &preset_m) in ZOOM_PRESETS_M.iter().enumerate() {
            let diff = (self.distance - preset_m).abs();
            if diff < best_dist {
                best_dist = diff;
                nearest_idx = i;
            }
        }
        let next_idx = (nearest_idx + 1) % ZOOM_PRESETS_M.len();
        self.distance = ZOOM_PRESETS_M[next_idx];
    }

    pub fn add_shake(&mut self, amt: f32) {
        if !amt.is_finite() {
            return;
        }
        self.shake = (self.shake + amt).clamp(0.0, 1.0);
    }

    /// Accumulate a signed spring-damped FOV punch kick (positive = dash speed kick,
    /// negative = impact crunch zoom), clamped strictly within `-8.0..=+14.0 deg`.
    pub fn add_fov_punch(&mut self, delta_deg: f32) {
        self.fov_punch_deg = accumulate_fov_punch_deg(self.fov_punch_deg, delta_deg);
    }

    pub fn basis_forward_flat(&self) -> Vector3 {
        let f = Vector3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
        if f.length_squared() > 0.001 {
            f.normalized()
        } else {
            Vector3::FORWARD
        }
    }

    /// Unit 3D look-forward direction aligned with the orbit camera's yaw and pitch.
    pub fn basis_forward_3d(&self) -> Vector3 {
        let cp = self.pitch.cos();
        let f = Vector3::new(-self.yaw.sin() * cp, -self.pitch.sin(), -self.yaw.cos() * cp);
        if f.length_squared() > 0.001 {
            f.normalized()
        } else {
            Vector3::FORWARD
        }
    }

    pub fn basis_right_flat(&self) -> Vector3 {
        let f = self.basis_forward_flat();
        f.cross(Vector3::UP).normalized()
    }

    /// Request a cinematography beat on the embedded `CameraDirector`.
    pub fn request_beat(&mut self, req: CameraBeatRequest) -> bool {
        self.director.request_beat(req)
    }

    /// Set or clear the Mode 1 soft look-at point of interest.
    pub fn set_soft_poi(&mut self, pos: Option<Vector3>) {
        self.director.set_soft_poi(pos.map(|p| [p.x, p.y, p.z]));
    }

    /// Notify the director of normalized player look input magnitude (flick `> 0.35` cancels Mode 1).
    pub fn notify_look_input(&mut self, norm_mag: f32) {
        self.director.notify_look_input(norm_mag);
    }

    /// Attempt to skip the active cinematic beat per mode skip rules.
    pub fn request_skip(&mut self) -> bool {
        let skipped = self.director.request_skip();
        if skipped {
            self.capture_exit_blend();
        }
        skipped
    }

    /// Notify the director that the player was hit (auto-releases Mode 2 postcard).
    pub fn notify_player_hit(&mut self) {
        let was_active = self.director.mode().is_cinematic_beat();
        self.director.notify_player_hit();
        if was_active && !self.director.mode().is_cinematic_beat() {
            self.capture_exit_blend();
        }
    }

    /// Notify the director that the Trophy hit the Observation Dome Console (exits Mode 5).
    pub fn notify_console_impact(&mut self) {
        let was_active = self.director.mode().is_cinematic_beat();
        self.director.notify_console_impact();
        if was_active && !self.director.mode().is_cinematic_beat() {
            self.capture_exit_blend();
        }
    }

    /// Configure automated/headless bypass on the embedded `CameraDirector`.
    pub fn set_automated_run(&mut self, automated: bool) {
        self.director.set_automated_run(automated);
        if automated {
            self.exit_blend_alpha = 0.0;
            self.last_director_active = false;
        }
    }

    /// Configure `--skip-cinematics` bypass on the embedded `CameraDirector`.
    pub fn set_skip_cinematics(&mut self, skip: bool) {
        self.director.set_skip_cinematics(skip);
        if skip {
            self.exit_blend_alpha = 0.0;
            self.last_director_active = false;
        }
    }

    /// Active cinematography director mode (`GameplayFollow` when idle).
    pub fn director_mode(&self) -> DirectorMode {
        self.director.mode()
    }

    /// True only while Mode 4 (`DenTreehouseReveal`) requests zero HUD text.
    pub fn director_suppress_hud(&self) -> bool {
        self.director.suppress_hud()
    }

    /// Story time dilation multiplier driven by the director (`0.18` in Mode 5, `1.0` otherwise).
    pub fn director_story_time_scale(&self) -> f32 {
        self.director.story_time_scale()
    }

    /// `screen_fx.gdshader` time mode index driven by the director (`1` in Mode 5, `0` otherwise).
    pub fn director_screen_fx_time_mode(&self) -> i32 {
        self.director.screen_fx_time_mode()
    }

    /// Pop the oldest completed camera beat in FIFO order.
    pub fn take_completed_beat(&mut self) -> Option<CameraBeatKind> {
        self.director.take_completed_beat()
    }

    /// Total number of completed camera beats since construction.
    pub fn completed_beats_count(&self) -> u32 {
        self.director.completed_beats_count()
    }

    /// Current camera FOV in degrees.
    pub fn fov_deg(&self) -> f32 {
        self.current_fov_deg
    }

    /// Minimum allowed camera FOV in degrees (`50.0°` so Beat 6 dolly-zoom never clamps).
    pub fn fov_min_deg(&self) -> f32 {
        FOV_TOTAL_MIN_DEG
    }

    fn capture_exit_blend(&mut self) {
        if self.last_director_active && !self.director.is_automated_run() {
            self.exit_cam_pos = self.last_written_cam_pos;
            self.exit_look_target = self.last_written_look_target;
            self.exit_blend_alpha = 1.0;
        }
        self.last_director_active = false;
    }

    /// Step the fixed `60 Hz` Jolt spring-arm collision query and cache `ray_target_arm_m`.
    /// Call from `physics_process`; visual pose blending runs in [`Self::step_visual_pose`].
    pub fn update_collision_ray(
        &mut self,
        _dt: f32,
        target_pos: Vector3,
        world_host: &Gd<Node3D>,
        excluded_rid: Option<Rid>,
    ) {
        if self.override_pose.is_some()
            || !world_host.is_instance_valid()
            || !world_host.is_inside_tree()
        {
            return;
        }
        if !self.yaw.is_finite() {
            self.yaw = 0.0;
        }
        if !self.pitch.is_finite() {
            self.pitch = 0.28;
        }
        if !self.distance.is_finite() {
            self.distance = DEFAULT_ARM_DISTANCE_M;
        }
        let cp = self.pitch.cos();
        let arm_dir = Vector3::new(
            self.yaw.sin() * cp,
            self.pitch.sin(),
            self.yaw.cos() * cp,
        );
        let ray_origin = if is_finite_vec3(self.smooth_target)
            && self.smooth_target.length_squared() > 1.0e-4
        {
            self.smooth_target
        } else if is_finite_vec3(target_pos) {
            target_pos + Vector3::new(0.0, 1.15, 0.0)
        } else {
            return;
        };
        let desired_pos = ray_origin + arm_dir * self.distance + Vector3::new(0.0, 0.35, 0.0);
        if !is_finite_vec3(desired_pos) {
            return;
        }
        let full_arm_len = (desired_pos - ray_origin).length().max(MIN_HIT_DIST_M);

        // Only mutate the cached exclude array when `excluded_rid` changes (zero per-frame allocs).
        if self.last_excluded_rid != excluded_rid {
            self.exclude_arr.clear();
            if let Some(rid) = excluded_rid {
                self.exclude_arr.push(rid);
            }
            self.ray_query.set_exclude(&self.exclude_arr);
            self.last_excluded_rid = excluded_rid;
        }

        let mut target_arm_m = full_arm_len;
        if let Some(mut space) = world_host
            .get_world_3d()
            .and_then(|w| w.get_direct_space_state())
        {
            self.ray_query.set_from(ray_origin);
            self.ray_query.set_to(desired_pos);
            let hit = space.intersect_ray(&self.ray_query);
            if let Some(hit_pos) = hit.get("position")
                && let Ok(hp) = hit_pos.try_to::<Vector3>()
            {
                let d = (hp - ray_origin).length();
                if d < full_arm_len && d > MIN_HIT_DIST_M {
                    target_arm_m = (d - WALL_CLEARANCE_M).max(MIN_HIT_DIST_M);
                }
            }
        }
        self.ray_target_arm_m = target_arm_m;
    }

    /// Step visual orbit follow, director blending, dynamic FOV, FOV punch, and trauma shake.
    /// Call from `process(real_dt)` with unscaled frame delta so Mode 5 runs in real time.
    pub fn step_visual_pose(&mut self, dt: f32, target_pos: Vector3, speed_mps: f32) {
        let cam_ready = self.camera.is_instance_valid() && self.camera.is_inside_tree();
        if let Some((pos, look_at)) = self.override_pose {
            if is_finite_vec3(pos) && is_finite_vec3(look_at) {
                if cam_ready {
                    safe_look_at_from_position(&mut self.camera, pos, look_at, Vector3::UP);
                }
                self.last_written_cam_pos = pos;
                self.last_written_look_target = look_at;
            }
            return;
        }

        let dt_safe = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if !self.yaw.is_finite() {
            self.yaw = 0.0;
        }
        if !self.pitch.is_finite() {
            self.pitch = 0.28;
        }
        if !self.distance.is_finite() {
            self.distance = DEFAULT_ARM_DISTANCE_M;
        }
        if !self.current_distance_m.is_finite() {
            self.current_distance_m = self.distance;
        }
        if !self.ray_target_arm_m.is_finite() {
            self.ray_target_arm_m = self.distance;
        }
        if !self.current_fov_deg.is_finite() {
            self.current_fov_deg = BASE_FOV_DEG;
        }
        if !is_finite_vec3(self.smooth_target) {
            self.smooth_target = if is_finite_vec3(target_pos) {
                target_pos + Vector3::new(0.0, 1.15, 0.0)
            } else if is_finite_vec3(self.last_written_look_target) {
                self.last_written_look_target
            } else {
                Vector3::new(0.0, 1.15, 0.0)
            };
        }

        if !self.is_underwater && self.pitch < DRY_MIN_PITCH_RAD {
            let emerge_alpha = 1.0 - (-PITCH_EMERGE_SMOOTH_RATE_PER_SEC * dt_safe).exp();
            self.pitch += (DRY_MIN_PITCH_RAD - self.pitch) * emerge_alpha;
        }

        let safe_target_pos = if is_finite_vec3(target_pos) {
            target_pos
        } else {
            self.smooth_target - Vector3::new(0.0, 1.15, 0.0)
        };

        let dir_out = self.director.step(
            dt_safe,
            [safe_target_pos.x, safe_target_pos.y, safe_target_pos.z],
            self.yaw,
            self.pitch,
            self.distance,
        );

        let desired_target = safe_target_pos + Vector3::new(0.0, 1.15, 0.0);
        let follow_alpha = 1.0 - (-TARGET_FOLLOW_RATE_PER_SEC * dt_safe).exp();
        let next_smooth = self.smooth_target.lerp(desired_target, follow_alpha);
        if is_finite_vec3(next_smooth) {
            self.smooth_target = next_smooth;
        }

        let view_yaw = self.yaw
            + if dir_out.soft_yaw_bias_rad.is_finite() {
                dir_out.soft_yaw_bias_rad
            } else {
                0.0
            };
        let view_pitch = (self.pitch
            + if dir_out.soft_pitch_bias_rad.is_finite() {
                dir_out.soft_pitch_bias_rad
            } else {
                0.0
            })
        .clamp(self.min_pitch_rad(), MAX_PITCH_RAD);
        let cp = view_pitch.cos();
        let arm_dir = Vector3::new(
            view_yaw.sin() * cp,
            view_pitch.sin(),
            view_yaw.cos() * cp,
        );
        let desired_pos =
            self.smooth_target + arm_dir * self.distance + Vector3::new(0.0, 0.35, 0.0);
        let desired_ray = desired_pos - self.smooth_target;
        let full_arm_len = desired_ray.length().max(MIN_HIT_DIST_M);
        let ray_dir = desired_ray / full_arm_len;

        let target_arm_m = self.ray_target_arm_m.min(full_arm_len).max(MIN_HIT_DIST_M);
        let arm_rate = if target_arm_m < self.current_distance_m {
            ARM_PULL_IN_RATE_PER_SEC
        } else {
            ARM_SPRING_BACK_RATE_PER_SEC
        };
        let arm_alpha = 1.0 - (-arm_rate * dt_safe).exp();
        self.current_distance_m += (target_arm_m - self.current_distance_m) * arm_alpha;
        let mut cam_pos = self.smooth_target + ray_dir * self.current_distance_m;
        let mut look_target = self.smooth_target;

        // Smooth cross-fade with cinematography director override pose.
        if let (Some(ov_pos), Some(ov_look)) = (dir_out.cam_pos_override, dir_out.look_target_override) {
            let ov_pos_v = Vector3::new(ov_pos[0], ov_pos[1], ov_pos[2]);
            let ov_look_v = Vector3::new(ov_look[0], ov_look[1], ov_look[2]);
            let b = if dir_out.blend_alpha.is_finite() {
                dir_out.blend_alpha.clamp(0.0, 1.0)
            } else {
                0.0
            };
            if is_finite_vec3(ov_pos_v) && is_finite_vec3(ov_look_v) {
                cam_pos = cam_pos.lerp(ov_pos_v, b);
                look_target = look_target.lerp(ov_look_v, b);
                self.last_director_active = b > 0.01;
                self.exit_blend_alpha = 0.0;
            }
        } else if self.exit_blend_alpha > 1.0e-3 {
            let decay = (-DIRECTOR_EXIT_BLEND_RATE_PER_SEC * dt_safe).exp();
            self.exit_blend_alpha *= decay;
            if self.exit_blend_alpha <= 1.0e-3 {
                self.exit_blend_alpha = 0.0;
            } else if is_finite_vec3(self.exit_cam_pos) && is_finite_vec3(self.exit_look_target) {
                cam_pos = cam_pos.lerp(self.exit_cam_pos, self.exit_blend_alpha);
                look_target = look_target.lerp(self.exit_look_target, self.exit_blend_alpha);
            }
            self.last_director_active = false;
        } else {
            self.last_director_active = false;
        }

        // Dynamic speed FOV + spring-damped FOV punch + Mode 1 gentle punch / Modes 2..=5 override.
        let gameplay_fov = compute_target_fov_deg(speed_mps, self.is_underwater, self.fov_punch_deg)
            + self.director.soft_fov_punch_deg();
        let target_fov = match dir_out.fov_target_deg {
            Some(beat_fov) if beat_fov.is_finite() => {
                let b = dir_out.blend_alpha.clamp(0.0, 1.0);
                (gameplay_fov + (beat_fov - gameplay_fov) * b)
                    .clamp(FOV_TOTAL_MIN_DEG, FOV_TOTAL_MAX_DEG)
            }
            _ => gameplay_fov.clamp(FOV_TOTAL_MIN_DEG, FOV_TOTAL_MAX_DEG),
        };
        let fov_rate = if self.fov_punch_deg.abs() > 0.05 || dir_out.fov_target_deg.is_some() {
            FOV_PUNCH_CHASE_RATE_PER_SEC
        } else {
            FOV_SMOOTH_RATE_PER_SEC
        };
        let fov_alpha = 1.0 - (-fov_rate * dt_safe).exp();
        self.current_fov_deg =
            (self.current_fov_deg + (target_fov - self.current_fov_deg) * fov_alpha)
                .clamp(FOV_TOTAL_MIN_DEG, FOV_TOTAL_MAX_DEG);
        if cam_ready {
            self.camera.set_fov(self.current_fov_deg);
        }
        self.fov_punch_deg = step_fov_punch(self.fov_punch_deg, dt_safe);

        // Quadratic trauma decay screen shake with smooth dual-frequency oscillation.
        if !self.shake.is_finite() {
            self.shake = 0.0;
        }
        if self.shake > 0.0 {
            self.shake_phase_rad += dt_safe;
            let trauma = self.shake * self.shake;
            let amp = trauma * SHAKE_MAX_OFFSET_M;
            let t = self.shake_phase_rad;
            let shake_x = ((t * SHAKE_FREQ_X_RAD_S).sin() * 0.7
                + (t * SHAKE_SUB_FREQ_RAD_S).sin() * 0.3)
                * amp;
            let shake_y = ((t * SHAKE_FREQ_Y_RAD_S).cos() * 0.7
                + (t * (SHAKE_SUB_FREQ_RAD_S * 1.3)).cos() * 0.3)
                * amp;
            let right = self.basis_right_flat();
            cam_pos += right * shake_x + Vector3::UP * shake_y;
            self.shake = (self.shake - dt_safe * SHAKE_DECAY_PER_SEC).max(0.0);
        }

        if !is_finite_vec3(cam_pos) || !is_finite_vec3(look_target) {
            return;
        }
        if cam_ready {
            safe_look_at_from_position(&mut self.camera, cam_pos, look_target, Vector3::UP);
        }
        self.last_written_cam_pos = cam_pos;
        self.last_written_look_target = look_target;
    }

    /// Step orbit follow, asymmetric spring-arm collision pull-in, dynamic speed FOV, and trauma shake.
    pub fn update(
        &mut self,
        dt: f32,
        target_pos: Vector3,
        speed_mps: f32,
        world_host: &Gd<Node3D>,
        excluded_rid: Option<Rid>,
    ) {
        self.update_collision_ray(dt, target_pos, world_host, excluded_rid);
        self.step_visual_pose(dt, target_pos, speed_mps);
    }
}

/// Pure-Rust exponential decay step for camera FOV punch (`9.5 /s`, clamped to `-8.0..=+14.0 deg`).
pub fn step_fov_punch(current_deg: f32, dt: f32) -> f32 {
    if !current_deg.is_finite() {
        return 0.0;
    }
    let clamped = current_deg.clamp(FOV_PUNCH_MIN_DEG, FOV_PUNCH_MAX_DEG);
    let dt_safe = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
    let decayed = clamped * (-FOV_PUNCH_DECAY_PER_SEC * dt_safe).exp();
    if decayed.abs() < FOV_PUNCH_SETTLE_EPS_DEG {
        0.0
    } else {
        decayed
    }
}

fn accumulate_fov_punch_deg(current_deg: f32, delta_deg: f32) -> f32 {
    let base = if current_deg.is_finite() {
        current_deg
    } else {
        0.0
    };
    if !delta_deg.is_finite() {
        return base.clamp(FOV_PUNCH_MIN_DEG, FOV_PUNCH_MAX_DEG);
    }
    (base + delta_deg).clamp(FOV_PUNCH_MIN_DEG, FOV_PUNCH_MAX_DEG)
}

fn compute_target_fov_deg(speed_mps: f32, is_underwater: bool, fov_punch_deg: f32) -> f32 {
    let speed_safe = if speed_mps.is_finite() {
        speed_mps.max(0.0)
    } else {
        0.0
    };
    let fov_t = ((speed_safe - FOV_SPEED_MIN_MPS) / (FOV_SPEED_MAX_MPS - FOV_SPEED_MIN_MPS))
        .clamp(0.0, 1.0);
    let (base_fov, max_fov) = if is_underwater {
        (UNDERWATER_BASE_FOV_DEG, UNDERWATER_MAX_FOV_DEG)
    } else {
        (BASE_FOV_DEG, MAX_FOV_DEG)
    };
    let punch = if fov_punch_deg.is_finite() {
        fov_punch_deg.clamp(FOV_PUNCH_MIN_DEG, FOV_PUNCH_MAX_DEG)
    } else {
        0.0
    };
    (base_fov + (max_fov - base_fov) * fov_t + punch).clamp(FOV_TOTAL_MIN_DEG, FOV_TOTAL_MAX_DEG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fov_punch_clamps_to_signed_bounds_and_handles_non_finite() {
        assert_eq!(accumulate_fov_punch_deg(0.0, 25.0), FOV_PUNCH_MAX_DEG);
        assert_eq!(accumulate_fov_punch_deg(10.0, 10.0), FOV_PUNCH_MAX_DEG);
        assert_eq!(accumulate_fov_punch_deg(0.0, -20.0), FOV_PUNCH_MIN_DEG);
        assert_eq!(accumulate_fov_punch_deg(-5.0, -5.0), FOV_PUNCH_MIN_DEG);
        assert_eq!(accumulate_fov_punch_deg(4.0, f32::NAN), 4.0);
        assert_eq!(accumulate_fov_punch_deg(f32::INFINITY, 3.0), 3.0);

        assert_eq!(step_fov_punch(f32::NAN, 0.016), 0.0);
        assert_eq!(step_fov_punch(30.0, 0.0), FOV_PUNCH_MAX_DEG);
        assert_eq!(step_fov_punch(-30.0, 0.0), FOV_PUNCH_MIN_DEG);
    }

    #[test]
    fn fov_punch_positive_dash_kick_and_negative_crunch_decay_smoothly() {
        let dt = 1.0 / 60.0;
        let mut dash_punch = accumulate_fov_punch_deg(0.0, 10.0);
        assert!((dash_punch - 10.0).abs() < 1e-6);

        let dash_fov = compute_target_fov_deg(20.0, false, dash_punch);
        let neutral_fov = compute_target_fov_deg(20.0, false, 0.0);
        assert!(dash_fov > neutral_fov + 8.0);
        assert!(dash_fov <= FOV_TOTAL_MAX_DEG);

        let mut prev = dash_punch;
        for _ in 0..30 {
            dash_punch = step_fov_punch(dash_punch, dt);
            assert!(dash_punch >= 0.0 && dash_punch < prev);
            prev = dash_punch;
        }
        // After 0.5 s at 9.5 /s decay, 10 * e^(-4.75) ~= 0.0865 deg.
        assert!((dash_punch - 10.0 * (-FOV_PUNCH_DECAY_PER_SEC * 0.5).exp()).abs() < 1e-3);

        // Negative crunch zoom lowers target FOV and decays monotonically back toward 0.
        let mut crunch_punch = accumulate_fov_punch_deg(0.0, -6.5);
        let crunch_fov = compute_target_fov_deg(0.0, false, crunch_punch);
        assert!(crunch_fov < BASE_FOV_DEG - 6.0);
        assert!(crunch_fov >= FOV_TOTAL_MIN_DEG);

        let mut prev_crunch = crunch_punch;
        for _ in 0..30 {
            crunch_punch = step_fov_punch(crunch_punch, dt);
            assert!(crunch_punch <= 0.0 && crunch_punch > prev_crunch);
            prev_crunch = crunch_punch;
        }
        assert!((crunch_punch - (-6.5) * (-FOV_PUNCH_DECAY_PER_SEC * 0.5).exp()).abs() < 1e-3);

        // Long idle settles cleanly to exact 0.0.
        assert_eq!(step_fov_punch(dash_punch, 2.0), 0.0);
        assert_eq!(step_fov_punch(crunch_punch, 2.0), 0.0);
    }

    #[test]
    fn target_fov_always_stays_within_safe_limits() {
        let max_dry = compute_target_fov_deg(100.0, false, FOV_PUNCH_MAX_DEG);
        assert!((max_dry - FOV_TOTAL_MAX_DEG).abs() < 1e-4);

        let min_underwater = compute_target_fov_deg(0.0, true, FOV_PUNCH_MIN_DEG);
        assert!(min_underwater >= FOV_TOTAL_MIN_DEG);
        assert!((min_underwater - (UNDERWATER_BASE_FOV_DEG + FOV_PUNCH_MIN_DEG)).abs() < 1e-4);

        // Even with non-finite inputs, target FOV stays valid and clamped.
        let nan_fov = compute_target_fov_deg(f32::NAN, false, f32::NAN);
        assert!((nan_fov - BASE_FOV_DEG).abs() < 1e-4);
    }

    #[test]
    fn fov_floor_permits_50_deg_climax_dolly_zoom() {
        assert!((FOV_TOTAL_MIN_DEG - 50.0).abs() < 1e-4);
        assert!(50.0_f32.clamp(FOV_TOTAL_MIN_DEG, FOV_TOTAL_MAX_DEG) == 50.0);
        assert!(45.0_f32.clamp(FOV_TOTAL_MIN_DEG, FOV_TOTAL_MAX_DEG) == 50.0);
    }
}
