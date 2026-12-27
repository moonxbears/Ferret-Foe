shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_disabled, diffuse_burley, specular_schlick_ggx;

// Reusable clue-sticker shader shared across all 4 Story Shinies, the Beat 4 desk sticker roll,
// and the Beat 8 Founder forehead sticker. Samples one square quadrant from a 2x2 mark atlas
// (`mark_gold_star.png`), curls the top-right corner cleanly with `peel_amount`, and shades the
// curled underside as warm matte backing paper.

// Clue mark variant matching `ClueMarkVariant::shader_variant_index`:
// 0 = ChippedGoldStar, 1 = CrayonInitial, 2 = TinyRedRibbon.
uniform int mark_variant : hint_range(0, 2) = 0;
// Top-right corner lift/curl intensity (0.0 = flat, 0.22 = signature peeling corner, 1.0 = high peel).
uniform float peel_amount : hint_range(0.0, 1.0) = 0.22;
// Multiplicative color tint applied to both face and curled backing.
uniform vec4 tint : source_color = vec4(1.0);
// 2x2 RGBA8 atlas texture containing the three clue mark motifs.
uniform sampler2D mark_tex : source_color, filter_linear_mipmap, repeat_disable;
// Cutout scissor threshold for crisp silhouette edges with Early-Z opaque depth.
uniform float alpha_cut : hint_range(0.05, 0.95) = 0.45;
// Subtle metallic foil sheen strength used by the gold star variant (0).
uniform float sheen_strength : hint_range(0.0, 1.0) = 0.42;

// Tiny inset prevents bilinear/mipmap bleed across neighboring 2x2 atlas quadrants.
const float CELL_UV_INSET = 0.015;
// Maximum local-space lift at the very tip of the peeling corner.
const float MAX_PEEL_LIFT = 0.14;
// Slight normal offset avoids z-fighting against host prop meshes.
const float SURFACE_BIAS = 0.0025;

vec2 mark_cell_offset(int variant) {
	if (variant == 1) {
		return vec2(0.5, 0.0);
	}
	if (variant == 2) {
		return vec2(0.0, 0.5);
	}
	return vec2(0.0, 0.0);
}

void vertex() {
	float peel = clamp(peel_amount, 0.0, 1.0);
	// Top-right corner proximity in Godot's top-left UV convention (u -> 1, v -> 0).
	float corner = clamp(UV.x * 0.85 + (1.0 - UV.y) * 0.85 - 0.82, 0.0, 1.0);
	float curl = corner * corner * peel;
	vec2 pull = (vec2(0.5) - UV) * (curl * 0.16);
	VERTEX.xy += pull;
	VERTEX += NORMAL * (curl * MAX_PEEL_LIFT + SURFACE_BIAS);
}

void fragment() {
	vec2 cell_origin = mark_cell_offset(mark_variant);
	vec2 inner_uv = mix(vec2(CELL_UV_INSET), vec2(0.5 - CELL_UV_INSET), UV);
	vec4 tex = texture(mark_tex, cell_origin + inner_uv);

	ALPHA = tex.a * tint.a;
	ALPHA_SCISSOR_THRESHOLD = alpha_cut;

	if (FRONT_FACING) {
		ALBEDO = tex.rgb * tint.rgb;
		bool is_gold_foil = (mark_variant == 0);
		METALLIC = is_gold_foil ? sheen_strength : 0.0;
		ROUGHNESS = is_gold_foil ? 0.34 : (mark_variant == 2 ? 0.72 : 0.86);
		SPECULAR = is_gold_foil ? 0.62 : 0.24;
		if (is_gold_foil) {
			float ndv = clamp(dot(normalize(NORMAL), normalize(VIEW)), 0.0, 1.0);
			float fresnel = pow(1.0 - ndv, 3.0);
			float glint = 0.5 + 0.5 * sin(TIME * 2.2);
			float foil_emit = min(0.06 + (0.03 + 0.05 * glint) * fresnel, 0.14);
			EMISSION = tex.rgb * tint.rgb * foil_emit;
		} else {
			EMISSION = vec3(0.0);
		}
	} else {
		// Curled paper underside reads as matte cream adhesive backing.
		ALBEDO = vec3(0.92, 0.87, 0.76) * tint.rgb;
		METALLIC = 0.0;
		ROUGHNESS = 0.90;
		SPECULAR = 0.12;
		EMISSION = vec3(0.0);
	}
}
