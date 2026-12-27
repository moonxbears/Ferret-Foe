//! INI persistence for `user://game_settings.cfg` plus guarded Godot audio and display applicators.

use crate::game::audio::SFX_BUS_NAME;
use crate::game::music::MUSIC_BUS_NAME;
use crate::game::pa_system::PA_BUS_NAME;
use crate::game::save::atomic_io::{remove_user_file_if_exists, write_user_file_atomically};
use crate::game::settings::model::{
    BUS_MUTE_THRESHOLD_LINEAR, DEFAULT_UI_SCALE, GameSettings, GraphicsQuality, MAX_UI_SCALE,
    MIN_UI_SCALE, WindowModeSetting, linear_to_bus_db,
};
use godot::classes::display_server::{VSyncMode, WindowMode};
use godot::classes::file_access::ModeFlags;
use godot::classes::{AudioServer, DisplayServer, FileAccess, Node, Os, RenderingServer};
use godot::obj::{Gd, Singleton as _};
use godot::prelude::GString;
use std::fmt::Write as _;

/// Default `user://` file path storing global audio, display, and gameplay preferences.
pub const GAME_SETTINGS_PATH: &str = "user://game_settings.cfg";
const SETTINGS_SCHEMA_VERSION: u32 = 1;

fn push_kv(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push_str(" = ");
    out.push_str(value);
    out.push('\n');
}

fn push_f32(out: &mut String, key: &str, value: f32) {
    out.push_str(key);
    out.push_str(" = ");
    if write!(out, "{value:.3}").is_err() {
        out.push_str("0.000");
    }
    out.push('\n');
}

fn push_bool(out: &mut String, key: &str, value: bool) {
    push_kv(out, key, if value { "true" } else { "false" });
}

/// Serializes [`GameSettings`] into a deterministic, human-readable INI string.
pub fn serialize_game_settings(settings: &GameSettings) -> String {
    let mut safe = *settings;
    safe.clamp();

    let mut out = String::with_capacity(384);
    out.push_str("[meta]\n");
    push_kv(&mut out, "version", &SETTINGS_SCHEMA_VERSION.to_string());
    out.push('\n');

    out.push_str("[audio]\n");
    push_f32(&mut out, "master_volume", safe.master_volume);
    push_f32(&mut out, "sfx_volume", safe.sfx_volume);
    push_f32(&mut out, "music_volume", safe.music_volume);
    push_f32(&mut out, "pa_volume", safe.pa_volume);
    push_bool(&mut out, "mute_all", safe.mute_all);
    out.push('\n');

    out.push_str("[display]\n");
    push_kv(&mut out, "window_mode", safe.window_mode.id());
    push_bool(&mut out, "vsync_enabled", safe.vsync_enabled);
    push_kv(&mut out, "graphics_quality", safe.graphics_quality.id());
    push_f32(&mut out, "ui_scale", safe.ui_scale);
    out.push('\n');

    out.push_str("[gameplay]\n");
    push_f32(&mut out, "base_fov_deg", safe.base_fov_deg);
    push_bool(&mut out, "screen_shake_enabled", safe.screen_shake_enabled);
    push_bool(&mut out, "skip_cinematics", safe.skip_cinematics);
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Meta,
    Audio,
    Display,
    Gameplay,
    Unknown,
}

/// Deserializes `user://game_settings.cfg` text without panicking, clamping every value and
/// returning non-fatal warnings for unrecognized or malformed lines.
pub fn deserialize_game_settings(text: &str) -> (GameSettings, Vec<String>) {
    let mut settings = GameSettings::default();
    let mut warnings = Vec::new();
    let mut section = Section::None;

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            section = parse_section(line, line_no, &mut warnings);
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            warnings.push(format!("line {line_no}: expected 'key = value'"));
            continue;
        };
        let key = raw_key.trim();
        let val = raw_val.trim();
        match section {
            Section::Meta => parse_meta(key, val, line_no, &mut warnings),
            Section::Audio => parse_audio(key, val, line_no, &mut settings, &mut warnings),
            Section::Display => parse_display(key, val, line_no, &mut settings, &mut warnings),
            Section::Gameplay => parse_gameplay(key, val, line_no, &mut settings, &mut warnings),
            Section::None => {
                warnings.push(format!("line {line_no}: key '{key}' outside section"));
            }
            Section::Unknown => {}
        }
    }

    settings.clamp();
    (settings, warnings)
}

fn parse_section(line: &str, line_no: usize, warnings: &mut Vec<String>) -> Section {
    let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        warnings.push(format!("line {line_no}: malformed section header '{line}'"));
        return Section::Unknown;
    };
    match name.trim() {
        "meta" => Section::Meta,
        "audio" => Section::Audio,
        "display" => Section::Display,
        "gameplay" => Section::Gameplay,
        other => {
            warnings.push(format!("line {line_no}: unknown section '[{other}]'"));
            Section::Unknown
        }
    }
}

fn parse_meta(key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match key {
        "version" => match val.parse::<u32>() {
            Ok(v) if v == SETTINGS_SCHEMA_VERSION => {}
            Ok(v) => warnings.push(format!(
                "line {line_no}: settings version {v} differs from {SETTINGS_SCHEMA_VERSION}"
            )),
            Err(_) => warnings.push(format!("line {line_no}: invalid version '{val}'")),
        },
        other => warnings.push(format!("line {line_no}: unknown meta key '{other}'")),
    }
}

fn parse_audio(
    key: &str,
    val: &str,
    line_no: usize,
    settings: &mut GameSettings,
    warnings: &mut Vec<String>,
) {
    match key {
        "master_volume" => assign_f32(&mut settings.master_volume, key, val, line_no, warnings),
        "sfx_volume" => assign_f32(&mut settings.sfx_volume, key, val, line_no, warnings),
        "music_volume" => assign_f32(&mut settings.music_volume, key, val, line_no, warnings),
        "pa_volume" => assign_f32(&mut settings.pa_volume, key, val, line_no, warnings),
        "mute_all" => assign_bool(&mut settings.mute_all, key, val, line_no, warnings),
        other => warnings.push(format!("line {line_no}: unknown audio key '{other}'")),
    }
}

fn parse_display(
    key: &str,
    val: &str,
    line_no: usize,
    settings: &mut GameSettings,
    warnings: &mut Vec<String>,
) {
    match key {
        "window_mode" => match WindowModeSetting::from_id(val) {
            Some(mode) => settings.window_mode = mode,
            None => warnings.push(format!("line {line_no}: invalid window_mode '{val}'")),
        },
        "vsync_enabled" => assign_bool(&mut settings.vsync_enabled, key, val, line_no, warnings),
        "graphics_quality" => match GraphicsQuality::from_id(val) {
            Some(q) => settings.graphics_quality = q,
            None => warnings.push(format!("line {line_no}: invalid graphics_quality '{val}'")),
        },
        "ui_scale" => assign_f32(&mut settings.ui_scale, key, val, line_no, warnings),
        other => warnings.push(format!("line {line_no}: unknown display key '{other}'")),
    }
}

fn parse_gameplay(
    key: &str,
    val: &str,
    line_no: usize,
    settings: &mut GameSettings,
    warnings: &mut Vec<String>,
) {
    match key {
        "base_fov_deg" => assign_f32(&mut settings.base_fov_deg, key, val, line_no, warnings),
        "screen_shake_enabled" => {
            assign_bool(&mut settings.screen_shake_enabled, key, val, line_no, warnings);
        }
        "skip_cinematics" => {
            assign_bool(&mut settings.skip_cinematics, key, val, line_no, warnings);
        }
        other => warnings.push(format!("line {line_no}: unknown gameplay key '{other}'")),
    }
}

fn assign_f32(target: &mut f32, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match val.parse::<f32>() {
        Ok(parsed) if parsed.is_finite() => *target = parsed,
        _ => warnings.push(format!("line {line_no}: invalid float for '{key}': '{val}'")),
    }
}

fn assign_bool(target: &mut bool, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match val.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => *target = true,
        "false" | "0" | "no" => *target = false,
        _ => warnings.push(format!("line {line_no}: invalid bool for '{key}': '{val}'")),
    }
}

/// Atomically writes `settings` to `user://game_settings.cfg`.
pub fn save_game_settings_to_user_dir(settings: &GameSettings) -> Result<(), String> {
    let content = serialize_game_settings(settings);
    write_user_file_atomically(GAME_SETTINGS_PATH, &content)
}

/// Loads `user://game_settings.cfg` if present; otherwise returns canonical defaults.
pub fn load_game_settings_from_user_dir() -> (GameSettings, Vec<String>) {
    let path = GString::from(GAME_SETTINGS_PATH);
    if !FileAccess::file_exists(&path) {
        return (GameSettings::default(), Vec::new());
    }
    let Some(file) = FileAccess::open(&path, ModeFlags::READ) else {
        return (
            GameSettings::default(),
            vec![format!("failed to open {GAME_SETTINGS_PATH} for reading")],
        );
    };
    let text = file.get_as_text().to_string();
    deserialize_game_settings(&text)
}

/// Deletes `user://game_settings.cfg` if present. Returns `Ok(true)` when a file was removed.
pub fn delete_game_settings_in_user_dir() -> Result<bool, String> {
    remove_user_file_if_exists(GAME_SETTINGS_PATH)
}

/// Applies audio volume and mute preferences onto Godot's `AudioServer` buses (`Master`, `SFX`,
/// `Music`, `PA`), safely returning early in dummy-audio headless runs.
pub fn apply_audio_settings_to_server(settings: &GameSettings) {
    let mut safe = *settings;
    safe.clamp();

    let mut server = AudioServer::singleton();
    if server.get_bus_count() <= 0 {
        return;
    }

    let buses = [
        ("Master", safe.master_volume, safe.mute_all),
        (SFX_BUS_NAME, safe.sfx_volume, false),
        (MUSIC_BUS_NAME, safe.music_volume, false),
        (PA_BUS_NAME, safe.pa_volume, false),
    ];
    for (name, linear, extra_mute) in buses {
        let idx = server.get_bus_index(name);
        if idx < 0 {
            continue;
        }
        server.set_bus_volume_db(idx, linear_to_bus_db(linear));
        server.set_bus_mute(idx, extra_mute || linear <= BUS_MUTE_THRESHOLD_LINEAR);
    }
}

/// Returns `true` when running on a mobile OS (`Android` or `iOS`).
pub fn is_mobile_platform_os() -> bool {
    let os_name = Os::singleton().get_name().to_string();
    os_name == "Android" || os_name == "iOS"
}

/// Applies window mode and VSync onto Godot's `DisplayServer` when running with a live desktop
/// window and GPU `RenderingDevice` (no-op on Android/iOS and headless runs).
pub fn apply_display_settings_to_server(settings: &GameSettings) {
    if is_mobile_platform_os() {
        return;
    }
    let mut display = DisplayServer::singleton();
    if display.get_name() == GString::from("headless") {
        return;
    }
    if RenderingServer::singleton().get_rendering_device().is_none() {
        return;
    }
    let mode = match settings.window_mode {
        WindowModeSetting::Windowed => WindowMode::WINDOWED,
        WindowModeSetting::Borderless => WindowMode::FULLSCREEN,
        WindowModeSetting::Fullscreen => WindowMode::EXCLUSIVE_FULLSCREEN,
    };
    display.window_set_mode(mode);
    display.window_set_vsync_mode(if settings.vsync_enabled {
        VSyncMode::ENABLED
    } else {
        VSyncMode::DISABLED
    });
}

/// Applies the user-configured `ui_scale` factor onto the root `Window`'s `content_scale_factor`,
/// clamping non-finite or out-of-range values into `[MIN_UI_SCALE, MAX_UI_SCALE]`.
pub fn apply_ui_scale_to_window(root: &Gd<Node>, ui_scale: f32) {
    let clamped = if ui_scale.is_finite() {
        ui_scale.clamp(MIN_UI_SCALE, MAX_UI_SCALE)
    } else {
        DEFAULT_UI_SCALE
    };
    if let Some(mut win) = root.get_window() {
        win.set_content_scale_factor(clamped);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_ini_roundtrips_all_fields() {
        let expected = GameSettings {
            master_volume: 0.75,
            sfx_volume: 0.40,
            music_volume: 0.65,
            pa_volume: 0.90,
            mute_all: true,
            window_mode: WindowModeSetting::Borderless,
            vsync_enabled: false,
            graphics_quality: GraphicsQuality::Medium,
            ui_scale: 1.15,
            base_fov_deg: 74.0,
            screen_shake_enabled: false,
            skip_cinematics: true,
        };
        let encoded = serialize_game_settings(&expected);
        let (decoded, warnings) = deserialize_game_settings(&encoded);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(decoded, expected);
    }

    #[test]
    fn deserialize_collects_warnings_and_preserves_valid_values() {
        let raw = "\
[meta]
version = 99
[audio]
master_volume = not_a_float
sfx_volume = 2.5
music_volume = 0.30
mute_all = maybe
[display]
window_mode = ultra
vsync_enabled = false
ui_scale = 0.25
[gameplay]
base_fov_deg = 20.0
screen_shake_enabled = no
bogus_line
";
        let (decoded, warnings) = deserialize_game_settings(raw);
        assert!(warnings.len() >= 5, "expected warnings, got {warnings:?}");
        assert_eq!(decoded.master_volume, 1.0);
        assert_eq!(decoded.sfx_volume, 1.0);
        assert!((decoded.music_volume - 0.30).abs() < 1e-4);
        assert!(!decoded.mute_all);
        assert_eq!(decoded.window_mode, WindowModeSetting::Windowed);
        assert!(!decoded.vsync_enabled);
        assert_eq!(decoded.graphics_quality, GraphicsQuality::Auto);
        assert_eq!(decoded.ui_scale, MIN_UI_SCALE);
        assert_eq!(decoded.base_fov_deg, 58.0);
        assert!(!decoded.screen_shake_enabled);
    }
}
