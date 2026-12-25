shader_type sky;

// Stylized azure sky dome with warm golden horizon haze, solar disc/halo,
// and 2-layer drifting FBM cumulus clouds lit by LIGHT0_DIRECTION.

global uniform float g_cloud_speed;
global uniform float g_time_of_day;

uniform vec3 zenith_color : source_color = vec3(0.14, 0.42, 0.86);
uniform vec3 mid_sky_color : source_color = vec3(0.38, 0.68, 0.96);
uniform vec3 horizon_color : source_color = vec3(0.96, 0.84, 0.66);
uniform vec3 ground_color : source_color = vec3(0.46, 0.62, 0.74);
uniform vec3 cloud_lit_color : source_color = vec3(1.0, 0.97, 0.90);
uniform vec3 cloud_shadow_color : source_color = vec3(0.62, 0.72, 0.86);
uniform float cloud_coverage : hint_range(0.1, 0.9) = 0.46;
uniform float sun_disc_size : hint_range(0.005, 0.08) = 0.024;

float hash21(vec2 p) {
	p = fract(p * vec2(127.1, 311.7));
	p += dot(p, p + 34.23);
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

float fbm4(vec2 p) {
	float v = 0.0;
	float amp = 0.5;
	mat2 rot = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8));
	for (int i = 0; i < 4; i++) {
		v += amp * vnoise(p);
		p = rot * p * 2.06 + vec2(13.7, 29.3);
		amp *= 0.5;
	}
	return v;
}

void sky() {
	vec3 dir = normalize(EYEDIR);
	vec3 sun_dir = LIGHT0_ENABLED ? normalize(LIGHT0_DIRECTION) : normalize(vec3(0.55, 0.50, 0.67));

	// Golden-hour warmth factor driven softly by global time-of-day (0.35 = bright golden day).
	float golden_phase = 0.5 + 0.5 * cos((g_time_of_day - 0.35) * 6.2831853);
	float warmth = clamp(1.0 - golden_phase, 0.0, 1.0);

	float elev = clamp(dir.y, 0.0, 1.0);
	vec3 horizon_tinted = mix(horizon_color, vec3(0.98, 0.68, 0.42), warmth * 0.45);
	vec3 sky_col = mix(horizon_tinted, mid_sky_color, smoothstep(0.0, 0.24, elev));
	sky_col = mix(sky_col, zenith_color, smoothstep(0.18, 0.85, elev));

	// Below-horizon soft bounce tint for water/probe reflections.
	if (dir.y < 0.0) {
		sky_col = mix(horizon_tinted, ground_color, smoothstep(0.0, -0.35, dir.y));
	}

	// Solar halo and crisp disc.
	float sun_dot = max(dot(dir, sun_dir), 0.0);
	float halo = pow(sun_dot, 8.0) * 0.28 + pow(sun_dot, 64.0) * 0.45;
	float disc = smoothstep(1.0 - sun_disc_size * 0.06, 1.0 - sun_disc_size * 0.015, sun_dot);
	sky_col += vec3(1.0, 0.90, 0.72) * halo;
	sky_col = mix(sky_col, vec3(1.8, 1.62, 1.28), disc);

	// 2-layer drifting FBM cumulus clouds above horizon.
	if (dir.y > 0.01) {
		float drift = TIME * 0.018 * g_cloud_speed;
		vec2 p_base = dir.xz / (dir.y + 0.16);
		float horizon_fade = smoothstep(0.01, 0.18, dir.y);

		// Lower hero cumulus layer.
		vec2 uv1 = p_base * 0.72 + vec2(drift, drift * 0.34);
		float d1 = fbm4(uv1);
		float d1_lit = fbm4(uv1 + sun_dir.xz * 0.11);
		float c1 = smoothstep(1.0 - cloud_coverage, 1.0 - cloud_coverage + 0.28, d1);
		float shade1 = clamp((d1 - d1_lit) * 2.4 + 0.62, 0.0, 1.0);
		vec3 c1_col = mix(cloud_shadow_color, cloud_lit_color, shade1);
		c1_col += vec3(0.32, 0.24, 0.12) * pow(sun_dot, 6.0) * (1.0 - c1 * 0.4);

		// Upper soft cirrus/secondary cumulus layer.
		vec2 uv2 = p_base * 1.45 + vec2(drift * 0.58 + 11.4, -drift * 0.22 + 5.7);
		float d2 = fbm4(uv2);
		float c2 = smoothstep(0.60, 0.86, d2) * 0.55;
		vec3 c2_col = mix(cloud_shadow_color, cloud_lit_color, 0.78);

		sky_col = mix(sky_col, c2_col, c2 * horizon_fade);
		sky_col = mix(sky_col, c1_col, c1 * horizon_fade * 0.94);
	}

	COLOR = sky_col;
}
