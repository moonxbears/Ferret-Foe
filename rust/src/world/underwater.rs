//! Pure-Rust underwater atmosphere/optics blending, suspended mote drift, and the
//! GDExtension `UnderwaterController` bridge (post-process `CanvasLayer`, `Environment`
//! fog/ambient blending, pooled 3D sunlit plankton/micro-bubble motes, and master audio
//! low-pass muffle).
//!
//! Pure-Rust functions (`compute_underwater_blend`, `step_mote_offset`) stay completely
//! Godot-free and unit-tested under `cargo test`.

use crate::world::MaterialPalette;
use crate::world::MeshCache;
use crate::world::materials::MaterialKey;
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    AudioEffectLowPassFilter, AudioServer, CanvasLayer, ColorRect, DirectionalLight3D, Environment,
    MultiMesh, MultiMeshInstance3D, Node3D, ResourceLoader, Shader, ShaderMaterial,
    WorldEnvironment,
};
use godot::prelude::*;

const UNDERWATER_POST_SHADER_PATH: &str = "res://shaders/underwater_post.gdshader";
const WATERLINE_REF_DIST_M: f32 = 0.22;
const WATERLINE_MIN_SCREEN_Y: f32 = -0.5;
const WATERLINE_MAX_SCREEN_Y: f32 = 1.5;
const WATERLINE_SURFACE_TRIGGER_M: f32 = -0.18;
const UNDERWATER_RAMP_IN_PER_SEC: f32 = 16.0;
const UNDERWATER_RAMP_OUT_PER_SEC: f32 = 12.0;
const WET_LENS_TRIGGER_THRESHOLD: f32 = 0.45;
const WET_LENS_DECAY_SECS: f32 = 1.8;

const UNDERWATER_FOG_DENSITY_SHALLOW: f32 = 0.028;
const UNDERWATER_FOG_DENSITY_DEEP: f32 = 0.044;
const UNDERWATER_FOG_DEPTH_SPAN_M: f32 = 12.0;
const UNDERWATER_FOG_COLOR_RGB: [f32; 3] = [0.06, 0.48, 0.62];
const UNDERWATER_FOG_SKY_AFFECT: f32 = 1.0;
const UNDERWATER_FOG_AERIAL_PERSPECTIVE: f32 = 0.0;
const UNDERWATER_FOG_SUN_SCATTER: f32 = 0.0;
const UNDERWATER_AMBIENT_COLOR_RGB: [f32; 3] = [0.22, 0.72, 0.84];
const UNDERWATER_AMBIENT_ENERGY_MIN: f32 = 0.78;
const UNDERWATER_AMBIENT_SHALLOW_BOOST: f32 = 0.14;

const AUDIO_DRY_CUTOFF_HZ: f32 = 20_500.0;
const AUDIO_SHALLOW_CUTOFF_HZ: f32 = 1_150.0;
const AUDIO_DEEP_CUTOFF_HZ: f32 = 680.0;
const AUDIO_DEPTH_SPAN_M: f32 = 6.0;
const AUDIO_BYPASS_THRESHOLD: f32 = 0.02;

const MOTE_COUNT: usize = 64;
const MOTE_CUBE_SIZE_M: f32 = 14.0;
const MOTE_HALF_CUBE_M: f32 = MOTE_CUBE_SIZE_M * 0.5;
const MOTE_SURFACE_MARGIN_M: f32 = 0.12;
const MOTE_MIN_SCALE_M: f32 = 0.025;
const MOTE_MAX_SCALE_M: f32 = 0.068;

const ENV_DIRTY_EPS: f32 = 0.002;
const SHADER_DIRTY_EPS: f32 = 0.001;
const AUDIO_DIRTY_CUTOFF_EPS_HZ: f32 = 12.0;
const MAX_SAFE_DT_SECS: f32 = 0.25;

/// Pure-Rust blended underwater rendering, environment, and audio state for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnderwaterBlendState {
    pub underwater_factor: f32,
    pub submersion_depth_m: f32,
    pub waterline_screen_y: f32,
    pub wet_lens_amount: f32,
    pub fog_density: f32,
    pub fog_color_rgb: [f32; 3],
    pub ambient_color_rgb: [f32; 3],
    pub ambient_energy: f32,
    pub audio_cutoff_hz: f32,
}

#[inline]
fn sanitize(val: f32, fallback: f32) -> f32 {
    if val.is_finite() { val } else { fallback }
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

#[inline]
fn wrap_torus(val: f32, span: f32) -> f32 {
    let half = span * 0.5;
    (val + half).rem_euclid(span) - half
}

/// Computes the blended underwater shader, fog, ambient lighting, wet-lens, and audio cutoff state.
///
/// Sign convention matches `OrbitCamera`: positive `cam_pitch_rad` looks downward at the target,
/// negative `cam_pitch_rad` looks upward toward the surface / Snell's window.
/// `waterline_screen_y` follows normalized screen Y (`0.0` top, `1.0` bottom); Contract A shades
/// pixels with `SCREEN_UV.y > waterline_screen_y + meniscus_wave` as submerged.
#[allow(clippy::too_many_arguments)]
pub fn compute_underwater_blend(
    cam_y_m: f32,
    water_surface_y_m: f32,
    in_water_body: bool,
    cam_pitch_rad: f32,
    cam_fov_deg: f32,
    prev_underwater_factor: f32,
    prev_wet_lens: f32,
    dry_fog_density: f32,
    dry_fog_color_rgb: [f32; 3],
    dry_ambient_color_rgb: [f32; 3],
    dry_ambient_energy: f32,
    dt: f32,
) -> UnderwaterBlendState {
    let dt_safe = sanitize(dt, 0.0).clamp(0.0, MAX_SAFE_DT_SECS);
    let cam_y = sanitize(cam_y_m, 0.0);
    let surf_y = sanitize(water_surface_y_m, 0.0);
    let pitch = sanitize(cam_pitch_rad, 0.0).clamp(-1.35, 1.35);
    let fov_deg = sanitize(cam_fov_deg, 66.0).clamp(25.0, 120.0);
    let prev_uf = sanitize(prev_underwater_factor, 0.0).clamp(0.0, 1.0);
    let prev_wet = sanitize(prev_wet_lens, 0.0).clamp(0.0, 1.0);
    let dry_fog_d = sanitize(dry_fog_density, 0.0005).max(0.0);
    let dry_amb_e = sanitize(dry_ambient_energy, 0.38).max(0.0);
    let dry_fog_c = [
        sanitize(dry_fog_color_rgb[0], 0.7),
        sanitize(dry_fog_color_rgb[1], 0.86),
        sanitize(dry_fog_color_rgb[2], 0.98),
    ];
    let dry_amb_c = [
        sanitize(dry_ambient_color_rgb[0], 0.68),
        sanitize(dry_ambient_color_rgb[1], 0.83),
        sanitize(dry_ambient_color_rgb[2], 0.98),
    ];

    let elev_m = surf_y - cam_y;
    let submersion_depth_m = if in_water_body { elev_m.max(0.0) } else { 0.0 };

    // Project horizontal waterline plane onto normalized screen Y using pinhole optics.
    let waterline_screen_y = if in_water_body {
        let tan_half_vfov = (fov_deg * 0.5).to_radians().tan().max(0.1);
        let rel_angle = (elev_m.atan2(WATERLINE_REF_DIST_M) + pitch).clamp(-1.42, 1.42);
        (0.5 - 0.5 * (rel_angle.tan() / tan_half_vfov))
            .clamp(WATERLINE_MIN_SCREEN_Y, WATERLINE_MAX_SCREEN_Y)
    } else {
        WATERLINE_MAX_SCREEN_Y
    };

    // Ramp underwater_factor smoothly once the camera dips into the waterline meniscus band.
    let target_uf = if in_water_body && elev_m > WATERLINE_SURFACE_TRIGGER_M {
        let band_t = ((elev_m - WATERLINE_SURFACE_TRIGGER_M) / (-WATERLINE_SURFACE_TRIGGER_M))
            .clamp(0.0, 1.0);
        // Smoothstep ramp across the meniscus band, full 1.0 once lens crosses the surface plane.
        band_t * band_t * (3.0 - 2.0 * band_t)
    } else {
        0.0
    };

    let ramp_rate = if target_uf >= prev_uf {
        UNDERWATER_RAMP_IN_PER_SEC
    } else {
        UNDERWATER_RAMP_OUT_PER_SEC
    };
    let ramp_alpha = 1.0 - (-dt_safe * ramp_rate).exp();
    let underwater_factor = lerp(prev_uf, target_uf, ramp_alpha).clamp(0.0, 1.0);

    // Snap near-zero dry tail cleanly so post-process early-exit stays active above water.
    let underwater_factor = if target_uf == 0.0 && underwater_factor < 0.002 {
        0.0
    } else if target_uf == 1.0 && underwater_factor > 0.998 {
        1.0
    } else {
        underwater_factor
    };

    // Trigger glistened wet-lens droplets when emerging from submerged water into air.
    let wet_lens_amount = if prev_uf > WET_LENS_TRIGGER_THRESHOLD && target_uf < 0.1 {
        1.0
    } else {
        (prev_wet - dt_safe / WET_LENS_DECAY_SECS).max(0.0)
    };

    // Bright tropical turquoise-cerulean underwater fog & soft ambient boost (joyful, not murky).
    let depth_t = (submersion_depth_m / UNDERWATER_FOG_DEPTH_SPAN_M).clamp(0.0, 1.0);
    let target_fog_density =
        lerp(UNDERWATER_FOG_DENSITY_SHALLOW, UNDERWATER_FOG_DENSITY_DEEP, depth_t);
    let target_ambient_energy =
        dry_amb_e.max(UNDERWATER_AMBIENT_ENERGY_MIN) + UNDERWATER_AMBIENT_SHALLOW_BOOST * (1.0 - depth_t);

    let fog_density = lerp(dry_fog_d, target_fog_density, underwater_factor);
    let fog_color_rgb = lerp_rgb(dry_fog_c, UNDERWATER_FOG_COLOR_RGB, underwater_factor);
    let ambient_color_rgb = lerp_rgb(dry_amb_c, UNDERWATER_AMBIENT_COLOR_RGB, underwater_factor);
    let ambient_energy = lerp(dry_amb_e, target_ambient_energy, underwater_factor);

    let audio_depth_t = (submersion_depth_m / AUDIO_DEPTH_SPAN_M).clamp(0.0, 1.0);
    let wet_cutoff_hz = lerp(AUDIO_SHALLOW_CUTOFF_HZ, AUDIO_DEEP_CUTOFF_HZ, audio_depth_t);
    let audio_cutoff_hz = lerp(AUDIO_DRY_CUTOFF_HZ, wet_cutoff_hz, underwater_factor);

    UnderwaterBlendState {
        underwater_factor,
        submersion_depth_m,
        waterline_screen_y,
        wet_lens_amount,
        fog_density,
        fog_color_rgb,
        ambient_color_rgb,
        ambient_energy,
        audio_cutoff_hz,
    }
}

/// Deterministic pure-Rust torus drift step for sunlit underwater plankton/micro-bubble motes
/// inside a `14.0 m` cube (`[-7.0, 7.0)`) centered on the camera.
pub fn step_mote_offset(offset: [f32; 3], dt: f32, index: u32) -> [f32; 3] {
    let dt_safe = sanitize(dt, 0.0).clamp(0.0, MAX_SAFE_DT_SECS);
    let phase = index as f32 * 2.399_963_2; // Golden-angle spread across mote pool.
    let speed_tier = 0.55 + ((index.wrapping_mul(1_103_515_245).wrapping_add(12_345) >> 16) as f32 / 65_535.0) * 0.9;
    let drift_x = (phase.cos() * 0.22 + (offset[1] * 0.9 + phase).sin() * 0.14) * speed_tier;
    let drift_y = 0.28 * speed_tier; // Gentle buoyant rise for micro-bubbles & sunlit plankton.
    let drift_z = (phase.sin() * 0.22 + (offset[0] * 0.9 - phase).cos() * 0.14) * speed_tier;

    [
        wrap_torus(sanitize(offset[0], 0.0) + drift_x * dt_safe, MOTE_CUBE_SIZE_M),
        wrap_torus(sanitize(offset[1], 0.0) + drift_y * dt_safe, MOTE_CUBE_SIZE_M),
        wrap_torus(sanitize(offset[2], 0.0) + drift_z * dt_safe, MOTE_CUBE_SIZE_M),
    ]
}

fn initial_mote_offset(index: u32) -> [f32; 3] {
    let mut seed = index.wrapping_mul(0x9E37_79B9).wrapping_add(0x85EB_CA6B);
    let mut next_unit = || -> f32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / ((1u32 << 24) as f32)
    };
    [
        (next_unit() - 0.5) * MOTE_CUBE_SIZE_M,
        (next_unit() - 0.5) * MOTE_CUBE_SIZE_M,
        (next_unit() - 0.5) * MOTE_CUBE_SIZE_M,
    ]
}

fn mote_scale(index: u32) -> f32 {
    let t = (index.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0;
    lerp(MOTE_MIN_SCALE_M, MOTE_MAX_SCALE_M, t)
}

fn compute_sun_screen_x(cam_yaw_rad: f32, sun_dir_xz: [f32; 2]) -> f32 {
    let right_x = cam_yaw_rad.cos();
    let right_z = -cam_yaw_rad.sin();
    let dot = sun_dir_xz[0] * right_x + sun_dir_xz[1] * right_z;
    (0.5 + dot * 0.45).clamp(0.0, 1.0)
}

/// Pure-Rust blended underwater `fog_sky_affect`, `fog_aerial_perspective`, and `fog_sun_scatter`.
/// Setting `fog_sky_affect = 1.0` underwater hides horizon sky slits behind `SeabedPlane`/`Ocean`
/// seams, while zeroing aerial perspective and sun scatter keeps underwater haze pure turquoise.
pub fn compute_underwater_fog_sky_params(
    dry_sky_affect: f32,
    dry_aerial_perspective: f32,
    dry_sun_scatter: f32,
    underwater_factor: f32,
) -> (f32, f32, f32) {
    let uf = sanitize(underwater_factor, 0.0).clamp(0.0, 1.0);
    (
        lerp(sanitize(dry_sky_affect, 0.06), UNDERWATER_FOG_SKY_AFFECT, uf),
        lerp(
            sanitize(dry_aerial_perspective, 0.45),
            UNDERWATER_FOG_AERIAL_PERSPECTIVE,
            uf,
        ),
        lerp(sanitize(dry_sun_scatter, 0.26), UNDERWATER_FOG_SUN_SCATTER, uf),
    )
}

/// GDExtension controller owning underwater post-process overlay, environment fog/ambient
/// blending, pooled 3D sunlit plankton/bubble motes, and master-bus low-pass muffling.
pub struct UnderwaterController {
    env: Option<Gd<Environment>>,
    dry_fog_density: f32,
    dry_fog_color_rgb: [f32; 3],
    dry_fog_sky_affect: f32,
    dry_fog_aerial_perspective: f32,
    dry_fog_sun_scatter: f32,
    dry_ambient_color_rgb: [f32; 3],
    dry_ambient_energy: f32,
    env_is_modified: bool,
    last_env_uf: f32,
    last_env_depth_m: f32,
    sun_dir_xz: [f32; 2],

    layer: Gd<CanvasLayer>,
    post_rect: Gd<ColorRect>,
    post_mat: Option<Gd<ShaderMaterial>>,
    post_visible: bool,
    prewarm_active: bool,
    last_shader_uf: f32,
    last_shader_waterline: f32,
    last_shader_depth: f32,
    last_shader_wet_lens: f32,
    last_shader_sun_x: f32,
    global_uf_param: StringName,
    last_global_uf: f32,

    motes_node: Gd<MultiMeshInstance3D>,
    motes_mm: Gd<MultiMesh>,
    mote_offsets: [[f32; 3]; MOTE_COUNT],
    mote_scales: [f32; MOTE_COUNT],
    mote_buffer: PackedFloat32Array,
    motes_visible: bool,

    audio_bus_idx: Option<i32>,
    audio_effect_idx: Option<i32>,
    audio_effect_id: Option<InstanceId>,
    last_audio_bypassed: bool,
    last_audio_cutoff_hz: f32,

    underwater_factor: f32,
    wet_lens_amount: f32,
}

impl UnderwaterController {
    /// Creates the underwater overlay layer (`layer = -1`, behind HUD), caches exact dry
    /// `Environment` fog/ambient values from `IslandWorld/WorldEnvironment`, builds the pooled
    /// 64-mote `MultiMeshInstance3D`, and registers an initially bypassed `AudioEffectLowPassFilter`
    /// on bus `0` (`Master`).
    pub fn new(
        parent: &mut Gd<Node3D>,
        host_root: &Gd<Node3D>,
        mesh_cache: &MeshCache,
        mats: &MaterialPalette,
    ) -> Self {
        let env = host_root
            .get_node_or_null("IslandWorld/WorldEnvironment")
            .and_then(|n| n.try_cast::<WorldEnvironment>().ok())
            .and_then(|we| we.get_environment());

        let (
            dry_fog_density,
            dry_fog_color_rgb,
            dry_fog_sky_affect,
            dry_fog_aerial_perspective,
            dry_fog_sun_scatter,
            dry_ambient_color_rgb,
            dry_ambient_energy,
        ) = if let Some(ref e) = env {
            let fc = e.get_fog_light_color();
            let ac = e.get_ambient_light_color();
            (
                e.get_fog_density(),
                [fc.r, fc.g, fc.b],
                e.get_fog_sky_affect(),
                e.get_fog_aerial_perspective(),
                e.get_fog_sun_scatter(),
                [ac.r, ac.g, ac.b],
                e.get_ambient_light_energy(),
            )
        } else {
            (
                0.00032,
                [0.62, 0.85, 0.97],
                0.06,
                0.45,
                0.26,
                [0.56, 0.76, 0.97],
                0.36,
            )
        };

        let sun_dir_xz = host_root
            .get_node_or_null("IslandWorld/SunLight")
            .and_then(|n| n.try_cast::<DirectionalLight3D>().ok())
            .filter(|sun| sun.is_instance_valid())
            .map(|sun| {
                // +col_c() points back toward the sun disc in the sky (opposite light travel dir).
                let xform = if sun.is_inside_tree() {
                    sun.get_global_transform()
                } else {
                    sun.get_transform()
                };
                let to_sun = xform.basis.col_c();
                let len = to_sun.x.hypot(to_sun.z);
                if len.is_finite() && len > 1e-4 {
                    [to_sun.x / len, to_sun.z / len]
                } else {
                    [0.64, 0.77]
                }
            })
            .unwrap_or([0.64, 0.77]);

        // Fullscreen post-process CanvasLayer behind HUD (`layer = -1` vs HudLayer default `0`).
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("UnderwaterPostLayer");
        layer.set_layer(-1);

        let mut post_rect = ColorRect::new_alloc();
        post_rect.set_name("UnderwaterPostRect");
        post_rect.set_anchors_preset(LayoutPreset::FULL_RECT);
        post_rect.set_mouse_filter(MouseFilter::IGNORE);
        post_rect.set_color(Color::from_rgba(1.0, 1.0, 1.0, 1.0));
        post_rect.set_visible(false);

        let mut loader = ResourceLoader::singleton();
        let post_mat = if loader.exists(UNDERWATER_POST_SHADER_PATH) {
            match loader
                .load(UNDERWATER_POST_SHADER_PATH)
                .and_then(|res| res.try_cast::<Shader>().ok())
            {
                Some(shader) => {
                    let mut mat = ShaderMaterial::new_gd();
                    mat.set_shader(&shader);
                    mat.set_shader_parameter("underwater_factor", &0.0_f32.to_variant());
                    mat.set_shader_parameter("waterline_screen_y", &WATERLINE_MAX_SCREEN_Y.to_variant());
                    mat.set_shader_parameter("submersion_depth_m", &0.0_f32.to_variant());
                    mat.set_shader_parameter("wet_lens_amount", &0.0_f32.to_variant());
                    mat.set_shader_parameter("sun_screen_x", &0.5_f32.to_variant());
                    post_rect.set_material(&mat);
                    Some(mat)
                }
                None => {
                    godot_warn!(
                        "UnderwaterController: '{UNDERWATER_POST_SHADER_PATH}' is not a valid Shader; skipping post-process material."
                    );
                    None
                }
            }
        } else {
            godot_warn!(
                "UnderwaterController: '{UNDERWATER_POST_SHADER_PATH}' not found yet; continuing without post-process shader."
            );
            None
        };

        layer.add_child(&post_rect);
        parent.add_child(&layer);

        // Pooled 64 sunlit aqua-white underwater motes & micro-bubbles (zero per-frame allocs).
        let mut motes_mm = MultiMesh::new_gd();
        motes_mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        motes_mm.set_use_colors(true);
        motes_mm.set_mesh(&mesh_cache.particle_8x4);
        motes_mm.set_instance_count(MOTE_COUNT as i32);
        let aabb_pad = MOTE_HALF_CUBE_M + 0.5;
        motes_mm.set_custom_aabb(Aabb::new(
            Vector3::new(-aabb_pad, -aabb_pad, -aabb_pad),
            Vector3::new(aabb_pad * 2.0, aabb_pad * 2.0, aabb_pad * 2.0),
        ));

        let mut mote_offsets = [[0.0_f32; 3]; MOTE_COUNT];
        let mut mote_scales = [MOTE_MIN_SCALE_M; MOTE_COUNT];
        let mut mote_buffer = PackedFloat32Array::new();
        mote_buffer.resize(MOTE_COUNT * 16);
        {
            let slice = mote_buffer.as_mut_slice();
            for i in 0..MOTE_COUNT {
                let idx = i as u32;
                mote_offsets[i] = initial_mote_offset(idx);
                mote_scales[i] = mote_scale(idx);
                let tint = if i % 3 == 0 {
                    [0.84_f32, 0.98, 1.0, 0.72]
                } else {
                    [0.45_f32, 0.92, 0.98, 0.56]
                };
                let base = i * 16;
                slice[base + 12] = tint[0];
                slice[base + 13] = tint[1];
                slice[base + 14] = tint[2];
                slice[base + 15] = tint[3];
            }
        }
        motes_mm.set_buffer(&mote_buffer);

        let mut motes_node = MultiMeshInstance3D::new_alloc();
        motes_node.set_name("UnderwaterMotes");
        motes_node
            .set_physics_interpolation_mode(godot::classes::node::PhysicsInterpolationMode::OFF);
        motes_node.set_multimesh(&motes_mm);
        motes_node.set_material_override(mats.material(MaterialKey::ParticleUnshaded));
        motes_node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        motes_node.set_visible(false);
        parent.add_child(&motes_node);

        // Register a master-bus low-pass filter, initially bypassed (safe no-op in headless).
        let (audio_bus_idx, audio_effect_idx, audio_effect_id) = Self::register_low_pass_effect();

        Self {
            env,
            dry_fog_density,
            dry_fog_color_rgb,
            dry_fog_sky_affect,
            dry_fog_aerial_perspective,
            dry_fog_sun_scatter,
            dry_ambient_color_rgb,
            dry_ambient_energy,
            env_is_modified: false,
            last_env_uf: 0.0,
            last_env_depth_m: 0.0,
            sun_dir_xz,
            layer,
            post_rect,
            post_mat,
            post_visible: false,
            prewarm_active: false,
            last_shader_uf: -1.0,
            last_shader_waterline: f32::NAN,
            last_shader_depth: -1.0,
            last_shader_wet_lens: -1.0,
            last_shader_sun_x: -1.0,
            global_uf_param: StringName::from("g_underwater_factor"),
            last_global_uf: -1.0,
            motes_node,
            motes_mm,
            mote_offsets,
            mote_scales,
            mote_buffer,
            motes_visible: false,
            audio_bus_idx,
            audio_effect_idx,
            audio_effect_id,
            last_audio_bypassed: true,
            last_audio_cutoff_hz: AUDIO_DRY_CUTOFF_HZ,
            underwater_factor: 0.0,
            wet_lens_amount: 0.0,
        }
    }

    fn register_low_pass_effect() -> (Option<i32>, Option<i32>, Option<InstanceId>) {
        let mut server = AudioServer::singleton();
        if server.get_bus_count() <= 0 {
            return (None, None, None);
        }
        let bus_idx = 0_i32;
        let mut lpf = AudioEffectLowPassFilter::new_gd();
        lpf.set_cutoff(AUDIO_DRY_CUTOFF_HZ);
        let eff_id = lpf.instance_id();
        let eff_idx = server.get_bus_effect_count(bus_idx);
        let eff = lpf.upcast::<godot::classes::AudioEffect>();
        server.add_bus_effect_ex(bus_idx, &eff).at_position(eff_idx).done();
        server.set_bus_effect_enabled(bus_idx, eff_idx, false);
        (Some(bus_idx), Some(eff_idx), Some(eff_id))
    }

    /// Removes the Master-bus low-pass filter, restores dry environment settings, resets the
    /// global underwater shader factor, and frees owned overlay/mote nodes cleanly.
    pub fn shutdown(&mut self) {
        if self.env_is_modified {
            self.env_is_modified = false;
            self.last_env_uf = 0.0;
            self.last_env_depth_m = 0.0;
            if let Some(ref mut env) = self.env {
                env.set_fog_density(self.dry_fog_density);
                env.set_fog_light_color(Color::from_rgb(
                    self.dry_fog_color_rgb[0],
                    self.dry_fog_color_rgb[1],
                    self.dry_fog_color_rgb[2],
                ));
                env.set_fog_sky_affect(self.dry_fog_sky_affect);
                env.set_fog_aerial_perspective(self.dry_fog_aerial_perspective);
                env.set_fog_sun_scatter(self.dry_fog_sun_scatter);
                env.set_ambient_light_color(Color::from_rgb(
                    self.dry_ambient_color_rgb[0],
                    self.dry_ambient_color_rgb[1],
                    self.dry_ambient_color_rgb[2],
                ));
                env.set_ambient_light_energy(self.dry_ambient_energy);
            }
        }

        if self.last_global_uf != 0.0 {
            self.last_global_uf = 0.0;
            godot::classes::RenderingServer::singleton()
                .global_shader_parameter_set(&self.global_uf_param, &0.0_f32.to_variant());
        }

        if let Some(bus_idx) = self.audio_bus_idx.take() {
            let eff_idx_fallback = self.audio_effect_idx.take();
            let eff_id = self.audio_effect_id.take();
            let mut server = AudioServer::singleton();
            if bus_idx >= 0 && bus_idx < server.get_bus_count() {
                let mut removed = false;
                if let Some(target_id) = eff_id {
                    let count = server.get_bus_effect_count(bus_idx);
                    for idx in (0..count).rev() {
                        if let Some(eff) = server.get_bus_effect(bus_idx, idx) {
                            if eff.instance_id() == target_id {
                                server.remove_bus_effect(bus_idx, idx);
                                removed = true;
                                break;
                            }
                        }
                    }
                }
                if !removed {
                    if let Some(eff_idx) = eff_idx_fallback {
                        if eff_idx >= 0 && eff_idx < server.get_bus_effect_count(bus_idx) {
                            server.remove_bus_effect(bus_idx, eff_idx);
                        }
                    }
                }
            }
        } else {
            self.audio_effect_idx = None;
            self.audio_effect_id = None;
        }
        self.last_audio_bypassed = true;
        self.underwater_factor = 0.0;
        self.wet_lens_amount = 0.0;

        if self.layer.is_instance_valid() {
            self.layer.queue_free();
        } else if self.post_rect.is_instance_valid() {
            self.post_rect.queue_free();
        }
        if self.motes_node.is_instance_valid() {
            self.motes_node.queue_free();
        }
        self.post_visible = false;
        self.motes_visible = false;
    }

    /// Updates underwater post-process uniforms, `Environment` fog/ambient, `g_underwater_factor`,
    /// pooled 3D motes, and master-bus low-pass muffling. Returns the smoothed `underwater_factor`.
    pub fn update(
        &mut self,
        dt: f32,
        cam_pos: Vector3,
        cam_pitch_rad: f32,
        cam_fov_deg: f32,
        water_surface_y_m: f32,
        in_water_body: bool,
    ) -> f32 {
        let blend = compute_underwater_blend(
            cam_pos.y,
            water_surface_y_m,
            in_water_body,
            cam_pitch_rad,
            cam_fov_deg,
            self.underwater_factor,
            self.wet_lens_amount,
            self.dry_fog_density,
            self.dry_fog_color_rgb,
            self.dry_ambient_color_rgb,
            self.dry_ambient_energy,
            dt,
        );
        self.underwater_factor = blend.underwater_factor;
        self.wet_lens_amount = blend.wet_lens_amount;

        self.update_global_shader_param(blend.underwater_factor);
        self.update_post_overlay(&blend);
        self.update_environment(&blend);
        self.update_motes(dt, cam_pos, water_surface_y_m, blend.underwater_factor);
        self.update_audio_muffle(blend.underwater_factor, blend.audio_cutoff_hz);

        self.underwater_factor
    }

    /// Temporarily force-renders the neutral zero-alpha `underwater_post.gdshader` `ColorRect`
    /// during startup shader prewarm so first submersion triggers zero mid-game shader compiles.
    pub fn set_prewarm_active(&mut self, active: bool) {
        self.prewarm_active = active;
        if !self.post_rect.is_instance_valid() {
            return;
        }
        let should_show = self.post_mat.is_some()
            && (active
                || self.underwater_factor > SHADER_DIRTY_EPS
                || self.wet_lens_amount > SHADER_DIRTY_EPS);
        if self.post_visible != should_show {
            self.post_visible = should_show;
            self.post_rect.set_visible(should_show);
        }
    }

    /// Borrow the `underwater_post.gdshader` `ShaderMaterial` for startup prewarming.
    #[inline]
    pub fn prewarm_post_material(&self) -> Option<Gd<ShaderMaterial>> {
        self.post_mat.clone()
    }

    /// Current smoothed underwater blend factor in `[0.0, 1.0]`.
    #[inline]
    pub fn underwater_factor(&self) -> f32 {
        self.underwater_factor
    }

    fn current_sun_screen_x(&self) -> f32 {
        if !self.post_rect.is_instance_valid() || !self.post_rect.is_inside_tree() {
            return 0.5;
        }
        let cam = self
            .post_rect
            .get_viewport()
            .and_then(|vp| vp.get_camera_3d());
        let yaw = cam
            .filter(|c| c.is_instance_valid() && c.is_inside_tree())
            .map(|c| {
                let fwd = -c.get_global_transform().basis.col_c();
                (-fwd.x).atan2(-fwd.z)
            })
            .filter(|y| y.is_finite())
            .unwrap_or(0.0);
        compute_sun_screen_x(yaw, self.sun_dir_xz)
    }

    fn update_global_shader_param(&mut self, uf: f32) {
        if (uf - self.last_global_uf).abs() <= SHADER_DIRTY_EPS {
            return;
        }
        self.last_global_uf = uf;
        godot::classes::RenderingServer::singleton()
            .global_shader_parameter_set(&self.global_uf_param, &uf.to_variant());
    }

    fn update_post_overlay(&mut self, blend: &UnderwaterBlendState) {
        if !self.post_rect.is_instance_valid() {
            self.post_visible = false;
            return;
        }
        let active_blend = blend.underwater_factor > SHADER_DIRTY_EPS
            || blend.wet_lens_amount > SHADER_DIRTY_EPS;
        let should_show = self.post_mat.is_some() && (self.prewarm_active || active_blend);
        if self.post_visible != should_show {
            self.post_visible = should_show;
            self.post_rect.set_visible(should_show);
        }
        if !active_blend {
            return;
        }
        let sun_screen_x = self.current_sun_screen_x();
        let Some(ref mut mat) = self.post_mat else {
            return;
        };
        if (blend.underwater_factor - self.last_shader_uf).abs() > SHADER_DIRTY_EPS {
            self.last_shader_uf = blend.underwater_factor;
            mat.set_shader_parameter("underwater_factor", &blend.underwater_factor.to_variant());
        }
        if !self.last_shader_waterline.is_finite()
            || (blend.waterline_screen_y - self.last_shader_waterline).abs() > SHADER_DIRTY_EPS
        {
            self.last_shader_waterline = blend.waterline_screen_y;
            mat.set_shader_parameter("waterline_screen_y", &blend.waterline_screen_y.to_variant());
        }
        if (blend.submersion_depth_m - self.last_shader_depth).abs() > 0.01 {
            self.last_shader_depth = blend.submersion_depth_m;
            mat.set_shader_parameter("submersion_depth_m", &blend.submersion_depth_m.to_variant());
        }
        if (blend.wet_lens_amount - self.last_shader_wet_lens).abs() > SHADER_DIRTY_EPS {
            self.last_shader_wet_lens = blend.wet_lens_amount;
            mat.set_shader_parameter("wet_lens_amount", &blend.wet_lens_amount.to_variant());
        }
        if (sun_screen_x - self.last_shader_sun_x).abs() > 0.005 {
            self.last_shader_sun_x = sun_screen_x;
            mat.set_shader_parameter("sun_screen_x", &sun_screen_x.to_variant());
        }
    }

    fn update_environment(&mut self, blend: &UnderwaterBlendState) {
        let Some(ref mut env) = self.env else {
            return;
        };
        if blend.underwater_factor <= SHADER_DIRTY_EPS {
            if self.env_is_modified {
                self.env_is_modified = false;
                self.last_env_uf = 0.0;
                self.last_env_depth_m = 0.0;
                env.set_fog_density(self.dry_fog_density);
                env.set_fog_light_color(Color::from_rgb(
                    self.dry_fog_color_rgb[0],
                    self.dry_fog_color_rgb[1],
                    self.dry_fog_color_rgb[2],
                ));
                env.set_fog_sky_affect(self.dry_fog_sky_affect);
                env.set_fog_aerial_perspective(self.dry_fog_aerial_perspective);
                env.set_fog_sun_scatter(self.dry_fog_sun_scatter);
                env.set_ambient_light_color(Color::from_rgb(
                    self.dry_ambient_color_rgb[0],
                    self.dry_ambient_color_rgb[1],
                    self.dry_ambient_color_rgb[2],
                ));
                env.set_ambient_light_energy(self.dry_ambient_energy);
            }
            return;
        }
        let uf_changed = (blend.underwater_factor - self.last_env_uf).abs() > ENV_DIRTY_EPS;
        let depth_changed = (blend.submersion_depth_m - self.last_env_depth_m).abs() > 0.08;
        if !self.env_is_modified || uf_changed || depth_changed {
            self.env_is_modified = true;
            self.last_env_uf = blend.underwater_factor;
            self.last_env_depth_m = blend.submersion_depth_m;
            let (sky_affect, aerial, sun_scatter) = compute_underwater_fog_sky_params(
                self.dry_fog_sky_affect,
                self.dry_fog_aerial_perspective,
                self.dry_fog_sun_scatter,
                blend.underwater_factor,
            );
            env.set_fog_density(blend.fog_density);
            env.set_fog_light_color(Color::from_rgb(
                blend.fog_color_rgb[0],
                blend.fog_color_rgb[1],
                blend.fog_color_rgb[2],
            ));
            env.set_fog_sky_affect(sky_affect);
            env.set_fog_aerial_perspective(aerial);
            env.set_fog_sun_scatter(sun_scatter);
            env.set_ambient_light_color(Color::from_rgb(
                blend.ambient_color_rgb[0],
                blend.ambient_color_rgb[1],
                blend.ambient_color_rgb[2],
            ));
            env.set_ambient_light_energy(blend.ambient_energy);
        }
    }

    fn update_motes(
        &mut self,
        dt: f32,
        cam_pos: Vector3,
        water_surface_y_m: f32,
        underwater_factor: f32,
    ) {
        if !self.motes_node.is_instance_valid() {
            self.motes_visible = false;
            return;
        }
        let show = underwater_factor > 0.05 && cam_pos.is_finite() && water_surface_y_m.is_finite();
        if self.motes_visible != show {
            self.motes_visible = show;
            self.motes_node.set_visible(show);
        }
        if !show {
            return;
        }
        let scale_mult = underwater_factor.clamp(0.0, 1.0);
        let max_rel_y = water_surface_y_m - MOTE_SURFACE_MARGIN_M - cam_pos.y;
        if self.motes_node.is_inside_tree() {
            self.motes_node.set_global_position(cam_pos);
        } else {
            self.motes_node.set_position(cam_pos);
        }

        {
            let slice = self.mote_buffer.as_mut_slice();
            for i in 0..MOTE_COUNT {
                let next = step_mote_offset(self.mote_offsets[i], dt, i as u32);
                self.mote_offsets[i] = next;
                let rx = wrap_torus(next[0] - cam_pos.x, MOTE_CUBE_SIZE_M);
                let ry = wrap_torus(next[1] - cam_pos.y, MOTE_CUBE_SIZE_M);
                let rz = wrap_torus(next[2] - cam_pos.z, MOTE_CUBE_SIZE_M);
                let base = i * 16;
                if ry > max_rel_y {
                    slice[base..base + 12].fill(0.0);
                } else {
                    let s = self.mote_scales[i] * scale_mult;
                    slice[base] = s;
                    slice[base + 1] = 0.0;
                    slice[base + 2] = 0.0;
                    slice[base + 3] = rx;
                    slice[base + 4] = 0.0;
                    slice[base + 5] = s;
                    slice[base + 6] = 0.0;
                    slice[base + 7] = ry;
                    slice[base + 8] = 0.0;
                    slice[base + 9] = 0.0;
                    slice[base + 10] = s;
                    slice[base + 11] = rz;
                }
            }
        }
        self.motes_mm.set_buffer(&self.mote_buffer);
    }

    fn update_audio_muffle(&mut self, underwater_factor: f32, cutoff_hz: f32) {
        let (Some(bus_idx), Some(eff_idx)) = (self.audio_bus_idx, self.audio_effect_idx) else {
            return;
        };
        let should_bypass = underwater_factor < AUDIO_BYPASS_THRESHOLD;
        let need_toggle = self.last_audio_bypassed != should_bypass;
        let need_cutoff = !should_bypass
            && (cutoff_hz - self.last_audio_cutoff_hz).abs() > AUDIO_DIRTY_CUTOFF_EPS_HZ;
        if !need_toggle && !need_cutoff {
            return;
        }
        let mut server = AudioServer::singleton();
        if bus_idx < 0
            || bus_idx >= server.get_bus_count()
            || eff_idx < 0
            || eff_idx >= server.get_bus_effect_count(bus_idx)
        {
            return;
        }
        if need_toggle {
            self.last_audio_bypassed = should_bypass;
            server.set_bus_effect_enabled(bus_idx, eff_idx, !should_bypass);
        }
        if need_cutoff {
            self.last_audio_cutoff_hz = cutoff_hz;
            if let Some(mut lpf) = server
                .get_bus_effect(bus_idx, eff_idx)
                .and_then(|e| e.try_cast::<AudioEffectLowPassFilter>().ok())
            {
                lpf.set_cutoff(cutoff_hz);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRY_FOG_DENSITY: f32 = 0.00055;
    const DRY_FOG_RGB: [f32; 3] = [0.70, 0.86, 0.98];
    const DRY_AMB_RGB: [f32; 3] = [0.68, 0.83, 0.98];
    const DRY_AMB_ENERGY: f32 = 0.38;

    #[test]
    fn dry_state_preserves_original_environment_and_cutoff() {
        let s = compute_underwater_blend(
            12.0,
            0.0,
            false,
            0.25,
            66.0,
            0.0,
            0.0,
            DRY_FOG_DENSITY,
            DRY_FOG_RGB,
            DRY_AMB_RGB,
            DRY_AMB_ENERGY,
            1.0 / 60.0,
        );
        assert_eq!(s.underwater_factor, 0.0);
        assert_eq!(s.submersion_depth_m, 0.0);
        assert_eq!(s.wet_lens_amount, 0.0);
        assert!((s.fog_density - DRY_FOG_DENSITY).abs() < 1e-6);
        assert_eq!(s.fog_color_rgb, DRY_FOG_RGB);
        assert_eq!(s.ambient_color_rgb, DRY_AMB_RGB);
        assert!((s.ambient_energy - DRY_AMB_ENERGY).abs() < 1e-6);
        assert!((s.audio_cutoff_hz - AUDIO_DRY_CUTOFF_HZ).abs() < 1e-2);
        assert!(s.waterline_screen_y >= 1.0);
    }

    #[test]
    fn submerged_state_ramps_to_tropical_turquoise_and_muffles_audio() {
        let mut uf = 0.0_f32;
        let mut wet = 0.0_f32;
        let mut last = compute_underwater_blend(
            -4.5,
            0.0,
            true,
            0.0,
            66.0,
            uf,
            wet,
            DRY_FOG_DENSITY,
            DRY_FOG_RGB,
            DRY_AMB_RGB,
            DRY_AMB_ENERGY,
            1.0 / 60.0,
        );
        for _ in 0..90 {
            last = compute_underwater_blend(
                -4.5,
                0.0,
                true,
                0.0,
                66.0,
                uf,
                wet,
                DRY_FOG_DENSITY,
                DRY_FOG_RGB,
                DRY_AMB_RGB,
                DRY_AMB_ENERGY,
                1.0 / 60.0,
            );
            uf = last.underwater_factor;
            wet = last.wet_lens_amount;
        }
        assert!((last.underwater_factor - 1.0).abs() < 0.005);
        assert!((last.submersion_depth_m - 4.5).abs() < 1e-4);
        assert!(
            last.fog_density >= UNDERWATER_FOG_DENSITY_SHALLOW
                && last.fog_density <= UNDERWATER_FOG_DENSITY_DEEP,
            "unexpected fog density: {}",
            last.fog_density
        );
        assert!(last.fog_color_rgb[2] > last.fog_color_rgb[0]);
        assert!(last.ambient_energy > DRY_AMB_ENERGY);
        assert!(last.audio_cutoff_hz < 1_000.0 && last.audio_cutoff_hz >= AUDIO_DEEP_CUTOFF_HZ);
        assert_eq!(last.waterline_screen_y, WATERLINE_MIN_SCREEN_Y);
    }

    #[test]
    fn waterline_screen_y_sweeps_smoothly_with_elevation_and_pitch() {
        let level_surface = compute_underwater_blend(
            0.0, 0.0, true, 0.0, 66.0, 0.0, 0.0, DRY_FOG_DENSITY, DRY_FOG_RGB, DRY_AMB_RGB, DRY_AMB_ENERGY, 0.016,
        );
        assert!((level_surface.waterline_screen_y - 0.5).abs() < 0.01);

        let just_above = compute_underwater_blend(
            0.10, 0.0, true, 0.0, 66.0, 0.0, 0.0, DRY_FOG_DENSITY, DRY_FOG_RGB, DRY_AMB_RGB, DRY_AMB_ENERGY, 0.016,
        );
        let just_below = compute_underwater_blend(
            -0.10, 0.0, true, 0.0, 66.0, 0.0, 0.0, DRY_FOG_DENSITY, DRY_FOG_RGB, DRY_AMB_RGB, DRY_AMB_ENERGY, 0.016,
        );
        assert!(just_below.waterline_screen_y < level_surface.waterline_screen_y);
        assert!(just_above.waterline_screen_y > level_surface.waterline_screen_y);

        // Looking up underwater (negative pitch in OrbitCamera) pulls the surface line lower on screen.
        let looking_up = compute_underwater_blend(
            -0.15, 0.0, true, -0.35, 66.0, 1.0, 0.0, DRY_FOG_DENSITY, DRY_FOG_RGB, DRY_AMB_RGB, DRY_AMB_ENERGY, 0.016,
        );
        let looking_level = compute_underwater_blend(
            -0.15, 0.0, true, 0.0, 66.0, 1.0, 0.0, DRY_FOG_DENSITY, DRY_FOG_RGB, DRY_AMB_RGB, DRY_AMB_ENERGY, 0.016,
        );
        assert!(looking_up.waterline_screen_y > looking_level.waterline_screen_y);
    }

    #[test]
    fn emerging_triggers_wet_lens_and_decays_over_time() {
        let emerged = compute_underwater_blend(
            1.5, 0.0, true, 0.0, 66.0, 0.92, 0.0, DRY_FOG_DENSITY, DRY_FOG_RGB, DRY_AMB_RGB, DRY_AMB_ENERGY, 1.0 / 60.0,
        );
        assert_eq!(emerged.wet_lens_amount, 1.0);

        let mut wet = emerged.wet_lens_amount;
        for _ in 0..54 {
            let step = compute_underwater_blend(
                1.5, 0.0, true, 0.0, 66.0, 0.0, wet, DRY_FOG_DENSITY, DRY_FOG_RGB, DRY_AMB_RGB, DRY_AMB_ENERGY, 1.0 / 60.0,
            );
            wet = step.wet_lens_amount;
        }
        assert!(wet > 0.35 && wet < 0.65, "expected ~0.5 wet lens after 0.9s, got {wet}");

        let dried = compute_underwater_blend(
            1.5, 0.0, true, 0.0, 66.0, 0.0, 0.05, DRY_FOG_DENSITY, DRY_FOG_RGB, DRY_AMB_RGB, DRY_AMB_ENERGY, 0.25,
        );
        assert_eq!(dried.wet_lens_amount, 0.0);
    }

    #[test]
    fn blend_handles_non_finite_inputs_safely() {
        let s = compute_underwater_blend(
            f32::NAN,
            f32::INFINITY,
            true,
            f32::NAN,
            f32::NAN,
            f32::NAN,
            f32::NEG_INFINITY,
            f32::NAN,
            [f32::NAN; 3],
            [f32::NAN; 3],
            f32::NAN,
            f32::NAN,
        );
        assert!(s.underwater_factor.is_finite());
        assert!(s.waterline_screen_y.is_finite());
        assert!(s.wet_lens_amount.is_finite());
        assert!(s.fog_density.is_finite());
        assert!(s.ambient_energy.is_finite());
        assert!(s.audio_cutoff_hz.is_finite());
    }

    #[test]
    fn step_mote_offset_wraps_within_14m_cube_deterministically() {
        let a = step_mote_offset([6.95, 6.98, -6.99], 0.2, 7);
        let b = step_mote_offset([6.95, 6.98, -6.99], 0.2, 7);
        assert_eq!(a, b);
        for axis in a {
            assert!(axis >= -MOTE_HALF_CUBE_M && axis < MOTE_HALF_CUBE_M, "axis out of range: {axis}");
        }
        // Y must rise buoyantly and wrap around from +6.98 to negative side.
        assert!(a[1] < 0.0, "expected mote Y to wrap past +7.0, got {}", a[1]);
    }

    #[test]
    fn underwater_fog_sky_params_hide_horizon_slits_and_restore_dry_state() {
        let dry = compute_underwater_fog_sky_params(0.06, 0.45, 0.26, 0.0);
        assert_eq!(dry, (0.06, 0.45, 0.26));
        let sub = compute_underwater_fog_sky_params(0.06, 0.45, 0.26, 1.0);
        assert_eq!(sub, (1.0, 0.0, 0.0));
        let mid = compute_underwater_fog_sky_params(0.06, 0.45, 0.26, 0.5);
        assert!(mid.0 > 0.5 && mid.1 < 0.25 && mid.2 < 0.15);
    }
}
