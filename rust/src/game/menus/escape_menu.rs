//! Centered toy-box in-game Escape Menu overlay (`CONTINUE`, `MULTIPLAYER`, `SAVE`, `LOAD`,
//! `SETTINGS`, `MAIN MENU`, `QUIT`) pausing Jolt physics and simulation timers while open.

use crate::game::input::{ControllerFamily, InputDeviceKind, InputManager, UiNavState};
use crate::game::menus::state::{EscapeMenuItem, PauseStatusInfo, poll_edge, step_linear_focus};
use crate::game::ui_art::{PuffyShape, StickerIcon, make_puffy_stylebox, make_sticker_icon_rect};
use crate::game::ui_theme::{
    BORDER_HAIRLINE_PX, CARD_WELL_RGB, CARAMEL_BORDER_RGB, COCOA_MUTED_RGB, CommonButtonStyles,
    ESPRESSO_INK_RGB, FONT_BODY_PX, FONT_SMALL_PX, FONT_TITLE_LG_PX, FONT_TITLE_SM_PX,
    MODAL_DIM_ALPHA, MODAL_DIM_RGB, PALETTE_BERRY, PALETTE_COMBO, PALETTE_CREAM,
    PALETTE_CREAM_HOVER, PALETTE_GOLD, PALETTE_LIME, PALETTE_ORANGE, PALETTE_PURPLE, PALETTE_TEAL,
    RADIUS_SLOT_PX, TEAL_INK_RGB, UiAnchor, add_modal_header_ribbon, apply_button_styles,
    attach_button_icon, make_bold_label, make_box_style, make_label, make_modal_board_style, rgb,
    rgba, set_anchored_rect, set_control_rect, sync_button_icon_margins,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use godot::builtin::{Color, Vector2};
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use godot::classes::{Button, CanvasLayer, ColorRect, Control, Label, Panel, StyleBox};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::obj::NewAlloc as _;
use godot::prelude::Gd;
use std::fmt::Write as _;

const CARD_X_PX: f32 = 412.0;
const CARD_Y_PX: f32 = 52.0;
const CARD_W_PX: f32 = 456.0;
const CARD_H_PX: f32 = 616.0;
const PAD_X_PX: f32 = 28.0;
const INNER_W_PX: f32 = CARD_W_PX - PAD_X_PX * 2.0; // 400 px

const TITLE_RECT_PX: [f32; 4] = [PAD_X_PX + 28.0, 14.0, CARD_W_PX - PAD_X_PX - 28.0, 48.0];
const SUBTITLE_RECT_PX: [f32; 4] = [PAD_X_PX, 50.0, CARD_W_PX - PAD_X_PX, 72.0];
const PROGRESS_RECT_PX: [f32; 4] = [PAD_X_PX, 82.0, CARD_W_PX - PAD_X_PX, 114.0];

const BTN_Y0_PX: f32 = 128.0;
const BTN_H_PX: f32 = 48.0;
const BTN_GAP_PX: f32 = 9.0;
const BTN_ICON_PX: f32 = 24.0;
const BTN_ICON_PAD_X_PX: f32 = 14.0;

const TOAST_RECT_PX: [f32; 4] = [PAD_X_PX, 532.0, CARD_W_PX - PAD_X_PX, 566.0];
const LEGEND_RECT_PX: [f32; 4] = [PAD_X_PX, 576.0, CARD_W_PX - PAD_X_PX, 600.0];

const fn escape_menu_icon(item: EscapeMenuItem) -> StickerIcon {
    match item {
        EscapeMenuItem::Continue => StickerIcon::MenuPlay,
        EscapeMenuItem::Multiplayer => StickerIcon::MenuMultiplayer,
        EscapeMenuItem::Save => StickerIcon::MenuSave,
        EscapeMenuItem::Load => StickerIcon::MenuLoad,
        EscapeMenuItem::Settings => StickerIcon::MenuSettingsGear,
        EscapeMenuItem::MainMenu => StickerIcon::MenuBackArrow,
        EscapeMenuItem::Quit => StickerIcon::MenuQuitDoor,
    }
}

#[inline]
const fn escape_btn_rect_px(idx: usize) -> [f32; 4] {
    let y0 = BTN_Y0_PX + idx as f32 * (BTN_H_PX + BTN_GAP_PX);
    [PAD_X_PX, y0, CARD_W_PX - PAD_X_PX, y0 + BTN_H_PX]
}

struct EscapeBtnStyle {
    normal: Gd<StyleBox>,
    hover: Gd<StyleBox>,
    text_color: Color,
    warm_outline: bool,
}

fn build_escape_styles() -> [EscapeBtnStyle; EscapeMenuItem::COUNT] {
    [
        EscapeBtnStyle {
            normal: make_puffy_stylebox(PALETTE_LIME, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            text_color: Color::WHITE,
            warm_outline: true,
        },
        EscapeBtnStyle {
            normal: make_puffy_stylebox(PALETTE_PURPLE, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            text_color: Color::WHITE,
            warm_outline: true,
        },
        EscapeBtnStyle {
            normal: make_puffy_stylebox(PALETTE_TEAL, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            text_color: Color::WHITE,
            warm_outline: true,
        },
        EscapeBtnStyle {
            normal: make_puffy_stylebox(PALETTE_ORANGE, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            text_color: Color::WHITE,
            warm_outline: true,
        },
        EscapeBtnStyle {
            normal: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::CompactPill, 4.0),
            text_color: rgb(ESPRESSO_INK_RGB),
            warm_outline: false,
        },
        EscapeBtnStyle {
            normal: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::CompactPill, 4.0),
            text_color: rgb(ESPRESSO_INK_RGB),
            warm_outline: false,
        },
        EscapeBtnStyle {
            normal: make_puffy_stylebox(PALETTE_BERRY, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::CompactPill, 4.0),
            text_color: Color::WHITE,
            warm_outline: true,
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DirtyKey {
    focused: usize,
    device: InputDeviceKind,
    family: ControllerFamily,
    chaos_score: u64,
    shinies: u8,
    trophies: usize,
    landmark_ptr: usize,
    story_phase_ptr: usize,
    is_multiplayer: bool,
    status_dirty: bool,
}

/// Interactive in-game Escape / Pause Menu overlay.
pub struct EscapeMenuOverlay {
    root: Gd<Control>,
    title_label: Gd<Label>,
    subtitle_label: Gd<Label>,
    progress_label: Gd<Label>,
    buttons: [Gd<Button>; EscapeMenuItem::COUNT],
    toast_label: Gd<Label>,
    legend_label: Gd<Label>,
    styles: [EscapeBtnStyle; EscapeMenuItem::COUNT],
    common: CommonButtonStyles,
    focus_gold: Gd<StyleBox>,
    visible: bool,
    focused: usize,
    prev_pressed: [bool; EscapeMenuItem::COUNT],
    status_message: String,
    status_dirty: bool,
    has_custom_status: bool,
    last_dirty: Option<DirtyKey>,
    scratch: String,
}

impl EscapeMenuOverlay {
    /// Builds the Escape Menu node hierarchy once and attaches it under `layer`.
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let common = CommonButtonStyles::new(4.0);
        let styles = build_escape_styles();
        let focus_gold = make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0);

        let mut root = Control::new_alloc();
        root.set_name("EscapeMenuRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::STOP);
        root.set_visible(false);

        let mut scrim = ColorRect::new_alloc();
        scrim.set_anchors_preset(LayoutPreset::FULL_RECT);
        scrim.set_color(rgba(MODAL_DIM_RGB, MODAL_DIM_ALPHA));
        scrim.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&scrim);

        let mut card = Panel::new_alloc();
        card.set_name("EscapeMenuCard");
        set_anchored_rect(
            &mut card,
            [CARD_X_PX, CARD_Y_PX, CARD_X_PX + CARD_W_PX, CARD_Y_PX + CARD_H_PX],
            UiAnchor::Center,
        );
        card.add_theme_stylebox_override("panel", &make_modal_board_style());

        add_modal_header_ribbon(&mut card, CARD_W_PX, 72.0);

        let icon = make_sticker_icon_rect(
            StickerIcon::MenuPause,
            Vector2::new(PAD_X_PX, 19.0),
            Vector2::new(28.0, 28.0),
        );
        card.add_child(&icon);

        let mut title_label = make_bold_label("PAUSED", FONT_TITLE_LG_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(&mut title_label, TITLE_RECT_PX);
        title_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        title_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&title_label);

        let mut subtitle_label =
            make_bold_label("Apple Orchard • 0 Chaos", FONT_BODY_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut subtitle_label, SUBTITLE_RECT_PX);
        subtitle_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        subtitle_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&subtitle_label);

        let mut progress_panel = Panel::new_alloc();
        progress_panel.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut progress_panel, PROGRESS_RECT_PX);
        progress_panel.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                rgb(CARD_WELL_RGB),
                rgb(CARAMEL_BORDER_RGB),
                BORDER_HAIRLINE_PX,
                RADIUS_SLOT_PX,
                0.0,
            ),
        );
        let progress_h = PROGRESS_RECT_PX[3] - PROGRESS_RECT_PX[1];
        let trophy_icon = make_sticker_icon_rect(
            StickerIcon::Trophy,
            Vector2::new(8.0, (progress_h - 20.0) * 0.5),
            Vector2::new(20.0, 20.0),
        );
        progress_panel.add_child(&trophy_icon);
        let sparkle_icon = make_sticker_icon_rect(
            StickerIcon::Sparkle,
            Vector2::new(INNER_W_PX - 28.0, (progress_h - 20.0) * 0.5),
            Vector2::new(20.0, 20.0),
        );
        progress_panel.add_child(&sparkle_icon);
        let mut progress_label = make_bold_label(
            "Prologue • Shinies 0/4 • Trophies 0/30",
            FONT_SMALL_PX,
            rgb(TEAL_INK_RGB),
        );
        set_control_rect(
            &mut progress_label,
            [32.0, 0.0, INNER_W_PX - 32.0, progress_h],
        );
        progress_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        progress_label.set_vertical_alignment(VerticalAlignment::CENTER);
        progress_panel.add_child(&progress_label);
        card.add_child(&progress_panel);

        let buttons: [Gd<Button>; EscapeMenuItem::COUNT] = std::array::from_fn(|idx| {
            let item = EscapeMenuItem::ALL[idx];
            let style = &styles[idx];
            let mut btn = Button::new_alloc();
            btn.set_name(match item {
                EscapeMenuItem::Continue => "EscapeContinueBtn",
                EscapeMenuItem::Multiplayer => "EscapeMultiplayerBtn",
                EscapeMenuItem::Save => "EscapeSaveBtn",
                EscapeMenuItem::Load => "EscapeLoadBtn",
                EscapeMenuItem::Settings => "EscapeSettingsBtn",
                EscapeMenuItem::MainMenu => "EscapeMainMenuBtn",
                EscapeMenuItem::Quit => "EscapeQuitBtn",
            });
            btn.set_text(item.label());
            btn.set_focus_mode(FocusMode::NONE);
            btn.add_theme_font_size_override("font_size", FONT_TITLE_SM_PX);
            apply_button_styles(
                &mut btn,
                &style.normal,
                &style.hover,
                &focus_gold,
                &common.action_pressed,
                &common.disabled_btn,
                style.text_color,
                if style.warm_outline {
                    Color::WHITE
                } else {
                    rgb(ESPRESSO_INK_RGB)
                },
                style.warm_outline,
            );
            set_control_rect(&mut btn, escape_btn_rect_px(idx));
            attach_button_icon(&mut btn, escape_menu_icon(item), BTN_ICON_PX, BTN_ICON_PAD_X_PX);
            card.add_child(&btn);
            btn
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
            Vector2::new(10.0, (toast_h - 20.0) * 0.5),
            Vector2::new(20.0, 20.0),
        );
        toast_panel.add_child(&toast_icon);
        let mut toast_label = make_label(
            "Game paused • Physics frozen.",
            FONT_BODY_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(
            &mut toast_label,
            [34.0, 0.0, INNER_W_PX - 10.0, toast_h],
        );
        toast_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        toast_label.set_vertical_alignment(VerticalAlignment::CENTER);
        toast_panel.add_child(&toast_label);
        card.add_child(&toast_panel);

        let mut legend_label = make_label(
            "[↑/↓] Select • [Enter] Confirm • [Esc] Continue",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut legend_label, LEGEND_RECT_PX);
        legend_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        legend_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&legend_label);

        root.add_child(&card);
        layer.add_child(&root);

        Self {
            root,
            title_label,
            subtitle_label,
            progress_label,
            buttons,
            toast_label,
            legend_label,
            styles,
            common,
            focus_gold,
            visible: false,
            focused: 0,
            prev_pressed: [false; EscapeMenuItem::COUNT],
            status_message: String::from("Game paused • Physics frozen."),
            status_dirty: true,
            has_custom_status: false,
            last_dirty: None,
            scratch: String::with_capacity(96),
        }
    }

    /// Shows or hides the Escape Menu overlay.
    pub fn set_visible(&mut self, visible: bool) {
        if !self.root.is_instance_valid() {
            self.visible = false;
            return;
        }
        self.visible = visible;
        self.root.set_visible(visible);
        self.prev_pressed = [false; EscapeMenuItem::COUNT];
        if visible {
            self.focused = 0;
            self.last_dirty = None;
            self.has_custom_status = false;
            self.status_dirty = true;
        }
    }

    /// Updates the status toast shown at the bottom of the Escape Menu card.
    pub fn set_status_message(&mut self, msg: &str) {
        self.status_message.clear();
        self.status_message.push_str(msg);
        self.has_custom_status = true;
        self.status_dirty = true;
    }

    /// Handles discrete keyboard/gamepad navigation pulses.
    pub fn handle_nav(&mut self, nav: &UiNavState) -> Option<EscapeMenuItem> {
        if !self.visible {
            return None;
        }
        if nav.cancel {
            return Some(EscapeMenuItem::Continue);
        }
        if nav.move_y != 0 {
            self.focused = step_linear_focus(self.focused, EscapeMenuItem::COUNT, nav.move_y);
        }
        if nav.confirm {
            return Some(EscapeMenuItem::ALL[self.focused]);
        }
        None
    }

    /// Polls clickable buttons and refreshes labels only when dirty.
    pub fn poll_and_refresh(
        &mut self,
        input: &InputManager,
        info: &PauseStatusInfo,
    ) -> Option<EscapeMenuItem> {
        if !self.visible || !self.root.is_instance_valid() {
            return None;
        }
        let mut clicked = None;
        for item in EscapeMenuItem::ALL {
            let idx = item.index();
            if poll_edge(self.buttons[idx].is_pressed(), &mut self.prev_pressed[idx]) {
                self.focused = idx;
                clicked = Some(item);
                break;
            }
        }
        let key = DirtyKey {
            focused: self.focused,
            device: input.active_device(),
            family: input.resolved_family(),
            chaos_score: info.chaos_score,
            shinies: info.shinies_deposited,
            trophies: info.trophies_found,
            landmark_ptr: info.landmark_name.as_ptr() as usize,
            story_phase_ptr: info.story_phase_label.as_ptr() as usize,
            is_multiplayer: info.is_multiplayer,
            status_dirty: self.status_dirty,
        };
        if self.last_dirty != Some(key) {
            self.refresh(input, info);
            self.last_dirty = Some(DirtyKey {
                status_dirty: false,
                ..key
            });
        }
        clicked
    }

    fn refresh(&mut self, input: &InputManager, info: &PauseStatusInfo) {
        for item in EscapeMenuItem::ALL {
            let idx = item.index();
            let style = &self.styles[idx];
            let normal_sb = if idx == self.focused {
                if style.warm_outline {
                    &self.focus_gold
                } else {
                    &self.common.tab_active
                }
            } else {
                &style.normal
            };
            self.buttons[idx].add_theme_stylebox_override("normal", normal_sb);
            sync_button_icon_margins(&mut self.buttons[idx]);
        }

        self.title_label
            .set_text(if info.is_multiplayer { "MENU" } else { "PAUSED" });

        self.scratch.clear();
        let _ = write!(self.scratch, "{} • {} Chaos", info.landmark_name, info.chaos_score);
        self.subtitle_label.set_text(&self.scratch);

        self.scratch.clear();
        let _ = write!(
            self.scratch,
            "{} • Shinies {}/4 • Trophies {}/30",
            info.story_phase_label, info.shinies_deposited, info.trophies_found
        );
        self.progress_label.set_text(&self.scratch);

        if self.status_dirty {
            if self.has_custom_status {
                self.toast_label.set_text(&self.status_message);
            } else {
                self.toast_label.set_text(if info.is_multiplayer {
                    "Multiplayer live — world continues."
                } else {
                    "Game paused • Physics frozen."
                });
            }
            self.status_dirty = false;
        } else if !self.has_custom_status {
            self.toast_label.set_text(if info.is_multiplayer {
                "Multiplayer live — world continues."
            } else {
                "Game paused • Physics frozen."
            });
        }

        self.scratch.clear();
        match input.active_device() {
            InputDeviceKind::Gamepad => {
                let fam = input.resolved_family();
                let _ = write!(
                    self.scratch,
                    "[D-Pad/Stick] Select • [{}] Confirm • [{}] Continue",
                    fam.ui_confirm_label(),
                    fam.ui_cancel_label()
                );
            }
            InputDeviceKind::KeyboardMouse => {
                self.scratch
                    .push_str("[↑/↓] Select • [Enter] Confirm • [Esc] Continue");
            }
            InputDeviceKind::Touch => {
                self.scratch
                    .push_str("Tap an option • Tap CONTINUE to resume");
            }
        }
        self.legend_label.set_text(&self.scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    #[test]
    fn escape_menu_layout_fits_viewport_with_zero_overlap() {
        assert!(CARD_X_PX >= 0.0 && CARD_X_PX + CARD_W_PX <= BASE_VIEWPORT_W_PX);
        assert!(CARD_Y_PX >= 0.0 && CARD_Y_PX + CARD_H_PX <= BASE_VIEWPORT_H_PX);
        let rects = [
            ("title", TITLE_RECT_PX),
            ("subtitle", SUBTITLE_RECT_PX),
            ("progress", PROGRESS_RECT_PX),
            ("btn_0", escape_btn_rect_px(0)),
            ("btn_1", escape_btn_rect_px(1)),
            ("btn_2", escape_btn_rect_px(2)),
            ("btn_3", escape_btn_rect_px(3)),
            ("btn_4", escape_btn_rect_px(4)),
            ("btn_5", escape_btn_rect_px(5)),
            ("btn_6", escape_btn_rect_px(6)),
            ("toast", TOAST_RECT_PX),
            ("legend", LEGEND_RECT_PX),
        ];
        for (i, &(na, a)) in rects.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= CARD_W_PX && a[3] <= CARD_H_PX);
            assert!(a[2] > a[0] && a[3] > a[1]);
            for &(nb, b) in rects.iter().skip(i + 1) {
                assert!(!rects_overlap(a, b), "{na} overlaps {nb}: {a:?} vs {b:?}");
            }
        }
    }
}
