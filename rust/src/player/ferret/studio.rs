//! Elevated studio lightbox stage for `--capture-ferret <dir>` visual verification.
//!
//! Renders exact 2×2 eye-level studio contact sheets matching the user's two ferret
//! reference sheets (`01_ferret_sheet1.png`, `02_ferret_sheet2.png`), a macro face
//! close-up (`03_ferret_face_closeup.png`), and a 2×2 locomotion sheet
//! (`05_ferret_motion_sheet.png`) showcasing Diagonal Trot, Half-Bound Gallop, Belly-Slide,
//! and Underwater Otter-Torpedo.

use crate::player::ferret::animation::{
    FerretMotionPose, FerretShowcasePose, build_motion_showcase_pose, build_showcase_pose,
};
use crate::player::ferret::rig::{FerretRig, FerretSharedAssets};
use godot::classes::base_material_3d::{ShadingMode, Transparency};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::{
    BoxMesh, CylinderMesh, MeshInstance3D, Node3D, OmniLight3D, PlaneMesh, SphereMesh,
    StandardMaterial3D,
};
use godot::prelude::*;

/// High-altitude world coordinate isolating the ferret studio from island terrain and props.
pub const FERRET_STUDIO_ORIGIN: Vector3 = Vector3::new(0.0, 760.0, 0.0);

/// Telephoto studio camera vertical FOV in degrees for minimal perspective distortion.
pub const FERRET_STUDIO_FOV_DEG: f32 = 26.0;

const SHEET_HALF_X_M: f32 = 1.00;
const TOP_ROW_Y_M: f32 = 1.12;

/// Self-contained Godot studio lightbox attached during `--capture-ferret` runs.
pub struct FerretStudioRig {
    root: Gd<Node3D>,
    subject_root: Gd<Node3D>,
    top_shadow_mat: Gd<StandardMaterial3D>,
    spoon_mat: Gd<StandardMaterial3D>,
}

impl FerretStudioRig {
    /// Spawn the pastel sky-blue + warm cream studio backdrop and soft three-point lighting.
    pub fn new(parent: &mut Gd<Node3D>) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("FerretStudioRig");
        root.set_position(FERRET_STUDIO_ORIGIN);

        let mut floor_mat = StandardMaterial3D::new_gd();
        floor_mat.set_albedo(Color::from_rgb(0.97, 0.95, 0.89));
        floor_mat.set_roughness(0.90);
        floor_mat.set_metallic(0.0);
        let mut floor_mesh = PlaneMesh::new_gd();
        floor_mesh.set_size(Vector2::new(40.0, 22.0));
        let mut floor = MeshInstance3D::new_alloc();
        floor.set_name("FerretStudioFloor");
        floor.set_mesh(&floor_mesh);
        floor.set_material_override(&floor_mat);
        floor.set_position(Vector3::new(0.0, 0.0, 2.0));
        floor.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        root.add_child(&floor);

        let mut bg_mat = StandardMaterial3D::new_gd();
        bg_mat.set_albedo(Color::from_rgb(0.82, 0.90, 0.96));
        bg_mat.set_shading_mode(ShadingMode::UNSHADED);
        let mut bg_mesh = BoxMesh::new_gd();
        bg_mesh.set_size(Vector3::new(48.0, 28.0, 0.4));
        let mut bg = MeshInstance3D::new_alloc();
        bg.set_name("FerretStudioBackdrop");
        bg.set_mesh(&bg_mesh);
        bg.set_material_override(&bg_mat);
        bg.set_position(Vector3::new(0.0, 10.0, -10.0));
        bg.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        root.add_child(&bg);

        let lights: [(&str, Vector3, Color, f32, f32, bool); 3] = [
            (
                "FerretKey",
                Vector3::new(3.2, 4.2, 5.5),
                Color::from_rgb(1.0, 0.97, 0.93),
                2.30,
                28.0,
                true,
            ),
            (
                "FerretFill",
                Vector3::new(-4.0, 3.0, 5.0),
                Color::from_rgb(0.90, 0.95, 1.0),
                1.45,
                28.0,
                false,
            ),
            (
                "FerretRim",
                Vector3::new(0.0, 3.8, -4.5),
                Color::from_rgb(1.0, 0.97, 0.92),
                1.35,
                26.0,
                false,
            ),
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

        let mut top_shadow_mat = StandardMaterial3D::new_gd();
        top_shadow_mat.set_albedo(Color::from_rgba(0.62, 0.70, 0.78, 0.32));
        top_shadow_mat.set_transparency(Transparency::ALPHA);
        top_shadow_mat.set_shading_mode(ShadingMode::UNSHADED);

        let mut spoon_mat = StandardMaterial3D::new_gd();
        spoon_mat.set_albedo(Color::from_rgb(0.86, 0.89, 0.93));
        spoon_mat.set_metallic(0.88);
        spoon_mat.set_roughness(0.18);

        let mut subject_root = Node3D::new_alloc();
        subject_root.set_name("FerretStudioSubjects");
        root.add_child(&subject_root);

        parent.add_child(&root);
        Self {
            root,
            subject_root,
            top_shadow_mat,
            spoon_mat,
        }
    }

    /// Remove all staged subjects cleanly.
    pub fn clear_subjects(&mut self) {
        let count = self.subject_root.get_child_count();
        for idx in (0..count).rev() {
            if let Some(mut child) = self.subject_root.get_child(idx) {
                self.subject_root.remove_child(&child);
                child.queue_free();
            }
        }
    }

    /// Stage one 2×2 contact sheet matching Reference Sheet 1 or 2 and return `(cam_pos, look_at)`.
    pub fn stage_sheet(
        &mut self,
        sheet_idx: usize,
        assets: &FerretSharedAssets,
    ) -> (Vector3, Vector3) {
        self.clear_subjects();

        let specs: [(FerretShowcasePose, f32, f32, f32); 4] = if sheet_idx == 0 {
            [
                // Sheet 1: Top-Left Curious (facing 3/4 right), Top-Right Sneak (facing 3/4 left)
                (FerretShowcasePose::CuriousStand, -SHEET_HALF_X_M, TOP_ROW_Y_M, 1.15),
                (FerretShowcasePose::SneakProwl, SHEET_HALF_X_M, TOP_ROW_Y_M, -1.15),
                // Sheet 1: Bottom-Left Bounding Leap (facing right), Bottom-Right Play-Bow (facing 3/4 left)
                (FerretShowcasePose::BoundingLeap, -SHEET_HALF_X_M, 0.0, 1.25),
                (FerretShowcasePose::PlayBow, SHEET_HALF_X_M, 0.0, -0.75),
            ]
        } else {
            [
                // Sheet 2: Top-Left Dook Hop (facing 3/4 right), Top-Right Bite Spoon (facing 3/4 left)
                (FerretShowcasePose::DookWarDance, -SHEET_HALF_X_M, TOP_ROW_Y_M, 1.10),
                (FerretShowcasePose::BiteCarry, SHEET_HALF_X_M, TOP_ROW_Y_M, -1.10),
                // Sheet 2: Bottom-Left Sleepy Sploot (facing 3/4 right), Bottom-Right Startled Skid (facing 3/4 left)
                (FerretShowcasePose::SleepySploot, -SHEET_HALF_X_M, 0.0, 0.85),
                (FerretShowcasePose::StartledSkid, SHEET_HALF_X_M, 0.0, -0.95),
            ]
        };

        let mut shadow_disc = CylinderMesh::new_gd();
        shadow_disc.set_top_radius(0.46);
        shadow_disc.set_bottom_radius(0.46);
        shadow_disc.set_height(0.004);
        shadow_disc.set_radial_segments(20);

        for (i, &(pose_kind, x, y, yaw)) in specs.iter().enumerate() {
            let mut rig = FerretRig::new(&mut self.subject_root, &format!("FerretPose{i}"), assets);
            rig.root.set_position(Vector3::new(x, y, 0.0));
            rig.root.set_rotation(Vector3::new(0.0, yaw, 0.0));
            let pose = build_showcase_pose(pose_kind, 0.35);
            rig.apply_pose(&pose);

            // Add the iconic shiny silver spoon for Ref Sheet 2 Top-Right (`BiteCarry`)!
            if pose_kind == FerretShowcasePose::BiteCarry {
                let spoon = build_silver_spoon(&self.spoon_mat);
                rig.mouth_socket.add_child(&spoon);
            }

            if y > 0.1 {
                let mut disc = MeshInstance3D::new_alloc();
                disc.set_mesh(&shadow_disc);
                disc.set_material_override(&self.top_shadow_mat);
                // Place strictly beneath paw soles (`Y = 0.0`) so SneakProwl feet never clip disc.
                disc.set_position(Vector3::new(x, y - 0.014, 0.0));
                disc.set_scale(Vector3::new(1.1, 1.0, 0.55));
                disc.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                self.subject_root.add_child(&disc);
            }
        }

        let look_at = FERRET_STUDIO_ORIGIN + Vector3::new(0.0, 0.84, 0.0);
        let cam_pos = FERRET_STUDIO_ORIGIN + Vector3::new(0.0, 0.98, 5.40);
        (cam_pos, look_at)
    }

    /// Stage a 3-angle macro face & portrait close-up (`front`, `3/4 happy`, `3/4 sneak`) for fine inspection.
    pub fn stage_face_closeup(&mut self, assets: &FerretSharedAssets) -> (Vector3, Vector3) {
        self.clear_subjects();
        let angles: [(FerretShowcasePose, f32, f32); 3] = [
            (FerretShowcasePose::CuriousStand, -0.76, 0.55),
            (FerretShowcasePose::PlayBow, 0.0, 0.05),
            (FerretShowcasePose::SneakProwl, 0.76, -0.55),
        ];
        for (i, &(pose_kind, x, yaw)) in angles.iter().enumerate() {
            let mut rig = FerretRig::new(&mut self.subject_root, &format!("FerretCloseup{i}"), assets);
            rig.root.set_position(Vector3::new(x, 0.0, 0.0));
            rig.root.set_rotation(Vector3::new(0.0, yaw, 0.0));
            rig.apply_pose(&build_showcase_pose(pose_kind, 0.2));
        }

        let look_at = FERRET_STUDIO_ORIGIN + Vector3::new(0.0, 0.44, 0.24);
        let cam_pos = FERRET_STUDIO_ORIGIN + Vector3::new(0.0, 0.56, 2.55);
        (cam_pos, look_at)
    }

    /// Stage a 2×2 locomotion verification sheet (`DiagonalTrot`, `HalfBoundGallop`,
    /// `BellySlide`, `UnderwaterTorpedo`) using the exact canonical live gameplay builders.
    pub fn stage_motion_sheet(&mut self, assets: &FerretSharedAssets) -> (Vector3, Vector3) {
        self.clear_subjects();

        let specs: [(FerretMotionPose, f32, f32, f32, f32); 4] = [
            // Top-Left: Diagonal Trot, Top-Right: Half-Bound Gallop
            (FerretMotionPose::DiagonalTrot, -SHEET_HALF_X_M, TOP_ROW_Y_M, 1.15, 0.28),
            (FerretMotionPose::HalfBoundGallop, SHEET_HALF_X_M, TOP_ROW_Y_M, -1.25, 0.18),
            // Bottom-Left: Belly-Slide, Bottom-Right: Underwater Otter-Torpedo
            (FerretMotionPose::BellySlide, -SHEET_HALF_X_M, 0.0, 1.10, 0.35),
            (FerretMotionPose::UnderwaterTorpedo, SHEET_HALF_X_M, 0.20, -1.15, 0.42),
        ];

        let mut shadow_disc = CylinderMesh::new_gd();
        shadow_disc.set_top_radius(0.46);
        shadow_disc.set_bottom_radius(0.46);
        shadow_disc.set_height(0.004);
        shadow_disc.set_radial_segments(20);

        for (i, &(pose_kind, x, y, yaw, t_sample)) in specs.iter().enumerate() {
            let mut rig =
                FerretRig::new(&mut self.subject_root, &format!("FerretMotion{i}"), assets);
            rig.root.set_position(Vector3::new(x, y, 0.0));
            rig.root.set_rotation(Vector3::new(0.0, yaw, 0.0));
            let pose = build_motion_showcase_pose(pose_kind, t_sample);
            rig.apply_pose(&pose);

            if y > 0.5 {
                let mut disc = MeshInstance3D::new_alloc();
                disc.set_mesh(&shadow_disc);
                disc.set_material_override(&self.top_shadow_mat);
                disc.set_position(Vector3::new(x, y - 0.014, 0.0));
                disc.set_scale(Vector3::new(1.1, 1.0, 0.55));
                disc.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                self.subject_root.add_child(&disc);
            }
        }

        let look_at = FERRET_STUDIO_ORIGIN + Vector3::new(0.0, 0.86, 0.0);
        let cam_pos = FERRET_STUDIO_ORIGIN + Vector3::new(0.0, 1.00, 5.55);
        (cam_pos, look_at)
    }

    /// Detach and free the studio rig once captures complete.
    pub fn shutdown(mut self) {
        self.clear_subjects();
        if let Some(mut parent) = self.root.get_parent() {
            parent.remove_child(&self.root);
        }
        self.root.queue_free();
    }
}

fn build_silver_spoon(mat: &Gd<StandardMaterial3D>) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("StudioSilverSpoon");

    // Clenched horizontally across the ferret's jaws with the shiny bowl sticking cleanly out to the left!
    let mut handle_mesh = BoxMesh::new_gd();
    handle_mesh.set_size(Vector3::new(0.46, 0.015, 0.036));
    let mut handle = MeshInstance3D::new_alloc();
    handle.set_mesh(&handle_mesh);
    handle.set_material_override(mat);
    handle.set_position(Vector3::new(0.05, -0.008, 0.008));
    handle.set_rotation(Vector3::new(0.0, 0.12, 0.04));
    root.add_child(&handle);

    let mut bowl_mesh = SphereMesh::new_gd();
    bowl_mesh.set_radius(0.072);
    bowl_mesh.set_height(0.048);
    let mut bowl = MeshInstance3D::new_alloc();
    bowl.set_mesh(&bowl_mesh);
    bowl.set_material_override(mat);
    bowl.set_position(Vector3::new(0.28, 0.005, -0.02));
    bowl.set_scale(Vector3::new(1.38, 0.42, 0.90));
    root.add_child(&bowl);

    root
}
