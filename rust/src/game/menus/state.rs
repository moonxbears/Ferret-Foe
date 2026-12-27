//! Pure-Rust menu navigation state machine, action commands, and launch-mode rules (Godot-free).

use crate::game::save::SaveSlotId;

/// Destination restored when closing a sub-menu (`Save/Load`, `Settings`, or `ControlsMenu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuReturnTarget {
    MainMenu,
    EscapeMenu,
    Gameplay,
}

/// Mode controlling whether [`super::save_load_modal::SaveLoadOverlay`] writes or reads slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaveLoadMode {
    Save,
    Load,
}

/// High-level multiplayer session state rendered by [`super::multiplayer_modal::MultiplayerOverlay`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MultiplayerSessionStatus {
    #[default]
    Offline,
    Host,
    Connecting,
    Client,
}

/// Single player row shown in the live multiplayer roster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiplayerRosterEntry {
    pub id: u16,
    pub name: String,
    pub color_idx: u8,
    pub is_local: bool,
    pub is_host: bool,
    pub ping_ms: u16,
    pub landmark_name: &'static str,
    pub platform_tag: String,
}

/// Discovered LAN lobby entry displayed in the Nearby LAN Games list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanLobbyEntry {
    pub host_name: String,
    pub addr_str: String,
    pub join_code: String,
    pub player_count: u8,
    pub max_players: u8,
    pub host_game_version: String,
    pub host_platform: String,
    pub is_compatible: bool,
}

/// Godot-free UI snapshot pushed into [`super::controller::GameMenuController::set_multiplayer_snapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MultiplayerMenuSnapshot {
    pub status: MultiplayerSessionStatus,
    pub local_id: u16,
    pub local_name: String,
    pub local_color_idx: u8,
    pub host_name: String,
    pub bound_port: Option<u16>,
    pub lan_addr_str: String,
    pub join_code: String,
    pub max_players: u8,
    pub ping_ms: u16,
    pub status_text: String,
    pub last_error: String,
    pub game_version: String,
    pub local_platform: String,
    pub roster: Vec<MultiplayerRosterEntry>,
    pub lan_sessions: Vec<LanLobbyEntry>,
}

/// Currently visible screen owned by [`super::controller::GameMenuController`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameMenuScreen {
    #[default]
    None,
    MainMenu,
    EscapeMenu,
    SaveLoad {
        mode: SaveLoadMode,
        return_to: MenuReturnTarget,
    },
    Settings {
        return_to: MenuReturnTarget,
    },
    Multiplayer {
        return_to: MenuReturnTarget,
    },
}

impl GameMenuScreen {
    /// Stable identifier used in `debug_menu_state()`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::MainMenu => "main_menu",
            Self::EscapeMenu => "escape_menu",
            Self::SaveLoad {
                mode: SaveLoadMode::Save,
                ..
            } => "save",
            Self::SaveLoad {
                mode: SaveLoadMode::Load,
                ..
            } => "load",
            Self::Settings { .. } => "settings",
            Self::Multiplayer { .. } => "multiplayer",
        }
    }

    /// Returns `true` when the active screen originates from the Main Menu backdrop.
    pub const fn is_main_menu_flow(self) -> bool {
        matches!(
            self,
            Self::MainMenu
                | Self::SaveLoad {
                    return_to: MenuReturnTarget::MainMenu,
                    ..
                }
                | Self::Settings {
                    return_to: MenuReturnTarget::MainMenu,
                }
                | Self::Multiplayer {
                    return_to: MenuReturnTarget::MainMenu,
                }
        )
    }
}

/// Ordered items on the Main Menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum MainMenuItem {
    NewGame = 0,
    Load = 1,
    Multiplayer = 2,
    Settings = 3,
    Quit = 4,
}

impl MainMenuItem {
    pub const COUNT: usize = 5;
    pub const ALL: [Self; Self::COUNT] = [
        Self::NewGame,
        Self::Load,
        Self::Multiplayer,
        Self::Settings,
        Self::Quit,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::NewGame => "NEW GAME",
            Self::Load => "LOAD",
            Self::Multiplayer => "MULTIPLAYER",
            Self::Settings => "SETTINGS",
            Self::Quit => "QUIT",
        }
    }
}

/// Ordered items on the in-game Escape Menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum EscapeMenuItem {
    Continue = 0,
    Multiplayer = 1,
    Save = 2,
    Load = 3,
    Settings = 4,
    MainMenu = 5,
    Quit = 6,
}

impl EscapeMenuItem {
    pub const COUNT: usize = 7;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Continue,
        Self::Multiplayer,
        Self::Save,
        Self::Load,
        Self::Settings,
        Self::MainMenu,
        Self::Quit,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Continue => "CONTINUE",
            Self::Multiplayer => "MULTIPLAYER",
            Self::Save => "SAVE",
            Self::Load => "LOAD",
            Self::Settings => "SETTINGS",
            Self::MainMenu => "MAIN MENU",
            Self::Quit => "QUIT",
        }
    }
}

/// Semantic command emitted by [`super::controller::GameMenuController`] to `FrizzyFoeGame`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuCommand {
    StartNewGame,
    ResumeGameplay,
    SaveToSlot(SaveSlotId),
    LoadFromSlot(SaveSlotId),
    DeleteSlot(SaveSlotId),
    ApplySettings,
    ResetSettingsDefaults,
    TestAudioSfx,
    OpenControlsRemapping { return_to: MenuReturnTarget },
    HostMultiplayer {
        port: u16,
        max_players: u8,
        player_name: String,
        color_idx: u8,
    },
    JoinMultiplayer {
        target: String,
        player_name: String,
        color_idx: u8,
    },
    DisconnectMultiplayer,
    TeleportToPeer(u16),
    KickPeer(u16),
    CopyJoinCode(String),
    RefreshLanDiscovery,
    UpdatePlayerProfile {
        name: String,
        color_idx: u8,
    },
    ReturnToMainMenu,
    QuitGame,
}

/// Lightweight live status snapshot displayed inside the Escape Menu card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseStatusInfo {
    pub landmark_name: &'static str,
    pub chaos_score: u64,
    pub story_phase_label: &'static str,
    pub shinies_deposited: u8,
    pub trophies_found: usize,
    pub is_multiplayer: bool,
}

/// Wraps linear focus selection across `0..count` for vertical navigation `delta_y`.
#[inline]
pub fn step_linear_focus(current: usize, count: usize, delta_y: i8) -> usize {
    if count == 0 {
        return 0;
    }
    let clamped = current.min(count - 1) as isize;
    let delta = if delta_y < 0 {
        -1
    } else if delta_y > 0 {
        1
    } else {
        0
    };
    (clamped + delta).rem_euclid(count as isize) as usize
}

/// Rising-edge detector for polling Godot `Button::is_pressed()` states cleanly.
#[inline]
pub fn poll_edge(is_down: bool, prev_down: &mut bool) -> bool {
    let fired = is_down && !*prev_down;
    *prev_down = is_down;
    fired
}

/// Determines whether the game boots onto the Main Menu instead of jumping straight into gameplay.
///
/// Interactive launches (`!is_script_run && !automated_run && !has_story_stage`) open the Main Menu.
/// Scripted headless tests (`--script`) and automated runs bypass it unless `--show-main-menu` is
/// explicitly passed; `--skip-main-menu` always bypasses it.
pub const fn should_start_on_main_menu(
    is_script_run: bool,
    automated_run: bool,
    has_story_stage: bool,
    cli_force_main_menu: bool,
    cli_skip_main_menu: bool,
) -> bool {
    if cli_skip_main_menu {
        return false;
    }
    if cli_force_main_menu {
        return true;
    }
    !is_script_run && !automated_run && !has_story_stage
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_focus_wraps_cleanly_in_both_directions() {
        assert_eq!(step_linear_focus(0, 4, -1), 3);
        assert_eq!(step_linear_focus(3, 4, 1), 0);
        assert_eq!(step_linear_focus(1, 6, 1), 2);
        assert_eq!(step_linear_focus(0, 6, 0), 0);
        assert_eq!(step_linear_focus(2, 0, 1), 0);
        assert_eq!(step_linear_focus(99, 4, 0), 3);
    }

    #[test]
    fn startup_main_menu_truth_table_respects_interactive_and_cli_flags() {
        assert!(should_start_on_main_menu(false, false, false, false, false));
        assert!(!should_start_on_main_menu(true, false, false, false, false));
        assert!(!should_start_on_main_menu(false, true, false, false, false));
        assert!(!should_start_on_main_menu(false, false, true, false, false));
        assert!(should_start_on_main_menu(true, true, true, true, false));
        assert!(!should_start_on_main_menu(false, false, false, true, true));
        assert!(!should_start_on_main_menu(false, false, false, false, true));
    }

    #[test]
    fn screen_flow_labels_and_origin_helpers_match_spec() {
        assert_eq!(MainMenuItem::COUNT, 5);
        assert_eq!(MainMenuItem::NewGame.label(), "NEW GAME");
        assert_eq!(MainMenuItem::Load.label(), "LOAD");
        assert_eq!(MainMenuItem::Multiplayer.label(), "MULTIPLAYER");
        assert_eq!(MainMenuItem::Settings.label(), "SETTINGS");
        assert_eq!(MainMenuItem::Quit.label(), "QUIT");

        assert_eq!(EscapeMenuItem::COUNT, 7);
        assert_eq!(EscapeMenuItem::Continue.label(), "CONTINUE");
        assert_eq!(EscapeMenuItem::Multiplayer.label(), "MULTIPLAYER");
        assert_eq!(EscapeMenuItem::Save.label(), "SAVE");
        assert_eq!(EscapeMenuItem::Load.label(), "LOAD");
        assert_eq!(EscapeMenuItem::Settings.label(), "SETTINGS");
        assert_eq!(EscapeMenuItem::MainMenu.label(), "MAIN MENU");
        assert_eq!(EscapeMenuItem::Quit.label(), "QUIT");

        assert!(GameMenuScreen::MainMenu.is_main_menu_flow());
        assert!(
            GameMenuScreen::Settings {
                return_to: MenuReturnTarget::MainMenu
            }
            .is_main_menu_flow()
        );
        assert!(
            !GameMenuScreen::Settings {
                return_to: MenuReturnTarget::EscapeMenu
            }
            .is_main_menu_flow()
        );
        assert!(
            GameMenuScreen::Multiplayer {
                return_to: MenuReturnTarget::MainMenu
            }
            .is_main_menu_flow()
        );
        assert!(
            !GameMenuScreen::Multiplayer {
                return_to: MenuReturnTarget::EscapeMenu
            }
            .is_main_menu_flow()
        );
        assert_eq!(
            GameMenuScreen::Multiplayer {
                return_to: MenuReturnTarget::EscapeMenu
            }
            .id(),
            "multiplayer"
        );
        assert!(!GameMenuScreen::EscapeMenu.is_main_menu_flow());
    }

    #[test]
    fn poll_edge_fires_once_per_press() {
        let mut prev = false;
        assert!(!poll_edge(false, &mut prev));
        assert!(poll_edge(true, &mut prev));
        assert!(!poll_edge(true, &mut prev));
        assert!(!poll_edge(false, &mut prev));
        assert!(poll_edge(true, &mut prev));
    }

    #[test]
    fn multiplayer_menu_snapshot_stores_version_platform_and_compatibility_fields() {
        let snap = MultiplayerMenuSnapshot {
            status: MultiplayerSessionStatus::Offline,
            game_version: String::from("0.1.0"),
            local_platform: String::from("Linux"),
            roster: vec![MultiplayerRosterEntry {
                id: 1,
                name: String::from("Alex"),
                color_idx: 2,
                is_local: false,
                is_host: true,
                ping_ms: 14,
                landmark_name: "Apple Orchard",
                platform_tag: String::from("Windows"),
            }],
            lan_sessions: vec![LanLobbyEntry {
                host_name: String::from("Alex"),
                addr_str: String::from("192.168.1.10:7777"),
                join_code: String::from("FRIZ-AAAA-BBBB-CCCC"),
                player_count: 2,
                max_players: 8,
                host_game_version: String::from("0.2.0"),
                host_platform: String::from("macOS"),
                is_compatible: false,
            }],
            ..MultiplayerMenuSnapshot::default()
        };
        assert_eq!(snap.game_version, "0.1.0");
        assert_eq!(snap.local_platform, "Linux");
        assert_eq!(snap.roster[0].platform_tag, "Windows");
        assert_eq!(snap.lan_sessions[0].host_game_version, "0.2.0");
        assert_eq!(snap.lan_sessions[0].host_platform, "macOS");
        assert!(!snap.lan_sessions[0].is_compatible);
    }
}
