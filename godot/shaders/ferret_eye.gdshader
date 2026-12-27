shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, diffuse_burley, specular_schlick_ggx;

// Stylized Pixar ferret eye shader supporting both sclera and iris/pupil modes.
// Uses controlled low sky-reflection specular so chestnut-amber irises and jet-black pupils
// never wash out pale blue outdoors under bright sky ambient.
//
// Mesh UV contracts:
// - eye_mode == 0 (sclera): UV.y = 0.0 at top (+Y) to 1.0 at bottom (-Y) for upper-lid AO.
// - eye_mode == 1 (iris_pupil_cap): centered at UV (0.5, 0.5) with radius 0.5 at the outer
//   limbal edge so length((UV - 0.5) * 2.0) maps 0.0 (pupil center) -> 1.0 (outer iris rim).

uniform int eye_mode : hint_range(0, 1) = 0;
uniform vec3 sclera_tint : source_color = vec3(0.97, 0.95, 0.91);
uniform vec3 iris_chestnut_color : source_color = vec3(0.32, 0.16, 0.08);
uniform vec3 iris_amber_color : source_color = vec3(0.68, 0.39, 0.14);
uniform vec3 pupil_color : source_color = vec3(0.025, 0.018, 0.015);
uniform vec3 limbal_color : source_color = vec3(0.07, 0.035, 0.02);
uniform float pupil_radius : hint_range(0.25, 0.72) = 0.50;
uniform float upper_lid_ao_strength : hint_range(0.0, 0.85) = 0.44;
uniform float caustic_strength : hint_range(0.0, 1.2) = 0.82;
uniform float catchlight_brightness : hint_range(0.0, 1.2) = 0.92;

varying vec2 v_uv;
varying vec3 v_local_nrm;

float hash21(vec2 p) {
	p = fract(p * vec2(127.1, 311.7));
	p += dot(p, p + 34.23);
	return fract(p.x * p.y);
}

float value_noise(vec2 p) {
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
	v_local_nrm = normalize(NORMAL);
}

void fragment() {
	if (eye_mode == 0) {
		// Sclera: warm porcelain ivory with soft upper-eyelid ambient shadow and recessed corner falloff.
		float rim_ao = mix(0.66, 1.0, smoothstep(-0.15, 0.62, v_local_nrm.z));
		float top_ao = mix(1.0 - upper_lid_ao_strength, 1.0, smoothstep(0.14, 0.50, v_uv.y));
		vec3 corner_tint = vec3(0.90, 0.82, 0.79);
		vec3 col = mix(corner_tint * sclera_tint, sclera_tint, rim_ao);
		col *= top_ao;

		ALBEDO = clamp(col, vec3(0.0), vec3(1.0));
		ROUGHNESS = 0.24;
		METALLIC = 0.0;
		// Low specular avoids turning the sclera into a blue sky mirror outdoors.
		SPECULAR = 0.12;
		EMISSION = vec3(0.0);
	} else {
		// Iris/pupil cap radial mapping strictly per contract: length((UV - 0.5) * 2.0) in [0..1].
		vec2 radial_uv = (v_uv - vec2(0.5)) * 2.0;
		float r = clamp(length(radial_uv), 0.0, 1.25);
		float ang = atan(radial_uv.y, radial_uv.x);

		// True head-local eye direction scaled by contract radius `r` so upper-lid AO,
		// lower caustic crescent, and dual catchlights always orient to +Y up.
		float nxy_len = length(v_local_nrm.xy);
		vec2 eye_dir = (nxy_len > 1e-4) ? (v_local_nrm.xy / nxy_len) * r : radial_uv;

		// Periodic radial fiber pattern (zero angle seam at -PI / +PI).
		vec2 ang_dir = vec2(cos(ang), sin(ang));
		float f_coarse = value_noise(ang_dir * 12.0 + r * 2.8);
		float f_fine = value_noise(ang_dir * 28.0 - r * 5.2 + vec2(4.7, 11.3));
		float fibers = f_coarse * 0.60 + f_fine * 0.40;

		// Warm chestnut-to-honey-amber radial iris with subtle inner collar shadow.
		float inner_glow = smoothstep(pupil_radius, pupil_radius + 0.18, r);
		vec3 iris_col = mix(iris_chestnut_color, iris_amber_color, clamp(fibers * 0.68 + inner_glow * 0.18, 0.0, 1.0));
		float collar_shadow = smoothstep(pupil_radius, pupil_radius + 0.10, r);
		iris_col *= mix(0.68, 1.0, collar_shadow);

		// Warm golden lower corneal caustic crescent refracted beneath the upper lid shadow.
		float lower_arc = smoothstep(0.04, -0.58, eye_dir.y)
			* smoothstep(pupil_radius - 0.02, pupil_radius + 0.22, r)
			* smoothstep(0.96, 0.74, r);
		float caustic = pow(clamp(lower_arc, 0.0, 1.0), 1.3) * (0.76 + 0.24 * fibers);
		iris_col = mix(iris_col, iris_amber_color * 1.45, clamp(caustic * caustic_strength, 0.0, 0.92));

		// Crisp dark outer limbal ring framing the iris warmly against porcelain sclera.
		float limbal_t = smoothstep(0.80, 0.98, r);
		iris_col = mix(iris_col, limbal_color, limbal_t * 0.88);

		// Crisp jet-black pupil center.
		float pupil_mask = smoothstep(pupil_radius + 0.032, pupil_radius - 0.022, r);
		vec3 col = mix(iris_col, pupil_color, pupil_mask);

		// Soft upper-eyelid ambient occlusion across the top crescent of the iris/pupil.
		float iris_top_ao = mix(1.0, 1.0 - upper_lid_ao_strength * 0.82, smoothstep(0.08, 0.72, eye_dir.y));
		col *= iris_top_ao;

		// Dual crisp white studio catchlights (single canonical source; ignores vertex-color fallback
		// on iris_pupil_cap so merged meshes never render duplicate catchlights).
		vec2 p_main = eye_dir - vec2(-0.28, 0.34);
		vec2 p_main_rot = vec2(p_main.x * 0.92 + p_main.y * 0.39, -p_main.x * 0.39 + p_main.y * 0.92);
		float d_main = length(p_main_rot / vec2(0.19, 0.15));
		float c_main = smoothstep(1.06, 0.72, d_main);

		vec2 p_sec = eye_dir - vec2(0.30, -0.32);
		float d_sec = length(p_sec / vec2(0.095, 0.085));
		float c_sec = smoothstep(1.08, 0.68, d_sec);
		float catchlight = max(c_main, c_sec);
		vec3 catch_col = vec3(1.0, 0.99, 0.97);

		ALBEDO = clamp(mix(col, catch_col * 0.95, catchlight), vec3(0.0), vec3(1.0));
		ROUGHNESS = mix(0.16, 0.08, catchlight);
		METALLIC = 0.0;
		// Very low specular stops sky reflections from tinting the dark chestnut iris pale blue.
		SPECULAR = mix(0.09, 0.16, catchlight);
		// Gentle self-lit warmth on lower caustic keeps warm chestnut eyes readable in shade;
		// crisp un-glazed white catchlights sparkle regardless of lighting angle.
		vec3 warm_caustic_glow = iris_amber_color * (caustic * caustic_strength * 0.14 * (1.0 - pupil_mask));
		EMISSION = catch_col * (catchlight * catchlight_brightness) + warm_caustic_glow;
	}
}
