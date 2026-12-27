//! Pure-Rust, Godot-free 13-bone humanoid skeleton specification and hybrid anatomical
//! linear-blend skinning (LBS) engine for Frizzy Foe's 30 stylized islander characters.
//!
//! # Shared Bone Contract
//! Bone indices `0..13` are shared byte-for-byte with `animation.rs` and Godot `Skeleton3D`/`Skin`:
//! - `0`: `Hips` (root, parent: `None`)
//! - `1`: `Spine` (parent: `Hips`)
//! - `2`: `Chest` (parent: `Spine`)
//! - `3`: `Neck` (parent: `Chest`)
//! - `4`: `Head` (parent: `Neck`)
//! - `5`: `UpperArmL` (`+X` character left, parent: `Chest`)
//! - `6`: `ForearmL` (parent: `UpperArmL`)
//! - `7`: `UpperArmR` (`-X` character right, parent: `Chest`)
//! - `8`: `ForearmR` (parent: `UpperArmR`)
//! - `9`: `ThighL` (`+X` character left, parent: `Hips`)
//! - `10`: `ShinL` (parent: `ThighL`)
//! - `11`: `ThighR` (`-X` character right, parent: `Hips`)
//! - `12`: `ShinR` (parent: `ThighR`)
//!
//! # Coordinate & Rest-Pose Invariant
//! - Model space: `+Y` up (`Y = 0.0` grounded shoe soles), `+Z` character forward, `+X` character LEFT.
//! - Each bone's Godot rest transform has identity rotation and local translation
//!   `joint[b] - joint[parent]` (`joint[Hips]` for root), while the Godot `Skin` inverse bind
//!   transform is pure translation `-joint[b]`. At rest pose, `G_rest[b] * B_inv[b] == I`, so
//!   every vertex stays at its exact sculpted bind coordinate, and rotating bone `b` pivots cleanly
//!   around `joint[b]`.

use crate::physics::people::materials::{PersonMeshSet, SkinnedMeshBuffer};

/// Total number of bones in the canonical stylized person rig.
pub const PERSON_BONE_COUNT: usize = 13;

/// Canonical 13-bone stylized humanoid skeleton enum (indices `0..13`, shared with `animation.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum PersonBone {
    Hips = 0,      // root (parent: None)
    Spine = 1,     // parent: Hips
    Chest = 2,     // parent: Spine
    Neck = 3,      // parent: Chest
    Head = 4,      // parent: Neck
    UpperArmL = 5, // parent: Chest (+X left side)
    ForearmL = 6,  // parent: UpperArmL
    UpperArmR = 7, // parent: Chest (-X right side)
    ForearmR = 8,  // parent: UpperArmR
    ThighL = 9,    // parent: Hips (+X left side)
    ShinL = 10,    // parent: ThighL
    ThighR = 11,   // parent: Hips (-X right side)
    ShinR = 12,    // parent: ThighR
}

impl PersonBone {
    /// All 13 bones in canonical parent-before-child topological order (`0..13`).
    pub const ALL: [PersonBone; PERSON_BONE_COUNT] = [
        Self::Hips,
        Self::Spine,
        Self::Chest,
        Self::Neck,
        Self::Head,
        Self::UpperArmL,
        Self::ForearmL,
        Self::UpperArmR,
        Self::ForearmR,
        Self::ThighL,
        Self::ShinL,
        Self::ThighR,
        Self::ShinR,
    ];

    /// Zero-based bone index (`0..13`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Signed bone index (`0..13`) for Godot `Skeleton3D`, `Skin`, and `ArrayType::BONES`.
    #[inline]
    pub const fn godot_index(self) -> i32 {
        self as i32
    }

    /// Parent bone in the acyclic hierarchy (`None` only for root `Hips`).
    #[inline]
    pub const fn parent(self) -> Option<PersonBone> {
        match self {
            Self::Hips => None,
            Self::Spine => Some(Self::Hips),
            Self::Chest => Some(Self::Spine),
            Self::Neck => Some(Self::Chest),
            Self::Head => Some(Self::Neck),
            Self::UpperArmL => Some(Self::Chest),
            Self::ForearmL => Some(Self::UpperArmL),
            Self::UpperArmR => Some(Self::Chest),
            Self::ForearmR => Some(Self::UpperArmR),
            Self::ThighL => Some(Self::Hips),
            Self::ShinL => Some(Self::ThighL),
            Self::ThighR => Some(Self::Hips),
            Self::ShinR => Some(Self::ThighR),
        }
    }

    /// Godot parent bone index (`-1` for root `Hips`, otherwise `0..13`).
    #[inline]
    pub const fn parent_index(self) -> i32 {
        match self.parent() {
            None => -1,
            Some(p) => p.godot_index(),
        }
    }

    /// Stable bone name used when populating Godot `Skeleton3D`.
    #[inline]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hips => "Hips",
            Self::Spine => "Spine",
            Self::Chest => "Chest",
            Self::Neck => "Neck",
            Self::Head => "Head",
            Self::UpperArmL => "UpperArmL",
            Self::ForearmL => "ForearmL",
            Self::UpperArmR => "UpperArmR",
            Self::ForearmR => "ForearmR",
            Self::ThighL => "ThighL",
            Self::ShinL => "ShinL",
            Self::ThighR => "ThighR",
            Self::ShinR => "ShinR",
        }
    }
}

/// Exact per-character bind-pose skeleton geometry and anatomical envelopes (meters, grounded `Y = 0`).
#[derive(Debug, Clone, Copy)]
pub struct PersonSkeletonSpec {
    /// Model-space bind joint pivot positions `[x, y, z]` in meters for all 13 [`PersonBone`]s.
    pub joint_positions_m: [[f32; 3]; PERSON_BONE_COUNT],
    /// Sculpted head ellipsoid center in model space (meters).
    pub head_center_m: [f32; 3],
    /// Sculpted head radius (meters).
    pub head_radius_m: f32,
    /// Left hand palm center in model space (meters).
    pub left_hand_pos_m: [f32; 3],
    /// Right hand palm center in model space (meters).
    pub right_hand_pos_m: [f32; 3],
    /// Left ankle joint center in model space (meters).
    pub left_ankle_pos_m: [f32; 3],
    /// Right ankle joint center in model space (meters).
    pub right_ankle_pos_m: [f32; 3],
    /// Half-width (`X`) of the sculpted torso ellipse (meters).
    pub torso_half_width_m: f32,
    /// Half-depth (`Z`) of the sculpted torso ellipse (meters).
    pub torso_half_depth_m: f32,
    /// Base arm capsule radius (meters).
    pub arm_radius_m: f32,
    /// Base thigh capsule radius (meters).
    pub thigh_radius_m: f32,
    /// Base neck cylinder radius (meters).
    pub neck_radius_m: f32,
}

impl PersonSkeletonSpec {
    /// Model-space bind position of `bone` (meters).
    #[inline]
    pub const fn joint_pos_m(&self, bone: PersonBone) -> [f32; 3] {
        self.joint_positions_m[bone.index()]
    }

    /// Parent-relative Godot `Skeleton3D` rest translation for `bone` (`joint[b] - joint[parent]`).
    #[inline]
    pub fn rest_offset_m(&self, bone: PersonBone) -> [f32; 3] {
        let j = self.joint_positions_m[bone.index()];
        match bone.parent() {
            None => j,
            Some(p) => sub3(j, self.joint_positions_m[p.index()]),
        }
    }

    /// Inverse bind translation for Godot `Skin::add_bind` (`-joint[b]`).
    #[inline]
    pub fn inverse_bind_origin_m(&self, bone: PersonBone) -> [f32; 3] {
        let j = self.joint_positions_m[bone.index()];
        [-j[0], -j[1], -j[2]]
    }

    /// Apply a uniform vertical shift `dy_m` (used by `PersonMeshSet::ground_to_zero()`).
    pub fn translate_y(&mut self, dy_m: f32) {
        for j in &mut self.joint_positions_m {
            j[1] += dy_m;
        }
        self.head_center_m[1] += dy_m;
        self.left_hand_pos_m[1] += dy_m;
        self.right_hand_pos_m[1] += dy_m;
        self.left_ankle_pos_m[1] += dy_m;
        self.right_ankle_pos_m[1] += dy_m;
    }
}

// ---------------------------------------------------------------------------
// Weight construction & normalization helpers
// ---------------------------------------------------------------------------

/// Build a rigid 1-bone skinning tuple `(indices, weights)` summing to `1.0`.
#[inline]
pub const fn rigid_weight(bone: PersonBone) -> ([i32; 4], [f32; 4]) {
    ([bone.godot_index(), 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
}

/// Build a normalized 2-bone linear blend skinning tuple `(indices, weights)`.
#[inline]
pub fn blend2_weight(
    bone_a: PersonBone,
    w_a: f32,
    bone_b: PersonBone,
    w_b: f32,
) -> ([i32; 4], [f32; 4]) {
    if bone_a == bone_b {
        return rigid_weight(bone_a);
    }
    let a = w_a.max(0.0);
    let b = w_b.max(0.0);
    let sum = a + b;
    if sum <= 1e-6 {
        return rigid_weight(bone_a);
    }
    let na = a / sum;
    let nb = b / sum;
    if nb <= 1e-5 {
        return rigid_weight(bone_a);
    }
    if na <= 1e-5 {
        return rigid_weight(bone_b);
    }
    if na >= nb {
        (
            [bone_a.godot_index(), bone_b.godot_index(), 0, 0],
            [na, nb, 0.0, 0.0],
        )
    } else {
        (
            [bone_b.godot_index(), bone_a.godot_index(), 0, 0],
            [nb, na, 0.0, 0.0],
        )
    }
}

/// Build a normalized 3-bone linear blend skinning tuple `(indices, weights)`.
#[inline]
pub fn blend3_weight(
    bone_a: PersonBone,
    w_a: f32,
    bone_b: PersonBone,
    w_b: f32,
    bone_c: PersonBone,
    w_c: f32,
) -> ([i32; 4], [f32; 4]) {
    let mut pairs = [
        (bone_a.godot_index(), w_a.max(0.0)),
        (bone_b.godot_index(), w_b.max(0.0)),
        (bone_c.godot_index(), w_c.max(0.0)),
    ];
    // Merge duplicate bone indices.
    for i in 0..3 {
        for j in (i + 1)..3 {
            if pairs[i].0 == pairs[j].0 {
                pairs[i].1 += pairs[j].1;
                pairs[j].1 = 0.0;
            }
        }
    }
    // Sort descending by weight so slot 0 always holds the dominant influence.
    if pairs[1].1 > pairs[0].1 {
        pairs.swap(0, 1);
    }
    if pairs[2].1 > pairs[1].1 {
        pairs.swap(1, 2);
    }
    if pairs[1].1 > pairs[0].1 {
        pairs.swap(0, 1);
    }
    let sum = pairs[0].1 + pairs[1].1 + pairs[2].1;
    if sum <= 1e-6 {
        return rigid_weight(bone_a);
    }
    let inv = sum.recip();
    let mut bones = [0_i32; 4];
    let mut weights = [0.0_f32; 4];
    for i in 0..3 {
        let w = pairs[i].1 * inv;
        if w > 1e-5 {
            bones[i] = pairs[i].0;
            weights[i] = w;
        }
    }
    normalize_skin_tuple(bones, weights)
}

/// Clamp bone indices to `0..13`, discard non-finite/negative weights, and normalize to `sum == 1.0`.
#[inline]
pub fn normalize_skin_tuple(mut bones: [i32; 4], mut weights: [f32; 4]) -> ([i32; 4], [f32; 4]) {
    let mut sum = 0.0_f32;
    for k in 0..4 {
        let b = bones[k];
        let w = weights[k];
        if !w.is_finite() || w <= 0.0 || !(0..PERSON_BONE_COUNT as i32).contains(&b) {
            bones[k] = 0;
            weights[k] = 0.0;
        } else {
            sum += w;
        }
    }
    if sum <= 1e-6 {
        return rigid_weight(PersonBone::Hips);
    }
    let inv = sum.recip();
    for w in &mut weights {
        *w *= inv;
    }
    (bones, weights)
}

// ---------------------------------------------------------------------------
// Anatomical smooth-blend skinning functions (used by primitives.rs & auto-skin)
// ---------------------------------------------------------------------------

/// Smooth C1 Hermite interpolation in `[0.0, 1.0]`.
#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom.abs() <= 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth vertical `Hips <-> Spine <-> Chest` skinning for torso shells and fitted torso clothing.
pub fn skin_torso_vertex(pos: [f32; 3], spec: &PersonSkeletonSpec) -> ([i32; 4], [f32; 4]) {
    let y = pos[1];
    let pelvis_y = spec.joint_pos_m(PersonBone::Hips)[1];
    let spine_y = spec.joint_pos_m(PersonBone::Spine)[1];
    let chest_y = spec.joint_pos_m(PersonBone::Chest)[1];
    let waist_span = (spine_y - pelvis_y).max(0.04);
    let upper_span = (chest_y - spine_y).max(0.04);

    if y <= pelvis_y + waist_span * 0.15 {
        return rigid_weight(PersonBone::Hips);
    }
    if y < spine_y + upper_span * 0.15 {
        let w_spine = smoothstep(pelvis_y + waist_span * 0.10, spine_y + upper_span * 0.10, y);
        return blend2_weight(PersonBone::Hips, 1.0 - w_spine, PersonBone::Spine, w_spine);
    }
    let w_chest = smoothstep(spine_y + upper_span * 0.05, chest_y + upper_span * 0.25, y);
    blend2_weight(PersonBone::Spine, 1.0 - w_chest, PersonBone::Chest, w_chest)
}

/// Smooth flared-skirt skinning: keeps waist/pelvis anchored to `Hips` and gently blends lower
/// hem with `ThighL`/`ThighR` smoothly across `X = 0` so skirts move with strides without ripping.
pub fn skin_skirt_vertex(
    pos: [f32; 3],
    spec: &PersonSkeletonSpec,
    bot_y_m: f32,
) -> ([i32; 4], [f32; 4]) {
    let pelvis_y = spec.joint_pos_m(PersonBone::Hips)[1];
    let y = pos[1];
    if y >= pelvis_y + 0.02 {
        return skin_torso_vertex(pos, spec);
    }
    let drop = smoothstep(pelvis_y + 0.02, bot_y_m.min(pelvis_y - 0.04), y);
    let leg_share = 0.50 * drop;
    let w_hips = 1.0 - leg_share;
    let half_span = (spec.torso_half_width_m * 0.65).max(0.06);
    let left_frac = smoothstep(-half_span, half_span, pos[0]);
    blend3_weight(
        PersonBone::Hips,
        w_hips,
        PersonBone::ThighL,
        leg_share * left_frac,
        PersonBone::ThighR,
        leg_share * (1.0 - left_frac),
    )
}

/// Smooth `Chest <-> Neck <-> Head` skinning for the neck cylinder.
pub fn skin_neck_vertex(pos: [f32; 3], spec: &PersonSkeletonSpec) -> ([i32; 4], [f32; 4]) {
    let y = pos[1];
    let neck_y = spec.joint_pos_m(PersonBone::Neck)[1];
    let head_y = spec.joint_pos_m(PersonBone::Head)[1];
    let mid_y = (neck_y + head_y) * 0.5;
    let span = (head_y - neck_y).max(0.02);

    if y <= mid_y {
        let w_neck = smoothstep(neck_y - span * 0.65, mid_y, y);
        blend2_weight(PersonBone::Chest, 1.0 - w_neck, PersonBone::Neck, w_neck)
    } else {
        let w_head = smoothstep(mid_y, head_y + span * 0.35, y);
        blend2_weight(PersonBone::Neck, 1.0 - w_head, PersonBone::Head, w_head)
    }
}

/// Smooth 2/3-bone skinning along a left (`is_left = true`) or right leg chain
/// (`Hips <-> Thigh <-> Shin`) using smoothstep falloffs over the hip and knee radii.
pub fn skin_leg_vertex(
    pos: [f32; 3],
    spec: &PersonSkeletonSpec,
    is_left: bool,
) -> ([i32; 4], [f32; 4]) {
    let (thigh_bone, shin_bone, ankle) = if is_left {
        (PersonBone::ThighL, PersonBone::ShinL, spec.left_ankle_pos_m)
    } else {
        (
            PersonBone::ThighR,
            PersonBone::ShinR,
            spec.right_ankle_pos_m,
        )
    };
    let hip = spec.joint_pos_m(thigh_bone);
    let knee = spec.joint_pos_m(shin_bone);

    let thigh_dir = normalize3(sub3(knee, hip));
    let shin_dir = normalize3(sub3(ankle, knee));
    let knee_bisect = bisect_dir(thigh_dir, shin_dir);

    let hip_blend_r = (spec.thigh_radius_m * 0.85).max(0.035);
    let knee_blend_r = (spec.thigh_radius_m * 0.72).max(0.032);

    let s_hip = dot3(sub3(pos, hip), thigh_dir);
    let w_hips = 0.55 * (1.0 - smoothstep(-hip_blend_r * 0.5, hip_blend_r, s_hip));

    let s_knee = dot3(sub3(pos, knee), knee_bisect);
    let w_shin_raw = smoothstep(-knee_blend_r, knee_blend_r, s_knee);
    let leg_rem = (1.0 - w_hips).max(0.0);

    blend3_weight(
        PersonBone::Hips,
        w_hips,
        thigh_bone,
        leg_rem * (1.0 - w_shin_raw),
        shin_bone,
        leg_rem * w_shin_raw,
    )
}

/// Smooth clavicle-to-deltoid skinning (`Chest <-> UpperArm`) for the sculpted shoulder bridge.
pub fn skin_clavicle_vertex(
    pos: [f32; 3],
    clav_anchor: [f32; 3],
    arm_start: [f32; 3],
    is_left: bool,
) -> ([i32; 4], [f32; 4]) {
    let upper_bone = if is_left {
        PersonBone::UpperArmL
    } else {
        PersonBone::UpperArmR
    };
    let seg = sub3(arm_start, clav_anchor);
    let len_sq = dot3(seg, seg).max(1e-6);
    let t = (dot3(sub3(pos, clav_anchor), seg) / len_sq).clamp(0.0, 1.0);
    let w_upper = 0.15 + 0.65 * smoothstep(0.0, 1.0, t);
    blend2_weight(PersonBone::Chest, 1.0 - w_upper, upper_bone, w_upper)
}

/// Smooth 2/3-bone skinning along a left (`is_left = true`) or right arm chain
/// (`Chest <-> UpperArm <-> Forearm`) using the elbow angle-bisector plane.
pub fn skin_arm_vertex(
    pos: [f32; 3],
    spec: &PersonSkeletonSpec,
    is_left: bool,
) -> ([i32; 4], [f32; 4]) {
    let (upper_bone, fore_bone, hand) = if is_left {
        (
            PersonBone::UpperArmL,
            PersonBone::ForearmL,
            spec.left_hand_pos_m,
        )
    } else {
        (
            PersonBone::UpperArmR,
            PersonBone::ForearmR,
            spec.right_hand_pos_m,
        )
    };
    let shoulder = spec.joint_pos_m(upper_bone);
    let elbow = spec.joint_pos_m(fore_bone);

    let upper_dir = normalize3(sub3(elbow, shoulder));
    let fore_dir = normalize3(sub3(hand, elbow));
    let elbow_bisect = bisect_dir(upper_dir, fore_dir);

    let shoulder_blend_r = (spec.arm_radius_m * 1.10).max(0.035);
    let elbow_blend_r = (spec.arm_radius_m * 0.75).max(0.028);

    let s_shoulder = dot3(sub3(pos, shoulder), upper_dir);
    let w_chest = 0.35 * (1.0 - smoothstep(-shoulder_blend_r * 0.45, shoulder_blend_r, s_shoulder));

    let s_elbow = dot3(sub3(pos, elbow), elbow_bisect);
    let w_fore_raw = smoothstep(-elbow_blend_r, elbow_blend_r, s_elbow);
    let arm_rem = (1.0 - w_chest).max(0.0);

    blend3_weight(
        PersonBone::Chest,
        w_chest,
        upper_bone,
        arm_rem * (1.0 - w_fore_raw),
        fore_bone,
        arm_rem * w_fore_raw,
    )
}

// ---------------------------------------------------------------------------
// Automatic anatomical skinning pass for custom sheet geometry & handheld props
// ---------------------------------------------------------------------------

/// Connected-component classification for unassigned vertices in custom sheet geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutoComponentKind {
    Rigid(PersonBone),
    Arm { is_left: bool },
    Leg { is_left: bool },
    TorsoOrSkirt,
}

/// Automatically skin all unassigned vertices across all 4 material channels of `set` using
/// connected-component classification + anatomical envelopes derived from `spec`.
///
/// Already-assigned vertices (tagged via `build_base_character`, `with_bone`, or `push_bone`)
/// are preserved untouched; every unassigned vertex receives normalized weights summing to `1.0`.
pub fn auto_skin_unassigned_vertices(set: &mut PersonMeshSet, spec: &PersonSkeletonSpec) {
    for buf in set.skinned_buffers_mut() {
        auto_skin_buffer(buf, spec);
    }
}

fn auto_skin_buffer(buf: &mut SkinnedMeshBuffer, spec: &PersonSkeletonSpec) {
    buf.ensure_skin_capacity();
    let vcount = buf.mesh.positions.len();
    if vcount == 0 {
        return;
    }

    // Identify unassigned vertices.
    let mut unassigned = vec![false; vcount];
    let mut any_unassigned = false;
    for i in 0..vcount {
        if !buf.is_vertex_assigned(i) {
            unassigned[i] = true;
            any_unassigned = true;
        }
    }
    if !any_unassigned {
        return;
    }

    // Group unassigned vertices into connected triangle components via Union-Find (O(V + T)).
    let mut dsu = DisjointSet::new(vcount);
    for tri in buf.mesh.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a < vcount && b < vcount && c < vcount {
            if unassigned[a] && unassigned[b] {
                dsu.union(a, b);
            }
            if unassigned[b] && unassigned[c] {
                dsu.union(b, c);
            }
            if unassigned[a] && unassigned[c] {
                dsu.union(a, c);
            }
        }
    }

    // Accumulate per-component bounds, centroid, and closest-vertex-to-hand distances.
    struct CompStats {
        min: [f32; 3],
        max: [f32; 3],
        sum: [f32; 3],
        count: usize,
        min_dist_lh: f32,
        min_dist_rh: f32,
    }
    let mut root_to_comp = vec![usize::MAX; vcount];
    let mut comps: Vec<CompStats> = Vec::new();

    for i in 0..vcount {
        if !unassigned[i] {
            continue;
        }
        let r = dsu.find(i);
        let p = buf.mesh.positions[i];
        let dlh = dist3(p, spec.left_hand_pos_m);
        let drh = dist3(p, spec.right_hand_pos_m);
        if root_to_comp[r] == usize::MAX {
            root_to_comp[r] = comps.len();
            comps.push(CompStats {
                min: p,
                max: p,
                sum: p,
                count: 1,
                min_dist_lh: dlh,
                min_dist_rh: drh,
            });
        } else {
            let cs = &mut comps[root_to_comp[r]];
            for k in 0..3 {
                cs.min[k] = cs.min[k].min(p[k]);
                cs.max[k] = cs.max[k].max(p[k]);
                cs.sum[k] += p[k];
            }
            cs.count += 1;
            cs.min_dist_lh = cs.min_dist_lh.min(dlh);
            cs.min_dist_rh = cs.min_dist_rh.min(drh);
        }
    }

    let comp_kinds: Vec<AutoComponentKind> = comps
        .iter()
        .map(|cs| {
            let inv = (cs.count as f32).recip();
            let center = [cs.sum[0] * inv, cs.sum[1] * inv, cs.sum[2] * inv];
            classify_component(center, cs.min, cs.max, cs.min_dist_lh, cs.min_dist_rh, spec)
        })
        .collect();

    // Assign final weights to every unassigned vertex.
    let skirt_bot_y = (spec.joint_pos_m(PersonBone::Hips)[1] * 0.35).max(0.08);
    for i in 0..vcount {
        if !unassigned[i] {
            continue;
        }
        let r = dsu.find(i);
        let kind = comp_kinds[root_to_comp[r]];
        let p = buf.mesh.positions[i];
        let (bones, weights) = match kind {
            AutoComponentKind::Rigid(bone) => rigid_weight(bone),
            AutoComponentKind::Arm { is_left } => skin_arm_vertex(p, spec, is_left),
            AutoComponentKind::Leg { is_left } => skin_leg_vertex(p, spec, is_left),
            AutoComponentKind::TorsoOrSkirt => {
                let pelvis_y = spec.joint_pos_m(PersonBone::Hips)[1];
                if p[1] < pelvis_y - 0.02 {
                    skin_skirt_vertex(p, spec, skirt_bot_y)
                } else {
                    skin_torso_vertex(p, spec)
                }
            }
        };
        let (bones, weights) = normalize_skin_tuple(bones, weights);
        buf.bone_indices[i] = bones;
        buf.bone_weights[i] = weights;
    }
}

/// Classify a connected component of custom unassigned vertices into its canonical anatomical target.
fn classify_component(
    center: [f32; 3],
    cmin: [f32; 3],
    cmax: [f32; 3],
    min_dist_lh: f32,
    min_dist_rh: f32,
    spec: &PersonSkeletonSpec,
) -> AutoComponentKind {
    let head_c = spec.head_center_m;
    let head_r = spec.head_radius_m;
    let neck_y = spec.joint_pos_m(PersonBone::Neck)[1];
    let pelvis_y = spec.joint_pos_m(PersonBone::Hips)[1];
    let spine_y = spec.joint_pos_m(PersonBone::Spine)[1];

    let lh = spec.left_hand_pos_m;
    let rh = spec.right_hand_pos_m;
    let le = spec.joint_pos_m(PersonBone::ForearmL);
    let re = spec.joint_pos_m(PersonBone::ForearmR);
    let ls = spec.joint_pos_m(PersonBone::UpperArmL);
    let rs = spec.joint_pos_m(PersonBone::UpperArmR);

    let l_hip = spec.joint_pos_m(PersonBone::ThighL);
    let r_hip = spec.joint_pos_m(PersonBone::ThighR);
    let l_ankle = spec.left_ankle_pos_m;
    let r_ankle = spec.right_ankle_pos_m;

    let d_head = dist3(center, head_c);
    let d_lh = dist3(center, lh);
    let d_rh = dist3(center, rh);
    let d_fore_l = dist_point_segment(center, le, lh);
    let d_fore_r = dist_point_segment(center, re, rh);
    let d_upper_l = dist_point_segment(center, ls, le);
    let d_upper_r = dist_point_segment(center, rs, re);

    let spans_centerline =
        cmin[0] < -spec.torso_half_width_m * 0.40 && cmax[0] > spec.torso_half_width_m * 0.40;

    // 1. Rigid Head: skull, hair, hats, wide brims, ears, headphones, forehead sunglasses, ponytails.
    let head_horiz = ((center[0] - head_c[0]).powi(2) + (center[2] - head_c[2]).powi(2)).sqrt();
    let closer_to_raised_hand = d_head > head_r * 1.05
        && (min_dist_lh < 0.09 || min_dist_rh < 0.09 || d_lh.min(d_rh) + 0.04 < d_head);
    if !closer_to_raised_hand {
        let in_head_sphere = d_head <= head_r * 1.42 && center[1] >= neck_y + 0.005;
        let in_hat_or_crown = center[1] >= head_c[1] + head_r * 0.12 && head_horiz <= head_r * 2.15;
        let is_ponytail_or_hood = d_head <= head_r * 1.72
            && center[1] >= neck_y + 0.02
            && center[2] < head_c[2] + head_r * 0.25;
        if in_head_sphere || in_hat_or_crown || is_ponytail_or_hood {
            return AutoComponentKind::Rigid(PersonBone::Head);
        }
    }

    // 2. Rigid Shoe / Ankle accents (high-top collars, shearling boot cuffs, loafer straps, slipper eyes).
    let l_ankle_xz = dist_xz(center, l_ankle);
    let r_ankle_xz = dist_xz(center, r_ankle);
    if center[1] <= l_ankle[1] + 0.095 && center[0] >= -0.01 && l_ankle_xz <= 0.155 {
        return AutoComponentKind::Rigid(PersonBone::ShinL);
    }
    if center[1] <= r_ankle[1] + 0.095 && center[0] <= 0.01 && r_ankle_xz <= 0.155 {
        return AutoComponentKind::Rigid(PersonBone::ShinR);
    }

    // 3. Single-handed front/side grip check BEFORE chest-cradle so a one-handed prop held near
    //    the chest (PoliceOfficer donut, OfficeCommuter coffee cup, VarsityJacketTeen soda cup,
    //    BeretArtist palette) binds solidly to the holding forearm rather than Chest, while
    //    two-handed cradled props (books, teddy bear) and chest-hanging camera still bind to Chest.
    let single_hand_l =
        !spans_centerline && (min_dist_lh <= 0.075 || d_lh <= 0.13) && d_rh > d_lh + 0.09;
    let single_hand_r =
        !spans_centerline && (min_dist_rh <= 0.075 || d_rh <= 0.13) && d_lh > d_rh + 0.09;
    if single_hand_l
        && (is_outside_torso_ellipse(center, spec, 0.90)
            || center[2] > spec.torso_half_depth_m * 1.02)
    {
        return AutoComponentKind::Rigid(PersonBone::ForearmL);
    }
    if single_hand_r
        && (is_outside_torso_ellipse(center, spec, 0.90)
            || center[2] > spec.torso_half_depth_m * 1.02)
    {
        return AutoComponentKind::Rigid(PersonBone::ForearmR);
    }

    // 4. Chest-cradled centered props (stacked books, plush teddy bear, retro camera on strap).
    //    Bind solidly to Chest so two-handed cradled objects NEVER tear between ForearmL & ForearmR!
    let in_front_chest_cradle = center[1] >= pelvis_y - 0.04
        && center[1] <= neck_y + 0.04
        && center[0].abs() <= spec.torso_half_width_m * 0.85
        && center[2] >= spec.torso_half_depth_m * 1.08;
    if in_front_chest_cradle && !spans_centerline {
        return AutoComponentKind::Rigid(PersonBone::Chest);
    }
    if spans_centerline
        && center[1] >= spine_y - 0.06
        && center[1] <= neck_y + 0.04
        && center[2] >= spec.torso_half_depth_m * 1.18
        && (cmax[1] - cmin[1]) <= (neck_y - pelvis_y) * 0.72
    {
        return AutoComponentKind::Rigid(PersonBone::Chest);
    }

    // 5. Handheld props bound rigidly to ForearmL or ForearmR (baskets, watering cans, tongs,
    //    donuts, spatulas, blueprints, briefcases, coffee cups, palettes, tote bags, skateboards,
    //    soda cups, paper airplanes, wristwatches).
    if !spans_centerline {
        let is_left_prop = is_handheld_prop_for_side(
            center,
            min_dist_lh,
            d_lh,
            d_fore_l,
            lh,
            l_hip,
            l_ankle,
            1.0,
            spec,
        );
        let is_right_prop = is_handheld_prop_for_side(
            center,
            min_dist_rh,
            d_rh,
            d_fore_r,
            rh,
            r_hip,
            r_ankle,
            -1.0,
            spec,
        );
        match (is_left_prop, is_right_prop) {
            (true, false) => return AutoComponentKind::Rigid(PersonBone::ForearmL),
            (false, true) => return AutoComponentKind::Rigid(PersonBone::ForearmR),
            (true, true) => {
                return if d_lh <= d_rh {
                    AutoComponentKind::Rigid(PersonBone::ForearmL)
                } else {
                    AutoComponentKind::Rigid(PersonBone::ForearmR)
                };
            }
            (false, false) => {}
        }
    }

    // 5. Sleeve & arm clothing accents (rolled sleeves, sleeve stripes, puffer sleeve baffles).
    if !spans_centerline {
        let d_arm_l = d_upper_l.min(d_fore_l);
        let d_arm_r = d_upper_r.min(d_fore_r);
        let outside_torso = is_outside_torso_ellipse(center, spec, 0.96);
        let arm_thresh = spec.arm_radius_m * 2.15;
        if outside_torso && d_arm_l <= arm_thresh && center[0] > 0.0 && d_arm_l <= d_arm_r {
            return AutoComponentKind::Arm { is_left: true };
        }
        if outside_torso && d_arm_r <= arm_thresh && center[0] < 0.0 && d_arm_r < d_arm_l {
            return AutoComponentKind::Arm { is_left: false };
        }
    }

    // 6. Neck / collar / backpack / rear hood details sitting near neck/upper back.
    if center[1] >= neck_y - 0.045
        && center[1] <= neck_y + 0.075
        && center[0].abs() <= spec.torso_half_width_m * 1.15
    {
        return AutoComponentKind::Rigid(PersonBone::Chest);
    }

    // 7. Below pelvis: rear-protruding tails bind to Hips; skirt accents vs individual leg details.
    if center[1] < pelvis_y - 0.02 {
        if center[2] < -spec.torso_half_depth_m * 1.05 {
            return AutoComponentKind::Rigid(PersonBone::Hips);
        }
        if spans_centerline || center[0].abs() < spec.torso_half_width_m * 0.28 {
            return AutoComponentKind::TorsoOrSkirt;
        }
        let d_leg_l = dist_point_segment(center, l_hip, l_ankle);
        let d_leg_r = dist_point_segment(center, r_hip, r_ankle);
        let is_left = if center[0] >= 0.0 {
            d_leg_l <= d_leg_r + 0.02
        } else {
            d_leg_l + 0.02 < d_leg_r
        };
        return AutoComponentKind::Leg { is_left };
    }

    // 8. Default torso/waist/back detailing (plaid grids, embroidery, buttons, zippers, dino tail).
    AutoComponentKind::TorsoOrSkirt
}

#[allow(clippy::too_many_arguments)]
fn is_handheld_prop_for_side(
    center: [f32; 3],
    min_dist_hand: f32,
    d_hand: f32,
    d_forearm: f32,
    hand: [f32; 3],
    hip: [f32; 3],
    ankle: [f32; 3],
    side: f32,
    spec: &PersonSkeletonSpec,
) -> bool {
    let outside_torso = is_outside_torso_ellipse(center, spec, 0.90)
        || center[1] > spec.joint_pos_m(PersonBone::Neck)[1]
        || center[2] > spec.torso_half_depth_m * 1.05;
    if !outside_torso {
        return false;
    }

    // Direct contact or very close proximity to the hand/wrist (donuts, coffee cup, paper plane,
    // soda cup, wristwatch, tongs handle, palette).
    let d_leg = dist_point_segment(center, hip, ankle);
    if (min_dist_hand <= 0.075 || d_hand <= 0.145) && d_hand < d_leg + 0.04 {
        return true;
    }

    // Hanging or tall extended handheld prop aligned with a side-held hand (apple basket & apples,
    // watering can & spout, briefcase, tote bag, skateboard, tall BBQ tongs, spatula, blueprints).
    let hand_out_side = side * hand[0] >= spec.torso_half_width_m * 0.76;
    let on_same_side = side * center[0] >= spec.torso_half_width_m * 0.55;
    let laterally_outside_leg = side * center[0] >= side * hip[0] + spec.thigh_radius_m * 1.28;
    let horiz_near_hand =
        (center[0] - hand[0]).abs() <= 0.16 && (center[2] - hand[2]).abs() <= 0.25;
    let vert_in_prop_band = center[1] >= 0.02 && (center[1] - hand[1]).abs() <= 0.38;

    if hand_out_side
        && on_same_side
        && horiz_near_hand
        && vert_in_prop_band
        && (laterally_outside_leg || d_hand < d_leg || d_forearm < d_leg)
    {
        return true;
    }

    false
}

#[inline]
fn is_outside_torso_ellipse(p: [f32; 3], spec: &PersonSkeletonSpec, scale: f32) -> bool {
    let rx = (spec.torso_half_width_m * scale).max(0.05);
    let rz = (spec.torso_half_depth_m * scale).max(0.05);
    let nx = p[0] / rx;
    let nz = p[2] / rz;
    nx * nx + nz * nz > 1.0
}

// ---------------------------------------------------------------------------
// Internal geometry & Disjoint-Set Union helpers
// ---------------------------------------------------------------------------

struct DisjointSet {
    parent: Vec<usize>,
}

impl DisjointSet {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let p = self.parent[x];
            self.parent[x] = self.parent[p];
            x = p;
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = sub3(a, b);
    dot3(d, d).sqrt()
}

#[inline]
fn dist_xz(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dz = a[2] - b[2];
    (dx * dx + dz * dz).sqrt()
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = dot3(v, v);
    if len_sq <= 1e-12 {
        return [0.0, -1.0, 0.0];
    }
    let inv = len_sq.sqrt().recip();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

/// Angle-bisector plane normal separating an incoming parent segment direction `dir_in`
/// from an outgoing child segment direction `dir_out`.
#[inline]
fn bisect_dir(dir_in: [f32; 3], dir_out: [f32; 3]) -> [f32; 3] {
    let sum = add3(dir_in, dir_out);
    if dot3(sum, sum) > 1e-4 {
        normalize3(sum)
    } else {
        dir_out
    }
}

#[inline]
fn dist_point_segment(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let ab = sub3(b, a);
    let ap = sub3(p, a);
    let ab_sq = dot3(ab, ab);
    let t = if ab_sq <= 1e-10 {
        0.0
    } else {
        (dot3(ap, ab) / ab_sq).clamp(0.0, 1.0)
    };
    let closest = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    dist3(p, closest)
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (hierarchy, rest-pose identity, all 30 characters!)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::people::primitives::{
        BodyProportion, CharacterBaseSpec, HatStyle, add_hat, build_base_character,
    };
    use crate::physics::people::{PersonKind, build_person_mesh_set};

    #[test]
    fn bone_hierarchy_is_acyclic_tree_rooted_at_hips() {
        assert_eq!(PersonBone::ALL.len(), PERSON_BONE_COUNT);
        assert_eq!(PersonBone::Hips.index(), 0);
        assert_eq!(PersonBone::Hips.parent(), None);
        assert_eq!(PersonBone::Hips.parent_index(), -1);

        for (i, &bone) in PersonBone::ALL.iter().enumerate() {
            assert_eq!(bone.index(), i);
            assert_eq!(bone.godot_index(), i as i32);
            assert!(!bone.name().is_empty());

            // Walk parent chain to root and ensure strictly decreasing topological index (acyclic).
            let mut cur = bone;
            let mut steps = 0usize;
            while let Some(p) = cur.parent() {
                assert!(
                    p.index() < cur.index(),
                    "bone {:?} parent {:?} must have smaller index",
                    cur,
                    p
                );
                cur = p;
                steps += 1;
                assert!(steps <= PERSON_BONE_COUNT, "cycle detected at {:?}", bone);
            }
            assert_eq!(
                cur,
                PersonBone::Hips,
                "bone {:?} did not reach Hips root",
                bone
            );
        }
    }

    #[test]
    fn rest_offsets_telescope_to_exact_bind_positions_and_cancel_inverse_bind() {
        let mut set = PersonMeshSet::new();
        let _rig = build_base_character(&mut set, &CharacterBaseSpec::default());
        set.ground_to_zero();
        let spec = set.skeleton().expect("skeleton spec must be recorded");

        // Accumulate rest global translations and confirm G_rest[b] + B_inv[b] == [0, 0, 0].
        let mut global = [[0.0_f32; 3]; PERSON_BONE_COUNT];
        for bone in PersonBone::ALL {
            let off = spec.rest_offset_m(bone);
            global[bone.index()] = match bone.parent() {
                None => off,
                Some(p) => add3(global[p.index()], off),
            };
            let inv = spec.inverse_bind_origin_m(bone);
            let net = add3(global[bone.index()], inv);
            for k in 0..3 {
                assert!(
                    net[k].abs() < 1e-5,
                    "bone {:?} rest*inv_bind non-zero: {net:?}",
                    bone
                );
            }
        }
    }

    #[test]
    fn all_30_people_have_valid_normalized_weights_and_expected_anatomical_bindings() {
        for &kind in &PersonKind::ALL {
            let set = build_person_mesh_set(kind);
            let spec = set
                .skeleton()
                .unwrap_or_else(|| panic!("{}: missing PersonSkeletonSpec", kind.slug()));

            // Skeleton joints must be finite, grounded above Y = 0, and anatomically ordered.
            for bone in PersonBone::ALL {
                let j = spec.joint_pos_m(bone);
                assert!(
                    j[0].is_finite() && j[1].is_finite() && j[2].is_finite(),
                    "{}: non-finite joint {:?}: {j:?}",
                    kind.slug(),
                    bone
                );
                assert!(
                    j[1] > 0.0,
                    "{}: joint {:?} below ground: {j:?}",
                    kind.slug(),
                    bone
                );
            }
            assert!(
                spec.joint_pos_m(PersonBone::Hips)[1] < spec.joint_pos_m(PersonBone::Spine)[1]
                    && spec.joint_pos_m(PersonBone::Spine)[1]
                        < spec.joint_pos_m(PersonBone::Chest)[1]
                    && spec.joint_pos_m(PersonBone::Chest)[1]
                        < spec.joint_pos_m(PersonBone::Neck)[1]
                    && spec.joint_pos_m(PersonBone::Neck)[1]
                        < spec.joint_pos_m(PersonBone::Head)[1],
                "{}: spine/neck/head vertical ordering violated",
                kind.slug()
            );

            let mut bone_vert_counts = [0usize; PERSON_BONE_COUNT];
            let mut total_verts = 0usize;

            for (ch_idx, buf) in set.skinned_buffers().iter().enumerate() {
                let vcount = buf.mesh.positions.len();
                assert_eq!(
                    buf.bone_indices.len(),
                    vcount,
                    "{} ch {ch_idx}: bone_indices length mismatch",
                    kind.slug()
                );
                assert_eq!(
                    buf.bone_weights.len(),
                    vcount,
                    "{} ch {ch_idx}: bone_weights length mismatch",
                    kind.slug()
                );
                total_verts += vcount;

                for v in 0..vcount {
                    let bi = buf.bone_indices[v];
                    let bw = buf.bone_weights[v];
                    let mut sum = 0.0_f32;
                    let mut dom_bone = 0usize;
                    let mut dom_w = -1.0_f32;
                    for k in 0..4 {
                        assert!(
                            (0..PERSON_BONE_COUNT as i32).contains(&bi[k]),
                            "{} ch {ch_idx} v {v}: invalid bone index {}",
                            kind.slug(),
                            bi[k]
                        );
                        assert!(
                            bw[k].is_finite() && bw[k] >= 0.0 && bw[k] <= 1.0001,
                            "{} ch {ch_idx} v {v}: invalid bone weight {}",
                            kind.slug(),
                            bw[k]
                        );
                        sum += bw[k];
                        if bw[k] > dom_w {
                            dom_w = bw[k];
                            dom_bone = bi[k] as usize;
                        }
                    }
                    assert!(
                        (sum - 1.0).abs() < 1e-4,
                        "{} ch {ch_idx} v {v}: weights sum to {sum} != 1.0 ({bw:?})",
                        kind.slug()
                    );
                    bone_vert_counts[dom_bone] += 1;
                }
            }

            assert!(
                total_verts > 500,
                "{}: unexpectedly few vertices",
                kind.slug()
            );
            // Every character must have vertices bound to Head, Chest, arms, and both legs/shoes.
            for required in [
                PersonBone::Hips,
                PersonBone::Chest,
                PersonBone::Head,
                PersonBone::UpperArmL,
                PersonBone::ForearmL,
                PersonBone::UpperArmR,
                PersonBone::ForearmR,
                PersonBone::ThighL,
                PersonBone::ShinL,
                PersonBone::ThighR,
                PersonBone::ShinR,
            ] {
                assert!(
                    bone_vert_counts[required.index()] > 0,
                    "{}: bone {:?} has zero dominant vertices",
                    kind.slug(),
                    required
                );
            }
        }
    }

    #[test]
    fn head_hat_and_eyes_bind_rigidly_to_head_and_shoes_bind_to_shins() {
        let mut set = PersonMeshSet::new();
        let spec_cfg = CharacterBaseSpec {
            proportion: BodyProportion::Adult,
            ..CharacterBaseSpec::default()
        };
        let rig = build_base_character(&mut set, &spec_cfg);
        add_hat(
            &mut set,
            &rig,
            HatStyle::StrawSunHat {
                crown_color: [0.88, 0.74, 0.46, 1.0],
                band_color: [0.38, 0.24, 0.16, 1.0],
            },
        );
        set.ground_to_zero();
        let skel = set.skeleton().unwrap();

        // All glossy vertices on default character are the eyes -> 100% rigid Head!
        assert!(!set.glossy.mesh.is_empty());
        for v in 0..set.glossy.mesh.positions.len() {
            assert_eq!(
                set.glossy.bone_indices[v][0],
                PersonBone::Head.godot_index(),
                "eye vertex {v} must bind to Head"
            );
            assert!((set.glossy.bone_weights[v][0] - 1.0).abs() < 1e-5);
        }

        // Topmost hat vertices -> 100% rigid Head!
        let mut hat_checked = 0usize;
        for (v, p) in set.matte.mesh.positions.iter().enumerate() {
            if p[1] > skel.head_center_m[1] + skel.head_radius_m * 0.65 {
                assert_eq!(
                    set.matte.bone_indices[v][0],
                    PersonBone::Head.godot_index(),
                    "hat vertex {v} at {p:?} must bind to Head"
                );
                assert!((set.matte.bone_weights[v][0] - 1.0).abs() < 1e-5);
                hat_checked += 1;
            }
        }
        assert!(hat_checked > 20);

        // Ground-contact shoe sole vertices -> 100% rigid ShinL (+X) or ShinR (-X)!
        let mut left_shoe_verts = 0usize;
        let mut right_shoe_verts = 0usize;
        for (v, p) in set.matte.mesh.positions.iter().enumerate() {
            if p[1] < 0.04 {
                let expected = if p[0] >= 0.0 {
                    left_shoe_verts += 1;
                    PersonBone::ShinL
                } else {
                    right_shoe_verts += 1;
                    PersonBone::ShinR
                };
                assert_eq!(
                    set.matte.bone_indices[v][0],
                    expected.godot_index(),
                    "shoe vertex {v} at {p:?} must bind to {:?}",
                    expected
                );
                assert!((set.matte.bone_weights[v][0] - 1.0).abs() < 1e-5);
            }
        }
        assert!(left_shoe_verts > 10 && right_shoe_verts > 10);
    }

    #[test]
    fn handheld_props_bind_solidly_to_holding_forearm_without_leg_bleed() {
        // Check a broad spread of hanging, raised, side-held, and front-held props across sheets.
        let prop_checks: [(PersonKind, PersonBone, [f32; 3], f32); 12] = [
            // OrchardFarmer: left hand holds apple basket (+X)
            (
                PersonKind::OrchardFarmer,
                PersonBone::ForearmL,
                [0.0, -0.14, 0.0],
                0.14,
            ),
            // GardenGrandma: right hand holds sage watering can (-X)
            (
                PersonKind::GardenGrandma,
                PersonBone::ForearmR,
                [0.0, -0.12, 0.0],
                0.14,
            ),
            // BbqDad: left hand holds silver grill tongs (+X)
            (
                PersonKind::BbqDad,
                PersonBone::ForearmL,
                [0.0, 0.14, 0.0],
                0.14,
            ),
            // PoliceOfficer: right hand holds sprinkled donut (-X)
            (
                PersonKind::PoliceOfficer,
                PersonBone::ForearmR,
                [0.0, 0.02, 0.04],
                0.11,
            ),
            // Chef: left hand holds wooden spatula (+X)
            (
                PersonKind::Chef,
                PersonBone::ForearmL,
                [0.0, 0.12, 0.02],
                0.12,
            ),
            // ConstructionWorker: right hand holds rolled blueprints (-X)
            (
                PersonKind::ConstructionWorker,
                PersonBone::ForearmR,
                [0.0, 0.0, 0.04],
                0.14,
            ),
            // OfficeCommuter: left hand holds takeaway coffee cup (+X)
            (
                PersonKind::OfficeCommuter,
                PersonBone::ForearmL,
                [0.0, 0.04, 0.02],
                0.11,
            ),
            // OfficeCommuter: right hand holds briefcase (-X)
            (
                PersonKind::OfficeCommuter,
                PersonBone::ForearmR,
                [0.0, -0.14, 0.0],
                0.14,
            ),
            // BeretArtist: left hand holds paint palette & brush (+X)
            (
                PersonKind::BeretArtist,
                PersonBone::ForearmL,
                [0.0, 0.0, 0.04],
                0.13,
            ),
            // LavenderShopper: left hand holds canvas tote bag (+X)
            (
                PersonKind::LavenderShopper,
                PersonBone::ForearmL,
                [0.0, -0.12, 0.0],
                0.14,
            ),
            // SkaterBoy: left hand holds skateboard (+X)
            (
                PersonKind::SkaterBoy,
                PersonBone::ForearmL,
                [0.0, 0.0, 0.0],
                0.16,
            ),
            // PaperPlaneBoy: right hand aims paper airplane (-X)
            (
                PersonKind::PaperPlaneBoy,
                PersonBone::ForearmR,
                [0.0, 0.05, 0.06],
                0.14,
            ),
        ];

        for (kind, expected_bone, offset_from_hand, radius) in prop_checks {
            let set = build_person_mesh_set(kind);
            let skel = set.skeleton().unwrap();
            let hand = match expected_bone {
                PersonBone::ForearmL => skel.left_hand_pos_m,
                PersonBone::ForearmR => skel.right_hand_pos_m,
                _ => unreachable!(),
            };
            let probe = add3(hand, offset_from_hand);
            let mut matched = 0usize;
            let mut on_expected = 0usize;
            for buf in set.skinned_buffers() {
                for (v, &p) in buf.mesh.positions.iter().enumerate() {
                    if dist3(p, probe) <= radius {
                        matched += 1;
                        if buf.bone_indices[v][0] == expected_bone.godot_index() {
                            on_expected += 1;
                        }
                    }
                }
            }
            assert!(
                matched > 10,
                "{}: probe at {probe:?} found too few prop vertices ({matched})",
                kind.slug()
            );
            let ratio = on_expected as f32 / matched as f32;
            assert!(
                ratio >= 0.85,
                "{}: expected >=85% of prop vertices near {probe:?} on {:?}, got {:.1}% ({on_expected}/{matched})",
                kind.slug(),
                expected_bone,
                ratio * 100.0
            );
        }
    }

    #[test]
    fn r2_regression_dino_tail_teddy_bear_donut_sprinkles_and_raincoat_pigtails() {
        // 1. DinoOnesieKid: rear curved tail & dorsal tail spikes must bind to Hips (not legs!).
        let dino = build_person_mesh_set(PersonKind::DinoOnesieKid);
        let dino_skel = dino.skeleton().unwrap();
        let mut tail_verts = 0usize;
        for (v, &p) in dino.matte.mesh.positions.iter().enumerate() {
            if p[0] < -0.06
                && p[2] < -dino_skel.torso_half_depth_m * 1.15
                && p[1] < dino_skel.joint_pos_m(PersonBone::Spine)[1]
            {
                tail_verts += 1;
                assert_eq!(
                    dino.matte.bone_indices[v][0],
                    PersonBone::Hips.godot_index(),
                    "DinoOnesieKid tail vertex {v} at {p:?} must bind to Hips"
                );
            }
        }
        assert!(tail_verts > 40, "expected DinoOnesieKid tail vertices, got {tail_verts}");

        // 2. TeddyBearToddler: entire plush teddy bear (including upper ears!) must bind to Chest, never Head!
        let toddler = build_person_mesh_set(PersonKind::TeddyBearToddler);
        let tod_skel = toddler.skeleton().unwrap();
        let mut bear_verts = 0usize;
        for buf in toddler.skinned_buffers() {
            for (v, &p) in buf.mesh.positions.iter().enumerate() {
                if p[2] > 0.21
                    && p[1] >= tod_skel.joint_pos_m(PersonBone::Chest)[1]
                    && p[1] <= tod_skel.joint_pos_m(PersonBone::Head)[1] + 0.08
                {
                    let b = buf.bone_indices[v][0];
                    assert_ne!(
                        b,
                        PersonBone::Head.godot_index(),
                        "TeddyBearToddler bear vertex {v} at {p:?} must never bind to Head"
                    );
                    if b == PersonBone::Chest.godot_index() {
                        bear_verts += 1;
                    }
                }
            }
        }
        assert!(bear_verts > 80, "expected plush teddy bear vertices on Chest, got {bear_verts}");

        // 3. PoliceOfficer: ALL glossy vertices near right hand (pink icing + all 14 rainbow sprinkles!) -> ForearmR!
        let officer = build_person_mesh_set(PersonKind::PoliceOfficer);
        let off_skel = officer.skeleton().unwrap();
        let mut donut_glossy = 0usize;
        for (v, &p) in officer.glossy.mesh.positions.iter().enumerate() {
            if dist3(p, off_skel.right_hand_pos_m) < 0.16 {
                donut_glossy += 1;
                assert_eq!(
                    officer.glossy.bone_indices[v][0],
                    PersonBone::ForearmR.godot_index(),
                    "PoliceOfficer donut icing/sprinkle vertex {v} at {p:?} must bind to ForearmR"
                );
                assert!((officer.glossy.bone_weights[v][0] - 1.0).abs() < 1e-5);
            }
        }
        assert!(donut_glossy > 100, "expected glossy donut + sprinkles, got {donut_glossy}");

        // 4. YellowRaincoatGirl: pigtails & hair ties peeking below hood sides -> 100% rigid Head!
        let raincoat = build_person_mesh_set(PersonKind::YellowRaincoatGirl);
        let rc_skel = raincoat.skeleton().unwrap();
        let head_c = rc_skel.head_center_m;
        let head_r = rc_skel.head_radius_m;
        let mut pigtail_verts = 0usize;
        for (v, &p) in raincoat.matte.mesh.positions.iter().enumerate() {
            if p[0].abs() > head_r * 1.05
                && p[1] > head_c[1] - head_r * 1.15
                && p[1] < head_c[1] - head_r * 0.35
            {
                pigtail_verts += 1;
                assert_eq!(
                    raincoat.matte.bone_indices[v][0],
                    PersonBone::Head.godot_index(),
                    "YellowRaincoatGirl pigtail vertex {v} at {p:?} must bind to Head"
                );
                assert!((raincoat.matte.bone_weights[v][0] - 1.0).abs() < 1e-5);
            }
        }
        assert!(pigtail_verts > 40, "expected YellowRaincoatGirl pigtail vertices, got {pigtail_verts}");
    }
}
