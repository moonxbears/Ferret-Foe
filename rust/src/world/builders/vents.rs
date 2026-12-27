//! Canonical playable air-vent duct builder shared across Story landmarks (M5 `CityArtMuseum`,
//! M6 `CoastalLighthouse`, M7 `ObservationDome`).
//!
//! Pure-Rust spec validation, orthonormal tube framing, and junction wall-interval carving are
//! separated from the thin Godot node builder so crawl clearances and elbow openness are verified
//! directly under `cargo test`.

use crate::world::builders::{SpinnerSpec, VIS_RANGE_DETAIL_M, add_box_part, add_cached_mesh, mat_ref};
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{Area3D, CollisionShape3D, Node3D, SphereShape3D};
use godot::prelude::*;

/// Minimum clear interior width and height (meters) so the ferret can crawl and jetpack freely.
pub const VENT_MIN_INNER_CLEARANCE_M: f32 = 1.6;
/// Default structural wall thickness (meters) for hollow four-wall vent slabs.
pub const VENT_WALL_THICK_M: f32 = 0.18;
/// Minimum allowed duct segment centerline length (meters).
const VENT_MIN_SEGMENT_LEN_M: f32 = 0.25;
/// Minimum structural wall thickness (meters) accepted by validation.
const VENT_MIN_WALL_THICK_M: f32 = 0.08;
/// Epsilon separating collinear adjacent faces from genuine bore intersections (meters).
const JUNCTION_EPS_M: f32 = 1e-3;
/// Minimum carved wall piece length emitted along a segment axis (meters).
const MIN_WALL_PIECE_LEN_M: f32 = 0.05;
/// Thickness of fan hub cylinder along the fan axis (meters).
const FAN_HUB_THICK_M: f32 = 0.18;
/// Number of angled exhaust fan blades mounted per spinning hub.
const FAN_BLADE_COUNT: usize = 4;
/// Blade aerodynamic pitch angle around its radial axis (radians).
const FAN_BLADE_PITCH_RAD: f32 = 0.38;
/// Default grate perimeter frame member thickness (meters).
const GRATE_FRAME_BAR_M: f32 = 0.12;
/// Thickness of non-breakaway interior grate louver slats (meters).
const GRATE_SLAT_THICK_M: f32 = 0.06;

/// Pure-Rust descriptor for one hollow four-wall rectangular air-vent tube segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VentSegmentSpec {
    pub name: &'static str,
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub inner_width_m: f32,
    pub inner_height_m: f32,
    pub wall_thick_m: f32,
}

/// Pure-Rust descriptor for a spinning `PastelMint` exhaust fan mounted inside a vent passage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VentFanSpec {
    pub name: &'static str,
    pub pos: [f32; 3],
    pub axis: [f32; 3],
    pub radius_m: f32,
    pub spin_rad_s: f32,
    pub bounce_radius_m: f32,
}

/// Pure-Rust descriptor for a vent grate frame (`breakaway = true` leaves the interior unobstructed
/// so a story overlay gate such as `Ep3VaultGrate` can toggle the removable panel independently).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VentGrateSpec {
    pub name: &'static str,
    pub pos: [f32; 3],
    pub size: [f32; 3],
    pub yaw_rad: f32,
    pub breakaway: bool,
}

/// Complete declarative specification for one multi-segment playable air-vent duct.
#[derive(Debug, Clone, Copy)]
pub struct AirVentDuctSpec<'a> {
    pub root_name: &'static str,
    pub segments: &'a [VentSegmentSpec],
    pub fans: &'a [VentFanSpec],
    pub grates: &'a [VentGrateSpec],
}

/// Pure-Rust orthonormal frame (`right`, `up`, `fwd`) and length for a vent segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentFrame {
    pub origin: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub fwd: [f32; 3],
    pub length_m: f32,
}

/// Pure-Rust emitted wall box slab derived after carving elbow/T-junction bore intersections.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VentWallSlab {
    pub segment_index: usize,
    pub wall_label: &'static str,
    pub piece_index: usize,
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub fwd: [f32; 3],
}

#[inline]
fn all_finite(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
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
fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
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
fn len_sq3(a: [f32; 3]) -> f32 {
    dot3(a, a)
}

fn normalize3(a: [f32; 3]) -> Option<[f32; 3]> {
    let lsq = len_sq3(a);
    if !lsq.is_finite() || lsq <= 1e-8 {
        return None;
    }
    let inv = 1.0 / lsq.sqrt();
    Some(scale3(a, inv))
}

/// Build a right-handed orthonormal frame (`cross(right, up) == fwd`) for a vent segment.
pub fn compute_segment_frame(seg: &VentSegmentSpec) -> Result<SegmentFrame, String> {
    let delta = sub3(seg.end, seg.start);
    let length_m = len_sq3(delta).sqrt();
    if !length_m.is_finite() || length_m <= VENT_MIN_SEGMENT_LEN_M {
        return Err(format!(
            "Vent segment '{}' length {:.3} m must exceed {:.2} m",
            seg.name, length_m, VENT_MIN_SEGMENT_LEN_M
        ));
    }
    let fwd = scale3(delta, 1.0 / length_m);
    let right = if fwd[1].abs() > 0.99 {
        [1.0, 0.0, 0.0]
    } else {
        normalize3(cross3([0.0, 1.0, 0.0], fwd))
            .ok_or_else(|| format!("Vent segment '{}' failed to build lateral basis", seg.name))?
    };
    let up = normalize3(cross3(fwd, right))
        .ok_or_else(|| format!("Vent segment '{}' failed to build up basis", seg.name))?;
    Ok(SegmentFrame {
        origin: seg.start,
        right,
        up,
        fwd,
        length_m,
    })
}

/// Validate an entire [`AirVentDuctSpec`] before constructing any Godot nodes.
pub fn validate_vent_duct_spec(spec: &AirVentDuctSpec<'_>) -> Result<(), String> {
    if spec.root_name.is_empty() {
        return Err("AirVentDuctSpec root_name must not be empty".to_string());
    }
    if spec.segments.is_empty() {
        return Err(format!(
            "AirVentDuctSpec '{}' must define at least one segment",
            spec.root_name
        ));
    }
    for seg in spec.segments {
        if !all_finite(seg.start) || !all_finite(seg.end) {
            return Err(format!(
                "Vent segment '{}' contains non-finite coordinates",
                seg.name
            ));
        }
        if !seg.inner_width_m.is_finite() || seg.inner_width_m < VENT_MIN_INNER_CLEARANCE_M {
            return Err(format!(
                "Vent segment '{}' inner_width_m {:.3} m is below minimum {:.2} m",
                seg.name, seg.inner_width_m, VENT_MIN_INNER_CLEARANCE_M
            ));
        }
        if !seg.inner_height_m.is_finite() || seg.inner_height_m < VENT_MIN_INNER_CLEARANCE_M {
            return Err(format!(
                "Vent segment '{}' inner_height_m {:.3} m is below minimum {:.2} m",
                seg.name, seg.inner_height_m, VENT_MIN_INNER_CLEARANCE_M
            ));
        }
        if !seg.wall_thick_m.is_finite() || seg.wall_thick_m < VENT_MIN_WALL_THICK_M {
            return Err(format!(
                "Vent segment '{}' wall_thick_m {:.3} m is below minimum {:.2} m",
                seg.name, seg.wall_thick_m, VENT_MIN_WALL_THICK_M
            ));
        }
        let _ = compute_segment_frame(seg)?;
    }
    for fan in spec.fans {
        if !all_finite(fan.pos)
            || !all_finite(fan.axis)
            || !fan.radius_m.is_finite()
            || !fan.spin_rad_s.is_finite()
            || !fan.bounce_radius_m.is_finite()
        {
            return Err(format!(
                "Vent fan '{}' contains non-finite parameters",
                fan.name
            ));
        }
        if len_sq3(fan.axis) <= 1e-6 {
            return Err(format!("Vent fan '{}' axis must be non-zero", fan.name));
        }
        if fan.radius_m <= 0.0 {
            return Err(format!(
                "Vent fan '{}' radius_m {:.3} m must be positive",
                fan.name, fan.radius_m
            ));
        }
        if fan.bounce_radius_m < 0.0 {
            return Err(format!(
                "Vent fan '{}' bounce_radius_m {:.3} m must be non-negative",
                fan.name, fan.bounce_radius_m
            ));
        }
    }
    for grate in spec.grates {
        if !all_finite(grate.pos) || !all_finite(grate.size) || !grate.yaw_rad.is_finite() {
            return Err(format!(
                "Vent grate '{}' contains non-finite parameters",
                grate.name
            ));
        }
        if grate.size[0] <= 0.0 || grate.size[1] <= 0.0 || grate.size[2] <= 0.0 {
            return Err(format!(
                "Vent grate '{}' dimensions must all be positive",
                grate.name
            ));
        }
    }
    Ok(())
}

/// Test whether `point` falls strictly inside `seg`'s clear inner bore (excluding boundary walls).
pub fn point_inside_segment_bore(
    point: [f32; 3],
    frame: &SegmentFrame,
    seg: &VentSegmentSpec,
    margin_m: f32,
) -> bool {
    let rel = sub3(point, frame.origin);
    let lx = dot3(rel, frame.right).abs();
    let ly = dot3(rel, frame.up).abs();
    let lz = dot3(rel, frame.fwd);
    let hw = seg.inner_width_m * 0.5 - margin_m;
    let hh = seg.inner_height_m * 0.5 - margin_m;
    lx < hw && ly < hh && lz > margin_m && lz < frame.length_m - margin_m
}

/// Clip ray `p(t) = ray_origin + ray_dir * t` (`t ∈ [0, ray_len]`) against `seg`'s inner bore OBB.
fn clip_ray_to_segment_bore(
    ray_origin: [f32; 3],
    ray_dir: [f32; 3],
    ray_len: f32,
    frame: &SegmentFrame,
    seg: &VentSegmentSpec,
) -> Option<(f32, f32)> {
    let rel = sub3(ray_origin, frame.origin);
    let hw = seg.inner_width_m * 0.5 - JUNCTION_EPS_M;
    let hh = seg.inner_height_m * 0.5 - JUNCTION_EPS_M;
    let axes = [
        (frame.right, -hw, hw),
        (frame.up, -hh, hh),
        (frame.fwd, JUNCTION_EPS_M, frame.length_m - JUNCTION_EPS_M),
    ];

    let mut t_min = 0.0_f32;
    let mut t_max = ray_len;
    for (axis, lo, hi) in axes {
        let o = dot3(rel, axis);
        let d = dot3(ray_dir, axis);
        if d.abs() <= 1e-6 {
            if o <= lo || o >= hi {
                return None;
            }
            continue;
        }
        let inv = 1.0 / d;
        let mut a = (lo - o) * inv;
        let mut b = (hi - o) * inv;
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        t_min = t_min.max(a);
        t_max = t_max.min(b);
        if t_min >= t_max {
            return None;
        }
    }
    Some((t_min, t_max))
}

/// Subtract `cut` from each active interval in `intervals`, returning remaining non-empty spans.
fn subtract_interval(intervals: &mut Vec<(f32, f32)>, cut: (f32, f32)) {
    let mut next = Vec::with_capacity(intervals.len() + 1);
    for (a, b) in intervals.drain(..) {
        if cut.1 <= a || cut.0 >= b {
            next.push((a, b));
            continue;
        }
        if cut.0 - a >= MIN_WALL_PIECE_LEN_M {
            next.push((a, cut.0));
        }
        if b - cut.1 >= MIN_WALL_PIECE_LEN_M {
            next.push((cut.1, b));
        }
    }
    *intervals = next;
}

/// Compute all carved four-wall slabs for `segments`, trimming any wall section that intrudes
/// into another segment's inner bore so 90-degree and sloped elbows remain completely open.
pub fn compute_segment_wall_slabs(segments: &[VentSegmentSpec]) -> Result<Vec<VentWallSlab>, String> {
    let mut frames = Vec::with_capacity(segments.len());
    for seg in segments {
        frames.push(compute_segment_frame(seg)?);
    }

    let mut slabs = Vec::with_capacity(segments.len() * 4);
    for (i, seg) in segments.iter().enumerate() {
        let fr = &frames[i];
        let hw = seg.inner_width_m * 0.5;
        let hh = seg.inner_height_m * 0.5;
        let wt = seg.wall_thick_m;
        let wall_defs = [
            ("Floor", [0.0, -(hh + wt * 0.5)], seg.inner_width_m + wt * 2.0, wt),
            ("Ceiling", [0.0, hh + wt * 0.5], seg.inner_width_m + wt * 2.0, wt),
            ("LeftWall", [-(hw + wt * 0.5), 0.0], wt, seg.inner_height_m),
            ("RightWall", [hw + wt * 0.5, 0.0], wt, seg.inner_height_m),
        ];

        for (label, offset_xy, size_x, size_y) in wall_defs {
            let ray_origin = add3(
                fr.origin,
                add3(scale3(fr.right, offset_xy[0]), scale3(fr.up, offset_xy[1])),
            );
            let mut spans = vec![(0.0_f32, fr.length_m)];
            for (j, other) in segments.iter().enumerate() {
                if i == j {
                    continue;
                }
                if let Some(cut) =
                    clip_ray_to_segment_bore(ray_origin, fr.fwd, fr.length_m, &frames[j], other)
                {
                    subtract_interval(&mut spans, cut);
                }
            }

            for (piece_index, (t0, t1)) in spans.into_iter().enumerate() {
                let piece_len = t1 - t0;
                if piece_len < MIN_WALL_PIECE_LEN_M {
                    continue;
                }
                let center = add3(ray_origin, scale3(fr.fwd, 0.5 * (t0 + t1)));
                slabs.push(VentWallSlab {
                    segment_index: i,
                    wall_label: label,
                    piece_index,
                    center,
                    size: [size_x, size_y, piece_len],
                    right: fr.right,
                    up: fr.up,
                    fwd: fr.fwd,
                });
            }
        }
    }
    Ok(slabs)
}

fn basis_from_frame(right: [f32; 3], up: [f32; 3], fwd: [f32; 3]) -> Basis {
    Basis::from_cols(
        Vector3::new(right[0], right[1], right[2]),
        Vector3::new(up[0], up[1], up[2]),
        Vector3::new(fwd[0], fwd[1], fwd[2]),
    )
}

fn add_vent_fan_node(
    root: &mut Gd<Node3D>,
    fan: &VentFanSpec,
    mint_mat: &Gd<godot::classes::Material>,
    mesh_cache: &MeshCache,
    vis_range_m: f32,
) -> Result<SpinnerSpec, String> {
    let axis_arr = normalize3(fan.axis)
        .ok_or_else(|| format!("Vent fan '{}' axis must be non-zero", fan.name))?;
    let u = if axis_arr[1].abs() > 0.99 {
        [1.0, 0.0, 0.0]
    } else {
        normalize3(cross3([0.0, 1.0, 0.0], axis_arr))
            .ok_or_else(|| format!("Vent fan '{}' failed to build radial basis", fan.name))?
    };
    let v = normalize3(cross3(axis_arr, u))
        .ok_or_else(|| format!("Vent fan '{}' failed to build tangent basis", fan.name))?;

    let mut hub = Node3D::new_alloc();
    hub.set_name(fan.name);
    hub.set_position(Vector3::new(fan.pos[0], fan.pos[1], fan.pos[2]));

    let axis_basis = basis_from_frame(u, axis_arr, v);
    let hub_rot = axis_basis.get_euler();
    let hub_radius = fan.radius_m * 0.24;
    add_cached_mesh(
        &mut hub,
        "HubCore",
        &mesh_cache.cyl_12,
        Vector3::ZERO,
        Vector3::new(hub_radius * 2.0, FAN_HUB_THICK_M, hub_radius * 2.0),
        hub_rot,
        mint_mat,
        false,
        vis_range_m,
    );

    let blade_len = fan.radius_m * 0.86;
    let blade_w = fan.radius_m * 0.22;
    for i in 0..FAN_BLADE_COUNT {
        let ang = (i as f32 / FAN_BLADE_COUNT as f32) * std::f32::consts::TAU;
        let radial = add3(scale3(u, ang.cos()), scale3(v, ang.sin()));
        let tangent = add3(scale3(u, -ang.sin()), scale3(v, ang.cos()));
        let base_basis = basis_from_frame(radial, axis_arr, tangent);
        let pitch_basis = Basis::from_axis_angle(
            Vector3::new(radial[0], radial[1], radial[2]),
            FAN_BLADE_PITCH_RAD,
        );
        let blade_pos = scale3(radial, fan.radius_m * 0.50);
        add_cached_mesh(
            &mut hub,
            &format!("Blade_{:02}", i + 1),
            &mesh_cache.box_unit,
            Vector3::new(blade_pos[0], blade_pos[1], blade_pos[2]),
            Vector3::new(blade_len, 0.045, blade_w),
            (pitch_basis * base_basis).get_euler(),
            mint_mat,
            false,
            vis_range_m,
        );
    }
    root.add_child(&hub);

    if fan.bounce_radius_m > 0.0 {
        let mut area = Area3D::new_alloc();
        area.set_name(&format!("VentFanBounce_{}", fan.name));
        area.set_position(Vector3::new(fan.pos[0], fan.pos[1], fan.pos[2]));
        area.set_monitoring(true);
        area.set_monitorable(false);
        let mut shape = SphereShape3D::new_gd();
        shape.set_radius(fan.bounce_radius_m);
        let mut cs = CollisionShape3D::new_alloc();
        cs.set_name("Collision");
        cs.set_shape(&shape);
        area.add_child(&cs);
        root.add_child(&area);
    }

    Ok(SpinnerSpec {
        node_name: fan.name,
        axis: Vector3::new(axis_arr[0], axis_arr[1], axis_arr[2]),
        speed: fan.spin_rad_s,
    })
}

fn add_vent_grate_node(
    root: &mut Gd<Node3D>,
    grate: &VentGrateSpec,
    vent_mat: &Gd<godot::classes::Material>,
    mesh_cache: &MeshCache,
    vis_range_m: f32,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(grate.name);
    node.set_position(Vector3::new(grate.pos[0], grate.pos[1], grate.pos[2]));
    node.set_rotation(Vector3::new(0.0, grate.yaw_rad, 0.0));

    let w = grate.size[0];
    let h = grate.size[1];
    let d = grate.size[2];
    let bar = GRATE_FRAME_BAR_M.min(w * 0.2).min(h * 0.2);

    // Outer perimeter frame rails stay mounted statically with shadow casting off.
    for (name, pos, scale) in [
        ("TopRail", Vector3::new(0.0, (h - bar) * 0.5, 0.0), Vector3::new(w + bar, bar, d)),
        ("BottomRail", Vector3::new(0.0, -(h - bar) * 0.5, 0.0), Vector3::new(w + bar, bar, d)),
        ("LeftRail", Vector3::new(-(w + bar) * 0.5, 0.0, 0.0), Vector3::new(bar, h, d)),
        ("RightRail", Vector3::new((w + bar) * 0.5, 0.0, 0.0), Vector3::new(bar, h, d)),
    ] {
        let mut mi = add_cached_mesh(
            &mut node,
            name,
            &mesh_cache.box_unit,
            pos,
            scale,
            Vector3::ZERO,
            vent_mat,
            false,
            vis_range_m,
        );
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }

    if !grate.breakaway {
        let slat_count = ((h / 0.36).floor() as usize).clamp(2, 6);
        for i in 0..slat_count {
            let t = (i + 1) as f32 / (slat_count + 1) as f32;
            let sy = (t - 0.5) * (h - bar * 2.0);
            add_cached_mesh(
                &mut node,
                &format!("Slat_{:02}", i + 1),
                &mesh_cache.box_unit,
                Vector3::new(0.0, sy, 0.0),
                Vector3::new(w - bar * 0.2, GRATE_SLAT_THICK_M, d * 0.45),
                Vector3::ZERO,
                vent_mat,
                false,
                vis_range_m,
            );
        }
    }

    root.add_child(&node);
}

/// Build a validated hollow playable air-vent duct (`MaterialKey::VentMetal` tubes, `PastelMint`
/// spinning fans + soft bounce `Area3D` triggers, and `VentMetal` grate frames) under `parent`.
pub fn add_air_vent_duct(
    parent: &mut Gd<Node3D>,
    spec: &AirVentDuctSpec<'_>,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    vis_range_m: f32,
) -> Result<Vec<SpinnerSpec>, String> {
    validate_vent_duct_spec(spec)?;
    let slabs = compute_segment_wall_slabs(spec.segments)?;

    let mut duct_root = Node3D::new_alloc();
    duct_root.set_name(spec.root_name);

    let vent_mat = mat_ref(mats, MaterialKey::VentMetal);
    let mint_mat = mat_ref(mats, MaterialKey::PastelMint);
    let wall_vis = vis_range_m.max(VIS_RANGE_DETAIL_M);

    for slab in &slabs {
        let seg_name = spec.segments[slab.segment_index].name;
        let rot = basis_from_frame(slab.right, slab.up, slab.fwd).get_euler();
        let part_name = if slab.piece_index == 0 {
            format!("{seg_name}_{}", slab.wall_label)
        } else {
            format!("{seg_name}_{}_{}", slab.wall_label, slab.piece_index + 1)
        };
        add_box_part(
            &mut duct_root,
            &part_name,
            Vector3::new(slab.center[0], slab.center[1], slab.center[2]),
            Vector3::new(slab.size[0], slab.size[1], slab.size[2]),
            rot,
            &vent_mat,
            true,
            true,
            wall_vis,
        );
    }

    let mut spinners = Vec::with_capacity(spec.fans.len());
    for fan in spec.fans {
        match add_vent_fan_node(&mut duct_root, fan, &mint_mat, mesh_cache, vis_range_m) {
            Ok(sp) => spinners.push(sp),
            Err(err) => {
                duct_root.free();
                return Err(err);
            }
        }
    }

    for grate in spec.grates {
        add_vent_grate_node(&mut duct_root, grate, &vent_mat, mesh_cache, vis_range_m);
    }

    parent.add_child(&duct_root);
    Ok(spinners)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::builders::urban::city_art_museum_vent_spec;

    #[test]
    fn min_inner_clearance_meets_crawl_invariant() {
        assert!(VENT_MIN_INNER_CLEARANCE_M >= 1.6);
        assert!(VENT_WALL_THICK_M >= VENT_MIN_WALL_THICK_M);
    }

    #[test]
    fn city_art_museum_duct_spec_is_valid_and_junctions_are_unblocked() {
        let spec = city_art_museum_vent_spec();
        validate_vent_duct_spec(&spec).expect("CityArtMuseum vent spec must validate");
        assert!(spec.segments.len() >= 2);
        for seg in spec.segments {
            assert!(seg.inner_width_m >= 1.8);
            assert!(seg.inner_height_m >= 1.8);
        }

        let slabs = compute_segment_wall_slabs(spec.segments).expect("slab carving succeeds");
        let frames: Vec<SegmentFrame> = spec
            .segments
            .iter()
            .map(|s| compute_segment_frame(s).expect("frame"))
            .collect();

        // Confirm zero wall slab centers intrude inside any other segment's inner crawl bore.
        for slab in &slabs {
            for (j, other_seg) in spec.segments.iter().enumerate() {
                if j == slab.segment_index {
                    continue;
                }
                assert!(
                    !point_inside_segment_bore(slab.center, &frames[j], other_seg, 0.05),
                    "Slab {}_{} center {:?} blocks segment '{}'",
                    spec.segments[slab.segment_index].name,
                    slab.wall_label,
                    slab.center,
                    other_seg.name
                );
            }
        }
    }

    #[test]
    fn validate_rejects_undersized_clearance_zero_length_and_zero_fan_axis() {
        let narrow = [VentSegmentSpec {
            name: "Narrow",
            start: [0.0, 1.5, 0.0],
            end: [3.0, 1.5, 0.0],
            inner_width_m: 1.4,
            inner_height_m: 2.0,
            wall_thick_m: VENT_WALL_THICK_M,
        }];
        assert!(validate_vent_duct_spec(&AirVentDuctSpec {
            root_name: "Test",
            segments: &narrow,
            fans: &[],
            grates: &[],
        })
        .is_err());

        let short_h = [VentSegmentSpec {
            name: "Low",
            start: [0.0, 1.5, 0.0],
            end: [3.0, 1.5, 0.0],
            inner_width_m: 2.0,
            inner_height_m: 1.5,
            wall_thick_m: VENT_WALL_THICK_M,
        }];
        assert!(validate_vent_duct_spec(&AirVentDuctSpec {
            root_name: "Test",
            segments: &short_h,
            fans: &[],
            grates: &[],
        })
        .is_err());

        let zero_len = [VentSegmentSpec {
            name: "Zero",
            start: [1.0, 1.0, 1.0],
            end: [1.0, 1.0, 1.0],
            inner_width_m: 2.0,
            inner_height_m: 2.0,
            wall_thick_m: VENT_WALL_THICK_M,
        }];
        assert!(validate_vent_duct_spec(&AirVentDuctSpec {
            root_name: "Test",
            segments: &zero_len,
            fans: &[],
            grates: &[],
        })
        .is_err());

        let ok_seg = [VentSegmentSpec {
            name: "Ok",
            start: [0.0, 1.5, 0.0],
            end: [3.0, 1.5, 0.0],
            inner_width_m: 2.0,
            inner_height_m: 2.0,
            wall_thick_m: VENT_WALL_THICK_M,
        }];
        let bad_fan = [VentFanSpec {
            name: "BadFan",
            pos: [1.5, 1.5, 0.0],
            axis: [0.0, 0.0, 0.0],
            radius_m: 0.8,
            spin_rad_s: 3.0,
            bounce_radius_m: 0.9,
        }];
        assert!(validate_vent_duct_spec(&AirVentDuctSpec {
            root_name: "Test",
            segments: &ok_seg,
            fans: &bad_fan,
            grates: &[],
        })
        .is_err());
    }
}
