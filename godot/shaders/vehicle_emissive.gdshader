shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, diffuse_burley, specular_schlick_ggx;

// Stylized glossy lens emissive shader for vehicle headlights, amber signals,
// taillights, roof beacons, red/blue siren domes, and illuminated roof signs.
// Reads COLOR.rgb for both albedo and emission tint; COLOR.a modulates emission strength.

uniform float emission_strength : hint_range(0.0, 4.0) = 1.45;
uniform float surface_roughness : hint_range(0.0, 1.0) = 0.12;
uniform float surface_metallic : hint_range(0.0, 1.0) = 0.06;
uniform float surface_specular : hint_range(0.0, 1.0) = 0.88;

void fragment() {
	vec3 col = COLOR.rgb;
	float drive = clamp(COLOR.a, 0.0, 2.0);
	float ndv = clamp(abs(dot(normalize(NORMAL), normalize(VIEW))), 0.0, 1.0);
	float fresnel = pow(1.0 - ndv, 2.4);

	// Curved automotive lens profile: hot recessed filament/LED core + saturated bevel rim.
	float lens_core = pow(ndv, 1.55);
	float lens_depth = mix(0.68, 1.38, lens_core);

	// Distance-safe micro-fluted glass optic shimmer (fades smoothly before moire aliasing).
	vec2 flute_uv = UV * vec2(18.0, 46.0);
	float flute_aa = 1.0 - smoothstep(0.65, 1.85, length(fwidth(flute_uv)));
	float flute = 1.0 + (sin(flute_uv.y) * 0.06 + cos(flute_uv.x) * 0.03) * flute_aa;

	// Warm-white center hotspot on bright lights while keeping ruby/amber/blue rims richly saturated.
	float hot_bias = lens_core * smoothstep(0.45, 1.25, drive) * 0.28;
	vec3 luma_core = mix(col, mix(col, vec3(1.0, 0.98, 0.92), 0.72), hot_bias);
	vec3 housing_rim = col * mix(1.0, 0.72, fresnel);

	ALBEDO = mix(housing_rim, luma_core, 0.65);
	ROUGHNESS = clamp(mix(surface_roughness, 0.06, fresnel * 0.6), 0.04, 0.6);
	METALLIC = surface_metallic;
	SPECULAR = surface_specular;
	CLEARCOAT = 0.90;
	CLEARCOAT_ROUGHNESS = 0.07;
	RIM = 0.24;
	RIM_TINT = 0.35;
	EMISSION = luma_core * (emission_strength * drive * lens_depth * flute);
}
