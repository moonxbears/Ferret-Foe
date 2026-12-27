//! Multi-material skinned character mesh container (`SkinnedMeshBuffer` & `PersonMeshSet`, pure Rust)
//! and thin GDExtension bridge (`PersonMaterialSet`, `SkinnedPersonMesh`, `SkinnedPersonNodes`)
//! uploading `ArrayType::BONES` & `ArrayType::WEIGHTS` into a single 4-surface `Gd<ArrayMesh>`
//! and instantiating lightweight per-NPC `Skeleton3D` + `MeshInstance3D` rigs.
//!
//! # Material Channels
//! - `matte`: soft Pixar-vinyl/clay skin, hair, knitwear, and fabric (`roughness = 0.62`, `metallic = 0.0`)
//! - `glossy`: expressive eyes & catchlights, rain boots, donut icing, glossy plastic/leather (`roughness = 0.16`, `metallic = 0.04`)
//! - `metal`: gold badges, BBQ tongs, hoop earrings, wire glasses rims, buttons, skate trucks (`metallic = 0.85`, `roughness = 0.22`)
//! - `glass`: translucent eyeglasses & sunglasses lenses (`Transparency::ALPHA`, `CullMode::DISABLED`, `roughness = 0.06`, `metallic = 0.12`)
//!
//! Builders author perceptual sRGB vertex colors `[r, g, b, a]`; `add_buffer_surface` converts
//! RGB to linear space via `Color::srgb_to_linear()` while preserving alpha so `glass` tint
//! opacity (clear lenses vs dark sunglasses) renders accurately under Forward+ PBR.

use crate::physics::people::skeleton::{
    PERSON_BONE_COUNT, PersonBone, PersonSkeletonSpec, auto_skin_unassigned_vertices,
    normalize_skin_tuple, rigid_weight,
};
use crate::world::mesh_batch::MeshBuffer;
use godot::builtin::{
    Basis, Color, PackedColorArray, PackedFloat32Array, PackedInt32Array, PackedVector2Array,
    PackedVector3Array, Quaternion, Transform3D, VarArray, Variant, Vector2, Vector3,
};
use godot::classes::base_material_3d::{CullMode, Feature, Flags, Transparency};
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, Material, MeshInstance3D, Node3D, Skeleton3D, Skin, StandardMaterial3D,
};
use godot::global::godot_error;
use godot::meta::ToGodot;
use godot::obj::{EngineEnum, Gd, NewAlloc, NewGd};
use std::ops::{Deref, DerefMut};

const MATTE_ROUGHNESS: f32 = 0.62;
const MATTE_METALLIC: f32 = 0.0;
const MATTE_SPECULAR: f32 = 0.34;

const GLOSSY_ROUGHNESS: f32 = 0.16;
const GLOSSY_METALLIC: f32 = 0.04;
const GLOSSY_SPECULAR: f32 = 0.68;
const GLOSSY_CLEARCOAT: f32 = 0.28;
const GLOSSY_CLEARCOAT_ROUGHNESS: f32 = 0.14;

const METAL_ROUGHNESS: f32 = 0.22;
const METAL_METALLIC: f32 = 0.85;
const METAL_SPECULAR: f32 = 0.72;

const GLASS_ROUGHNESS: f32 = 0.06;
const GLASS_METALLIC: f32 = 0.12;
const GLASS_SPECULAR: f32 = 0.85;

/// Extra frustum-cull margin (meters) on animated `MeshInstance3D` so swinging limbs and
/// bouncing strides never clip at viewport edges.
const SKINNED_EXTRA_CULL_MARGIN_M: f32 = 0.45;

/// Indexed triangle mesh buffer paired with parallel 4-influence per-vertex skinning data
/// (`bone_indices` in `0..13` and normalized `bone_weights` summing to `1.0`).
///
/// Implements `Deref<Target = MeshBuffer>` and `DerefMut` so all existing sculpting helpers
/// (`add_sphere(&mut set.matte, ...)`, etc.) work transparently.
#[derive(Debug, Clone, Default)]
pub struct SkinnedMeshBuffer {
    pub mesh: MeshBuffer,
    /// Per-vertex 4 bone indices (`0..PERSON_BONE_COUNT`).
    pub bone_indices: Vec<[i32; 4]>,
    /// Per-vertex 4 linear-blend skinning weights (sum == `1.0` once assigned; `[0.0; 4]` if unassigned).
    pub bone_weights: Vec<[f32; 4]>,
}

impl Deref for SkinnedMeshBuffer {
    type Target = MeshBuffer;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.mesh
    }
}

impl DerefMut for SkinnedMeshBuffer {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.mesh
    }
}

impl SkinnedMeshBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Grow `bone_indices` and `bone_weights` to match `self.mesh.positions.len()`, initializing
    /// any newly appended vertices with unassigned zero-weight sentinels.
    pub fn ensure_skin_capacity(&mut self) {
        let target = self.mesh.positions.len();
        if self.bone_indices.len() < target {
            self.bone_indices.resize(target, [0; 4]);
        }
        if self.bone_weights.len() < target {
            self.bone_weights.resize(target, [0.0; 4]);
        }
    }

    /// Return `true` if vertex `idx` has already been assigned non-zero skinning weights.
    #[inline]
    pub fn is_vertex_assigned(&self, idx: usize) -> bool {
        self.bone_weights
            .get(idx)
            .is_some_and(|w| w[0] + w[1] + w[2] + w[3] > 1e-4)
    }

    /// Stamp all unassigned vertices in `start..current_len` with a rigid 1.0 weight on `bone`.
    pub fn stamp_unassigned_range(&mut self, start: usize, bone: PersonBone) {
        self.ensure_skin_capacity();
        let end = self.mesh.positions.len();
        let (bi, bw) = rigid_weight(bone);
        for i in start.min(end)..end {
            if !self.is_vertex_assigned(i) {
                self.bone_indices[i] = bi;
                self.bone_weights[i] = bw;
            }
        }
    }

    /// Compute and assign normalized skinning weights for every vertex in `start..current_len`
    /// (overwriting any previous assignment in that range).
    pub fn skin_range_with(&mut self, start: usize, f: impl Fn([f32; 3]) -> ([i32; 4], [f32; 4])) {
        self.ensure_skin_capacity();
        let end = self.mesh.positions.len();
        for i in start.min(end)..end {
            let (bi, bw) = f(self.mesh.positions[i]);
            let (bi, bw) = normalize_skin_tuple(bi, bw);
            self.bone_indices[i] = bi;
            self.bone_weights[i] = bw;
        }
    }

    /// Compute and assign normalized skinning weights for every *unassigned* vertex in
    /// `start..current_len`.
    pub fn skin_unassigned_range_with(
        &mut self,
        start: usize,
        f: impl Fn([f32; 3]) -> ([i32; 4], [f32; 4]),
    ) {
        self.ensure_skin_capacity();
        let end = self.mesh.positions.len();
        for i in start.min(end)..end {
            if !self.is_vertex_assigned(i) {
                let (bi, bw) = f(self.mesh.positions[i]);
                let (bi, bw) = normalize_skin_tuple(bi, bw);
                self.bone_indices[i] = bi;
                self.bone_weights[i] = bw;
            }
        }
    }
}

/// 4-channel pure-Rust skinned vertex-colored mesh container converted into a single
/// multi-surface GPU-skinned `Gd<ArrayMesh>` by [`PersonMaterialSet`].
#[derive(Debug, Clone, Default)]
pub struct PersonMeshSet {
    /// Soft Pixar-vinyl/clay skin, hair, knitwear, and clothing fabrics.
    pub matte: SkinnedMeshBuffer,
    /// Glossy eyes & catchlights, rain boots, donut icing, glossy plastics/cameras/leather.
    pub glossy: SkinnedMeshBuffer,
    /// Metallic gold badges, tongs, hoop earrings, wire rims, buckles, buttons, skate trucks.
    pub metal: SkinnedMeshBuffer,
    /// Translucent eyeglasses & sunglasses lenses (per-vertex alpha controls tint opacity).
    pub glass: SkinnedMeshBuffer,
    /// Per-character bind-pose skeleton recorded by `build_base_character` and shifted by `ground_to_zero`.
    skeleton: Option<PersonSkeletonSpec>,
    /// Active bone-binding scope stack `(bone, start_vertex_counts)`.
    bone_stack: Vec<(PersonBone, [usize; 4])>,
}

impl PersonMeshSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Borrow all 4 underlying [`MeshBuffer`] channels (`[matte, glossy, metal, glass]`).
    pub fn buffers(&self) -> [&MeshBuffer; 4] {
        [
            &self.matte.mesh,
            &self.glossy.mesh,
            &self.metal.mesh,
            &self.glass.mesh,
        ]
    }

    /// Mutably borrow all 4 underlying [`MeshBuffer`] channels.
    pub fn buffers_mut(&mut self) -> [&mut MeshBuffer; 4] {
        [
            &mut self.matte.mesh,
            &mut self.glossy.mesh,
            &mut self.metal.mesh,
            &mut self.glass.mesh,
        ]
    }

    /// Borrow all 4 [`SkinnedMeshBuffer`] channels (`[matte, glossy, metal, glass]`).
    pub fn skinned_buffers(&self) -> [&SkinnedMeshBuffer; 4] {
        [&self.matte, &self.glossy, &self.metal, &self.glass]
    }

    /// Mutably borrow all 4 [`SkinnedMeshBuffer`] channels.
    pub fn skinned_buffers_mut(&mut self) -> [&mut SkinnedMeshBuffer; 4] {
        [
            &mut self.matte,
            &mut self.glossy,
            &mut self.metal,
            &mut self.glass,
        ]
    }

    /// Snapshot current vertex counts `[matte, glossy, metal, glass]` for range-based skinning.
    #[inline]
    pub fn vertex_counts(&self) -> [usize; 4] {
        [
            self.matte.mesh.positions.len(),
            self.glossy.mesh.positions.len(),
            self.metal.mesh.positions.len(),
            self.glass.mesh.positions.len(),
        ]
    }

    /// Record the character's exact bind-pose [`PersonSkeletonSpec`].
    pub fn set_skeleton(&mut self, spec: PersonSkeletonSpec) {
        self.skeleton = Some(spec);
    }

    /// Borrow the character's bind-pose [`PersonSkeletonSpec`] (if initialized by `build_base_character`).
    #[inline]
    pub fn skeleton(&self) -> Option<&PersonSkeletonSpec> {
        self.skeleton.as_ref()
    }

    /// Push a rigid bone-binding scope onto the stack. Every unassigned vertex appended to
    /// `matte`/`glossy`/`metal`/`glass` before the matching [`Self::pop_bone`] receives rigid
    /// `(bone, 1.0)` weights.
    pub fn push_bone(&mut self, bone: PersonBone) {
        for buf in self.skinned_buffers_mut() {
            buf.ensure_skin_capacity();
        }
        let starts = self.vertex_counts();
        self.bone_stack.push((bone, starts));
    }

    /// Pop the active bone-binding scope and stamp all unassigned vertices added since the
    /// matching [`Self::push_bone`] with rigid `(bone, 1.0)` weights.
    pub fn pop_bone(&mut self) {
        let Some((bone, starts)) = self.bone_stack.pop() else {
            return;
        };
        let bufs = self.skinned_buffers_mut();
        for (buf, start) in bufs.into_iter().zip(starts) {
            buf.stamp_unassigned_range(start, bone);
        }
    }

    /// Run `f` inside a rigid bone-binding scope so all newly appended unassigned geometry
    /// across all 4 channels binds strictly to `bone`.
    pub fn with_bone<R>(&mut self, bone: PersonBone, f: impl FnOnce(&mut Self) -> R) -> R {
        self.push_bone(bone);
        let out = f(self);
        self.pop_bone();
        out
    }

    /// Apply a custom skinning function `f(pos) -> (bones, weights)` to all vertices appended
    /// across all 4 channels since `start_counts` (overwriting prior weights in that range).
    pub fn skin_since(
        &mut self,
        start_counts: [usize; 4],
        f: impl Fn([f32; 3]) -> ([i32; 4], [f32; 4]),
    ) {
        let bufs = self.skinned_buffers_mut();
        for (buf, start) in bufs.into_iter().zip(start_counts) {
            buf.skin_range_with(start, &f);
        }
    }

    /// Apply a custom skinning function `f(pos) -> (bones, weights)` to all *unassigned* vertices
    /// appended across all 4 channels since `start_counts`.
    pub fn skin_unassigned_since(
        &mut self,
        start_counts: [usize; 4],
        f: impl Fn([f32; 3]) -> ([i32; 4], [f32; 4]),
    ) {
        let bufs = self.skinned_buffers_mut();
        for (buf, start) in bufs.into_iter().zip(start_counts) {
            buf.skin_unassigned_range_with(start, &f);
        }
    }

    /// Flush any open bone scopes and run automatic anatomical skinning over all unassigned
    /// vertices across all 4 channels (idempotent: already-weighted vertices stay untouched).
    pub fn finalize_skinning(&mut self) {
        while !self.bone_stack.is_empty() {
            self.pop_bone();
        }
        if let Some(spec) = self.skeleton {
            auto_skin_unassigned_vertices(self, &spec);
        } else {
            for buf in self.skinned_buffers_mut() {
                buf.stamp_unassigned_range(0, PersonBone::Hips);
            }
        }
    }

    pub fn total_vertex_count(&self) -> usize {
        self.buffers().iter().map(|b| b.vertex_count()).sum()
    }

    pub fn total_triangle_count(&self) -> usize {
        self.buffers().iter().map(|b| b.triangle_count()).sum()
    }

    /// Combined `(min, max)` AABB across all 4 material channels.
    pub fn aabb(&self) -> Option<([f32; 3], [f32; 3])> {
        let mut bounds: Option<([f32; 3], [f32; 3])> = None;
        for buf in self.buffers() {
            let Some((bmin, bmax)) = buf.aabb() else {
                continue;
            };
            bounds = Some(match bounds {
                None => (bmin, bmax),
                Some((mut mn, mut mx)) => {
                    for k in 0..3 {
                        mn[k] = mn[k].min(bmin[k]);
                        mx[k] = mx[k].max(bmax[k]);
                    }
                    (mn, mx)
                }
            });
        }
        bounds
    }

    /// Shift all 4 buffers AND the recorded [`PersonSkeletonSpec`] vertically so the lowest
    /// vertex sits at exact `Y = 0.0`, then finalize skinning weights for any unassigned geometry.
    pub fn ground_to_zero(&mut self) {
        if let Some((min, _)) = self.aabb() {
            let dy = -min[1];
            if dy.abs() > 1e-6 {
                for buf in self.buffers_mut() {
                    for p in &mut buf.positions {
                        p[1] += dy;
                    }
                }
                if let Some(skel) = &mut self.skeleton {
                    skel.translate_y(dy);
                }
            }
        }
        self.finalize_skinning();
    }
}

/// Cached GPU-skinned character asset shared across every live NPC instance of one `PersonKind`
/// (built once per character kind: 30 total).
pub struct SkinnedPersonMesh {
    pub mesh: Gd<ArrayMesh>,
    pub skin: Gd<Skin>,
    pub skeleton_spec: PersonSkeletonSpec,
}

/// Lightweight per-instance Godot node triad returned by [`spawn_skinned_person_node`].
pub struct SkinnedPersonNodes {
    pub root: Gd<Node3D>,
    pub skeleton: Gd<Skeleton3D>,
    pub mesh_instance: Gd<MeshInstance3D>,
}

/// Shared 4-material stylized PBR set reused across all 30 `PersonKind` meshes.
pub struct PersonMaterialSet {
    pub matte: Gd<Material>,
    pub glossy: Gd<Material>,
    pub metal: Gd<Material>,
    pub glass: Gd<Material>,
}

impl PersonMaterialSet {
    /// Construct the 4 canonical stylized character materials.
    pub fn new() -> Self {
        let mut matte = StandardMaterial3D::new_gd();
        matte.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        matte.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        matte.set_roughness(MATTE_ROUGHNESS);
        matte.set_metallic(MATTE_METALLIC);
        matte.set_specular(MATTE_SPECULAR);

        let mut glossy = StandardMaterial3D::new_gd();
        glossy.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        glossy.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        glossy.set_roughness(GLOSSY_ROUGHNESS);
        glossy.set_metallic(GLOSSY_METALLIC);
        glossy.set_specular(GLOSSY_SPECULAR);
        glossy.set_feature(Feature::CLEARCOAT, true);
        glossy.set_clearcoat(GLOSSY_CLEARCOAT);
        glossy.set_clearcoat_roughness(GLOSSY_CLEARCOAT_ROUGHNESS);

        let mut metal = StandardMaterial3D::new_gd();
        metal.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        metal.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        metal.set_roughness(METAL_ROUGHNESS);
        metal.set_metallic(METAL_METALLIC);
        metal.set_specular(METAL_SPECULAR);

        let mut glass = StandardMaterial3D::new_gd();
        // Per-vertex alpha controls tint opacity (clear lenses ~0.24 vs dark sunglasses ~0.82).
        glass.set_albedo(Color::from_rgba(1.0, 1.0, 1.0, 1.0));
        glass.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        glass.set_transparency(Transparency::ALPHA);
        glass.set_cull_mode(CullMode::DISABLED);
        glass.set_roughness(GLASS_ROUGHNESS);
        glass.set_metallic(GLASS_METALLIC);
        glass.set_specular(GLASS_SPECULAR);

        Self {
            matte: matte.upcast(),
            glossy: glossy.upcast(),
            metal: metal.upcast(),
            glass: glass.upcast(),
        }
    }

    /// Return all 4 character materials paired with `(name, material, cast_shadow)` for startup prewarm.
    pub fn materials_for_prewarm(&self) -> [(&'static str, &Gd<Material>, bool); 4] {
        [
            ("person_matte", &self.matte, true),
            ("person_glossy", &self.glossy, true),
            ("person_metal", &self.metal, true),
            ("person_glass", &self.glass, false),
        ]
    }

    /// Convert a pure-Rust `PersonMeshSet` into a single multi-surface GPU-skinned `Gd<ArrayMesh>`
    /// (with `ArrayType::BONES` & `ArrayType::WEIGHTS` on every surface and `glass` emitted last).
    pub fn build_array_mesh(&self, set: &PersonMeshSet) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let channels: [(&SkinnedMeshBuffer, &Gd<Material>, &str); 4] = [
            (&set.matte, &self.matte, "matte"),
            (&set.glossy, &self.glossy, "glossy"),
            (&set.metal, &self.metal, "metal"),
            // Transparent lenses emitted last for clean alpha sorting over eyes/faces.
            (&set.glass, &self.glass, "glass"),
        ];

        for (buf, mat, name) in channels {
            if buf.mesh.is_empty() {
                continue;
            }
            let surface_idx = mesh.get_surface_count();
            add_buffer_surface(&mut mesh, buf);
            mesh.surface_set_material(surface_idx, mat);
            mesh.surface_set_name(surface_idx, name);
        }
        mesh
    }

    /// Build the cached [`SkinnedPersonMesh`] (`ArrayMesh` + `Skin` + `PersonSkeletonSpec`) for a
    /// finalized [`PersonMeshSet`], ready to be shared across any number of live NPC instances.
    pub fn build_skinned_person_mesh(&self, set: &PersonMeshSet) -> SkinnedPersonMesh {
        let skeleton_spec = match set.skeleton() {
            Some(spec) => *spec,
            None => {
                godot_error!(
                    "PersonMaterialSet::build_skinned_person_mesh called without PersonSkeletonSpec; falling back to origin skeleton"
                );
                PersonSkeletonSpec {
                    joint_positions_m: [[0.0; 3]; PERSON_BONE_COUNT],
                    head_center_m: [0.0, 1.15, 0.0],
                    head_radius_m: 0.25,
                    left_hand_pos_m: [0.25, 0.55, 0.0],
                    right_hand_pos_m: [-0.25, 0.55, 0.0],
                    left_ankle_pos_m: [0.10, 0.08, 0.0],
                    right_ankle_pos_m: [-0.10, 0.08, 0.0],
                    torso_half_width_m: 0.19,
                    torso_half_depth_m: 0.14,
                    arm_radius_m: 0.05,
                    thigh_radius_m: 0.07,
                    neck_radius_m: 0.065,
                }
            }
        };
        let mesh = self.build_array_mesh(set);
        let skin = build_godot_skin(&skeleton_spec);
        SkinnedPersonMesh {
            mesh,
            skin,
            skeleton_spec,
        }
    }
}

impl Default for PersonMaterialSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Build a Godot `Skin` resource whose 13 bind poses are the exact inverse bind translations
/// `Transform3D::new(Basis::IDENTITY, -joint[b])` matching [`PersonBone`] indices `0..13`.
pub fn build_godot_skin(spec: &PersonSkeletonSpec) -> Gd<Skin> {
    let mut skin = Skin::new_gd();
    for bone in PersonBone::ALL {
        let inv = spec.inverse_bind_origin_m(bone);
        let pose = Transform3D::new(Basis::IDENTITY, Vector3::new(inv[0], inv[1], inv[2]));
        skin.add_bind(bone.godot_index(), pose);
    }
    skin
}

/// Build a lightweight per-instance Godot `Skeleton3D` with all 13 [`PersonBone`]s, acyclic
/// parent hierarchy, and parent-relative rest offsets, initialized cleanly to rest pose.
pub fn build_godot_skeleton(spec: &PersonSkeletonSpec) -> Gd<Skeleton3D> {
    let mut skeleton = Skeleton3D::new_alloc();
    skeleton.set_name("PersonSkeleton");
    for bone in PersonBone::ALL {
        let idx = skeleton.add_bone(bone.name());
        if let Some(parent) = bone.parent() {
            skeleton.set_bone_parent(idx, parent.godot_index());
        }
        let off = spec.rest_offset_m(bone);
        let rest = Transform3D::new(Basis::IDENTITY, Vector3::new(off[0], off[1], off[2]));
        skeleton.set_bone_rest(idx, rest);
    }
    skeleton.reset_bone_poses();
    skeleton
}

/// Spawn a lightweight GPU-skinned person node hierarchy (`root -> skeleton -> mesh_instance`)
/// sharing the cached `ArrayMesh` and `Skin` while owning a fresh per-instance `Skeleton3D`.
pub fn spawn_skinned_person_node(
    mesh: &Gd<ArrayMesh>,
    skin: &Gd<Skin>,
    skeleton_spec: &PersonSkeletonSpec,
) -> SkinnedPersonNodes {
    let mut root = Node3D::new_alloc();
    root.set_name("PersonRoot");

    let mut skeleton = build_godot_skeleton(skeleton_spec);

    let mut mesh_instance = MeshInstance3D::new_alloc();
    mesh_instance.set_name("PersonMesh");
    mesh_instance.set_mesh(mesh);
    mesh_instance.set_skin(skin);
    mesh_instance.set_skeleton_path("..");
    mesh_instance.set_extra_cull_margin(SKINNED_EXTRA_CULL_MARGIN_M);

    skeleton.add_child(&mesh_instance);
    root.add_child(&skeleton);

    SkinnedPersonNodes {
        root,
        skeleton,
        mesh_instance,
    }
}

/// Apply a pure-Rust procedural pose (`hips_offset_m` additive on rest hips + 13 unit quaternions
/// `[x, y, z, w]`) directly onto a Godot `Skeleton3D` with zero heap allocations.
pub fn apply_pose_to_skeleton(
    skeleton: &mut Gd<Skeleton3D>,
    spec: &PersonSkeletonSpec,
    hips_offset_m: [f32; 3],
    bone_rotations: &[[f32; 4]; PERSON_BONE_COUNT],
) {
    let hips_rest = spec.rest_offset_m(PersonBone::Hips);
    skeleton.set_bone_pose_position(
        PersonBone::Hips.godot_index(),
        Vector3::new(
            hips_rest[0] + hips_offset_m[0],
            hips_rest[1] + hips_offset_m[1],
            hips_rest[2] + hips_offset_m[2],
        ),
    );
    for bone in PersonBone::ALL {
        let q = bone_rotations[bone.index()];
        skeleton
            .set_bone_pose_rotation(bone.godot_index(), Quaternion::new(q[0], q[1], q[2], q[3]));
    }
}

fn add_buffer_surface(mesh: &mut Gd<ArrayMesh>, sbuf: &SkinnedMeshBuffer) {
    let buf = &sbuf.mesh;
    let vcount = buf.positions.len();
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
    let tangents = buf.compute_tangents();

    // Pack 4 bone indices (i32) and 4 normalized weights (f32) per vertex for Godot 4 GPU skinning.
    let mut flat_bones = Vec::with_capacity(vcount * 4);
    let mut flat_weights = Vec::with_capacity(vcount * 4);
    let has_skin = sbuf.bone_indices.len() == vcount && sbuf.bone_weights.len() == vcount;
    for v in 0..vcount {
        let (bi, bw) = if has_skin {
            normalize_skin_tuple(sbuf.bone_indices[v], sbuf.bone_weights[v])
        } else {
            rigid_weight(PersonBone::Hips)
        };
        flat_bones.extend_from_slice(&bi);
        flat_weights.extend_from_slice(&bw);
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
        ArrayType::TANGENT.ord() as usize,
        &PackedFloat32Array::from(tangents.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::TEX_UV.ord() as usize,
        &PackedVector2Array::from(uvs.as_slice()).to_variant(),
    );
    if buf.colors.len() == vcount {
        // Builders author perceptual sRGB vertex colors; convert RGB to linear for Forward+
        // PBR (`StandardMaterial3D`) while keeping vertex alpha intact.
        let cols: Vec<Color> = buf
            .colors
            .iter()
            .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]).srgb_to_linear())
            .collect();
        arrays.set(
            ArrayType::COLOR.ord() as usize,
            &PackedColorArray::from(cols.as_slice()).to_variant(),
        );
    }
    arrays.set(
        ArrayType::BONES.ord() as usize,
        &PackedInt32Array::from(flat_bones.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::WEIGHTS.ord() as usize,
        &PackedFloat32Array::from(flat_weights.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(buf.indices.as_slice()).to_variant(),
    );
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
}
