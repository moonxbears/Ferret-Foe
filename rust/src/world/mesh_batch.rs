//! Pure-Rust indexed static mesh batcher and low-poly primitive buffer builder,
//! plus a thin Godot flush bridge emitting one `ArrayMesh` per `(material_slot, cast_shadow)`
//! bucket and consolidated collision shapes under a single `StaticBody3D`.
//!
//! Coordinate & winding invariant:
//! - Rotations follow Godot `Node3D` default `EulerOrder::YXZ` (`Ry * Rx * Rz`).
//! - Front faces use Godot clockwise (CW) winding viewed from outside:
//!   `dot((p1 - p0) x (p2 - p0), outward_normal) < 0`.

use godot::builtin::{
    PackedColorArray, PackedInt32Array, PackedVector2Array, PackedVector3Array, VarArray, Vector3,
};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, CylinderShape3D, Material, MeshInstance3D, Node3D,
    StaticBody3D,
};
use godot::prelude::*;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

/// Default radial segment count for prominent batched cylinders (columns, tanks, barrels).
pub const DEFAULT_CYL_SEGS: usize = 12;

/// Low-poly radial segment count for thin posts, poles, and small cylindrical fixtures.
pub const LOW_POLY_CYL_SEGS: usize = 8;

/// Grouping key for batched static geometry: material slot + shadow casting toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BatchKey {
    pub material_slot: usize,
    pub cast_shadow: bool,
}

/// Consolidated static collider primitive generated alongside batched meshes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColliderShape {
    Box { size: [f32; 3] },
    Cylinder { radius: f32, height: f32 },
}

/// Single positioned collider entry merged under one `StaticBody3D` per batch flush.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColliderEntry {
    pub pos: [f32; 3],
    pub rot_yxz: [f32; 3],
    pub shape: ColliderShape,
}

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

/// Output handles emitted by [`StaticMeshBatcher::flush_to_godot`].
pub struct FlushResult {
    pub meshes: Vec<Gd<MeshInstance3D>>,
    pub body: Option<Gd<StaticBody3D>>,
}

/// Pure-Rust accumulator collapsing static architectural primitives by `(material_slot, cast_shadow)`.
#[derive(Debug, Clone, Default)]
pub struct StaticMeshBatcher {
    buckets: BTreeMap<BatchKey, MeshBuffer>,
    colliders: Vec<ColliderEntry>,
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

    /// Convert this pure-Rust indexed buffer into a Godot `ArrayMesh`.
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
        let uvs: Vec<godot::builtin::Vector2> = self
            .uvs
            .iter()
            .map(|u| godot::builtin::Vector2::new(u[0], u[1]))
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

impl StaticMeshBatcher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.buckets.clear();
        self.colliders.clear();
    }

    #[inline]
    fn bucket_mut(&mut self, material_slot: usize, cast_shadow: bool) -> &mut MeshBuffer {
        self.buckets
            .entry(BatchKey {
                material_slot,
                cast_shadow,
            })
            .or_default()
    }

    /// Add a box to the batcher and optionally append a matching `BoxShape3D` collider.
    pub fn add_box(
        &mut self,
        pos: [f32; 3],
        size: [f32; 3],
        rot_yxz: [f32; 3],
        material_slot: usize,
        cast_shadow: bool,
        collide: bool,
    ) {
        self.bucket_mut(material_slot, cast_shadow)
            .push_box(pos, size, rot_yxz);
        if collide {
            self.colliders.push(ColliderEntry {
                pos,
                rot_yxz,
                shape: ColliderShape::Box { size },
            });
        }
    }

    /// Add a capped cylinder/frustum to the batcher and optionally append a `CylinderShape3D` collider.
    #[allow(clippy::too_many_arguments)]
    pub fn add_cylinder(
        &mut self,
        pos: [f32; 3],
        radius_top: f32,
        radius_bot: f32,
        height: f32,
        segments: usize,
        rot_yxz: [f32; 3],
        material_slot: usize,
        cast_shadow: bool,
        collide: bool,
    ) {
        self.bucket_mut(material_slot, cast_shadow).push_cylinder(
            pos,
            radius_top,
            radius_bot,
            height,
            segments,
            rot_yxz,
            true,
            true,
        );
        if collide {
            self.colliders.push(ColliderEntry {
                pos,
                rot_yxz,
                shape: ColliderShape::Cylinder {
                    radius: radius_top.max(radius_bot),
                    height,
                },
            });
        }
    }

    /// Add an inclined walkable ramp box spanning `bottom_pos` to `top_pos`.
    pub fn add_ramp(
        &mut self,
        bottom_pos: [f32; 3],
        top_pos: [f32; 3],
        width: f32,
        thickness: f32,
        material_slot: usize,
        cast_shadow: bool,
    ) {
        let diff = sub3(top_pos, bottom_pos);
        let horiz = (diff[0] * diff[0] + diff[2] * diff[2]).sqrt();
        let len = dot3(diff, diff).sqrt();
        let mid = [
            (bottom_pos[0] + top_pos[0]) * 0.5,
            (bottom_pos[1] + top_pos[1]) * 0.5,
            (bottom_pos[2] + top_pos[2]) * 0.5,
        ];
        let yaw = diff[0].atan2(diff[2]);
        let pitch = -(diff[1].atan2(horiz.max(0.01)));
        self.add_box(
            mid,
            [width, thickness, len],
            [pitch, yaw, 0.0],
            material_slot,
            cast_shadow,
            true,
        );
    }

    /// Append a custom collider without emitting additional visual geometry.
    pub fn add_collider(&mut self, entry: ColliderEntry) {
        self.colliders.push(entry);
    }

    pub fn buckets(&self) -> &BTreeMap<BatchKey, MeshBuffer> {
        &self.buckets
    }

    pub fn colliders(&self) -> &[ColliderEntry] {
        &self.colliders
    }

    pub fn bucket_count(&self) -> usize {
        self.buckets.len()
    }

    pub fn total_vertices(&self) -> usize {
        self.buckets.values().map(MeshBuffer::vertex_count).sum()
    }

    pub fn total_triangles(&self) -> usize {
        self.buckets.values().map(MeshBuffer::triangle_count).sum()
    }

    /// Emit one `MeshInstance3D` per non-empty `(material_slot, cast_shadow)` bucket and
    /// one consolidated `StaticBody3D` holding all accumulated `CollisionShape3D` entries.
    pub fn flush_to_godot<F>(
        &self,
        parent: &mut Gd<Node3D>,
        name_prefix: &str,
        mut resolve_material: F,
    ) -> FlushResult
    where
        F: FnMut(usize) -> Option<Gd<Material>>,
    {
        let mut meshes = Vec::with_capacity(self.buckets.len());
        for (key, buf) in &self.buckets {
            if buf.is_empty() {
                continue;
            }
            let Some(mat) = resolve_material(key.material_slot) else {
                godot_error!(
                    "StaticMeshBatcher '{name_prefix}': missing material for slot {}",
                    key.material_slot
                );
                continue;
            };
            let mesh = buf.to_array_mesh();
            let mut mi = MeshInstance3D::new_alloc();
            let sh_tag = if key.cast_shadow { "S" } else { "NS" };
            mi.set_name(&format!("{name_prefix}_M{}_{sh_tag}", key.material_slot));
            mi.set_mesh(&mesh);
            mi.set_material_override(&mat);
            if !key.cast_shadow {
                mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            }
            parent.add_child(&mi);
            meshes.push(mi);
        }

        let body = if self.colliders.is_empty() {
            None
        } else {
            let mut sb = StaticBody3D::new_alloc();
            sb.set_name(&format!("{name_prefix}_Col"));
            for entry in &self.colliders {
                let mut cs = CollisionShape3D::new_alloc();
                cs.set_position(Vector3::new(entry.pos[0], entry.pos[1], entry.pos[2]));
                cs.set_rotation(Vector3::new(
                    entry.rot_yxz[0],
                    entry.rot_yxz[1],
                    entry.rot_yxz[2],
                ));
                match entry.shape {
                    ColliderShape::Box { size } => {
                        let mut sh = BoxShape3D::new_gd();
                        sh.set_size(Vector3::new(size[0], size[1], size[2]));
                        cs.set_shape(&sh);
                    }
                    ColliderShape::Cylinder { radius, height } => {
                        let mut sh = CylinderShape3D::new_gd();
                        sh.set_radius(radius);
                        sh.set_height(height);
                        cs.set_shape(&sh);
                    }
                }
                sb.add_child(&cs);
            }
            parent.add_child(&sb);
            Some(sb)
        };

        FlushResult { meshes, body }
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
    fn batcher_groups_by_material_and_shadow_and_tracks_colliders() {
        let mut batcher = StaticMeshBatcher::new();
        batcher.add_box([0.0, 0.0, 0.0], [2.0, 1.0, 2.0], [0.0; 3], 0, true, true);
        batcher.add_box([4.0, 0.0, 0.0], [2.0, 1.0, 2.0], [0.0; 3], 0, true, true);
        batcher.add_box([0.0, 2.0, 0.0], [0.2, 2.0, 0.2], [0.0; 3], 0, false, false);
        batcher.add_cylinder([2.0, 1.0, 2.0], 0.5, 0.5, 3.0, 8, [0.0; 3], 1, true, true);
        batcher.add_ramp([0.0, 0.0, 0.0], [0.0, 2.0, 4.0], 2.0, 0.3, 1, true);

        assert_eq!(batcher.bucket_count(), 3); // (0, true), (0, false), (1, true)
        assert_eq!(batcher.colliders().len(), 4);
        assert_eq!(batcher.total_triangles(), 12 * 4 + 32);

        let b0 = &batcher.buckets()[&BatchKey {
            material_slot: 0,
            cast_shadow: true,
        }];
        assert_eq!(b0.triangle_count(), 24);
        assert_cw_winding(b0);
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
}
