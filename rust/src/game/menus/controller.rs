//! Unified `GameMenuController` owning the dedicated `GameMenuLayer` (`CanvasLayer` depth `40`)
//! and coordinating transitions across Main Menu, Escape Menu, Save/Load, Settings, and Multiplayer.

use crate::game::input::{InputManager, UiNavState};
use crate::game::menus::escape_menu::EscapeMenuOverlay;
use crate::game::menus::main_menu::MainMenuOverlay;
use crate::game::menus::multiplayer_modal::{MultiplayerAction, MultiplayerOverlay};
use crate::game::menus::save_load_modal::{SaveLoadAction, SaveLoadOverlay};
use crate::game::menus::settings_modal::{SettingsAction, SettingsOverlay};
use crate::game::menus::state::{
    EscapeMenuItem, GameMenuScreen, MainMenuItem, MenuCommand, MenuReturnTarget,
    MultiplayerMenuSnapshot, PauseStatusInfo, SaveLoadMode,
};
use crate::game::save::{SAVE_SLOT_COUNT, SaveSlotSummary};
use crate::game::settings::GameSettings;
use godot::classes::node::PhysicsInterpolationMode;
use godot::classes::{CanvasLayer, Node};
use godot::obj::NewAlloc as _;
use godot::prelude::Gd;

/// Canvas layer depth above gameplay HUD (`1`) and `ElevatorFloorPicker` (`35`), below `F3` (`50`).
pub const GAME_MENU_LAYER_INDEX: i32 = 40;

/// Single canonical coordinator for Main Menu, Escape Menu, Save/Load, Settings, and Multiplayer overlays.
pub struct GameMenuController {
    layer: Gd<CanvasLayer>,
    main_menu: MainMenuOverlay,
    escape_menu: EscapeMenuOverlay,
    save_load: SaveLoadOverlay,
    settings: SettingsOverlay,
    multiplayer: MultiplayerOverlay,
    screen: GameMenuScreen,
}

impl GameMenuController {
    /// Constructs the dedicated `GameMenuLayer` and pre-allocates all 5 menu overlays once.
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("GameMenuLayer");
        layer.set_layer(GAME_MENU_LAYER_INDEX);
        layer.set_physics_interpolation_mode(PhysicsInterpolationMode::OFF);
        parent.add_child(&layer);

        let main_menu = MainMenuOverlay::new(&mut layer);
        let escape_menu = EscapeMenuOverlay::new(&mut layer);
        let save_load = SaveLoadOverlay::new(&mut layer);
        let settings = SettingsOverlay::new(&mut layer);
        let multiplayer = MultiplayerOverlay::new(&mut layer);

        Self {
            layer,
            main_menu,
            escape_menu,
            save_load,
            settings,
            multiplayer,
            screen: GameMenuScreen::None,
        }
    }

    /// Returns the currently active menu screen.
    #[inline]
    pub const fn screen(&self) -> GameMenuScreen {
        self.screen
    }

    /// Returns `true` when any Main Menu, Escape Menu, Save/Load, or Settings screen is visible.
    #[inline]
    pub const fn is_open(&self) -> bool {
        !matches!(self.screen, GameMenuScreen::None)
    }

    /// Returns `true` when on the Main Menu or a sub-menu launched from the Main Menu.
    #[inline]
    pub const fn is_main_menu_flow(&self) -> bool {
        self.screen.is_main_menu_flow()
    }

    /// Opens the Main Menu screen.
    pub fn open_main_menu(&mut self) {
        self.set_screen(GameMenuScreen::MainMenu);
    }

    /// Opens the in-game Escape Menu screen.
    pub fn open_escape_menu(&mut self) {
        self.set_screen(GameMenuScreen::EscapeMenu);
    }

    /// Opens the multi-slot Save or Load modal, returning to `return_to` on Back.
    pub fn open_save_load(&mut self, mode: SaveLoadMode, return_to: MenuReturnTarget) {
        self.set_screen(GameMenuScreen::SaveLoad { mode, return_to });
    }

    /// Opens the unified Settings modal, returning to `return_to` on Back.
    pub fn open_settings(&mut self, return_to: MenuReturnTarget) {
        self.set_screen(GameMenuScreen::Settings { return_to });
    }

    /// Opens the Multiplayer Lobby modal, returning to `return_to` on Back.
    pub fn open_multiplayer(&mut self, return_to: MenuReturnTarget) {
        self.set_screen(GameMenuScreen::Multiplayer { return_to });
    }

    /// Pushes a pure-Rust lobby snapshot into the Multiplayer modal without changing `poll_and_refresh`.
    pub fn set_multiplayer_snapshot(&mut self, snap: MultiplayerMenuSnapshot) {
        self.multiplayer.set_snapshot(&snap);
    }

    /// Sets the local player's profile name and swatch color inside the Multiplayer modal.
    pub fn set_multiplayer_profile(&mut self, name: &str, color_idx: u8) {
        self.multiplayer.set_profile(name, color_idx);
    }

    /// Returns `true` when any text input field (`LineEdit`) inside an active menu has focus.
    pub fn is_text_input_focused(&self) -> bool {
        matches!(self.screen, GameMenuScreen::Multiplayer { .. })
            && self.multiplayer.is_text_input_focused()
    }

    /// Hides every menu overlay and returns to active gameplay.
    pub fn close_all(&mut self) {
        self.set_screen(GameMenuScreen::None);
    }

    /// Updates the status toast on whichever menu screen is currently visible.
    pub fn set_status_message(&mut self, msg: &str) {
        match self.screen {
            GameMenuScreen::None => {}
            GameMenuScreen::MainMenu => self.main_menu.set_status_message(msg),
            GameMenuScreen::EscapeMenu => self.escape_menu.set_status_message(msg),
            GameMenuScreen::SaveLoad { .. } => self.save_load.set_status_message(msg),
            GameMenuScreen::Settings { .. } => self.settings.set_status_message(msg),
            GameMenuScreen::Multiplayer { .. } => self.multiplayer.set_status_message(msg),
        }
    }

    /// Routes keyboard/gamepad navigation pulses to the active menu overlay.
    pub fn handle_nav(
        &mut self,
        nav: &UiNavState,
        settings: &mut GameSettings,
        input: &mut InputManager,
        summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT],
    ) -> Option<MenuCommand> {
        match self.screen {
            GameMenuScreen::None => None,
            GameMenuScreen::MainMenu => {
                let item = self.main_menu.handle_nav(nav)?;
                self.dispatch_main_menu_item(item)
            }
            GameMenuScreen::EscapeMenu => {
                let item = self.escape_menu.handle_nav(nav)?;
                self.dispatch_escape_menu_item(item)
            }
            GameMenuScreen::SaveLoad { return_to, .. } => {
                let action = self.save_load.handle_nav(nav, summaries)?;
                self.dispatch_save_load_action(action, return_to)
            }
            GameMenuScreen::Settings { return_to } => {
                let action = self.settings.handle_nav(nav, settings, input)?;
                self.dispatch_settings_action(action, return_to)
            }
            GameMenuScreen::Multiplayer { return_to } => {
                let action = self.multiplayer.handle_nav(nav)?;
                self.dispatch_multiplayer_action(action, return_to)
            }
        }
    }

    /// Polls clickable buttons and refreshes visible dirty state on the active menu screen.
    pub fn poll_and_refresh(
        &mut self,
        input: &mut InputManager,
        settings: &mut GameSettings,
        summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT],
        pause_info: &PauseStatusInfo,
    ) -> Option<MenuCommand> {
        match self.screen {
            GameMenuScreen::None => None,
            GameMenuScreen::MainMenu => {
                let item = self.main_menu.poll_and_refresh(input, summaries)?;
                self.dispatch_main_menu_item(item)
            }
            GameMenuScreen::EscapeMenu => {
                let item = self.escape_menu.poll_and_refresh(input, pause_info)?;
                self.dispatch_escape_menu_item(item)
            }
            GameMenuScreen::SaveLoad { return_to, .. } => {
                let action = self.save_load.poll_and_refresh(input, summaries)?;
                self.dispatch_save_load_action(action, return_to)
            }
            GameMenuScreen::Settings { return_to } => {
                let action = self.settings.poll_and_refresh(input, settings)?;
                self.dispatch_settings_action(action, return_to)
            }
            GameMenuScreen::Multiplayer { return_to } => {
                let from_main = return_to == MenuReturnTarget::MainMenu;
                let action = self.multiplayer.poll_and_refresh(input, from_main)?;
                self.dispatch_multiplayer_action(action, return_to)
            }
        }
    }

    /// Cleanly detaches and frees `GameMenuLayer` and all child overlays (`0` orphans).
    pub fn shutdown(&mut self) {
        self.screen = GameMenuScreen::None;
        if self.layer.is_instance_valid() {
            if let Some(mut parent) = self.layer.get_parent() {
                parent.remove_child(&self.layer);
            }
            self.layer.queue_free();
        }
    }

    fn set_screen(&mut self, next: GameMenuScreen) {
        self.screen = next;
        self.main_menu
            .set_visible(matches!(next, GameMenuScreen::MainMenu));
        self.escape_menu
            .set_visible(matches!(next, GameMenuScreen::EscapeMenu));
        match next {
            GameMenuScreen::SaveLoad { mode, .. } => self.save_load.set_visible(true, mode),
            _ => self.save_load.set_visible(false, SaveLoadMode::Load),
        }
        self.settings
            .set_visible(matches!(next, GameMenuScreen::Settings { .. }));
        self.multiplayer
            .set_visible(matches!(next, GameMenuScreen::Multiplayer { .. }));
    }

    fn navigate_back(&mut self, return_to: MenuReturnTarget) {
        match return_to {
            MenuReturnTarget::MainMenu => self.set_screen(GameMenuScreen::MainMenu),
            MenuReturnTarget::EscapeMenu => self.set_screen(GameMenuScreen::EscapeMenu),
            MenuReturnTarget::Gameplay => self.set_screen(GameMenuScreen::None),
        }
    }

    fn dispatch_main_menu_item(&mut self, item: MainMenuItem) -> Option<MenuCommand> {
        match item {
            MainMenuItem::NewGame => Some(MenuCommand::StartNewGame),
            MainMenuItem::Load => {
                self.open_save_load(SaveLoadMode::Load, MenuReturnTarget::MainMenu);
                None
            }
            MainMenuItem::Multiplayer => {
                self.open_multiplayer(MenuReturnTarget::MainMenu);
                None
            }
            MainMenuItem::Settings => {
                self.open_settings(MenuReturnTarget::MainMenu);
                None
            }
            MainMenuItem::Quit => Some(MenuCommand::QuitGame),
        }
    }

    fn dispatch_escape_menu_item(&mut self, item: EscapeMenuItem) -> Option<MenuCommand> {
        match item {
            EscapeMenuItem::Continue => Some(MenuCommand::ResumeGameplay),
            EscapeMenuItem::Multiplayer => {
                self.open_multiplayer(MenuReturnTarget::EscapeMenu);
                None
            }
            EscapeMenuItem::Save => {
                self.open_save_load(SaveLoadMode::Save, MenuReturnTarget::EscapeMenu);
                None
            }
            EscapeMenuItem::Load => {
                self.open_save_load(SaveLoadMode::Load, MenuReturnTarget::EscapeMenu);
                None
            }
            EscapeMenuItem::Settings => {
                self.open_settings(MenuReturnTarget::EscapeMenu);
                None
            }
            EscapeMenuItem::MainMenu => Some(MenuCommand::ReturnToMainMenu),
            EscapeMenuItem::Quit => Some(MenuCommand::QuitGame),
        }
    }

    fn dispatch_save_load_action(
        &mut self,
        action: SaveLoadAction,
        return_to: MenuReturnTarget,
    ) -> Option<MenuCommand> {
        match action {
            SaveLoadAction::Back => {
                self.navigate_back(return_to);
                None
            }
            SaveLoadAction::Save(slot) => Some(MenuCommand::SaveToSlot(slot)),
            SaveLoadAction::Load(slot) => Some(MenuCommand::LoadFromSlot(slot)),
            SaveLoadAction::Delete(slot) => Some(MenuCommand::DeleteSlot(slot)),
        }
    }

    fn dispatch_settings_action(
        &mut self,
        action: SettingsAction,
        return_to: MenuReturnTarget,
    ) -> Option<MenuCommand> {
        match action {
            SettingsAction::Back => {
                self.navigate_back(return_to);
                None
            }
            SettingsAction::Changed => Some(MenuCommand::ApplySettings),
            SettingsAction::ResetDefaults => Some(MenuCommand::ResetSettingsDefaults),
            SettingsAction::TestAudio => Some(MenuCommand::TestAudioSfx),
            SettingsAction::OpenControlsRemapping => {
                Some(MenuCommand::OpenControlsRemapping { return_to })
            }
        }
    }

    fn dispatch_multiplayer_action(
        &mut self,
        action: MultiplayerAction,
        return_to: MenuReturnTarget,
    ) -> Option<MenuCommand> {
        match action {
            MultiplayerAction::Back => {
                self.navigate_back(return_to);
                None
            }
            MultiplayerAction::Resume => Some(MenuCommand::ResumeGameplay),
            MultiplayerAction::Host {
                port,
                max_players,
                player_name,
                color_idx,
            } => Some(MenuCommand::HostMultiplayer {
                port,
                max_players,
                player_name,
                color_idx,
            }),
            MultiplayerAction::Join {
                target,
                player_name,
                color_idx,
            } => Some(MenuCommand::JoinMultiplayer {
                target,
                player_name,
                color_idx,
            }),
            MultiplayerAction::Disconnect => Some(MenuCommand::DisconnectMultiplayer),
            MultiplayerAction::TeleportToPeer(id) => Some(MenuCommand::TeleportToPeer(id)),
            MultiplayerAction::KickPeer(id) => Some(MenuCommand::KickPeer(id)),
            MultiplayerAction::CopyJoinCode(code) => Some(MenuCommand::CopyJoinCode(code)),
            MultiplayerAction::RefreshLanDiscovery => Some(MenuCommand::RefreshLanDiscovery),
            MultiplayerAction::UpdatePlayerProfile { name, color_idx } => {
                Some(MenuCommand::UpdatePlayerProfile { name, color_idx })
            }
        }
    }
}
