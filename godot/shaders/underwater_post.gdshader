shader_type canvas_item;
render_mode blend_mix, unshaded;

// Full-screen stylized underwater post-process & wet-lens overlay (Contract A).
// Applies animated meniscus waterline split with subtle chromatic refraction, crystal-clear
// tropical turquoise-to-sapphire Beer-Lambert depth grade, sunlit Snell's-window bloom,
// multi-layer shimmering god rays, delicate caustic shimmer, anti-banding dither,
// and dual-highlight glistening water droplets on surfacing.

uniform float underwater_factor : hint_range(0.0, 1.0) = 0.0;
uniform float waterline_screen_y : hint_range(-0.5, 1.5) = -0.5;
uniform float submersion_depth_m : hint_range(0.0, 20.0) = 0.0;
uniform float wet_lens_amount : hint_range(0.0, 1.0) = 0.0;
uniform float sun_screen_x : hint_range(0.0, 1.0) = 0.5;
uniform sampler2D screen_tex : hint_screen_texture, filter_linear_mipmap, repeat_disable;

float hash21(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * 0.1031);
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.x + p3.y) * p3.z);
}

// Compute subtle glistening water-droplet offset & dual specular highlight along the lens edges.
vec3 eval_wet_droplets(vec2 uv, float amount) {
	// Keep the center of the viewport clearest for readable gameplay on surfacing.
	vec2 edge_p = uv * 2.0 - 1.0;
	float edge_mask = smoothstep(0.24, 0.94, length(edge_p * vec2(0.84, 1.0)));

	vec2 drift = vec2(0.0, -TIME * 0.26);
	vec2 grid = uv * vec2(11.0, 6.5) + drift;
	vec2 cell = floor(grid);
	vec2 local = fract(grid) - 0.5;

	float seed = hash21(cell);
	vec2 center = (vec2(hash21(cell + vec2(3.7, 9.1)), hash21(cell + vec2(17.3, 5.2))) - 0.5) * 0.44;
	float radius = mix(0.10, 0.22, seed);
	float present = step(0.47, seed);

	// Slightly elongated vertical teardrop silhouette.
	vec2 dp = (local - center) * vec2(1.16, 0.84);
	float dist = length(dp);
	float drop_mask = (1.0 - smoothstep(radius * 0.70, radius, dist)) * present * edge_mask * amount;
	vec2 refr = normalize(dp + vec2(1e-4)) * (smoothstep(radius, radius * 0.12, dist) * drop_mask * 0.017);
	float rim = smoothstep(radius * 0.56, radius * 0.86, dist)
		* (1.0 - smoothstep(radius * 0.86, radius * 1.04, dist))
		* smoothstep(0.18, -0.82, dp.y / max(radius, 0.01))
		* present * edge_mask * amount;
	vec2 spec_uv = dp - vec2(-radius * 0.28, -radius * 0.30);
	float glint = (1.0 - smoothstep(0.0, radius * 0.30, length(spec_uv))) * present * edge_mask * amount;
	return vec3(refr, rim * 0.9 + glint * 1.15);
}

// Delicate animated caustic light weave for dappled upper-water sunlight shimmer.
float eval_caustic_shimmer(vec2 uv, float t) {
	vec2 p = uv * vec2(7.5, 4.2);
	float a = sin(p.x * 1.9 + sin(p.y * 1.4 + t * 0.85) * 1.6 + t * 0.55);
	float b = cos(p.y * 2.3 - sin(p.x * 1.7 - t * 0.72) * 1.4 - t * 0.42);
	float c = sin((p.x + p.y) * 1.55 + t * 0.63);
	float ridge = 1.0 - abs(a * 0.5 + b * 0.35 + c * 0.15);
	return pow(clamp(ridge, 0.0001, 1.0), 4.5);
}

void fragment() {
	if (underwater_factor <= 0.001 && wet_lens_amount <= 0.001) {
		COLOR = texture(screen_tex, SCREEN_UV);
	} else {
		float line_y = waterline_screen_y
			+ sin(SCREEN_UV.x * 13.5 + TIME * 3.1) * 0.011
			+ cos(SCREEN_UV.x * 27.0 - TIME * 2.0) * 0.0045
			+ sin(SCREEN_UV.x * 47.0 + TIME * 1.4) * 0.0016;
		float sub_mask = smoothstep(line_y - 0.013, line_y + 0.013, SCREEN_UV.y) * underwater_factor;

		vec2 sample_uv = SCREEN_UV;
		float wet_eff = wet_lens_amount * (1.0 - sub_mask);
		vec3 wet_fx = vec3(0.0);
		if (wet_eff > 0.001) {
			wet_fx = eval_wet_droplets(SCREEN_UV, wet_eff);
			sample_uv += wet_fx.xy;
		}

		float meniscus_dist = abs(SCREEN_UV.y - line_y);
		float meniscus_active = (underwater_factor > 0.01 && waterline_screen_y > -0.08 && waterline_screen_y < 1.08)
			? (1.0 - smoothstep(0.0, 0.018, meniscus_dist)) * underwater_factor
			: 0.0;

		if (sub_mask > 0.001) {
			// Gentle multi-harmonic underwater refraction wave.
			vec2 wave_offset = vec2(
				sin(SCREEN_UV.y * 19.0 + TIME * 2.15) * 0.0038 + cos(SCREEN_UV.x * 10.5 - TIME * 1.35) * 0.0016,
				cos(SCREEN_UV.x * 17.0 - TIME * 1.85) * 0.0028 + sin(SCREEN_UV.y * 28.0 + TIME * 1.2) * 0.0010
			) * sub_mask;
			sample_uv += wave_offset;
		}

		sample_uv = clamp(sample_uv, vec2(0.002), vec2(0.998));
		vec3 col = texture(screen_tex, sample_uv).rgb;

		if (sub_mask > 0.001) {
			float depth_t = clamp(submersion_depth_m / 12.0, 0.0, 1.0);

			// Subtle lens chromatic dispersion strictly at corners and meniscus refraction band.
			vec2 vig_p = SCREEN_UV * 2.0 - 1.0;
			float corner_t = smoothstep(0.45, 1.35, length(vig_p));
			float ca_amt = (corner_t * mix(0.0006, 0.0014, depth_t) + meniscus_active * 0.0024) * sub_mask;
			if (ca_amt > 0.0001) {
				vec2 ca_dir = (vig_p / max(length(vig_p), 0.001)) * ca_amt;
				float r = texture(screen_tex, clamp(sample_uv + ca_dir, vec2(0.002), vec2(0.998))).r;
				float b = texture(screen_tex, clamp(sample_uv - ca_dir, vec2(0.002), vec2(0.998))).b;
				col = vec3(r, col.g, b);
			}

			// Jewel-like tropical turquoise-to-sapphire Beer-Lambert grade with clear foreground readability.
			vec3 absorb_shallow = vec3(0.46, 0.96, 0.94);
			vec3 absorb_deep = vec3(0.12, 0.50, 0.78);
			vec3 absorb_tint = mix(absorb_shallow, absorb_deep, depth_t);
			vec3 haze_col = mix(vec3(0.08, 0.68, 0.80), vec3(0.03, 0.34, 0.58), depth_t);
			vec3 water_col = col * absorb_tint;
			// Gentle contrast lift keeps submerged piers, kelp, and the ferret crisp instead of flat soup.
			water_col = mix(water_col, water_col * water_col * 1.45, 0.16);
			water_col = mix(water_col, haze_col, mix(0.08, 0.24, depth_t));

			// Warm sunlit Snell's-window zenith glow toward sun_screen_x for clear upward orientation.
			vec2 snell_d = (SCREEN_UV - vec2(sun_screen_x, 0.02)) * vec2(0.92, 1.85);
			float snell = exp(-dot(snell_d, snell_d) * 5.2);
			vec3 snell_col = mix(vec3(0.62, 0.99, 0.95), vec3(0.24, 0.78, 0.92), depth_t);
			water_col += snell_col * snell * mix(0.20, 0.07, depth_t);

			// Sharper multi-layer shimmering god-ray shafts fanning from overhead sun direction.
			vec2 ray_origin = vec2(sun_screen_x, -0.26);
			vec2 ray_d = SCREEN_UV - ray_origin;
			float ray_angle = atan(ray_d.x, max(ray_d.y, 0.08));
			float warp = sin(SCREEN_UV.y * 5.5 + TIME * 0.65) * 0.055;
			float a_w = ray_angle + warp;
			float shaft_a = sin(a_w * 11.0 + TIME * 0.44) * 0.5 + 0.5;
			float shaft_b = sin(a_w * 19.0 - TIME * 0.36 + 1.7) * 0.5 + 0.5;
			float shaft_c = cos(a_w * 29.0 + TIME * 0.28 - 0.8) * 0.5 + 0.5;
			float ray_sharp = pow(clamp(shaft_a * 0.48 + shaft_b * 0.34 + shaft_c * 0.18, 0.0001, 1.0), 2.8);
			float ray_wide = pow(clamp(shaft_a * 0.65 + shaft_b * 0.35, 0.0001, 1.0), 1.6);
			float vert_fade = exp(-SCREEN_UV.y * 2.55) * (1.0 - smoothstep(0.55, 0.92, SCREEN_UV.y));
			float horiz_fade = 1.0 - smoothstep(0.14, 0.82, abs(SCREEN_UV.x - sun_screen_x));
			float ray_amt = (ray_sharp * 0.72 + ray_wide * 0.28) * vert_fade * horiz_fade * mix(0.24, 0.09, depth_t);
			vec3 ray_tint = mix(vec3(0.76, 1.0, 0.94), vec3(0.32, 0.88, 0.96), smoothstep(0.0, 0.65, SCREEN_UV.y));
			water_col += ray_tint * ray_amt;

			// Delicate dappled caustic light weave across upper-mid underwater view.
			float caust = eval_caustic_shimmer(SCREEN_UV + vec2(0.0, TIME * 0.03), TIME);
			float caust_mask = (1.0 - smoothstep(0.0, 0.62, SCREEN_UV.y)) * (1.0 - depth_t * 0.55);
			water_col += vec3(0.46, 0.98, 0.96) * caust * caust_mask * 0.055;

			// Refined sapphire edge vignette (adds depth framing without crushing to black).
			float vig = smoothstep(0.52, 1.38, length(vig_p));
			water_col = mix(water_col, vec3(0.015, 0.20, 0.42), vig * 0.34);

			// 1-LSB triangular screen-space dither to prevent gradient banding in deep cerulean fog.
			float dither = (hash21(FRAGCOORD.xy) + hash21(FRAGCOORD.xy + vec2(17.1, 31.7)) - 1.0) * (1.0 / 255.0);
			water_col += vec3(dither);

			col = mix(col, water_col, sub_mask);
		}

		// Crisp bright aqua-white meniscus glint band right along the waterline when partially submerged.
		if (meniscus_active > 0.001) {
			float core = (1.0 - smoothstep(0.0, 0.006, meniscus_dist)) * underwater_factor;
			col = mix(col, vec3(0.76, 0.98, 1.0), meniscus_active * 0.48);
			col = mix(col, vec3(0.95, 1.0, 1.0), core * 0.52);
		}

		// Wet-lens droplet specular glint while drying after surfacing (never while submerged).
		if (wet_eff > 0.001) {
			col += vec3(0.92, 0.99, 1.0) * (wet_fx.z * 0.30);
		}

		COLOR = vec4(col, 1.0);
	}
}
