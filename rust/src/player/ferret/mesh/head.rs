//! High-resolution sculpted head (`48×60`), organic noise-broken bandit mask & crown,
//! deeply recessed eye sockets with orbital cushions, sleek mustelid muzzle with plump `:3`
//! whisker pads, layered cheek & crown tufts, heart/T-shaped pink nose with 3D nostril dimples,
//! flush-closing lower jaw with fangs & tongue, and deep 3D cupped ears with rim wisps.

use super::{
    EAR_INNER_DEEP, EAR_INNER_PINK, EYE_LOCAL_POS_M, EYE_OUTWARD_YAW_RAD,
    FUR_ALPHA_CROWN_PLUSH, FUR_ALPHA_INNER_EAR, FUR_ALPHA_INNER_EAR_DEEP, FUR_ALPHA_MUZZLE_SLEEK,
    FUR_ALPHA_RUFF_FLUFF, FUR_CREAM, FUR_CREAM_BRIGHT, FUR_CROWN_BROWN, FUR_DARK_CHOC,
    FUR_WARM_SABLE, MOUTH_INNER, NOSE_NOSTRIL, NOSE_PINK, SkinnedMeshBuffer, TONGUE_DEEP,
    TONGUE_PINK, TOOTH_WHITE, TuftSpec, add3, blend2_bones, blend_col, normalize3, organic_noise3,
    push_pointed_tuft, push_skinned_ellipsoid, rigid_bone, smoothstep, with_alpha,
};
use crate::player::ferret::skeleton::FerretBone;
use crate::world::mesh_batch::rotate_yxz;
use std::f32::consts::{PI, TAU};

const HEAD_STACKS: usize = 48;
const HEAD_SLICES: usize = 60;
const EAR_STACKS: usize = 20;
const EAR_SLICES: usize = 28;
const NOSE_STACKS: usize = 16;
const NOSE_SLICES: usize = 24;

/// Sample organic coat color and fur-shell plushness alpha in head-local coordinates.
fn sample_head_fur_color(lp: [f32; 3]) -> [f32; 4] {
    let x = lp[0].abs();
    let y = lp[1];
    let z = lp[2];
    let n = organic_noise3([lp[0] * 1.4, lp[1] * 1.4, lp[2] * 1.4]);
    let n_fine = organic_noise3([lp[0] * 3.1 + 0.8, lp[1] * 2.9, lp[2] * 3.3]);

    // Soft creamy base across cheeks, brow crescent, muzzle, and lower face.
    let cheek_fluff = smoothstep(0.068, 0.138, x) * smoothstep(-0.085, 0.015, y) * smoothstep(-0.04, 0.06, z);
    let muzzle_sleek = smoothstep(0.112, 0.168, z) * smoothstep(0.032, -0.022, y);
    let mut base_a = FUR_ALPHA_CROWN_PLUSH + 0.24 * cheek_fluff;
    base_a += (FUR_ALPHA_MUZZLE_SLEEK - base_a) * muzzle_sleek;
    let mut col = with_alpha(
        blend_col(FUR_CREAM, FUR_CREAM_BRIGHT, smoothstep(0.03, 0.16, z)),
        base_a,
    );

    // Rich chocolate-brown crown curving cleanly above a broad, balanced cream forehead crescent.
    let brow_arch_x = smoothstep(0.0, 0.110, x);
    let brow_band_top_y = 0.068 - 0.008 * brow_arch_x - 0.044 * smoothstep(0.02, -0.095, z);
    let edge_jitter = n * 0.0085 + n_fine * 0.0038;
    let crown_mask = smoothstep(brow_band_top_y - 0.024, brow_band_top_y + 0.020, y + edge_jitter);
    let occiput_mask =
        smoothstep(-0.006, -0.076, z + edge_jitter) * smoothstep(-0.092, 0.018, y);
    let top_brown = crown_mask.max(occiput_mask);
    col = blend_col(col, with_alpha(FUR_CROWN_BROWN, FUR_ALPHA_CROWN_PLUSH), top_brown);

    let crown_edge = (top_brown * (1.0 - top_brown) * 4.0).clamp(0.0, 1.0);
    col = blend_col(col, with_alpha(FUR_WARM_SABLE, FUR_ALPHA_CROWN_PLUSH + 0.04), crown_edge * 0.42);

    // Dark chocolate bandit eye mask wrapping snugly around the deeply nestled orbital sockets,
    // with sleek velvety shell alpha (`0.26..0.34`) so mask & nose bridge never show scaly bumps.
    let ex = x - 0.060;
    let ey = y - 0.020;
    let c = 0.978_f32;
    let s = 0.208_f32;
    let rx = ex * c + ey * s;
    let ry = -ex * s + ey * c;
    let eye_ell = ((rx / 0.062).powi(2) + (ry / 0.046).powi(2)).sqrt() + n * 0.07 + n_fine * 0.03;
    let eye_patch = 1.0 - smoothstep(0.74, 1.16, eye_ell);

    let bridge_ell = ((x / 0.056).powi(2) + ((y - 0.008) / 0.025).powi(2)).sqrt() + n * 0.06;
    let bridge_patch = (1.0 - smoothstep(0.70, 1.14, bridge_ell)) * smoothstep(0.078, 0.132, z);

    let front_guard = smoothstep(0.006, 0.066, z);
    let mask_w = (eye_patch.max(bridge_patch) * front_guard).clamp(0.0, 1.0);
    let mask_alpha = 0.30;

    col = blend_col(col, with_alpha(FUR_CROWN_BROWN, mask_alpha + 0.04), smoothstep(0.06, 0.45, mask_w) * 0.85);
    col = blend_col(col, with_alpha(FUR_DARK_CHOC, mask_alpha - 0.04), smoothstep(0.30, 0.82, mask_w));

    // Zero shells strictly inside the orbital eye socket cavity so no stray flecks clip eye corners.
    if z > 0.060 {
        let (sy, cy) = EYE_OUTWARD_YAW_RAD.sin_cos();
        let ox = x - EYE_LOCAL_POS_M[0];
        let oy = y - EYE_LOCAL_POS_M[1];
        let oz = z - EYE_LOCAL_POS_M[2];
        let orx = ox * cy - oz * sy;
        let r_orb = (orx * orx + (oy * 1.08).powi(2)).sqrt();
        let eye_clear = 1.0 - smoothstep(0.032, 0.044, r_orb);
        col[3] += (0.12 - col[3]) * eye_clear;
    }

    // Keep lip border sleek (`0.18..0.24`, below the `0.24` shell cutoff) tightly along inner lip underside.
    let lip_y_band = smoothstep(-0.040, -0.046, y) * (1.0 - smoothstep(-0.056, -0.064, y));
    let lip_clear = lip_y_band * smoothstep(0.140, 0.168, z);
    col[3] += (0.18 - col[3]) * lip_clear;

    // Fluffy creamy throat transition strictly on rear lower throat (never hanging across open mouth!).
    let under_chin_ruff = smoothstep(-0.088, -0.118, y) * smoothstep(0.085, -0.015, z);
    col[3] += (0.90 - col[3]) * under_chin_ruff;
    col
}

pub(crate) fn build_head_and_tufts(
    fur: &mut SkinnedMeshBuffer,
    nose_tongue: &mut SkinnedMeshBuffer,
    details: &mut SkinnedMeshBuffer,
) {
    let head_center = FerretBone::Head.rest_world_pos_m();
    let (head_b, head_w) = rigid_bone(FerretBone::Head);
    let (sy, cy) = EYE_OUTWARD_YAW_RAD.sin_cos();

    let start_vert = fur.positions.len();
    let start_idx = fur.indices.len();
    let mut grid: Vec<Vec<i32>> = Vec::with_capacity(HEAD_STACKS + 1);

    for st in 0..=HEAD_STACKS {
        let v = st as f32 / HEAD_STACKS as f32;
        let phi = v * PI;
        let (sphi, cphi) = phi.sin_cos();
        let mut row = Vec::with_capacity(HEAD_SLICES + 1);
        for sl in 0..=HEAD_SLICES {
            let u = sl as f32 / HEAD_SLICES as f32;
            let theta = u * TAU;
            let (sth, cth) = theta.sin_cos();

            let ux = sphi * sth;
            let uy = cphi;
            let uz = sphi * cth;

            // Adorable slightly wide, softly rounded mustelid skull.
            let mut px = ux * 0.144;
            let mut py = uy * 0.129;
            let mut pz = uz * 0.135;

            // 1. Plush integrated fluffy cheeks flaring softly into the wide neck ruff.
            let cheek_y = (-((uy + 0.25) / 0.38).powi(2)).exp();
            let cheek_x = smoothstep(0.24, 0.88, ux.abs());
            let cheek_z = smoothstep(-0.38, 0.56, uz);
            let cheek_puff = cheek_y * cheek_x * cheek_z;
            px += ux.signum() * cheek_puff * 0.036;
            pz += cheek_puff * 0.015;

            // 2. Gently tapered cute rounded forehead dome.
            let crown_taper = smoothstep(0.32, 0.92, uy);
            px *= 1.0 - crown_taper * 0.10;

            // 3. Sleeker mustelid muzzle with plump twin `:3` whisker pads.
            let muzzle_align = smoothstep(0.45, 0.96, uz) * (-((uy + 0.18) / 0.35).powi(2)).exp();
            let muzzle_x_env = (-(ux / 0.45).powi(2)).exp();
            let muzzle_bulge = muzzle_align * muzzle_x_env;
            pz += muzzle_bulge * 0.049;
            py -= muzzle_bulge * 0.006;

            let pad_l = (-((ux - 0.17) / 0.20).powi(2) - ((uy + 0.26) / 0.18).powi(2)).exp()
                * smoothstep(0.66, 0.97, uz);
            let pad_r = (-((ux + 0.17) / 0.20).powi(2) - ((uy + 0.26) / 0.18).powi(2)).exp()
                * smoothstep(0.66, 0.97, uz);
            pz += (pad_l + pad_r) * 0.022;
            py -= (pad_l + pad_r) * 0.007;

            // 4. Deep sculpted orbital eye sockets + subtle plush brow/cheek rim cushions!
            if uz > 0.35 {
                let ex = px.abs() - EYE_LOCAL_POS_M[0];
                let ey = py - EYE_LOCAL_POS_M[1];
                let ez = pz - EYE_LOCAL_POS_M[2];
                // Project onto eye's local outward-yawed plane.
                let rx = ex * cy - ez * sy;
                let ry = ey;
                let r_orb = (rx * rx + (ry * 1.08).powi(2)).sqrt();
                let cavity = 1.0 - smoothstep(0.014, 0.040, r_orb);
                let rim_cushion = (-((r_orb - 0.044) / 0.013).powi(2)).exp()
                    * (0.55 + 0.45 * smoothstep(-0.01, 0.03, ry));
                pz -= cavity * 0.040;
                pz += rim_cushion * 0.009;
                py += rim_cushion * smoothstep(0.0, 0.03, ry) * 0.004;
            }

            // 5. Smooth, non-folding carved oral cavity strictly behind the upper lip & ABOVE the closed
            //    lower jaw bottom (`|x| <= 0.044`, `uy ∈ [-0.64..-0.38]`) so:
            //    - OPEN: unified deep dark-rose cavity with zero white skull wall
            //    - CLOSED: 100% sealed above chin bottom (`-0.081`) — zero maroon double-chin hole!
            let oral_cav = smoothstep(0.34, 0.60, uz)
                * smoothstep(-0.38, -0.48, uy)
                * (1.0 - smoothstep(-0.54, -0.64, uy))
                * (1.0 - smoothstep(0.24, 0.36, ux.abs()));
            py += oral_cav * 0.006;
            pz -= oral_cav * 0.042;

            // Subtle organic silhouette fuzz so skull doesn't read like turned clay.
            let lp_pre = [px, py, pz];
            let fuzz = organic_noise3([px * 2.2, py * 2.2, pz * 2.2])
                * 0.0014
                * (1.0 - muzzle_bulge)
                * (1.0 - oral_cav);
            let lp = [px + ux * fuzz, py + uy * fuzz, pz + uz * fuzz];
            let wp = add3(head_center, lp);
            let mut col = sample_head_fur_color(lp_pre);
            // Dark-rose zero-shell tint strictly inside pocket AND above chin bottom (`uy > -0.60`).
            if oral_cav > 0.04 && uy > -0.61 {
                let cav_tint = smoothstep(0.22, 0.55, oral_cav) * smoothstep(-0.61, -0.53, uy);
                col = blend_col(col, with_alpha(MOUTH_INNER, 0.08), cav_tint);
            }

            // Smooth dual-bone Head + Neck weighting across lower-rear skull base.
            let neck_blend = smoothstep(-0.060, -0.125, py) * smoothstep(0.055, -0.065, pz) * 0.48;
            let (bones, weights) = if neck_blend > 0.01 {
                blend2_bones(FerretBone::Head, FerretBone::Neck, neck_blend)
            } else {
                (head_b, head_w)
            };
            let vi = fur.push_vertex(wp, normalize3(lp), [u * 1.6, v * 1.3], col, bones, weights);
            row.push(vi);
        }
        grid.push(row);
    }

    // Strict topological Godot CW outward winding on the UV-sphere grid so steep oral-cavity
    // slopes never flip inside-out under `cull_back`.
    // At equator front `(0, 0, +1)`: `b-a = +X`, `c-a = +X-Y`, `d-a = -Y` =>
    // `dot((b-a)×(c-a), +Z) = -1 < 0` and `dot((c-a)×(d-a), +Z) = -1 < 0`.
    for st in 0..HEAD_STACKS {
        for sl in 0..HEAD_SLICES {
            let a = grid[st][sl];
            let b = grid[st][sl + 1];
            let c = grid[st + 1][sl + 1];
            let d = grid[st + 1][sl];
            if st > 0 {
                fur.indices.extend_from_slice(&[a, b, c]);
            }
            if st + 1 < HEAD_STACKS {
                fur.indices.extend_from_slice(&[a, c, d]);
            }
        }
    }
    let end_vert = fur.positions.len();
    let end_idx = fur.indices.len();
    fur.recompute_smooth_normals(start_vert, end_vert, start_idx, end_idx);

    build_crown_and_cheek_tufts(fur, head_center, head_b, head_w);
    build_heart_nose(nose_tongue, add3(head_center, [0.0, -0.015, 0.188]), head_b, head_w);

    // Upper inner mouth roof & throat-back cavity seated inside carved oral pocket (one unified dark-rose interior).
    push_skinned_ellipsoid(
        details,
        add3(head_center, [0.0, -0.056, 0.104]),
        [0.042, 0.022, 0.044],
        [0.0, 0.0, 0.0],
        10,
        14,
        |_, _| MOUTH_INNER,
        head_b,
        head_w,
    );

    // Sleek tapered upper canine fangs + incisor row (hidden behind closed `:3` smile, gleaming open).
    for side in [-1.0_f32, 1.0_f32] {
        push_pointed_tuft(
            details,
            TuftSpec {
                base_pos: add3(head_center, [side * 0.018, -0.044, 0.144]),
                base_rx: 0.0044,
                base_rz: 0.0042,
                height: 0.011,
                curve_back: 0.18,
                euler_yxz: [PI + 0.08, 0.0, -side * 0.08],
                base_col: TOOTH_WHITE,
                tip_col: TOOTH_WHITE,
                bones: head_b,
                weights: head_w,
            },
        );
    }
    push_skinned_ellipsoid(
        details,
        add3(head_center, [0.0, -0.047, 0.148]),
        [0.014, 0.0040, 0.0038],
        [0.0, 0.0, 0.0],
        6,
        10,
        |_, _| TOOTH_WHITE,
        head_b,
        head_w,
    );
}

/// 4 layered wispy crown tufts + 3 layered wispy cheek-ruff tufts per side (`COLOR.a = 0.88..0.98`).
fn build_crown_and_cheek_tufts(
    fur: &mut SkinnedMeshBuffer,
    head_center: [f32; 3],
    head_b: [i32; 4],
    head_w: [f32; 4],
) {
    let crown_specs: [([f32; 3], f32, f32, f32, [f32; 3]); 4] = [
        ([0.000, 0.114, 0.018], 0.021, 0.024, 0.056, [-0.66, 0.04, 0.06]),
        ([0.024, 0.110, 0.006], 0.017, 0.020, 0.046, [-0.62, 0.18, -0.32]),
        ([-0.024, 0.110, 0.004], 0.017, 0.020, 0.045, [-0.64, -0.18, 0.32]),
        ([0.002, 0.106, -0.020], 0.020, 0.022, 0.046, [-0.94, -0.06, 0.05]),
    ];
    for (off, rx, rz, h, euler) in crown_specs {
        push_pointed_tuft(
            fur,
            TuftSpec {
                base_pos: add3(head_center, off),
                base_rx: rx,
                base_rz: rz,
                height: h,
                curve_back: 0.34,
                euler_yxz: euler,
                base_col: with_alpha(FUR_CROWN_BROWN, 0.88),
                tip_col: with_alpha(FUR_WARM_SABLE, FUR_ALPHA_RUFF_FLUFF),
                bones: head_b,
                weights: head_w,
            },
        );
    }

    // 3 soft layered cheek-ruff wisps nestled flush along the curved jawline (no saw-tooth spikes!).
    for side in [1.0_f32, -1.0_f32] {
        let cheek_specs: [([f32; 3], f32, f32, f32, [f32; 3]); 3] = [
            ([side * 0.118, -0.016, 0.036], 0.022, 0.014, 0.056, [-0.14, side * 0.96, -side * 1.56]),
            ([side * 0.122, -0.038, 0.026], 0.024, 0.015, 0.060, [-0.20, side * 1.02, -side * 1.70]),
            ([side * 0.108, -0.060, 0.014], 0.021, 0.014, 0.052, [-0.24, side * 1.08, -side * 1.84]),
        ];
        for (off, rx, rz, h, euler) in cheek_specs {
            push_pointed_tuft(
                fur,
                TuftSpec {
                    base_pos: add3(head_center, off),
                    base_rx: rx,
                    base_rz: rz,
                    height: h,
                    curve_back: 0.08,
                    euler_yxz: euler,
                    base_col: with_alpha(FUR_CREAM, 0.90),
                    tip_col: with_alpha(FUR_CREAM_BRIGHT, 0.98),
                    bones: head_b,
                    weights: head_w,
                },
            );
        }
    }
}

/// Sculpted rounded heart/T-shaped bubblegum-pink nose with 3D nostril dimples & philtrum cleft.
fn build_heart_nose(
    nose_tongue: &mut SkinnedMeshBuffer,
    center: [f32; 3],
    bones: [i32; 4],
    weights: [f32; 4],
) {
    let start_vert = nose_tongue.positions.len();
    let start_idx = nose_tongue.indices.len();
    let euler = [0.16, 0.0, 0.0];
    let mut grid: Vec<Vec<i32>> = Vec::with_capacity(NOSE_STACKS + 1);

    for st in 0..=NOSE_STACKS {
        let v = st as f32 / NOSE_STACKS as f32;
        let phi = v * PI;
        let (sphi, cphi) = phi.sin_cos();
        let mut row = Vec::with_capacity(NOSE_SLICES + 1);
        for sl in 0..=NOSE_SLICES {
            let u = sl as f32 / NOSE_SLICES as f32;
            let theta = u * TAU;
            let (sth, cth) = theta.sin_cos();
            let unit = [sphi * sth, cphi, sphi * cth];

            // Wider upper heart lobes tapering gently toward a cute T-shaped lower tip.
            let upper_flare = 0.78 + 0.34 * smoothstep(-0.65, 0.45, unit[1]);
            let lx = unit[0] * 0.0235 * upper_flare;
            let ly = unit[1] * 0.0165;
            let mut lz = unit[2] * 0.0165;

            // Subtle upper heart dip and lower philtrum cleft.
            let cleft_x = (-(unit[0] / 0.22).powi(2)).exp() * smoothstep(0.15, 0.85, unit[2]);
            let bottom_dip = cleft_x * smoothstep(0.1, -0.75, unit[1]);
            let top_dip = cleft_x * smoothstep(0.35, 0.95, unit[1]);
            lz -= bottom_dip * 0.0028 + top_dip * 0.0018;

            // Real 3D recessed nostril dimples!
            let nost_l = (-((lx.abs() - 0.0105) / 0.0046).powi(2)
                - ((ly + 0.0038) / 0.0044).powi(2))
            .exp()
                * smoothstep(0.12, 0.88, unit[2]);
            lz -= nost_l * 0.0038;

            let wp = add3(center, rotate_yxz(euler, [lx, ly, lz]));
            let wn = normalize3(rotate_yxz(euler, unit));
            let shade = (nost_l * 0.85 + bottom_dip * 0.38).clamp(0.0, 1.0);
            let col = blend_col(NOSE_PINK, NOSE_NOSTRIL, shade);
            row.push(nose_tongue.push_vertex(wp, wn, [u, v], col, bones, weights));
        }
        grid.push(row);
    }

    for st in 0..NOSE_STACKS {
        for sl in 0..NOSE_SLICES {
            let a = grid[st][sl];
            let b = grid[st][sl + 1];
            let c = grid[st + 1][sl + 1];
            let d = grid[st + 1][sl];
            let avg = normalize3(add3(nose_tongue.normals[a as usize], nose_tongue.normals[c as usize]));
            if st > 0 {
                nose_tongue.push_tri_oriented(a, b, c, avg);
            }
            if st + 1 < NOSE_STACKS {
                nose_tongue.push_tri_oriented(a, c, d, avg);
            }
        }
    }
    let end_vert = nose_tongue.positions.len();
    let end_idx = nose_tongue.indices.len();
    nose_tongue.recompute_smooth_normals(start_vert, end_vert, start_idx, end_idx);
}

/// Flush-closing articulated lower jaw, sleek lower fangs, and glossy curved pink tongue.
pub(crate) fn build_lower_jaw(
    fur: &mut SkinnedMeshBuffer,
    nose_tongue: &mut SkinnedMeshBuffer,
    details: &mut SkinnedMeshBuffer,
) {
    let jaw_pos = FerretBone::Jaw.rest_world_pos_m();
    let tongue_pos = FerretBone::Tongue.rest_world_pos_m();
    let (jaw_b, jaw_w) = rigid_bone(FerretBone::Jaw);
    let (tongue_b, tongue_w) = rigid_bone(FerretBone::Tongue);

    // Fitted lower jaw that completely seals the carved oral cavity when closed (`open = 0`)
    // (`x = ±0.046`, tilted `-0.08 rad` so front tip hugs snugly UP into upper `:3` whisker pads)
    // and swings cleanly down to expose the unified dark-rose cavity when open.
    // Hidden inner oral top (`u[1] > 0.25 && u[2] < 0.72`) is zero-shell `MOUTH_INNER` (`0.08`);
    // outer/front/bottom chin carries soft cream fur (`0.42..0.62`, ramping to `0.86` at rear throat).
    push_skinned_ellipsoid(
        fur,
        add3(jaw_pos, [0.0, -0.009, 0.055]),
        [0.048, 0.018, 0.068],
        [-0.08, 0.0, 0.0],
        14,
        20,
        |_, u| {
            let oral_top = smoothstep(0.14, 0.34, u[1]) * (1.0 - smoothstep(0.62, 0.84, u[2]));
            let rear_throat = smoothstep(0.35, -0.35, u[2]) * smoothstep(0.05, -0.75, u[1]);
            let outer_a = 0.44 + 0.18 * smoothstep(0.25, -0.65, u[1]) + (0.86 - 0.62) * rear_throat;
            let outer_col = with_alpha(
                blend_col(FUR_CREAM, FUR_CREAM_BRIGHT, smoothstep(-0.2, 0.8, u[2]) * 0.60),
                outer_a.clamp(0.42, 0.86),
            );
            blend_col(outer_col, with_alpha(MOUTH_INNER, 0.08), oral_top)
        },
        jaw_b,
        jaw_w,
    );

    // Dark-rose inner lower mouth floor seated cleanly inside the lower jaw cup at rest.
    push_skinned_ellipsoid(
        details,
        add3(jaw_pos, [0.0, -0.002, 0.050]),
        [0.032, 0.009, 0.046],
        [-0.08, 0.0, 0.0],
        8,
        12,
        |_, _| MOUTH_INNER,
        jaw_b,
        jaw_w,
    );

    // Tapered tiny white lower canines (sealed closed, cute gleam when jaw opens).
    for side in [-1.0_f32, 1.0_f32] {
        push_pointed_tuft(
            details,
            TuftSpec {
                base_pos: add3(jaw_pos, [side * 0.017, 0.002, 0.082]),
                base_rx: 0.0040,
                base_rz: 0.0038,
                height: 0.010,
                curve_back: 0.16,
                euler_yxz: [-0.14, 0.0, -side * 0.06],
                base_col: TOOTH_WHITE,
                tip_col: TOOTH_WHITE,
                bones: jaw_b,
                weights: jaw_w,
            },
        );
    }

    // Proportional glossy pink tongue proud inside lower jaw cup (never buried under tilted front rim).
    push_skinned_ellipsoid(
        nose_tongue,
        add3(tongue_pos, [0.0, 0.010, 0.018]),
        [0.024, 0.0095, 0.034],
        [0.02, 0.0, 0.0],
        10,
        14,
        |local, _| {
            let crease = (-(local[0] / 0.0065).powi(2)).exp();
            blend_col(TONGUE_PINK, TONGUE_DEEP, crease * 0.36)
        },
        tongue_b,
        tongue_w,
    );
}

/// Deep 3D cupped ears with smooth inner ear skin (`COLOR.a = 0.10..0.15`), plush rim & rim wisps.
pub(crate) fn build_ears(fur: &mut SkinnedMeshBuffer) {
    for (bone, side) in [(FerretBone::EarL, 1.0_f32), (FerretBone::EarR, -1.0_f32)] {
        let base = bone.rest_world_pos_m();
        let (eb, ew) = rigid_bone(bone);
        let euler = [0.10, side * 0.32, -side * 0.48];

        let start_vert = fur.positions.len();
        let start_idx = fur.indices.len();
        let mut grid: Vec<Vec<i32>> = Vec::with_capacity(EAR_STACKS + 1);

        for st in 0..=EAR_STACKS {
            let v = st as f32 / EAR_STACKS as f32;
            let phi = v * PI;
            let (sphi, cphi) = phi.sin_cos();
            let mut row = Vec::with_capacity(EAR_SLICES + 1);
            for sl in 0..=EAR_SLICES {
                let u = sl as f32 / EAR_SLICES as f32;
                let theta = u * TAU;
                let (sth, cth) = theta.sin_cos();
                let ux = sphi * sth;
                let uy = cphi;
                let uz = sphi * cth;

                // Fuller rounded 3D ferret ear pinna (never a flat mouse dish!).
                let mut lx = ux * 0.047;
                let mut ly = (uy + 0.32) * 0.054;
                let mut lz = uz * 0.028;

                // Deep sculpted concave cup + softly curled forward helix rim.
                let radial = (ux * ux + (uy * 0.84).powi(2)).sqrt();
                let hollow = smoothstep(0.76, 0.16, radial) * smoothstep(0.10, 0.88, uz);
                lz -= hollow * 0.028;

                let rim_ring =
                    smoothstep(0.54, 0.88, radial) * (1.0 - smoothstep(0.90, 1.02, radial));
                lx *= 1.0 + rim_ring * 0.08;
                ly *= 1.0 + rim_ring * 0.05;
                lz += rim_ring * smoothstep(-0.1, 0.6, uz) * 0.008;

                // Subtle tragus/antihelix fold near lower inner entrance.
                let tragus = (-((ux + side * 0.18) / 0.28).powi(2)
                    - ((uy + 0.42) / 0.22).powi(2))
                .exp()
                    * smoothstep(0.2, 0.85, uz);
                lz += tragus * 0.008;

                let wp = add3(base, rotate_yxz(euler, [lx, ly, lz]));
                let wn = normalize3(rotate_yxz(euler, [ux, uy, uz]));

                // Smooth zero-shell pink inner ear (`0.10..0.15`), plush cream rim (`0.92`),
                // rich brown ear back (`0.72`).
                let mut col = with_alpha(FUR_CREAM_BRIGHT, 0.92);
                let back_w = smoothstep(-0.06, -0.58, uz) * smoothstep(0.92, 0.42, radial);
                col = blend_col(col, with_alpha(FUR_CROWN_BROWN, FUR_ALPHA_CROWN_PLUSH + 0.04), back_w);

                let pink_w = smoothstep(0.76, 0.44, radial) * smoothstep(0.08, 0.56, uz);
                let deep_w = smoothstep(0.48, 0.14, radial) * smoothstep(0.22, 0.72, uz);
                col = blend_col(col, with_alpha(EAR_INNER_PINK, FUR_ALPHA_INNER_EAR), pink_w);
                col = blend_col(col, with_alpha(EAR_INNER_DEEP, FUR_ALPHA_INNER_EAR_DEEP), deep_w * 0.82);

                row.push(fur.push_vertex(wp, wn, [u, v], col, eb, ew));
            }
            grid.push(row);
        }

        for st in 0..EAR_STACKS {
            for sl in 0..EAR_SLICES {
                let a = grid[st][sl];
                let b = grid[st][sl + 1];
                let c = grid[st + 1][sl + 1];
                let d = grid[st + 1][sl];
                let avg = normalize3(add3(fur.normals[a as usize], fur.normals[c as usize]));
                if st > 0 {
                    fur.push_tri_oriented(a, b, c, avg);
                }
                if st + 1 < EAR_STACKS {
                    fur.push_tri_oriented(a, c, d, avg);
                }
            }
        }
        let end_vert = fur.positions.len();
        let end_idx = fur.indices.len();
        fur.recompute_smooth_normals(start_vert, end_vert, start_idx, end_idx);

        // Delicate wispy rim tufts hugging the outer/lower ear helix without blocking pink hollow.
        let wisps: [([f32; 3], f32, [f32; 3]); 4] = [
            ([-side * 0.036, 0.008, 0.004], 0.019, [-0.12, side * 0.25, -side * 0.95]),
            ([-side * 0.040, 0.030, 0.002], 0.018, [-0.18, side * 0.22, -side * 0.78]),
            ([side * 0.040, 0.024, 0.002], 0.019, [-0.16, -side * 0.28, side * 0.65]),
            ([0.000, 0.064, -0.004], 0.020, [-0.62, 0.0, side * 0.16]),
        ];
        for (lp, h, local_rot) in wisps {
            let wp = add3(base, rotate_yxz(euler, lp));
            let rot = [
                euler[0] + local_rot[0],
                euler[1] + local_rot[1],
                euler[2] + local_rot[2],
            ];
            push_pointed_tuft(
                fur,
                TuftSpec {
                    base_pos: wp,
                    base_rx: 0.006,
                    base_rz: 0.004,
                    height: h,
                    curve_back: 0.22,
                    euler_yxz: rot,
                    base_col: with_alpha(FUR_CREAM, 0.90),
                    tip_col: with_alpha(FUR_CREAM_BRIGHT, 0.98),
                    bones: eb,
                    weights: ew,
                },
            );
        }
    }
}
