//! Pure-Rust (Godot-free) high-detail Pixar-stylized ferret sculptor and smooth linear-blend
//! skinning generator.
//!
//! Splits sculpting cleanly by anatomical domain while keeping identical public exports:
//! - [`body`] — seamless high-res torso, shoulder/haunch sculpting, creamy throat/chest ruff.
//! - [`head`] — high-res skull with organic bandit-mask breakup, deep eye sockets, sleek muzzle,
//!   cheek/crown tufts, heart nose with nostril dimples, flush chin, fangs, tongue, cupped ears.
//! - [`limbs`] — anatomical shoulder-blade & pear-shaped haunch transitions, fur-tuft collars,
//!   plump 4-toed paws, glossy pink paw pads (`nose_tongue`), and delicate dark claws.
//! - [`tail`] — lush 22×16 scalloped bottle-brush tail with flush layered overlapping plumes.
//! - [`face`] — modular head-attached eyes (radial-UV iris cap, sclera `UV.y` top-to-bottom),
//!   eyelids with crisp upper lash rim, brows, recessed `:3` smile seam, and 4 curved whiskers.
//!
//! # Winding, Coordinate & Material Contracts
//! - Right-handed Godot Y-Up (`+X` Left, `+Y` Up, `+Z` Forward), paw soles at `Y = 0.0`.
//! - Front faces use Godot clockwise (CW) winding viewed from outside:
//!   `dot((p1 - p0) × (p2 - p0), outward_normal) < 0`.
//! - `COLOR.a` on `fur` encodes shell-fur plushness:
//!   - `0.00..0.15` = smooth inner ear skin (zero shells)
//!   - `0.25..0.38` = sleek muzzle / chin front / paws
//!   - `0.58..0.78` = plush body / limbs / crown / ear backs
//!   - `0.88..1.00` = extra-fluffy chest ruff, cheek ruffs, haunch tufts, ear rims, bushy tail
//! - `UV.x` wraps around each cross-section; `UV.y` increases along natural hair-flow direction.

mod body;
mod face;
mod head;
mod limbs;
mod tail;

use crate::player::ferret::skeleton::FerretBone;
use crate::world::mesh_batch::{MeshBuffer, rotate_yxz};
use std::f32::consts::{PI, TAU};

// ---------------------------------------------------------------------------
// Reference-calibrated perceptual sRGB palette
// (`fur` vertex alpha is set explicitly per anatomical region via `with_alpha`)
// ---------------------------------------------------------------------------

/// Warm creamy ivory for throat, chest, belly, cheeks, muzzle, forehead crescent, and ear rims.
pub const FUR_CREAM: [f32; 4] = [0.91, 0.85, 0.74, 0.72];
/// Brighter warm cream highlight for muzzle pads, forehead arch, and fluffy ear border.
pub const FUR_CREAM_BRIGHT: [f32; 4] = [0.96, 0.91, 0.82, 0.92];
/// Soft golden-sandy beige across flanks and sides.
pub const FUR_SANDY_TAN: [f32; 4] = [0.76, 0.62, 0.47, 0.70];
/// Warm mid sable-brown along upper spine ridge, haunch blend, and ear backs.
pub const FUR_WARM_SABLE: [f32; 4] = [0.55, 0.40, 0.28, 0.72];
/// Rich warm chocolate brown for head crown, shoulder vest, upper thighs, and tail body.
pub const FUR_CROWN_BROWN: [f32; 4] = [0.41, 0.27, 0.18, 0.70];
/// Deep chocolate brown for bandit eye mask, lower legs, paws, and bushy tail tip.
pub const FUR_DARK_CHOC: [f32; 4] = [0.27, 0.17, 0.11, 0.66];
/// Soft peach-pink inner ear (low alpha keeps inner ear smooth with zero fur shells).
pub const EAR_INNER_PINK: [f32; 4] = [0.91, 0.65, 0.65, 0.14];
/// Deeper rose inner ear hollow (zero fur shells).
pub const EAR_INNER_DEEP: [f32; 4] = [0.78, 0.48, 0.50, 0.10];

/// Glossy bubblegum-pink nose and paw pads.
pub const NOSE_PINK: [f32; 4] = [0.94, 0.56, 0.62, 1.0];
/// Soft darker rose nose nostrils and paw pad creases.
pub const NOSE_NOSTRIL: [f32; 4] = [0.62, 0.28, 0.34, 1.0];
/// Soft glossy pink tongue.
pub const TONGUE_PINK: [f32; 4] = [0.94, 0.48, 0.55, 1.0];
/// Darker rose tongue center crease.
pub const TONGUE_DEEP: [f32; 4] = [0.78, 0.34, 0.41, 1.0];
/// Warm dark-rose inner mouth cavity.
pub const MOUTH_INNER: [f32; 4] = [0.33, 0.10, 0.13, 1.0];
/// Crisp ivory-white tiny ferret canine fangs.
pub const TOOTH_WHITE: [f32; 4] = [0.98, 0.97, 0.94, 1.0];
/// Tiny dark paw claws.
pub const CLAW_DARK: [f32; 4] = [0.19, 0.12, 0.08, 1.0];
/// Soft warm dark cocoa for smile seam & whisker roots.
pub const WHISKER_DARK: [f32; 4] = [0.22, 0.14, 0.10, 1.0];
/// Soft warm-gray cream for whisker tips.
pub(crate) const WHISKER_TIP_WARM_GRAY: [f32; 4] = [0.74, 0.69, 0.63, 1.0];
/// Deep velvety espresso for crisp upper eyelid lash rim.
pub(crate) const LASH_DARK: [f32; 4] = [0.09, 0.05, 0.04, 1.0];

/// Bright glossy eye sclera.
pub const SCLERA_WHITE: [f32; 4] = [0.99, 0.99, 0.98, 1.0];
/// Rich warm dark-chestnut iris.
pub const IRIS_CHESTNUT: [f32; 4] = [0.22, 0.11, 0.06, 1.0];
/// Subtle warm amber lower iris glow.
pub const IRIS_AMBER: [f32; 4] = [0.48, 0.25, 0.11, 1.0];
/// Jet-black glossy pupil.
pub const PUPIL_BLACK: [f32; 4] = [0.03, 0.02, 0.02, 1.0];
/// Pure white crisp eye catchlight sparkle.
pub const CATCHLIGHT_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

// Fur-shell plushness masks encoded in `COLOR.a` for `ferret_fur_shell.gdshader`.
pub(crate) const FUR_ALPHA_INNER_EAR_DEEP: f32 = 0.10;
pub(crate) const FUR_ALPHA_INNER_EAR: f32 = 0.14;
pub(crate) const FUR_ALPHA_PAW_SLEEK: f32 = 0.30;
pub(crate) const FUR_ALPHA_MUZZLE_SLEEK: f32 = 0.31;
pub(crate) const FUR_ALPHA_LIMB_PLUSH: f32 = 0.68;
pub(crate) const FUR_ALPHA_BODY_PLUSH: f32 = 0.70;
pub(crate) const FUR_ALPHA_CROWN_PLUSH: f32 = 0.68;
pub(crate) const FUR_ALPHA_RUFF_FLUFF: f32 = 0.94;
pub(crate) const FUR_ALPHA_TAIL_FLUFF: f32 = 0.96;

/// Head-local eye center for the left eye (`+X`); right eye mirrors `-X`.
/// Recessed snugly inside sculpted orbital sockets so profile stays sleek and never bug-eyed.
pub const EYE_LOCAL_POS_M: [f32; 3] = [0.056, 0.021, 0.092];
/// Eyeball sclera radius in meters.
pub const EYE_RADIUS_M: f32 = 0.0335;
/// Head-local brow anchor for the left eyebrow (`+X`); right brow mirrors `-X`.
pub const BROW_LOCAL_POS_M: [f32; 3] = [0.055, 0.054, 0.117];
/// Eye outward yaw in radians (mirrors `rig.rs` `EYE_OUTWARD_YAW_RAD` for socket framing).
pub(crate) const EYE_OUTWARD_YAW_RAD: f32 = 0.16;

/// Pure-Rust indexed mesh buffer carrying 4-influence skinning weights per vertex.
#[derive(Debug, Clone, Default)]
pub struct SkinnedMeshBuffer {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub bones: Vec<[i32; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<i32>,
}

impl SkinnedMeshBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn aabb(&self) -> Option<([f32; 3], [f32; 3])> {
        let first = *self.positions.first()?;
        let mut mn = first;
        let mut mx = first;
        for p in &self.positions[1..] {
            for k in 0..3 {
                mn[k] = mn[k].min(p[k]);
                mx[k] = mx[k].max(p[k]);
            }
        }
        Some((mn, mx))
    }

    #[inline]
    pub(crate) fn push_vertex(
        &mut self,
        pos: [f32; 3],
        normal: [f32; 3],
        uv: [f32; 2],
        color: [f32; 4],
        bones: [i32; 4],
        weights: [f32; 4],
    ) -> i32 {
        let idx = self.positions.len() as i32;
        let w = normalize_weights(weights);
        self.positions.push(pos);
        self.normals.push(normalize3(normal));
        self.uvs.push(uv);
        self.colors.push(color);
        self.bones.push(bones);
        self.weights.push(w);
        idx
    }

    /// Push one triangle enforcing Godot CW outward winding against `ref_normal`.
    #[inline]
    pub(crate) fn push_tri_oriented(&mut self, a: i32, b: i32, c: i32, ref_normal: [f32; 3]) {
        let p0 = self.positions[a as usize];
        let p1 = self.positions[b as usize];
        let p2 = self.positions[c as usize];
        let cr = cross3(sub3(p1, p0), sub3(p2, p0));
        if dot3(cr, ref_normal) > 0.0 {
            self.indices.extend_from_slice(&[a, c, b]);
        } else {
            self.indices.extend_from_slice(&[a, b, c]);
        }
    }

    /// Recompute smooth area-weighted normals over `start_vert..end_vert` using `start_idx..end_idx`.
    pub(crate) fn recompute_smooth_normals(
        &mut self,
        start_vert: usize,
        end_vert: usize,
        start_idx: usize,
        end_idx: usize,
    ) {
        for n in &mut self.normals[start_vert..end_vert] {
            *n = [0.0, 0.0, 0.0];
        }
        let mut i = start_idx;
        while i + 2 < end_idx {
            let a = self.indices[i] as usize;
            let b = self.indices[i + 1] as usize;
            let c = self.indices[i + 2] as usize;
            i += 3;
            let p0 = self.positions[a];
            let p1 = self.positions[b];
            let p2 = self.positions[c];
            // Godot CW winding: (p2 - p0) x (p1 - p0) points strictly outward.
            let fnrm = cross3(sub3(p2, p0), sub3(p1, p0));
            for vi in [a, b, c] {
                if vi >= start_vert && vi < end_vert {
                    self.normals[vi] = add3(self.normals[vi], fnrm);
                }
            }
        }
        for n in &mut self.normals[start_vert..end_vert] {
            *n = normalize3(*n);
        }
    }
}

/// Multi-surface skinned body mesh for the player ferret.
#[derive(Debug, Clone, Default)]
pub struct FerretBodyMeshSet {
    pub fur: SkinnedMeshBuffer,
    pub nose_tongue: SkinnedMeshBuffer,
    pub matte_details: SkinnedMeshBuffer,
}

impl FerretBodyMeshSet {
    pub fn total_triangle_count(&self) -> usize {
        self.fur.triangle_count()
            + self.nose_tongue.triangle_count()
            + self.matte_details.triangle_count()
    }

    pub fn aabb(&self) -> Option<([f32; 3], [f32; 3])> {
        let mut bounds: Option<([f32; 3], [f32; 3])> = None;
        for buf in [&self.fur, &self.nose_tongue, &self.matte_details] {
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
}

/// Head-local modular facial meshes attached to the `Head` bone for crisp animated expressions.
#[derive(Debug, Clone, Default)]
pub struct FerretFaceMeshes {
    pub eyeball_sclera: MeshBuffer,
    pub iris_pupil_cap: MeshBuffer,
    pub upper_eyelid: MeshBuffer,
    pub lower_eyelid: MeshBuffer,
    pub eyebrow_l: MeshBuffer,
    pub eyebrow_r: MeshBuffer,
    pub smile_seam: MeshBuffer,
    pub whiskers_l: MeshBuffer,
    pub whiskers_r: MeshBuffer,
}

/// Complete sculpted visual assets for the canonical ferret.
#[derive(Debug, Clone)]
pub struct FerretVisualMeshes {
    pub body: FerretBodyMeshSet,
    pub face: FerretFaceMeshes,
}

/// Build the complete sculpted skinned ferret body and modular animated facial meshes.
pub fn build_ferret_visual_meshes() -> FerretVisualMeshes {
    let mut body = FerretBodyMeshSet::default();
    body::build_torso_and_neck(&mut body.fur);
    head::build_head_and_tufts(&mut body.fur, &mut body.nose_tongue, &mut body.matte_details);
    head::build_lower_jaw(&mut body.fur, &mut body.nose_tongue, &mut body.matte_details);
    head::build_ears(&mut body.fur);
    limbs::build_all_legs_and_paws(&mut body.fur, &mut body.nose_tongue, &mut body.matte_details);
    tail::build_bushy_tail(&mut body.fur);

    let face = FerretFaceMeshes {
        eyeball_sclera: face::build_eyeball_sclera(),
        iris_pupil_cap: face::build_iris_pupil_cap(),
        upper_eyelid: face::build_eyelid_shell(true),
        lower_eyelid: face::build_eyelid_shell(false),
        eyebrow_l: face::build_eyebrow(1.0),
        eyebrow_r: face::build_eyebrow(-1.0),
        smile_seam: face::build_smile_seam(),
        whiskers_l: face::build_whisker_fan(1.0),
        whiskers_r: face::build_whisker_fan(-1.0),
    };

    FerretVisualMeshes { body, face }
}

// ---------------------------------------------------------------------------
// Shared math, deterministic noise & skinning helpers
// ---------------------------------------------------------------------------

#[inline]
pub(crate) fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(crate) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(crate) fn mul3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(crate) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(crate) fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let lsq = dot3(v, v);
    if lsq <= 1e-12 {
        return [0.0, 1.0, 0.0];
    }
    mul3(v, lsq.sqrt().recip())
}

#[inline]
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
pub(crate) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() <= 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub(crate) fn blend_col(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let u = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * u,
        a[1] + (b[1] - a[1]) * u,
        a[2] + (b[2] - a[2]) * u,
        a[3] + (b[3] - a[3]) * u,
    ]
}

#[inline]
pub(crate) fn with_alpha(col: [f32; 4], alpha: f32) -> [f32; 4] {
    [col[0], col[1], col[2], alpha.clamp(0.0, 1.0)]
}

/// Deterministic smooth 3D trigonometric fBm in `[-1.0, 1.0]` for seamless organic coat breakup
/// (continuous across UV seams because it samples 3D local coordinates directly).
#[inline]
pub(crate) fn organic_noise3(p: [f32; 3]) -> f32 {
    let (x, y, z) = (p[0], p[1], p[2]);
    let o1 = (x * 47.0 + y * 23.0 + z * 31.0).sin() * (y * 41.0 - z * 29.0 + x * 17.0).cos();
    let o2 = (x * 89.0 - y * 53.0 + z * 67.0 + 1.3).sin()
        * (x * 37.0 + y * 73.0 - z * 43.0 + 0.7).cos();
    let o3 = (x * 131.0 + y * 97.0 - z * 113.0 + 2.4).sin();
    (o1 * 0.56 + o2 * 0.30 + o3 * 0.14).clamp(-1.0, 1.0)
}

#[inline]
pub(crate) fn catmull_rom3(
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    p3: [f32; 3],
    t: f32,
) -> [f32; 3] {
    let t2 = t * t;
    let t3 = t2 * t;
    let mut out = [0.0_f32; 3];
    for k in 0..3 {
        out[k] = 0.5
            * ((2.0 * p1[k])
                + (-p0[k] + p2[k]) * t
                + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * t2
                + (-p0[k] + 3.0 * p1[k] - 3.0 * p2[k] + p3[k]) * t3);
    }
    out
}

#[inline]
pub(crate) fn normalize_weights(mut w: [f32; 4]) -> [f32; 4] {
    for v in &mut w {
        if !v.is_finite() || *v < 0.0 {
            *v = 0.0;
        }
    }
    let sum = w[0] + w[1] + w[2] + w[3];
    if sum <= 1e-6 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let inv = sum.recip();
    [w[0] * inv, w[1] * inv, w[2] * inv, w[3] * inv]
}

#[inline]
pub(crate) fn rigid_bone(bone: FerretBone) -> ([i32; 4], [f32; 4]) {
    ([bone.idx() as i32, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
}

#[inline]
pub(crate) fn blend2_bones(a: FerretBone, b: FerretBone, tb: f32) -> ([i32; 4], [f32; 4]) {
    let u = tb.clamp(0.0, 1.0);
    (
        [a.idx() as i32, b.idx() as i32, 0, 0],
        [1.0 - u, u, 0.0, 0.0],
    )
}

pub(crate) fn chain_weights(chain: &[FerretBone], s: f32) -> ([i32; 4], [f32; 4]) {
    let max_i = chain.len() - 1;
    let clamped = s.clamp(0.0, max_i as f32);
    let i0 = (clamped.floor() as usize).min(max_i);
    let i1 = (i0 + 1).min(max_i);
    let frac = clamped - i0 as f32;
    let sm = frac * frac * (3.0 - 2.0 * frac);
    if i0 == i1 {
        rigid_bone(chain[i0])
    } else {
        blend2_bones(chain[i0], chain[i1], sm)
    }
}

// ---------------------------------------------------------------------------
// Shared skinned loft, feather tuft & ellipsoid primitives
// ---------------------------------------------------------------------------

pub(crate) struct LoftStation {
    pub(crate) center: [f32; 3],
    pub(crate) rx: f32,
    pub(crate) ry: f32,
    pub(crate) v_uv: f32,
    pub(crate) bones: [i32; 4],
    pub(crate) weights: [f32; 4],
}

pub(crate) fn push_skinned_loft<F>(
    buf: &mut SkinnedMeshBuffer,
    stations: &[LoftStation],
    radial_segs: usize,
    cap_start: bool,
    cap_end: bool,
    mut color_and_disp_fn: F,
) where
    F: FnMut(usize, f32, [f32; 3], [f32; 3]) -> ([f32; 4], f32),
{
    if stations.len() < 2 || radial_segs < 4 {
        return;
    }
    let start_vert = buf.positions.len();
    let start_idx = buf.indices.len();
    let n_st = stations.len();
    let mut tangents = Vec::with_capacity(n_st);
    for i in 0..n_st {
        let t = if i == 0 {
            sub3(stations[1].center, stations[0].center)
        } else if i + 1 == n_st {
            sub3(stations[i].center, stations[i - 1].center)
        } else {
            sub3(stations[i + 1].center, stations[i - 1].center)
        };
        tangents.push(normalize3(t));
    }

    let mut rings: Vec<Vec<i32>> = Vec::with_capacity(n_st);
    for (si, st) in stations.iter().enumerate() {
        let tang = tangents[si];
        let mut right = sub3([1.0, 0.0, 0.0], mul3(tang, dot3([1.0, 0.0, 0.0], tang)));
        if dot3(right, right) < 1e-4 {
            right = normalize3(cross3([0.0, 0.0, 1.0], tang));
        } else {
            right = normalize3(right);
        }
        let up = normalize3(cross3(tang, right));

        let mut ring = Vec::with_capacity(radial_segs + 1);
        for ri in 0..=radial_segs {
            let u = ri as f32 / radial_segs as f32;
            let ang = u * TAU;
            let (sa, ca) = ang.sin_cos();
            let radial_dir = normalize3(add3(mul3(right, ca), mul3(up, sa)));
            let base_p = add3(
                st.center,
                add3(mul3(right, ca * st.rx), mul3(up, sa * st.ry)),
            );
            let (col, disp) = color_and_disp_fn(si, ang, base_p, radial_dir);
            let final_p = add3(base_p, mul3(radial_dir, disp));
            let vi = buf.push_vertex(final_p, radial_dir, [u, st.v_uv], col, st.bones, st.weights);
            ring.push(vi);
        }
        rings.push(ring);
    }

    for si in 0..(n_st - 1) {
        let r0 = &rings[si];
        let r1 = &rings[si + 1];
        for ri in 0..radial_segs {
            let a = r0[ri];
            let b = r0[ri + 1];
            let c = r1[ri + 1];
            let d = r1[ri];
            let avg_n = normalize3(add3(
                add3(buf.normals[a as usize], buf.normals[b as usize]),
                add3(buf.normals[c as usize], buf.normals[d as usize]),
            ));
            buf.push_tri_oriented(a, b, c, avg_n);
            buf.push_tri_oriented(a, c, d, avg_n);
        }
    }

    if cap_start {
        let st = &stations[0];
        let out_n = mul3(tangents[0], -1.0);
        let (col, _) = color_and_disp_fn(0, 0.0, st.center, out_n);
        let cv = buf.push_vertex(st.center, out_n, [0.5, st.v_uv], col, st.bones, st.weights);
        let r0 = &rings[0];
        for ri in 0..radial_segs {
            buf.push_tri_oriented(cv, r0[ri + 1], r0[ri], out_n);
        }
    }

    if cap_end {
        let last = n_st - 1;
        let st = &stations[last];
        let out_n = tangents[last];
        let (col, _) = color_and_disp_fn(last, 0.0, st.center, out_n);
        let cv = buf.push_vertex(st.center, out_n, [0.5, st.v_uv], col, st.bones, st.weights);
        let rl = &rings[last];
        for ri in 0..radial_segs {
            buf.push_tri_oriented(cv, rl[ri], rl[ri + 1], out_n);
        }
    }

    let end_vert = buf.positions.len();
    let end_idx = buf.indices.len();
    buf.recompute_smooth_normals(start_vert, end_vert, start_idx, end_idx);
}

/// Parameters for a softly tapered curved fur tuft or overlapping plume collar.
pub(crate) struct TuftSpec {
    pub(crate) base_pos: [f32; 3],
    pub(crate) base_rx: f32,
    pub(crate) base_rz: f32,
    pub(crate) height: f32,
    pub(crate) curve_back: f32,
    pub(crate) euler_yxz: [f32; 3],
    pub(crate) base_col: [f32; 4],
    pub(crate) tip_col: [f32; 4],
    pub(crate) bones: [i32; 4],
    pub(crate) weights: [f32; 4],
}

/// Push a soft plush tapered fur tuft (`UV.y` flows from root `0.0` to wispy tip `1.0`).
pub(crate) fn push_pointed_tuft(buf: &mut SkinnedMeshBuffer, spec: TuftSpec) {
    let segs = 6_usize;
    let ring = 10_usize;
    let start_vert = buf.positions.len();
    let start_idx = buf.indices.len();
    let mut rings: Vec<Vec<i32>> = Vec::with_capacity(segs + 1);

    for si in 0..=segs {
        let t = si as f32 / segs as f32;
        // Soft swell near root tapering gracefully into a wispy feathered tip.
        let r_scale = (1.0 - t).powf(1.22) * (0.86 + 0.34 * (t * PI).sin());
        let cy = t * spec.height;
        let cz = -t * t * spec.height * spec.curve_back;
        let col = blend_col(spec.base_col, spec.tip_col, t);
        let mut row = Vec::with_capacity(ring + 1);
        for ri in 0..=ring {
            let u = ri as f32 / ring as f32;
            let ang = u * TAU;
            let (sa, ca) = ang.sin_cos();
            let lp = [
                ca * spec.base_rx * r_scale,
                cy,
                cz + sa * spec.base_rz * r_scale,
            ];
            let wp = add3(spec.base_pos, rotate_yxz(spec.euler_yxz, lp));
            let wn = normalize3(rotate_yxz(spec.euler_yxz, [ca, 0.28, sa]));
            row.push(buf.push_vertex(wp, wn, [u, t], col, spec.bones, spec.weights));
        }
        rings.push(row);
    }

    for si in 0..segs {
        for ri in 0..ring {
            let a = rings[si][ri];
            let b = rings[si][ri + 1];
            let c = rings[si + 1][ri + 1];
            let d = rings[si + 1][ri];
            let avg = normalize3(add3(buf.normals[a as usize], buf.normals[c as usize]));
            buf.push_tri_oriented(a, b, c, avg);
            buf.push_tri_oriented(a, c, d, avg);
        }
    }
    let end_vert = buf.positions.len();
    let end_idx = buf.indices.len();
    buf.recompute_smooth_normals(start_vert, end_vert, start_idx, end_idx);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_skinned_ellipsoid(
    buf: &mut SkinnedMeshBuffer,
    center: [f32; 3],
    radii: [f32; 3],
    euler_yxz: [f32; 3],
    stacks: usize,
    slices: usize,
    color_fn: impl Fn([f32; 3], [f32; 3]) -> [f32; 4],
    bones: [i32; 4],
    weights: [f32; 4],
) {
    let start_vert = buf.positions.len();
    let start_idx = buf.indices.len();
    let mut grid: Vec<Vec<i32>> = Vec::with_capacity(stacks + 1);

    for st in 0..=stacks {
        let v = st as f32 / stacks as f32;
        let phi = v * PI;
        let (sphi, cphi) = phi.sin_cos();
        let mut row = Vec::with_capacity(slices + 1);
        for sl in 0..=slices {
            let u = sl as f32 / slices as f32;
            let theta = u * TAU;
            let (sth, cth) = theta.sin_cos();
            let unit = [sphi * cth, cphi, sphi * sth];
            let local = [unit[0] * radii[0], unit[1] * radii[1], unit[2] * radii[2]];
            let wp = add3(center, rotate_yxz(euler_yxz, local));
            let wn = normalize3(rotate_yxz(
                euler_yxz,
                [
                    unit[0] / radii[0].max(1e-4),
                    unit[1] / radii[1].max(1e-4),
                    unit[2] / radii[2].max(1e-4),
                ],
            ));
            let vi = buf.push_vertex(wp, wn, [u, v], color_fn(local, unit), bones, weights);
            row.push(vi);
        }
        grid.push(row);
    }

    for st in 0..stacks {
        for sl in 0..slices {
            let a = grid[st][sl];
            let b = grid[st][sl + 1];
            let c = grid[st + 1][sl + 1];
            let d = grid[st + 1][sl];
            let avg = normalize3(add3(buf.normals[a as usize], buf.normals[c as usize]));
            if st > 0 {
                buf.push_tri_oriented(a, b, c, avg);
            }
            if st + 1 < stacks {
                buf.push_tri_oriented(a, c, d, avg);
            }
        }
    }

    let end_vert = buf.positions.len();
    let end_idx = buf.indices.len();
    buf.recompute_smooth_normals(start_vert, end_vert, start_idx, end_idx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::ferret::skeleton::BONE_COUNT;

    fn assert_valid_skinned_buffer(name: &str, buf: &SkinnedMeshBuffer) {
        assert!(!buf.is_empty(), "{name}: mesh buffer is empty");
        let n = buf.positions.len();
        assert_eq!(buf.normals.len(), n, "{name}: normals length mismatch");
        assert_eq!(buf.uvs.len(), n, "{name}: uvs length mismatch");
        assert_eq!(buf.colors.len(), n, "{name}: colors length mismatch");
        assert_eq!(buf.bones.len(), n, "{name}: bones length mismatch");
        assert_eq!(buf.weights.len(), n, "{name}: weights length mismatch");
        assert_eq!(buf.indices.len() % 3, 0, "{name}: indices not divisible by 3");

        for i in 0..n {
            for k in 0..3 {
                assert!(buf.positions[i][k].is_finite(), "{name}: non-finite pos at {i}");
                assert!(buf.normals[i][k].is_finite(), "{name}: non-finite normal at {i}");
            }
            let nlen = dot3(buf.normals[i], buf.normals[i]).sqrt();
            assert!(
                (nlen - 1.0).abs() < 0.05,
                "{name}: non-unit normal length {nlen} at vert {i}"
            );
            let mut wsum = 0.0_f32;
            for j in 0..4 {
                let bi = buf.bones[i][j];
                assert!(
                    bi >= 0 && (bi as usize) < BONE_COUNT,
                    "{name}: bone index {bi} out of range at vert {i}"
                );
                let w = buf.weights[i][j];
                assert!(w.is_finite() && w >= 0.0, "{name}: invalid weight {w} at vert {i}");
                wsum += w;
            }
            assert!(
                (wsum - 1.0).abs() < 1e-3,
                "{name}: skin weights sum to {wsum} at vert {i}"
            );
        }

        for &idx in &buf.indices {
            assert!(idx >= 0 && (idx as usize) < n, "{name}: index {idx} out of bounds {n}");
        }
    }

    fn assert_cw_outward_winding(name: &str, pos: &[[f32; 3]], nrm: &[[f32; 3]], idx: &[i32]) {
        let mut wrong = 0_usize;
        let mut total = 0_usize;
        let mut i = 0;
        while i + 2 < idx.len() {
            let a = idx[i] as usize;
            let b = idx[i + 1] as usize;
            let c = idx[i + 2] as usize;
            i += 3;
            let cr = cross3(sub3(pos[b], pos[a]), sub3(pos[c], pos[a]));
            let area = dot3(cr, cr).sqrt();
            if area < 1e-7 {
                continue;
            }
            let avg_n = add3(add3(nrm[a], nrm[b]), nrm[c]);
            total += 1;
            if dot3(cr, avg_n) > 0.0 {
                wrong += 1;
            }
        }
        assert!(total > 0, "{name}: no non-degenerate triangles");
        assert!(
            wrong * 100 <= total,
            "{name}: {wrong}/{total} triangles violate Godot CW outward winding"
        );
    }

    #[test]
    fn ferret_visual_meshes_are_valid_grounded_and_well_proportioned() {
        let meshes = build_ferret_visual_meshes();
        assert_valid_skinned_buffer("fur", &meshes.body.fur);
        assert_valid_skinned_buffer("nose_tongue", &meshes.body.nose_tongue);
        assert_valid_skinned_buffer("matte_details", &meshes.body.matte_details);
        assert_cw_outward_winding(
            "fur",
            &meshes.body.fur.positions,
            &meshes.body.fur.normals,
            &meshes.body.fur.indices,
        );
        assert_cw_outward_winding(
            "eyeball_sclera",
            &meshes.face.eyeball_sclera.positions,
            &meshes.face.eyeball_sclera.normals,
            &meshes.face.eyeball_sclera.indices,
        );
        assert_cw_outward_winding(
            "iris_pupil_cap",
            &meshes.face.iris_pupil_cap.positions,
            &meshes.face.iris_pupil_cap.normals,
            &meshes.face.iris_pupil_cap.indices,
        );

        let (mn, mx) = meshes.body.aabb().expect("body aabb");
        assert!(
            mn[1] >= -0.010 && mn[1] <= 0.010,
            "Ferret paws must rest right at Y=0.0 (got min_y={:.4})",
            mn[1]
        );
        let height = mx[1] - mn[1];
        assert!(
            (0.66..=0.86).contains(&height),
            "Ferret standing height should be 0.66..0.86m (got {height:.3}m)"
        );
        assert!(
            meshes.body.total_triangle_count() >= 5000,
            "Expected high-detail sculpted ferret mesh (>= 5000 tris, got {})",
            meshes.body.total_triangle_count()
        );

        assert!(!meshes.face.eyeball_sclera.is_empty());
        assert!(!meshes.face.iris_pupil_cap.is_empty());
        assert!(!meshes.face.upper_eyelid.is_empty());
        assert!(!meshes.face.lower_eyelid.is_empty());
        assert!(!meshes.face.eyebrow_l.is_empty());
        assert!(!meshes.face.eyebrow_r.is_empty());
        assert!(!meshes.face.smile_seam.is_empty());
        assert!(!meshes.face.whiskers_l.is_empty());
        assert!(!meshes.face.whiskers_r.is_empty());
    }

    #[test]
    fn nose_tongue_contains_four_grounded_paw_pads() {
        let meshes = build_ferret_visual_meshes();
        let nt = &meshes.body.nose_tongue;
        let paw_bones = [
            FerretBone::FrontPawL.idx() as i32,
            FerretBone::FrontPawR.idx() as i32,
            FerretBone::RearPawL.idx() as i32,
            FerretBone::RearPawR.idx() as i32,
        ];
        for pb in paw_bones {
            let mut pad_verts = 0_usize;
            let mut pad_min_y = f32::INFINITY;
            for (i, pos) in nt.positions.iter().enumerate() {
                if nt.bones[i][0] == pb && nt.weights[i][0] > 0.9 {
                    pad_verts += 1;
                    pad_min_y = pad_min_y.min(pos[1]);
                }
            }
            assert!(
                pad_verts >= 60,
                "Expected glossy pink main + toe pads on bone idx {pb}, got {pad_verts} verts"
            );
            assert!(
                pad_min_y >= -0.004 && pad_min_y <= 0.006,
                "Paw pad on bone idx {pb} must sit flush near Y=0.0 (got min_y={pad_min_y:.4})"
            );
        }
    }

    #[test]
    fn iris_and_sclera_uv_contracts_hold() {
        let meshes = build_ferret_visual_meshes();
        let iris = &meshes.face.iris_pupil_cap;
        let mut r_min = f32::INFINITY;
        let mut r_max = 0.0_f32;
        for uv in &iris.uvs {
            let dx = (uv[0] - 0.5) * 2.0;
            let dy = (uv[1] - 0.5) * 2.0;
            let r = (dx * dx + dy * dy).sqrt();
            r_min = r_min.min(r);
            r_max = r_max.max(r);
            assert!(
                r <= 1.001,
                "iris_pupil_cap UV radius exceeded 1.0 at uv={uv:?} (r={r:.4})"
            );
        }
        assert!(r_min < 0.01, "iris_pupil_cap center UV missing (r_min={r_min:.4})");
        assert!(
            (r_max - 1.0).abs() < 0.02,
            "iris_pupil_cap outer rim UV must reach 1.0 (r_max={r_max:.4})"
        );

        let sclera = &meshes.face.eyeball_sclera;
        let mut v_min = f32::INFINITY;
        let mut v_max = f32::NEG_INFINITY;
        let mut top_y = f32::NEG_INFINITY;
        let mut bot_y = f32::INFINITY;
        for (i, uv) in sclera.uvs.iter().enumerate() {
            v_min = v_min.min(uv[1]);
            v_max = v_max.max(uv[1]);
            if uv[1] < 0.01 {
                top_y = top_y.max(sclera.positions[i][1]);
            }
            if uv[1] > 0.99 {
                bot_y = bot_y.min(sclera.positions[i][1]);
            }
        }
        assert!(v_min <= 0.001 && v_max >= 0.999, "sclera UV.y must span 0..1 ({v_min}..{v_max})");
        assert!(
            top_y > 0.0 && bot_y < 0.0,
            "sclera UV.y=0 must be +Y top ({top_y:.4}) and UV.y=1 must be -Y bottom ({bot_y:.4})"
        );
    }

    #[test]
    fn fur_alpha_encodes_smooth_inner_ears_sleek_paws_and_fluffy_tufts() {
        let meshes = build_ferret_visual_meshes();
        let fur = &meshes.body.fur;
        let ear_l = FerretBone::EarL.idx() as i32;
        let ear_r = FerretBone::EarR.idx() as i32;
        let front_paw = FerretBone::FrontPawL.idx() as i32;
        let tail_bones = [
            FerretBone::Tail1.idx() as i32,
            FerretBone::Tail2.idx() as i32,
            FerretBone::Tail3.idx() as i32,
        ];

        let mut smooth_ear_verts = 0_usize;
        let mut fluffy_ruff_or_tail_verts = 0_usize;
        let mut sleek_paw_verts = 0_usize;
        let mut tail_min_a = f32::INFINITY;

        for (i, c) in fur.colors.iter().enumerate() {
            let a = c[3];
            assert!(a.is_finite() && (0.0..=1.0).contains(&a), "invalid fur alpha {a} at {i}");
            let b0 = fur.bones[i][0];
            if (b0 == ear_l || b0 == ear_r) && a < 0.20 {
                smooth_ear_verts += 1;
            }
            if b0 == front_paw && fur.weights[i][0] > 0.9 && (0.24..=0.40).contains(&a) {
                sleek_paw_verts += 1;
            }
            if tail_bones.contains(&b0) && fur.weights[i][0] > 0.8 {
                tail_min_a = tail_min_a.min(a);
            }
            if a >= 0.88 {
                fluffy_ruff_or_tail_verts += 1;
            }
        }
        assert!(
            smooth_ear_verts >= 60,
            "Expected smooth inner-ear verts with COLOR.a < 0.20 (got {smooth_ear_verts})"
        );
        assert!(
            sleek_paw_verts >= 60,
            "Expected sleek paw verts with COLOR.a in 0.25..0.38 (got {sleek_paw_verts})"
        );
        assert!(
            fluffy_ruff_or_tail_verts >= 400,
            "Expected extra-fluffy ruff/cheek/tail verts with COLOR.a >= 0.88 (got {fluffy_ruff_or_tail_verts})"
        );
        assert!(
            tail_min_a >= 0.84,
            "Expected bushy tail fur alpha >= 0.84 (got min {tail_min_a:.3})"
        );
    }

    #[test]
    fn eyes_are_nestled_and_smile_seam_sits_flush_above_chin() {
        let meshes = build_ferret_visual_meshes();
        let head_c = FerretBone::Head.rest_world_pos_m();
        let eye_apex_z = EYE_LOCAL_POS_M[2] + EYE_RADIUS_M;
        assert!(
            eye_apex_z < 0.130,
            "Eye apex ({eye_apex_z:.4}m) should nestle warmly behind face socket (0.136m)"
        );

        let jaw_idx = FerretBone::Jaw.idx() as i32;
        let mut chin_max_y = f32::NEG_INFINITY;
        let mut chin_max_z = f32::NEG_INFINITY;
        for (i, wp) in meshes.body.fur.positions.iter().enumerate() {
            if meshes.body.fur.bones[i][0] == jaw_idx {
                chin_max_y = chin_max_y.max(wp[1] - head_c[1]);
                chin_max_z = chin_max_z.max(wp[2] - head_c[2]);
            }
        }
        let mut smile_min_y = f32::INFINITY;
        let mut smile_max_z = f32::NEG_INFINITY;
        for p in &meshes.face.smile_seam.positions {
            smile_min_y = smile_min_y.min(p[1]);
            smile_max_z = smile_max_z.max(p[2]);
        }
        assert!(
            (smile_min_y - chin_max_y).abs() < 0.012,
            "Smile seam ({smile_min_y:.4}) must sit flush above chin ({chin_max_y:.4})"
        );
        assert!(
            smile_max_z <= chin_max_z + 0.028,
            "Smile seam ({smile_max_z:.4}) must sit cleanly on closed whisker pads above chin ({chin_max_z:.4})"
        );
        assert!(
            (0.172..=0.186).contains(&chin_max_z),
            "Lower jaw front tip ({chin_max_z:.4}) must seal carved cavity without underbite shelf"
        );
    }

    #[test]
    fn tail_has_no_spikes_exceeding_envelope_or_ear_height() {
        let meshes = build_ferret_visual_meshes();
        let tail_bones = [
            FerretBone::Tail1.idx() as i32,
            FerretBone::Tail2.idx() as i32,
            FerretBone::Tail3.idx() as i32,
        ];
        let mut max_abs_x = 0.0_f32;
        let mut max_y = 0.0_f32;
        for (i, wp) in meshes.body.fur.positions.iter().enumerate() {
            if tail_bones.contains(&meshes.body.fur.bones[i][0]) && meshes.body.fur.weights[i][0] > 0.7 {
                max_abs_x = max_abs_x.max(wp[0].abs());
                max_y = max_y.max(wp[1]);
            }
        }
        assert!(
            max_abs_x <= 0.105,
            "Tail width ({max_abs_x:.4}m half-width) exceeds sleek bottle-brush envelope"
        );
        assert!(
            max_y <= 0.62,
            "Tail tip ({max_y:.4}m) should sweep gracefully below standing ear crown"
        );
    }

    #[test]
    fn mouth_tongue_lip_and_eye_sockets_are_shell_free() {
        let meshes = build_ferret_visual_meshes();
        let fur = &meshes.body.fur;
        let nt = &meshes.body.nose_tongue;
        let jaw_idx = FerretBone::Jaw.idx() as i32;
        let tongue_idx = FerretBone::Tongue.idx() as i32;
        let head_c = FerretBone::Head.rest_world_pos_m();
        let jaw_c = FerretBone::Jaw.rest_world_pos_m();

        // Tongue top must clear hidden zero-shell lower-jaw cup floor; outer/bottom chin keeps sleek cream fur.
        let mut jaw_inner_max_a = 0.0_f32;
        let mut jaw_outer_min_a = f32::INFINITY;
        let mut jaw_top_y = f32::NEG_INFINITY;
        let mut jaw_bot_y = f32::INFINITY;
        let mut jaw_half_w = 0.0_f32;
        let mut jaw_under_max_a = 0.0_f32;
        for (i, wp) in fur.positions.iter().enumerate() {
            if fur.bones[i][0] == jaw_idx {
                jaw_top_y = jaw_top_y.max(wp[1]);
                jaw_bot_y = jaw_bot_y.min(wp[1]);
                jaw_half_w = jaw_half_w.max(wp[0].abs());
                if wp[1] > jaw_c[1] + 0.004 && wp[2] - jaw_c[2] < 0.088 {
                    jaw_inner_max_a = jaw_inner_max_a.max(fur.colors[i][3]);
                }
                if wp[1] < jaw_c[1] - 0.015 {
                    jaw_outer_min_a = jaw_outer_min_a.min(fur.colors[i][3]);
                }
                if wp[1] < jaw_c[1] - 0.018 && wp[2] - jaw_c[2] < 0.032 {
                    jaw_under_max_a = jaw_under_max_a.max(fur.colors[i][3]);
                }
            }
        }
        let mut tongue_top_y = f32::NEG_INFINITY;
        for (i, wp) in nt.positions.iter().enumerate() {
            if nt.bones[i][0] == tongue_idx {
                tongue_top_y = tongue_top_y.max(wp[1]);
            }
        }
        assert!(
            jaw_inner_max_a <= 0.14,
            "Hidden upper/inner jaw oral surface must be zero-shell (got max alpha {jaw_inner_max_a:.3})"
        );
        assert!(
            jaw_outer_min_a >= 0.40,
            "Outer/bottom chin must carry normal sleek cream fur (got min alpha {jaw_outer_min_a:.3})"
        );
        assert!(
            tongue_top_y >= jaw_top_y + 0.004,
            "Tongue top ({tongue_top_y:.4}) must clear jaw cup top ({jaw_top_y:.4})"
        );
        assert!(
            jaw_under_max_a >= 0.72,
            "Jaw rear underside must blend into chest ruff (got max alpha {jaw_under_max_a:.3})"
        );

        // Carved oral cavity must stay zero-shell inside the pocket AND completely sealed by the closed jaw.
        let mut oral_cav_verts = 0_usize;
        let (sy, cy) = EYE_OUTWARD_YAW_RAD.sin_cos();
        let mut eye_socket_checked = 0_usize;
        let mut lip_checked = 0_usize;
        for (i, wp) in fur.positions.iter().enumerate() {
            let lp = [wp[0] - head_c[0], wp[1] - head_c[1], wp[2] - head_c[2]];
            if fur.bones[i][0] != FerretBone::Head.idx() as i32 {
                continue;
            }
            let a = fur.colors[i][3];
            if lp[0].abs() < 0.028 && (-0.072..=-0.048).contains(&lp[1]) && (0.055..=0.105).contains(&lp[2]) {
                oral_cav_verts += 1;
                assert!(
                    a <= 0.24,
                    "Carved oral cavity must stay below shell cutoff (0.24) at lp={lp:?} (alpha={a:.3})"
                );
            }
            // No carved low-alpha skull hole may leak below or outside the closed lower jaw silhouette.
            if a < 0.24 && lp[1] < -0.050 && lp[2] > 0.030 {
                let below_jaw = wp[1] < jaw_bot_y - 0.004;
                let outside_jaw_w = lp[0].abs() > jaw_half_w + 0.006 && lp[1] < -0.056;
                assert!(
                    !below_jaw && !outside_jaw_w,
                    "Zero-shell skull cavity leaked outside closed jaw at lp={lp:?} (alpha={a:.3}, jaw_hw={jaw_half_w:.4}, jaw_bot_rel={:.4})",
                    jaw_bot_y - head_c[1]
                );
            }
            if lp[2] > 0.068 {
                let ox = lp[0].abs() - EYE_LOCAL_POS_M[0];
                let oy = lp[1] - EYE_LOCAL_POS_M[1];
                let oz = lp[2] - EYE_LOCAL_POS_M[2];
                let orx = ox * cy - oz * sy;
                let r_orb = (orx * orx + (oy * 1.08).powi(2)).sqrt();
                if r_orb < 0.028 {
                    eye_socket_checked += 1;
                    assert!(
                        a <= 0.16,
                        "Eye socket cavity must be shell-free at lp={lp:?} (alpha={a:.3})"
                    );
                }
            }
            if lp[1] < -0.042 && lp[2] > 0.168 {
                lip_checked += 1;
                assert!(
                    a <= 0.24,
                    "Upper lip border must stay below shell cutoff (0.24) at lp={lp:?} (alpha={a:.3})"
                );
            }
        }
        assert!(oral_cav_verts >= 6, "Expected carved zero-shell oral cavity verts (got {oral_cav_verts})");
        assert!(eye_socket_checked >= 10, "Expected orbital cavity verts checked");
        assert!(lip_checked >= 4, "Expected upper lip border verts checked");

        // Upper canines & incisors must stay tucked safely inside the closed `:3` smile seam.
        let mut upper_tooth_min_y = f32::INFINITY;
        let mut upper_tooth_max_z = f32::NEG_INFINITY;
        for (i, wp) in meshes.body.matte_details.positions.iter().enumerate() {
            let c = meshes.body.matte_details.colors[i];
            if meshes.body.matte_details.bones[i][0] == FerretBone::Head.idx() as i32 && c[0] > 0.9 {
                upper_tooth_min_y = upper_tooth_min_y.min(wp[1] - head_c[1]);
                upper_tooth_max_z = upper_tooth_max_z.max(wp[2] - head_c[2]);
            }
        }
        assert!(
            upper_tooth_min_y >= -0.058 && upper_tooth_max_z <= 0.156,
            "Upper fangs must tuck behind closed smile (min_y={upper_tooth_min_y:.4}, max_z={upper_tooth_max_z:.4})"
        );
    }

    #[test]
    fn skull_has_zero_flipped_triangles_and_smile_sits_proud_of_muzzle() {
        let meshes = build_ferret_visual_meshes();
        let fur = &meshes.body.fur;
        let head_c = FerretBone::Head.rest_world_pos_m();
        let head_idx = FerretBone::Head.idx() as i32;

        // Topological CW outward winding check on the front/chin skull sphere (strictly 0 flipped).
        let mut flipped = 0_usize;
        let mut checked = 0_usize;
        for tri in fur.indices.chunks_exact(3) {
            let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if fur.bones[a][0] != head_idx || fur.bones[b][0] != head_idx || fur.bones[c][0] != head_idx {
                continue;
            }
            // Isolate skull grid vertices inside front-lower sphere (excluding flat ear/tuft extras).
            let pa = fur.positions[a];
            let pb = fur.positions[b];
            let pc = fur.positions[c];
            let centroid = [
                (pa[0] + pb[0] + pc[0]) / 3.0 - head_c[0],
                (pa[1] + pb[1] + pc[1]) / 3.0 - head_c[1],
                (pa[2] + pb[2] + pc[2]) / 3.0 - head_c[2],
            ];
            if centroid[1] < -0.030 && centroid[2] > 0.020 && centroid[0].abs() < 0.075 {
                let cr = cross3(sub3(pb, pa), sub3(pc, pa));
                let avg_n = add3(add3(fur.normals[a], fur.normals[b]), fur.normals[c]);
                let area = dot3(cr, cr).sqrt();
                if area < 1e-7 {
                    continue;
                }
                checked += 1;
                if dot3(cr, avg_n) > 0.0 {
                    flipped += 1;
                }
            }
        }
        assert!(checked >= 200, "Expected >= 200 front-chin skull tris checked (got {checked})");
        assert_eq!(flipped, 0, "Skull front/chin has {flipped} flipped inside-out triangles");

        // Each smile_seam strand station must expose front vertices proud of the muzzle `fur` surface.
        let mut proud_samples = 0_usize;
        let x_buckets: [f32; 7] = [-0.028, -0.019, -0.011, 0.0, 0.011, 0.019, 0.028];
        for bx in x_buckets {
            let mut smile_front_z = f32::NEG_INFINITY;
            let mut smile_y = -0.044_f32;
            for sp in &meshes.face.smile_seam.positions {
                if sp[1] <= -0.032 && (sp[0] - bx).abs() < 0.004 && sp[2] > smile_front_z {
                    smile_front_z = sp[2];
                    smile_y = sp[1];
                }
            }
            let mut max_muzzle_z = f32::NEG_INFINITY;
            for (i, wp) in fur.positions.iter().enumerate() {
                if fur.bones[i][0] != head_idx {
                    continue;
                }
                let lp = [wp[0] - head_c[0], wp[1] - head_c[1], wp[2] - head_c[2]];
                if lp[2] > 0.150 && (lp[0] - bx).abs() < 0.006 && (lp[1] - smile_y).abs() < 0.005 {
                    max_muzzle_z = max_muzzle_z.max(lp[2]);
                }
            }
            if smile_front_z.is_finite() && max_muzzle_z.is_finite() {
                proud_samples += 1;
                assert!(
                    smile_front_z > max_muzzle_z,
                    "smile_seam at x={bx:.3} (front_z={smile_front_z:.4}) must sit proud of muzzle z={max_muzzle_z:.4}"
                );
            }
        }
        assert_eq!(proud_samples, x_buckets.len(), "Expected all 7 smile stations checked");
    }
}
