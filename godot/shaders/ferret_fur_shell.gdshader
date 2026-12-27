shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, diffuse_burley, specular_schlick_ggx;

// Multi-layer 3D plush fur shell pass chained via Material.next_pass on the ferret body mesh.
// Extrudes vertices smoothly outward along NORMAL scaled by COLOR.a plushness mask, hard-masked
// to zero below 0.24 so smooth inner ears, mouth, tongue, and smile seam stay shell-free.
// Uses two staggered period-wrapped teardrop tuft grids with smooth camera-distance fade so
// silhouettes stay plush and velvety without porcupine spikes, UV seams, or MSAA stippling.
// Eyelids and brows intentionally use the shell-free base fur material so eyeballs stay crisp.

uniform int shell_index : hint_range(0, 7) = 0;
uniform int shell_count : hint_range(1, 8) = 5;
uniform float fur_length_m : hint_range(0.004, 0.045) = 0.020;
uniform float base_roughness : hint_range(0.4, 1.0) = 0.92;
uniform float rim_fuzz_strength : hint_range(0.0, 0.9) = 0.52;
uniform vec3 rim_fuzz_tint : source_color = vec3(1.0, 0.92, 0.76);
uniform float subsurface_warmth : hint_range(0.0, 0.7) = 0.38;
uniform float wetness : hint_range(0.0, 1.0) = 0.0;
uniform float shake_amp : hint_range(0.0, 1.0) = 0.0;

varying vec3 v_albedo;
varying vec2 v_uv;
varying float v_raw_mask;
varying float v_shell_mask;
varying float v_shell_h;

float hash21(vec2 p) {
	p = fract(p * vec2(127.1, 311.7));
	p += dot(p, p + 34.23);
	return fract(p.x * p.y);
}

// Period-wrapped rounded teardrop tuft cone in [0.0, 1.0] so UV.x wraps seamlessly.
float eval_tuft_layer(vec2 uv, vec2 period, float seed, float radius) {
	vec2 p = uv * period;
	vec2 cell = floor(p);
	vec2 f = fract(p) - 0.5;
	vec2 wrapped = mod(cell, period);
	float rnd_h = hash21(wrapped + seed);
	vec2 jitter = (vec2(
		hash21(wrapped + seed + 13.7),
		hash21(wrapped + seed + 29.1)
	) - 0.5) * 0.34;
	vec2 dvec = f - jitter;
	// Sleek hair-flow elongation along UV.y yields silky tapered strands instead of wide scales.
	float d = length(vec2(dvec.x * 1.38, dvec.y * 0.78));
	float clump_h = mix(0.36, 1.08, rnd_h);
	return clamp((1.0 - d / radius) * clump_h, 0.0, 1.0);
}

float eval_tiled_tuft(vec2 uv, vec2 period, float seed, float radius) {
	float c0 = eval_tuft_layer(uv, period, seed, radius);
	float c1 = eval_tuft_layer(uv + vec2(0.5, 0.5) / period, period, seed + 41.3, radius);
	return max(c0, c1);
}

void vertex() {
	float count_f = max(float(shell_count), 1.0);
	float h = clamp((float(shell_index) + 1.0) / count_f, 0.0, 1.0);
	float raw_mask = clamp(COLOR.a, 0.0, 1.0);
	// Hard-zero below 0.24 so smooth inner ears, mouth, tongue, and smile seam stay razor clean.
	float shell_mask = smoothstep(0.24, 0.40, raw_mask) * raw_mask;
	float wet_t = clamp(wetness, 0.0, 1.0);
	float shake_t = clamp(shake_amp, 0.0, 1.0);

	// Wet hair flattens softly toward the body, loosening again during vigorous shake-off.
	float wet_flat = mix(1.0, 0.48, wet_t * (1.0 - shake_t * 0.65));
	float len_m = fur_length_m * shell_mask * wet_flat;
	vec3 n_dir = normalize(NORMAL);

	// Transform world-down gravity into object space (safe under uniform, non-uniform, or degenerate scaling).
	mat3 model_basis = mat3(MODEL_MATRIX);
	float det = determinant(model_basis);
	vec3 local_down = (abs(det) > 1e-6) ? (inverse(model_basis) * vec3(0.0, -1.0, 0.0)) : vec3(0.0, -1.0, 0.0);
	float ld_len = length(local_down);
	vec3 grav_dir = (ld_len > 1e-4) ? (local_down / ld_len) : vec3(0.0, -1.0, 0.0);

	// Helical nose-to-tail fur flutter when shaking off water.
	vec3 tangent_hint = cross(n_dir, grav_dir);
	float th_len = length(tangent_hint);
	vec3 shake_dir = (th_len > 1e-4) ? (tangent_hint / th_len) : vec3(1.0, 0.0, 0.0);
	float shake_phase = TIME * 42.0 + VERTEX.z * 11.0 + UV.x * 6.2831853;
	vec3 shake_off = (shake_dir * sin(shake_phase) + n_dir * (cos(shake_phase * 1.37) * 0.32))
		* (fur_length_m * 0.72 * shell_mask * h * shake_t);

	// Gentle quadratic droop combs outer tips naturally downward without pulling inner ears.
	float droop_amt = len_m * (h * h) * mix(0.22, 0.58, wet_t);
	VERTEX += n_dir * (len_m * h) + grav_dir * droop_amt + shake_off;

	v_albedo = COLOR.rgb;
	v_uv = UV;
	v_raw_mask = raw_mask;
	v_shell_mask = shell_mask;
	v_shell_h = h;
}

void fragment() {
	if (v_raw_mask < 0.24 || v_shell_mask < 0.05) {
		discard;
	}

	float h = v_shell_h;
	float wet_t = clamp(wetness, 0.0, 1.0);
	float cam_dist = length(VERTEX);
	// Dissolve outer wispy shells smoothly with distance to eliminate far MSAA shimmer & fill cost.
	float fade_start = mix(20.0, 9.5, h);
	float fade_end = mix(34.0, 16.5, h);
	float dist_fade = 1.0 - smoothstep(fade_start, fade_end, cam_dist);
	if (dist_fade <= 0.02) {
		discard;
	}

	// Slight comb shear along +UV.y hair-flow direction per shell height.
	vec2 combed_uv = v_uv - vec2(0.0, h * mix(0.016, 0.032, wet_t));
	float cone = eval_tiled_tuft(combed_uv, vec2(96.0, 18.0), 0.0, 0.62);
	if (wet_t > 0.001) {
		float cone_wet = eval_tiled_tuft(combed_uv, vec2(48.0, 11.0), 7.3, 0.56);
		cone = mix(cone, cone_wet, wet_t * 0.78);
	}

	// Remap shell cutoff from dense inner fuzz (0.14) to silky sunlit tips (0.72).
	float cutoff = mix(0.14, 0.72, h);
	float coverage = smoothstep(cutoff - 0.14, cutoff + 0.14, cone) * dist_fade;
	ALPHA = coverage;
	ALPHA_SCISSOR_THRESHOLD = 0.5;

	float ndotv = clamp(dot(normalize(NORMAL), normalize(VIEW)), 0.0, 1.0);
	float fresnel = pow(1.0 - ndotv, 2.3);

	// Softer root-to-tip AO melts adjacent shells into velvet plushness without dark scale edges.
	float root_ao = mix(0.84, 1.07, pow(h, 0.72));
	float luma_base = max(dot(v_albedo, vec3(0.299, 0.587, 0.114)), 0.16);
	vec3 warm_tip = rim_fuzz_tint * (luma_base * 1.18 + 0.04);
	vec3 col = v_albedo * root_ao;
	col = mix(col, warm_tip, h * (0.28 + 0.16 * fresnel) * v_shell_mask * (1.0 - wet_t * 0.50));

	// Wet darkening & saturation matching ferret_fur.gdshader seamlessly.
	float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
	vec3 wet_sat = mix(vec3(luma), col, 1.0 + wet_t * 0.28);
	col = mix(col, wet_sat * vec3(0.58, 0.55, 0.52), wet_t);

	ALBEDO = clamp(col, vec3(0.0), vec3(1.0));
	// Soft matte velvet finish prevents cold blue sky reflections glazing the silhouette halo.
	ROUGHNESS = mix(base_roughness, 0.58, wet_t);
	METALLIC = 0.0;
	SPECULAR = mix(0.09 + 0.04 * h, 0.26, wet_t);
	RIM = clamp(rim_fuzz_strength * mix(1.0, 0.52, wet_t) * (0.45 + 0.55 * h) * (0.65 + 0.35 * fresnel), 0.0, 0.72);
	RIM_TINT = 0.80;
	BACKLIGHT = col * vec3(1.14, 0.88, 0.64) * (subsurface_warmth * (0.55 + 0.45 * h));
}
