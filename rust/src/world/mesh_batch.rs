//! Pure-Rust indexed mesh buffer and stylized toy-box primitive builder, plus thin Godot
//! `ArrayMesh` conversion and AABB recentering helpers so every emitted mesh node
//! sits at its own world-space center.
//!
//! Coordinate & winding invariant:
//! - Rotations follow Godot `Node3D` default `EulerOrder::YXZ` (`Ry * Rx * Rz`).
//! - Front faces use Godot clockwise (CW) winding viewed from outside:
//!   `dot((p1 - p0) x (p2 - p0), outward_normal) < 0`.

use godot::builtin::{
    Color, PackedColorArray, PackedFloat32Array, PackedInt32Array, PackedVector2Array,
    PackedVector3Array, VarArray, Variant, Vector2, Vector3,
};
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::meta::ToGodot;
use godot::obj::{EngineEnum, Gd, NewGd};
use std::f32::consts::{PI, TAU};

/// Default radial segment count for prominent batched cylinders (columns, tanks, barrels).
pub const DEFAULT_CYL_SEGS: usize = 12;

/// Low-poly radial segment count for thin posts, poles, and small cylindrical fixtures.
pub const LOW_POLY_CYL_SEGS: usize = 8;

/// Pure-Rust indexed triangle mesh buffer convertible into a Godot `ArrayMesh`.
#[derive(Debug, Clone, Default)]
pub struct MeshBuffer {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Optional per-vertex RGBA color (when populated, length matches `positions`).
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<i32>,
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn mul3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

fn basis_from_axis(axis: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let up = normalize3(axis);
    let ref_v = if up[0].abs() < 0.8 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let v = normalize3(cross3(ref_v, up));
    let u = normalize3(cross3(up, v));
    (u, up, v)
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = dot3(v, v);
    if len_sq <= 1e-12 {
        return [0.0, 1.0, 0.0];
    }
    let inv = len_sq.sqrt().recip();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

/// Rotate a direction vector using Godot `EulerOrder::YXZ` (`Ry * Rx * Rz`).
#[inline]
pub fn rotate_yxz(rot: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    let (sx, cx) = rot[0].sin_cos();
    let (sy, cy) = rot[1].sin_cos();
    let (sz, cz) = rot[2].sin_cos();
    // Z
    let x1 = v[0] * cz - v[1] * sz;
    let y1 = v[0] * sz + v[1] * cz;
    let z1 = v[2];
    // X
    let x2 = x1;
    let y2 = y1 * cx - z1 * sx;
    let z2 = y1 * sx + z1 * cx;
    // Y
    [x2 * cy + z2 * sy, y2, -x2 * sy + z2 * cy]
}

/// Transform a local point by `rot_yxz` then translate by `pos`.
#[inline]
pub fn transform_point_yxz(pos: [f32; 3], rot_yxz: [f32; 3], local: [f32; 3]) -> [f32; 3] {
    add3(pos, rotate_yxz(rot_yxz, local))
}

impl MeshBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.positions.clear();
        self.normals.clear();
        self.uvs.clear();
        self.colors.clear();
        self.indices.clear();
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    #[inline]
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    #[inline]
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Return the axis-aligned `(min, max)` bounds of all vertices, or `None` if empty.
    pub fn aabb(&self) -> Option<([f32; 3], [f32; 3])> {
        let first = *self.positions.first()?;
        let mut min = first;
        let mut max = first;
        for p in &self.positions[1..] {
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        Some((min, max))
    }

    /// Shift all vertices so this buffer's AABB center sits at `(0, 0, 0)` and return that center.
    pub fn recenter_to_origin(&mut self) -> [f32; 3] {
        let Some((min, max)) = self.aabb() else {
            return [0.0; 3];
        };
        let center = [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ];
        for p in &mut self.positions {
            p[0] -= center[0];
            p[1] -= center[1];
            p[2] -= center[2];
        }
        center
    }

    /// Append another indexed buffer into `self`, rebasing triangle indices.
    pub fn append(&mut self, other: &MeshBuffer) {
        if other.is_empty() {
            return;
        }
        let base = self.positions.len() as i32;
        let copy_colors = self.colors.len() == self.positions.len()
            && other.colors.len() == other.positions.len();
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        if copy_colors {
            self.colors.extend_from_slice(&other.colors);
        }
        self.indices.extend(other.indices.iter().map(|idx| idx + base));
    }

    #[inline]
    fn push_vertex(
        &mut self,
        pos: [f32; 3],
        normal: [f32; 3],
        uv: [f32; 2],
        color: Option<[f32; 4]>,
    ) -> i32 {
        let idx = self.positions.len() as i32;
        self.positions.push(pos);
        self.normals.push(normal);
        self.uvs.push(uv);
        if let Some(c) = color {
            self.colors.push(c);
        }
        idx
    }

    /// Push a CW quad `(a, b, c, d)` as two indexed triangles `(a, b, c)` and `(a, c, d)`.
    #[inline]
    fn push_quad_indices(&mut self, a: i32, b: i32, c: i32, d: i32) {
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }

    /// Append a box centered at `pos` with dimensions `size` and Euler rotation `rot_yxz`.
    pub fn push_box(&mut self, pos: [f32; 3], size: [f32; 3], rot_yxz: [f32; 3]) {
        self.push_box_impl(pos, size, rot_yxz, None);
    }

    /// Append a vertex-colored box centered at `pos` with dimensions `size` and `rot_yxz`.
    pub fn push_box_colored(
        &mut self,
        pos: [f32; 3],
        size: [f32; 3],
        rot_yxz: [f32; 3],
        color: [f32; 4],
    ) {
        self.push_box_impl(pos, size, rot_yxz, Some(color));
    }

    fn push_box_impl(
        &mut self,
        pos: [f32; 3],
        size: [f32; 3],
        rot_yxz: [f32; 3],
        color: Option<[f32; 4]>,
    ) {
        let hx = size[0] * 0.5;
        let hy = size[1] * 0.5;
        let hz = size[2] * 0.5;

        // Each tuple: (center_dir, right_u, up_v, outward_normal) with right_u x up_v == outward_normal.
        let faces: [([f32; 3], [f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([0.0, 0.0, hz], [hx, 0.0, 0.0], [0.0, hy, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, -hz], [-hx, 0.0, 0.0], [0.0, hy, 0.0], [0.0, 0.0, -1.0]),
            ([hx, 0.0, 0.0], [0.0, 0.0, -hz], [0.0, hy, 0.0], [1.0, 0.0, 0.0]),
            ([-hx, 0.0, 0.0], [0.0, 0.0, hz], [0.0, hy, 0.0], [-1.0, 0.0, 0.0]),
            ([0.0, hy, 0.0], [hx, 0.0, 0.0], [0.0, 0.0, -hz], [0.0, 1.0, 0.0]),
            ([0.0, -hy, 0.0], [hx, 0.0, 0.0], [0.0, 0.0, hz], [0.0, -1.0, 0.0]),
        ];

        for (fc, u, v, n) in faces {
            let wn = normalize3(rotate_yxz(rot_yxz, n));
            let bl = transform_point_yxz(pos, rot_yxz, sub3(sub3(fc, u), v));
            let tl = transform_point_yxz(pos, rot_yxz, add3(sub3(fc, u), v));
            let tr = transform_point_yxz(pos, rot_yxz, add3(add3(fc, u), v));
            let br = transform_point_yxz(pos, rot_yxz, sub3(add3(fc, u), v));
            let i0 = self.push_vertex(bl, wn, [0.0, 1.0], color);
            let i1 = self.push_vertex(tl, wn, [0.0, 0.0], color);
            let i2 = self.push_vertex(tr, wn, [1.0, 0.0], color);
            let i3 = self.push_vertex(br, wn, [1.0, 1.0], color);
            // CW viewed from outside: bl -> tl -> tr -> br
            self.push_quad_indices(i0, i1, i2, i3);
        }
    }

    /// Append a generously chamfered/beveled box centered at `pos` with smooth bevel normals
    /// (zero sharp 90° edges, zero flat-wall shading bow, exact AABB `size` when axis-aligned).
    pub fn push_beveled_box(
        &mut self,
        pos: [f32; 3],
        size: [f32; 3],
        bevel: f32,
        rot_yxz: [f32; 3],
    ) {
        self.push_beveled_box_impl(pos, size, bevel, rot_yxz, None);
    }

    /// Append a vertex-colored beveled box centered at `pos` with smooth bevel normals
    /// (`24` vertices, `44` CW triangles; falls back to `push_box_colored` when `bevel <= 1e-4`).
    pub fn push_beveled_box_colored(
        &mut self,
        pos: [f32; 3],
        size: [f32; 3],
        bevel: f32,
        rot_yxz: [f32; 3],
        color: [f32; 4],
    ) {
        self.push_beveled_box_impl(pos, size, bevel, rot_yxz, Some(color));
    }

    fn push_beveled_box_impl(
        &mut self,
        pos: [f32; 3],
        size: [f32; 3],
        bevel: f32,
        rot_yxz: [f32; 3],
        color: Option<[f32; 4]>,
    ) {
        let hx = size[0] * 0.5;
        let hy = size[1] * 0.5;
        let hz = size[2] * 0.5;
        let min_half = hx.min(hy).min(hz);
        let r = bevel.clamp(0.0, (min_half * 0.46).max(0.0));
        if r <= 1e-4 || min_half <= 1e-4 {
            self.push_box_impl(pos, size, rot_yxz, color);
            return;
        }
        let ix = hx - r;
        let iy = hy - r;
        let iz = hz - r;

        // 6 flat inner faces (4 vertices each = 24 vertices). Flat normals stay pure so large walls
        // never pillow-shade, while the shared vertices make bevel strips & corners C1-smooth.
        let faces: [([f32; 3], [f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([0.0, 0.0, hz], [ix, 0.0, 0.0], [0.0, iy, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, -hz], [-ix, 0.0, 0.0], [0.0, iy, 0.0], [0.0, 0.0, -1.0]),
            ([hx, 0.0, 0.0], [0.0, 0.0, -iz], [0.0, iy, 0.0], [1.0, 0.0, 0.0]),
            ([-hx, 0.0, 0.0], [0.0, 0.0, iz], [0.0, iy, 0.0], [-1.0, 0.0, 0.0]),
            ([0.0, hy, 0.0], [ix, 0.0, 0.0], [0.0, 0.0, -iz], [0.0, 1.0, 0.0]),
            ([0.0, -hy, 0.0], [ix, 0.0, 0.0], [0.0, 0.0, iz], [0.0, -1.0, 0.0]),
        ];

        let mut fv = [[0_i32; 4]; 6];
        for (fi, (fc, u, v, n)) in faces.into_iter().enumerate() {
            let wn = normalize3(rotate_yxz(rot_yxz, n));
            let bl = transform_point_yxz(pos, rot_yxz, sub3(sub3(fc, u), v));
            let tl = transform_point_yxz(pos, rot_yxz, add3(sub3(fc, u), v));
            let tr = transform_point_yxz(pos, rot_yxz, add3(add3(fc, u), v));
            let br = transform_point_yxz(pos, rot_yxz, sub3(add3(fc, u), v));
            fv[fi][0] = self.push_vertex(bl, wn, [0.0, 1.0], color);
            fv[fi][1] = self.push_vertex(tl, wn, [0.0, 0.0], color);
            fv[fi][2] = self.push_vertex(tr, wn, [1.0, 0.0], color);
            fv[fi][3] = self.push_vertex(br, wn, [1.0, 1.0], color);
            self.push_quad_indices(fv[fi][0], fv[fi][1], fv[fi][2], fv[fi][3]);
        }

        // 12 smooth chamfer edge quads (CW viewed from outside).
        let edges: [(i32, i32, i32, i32); 12] = [
            (fv[0][1], fv[4][0], fv[4][3], fv[0][2]), // +Z / +Y
            (fv[0][3], fv[5][2], fv[5][1], fv[0][0]), // +Z / -Y
            (fv[0][2], fv[2][1], fv[2][0], fv[0][3]), // +Z / +X
            (fv[0][0], fv[3][3], fv[3][2], fv[0][1]), // +Z / -X
            (fv[1][1], fv[4][2], fv[4][1], fv[1][2]), // -Z / +Y
            (fv[1][3], fv[5][0], fv[5][3], fv[1][0]), // -Z / -Y
            (fv[1][0], fv[2][3], fv[2][2], fv[1][1]), // -Z / +X
            (fv[1][2], fv[3][1], fv[3][0], fv[1][3]), // -Z / -X
            (fv[2][1], fv[4][3], fv[4][2], fv[2][2]), // +X / +Y
            (fv[2][3], fv[5][3], fv[5][2], fv[2][0]), // +X / -Y
            (fv[3][1], fv[4][1], fv[4][0], fv[3][2]), // -X / +Y
            (fv[3][3], fv[5][1], fv[5][0], fv[3][0]), // -X / -Y
        ];
        for (a, b, c, d) in edges {
            self.push_quad_indices(a, b, c, d);
        }

        // 8 smooth corner bevel triangles oriented strictly CW outward from `pos`.
        let corners: [(i32, i32, i32); 8] = [
            (fv[0][2], fv[4][3], fv[2][1]), // +X +Y +Z
            (fv[0][1], fv[3][2], fv[4][0]), // -X +Y +Z
            (fv[0][3], fv[2][0], fv[5][2]), // +X -Y +Z
            (fv[0][0], fv[5][1], fv[3][3]), // -X -Y +Z
            (fv[1][2], fv[4][1], fv[3][1]), // -X +Y -Z
            (fv[1][1], fv[2][2], fv[4][2]), // +X +Y -Z
            (fv[1][3], fv[3][0], fv[5][0]), // -X -Y -Z
            (fv[1][0], fv[5][3], fv[2][3]), // +X -Y -Z
        ];
        for (a, b, c) in corners {
            let pa = self.positions[a as usize];
            let pb = self.positions[b as usize];
            let pc = self.positions[c as usize];
            let mid = [
                (pa[0] + pb[0] + pc[0]) / 3.0,
                (pa[1] + pb[1] + pc[1]) / 3.0,
                (pa[2] + pb[2] + pc[2]) / 3.0,
            ];
            let outward = sub3(mid, pos);
            let raw_face = cross3(sub3(pb, pa), sub3(pc, pa));
            if dot3(raw_face, outward) < 0.0 {
                self.indices.extend_from_slice(&[a, b, c]);
            } else {
                self.indices.extend_from_slice(&[a, c, b]);
            }
        }
    }

    /// Recompute smooth area-weighted normals over `[first_vert..]` from triangles `[first_idx..]`,
    /// applying optional upward tilt only when it keeps every triangle strictly CW front-facing.
    fn recompute_smooth_normals_range(
        &mut self,
        first_vert: usize,
        first_idx: usize,
        up_tilt: f32,
    ) {
        let vcount = self.positions.len() - first_vert;
        let mut accum = vec![[0.0_f32; 3]; vcount];
        for tri in self.indices[first_idx..].chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let out_n = cross3(
                sub3(self.positions[i2], self.positions[i0]),
                sub3(self.positions[i1], self.positions[i0]),
            );
            for idx in [i0, i1, i2] {
                if idx >= first_vert {
                    accum[idx - first_vert] = add3(accum[idx - first_vert], out_n);
                }
            }
        }
        for (i, raw) in accum.into_iter().enumerate() {
            let base_n = normalize3(raw);
            let tilted = normalize3([base_n[0], base_n[1] + up_tilt, base_n[2]]);
            self.normals[first_vert + i] = if dot3(tilted, base_n) > 0.35 {
                tilted
            } else {
                base_n
            };
        }
    }

    /// Ensure blended vertex normals in `[first_vert..]` stay strictly CW-compatible with every
    /// triangle in `[first_idx..]` (`dot(face, avg_n) < -1e-4`).
    fn enforce_cw_normal_compatibility(&mut self, first_vert: usize, first_idx: usize) {
        for tri in self.indices[first_idx..].chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let face = cross3(
                sub3(self.positions[i1], self.positions[i0]),
                sub3(self.positions[i2], self.positions[i0]),
            );
            let avg = add3(add3(self.normals[i0], self.normals[i1]), self.normals[i2]);
            if dot3(face, avg) < -1e-4 {
                continue;
            }
            let geom_n = normalize3(mul3(face, -1.0));
            for idx in [i0, i1, i2] {
                if idx >= first_vert {
                    self.normals[idx] =
                        normalize3(add3(mul3(self.normals[idx], 0.30), mul3(geom_n, 0.70)));
                }
            }
        }
    }

    /// Append a multi-ring organically flared root trunk tapering smoothly upward,
    /// with optional forked bough branches specified as tip offsets relative to `base_pos`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_flared_trunk_colored(
        &mut self,
        base_pos: [f32; 3],
        height: f32,
        radius_root: f32,
        radius_mid: f32,
        radius_top: f32,
        radial_segs: usize,
        flare_rings: usize,
        root_flare_amp: f32,
        color_bot: [f32; 4],
        color_top: [f32; 4],
        branches: &[[f32; 3]],
    ) {
        let segs = radial_segs.max(8);
        let rings = flare_rings.max(3);
        let first_vert = self.positions.len();
        let first_idx = self.indices.len();

        let mut grid = Vec::with_capacity((rings + 1) * (segs + 1));
        for r in 0..=rings {
            let t = r as f32 / rings as f32;
            let flare_w = (1.0 - t).powf(2.6);
            let base_r = lerp3([radius_mid, 0.0, 0.0], [radius_top, 0.0, 0.0], t)[0]
                + (radius_root - radius_mid) * flare_w;
            let col = lerp4(color_bot, color_top, t);
            let y = base_pos[1] + height * t;
            for s in 0..=segs {
                let wrap = s % segs;
                let u = s as f32 / segs as f32;
                let a = (wrap as f32 / segs as f32) * TAU;
                let (sa, ca) = a.sin_cos();
                let root_lobe = 1.0 + root_flare_amp * flare_w * (5.0 * a).cos();
                let rad = base_r * root_lobe;
                let p = [base_pos[0] + ca * rad, y, base_pos[2] + sa * rad];
                grid.push(self.push_vertex(p, [ca, 0.08, sa], [u, 1.0 - t], Some(col)));
            }
        }

        let stride = segs + 1;
        for r in 0..rings {
            for s in 0..segs {
                let b0 = grid[r * stride + s];
                let b1 = grid[r * stride + s + 1];
                let t0 = grid[(r + 1) * stride + s];
                let t1 = grid[(r + 1) * stride + s + 1];
                self.push_quad_indices(b1, t1, t0, b0);
            }
        }
        self.recompute_smooth_normals_range(first_vert, first_idx, 0.0);
        self.enforce_cw_normal_compatibility(first_vert, first_idx);

        // Optional forked bough branches sprouting smoothly from the upper trunk.
        let branch_bot_col = lerp4(color_bot, color_top, 0.72);
        let b_segs = (segs / 2).clamp(6, 10);
        for &offset in branches {
            let start = [base_pos[0], base_pos[1] + height * 0.76, base_pos[2]];
            let end = add3(base_pos, offset);
            let delta = sub3(end, start);
            let len = dot3(delta, delta).sqrt();
            if len <= 1e-4 {
                continue;
            }
            let (u_ax, up_ax, v_ax) = basis_from_axis(delta);
            let r0 = radius_top * 0.70;
            let r1 = radius_top * 0.34;
            let slope = (r0 - r1) / len;
            let bf_vert = self.positions.len();
            let bf_idx = self.indices.len();
            let mut bot_r = Vec::with_capacity(b_segs + 1);
            let mut top_r = Vec::with_capacity(b_segs + 1);
            for s in 0..=b_segs {
                let wrap = s % b_segs;
                let a = (wrap as f32 / b_segs as f32) * TAU;
                let (sa, ca) = a.sin_cos();
                let rad_dir = add3(mul3(u_ax, ca), mul3(v_ax, sa));
                let n = normalize3(add3(rad_dir, mul3(up_ax, slope)));
                let pb = add3(start, mul3(rad_dir, r0));
                let pt = add3(end, mul3(rad_dir, r1));
                bot_r.push(self.push_vertex(pb, n, [s as f32 / b_segs as f32, 1.0], Some(branch_bot_col)));
                top_r.push(self.push_vertex(pt, n, [s as f32 / b_segs as f32, 0.0], Some(color_top)));
            }
            for s in 0..b_segs {
                self.push_quad_indices(bot_r[s + 1], top_r[s + 1], top_r[s], bot_r[s]);
            }
            self.enforce_cw_normal_compatibility(bf_vert, bf_idx);
        }
    }

    /// Append a multi-ring fluted, drooping scalloped bell-shaped pine tier with a soft rounded
    /// bottom rim overhang, shaded underside tuck, and smooth outward-blended normals.
    #[allow(clippy::too_many_arguments)]
    pub fn push_scalloped_bell_tier(
        &mut self,
        center: [f32; 3],
        radius: f32,
        height: f32,
        flutes: usize,
        rings: usize,
        droop: f32,
        flute_amp: f32,
        yaw_rad: f32,
        color_bot: [f32; 4],
        color_top: [f32; 4],
    ) {
        let f_count = flutes.max(5);
        let segs = f_count * 3;
        let bands = rings.max(3);
        let [cx, base_y, cz] = center;
        let first_vert = self.positions.len();
        let first_idx = self.indices.len();

        let apex_idx = self.push_vertex([cx, base_y + height, cz], [0.0, 1.0, 0.0], [0.5, 0.0], Some(color_top));
        let mut grid = Vec::with_capacity((bands + 1) * (segs + 1));
        for r in 1..=bands {
            let v = r as f32 / bands as f32;
            // Smooth plump bell flare curve with rounded upper crown tapering softly into scalloped skirt.
            let bell_r = radius * (v.powf(0.76) * 0.82 + 0.18 * (v * PI * 0.5).sin());
            let f_env = v * v;
            let col = lerp4(color_top, color_bot, v.powf(0.92));
            for s in 0..=segs {
                let wrap = s % segs;
                let u = s as f32 / segs as f32;
                let local_a = (wrap as f32 / segs as f32) * TAU;
                let a = local_a + yaw_rad;
                let (sa, ca) = a.sin_cos();
                let wave = (f_count as f32 * local_a).cos();
                let rad = bell_r * (1.0 + flute_amp * f_env * wave);
                let y = base_y + height * (1.0 - v) - droop * height * f_env * (0.45 + 0.55 * wave);
                grid.push(self.push_vertex(
                    [cx + ca * rad, y, cz + sa * rad],
                    [ca, 0.45, sa],
                    [u, v],
                    Some(col),
                ));
            }
        }

        // Rounded curled rim lip ring giving the skirt plush toy thickness.
        let lip_thick = (height * 0.075).clamp(0.05, 0.22);
        let lip_col = [
            color_bot[0] * 0.78,
            color_bot[1] * 0.78,
            color_bot[2] * 0.80,
            color_bot[3],
        ];
        let mut lip_ring = Vec::with_capacity(segs + 1);
        for s in 0..=segs {
            let wrap = s % segs;
            let u = s as f32 / segs as f32;
            let local_a = (wrap as f32 / segs as f32) * TAU;
            let a = local_a + yaw_rad;
            let (sa, ca) = a.sin_cos();
            let wave = (f_count as f32 * local_a).cos();
            let rad = radius * (1.0 + flute_amp * wave) * 0.93;
            let y = base_y - droop * height * (0.45 + 0.55 * wave) - lip_thick;
            lip_ring.push(self.push_vertex(
                [cx + ca * rad, y, cz + sa * rad],
                [ca * 0.4, -0.9, sa * 0.4],
                [u, 0.96],
                Some(lip_col),
            ));
        }

        let stride = segs + 1;
        for s in 0..segs {
            self.indices.extend_from_slice(&[grid[s + 1], apex_idx, grid[s]]);
        }
        for r in 0..(bands - 1) {
            for s in 0..segs {
                let i00 = grid[r * stride + s];
                let i01 = grid[r * stride + s + 1];
                let i10 = grid[(r + 1) * stride + s];
                let i11 = grid[(r + 1) * stride + s + 1];
                self.push_quad_indices(i11, i01, i00, i10);
            }
        }
        let rim_row = (bands - 1) * stride;
        for s in 0..segs {
            self.push_quad_indices(lip_ring[s + 1], grid[rim_row + s + 1], grid[rim_row + s], lip_ring[s]);
        }
        self.recompute_smooth_normals_range(first_vert, first_idx, 0.24);
        self.normals[apex_idx as usize] = [0.0, 1.0, 0.0];
        self.enforce_cw_normal_compatibility(first_vert, first_idx);

        // Separate dark emerald-teal tucked underside skirt for rich tier overlap shadow.
        let under_vert = self.positions.len();
        let under_idx = self.indices.len();
        let tuck_col = [
            color_bot[0] * 0.58,
            color_bot[1] * 0.60,
            color_bot[2] * 0.64,
            color_bot[3],
        ];
        let mut under_outer = Vec::with_capacity(segs + 1);
        let mut under_inner = Vec::with_capacity(segs + 1);
        for s in 0..=segs {
            let wrap = s % segs;
            let u = s as f32 / segs as f32;
            let local_a = (wrap as f32 / segs as f32) * TAU;
            let a = local_a + yaw_rad;
            let (sa, ca) = a.sin_cos();
            let lp = self.positions[lip_ring[s] as usize];
            let r_tuck = radius * 0.28;
            let y_tuck = base_y + height * 0.14;
            under_outer.push(self.push_vertex(lp, [0.0, -1.0, 0.0], [u, 0.96], Some(lip_col)));
            under_inner.push(self.push_vertex(
                [cx + ca * r_tuck, y_tuck, cz + sa * r_tuck],
                [0.0, -1.0, 0.0],
                [u, 1.0],
                Some(tuck_col),
            ));
        }
        for s in 0..segs {
            self.push_quad_indices(under_inner[s + 1], under_outer[s + 1], under_outer[s], under_inner[s]);
        }
        self.recompute_smooth_normals_range(under_vert, under_idx, 0.0);
        self.enforce_cw_normal_compatibility(under_vert, under_idx);
    }

    /// Append a high-smoothness rounded bumpy/scalloped pillowy foliage cushion with canopy-centered
    /// spherical normals, warm-to-cool vertical gradient, and `COLOR.a` wind-sway mask.
    #[allow(clippy::too_many_arguments)]
    pub fn push_pillowy_lobe_colored(
        &mut self,
        center: [f32; 3],
        canopy_center: [f32; 3],
        radius_xz: f32,
        radius_y: f32,
        radial_segs: usize,
        rings: usize,
        bump_amp: f32,
        phase_rad: f32,
        normal_blend: f32,
        color_bot: [f32; 4],
        color_top: [f32; 4],
    ) {
        let segs = radial_segs.max(12);
        let bands = rings.max(6);
        let inv_r = radius_xz.max(1e-4).recip();
        let inv_y = radius_y.max(1e-4).recip();
        let first_vert = self.positions.len();
        let first_idx = self.indices.len();

        let mid_col = [
            (color_bot[0] + color_top[0]) * 0.50 + 0.02,
            (color_bot[1] + color_top[1]) * 0.50 + 0.03,
            (color_bot[2] + color_top[2]) * 0.50 - 0.01,
            (color_bot[3] + color_top[3]) * 0.50,
        ];

        let mut grid = Vec::with_capacity((bands + 1) * (segs + 1));
        for r in 0..=bands {
            let v = r as f32 / bands as f32;
            let phi = v * PI;
            let (sin_p, cos_p) = phi.sin_cos();
            let t_y = 0.5 * (cos_p + 1.0);
            let col = if t_y < 0.50 {
                lerp4(color_bot, mid_col, t_y / 0.50)
            } else {
                lerp4(mid_col, color_top, (t_y - 0.50) / 0.50)
            };
            for s in 0..=segs {
                let wrap = s % segs;
                let u = s as f32 / segs as f32;
                let theta = (wrap as f32 / segs as f32) * TAU;
                let (sin_t, cos_t) = theta.sin_cos();
                let bump = 1.0
                    + bump_amp
                        * (0.58 * (3.0 * theta + phase_rad).sin() * sin_p
                            + 0.42 * (5.0 * theta - 1.2 * phase_rad).cos() * sin_p * sin_p)
                        * (0.65 + 0.35 * (2.0 * phi).sin().abs());
                let pos = add3(
                    center,
                    [
                        radius_xz * bump * sin_p * cos_t,
                        radius_y * bump * cos_p,
                        radius_xz * bump * sin_p * sin_t,
                    ],
                );
                let local_n = if r == 0 {
                    [0.0, 1.0, 0.0]
                } else if r == bands {
                    [0.0, -1.0, 0.0]
                } else {
                    normalize3([sin_p * cos_t * inv_r, cos_p * inv_y, sin_p * sin_t * inv_r])
                };
                let to_canopy = sub3(pos, canopy_center);
                let canopy_n = normalize3([to_canopy[0], to_canopy[1] + 0.60 * t_y, to_canopy[2]]);
                let blend = normal_blend.clamp(0.0, 0.92) * (0.35 + 0.65 * t_y);
                let normal = if r == 0 || r == bands {
                    local_n
                } else {
                    normalize3(add3(mul3(local_n, 1.0 - blend), mul3(canopy_n, blend)))
                };
                grid.push(self.push_vertex(pos, normal, [u, v], Some(col)));
            }
        }

        let stride = segs + 1;
        for r in 0..bands {
            for s in 0..segs {
                let i00 = grid[r * stride + s];
                let i01 = grid[r * stride + s + 1];
                let i10 = grid[(r + 1) * stride + s];
                let i11 = grid[(r + 1) * stride + s + 1];
                if r == 0 {
                    self.indices.extend_from_slice(&[i00, i10, i11]);
                } else if r == bands - 1 {
                    self.indices.extend_from_slice(&[i10, i01, i00]);
                } else {
                    self.push_quad_indices(i11, i01, i00, i10);
                }
            }
        }
        self.enforce_cw_normal_compatibility(first_vert, first_idx);
    }

    /// Append a gently arching, soft-tapered stylized grass blade (rounded plush tip, CW front face).
    #[allow(clippy::too_many_arguments)]
    pub fn push_curved_grass_blade(
        &mut self,
        base_pos: [f32; 3],
        yaw_rad: f32,
        height: f32,
        base_half_width: f32,
        lean: f32,
        droop: f32,
        color_bot: [f32; 4],
        color_tip: [f32; 4],
    ) {
        let (sy, cy) = yaw_rad.sin_cos();
        let lean_dir = [cy, 0.0, sy];
        let side_dir = [-sy, 0.0, cy];
        let first_vert = self.positions.len();
        let first_idx = self.indices.len();

        let sample = |t: f32, width_mul: f32| -> ([f32; 3], [f32; 4], f32) {
            let reach = lean * t * t;
            let y = height * (t - droop * t * t * t);
            let center = [
                base_pos[0] + lean_dir[0] * reach,
                base_pos[1] + y,
                base_pos[2] + lean_dir[2] * reach,
            ];
            (center, lerp4(color_bot, color_tip, t), base_half_width * width_mul)
        };

        // Plush gentle taper keeping soft width up to 88% height before rounding at the tip.
        let stations: [(f32, f32); 4] = [(0.0, 1.0), (0.34, 0.92), (0.68, 0.72), (0.90, 0.40)];
        let mut pairs = [[0_i32; 2]; 4];
        for (idx, &(t, wmul)) in stations.iter().enumerate() {
            let (c, col, hw) = sample(t, wmul);
            let pl = sub3(c, mul3(side_dir, hw));
            let pr = add3(c, mul3(side_dir, hw));
            pairs[idx][0] = self.push_vertex(pl, [0.0, 1.0, 0.0], [0.0, t], Some(col));
            pairs[idx][1] = self.push_vertex(pr, [0.0, 1.0, 0.0], [1.0, t], Some(col));
        }
        let (tip_c, tip_col, _) = sample(1.0, 0.0);
        let tip_idx = self.push_vertex(tip_c, [0.0, 1.0, 0.0], [0.5, 1.0], Some(tip_col));

        for idx in 0..3 {
            self.push_quad_indices(
                pairs[idx][1],
                pairs[idx + 1][1],
                pairs[idx + 1][0],
                pairs[idx][0],
            );
        }
        self.indices
            .extend_from_slice(&[pairs[3][1], tip_idx, pairs[3][0]]);

        self.recompute_smooth_normals_range(first_vert, first_idx, 0.40);
        self.enforce_cw_normal_compatibility(first_vert, first_idx);
    }

    /// Append a cylinder, frustum, or cone centered at `pos`.
    pub fn push_cylinder(
        &mut self,
        pos: [f32; 3],
        radius_top: f32,
        radius_bot: f32,
        height: f32,
        segments: usize,
        rot_yxz: [f32; 3],
        cap_top: bool,
        cap_bot: bool,
    ) {
        self.push_cylinder_impl(
            pos,
            radius_top,
            radius_bot,
            height,
            segments,
            rot_yxz,
            cap_top,
            cap_bot,
            None,
            None,
            0.0,
        );
    }

    /// Append a vertex-colored cylinder/frustum/cone with vertical color/alpha gradient (`bot` -> `top`)
    /// and optional deterministic radial wobble for stylized organic foliage tiers.
    #[allow(clippy::too_many_arguments)]
    pub fn push_cylinder_colored(
        &mut self,
        pos: [f32; 3],
        radius_top: f32,
        radius_bot: f32,
        height: f32,
        segments: usize,
        rot_yxz: [f32; 3],
        cap_top: bool,
        cap_bot: bool,
        color_bot: [f32; 4],
        color_top: [f32; 4],
        radial_wobble: f32,
    ) {
        self.push_cylinder_impl(
            pos,
            radius_top,
            radius_bot,
            height,
            segments,
            rot_yxz,
            cap_top,
            cap_bot,
            Some(color_bot),
            Some(color_top),
            radial_wobble,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn push_cylinder_impl(
        &mut self,
        pos: [f32; 3],
        radius_top: f32,
        radius_bot: f32,
        height: f32,
        segments: usize,
        rot_yxz: [f32; 3],
        cap_top: bool,
        cap_bot: bool,
        color_bot: Option<[f32; 4]>,
        color_top: Option<[f32; 4]>,
        radial_wobble: f32,
    ) {
        let segs = segments.max(3);
        let hh = height * 0.5;
        let slope_y = (radius_bot - radius_top) / height.max(1e-4);
        let is_cone = radius_top <= 1e-4;

        let wob = |i: usize| -> f32 {
            if radial_wobble <= 0.0 {
                1.0
            } else {
                let phase = i as f32 * 2.399_963;
                1.0 + radial_wobble * phase.sin()
            }
        };

        // Side surface
        if is_cone {
            let apex = transform_point_yxz(pos, rot_yxz, [0.0, hh, 0.0]);
            for i in 0..segs {
                let a0 = (i as f32 / segs as f32) * TAU;
                let a1 = ((i + 1) as f32 / segs as f32) * TAU;
                let (s0, c0) = a0.sin_cos();
                let (s1, c1) = a1.sin_cos();
                let r0 = radius_bot * wob(i % segs);
                let r1 = radius_bot * wob((i + 1) % segs);
                let am = (a0 + a1) * 0.5;
                let (sm, cm) = am.sin_cos();
                let n0 = normalize3(rotate_yxz(rot_yxz, [c0, slope_y, s0]));
                let n1 = normalize3(rotate_yxz(rot_yxz, [c1, slope_y, s1]));
                let na = normalize3(rotate_yxz(rot_yxz, [cm, slope_y, sm]));
                let p0 = transform_point_yxz(pos, rot_yxz, [c0 * r0, -hh, s0 * r0]);
                let p1 = transform_point_yxz(pos, rot_yxz, [c1 * r1, -hh, s1 * r1]);
                let u0 = i as f32 / segs as f32;
                let u1 = (i + 1) as f32 / segs as f32;
                let ib1 = self.push_vertex(p1, n1, [u1, 1.0], color_bot);
                let ia = self.push_vertex(apex, na, [(u0 + u1) * 0.5, 0.0], color_top);
                let ib0 = self.push_vertex(p0, n0, [u0, 1.0], color_bot);
                // CW viewed from outside: p1 -> apex -> p0
                self.indices.extend_from_slice(&[ib1, ia, ib0]);
            }
        } else {
            let mut bot_idx = Vec::with_capacity(segs + 1);
            let mut top_idx = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let wrap = i % segs;
                let a = (wrap as f32 / segs as f32) * TAU;
                let (sa, ca) = a.sin_cos();
                let u = i as f32 / segs as f32;
                let w = wob(wrap);
                let wn = normalize3(rotate_yxz(rot_yxz, [ca, slope_y, sa]));
                let pb = transform_point_yxz(pos, rot_yxz, [ca * radius_bot * w, -hh, sa * radius_bot * w]);
                let pt = transform_point_yxz(pos, rot_yxz, [ca * radius_top * w, hh, sa * radius_top * w]);
                bot_idx.push(self.push_vertex(pb, wn, [u, 1.0], color_bot));
                top_idx.push(self.push_vertex(pt, wn, [u, 0.0], color_top));
            }
            for i in 0..segs {
                // CW viewed from outside: bot[i+1] -> top[i+1] -> top[i] -> bot[i]
                self.push_quad_indices(bot_idx[i + 1], top_idx[i + 1], top_idx[i], bot_idx[i]);
            }
        }

        // Top cap (+Y)
        if cap_top && !is_cone {
            let wn = normalize3(rotate_yxz(rot_yxz, [0.0, 1.0, 0.0]));
            let center = transform_point_yxz(pos, rot_yxz, [0.0, hh, 0.0]);
            let ci = self.push_vertex(center, wn, [0.5, 0.5], color_top);
            let mut ring = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let wrap = i % segs;
                let a = (wrap as f32 / segs as f32) * TAU;
                let (sa, ca) = a.sin_cos();
                let w = wob(wrap);
                let p = transform_point_yxz(pos, rot_yxz, [ca * radius_top * w, hh, sa * radius_top * w]);
                ring.push(self.push_vertex(p, wn, [0.5 + ca * 0.5, 0.5 + sa * 0.5], color_top));
            }
            for i in 0..segs {
                // CW viewed from +Y: center -> ring[i] -> ring[i+1]
                self.indices.extend_from_slice(&[ci, ring[i], ring[i + 1]]);
            }
        }

        // Bottom cap (-Y)
        if cap_bot && radius_bot > 1e-4 {
            let wn = normalize3(rotate_yxz(rot_yxz, [0.0, -1.0, 0.0]));
            let center = transform_point_yxz(pos, rot_yxz, [0.0, -hh, 0.0]);
            let ci = self.push_vertex(center, wn, [0.5, 0.5], color_bot);
            let mut ring = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let wrap = i % segs;
                let a = (wrap as f32 / segs as f32) * TAU;
                let (sa, ca) = a.sin_cos();
                let w = wob(wrap);
                let p = transform_point_yxz(pos, rot_yxz, [ca * radius_bot * w, -hh, sa * radius_bot * w]);
                ring.push(self.push_vertex(p, wn, [0.5 + ca * 0.5, 0.5 - sa * 0.5], color_bot));
            }
            for i in 0..segs {
                // CW viewed from -Y: center -> ring[i+1] -> ring[i]
                self.indices.extend_from_slice(&[ci, ring[i + 1], ring[i]]);
            }
        }
    }

    /// Append a low-poly UV sphere (or ellipsoid) with vertical color gradient (`bot` -> `top`).
    /// `rings` is the total number of latitude bands between poles (minimum `2`).
    #[allow(clippy::too_many_arguments)]
    pub fn push_sphere_colored(
        &mut self,
        pos: [f32; 3],
        radius: f32,
        height: f32,
        radial_segs: usize,
        rings: usize,
        color_bot: Option<[f32; 4]>,
        color_top: Option<[f32; 4]>,
    ) {
        let segs = radial_segs.max(4);
        let bands = rings.max(2);
        let hy = height * 0.5;
        let inv_y = if hy > 1e-4 { 1.0 / hy } else { 1.0 };
        let inv_r = if radius > 1e-4 { 1.0 / radius } else { 1.0 };

        let lerp_col = |t: f32| -> Option<[f32; 4]> {
            match (color_bot, color_top) {
                (Some(b), Some(tp)) => Some([
                    b[0] + (tp[0] - b[0]) * t,
                    b[1] + (tp[1] - b[1]) * t,
                    b[2] + (tp[2] - b[2]) * t,
                    b[3] + (tp[3] - b[3]) * t,
                ]),
                _ => None,
            }
        };

        let mut grid = Vec::with_capacity((bands + 1) * (segs + 1));
        for r in 0..=bands {
            let v = r as f32 / bands as f32;
            let phi = v * std::f32::consts::PI;
            let (sin_p, cos_p) = phi.sin_cos();
            let col = lerp_col(1.0 - v);
            for s in 0..=segs {
                let u = s as f32 / segs as f32;
                let theta = (s % segs) as f32 / segs as f32 * TAU;
                let (sin_t, cos_t) = theta.sin_cos();
                let lx = radius * sin_p * cos_t;
                let ly = hy * cos_p;
                let lz = radius * sin_p * sin_t;
                let n = if r == 0 {
                    [0.0, 1.0, 0.0]
                } else if r == bands {
                    [0.0, -1.0, 0.0]
                } else {
                    normalize3([sin_p * cos_t * inv_r, cos_p * inv_y, sin_p * sin_t * inv_r])
                };
                grid.push(self.push_vertex(add3(pos, [lx, ly, lz]), n, [u, v], col));
            }
        }

        let stride = segs + 1;
        for r in 0..bands {
            for s in 0..segs {
                let i00 = grid[r * stride + s];
                let i01 = grid[r * stride + s + 1];
                let i10 = grid[(r + 1) * stride + s];
                let i11 = grid[(r + 1) * stride + s + 1];
                if r == 0 {
                    // North cap: CW viewed from +Y
                    self.indices.extend_from_slice(&[i00, i10, i11]);
                } else if r == bands - 1 {
                    // South cap: CW viewed from -Y
                    self.indices.extend_from_slice(&[i10, i01, i00]);
                } else {
                    // Mid band: CW viewed from outside: bot-left -> top-left -> top-right -> bot-right
                    self.push_quad_indices(i11, i01, i00, i10);
                }
            }
        }
    }

    /// Append a low-poly upper UV hemisphere (or ellipsoid dome) spanning strictly
    /// `y in [base_pos[1], base_pos[1] + height]` with smooth outward analytical normals
    /// and vertical color gradient (`bot` -> `top`). `rings` is the number of latitude bands
    /// from equator to apex (minimum `2`).
    #[allow(clippy::too_many_arguments)]
    pub fn push_hemisphere_colored(
        &mut self,
        base_pos: [f32; 3],
        radius_xz: f32,
        height: f32,
        radial_segs: usize,
        rings: usize,
        color_bot: Option<[f32; 4]>,
        color_top: Option<[f32; 4]>,
    ) {
        let segs = radial_segs.max(4);
        let bands = rings.max(2);
        let inv_y = if height.abs() > 1e-4 { 1.0 / height } else { 1.0 };
        let inv_r = if radius_xz.abs() > 1e-4 { 1.0 / radius_xz } else { 1.0 };

        let lerp_col = |t: f32| -> Option<[f32; 4]> {
            match (color_bot, color_top) {
                (Some(b), Some(tp)) => Some([
                    b[0] + (tp[0] - b[0]) * t,
                    b[1] + (tp[1] - b[1]) * t,
                    b[2] + (tp[2] - b[2]) * t,
                    b[3] + (tp[3] - b[3]) * t,
                ]),
                _ => None,
            }
        };

        // r = 0 sits at the apex (phi = 0 -> y = base_pos[1] + height),
        // r = bands sits strictly on the equator (phi = FRAC_PI_2 -> y = base_pos[1]).
        let mut grid = Vec::with_capacity((bands + 1) * (segs + 1));
        for r in 0..=bands {
            let v = r as f32 / bands as f32;
            let phi = v * std::f32::consts::FRAC_PI_2;
            let (sin_p, cos_p) = phi.sin_cos();
            let col = lerp_col(1.0 - v);
            for s in 0..=segs {
                let u = s as f32 / segs as f32;
                let theta = (s % segs) as f32 / segs as f32 * TAU;
                let (sin_t, cos_t) = theta.sin_cos();
                let lx = radius_xz * sin_p * cos_t;
                let ly = height * cos_p;
                let lz = radius_xz * sin_p * sin_t;
                let n = if r == 0 {
                    [0.0, 1.0, 0.0]
                } else {
                    normalize3([sin_p * cos_t * inv_r, cos_p * inv_y, sin_p * sin_t * inv_r])
                };
                grid.push(self.push_vertex(add3(base_pos, [lx, ly, lz]), n, [u, v], col));
            }
        }

        let stride = segs + 1;
        for r in 0..bands {
            for s in 0..segs {
                let i00 = grid[r * stride + s];
                let i01 = grid[r * stride + s + 1];
                let i10 = grid[(r + 1) * stride + s];
                let i11 = grid[(r + 1) * stride + s + 1];
                if r == 0 {
                    // Apex cap: CW viewed from +Y
                    self.indices.extend_from_slice(&[i00, i10, i11]);
                } else {
                    // Mid/equator band: CW viewed from outside
                    self.push_quad_indices(i11, i01, i00, i10);
                }
            }
        }
    }

    /// Append a low-poly torus lying in the XZ plane around `pos`.
    pub fn push_torus(
        &mut self,
        pos: [f32; 3],
        major_radius: f32,
        minor_radius: f32,
        major_segs: usize,
        minor_segs: usize,
        color: Option<[f32; 4]>,
    ) {
        let maj = major_segs.max(6);
        let min = minor_segs.max(4);
        let mut grid = Vec::with_capacity((maj + 1) * (min + 1));

        for i in 0..=maj {
            let u = i as f32 / maj as f32;
            let theta = (i % maj) as f32 / maj as f32 * TAU;
            let (st, ct) = theta.sin_cos();
            for j in 0..=min {
                let v = j as f32 / min as f32;
                let psi = (j % min) as f32 / min as f32 * TAU;
                let (sp, cp) = psi.sin_cos();
                let rad = major_radius + minor_radius * cp;
                let lx = rad * ct;
                let ly = minor_radius * sp;
                let lz = rad * st;
                let n = normalize3([cp * ct, sp, cp * st]);
                grid.push(self.push_vertex(add3(pos, [lx, ly, lz]), n, [u, v], color));
            }
        }

        let stride = min + 1;
        for i in 0..maj {
            for j in 0..min {
                let i00 = grid[i * stride + j];
                let i01 = grid[(i + 1) * stride + j];
                let i10 = grid[i * stride + j + 1];
                let i11 = grid[(i + 1) * stride + j + 1];
                // CW viewed from outside
                self.push_quad_indices(i01, i11, i10, i00);
            }
        }
    }

    /// Append a gabled triangular prism (used for house gable ends and pitched roofs).
    pub fn push_prism_triangle(
        &mut self,
        p0: [f32; 3],
        p1: [f32; 3],
        p2: [f32; 3],
        outward_hint: [f32; 3],
        color: [f32; 4],
    ) {
        let raw_n = cross3(sub3(p2, p0), sub3(p1, p0));
        let (a, b, c, n) = if dot3(raw_n, outward_hint) >= 0.0 {
            (p0, p1, p2, normalize3(raw_n))
        } else {
            (p0, p2, p1, normalize3([-raw_n[0], -raw_n[1], -raw_n[2]]))
        };
        let i0 = self.push_vertex(a, n, [0.0, 1.0], Some(color));
        let i1 = self.push_vertex(b, n, [0.5, 0.0], Some(color));
        let i2 = self.push_vertex(c, n, [1.0, 1.0], Some(color));
        self.indices.extend_from_slice(&[i0, i1, i2]);
    }

    /// Compute Lengyel per-vertex tangent frames (`[tx, ty, tz, sign]` flattened as 4 floats per vertex)
    /// aligned with Godot's OpenGL tangent-space normal convention (`BINORMAL = cross(N, T) * sign` points along `-dP/dv`).
    pub fn compute_tangents(&self) -> Vec<f32> {
        let vcount = self.positions.len();
        let mut tan_u = vec![[0.0_f32; 3]; vcount];
        let mut tan_v = vec![[0.0_f32; 3]; vcount];

        for tri in self.indices.chunks_exact(3) {
            let i0 = tri[0] as usize;
            let i1 = tri[1] as usize;
            let i2 = tri[2] as usize;
            if i0 >= vcount || i1 >= vcount || i2 >= vcount {
                continue;
            }
            let p0 = self.positions[i0];
            let p1 = self.positions[i1];
            let p2 = self.positions[i2];
            let uv0 = self.uvs[i0];
            let uv1 = self.uvs[i1];
            let uv2 = self.uvs[i2];

            let e1 = sub3(p1, p0);
            let e2 = sub3(p2, p0);
            let du1 = uv1[0] - uv0[0];
            let dv1 = uv1[1] - uv0[1];
            let du2 = uv2[0] - uv0[0];
            let dv2 = uv2[1] - uv0[1];
            let det = du1 * dv2 - du2 * dv1;
            if det.abs() < 1e-8 {
                continue;
            }
            let r = det.recip();
            let tu = [
                (e1[0] * dv2 - e2[0] * dv1) * r,
                (e1[1] * dv2 - e2[1] * dv1) * r,
                (e1[2] * dv2 - e2[2] * dv1) * r,
            ];
            let tv = [
                (e2[0] * du1 - e1[0] * du2) * r,
                (e2[1] * du1 - e1[1] * du2) * r,
                (e2[2] * du1 - e1[2] * du2) * r,
            ];
            for idx in [i0, i1, i2] {
                tan_u[idx] = add3(tan_u[idx], tu);
                tan_v[idx] = add3(tan_v[idx], tv);
            }
        }

        let mut out = Vec::with_capacity(vcount * 4);
        for i in 0..vcount {
            let n = normalize3(self.normals[i]);
            let t_raw = tan_u[i];
            let ndt = dot3(n, t_raw);
            let ortho = [
                t_raw[0] - n[0] * ndt,
                t_raw[1] - n[1] * ndt,
                t_raw[2] - n[2] * ndt,
            ];
            let (t, w) = if dot3(ortho, ortho) > 1e-10 {
                let t = normalize3(ortho);
                // Align `cross(n, t) * w` with `-dP/dv` (up on image texture), matching Godot native primitives.
                let w = if dot3(cross3(n, t), tan_v[i]) > 0.0 {
                    -1.0_f32
                } else {
                    1.0_f32
                };
                (t, w)
            } else {
                // Deterministic orthogonal fallback for degenerate UVs.
                let up = if n[1].abs() < 0.95 {
                    [0.0, 1.0, 0.0]
                } else {
                    [1.0, 0.0, 0.0]
                };
                (normalize3(cross3(up, n)), 1.0_f32)
            };
            out.extend_from_slice(&[t[0], t[1], t[2], w]);
        }
        out
    }

    /// Convert this pure-Rust indexed buffer into a Godot `ArrayMesh` (with orthonormal vertex tangents).
    pub fn to_array_mesh(&self) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        if self.is_empty() {
            return mesh;
        }
        let verts: Vec<Vector3> = self
            .positions
            .iter()
            .map(|p| Vector3::new(p[0], p[1], p[2]))
            .collect();
        let norms: Vec<Vector3> = self
            .normals
            .iter()
            .map(|n| Vector3::new(n[0], n[1], n[2]))
            .collect();
        let uvs: Vec<Vector2> = self.uvs.iter().map(|u| Vector2::new(u[0], u[1])).collect();
        let tangents = self.compute_tangents();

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
        if self.colors.len() == self.positions.len() {
            let cols: Vec<Color> = self
                .colors
                .iter()
                .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
                .collect();
            arrays.set(
                ArrayType::COLOR.ord() as usize,
                &PackedColorArray::from(cols.as_slice()).to_variant(),
            );
        }
        arrays.set(
            ArrayType::INDEX.ord() as usize,
            &PackedInt32Array::from(self.indices.as_slice()).to_variant(),
        );
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        mesh
    }
}

/// Compute the combined AABB center across one or more mesh buffers (`[0.0; 3]` if all empty).
pub fn combined_aabb_center(buffers: &[&MeshBuffer]) -> [f32; 3] {
    let mut bounds: Option<([f32; 3], [f32; 3])> = None;
    for buf in buffers {
        let Some((bmin, bmax)) = buf.aabb() else {
            continue;
        };
        bounds = Some(match bounds {
            None => (bmin, bmax),
            Some((mut min, mut max)) => {
                for k in 0..3 {
                    min[k] = min[k].min(bmin[k]);
                    max[k] = max[k].max(bmax[k]);
                }
                (min, max)
            }
        });
    }
    match bounds {
        Some((min, max)) => [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ],
        None => [0.0; 3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_cw_winding(buf: &MeshBuffer) {
        assert!(!buf.indices.is_empty());
        assert_eq!(buf.indices.len() % 3, 0);
        for tri in buf.indices.chunks_exact(3) {
            let i0 = tri[0] as usize;
            let i1 = tri[1] as usize;
            let i2 = tri[2] as usize;
            assert!(i0 < buf.positions.len() && i1 < buf.positions.len() && i2 < buf.positions.len());
            let p0 = buf.positions[i0];
            let p1 = buf.positions[i1];
            let p2 = buf.positions[i2];
            let e1 = sub3(p1, p0);
            let e2 = sub3(p2, p0);
            let face = cross3(e1, e2);
            let avg_n = normalize3(add3(add3(buf.normals[i0], buf.normals[i1]), buf.normals[i2]));
            let d = dot3(face, avg_n);
            assert!(
                d < -1e-6,
                "Triangle {:?} is not Godot CW front-facing (dot={d}, face={face:?}, n={avg_n:?})",
                tri
            );
        }
    }

    #[test]
    fn box_buffer_has_exact_counts_and_cw_winding() {
        let mut buf = MeshBuffer::new();
        buf.push_box([1.0, 2.0, -3.0], [4.0, 2.0, 6.0], [0.2, 0.7, -0.3]);
        assert_eq!(buf.vertex_count(), 24);
        assert_eq!(buf.triangle_count(), 12);
        assert_cw_winding(&buf);

        let tangents = buf.compute_tangents();
        assert_eq!(tangents.len(), 24 * 4);
        for (i, t) in tangents.chunks_exact(4).enumerate() {
            let tv = [t[0], t[1], t[2]];
            let len = dot3(tv, tv).sqrt();
            assert!((len - 1.0).abs() < 1e-4, "tangent {i} not unit length: {len}");
            assert!(dot3(tv, buf.normals[i]).abs() < 1e-4, "tangent {i} not orthogonal to normal");
            assert!(t[3] == 1.0 || t[3] == -1.0);
        }
    }

    #[test]
    fn cylinder_and_cone_have_indexed_counts_and_cw_winding() {
        let mut cyl = MeshBuffer::new();
        cyl.push_cylinder([0.0; 3], 1.0, 1.5, 4.0, 12, [0.1, 0.4, 0.0], true, true);
        assert_eq!(cyl.triangle_count(), 48); // 24 side + 12 top + 12 bot
        assert_cw_winding(&cyl);

        let mut cone = MeshBuffer::new();
        cone.push_cylinder([0.0; 3], 0.0, 1.2, 3.0, 10, [0.0; 3], false, true);
        assert_eq!(cone.triangle_count(), 20); // 10 side + 10 bot
        assert_cw_winding(&cone);
    }

    #[test]
    fn sphere_and_torus_have_cw_winding_and_low_poly_budgets() {
        let mut sph = MeshBuffer::new();
        sph.push_sphere_colored([0.0; 3], 0.5, 1.0, 12, 6, None, None);
        assert_eq!(sph.triangle_count(), 120); // 12*(1 + 4*2 + 1)
        assert_cw_winding(&sph);

        let mut tor = MeshBuffer::new();
        tor.push_torus([0.0; 3], 0.38, 0.12, 12, 6, None);
        assert_eq!(tor.triangle_count(), 144);
        assert_cw_winding(&tor);
    }

    #[test]
    fn hemisphere_buffer_stays_above_base_with_cw_outward_normals() {
        let mut hemi = MeshBuffer::new();
        hemi.push_hemisphere_colored([0.0, 2.5, 0.0], 0.5, 1.0, 24, 10, None, None);
        // 24 * (1 apex tri + 9 quads * 2 tris) = 24 * 19 = 456 triangles.
        assert_eq!(hemi.triangle_count(), 456);
        let (min, max) = hemi.aabb().expect("non-empty hemisphere");
        assert!(min[1] >= 2.5 - 1e-6, "hemisphere bulged below base_pos[1]: {}", min[1]);
        assert!((min[1] - 2.5).abs() < 1e-5, "equator should sit at base_pos[1]: {}", min[1]);
        assert!((max[1] - 3.5).abs() < 1e-5, "apex should sit at base_pos[1]+height: {}", max[1]);
        assert!(hemi.positions.iter().flatten().all(|v| v.is_finite()));
        assert!(hemi.normals.iter().flatten().all(|v| v.is_finite()));
        assert_cw_winding(&hemi);
        // Verify zero degenerate triangles (all triangle areas strictly positive).
        for tri in hemi.indices.chunks_exact(3) {
            let p0 = hemi.positions[tri[0] as usize];
            let p1 = hemi.positions[tri[1] as usize];
            let p2 = hemi.positions[tri[2] as usize];
            let face = cross3(sub3(p1, p0), sub3(p2, p0));
            let area2 = dot3(face, face).sqrt();
            assert!(area2 > 1e-6, "degenerate hemisphere triangle {tri:?} (2*area={area2})");
        }
    }

    #[test]
    fn mesh_buffer_recenter_centers_aabb_at_origin() {
        let mut empty = MeshBuffer::new();
        assert_eq!(empty.recenter_to_origin(), [0.0; 3]);

        let mut buf = MeshBuffer::new();
        buf.push_box([100.0, 20.0, -50.0], [10.0, 4.0, 6.0], [0.0; 3]);
        buf.push_box([120.0, 26.0, -40.0], [6.0, 2.0, 4.0], [0.0; 3]);
        // Combined bounds: x=[95, 123] -> 109, y=[18, 27] -> 22.5, z=[-53, -38] -> -45.5.
        let center = buf.recenter_to_origin();
        assert!((center[0] - 109.0).abs() < 1e-5);
        assert!((center[1] - 22.5).abs() < 1e-5);
        assert!((center[2] - (-45.5)).abs() < 1e-5);

        let (min, max) = buf.aabb().expect("non-empty buffer has aabb");
        for k in 0..3 {
            assert!(((min[k] + max[k]) * 0.5).abs() < 1e-5);
        }
        assert_cw_winding(&buf);

        let mut merged = MeshBuffer::new();
        merged.append(&buf);
        let mut second = MeshBuffer::new();
        second.push_box([10.0, 0.0, 0.0], [2.0, 2.0, 2.0], [0.0; 3]);
        merged.append(&second);
        assert_eq!(merged.triangle_count(), 36);
        assert_cw_winding(&merged);
    }

    #[test]
    fn rotate_yxz_matches_godot_basis_conventions() {
        let fwd = rotate_yxz([0.0, std::f32::consts::FRAC_PI_2, 0.0], [0.0, 0.0, 1.0]);
        assert!((fwd[0] - 1.0).abs() < 1e-5);
        assert!(fwd[1].abs() < 1e-5);
        assert!(fwd[2].abs() < 1e-5);

        let up_ramp = rotate_yxz([-0.4, 0.0, 0.0], [0.0, 0.0, 1.0]);
        assert!(up_ramp[1] > 0.35);
    }

    #[test]
    fn toy_box_primitives_have_cw_winding_and_finite_normals() {
        let mut b_box = MeshBuffer::new();
        b_box.push_beveled_box_colored(
            [1.0, 2.0, -3.0],
            [4.0, 2.0, 1.2],
            0.18,
            [0.15, 0.6, -0.2],
            [0.95, 0.90, 0.80, 1.0],
        );
        assert_eq!(b_box.vertex_count(), 24);
        assert_eq!(b_box.triangle_count(), 44);
        assert_eq!(b_box.colors.len(), b_box.positions.len());
        assert_cw_winding(&b_box);
        assert!(b_box.normals.iter().flatten().all(|v| v.is_finite()));

        // Axis-aligned beveled box must preserve exact AABB dimensions.
        let mut aa = MeshBuffer::new();
        aa.push_beveled_box([0.0, 1.0, 0.0], [3.0, 2.0, 1.0], 0.16, [0.0; 3]);
        let (amin, amax) = aa.aabb().expect("beveled box aabb");
        assert!((amin[0] - (-1.5)).abs() < 1e-5 && (amax[0] - 1.5).abs() < 1e-5);
        assert!((amin[1] - 0.0).abs() < 1e-5 && (amax[1] - 2.0).abs() < 1e-5);
        assert!((amin[2] - (-0.5)).abs() < 1e-5 && (amax[2] - 0.5).abs() < 1e-5);
        assert_cw_winding(&aa);

        let mut trunk = MeshBuffer::new();
        trunk.push_flared_trunk_colored(
            [0.0, 0.0, 0.0],
            3.2,
            0.52,
            0.34,
            0.24,
            10,
            4,
            0.16,
            [0.30, 0.18, 0.10, 0.0],
            [0.50, 0.30, 0.17, 0.0],
            &[[1.2, 4.1, 0.3], [-1.1, 4.0, 0.4], [0.1, 4.2, -1.2]],
        );
        assert_cw_winding(&trunk);
        assert!(trunk.normals.iter().flatten().all(|v| v.is_finite()));

        let mut tier = MeshBuffer::new();
        tier.push_scalloped_bell_tier(
            [0.0, 2.4, 0.0],
            2.5,
            2.2,
            7,
            4,
            0.18,
            0.15,
            0.3,
            [0.14, 0.38, 0.22, 0.25],
            [0.34, 0.66, 0.30, 0.55],
        );
        assert_cw_winding(&tier);
        assert!(tier.normals.iter().flatten().all(|v| v.is_finite()));

        let mut lobe = MeshBuffer::new();
        lobe.push_pillowy_lobe_colored(
            [1.0, 5.0, 0.0],
            [0.0, 4.8, 0.0],
            1.6,
            1.4,
            14,
            7,
            0.06,
            1.2,
            0.62,
            [0.14, 0.36, 0.14, 0.40],
            [0.58, 0.80, 0.24, 0.96],
        );
        assert_cw_winding(&lobe);
        assert!(lobe.normals.iter().flatten().all(|v| v.is_finite()));

        let mut blade = MeshBuffer::new();
        blade.push_curved_grass_blade(
            [0.0, 0.0, 0.0],
            0.8,
            0.72,
            0.08,
            0.28,
            0.22,
            [0.20, 0.46, 0.14, 0.0],
            [0.54, 0.78, 0.22, 0.95],
        );
        assert_eq!(blade.triangle_count(), 7);
        assert_cw_winding(&blade);
        assert!(blade.normals.iter().flatten().all(|v| v.is_finite()));
    }
}
