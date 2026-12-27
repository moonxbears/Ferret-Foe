//! Canonical zero-allocation world VFX juice engine (`WorldVfxJuice`) and pure-Rust
//! multi-style particle physics (`ParticleStyle`, `step_styled_particle`).
//!
//! Combines a 512-cap `MultiMeshInstance3D` particle pool (`vfx_particle.gdshader`),
//! 4 pooled dynamic `OmniLight3D` bounce flashes, 3 pooled counter-expanding double-ring
//! impact shockwaves with optional vertical flash pillars, 6 pooled jagged 3-segment 3D
//! lightning arcs, 8 pooled glowing speed-afterimage streaks, micro-hitstop timing, and
//! screen-FX flash/ripple pulse state.
//!
//! Pure-Rust kinematic, zigzag, rollover, hitstop, and screen-FX functions live at module
//! scope so core logic tests directly under `cargo test`; [`WorldVfxJuice`] is a thin
//! GDExtension bridge using strictly pre-cached [`MeshCache`], [`MaterialPalette`], and
//! [`VfxShaderPalette`] resources (zero runtime heap/node/material allocations, panic-free FFI).

use crate::game::vfx_shaders::VfxShaderPalette;
use crate::player::gear::catalog::{GEAR_CATALOG, GearKind, GearSlot};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, MeshInstance3D, MultiMesh, MultiMeshInstance3D, Node3D, OmniLight3D, ShaderMaterial,
};
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Fixed capacity of the pooled world `MultiMeshInstance3D` particle emitter.
pub const WORLD_PARTICLE_POOL_CAP: usize = 512;
/// Fixed capacity of pooled dynamic `OmniLight3D` impact bounce flashes.
pub const DYNAMIC_LIGHT_POOL_CAP: usize = 4;
/// Fixed capacity of pooled double-ring impact shockwaves (+ optional flash pillar).
pub const SHOCKWAVE_POOL_CAP: usize = 3;
/// Fixed capacity of pooled 3-segment jagged electric lightning arcs.
pub const LIGHTNING_ARC_POOL_CAP: usize = 6;
/// Number of cylinder segments forming each jagged 3D lightning bolt.
pub const LIGHTNING_SEGMENT_COUNT: usize = 3;
/// Fixed capacity of pooled glowing speed-afterimage dash ghosts/streaks.
pub const AFTERIMAGE_POOL_CAP: usize = 8;
/// Maximum allowed micro-hitstop duration in seconds (`~4` frames at `60 Hz`).
pub const HITSTOP_MAX_SECS: f32 = 0.065;

/// Color slot indices matching `VfxShaderPalette` ring & streak presets (`0..6`).
pub const VFX_COLOR_SLOT_GOLD: usize = 0;
pub const VFX_COLOR_SLOT_CYAN: usize = 1;
pub const VFX_COLOR_SLOT_RED: usize = 2;
pub const VFX_COLOR_SLOT_PURPLE: usize = 3;
pub const VFX_COLOR_SLOT_LIME: usize = 4;
pub const VFX_COLOR_SLOT_DISCO: usize = 5;

const VFX_COLOR_SLOT_COUNT: usize = 6;

const SPARK_GRAVITY_MPS2: f32 = 11.5;
const SPARK_DRAG_PER_SEC: f32 = 4.6;
const SPARK_LIFE_MIN_SECS: f32 = 0.36;
const SPARK_LIFE_MAX_SECS: f32 = 0.60;

const CONFETTI_GRAVITY_MPS2: f32 = 2.4;
const CONFETTI_DRAG_PER_SEC: f32 = 2.8;
const CONFETTI_FLUTTER_FREQ_RAD_S: f32 = 9.2;
const CONFETTI_FLUTTER_AMP_MPS: f32 = 1.65;
const CONFETTI_LIFE_MIN_SECS: f32 = 1.45;
const CONFETTI_LIFE_MAX_SECS: f32 = 2.15;

const SMOKE_GRAVITY_MPS2: f32 = -1.8;
const SMOKE_DRAG_PER_SEC: f32 = 2.6;
const SMOKE_SWAY_AMP_MPS: f32 = 0.45;
const SMOKE_END_SCALE_MULT: f32 = 2.2;
const SMOKE_LIFE_MIN_SECS: f32 = 0.85;
const SMOKE_LIFE_MAX_SECS: f32 = 1.25;

const FLOATING_GLOW_DRAG_PER_SEC: f32 = 1.6;
const FLOATING_GLOW_SWIRL_FREQ_RAD_S: f32 = 5.8;
const FLOATING_GLOW_SWIRL_AMP_MPS: f32 = 0.85;
const FLOATING_GLOW_RISE_MPS: f32 = 1.15;
const FLOATING_GLOW_LIFE_MIN_SECS: f32 = 1.05;
const FLOATING_GLOW_LIFE_MAX_SECS: f32 = 1.55;

const SPLASH_GRAVITY_MPS2: f32 = 16.0;
const SPLASH_DRAG_PER_SEC: f32 = 0.65;
const SPLASH_LIFE_MIN_SECS: f32 = 0.50;
const SPLASH_LIFE_MAX_SECS: f32 = 0.78;

const GLOW_MIN_MULT: f32 = 0.8;
const GLOW_MAX_MULT: f32 = 3.5;

const LIGHT_ATTENUATION: f32 = 1.4;
const LIGHT_MIN_ENERGY: f32 = 0.1;
const LIGHT_MAX_ENERGY: f32 = 14.0;
const LIGHT_MIN_RANGE_M: f32 = 1.0;
const LIGHT_MAX_RANGE_M: f32 = 36.0;
const LIGHT_MIN_DURATION_SECS: f32 = 0.05;
const LIGHT_MAX_DURATION_SECS: f32 = 2.5;

const SHOCKWAVE_MIN_RADIUS_M: f32 = 0.8;
const SHOCKWAVE_MAX_RADIUS_M: f32 = 28.0;
const SHOCKWAVE_MIN_DURATION_SECS: f32 = 0.12;
const SHOCKWAVE_MAX_DURATION_SECS: f32 = 2.0;

const LIGHTNING_MIN_DURATION_SECS: f32 = 0.08;
const LIGHTNING_MAX_DURATION_SECS: f32 = 1.2;
const LIGHTNING_STROBE_INTERVAL_SECS: f32 = 0.045;
const LIGHTNING_BASE_THICKNESS_M: f32 = 0.11;
const LIGHTNING_FLASH_ENERGY: f32 = 5.5;
const LIGHTNING_FLASH_RANGE_M: f32 = 9.5;
const LIGHTNING_FLASH_RGB: [f32; 3] = [0.32, 0.94, 1.0];

const AFTERIMAGE_MIN_DURATION_SECS: f32 = 0.10;
const AFTERIMAGE_MAX_DURATION_SECS: f32 = 1.2;
const AFTERIMAGE_DRIFT_BACK_MPS: f32 = 0.65;

const SCREEN_FLASH_DECAY_PER_SEC: f32 = 5.5;
const SCREEN_FLASH_SETTLE_EPS: f32 = 0.004;
const SCREEN_RIPPLE_SPEED_PER_SEC: f32 = 1.85;
const SCREEN_RIPPLE_INITIAL_PROGRESS: f32 = 0.005;

const CONFETTI_RAINBOW_RGB: [[f32; 3]; 8] = [
    [1.00, 0.22, 0.34], // Party berry red
    [1.00, 0.64, 0.12], // Tangerine gold
    [1.00, 0.92, 0.18], // Sunburst yellow
    [0.24, 0.92, 0.42], // Emerald mint
    [0.18, 0.88, 1.00], // Sky cyan
    [0.36, 0.48, 1.00], // Cobalt blue
    [0.86, 0.32, 1.00], // Vivid violet
    [1.00, 0.44, 0.84], // Bubblegum pink
];

const FLAMINGO_FEATHER_RGB: [[f32; 3]; 3] = [
    [1.00, 0.42, 0.68], // Bright flamingo pink
    [1.00, 0.62, 0.80], // Soft blush plume
    [0.98, 0.28, 0.56], // Deep coral feather
];

// Canonical story VFX burst budgets (strictly bounded inside `WORLD_PARTICLE_POOL_CAP = 512`).
const FOGHORN_SMOKE_COUNT: usize = 18;
const FOGHORN_SHOCKWAVE_RADIUS_M: f32 = 7.0;
const FOGHORN_SHOCKWAVE_SECS: f32 = 0.45;
const CLOCHE_SMOKE_COUNT: usize = 14;
const CLOCHE_CONFETTI_COUNT: usize = 28;
const CLOCHE_LIGHT_ENERGY: f32 = 4.5;
const CLOCHE_LIGHT_RANGE_M: f32 = 12.0;
const CLOCHE_LIGHT_SECS: f32 = 0.25;
const DECIBEL_SPARK_COUNT: usize = 22;
const DECIBEL_SHOCKWAVE_RADIUS_M: f32 = 9.5;
const DECIBEL_SHOCKWAVE_SECS: f32 = 0.50;
const VENT_DUMP_CONFETTI_COUNT: usize = 96;
const VENT_DUMP_SMOKE_COUNT: usize = 48;
const VENT_DUMP_FEATHER_COUNT: usize = 32;
const DESK_DRAWER_SMOKE_COUNT: usize = 12;
const DESK_DRAWER_GLOW_COUNT: usize = 8;
const TROPHY_LAUNCH_GLOW_COUNT: usize = 14;
const TROPHY_LAUNCH_CONFETTI_COUNT: usize = 10;
const STORY_FINALE_HITSTOP_SECS: f32 = 0.055;
const STORY_FINALE_FLASH_STRENGTH: f32 = 0.75;
const STORY_FINALE_SHOCKWAVE_RADIUS_M: f32 = 24.0;
const STORY_FINALE_SHOCKWAVE_SECS: f32 = 0.90;
const STORY_FINALE_LIGHT_ENERGY: f32 = 12.0;
const STORY_FINALE_LIGHT_RANGE_M: f32 = 32.0;
const STORY_FINALE_LIGHT_SECS: f32 = 0.55;
const STORY_FINALE_CONFETTI_COUNT: usize = 120;
const STORY_FINALE_GLOW_COUNT: usize = 40;

/// Visual and kinematic behavior profile for pooled world VFX particles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleStyle {
    /// High-drag velocity-stretched spark with bright HDR glow.
    Spark,
    /// Low-gravity (`2.4 m/s^2`) fluttering flat confetti chip with vivid 3D tumble.
    Confetti,
    /// Rising buoyant puff (`-1.8 m/s^2`) expanding `2.2x` as it softly fades out.
    Smoke,
    /// Zero-gravity upward helical glowing orb with pulsing HDR radiance.
    FloatingGlow,
    /// Brisk ballistic arc droplet (`16.0 m/s^2`) stretched along its flight vector.
    Splash,
}

impl ParticleStyle {
    #[inline]
    const fn shader_id(self) -> f32 {
        match self {
            ParticleStyle::Spark => 0.0,
            ParticleStyle::Confetti => 0.25,
            ParticleStyle::Smoke => 0.50,
            ParticleStyle::FloatingGlow => 0.75,
            ParticleStyle::Splash => 1.0,
        }
    }

    #[inline]
    const fn lifetime_range_secs(self) -> (f32, f32) {
        match self {
            ParticleStyle::Spark => (SPARK_LIFE_MIN_SECS, SPARK_LIFE_MAX_SECS),
            ParticleStyle::Confetti => (CONFETTI_LIFE_MIN_SECS, CONFETTI_LIFE_MAX_SECS),
            ParticleStyle::Smoke => (SMOKE_LIFE_MIN_SECS, SMOKE_LIFE_MAX_SECS),
            ParticleStyle::FloatingGlow => {
                (FLOATING_GLOW_LIFE_MIN_SECS, FLOATING_GLOW_LIFE_MAX_SECS)
            }
            ParticleStyle::Splash => (SPLASH_LIFE_MIN_SECS, SPLASH_LIFE_MAX_SECS),
        }
    }
}

/// Pure-Rust kinematic state for a single pooled world VFX particle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyledParticleState {
    pub style: ParticleStyle,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub color_rgba: [f32; 4],
    pub base_size_m: f32,
    pub age_secs: f32,
    pub max_life_secs: f32,
    pub glow: f32,
    pub phase_rad: f32,
}

/// Pure-Rust visual transform/shading output produced by [`step_styled_particle`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyledParticleVisual {
    pub alive: bool,
    /// Right-handed `3x3` basis columns `[col_x, col_y, col_z]` including orientation and scale.
    pub basis_cols: [[f32; 3]; 3],
    pub alpha_scale: f32,
    pub glow_mult: f32,
}

/// Pure-Rust physics and visual transform integrator for one [`StyledParticleState`].
pub fn step_styled_particle(state: &mut StyledParticleState, dt: f32) -> StyledParticleVisual {
    let dt_safe = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
    if !state.max_life_secs.is_finite() || state.max_life_secs <= 0.0 || !state.age_secs.is_finite()
    {
        return dead_particle_visual();
    }
    state.age_secs += dt_safe;
    if state.age_secs >= state.max_life_secs {
        return dead_particle_visual();
    }

    let age_frac = (state.age_secs / state.max_life_secs).clamp(0.0, 1.0);
    let life_frac = (1.0 - age_frac).clamp(0.0, 1.0);
    let base_size = if state.base_size_m.is_finite() {
        state.base_size_m.max(0.01)
    } else {
        0.12
    };
    let base_glow = if state.glow.is_finite() {
        state.glow.max(GLOW_MIN_MULT)
    } else {
        1.2
    };

    match state.style {
        ParticleStyle::Spark => {
            let drag = (-SPARK_DRAG_PER_SEC * dt_safe).exp();
            state.vel[0] *= drag;
            state.vel[1] = state.vel[1] * drag - SPARK_GRAVITY_MPS2 * dt_safe;
            state.vel[2] *= drag;
            advance_pos(&mut state.pos, state.vel, dt_safe);

            let speed = vec3_len(state.vel);
            let stretch = (1.0 + speed * 0.42).clamp(1.2, 4.4);
            let axial = base_size * (0.45 + 0.55 * life_frac) * stretch;
            let radial = base_size * (0.42 + 0.58 * life_frac) * stretch.powf(-0.35);
            let basis_cols = velocity_aligned_basis_cols(state.vel, radial, axial);
            let alpha_scale = life_frac.powf(0.75);
            let glow_mult = (base_glow.max(1.4) * (0.75 + 1.15 * life_frac))
                .clamp(GLOW_MIN_MULT, GLOW_MAX_MULT);
            StyledParticleVisual {
                alive: true,
                basis_cols,
                alpha_scale,
                glow_mult,
            }
        }
        ParticleStyle::Confetti => {
            let drag = (-CONFETTI_DRAG_PER_SEC * dt_safe).exp();
            state.vel[0] *= drag;
            state.vel[1] = state.vel[1] * drag - CONFETTI_GRAVITY_MPS2 * dt_safe;
            state.vel[2] *= drag;
            state.phase_rad += CONFETTI_FLUTTER_FREQ_RAD_S * dt_safe;
            let flutter_x = state.phase_rad.sin() * CONFETTI_FLUTTER_AMP_MPS;
            let flutter_z = (state.phase_rad * 0.77 + 1.2).cos() * CONFETTI_FLUTTER_AMP_MPS;
            state.pos[0] += (state.vel[0] + flutter_x) * dt_safe;
            state.pos[1] += state.vel[1] * dt_safe;
            state.pos[2] += (state.vel[2] + flutter_z) * dt_safe;

            let p = state.phase_rad;
            let basis_cols = euler_yxz_scaled_cols(
                [p * 1.35, p * 0.95, p * 1.75],
                [base_size * 1.45, base_size * 0.16, base_size * 0.92],
            );
            let alpha_scale = (life_frac / 0.25).clamp(0.0, 1.0);
            let glow_mult = base_glow.clamp(0.9, 2.0);
            StyledParticleVisual {
                alive: true,
                basis_cols,
                alpha_scale,
                glow_mult,
            }
        }
        ParticleStyle::Smoke => {
            let drag = (-SMOKE_DRAG_PER_SEC * dt_safe).exp();
            state.vel[0] *= drag;
            state.vel[1] = state.vel[1] * drag - SMOKE_GRAVITY_MPS2 * dt_safe;
            state.vel[2] *= drag;
            state.phase_rad += 2.4 * dt_safe;
            state.pos[0] += (state.vel[0] + state.phase_rad.sin() * SMOKE_SWAY_AMP_MPS) * dt_safe;
            state.pos[1] += state.vel[1] * dt_safe;
            state.pos[2] += (state.vel[2] + state.phase_rad.cos() * SMOKE_SWAY_AMP_MPS) * dt_safe;

            let scale_m = base_size * (1.0 + (SMOKE_END_SCALE_MULT - 1.0) * age_frac);
            let basis_cols = uniform_scale_cols(scale_m);
            let alpha_scale = (life_frac * life_frac * 0.85).clamp(0.0, 1.0);
            let glow_mult = base_glow.clamp(GLOW_MIN_MULT, 1.15);
            StyledParticleVisual {
                alive: true,
                basis_cols,
                alpha_scale,
                glow_mult,
            }
        }
        ParticleStyle::FloatingGlow => {
            let drag = (-FLOATING_GLOW_DRAG_PER_SEC * dt_safe).exp();
            state.vel[0] *= drag;
            state.vel[1] *= drag;
            state.vel[2] *= drag;
            state.phase_rad += FLOATING_GLOW_SWIRL_FREQ_RAD_S * dt_safe;
            let (sp, cp) = state.phase_rad.sin_cos();
            state.pos[0] += (state.vel[0] + cp * FLOATING_GLOW_SWIRL_AMP_MPS) * dt_safe;
            state.pos[1] += (state.vel[1] + FLOATING_GLOW_RISE_MPS) * dt_safe;
            state.pos[2] += (state.vel[2] + sp * FLOATING_GLOW_SWIRL_AMP_MPS) * dt_safe;

            let pulse = 0.5 + 0.5 * (state.phase_rad * 1.8).sin();
            let scale_m = base_size * (0.45 + 0.55 * life_frac.sqrt()) * (0.82 + 0.36 * pulse);
            let basis_cols = uniform_scale_cols(scale_m);
            let alpha_scale = ((age_frac * 5.0).min(1.0) * life_frac).clamp(0.0, 1.0);
            let glow_mult =
                (base_glow.max(1.5) * (0.85 + 0.75 * pulse)).clamp(GLOW_MIN_MULT, GLOW_MAX_MULT);
            StyledParticleVisual {
                alive: true,
                basis_cols,
                alpha_scale,
                glow_mult,
            }
        }
        ParticleStyle::Splash => {
            let drag = (-SPLASH_DRAG_PER_SEC * dt_safe).exp();
            state.vel[0] *= drag;
            state.vel[1] = state.vel[1] * drag - SPLASH_GRAVITY_MPS2 * dt_safe;
            state.vel[2] *= drag;
            advance_pos(&mut state.pos, state.vel, dt_safe);

            let speed = vec3_len(state.vel);
            let stretch = (1.0 + speed * 0.24).clamp(1.15, 2.85);
            let axial = base_size * (0.55 + 0.45 * life_frac) * stretch;
            let radial = base_size * (0.55 + 0.45 * life_frac) * stretch.powf(-0.28);
            let basis_cols = velocity_aligned_basis_cols(state.vel, radial, axial);
            let alpha_scale = life_frac.powf(0.65);
            let glow_mult = base_glow.clamp(0.95, 2.2);
            StyledParticleVisual {
                alive: true,
                basis_cols,
                alpha_scale,
                glow_mult,
            }
        }
    }
}

/// Pure-Rust deterministic 3-segment zigzag solver returning 4 world points `[from, p1, p2, to]`.
pub fn compute_lightning_zigzag_points(from: [f32; 3], to: [f32; 3], seed: u32) -> [[f32; 3]; 4] {
    let diff = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = vec3_len(diff);
    if !len.is_finite() || len <= 1.0e-4 {
        return [from, from, to, to];
    }
    let [axis_x, _, axis_z] = basis_align_y_cols(diff);
    let amp = (len * 0.14).clamp(0.18, 1.35);

    let angle1 = hash_u32_unit(seed.wrapping_mul(0x9E37_79B9) ^ 0xA5A5_1F1F) * TAU;
    let angle2 =
        angle1 + PI + (hash_u32_unit(seed.wrapping_mul(0x85EB_CA6B) ^ 0x517C_C1B7) - 0.5) * 1.1;
    let mag1 = amp * (0.65 + 0.35 * hash_u32_unit(seed ^ 0x1234_5678));
    let mag2 = amp * (0.65 + 0.35 * hash_u32_unit(seed ^ 0x8765_4321));

    let (s1, c1) = angle1.sin_cos();
    let (s2, c2) = angle2.sin_cos();

    let p1 = [
        from[0] + diff[0] * (1.0 / 3.0) + (axis_x[0] * c1 + axis_z[0] * s1) * mag1,
        from[1] + diff[1] * (1.0 / 3.0) + (axis_x[1] * c1 + axis_z[1] * s1) * mag1,
        from[2] + diff[2] * (1.0 / 3.0) + (axis_x[2] * c1 + axis_z[2] * s1) * mag1,
    ];
    let p2 = [
        from[0] + diff[0] * (2.0 / 3.0) + (axis_x[0] * c2 + axis_z[0] * s2) * mag2,
        from[1] + diff[1] * (2.0 / 3.0) + (axis_x[1] * c2 + axis_z[1] * s2) * mag2,
        from[2] + diff[2] * (2.0 / 3.0) + (axis_x[2] * c2 + axis_z[2] * s2) * mag2,
    ];
    [from, p1, p2, to]
}

/// Pure-Rust O(N) fixed-pool slot selector: prefers the first inactive slot from `*cursor`,
/// falling back to rolling over the slot with the least remaining lifetime when saturated.
pub fn pick_pool_slot_index(remaining_secs: &[f32], cursor: &mut usize) -> usize {
    let cap = remaining_secs.len();
    if cap == 0 {
        return 0;
    }
    let start = *cursor % cap;
    for offset in 0..cap {
        let idx = (start + offset) % cap;
        if remaining_secs[idx] <= 0.0 || !remaining_secs[idx].is_finite() {
            *cursor = (idx + 1) % cap;
            return idx;
        }
    }
    let mut best_idx = start;
    let mut min_rem = f32::INFINITY;
    for offset in 0..cap {
        let idx = (start + offset) % cap;
        if remaining_secs[idx] < min_rem {
            min_rem = remaining_secs[idx];
            best_idx = idx;
        }
    }
    *cursor = (best_idx + 1) % cap;
    best_idx
}

/// Pure-Rust micro-hitstop trigger clamping strictly within `0.0..=0.065 s` and preserving
/// any longer active freeze window.
pub fn compute_hitstop_trigger(current_secs: f32, requested_secs: f32) -> f32 {
    let base = if current_secs.is_finite() {
        current_secs.clamp(0.0, HITSTOP_MAX_SECS)
    } else {
        0.0
    };
    if !requested_secs.is_finite() || requested_secs <= 0.0 {
        return base;
    }
    base.max(requested_secs.clamp(0.0, HITSTOP_MAX_SECS))
}

/// Pure-Rust micro-hitstop consumer: returns `true` while simulation should pause for the
/// current impact frame and decrements `current_secs` toward `0.0`.
pub fn consume_hitstop_step(current_secs: &mut f32, dt: f32) -> bool {
    if !current_secs.is_finite() || *current_secs <= 0.0 {
        *current_secs = 0.0;
        return false;
    }
    let dt_safe = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
    *current_secs = (*current_secs - dt_safe).max(0.0);
    true
}

/// Pure-Rust visual archetype selected for replaying a remote peer's wearable ability VFX.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteAbilityVfxArchetype {
    CelebrationConfetti,
    LightningArc,
    TemporalPulse,
    DirectionalJet,
    FeatherCloud,
    HeadShockwave,
    FaceBeam,
    BackPropulsion,
    PawsBurst,
    HandBlast,
}

/// Pure-Rust descriptor computed from [`GEAR_CATALOG`] for replaying a remote peer's ability VFX.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemoteAbilityVfxSpec {
    pub archetype: RemoteAbilityVfxArchetype,
    pub accent_rgb: [f32; 3],
    pub color_slot: usize,
    pub radius_m: f32,
    pub with_pillar: bool,
    pub particle_count: usize,
}

/// Map an sRGB accent triple onto the closest [`VfxShaderPalette`] ring/streak preset slot (`0..5`).
pub fn pick_vfx_color_slot(rgb: [f32; 3]) -> usize {
    const PRESETS: [(usize, [f32; 3]); 5] = [
        (VFX_COLOR_SLOT_GOLD, [1.0, 0.72, 0.14]),
        (VFX_COLOR_SLOT_CYAN, [0.16, 0.84, 1.0]),
        (VFX_COLOR_SLOT_RED, [1.0, 0.18, 0.16]),
        (VFX_COLOR_SLOT_PURPLE, [0.62, 0.22, 0.96]),
        (VFX_COLOR_SLOT_LIME, [0.28, 0.90, 0.20]),
    ];
    let r = if rgb[0].is_finite() { rgb[0] } else { 0.25 };
    let g = if rgb[1].is_finite() { rgb[1] } else { 0.85 };
    let b = if rgb[2].is_finite() { rgb[2] } else { 1.0 };
    let mut best_slot = VFX_COLOR_SLOT_CYAN;
    let mut best_dist = f32::INFINITY;
    for (slot, p) in PRESETS {
        let dr = r - p[0];
        let dg = g - p[1];
        let db = b - p[2];
        let d = dr * dr + dg * dg + db * db;
        if d < best_dist {
            best_dist = d;
            best_slot = slot;
        }
    }
    best_slot
}

/// Pure-Rust classifier mapping a wearable catalog index (`gear_idx`) to a canonical
/// [`RemoteAbilityVfxSpec`] keyed directly off [`GEAR_CATALOG`]. Out-of-range indices safely
/// fall back to a compact cyan shockwave pulse.
pub fn classify_remote_ability_vfx(gear_idx: u16) -> RemoteAbilityVfxSpec {
    let Some(spec) = GEAR_CATALOG.get(gear_idx as usize) else {
        return RemoteAbilityVfxSpec {
            archetype: RemoteAbilityVfxArchetype::HeadShockwave,
            accent_rgb: [0.28, 0.90, 1.0],
            color_slot: VFX_COLOR_SLOT_CYAN,
            radius_m: 3.6,
            with_pillar: false,
            particle_count: 14,
        };
    };

    let accent_rgb = [
        spec.accent_rgb[0].clamp(0.0, 1.0),
        spec.accent_rgb[1].clamp(0.0, 1.0),
        spec.accent_rgb[2].clamp(0.0, 1.0),
    ];
    let base_slot = pick_vfx_color_slot(accent_rgb);
    let strong_radius = (3.4 + (spec.dook_radius_mult.max(1.0) - 1.0) * 3.0)
        .clamp(3.2, 8.5);
    let high_impact = spec.attack_impulse_mult >= 1.35 || spec.active_duration_secs >= 2.5;

    let (archetype, color_slot, radius_m, with_pillar, particle_count) = match spec.kind {
        GearKind::DiscoAfro
        | GearKind::FireworksPack
        | GearKind::PinataSombrero
        | GearKind::PartyKazooMask
        | GearKind::ChaosSnowglobe => (
            RemoteAbilityVfxArchetype::CelebrationConfetti,
            VFX_COLOR_SLOT_DISCO,
            strong_radius.max(5.5),
            true,
            32,
        ),
        GearKind::TeslaStaticHelmet
        | GearKind::MjolnirHammer
        | GearKind::LaserVisor
        | GearKind::SplatienBlaster
        | GearKind::CheckoutScanner
        | GearKind::ShrinkRayGoggles => (
            RemoteAbilityVfxArchetype::LightningArc,
            base_slot,
            strong_radius.max(4.4),
            true,
            20,
        ),
        GearKind::ChronoGoggles
        | GearKind::ChronoStopwatch
        | GearKind::PocketVoidPack
        | GearKind::WormholeWand
        | GearKind::QuantumSwapShades
        | GearKind::PhaseShiftVisor
        | GearKind::HorizonFlipperPaws => (
            RemoteAbilityVfxArchetype::TemporalPulse,
            VFX_COLOR_SLOT_PURPLE,
            strong_radius.max(5.8),
            true,
            22,
        ),
        GearKind::CryoBreathMask
        | GearKind::LeafBlower
        | GearKind::TubaHorn
        | GearKind::TornadoTail
        | GearKind::WhoopeeCushionPack => (
            RemoteAbilityVfxArchetype::DirectionalJet,
            base_slot,
            strong_radius,
            false,
            20,
        ),
        GearKind::RoosterCrown => (
            RemoteAbilityVfxArchetype::FeatherCloud,
            base_slot,
            3.8,
            false,
            22,
        ),
        _ => match spec.slot {
            GearSlot::Head => (
                RemoteAbilityVfxArchetype::HeadShockwave,
                base_slot,
                strong_radius,
                high_impact,
                18,
            ),
            GearSlot::Face => (
                RemoteAbilityVfxArchetype::FaceBeam,
                base_slot,
                strong_radius.min(5.0),
                false,
                16,
            ),
            GearSlot::Back => (
                RemoteAbilityVfxArchetype::BackPropulsion,
                base_slot,
                strong_radius.min(4.8),
                spec.grants_glider,
                20,
            ),
            GearSlot::Paws => (
                RemoteAbilityVfxArchetype::PawsBurst,
                base_slot,
                strong_radius,
                false,
                16,
            ),
            GearSlot::Hand => (
                RemoteAbilityVfxArchetype::HandBlast,
                base_slot,
                strong_radius,
                high_impact,
                20,
            ),
        },
    };

    RemoteAbilityVfxSpec {
        archetype,
        accent_rgb,
        color_slot,
        radius_m,
        with_pillar,
        particle_count,
    }
}

/// Pure-Rust screen-FX step decaying `flash_strength` exponentially and advancing
/// `ripple_progress` smoothly across `0.0..1.0` when active.
pub fn step_screen_fx_state(
    flash_strength: &mut f32,
    ripple_progress: &mut f32,
    ripple_active: &mut bool,
    dt: f32,
) {
    let dt_safe = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
    if !flash_strength.is_finite() || *flash_strength <= 0.0 {
        *flash_strength = 0.0;
    } else {
        *flash_strength *= (-SCREEN_FLASH_DECAY_PER_SEC * dt_safe).exp();
        if *flash_strength < SCREEN_FLASH_SETTLE_EPS {
            *flash_strength = 0.0;
        }
    }
    if *ripple_active {
        let cur = if ripple_progress.is_finite() {
            ripple_progress.max(0.0)
        } else {
            0.0
        };
        let next = cur + SCREEN_RIPPLE_SPEED_PER_SEC * dt_safe;
        if next >= 1.0 {
            *ripple_active = false;
            *ripple_progress = 0.0;
        } else {
            *ripple_progress = next;
        }
    } else {
        *ripple_progress = 0.0;
    }
}

struct LightFlashSlot {
    light: Gd<OmniLight3D>,
    remaining_secs: f32,
    duration_secs: f32,
    peak_energy: f32,
}

struct ShockwaveSlot {
    outer_ring: Gd<MeshInstance3D>,
    inner_ring: Gd<MeshInstance3D>,
    flash_pillar: Gd<MeshInstance3D>,
    pos: Vector3,
    max_radius_m: f32,
    remaining_secs: f32,
    duration_secs: f32,
    with_pillar: bool,
}

struct LightningArcSlot {
    segments: [Gd<MeshInstance3D>; LIGHTNING_SEGMENT_COUNT],
    from: Vector3,
    to: Vector3,
    remaining_secs: f32,
    duration_secs: f32,
    strobe_accum_secs: f32,
    seed: u32,
}

struct AfterimageSlot {
    root: Gd<Node3D>,
    body_mesh: Gd<MeshInstance3D>,
    tail_mesh: Gd<MeshInstance3D>,
    pos: Vector3,
    yaw_rad: f32,
    remaining_secs: f32,
    duration_secs: f32,
}

/// Canonical zero-allocation pooled world VFX & game-feel juice engine.
///
/// Owns 512 styled GPU particles, 4 dynamic `OmniLight3D` bounce flashes, 3 double-ring
/// impact shockwaves + flash pillars, 6 jagged 3D lightning arcs, 8 glowing speed-afterimage
/// silhouettes, micro-hitstop timing, and screen-FX flash/ripple pulse state.
pub struct WorldVfxJuice {
    root: Gd<Node3D>,
    _particle_mm_node: Gd<MultiMeshInstance3D>,
    particle_mm: Gd<MultiMesh>,
    particles: Vec<StyledParticleState>,
    particle_overwrite_cursor: usize,
    lights: [LightFlashSlot; DYNAMIC_LIGHT_POOL_CAP],
    light_cursor: usize,
    shockwaves: [ShockwaveSlot; SHOCKWAVE_POOL_CAP],
    shockwave_cursor: usize,
    lightning_arcs: [LightningArcSlot; LIGHTNING_ARC_POOL_CAP],
    lightning_cursor: usize,
    afterimages: [AfterimageSlot; AFTERIMAGE_POOL_CAP],
    afterimage_cursor: usize,
    ring_mats: [Gd<ShaderMaterial>; VFX_COLOR_SLOT_COUNT],
    pillar_mats: [Gd<ShaderMaterial>; VFX_COLOR_SLOT_COUNT],
    rng_state: u64,
    seed_counter: u32,
    /// Remaining micro-hitstop hold time in seconds (`0.0..=0.065 s`).
    pub hitstop_secs: f32,
    /// Current screen-edge impact flash strength (`0.0..=1.0`).
    pub screen_flash_strength: f32,
    /// Current screen-edge impact flash RGB color.
    pub screen_flash_color: [f32; 3],
    /// Current expanding temporal ripple progress (`0.0..=1.0`).
    pub screen_ripple_progress: f32,
    /// Whether the expanding temporal screen ripple is currently active.
    pub screen_ripple_active: bool,
}

impl WorldVfxJuice {
    /// Pre-allocate and attach all pooled world VFX nodes under `parent` once at startup.
    pub fn new(
        parent: &mut Gd<Node3D>,
        _mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        shaders: &VfxShaderPalette,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("WorldVfxJuice");
        root.set_physics_interpolation_mode(godot::classes::node::PhysicsInterpolationMode::OFF);
        parent.add_child(&root);

        // 1. 512-cap pooled MultiMeshInstance3D using shared `particle_8x4` + `particle_glow`.
        let mut particle_mm = MultiMesh::new_gd();
        particle_mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        particle_mm.set_use_colors(true);
        particle_mm.set_use_custom_data(true);
        particle_mm.set_mesh(&mesh_cache.particle_8x4);
        particle_mm.set_instance_count(WORLD_PARTICLE_POOL_CAP as i32);
        particle_mm.set_visible_instance_count(0);

        let mut particle_mm_node = MultiMeshInstance3D::new_alloc();
        particle_mm_node.set_name("WorldJuiceParticles");
        particle_mm_node.set_multimesh(&particle_mm);
        particle_mm_node.set_material_override(&shaders.particle_glow);
        particle_mm_node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        particle_mm_node.set_custom_aabb(Aabb::new(
            Vector3::new(-2500.0, -200.0, -1500.0),
            Vector3::new(5000.0, 1200.0, 3000.0),
        ));
        root.add_child(&particle_mm_node);

        // 2. Shared shader material tables cloned once from `VfxShaderPalette`.
        let ring_mats = [
            shaders.ring_gold.clone(),
            shaders.ring_cyan.clone(),
            shaders.ring_red.clone(),
            shaders.ring_purple.clone(),
            shaders.ring_lime.clone(),
            shaders.ring_disco_rainbow.clone(),
        ];
        let pillar_mats = [
            shaders.ring_gold.clone(),
            shaders.beam_lightning_cyan.clone(),
            shaders.beam_laser_ruby.clone(),
            shaders.ring_purple.clone(),
            shaders.ring_lime.clone(),
            shaders.ring_disco_rainbow.clone(),
        ];

        // 3. 4 pooled shadowless dynamic OmniLight3D impact bounce flashes.
        let lights = std::array::from_fn(|i| {
            let mut light = OmniLight3D::new_alloc();
            light.set_name(&format!("VfxFlashLight_{i}"));
            light.set_shadow(false);
            light.set_param(LightParam::ENERGY, 0.0);
            light.set_param(LightParam::RANGE, 8.0);
            light.set_param(LightParam::ATTENUATION, LIGHT_ATTENUATION);
            light.set_visible(false);
            root.add_child(&light);
            LightFlashSlot {
                light,
                remaining_secs: 0.0,
                duration_secs: 0.25,
                peak_energy: 0.0,
            }
        });

        // 4. 3 pooled counter-expanding double-ring impact shockwaves + optional flash pillar.
        let shockwaves = std::array::from_fn(|i| {
            let outer_ring = make_shader_mesh(
                &mut root,
                &format!("VfxShockOuter_{i}"),
                &mesh_cache.torus_12x6,
                &ring_mats[VFX_COLOR_SLOT_GOLD],
            );
            let inner_ring = make_shader_mesh(
                &mut root,
                &format!("VfxShockInner_{i}"),
                &mesh_cache.torus_12x6,
                &ring_mats[VFX_COLOR_SLOT_GOLD],
            );
            let flash_pillar = make_shader_mesh(
                &mut root,
                &format!("VfxShockPillar_{i}"),
                &mesh_cache.cyl_12,
                &pillar_mats[VFX_COLOR_SLOT_GOLD],
            );
            ShockwaveSlot {
                outer_ring,
                inner_ring,
                flash_pillar,
                pos: Vector3::ZERO,
                max_radius_m: 4.0,
                remaining_secs: 0.0,
                duration_secs: 0.45,
                with_pillar: false,
            }
        });

        // 5. 6 pooled 3-segment jagged electric lightning arcs.
        let lightning_arcs = std::array::from_fn(|i| {
            let segments = std::array::from_fn(|seg| {
                make_shader_mesh(
                    &mut root,
                    &format!("VfxLightning_{i}_{seg}"),
                    &mesh_cache.cyl_8,
                    &shaders.beam_lightning_cyan,
                )
            });
            LightningArcSlot {
                segments,
                from: Vector3::ZERO,
                to: Vector3::ZERO,
                remaining_secs: 0.0,
                duration_secs: 0.20,
                strobe_accum_secs: 0.0,
                seed: (i as u32).wrapping_add(1),
            }
        });

        // 6. 8 pooled glowing speed-afterimage streaks (sleek body + tapering tail cone).
        let afterimages = std::array::from_fn(|i| {
            let mut slot_root = Node3D::new_alloc();
            slot_root.set_name(&format!("VfxAfterimage_{i}"));
            slot_root.set_visible(false);
            let mut body_mesh = make_shader_mesh(
                &mut slot_root,
                "Body",
                &mesh_cache.sphere_12x6,
                &pillar_mats[VFX_COLOR_SLOT_CYAN],
            );
            body_mesh.set_position(Vector3::new(0.0, 0.36, 0.06));
            body_mesh.set_scale(Vector3::new(0.44, 0.36, 1.05));
            body_mesh.set_visible(true);

            let mut tail_mesh = make_shader_mesh(
                &mut slot_root,
                "TailStreak",
                &mesh_cache.cone_10,
                &pillar_mats[VFX_COLOR_SLOT_CYAN],
            );
            tail_mesh.set_position(Vector3::new(0.0, 0.32, -0.78));
            tail_mesh.set_rotation(Vector3::new(-FRAC_PI_2, 0.0, 0.0));
            tail_mesh.set_scale(Vector3::new(0.34, 0.96, 0.34));
            tail_mesh.set_visible(true);

            root.add_child(&slot_root);
            AfterimageSlot {
                root: slot_root,
                body_mesh,
                tail_mesh,
                pos: Vector3::ZERO,
                yaw_rad: 0.0,
                remaining_secs: 0.0,
                duration_secs: 0.25,
            }
        });

        Self {
            root,
            _particle_mm_node: particle_mm_node,
            particle_mm,
            particles: Vec::with_capacity(WORLD_PARTICLE_POOL_CAP),
            particle_overwrite_cursor: 0,
            lights,
            light_cursor: 0,
            shockwaves,
            shockwave_cursor: 0,
            lightning_arcs,
            lightning_cursor: 0,
            afterimages,
            afterimage_cursor: 0,
            ring_mats,
            pillar_mats,
            rng_state: 0xF122_9A4B_C0DE_5EED,
            seed_counter: 1,
            hitstop_secs: 0.0,
            screen_flash_strength: 0.0,
            screen_flash_color: [1.0, 0.88, 0.35],
            screen_ripple_progress: 0.0,
            screen_ripple_active: false,
        }
    }

    /// Emit an omnidirectional/fountain burst of `count` styled particles into the 512-cap pool.
    #[allow(clippy::too_many_arguments)]
    pub fn emit_burst(
        &mut self,
        pos: Vector3,
        style: ParticleStyle,
        count: usize,
        color: Color,
        speed_mps: f32,
        size_m: f32,
        glow: f32,
    ) {
        if !pos.is_finite() || count == 0 {
            return;
        }
        let safe_speed = sanitize_non_neg(speed_mps, 4.0).min(42.0);
        let safe_size = sanitize_non_neg(size_m, 0.14).clamp(0.02, 2.4);
        let safe_glow = sanitize_non_neg(glow, 1.4).clamp(GLOW_MIN_MULT, GLOW_MAX_MULT);
        let (min_life, max_life) = style.lifetime_range_secs();
        let cap_count = count.min(WORLD_PARTICLE_POOL_CAP);

        for i in 0..cap_count {
            let u0 = next_det_unit(&mut self.rng_state);
            let u1 = next_det_unit(&mut self.rng_state);
            let u2 = next_det_unit(&mut self.rng_state);
            let az = (i as f32 / cap_count as f32) * TAU + u0 * 0.75;
            let (sa, ca) = az.sin_cos();

            let (horiz, vert) = match style {
                ParticleStyle::Spark => (0.55 + u1 * 0.75, 0.45 + u2 * 0.95),
                ParticleStyle::Confetti => (0.40 + u1 * 0.65, 0.85 + u2 * 0.75),
                ParticleStyle::Smoke => (0.35 + u1 * 0.55, 0.25 + u2 * 0.55),
                ParticleStyle::FloatingGlow => (0.30 + u1 * 0.55, 0.35 + u2 * 0.70),
                ParticleStyle::Splash => (0.45 + u1 * 0.65, 0.75 + u2 * 0.85),
            };
            let vel = [
                ca * safe_speed * horiz,
                safe_speed * vert,
                sa * safe_speed * horiz,
            ];
            let jitter = [ca * 0.08 * u1, 0.05 * u2, sa * 0.08 * u1];
            let life = min_life + (max_life - min_life) * u2;
            let state = StyledParticleState {
                style,
                pos: [pos.x + jitter[0], pos.y + jitter[1], pos.z + jitter[2]],
                vel,
                color_rgba: [color.r, color.g, color.b, color.a],
                base_size_m: safe_size * (0.82 + 0.36 * u1),
                age_secs: 0.0,
                max_life_secs: life,
                glow: safe_glow,
                phase_rad: u0 * TAU,
            };
            self.push_particle(state);
        }
        self.sync_particle_visible_count();
    }

    /// Emit a vibrant rainbow multi-color fluttering confetti celebration burst!
    pub fn emit_confetti(&mut self, pos: Vector3, count: usize, speed_mps: f32) {
        if !pos.is_finite() || count == 0 {
            return;
        }
        let safe_speed = sanitize_non_neg(speed_mps, 6.5).min(34.0);
        let cap_count = count.min(WORLD_PARTICLE_POOL_CAP);
        for i in 0..cap_count {
            let u0 = next_det_unit(&mut self.rng_state);
            let u1 = next_det_unit(&mut self.rng_state);
            let u2 = next_det_unit(&mut self.rng_state);
            let az = (i as f32 / cap_count as f32) * TAU + u0 * 0.6;
            let (sa, ca) = az.sin_cos();
            let horiz = (0.35 + u1 * 0.75) * safe_speed;
            let vert = (0.80 + u2 * 0.85) * safe_speed;
            let rgb = CONFETTI_RAINBOW_RGB[i % CONFETTI_RAINBOW_RGB.len()];
            let life =
                CONFETTI_LIFE_MIN_SECS + (CONFETTI_LIFE_MAX_SECS - CONFETTI_LIFE_MIN_SECS) * u2;
            let state = StyledParticleState {
                style: ParticleStyle::Confetti,
                pos: [pos.x + ca * 0.14, pos.y + 0.08 * u1, pos.z + sa * 0.14],
                vel: [ca * horiz, vert, sa * horiz],
                color_rgba: [rgb[0], rgb[1], rgb[2], 1.0],
                base_size_m: 0.14 + 0.07 * u1,
                age_secs: 0.0,
                max_life_secs: life,
                glow: 1.35,
                phase_rad: u0 * TAU,
            };
            self.push_particle(state);
        }
        self.sync_particle_visible_count();
    }

    /// Emit fluttering pink flamingo feathers reusing `ParticleStyle::Confetti` physics.
    pub fn emit_feather_burst(&mut self, pos: Vector3, count: usize) {
        if !pos.is_finite() || count == 0 {
            return;
        }
        let cap_count = count.min(WORLD_PARTICLE_POOL_CAP);
        for i in 0..cap_count {
            let u0 = next_det_unit(&mut self.rng_state);
            let u1 = next_det_unit(&mut self.rng_state);
            let u2 = next_det_unit(&mut self.rng_state);
            let az = (i as f32 / cap_count as f32) * TAU + u0 * 0.65;
            let (sa, ca) = az.sin_cos();
            let horiz = (0.30 + u1 * 0.72) * 5.8;
            let vert = (0.65 + u2 * 0.90) * 6.4;
            let rgb = FLAMINGO_FEATHER_RGB[i % FLAMINGO_FEATHER_RGB.len()];
            let life =
                CONFETTI_LIFE_MIN_SECS + (CONFETTI_LIFE_MAX_SECS - CONFETTI_LIFE_MIN_SECS) * u2;
            let state = StyledParticleState {
                style: ParticleStyle::Confetti,
                pos: [pos.x + ca * 0.16, pos.y + 0.10 * u1, pos.z + sa * 0.16],
                vel: [ca * horiz, vert, sa * horiz],
                color_rgba: [rgb[0], rgb[1], rgb[2], 1.0],
                base_size_m: 0.17 + 0.08 * u1,
                age_secs: 0.0,
                max_life_secs: life,
                glow: 1.15,
                phase_rad: u0 * TAU,
            };
            self.push_particle(state);
        }
        self.sync_particle_visible_count();
    }

    /// Emit comic white foghorn smoke puffs along `dir` paired with a `7.0 m` gold shockwave.
    pub fn emit_foghorn_goose_puff(&mut self, pos: Vector3, dir: Vector3) {
        self.emit_directional(
            pos,
            dir,
            0.42,
            ParticleStyle::Smoke,
            FOGHORN_SMOKE_COUNT,
            Color::from_rgba(0.98, 0.98, 1.0, 0.90),
            6.8,
            0.30,
            1.05,
        );
        self.spawn_impact_shockwave(
            pos,
            VFX_COLOR_SLOT_GOLD,
            FOGHORN_SHOCKWAVE_RADIUS_M,
            FOGHORN_SHOCKWAVE_SECS,
            false,
        );
    }

    /// Emit a celebratory cloche-reveal burst: `14` smoke puffs, `28` confetti, and gold flash.
    pub fn emit_cloche_pop(&mut self, pos: Vector3) {
        self.emit_burst(
            pos,
            ParticleStyle::Smoke,
            CLOCHE_SMOKE_COUNT,
            Color::from_rgba(0.96, 0.94, 0.88, 0.86),
            3.6,
            0.24,
            1.05,
        );
        self.emit_confetti(pos, CLOCHE_CONFETTI_COUNT, 7.2);
        self.spawn_light_flash(
            pos,
            Color::from_rgb(1.0, 0.84, 0.30),
            CLOCHE_LIGHT_ENERGY,
            CLOCHE_LIGHT_RANGE_M,
            CLOCHE_LIGHT_SECS,
        );
    }

    /// Emit a crisp decibel-meter needle pop: `22` sparks + `9.5 m` cyan shockwave (`0.50 s`).
    pub fn emit_decibel_needle_pop(&mut self, pos: Vector3) {
        self.emit_burst(
            pos,
            ParticleStyle::Spark,
            DECIBEL_SPARK_COUNT,
            Color::from_rgba(0.28, 0.95, 1.0, 1.0),
            9.5,
            0.14,
            2.2,
        );
        self.spawn_impact_shockwave(
            pos,
            VFX_COLOR_SLOT_CYAN,
            DECIBEL_SHOCKWAVE_RADIUS_M,
            DECIBEL_SHOCKWAVE_SECS,
            false,
        );
    }

    /// Emit the comedic vent-dump eruption (`96` confetti, `48` smoke, pink flamingo feathers).
    pub fn emit_vent_dump_cloud(&mut self, pos: Vector3) {
        self.emit_confetti(pos, VENT_DUMP_CONFETTI_COUNT, 9.2);
        self.emit_burst(
            pos,
            ParticleStyle::Smoke,
            VENT_DUMP_SMOKE_COUNT,
            Color::from_rgba(0.84, 0.82, 0.80, 0.88),
            5.2,
            0.34,
            1.0,
        );
        self.emit_feather_burst(pos, VENT_DUMP_FEATHER_COUNT);
    }

    /// Emit warm sunlit dust motes and gold glints as the Founder's desk drawer opens (Beat 4).
    pub fn emit_desk_drawer_pop(&mut self, pos: Vector3) {
        self.emit_burst(
            pos,
            ParticleStyle::Smoke,
            DESK_DRAWER_SMOKE_COUNT,
            Color::from_rgba(0.98, 0.91, 0.72, 0.78),
            2.2,
            0.18,
            1.05,
        );
        self.emit_burst(
            pos,
            ParticleStyle::FloatingGlow,
            DESK_DRAWER_GLOW_COUNT,
            Color::from_rgba(1.0, 0.86, 0.34, 0.95),
            2.6,
            0.13,
            2.1,
        );
    }

    /// Emit gold glints and a celebratory confetti trail for the Beat 5 trophy ramp launch.
    pub fn emit_trophy_launch_trail(&mut self, pos: Vector3) {
        self.emit_burst(
            pos,
            ParticleStyle::FloatingGlow,
            TROPHY_LAUNCH_GLOW_COUNT,
            Color::from_rgba(1.0, 0.88, 0.36, 0.95),
            4.4,
            0.16,
            2.3,
        );
        self.emit_confetti(pos, TROPHY_LAUNCH_CONFETTI_COUNT, 6.2);
    }

    /// Emit the grand Beat-6 shatter finale strictly inside existing pools and hitstop caps.
    pub fn emit_story_shatter_finale(&mut self, pos: Vector3) {
        self.trigger_hitstop(STORY_FINALE_HITSTOP_SECS);
        self.trigger_screen_flash(STORY_FINALE_FLASH_STRENGTH, [1.0, 0.90, 0.48]);
        self.trigger_time_ripple();
        self.spawn_impact_shockwave(
            pos,
            VFX_COLOR_SLOT_DISCO,
            STORY_FINALE_SHOCKWAVE_RADIUS_M,
            STORY_FINALE_SHOCKWAVE_SECS,
            true,
        );
        self.spawn_light_flash(
            pos,
            Color::from_rgb(1.0, 0.92, 0.65),
            STORY_FINALE_LIGHT_ENERGY,
            STORY_FINALE_LIGHT_RANGE_M,
            STORY_FINALE_LIGHT_SECS,
        );
        self.emit_confetti(pos, STORY_FINALE_CONFETTI_COUNT, 12.5);
        self.emit_burst(
            pos,
            ParticleStyle::FloatingGlow,
            STORY_FINALE_GLOW_COUNT,
            Color::from_rgba(1.0, 0.90, 0.45, 0.95),
            5.8,
            0.20,
            2.4,
        );
    }

    /// Emit a directional cone/jet stream of styled particles along `dir` with half-angle `spread_rad`
    /// (for Leaf Blower, Cryo Breath, Fire, Laser Sparks, Whoopee Cloud, Popcorn, Digging Clods).
    #[allow(clippy::too_many_arguments)]
    pub fn emit_directional(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        spread_rad: f32,
        style: ParticleStyle,
        count: usize,
        color: Color,
        speed_mps: f32,
        size_m: f32,
        glow: f32,
    ) {
        if !origin.is_finite() || count == 0 {
            return;
        }
        let dir_arr = if dir.is_finite() && dir.length_squared() > 1.0e-6 {
            let n = dir.normalized();
            [n.x, n.y, n.z]
        } else {
            [0.0, 0.0, 1.0]
        };
        let [axis_x, axis_y, axis_z] = basis_align_y_cols(dir_arr);
        let max_spread = if spread_rad.is_finite() {
            spread_rad.clamp(0.0, PI)
        } else {
            0.35
        };
        let safe_speed = sanitize_non_neg(speed_mps, 8.0).min(48.0);
        let safe_size = sanitize_non_neg(size_m, 0.14).clamp(0.02, 2.4);
        let safe_glow = sanitize_non_neg(glow, 1.4).clamp(GLOW_MIN_MULT, GLOW_MAX_MULT);
        let (min_life, max_life) = style.lifetime_range_secs();
        let cap_count = count.min(WORLD_PARTICLE_POOL_CAP);

        for _ in 0..cap_count {
            let u0 = next_det_unit(&mut self.rng_state);
            let u1 = next_det_unit(&mut self.rng_state);
            let u2 = next_det_unit(&mut self.rng_state);
            let az = u0 * TAU;
            let cone_angle = max_spread * u1.sqrt();
            let (sc, cc) = cone_angle.sin_cos();
            let (sa, ca) = az.sin_cos();
            let jet_dir = [
                axis_y[0] * cc + (axis_x[0] * ca + axis_z[0] * sa) * sc,
                axis_y[1] * cc + (axis_x[1] * ca + axis_z[1] * sa) * sc,
                axis_y[2] * cc + (axis_x[2] * ca + axis_z[2] * sa) * sc,
            ];
            let spd = safe_speed * (0.72 + 0.46 * u2);
            let life = min_life + (max_life - min_life) * (0.35 + 0.65 * u1);
            let state = StyledParticleState {
                style,
                pos: [origin.x, origin.y, origin.z],
                vel: [jet_dir[0] * spd, jet_dir[1] * spd, jet_dir[2] * spd],
                color_rgba: [color.r, color.g, color.b, color.a],
                base_size_m: safe_size * (0.80 + 0.40 * u2),
                age_secs: 0.0,
                max_life_secs: life,
                glow: safe_glow,
                phase_rad: u0 * TAU,
            };
            self.push_particle(state);
        }
        self.sync_particle_visible_count();
    }

    /// Trigger a pooled shadowless dynamic `OmniLight3D` bounce flash that decays smoothly to dark.
    pub fn spawn_light_flash(
        &mut self,
        pos: Vector3,
        color: Color,
        peak_energy: f32,
        range_m: f32,
        duration_secs: f32,
    ) {
        if !pos.is_finite() {
            return;
        }
        let rem_snapshot = [
            self.lights[0].remaining_secs,
            self.lights[1].remaining_secs,
            self.lights[2].remaining_secs,
            self.lights[3].remaining_secs,
        ];
        let idx = pick_pool_slot_index(&rem_snapshot, &mut self.light_cursor);
        let energy = sanitize_non_neg(peak_energy, 4.0).clamp(LIGHT_MIN_ENERGY, LIGHT_MAX_ENERGY);
        let range = sanitize_non_neg(range_m, 10.0).clamp(LIGHT_MIN_RANGE_M, LIGHT_MAX_RANGE_M);
        let dur = sanitize_non_neg(duration_secs, 0.24)
            .clamp(LIGHT_MIN_DURATION_SECS, LIGHT_MAX_DURATION_SECS);

        let slot = &mut self.lights[idx];
        slot.peak_energy = energy;
        slot.duration_secs = dur;
        slot.remaining_secs = dur;
        if slot.light.is_instance_valid() {
            slot.light.set_global_position(pos);
            slot.light.set_color(color);
            slot.light.set_param(LightParam::ENERGY, energy);
            slot.light.set_param(LightParam::RANGE, range);
            slot.light.set_visible(true);
        }
    }

    /// Spawn a counter-expanding twin luminous shockwave ring (+ optional vertical flash pillar)
    /// shaded with `VfxShaderPalette`'s glowing ring shaders (`color_slot % 6`).
    pub fn spawn_impact_shockwave(
        &mut self,
        pos: Vector3,
        color_slot: usize,
        max_radius_m: f32,
        duration_secs: f32,
        with_pillar: bool,
    ) {
        if !pos.is_finite() {
            return;
        }
        let rem_snapshot = [
            self.shockwaves[0].remaining_secs,
            self.shockwaves[1].remaining_secs,
            self.shockwaves[2].remaining_secs,
        ];
        let idx = pick_pool_slot_index(&rem_snapshot, &mut self.shockwave_cursor);
        let mat_idx = color_slot % VFX_COLOR_SLOT_COUNT;
        let max_r = sanitize_non_neg(max_radius_m, 5.0)
            .clamp(SHOCKWAVE_MIN_RADIUS_M, SHOCKWAVE_MAX_RADIUS_M);
        let dur = sanitize_non_neg(duration_secs, 0.48)
            .clamp(SHOCKWAVE_MIN_DURATION_SECS, SHOCKWAVE_MAX_DURATION_SECS);

        let ring_mat = &self.ring_mats[mat_idx];
        let pillar_mat = &self.pillar_mats[mat_idx];
        let slot = &mut self.shockwaves[idx];
        slot.pos = pos;
        slot.max_radius_m = max_r;
        slot.duration_secs = dur;
        slot.remaining_secs = dur;
        slot.with_pillar = with_pillar;

        if slot.outer_ring.is_instance_valid() {
            slot.outer_ring.set_material_override(ring_mat);
            slot.outer_ring.set_visible(true);
        }
        if slot.inner_ring.is_instance_valid() {
            slot.inner_ring.set_material_override(ring_mat);
            slot.inner_ring.set_visible(true);
        }
        if slot.flash_pillar.is_instance_valid() {
            slot.flash_pillar.set_material_override(pillar_mat);
            slot.flash_pillar.set_visible(with_pillar);
        }
        apply_shockwave_pose(slot, 0.0);
    }

    /// Spawn a pooled 3-segment jagged glowing cyan lightning bolt from `from` to `to`
    /// plus a dynamic cyan `OmniLight3D` flash at the strike point.
    pub fn spawn_lightning_arc(&mut self, from: Vector3, to: Vector3, duration_secs: f32) {
        if !from.is_finite() || !to.is_finite() {
            return;
        }
        let rem_snapshot = [
            self.lightning_arcs[0].remaining_secs,
            self.lightning_arcs[1].remaining_secs,
            self.lightning_arcs[2].remaining_secs,
            self.lightning_arcs[3].remaining_secs,
            self.lightning_arcs[4].remaining_secs,
            self.lightning_arcs[5].remaining_secs,
        ];
        let idx = pick_pool_slot_index(&rem_snapshot, &mut self.lightning_cursor);
        let dur = sanitize_non_neg(duration_secs, 0.22)
            .clamp(LIGHTNING_MIN_DURATION_SECS, LIGHTNING_MAX_DURATION_SECS);
        let seed = self.seed_counter;
        self.seed_counter = self.seed_counter.wrapping_add(1);

        let slot = &mut self.lightning_arcs[idx];
        slot.from = from;
        slot.to = to;
        slot.duration_secs = dur;
        slot.remaining_secs = dur;
        slot.strobe_accum_secs = 0.0;
        slot.seed = seed;
        apply_lightning_segments(slot, 1.0);

        self.spawn_light_flash(
            to,
            Color::from_rgb(
                LIGHTNING_FLASH_RGB[0],
                LIGHTNING_FLASH_RGB[1],
                LIGHTNING_FLASH_RGB[2],
            ),
            LIGHTNING_FLASH_ENERGY,
            LIGHTNING_FLASH_RANGE_M,
            dur.clamp(0.10, 0.35),
        );
    }

    /// Spawn a pooled stylized glowing dash ghost / speed-afterimage streak oriented by `yaw_rad`.
    pub fn spawn_speed_afterimage(
        &mut self,
        pos: Vector3,
        yaw_rad: f32,
        color_slot: usize,
        duration_secs: f32,
    ) {
        if !pos.is_finite() {
            return;
        }
        let rem_snapshot = [
            self.afterimages[0].remaining_secs,
            self.afterimages[1].remaining_secs,
            self.afterimages[2].remaining_secs,
            self.afterimages[3].remaining_secs,
            self.afterimages[4].remaining_secs,
            self.afterimages[5].remaining_secs,
            self.afterimages[6].remaining_secs,
            self.afterimages[7].remaining_secs,
        ];
        let idx = pick_pool_slot_index(&rem_snapshot, &mut self.afterimage_cursor);
        let mat_idx = color_slot % VFX_COLOR_SLOT_COUNT;
        let dur = sanitize_non_neg(duration_secs, 0.24)
            .clamp(AFTERIMAGE_MIN_DURATION_SECS, AFTERIMAGE_MAX_DURATION_SECS);
        let safe_yaw = if yaw_rad.is_finite() { yaw_rad } else { 0.0 };

        let mat = &self.pillar_mats[mat_idx];
        let slot = &mut self.afterimages[idx];
        slot.pos = pos;
        slot.yaw_rad = safe_yaw;
        slot.duration_secs = dur;
        slot.remaining_secs = dur;

        if slot.body_mesh.is_instance_valid() {
            slot.body_mesh.set_material_override(mat);
        }
        if slot.tail_mesh.is_instance_valid() {
            slot.tail_mesh.set_material_override(mat);
        }
        if slot.root.is_instance_valid() {
            slot.root.set_global_position(pos);
            slot.root.set_rotation(Vector3::new(0.0, safe_yaw, 0.0));
            slot.root.set_scale(Vector3::ONE);
            slot.root.set_visible(true);
        }
    }

    /// Replay a remote peer's wearable ability VFX keyed directly off [`GEAR_CATALOG`] using
    /// existing pooled shockwaves, lightning arcs, afterimages, dynamic bounce lights, confetti,
    /// feathers, and styled MultiMesh particles (zero runtime allocations).
    pub fn spawn_remote_ability_vfx(&mut self, gear_idx: u16, pos: Vector3, yaw_rad: f32) {
        if !pos.is_finite() {
            return;
        }
        let spec = classify_remote_ability_vfx(gear_idx);
        let safe_yaw = if yaw_rad.is_finite() { yaw_rad } else { 0.0 };
        let (sy, cy) = safe_yaw.sin_cos();
        let fwd = Vector3::new(sy, 0.0, cy);
        let origin = pos + Vector3::new(0.0, 0.55, 0.0);
        let color = Color::from_rgba(spec.accent_rgb[0], spec.accent_rgb[1], spec.accent_rgb[2], 0.95);

        match spec.archetype {
            RemoteAbilityVfxArchetype::CelebrationConfetti => {
                self.emit_confetti(origin, spec.particle_count, 8.8);
                self.spawn_impact_shockwave(pos, spec.color_slot, spec.radius_m, 0.62, spec.with_pillar);
                self.spawn_light_flash(origin, color, 6.5, 14.0, 0.35);
            }
            RemoteAbilityVfxArchetype::LightningArc => {
                let target = origin + fwd * 7.5 + Vector3::new(0.0, 0.25, 0.0);
                self.spawn_lightning_arc(origin, target, 0.26);
                self.emit_directional(origin, fwd, 0.45, ParticleStyle::Spark, spec.particle_count, color, 11.5, 0.14, 2.3);
                self.spawn_impact_shockwave(pos, spec.color_slot, spec.radius_m, 0.44, spec.with_pillar);
            }
            RemoteAbilityVfxArchetype::TemporalPulse => {
                self.spawn_impact_shockwave(pos, spec.color_slot, spec.radius_m, 0.70, spec.with_pillar);
                self.emit_burst(origin, ParticleStyle::FloatingGlow, spec.particle_count, color, 4.6, 0.18, 2.2);
                self.spawn_light_flash(origin, color, 7.0, 15.0, 0.42);
            }
            RemoteAbilityVfxArchetype::DirectionalJet => {
                self.emit_directional(origin, fwd, 0.48, ParticleStyle::Smoke, spec.particle_count, color, 9.5, 0.26, 1.15);
                self.spawn_impact_shockwave(pos, spec.color_slot, spec.radius_m, 0.38, false);
                self.spawn_light_flash(origin, color, 3.8, 9.0, 0.24);
            }
            RemoteAbilityVfxArchetype::FeatherCloud => {
                self.emit_feather_burst(origin, spec.particle_count);
                self.spawn_impact_shockwave(pos, spec.color_slot, spec.radius_m, 0.42, false);
                self.spawn_light_flash(origin, color, 3.5, 8.5, 0.24);
            }
            RemoteAbilityVfxArchetype::HeadShockwave => {
                self.spawn_impact_shockwave(pos, spec.color_slot, spec.radius_m, 0.48, spec.with_pillar);
                self.emit_burst(origin, ParticleStyle::Spark, spec.particle_count, color, 8.2, 0.15, 2.0);
                self.spawn_light_flash(origin, color, 4.8, 10.5, 0.28);
            }
            RemoteAbilityVfxArchetype::FaceBeam => {
                self.emit_directional(origin + Vector3::new(0.0, 0.20, 0.0), fwd, 0.20, ParticleStyle::FloatingGlow, spec.particle_count, color, 12.0, 0.15, 2.3);
                self.spawn_impact_shockwave(origin, spec.color_slot, spec.radius_m * 0.72, 0.34, false);
                self.spawn_light_flash(origin + fwd * 1.4, color, 4.2, 9.5, 0.22);
            }
            RemoteAbilityVfxArchetype::BackPropulsion => {
                let exhaust = (Vector3::new(-sy, 0.45, -cy)).normalized();
                self.emit_directional(origin - fwd * 0.35, exhaust, 0.55, ParticleStyle::Smoke, spec.particle_count, color, 7.6, 0.28, 1.12);
                self.spawn_speed_afterimage(pos, safe_yaw, spec.color_slot, 0.28);
                self.spawn_light_flash(origin, color, 4.6, 10.0, 0.28);
            }
            RemoteAbilityVfxArchetype::PawsBurst => {
                self.spawn_impact_shockwave(pos, spec.color_slot, spec.radius_m, 0.42, false);
                self.spawn_speed_afterimage(pos, safe_yaw, spec.color_slot, 0.26);
                self.emit_burst(pos + Vector3::new(0.0, 0.22, 0.0), ParticleStyle::Spark, spec.particle_count, color, 7.2, 0.13, 1.85);
            }
            RemoteAbilityVfxArchetype::HandBlast => {
                let muzzle = origin + fwd * 0.65;
                self.emit_directional(muzzle, fwd, 0.38, ParticleStyle::Spark, spec.particle_count, color, 10.5, 0.16, 2.15);
                self.spawn_impact_shockwave(muzzle, spec.color_slot, spec.radius_m, 0.44, spec.with_pillar);
                self.spawn_light_flash(muzzle, color, 5.2, 11.5, 0.28);
            }
        }
    }

    /// Arm a crisp micro-hitstop freeze window clamped strictly to `0.0..=0.065 s`.
    pub fn trigger_hitstop(&mut self, secs: f32) {
        self.hitstop_secs = compute_hitstop_trigger(self.hitstop_secs, secs);
    }

    /// Advance micro-hitstop by `dt`; returns `true` while simulation should stay frozen for impact punch.
    pub fn consume_hitstop(&mut self, dt: f32) -> bool {
        consume_hitstop_step(&mut self.hitstop_secs, dt)
    }

    /// Trigger a full-screen edge radial impact flash impulse (`strength` clamped `0.0..=1.0`).
    pub fn trigger_screen_flash(&mut self, strength: f32, color_rgb: [f32; 3]) {
        if !strength.is_finite() || strength <= 0.0 {
            return;
        }
        let clamped = strength.clamp(0.0, 1.0);
        if clamped >= self.screen_flash_strength * 0.6 {
            self.screen_flash_color = [
                sanitize_non_neg(color_rgb[0], 1.0).min(1.5),
                sanitize_non_neg(color_rgb[1], 0.88).min(1.5),
                sanitize_non_neg(color_rgb[2], 0.35).min(1.5),
            ];
        }
        self.screen_flash_strength = self.screen_flash_strength.max(clamped);
    }

    /// Trigger an expanding full-screen temporal shockwave ripple (Time Freeze / Bullet Time / Shatter).
    pub fn trigger_time_ripple(&mut self) {
        self.screen_ripple_active = true;
        self.screen_ripple_progress = SCREEN_RIPPLE_INITIAL_PROGRESS;
    }

    /// Snapshot `(flash_strength, flash_color_rgb, ripple_progress)` for `screen_fx.gdshader`.
    pub fn screen_fx_snapshot(&self) -> (f32, [f32; 3], f32) {
        let ripple = if self.screen_ripple_active {
            self.screen_ripple_progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (
            self.screen_flash_strength.clamp(0.0, 1.0),
            self.screen_flash_color,
            ripple,
        )
    }

    /// Number of currently live pooled GPU particles (`0..=512`).
    pub fn active_particle_count(&self) -> usize {
        self.particles.len()
    }

    /// Number of currently active dynamic `OmniLight3D` flash lights (`0..=4`).
    pub fn active_light_count(&self) -> usize {
        self.lights
            .iter()
            .filter(|slot| slot.remaining_secs > 0.0)
            .count()
    }

    /// Number of currently active double-ring shockwave slots (`0..=3`).
    pub fn active_shockwave_count(&self) -> usize {
        self.shockwaves
            .iter()
            .filter(|slot| slot.remaining_secs > 0.0)
            .count()
    }

    /// Number of currently active jagged lightning arcs (`0..=6`).
    pub fn active_lightning_count(&self) -> usize {
        self.lightning_arcs
            .iter()
            .filter(|slot| slot.remaining_secs > 0.0)
            .count()
    }

    /// Number of currently active glowing speed-afterimage slots (`0..=8`).
    pub fn active_afterimage_count(&self) -> usize {
        self.afterimages
            .iter()
            .filter(|slot| slot.remaining_secs > 0.0)
            .count()
    }

    /// Step all active particles, dynamic lights, shockwaves, lightning arcs, afterimages, and screen FX.
    pub fn step(&mut self, dt: f32) {
        let dt_safe = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.step_particles(dt_safe);
        self.step_lights(dt_safe);
        self.step_shockwaves(dt_safe);
        self.step_lightning_arcs(dt_safe);
        self.step_afterimages(dt_safe);
        step_screen_fx_state(
            &mut self.screen_flash_strength,
            &mut self.screen_ripple_progress,
            &mut self.screen_ripple_active,
            dt_safe,
        );
    }

    /// Clear and hide all transient world VFX immediately (e.g., on teleport or reset).
    pub fn reset(&mut self) {
        self.particles.clear();
        self.particle_overwrite_cursor = 0;
        self.sync_particle_visible_count();

        for slot in &mut self.lights {
            slot.remaining_secs = 0.0;
            if slot.light.is_instance_valid() {
                slot.light.set_param(LightParam::ENERGY, 0.0);
                slot.light.set_visible(false);
            }
        }
        for slot in &mut self.shockwaves {
            slot.remaining_secs = 0.0;
            if slot.outer_ring.is_instance_valid() {
                slot.outer_ring.set_visible(false);
            }
            if slot.inner_ring.is_instance_valid() {
                slot.inner_ring.set_visible(false);
            }
            if slot.flash_pillar.is_instance_valid() {
                slot.flash_pillar.set_visible(false);
            }
        }
        for slot in &mut self.lightning_arcs {
            slot.remaining_secs = 0.0;
            for seg in &mut slot.segments {
                if seg.is_instance_valid() {
                    seg.set_visible(false);
                }
            }
        }
        for slot in &mut self.afterimages {
            slot.remaining_secs = 0.0;
            if slot.root.is_instance_valid() {
                slot.root.set_visible(false);
            }
        }
        self.hitstop_secs = 0.0;
        self.screen_flash_strength = 0.0;
        self.screen_ripple_progress = 0.0;
        self.screen_ripple_active = false;
    }

    /// Free the pooled VFX container root cleanly on scene shutdown (`exit_tree`).
    pub fn shutdown(&mut self) {
        self.particles.clear();
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }

    fn push_particle(&mut self, mut state: StyledParticleState) {
        let vis = step_styled_particle(&mut state, 0.0);
        if !vis.alive {
            return;
        }
        let idx = if self.particles.len() < WORLD_PARTICLE_POOL_CAP {
            let i = self.particles.len();
            self.particles.push(state);
            i
        } else {
            let i = self.particle_overwrite_cursor % WORLD_PARTICLE_POOL_CAP;
            self.particle_overwrite_cursor = (i + 1) % WORLD_PARTICLE_POOL_CAP;
            self.particles[i] = state;
            i
        };
        self.write_particle_instance(idx, &state, &vis);
    }

    fn write_particle_instance(
        &mut self,
        idx: usize,
        state: &StyledParticleState,
        vis: &StyledParticleVisual,
    ) {
        let basis = Basis::from_cols(
            arr_to_vec3(vis.basis_cols[0]),
            arr_to_vec3(vis.basis_cols[1]),
            arr_to_vec3(vis.basis_cols[2]),
        );
        let xf = Transform3D::new(basis, arr_to_vec3(state.pos));
        let col = Color::from_rgba(
            state.color_rgba[0],
            state.color_rgba[1],
            state.color_rgba[2],
            (state.color_rgba[3] * vis.alpha_scale).clamp(0.0, 1.0),
        );
        let life_frac = (1.0 - state.age_secs / state.max_life_secs.max(1.0e-4)).clamp(0.0, 1.0);
        let custom = Color::from_rgba(vis.glow_mult, life_frac, state.style.shader_id(), 1.0);
        let i = idx as i32;
        self.particle_mm.set_instance_transform(i, xf);
        self.particle_mm.set_instance_color(i, col);
        self.particle_mm.set_instance_custom_data(i, custom);
    }

    fn sync_particle_visible_count(&mut self) {
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    fn step_particles(&mut self, dt: f32) {
        if self.particles.is_empty() {
            return;
        }
        let mut i = 0;
        while i < self.particles.len() {
            let vis = step_styled_particle(&mut self.particles[i], dt);
            if !vis.alive {
                self.particles.swap_remove(i);
            } else {
                let state = self.particles[i];
                self.write_particle_instance(i, &state, &vis);
                i += 1;
            }
        }
        self.sync_particle_visible_count();
    }

    fn step_lights(&mut self, dt: f32) {
        for slot in &mut self.lights {
            if slot.remaining_secs <= 0.0 {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - dt).max(0.0);
            if !slot.light.is_instance_valid() {
                continue;
            }
            if slot.remaining_secs <= 0.0 {
                slot.light.set_param(LightParam::ENERGY, 0.0);
                slot.light.set_visible(false);
            } else {
                let frac = (slot.remaining_secs / slot.duration_secs.max(1.0e-4)).clamp(0.0, 1.0);
                slot.light
                    .set_param(LightParam::ENERGY, slot.peak_energy * frac * frac);
            }
        }
    }

    fn step_shockwaves(&mut self, dt: f32) {
        for slot in &mut self.shockwaves {
            if slot.remaining_secs <= 0.0 {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                if slot.outer_ring.is_instance_valid() {
                    slot.outer_ring.set_visible(false);
                }
                if slot.inner_ring.is_instance_valid() {
                    slot.inner_ring.set_visible(false);
                }
                if slot.flash_pillar.is_instance_valid() {
                    slot.flash_pillar.set_visible(false);
                }
            } else {
                let progress =
                    (1.0 - slot.remaining_secs / slot.duration_secs.max(1.0e-4)).clamp(0.0, 1.0);
                apply_shockwave_pose(slot, progress);
            }
        }
    }

    fn step_lightning_arcs(&mut self, dt: f32) {
        for slot in &mut self.lightning_arcs {
            if slot.remaining_secs <= 0.0 {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - dt).max(0.0);
            if slot.remaining_secs <= 0.0 {
                for seg in &mut slot.segments {
                    if seg.is_instance_valid() {
                        seg.set_visible(false);
                    }
                }
            } else {
                slot.strobe_accum_secs += dt;
                if slot.strobe_accum_secs >= LIGHTNING_STROBE_INTERVAL_SECS {
                    slot.strobe_accum_secs -= LIGHTNING_STROBE_INTERVAL_SECS;
                    slot.seed = slot.seed.wrapping_add(17);
                }
                let life_frac =
                    (slot.remaining_secs / slot.duration_secs.max(1.0e-4)).clamp(0.0, 1.0);
                apply_lightning_segments(slot, life_frac);
            }
        }
    }

    fn step_afterimages(&mut self, dt: f32) {
        for slot in &mut self.afterimages {
            if slot.remaining_secs <= 0.0 {
                continue;
            }
            slot.remaining_secs = (slot.remaining_secs - dt).max(0.0);
            if !slot.root.is_instance_valid() {
                continue;
            }
            if slot.remaining_secs <= 0.0 {
                slot.root.set_visible(false);
            } else {
                let progress =
                    (1.0 - slot.remaining_secs / slot.duration_secs.max(1.0e-4)).clamp(0.0, 1.0);
                let back_dir = Vector3::new(-slot.yaw_rad.sin(), 0.0, -slot.yaw_rad.cos());
                slot.pos += back_dir * (AFTERIMAGE_DRIFT_BACK_MPS * dt);
                let radial = (1.0 - progress).powf(1.25).clamp(0.04, 1.0);
                let streak_z = 1.0 + progress * 0.65;
                slot.root.set_global_position(slot.pos);
                slot.root.set_scale(Vector3::new(radial, radial, streak_z));
            }
        }
    }
}

fn make_shader_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<ShaderMaterial>,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visible(false);
    parent.add_child(&mi);
    mi
}

fn apply_shockwave_pose(slot: &mut ShockwaveSlot, progress: f32) {
    let ease_out = 1.0 - (1.0 - progress).powi(3);
    let outer_r = (0.45 + (slot.max_radius_m - 0.45) * ease_out).max(0.45);
    let outer_y = (0.55 * (1.0 - progress * 0.72)).max(0.08);
    if slot.outer_ring.is_instance_valid() {
        slot.outer_ring
            .set_global_position(slot.pos + Vector3::new(0.0, 0.14, 0.0));
        slot.outer_ring
            .set_rotation(Vector3::new(0.0, progress * 2.4, 0.0));
        slot.outer_ring
            .set_scale(Vector3::new(outer_r * 2.0, outer_y, outer_r * 2.0));
    }

    let inner_p = (progress * 1.15 - 0.08).clamp(0.0, 1.0);
    let inner_ease = 1.0 - (1.0 - inner_p).powi(2);
    let inner_r = (0.30 + (slot.max_radius_m * 0.74 - 0.30) * inner_ease).max(0.30);
    let inner_y = (0.42 * (1.0 - progress * 0.65)).max(0.06);
    if slot.inner_ring.is_instance_valid() {
        slot.inner_ring
            .set_global_position(slot.pos + Vector3::new(0.0, 0.28 + progress * 0.35, 0.0));
        slot.inner_ring
            .set_rotation(Vector3::new(0.0, -progress * 3.8, 0.0));
        slot.inner_ring
            .set_scale(Vector3::new(inner_r * 2.0, inner_y, inner_r * 2.0));
    }

    if slot.with_pillar && slot.flash_pillar.is_instance_valid() {
        let height_m = (slot.max_radius_m * 1.35).clamp(2.2, 12.0) * (0.45 + 0.55 * ease_out);
        let diam_m = (slot.max_radius_m * 0.34).clamp(0.45, 2.4) * (1.0 - progress).powf(1.4);
        let safe_diam = diam_m.max(0.04);
        slot.flash_pillar
            .set_global_position(slot.pos + Vector3::new(0.0, height_m * 0.5, 0.0));
        slot.flash_pillar
            .set_scale(Vector3::new(safe_diam, height_m, safe_diam));
    }
}

fn apply_lightning_segments(slot: &mut LightningArcSlot, life_frac: f32) {
    let pts = compute_lightning_zigzag_points(
        [slot.from.x, slot.from.y, slot.from.z],
        [slot.to.x, slot.to.y, slot.to.z],
        slot.seed,
    );
    let thickness = (LIGHTNING_BASE_THICKNESS_M * (0.35 + 0.85 * life_frac)).max(0.025);
    for (seg_idx, seg_mesh) in slot.segments.iter_mut().enumerate() {
        if !seg_mesh.is_instance_valid() {
            continue;
        }
        let a = arr_to_vec3(pts[seg_idx]);
        let b = arr_to_vec3(pts[seg_idx + 1]);
        let delta = b - a;
        let len = delta.length();
        if !len.is_finite() || len <= 1.0e-4 {
            seg_mesh.set_visible(false);
            continue;
        }
        let cols = basis_align_y_cols([delta.x, delta.y, delta.z]);
        let basis = Basis::from_cols(
            arr_to_vec3(cols[0]) * thickness,
            arr_to_vec3(cols[1]) * len,
            arr_to_vec3(cols[2]) * thickness,
        );
        seg_mesh.set_global_transform(Transform3D::new(basis, (a + b) * 0.5));
        seg_mesh.set_visible(true);
    }
}

#[inline]
fn dead_particle_visual() -> StyledParticleVisual {
    StyledParticleVisual {
        alive: false,
        basis_cols: [[0.0; 3]; 3],
        alpha_scale: 0.0,
        glow_mult: 0.0,
    }
}

#[inline]
fn advance_pos(pos: &mut [f32; 3], vel: [f32; 3], dt: f32) {
    pos[0] += vel[0] * dt;
    pos[1] += vel[1] * dt;
    pos[2] += vel[2] * dt;
}

#[inline]
fn vec3_len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

#[inline]
fn arr_to_vec3(v: [f32; 3]) -> Vector3 {
    Vector3::new(v[0], v[1], v[2])
}

#[inline]
fn sanitize_non_neg(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        fallback
    }
}

#[inline]
fn uniform_scale_cols(s: f32) -> [[f32; 3]; 3] {
    [[s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, s]]
}

fn velocity_aligned_basis_cols(vel: [f32; 3], radial: f32, axial: f32) -> [[f32; 3]; 3] {
    let [x, y, z] = basis_align_y_cols(vel);
    [
        [x[0] * radial, x[1] * radial, x[2] * radial],
        [y[0] * axial, y[1] * axial, y[2] * axial],
        [z[0] * radial, z[1] * radial, z[2] * radial],
    ]
}

/// Pure-Rust right-handed orthonormal basis columns `[col_x, col_y, col_z]` aligning `+Y` to `axis_y`.
fn basis_align_y_cols(axis_y: [f32; 3]) -> [[f32; 3]; 3] {
    let lsq = axis_y[0] * axis_y[0] + axis_y[1] * axis_y[1] + axis_y[2] * axis_y[2];
    let up = if lsq > 1.0e-6 && lsq.is_finite() {
        let inv = lsq.sqrt().recip();
        [axis_y[0] * inv, axis_y[1] * inv, axis_y[2] * inv]
    } else {
        [0.0, 1.0, 0.0]
    };
    let ref_v = if up[1].abs() < 0.92 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let rx = [
        ref_v[1] * up[2] - ref_v[2] * up[1],
        ref_v[2] * up[0] - ref_v[0] * up[2],
        ref_v[0] * up[1] - ref_v[1] * up[0],
    ];
    let rx_inv = (rx[0] * rx[0] + rx[1] * rx[1] + rx[2] * rx[2])
        .sqrt()
        .recip();
    let x = [rx[0] * rx_inv, rx[1] * rx_inv, rx[2] * rx_inv];
    let z = [
        x[1] * up[2] - x[2] * up[1],
        x[2] * up[0] - x[0] * up[2],
        x[0] * up[1] - x[1] * up[0],
    ];
    [x, up, z]
}

/// Pure-Rust right-handed YXZ Euler rotation matrix scaled by local `[sx, sy, sz]`.
fn euler_yxz_scaled_cols(euler_xyz_rad: [f32; 3], scale: [f32; 3]) -> [[f32; 3]; 3] {
    let (sx, cx) = euler_xyz_rad[0].sin_cos();
    let (sy, cy) = euler_xyz_rad[1].sin_cos();
    let (sz, cz) = euler_xyz_rad[2].sin_cos();

    let col_x = [
        (cy * cz + sy * sx * sz) * scale[0],
        (cx * sz) * scale[0],
        (-sy * cz + cy * sx * sz) * scale[0],
    ];
    let col_y = [
        (-cy * sz + sy * sx * cz) * scale[1],
        (cx * cz) * scale[1],
        (sy * sz + cy * sx * cz) * scale[1],
    ];
    let col_z = [(sy * cx) * scale[2], (-sx) * scale[2], (cy * cx) * scale[2]];
    [col_x, col_y, col_z]
}

/// Deterministic zero-allocation SplitMix64 generator returning `[0.0, 1.0)`.
fn next_det_unit(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f32) * (1.0 / ((1u32 << 24) as f32))
}

fn hash_u32_unit(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    ((x >> 8) as f32) * (1.0 / ((1u32 << 24) as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basis_det(c: [[f32; 3]; 3]) -> f32 {
        c[0][0] * (c[1][1] * c[2][2] - c[1][2] * c[2][1])
            - c[0][1] * (c[1][0] * c[2][2] - c[1][2] * c[2][0])
            + c[0][2] * (c[1][0] * c[2][1] - c[1][1] * c[2][0])
    }

    #[test]
    fn spark_applies_high_drag_velocity_stretch_and_hdr_glow() {
        let mut p = StyledParticleState {
            style: ParticleStyle::Spark,
            pos: [0.0, 1.0, 0.0],
            vel: [12.0, 6.0, 0.0],
            color_rgba: [1.0, 0.85, 0.25, 1.0],
            base_size_m: 0.16,
            age_secs: 0.0,
            max_life_secs: 0.5,
            glow: 2.0,
            phase_rad: 0.0,
        };
        let v0 = step_styled_particle(&mut p, 0.05);
        assert!(v0.alive);
        assert!(p.vel[0] < 10.0, "spark must experience high drag");
        let axial = vec3_len(v0.basis_cols[1]);
        let radial = vec3_len(v0.basis_cols[0]);
        assert!(axial > radial * 2.0, "spark must stretch along velocity");
        assert!(v0.glow_mult >= 1.8 && v0.glow_mult <= GLOW_MAX_MULT);
        assert!(basis_det(v0.basis_cols) > 0.0);

        let v_end = step_styled_particle(&mut p, 0.60);
        assert!(!v_end.alive);
    }

    #[test]
    fn confetti_has_low_gravity_flutter_and_flat_tumble() {
        let mut p = StyledParticleState {
            style: ParticleStyle::Confetti,
            pos: [0.0, 4.0, 0.0],
            vel: [0.0, 0.0, 0.0],
            color_rgba: [1.0, 0.2, 0.6, 1.0],
            base_size_m: 0.18,
            age_secs: 0.0,
            max_life_secs: 1.8,
            glow: 1.35,
            phase_rad: 0.0,
        };
        let v1 = step_styled_particle(&mut p, 0.10);
        assert!(v1.alive);
        // Low gravity 2.4 m/s^2 over 0.1 s -> vy ~= -0.24 m/s.
        assert!((p.vel[1] - (-CONFETTI_GRAVITY_MPS2 * 0.10)).abs() < 1e-3);
        // Lateral flutter moved X/Z even with zero initial horizontal velocity.
        assert!(p.pos[0].hypot(p.pos[2]) > 0.05);
        // Flat chip proportions: Y axis thinner than X and Z axes, right-handed.
        let sx = vec3_len(v1.basis_cols[0]);
        let sy = vec3_len(v1.basis_cols[1]);
        let sz = vec3_len(v1.basis_cols[2]);
        assert!(sy < sx * 0.25 && sy < sz * 0.25);
        assert!(basis_det(v1.basis_cols) > 0.0);
    }

    #[test]
    fn smoke_rises_buoyantly_and_expands_2_2x_while_fading() {
        let mut p = StyledParticleState {
            style: ParticleStyle::Smoke,
            pos: [0.0, 1.0, 0.0],
            vel: [0.0, 0.0, 0.0],
            color_rgba: [0.85, 0.85, 0.85, 1.0],
            base_size_m: 0.30,
            age_secs: 0.0,
            max_life_secs: 1.0,
            glow: 1.0,
            phase_rad: 0.0,
        };
        let v_start = step_styled_particle(&mut p, 0.02);
        let start_scale = vec3_len(v_start.basis_cols[0]);
        let mut last = v_start;
        for _ in 0..48 {
            last = step_styled_particle(&mut p, 0.02);
        }
        assert!(last.alive);
        let end_scale = vec3_len(last.basis_cols[0]);
        assert!(
            p.vel[1] > 0.0 && p.pos[1] > 1.2,
            "smoke must drift upward buoyantly"
        );
        assert!(
            end_scale > 0.30 * 2.1 && end_scale <= 0.30 * SMOKE_END_SCALE_MULT + 1e-4,
            "smoke should expand toward 2.2x, got {end_scale}"
        );
        assert!(end_scale > start_scale * 2.0);
        assert!(last.alpha_scale < v_start.alpha_scale * 0.1);
    }

    #[test]
    fn floating_glow_swirls_upward_with_zero_gravity_and_pulsing_radiance() {
        let mut p = StyledParticleState {
            style: ParticleStyle::FloatingGlow,
            pos: [0.0, 0.5, 0.0],
            vel: [0.0, 0.0, 0.0],
            color_rgba: [0.4, 0.95, 1.0, 1.0],
            base_size_m: 0.16,
            age_secs: 0.0,
            max_life_secs: 1.4,
            glow: 2.0,
            phase_rad: 0.0,
        };
        let mut min_glow = f32::INFINITY;
        let mut max_glow = 0.0_f32;
        for _ in 0..30 {
            let v = step_styled_particle(&mut p, 0.03);
            assert!(v.alive);
            min_glow = min_glow.min(v.glow_mult);
            max_glow = max_glow.max(v.glow_mult);
        }
        assert!(p.pos[1] > 1.4, "floating glow must rise upward");
        assert!(
            p.vel[1].abs() < 1e-5,
            "floating glow must have zero gravity"
        );
        assert!(
            max_glow > min_glow + 0.6,
            "floating glow must pulse brightly"
        );
    }

    #[test]
    fn splash_drops_under_brisk_gravity_and_stretches_along_arc() {
        let mut p = StyledParticleState {
            style: ParticleStyle::Splash,
            pos: [0.0, 2.0, 0.0],
            vel: [4.0, 5.0, 0.0],
            color_rgba: [0.75, 0.94, 1.0, 0.95],
            base_size_m: 0.15,
            age_secs: 0.0,
            max_life_secs: 0.7,
            glow: 1.4,
            phase_rad: 0.0,
        };
        let v = step_styled_particle(&mut p, 0.20);
        assert!(v.alive);
        // After 0.2 s at 16 m/s^2 gravity, vertical velocity drops sharply below initial 5.0 m/s.
        assert!(p.vel[1] < 2.2);
        let axial = vec3_len(v.basis_cols[1]);
        let radial = vec3_len(v.basis_cols[0]);
        assert!(
            axial > radial * 1.4,
            "splash droplet must elongate along velocity"
        );
        assert!(basis_det(v.basis_cols) > 0.0);
    }

    #[test]
    fn lightning_zigzag_is_deterministic_preserves_endpoints_and_offsets_midpoints() {
        let from = [1.0, 2.0, -3.0];
        let to = [9.0, 4.0, 5.0];
        let a = compute_lightning_zigzag_points(from, to, 42);
        let b = compute_lightning_zigzag_points(from, to, 42);
        let c = compute_lightning_zigzag_points(from, to, 43);

        assert_eq!(a, b, "same seed must produce identical lightning geometry");
        assert_eq!(a[0], from);
        assert_eq!(a[3], to);
        assert_ne!(a[1], c[1], "different seeds should vary bolt zigzag");

        // Midpoints must deviate laterally from the straight line between from and to.
        let straight_1 = [
            from[0] + (to[0] - from[0]) / 3.0,
            from[1] + (to[1] - from[1]) / 3.0,
            from[2] + (to[2] - from[2]) / 3.0,
        ];
        let dev = vec3_len([
            a[1][0] - straight_1[0],
            a[1][1] - straight_1[1],
            a[1][2] - straight_1[2],
        ]);
        assert!(
            dev >= 0.10 && dev <= 1.40,
            "unexpected lateral jitter {dev}"
        );
    }

    #[test]
    fn pool_rollover_prefers_inactive_slots_then_recycles_oldest_active() {
        let mut cursor = 0usize;
        let mut lights = [0.0_f32; DYNAMIC_LIGHT_POOL_CAP];

        // Fill all 4 light slots sequentially when inactive.
        for expected in 0..DYNAMIC_LIGHT_POOL_CAP {
            let idx = pick_pool_slot_index(&lights, &mut cursor);
            assert_eq!(idx, expected);
            lights[idx] = 0.10 + expected as f32 * 0.10;
        }
        // Saturated: slot 0 has smallest remaining lifetime (0.10 s), so it rolls over first.
        let recycled = pick_pool_slot_index(&lights, &mut cursor);
        assert_eq!(recycled, 0);

        // Ring pool (cap 3): inactive slot in middle is preferred over busy neighbors.
        let mut ring_cursor = 0usize;
        let rings = [0.35_f32, 0.0, 0.25];
        assert_eq!(pick_pool_slot_index(&rings, &mut ring_cursor), 1);
    }

    #[test]
    fn hitstop_clamps_to_max_and_holds_expected_frames() {
        let mut hs = compute_hitstop_trigger(0.0, 0.25);
        assert!((hs - HITSTOP_MAX_SECS).abs() < 1e-6);

        // Smaller trigger must not shorten active hitstop; NaN is ignored.
        hs = compute_hitstop_trigger(hs, 0.02);
        assert!((hs - HITSTOP_MAX_SECS).abs() < 1e-6);
        hs = compute_hitstop_trigger(hs, f32::NAN);
        assert!((hs - HITSTOP_MAX_SECS).abs() < 1e-6);

        // 0.045 s hitstop at 60 Hz (~0.0167 s/tick) holds for exactly 3 frames.
        let mut freeze = compute_hitstop_trigger(0.0, 0.045);
        let dt = 1.0 / 60.0;
        let mut held_frames = 0u32;
        while consume_hitstop_step(&mut freeze, dt) {
            held_frames += 1;
            assert!(held_frames <= 5, "hitstop must never stall indefinitely");
        }
        assert_eq!(held_frames, 3);
        assert_eq!(freeze, 0.0);
        assert!(!consume_hitstop_step(&mut freeze, dt));
    }

    #[test]
    fn screen_flash_decays_smoothly_and_time_ripple_completes_cleanly() {
        let mut flash = 0.85_f32;
        let mut ripple = SCREEN_RIPPLE_INITIAL_PROGRESS;
        let mut ripple_active = true;
        let dt = 1.0 / 60.0;

        let mut prev_flash = flash;
        for _ in 0..15 {
            step_screen_fx_state(&mut flash, &mut ripple, &mut ripple_active, dt);
            assert!(flash < prev_flash && flash > 0.0);
            prev_flash = flash;
            assert!(ripple_active && ripple > 0.0 && ripple < 1.0);
        }

        // Advance past ripple duration (~0.54 s) and flash settle window.
        for _ in 0..90 {
            step_screen_fx_state(&mut flash, &mut ripple, &mut ripple_active, dt);
        }
        assert_eq!(flash, 0.0);
        assert!(!ripple_active);
        assert_eq!(ripple, 0.0);
    }

    #[test]
    fn story_vfx_burst_budgets_fit_inside_world_pool_and_hitstop_cap() {
        assert!(FOGHORN_SMOKE_COUNT <= WORLD_PARTICLE_POOL_CAP);
        assert!(CLOCHE_SMOKE_COUNT + CLOCHE_CONFETTI_COUNT <= WORLD_PARTICLE_POOL_CAP);
        assert!(DECIBEL_SPARK_COUNT <= WORLD_PARTICLE_POOL_CAP);
        assert!(
            VENT_DUMP_CONFETTI_COUNT + VENT_DUMP_SMOKE_COUNT + VENT_DUMP_FEATHER_COUNT
                <= WORLD_PARTICLE_POOL_CAP
        );
        assert!(STORY_FINALE_CONFETTI_COUNT + STORY_FINALE_GLOW_COUNT <= WORLD_PARTICLE_POOL_CAP);

        // Hitstop stays strictly <= HITSTOP_MAX_SECS and is preserved without clamping.
        assert!(STORY_FINALE_HITSTOP_SECS > 0.0 && STORY_FINALE_HITSTOP_SECS <= HITSTOP_MAX_SECS);
        let triggered = compute_hitstop_trigger(0.0, STORY_FINALE_HITSTOP_SECS);
        assert!((triggered - STORY_FINALE_HITSTOP_SECS).abs() < 1.0e-6);

        // Shockwave and light parameters stay within canonical hardware-safe bounds.
        assert!(STORY_FINALE_SHOCKWAVE_RADIUS_M <= SHOCKWAVE_MAX_RADIUS_M);
        assert!(STORY_FINALE_SHOCKWAVE_SECS <= SHOCKWAVE_MAX_DURATION_SECS);
        assert!(FOGHORN_SHOCKWAVE_RADIUS_M <= SHOCKWAVE_MAX_RADIUS_M);
        assert!(DECIBEL_SHOCKWAVE_RADIUS_M <= SHOCKWAVE_MAX_RADIUS_M);
        assert!(STORY_FINALE_LIGHT_ENERGY <= LIGHT_MAX_ENERGY);
        assert!(STORY_FINALE_LIGHT_RANGE_M <= LIGHT_MAX_RANGE_M);
        assert!(CLOCHE_LIGHT_ENERGY <= LIGHT_MAX_ENERGY);
    }

    #[test]
    fn desk_drawer_and_trophy_launch_bursts_fit_inside_pool_cap() {
        let drawer_total = DESK_DRAWER_SMOKE_COUNT + DESK_DRAWER_GLOW_COUNT;
        let launch_total = TROPHY_LAUNCH_GLOW_COUNT + TROPHY_LAUNCH_CONFETTI_COUNT;
        assert_eq!(DESK_DRAWER_SMOKE_COUNT, 12);
        assert_eq!(DESK_DRAWER_GLOW_COUNT, 8);
        assert_eq!(TROPHY_LAUNCH_GLOW_COUNT, 14);
        assert_eq!(TROPHY_LAUNCH_CONFETTI_COUNT, 10);
        assert!(drawer_total <= WORLD_PARTICLE_POOL_CAP);
        assert!(launch_total <= WORLD_PARTICLE_POOL_CAP);
        assert!(drawer_total + launch_total <= WORLD_PARTICLE_POOL_CAP);
    }

    #[test]
    fn remote_ability_vfx_classifier_covers_all_150_gear_items_and_fallback() {
        for idx in 0..GEAR_CATALOG.len() {
            let spec = classify_remote_ability_vfx(idx as u16);
            assert!(spec.color_slot < VFX_COLOR_SLOT_COUNT);
            assert!(spec.radius_m.is_finite() && spec.radius_m >= SHOCKWAVE_MIN_RADIUS_M && spec.radius_m <= SHOCKWAVE_MAX_RADIUS_M);
            assert!(spec.particle_count > 0 && spec.particle_count <= WORLD_PARTICLE_POOL_CAP);
            for ch in spec.accent_rgb {
                assert!(ch.is_finite() && (0.0..=1.0).contains(&ch));
            }
        }
        assert_eq!(
            classify_remote_ability_vfx(GearKind::DiscoAfro as u16).archetype,
            RemoteAbilityVfxArchetype::CelebrationConfetti
        );
        assert_eq!(
            classify_remote_ability_vfx(GearKind::MjolnirHammer as u16).archetype,
            RemoteAbilityVfxArchetype::LightningArc
        );
        assert_eq!(
            classify_remote_ability_vfx(GearKind::ChronoStopwatch as u16).archetype,
            RemoteAbilityVfxArchetype::TemporalPulse
        );
        assert_eq!(
            classify_remote_ability_vfx(GearKind::LeafBlower as u16).archetype,
            RemoteAbilityVfxArchetype::DirectionalJet
        );
        assert_eq!(
            classify_remote_ability_vfx(GearKind::RoosterCrown as u16).archetype,
            RemoteAbilityVfxArchetype::FeatherCloud
        );
        assert_eq!(
            classify_remote_ability_vfx(u16::MAX).archetype,
            RemoteAbilityVfxArchetype::HeadShockwave
        );
    }
}
