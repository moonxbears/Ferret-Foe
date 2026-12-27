shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, diffuse_burley, specular_schlick_ggx;

// Lean mobile Vulkan/Metal island terrain shader swapped onto terrain.res at Medium/Low quality.
// Binds the 5 RGBA8 linear repeat_disable world maps with identical uniform names to terrain.gdshader
// so ShaderMaterial::set_shader() preserves every bound texture automatically.

uniform sampler2D control_tex : filter_linear, repeat_disable;
uniform sampler2D biome_weights_a : filter_linear, repeat_disable;
uniform sampler2D biome_weights_b : filter_linear, repeat_disable;
uniform sampler2D shore_weights_tex : filter_linear, repeat_disable;
uniform sampler2D grass_mask_tex : hint_default_white, filter_linear, repeat_disable;

uniform vec2 world_half_size = vec2(2000.0, 1100.0);
uniform float sea_level = 0.0;
uniform float wet_sand_height = 0.85;
uniform float cliff_normal_threshold : hint_range(0.5, 0.95) = 0.78;

global uniform float g_time_of_day;
global uniform float g_wind_strength;
global uniform vec2 g_wind_dir;
global uniform vec4 g_biome_madness;
global uniform float g_story_celebration;
global uniform float g_shader_quality;

varying vec3 world_pos;
varying vec3 world_normal;

vec3 srgb_to_lin(vec3 c) {
	return pow(max(c, vec3(0.0)), vec3(2.2));
}

// Keep hash21 identical to rust/src/world/grass_maps.rs so Rural parcels align with grass.gdshader.
float hash21(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
}

// Precision-safe scalar hash without sin (no cell jitter at +-2 km island coordinates).
float hash12_safe(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.x + p3.y) * p3.z);
}

float vnoise_safe(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	float a = hash12_safe(i);
	float b = hash12_safe(i + vec2(1.0, 0.0));
	float c = hash12_safe(i + vec2(0.0, 1.0));
	float d = hash12_safe(i + vec2(1.0, 1.0));
	return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Fast 26.4 deg Rural patchwork parcel color matching terrain.gdshader and grass.gdshader 1:1.
vec3 eval_rural_mobile(vec2 xz, vec3 meadow, float w_rural, float n_var) {
	const float field_ang = 0.46;
	float fc = cos(field_ang);
	float fs = sin(field_ang);
	vec2 rot_xz = vec2(xz.x * fc + xz.y * fs, -xz.x * fs + xz.y * fc);
	vec2 parcel_size = vec2(128.0, 96.0);
	vec2 local = mod(rot_xz, parcel_size);
	float cell_hash = hash21(floor(rot_xz / parcel_size) + vec2(17.5, 15.0));

	vec3 field_col = (cell_hash < 0.30)
		? srgb_to_lin(vec3(0.84, 0.70, 0.30))
		: ((cell_hash < 0.56)
			? srgb_to_lin(vec3(0.76, 0.65, 0.34))
			: ((cell_hash < 0.80)
				? srgb_to_lin(vec3(0.39, 0.61, 0.21))
				: srgb_to_lin(vec3(0.48, 0.65, 0.23))));

	float edge_d = min(min(local.x, parcel_size.x - local.x), min(local.y, parcel_size.y - local.y));
	float border = 1.0 - smoothstep(1.8, 3.0, edge_d);
	vec3 parcel = mix(field_col * mix(0.92, 1.08, n_var), srgb_to_lin(vec3(0.24, 0.42, 0.16)), border * 0.86);
	return mix(meadow, parcel, smoothstep(0.26, 0.82, w_rural));
}

void vertex() {
	vec4 wp = MODEL_MATRIX * vec4(VERTEX, 1.0);
	world_pos = wp.xyz;
	world_normal = normalize(mat3(MODEL_MATRIX) * NORMAL);
}

void fragment() {
	vec2 xz = world_pos.xz;
	vec2 world_uv = clamp((xz + world_half_size) / (world_half_size * 2.0), vec2(0.0), vec2(1.0));

	vec4 ctrl = texture(control_tex, world_uv);
	vec4 wa = texture(biome_weights_a, world_uv);
	vec4 wb = texture(biome_weights_b, world_uv);
	vec4 shore_w = texture(shore_weights_tex, world_uv);
	vec4 grass_mask = texture(grass_mask_tex, world_uv);

	float rock_mask = ctrl.r;
	float water_sdf = ctrl.b;
	float pave_mask = ctrl.a;
	float land_factor = wb.a;
	float canopy_ao = clamp(grass_mask.a, 0.72, 1.0);

	float inv_w = 1.0 / max(wa.r + wa.g + wa.b + wa.a + wb.r + wb.g + wb.b, 0.0001);
	float w_front = wa.r * inv_w;
	float w_rural = wa.g * inv_w;
	float w_rurban = wa.b * inv_w;
	float w_suburb = wa.a * inv_w;
	float w_peri = wb.r * inv_w;
	float w_urban = wb.g * inv_w;
	float w_mega = wb.b * inv_w;
	shore_w /= max(shore_w.r + shore_w.g + shore_w.b + shore_w.a, 0.0001);

	float h = world_pos.y;
	vec3 wn = normalize(world_normal);
	float n_var = vnoise_safe(xz * 0.022 + vec2(4.2, -2.7));
	float n_tone = mix(0.92, 1.08, n_var);

	// Sunlit illustrated meadow base matched 1:1 with grass.gdshader.
	vec3 meadow = mix(srgb_to_lin(vec3(0.20, 0.46, 0.11)), srgb_to_lin(vec3(0.32, 0.61, 0.15)), n_var);
	vec2 wdir = length(g_wind_dir) > 0.001 ? normalize(g_wind_dir) : vec2(0.85, 0.52);
	float wind_sheen = sin(TIME * 1.45 + dot(xz, wdir) * 0.12) * 0.5 + 0.5;
	meadow *= mix(0.96, 1.05, wind_sheen * clamp(g_wind_strength, 0.2, 1.2) * clamp(g_shader_quality + 0.35, 0.0, 1.0));

	float elev_t = clamp((h - 8.0) / 96.0, 0.0, 1.0);
	vec3 front_col = mix(srgb_to_lin(vec3(0.27, 0.46, 0.18)), srgb_to_lin(vec3(0.42, 0.56, 0.27)), smoothstep(0.0, 0.55, elev_t));
	front_col = mix(front_col, srgb_to_lin(vec3(0.58, 0.65, 0.44)), smoothstep(0.48, 0.96, elev_t)) * n_tone;
	vec3 rural_col = (w_rural > 0.004) ? eval_rural_mobile(xz, meadow, w_rural, n_var) : meadow;
	vec3 rurban_col = mix(meadow, srgb_to_lin(vec3(0.32, 0.59, 0.14)), n_var * 0.45);

	float suburb_park = max(
		1.0 - smoothstep(0.65, 1.08, length((xz - vec2(235.0, -105.0)) / vec2(115.0, 155.0))),
		1.0 - smoothstep(0.58, 1.05, length((xz - vec2(225.0, -195.0)) / vec2(85.0, 72.0)))
	);
	vec3 lawn = mix(srgb_to_lin(vec3(0.21, 0.48, 0.12)), srgb_to_lin(vec3(0.33, 0.62, 0.15)), n_var);
	lawn = mix(lawn, srgb_to_lin(vec3(0.28, 0.60, 0.17)), suburb_park * 0.72);
	vec3 peri_col = mix(meadow, srgb_to_lin(vec3(0.73, 0.67, 0.55)) * n_tone, smoothstep(0.60, 0.95, pave_mask) * 0.38);
	vec3 urban_col = mix(srgb_to_lin(vec3(0.70, 0.58, 0.45)), srgb_to_lin(vec3(0.80, 0.70, 0.55)), n_var);

	float mega_park = max(
		1.0 - smoothstep(80.0, 135.0, length(xz - vec2(1550.0, -675.0))),
		1.0 - smoothstep(48.0, 85.0, length(xz - vec2(1735.0, -10.0)))
	) * smoothstep(0.12, 0.42, land_factor);
	vec3 mega_col = mix(mix(srgb_to_lin(vec3(0.56, 0.60, 0.65)), srgb_to_lin(vec3(0.70, 0.73, 0.77)), n_var), meadow, mega_park);

	vec3 col = front_col * w_front + rural_col * w_rural + rurban_col * w_rurban
		+ lawn * w_suburb + peri_col * w_peri + urban_col * w_urban + mega_col * w_mega;
	float rough = mix(0.92, 0.83, clamp(w_urban + w_mega * (1.0 - mega_park), 0.0, 1.0));

	// Cliff rock slopes blended from normal threshold & baked rock mask.
	float slope_rock = 1.0 - smoothstep(cliff_normal_threshold - 0.11, cliff_normal_threshold + 0.01, wn.y);
	float rock_blend = clamp(max(slope_rock, smoothstep(0.30, 0.74, rock_mask)), 0.0, 1.0);
	if (rock_blend > 0.01) {
		vec3 cliff_col = mix(srgb_to_lin(vec3(0.50, 0.44, 0.38)), srgb_to_lin(vec3(0.66, 0.56, 0.45)), n_var);
		cliff_col = mix(cliff_col, srgb_to_lin(vec3(0.36, 0.41, 0.48)), shore_w.b * 0.65);
		col = mix(col, cliff_col, rock_blend);
		rough = mix(rough, 0.90, rock_blend);
	}

	// Sand beaches (wet band near sea level) and granite harbor seawall tint.
	float beach_band = 1.0 - smoothstep(sea_level + 0.95, sea_level + 2.65, h);
	float sand_cov = shore_w.r * beach_band * (1.0 - rock_blend * 0.85);
	if (sand_cov > 0.01) {
		float wet_mask = 1.0 - smoothstep(wet_sand_height - 0.28, wet_sand_height + 0.16, h);
		col = mix(col, mix(srgb_to_lin(vec3(0.89, 0.78, 0.57)), srgb_to_lin(vec3(0.47, 0.38, 0.26)), wet_mask) * n_tone, sand_cov);
		rough = mix(rough, mix(0.89, 0.28, wet_mask), sand_cov);
	}
	float wall_cov = shore_w.a * (1.0 - smoothstep(0.28, 0.64, water_sdf)) * (1.0 - smoothstep(6.8, 10.5, h));
	if (wall_cov > 0.01) {
		float tide = 1.0 - smoothstep(sea_level + 0.15, sea_level + 1.05, h);
		col = mix(col, srgb_to_lin(vec3(0.63, 0.61, 0.58)) * n_tone * mix(vec3(1.0), vec3(0.58, 0.63, 0.58), tide), wall_cov);
		rough = mix(rough, mix(0.84, 0.32, tide), wall_cov);
	}

	// Sandy-aqua submerged seabed strictly below sea_level & guarded turquoise inland riverbed.
	float seabed_mask = (1.0 - smoothstep(0.08, 0.58, land_factor)) * (1.0 - smoothstep(sea_level - 0.55, sea_level + 0.08, h));
	if (seabed_mask > 0.005) {
		float depth_t = clamp(max(sea_level - h, 0.0) / 12.0, 0.0, 1.0);
		col = mix(col, mix(srgb_to_lin(vec3(0.84, 0.75, 0.54)), srgb_to_lin(vec3(0.09, 0.42, 0.58)), depth_t), seabed_mask);
		rough = mix(rough, 0.90, seabed_mask);
	}
	float strictly_inland = smoothstep(0.980, 0.998, land_factor) * (1.0 - smoothstep(0.05, 0.28, shore_w.a));
	float river_bed = (1.0 - smoothstep(0.37, 0.52, water_sdf))
		* smoothstep(sea_level + 1.8, sea_level + 3.2, h)
		* smoothstep(0.72, 0.92, wn.y)
		* strictly_inland;
	if (river_bed > 0.005) {
		col = mix(col, srgb_to_lin(vec3(0.16, 0.54, 0.62)) * n_tone, river_bed * 0.72);
		rough = mix(rough, 0.34, river_bed * 0.72);
	}

	float local_madness = clamp(
		(w_front + w_rural) * g_biome_madness.x + (w_suburb + w_rurban) * g_biome_madness.y
		+ (w_urban + w_peri) * g_biome_madness.z + w_mega * g_biome_madness.w, 0.0, 1.0);
	float joy_lift = clamp(max(local_madness, g_story_celebration), 0.0, 1.0);
	if (joy_lift > 0.001) {
		float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
		col = max(mix(vec3(luma), col, 1.0 + 0.14 * joy_lift), vec3(0.0))
			* mix(vec3(1.0), vec3(1.06, 1.02, 0.94), joy_lift * 0.55);
	}

	float day_warm = 0.97 + 0.06 * sin(g_time_of_day * 6.2831853);
	ALBEDO = col * mix(1.0, canopy_ao, land_factor) * day_warm;
	ROUGHNESS = clamp(rough, 0.24, 0.94);
	METALLIC = 0.0;
	SPECULAR = 0.16;
}
