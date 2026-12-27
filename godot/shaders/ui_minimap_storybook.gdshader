shader_type canvas_item;
render_mode blend_mix, unshaded;

// Storybook island minimap color-grading shader for the top-right toy-box HUD frame.
// Gently lifts saturation, coastal cerulean-turquoise depth, shoreline foam collar,
// soft parchment inner rim bevel, and warm vignette so the map pops like an illustrated atlas.

uniform float saturation_boost : hint_range(0.5, 2.2) = 1.48;
uniform float warmth : hint_range(-0.3, 0.3) = 0.08;
uniform float ocean_turquoise_lift : hint_range(0.0, 0.6) = 0.22;
uniform float vignette_strength : hint_range(0.0, 0.5) = 0.14;

float ocean_weight(vec3 rgb) {
	return smoothstep(0.03, 0.18, rgb.b - rgb.r) * smoothstep(0.22, 0.55, rgb.b);
}

void fragment() {
	vec4 tex = texture(TEXTURE, UV);
	vec3 col = tex.rgb;
	float is_ocean = ocean_weight(col);

	// Cheap 4-tap cardinal shoreline check creates a crisp white-aqua coastal foam halo.
	float coast_foam = 0.0;
	if (is_ocean > 0.001) {
		vec2 px = TEXTURE_PIXEL_SIZE * 1.45;
		float n_ocean = ocean_weight(texture(TEXTURE, UV + vec2(px.x, 0.0)).rgb)
			+ ocean_weight(texture(TEXTURE, UV - vec2(px.x, 0.0)).rgb)
			+ ocean_weight(texture(TEXTURE, UV + vec2(0.0, px.y)).rgb)
			+ ocean_weight(texture(TEXTURE, UV - vec2(0.0, px.y)).rgb);
		coast_foam = is_ocean * smoothstep(0.05, 0.65, 1.0 - n_ocean * 0.25);
	}

	// Lift saturation around perceptual luminance.
	float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
	col = mix(vec3(luma), col, saturation_boost);

	// Nudge ocean toward crisp sunlit cerulean-turquoise (deeper toward edges, brighter near coast).
	float edge_depth = smoothstep(0.18, 0.58, length((UV - vec2(0.5)) * vec2(1.0, 1.08)));
	vec3 turquoise_shallow = vec3(0.22, 0.85, 0.94);
	vec3 turquoise_deep = vec3(0.10, 0.66, 0.86);
	vec3 turquoise_target = mix(turquoise_shallow, turquoise_deep, edge_depth * 0.65);
	col = mix(col, mix(col, turquoise_target, 0.52), is_ocean * (ocean_turquoise_lift + 0.08));
	// Luminous coastal shallow-water foam rim along island shorelines.
	col = mix(col, vec3(0.84, 0.98, 1.0), coast_foam * 0.58);

	// Gentle sunny land bias kept lighter on bright yellows so farm grids stay clean.
	float land_mask = 1.0 - is_ocean;
	float warm_scale = land_mask * (1.0 - smoothstep(0.65, 0.95, col.r * col.g) * 0.45);
	col.r += warmth * 0.48 * warm_scale;
	col.g += warmth * 0.26 * warm_scale;
	col.b -= warmth * 0.22 * warm_scale;

	// Gentle storybook vignette + crisp warm parchment inner rim bevel.
	vec2 centered = UV - vec2(0.5);
	float dist = length(centered * vec2(1.0, 1.08));
	float vig = 1.0 - smoothstep(0.35, 0.72, dist) * vignette_strength;
	col *= vig;

	float border_d = min(min(UV.x, 1.0 - UV.x), min(UV.y, 1.0 - UV.y));
	float inner_bevel = (1.0 - smoothstep(0.0, 0.032, border_d)) * 0.22;
	col = mix(col, vec3(0.99, 0.97, 0.92), inner_bevel);

	COLOR = vec4(clamp(col, vec3(0.0), vec3(1.0)), tex.a);
}
