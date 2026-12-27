shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_disabled, diffuse_burley, specular_schlick_ggx;

// Far-reaching opaque stylized GPU grass shader for 3 camera-snapped hex MultiMesh rings (0..240 m).
// ZERO alpha-test, ZERO alpha-blend, ZERO fragment texture lookups (full Early-Z efficiency).
//
// Baked textures bound identically across all 3 ring materials:
//   - height_tex (641x353 RF, exact 6.25 m terrain vertex spacing)
//   - grass_mask_tex (2048x1126 RGBA8: R=density, G=blade height, B=wildflower drift, A=canopy AO)

uniform sampler2D height_tex : filter_nearest, repeat_disable;
uniform sampler2D grass_mask_tex : filter_linear, repeat_disable;
uniform sampler2D biome_weights_a : hint_default_black, filter_linear, repeat_disable;
uniform sampler2D biome_weights_b : hint_default_black, filter_linear, repeat_disable;

uniform vec2 world_half_size = vec2(2000.0, 1100.0);
uniform vec2 height_map_size = vec2(641.0, 353.0);
uniform float height_map_step_m = 6.25;

uniform vec2 snap_step_xz = vec2(0.62, 1.0739);
uniform float ring_inner_start = 0.0;
uniform float ring_inner_end = 0.0;
uniform float ring_inner_warp_m = 0.0;
uniform float ring_inner_jitter_m = 0.0;
uniform float ring_outer_start = 19.0;
uniform float ring_outer_end = 31.0;
uniform float ring_outer_warp_m = 4.5;
uniform float ring_outer_jitter_m = 4.5;
uniform float blade_scale = 1.0;
uniform float reject_back_m = 6.5;
uniform float sea_level = 0.0;
uniform float min_grass_height_m = 1.55;
uniform float min_grass_normal_y = 0.72;
uniform float min_grass_density = 0.08;

global uniform float g_wind_strength;
global uniform vec2 g_wind_dir;
global uniform float g_time_of_day;
global uniform vec3 g_ferret_pos;
// Per-episode biome madness (x = Ep1, y = Ep2, z = Ep3, w = Ep4) & post-climax celebration lift.
global uniform vec4 g_biome_madness;
global uniform float g_story_celebration;
global uniform float g_shader_quality;

varying vec3 v_color;
varying vec3 v_flower_col;
varying vec3 v_view_normal;
varying float v_h;
varying float v_u;
varying float v_flower;
varying float v_dist_shade;

vec3 srgb_to_lin(vec3 c) {
	return pow(max(c, vec3(0.0)), vec3(2.2));
}

float hash21(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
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

float fbm2_fast(vec2 p) {
	float v = 0.5 * vnoise(p);
	mat2 rot = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8));
	v += 0.32 * vnoise(rot * p * 2.05 + vec2(11.3, 27.1));
	return v / 0.82;
}

// Exact match to terrain.gdshader's fbm3(vec2) and grass_maps.rs glsl_fbm3 for Rural parcel alignment.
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

vec2 height_uv_for_world(vec2 wxz) {
	vec2 grid = (wxz + world_half_size) / height_map_step_m;
	return clamp((grid + vec2(0.5)) / height_map_size, vec2(0.0), vec2(1.0));
}

// Manual bilinear filter for R32F height_tex (linear filtering is not guaranteed on all Android Vulkan GPUs).
float sample_height_bilinear(vec2 uv) {
	ivec2 tex_size = textureSize(height_tex, 0);
	ivec2 max_idx = tex_size - ivec2(1);
	vec2 pos = clamp(uv * vec2(tex_size) - vec2(0.5), vec2(0.0), vec2(max_idx));
	vec2 base = floor(pos);
	vec2 f = pos - base;
	ivec2 p00 = ivec2(base);
	ivec2 p11 = min(p00 + ivec2(1), max_idx);
	float h00 = texelFetch(height_tex, p00, 0).r;
	float h10 = texelFetch(height_tex, ivec2(p11.x, p00.y), 0).r;
	float h01 = texelFetch(height_tex, ivec2(p00.x, p11.y), 0).r;
	float h11 = texelFetch(height_tex, p11, 0).r;
	return mix(mix(h00, h10, f.x), mix(h01, h11, f.x), f.y);
}

// Match terrain.gdshader's 26.4 deg Rural patchwork parcel palette 1:1 so green pasture/hayfield
// blades blend seamlessly while cultivated wheat/oat hedgerow edges stay lush green.
vec3 eval_rural_grass_color(vec2 xz, vec3 meadow) {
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
	float edge_d = min(min(cell_local.x, parcel_size.x - cell_local.x), min(cell_local.y, parcel_size.y - cell_local.y));
	float border = 1.0 - smoothstep(1.6, 2.6, edge_d);
	vec3 hedge_col = srgb_to_lin(vec3(0.24, 0.42, 0.16));

	vec3 field_col;
	if (cell_hash < 0.56) {
		// Cultivated wheat/straw-oat interiors are suppressed in grass_maps.rs; blades on the
		// outer hedgerow border stay lush hedgerow green (never tan/khaki spikes).
		field_col = mix(meadow, hedge_col, 0.62);
	} else if (cell_hash < 0.80) {
		field_col = srgb_to_lin(vec3(0.39, 0.61, 0.21)); // fresh sage/clover pasture
	} else {
		field_col = srgb_to_lin(vec3(0.48, 0.65, 0.23)); // sunlit meadow-sage hayfield
	}
	field_col = mix(field_col, hedge_col, border * 0.88);
	return mix(meadow, field_col, 0.92);
}

void vertex() {
	vec3 inst_pos = MODEL_MATRIX[3].xyz;
	vec2 cam_xz = CAMERA_POSITION_WORLD.xz;

	// World-locked integer hex-lattice ID so cells never swim when rings snap.
	vec2 cell = vec2(
		round(inst_pos.x / snap_step_xz.x * 2.0),
		round(inst_pos.z / (snap_step_xz.y * 0.5))
	);
	float h1 = hash21(cell + vec2(1.7, 9.3));
	float h2 = hash21(cell + vec2(27.1, 4.9));
	float h3 = hash21(cell + vec2(13.3, 41.7));
	float h4 = hash21(cell + vec2(53.2, 19.8));

	vec2 jitter = (vec2(h1, h2) - 0.5) * (0.88 * snap_step_xz.x);
	vec2 wxz = inst_pos.xz + jitter;

	vec2 to_cam = wxz - cam_xz;
	float dist = length(to_cam);

	// Early-reject behind-camera and out-of-ring-bounds instances BEFORE warp noise & mask texture fetch.
	vec2 cam_fwd_raw = -INV_VIEW_MATRIX[2].xz;
	float fwd_len = length(cam_fwd_raw);
	bool behind_cam = false;
	if (fwd_len > 0.55) {
		behind_cam = dot(to_cam, cam_fwd_raw / fwd_len) < -reject_back_m;
	}
	bool out_of_bounds = (dist > ring_outer_end + ring_outer_warp_m + ring_outer_jitter_m)
		|| (ring_inner_end > 0.01 && dist < ring_inner_start - ring_inner_warp_m - ring_inner_jitter_m);

	float warp_n = 0.0;
	float ring_fade = 0.0;
	vec2 mask_uv = vec2(0.0);
	vec4 mask = vec4(0.0);
	float density = 0.0;
	bool pre_cull = behind_cam || out_of_bounds;
	if (!pre_cull) {
		// World-space organic contour warp + per-clump stagger breaking up circular LOD rings.
		warp_n = fbm2_fast(wxz * 0.028 + vec2(7.1, -3.4)) - 0.5;
		float eff_dist_inner = dist + warp_n * 2.0 * ring_inner_warp_m + (h3 - 0.5) * 2.0 * ring_inner_jitter_m;
		float eff_dist_outer = dist + warp_n * 2.0 * ring_outer_warp_m + (h3 - 0.5) * 2.0 * ring_outer_jitter_m;

		float inner_fade = (ring_inner_end > 0.01)
			? smoothstep(ring_inner_start, ring_inner_end, eff_dist_inner)
			: 1.0;
		float outer_fade = 1.0 - smoothstep(ring_outer_start, ring_outer_end, eff_dist_outer);
		ring_fade = inner_fade * outer_fade;

		if (ring_fade < min_grass_density) {
			pre_cull = true;
		} else {
			mask_uv = clamp((wxz + world_half_size) / (world_half_size * 2.0), vec2(0.0), vec2(1.0));
			mask = textureLod(grass_mask_tex, mask_uv, 0.0);
			density = mask.r;
			float vis = density * ring_fade;
			// Decouple sparse margin thinning from ring_fade so LOD crossfades never polka-dot.
			bool stoch_drop = (density < 0.55) && (h3 > clamp(density * 1.45, 0.0, 1.0));
			pre_cull = density < min_grass_density || vis < min_grass_density || stoch_drop;
		}
	}
	float ground_y = 0.0;
	vec3 terrain_normal = vec3(0.0, 1.0, 0.0);
	bool env_cull = pre_cull;
	if (!pre_cull) {
		ground_y = sample_height_bilinear(height_uv_for_world(wxz));
		if (ground_y <= sea_level + min_grass_height_m) {
			env_cull = true;
		} else if (g_shader_quality >= 0.75) {
			float h_l = sample_height_bilinear(height_uv_for_world(wxz - vec2(height_map_step_m, 0.0)));
			float h_r = sample_height_bilinear(height_uv_for_world(wxz + vec2(height_map_step_m, 0.0)));
			float h_d = sample_height_bilinear(height_uv_for_world(wxz - vec2(0.0, height_map_step_m)));
			float h_u = sample_height_bilinear(height_uv_for_world(wxz + vec2(0.0, height_map_step_m)));
			terrain_normal = normalize(vec3(h_l - h_r, height_map_step_m * 2.0, h_d - h_u));
			if (terrain_normal.y < min_grass_normal_y) {
				env_cull = true;
			}
		}
	}

	if (env_cull) {
		VERTEX = vec3(0.0);
		v_color = vec3(0.0);
		v_flower_col = vec3(1.0);
		v_view_normal = vec3(0.0, 1.0, 0.0);
		v_h = 0.0;
		v_u = 0.5;
		v_flower = 0.0;
		v_dist_shade = 0.0;
	} else {
		float blade_h_frac = UV.y;
		float blade_var = COLOR.r;
		float flower_flag = COLOR.g;
		float stiff = COLOR.b;

		// Single continuous warped distance driving all height, normal, color, flower, and backlight transitions.
		float dist_for_shade = dist + warp_n * 14.0;
		// Keep blossoms strictly near-field so 1-tri mid/far clumps never turn into giant pale wedges.
		float flower_dist_fade = 1.0 - smoothstep(18.0, 32.0, dist_for_shade);
		float is_blossom = 0.0;
		if (flower_flag > 0.5 && flower_dist_fade > 0.02) {
			float flower_drift = smoothstep(0.42, 0.78, fbm2_fast(wxz * 0.14 + vec2(-3.7, 8.2)));
			float flower_prob = clamp(max(mask.b, flower_drift * 0.36), 0.0, 1.0);
			float flower_thresh = mix(0.95, 0.78, flower_prob);
			is_blossom = step(0.18, flower_prob) * step(flower_thresh, h4);
		}

		float yaw = h3 * 6.2831853;
		float cy = cos(yaw);
		float sy = sin(yaw);

		float size_fade = smoothstep(0.0, 0.72, ring_fade) * smoothstep(0.08, 0.55, density);
		float width_fade = mix(0.68, 1.0, size_fade);
		float far_height_taper = mix(1.0, 0.80, smoothstep(55.0, 195.0, dist_for_shade));
		float inst_scale_base = mix(0.86, 1.16, h2) * blade_scale;
		float height_mult = mix(0.62, 1.06, mask.g) * far_height_taper;

		vec3 local_v = VERTEX;
		// Subtle dainty blossom tip rounding (avoids wide spiky shark-fin silhouettes).
		float petal_widen = 1.0 + is_blossom * flower_dist_fade * smoothstep(0.76, 0.90, blade_h_frac) * 0.24;
		local_v.x *= inst_scale_base * width_fade * petal_widen;
		local_v.z *= inst_scale_base * width_fade * petal_widen;
		local_v.y *= inst_scale_base * size_fade * height_mult * (1.0 + is_blossom * flower_dist_fade * 0.06);

		vec2 rot_xz = vec2(local_v.x * cy + local_v.z * sy, -local_v.x * sy + local_v.z * cy);
		vec3 blade_n = vec3(NORMAL.x * cy + NORMAL.z * sy, NORMAL.y, -NORMAL.x * sy + NORMAL.z * cy);

		// Sample biome weights once for both wind liveliness and seamless terrain/grass color matching.
		vec2 inv_world = 1.0 / (world_half_size * 2.0);
		vec2 b_warp = (vec2(
			fbm2_fast(wxz * 0.011 + vec2(3.1, -4.7)),
			fbm2_fast(wxz * 0.011 + vec2(-6.2, 2.9))
		) - 0.5) * 26.0;
		vec2 biome_uv = clamp(mask_uv + b_warp * inv_world, vec2(0.0), vec2(1.0));
		vec4 wa = textureLod(biome_weights_a, biome_uv, 0.0);
		vec4 wb = textureLod(biome_weights_b, biome_uv, 0.0);
		float bw_sum = wa.r + wa.g + wa.b + wa.a + wb.r + wb.g + wb.b;
		float local_madness = 0.0;
		if (bw_sum > 0.01) {
			float inv_m = 1.0 / bw_sum;
			local_madness = clamp(
				((wa.r + wa.g) * g_biome_madness.x
					+ (wa.b + wa.a) * g_biome_madness.y
					+ (wb.r + wb.g) * g_biome_madness.z
					+ wb.b * g_biome_madness.w) * inv_m,
				0.0,
				1.0
			);
		}
		float joy_lift = clamp(max(local_madness, g_story_celebration), 0.0, 1.0);

		// Multi-frequency rolling meadow wind gusts bending upper blade vertices (h^2).
		vec2 wdir = length(g_wind_dir) > 0.001 ? normalize(g_wind_dir) : vec2(0.85, 0.52);
		float gust_wave = sin(TIME * 1.65 + dot(wxz, wdir) * 0.14);
		float gust_macro = sin(TIME * 0.72 + dot(wxz, vec2(-wdir.y, wdir.x)) * 0.045 + h1 * 1.8);
		float ripple = sin(TIME * 3.8 + dot(wxz, vec2(0.75, 0.62)) + blade_var * 6.2831853);
		float bend_amt = (gust_wave * 0.11 + gust_macro * 0.07 + ripple * 0.028)
			* (0.45 + 0.95 * g_wind_strength)
			* (1.0 + 0.22 * joy_lift)
			* (blade_h_frac * blade_h_frac)
			* stiff
			* inst_scale_base
			* size_fade;

		rot_xz += wdir * bend_amt;
		local_v.y -= abs(bend_amt) * 0.24;

		// Soft ferret parting push radius (1.35 m) so blades brush gracefully aside underfoot.
		if (dist < 45.0) {
			vec3 blade_wpos = vec3(wxz.x + rot_xz.x, ground_y + local_v.y, wxz.y + rot_xz.y);
			vec3 from_ferret = blade_wpos - g_ferret_pos;
			float fdist_xz = length(from_ferret.xz);
			float fy_ok = 1.0 - smoothstep(0.6, 1.8, abs(from_ferret.y));
			if (fdist_xz < 1.35 && fy_ok > 0.01) {
				float push = (1.0 - smoothstep(0.15, 1.35, fdist_xz)) * fy_ok * blade_h_frac * 0.42;
				vec2 push_dir = fdist_xz > 0.001 ? from_ferret.xz / fdist_xz : wdir;
				rot_xz += push_dir * push;
				local_v.y -= push * 0.45;
			}
		}

		// Sink root slightly (-0.04 m) and pass skyward view-space normal so cull_disabled backfaces never invert.
		VERTEX = vec3(
			wxz.x + rot_xz.x - inst_pos.x,
			ground_y - 0.04 + local_v.y,
			wxz.y + rot_xz.y - inst_pos.z
		);
		float norm_blade_w = mix(0.14, 0.01, smoothstep(18.0, 95.0, dist_for_shade));
		vec3 world_n = normalize(mix(terrain_normal, normalize(blade_n), norm_blade_w));
		v_view_normal = normalize(mat3(VIEW_MATRIX) * world_n);

		// Rich sunlit velvety meadow greens matched 1:1 with terrain.gdshader (AGX-calibrated).
		float macro_n = fbm2_fast(wxz * 0.014 + vec2(4.2, -2.7));
		float mid_n = fbm2_fast(wxz * 0.068 + vec2(-1.9, 5.4));
		vec3 meadow_deep = srgb_to_lin(vec3(0.20, 0.46, 0.11));
		vec3 meadow_bright = srgb_to_lin(vec3(0.32, 0.61, 0.15));
		vec3 meadow_warm = srgb_to_lin(vec3(0.49, 0.73, 0.19));
		vec3 tip_sun = srgb_to_lin(vec3(0.62, 0.84, 0.24));

		vec3 meadow_base = mix(meadow_deep, meadow_bright, macro_n);
		meadow_base = mix(meadow_base, meadow_warm, smoothstep(0.44, 0.86, mid_n) * 0.38);

		// Reuse biome weights hoisted above so Rural golden wheat/oat parcels & Frontier sage hills match terrain seamlessly.
		vec3 base_col = meadow_base;
		vec3 tip_target = tip_sun;
		if (bw_sum > 0.01) {
			float inv_bs = 1.0 / bw_sum;
			float w_front = wa.r * inv_bs;
			float w_rural = wa.g * inv_bs;
			float w_nat = clamp(1.0 - w_front - w_rural, 0.0, 1.0);

			vec3 acc_col = meadow_base * w_nat;
			if (w_front > 0.004) {
				float elev_t = clamp((ground_y - 8.0) / 96.0, 0.0, 1.0);
				vec3 front_col = mix(srgb_to_lin(vec3(0.27, 0.46, 0.18)), srgb_to_lin(vec3(0.42, 0.56, 0.27)), smoothstep(0.0, 0.55, elev_t));
				front_col = mix(front_col, srgb_to_lin(vec3(0.58, 0.65, 0.44)), smoothstep(0.48, 0.96, elev_t));
				front_col *= mix(0.92, 1.08, mid_n);
				acc_col += front_col * w_front;
			}
			if (w_rural > 0.004) {
				acc_col += eval_rural_grass_color(wxz, meadow_base) * w_rural;
			}
			base_col = acc_col;
			// Keep blade tips harmonized green/sage across Rural and Frontier meadows.
			tip_target = mix(tip_sun, base_col * vec3(1.16, 1.24, 1.06), clamp(w_rural + w_front * 0.85, 0.0, 1.0));
		}

		// Livelier rolling golden-lime wind sheen sweeping organically across meadow hills.
		float wind_crest = smoothstep(0.15, 0.92, gust_wave * 0.55 + gust_macro * 0.45);
		float wind_sheen = wind_crest * 0.28 * clamp(g_wind_strength, 0.2, 1.3);
		vec3 tip_col = mix(base_col * 1.08, tip_target, 0.40 + blade_var * 0.30 + wind_sheen);
		tip_col *= mix(0.94, 1.08, h1);

		// Grounded root-to-tip depth gradient (eliminates floating paper wedges in close-ups)
		// while blending seamlessly back to base_col across distant hills for LOD harmony.
		vec3 col = mix(base_col * 0.80, tip_col, smoothstep(0.0, 0.84, blade_h_frac));
		float dist_velvet = smoothstep(22.0, 130.0, dist_for_shade) * 0.86;
		vec3 far_col = base_col * mix(0.95, 1.07, wind_crest * clamp(g_wind_strength, 0.2, 1.2));
		col = mix(col, far_col, dist_velvet);

		// Canopy & bush contact shade AO baked into grass_mask.a.
		float canopy_ao = clamp(mask.a, 0.72, 1.0);
		col *= canopy_ao;

		// Pass crisp pure blossom tint to fragment() so vertex-color interpolation never smears
		// green stems with cream/pink/yellow into giant beige/khaki/mauve spikes.
		vec3 f_pink = srgb_to_lin(vec3(1.00, 0.56, 0.76));
		vec3 f_cream = srgb_to_lin(vec3(0.99, 0.98, 0.94));
		vec3 f_yellow = srgb_to_lin(vec3(1.00, 0.88, 0.26));
		vec3 f_col = (h2 < 0.40) ? f_pink : ((h2 < 0.74) ? f_cream : f_yellow);

		if (joy_lift > 0.001) {
			float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
			col = max(mix(vec3(luma), col, 1.0 + 0.14 * joy_lift), vec3(0.0));
			col *= mix(vec3(1.0), vec3(1.06, 1.02, 0.94), joy_lift * 0.55);
		}

		float day_warm = 0.97 + 0.06 * sin(g_time_of_day * 6.2831853);
		v_color = col * day_warm;
		v_flower_col = f_col * mix(0.94, 1.03, canopy_ao) * day_warm;
		v_h = blade_h_frac;
		v_u = UV.x;
		v_flower = is_blossom * flower_dist_fade;
		v_dist_shade = dist_for_shade;
	}
}

void fragment() {
	// Override engine backface flip so both blade sides receive consistent skyward illumination.
	NORMAL = normalize(v_view_normal);

	// Subtle blade midrib crease shading + grounded root darkening (zero texture lookups!).
	float near_rib = 1.0 - smoothstep(14.0, 48.0, v_dist_shade);
	float midrib = mix(1.0, mix(0.92, 1.08, 1.0 - abs(v_u * 2.0 - 1.0)), near_rib);
	float root_ao = mix(0.84, 1.12, smoothstep(0.0, 0.86, v_h));

	// Crisp dainty pastel petal tip strictly inside the top ~20% of the stem (zero khaki smears).
	float petal_mask = v_flower
		* smoothstep(0.76, 0.85, v_h)
		* (1.0 - smoothstep(0.24, 0.44, abs(v_u - 0.5)));
	vec3 col = v_color * mix(root_ao * midrib, 1.0, petal_mask);
	if (petal_mask > 0.02) {
		col = mix(col, v_flower_col, petal_mask);
		if (near_rib > 0.05) {
			float center_dot = (1.0 - smoothstep(0.0, 0.16, abs(v_u - 0.5)))
				* (1.0 - smoothstep(0.0, 0.10, abs(v_h - 0.87)));
			col = mix(col, srgb_to_lin(vec3(1.00, 0.78, 0.16)), center_dot * petal_mask * near_rib * 0.85);
		}
	}

	ALBEDO = col;
	ROUGHNESS = mix(mix(0.93, 0.78, v_h), 0.78, petal_mask);
	METALLIC = 0.0;
	SPECULAR = mix(0.08, 0.14, petal_mask);
	AO_LIGHT_AFFECT = 0.35;

	// Warm golden-lime sunlit tip glow tapering smoothly across distance.
	float bl_taper = mix(1.0, 0.42, smoothstep(32.0, 155.0, v_dist_shade));
	vec3 leaf_bl = col * vec3(0.76, 0.96, 0.24) * 0.36 * (0.24 + 0.76 * v_h) * bl_taper;
	vec3 petal_bl = col * vec3(0.98, 0.90, 0.78) * 0.28;
	BACKLIGHT = mix(leaf_bl, petal_bl, petal_mask);
}
