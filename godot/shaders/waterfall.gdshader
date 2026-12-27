shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_disabled, specular_schlick_ggx;

// Stylized vertical waterfall sheet & geyser spray shader aligned with water.gdshader's linear
// jewel turquoise-to-sapphire palette. Features multi-layer domain-warped cascading ribbons,
// analytic streak normal perturbation so sunlight carves churning water ridges, sunlit Fresnel
// aqua rim scattering, soft side-edge spray taper, and rich billowing plunge mist (AGX-calibrated).

uniform vec4 top_color : source_color = vec4(0.32, 0.84, 0.90, 0.92);
uniform vec4 deep_color : source_color = vec4(0.02, 0.42, 0.62, 0.94);
uniform vec4 foam_color : source_color = vec4(0.96, 0.99, 1.0, 0.98);
uniform float flow_speed : hint_range(0.2, 6.0) = 2.35;
uniform float streak_scale : hint_range(1.0, 16.0) = 6.2;
uniform float wobble_amp : hint_range(0.0, 0.8) = 0.18;
uniform float billow_strength : hint_range(0.0, 1.5) = 0.62;

varying vec2 v_uv;

vec3 srgb_to_lin(vec3 c) {
	return pow(max(c, vec3(0.0)), vec3(2.2));
}

float hash21(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * 0.1031);
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.x + p3.y) * p3.z);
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

// Multi-layer downward-accelerating, sideways-warped cascading curtain field.
float eval_curtain(vec2 uv, float t, float scale) {
	float drop = pow(max(uv.y, 0.001), 1.12);
	float warp = (vnoise(vec2(uv.x * scale * 0.45, drop * 2.2 - t * 0.55)) - 0.5) * 0.55;
	vec2 uv_broad = vec2(uv.x * scale * 0.62 + warp + 1.3, drop * 1.55 - t * 0.88);
	vec2 uv_mid = vec2(uv.x * scale + warp * 0.8, drop * 2.95 - t * 1.32);
	vec2 uv_fine = vec2(uv.x * scale * 2.25 - warp * 0.6 + 3.7, drop * 5.2 - t * 2.05);
	return vnoise(uv_broad) * 0.44 + vnoise(uv_mid) * 0.36 + vnoise(uv_fine) * 0.20;
}

void vertex() {
	v_uv = UV;
	float bottom_mask = smoothstep(0.55, 1.0, UV.y);
	// Pin top crest lip and taper side margins so animated wobble stays welded to cliff/river edges.
	float crest_pin = smoothstep(0.0, 0.18, UV.y);
	float side_pin = smoothstep(0.0, 0.14, UV.x) * (1.0 - smoothstep(0.86, 1.0, UV.x));
	float motion_mask = crest_pin * mix(0.25, 1.0, side_pin);
	float t = TIME * flow_speed;
	float wave = sin(UV.x * 16.0 + t * 2.1) * 0.5 + cos(UV.y * 10.0 - t * 3.8) * 0.5;
	float billow = bottom_mask * billow_strength * (0.5 + 0.5 * sin(t * 2.6 + UV.x * 11.0));
	VERTEX += NORMAL * ((wave * wobble_amp + billow * wobble_amp) * motion_mask);
}

void fragment() {
	float t = TIME * flow_speed;

	float c_center = eval_curtain(v_uv, t, streak_scale);
	float c_right = eval_curtain(v_uv + vec2(0.035, 0.0), t, streak_scale);
	float c_down = eval_curtain(v_uv + vec2(0.0, 0.025), t, streak_scale);
	float ribbons = smoothstep(0.46, 0.72, c_center);
	float fine_spark = smoothstep(0.68, 0.90, vnoise(vec2(v_uv.x * streak_scale * 2.6, v_uv.y * 6.0 - t * 2.4))) * smoothstep(0.35, 0.80, c_center);

	// Sculptural tumbling water ridge normal perturbation aligned to sheet UV frame.
	vec3 streak_n = (length(TANGENT) > 0.1 && length(BINORMAL) > 0.1)
		? (TANGENT * ((c_center - c_right) * 1.65) + BINORMAL * ((c_center - c_down) * 0.65))
		: vec3((c_center - c_right) * 1.25, (c_center - c_down) * 0.55, 0.0);
	NORMAL = normalize(NORMAL + streak_n);

	// Frothy crest lip curl, churning billowing plunge mist, & feathered spray margins.
	float crest_foam = 1.0 - smoothstep(0.0, 0.22, v_uv.y);
	float crest_fade = smoothstep(0.0, 0.05, v_uv.y);
	float mist_a = vnoise(vec2(v_uv.x * 5.2 + sin(t * 0.45), v_uv.y * 3.2 - t * 0.72));
	float mist_b = vnoise(vec2(v_uv.x * 9.5 - cos(t * 0.35), v_uv.y * 4.8 - t * 1.15) + vec2(4.2, 1.9));
	float mist_noise = mist_a * 0.62 + mist_b * 0.38;
	float bottom_foam = smoothstep(0.62, 0.96, v_uv.y + (mist_noise - 0.5) * 0.18);
	float bottom_fade = 1.0 - smoothstep(0.92, 1.0, v_uv.y);
	float side_fade = smoothstep(0.0, 0.12, v_uv.x) * (1.0 - smoothstep(0.88, 1.0, v_uv.x));
	float side_spray = (1.0 - side_fade) * smoothstep(0.42, 0.86, mist_noise);

	// Sunlit rim highlight along Fresnel edges.
	float ndv = abs(dot(normalize(NORMAL), normalize(VIEW)));
	float fresnel = pow(1.0 - clamp(ndv, 0.0, 1.0), 2.6);

	// Linear jewel turquoise-to-sapphire core matching water.gdshader under AGX.
	vec3 jewel_deep = mix(deep_color.rgb, srgb_to_lin(vec3(0.015, 0.28, 0.52)), 0.50);
	vec3 jewel_top = mix(top_color.rgb, srgb_to_lin(vec3(0.09, 0.72, 0.80)), 0.45);
	vec3 col = mix(jewel_deep, jewel_top, clamp(0.16 + (1.0 - v_uv.y) * 0.38 + crest_foam * 0.40 + fresnel * 0.28, 0.0, 1.0));

	// High-contrast cascading storybook foam ribbons & mist over saturated jewel aqua.
	float foam = clamp(
		max(ribbons * 0.88, fine_spark * 0.62) * 0.84
		+ crest_foam * 0.82
		+ bottom_foam * 0.94
		+ side_spray * 0.38
		+ fresnel * 0.24,
		0.0,
		1.0
	);
	col = mix(col, foam_color.rgb, smoothstep(0.34, 0.80, foam) * 0.95);
	vec3 rim_col = mix(srgb_to_lin(vec3(0.16, 0.82, 0.92)), foam_color.rgb, crest_foam * 0.52);

	ALBEDO = col;
	EMISSION = foam_color.rgb * (smoothstep(0.48, 0.92, foam) * 0.12 + bottom_foam * 0.08)
		+ rim_col * fresnel * 0.22
		+ jewel_top * (1.0 - foam) * 0.08;
	ROUGHNESS = mix(0.10, 0.46, foam);
	METALLIC = 0.02;
	SPECULAR = 0.58;
	float side_alpha = clamp(
		side_fade + side_spray * 0.50 * smoothstep(0.0, 0.04, v_uv.x) * (1.0 - smoothstep(0.96, 1.0, v_uv.x)),
		0.0,
		1.0
	);
	float bottom_alpha = clamp(
		bottom_fade + bottom_foam * (1.0 - smoothstep(0.93, 1.0, v_uv.y)) * 0.55,
		0.0,
		1.0
	);
	ALPHA = clamp(
		mix(max(deep_color.a, 0.86), 0.98, foam * 0.84) * crest_fade * bottom_alpha * side_alpha,
		0.0,
		1.0
	);
}
