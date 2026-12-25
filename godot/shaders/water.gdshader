shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, specular_schlick_ggx;

// Stylized water shader supporting ocean clipmaps, pools, and flow-directed river ribbons.
// Includes reverse-Z-safe hint_depth_texture shoreline foam & Beer-Lambert depth absorption,
// dual animated procedural normal maps, and sun-direction specular glints.

uniform sampler2D depth_tex : hint_depth_texture, filter_linear_mipmap, repeat_disable;

uniform vec4 shallow_color : source_color = vec4(0.18, 0.72, 0.80, 0.82);
uniform vec4 deep_color : source_color = vec4(0.05, 0.32, 0.56, 0.94);
uniform vec4 foam_color : source_color = vec4(0.94, 0.98, 1.0, 0.95);
uniform float wave_speed : hint_range(0.1, 4.0) = 0.85;
uniform float wave_scale : hint_range(0.01, 1.0) = 0.08;
uniform float wave_height : hint_range(0.0, 0.8) = 0.14;
uniform float flow_speed_y : hint_range(-4.0, 4.0) = 0.0;
uniform vec2 flow_dir = vec2(0.0, 1.0);
uniform float absorption_depth : hint_range(0.2, 20.0) = 5.5;
uniform float foam_distance : hint_range(0.05, 4.0) = 1.35;
uniform float specular_intensity : hint_range(0.0, 3.0) = 1.15;
uniform vec3 sun_dir = vec3(0.55, 0.52, 0.65);

global uniform float g_wind_strength;

varying vec3 world_pos;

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

float wave_field(vec2 p1, vec2 p2) {
	return vnoise(p1) * 0.58 + vnoise(p2) * 0.42;
}

void vertex() {
	vec4 wp = MODEL_MATRIX * vec4(VERTEX, 1.0);
	float cam_dist = length(CAMERA_POSITION_WORLD - wp.xyz);
	float dist_fade = smoothstep(1800.0, 260.0, cam_dist);
	float wind_mul = 0.78 + clamp(g_wind_strength, 0.0, 2.0) * 0.38;
	float t = TIME * wave_speed * wind_mul;
	float w = sin(wp.x * wave_scale * 2.1 + t) * 0.5
			+ cos(wp.z * wave_scale * 1.7 - t * 1.15) * 0.5;
	VERTEX.y += w * wave_height * dist_fade;
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	float cam_dist = length(CAMERA_POSITION_WORLD - world_pos);
	float dist_fade = smoothstep(1800.0, 320.0, cam_dist);
	float wind_mul = 0.78 + clamp(g_wind_strength, 0.0, 2.0) * 0.38;
	float t = TIME * wave_speed * wind_mul;

	bool use_river_flow = abs(flow_speed_y) > 0.001;
	vec2 fdir = length(flow_dir) > 0.001 ? normalize(flow_dir) : vec2(0.0, 1.0);
	vec2 base_coord = use_river_flow ? UV : world_pos.xz;
	float uv_scale = use_river_flow ? wave_scale * 14.0 : wave_scale;

	vec2 drift1 = use_river_flow
		? (fdir * flow_speed_y * t * 0.55)
		: vec2(t * 0.22, t * 0.14);
	vec2 drift2 = use_river_flow
		? (fdir * flow_speed_y * t * 0.85 + vec2(-t * 0.09, t * 0.06))
		: vec2(-t * 0.17, t * 0.26);

	vec2 uv1 = base_coord * uv_scale + drift1;
	vec2 uv2 = base_coord * uv_scale * 2.12 + drift2;

	// Dual animated procedural normal gradient faded with camera distance to eliminate horizon aliasing.
	float eps = 0.08;
	float h0 = mix(0.5, wave_field(uv1, uv2), dist_fade);
	float hx = mix(0.5, wave_field(uv1 + vec2(eps, 0.0), uv2 + vec2(eps, 0.0)), dist_fade);
	float hz = mix(0.5, wave_field(uv1 + vec2(0.0, eps), uv2 + vec2(0.0, eps)), dist_fade);
	vec3 n_off = vec3((h0 - hx) * 1.15, 0.0, (h0 - hz) * 1.15) * dist_fade;
	vec3 water_n = normalize(NORMAL + n_off);

	// Linear scene-depth difference (safe with Godot 4.8 reverse-Z depth buffer).
	float raw_depth = texture(depth_tex, SCREEN_UV).r;
	vec4 upos = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, raw_depth, 1.0);
	float scene_view_z = upos.z / max(abs(upos.w), 1e-6) * sign(upos.w == 0.0 ? 1.0 : upos.w);
	float depth_diff = clamp(VERTEX.z - scene_view_z, 0.0, 40.0);

	// Beer-Lambert shallow-to-deep absorption + shoreline foam band.
	float depth_t = 1.0 - exp(-depth_diff / max(absorption_depth, 0.1));
	float shore_band = (1.0 - smoothstep(0.05, foam_distance, depth_diff))
		* smoothstep(0.18, 0.72, h0 + (1.0 - depth_diff / max(foam_distance, 0.1)) * 0.45)
		* mix(0.35, 1.0, dist_fade);
	float crest_foam = smoothstep(0.75, 0.91, h0) * dist_fade;
	float fresnel = pow(1.0 - clamp(dot(water_n, VIEW), 0.0, 1.0), 3.2);
	float foam = clamp(max(shore_band * 0.92, crest_foam * 0.45 + fresnel * 0.12 * dist_fade), 0.0, 1.0);

	vec3 col = mix(shallow_color.rgb, deep_color.rgb, depth_t);
	col = mix(col, shallow_color.rgb, clamp(h0 * 0.25 + fresnel * 0.35, 0.0, 1.0) * 0.5);
	col = mix(col, foam_color.rgb, foam * 0.85);

	// Crisp sun-direction specular glints in world/view space.
	vec3 view_sun = normalize((VIEW_MATRIX * vec4(normalize(sun_dir), 0.0)).xyz);
	vec3 half_v = normalize(view_sun + VIEW);
	float ndh = max(dot(water_n, half_v), 0.0);
	float glint = (pow(ndh, 220.0) * specular_intensity + pow(ndh, 48.0) * specular_intensity * 0.16)
		* mix(0.28, 1.0, dist_fade);

	ALBEDO = col;
	EMISSION = vec3(1.0, 0.95, 0.82) * glint * (1.0 - foam * 0.5);
	ROUGHNESS = mix(0.07, 0.38, foam);
	METALLIC = 0.06;
	SPECULAR = 0.82;
	ALPHA = clamp(mix(shallow_color.a, deep_color.a, depth_t) + foam * 0.22 + fresnel * 0.16, 0.35, 0.98);
	NORMAL = water_n;
}
