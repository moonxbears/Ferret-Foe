shader_type spatial;
render_mode blend_mix, depth_draw_always, cull_disabled, specular_schlick_ggx;

// Stylized water shader supporting ocean clipmaps, plunge pools, and flow-directed river ribbons.
// Features elongated wind-aligned 5-octave waves (zero leopard spots or mid-bay moire),
// reverse-Z-safe screen-space refraction with strict above-water bleeding guard, properly linear
// Beer-Lambert jewel turquoise-to-sapphire absorption, normal-guarded delicate dual-layer Voronoi
// sunlit caustics matched with terrain.gdshader, linear cerulean-to-powder-blue sky Fresnel
// reflection matching sky.gdshader, crisp twinkling sun sparkles, tight noise-broken organic
// shoreline foam lace, river bank rapids, interactive ferret ripple rings, and an underwater
// Snell's window + total-internal-reflection mirror underside (!FRONT_FACING).

uniform sampler2D depth_tex : hint_depth_texture, filter_nearest, repeat_disable;
uniform sampler2D screen_tex : hint_screen_texture, filter_linear_mipmap, repeat_disable;

uniform vec4 shallow_color : source_color = vec4(0.08, 0.72, 0.76, 0.82);
uniform vec4 deep_color : source_color = vec4(0.02, 0.34, 0.56, 0.94);
uniform vec4 foam_color : source_color = vec4(0.96, 0.99, 1.0, 0.97);
uniform float wave_speed : hint_range(0.1, 4.0) = 0.78;
uniform float wave_scale : hint_range(0.01, 1.0) = 0.08;
uniform float wave_height : hint_range(0.0, 0.8) = 0.14;
uniform float flow_speed_y : hint_range(-4.0, 4.0) = 0.0;
uniform vec2 flow_dir = vec2(0.0, 1.0);
uniform float absorption_depth : hint_range(0.2, 20.0) = 6.4;
uniform float foam_distance : hint_range(0.05, 4.0) = 1.45;
uniform float specular_intensity : hint_range(0.0, 3.0) = 0.78;
uniform vec3 sun_dir = vec3(0.55, 0.52, 0.65);

global uniform float g_wind_strength;
global uniform vec3 g_ferret_pos;
global uniform float g_time_of_day;
global uniform float g_shader_quality;

varying vec3 world_pos;

const float TAU_F = 6.28318530718;

// Convert hardcoded sRGB design palette values into linear HDR space (matches terrain/grass/sky).
vec3 srgb_to_lin(vec3 c) {
	return pow(max(c, vec3(0.0)), vec3(2.2));
}

// Precision-safe hash without sin (avoids cell jitter artifacts at +-2 km island coordinates).
vec2 caustic_hash22(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.xx + p3.yz) * p3.zy);
}

// Precision-safe value noise built on caustic_hash22 for organic foam lace & aerial swells.
float ocean_vnoise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	float a = caustic_hash22(i).x;
	float b = caustic_hash22(i + vec2(1.0, 0.0)).x;
	float c = caustic_hash22(i + vec2(0.0, 1.0)).x;
	float d = caustic_hash22(i + vec2(1.0, 1.0)).x;
	return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Single-layer jittered Voronoi filament cell matched identically to terrain.gdshader (AGX-safe).
float caustic_cell(vec2 p, float t) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	float min_d_sq = 1.0;
	for (int oy = -1; oy <= 1; oy++) {
		for (int ox = -1; ox <= 1; ox++) {
			vec2 g = vec2(float(ox), float(oy));
			vec2 h = caustic_hash22(i + g);
			vec2 pt = 0.5 + 0.38 * sin(t + TAU_F * h);
			vec2 d = g + pt - f;
			min_d_sq = min(min_d_sq, dot(d, d));
		}
	}
	return smoothstep(0.46, 0.90, sqrt(min_d_sq));
}

// Sunlit caustic web matched to terrain.gdshader (dual-layer on High, single-layer when g_shader_quality < 0.75).
float eval_caustics(vec2 xz, float t, bool high_quality) {
	vec2 warp = vec2(
		sin(xz.y * 0.38 + t * 0.45) * 0.32,
		cos(xz.x * 0.34 - t * 0.38) * 0.32
	);
	vec2 wxz = xz + warp;
	float c1 = caustic_cell(wxz * 0.58 + vec2(t * 0.06, -t * 0.04), t * 0.95);
	if (!high_quality) {
		return clamp(smoothstep(0.38, 1.00, c1 * 0.95), 0.0, 1.0);
	}
	mat2 rot_b = mat2(vec2(0.80, -0.60), vec2(0.60, 0.80));
	float c2 = caustic_cell((rot_b * wxz) * 0.94 + vec2(-t * 0.05, t * 0.07) + vec2(3.7, 1.9), -t * 0.78 + 2.1);
	float web = max(c1 * 0.78, c2 * 0.64) + (c1 * c2) * 0.45;
	return clamp(smoothstep(0.38, 1.00, web), 0.0, 1.0);
}

// Evaluate 5 diverse diagonal wave octaves (3 octaves when g_shader_quality < 0.75) with generous
// liquid domain warp and fwidth-based Nyquist anti-aliasing.
vec3 eval_waves(vec2 p, float p_fw, float t, bool river_flow, bool small_pool, vec2 fdir, float flow_v, float fine_fade, float mid_fade, bool high_quality) {
	float warp_amp = river_flow ? 0.34 : (small_pool ? 0.42 : 0.88);
	vec2 wp = p + vec2(
		sin(p.y * 0.48 + p.x * 0.22 + t * 0.32) * 0.62 + cos(p.x * 0.31 - p.y * 0.43 + t * 0.24) * 0.38,
		cos(p.x * 0.44 - p.y * 0.18 - t * 0.28) * 0.54 + sin(p.y * 0.52 + p.x * 0.27 - t * 0.21) * 0.34
	) * warp_amp;

	// Golden-angle-like diagonal directions spanning 360 deg so crests never stack as corduroy bars.
	vec2 k1 = vec2( 0.88,  0.48) * 0.92;
	vec2 k2 = vec2(-0.52,  0.85) * 1.48;
	vec2 k3 = vec2( 0.36, -0.93) * 2.25;

	vec2 p1 = river_flow ? (wp + fdir * (flow_v * t * 0.55)) : (wp + vec2( t * 0.20,  t * 0.14));
	vec2 p2 = river_flow ? (wp + fdir * (flow_v * t * 0.82) + vec2(-t * 0.08, t * 0.05)) : (wp + vec2(-t * 0.16,  t * 0.22));
	vec2 p3 = river_flow ? (wp + fdir * (flow_v * t * 1.12) + vec2( t * 0.12, 0.0)) : (wp + vec2( t * 0.18, -t * 0.15));

	float ph1 = dot(p1, k1);
	float ph2 = dot(p2, k2);
	float ph3 = dot(p3, k3);

	// Analytic Nyquist frequency fade per octave so oblique ponds and distant bays never stipple.
	float aa1 = 1.0 - smoothstep(0.65, 1.55, p_fw * length(k1));
	float aa2 = 1.0 - smoothstep(0.65, 1.55, p_fw * length(k2));
	float aa3 = 1.0 - smoothstep(0.65, 1.55, p_fw * length(k3));

	float w1 = 0.28 * aa1;
	float w2 = 0.25 * aa2;
	float w3 = 0.21 * mix(0.26, 1.0, mid_fade) * aa3;
	float wsum_raw = w1 + w2 + w3;
	float h_num = (sin(ph1) * 0.5 + 0.5) * w1
		+ (sin(ph2) * 0.5 + 0.5) * w2
		+ (sin(ph3) * 0.5 + 0.5) * w3;
	vec2 grad_num = k1 * (cos(ph1) * w1)
		+ k2 * (cos(ph2) * w2)
		+ k3 * (cos(ph3) * w3);

	if (high_quality && fine_fade > 0.001) {
		vec2 k4 = vec2(-0.94, -0.34) * 3.15;
		vec2 k5 = vec2( 0.64,  0.77) * 4.35;
		vec2 p4 = river_flow ? (wp + fdir * (flow_v * t * 1.45) + vec2(-t * 0.10, 0.0)) : (wp + vec2(-t * 0.19, -t * 0.13));
		vec2 p5 = river_flow ? (wp + fdir * (flow_v * t * 1.65) + vec2( t * 0.07, -t * 0.05)) : (wp + vec2( t * 0.14,  t * 0.19));
		float ph4 = dot(p4, k4);
		float ph5 = dot(p5, k5);
		float w4 = 0.15 * fine_fade * (1.0 - smoothstep(0.65, 1.55, p_fw * length(k4)));
		float w5 = 0.11 * fine_fade * (1.0 - smoothstep(0.65, 1.55, p_fw * length(k5)));
		wsum_raw += w4 + w5;
		h_num += (sin(ph4) * 0.5 + 0.5) * w4 + (sin(ph5) * 0.5 + 0.5) * w5;
		grad_num += k4 * (cos(ph4) * w4) + k5 * (cos(ph5) * w5);
	}

	float wsum = max(wsum_raw, 0.001);
	float total_cov = clamp(wsum_raw, 0.0, 1.0);
	float h = mix(0.5, h_num / wsum, total_cov);
	vec2 grad = grad_num * (0.5 / wsum);

	return vec3(h, grad.x, grad.y);
}

// Reconstruct view-space scene position across Forward+/Mobile (reverse-Z [0,1]) and
// Compatibility/GLES3 (forward-Z [-1,1]); returns false for far-plane sky.
bool reconstruct_scene_view_pos(vec2 uv, mat4 inv_proj, out vec3 out_view_pos) {
	float raw_depth = texture(depth_tex, uv).r;
#if CURRENT_RENDERER == RENDERER_COMPATIBILITY
	if (raw_depth >= 0.999999) {
		out_view_pos = vec3(0.0, 0.0, -1000.0);
		return false;
	}
	vec4 upos = inv_proj * vec4(uv * 2.0 - 1.0, raw_depth * 2.0 - 1.0, 1.0);
#else
	if (raw_depth <= 1e-6) {
		out_view_pos = vec3(0.0, 0.0, -1000.0);
		return false;
	}
	vec4 upos = inv_proj * vec4(uv * 2.0 - 1.0, raw_depth, 1.0);
#endif
	if (abs(upos.w) <= 1e-6) {
		out_view_pos = vec3(0.0, 0.0, -1000.0);
		return false;
	}
	out_view_pos = upos.xyz / upos.w;
	return true;
}

// Stylized linear cerulean-to-cobalt sky color matched 1:1 to godot/shaders/sky.gdshader.
vec3 eval_stylized_sky_refl(vec3 world_dir, vec3 sun_w) {
	float golden_phase = 0.5 + 0.5 * cos((g_time_of_day - 0.35) * TAU_F);
	float warmth = clamp(1.0 - golden_phase, 0.0, 1.0);
	vec3 zenith = srgb_to_lin(vec3(0.08, 0.36, 0.86));
	vec3 mid_sky = srgb_to_lin(vec3(0.18, 0.58, 0.94));
	vec3 horizon = mix(srgb_to_lin(vec3(0.60, 0.84, 0.97)), srgb_to_lin(vec3(0.98, 0.84, 0.68)), warmth * 0.36);

	float elev = clamp(world_dir.y, 0.0, 1.0);
	vec3 sky = mix(horizon, mid_sky, smoothstep(0.0, 0.24, elev));
	sky = mix(sky, zenith, smoothstep(0.18, 0.80, elev));
	float sun_dot = max(dot(world_dir, sun_w), 0.0);
	float mie = pow(sun_dot, 5.0) * (1.0 - smoothstep(0.0, 0.42, elev)) * 0.16;
	float sun_halo = pow(sun_dot, 12.0) * 0.20;
	return sky * 1.04 + srgb_to_lin(vec3(1.0, 0.96, 0.84)) * (sun_halo + mie);
}

void vertex() {
	vec4 wp = MODEL_MATRIX * vec4(VERTEX, 1.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - wp.xyz);
	float dist_fade = 1.0 - smoothstep(260.0, 1800.0, cam_dist);
	float wind_mul = 0.78 + clamp(g_wind_strength, 0.0, 2.0) * 0.34;
	float t = TIME * wave_speed * wind_mul;
	float w = sin(wp.x * wave_scale * 3.1 + wp.z * wave_scale * 1.4 + t) * 0.5
			+ cos(wp.z * wave_scale * 2.7 - wp.x * wave_scale * 1.6 - t * 1.15) * 0.5;
	// Pin river bank edges (river_mesh.rs UV.x = +-hw / 14.0) and damp small-basin vertical bob
	// so water surfaces never heave above tight carved banks, coping walls, or glass tanks.
	bool use_river_flow = abs(flow_speed_y) > 0.001;
	bool is_small_pool = (!use_river_flow) && (wave_scale > 0.15);
	float vert_amp = 0.55;
	if (use_river_flow) {
		float bank_pin = 1.0 - smoothstep(0.32, 0.78, abs(UV.x));
		vert_amp = 0.24 * bank_pin;
	} else if (is_small_pool) {
		vert_amp = 0.18;
	}
	VERTEX.y += w * wave_height * vert_amp * dist_fade;
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	bool high_quality = g_shader_quality >= 0.75;
	float cam_dist = length(CAMERA_POSITION_WORLD - world_pos);
	float dist_fade = 1.0 - smoothstep(280.0, 1300.0, cam_dist);
	float mid_fade = 1.0 - smoothstep(95.0, 380.0, cam_dist);
	float fine_fade = 1.0 - smoothstep(32.0, 150.0, cam_dist);
	float foam_vis = 1.0 - smoothstep(320.0, 1200.0, cam_dist);
	float wind_mul = 0.78 + clamp(g_wind_strength, 0.0, 2.0) * 0.34;
	float t = TIME * wave_speed * wind_mul;

	bool use_river_flow = abs(flow_speed_y) > 0.001;
	bool is_small_pool = (!use_river_flow) && (wave_scale > 0.15);
	float aerial_wave_fade = use_river_flow ? 1.0 : (1.0 - smoothstep(155.0, 440.0, cam_dist));
	float aerial_swell_blend = use_river_flow ? 0.0 : smoothstep(180.0, 560.0, cam_dist);
	float wave_fade = dist_fade * aerial_wave_fade;
	vec2 fdir = length(flow_dir) > 0.001 ? normalize(flow_dir) : vec2(0.0, 1.0);
	vec2 base_coord = use_river_flow ? UV : world_pos.xz;
	// Preserve river_mesh.rs UV contract (wave_scale * 14.0) and cap small-pool frequency so ponds never stipple.
	float eff_scale = is_small_pool ? min(wave_scale, 0.072) : wave_scale;
	float uv_scale = use_river_flow ? wave_scale * 14.0 : eff_scale * 4.4;

	vec2 wave_p = base_coord * uv_scale;
	float wave_p_fw = max(length(fwidth(wave_p)), 0.001);
	vec3 wv = (wave_fade > 0.001)
		? eval_waves(wave_p, wave_p_fw, t, use_river_flow, is_small_pool, fdir, flow_speed_y, fine_fade, mid_fade, high_quality)
		: vec3(0.5, 0.0, 0.0);
	float h0 = mix(0.5, wv.x, wave_fade * (use_river_flow ? 0.28 : (is_small_pool ? 0.45 : 1.0)));
	float grad_scale = mix(0.014, 0.048, fine_fade) * wave_fade * (use_river_flow ? 0.46 : (is_small_pool ? 0.34 : 1.0));
	vec3 world_slope = vec3(-wv.y * grad_scale, 0.0, -wv.z * grad_scale);

	// Interactive concentric ripple rings radiating from the ferret when near the water surface.
	float ferret_ripple_foam = 0.0;
	if (!use_river_flow && FRONT_FACING) {
		float dy = abs(g_ferret_pos.y - world_pos.y);
		if (dy < 1.6) {
			vec2 fd = world_pos.xz - g_ferret_pos.xz;
			float d = length(fd);
			if (d < 5.5 && d > 0.02) {
				float vert_w = 1.0 - smoothstep(0.55, 1.6, dy);
				float rad_w = (1.0 - smoothstep(2.8, 5.5, d)) * smoothstep(0.08, 0.42, d);
				float env = vert_w * rad_w;
				float phase = d * 6.8 - TIME * 5.2;
				float ring_wave = sin(phase);
				float ring_slope = cos(phase) * env * 0.16;
				vec2 dir_xz = fd / d;
				world_slope.xz -= dir_xz * ring_slope;
				float crest = smoothstep(0.52, 0.96, ring_wave) * env;
				float inner_splash = (1.0 - smoothstep(0.26, 0.96, d)) * vert_w * (0.55 + 0.45 * sin(TIME * 6.5 + atan(fd.y, fd.x) * 3.0));
				ferret_ripple_foam = clamp(max(crest * 0.72, inner_splash * 0.62), 0.0, 1.0);
			}
		}
	}

	vec3 view_slope = mat3(VIEW_MATRIX) * world_slope;
	vec3 water_n = normalize(NORMAL + view_slope);
	vec3 sun_w = normalize(sun_dir);
	vec3 view_sun = normalize((VIEW_MATRIX * vec4(sun_w, 0.0)).xyz);
	float c_fw = max(length(fwidth(world_pos.xz)), 0.001);
	float c_aa = 1.0 - smoothstep(0.06, 0.24, c_fw);

	// Underwater underside (!FRONT_FACING): clean stylized Snell's window + TIR mirror.
	// Uses procedural overhead sky instead of raw screen_tex offset so distant above-water
	// skyscrapers and skyline window grids never ghost sideways through the water underside!
	if (!FRONT_FACING) {
		vec3 under_n = -water_n;
		if (dot(under_n, VIEW) < 0.0) {
			under_n = water_n;
		}
		float ndv = clamp(dot(under_n, VIEW), 0.0, 1.0);
		float snell = smoothstep(0.50, 0.78, ndv);

		vec3 overhead_world = normalize((INV_VIEW_MATRIX * vec4(reflect(-VIEW, under_n), 0.0)).xyz);
		vec3 zenith_dir = normalize(vec3(overhead_world.x * 0.35, max(abs(overhead_world.y), 0.25), overhead_world.z * 0.35));
		vec3 sky_proc = eval_stylized_sky_refl(zenith_dir, sun_w);
		float sun_align = pow(max(dot(-VIEW, view_sun), 0.0), 14.0);
		vec3 sun_bloom = srgb_to_lin(vec3(1.0, 0.96, 0.80)) * (sun_align * 0.55 + 0.08);
		// Only blend subtle sun-sky shimmer from screen_tex strictly near overhead zenith (never horizon skyline).
		vec2 under_uv = clamp(SCREEN_UV + view_slope.xy * 0.04, vec2(0.002), vec2(0.998));
		vec3 zenith_vp;
		bool zenith_hit = reconstruct_scene_view_pos(under_uv, INV_PROJECTION_MATRIX, zenith_vp);
		float sky_only = zenith_hit ? 0.0 : smoothstep(0.68, 0.86, ndv);
		vec3 sky_through = mix(sky_proc, texture(screen_tex, under_uv).rgb, sky_only * 0.35);
		vec3 window_col = mix(sky_through, srgb_to_lin(vec3(0.32, 0.80, 0.94)), 0.32) * vec3(0.90, 1.0, 1.0) + sun_bloom;

		vec3 tir_deep = srgb_to_lin(vec3(0.02, 0.26, 0.46));
		vec3 tir_bright = srgb_to_lin(vec3(0.07, 0.58, 0.70));
		float crest_silver = smoothstep(0.64, 0.94, h0);
		vec3 tir_col = mix(tir_deep, tir_bright, smoothstep(0.18, 0.82, h0) * 0.65 + ndv * 0.22);
		tir_col = mix(tir_col, srgb_to_lin(vec3(0.52, 0.90, 0.97)), crest_silver * 0.42);

		vec3 under_col = mix(tir_col, window_col, snell);
		float rim_ring = smoothstep(0.48, 0.60, ndv) * (1.0 - smoothstep(0.62, 0.78, ndv));
		under_col = mix(under_col, srgb_to_lin(vec3(0.68, 0.96, 1.0)), rim_ring * 0.36);

		// Soft shoreline contact feathering on the underwater underside so submerged banks join cleanly
		// without masking genuine floating geometry (where scene depth behind the surface is large).
		vec3 under_scene_vp;
		bool under_has_scene = reconstruct_scene_view_pos(SCREEN_UV, INV_PROJECTION_MATRIX, under_scene_vp);
		float under_depth_diff = under_has_scene ? clamp(VERTEX.z - under_scene_vp.z, 0.0, 40.0) : 40.0;
		float under_edge_fade = smoothstep(0.0, 0.16, under_depth_diff);

		ALBEDO = vec3(0.0);
		EMISSION = under_col;
		ROUGHNESS = 0.08;
		METALLIC = 0.0;
		SPECULAR = 0.0;
		ALPHA = under_edge_fade;
		NORMAL = under_n;
	} else {
		// Above-water surface (FRONT_FACING): reverse-Z depth difference & guarded refraction.
		vec3 base_view_pos;
		bool base_has_surface = reconstruct_scene_view_pos(SCREEN_UV, INV_PROJECTION_MATRIX, base_view_pos);
		float depth_diff = base_has_surface ? clamp(VERTEX.z - base_view_pos.z, 0.0, 40.0) : 40.0;

		float refract_strength = use_river_flow ? 0.22 : (is_small_pool ? 0.16 : 0.30);
		vec2 refract_offset = world_slope.xz * refract_strength * smoothstep(0.0, 0.70, depth_diff) * dist_fade;
		vec2 refract_uv = SCREEN_UV;
		vec3 refract_view_pos = base_view_pos;
		bool refract_has_surface = base_has_surface;
		float refract_depth_diff = depth_diff;
		if (dot(refract_offset, refract_offset) > 1.0e-10) {
			vec2 candidate_uv = clamp(SCREEN_UV + refract_offset, vec2(0.002), vec2(0.998));
			vec3 cand_vp;
			bool cand_has_surface = reconstruct_scene_view_pos(candidate_uv, INV_PROJECTION_MATRIX, cand_vp);
			float cand_depth_diff = cand_has_surface ? clamp(VERTEX.z - cand_vp.z, 0.0, 40.0) : 40.0;
			// Strict guard: never bleed above-water piers, boats, or the ferret into refracted water.
			if (cand_depth_diff > 0.03) {
				refract_uv = candidate_uv;
				refract_view_pos = cand_vp;
				refract_has_surface = cand_has_surface;
				refract_depth_diff = cand_depth_diff;
			}
		}

		// Estimate submerged surface normal from depth derivatives so vertical rocks never get zebra-striped by caustics.
		vec3 scene_ddx = dFdx(refract_view_pos);
		vec3 scene_ddy = dFdy(refract_view_pos);
		vec3 scene_view_n = normalize(cross(scene_ddx, scene_ddy) + vec3(0.0, 0.0, 1e-5));
		vec3 scene_world_n = normalize(mat3(INV_VIEW_MATRIX) * scene_view_n);
		float caustic_up_guard = smoothstep(0.28, 0.72, abs(scene_world_n.y))
			* (1.0 - smoothstep(0.65, 2.2, length(scene_ddx) + length(scene_ddy)));

		vec3 refracted_scene = texture(screen_tex, refract_uv).rgb;

		// Properly linear jewel turquoise-to-sapphire Beer-Lambert absorption.
		float depth_t = 1.0 - exp(-refract_depth_diff / max(absorption_depth * (is_small_pool ? 0.55 : 0.75), 0.1));
		float abs_scale = max(absorption_depth * (is_small_pool ? 0.16 : 0.21), 0.14);
		vec3 absorption_tint = exp(-refract_depth_diff * vec3(0.72, 0.16, 0.08) / abs_scale);
		vec3 jewel_shallow = mix(shallow_color.rgb, srgb_to_lin(vec3(0.04, 0.58, 0.66)), 0.52);
		vec3 jewel_deep = mix(deep_color.rgb, srgb_to_lin(vec3(0.015, 0.23, 0.46)), 0.56);

		// Delicate dual-layer sunlit caustics projected cleanly onto flat submerged beds only.
		// Distance/pixel-footprint AA fades fine caustic filaments smoothly before oblique ponds can stipple.
		vec3 caustics = vec3(0.0);
		if (refract_has_surface && refract_depth_diff < 11.0 && cam_dist < 145.0 && caustic_up_guard > 0.02 && c_aa > 0.01) {
			vec3 scene_world_pos = (INV_VIEW_MATRIX * vec4(refract_view_pos, 1.0)).xyz;
			float c_depth = smoothstep(0.08, 0.34, refract_depth_diff) * (1.0 - smoothstep(5.0, 11.0, refract_depth_diff));
			float c_dist = 1.0 - smoothstep(75.0, 145.0, cam_dist);
			float c_val = eval_caustics(scene_world_pos.xz, TIME, high_quality);
			vec3 c_tint = mix(srgb_to_lin(vec3(0.92, 1.0, 0.88)), srgb_to_lin(vec3(0.38, 0.92, 1.0)), smoothstep(1.2, 6.0, refract_depth_diff));
			caustics = c_tint * (c_val * c_depth * c_dist * c_aa * caustic_up_guard * (use_river_flow ? 0.16 : (is_small_pool ? 0.12 : 0.24)));
		}

		vec3 transmitted = mix(refracted_scene * absorption_tint, jewel_deep, depth_t * (is_small_pool ? 0.68 : 0.54)) + caustics;

		// Tight, organic, noise-broken shoreline & pier foam lace (zero frosted pond halos or zebra rock rings!).
		float edge_fade = smoothstep(0.0, is_small_pool ? 0.20 : (use_river_flow ? 0.22 : 0.14), depth_diff);
		float foam_reach = use_river_flow
			? (min(max(foam_distance, 0.35), 0.95) * 0.42)
			: (is_small_pool ? 0.36 : min(max(foam_distance, 0.45), 1.45) * 0.58);
		float shore_foam = 0.0;
		if (foam_vis > 0.001 && depth_diff < foam_reach + 0.30) {
			float lace_n1 = ocean_vnoise(world_pos.xz * 1.45 + vec2(t * 0.18, -t * 0.14));
			float lace_n2 = ocean_vnoise(world_pos.xz * 3.10 + vec2(-t * 0.24, t * 0.20) + vec2(7.3, 4.1));
			float lace = lace_n1 * 0.62 + lace_n2 * 0.38;

			float norm_d = clamp((depth_diff + (lace - 0.5) * 0.22) / max(foam_reach, 0.1), 0.0, 1.0);
			float inner_collar = (1.0 - smoothstep(0.06, 0.34, norm_d))
				* edge_fade
				* smoothstep(0.30, 0.72, lace + (1.0 - norm_d) * 0.42)
				* (is_small_pool ? 0.58 : 0.86);

			// Subtle broken secondary receding ocean curl (disabled on rivers & small pools).
			float trail_band = smoothstep(0.56, 0.70, norm_d) * (1.0 - smoothstep(0.76, 0.92, norm_d));
			float trail_break = smoothstep(0.52, 0.82, lace_n2 * 0.65 + (0.5 + 0.5 * sin(depth_diff * 4.2 - TIME * 1.6)) * 0.35);
			float outer_collar = (use_river_flow || is_small_pool)
				? 0.0
				: (trail_band * trail_break * 0.42);

			// Flowing white rapid streaks hugging shallow river banks.
			float river_rapids = 0.0;
			if (use_river_flow) {
				float bank_zone = (1.0 - smoothstep(0.18, 0.92, norm_d)) * edge_fade;
				float streak = sin(UV.y * wave_scale * 54.0 - TIME * flow_speed_y * 4.4 + lace * 3.8) * 0.5 + 0.5;
				river_rapids = bank_zone * smoothstep(0.68, 0.94, streak * 0.62 + lace * 0.52) * 0.48;
			}

			shore_foam = clamp(max(max(inner_collar, outer_collar), river_rapids), 0.0, 1.0)
				* foam_vis
				* (use_river_flow ? 0.78 : 0.88);
		}
		float crest_foam = (use_river_flow || is_small_pool) ? 0.0 : (smoothstep(0.84, 0.97, h0) * fine_fade * 0.14);
		float foam = clamp(max(max(shore_foam, crest_foam), ferret_ripple_foam * edge_fade), 0.0, 1.0);

		// Jewel turquoise-to-sapphire water body with soft organic wave highlights.
		vec3 surface_col = mix(jewel_shallow, jewel_deep, smoothstep(0.0, 0.92, depth_t));
		vec3 aqua_mid = srgb_to_lin(vec3(0.08, 0.62, 0.72));
		vec3 aqua_bright = srgb_to_lin(vec3(0.28, 0.82, 0.88));
		float band_1 = smoothstep(0.58, 0.86, h0) * (use_river_flow ? 0.09 : (is_small_pool ? 0.08 : (0.12 * aerial_wave_fade)));
		float band_2 = smoothstep(0.80, 0.96, h0) * (use_river_flow ? 0.05 : (is_small_pool ? 0.04 : (0.08 * aerial_wave_fade))) * mid_fade;
		surface_col = mix(surface_col, aqua_mid, band_1);
		surface_col = mix(surface_col, aqua_bright, band_2);

		if (aerial_swell_blend > 0.001) {
			// Gentle diagonal cross-wind ocean swell streaks (no blotchy spots or corduroy bars).
			float s1 = ocean_vnoise(vec2(world_pos.x * 0.0045 + world_pos.z * 0.0032 + t * 0.016, -world_pos.x * 0.0028 + world_pos.z * 0.0072 - t * 0.012));
			float s2 = ocean_vnoise(vec2(world_pos.x * 0.0092 - world_pos.z * 0.0064 - t * 0.013, world_pos.x * 0.0055 + world_pos.z * 0.0110 + t * 0.014) + vec2(11.3, 4.7));
			float swell = s1 * 0.62 + s2 * 0.38;
			vec3 current_tint = mix(jewel_deep, srgb_to_lin(vec3(0.05, 0.44, 0.66)), smoothstep(0.32, 0.78, swell));
			surface_col = mix(surface_col, current_tint, aerial_swell_blend * 0.30);
		}
		float pale_shallow = is_small_pool ? 0.0 : ((1.0 - smoothstep(0.0, 0.20, depth_diff)) * edge_fade * 0.05);
		surface_col = mix(surface_col, srgb_to_lin(vec3(0.16, 0.68, 0.76)), pale_shallow);
		surface_col = mix(surface_col, foam_color.rgb, foam * 0.90);

		// Clean physically inspired Schlick Fresnel sky reflection aligned to sky.gdshader.
		float ndv = clamp(dot(water_n, VIEW), 0.0, 1.0);
		float fresnel = 0.025 + 0.975 * pow(1.0 - ndv, 4.2);
		vec3 refl_world = normalize((INV_VIEW_MATRIX * vec4(reflect(-VIEW, water_n), 0.0)).xyz);
		vec3 sky_refl = eval_stylized_sky_refl(refl_world, sun_w);
		float sky_refl_amt = clamp(fresnel * (use_river_flow ? 0.38 : 0.64) * (1.0 - foam * 0.88), 0.0, 0.72);

		// Twinkling AGX-safe sun sparkles modulated by fine capillary wave shimmer.
		vec3 half_v = normalize(view_sun + VIEW);
		float ndh = max(dot(water_n, half_v), 0.0);
		float sparkle_term = 0.0;
		if (ndh > 0.85) {
			float sparkle_n = 0.65 + 0.55 * ocean_vnoise(world_pos.xz * 2.2 + vec2(t * 0.8, -t * 0.6));
			sparkle_term = pow(ndh, 240.0) * specular_intensity * 1.15 * sparkle_n;
		}
		float glint = (sparkle_term + pow(ndh, 36.0) * specular_intensity * 0.14)
			* mix(0.22, 1.0, fine_fade)
			* (1.0 - foam * 0.82);

		// Energy-conserved split so DirectionalLight shadows fall on ALBEDO while refraction, sky Fresnel,
		// and sun glints ride cleanly in EMISSION without milky washout or glowing cyan boulder halos.
		float surface_opacity = is_small_pool
			? clamp(mix(0.46, 0.80, depth_t) + foam * 0.48, 0.0, 0.96)
			: clamp(mix(0.28, 0.72, depth_t) + pale_shallow * 0.12 + foam * 0.72, 0.0, 0.96);
		vec3 body_emission = transmitted * (1.0 - surface_opacity) * (1.0 - sky_refl_amt * 0.78);
		vec3 foam_emit = foam_color.rgb * (foam * 0.06 + ferret_ripple_foam * 0.08);

		ALBEDO = surface_col * surface_opacity * (1.0 - sky_refl_amt * 0.35);
		EMISSION = body_emission + sky_refl * sky_refl_amt + srgb_to_lin(vec3(1.0, 0.98, 0.92)) * glint + foam_emit;
		ROUGHNESS = mix(0.12, 0.48, foam);
		METALLIC = 0.02;
		SPECULAR = 0.42;
		ALPHA = edge_fade;
		NORMAL = water_n;
	}
}
