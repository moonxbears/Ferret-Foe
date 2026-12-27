//! Unskinned head-attached modular facial meshes:
//! - `eyeball_sclera` (`UV.y = 0.0` at `+Y` top -> `1.0` at `-Y` bottom for upper-lid shadow)
//! - `iris_pupil_cap` (exact radial UV centered at `(0.5, 0.5)` with radius `0.5` at limbal rim)
//! - `upper_eyelid` (with crisp dark upper lash rim) & `lower_eyelid`
//! - flush dark-mask `eyebrow_l` / `eyebrow_r`
//! - subtle recessed `:3` `smile_seam` seated snugly along the muzzle-chin crevice
//! - 4 gracefully curved tapered whiskers per side with soft warm-gray tips.

use super::{
    CATCHLIGHT_WHITE, EYE_RADIUS_M, FUR_CROWN_BROWN, FUR_DARK_CHOC, IRIS_AMBER, IRIS_CHESTNUT,
    LASH_DARK, PUPIL_BLACK, SCLERA_WHITE, WHISKER_DARK, WHISKER_TIP_WARM_GRAY, add3, blend_col,
    cross3, dot3, lerp, mul3, normalize3, smoothstep, sub3,
};
use crate::world::mesh_batch::{MeshBuffer, rotate_yxz};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn push_unskinned_vertex(
    buf: &mut MeshBuffer,
    pos: [f32; 3],
    nrm: [f32; 3],
    uv: [f32; 2],
    col: [f32; 4],
) -> i32 {
    let idx = buf.positions.len() as i32;
    buf.positions.push(pos);
    buf.normals.push(normalize3(nrm));
    buf.uvs.push(uv);
    buf.colors.push(col);
    idx
}

fn push_unskinned_tri_oriented(buf: &mut MeshBuffer, a: i32, b: i32, c: i32, ref_n: [f32; 3]) {
    let p0 = buf.positions[a as usize];
    let p1 = buf.positions[b as usize];
    let p2 = buf.positions[c as usize];
    let cr = cross3(sub3(p1, p0), sub3(p2, p0));
    if dot3(cr, ref_n) > 0.0 {
        buf.indices.extend_from_slice(&[a, c, b]);
    } else {
        buf.indices.extend_from_slice(&[a, b, c]);
    }
}

fn push_unskinned_ellipsoid(
    buf: &mut MeshBuffer,
    center: [f32; 3],
    radii: [f32; 3],
    euler_yxz: [f32; 3],
    stacks: usize,
    slices: usize,
    color_fn: impl Fn([f32; 3], [f32; 3]) -> [f32; 4],
) {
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
            let vi = push_unskinned_vertex(buf, wp, wn, [u, v], color_fn(local, unit));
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
                push_unskinned_tri_oriented(buf, a, b, c, avg);
            }
            if st + 1 < stacks {
                push_unskinned_tri_oriented(buf, a, c, d, avg);
            }
        }
    }
}

/// High-res eyeball sclera sphere with `UV.y = 0.0` at `+Y` top and `1.0` at `-Y` bottom.
pub(crate) fn build_eyeball_sclera() -> MeshBuffer {
    let mut buf = MeshBuffer::new();
    push_unskinned_ellipsoid(
        &mut buf,
        [0.0, 0.0, 0.0],
        [EYE_RADIUS_M, EYE_RADIUS_M, EYE_RADIUS_M],
        [0.0, 0.0, 0.0],
        18,
        26,
        |_, u| blend_col(SCLERA_WHITE, [0.90, 0.89, 0.90, 1.0], smoothstep(0.35, -0.6, u[2]) * 0.42),
    );
    buf
}

/// Spherical iris/pupil cap hugging the cornea with exact radial UVs centered at `(0.5, 0.5)`
/// and radius `0.5` at the outer limbal rim (`length((UV - 0.5) * 2.0) ∈ [0.0..1.0]`).
/// Catchlight sparkles are painted softly into fallback vertex colors (zero floating geometry).
pub(crate) fn build_iris_pupil_cap() -> MeshBuffer {
    let mut buf = MeshBuffer::new();
    let cap_r = EYE_RADIUS_M + 0.0014;
    let max_theta = 0.72_f32;
    let rings = 14_usize;
    let slices = 32_usize;
    let z_anchor = EYE_RADIUS_M;

    let center_v = push_unskinned_vertex(
        &mut buf,
        [0.0, 0.0, cap_r - z_anchor],
        [0.0, 0.0, 1.0],
        [0.5, 0.5],
        PUPIL_BLACK,
    );

    let mut ring_ids: Vec<Vec<i32>> = Vec::with_capacity(rings);
    for ri in 1..=rings {
        let frac = ri as f32 / rings as f32;
        let th = frac * max_theta;
        let (sth, cth) = th.sin_cos();
        let r_uv = frac * 0.5;
        let mut row = Vec::with_capacity(slices + 1);
        for si in 0..=slices {
            let ang = (si as f32 / slices as f32) * TAU;
            let (sa, ca) = ang.sin_cos();
            let nx = sth * ca;
            let ny = sth * sa;
            let nz = cth;

            // Exact radial UV mapping (`UV.y < 0.5` = upper `+Y`, `length((UV-0.5)*2) = frac`).
            let uv = [0.5 + r_uv * ca, 0.5 - r_uv * sa];

            let mut col = if frac < 0.54 {
                PUPIL_BLACK
            } else if frac < 0.88 {
                let lower_glow = smoothstep(0.1, -0.85, sa) * smoothstep(0.54, 0.80, frac);
                blend_col(IRIS_CHESTNUT, IRIS_AMBER, lower_glow * 0.68)
            } else {
                blend_col(IRIS_CHESTNUT, PUPIL_BLACK, 0.66)
            };
            // Soft painted catchlight fallback for non-shader rendering.
            let c1 = (((uv[0] - 0.36) / 0.10).powi(2) + ((uv[1] - 0.34) / 0.09).powi(2)).sqrt();
            let c2 = (((uv[0] - 0.64) / 0.05).powi(2) + ((uv[1] - 0.66) / 0.05).powi(2)).sqrt();
            let sparkle = (1.0 - smoothstep(0.45, 0.95, c1)).max(1.0 - smoothstep(0.45, 0.95, c2));
            col = blend_col(col, CATCHLIGHT_WHITE, sparkle * 0.92);

            let pos = [nx * cap_r, ny * cap_r, nz * cap_r - z_anchor];
            row.push(push_unskinned_vertex(&mut buf, pos, [nx, ny, nz], uv, col));
        }
        ring_ids.push(row);
    }

    for si in 0..slices {
        push_unskinned_tri_oriented(
            &mut buf,
            center_v,
            ring_ids[0][si + 1],
            ring_ids[0][si],
            [0.0, 0.0, 1.0],
        );
    }
    for ri in 0..(rings - 1) {
        for si in 0..slices {
            let a = ring_ids[ri][si];
            let b = ring_ids[ri][si + 1];
            let c = ring_ids[ri + 1][si + 1];
            let d = ring_ids[ri + 1][si];
            let n = buf.normals[c as usize];
            push_unskinned_tri_oriented(&mut buf, a, b, c, n);
            push_unskinned_tri_oriented(&mut buf, a, c, d, n);
        }
    }
    buf
}

/// Cupped dark-mask upper/lower eyelid shell; upper lid includes a crisp dark upper lash rim.
pub(crate) fn build_eyelid_shell(is_upper: bool) -> MeshBuffer {
    let mut buf = MeshBuffer::new();
    let r_outer = EYE_RADIUS_M + 0.0044;
    let r_inner = EYE_RADIUS_M + 0.0019;
    let lat_steps = 10_usize;
    let lon_steps = 22_usize;

    let (lat_min, lat_max) = if is_upper {
        (0.0_f32, FRAC_PI_2 - 0.03)
    } else {
        (-FRAC_PI_2 + 0.03, 0.0_f32)
    };

    let mut outer_grid: Vec<Vec<i32>> = Vec::with_capacity(lat_steps + 1);
    for li in 0..=lat_steps {
        let vf = li as f32 / lat_steps as f32;
        let lat = lerp(lat_min, lat_max, vf);
        let (slat, clat) = lat.sin_cos();
        let mut row = Vec::with_capacity(lon_steps + 1);
        for ji in 0..=lon_steps {
            let uf = ji as f32 / lon_steps as f32;
            let lon = lerp(-FRAC_PI_2 * 1.15, FRAC_PI_2 * 1.15, uf);
            let (slon, clon) = lon.sin_cos();
            let n = [clat * slon, slat, clat * clon];
            let edge_t = if is_upper {
                smoothstep(0.22, 0.0, vf)
            } else {
                smoothstep(0.80, 1.0, vf)
            };
            // Subtle lash flare thickness along upper lid leading rim.
            let lash_thick = if is_upper {
                edge_t * (0.0010 + 0.0008 * smoothstep(0.45, 0.85, (uf - 0.5).abs() * 2.0))
            } else {
                0.0
            };
            let lid_col = if is_upper {
                blend_col([FUR_DARK_CHOC[0], FUR_DARK_CHOC[1], FUR_DARK_CHOC[2], 0.45], LASH_DARK, edge_t * 0.96)
            } else {
                blend_col([FUR_DARK_CHOC[0], FUR_DARK_CHOC[1], FUR_DARK_CHOC[2], 0.45], LASH_DARK, edge_t * 0.55)
            };
            let vi = push_unskinned_vertex(&mut buf, mul3(n, r_outer + lash_thick), n, [uf, vf], lid_col);
            row.push(vi);
        }
        outer_grid.push(row);
    }

    for li in 0..lat_steps {
        for ji in 0..lon_steps {
            let a = outer_grid[li][ji];
            let b = outer_grid[li][ji + 1];
            let c = outer_grid[li + 1][ji + 1];
            let d = outer_grid[li + 1][ji];
            let n = normalize3(add3(buf.normals[a as usize], buf.normals[c as usize]));
            push_unskinned_tri_oriented(&mut buf, a, b, c, n);
            push_unskinned_tri_oriented(&mut buf, a, c, d, n);
        }
    }

    let edge_row = if is_upper { &outer_grid[0] } else { &outer_grid[lat_steps] };
    let mut inner_edge = Vec::with_capacity(lon_steps + 1);
    let edge_lat = if is_upper { lat_min } else { lat_max };
    let (slat, clat) = edge_lat.sin_cos();
    let lip_n = if is_upper { [0.0, -1.0, 0.2] } else { [0.0, 1.0, 0.2] };
    for ji in 0..=lon_steps {
        let uf = ji as f32 / lon_steps as f32;
        let lon = lerp(-FRAC_PI_2 * 1.15, FRAC_PI_2 * 1.15, uf);
        let (slon, clon) = lon.sin_cos();
        let n = [clat * slon, slat, clat * clon];
        inner_edge.push(push_unskinned_vertex(
            &mut buf,
            mul3(n, r_inner),
            normalize3(lip_n),
            [uf, 0.0],
            LASH_DARK,
        ));
    }
    for ji in 0..lon_steps {
        let a = edge_row[ji];
        let b = edge_row[ji + 1];
        let c = inner_edge[ji + 1];
        let d = inner_edge[ji];
        push_unskinned_tri_oriented(&mut buf, a, b, c, lip_n);
        push_unskinned_tri_oriented(&mut buf, a, c, d, lip_n);
    }
    buf
}

/// Sleek flush dark-mask brow crease shown when furrowing (`Sneak` / `Bite`).
pub(crate) fn build_eyebrow(side: f32) -> MeshBuffer {
    let mut buf = MeshBuffer::new();
    let segs = 8_usize;
    let ring = 8_usize;
    let mut rings: Vec<Vec<i32>> = Vec::with_capacity(segs + 1);

    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let u = t * 2.0 - 1.0;
        let cx = side * u * 0.029;
        let cy = (1.0 - u * u) * 0.0055;
        let cz = -u * u * 0.011;
        let rad = 0.0055 * (1.0 - 0.62 * u * u);
        let mut row = Vec::with_capacity(ring + 1);
        for ri in 0..=ring {
            let ang = (ri as f32 / ring as f32) * TAU;
            let (sa, ca) = ang.sin_cos();
            let n = normalize3([0.0, sa, ca]);
            let p = [cx, cy + sa * rad * 0.85, cz + ca * rad * 0.62];
            let col = blend_col(FUR_DARK_CHOC, FUR_CROWN_BROWN, smoothstep(-0.2, 0.6, sa) * 0.5);
            row.push(push_unskinned_vertex(&mut buf, p, n, [ri as f32 / ring as f32, t], col));
        }
        rings.push(row);
    }

    for i in 0..segs {
        for ri in 0..ring {
            let a = rings[i][ri];
            let b = rings[i][ri + 1];
            let c = rings[i + 1][ri + 1];
            let d = rings[i + 1][ri];
            let n = normalize3(add3(buf.normals[a as usize], buf.normals[c as usize]));
            push_unskinned_tri_oriented(&mut buf, a, b, c, n);
            push_unskinned_tri_oriented(&mut buf, a, c, d, n);
        }
    }
    buf
}

/// Delicate `:3` smile seam hugging cleanly (`~1.5 mm` proud) on the closed cream whisker pads.
pub(crate) fn build_smile_seam() -> MeshBuffer {
    let mut buf = MeshBuffer::new();
    let pts: [[f32; 3]; 11] = [
        [-0.035, -0.041, 0.1810],
        [-0.028, -0.044, 0.1905],
        [-0.019, -0.046, 0.1978],
        [-0.011, -0.045, 0.1998],
        [-0.005, -0.042, 0.2005],
        [0.000, -0.039, 0.2015],
        [0.005, -0.042, 0.2005],
        [0.011, -0.045, 0.1998],
        [0.019, -0.046, 0.1978],
        [0.028, -0.044, 0.1905],
        [0.035, -0.041, 0.1810],
    ];
    push_curved_strand_tapered(&mut buf, &pts, 6, |t| {
        let edge_fade = 1.0 - (t * 2.0 - 1.0).abs().powf(1.5);
        let r = lerp(0.0008, 0.0019, edge_fade);
        (r, WHISKER_DARK)
    });

    // Subtle short philtrum cleft meeting the heart-nose bottom smoothly.
    let philtrum: [[f32; 3]; 3] = [
        [0.0, -0.027, 0.2018],
        [0.0, -0.033, 0.2014],
        [0.0, -0.039, 0.2010],
    ];
    push_curved_strand_tapered(&mut buf, &philtrum, 6, |t| {
        (lerp(0.0008, 0.0012, t), WHISKER_DARK)
    });
    buf
}

/// 4 gracefully curved tapered whiskers per side with warm dark-cocoa roots and soft warm-gray tips.
pub(crate) fn build_whisker_fan(side: f32) -> MeshBuffer {
    let mut buf = MeshBuffer::new();
    let strands: [(f32, f32, f32, f32, f32); 4] = [
        (0.009, 0.104, 0.019, -0.012, 0.012),
        (0.003, 0.128, 0.004, -0.018, 0.016),
        (-0.003, 0.120, -0.012, -0.024, 0.018),
        (-0.009, 0.098, -0.026, -0.028, 0.016),
    ];

    for (y_off, len, y_tip, z_sweep, droop) in strands {
        let mut pts = [[0.0_f32; 3]; 9];
        for (i, p) in pts.iter_mut().enumerate() {
            let t = i as f32 / 8.0;
            *p = [
                side * t * len,
                y_off + t * y_tip - t * t * droop,
                t * z_sweep - t * t * 0.016,
            ];
        }
        push_curved_strand_tapered(&mut buf, &pts, 5, |t| {
            let r = lerp(0.00155, 0.00028, t.powf(0.85));
            let col = blend_col(WHISKER_DARK, WHISKER_TIP_WARM_GRAY, smoothstep(0.28, 0.96, t));
            (r, col)
        });
    }
    buf
}

fn push_curved_strand_tapered(
    buf: &mut MeshBuffer,
    pts: &[[f32; 3]],
    radial_segs: usize,
    profile_fn: impl Fn(f32) -> (f32, [f32; 4]),
) {
    if pts.len() < 2 {
        return;
    }
    let mut rings: Vec<Vec<i32>> = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        let t = i as f32 / (pts.len() - 1) as f32;
        let (r, col) = profile_fn(t);
        let tang = normalize3(if i == 0 {
            sub3(pts[1], pts[0])
        } else if i + 1 == pts.len() {
            sub3(pts[i], pts[i - 1])
        } else {
            sub3(pts[i + 1], pts[i - 1])
        });
        let up_ref = if tang[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let u_ax = normalize3(cross3(up_ref, tang));
        let v_ax = normalize3(cross3(tang, u_ax));
        let mut row = Vec::with_capacity(radial_segs + 1);
        for ri in 0..=radial_segs {
            let ang = (ri as f32 / radial_segs as f32) * TAU;
            let (sa, ca) = ang.sin_cos();
            let n = normalize3(add3(mul3(u_ax, ca), mul3(v_ax, sa)));
            let p = add3(pts[i], mul3(n, r));
            row.push(push_unskinned_vertex(buf, p, n, [ri as f32 / radial_segs as f32, t], col));
        }
        rings.push(row);
    }
    for i in 0..(pts.len() - 1) {
        for ri in 0..radial_segs {
            let a = rings[i][ri];
            let b = rings[i][ri + 1];
            let c = rings[i + 1][ri + 1];
            let d = rings[i + 1][ri];
            let n = normalize3(add3(buf.normals[a as usize], buf.normals[c as usize]));
            push_unskinned_tri_oriented(buf, a, b, c, n);
            push_unskinned_tri_oriented(buf, a, c, d, n);
        }
    }
}
