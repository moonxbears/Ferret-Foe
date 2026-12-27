//! Pure-Rust, Godot-free sculpted 3D geometry primitives and automotive sub-assemblies
//! for Frizzy Foe's 12 stylized multi-material road vehicles.
//!
//! # Coordinate & Winding Convention
//! ```text
//!          +Y (Up; Y = 0.0 is ground / bottom of tires)
//!          |
//!          |   +Z (Vehicle Forward / front bumper)
//!          |  /
//!          | /
//! +X <-----+----- -X
//! (Left /           (Right /
//!  LHD driver)       passenger)
//! ```
//! - Right-handed Godot Y-Up space (`+X × +Y = +Z`).
//! - Rotations follow Godot `EulerOrder::YXZ` (`Ry * Rx * Rz`).
//! - Front faces use Godot clockwise (CW) winding viewed from outside:
//!   `dot((p1 - p0) × (p2 - p0), outward_normal) < 0`.
//! - All dimensions are in meters (`_m`), angles in radians (`_rad`).

use crate::world::mesh_batch::{MeshBuffer, rotate_yxz, transform_point_yxz};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

// ---------------------------------------------------------------------------
// Shared stylized vehicle palette constants
// ---------------------------------------------------------------------------

pub const COLOR_TIRE_RUBBER: [f32; 4] = [0.16, 0.17, 0.19, 1.0];
pub const COLOR_TIRE_SIDEWALL: [f32; 4] = [0.21, 0.22, 0.25, 1.0];
pub const COLOR_WHITEWALL: [f32; 4] = [0.96, 0.95, 0.91, 1.0];
pub const COLOR_CHROME: [f32; 4] = [0.90, 0.92, 0.95, 1.0];
pub const COLOR_ALUMINUM: [f32; 4] = [0.78, 0.81, 0.85, 1.0];
pub const COLOR_DARK_METAL: [f32; 4] = [0.30, 0.33, 0.37, 1.0];
pub const COLOR_DARK_TRIM: [f32; 4] = [0.18, 0.19, 0.22, 1.0];
pub const COLOR_CHASSIS_DARK: [f32; 4] = [0.14, 0.15, 0.17, 1.0];
pub const COLOR_INTERIOR_DARK: [f32; 4] = [0.22, 0.23, 0.26, 1.0];
pub const COLOR_SEAT_TAN: [f32; 4] = [0.76, 0.56, 0.36, 1.0];
pub const COLOR_SEAT_CREAM: [f32; 4] = [0.91, 0.88, 0.80, 1.0];
pub const COLOR_SEAT_CHARCOAL: [f32; 4] = [0.26, 0.27, 0.30, 1.0];
pub const COLOR_GLASS_TINT: [f32; 4] = [0.76, 0.90, 0.96, 1.0];
pub const COLOR_HEADLIGHT: [f32; 4] = [1.0, 0.97, 0.84, 1.0];
pub const COLOR_TAILLIGHT: [f32; 4] = [0.96, 0.16, 0.14, 1.0];
pub const COLOR_AMBER_LIGHT: [f32; 4] = [1.0, 0.64, 0.10, 1.0];
pub const COLOR_SIREN_RED: [f32; 4] = [0.98, 0.14, 0.16, 1.0];
pub const COLOR_SIREN_BLUE: [f32; 4] = [0.14, 0.48, 1.0, 1.0];
pub const COLOR_WAFFLE_CONE: [f32; 4] = [0.84, 0.63, 0.36, 1.0];
pub const COLOR_WAFFLE_RIDGE: [f32; 4] = [0.74, 0.52, 0.28, 1.0];

const SMOOTH_CREASE_COS: f32 = 0.573_576_45; // cos(55 deg)

// ---------------------------------------------------------------------------
// Core 5-channel vehicle mesh container
// ---------------------------------------------------------------------------

/// 5-channel vertex-colored mesh container converted into a single multi-surface
/// `Gd<ArrayMesh>` by `crate::physics::vehicles::materials::VehicleMaterialSet`.
#[derive(Debug, Clone, Default)]
pub struct VehicleMeshSet {
    /// Satin clearcoat painted bodywork (roughness ~0.28, metallic ~0.06).
    pub paint: MeshBuffer,
    /// Bright metallic chrome / aluminum trim, bumpers, grilles, hubcaps, ladders.
    pub chrome: MeshBuffer,
    /// Matte rubber tires, dark plastic trim, wood slats, leather seats, dashboards.
    pub matte: MeshBuffer,
    /// Translucent clear automotive glass (pass opaque RGB `[r, g, b, 1.0]`; alpha comes from material).
    pub glass: MeshBuffer,
    /// Self-illuminated glossy lights: headlights, amber signals/beacons, red/blue sirens.
    pub emissive: MeshBuffer,
}

impl VehicleMeshSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn buffers(&self) -> [&MeshBuffer; 5] {
        [
            &self.paint,
            &self.chrome,
            &self.matte,
            &self.glass,
            &self.emissive,
        ]
    }

    pub fn buffers_mut(&mut self) -> [&mut MeshBuffer; 5] {
        [
            &mut self.paint,
            &mut self.chrome,
            &mut self.matte,
            &mut self.glass,
            &mut self.emissive,
        ]
    }

    pub fn total_vertex_count(&self) -> usize {
        self.buffers().iter().map(|b| b.vertex_count()).sum()
    }

    pub fn total_triangle_count(&self) -> usize {
        self.buffers().iter().map(|b| b.triangle_count()).sum()
    }

    /// Combined `(min, max)` AABB across all 5 channels.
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

    /// Shift all 5 buffers vertically so the lowest vertex sits at exact `Y = 0.0`.
    pub fn ground_to_zero(&mut self) {
        let Some((min, _)) = self.aabb() else {
            return;
        };
        let dy = -min[1];
        if dy.abs() <= 1e-6 {
            return;
        }
        for buf in self.buffers_mut() {
            for p in &mut buf.positions {
                p[1] += dy;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Internal 3D / 2D math & CW triangle emission helpers
// ---------------------------------------------------------------------------

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn mul3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn len3(v: [f32; 3]) -> f32 {
    dot3(v, v).sqrt()
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let lsq = dot3(v, v);
    if lsq <= 1e-12 {
        return [0.0, 1.0, 0.0];
    }
    mul3(v, lsq.sqrt().recip())
}

#[inline]
fn orthogonal_basis(dir: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let t = normalize3(dir);
    let up = if t[1].abs() < 0.92 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let n = normalize3(cross3(up, t));
    let b = normalize3(cross3(t, n));
    (t, n, b)
}

#[inline]
fn push_vert(
    buf: &mut MeshBuffer,
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
) -> i32 {
    let idx = buf.positions.len() as i32;
    buf.positions.push(pos);
    buf.normals.push(normal);
    buf.uvs.push(uv);
    buf.colors.push(color);
    idx
}

/// Emit a triangle with Godot CW front-face winding relative to its average vertex normal,
/// silently discarding zero-area degenerate triangles.
#[inline]
fn push_tri_cw(buf: &mut MeshBuffer, i0: i32, i1: i32, i2: i32) {
    let p0 = buf.positions[i0 as usize];
    let p1 = buf.positions[i1 as usize];
    let p2 = buf.positions[i2 as usize];
    let face = cross3(sub3(p1, p0), sub3(p2, p0));
    if dot3(face, face) <= 1e-18 {
        return;
    }
    let avg_n = add3(
        add3(buf.normals[i0 as usize], buf.normals[i1 as usize]),
        buf.normals[i2 as usize],
    );
    if dot3(face, avg_n) <= 0.0 {
        buf.indices.extend_from_slice(&[i0, i1, i2]);
    } else {
        buf.indices.extend_from_slice(&[i0, i2, i1]);
    }
}

/// Emit a quad `(a, b, c, d)` as two Godot CW triangles.
#[inline]
fn push_quad_cw(buf: &mut MeshBuffer, a: i32, b: i32, c: i32, d: i32) {
    push_tri_cw(buf, a, b, c);
    push_tri_cw(buf, a, c, d);
}

// ---------------------------------------------------------------------------
// Core sculpted 3D primitive builders
// ---------------------------------------------------------------------------

/// Append an axis-aligned or rotated sharp-edged box (for crisp plates, louvers, steps).
pub fn add_box(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    size_m: [f32; 3],
    rot_yxz_rad: [f32; 3],
    color: [f32; 4],
) {
    buf.push_box_colored(center, size_m, rot_yxz_rad, color);
}

/// Append a smooth analytical Minkowski-sum rounded/beveled cuboid (flat faces, cylindrical
/// edges, spherical corners, exact outward normals, zero pinch poles).
///
/// - `bevel_r_m`: corner/edge fillet radius in meters (clamped to `0.49 * min(size)`).
/// - `segs`: subdivisions per quarter-bevel (`1` = crisp chamfer, `2` = smooth chunky body,
///   `3` = ultra-smooth hero shell).
pub fn add_rounded_box(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    size_m: [f32; 3],
    bevel_r_m: f32,
    segs: usize,
    rot_yxz_rad: [f32; 3],
    color: [f32; 4],
) {
    let min_dim = size_m[0].min(size_m[1]).min(size_m[2]);
    let r = bevel_r_m.clamp(0.0, min_dim * 0.49);
    if r <= 1e-4 || segs == 0 {
        buf.push_box_colored(center, size_m, rot_yxz_rad, color);
        return;
    }

    let hx = size_m[0] * 0.5;
    let hy = size_m[1] * 0.5;
    let hz = size_m[2] * 0.5;

    let sample_axis = |half: f32| -> Vec<(f32, f32)> {
        let core = (half - r).max(0.0);
        if core > 1e-5 {
            let mut out = Vec::with_capacity(2 * segs + 2);
            for k in 0..=segs {
                let t = k as f32 / segs as f32;
                let ang = (1.0 - t) * FRAC_PI_4;
                out.push((-core, -ang.tan()));
            }
            for k in 0..=segs {
                let t = k as f32 / segs as f32;
                let ang = t * FRAC_PI_4;
                out.push((core, ang.tan()));
            }
            out
        } else {
            let mut out = Vec::with_capacity(2 * segs + 1);
            for k in 0..=(2 * segs) {
                let t = (k as f32 / segs as f32) - 1.0;
                let ang = t * FRAC_PI_4;
                out.push((0.0, ang.tan()));
            }
            out
        }
    };

    // Each face: (u_axis, v_axis, w_axis, half_u, half_v, half_w) with u x v == w.
    let faces: [([f32; 3], [f32; 3], [f32; 3], f32, f32, f32); 6] = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], hx, hy, hz),
        ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], hx, hy, hz),
        ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], hz, hy, hx),
        ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], hz, hy, hx),
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], hx, hz, hy),
        ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0], hx, hz, hy),
    ];

    for (u_ax, v_ax, w_ax, hu, hv, hw) in faces {
        let us = sample_axis(hu);
        let vs = sample_axis(hv);
        let cw = (hw - r).max(0.0);
        let nu = us.len();
        let nv = vs.len();
        let mut grid = Vec::with_capacity(nu * nv);

        for (iv, &(vc, vd)) in vs.iter().enumerate() {
            let v_uv = 1.0 - iv as f32 / (nv - 1) as f32;
            for (iu, &(uc, ud)) in us.iter().enumerate() {
                let u_uv = iu as f32 / (nu - 1) as f32;
                let core_pt = add3(add3(mul3(u_ax, uc), mul3(v_ax, vc)), mul3(w_ax, cw));
                let dir = add3(add3(mul3(u_ax, ud), mul3(v_ax, vd)), w_ax);
                let n_local = normalize3(dir);
                let p_local = add3(core_pt, mul3(n_local, r));
                let p = transform_point_yxz(center, rot_yxz_rad, p_local);
                let n = normalize3(rotate_yxz(rot_yxz_rad, n_local));
                grid.push(push_vert(buf, p, n, [u_uv, v_uv], color));
            }
        }

        for iv in 0..(nv - 1) {
            for iu in 0..(nu - 1) {
                let bl = grid[iv * nu + iu];
                let br = grid[iv * nu + iu + 1];
                let tl = grid[(iv + 1) * nu + iu];
                let tr = grid[(iv + 1) * nu + iu + 1];
                push_quad_cw(buf, bl, tl, tr, br);
            }
        }
    }
}

/// Extrude a 2D closed silhouette polygon in `(Z, Y)` across vehicle width `X ∈ [x_min_m, x_max_m]`,
/// with optional chamfered/beveled side edges (`bevel_m > 0.0`) and full concave ear-clipped caps.
///
/// Ideal for side-profile sculpted car bodies, sloped hoods, angled windshields, dump beds,
/// and curved garbage truck hoppers. Input vertex order may be either CW or CCW.
pub fn add_extruded_profile_x(
    buf: &mut MeshBuffer,
    profile_zy: &[[f32; 2]],
    x_min_m: f32,
    x_max_m: f32,
    bevel_m: f32,
    color: [f32; 4],
) {
    let (lo, hi) = if x_min_m <= x_max_m {
        (x_min_m, x_max_m)
    } else {
        (x_max_m, x_min_m)
    };
    extrude_profile_2d(
        buf,
        profile_zy,
        lo,
        hi,
        bevel_m,
        color,
        |u, v, w| [w, v, u],
        |nu, nv, nw| [nw, nv, nu],
    );
}

/// Extrude a 2D closed cross-section polygon in `(X, Y)` along vehicle length `Z ∈ [z_min_m, z_max_m]`,
/// with optional chamfered/beveled end edges (`bevel_m > 0.0`) and full concave ear-clipped caps.
///
/// Ideal for arched van roofs, curved hoods, V-nose panels, bumpers, and cab shells.
/// Input vertex order may be either CW or CCW.
pub fn add_extruded_profile_z(
    buf: &mut MeshBuffer,
    profile_xy: &[[f32; 2]],
    z_min_m: f32,
    z_max_m: f32,
    bevel_m: f32,
    color: [f32; 4],
) {
    let (lo, hi) = if z_min_m <= z_max_m {
        (z_min_m, z_max_m)
    } else {
        (z_max_m, z_min_m)
    };
    extrude_profile_2d(
        buf,
        profile_xy,
        lo,
        hi,
        bevel_m,
        color,
        |u, v, w| [u, v, w],
        |nu, nv, nw| [nu, nv, nw],
    );
}

/// Build a closed 3D rounded-rectangle cross-section ring in the XY plane at `z_m`,
/// ready to pass directly into [`add_lofted_sections`] or [`add_lofted_colored`].
pub fn rounded_rect_ring_xy(
    cx_m: f32,
    cy_m: f32,
    z_m: f32,
    width_m: f32,
    height_m: f32,
    corner_r_m: f32,
    corner_segs: usize,
) -> Vec<[f32; 3]> {
    let pts2 = rounded_rect_2d(cx_m, cy_m, width_m, height_m, corner_r_m, corner_segs);
    pts2.into_iter().map(|[x, y]| [x, y, z_m]).collect()
}

/// Build a closed 3D rounded-rectangle cross-section ring in the ZY plane at `x_m`,
/// ready to pass directly into [`add_lofted_sections`] or [`add_lofted_colored`].
pub fn rounded_rect_ring_zy(
    cz_m: f32,
    cy_m: f32,
    x_m: f32,
    length_m: f32,
    height_m: f32,
    corner_r_m: f32,
    corner_segs: usize,
) -> Vec<[f32; 3]> {
    let pts2 = rounded_rect_2d(cz_m, cy_m, length_m, height_m, corner_r_m, corner_segs);
    pts2.into_iter().map(|[z, y]| [x_m, y, z]).collect()
}

/// Build a closed 2D rounded rectangle polygon (CCW) centered at `(cu, cv)`.
pub fn rounded_rect_2d(
    cu: f32,
    cv: f32,
    width_m: f32,
    height_m: f32,
    corner_r_m: f32,
    corner_segs: usize,
) -> Vec<[f32; 2]> {
    let hu = width_m * 0.5;
    let hv = height_m * 0.5;
    let r = corner_r_m.clamp(0.0, hu.min(hv) * 0.98);
    let segs = corner_segs.max(1);
    let iu = (hu - r).max(0.0);
    let iv = (hv - r).max(0.0);

    let corners: [([f32; 2], f32); 4] = [
        ([cu + iu, cv - iv], -FRAC_PI_2),
        ([cu + iu, cv + iv], 0.0),
        ([cu - iu, cv + iv], FRAC_PI_2),
        ([cu - iu, cv - iv], PI),
    ];

    let mut out: Vec<[f32; 2]> = Vec::with_capacity(4 * (segs + 1));
    for (cc, start_a) in corners {
        for s in 0..=segs {
            let a = start_a + (s as f32 / segs as f32) * FRAC_PI_2;
            let (sa, ca) = a.sin_cos();
            let p = [cc[0] + ca * r, cc[1] + sa * r];
            if let Some(prev) = out.last() {
                let du = p[0] - prev[0];
                let dv = p[1] - prev[1];
                if du * du + dv * dv < 1e-10 {
                    continue;
                }
            }
            out.push(p);
        }
    }
    if out.len() > 2 {
        let first = out[0];
        let last = out[out.len() - 1];
        if (first[0] - last[0]).powi(2) + (first[1] - last[1]).powi(2) < 1e-10 {
            out.pop();
        }
    }
    out
}

/// Loft smoothly through an ordered slice of 3D closed cross-section rings (same vertex count `>= 3`).
///
/// Automatically resolves outward smooth normals relative to ring centroids so builders never
/// produce inverted faces. Optionally seals the first and last rings with centroid-fan caps.
pub fn add_lofted_sections(
    buf: &mut MeshBuffer,
    sections: &[&[[f32; 3]]],
    close_caps: bool,
    color: [f32; 4],
) {
    let colored: Vec<(&[[f32; 3]], [f32; 4])> = sections.iter().map(|&s| (s, color)).collect();
    add_lofted_colored(buf, &colored, close_caps);
}

/// Multi-color variant of [`add_lofted_sections`] where each cross-section ring carries its own color
/// (ideal for two-tone car bodies, striped surfboards, or shaded fenders).
pub fn add_lofted_colored(
    buf: &mut MeshBuffer,
    sections: &[(&[[f32; 3]], [f32; 4])],
    close_caps: bool,
) {
    let ring_count = sections.len();
    if ring_count < 2 {
        return;
    }
    let m = sections[0].0.len();
    if m < 3 || sections.iter().any(|(r, _)| r.len() != m) {
        return;
    }

    let centroids: Vec<[f32; 3]> = sections
        .iter()
        .map(|(ring, _)| {
            let mut sum = [0.0_f32; 3];
            for &p in *ring {
                sum = add3(sum, p);
            }
            mul3(sum, (m as f32).recip())
        })
        .collect();

    // Compute smooth outward normals per ring vertex; auto-detect sign against ring centroids.
    let mut raw_normals = vec![vec![[0.0_f32; 3]; m]; ring_count];
    let mut outward_score = 0.0_f32;
    for r in 0..ring_count {
        let ring = sections[r].0;
        let prev_ring = sections[r.saturating_sub(1)].0;
        let next_ring = sections[(r + 1).min(ring_count - 1)].0;
        for i in 0..m {
            let t_ring = sub3(ring[(i + 1) % m], ring[(i + m - 1) % m]);
            let t_loft = sub3(next_ring[i], prev_ring[i]);
            let cand = cross3(t_ring, t_loft);
            let radial = sub3(ring[i], centroids[r]);
            outward_score += dot3(cand, radial);
            raw_normals[r][i] = cand;
        }
    }
    let sign = if outward_score >= 0.0 { 1.0 } else { -1.0 };

    let mut grid = Vec::with_capacity(ring_count * (m + 1));
    for r in 0..ring_count {
        let v = r as f32 / (ring_count - 1) as f32;
        let (ring, col) = sections[r];
        for s in 0..=m {
            let i = s % m;
            let u = s as f32 / m as f32;
            let raw = mul3(raw_normals[r][i], sign);
            let n = if dot3(raw, raw) > 1e-12 {
                normalize3(raw)
            } else {
                normalize3(sub3(ring[i], centroids[r]))
            };
            grid.push(push_vert(buf, ring[i], n, [u, v], col));
        }
    }

    let stride = m + 1;
    for r in 0..(ring_count - 1) {
        for s in 0..m {
            let a = grid[r * stride + s];
            let b = grid[(r + 1) * stride + s];
            let c = grid[(r + 1) * stride + s + 1];
            let d = grid[r * stride + s + 1];
            push_quad_cw(buf, a, b, c, d);
        }
    }

    if close_caps {
        // Start cap (ring 0)
        let n_start = normalize3(sub3(centroids[0], centroids[1]));
        let (r0, col0) = sections[0];
        let ci = push_vert(buf, centroids[0], n_start, [0.5, 0.5], col0);
        let mut cap0 = Vec::with_capacity(m);
        for &p in r0 {
            cap0.push(push_vert(buf, p, n_start, [0.5, 0.5], col0));
        }
        for i in 0..m {
            push_tri_cw(buf, ci, cap0[i], cap0[(i + 1) % m]);
        }

        // End cap (last ring)
        let last = ring_count - 1;
        let n_end = normalize3(sub3(centroids[last], centroids[last - 1]));
        let (rl, coll) = sections[last];
        let ci = push_vert(buf, centroids[last], n_end, [0.5, 0.5], coll);
        let mut capl = Vec::with_capacity(m);
        for &p in rl {
            capl.push(push_vert(buf, p, n_end, [0.5, 0.5], coll));
        }
        for i in 0..m {
            push_tri_cw(buf, ci, capl[i], capl[(i + 1) % m]);
        }
    }
}

/// Append a smooth cylinder, frustum, or cone along local Y centered at `center`.
#[allow(clippy::too_many_arguments)]
pub fn add_cylinder(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    radius_top_m: f32,
    radius_bot_m: f32,
    height_m: f32,
    segs: usize,
    rot_yxz_rad: [f32; 3],
    cap_top: bool,
    cap_bot: bool,
    color: [f32; 4],
) {
    buf.push_cylinder_colored(
        center,
        radius_top_m,
        radius_bot_m,
        height_m,
        segs,
        rot_yxz_rad,
        cap_top,
        cap_bot,
        color,
        color,
        0.0,
    );
}

/// Append a smooth cylinder connecting arbitrary 3D endpoints `p0` and `p1`.
pub fn add_cylinder_between(
    buf: &mut MeshBuffer,
    p0: [f32; 3],
    p1: [f32; 3],
    radius_m: f32,
    segs: usize,
    cap_ends: bool,
    color: [f32; 4],
) {
    let d = sub3(p1, p0);
    if len3(d) <= 1e-5 || radius_m <= 1e-5 {
        return;
    }
    add_tube_path(buf, &[p0, p1], radius_m, segs, false, cap_ends, color);
}

/// Append a smooth capsule (cylinder + two hemispherical caps) along local Y centered at `center`.
/// Total length is `cylinder_height_m + 2 * radius_m`.
#[allow(clippy::too_many_arguments)]
pub fn add_capsule(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    radius_m: f32,
    cylinder_height_m: f32,
    radial_segs: usize,
    cap_rings: usize,
    rot_yxz_rad: [f32; 3],
    color: [f32; 4],
) {
    let segs = radial_segs.max(6);
    let rings = cap_rings.max(2);
    let hh = cylinder_height_m.max(0.0) * 0.5;

    // Build latitude profile from top pole (+Y) to bottom pole (-Y): (y, r, ny, nr)
    let mut prof: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(rings * 2 + 2);
    for i in 0..=rings {
        let phi = (i as f32 / rings as f32) * FRAC_PI_2;
        let (sp, cp) = phi.sin_cos();
        prof.push((hh + cp * radius_m, sp * radius_m, cp, sp));
    }
    for i in 0..=rings {
        let phi = FRAC_PI_2 + (i as f32 / rings as f32) * FRAC_PI_2;
        let (sp, cp) = phi.sin_cos();
        prof.push((-hh + cp * radius_m, sp * radius_m, cp, sp));
    }

    let rows = prof.len();
    let stride = segs + 1;
    let mut grid = Vec::with_capacity(rows * stride);
    for (row, &(ly, lr, ny, nr)) in prof.iter().enumerate() {
        let v = row as f32 / (rows - 1) as f32;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = (s % segs) as f32 / segs as f32 * TAU;
            let (st, ct) = theta.sin_cos();
            let p_loc = [ct * lr, ly, st * lr];
            let n_loc = normalize3([ct * nr, ny, st * nr]);
            let p = transform_point_yxz(center, rot_yxz_rad, p_loc);
            let n = normalize3(rotate_yxz(rot_yxz_rad, n_loc));
            grid.push(push_vert(buf, p, n, [u, v], color));
        }
    }

    for r in 0..(rows - 1) {
        for s in 0..segs {
            let i00 = grid[r * stride + s];
            let i01 = grid[r * stride + s + 1];
            let i10 = grid[(r + 1) * stride + s];
            let i11 = grid[(r + 1) * stride + s + 1];
            if r == 0 {
                push_tri_cw(buf, i00, i10, i11);
            } else if r == rows - 2 {
                push_tri_cw(buf, i10, i01, i00);
            } else {
                push_quad_cw(buf, i11, i01, i00, i10);
            }
        }
    }
}

/// Append a smooth capsule whose hemispherical cap centers sit at `p0` and `p1`.
pub fn add_capsule_between(
    buf: &mut MeshBuffer,
    p0: [f32; 3],
    p1: [f32; 3],
    radius_m: f32,
    radial_segs: usize,
    cap_rings: usize,
    color: [f32; 4],
) {
    let d = sub3(p1, p0);
    let dist = len3(d);
    if dist <= 1e-5 {
        add_sphere(buf, p0, [radius_m; 3], radial_segs, cap_rings * 2, [0.0; 3], color);
        return;
    }
    let (t, n, b) = orthogonal_basis(d);
    let segs = radial_segs.max(6);
    let rings = cap_rings.max(2);

    // Emit hemispherical cap at p1 (+t), cylinder shaft, and cap at p0 (-t)
    let mut prof: Vec<([f32; 3], f32, f32, f32)> = Vec::with_capacity(rings * 2 + 2);
    for i in 0..=rings {
        let phi = (i as f32 / rings as f32) * FRAC_PI_2;
        let (sp, cp) = phi.sin_cos();
        prof.push((add3(p1, mul3(t, cp * radius_m)), sp * radius_m, cp, sp));
    }
    for i in 0..=rings {
        let phi = FRAC_PI_2 + (i as f32 / rings as f32) * FRAC_PI_2;
        let (sp, cp) = phi.sin_cos();
        prof.push((add3(p0, mul3(t, cp * radius_m)), sp * radius_m, cp, sp));
    }

    let rows = prof.len();
    let stride = segs + 1;
    let mut grid = Vec::with_capacity(rows * stride);
    for (row, &(axis_pt, lr, nt, nr)) in prof.iter().enumerate() {
        let v = row as f32 / (rows - 1) as f32;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = (s % segs) as f32 / segs as f32 * TAU;
            let (st, ct) = theta.sin_cos();
            let rad_dir = add3(mul3(n, ct), mul3(b, st));
            let pos = add3(axis_pt, mul3(rad_dir, lr));
            let norm = normalize3(add3(mul3(t, nt), mul3(rad_dir, nr)));
            grid.push(push_vert(buf, pos, norm, [u, v], color));
        }
    }

    for r in 0..(rows - 1) {
        for s in 0..segs {
            let i00 = grid[r * stride + s];
            let i01 = grid[r * stride + s + 1];
            let i10 = grid[(r + 1) * stride + s];
            let i11 = grid[(r + 1) * stride + s + 1];
            if r == 0 {
                push_tri_cw(buf, i00, i10, i11);
            } else if r == rows - 2 {
                push_tri_cw(buf, i10, i01, i00);
            } else {
                push_quad_cw(buf, i11, i01, i00, i10);
            }
        }
    }
}

/// Append a smooth UV ellipsoid with per-axis radii `[rx_m, ry_m, rz_m]` and rotation `rot_yxz_rad`.
pub fn add_sphere(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    radii_m: [f32; 3],
    radial_segs: usize,
    rings: usize,
    rot_yxz_rad: [f32; 3],
    color: [f32; 4],
) {
    let segs = radial_segs.max(6);
    let bands = rings.max(3);
    let inv = [
        if radii_m[0] > 1e-5 { 1.0 / radii_m[0] } else { 1.0 },
        if radii_m[1] > 1e-5 { 1.0 / radii_m[1] } else { 1.0 },
        if radii_m[2] > 1e-5 { 1.0 / radii_m[2] } else { 1.0 },
    ];
    let stride = segs + 1;
    let mut grid = Vec::with_capacity((bands + 1) * stride);

    for r in 0..=bands {
        let v = r as f32 / bands as f32;
        let phi = v * PI;
        let (sp, cp) = phi.sin_cos();
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = (s % segs) as f32 / segs as f32 * TAU;
            let (st, ct) = theta.sin_cos();
            let p_loc = [radii_m[0] * sp * ct, radii_m[1] * cp, radii_m[2] * sp * st];
            let n_loc = if r == 0 {
                [0.0, 1.0, 0.0]
            } else if r == bands {
                [0.0, -1.0, 0.0]
            } else {
                normalize3([sp * ct * inv[0], cp * inv[1], sp * st * inv[2]])
            };
            let p = transform_point_yxz(center, rot_yxz_rad, p_loc);
            let n = normalize3(rotate_yxz(rot_yxz_rad, n_loc));
            grid.push(push_vert(buf, p, n, [u, v], color));
        }
    }

    for r in 0..bands {
        for s in 0..segs {
            let i00 = grid[r * stride + s];
            let i01 = grid[r * stride + s + 1];
            let i10 = grid[(r + 1) * stride + s];
            let i11 = grid[(r + 1) * stride + s + 1];
            if r == 0 {
                push_tri_cw(buf, i00, i10, i11);
            } else if r == bands - 1 {
                push_tri_cw(buf, i10, i01, i00);
            } else {
                push_quad_cw(buf, i11, i01, i00, i10);
            }
        }
    }
}

/// Append a smooth dome/hemisphere resting on `base_center` and rising toward local `+Y`.
#[allow(clippy::too_many_arguments)]
pub fn add_hemisphere(
    buf: &mut MeshBuffer,
    base_center: [f32; 3],
    radius_m: f32,
    height_m: f32,
    radial_segs: usize,
    rings: usize,
    rot_yxz_rad: [f32; 3],
    cap_base: bool,
    color: [f32; 4],
) {
    let segs = radial_segs.max(6);
    let bands = rings.max(2);
    let inv_r = if radius_m > 1e-5 { 1.0 / radius_m } else { 1.0 };
    let inv_h = if height_m > 1e-5 { 1.0 / height_m } else { 1.0 };
    let stride = segs + 1;
    let mut grid = Vec::with_capacity((bands + 1) * stride);

    for r in 0..=bands {
        let v = r as f32 / bands as f32;
        let phi = v * FRAC_PI_2;
        let (sp, cp) = phi.sin_cos();
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = (s % segs) as f32 / segs as f32 * TAU;
            let (st, ct) = theta.sin_cos();
            let p_loc = [radius_m * sp * ct, height_m * cp, radius_m * sp * st];
            let n_loc = if r == 0 {
                [0.0, 1.0, 0.0]
            } else {
                normalize3([sp * ct * inv_r, cp * inv_h, sp * st * inv_r])
            };
            let p = transform_point_yxz(base_center, rot_yxz_rad, p_loc);
            let n = normalize3(rotate_yxz(rot_yxz_rad, n_loc));
            grid.push(push_vert(buf, p, n, [u, v], color));
        }
    }

    for r in 0..bands {
        for s in 0..segs {
            let i00 = grid[r * stride + s];
            let i01 = grid[r * stride + s + 1];
            let i10 = grid[(r + 1) * stride + s];
            let i11 = grid[(r + 1) * stride + s + 1];
            if r == 0 {
                push_tri_cw(buf, i00, i10, i11);
            } else {
                push_quad_cw(buf, i11, i01, i00, i10);
            }
        }
    }

    if cap_base {
        let n_down = normalize3(rotate_yxz(rot_yxz_rad, [0.0, -1.0, 0.0]));
        let ci = push_vert(buf, base_center, n_down, [0.5, 0.5], color);
        let mut ring = Vec::with_capacity(segs);
        for s in 0..segs {
            let theta = s as f32 / segs as f32 * TAU;
            let (st, ct) = theta.sin_cos();
            let p = transform_point_yxz(base_center, rot_yxz_rad, [radius_m * ct, 0.0, radius_m * st]);
            ring.push(push_vert(buf, p, n_down, [0.5 + ct * 0.5, 0.5 - st * 0.5], color));
        }
        for s in 0..segs {
            push_tri_cw(buf, ci, ring[(s + 1) % segs], ring[s]);
        }
    }
}

/// Append a smooth torus lying in the local XZ plane around `center`, rotated by `rot_yxz_rad`.
#[allow(clippy::too_many_arguments)]
pub fn add_torus(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    major_r_m: f32,
    minor_r_m: f32,
    major_segs: usize,
    minor_segs: usize,
    rot_yxz_rad: [f32; 3],
    color: [f32; 4],
) {
    let maj = major_segs.max(8);
    let min = minor_segs.max(6);
    let stride = min + 1;
    let mut grid = Vec::with_capacity((maj + 1) * stride);

    for i in 0..=maj {
        let u = i as f32 / maj as f32;
        let theta = (i % maj) as f32 / maj as f32 * TAU;
        let (st, ct) = theta.sin_cos();
        for j in 0..=min {
            let v = j as f32 / min as f32;
            let psi = (j % min) as f32 / min as f32 * TAU;
            let (sp, cp) = psi.sin_cos();
            let rad = major_r_m + minor_r_m * cp;
            let p_loc = [rad * ct, minor_r_m * sp, rad * st];
            let n_loc = normalize3([cp * ct, sp, cp * st]);
            let p = transform_point_yxz(center, rot_yxz_rad, p_loc);
            let n = normalize3(rotate_yxz(rot_yxz_rad, n_loc));
            grid.push(push_vert(buf, p, n, [u, v], color));
        }
    }

    for i in 0..maj {
        for j in 0..min {
            let i00 = grid[i * stride + j];
            let i01 = grid[(i + 1) * stride + j];
            let i10 = grid[i * stride + j + 1];
            let i11 = grid[(i + 1) * stride + j + 1];
            push_quad_cw(buf, i01, i11, i10, i00);
        }
    }
}

/// Sweep a constant-radius circular tube along an arbitrary 3D polyline using parallel-transport
/// (Bishop) frames so bent racks, bull bars, mirror arms, and exhaust pipes never kink or flip.
pub fn add_tube_path(
    buf: &mut MeshBuffer,
    points: &[[f32; 3]],
    radius_m: f32,
    radial_segs: usize,
    closed_loop: bool,
    cap_ends: bool,
    color: [f32; 4],
) {
    if points.len() < 2 || radius_m <= 1e-5 {
        return;
    }
    let samples: Vec<([f32; 3], f32, [f32; 4])> =
        points.iter().map(|&p| (p, radius_m, color)).collect();
    add_variable_tube_path_impl(buf, &samples, radial_segs, closed_loop, cap_ends);
}

/// Sweep a variable-radius, per-station colored circular tube along a 3D polyline
/// (ideal for soft-serve ice cream ribbons, tapered exhaust tips, and sculpted handles).
pub fn add_variable_tube_path(
    buf: &mut MeshBuffer,
    stations: &[([f32; 3], f32, [f32; 4])],
    radial_segs: usize,
    cap_ends: bool,
) {
    add_variable_tube_path_impl(buf, stations, radial_segs, false, cap_ends);
}

fn add_variable_tube_path_impl(
    buf: &mut MeshBuffer,
    stations: &[([f32; 3], f32, [f32; 4])],
    radial_segs: usize,
    closed_loop: bool,
    cap_ends: bool,
) {
    let n_pts = stations.len();
    if n_pts < 2 {
        return;
    }
    let segs = radial_segs.max(5);

    // Compute unit tangents at every station.
    let mut tangents = Vec::with_capacity(n_pts);
    for i in 0..n_pts {
        let dir = if closed_loop {
            sub3(stations[(i + 1) % n_pts].0, stations[(i + n_pts - 1) % n_pts].0)
        } else if i == 0 {
            sub3(stations[1].0, stations[0].0)
        } else if i == n_pts - 1 {
            sub3(stations[n_pts - 1].0, stations[n_pts - 2].0)
        } else {
            sub3(stations[i + 1].0, stations[i - 1].0)
        };
        tangents.push(normalize3(dir));
    }

    // Parallel-transport (Bishop) normal frames.
    let (_, n0, _) = orthogonal_basis(tangents[0]);
    let mut normals = Vec::with_capacity(n_pts);
    normals.push(n0);
    for i in 1..n_pts {
        let t = tangents[i];
        let prev = normals[i - 1];
        let proj = sub3(prev, mul3(t, dot3(prev, t)));
        let ni = if dot3(proj, proj) > 1e-10 {
            normalize3(proj)
        } else {
            orthogonal_basis(t).1
        };
        normals.push(ni);
    }

    // Distribute closure twist smoothly if closed_loop.
    if closed_loop && n_pts >= 3 {
        let t0 = tangents[0];
        let last_n = normals[n_pts - 1];
        let proj = sub3(last_n, mul3(t0, dot3(last_n, t0)));
        if dot3(proj, proj) > 1e-10 {
            let aligned = normalize3(proj);
            let b0 = cross3(t0, n0);
            let twist = dot3(aligned, b0).atan2(dot3(aligned, n0));
            for i in 1..n_pts {
                let frac = i as f32 / n_pts as f32;
                let ang = -twist * frac;
                let (sa, ca) = ang.sin_cos();
                let ni = normals[i];
                let bi = cross3(tangents[i], ni);
                normals[i] = normalize3(add3(mul3(ni, ca), mul3(bi, sa)));
            }
        }
    }

    let ring_count = if closed_loop { n_pts + 1 } else { n_pts };
    let stride = segs + 1;
    let mut grid = Vec::with_capacity(ring_count * stride);

    for r in 0..ring_count {
        let idx = r % n_pts;
        let (center, rad, col) = stations[idx];
        let t = tangents[idx];
        let n_ax = normals[idx];
        let b_ax = normalize3(cross3(t, n_ax));
        let v = r as f32 / (ring_count - 1).max(1) as f32;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = (s % segs) as f32 / segs as f32 * TAU;
            let (st, ct) = theta.sin_cos();
            let radial = normalize3(add3(mul3(n_ax, ct), mul3(b_ax, st)));
            let p = add3(center, mul3(radial, rad.max(1e-4)));
            grid.push(push_vert(buf, p, radial, [u, v], col));
        }
    }

    for r in 0..(ring_count - 1) {
        for s in 0..segs {
            let a = grid[r * stride + s];
            let b = grid[(r + 1) * stride + s];
            let c = grid[(r + 1) * stride + s + 1];
            let d = grid[r * stride + s + 1];
            push_quad_cw(buf, a, b, c, d);
        }
    }

    if cap_ends && !closed_loop {
        // Start cap (faces -tangents[0])
        let (c0, r0, col0) = stations[0];
        if r0 > 1e-4 {
            let n_cap = mul3(tangents[0], -1.0);
            let n_ax = normals[0];
            let b_ax = normalize3(cross3(tangents[0], n_ax));
            let ci = push_vert(buf, c0, n_cap, [0.5, 0.5], col0);
            let mut ring = Vec::with_capacity(segs);
            for s in 0..segs {
                let theta = s as f32 / segs as f32 * TAU;
                let (st, ct) = theta.sin_cos();
                let radial = add3(mul3(n_ax, ct), mul3(b_ax, st));
                ring.push(push_vert(buf, add3(c0, mul3(radial, r0)), n_cap, [0.5, 0.5], col0));
            }
            for s in 0..segs {
                push_tri_cw(buf, ci, ring[s], ring[(s + 1) % segs]);
            }
        }
        // End cap (faces +tangents[last])
        let last = n_pts - 1;
        let (cl, rl, coll) = stations[last];
        if rl > 1e-4 {
            let n_cap = tangents[last];
            let n_ax = normals[last];
            let b_ax = normalize3(cross3(tangents[last], n_ax));
            let ci = push_vert(buf, cl, n_cap, [0.5, 0.5], coll);
            let mut ring = Vec::with_capacity(segs);
            for s in 0..segs {
                let theta = s as f32 / segs as f32 * TAU;
                let (st, ct) = theta.sin_cos();
                let radial = add3(mul3(n_ax, ct), mul3(b_ax, st));
                ring.push(push_vert(buf, add3(cl, mul3(radial, rl)), n_cap, [0.5, 0.5], coll));
            }
            for s in 0..segs {
                push_tri_cw(buf, ci, ring[s], ring[(s + 1) % segs]);
            }
        }
    }
}

/// Append a hero multi-color twisted soft-serve ice cream cone (textured waffle cone + rolled lip
/// + intertwined pastel helical swirl ribbons tapering to a curled tip).
///
/// In local coordinates, the pointed cone tip sits at `[0, 0, 0]` and the cone/swirl grows along
/// `+Y`, then transforms by `rot_yxz_rad` and `tip_pos`.
pub fn add_swirl_cone(
    buf: &mut MeshBuffer,
    tip_pos: [f32; 3],
    rot_yxz_rad: [f32; 3],
    cone_radius_m: f32,
    cone_len_m: f32,
    swirl_height_m: f32,
    swirl_colors: &[[f32; 4]],
) {
    let xform = |p: [f32; 3]| transform_point_yxz(tip_pos, rot_yxz_rad, p);

    // 1) Textured waffle cone (apex at y = 0, wide rim at y = cone_len_m).
    let cone_mid = xform([0.0, cone_len_m * 0.5, 0.0]);
    add_cylinder(
        buf,
        cone_mid,
        cone_radius_m,
        cone_radius_m * 0.14,
        cone_len_m,
        16,
        rot_yxz_rad,
        true,
        true,
        COLOR_WAFFLE_CONE,
    );
    // Waffle lip collar at wide end.
    add_torus(
        buf,
        xform([0.0, cone_len_m * 0.96, 0.0]),
        cone_radius_m * 0.99,
        cone_radius_m * 0.10,
        16,
        6,
        rot_yxz_rad,
        COLOR_WAFFLE_RIDGE,
    );
    // Raised waffle ridge rings along the cone.
    for k in 1..=4 {
        let frac = k as f32 / 5.0;
        let r = cone_radius_m * (0.14 + 0.86 * frac);
        add_torus(
            buf,
            xform([0.0, cone_len_m * frac, 0.0]),
            r,
            cone_radius_m * 0.032,
            14,
            5,
            rot_yxz_rad,
            COLOR_WAFFLE_RIDGE,
        );
    }

    // 2) Inner pastel soft-serve core so zero gaps show between helical strands.
    let default_cols: [[f32; 4]; 3] = [
        [0.98, 0.72, 0.80, 1.0],
        [0.99, 0.96, 0.86, 1.0],
        [0.72, 0.92, 0.84, 1.0],
    ];
    let cols = if swirl_colors.is_empty() {
        &default_cols[..]
    } else {
        swirl_colors
    };

    let core_mid = xform([0.0, cone_len_m + swirl_height_m * 0.42, 0.0]);
    add_cylinder(
        buf,
        core_mid,
        cone_radius_m * 0.12,
        cone_radius_m * 0.88,
        swirl_height_m * 0.84,
        14,
        rot_yxz_rad,
        true,
        true,
        cols[0],
    );

    // 3) Intertwined plump helical soft-serve ribbons tapering to a cute curled tip!
    let strand_count = cols.len().clamp(2, 4);
    let steps = 26usize;
    let turns = 2.35_f32;
    for (s_idx, &col) in cols.iter().take(strand_count).enumerate() {
        let phase0 = (s_idx as f32 / strand_count as f32) * TAU;
        let mut stations = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let angle = phase0 + t * turns * TAU;
            let (sa, ca) = angle.sin_cos();
            // Plump bulbous silhouette near base, gracefully tapering with a playful top curl.
            let env = (1.0 - t).powf(0.82) * (1.0 + 0.18 * (t * PI).sin());
            let orbit_r = cone_radius_m * 0.76 * env;
            let curl_offset = if t > 0.72 {
                let ct = (t - 0.72) / 0.28;
                ct * ct * cone_radius_m * 0.28
            } else {
                0.0
            };
            let local_p = [
                ca * orbit_r + curl_offset,
                cone_len_m * 0.94 + t * swirl_height_m,
                sa * orbit_r,
            ];
            let tube_r = cone_radius_m * (0.34 * (1.0 - t * 0.78) + 0.04);
            stations.push((xform(local_p), tube_r, col));
        }
        add_variable_tube_path(buf, &stations, 8, true);
    }
}

// ---------------------------------------------------------------------------
// Multi-material automotive sub-assembly helpers
// ---------------------------------------------------------------------------

/// Tire tread profile style for [`WheelSpec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreadStyle {
    /// Smooth retro/city street tire.
    Smooth,
    /// Subtle circumferential tread ribs (vans, delivery trucks, sedans).
    Ribbed,
    /// Chunky off-road knobby tread blocks (dump truck, vintage pickup, golf cart).
    Knobby,
}

/// Complete specification for a stylized multi-material vehicle wheel.
///
/// Ground-contact invariant: the wheel's outermost vertex radius (including knobby lugs)
/// equals `radius_m`, so placing the wheel center at `Y = radius_m` rests it cleanly on `Y = 0.0`.
#[derive(Debug, Clone, Copy)]
pub struct WheelSpec {
    pub radius_m: f32,
    pub width_m: f32,
    pub tread: TreadStyle,
    pub whitewall: bool,
    pub rim_color: [f32; 4],
    pub rim_is_chrome: bool,
    pub hubcap_color: [f32; 4],
    pub hubcap_is_chrome: bool,
    pub lug_count: usize,
}

impl WheelSpec {
    /// Clean city street wheel with silver rim and chrome hubcap.
    pub fn street(radius_m: f32, width_m: f32) -> Self {
        Self {
            radius_m,
            width_m,
            tread: TreadStyle::Ribbed,
            whitewall: false,
            rim_color: COLOR_ALUMINUM,
            rim_is_chrome: true,
            hubcap_color: COLOR_CHROME,
            hubcap_is_chrome: true,
            lug_count: 5,
        }
    }

    /// Retro whitewall wheel with painted rim and chrome hubcap (ice cream truck, camper van).
    pub fn whitewall(radius_m: f32, width_m: f32, rim_color: [f32; 4]) -> Self {
        Self {
            radius_m,
            width_m,
            tread: TreadStyle::Smooth,
            whitewall: true,
            rim_color,
            rim_is_chrome: false,
            hubcap_color: COLOR_CHROME,
            hubcap_is_chrome: true,
            lug_count: 5,
        }
    }

    /// Chunky off-road knobby tire (dump truck, vintage pickup, golf cart).
    pub fn knobby(radius_m: f32, width_m: f32, rim_color: [f32; 4], rim_is_chrome: bool) -> Self {
        Self {
            radius_m,
            width_m,
            tread: TreadStyle::Knobby,
            whitewall: false,
            rim_color,
            rim_is_chrome,
            hubcap_color: COLOR_DARK_METAL,
            hubcap_is_chrome: false,
            lug_count: 6,
        }
    }
}

/// Append a detailed multi-material wheel oriented along the X axis at `center`.
///
/// - `outer_side_sign`: `+1.0` for left side (`+X`, hubcap faces `+X`), `-1.0` for right side (`-X`).
/// - Outermost vertex radius equals `spec.radius_m` (even with `TreadStyle::Knobby`).
pub fn add_wheel(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    spec: WheelSpec,
    outer_side_sign: f32,
) {
    let side = if outer_side_sign >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let hw = spec.width_m * 0.5;
    let is_knobby = spec.tread == TreadStyle::Knobby;
    let crown_r = if is_knobby {
        spec.radius_m * 0.915
    } else {
        spec.radius_m
    };
    let rim_r = spec.radius_m * 0.54;
    let mid_r = (rim_r + crown_r) * 0.52;
    let radial_segs = 22usize;

    // 1) Contoured rounded-shoulder rubber tire (revolved around X axis).
    let tire_prof: [(f32, f32, [f32; 4]); 10] = [
        (-hw * 0.74, rim_r * 0.96, COLOR_TIRE_SIDEWALL),
        (-hw * 0.96, mid_r * 0.92, COLOR_TIRE_SIDEWALL),
        (-hw * 1.00, mid_r * 1.06, COLOR_TIRE_SIDEWALL),
        (-hw * 0.90, crown_r * 0.96, COLOR_TIRE_RUBBER),
        (-hw * 0.74, crown_r, COLOR_TIRE_RUBBER),
        (hw * 0.74, crown_r, COLOR_TIRE_RUBBER),
        (hw * 0.90, crown_r * 0.96, COLOR_TIRE_RUBBER),
        (hw * 1.00, mid_r * 1.06, COLOR_TIRE_SIDEWALL),
        (hw * 0.96, mid_r * 0.92, COLOR_TIRE_SIDEWALL),
        (hw * 0.74, rim_r * 0.96, COLOR_TIRE_SIDEWALL),
    ];
    add_revolved_x(&mut set.matte, center, &tire_prof, radial_segs);

    // 2) Optional tread detail (knobby lugs or subtle tread ribs).
    match spec.tread {
        TreadStyle::Knobby => {
            let lug_count = 16usize;
            let lug_h = (spec.radius_m - crown_r) * 1.06;
            let lug_r = crown_r + lug_h * 0.45;
            let lug_arc = (TAU * spec.radius_m / lug_count as f32) * 0.48;
            let lug_w = spec.width_m * 0.42;
            for i in 0..lug_count {
                let a = (i as f32 / lug_count as f32) * TAU;
                for row in [-1.0_f32, 1.0_f32] {
                    let a_off = a + if row > 0.0 { 0.12 } else { -0.12 };
                    let (so, co) = a_off.sin_cos();
                    let pos = [
                        center[0] + row * spec.width_m * 0.22,
                        center[1] + co * lug_r,
                        center[2] + so * lug_r,
                    ];
                    add_box(
                        &mut set.matte,
                        pos,
                        [lug_w, lug_h, lug_arc],
                        [a_off, 0.0, 0.0],
                        COLOR_TIRE_RUBBER,
                    );
                }
            }
        }
        TreadStyle::Ribbed => {
            for offset_x in [-hw * 0.34, hw * 0.34] {
                add_torus(
                    &mut set.matte,
                    [center[0] + offset_x, center[1], center[2]],
                    crown_r - 0.008,
                    0.010,
                    20,
                    5,
                    [0.0, 0.0, FRAC_PI_2],
                    COLOR_CHASSIS_DARK,
                );
            }
        }
        TreadStyle::Smooth => {}
    }

    // 3) Optional crisp whitewall ring on the outer sidewall.
    if spec.whitewall {
        let ww_x = center[0] + side * hw * 0.95;
        let ww_r = (rim_r + (crown_r - rim_r) * 0.34).min(crown_r * 0.84);
        let ww_minor = (crown_r - rim_r) * 0.22;
        add_torus(
            &mut set.paint,
            [ww_x, center[1], center[2]],
            ww_r,
            ww_minor * 0.55,
            20,
            6,
            [0.0, 0.0, FRAC_PI_2],
            COLOR_WHITEWALL,
        );
    }

    // 4) Recessed dish rim + rim lip on outer face, solid dark brake backing on inner face.
    let rim_buf = if spec.rim_is_chrome {
        &mut set.chrome
    } else {
        &mut set.paint
    };
    let dish_prof: [(f32, f32, [f32; 4]); 5] = [
        (side * hw * 0.82, rim_r * 1.03, spec.rim_color),
        (side * hw * 0.72, rim_r * 0.88, spec.rim_color),
        (side * hw * 0.42, rim_r * 0.72, spec.rim_color),
        (side * hw * 0.44, rim_r * 0.25, spec.rim_color),
        (side * hw * 0.44, 0.004, spec.rim_color),
    ];
    if side > 0.0 {
        add_revolved_x(rim_buf, center, &dish_prof, 18);
    } else {
        let rev: Vec<_> = dish_prof.into_iter().rev().collect();
        add_revolved_x(rim_buf, center, &rev, 18);
    }

    // Inner dark backing drum so the wheel never looks hollow from underneath.
    add_cylinder(
        &mut set.matte,
        [center[0] - side * hw * 0.25, center[1], center[2]],
        rim_r * 0.94,
        rim_r * 0.94,
        spec.width_m * 0.50,
        14,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_CHASSIS_DARK,
    );

    // 5) Domed central hubcap.
    let hub_buf = if spec.hubcap_is_chrome {
        &mut set.chrome
    } else {
        &mut set.paint
    };
    let hub_rot = if side > 0.0 {
        [0.0, 0.0, -FRAC_PI_2]
    } else {
        [0.0, 0.0, FRAC_PI_2]
    };
    add_hemisphere(
        hub_buf,
        [center[0] + side * hw * 0.44, center[1], center[2]],
        rim_r * 0.44,
        spec.width_m * 0.22,
        14,
        4,
        hub_rot,
        false,
        spec.hubcap_color,
    );

    // 6) Lug nuts ring around the hubcap.
    if spec.lug_count > 0 {
        let lug_orbit = rim_r * 0.62;
        let lug_r = (spec.radius_m * 0.048).clamp(0.014, 0.032);
        let lug_x = center[0] + side * hw * 0.54;
        for i in 0..spec.lug_count {
            let a = (i as f32 / spec.lug_count as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            add_cylinder(
                &mut set.chrome,
                [lug_x, center[1] + ca * lug_orbit, center[2] + sa * lug_orbit],
                lug_r,
                lug_r,
                lug_r * 1.4,
                6,
                [0.0, 0.0, FRAC_PI_2],
                true,
                true,
                COLOR_CHROME,
            );
        }
    }
}

/// Append twin side-by-side rear heavy-truck dualie wheels (garbage truck, dump truck, fire truck).
///
/// `outer_center` is the center of the outer tire; the inner tire is placed inward toward `X = 0`.
pub fn add_dual_wheel(
    set: &mut VehicleMeshSet,
    outer_center: [f32; 3],
    spec: WheelSpec,
    outer_side_sign: f32,
) {
    let side = if outer_side_sign >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    add_wheel(set, outer_center, spec, side);
    let inner_center = [
        outer_center[0] - side * spec.width_m * 1.06,
        outer_center[1],
        outer_center[2],
    ];
    let inner_spec = WheelSpec {
        whitewall: false,
        lug_count: 0,
        ..spec
    };
    add_wheel(set, inner_center, inner_spec, -side);
}

/// Symmetric helper placing both left (`+half_track_m`) and right (`-half_track_m`) wheels
/// grounded at `Y = spec.radius_m` along axle `z_m` (single or rear dualies).
pub fn add_axle_wheels(
    set: &mut VehicleMeshSet,
    half_track_m: f32,
    z_m: f32,
    spec: WheelSpec,
    dual: bool,
) {
    for side in [1.0_f32, -1.0_f32] {
        let center = [side * half_track_m, spec.radius_m, z_m];
        if dual {
            add_dual_wheel(set, center, spec, side);
        } else {
            add_wheel(set, center, spec, side);
        }
    }
}

/// Append a sculpted semicircular fender arch / wheel-arch flare framing a wheel well.
/// `center` should match the wheel center `[x, y, z]`; `side_sign_x` is `+1.0` (left) or `-1.0` (right).
#[allow(clippy::too_many_arguments)]
pub fn add_wheel_arch_well(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    radius_m: f32,
    depth_m: f32,
    flare_thickness_m: f32,
    side_sign_x: f32,
    flare_color: [f32; 4],
    flare_is_matte: bool,
) {
    let side = if side_sign_x >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let segs = 12usize;
    let r_mid = radius_m + flare_thickness_m * 0.5;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = -0.10 + (i as f32 / segs as f32) * (PI + 0.20);
        let (sa, ca) = a.sin_cos();
        pts.push([
            center[0] + side * depth_m * 0.35,
            center[1] + sa * r_mid,
            center[2] + ca * r_mid,
        ]);
    }
    let buf = if flare_is_matte {
        &mut set.matte
    } else {
        &mut set.paint
    };
    add_tube_path(buf, &pts, flare_thickness_m * 0.62, 8, false, true, flare_color);

    // Dark recessed wheel-well backing cylinder behind the tire.
    add_cylinder(
        &mut set.matte,
        [center[0] - side * depth_m * 0.55, center[1] + radius_m * 0.12, center[2]],
        radius_m * 0.96,
        radius_m * 0.96,
        depth_m * 0.75,
        12,
        [0.0, 0.0, FRAC_PI_2],
        true,
        true,
        COLOR_CHASSIS_DARK,
    );
}

/// Append a chunky rounded bucket seat with reclined backrest and optional headrest on chrome posts.
/// `base_pos` is the bottom-center of the seat cushion; faces `+Z` when `yaw_rad == 0.0`.
pub fn add_seat(
    set: &mut VehicleMeshSet,
    base_pos: [f32; 3],
    width_m: f32,
    yaw_rad: f32,
    seat_color: [f32; 4],
    has_headrest: bool,
) {
    let rot = [0.0, yaw_rad, 0.0];
    let xform = |local: [f32; 3]| transform_point_yxz(base_pos, rot, local);

    // Seat cushion
    add_rounded_box(
        &mut set.matte,
        xform([0.0, 0.09, 0.03]),
        [width_m, 0.16, 0.44],
        0.045,
        2,
        rot,
        seat_color,
    );
    // Reclined backrest
    let back_rot = [-0.20, yaw_rad, 0.0];
    add_rounded_box(
        &mut set.matte,
        xform([0.0, 0.38, -0.17]),
        [width_m * 0.94, 0.50, 0.14],
        0.045,
        2,
        back_rot,
        seat_color,
    );
    if has_headrest {
        for sx in [-width_m * 0.20, width_m * 0.20] {
            add_cylinder(
                &mut set.chrome,
                xform([sx, 0.64, -0.22]),
                0.014,
                0.014,
                0.10,
                6,
                back_rot,
                true,
                true,
                COLOR_CHROME,
            );
        }
        add_rounded_box(
            &mut set.matte,
            xform([0.0, 0.73, -0.24]),
            [width_m * 0.56, 0.16, 0.11],
            0.038,
            2,
            back_rot,
            seat_color,
        );
    }
}

/// Append a retro bench seat (for vintage pickup, golf cart, camper van).
pub fn add_bench_seat(
    set: &mut VehicleMeshSet,
    base_pos: [f32; 3],
    width_m: f32,
    seat_color: [f32; 4],
    backrest_height_m: f32,
) {
    add_rounded_box(
        &mut set.matte,
        [base_pos[0], base_pos[1] + 0.09, base_pos[2] + 0.02],
        [width_m, 0.16, 0.46],
        0.05,
        2,
        [0.0; 3],
        seat_color,
    );
    add_rounded_box(
        &mut set.matte,
        [
            base_pos[0],
            base_pos[1] + 0.12 + backrest_height_m * 0.5,
            base_pos[2] - 0.18,
        ],
        [width_m * 0.96, backrest_height_m, 0.15],
        0.05,
        2,
        [-0.16, 0.0, 0.0],
        seat_color,
    );
}

/// Append a tilted steering wheel with column, smooth torus rim, 3 spokes, and chrome horn boss.
/// `pitch_rad` tilts the wheel face back toward the driver (typical: `0.45..0.65 rad`).
pub fn add_steering_wheel(
    set: &mut VehicleMeshSet,
    hub_pos: [f32; 3],
    radius_m: f32,
    pitch_rad: f32,
) {
    // Torus lies in local XZ plane; rotate around X by (FRAC_PI_2 - pitch_rad) so wheel faces driver (-Z).
    let wheel_rot = [FRAC_PI_2 - pitch_rad, 0.0, 0.0];
    let rim_minor = (radius_m * 0.14).clamp(0.016, 0.032);
    add_torus(
        &mut set.matte,
        hub_pos,
        radius_m,
        rim_minor,
        16,
        6,
        wheel_rot,
        COLOR_DARK_TRIM,
    );
    // Center chrome horn cap.
    add_cylinder(
        &mut set.chrome,
        hub_pos,
        radius_m * 0.28,
        radius_m * 0.28,
        rim_minor * 2.0,
        10,
        wheel_rot,
        true,
        true,
        COLOR_CHROME,
    );
    // Steering column extending forward/down into dashboard.
    let col_dir = rotate_yxz(wheel_rot, [0.0, -1.0, 0.0]);
    let col_end = add3(hub_pos, mul3(col_dir, radius_m * 1.9));
    add_cylinder_between(&mut set.matte, hub_pos, col_end, rim_minor * 1.15, 8, true, COLOR_DARK_TRIM);

    // 3 spokes connecting hub to rim.
    for k in 0..3 {
        let a = k as f32 * (TAU / 3.0) + FRAC_PI_2;
        let (sa, ca) = a.sin_cos();
        let spoke_end = transform_point_yxz(hub_pos, wheel_rot, [ca * radius_m, 0.0, sa * radius_m]);
        add_cylinder_between(&mut set.matte, hub_pos, spoke_end, rim_minor * 0.65, 6, false, COLOR_DARK_TRIM);
    }
}

/// Append a rounded interior dashboard shelf with driver gauge binnacle and twin chrome dial rings.
pub fn add_dashboard(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    width_m: f32,
    depth_m: f32,
    height_m: f32,
    dash_color: [f32; 4],
) {
    add_rounded_box(
        &mut set.matte,
        center,
        [width_m, height_m, depth_m],
        height_m * 0.24,
        2,
        [0.0; 3],
        dash_color,
    );
    // Driver-side (+X) gauge binnacle hood.
    let driver_x = center[0] + width_m * 0.26;
    add_rounded_box(
        &mut set.matte,
        [driver_x, center[1] + height_m * 0.45, center[2] - depth_m * 0.08],
        [width_m * 0.30, height_m * 0.45, depth_m * 0.72],
        height_m * 0.14,
        2,
        [0.0; 3],
        COLOR_INTERIOR_DARK,
    );
    for dx in [-0.075_f32, 0.075] {
        add_torus(
            &mut set.chrome,
            [
                driver_x + dx,
                center[1] + height_m * 0.38,
                center[2] - depth_m * 0.46,
            ],
            0.052,
            0.010,
            10,
            5,
            [FRAC_PI_2, 0.0, 0.0],
            COLOR_CHROME,
        );
    }
}

/// Append a classic round chrome-bezeled glowing headlight facing `facing_z` (`+1.0` front, `-1.0` rear).
pub fn add_headlight_round(
    set: &mut VehicleMeshSet,
    pos: [f32; 3],
    radius_m: f32,
    facing_z: f32,
) {
    let dir = if facing_z >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let rot_lens = if dir > 0.0 {
        [FRAC_PI_2, 0.0, 0.0]
    } else {
        [-FRAC_PI_2, 0.0, 0.0]
    };
    // Chrome outer ring bezel
    add_torus(
        &mut set.chrome,
        pos,
        radius_m * 1.04,
        radius_m * 0.18,
        16,
        6,
        [FRAC_PI_2, 0.0, 0.0],
        COLOR_CHROME,
    );
    // Chrome housing barrel slightly behind bezel
    add_cylinder(
        &mut set.chrome,
        [pos[0], pos[1], pos[2] - dir * radius_m * 0.32],
        radius_m * 1.02,
        radius_m * 0.94,
        radius_m * 0.64,
        14,
        rot_lens,
        true,
        true,
        COLOR_CHROME,
    );
    // Glowing domed lens
    add_hemisphere(
        &mut set.emissive,
        [pos[0], pos[1], pos[2] + dir * radius_m * 0.02],
        radius_m * 0.94,
        radius_m * 0.34,
        14,
        4,
        rot_lens,
        false,
        COLOR_HEADLIGHT,
    );
}

/// Append a rounded rectangular headlight with optional outer amber turn-signal corner
/// (`amber_corner_sign_x`: `+1.0` puts amber on `+X` outer edge, `-1.0` on `-X`, `0.0` disables).
#[allow(clippy::too_many_arguments)]
pub fn add_headlight_rect(
    set: &mut VehicleMeshSet,
    pos: [f32; 3],
    width_m: f32,
    height_m: f32,
    depth_m: f32,
    facing_z: f32,
    amber_corner_sign_x: f32,
) {
    let dir = if facing_z >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    // Bezel frame
    add_rounded_box(
        &mut set.chrome,
        pos,
        [width_m, height_m, depth_m],
        (height_m * 0.24).min(0.04),
        2,
        [0.0; 3],
        COLOR_CHROME,
    );
    let inner_w = width_m * 0.86;
    let inner_h = height_m * 0.78;
    let lens_z = pos[2] + dir * depth_m * 0.34;
    if amber_corner_sign_x.abs() > 0.1 {
        let s = amber_corner_sign_x.signum();
        let main_w = inner_w * 0.68;
        let amber_w = inner_w * 0.28;
        add_rounded_box(
            &mut set.emissive,
            [pos[0] - s * amber_w * 0.5, pos[1], lens_z],
            [main_w, inner_h, depth_m * 0.48],
            inner_h * 0.20,
            1,
            [0.0; 3],
            COLOR_HEADLIGHT,
        );
        add_rounded_box(
            &mut set.emissive,
            [pos[0] + s * main_w * 0.52, pos[1], lens_z],
            [amber_w, inner_h, depth_m * 0.48],
            inner_h * 0.20,
            1,
            [0.0; 3],
            COLOR_AMBER_LIGHT,
        );
    } else {
        add_rounded_box(
            &mut set.emissive,
            [pos[0], pos[1], lens_z],
            [inner_w, inner_h, depth_m * 0.48],
            inner_h * 0.20,
            1,
            [0.0; 3],
            COLOR_HEADLIGHT,
        );
    }
}

/// Append a glowing red taillight with chrome/dark bezel.
pub fn add_taillight(
    set: &mut VehicleMeshSet,
    pos: [f32; 3],
    width_m: f32,
    height_m: f32,
    facing_z: f32,
) {
    let dir = if facing_z >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let depth = 0.07;
    add_rounded_box(
        &mut set.chrome,
        pos,
        [width_m, height_m, depth],
        (width_m.min(height_m) * 0.22).min(0.03),
        1,
        [0.0; 3],
        COLOR_CHROME,
    );
    add_rounded_box(
        &mut set.emissive,
        [pos[0], pos[1], pos[2] + dir * depth * 0.32],
        [width_m * 0.84, height_m * 0.82, depth * 0.55],
        (width_m.min(height_m) * 0.18).min(0.025),
        1,
        [0.0; 3],
        COLOR_TAILLIGHT,
    );
}

/// Append a small round chrome-rimmed amber turn signal or roof clearance light.
pub fn add_turn_signal(
    set: &mut VehicleMeshSet,
    pos: [f32; 3],
    radius_m: f32,
    facing_z: f32,
) {
    let dir = if facing_z >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let rot = if dir > 0.0 {
        [FRAC_PI_2, 0.0, 0.0]
    } else {
        [-FRAC_PI_2, 0.0, 0.0]
    };
    add_torus(
        &mut set.chrome,
        pos,
        radius_m,
        radius_m * 0.22,
        12,
        5,
        [FRAC_PI_2, 0.0, 0.0],
        COLOR_CHROME,
    );
    add_hemisphere(
        &mut set.emissive,
        [pos[0], pos[1], pos[2] + dir * radius_m * 0.04],
        radius_m * 0.90,
        radius_m * 0.48,
        10,
        3,
        rot,
        false,
        COLOR_AMBER_LIGHT,
    );
}

/// Append a recessed slatted radiator grille with rounded outer frame (horizontal or vertical slats).
#[allow(clippy::too_many_arguments)]
pub fn add_slatted_grille(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    width_m: f32,
    height_m: f32,
    depth_m: f32,
    slat_count: usize,
    vertical_slats: bool,
    chrome_frame: bool,
    facing_z: f32,
) {
    let dir = if facing_z >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let border = (width_m.min(height_m) * 0.11).clamp(0.022, 0.065);
    let frame_col = if chrome_frame { COLOR_CHROME } else { COLOR_DARK_TRIM };
    let frame_buf = if chrome_frame { &mut set.chrome } else { &mut set.matte };

    // Rounded outer surround ring built from a closed tube path.
    let hw = width_m * 0.5;
    let hh = height_m * 0.5;
    let corner_r = (hw.min(hh) * 0.36).max(border);
    let ring = rounded_rect_ring_xy(
        center[0],
        center[1],
        center[2] + dir * depth_m * 0.25,
        width_m,
        height_m,
        corner_r,
        3,
    );
    add_tube_path(frame_buf, &ring, border * 0.58, 8, true, false, frame_col);

    // Dark recessed grille backing box.
    add_rounded_box(
        &mut set.matte,
        [center[0], center[1], center[2] - dir * depth_m * 0.15],
        [width_m - border * 0.8, height_m - border * 0.8, depth_m * 0.70],
        corner_r * 0.65,
        2,
        [0.0; 3],
        COLOR_CHASSIS_DARK,
    );

    // Evenly spaced horizontal or vertical slats.
    let slats = slat_count.max(1);
    let slat_buf = if chrome_frame { &mut set.chrome } else { &mut set.matte };
    let slat_z = center[2] + dir * depth_m * 0.22;
    for i in 0..slats {
        let t = (i as f32 + 1.0) / (slats as f32 + 1.0) - 0.5;
        if vertical_slats {
            let sx = center[0] + t * (width_m - border * 2.0);
            add_rounded_box(
                slat_buf,
                [sx, center[1], slat_z],
                [border * 0.55, height_m - border * 1.4, depth_m * 0.52],
                border * 0.18,
                1,
                [0.0; 3],
                frame_col,
            );
        } else {
            let sy = center[1] + t * (height_m - border * 2.0);
            add_rounded_box(
                slat_buf,
                [center[0], sy, slat_z],
                [width_m - border * 1.4, border * 0.52, depth_m * 0.52],
                border * 0.18,
                1,
                [0.0; 3],
                frame_col,
            );
        }
    }
}

/// Append a chunky rounded vehicle bumper with curved wrap-around side ends and optional retro
/// vertical overrider bumperettes.
///
/// - `wrap_z_m`: how far the side tips wrap along Z (`< 0.0` wraps rearward for a front bumper;
///   `> 0.0` wraps forward for a rear bumper; `0.0` keeps a straight bar).
#[allow(clippy::too_many_arguments)]
pub fn add_bumper(
    set: &mut VehicleMeshSet,
    center: [f32; 3],
    width_m: f32,
    height_m: f32,
    depth_m: f32,
    wrap_z_m: f32,
    overriders: bool,
    is_chrome: bool,
    color: [f32; 4],
) {
    let buf = if is_chrome { &mut set.chrome } else { &mut set.paint };
    let bevel = (height_m.min(depth_m) * 0.36).min(0.06);
    add_rounded_box(buf, center, [width_m, height_m, depth_m], bevel, 2, [0.0; 3], color);

    if wrap_z_m.abs() > 0.02 {
        let end_len = wrap_z_m.abs();
        let end_z = center[2] + wrap_z_m * 0.5;
        let hw = width_m * 0.5;
        for sx in [-1.0_f32, 1.0_f32] {
            add_rounded_box(
                buf,
                [center[0] + sx * (hw - depth_m * 0.42), center[1], end_z],
                [depth_m * 0.88, height_m * 0.96, end_len + depth_m * 0.5],
                bevel * 0.9,
                2,
                [0.0; 3],
                color,
            );
        }
    }

    if overriders {
        let dir = if wrap_z_m <= 0.0 { 1.0_f32 } else { -1.0_f32 };
        let ox = width_m * 0.25;
        for sx in [-ox, ox] {
            add_rounded_box(
                buf,
                [center[0] + sx, center[1] + height_m * 0.14, center[2] + dir * depth_m * 0.46],
                [height_m * 0.58, height_m * 1.55, depth_m * 0.66],
                height_m * 0.22,
                2,
                [0.0; 3],
                color,
            );
        }
    }
}

/// Visual style for [`add_side_mirror`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirrorStyle {
    /// Cute round chrome mirror on curved stalk (sedan, convertible, pickup, camper van).
    RoundChrome,
    /// Tall commercial truck mirror on twin tubular brackets (garbage, dump, fire, delivery van).
    TruckTall,
    /// Chunky aerodynamic matte/body mirror (police SUV, ice cream truck).
    ModernSuv,
}

/// Append a side-view mirror mounted at `mount_pos` on side `side_sign_x` (`+1.0` left, `-1.0` right).
pub fn add_side_mirror(
    set: &mut VehicleMeshSet,
    mount_pos: [f32; 3],
    side_sign_x: f32,
    style: MirrorStyle,
) {
    let s = if side_sign_x >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    match style {
        MirrorStyle::RoundChrome => {
            let head = [mount_pos[0] + s * 0.14, mount_pos[1] + 0.08, mount_pos[2] - 0.02];
            add_cylinder_between(&mut set.chrome, mount_pos, head, 0.014, 6, true, COLOR_CHROME);
            add_sphere(&mut set.chrome, head, [0.068, 0.062, 0.042], 12, 6, [0.0; 3], COLOR_CHROME);
        }
        MirrorStyle::TruckTall => {
            let top_mount = [mount_pos[0], mount_pos[1] + 0.22, mount_pos[2]];
            let bot_mount = [mount_pos[0], mount_pos[1] - 0.18, mount_pos[2]];
            let out_x = mount_pos[0] + s * 0.20;
            let top_out = [out_x, mount_pos[1] + 0.18, mount_pos[2] + 0.05];
            let bot_out = [out_x, mount_pos[1] - 0.16, mount_pos[2] + 0.05];
            add_tube_path(
                &mut set.chrome,
                &[top_mount, top_out, bot_out, bot_mount],
                0.016,
                6,
                false,
                true,
                COLOR_CHROME,
            );
            add_rounded_box(
                &mut set.matte,
                [out_x + s * 0.02, mount_pos[1] + 0.01, mount_pos[2] + 0.05],
                [0.07, 0.34, 0.13],
                0.025,
                2,
                [0.0; 3],
                COLOR_DARK_TRIM,
            );
        }
        MirrorStyle::ModernSuv => {
            let head = [mount_pos[0] + s * 0.14, mount_pos[1] + 0.04, mount_pos[2] - 0.03];
            add_cylinder_between(&mut set.matte, mount_pos, head, 0.022, 6, true, COLOR_DARK_TRIM);
            add_rounded_box(
                &mut set.matte,
                head,
                [0.14, 0.12, 0.09],
                0.032,
                2,
                [0.0; 3],
                COLOR_DARK_TRIM,
            );
        }
    }
}

/// Append a slender windshield wiper blade resting cleanly against a tilted windshield.
///
/// - `pivot_pos`: base of wiper arm near lower windshield trim.
/// - `tilt_x_rad`: windshield rake angle around X (`> 0` leans top of windshield toward `-Z`).
/// - `sweep_z_rad`: wiper angle across windshield plane (e.g., `0.45..1.1 rad`).
pub fn add_wiper(
    set: &mut VehicleMeshSet,
    pivot_pos: [f32; 3],
    blade_len_m: f32,
    tilt_x_rad: f32,
    sweep_z_rad: f32,
) {
    let rot = [-tilt_x_rad, 0.0, sweep_z_rad];
    let arm_tip = transform_point_yxz(pivot_pos, rot, [0.0, blade_len_m * 0.55, 0.0]);
    let blade_a = transform_point_yxz(pivot_pos, rot, [0.0, blade_len_m * 0.25, 0.008]);
    let blade_b = transform_point_yxz(pivot_pos, rot, [0.0, blade_len_m, 0.008]);
    add_cylinder_between(&mut set.matte, pivot_pos, arm_tip, 0.009, 5, true, COLOR_DARK_TRIM);
    add_cylinder_between(&mut set.matte, blade_a, blade_b, 0.012, 5, true, COLOR_CHASSIS_DARK);
}

/// Append a classic chrome tubular roof rack with rounded perimeter rail, 4 mounting feet,
/// and evenly spaced cross slats (compact blue sedan suitcase & VW camper van surfboard).
pub fn add_roof_rack(
    set: &mut VehicleMeshSet,
    base_center: [f32; 3],
    width_m: f32,
    length_m: f32,
    height_m: f32,
    slat_count: usize,
) {
    let tube_r = 0.020_f32;
    let rail_y = base_center[1] + height_m;
    let hw = width_m * 0.5;
    let hl = length_m * 0.5;
    let corner_r = (hw.min(hl) * 0.28).max(0.06);

    // Upper chrome perimeter loop in XZ plane.
    let pts2 = rounded_rect_2d(base_center[0], base_center[2], width_m, length_m, corner_r, 3);
    let upper: Vec<[f32; 3]> = pts2.iter().map(|&[x, z]| [x, rail_y, z]).collect();
    add_tube_path(&mut set.chrome, &upper, tube_r, 8, true, false, COLOR_CHROME);

    // Lower deck perimeter loop slightly above feet.
    let deck_y = base_center[1] + height_m * 0.36;
    let lower: Vec<[f32; 3]> = pts2.iter().map(|&[x, z]| [x, deck_y, z]).collect();
    add_tube_path(&mut set.chrome, &lower, tube_r * 0.82, 8, true, false, COLOR_CHROME);

    // 4 corner mounting legs reaching down to roof surface.
    let fx = hw - corner_r * 0.65;
    let fz = hl - corner_r * 0.65;
    for sx in [-1.0_f32, 1.0_f32] {
        for sz in [-1.0_f32, 1.0_f32] {
            let foot = [base_center[0] + sx * (fx + 0.04), base_center[1], base_center[2] + sz * fz];
            let top = [base_center[0] + sx * fx, rail_y, base_center[2] + sz * fz];
            add_cylinder_between(&mut set.chrome, foot, top, tube_r * 0.90, 6, true, COLOR_CHROME);
        }
    }

    // Cross slats along the rack floor.
    let slats = slat_count.max(2);
    for i in 0..slats {
        let t = (i as f32 + 0.5) / slats as f32 - 0.5;
        let sz = base_center[2] + t * (length_m - corner_r * 1.4);
        add_cylinder_between(
            &mut set.chrome,
            [base_center[0] - hw + 0.02, deck_y, sz],
            [base_center[0] + hw - 0.02, deck_y, sz],
            tube_r * 0.72,
            6,
            false,
            COLOR_ALUMINUM,
        );
    }
}

/// Append a round roof emergency rotary beacon (chrome collar + glowing dome).
pub fn add_beacon(
    set: &mut VehicleMeshSet,
    base_pos: [f32; 3],
    radius_m: f32,
    height_m: f32,
    light_color: [f32; 4],
) {
    let collar_h = (height_m * 0.24).clamp(0.025, 0.06);
    add_cylinder(
        &mut set.chrome,
        [base_pos[0], base_pos[1] + collar_h * 0.5, base_pos[2]],
        radius_m * 1.02,
        radius_m * 1.08,
        collar_h,
        14,
        [0.0; 3],
        true,
        true,
        COLOR_CHROME,
    );
    let cyl_h = (height_m - collar_h - radius_m * 0.72).max(0.01);
    add_cylinder(
        &mut set.emissive,
        [base_pos[0], base_pos[1] + collar_h + cyl_h * 0.5, base_pos[2]],
        radius_m * 0.92,
        radius_m * 0.98,
        cyl_h,
        14,
        [0.0; 3],
        false,
        false,
        light_color,
    );
    add_hemisphere(
        &mut set.emissive,
        [base_pos[0], base_pos[1] + collar_h + cyl_h, base_pos[2]],
        radius_m * 0.92,
        radius_m * 0.72,
        14,
        4,
        [0.0; 3],
        false,
        light_color,
    );
}

/// Append a police roof lightbar (blue left `+X`, chrome/white center speaker housing, red right `-X`).
pub fn add_lightbar(
    set: &mut VehicleMeshSet,
    base_pos: [f32; 3],
    width_m: f32,
    height_m: f32,
    depth_m: f32,
) {
    let foot_h = height_m * 0.28;
    let bar_h = height_m * 0.72;
    let bar_y = base_pos[1] + foot_h + bar_h * 0.5;
    let bevel = (bar_h.min(depth_m) * 0.38).min(0.07);

    // Mounting feet
    for sx in [-width_m * 0.34, width_m * 0.34] {
        add_rounded_box(
            &mut set.matte,
            [base_pos[0] + sx, base_pos[1] + foot_h * 0.5, base_pos[2]],
            [0.08, foot_h + 0.02, depth_m * 0.80],
            0.018,
            1,
            [0.0; 3],
            COLOR_DARK_TRIM,
        );
    }

    // Center white/chrome housing
    let mid_w = width_m * 0.24;
    add_rounded_box(
        &mut set.chrome,
        [base_pos[0], bar_y, base_pos[2]],
        [mid_w, bar_h * 0.96, depth_m * 0.96],
        bevel * 0.85,
        2,
        [0.0; 3],
        COLOR_CHROME,
    );

    // Left (+X) blue dome, Right (-X) red dome
    let wing_w = (width_m - mid_w) * 0.5 + 0.02;
    let wing_off = mid_w * 0.5 + wing_w * 0.46;
    add_rounded_box(
        &mut set.emissive,
        [base_pos[0] + wing_off, bar_y, base_pos[2]],
        [wing_w, bar_h, depth_m],
        bevel,
        2,
        [0.0; 3],
        COLOR_SIREN_BLUE,
    );
    add_rounded_box(
        &mut set.emissive,
        [base_pos[0] - wing_off, bar_y, base_pos[2]],
        [wing_w, bar_h, depth_m],
        bevel,
        2,
        [0.0; 3],
        COLOR_SIREN_RED,
    );
}

/// Append a clean translucent glass window quad defined by 4 corner points
/// (`p_bl`, `p_tl`, `p_tr`, `p_br`) with automatic outward normal facing `outward_hint`.
pub fn add_window_pane(
    set: &mut VehicleMeshSet,
    p_bl: [f32; 3],
    p_tl: [f32; 3],
    p_tr: [f32; 3],
    p_br: [f32; 3],
    outward_hint: [f32; 3],
    tint_color: [f32; 4],
) {
    let raw_n = cross3(sub3(p_tr, p_bl), sub3(p_tl, p_bl));
    let n = if dot3(raw_n, outward_hint) >= 0.0 {
        normalize3(raw_n)
    } else {
        normalize3(mul3(raw_n, -1.0))
    };
    let i0 = push_vert(&mut set.glass, p_bl, n, [0.0, 1.0], tint_color);
    let i1 = push_vert(&mut set.glass, p_tl, n, [0.0, 0.0], tint_color);
    let i2 = push_vert(&mut set.glass, p_tr, n, [1.0, 0.0], tint_color);
    let i3 = push_vert(&mut set.glass, p_br, n, [1.0, 1.0], tint_color);
    push_quad_cw(&mut set.glass, i0, i1, i2, i3);
}

/// Append a crisp miniature vehicle door handle on side `side_sign_x` (`+1.0` left, `-1.0` right).
pub fn add_door_handle(
    set: &mut VehicleMeshSet,
    pos: [f32; 3],
    side_sign_x: f32,
    is_chrome: bool,
) {
    let s = if side_sign_x >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let buf = if is_chrome { &mut set.chrome } else { &mut set.matte };
    let col = if is_chrome { COLOR_CHROME } else { COLOR_DARK_TRIM };
    add_rounded_box(
        buf,
        [pos[0] + s * 0.022, pos[1], pos[2]],
        [0.036, 0.032, 0.135],
        0.012,
        1,
        [0.0; 3],
        col,
    );
}

// ---------------------------------------------------------------------------
// Internal helpers: surface of revolution around X, 2D extrusion, ear clipping
// ---------------------------------------------------------------------------

/// Revolve a profile of `(x_offset_m, radius_m, color)` points around the X axis at `center`.
fn add_revolved_x(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    profile: &[(f32, f32, [f32; 4])],
    radial_segs: usize,
) {
    let n_prof = profile.len();
    if n_prof < 2 {
        return;
    }
    let segs = radial_segs.max(8);

    // Compute smooth 2D outward profile normals `(nx, nr)` in (x, r) plane.
    let mut prof_n = Vec::with_capacity(n_prof);
    for i in 0..n_prof {
        let (x0, r0, _) = profile[i.saturating_sub(1)];
        let (x1, r1, _) = profile[(i + 1).min(n_prof - 1)];
        let dx = x1 - x0;
        let dr = r1 - r0;
        // Outward normal for profile moving from -X to +X along outer surface: (-dr, dx).
        let len = (dx * dx + dr * dr).sqrt().max(1e-6);
        prof_n.push((-dr / len, dx / len));
    }

    let stride = segs + 1;
    let mut grid = Vec::with_capacity(n_prof * stride);
    for (p_idx, &(lx, lr, col)) in profile.iter().enumerate() {
        let v = p_idx as f32 / (n_prof - 1) as f32;
        let (nx, nr) = prof_n[p_idx];
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let a = (s % segs) as f32 / segs as f32 * TAU;
            let (sa, ca) = a.sin_cos();
            let pos = [center[0] + lx, center[1] + ca * lr, center[2] + sa * lr];
            let norm = normalize3([nx, ca * nr, sa * nr]);
            grid.push(push_vert(buf, pos, norm, [u, v], col));
        }
    }

    for p in 0..(n_prof - 1) {
        for s in 0..segs {
            let a = grid[p * stride + s];
            let b = grid[(p + 1) * stride + s];
            let c = grid[(p + 1) * stride + s + 1];
            let d = grid[p * stride + s + 1];
            push_quad_cw(buf, a, b, c, d);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn extrude_profile_2d<FPos, FNorm>(
    buf: &mut MeshBuffer,
    raw_profile: &[[f32; 2]],
    w_min: f32,
    w_max: f32,
    bevel_m: f32,
    color: [f32; 4],
    map_pos: FPos,
    map_norm: FNorm,
) where
    FPos: Fn(f32, f32, f32) -> [f32; 3],
    FNorm: Fn(f32, f32, f32) -> [f32; 3],
{
    let span = w_max - w_min;
    if span <= 1e-5 {
        return;
    }
    let poly = clean_and_orient_ccw(raw_profile);
    let n = poly.len();
    if n < 3 {
        return;
    }

    // Outward 2D edge normals for CCW polygon: for edge (du, dv), outward is (dv, -du).
    let mut edge_n = Vec::with_capacity(n);
    let mut edge_len = Vec::with_capacity(n);
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let du = b[0] - a[0];
        let dv = b[1] - a[1];
        let l = du.hypot(dv).max(1e-6);
        edge_len.push(l);
        edge_n.push([dv / l, -du / l]);
    }

    let b = bevel_m.clamp(0.0, span * 0.45);
    let inner_poly = if b > 1e-4 {
        inset_ccw_polygon(&poly, &edge_n, &edge_len, b)
    } else {
        None
    };

    let (cap_poly, w_lo_wall, w_hi_wall) = match &inner_poly {
        Some(inner) => (inner.as_slice(), w_min + b, w_max - b),
        None => (poly.as_slice(), w_min, w_max),
    };

    // 1) Main side wall between w_lo_wall and w_hi_wall (smooth across gentle curves, sharp on corners).
    emit_extrude_wall_strip(
        buf,
        &poly,
        &poly,
        &edge_n,
        w_lo_wall,
        w_hi_wall,
        0.0,
        color,
        &map_pos,
        &map_norm,
    );

    // 2) Optional front & back bevel strips.
    if let Some(ref inner) = inner_poly {
        emit_extrude_wall_strip(
            buf,
            inner,
            &poly,
            &edge_n,
            w_min,
            w_lo_wall,
            -0.707_106_77,
            color,
            &map_pos,
            &map_norm,
        );
        emit_extrude_wall_strip(
            buf,
            &poly,
            inner,
            &edge_n,
            w_hi_wall,
            w_max,
            0.707_106_77,
            color,
            &map_pos,
            &map_norm,
        );
    }

    // 3) Ear-clipped end caps at w_min (-w normal) and w_max (+w normal).
    let tris = triangulate_ccw_2d(cap_poly);
    let n_lo = normalize3(map_norm(0.0, 0.0, -1.0));
    let n_hi = normalize3(map_norm(0.0, 0.0, 1.0));

    let lo_verts: Vec<i32> = cap_poly
        .iter()
        .map(|&[u, v]| push_vert(buf, map_pos(u, v, w_min), n_lo, [u, v], color))
        .collect();
    let hi_verts: Vec<i32> = cap_poly
        .iter()
        .map(|&[u, v]| push_vert(buf, map_pos(u, v, w_max), n_hi, [u, v], color))
        .collect();

    for [a, b_idx, c] in tris {
        push_tri_cw(buf, lo_verts[a], lo_verts[b_idx], lo_verts[c]);
        push_tri_cw(buf, hi_verts[a], hi_verts[b_idx], hi_verts[c]);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_extrude_wall_strip<FPos, FNorm>(
    buf: &mut MeshBuffer,
    ring_a: &[[f32; 2]],
    ring_b: &[[f32; 2]],
    edge_n: &[[f32; 2]],
    w_a: f32,
    w_b: f32,
    nw_bias: f32,
    color: [f32; 4],
    map_pos: &FPos,
    map_norm: &FNorm,
) where
    FPos: Fn(f32, f32, f32) -> [f32; 3],
    FNorm: Fn(f32, f32, f32) -> [f32; 3],
{
    let n = ring_a.len();
    let radial_scale = (1.0 - nw_bias * nw_bias).max(0.0).sqrt();

    let vertex_normal_2d = |v_idx: usize, e_idx: usize| -> [f32; 2] {
        let prev_e = (v_idx + n - 1) % n;
        let next_e = v_idx;
        let n_prev = edge_n[prev_e];
        let n_next = edge_n[next_e];
        let d = n_prev[0] * n_next[0] + n_prev[1] * n_next[1];
        if d >= SMOOTH_CREASE_COS {
            let sx = n_prev[0] + n_next[0];
            let sy = n_prev[1] + n_next[1];
            let l = sx.hypot(sy).max(1e-6);
            [sx / l, sy / l]
        } else {
            edge_n[e_idx]
        }
    };

    for i in 0..n {
        let j = (i + 1) % n;
        let n2_i = vertex_normal_2d(i, i);
        let n2_j = vertex_normal_2d(j, i);
        let ni = normalize3(map_norm(n2_i[0] * radial_scale, n2_i[1] * radial_scale, nw_bias));
        let nj = normalize3(map_norm(n2_j[0] * radial_scale, n2_j[1] * radial_scale, nw_bias));

        let p_ai = map_pos(ring_a[i][0], ring_a[i][1], w_a);
        let p_bi = map_pos(ring_b[i][0], ring_b[i][1], w_b);
        let p_bj = map_pos(ring_b[j][0], ring_b[j][1], w_b);
        let p_aj = map_pos(ring_a[j][0], ring_a[j][1], w_a);

        let u0 = i as f32 / n as f32;
        let u1 = (i + 1) as f32 / n as f32;
        let v0 = push_vert(buf, p_ai, ni, [u0, 0.0], color);
        let v1 = push_vert(buf, p_bi, ni, [u0, 1.0], color);
        let v2 = push_vert(buf, p_bj, nj, [u1, 1.0], color);
        let v3 = push_vert(buf, p_aj, nj, [u1, 0.0], color);
        push_quad_cw(buf, v0, v1, v2, v3);
    }
}

fn signed_area_2d(pts: &[[f32; 2]]) -> f32 {
    let n = pts.len();
    let mut sum = 0.0_f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum * 0.5
}

fn clean_and_orient_ccw(raw: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut pts: Vec<[f32; 2]> = Vec::with_capacity(raw.len());
    for &p in raw {
        if let Some(&prev) = pts.last() {
            let du = p[0] - prev[0];
            let dv = p[1] - prev[1];
            if du * du + dv * dv < 1e-10 {
                continue;
            }
        }
        pts.push(p);
    }
    if pts.len() > 2 {
        let first = pts[0];
        let last = pts[pts.len() - 1];
        if (first[0] - last[0]).powi(2) + (first[1] - last[1]).powi(2) < 1e-10 {
            pts.pop();
        }
    }
    if pts.len() < 3 {
        return Vec::new();
    }
    let area = signed_area_2d(&pts);
    if area.abs() < 1e-8 {
        return Vec::new();
    }
    if area < 0.0 {
        pts.reverse();
    }
    pts
}

fn inset_ccw_polygon(
    poly: &[[f32; 2]],
    edge_n: &[[f32; 2]],
    edge_len: &[f32],
    bevel: f32,
) -> Option<Vec<[f32; 2]>> {
    let n = poly.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev_e = (i + n - 1) % n;
        let next_e = i;
        let np = edge_n[prev_e];
        let nn = edge_n[next_e];
        let mx = np[0] + nn[0];
        let my = np[1] + nn[1];
        let mlen = mx.hypot(my);
        let max_step = 0.35 * edge_len[prev_e].min(edge_len[next_e]);
        let (dx, dy) = if mlen > 1e-5 {
            let ux = mx / mlen;
            let uy = my / mlen;
            let cos_half = (ux * nn[0] + uy * nn[1]).clamp(0.45, 1.0);
            let dist = (bevel / cos_half).min(max_step);
            (ux * dist, uy * dist)
        } else {
            let dist = bevel.min(max_step);
            (nn[0] * dist, nn[1] * dist)
        };
        out.push([poly[i][0] - dx, poly[i][1] - dy]);
    }
    // Reject degenerate inversions on very narrow profiles.
    if signed_area_2d(&out) <= signed_area_2d(poly) * 0.05 {
        return None;
    }
    Some(out)
}

#[inline]
fn cross_2d(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

#[inline]
fn point_in_tri_2d(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let c1 = cross_2d(a, b, p);
    let c2 = cross_2d(b, c, p);
    let c3 = cross_2d(c, a, p);
    c1 >= -1e-7 && c2 >= -1e-7 && c3 >= -1e-7
}

fn triangulate_ccw_2d(pts: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let mut rem: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n - 2);

    while rem.len() > 3 {
        let len = rem.len();
        let mut ear_pos: Option<usize> = None;

        for idx in 0..len {
            let ia = rem[(idx + len - 1) % len];
            let ib = rem[idx];
            let ic = rem[(idx + 1) % len];
            if cross_2d(pts[ia], pts[ib], pts[ic]) <= 1e-7 {
                continue;
            }
            let mut contains_other = false;
            for (k, &ip) in rem.iter().enumerate() {
                if k == idx || k == (idx + len - 1) % len || k == (idx + 1) % len {
                    continue;
                }
                if point_in_tri_2d(pts[ip], pts[ia], pts[ib], pts[ic]) {
                    contains_other = true;
                    break;
                }
            }
            if !contains_other {
                ear_pos = Some(idx);
                break;
            }
        }

        let chosen = ear_pos.unwrap_or_else(|| {
            // Fallback for nearly collinear vertices: clip the most convex corner.
            let mut best_i = 0;
            let mut best_area = f32::NEG_INFINITY;
            for idx in 0..len {
                let ia = rem[(idx + len - 1) % len];
                let ib = rem[idx];
                let ic = rem[(idx + 1) % len];
                let area = cross_2d(pts[ia], pts[ib], pts[ic]);
                if area > best_area {
                    best_area = area;
                    best_i = idx;
                }
            }
            best_i
        });

        let ia = rem[(chosen + len - 1) % len];
        let ib = rem[chosen];
        let ic = rem[(chosen + 1) % len];
        tris.push([ia, ib, ic]);
        rem.remove(chosen);
    }

    tris.push([rem[0], rem[1], rem[2]]);
    tris
}

// ---------------------------------------------------------------------------
// Pure-Rust unit tests (winding, finite normals, valid indices, ground contact)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_mesh_buffer(buf: &MeshBuffer, label: &str) {
        assert!(!buf.is_empty(), "{label}: buffer is empty");
        assert_eq!(buf.indices.len() % 3, 0, "{label}: index count not multiple of 3");
        assert_eq!(buf.positions.len(), buf.normals.len(), "{label}: normals length mismatch");
        assert_eq!(buf.positions.len(), buf.uvs.len(), "{label}: uvs length mismatch");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{label}: colors length mismatch");

        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite position at {i}: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            assert!(
                n[0].is_finite() && n[1].is_finite() && n[2].is_finite(),
                "{label}: non-finite normal at {i}: {n:?}"
            );
            let l = len3(*n);
            assert!(
                (l - 1.0).abs() < 1e-3,
                "{label}: non-unit normal at {i}: len={l}, n={n:?}"
            );
        }

        for tri in buf.indices.chunks_exact(3) {
            let i0 = tri[0] as usize;
            let i1 = tri[1] as usize;
            let i2 = tri[2] as usize;
            assert!(
                i0 < buf.positions.len() && i1 < buf.positions.len() && i2 < buf.positions.len(),
                "{label}: out-of-bounds index {tri:?} (len={})",
                buf.positions.len()
            );
            let p0 = buf.positions[i0];
            let p1 = buf.positions[i1];
            let p2 = buf.positions[i2];
            let face = cross3(sub3(p1, p0), sub3(p2, p0));
            let avg_n = normalize3(add3(
                add3(buf.normals[i0], buf.normals[i1]),
                buf.normals[i2],
            ));
            let d = dot3(face, avg_n);
            assert!(
                d < -1e-7,
                "{label}: triangle {tri:?} is not Godot CW front-facing (dot={d}, face={face:?}, n={avg_n:?})"
            );
        }
    }

    fn assert_valid_vehicle_set(set: &VehicleMeshSet, label: &str) {
        let names = ["paint", "chrome", "matte", "glass", "emissive"];
        let mut non_empty = 0;
        for (buf, ch) in set.buffers().iter().zip(names) {
            if !buf.is_empty() {
                non_empty += 1;
                assert_valid_mesh_buffer(buf, &format!("{label}.{ch}"));
            }
        }
        assert!(non_empty > 0, "{label}: all 5 channels are empty");
    }

    #[test]
    fn rounded_box_has_exact_bounds_and_cw_winding() {
        let mut buf = MeshBuffer::new();
        add_rounded_box(
            &mut buf,
            [0.0, 1.0, 0.0],
            [2.0, 1.2, 3.4],
            0.22,
            2,
            [0.0; 3],
            [0.3, 0.6, 0.9, 1.0],
        );
        assert_valid_mesh_buffer(&buf, "rounded_box");
        let (min, max) = buf.aabb().unwrap();
        assert!((min[0] + 1.0).abs() < 1e-4 && (max[0] - 1.0).abs() < 1e-4);
        assert!((min[1] - 0.4).abs() < 1e-4 && (max[1] - 1.6).abs() < 1e-4);
        assert!((min[2] + 1.7).abs() < 1e-4 && (max[2] - 1.7).abs() < 1e-4);
    }

    #[test]
    fn extruded_profiles_handle_concave_silhouettes_and_bevels() {
        let pickup_zy: [[f32; 2]; 7] = [
            [-1.8, 0.4],
            [1.8, 0.4],
            [1.8, 1.0],
            [0.6, 1.05],
            [0.2, 1.85],
            [-0.8, 1.85],
            [-1.8, 1.1],
        ];
        let mut bx = MeshBuffer::new();
        add_extruded_profile_x(&mut bx, &pickup_zy, -0.9, 0.9, 0.08, [0.9, 0.2, 0.2, 1.0]);
        assert_valid_mesh_buffer(&bx, "extruded_profile_x");
        let (min, max) = bx.aabb().unwrap();
        assert!((min[0] + 0.9).abs() < 1e-4 && (max[0] - 0.9).abs() < 1e-4);

        let roof_xy: [[f32; 2]; 6] = [
            [-0.95, 0.5],
            [0.95, 0.5],
            [0.90, 1.8],
            [0.55, 2.15],
            [-0.55, 2.15],
            [-0.90, 1.8],
        ];
        let mut bz = MeshBuffer::new();
        add_extruded_profile_z(&mut bz, &roof_xy, -2.0, 2.0, 0.09, [0.95, 0.92, 0.84, 1.0]);
        assert_valid_mesh_buffer(&bz, "extruded_profile_z");
        let (min, max) = bz.aabb().unwrap();
        assert!((min[2] + 2.0).abs() < 1e-4 && (max[2] - 2.0).abs() < 1e-4);
    }

    #[test]
    fn lofted_sections_and_basic_solids_pass_winding() {
        let r0 = rounded_rect_ring_xy(0.0, 0.72, -1.5, 1.50, 0.76, 0.20, 3);
        let r1 = rounded_rect_ring_xy(0.0, 0.80, 0.0, 1.72, 0.92, 0.24, 3);
        let r2 = rounded_rect_ring_xy(0.0, 0.68, 1.5, 1.42, 0.66, 0.22, 3);
        let mut buf = MeshBuffer::new();
        add_lofted_sections(&mut buf, &[&r0, &r1, &r2], true, [0.45, 0.78, 0.66, 1.0]);
        assert_valid_mesh_buffer(&buf, "lofted_sections");

        let mut solids = MeshBuffer::new();
        add_cylinder(&mut solids, [0.0, 0.5, 0.0], 0.2, 0.25, 1.0, 12, [0.1, 0.2, 0.0], true, true, COLOR_CHROME);
        add_capsule(&mut solids, [1.0, 0.5, 0.0], 0.14, 0.6, 10, 3, [0.3, 0.0, 0.2], COLOR_CHROME);
        add_capsule_between(&mut solids, [0.0, 0.2, 0.0], [0.4, 0.9, 0.5], 0.08, 8, 3, COLOR_CHROME);
        add_sphere(&mut solids, [-1.0, 0.5, 0.0], [0.25, 0.18, 0.30], 12, 6, [0.0, 0.4, 0.0], COLOR_CHROME);
        add_hemisphere(&mut solids, [0.0, 1.2, 0.0], 0.22, 0.18, 12, 4, [0.0; 3], true, COLOR_SIREN_BLUE);
        add_torus(&mut solids, [0.0, 0.6, 1.0], 0.25, 0.06, 14, 6, [0.5, 0.0, 0.0], COLOR_DARK_TRIM);
        add_tube_path(
            &mut solids,
            &[[0.0, 0.0, 0.0], [0.0, 0.6, 0.0], [0.4, 0.8, 0.2], [0.8, 0.8, 0.2]],
            0.04,
            8,
            false,
            true,
            COLOR_CHROME,
        );
        assert_valid_mesh_buffer(&solids, "solids");
    }

    #[test]
    fn swirl_cone_is_watertight_and_cw() {
        let mut buf = MeshBuffer::new();
        add_swirl_cone(
            &mut buf,
            [0.0, 2.4, -0.4],
            [0.55, 0.0, 0.15],
            0.34,
            0.82,
            0.78,
            &[
                [0.98, 0.72, 0.80, 1.0],
                [0.99, 0.96, 0.86, 1.0],
                [0.72, 0.92, 0.84, 1.0],
            ],
        );
        assert_valid_mesh_buffer(&buf, "swirl_cone");
        assert!(buf.triangle_count() > 400);
    }

    #[test]
    fn wheels_rest_cleanly_on_ground_and_all_subassemblies_are_valid() {
        let mut set = VehicleMeshSet::new();

        let r_street = 0.36;
        add_axle_wheels(&mut set, 0.82, 1.25, WheelSpec::street(r_street, 0.24), false);

        let r_ww = 0.40;
        add_wheel(&mut set, [0.88, r_ww, 0.0], WheelSpec::whitewall(r_ww, 0.26, [0.96, 0.74, 0.80, 1.0]), 1.0);

        let r_knobby = 0.54;
        add_dual_wheel(&mut set, [-1.02, r_knobby, -1.35], WheelSpec::knobby(r_knobby, 0.34, [0.96, 0.52, 0.10, 1.0], false), -1.0);

        let (min, _max) = set.aabb().unwrap();
        assert!(
            min[1] >= -0.025 && min[1] <= 0.02,
            "wheels should rest on Y=0.0, got min_y={}",
            min[1]
        );

        add_wheel_arch_well(&mut set, [0.82, r_street, 1.25], r_street + 0.08, 0.28, 0.07, 1.0, COLOR_DARK_TRIM, true);
        add_seat(&mut set, [0.38, 0.52, -0.10], 0.48, 0.0, COLOR_SEAT_TAN, true);
        add_bench_seat(&mut set, [0.0, 0.52, -0.80], 1.20, COLOR_SEAT_CREAM, 0.46);
        add_steering_wheel(&mut set, [0.38, 0.96, 0.42], 0.19, 0.52);
        add_dashboard(&mut set, [0.0, 0.92, 0.68], 1.48, 0.34, 0.24, COLOR_INTERIOR_DARK);
        add_headlight_round(&mut set, [0.58, 0.78, 1.85], 0.13, 1.0);
        add_headlight_rect(&mut set, [-0.58, 0.78, 1.85], 0.26, 0.14, 0.08, 1.0, -1.0);
        add_taillight(&mut set, [0.58, 0.78, -1.85], 0.18, 0.10, -1.0);
        add_turn_signal(&mut set, [0.64, 0.58, 1.85], 0.045, 1.0);
        add_slatted_grille(&mut set, [0.0, 0.72, 1.86], 0.78, 0.36, 0.08, 4, false, true, 1.0);
        add_bumper(&mut set, [0.0, 0.42, 1.92], 1.72, 0.14, 0.12, -0.24, true, true, COLOR_CHROME);
        add_side_mirror(&mut set, [0.88, 1.28, 0.55], 1.0, MirrorStyle::RoundChrome);
        add_side_mirror(&mut set, [-0.88, 1.28, 0.55], -1.0, MirrorStyle::TruckTall);
        add_side_mirror(&mut set, [0.88, 1.18, 0.35], 1.0, MirrorStyle::ModernSuv);
        add_wiper(&mut set, [0.22, 1.12, 0.88], 0.38, 0.35, 0.65);
        add_roof_rack(&mut set, [0.0, 1.82, -0.20], 1.22, 1.45, 0.12, 4);
        add_beacon(&mut set, [0.0, 1.96, 0.60], 0.09, 0.16, COLOR_AMBER_LIGHT);
        add_lightbar(&mut set, [0.0, 1.96, 0.10], 1.08, 0.18, 0.26);
        add_window_pane(
            &mut set,
            [0.65, 1.10, 0.85],
            [0.58, 1.66, 0.55],
            [-0.58, 1.66, 0.55],
            [-0.65, 1.10, 0.85],
            [0.0, 0.4, 1.0],
            COLOR_GLASS_TINT,
        );
        add_door_handle(&mut set, [0.86, 0.92, -0.05], 1.0, true);

        set.ground_to_zero();
        let (gmin, _gmax) = set.aabb().unwrap();
        assert!(gmin[1].abs() < 1e-5, "ground_to_zero failed: min_y={}", gmin[1]);
        assert_valid_vehicle_set(&set, "all_subassemblies");
        for buf in set.buffers() {
            assert!(!buf.is_empty());
        }
    }
}
