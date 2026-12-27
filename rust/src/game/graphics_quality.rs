//! Cross-platform graphics quality profiles (pure Rust) and thin Godot viewport/sun/light/grass
//! applicator tuning desktop, iPad 10th gen (`Medium`), and constrained mobile (`Low`) budgets.

use crate::game::settings::ResolvedGraphicsQuality;
use crate::world::grass_field::GrassField;
use godot::builtin::StringName;
use godot::classes::directional_light_3d::ShadowMode;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::reflection_probe::UpdateMode as ProbeUpdateMode;
use godot::classes::viewport::Msaa;
use godot::classes::{DirectionalLight3D, Node, Node3D, OmniLight3D, ReflectionProbe, RenderingServer};
use godot::meta::ToGodot;
use godot::obj::{Gd, Singleton};

const SHADER_QUALITY_GLOBAL: &str = "g_shader_quality";
const SUN_LIGHT_NODE_NAME: &str = "SunLight";

/// Pure-Rust per-tier rendering and density tuning profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphicsQualityProfile {
    pub tier: ResolvedGraphicsQuality,
    /// Value pushed to global shader uniform `g_shader_quality` (`1.0`=High, `0.5`=Med, `0.0`=Low).
    pub shader_quality: f32,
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
    /// Per-ring grass visible-instance ratios `[near, mid, far]`.
    pub grass_ring_ratios: [f32; 3],
    /// Number of plush fur shells chained via `Material.next_pass` (`1..=5`).
    pub fur_shell_count: usize,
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
            ResolvedGraphicsQuality::High => Self {
                tier,
                shader_quality: 1.0,
                render_scale: 1.0,
                msaa_2x: true,
                sun_max_distance_m: 150.0,
                sun_splits: 4,
                sun_blend_splits: true,
                grass_ring_ratios: [1.0, 1.0, 1.0],
                fur_shell_count: 5,
                cull_distant_probes_lights: false,
                omni_light_fade_begin_m: 60.0,
                omni_light_fade_length_m: 20.0,
                probe_max_distance_m: 120.0,
            },
            // Tuned for iPad 10th gen (A14 Bionic, 4 GB RAM, 2360x1640) & modern Android devices.
            ResolvedGraphicsQuality::Medium => Self {
                tier,
                shader_quality: 0.5,
                render_scale: 0.82,
                msaa_2x: false,
                sun_max_distance_m: 105.0,
                sun_splits: 2,
                sun_blend_splits: false,
                grass_ring_ratios: [0.65, 0.55, 0.30],
                fur_shell_count: 2,
                cull_distant_probes_lights: true,
                omni_light_fade_begin_m: 28.0,
                omni_light_fade_length_m: 14.0,
                probe_max_distance_m: 65.0,
            },
            ResolvedGraphicsQuality::Low => Self {
                tier,
                shader_quality: 0.0,
                render_scale: 0.70,
                msaa_2x: false,
                sun_max_distance_m: 70.0,
                sun_splits: 2,
                sun_blend_splits: false,
                grass_ring_ratios: [0.40, 0.30, 0.0],
                fur_shell_count: 1,
                cull_distant_probes_lights: true,
                omni_light_fade_begin_m: 18.0,
                omni_light_fade_length_m: 10.0,
                probe_max_distance_m: 40.0,
            },
        }
    }
}

/// Applies `profile` to global shaders, grass density, and (when a live GPU `RenderingDevice`
/// is active) viewport MSAA/scale, sun shadow cascades, and distant lights/reflection probes.
///
/// Note: Call only on boot or when the user changes quality settings — never every frame.
pub fn apply_graphics_quality_profile(
    root: &Gd<Node3D>,
    grass: &mut GrassField,
    profile: GraphicsQualityProfile,
    apply_scene_culling: bool,
) {
    let mut rs = RenderingServer::singleton();
    let global_key = StringName::from(SHADER_QUALITY_GLOBAL);
    rs.global_shader_parameter_set(&global_key, &profile.shader_quality.to_variant());
    grass.apply_quality_ratios(profile.grass_ring_ratios);

    if rs.get_rendering_device().is_none() {
        return;
    }

    if let Some(mut vp) = root.get_viewport() {
        vp.set_msaa_3d(if profile.msaa_2x {
            Msaa::MSAA_2X
        } else {
            Msaa::DISABLED
        });
        vp.set_scaling_3d_scale(profile.render_scale);
    }

    let root_node: Gd<Node> = root.clone().upcast();
    if let Some(mut sun) = find_sun_light(&root_node) {
        sun.set_shadow_mode(if profile.sun_splits >= 4 {
            ShadowMode::PARALLEL_4_SPLITS
        } else {
            ShadowMode::PARALLEL_2_SPLITS
        });
        sun.set_param(LightParam::SHADOW_MAX_DISTANCE, profile.sun_max_distance_m);
        sun.set_blend_splits(profile.sun_blend_splits);
    }

    if apply_scene_culling && profile.cull_distant_probes_lights {
        apply_mobile_light_and_probe_budgets(&root_node, profile);
    }
}

fn find_sun_light(node: &Gd<Node>) -> Option<Gd<DirectionalLight3D>> {
    if node.get_name() == StringName::from(SUN_LIGHT_NODE_NAME)
        && let Ok(sun) = node.clone().try_cast::<DirectionalLight3D>()
    {
        return Some(sun);
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            // Restrict recursive search to shallow world subtrees first.
            if let Some(sun) = find_sun_light(&child) {
                return Some(sun);
            }
        }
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

        assert!(high.shader_quality > med.shader_quality);
        assert!(med.shader_quality > low.shader_quality);
        assert!(high.render_scale > med.render_scale);
        assert!(med.render_scale > low.render_scale);
        assert!(high.sun_max_distance_m > med.sun_max_distance_m);
        assert!(med.sun_max_distance_m > low.sun_max_distance_m);
        assert!(high.fur_shell_count > med.fur_shell_count);
        assert!(med.fur_shell_count > low.fur_shell_count);
        assert!(high.msaa_2x && !med.msaa_2x && !low.msaa_2x);
        assert_eq!(high.grass_ring_ratios, [1.0, 1.0, 1.0]);
        assert_eq!(low.grass_ring_ratios[2], 0.0);
        assert!(!high.cull_distant_probes_lights);
        assert!(med.cull_distant_probes_lights && low.cull_distant_probes_lights);
    }
}
