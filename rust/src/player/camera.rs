//! Third-person orbit camera with raycast wall pull-in, zoom, and chaos impact shake.

use godot::classes::{Camera3D, Node3D, PhysicsRayQueryParameters3D};
use godot::prelude::*;

pub struct OrbitCamera {
    pub camera: Gd<Camera3D>,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub shake: f32,
    pub smooth_target: Vector3,
    pub override_pose: Option<(Vector3, Vector3)>,
    ray_query: Gd<PhysicsRayQueryParameters3D>,
}

const CAMERA_COLLISION_MASK: u32 = 1;

impl OrbitCamera {
    pub fn new(parent: &mut Gd<Node3D>, initial_target: Vector3, initial_yaw: f32) -> Self {
        let mut cam = Camera3D::new_alloc();
        cam.set_name("MainCamera");
        cam.set_fov(66.0);
        cam.set_near(0.12);
        cam.set_far(3800.0); // Never clip across the 4.0 km master island!
        cam.make_current();
        parent.add_child(&cam);

        let mut ray_query = PhysicsRayQueryParameters3D::new_gd();
        ray_query.set_collision_mask(CAMERA_COLLISION_MASK);

        Self {
            camera: cam,
            yaw: initial_yaw,
            pitch: 0.28,
            distance: 6.2,
            shake: 0.0,
            smooth_target: initial_target + Vector3::new(0.0, 1.0, 0.0),
            override_pose: None,
            ray_query,
        }
    }

    pub fn add_mouse_look(&mut self, rel: Vector2) {
        self.yaw -= rel.x * 0.0038;
        self.pitch = (self.pitch + rel.y * 0.0034).clamp(-0.35, 1.15);
    }

    pub fn add_zoom(&mut self, delta: f32) {
        self.distance = (self.distance + delta).clamp(3.2, 16.0);
    }

    pub fn add_shake(&mut self, amt: f32) {
        self.shake = (self.shake + amt).min(1.0);
    }

    pub fn basis_forward_flat(&self) -> Vector3 {
        let f = Vector3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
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

    pub fn update(&mut self, dt: f32, target_pos: Vector3, world_host: &Gd<Node3D>) {
        if let Some((pos, look_at)) = self.override_pose {
            self.camera.set_global_position(pos);
            self.camera.look_at_from_position(pos, look_at);
            return;
        }

        let desired_target = target_pos + Vector3::new(0.0, 1.15, 0.0);
        self.smooth_target = self.smooth_target.lerp(desired_target, (12.0 * dt).min(1.0));

        let cp = self.pitch.cos();
        let offset = Vector3::new(
            self.yaw.sin() * cp * self.distance,
            self.pitch.sin() * self.distance + 0.35,
            self.yaw.cos() * cp * self.distance,
        );
        let mut cam_pos = self.smooth_target + offset;

        // Raycast pull-in so navigable interiors never clip behind walls!
        if let Some(mut space) = world_host
            .get_world_3d()
            .and_then(|w| w.get_direct_space_state())
        {
            self.ray_query.set_from(self.smooth_target);
            self.ray_query.set_to(cam_pos);
            let hit = space.intersect_ray(&self.ray_query);
            if let Some(hit_pos) = hit.get("position") {
                if let Ok(hp) = hit_pos.try_to::<Vector3>() {
                    let d = (hp - self.smooth_target).length();
                    if d < self.distance && d > 0.8 {
                        cam_pos = self.smooth_target
                            + (cam_pos - self.smooth_target).normalized() * (d - 0.35);
                    }
                }
            }
        }

        // Chaos impact screen shake
        if self.shake > 0.0 {
            let t = self.shake * 0.25;
            cam_pos += Vector3::new(
                (self.shake * 41.0).sin() * t,
                (self.shake * 57.0).cos() * t,
                0.0,
            );
            self.shake = (self.shake - dt * 2.8).max(0.0);
        }

        self.camera.set_global_position(cam_pos);
        self.camera.look_at_from_position(cam_pos, self.smooth_target);
    }
}
