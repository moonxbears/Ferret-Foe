//! Unified Settings modal overlay covering Audio, Display & Gameplay, and Controls (with a
//! handoff button opening the canonical `ControlsMenu` keybinds & controller remapping overlay).

use crate::game::input::{
    ControllerFamily, ControllerPreset, InputDeviceKind, InputManager, MAX_LOOK_SENSITIVITY,
    MIN_LOOK_SENSITIVITY, TouchControlsMode, UiNavState,
};
use crate::game::menus::state::{poll_edge, step_linear_focus};
use crate::game::settings::{
    BASE_FOV_STEP_DEG, GameSettings, MAX_BASE_FOV_DEG, MAX_UI_SCALE, MAX_VOLUME_LINEAR,
    MIN_BASE_FOV_DEG, MIN_UI_SCALE, MIN_VOLUME_LINEAR, UI_SCALE_STEP, VOLUME_STEP_LINEAR,
    step_clamped_f32,
};
use crate::game::ui_art::{PuffyShape, StickerIcon, make_puffy_stylebox, make_sticker_icon_rect};
use crate::game::ui_theme::{
    BORDER_HAIRLINE_PX, CARD_INNER_RGB, CARD_WELL_RGB, CARAMEL_BORDER_RGB, COCOA_MUTED_RGB,
    COMBO_ORANGE_RGB, CYAN_RGB, CommonButtonStyles, DISABLED_FG_RGB, EMERALD_RGB,
    ESPRESSO_INK_RGB, FONT_BODY_PX, FONT_CAPTION_PX, FONT_SMALL_PX, FONT_SUBHEAD_PX,
    FONT_TITLE_MD_PX, GOLD_RGB, PALETTE_BERRY, PALETTE_CARD_IVORY, PALETTE_COMBO, PALETTE_CREAM,
    PALETTE_GOLD, PALETTE_LIME, PALETTE_MINT_CARD, PALETTE_TEAL, RADIUS_CARD_PX, RADIUS_SLOT_PX,
    TEAL_INK_RGB, UiAnchor, VIOLET_RGB, add_modal_header_ribbon, apply_button_styles,
    apply_tab_state, attach_button_icon, clear_button_icon, make_action_button, make_bold_label,
    make_box_style, make_focus_style, make_label, make_modal_board_style, make_recessed_well_style,
    make_value_bar_fill, rgb, rgba, set_anchored_rect, set_control_rect, set_value_bar_fill,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use crate::game::ui_theme::{MODAL_DIM_ALPHA, MODAL_DIM_RGB};
use godot::builtin::{Color, Vector2};
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use godot::classes::{Button, CanvasLayer, ColorRect, Control, Label, Panel, StyleBox};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::obj::NewAlloc as _;
use godot::prelude::Gd;
use std::fmt::Write as _;

const CARD_X_PX: f32 = 180.0;
const CARD_Y_PX: f32 = 62.0;
const CARD_W_PX: f32 = 920.0;
const CARD_H_PX: f32 = 596.0;
const PAD_X_PX: f32 = 24.0;
const INNER_W_PX: f32 = CARD_W_PX - PAD_X_PX * 2.0; // 872 px

const HEADER_TITLE_RECT_PX: [f32; 4] = [PAD_X_PX + 32.0, 14.0, 680.0, 48.0];
const HEADER_BACK_RECT_PX: [f32; 4] = [724.0, 14.0, CARD_W_PX - PAD_X_PX, 48.0];

const TAB_COUNT: usize = 3;
const TAB_Y_PX: f32 = 62.0;
const TAB_H_PX: f32 = 38.0;
const TAB_GAP_PX: f32 = 12.0;
const TAB_W_PX: f32 = (INNER_W_PX - TAB_GAP_PX * (TAB_COUNT as f32 - 1.0)) / TAB_COUNT as f32;

const WELL_RECT_PX: [f32; 4] = [PAD_X_PX, 112.0, CARD_W_PX - PAD_X_PX, 502.0];
const ROW_COUNT: usize = 6;
const ROW_X_PX: f32 = PAD_X_PX + 14.0;
const ROW_Y0_PX: f32 = 122.0;
const ROW_W_PX: f32 = INNER_W_PX - 28.0; // 844 px
const ROW_H_PX: f32 = 54.0;
const ROW_GAP_PX: f32 = 8.0;

// Interior rects inside each 844x54 row.
const ROW_TITLE_RECT_PX: [f32; 4] = [16.0, 4.0, 500.0, 28.0];
const ROW_DESC_RECT_PX: [f32; 4] = [16.0, 28.0, 500.0, 50.0];
const ROW_MINUS_RECT_PX: [f32; 4] = [520.0, 9.0, 572.0, 45.0];
const ROW_VALUE_RECT_PX: [f32; 4] = [580.0, 5.0, 768.0, 28.0];
const ROW_METER_RECT_PX: [f32; 4] = [586.0, 31.0, 762.0, 45.0];
const ROW_METER_W_PX: f32 = ROW_METER_RECT_PX[2] - ROW_METER_RECT_PX[0];
const ROW_PLUS_RECT_PX: [f32; 4] = [776.0, 9.0, 828.0, 45.0];
const ROW_WIDE_BTN_RECT_PX: [f32; 4] = [520.0, 9.0, 828.0, 45.0];
const ROW_TOGGLE_LEFT_RECT_PX: [f32; 4] = [520.0, 9.0, 668.0, 45.0];
const ROW_TEST_RIGHT_RECT_PX: [f32; 4] = [680.0, 9.0, 828.0, 45.0];

const TOAST_RECT_PX: [f32; 4] = [PAD_X_PX, 514.0, 710.0, 548.0];
const RESET_RECT_PX: [f32; 4] = [722.0, 514.0, CARD_W_PX - PAD_X_PX, 548.0];
const LEGEND_RECT_PX: [f32; 4] = [PAD_X_PX, 558.0, CARD_W_PX - PAD_X_PX, 582.0];

const LOOK_SENS_STEP: f32 = 0.1;

#[inline]
const fn tab_rect_px(idx: usize) -> [f32; 4] {
    let x0 = PAD_X_PX + idx as f32 * (TAB_W_PX + TAB_GAP_PX);
    [x0, TAB_Y_PX, x0 + TAB_W_PX, TAB_Y_PX + TAB_H_PX]
}

#[inline]
const fn row_rect_px(idx: usize) -> [f32; 4] {
    let y0 = ROW_Y0_PX + idx as f32 * (ROW_H_PX + ROW_GAP_PX);
    [ROW_X_PX, y0, ROW_X_PX + ROW_W_PX, y0 + ROW_H_PX]
}

/// Active tab inside [`SettingsOverlay`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SettingsTab {
    Audio = 0,
    DisplayGameplay = 1,
    Controls = 2,
}

impl SettingsTab {
    const ALL: [Self; TAB_COUNT] = [Self::Audio, Self::DisplayGameplay, Self::Controls];

    const fn index(self) -> usize {
        self as usize
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Audio => "AUDIO",
            Self::DisplayGameplay => "DISPLAY & GAMEPLAY",
            Self::Controls => "CONTROLS",
        }
    }

    const fn icon(self) -> StickerIcon {
        match self {
            Self::Audio => StickerIcon::SoundSpeaker,
            Self::DisplayGameplay => StickerIcon::DisplayMonitor,
            Self::Controls => StickerIcon::Gamepad,
        }
    }

    const fn row_count(self) -> usize {
        match self {
            Self::Audio => 5,
            Self::DisplayGameplay => 6,
            Self::Controls => 5,
        }
    }

    fn step(self, dir: i8) -> Self {
        let delta = if dir < 0 { -1isize } else { 1isize };
        Self::ALL[(self.index() as isize + delta).rem_euclid(TAB_COUNT as isize) as usize]
    }
}

/// Internal UI action emitted by [`SettingsOverlay`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    Back,
    Changed,
    ResetDefaults,
    TestAudio,
    OpenControlsRemapping,
}

struct SettingsRowNodes {
    panel: Gd<Panel>,
    title: Gd<Label>,
    desc: Gd<Label>,
    minus_btn: Gd<Button>,
    value_label: Gd<Label>,
    meter_track: Gd<Panel>,
    meter_fill: Gd<ColorRect>,
    plus_btn: Gd<Button>,
    wide_btn: Gd<Button>,
    aux_btn: Gd<Button>,
    prev_minus: bool,
    prev_plus: bool,
    prev_wide: bool,
    prev_aux: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DirtyKey {
    tab: SettingsTab,
    focused_row: usize,
    device: InputDeviceKind,
    family: ControllerFamily,
    settings_rev: u64,
    input_rev: u64,
    status_dirty: bool,
}

/// Unified Audio / Display & Gameplay / Controls settings modal overlay.
pub struct SettingsOverlay {
    root: Gd<Control>,
    back_button: Gd<Button>,
    tab_buttons: [Gd<Button>; TAB_COUNT],
    rows: [SettingsRowNodes; ROW_COUNT],
    toast_label: Gd<Label>,
    reset_button: Gd<Button>,
    legend_label: Gd<Label>,
    common: CommonButtonStyles,
    row_normal: Gd<StyleBox>,
    row_focused: Gd<StyleBox>,
    step_normal: Gd<StyleBox>,
    step_hover: Gd<StyleBox>,
    toggle_off: Gd<StyleBox>,
    toggle_on: Gd<StyleBox>,
    accent_btn: Gd<StyleBox>,
    danger_normal: Gd<StyleBox>,
    visible: bool,
    active_tab: SettingsTab,
    focused_row: usize,
    settings_rev: u64,
    prev_back: bool,
    prev_reset: bool,
    prev_tabs: [bool; TAB_COUNT],
    status_message: String,
    status_dirty: bool,
    last_dirty: Option<DirtyKey>,
    scratch: String,
}

impl SettingsOverlay {
    /// Builds the unified Settings modal once and mounts it under `layer`.
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let common = CommonButtonStyles::new(2.0);
        let row_normal = make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::RoundedCard, 0.0);
        let row_focused: Gd<StyleBox> =
            make_focus_style(rgb(CARD_INNER_RGB), RADIUS_CARD_PX, 0.0).upcast();
        let step_normal = make_puffy_stylebox(PALETTE_TEAL, PuffyShape::SlimPill, 2.0);
        let step_hover = make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, 2.0);
        let toggle_off = make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, 2.0);
        let toggle_on = make_puffy_stylebox(PALETTE_LIME, PuffyShape::SlimPill, 2.0);
        let accent_btn = make_puffy_stylebox(PALETTE_MINT_CARD, PuffyShape::SlimPill, 2.0);
        let danger_normal = make_puffy_stylebox(PALETTE_BERRY, PuffyShape::SlimPill, 2.0);
        let danger_hover = make_puffy_stylebox(PALETTE_COMBO, PuffyShape::SlimPill, 2.0);

        let mut root = Control::new_alloc();
        root.set_name("SettingsRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::STOP);
        root.set_visible(false);

        let mut scrim = ColorRect::new_alloc();
        scrim.set_anchors_preset(LayoutPreset::FULL_RECT);
        scrim.set_color(rgba(MODAL_DIM_RGB, MODAL_DIM_ALPHA));
        scrim.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&scrim);

        let mut card = Panel::new_alloc();
        card.set_name("SettingsCard");
        set_anchored_rect(
            &mut card,
            [CARD_X_PX, CARD_Y_PX, CARD_X_PX + CARD_W_PX, CARD_Y_PX + CARD_H_PX],
            UiAnchor::Center,
        );
        card.add_theme_stylebox_override("panel", &make_modal_board_style());

        add_modal_header_ribbon(&mut card, CARD_W_PX, 50.0);

        let icon = make_sticker_icon_rect(
            StickerIcon::MenuSettingsGear,
            Vector2::new(PAD_X_PX, 17.0),
            Vector2::new(28.0, 28.0),
        );
        card.add_child(&icon);

        let mut title = make_bold_label("SETTINGS", FONT_TITLE_MD_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(&mut title, HEADER_TITLE_RECT_PX);
        title.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&title);

        let mut back_button = make_action_button(
            "[Esc / B] Back",
            FONT_BODY_PX,
            &common.close_normal,
            &common.close_hover,
            &common.close_focus,
            &common.close_pressed,
            &common.disabled_btn,
            Color::WHITE,
            true,
        );
        back_button.set_name("SettingsBackBtn");
        back_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut back_button, HEADER_BACK_RECT_PX);
        attach_button_icon(&mut back_button, StickerIcon::MenuBackArrow, 18.0, 10.0);
        card.add_child(&back_button);

        let tab_buttons: [Gd<Button>; TAB_COUNT] = std::array::from_fn(|idx| {
            let tab = SettingsTab::ALL[idx];
            let mut btn = make_action_button(
                tab.label(),
                FONT_SUBHEAD_PX,
                &common.tab_inactive,
                &common.tab_hover,
                &common.tab_focus,
                &common.tab_active,
                &common.disabled_btn,
                rgb(COCOA_MUTED_RGB),
                false,
            );
            btn.set_name(&format!("SettingsTabBtn{idx}"));
            apply_tab_state(&mut btn, &common, tab == SettingsTab::Audio);
            set_control_rect(&mut btn, tab_rect_px(idx));
            attach_button_icon(&mut btn, tab.icon(), 22.0, 12.0);
            card.add_child(&btn);
            btn
        });

        let mut well = Panel::new_alloc();
        well.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut well, WELL_RECT_PX);
        well.add_theme_stylebox_override("panel", &make_recessed_well_style());
        card.add_child(&well);

        let rows: [SettingsRowNodes; ROW_COUNT] = std::array::from_fn(|idx| {
            let mut panel = Panel::new_alloc();
            panel.set_name(&format!("SettingsRow{idx}"));
            set_control_rect(&mut panel, row_rect_px(idx));
            panel.add_theme_stylebox_override("panel", &row_normal);

            let mut title = make_bold_label("", FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
            set_control_rect(&mut title, ROW_TITLE_RECT_PX);
            title.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&title);

            let mut desc = make_label("", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
            set_control_rect(&mut desc, ROW_DESC_RECT_PX);
            desc.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&desc);

            let mut minus_btn = make_action_button(
                "-",
                FONT_SUBHEAD_PX,
                &step_normal,
                &step_hover,
                &step_hover,
                &common.action_pressed,
                &common.disabled_btn,
                Color::WHITE,
                true,
            );
            minus_btn.set_name(&format!("SettingsMinusBtn{idx}"));
            minus_btn.set_focus_mode(FocusMode::NONE);
            set_control_rect(&mut minus_btn, ROW_MINUS_RECT_PX);
            panel.add_child(&minus_btn);

            let mut value_label = make_bold_label("100%", FONT_BODY_PX, rgb(ESPRESSO_INK_RGB));
            set_control_rect(&mut value_label, ROW_VALUE_RECT_PX);
            value_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
            value_label.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&value_label);

            let (meter_track, meter_fill) = make_value_bar_fill(
                Vector2::new(ROW_METER_RECT_PX[0], ROW_METER_RECT_PX[1]),
                Vector2::new(ROW_METER_W_PX, ROW_METER_RECT_PX[3] - ROW_METER_RECT_PX[1]),
                1.0,
                rgb(CYAN_RGB),
            );
            panel.add_child(&meter_track);

            let mut plus_btn = make_action_button(
                "+",
                FONT_SUBHEAD_PX,
                &step_normal,
                &step_hover,
                &step_hover,
                &common.action_pressed,
                &common.disabled_btn,
                Color::WHITE,
                true,
            );
            plus_btn.set_name(&format!("SettingsPlusBtn{idx}"));
            plus_btn.set_focus_mode(FocusMode::NONE);
            set_control_rect(&mut plus_btn, ROW_PLUS_RECT_PX);
            panel.add_child(&plus_btn);

            let mut wide_btn = make_action_button(
                "",
                FONT_BODY_PX,
                &toggle_off,
                &step_hover,
                &step_hover,
                &common.action_pressed,
                &common.disabled_btn,
                rgb(ESPRESSO_INK_RGB),
                false,
            );
            wide_btn.set_name(&format!("SettingsWideBtn{idx}"));
            wide_btn.set_focus_mode(FocusMode::NONE);
            set_control_rect(&mut wide_btn, ROW_WIDE_BTN_RECT_PX);
            panel.add_child(&wide_btn);

            let mut aux_btn = make_action_button(
                "Test Sound",
                FONT_BODY_PX,
                &step_normal,
                &step_hover,
                &step_hover,
                &common.action_pressed,
                &common.disabled_btn,
                Color::WHITE,
                true,
            );
            aux_btn.set_name(&format!("SettingsAuxBtn{idx}"));
            aux_btn.set_focus_mode(FocusMode::NONE);
            set_control_rect(&mut aux_btn, ROW_TEST_RIGHT_RECT_PX);
            attach_button_icon(&mut aux_btn, StickerIcon::SoundSpeaker, 18.0, 10.0);
            panel.add_child(&aux_btn);

            card.add_child(&panel);
            SettingsRowNodes {
                panel,
                title,
                desc,
                minus_btn,
                value_label,
                meter_track,
                meter_fill,
                plus_btn,
                wide_btn,
                aux_btn,
                prev_minus: false,
                prev_plus: false,
                prev_wide: false,
                prev_aux: false,
            }
        });

        let mut toast_panel = Panel::new_alloc();
        toast_panel.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut toast_panel, TOAST_RECT_PX);
        toast_panel.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                rgb(CARD_WELL_RGB),
                rgb(CARAMEL_BORDER_RGB),
                BORDER_HAIRLINE_PX,
                RADIUS_SLOT_PX,
                0.0,
            ),
        );
        let toast_h = TOAST_RECT_PX[3] - TOAST_RECT_PX[1];
        let toast_icon = make_sticker_icon_rect(
            StickerIcon::Sparkle,
            Vector2::new(10.0, (toast_h - 18.0) * 0.5),
            Vector2::new(18.0, 18.0),
        );
        toast_panel.add_child(&toast_icon);
        let mut toast_label = make_label(
            "Changes save automatically.",
            FONT_BODY_PX,
            rgb(TEAL_INK_RGB),
        );
        set_control_rect(
            &mut toast_label,
            [34.0, 0.0, TOAST_RECT_PX[2] - TOAST_RECT_PX[0] - 12.0, toast_h],
        );
        toast_label.set_vertical_alignment(VerticalAlignment::CENTER);
        toast_panel.add_child(&toast_label);
        card.add_child(&toast_panel);

        let mut reset_button = make_action_button(
            "Reset Defaults",
            FONT_BODY_PX,
            &danger_normal,
            &danger_hover,
            &danger_hover,
            &common.close_pressed,
            &common.disabled_btn,
            Color::WHITE,
            true,
        );
        reset_button.set_name("SettingsResetBtn");
        reset_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut reset_button, RESET_RECT_PX);
        attach_button_icon(&mut reset_button, StickerIcon::MenuRefresh, 18.0, 10.0);
        card.add_child(&reset_button);

        let mut legend_label = make_label("", FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut legend_label, LEGEND_RECT_PX);
        legend_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        legend_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&legend_label);

        root.add_child(&card);
        layer.add_child(&root);

        Self {
            root,
            back_button,
            tab_buttons,
            rows,
            toast_label,
            reset_button,
            legend_label,
            common,
            row_normal,
            row_focused,
            step_normal,
            step_hover,
            toggle_off,
            toggle_on,
            accent_btn,
            danger_normal,
            visible: false,
            active_tab: SettingsTab::Audio,
            focused_row: 0,
            settings_rev: 0,
            prev_back: false,
            prev_reset: false,
            prev_tabs: [false; TAB_COUNT],
            status_message: String::from("Changes save automatically."),
            status_dirty: true,
            last_dirty: None,
            scratch: String::with_capacity(64),
        }
    }

    /// Shows or hides the Settings overlay.
    pub fn set_visible(&mut self, visible: bool) {
        if !self.root.is_instance_valid() {
            self.visible = false;
            return;
        }
        self.visible = visible;
        self.root.set_visible(visible);
        self.prev_back = false;
        self.prev_reset = false;
        self.prev_tabs = [false; TAB_COUNT];
        for row in &mut self.rows {
            row.prev_minus = false;
            row.prev_plus = false;
            row.prev_wide = false;
            row.prev_aux = false;
        }
        if visible {
            self.last_dirty = None;
            self.status_dirty = true;
        }
    }

    /// Sets the bottom status toast message.
    pub fn set_status_message(&mut self, msg: &str) {
        self.status_message.clear();
        self.status_message.push_str(msg);
        self.status_dirty = true;
    }

    /// Handles discrete keyboard/gamepad navigation pulses.
    pub fn handle_nav(
        &mut self,
        nav: &UiNavState,
        settings: &mut GameSettings,
        input: &mut InputManager,
    ) -> Option<SettingsAction> {
        if !self.visible {
            return None;
        }
        if nav.cancel {
            return Some(SettingsAction::Back);
        }
        if nav.tab_prev {
            self.select_tab(self.active_tab.step(-1));
            return None;
        }
        if nav.tab_next {
            self.select_tab(self.active_tab.step(1));
            return None;
        }
        if nav.move_y != 0 {
            self.focused_row =
                step_linear_focus(self.focused_row, self.active_tab.row_count(), nav.move_y);
            return None;
        }
        if nav.move_x != 0 {
            let dir = if nav.move_x < 0 { -1 } else { 1 };
            return self.adjust_row(self.focused_row, dir, settings, input);
        }
        if nav.secondary && self.active_tab == SettingsTab::Audio {
            return Some(SettingsAction::TestAudio);
        }
        if nav.tertiary {
            self.settings_rev = self.settings_rev.wrapping_add(1);
            return Some(SettingsAction::ResetDefaults);
        }
        if nav.confirm {
            if self.active_tab == SettingsTab::Controls && self.focused_row == 4 {
                return Some(SettingsAction::OpenControlsRemapping);
            }
            return self.adjust_row(self.focused_row, 1, settings, input);
        }
        None
    }

    /// Polls clickable controls and refreshes labels only when dirty.
    pub fn poll_and_refresh(
        &mut self,
        input: &mut InputManager,
        settings: &mut GameSettings,
    ) -> Option<SettingsAction> {
        if !self.visible || !self.root.is_instance_valid() {
            return None;
        }
        let action = self.poll_buttons(input, settings);
        let key = DirtyKey {
            tab: self.active_tab,
            focused_row: self.focused_row,
            device: input.active_device(),
            family: input.resolved_family(),
            settings_rev: self.settings_rev,
            input_rev: input.display_revision(),
            status_dirty: self.status_dirty,
        };
        if self.last_dirty != Some(key) {
            self.refresh(input, settings);
            self.last_dirty = Some(DirtyKey {
                status_dirty: false,
                ..key
            });
        }
        action
    }

    fn select_tab(&mut self, tab: SettingsTab) {
        if self.active_tab != tab {
            self.active_tab = tab;
            self.focused_row = 0;
            self.last_dirty = None;
        }
    }

    fn poll_buttons(
        &mut self,
        input: &mut InputManager,
        settings: &mut GameSettings,
    ) -> Option<SettingsAction> {
        if poll_edge(self.back_button.is_pressed(), &mut self.prev_back) {
            return Some(SettingsAction::Back);
        }
        if poll_edge(self.reset_button.is_pressed(), &mut self.prev_reset) {
            self.settings_rev = self.settings_rev.wrapping_add(1);
            return Some(SettingsAction::ResetDefaults);
        }
        for tab in SettingsTab::ALL {
            let idx = tab.index();
            if poll_edge(self.tab_buttons[idx].is_pressed(), &mut self.prev_tabs[idx]) {
                self.select_tab(tab);
                return None;
            }
        }
        let visible_rows = self.active_tab.row_count();
        for row_idx in 0..visible_rows {
            let minus_hit = poll_edge(
                self.rows[row_idx].minus_btn.is_pressed(),
                &mut self.rows[row_idx].prev_minus,
            );
            let plus_hit = poll_edge(
                self.rows[row_idx].plus_btn.is_pressed(),
                &mut self.rows[row_idx].prev_plus,
            );
            let wide_hit = poll_edge(
                self.rows[row_idx].wide_btn.is_pressed(),
                &mut self.rows[row_idx].prev_wide,
            );
            let aux_hit = poll_edge(
                self.rows[row_idx].aux_btn.is_pressed(),
                &mut self.rows[row_idx].prev_aux,
            );
            if minus_hit {
                self.focused_row = row_idx;
                return self.adjust_row(row_idx, -1, settings, input);
            }
            if plus_hit {
                self.focused_row = row_idx;
                return self.adjust_row(row_idx, 1, settings, input);
            }
            if wide_hit {
                self.focused_row = row_idx;
                if self.active_tab == SettingsTab::Controls && row_idx == 4 {
                    return Some(SettingsAction::OpenControlsRemapping);
                }
                return self.adjust_row(row_idx, 1, settings, input);
            }
            if aux_hit && self.active_tab == SettingsTab::Audio && row_idx == 4 {
                self.focused_row = row_idx;
                return Some(SettingsAction::TestAudio);
            }
        }
        None
    }

    fn adjust_row(
        &mut self,
        row_idx: usize,
        dir: i8,
        settings: &mut GameSettings,
        input: &mut InputManager,
    ) -> Option<SettingsAction> {
        let sign = if dir < 0 { -1.0 } else { 1.0 };
        let mut changed = false;
        match (self.active_tab, row_idx) {
            (SettingsTab::Audio, 0) => {
                let next = step_clamped_f32(
                    settings.master_volume,
                    sign * VOLUME_STEP_LINEAR,
                    MIN_VOLUME_LINEAR,
                    MAX_VOLUME_LINEAR,
                );
                changed = (next - settings.master_volume).abs() > 1e-4;
                settings.master_volume = next;
            }
            (SettingsTab::Audio, 1) => {
                let next = step_clamped_f32(
                    settings.sfx_volume,
                    sign * VOLUME_STEP_LINEAR,
                    MIN_VOLUME_LINEAR,
                    MAX_VOLUME_LINEAR,
                );
                changed = (next - settings.sfx_volume).abs() > 1e-4;
                settings.sfx_volume = next;
            }
            (SettingsTab::Audio, 2) => {
                let next = step_clamped_f32(
                    settings.music_volume,
                    sign * VOLUME_STEP_LINEAR,
                    MIN_VOLUME_LINEAR,
                    MAX_VOLUME_LINEAR,
                );
                changed = (next - settings.music_volume).abs() > 1e-4;
                settings.music_volume = next;
            }
            (SettingsTab::Audio, 3) => {
                let next = step_clamped_f32(
                    settings.pa_volume,
                    sign * VOLUME_STEP_LINEAR,
                    MIN_VOLUME_LINEAR,
                    MAX_VOLUME_LINEAR,
                );
                changed = (next - settings.pa_volume).abs() > 1e-4;
                settings.pa_volume = next;
            }
            (SettingsTab::Audio, 4) => {
                settings.mute_all = !settings.mute_all;
                changed = true;
            }
            (SettingsTab::DisplayGameplay, 0) => {
                if input.platform_caps().is_mobile_os {
                    settings.graphics_quality = settings.graphics_quality.step(dir);
                } else {
                    settings.window_mode = settings.window_mode.step(dir);
                }
                changed = true;
            }
            (SettingsTab::DisplayGameplay, 1) => {
                if input.platform_caps().is_mobile_os {
                    let modes = [
                        TouchControlsMode::Auto,
                        TouchControlsMode::AlwaysOn,
                        TouchControlsMode::Off,
                    ];
                    let cur = modes
                        .iter()
                        .position(|&m| m == input.profile.settings.touch_controls_mode)
                        .unwrap_or(0) as isize;
                    let next_idx =
                        (cur + if dir < 0 { -1 } else { 1 }).rem_euclid(modes.len() as isize)
                            as usize;
                    input.set_touch_controls_mode(modes[next_idx]);
                } else {
                    settings.vsync_enabled = !settings.vsync_enabled;
                }
                changed = true;
            }
            (SettingsTab::DisplayGameplay, 2) => {
                let next = step_clamped_f32(
                    settings.ui_scale,
                    sign * UI_SCALE_STEP,
                    MIN_UI_SCALE,
                    MAX_UI_SCALE,
                );
                changed = (next - settings.ui_scale).abs() > 1e-4;
                settings.ui_scale = next;
            }
            (SettingsTab::DisplayGameplay, 3) => {
                let next = step_clamped_f32(
                    settings.base_fov_deg,
                    sign * BASE_FOV_STEP_DEG,
                    MIN_BASE_FOV_DEG,
                    MAX_BASE_FOV_DEG,
                );
                changed = (next - settings.base_fov_deg).abs() > 1e-4;
                settings.base_fov_deg = next;
            }
            (SettingsTab::DisplayGameplay, 4) => {
                settings.screen_shake_enabled = !settings.screen_shake_enabled;
                changed = true;
            }
            (SettingsTab::DisplayGameplay, 5) => {
                settings.skip_cinematics = !settings.skip_cinematics;
                changed = true;
            }
            (SettingsTab::Controls, 0) => {
                let cur = ControllerPreset::ALL
                    .iter()
                    .position(|&p| p == input.profile.active_preset)
                    .unwrap_or(0) as isize;
                let next_idx =
                    (cur + if dir < 0 { -1 } else { 1 }).rem_euclid(ControllerPreset::COUNT as isize)
                        as usize;
                input.profile.apply_preset(ControllerPreset::ALL[next_idx]);
                changed = true;
            }
            (SettingsTab::Controls, 1) => {
                let next = step_clamped_f32(
                    input.profile.settings.look_sensitivity,
                    sign * LOOK_SENS_STEP,
                    MIN_LOOK_SENSITIVITY,
                    MAX_LOOK_SENSITIVITY,
                );
                if (next - input.profile.settings.look_sensitivity).abs() > 1e-4 {
                    input.profile.settings.look_sensitivity = next;
                    input.profile.bump_revision();
                    changed = true;
                }
            }
            (SettingsTab::Controls, 2) => {
                input.profile.settings.invert_look_y = !input.profile.settings.invert_look_y;
                input.profile.bump_revision();
                changed = true;
            }
            (SettingsTab::Controls, 3) => {
                input.profile.settings.rumble_enabled = !input.profile.settings.rumble_enabled;
                input.profile.bump_revision();
                changed = true;
            }
            _ => {}
        }
        if changed {
            self.settings_rev = self.settings_rev.wrapping_add(1);
            Some(SettingsAction::Changed)
        } else {
            None
        }
    }

    fn refresh(&mut self, input: &InputManager, settings: &GameSettings) {
        for tab in SettingsTab::ALL {
            apply_tab_state(
                &mut self.tab_buttons[tab.index()],
                &self.common,
                tab == self.active_tab,
            );
        }

        let visible_rows = self.active_tab.row_count();
        for idx in 0..ROW_COUNT {
            let focused = idx == self.focused_row;
            let row = &mut self.rows[idx];
            let is_visible = idx < visible_rows;
            row.panel.set_visible(is_visible);
            if !is_visible {
                continue;
            }
            row.panel.add_theme_stylebox_override(
                "panel",
                if focused {
                    &self.row_focused
                } else {
                    &self.row_normal
                },
            );
            row.minus_btn.set_visible(false);
            row.value_label.set_visible(false);
            row.meter_track.set_visible(false);
            row.plus_btn.set_visible(false);
            row.wide_btn.set_visible(false);
            row.aux_btn.set_visible(false);
            clear_button_icon(&mut row.wide_btn);
            set_control_rect(&mut row.wide_btn, ROW_WIDE_BTN_RECT_PX);

            match (self.active_tab, idx) {
                (SettingsTab::Audio, 0) => {
                    self.scratch.clear();
                    let _ = write!(self.scratch, "{:.0}%", settings.master_volume * 100.0);
                    let ratio = norm_ratio(settings.master_volume, MIN_VOLUME_LINEAR, MAX_VOLUME_LINEAR);
                    let color = if settings.mute_all { rgb(DISABLED_FG_RGB) } else { rgb(GOLD_RGB) };
                    configure_stepper(row, "Master Volume", "Overall level across all buses.", &self.scratch, ratio, color);
                }
                (SettingsTab::Audio, 1) => {
                    self.scratch.clear();
                    let _ = write!(self.scratch, "{:.0}%", settings.sfx_volume * 100.0);
                    let ratio = norm_ratio(settings.sfx_volume, MIN_VOLUME_LINEAR, MAX_VOLUME_LINEAR);
                    let color = if settings.mute_all { rgb(DISABLED_FG_RGB) } else { rgb(CYAN_RGB) };
                    configure_stepper(row, "SFX Volume", "Impacts, jumps, dooks, and toy chimes.", &self.scratch, ratio, color);
                }
                (SettingsTab::Audio, 2) => {
                    self.scratch.clear();
                    let _ = write!(self.scratch, "{:.0}%", settings.music_volume * 100.0);
                    let ratio = norm_ratio(settings.music_volume, MIN_VOLUME_LINEAR, MAX_VOLUME_LINEAR);
                    let color = if settings.mute_all { rgb(DISABLED_FG_RGB) } else { rgb(EMERALD_RGB) };
                    configure_stepper(row, "Music Volume", "Dynamic 6-stem island soundtrack.", &self.scratch, ratio, color);
                }
                (SettingsTab::Audio, 3) => {
                    self.scratch.clear();
                    let _ = write!(self.scratch, "{:.0}%", settings.pa_volume * 100.0);
                    let ratio = norm_ratio(settings.pa_volume, MIN_VOLUME_LINEAR, MAX_VOLUME_LINEAR);
                    let color = if settings.mute_all { rgb(DISABLED_FG_RGB) } else { rgb(COMBO_ORANGE_RGB) };
                    configure_stepper(row, "PA Broadcast Volume", "TidyCorp loudspeaker announcements.", &self.scratch, ratio, color);
                }
                (SettingsTab::Audio, 4) => {
                    row.title.set_text("Mute All Audio");
                    row.desc.set_text("Silence every audio bus immediately.");
                    set_control_rect(&mut row.wide_btn, ROW_TOGGLE_LEFT_RECT_PX);
                    row.wide_btn.set_visible(true);
                    row.wide_btn.set_text(if settings.mute_all { "MUTED" } else { "ACTIVE" });
                    attach_button_icon(
                        &mut row.wide_btn,
                        if settings.mute_all {
                            StickerIcon::CancelCross
                        } else {
                            StickerIcon::SoundSpeaker
                        },
                        18.0,
                        10.0,
                    );
                    apply_button_styles(
                        &mut row.wide_btn,
                        if settings.mute_all { &self.danger_normal } else { &self.toggle_on },
                        &self.step_hover,
                        &self.step_hover,
                        &self.common.action_pressed,
                        &self.common.disabled_btn,
                        Color::WHITE,
                        Color::WHITE,
                        true,
                    );
                    row.aux_btn.set_visible(true);
                    row.aux_btn.set_text("Test Sound");
                }
                (SettingsTab::DisplayGameplay, 0) => {
                    if input.platform_caps().is_mobile_os {
                        row.title.set_text("Graphics Quality");
                        row.desc.set_text("Balance visual fidelity, battery, and frame rate.");
                        row.wide_btn.set_visible(true);
                        row.wide_btn
                            .set_text(settings.graphics_quality.display_name());
                    } else {
                        row.title.set_text("Window Mode");
                        row.desc
                            .set_text("Switch between Windowed, Borderless, and Fullscreen.");
                        row.wide_btn.set_visible(true);
                        row.wide_btn.set_text(settings.window_mode.display_name());
                    }
                    attach_button_icon(&mut row.wide_btn, StickerIcon::DisplayMonitor, 18.0, 12.0);
                    apply_button_styles(
                        &mut row.wide_btn,
                        &self.accent_btn,
                        &self.step_hover,
                        &self.step_hover,
                        &self.common.action_pressed,
                        &self.common.disabled_btn,
                        rgb(ESPRESSO_INK_RGB),
                        rgb(ESPRESSO_INK_RGB),
                        false,
                    );
                }
                (SettingsTab::DisplayGameplay, 1) => {
                    if input.platform_caps().is_mobile_os {
                        row.title.set_text("Touch Controls");
                        row.desc
                            .set_text("Auto hides touch controls when a controller connects.");
                        row.wide_btn.set_visible(true);
                        row.wide_btn
                            .set_text(input.profile.settings.touch_controls_mode.display_name());
                        apply_button_styles(
                            &mut row.wide_btn,
                            &self.accent_btn,
                            &self.step_hover,
                            &self.step_hover,
                            &self.common.action_pressed,
                            &self.common.disabled_btn,
                            rgb(ESPRESSO_INK_RGB),
                            rgb(ESPRESSO_INK_RGB),
                            false,
                        );
                    } else {
                        configure_toggle(
                            row,
                            "VSync",
                            "Synchronize frame pacing to prevent screen tearing.",
                            settings.vsync_enabled,
                            &self.toggle_on,
                            &self.toggle_off,
                            &self.step_hover,
                            &self.common,
                        );
                    }
                }
                (SettingsTab::DisplayGameplay, 2) => {
                    self.scratch.clear();
                    let _ = write!(self.scratch, "{:.0}%", settings.ui_scale * 100.0);
                    let ratio = norm_ratio(settings.ui_scale, MIN_UI_SCALE, MAX_UI_SCALE);
                    configure_stepper(
                        row,
                        "UI Scale",
                        "Scale HUD, menus, and touch controls (75%–120%).",
                        &self.scratch,
                        ratio,
                        rgb(VIOLET_RGB),
                    );
                }
                (SettingsTab::DisplayGameplay, 3) => {
                    self.scratch.clear();
                    let _ = write!(self.scratch, "{:.0}°", settings.base_fov_deg);
                    let ratio = norm_ratio(settings.base_fov_deg, MIN_BASE_FOV_DEG, MAX_BASE_FOV_DEG);
                    configure_stepper(
                        row,
                        "Camera Base FOV",
                        "Adjust third-person vertical field of view (58°–80°).",
                        &self.scratch,
                        ratio,
                        rgb(CYAN_RGB),
                    );
                }
                (SettingsTab::DisplayGameplay, 4) => {
                    configure_toggle(
                        row,
                        "Screen Shake",
                        "Enable or disable impact and explosion camera shake.",
                        settings.screen_shake_enabled,
                        &self.toggle_on,
                        &self.toggle_off,
                        &self.step_hover,
                        &self.common,
                    );
                }
                (SettingsTab::DisplayGameplay, 5) => {
                    configure_toggle(
                        row,
                        "Skip Story Cinematics",
                        "Keep camera beats brief and gameplay-first.",
                        settings.skip_cinematics,
                        &self.toggle_on,
                        &self.toggle_off,
                        &self.step_hover,
                        &self.common,
                    );
                }
                (SettingsTab::Controls, 0) => {
                    row.title.set_text("Controller Preset");
                    row.desc.set_text(input.profile.active_preset.description());
                    row.wide_btn.set_visible(true);
                    row.wide_btn.set_text(input.profile.active_preset.display_name());
                    attach_button_icon(&mut row.wide_btn, StickerIcon::Gamepad, 18.0, 12.0);
                    apply_button_styles(
                        &mut row.wide_btn,
                        &self.accent_btn,
                        &self.step_hover,
                        &self.step_hover,
                        &self.common.action_pressed,
                        &self.common.disabled_btn,
                        rgb(ESPRESSO_INK_RGB),
                        rgb(ESPRESSO_INK_RGB),
                        false,
                    );
                }
                (SettingsTab::Controls, 1) => {
                    self.scratch.clear();
                    let _ = write!(self.scratch, "{:.1}x", input.profile.settings.look_sensitivity);
                    let ratio = norm_ratio(
                        input.profile.settings.look_sensitivity,
                        MIN_LOOK_SENSITIVITY,
                        MAX_LOOK_SENSITIVITY,
                    );
                    configure_stepper(
                        row,
                        "Look Sensitivity",
                        "Shared mouse and right-stick camera sensitivity.",
                        &self.scratch,
                        ratio,
                        rgb(VIOLET_RGB),
                    );
                }
                (SettingsTab::Controls, 2) => {
                    configure_toggle(
                        row,
                        "Invert Look Y",
                        "Flip vertical pitch for mouse and right-stick camera.",
                        input.profile.settings.invert_look_y,
                        &self.toggle_on,
                        &self.toggle_off,
                        &self.step_hover,
                        &self.common,
                    );
                }
                (SettingsTab::Controls, 3) => {
                    configure_toggle(
                        row,
                        "Controller Vibration",
                        "Toggle haptic rumble on jumps, bonks, and explosions.",
                        input.profile.settings.rumble_enabled,
                        &self.toggle_on,
                        &self.toggle_off,
                        &self.step_hover,
                        &self.common,
                    );
                }
                (SettingsTab::Controls, 4) => {
                    row.title.set_text("Keybinds & Controller Remapping");
                    row.desc.set_text("Rebind any keyboard, mouse, or gamepad action.");
                    row.wide_btn.set_visible(true);
                    row.wide_btn.set_text("OPEN KEYBINDS & REMAPPING");
                    attach_button_icon(&mut row.wide_btn, StickerIcon::KeyboardMouse, 20.0, 12.0);
                    apply_button_styles(
                        &mut row.wide_btn,
                        &self.step_normal,
                        &self.step_hover,
                        &self.step_hover,
                        &self.common.action_pressed,
                        &self.common.disabled_btn,
                        Color::WHITE,
                        Color::WHITE,
                        true,
                    );
                }
                _ => {}
            }
        }

        if self.status_dirty {
            self.toast_label.set_text(&self.status_message);
            self.status_dirty = false;
        }

        let device = input.active_device();
        let fam = input.resolved_family();
        self.scratch.clear();
        match device {
            InputDeviceKind::Gamepad => {
                let _ = write!(self.scratch, "[{}] Back", fam.ui_cancel_label());
            }
            InputDeviceKind::KeyboardMouse => self.scratch.push_str("[Esc] Back"),
            InputDeviceKind::Touch => self.scratch.push_str("Back"),
        }
        self.back_button.set_text(&self.scratch);

        self.scratch.clear();
        match (device, self.active_tab) {
            (InputDeviceKind::Gamepad, SettingsTab::Audio) => {
                let _ = write!(
                    self.scratch,
                    "[{}/{}] Tabs • [D-Pad/Stick] Adjust • [{}] Toggle • [{}] Test Sound • [{}] Defaults • [{}] Back",
                    fam.ui_tab_prev_label(),
                    fam.ui_tab_next_label(),
                    fam.ui_confirm_label(),
                    fam.ui_secondary_label(),
                    fam.ui_tertiary_label(),
                    fam.ui_cancel_label()
                );
            }
            (InputDeviceKind::Gamepad, _) => {
                let _ = write!(
                    self.scratch,
                    "[{}/{}] Tabs • [D-Pad/Stick] Adjust • [{}] Toggle • [{}] Defaults • [{}] Back",
                    fam.ui_tab_prev_label(),
                    fam.ui_tab_next_label(),
                    fam.ui_confirm_label(),
                    fam.ui_tertiary_label(),
                    fam.ui_cancel_label()
                );
            }
            (InputDeviceKind::KeyboardMouse, SettingsTab::Audio) => {
                self.scratch.push_str(
                    "[Q/E] Tabs • [↑/↓] Row • [←/→] Adjust • [Enter] Toggle • [X] Test Sound • [R] Defaults • [Esc] Back",
                );
            }
            (InputDeviceKind::KeyboardMouse, _) => {
                self.scratch.push_str(
                    "[Q/E] Tabs • [↑/↓] Row • [←/→] Adjust • [Enter] Toggle • [R] Defaults • [Esc] Back",
                );
            }
            (InputDeviceKind::Touch, _) => {
                self.scratch
                    .push_str("Tap tabs & buttons to adjust • Changes save automatically");
            }
        }
        self.legend_label.set_text(&self.scratch);
    }
}

#[inline]
fn norm_ratio(value: f32, min: f32, max: f32) -> f32 {
    let span = max - min;
    if !value.is_finite() || !span.is_finite() || span <= 0.0 {
        return 0.0;
    }
    ((value - min) / span).clamp(0.0, 1.0)
}

fn configure_stepper(
    row: &mut SettingsRowNodes,
    title: &str,
    desc: &str,
    value: &str,
    ratio: f32,
    fill_color: Color,
) {
    row.title.set_text(title);
    row.desc.set_text(desc);
    row.minus_btn.set_visible(true);
    row.value_label.set_visible(true);
    row.value_label.set_text(value);
    row.meter_track.set_visible(true);
    set_value_bar_fill(&mut row.meter_fill, ROW_METER_W_PX, ratio, fill_color);
    row.plus_btn.set_visible(true);
}

#[allow(clippy::too_many_arguments)]
fn configure_toggle(
    row: &mut SettingsRowNodes,
    title: &str,
    desc: &str,
    enabled: bool,
    on_sb: &Gd<StyleBox>,
    off_sb: &Gd<StyleBox>,
    hover_sb: &Gd<StyleBox>,
    common: &CommonButtonStyles,
) {
    row.title.set_text(title);
    row.desc.set_text(desc);
    row.wide_btn.set_visible(true);
    row.wide_btn.set_text(if enabled { "ON" } else { "OFF" });
    attach_button_icon(
        &mut row.wide_btn,
        if enabled {
            StickerIcon::CheckBadge
        } else {
            StickerIcon::CancelCross
        },
        18.0,
        12.0,
    );
    apply_button_styles(
        &mut row.wide_btn,
        if enabled { on_sb } else { off_sb },
        hover_sb,
        hover_sb,
        &common.action_pressed,
        &common.disabled_btn,
        if enabled {
            Color::WHITE
        } else {
            rgb(ESPRESSO_INK_RGB)
        },
        if enabled {
            Color::WHITE
        } else {
            rgb(ESPRESSO_INK_RGB)
        },
        enabled,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    #[test]
    fn settings_layout_fits_viewport_with_zero_overlap() {
        assert!(CARD_X_PX >= 0.0 && CARD_X_PX + CARD_W_PX <= BASE_VIEWPORT_W_PX);
        assert!(CARD_Y_PX >= 0.0 && CARD_Y_PX + CARD_H_PX <= BASE_VIEWPORT_H_PX);
        let chrome = [
            ("title", HEADER_TITLE_RECT_PX),
            ("back", HEADER_BACK_RECT_PX),
            ("tab0", tab_rect_px(0)),
            ("tab1", tab_rect_px(1)),
            ("tab2", tab_rect_px(2)),
            ("well", WELL_RECT_PX),
            ("toast", TOAST_RECT_PX),
            ("reset", RESET_RECT_PX),
            ("legend", LEGEND_RECT_PX),
        ];
        for (i, &(na, a)) in chrome.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= CARD_W_PX && a[3] <= CARD_H_PX);
            for &(nb, b) in chrome.iter().skip(i + 1) {
                assert!(!rects_overlap(a, b), "{na} overlaps {nb}: {a:?} vs {b:?}");
            }
        }
        let stepper = [
            ("title", ROW_TITLE_RECT_PX),
            ("desc", ROW_DESC_RECT_PX),
            ("minus", ROW_MINUS_RECT_PX),
            ("value", ROW_VALUE_RECT_PX),
            ("meter", ROW_METER_RECT_PX),
            ("plus", ROW_PLUS_RECT_PX),
        ];
        for (i, &(na, a)) in stepper.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= ROW_W_PX && a[3] <= ROW_H_PX);
            for &(nb, b) in stepper.iter().skip(i + 1) {
                assert!(!rects_overlap(a, b), "{na} overlaps {nb}: {a:?} vs {b:?}");
            }
        }
        assert!(!rects_overlap(ROW_TOGGLE_LEFT_RECT_PX, ROW_TEST_RIGHT_RECT_PX));
        for idx in 0..ROW_COUNT {
            let rr = row_rect_px(idx);
            assert!(
                rr[0] >= WELL_RECT_PX[0]
                    && rr[1] >= WELL_RECT_PX[1]
                    && rr[2] <= WELL_RECT_PX[2]
                    && rr[3] <= WELL_RECT_PX[3]
            );
        }
    }
}
