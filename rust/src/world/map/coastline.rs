//! Exact digitized Catmull-Rom coastline SDF, bay channel geometry, shore classification, and pure math helpers (Godot-free).
//!
//! Main Island and Megalopolis Island silhouettes are digitized directly from the master atlas
//! reference (`1004 × 556 px` inner neatline mapped linearly to `4000 × 2200 m`), resampled with
//! centripetal Catmull-Rom splines, and baked once into a `500 × 275` exact Euclidean signed
//! distance field grid via the separable Felzenszwalb-Huttenlocher EDT (`O(W·H)` startup, `O(1)`
//! bilinear lookup at runtime).

use crate::world::map::District;
use std::sync::OnceLock;

/// East-west half-extent of the master island world in meters.
pub const WORLD_HALF_W: f32 = 2000.0;
/// North-south half-extent of the master island world in meters.
pub const WORLD_HALF_D: f32 = 1100.0;
/// Total east-west world extent in meters.
pub const WORLD_W: f32 = 4000.0;
/// Total north-south world extent in meters.
pub const WORLD_D: f32 = 2200.0;
/// Mean ocean sea level elevation in meters.
pub const SEA_LEVEL: f32 = 0.0;

const SDF_GRID_W: usize = 500;
const SDF_GRID_H: usize = 275;
/// World meters mapped to `1.0` normalized `land_mask` unit (preserves shader/audit thresholds).
const COAST_SDF_SCALE_M: f32 = 360.0;
const COAST_SPLINE_SUBDIVS: usize = 6;

const BORDER_MARGIN_X_M: f32 = 24.0;
const BORDER_MARGIN_Z_M: f32 = 8.0;
const BORDER_FADE_M: f32 = 95.0;

const LIGHTHOUSE_CAPE_XZ: [f32; 2] = [1065.0, -750.0];
const OBS_DOME_HEADLAND_XZ: [f32; 2] = [1550.0, -675.0];
const STAR_FORT_CENTER_XZ: [f32; 2] = [1735.0, -10.0];
const CARNIVAL_PIER_XZ: [f32; 2] = [1520.0, 265.0];
const SW_COVE_WATERFALL_XZ: [f32; 2] = [-1165.0, 705.0];

/// Classification of the dominant shoreline geology along the coast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ShoreKind {
    /// Gentle sloping sandy beach (coves, south Rural coast, North Bay sandbar).
    Sand = 0,
    /// Steep stratified coastal cliff (western Frontier cliffs, SW waterfall amphitheater).
    Cliff = 1,
    /// Dark volcanic/basalt rocky headland (Lighthouse cape).
    Basalt = 2,
    /// Dressed granite waterfront seawall/promenade (Urban harbor, Megalopolis bayfront, Star Fort).
    Seawall = 3,
}

/// Offshore sea stacks removed to match the clean reference atlas silhouette (symbol retained for API compatibility).
pub const SEA_STACKS: &[[f32; 4]] = &[];

/// Main Island closed coastline control polygon (clockwise in world XZ, meters).
const MAIN_ISLAND_CTRL: &[[f32; 2]] = &[
    // Graceful rounded NW Rural headland sweeping N/NW toward the top border (highway[0] safely dry).
    [-685.0, -1010.0],
    [-655.0, -1068.0],
    [-570.0, -1086.0],
    [-465.0, -1068.0],
    [-395.0, -1010.0],
    [-430.0, -935.0],
    [-335.0, -870.0],
    [-190.0, -805.0],
    [-60.0, -765.0],
    [55.0, -765.0],
    [135.0, -825.0],
    [220.0, -885.0],
    [325.0, -830.0],
    [430.0, -818.0],
    [535.0, -822.0],
    [605.0, -745.0],
    // Urban NE & bayfront (west shore of curved bay channel).
    [630.0, -640.0],
    [655.0, -545.0],
    [700.0, -455.0],
    [755.0, -370.0],
    [810.0, -280.0],
    [860.0, -185.0],
    [915.0, -95.0],
    [975.0, 0.0],
    [1045.0, 105.0],
    [1120.0, 195.0],
    // SE Urban angled marina corner (4 diagonal timber finger piers project SE into open bay).
    [1165.0, 265.0],
    [1095.0, 355.0],
    [1005.0, 455.0],
    [905.0, 560.0],
    [800.0, 640.0],
    [690.0, 695.0],
    // South Suburban scalloped coastal peninsula.
    [575.0, 748.0],
    [465.0, 815.0],
    [355.0, 875.0],
    [240.0, 912.0],
    [120.0, 892.0],
    [0.0, 855.0],
    [-115.0, 805.0],
    // Natural scalloped South River-Mouth estuary (keeps RiverKayakPicnic -317,690 on dry west bank).
    [-195.0, 795.0],
    [-232.0, 740.0],
    [-278.0, 728.0],
    [-335.0, 748.0],
    [-382.0, 795.0],
    // Grassy headland east of SW waterfall cove.
    [-460.0, 808.0],
    [-575.0, 835.0],
    [-700.0, 868.0],
    [-818.0, 912.0],
    [-925.0, 932.0],
    [-1015.0, 862.0],
    // Compact curved SW waterfall cove (no giant punch-out).
    [-1075.0, 768.0],
    [-1165.0, 698.0],
    [-1260.0, 735.0],
    [-1350.0, 778.0],
    [-1450.0, 795.0],
    [-1560.0, 752.0],
    [-1650.0, 730.0],
    [-1692.0, 615.0],
    // Rugged scalloped western Frontier foothills & cliffs matching the reference silhouette.
    [-1735.0, 505.0],
    [-1790.0, 410.0],
    [-1730.0, 315.0],
    [-1820.0, 210.0],
    [-1760.0, 110.0],
    [-1842.0, 5.0],
    [-1765.0, -95.0],
    [-1832.0, -210.0],
    [-1745.0, -320.0],
    [-1792.0, -445.0],
    [-1718.0, -560.0],
    [-1685.0, -680.0],
    [-1585.0, -785.0],
    [-1460.0, -808.0],
    [-1330.0, -830.0],
    [-1205.0, -905.0],
    [-1080.0, -895.0],
    [-970.0, -818.0],
    [-840.0, -815.0],
    [-725.0, -875.0],
    [-695.0, -945.0],
];

/// Megalopolis Island closed coastline control polygon (compact tilted diamond/kidney shape).
const MEGA_ISLAND_CTRL: &[[f32; 2]] = &[
    // Angular NW headland (Lighthouse).
    [975.0, -725.0],
    [1025.0, -805.0],
    [1120.0, -775.0],
    [1220.0, -785.0],
    [1330.0, -735.0],
    // Cozy rounded NE Observation Dome cove (no giant circular bite).
    [1425.0, -758.0],
    [1525.0, -738.0],
    [1600.0, -665.0],
    [1648.0, -560.0],
    // Gently scalloped east harbor coast (Historic Fort headland bulge).
    [1632.0, -455.0],
    [1682.0, -355.0],
    [1672.0, -250.0],
    [1738.0, -165.0],
    [1758.0, -75.0],
    [1808.0, 12.0],
    [1762.0, 108.0],
    [1768.0, 200.0],
    [1718.0, 278.0],
    // Clean south Carnival Pier peninsula (no circular SE bite).
    [1622.0, 318.0],
    [1522.0, 338.0],
    [1422.0, 305.0],
    [1345.0, 228.0],
    // West bayfront (east shore of curved bay channel).
    [1288.0, 132.0],
    [1235.0, 28.0],
    [1185.0, -78.0],
    [1132.0, -182.0],
    [1088.0, -285.0],
    [1048.0, -385.0],
    [1002.0, -490.0],
    [958.0, -600.0],
];

/// Sampled bay channel centerline knots `(z_m, center_x_m)` derived directly from the two island polygons.
const CHANNEL_CENTER_KNOTS: &[[f32; 2]] = &[
    [-900.0, 745.0],
    [-700.0, 790.0],
    [-550.0, 822.0],
    [-400.0, 885.0],
    [-250.0, 962.0],
    [-100.0, 1045.0],
    [50.0, 1130.0],
    [200.0, 1218.0],
    [350.0, 1300.0],
    [600.0, 1410.0],
];

/// Sampled bay channel half-width knots `(z_m, half_width_m)` derived directly from the two island polygons.
const CHANNEL_HALF_W_KNOTS: &[[f32; 2]] = &[
    [-900.0, 195.0],
    [-700.0, 165.0],
    [-550.0, 152.0],
    [-400.0, 135.0],
    [-250.0, 122.0],
    [-100.0, 106.0],
    [50.0, 98.0],
    [200.0, 88.0],
    [350.0, 118.0],
    [600.0, 190.0],
];

/// Precomputed exact Euclidean signed-distance field grid (`> 0` land, `< 0` ocean, normalized by `COAST_SDF_SCALE_M`).
struct CoastSdfGrid {
    values: Vec<f32>,
}

impl CoastSdfGrid {
    fn build() -> Self {
        let main_poly = catmull_rom_resample(MAIN_ISLAND_CTRL, COAST_SPLINE_SUBDIVS, true);
        let mega_poly = catmull_rom_resample(MEGA_ISLAND_CTRL, COAST_SPLINE_SUBDIVS, true);
        let dx = WORLD_W / SDF_GRID_W as f32;
        let dz = WORLD_D / SDF_GRID_H as f32;
        let n = SDF_GRID_W * SDF_GRID_H;

        let mut inside = vec![false; n];
        rasterize_polygon_parity(&main_poly, &mut inside, dx, dz);
        rasterize_polygon_parity(&mega_poly, &mut inside, dx, dz);

        // Compute exact Euclidean distance in world meters via separable Felzenszwalb-Huttenlocher EDT.
        let mut inside_d2 = vec![0.0_f32; n];
        let mut outside_d2 = vec![0.0_f32; n];
        const INF_D2: f32 = 1.0e12;
        for i in 0..n {
            if inside[i] {
                inside_d2[i] = INF_D2;
                outside_d2[i] = 0.0;
            } else {
                inside_d2[i] = 0.0;
                outside_d2[i] = INF_D2;
            }
        }
        edt_2d_meters(&mut inside_d2, SDF_GRID_W, SDF_GRID_H, dx, dz);
        edt_2d_meters(&mut outside_d2, SDF_GRID_W, SDF_GRID_H, dx, dz);

        let inv_scale = 1.0 / COAST_SDF_SCALE_M;
        let mut values = Vec::with_capacity(n);
        for i in 0..n {
            let signed_m = if inside[i] {
                inside_d2[i].sqrt()
            } else {
                -outside_d2[i].sqrt()
            };
            values.push(signed_m * inv_scale);
        }
        Self { values }
    }

    #[inline]
    fn sample(&self, x: f32, z: f32) -> f32 {
        let fx = ((x + WORLD_HALF_W) / WORLD_W) * SDF_GRID_W as f32 - 0.5;
        let fz = ((z + WORLD_HALF_D) / WORLD_D) * SDF_GRID_H as f32 - 0.5;
        let x0 = (fx.floor() as isize).clamp(0, SDF_GRID_W as isize - 1) as usize;
        let z0 = (fz.floor() as isize).clamp(0, SDF_GRID_H as isize - 1) as usize;
        let x1 = (x0 + 1).min(SDF_GRID_W - 1);
        let z1 = (z0 + 1).min(SDF_GRID_H - 1);
        let tx = (fx - x0 as f32).clamp(0.0, 1.0);
        let tz = (fz - z0 as f32).clamp(0.0, 1.0);
        let row0 = z0 * SDF_GRID_W;
        let row1 = z1 * SDF_GRID_W;
        let top = lerp(self.values[row0 + x0], self.values[row0 + x1], tx);
        let bot = lerp(self.values[row1 + x0], self.values[row1 + x1], tx);
        lerp(top, bot, tz)
    }
}

fn coast_sdf() -> &'static CoastSdfGrid {
    static GRID: OnceLock<CoastSdfGrid> = OnceLock::new();
    GRID.get_or_init(CoastSdfGrid::build)
}

/// Fill `inside` via exact even-odd horizontal scanline intersection (`O(N_edges + W·H)`).
fn rasterize_polygon_parity(poly: &[[f32; 2]], inside: &mut [bool], dx: f32, dz: f32) {
    let n = poly.len();
    if n < 3 {
        return;
    }
    let mut xs: Vec<f32> = Vec::with_capacity(32);
    for r in 0..SDF_GRID_H {
        let wz = -WORLD_HALF_D + (r as f32 + 0.5) * dz;
        xs.clear();
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            if (a[1] <= wz && b[1] > wz) || (b[1] <= wz && a[1] > wz) {
                let t = (wz - a[1]) / (b[1] - a[1]);
                xs.push(a[0] + t * (b[0] - a[0]));
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        let row = r * SDF_GRID_W;
        let mut idx = 0usize;
        while idx + 1 < xs.len() {
            let c0 = (((xs[idx] + WORLD_HALF_W) / dx - 0.5).ceil() as isize).max(0) as usize;
            let c1 = (((xs[idx + 1] + WORLD_HALF_W) / dx - 0.5).floor() as isize)
                .min(SDF_GRID_W as isize - 1) as usize;
            if c0 <= c1 && c0 < SDF_GRID_W {
                for c in c0..=c1 {
                    inside[row + c] = true;
                }
            }
            idx += 2;
        }
    }
}

/// Exact 1D squared Euclidean distance transform (Felzenszwalb-Huttenlocher, 2012) with cell spacing `step_m`.
fn edt_1d_weighted(f: &[f32], out: &mut [f32], v: &mut [usize], z: &mut [f32], step_m: f32) {
    let n = f.len();
    let step2 = step_m * step_m;
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        let fq = f[q];
        let mut s;
        loop {
            let vk = v[k];
            let num = (fq + (q * q) as f32 * step2) - (f[vk] + (vk * vk) as f32 * step2);
            let den = 2.0 * step2 * (q as f32 - vk as f32);
            s = num / den;
            if s <= z[k] && k > 0 {
                k -= 1;
            } else {
                break;
            }
        }
        if s <= z[k] {
            v[0] = q;
            z[0] = f32::NEG_INFINITY;
            z[1] = f32::INFINITY;
            k = 0;
        } else {
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f32::INFINITY;
        }
    }
    k = 0;
    for q in 0..n {
        let qf = q as f32;
        while z[k + 1] < qf {
            k += 1;
        }
        let d = qf - v[k] as f32;
        out[q] = d * d * step2 + f[v[k]];
    }
}

fn edt_2d_meters(grid: &mut [f32], w: usize, h: usize, dx: f32, dz: f32) {
    let max_len = w.max(h);
    let mut f = vec![0.0_f32; max_len];
    let mut out = vec![0.0_f32; max_len];
    let mut v = vec![0usize; max_len];
    let mut z = vec![0.0_f32; max_len + 1];

    // Pass 1: horizontal rows.
    for r in 0..h {
        let row = r * w;
        f[..w].copy_from_slice(&grid[row..row + w]);
        edt_1d_weighted(&f[..w], &mut out[..w], &mut v[..w], &mut z[..=w], dx);
        grid[row..row + w].copy_from_slice(&out[..w]);
    }
    // Pass 2: vertical columns.
    for c in 0..w {
        for r in 0..h {
            f[r] = grid[r * w + c];
        }
        edt_1d_weighted(&f[..h], &mut out[..h], &mut v[..h], &mut z[..=h], dz);
        for r in 0..h {
            grid[r * w + c] = out[r];
        }
    }
}

#[inline]
fn eval_knots(knots: &[[f32; 2]], z: f32) -> f32 {
    if z <= knots[0][0] {
        return knots[0][1];
    }
    for w in knots.windows(2) {
        if z <= w[1][0] {
            let t = smoothstep(w[0][0], w[1][0], z);
            return lerp(w[0][1], w[1][1], t);
        }
    }
    knots[knots.len() - 1][1]
}

/// Channel centerline X coordinate separating Urban (west) and Megalopolis (east).
#[inline]
pub fn channel_center_x(z: f32) -> f32 {
    eval_knots(CHANNEL_CENTER_KNOTS, z)
}

/// Half-width of the bay channel separating Urban and Megalopolis, widening naturally at both mouths.
#[inline]
pub fn channel_half_width(z: f32) -> f32 {
    eval_knots(CHANNEL_HALF_W_KNOTS, z)
}

/// Exact smooth signed land mask (`> 0` land, `< 0` ocean/bay) from the precomputed coastline SDF grid.
#[inline]
pub fn land_mask(x: f32, z: f32) -> f32 {
    let sdf = coast_sdf().sample(x, z);
    let border = (WORLD_HALF_W - BORDER_MARGIN_X_M - x.abs())
        .min(WORLD_HALF_D - BORDER_MARGIN_Z_M - z.abs())
        / BORDER_FADE_M;
    sdf.min(border)
}

/// Return world-space centers of the digitized coastline landmarks shared by `heightfield.rs` and `map_render.rs`.
#[inline]
pub fn landmark_coast_anchors() -> ([f32; 2], [f32; 2], [f32; 2], [f32; 2], [f32; 2]) {
    (
        LIGHTHOUSE_CAPE_XZ,
        OBS_DOME_HEADLAND_XZ,
        STAR_FORT_CENTER_XZ,
        CARNIVAL_PIER_XZ,
        SW_COVE_WATERFALL_XZ,
    )
}

/// Star-shaped 5-bastion signed mask (`> 0` inside fort headland).
pub fn star_bastion_sdf(x: f32, z: f32, cx: f32, cz: f32, inner_r: f32, amp: f32) -> f32 {
    let dx = x - cx;
    let dz = z - cz;
    let dist = (dx * dx + dz * dz).sqrt();
    let ang = dz.atan2(dx);
    let lobe = (1.0 - ((ang * 5.0).sin().abs()).powf(0.65)).clamp(0.0, 1.0);
    let cos5 = ((ang * 5.0).cos() * 0.5 + 0.5).powf(1.35);
    let r = inner_r + amp * (0.65 * cos5 + 0.35 * lobe);
    (r - dist) / (inner_r + amp)
}

/// Classify shoreline geology by district, slope, and headland exposure.
pub fn classify_shore_kind(x: f32, z: f32, district: District, slope: f32) -> ShoreKind {
    let lh_d_sq = (x - LIGHTHOUSE_CAPE_XZ[0]).powi(2) + (z - LIGHTHOUSE_CAPE_XZ[1]).powi(2);
    if lh_d_sq < 130.0 * 130.0 {
        return ShoreKind::Basalt;
    }

    // Dressed granite seawalls along Urban harbor, Megalopolis bayfront, and Historic Fort.
    let ch_x = channel_center_x(z);
    let ch_hw = channel_half_width(z);
    let near_bay = (x - ch_x).abs() < ch_hw + 125.0;
    let fort_d_sq = (x - STAR_FORT_CENTER_XZ[0]).powi(2) + (z - STAR_FORT_CENTER_XZ[1]).powi(2);
    if fort_d_sq < 120.0 * 120.0 {
        return ShoreKind::Seawall;
    }
    if matches!(district, District::Urban | District::Megalopolis) && near_bay {
        return ShoreKind::Seawall;
    }

    // Western Frontier cliffs and steep slopes.
    if district == District::Frontier && (slope > 0.16 || x < -1180.0) {
        return ShoreKind::Cliff;
    }
    if slope > 0.24 {
        return ShoreKind::Cliff;
    }
    ShoreKind::Sand
}

/// Linear interpolation between `a` and `b`.
#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Linear interpolation between RGB triplets `a` and `b`.
#[inline]
pub fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

/// Cubic Hermite smoothstep mapping `edge0..edge1` onto `0..1`.
#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom.abs() < 1e-6 {
        return if x >= edge0 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Deterministic integer coordinate hash in `[0, 1]`.
#[inline]
pub fn hash2i(x: i32, y: i32) -> f32 {
    let mut n = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^= n >> 16;
    ((n as u32) as f32) / (u32::MAX as f32)
}

/// Smooth 2D value noise in `[0, 1]`.
pub fn value_noise2(x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - x.floor();
    let fy = y - y.floor();
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2i(ix, iy);
    let b = hash2i(ix + 1, iy);
    let c = hash2i(ix, iy + 1);
    let d = hash2i(ix + 1, iy + 1);
    lerp(lerp(a, b, ux), lerp(c, d, ux), uy)
}

/// Multi-octave fractional Brownian motion noise in `[0, 1]`.
pub fn fbm2(x: f32, y: f32, octaves: usize) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for _ in 0..octaves {
        sum += value_noise2(x * freq, y * freq) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm.max(1e-6)
}

/// Ridged multi-octave noise in `[0, 1]` suited for mountain crests and crags.
pub fn ridged_fbm(x: f32, y: f32, octaves: usize) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for _ in 0..octaves {
        let n = value_noise2(x * freq, y * freq) * 2.0 - 1.0;
        let r = 1.0 - n.abs();
        sum += r * r * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.1;
    }
    sum / norm.max(1e-6)
}

/// Squared distance from `(x, z)` to segment `a -> b`.
#[inline]
pub fn segment_dist_sq(a: [f32; 2], b: [f32; 2], x: f32, z: f32) -> f32 {
    let abx = b[0] - a[0];
    let abz = b[1] - a[1];
    let apx = x - a[0];
    let apz = z - a[1];
    let ab_len_sq = (abx * abx + abz * abz).max(0.0001);
    let t = ((apx * abx + apz * abz) / ab_len_sq).clamp(0.0, 1.0);
    let dx = x - (a[0] + abx * t);
    let dz = z - (a[1] + abz * t);
    dx * dx + dz * dz
}

/// Distance from `(x, z)` to segment `a -> b`.
#[inline]
pub fn segment_dist(a: [f32; 2], b: [f32; 2], x: f32, z: f32) -> f32 {
    segment_dist_sq(a, b, x, z).sqrt()
}

/// Squared minimum distance from `(x, z)` to an open or closed polyline.
pub fn polyline_dist_sq(pts: &[[f32; 2]], x: f32, z: f32, closed: bool) -> f32 {
    if pts.len() < 2 {
        return f32::MAX;
    }
    let mut best = f32::MAX;
    let count = if closed { pts.len() } else { pts.len() - 1 };
    for i in 0..count {
        let d_sq = segment_dist_sq(pts[i], pts[(i + 1) % pts.len()], x, z);
        if d_sq < best {
            best = d_sq;
        }
    }
    best
}

/// Minimum distance from `(x, z)` to an open or closed polyline.
#[inline]
pub fn polyline_dist(pts: &[[f32; 2]], x: f32, z: f32, closed: bool) -> f32 {
    polyline_dist_sq(pts, x, z, closed).sqrt()
}

/// Total perimeter length of a closed polyline in meters.
pub fn closed_polyline_len(pts: &[[f32; 2]]) -> f32 {
    let mut len = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        len += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    len
}

/// Total arc length of an open polyline in meters.
pub fn open_polyline_len(pts: &[[f32; 2]]) -> f32 {
    let mut len = 0.0;
    for w in pts.windows(2) {
        len += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
    }
    len
}

/// Evaluate a centripetal Catmull-Rom spline segment (`alpha = 0.5`, Barry-Goldman) for `t ∈ [0, 1]`.
pub fn catmull_rom_point(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    t: f32,
) -> [f32; 2] {
    let tj = |ti: f32, a: [f32; 2], b: [f32; 2]| -> f32 {
        ti + (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-3).sqrt()
    };
    let t0 = 0.0_f32;
    let t1 = tj(t0, p0, p1);
    let t2 = tj(t1, p1, p2);
    let t3 = tj(t2, p2, p3);
    let u = lerp(t1, t2, t.clamp(0.0, 1.0));

    let lerp2 = |a: [f32; 2], b: [f32; 2], ta: f32, tb: f32| -> [f32; 2] {
        let denom = (tb - ta).max(1e-5);
        let w = (u - ta) / denom;
        [lerp(a[0], b[0], w), lerp(a[1], b[1], w)]
    };

    let a1 = lerp2(p0, p1, t0, t1);
    let a2 = lerp2(p1, p2, t1, t2);
    let a3 = lerp2(p2, p3, t2, t3);
    let b1 = lerp2(a1, a2, t0, t2);
    let b2 = lerp2(a2, a3, t1, t3);
    lerp2(b1, b2, t1, t2)
}

/// Resample an open or closed control polyline using centripetal Catmull-Rom subdivision.
pub fn catmull_rom_resample(
    pts: &[[f32; 2]],
    subdivs_per_seg: usize,
    closed: bool,
) -> Vec<[f32; 2]> {
    let n = pts.len();
    if n < 2 || subdivs_per_seg == 0 {
        return pts.to_vec();
    }
    let seg_count = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(seg_count * subdivs_per_seg + usize::from(!closed));
    for i in 0..seg_count {
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        let p0 = if closed {
            pts[(i + n - 1) % n]
        } else if i == 0 {
            [2.0 * p1[0] - p2[0], 2.0 * p1[1] - p2[1]]
        } else {
            pts[i - 1]
        };
        let p3 = if closed {
            pts[(i + 2) % n]
        } else if i + 2 >= n {
            [2.0 * p2[0] - p1[0], 2.0 * p2[1] - p1[1]]
        } else {
            pts[i + 2]
        };
        for s in 0..subdivs_per_seg {
            let t = s as f32 / subdivs_per_seg as f32;
            out.push(catmull_rom_point(p0, p1, p2, p3, t));
        }
    }
    if !closed {
        out.push(pts[n - 1]);
    }
    out
}
