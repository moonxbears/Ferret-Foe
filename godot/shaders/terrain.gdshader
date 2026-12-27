shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, diffuse_burley, specular_schlick_ggx;

// World-space island terrain shader tuned to match the sunlit illustrated master island map:
// rich sage/olive layered Frontier mountains, 26.4 deg angled golden/straw/sage Rural patchwork
// fields, lush green Suburban lawns & central park, warm sandy/terracotta Urban paving, cool
// dove-gray Megalopolis terrace paving, soft warm sand beaches, sculpted craggy cliffs, and
// dressed granite harbor seawalls.
//
// Baked linear RGBA8 world maps (1024x563):
//   - control_tex:
//       R = rock/slope/elevation mask (0..1)
//       G = reserved (1.0; roads, rail, and cul-de-sacs are authored 3D ribbon meshes)
//       B = continuous river/beach SDF (0.0 water core, 0.5 shoreline/bank, 1.0 inland)
//       A = smooth pave/urban density mask (0.0 natural .. 1.0 dense city)
//   - biome_weights_a: smooth Gaussian-feathered [Frontier, Rural, Rurban, Suburban] weights
//   - biome_weights_b: smooth Gaussian-feathered [PeriUrban, Urban, Megalopolis, land_factor]
//   - shore_weights_tex: smooth Gaussian-feathered [Sand, Cliff, Basalt, Seawall] weights
//
// Tileable 512x512 mipmapped detail maps (RGB = tangent normal, A = micro height):
//   - detail_organic_tex, detail_rock_tex, detail_pave_tex

uniform sampler2D control_tex : filter_linear, repeat_disable;
uniform sampler2D biome_weights_a : filter_linear, repeat_disable;
uniform sampler2D biome_weights_b : filter_linear, repeat_disable;
uniform sampler2D shore_weights_tex : filter_linear, repeat_disable;

uniform sampler2D detail_organic_tex : filter_linear_mipmap, repeat_enable;
uniform sampler2D detail_rock_tex : filter_linear_mipmap, repeat_enable;
uniform sampler2D detail_pave_tex : filter_linear_mipmap, repeat_enable;
uniform sampler2D grass_mask_tex : hint_default_white, filter_linear, repeat_disable;

uniform vec2 world_half_size = vec2(2000.0, 1100.0);
uniform float sea_level = 0.0;
uniform float wet_sand_height = 0.85;
uniform float cliff_normal_threshold : hint_range(0.5, 0.95) = 0.78;
uniform float plss_grid_opacity : hint_range(0.0, 0.6) = 0.14;
uniform float detail_normal_strength : hint_range(0.0, 1.5) = 0.28;

global uniform float g_time_of_day;
global uniform float g_wind_strength;
global uniform vec2 g_wind_dir;
// Per-episode biome madness (x = Ep1, y = Ep2, z = Ep3, w = Ep4) & post-climax celebration lift.
global uniform vec4 g_biome_madness;
global uniform float g_story_celebration;

varying vec3 world_pos;
varying vec3 world_normal;

vec3 srgb_to_lin(vec3 c) {
	return pow(max(c, vec3(0.0)), vec3(2.2));
}

// Keep hash21 identical to rust/src/world/grass_maps.rs so rural parcels align cleanly.
float hash21(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
}

// Precision-safe hash without sin for animated submerged caustics & rock cells (matches water.gdshader).
vec2 caustic_hash22(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.xx + p3.yz) * p3.zy);
}

// Precision-safe value noise (no sin cell jitter at +-2 km island coordinates).
float vnoise_safe(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	float a = caustic_hash22(i).x;
	float b = caustic_hash22(i + vec2(1.0, 0.0)).x;
	float c = caustic_hash22(i + vec2(0.0, 1.0)).x;
	float d = caustic_hash22(i + vec2(1.0, 1.0)).x;
	return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Single-layer jittered Voronoi filament cell matching water.gdshader (AGX-safe crisp threads).
float caustic_cell(vec2 p, float t) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	float min_d_sq = 1.0;
	for (int oy = -1; oy <= 1; oy++) {
		for (int ox = -1; ox <= 1; ox++) {
			vec2 g = vec2(float(ox), float(oy));
			vec2 h = caustic_hash22(i + g);
			vec2 pt = 0.5 + 0.38 * sin(t + 6.2831853 * h);
			vec2 d = g + pt - f;
			min_d_sq = min(min_d_sq, dot(d, d));
		}
	}
	return smoothstep(0.46, 0.90, sqrt(min_d_sq));
}

// Dual-layer counter-drifting sunlit caustic web matched identically to water.gdshader.
float eval_caustics(vec2 xz, float t) {
	vec2 warp = vec2(
		sin(xz.y * 0.38 + t * 0.45) * 0.32,
		cos(xz.x * 0.34 - t * 0.38) * 0.32
	);
	vec2 wxz = xz + warp;
	mat2 rot_b = mat2(vec2(0.80, -0.60), vec2(0.60, 0.80));
	float c1 = caustic_cell(wxz * 0.58 + vec2(t * 0.06, -t * 0.04), t * 0.95);
	float c2 = caustic_cell((rot_b * wxz) * 0.94 + vec2(-t * 0.05, t * 0.07) + vec2(3.7, 1.9), -t * 0.78 + 2.1);
	float web = max(c1 * 0.78, c2 * 0.64) + (c1 * c2) * 0.45;
	return clamp(smoothstep(0.38, 1.00, web), 0.0, 1.0);
}

float vnoise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	float a = hash21(i);
	float b = hash21(i + vec2(1.0, 0.0));
	float c = hash21(i + vec2(0.0, 1.0));
	float d = hash21(i + vec2(1.0, 1.0));
	return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

float fbm3(vec2 p) {
	float v = 0.0;
	float amp = 0.5;
	mat2 rot = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8));
	for (int i = 0; i < 3; i++) {
		v += amp * vnoise(p);
		p = rot * p * 2.04 + vec2(17.1, 31.7);
		amp *= 0.5;
	}
	return v;
}

float fbm3_safe(vec2 p) {
	float v = 0.0;
	float amp = 0.5;
	mat2 rot = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8));
	for (int i = 0; i < 3; i++) {
		v += amp * vnoise_safe(p);
		p = rot * p * 2.03 + vec2(13.7, 29.1);
		amp *= 0.5;
	}
	return v;
}

float grid_line_aa(float coord, float period, float half_width, float fw) {
	float local = mod(coord, period);
	float dist = min(local, period - local);
	float aa = max(fw, 0.025);
	return 1.0 - smoothstep(half_width - aa, half_width + aa, dist);
}

// Signed distance to a rounded rectangle centered at origin with half-size b and corner radius r.
float sd_round_box(vec2 p, vec2 b, float r) {
	vec2 q = abs(p) - b + vec2(r);
	return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Decode two pre-sampled tileable normal+height taps taken at rotated, incommensurate scales.
// Returns vec3(world_slope_x, world_slope_z, height_01).
vec3 decode_detail_dual(vec4 a, vec4 b) {
	vec2 na = a.xy * 2.0 - 1.0;
	vec2 nb_local = b.xy * 2.0 - 1.0;
	vec2 nb = vec2(nb_local.x * 0.80 + nb_local.y * 0.60, -nb_local.x * 0.60 + nb_local.y * 0.80);
	vec2 slope = vec2(na.x * 0.60 + nb.x * 0.40, -(na.y * 0.60 + nb.y * 0.40));
	float h = a.a * 0.58 + b.a * 0.42;
	return vec3(slope, h);
}

// Dual-scale triplanar rock detail sampling using explicit LOD so branchy calls never need implicit derivatives.
// Returns vec4(world_normal_delta_xyz, height_01).
vec4 sample_rock_detail_triplanar(vec3 wp, vec3 wn, float scale, float rock_lod) {
	vec3 w = pow(abs(wn), vec3(4.0));
	w /= max(w.x + w.y + w.z, 0.0001);
	float s2 = scale * 2.75;
	float lod2 = min(rock_lod + 1.46, 8.0);
	vec3 delta = vec3(0.0);
	float h = 0.0;
	if (w.x > 0.01) {
		vec4 sx = mix(textureLod(detail_rock_tex, wp.zy * scale, rock_lod), textureLod(detail_rock_tex, wp.zy * s2 + vec2(0.41, 0.23), lod2), 0.40);
		vec2 nx = sx.xy * 2.0 - 1.0;
		delta += vec3(0.0, -nx.y, nx.x) * w.x;
		h += sx.a * w.x;
	}
	if (w.y > 0.01) {
		vec4 sy = mix(textureLod(detail_rock_tex, wp.xz * scale, rock_lod), textureLod(detail_rock_tex, wp.xz * s2 + vec2(0.17, 0.63), lod2), 0.40);
		vec2 ny = sy.xy * 2.0 - 1.0;
		delta += vec3(ny.x, 0.0, -ny.y) * w.y;
		h += sy.a * w.y;
	}
	if (w.z > 0.01) {
		vec4 sz = mix(textureLod(detail_rock_tex, wp.xy * scale, rock_lod), textureLod(detail_rock_tex, wp.xy * s2 + vec2(0.71, 0.13), lod2), 0.40);
		vec2 nz = sz.xy * 2.0 - 1.0;
		delta += vec3(nz.x, -nz.y, 0.0) * w.z;
		h += sz.a * w.z;
	}
	return vec4(delta, h);
}

// Sculptural coastal cliff rock with gently dipping geological beds, large-scale hue mottling
// (cool slate / warm sandstone / buff limestone), soft weathering streaks, and moss ledges
// (eliminates straight horizontal striping, ink outlines, and sawtooth cutouts).
vec3 sample_cliff_strata(vec3 wp, vec3 wn, vec4 rock_det, out vec3 out_ndelta) {
	vec3 w = pow(abs(wn), vec3(4.0));
	w /= max(w.x + w.y + w.z, 0.0001);

	// Diagonal bedding dip + graceful low-frequency warp so layers angle organically across cliffs.
	float face_u = wp.z * w.x + wp.x * w.z;
	float dip = wp.x * 0.095 + wp.z * 0.062;
	float macro_warp = (fbm3_safe(wp.xz * 0.011 + vec2(2.3, -4.1)) - 0.5) * 6.8;
	float mid_warp = (vnoise_safe(wp.xz * 0.036 + vec2(-5.4, 3.7)) - 0.5) * 1.9;
	float hy = wp.y + dip + macro_warp + mid_warp;

	float n_side = 0.0;
	float n_fine = 0.0;
	if (w.x > 0.01) {
		n_side += fbm3_safe(wp.zy * 0.055) * w.x;
		n_fine += vnoise_safe(wp.zy * 0.22 + 5.1) * w.x;
	}
	if (w.z > 0.01) {
		n_side += fbm3_safe(wp.xy * 0.055) * w.z;
		n_fine += vnoise_safe(wp.xy * 0.22 + 5.1) * w.z;
	}
	if (w.y > 0.01) {
		n_side += fbm3_safe(wp.xz * 0.055) * w.y;
		n_fine += vnoise_safe(wp.xz * 0.22 + 5.1) * w.y;
	}
	// Large-scale mottled rock-face patches breaking up any residual horizontal continuity.
	float mottle_a = fbm3_safe(vec2(face_u * 0.020 + 1.7, hy * 0.028));
	float mottle_b = fbm3_safe(vec2(face_u * 0.048 - 3.9, wp.y * 0.045 + 7.2));

	float bed_a = sin(hy * 0.24 + n_side * 1.85) * 0.5 + 0.5;
	float bed_b = sin(hy * 0.56 - mottle_a * 2.10 + 1.4) * 0.5 + 0.5;
	float strata = smoothstep(0.18, 0.86, bed_a * 0.58 + bed_b * 0.42);

	// Soft vertical rainwater weathering & rock shadow streaks.
	float streak_coord = face_u * 0.058 + n_side * 1.6;
	float weather_streak = smoothstep(0.30, 0.86, fbm3_safe(vec2(streak_coord, wp.y * 0.016 + 3.1)));
	float facet = smoothstep(0.20, 0.82, rock_det.a * 0.65 + n_fine * 0.35);

	vec3 deep_clay = srgb_to_lin(vec3(0.50, 0.44, 0.38));
	vec3 warm_sandstone = srgb_to_lin(vec3(0.66, 0.56, 0.45));
	vec3 cool_slate_rock = srgb_to_lin(vec3(0.54, 0.53, 0.51));
	vec3 russet_patch = srgb_to_lin(vec3(0.62, 0.49, 0.39));
	vec3 sun_limestone = srgb_to_lin(vec3(0.75, 0.68, 0.56));

	// Dominant large-scale mottled rock geology (65%) blended with gentle dipping strata (35%).
	vec3 mottle_col = mix(deep_clay, warm_sandstone, smoothstep(0.22, 0.78, mottle_a * 0.60 + facet * 0.40));
	mottle_col = mix(mottle_col, cool_slate_rock, smoothstep(0.46, 0.86, mottle_b) * 0.52);
	mottle_col = mix(mottle_col, russet_patch, smoothstep(0.55, 0.90, 1.0 - mottle_a) * 0.32);

	vec3 strata_col = mix(mix(deep_clay, warm_sandstone, 0.35), sun_limestone, strata);
	vec3 col = mix(mottle_col, strata_col, 0.34);
	col = mix(col, sun_limestone, smoothstep(0.68, 0.95, mottle_a * 0.5 + facet * 0.5) * 0.28);
	col *= mix(1.0, 0.84, weather_streak * (1.0 - w.y * 0.72) * 0.55);
	col *= mix(0.86, 1.12, rock_det.a);

	// Warm sunlit olive moss & sage lichen cushions draped onto upward-facing cliff ledges.
	if (wn.y > 0.46) {
		float ledge_moss = smoothstep(0.46, 0.78, wn.y) * smoothstep(0.30, 0.72, fbm3_safe(wp.xz * 0.055 + 3.1));
		vec3 moss_col = mix(srgb_to_lin(vec3(0.33, 0.50, 0.19)), srgb_to_lin(vec3(0.45, 0.60, 0.25)), n_fine);
		col = mix(col, moss_col, ledge_moss * 0.72);
	}

	// Gentle smooth continuous rock normals without strong horizontal striping.
	float strata_dy = (cos(hy * 0.24 + n_side * 1.85) * 0.16 + cos(hy * 0.56 - mottle_a * 2.10 + 1.4) * 0.09) * (1.0 - w.y);
	out_ndelta = rock_det.xyz * 1.32 + vec3(0.0, -strata_dy + (facet - 0.5) * 0.32, 0.0);
	return col;
}

vec3 sample_basalt(vec3 wp, vec3 wn, vec4 rock_det, out vec3 out_ndelta) {
	vec3 w = pow(abs(wn), vec3(4.0));
	w /= max(w.x + w.y + w.z, 0.0001);

	float px = wp.z * 0.85 + vnoise_safe(wp.zy * 0.18) * 0.9;
	float pz = wp.x * 0.85 + vnoise_safe(wp.xy * 0.18) * 0.9;
	float col_x = sin(px);
	float col_z = sin(pz);
	float col_y = vnoise_safe(wp.xz * 0.35) * 2.0 - 1.0;
	float ribs = col_x * w.x + col_y * w.y + col_z * w.z;
	float sharp_rib = clamp(ribs * 1.35, -1.0, 1.0);
	float rib_crack = (1.0 - smoothstep(0.0, 0.24, abs(ribs + 0.75))) * (1.0 - w.y * 0.8);

	vec3 seam_charcoal = srgb_to_lin(vec3(0.22, 0.26, 0.31));
	vec3 dark_slate = srgb_to_lin(vec3(0.35, 0.40, 0.47));
	vec3 light_slate = srgb_to_lin(vec3(0.54, 0.60, 0.67));
	vec3 col = mix(dark_slate, light_slate, clamp(sharp_rib * 0.5 + 0.5, 0.0, 1.0));
	col = mix(col, seam_charcoal, rib_crack * 0.68);
	col *= mix(0.86, 1.12, rock_det.a);

	float lichen = smoothstep(3.0, 9.0, wp.y) * smoothstep(0.52, 0.84, fbm3_safe(wp.xz * 0.10));
	col = mix(col, srgb_to_lin(vec3(0.49, 0.58, 0.32)), lichen * 0.34);

	out_ndelta = rock_det.xyz * 1.35 + vec3(-cos(pz) * w.z * 0.62, 0.0, -cos(px) * w.x * 0.62);
	return col;
}

// Dressed ashlar granite harbor seawall with bold staggered courses, deep recessed mortar AO,
// varied stone tones, and beveled relief crisp enough to read across the bay.
vec3 sample_seawall_granite(vec3 wp, vec3 wn, float fw_y, float fw_horiz, vec4 rock_det, out vec3 out_ndelta) {
	vec3 w = pow(abs(wn), vec3(4.0));
	w /= max(w.x + w.y + w.z, 0.0001);

	float course_h = 1.08;
	float block_w = 2.65;
	float row_idx = floor(wp.y / course_h);
	float stagger = mod(row_idx, 2.0) * (block_w * 0.5);
	float joint_fade = 1.0 - smoothstep(0.45, 2.0, max(fw_y, fw_horiz));

	float mortar_y = grid_line_aa(wp.y, course_h, 0.075, max(fw_y * 0.7, 0.045));
	float mortar_x = grid_line_aa(wp.z + stagger, block_w, 0.080, max(fw_horiz * 0.7, 0.055));
	float mortar_z = grid_line_aa(wp.x + stagger, block_w, 0.080, max(fw_horiz * 0.7, 0.055));
	float mortar = clamp(max(mortar_y, mortar_x * w.x + mortar_z * w.z), 0.0, 1.0) * joint_fade;

	float u_coord = (wp.x * w.z + wp.z * w.x + stagger) / block_w;
	float block_id_x = floor(u_coord);
	float block_tone = hash21(vec2(block_id_x, row_idx) + vec2(9.1, 3.7));
	float block_warm = hash21(vec2(block_id_x, row_idx) + vec2(21.4, 15.3));

	vec3 granite_cool = srgb_to_lin(vec3(0.55, 0.57, 0.60));
	vec3 granite_warm = srgb_to_lin(vec3(0.73, 0.70, 0.64));
	vec3 granite_buff = srgb_to_lin(vec3(0.64, 0.62, 0.58));
	vec3 stone = mix(granite_cool, granite_warm, block_tone);
	stone = mix(stone, granite_buff, smoothstep(0.35, 0.75, block_warm) * 0.45);
	stone *= mix(0.88, 1.10, rock_det.a);
	vec3 joint = srgb_to_lin(vec3(0.30, 0.30, 0.31));

	float fy = fract(wp.y / course_h);
	float fx = fract(u_coord);
	float bevel_y = (smoothstep(0.0, 0.16, fy) - smoothstep(0.84, 1.0, fy)) * 0.78 * joint_fade;
	float bevel_x = (smoothstep(0.0, 0.10, fx) - smoothstep(0.90, 1.0, fx)) * 0.52 * joint_fade;
	vec3 bevel_n = vec3(bevel_x * w.z, bevel_y * (1.0 - w.y), bevel_x * w.x);
	out_ndelta = rock_det.xyz * 0.95 + bevel_n;
	return mix(stone, joint, mortar * 0.82);
}

// Angled 26.4 deg Rural patchwork fields matching rust/src/world/map/map_render.rs.
void sample_rural_fields(
	vec2 xz,
	float fw_x,
	float fw_z,
	float w_rural,
	vec3 org_det,
	vec3 meadow,
	out vec3 out_col,
	out float out_rough,
	out float out_height,
	out vec2 out_slope
) {
	// Rotate world XZ by RURAL_FIELD_ANGLE_RAD (0.46 rad ~= 26.4 deg) with gentle domain warp.
	const float field_ang = 0.46;
	float fc = cos(field_ang);
	float fs = sin(field_ang);
	vec2 field_xz = vec2(xz.x * fc + xz.y * fs, -xz.x * fs + xz.y * fc);
	vec2 warp = (vec2(
		fbm3(xz * 0.0022 + vec2(1.1, -0.8)),
		fbm3(xz * 0.0022 + vec2(-2.3, 1.7))
	) - 0.5) * vec2(18.0, 14.0);
	vec2 rot_xz = field_xz + warp;

	vec2 parcel_size = vec2(128.0, 96.0);
	vec2 cell = floor(rot_xz / parcel_size);
	vec2 cell_local = mod(rot_xz, parcel_size);
	float cell_hash = hash21(cell + vec2(17.5, 15.0));
	float angle_hash = hash21(cell + vec2(21.4, 5.3));

	vec3 field_col;
	float rough = 0.89;
	float furrow_strength = 0.42;
	if (cell_hash < 0.30) {
		field_col = srgb_to_lin(vec3(0.84, 0.70, 0.30)); // warm golden butter wheat
		rough = 0.87;
	} else if (cell_hash < 0.56) {
		field_col = srgb_to_lin(vec3(0.76, 0.65, 0.34)); // sunny straw oat field
		rough = 0.89;
		furrow_strength = 0.44;
	} else if (cell_hash < 0.80) {
		field_col = srgb_to_lin(vec3(0.39, 0.61, 0.21)); // fresh sage/clover pasture
		rough = 0.90;
		furrow_strength = 0.32;
	} else {
		field_col = srgb_to_lin(vec3(0.48, 0.65, 0.23)); // sunlit meadow-sage hayfield (matches grass.gdshader)
		rough = 0.91;
		furrow_strength = 0.36;
	}

	float ang = field_ang + (angle_hash < 0.5 ? 0.0 : 1.5707963);
	float ca = cos(ang);
	float sa = sin(ang);
	vec2 centered = cell_local - parcel_size * 0.5;
	vec2 rot_p = vec2(centered.x * ca - centered.y * sa, centered.x * sa + centered.y * ca);
	float furrow_fw = max(length(vec2(fw_x, fw_z)), 0.05);
	float furrow_fade = 1.0 - smoothstep(1.0, 4.5, furrow_fw);
	float phase = rot_p.x * 1.35;
	float furrow = sin(phase) * 0.5 + 0.5;
	float dfurrow = cos(phase) * furrow_fade * furrow_strength;

	vec2 furrow_slope = vec2(ca, -sa) * (dfurrow * 0.32);
	field_col *= mix(1.0, mix(0.89, 1.08, furrow), furrow_fade * furrow_strength * 0.72);

	float moisture = fbm3(xz * 0.018);
	field_col *= mix(0.91, 1.08, moisture) * mix(0.94, 1.06, org_det.z);

	float interior_fade = smoothstep(0.26, 0.82, w_rural);
	float edge_x = min(cell_local.x, parcel_size.x - cell_local.x);
	float edge_z = min(cell_local.y, parcel_size.y - cell_local.y);
	float border_x = 1.0 - smoothstep(2.4 - max(fw_x, 0.05), 2.4 + max(fw_x, 0.05), edge_x);
	float border_z = 1.0 - smoothstep(2.4 - max(fw_z, 0.05), 2.4 + max(fw_z, 0.05), edge_z);
	float border = max(border_x, border_z) * interior_fade;

	float is_cultivated = step(cell_hash, 0.56);
	float headland = (1.0 - smoothstep(2.4, 5.8, min(edge_x, edge_z))) * (1.0 - border) * interior_fade * is_cultivated;
	vec3 loam_track = srgb_to_lin(vec3(0.60, 0.49, 0.33)) * mix(0.92, 1.06, org_det.z);
	field_col = mix(field_col, loam_track, headland * 0.42);

	vec3 hedge = srgb_to_lin(vec3(0.24, 0.42, 0.16)) * mix(0.90, 1.08, org_det.z);
	vec3 parcel_col = mix(field_col, hedge, border * 0.88);

	out_col = mix(meadow, parcel_col, interior_fade);
	out_rough = mix(0.90, rough, interior_fade);
	out_height = clamp(org_det.z * 0.65 + furrow * 0.20 * interior_fade + border * 0.18, 0.0, 1.0);
	out_slope = org_det.xy * 0.52 + furrow_slope * interior_fade;
}

void vertex() {
	vec4 wp = MODEL_MATRIX * vec4(VERTEX, 1.0);
	world_pos = wp.xyz;
	world_normal = normalize(mat3(MODEL_MATRIX) * NORMAL);
}

void fragment() {
	vec2 xz = world_pos.xz;
	vec2 inv_world_size = 1.0 / (world_half_size * 2.0);
	vec2 world_uv = clamp((xz + world_half_size) * inv_world_size, vec2(0.0), vec2(1.0));

	vec4 ctrl = texture(control_tex, world_uv);
	vec4 raw_wb = texture(biome_weights_b, world_uv);
	vec4 grass_mask = texture(grass_mask_tex, world_uv);
	float rock_mask = ctrl.r;
	float water_sdf = ctrl.b;
	float pave_mask = ctrl.a;
	float land_factor = raw_wb.a;
	float canopy_ao = clamp(grass_mask.a, 0.72, 1.0);

	float h = world_pos.y;
	vec3 wn = normalize(world_normal);
	float cam_dist = length(CAMERA_POSITION_WORLD - world_pos);
	float detail_fade = 1.0 - smoothstep(85.0, 440.0, cam_dist);

	float fw_x = fwidth(xz.x);
	float fw_z = fwidth(xz.y);
	float fw_y = fwidth(world_pos.y);
	float fw_horiz = max(fw_x, fw_z);
	float fw_water = max(fwidth(water_sdf), 0.008);
	float rock_lod = clamp(log2(max(max(fw_horiz, fw_y), 0.0001) * 0.09 * 512.0), 0.0, 8.0);

	float macro_n = fbm3(xz * 0.014 + vec2(4.2, -2.7));
	float mid_n = fbm3(xz * 0.068 + vec2(-1.9, 5.4));
	mat2 detail_rot = mat2(vec2(0.80, -0.60), vec2(0.60, 0.80));
	vec2 rot_xz_det = detail_rot * xz;
	vec3 org_det = decode_detail_dual(
		texture(detail_organic_tex, xz * 0.12),
		texture(detail_organic_tex, rot_xz_det * 0.34 + vec2(0.37, 0.71))
	);
	vec3 pave_det = decode_detail_dual(
		texture(detail_pave_tex, xz * 0.14),
		texture(detail_pave_tex, rot_xz_det * 0.38 + vec2(0.37, 0.71))
	);

	float warp_atten = smoothstep(0.30, 0.86, land_factor) * smoothstep(0.28, 0.72, water_sdf);
	vec2 warp_mid = vec2(
		vnoise(xz * 0.052 + vec2(9.3, 1.7)),
		vnoise(xz * 0.052 + vec2(-3.8, 12.4))
	) - 0.5;
	vec2 warp_m = vec2(0.0);
	if (warp_atten > 0.001) {
		vec2 warp_macro = vec2(
			fbm3(xz * 0.011 + vec2(3.1, -4.7)),
			fbm3(xz * 0.011 + vec2(-6.2, 2.9))
		) - 0.5;
		warp_m = (warp_macro * 26.0 + warp_mid * 6.5) * warp_atten;
	}
	vec2 biome_uv = clamp(world_uv + warp_m * inv_world_size, vec2(0.0), vec2(1.0));

	vec4 wa = texture(biome_weights_a, biome_uv);
	vec4 wb = texture(biome_weights_b, biome_uv);
	float w_front = wa.r;
	float w_rural = wa.g;
	float w_rurban = wa.b;
	float w_suburb = wa.a;
	float w_peri = wb.r;
	float w_urban = wb.g;
	float w_mega = wb.b;
	float w_sum = max(w_front + w_rural + w_rurban + w_suburb + w_peri + w_urban + w_mega, 0.0001);
	w_front /= w_sum;
	w_rural /= w_sum;
	w_rurban /= w_sum;
	w_suburb /= w_sum;
	w_peri /= w_sum;
	w_urban /= w_sum;
	w_mega /= w_sum;

	vec2 shore_uv = clamp(world_uv + (warp_mid * 9.0) * inv_world_size, vec2(0.0), vec2(1.0));
	vec4 shore_w = texture(shore_weights_tex, shore_uv);
	shore_w /= max(shore_w.r + shore_w.g + shore_w.b + shore_w.a, 0.0001);

	// Rich sunlit velvety meadow greens matched 1:1 with grass.gdshader (AGX-calibrated).
	vec3 meadow_deep = srgb_to_lin(vec3(0.20, 0.46, 0.11));
	vec3 meadow_bright = srgb_to_lin(vec3(0.32, 0.61, 0.15));
	vec3 meadow_warm = srgb_to_lin(vec3(0.49, 0.73, 0.19));
	vec3 meadow = mix(meadow_deep, meadow_bright, macro_n);
	meadow = mix(meadow, meadow_warm, smoothstep(0.44, 0.86, mid_n) * 0.38);

	vec2 wdir = length(g_wind_dir) > 0.001 ? normalize(g_wind_dir) : vec2(0.85, 0.52);
	float wind_sheen = sin(TIME * 1.65 + dot(xz, wdir) * 0.14) * 0.55
		+ sin(TIME * 0.72 + dot(xz, vec2(-wdir.y, wdir.x)) * 0.045) * 0.45;
	meadow *= mix(0.95, 1.07, smoothstep(-0.3, 0.9, wind_sheen) * clamp(g_wind_strength, 0.2, 1.2));
	meadow *= mix(0.94, 1.05, org_det.z);

	vec3 col_acc = vec3(0.0);
	float rough_acc = 0.0;
	float spec_acc = 0.0;
	vec2 slope_acc = vec2(0.0);
	float wh_sum = 0.0;

	if (w_front > 0.004) {
		float elev_t = clamp((h - 8.0) / 96.0, 0.0, 1.0);
		vec3 pine_duff = srgb_to_lin(vec3(0.27, 0.38, 0.19));
		vec3 olive_low = srgb_to_lin(vec3(0.27, 0.46, 0.18));
		vec3 sage_mid = srgb_to_lin(vec3(0.42, 0.56, 0.27));
		vec3 sage_high = srgb_to_lin(vec3(0.58, 0.65, 0.44));
		vec3 tundra_lichen = srgb_to_lin(vec3(0.68, 0.69, 0.55));

		vec3 c = mix(olive_low, sage_mid, smoothstep(0.0, 0.55, elev_t));
		c = mix(c, sage_high, smoothstep(0.48, 0.96, elev_t));
		float band = smoothstep(0.32, 0.82, sin((h + (macro_n - 0.5) * 6.0) * 0.78) * 0.5 + 0.5);
		c *= mix(0.94, 1.06, band * smoothstep(0.15, 0.65, elev_t));
		float duff_mask = (1.0 - elev_t) * smoothstep(0.46, 0.82, 1.0 - macro_n) * smoothstep(0.25, 0.70, 1.0 - org_det.z);
		c = mix(c, pine_duff, duff_mask * 0.48);
		float alpine_cap = smoothstep(66.0, 96.0, h) * smoothstep(0.30, 0.78, mid_n);
		c = mix(c, tundra_lichen, alpine_cap * 0.48);
		c *= mix(0.92, 1.08, org_det.z * 0.6 + mid_n * 0.4);

		float gx = grid_line_aa(xz.x, 200.0, 1.15, fw_x);
		float gz = grid_line_aa(xz.y, 200.0, 1.15, fw_z);
		float plss = max(gx, gz) * smoothstep(0.30, 0.85, w_front);
		c = mix(c, srgb_to_lin(vec3(0.22, 0.38, 0.19)), plss * plss_grid_opacity);

		float h_f = clamp(org_det.z * 0.72 + mid_n * 0.28, 0.0, 1.0);
		float wh = pow(w_front, 1.25) * (0.55 + 0.90 * h_f);
		col_acc += c * wh;
		rough_acc += mix(0.94, 0.88, org_det.z) * wh;
		spec_acc += 0.09 * wh;
		slope_acc += (org_det.xy * 0.55) * wh;
		wh_sum += wh;
	}

	if (w_rural > 0.004) {
		vec3 r_col;
		float r_rough;
		float r_h;
		vec2 r_slope;
		sample_rural_fields(xz, fw_x, fw_z, w_rural, org_det, meadow, r_col, r_rough, r_h, r_slope);
		float wh = pow(w_rural, 1.25) * (0.55 + 0.90 * r_h);
		col_acc += r_col * wh;
		rough_acc += r_rough * wh;
		spec_acc += 0.09 * wh;
		slope_acc += r_slope * wh;
		wh_sum += wh;
	}

	// Aerial-distance footprint & Suburban Central Park mask for Rurban/Suburban framing.
	float aerial_t = smoothstep(0.45, 2.1, max(fw_x, fw_z));
	vec2 park_d = (xz - vec2(235.0, -105.0)) / vec2(115.0, 155.0);
	float main_park_mask = 1.0 - smoothstep(0.65, 1.08, length(park_d));
	vec2 north_pond_d = (xz - vec2(225.0, -195.0)) / vec2(85.0, 72.0);
	float north_park_mask = 1.0 - smoothstep(0.58, 1.05, length(north_pond_d));
	float suburb_park_mask = max(main_park_mask, north_park_mask);
	vec3 aerial_cream = srgb_to_lin(vec3(0.74, 0.70, 0.46)) * mix(0.95, 1.05, macro_n);

	if (w_rurban > 0.004) {
		vec3 clover = srgb_to_lin(vec3(0.32, 0.59, 0.14));
		vec3 warm_earth = srgb_to_lin(vec3(0.56, 0.47, 0.33));
		vec3 c = mix(meadow, clover, smoothstep(0.32, 0.78, macro_n) * 0.45);
		float verge_dirt = smoothstep(0.76, 0.95, mid_n) * (1.0 - org_det.z) * 0.28;
		c = mix(c, warm_earth * mix(0.92, 1.07, pave_det.z), verge_dirt);

		float flw_n = vnoise(xz * 1.45);
		float flw_mask = smoothstep(0.83, 0.93, flw_n) * smoothstep(0.36, 0.76, macro_n) * detail_fade;
		float f_pick = vnoise(xz * 0.35);
		vec3 flower_tint = mix(
			mix(srgb_to_lin(vec3(0.98, 0.70, 0.80)), srgb_to_lin(vec3(0.99, 0.97, 0.90)), smoothstep(0.25, 0.60, f_pick)),
			srgb_to_lin(vec3(0.99, 0.89, 0.42)),
			smoothstep(0.65, 0.90, f_pick)
		);
		c = mix(c, flower_tint, flw_mask * 0.52);
		c = mix(c, aerial_cream, aerial_t * (1.0 - suburb_park_mask) * 0.40);

		float h_ru = clamp(org_det.z * 0.78 + (1.0 - verge_dirt) * 0.22, 0.0, 1.0);
		float wh = pow(w_rurban, 1.25) * (0.55 + 0.90 * h_ru);
		col_acc += c * wh;
		rough_acc += mix(0.93, 0.88, org_det.z) * wh;
		spec_acc += 0.09 * wh;
		slope_acc += mix(org_det.xy * 0.46, pave_det.xy * 0.55, verge_dirt) * wh;
		wh_sum += wh;
	}

	if (w_suburb > 0.004) {
		// Lush sunny suburban lawn matched harmoniously with grass.gdshader & Central Park green.
		vec3 lawn_deep = srgb_to_lin(vec3(0.21, 0.48, 0.12));
		vec3 lawn_bright = srgb_to_lin(vec3(0.33, 0.62, 0.15));
		vec3 lawn_verge = srgb_to_lin(vec3(0.46, 0.69, 0.18));
		vec3 lawn = mix(lawn_deep, lawn_bright, macro_n);
		lawn = mix(lawn, lawn_verge, smoothstep(0.42, 0.85, mid_n) * 0.32);

		vec3 park_green = mix(srgb_to_lin(vec3(0.25, 0.56, 0.15)), srgb_to_lin(vec3(0.40, 0.68, 0.20)), macro_n);
		park_green = mix(park_green, srgb_to_lin(vec3(0.29, 0.63, 0.18)), aerial_t * 0.28);
		lawn = mix(lawn, park_green, suburb_park_mask * mix(0.75, 0.92, aerial_t));
		lawn = mix(lawn, aerial_cream, aerial_t * (1.0 - suburb_park_mask) * 0.46);

		float stripe_fade = (1.0 - smoothstep(0.35, 1.8, max(fw_x, fw_z))) * smoothstep(0.35, 0.85, w_suburb);
		float mower_stripe = sin((xz.x * 0.72 + xz.y * 0.69) * 0.78) * 0.5 + 0.5;
		lawn *= mix(1.0, mix(0.95, 1.05, mower_stripe), stripe_fade);
		lawn *= mix(0.94, 1.05, org_det.z);

		float h_s = clamp(org_det.z * 0.82 + 0.14, 0.0, 1.0);
		float wh = pow(w_suburb, 1.25) * (0.55 + 0.90 * h_s);
		col_acc += lawn * wh;
		rough_acc += mix(0.92, 0.87, mower_stripe * stripe_fade) * wh;
		spec_acc += 0.09 * wh;
		slope_acc += (org_det.xy * 0.42) * wh;
		wh_sum += wh;
	}

	if (w_peri > 0.004) {
		vec3 gravel_warm = srgb_to_lin(vec3(0.72, 0.65, 0.52)) * mix(0.92, 1.08, pave_det.z);
		vec3 apron_conc = srgb_to_lin(vec3(0.74, 0.70, 0.62)) * mix(0.94, 1.06, pave_det.z * 0.6 + mid_n * 0.4);
		vec3 hard_pad = mix(gravel_warm, apron_conc, smoothstep(0.38, 0.76, macro_n));

		float pad_bias = clamp(pave_mask + (pave_det.z - org_det.z) * 0.22, 0.0, 1.0);
		float pad_t = smoothstep(0.62, 0.96, pad_bias) * 0.38;
		vec3 c = mix(meadow, hard_pad, pad_t);

		float h_p = clamp(mix(org_det.z, pave_det.z, pad_t), 0.0, 1.0);
		float wh = pow(w_peri, 1.25) * (0.55 + 0.90 * h_p);
		col_acc += c * wh;
		rough_acc += mix(0.91, 0.86, pad_t) * wh;
		spec_acc += mix(0.14, 0.22, pad_t) * wh;
		slope_acc += mix(org_det.xy * 0.40, pave_det.xy * 0.50, pad_t) * wh;
		wh_sum += wh;
	}

	if (w_urban > 0.004) {
		// Rich stylized warm limestone & sandstone cobblestone plaza with macro tonal breakup,
		// crevice mortar AO, and crisp beveled relief that resists mid-ground moire.
		vec2 cobble_size = vec2(1.04, 0.84);
		float row_idx = floor(xz.y / cobble_size.y);
		vec2 staggered = vec2(xz.x + mod(row_idx, 2.0) * (cobble_size.x * 0.5), xz.y);
		vec2 cell_id = floor(staggered / cobble_size);
		vec2 cell_p = (fract(staggered / cobble_size) - 0.5) * cobble_size;
		float stone_var = hash21(cell_id + vec2(7.3, 19.1));
		float stone_var2 = hash21(cell_id + vec2(23.7, 5.9));
		float stone_var3 = hash21(cell_id + vec2(41.2, 13.7));

		float cobble_fade = 1.0 - smoothstep(0.14, 0.56, max(fw_x, fw_z));
		float sd_stone = sd_round_box(cell_p, cobble_size * 0.44, 0.16);
		float stone_mask = (1.0 - smoothstep(-0.04, 0.042, sd_stone)) * cobble_fade;
		float dome_t = smoothstep(0.05, -0.24, sd_stone) * cobble_fade;
		// Crevice AO kissing stone perimeter for tactile grounded relief.
		float rim_ao = mix(0.74, 1.04, smoothstep(-0.14, 0.02, -sd_stone));

		// Macro neighborhood palette shift breaks up uniform pinkish-beige plaza repetition.
		float macro_warmth = fbm3_safe(xz * 0.032 + vec2(6.1, -3.9));
		float dust_patch = smoothstep(0.54, 0.86, fbm3_safe(xz * 0.075 + vec2(-2.7, 8.3)));
		vec3 sand_light = srgb_to_lin(vec3(0.84, 0.72, 0.56));
		vec3 sand_warm = srgb_to_lin(vec3(0.74, 0.58, 0.44));
		vec3 sand_taupe = srgb_to_lin(vec3(0.61, 0.50, 0.41));
		vec3 cool_flag = srgb_to_lin(vec3(0.68, 0.66, 0.62));
		vec3 stone_col = mix(sand_taupe, sand_warm, stone_var);
		stone_col = mix(stone_col, sand_light, smoothstep(0.42, 0.90, stone_var2) * 0.62);
		stone_col = mix(stone_col, cool_flag, smoothstep(0.68, 0.95, stone_var3) * 0.46 + smoothstep(0.55, 0.88, macro_warmth) * 0.24);
		stone_col *= mix(0.90, 1.08, pave_det.z * 0.55 + macro_n * 0.45);
		stone_col *= rim_ao;
		stone_col = mix(stone_col, srgb_to_lin(vec3(0.76, 0.69, 0.56)), dust_patch * 0.16);
		vec3 mortar_col = srgb_to_lin(vec3(0.40, 0.33, 0.27));

		vec3 avg_col = mix(mix(sand_warm, sand_light, 0.32), cool_flag, macro_warmth * 0.28)
			* mix(0.90, 1.08, macro_n * 0.6 + mid_n * 0.4);
		vec3 c = mix(avg_col, mix(mortar_col, stone_col, stone_mask), cobble_fade);

		vec2 pillow_slope = normalize(cell_p + vec2(1e-4, 1e-4)) * ((1.0 - dome_t) * stone_mask * 1.15);

		float h_u = clamp((0.68 + dome_t * 0.24 + pave_det.z * 0.08), 0.0, 1.0);
		float wh = pow(w_urban, 1.25) * (0.55 + 0.90 * h_u);
		col_acc += c * wh;
		rough_acc += mix(0.80 + stone_var * 0.10, 0.94, (1.0 - stone_mask) * cobble_fade) * wh;
		spec_acc += mix(0.28, 0.14, (1.0 - stone_mask) * cobble_fade) * wh;
		slope_acc += (pave_det.xy * 0.72 + pillow_slope) * wh;
		wh_sum += wh;
	}

	if (w_mega > 0.004) {
		// Clean cool dove-gray beveled architectural terrace paving with richer panel variation.
		vec2 cell2 = floor(xz / 2.0);
		float panel_h = hash21(cell2 + vec2(31.7, 11.3));
		float bay_joint = max(
			grid_line_aa(xz.x, 4.0, 0.062, fw_x),
			grid_line_aa(xz.y, 4.0, 0.062, fw_z)
		);
		float sub_joint = max(
			grid_line_aa(xz.x, 2.0, 0.038, fw_x),
			grid_line_aa(xz.y, 2.0, 0.038, fw_z)
		);
		float bay_fade = 1.0 - smoothstep(0.65, 2.5, max(fw_x, fw_z));
		float sub_fade = 1.0 - smoothstep(0.18, 0.90, max(fw_x, fw_z));
		float joint = max(bay_joint * bay_fade, sub_joint * sub_fade * 0.52);

		vec3 slab_dark = srgb_to_lin(vec3(0.54, 0.58, 0.64));
		vec3 slab_light = srgb_to_lin(vec3(0.72, 0.75, 0.79));
		vec3 paved = mix(slab_dark, slab_light, panel_h * 0.52 + macro_n * 0.48);
		paved *= mix(0.92, 1.07, pave_det.z * 0.55 + mid_n * 0.45);
		paved = mix(paved, srgb_to_lin(vec3(0.36, 0.39, 0.44)), joint * 0.62);
		float dome_park = 1.0 - smoothstep(80.0, 135.0, length(xz - vec2(1550.0, -675.0)));
		float fort_park = 1.0 - smoothstep(48.0, 85.0, length(xz - vec2(1735.0, -10.0)));
		float coastal_edge = 1.0 - smoothstep(0.48, 0.76, water_sdf);
		float bluff_slope_park = (1.0 - smoothstep(0.78, 0.88, wn.y)) * coastal_edge;
		float park_t = clamp(max(max(dome_park, fort_park), bluff_slope_park), 0.0, 1.0)
			* smoothstep(0.12, 0.42, land_factor);
		vec3 c = mix(paved, meadow, park_t);

		vec2 fx_local = fract(xz / 2.0);
		vec2 j_slope = vec2(
			smoothstep(0.0, 0.10, fx_local.x) - smoothstep(0.90, 1.0, fx_local.x),
			smoothstep(0.0, 0.10, fx_local.y) - smoothstep(0.90, 1.0, fx_local.y)
		) * (sub_fade * 0.52 * (1.0 - park_t));

		float h_m = clamp((0.72 + pave_det.z * 0.28) * (1.0 - joint * 0.35), 0.0, 1.0);
		float wh = pow(w_mega, 1.25) * (0.55 + 0.90 * h_m);
		col_acc += c * wh;
		rough_acc += mix(mix(0.80 + panel_h * 0.06, 0.92, joint), 0.90, park_t) * wh;
		spec_acc += mix(mix(0.28, 0.16, joint), 0.12, park_t) * wh;
		slope_acc += mix(pave_det.xy * 0.62 + j_slope, org_det.xy * 0.40, park_t) * wh;
		wh_sum += wh;
	}

	float inv_wh = 1.0 / max(wh_sum, 0.0001);
	vec3 col = col_acc * inv_wh;
	float rough = rough_acc * inv_wh;
	float spec = spec_acc * inv_wh;
	vec3 world_ndelta = vec3(slope_acc.x * inv_wh, 0.0, slope_acc.y * inv_wh);

	float max_w = max(max(max(w_front, w_rural), max(w_rurban, w_suburb)), max(max(w_peri, w_urban), w_mega));
	float seam_zone = clamp((1.0 - max_w) * 1.65, 0.0, 1.0) * land_factor;
	if (seam_zone > 0.02) {
		float verge_patch = smoothstep(0.42, 0.78, mid_n) * smoothstep(0.30, 0.72, pave_det.z);
		vec3 verge_tint = mix(
			srgb_to_lin(vec3(0.56, 0.50, 0.38)),
			srgb_to_lin(vec3(0.42, 0.62, 0.24)),
			1.0 - pave_mask
		);
		col = mix(col, verge_tint * mix(0.92, 1.07, pave_det.z), seam_zone * verge_patch * 0.22);
	}

	float scree_slope = 1.0 - smoothstep(cliff_normal_threshold - 0.02, cliff_normal_threshold + 0.12, wn.y);
	float slope_rock = 1.0 - smoothstep(cliff_normal_threshold - 0.11, cliff_normal_threshold + 0.01, wn.y);
	float rock_blend = clamp(max(slope_rock, smoothstep(0.30, 0.74, rock_mask)), 0.0, 1.0);
	float scree_mask = clamp(max(scree_slope, smoothstep(0.16, 0.48, rock_mask)) * (1.0 - rock_blend * 0.85), 0.0, 1.0);

	float beach_band = 1.0 - smoothstep(sea_level + 0.95, sea_level + 2.65, h);
	float river_bank = 1.0 - smoothstep(0.42 - fw_water, 0.64 + fw_water, water_sdf + (mid_n - 0.5) * 0.12);
	float river_bed = 1.0 - smoothstep(0.37 - fw_water, 0.52 + fw_water, water_sdf);
	float wet_mask = 1.0 - smoothstep(wet_sand_height - 0.28, wet_sand_height + 0.16, h);
	float swash_wave = sin(TIME * 1.45 + dot(xz, vec2(0.42, 0.91)) * 0.32) * 0.07;
	float capillary_wet = 1.0 - smoothstep(sea_level - 0.05, sea_level + 0.42 + swash_wave, h);
	float tidal_wet = 1.0 - smoothstep(sea_level + 0.35, sea_level + 1.25, h);

	// Precompute scalar shoreline coverages so inland grass/city pixels skip rock triplanar & shore noise.
	float sand_cov = (shore_w.r > 0.004)
		? max(beach_band, (1.0 - smoothstep(0.16, 0.46, water_sdf)) * beach_band) * (1.0 - rock_blend * 0.85)
		: 0.0;
	float cliff_cov = (shore_w.g > 0.004)
		? (1.0 - smoothstep(0.24 - fw_water, 0.60 + fw_water, water_sdf)) * max(slope_rock, 0.32)
		: 0.0;
	float bas_cov = (shore_w.b > 0.004)
		? clamp(max(beach_band, 1.0 - smoothstep(0.32 - fw_water, 0.68 + fw_water, water_sdf)), 0.0, 1.0) * (1.0 - rock_blend * 0.20)
		: 0.0;
	float coast_apron = (shore_w.a > 0.004)
		? (1.0 - smoothstep(0.28 - fw_water, 0.64 + fw_water, water_sdf)) * (1.0 - smoothstep(6.8, 10.5, h))
		: 0.0;
	float wall_cov = (shore_w.a > 0.004)
		? clamp(max(coast_apron, slope_rock * (1.0 - smoothstep(7.8, 11.8, h))), 0.0, 1.0)
		: 0.0;

	bool need_sand_shore = (shore_w.r * sand_cov) > 0.001;
	bool need_cliff_shore = (shore_w.g * cliff_cov) > 0.001;
	bool need_bas_shore = (shore_w.b * bas_cov) > 0.001;
	bool need_wall_shore = (shore_w.a * wall_cov) > 0.001;

	vec4 rock_det = vec4(0.0, 0.0, 0.0, 0.5);
	bool need_rock_det = (rock_blend > 0.01) || (scree_mask > 0.01) || need_cliff_shore || need_bas_shore || need_wall_shore;
	if (need_rock_det) {
		rock_det = sample_rock_detail_triplanar(world_pos, wn, 0.09, rock_lod);
	}

	if (scree_mask > 0.01) {
		vec3 scree_col = mix(srgb_to_lin(vec3(0.53, 0.47, 0.39)), srgb_to_lin(vec3(0.70, 0.63, 0.51)), rock_det.a);
		float scree_h_blend = smoothstep(0.20, 0.78, scree_mask + (rock_det.a - 0.5) * 0.28);
		col = mix(col, scree_col, scree_h_blend * 0.72);
		rough = mix(rough, 0.91, scree_h_blend * 0.72);
		world_ndelta = mix(world_ndelta, rock_det.xyz * 1.15, scree_h_blend * 0.65);
	}

	bool has_cached_cliff = false;
	vec3 cached_cliff_col = vec3(0.0);
	vec3 cached_cliff_nd = vec3(0.0);
	bool has_cached_bas = false;
	vec3 cached_bas_col = vec3(0.0);
	vec3 cached_bas_nd = vec3(0.0);

	if (rock_blend > 0.01) {
		cached_cliff_col = sample_cliff_strata(world_pos, wn, rock_det, cached_cliff_nd);
		has_cached_cliff = true;
		vec3 rock_c = cached_cliff_col;
		vec3 rock_nd = cached_cliff_nd;
		if (shore_w.b > 0.01) {
			cached_bas_col = sample_basalt(world_pos, wn, rock_det, cached_bas_nd);
			has_cached_bas = true;
			float bas_t = smoothstep(0.10, 0.85, shore_w.b);
			rock_c = mix(rock_c, cached_bas_col, bas_t);
			rock_nd = mix(rock_nd, cached_bas_nd, bas_t);
		}
		float rb = smoothstep(0.05, 0.92, rock_blend + (rock_det.a - 0.5) * 0.22);
		col = mix(col, rock_c, rb);
		rough = mix(rough, 0.90, rb);
		spec = mix(spec, 0.20, rb);
		world_ndelta = mix(world_ndelta, rock_nd, rb);
	}

	// Tight organic mossy pebble riverbank ribbon with rich wet shoreline darkening.
	float strictly_inland = smoothstep(0.980, 0.998, land_factor) * (1.0 - smoothstep(0.05, 0.28, shore_w.a));
	float cobble_mask = river_bank * strictly_inland * (1.0 - beach_band) * (1.0 - rock_blend * 0.48);
	if (cobble_mask > 0.01) {
		float cm = smoothstep(0.14, 0.84, cobble_mask + (pave_det.z - 0.5) * 0.30);
		float peb_var = vnoise_safe(xz * 1.85);
		vec3 peb_warm = srgb_to_lin(vec3(0.56, 0.49, 0.40));
		vec3 peb_cool = srgb_to_lin(vec3(0.46, 0.46, 0.44));
		vec3 cobble_dry = mix(peb_cool, peb_warm, peb_var) * mix(0.84, 1.14, pave_det.z);
		// Lush damp mossy fringe blending riverbank pebbles softly into meadow grass.
		float moss_fringe = smoothstep(0.46, 0.64, water_sdf + (mid_n - 0.5) * 0.10) * smoothstep(0.18, 0.72, mid_n);
		cobble_dry = mix(cobble_dry, srgb_to_lin(vec3(0.25, 0.48, 0.14)), moss_fringe * 0.72);
		vec3 cobble_wet = cobble_dry * 0.46;
		float bank_wet = 1.0 - smoothstep(0.39, 0.56, water_sdf + (mid_n - 0.5) * 0.06);
		col = mix(col, mix(cobble_dry, cobble_wet, bank_wet), cm);
		rough = mix(rough, mix(0.88, 0.22, bank_wet), cm);
		spec = mix(spec, mix(0.20, 0.58, bank_wet), cm);
		world_ndelta = mix(world_ndelta, vec3(pave_det.x, 0.0, pave_det.y) * 1.25, cm);
	}

	vec3 shore_col_acc = vec3(0.0);
	float shore_rough_acc = 0.0;
	float shore_spec_acc = 0.0;
	vec3 shore_nd_acc = vec3(0.0);
	float shore_cov_acc = 0.0;

	if (need_sand_shore) {
		float r_phase = (xz.x * 0.65 + xz.y * 0.76) * 2.2 + fbm3(xz * 0.14) * 2.6;
		float ripple = sin(r_phase) * 0.5 + 0.5;
		float dripple = cos(r_phase) * (1.0 - wet_mask * 0.65) * 0.34;
		float grit = vnoise_safe(xz * 3.8);
		vec3 dry_sand = srgb_to_lin(vec3(0.89, 0.78, 0.57)) * mix(0.92, 1.06, pave_det.z * 0.55 + ripple * 0.30 + grit * 0.15);
		vec3 wet_sand = srgb_to_lin(vec3(0.47, 0.38, 0.26)) * mix(0.90, 1.08, pave_det.z);
		float wrack = smoothstep(0.18, 0.52, wet_mask) * (1.0 - smoothstep(0.55, 0.90, wet_mask)) * smoothstep(0.56, 0.88, pave_det.z);
		vec3 s_col = mix(dry_sand, wet_sand, wet_mask);
		s_col *= mix(1.0, 0.78, capillary_wet);
		s_col = mix(s_col, srgb_to_lin(vec3(0.64, 0.55, 0.40)), wrack * 0.30);
		vec3 s_nd = vec3(pave_det.x * 0.62 + 0.55 * dripple, 0.0, pave_det.y * 0.62 + 0.65 * dripple);

		float w = shore_w.r * sand_cov;
		shore_col_acc += s_col * w;
		shore_rough_acc += mix(mix(0.89, 0.26, wet_mask), 0.14, capillary_wet) * w;
		shore_spec_acc += mix(mix(0.20, 0.50, wet_mask), 0.64, capillary_wet) * w;
		shore_nd_acc += s_nd * w;
		shore_cov_acc += w;
	}

	if (need_cliff_shore) {
		vec3 c_nd = cached_cliff_nd;
		vec3 c_base = cached_cliff_col;
		if (!has_cached_cliff) {
			c_base = sample_cliff_strata(world_pos, wn, rock_det, c_nd);
		}
		vec3 c_col = c_base * mix(1.0, 0.62, tidal_wet) * mix(1.0, 0.80, capillary_wet);
		float w = shore_w.g * cliff_cov;
		shore_col_acc += c_col * w;
		shore_rough_acc += mix(mix(0.89, 0.34, tidal_wet), 0.18, capillary_wet) * w;
		shore_spec_acc += mix(mix(0.20, 0.46, tidal_wet), 0.58, capillary_wet) * w;
		shore_nd_acc += c_nd * w;
		shore_cov_acc += w;
	}

	if (need_bas_shore) {
		vec3 b_nd = cached_bas_nd;
		vec3 b_base = cached_bas_col;
		if (!has_cached_bas) {
			b_base = sample_basalt(world_pos, wn, rock_det, b_nd);
		}
		vec3 b_col = b_base * mix(1.0, 0.60, tidal_wet) * mix(1.0, 0.80, capillary_wet);
		float w = shore_w.b * bas_cov;
		shore_col_acc += b_col * w;
		shore_rough_acc += mix(mix(0.87, 0.28, tidal_wet), 0.16, capillary_wet) * w;
		shore_spec_acc += mix(mix(0.22, 0.50, tidal_wet), 0.62, capillary_wet) * w;
		shore_nd_acc += b_nd * w;
		shore_cov_acc += w;
	}

	if (need_wall_shore) {
		vec3 sw_nd;
		vec3 sw_col = sample_seawall_granite(world_pos, wn, fw_y, fw_horiz, rock_det, sw_nd);
		float coping = smoothstep(0.68, 0.88, wn.y) * (1.0 - smoothstep(0.42, 0.64, water_sdf));
		sw_col = mix(sw_col, srgb_to_lin(vec3(0.81, 0.79, 0.73)), coping * 0.62);
		float seawall_tide = (1.0 - smoothstep(sea_level + 0.15, sea_level + 1.05 + (rock_det.a - 0.5) * 0.35, h));
		sw_col *= mix(vec3(1.0), vec3(0.56, 0.62, 0.56), seawall_tide);
		float w = shore_w.a * wall_cov;
		shore_col_acc += sw_col * w;
		shore_rough_acc += mix(0.84, 0.30, seawall_tide) * w;
		shore_spec_acc += mix(0.24, 0.48, seawall_tide) * w;
		shore_nd_acc += sw_nd * w;
		shore_cov_acc += w;
	}

	if (shore_cov_acc > 0.004) {
		float cov = clamp(shore_cov_acc, 0.0, 1.0);
		float inv_cov = 1.0 / shore_cov_acc;
		col = mix(col, shore_col_acc * inv_cov, cov);
		rough = mix(rough, shore_rough_acc * inv_cov, cov);
		spec = mix(spec, shore_spec_acc * inv_cov, cov);
		world_ndelta = mix(world_ndelta, shore_nd_acc * inv_cov, cov);
	}

	// Luminous sandy-aqua submerged seabed strictly below sea_level (never creeps up dry beaches).
	vec3 caustic_emit = vec3(0.0);
	float caustic_dist = 1.0 - smoothstep(75.0, 145.0, cam_dist);
	float caustic_up = smoothstep(0.24, 0.76, max(wn.y, 0.0));
	float seabed_mask = (1.0 - smoothstep(0.08, 0.58, land_factor)) * (1.0 - smoothstep(sea_level - 0.55, sea_level + 0.08, h));
	if (seabed_mask > 0.005) {
		float sub_depth = max(sea_level - h, 0.0);
		float depth_t = clamp(sub_depth / 12.0, 0.0, 1.0);
		vec3 seabed_col = mix(
			srgb_to_lin(vec3(0.84, 0.75, 0.54)),
			srgb_to_lin(vec3(0.09, 0.42, 0.58)),
			depth_t
		) * mix(0.92, 1.08, pave_det.z);
		if (sub_depth < 11.0 && caustic_dist > 0.005) {
			float c_depth = smoothstep(0.06, 0.38, sub_depth) * (1.0 - smoothstep(5.0, 11.0, sub_depth));
			float c_val = eval_caustics(xz, TIME);
			vec3 c_tint = mix(srgb_to_lin(vec3(0.92, 1.0, 0.88)), srgb_to_lin(vec3(0.42, 0.94, 1.0)), smoothstep(1.2, 6.0, sub_depth));
			float c_amt = c_val * c_depth * caustic_dist * caustic_up * seabed_mask;
			seabed_col += c_tint * (c_amt * 0.18);
			caustic_emit += c_tint * (c_amt * 0.12);
		}
		col = mix(col, seabed_col, seabed_mask);
		rough = mix(rough, 0.90, seabed_mask);
		spec = mix(spec, 0.18, seabed_mask);
	}

	// Clear pebbled turquoise riverbed strictly beneath inland river ribbons.
	// Guard with `strictly_inland` (land_factor >= 0.98 & non-seawall) because control_tex.b
	// encodes min(river_norm, beach_norm) — without this guard dry beaches & seawall tops turn blue!
	float river_flat = smoothstep(0.72, 0.92, wn.y);
	float in_inland_river = river_bed * smoothstep(sea_level + 1.8, sea_level + 3.2, h) * river_flat * strictly_inland;
	if (in_inland_river > 0.005) {
		vec3 riverbed_col = srgb_to_lin(vec3(0.16, 0.54, 0.62)) * mix(0.88, 1.12, pave_det.z);
		if (caustic_dist > 0.005) {
			float c_val = eval_caustics(xz, TIME);
			vec3 c_tint = srgb_to_lin(vec3(0.60, 0.96, 1.0));
			float c_amt = c_val * caustic_dist * caustic_up * in_inland_river;
			riverbed_col += c_tint * (c_amt * 0.14);
			caustic_emit += c_tint * (c_amt * 0.09);
		}
		col = mix(col, riverbed_col, in_inland_river * 0.72);
		rough = mix(rough, 0.34, in_inland_river * 0.72);
	}

	// Subtle warm/joy saturation lift driven by per-biome madness and post-climax celebration.
	float local_madness = clamp(
		(w_front + w_rural) * g_biome_madness.x
		+ (w_suburb + w_rurban) * g_biome_madness.y
		+ (w_urban + w_peri) * g_biome_madness.z
		+ w_mega * g_biome_madness.w,
		0.0,
		1.0
	);
	float joy_lift = clamp(max(local_madness, g_story_celebration), 0.0, 1.0);
	if (joy_lift > 0.001) {
		float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
		col = max(mix(vec3(luma), col, 1.0 + 0.14 * joy_lift), vec3(0.0));
		col *= mix(vec3(1.0), vec3(1.06, 1.02, 0.94), joy_lift * 0.55);
	}

	float day_warm = 0.97 + 0.06 * sin(g_time_of_day * 6.2831853);
	ALBEDO = col * mix(1.0, canopy_ao, land_factor) * day_warm;
	EMISSION = caustic_emit * day_warm;
	ROUGHNESS = clamp(rough, 0.14, 0.94);
	METALLIC = 0.0;
	SPECULAR = clamp(spec, 0.09, 0.64);

	world_ndelta -= wn * dot(world_ndelta, wn);
	vec3 view_ndelta = mat3(VIEW_MATRIX) * (world_ndelta * (detail_normal_strength * detail_fade));
	NORMAL = normalize(NORMAL + view_ndelta);
}
