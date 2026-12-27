//! Elevated studio lightbox stage for `--capture-vehicles <dir>` visual verification.
//!
//! Renders individual 3/4 studio product shots of all 12 stylized road vehicles plus
//! two 2×3 group lineup contact sheets matching the user reference sheets.

use crate::physics::vehicles::RoadVehicleKind;
use godot::classes::base_material_3d::ShadingMode;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::{
    ArrayMesh, BoxMesh, MeshInstance3D, Node3D, OmniLight3D, PlaneMesh, StandardMaterial3D,
};
use godot::prelude::*;

/// High-altitude world coordinate isolating the photo studio from island terrain and props.
pub const STUDIO_ORIGIN: Vector3 = Vector3::new(0.0, 620.0, 0.0);

/// Telephoto-style studio camera vertical FOV in degrees (minimal perspective distortion).
pub const STUDIO_FOV_DEG: f32 = 38.0;

/// Default gameplay camera vertical FOV restored after studio captures complete.
pub const GAMEPLAY_FOV_DEG: f32 = 66.0;

const GROUP_COL_SPACING_M: f32 = 7.2;
const GROUP_ROW_SPACING_M: f32 = 7.2;
const GROUP_VEHICLE_YAW_RAD: f32 = -0.72;

/// Self-contained Godot studio lightbox attached during `--capture-vehicles` runs.
pub struct VehicleStudioRig {
    root: Gd<Node3D>,
    subject_root: Gd<Node3D>,
}

impl VehicleStudioRig {
    /// Spawn the pastel sky-blue + cream studio backdrop and softbox fill lighting at `STUDIO_ORIGIN`.
    pub fn new(parent: &mut Gd<Node3D>) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("VehicleStudioRig");
        root.set_position(STUDIO_ORIGIN);

        // Warm cream matte studio floor (receives crisp vehicle ground shadows).
        let mut floor_mat = StandardMaterial3D::new_gd();
        floor_mat.set_albedo(Color::from_rgb(0.96, 0.94, 0.89));
        floor_mat.set_roughness(0.92);
        floor_mat.set_metallic(0.0);
        let mut floor_mesh = PlaneMesh::new_gd();
        floor_mesh.set_size(Vector2::new(120.0, 120.0));
        let mut floor = MeshInstance3D::new_alloc();
        floor.set_name("StudioFloor");
        floor.set_mesh(&floor_mesh);
        floor.set_material_override(&floor_mat);
        floor.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        root.add_child(&floor);

        // Soft pastel sky-blue seamless studio backdrop walls (unshaded for clean reference look).
        let mut bg_mat = StandardMaterial3D::new_gd();
        bg_mat.set_albedo(Color::from_rgb(0.81, 0.90, 0.96));
        bg_mat.set_shading_mode(ShadingMode::UNSHADED);
        let walls: [(&str, Vector3, Vector3); 4] = [
            ("BgBack", Vector3::new(0.0, 18.0, -42.0), Vector3::new(120.0, 48.0, 0.4)),
            ("BgRight", Vector3::new(-42.0, 18.0, 0.0), Vector3::new(0.4, 48.0, 120.0)),
            ("BgFront", Vector3::new(0.0, 18.0, 42.0), Vector3::new(120.0, 48.0, 0.4)),
            ("BgLeft", Vector3::new(42.0, 18.0, 0.0), Vector3::new(0.4, 48.0, 120.0)),
        ];
        for (name, pos, size) in walls {
            let mut bm = BoxMesh::new_gd();
            bm.set_size(size);
            let mut mi = MeshInstance3D::new_alloc();
            mi.set_name(name);
            mi.set_mesh(&bm);
            mi.set_material_override(&bg_mat);
            mi.set_position(pos);
            mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            root.add_child(&mi);
        }

        // Studio key & fill softbox lights positioned for front-left 3/4 vehicle renders.
        let lights: [(&str, Vector3, Color, f32, f32, bool); 3] = [
            ("StudioKey", Vector3::new(7.5, 9.5, 8.5), Color::from_rgb(1.0, 0.98, 0.94), 2.4, 42.0, true),
            ("StudioFill", Vector3::new(-9.0, 6.0, 7.0), Color::from_rgb(0.86, 0.93, 1.0), 1.35, 42.0, false),
            ("StudioRim", Vector3::new(-5.0, 7.0, -9.5), Color::from_rgb(0.96, 0.98, 1.0), 1.15, 42.0, false),
        ];
        for (name, pos, col, energy, range, shadow) in lights {
            let mut light = OmniLight3D::new_alloc();
            light.set_name(name);
            light.set_position(pos);
            light.set_color(col);
            light.set_param(LightParam::ENERGY, energy);
            light.set_param(LightParam::RANGE, range);
            light.set_shadow(shadow);
            root.add_child(&light);
        }

        let mut subject_root = Node3D::new_alloc();
        subject_root.set_name("StudioSubjects");
        root.add_child(&subject_root);

        parent.add_child(&root);
        Self { root, subject_root }
    }

    /// Remove all currently staged vehicle instances from the studio floor.
    pub fn clear_subjects(&mut self) {
        let count = self.subject_root.get_child_count();
        for idx in (0..count).rev() {
            if let Some(mut child) = self.subject_root.get_child(idx) {
                self.subject_root.remove_child(&child);
                child.queue_free();
            }
        }
    }

    /// Stage one vehicle at the studio center facing `+Z` and return the ideal front-left 3/4
    /// `(cam_pos, look_at)` pose so the vehicle fills ~70% of the frame.
    pub fn stage_single(&mut self, kind: RoadVehicleKind, mesh: &Gd<ArrayMesh>) -> (Vector3, Vector3) {
        self.clear_subjects();
        let mut mi = MeshInstance3D::new_alloc();
        mi.set_name(kind.slug());
        mi.set_mesh(mesh);
        mi.set_cast_shadows_setting(ShadowCastingSetting::ON);
        self.subject_root.add_child(&mi);

        let [w, h, l] = kind.target_dimensions_m();
        let look_at = STUDIO_ORIGIN + Vector3::new(0.0, h * 0.44, 0.0);
        // Front-left 3/4 view: +Z (front) points toward screen-left, +X (left side) faces screen-right.
        let dir = Vector3::new(0.68, 0.29, 0.68).normalized();
        let radius = 0.5 * (w * w + h * h + l * l).sqrt();
        let half_fov = (STUDIO_FOV_DEG * 0.5).to_radians();
        let dist = (radius / half_fov.sin()) * 0.92;
        (look_at + dir * dist, look_at)
    }

    /// Stage a 2×3 studio lineup of 6 vehicles (matching the layout of the two user reference sheets)
    /// and return `(cam_pos, look_at)`.
    pub fn stage_group_sheet(&mut self, entries: &[(RoadVehicleKind, &Gd<ArrayMesh>); 6]) -> (Vector3, Vector3) {
        self.clear_subjects();
        for (idx, &(kind, mesh)) in entries.iter().enumerate() {
            let row = idx / 3; // 0 = back/top row, 1 = front/bottom row
            let col = idx % 3; // 0 = left, 1 = center, 2 = right
            let x = (col as f32 - 1.0) * GROUP_COL_SPACING_M;
            let z = if row == 0 {
                -GROUP_ROW_SPACING_M * 0.5
            } else {
                GROUP_ROW_SPACING_M * 0.5
            };
            let mut mi = MeshInstance3D::new_alloc();
            mi.set_name(kind.slug());
            mi.set_mesh(mesh);
            mi.set_position(Vector3::new(x, 0.0, z));
            // Turn vehicles toward screen bottom-left so every vehicle shows its front-left 3/4 face!
            mi.set_rotation(Vector3::new(0.0, GROUP_VEHICLE_YAW_RAD, 0.0));
            mi.set_cast_shadows_setting(ShadowCastingSetting::ON);
            self.subject_root.add_child(&mi);
        }

        let look_at = STUDIO_ORIGIN + Vector3::new(0.0, 1.30, 0.35);
        let cam_pos = STUDIO_ORIGIN + Vector3::new(0.0, 11.4, 24.5);
        (cam_pos, look_at)
    }

    /// Detach and free the studio rig once studio captures complete.
    pub fn shutdown(mut self) {
        self.clear_subjects();
        if let Some(mut parent) = self.root.get_parent() {
            parent.remove_child(&self.root);
        }
        self.root.queue_free();
    }
}
