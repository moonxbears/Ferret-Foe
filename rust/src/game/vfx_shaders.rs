//! Canonical animated Forward+ VFX shader palette, prewarm list, and recursive
//! `MeshInstance3D` material override helper shared across the live 3D island and the
//! Wardrobe 3D Preview Studio.
//!
//! Pure-Rust preset specifications (`AbilityVfxPresetSpec`) are decoupled from the thin
//! Godot `ShaderMaterial` builder so parameter bounds and shader assets on disk are verified
//! directly under `cargo test`. Shader loading via `ResourceLoader` never panics across FFI
//! and remains strictly headless-safe when `RenderingDevice` is unavailable.

use godot::builtin::Color;
use godot::classes::{
    Material, MeshInstance3D, Node, Node3D, ResourceLoader, Shader, ShaderMaterial,
};
use godot::global::godot_error;
use godot::meta::ToGodot;
use godot::obj::{Gd, NewGd, Singleton};

/// Canonical `res://` path for the multi-mode 3D ability VFX shader.
pub const ABILITY_VFX_SHADER_PATH: &str = "res://shaders/ability_vfx.gdshader";
/// Canonical `res://` path for the luminous MultiMesh particle shader.
pub const VFX_PARTICLE_SHADER_PATH: &str = "res://shaders/vfx_particle.gdshader";
/// Canonical `res://` path for the full-screen HUD feedback overlay shader.
pub const SCREEN_FX_SHADER_PATH: &str = "res://shaders/screen_fx.gdshader";

/// Inclusive mode range supported by `ability_vfx.gdshader`.
pub const ABILITY_VFX_MODE_MIN: i32 = 0;
pub const ABILITY_VFX_MODE_MAX: i32 = 5;

const PARTICLE_DEFAULT_GLOW_MULT: f32 = 1.2;
const PARTICLE_EDGE_SOFTNESS: f32 = 0.68;
const PARTICLE_HOT_CORE_STRENGTH: f32 = 0.34;
const SCREEN_FX_DEFAULT_FLASH_RGB: [f32; 3] = [1.0, 0.88, 0.35];

/// Pure-Rust uniform specification for one `ability_vfx.gdshader` preset material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbilityVfxPresetSpec {
    pub name: &'static str,
    pub vfx_mode: i32,
    pub primary_rgb: [f32; 3],
    pub rim_rgb: [f32; 3],
    pub opacity: f32,
    pub emission_boost: f32,
    pub scroll_speed_hz: f32,
    pub pattern_scale: f32,
    pub wobble_amp_m: f32,
    pub fresnel_power: f32,
}

const DOME_ZERO_G_CYAN_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_zero_g_cyan",
    vfx_mode: 0,
    primary_rgb: [0.16, 0.84, 1.0],
    rim_rgb: [0.82, 0.99, 1.0],
    opacity: 0.56,
    emission_boost: 1.95,
    scroll_speed_hz: 2.4,
    pattern_scale: 6.0,
    wobble_amp_m: 0.016,
    fresnel_power: 2.2,
};

const DOME_TIME_FREEZE_VIOLET_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_time_freeze_violet",
    vfx_mode: 0,
    primary_rgb: [0.48, 0.22, 0.96],
    rim_rgb: [1.0, 0.88, 0.45],
    opacity: 0.58,
    emission_boost: 2.10,
    scroll_speed_hz: 1.3,
    pattern_scale: 7.5,
    wobble_amp_m: 0.010,
    fresnel_power: 2.4,
};

const DOME_HAMSTER_ENERGY_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_hamster_energy",
    vfx_mode: 0,
    primary_rgb: [0.24, 0.92, 0.96],
    rim_rgb: [0.92, 1.0, 1.0],
    opacity: 0.46,
    emission_boost: 1.75,
    scroll_speed_hz: 3.2,
    pattern_scale: 8.0,
    wobble_amp_m: 0.008,
    fresnel_power: 2.5,
};

const DOME_KATAMARI_PINK_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_katamari_pink",
    vfx_mode: 0,
    primary_rgb: [1.0, 0.28, 0.68],
    rim_rgb: [1.0, 0.86, 0.95],
    opacity: 0.52,
    emission_boost: 1.90,
    scroll_speed_hz: 3.0,
    pattern_scale: 6.5,
    wobble_amp_m: 0.018,
    fresnel_power: 2.1,
};

const DOME_VOID_DARK_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_void_dark",
    vfx_mode: 0,
    primary_rgb: [0.06, 0.02, 0.14],
    rim_rgb: [0.76, 0.24, 1.0],
    opacity: 0.78,
    emission_boost: 2.25,
    scroll_speed_hz: 3.8,
    pattern_scale: 8.0,
    wobble_amp_m: 0.024,
    fresnel_power: 1.8,
};

const DOME_SOAP_IRIDESCENT_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_soap_iridescent",
    vfx_mode: 1,
    primary_rgb: [0.68, 0.92, 1.0],
    rim_rgb: [1.0, 0.99, 1.0],
    opacity: 0.50,
    emission_boost: 1.65,
    scroll_speed_hz: 2.8,
    pattern_scale: 5.0,
    wobble_amp_m: 0.026,
    fresnel_power: 2.0,
};

const DOME_STINK_LIME_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_stink_lime",
    vfx_mode: 0,
    primary_rgb: [0.46, 0.88, 0.14],
    rim_rgb: [0.88, 1.0, 0.36],
    opacity: 0.56,
    emission_boost: 1.65,
    scroll_speed_hz: 2.1,
    pattern_scale: 5.0,
    wobble_amp_m: 0.032,
    fresnel_power: 1.7,
};

const DOME_HORIZON_VIOLET_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_horizon_violet",
    vfx_mode: 0,
    primary_rgb: [0.62, 0.16, 0.94],
    rim_rgb: [0.36, 0.95, 1.0],
    opacity: 0.56,
    emission_boost: 2.10,
    scroll_speed_hz: 3.4,
    pattern_scale: 7.0,
    wobble_amp_m: 0.018,
    fresnel_power: 2.1,
};

const DOME_BUBBLE_WRAP_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "dome_bubble_wrap",
    vfx_mode: 0,
    primary_rgb: [0.56, 0.88, 1.0],
    rim_rgb: [0.96, 0.99, 1.0],
    opacity: 0.52,
    emission_boost: 1.60,
    scroll_speed_hz: 1.4,
    pattern_scale: 12.0,
    wobble_amp_m: 0.014,
    fresnel_power: 2.0,
};

const BEAM_LASER_RUBY_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "beam_laser_ruby",
    vfx_mode: 2,
    primary_rgb: [1.0, 0.06, 0.14],
    rim_rgb: [1.0, 0.46, 0.48],
    opacity: 0.90,
    emission_boost: 1.85,
    scroll_speed_hz: 6.5,
    pattern_scale: 6.0,
    wobble_amp_m: 0.004,
    fresnel_power: 1.8,
};

const BEAM_SHRINK_EMERALD_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "beam_shrink_emerald",
    vfx_mode: 2,
    primary_rgb: [0.04, 0.88, 0.30],
    rim_rgb: [0.44, 1.0, 0.56],
    opacity: 0.88,
    emission_boost: 1.75,
    scroll_speed_hz: 5.8,
    pattern_scale: 7.5,
    wobble_amp_m: 0.006,
    fresnel_power: 1.9,
};

const BEAM_PSI_MAGENTA_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "beam_psi_magenta",
    vfx_mode: 2,
    primary_rgb: [0.88, 0.10, 0.82],
    rim_rgb: [1.0, 0.52, 0.96],
    opacity: 0.84,
    emission_boost: 1.70,
    scroll_speed_hz: 4.6,
    pattern_scale: 6.5,
    wobble_amp_m: 0.010,
    fresnel_power: 2.0,
};

const BEAM_SCANNER_CRIMSON_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "beam_scanner_crimson",
    vfx_mode: 2,
    primary_rgb: [1.0, 0.05, 0.08],
    rim_rgb: [1.0, 0.40, 0.28],
    opacity: 0.86,
    emission_boost: 1.75,
    scroll_speed_hz: 7.2,
    pattern_scale: 10.0,
    wobble_amp_m: 0.0,
    fresnel_power: 2.2,
};

const BEAM_LIGHTNING_CYAN_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "beam_lightning_cyan",
    vfx_mode: 2,
    primary_rgb: [0.08, 0.78, 1.0],
    rim_rgb: [0.64, 0.96, 1.0],
    opacity: 0.92,
    emission_boost: 2.05,
    scroll_speed_hz: 9.5,
    pattern_scale: 9.0,
    wobble_amp_m: 0.022,
    fresnel_power: 1.6,
};

const CONE_WIND_WHITE_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "cone_wind_white",
    vfx_mode: 3,
    primary_rgb: [0.34, 0.78, 0.98],
    rim_rgb: [0.84, 0.97, 1.0],
    opacity: 0.68,
    emission_boost: 1.30,
    scroll_speed_hz: 6.4,
    pattern_scale: 6.0,
    wobble_amp_m: 0.014,
    fresnel_power: 1.9,
};

const CONE_CRYO_FROST_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "cone_cryo_frost",
    vfx_mode: 3,
    primary_rgb: [0.22, 0.78, 1.0],
    rim_rgb: [0.76, 0.96, 1.0],
    opacity: 0.68,
    emission_boost: 1.60,
    scroll_speed_hz: 5.2,
    pattern_scale: 7.0,
    wobble_amp_m: 0.012,
    fresnel_power: 2.0,
};

const CONE_UFO_GREEN_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "cone_ufo_green",
    vfx_mode: 3,
    primary_rgb: [0.16, 0.96, 0.34],
    rim_rgb: [0.68, 1.0, 0.62],
    opacity: 0.68,
    emission_boost: 1.95,
    scroll_speed_hz: 4.2,
    pattern_scale: 6.0,
    wobble_amp_m: 0.008,
    fresnel_power: 1.8,
};

const CONE_TORNADO_SWIRL_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "cone_tornado_swirl",
    vfx_mode: 3,
    primary_rgb: [0.36, 0.74, 0.96],
    rim_rgb: [0.82, 0.96, 1.0],
    opacity: 0.66,
    emission_boost: 1.45,
    scroll_speed_hz: 7.8,
    pattern_scale: 6.0,
    wobble_amp_m: 0.020,
    fresnel_power: 1.8,
};

const CONE_TUBA_GOLD_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "cone_tuba_gold",
    vfx_mode: 3,
    primary_rgb: [1.0, 0.64, 0.08],
    rim_rgb: [1.0, 0.88, 0.44],
    opacity: 0.68,
    emission_boost: 1.70,
    scroll_speed_hz: 6.8,
    pattern_scale: 8.0,
    wobble_amp_m: 0.016,
    fresnel_power: 1.9,
};

const RING_GOLD_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "ring_gold",
    vfx_mode: 4,
    primary_rgb: [1.0, 0.64, 0.06],
    rim_rgb: [1.0, 0.88, 0.34],
    opacity: 0.84,
    emission_boost: 1.62,
    scroll_speed_hz: 4.2,
    pattern_scale: 6.0,
    wobble_amp_m: 0.008,
    fresnel_power: 1.8,
};

const RING_CYAN_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "ring_cyan",
    vfx_mode: 4,
    primary_rgb: [0.04, 0.68, 0.96],
    rim_rgb: [0.38, 0.94, 1.0],
    opacity: 0.84,
    emission_boost: 1.62,
    scroll_speed_hz: 4.8,
    pattern_scale: 6.0,
    wobble_amp_m: 0.008,
    fresnel_power: 1.8,
};

const RING_RED_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "ring_red",
    vfx_mode: 4,
    primary_rgb: [1.0, 0.14, 0.08],
    rim_rgb: [1.0, 0.56, 0.22],
    opacity: 0.86,
    emission_boost: 1.72,
    scroll_speed_hz: 5.2,
    pattern_scale: 6.0,
    wobble_amp_m: 0.010,
    fresnel_power: 1.8,
};

const RING_PURPLE_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "ring_purple",
    vfx_mode: 4,
    primary_rgb: [0.58, 0.14, 0.96],
    rim_rgb: [0.88, 0.52, 1.0],
    opacity: 0.84,
    emission_boost: 1.65,
    scroll_speed_hz: 4.4,
    pattern_scale: 6.0,
    wobble_amp_m: 0.008,
    fresnel_power: 1.8,
};

const RING_LIME_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "ring_lime",
    vfx_mode: 4,
    primary_rgb: [0.22, 0.92, 0.14],
    rim_rgb: [0.64, 1.0, 0.36],
    opacity: 0.84,
    emission_boost: 1.58,
    scroll_speed_hz: 4.6,
    pattern_scale: 6.0,
    wobble_amp_m: 0.008,
    fresnel_power: 1.8,
};

const RING_DISCO_RAINBOW_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "ring_disco_rainbow",
    vfx_mode: 4,
    primary_rgb: [1.0, 0.12, 0.72],
    rim_rgb: [0.16, 0.92, 1.0],
    opacity: 0.86,
    emission_boost: 1.68,
    scroll_speed_hz: 5.6,
    pattern_scale: 10.0,
    wobble_amp_m: 0.006,
    fresnel_power: 1.7,
};

const PORTAL_ORANGE_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "portal_orange",
    vfx_mode: 4,
    primary_rgb: [1.0, 0.26, 0.02],
    rim_rgb: [1.0, 0.68, 0.14],
    opacity: 0.90,
    emission_boost: 1.80,
    scroll_speed_hz: 5.0,
    pattern_scale: 8.0,
    wobble_amp_m: 0.010,
    fresnel_power: 1.6,
};

const PORTAL_TEAL_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "portal_teal",
    vfx_mode: 4,
    primary_rgb: [0.02, 0.56, 0.88],
    rim_rgb: [0.28, 0.92, 1.0],
    opacity: 0.90,
    emission_boost: 1.75,
    scroll_speed_hz: 5.0,
    pattern_scale: 8.0,
    wobble_amp_m: 0.010,
    fresnel_power: 1.6,
};

const WALL_HARD_LIGHT_CYAN_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "wall_hard_light_cyan",
    vfx_mode: 5,
    primary_rgb: [0.04, 0.68, 0.96],
    rim_rgb: [0.46, 0.96, 1.0],
    opacity: 0.70,
    emission_boost: 1.65,
    scroll_speed_hz: 3.8,
    pattern_scale: 8.0,
    wobble_amp_m: 0.0,
    fresnel_power: 2.0,
};

const WALL_MIME_SHIMMER_SPEC: AbilityVfxPresetSpec = AbilityVfxPresetSpec {
    name: "wall_mime_shimmer",
    vfx_mode: 5,
    primary_rgb: [0.34, 0.78, 0.98],
    rim_rgb: [0.74, 0.96, 1.0],
    opacity: 0.42,
    emission_boost: 1.38,
    scroll_speed_hz: 2.4,
    pattern_scale: 10.0,
    wobble_amp_m: 0.0,
    fresnel_power: 2.4,
};

/// Complete canonical table of all 29 `ability_vfx.gdshader` preset specifications.
pub const ABILITY_VFX_PRESET_SPECS: &[AbilityVfxPresetSpec] = &[
    DOME_ZERO_G_CYAN_SPEC,
    DOME_TIME_FREEZE_VIOLET_SPEC,
    DOME_HAMSTER_ENERGY_SPEC,
    DOME_KATAMARI_PINK_SPEC,
    DOME_VOID_DARK_SPEC,
    DOME_SOAP_IRIDESCENT_SPEC,
    DOME_STINK_LIME_SPEC,
    DOME_HORIZON_VIOLET_SPEC,
    DOME_BUBBLE_WRAP_SPEC,
    BEAM_LASER_RUBY_SPEC,
    BEAM_SHRINK_EMERALD_SPEC,
    BEAM_PSI_MAGENTA_SPEC,
    BEAM_SCANNER_CRIMSON_SPEC,
    BEAM_LIGHTNING_CYAN_SPEC,
    CONE_WIND_WHITE_SPEC,
    CONE_CRYO_FROST_SPEC,
    CONE_UFO_GREEN_SPEC,
    CONE_TORNADO_SWIRL_SPEC,
    CONE_TUBA_GOLD_SPEC,
    RING_GOLD_SPEC,
    RING_CYAN_SPEC,
    RING_RED_SPEC,
    RING_PURPLE_SPEC,
    RING_LIME_SPEC,
    RING_DISCO_RAINBOW_SPEC,
    PORTAL_ORANGE_SPEC,
    PORTAL_TEAL_SPEC,
    WALL_HARD_LIGHT_CYAN_SPEC,
    WALL_MIME_SHIMMER_SPEC,
];

/// Validate a pure-Rust `AbilityVfxPresetSpec` against `ability_vfx.gdshader` uniform limits.
pub fn validate_preset_spec(spec: &AbilityVfxPresetSpec) -> Result<(), String> {
    if spec.name.is_empty() {
        return Err("preset name must not be empty".to_string());
    }
    if !(ABILITY_VFX_MODE_MIN..=ABILITY_VFX_MODE_MAX).contains(&spec.vfx_mode) {
        return Err(format!(
            "{}: vfx_mode {} outside {ABILITY_VFX_MODE_MIN}..={ABILITY_VFX_MODE_MAX}",
            spec.name, spec.vfx_mode
        ));
    }
    for (label, rgb) in [("primary_rgb", spec.primary_rgb), ("rim_rgb", spec.rim_rgb)] {
        for ch in rgb {
            if !ch.is_finite() || !(0.0..=1.0).contains(&ch) {
                return Err(format!(
                    "{}: {label} channel {ch} outside 0.0..=1.0",
                    spec.name
                ));
            }
        }
    }
    let checks = [
        ("opacity", spec.opacity, 0.0, 1.0),
        ("emission_boost", spec.emission_boost, 0.5, 4.0),
        ("scroll_speed_hz", spec.scroll_speed_hz, 0.0, 12.0),
        ("pattern_scale", spec.pattern_scale, 1.0, 24.0),
        ("wobble_amp_m", spec.wobble_amp_m, 0.0, 0.12),
        ("fresnel_power", spec.fresnel_power, 0.5, 5.0),
    ];
    for (field, val, min_v, max_v) in checks {
        if !val.is_finite() || !(min_v..=max_v).contains(&val) {
            return Err(format!(
                "{}: {field} ({val}) outside {min_v}..={max_v}",
                spec.name
            ));
        }
    }
    Ok(())
}

/// Shared, zero-allocation palette of pre-built animated Forward+ `ShaderMaterial` presets
/// consumed by both the live 3D island (`AbilityWorldVfx`, `WorldVfxJuice`, `HudController`)
/// and the Wardrobe 3D Preview Studio.
#[derive(Clone)]
pub struct VfxShaderPalette {
    // Domes (Mode 0 & Mode 1)
    pub dome_zero_g_cyan: Gd<ShaderMaterial>,
    pub dome_time_freeze_violet: Gd<ShaderMaterial>,
    pub dome_hamster_energy: Gd<ShaderMaterial>,
    pub dome_katamari_pink: Gd<ShaderMaterial>,
    pub dome_void_dark: Gd<ShaderMaterial>,
    pub dome_soap_iridescent: Gd<ShaderMaterial>,
    pub dome_stink_lime: Gd<ShaderMaterial>,
    pub dome_horizon_violet: Gd<ShaderMaterial>,
    pub dome_bubble_wrap: Gd<ShaderMaterial>,
    // Beams (Mode 2)
    pub beam_laser_ruby: Gd<ShaderMaterial>,
    pub beam_shrink_emerald: Gd<ShaderMaterial>,
    pub beam_psi_magenta: Gd<ShaderMaterial>,
    pub beam_scanner_crimson: Gd<ShaderMaterial>,
    pub beam_lightning_cyan: Gd<ShaderMaterial>,
    // Cones (Mode 3)
    pub cone_wind_white: Gd<ShaderMaterial>,
    pub cone_cryo_frost: Gd<ShaderMaterial>,
    pub cone_ufo_green: Gd<ShaderMaterial>,
    pub cone_tornado_swirl: Gd<ShaderMaterial>,
    pub cone_tuba_gold: Gd<ShaderMaterial>,
    // Rings & Portals (Mode 4)
    pub ring_gold: Gd<ShaderMaterial>,
    pub ring_cyan: Gd<ShaderMaterial>,
    pub ring_red: Gd<ShaderMaterial>,
    pub ring_purple: Gd<ShaderMaterial>,
    pub ring_lime: Gd<ShaderMaterial>,
    pub ring_disco_rainbow: Gd<ShaderMaterial>,
    pub portal_orange: Gd<ShaderMaterial>,
    pub portal_teal: Gd<ShaderMaterial>,
    // Walls (Mode 5)
    pub wall_hard_light_cyan: Gd<ShaderMaterial>,
    pub wall_mime_shimmer: Gd<ShaderMaterial>,
    // MultiMesh particles (`vfx_particle.gdshader`)
    pub particle_glow: Gd<ShaderMaterial>,
    // Full-screen HUD overlay (`screen_fx.gdshader`)
    pub screen_fx: Gd<ShaderMaterial>,
}

impl VfxShaderPalette {
    /// Load all 3 canonical VFX shaders once via `ResourceLoader` and build every preset.
    ///
    /// Never panics across GDExtension FFI: if a shader is missing or invalid (e.g. broken path),
    /// an error is logged via `godot_error!` and empty fallback `ShaderMaterial`s are returned.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let ability_shader = load_shader_checked(ABILITY_VFX_SHADER_PATH);
        let particle_shader = load_shader_checked(VFX_PARTICLE_SHADER_PATH);
        let screen_fx_shader = load_shader_checked(SCREEN_FX_SHADER_PATH);
        let ab = ability_shader.as_ref();

        Self {
            dome_zero_g_cyan: build_ability_material(ab, &DOME_ZERO_G_CYAN_SPEC),
            dome_time_freeze_violet: build_ability_material(ab, &DOME_TIME_FREEZE_VIOLET_SPEC),
            dome_hamster_energy: build_ability_material(ab, &DOME_HAMSTER_ENERGY_SPEC),
            dome_katamari_pink: build_ability_material(ab, &DOME_KATAMARI_PINK_SPEC),
            dome_void_dark: build_ability_material(ab, &DOME_VOID_DARK_SPEC),
            dome_soap_iridescent: build_ability_material(ab, &DOME_SOAP_IRIDESCENT_SPEC),
            dome_stink_lime: build_ability_material(ab, &DOME_STINK_LIME_SPEC),
            dome_horizon_violet: build_ability_material(ab, &DOME_HORIZON_VIOLET_SPEC),
            dome_bubble_wrap: build_ability_material(ab, &DOME_BUBBLE_WRAP_SPEC),
            beam_laser_ruby: build_ability_material(ab, &BEAM_LASER_RUBY_SPEC),
            beam_shrink_emerald: build_ability_material(ab, &BEAM_SHRINK_EMERALD_SPEC),
            beam_psi_magenta: build_ability_material(ab, &BEAM_PSI_MAGENTA_SPEC),
            beam_scanner_crimson: build_ability_material(ab, &BEAM_SCANNER_CRIMSON_SPEC),
            beam_lightning_cyan: build_ability_material(ab, &BEAM_LIGHTNING_CYAN_SPEC),
            cone_wind_white: build_ability_material(ab, &CONE_WIND_WHITE_SPEC),
            cone_cryo_frost: build_ability_material(ab, &CONE_CRYO_FROST_SPEC),
            cone_ufo_green: build_ability_material(ab, &CONE_UFO_GREEN_SPEC),
            cone_tornado_swirl: build_ability_material(ab, &CONE_TORNADO_SWIRL_SPEC),
            cone_tuba_gold: build_ability_material(ab, &CONE_TUBA_GOLD_SPEC),
            ring_gold: build_ability_material(ab, &RING_GOLD_SPEC),
            ring_cyan: build_ability_material(ab, &RING_CYAN_SPEC),
            ring_red: build_ability_material(ab, &RING_RED_SPEC),
            ring_purple: build_ability_material(ab, &RING_PURPLE_SPEC),
            ring_lime: build_ability_material(ab, &RING_LIME_SPEC),
            ring_disco_rainbow: build_ability_material(ab, &RING_DISCO_RAINBOW_SPEC),
            portal_orange: build_ability_material(ab, &PORTAL_ORANGE_SPEC),
            portal_teal: build_ability_material(ab, &PORTAL_TEAL_SPEC),
            wall_hard_light_cyan: build_ability_material(ab, &WALL_HARD_LIGHT_CYAN_SPEC),
            wall_mime_shimmer: build_ability_material(ab, &WALL_MIME_SHIMMER_SPEC),
            particle_glow: build_particle_material(particle_shader.as_ref()),
            screen_fx: build_screen_fx_material(screen_fx_shader.as_ref()),
        }
    }

    /// Return one representative spatial `Material` per `ability_vfx.gdshader` mode (`0..=5`)
    /// plus `particle_glow` (`vfx_particle.gdshader`) for `spawn_shader_prewarm_cluster`.
    ///
    /// Note: `screen_fx` uses `shader_type canvas_item` and must be attached to a 2D `CanvasItem`
    /// (such as the HUD overlay `ColorRect`), not a 3D `MeshInstance3D` prewarm mesh.
    pub fn materials_for_prewarm(&self) -> Vec<Gd<Material>> {
        vec![
            self.dome_zero_g_cyan.clone().upcast(),
            self.dome_soap_iridescent.clone().upcast(),
            self.beam_laser_ruby.clone().upcast(),
            self.cone_tornado_swirl.clone().upcast(),
            self.portal_orange.clone().upcast(),
            self.wall_hard_light_cyan.clone().upcast(),
            self.particle_glow.clone().upcast(),
        ]
    }
}

/// Recursively override the material on `node` (if it is a `MeshInstance3D`) and every
/// `MeshInstance3D` descendant in its subtree.
pub fn apply_material_recursive(node: &mut Gd<Node3D>, mat: &Gd<Material>) {
    if !node.is_instance_valid() {
        return;
    }
    let mut root_node = node.clone().upcast::<Node>();
    apply_material_node(&mut root_node, mat);
}

fn apply_material_node(node: &mut Gd<Node>, mat: &Gd<Material>) {
    if !node.is_instance_valid() {
        return;
    }
    if let Ok(mut mesh_inst) = node.clone().try_cast::<MeshInstance3D>() {
        mesh_inst.set_material_override(mat);
    }
    let child_count = node.get_child_count();
    for idx in 0..child_count {
        if let Some(mut child) = node.get_child(idx) {
            apply_material_node(&mut child, mat);
        }
    }
}

fn load_shader_checked(path: &str) -> Option<Gd<Shader>> {
    let mut loader = ResourceLoader::singleton();
    if !loader.exists(path) {
        godot_error!(
            "VfxShaderPalette: shader '{path}' does not exist; using empty fallback material"
        );
        return None;
    }
    match loader
        .load(path)
        .and_then(|res| res.try_cast::<Shader>().ok())
    {
        Some(shader) => Some(shader),
        None => {
            godot_error!(
                "VfxShaderPalette: resource '{path}' failed to load as Shader; using empty fallback material"
            );
            None
        }
    }
}

fn build_ability_material(
    shader: Option<&Gd<Shader>>,
    spec: &AbilityVfxPresetSpec,
) -> Gd<ShaderMaterial> {
    let mut mat = ShaderMaterial::new_gd();
    if let Some(sh) = shader {
        mat.set_shader(sh);
    }
    mat.set_shader_parameter("vfx_mode", &spec.vfx_mode.to_variant());
    mat.set_shader_parameter(
        "primary_color",
        &Color::from_rgb(
            spec.primary_rgb[0],
            spec.primary_rgb[1],
            spec.primary_rgb[2],
        )
        .to_variant(),
    );
    mat.set_shader_parameter(
        "rim_color",
        &Color::from_rgb(spec.rim_rgb[0], spec.rim_rgb[1], spec.rim_rgb[2]).to_variant(),
    );
    mat.set_shader_parameter("opacity", &spec.opacity.to_variant());
    mat.set_shader_parameter("emission_boost", &spec.emission_boost.to_variant());
    mat.set_shader_parameter("scroll_speed", &spec.scroll_speed_hz.to_variant());
    mat.set_shader_parameter("pattern_scale", &spec.pattern_scale.to_variant());
    mat.set_shader_parameter("wobble_amp", &spec.wobble_amp_m.to_variant());
    mat.set_shader_parameter("fresnel_power", &spec.fresnel_power.to_variant());
    mat
}

fn build_particle_material(shader: Option<&Gd<Shader>>) -> Gd<ShaderMaterial> {
    let mut mat = ShaderMaterial::new_gd();
    if let Some(sh) = shader {
        mat.set_shader(sh);
    }
    mat.set_shader_parameter("default_glow", &PARTICLE_DEFAULT_GLOW_MULT.to_variant());
    mat.set_shader_parameter("edge_softness", &PARTICLE_EDGE_SOFTNESS.to_variant());
    mat.set_shader_parameter(
        "hot_core_strength",
        &PARTICLE_HOT_CORE_STRENGTH.to_variant(),
    );
    mat
}

fn build_screen_fx_material(shader: Option<&Gd<Shader>>) -> Gd<ShaderMaterial> {
    let mut mat = ShaderMaterial::new_gd();
    if let Some(sh) = shader {
        mat.set_shader(sh);
    }
    mat.set_shader_parameter("time_mode", &0_i32.to_variant());
    mat.set_shader_parameter("speed_lines", &0.0_f32.to_variant());
    mat.set_shader_parameter("flash_strength", &0.0_f32.to_variant());
    mat.set_shader_parameter(
        "flash_color",
        &Color::from_rgb(
            SCREEN_FX_DEFAULT_FLASH_RGB[0],
            SCREEN_FX_DEFAULT_FLASH_RGB[1],
            SCREEN_FX_DEFAULT_FLASH_RGB[2],
        )
        .to_variant(),
    );
    mat.set_shader_parameter("ripple_progress", &0.0_f32.to_variant());
    mat.set_shader_parameter("fx_time", &0.0_f32.to_variant());
    mat
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::fs;
    use std::path::PathBuf;

    fn godot_res_to_disk(res_path: &str) -> PathBuf {
        let rel = res_path
            .strip_prefix("res://")
            .expect("shader path must start with res://");
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("rust crate has repo root parent")
            .join("godot")
            .join(rel)
    }

    #[test]
    fn vfx_shader_files_exist_with_explicit_render_mode_and_uniforms() {
        let ability_src = fs::read_to_string(godot_res_to_disk(ABILITY_VFX_SHADER_PATH))
            .expect("ability_vfx.gdshader must exist on disk");
        assert!(ability_src.contains("shader_type spatial;"));
        assert!(
            ability_src
                .contains("render_mode blend_mix, depth_draw_never, cull_disabled, unshaded;")
        );
        for uniform in [
            "uniform int vfx_mode",
            "uniform vec3 primary_color",
            "uniform vec3 rim_color",
            "uniform float opacity",
            "uniform float emission_boost",
            "uniform float scroll_speed",
            "uniform float pattern_scale",
            "uniform float wobble_amp",
            "uniform float fresnel_power",
        ] {
            assert!(
                ability_src.contains(uniform),
                "ability_vfx.gdshader missing '{uniform}'"
            );
        }

        let particle_src = fs::read_to_string(godot_res_to_disk(VFX_PARTICLE_SHADER_PATH))
            .expect("vfx_particle.gdshader must exist on disk");
        assert!(particle_src.contains("shader_type spatial;"));
        assert!(
            particle_src
                .contains("render_mode blend_mix, depth_draw_never, cull_disabled, unshaded;")
        );
        assert!(particle_src.contains("INSTANCE_CUSTOM"));
        assert!(particle_src.contains("COLOR"));

        let screen_src = fs::read_to_string(godot_res_to_disk(SCREEN_FX_SHADER_PATH))
            .expect("screen_fx.gdshader must exist on disk");
        assert!(screen_src.contains("shader_type canvas_item;"));
        assert!(screen_src.contains("render_mode blend_mix, unshaded;"));
        assert!(screen_src.contains("COLOR = vec4(0.0);"));
        for uniform in [
            "uniform int time_mode",
            "uniform float speed_lines",
            "uniform float flash_strength",
            "uniform vec3 flash_color",
            "uniform float ripple_progress",
            "uniform float fx_time",
        ] {
            assert!(
                screen_src.contains(uniform),
                "screen_fx.gdshader missing '{uniform}'"
            );
        }
    }

    #[test]
    fn all_ability_vfx_preset_specs_are_finite_unique_and_cover_all_modes() {
        assert_eq!(ABILITY_VFX_PRESET_SPECS.len(), 29);

        let mut names = HashSet::new();
        let mut modes_seen = [false; 6];
        for spec in ABILITY_VFX_PRESET_SPECS {
            validate_preset_spec(spec).unwrap_or_else(|err| panic!("{err}"));
            assert!(
                names.insert(spec.name),
                "duplicate preset spec name '{}'",
                spec.name
            );
            modes_seen[spec.vfx_mode as usize] = true;
        }

        for (mode, seen) in modes_seen.iter().enumerate() {
            assert!(seen, "ability_vfx mode {mode} has no preset spec");
        }
    }
}
