shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back, diffuse_burley, specular_schlick_ggx;

// Stylized Pixar-plush base fur shader for the player ferret.
// Expects linear vertex RGB in COLOR.rgb for organic coat markings (cream belly/face,
// warm sandy-tan flanks, sable dorsal ridge, deep chocolate shoulders/legs/mask/tail)
// and a fur-plushness mask in COLOR.a (0.00..0.15 = smooth inner ear, 0.25..0.38 = sleek
// muzzle/paws, 0.58..0.78 = plush body/limbs/crown, 0.88..1.00 = fluffy ruffs/tail).
// Expects UV.x wrapped around the cross-section and UV.y increasing along natural hair flow.
// Uses a tangent-free screen-space cotangent frame so anisotropic strand normals follow UVs
// even on meshes without vertex TANGENT attributes.
// Shared without next_pass shells for eyelids and brows so shells never obscure eyeballs.

uniform float fur_strand_scale_u : hint_range(16.0, 160.0) = 72.0;
uniform float fur_strand_scale_v : hint_range(3.0, 40.0) = 15.0;
uniform float fur_strand_contrast : hint_range(0.0, 0.30) = 0.15;
uniform float fur_normal_strength : hint_range(0.0, 0.50) = 0.26;
uniform float base_roughness : hint_range(0.4, 1.0) = 0.90;
uniform float rim_fuzz_strength : hint_range(0.0, 0.8) = 0.46;
uniform float rim_fuzz_power : hint_range(1.2, 5.0) = 2.4;
uniform vec3 rim_fuzz_tint : source_color = vec3(1.0, 0.92, 0.76);
uniform float subsurface_warmth : hint_range(0.0, 0.6) = 0.34;
uniform float wetness : hint_range(0.0, 1.0) = 0.0;

varying vec3 v_albedo;
varying float v_fur_mask;
varying vec2 v_fur_uv;

float hash21(vec2 p) {
	p = fract(p * vec2(127.1, 311.7));
	p += dot(p, p + 34.23);
	return fract(p.x * p.y);
}

// Period-wrapped value noise so UV.x = 0.0 / 1.0 seams stay invisible around limbs, torso, and tail.
float value_noise_tiled(vec2 p, vec2 period) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	vec2 i0 = mod(i, period);
	vec2 i1 = mod(i + vec2(1.0), period);
	float a = hash21(vec2(i0.x, i0.y));
	float b = hash21(vec2(i1.x, i0.y));
	float c = hash21(vec2(i0.x, i1.y));
	float d = hash21(vec2(i1.x, i1.y));
	return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

float fur_field_aa(vec2 uv, float fine_weight, float wet_t) {
	float su = max(floor(fur_strand_scale_u + 0.5), 16.0);
	float sv = max(floor(fur_strand_scale_v + 0.5), 4.0);
	vec2 p_clump = vec2(max(floor(su * 0.28 + 0.5), 6.0), max(floor(sv * 0.44 + 0.5), 2.0));
	vec2 p_mid = vec2(su, sv);
	vec2 p_fine = vec2(su * 2.0, sv * 2.0);

	float clump = value_noise_tiled(uv * p_clump + vec2(3.7, 11.4), p_clump);
	float mid = value_noise_tiled(uv * p_mid, p_mid);
	float fine = (fine_weight > 0.005)
		? value_noise_tiled(uv * p_fine + vec2(19.3, 7.1), p_fine)
		: 0.5;

	float mid_blend = mix(0.5, mid, clamp(fine_weight * 1.25, 0.0, 1.0));
	float fine_blend = mix(0.5, fine, fine_weight);
	float dry_field = clump * 0.28 + mid_blend * 0.46 + fine_blend * 0.26;
	// Wetness clumps adjacent strands into broader, higher-contrast locks.
	float wet_field = clump * 0.68 + mid_blend * 0.32;
	return mix(dry_field, wet_field, wet_t * 0.80);
}

// Tangent-free view-space cotangent perturbation (Christian Schuler method) so fur strands
// follow mesh hair-flow UVs without requiring vertex TANGENT attributes.
vec3 perturb_normal_cotangent(vec3 n, vec3 view_pos, vec2 uv, float gx, float gy) {
	vec3 dp1 = dFdx(view_pos);
	vec3 dp2 = dFdy(view_pos);
	vec2 duv1 = dFdx(uv);
	vec2 duv2 = dFdy(uv);
	vec3 dp2perp = cross(dp2, n);
	vec3 dp1perp = cross(n, dp1);
	vec3 t = dp2perp * duv1.x + dp1perp * duv2.x;
	vec3 b = dp2perp * duv1.y + dp1perp * duv2.y;
	float max_sq = max(dot(t, t), dot(b, b));
	if (max_sq <= 1e-10) {
		return n;
	}
	float invmax = inversesqrt(max_sq);
	return normalize(n - (t * (gx * invmax) + b * (gy * invmax)));
}

void vertex() {
	v_albedo = COLOR.rgb;
	v_fur_mask = clamp(COLOR.a, 0.0, 1.0);
	v_fur_uv = UV;
}

void fragment() {
	float mask = v_fur_mask;
	float wet_t = clamp(wetness, 0.0, 1.0);
	// Gate smooth inner-ear skin on BOTH low alpha and pink inner-ear linear chroma so
	// cream muzzle lips, dark mouth interiors, and eye sockets never get tinted rosy pink.
	float low_alpha = 1.0 - smoothstep(0.14, 0.28, mask);
	float pink_chroma = smoothstep(0.18, 0.30, v_albedo.r - v_albedo.g)
		* smoothstep(0.08, 0.01, v_albedo.g - v_albedo.b);
	float ear_skin = low_alpha * pink_chroma;
	float fur_active = clamp(max(mask, 0.30) * (1.0 - ear_skin), 0.0, 1.0);

	vec2 scaled_uv = v_fur_uv * vec2(fur_strand_scale_u, fur_strand_scale_v);
	float cell_fw = length(fwidth(scaled_uv));
	// Smoothly attenuate high-frequency octaves at distance to prevent shimmering.
	float detail_aa = 1.0 - smoothstep(0.55, 1.75, cell_fw);

	float du = clamp(0.36 / max(fur_strand_scale_u, 1.0), 0.002, 0.01);
	float dv = clamp(0.28 / max(fur_strand_scale_v, 1.0), 0.005, 0.025);
	float f0 = fur_field_aa(v_fur_uv, detail_aa, wet_t);
	float fx = fur_field_aa(v_fur_uv + vec2(du, 0.0), detail_aa, wet_t);
	float fy = fur_field_aa(v_fur_uv + vec2(0.0, dv), detail_aa, wet_t);
	float strands = f0 * 2.0 - 1.0;

	// Anisotropic relief weighted strongly across UV.x so hair flows sleekly along UV.y.
	float clump_boost = 1.0 + wet_t * 0.42;
	float strand_amp = fur_normal_strength * fur_active * clump_boost * (0.35 + 0.65 * detail_aa);
	float gx = (fx - f0) * strand_amp * 2.35;
	float gy = (fy - f0) * strand_amp * 0.85;
	vec3 n_base = normalize(NORMAL);
	vec3 n_pert = perturb_normal_cotangent(n_base, VERTEX, v_fur_uv, gx, gy);
	NORMAL = n_pert;

	float ndotv = clamp(dot(n_pert, normalize(VIEW)), 0.0, 1.0);
	float fresnel = pow(1.0 - ndotv, rim_fuzz_power);

	// Soft matte-velvet tuft modulation with warm sunlit tip sheen (never chalky white wash).
	float tuft_ao = mix(0.92, 1.06, f0);
	float contrast_amp = fur_strand_contrast * fur_active * clump_boost * (0.42 + 0.58 * detail_aa);
	vec3 fur_col = v_albedo * (tuft_ao + strands * contrast_amp);
	float tip_sheen = smoothstep(0.50, 0.94, f0) * fur_active * detail_aa;
	vec3 warm_velvet = rim_fuzz_tint * max(dot(v_albedo, vec3(0.299, 0.587, 0.114)), 0.16);
	fur_col = mix(fur_col, warm_velvet, tip_sheen * 0.10 + fresnel * fur_active * 0.14 * (1.0 - wet_t * 0.55));

	// Keep smooth inner ear skin softly rosy-peach without grainy strand contrast.
	vec3 inner_ear_col = mix(v_albedo, v_albedo * vec3(1.10, 0.88, 0.84), ear_skin * 0.50);
	vec3 col = mix(fur_col, inner_ear_col, ear_skin);

	// Physical wet-fur response: trapped water deepens and saturates coat fibers.
	float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
	vec3 wet_sat = mix(vec3(luma), col, 1.0 + wet_t * 0.28);
	vec3 wet_col = wet_sat * mix(vec3(0.84, 0.80, 0.78), vec3(0.58, 0.55, 0.52), fur_active);
	col = mix(col, wet_col, wet_t);

	ALBEDO = clamp(col, vec3(0.0), vec3(1.0));
	// High matte roughness & low specular outdoors so cold blue sky reflections never glaze the coat.
	float dry_rough = clamp(mix(base_roughness - strands * 0.06 * fur_active, 0.74, ear_skin * 0.45), 0.70, 0.97);
	float wet_rough = clamp(mix(0.56 - strands * 0.07 * fur_active, 0.44, ear_skin * 0.40), 0.40, 0.68);
	ROUGHNESS = mix(dry_rough, wet_rough, wet_t);
	METALLIC = 0.0;
	float dry_spec = mix(0.11 + 0.04 * tip_sheen, 0.18, ear_skin);
	float wet_spec = mix(0.28 + 0.06 * tip_sheen, 0.30, ear_skin);
	SPECULAR = mix(dry_spec, wet_spec, wet_t);
	// Light-aware warm velvet rim catches golden sunlit edges without unlit halo artifacts.
	float rim_env = mix(1.0, 0.55, wet_t);
	RIM = clamp(rim_fuzz_strength * rim_env * (0.18 + 0.82 * fur_active) * (0.68 + 0.32 * fresnel), 0.0, 0.65);
	RIM_TINT = mix(0.76, 0.48, ear_skin);
	// Warm golden-cream backlit scatter on plush coat; translucent rosy-peach glow on thin inner ears.
	vec3 sss_tint = mix(vec3(1.12, 0.86, 0.62), vec3(1.24, 0.68, 0.56), ear_skin);
	float sss_gain = mix(0.92, 1.42, ear_skin);
	BACKLIGHT = col * sss_tint * (subsurface_warmth * sss_gain);
}
