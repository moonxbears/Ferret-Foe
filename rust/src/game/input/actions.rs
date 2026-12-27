//! Pure Rust input action taxonomy, device/controller family metadata, and portable
//! keyboard, mouse, and gamepad binding descriptors (Godot-free).

/// Logical grouping for actions displayed in the Controls menu and HUD prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionCategory {
    Movement,
    Gameplay,
    AbilitiesAndCamera,
    Menus,
}

impl ActionCategory {
    pub const ALL: [ActionCategory; 4] = [
        Self::Movement,
        Self::Gameplay,
        Self::AbilitiesAndCamera,
        Self::Menus,
    ];

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Movement => "Movement",
            Self::Gameplay => "Gameplay",
            Self::AbilitiesAndCamera => "Abilities & Camera",
            Self::Menus => "Menus",
        }
    }
}

/// Canonical gameplay and menu actions across the island, gyms, and overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum GameAction {
    MoveForward = 0,
    MoveBackward = 1,
    MoveLeft = 2,
    MoveRight = 3,
    Jump = 4,
    Sprint = 5,
    Crouch = 6,
    Interact = 7,
    Attack = 8,
    Dook = 9,
    Ragdoll = 10,
    Respawn = 11,
    WearableAbility = 12,
    CycleAbility = 13,
    DetonateSplatiens = 14,
    CameraZoomIn = 15,
    CameraZoomOut = 16,
    CameraZoomCycle = 17,
    CancelEvent = 18,
    NextLandmark = 19,
    ToggleMap = 20,
    ToggleJournal = 21,
    ToggleWardrobe = 22,
    ToggleControls = 23,
    PauseBack = 24,
    PauseMenu = 25,
}

impl GameAction {
    pub const COUNT: usize = 26;

    pub const ALL: [GameAction; Self::COUNT] = [
        Self::MoveForward,
        Self::MoveBackward,
        Self::MoveLeft,
        Self::MoveRight,
        Self::Jump,
        Self::Sprint,
        Self::Crouch,
        Self::Interact,
        Self::Attack,
        Self::Dook,
        Self::Ragdoll,
        Self::Respawn,
        Self::WearableAbility,
        Self::CycleAbility,
        Self::DetonateSplatiens,
        Self::CameraZoomIn,
        Self::CameraZoomOut,
        Self::CameraZoomCycle,
        Self::CancelEvent,
        Self::NextLandmark,
        Self::ToggleMap,
        Self::ToggleJournal,
        Self::ToggleWardrobe,
        Self::ToggleControls,
        Self::PauseBack,
        Self::PauseMenu,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::MoveForward => "move_forward",
            Self::MoveBackward => "move_backward",
            Self::MoveLeft => "move_left",
            Self::MoveRight => "move_right",
            Self::Jump => "jump",
            Self::Sprint => "sprint",
            Self::Crouch => "crouch",
            Self::Interact => "interact",
            Self::Attack => "attack",
            Self::Dook => "dook",
            Self::Ragdoll => "ragdoll",
            Self::Respawn => "respawn",
            Self::WearableAbility => "wearable_ability",
            Self::CycleAbility => "cycle_ability",
            Self::DetonateSplatiens => "detonate_splatiens",
            Self::CameraZoomIn => "camera_zoom_in",
            Self::CameraZoomOut => "camera_zoom_out",
            Self::CameraZoomCycle => "camera_zoom_cycle",
            Self::CancelEvent => "cancel_event",
            Self::NextLandmark => "next_landmark",
            Self::ToggleMap => "toggle_map",
            Self::ToggleJournal => "toggle_journal",
            Self::ToggleWardrobe => "toggle_wardrobe",
            Self::ToggleControls => "toggle_controls",
            Self::PauseBack => "pause_back",
            Self::PauseMenu => "pause_menu",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let trimmed = id.trim();
        Self::ALL.into_iter().find(|action| action.id() == trimmed)
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::MoveForward => "Move Forward",
            Self::MoveBackward => "Move Backward",
            Self::MoveLeft => "Move Left",
            Self::MoveRight => "Move Right",
            Self::Jump => "Jump",
            Self::Sprint => "Sprint",
            Self::Crouch => "Crouch / Slam",
            Self::Interact => "Interact / Grab",
            Self::Attack => "Attack / Tailwhip",
            Self::Dook => "Dook",
            Self::Ragdoll => "Ragdoll Flop",
            Self::Respawn => "Respawn",
            Self::WearableAbility => "Wearable Ability",
            Self::CycleAbility => "Cycle Ability",
            Self::DetonateSplatiens => "Detonate Splatiens",
            Self::CameraZoomIn => "Camera Zoom In",
            Self::CameraZoomOut => "Camera Zoom Out",
            Self::CameraZoomCycle => "Cycle Camera Zoom",
            Self::CancelEvent => "Cancel Event",
            Self::NextLandmark => "Next Landmark",
            Self::ToggleMap => "Toggle Map",
            Self::ToggleJournal => "Toggle Journal",
            Self::ToggleWardrobe => "Toggle Wardrobe",
            Self::ToggleControls => "Controls Menu",
            Self::PauseBack => "Pause / Back",
            Self::PauseMenu => "Pause / Escape Menu",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::MoveForward => "Move the ferret forward relative to the camera.",
            Self::MoveBackward => "Move the ferret backward relative to the camera.",
            Self::MoveLeft => "Strafe or steer left relative to the camera.",
            Self::MoveRight => "Strafe or steer right relative to the camera.",
            Self::Jump => "Leap upward, vault props, or confirm in menus.",
            Self::Sprint => "Run faster across the island and boost ride speed.",
            Self::Crouch => "Crouch low or slam down while airborne.",
            Self::Interact => "Bite, grab props, mount rides, or interact with targets.",
            Self::Attack => "Pounce, headbutt, or perform a trick ride tailwhip.",
            Self::Dook => "Let out a chaotic ferret dook to startle nearby NPCs.",
            Self::Ragdoll => "Toggle full floppy ragdoll physics on demand.",
            Self::Respawn => "Reset to the nearest safe spawn point.",
            Self::WearableAbility => "Trigger the active wearable gear ability (hold for alt).",
            Self::CycleAbility => "Switch between equipped wearable abilities.",
            Self::DetonateSplatiens => "Detonate all planted Splatien charges immediately.",
            Self::CameraZoomIn => "Pull the third-person camera closer.",
            Self::CameraZoomOut => "Push the third-person camera farther back.",
            Self::CameraZoomCycle => "Cycle camera distance between close, normal, and wide.",
            Self::CancelEvent => "Cancel the currently active race or challenge.",
            Self::NextLandmark => "Cycle the active map landmark beacon.",
            Self::ToggleMap => "Open or close the island map overlay.",
            Self::ToggleJournal => "Open or close the activity journal.",
            Self::ToggleWardrobe => "Open or close the wearable wardrobe studio.",
            Self::ToggleControls => "Open or close the Controls & Keybinds menu.",
            Self::PauseBack => "Close the active menu or return back (protected).",
            Self::PauseMenu => "Open or close the Pause / Escape menu (Save, Load, Settings).",
        }
    }

    pub const fn category(self) -> ActionCategory {
        match self {
            Self::MoveForward
            | Self::MoveBackward
            | Self::MoveLeft
            | Self::MoveRight
            | Self::Jump
            | Self::Sprint
            | Self::Crouch => ActionCategory::Movement,
            Self::Interact
            | Self::Attack
            | Self::Dook
            | Self::Ragdoll
            | Self::Respawn
            | Self::CancelEvent => ActionCategory::Gameplay,
            Self::WearableAbility
            | Self::CycleAbility
            | Self::DetonateSplatiens
            | Self::CameraZoomIn
            | Self::CameraZoomOut
            | Self::CameraZoomCycle
            | Self::NextLandmark => ActionCategory::AbilitiesAndCamera,
            Self::ToggleMap
            | Self::ToggleJournal
            | Self::ToggleWardrobe
            | Self::ToggleControls
            | Self::PauseBack
            | Self::PauseMenu => ActionCategory::Menus,
        }
    }

    /// Concise on-screen touch button label used when `InputDeviceKind::Touch` is active.
    pub const fn touch_label(self) -> &'static str {
        match self {
            Self::MoveForward => "Stick ↑",
            Self::MoveBackward => "Stick ↓",
            Self::MoveLeft => "Stick ←",
            Self::MoveRight => "Stick →",
            Self::Jump => "Jump",
            Self::Sprint => "Sprint",
            Self::Crouch => "Crouch",
            Self::Interact => "Bite",
            Self::Attack => "Attack",
            Self::Dook => "Dook",
            Self::Ragdoll => "Flop",
            Self::Respawn => "Respawn",
            Self::WearableAbility => "Ability",
            Self::CycleAbility => "Cycle",
            Self::DetonateSplatiens => "Detonate",
            Self::CameraZoomIn => "Zoom +",
            Self::CameraZoomOut => "Zoom -",
            Self::CameraZoomCycle => "Zoom",
            Self::CancelEvent => "Cancel",
            Self::NextLandmark => "Next Pin",
            Self::ToggleMap => "Map",
            Self::ToggleJournal => "Journal",
            Self::ToggleWardrobe => "Wardrobe",
            Self::ToggleControls => "Controls",
            Self::PauseBack => "Back",
            Self::PauseMenu => "Pause",
        }
    }

    /// True for directional actions typically driven by an analog stick axis.
    pub const fn is_axis_action(self) -> bool {
        matches!(
            self,
            Self::MoveForward | Self::MoveBackward | Self::MoveLeft | Self::MoveRight
        )
    }

    /// True for navigation actions protected from unbinding or stealing so menus never soft-lock.
    pub const fn is_required_nav(self) -> bool {
        matches!(self, Self::PauseBack)
    }
}

/// Active player input modality used to choose prompt badges, touch visibility, and focus indicators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputDeviceKind {
    KeyboardMouse,
    Gamepad,
    Touch,
}

impl InputDeviceKind {
    pub const fn id(self) -> &'static str {
        match self {
            Self::KeyboardMouse => "KeyboardMouse",
            Self::Gamepad => "Gamepad",
            Self::Touch => "Touch",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::KeyboardMouse => "Keyboard & Mouse",
            Self::Gamepad => "Controller",
            Self::Touch => "Touch",
        }
    }
}

/// Detected or overridden controller glyph family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControllerFamily {
    Xbox,
    PlayStation,
    Nintendo,
    Generic,
}

impl ControllerFamily {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Xbox => "Xbox",
            Self::PlayStation => "PlayStation",
            Self::Nintendo => "Nintendo",
            Self::Generic => "Gamepad",
        }
    }

    /// Physical button used for menu Confirm (Nintendo uses East = `A`; Xbox/PS use South = `A`/`✕`).
    pub const fn ui_confirm_button(self) -> PadButton {
        match self {
            Self::Nintendo => PadButton::East,
            Self::Xbox | Self::PlayStation | Self::Generic => PadButton::South,
        }
    }

    /// Physical button used for menu Back/Cancel (Nintendo uses South = `B`; Xbox/PS use East = `B`/`○`).
    pub const fn ui_cancel_button(self) -> PadButton {
        match self {
            Self::Nintendo => PadButton::South,
            Self::Xbox | Self::PlayStation | Self::Generic => PadButton::East,
        }
    }

    /// Physical button used for secondary menu action (Delete / Reset / Test Sound).
    pub const fn ui_secondary_button(self) -> PadButton {
        PadButton::West
    }

    /// Physical button used for tertiary menu action (Unbind / Defaults / Replay).
    pub const fn ui_tertiary_button(self) -> PadButton {
        PadButton::North
    }

    pub const fn ui_tab_prev_button(self) -> PadButton {
        PadButton::LeftShoulder
    }

    pub const fn ui_tab_next_button(self) -> PadButton {
        PadButton::RightShoulder
    }

    pub const fn ui_confirm_label(self) -> &'static str {
        self.ui_confirm_button().label(self)
    }

    pub const fn ui_cancel_label(self) -> &'static str {
        self.ui_cancel_button().label(self)
    }

    pub const fn ui_secondary_label(self) -> &'static str {
        self.ui_secondary_button().label(self)
    }

    pub const fn ui_tertiary_label(self) -> &'static str {
        self.ui_tertiary_button().label(self)
    }

    pub const fn ui_tab_prev_label(self) -> &'static str {
        self.ui_tab_prev_button().label(self)
    }

    pub const fn ui_tab_next_label(self) -> &'static str {
        self.ui_tab_next_button().label(self)
    }
}

/// Detect controller family from Godot/SDL joypad name (case-insensitive substring match).
pub fn detect_controller_family(name: &str) -> ControllerFamily {
    let lower = name.to_ascii_lowercase();
    if lower.contains("playstation")
        || lower.contains("dualshock")
        || lower.contains("dualsense")
        || lower.contains("sony")
        || lower.contains("ps4")
        || lower.contains("ps5")
        || lower.contains("ps3")
    {
        return ControllerFamily::PlayStation;
    }
    if lower.contains("nintendo")
        || lower.contains("switch")
        || lower.contains("joy-con")
        || lower.contains("joycon")
        || lower.contains("pro controller")
    {
        return ControllerFamily::Nintendo;
    }
    if lower.contains("xbox")
        || lower.contains("xinput")
        || lower.contains("x-box")
        || lower.contains("microsoft")
        || lower.contains("360")
    {
        return ControllerFamily::Xbox;
    }
    ControllerFamily::Generic
}

/// User-selectable glyph display preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControllerGlyphStyle {
    Auto,
    Xbox,
    PlayStation,
    Nintendo,
}

impl ControllerGlyphStyle {
    pub const ALL: [ControllerGlyphStyle; 4] = [
        Self::Auto,
        Self::Xbox,
        Self::PlayStation,
        Self::Nintendo,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Xbox => "xbox",
            Self::PlayStation => "playstation",
            Self::Nintendo => "nintendo",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "xbox" => Some(Self::Xbox),
            "playstation" | "ps" | "sony" => Some(Self::PlayStation),
            "nintendo" | "switch" => Some(Self::Nintendo),
            _ => None,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Xbox => "Xbox",
            Self::PlayStation => "PlayStation",
            Self::Nintendo => "Nintendo",
        }
    }

    pub const fn resolve(self, detected: ControllerFamily) -> ControllerFamily {
        match self {
            Self::Auto => detected,
            Self::Xbox => ControllerFamily::Xbox,
            Self::PlayStation => ControllerFamily::PlayStation,
            Self::Nintendo => ControllerFamily::Nintendo,
        }
    }
}

/// Portable binding slot category for rebind UI and capture mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BindingSlot {
    KeyboardMouse,
    Gamepad,
}

/// Portable keyboard key codes decoupled from Godot enums.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    Space,
    Shift,
    Ctrl,
    Alt,
    Tab,
    Enter,
    Escape,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    BracketLeft,
    BracketRight,
    Minus,
    Equal,
    Comma,
    Period,
    Slash,
    Semicolon,
    Apostrophe,
    QuoteLeft,
    Backslash,
}

impl KeyCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::H => "H",
            Self::I => "I",
            Self::J => "J",
            Self::K => "K",
            Self::L => "L",
            Self::M => "M",
            Self::N => "N",
            Self::O => "O",
            Self::P => "P",
            Self::Q => "Q",
            Self::R => "R",
            Self::S => "S",
            Self::T => "T",
            Self::U => "U",
            Self::V => "V",
            Self::W => "W",
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
            Self::Num0 => "0",
            Self::Num1 => "1",
            Self::Num2 => "2",
            Self::Num3 => "3",
            Self::Num4 => "4",
            Self::Num5 => "5",
            Self::Num6 => "6",
            Self::Num7 => "7",
            Self::Num8 => "8",
            Self::Num9 => "9",
            Self::Space => "Space",
            Self::Shift => "Shift",
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Tab => "Tab",
            Self::Enter => "Enter",
            Self::Escape => "Escape",
            Self::Backspace => "Backspace",
            Self::Delete => "Delete",
            Self::Up => "Up",
            Self::Down => "Down",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::F1 => "F1",
            Self::F2 => "F2",
            Self::F3 => "F3",
            Self::F4 => "F4",
            Self::F5 => "F5",
            Self::F6 => "F6",
            Self::F7 => "F7",
            Self::F8 => "F8",
            Self::F9 => "F9",
            Self::F10 => "F10",
            Self::F11 => "F11",
            Self::F12 => "F12",
            Self::BracketLeft => "BracketLeft",
            Self::BracketRight => "BracketRight",
            Self::Minus => "Minus",
            Self::Equal => "Equal",
            Self::Comma => "Comma",
            Self::Period => "Period",
            Self::Slash => "Slash",
            Self::Semicolon => "Semicolon",
            Self::Apostrophe => "Apostrophe",
            Self::QuoteLeft => "QuoteLeft",
            Self::Backslash => "Backslash",
        }
    }

    pub fn from_str_id(s: &str) -> Option<Self> {
        match s.trim() {
            "A" => Some(Self::A),
            "B" => Some(Self::B),
            "C" => Some(Self::C),
            "D" => Some(Self::D),
            "E" => Some(Self::E),
            "F" => Some(Self::F),
            "G" => Some(Self::G),
            "H" => Some(Self::H),
            "I" => Some(Self::I),
            "J" => Some(Self::J),
            "K" => Some(Self::K),
            "L" => Some(Self::L),
            "M" => Some(Self::M),
            "N" => Some(Self::N),
            "O" => Some(Self::O),
            "P" => Some(Self::P),
            "Q" => Some(Self::Q),
            "R" => Some(Self::R),
            "S" => Some(Self::S),
            "T" => Some(Self::T),
            "U" => Some(Self::U),
            "V" => Some(Self::V),
            "W" => Some(Self::W),
            "X" => Some(Self::X),
            "Y" => Some(Self::Y),
            "Z" => Some(Self::Z),
            "0" => Some(Self::Num0),
            "1" => Some(Self::Num1),
            "2" => Some(Self::Num2),
            "3" => Some(Self::Num3),
            "4" => Some(Self::Num4),
            "5" => Some(Self::Num5),
            "6" => Some(Self::Num6),
            "7" => Some(Self::Num7),
            "8" => Some(Self::Num8),
            "9" => Some(Self::Num9),
            "Space" => Some(Self::Space),
            "Shift" => Some(Self::Shift),
            "Ctrl" => Some(Self::Ctrl),
            "Alt" => Some(Self::Alt),
            "Tab" => Some(Self::Tab),
            "Enter" => Some(Self::Enter),
            "Escape" => Some(Self::Escape),
            "Backspace" => Some(Self::Backspace),
            "Delete" => Some(Self::Delete),
            "Up" => Some(Self::Up),
            "Down" => Some(Self::Down),
            "Left" => Some(Self::Left),
            "Right" => Some(Self::Right),
            "PageUp" => Some(Self::PageUp),
            "PageDown" => Some(Self::PageDown),
            "F1" => Some(Self::F1),
            "F2" => Some(Self::F2),
            "F3" => Some(Self::F3),
            "F4" => Some(Self::F4),
            "F5" => Some(Self::F5),
            "F6" => Some(Self::F6),
            "F7" => Some(Self::F7),
            "F8" => Some(Self::F8),
            "F9" => Some(Self::F9),
            "F10" => Some(Self::F10),
            "F11" => Some(Self::F11),
            "F12" => Some(Self::F12),
            "BracketLeft" => Some(Self::BracketLeft),
            "BracketRight" => Some(Self::BracketRight),
            "Minus" => Some(Self::Minus),
            "Equal" => Some(Self::Equal),
            "Comma" => Some(Self::Comma),
            "Period" => Some(Self::Period),
            "Slash" => Some(Self::Slash),
            "Semicolon" => Some(Self::Semicolon),
            "Apostrophe" => Some(Self::Apostrophe),
            "QuoteLeft" => Some(Self::QuoteLeft),
            "Backslash" => Some(Self::Backslash),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Escape => "Esc",
            Self::Backspace => "Bksp",
            Self::Delete => "Del",
            Self::Up => "↑",
            Self::Down => "↓",
            Self::Left => "←",
            Self::Right => "→",
            Self::PageUp => "PgUp",
            Self::PageDown => "PgDn",
            Self::BracketLeft => "[",
            Self::BracketRight => "]",
            Self::Minus => "-",
            Self::Equal => "=",
            Self::Comma => ",",
            Self::Period => ".",
            Self::Slash => "/",
            Self::Semicolon => ";",
            Self::Apostrophe => "'",
            Self::QuoteLeft => "`",
            Self::Backslash => "\\",
            _ => self.as_str(),
        }
    }
}

/// Portable mouse buttons and scroll wheel directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
    WheelUp,
    WheelDown,
    XButton1,
    XButton2,
}

impl MouseBtn {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Middle => "Middle",
            Self::WheelUp => "WheelUp",
            Self::WheelDown => "WheelDown",
            Self::XButton1 => "XButton1",
            Self::XButton2 => "XButton2",
        }
    }

    pub fn from_str_id(s: &str) -> Option<Self> {
        match s.trim() {
            "Left" => Some(Self::Left),
            "Right" => Some(Self::Right),
            "Middle" => Some(Self::Middle),
            "WheelUp" => Some(Self::WheelUp),
            "WheelDown" => Some(Self::WheelDown),
            "XButton1" => Some(Self::XButton1),
            "XButton2" => Some(Self::XButton2),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Left => "LMB",
            Self::Right => "RMB",
            Self::Middle => "MMB",
            Self::WheelUp => "Wheel ↑",
            Self::WheelDown => "Wheel ↓",
            Self::XButton1 => "MB4",
            Self::XButton2 => "MB5",
        }
    }
}

/// Keyboard or mouse binding descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyMouseBinding {
    Key(KeyCode),
    Mouse(MouseBtn),
}

impl KeyMouseBinding {
    pub fn serialize(self) -> String {
        match self {
            Self::Key(code) => format!("key:{}", code.as_str()),
            Self::Mouse(btn) => format!("mouse:{}", btn.as_str()),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if let Some(rest) = trimmed.strip_prefix("key:") {
            return KeyCode::from_str_id(rest).map(Self::Key);
        }
        if let Some(rest) = trimmed.strip_prefix("mouse:") {
            return MouseBtn::from_str_id(rest).map(Self::Mouse);
        }
        None
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Key(code) => code.label(),
            Self::Mouse(btn) => btn.label(),
        }
    }
}

/// Portable gamepad digital button identifiers aligned with SDL / Godot mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftStick,
    RightStick,
    Back,
    Start,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
}

impl PadButton {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::South => "south",
            Self::East => "east",
            Self::West => "west",
            Self::North => "north",
            Self::LeftShoulder => "left_shoulder",
            Self::RightShoulder => "right_shoulder",
            Self::LeftStick => "left_stick",
            Self::RightStick => "right_stick",
            Self::Back => "back",
            Self::Start => "start",
            Self::DpadUp => "dpad_up",
            Self::DpadDown => "dpad_down",
            Self::DpadLeft => "dpad_left",
            Self::DpadRight => "dpad_right",
        }
    }

    pub fn from_str_id(s: &str) -> Option<Self> {
        match s.trim() {
            "south" => Some(Self::South),
            "east" => Some(Self::East),
            "west" => Some(Self::West),
            "north" => Some(Self::North),
            "left_shoulder" => Some(Self::LeftShoulder),
            "right_shoulder" => Some(Self::RightShoulder),
            "left_stick" => Some(Self::LeftStick),
            "right_stick" => Some(Self::RightStick),
            "back" => Some(Self::Back),
            "start" => Some(Self::Start),
            "dpad_up" => Some(Self::DpadUp),
            "dpad_down" => Some(Self::DpadDown),
            "dpad_left" => Some(Self::DpadLeft),
            "dpad_right" => Some(Self::DpadRight),
            _ => None,
        }
    }

    pub const fn label(self, family: ControllerFamily) -> &'static str {
        match (self, family) {
            (Self::South, ControllerFamily::PlayStation) => "✕",
            (Self::East, ControllerFamily::PlayStation) => "○",
            (Self::West, ControllerFamily::PlayStation) => "□",
            (Self::North, ControllerFamily::PlayStation) => "△",
            (Self::LeftShoulder, ControllerFamily::PlayStation) => "L1",
            (Self::RightShoulder, ControllerFamily::PlayStation) => "R1",
            (Self::LeftStick, ControllerFamily::PlayStation) => "L3",
            (Self::RightStick, ControllerFamily::PlayStation) => "R3",
            (Self::Back, ControllerFamily::PlayStation) => "Share",
            (Self::Start, ControllerFamily::PlayStation) => "Options",

            (Self::South, ControllerFamily::Nintendo) => "B",
            (Self::East, ControllerFamily::Nintendo) => "A",
            (Self::West, ControllerFamily::Nintendo) => "Y",
            (Self::North, ControllerFamily::Nintendo) => "X",
            (Self::LeftShoulder, ControllerFamily::Nintendo) => "L",
            (Self::RightShoulder, ControllerFamily::Nintendo) => "R",
            (Self::LeftStick, ControllerFamily::Nintendo) => "LS",
            (Self::RightStick, ControllerFamily::Nintendo) => "RS",
            (Self::Back, ControllerFamily::Nintendo) => "-",
            (Self::Start, ControllerFamily::Nintendo) => "+",

            (Self::South, ControllerFamily::Xbox | ControllerFamily::Generic) => "A",
            (Self::East, ControllerFamily::Xbox | ControllerFamily::Generic) => "B",
            (Self::West, ControllerFamily::Xbox | ControllerFamily::Generic) => "X",
            (Self::North, ControllerFamily::Xbox | ControllerFamily::Generic) => "Y",
            (Self::LeftShoulder, ControllerFamily::Xbox | ControllerFamily::Generic) => "LB",
            (Self::RightShoulder, ControllerFamily::Xbox | ControllerFamily::Generic) => "RB",
            (Self::LeftStick, ControllerFamily::Xbox | ControllerFamily::Generic) => "L3",
            (Self::RightStick, ControllerFamily::Xbox | ControllerFamily::Generic) => "R3",
            (Self::Back, ControllerFamily::Xbox | ControllerFamily::Generic) => "View",
            (Self::Start, ControllerFamily::Xbox | ControllerFamily::Generic) => "Menu",

            (Self::DpadUp, _) => "D-Up",
            (Self::DpadDown, _) => "D-Down",
            (Self::DpadLeft, _) => "D-Left",
            (Self::DpadRight, _) => "D-Right",
        }
    }

    /// Zero-allocation hold-to-trigger glyph label (e.g. `Hold L3`, `Hold LS`, `Hold D-Left`).
    pub const fn hold_label(self, family: ControllerFamily) -> &'static str {
        match (self, family) {
            (Self::South, ControllerFamily::PlayStation) => "Hold ✕",
            (Self::East, ControllerFamily::PlayStation) => "Hold ○",
            (Self::West, ControllerFamily::PlayStation) => "Hold □",
            (Self::North, ControllerFamily::PlayStation) => "Hold △",
            (Self::LeftShoulder, ControllerFamily::PlayStation) => "Hold L1",
            (Self::RightShoulder, ControllerFamily::PlayStation) => "Hold R1",
            (Self::LeftStick, ControllerFamily::PlayStation) => "Hold L3",
            (Self::RightStick, ControllerFamily::PlayStation) => "Hold R3",
            (Self::Back, ControllerFamily::PlayStation) => "Hold Share",
            (Self::Start, ControllerFamily::PlayStation) => "Hold Options",

            (Self::South, ControllerFamily::Nintendo) => "Hold B",
            (Self::East, ControllerFamily::Nintendo) => "Hold A",
            (Self::West, ControllerFamily::Nintendo) => "Hold Y",
            (Self::North, ControllerFamily::Nintendo) => "Hold X",
            (Self::LeftShoulder, ControllerFamily::Nintendo) => "Hold L",
            (Self::RightShoulder, ControllerFamily::Nintendo) => "Hold R",
            (Self::LeftStick, ControllerFamily::Nintendo) => "Hold LS",
            (Self::RightStick, ControllerFamily::Nintendo) => "Hold RS",
            (Self::Back, ControllerFamily::Nintendo) => "Hold -",
            (Self::Start, ControllerFamily::Nintendo) => "Hold +",

            (Self::South, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold A",
            (Self::East, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold B",
            (Self::West, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold X",
            (Self::North, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold Y",
            (Self::LeftShoulder, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold LB",
            (Self::RightShoulder, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold RB",
            (Self::LeftStick, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold L3",
            (Self::RightStick, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold R3",
            (Self::Back, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold View",
            (Self::Start, ControllerFamily::Xbox | ControllerFamily::Generic) => "Hold Menu",

            (Self::DpadUp, _) => "Hold D-Up",
            (Self::DpadDown, _) => "Hold D-Down",
            (Self::DpadLeft, _) => "Hold D-Left",
            (Self::DpadRight, _) => "Hold D-Right",
        }
    }
}

/// Portable gamepad analog axis identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PadAxis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    TriggerLeft,
    TriggerRight,
}

impl PadAxis {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LeftX => "left_x",
            Self::LeftY => "left_y",
            Self::RightX => "right_x",
            Self::RightY => "right_y",
            Self::TriggerLeft => "trigger_left",
            Self::TriggerRight => "trigger_right",
        }
    }

    pub fn from_str_id(s: &str) -> Option<Self> {
        match s.trim() {
            "left_x" => Some(Self::LeftX),
            "left_y" => Some(Self::LeftY),
            "right_x" => Some(Self::RightX),
            "right_y" => Some(Self::RightY),
            "trigger_left" => Some(Self::TriggerLeft),
            "trigger_right" => Some(Self::TriggerRight),
            _ => None,
        }
    }

    pub const fn is_trigger(self) -> bool {
        matches!(self, Self::TriggerLeft | Self::TriggerRight)
    }

    pub const fn is_stick(self) -> bool {
        matches!(self, Self::LeftX | Self::LeftY | Self::RightX | Self::RightY)
    }

    pub const fn label(self, family: ControllerFamily, positive: bool) -> &'static str {
        match (self, family, positive) {
            (Self::TriggerLeft, ControllerFamily::PlayStation, _) => "L2",
            (Self::TriggerRight, ControllerFamily::PlayStation, _) => "R2",
            (Self::TriggerLeft, ControllerFamily::Nintendo, _) => "ZL",
            (Self::TriggerRight, ControllerFamily::Nintendo, _) => "ZR",
            (Self::TriggerLeft, ControllerFamily::Xbox | ControllerFamily::Generic, _) => "LT",
            (Self::TriggerRight, ControllerFamily::Xbox | ControllerFamily::Generic, _) => "RT",
            (Self::LeftX, _, true) => "LS→",
            (Self::LeftX, _, false) => "LS←",
            (Self::LeftY, _, true) => "LS↓",
            (Self::LeftY, _, false) => "LS↑",
            (Self::RightX, _, true) => "RS→",
            (Self::RightX, _, false) => "RS←",
            (Self::RightY, _, true) => "RS↓",
            (Self::RightY, _, false) => "RS↑",
        }
    }
}

/// Gamepad digital button, hold-to-trigger button, or half-axis binding descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadBinding {
    Button(PadButton),
    HoldButton(PadButton),
    AxisPos(PadAxis),
    AxisNeg(PadAxis),
}

impl GamepadBinding {
    pub fn serialize(self) -> String {
        match self {
            Self::Button(btn) => format!("btn:{}", btn.as_str()),
            Self::HoldButton(btn) => format!("hold_btn:{}", btn.as_str()),
            Self::AxisPos(axis) => format!("axis_pos:{}", axis.as_str()),
            Self::AxisNeg(axis) => format!("axis_neg:{}", axis.as_str()),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if let Some(rest) = trimmed.strip_prefix("btn:") {
            return PadButton::from_str_id(rest).map(Self::Button);
        }
        if let Some(rest) = trimmed.strip_prefix("hold_btn:") {
            return PadButton::from_str_id(rest).map(Self::HoldButton);
        }
        if let Some(rest) = trimmed.strip_prefix("axis_pos:") {
            return PadAxis::from_str_id(rest).map(Self::AxisPos);
        }
        if let Some(rest) = trimmed.strip_prefix("axis_neg:") {
            return PadAxis::from_str_id(rest).map(Self::AxisNeg);
        }
        None
    }

    pub const fn label(self, family: ControllerFamily) -> &'static str {
        match self {
            Self::Button(btn) => btn.label(family),
            Self::HoldButton(btn) => btn.hold_label(family),
            Self::AxisPos(axis) => axis.label(family, true),
            Self::AxisNeg(axis) => axis.label(family, false),
        }
    }

    pub const fn is_stick_axis(self) -> bool {
        match self {
            Self::AxisPos(axis) | Self::AxisNeg(axis) => axis.is_stick(),
            Self::Button(_) | Self::HoldButton(_) => false,
        }
    }
}
