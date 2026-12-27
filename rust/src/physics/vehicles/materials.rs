//! Thin GDExtension bridge turning a pure-Rust `VehicleMeshSet` into a single
//! multi-surface `Gd<ArrayMesh>` backed by 5 shared stylized PBR vehicle materials.

use crate::physics::vehicles::primitives::VehicleMeshSet;
use crate::world::mesh_batch::MeshBuffer;
use godot::builtin::{
    Color, PackedColorArray, PackedFloat32Array, PackedInt32Array, PackedVector2Array,
    PackedVector3Array, VarArray, Variant, Vector2, Vector3,
};
use godot::classes::base_material_3d::{CullMode, Feature, Flags, ShadingMode, Transparency};
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, Material, ResourceLoader, Shader, ShaderMaterial, StandardMaterial3D,
};
use godot::meta::ToGodot;
use godot::obj::{EngineEnum, Gd, NewGd, Singleton};

const VEHICLE_EMISSIVE_SHADER_PATH: &str = "res://shaders/vehicle_emissive.gdshader";

const PAINT_ROUGHNESS: f32 = 0.28;
const PAINT_METALLIC: f32 = 0.06;
const PAINT_SPECULAR: f32 = 0.58;
const PAINT_CLEARCOAT: f32 = 0.35;
const PAINT_CLEARCOAT_ROUGHNESS: f32 = 0.18;

const CHROME_ROUGHNESS: f32 = 0.18;
const CHROME_METALLIC: f32 = 0.88;
const CHROME_SPECULAR: f32 = 0.72;

const MATTE_ROUGHNESS: f32 = 0.86;
const MATTE_METALLIC: f32 = 0.0;
const MATTE_SPECULAR: f32 = 0.24;

const GLASS_ALPHA: f32 = 0.36;
const GLASS_ROUGHNESS: f32 = 0.06;
const GLASS_METALLIC: f32 = 0.12;
const GLASS_SPECULAR: f32 = 0.85;

/// Shared 5-material stylized PBR set reused across every `RoadVehicleKind` mesh.
pub struct VehicleMaterialSet {
    pub paint: Gd<Material>,
    pub chrome: Gd<Material>,
    pub matte: Gd<Material>,
    pub glass: Gd<Material>,
    pub emissive: Gd<Material>,
}

impl VehicleMaterialSet {
    /// Construct the 5 canonical stylized vehicle materials (satin clearcoat paint,
    /// polished chrome, matte rubber/wood/leather, translucent clear glass, and
    /// glossy vertex-colored emissive lights).
    pub fn new() -> Self {
        let mut paint = StandardMaterial3D::new_gd();
        paint.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        paint.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        paint.set_roughness(PAINT_ROUGHNESS);
        paint.set_metallic(PAINT_METALLIC);
        paint.set_specular(PAINT_SPECULAR);
        paint.set_feature(Feature::CLEARCOAT, true);
        paint.set_clearcoat(PAINT_CLEARCOAT);
        paint.set_clearcoat_roughness(PAINT_CLEARCOAT_ROUGHNESS);

        let mut chrome = StandardMaterial3D::new_gd();
        chrome.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        chrome.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        chrome.set_roughness(CHROME_ROUGHNESS);
        chrome.set_metallic(CHROME_METALLIC);
        chrome.set_specular(CHROME_SPECULAR);

        let mut matte = StandardMaterial3D::new_gd();
        matte.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
        matte.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        matte.set_roughness(MATTE_ROUGHNESS);
        matte.set_metallic(MATTE_METALLIC);
        matte.set_specular(MATTE_SPECULAR);

        let mut glass = StandardMaterial3D::new_gd();
        glass.set_albedo(Color::from_rgba(1.0, 1.0, 1.0, GLASS_ALPHA));
        glass.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        glass.set_transparency(Transparency::ALPHA);
        glass.set_cull_mode(CullMode::DISABLED);
        glass.set_roughness(GLASS_ROUGHNESS);
        glass.set_metallic(GLASS_METALLIC);
        glass.set_specular(GLASS_SPECULAR);

        let emissive = build_emissive_material();

        Self {
            paint: paint.upcast(),
            chrome: chrome.upcast(),
            matte: matte.upcast(),
            glass: glass.upcast(),
            emissive,
        }
    }

    /// Return all 5 vehicle materials paired with `(name, material, cast_shadow)` for startup shader prewarm.
    pub fn materials_for_prewarm(&self) -> [(&'static str, &Gd<Material>, bool); 5] {
        [
            ("vehicle_paint", &self.paint, true),
            ("vehicle_chrome", &self.chrome, true),
            ("vehicle_matte", &self.matte, true),
            ("vehicle_emissive", &self.emissive, false),
            ("vehicle_glass", &self.glass, false),
        ]
    }

    /// Convert a pure-Rust `VehicleMeshSet` into a single multi-surface `Gd<ArrayMesh>`
    /// with each non-empty surface bound to its corresponding stylized material.
    pub fn build_array_mesh(&self, set: &VehicleMeshSet) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let channels: [(&MeshBuffer, &Gd<Material>, &str); 5] = [
            (&set.paint, &self.paint, "paint"),
            (&set.chrome, &self.chrome, "chrome"),
            (&set.matte, &self.matte, "matte"),
            (&set.emissive, &self.emissive, "emissive"),
            // Transparent glass emitted last for clean alpha sorting over interiors.
            (&set.glass, &self.glass, "glass"),
        ];

        for (buf, mat, name) in channels {
            if buf.is_empty() {
                continue;
            }
            let surface_idx = mesh.get_surface_count();
            add_buffer_surface(&mut mesh, buf);
            mesh.surface_set_material(surface_idx, mat);
            mesh.surface_set_name(surface_idx, name);
        }
        mesh
    }
}

impl Default for VehicleMaterialSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Convenience helper converting a `VehicleMeshSet` using a freshly constructed `VehicleMaterialSet`.
/// Prefer reusing one `VehicleMaterialSet` across all 12 vehicles when batch-building.
pub fn vehicle_mesh_set_to_array_mesh(
    set: &VehicleMeshSet,
    mats: &VehicleMaterialSet,
) -> Gd<ArrayMesh> {
    mats.build_array_mesh(set)
}

fn build_emissive_material() -> Gd<Material> {
    let mut loader = ResourceLoader::singleton();
    if let Some(res) = loader.load(VEHICLE_EMISSIVE_SHADER_PATH)
        && let Ok(shader) = res.try_cast::<Shader>()
    {
        let mut sm = ShaderMaterial::new_gd();
        sm.set_shader(&shader);
        return sm.upcast();
    }

    godot::global::godot_error!(
        "Missing '{VEHICLE_EMISSIVE_SHADER_PATH}'; falling back to unshaded vertex-color emissive material"
    );
    let mut fallback = StandardMaterial3D::new_gd();
    fallback.set_albedo(Color::from_rgb(1.0, 1.0, 1.0));
    fallback.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
    fallback.set_shading_mode(ShadingMode::UNSHADED);
    fallback.upcast()
}

fn add_buffer_surface(mesh: &mut Gd<ArrayMesh>, buf: &MeshBuffer) {
    let verts: Vec<Vector3> = buf
        .positions
        .iter()
        .map(|p| Vector3::new(p[0], p[1], p[2]))
        .collect();
    let norms: Vec<Vector3> = buf
        .normals
        .iter()
        .map(|n| Vector3::new(n[0], n[1], n[2]))
        .collect();
    let uvs: Vec<Vector2> = buf.uvs.iter().map(|u| Vector2::new(u[0], u[1])).collect();
    let tangents = buf.compute_tangents();

    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(
        ArrayType::VERTEX.ord() as usize,
        &PackedVector3Array::from(verts.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::NORMAL.ord() as usize,
        &PackedVector3Array::from(norms.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::TANGENT.ord() as usize,
        &PackedFloat32Array::from(tangents.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::TEX_UV.ord() as usize,
        &PackedVector2Array::from(uvs.as_slice()).to_variant(),
    );
    if buf.colors.len() == buf.positions.len() {
        // Builders author perceptual sRGB vertex colors; convert RGB to linear for Forward+
        // PBR (`StandardMaterial3D` + `vehicle_emissive.gdshader`) while preserving alpha.
        let cols: Vec<Color> = buf
            .colors
            .iter()
            .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]).srgb_to_linear())
            .collect();
        arrays.set(
            ArrayType::COLOR.ord() as usize,
            &PackedColorArray::from(cols.as_slice()).to_variant(),
        );
    }
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(buf.indices.as_slice()).to_variant(),
    );
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
}
