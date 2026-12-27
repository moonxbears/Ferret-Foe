shader_type sky;

// Stylized sunlit storybook sky dome matching the chunky 3D toy-box diorama style:
// vibrant Rayleigh cobalt-cerulean-to-powder-blue daytime sky calibrated for AGX tonemapping,
// sun-azimuth Mie horizon scatter, wispy high-altitude cirrus streaks, sculpted cotton cumulus
// clouds with warm sun-rim silver lining and cool cerulean undersides, and scalloped multi-lobe
// horizon cloud banks drifting seamlessly with g_cloud_speed.

global uniform float g_cloud_speed;
global uniform float g_time_of_day;
// Post-climax radial unlock & golden sky warmth lift (0.0 leaves sky strictly unchanged).
global uniform float g_story_celebration;

uniform vec3 zenith_color : source_color = vec3(0.08, 0.36, 0.86);
uniform vec3 mid_sky_color : source_color = vec3(0.18, 0.58, 0.94);
uniform vec3 horizon_color : source_color = vec3(0.60, 0.84, 0.97);
uniform vec3 ground_color : source_color = vec3(0.32, 0.62, 0.82);
uniform vec3 cloud_lit_color : source_color = vec3(1.0, 0.985, 0.95);
uniform vec3 cloud_shadow_color : source_color = vec3(0.52, 0.70, 0.90);
uniform float cloud_coverage : hint_range(0.1, 0.9) = 0.56;
uniform float sun_disc_size : hint_range(0.005, 0.08) = 0.024;

const float TAU_F = 6.28318530718;
// Balanced HDR radiance keeps cobalt blues rich and cotton clouds crisp beneath AGX bloom threshold.
const float CLOUD_LIT_HDR = 1.32;
const float CLOUD_SHADOW_HDR = 0.92;
const float SKY_SAT_HDR = 1.04;

float hash21(vec2 p) {
	p = fract(p * vec2(127.1, 311.7));
	p += dot(p, p + 34.23);
	return fract(p.x * p.y);
}

float value_noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	// C2-continuous quintic Hermite prevents axial derivative kinks when stretched for wisps.
	vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
	float a = hash21(i);
	float b = hash21(i + vec2(1.0, 0.0));
	float c = hash21(i + vec2(0.0, 1.0));
	float d = hash21(i + vec2(1.0, 1.0));
	return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbm_cirrus(vec2 p) {
	float v = 0.0;
	float amp = 0.55;
	mat2 rot = mat2(vec2(0.80, -0.60), vec2(0.60, 0.80));
	for (int i = 0; i < 3; i++) {
		v += amp * value_noise(p);
		p = rot * p * 2.15 + vec2(3.1, 1.7);
		amp *= 0.48;
	}
	return v;
}

float smin(float a, float b, float k) {
	float h = clamp(0.5 + 0.5 * (b - a) / max(k, 0.0001), 0.0, 1.0);
	return mix(b, a, h) - k * h * (1.0 - h);
}

float smax(float a, float b, float k) {
	return -smin(-a, -b, k);
}

// Evaluate an asymmetric 6-lobe puffy cotton cumulus cloud SDF with crisp scalloped domes and flat belly.
float puff_cloud_sdf(vec2 p, float seed) {
	float j0 = (hash21(vec2(seed, 1.7)) - 0.5) * 0.09;
	float j1 = (hash21(vec2(seed, 5.3)) - 0.5) * 0.12;
	float j2 = (hash21(vec2(seed, 9.1)) - 0.5) * 0.12;
	float j3 = (hash21(vec2(seed, 19.7)) - 0.5) * 0.10;
	float flip = hash21(vec2(seed, 13.7)) > 0.5 ? 1.0 : -1.0;
	p.x *= flip;

	// Offset tall primary peak off-center so clouds read naturally asymmetric instead of triangular domes.
	float d = length(p - vec2(-0.08 + j0 * 0.6, 0.17 + j0 * 0.5)) - (0.28 + j0 * 0.22);
	d = smin(d, length(p - vec2(0.19 + j3 * 0.5, 0.11 + j2 * 0.4)) - (0.22 - j3 * 0.25), 0.048);
	d = smin(d, length(p - vec2(-0.36 + j1 * 0.4, 0.02 + j1 * 0.3)) - (0.22 + j1 * 0.20), 0.046);
	d = smin(d, length(p - vec2(0.42 + j2 * 0.4, -0.02 + j3 * 0.3)) - (0.19 + j2 * 0.18), 0.044);
	d = smin(d, length(p - vec2(-0.58 + j3 * 0.3, -0.07)) - (0.15 + j0 * 0.18), 0.042);
	d = smin(d, length(p - vec2(0.60 - j1 * 0.3, -0.08)) - (0.14 + j3 * 0.18), 0.042);

	float belly = -(p.y + 0.14);
	return smax(d, belly, 0.060);
}

// Evaluate a radially plump 4-lobe cotton puff cluster for overhead dome clouds.
float radial_puff_sdf(vec2 p, float seed) {
	float j0 = (hash21(vec2(seed, 2.3)) - 0.5) * 0.10;
	float j1 = (hash21(vec2(seed, 7.9)) - 0.5) * 0.10;
	float d = length(p - vec2(j0 * 0.5, j1 * 0.5)) - 0.27;
	d = smin(d, length(p - vec2(-0.26, 0.08 + j1)) - 0.20, 0.065);
	d = smin(d, length(p - vec2(0.25, -0.06 + j0)) - 0.21, 0.065);
	d = smin(d, length(p - vec2(0.04 + j1, 0.24)) - 0.18, 0.06);
	return d;
}

// Crisp asymmetric multi-lobe puffy cotton cumulus skyline bank wrapping seamlessly around 360 degrees.
// Returns (alpha, shade, rim).
vec3 eval_horizon_bank(float az, float elev, float count, float base_elev, float puff_amp, float seed, float sun_horiz_dot) {
	float scaled = az / TAU_F * count;
	float ci = floor(scaled);
	float cf = fract(scaled);
	float cell_w = TAU_F / count;
	float best_d = 10.0;

	for (int ox = -1; ox <= 1; ox++) {
		float idx = mod(ci + float(ox), count);
		float h_amp = hash21(vec2(idx, seed));
		float h_off = (hash21(vec2(idx, seed + 17.3)) - 0.5) * 0.26;
		float h_rad = mix(0.62, 0.98, hash21(vec2(idx, seed + 33.7)));
		float h_skew = (hash21(vec2(idx, seed + 51.9)) - 0.5);
		float h_lobe = hash21(vec2(idx, seed + 71.1));
		float flip = hash21(vec2(idx, seed + 93.4)) > 0.5 ? 1.0 : -1.0;

		float cx = (cf - float(ox) - 0.5 - h_off) * cell_w * flip;
		float cy = elev - (base_elev + h_amp * puff_amp * 0.44);
		float r = puff_amp * h_rad;

		// Asymmetric 5-lobe cotton cluster (zero symmetric snowman domes!).
		float d_cluster = length(vec2((cx + r * (0.28 + h_skew * 0.30)) * 1.05, cy - r * 0.16)) - r * 0.62;
		d_cluster = smin(d_cluster, length(vec2((cx - r * 0.46) * 1.00, cy + r * (0.04 + h_lobe * 0.14))) - r * (0.50 + h_lobe * 0.16), 0.011);
		d_cluster = smin(d_cluster, length(vec2((cx + r * 0.98) * 1.05, cy + r * (0.14 + (1.0 - h_lobe) * 0.12))) - r * 0.46, 0.010);
		d_cluster = smin(d_cluster, length(vec2((cx - r * 1.02) * 1.08, cy + r * 0.28)) - r * 0.40, 0.009);
		d_cluster = smin(d_cluster, length(vec2((cx + r * 0.12) * 0.92, cy + r * 0.36)) - r * 0.58, 0.012);
		best_d = smin(best_d, d_cluster, 0.012);
	}

	float alpha = 1.0 - smoothstep(-0.0018, 0.0034, best_d);
	float shade = clamp((elev - base_elev) / max(puff_amp * 1.12, 0.02), 0.0, 1.0);
	shade = smoothstep(0.06, 0.62, shade);
	float edge_band = (1.0 - smoothstep(0.0, 0.016, max(-best_d, 0.0))) * shade;
	float rim = edge_band * (0.28 + 0.72 * pow(max(sun_horiz_dot, 0.0001), 2.5));
	return vec3(alpha, shade, rim);
}

// Upright mid-sky floating hero cumulus layer wrapping seamlessly in azimuth.
// Returns (alpha, shade, sun_rim).
vec3 eval_mid_clouds(float az, float elev, vec2 sun_local, float sun_dot, float drift, float coverage) {
	float band_fade = smoothstep(0.07, 0.14, elev) * (1.0 - smoothstep(0.56, 0.72, elev));
	if (band_fade <= 0.001) {
		return vec3(0.0, 0.5, 0.0);
	}
	float count_x = 12.0;
	float cell_w = TAU_F / count_x;
	float row_h = 0.24;
	float row_base = 0.14;
	float aspect = cos(clamp(elev, 0.0, 1.1));

	float u_az = az + drift;
	float cx_f = u_az / cell_w;
	float ci = floor(cx_f);
	float cf = fract(cx_f);

	float cy_f = (elev - row_base) / row_h;
	float ri = floor(cy_f);
	float rf = fract(cy_f);

	float best_alpha = 0.0;
	float best_shade = 0.5;
	float best_rim = 0.0;
	float spawn_prob = clamp(coverage * 1.32, 0.34, 0.90);
	float forward_boost = pow(max(sun_dot, 0.0001), 2.5);

	for (int oy = -1; oy <= 1; oy++) {
		float row_idx = ri + float(oy);
		if (row_idx < 0.0 || row_idx > 1.0) {
			continue;
		}
		for (int ox = -1; ox <= 1; ox++) {
			float idx = mod(ci + float(ox), count_x);
			vec2 id = vec2(idx, row_idx + 1.0);
			if (hash21(id + vec2(4.7, 19.3)) > spawn_prob) {
				continue;
			}
			float jx = (hash21(id + vec2(12.1, 7.9)) - 0.5) * 0.30;
			float jy = (hash21(id + vec2(27.3, 3.5)) - 0.5) * 0.26;
			float scale = mix(0.125, 0.19, hash21(id + vec2(41.9, 15.1)));
			float seed = hash21(id + vec2(63.4, 29.8)) * 100.0;

			vec2 center_local = vec2((cf - float(ox) - 0.5 - jx) * cell_w * aspect, (rf - float(oy) - 0.5 - jy) * row_h);
			vec2 p = center_local / scale;
			float d = puff_cloud_sdf(p, seed);
			// Crisp clean anti-aliased silhouette edge matching painted-clay diorama clouds.
			float alpha = 1.0 - smoothstep(-0.008, 0.011, d);
			if (alpha > best_alpha) {
				float d_lit = puff_cloud_sdf(p + sun_local * 0.14, seed);
				float d_shd = puff_cloud_sdf(p - sun_local * 0.10, seed);
				float puff_depth = clamp(-d / 0.26, 0.0, 1.0);
				float billow = value_noise(p * 4.4 + vec2(seed * 0.17, seed * 0.09)) * 0.16 - 0.08;
				float relief = clamp((d_lit - d_shd) * 2.9 + 0.52 + billow, 0.0, 1.0);
				float belly_shade = smoothstep(-0.16, 0.16, p.y);
				float shade = clamp(mix(belly_shade * 0.88, 1.0, puff_depth * 0.28) * 0.56 + relief * 0.44, 0.0, 1.0);
				float edge_thin = 1.0 - smoothstep(0.0, 0.13, max(-d, 0.0));
				float lit_face = clamp((d_lit - d) * 6.5 + 0.20, 0.0, 1.0);
				float rim = edge_thin * lit_face * (0.28 + 0.72 * forward_boost) * smoothstep(-0.14, 0.06, p.y);
				best_alpha = alpha;
				best_shade = smoothstep(0.05, 0.82, shade);
				best_rim = clamp(rim, 0.0, 1.0);
			}
		}
	}

	return vec3(best_alpha * band_fade, best_shade, best_rim);
}

// Overhead cotton-puff clouds projected smoothly on the zenith dome plane.
// Returns (alpha, shade, sun_rim).
vec3 eval_zenith_clouds(vec2 p_dome, vec2 sun_xz, float sun_dot, float drift, float coverage) {
	vec2 uv = p_dome * 0.82 + vec2(drift * 0.65, drift * 0.22);
	vec2 ci = floor(uv);
	vec2 cf = fract(uv) - 0.5;
	float best_alpha = 0.0;
	float best_shade = 0.5;
	float best_rim = 0.0;
	float spawn_prob = clamp(coverage * 1.02, 0.22, 0.82);
	float forward_boost = pow(max(sun_dot, 0.0001), 2.5);

	for (int oy = -1; oy <= 1; oy++) {
		for (int ox = -1; ox <= 1; ox++) {
			vec2 id = ci + vec2(float(ox), float(oy));
			if (hash21(id + vec2(33.1, 14.7)) > spawn_prob) {
				continue;
			}
			vec2 jitter = (vec2(hash21(id + vec2(8.3, 47.2)), hash21(id + vec2(19.9, 5.1))) - 0.5) * 0.36;
			float scale = mix(0.32, 0.50, hash21(id + vec2(51.4, 22.8)));
			float seed = hash21(id + vec2(71.2, 61.5)) * 100.0;
			vec2 p = (cf - vec2(float(ox), float(oy)) - jitter) / scale;
			float d = radial_puff_sdf(p, seed);
			float alpha = 1.0 - smoothstep(-0.007, 0.009, d);
			if (alpha > best_alpha) {
				float d_lit = radial_puff_sdf(p + sun_xz * 0.14, seed);
				float billow = value_noise(p * 4.0 + vec2(seed * 0.13, seed * 0.11)) * 0.14 - 0.07;
				float relief = clamp((d_lit - d) * 3.8 + 0.58 + billow, 0.0, 1.0);
				float edge_thin = 1.0 - smoothstep(0.0, 0.14, max(-d, 0.0));
				float lit_face = clamp((d_lit - d) * 6.0 + 0.22, 0.0, 1.0);
				best_alpha = alpha;
				best_shade = smoothstep(0.06, 0.84, relief);
				best_rim = clamp(edge_thin * lit_face * (0.25 + 0.75 * forward_boost), 0.0, 1.0);
			}
		}
	}
	return vec3(best_alpha, best_shade, best_rim);
}

// Delicate high-altitude wispy cirrus clouds using gentle diffeomorphic warp (no folds/seams).
float eval_cirrus(vec3 dir, float drift) {
	float elev = clamp(dir.y, 0.0, 1.0);
	float band = smoothstep(0.14, 0.36, elev) * (1.0 - smoothstep(0.64, 0.90, elev));
	if (band <= 0.001) {
		return 0.0;
	}
	vec2 p = dir.xz / (elev + 0.32);
	vec2 uv = vec2(p.x * 0.72 + drift * 0.34, p.y * 1.55 - drift * 0.10);
	float warp_x = value_noise(uv * 0.55 + vec2(4.2, -1.9)) - 0.5;
	float warp_y = value_noise(uv * 0.55 + vec2(-2.7, 6.4)) - 0.5;
	vec2 warped = uv + vec2(warp_x * 0.36, warp_y * 0.24);
	float envelope = smoothstep(0.36, 0.74, value_noise(uv * 0.42 + vec2(8.1, 2.3)));
	float streaks = fbm_cirrus(warped);
	return smoothstep(0.46, 0.88, streaks) * envelope * band;
}

void sky() {
	vec3 dir = normalize(EYEDIR);
	vec3 sun_dir = LIGHT0_ENABLED ? normalize(LIGHT0_DIRECTION) : normalize(vec3(0.55, 0.50, 0.67));

	// Gentle time-of-day warmth (0.35 = bright cheerful storybook daytime).
	float golden_phase = 0.5 + 0.5 * cos((g_time_of_day - 0.35) * TAU_F);
	float warmth = clamp(1.0 - golden_phase, 0.0, 1.0);

	float elev = clamp(dir.y, 0.0, 1.0);
	vec3 horiz_dir = normalize(vec3(dir.x, 0.0, dir.z) + vec3(1e-5, 0.0, 0.0));
	vec3 sun_horiz = normalize(vec3(sun_dir.x, 0.0, sun_dir.z) + vec3(1e-5, 0.0, 0.0));
	float sun_horiz_dot = max(dot(horiz_dir, sun_horiz), 0.0);

	// Rayleigh cobalt-cerulean sky gradient with subtle horizon lift matching Environment fog.
	vec3 horizon_tinted = mix(horizon_color, vec3(0.98, 0.82, 0.64), warmth * 0.38);
	vec3 sky_col = mix(horizon_tinted, mid_sky_color, smoothstep(0.0, 0.22, elev));
	sky_col = mix(sky_col, zenith_color, smoothstep(0.16, 0.78, elev));
	sky_col *= SKY_SAT_HDR;

	// Sun-azimuth Mie forward-scattering horizon glow (warm apricot-ivory kiss near sun side).
	float mie_band = exp(-elev * 5.2) * (0.20 + 0.80 * (sun_horiz_dot * sun_horiz_dot * sun_horiz_dot));
	sky_col += vec3(1.0, 0.89, 0.70) * mie_band * mix(0.22, 0.42, warmth);

	if (dir.y < 0.0) {
		sky_col = mix(horizon_tinted, ground_color, smoothstep(0.0, -0.24, dir.y)) * SKY_SAT_HDR;
	}

	// Clean soft warm sun halo and crisp solar disc (gently blooms above glow_hdr_threshold = 1.65).
	float sun_dot = max(dot(dir, sun_dir), 0.0);
	float sun_dot_safe = max(sun_dot, 0.0001);
	float halo = pow(sun_dot_safe, 8.0) * 0.16 + pow(sun_dot_safe, 48.0) * 0.34;
	float disc = smoothstep(1.0 - sun_disc_size * 0.075, 1.0 - sun_disc_size * 0.015, sun_dot);
	sky_col += vec3(1.0, 0.94, 0.82) * halo;
	sky_col = mix(sky_col, vec3(1.95, 1.80, 1.48), disc);

	if (dir.y > 0.002) {
		float az = atan(dir.z, dir.x);
		float drift = TIME * 0.010 * g_cloud_speed;

		vec3 right_vec = vec3(-horiz_dir.z, 0.0, horiz_dir.x);
		vec3 up_vec = normalize(cross(right_vec, dir));
		vec2 sun_local = normalize(vec2(dot(sun_dir, right_vec), dot(sun_dir, up_vec)) + vec2(0.001, 0.35));

		vec3 lit_hdr = cloud_lit_color * CLOUD_LIT_HDR;
		vec3 shadow_hdr = mix(cloud_shadow_color, vec3(0.46, 0.62, 0.86), 0.25) * CLOUD_SHADOW_HDR;
		vec3 rim_hdr = vec3(1.52, 1.44, 1.26);

		// Delicate high-altitude wispy cirrus clouds sitting softly behind hero cumulus clouds.
		float cirrus = eval_cirrus(dir, drift);
		if (cirrus > 0.001) {
			vec3 cirrus_col = mix(lit_hdr * 0.94, vec3(1.34, 1.26, 1.12), sun_dot * sun_dot * 0.50);
			sky_col = mix(sky_col, cirrus_col, cirrus * 0.16);
		}

		// Soft distant horizon cumulus bank tucked gently into atmospheric haze.
		if (elev < 0.125) {
			vec3 bank_far = eval_horizon_bank(az + drift * 0.55, elev, 20.0, 0.012, 0.062, 11.4, sun_horiz_dot);
			if (bank_far.x > 0.001) {
				vec3 bank_far_col = mix(mix(shadow_hdr, horizon_tinted * SKY_SAT_HDR, 0.32), lit_hdr, bank_far.y);
				bank_far_col = mix(bank_far_col, rim_hdr, bank_far.z * 0.38);
				sky_col = mix(sky_col, bank_far_col, bank_far.x * 0.84);
			}
		}

		// Closer crisp cotton-white horizon cumulus puffs.
		if (elev < 0.095) {
			vec3 bank_near = eval_horizon_bank(az + drift * 0.82 + 0.42, elev, 15.0, -0.010, 0.052, 43.9, sun_horiz_dot);
			if (bank_near.x > 0.001) {
				vec3 bank_near_col = mix(shadow_hdr, lit_hdr, bank_near.y);
				bank_near_col = mix(bank_near_col, rim_hdr, bank_near.z * 0.52);
				sky_col = mix(sky_col, bank_near_col, bank_near.x * 0.95);
			}
		}

		// Overhead soft dome puffs high overhead (no ghostly low-alpha smudge behind mid-sky clouds).
		float zenith_fade = smoothstep(0.50, 0.74, elev);
		if (zenith_fade > 0.001) {
			vec2 p_dome = dir.xz / (dir.y + 0.34);
			vec3 z_cloud = eval_zenith_clouds(p_dome, normalize(sun_dir.xz + vec2(1e-4, 0.0)), sun_dot, drift * 2.2, cloud_coverage);
			vec3 z_col = mix(shadow_hdr, lit_hdr, z_cloud.y);
			z_col = mix(z_col, rim_hdr, z_cloud.z * 0.55);
			sky_col = mix(sky_col, z_col, z_cloud.x * zenith_fade * 0.96);
		}

		// Hero upright flat-belly cotton cumulus clouds across the mid-sky.
		vec3 mid_cloud = eval_mid_clouds(az, elev, sun_local, sun_dot, drift * 1.45, cloud_coverage);
		vec3 mid_col = mix(shadow_hdr, lit_hdr, mid_cloud.y);
		mid_col = mix(mid_col, rim_hdr, mid_cloud.z * 0.62);
		sky_col = mix(sky_col, mid_col, mid_cloud.x * 0.98);
	}

	float celeb = clamp(g_story_celebration, 0.0, 1.0);
	if (celeb > 0.001) {
		float horizon_glow = exp(-abs(dir.y) * 5.6) * (0.45 + 0.55 * sun_horiz_dot);
		float sun_bloom = pow(sun_dot_safe, 6.0) * 0.14;
		sky_col += vec3(1.0, 0.88, 0.52) * (horizon_glow * 0.24 + sun_bloom) * celeb;
		sky_col *= mix(vec3(1.0), vec3(1.05, 1.02, 0.96), celeb * 0.55);
	}

	COLOR = sky_col;
}
