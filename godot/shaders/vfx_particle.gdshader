shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_disabled, unshaded;

// Stylized luminous MultiMesh particle shader for Frizzy Foe pooled VFX bursts,
// ferret dust/sparks, and Wardrobe 3D Preview Studio particles.
//
// Per-instance inputs:
//   COLOR.rgb         - Particle albedo/tint color (from MultiMesh instance color).
//   COLOR.a           - Particle alpha fade envelope.
//   INSTANCE_CUSTOM.r - HDR glow multiplier (0.8..3.5); smoothly defaults to `default_glow`
//                       (1.2) when unset or when `use_custom_data` is disabled on a MultiMesh.

// Fallback HDR glow multiplier applied whenever `INSTANCE_CUSTOM.r` is zero/unset.
uniform float default_glow : hint_range(0.5, 3.5) = 1.2;
// Soft radial Fresnel edge feathering exponent for volumetric puffs and luminous halos.
uniform float edge_softness : hint_range(0.1, 2.0) = 0.68;
// Warm-white hot-core blend intensity for high-glow sparks, stars, and magic particles.
uniform float hot_core_strength : hint_range(0.0, 0.8) = 0.34;

varying float v_glow;

void vertex() {
	float raw_glow = INSTANCE_CUSTOM.r;
	v_glow = (raw_glow <= 0.001) ? default_glow : clamp(raw_glow, 0.5, 3.8);
}

void fragment() {
	vec3 n_view = normalize(NORMAL);
	vec3 v_view = normalize(VIEW);
	float ndv = clamp(abs(dot(n_view, v_view)), 0.0, 1.0);

	// Soft radial core profile + tighter crisp sparkle pin for luminous stars/sparks.
	float core = pow(ndv, edge_softness);
	float spark_pin = pow(ndv, edge_softness * 2.45);
	float edge_feather = smoothstep(0.02, 0.44, ndv);

	// Stylized warm-sun / cool-sky hemisphere shading for plump dust & smoke puffs.
	float soft_puff_weight = 1.0 - smoothstep(1.12, 1.95, v_glow);
	float hemi_t = clamp(n_view.y * 0.5 + 0.5, 0.0, 1.0);
	vec3 puff_tint = mix(vec3(0.80, 0.85, 0.96), vec3(1.10, 1.05, 0.96), hemi_t);
	vec3 volume_tint = mix(vec3(1.0), puff_tint, soft_puff_weight);

	// Preserve jewel-rich hue saturation on outer halos to prevent AGX pastel whiteout.
	float luma = dot(COLOR.rgb, vec3(0.2126, 0.7152, 0.0722));
	vec3 rich_col = clamp(mix(vec3(luma), COLOR.rgb, 1.16), vec3(0.0), vec3(1.0));
	float hot_weight = smoothstep(1.22, 2.55, v_glow) * hot_core_strength;
	vec3 base_col = mix(rich_col, vec3(1.0, 0.98, 0.92), clamp((core * 0.55 + spark_pin * 0.75) * hot_weight, 0.0, 0.92));
	float rim_halo = mix(0.74, 1.18, core) + spark_pin * smoothstep(1.3, 2.4, v_glow) * 0.24;

	ALBEDO = base_col * volume_tint * (v_glow * rim_halo);
	ALPHA = clamp(COLOR.a * mix(0.18, 1.0, edge_feather), 0.0, 1.0);
}
