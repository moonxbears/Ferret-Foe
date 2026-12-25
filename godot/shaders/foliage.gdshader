shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_disabled, diffuse_burley, specular_schlick_ggx;

// Stylized vertex-colored foliage shader for single-surface trees, bushes, and grass cards.
// Reads COLOR.rgb for albedo, COLOR.a as wind height mask (0 = grounded trunk, 1 = canopy tip),
// and optional INSTANCE_CUSTOM.rgb when INSTANCE_CUSTOM.a > 0.01 for per-instance tinting.

global uniform float g_wind_strength;
global uniform vec2 g_wind_dir;

uniform float sway_amp : hint_range(0.0, 1.0) = 0.24;
uniform float sway_speed : hint_range(0.2, 5.0) = 1.6;
uniform float flutter_amp : hint_range(0.0, 0.2) = 0.045;
uniform float ao_darkness : hint_range(0.0, 0.6) = 0.34;
uniform float translucency : hint_range(0.0, 1.5) = 0.55;

varying vec3 v_albedo;
varying float v_height_mask;

void vertex() {
	float height_mask = clamp(COLOR.a, 0.0, 1.0);
	v_height_mask = height_mask;

	vec3 inst_origin = MODEL_MATRIX[3].xyz;
	float phase = dot(inst_origin.xz, vec2(0.13, 0.19)) + VERTEX.x * 0.37 + VERTEX.z * 0.29;
	vec2 wdir = length(g_wind_dir) > 0.001 ? normalize(g_wind_dir) : vec2(0.85, 0.52);

	float gust = sin(TIME * sway_speed + phase) * 0.7 + sin(TIME * sway_speed * 2.1 + phase * 1.9) * 0.3;
	float flutter = sin(TIME * sway_speed * 4.3 + dot(VERTEX.xyz, vec3(3.1, 2.7, 3.7)) + phase);
	float sway = (gust * sway_amp + flutter * flutter_amp) * g_wind_strength * height_mask * height_mask;

	VERTEX.x += wdir.x * sway;
	VERTEX.z += wdir.y * sway;
	VERTEX.y -= abs(sway) * 0.12;

	// Use COLOR.rgb directly, optionally tinted by INSTANCE_CUSTOM.rgb when alpha flag is set.
	vec3 base_col = COLOR.rgb;
	if (INSTANCE_CUSTOM.a > 0.01) {
		base_col *= mix(vec3(1.0), INSTANCE_CUSTOM.rgb, clamp(INSTANCE_CUSTOM.a, 0.0, 1.0));
	}
	v_albedo = base_col;
}

void fragment() {
	// Vertical crown ambient occlusion (darker inside lower boughs, brighter at sunlit crown).
	float ao = mix(1.0 - ao_darkness, 1.06, smoothstep(0.05, 0.90, v_height_mask));
	vec3 col = v_albedo * ao;

	ALBEDO = col;
	ROUGHNESS = 0.82;
	METALLIC = 0.0;
	SPECULAR = 0.22;
	// Backlit subsurface warmth driven automatically by directional sun lighting.
	BACKLIGHT = col * vec3(0.55, 0.78, 0.24) * translucency * (0.45 + 0.55 * v_height_mask);
}
