//! Cross-platform graphics quality profiles (pure Rust) and thin Godot viewport/sun/light/grass/
//! terrain-shader/streamer/camera applicator tuning desktop (`High` full quality), iPad 10th gen
//! and modern mobile (`Medium`), and constrained mobile (`Low`) budgets.

use crate::game::settings::ResolvedGraphicsQuality;
use crate::player::OrbitCamera;
use crate::world::WorldStreamer;
use crate::world::grass_field::GrassField;
use godot::builtin::StringName;
use godot::classes::directional_light_3d::ShadowMode;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::reflection_probe::UpdateMode as ProbeUpdateMode;
use godot::classes::viewport::Msaa;
use godot::classes::{
    DirectionalLight3D, DisplayServer, MeshInstance3D, Node, Node3D, OmniLight3D,
    ReflectionProbe, RenderingServer, ResourceLoader, Shader, ShaderMaterial,
};
use godot::global::godot_warn;
use godot::meta::ToGodot;
use godot::obj::{Gd, Singleton};

const SHADER_QUALITY_GLOBAL: &str = "g_shader_quality";
const SUN_LIGHT_NODE_NAME: &str = "SunLight";
const TERRAIN_SHADER_DESKTOP_PATH: &str = "res://shaders/terrain.gdshader";
const TERRAIN_SHADER_MOBILE_PATH: &str = "res://shaders/terrain_mobile.gdshader";
const TERRAIN_MAT_FALLBACK_PATH: &str = "res://assets/world/materials/terrain.res";

/// Returns `true` when running with a live rendering display server (Forward+, Mobile/Vulkan/Metal,
/// or Compatibility/GLES3) and `false` only under `--headless`.
pub fn has_live_gpu_display() -> bool {
    !DisplayServer::singleton()
        .get_name()
        .to_string()
        .eq_ignore_ascii_case("headless")
}

/// Pure-Rust per-tier rendering and density tuning profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphicsQualityProfile {
    pub tier: ResolvedGraphicsQuality,
    /// Value pushed to global shader uniform `g_shader_quality` (`1.0`=High, `0.5`=Med, `0.0`=Low).
    pub shader_quality: f32,
    /// Swap the shared terrain `ShaderMaterial` to `terrain_mobile.gdshader` on mobile tiers.
    pub use_mobile_terrain_shader: bool,
    /// `Viewport.scaling_3d_scale` (`1.0` native on desktop, lower on high-DPI mobile tablets/phones).
    pub render_scale: f32,
    /// Enable 2x MSAA (`false` on mobile TBDR GPUs to avoid resolve bandwidth spikes).
    pub msaa_2x: bool,
    /// `DirectionalLight3D.shadow_max_distance` in meters.
    pub sun_max_distance_m: f32,
    /// Cascade split count (`2` or `4`).
    pub sun_splits: u8,
    /// Blend cascaded shadow splits smoothly.
    pub sun_blend_splits: bool,
    /// `DirectionalLight3D.shadow_bias` tuned for cascade count.
    pub sun_shadow_bias: f32,
    /// `DirectionalLight3D.shadow_normal_bias` tuned for cascade count.
    pub sun_shadow_normal_bias: f32,
    /// Allow `IslandTerrain/Tile_*/TerrainMesh` to cast directional shadows (`false` on mobile to
    /// eliminate 2-split self-shadow acne striping and save a full terrain shadow pass).
    pub terrain_casts_shadows: bool,
    /// Per-ring grass visible-instance ratios `[near, mid, far]`.
    pub grass_ring_ratios: [f32; 3],
    /// Number of plush fur shells chained via `Material.next_pass` (`1..=5`).
    pub fur_shell_count: usize,
    /// `Viewport.mesh_lod_threshold` (`1.0` full detail on desktop, higher = earlier LOD on mobile).
    pub mesh_lod_threshold: f32,
    /// Dressing tile visual cull distance in meters.
    pub dressing_visual_cull_dist_m: f32,
    /// Terrain/dressing/batch shadow cull distance in meters.
    pub tile_shadow_cull_dist_m: f32,
    /// `Camera3D.far` clip distance in meters.
    pub camera_far_m: f32,
    /// Enable distance fade on `OmniLight3D`s and max-distance culling on `ReflectionProbe`s.
    pub cull_distant_probes_lights: bool,
    /// `OmniLight3D.distance_fade_begin` in meters when culling is enabled.
    pub omni_light_fade_begin_m: f32,
    /// `OmniLight3D.distance_fade_length` in meters when culling is enabled.
    pub omni_light_fade_length_m: f32,
    /// `ReflectionProbe.max_distance` in meters when culling is enabled.
    pub probe_max_distance_m: f32,
}

impl GraphicsQualityProfile {
    /// Returns the canonical tuning profile for `tier`.
    pub const fn for_tier(tier: ResolvedGraphicsQuality) -> Self {
        match tier {
            // Desktop `Auto` default: 100% full desktop quality.
            ResolvedGraphicsQuality::High => Self {
                tier,
                shader_quality: 1.0,
                use_mobile_terrain_shader: false,
                render_scale: 1.0,
                msaa_2x: true,
                sun_max_distance_m: 150.0,
                sun_splits: 4,
                sun_blend_splits: true,
                sun_shadow_bias: 0.04,
                sun_shadow_normal_bias: 1.2,
                terrain_casts_shadows: true,
                grass_ring_ratios: [1.0, 1.0, 1.0],
                fur_shell_count: 5,
                mesh_lod_threshold: 1.0,
                dressing_visual_cull_dist_m: 950.0,
                tile_shadow_cull_dist_m: 162.0,
                camera_far_m: 3800.0,
                cull_distant_probes_lights: false,
                omni_light_fade_begin_m: 60.0,
                omni_light_fade_length_m: 20.0,
                probe_max_distance_m: 120.0,
            },
            // Mobile `Auto` default (Android & iOS only).
            ResolvedGraphicsQuality::Medium => Self {
                tier,
                shader_quality: 0.5,
                use_mobile_terrain_shader: true,
                render_scale: 0.72,
                msaa_2x: false,
                sun_max_distance_m: 85.0,
                sun_splits: 2,
                sun_blend_splits: false,
                sun_shadow_bias: 0.08,
                sun_shadow_normal_bias: 2.0,
                terrain_casts_shadows: false,
                grass_ring_ratios: [0.45, 0.30, 0.0],
                fur_shell_count: 2,
                mesh_lod_threshold: 2.5,
                dressing_visual_cull_dist_m: 550.0,
                tile_shadow_cull_dist_m: 96.0,
                camera_far_m: 1800.0,
                cull_distant_probes_lights: true,
                omni_light_fade_begin_m: 24.0,
                omni_light_fade_length_m: 12.0,
                probe_max_distance_m: 55.0,
            },
            ResolvedGraphicsQuality::Low => Self {
                tier,
                shader_quality: 0.0,
                use_mobile_terrain_shader: true,
                render_scale: 0.60,
                msaa_2x: false,
                sun_max_distance_m: 55.0,
                sun_splits: 2,
                sun_blend_splits: false,
                sun_shadow_bias: 0.10,
                sun_shadow_normal_bias: 2.4,
                terrain_casts_shadows: false,
                grass_ring_ratios: [0.25, 0.0, 0.0],
                fur_shell_count: 1,
                mesh_lod_threshold: 4.0,
                dressing_visual_cull_dist_m: 380.0,
                tile_shadow_cull_dist_m: 66.0,
                camera_far_m: 1200.0,
                cull_distant_probes_lights: true,
                omni_light_fade_begin_m: 16.0,
                omni_light_fade_length_m: 8.0,
                probe_max_distance_m: 35.0,
            },
        }
    }
}

/// Applies `profile` to global shaders, the shared terrain `ShaderMaterial`, grass density,
/// streamer cull radii, terrain shadow casting, camera far clip, and (when a live GPU display
/// server is active, including Forward+, Mobile, and Compatibility/GLES3) viewport MSAA/scale/LOD
/// threshold, sun shadow cascades & biases, and distant lights/reflection probes.
///
/// Note: Call only on boot or when the user changes quality settings — never every frame.
pub fn apply_graphics_quality_profile(
    root: &Gd<Node3D>,
    grass: &mut GrassField,
    streamer: &mut WorldStreamer,
    camera: &mut OrbitCamera,
    profile: GraphicsQualityProfile,
    apply_scene_culling: bool,
) {
    let mut rs = RenderingServer::singleton();
    let global_key = StringName::from(SHADER_QUALITY_GLOBAL);
    rs.global_shader_parameter_set(&global_key, &profile.shader_quality.to_variant());

    let root_node: Gd<Node> = root.clone().upcast();
    swap_terrain_shader(&root_node, profile.use_mobile_terrain_shader);

    grass.apply_quality_ratios(profile.grass_ring_ratios);
    streamer.set_terrain_shadow_casting(profile.terrain_casts_shadows);
    streamer.set_cull_distances(
        profile.tile_shadow_cull_dist_m,
        profile.dressing_visual_cull_dist_m,
    );
    camera.set_far_clip_m(profile.camera_far_m);

    if !has_live_gpu_display() {
        return;
    }

    if let Some(mut vp) = root.get_viewport() {
        vp.set_msaa_3d(if profile.msaa_2x {
            Msaa::MSAA_2X
        } else {
            Msaa::DISABLED
        });
        vp.set_scaling_3d_scale(profile.render_scale);
        vp.set_mesh_lod_threshold(profile.mesh_lod_threshold);
    }

    if let Some(mut sun) = find_sun_light(&root_node) {
        sun.set_shadow_mode(if profile.sun_splits >= 4 {
            ShadowMode::PARALLEL_4_SPLITS
        } else {
            ShadowMode::PARALLEL_2_SPLITS
        });
        sun.set_param(LightParam::SHADOW_MAX_DISTANCE, profile.sun_max_distance_m);
        sun.set_param(LightParam::SHADOW_BIAS, profile.sun_shadow_bias);
        sun.set_param(LightParam::SHADOW_NORMAL_BIAS, profile.sun_shadow_normal_bias);
        sun.set_blend_splits(profile.sun_blend_splits);
    }

    if apply_scene_culling && profile.cull_distant_probes_lights {
        if let Some(landmarks) = root_node.get_node_or_null("IslandWorld/Landmarks") {
            apply_mobile_light_and_probe_budgets(&landmarks, profile);
        }
    }
}

fn find_shared_terrain_material(root: &Gd<Node>) -> Option<Gd<ShaderMaterial>> {
    if let Some(terrain_root) = root.get_node_or_null("IslandWorld/IslandTerrain") {
        let count = terrain_root.get_child_count();
        for i in 0..count {
            let Some(child) = terrain_root.get_child(i) else {
                continue;
            };
            if !child.get_name().to_string().starts_with("Tile_") {
                continue;
            }
            if let Some(mesh) = child
                .get_node_or_null("TerrainMesh")
                .and_then(|n| n.try_cast::<MeshInstance3D>().ok())
                && let Some(mat) = mesh
                    .get_material_override()
                    .and_then(|m| m.try_cast::<ShaderMaterial>().ok())
            {
                return Some(mat);
            }
        }
    }
    let mut loader = ResourceLoader::singleton();
    if !loader.exists(TERRAIN_MAT_FALLBACK_PATH) {
        return None;
    }
    loader
        .load(TERRAIN_MAT_FALLBACK_PATH)
        .and_then(|res| res.try_cast::<ShaderMaterial>().ok())
}

fn swap_terrain_shader(root: &Gd<Node>, use_mobile: bool) {
    let target_path = if use_mobile {
        TERRAIN_SHADER_MOBILE_PATH
    } else {
        TERRAIN_SHADER_DESKTOP_PATH
    };
    let Some(mut mat) = find_shared_terrain_material(root) else {
        godot_warn!("graphics_quality: shared terrain ShaderMaterial not found; skipping shader swap");
        return;
    };
    if let Some(current) = mat.get_shader()
        && current.get_path().to_string() == target_path
    {
        return;
    }
    let mut loader = ResourceLoader::singleton();
    if !loader.exists(target_path) {
        godot_warn!("graphics_quality: terrain shader '{target_path}' missing; keeping current shader");
        return;
    }
    let Some(shader) = loader
        .load(target_path)
        .and_then(|res| res.try_cast::<Shader>().ok())
    else {
        godot_warn!("graphics_quality: failed to load Shader resource '{target_path}'");
        return;
    };
    mat.set_shader(&shader);
}

fn find_sun_light(root: &Gd<Node>) -> Option<Gd<DirectionalLight3D>> {
    if let Some(node) = root.get_node_or_null("IslandWorld/SunLight")
        && let Ok(sun) = node.try_cast::<DirectionalLight3D>()
    {
        return Some(sun);
    }
    if let Some(node) = root.get_node_or_null(SUN_LIGHT_NODE_NAME)
        && let Ok(sun) = node.try_cast::<DirectionalLight3D>()
    {
        return Some(sun);
    }
    None
}

fn apply_mobile_light_and_probe_budgets(node: &Gd<Node>, profile: GraphicsQualityProfile) {
    let mut stack: Vec<Gd<Node>> = vec![node.clone()];
    while let Some(cur) = stack.pop() {
        if let Ok(mut omni) = cur.clone().try_cast::<OmniLight3D>() {
            omni.set_enable_distance_fade(true);
            omni.set_distance_fade_begin(profile.omni_light_fade_begin_m);
            omni.set_distance_fade_length(profile.omni_light_fade_length_m);
        } else if let Ok(mut probe) = cur.clone().try_cast::<ReflectionProbe>() {
            probe.set_max_distance(profile.probe_max_distance_m);
            if probe.get_update_mode() == ProbeUpdateMode::ALWAYS {
                probe.set_update_mode(ProbeUpdateMode::ONCE);
            }
        }
        let child_count = cur.get_child_count();
        for i in 0..child_count {
            if let Some(child) = cur.get_child(i) {
                stack.push(child);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_quality_profiles_scale_monotonically() {
        let high = GraphicsQualityProfile::for_tier(ResolvedGraphicsQuality::High);
        let med = GraphicsQualityProfile::for_tier(ResolvedGraphicsQuality::Medium);
        let low = GraphicsQualityProfile::for_tier(ResolvedGraphicsQuality::Low);

        // Desktop High stays at 100% full quality.
        assert_eq!(high.render_scale, 1.0);
        assert!(!high.use_mobile_terrain_shader);
        assert_eq!(high.camera_far_m, 3800.0);
        assert_eq!(high.mesh_lod_threshold, 1.0);
        assert_eq!(high.dressing_visual_cull_dist_m, 950.0);
        assert_eq!(high.tile_shadow_cull_dist_m, 162.0);
        assert_eq!(high.grass_ring_ratios, [1.0, 1.0, 1.0]);
        assert!(!high.cull_distant_probes_lights);
        assert!(high.msaa_2x);
        assert_eq!(high.sun_shadow_bias, 0.04);
        assert_eq!(high.sun_shadow_normal_bias, 1.2);
        assert!(high.terrain_casts_shadows);

        // Mobile tiers downscale monotonically.
        assert!(med.use_mobile_terrain_shader && low.use_mobile_terrain_shader);
        assert!(!med.terrain_casts_shadows && !low.terrain_casts_shadows);
        assert!(high.sun_shadow_bias < med.sun_shadow_bias);
        assert!(med.sun_shadow_bias < low.sun_shadow_bias);
        assert!(high.sun_shadow_normal_bias < med.sun_shadow_normal_bias);
        assert!(med.sun_shadow_normal_bias < low.sun_shadow_normal_bias);

        // Mobile tiers downscale monotonically.
        assert!(med.use_mobile_terrain_shader && low.use_mobile_terrain_shader);
        assert!(high.shader_quality > med.shader_quality);
        assert!(med.shader_quality > low.shader_quality);
        assert!(high.render_scale > med.render_scale);
        assert!(med.render_scale > low.render_scale);
        assert!(high.sun_max_distance_m > med.sun_max_distance_m);
        assert!(med.sun_max_distance_m > low.sun_max_distance_m);
        assert!(high.fur_shell_count > med.fur_shell_count);
        assert!(med.fur_shell_count > low.fur_shell_count);
        assert!(high.mesh_lod_threshold < med.mesh_lod_threshold);
        assert!(med.mesh_lod_threshold < low.mesh_lod_threshold);
        assert!(high.dressing_visual_cull_dist_m > med.dressing_visual_cull_dist_m);
        assert!(med.dressing_visual_cull_dist_m > low.dressing_visual_cull_dist_m);
        assert!(high.tile_shadow_cull_dist_m > med.tile_shadow_cull_dist_m);
        assert!(med.tile_shadow_cull_dist_m > low.tile_shadow_cull_dist_m);
        assert!(high.camera_far_m > med.camera_far_m);
        assert!(med.camera_far_m > low.camera_far_m);
        assert!(!med.msaa_2x && !low.msaa_2x);
        assert_eq!(med.grass_ring_ratios[2], 0.0);
        assert_eq!(low.grass_ring_ratios[1], 0.0);
        assert_eq!(low.grass_ring_ratios[2], 0.0);
        assert!(med.cull_distant_probes_lights && low.cull_distant_probes_lights);
    }
}
