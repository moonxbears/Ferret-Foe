//! Pure-Rust (Godot-free) 26-bone ferret skeleton definition, rest geometry, quaternion math,
//! and animated pose + facial expression snapshot (`FerretPose`).
//!
//! # Coordinate Convention
//! - `+Y` = Up (`Y = 0.0` is ground plane / paw sole level)
//! - `+Z` = Ferret Forward (nose direction)
//! - `+X` = Ferret Left (right-handed Y-up: `+X × +Y = +Z`)
//! - Every bone uses an identity rest rotation so procedural pose rotations operate in
//!   intuitive local axes (`+X` pitch nose down, `+Y` yaw left, `+Z` roll right).

/// Total number of bones in the canonical ferret skeleton.
pub const BONE_COUNT: usize = 26;

/// Canonical 26-bone skeleton for Frizzy Foe's stylized ferret.
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FerretBone {
    Root = 0,
    Pelvis = 1,
    SpineMid = 2,
    Chest = 3,
    Neck = 4,
    Head = 5,
    Jaw = 6,
    Tongue = 7,
    EarL = 8,
    EarR = 9,
    Tail0 = 10,
    Tail1 = 11,
    Tail2 = 12,
    Tail3 = 13,
    FrontUpperL = 14,
    FrontLowerL = 15,
    FrontPawL = 16,
    FrontUpperR = 17,
    FrontLowerR = 18,
    FrontPawR = 19,
    RearUpperL = 20,
    RearLowerL = 21,
    RearPawL = 22,
    RearUpperR = 23,
    RearLowerR = 24,
    RearPawR = 25,
}

impl FerretBone {
    /// All 26 bones in strict topological order (`parent < child`).
    pub const ALL: [FerretBone; BONE_COUNT] = [
        Self::Root,
        Self::Pelvis,
        Self::SpineMid,
        Self::Chest,
        Self::Neck,
        Self::Head,
        Self::Jaw,
        Self::Tongue,
        Self::EarL,
        Self::EarR,
        Self::Tail0,
        Self::Tail1,
        Self::Tail2,
        Self::Tail3,
        Self::FrontUpperL,
        Self::FrontLowerL,
        Self::FrontPawL,
        Self::FrontUpperR,
        Self::FrontLowerR,
        Self::FrontPawR,
        Self::RearUpperL,
        Self::RearLowerL,
        Self::RearPawL,
        Self::RearUpperR,
        Self::RearLowerR,
        Self::RearPawR,
    ];

    /// Zero-based bone index (`0..26`).
    #[inline]
    pub const fn idx(self) -> usize {
        self as usize
    }

    /// Stable Godot `Skeleton3D` bone name (also used by `BoneAttachment3D`).
    pub const fn name(self) -> &'static str {
        match self {
            Self::Root => "Root",
            Self::Pelvis => "Pelvis",
            Self::SpineMid => "SpineMid",
            Self::Chest => "Chest",
            Self::Neck => "Neck",
            Self::Head => "Head",
            Self::Jaw => "Jaw",
            Self::Tongue => "Tongue",
            Self::EarL => "EarL",
            Self::EarR => "EarR",
            Self::Tail0 => "Tail0",
            Self::Tail1 => "Tail1",
            Self::Tail2 => "Tail2",
            Self::Tail3 => "Tail3",
            Self::FrontUpperL => "FrontUpperL",
            Self::FrontLowerL => "FrontLowerL",
            Self::FrontPawL => "FrontPawL",
            Self::FrontUpperR => "FrontUpperR",
            Self::FrontLowerR => "FrontLowerR",
            Self::FrontPawR => "FrontPawR",
            Self::RearUpperL => "RearUpperL",
            Self::RearLowerL => "RearLowerL",
            Self::RearPawL => "RearPawL",
            Self::RearUpperR => "RearUpperR",
            Self::RearLowerR => "RearLowerR",
            Self::RearPawR => "RearPawR",
        }
    }

    /// Parent bone in the hierarchy, or `None` for `Root`.
    pub const fn parent(self) -> Option<FerretBone> {
        match self {
            Self::Root => None,
            Self::Pelvis => Some(Self::Root),
            Self::SpineMid => Some(Self::Pelvis),
            Self::Chest => Some(Self::SpineMid),
            Self::Neck => Some(Self::Chest),
            Self::Head => Some(Self::Neck),
            Self::Jaw => Some(Self::Head),
            Self::Tongue => Some(Self::Jaw),
            Self::EarL | Self::EarR => Some(Self::Head),
            Self::Tail0 => Some(Self::Pelvis),
            Self::Tail1 => Some(Self::Tail0),
            Self::Tail2 => Some(Self::Tail1),
            Self::Tail3 => Some(Self::Tail2),
            Self::FrontUpperL => Some(Self::Chest),
            Self::FrontLowerL => Some(Self::FrontUpperL),
            Self::FrontPawL => Some(Self::FrontLowerL),
            Self::FrontUpperR => Some(Self::Chest),
            Self::FrontLowerR => Some(Self::FrontUpperR),
            Self::FrontPawR => Some(Self::FrontLowerR),
            Self::RearUpperL => Some(Self::Pelvis),
            Self::RearLowerL => Some(Self::RearUpperL),
            Self::RearPawL => Some(Self::RearLowerL),
            Self::RearUpperR => Some(Self::Pelvis),
            Self::RearLowerR => Some(Self::RearUpperR),
            Self::RearPawR => Some(Self::RearLowerR),
        }
    }

    /// World-space rest position of this bone in meters (paw soles grounded at `Y = 0.0`).
    ///
    /// Proportions are calibrated directly to the Pixar-stylized ferret reference sheets:
    /// compact low-slung chubby legs (~24% belly clearance), arched plush mustelid spine,
    /// full adorable head, and long sweeping bushy tail (`~0.76 m` standing ear-tip height).
    pub const fn rest_world_pos_m(self) -> [f32; 3] {
        match self {
            Self::Root => [0.0, 0.0, 0.0],
            // Spine curve: low-slung compact ferret body with classic soft arched mid-back.
            Self::Pelvis => [0.0, 0.245, -0.250],
            Self::SpineMid => [0.0, 0.305, -0.020],
            Self::Chest => [0.0, 0.295, 0.205],
            Self::Neck => [0.0, 0.425, 0.295],
            Self::Head => [0.0, 0.555, 0.350],
            Self::Jaw => [0.0, 0.502, 0.405],
            Self::Tongue => [0.0, 0.500, 0.448],
            Self::EarL => [0.118, 0.652, 0.326],
            Self::EarR => [-0.118, 0.652, 0.326],
            // 4-bone bushy tail sweeping smoothly out of rump and curling gracefully upward.
            Self::Tail0 => [0.0, 0.235, -0.395],
            Self::Tail1 => [0.0, 0.245, -0.540],
            Self::Tail2 => [0.0, 0.305, -0.680],
            Self::Tail3 => [0.0, 0.425, -0.785],
            // Compact sturdy front limbs (shoulder -> elbow -> paw; soles rest at Y = 0.0).
            Self::FrontUpperL => [0.102, 0.245, 0.225],
            Self::FrontLowerL => [0.104, 0.135, 0.215],
            Self::FrontPawL => [0.106, 0.042, 0.245],
            Self::FrontUpperR => [-0.102, 0.245, 0.225],
            Self::FrontLowerR => [-0.104, 0.135, 0.215],
            Self::FrontPawR => [-0.106, 0.042, 0.245],
            // Compact plush rear limbs (hip -> hock -> paw; soles rest at Y = 0.0).
            Self::RearUpperL => [0.112, 0.230, -0.245],
            Self::RearLowerL => [0.116, 0.125, -0.295],
            Self::RearPawL => [0.118, 0.042, -0.235],
            Self::RearUpperR => [-0.112, 0.230, -0.245],
            Self::RearLowerR => [-0.116, 0.125, -0.295],
            Self::RearPawR => [-0.118, 0.042, -0.235],
        }
    }

    /// Parent-local rest offset in meters (used directly for `Skeleton3D::set_bone_rest`).
    pub const fn rest_local_pos_m(self) -> [f32; 3] {
        let p = self.rest_world_pos_m();
        match self.parent() {
            None => p,
            Some(parent) => {
                let pp = parent.rest_world_pos_m();
                [p[0] - pp[0], p[1] - pp[1], p[2] - pp[2]]
            }
        }
    }
}

/// Pure-Rust unit quaternion `[x, y, z, w]` matching Godot's `Quaternion(x, y, z, w)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    /// Construct from Godot `EulerOrder::YXZ` angles `[pitch_x_rad, yaw_y_rad, roll_z_rad]`.
    pub fn from_euler_yxz(euler_rad: [f32; 3]) -> Self {
        let (sx, cx) = (euler_rad[0] * 0.5).sin_cos();
        let (sy, cy) = (euler_rad[1] * 0.5).sin_cos();
        let (sz, cz) = (euler_rad[2] * 0.5).sin_cos();
        // q = q_y * q_x * q_z
        let q = Self {
            x: cy * sx * cz + sy * cx * sz,
            y: sy * cx * cz - cy * sx * sz,
            z: cy * cx * sz - sy * sx * cz,
            w: cy * cx * cz + sy * sx * sz,
        };
        q.normalized()
    }

    /// Normalize to unit length (falling back to identity if degenerate).
    pub fn normalized(self) -> Self {
        let len_sq = self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w;
        if len_sq <= 1e-12 {
            return Self::IDENTITY;
        }
        let inv = len_sq.sqrt().recip();
        Self {
            x: self.x * inv,
            y: self.y * inv,
            z: self.z * inv,
            w: self.w * inv,
        }
    }

    /// Multiply two quaternions (`self * rhs`).
    pub fn mul(self, rhs: Self) -> Self {
        Self {
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
        }
    }

    /// Rotate a 3D vector by this unit quaternion.
    pub fn rotate_vec(self, v: [f32; 3]) -> [f32; 3] {
        let qv = [self.x, self.y, self.z];
        let t = [
            2.0 * (qv[1] * v[2] - qv[2] * v[1]),
            2.0 * (qv[2] * v[0] - qv[0] * v[2]),
            2.0 * (qv[0] * v[1] - qv[1] * v[0]),
        ];
        [
            v[0] + self.w * t[0] + (qv[1] * t[2] - qv[2] * t[1]),
            v[1] + self.w * t[1] + (qv[2] * t[0] - qv[0] * t[2]),
            v[2] + self.w * t[2] + (qv[0] * t[1] - qv[1] * t[0]),
        ]
    }

    /// Shortest-arc normalized linear interpolation (fast and stable for per-frame pose blending).
    pub fn nlerp(self, mut other: Self, t: f32) -> Self {
        let u = t.clamp(0.0, 1.0);
        let dot = self.x * other.x + self.y * other.y + self.z * other.z + self.w * other.w;
        if dot < 0.0 {
            other = Self {
                x: -other.x,
                y: -other.y,
                z: -other.z,
                w: -other.w,
            };
        }
        Self {
            x: self.x + (other.x - self.x) * u,
            y: self.y + (other.y - self.y) * u,
            z: self.z + (other.z - self.z) * u,
            w: self.w + (other.w - self.w) * u,
        }
        .normalized()
    }
}

/// High-level expressive facial state driven by locomotion, actions, blinking, and mood.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FerretFacePose {
    /// Upper eyelid droop in `[0.0, 1.0]` (`0.0` = wide open, `0.55` = sleepy, `1.0` = closed/blink).
    pub upper_lid_close: f32,
    /// Lower eyelid lift in `[0.0, 1.0]` (`0.0` = relaxed, `0.65` = happy/squint, `1.0` = tight `> <` bite).
    pub lower_lid_raise: f32,
    /// Eyelid angry/mischievous inner tilt in `[-0.5, 0.8]` (`> 0` tilts down inward for sneak/bite).
    pub lid_anger_tilt: f32,
    /// Brow vertical lift in `[-0.5, 0.8]` (`+` surprised/curious, `-` furrowed mischief/bite).
    pub brow_lift: f32,
    /// Brow inner tilt in `[-0.5, 1.0]` (`+` angled down inward like sneak/bite, `-` worried).
    pub brow_furrow: f32,
    /// Iris+pupil uniform scale (`1.0` normal cute eyes, `0.58` startled `O_O` wide-sclera shock!).
    pub iris_scale: f32,
    /// Eye gaze offset `[yaw_rad, pitch_rad]` so eyes look naturally around and into turns.
    pub eye_look_rad: [f32; 2],
    /// Mouth open amount in `[0.0, 1.0]` (`0.0` = cute closed smile, `1.0` = wide joyful laugh/dook).
    pub jaw_open: f32,
    /// Tongue blep extension in `[0.0, 1.0]` (`1.0` = cute sleepy pink tongue sticking out in sploot/flop).
    pub tongue_blep: f32,
    /// Whisker perk / twitch angle in radians.
    pub whisker_twitch_rad: f32,
    /// Whether the crisp closed `:3` smile seam is emphasized (fades out cleanly as jaw opens).
    pub smile_seam_weight: f32,
}

impl Default for FerretFacePose {
    fn default() -> Self {
        Self {
            upper_lid_close: 0.04,
            lower_lid_raise: 0.0,
            lid_anger_tilt: 0.0,
            brow_lift: 0.08,
            brow_furrow: 0.0,
            iris_scale: 1.0,
            eye_look_rad: [0.0, 0.0],
            jaw_open: 0.0,
            tongue_blep: 0.0,
            whisker_twitch_rad: 0.0,
            smile_seam_weight: 1.0,
        }
    }
}

impl FerretFacePose {
    /// Smoothly interpolate two facial expression states.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let u = t.clamp(0.0, 1.0);
        let l = |a: f32, b: f32| a + (b - a) * u;
        Self {
            upper_lid_close: l(self.upper_lid_close, other.upper_lid_close),
            lower_lid_raise: l(self.lower_lid_raise, other.lower_lid_raise),
            lid_anger_tilt: l(self.lid_anger_tilt, other.lid_anger_tilt),
            brow_lift: l(self.brow_lift, other.brow_lift),
            brow_furrow: l(self.brow_furrow, other.brow_furrow),
            iris_scale: l(self.iris_scale, other.iris_scale),
            eye_look_rad: [
                l(self.eye_look_rad[0], other.eye_look_rad[0]),
                l(self.eye_look_rad[1], other.eye_look_rad[1]),
            ],
            jaw_open: l(self.jaw_open, other.jaw_open),
            tongue_blep: l(self.tongue_blep, other.tongue_blep),
            whisker_twitch_rad: l(self.whisker_twitch_rad, other.whisker_twitch_rad),
            smile_seam_weight: l(self.smile_seam_weight, other.smile_seam_weight),
        }
    }
}

/// Complete skeletal + facial pose snapshot for one animation frame (zero heap allocations).
#[derive(Debug, Clone, Copy)]
pub struct FerretPose {
    /// Per-bone delta translation added to `FerretBone::rest_local_pos_m()` in meters.
    pub delta_pos_m: [[f32; 3]; BONE_COUNT],
    /// Per-bone local rotation relative to identity rest pose.
    pub rot: [Quat; BONE_COUNT],
    /// Per-bone local scale (unit `[1, 1, 1]` unless puffing tail or squashing torso).
    pub scale: [[f32; 3]; BONE_COUNT],
    /// Facial expression parameters (eyelids, brows, iris scale, gaze, blep, whiskers).
    pub face: FerretFacePose,
}

impl Default for FerretPose {
    fn default() -> Self {
        Self::rest()
    }
}

impl FerretPose {
    /// Neutral rest pose matching the bind pose.
    pub const fn rest() -> Self {
        Self {
            delta_pos_m: [[0.0; 3]; BONE_COUNT],
            rot: [Quat::IDENTITY; BONE_COUNT],
            scale: [[1.0; 3]; BONE_COUNT],
            face: FerretFacePose {
                upper_lid_close: 0.04,
                lower_lid_raise: 0.0,
                lid_anger_tilt: 0.0,
                brow_lift: 0.08,
                brow_furrow: 0.0,
                iris_scale: 1.0,
                eye_look_rad: [0.0, 0.0],
                jaw_open: 0.0,
                tongue_blep: 0.0,
                whisker_twitch_rad: 0.0,
                smile_seam_weight: 1.0,
            },
        }
    }

    /// Set a bone's local rotation from `[pitch_x_rad, yaw_y_rad, roll_z_rad]`.
    #[inline]
    pub fn set_euler(&mut self, bone: FerretBone, euler_rad: [f32; 3]) {
        self.rot[bone.idx()] = Quat::from_euler_yxz(euler_rad);
    }

    /// Set a bone's delta translation offset from rest in meters.
    #[inline]
    pub fn set_offset(&mut self, bone: FerretBone, offset_m: [f32; 3]) {
        self.delta_pos_m[bone.idx()] = offset_m;
    }

    /// Set a bone's local scale factor.
    #[inline]
    pub fn set_scale(&mut self, bone: FerretBone, s: [f32; 3]) {
        self.scale[bone.idx()] = s;
    }

    /// Blend smoothly from `self` toward `target` by factor `t ∈ [0.0, 1.0]`.
    pub fn blend_toward(&mut self, target: &Self, t: f32) {
        let u = t.clamp(0.0, 1.0);
        for i in 0..BONE_COUNT {
            for k in 0..3 {
                self.delta_pos_m[i][k] += (target.delta_pos_m[i][k] - self.delta_pos_m[i][k]) * u;
                self.scale[i][k] += (target.scale[i][k] - self.scale[i][k]) * u;
            }
            self.rot[i] = self.rot[i].nlerp(target.rot[i], u);
        }
        self.face = self.face.lerp(target.face, u);
    }

    /// Compute forward-kinematic world positions for every bone (used in unit tests & grounding).
    pub fn compute_world_positions(&self) -> [[f32; 3]; BONE_COUNT] {
        let mut world_pos = [[0.0_f32; 3]; BONE_COUNT];
        let mut world_rot = [Quat::IDENTITY; BONE_COUNT];
        let mut world_scale = [[1.0_f32; 3]; BONE_COUNT];

        for bone in FerretBone::ALL {
            let i = bone.idx();
            let rest_local = bone.rest_local_pos_m();
            let local_p = [
                rest_local[0] + self.delta_pos_m[i][0],
                rest_local[1] + self.delta_pos_m[i][1],
                rest_local[2] + self.delta_pos_m[i][2],
            ];
            if let Some(parent) = bone.parent() {
                let pi = parent.idx();
                let scaled = [
                    local_p[0] * world_scale[pi][0],
                    local_p[1] * world_scale[pi][1],
                    local_p[2] * world_scale[pi][2],
                ];
                let rotated = world_rot[pi].rotate_vec(scaled);
                world_pos[i] = [
                    world_pos[pi][0] + rotated[0],
                    world_pos[pi][1] + rotated[1],
                    world_pos[pi][2] + rotated[2],
                ];
                world_rot[i] = world_rot[pi].mul(self.rot[i]).normalized();
                world_scale[i] = [
                    world_scale[pi][0] * self.scale[i][0],
                    world_scale[pi][1] * self.scale[i][1],
                    world_scale[pi][2] * self.scale[i][2],
                ];
            } else {
                world_pos[i] = local_p;
                world_rot[i] = self.rot[i].normalized();
                world_scale[i] = self.scale[i];
            }
        }
        world_pos
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bone_hierarchy_is_acyclic_and_topologically_ordered() {
        for (i, bone) in FerretBone::ALL.iter().enumerate() {
            assert_eq!(bone.idx(), i);
            if let Some(p) = bone.parent() {
                assert!(
                    p.idx() < bone.idx(),
                    "Bone {} parent {} must precede child in topological order",
                    bone.name(),
                    p.name()
                );
            } else {
                assert_eq!(*bone, FerretBone::Root);
            }
        }
    }

    #[test]
    fn rest_fk_matches_rest_world_positions() {
        let rest = FerretPose::rest();
        let fk = rest.compute_world_positions();
        for bone in FerretBone::ALL {
            let expected = bone.rest_world_pos_m();
            let actual = fk[bone.idx()];
            for k in 0..3 {
                assert!(
                    (actual[k] - expected[k]).abs() < 1e-5,
                    "Bone {} axis {k}: fk={} expected={}",
                    bone.name(),
                    actual[k],
                    expected[k]
                );
            }
        }
    }
}
