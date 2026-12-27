//! `[K / F1 / Start]` Controls & Controller Remapping overlay (GDExtension bridge).
//!
//! Renders a centered `1120×648` dark-navy & gold-accented modal card inside the `1280×720` base
//! viewport with four clickable + `LB`/`RB`-navigable tabs:
//! - `GAMEPLAY` (`ActionCategory::Movement` + `ActionCategory::Gameplay`)
//! - `ABILITIES & CAM` (`ActionCategory::AbilitiesAndCamera`)
//! - `MENUS` (`ActionCategory::Menus`)
//! - `SETTINGS & PRESETS` (4 controller presets, deadzone/sensitivity/rumble steppers, look &
//!   stick toggles, and glyph style cycler)
//!
//! All Godot nodes, `StyleBoxFlat` themes, and scratch `String` buffers are allocated once in
//! [`ControlsMenu::new`]. Steady-state [`ControlsMenu::poll_and_refresh`] calls are dirty-checked
//! on `(display_revision, capture_target, active_tab, focus state, settings_rev, status_dirty)` so
//! closed or unchanged frames perform zero heap allocations and zero redundant Godot theme updates.

use crate::game::input::{
    ActionCategory, BindingSlot, ControllerFamily, ControllerGlyphStyle, ControllerPreset,
    GameAction, InputDeviceKind, InputManager, MAX_DEADZONE as DEADZONE_MAX,
    MAX_LOOK_SENSITIVITY as SENSITIVITY_MAX, MAX_RUMBLE_STRENGTH as RUMBLE_MAX,
    MIN_DEADZONE as DEADZONE_MIN, MIN_LOOK_SENSITIVITY as SENSITIVITY_MIN,
    MIN_RUMBLE_STRENGTH as RUMBLE_MIN, TouchControlsMode, UiNavState,
};
use crate::game::ui_art::{
    PuffyShape, StickerIcon, make_puffy_stylebox, make_sticker_icon_rect, make_sticker_texture,
};
use crate::game::ui_theme::{
    BORDER_HAIRLINE_PX, BORDER_STANDARD_PX, CARD_INNER_RGB, CARD_WELL_RGB, CARAMEL_BORDER_RGB,
    COCOA_MUTED_RGB, CommonButtonStyles, CYAN_BG_RGB, CYAN_RGB, DANGER_RGB, EMERALD_BG_RGB,
    EMERALD_RGB, ESPRESSO_INK_RGB, FONT_BODY_PX, FONT_BUTTON_PX, FONT_CAPTION_PX, FONT_EMPHASIS_PX,
    FONT_SMALL_PX, FONT_SUBHEAD_PX, FONT_TITLE_MD_PX, GOLD_BG_RGB, GOLD_INK_RGB, GOLD_RGB,
    LIME_INK_RGB, MODAL_DIM_ALPHA, MODAL_DIM_RGB, ORANGE_INK_RGB, PALETTE_BERRY,
    PALETTE_CARD_IVORY, PALETTE_COMBO, PALETTE_CREAM, PALETTE_CREAM_HOVER, PALETTE_GOLD,
    PALETTE_GOLD_CARD, PALETTE_LIME, PALETTE_MINT_CARD, PALETTE_TEAL, RADIUS_BADGE_PX,
    RADIUS_BTN_PX, RADIUS_CARD_PX, RADIUS_SLOT_PX, TEAL_INK_RGB, UiAnchor, VIOLET_RGB, WARN_BG_RGB,
    add_modal_header_ribbon, apply_tab_state, attach_button_icon, make_action_button,
    make_bold_label, make_box_style, make_focus_style, make_icon_header_row, make_label,
    make_modal_board_style, make_outline_focus_style, make_recessed_well_style, rgb, rgba,
    set_anchored_rect, set_control_rect, style_toybox_scrollbar, sync_button_icon_margins,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use godot::builtin::Vector2;
use godot::classes::box_container::AlignmentMode;
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::scroll_container::ScrollMode;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, Label, Panel, ScrollContainer,
    StyleBox, StyleBoxFlat, TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::obj::NewAlloc as _;
use godot::prelude::Gd;
use std::fmt::{Arguments, Write as _};

// ---------------------------------------------------------------------------
// Base 1280x720 Centered Card & Non-Overlapping Layout Geometry Constants
// ---------------------------------------------------------------------------

const CARD_X_PX: f32 = 80.0;
const CARD_Y_PX: f32 = 36.0;
const CARD_W_PX: f32 = 1120.0;
const CARD_H_PX: f32 = 648.0;
const PAD_X_PX: f32 = 24.0;
const CONTENT_W_PX: f32 = CARD_W_PX - PAD_X_PX * 2.0; // 1072 px

// Header chrome.
const HEADER_TITLE_RECT_PX: [f32; 4] = [PAD_X_PX + 30.0, 14.0, 488.0, 46.0];
const HEADER_DEVICE_PILL_RECT_PX: [f32; 4] = [538.0, 16.0, 878.0, 44.0];
const HEADER_CLOSE_RECT_PX: [f32; 4] = [928.0, 14.0, CARD_W_PX - PAD_X_PX, 46.0];

// 4-tab bar.
const TAB_COUNT: usize = 4;
const TAB_Y_PX: f32 = 56.0;
const TAB_H_PX: f32 = 34.0;
const TAB_GAP_X_PX: f32 = 10.0;
const TAB_W_PX: f32 = (CONTENT_W_PX - TAB_GAP_X_PX * (TAB_COUNT as f32 - 1.0)) / TAB_COUNT as f32; // 260.5 px
const DIVIDER_TOP_RECT_PX: [f32; 4] = [PAD_X_PX, 96.0, CARD_W_PX - PAD_X_PX, 98.0];

// Content viewport shared by binding tabs and settings tab.
const CONTENT_Y_PX: f32 = 106.0;
const CONTENT_BOTTOM_PX: f32 = 566.0;
#[cfg(test)]
const CONTENT_H_PX: f32 = CONTENT_BOTTOM_PX - CONTENT_Y_PX; // 460 px

// Binding column header strip & scroll viewport (tabs 0, 1, 2).
const COL_HDR_RECT_PX: [f32; 4] = [PAD_X_PX, CONTENT_Y_PX, CARD_W_PX - PAD_X_PX, 130.0];
const COL_HDR_ACTION_RECT_PX: [f32; 4] = [18.0, 2.0, 488.0, 22.0];
const COL_HDR_KBM_RECT_PX: [f32; 4] = [500.0, 2.0, 720.0, 22.0];
const COL_HDR_PAD_RECT_PX: [f32; 4] = [732.0, 2.0, 950.0, 22.0];
const COL_HDR_RESET_RECT_PX: [f32; 4] = [960.0, 2.0, 1038.0, 22.0];

const BIND_SCROLL_RECT_PX: [f32; 4] = [PAD_X_PX, 134.0, CARD_W_PX - PAD_X_PX, CONTENT_BOTTOM_PX];
const SCROLL_INNER_W_PX: f32 = 1046.0;
const BIND_ROW_H_PX: f32 = 52.0;
const BIND_ROW_GAP_Y_PX: f32 = 6.0;
const BIND_ROW_PAD_BOTTOM_PX: f32 = 8.0;

// Interior rects of each 1046x52 binding row.
const ROW_ACCENT_RECT_PX: [f32; 4] = [4.0, 8.0, 8.0, 44.0];
const ROW_ICON_RECT_PX: [f32; 4] = [15.0, 12.0, 43.0, 40.0];
const ROW_NAME_RECT_PX: [f32; 4] = [52.0, 6.0, 488.0, 27.0];
const ROW_DESC_RECT_PX: [f32; 4] = [52.0, 27.0, 488.0, 46.0];
const ROW_KBM_BTN_RECT_PX: [f32; 4] = [500.0, 8.0, 720.0, 44.0];
const ROW_PAD_BTN_RECT_PX: [f32; 4] = [732.0, 8.0, 950.0, 44.0];
const ROW_RESET_BTN_RECT_PX: [f32; 4] = [960.0, 10.0, 1038.0, 42.0];

// Settings & Presets page layout (inside 1072x460, zero scrolling).
const SETTINGS_PAGE_RECT_PX: [f32; 4] = [PAD_X_PX, CONTENT_Y_PX, CARD_W_PX - PAD_X_PX, CONTENT_BOTTOM_PX];
const PRESET_COUNT: usize = 4;
const PRESETS_HDR_RECT_PX: [f32; 4] = [0.0, 0.0, CONTENT_W_PX, 20.0];
const PRESET_Y_PX: f32 = 24.0;
const PRESET_H_PX: f32 = 62.0;
const PRESET_GAP_X_PX: f32 = 12.0;
const PRESET_W_PX: f32 = (CONTENT_W_PX - PRESET_GAP_X_PX * (PRESET_COUNT as f32 - 1.0)) / PRESET_COUNT as f32; // 259 px

const SETTINGS_COL_GAP_X_PX: f32 = 20.0;
const SETTINGS_COL_W_PX: f32 = (CONTENT_W_PX - SETTINGS_COL_GAP_X_PX) * 0.5; // 526 px
const SETTINGS_LEFT_HDR_RECT_PX: [f32; 4] = [0.0, 102.0, SETTINGS_COL_W_PX, 122.0];
const SETTINGS_RIGHT_HDR_RECT_PX: [f32; 4] = [
    SETTINGS_COL_W_PX + SETTINGS_COL_GAP_X_PX,
    102.0,
    CONTENT_W_PX,
    122.0,
];
const SETTINGS_ROWS_Y0_PX: f32 = 128.0;
const SETTINGS_ROW_H_PX: f32 = 58.0;
const SETTINGS_ROW_GAP_Y_PX: f32 = 10.0;

// Interior rects of each 526x58 setting row.
const SET_TITLE_RECT_PX: [f32; 4] = [42.0, 8.0, 294.0, 30.0];
const SET_DESC_RECT_PX: [f32; 4] = [42.0, 30.0, 294.0, 48.0];
const SET_MINUS_RECT_PX: [f32; 4] = [308.0, 12.0, 352.0, 46.0];
const SET_VALUE_RECT_PX: [f32; 4] = [358.0, 12.0, 462.0, 46.0];
const SET_PLUS_RECT_PX: [f32; 4] = [468.0, 12.0, 512.0, 46.0];
const SET_TOGGLE_RECT_PX: [f32; 4] = [330.0, 12.0, 512.0, 46.0];
const SET_CYCLE_RECT_PX: [f32; 4] = [308.0, 12.0, 512.0, 46.0];

// Footer chrome.
const DIVIDER_BOTTOM_RECT_PX: [f32; 4] = [PAD_X_PX, 574.0, CARD_W_PX - PAD_X_PX, 576.0];
const FOOTER_TOAST_RECT_PX: [f32; 4] = [PAD_X_PX, 582.0, 692.0, 614.0];
const FOOTER_PAUSE_MENU_RECT_PX: [f32; 4] = [704.0, 582.0, 888.0, 614.0];
const FOOTER_RESET_ALL_RECT_PX: [f32; 4] = [900.0, 582.0, CARD_W_PX - PAD_X_PX, 614.0];
const FOOTER_LEGEND_RECT_PX: [f32; 4] = [PAD_X_PX, 620.0, CARD_W_PX - PAD_X_PX, 640.0];

// Settings tuning step sizes (clamps imported canonically from `crate::game::input`).
const DEADZONE_STEP: f32 = 0.05;
const SENSITIVITY_STEP: f32 = 0.1;
const RUMBLE_STEP: f32 = 0.1;

// Smooth right-stick scroll speed inside binding lists.
const STICK_SCROLL_SPEED_PX_PER_SEC: f32 = 420.0;
const FIXED_SCROLL_DT_SECS: f32 = 1.0 / 60.0;

// Focus indices on Settings & Presets tab:
// 0..=3 presets, 4..=8 left column controls, 9..=13 right column controls (incl. Touch Controls).
const SETTINGS_FOCUS_COUNT: usize = 14;
const FOCUS_PRESET_END: usize = 3;
const FOCUS_DEADZONE_LEFT: usize = 4;
const FOCUS_DEADZONE_RIGHT: usize = 5;
const FOCUS_LOOK_SENS: usize = 6;
const FOCUS_RUMBLE_STRENGTH: usize = 7;
const FOCUS_GLYPH_STYLE: usize = 8;
const FOCUS_INVERT_Y: usize = 9;
const FOCUS_INVERT_X: usize = 10;
const FOCUS_SOUTHPAW: usize = 11;
const FOCUS_RUMBLE_ENABLED: usize = 12;
const FOCUS_TOUCH_CONTROLS: usize = 13;

// Binding row columns.
const COL_KBM: usize = 0;
const COL_PAD: usize = 1;
const COL_RESET: usize = 2;
const BIND_COL_COUNT: usize = 3;

// ---------------------------------------------------------------------------
// Public Action Enum & Tab Model
// ---------------------------------------------------------------------------

/// User action emitted by [`ControlsMenu::handle_nav`] or [`ControlsMenu::poll_and_refresh`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlsMenuAction {
    /// Close the Controls & Controller Remapping menu.
    Close,
    /// Open the Escape / Pause Menu (Save, Load, Settings, Main Menu, Quit) for gamepad/click access.
    OpenEscapeMenu,
    /// Begin listening for the next input event to rebind `action` in `slot`.
    BeginCapture(GameAction, BindingSlot),
    /// Unbind `action` in `slot` (refused by `InputProfile` for `PauseBack`).
    Unbind(GameAction, BindingSlot),
    /// Reset a single `action` back to default bindings.
    ResetAction(GameAction),
    /// Reset all bindings and settings back to factory defaults.
    ResetAll,
    /// Apply one of the built-in controller layout presets.
    ApplyPreset(ControllerPreset),
    /// One or more input settings (deadzone, sensitivity, invert, southpaw, rumble, glyphs) changed.
    SettingsChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum ControlsTab {
    Gameplay = 0,
    AbilitiesAndCam = 1,
    Menus = 2,
    SettingsAndPresets = 3,
}

impl ControlsTab {
    const ALL: [Self; TAB_COUNT] = [
        Self::Gameplay,
        Self::AbilitiesAndCam,
        Self::Menus,
        Self::SettingsAndPresets,
    ];
    #[cfg(test)]
    const BINDING_TABS: [Self; 3] = [Self::Gameplay, Self::AbilitiesAndCam, Self::Menus];

    #[inline]
    const fn index(self) -> usize {
        self as usize
    }

    #[inline]
    const fn label(self) -> &'static str {
        match self {
            Self::Gameplay => "GAMEPLAY",
            Self::AbilitiesAndCam => "ABILITIES & CAM",
            Self::Menus => "MENUS",
            Self::SettingsAndPresets => "SETTINGS & PRESETS",
        }
    }

    #[inline]
    const fn icon(self) -> StickerIcon {
        match self {
            Self::Gameplay => StickerIcon::MenuPlay,
            Self::AbilitiesAndCam => StickerIcon::CameraLens,
            Self::Menus => StickerIcon::Checklist,
            Self::SettingsAndPresets => StickerIcon::MenuSettingsGear,
        }
    }

    #[inline]
    const fn is_binding_tab(self) -> bool {
        !matches!(self, Self::SettingsAndPresets)
    }

    #[inline]
    fn step(self, delta: isize) -> Self {
        let idx = (self.index() as isize + delta).rem_euclid(TAB_COUNT as isize) as usize;
        Self::ALL[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DirtyKey {
    display_rev: u64,
    capture_target: Option<(GameAction, BindingSlot)>,
    active_tab: ControlsTab,
    focused_row: usize,
    focused_col: usize,
    settings_focus: usize,
    settings_rev: u64,
    active_device: InputDeviceKind,
    resolved_family: ControllerFamily,
    has_controller: bool,
    touch_mode: TouchControlsMode,
    status_dirty: bool,
}

// ---------------------------------------------------------------------------
// Pure-Rust Layout, Formatting & Navigation Helpers
// ---------------------------------------------------------------------------

#[inline]
const fn tab_rect_px(idx: usize) -> [f32; 4] {
    let x0 = PAD_X_PX + idx as f32 * (TAB_W_PX + TAB_GAP_X_PX);
    [x0, TAB_Y_PX, x0 + TAB_W_PX, TAB_Y_PX + TAB_H_PX]
}

#[inline]
const fn bind_row_rect_px(row_idx: usize) -> [f32; 4] {
    let y0 = row_idx as f32 * (BIND_ROW_H_PX + BIND_ROW_GAP_Y_PX);
    [0.0, y0, SCROLL_INNER_W_PX, y0 + BIND_ROW_H_PX]
}

#[inline]
const fn bind_total_height_px(count: usize) -> f32 {
    if count == 0 {
        0.0
    } else {
        count as f32 * BIND_ROW_H_PX
            + (count - 1) as f32 * BIND_ROW_GAP_Y_PX
            + BIND_ROW_PAD_BOTTOM_PX
    }
}

#[inline]
const fn preset_rect_px(idx: usize) -> [f32; 4] {
    let x0 = idx as f32 * (PRESET_W_PX + PRESET_GAP_X_PX);
    [x0, PRESET_Y_PX, x0 + PRESET_W_PX, PRESET_Y_PX + PRESET_H_PX]
}

#[inline]
const fn settings_row_rect_px(col: usize, row: usize) -> [f32; 4] {
    let x0 = col as f32 * (SETTINGS_COL_W_PX + SETTINGS_COL_GAP_X_PX);
    let y0 = SETTINGS_ROWS_Y0_PX + row as f32 * (SETTINGS_ROW_H_PX + SETTINGS_ROW_GAP_Y_PX);
    [x0, y0, x0 + SETTINGS_COL_W_PX, y0 + SETTINGS_ROW_H_PX]
}

#[inline]
fn action_belongs_to_tab(action: GameAction, tab: ControlsTab) -> bool {
    match (tab, action.category()) {
        (ControlsTab::Gameplay, ActionCategory::Movement | ActionCategory::Gameplay) => true,
        (ControlsTab::AbilitiesAndCam, ActionCategory::AbilitiesAndCamera) => true,
        (ControlsTab::Menus, ActionCategory::Menus) => true,
        _ => false,
    }
}

fn collect_actions_for_tab(tab: ControlsTab) -> Vec<GameAction> {
    GameAction::ALL
        .iter()
        .copied()
        .filter(|&a| action_belongs_to_tab(a, tab))
        .collect()
}

#[inline]
const fn preset_summary(preset: ControllerPreset) -> &'static str {
    match preset {
        ControllerPreset::Default => "A Jump • X Interact • RB Attack • RT Sprint",
        ControllerPreset::GoatSim => "A Jump • X Attack • Y Dook • B Ragdoll",
        ControllerPreset::BumperJumper => "LB Jump • A Ragdoll • RB Attack • LT Ability",
        ControllerPreset::Southpaw => "Swapped Sticks • LT Sprint • RT Ability",
    }
}

#[inline]
const fn family_label(family: ControllerFamily) -> &'static str {
    match family {
        ControllerFamily::Xbox => "Xbox",
        ControllerFamily::PlayStation => "PlayStation",
        ControllerFamily::Nintendo => "Nintendo",
        ControllerFamily::Generic => "Gamepad",
    }
}

#[inline]
const fn step_glyph_style(style: ControllerGlyphStyle, dir: i8) -> ControllerGlyphStyle {
    const ORDER: [ControllerGlyphStyle; 4] = [
        ControllerGlyphStyle::Auto,
        ControllerGlyphStyle::Xbox,
        ControllerGlyphStyle::PlayStation,
        ControllerGlyphStyle::Nintendo,
    ];
    let cur = match style {
        ControllerGlyphStyle::Auto => 0isize,
        ControllerGlyphStyle::Xbox => 1,
        ControllerGlyphStyle::PlayStation => 2,
        ControllerGlyphStyle::Nintendo => 3,
    };
    let step = if dir < 0 { -1 } else { 1 };
    ORDER[(cur + step).rem_euclid(ORDER.len() as isize) as usize]
}

#[inline]
fn step_clamped_f32(val: f32, delta: f32, min: f32, max: f32) -> f32 {
    let base = if val.is_finite() { val } else { min };
    let next = ((base + delta) * 100.0).round() / 100.0;
    next.clamp(min, max)
}

#[inline]
fn category_accent_rgb(cat: ActionCategory) -> [f32; 3] {
    match cat {
        ActionCategory::Movement => CYAN_RGB,
        ActionCategory::Gameplay => GOLD_RGB,
        ActionCategory::AbilitiesAndCamera => VIOLET_RGB,
        ActionCategory::Menus => EMERALD_RGB,
    }
}

/// Maps every canonical [`GameAction`] to a semantic toy-box [`StickerIcon`].
#[inline]
const fn action_sticker_icon(action: GameAction) -> StickerIcon {
    match action {
        GameAction::MoveForward => StickerIcon::ArrowUp,
        GameAction::MoveBackward => StickerIcon::ArrowDown,
        GameAction::MoveLeft => StickerIcon::ArrowLeft,
        GameAction::MoveRight => StickerIcon::ArrowRight,
        GameAction::Jump => StickerIcon::AbilityJump,
        GameAction::Sprint => StickerIcon::SprintBolt,
        GameAction::Crouch => StickerIcon::AbilityCrouch,
        GameAction::Interact => StickerIcon::AbilityBite,
        GameAction::Attack => StickerIcon::AbilityAttack,
        GameAction::Dook => StickerIcon::DookNote,
        GameAction::Ragdoll => StickerIcon::AbilityRagdoll,
        GameAction::Respawn => StickerIcon::MenuRefresh,
        GameAction::WearableAbility => StickerIcon::SlotHead,
        GameAction::CycleAbility => StickerIcon::CycleArrows,
        GameAction::DetonateSplatiens => StickerIcon::BombDetonate,
        GameAction::CameraZoomIn | GameAction::CameraZoomOut => StickerIcon::CameraLens,
        GameAction::CameraZoomCycle => StickerIcon::CycleArrows,
        GameAction::CancelEvent => StickerIcon::CancelCross,
        GameAction::NextLandmark | GameAction::ToggleMap => StickerIcon::PawMapPin,
        GameAction::ToggleJournal => StickerIcon::Checklist,
        GameAction::ToggleWardrobe => StickerIcon::SlotHead,
        GameAction::ToggleControls => StickerIcon::Gamepad,
        GameAction::PauseBack => StickerIcon::MenuBackArrow,
        GameAction::PauseMenu => StickerIcon::MenuPause,
    }
}

#[inline]
fn poll_edge(is_down: bool, prev_down: &mut bool) -> bool {
    let fired = is_down && !*prev_down;
    *prev_down = is_down;
    fired
}

#[inline]
fn write_fmt(buf: &mut String, args: Arguments<'_>) {
    if buf.write_fmt(args).is_err() {
        debug_assert!(false, "formatting into an in-memory String cannot fail");
    }
}

/// Steps linear Settings-tab focus for `(move_x, move_y)`.
fn step_settings_focus(current: usize, move_x: i8, move_y: i8) -> usize {
    let mut focus = current.min(SETTINGS_FOCUS_COUNT - 1);
    if focus <= FOCUS_PRESET_END && move_x != 0 {
        let delta = if move_x < 0 { -1isize } else { 1isize };
        focus = (focus as isize + delta).rem_euclid(PRESET_COUNT as isize) as usize;
    }
    if move_y < 0 {
        focus = match focus {
            0..=FOCUS_PRESET_END => FOCUS_TOUCH_CONTROLS,
            FOCUS_DEADZONE_LEFT => 0,
            _ => focus - 1,
        };
    } else if move_y > 0 {
        focus = match focus {
            0..=FOCUS_PRESET_END => FOCUS_DEADZONE_LEFT,
            FOCUS_TOUCH_CONTROLS => 0,
            _ => focus + 1,
        };
    }
    focus
}

// ---------------------------------------------------------------------------
// Style Bundle & Node Structs
// ---------------------------------------------------------------------------

struct ControlsStyles {
    common: CommonButtonStyles,
    row_normal: Gd<StyleBox>,
    row_focused: Gd<StyleBox>,
    bind_normal: Gd<StyleBox>,
    bind_hover: Gd<StyleBox>,
    bind_focused: Gd<StyleBox>,
    bind_capturing: Gd<StyleBox>,
    mini_normal: Gd<StyleBox>,
    mini_hover: Gd<StyleBox>,
    mini_focused: Gd<StyleBox>,
    preset_normal: Gd<StyleBox>,
    preset_active: Gd<StyleBox>,
    preset_focused: Gd<StyleBox>,
    preset_active_focused: Gd<StyleBox>,
    toggle_off: Gd<StyleBox>,
    toggle_on: Gd<StyleBox>,
    toggle_focused: Gd<StyleBox>,
    device_kbm: Gd<StyleBoxFlat>,
    device_pad: Gd<StyleBoxFlat>,
    device_touch: Gd<StyleBoxFlat>,
    toast_idle: Gd<StyleBoxFlat>,
    toast_active: Gd<StyleBoxFlat>,
    danger_btn_normal: Gd<StyleBox>,
    danger_btn_hover: Gd<StyleBox>,
    danger_btn_focus: Gd<StyleBox>,
    step_btn_normal: Gd<StyleBox>,
    step_btn_hover: Gd<StyleBox>,
    step_btn_focus: Gd<StyleBox>,
}

fn build_styles() -> ControlsStyles {
    ControlsStyles {
        common: CommonButtonStyles::new(2.0),
        row_normal: make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::RoundedCard, 0.0),
        row_focused: make_focus_style(rgb(CARD_INNER_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        bind_normal: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, 2.0),
        bind_hover: make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::SlimPill, 2.0),
        bind_focused: make_puffy_stylebox(PALETTE_GOLD_CARD, PuffyShape::SlimPill, 2.0),
        bind_capturing: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::SlimPill, 2.0),
        mini_normal: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, 2.0),
        mini_hover: make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::SlimPill, 2.0),
        mini_focused: make_puffy_stylebox(PALETTE_GOLD_CARD, PuffyShape::SlimPill, 2.0),
        preset_normal: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::RoundedCard, 4.0),
        preset_active: make_puffy_stylebox(PALETTE_GOLD_CARD, PuffyShape::RoundedCard, 4.0),
        preset_focused: make_focus_style(rgb(CARD_INNER_RGB), RADIUS_CARD_PX, 4.0).upcast(),
        preset_active_focused: make_focus_style(rgb(GOLD_BG_RGB), RADIUS_CARD_PX, 4.0).upcast(),
        toggle_off: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, 2.0),
        toggle_on: make_puffy_stylebox(PALETTE_LIME, PuffyShape::SlimPill, 2.0),
        toggle_focused: make_puffy_stylebox(PALETTE_MINT_CARD, PuffyShape::SlimPill, 2.0),
        device_kbm: make_box_style(
            rgb(CYAN_BG_RGB),
            rgb(CYAN_RGB),
            BORDER_STANDARD_PX,
            RADIUS_SLOT_PX,
            0.0,
        ),
        device_pad: make_box_style(
            rgb(EMERALD_BG_RGB),
            rgb(EMERALD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_SLOT_PX,
            0.0,
        ),
        device_touch: make_box_style(
            rgb(GOLD_BG_RGB),
            rgb(GOLD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_SLOT_PX,
            0.0,
        ),
        toast_idle: make_box_style(
            rgb(CARD_WELL_RGB),
            rgb(CARAMEL_BORDER_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_SLOT_PX,
            0.0,
        ),
        toast_active: make_box_style(
            rgb(WARN_BG_RGB),
            rgb(GOLD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_SLOT_PX,
            0.0,
        ),
        danger_btn_normal: make_puffy_stylebox(PALETTE_BERRY, PuffyShape::SlimPill, 2.0),
        danger_btn_hover: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::SlimPill, 2.0),
        danger_btn_focus: make_outline_focus_style(rgb(DANGER_RGB), RADIUS_BTN_PX, 2.0).upcast(),
        step_btn_normal: make_puffy_stylebox(PALETTE_TEAL, PuffyShape::SlimPill, 2.0),
        step_btn_hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, 2.0),
        step_btn_focus: make_puffy_stylebox(PALETTE_TEAL, PuffyShape::SlimPill, 2.0),
    }
}

struct BindingRowNodes {
    action: GameAction,
    card: Gd<Panel>,
    kbm_button: Gd<Button>,
    pad_button: Gd<Button>,
    reset_button: Gd<Button>,
    prev_kbm_pressed: bool,
    prev_pad_pressed: bool,
    prev_reset_pressed: bool,
}

struct PresetCardNodes {
    preset: ControllerPreset,
    button: Gd<Button>,
    title_label: Gd<Label>,
    prev_pressed: bool,
}

struct StepperRowNodes {
    row_panel: Gd<Panel>,
    minus_button: Gd<Button>,
    plus_button: Gd<Button>,
    value_label: Gd<Label>,
    prev_minus_pressed: bool,
    prev_plus_pressed: bool,
}

struct ToggleRowNodes {
    row_panel: Gd<Panel>,
    button: Gd<Button>,
    prev_pressed: bool,
}

struct SettingsPageNodes {
    root: Gd<Control>,
    presets: [PresetCardNodes; PRESET_COUNT],
    deadzone_left: StepperRowNodes,
    deadzone_right: StepperRowNodes,
    look_sensitivity: StepperRowNodes,
    rumble_strength: StepperRowNodes,
    glyph_row_panel: Gd<Panel>,
    glyph_button: Gd<Button>,
    prev_glyph_pressed: bool,
    invert_y: ToggleRowNodes,
    invert_x: ToggleRowNodes,
    southpaw: ToggleRowNodes,
    rumble_enabled: ToggleRowNodes,
    touch_row_panel: Gd<Panel>,
    touch_button: Gd<Button>,
    prev_touch_pressed: bool,
}

// ---------------------------------------------------------------------------
// Public ControlsMenu Controller
// ---------------------------------------------------------------------------

/// Interactive Controls & Controller Remapping modal overlay.
pub struct ControlsMenu {
    root: Gd<Control>,
    device_pill: Gd<Panel>,
    device_icon: Gd<TextureRect>,
    device_label: Gd<Label>,
    close_button: Gd<Button>,
    tab_buttons: [Gd<Button>; TAB_COUNT],
    col_header: Gd<Panel>,
    binding_scrolls: [Gd<ScrollContainer>; 3],
    binding_rows: [Vec<BindingRowNodes>; 3],
    settings_page: SettingsPageNodes,
    toast_panel: Gd<Panel>,
    toast_label: Gd<Label>,
    pause_menu_button: Gd<Button>,
    reset_all_button: Gd<Button>,
    legend_label: Gd<Label>,
    styles: ControlsStyles,
    visible: bool,
    active_tab: ControlsTab,
    focused_row: [usize; 3],
    focused_col: usize,
    settings_focus: usize,
    scroll_accum_px: f32,
    settings_rev: u64,
    status_message: String,
    status_is_highlight: bool,
    status_dirty: bool,
    last_dirty: Option<DirtyKey>,
    prev_close_pressed: bool,
    prev_tab_pressed: [bool; TAB_COUNT],
    prev_pause_menu_pressed: bool,
    prev_reset_all_pressed: bool,
    scratch_buf: String,
}

impl ControlsMenu {
    /// Builds the entire Controls & Controller Remapping modal tree once and mounts it on `layer`.
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let styles = build_styles();

        let mut root = Control::new_alloc();
        root.set_name("ControlsMenuRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::STOP);
        root.set_visible(false);

        let mut dim = ColorRect::new_alloc();
        dim.set_anchors_preset(LayoutPreset::FULL_RECT);
        dim.set_color(rgba(MODAL_DIM_RGB, MODAL_DIM_ALPHA));
        dim.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&dim);

        let mut card = Panel::new_alloc();
        card.set_name("ControlsMenuCard");
        set_anchored_rect(
            &mut card,
            [CARD_X_PX, CARD_Y_PX, CARD_X_PX + CARD_W_PX, CARD_Y_PX + CARD_H_PX],
            UiAnchor::Center,
        );
        card.add_theme_stylebox_override("panel", &make_modal_board_style());

        add_modal_header_ribbon(&mut card, CARD_W_PX, 46.0);

        let title_icon = make_sticker_icon_rect(
            StickerIcon::Gamepad,
            Vector2::new(PAD_X_PX, 18.0),
            Vector2::new(24.0, 24.0),
        );
        card.add_child(&title_icon);

        let mut title = make_bold_label(
            "CONTROLS & CONTROLLER REMAPPING",
            FONT_TITLE_MD_PX,
            rgb(ESPRESSO_INK_RGB),
        );
        set_control_rect(&mut title, HEADER_TITLE_RECT_PX);
        title.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&title);

        let mut device_pill = Panel::new_alloc();
        set_control_rect(&mut device_pill, HEADER_DEVICE_PILL_RECT_PX);
        device_pill.set_mouse_filter(MouseFilter::IGNORE);
        device_pill.set_clip_contents(true);
        device_pill.add_theme_stylebox_override("panel", &styles.device_kbm);
        let mut device_row = HBoxContainer::new_alloc();
        device_row.set_mouse_filter(MouseFilter::IGNORE);
        device_row.set_alignment(AlignmentMode::CENTER);
        device_row.add_theme_constant_override("separation", 6);
        set_control_rect(
            &mut device_row,
            [
                10.0,
                0.0,
                HEADER_DEVICE_PILL_RECT_PX[2] - HEADER_DEVICE_PILL_RECT_PX[0] - 10.0,
                HEADER_DEVICE_PILL_RECT_PX[3] - HEADER_DEVICE_PILL_RECT_PX[1],
            ],
        );
        let mut device_icon = make_sticker_icon_rect(
            StickerIcon::KeyboardMouse,
            Vector2::ZERO,
            Vector2::new(20.0, 20.0),
        );
        device_icon.set_custom_minimum_size(Vector2::new(20.0, 20.0));
        device_icon.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        device_row.add_child(&device_icon);
        let mut device_label = make_bold_label(
            "Keyboard & Mouse • Plug in controller anytime",
            FONT_SMALL_PX,
            rgb(TEAL_INK_RGB),
        );
        device_label.set_horizontal_alignment(HorizontalAlignment::LEFT);
        device_label.set_vertical_alignment(VerticalAlignment::CENTER);
        device_label.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        device_label.set_clip_text(false);
        device_row.add_child(&device_label);
        device_pill.add_child(&device_row);
        card.add_child(&device_pill);

        let mut close_button = make_action_button(
            "[Esc / B] Resume",
            FONT_BODY_PX,
            &styles.common.close_normal,
            &styles.common.close_hover,
            &styles.common.close_focus,
            &styles.common.close_pressed,
            &styles.common.disabled_btn,
            godot::builtin::Color::WHITE,
            true,
        );
        close_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut close_button, HEADER_CLOSE_RECT_PX);
        let _ = attach_button_icon(&mut close_button, StickerIcon::MenuBackArrow, 18.0, 10.0);
        card.add_child(&close_button);

        let tab_buttons: [Gd<Button>; TAB_COUNT] = std::array::from_fn(|idx| {
            let tab = ControlsTab::ALL[idx];
            let active = tab == ControlsTab::Gameplay;
            let mut btn = make_action_button(
                tab.label(),
                FONT_SUBHEAD_PX,
                &styles.common.tab_inactive,
                &styles.common.tab_hover,
                &styles.common.tab_focus,
                &styles.common.tab_active,
                &styles.common.disabled_btn,
                rgb(COCOA_MUTED_RGB),
                false,
            );
            apply_tab_state(&mut btn, &styles.common, active);
            let _ = attach_button_icon(&mut btn, tab.icon(), 18.0, 12.0);
            set_control_rect(&mut btn, tab_rect_px(idx));
            card.add_child(&btn);
            btn
        });

        let mut top_div = ColorRect::new_alloc();
        set_control_rect(&mut top_div, DIVIDER_TOP_RECT_PX);
        top_div.set_color(rgba(CARAMEL_BORDER_RGB, 0.55));
        top_div.set_mouse_filter(MouseFilter::IGNORE);
        card.add_child(&top_div);

        let col_header = build_column_header();
        card.add_child(&col_header);

        let mut bind_well = Panel::new_alloc();
        bind_well.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut bind_well, BIND_SCROLL_RECT_PX);
        bind_well.add_theme_stylebox_override("panel", &make_recessed_well_style());
        card.add_child(&bind_well);

        let (scroll_gameplay, rows_gameplay) = build_binding_tab(ControlsTab::Gameplay, &styles);
        let (scroll_abilities, rows_abilities) =
            build_binding_tab(ControlsTab::AbilitiesAndCam, &styles);
        let (scroll_menus, rows_menus) = build_binding_tab(ControlsTab::Menus, &styles);
        card.add_child(&scroll_gameplay);
        card.add_child(&scroll_abilities);
        card.add_child(&scroll_menus);

        let settings_page = build_settings_page(&styles);
        card.add_child(&settings_page.root);

        let mut bot_div = ColorRect::new_alloc();
        set_control_rect(&mut bot_div, DIVIDER_BOTTOM_RECT_PX);
        bot_div.set_color(rgba(CARAMEL_BORDER_RGB, 0.55));
        bot_div.set_mouse_filter(MouseFilter::IGNORE);
        card.add_child(&bot_div);

        let mut toast_panel = Panel::new_alloc();
        set_control_rect(&mut toast_panel, FOOTER_TOAST_RECT_PX);
        toast_panel.set_mouse_filter(MouseFilter::IGNORE);
        toast_panel.add_theme_stylebox_override("panel", &styles.toast_idle);
        let mut toast_label = make_label(
            "Select any binding to rebind • Changes save automatically.",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(
            &mut toast_label,
            [
                12.0,
                0.0,
                FOOTER_TOAST_RECT_PX[2] - FOOTER_TOAST_RECT_PX[0] - 24.0,
                FOOTER_TOAST_RECT_PX[3] - FOOTER_TOAST_RECT_PX[1],
            ],
        );
        toast_label.set_vertical_alignment(VerticalAlignment::CENTER);
        toast_panel.add_child(&toast_label);
        card.add_child(&toast_panel);

        let mut pause_menu_button = make_action_button(
            "Pause / Save Menu",
            FONT_SMALL_PX,
            &styles.common.tab_active,
            &styles.common.tab_active_hover,
            &styles.common.tab_focus,
            &styles.common.action_pressed,
            &styles.common.disabled_btn,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        pause_menu_button.set_name("ControlsPauseMenuBtn");
        pause_menu_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut pause_menu_button, FOOTER_PAUSE_MENU_RECT_PX);
        let _ = attach_button_icon(&mut pause_menu_button, StickerIcon::MenuPause, 16.0, 10.0);
        card.add_child(&pause_menu_button);

        let mut reset_all_button = make_action_button(
            "Reset All Defaults",
            FONT_BODY_PX,
            &styles.danger_btn_normal,
            &styles.danger_btn_hover,
            &styles.danger_btn_focus,
            &styles.common.close_pressed,
            &styles.common.disabled_btn,
            godot::builtin::Color::WHITE,
            true,
        );
        reset_all_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut reset_all_button, FOOTER_RESET_ALL_RECT_PX);
        let _ = attach_button_icon(&mut reset_all_button, StickerIcon::MenuRefresh, 16.0, 10.0);
        card.add_child(&reset_all_button);

        let mut legend_label = make_label(
            "[LB/RB] Tabs • [D-Pad/Stick] Navigate • [A] Rebind • [Y] Unbind • [B] Close",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut legend_label, FOOTER_LEGEND_RECT_PX);
        legend_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        legend_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&legend_label);

        root.add_child(&card);
        layer.add_child(&root);

        Self {
            root,
            device_pill,
            device_icon,
            device_label,
            close_button,
            tab_buttons,
            col_header,
            binding_scrolls: [scroll_gameplay, scroll_abilities, scroll_menus],
            binding_rows: [rows_gameplay, rows_abilities, rows_menus],
            settings_page,
            toast_panel,
            toast_label,
            pause_menu_button,
            reset_all_button,
            legend_label,
            styles,
            visible: false,
            active_tab: ControlsTab::Gameplay,
            focused_row: [0; 3],
            focused_col: COL_KBM,
            settings_focus: 0,
            scroll_accum_px: 0.0,
            settings_rev: 0,
            status_message: String::from("Select any binding to rebind • Changes save automatically."),
            status_is_highlight: false,
            status_dirty: true,
            last_dirty: None,
            prev_close_pressed: false,
            prev_tab_pressed: [false; TAB_COUNT],
            prev_pause_menu_pressed: false,
            prev_reset_all_pressed: false,
            scratch_buf: String::with_capacity(128),
        }
    }

    #[inline]
    fn is_valid(&self) -> bool {
        self.root.is_instance_valid()
            && self.close_button.is_instance_valid()
            && self.pause_menu_button.is_instance_valid()
            && self.reset_all_button.is_instance_valid()
            && self.col_header.is_instance_valid()
            && self.settings_page.root.is_instance_valid()
            && self.binding_scrolls.iter().all(|s| s.is_instance_valid())
    }

    /// Returns whether the Controls menu overlay is currently visible.
    #[inline]
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Shows or hides the Controls menu, initializing default focus column for the active device.
    pub fn set_visible(&mut self, visible: bool, input: &InputManager) {
        if !self.is_valid() {
            self.visible = false;
            return;
        }
        if self.visible == visible {
            return;
        }
        self.visible = visible;
        self.root.set_visible(visible);
        self.scroll_accum_px = 0.0;
        self.reset_button_edges();
        if visible {
            self.focused_col = match input.active_device() {
                InputDeviceKind::Gamepad => COL_PAD,
                InputDeviceKind::KeyboardMouse => COL_KBM,
                InputDeviceKind::Touch => {
                    if input.has_connected_controller() {
                        COL_PAD
                    } else {
                        COL_KBM
                    }
                }
            };
            self.last_dirty = None;
            self.status_dirty = true;
            self.refresh(input);
        }
    }

    /// Updates the live status toast strip shown in the bottom footer bar.
    pub fn set_status_message(&mut self, msg: &str) {
        self.status_message.clear();
        self.status_message.push_str(msg);
        self.status_is_highlight = true;
        self.status_dirty = true;
    }

    /// Handles keyboard/gamepad directional and button navigation while the menu is open.
    pub fn handle_nav(
        &mut self,
        nav: &UiNavState,
        input: &mut InputManager,
    ) -> Option<ControlsMenuAction> {
        if !self.is_valid() {
            self.visible = false;
            return None;
        }
        if !self.visible {
            return None;
        }
        // Ignore menu navigation while waiting for a rebind capture event.
        if input.is_capturing() {
            return None;
        }
        if nav.cancel {
            return Some(ControlsMenuAction::Close);
        }
        if nav.tab_prev {
            self.select_tab(self.active_tab.step(-1));
            return None;
        }
        if nav.tab_next {
            self.select_tab(self.active_tab.step(1));
            return None;
        }

        if self.active_tab.is_binding_tab() {
            self.handle_binding_tab_nav(nav)
        } else {
            self.handle_settings_tab_nav(nav, input)
        }
    }

    /// Polls all clickable controls and refreshes visible labels only when dirty.
    pub fn poll_and_refresh(&mut self, input: &mut InputManager) -> Option<ControlsMenuAction> {
        if !self.is_valid() {
            self.visible = false;
            return None;
        }
        if !self.visible {
            return None;
        }
        let action = self.poll_buttons(input);
        let key = self.current_dirty_key(input);
        if self.last_dirty != Some(key) {
            self.refresh(input);
        }
        action
    }

    // -----------------------------------------------------------------------
    // Navigation Internals
    // -----------------------------------------------------------------------

    fn handle_binding_tab_nav(&mut self, nav: &UiNavState) -> Option<ControlsMenuAction> {
        let tab_idx = self.active_tab.index();
        let row_count = self.binding_rows[tab_idx].len();
        if row_count == 0 {
            return None;
        }

        if nav.scroll_y.abs() > 0.01 {
            self.apply_smooth_scroll(tab_idx, nav.scroll_y);
        }

        if nav.move_y != 0 {
            let delta = if nav.move_y < 0 { -1isize } else { 1isize };
            let next = (self.focused_row[tab_idx] as isize + delta)
                .rem_euclid(row_count as isize) as usize;
            self.focused_row[tab_idx] = next;
            self.scroll_row_into_view(tab_idx, next);
        }

        if nav.move_x != 0 {
            let delta = if nav.move_x < 0 { -1isize } else { 1isize };
            self.focused_col =
                (self.focused_col as isize + delta).rem_euclid(BIND_COL_COUNT as isize) as usize;
        }

        let focused_action = self.binding_rows[tab_idx][self.focused_row[tab_idx]].action;
        if nav.confirm {
            return Some(match self.focused_col {
                COL_KBM => ControlsMenuAction::BeginCapture(focused_action, BindingSlot::KeyboardMouse),
                COL_PAD => ControlsMenuAction::BeginCapture(focused_action, BindingSlot::Gamepad),
                _ => ControlsMenuAction::ResetAction(focused_action),
            });
        }
        if nav.tertiary {
            let slot = match self.focused_col {
                COL_KBM => Some(BindingSlot::KeyboardMouse),
                COL_PAD => Some(BindingSlot::Gamepad),
                _ => None,
            };
            if let Some(slot) = slot {
                if focused_action == GameAction::PauseBack {
                    self.set_status_message("Pause / Back cannot be unbound (prevents soft-lock).");
                    return None;
                }
                return Some(ControlsMenuAction::Unbind(focused_action, slot));
            }
        }
        if nav.secondary {
            return Some(ControlsMenuAction::ResetAction(focused_action));
        }
        None
    }

    fn handle_settings_tab_nav(
        &mut self,
        nav: &UiNavState,
        input: &mut InputManager,
    ) -> Option<ControlsMenuAction> {
        let on_preset = self.settings_focus <= FOCUS_PRESET_END;
        if nav.move_y != 0 || (on_preset && nav.move_x != 0) {
            self.settings_focus = step_settings_focus(self.settings_focus, nav.move_x, nav.move_y);
            return None;
        }

        if self.settings_focus <= FOCUS_PRESET_END {
            if nav.confirm {
                let preset = ControllerPreset::ALL[self.settings_focus];
                self.settings_rev = self.settings_rev.wrapping_add(1);
                return Some(ControlsMenuAction::ApplyPreset(preset));
            }
            return None;
        }

        if nav.move_x != 0 {
            let dir = if nav.move_x < 0 { -1 } else { 1 };
            if self.adjust_focused_setting(input, dir) {
                return Some(ControlsMenuAction::SettingsChanged);
            }
            return None;
        }

        if nav.secondary {
            return Some(ControlsMenuAction::OpenEscapeMenu);
        }
        if nav.confirm && self.adjust_focused_setting(input, 1) {
            return Some(ControlsMenuAction::SettingsChanged);
        }
        None
    }

    fn adjust_focused_setting(&mut self, input: &mut InputManager, dir: i8) -> bool {
        if self.settings_focus == FOCUS_TOUCH_CONTROLS {
            let next = input.touch_controls_mode().step(dir);
            input.set_touch_controls_mode(next);
            self.settings_rev = self.settings_rev.wrapping_add(1);
            return true;
        }
        if self.settings_focus == FOCUS_SOUTHPAW {
            let next = !input.profile.settings.southpaw_sticks;
            input.profile.set_southpaw_sticks(next);
            self.settings_rev = self.settings_rev.wrapping_add(1);
            return true;
        }
        let settings = &mut input.profile.settings;
        let sign = if dir < 0 { -1.0 } else { 1.0 };
        let changed = match self.settings_focus {
            FOCUS_DEADZONE_LEFT => {
                let next = step_clamped_f32(
                    settings.left_deadzone,
                    sign * DEADZONE_STEP,
                    DEADZONE_MIN,
                    DEADZONE_MAX,
                );
                let diff = (next - settings.left_deadzone).abs() > 1e-4;
                settings.left_deadzone = next;
                diff
            }
            FOCUS_DEADZONE_RIGHT => {
                let next = step_clamped_f32(
                    settings.right_deadzone,
                    sign * DEADZONE_STEP,
                    DEADZONE_MIN,
                    DEADZONE_MAX,
                );
                let diff = (next - settings.right_deadzone).abs() > 1e-4;
                settings.right_deadzone = next;
                diff
            }
            FOCUS_LOOK_SENS => {
                let next = step_clamped_f32(
                    settings.look_sensitivity,
                    sign * SENSITIVITY_STEP,
                    SENSITIVITY_MIN,
                    SENSITIVITY_MAX,
                );
                let diff = (next - settings.look_sensitivity).abs() > 1e-4;
                settings.look_sensitivity = next;
                diff
            }
            FOCUS_RUMBLE_STRENGTH => {
                let next = step_clamped_f32(
                    settings.rumble_strength,
                    sign * RUMBLE_STEP,
                    RUMBLE_MIN,
                    RUMBLE_MAX,
                );
                let diff = (next - settings.rumble_strength).abs() > 1e-4;
                settings.rumble_strength = next;
                diff
            }
            FOCUS_GLYPH_STYLE => {
                settings.glyph_style = step_glyph_style(settings.glyph_style, dir);
                true
            }
            FOCUS_INVERT_Y => {
                settings.invert_look_y = !settings.invert_look_y;
                true
            }
            FOCUS_INVERT_X => {
                settings.invert_look_x = !settings.invert_look_x;
                true
            }
            FOCUS_RUMBLE_ENABLED => {
                settings.rumble_enabled = !settings.rumble_enabled;
                true
            }
            _ => false,
        };
        if changed {
            input.profile.bump_revision();
            self.settings_rev = self.settings_rev.wrapping_add(1);
        }
        changed
    }

    fn apply_smooth_scroll(&mut self, tab_idx: usize, scroll_y: f32) {
        if !scroll_y.is_finite() {
            return;
        }
        let clamped_y = scroll_y.clamp(-100.0, 100.0);
        self.scroll_accum_px += clamped_y * STICK_SCROLL_SPEED_PX_PER_SEC * FIXED_SCROLL_DT_SECS;
        let whole_px = self.scroll_accum_px.trunc();
        if whole_px.abs() >= 1.0 {
            self.scroll_accum_px -= whole_px;
            let scroll = &mut self.binding_scrolls[tab_idx];
            if !scroll.is_instance_valid() {
                return;
            }
            let view_h = BIND_SCROLL_RECT_PX[3] - BIND_SCROLL_RECT_PX[1];
            let max_scroll =
                (bind_total_height_px(self.binding_rows[tab_idx].len()) - view_h).max(0.0);
            let next = (scroll.get_v_scroll() as f32 + whole_px).clamp(0.0, max_scroll);
            scroll.set_v_scroll(next as i32);
        }
    }

    fn scroll_row_into_view(&mut self, tab_idx: usize, row_idx: usize) {
        let rect = bind_row_rect_px(row_idx);
        let view_h = BIND_SCROLL_RECT_PX[3] - BIND_SCROLL_RECT_PX[1];
        let scroll = &mut self.binding_scrolls[tab_idx];
        if !scroll.is_instance_valid() {
            return;
        }
        let cur = scroll.get_v_scroll() as f32;
        if rect[1] < cur {
            scroll.set_v_scroll(rect[1].max(0.0) as i32);
        } else if rect[3] > cur + view_h {
            scroll.set_v_scroll((rect[3] - view_h).max(0.0) as i32);
        }
    }

    // -----------------------------------------------------------------------
    // Mouse Button Edge Polling
    // -----------------------------------------------------------------------

    fn poll_buttons(&mut self, input: &mut InputManager) -> Option<ControlsMenuAction> {
        if poll_edge(self.close_button.is_pressed(), &mut self.prev_close_pressed) {
            return Some(ControlsMenuAction::Close);
        }
        if poll_edge(
            self.pause_menu_button.is_pressed(),
            &mut self.prev_pause_menu_pressed,
        ) {
            return Some(ControlsMenuAction::OpenEscapeMenu);
        }
        if poll_edge(
            self.reset_all_button.is_pressed(),
            &mut self.prev_reset_all_pressed,
        ) {
            self.settings_rev = self.settings_rev.wrapping_add(1);
            return Some(ControlsMenuAction::ResetAll);
        }
        for tab in ControlsTab::ALL {
            let idx = tab.index();
            if poll_edge(
                self.tab_buttons[idx].is_pressed(),
                &mut self.prev_tab_pressed[idx],
            ) {
                self.select_tab(tab);
                return None;
            }
        }
        if self.active_tab.is_binding_tab() {
            self.poll_binding_rows(self.active_tab.index())
        } else {
            self.poll_settings_page(input)
        }
    }

    fn poll_binding_rows(&mut self, tab_idx: usize) -> Option<ControlsMenuAction> {
        for (row_idx, row) in self.binding_rows[tab_idx].iter_mut().enumerate() {
            if poll_edge(row.kbm_button.is_pressed(), &mut row.prev_kbm_pressed) {
                self.focused_row[tab_idx] = row_idx;
                self.focused_col = COL_KBM;
                return Some(ControlsMenuAction::BeginCapture(
                    row.action,
                    BindingSlot::KeyboardMouse,
                ));
            }
            if poll_edge(row.pad_button.is_pressed(), &mut row.prev_pad_pressed) {
                self.focused_row[tab_idx] = row_idx;
                self.focused_col = COL_PAD;
                return Some(ControlsMenuAction::BeginCapture(
                    row.action,
                    BindingSlot::Gamepad,
                ));
            }
            if poll_edge(row.reset_button.is_pressed(), &mut row.prev_reset_pressed) {
                self.focused_row[tab_idx] = row_idx;
                self.focused_col = COL_RESET;
                return Some(ControlsMenuAction::ResetAction(row.action));
            }
        }
        None
    }

    fn poll_settings_page(&mut self, input: &mut InputManager) -> Option<ControlsMenuAction> {
        for (idx, card) in self.settings_page.presets.iter_mut().enumerate() {
            if poll_edge(card.button.is_pressed(), &mut card.prev_pressed) {
                self.settings_focus = idx;
                self.settings_rev = self.settings_rev.wrapping_add(1);
                return Some(ControlsMenuAction::ApplyPreset(card.preset));
            }
        }

        let sp = &mut self.settings_page;
        let settings = &mut input.profile.settings;
        let mut changed_focus: Option<usize> = None;

        if poll_edge(
            sp.deadzone_left.minus_button.is_pressed(),
            &mut sp.deadzone_left.prev_minus_pressed,
        ) {
            settings.left_deadzone = step_clamped_f32(
                settings.left_deadzone,
                -DEADZONE_STEP,
                DEADZONE_MIN,
                DEADZONE_MAX,
            );
            changed_focus = Some(FOCUS_DEADZONE_LEFT);
        } else if poll_edge(
            sp.deadzone_left.plus_button.is_pressed(),
            &mut sp.deadzone_left.prev_plus_pressed,
        ) {
            settings.left_deadzone = step_clamped_f32(
                settings.left_deadzone,
                DEADZONE_STEP,
                DEADZONE_MIN,
                DEADZONE_MAX,
            );
            changed_focus = Some(FOCUS_DEADZONE_LEFT);
        } else if poll_edge(
            sp.deadzone_right.minus_button.is_pressed(),
            &mut sp.deadzone_right.prev_minus_pressed,
        ) {
            settings.right_deadzone = step_clamped_f32(
                settings.right_deadzone,
                -DEADZONE_STEP,
                DEADZONE_MIN,
                DEADZONE_MAX,
            );
            changed_focus = Some(FOCUS_DEADZONE_RIGHT);
        } else if poll_edge(
            sp.deadzone_right.plus_button.is_pressed(),
            &mut sp.deadzone_right.prev_plus_pressed,
        ) {
            settings.right_deadzone = step_clamped_f32(
                settings.right_deadzone,
                DEADZONE_STEP,
                DEADZONE_MIN,
                DEADZONE_MAX,
            );
            changed_focus = Some(FOCUS_DEADZONE_RIGHT);
        } else if poll_edge(
            sp.look_sensitivity.minus_button.is_pressed(),
            &mut sp.look_sensitivity.prev_minus_pressed,
        ) {
            settings.look_sensitivity = step_clamped_f32(
                settings.look_sensitivity,
                -SENSITIVITY_STEP,
                SENSITIVITY_MIN,
                SENSITIVITY_MAX,
            );
            changed_focus = Some(FOCUS_LOOK_SENS);
        } else if poll_edge(
            sp.look_sensitivity.plus_button.is_pressed(),
            &mut sp.look_sensitivity.prev_plus_pressed,
        ) {
            settings.look_sensitivity = step_clamped_f32(
                settings.look_sensitivity,
                SENSITIVITY_STEP,
                SENSITIVITY_MIN,
                SENSITIVITY_MAX,
            );
            changed_focus = Some(FOCUS_LOOK_SENS);
        } else if poll_edge(
            sp.rumble_strength.minus_button.is_pressed(),
            &mut sp.rumble_strength.prev_minus_pressed,
        ) {
            settings.rumble_strength = step_clamped_f32(
                settings.rumble_strength,
                -RUMBLE_STEP,
                RUMBLE_MIN,
                RUMBLE_MAX,
            );
            changed_focus = Some(FOCUS_RUMBLE_STRENGTH);
        } else if poll_edge(
            sp.rumble_strength.plus_button.is_pressed(),
            &mut sp.rumble_strength.prev_plus_pressed,
        ) {
            settings.rumble_strength = step_clamped_f32(
                settings.rumble_strength,
                RUMBLE_STEP,
                RUMBLE_MIN,
                RUMBLE_MAX,
            );
            changed_focus = Some(FOCUS_RUMBLE_STRENGTH);
        } else if poll_edge(sp.glyph_button.is_pressed(), &mut sp.prev_glyph_pressed) {
            settings.glyph_style = step_glyph_style(settings.glyph_style, 1);
            changed_focus = Some(FOCUS_GLYPH_STYLE);
        } else if poll_edge(sp.invert_y.button.is_pressed(), &mut sp.invert_y.prev_pressed) {
            settings.invert_look_y = !settings.invert_look_y;
            changed_focus = Some(FOCUS_INVERT_Y);
        } else if poll_edge(sp.invert_x.button.is_pressed(), &mut sp.invert_x.prev_pressed) {
            settings.invert_look_x = !settings.invert_look_x;
            changed_focus = Some(FOCUS_INVERT_X);
        } else if poll_edge(sp.southpaw.button.is_pressed(), &mut sp.southpaw.prev_pressed) {
            let next = !settings.southpaw_sticks;
            input.profile.set_southpaw_sticks(next);
            self.settings_focus = FOCUS_SOUTHPAW;
            self.settings_rev = self.settings_rev.wrapping_add(1);
            return Some(ControlsMenuAction::SettingsChanged);
        } else if poll_edge(
            sp.rumble_enabled.button.is_pressed(),
            &mut sp.rumble_enabled.prev_pressed,
        ) {
            settings.rumble_enabled = !settings.rumble_enabled;
            changed_focus = Some(FOCUS_RUMBLE_ENABLED);
        } else if poll_edge(sp.touch_button.is_pressed(), &mut sp.prev_touch_pressed) {
            let next = input.touch_controls_mode().step(1);
            input.set_touch_controls_mode(next);
            self.settings_focus = FOCUS_TOUCH_CONTROLS;
            self.settings_rev = self.settings_rev.wrapping_add(1);
            return Some(ControlsMenuAction::SettingsChanged);
        }

        if let Some(focus) = changed_focus {
            self.settings_focus = focus;
            input.profile.bump_revision();
            self.settings_rev = self.settings_rev.wrapping_add(1);
            return Some(ControlsMenuAction::SettingsChanged);
        }
        None
    }

    fn reset_button_edges(&mut self) {
        self.prev_close_pressed = false;
        self.prev_tab_pressed = [false; TAB_COUNT];
        self.prev_pause_menu_pressed = false;
        self.prev_reset_all_pressed = false;
        for rows in &mut self.binding_rows {
            for row in rows {
                row.prev_kbm_pressed = false;
                row.prev_pad_pressed = false;
                row.prev_reset_pressed = false;
            }
        }
        let sp = &mut self.settings_page;
        for card in &mut sp.presets {
            card.prev_pressed = false;
        }
        sp.deadzone_left.prev_minus_pressed = false;
        sp.deadzone_left.prev_plus_pressed = false;
        sp.deadzone_right.prev_minus_pressed = false;
        sp.deadzone_right.prev_plus_pressed = false;
        sp.look_sensitivity.prev_minus_pressed = false;
        sp.look_sensitivity.prev_plus_pressed = false;
        sp.rumble_strength.prev_minus_pressed = false;
        sp.rumble_strength.prev_plus_pressed = false;
        sp.prev_glyph_pressed = false;
        sp.invert_y.prev_pressed = false;
        sp.invert_x.prev_pressed = false;
        sp.southpaw.prev_pressed = false;
        sp.rumble_enabled.prev_pressed = false;
        sp.prev_touch_pressed = false;
    }

    fn select_tab(&mut self, tab: ControlsTab) {
        if self.active_tab == tab || !self.is_valid() {
            return;
        }
        self.active_tab = tab;
        self.scroll_accum_px = 0.0;
        let show_bindings = tab.is_binding_tab();
        self.col_header.set_visible(show_bindings);
        for (i, scroll) in self.binding_scrolls.iter_mut().enumerate() {
            scroll.set_visible(show_bindings && tab.index() == i);
        }
        self.settings_page.root.set_visible(!show_bindings);
        self.reset_button_edges();

        for candidate in ControlsTab::ALL {
            let idx = candidate.index();
            apply_tab_state(&mut self.tab_buttons[idx], &self.styles.common, candidate == tab);
        }
    }

    // -----------------------------------------------------------------------
    // Dirty-Checked Refresh
    // -----------------------------------------------------------------------

    #[inline]
    fn current_dirty_key(&self, input: &InputManager) -> DirtyKey {
        let tab_idx = self.active_tab.index().min(2);
        DirtyKey {
            display_rev: input.display_revision(),
            capture_target: input.capture_target(),
            active_tab: self.active_tab,
            focused_row: self.focused_row[tab_idx],
            focused_col: self.focused_col,
            settings_focus: self.settings_focus,
            settings_rev: self.settings_rev,
            active_device: input.active_device(),
            resolved_family: input.resolved_family(),
            has_controller: input.has_connected_controller(),
            touch_mode: input.touch_controls_mode(),
            status_dirty: self.status_dirty,
        }
    }

    fn refresh(&mut self, input: &InputManager) {
        if !self.is_valid() {
            self.visible = false;
            return;
        }
        self.status_dirty = false;
        self.last_dirty = Some(self.current_dirty_key(input));

        self.refresh_header(input);
        self.refresh_footer(input);

        if self.active_tab.is_binding_tab() {
            self.refresh_binding_tab(self.active_tab.index(), input);
        } else {
            self.refresh_settings_page(input);
        }
    }

    fn refresh_header(&mut self, input: &InputManager) {
        let connected = input.has_connected_controller();
        let active_device = input.active_device();
        let family = input.resolved_family();
        self.device_pill.add_theme_stylebox_override(
            "panel",
            if connected {
                &self.styles.device_pad
            } else if active_device == InputDeviceKind::Touch {
                &self.styles.device_touch
            } else {
                &self.styles.device_kbm
            },
        );
        let icon_kind = if connected {
            StickerIcon::Gamepad
        } else if active_device == InputDeviceKind::Touch {
            StickerIcon::DisplayMonitor
        } else {
            StickerIcon::KeyboardMouse
        };
        if let Some(tex) = make_sticker_texture(icon_kind) {
            self.device_icon.set_texture(&tex);
        }
        self.scratch_buf.clear();
        if connected {
            let name = input.connected_controller_name();
            if name.is_empty() {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("Connected: {} Controller", family_label(family)),
                );
            } else {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("{name} ({})", family_label(family)),
                );
            }
            self.device_label
                .add_theme_color_override("font_color", rgb(LIME_INK_RGB));
        } else if active_device == InputDeviceKind::Touch {
            self.scratch_buf
                .push_str("Touch Controls • Pair Bluetooth controller anytime");
            self.device_label
                .add_theme_color_override("font_color", rgb(GOLD_INK_RGB));
        } else {
            self.scratch_buf
                .push_str("Keyboard & Mouse • Plug in controller anytime");
            self.device_label
                .add_theme_color_override("font_color", rgb(TEAL_INK_RGB));
        }
        self.device_label.set_text(&self.scratch_buf);

        self.scratch_buf.clear();
        match active_device {
            InputDeviceKind::Gamepad => {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("[{}] Resume", family.ui_cancel_label()),
                );
            }
            InputDeviceKind::KeyboardMouse => self.scratch_buf.push_str("[Esc] Resume"),
            InputDeviceKind::Touch => self.scratch_buf.push_str("Resume"),
        }
        self.close_button.set_text(&self.scratch_buf);
    }

    fn refresh_footer(&mut self, input: &InputManager) {
        if let Some((action, slot)) = input.capture_target() {
            self.toast_panel
                .add_theme_stylebox_override("panel", &self.styles.toast_active);
            self.scratch_buf.clear();
            let slot_name = match slot {
                BindingSlot::KeyboardMouse => "Key / Mouse",
                BindingSlot::Gamepad => "Controller button",
            };
            write_fmt(
                &mut self.scratch_buf,
                format_args!(
                    "Listening for {slot_name} for {}... (Esc to cancel)",
                    action.display_name()
                ),
            );
            self.toast_label.set_text(&self.scratch_buf);
            self.toast_label
                .add_theme_color_override("font_color", rgb(ORANGE_INK_RGB));
        } else {
            self.toast_panel.add_theme_stylebox_override(
                "panel",
                if self.status_is_highlight {
                    &self.styles.toast_active
                } else {
                    &self.styles.toast_idle
                },
            );
            self.toast_label.set_text(&self.status_message);
            self.toast_label.add_theme_color_override(
                "font_color",
                if self.status_is_highlight {
                    rgb(GOLD_INK_RGB)
                } else {
                    rgb(COCOA_MUTED_RGB)
                },
            );
        }

        let device = input.active_device();
        let fam = input.resolved_family();
        self.scratch_buf.clear();
        match (device, self.active_tab.is_binding_tab()) {
            (InputDeviceKind::Touch, _) => {
                self.scratch_buf
                    .push_str("Tap tabs, bindings, or settings • Changes save automatically");
            }
            (InputDeviceKind::Gamepad, false) => {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!(
                        "[{}/{}] Tabs • [D-Pad ↑↓] Select • [←→] Adjust • [{}] Toggle • [{}] Pause/Save • [{}] Close",
                        fam.ui_tab_prev_label(),
                        fam.ui_tab_next_label(),
                        fam.ui_confirm_label(),
                        fam.ui_secondary_label(),
                        fam.ui_cancel_label()
                    ),
                );
            }
            (InputDeviceKind::Gamepad, true) => {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!(
                        "[{}/{}] Tabs • [D-Pad/Stick] Move • [{}] Rebind • [{}] Unbind • [{}] Reset • [{}] Close",
                        fam.ui_tab_prev_label(),
                        fam.ui_tab_next_label(),
                        fam.ui_confirm_label(),
                        fam.ui_tertiary_label(),
                        fam.ui_secondary_label(),
                        fam.ui_cancel_label()
                    ),
                );
            }
            (InputDeviceKind::KeyboardMouse, false) => {
                self.scratch_buf.push_str(
                    "[Q/E / Click] Tabs • [↑/↓] Select • [←/→] Adjust • [Enter] Toggle • [Esc] Close",
                );
            }
            (InputDeviceKind::KeyboardMouse, true) => {
                self.scratch_buf.push_str(
                    "[Q/E / Click] Tabs • [Arrows/Enter] Rebind • [R] Unbind • [X] Reset • [Esc] Close",
                );
            }
        }
        self.legend_label.set_text(&self.scratch_buf);
    }

    fn refresh_binding_tab(&mut self, tab_idx: usize, input: &InputManager) {
        let family = input.resolved_family();
        let capture = input.capture_target();
        let focused_row = self.focused_row[tab_idx];
        let focused_col = self.focused_col;

        for (row_idx, row) in self.binding_rows[tab_idx].iter_mut().enumerate() {
            let is_row_focused = row_idx == focused_row;
            row.card.add_theme_stylebox_override(
                "panel",
                if is_row_focused {
                    &self.styles.row_focused
                } else {
                    &self.styles.row_normal
                },
            );

            let cap_kbm = capture == Some((row.action, BindingSlot::KeyboardMouse));
            let kbm_style = if cap_kbm {
                &self.styles.bind_capturing
            } else if is_row_focused && focused_col == COL_KBM {
                &self.styles.bind_focused
            } else {
                &self.styles.bind_normal
            };
            row.kbm_button
                .add_theme_stylebox_override("normal", kbm_style);
            if cap_kbm {
                row.kbm_button.set_text("Press key...");
                row.kbm_button
                    .add_theme_color_override("font_color", godot::builtin::Color::WHITE);
            } else {
                let lbl = input.profile.binding_label_kbm(row.action);
                row.kbm_button.set_text(&lbl);
                row.kbm_button
                    .add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
            }

            let cap_pad = capture == Some((row.action, BindingSlot::Gamepad));
            let pad_style = if cap_pad {
                &self.styles.bind_capturing
            } else if is_row_focused && focused_col == COL_PAD {
                &self.styles.bind_focused
            } else {
                &self.styles.bind_normal
            };
            row.pad_button
                .add_theme_stylebox_override("normal", pad_style);
            if cap_pad {
                row.pad_button.set_text("Press button...");
                row.pad_button
                    .add_theme_color_override("font_color", godot::builtin::Color::WHITE);
            } else {
                let lbl = input.profile.binding_label_gamepad(row.action, family);
                row.pad_button.set_text(&lbl);
                row.pad_button
                    .add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
            }

            let reset_focused = is_row_focused && focused_col == COL_RESET;
            row.reset_button.add_theme_stylebox_override(
                "normal",
                if reset_focused {
                    &self.styles.mini_focused
                } else {
                    &self.styles.mini_normal
                },
            );
            sync_button_icon_margins(&mut row.reset_button);
            row.reset_button.add_theme_color_override(
                "font_color",
                if reset_focused {
                    rgb(ESPRESSO_INK_RGB)
                } else {
                    rgb(COCOA_MUTED_RGB)
                },
            );
        }
    }

    fn refresh_settings_page(&mut self, input: &InputManager) {
        let focus = self.settings_focus;
        let active_preset = input.profile.active_preset;
        let settings = &input.profile.settings;
        let sp = &mut self.settings_page;

        for (idx, card) in sp.presets.iter_mut().enumerate() {
            let is_active = card.preset == active_preset;
            let is_focused = focus == idx;
            let style = match (is_active, is_focused) {
                (true, true) => &self.styles.preset_active_focused,
                (true, false) => &self.styles.preset_active,
                (false, true) => &self.styles.preset_focused,
                (false, false) => &self.styles.preset_normal,
            };
            card.button.add_theme_stylebox_override("normal", style);
            card.title_label.add_theme_color_override(
                "font_color",
                if is_active || is_focused {
                    rgb(GOLD_INK_RGB)
                } else {
                    rgb(ESPRESSO_INK_RGB)
                },
            );
        }

        // Left column steppers.
        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("{:.0}%", settings.left_deadzone * 100.0),
        );
        sp.deadzone_left.value_label.set_text(&self.scratch_buf);
        sp.deadzone_left.row_panel.add_theme_stylebox_override(
            "panel",
            if focus == FOCUS_DEADZONE_LEFT {
                &self.styles.row_focused
            } else {
                &self.styles.row_normal
            },
        );

        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("{:.0}%", settings.right_deadzone * 100.0),
        );
        sp.deadzone_right.value_label.set_text(&self.scratch_buf);
        sp.deadzone_right.row_panel.add_theme_stylebox_override(
            "panel",
            if focus == FOCUS_DEADZONE_RIGHT {
                &self.styles.row_focused
            } else {
                &self.styles.row_normal
            },
        );

        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("{:.1}×", settings.look_sensitivity),
        );
        sp.look_sensitivity.value_label.set_text(&self.scratch_buf);
        sp.look_sensitivity.row_panel.add_theme_stylebox_override(
            "panel",
            if focus == FOCUS_LOOK_SENS {
                &self.styles.row_focused
            } else {
                &self.styles.row_normal
            },
        );

        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("{:.0}%", settings.rumble_strength * 100.0),
        );
        sp.rumble_strength.value_label.set_text(&self.scratch_buf);
        sp.rumble_strength.row_panel.add_theme_stylebox_override(
            "panel",
            if focus == FOCUS_RUMBLE_STRENGTH {
                &self.styles.row_focused
            } else {
                &self.styles.row_normal
            },
        );

        // Glyph style cycler.
        self.scratch_buf.clear();
        let resolved = settings.glyph_style.resolve(input.resolved_family());
        if settings.glyph_style == ControllerGlyphStyle::Auto {
            write_fmt(
                &mut self.scratch_buf,
                format_args!("Auto ({})", family_label(resolved)),
            );
        } else {
            self.scratch_buf
                .push_str(settings.glyph_style.display_name());
        }
        sp.glyph_button.set_text(&self.scratch_buf);
        sp.glyph_row_panel.add_theme_stylebox_override(
            "panel",
            if focus == FOCUS_GLYPH_STYLE {
                &self.styles.row_focused
            } else {
                &self.styles.row_normal
            },
        );
        sp.glyph_button.add_theme_stylebox_override(
            "normal",
            if focus == FOCUS_GLYPH_STYLE {
                &self.styles.bind_focused
            } else {
                &self.styles.bind_normal
            },
        );

        // Right column toggles.
        refresh_toggle_row(
            &mut sp.invert_y,
            settings.invert_look_y,
            focus == FOCUS_INVERT_Y,
            &self.styles,
        );
        refresh_toggle_row(
            &mut sp.invert_x,
            settings.invert_look_x,
            focus == FOCUS_INVERT_X,
            &self.styles,
        );
        refresh_toggle_row(
            &mut sp.southpaw,
            settings.southpaw_sticks,
            focus == FOCUS_SOUTHPAW,
            &self.styles,
        );
        refresh_toggle_row(
            &mut sp.rumble_enabled,
            settings.rumble_enabled,
            focus == FOCUS_RUMBLE_ENABLED,
            &self.styles,
        );

        // Touch controls mode cycler (col 1, row 4).
        let touch_mode = input.touch_controls_mode();
        self.scratch_buf.clear();
        if touch_mode == TouchControlsMode::Auto {
            let resolved_state = if input.should_show_touch_controls() {
                "On"
            } else {
                "Off"
            };
            write_fmt(
                &mut self.scratch_buf,
                format_args!("Auto ({resolved_state})"),
            );
        } else {
            self.scratch_buf.push_str(touch_mode.display_name());
        }
        sp.touch_button.set_text(&self.scratch_buf);
        sp.touch_row_panel.add_theme_stylebox_override(
            "panel",
            if focus == FOCUS_TOUCH_CONTROLS {
                &self.styles.row_focused
            } else {
                &self.styles.row_normal
            },
        );
        sp.touch_button.add_theme_stylebox_override(
            "normal",
            if focus == FOCUS_TOUCH_CONTROLS {
                &self.styles.bind_focused
            } else {
                &self.styles.bind_normal
            },
        );
    }
}

// ---------------------------------------------------------------------------
// Godot Subtree Builders
// ---------------------------------------------------------------------------

fn refresh_toggle_row(
    row: &mut ToggleRowNodes,
    enabled: bool,
    focused: bool,
    styles: &ControlsStyles,
) {
    row.row_panel.add_theme_stylebox_override(
        "panel",
        if focused {
            &styles.row_focused
        } else {
            &styles.row_normal
        },
    );
    row.button.set_text(if enabled { "ON" } else { "OFF" });
    let btn_style = if focused {
        &styles.toggle_focused
    } else if enabled {
        &styles.toggle_on
    } else {
        &styles.toggle_off
    };
    row.button.add_theme_stylebox_override("normal", btn_style);
    row.button.add_theme_color_override(
        "font_color",
        if enabled {
            godot::builtin::Color::WHITE
        } else if focused {
            rgb(ESPRESSO_INK_RGB)
        } else {
            rgb(COCOA_MUTED_RGB)
        },
    );
}

fn build_column_header() -> Gd<Panel> {
    let mut header = Panel::new_alloc();
    set_control_rect(&mut header, COL_HDR_RECT_PX);
    header.set_mouse_filter(MouseFilter::IGNORE);
    header.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgb(CARD_WELL_RGB),
            rgb(CARAMEL_BORDER_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
    );
    let cols: [(Option<StickerIcon>, &str, [f32; 4], HorizontalAlignment); 4] = [
        (None, "ACTION", COL_HDR_ACTION_RECT_PX, HorizontalAlignment::LEFT),
        (
            Some(StickerIcon::KeyboardMouse),
            "KEYBOARD / MOUSE",
            COL_HDR_KBM_RECT_PX,
            HorizontalAlignment::CENTER,
        ),
        (
            Some(StickerIcon::Gamepad),
            "CONTROLLER",
            COL_HDR_PAD_RECT_PX,
            HorizontalAlignment::CENTER,
        ),
        (
            Some(StickerIcon::MenuRefresh),
            "RESET",
            COL_HDR_RESET_RECT_PX,
            HorizontalAlignment::CENTER,
        ),
    ];
    for (icon, text, rect, align) in cols {
        if let Some(sticker) = icon {
            let mut row = HBoxContainer::new_alloc();
            row.set_mouse_filter(MouseFilter::IGNORE);
            row.set_alignment(AlignmentMode::CENTER);
            row.add_theme_constant_override("separation", 5);
            set_control_rect(&mut row, rect);
            let mut ic =
                make_sticker_icon_rect(sticker, Vector2::ZERO, Vector2::new(14.0, 14.0));
            ic.set_custom_minimum_size(Vector2::new(14.0, 14.0));
            ic.set_v_size_flags(SizeFlags::SHRINK_CENTER);
            row.add_child(&ic);
            let mut lbl = make_bold_label(text, FONT_CAPTION_PX, rgb(ESPRESSO_INK_RGB));
            lbl.set_horizontal_alignment(HorizontalAlignment::LEFT);
            lbl.set_vertical_alignment(VerticalAlignment::CENTER);
            lbl.set_v_size_flags(SizeFlags::SHRINK_CENTER);
            lbl.set_clip_text(false);
            row.add_child(&lbl);
            header.add_child(&row);
        } else {
            let mut lbl = make_bold_label(text, FONT_CAPTION_PX, rgb(ESPRESSO_INK_RGB));
            set_control_rect(&mut lbl, rect);
            lbl.set_horizontal_alignment(align);
            lbl.set_vertical_alignment(VerticalAlignment::CENTER);
            header.add_child(&lbl);
        }
    }
    header
}

fn build_binding_tab(
    tab: ControlsTab,
    styles: &ControlsStyles,
) -> (Gd<ScrollContainer>, Vec<BindingRowNodes>) {
    let mut scroll = ScrollContainer::new_alloc();
    set_control_rect(&mut scroll, BIND_SCROLL_RECT_PX);
    scroll.set_horizontal_scroll_mode(ScrollMode::DISABLED);
    scroll.set_vertical_scroll_mode(ScrollMode::AUTO);
    scroll.set_visible(tab == ControlsTab::Gameplay);
    style_toybox_scrollbar(&mut scroll);

    let actions = collect_actions_for_tab(tab);
    let total_h = bind_total_height_px(actions.len());
    let mut canvas = Control::new_alloc();
    canvas.set_custom_minimum_size(Vector2::new(SCROLL_INNER_W_PX, total_h));
    canvas.set_size(Vector2::new(SCROLL_INNER_W_PX, total_h));

    let mut rows = Vec::with_capacity(actions.len());
    for (idx, action) in actions.into_iter().enumerate() {
        let rect = bind_row_rect_px(idx);
        let mut card = Panel::new_alloc();
        set_control_rect(&mut card, rect);
        card.add_theme_stylebox_override("panel", &styles.row_normal);

        let accent = category_accent_rgb(action.category());
        let mut bar = ColorRect::new_alloc();
        set_control_rect(&mut bar, ROW_ACCENT_RECT_PX);
        bar.set_color(rgb(accent));
        bar.set_mouse_filter(MouseFilter::IGNORE);
        card.add_child(&bar);

        let action_icon = make_sticker_icon_rect(
            action_sticker_icon(action),
            Vector2::new(ROW_ICON_RECT_PX[0], ROW_ICON_RECT_PX[1]),
            Vector2::new(
                ROW_ICON_RECT_PX[2] - ROW_ICON_RECT_PX[0],
                ROW_ICON_RECT_PX[3] - ROW_ICON_RECT_PX[1],
            ),
        );
        card.add_child(&action_icon);

        let mut name_lbl = make_bold_label(action.display_name(), FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(&mut name_lbl, ROW_NAME_RECT_PX);
        name_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&name_lbl);

        let mut desc_lbl = make_label(action.description(), FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut desc_lbl, ROW_DESC_RECT_PX);
        desc_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&desc_lbl);

        let mut kbm_button = make_action_button(
            "...",
            FONT_BODY_PX,
            &styles.bind_normal,
            &styles.bind_hover,
            &styles.bind_focused,
            &styles.common.action_pressed,
            &styles.common.disabled_btn,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        kbm_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut kbm_button, ROW_KBM_BTN_RECT_PX);
        card.add_child(&kbm_button);

        let mut pad_button = make_action_button(
            "...",
            FONT_BODY_PX,
            &styles.bind_normal,
            &styles.bind_hover,
            &styles.bind_focused,
            &styles.common.action_pressed,
            &styles.common.disabled_btn,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        pad_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut pad_button, ROW_PAD_BTN_RECT_PX);
        card.add_child(&pad_button);

        let mut reset_button = make_action_button(
            "Reset",
            FONT_SMALL_PX,
            &styles.mini_normal,
            &styles.mini_hover,
            &styles.mini_focused,
            &styles.common.action_pressed,
            &styles.common.disabled_btn,
            rgb(COCOA_MUTED_RGB),
            false,
        );
        reset_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut reset_button, ROW_RESET_BTN_RECT_PX);
        let _ = attach_button_icon(&mut reset_button, StickerIcon::MenuRefresh, 14.0, 7.0);
        card.add_child(&reset_button);

        canvas.add_child(&card);
        rows.push(BindingRowNodes {
            action,
            card,
            kbm_button,
            pad_button,
            reset_button,
            prev_kbm_pressed: false,
            prev_pad_pressed: false,
            prev_reset_pressed: false,
        });
    }

    scroll.add_child(&canvas);
    (scroll, rows)
}

fn build_stepper_row(
    parent: &mut Gd<Control>,
    col: usize,
    row: usize,
    icon: StickerIcon,
    title: &str,
    desc: &str,
    styles: &ControlsStyles,
) -> StepperRowNodes {
    let mut row_panel = Panel::new_alloc();
    set_control_rect(&mut row_panel, settings_row_rect_px(col, row));
    row_panel.add_theme_stylebox_override("panel", &styles.row_normal);

    let row_icon = make_sticker_icon_rect(
        icon,
        Vector2::new(12.0, 18.0),
        Vector2::new(22.0, 22.0),
    );
    row_panel.add_child(&row_icon);

    let mut title_lbl = make_bold_label(title, FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
    set_control_rect(&mut title_lbl, SET_TITLE_RECT_PX);
    title_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    row_panel.add_child(&title_lbl);

    let mut desc_lbl = make_label(desc, FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
    set_control_rect(&mut desc_lbl, SET_DESC_RECT_PX);
    desc_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    row_panel.add_child(&desc_lbl);

    let mut minus_button = make_action_button(
        "-",
        FONT_BUTTON_PX,
        &styles.step_btn_normal,
        &styles.step_btn_hover,
        &styles.step_btn_focus,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        godot::builtin::Color::WHITE,
        true,
    );
    minus_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut minus_button, SET_MINUS_RECT_PX);
    row_panel.add_child(&minus_button);

    let mut val_bg = Panel::new_alloc();
    set_control_rect(&mut val_bg, SET_VALUE_RECT_PX);
    val_bg.set_mouse_filter(MouseFilter::IGNORE);
    val_bg.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgb(CARD_WELL_RGB),
            rgb(CARAMEL_BORDER_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
    );
    let mut value_label = make_bold_label("0%", FONT_SUBHEAD_PX, rgb(GOLD_INK_RGB));
    set_control_rect(
        &mut value_label,
        [
            0.0,
            0.0,
            SET_VALUE_RECT_PX[2] - SET_VALUE_RECT_PX[0],
            SET_VALUE_RECT_PX[3] - SET_VALUE_RECT_PX[1],
        ],
    );
    value_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    value_label.set_vertical_alignment(VerticalAlignment::CENTER);
    val_bg.add_child(&value_label);
    row_panel.add_child(&val_bg);

    let mut plus_button = make_action_button(
        "+",
        FONT_BUTTON_PX,
        &styles.step_btn_normal,
        &styles.step_btn_hover,
        &styles.step_btn_focus,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        godot::builtin::Color::WHITE,
        true,
    );
    plus_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut plus_button, SET_PLUS_RECT_PX);
    row_panel.add_child(&plus_button);

    parent.add_child(&row_panel);
    StepperRowNodes {
        row_panel,
        minus_button,
        plus_button,
        value_label,
        prev_minus_pressed: false,
        prev_plus_pressed: false,
    }
}

fn build_toggle_row(
    parent: &mut Gd<Control>,
    col: usize,
    row: usize,
    icon: StickerIcon,
    title: &str,
    desc: &str,
    styles: &ControlsStyles,
) -> ToggleRowNodes {
    let mut row_panel = Panel::new_alloc();
    set_control_rect(&mut row_panel, settings_row_rect_px(col, row));
    row_panel.add_theme_stylebox_override("panel", &styles.row_normal);

    let row_icon = make_sticker_icon_rect(
        icon,
        Vector2::new(12.0, 18.0),
        Vector2::new(22.0, 22.0),
    );
    row_panel.add_child(&row_icon);

    let mut title_lbl = make_bold_label(title, FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
    set_control_rect(&mut title_lbl, SET_TITLE_RECT_PX);
    title_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    row_panel.add_child(&title_lbl);

    let mut desc_lbl = make_label(desc, FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
    set_control_rect(&mut desc_lbl, SET_DESC_RECT_PX);
    desc_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    row_panel.add_child(&desc_lbl);

    let mut button = make_action_button(
        "OFF",
        FONT_SUBHEAD_PX,
        &styles.toggle_off,
        &styles.mini_hover,
        &styles.toggle_focused,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        rgb(COCOA_MUTED_RGB),
        false,
    );
    button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut button, SET_TOGGLE_RECT_PX);
    row_panel.add_child(&button);

    parent.add_child(&row_panel);
    ToggleRowNodes {
        row_panel,
        button,
        prev_pressed: false,
    }
}

fn build_settings_page(styles: &ControlsStyles) -> SettingsPageNodes {
    let mut root = Control::new_alloc();
    set_control_rect(&mut root, SETTINGS_PAGE_RECT_PX);
    root.set_visible(false);

    let presets_hdr = make_icon_header_row(
        Vector2::new(PRESETS_HDR_RECT_PX[0], PRESETS_HDR_RECT_PX[1]),
        Vector2::new(
            PRESETS_HDR_RECT_PX[2] - PRESETS_HDR_RECT_PX[0],
            PRESETS_HDR_RECT_PX[3] - PRESETS_HDR_RECT_PX[1],
        ),
        StickerIcon::Gamepad,
        18.0,
        "CONTROLLER PRESETS",
        FONT_SUBHEAD_PX,
        rgb(GOLD_INK_RGB),
    );
    root.add_child(&presets_hdr);

    let presets: [PresetCardNodes; PRESET_COUNT] = std::array::from_fn(|idx| {
        let preset = ControllerPreset::ALL[idx];
        let mut button = make_action_button(
            "",
            FONT_BODY_PX,
            &styles.preset_normal,
            &styles.mini_hover,
            &styles.preset_focused,
            &styles.common.action_pressed,
            &styles.common.disabled_btn,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut button, preset_rect_px(idx));

        let mut title_label = make_bold_label(preset.display_name(), FONT_EMPHASIS_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(&mut title_label, [12.0, 9.0, PRESET_W_PX - 12.0, 31.0]);
        button.add_child(&title_label);

        let mut desc_label = make_label(preset_summary(preset), FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut desc_label, [12.0, 33.0, PRESET_W_PX - 12.0, 53.0]);
        button.add_child(&desc_label);

        root.add_child(&button);
        PresetCardNodes {
            preset,
            button,
            title_label,
            prev_pressed: false,
        }
    });

    let left_hdr = make_icon_header_row(
        Vector2::new(SETTINGS_LEFT_HDR_RECT_PX[0], SETTINGS_LEFT_HDR_RECT_PX[1]),
        Vector2::new(
            SETTINGS_LEFT_HDR_RECT_PX[2] - SETTINGS_LEFT_HDR_RECT_PX[0],
            SETTINGS_LEFT_HDR_RECT_PX[3] - SETTINGS_LEFT_HDR_RECT_PX[1],
        ),
        StickerIcon::CameraLens,
        18.0,
        "STICKS, SENSITIVITY & GLYPHS",
        FONT_SUBHEAD_PX,
        rgb(TEAL_INK_RGB),
    );
    root.add_child(&left_hdr);

    let right_hdr = make_icon_header_row(
        Vector2::new(SETTINGS_RIGHT_HDR_RECT_PX[0], SETTINGS_RIGHT_HDR_RECT_PX[1]),
        Vector2::new(
            SETTINGS_RIGHT_HDR_RECT_PX[2] - SETTINGS_RIGHT_HDR_RECT_PX[0],
            SETTINGS_RIGHT_HDR_RECT_PX[3] - SETTINGS_RIGHT_HDR_RECT_PX[1],
        ),
        StickerIcon::SoundSpeaker,
        18.0,
        "CAMERA, STICKS & RUMBLE",
        FONT_SUBHEAD_PX,
        rgb(LIME_INK_RGB),
    );
    root.add_child(&right_hdr);

    let deadzone_left = build_stepper_row(
        &mut root,
        0,
        0,
        StickerIcon::Gamepad,
        "Left Stick Deadzone",
        "Ignore drift inside radial threshold",
        styles,
    );
    let deadzone_right = build_stepper_row(
        &mut root,
        0,
        1,
        StickerIcon::Gamepad,
        "Right Stick Deadzone",
        "Camera look stick radial deadzone",
        styles,
    );
    let look_sensitivity = build_stepper_row(
        &mut root,
        0,
        2,
        StickerIcon::CameraLens,
        "Look Sensitivity",
        "Camera turn speed multiplier (0.3×–2.5×)",
        styles,
    );
    let rumble_strength = build_stepper_row(
        &mut root,
        0,
        3,
        StickerIcon::SoundSpeaker,
        "Rumble Strength",
        "Vibration intensity for impacts & blasts",
        styles,
    );

    // Glyph style cycler row (col 0, row 4).
    let mut glyph_row_panel = Panel::new_alloc();
    set_control_rect(&mut glyph_row_panel, settings_row_rect_px(0, 4));
    glyph_row_panel.add_theme_stylebox_override("panel", &styles.row_normal);
    let glyph_icon = make_sticker_icon_rect(
        StickerIcon::KeycapPrompt,
        Vector2::new(12.0, 18.0),
        Vector2::new(22.0, 22.0),
    );
    glyph_row_panel.add_child(&glyph_icon);
    let mut glyph_title = make_bold_label("Button Glyph Style", FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
    set_control_rect(&mut glyph_title, SET_TITLE_RECT_PX);
    glyph_title.set_vertical_alignment(VerticalAlignment::CENTER);
    glyph_row_panel.add_child(&glyph_title);
    let mut glyph_desc = make_label(
        "Override detected controller icon family",
        FONT_CAPTION_PX,
        rgb(COCOA_MUTED_RGB),
    );
    set_control_rect(&mut glyph_desc, SET_DESC_RECT_PX);
    glyph_desc.set_vertical_alignment(VerticalAlignment::CENTER);
    glyph_row_panel.add_child(&glyph_desc);
    let mut glyph_button = make_action_button(
        "Auto",
        FONT_SUBHEAD_PX,
        &styles.bind_normal,
        &styles.bind_hover,
        &styles.bind_focused,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        rgb(ESPRESSO_INK_RGB),
        false,
    );
    glyph_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut glyph_button, SET_CYCLE_RECT_PX);
    glyph_row_panel.add_child(&glyph_button);
    root.add_child(&glyph_row_panel);

    let invert_y = build_toggle_row(
        &mut root,
        1,
        0,
        StickerIcon::CameraLens,
        "Invert Look Y",
        "Flip vertical camera stick pitch",
        styles,
    );
    let invert_x = build_toggle_row(
        &mut root,
        1,
        1,
        StickerIcon::CameraLens,
        "Invert Look X",
        "Flip horizontal camera stick yaw",
        styles,
    );
    let southpaw = build_toggle_row(
        &mut root,
        1,
        2,
        StickerIcon::CycleArrows,
        "Southpaw Sticks",
        "Swap Move and Look thumbsticks",
        styles,
    );
    let rumble_enabled = build_toggle_row(
        &mut root,
        1,
        3,
        StickerIcon::SoundSpeaker,
        "Rumble Enabled",
        "Controller vibration on jumps & slams",
        styles,
    );

    // Touch controls mode cycler row (col 1, row 4).
    let mut touch_row_panel = Panel::new_alloc();
    set_control_rect(&mut touch_row_panel, settings_row_rect_px(1, 4));
    touch_row_panel.add_theme_stylebox_override("panel", &styles.row_normal);
    let touch_icon = make_sticker_icon_rect(
        StickerIcon::DisplayMonitor,
        Vector2::new(12.0, 18.0),
        Vector2::new(22.0, 22.0),
    );
    touch_row_panel.add_child(&touch_icon);
    let mut touch_title = make_bold_label("Touch Controls", FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
    set_control_rect(&mut touch_title, SET_TITLE_RECT_PX);
    touch_title.set_vertical_alignment(VerticalAlignment::CENTER);
    touch_row_panel.add_child(&touch_title);
    let mut touch_desc = make_label(
        "On-screen mobile stick & buttons (Auto / On / Off)",
        FONT_CAPTION_PX,
        rgb(COCOA_MUTED_RGB),
    );
    set_control_rect(&mut touch_desc, SET_DESC_RECT_PX);
    touch_desc.set_vertical_alignment(VerticalAlignment::CENTER);
    touch_row_panel.add_child(&touch_desc);
    let mut touch_button = make_action_button(
        "Auto",
        FONT_SUBHEAD_PX,
        &styles.bind_normal,
        &styles.bind_hover,
        &styles.bind_focused,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        rgb(ESPRESSO_INK_RGB),
        false,
    );
    touch_button.set_name("TouchControlsModeBtn");
    touch_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut touch_button, SET_CYCLE_RECT_PX);
    touch_row_panel.add_child(&touch_button);
    root.add_child(&touch_row_panel);

    SettingsPageNodes {
        root,
        presets,
        deadzone_left,
        deadzone_right,
        look_sensitivity,
        rumble_strength,
        glyph_row_panel,
        glyph_button,
        prev_glyph_pressed: false,
        invert_y,
        invert_x,
        southpaw,
        rumble_enabled,
        touch_row_panel,
        touch_button,
        prev_touch_pressed: false,
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    fn assert_inside(name: &str, r: [f32; 4], max_w: f32, max_h: f32) {
        assert!(
            r[0] >= -0.01 && r[1] >= -0.01 && r[2] <= max_w + 0.01 && r[3] <= max_h + 0.01,
            "'{name}' exceeds bounds ({max_w}x{max_h}): {r:?}"
        );
        assert!(
            r[2] > r[0] && r[3] > r[1],
            "'{name}' has non-positive size: {r:?}"
        );
    }

    fn assert_no_overlaps(items: &[(&str, [f32; 4])], max_w: f32, max_h: f32) {
        for (i, &(a_name, a)) in items.iter().enumerate() {
            assert_inside(a_name, a, max_w, max_h);
            for &(b_name, b) in items.iter().skip(i + 1) {
                assert!(
                    !rects_overlap(a, b),
                    "'{a_name}' overlaps '{b_name}': {a:?} vs {b:?}"
                );
            }
        }
    }

    #[test]
    fn card_chrome_fits_viewport_with_zero_overlap() {
        assert_inside(
            "modal_card",
            [CARD_X_PX, CARD_Y_PX, CARD_X_PX + CARD_W_PX, CARD_Y_PX + CARD_H_PX],
            BASE_VIEWPORT_W_PX,
            BASE_VIEWPORT_H_PX,
        );

        let chrome: [(&str, [f32; 4]); 15] = [
            ("title", HEADER_TITLE_RECT_PX),
            ("device_pill", HEADER_DEVICE_PILL_RECT_PX),
            ("close_btn", HEADER_CLOSE_RECT_PX),
            ("tab_0", tab_rect_px(0)),
            ("tab_1", tab_rect_px(1)),
            ("tab_2", tab_rect_px(2)),
            ("tab_3", tab_rect_px(3)),
            ("divider_top", DIVIDER_TOP_RECT_PX),
            ("col_header", COL_HDR_RECT_PX),
            ("bind_scroll", BIND_SCROLL_RECT_PX),
            ("divider_bottom", DIVIDER_BOTTOM_RECT_PX),
            ("toast", FOOTER_TOAST_RECT_PX),
            ("pause_menu", FOOTER_PAUSE_MENU_RECT_PX),
            ("reset_all", FOOTER_RESET_ALL_RECT_PX),
            ("legend", FOOTER_LEGEND_RECT_PX),
        ];
        assert_no_overlaps(&chrome, CARD_W_PX, CARD_H_PX);
    }

    #[test]
    fn binding_row_interior_and_settings_page_have_zero_overlap() {
        let row_items: [(&str, [f32; 4]); 7] = [
            ("accent", ROW_ACCENT_RECT_PX),
            ("icon", ROW_ICON_RECT_PX),
            ("name", ROW_NAME_RECT_PX),
            ("desc", ROW_DESC_RECT_PX),
            ("kbm_btn", ROW_KBM_BTN_RECT_PX),
            ("pad_btn", ROW_PAD_BTN_RECT_PX),
            ("reset_btn", ROW_RESET_BTN_RECT_PX),
        ];
        assert_no_overlaps(&row_items, SCROLL_INNER_W_PX, BIND_ROW_H_PX);

        let col_hdr_items: [(&str, [f32; 4]); 4] = [
            ("action", COL_HDR_ACTION_RECT_PX),
            ("kbm", COL_HDR_KBM_RECT_PX),
            ("pad", COL_HDR_PAD_RECT_PX),
            ("reset", COL_HDR_RESET_RECT_PX),
        ];
        let hdr_w = COL_HDR_RECT_PX[2] - COL_HDR_RECT_PX[0];
        let hdr_h = COL_HDR_RECT_PX[3] - COL_HDR_RECT_PX[1];
        assert_no_overlaps(&col_hdr_items, hdr_w, hdr_h);

        let mut settings_items = vec![
            ("presets_hdr", PRESETS_HDR_RECT_PX),
            ("left_hdr", SETTINGS_LEFT_HDR_RECT_PX),
            ("right_hdr", SETTINGS_RIGHT_HDR_RECT_PX),
            ("preset_0", preset_rect_px(0)),
            ("preset_1", preset_rect_px(1)),
            ("preset_2", preset_rect_px(2)),
            ("preset_3", preset_rect_px(3)),
        ];
        for row in 0..5 {
            settings_items.push(("left_row", settings_row_rect_px(0, row)));
            settings_items.push(("right_row", settings_row_rect_px(1, row)));
        }
        assert_no_overlaps(&settings_items, CONTENT_W_PX, CONTENT_H_PX);

        let stepper_items: [(&str, [f32; 4]); 5] = [
            ("title", SET_TITLE_RECT_PX),
            ("desc", SET_DESC_RECT_PX),
            ("minus", SET_MINUS_RECT_PX),
            ("value", SET_VALUE_RECT_PX),
            ("plus", SET_PLUS_RECT_PX),
        ];
        assert_no_overlaps(&stepper_items, SETTINGS_COL_W_PX, SETTINGS_ROW_H_PX);

        let toggle_items: [(&str, [f32; 4]); 3] = [
            ("title", SET_TITLE_RECT_PX),
            ("desc", SET_DESC_RECT_PX),
            ("toggle", SET_TOGGLE_RECT_PX),
        ];
        assert_no_overlaps(&toggle_items, SETTINGS_COL_W_PX, SETTINGS_ROW_H_PX);
    }

    #[test]
    fn every_game_action_appears_in_exactly_one_binding_tab() {
        for &action in &GameAction::ALL {
            let count = ControlsTab::BINDING_TABS
                .iter()
                .filter(|&&tab| action_belongs_to_tab(action, tab))
                .count();
            assert_eq!(count, 1, "action {:?} must appear in exactly 1 tab", action);
        }
    }

    #[test]
    fn settings_focus_and_steppers_wrap_and_clamp_cleanly() {
        assert_eq!(step_settings_focus(0, -1, 0), 3);
        assert_eq!(step_settings_focus(3, 1, 0), 0);
        assert_eq!(step_settings_focus(1, 0, 1), FOCUS_DEADZONE_LEFT);
        assert_eq!(step_settings_focus(FOCUS_DEADZONE_LEFT, 0, -1), 0);
        assert_eq!(
            step_settings_focus(FOCUS_RUMBLE_ENABLED, 0, 1),
            FOCUS_TOUCH_CONTROLS
        );
        assert_eq!(step_settings_focus(FOCUS_TOUCH_CONTROLS, 0, 1), 0);
        assert_eq!(step_settings_focus(2, 0, -1), FOCUS_TOUCH_CONTROLS);

        assert!((step_clamped_f32(0.05, -0.05, DEADZONE_MIN, DEADZONE_MAX) - 0.05).abs() < 1e-4);
        assert!((step_clamped_f32(0.45, 0.05, DEADZONE_MIN, DEADZONE_MAX) - 0.45).abs() < 1e-4);
        assert!((step_clamped_f32(2.4, 0.1, SENSITIVITY_MIN, SENSITIVITY_MAX) - 2.5).abs() < 1e-4);
        assert!((step_clamped_f32(0.0, -0.1, RUMBLE_MIN, RUMBLE_MAX) - 0.0).abs() < 1e-4);

        assert_eq!(
            step_glyph_style(ControllerGlyphStyle::Auto, -1),
            ControllerGlyphStyle::Nintendo
        );
        assert_eq!(
            step_glyph_style(ControllerGlyphStyle::Nintendo, 1),
            ControllerGlyphStyle::Auto
        );
    }
}
