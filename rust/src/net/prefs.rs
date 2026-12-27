//! Persistent local multiplayer preferences (`user://multiplayer_prefs.cfg`).
//!
//! Pure INI serialization/deserialization is Godot-free and unit-tested under `cargo test`.
//! File reads use Godot's `FileAccess`; writes route through the canonical atomic writer
//! [`crate::game::save::atomic_io::write_user_file_atomically`].

use crate::game::save::atomic_io::write_user_file_atomically;
use crate::net::{DEFAULT_MP_PORT, clamp_color_idx, sanitize_player_name};
use godot::classes::FileAccess;
use godot::classes::file_access::ModeFlags;
use godot::prelude::GString;
use std::fmt::Write as _;

/// Canonical `user://` path for multiplayer preferences.
pub const MULTIPLAYER_PREFS_PATH: &str = "user://multiplayer_prefs.cfg";

/// Persisted user preferences for hosting and joining multiplayer sessions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiplayerPrefs {
    /// Preferred sanitized player display name.
    pub player_name: String,
    /// Preferred color index into `crate::net::PLAYER_COLOR_RGB`.
    pub color_idx: u8,
    /// Last used UDP host port.
    pub last_port: u16,
    /// Last joined target string (join code, `IP:port`, or hostname).
    pub last_target: String,
}

impl Default for MultiplayerPrefs {
    fn default() -> Self {
        Self {
            player_name: "Ferret".to_string(),
            color_idx: 0,
            last_port: DEFAULT_MP_PORT,
            last_target: String::new(),
        }
    }
}

impl MultiplayerPrefs {
    /// Serializes preferences into a clean INI string.
    pub fn serialize(&self) -> String {
        let mut out = String::with_capacity(128);
        let name = sanitize_player_name(&self.player_name);
        let color = clamp_color_idx(self.color_idx);
        let port = if self.last_port == 0 {
            DEFAULT_MP_PORT
        } else {
            self.last_port
        };
        let target: String = self
            .last_target
            .chars()
            .filter(|ch| !ch.is_control())
            .collect();
        let _ = writeln!(out, "[multiplayer]");
        let _ = writeln!(out, "player_name = {name}");
        let _ = writeln!(out, "color_idx = {color}");
        let _ = writeln!(out, "last_port = {port}");
        let _ = writeln!(out, "last_target = {}", target.trim());
        out
    }

    /// Parses preferences from INI text, defaulting any missing or invalid field cleanly.
    pub fn deserialize(text: &str) -> Self {
        let mut prefs = Self::default();
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = val.trim();
            match key {
                "player_name" => prefs.player_name = sanitize_player_name(val),
                "color_idx" => {
                    if let Ok(idx) = val.parse::<u8>() {
                        prefs.color_idx = clamp_color_idx(idx);
                    }
                }
                "last_port" => {
                    if let Ok(port) = val.parse::<u16>()
                        && port > 0
                    {
                        prefs.last_port = port;
                    }
                }
                "last_target" => {
                    prefs.last_target = val.chars().filter(|ch| !ch.is_control()).collect();
                }
                _ => {}
            }
        }
        prefs
    }

    /// Loads preferences from `user://multiplayer_prefs.cfg`, returning defaults if absent.
    pub fn load_from_user_dir() -> Self {
        let gpath = GString::from(MULTIPLAYER_PREFS_PATH);
        if !FileAccess::file_exists(&gpath) {
            return Self::default();
        }
        let Some(file) = FileAccess::open(&gpath, ModeFlags::READ) else {
            return Self::default();
        };
        let text = file.get_as_text().to_string();
        Self::deserialize(&text)
    }

    /// Atomically saves preferences to `user://multiplayer_prefs.cfg`.
    pub fn save_to_user_dir(&self) -> Result<(), String> {
        write_user_file_atomically(MULTIPLAYER_PREFS_PATH, &self.serialize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_round_trip_and_sanitize() {
        let prefs = MultiplayerPrefs {
            player_name: "  Slinky\n  ".to_string(),
            color_idx: 19,
            last_port: 8888,
            last_target: "FRIZ-1234-5678-90AB".to_string(),
        };
        let text = prefs.serialize();
        let parsed = MultiplayerPrefs::deserialize(&text);
        assert_eq!(parsed.player_name, "Slinky");
        assert_eq!(parsed.color_idx, clamp_color_idx(19));
        assert_eq!(parsed.last_port, 8888);
        assert_eq!(parsed.last_target, "FRIZ-1234-5678-90AB");
    }

    #[test]
    fn prefs_reject_zero_port_and_missing_keys() {
        let parsed = MultiplayerPrefs::deserialize("[multiplayer]\nlast_port = 0\n");
        assert_eq!(parsed.last_port, DEFAULT_MP_PORT);
        assert_eq!(parsed.player_name, "Ferret");
    }
}
