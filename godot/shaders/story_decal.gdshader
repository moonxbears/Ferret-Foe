shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_back, diffuse_burley, specular_schlick_ggx;

// World-space printed decal & placard shader backed by `story_print_atlas.png` (2x4 tile atlas).
// Drives "PAUSED" puddle cones, "SPECIMEN #0" placards, "999% WOBBLY" scorecards, "NO SMUDGES"
// plaques, "SILENCE" signs, "LATE?/FUN?/WOBBLE!" boards, taped kid crayon/macaroni drawings,
// and rainbow chalk murals. Supports Observation Dome frosted-glass tinting via `g_dome_frost`.

global uniform float g_dome_frost;

// Packed 2x4 atlas texture (`story_print_atlas.png`).
uniform sampler2D atlas_tex : source_color, filter_linear_mipmap, repeat_disable;
// Sub-rectangle in normalized atlas UVs: (u0, v0, u_size, v_size).
uniform vec4 uv_rect = vec4(0.0, 0.0, 1.0, 1.0);
// Opt-in frost responsiveness (0.0 = unaffected decal, 1.0 = fully frosted by `g_dome_frost`).
uniform float frost_tint : hint_range(0.0, 1.0) = 0.0;
// Optional multiplicative color tint.
uniform vec4 tint : source_color = vec4(1.0);
// Matte surface roughness for un-frosted chalk, paper, and painted signs.
uniform float roughness_val : hint_range(0.0, 1.0) = 0.88;

// Small inset keeps mipmaps from bleeding across adjacent atlas cells.
const float ATLAS_UV_PAD = 0.004;
// Gentle normal offset avoids z-fighting when laid flush on roads, walls, or glass panes.
const float SURFACE_BIAS = 0.004;

varying vec3 v_world_pos;

float frost_hash21(vec2 p) {
	p = fract(p * vec2(127.1, 311.7));
	p += dot(p, p + 34.23);
	return fract(p.x * p.y);
}

void vertex() {
	VERTEX += NORMAL * SURFACE_BIAS;
	v_world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 pad = min(vec2(ATLAS_UV_PAD), uv_rect.zw * 0.1);
	vec2 cell_uv = mix(uv_rect.xy + pad, uv_rect.xy + uv_rect.zw - pad, UV);
	vec4 tex = texture(atlas_tex, cell_uv);

	vec3 col = tex.rgb * tint.rgb;
	float alpha = tex.a * tint.a;
	float rough = roughness_val;
	float spec = 0.18;
	vec3 emission_col = vec3(0.0);

	float frost = clamp(g_dome_frost, 0.0, 1.0) * clamp(frost_tint, 0.0, 1.0);
	if (frost > 0.001) {
		float crystal = frost_hash21(floor(v_world_pos.xz * 22.0 + v_world_pos.y * 14.0));
		float rime = smoothstep(0.35, 0.92, crystal) * 0.25 + 0.75;
		vec3 frost_col = mix(vec3(0.76, 0.88, 0.98), vec3(0.94, 0.98, 1.0), rime);
		float ndv = clamp(dot(normalize(NORMAL), normalize(VIEW)), 0.0, 1.0);
		float rim = pow(1.0 - ndv, 2.5);
		vec3 rim_tint = vec3(0.84, 0.96, 1.0);
		col = mix(col, frost_col, frost * 0.72);
		col = mix(col, rim_tint, rim * frost * 0.45);
		alpha = clamp(mix(alpha, max(alpha, 0.68), frost * 0.65), 0.0, 1.0);
		rough = mix(rough, 0.26, frost * 0.85);
		spec = mix(spec, 0.62, frost * 0.85);
		emission_col = rim_tint * (0.06 + 0.16 * rim) * frost;
	}

	ALBEDO = col;
	ALPHA = alpha;
	ROUGHNESS = rough;
	METALLIC = 0.0;
	SPECULAR = spec;
	EMISSION = emission_col;
}
