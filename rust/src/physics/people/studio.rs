//! Elevated studio lightbox stage for `--capture-people <dir>` visual verification.
//!
//! Renders 5 crisp 2×3 eye-level studio contact sheets (`01_sheet_rural_active.png` ..
//! `05_sheet_kids_cozy.png`) on a seamless pastel sky-blue to warm cream cyclorama gradient
//! matching the 5 user reference sheets.

use crate::physics::people::{
    AnimInputs, AnimLocomotionState, PersonAnimProfile, PersonAnimState, PersonKind, PersonPose,
    SkinnedPersonMesh, apply_pose_to_skeleton, sample_pose, spawn_skinned_person_node,
};
use std::f32::consts::TAU;
use godot::builtin::{
    Color, PackedColorArray, PackedInt32Array, PackedVector2Array, PackedVector3Array, VarArray,
    Variant, Vector2, Vector3,
};
use godot::classes::base_material_3d::{Flags, ShadingMode, Transparency};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, CylinderMesh, MeshInstance3D, Node3D, OmniLight3D, PlaneMesh, StandardMaterial3D,
};
use godot::meta::ToGodot;
use godot::obj::EngineEnum;
use godot::prelude::*;

/// High-altitude world coordinate isolating the people studio from island terrain and props.
pub const PEOPLE_STUDIO_ORIGIN: Vector3 = Vector3::new(0.0, 720.0, 0.0);

/// Telephoto studio camera vertical FOV in degrees for minimal perspective distortion.
pub const PEOPLE_STUDIO_FOV_DEG: f32 = 28.0;

/// Horizontal spacing between the 3 characters in each studio contact-sheet row.
const SHEET_COL_SPACING_M: f32 = 2.25;

/// Vertical shelf elevation for the top row so both rows appear eye-level with clean separation.
const TOP_ROW_Y_M: f32 = 2.02;

/// Canonical filenames for the 5 studio 2×3 contact sheets.
pub const PEOPLE_SHEET_FILENAMES: [&str; PersonKind::SHEET_COUNT] = [
    "01_sheet_rural_active.png",
    "02_sheet_professions.png",
    "03_sheet_everyday.png",
    "04_sheet_neighborhood.png",
    "05_sheet_kids_cozy.png",
];

/// Descriptor for a single GPU-skinned, posed studio character instance.
pub struct StudioPosedSubject<'a> {
    pub kind: PersonKind,
    pub skinned: &'a SkinnedPersonMesh,
    pub pos: Vector3,
    pub yaw_rad: f32,
    pub pose: PersonPose,
}

/// Self-contained Godot studio lightbox attached during `--capture-people` runs.
pub struct PeopleStudioRig {
    root: Gd<Node3D>,
    subject_root: Gd<Node3D>,
    shadow_mat: Gd<StandardMaterial3D>,
}

impl PeopleStudioRig {
    /// Spawn the seamless pastel sky-blue to warm cream cyclorama studio backdrop and softbox
    /// portrait lighting.
    pub fn new(parent: &mut Gd<Node3D>) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("PeopleStudioRig");
        root.set_position(PEOPLE_STUDIO_ORIGIN);

        // Seamless vertical pastel sky-blue -> soft mist -> warm cream cyclorama backdrop
        // (eliminates any hard grey-to-cream horizon cutoff line!).
        let mut bg_mat = StandardMaterial3D::new_gd();
        bg_mat.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        bg_mat.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        bg_mat.set_shading_mode(ShadingMode::UNSHADED);
        let bg_mesh = build_cyclorama_gradient_mesh();
        let mut bg = MeshInstance3D::new_alloc();
        bg.set_name("PeopleStudioCyclorama");
        bg.set_mesh(&bg_mesh);
        bg.set_material_override(&bg_mat);
        bg.set_position(Vector3::new(0.0, 0.0, -10.5));
        bg.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        root.add_child(&bg);

        // Subtle warm cream shadow-catching studio floor strictly under the bottom row.
        let mut floor_mat = StandardMaterial3D::new_gd();
        floor_mat.set_albedo(Color::from_rgba(0.98, 0.96, 0.91, 0.96));
        floor_mat.set_transparency(Transparency::ALPHA);
        floor_mat.set_roughness(0.95);
        floor_mat.set_metallic(0.0);
        let mut floor_mesh = PlaneMesh::new_gd();
        floor_mesh.set_size(Vector2::new(28.0, 6.5));
        let mut floor = MeshInstance3D::new_alloc();
        floor.set_name("PeopleStudioFloor");
        floor.set_mesh(&floor_mesh);
        floor.set_material_override(&floor_mat);
        floor.set_position(Vector3::new(0.0, -0.002, 1.2));
        floor.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        root.add_child(&floor);

        // Soft three-point portrait studio lighting for warm Pixar clay shading and crisp catchlights.
        let lights: [(&str, Vector3, Color, f32, f32, bool); 3] = [
            (
                "PeopleKey",
                Vector3::new(3.2, 6.8, 8.2),
                Color::from_rgb(1.0, 0.99, 0.96),
                2.05,
                38.0,
                false,
            ),
            (
                "PeopleFill",
                Vector3::new(-5.2, 4.4, 7.6),
                Color::from_rgb(0.92, 0.96, 1.0),
                1.55,
                38.0,
                false,
            ),
            (
                "PeopleRim",
                Vector3::new(0.0, 5.2, -5.5),
                Color::from_rgb(0.98, 0.99, 1.0),
                1.15,
                34.0,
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

        // Soft neutral studio contact shadow directly under every character's shoes (both rows).
        let mut shadow_mat = StandardMaterial3D::new_gd();
        shadow_mat.set_albedo(Color::from_rgba(0.60, 0.66, 0.72, 0.30));
        shadow_mat.set_transparency(Transparency::ALPHA);
        shadow_mat.set_shading_mode(ShadingMode::UNSHADED);

        let mut subject_root = Node3D::new_alloc();
        subject_root.set_name("PeopleStudioSubjects");
        root.add_child(&subject_root);

        parent.add_child(&root);
        Self {
            root,
            subject_root,
            shadow_mat,
        }
    }

    /// Remove all currently staged character instances from the studio.
    pub fn clear_subjects(&mut self) {
        if !self.subject_root.is_instance_valid() {
            return;
        }
        let count = self.subject_root.get_child_count();
        for idx in (0..count).rev() {
            if let Some(mut child) = self.subject_root.get_child(idx) {
                self.subject_root.remove_child(&child);
                child.queue_free();
            }
        }
    }

    /// Stage a 2×3 eye-level studio contact sheet matching the layout of the 5 user reference sheets
    /// (indices 0..3 across the top row left-to-right, indices 3..6 across the bottom row
    /// left-to-right) and return `(cam_pos, look_at)`.
    pub fn stage_contact_sheet(
        &mut self,
        entries: &[(PersonKind, &Gd<ArrayMesh>); 6],
    ) -> (Vector3, Vector3) {
        self.clear_subjects();

        let mut shadow_disc = CylinderMesh::new_gd();
        shadow_disc.set_top_radius(0.38);
        shadow_disc.set_bottom_radius(0.38);
        shadow_disc.set_height(0.008);
        shadow_disc.set_radial_segments(22);

        for (idx, &(kind, mesh)) in entries.iter().enumerate() {
            let row = idx / 3; // 0 = top row, 1 = bottom row
            let col = idx % 3; // 0 = screen-left (-X), 1 = center (0), 2 = screen-right (+X)
            let x = (col as f32 - 1.0) * SHEET_COL_SPACING_M;
            let y = if row == 0 { TOP_ROW_Y_M } else { 0.0 };

            let mut mi = MeshInstance3D::new_alloc();
            mi.set_name(kind.slug());
            mi.set_mesh(mesh);
            mi.set_position(Vector3::new(x, y, 0.0));
            // Characters face +Z straight toward the camera at +Z so every gesture & held prop
            // aligns 1:1 with the reference sheet (char LEFT = +X = screen-right).
            mi.set_rotation(Vector3::ZERO);
            mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            self.subject_root.add_child(&mi);

            // Soft centered studio contact shadow under every character's shoes (matches refs!).
            let mut disc = MeshInstance3D::new_alloc();
            disc.set_name(&format!("{}_shadow", kind.slug()));
            disc.set_mesh(&shadow_disc);
            disc.set_material_override(&self.shadow_mat);
            disc.set_position(Vector3::new(x, y + 0.002, 0.0));
            disc.set_scale(Vector3::new(1.0, 1.0, 0.52));
            disc.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            self.subject_root.add_child(&disc);
        }

        let look_at = PEOPLE_STUDIO_ORIGIN + Vector3::new(0.0, 1.78, 0.0);
        let cam_pos = PEOPLE_STUDIO_ORIGIN + Vector3::new(0.0, 2.02, 8.45);
        (cam_pos, look_at)
    }

    /// Stage an arbitrary list of live GPU-skinned characters posed via `apply_pose_to_skeleton`
    /// with studio contact shadows beneath each subject.
    pub fn stage_posed_subjects(&mut self, subjects: &[StudioPosedSubject<'_>]) {
        self.clear_subjects();

        let mut shadow_disc = CylinderMesh::new_gd();
        shadow_disc.set_top_radius(0.38);
        shadow_disc.set_bottom_radius(0.38);
        shadow_disc.set_height(0.008);
        shadow_disc.set_radial_segments(22);

        for (idx, subj) in subjects.iter().enumerate() {
            let mut nodes = spawn_skinned_person_node(
                &subj.skinned.mesh,
                &subj.skinned.skin,
                &subj.skinned.skeleton_spec,
            );
            nodes.root.set_name(&format!("{}_{idx}", subj.kind.slug()));
            nodes.root.set_position(subj.pos);
            nodes.root.set_rotation(Vector3::new(0.0, subj.yaw_rad, 0.0));
            nodes
                .mesh_instance
                .set_cast_shadows_setting(ShadowCastingSetting::OFF);
            apply_pose_to_skeleton(
                &mut nodes.skeleton,
                &subj.skinned.skeleton_spec,
                subj.pose.hips_offset_m,
                &subj.pose.bone_rotations,
            );
            self.subject_root.add_child(&nodes.root);

            let mut disc = MeshInstance3D::new_alloc();
            disc.set_name(&format!("{}_{idx}_shadow", subj.kind.slug()));
            disc.set_mesh(&shadow_disc);
            disc.set_material_override(&self.shadow_mat);
            disc.set_position(Vector3::new(subj.pos.x, subj.pos.y + 0.002, subj.pos.z));
            disc.set_scale(Vector3::new(1.0, 1.0, 0.52));
            disc.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            self.subject_root.add_child(&disc);
        }
    }

    /// Stage `01_walk_cycle_strip.png`: 5 side-3/4 walk-cycle phase keyframes (`0.0`, `0.25*TAU`,
    /// `0.50*TAU`, `0.75*TAU`, `0.90*TAU`) across 2 rows (`OrchardFarmer` top, `OfficeCommuter`
    /// bottom) and return `(cam_pos, look_at)`.
    pub fn stage_walk_cycle_strip<'a>(
        &mut self,
        top_kind: PersonKind,
        top_skinned: &'a SkinnedPersonMesh,
        bot_kind: PersonKind,
        bot_skinned: &'a SkinnedPersonMesh,
    ) -> (Vector3, Vector3) {
        let phases: [f32; 5] = [0.0, 0.25 * TAU, 0.50 * TAU, 0.75 * TAU, 0.90 * TAU];
        let col_spacing_m = 1.80_f32;
        let side_yaw_rad = 0.96_f32;
        let top_prof = PersonAnimProfile::for_kind(top_kind);
        let bot_prof = PersonAnimProfile::for_kind(bot_kind);

        let mut subjects = Vec::with_capacity(10);
        for (col, &phase) in phases.iter().enumerate() {
            let x = (col as f32 - 2.0) * col_spacing_m;
            subjects.push(StudioPosedSubject {
                kind: top_kind,
                skinned: top_skinned,
                pos: Vector3::new(x, TOP_ROW_Y_M, 0.0),
                yaw_rad: side_yaw_rad,
                pose: sample_pose(&top_prof, AnimLocomotionState::Walk, phase, 0.4),
            });
            subjects.push(StudioPosedSubject {
                kind: bot_kind,
                skinned: bot_skinned,
                pos: Vector3::new(x, 0.0, 0.0),
                yaw_rad: side_yaw_rad,
                pose: sample_pose(&bot_prof, AnimLocomotionState::Walk, phase, 0.4),
            });
        }
        self.stage_posed_subjects(&subjects);

        let look_at = PEOPLE_STUDIO_ORIGIN + Vector3::new(0.0, 1.78, 0.0);
        let cam_pos = PEOPLE_STUDIO_ORIGIN + Vector3::new(0.0, 1.98, 11.10);
        (cam_pos, look_at)
    }

    /// Stage `02_jog_and_panic_poses.png`: side-3/4 2×3 studio grid with Top row in athletic
    /// `Jog` (`TealJogger`, `SkaterBoy`, `ParkRanger`) and Bottom row in `Panic` flee
    /// (`PoliceOfficer`, `YellowRaincoatGirl`, `DinoOnesieKid`).
    pub fn stage_jog_and_panic_sheet<'a>(
        &mut self,
        jog_entries: &[(PersonKind, &'a SkinnedPersonMesh); 3],
        panic_entries: &[(PersonKind, &'a SkinnedPersonMesh); 3],
    ) -> (Vector3, Vector3) {
        let side_yaw_rad = 0.84_f32;
        let jog_phases: [f32; 3] = [0.22 * TAU, 0.72 * TAU, 0.30 * TAU];
        let panic_phases: [f32; 3] = [0.25 * TAU, 0.75 * TAU, 0.20 * TAU];

        let mut subjects = Vec::with_capacity(6);
        for (col, &(kind, skinned)) in jog_entries.iter().enumerate() {
            let x = (col as f32 - 1.0) * SHEET_COL_SPACING_M;
            let prof = PersonAnimProfile::for_kind(kind);
            subjects.push(StudioPosedSubject {
                kind,
                skinned,
                pos: Vector3::new(x, TOP_ROW_Y_M, 0.0),
                yaw_rad: side_yaw_rad,
                pose: sample_pose(&prof, AnimLocomotionState::Jog, jog_phases[col], 0.6),
            });
        }
        for (col, &(kind, skinned)) in panic_entries.iter().enumerate() {
            let x = (col as f32 - 1.0) * SHEET_COL_SPACING_M;
            let prof = PersonAnimProfile::for_kind(kind);
            subjects.push(StudioPosedSubject {
                kind,
                skinned,
                pos: Vector3::new(x, 0.0, 0.0),
                yaw_rad: side_yaw_rad,
                pose: sample_pose(&prof, AnimLocomotionState::Panic, panic_phases[col], 0.6),
            });
        }
        self.stage_posed_subjects(&subjects);

        let look_at = PEOPLE_STUDIO_ORIGIN + Vector3::new(0.0, 1.78, 0.0);
        let cam_pos = PEOPLE_STUDIO_ORIGIN + Vector3::new(0.0, 2.02, 8.75);
        (cam_pos, look_at)
    }

    /// Stage `03_idle_gestures_and_waves.png`: front-facing 2×3 studio grid showcasing 6 peak
    /// animated idle gestures with lively head look-at turns.
    pub fn stage_idle_gestures_sheet<'a>(
        &mut self,
        entries: &[(PersonKind, &'a SkinnedPersonMesh); 6],
    ) -> (Vector3, Vector3) {
        // Curated peak idle times + playful look-at angles for each of the 6 showcase slots
        // (VarsityJacketTeen keeps head centered on his soda straw during SipSodaLeft).
        let look_targets: [(f32, f32, f32, usize); 6] = [
            (0.32, 0.08, 0.90, 42),  // GardenGrandma waving + friendly glance left
            (-0.28, -0.06, 0.90, 36), // SuperheroCapeKid heroic fist pump
            (0.0, 0.0, 0.0, 54),     // VarsityJacketTeen sipping soda cleanly aligned to mouth
            (-0.30, 0.12, 0.90, 48), // TeddyBearToddler cradling bear
            (0.26, 0.06, 0.90, 40),  // Chef bobbing spatula
            (-0.24, 0.10, 0.90, 44), // BraidsBookwormGirl cradling books
        ];

        let mut subjects = Vec::with_capacity(6);
        for (idx, &(kind, skinned)) in entries.iter().enumerate() {
            let row = idx / 3;
            let col = idx % 3;
            let x = (col as f32 - 1.0) * SHEET_COL_SPACING_M;
            let y = if row == 0 { TOP_ROW_Y_M } else { 0.0 };
            let (look_yaw, look_pitch, look_weight, steps) = look_targets[idx];
            let prof = PersonAnimProfile::for_kind(kind);
            let mut anim =
                PersonAnimState::new_in_state((idx as u32 + 1) * 17, AnimLocomotionState::Idle);
            let mut pose = PersonPose::default();
            for _ in 0..steps {
                pose = anim.step(
                    &prof,
                    &AnimInputs {
                        dt_secs: 1.0 / 60.0,
                        state: AnimLocomotionState::Idle,
                        speed_mps: 0.0,
                        look_target_yaw_rad: look_yaw,
                        look_target_pitch_rad: look_pitch,
                        look_target_weight: look_weight,
                    },
                );
            }
            subjects.push(StudioPosedSubject {
                kind,
                skinned,
                pos: Vector3::new(x, y, 0.0),
                yaw_rad: 0.0,
                pose,
            });
        }
        self.stage_posed_subjects(&subjects);

        let look_at = PEOPLE_STUDIO_ORIGIN + Vector3::new(0.0, 1.78, 0.0);
        let cam_pos = PEOPLE_STUDIO_ORIGIN + Vector3::new(0.0, 2.02, 8.45);
        (cam_pos, look_at)
    }

    /// Detach and free the studio rig once captures complete.
    pub fn shutdown(mut self) {
        self.clear_subjects();
        if self.root.is_instance_valid() {
            if let Some(mut parent) = self.root.get_parent() {
                parent.remove_child(&self.root);
            }
            self.root.queue_free();
        }
    }
}

/// Build a smooth multi-band vertical pastel sky-blue to warm cream cyclorama backdrop mesh
/// facing `+Z` (Godot CW winding, perceptual sRGB colors converted to linear).
fn build_cyclorama_gradient_mesh() -> Gd<ArrayMesh> {
    // Vertical stops (y_m, sRGB color): dreamy sky-blue at top -> airy horizon -> warm cream floor.
    let stops: [(f32, [f32; 3]); 6] = [
        (-4.0, [0.97, 0.95, 0.89]),
        (0.2, [0.98, 0.96, 0.91]),
        (1.6, [0.96, 0.96, 0.94]),
        (2.5, [0.89, 0.94, 0.98]),
        (4.2, [0.81, 0.90, 0.97]),
        (8.0, [0.76, 0.88, 0.96]),
    ];
    let hw = 24.0_f32;
    let mut verts = Vec::with_capacity(stops.len() * 2);
    let mut norms = Vec::with_capacity(stops.len() * 2);
    let mut uvs = Vec::with_capacity(stops.len() * 2);
    let mut cols = Vec::with_capacity(stops.len() * 2);
    let mut indices = Vec::with_capacity((stops.len() - 1) * 6);

    for (row, &(y, rgb)) in stops.iter().enumerate() {
        let v = row as f32 / (stops.len() - 1) as f32;
        let lin = Color::from_rgb(rgb[0], rgb[1], rgb[2]).srgb_to_linear();
        verts.push(Vector3::new(-hw, y, 0.0));
        verts.push(Vector3::new(hw, y, 0.0));
        norms.push(Vector3::new(0.0, 0.0, 1.0));
        norms.push(Vector3::new(0.0, 0.0, 1.0));
        uvs.push(Vector2::new(0.0, v));
        uvs.push(Vector2::new(1.0, v));
        cols.push(lin);
        cols.push(lin);
    }
    for row in 0..(stops.len() - 1) {
        let bl = (row * 2) as i32;
        let br = bl + 1;
        let tl = bl + 2;
        let tr = bl + 3;
        // Facing +Z in Godot CW winding: (bl, tl, tr), (bl, tr, br)
        indices.extend_from_slice(&[bl, tl, tr, bl, tr, br]);
    }

    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(
        ArrayType::VERTEX.ord() as usize,
        &PackedVector3Array::from(verts.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::NORMAL.ord() as usize,
        &PackedVector3Array::from(norms.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::TEX_UV.ord() as usize,
        &PackedVector2Array::from(uvs.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::COLOR.ord() as usize,
        &PackedColorArray::from(cols.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(indices.as_slice()).to_variant(),
    );
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh
}
