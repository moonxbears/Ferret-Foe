shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_disabled, unshaded;

// Canonical multi-mode animated 3D VFX shader for Frizzy Foe wearable abilities,
// world gizmos, and the Wardrobe 3D Preview Studio (Forward+ AGX HDR-calibrated).
//
// Modes (`vfx_mode`):
//   0 - Fresnel Energy Dome / Bubble (scrolling hex lattice + caustic shimmer + normal wobble)
//   1 - Iridescent Soap Bubble (thin-film rainbow Fresnel shift + glossy specular glint)
//   2 - Scrolling Plasma / Energy Beam (hot HDR core + longitudinal energy stripes + edge flare)
//   3 - Swirling Helical Vortex / Wind / Tractor-Beam Cone (helical spiral bands + tip/base fade)
//   4 - Spinning Portal Vortex / Shockwave Ring (spiral vortex + concentric rings + blazing rim)
//   5 - Neon Scanline Grid / Shimmering Mime Glass (anti-aliased neon grid + scan sweep + Fresnel)

// Visual effect mode selector: 0=Dome, 1=Soap, 2=Beam, 3=Cone, 4=Ring/Portal, 5=Neon Wall.
uniform int vfx_mode = 0;
// Base body color of the effect (converted from sRGB to linear automatically).
uniform vec3 primary_color : source_color = vec3(0.25, 0.88, 1.0);
// Luminous rim, crest, and core accent highlight color.
uniform vec3 rim_color : source_color = vec3(0.85, 0.98, 1.0);
// Overall alpha opacity multiplier before Fresnel and pattern modulation.
uniform float opacity : hint_range(0.0, 1.0) = 0.65;
// HDR emissive luminance boost (values > 1.0 feed Forward+ Glow/Bloom).
uniform float emission_boost : hint_range(0.5, 4.0) = 1.8;
// Animation scroll and swirl speed in cycles/radians per second.
uniform float scroll_speed : hint_range(0.0, 12.0) = 2.6;
// Spatial tiling density for hex grids, stripes, spiral arms, and scanline cells.
uniform float pattern_scale : hint_range(1.0, 24.0) = 6.0;
// Local-space vertex normal breathing displacement amplitude in mesh units (0 disables wobble).
uniform float wobble_amp : hint_range(0.0, 0.12) = 0.015;
// Exponent shaping Fresnel rim falloff sharpness.
uniform float fresnel_power : hint_range(0.5, 5.0) = 2.2;

varying vec2 v_uv;
varying vec3 v_local_normal;

// Crisp anti-aliased hexagonal lattice border + subtle vertex node glow.
vec2 hex_lattice_aa(vec2 p) {
	const vec2 s = vec2(1.0, 1.7320508);
	vec2 h = s * 0.5;
	vec2 a = mod(p, s) - h;
	vec2 b = mod(p - h, s) - h;
	vec2 gv = (dot(a, a) < dot(b, b)) ? a : b;
	vec2 ag = abs(gv);
	float edge_dist = 0.5 - max(dot(ag, normalize(s)), ag.x);
	float fw = clamp(length(fwidth(p)) * 0.65, 0.012, 0.14);
	float edge_line = 1.0 - smoothstep(0.02, 0.065 + fw, edge_dist);
	float corner_dist = abs(ag.x - 0.5) + abs(ag.y - 0.288675);
	float node_dot = 1.0 - smoothstep(0.04, 0.12 + fw, corner_dist);
	return vec2(edge_line, node_dot);
}

void vertex() {
	v_uv = UV;
	v_local_normal = NORMAL;

	if (wobble_amp > 0.0001) {
		float t = TIME * max(scroll_speed, 1.0);
		float wave = sin(VERTEX.x * 9.0 + t * 1.35) * cos(VERTEX.y * 8.0 - t * 1.15)
			+ 0.45 * sin((VERTEX.z + VERTEX.y) * 12.0 + t * 1.70);
		VERTEX += NORMAL * (wave * wobble_amp);
	}
}

void fragment() {
	vec3 n_view = normalize(NORMAL);
	vec3 v_view = normalize(VIEW);
	float ndv = clamp(abs(dot(n_view, v_view)), 0.0, 1.0);
	float fresnel = pow(1.0 - ndv, fresnel_power);

	vec3 col = primary_color;
	float luma = emission_boost;
	float alpha = opacity;

	if (vfx_mode == 0) {
		// Mode 0: Fresnel Energy Dome / Bubble (AA hex + vertex nodes + dual caustic + double rim).
		vec2 hex_uv = vec2(
			v_uv.x * pattern_scale * 2.0 + TIME * scroll_speed * 0.08,
			v_uv.y * pattern_scale - TIME * scroll_speed * 0.16
		);
		vec2 hex = hex_lattice_aa(hex_uv);
		float hex_lines = hex.x;
		float hex_nodes = hex.y;
		float c1 = sin((v_uv.x * pattern_scale * 1.5 + v_uv.y * pattern_scale * 0.75) * PI + TIME * scroll_speed * 0.9);
		float c2 = cos((v_uv.x * pattern_scale * 1.1 - v_uv.y * pattern_scale * 1.35) * PI - TIME * scroll_speed * 1.15);
		float caustic = smoothstep(0.32, 0.96, (c1 * c2) * 0.5 + 0.5);
		float rim_hot = pow(1.0 - ndv, fresnel_power * 1.75);

		float glow_mix = clamp(fresnel * 0.80 + hex_lines * 0.42 + hex_nodes * 0.36 + caustic * 0.28 + rim_hot * 0.42, 0.0, 1.0);
		col = mix(primary_color, rim_color, glow_mix);
		luma = emission_boost * mix(0.68, 1.68, clamp(fresnel * 0.86 + hex_lines * 0.44 + hex_nodes * 0.38 + caustic * 0.25, 0.0, 1.0));
		alpha = opacity * (0.20 + fresnel * 0.94 + hex_lines * 0.28 + hex_nodes * 0.20 + caustic * 0.16);
	} else if (vfx_mode == 1) {
		// Mode 1: Iridescent Soap Bubble (cosine thin-film interference + sky band + dual glint).
		float swirl = sin(v_uv.x * TAU * 2.0 + TIME * 1.15) * 0.28
			+ cos(v_uv.y * pattern_scale * 0.85 - TIME * 0.85) * 0.22;
		float film_phase = ndv * 1.35 + swirl + TIME * max(scroll_speed, 1.8) * 0.14;
		vec3 rainbow = 0.56 + 0.44 * cos(TAU * (film_phase + vec3(0.0, 0.33, 0.67)));

		vec3 light_a = normalize(vec3(0.45, 0.72, 0.52));
		vec3 light_b = normalize(vec3(-0.55, -0.35, 0.75));
		vec3 half_a = normalize(light_a + v_view);
		vec3 half_b = normalize(light_b + v_view);
		float glint_a = pow(clamp(abs(dot(n_view, half_a)), 0.0, 1.0), 56.0);
		float glint_b = pow(clamp(abs(dot(n_view, half_b)), 0.0, 1.0), 22.0) * 0.44;
		// Crisp stylized studio horizon reflection ribbon across the upper curve.
		float sky_band = smoothstep(0.32, 0.72, n_view.y) * smoothstep(0.95, 0.55, ndv) * 0.28;
		float glint = clamp(glint_a + glint_b + sky_band, 0.0, 1.0);

		vec3 film_col = mix(primary_color, rainbow, clamp(0.48 + fresnel * 0.52, 0.0, 1.0));
		col = mix(film_col, rim_color, clamp(fresnel * 0.32 + glint * 0.92, 0.0, 1.0));
		luma = emission_boost * (0.76 + fresnel * 0.58 + glint * 1.25);
		alpha = opacity * (0.14 + fresnel * 0.98) + glint * 0.78;
	} else if (vfx_mode == 2) {
		// Mode 2: Scrolling Plasma / Energy Beam (saturated sheath + tight hot spine + helices).
		float hot_spine = pow(ndv, 5.0);
		float helix_a = sin((v_uv.y * pattern_scale * 2.2 + v_uv.x * 2.0 - TIME * scroll_speed * 2.3) * TAU) * 0.5 + 0.5;
		float helix_b = sin((v_uv.y * pattern_scale * 3.8 - v_uv.x * 3.0 - TIME * scroll_speed * 3.5) * TAU) * 0.5 + 0.5;
		float energy = clamp(pow(helix_a, 1.95) * 0.62 + pow(helix_b, 2.6) * 0.46, 0.0, 1.0);

		col = mix(primary_color, rim_color, clamp(hot_spine * 0.78 + energy * 0.24, 0.0, 0.85));
		luma = emission_boost * (0.76 + hot_spine * 0.50 + energy * 0.28 + fresnel * 0.16);
		alpha = opacity * (0.64 + hot_spine * 0.32 + fresnel * 0.30 + energy * 0.14);
	} else if (vfx_mode == 3) {
		// Mode 3: Swirling Helical Vortex / Wind / Tractor-Beam Cone (tapered dual spiral ribbons).
		float warp = sin(v_uv.y * 10.0 - TIME * scroll_speed * 1.4) * 0.08;
		float spiral_a = sin(((v_uv.x + warp) * pattern_scale + v_uv.y * 4.0) * TAU - TIME * scroll_speed) * 0.5 + 0.5;
		float spiral_b = sin(((v_uv.x - warp) * (pattern_scale * 0.5) + v_uv.y * 7.0) * TAU - TIME * scroll_speed * 1.65) * 0.5 + 0.5;
		float bands = clamp(pow(spiral_a, 1.7) * 0.76 + pow(spiral_b, 2.3) * 0.44, 0.0, 1.0);

		float tip_fade = smoothstep(0.0, 0.14, v_uv.y);
		float base_fade = 1.0 - smoothstep(0.72, 1.0, v_uv.y);
		float cap_fade = 1.0 - smoothstep(0.84, 0.96, abs(v_local_normal.y));
		float feather = tip_fade * base_fade * cap_fade;

		col = mix(primary_color, rim_color, clamp(bands * 0.70 + fresnel * 0.56, 0.0, 1.0));
		luma = emission_boost * (0.74 + bands * 0.68 + fresnel * 0.48);
		alpha = opacity * (0.18 + bands * 0.80 + fresnel * 0.44) * feather;
	} else if (vfx_mode == 4) {
		// Mode 4: Spinning Portal Vortex / Shockwave Ring (counter-rotating arms + glowing horizon).
		float disc_mask = smoothstep(0.80, 0.95, abs(v_local_normal.y));

		vec2 disc_p = (v_uv - vec2(0.5)) * 2.0;
		float disc_r = clamp(length(disc_p), 0.0, 1.2);
		float disc_ang = atan(disc_p.y, disc_p.x);
		float arms = max(2.0, floor(pattern_scale * 0.5 + 0.5));
		float arm_a = sin(disc_ang * arms - disc_r * 11.5 + TIME * scroll_speed * 1.95) * 0.5 + 0.5;
		float arm_b = sin(disc_ang * (arms + 1.0) + disc_r * 7.0 - TIME * scroll_speed * 1.35) * 0.5 + 0.5;
		float disc_spiral = clamp(arm_a * 0.68 + arm_b * 0.40, 0.0, 1.0);
		float disc_rings = sin(disc_r * pattern_scale * 2.6 - TIME * scroll_speed * 2.4) * 0.5 + 0.5;
		float disc_rim = smoothstep(0.62, 0.98, disc_r);
		float disc_core_depth = smoothstep(0.0, 0.42, disc_r);
		float disc_edge_clip = 1.0 - smoothstep(0.96, 1.02, disc_r);

		float torus_spiral = sin((v_uv.x * pattern_scale + v_uv.y * 2.0) * TAU - TIME * scroll_speed * 1.6) * 0.5 + 0.5;
		float torus_pulse = sin(v_uv.y * TAU * 2.0 - TIME * scroll_speed * 2.2) * 0.5 + 0.5;

		float spiral = mix(torus_spiral, disc_spiral, disc_mask);
		float pulse = mix(torus_pulse, disc_rings, disc_mask);
		float rim_glow = mix(fresnel, max(disc_rim, fresnel * 0.65), disc_mask);
		float pattern = clamp(pow(spiral, 1.50) * 0.70 + pow(pulse, 1.95) * 0.42, 0.0, 1.0);
		float depth_shade = mix(1.0, mix(0.58, 1.15, disc_core_depth), disc_mask);

		col = mix(primary_color, rim_color, clamp(pattern * 0.44 + rim_glow * 0.44, 0.0, 0.80));
		luma = emission_boost * depth_shade * (0.68 + pattern * 0.42 + rim_glow * 0.38);
		alpha = opacity * (0.44 + pattern * 0.50 + rim_glow * 0.56) * mix(1.0, disc_edge_clip, disc_mask);
	} else {
		// Mode 5: Neon Scanline Grid / Shimmering Mime Glass (AA grid + glowing intersection dots).
		vec2 grid_p = v_uv * pattern_scale;
		vec2 cell = abs(fract(grid_p - 0.5) - 0.5);
		vec2 fw = max(fwidth(grid_p), vec2(0.015));
		vec2 line_aa = 1.0 - smoothstep(vec2(0.018), vec2(0.018) + fw * 1.8, cell);
		float grid_line = max(line_aa.x, line_aa.y);
		float grid_dot = line_aa.x * line_aa.y;

		float fine_scan = pow(sin((v_uv.y * pattern_scale * 4.0 - TIME * scroll_speed * 2.2) * PI) * 0.5 + 0.5, 4.0);
		float sweep_bar = pow(sin(v_uv.y * TAU - TIME * scroll_speed * 0.85) * 0.5 + 0.5, 10.0);
		float edge_d = min(min(v_uv.x, 1.0 - v_uv.x), min(v_uv.y, 1.0 - v_uv.y));
		float border = 1.0 - smoothstep(0.015, 0.068, edge_d);

		float neon = clamp(grid_line * 0.80 + grid_dot * 0.55 + sweep_bar * 0.58 + fine_scan * 0.24 + border * 0.96, 0.0, 1.0);
		col = mix(primary_color, rim_color, clamp(neon * 0.62 + grid_dot * 0.22 + fresnel * 0.36, 0.0, 0.84));
		luma = emission_boost * (0.38 + neon * 0.72 + grid_dot * 0.28 + fresnel * 0.34);
		alpha = opacity * (0.24 + neon * 0.72 + fresnel * 0.42);
	}

	ALBEDO = col * luma;
	ALPHA = clamp(alpha, 0.0, 0.98);
}
