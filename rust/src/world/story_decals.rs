//! Shared story clue-sticker and print-atlas decal material/quad helpers.
//!
//! Pure-Rust variant mapping is separated from thin Godot `ShaderMaterial` / `QuadMesh` wrappers.
//! All emitted sticker and decal nodes keep `cast_shadow = OFF` and avoid `StandardMaterial3D::new_gd()`.

use crate::game::story::ClueMarkVariant;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    Image, ImageTexture, MeshInstance3D, Node3D, ProjectSettings, QuadMesh, Resource,
    ResourceLoader, Shader, ShaderMaterial, Texture2D,
};
use godot::global::Error as GodotError;
use godot::prelude::*;

/// Shader path for peeling clue stickers (`mark_variant`, `peel_amount`, `tint`, `mark_tex`).
pub const STORY_STICKER_SHADER_PATH: &str = "res://shaders/story_sticker.gdshader";
/// Shader path for printed decals (`atlas_tex`, `uv_rect`, `frost_tint`, global `g_dome_frost`).
pub const STORY_DECAL_SHADER_PATH: &str = "res://shaders/story_decal.gdshader";
/// Texture path for the chipped gold star / crayon initial / tiny red ribbon sticker sheet.
pub const MARK_GOLD_STAR_TEX_PATH: &str = "res://assets/world/textures/mark_gold_star.png";
/// Texture path for the printed decal atlas.
pub const STORY_PRINT_ATLAS_TEX_PATH: &str = "res://assets/world/textures/story_print_atlas.png";
/// Texture path for the creased childhood photograph albedo texture.
pub const OLD_PHOTO_ALBEDO_TEX_PATH: &str = "res://assets/world/textures/old_photo_albedo.png";
/// Default corner-peel amount matching `story_sticker.gdshader`.
pub const DEFAULT_STICKER_PEEL_AMOUNT: f32 = 0.22;
/// Visibility cull distance for clue stickers and story decal quads (meters).
pub const STORY_DECAL_VIS_RANGE_M: f32 = 85.0;

/// Pure-Rust mapping from [`ClueMarkVariant`] to `story_sticker.gdshader` `mark_variant` uniform.
pub const fn clue_mark_variant_index(variant: ClueMarkVariant) -> i32 {
    variant.shader_variant_index()
}

fn load_resource<T: Inherits<Resource>>(res_path: &str) -> Result<Gd<T>, String> {
    let mut loader = ResourceLoader::singleton();
    let res = loader
        .load(res_path)
        .ok_or_else(|| format!("Missing story asset '{res_path}'"))?;
    res.try_cast::<T>()
        .map_err(|_| format!("Story asset '{res_path}' has unexpected resource type"))
}

fn load_texture_res(res_path: &str) -> Result<Gd<Texture2D>, String> {
    let mut loader = ResourceLoader::singleton();
    if loader.exists(res_path) {
        if let Some(res) = loader.load(res_path) {
            if let Ok(tex) = res.try_cast::<Texture2D>() {
                return Ok(tex);
            }
        }
    }
    let abs = ProjectSettings::singleton().globalize_path(res_path);
    let mut img = Image::load_from_file(&abs)
        .ok_or_else(|| format!("Missing or unreadable story texture '{res_path}'"))?;
    let mip_err = img.generate_mipmaps();
    if mip_err != GodotError::OK {
        return Err(format!(
            "Failed to generate mipmaps for story texture '{res_path}': {mip_err:?}"
        ));
    }
    let tex = ImageTexture::create_from_image(&img)
        .ok_or_else(|| format!("Failed to upload story texture '{res_path}'"))?;
    Ok(tex.upcast::<Texture2D>())
}

/// Create a `ShaderMaterial` configured for `story_sticker.gdshader`.
pub fn make_story_sticker_material(
    mark_variant: i32,
    tint: Color,
) -> Result<Gd<ShaderMaterial>, String> {
    let shader = load_resource::<Shader>(STORY_STICKER_SHADER_PATH)?;
    let tex = load_texture_res(MARK_GOLD_STAR_TEX_PATH)?;
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat.set_shader_parameter("mark_variant", &mark_variant.to_variant());
    mat.set_shader_parameter("peel_amount", &DEFAULT_STICKER_PEEL_AMOUNT.to_variant());
    mat.set_shader_parameter("tint", &tint.to_variant());
    mat.set_shader_parameter("mark_tex", &tex.to_variant());
    Ok(mat)
}

/// Create a `ShaderMaterial` configured for `story_decal.gdshader` with normalized `[u, v, w, h]`
/// and explicit `frost_tint` (`0.0` = unaffected decal, `1.0` = fully frosted by `g_dome_frost`).
pub fn make_story_decal_material_with_frost(
    uv_rect: [f32; 4],
    frost_tint: f32,
) -> Result<Gd<ShaderMaterial>, String> {
    let shader = load_resource::<Shader>(STORY_DECAL_SHADER_PATH)?;
    let tex = load_texture_res(STORY_PRINT_ATLAS_TEX_PATH)?;
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat.set_shader_parameter("atlas_tex", &tex.to_variant());
    mat.set_shader_parameter(
        "uv_rect",
        &Vector4::new(uv_rect[0], uv_rect[1], uv_rect[2], uv_rect[3]).to_variant(),
    );
    mat.set_shader_parameter("frost_tint", &frost_tint.clamp(0.0, 1.0).to_variant());
    Ok(mat)
}

/// Create a `ShaderMaterial` configured for `story_decal.gdshader` with normalized `[u, v, w, h]`.
pub fn make_story_decal_material(uv_rect: [f32; 4]) -> Result<Gd<ShaderMaterial>, String> {
    make_story_decal_material_with_frost(uv_rect, 0.0)
}

/// Create a `ShaderMaterial` displaying [`OLD_PHOTO_ALBEDO_TEX_PATH`] through `story_decal.gdshader`.
/// Callers fall back to `MaterialKey::StoryPrintAtlas` without panicking if this returns `Err`.
pub fn make_story_photo_material() -> Result<Gd<ShaderMaterial>, String> {
    let shader = load_resource::<Shader>(STORY_DECAL_SHADER_PATH)?;
    let tex = load_texture_res(OLD_PHOTO_ALBEDO_TEX_PATH)?;
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat.set_shader_parameter("atlas_tex", &tex.to_variant());
    mat.set_shader_parameter("uv_rect", &Vector4::new(0.0, 0.0, 1.0, 1.0).to_variant());
    mat.set_shader_parameter("frost_tint", &0.0_f32.to_variant());
    Ok(mat)
}

/// Attach a shadowless peeling clue-sticker `QuadMesh` child onto `parent`.
pub fn attach_clue_sticker_node(
    parent: &mut Gd<Node3D>,
    name: &str,
    variant: ClueMarkVariant,
    tint: Color,
    local_pos: Vector3,
    local_rot: Vector3,
    size_m: f32,
) -> Result<Gd<MeshInstance3D>, String> {
    let mat = make_story_sticker_material(clue_mark_variant_index(variant), tint)?;
    let mut quad = QuadMesh::new_gd();
    quad.set_size(Vector2::new(size_m, size_m));
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(&quad);
    mi.set_material_override(&mat);
    mi.set_position(local_pos);
    mi.set_rotation(local_rot);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visibility_range_end(STORY_DECAL_VIS_RANGE_M);
    parent.add_child(&mi);
    Ok(mi)
}

/// Build a standalone shadowless `QuadMesh` decal sampling `uv_rect` from `story_print_atlas.png`.
pub fn build_story_decal_quad(
    name: &str,
    size_m: Vector2,
    uv_rect: [f32; 4],
    frost_tint: f32,
) -> Result<Gd<MeshInstance3D>, String> {
    let mat = make_story_decal_material_with_frost(uv_rect, frost_tint)?;
    let mut quad = QuadMesh::new_gd();
    quad.set_size(size_m);
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(&quad);
    mi.set_material_override(&mat);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visibility_range_end(STORY_DECAL_VIS_RANGE_M);
    Ok(mi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clue_mark_variant_index_maps_all_variants() {
        assert_eq!(clue_mark_variant_index(ClueMarkVariant::ChippedGoldStar), 0);
        assert_eq!(clue_mark_variant_index(ClueMarkVariant::CrayonInitial), 1);
        assert_eq!(clue_mark_variant_index(ClueMarkVariant::TinyRedRibbon), 2);
        for (expected, variant) in ClueMarkVariant::ALL.into_iter().enumerate() {
            assert_eq!(clue_mark_variant_index(variant), expected as i32);
        }
    }
}
