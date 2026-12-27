shader_type canvas_item;
render_mode blend_mix, unshaded;

// Full-screen non-blocking HUD camera/screen feedback overlay for Frizzy Foe.
// Renders stylized Nintendo / anime speed streaks, Bullet Time cyan clock-shimmer vignette,
// Time Freeze royal violet-gold vignette, radial impact edge flashes, and expanding temporal
// shockwave rings while leaving the gameplay center clear and outputting pure transparency
// (`vec4(0.0)`) whenever idle.

// Temporal state: 0 = normal, 1 = cyan Bullet Time, 2 = violet-gold Time Freeze.
uniform int time_mode = 0;
// Perimeter radial anime/Nintendo speed streak intensity (center 55% remains 100% clear).
uniform float speed_lines : hint_range(0.0, 1.0) = 0.0;
// Radial edge impact/explosion flash intensity.
uniform float flash_strength : hint_range(0.0, 1.0) = 0.0;
// Radial impact flash tint color.
uniform vec3 flash_color : source_color = vec3(1.0, 0.88, 0.35);
// Normalized 0..1 progress of expanding temporal shockwave ring (0 or 1 = inactive).
uniform float ripple_progress : hint_range(0.0, 1.0) = 0.0;
// Continuously advancing animation clock in seconds driven by the HUD controller.
uniform float fx_time = 0.0;
// Post-climax radial unlock & golden perimeter sparkle lift (0.0 keeps idle screen pure transparent).
global uniform float g_story_celebration;

float hash11(float p) {
	p = fract(p * 0.1031);
	p *= p + 33.33;
	p *= p + p;
	return fract(p);
}

float hash12(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * 0.1031);
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.x + p3.y) * p3.z);
}

void fragment() {
	float celeb = clamp(g_story_celebration, 0.0, 1.0);
	if (time_mode == 0 && speed_lines <= 0.001 && flash_strength <= 0.001 && ripple_progress <= 0.001 && celeb <= 0.001) {
		COLOR = vec4(0.0);
	} else {
		vec2 centered = UV * 2.0 - 1.0;
		float edge_r = length(centered);
		float angle = atan(centered.y, centered.x);
		float aspect = clamp(SCREEN_PIXEL_SIZE.y / max(SCREEN_PIXEL_SIZE.x, 1e-5), 0.5, 3.0);
		vec2 circ_p = vec2(centered.x * aspect, centered.y);
		float circ_r = length(circ_p);

		vec3 accum_rgb = vec3(0.0);
		float accum_a = 0.0;

		// 1. Temporal mode vignette + edge shimmer (Bullet Time = 1, Time Freeze = 2).
		if (time_mode == 1) {
			float vig = smoothstep(0.50, 1.34, edge_r);
			float scan = 0.5 + 0.5 * sin(UV.y * 180.0 + fx_time * 9.5);
			float ticks = pow(max(cos(angle * 12.0 - fx_time * 1.15), 0.0), 12.0);
			float inner_ring = exp(-pow((circ_r - 0.88) / 0.028, 2.0)) * (0.35 + 0.65 * ticks);
			vec3 bt_col = mix(
				vec3(0.08, 0.76, 0.96),
				vec3(0.80, 0.99, 1.0),
				clamp(ticks * 0.55 + scan * 0.20 + inner_ring * 0.65, 0.0, 1.0)
			);
			float bt_a = vig * (0.27 + scan * 0.03 + ticks * 0.08) + inner_ring * 0.14;
			accum_rgb += bt_col * bt_a;
			accum_a = clamp(accum_a + bt_a * (1.0 - accum_a), 0.0, 0.85);
		} else if (time_mode == 2) {
			float vig = smoothstep(0.46, 1.32, edge_r);
			float shimmer = 0.5 + 0.5 * sin(angle * 8.0 + fx_time * 1.6) * cos(edge_r * 9.0 - fx_time * 2.2);
			float filigree = pow(max(cos(angle * 6.0 + fx_time * 0.55), 0.0), 10.0) * smoothstep(0.76, 1.24, edge_r);
			float gold_rim = smoothstep(0.86, 1.36, edge_r) * (0.50 + 0.50 * shimmer) + filigree * 0.48;
			vec3 tf_col = mix(vec3(0.36, 0.14, 0.78), vec3(1.0, 0.85, 0.36), clamp(gold_rim * 0.88, 0.0, 1.0));
			float tf_a = vig * (0.30 + gold_rim * 0.10);
			accum_rgb += tf_col * tf_a;
			accum_a = clamp(accum_a + tf_a * (1.0 - accum_a), 0.0, 0.85);
		}

		// 2. Stylized tapered cartoon speed wedges around perimeter (center 55% strictly 0.0).
		if (speed_lines > 0.001) {
			float perimeter_mask = smoothstep(0.56, 1.04, edge_r);
			if (perimeter_mask > 0.001) {
				float ang_norm = (angle + PI) / TAU;
				float snap_t = floor(fx_time * 22.0);

				// Primary bold tapered anime wedges.
				float sector_a = floor(ang_norm * 42.0);
				float local_a = abs(fract(ang_norm * 42.0) - 0.5);
				float seed_a = hash11(sector_a + snap_t * 0.37);
				float start_a = mix(0.58, 0.86, hash11(sector_a * 1.73 + snap_t * 0.53));
				float taper_a = smoothstep(start_a, start_a + 0.42, edge_r);
				float width_a = mix(0.015, mix(0.08, 0.22, seed_a), taper_a);
				float ray_a = (1.0 - smoothstep(width_a * 0.38, width_a, local_a))
					* smoothstep(start_a, start_a + 0.16, edge_r)
					* step(0.34, seed_a);

				// Secondary fine pointed accent needles.
				float sector_b = floor(ang_norm * 78.0);
				float local_b = abs(fract(ang_norm * 78.0) - 0.5);
				float seed_b = hash11(sector_b * 2.19 + snap_t * 0.71);
				float taper_b = smoothstep(0.66, 1.16, edge_r);
				float width_b = mix(0.008, 0.09, taper_b);
				float ray_b = (1.0 - smoothstep(width_b * 0.25, width_b, local_b))
					* smoothstep(0.66, 1.06, edge_r)
					* step(0.56, seed_b) * 0.70;

				float streak = clamp(ray_a + ray_b, 0.0, 1.0) * perimeter_mask * speed_lines;
				vec3 line_col = mix(vec3(0.76, 0.96, 1.0), vec3(1.0, 0.99, 0.96), clamp(ray_a * 0.9, 0.0, 1.0));
				float line_a = streak * 0.62;
				accum_rgb += line_col * line_a;
				accum_a = clamp(accum_a + line_a * (1.0 - accum_a), 0.0, 0.86);
			}
		}

		// 3. Juicy radial edge impact / explosion flash burst (keeps gameplay center crisp).
		if (flash_strength > 0.001) {
			float burst_mask = mix(0.05, 1.0, smoothstep(0.34, 1.24, edge_r));
			float flash_a = clamp(flash_strength * burst_mask * 0.64, 0.0, 0.74);
			vec3 warm_edge = mix(flash_color, vec3(1.0, 0.98, 0.90), smoothstep(0.85, 1.35, edge_r) * 0.35);
			accum_rgb += warm_edge * flash_a;
			accum_a = clamp(accum_a + flash_a * (1.0 - accum_a), 0.0, 0.88);
		}

		// 4. Expanding glowing temporal shockwave ring with dual-tone chromatic split.
		if (ripple_progress > 0.001 && ripple_progress < 0.999) {
			float max_r = length(vec2(aspect, 1.0)) * 1.08;
			float target_r = ripple_progress * max_r;
			float dist_lead = abs(circ_r - (target_r + 0.018));
			float dist_main = abs(circ_r - target_r);
			float dist_echo = abs(circ_r - max(target_r - 0.088, 0.0));
			float ring_lead = exp(-pow(dist_lead / 0.022, 2.0)) * 0.72;
			float ring_main = exp(-pow(dist_main / 0.036, 2.0));
			float ring_echo = exp(-pow(dist_echo / 0.026, 2.0)) * 0.48;
			float env = smoothstep(0.0, 0.08, ripple_progress) * (1.0 - smoothstep(0.68, 1.0, ripple_progress));
			float ring_intensity = clamp(ring_main + ring_lead * 0.55 + ring_echo, 0.0, 1.0) * env;

			vec3 ring_col = (time_mode == 2)
				? mix(vec3(0.64, 0.28, 1.0), vec3(1.0, 0.92, 0.52), clamp(ring_main + ring_lead * 0.4, 0.0, 1.0))
				: mix(vec3(0.14, 0.86, 1.0), vec3(0.95, 1.0, 1.0), clamp(ring_main + ring_lead * 0.35, 0.0, 1.0));
			float ring_a = ring_intensity * 0.74;
			accum_rgb += ring_col * ring_a;
			accum_a = clamp(accum_a + ring_a * (1.0 - accum_a), 0.0, 0.90);
		}

		// 5. Subtle golden celebration edge warmth and twinkling perimeter sparkles.
		if (celeb > 0.001) {
			float rim_mask = smoothstep(0.62, 1.32, edge_r);
			float clock_t = (fx_time > 0.001) ? fx_time : TIME;
			vec2 cell_uv = UV * vec2(26.0, 15.0);
			vec2 cell_id = floor(cell_uv);
			vec2 cell_f = fract(cell_uv) - 0.5;
			float seed = hash12(cell_id + vec2(3.7, 9.1));
			float twinkle = pow(max(0.5 + 0.5 * sin(clock_t * (2.6 + seed * 3.8) + seed * TAU), 0.0), 6.0);
			vec2 jitter = (vec2(hash12(cell_id + 1.3), hash12(cell_id + 7.9)) - 0.5) * 0.48;
			vec2 d = abs(cell_f - jitter);
			float star = smoothstep(0.20, 0.02, d.x + d.y) * step(0.62, seed) * twinkle;
			vec3 celeb_warm = vec3(1.0, 0.89, 0.48);
			vec3 spark_col = mix(celeb_warm, vec3(1.0, 0.99, 0.88), star);
			float celeb_a = rim_mask * (0.095 + star * 0.36) * celeb;
			accum_rgb += spark_col * celeb_a;
			accum_a = clamp(accum_a + celeb_a * (1.0 - accum_a), 0.0, 0.88);
		}

		if (accum_a <= 0.0005) {
			COLOR = vec4(0.0);
		} else {
			// Subtle screen-space dither eliminates 8-bit gradient banding on dark/cyan vignettes.
			float dither = (hash12(FRAGCOORD.xy) - 0.5) / 255.0;
			COLOR = vec4(clamp(accum_rgb / accum_a + dither, vec3(0.0), vec3(1.0)), accum_a);
		}
	}
}
