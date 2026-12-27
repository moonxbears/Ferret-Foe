shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_disabled, diffuse_burley, specular_schlick_ggx;

// Stylized opaque matte-clay foliage shader for single-surface trees, bushes, hedgerows,
// wildflowers, and grass tufts. Reads COLOR.rgb for albedo, COLOR.a as wind height mask
// (0 = grounded trunk/branches/roots, 1 = canopy/blade tips), and optional INSTANCE_CUSTOM.rgb
// when INSTANCE_CUSTOM.a > 0.01 for per-instance tinting (blossoms stay protected so pastel
// flowers remain crisp). Uses rotated multi-axis painterly leaf-cluster breakup, crisp tuft
// normal relief & inner-crown AO, matte velvety roughness (zero plastic balloon sheen!), and
// warm golden-lime subsurface BACKLIGHT.

global uniform float g_wind_strength;
global uniform vec2 g_wind_dir;
// Per-episode biome madness (x = Ep1 Frontier/Rural, y = Ep2 Suburban/Rurban, z = Ep3 Urban, w = Ep4 Mega).
global uniform vec4 g_biome_madness;

uniform float sway_amp : hint_range(0.0, 1.0) = 0.22;
uniform float sway_speed : hint_range(0.2, 5.0) = 1.55;
uniform float flutter_amp : hint_range(0.0, 0.2) = 0.04;
uniform float ao_darkness : hint_range(0.0, 0.6) = 0.28;
uniform float translucency : hint_range(0.0, 1.5) = 0.60;
uniform float leaf_dapple_amp : hint_range(0.0, 0.35) = 0.19;
uniform float bark_grain_amp : hint_range(0.0, 0.25) = 0.075;

varying vec3 v_albedo;
varying vec3 v_world_pos;
varying vec3 v_world_normal;
varying vec3 v_local_pos;
varying float v_height_mask;
varying float v_is_leaf;

// Rotated multi-axis 3D painterly leaf-cluster field (zero texture lookups, no axis-aligned striping).
float eval_leaf_cluster(vec3 p) {
	vec3 r1 = vec3(
		p.x * 0.80 + p.z * 0.60,
		p.y * 0.92 - p.x * 0.38,
		-p.x * 0.60 + p.z * 0.80
	);
	vec3 r2 = vec3(
		p.x * 0.42 - p.y * 0.78 + p.z * 0.46,
		p.y * 0.60 + p.z * 0.72,
		p.x * 0.86 + p.y * 0.32 - p.z * 0.39
	);
	float c1 = sin(r1.x * 2.3 + sin(r1.z * 1.9 + r1.y * 1.4)) * cos(r1.z * 2.1 - sin(r1.x * 1.6));
	float c2 = sin(r2.x * 3.1 + r2.y * 2.2) * cos(r2.z * 2.7 - r2.x * 1.8);
	return c1 * 0.62 + c2 * 0.38;
}

void vertex() {
	float height_mask = clamp(COLOR.a, 0.0, 1.0);
	vec3 srgb_col = COLOR.rgb;
	// Classify from untinted sRGB vertex color so linear decode & tinting never corrupt separation.
	float is_leaf = smoothstep(0.02, 0.12, srgb_col.g - max(srgb_col.r, srgb_col.b));
	// foliage_meshes.rs authors sRGB vertex colors; decode to linear for Forward+ HDR lighting.
	vec3 raw_col = pow(max(srgb_col, vec3(0.0)), vec3(2.2));

	v_height_mask = height_mask;
	v_is_leaf = is_leaf;
	v_local_pos = VERTEX;

	vec3 inst_origin = MODEL_MATRIX[3].xyz;
	float phase = dot(inst_origin.xz, vec2(0.13, 0.19)) + VERTEX.x * 0.34 + VERTEX.z * 0.26;
	vec2 wdir = length(g_wind_dir) > 0.001 ? normalize(g_wind_dir) : vec2(0.85, 0.52);

	float gust = sin(TIME * sway_speed + phase) * 0.72 + sin(TIME * sway_speed * 2.05 + phase * 1.85) * 0.28;
	float flutter = sin(TIME * sway_speed * 4.2 + dot(VERTEX.xyz, vec3(2.9, 2.5, 3.4)) + phase);
	float sway = (gust * sway_amp + flutter * flutter_amp) * g_wind_strength * height_mask * height_mask;

	// Zero displacement on trunks/branches/roots where height_mask == 0.0.
	VERTEX.x += wdir.x * sway;
	VERTEX.z += wdir.y * sway;
	VERTEX.y -= abs(sway) * 0.10;

	// Storybook crooked pine lean driven by Ep1 madness (0.0 leaves trees strictly unchanged).
	float ep1_madness = clamp(g_biome_madness.x, 0.0, 1.0);
	if (ep1_madness > 0.001 && height_mask > 0.001) {
		float crook_seed = fract(inst_origin.x * 0.137 + inst_origin.z * 0.193);
		float crook_ang = crook_seed * 6.2831853;
		vec2 crook_dir = vec2(cos(crook_ang), sin(crook_ang));
		float crook_scale = mix(0.45, 1.0, fract(crook_seed * 7.31));
		float crook_curve = height_mask * height_mask + sin(height_mask * 3.14159265) * 0.22;
		float crook_amt = 0.62 * crook_scale * ep1_madness * crook_curve;
		VERTEX.x += crook_dir.x * crook_amt;
		VERTEX.z += crook_dir.y * crook_amt;
		VERTEX.y -= crook_amt * 0.12;
	}

	vec3 world_p = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	v_world_pos = world_p;
	v_world_normal = normalize(MODEL_NORMAL_MATRIX * NORMAL);

	// Apply per-instance tint fully on foliage leaves, lightly on blossoms to keep pastels bright.
	vec3 base_col = raw_col;
#if CURRENT_RENDERER != RENDERER_COMPATIBILITY
	if (INSTANCE_CUSTOM.a > 0.01) {
		float tint_w = clamp(INSTANCE_CUSTOM.a, 0.0, 1.0) * mix(0.14, 1.0, is_leaf);
		base_col *= mix(vec3(1.0), clamp(INSTANCE_CUSTOM.rgb, vec3(0.5), vec3(1.5)), tint_w);
	}
#else
	// Work around Godot 4.8 GLES3 MultiMesh attribute offset bug when use_custom_data=true & use_colors=false:
	// derive subtle organic per-instance canopy variation from world-locked instance origin.
	vec3 hp3 = fract(vec3(inst_origin.xz, inst_origin.x + inst_origin.z) * vec3(0.1031, 0.1030, 0.0973));
	hp3 += dot(hp3, hp3.yzx + 33.33);
	vec3 h_rand = fract((hp3.xxy + hp3.yzz) * hp3.zyx);
	vec3 gl_tint = vec3(
		mix(0.90, 1.12, h_rand.x),
		mix(0.95, 1.12, h_rand.y),
		mix(0.80, 1.02, h_rand.z)
	);
	base_col *= mix(vec3(1.0), gl_tint, 0.45 * is_leaf);
#endif
	v_albedo = base_col;
}

void fragment() {
	float is_foliage = smoothstep(0.01, 0.06, v_height_mask);
	float is_leaf = v_is_leaf;
	float is_blossom = is_foliage * (1.0 - is_leaf);
	float is_bark = (1.0 - is_foliage) * (1.0 - is_leaf);

	float cam_dist = length(v_world_pos - CAMERA_POSITION_WORLD);
	float broad_fade = 1.0 - smoothstep(42.0, 180.0, cam_dist);
	float fine_fade = 1.0 - smoothstep(16.0, 85.0, cam_dist);
	float up_fac = clamp(v_world_normal.y * 0.5 + 0.5, 0.0, 1.0);
	float crown_grad = smoothstep(0.06, 0.90, mix(v_height_mask, up_fac, 0.58));

	// Rotated multi-axis painterly leaf-cluster breakup + analytic normal gradient (kills plastic blobs).
	float cluster_step = 0.0;
	float fine_sprig = 0.0;
	vec3 tuft_n = vec3(0.0);
	if (is_leaf > 0.01 && broad_fade > 0.001) {
		vec3 dp_b = v_world_pos * 1.18;
		float c0 = eval_leaf_cluster(dp_b);
		float cx = eval_leaf_cluster(dp_b + vec3(0.14, 0.0, 0.0));
		float cy = eval_leaf_cluster(dp_b + vec3(0.0, 0.14, 0.0));
		float cz = eval_leaf_cluster(dp_b + vec3(0.0, 0.0, 0.14));
		cluster_step = (smoothstep(-0.34, 0.42, c0) * 2.0 - 1.0) * broad_fade;
		vec3 tuft_grad = vec3(c0 - cx, c0 - cy, c0 - cz);
		float tg_len = length(tuft_grad);
		tuft_n = tg_len > 1e-4 ? (tuft_grad / tg_len) : vec3(0.0);
		if (fine_fade > 0.001) {
			fine_sprig = eval_leaf_cluster(v_world_pos * 3.65) * fine_fade;
		}
	}
	float dapple = cluster_step * 0.72 + fine_sprig * 0.28;
	float pocket_ao = mix(0.76, 1.06, smoothstep(-0.65, 0.35, cluster_step) * broad_fade + (1.0 - broad_fade) * 0.85);

	// Rich painterly canopy grading in linear space: cool pine-emerald shadows -> sunlit olive-chartreuse tips.
	vec3 leaf_col = vec3(0.0);
	if (is_leaf > 0.01) {
		float crown_ao = mix(1.0 - min(ao_darkness * 1.38, 0.52), 1.06, smoothstep(0.06, 0.86, v_height_mask));
		vec3 crown_tint = mix(vec3(0.52, 0.78, 0.86), vec3(1.16, 1.10, 0.64), crown_grad);
		vec3 dapple_tint = mix(vec3(0.74, 0.88, 0.84), vec3(1.14, 1.10, 0.78), clamp(dapple * 0.5 + 0.5, 0.0, 1.0));
		float dapple_strength = min(leaf_dapple_amp * 1.55, 0.34);
		leaf_col = v_albedo * crown_ao * pocket_ao * crown_tint * dapple_tint * (1.0 + dapple * dapple_strength);
	}

	// Soft matte painted-clay pastel petals with clean separation (no leaf dapple).
	vec3 blossom_col = v_albedo * mix(0.90, 1.06, up_fac);

	// Cylindrical furrowed chestnut bark with stronger root-grounding contact AO.
	vec3 bark_col = vec3(0.0);
	if (is_bark > 0.01) {
		float root_ao = mix(0.60, 1.04, smoothstep(0.0, 1.35, v_local_pos.y));
		float furrow = 0.0;
		if (broad_fade > 0.001) {
			float ang = atan(v_local_pos.z, v_local_pos.x + 1e-5);
			float bark_warp = sin(v_local_pos.y * 2.4 + ang * 2.0) * 0.45;
			furrow = (sin(ang * 11.0 + bark_warp) * 0.62 + cos(ang * 23.0 - v_local_pos.y * 1.5) * 0.38) * broad_fade;
		}
		float bark_strength = bark_grain_amp * 1.65;
		bark_col = v_albedo * root_ao * (1.0 + furrow * bark_strength);
	}

	vec3 final_col = leaf_col * is_leaf + blossom_col * is_blossom + bark_col * is_bark;

	// World-locked analytic tuft normal relief + soft upward sunlight wrap so crowns read lush & leafy.
	mat3 view_rot = mat3(VIEW_MATRIX);
	vec3 view_up = normalize(view_rot * vec3(0.0, 1.0, 0.0));
	vec3 leaf_bump = (view_rot * tuft_n) * (0.48 * broad_fade * is_leaf);
	float soft_up_w = 0.24 * is_leaf + 0.14 * is_blossom;
	NORMAL = normalize(mix(NORMAL + leaf_bump, view_up, soft_up_w));

	vec3 clamped_col = clamp(final_col, vec3(0.0), vec3(1.0));
	ALBEDO = clamped_col;
	// Matte velvety foliage roughness (kills plastic balloon sheen on deciduous trees!).
	ROUGHNESS = 0.92 * is_leaf + 0.78 * is_blossom + 0.94 * is_bark;
	METALLIC = 0.0;
	SPECULAR = 0.08 * is_leaf + 0.16 * is_blossom + 0.10 * is_bark;
	RIM = 0.05 * is_leaf + 0.10 * is_blossom;
	RIM_TINT = 0.85;

	// Warm golden-lime subsurface backlight wraps sunlight softly through outer leaf clusters.
	float tip_rim = smoothstep(0.18, 0.95, max(up_fac, v_height_mask)) * mix(0.65, 1.15, clamp(cluster_step * 0.5 + 0.5, 0.0, 1.0));
	vec3 leaf_backlight = clamped_col * vec3(0.84, 0.96, 0.24) * translucency * (0.34 + 0.66 * tip_rim);
	vec3 blossom_backlight = clamped_col * vec3(0.56, 0.46, 0.36) * translucency;
	BACKLIGHT = leaf_backlight * is_leaf + blossom_backlight * is_blossom;
}
