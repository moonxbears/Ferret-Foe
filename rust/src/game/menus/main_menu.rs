//! Left-anchored toy-box Main Menu overlay (`NEW GAME`, `LOAD`, `MULTIPLAYER`, `SETTINGS`, `QUIT`)
//! floating over the live orbiting 3D Apple Orchard island backdrop.

use crate::game::input::{ControllerFamily, InputDeviceKind, InputManager, UiNavState};
use crate::game::menus::state::{MainMenuItem, poll_edge, step_linear_focus};
use crate::game::save::{SAVE_SLOT_COUNT, SaveSlotSummary, format_play_time};
use crate::game::ui_art::{PuffyShape, StickerIcon, make_puffy_stylebox, make_sticker_icon_rect};
use crate::game::ui_theme::{
    BORDER_HAIRLINE_PX, CARD_WELL_RGB, CARAMEL_BORDER_RGB, COCOA_MUTED_RGB, CommonButtonStyles,
    ESPRESSO_INK_RGB, FONT_BODY_PX, FONT_HERO_PX, FONT_SMALL_PX, FONT_SUBHEAD_PX, FONT_TITLE_SM_PX,
    GOLD_RGB, MODAL_DIM_RGB, PALETTE_BERRY, PALETTE_COMBO, PALETTE_CREAM, PALETTE_CREAM_HOVER,
    PALETTE_GOLD, PALETTE_LIME, PALETTE_PURPLE, PALETTE_TEAL, RADIUS_BTN_PX, RADIUS_SLOT_PX,
    TEAL_INK_RGB, UiAnchor, WARM_OUTLINE_RGB, add_modal_header_ribbon, apply_button_styles,
    attach_button_icon, make_bold_label, make_box_style, make_label, make_modal_board_style,
    make_outline_focus_style, rgb, rgba, set_anchored_rect, set_control_rect,
    sync_button_icon_margins,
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

const SCRIM_ALPHA: f32 = 0.22;

const CARD_X_PX: f32 = 72.0;
const CARD_Y_PX: f32 = 76.0;
const CARD_W_PX: f32 = 424.0;
const CARD_H_PX: f32 = 568.0;
const PAD_X_PX: f32 = 28.0;
const INNER_W_PX: f32 = CARD_W_PX - PAD_X_PX * 2.0; // 368 px

const TITLE_RECT_PX: [f32; 4] = [PAD_X_PX, 22.0, CARD_W_PX - PAD_X_PX, 68.0];
const SUBTITLE_RECT_PX: [f32; 4] = [PAD_X_PX, 70.0, CARD_W_PX - PAD_X_PX, 94.0];
const SUMMARY_RECT_PX: [f32; 4] = [PAD_X_PX, 114.0, CARD_W_PX - PAD_X_PX, 166.0];

const BTN_Y0_PX: f32 = 182.0;
const BTN_H_PX: f32 = 50.0;
const BTN_GAP_PX: f32 = 10.0;
const BTN_ICON_PX: f32 = 24.0;
const BTN_ICON_PAD_X_PX: f32 = 14.0;

const TOAST_RECT_PX: [f32; 4] = [PAD_X_PX, 490.0, CARD_W_PX - PAD_X_PX, 524.0];
const LEGEND_RECT_PX: [f32; 4] = [PAD_X_PX, 532.0, CARD_W_PX - PAD_X_PX, 554.0];

const fn main_menu_icon(item: MainMenuItem) -> StickerIcon {
    match item {
        MainMenuItem::NewGame => StickerIcon::MenuPlay,
        MainMenuItem::Load => StickerIcon::MenuLoad,
        MainMenuItem::Multiplayer => StickerIcon::MenuMultiplayer,
        MainMenuItem::Settings => StickerIcon::MenuSettingsGear,
        MainMenuItem::Quit => StickerIcon::MenuQuitDoor,
    }
}

#[inline]
const fn menu_btn_rect_px(idx: usize) -> [f32; 4] {
    let y0 = BTN_Y0_PX + idx as f32 * (BTN_H_PX + BTN_GAP_PX);
    [PAD_X_PX, y0, CARD_W_PX - PAD_X_PX, y0 + BTN_H_PX]
}

struct ItemStyleSet {
    normal: Gd<StyleBox>,
    hover: Gd<StyleBox>,
    focused: Gd<StyleBox>,
    text_color: Color,
    warm_outline: bool,
}

fn build_item_styles() -> [ItemStyleSet; MainMenuItem::COUNT] {
    [
        ItemStyleSet {
            normal: make_puffy_stylebox(PALETTE_LIME, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            focused: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            text_color: Color::WHITE,
            warm_outline: true,
        },
        ItemStyleSet {
            normal: make_puffy_stylebox(PALETTE_TEAL, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            focused: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            text_color: Color::WHITE,
            warm_outline: true,
        },
        ItemStyleSet {
            normal: make_puffy_stylebox(PALETTE_PURPLE, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            focused: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
            text_color: Color::WHITE,
            warm_outline: true,
        },
        ItemStyleSet {
            normal: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::CompactPill, 4.0),
            focused: make_outline_focus_style(rgb(GOLD_RGB), RADIUS_BTN_PX, 4.0).upcast(),
            text_color: rgb(ESPRESSO_INK_RGB),
            warm_outline: false,
        },
        ItemStyleSet {
            normal: make_puffy_stylebox(PALETTE_BERRY, PuffyShape::CompactPill, 4.0),
            hover: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::CompactPill, 4.0),
            focused: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::CompactPill, 4.0),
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
    summary_hash: u64,
    status_dirty: bool,
}

/// Interactive Main Menu overlay mounted on `GameMenuLayer`.
pub struct MainMenuOverlay {
    root: Gd<Control>,
    summary_label: Gd<Label>,
    buttons: [Gd<Button>; MainMenuItem::COUNT],
    toast_label: Gd<Label>,
    legend_label: Gd<Label>,
    item_styles: [ItemStyleSet; MainMenuItem::COUNT],
    common: CommonButtonStyles,
    visible: bool,
    focused: usize,
    prev_pressed: [bool; MainMenuItem::COUNT],
    status_message: String,
    status_dirty: bool,
    last_dirty: Option<DirtyKey>,
    scratch: String,
}

impl MainMenuOverlay {
    /// Builds the Main Menu node hierarchy once and attaches it under `layer`.
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let common = CommonButtonStyles::new(4.0);
        let item_styles = build_item_styles();

        let mut root = Control::new_alloc();
        root.set_name("MainMenuRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::STOP);
        root.set_visible(false);

        let mut scrim = ColorRect::new_alloc();
        scrim.set_anchors_preset(LayoutPreset::FULL_RECT);
        scrim.set_color(rgba(MODAL_DIM_RGB, SCRIM_ALPHA));
        scrim.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&scrim);

        let mut card = Panel::new_alloc();
        card.set_name("MainMenuCard");
        set_anchored_rect(
            &mut card,
            [CARD_X_PX, CARD_Y_PX, CARD_X_PX + CARD_W_PX, CARD_Y_PX + CARD_H_PX],
            UiAnchor::CenterLeft,
        );
        card.add_theme_stylebox_override("panel", &make_modal_board_style());

        add_modal_header_ribbon(&mut card, CARD_W_PX, 108.0);

        let bolt = make_sticker_icon_rect(
            StickerIcon::LightningBurst,
            Vector2::new(PAD_X_PX - 2.0, 34.0),
            Vector2::new(34.0, 34.0),
        );
        card.add_child(&bolt);
        let paw = make_sticker_icon_rect(
            StickerIcon::PopupPaw,
            Vector2::new(CARD_W_PX - PAD_X_PX - 32.0, 34.0),
            Vector2::new(34.0, 34.0),
        );
        card.add_child(&paw);

        let mut title = make_bold_label("FRIZZY FOE", FONT_HERO_PX, rgb(GOLD_RGB));
        set_control_rect(&mut title, TITLE_RECT_PX);
        title.set_horizontal_alignment(HorizontalAlignment::CENTER);
        title.set_vertical_alignment(VerticalAlignment::CENTER);
        title.add_theme_color_override("font_outline_color", rgb(WARM_OUTLINE_RGB));
        title.add_theme_constant_override("outline_size", 5);
        card.add_child(&title);

        let mut subtitle = make_bold_label(
            "ISLAND MAYHEM SANDBOX",
            FONT_SUBHEAD_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut subtitle, SUBTITLE_RECT_PX);
        subtitle.set_horizontal_alignment(HorizontalAlignment::CENTER);
        subtitle.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&subtitle);

        let mut summary_panel = Panel::new_alloc();
        summary_panel.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut summary_panel, SUMMARY_RECT_PX);
        summary_panel.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                rgb(CARD_WELL_RGB),
                rgb(CARAMEL_BORDER_RGB),
                BORDER_HAIRLINE_PX,
                RADIUS_SLOT_PX,
                0.0,
            ),
        );
        let summary_h = SUMMARY_RECT_PX[3] - SUMMARY_RECT_PX[1];
        let summary_icon = make_sticker_icon_rect(
            StickerIcon::PopupStar,
            Vector2::new(10.0, (summary_h - 26.0) * 0.5),
            Vector2::new(26.0, 26.0),
        );
        summary_panel.add_child(&summary_icon);
        let mut summary_label = make_bold_label("Ready for fresh mayhem!", FONT_SMALL_PX, rgb(TEAL_INK_RGB));
        set_control_rect(
            &mut summary_label,
            [42.0, 6.0, INNER_W_PX - 12.0, summary_h - 6.0],
        );
        summary_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        summary_label.set_vertical_alignment(VerticalAlignment::CENTER);
        summary_panel.add_child(&summary_label);
        card.add_child(&summary_panel);

        let buttons: [Gd<Button>; MainMenuItem::COUNT] = std::array::from_fn(|idx| {
            let item = MainMenuItem::ALL[idx];
            let style = &item_styles[idx];
            let mut btn = Button::new_alloc();
            btn.set_name(match item {
                MainMenuItem::NewGame => "MainMenuNewGameBtn",
                MainMenuItem::Load => "MainMenuLoadBtn",
                MainMenuItem::Multiplayer => "MainMenuMultiplayerBtn",
                MainMenuItem::Settings => "MainMenuSettingsBtn",
                MainMenuItem::Quit => "MainMenuQuitBtn",
            });
            btn.set_text(item.label());
            btn.set_focus_mode(FocusMode::NONE);
            btn.add_theme_font_size_override("font_size", FONT_TITLE_SM_PX);
            apply_button_styles(
                &mut btn,
                &style.normal,
                &style.hover,
                &style.focused,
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
            set_control_rect(&mut btn, menu_btn_rect_px(idx));
            attach_button_icon(&mut btn, main_menu_icon(item), BTN_ICON_PX, BTN_ICON_PAD_X_PX);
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
            "Choose New Game or load a saved run.",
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
            "[↑/↓] Select • [Enter] Confirm",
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
            summary_label,
            buttons,
            toast_label,
            legend_label,
            item_styles,
            common,
            visible: false,
            focused: 0,
            prev_pressed: [false; MainMenuItem::COUNT],
            status_message: String::from("Choose New Game or load a saved run."),
            status_dirty: true,
            last_dirty: None,
            scratch: String::with_capacity(96),
        }
    }

    /// Shows or hides the Main Menu overlay.
    pub fn set_visible(&mut self, visible: bool) {
        if !self.root.is_instance_valid() {
            self.visible = false;
            return;
        }
        self.visible = visible;
        self.root.set_visible(visible);
        self.prev_pressed = [false; MainMenuItem::COUNT];
        if visible {
            self.focused = 0;
            self.last_dirty = None;
            self.status_dirty = true;
        }
    }

    /// Sets the bottom status toast message shown on the Main Menu card.
    pub fn set_status_message(&mut self, msg: &str) {
        self.status_message.clear();
        self.status_message.push_str(msg);
        self.status_dirty = true;
    }

    /// Handles discrete keyboard/gamepad navigation pulses.
    pub fn handle_nav(&mut self, nav: &UiNavState) -> Option<MainMenuItem> {
        if !self.visible {
            return None;
        }
        if nav.move_y != 0 {
            self.focused = step_linear_focus(self.focused, MainMenuItem::COUNT, nav.move_y);
        }
        if nav.confirm {
            return Some(MainMenuItem::ALL[self.focused]);
        }
        None
    }

    /// Polls clickable buttons and refreshes visuals only when dirty.
    pub fn poll_and_refresh(
        &mut self,
        input: &InputManager,
        summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT],
    ) -> Option<MainMenuItem> {
        if !self.visible || !self.root.is_instance_valid() {
            return None;
        }
        let mut clicked = None;
        for item in MainMenuItem::ALL {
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
            summary_hash: hash_summaries(summaries),
            status_dirty: self.status_dirty,
        };
        if self.last_dirty != Some(key) {
            self.refresh(input, summaries);
            self.last_dirty = Some(DirtyKey {
                status_dirty: false,
                ..key
            });
        }
        clicked
    }

    fn refresh(&mut self, input: &InputManager, summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT]) {
        for item in MainMenuItem::ALL {
            let idx = item.index();
            let style = &self.item_styles[idx];
            let is_focused = idx == self.focused;
            let normal_sb = if is_focused && !style.warm_outline {
                &self.common.tab_active
            } else if is_focused {
                &style.focused
            } else {
                &style.normal
            };
            let btn = &mut self.buttons[idx];
            btn.add_theme_stylebox_override("normal", normal_sb);
            sync_button_icon_margins(btn);
        }

        if let Some(latest) = pick_latest_summary(summaries) {
            self.scratch.clear();
            let _ = write!(
                self.scratch,
                "Latest Save: {} • {}\n{} • {} Chaos",
                latest.slot.short_badge(),
                latest.landmark_name,
                format_play_time(latest.play_time_secs),
                latest.chaos_score
            );
            self.summary_label.set_text(&self.scratch);
        } else {
            self.summary_label
                .set_text("No saves yet\nReady for fresh island mayhem!");
        }

        if self.status_dirty {
            self.toast_label.set_text(&self.status_message);
            self.status_dirty = false;
        }

        self.scratch.clear();
        match input.active_device() {
            InputDeviceKind::Gamepad => {
                let fam = input.resolved_family();
                let _ = write!(
                    self.scratch,
                    "[D-Pad/Stick] Select • [{}] Confirm",
                    fam.ui_confirm_label()
                );
            }
            InputDeviceKind::KeyboardMouse => {
                self.scratch
                    .push_str("[↑/↓] Select • [Enter] Confirm • Mouse Click");
            }
            InputDeviceKind::Touch => {
                self.scratch.push_str("Tap an option to begin");
            }
        }
        self.legend_label.set_text(&self.scratch);
    }
}

fn pick_latest_summary(
    summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT],
) -> Option<&SaveSlotSummary> {
    summaries
        .iter()
        .filter(|s| s.occupied && !s.corrupt)
        .max_by(|a, b| {
            (!a.is_legacy_story_only)
                .cmp(&(!b.is_legacy_story_only))
                .then_with(|| a.timestamp.cmp(&b.timestamp))
                .then_with(|| a.play_time_secs.cmp(&b.play_time_secs))
        })
}

fn hash_summaries(summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for s in summaries {
        h ^= u64::from(s.occupied)
            | (u64::from(s.corrupt) << 1)
            | (u64::from(s.is_legacy_story_only) << 2);
        h = h.wrapping_mul(0x100_0000_01b3);
        h ^= s.chaos_score;
        h = h.wrapping_mul(0x100_0000_01b3);
        h ^= s.play_time_secs;
        h = h.wrapping_mul(0x100_0000_01b3);
        for b in s.timestamp.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    #[test]
    fn main_menu_layout_fits_viewport_with_zero_overlap() {
        assert!(CARD_X_PX >= 0.0 && CARD_X_PX + CARD_W_PX <= BASE_VIEWPORT_W_PX);
        assert!(CARD_Y_PX >= 0.0 && CARD_Y_PX + CARD_H_PX <= BASE_VIEWPORT_H_PX);
        let rects = [
            ("title", TITLE_RECT_PX),
            ("subtitle", SUBTITLE_RECT_PX),
            ("summary", SUMMARY_RECT_PX),
            ("btn_0", menu_btn_rect_px(0)),
            ("btn_1", menu_btn_rect_px(1)),
            ("btn_2", menu_btn_rect_px(2)),
            ("btn_3", menu_btn_rect_px(3)),
            ("btn_4", menu_btn_rect_px(4)),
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

    #[test]
    fn pick_latest_summary_prefers_real_saves_over_legacy_and_skips_corrupt() {
        use crate::game::save::{GameSaveData, SaveSlotId};

        let mut legacy = GameSaveData::default();
        legacy.timestamp = "Legacy Story Save".to_string();
        legacy.play_time_secs = 9_000;

        let mut manual = GameSaveData::default();
        manual.timestamp = "2026-12-26 22:00".to_string();
        manual.play_time_secs = 120;

        let summaries = [
            SaveSlotSummary::from_save_data(SaveSlotId::Autosave, &legacy, true),
            SaveSlotSummary::from_save_data(SaveSlotId::Slot1, &manual, false),
            SaveSlotSummary::corrupt(SaveSlotId::Slot2),
            SaveSlotSummary::empty(SaveSlotId::Slot3),
        ];
        let latest = pick_latest_summary(&summaries).expect("should find valid save");
        assert_eq!(latest.slot, SaveSlotId::Slot1);

        // Only corrupt + empty -> None.
        let only_corrupt = [
            SaveSlotSummary::empty(SaveSlotId::Autosave),
            SaveSlotSummary::corrupt(SaveSlotId::Slot1),
            SaveSlotSummary::empty(SaveSlotId::Slot2),
            SaveSlotSummary::empty(SaveSlotId::Slot3),
        ];
        assert!(pick_latest_summary(&only_corrupt).is_none());
    }
}
