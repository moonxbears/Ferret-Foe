//! Pure Rust controller presets and default bindings table (Godot-free).

use crate::game::input::actions::{
    GameAction, GamepadBinding, KeyCode, KeyMouseBinding, MouseBtn, PadAxis, PadButton,
};
use crate::game::input::bindings::{ActionBinding, InputProfile};

/// Preconfigured controller layouts selectable from the Controls menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControllerPreset {
    Default,
    GoatSim,
    BumperJumper,
    Southpaw,
}

impl ControllerPreset {
    pub const COUNT: usize = 4;

    pub const ALL: [ControllerPreset; Self::COUNT] = [
        Self::Default,
        Self::GoatSim,
        Self::BumperJumper,
        Self::Southpaw,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::GoatSim => "goat_sim",
            Self::BumperJumper => "bumper_jumper",
            Self::Southpaw => "southpaw",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "goat_sim" | "goatsim" => Some(Self::GoatSim),
            "bumper_jumper" | "bumperjumper" => Some(Self::BumperJumper),
            "southpaw" => Some(Self::Southpaw),
            _ => None,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::GoatSim => "Goat Sim",
            Self::BumperJumper => "Bumper Jumper",
            Self::Southpaw => "Southpaw",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Default => "Balanced layout: A jump, X interact, RB attack, RT sprint, Start pause.",
            Self::GoatSim => "Classic ragdoll sandbox: B ragdoll, X attack, LB interact, RB ability.",
            Self::BumperJumper => "Keep thumbs on sticks: LB jump, A ragdoll, RB attack, X interact.",
            Self::Southpaw => "RS move / LS look with triggers and bumpers flipped for left-hand aim.",
        }
    }
}

/// Canonical default keyboard, mouse, and gamepad bindings for all 26 actions.
pub const fn default_bindings() -> [ActionBinding; GameAction::COUNT] {
    let mut table = [ActionBinding::EMPTY; GameAction::COUNT];

    table[GameAction::MoveForward.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::W)),
        kbm_secondary: Some(KeyMouseBinding::Key(KeyCode::Up)),
        gamepad: Some(GamepadBinding::AxisNeg(PadAxis::LeftY)),
    };
    table[GameAction::MoveBackward.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::S)),
        kbm_secondary: Some(KeyMouseBinding::Key(KeyCode::Down)),
        gamepad: Some(GamepadBinding::AxisPos(PadAxis::LeftY)),
    };
    table[GameAction::MoveLeft.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::A)),
        kbm_secondary: Some(KeyMouseBinding::Key(KeyCode::Left)),
        gamepad: Some(GamepadBinding::AxisNeg(PadAxis::LeftX)),
    };
    table[GameAction::MoveRight.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::D)),
        kbm_secondary: Some(KeyMouseBinding::Key(KeyCode::Right)),
        gamepad: Some(GamepadBinding::AxisPos(PadAxis::LeftX)),
    };
    table[GameAction::Jump.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::Space)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::South)),
    };
    table[GameAction::Sprint.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::Shift)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::AxisPos(PadAxis::TriggerRight)),
    };
    table[GameAction::Crouch.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::C)),
        kbm_secondary: Some(KeyMouseBinding::Key(KeyCode::Ctrl)),
        gamepad: Some(GamepadBinding::Button(PadButton::East)),
    };
    table[GameAction::Interact.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::E)),
        kbm_secondary: Some(KeyMouseBinding::Mouse(MouseBtn::Left)),
        gamepad: Some(GamepadBinding::Button(PadButton::West)),
    };
    table[GameAction::Attack.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::F)),
        kbm_secondary: Some(KeyMouseBinding::Mouse(MouseBtn::Right)),
        gamepad: Some(GamepadBinding::Button(PadButton::RightShoulder)),
    };
    table[GameAction::Dook.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::G)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::North)),
    };
    table[GameAction::Ragdoll.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::Q)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::LeftShoulder)),
    };
    table[GameAction::Respawn.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::R)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::HoldButton(PadButton::LeftStick)),
    };
    table[GameAction::WearableAbility.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::V)),
        kbm_secondary: Some(KeyMouseBinding::Mouse(MouseBtn::Middle)),
        gamepad: Some(GamepadBinding::AxisPos(PadAxis::TriggerLeft)),
    };
    table[GameAction::CycleAbility.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::B)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::DpadRight)),
    };
    table[GameAction::DetonateSplatiens.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::H)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::DpadLeft)),
    };
    table[GameAction::CameraZoomIn.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Mouse(MouseBtn::WheelUp)),
        kbm_secondary: None,
        gamepad: None,
    };
    table[GameAction::CameraZoomOut.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Mouse(MouseBtn::WheelDown)),
        kbm_secondary: None,
        gamepad: None,
    };
    table[GameAction::CameraZoomCycle.index()] = ActionBinding {
        kbm_primary: None,
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::RightStick)),
    };
    table[GameAction::CancelEvent.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::X)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::HoldButton(PadButton::DpadLeft)),
    };
    table[GameAction::NextLandmark.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::Tab)),
        kbm_secondary: None,
        gamepad: None,
    };
    table[GameAction::ToggleMap.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::M)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::Back)),
    };
    table[GameAction::ToggleJournal.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::J)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::DpadDown)),
    };
    table[GameAction::ToggleWardrobe.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::I)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::DpadUp)),
    };
    table[GameAction::ToggleControls.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::K)),
        kbm_secondary: Some(KeyMouseBinding::Key(KeyCode::F1)),
        gamepad: None,
    };
    table[GameAction::PauseBack.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::Escape)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::East)),
    };
    table[GameAction::PauseMenu.index()] = ActionBinding {
        kbm_primary: Some(KeyMouseBinding::Key(KeyCode::P)),
        kbm_secondary: None,
        gamepad: Some(GamepadBinding::Button(PadButton::Start)),
    };

    table
}

/// Apply a controller preset onto `profile`'s gamepad bindings and southpaw toggle,
/// preserving user-customized keyboard/mouse bindings.
pub fn apply_preset_to_profile(profile: &mut InputProfile, preset: ControllerPreset) {
    let defaults = default_bindings();
    for action in GameAction::ALL {
        profile.bindings[action.index()].gamepad = defaults[action.index()].gamepad;
    }
    profile.settings.southpaw_sticks = false;

    let set_pad = |p: &mut InputProfile, action: GameAction, binding: GamepadBinding| {
        p.bindings[action.index()].gamepad = Some(binding);
    };

    match preset {
        ControllerPreset::Default => {}
        ControllerPreset::GoatSim => {
            set_pad(profile, GameAction::Jump, GamepadBinding::Button(PadButton::South));
            set_pad(profile, GameAction::Attack, GamepadBinding::Button(PadButton::West));
            set_pad(profile, GameAction::Dook, GamepadBinding::Button(PadButton::North));
            set_pad(profile, GameAction::Ragdoll, GamepadBinding::Button(PadButton::East));
            set_pad(profile, GameAction::Interact, GamepadBinding::Button(PadButton::LeftShoulder));
            set_pad(profile, GameAction::WearableAbility, GamepadBinding::Button(PadButton::RightShoulder));
            set_pad(profile, GameAction::Sprint, GamepadBinding::AxisPos(PadAxis::TriggerRight));
            set_pad(profile, GameAction::Crouch, GamepadBinding::AxisPos(PadAxis::TriggerLeft));
        }
        ControllerPreset::BumperJumper => {
            set_pad(profile, GameAction::Jump, GamepadBinding::Button(PadButton::LeftShoulder));
            set_pad(profile, GameAction::Ragdoll, GamepadBinding::Button(PadButton::South));
            set_pad(profile, GameAction::Attack, GamepadBinding::Button(PadButton::RightShoulder));
            set_pad(profile, GameAction::Sprint, GamepadBinding::AxisPos(PadAxis::TriggerRight));
            set_pad(profile, GameAction::WearableAbility, GamepadBinding::AxisPos(PadAxis::TriggerLeft));
            set_pad(profile, GameAction::Interact, GamepadBinding::Button(PadButton::West));
            set_pad(profile, GameAction::Dook, GamepadBinding::Button(PadButton::North));
            set_pad(profile, GameAction::Crouch, GamepadBinding::Button(PadButton::East));
        }
        ControllerPreset::Southpaw => {
            profile.settings.southpaw_sticks = true;
            set_pad(profile, GameAction::MoveForward, GamepadBinding::AxisNeg(PadAxis::RightY));
            set_pad(profile, GameAction::MoveBackward, GamepadBinding::AxisPos(PadAxis::RightY));
            set_pad(profile, GameAction::MoveLeft, GamepadBinding::AxisNeg(PadAxis::RightX));
            set_pad(profile, GameAction::MoveRight, GamepadBinding::AxisPos(PadAxis::RightX));
            set_pad(profile, GameAction::Sprint, GamepadBinding::AxisPos(PadAxis::TriggerLeft));
            set_pad(profile, GameAction::WearableAbility, GamepadBinding::AxisPos(PadAxis::TriggerRight));
            set_pad(profile, GameAction::Attack, GamepadBinding::Button(PadButton::LeftShoulder));
            set_pad(profile, GameAction::Ragdoll, GamepadBinding::Button(PadButton::RightShoulder));
        }
    }

    profile.active_preset = preset;
    profile.bump_revision();
}
