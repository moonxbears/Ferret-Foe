//! Thin GDExtension bridge constructing the 26-bone `Skeleton3D` ferret rig, multi-shell
//! plush fur `ShaderMaterial` chain, shell-free eyelid/brow fur material, custom sclera/iris
//! `ShaderMaterial`s, moist nose material, `BoneAttachment3D` gear sockets, and zero-allocation
//! per-frame pose, fur-FX, ragdoll-limb flail, and facial expression updates.

use crate::physics::godot_math::{
    is_finite_vec3, safe_basis_inverse, safe_basis_quaternion, safe_orthonormalized,
};
use crate::player::ferret::mesh::{
    BROW_LOCAL_POS_M, EYE_LOCAL_POS_M, EYE_RADIUS_M, FerretBodyMeshSet, FerretVisualMeshes,
    SkinnedMeshBuffer, build_ferret_visual_meshes,
};
use crate::player::ferret::skeleton::{BONE_COUNT, FerretBone, FerretFacePose, FerretPose, Quat};
use crate::world::mesh_batch::MeshBuffer;
use godot::builtin::{
    Aabb, Basis, Color, NodePath, PackedColorArray, PackedFloat32Array, PackedInt32Array,
    PackedVector2Array, PackedVector3Array, Quaternion, Transform3D, VarArray, Variant, Vector2,
    Vector3,
};
use godot::classes::base_material_3d::{Feature, Flags};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, BoneAttachment3D, Material, MeshInstance3D, Node3D, ResourceLoader, Shader,
    ShaderMaterial, Skeleton3D, StandardMaterial3D,
};
use godot::meta::ToGodot;
use godot::obj::{EngineEnum, Gd, NewAlloc, NewGd, Singleton};
use std::f32::consts::PI;

/// Canonical shader path for the stylized matte-velvet base ferret fur material.
pub const FERRET_FUR_SHADER_PATH: &str = "res://shaders/ferret_fur.gdshader";
/// Canonical shader path for the 3D plush fur shell passes chained via `Material.next_pass`.
pub const FERRET_FUR_SHELL_SHADER_PATH: &str = "res://shaders/ferret_fur_shell.gdshader";
/// Canonical shader path for the custom sclera and radial-iris ferret eye material.
pub const FERRET_EYE_SHADER_PATH: &str = "res://shaders/ferret_eye.gdshader";

const FUR_SHELL_COUNT: usize = 5;
const FUR_SHELL_LENGTH_M: f32 = 0.020;
const FUR_FX_EPSILON: f32 = 1.0e-3;
const POSE_DELTA_EPS: f32 = 1.0e-5;
const FACE_POSE_EPS: f32 = 1.0e-4;

const EYE_OUTWARD_YAW_RAD: f32 = 0.16;
const BROW_OUTWARD_YAW_RAD: f32 = 0.18;
const WHISKER_ANCHOR_X_M: f32 = 0.046;
const WHISKER_ANCHOR_Y_M: f32 = -0.032;
const WHISKER_ANCHOR_Z_M: f32 = 0.172;
const NOSE_SOCKET_OFFSET_Y_M: f32 = 0.014;
const NOSE_SOCKET_OFFSET_Z_M: f32 = 0.020;

const RAGDOLL_FLAIL_START_MPS: f32 = 1.8;
const RAGDOLL_FLAIL_SPAN_MPS: f32 = 5.5;
const RAGDOLL_DIZZY_START_MPS: f32 = 5.5;
const RAGDOLL_DIZZY_SPAN_MPS: f32 = 6.5;

/// Shared reusable GPU assets (materials + sculpted meshes) for `FerretRig` instances
/// (reused by both the live player ferret and `FerretStudioRig` showcase sheets).
#[derive(Clone)]
pub struct FerretSharedAssets {
    pub fur_mat: Gd<Material>,
    pub eyelid_fur_mat: Gd<Material>,
    pub eye_sclera_mat: Gd<Material>,
    pub eye_iris_mat: Gd<Material>,
    pub nose_tongue_mat: Gd<Material>,
    pub matte_detail_mat: Gd<Material>,
    fur_shader: Option<Gd<Shader>>,
    fur_shell_shader: Option<Gd<Shader>>,
    pub body_mesh: Gd<ArrayMesh>,
    pub eyeball_mesh: Gd<ArrayMesh>,
    pub iris_cap_mesh: Gd<ArrayMesh>,
    pub upper_lid_mesh: Gd<ArrayMesh>,
    pub lower_lid_mesh: Gd<ArrayMesh>,
    pub brow_l_mesh: Gd<ArrayMesh>,
    pub brow_r_mesh: Gd<ArrayMesh>,
    pub smile_seam_mesh: Gd<ArrayMesh>,
    pub whiskers_l_mesh: Gd<ArrayMesh>,
    pub whiskers_r_mesh: Gd<ArrayMesh>,
}

impl FerretSharedAssets {
    /// Build all stylized ferret materials and convert the pure-Rust sculpted meshes into `ArrayMesh`es.
    pub fn new() -> Self {
        let fur_shader = load_shader(FERRET_FUR_SHADER_PATH);
        let fur_shell_shader = load_shader(FERRET_FUR_SHELL_SHADER_PATH);
        let eye_shader = load_shader(FERRET_EYE_SHADER_PATH);

        let (fur_mat, eyelid_fur_mat, _) =
            build_fur_material_set(fur_shader.as_ref(), fur_shell_shader.as_ref());
        let eye_sclera_mat = build_eye_material(eye_shader.as_ref(), 0);
        let eye_iris_mat = build_eye_material(eye_shader.as_ref(), 1);

        let mut nose_tongue = StandardMaterial3D::new_gd();
        nose_tongue.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        nose_tongue.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        nose_tongue.set_roughness(0.28);
        nose_tongue.set_metallic(0.0);
        nose_tongue.set_specular(0.56);
        nose_tongue.set_feature(Feature::CLEARCOAT, true);
        nose_tongue.set_clearcoat(0.30);
        nose_tongue.set_clearcoat_roughness(0.18);

        let mut matte_detail = StandardMaterial3D::new_gd();
        matte_detail.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        matte_detail.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        matte_detail.set_roughness(0.62);
        matte_detail.set_metallic(0.0);
        matte_detail.set_specular(0.28);

        let nose_tongue_mat: Gd<Material> = nose_tongue.upcast();
        let matte_detail_mat: Gd<Material> = matte_detail.upcast();

        let meshes: FerretVisualMeshes = build_ferret_visual_meshes();
        let body_mesh = build_skinned_body_array_mesh(
            &meshes.body,
            &fur_mat,
            &nose_tongue_mat,
            &matte_detail_mat,
        );

        let eyeball_mesh = build_unskinned_array_mesh(&meshes.face.eyeball_sclera, &eye_sclera_mat);
        let iris_cap_mesh = build_unskinned_array_mesh(&meshes.face.iris_pupil_cap, &eye_iris_mat);
        // Eyelids and brows use the shell-free fur material so shells never obscure eyeballs.
        let upper_lid_mesh =
            build_unskinned_array_mesh(&meshes.face.upper_eyelid, &eyelid_fur_mat);
        let lower_lid_mesh =
            build_unskinned_array_mesh(&meshes.face.lower_eyelid, &eyelid_fur_mat);
        let brow_l_mesh = build_unskinned_array_mesh(&meshes.face.eyebrow_l, &eyelid_fur_mat);
        let brow_r_mesh = build_unskinned_array_mesh(&meshes.face.eyebrow_r, &eyelid_fur_mat);
        let smile_seam_mesh = build_unskinned_array_mesh(&meshes.face.smile_seam, &matte_detail_mat);
        let whiskers_l_mesh = build_unskinned_array_mesh(&meshes.face.whiskers_l, &matte_detail_mat);
        let whiskers_r_mesh = build_unskinned_array_mesh(&meshes.face.whiskers_r, &matte_detail_mat);

        Self {
            fur_mat,
            eyelid_fur_mat,
            eye_sclera_mat,
            eye_iris_mat,
            nose_tongue_mat,
            matte_detail_mat,
            fur_shader,
            fur_shell_shader,
            body_mesh,
            eyeball_mesh,
            iris_cap_mesh,
            upper_lid_mesh,
            lower_lid_mesh,
            brow_l_mesh,
            brow_r_mesh,
            smile_seam_mesh,
            whiskers_l_mesh,
            whiskers_r_mesh,
        }
    }

    /// Materials to prewarm during startup shader compilation.
    pub fn materials_for_prewarm(&self) -> [(&'static str, &Gd<Material>, bool); 6] {
        [
            ("ferret_fur", &self.fur_mat, true),
            ("ferret_eyelid_fur", &self.eyelid_fur_mat, false),
            ("ferret_eye_sclera", &self.eye_sclera_mat, false),
            ("ferret_eye_iris", &self.eye_iris_mat, false),
            ("ferret_nose_tongue", &self.nose_tongue_mat, false),
            ("ferret_matte_detail", &self.matte_detail_mat, false),
        ]
    }
}

impl Default for FerretSharedAssets {
    fn default() -> Self {
        Self::new()
    }
}

struct EyeRigNodes {
    side: f32,
    iris_gaze_pivot: Gd<Node3D>,
    iris_cap: Gd<MeshInstance3D>,
    lid_tilt_pivot: Gd<Node3D>,
    upper_lid: Gd<MeshInstance3D>,
    lower_lid: Gd<MeshInstance3D>,
    brow: Gd<MeshInstance3D>,
}

struct FurFxMaterials {
    base: Gd<ShaderMaterial>,
    shells: [Gd<ShaderMaterial>; FUR_SHELL_COUNT],
    eyelid: Gd<ShaderMaterial>,
    active_shell_count: usize,
}

/// Live articulated 26-bone Godot ferret rig with expressive facial controls, per-rig fur FX
/// (`wetness`, `shake_amp`) across all chained shell passes, and gear sockets.
pub struct FerretRig {
    pub root: Gd<Node3D>,
    pub skeleton: Gd<Skeleton3D>,
    pub head_socket: Gd<Node3D>,
    pub face_socket: Gd<Node3D>,
    pub mouth_socket: Gd<Node3D>,
    pub nose_socket: Gd<Node3D>,
    pub back_socket: Gd<Node3D>,
    pub hand_socket: Gd<Node3D>,
    pub paw_sockets: [Gd<Node3D>; 4],
    eyes: [EyeRigNodes; 2],
    smile_seam: Gd<MeshInstance3D>,
    whiskers_l: Gd<MeshInstance3D>,
    whiskers_r: Gd<MeshInstance3D>,
    fur_fx_mats: Option<FurFxMaterials>,
    fur_wetness: f32,
    fur_shake_amp: f32,
    bone_pos_nonrest: [bool; BONE_COUNT],
    bone_scale_nonunit: [bool; BONE_COUNT],
    last_face_pose: Option<FerretFacePose>,
}

impl FerretRig {
    /// Instantiate a complete skinned ferret rig under `parent` reusing `assets`.
    pub fn new(parent: &mut Gd<Node3D>, name: &str, assets: &FerretSharedAssets) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name(name);

        let mut skeleton = Skeleton3D::new_alloc();
        skeleton.set_name("FerretSkeleton");
        for bone in FerretBone::ALL {
            let idx = skeleton.add_bone(bone.name());
            if let Some(p) = bone.parent() {
                skeleton.set_bone_parent(idx, p.idx() as i32);
            }
            let lp = bone.rest_local_pos_m();
            skeleton.set_bone_rest(
                idx,
                Transform3D::new(Basis::IDENTITY, Vector3::new(lp[0], lp[1], lp[2])),
            );
        }
        skeleton.reset_bone_poses();
        root.add_child(&skeleton);

        // Give each rig its own lightweight ShaderMaterial instances sharing the cached Shader RIDs
        // so `set_fur_fx` updates chained `next_pass` shells reliably without leaking across rigs.
        let (rig_fur_mat, rig_eyelid_mat, fur_fx_mats) =
            build_fur_material_set(assets.fur_shader.as_ref(), assets.fur_shell_shader.as_ref());

        let mut body_mi = MeshInstance3D::new_alloc();
        body_mi.set_name("FerretBodyMesh");
        body_mi.set_mesh(&assets.body_mesh);
        body_mi.set_surface_override_material(0, &rig_fur_mat);
        body_mi.set_cast_shadows_setting(ShadowCastingSetting::ON);
        body_mi.set_custom_aabb(Aabb::new(
            Vector3::new(-1.1, -0.4, -1.3),
            Vector3::new(2.2, 1.8, 2.4),
        ));
        skeleton.add_child(&body_mi);
        if let Some(skin) = skeleton.create_skin_from_rest_transforms() {
            body_mi.set_skin(&skin);
            body_mi.set_skeleton_path(&NodePath::from(".."));
        } else {
            godot::global::godot_error!("Failed to build Skin from FerretSkeleton rest transforms");
        }

        // Head BoneAttachment3D hosts facial expressions, hats, and mouth-held props.
        let mut head_attach = make_bone_attachment(&mut skeleton, "HeadAttach", FerretBone::Head);
        let eye_l = build_eye_rig(&mut head_attach, 1.0, assets, &rig_eyelid_mat);
        let eye_r = build_eye_rig(&mut head_attach, -1.0, assets, &rig_eyelid_mat);

        let mut smile_seam = MeshInstance3D::new_alloc();
        smile_seam.set_name("SmileSeam");
        smile_seam.set_mesh(&assets.smile_seam_mesh);
        smile_seam.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        head_attach.add_child(&smile_seam);

        let mut whiskers_l = MeshInstance3D::new_alloc();
        whiskers_l.set_name("WhiskersL");
        whiskers_l.set_mesh(&assets.whiskers_l_mesh);
        whiskers_l.set_position(Vector3::new(
            WHISKER_ANCHOR_X_M,
            WHISKER_ANCHOR_Y_M,
            WHISKER_ANCHOR_Z_M,
        ));
        whiskers_l.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        head_attach.add_child(&whiskers_l);

        let mut whiskers_r = MeshInstance3D::new_alloc();
        whiskers_r.set_name("WhiskersR");
        whiskers_r.set_mesh(&assets.whiskers_r_mesh);
        whiskers_r.set_position(Vector3::new(
            -WHISKER_ANCHOR_X_M,
            WHISKER_ANCHOR_Y_M,
            WHISKER_ANCHOR_Z_M,
        ));
        whiskers_r.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        head_attach.add_child(&whiskers_r);

        // Hat socket sits cleanly atop the ferret's brown crown between the rounded ears.
        let mut head_socket = Node3D::new_alloc();
        head_socket.set_name("HeadSocket");
        head_socket.set_position(Vector3::new(0.0, 0.132, -0.004));
        head_attach.add_child(&head_socket);

        // Face socket sits cleanly across the eyes and snout bridge for glasses, visors, and masks.
        let mut face_socket = Node3D::new_alloc();
        face_socket.set_name("FaceSocket");
        face_socket.set_position(Vector3::new(0.0, 0.022, 0.136));
        head_attach.add_child(&face_socket);

        // Mouth socket sits right between the upper/lower fangs for biting props & studio spoon.
        let mut mouth_socket = Node3D::new_alloc();
        mouth_socket.set_name("MouthSocket");
        mouth_socket.set_position(Vector3::new(0.0, -0.062, 0.158));
        head_attach.add_child(&mouth_socket);

        // Nose socket sits at the snout tip for story stickers, lint, and sniff VFX anchors.
        let mut nose_socket = Node3D::new_alloc();
        nose_socket.set_name("NoseSocket");
        nose_socket.set_position(Vector3::new(
            0.0,
            WHISKER_ANCHOR_Y_M + NOSE_SOCKET_OFFSET_Y_M,
            WHISKER_ANCHOR_Z_M + NOSE_SOCKET_OFFSET_Z_M,
        ));
        head_attach.add_child(&nose_socket);

        // Chest BoneAttachment3D hosts Soda Jetpack (`BackSocket`) and Golden Ladle (`HandSocket`).
        let mut chest_attach = make_bone_attachment(&mut skeleton, "ChestAttach", FerretBone::Chest);
        let mut back_socket = Node3D::new_alloc();
        back_socket.set_name("BackSocket");
        back_socket.set_position(Vector3::new(0.0, 0.165, -0.10));
        back_socket.set_rotation(Vector3::new(-0.32, 0.0, 0.0));
        chest_attach.add_child(&back_socket);

        let mut hand_socket = Node3D::new_alloc();
        hand_socket.set_name("HandSocket");
        hand_socket.set_position(Vector3::new(-0.175, 0.02, 0.10));
        chest_attach.add_child(&hand_socket);

        // 4 Paw BoneAttachment3D sockets for Roller Skates (`FL`, `FR`, `RL`, `RR`).
        let paw_bone_order = [
            ("FrontPawLAttach", FerretBone::FrontPawL),
            ("FrontPawRAttach", FerretBone::FrontPawR),
            ("RearPawLAttach", FerretBone::RearPawL),
            ("RearPawRAttach", FerretBone::RearPawR),
        ];
        let mut paw_sockets_vec = Vec::with_capacity(4);
        for (i, (aname, bone)) in paw_bone_order.iter().enumerate() {
            let mut pa = make_bone_attachment(&mut skeleton, aname, *bone);
            let mut sock = Node3D::new_alloc();
            sock.set_name(&format!("PawSocket{i}"));
            sock.set_position(Vector3::new(0.0, -0.045, 0.025));
            pa.add_child(&sock);
            paw_sockets_vec.push(sock);
        }
        let paw_sockets = [
            paw_sockets_vec[0].clone(),
            paw_sockets_vec[1].clone(),
            paw_sockets_vec[2].clone(),
            paw_sockets_vec[3].clone(),
        ];

        parent.add_child(&root);

        let mut rig = Self {
            root,
            skeleton,
            head_socket,
            face_socket,
            mouth_socket,
            nose_socket,
            back_socket,
            hand_socket,
            paw_sockets,
            eyes: [eye_l, eye_r],
            smile_seam,
            whiskers_l,
            whiskers_r,
            fur_fx_mats,
            fur_wetness: 0.0,
            fur_shake_amp: 0.0,
            bone_pos_nonrest: [true; BONE_COUNT],
            bone_scale_nonunit: [true; BONE_COUNT],
            last_face_pose: None,
        };
        rig.apply_pose(&FerretPose::rest());
        rig
    }

    /// Adjust active plush fur shell passes (`1..=5`) to trade shell overdraw on mobile GPUs.
    pub fn set_fur_shell_count(&mut self, count: usize) {
        let clamped = count.clamp(1, FUR_SHELL_COUNT);
        let Some(mats) = &mut self.fur_fx_mats else {
            return;
        };
        if mats.active_shell_count == clamped {
            return;
        }
        mats.active_shell_count = clamped;
        let count_var = (clamped as i32).to_variant();
        let shell_clones: [Gd<ShaderMaterial>; FUR_SHELL_COUNT] =
            std::array::from_fn(|i| mats.shells[i].clone());
        for (i, shell) in mats.shells.iter_mut().enumerate() {
            if i < clamped {
                shell.set_shader_parameter("shell_count", &count_var);
                if i + 1 < clamped {
                    let next: Gd<Material> = shell_clones[i + 1].clone().upcast();
                    shell.set_next_pass(&next);
                } else {
                    shell.set_next_pass(Gd::<Material>::null_arg());
                }
            } else {
                shell.set_next_pass(Gd::<Material>::null_arg());
            }
        }
        let first_shell: Gd<Material> = mats.shells[0].clone().upcast();
        mats.base.set_next_pass(&first_shell);
    }

    /// Update per-rig wet-fur darkening/clumping and helical shake-off flutter across base fur,
    /// shell passes, and shell-free eyelids. Zero-alloc and NaN-safe; defaults to `(0.0, 0.0)`.
    pub fn set_fur_fx(&mut self, wetness: f32, shake_amp: f32) {
        let w = sanitize_unit(wetness);
        let s = sanitize_unit(shake_amp);
        let wet_changed = (w - self.fur_wetness).abs() > FUR_FX_EPSILON;
        let shake_changed = (s - self.fur_shake_amp).abs() > FUR_FX_EPSILON;
        if !wet_changed && !shake_changed {
            return;
        }
        self.fur_wetness = w;
        self.fur_shake_amp = s;
        let Some(mats) = &mut self.fur_fx_mats else {
            return;
        };
        if wet_changed {
            let w_var = w.to_variant();
            mats.base.set_shader_parameter("wetness", &w_var);
            mats.eyelid.set_shader_parameter("wetness", &w_var);
            for shell in &mut mats.shells {
                shell.set_shader_parameter("wetness", &w_var);
            }
        }
        if shake_changed {
            let s_var = s.to_variant();
            for shell in &mut mats.shells {
                shell.set_shader_parameter("shake_amp", &s_var);
            }
        }
    }

    /// Apply a complete 26-bone + facial expression [`FerretPose`] in O(1) with zero allocations.
    pub fn apply_pose(&mut self, pose: &FerretPose) {
        if !self.skeleton.is_instance_valid() {
            return;
        }
        for bone in FerretBone::ALL {
            let i = bone.idx();
            let rest = bone.rest_local_pos_m();
            let dp = pose.delta_pos_m[i];
            let q = pose.rot[i];
            let s = pose.scale[i];

            let pos_nonrest = dp[0].abs() > POSE_DELTA_EPS
                || dp[1].abs() > POSE_DELTA_EPS
                || dp[2].abs() > POSE_DELTA_EPS;
            if pos_nonrest || self.bone_pos_nonrest[i] {
                self.skeleton.set_bone_pose_position(
                    i as i32,
                    Vector3::new(rest[0] + dp[0], rest[1] + dp[1], rest[2] + dp[2]),
                );
                self.bone_pos_nonrest[i] = pos_nonrest;
            }
            self.skeleton
                .set_bone_pose_rotation(i as i32, Quaternion::new(q.x, q.y, q.z, q.w));
            let scale_nonunit = (s[0] - 1.0).abs() > POSE_DELTA_EPS
                || (s[1] - 1.0).abs() > POSE_DELTA_EPS
                || (s[2] - 1.0).abs() > POSE_DELTA_EPS;
            if scale_nonunit || self.bone_scale_nonunit[i] {
                self.skeleton
                    .set_bone_pose_scale(i as i32, Vector3::new(s[0], s[1], s[2]));
                self.bone_scale_nonunit[i] = scale_nonunit;
            }
        }

        self.apply_face_pose(&pose.face);
    }

    /// Apply only the facial expression parameters (eyelids, brows, iris scale, gaze, whiskers, smile).
    pub fn apply_face_pose(&mut self, face: &FerretFacePose) {
        if self
            .last_face_pose
            .as_ref()
            .is_some_and(|prev| face_poses_approx_eq(prev, face))
        {
            return;
        }
        self.last_face_pose = Some(*face);
        // Calibrated to the visible front aperture of the nestled eye (`-0.78 rad` = wide open tucked
        // into upper mask rim, `-0.16` = mischievous glare, `0.0` = sleepy half-lid, `+0.18` = tight shut).
        let upper_rot_x = lerp(-0.78, 0.18, face.upper_lid_close.clamp(0.0, 1.0));
        let lower_rot_x = lerp(0.78, -0.14, face.lower_lid_raise.clamp(0.0, 1.0));
        let iris_s = face.iris_scale.clamp(0.45, 1.15);
        let show_furrow_brow = face.brow_furrow > 0.25;

        for eye in &mut self.eyes {
            // Gaze steering + iris/pupil scaling (shrinks cleanly for startled `O_O`!).
            if eye.iris_gaze_pivot.is_instance_valid() {
                eye.iris_gaze_pivot.set_rotation(Vector3::new(
                    -face.eye_look_rad[1].clamp(-0.32, 0.32),
                    face.eye_look_rad[0].clamp(-0.38, 0.38),
                    0.0,
                ));
            }
            if eye.iris_cap.is_instance_valid() {
                eye.iris_cap.set_scale(Vector3::new(iris_s, iris_s, 1.0));
            }

            // Eyelid opening/closing & angry/mischievous V-tilt.
            if eye.lid_tilt_pivot.is_instance_valid() {
                eye.lid_tilt_pivot.set_rotation(Vector3::new(
                    0.0,
                    0.0,
                    eye.side * face.lid_anger_tilt.clamp(-0.6, 0.9) * 0.44,
                ));
            }
            if eye.upper_lid.is_instance_valid() {
                eye.upper_lid.set_rotation(Vector3::new(upper_rot_x, 0.0, 0.0));
            }
            if eye.lower_lid.is_instance_valid() {
                eye.lower_lid.set_rotation(Vector3::new(lower_rot_x, 0.0, 0.0));
            }

            // Flush furrowed brow crease appears cleanly only when furrowing (Sneak / Bite),
            // preserving the smooth cream forehead curve in neutral/happy/startled poses!
            if eye.brow.is_instance_valid() {
                eye.brow.set_visible(show_furrow_brow);
                eye.brow.set_position(Vector3::new(
                    eye.side * BROW_LOCAL_POS_M[0],
                    BROW_LOCAL_POS_M[1] + face.brow_lift.clamp(-0.6, 0.85) * 0.015,
                    BROW_LOCAL_POS_M[2],
                ));
                eye.brow.set_rotation(Vector3::new(
                    0.0,
                    eye.side * BROW_OUTWARD_YAW_RAD,
                    eye.side * face.brow_furrow.clamp(-0.5, 1.0) * 0.46,
                ));
            }
        }

        if self.smile_seam.is_instance_valid() {
            self.smile_seam
                .set_visible(face.smile_seam_weight > 0.25 && face.jaw_open < 0.14);
        }

        let tw = face.whisker_twitch_rad.clamp(-0.25, 0.25);
        if self.whiskers_l.is_instance_valid() {
            self.whiskers_l.set_rotation(Vector3::new(0.0, -tw * 0.4, tw));
        }
        if self.whiskers_r.is_instance_valid() {
            self.whiskers_r.set_rotation(Vector3::new(0.0, tw * 0.4, -tw));
        }
    }

    /// Drive the live skinned ferret rig directly from the 5 Jolt ragdoll physics bodies
    /// (`pelvis`, `chest`, `head`, `tail1`, `tail2`) with dynamic speed-coupled limb flailing,
    /// velocity-driven ear flap, and shocked/dizzy airborne vs sleepy-blep vs Beat-6 determined face.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_ragdoll_transforms(
        &mut self,
        pelvis_xf: Transform3D,
        chest_xf: Transform3D,
        head_xf: Transform3D,
        tail1_xf: Transform3D,
        tail2_xf: Transform3D,
        speed_mps: f32,
        time_secs: f32,
        beat6_determined: bool,
    ) {
        let safe_speed = finite_or(speed_mps, 0.0).max(0.0);
        let safe_time = finite_or(time_secs, 0.0);

        let mut pose = crate::player::ferret::animation::build_sleepy_sploot_pose(safe_time);
        pose.delta_pos_m = [[0.0; 3]; BONE_COUNT];
        pose.scale = [[1.0; 3]; BONE_COUNT];

        let pel_basis = safe_orthonormalized(pelvis_xf.basis);
        let chest_basis = safe_orthonormalized(chest_xf.basis);
        let head_basis = safe_orthonormalized(head_xf.basis);
        let tail1_basis = safe_orthonormalized(tail1_xf.basis);
        let tail2_basis = safe_orthonormalized(tail2_xf.basis);

        let pel_inv = safe_basis_inverse(pel_basis);
        let chest_rel = to_pure_quat(safe_basis_quaternion(pel_inv * chest_basis));
        let head_rel =
            to_pure_quat(safe_basis_quaternion(safe_basis_inverse(chest_basis) * head_basis));
        let tail1_rel = to_pure_quat(safe_basis_quaternion(pel_inv * tail1_basis));
        let tail2_rel =
            to_pure_quat(safe_basis_quaternion(safe_basis_inverse(tail1_basis) * tail2_basis));
        let half_chest = Quat::IDENTITY.nlerp(chest_rel, 0.5);
        let half_head = Quat::IDENTITY.nlerp(head_rel, 0.5);

        // Align Pelvis rest offset at origin inside `root` (since `root` sits directly at `pelvis_xf`).
        let pel_rest = FerretBone::Pelvis.rest_world_pos_m();
        pose.set_offset(FerretBone::Pelvis, [-pel_rest[0], -pel_rest[1], -pel_rest[2]]);
        pose.rot[FerretBone::Pelvis.idx()] = Quat::IDENTITY;
        pose.rot[FerretBone::SpineMid.idx()] = half_chest;
        pose.rot[FerretBone::Chest.idx()] = half_chest;
        pose.rot[FerretBone::Neck.idx()] = half_head;
        pose.rot[FerretBone::Head.idx()] = half_head;
        pose.rot[FerretBone::Tail0.idx()] = tail1_rel;
        pose.rot[FerretBone::Tail1.idx()] = Quat::IDENTITY.nlerp(tail2_rel, 0.5);
        pose.rot[FerretBone::Tail2.idx()] = Quat::IDENTITY.nlerp(tail2_rel, 0.5);

        apply_ragdoll_limbs_ears_and_face(
            &mut pose,
            head_rel,
            safe_speed,
            safe_time,
            beat6_determined,
        );

        if self.root.is_instance_valid()
            && self.root.is_inside_tree()
            && is_finite_vec3(pelvis_xf.origin)
        {
            self.root
                .set_global_transform(Transform3D::new(pel_basis, pelvis_xf.origin));
        }
        self.apply_pose(&pose);
    }
}

#[inline]
fn sanitize_unit(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

#[inline]
fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

/// Pure-Rust approximate equality check for [`FerretFacePose`] used to skip unchanged facial FFI writes.
fn face_poses_approx_eq(a: &FerretFacePose, b: &FerretFacePose) -> bool {
    (a.upper_lid_close - b.upper_lid_close).abs() <= FACE_POSE_EPS
        && (a.lower_lid_raise - b.lower_lid_raise).abs() <= FACE_POSE_EPS
        && (a.lid_anger_tilt - b.lid_anger_tilt).abs() <= FACE_POSE_EPS
        && (a.brow_lift - b.brow_lift).abs() <= FACE_POSE_EPS
        && (a.brow_furrow - b.brow_furrow).abs() <= FACE_POSE_EPS
        && (a.iris_scale - b.iris_scale).abs() <= FACE_POSE_EPS
        && (a.eye_look_rad[0] - b.eye_look_rad[0]).abs() <= FACE_POSE_EPS
        && (a.eye_look_rad[1] - b.eye_look_rad[1]).abs() <= FACE_POSE_EPS
        && (a.jaw_open - b.jaw_open).abs() <= FACE_POSE_EPS
        && (a.tongue_blep - b.tongue_blep).abs() <= FACE_POSE_EPS
        && (a.whisker_twitch_rad - b.whisker_twitch_rad).abs() <= FACE_POSE_EPS
        && (a.smile_seam_weight - b.smile_seam_weight).abs() <= FACE_POSE_EPS
}

#[inline]
fn to_pure_quat(q: Quaternion) -> Quat {
    Quat {
        x: q.x,
        y: q.y,
        z: q.z,
        w: q.w,
    }
    .normalized()
}

/// Canonical wide-eyed determination facial override for Beat 6 airborne finale flight.
pub fn apply_beat6_determined_face(face: &mut FerretFacePose, time_secs: f32) {
    let t = finite_or(time_secs, 0.0);
    face.upper_lid_close = 0.0;
    face.lower_lid_raise = 0.14;
    face.lid_anger_tilt = 0.56;
    face.brow_lift = 0.28;
    face.brow_furrow = 0.88;
    face.iris_scale = 0.92;
    face.eye_look_rad = [0.0, 0.0];
    face.jaw_open = 0.18;
    face.tongue_blep = 0.0;
    face.whisker_twitch_rad = (t * 28.0).sin() * 0.10;
    face.smile_seam_weight = 0.0;
}

/// Pure-Rust ragdoll secondary motion: windmilling limbs, velocity-driven flapping ears,
/// trailing tail tip, and sleepy-blep / shocked-airborne / Beat-6 determined facial expressions.
fn apply_ragdoll_limbs_ears_and_face(
    pose: &mut FerretPose,
    head_rel: Quat,
    speed_mps: f32,
    time_secs: f32,
    beat6_determined: bool,
) {
    let fly_t = ((speed_mps - RAGDOLL_FLAIL_START_MPS) / RAGDOLL_FLAIL_SPAN_MPS).clamp(0.0, 1.0);
    let dizzy_t = ((speed_mps - RAGDOLL_DIZZY_START_MPS) / RAGDOLL_DIZZY_SPAN_MPS).clamp(0.0, 1.0);
    let speed_cap = speed_mps.min(28.0);
    let omega = 7.5 + speed_cap * 0.65;
    let phase = time_secs * omega;

    // Gentle loose sway even while barely rolling so settled ragdolls never look frozen stiff.
    let sway_amp = 0.14 + 0.86 * fly_t;
    let front_limbs: [(FerretBone, FerretBone, FerretBone, f32, f32); 2] = [
        (
            FerretBone::FrontUpperL,
            FerretBone::FrontLowerL,
            FerretBone::FrontPawL,
            1.0,
            0.0,
        ),
        (
            FerretBone::FrontUpperR,
            FerretBone::FrontLowerR,
            FerretBone::FrontPawR,
            -1.0,
            PI,
        ),
    ];
    for (upper, lower, paw, side, offset) in front_limbs {
        let ph = phase + offset;
        let (s, c) = ph.sin_cos();
        let limp_upper = Quat::from_euler_yxz([-0.42 + s * 0.10, side * 0.18, side * 0.42]);
        let flail_upper = Quat::from_euler_yxz([-0.25 + s * 0.92, side * 0.24 * c, side * (0.48 + c * 0.34)]);
        let flail_lower = Quat::from_euler_yxz([0.36 + (c * 0.5 + 0.5) * 0.68, 0.0, -side * 0.14 * s]);
        let flail_paw = Quat::from_euler_yxz([0.28 + (ph - 0.6).sin() * 0.48, 0.0, 0.0]);
        pose.rot[upper.idx()] = limp_upper.nlerp(flail_upper, fly_t);
        pose.rot[lower.idx()] = pose.rot[lower.idx()].nlerp(flail_lower, sway_amp);
        pose.rot[paw.idx()] = pose.rot[paw.idx()].nlerp(flail_paw, sway_amp);
    }

    let rear_limbs: [(FerretBone, FerretBone, FerretBone, f32, f32); 2] = [
        (
            FerretBone::RearUpperL,
            FerretBone::RearLowerL,
            FerretBone::RearPawL,
            1.0,
            PI * 0.55,
        ),
        (
            FerretBone::RearUpperR,
            FerretBone::RearLowerR,
            FerretBone::RearPawR,
            -1.0,
            PI * 1.55,
        ),
    ];
    for (upper, lower, paw, side, offset) in rear_limbs {
        let ph = phase * 0.92 + offset;
        let (s, c) = ph.sin_cos();
        let limp_upper = Quat::from_euler_yxz([0.78 + s * 0.10, -side * 0.14, side * 0.36]);
        let flail_upper = Quat::from_euler_yxz([0.12 + s * 0.88, -side * 0.20 * c, side * (0.34 + c * 0.30)]);
        let flail_lower = Quat::from_euler_yxz([0.42 + (c * 0.5 + 0.5) * 0.72, 0.0, side * 0.10 * s]);
        let flail_paw = Quat::from_euler_yxz([0.32 + (ph - 0.55).sin() * 0.52, 0.0, 0.0]);
        pose.rot[upper.idx()] = limp_upper.nlerp(flail_upper, fly_t);
        pose.rot[lower.idx()] = pose.rot[lower.idx()].nlerp(flail_lower, sway_amp);
        pose.rot[paw.idx()] = pose.rot[paw.idx()].nlerp(flail_paw, sway_amp);
    }

    // Ears whip back and flutter faster/wider with linear speed during airborne tumbles.
    let ear_speed_t = ((speed_mps - RAGDOLL_FLAIL_START_MPS) / 14.0).clamp(0.0, 1.0);
    let ear_amp = (0.34 + 0.18 * ear_speed_t) * fly_t;
    let ear_freq_l = 16.0 + speed_cap * 0.85;
    let ear_freq_r = 18.5 + speed_cap * 0.90;
    let ear_flutter_l = (time_secs * ear_freq_l).sin() * ear_amp;
    let ear_flutter_r = (time_secs * ear_freq_r + 1.2).cos() * ear_amp;
    let head_lag_x = (head_rel.x * 0.8).clamp(-0.35, 0.35);
    let head_lag_z = (head_rel.z * 0.7).clamp(-0.30, 0.30);
    pose.set_euler(
        FerretBone::EarL,
        [
            -0.08 - (0.42 + 0.16 * ear_speed_t) * fly_t + ear_flutter_l + head_lag_x,
            -0.10 - 0.18 * fly_t,
            0.22 + (0.30 + 0.14 * ear_speed_t) * fly_t + head_lag_z,
        ],
    );
    pose.set_euler(
        FerretBone::EarR,
        [
            -0.08 - (0.42 + 0.16 * ear_speed_t) * fly_t + ear_flutter_r - head_lag_x,
            0.10 + 0.18 * fly_t,
            -0.22 - (0.30 + 0.14 * ear_speed_t) * fly_t + head_lag_z,
        ],
    );

    // Trailing brush-tail tip whip.
    let tail_whip = (time_secs * (6.0 + speed_cap * 0.45)).sin() * (0.12 + 0.38 * fly_t);
    pose.set_euler(FerretBone::Tail3, [tail_whip * 0.7, tail_whip, 0.0]);

    // Expressive reaction: Beat 6 determined override, else shocked airborne gasp vs sleepy blep.
    if beat6_determined {
        apply_beat6_determined_face(&mut pose.face, time_secs);
    } else if fly_t > 0.01 {
        let shock = FerretFacePose {
            upper_lid_close: 0.0,
            lower_lid_raise: 0.0,
            lid_anger_tilt: -0.14,
            brow_lift: 0.72,
            brow_furrow: -0.22,
            iris_scale: 0.56,
            eye_look_rad: [
                (time_secs * 9.5).sin() * 0.18 * dizzy_t,
                (time_secs * 12.0).cos() * 0.14 * dizzy_t,
            ],
            jaw_open: 0.86,
            tongue_blep: 0.0,
            whisker_twitch_rad: (time_secs * 24.0).sin() * 0.14,
            smile_seam_weight: 0.0,
        };
        pose.face = pose.face.lerp(shock, fly_t);
    }

    let jaw_angle = pose.face.jaw_open * 0.58;
    pose.set_euler(FerretBone::Jaw, [jaw_angle, 0.0, 0.0]);
    let blep = pose.face.tongue_blep;
    pose.set_offset(FerretBone::Tongue, [0.0, -0.006 * blep, 0.036 * blep]);
    pose.set_euler(FerretBone::Tongue, [0.22 * blep, 0.0, 0.0]);
    pose.set_scale(FerretBone::Tongue, [1.0 + 0.08 * blep, 1.0, 1.0 + 0.28 * blep]);
}

fn make_bone_attachment(
    skeleton: &mut Gd<Skeleton3D>,
    name: &str,
    bone: FerretBone,
) -> Gd<BoneAttachment3D> {
    let mut attach = BoneAttachment3D::new_alloc();
    attach.set_name(name);
    attach.set_bone_name(bone.name());
    attach.set_bone_idx(bone.idx() as i32);
    skeleton.add_child(&attach);
    attach
}

fn build_eye_rig(
    head_attach: &mut Gd<BoneAttachment3D>,
    side: f32,
    assets: &FerretSharedAssets,
    eyelid_fur_mat: &Gd<Material>,
) -> EyeRigNodes {
    let tag = if side > 0.0 { "L" } else { "R" };
    let mut pivot = Node3D::new_alloc();
    pivot.set_name(&format!("EyePivot{tag}"));
    pivot.set_position(Vector3::new(
        side * EYE_LOCAL_POS_M[0],
        EYE_LOCAL_POS_M[1],
        EYE_LOCAL_POS_M[2],
    ));
    pivot.set_rotation(Vector3::new(0.0, side * EYE_OUTWARD_YAW_RAD, 0.0));
    head_attach.add_child(&pivot);

    let mut sclera = MeshInstance3D::new_alloc();
    sclera.set_name(&format!("EyeSclera{tag}"));
    sclera.set_mesh(&assets.eyeball_mesh);
    sclera.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    pivot.add_child(&sclera);

    let mut iris_gaze_pivot = Node3D::new_alloc();
    iris_gaze_pivot.set_name(&format!("IrisGaze{tag}"));
    pivot.add_child(&iris_gaze_pivot);

    let mut iris_cap = MeshInstance3D::new_alloc();
    iris_cap.set_name(&format!("IrisCap{tag}"));
    iris_cap.set_mesh(&assets.iris_cap_mesh);
    iris_cap.set_position(Vector3::new(0.0, 0.0, EYE_RADIUS_M));
    iris_cap.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    iris_gaze_pivot.add_child(&iris_cap);

    let mut lid_tilt_pivot = Node3D::new_alloc();
    lid_tilt_pivot.set_name(&format!("LidTilt{tag}"));
    pivot.add_child(&lid_tilt_pivot);

    let mut upper_lid = MeshInstance3D::new_alloc();
    upper_lid.set_name(&format!("UpperLid{tag}"));
    upper_lid.set_mesh(&assets.upper_lid_mesh);
    upper_lid.set_material_override(eyelid_fur_mat);
    upper_lid.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    lid_tilt_pivot.add_child(&upper_lid);

    let mut lower_lid = MeshInstance3D::new_alloc();
    lower_lid.set_name(&format!("LowerLid{tag}"));
    lower_lid.set_mesh(&assets.lower_lid_mesh);
    lower_lid.set_material_override(eyelid_fur_mat);
    lower_lid.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    lid_tilt_pivot.add_child(&lower_lid);

    let mut brow = MeshInstance3D::new_alloc();
    brow.set_name(&format!("Brow{tag}"));
    brow.set_mesh(if side > 0.0 {
        &assets.brow_l_mesh
    } else {
        &assets.brow_r_mesh
    });
    brow.set_material_override(eyelid_fur_mat);
    brow.set_position(Vector3::new(
        side * BROW_LOCAL_POS_M[0],
        BROW_LOCAL_POS_M[1],
        BROW_LOCAL_POS_M[2],
    ));
    brow.set_rotation(Vector3::new(0.0, side * BROW_OUTWARD_YAW_RAD, 0.0));
    brow.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    head_attach.add_child(&brow);

    EyeRigNodes {
        side,
        iris_gaze_pivot,
        iris_cap,
        lid_tilt_pivot,
        upper_lid,
        lower_lid,
        brow,
    }
}

fn load_shader(path: &str) -> Option<Gd<Shader>> {
    let mut loader = ResourceLoader::singleton();
    if let Some(res) = loader.load(path)
        && let Ok(shader) = res.try_cast::<Shader>()
    {
        return Some(shader);
    }
    godot::global::godot_error!("Failed to load shader '{path}'");
    None
}

fn build_fur_material_set(
    fur_shader: Option<&Gd<Shader>>,
    shell_shader: Option<&Gd<Shader>>,
) -> (Gd<Material>, Gd<Material>, Option<FurFxMaterials>) {
    let Some(base_shader) = fur_shader else {
        let mut fallback = StandardMaterial3D::new_gd();
        fallback.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        fallback.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        fallback.set_roughness(0.90);
        fallback.set_metallic(0.0);
        fallback.set_specular(0.12);
        let base_mat: Gd<Material> = fallback.upcast();
        return (base_mat.clone(), base_mat, None);
    };

    let mut base_sm = ShaderMaterial::new_gd();
    base_sm.set_shader(base_shader);
    base_sm.set_shader_parameter("wetness", &0.0_f32.to_variant());

    let mut eyelid_sm = ShaderMaterial::new_gd();
    eyelid_sm.set_shader(base_shader);
    eyelid_sm.set_shader_parameter("wetness", &0.0_f32.to_variant());

    let fx_mats = shell_shader.map(|sh| {
        let mut shells_vec = Vec::with_capacity(FUR_SHELL_COUNT);
        for i in 0..FUR_SHELL_COUNT {
            let mut sm = ShaderMaterial::new_gd();
            sm.set_shader(sh);
            sm.set_shader_parameter("shell_index", &(i as i32).to_variant());
            sm.set_shader_parameter("shell_count", &(FUR_SHELL_COUNT as i32).to_variant());
            sm.set_shader_parameter("fur_length_m", &FUR_SHELL_LENGTH_M.to_variant());
            sm.set_shader_parameter("wetness", &0.0_f32.to_variant());
            sm.set_shader_parameter("shake_amp", &0.0_f32.to_variant());
            shells_vec.push(sm);
        }
        // Chain passes back-to-front: base -> shell 0 -> shell 1 -> ... -> shell N-1.
        for i in (0..(FUR_SHELL_COUNT - 1)).rev() {
            let next: Gd<Material> = shells_vec[i + 1].clone().upcast();
            shells_vec[i].set_next_pass(&next);
        }
        let first_shell: Gd<Material> = shells_vec[0].clone().upcast();
        base_sm.set_next_pass(&first_shell);

        let shells: [Gd<ShaderMaterial>; FUR_SHELL_COUNT] = [
            shells_vec[0].clone(),
            shells_vec[1].clone(),
            shells_vec[2].clone(),
            shells_vec[3].clone(),
            shells_vec[4].clone(),
        ];
        FurFxMaterials {
            base: base_sm.clone(),
            shells,
            eyelid: eyelid_sm.clone(),
            active_shell_count: FUR_SHELL_COUNT,
        }
    });

    (base_sm.upcast(), eyelid_sm.upcast(), fx_mats)
}

fn build_eye_material(eye_shader: Option<&Gd<Shader>>, eye_mode: i32) -> Gd<Material> {
    if let Some(sh) = eye_shader {
        let mut sm = ShaderMaterial::new_gd();
        sm.set_shader(sh);
        sm.set_shader_parameter("eye_mode", &eye_mode.to_variant());
        return sm.upcast();
    }
    let mut fallback = StandardMaterial3D::new_gd();
    fallback.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
    fallback.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
    fallback.set_roughness(0.22);
    fallback.set_metallic(0.0);
    fallback.set_specular(0.12);
    fallback.upcast()
}

fn build_skinned_body_array_mesh(
    set: &FerretBodyMeshSet,
    fur_mat: &Gd<Material>,
    nose_tongue_mat: &Gd<Material>,
    matte_detail_mat: &Gd<Material>,
) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    let channels: [(&SkinnedMeshBuffer, &Gd<Material>, &str); 3] = [
        (&set.fur, fur_mat, "fur"),
        (&set.nose_tongue, nose_tongue_mat, "nose_tongue"),
        (&set.matte_details, matte_detail_mat, "matte_details"),
    ];
    for (buf, mat, name) in channels {
        if buf.is_empty() {
            continue;
        }
        let surface_idx = mesh.get_surface_count();
        add_skinned_surface(&mut mesh, buf);
        mesh.surface_set_material(surface_idx, mat);
        mesh.surface_set_name(surface_idx, name);
    }
    mesh
}

fn add_skinned_surface(mesh: &mut Gd<ArrayMesh>, buf: &SkinnedMeshBuffer) {
    let verts: Vec<Vector3> = buf
        .positions
        .iter()
        .map(|p| Vector3::new(p[0], p[1], p[2]))
        .collect();
    let norms: Vec<Vector3> = buf
        .normals
        .iter()
        .map(|n| Vector3::new(n[0], n[1], n[2]))
        .collect();
    let uvs: Vec<Vector2> = buf.uvs.iter().map(|u| Vector2::new(u[0], u[1])).collect();
    let cols: Vec<Color> = buf
        .colors
        .iter()
        .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]).srgb_to_linear())
        .collect();

    let mut bones_flat = Vec::with_capacity(buf.bones.len() * 4);
    for b in &buf.bones {
        bones_flat.extend_from_slice(b);
    }
    let mut weights_flat = Vec::with_capacity(buf.weights.len() * 4);
    for w in &buf.weights {
        weights_flat.extend_from_slice(w);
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
        ArrayType::BONES.ord() as usize,
        &PackedInt32Array::from(bones_flat.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::WEIGHTS.ord() as usize,
        &PackedFloat32Array::from(weights_flat.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(buf.indices.as_slice()).to_variant(),
    );
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
}

fn build_unskinned_array_mesh(buf: &MeshBuffer, mat: &Gd<Material>) -> Gd<ArrayMesh> {
    let mut mesh = ArrayMesh::new_gd();
    if buf.is_empty() {
        return mesh;
    }
    let verts: Vec<Vector3> = buf
        .positions
        .iter()
        .map(|p| Vector3::new(p[0], p[1], p[2]))
        .collect();
    let norms: Vec<Vector3> = buf
        .normals
        .iter()
        .map(|n| Vector3::new(n[0], n[1], n[2]))
        .collect();
    let uvs: Vec<Vector2> = buf.uvs.iter().map(|u| Vector2::new(u[0], u[1])).collect();
    let cols: Vec<Color> = buf
        .colors
        .iter()
        .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]).srgb_to_linear())
        .collect();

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
        &PackedInt32Array::from(buf.indices.as_slice()).to_variant(),
    );
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh.surface_set_material(0, mat);
    mesh
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_unit_clamps_and_guards_non_finite() {
        assert_eq!(sanitize_unit(-2.0), 0.0);
        assert_eq!(sanitize_unit(0.45), 0.45);
        assert_eq!(sanitize_unit(3.5), 1.0);
        assert_eq!(sanitize_unit(f32::NAN), 0.0);
        assert_eq!(sanitize_unit(f32::INFINITY), 0.0);
        assert_eq!(sanitize_unit(f32::NEG_INFINITY), 0.0);
    }

    #[test]
    fn ragdoll_settled_shows_sleepy_blep_and_airborne_flails_dynamically() {
        let mut settled = crate::player::ferret::animation::build_sleepy_sploot_pose(0.5);
        apply_ragdoll_limbs_ears_and_face(&mut settled, Quat::IDENTITY, 0.0, 0.5, false);
        assert!(settled.face.tongue_blep > 0.9);
        assert!(settled.face.upper_lid_close > 0.5);

        let mut air_a = crate::player::ferret::animation::build_sleepy_sploot_pose(0.0);
        let mut air_b = crate::player::ferret::animation::build_sleepy_sploot_pose(0.09);
        let mut air_c = crate::player::ferret::animation::build_sleepy_sploot_pose(0.22);
        apply_ragdoll_limbs_ears_and_face(&mut air_a, Quat::IDENTITY, 12.5, 0.0, false);
        apply_ragdoll_limbs_ears_and_face(&mut air_b, Quat::IDENTITY, 12.5, 0.09, false);
        apply_ragdoll_limbs_ears_and_face(&mut air_c, Quat::IDENTITY, 12.5, 0.22, false);

        assert!(air_a.face.tongue_blep < 1.0e-3);
        assert!(air_a.face.iris_scale < 0.65);
        assert!(air_a.face.jaw_open > 0.75);

        let q_diff = |a: Quat, b: Quat| {
            let dot = (a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w).abs();
            1.0 - dot
        };
        assert!(q_diff(air_a.rot[FerretBone::FrontUpperL.idx()], air_c.rot[FerretBone::FrontUpperL.idx()]) > 0.05);
        assert!(q_diff(air_a.rot[FerretBone::RearUpperR.idx()], air_c.rot[FerretBone::RearUpperR.idx()]) > 0.05);
        assert!(q_diff(air_a.rot[FerretBone::EarL.idx()], air_b.rot[FerretBone::EarL.idx()]) > 0.01);
        assert!(q_diff(air_a.rot[FerretBone::EarR.idx()], air_b.rot[FerretBone::EarR.idx()]) > 0.01);

        for q in air_a.rot.iter().chain(air_b.rot.iter()).chain(air_c.rot.iter()) {
            let norm = (q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w).sqrt();
            assert!((norm - 1.0).abs() < 1.0e-4, "expected unit quat, got norm={norm}");
        }
    }

    #[test]
    fn ragdoll_beat6_determined_override_and_speed_ear_flap() {
        let mut determined = crate::player::ferret::animation::build_sleepy_sploot_pose(0.05);
        apply_ragdoll_limbs_ears_and_face(&mut determined, Quat::IDENTITY, 22.0, 0.05, true);

        assert_eq!(determined.face.upper_lid_close, 0.0);
        assert_eq!(determined.face.tongue_blep, 0.0);
        assert!(determined.face.brow_furrow > 0.8);
        assert!(determined.face.iris_scale > 0.85);
        assert!(determined.face.whisker_twitch_rad.is_finite());

        // Measure peak-to-peak ear-flap range across a short window so the invariant
        // isn't brittle to a single sine phase crossing.
        let q_diff = |a: Quat, b: Quat| {
            let dot = (a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w).abs();
            1.0 - dot
        };
        let ear_flap_range = |speed_mps: f32| {
            let mut ear_rots = Vec::with_capacity(40);
            for step in 0..40 {
                let t = step as f32 * 0.01;
                let mut pose = crate::player::ferret::animation::build_sleepy_sploot_pose(t);
                apply_ragdoll_limbs_ears_and_face(&mut pose, Quat::IDENTITY, speed_mps, t, true);
                ear_rots.push(pose.rot[FerretBone::EarL.idx()]);
            }
            let first = ear_rots[0];
            ear_rots
                .iter()
                .map(|&q| q_diff(first, q))
                .fold(0.0_f32, f32::max)
        };
        let slow_range = ear_flap_range(6.0);
        let fast_range = ear_flap_range(22.0);
        assert!(
            fast_range > slow_range * 1.3,
            "higher ragdoll speed must drive stronger ear flap (slow={slow_range:.4}, fast={fast_range:.4})"
        );
    }

    #[test]
    fn ragdoll_handles_nan_inputs_without_poisoning_pose() {
        let mut pose = crate::player::ferret::animation::build_sleepy_sploot_pose(0.0);
        apply_ragdoll_limbs_ears_and_face(
            &mut pose,
            Quat::IDENTITY,
            finite_or(f32::NAN, 0.0).max(0.0),
            finite_or(f32::INFINITY, 0.0),
            false,
        );
        for q in pose.rot {
            assert!(q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite());
        }
    }

    #[test]
    fn face_pose_dirty_check_detects_single_channel_changes() {
        let base = FerretPose::rest().face;
        assert!(face_poses_approx_eq(&base, &base));

        let mut blinked = base;
        blinked.upper_lid_close += 0.05;
        assert!(!face_poses_approx_eq(&base, &blinked));

        let mut twitched = base;
        twitched.whisker_twitch_rad += 0.01;
        assert!(!face_poses_approx_eq(&base, &twitched));
    }
}
