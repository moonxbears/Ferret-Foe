//! Pure-Rust game settings data model, unit-bounded clamping, and audio dB conversion (Godot-free).

/// Minimum linear audio bus gain (`0.0`).
pub const MIN_VOLUME_LINEAR: f32 = 0.0;
/// Maximum linear audio bus gain (`1.0`).
pub const MAX_VOLUME_LINEAR: f32 = 1.0;
/// UI stepper increment for linear audio bus gain (`5%`).
pub const VOLUME_STEP_LINEAR: f32 = 0.05;

/// Default Master bus linear gain.
pub const DEFAULT_MASTER_VOLUME: f32 = 1.0;
/// Default SFX bus linear gain.
pub const DEFAULT_SFX_VOLUME: f32 = 1.0;
/// Default Music bus linear gain.
pub const DEFAULT_MUSIC_VOLUME: f32 = 0.85;
/// Default PA loudspeaker bus linear gain.
pub const DEFAULT_PA_VOLUME: f32 = 1.0;

/// Minimum user-configurable UI scale factor (`75%`).
pub const MIN_UI_SCALE: f32 = 0.75;
/// Maximum user-configurable UI scale factor (`120%`).
pub const MAX_UI_SCALE: f32 = 1.20;
/// Default UI scale factor (`100%`).
pub const DEFAULT_UI_SCALE: f32 = 1.00;
/// UI stepper increment for UI scale factor (`5%`).
pub const UI_SCALE_STEP: f32 = 0.05;

/// Minimum user-configurable camera base vertical FOV in degrees.
pub const MIN_BASE_FOV_DEG: f32 = 58.0;
/// Maximum user-configurable camera base vertical FOV in degrees (`+8 deg` speed boost stays `<= 88 deg`).
pub const MAX_BASE_FOV_DEG: f32 = 80.0;
/// Default camera base vertical FOV in degrees (matches `OrbitCamera::BASE_FOV_DEG`).
pub const DEFAULT_BASE_FOV_DEG: f32 = 66.0;
/// UI stepper increment for camera base vertical FOV in degrees.
pub const BASE_FOV_STEP_DEG: f32 = 2.0;

/// Linear volume at or below this threshold mutes the corresponding audio bus.
pub const BUS_MUTE_THRESHOLD_LINEAR: f32 = 0.001;
/// Audio bus gain in dB assigned when muted or at/below [`BUS_MUTE_THRESHOLD_LINEAR`].
pub const BUS_MUTE_DB: f32 = -80.0;
/// Lowest audible dB floor applied to non-muted audio buses.
pub const BUS_MIN_AUDIBLE_DB: f32 = -60.0;

/// Window display mode selectable in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WindowModeSetting {
    #[default]
    Windowed,
    Borderless,
    Fullscreen,
}

impl WindowModeSetting {
    /// Complete ordered list of display modes.
    pub const ALL: [Self; 3] = [Self::Windowed, Self::Borderless, Self::Fullscreen];

    /// Stable INI identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Windowed => "windowed",
            Self::Borderless => "borderless",
            Self::Fullscreen => "fullscreen",
        }
    }

    /// Parse a stable INI identifier (case-insensitive).
    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "windowed" => Some(Self::Windowed),
            "borderless" => Some(Self::Borderless),
            "fullscreen" | "exclusive_fullscreen" => Some(Self::Fullscreen),
            _ => None,
        }
    }

    /// Human-readable label for UI buttons.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Windowed => "Windowed",
            Self::Borderless => "Borderless",
            Self::Fullscreen => "Fullscreen",
        }
    }

    /// Steps cyclically through [`Self::ALL`].
    pub const fn step(self, dir: i8) -> Self {
        let cur = match self {
            Self::Windowed => 0isize,
            Self::Borderless => 1,
            Self::Fullscreen => 2,
        };
        let delta = if dir < 0 { -1isize } else { 1isize };
        Self::ALL[(cur + delta).rem_euclid(Self::ALL.len() as isize) as usize]
    }
}

/// User-selectable graphics quality preset persisted in `user://game_settings.cfg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GraphicsQuality {
    #[default]
    Auto,
    Low,
    Medium,
    High,
}

/// Concrete resolved graphics tier applied at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolvedGraphicsQuality {
    Low,
    Medium,
    High,
}

impl GraphicsQuality {
    /// Complete ordered list of user-selectable quality modes.
    pub const ALL: [Self; 4] = [Self::Auto, Self::Low, Self::Medium, Self::High];

    /// Stable INI identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    /// Parse a stable INI identifier (case-insensitive).
    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    /// Human-readable label for UI buttons.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    /// Steps cyclically through [`Self::ALL`].
    pub const fn step(self, dir: i8) -> Self {
        let cur = match self {
            Self::Auto => 0isize,
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
        };
        let delta = if dir < 0 { -1isize } else { 1isize };
        Self::ALL[(cur + delta).rem_euclid(Self::ALL.len() as isize) as usize]
    }

    /// Resolves `Auto` to `High` on desktop and `Medium` on mobile (balanced for iPad 10th gen / modern tablets).
    pub const fn resolve(self, is_mobile_os: bool) -> ResolvedGraphicsQuality {
        match self {
            Self::Auto => {
                if is_mobile_os {
                    ResolvedGraphicsQuality::Medium
                } else {
                    ResolvedGraphicsQuality::High
                }
            }
            Self::Low => ResolvedGraphicsQuality::Low,
            Self::Medium => ResolvedGraphicsQuality::Medium,
            Self::High => ResolvedGraphicsQuality::High,
        }
    }
}

/// Persisted audio, display, and gameplay preferences independent of per-save progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameSettings {
    pub master_volume: f32,
    pub sfx_volume: f32,
    pub music_volume: f32,
    pub pa_volume: f32,
    pub mute_all: bool,
    pub window_mode: WindowModeSetting,
    pub vsync_enabled: bool,
    pub graphics_quality: GraphicsQuality,
    pub ui_scale: f32,
    pub base_fov_deg: f32,
    pub screen_shake_enabled: bool,
    pub skip_cinematics: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            master_volume: DEFAULT_MASTER_VOLUME,
            sfx_volume: DEFAULT_SFX_VOLUME,
            music_volume: DEFAULT_MUSIC_VOLUME,
            pa_volume: DEFAULT_PA_VOLUME,
            mute_all: false,
            window_mode: WindowModeSetting::default(),
            vsync_enabled: true,
            graphics_quality: GraphicsQuality::default(),
            ui_scale: DEFAULT_UI_SCALE,
            base_fov_deg: DEFAULT_BASE_FOV_DEG,
            screen_shake_enabled: true,
            skip_cinematics: false,
        }
    }
}

impl GameSettings {
    /// Clamps every numeric preference into its canonical valid range, replacing NaN/Inf with defaults.
    pub fn clamp(&mut self) {
        self.master_volume = clamp_finite(
            self.master_volume,
            MIN_VOLUME_LINEAR,
            MAX_VOLUME_LINEAR,
            DEFAULT_MASTER_VOLUME,
        );
        self.sfx_volume = clamp_finite(
            self.sfx_volume,
            MIN_VOLUME_LINEAR,
            MAX_VOLUME_LINEAR,
            DEFAULT_SFX_VOLUME,
        );
        self.music_volume = clamp_finite(
            self.music_volume,
            MIN_VOLUME_LINEAR,
            MAX_VOLUME_LINEAR,
            DEFAULT_MUSIC_VOLUME,
        );
        self.pa_volume = clamp_finite(
            self.pa_volume,
            MIN_VOLUME_LINEAR,
            MAX_VOLUME_LINEAR,
            DEFAULT_PA_VOLUME,
        );
        self.ui_scale = clamp_finite(self.ui_scale, MIN_UI_SCALE, MAX_UI_SCALE, DEFAULT_UI_SCALE);
        self.base_fov_deg = clamp_finite(
            self.base_fov_deg,
            MIN_BASE_FOV_DEG,
            MAX_BASE_FOV_DEG,
            DEFAULT_BASE_FOV_DEG,
        );
    }
}

/// Converts a linear gain (`0.0..=1.0`) to decibels (`-80.0` when muted, else `-60.0..=0.0`).
#[inline]
pub fn linear_to_bus_db(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= BUS_MUTE_THRESHOLD_LINEAR {
        return BUS_MUTE_DB;
    }
    let clamped = linear.clamp(BUS_MUTE_THRESHOLD_LINEAR, MAX_VOLUME_LINEAR);
    (20.0 * clamped.log10()).clamp(BUS_MIN_AUDIBLE_DB, 0.0)
}

/// Steps `value` by `delta`, rounds to 2 decimal places, and clamps into `[min, max]`.
#[inline]
pub fn step_clamped_f32(value: f32, delta: f32, min: f32, max: f32) -> f32 {
    let base = if value.is_finite() { value } else { min };
    (((base + delta) * 100.0).round() / 100.0).clamp(min, max)
}

#[inline]
fn clamp_finite(val: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if val.is_finite() {
        val.clamp(min, max)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_guards_nan_inf_and_bounds() {
        let mut s = GameSettings {
            master_volume: f32::NAN,
            sfx_volume: 4.5,
            music_volume: -0.5,
            pa_volume: f32::INFINITY,
            ui_scale: 2.5,
            base_fov_deg: 120.0,
            ..GameSettings::default()
        };
        s.clamp();
        assert_eq!(s.master_volume, DEFAULT_MASTER_VOLUME);
        assert_eq!(s.sfx_volume, MAX_VOLUME_LINEAR);
        assert_eq!(s.music_volume, MIN_VOLUME_LINEAR);
        assert_eq!(s.pa_volume, DEFAULT_PA_VOLUME);
        assert_eq!(s.ui_scale, MAX_UI_SCALE);
        assert_eq!(s.base_fov_deg, MAX_BASE_FOV_DEG);

        let mut low_and_non_finite = GameSettings {
            ui_scale: 0.2,
            ..GameSettings::default()
        };
        assert_eq!(GameSettings::default().ui_scale, DEFAULT_UI_SCALE);
        low_and_non_finite.clamp();
        assert_eq!(low_and_non_finite.ui_scale, MIN_UI_SCALE);
        low_and_non_finite.ui_scale = f32::NAN;
        low_and_non_finite.clamp();
        assert_eq!(low_and_non_finite.ui_scale, DEFAULT_UI_SCALE);
        low_and_non_finite.ui_scale = f32::INFINITY;
        low_and_non_finite.clamp();
        assert_eq!(low_and_non_finite.ui_scale, DEFAULT_UI_SCALE);
    }

    #[test]
    fn linear_to_bus_db_handles_mute_and_unity() {
        assert_eq!(linear_to_bus_db(0.0), BUS_MUTE_DB);
        assert_eq!(linear_to_bus_db(f32::NAN), BUS_MUTE_DB);
        assert_eq!(linear_to_bus_db(BUS_MUTE_THRESHOLD_LINEAR), BUS_MUTE_DB);
        assert!((linear_to_bus_db(1.0) - 0.0).abs() < 1e-4);
        assert!((linear_to_bus_db(0.5) - -6.0206).abs() < 0.01);
        assert!(linear_to_bus_db(0.01) >= BUS_MIN_AUDIBLE_DB);
    }

    #[test]
    fn window_mode_steps_cyclically_and_roundtrips_id() {
        assert_eq!(
            WindowModeSetting::Windowed.step(-1),
            WindowModeSetting::Fullscreen
        );
        assert_eq!(
            WindowModeSetting::Fullscreen.step(1),
            WindowModeSetting::Windowed
        );
        for mode in WindowModeSetting::ALL {
            assert_eq!(WindowModeSetting::from_id(mode.id()), Some(mode));
        }
        assert_eq!(WindowModeSetting::from_id("invalid"), None);
    }

    #[test]
    fn graphics_quality_steps_roundtrips_and_resolves_auto() {
        assert_eq!(GraphicsQuality::Auto.step(-1), GraphicsQuality::High);
        assert_eq!(GraphicsQuality::High.step(1), GraphicsQuality::Auto);
        for q in GraphicsQuality::ALL {
            assert_eq!(GraphicsQuality::from_id(q.id()), Some(q));
        }
        assert_eq!(GraphicsQuality::from_id("ultra"), None);
        assert_eq!(
            GraphicsQuality::Auto.resolve(false),
            ResolvedGraphicsQuality::High
        );
        assert_eq!(
            GraphicsQuality::Auto.resolve(true),
            ResolvedGraphicsQuality::Medium
        );
        assert_eq!(
            GraphicsQuality::Low.resolve(false),
            ResolvedGraphicsQuality::Low
        );
        assert_eq!(
            GraphicsQuality::High.resolve(true),
            ResolvedGraphicsQuality::High
        );
    }
}
