//! Pure-Rust seamless tileable stylized PBR texture synthesis (Godot-free).
//!
//! Generates deterministic `512x512` tileable albedo (`RGBA8`), OpenGL tangent-space normal
//! (`RGBA8`), and roughness (`RGBA8` grayscale) maps tuned for a sunlit storybook diorama
//! aesthetic: crisp tactile surface separation (matte clay/stucco/brick/shingles vs satin wood vs
//! glossy glazed ceramics/marble/glass), beveled profiles with subtle crevice AO, and zero harsh
//! speckle or plastic glare.

use std::f32::consts::TAU;

/// Default resolution in pixels for baked world PBR textures.
pub const PBR_TEX_SIZE_PX: u32 = 512;

/// Complete seamlessly-tileable PBR texture set ready for upload to Godot `ImageTexture`s.
#[derive(Debug, Clone)]
pub struct PbrTextureSet {
    pub width: u32,
    pub height: u32,
    pub albedo_rgba: Vec<u8>,
    pub normal_rgba: Vec<u8>,
    pub roughness_rgba: Vec<u8>,
}

/// Packed `256x256 RGBA8` terrain detail maps (`RGB = tangent normal`, `A = height`) for `terrain.gdshader`.
#[derive(Debug, Clone)]
pub struct TerrainDetailMaps {
    pub width: u32,
    pub height: u32,
    /// Soft painterly clay-turf tufts and rounded clover cushions.
    pub organic_rgba: Vec<u8>,
    /// Softly rounded sculpted rock swells and gentle strata.
    pub rock_rgba: Vec<u8>,
    /// Smoothly rounded river pebbles and warm plaza pavers.
    pub pave_rgba: Vec<u8>,
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let d = edge1 - edge0;
    if d.abs() < 1e-6 {
        return if x >= edge0 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / d).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[inline]
fn hash_periodic(ix: i32, iy: i32, period_x: i32, period_y: i32, seed: u32) -> f32 {
    let wx = ix.rem_euclid(period_x.max(1));
    let wy = iy.rem_euclid(period_y.max(1));
    let mut h = (wx as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((wy as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h as f32) / (u32::MAX as f32)
}

/// Tileable 2D value noise over `[0, 1)^2` repeating every `(freq_x, freq_y)` cells.
fn tile_value_noise(u: f32, v: f32, freq_x: i32, freq_y: i32, seed: u32) -> f32 {
    let px = u * freq_x as f32;
    let py = v * freq_y as f32;
    let ix = px.floor() as i32;
    let iy = py.floor() as i32;
    let fx = px - ix as f32;
    let fy = py - iy as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash_periodic(ix, iy, freq_x, freq_y, seed);
    let b = hash_periodic(ix + 1, iy, freq_x, freq_y, seed);
    let c = hash_periodic(ix, iy + 1, freq_x, freq_y, seed);
    let d = hash_periodic(ix + 1, iy + 1, freq_x, freq_y, seed);
    lerp(lerp(a, b, sx), lerp(c, d, sx), sy)
}

/// Multi-octave tileable fBM in `[0, 1]` with strictly integer frequency doublings so edges wrap cleanly.
fn tile_fbm(u: f32, v: f32, base_fx: i32, base_fy: i32, octaves: usize, seed: u32) -> f32 {
    let mut sum = 0.0_f32;
    let mut norm = 0.0_f32;
    let mut amp = 0.5_f32;
    let mut fx = base_fx.max(1);
    let mut fy = base_fy.max(1);
    for oct in 0..octaves {
        sum += tile_value_noise(u, v, fx, fy, seed.wrapping_add(oct as u32 * 97)) * amp;
        norm += amp;
        amp *= 0.5;
        fx *= 2;
        fy *= 2;
    }
    sum / norm.max(1e-6)
}

/// Tileable Worley/Voronoi cell query returning `(f1_dist, edge_dist, cell_hash)` over `[0, 1)^2`.
fn tile_worley(u: f32, v: f32, cells_x: i32, cells_y: i32, jitter: f32, seed: u32) -> (f32, f32, f32) {
    let cx = cells_x.max(1);
    let cy = cells_y.max(1);
    let px = u * cx as f32;
    let py = v * cy as f32;
    let ix = px.floor() as i32;
    let iy = py.floor() as i32;

    let mut f1 = f32::MAX;
    let mut f2 = f32::MAX;
    let mut best_hash = 0.0_f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let nx = ix + dx;
            let ny = iy + dy;
            let rx = hash_periodic(nx, ny, cx, cy, seed);
            let ry = hash_periodic(nx, ny, cx, cy, seed.wrapping_add(31));
            let feat_x = nx as f32 + 0.5 + (rx - 0.5) * jitter;
            let feat_y = ny as f32 + 0.5 + (ry - 0.5) * jitter;
            let d = (feat_x - px).hypot(feat_y - py);
            if d < f1 {
                f2 = f1;
                f1 = d;
                best_hash = hash_periodic(nx, ny, cx, cy, seed.wrapping_add(73));
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, (f2 - f1).max(0.0), best_hash)
}

/// Derive a seamless OpenGL tangent-space normal map (`RGBA8`, `+X` right, `+Y` up in texture space)
/// from a periodic scalar heightfield via a 3x3 Sobel gradient kernel.
fn heightfield_to_normal_rgba(heights: &[f32], w: u32, h: u32, strength: f32) -> Vec<u8> {
    let wi = w as isize;
    let hi = h as isize;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    let sample = |x: isize, y: isize| -> f32 {
        let wx = x.rem_euclid(wi) as usize;
        let wy = y.rem_euclid(hi) as usize;
        heights[wy * w as usize + wx]
    };

    for y in 0..hi {
        for x in 0..wi {
            let tl = sample(x - 1, y - 1);
            let tc = sample(x, y - 1);
            let tr = sample(x + 1, y - 1);
            let ml = sample(x - 1, y);
            let mr = sample(x + 1, y);
            let bl = sample(x - 1, y + 1);
            let bc = sample(x, y + 1);
            let br = sample(x + 1, y + 1);

            let dh_dx = ((tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl)) * 0.25;
            let dh_dy = ((bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr)) * 0.25;

            // OpenGL / Godot tangent-space convention: +X = +U (right), +Y = -V (up on texture).
            let nx = -dh_dx * strength;
            let ny = dh_dy * strength;
            let nz = 1.0_f32;
            let inv_len = (nx * nx + ny * ny + nz * nz).sqrt().recip();
            out.push(to_u8(nx * inv_len * 0.5 + 0.5));
            out.push(to_u8(ny * inv_len * 0.5 + 0.5));
            out.push(to_u8(nz * inv_len * 0.5 + 0.5));
            out.push(255);
        }
    }
    out
}

/// Pack a seamless normal map + scalar heightfield into one `RGBA8` terrain detail map (`RGB=normal`, `A=height`).
fn pack_detail_normal_height(heights: &[f32], w: u32, h: u32, strength: f32) -> Vec<u8> {
    let mut rgba = heightfield_to_normal_rgba(heights, w, h, strength);
    for (i, &ht) in heights.iter().enumerate() {
        rgba[i * 4 + 3] = to_u8(ht);
    }
    rgba
}

fn build_pbr_from_fn<F>(size: u32, normal_strength: f32, mut eval: F) -> PbrTextureSet
where
    F: FnMut(f32, f32) -> ([f32; 3], f32, f32),
{
    let n = (size * size) as usize;
    let mut albedo_rgba = Vec::with_capacity(n * 4);
    let mut roughness_rgba = Vec::with_capacity(n * 4);
    let mut heights = Vec::with_capacity(n);
    let inv = 1.0 / size as f32;

    for y in 0..size {
        let v = (y as f32 + 0.5) * inv;
        for x in 0..size {
            let u = (x as f32 + 0.5) * inv;
            let (col, height, rough) = eval(u, v);
            albedo_rgba.push(to_u8(col[0]));
            albedo_rgba.push(to_u8(col[1]));
            albedo_rgba.push(to_u8(col[2]));
            albedo_rgba.push(255);

            let r8 = to_u8(rough);
            roughness_rgba.extend_from_slice(&[r8, r8, r8, 255]);
            heights.push(height.clamp(0.0, 1.0));
        }
    }

    let normal_rgba = heightfield_to_normal_rgba(&heights, size, size, normal_strength);
    PbrTextureSet {
        width: size,
        height: size,
        albedo_rgba,
        normal_rgba,
        roughness_rgba,
    }
}

/// Generate the 3 tileable `512x512` tactile normal+height detail textures for `terrain.gdshader`.
pub fn gen_terrain_detail_maps(size: u32) -> TerrainDetailMaps {
    let n = (size * size) as usize;
    let inv = 1.0 / size as f32;
    let mut h_org = Vec::with_capacity(n);
    let mut h_rock = Vec::with_capacity(n);
    let mut h_pave = Vec::with_capacity(n);

    for y in 0..size {
        let v = (y as f32 + 0.5) * inv;
        for x in 0..size {
            let u = (x as f32 + 0.5) * inv;

            // Organic: painterly clay-turf swells, soft rounded clover tufts, and fine turf tooth.
            let turf_macro = tile_fbm(u, v, 3, 3, 3, 101);
            let (tf1, _, tuft_id) = tile_worley(u, v, 10, 10, 0.80, 109);
            let tuft_dome = (1.0 - (tf1 / 0.60).clamp(0.0, 1.0).powi(2)).sqrt();
            let soft_brush = tile_fbm(u, v, 10, 10, 3, 127);
            let blade_tooth = tile_value_noise(u, v, 40, 40, 139);
            let org = 0.20
                + turf_macro * 0.28
                + tuft_dome * (0.24 + tuft_id * 0.08)
                + soft_brush * 0.14
                + blade_tooth * 0.08;
            h_org.push(org.clamp(0.0, 1.0));

            // Rock: angular warped stone ledges, strata steps, and fractured micro-relief.
            let warp = (tile_fbm(u, v, 3, 3, 2, 207) - 0.5) * 0.10;
            let (rf1, redge, rcell) = tile_worley((u + warp).rem_euclid(1.0), v, 6, 5, 0.78, 211);
            let crack_seam = smoothstep(0.0, 0.20, redge);
            let facet = (1.0 - (rf1 / 0.76).clamp(0.0, 1.0).powi(2)).sqrt();
            let strata_raw = tile_fbm(u, (v + warp * 0.6).rem_euclid(1.0), 4, 10, 3, 223);
            let strata_step = (strata_raw * 5.0).floor() / 5.0 * 0.35 + strata_raw * 0.65;
            let grit = tile_fbm(u, v, 24, 24, 2, 239);
            let rock = 0.14
                + facet * (0.34 + 0.10 * rcell) * (0.35 + 0.65 * crack_seam)
                + strata_step * 0.30
                + grit * 0.12;
            h_rock.push(rock.clamp(0.0, 1.0));

            // Pave / ballast: crisply beveled rounded river pebbles with deeper recessed mortar beds.
            let (pf1, pedge, pid) = tile_worley(u, v, 10, 10, 0.76, 307);
            let p_dome = (1.0 - (pf1 / 0.58).clamp(0.0, 1.0).powi(2)).sqrt();
            let p_mask = smoothstep(0.02, 0.24, pedge);
            let bed = tile_fbm(u, v, 8, 8, 2, 331);
            let grain = tile_value_noise(u, v, 36, 36, 349);
            let pave = 0.12 + p_dome * p_mask * (0.56 + 0.16 * pid) + bed * 0.12 + grain * 0.06;
            h_pave.push(pave.clamp(0.0, 1.0));
        }
    }

    TerrainDetailMaps {
        width: size,
        height: size,
        organic_rgba: pack_detail_normal_height(&h_org, size, size, 1.9),
        rock_rgba: pack_detail_normal_height(&h_rock, size, size, 2.7),
        pave_rgba: pack_detail_normal_height(&h_pave, size, size, 2.4),
    }
}

/// Crisp warm-charcoal weathered road asphalt with fine compacted aggregate and subtle tire wear.
pub fn gen_asphalt_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.2, |u, v| {
        let macro_wear = tile_fbm(u, v, 4, 4, 3, 401);
        let mid_patch = tile_fbm(u, v, 12, 12, 3, 419);
        let aggregate = tile_value_noise(u, v, 48, 48, 431);
        let fine_grit = tile_value_noise(u, v, 96, 96, 457);
        let sheen = smoothstep(0.32, 0.72, tile_fbm(u, v, 3, 3, 2, 443));
        let sparkle = smoothstep(0.88, 0.99, fine_grit) * 0.05;

        let lum = (macro_wear - 0.5) * 0.036
            + (mid_patch - 0.5) * 0.032
            + (aggregate - 0.5) * 0.038
            + (fine_grit - 0.5) * 0.024
            + sparkle;
        let col = [
            0.228 + lum * 1.01,
            0.222 + lum,
            0.218 + lum * 0.98,
        ];
        let height = 0.24 + macro_wear * 0.16 + mid_patch * 0.22 + aggregate * 0.24 + fine_grit * 0.14;
        // Worn tar patches catch soft low-angle sheen (~0.76) while coarse stone grit stays matte (~0.94).
        let rough = lerp(0.93, 0.76, sheen * 0.75) + (0.5 - aggregate) * 0.06;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.75, 0.95))
    })
}

/// Rich terracotta-russet running-bond clay bricks with crisp bevels, kiln variation & mortar AO.
pub fn gen_brick_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.8, |u, v| {
        let rows = 12.0_f32;
        let cols = 6.0_f32;
        let row_i = (v * rows).floor() as i32;
        let stagger = if row_i % 2 == 0 { 0.0 } else { 0.5 };
        let bu = (u * cols + stagger).rem_euclid(cols);
        let col_i = bu.floor() as i32;
        let fu = bu.fract() - 0.5;
        let fv = (v * rows).fract() - 0.5;

        // Crisp beveled rounded-rectangle bricks with recessed sandy mortar grooves.
        let r_x = (fu.abs() - 0.39).max(0.0) / 0.085;
        let r_y = (fv.abs() - 0.31).max(0.0) / 0.14;
        let corner_d = (r_x * r_x + r_y * r_y).sqrt();
        let brick_mask = 1.0 - smoothstep(0.55, 0.96, corner_d);
        let cushion = (1.0 - (corner_d / 0.96).clamp(0.0, 1.0).powi(2)).sqrt();
        let edge_ao = lerp(0.74, 1.0, smoothstep(0.98, 0.42, corner_d));

        let clay = tile_fbm(u, v, 8, 8, 3, 503);
        let sand = tile_value_noise(u, v, 64, 64, 557);
        let bh = hash_periodic(col_i, row_i, 6, 12, 521);
        let bh2 = hash_periodic(col_i, row_i, 6, 12, 541);
        let soot = smoothstep(0.80, 0.98, hash_periodic(col_i, row_i, 6, 12, 569)) * 0.16;

        let brick_col = [
            (0.70 + (bh - 0.5) * 0.16 + (clay - 0.5) * 0.06 + (sand - 0.5) * 0.03 - soot) * edge_ao,
            (0.36 + (bh2 - 0.5) * 0.11 + (clay - 0.5) * 0.045 + (sand - 0.5) * 0.025 - soot * 0.7) * edge_ao,
            (0.24 + (bh2 - 0.5) * 0.07 + (clay - 0.5) * 0.032 + (sand - 0.5) * 0.02 - soot * 0.5) * edge_ao,
        ];
        let mortar_col = [
            0.49 + (clay - 0.5) * 0.04 + (sand - 0.5) * 0.04,
            0.43 + (clay - 0.5) * 0.035 + (sand - 0.5) * 0.035,
            0.37 + (clay - 0.5) * 0.03 + (sand - 0.5) * 0.03,
        ];
        let col = [
            lerp(mortar_col[0], brick_col[0], brick_mask),
            lerp(mortar_col[1], brick_col[1], brick_mask),
            lerp(mortar_col[2], brick_col[2], brick_mask),
        ];
        let height = lerp(
            0.09 + sand * 0.05 + clay * 0.04,
            0.54 + cushion * 0.30 + (clay - 0.5) * 0.07 + sand * 0.05 + bh * 0.04,
            brick_mask,
        );
        let rough = lerp(
            0.94 + (0.5 - sand) * 0.03,
            0.73 + (1.0 - cushion) * 0.08 + (1.0 - bh) * 0.06 + (0.5 - sand) * 0.04,
            brick_mask,
        );
        (col, height.clamp(0.0, 1.0), rough.clamp(0.70, 0.96))
    })
}

/// Varied warm travertine & sandstone plaza pavers with recessed mortar AO and worn tops.
pub fn gen_cobble_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.3, |u, v| {
        let rows = 6.0_f32;
        let cols = 4.0_f32;
        let warp_u = (tile_fbm(u, v, 3, 3, 2, 601) - 0.5) * 0.032;
        let warp_v = (tile_fbm(u, v, 3, 3, 2, 607) - 0.5) * 0.028;
        let bv = (v * rows + warp_v).rem_euclid(rows);
        let r_i = bv.floor() as i32;
        let stagger = if r_i % 2 == 0 { 0.0 } else { 0.5 };
        let bu = (u * cols + stagger + warp_u).rem_euclid(cols);
        let col_i = bu.floor() as i32;
        let fu = bu.fract() - 0.5;
        let fv = bv.fract() - 0.5;

        let corner_r = 0.135_f32;
        let half_x = 0.452_f32 - corner_r;
        let half_y = 0.440_f32 - corner_r;
        let qx = fu.abs() - half_x;
        let qy = fv.abs() - half_y;
        let outside = qx.max(0.0).hypot(qy.max(0.0));
        let inside = qx.max(qy).min(0.0);
        let sd = outside + inside - corner_r;

        let stone_mask = 1.0 - smoothstep(-0.032, 0.024, sd);
        let dome_t = smoothstep(0.024, -0.18, sd);
        let edge_ao = lerp(0.76, 1.0, smoothstep(0.024, -0.095, sd));

        let sh = hash_periodic(col_i, r_i, 4, 6, 617);
        let warm = hash_periodic(col_i, r_i, 4, 6, 631);
        let clay = tile_fbm(u, v, 7, 7, 3, 643);
        let grain = tile_value_noise(u, v, 56, 56, 659);

        // Varied neutral-warm limestone/sandstone palette (less flat pinkish-beige uniformity).
        let cool_stone = [0.58, 0.55, 0.49];
        let warm_stone = [0.71, 0.62, 0.50];
        let sun_stone = [0.80, 0.72, 0.58];
        let mut stone_col = [
            lerp(cool_stone[0], warm_stone[0], sh),
            lerp(cool_stone[1], warm_stone[1], sh),
            lerp(cool_stone[2], warm_stone[2], sh),
        ];
        let hi_w = smoothstep(0.45, 0.92, warm) * 0.68;
        stone_col[0] = (lerp(stone_col[0], sun_stone[0], hi_w) + (clay - 0.5) * 0.05 + (grain - 0.5) * 0.026) * edge_ao;
        stone_col[1] = (lerp(stone_col[1], sun_stone[1], hi_w) + (clay - 0.5) * 0.045 + (grain - 0.5) * 0.024) * edge_ao;
        stone_col[2] = (lerp(stone_col[2], sun_stone[2], hi_w) + (clay - 0.5) * 0.04 + (grain - 0.5) * 0.022) * edge_ao;

        let joint_col = [
            0.39 + (clay - 0.5) * 0.04 + (grain - 0.5) * 0.025,
            0.36 + (clay - 0.5) * 0.035 + (grain - 0.5) * 0.025,
            0.30 + (clay - 0.5) * 0.03 + (grain - 0.5) * 0.02,
        ];
        let col = [
            lerp(joint_col[0], stone_col[0], stone_mask),
            lerp(joint_col[1], stone_col[1], stone_mask),
            lerp(joint_col[2], stone_col[2], stone_mask),
        ];
        let height = lerp(0.10 + grain * 0.05, 0.58 + dome_t * 0.28 + sh * 0.06 + (grain - 0.5) * 0.04, stone_mask);
        let rough = lerp(0.94, 0.72 + (1.0 - dome_t) * 0.09 + (1.0 - sh) * 0.06, stone_mask);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.70, 0.95))
    })
}

/// Clean brushed-concrete sidewalk slabs and curbs with recessed joint AO and fine aggregate.
pub fn gen_sidewalk_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.7, |u, v| {
        let tiles = 2.0_f32;
        let tu = (u * tiles).fract();
        let tv = (v * tiles).fract();
        let edge = tu.min(1.0 - tu).min(tv.min(1.0 - tv));
        let slab = smoothstep(0.015, 0.052, edge);
        let edge_ao = lerp(0.80, 1.0, smoothstep(0.015, 0.095, edge));

        let tx = (u * tiles).floor() as i32;
        let ty = (v * tiles).floor() as i32;
        let slab_tone = (hash_periodic(tx, ty, 2, 2, 701) - 0.5) * 0.06;
        let trowel = tile_fbm(u, v, 5, 5, 3, 719);
        let wash = tile_fbm(u, v, 10, 10, 2, 733);
        let broom = tile_value_noise(u, v, 8, 64, 743);
        let speck = tile_value_noise(u, v, 64, 64, 757);

        let base = (0.69 + slab_tone + (trowel - 0.5) * 0.042 + (wash - 0.5) * 0.028 + (broom - 0.5) * 0.016 + (speck - 0.5) * 0.022)
            * edge_ao;
        let slab_col = [base, base * 0.975, base * 0.928];
        let joint_col = [0.39 + (speck - 0.5) * 0.04, 0.37 + (speck - 0.5) * 0.04, 0.34 + (speck - 0.5) * 0.03];
        let col = [
            lerp(joint_col[0], slab_col[0], slab),
            lerp(joint_col[1], slab_col[1], slab),
            lerp(joint_col[2], slab_col[2], slab),
        ];
        let height = lerp(0.14 + speck * 0.05, 0.78 + (trowel - 0.5) * 0.08 + (broom - 0.5) * 0.05 + (speck - 0.5) * 0.04, slab);
        let rough = lerp(0.92, 0.78 + (1.0 - trowel) * 0.09 + (0.5 - speck) * 0.04, slab);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.76, 0.94))
    })
}

/// Dressed granite seawall and pier ashlar blocks with deep mortar AO and chisel micro-tooth.
pub fn gen_granite_seawall_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.2, |u, v| {
        let rows = 4.0_f32;
        let cols = 2.0_f32;
        let row_i = (v * rows).floor() as i32;
        let stagger = if row_i % 2 == 0 { 0.0 } else { 0.5 };
        let bu = (u * cols + stagger).rem_euclid(cols);
        let col_i = bu.floor() as i32;
        let fu = bu.fract();
        let fv = (v * rows).fract();

        let bevel_u = smoothstep(0.020, 0.075, fu.min(1.0 - fu));
        let bevel_v = smoothstep(0.035, 0.11, fv.min(1.0 - fv));
        let block = bevel_u * bevel_v;
        let edge_ao = lerp(0.78, 1.0, smoothstep(0.02, 0.12, fu.min(1.0 - fu).min(fv.min(1.0 - fv))));

        let bh = hash_periodic(col_i, row_i, 2, 4, 809);
        let clay = tile_fbm(u, v, 7, 7, 3, 821);
        let chisel = tile_value_noise(u, v, 48, 48, 839);
        let b_tone = (0.61 + (bh - 0.5) * 0.12 + (clay - 0.5) * 0.06 + (chisel - 0.5) * 0.035) * edge_ao;
        let block_col = [b_tone, b_tone * 0.985, b_tone * 0.94];
        let mortar_col = [0.34 + clay * 0.04, 0.34 + clay * 0.04, 0.31 + clay * 0.03];
        let col = [
            lerp(mortar_col[0], block_col[0], block),
            lerp(mortar_col[1], block_col[1], block),
            lerp(mortar_col[2], block_col[2], block),
        ];
        let height = lerp(0.12 + chisel * 0.04, 0.74 + bh * 0.08 + (clay - 0.5) * 0.10 + (chisel - 0.5) * 0.05, block);
        let rough = lerp(0.92, 0.76 + (1.0 - clay) * 0.10 + (0.5 - chisel) * 0.04, block);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.74, 0.93))
    })
}

/// Smooth rounded clay pebble aggregate (warm rail ballast, gravel trails, highway shoulders).
pub fn gen_aggregate_pbr(
    size: u32,
    base: [f32; 3],
    variance: f32,
    pebble_cells: i32,
    rough_base: f32,
    seed: u32,
) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.6, |u, v| {
        let cells = pebble_cells.clamp(6, 18);
        let (f1, edge, cid) = tile_worley(u, v, cells, cells, 0.78, seed);
        let (f1_sub, edge2, cid2) = tile_worley(u, v, cells + 4, cells + 4, 0.82, seed + 59);
        let dust = tile_fbm(u, v, 5, 5, 2, seed + 113);

        let dome1 = (1.0 - (f1 / 0.60).clamp(0.0, 1.0).powi(2)).sqrt() * smoothstep(0.0, 0.30, edge);
        let dome2 = (1.0 - (f1_sub / 0.60).clamp(0.0, 1.0).powi(2)).sqrt() * smoothstep(0.0, 0.28, edge2);
        let pebble = dome1.max(dome2 * 0.74);
        let delta = ((cid - 0.5) * 0.65 + (cid2 - 0.5) * 0.25 + (dust - 0.5) * 0.28) * variance;
        let bed_shade = lerp(0.72, 1.06, pebble);
        let col = [
            ((base[0] + delta) * bed_shade).clamp(0.0, 1.0),
            ((base[1] + delta * 0.94) * bed_shade).clamp(0.0, 1.0),
            ((base[2] + delta * 0.85) * bed_shade).clamp(0.0, 1.0),
        ];
        let height = (0.14 + pebble * 0.70 + dust * 0.12).clamp(0.0, 1.0);
        let rough = (rough_base - 0.04 + (1.0 - pebble) * 0.06 - (cid - 0.5) * 0.03).clamp(0.78, 0.90);
        (col, height, rough)
    })
}

/// Stylized painted/carved wood planks with crisp bevels, seam AO, and rich wood grain.
pub fn gen_wood_planks_pbr(size: u32, base: [f32; 3], seam: [f32; 3], horizontal: bool, seed: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.8, |u, v| {
        let (along, across) = if horizontal { (u, v) } else { (v, u) };
        let planks = 6.0_f32;
        let plank_i = (across * planks).floor() as i32;
        let fa = (across * planks).fract();
        let edge_a = fa.min(1.0 - fa);
        let bevel = smoothstep(0.028, 0.095, edge_a);
        let seam_ao = lerp(0.76, 1.0, smoothstep(0.028, 0.14, edge_a));

        let ph = hash_periodic(plank_i, 0, 6, 1, seed);
        let grain_warp = tile_fbm(along, across, 2, 8, 2, seed + 17) * 0.26;
        let rings = ((across * 14.0 + grain_warp * 4.2 + ph * 6.0) * TAU).sin() * 0.5 + 0.5;
        let brush = tile_fbm(along, across, 4, 16, 3, seed + 37);
        let pores = tile_value_noise(along, across, 8, 56, seed + 53);
        let shade = (0.89 + (ph - 0.5) * 0.16 + (rings - 0.5) * 0.12 + (brush - 0.5) * 0.08 + (pores - 0.5) * 0.04)
            * seam_ao;

        let wood_col = [base[0] * shade, base[1] * shade, base[2] * shade];
        let dark_seam = [seam[0] * 0.85, seam[1] * 0.85, seam[2] * 0.85];
        let col = [
            lerp(dark_seam[0], wood_col[0], bevel),
            lerp(dark_seam[1], wood_col[1], bevel),
            lerp(dark_seam[2], wood_col[2], bevel),
        ];
        let height = lerp(0.14, 0.70 + rings * 0.14 + brush * 0.10 + pores * 0.04, bevel);
        let rough = lerp(0.92, 0.70 + (1.0 - rings) * 0.10 + (1.0 - pores) * 0.04, bevel);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.68, 0.94))
    })
}

/// Neutral tintable carved walnut tree bark & timber with crisp ridge-to-fissure AO (`Bark`, `TrunkBrown`, `WoodLog`, `RailTie`).
pub fn gen_tree_bark_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.0, |u, v| {
        let warp = (tile_fbm(u, v, 3, 4, 2, 907) - 0.5) * 0.10;
        let flute = tile_fbm((u + warp).rem_euclid(1.0), v, 10, 4, 3, 919);
        let ridge = smoothstep(0.16, 0.80, flute);
        let soft_grain = tile_fbm(u, v, 8, 6, 3, 937);
        let fissure_ao = lerp(0.66, 1.0, ridge);
        let lum = (0.94 + (soft_grain - 0.5) * 0.10) * fissure_ao;
        let col = [lum, lum * 0.972, lum * 0.928];
        let height = (0.14 + ridge * 0.64 + soft_grain * 0.18).clamp(0.0, 1.0);
        let rough = lerp(0.94, 0.78, ridge);
        (col, height, rough.clamp(0.76, 0.95))
    })
}

/// Neutral tintable tactile limewash stucco with trowel swells and fine sand tooth (`CreamWall`, pastels).
pub fn gen_plaster_stucco_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.1, |u, v| {
        let trowel = tile_fbm(u, v, 4, 4, 3, 1009);
        let wash = tile_fbm(u, v, 8, 8, 3, 1021);
        let sand = tile_value_noise(u, v, 56, 56, 1039);
        let warmth = (wash - 0.5) * 0.036;
        let lum = 0.94 + (trowel - 0.5) * 0.08 + (wash - 0.5) * 0.045 + (sand - 0.5) * 0.025;
        let col = [
            (lum + warmth).clamp(0.0, 1.0),
            lum.clamp(0.0, 1.0),
            (lum - warmth * 0.85).clamp(0.0, 1.0),
        ];
        let height = 0.28 + trowel * 0.36 + wash * 0.20 + sand * 0.16;
        let rough = 0.85 + (1.0 - trowel) * 0.065 + (0.5 - sand) * 0.03;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.84, 0.94))
    })
}

/// Neutral tintable chunky matte terracotta barrel-tile courses with deep overlap shadow AO (`RoofRed`, `RoofSlate`).
pub fn gen_roof_shingles_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.5, |u, v| {
        let rows = 5.0_f32;
        let cols = 6.0_f32;
        let row_i = (v * rows).floor() as i32;
        let col_i = (u * cols).floor() as i32;
        let fu = (u * cols).fract();
        let fv = (v * rows).fract();

        // Convex matte clay barrel tiles with crisp shadowed overlapping nose lip (zero glare hotspot).
        let arch_x = ((fu - 0.5) * 2.0).clamp(-1.0, 1.0);
        let barrel = (1.0 - arch_x * arch_x).sqrt();
        let groove = smoothstep(0.0, 0.14, fu.min(1.0 - fu));
        let nose_lip = smoothstep(0.0, 0.20, fv);
        let overlap_slope = lerp(0.76, 1.0, fv);

        let th = hash_periodic(col_i, row_i, 6, 5, 1103);
        let warm_h = hash_periodic(col_i, row_i, 6, 5, 1117);
        let clay = tile_fbm(u, v, 6, 6, 3, 1129);
        let grit = tile_value_noise(u, v, 48, 48, 1151);

        let warmth = (warm_h - 0.5) * 0.08;
        let shade = (0.84 + (th - 0.5) * 0.16 + (clay - 0.5) * 0.06 + (grit - 0.5) * 0.03)
            * lerp(0.58, 0.99, barrel * 0.78 + 0.22)
            * lerp(0.56, 1.0, nose_lip);
        let col = [
            (shade + warmth).clamp(0.0, 1.0),
            (shade + warmth * 0.35).clamp(0.0, 1.0),
            (shade - warmth * 0.55).clamp(0.0, 1.0),
        ];
        let height = 0.10 + barrel * groove * (0.48 + 0.34 * overlap_slope) * (0.52 + 0.48 * nose_lip) + grit * 0.04;
        // True matte kiln-baked clay so steep roof faces never blow into white glare stripes.
        let rough = 0.86 + (1.0 - barrel) * 0.05 + (1.0 - th) * 0.03 + (0.5 - grit) * 0.02;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.84, 0.95))
    })
}

/// Neutral tintable dressed ashlar cut stone blocks with recessed mortar AO (`Stone`, `StoneDark`).
pub fn gen_dressed_stone_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.9, |u, v| {
        let rows = 4.0_f32;
        let cols = 2.0_f32;
        let row_i = (v * rows).floor() as i32;
        let stagger = if row_i % 2 == 0 { 0.0 } else { 0.5 };
        let bu = (u * cols + stagger).rem_euclid(cols);
        let col_i = bu.floor() as i32;
        let fu = bu.fract();
        let fv = (v * rows).fract();

        let edge_min = fu.min(1.0 - fu).min(fv.min(1.0 - fv));
        let block = smoothstep(0.018, 0.068, fu.min(1.0 - fu)) * smoothstep(0.030, 0.10, fv.min(1.0 - fv));
        let edge_ao = lerp(0.76, 1.0, smoothstep(0.018, 0.12, edge_min));
        let bh = hash_periodic(col_i, row_i, 2, 4, 1201);
        let clay = tile_fbm(u, v, 6, 6, 3, 1213);
        let chisel = tile_value_noise(u, v, 48, 48, 1229);

        let lum = lerp(0.62, (0.93 + (bh - 0.5) * 0.12 + (clay - 0.5) * 0.06 + (chisel - 0.5) * 0.03) * edge_ao, block);
        let col = [lum, lum * 0.99, lum * 0.968];
        let height = lerp(0.16, 0.72 + bh * 0.07 + (clay - 0.5) * 0.12 + (chisel - 0.5) * 0.05, block);
        let rough = lerp(0.93, 0.78 + (1.0 - clay) * 0.09 + (0.5 - chisel) * 0.03, block);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.76, 0.94))
    })
}

/// Sculpted stratified cliff rock with crevice AO and mineral grain (`CliffRock`, caves).
pub fn gen_cliff_rock_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.1, |u, v| {
        let warp = (tile_fbm(u, v, 3, 3, 2, 1297) - 0.5) * 0.09;
        let (f1, edge, cid) = tile_worley((u + warp).rem_euclid(1.0), v, 5, 4, 0.78, 1301);
        let strata_raw = tile_fbm(u, (v + warp * 0.5).rem_euclid(1.0), 4, 9, 3, 1319);
        let strata = (strata_raw * 5.0).floor() / 5.0 * 0.30 + strata_raw * 0.70;
        let grit = tile_value_noise(u, v, 48, 48, 1361);
        let soft_seam = smoothstep(0.0, 0.24, edge);
        let dome = (1.0 - (f1 / 0.80).clamp(0.0, 1.0).powi(2)).sqrt();
        let base_r = 0.62 + (strata - 0.5) * 0.14 + (cid - 0.5) * 0.09 + (grit - 0.5) * 0.04;
        let shade = 0.70 + 0.30 * soft_seam;
        let col = [
            base_r * shade * 1.06,
            base_r * shade * 0.96,
            base_r * shade * 0.85,
        ];
        let height = (0.14 + dome * 0.48 * (0.42 + 0.58 * soft_seam) + strata * 0.28 + grit * 0.08).clamp(0.0, 1.0);
        let rough = lerp(0.94, 0.78 + (0.5 - grit) * 0.04, soft_seam);
        (col, height, rough.clamp(0.76, 0.95))
    })
}

/// Neutral tintable refined veined architectural marble (`Marble`, `MarbleDark`).
pub fn gen_marble_vein_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.3, |u, v| {
        let warp = tile_fbm(u, v, 4, 4, 3, 1409);
        let wave = (((u + v) * 2.0 + warp * 1.35) * TAU).sin().abs();
        let vein = smoothstep(0.26, 0.0, wave);
        let cloud = tile_fbm(u, v, 6, 6, 3, 1427);
        let lum = 0.89 - vein * 0.22 + (cloud - 0.5) * 0.06;
        let col = [lum, lum * 0.988, lum * 0.962];
        let height = 0.66 - vein * 0.12 + cloud * 0.12;
        let rough = 0.28 + vein * 0.14 + (1.0 - cloud) * 0.06;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.24, 0.50))
    })
}

/// Classic veined checkerboard museum marble tiles with recessed grout AO (`MuseumFloor`).
pub fn gen_checker_marble_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.5, |u, v| {
        let tiles = 4.0_f32;
        let tx = (u * tiles).floor() as i32;
        let ty = (v * tiles).floor() as i32;
        let fu = (u * tiles).fract();
        let fv = (v * tiles).fract();
        let edge = fu.min(1.0 - fu).min(fv.min(1.0 - fv));
        let grout = smoothstep(0.015, 0.048, edge);
        let edge_ao = lerp(0.82, 1.0, smoothstep(0.015, 0.09, edge));

        let warp = tile_fbm(u, v, 3, 3, 3, 1511);
        let vein = smoothstep(0.22, 0.0, (((u * 2.0 - v * 2.0) + warp * 1.2) * TAU).sin().abs());
        let is_light = (tx + ty) % 2 == 0;
        let tile_col = if is_light {
            [(0.83 - vein * 0.16) * edge_ao, (0.80 - vein * 0.15) * edge_ao, (0.74 - vein * 0.14) * edge_ao]
        } else {
            [(0.66 - vein * 0.14) * edge_ao, (0.62 - vein * 0.13) * edge_ao, (0.56 - vein * 0.12) * edge_ao]
        };
        let grout_col = [0.48, 0.45, 0.41];
        let col = [
            lerp(grout_col[0], tile_col[0], grout),
            lerp(grout_col[1], tile_col[1], grout),
            lerp(grout_col[2], tile_col[2], grout),
        ];
        let height = lerp(0.26, 0.80 - vein * 0.05, grout);
        let rough = lerp(0.86, 0.18 + vein * 0.08, grout);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.15, 0.88))
    })
}

/// Shared bay/mullion mask helper so skyscraper albedo/normal/roughness and metallic align 1:1.
#[inline]
fn skyscraper_bay_sample(u: f32, v: f32) -> (i32, i32, f32, f32, f32) {
    let bays = 6.0_f32;
    let bx = (u * bays).floor() as i32;
    let by = (v * bays).floor() as i32;
    let fu = (u * bays).fract();
    let fv = (v * bays).fract();
    // Slim refined architectural anodized mullions (~7% frame each side instead of chunky 15%).
    let pane_u = smoothstep(0.062, 0.100, fu.min(1.0 - fu));
    let pane_v = smoothstep(0.070, 0.112, fv.min(1.0 - fv));
    (bx, by, fu, fv, pane_u * pane_v)
}

/// Reflective architectural skyscraper curtain-wall glazing with slim dark anodized mullions,
/// subtle interior room depth, blinds, and warm lit office accents (`SkyscraperGlass`).
///
/// Bay `(0, 0)` is reserved as a unified deep reflective slate-cerulean pane matching
/// `exterior_meshes::GLASS_BLUE`, since `prefabs.rs` maps single-pane suburban/town house windows
/// onto `SINGLE_PANE_UV_MIN..MAX` (`uv1_scale = 2.0`).
pub fn gen_skyscraper_windows_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.5, |u, v| {
        let (bx, by, fu, fv, pane) = skyscraper_bay_sample(u, v);

        let is_single_pane_ref = bx == 0 && by == 0;
        let room_h = hash_periodic(bx, by, 6, 6, 1607);
        let blinds_h = hash_periodic(bx, by, 6, 6, 1621);
        let sky_grad = lerp(0.76, 1.16, 1.0 - fv);
        let sill_ao = lerp(0.70, 1.0, smoothstep(0.07, 0.24, fv));
        let diag_glint = if is_single_pane_ref {
            smoothstep(0.32, 0.0, ((fu * 0.8 + fv * 0.8) - 0.66).abs()) * 0.07
        } else {
            smoothstep(0.22, 0.0, ((fu * 0.9 + fv * 0.7) - 0.62).abs()) * 0.12
        };

        // Distinct interior depth behind tinted glass: bay (0,0) matches business building glazing 1:1.
        let mut glass_col = if is_single_pane_ref {
            let inner_warm = smoothstep(0.58, 0.92, fv) * 0.18;
            [
                lerp(0.11, 0.22, inner_warm) * sky_grad + diag_glint,
                lerp(0.23, 0.29, inner_warm) * sky_grad + diag_glint,
                lerp(0.37, 0.36, inner_warm) * sky_grad + diag_glint * 1.15,
            ]
        } else if room_h < 0.24 {
            // Subtle warm lit office interior band peeking behind reflective blue-slate glass.
            let warm_band = smoothstep(0.18, 0.52, 1.0 - fv) * 0.42;
            [
                lerp(0.18, 0.78, warm_band) * sky_grad + diag_glint,
                lerp(0.32, 0.64, warm_band) * sky_grad + diag_glint,
                lerp(0.46, 0.42, warm_band) * sky_grad + diag_glint * 1.1,
            ]
        } else if room_h < 0.56 {
            // Cool mid-tone glazed bay with subtle horizontal Venetian blinds pulled partway down.
            let blind_drop = 0.25 + blinds_h * 0.45;
            let in_blind = smoothstep(blind_drop + 0.04, blind_drop - 0.02, fv);
            let slat = ((fv * 28.0) * TAU).sin() * 0.03 * in_blind;
            [
                (lerp(0.14, 0.34, in_blind) + slat) * sky_grad + diag_glint,
                (lerp(0.27, 0.49, in_blind) + slat) * sky_grad + diag_glint,
                (lerp(0.42, 0.62, in_blind) + slat) * sky_grad + diag_glint * 1.15,
            ]
        } else {
            // Deep shadowed architectural glass reflecting the azure sky.
            [
                0.12 * sky_grad + diag_glint * 0.9,
                0.24 * sky_grad + diag_glint,
                0.38 * sky_grad + diag_glint * 1.2,
            ]
        };
        for c in &mut glass_col {
            *c = (*c * sill_ao).clamp(0.0, 1.0);
        }

        // Sleek gunmetal/slate anodized aluminum mullions (replaces washed-out chalky gray bars).
        let mullion_col = [0.20, 0.23, 0.27];
        let col = [
            lerp(mullion_col[0], glass_col[0], pane),
            lerp(mullion_col[1], glass_col[1], pane),
            lerp(mullion_col[2], glass_col[2], pane),
        ];
        let height = lerp(0.84, 0.30, pane);
        let rough = lerp(0.54, 0.055 + (1.0 - sky_grad.clamp(0.0, 1.0)) * 0.022, pane);
        (col, height, rough.clamp(0.045, 0.60))
    })
}

/// Matching seamless metallic mask (`RGBA8` grayscale) for `SkyscraperGlass`:
/// anodized metal mullions (`~0.50`) framing crisp dielectric reflective glass (`~0.08`).
pub fn gen_skyscraper_windows_metallic(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let inv = 1.0 / size as f32;
    for y in 0..size {
        let v = (y as f32 + 0.5) * inv;
        for x in 0..size {
            let u = (x as f32 + 0.5) * inv;
            let (_, _, _, _, pane) = skyscraper_bay_sample(u, v);
            let m8 = to_u8(lerp(0.52, 0.08, pane));
            out.extend_from_slice(&[m8, m8, m8, 255]);
        }
    }
    out
}

/// Soft golden painted-clay woven straw & hay bundles (`HayGold`).
pub fn gen_hay_straw_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.8, |u, v| {
        let s1 = tile_fbm(u, v, 3, 12, 2, 1709);
        let s2 = tile_fbm(u, v, 10, 4, 2, 1723);
        let bundle = tile_fbm(u, v, 4, 4, 2, 1741);
        let strand = s1 * 0.56 + s2 * 0.44;
        let col = [
            0.86 + (strand - 0.5) * 0.12 + (bundle - 0.5) * 0.05,
            0.73 + (strand - 0.5) * 0.11 + (bundle - 0.5) * 0.05,
            0.34 + (strand - 0.5) * 0.07,
        ];
        let height = (0.28 + strand * 0.48 + bundle * 0.20).clamp(0.0, 1.0);
        let rough = 0.82 + (1.0 - strand) * 0.06;
        (col, height, rough.clamp(0.82, 0.88))
    })
}

/// Neutral tintable smooth satin-matte painted clay/vinyl metal (`BridgeRed`, `Steel`, `SteelDark`).
pub fn gen_painted_metal_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 0.9, |u, v| {
        let coat = tile_fbm(u, v, 3, 3, 2, 1823);
        let soft_brush = tile_fbm(u, v, 4, 8, 2, 1801);
        let seam = smoothstep(0.014, 0.048, u.min(1.0 - u).min(v.min(1.0 - v)));
        let lum = (0.965 + (coat - 0.5) * 0.045 + (soft_brush - 0.5) * 0.025) * lerp(0.90, 1.0, seam);
        let col = [lum, lum, lum];
        let height = lerp(0.42, 0.72 + (coat - 0.5) * 0.16 + (soft_brush - 0.5) * 0.08, seam);
        let rough = lerp(0.82, 0.72 + (1.0 - coat) * 0.08, seam);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.70, 0.84))
    })
}

/// Clean painted masonry or soft woven awning stripes (`LighthouseStripe`, `CarnivalStripe`).
pub fn gen_stripes_pbr(
    size: u32,
    a: [f32; 3],
    b: [f32; 3],
    bands: i32,
    horizontal: bool,
    fabric_weave: bool,
) -> PbrTextureSet {
    build_pbr_from_fn(size, if fabric_weave { 1.3 } else { 1.0 }, |u, v| {
        let axis = if horizontal { v } else { u };
        let band_f = axis * bands as f32;
        let band_i = band_f.floor() as i32;
        let edge_t = smoothstep(0.0, 0.055, band_f.fract().min(1.0 - band_f.fract()));
        let base = if band_i % 2 == 0 { a } else { b };
        let other = if band_i % 2 == 0 { b } else { a };

        let tex_n = if fabric_weave {
            let wx = (u * 20.0 * TAU).sin() * 0.5 + 0.5;
            let wy = (v * 20.0 * TAU).sin() * 0.5 + 0.5;
            0.5 * (wx + wy) * 0.40 + tile_fbm(u, v, 5, 5, 2, 1907) * 0.60
        } else {
            tile_fbm(u, v, 4, 4, 2, 1931)
        };

        let mix_a = 0.5 + 0.5 * edge_t;
        let shade = 0.95 + (tex_n - 0.5) * 0.08;
        let col = [
            lerp(other[0], base[0], mix_a) * shade,
            lerp(other[1], base[1], mix_a) * shade,
            lerp(other[2], base[2], mix_a) * shade,
        ];
        let height = 0.36 + tex_n * 0.44;
        // Matte woven canvas awnings never blow out into harsh white glare stripes under direct sun.
        let rough = if fabric_weave {
            0.88 + (1.0 - tex_n) * 0.07
        } else {
            0.82 + (1.0 - tex_n) * 0.08
        };
        (col, height.clamp(0.0, 1.0), rough.clamp(0.80, 0.96))
    })
}

/// Soft warm architectural eggshell drywall & ceiling plaster micro-grain (`DrywallWhite`).
pub fn gen_drywall_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.6, |u, v| {
        let trowel = tile_fbm(u, v, 4, 4, 3, 2003);
        let orange_peel = tile_fbm(u, v, 14, 14, 3, 2011);
        let fine_grain = tile_value_noise(u, v, 40, 40, 2017);
        // Restrained warm architectural ivory (~0.76, 0.74, 0.70) so interior lights never blow walls/ceilings to flat white.
        let tone = 0.760
            + (trowel - 0.5) * 0.036
            + (orange_peel - 0.5) * 0.022
            + (fine_grain - 0.5) * 0.014;
        let col = [tone, tone * 0.976, tone * 0.930];
        let height = 0.40 + trowel * 0.30 + orange_peel * 0.18 + fine_grain * 0.12;
        let rough = 0.87 + (1.0 - trowel) * 0.035 + (0.5 - orange_peel) * 0.025;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.84, 0.93))
    })
}

/// Glossy glazed interior ceramic tile grid with crisp beveled grout, kiln variation,
/// and specular glaze depth (`CeramicTile`, `BathroomTile`).
pub fn gen_ceramic_tile_pbr(
    size: u32,
    tile_col: [f32; 3],
    grout_col: [f32; 3],
    tiles: f32,
    rough_tile: f32,
    seed: u32,
) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.0, |u, v| {
        let tx = (u * tiles).floor() as i32;
        let ty = (v * tiles).floor() as i32;
        let fu = (u * tiles).fract();
        let fv = (v * tiles).fract();
        let du = fu.min(1.0 - fu);
        let dv = fv.min(1.0 - fv);
        let edge = du.min(dv);

        // Soft kiln-rounded tile corners + fine recessed grout channel + delicate cushion bevel lip.
        let corner_pad = 0.065;
        let cu = (corner_pad - du).max(0.0);
        let cv = (corner_pad - dv).max(0.0);
        let eff_edge = (edge - (cu * cu + cv * cv).sqrt() * 0.30).max(0.0);
        let grout_mask = smoothstep(0.012, 0.028, eff_edge);
        let bevel_lip = smoothstep(0.024, 0.085, eff_edge);
        let edge_ao = lerp(0.80, 1.0, smoothstep(0.012, 0.062, eff_edge));

        let period = tiles.round().max(1.0) as i32;
        let th_lum = hash_periodic(tx, ty, period, period, seed);
        let th_warm = hash_periodic(tx, ty, period, period, seed + 13);
        let th_gloss = hash_periodic(tx, ty, period, period, seed + 23);

        let glaze_wave = tile_fbm(u, v, 6, 6, 3, seed + 29);
        let glaze_fine = tile_fbm(u, v, 18, 18, 2, seed + 47);
        let grout_grit = tile_value_noise(u, v, 64, 64, seed + 71);

        let shade = (0.97 + (th_lum - 0.5) * 0.065 + (glaze_wave - 0.5) * 0.03 + (glaze_fine - 0.5) * 0.015)
            * edge_ao;
        let warm_shift = (th_warm - 0.5) * 0.028;
        let tc = [
            tile_col[0] * shade + warm_shift,
            tile_col[1] * shade + warm_shift * 0.35,
            tile_col[2] * shade - warm_shift * 0.70,
        ];
        let gc_mul = 0.94 + (grout_grit - 0.5) * 0.14;
        let gc = [
            grout_col[0] * gc_mul,
            grout_col[1] * gc_mul,
            grout_col[2] * gc_mul,
        ];
        let col = [
            lerp(gc[0], tc[0], grout_mask),
            lerp(gc[1], tc[1], grout_mask),
            lerp(gc[2], tc[2], grout_mask),
        ];

        // Pillowed kiln-glazed center rising smoothly from the beveled ceramic rim.
        let center_dome = (1.0 - ((fu - 0.5).powi(2) + (fv - 0.5).powi(2)) * 0.85).clamp(0.0, 1.0);
        let tile_h = 0.68 + bevel_lip * 0.16 + center_dome * 0.06 + (glaze_wave - 0.5) * 0.06;
        let grout_h = 0.16 + grout_grit * 0.07;
        let height = lerp(grout_h, tile_h, grout_mask);

        let tile_r = rough_tile
            + (th_gloss - 0.5) * 0.055
            + (1.0 - glaze_wave) * 0.04
            + (1.0 - bevel_lip) * 0.07;
        let grout_r = 0.88 + (1.0 - grout_grit) * 0.06;
        let rough = lerp(grout_r, tile_r, grout_mask);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.09, 0.95))
    })
}

/// Fine plush woven-loop & modular commercial interior carpet (`CarpetBeige`, `CarpetOffice`).
pub fn gen_carpet_pbr(
    size: u32,
    base: [f32; 3],
    commercial_grid: bool,
    rough_base: f32,
    seed: u32,
) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.0, |u, v| {
        let tx = (u * 2.0).floor() as i32;
        let ty = (v * 2.0).floor() as i32;
        let quarter_turn = commercial_grid && (tx + ty).rem_euclid(2) == 1;
        let (lu, lv) = if quarter_turn { (v, u) } else { (u, v) };

        let loop_freq = if commercial_grid { 72.0 } else { 64.0 };
        let row_i = (lv * loop_freq).floor() as i32;
        let row_phase = if row_i % 2 == 0 { 0.0 } else { 0.5 };
        let loop_u = ((lu * loop_freq + row_phase) * TAU).sin() * 0.5 + 0.5;
        let loop_v = (lv * loop_freq * TAU).sin() * 0.5 + 0.5;
        let rib = if commercial_grid {
            ((lu * 36.0) * TAU).sin() * 0.5 + 0.5
        } else {
            0.5
        };

        let nap = tile_fbm(u, v, 6, 6, 3, seed);
        let tufts = tile_fbm(u, v, 20, 20, 3, seed + 17);
        let twist = tile_value_noise(u, v, 96, 96, seed + 41);
        let loop_h = if commercial_grid {
            loop_u * 0.36 + loop_v * 0.24 + rib * 0.20 + twist * 0.20
        } else {
            loop_u * 0.32 + loop_v * 0.32 + tufts * 0.16 + twist * 0.20
        };

        let seam = if commercial_grid {
            let su = (u * 2.0).fract();
            let sv = (v * 2.0).fract();
            smoothstep(0.006, 0.020, su.min(1.0 - su).min(sv.min(1.0 - sv)))
        } else {
            1.0
        };
        let tile_tint = if commercial_grid {
            if quarter_turn { 0.965 } else { 1.03 }
        } else {
            1.0
        };

        // Subtle warm/cool heathered yarn fleck variation so plush & office carpet reads rich under lights.
        let heather = (twist - 0.5) * (if commercial_grid { 0.055 } else { 0.075 });
        let shade = (0.90 + (nap - 0.5) * 0.14 + (tufts - 0.5) * 0.12 + (loop_h - 0.5) * 0.13)
            * tile_tint
            * lerp(0.80, 1.0, seam);
        let col = [
            base[0] * shade + heather * 0.45,
            base[1] * shade + heather * 0.30,
            base[2] * shade - heather * 0.20,
        ];
        let height = lerp(0.24, 0.32 + nap * 0.18 + tufts * 0.18 + loop_h * 0.32, seam);
        let rough = (rough_base + (1.0 - loop_h) * 0.05 + (0.5 - nap) * 0.02).clamp(0.88, 0.98);
        (col, height.clamp(0.0, 1.0), rough)
    })
}

/// Satin-varnished staggered slender oak & walnut interior hardwood floorboards (`HardwoodFloor`).
pub fn gen_hardwood_floor_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.5, |u, v| {
        // Long slender 8-strip floorboards (exact 32 px/strip on 256x256) with 1 staggered butt joint per tile.
        let strips = 8.0_f32;
        let strip_i = (v * strips).floor() as i32;
        let fv = (v * strips).fract();
        let stagger = hash_periodic(strip_i, 0, 8, 1, 2111);
        let fu = (u + stagger).rem_euclid(1.0);

        // Subtle micro-beveled plank joints (fine realistic seams, never heavy dark outlines).
        let edge_v = fv.min(1.0 - fv);
        let edge_u = fu.min(1.0 - fu);
        let bevel_v = smoothstep(0.014, 0.048, edge_v);
        let bevel_u = smoothstep(0.005, 0.016, edge_u);
        let plank = bevel_u * bevel_v;
        let groove_ao = lerp(0.88, 1.0, smoothstep(0.014, 0.075, edge_v) * smoothstep(0.005, 0.028, edge_u));

        let bh_tone = hash_periodic(strip_i, 0, 8, 1, 2129);
        let bh_warm = hash_periodic(strip_i, 0, 8, 1, 2137);
        let bh_phase = hash_periodic(strip_i, 0, 8, 1, 2153);

        // Blend per board across honey oak, warm chestnut, and toasted walnut tones.
        let oak = [0.64, 0.44, 0.24];
        let chestnut = [0.55, 0.36, 0.19];
        let walnut = [0.46, 0.29, 0.16];
        let base_wood = if bh_tone < 0.5 {
            let t = bh_tone * 2.0;
            [
                lerp(walnut[0], chestnut[0], t),
                lerp(walnut[1], chestnut[1], t),
                lerp(walnut[2], chestnut[2], t),
            ]
        } else {
            let t = (bh_tone - 0.5) * 2.0;
            [
                lerp(chestnut[0], oak[0], t),
                lerp(chestnut[1], oak[1], t),
                lerp(chestnut[2], oak[2], t),
            ]
        };

        // Flowing cathedral rings + elongated fine vessel grain streaks + oak medullary flecks.
        let warp = tile_fbm(u, v, 4, 24, 3, 2143) * 0.32;
        let rings = ((v * 30.0 + warp * 5.0 + bh_phase * 9.0) * TAU).sin() * 0.5 + 0.5;
        let latewood = smoothstep(0.35, 0.78, rings);
        let streaks = tile_fbm(u, v, 4, 56, 3, 2161);
        let pores = tile_value_noise(u, v, 8, 96, 2179);
        let fleck = smoothstep(0.78, 0.94, tile_value_noise(u, v, 16, 48, 2203));

        let grain_mul = (0.87
            + latewood * 0.14
            + (streaks - 0.5) * 0.13
            + (pores - 0.5) * 0.055
            + fleck * 0.045)
            * groove_ao;
        let warm_bias = (bh_warm - 0.5) * 0.038;
        let wood = [
            base_wood[0] * grain_mul + warm_bias,
            base_wood[1] * grain_mul + warm_bias * 0.45,
            base_wood[2] * grain_mul - warm_bias * 0.35,
        ];
        // Warm medium-dark plank seam rather than harsh black outlines.
        let seam = [0.34, 0.22, 0.12];
        let col = [
            lerp(seam[0], wood[0], plank),
            lerp(seam[1], wood[1], plank),
            lerp(seam[2], wood[2], plank),
        ];

        let height = lerp(
            0.34,
            0.70 + latewood * 0.11 + (streaks - 0.5) * 0.10 + (pores - 0.5) * 0.06,
            plank,
        );
        // Satin polyurethane finish: slightly glossier on dense latewood, rougher in open pores & micro-seams.
        let plank_r = 0.31 + (1.0 - latewood) * 0.07 + (1.0 - pores) * 0.04;
        let rough = lerp(0.74, plank_r, plank);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.24, 0.80))
    })
}

/// Ultra-clean glossy vitreous glazed white porcelain for sanitary fixtures (`PorcelainWhite`).
pub fn gen_porcelain_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.5, |u, v| {
        let glaze = tile_fbm(u, v, 5, 5, 3, 2207);
        let ripple = tile_value_noise(u, v, 24, 24, 2221);
        let tone = 0.830 + (glaze - 0.5) * 0.028 + (ripple - 0.5) * 0.014;
        let col = [tone * 0.992, tone * 0.997, tone];
        let height = 0.50 + glaze * 0.32 + ripple * 0.18;
        let rough = 0.09 + (1.0 - glaze) * 0.04;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.07, 0.16))
    })
}

/// Refined polished speckled architectural granite countertop (`CounterGranite`).
pub fn gen_granite_counter_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.7, |u, v| {
        let (_, edge1, c1) = tile_worley(u, v, 16, 16, 0.92, 2309);
        let (_, edge2, c2) = tile_worley(u, v, 36, 36, 0.95, 2333);
        let sparkle = tile_value_noise(u, v, 84, 84, 2347);
        let cloud = tile_fbm(u, v, 5, 5, 3, 2351);

        let quartz = smoothstep(0.68, 0.92, c2) + smoothstep(0.84, 0.98, sparkle) * 0.45;
        let biotite = smoothstep(0.28, 0.06, c1);
        let feldspar = smoothstep(0.45, 0.72, c1);
        let bronze_glint = smoothstep(0.88, 0.99, sparkle) * feldspar;

        let base_t = 0.34
            + (cloud - 0.5) * 0.09
            + (feldspar - 0.5) * 0.14
            + quartz.clamp(0.0, 1.0) * 0.42
            - biotite * 0.21;
        let col = [
            base_t * 0.99 + bronze_glint * 0.14,
            base_t * 0.995 + bronze_glint * 0.09,
            base_t * 1.03 - bronze_glint * 0.02,
        ];
        let height = 0.56
            + smoothstep(0.0, 0.24, edge1) * 0.18
            + smoothstep(0.0, 0.22, edge2) * 0.12
            + (sparkle - 0.5) * 0.10;
        let rough = 0.14
            + biotite * 0.075
            - quartz.clamp(0.0, 1.0) * 0.035
            + (1.0 - cloud) * 0.035;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.10, 0.28))
    })
}

/// Neutral tintable cozy 2/2 diagonal twill & slubbed linen upholstery (`FabricUpholstery`, `BeddingBlue`, `BeddingWarm`).
pub fn gen_woven_fabric_pbr(size: u32, weave_freq: f32, rough_base: f32, seed: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.5, |u, v| {
        // 2/2 diagonal twill rib combined with orthogonal warp & weft threads.
        let warp = (u * weave_freq * TAU).sin() * 0.5 + 0.5;
        let weft = (v * weave_freq * TAU).sin() * 0.5 + 0.5;
        let twill = (((u + v) * weave_freq * 0.5) * TAU).cos() * 0.5 + 0.5;
        let slub_u = tile_fbm(u, v, 4, 32, 2, seed + 7);
        let slub_v = tile_fbm(u, v, 32, 4, 2, seed + 13);
        let slub = slub_u * 0.5 + slub_v * 0.5;
        let drape = tile_fbm(u, v, 5, 5, 3, seed);
        let fuzz = tile_value_noise(u, v, 80, 80, seed + 19);

        let weave = (warp * 0.34 + weft * 0.34 + twill * 0.32) * (0.86 + slub * 0.28);
        let lum = 0.89
            + (weave - 0.5) * 0.13
            + (slub - 0.5) * 0.06
            + (drape - 0.5) * 0.07
            + (fuzz - 0.5) * 0.04;
        let col = [lum, lum * 0.996, lum * 0.988];
        let height = (0.28 + weave * 0.44 + slub * 0.12 + drape * 0.16).clamp(0.0, 1.0);
        let rough = (rough_base + (1.0 - weave) * 0.06 + (fuzz - 0.5) * 0.03).clamp(0.82, 0.96);
        (col, height, rough)
    })
}

/// Realistic corrugated kraft cardboard with pulp fibers, box-flap seam, and glossy packing tape (`CardboardBox`).
pub fn gen_cardboard_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.6, |u, v| {
        let flute = (u * 32.0 * TAU).sin() * 0.5 + 0.5;
        let pulp = tile_fbm(u, v, 12, 12, 3, 2411);
        let fibers = tile_fbm(u, v, 24, 6, 2, 2423);
        let speck = tile_value_noise(u, v, 72, 72, 2437);
        let dark_fleck = smoothstep(0.84, 0.96, speck);

        // Center box-flap seam along v = 0.5 covered by a semi-gloss amber kraft packing tape strip.
        let dist_seam = (v - 0.5).abs();
        let flap_gap = smoothstep(0.006, 0.018, dist_seam);
        let tape_mask = 1.0 - smoothstep(0.088, 0.098, dist_seam);
        let tape_edge_hi = smoothstep(0.082, 0.092, dist_seam) * tape_mask;
        let fold_crease = smoothstep(0.008, 0.022, u.min(1.0 - u));

        let kraft_shade = (0.93
            + (flute - 0.5) * 0.055
            + (pulp - 0.5) * 0.10
            + (fibers - 0.5) * 0.06
            - dark_fleck * 0.11)
            * lerp(0.84, 1.0, fold_crease);
        let kraft_col = [0.68 * kraft_shade, 0.52 * kraft_shade, 0.34 * kraft_shade];
        let tape_col = [
            (0.74 + (pulp - 0.5) * 0.04) * lerp(0.82, 1.0, flap_gap),
            (0.58 + (pulp - 0.5) * 0.04) * lerp(0.82, 1.0, flap_gap),
            (0.36 + (pulp - 0.5) * 0.03) * lerp(0.82, 1.0, flap_gap),
        ];

        let col = [
            lerp(kraft_col[0], tape_col[0], tape_mask * 0.78) + tape_edge_hi * 0.05,
            lerp(kraft_col[1], tape_col[1], tape_mask * 0.78) + tape_edge_hi * 0.04,
            lerp(kraft_col[2], tape_col[2], tape_mask * 0.78) + tape_edge_hi * 0.02,
        ];
        let kraft_h = lerp(0.32, 0.48 + flute * 0.18 + pulp * 0.20 + fibers * 0.10, fold_crease);
        let tape_h = lerp(0.40, 0.72 + (pulp - 0.5) * 0.04, flap_gap);
        let height = lerp(kraft_h, tape_h, tape_mask);

        let kraft_r = 0.89 + (1.0 - pulp) * 0.06;
        let tape_r = 0.40 + (1.0 - pulp) * 0.06;
        let rough = lerp(kraft_r, tape_r, tape_mask);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.36, 0.97))
    })
}

/// Sleek glossy dark charcoal smoked glass for TVs, monitors, stovetops & arcade CRTs (`ScreenDark`).
pub fn gen_screen_dark_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.8, |u, v| {
        let coat = tile_fbm(u, v, 4, 4, 3, 2503);
        let micro_scan = tile_fbm(u, v, 8, 24, 2, 2521);
        let tone = 0.048 + (coat - 0.5) * 0.014 + (micro_scan - 0.5) * 0.008;
        let col = [tone * 0.90, tone * 1.04, tone * 1.32];
        let height = 0.46 + coat * 0.34 + micro_scan * 0.20;
        let rough = 0.08 + (1.0 - coat) * 0.025 + (0.5 - micro_scan) * 0.015;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.05, 0.12))
    })
}

/// Warm brushed satin brass & gold hardware finish (`BrassTrim`).
pub fn gen_brushed_brass_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.2, |u, v| {
        let brush = tile_fbm(u, v, 3, 36, 3, 2539);
        let fine = tile_value_noise(u, v, 6, 96, 2551);
        let patina = tile_fbm(u, v, 5, 5, 3, 2579);
        let shade = 0.94 + (brush - 0.5) * 0.14 + (fine - 0.5) * 0.06 + (patina - 0.5) * 0.08;
        let col = [0.87 * shade, 0.69 * shade, 0.33 * shade];
        let height = 0.38 + brush * 0.36 + fine * 0.16 + patina * 0.10;
        let rough = 0.26 + (1.0 - brush) * 0.07 + (0.5 - patina) * 0.04;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.18, 0.36))
    })
}

/// Matte honed deep slate-green/charcoal chalkboard with soft erased-chalk dust (`ChalkboardSlate`).
pub fn gen_chalkboard_slate_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.8, |u, v| {
        let dust_cloud = tile_fbm(u, v, 4, 4, 4, 2609);
        let swipe = tile_fbm(u, v, 8, 3, 3, 2621);
        let slate_tooth = tile_value_noise(u, v, 48, 48, 2633);
        let chalk = smoothstep(0.40, 0.85, dust_cloud * 0.6 + swipe * 0.4) * 0.34;
        let col = [
            lerp(0.105, 0.24, chalk) + (slate_tooth - 0.5) * 0.018,
            lerp(0.165, 0.29, chalk) + (slate_tooth - 0.5) * 0.018,
            lerp(0.140, 0.26, chalk) + (slate_tooth - 0.5) * 0.016,
        ];
        let height = 0.42 + dust_cloud * 0.26 + slate_tooth * 0.22 + swipe * 0.10;
        let rough = 0.90 + chalk * 0.04 + (0.5 - slate_tooth) * 0.03;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.84, 0.96))
    })
}

/// Warm satin architectural paneled beadboard & millwork wood (`WainscotWood`).
pub fn gen_wainscot_wood_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.8, |u, v| {
        // 8 vertical staves (exact 32 px/stave on 256x256) with delicate satin V-bead flutes.
        let staves = 8.0_f32;
        let stave_i = (u * staves).floor() as i32;
        let fu = (u * staves).fract();
        let edge_u = fu.min(1.0 - fu);
        let bead_bevel = smoothstep(0.016, 0.052, edge_u);
        let bead_ao = lerp(0.82, 1.0, smoothstep(0.016, 0.085, edge_u));

        let sh = hash_periodic(stave_i, 0, 8, 1, 2663);
        let sh_phase = hash_periodic(stave_i, 0, 8, 1, 2677);
        let warp = tile_fbm(u, v, 18, 4, 3, 2689) * 0.28;
        let rings = ((u * 24.0 + warp * 4.5 + sh_phase * 7.0) * TAU).sin() * 0.5 + 0.5;
        let grain = tile_fbm(u, v, 40, 6, 2, 2699);

        let shade = (0.90 + (sh - 0.5) * 0.14 + rings * 0.11 + (grain - 0.5) * 0.09) * bead_ao;
        let wood = [0.55 * shade, 0.36 * shade, 0.20 * shade];
        let groove = [0.27, 0.17, 0.09];
        let col = [
            lerp(groove[0], wood[0], bead_bevel),
            lerp(groove[1], wood[1], bead_bevel),
            lerp(groove[2], wood[2], bead_bevel),
        ];
        let height = lerp(0.24, 0.72 + rings * 0.12 + (grain - 0.5) * 0.10, bead_bevel);
        let rough = lerp(0.72, 0.38 + (1.0 - rings) * 0.06, bead_bevel);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.32, 0.78))
    })
}

/// Bright reflective polished chrome & bathroom mirror finish (`MirrorChrome`).
pub fn gen_mirror_chrome_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.6, |u, v| {
        let polish = tile_fbm(u, v, 4, 16, 3, 2707);
        let fine = tile_value_noise(u, v, 32, 32, 2719);
        let lum = 0.935 + (polish - 0.5) * 0.025 + (fine - 0.5) * 0.012;
        let col = [lum * 0.98, lum * 0.995, lum];
        let height = 0.48 + polish * 0.32 + fine * 0.20;
        let rough = 0.06 + (1.0 - polish) * 0.025 + (0.5 - fine) * 0.010;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.03, 0.10))
    })
}

/// Polished cream Calacatta veined luxury marble tile with discontinuous per-tile veining (`MarbleTile`).
pub fn gen_marble_tile_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.6, |u, v| {
        let tiles = 4.0_f32;
        let tx = (u * tiles).floor() as i32;
        let ty = (v * tiles).floor() as i32;
        let fu = (u * tiles).fract();
        let fv = (v * tiles).fract();
        let edge = fu.min(1.0 - fu).min(fv.min(1.0 - fv));
        let grout = smoothstep(0.010, 0.026, edge);
        let bevel = smoothstep(0.022, 0.068, edge);

        // Per-tile vein offset & diagonal flip so adjacent marble slabs are genuinely distinct cuts.
        let ox = hash_periodic(tx, ty, 4, 4, 2741);
        let oy = hash_periodic(tx, ty, 4, 4, 2753);
        let warm_h = hash_periodic(tx, ty, 4, 4, 2767);
        let flip = if (tx + ty).rem_euclid(2) == 0 { 1.0 } else { -1.0 };

        let vu = (u + ox).rem_euclid(1.0);
        let vv = (v + oy).rem_euclid(1.0);
        let warp = tile_fbm(vu, vv, 4, 4, 4, 2777);
        let cloud = tile_fbm(vu, vv, 6, 6, 3, 2791);

        let diag = (vu * 2.0 + flip * vv * 2.0) + warp * 1.45;
        let primary_vein = smoothstep(0.22, 0.0, (diag * TAU).sin().abs());
        let gold_vein = smoothstep(0.10, 0.0, ((diag * 1.5 + 0.37) * TAU).sin().abs()) * (1.0 - primary_vein * 0.55);

        // Restrained warm cream (~0.74, 0.71, 0.66) so bright lobbies preserve crisp Calacatta veining & grout.
        let tile_warm = (warm_h - 0.5) * 0.036;
        let edge_ao = lerp(0.82, 1.0, smoothstep(0.010, 0.072, edge));
        let base_r = 0.745 + (cloud - 0.5) * 0.052 + tile_warm;
        let base_g = 0.718 + (cloud - 0.5) * 0.048 + tile_warm * 0.6;
        let base_b = 0.672 + (cloud - 0.5) * 0.044 - tile_warm * 0.4;

        let marble_col = [
            (lerp(base_r, 0.42, primary_vein * 0.84) - gold_vein * 0.09) * edge_ao,
            (lerp(base_g, 0.40, primary_vein * 0.84) - gold_vein * 0.13) * edge_ao,
            (lerp(base_b, 0.37, primary_vein * 0.82) - gold_vein * 0.17) * edge_ao,
        ];
        let grout_col = [0.47, 0.45, 0.41];
        let col = [
            lerp(grout_col[0], marble_col[0], grout),
            lerp(grout_col[1], marble_col[1], grout),
            lerp(grout_col[2], marble_col[2], grout),
        ];

        let height = lerp(0.24, 0.78 + bevel * 0.12 - primary_vein * 0.06 + (cloud - 0.5) * 0.04, grout);
        let tile_r = 0.145 + primary_vein * 0.050 + (1.0 - bevel) * 0.045 + (1.0 - cloud) * 0.02;
        let rough = lerp(0.78, tile_r, grout);
        (col, height.clamp(0.0, 1.0), rough.clamp(0.11, 0.82))
    })
}

/// Rich warm woven geometric patterned rug in crimson, golden ochre, antique cream & deep navy (`RugPattern`).
pub fn gen_rug_pattern_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 3.0, |u, v| {
        let crimson = [0.58, 0.16, 0.15];
        let crimson_deep = [0.44, 0.11, 0.12];
        let ochre = [0.80, 0.60, 0.24];
        let cream = [0.90, 0.84, 0.72];
        let navy = [0.14, 0.20, 0.34];

        // Symmetric coordinates from center (0.5, 0.5) so borders & medallion tile cleanly.
        let cx = (u - 0.5).abs();
        let cy = (v - 0.5).abs();
        let edge_d = (0.5 - cx).min(0.5 - cy);
        let manhattan = cx + cy;

        let mut motif_col = crimson;
        let mut motif_pile = 0.0_f32;

        if edge_d < 0.032 {
            // Outer deep navy binding guard.
            motif_col = navy;
            motif_pile = -0.05;
        } else if edge_d < 0.052 {
            // Thin warm ochre accent pinstripe.
            motif_col = ochre;
            motif_pile = 0.03;
        } else if edge_d < 0.140 {
            // Main antique-cream & geometric diamond-chain border.
            let along = if (0.5 - cx) < (0.5 - cy) { v } else { u };
            let bu = ((along * 12.0).fract() - 0.5).abs();
            let bv = ((edge_d - 0.096) / 0.044).abs();
            let diamond = bu * 1.4 + bv;
            if diamond < 0.34 {
                motif_col = ochre;
                motif_pile = 0.06;
            } else if diamond < 0.56 {
                motif_col = navy;
                motif_pile = 0.04;
            } else {
                motif_col = cream;
                motif_pile = 0.02;
            }
        } else if edge_d < 0.162 {
            // Inner navy frame line separating border from crimson field.
            motif_col = navy;
            motif_pile = 0.01;
        } else if manhattan < 0.105 {
            // Central inner cream & ochre star-medallion core.
            motif_col = if manhattan < 0.052 { ochre } else { cream };
            motif_pile = 0.08;
        } else if manhattan < 0.185 {
            // Stepped navy medallion surround with ochre accent ticks.
            let step_ring = ((cx * 16.0).floor() + (cy * 16.0).floor()) as i32;
            motif_col = if manhattan > 0.162 && step_ring % 2 == 0 { ochre } else { navy };
            motif_pile = 0.06;
        } else if manhattan < 0.210 {
            motif_col = cream;
            motif_pile = 0.05;
        } else {
            // Subtle tonal crimson trellis & corner diamond accents across the main field.
            let lu = ((u * 8.0).fract() - 0.5).abs();
            let lv = ((v * 8.0).fract() - 0.5).abs();
            if (lu + lv - 0.48).abs() < 0.055 {
                motif_col = crimson_deep;
                motif_pile = -0.02;
            } else if cx > 0.25 && cy > 0.25 && (cx + cy) > 0.56 {
                motif_col = ochre;
                motif_pile = 0.04;
            }
        }

        // Tactile woven wool knots, weft ribs & heathered yarn fiber variation.
        let knot_u = (u * 72.0 * TAU).sin() * 0.5 + 0.5;
        let knot_v = (v * 56.0 * TAU).sin() * 0.5 + 0.5;
        let yarn = tile_fbm(u, v, 16, 16, 3, 2819);
        let fuzz = tile_value_noise(u, v, 96, 96, 2837);
        let knot_h = knot_u * 0.45 + knot_v * 0.35 + fuzz * 0.20;

        let shade = 0.90 + (knot_h - 0.5) * 0.14 + (yarn - 0.5) * 0.12 + (fuzz - 0.5) * 0.05;
        let col = [
            motif_col[0] * shade,
            motif_col[1] * shade,
            motif_col[2] * shade,
        ];
        let height = 0.40 + knot_h * 0.34 + yarn * 0.14 + motif_pile;
        let rough = 0.92 + (1.0 - knot_h) * 0.045 + (0.5 - yarn) * 0.025;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.87, 0.97))
    })
}

/// Cozy warm-amber woven linen/parchment lampshade surface (`WarmLampGlow`).
pub fn gen_warm_lamp_glow_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 1.8, |u, v| {
        let warp = (u * 48.0 * TAU).sin() * 0.5 + 0.5;
        let weft = (v * 48.0 * TAU).sin() * 0.5 + 0.5;
        let weave = warp * 0.5 + weft * 0.5;
        let parchment = tile_fbm(u, v, 6, 6, 3, 2903);
        let glow_grad = 0.95 + (parchment - 0.5) * 0.08 + (weave - 0.5) * 0.06;
        let col = [
            (1.0 * glow_grad).clamp(0.0, 1.0),
            (0.89 * glow_grad).clamp(0.0, 1.0),
            (0.66 * glow_grad).clamp(0.0, 1.0),
        ];
        let height = 0.40 + weave * 0.38 + parchment * 0.22;
        let rough = 0.62 + (1.0 - weave) * 0.07;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.54, 0.72))
    })
}

/// Neutral tileable matte-clay micro surface for triplanar `VertexColorLit` toy-box meshes.
///
/// Keeps albedo micro-variation strictly within `0.97..=1.00` (non-clipping around `0.985`) so
/// authored vertex colors stay faithful while broad thumbprint/trowel undulations soften forms.
pub fn gen_matte_clay_micro_pbr(size: u32) -> PbrTextureSet {
    build_pbr_from_fn(size, 2.15, |u, v| {
        let trowel = tile_fbm(u, v, 4, 4, 3, 3001);
        let soft_wave = tile_fbm(u, v, 9, 9, 2, 3019);
        let fine_tooth = tile_fbm(u, v, 18, 18, 2, 3061);
        let (wf1, _, wid) = tile_worley(u, v, 6, 6, 0.72, 3037);
        let thumb_dimple = (1.0 - (wf1 / 0.74).clamp(0.0, 1.0).powi(2)).sqrt() * (wid - 0.5);

        let delta = ((trowel - 0.5) * 0.024 + (soft_wave - 0.5) * 0.016 + thumb_dimple * 0.010)
            .clamp(-0.014, 0.014);
        let warmth = (trowel - 0.5) * 0.006;
        let col = [
            (0.985 + delta + warmth).clamp(0.97, 1.0),
            (0.985 + delta).clamp(0.97, 1.0),
            (0.985 + delta - warmth).clamp(0.97, 1.0),
        ];
        // Multi-scale organic sculpted tooth gives boulders, logs, and outcrops tactile sunlight relief
        // while keeping authored vertex colors faithful within 0.97..=1.00.
        let height = 0.50
            + (trowel - 0.5) * 0.36
            + (soft_wave - 0.5) * 0.28
            + (fine_tooth - 0.5) * 0.20
            + thumb_dimple * 0.22;
        let rough = 0.855 + (0.5 - trowel) * 0.045 + (0.5 - fine_tooth) * 0.028;
        (col, height.clamp(0.0, 1.0), rough.clamp(0.80, 0.88))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_pbr_set(set: &PbrTextureSet, label: &str) {
        let expected = (set.width * set.height * 4) as usize;
        assert_eq!(set.albedo_rgba.len(), expected, "{label} albedo byte length");
        assert_eq!(set.normal_rgba.len(), expected, "{label} normal byte length");
        assert_eq!(set.roughness_rgba.len(), expected, "{label} roughness byte length");

        let mut non_flat_normals = 0usize;
        for px in set.normal_rgba.chunks_exact(4) {
            let nx = px[0] as f32 / 255.0 * 2.0 - 1.0;
            let ny = px[1] as f32 / 255.0 * 2.0 - 1.0;
            let nz = px[2] as f32 / 255.0 * 2.0 - 1.0;
            let len = (nx * nx + ny * ny + nz * nz).sqrt();
            assert!(
                (len - 1.0).abs() < 0.05 && nz > 0.0,
                "{label} normal ({nx:.3},{ny:.3},{nz:.3}) not unit +Z (len={len:.3})"
            );
            if nx.abs() > 0.04 || ny.abs() > 0.04 {
                non_flat_normals += 1;
            }
            assert_eq!(px[3], 255);
        }
        assert!(
            non_flat_normals > (set.width * set.height) as usize / 10,
            "{label} normal map appears flat ({non_flat_normals} tilted px)"
        );
    }

    #[test]
    fn all_pbr_generators_produce_valid_normals_and_tileable_edges() {
        let size = 64;
        let sets = [
            ("asphalt", gen_asphalt_pbr(size)),
            ("brick", gen_brick_pbr(size)),
            ("cobble", gen_cobble_pbr(size)),
            ("sidewalk", gen_sidewalk_pbr(size)),
            ("seawall", gen_granite_seawall_pbr(size)),
            ("gravel", gen_aggregate_pbr(size, [0.56, 0.44, 0.31], 0.14, 18, 0.92, 77)),
            ("wood", gen_wood_planks_pbr(size, [0.66, 0.48, 0.30], [0.40, 0.28, 0.16], true, 88)),
            ("bark", gen_tree_bark_pbr(size)),
            ("plaster", gen_plaster_stucco_pbr(size)),
            ("shingles", gen_roof_shingles_pbr(size)),
            ("stone", gen_dressed_stone_pbr(size)),
            ("cliff", gen_cliff_rock_pbr(size)),
            ("marble", gen_marble_vein_pbr(size)),
            ("museum_floor", gen_checker_marble_pbr(size)),
            ("skyscraper", gen_skyscraper_windows_pbr(size)),
            ("hay", gen_hay_straw_pbr(size)),
            ("metal", gen_painted_metal_pbr(size)),
            ("stripes", gen_stripes_pbr(size, [0.92, 0.24, 0.24], [0.98, 0.96, 0.88], 8, false, true)),
            ("drywall", gen_drywall_pbr(size)),
            ("ceramic_tile", gen_ceramic_tile_pbr(size, [0.94, 0.93, 0.89], [0.72, 0.71, 0.68], 4.0, 0.20, 2053)),
            ("bathroom_tile", gen_ceramic_tile_pbr(size, [0.84, 0.94, 0.95], [0.76, 0.83, 0.85], 6.0, 0.16, 2081)),
            ("carpet_beige", gen_carpet_pbr(size, [0.78, 0.72, 0.61], false, 0.92, 2089)),
            ("carpet_office", gen_carpet_pbr(size, [0.38, 0.44, 0.52], true, 0.92, 2099)),
            ("hardwood_floor", gen_hardwood_floor_pbr(size)),
            ("porcelain", gen_porcelain_pbr(size)),
            ("counter_granite", gen_granite_counter_pbr(size)),
            ("upholstery", gen_woven_fabric_pbr(size, 32.0, 0.88, 2371)),
            ("linen", gen_woven_fabric_pbr(size, 48.0, 0.86, 2389)),
            ("cardboard", gen_cardboard_pbr(size)),
            ("screen_dark", gen_screen_dark_pbr(size)),
            ("brass_trim", gen_brushed_brass_pbr(size)),
            ("chalkboard_slate", gen_chalkboard_slate_pbr(size)),
            ("wainscot_wood", gen_wainscot_wood_pbr(size)),
            ("mirror_chrome", gen_mirror_chrome_pbr(size)),
            ("marble_tile", gen_marble_tile_pbr(size)),
            ("rug_pattern", gen_rug_pattern_pbr(size)),
            ("warm_lamp_glow", gen_warm_lamp_glow_pbr(size)),
            ("matte_clay_micro", gen_matte_clay_micro_pbr(size)),
        ];
        for (name, set) in &sets {
            assert_valid_pbr_set(set, name);
        }

        // Verify periodic wrap continuity across horizontal & vertical borders by checking
        // that wrap-edge pixel jumps match interior adjacent-pixel contrast (no tiling seam spike).
        let seamless_both = [
            "asphalt",
            "drywall",
            "ceramic_tile",
            "carpet_beige",
            "counter_granite",
            "upholstery",
            "screen_dark",
            "brass_trim",
            "chalkboard_slate",
            "mirror_chrome",
            "marble_tile",
            "rug_pattern",
            "warm_lamp_glow",
            "matte_clay_micro",
        ];
        let s = size as usize;
        let edge_vs_interior = |set: &PbrTextureSet| -> (f32, f32, f32, f32) {
            let mut h_edge = 0u32;
            let mut v_edge = 0u32;
            let mut h_int = 0u32;
            let mut v_int = 0u32;
            let mid = s / 2;
            for i in 0..s {
                let left = (i * s) * 4;
                let right = (i * s + s - 1) * 4;
                let h_a = (i * s + mid) * 4;
                let h_b = (i * s + mid + 1) * 4;
                let top = i * 4;
                let bot = ((s - 1) * s + i) * 4;
                let v_a = (mid * s + i) * 4;
                let v_b = ((mid + 1) * s + i) * 4;
                for c in 0..3 {
                    h_edge += (set.albedo_rgba[left + c] as i32 - set.albedo_rgba[right + c] as i32).unsigned_abs();
                    h_int += (set.albedo_rgba[h_a + c] as i32 - set.albedo_rgba[h_b + c] as i32).unsigned_abs();
                    v_edge += (set.albedo_rgba[top + c] as i32 - set.albedo_rgba[bot + c] as i32).unsigned_abs();
                    v_int += (set.albedo_rgba[v_a + c] as i32 - set.albedo_rgba[v_b + c] as i32).unsigned_abs();
                }
            }
            let denom = (s * 3) as f32;
            (
                h_edge as f32 / denom,
                v_edge as f32 / denom,
                h_int as f32 / denom,
                v_int as f32 / denom,
            )
        };
        for target in seamless_both {
            let set = &sets.iter().find(|(n, _)| *n == target).expect("test entry").1;
            let (h_edge, v_edge, h_int, v_int) = edge_vs_interior(set);
            assert!(
                h_edge <= h_int * 1.5 + 8.0 && v_edge <= v_int * 1.5 + 8.0,
                "{target} seam spike across wrap: edge=({h_edge:.2},{v_edge:.2}) vs interior=({h_int:.2},{v_int:.2})"
            );
        }
        // Horizontal planks wrap continuously along U; vertical wainscot staves wrap continuously along V.
        let (hw_h, _, hw_int_h, _) = edge_vs_interior(&sets.iter().find(|(n, _)| *n == "hardwood_floor").expect("hw").1);
        assert!(hw_h <= hw_int_h * 1.5 + 8.0, "hardwood_floor horizontal wrap spike: {hw_h:.2} vs {hw_int_h:.2}");
        let (_, ws_v, _, ws_int_v) = edge_vs_interior(&sets.iter().find(|(n, _)| *n == "wainscot_wood").expect("ws").1);
        assert!(ws_v <= ws_int_v * 1.5 + 8.0, "wainscot_wood vertical wrap spike: {ws_v:.2} vs {ws_int_v:.2}");

        // Verify roughness calibration across the 8 new interior finish materials.
        let mean_rough = |name: &str| -> f32 {
            let set = &sets.iter().find(|(n, _)| *n == name).expect("test entry").1;
            let sum: u64 = set.roughness_rgba.chunks_exact(4).map(|px| px[0] as u64).sum();
            sum as f32 / (set.width * set.height) as f32 / 255.0
        };
        assert!((0.05..=0.12).contains(&mean_rough("screen_dark")));
        assert!((0.20..=0.33).contains(&mean_rough("brass_trim")));
        assert!((0.85..=0.95).contains(&mean_rough("chalkboard_slate")));
        assert!((0.36..=0.48).contains(&mean_rough("wainscot_wood")));
        assert!((0.03..=0.10).contains(&mean_rough("mirror_chrome")));
        assert!((0.14..=0.26).contains(&mean_rough("marble_tile")));
        assert!((0.88..=0.96).contains(&mean_rough("rug_pattern")));
        assert!((0.55..=0.70).contains(&mean_rough("warm_lamp_glow")));
        assert!((0.80..=0.88).contains(&mean_rough("matte_clay_micro")));
    }

    #[test]
    fn skyscraper_windows_metallic_separates_mullions_from_glass() {
        let size = 64u32;
        let met = gen_skyscraper_windows_metallic(size);
        assert_eq!(met.len(), (size * size * 4) as usize);
        let mut min_m = 255u8;
        let mut max_m = 0u8;
        for px in met.chunks_exact(4) {
            assert_eq!(px[0], px[1]);
            assert_eq!(px[1], px[2]);
            assert_eq!(px[3], 255);
            min_m = min_m.min(px[0]);
            max_m = max_m.max(px[0]);
        }
        assert!(min_m <= 30 && max_m >= 120, "expected dielectric panes vs metallic mullions: {min_m}..{max_m}");
    }

    #[test]
    fn terrain_detail_maps_pack_valid_normals_and_heights() {
        let details = gen_terrain_detail_maps(64);
        let expected = 64 * 64 * 4;
        for (label, buf) in [
            ("organic", &details.organic_rgba),
            ("rock", &details.rock_rgba),
            ("pave", &details.pave_rgba),
        ] {
            assert_eq!(buf.len(), expected, "{label} size mismatch");
            let mut min_h = 255u8;
            let mut max_h = 0u8;
            for px in buf.chunks_exact(4) {
                let nx = px[0] as f32 / 255.0 * 2.0 - 1.0;
                let ny = px[1] as f32 / 255.0 * 2.0 - 1.0;
                let nz = px[2] as f32 / 255.0 * 2.0 - 1.0;
                let len = (nx * nx + ny * ny + nz * nz).sqrt();
                assert!((len - 1.0).abs() < 0.05 && nz > 0.0, "{label} invalid normal len={len}");
                min_h = min_h.min(px[3]);
                max_h = max_h.max(px[3]);
            }
            assert!(max_h > min_h + 40, "{label} height dynamic range too flat: {min_h}..{max_h}");
        }
    }
}
