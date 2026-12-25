shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, diffuse_burley, specular_schlick_ggx;

// World-space procedural island terrain shader driven by:
//   - control_tex (1024x563 RGBA8, filter_linear):
//       R = rock/slope/elevation blend (0..1)
//       G = continuous road/highway/rail SDF (0.0 centerline, 0.5 edge, 1.0 outside)
//       B = continuous river/beach SDF (0.0 water core, 0.5 shoreline/bank, 1.0 inland)
//       A = continuous pave/urban density mask (0.0 natural .. 1.0 dense city)
//   - district_id_tex (1024x563 R8, filter_nearest):
//       low 3 bits (code & 7)      = exact District ID (0..7)
//       bits 3..4 ((code >> 3)&3)  = dominant road/rail kind (0 none, 1 hwy, 2 sec, 3 rail)

uniform sampler2D control_tex : filter_linear, repeat_disable;
uniform sampler2D district_id_tex : filter_nearest, repeat_disable;
uniform vec2 world_half_size = vec2(2000.0, 1100.0);
uniform float sea_level = 0.0;
uniform float wet_sand_height = 0.8;
uniform float cliff_normal_threshold : hint_range(0.5, 0.95) = 0.78;
uniform float plss_grid_opacity : hint_range(0.0, 0.6) = 0.22;

global uniform float g_time_of_day;

varying vec3 world_pos;
varying vec3 world_normal;

vec3 srgb_to_lin(vec3 c) {
	return pow(max(c, vec3(0.0)), vec3(2.2));
}

float hash21(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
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

float fbm3(vec2 p) {
	float v = 0.0;
	float amp = 0.5;
	mat2 rot = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8));
	for (int i = 0; i < 3; i++) {
		v += amp * vnoise(p);
		p = rot * p * 2.04 + vec2(17.1, 31.7);
		amp *= 0.5;
	}
	return v;
}

float grid_line_aa(float coord, float period, float half_width, float fw) {
	float local = mod(coord, period);
	float dist = min(local, period - local);
	float aa = max(fw, 0.02);
	return 1.0 - smoothstep(half_width - aa, half_width + aa, dist);
}

vec3 sample_cliff_strata(vec3 wp, vec3 wn) {
	vec3 w = pow(abs(wn), vec3(4.0));
	w /= max(w.x + w.y + w.z, 0.0001);

	float warp = (fbm3(wp.xz * 0.035) - 0.5) * 3.4;
	float hy = wp.y + warp;

	float band_x = sin(hy * 0.85 + vnoise(wp.zy * 0.14) * 2.2);
	float band_z = sin(hy * 0.85 + vnoise(wp.xy * 0.14) * 2.2);
	float band_y = vnoise(wp.xz * 0.18) * 2.0 - 1.0;
	float strata = band_x * w.x + band_y * w.y + band_z * w.z;

	float micro_x = vnoise(wp.zy * 0.95);
	float micro_z = vnoise(wp.xy * 0.95);
	float micro_y = vnoise(wp.xz * 0.95);
	float micro = micro_x * w.x + micro_y * w.y + micro_z * w.z;

	float crevice = smoothstep(-0.78, -0.35, strata);
	vec3 shale = srgb_to_lin(vec3(0.36, 0.31, 0.27));
	vec3 sandstone = srgb_to_lin(vec3(0.60, 0.49, 0.38));
	vec3 limestone = srgb_to_lin(vec3(0.70, 0.62, 0.51));

	vec3 col = mix(shale, sandstone, clamp(strata * 0.5 + 0.5, 0.0, 1.0));
	col = mix(col, limestone, smoothstep(0.35, 0.88, strata) * 0.55);
	col *= mix(0.76, 1.08, micro);
	col *= mix(0.72, 1.0, crevice);
	return col;
}

vec3 sample_rural_fields(vec2 xz, float fw_x, float fw_z) {
	vec2 parcel_size = vec2(110.0, 95.0);
	vec2 cell = floor(xz / parcel_size);
	vec2 cell_local = mod(xz, parcel_size);
	float cell_hash = hash21(cell + vec2(3.7, 9.1));
	float angle_hash = hash21(cell + vec2(21.4, 5.3));

	// Warm saturated Pixar-grade wheat, clover, hay, and rich tilled soil (not bleached cream).
	vec3 field_col;
	float roughness_hint = 0.90;
	if (cell_hash < 0.30) {
		field_col = srgb_to_lin(vec3(0.72, 0.55, 0.16)); // rich golden wheat
	} else if (cell_hash < 0.58) {
		field_col = srgb_to_lin(vec3(0.36, 0.59, 0.20)); // lush fresh clover
	} else if (cell_hash < 0.80) {
		field_col = srgb_to_lin(vec3(0.53, 0.59, 0.19)); // warm sunlit hay pasture
	} else {
		field_col = srgb_to_lin(vec3(0.45, 0.31, 0.18)); // rich tilled loam
		roughness_hint = 0.95;
	}

	// Rotate plow furrows per parcel cell.
	float ang = (angle_hash * 3.14159265);
	float ca = cos(ang);
	float sa = sin(ang);
	vec2 centered = cell_local - parcel_size * 0.5;
	vec2 rot_p = vec2(centered.x * ca - centered.y * sa, centered.x * sa + centered.y * ca);
	float furrow_fw = max(length(vec2(fw_x, fw_z)), 0.05);
	float furrow_fade = 1.0 - smoothstep(1.2, 4.0, furrow_fw);
	float furrow = sin(rot_p.x * 1.45) * 0.5 + 0.5;
	field_col *= mix(1.0, mix(0.84, 1.12, furrow), furrow_fade * (roughness_hint > 0.92 ? 0.9 : 0.6));

	// Macro soil moisture breakup so large fields never read flat.
	float moisture = fbm3(xz * 0.018);
	field_col *= mix(0.90, 1.10, moisture);

	// Crisp anti-aliased hedgerow borders between crop parcels.
	float edge_x = min(cell_local.x, parcel_size.x - cell_local.x);
	float edge_z = min(cell_local.y, parcel_size.y - cell_local.y);
	float border_x = 1.0 - smoothstep(2.4 - max(fw_x, 0.05), 2.4 + max(fw_x, 0.05), edge_x);
	float border_z = 1.0 - smoothstep(2.4 - max(fw_z, 0.05), 2.4 + max(fw_z, 0.05), edge_z);
	float border = max(border_x, border_z);
	vec3 hedge = srgb_to_lin(vec3(0.24, 0.42, 0.16));
	return mix(field_col, hedge, border * 0.92);
}

vec3 sample_city_grid(vec2 xz, float period, float road_w, float sidewalk_w, vec3 road_col, vec3 sidewalk_col, vec3 block_col, float fw_x, float fw_z) {
	float gx = mod(xz.x, period);
	float gz = mod(xz.y, period);
	float aa_x = max(fw_x, 0.05);
	float aa_z = max(fw_z, 0.05);

	float in_road_x = 1.0 - smoothstep(road_w - aa_x, road_w + aa_x, gx);
	float in_road_z = 1.0 - smoothstep(road_w - aa_z, road_w + aa_z, gz);
	float road_mask = max(in_road_x, in_road_z);

	float in_sw_x = 1.0 - smoothstep(road_w + sidewalk_w - aa_x, road_w + sidewalk_w + aa_x, gx);
	float in_sw_z = 1.0 - smoothstep(road_w + sidewalk_w - aa_z, road_w + sidewalk_w + aa_z, gz);
	float sw_mask = max(in_sw_x, in_sw_z);

	// Subtle brick/slab variation inside blocks.
	float brick_grid = grid_line_aa(xz.x, 4.0, 0.08, fw_x) + grid_line_aa(xz.y, 4.0, 0.08, fw_z);
	float block_var = fbm3(xz * 0.04);
	vec3 block_final = block_col * mix(0.88, 1.08, block_var) * mix(1.0, 0.88, clamp(brick_grid, 0.0, 1.0) * 0.45);

	// Sidewalk joint lines.
	float sw_joint = max(grid_line_aa(xz.x, 3.0, 0.07, fw_x), grid_line_aa(xz.y, 3.0, 0.07, fw_z));
	vec3 sw_final = sidewalk_col * mix(1.0, 0.86, sw_joint * 0.5);

	// Asphalt micro-aggregate speckle.
	float agg = vnoise(xz * 2.2) * 0.65 + vnoise(xz * 6.5) * 0.35;
	vec3 asphalt_final = road_col * mix(0.86, 1.14, agg);

	// Subtle dashed lane divider on city grid streets.
	float center_x = 1.0 - smoothstep(0.18 - aa_x, 0.18 + aa_x, abs(gx - road_w * 0.5));
	float center_z = 1.0 - smoothstep(0.18 - aa_z, 0.18 + aa_z, abs(gz - road_w * 0.5));
	float dash_x = smoothstep(0.35, 0.45, fract(xz.y * 0.11));
	float dash_z = smoothstep(0.35, 0.45, fract(xz.x * 0.11));
	float stripe = max(center_x * dash_x * (1.0 - in_road_z), center_z * dash_z * (1.0 - in_road_x));
	asphalt_final = mix(asphalt_final, srgb_to_lin(vec3(0.82, 0.72, 0.30)), stripe * 0.65);

	vec3 col = mix(block_final, sw_final, sw_mask);
	col = mix(col, asphalt_final, road_mask);
	return col;
}

void vertex() {
	vec4 wp = MODEL_MATRIX * vec4(VERTEX, 1.0);
	world_pos = wp.xyz;
	world_normal = normalize(mat3(MODEL_MATRIX) * NORMAL);
}

void fragment() {
	vec2 world_uv = clamp((world_pos.xz + world_half_size) / (world_half_size * 2.0), vec2(0.0), vec2(1.0));
	vec4 ctrl = texture(control_tex, world_uv);
	int raw_code = int(round(texture(district_id_tex, world_uv).r * 255.0));
	int district_id = raw_code & 7;
	int net_kind = (raw_code >> 3) & 3; // 0=none, 1=highway, 2=secondary, 3=rail

	float rock_mask = ctrl.r;
	float road_sdf = ctrl.g;
	float water_sdf = ctrl.b;
	float pave_mask = ctrl.a;

	vec2 xz = world_pos.xz;
	float fw_x = fwidth(xz.x);
	float fw_z = fwidth(xz.y);
	float fw_road = max(fwidth(road_sdf), 0.008);
	float fw_water = max(fwidth(water_sdf), 0.008);

	float h = world_pos.y;
	vec3 wn = normalize(world_normal);

	float macro_n = fbm3(xz * 0.014 + vec2(4.2, -2.7));
	float mid_n = fbm3(xz * 0.075);
	float micro_n = vnoise(xz * 1.9);
	float agg = vnoise(xz * 2.5) * 0.6 + vnoise(xz * 7.5) * 0.4;

	// Vibrant lush meadow base palette.
	vec3 meadow_deep = srgb_to_lin(vec3(0.20, 0.42, 0.14));
	vec3 meadow_bright = srgb_to_lin(vec3(0.35, 0.59, 0.19));
	vec3 meadow_warm = srgb_to_lin(vec3(0.45, 0.63, 0.22));
	vec3 meadow = mix(meadow_deep, meadow_bright, macro_n);
	meadow = mix(meadow, meadow_warm, smoothstep(0.55, 0.90, mid_n) * 0.35);
	meadow *= mix(0.92, 1.07, micro_n);

	vec3 col = meadow;
	float rough = 0.88;

	if (district_id == 0) {
		// Ocean seabed beneath water plane.
		float depth_t = clamp((sea_level - h) / 14.0, 0.0, 1.0);
		col = mix(srgb_to_lin(vec3(0.76, 0.66, 0.44)), srgb_to_lin(vec3(0.14, 0.26, 0.34)), depth_t);
		rough = 0.92;
	} else if (district_id == 1) {
		// Frontier: rich alpine forest green grading to mountain moss + subtle 200 m PLSS grid.
		float elev_t = clamp((h - 8.0) / 100.0, 0.0, 1.0);
		vec3 alpine_low = srgb_to_lin(vec3(0.21, 0.41, 0.17));
		vec3 alpine_high = srgb_to_lin(vec3(0.38, 0.49, 0.26));
		col = mix(alpine_low, alpine_high, elev_t) * mix(0.88, 1.12, mid_n);
		float gx = grid_line_aa(xz.x, 200.0, 1.15, fw_x);
		float gz = grid_line_aa(xz.y, 200.0, 1.15, fw_z);
		float plss = max(gx, gz);
		col = mix(col, srgb_to_lin(vec3(0.16, 0.26, 0.14)), plss * plss_grid_opacity);
		rough = 0.90;
	} else if (district_id == 2) {
		// Rural: rotated 110x95 m crop furrow parcels.
		col = sample_rural_fields(xz, fw_x, fw_z);
		rough = 0.92;
	} else if (district_id == 3) {
		// Rurban: lush meadow estates with soft clover patches.
		col = mix(meadow, srgb_to_lin(vec3(0.46, 0.61, 0.22)), smoothstep(0.35, 0.78, macro_n) * 0.45);
		rough = 0.89;
	} else if (district_id == 4) {
		// Suburban: crisp manicured lawns with subtle lot lines.
		vec3 lawn = mix(srgb_to_lin(vec3(0.27, 0.54, 0.20)), srgb_to_lin(vec3(0.35, 0.62, 0.23)), macro_n);
		float mow = sin((xz.x * 0.55 + xz.y * 0.25)) * 0.035;
		lawn *= (1.0 + mow * (1.0 - smoothstep(0.8, 3.0, max(fw_x, fw_z))));
		float lot_edge = max(grid_line_aa(xz.x, 42.0, 0.65, fw_x), grid_line_aa(xz.y, 42.0, 0.65, fw_z));
		col = mix(lawn, srgb_to_lin(vec3(0.21, 0.41, 0.15)), lot_edge * 0.25);
		rough = 0.86;
	} else if (district_id == 5) {
		// Peri-Urban: warm concrete/gravel pad transition blended with meadow edges.
		vec3 warm_pave = srgb_to_lin(vec3(0.56, 0.49, 0.42)) * mix(0.90, 1.08, agg);
		col = mix(meadow, warm_pave, clamp(pave_mask * 1.15, 0.35, 0.85));
		rough = 0.85;
	} else if (district_id == 6) {
		// Urban: orthogonal 82 m asphalt/sidewalk/brick grid.
		col = sample_city_grid(
			xz,
			82.0,
			14.0,
			5.0,
			srgb_to_lin(vec3(0.22, 0.24, 0.27)),
			srgb_to_lin(vec3(0.66, 0.62, 0.56)),
			srgb_to_lin(vec3(0.58, 0.45, 0.38)),
			fw_x,
			fw_z
		);
		rough = 0.83;
	} else {
		// Megalopolis: crisp orthogonal 68 m peninsula plaza grid.
		col = sample_city_grid(
			xz,
			68.0,
			13.0,
			4.5,
			srgb_to_lin(vec3(0.18, 0.20, 0.24)),
			srgb_to_lin(vec3(0.58, 0.60, 0.64)),
			srgb_to_lin(vec3(0.45, 0.48, 0.54)),
			fw_x,
			fw_z
		);
		rough = 0.80;
	}

	// Triplanar sedimentary cliff rock strata (sharp world_normal.y < 0.78 + control rock blend).
	float slope_rock = 1.0 - smoothstep(cliff_normal_threshold - 0.14, cliff_normal_threshold, wn.y);
	float rock_blend = clamp(max(slope_rock, smoothstep(0.32, 0.78, rock_mask)), 0.0, 1.0);
	if (rock_blend > 0.01) {
		vec3 rock_col = sample_cliff_strata(world_pos, wn);
		col = mix(col, rock_col, rock_blend);
		rough = mix(rough, 0.88, rock_blend);
	}

	// Riverbanks, sandy beaches, and wet-sand darkening below y < 0.8 m.
	float beach_band = 1.0 - smoothstep(sea_level + 1.2, sea_level + 2.6, h);
	float river_bank = 1.0 - smoothstep(0.48 - fw_water, 0.78 + fw_water, water_sdf);
	float river_bed = 1.0 - smoothstep(0.38 - fw_water, 0.52 + fw_water, water_sdf);

	vec3 dry_sand = srgb_to_lin(vec3(0.80, 0.69, 0.49)) * mix(0.92, 1.08, agg);
	vec3 wet_sand = srgb_to_lin(vec3(0.42, 0.35, 0.24)) * mix(0.92, 1.08, agg);
	vec3 cobble_bank = srgb_to_lin(vec3(0.54, 0.49, 0.40)) * mix(0.86, 1.12, agg);

	// Keep steep coastal cliffs rocky rather than sandy.
	float sand_mask = max(beach_band, smoothstep(0.44, 0.16, water_sdf) * beach_band) * (1.0 - rock_blend * 0.78);
	float wet_mask = 1.0 - smoothstep(wet_sand_height - 0.35, wet_sand_height + 0.15, h);
	vec3 shore_col = mix(dry_sand, wet_sand, wet_mask);

	col = mix(col, cobble_bank, river_bank * (1.0 - beach_band) * (1.0 - rock_blend * 0.4));
	col = mix(col, shore_col, sand_mask);
	rough = mix(rough, mix(0.90, 0.22, wet_mask), sand_mask);

	// Crisp tinted riverbed hint where chunk terrain dips beneath river water.
	float in_inland_river = river_bed * smoothstep(sea_level + 0.6, sea_level + 2.2, h);
	col = mix(col, srgb_to_lin(vec3(0.16, 0.44, 0.52)), in_inland_river * 0.65);
	rough = mix(rough, 0.24, in_inland_river * 0.65);

	// Anti-aliased road / highway / secondary trail / rail overlays from continuous SDF + nearest type.
	if (net_kind == 1 && road_sdf < 0.85) {
		float edge = 1.0 - smoothstep(0.50 - fw_road, 0.50 + fw_road, road_sdf);
		float shoulder = 1.0 - smoothstep(0.68 - fw_road, 0.78 + fw_road, road_sdf);
		vec3 asphalt_col = srgb_to_lin(vec3(0.20, 0.21, 0.24)) * mix(0.86, 1.14, agg);
		vec3 shoulder_col = srgb_to_lin(vec3(0.76, 0.44, 0.18)) * mix(0.92, 1.06, agg);

		float center_line = 1.0 - smoothstep(0.055 - fw_road, 0.055 + fw_road, road_sdf);
		float dash = smoothstep(0.32, 0.46, fract((xz.x + xz.y) * 0.085));
		float white_edge = (1.0 - smoothstep(0.028 - fw_road, 0.028 + fw_road, abs(road_sdf - 0.44)));

		asphalt_col = mix(asphalt_col, srgb_to_lin(vec3(0.88, 0.72, 0.18)), center_line * dash);
		asphalt_col = mix(asphalt_col, srgb_to_lin(vec3(0.86, 0.85, 0.80)), white_edge * 0.85);

		col = mix(col, shoulder_col, shoulder);
		col = mix(col, asphalt_col, edge);
		rough = mix(rough, mix(0.86, 0.78, edge), shoulder);
	} else if (net_kind == 2 && road_sdf < 0.78) {
		float edge = 1.0 - smoothstep(0.46 - fw_road, 0.62 + fw_road, road_sdf);
		vec3 sec_col = (district_id == 1)
			? srgb_to_lin(vec3(0.50, 0.38, 0.25)) * mix(0.86, 1.12, agg)
			: srgb_to_lin(vec3(0.32, 0.32, 0.33)) * mix(0.88, 1.12, agg);
		col = mix(col, sec_col, edge);
		rough = mix(rough, 0.88, edge);
	} else if (net_kind == 3 && road_sdf < 0.82) {
		float edge = 1.0 - smoothstep(0.48 - fw_road, 0.72 + fw_road, road_sdf);
		vec3 ballast = srgb_to_lin(vec3(0.21, 0.20, 0.22)) * mix(0.76, 1.18, agg);
		col = mix(col, ballast, edge);
		rough = mix(rough, 0.94, edge);
	}

	// Gentle global daylight mood modulation without clipping bright fields.
	float day_warm = 0.96 + 0.08 * sin(g_time_of_day * 6.2831853);
	ALBEDO = col * day_warm;
	ROUGHNESS = rough;
	METALLIC = 0.0;
	SPECULAR = mix(0.28, 0.52, wet_mask * sand_mask);
}
