shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_disabled, specular_schlick_ggx;

// Vertical waterfall sheet & geyser spray shader with dual downward-scrolling foam streaks,
// Fresnel edge froth, bottom billow vertex wobble, and crest curl fade.

uniform vec4 top_color : source_color = vec4(0.84, 0.96, 1.0, 0.92);
uniform vec4 deep_color : source_color = vec4(0.20, 0.68, 0.88, 0.90);
uniform vec4 foam_color : source_color = vec4(0.96, 0.99, 1.0, 0.96);
uniform float flow_speed : hint_range(0.2, 6.0) = 2.2;
uniform float streak_scale : hint_range(1.0, 16.0) = 6.0;
uniform float wobble_amp : hint_range(0.0, 0.8) = 0.22;
uniform float billow_strength : hint_range(0.0, 1.5) = 0.55;

varying vec2 v_uv;

float hash21(vec2 p) {
	p = fract(p * vec2(127.1, 311.7));
	p += dot(p, p + 41.3);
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

void vertex() {
	v_uv = UV;
	// Standard UV.y = 0 at top crest, 1 at bottom plunge base.
	float bottom_mask = smoothstep(0.55, 1.0, UV.y);
	float t = TIME * flow_speed;
	float wave = sin(UV.x * 16.0 + t * 2.1) * 0.5 + cos(UV.y * 10.0 - t * 3.8) * 0.5;
	float billow = bottom_mask * billow_strength * (0.5 + 0.5 * sin(t * 2.6 + UV.x * 11.0));
	VERTEX += NORMAL * (wave * wobble_amp + billow * wobble_amp);
}

void fragment() {
	float t = TIME * flow_speed;
	// Dual vertical foam streaks scrolling downward along UV.y.
	vec2 uv1 = vec2(v_uv.x * streak_scale, v_uv.y * 2.6 - t * 1.15);
	vec2 uv2 = vec2(v_uv.x * streak_scale * 1.85 + 3.7, v_uv.y * 4.1 - t * 1.68);
	float s1 = vnoise(uv1);
	float s2 = vnoise(uv2);
	float streaks = smoothstep(0.42, 0.84, s1 * 0.62 + s2 * 0.38);

	// Crest curl fade (top) & churning mist billow (bottom).
	float crest_foam = 1.0 - smoothstep(0.0, 0.22, v_uv.y);
	float crest_fade = smoothstep(0.0, 0.06, v_uv.y);
	float bottom_foam = smoothstep(0.68, 0.98, v_uv.y);

	// Fresnel edge froth for volumetric sheet silhouette.
	float ndv = abs(dot(normalize(NORMAL), normalize(VIEW)));
	float fresnel = pow(1.0 - clamp(ndv, 0.0, 1.0), 2.1);

	vec3 col = mix(deep_color.rgb, top_color.rgb, clamp(v_uv.y * 0.35 + crest_foam * 0.75 + fresnel * 0.35, 0.0, 1.0));
	float foam = clamp(streaks * 0.82 + crest_foam * 0.75 + bottom_foam * 0.88 + fresnel * 0.55, 0.0, 1.0);
	col = mix(col, foam_color.rgb, foam * 0.86);

	ALBEDO = col;
	EMISSION = foam_color.rgb * foam * 0.14;
	ROUGHNESS = mix(0.14, 0.48, foam);
	METALLIC = 0.0;
	SPECULAR = 0.65;
	ALPHA = clamp(mix(deep_color.a, 0.98, foam * 0.75) * crest_fade, 0.0, 1.0);
}
