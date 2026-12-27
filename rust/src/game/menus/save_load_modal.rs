//! Multi-slot Save / Load modal overlay (`Autosave`, `Slot 1`, `Slot 2`, `Slot 3`) with
//! inline two-step overwrite & delete confirmation and full mouse/keyboard/gamepad navigation.

use crate::game::input::{ControllerFamily, InputDeviceKind, InputManager, UiNavState};
use crate::game::menus::state::{SaveLoadMode, poll_edge, step_linear_focus};
use crate::game::save::{SAVE_SLOT_COUNT, SaveSlotId, SaveSlotSummary, format_play_time};
use crate::game::ui_art::{
    PuffyShape, StickerIcon, make_puffy_stylebox, make_sticker_icon_rect, make_sticker_texture,
};
use crate::game::ui_theme::{
    BORDER_HAIRLINE_PX, BORDER_STANDARD_PX, CARD_INNER_RGB, CARD_WELL_RGB, CARAMEL_BORDER_RGB,
    COCOA_MUTED_RGB, CommonButtonStyles, ESPRESSO_INK_RGB, FONT_BODY_PX, FONT_CAPTION_PX,
    FONT_EMPHASIS_PX, FONT_SMALL_PX, FONT_TITLE_MD_PX, GOLD_BG_RGB, GOLD_INK_RGB, GOLD_RGB,
    MODAL_DIM_ALPHA, MODAL_DIM_RGB, PALETTE_BERRY, PALETTE_CARD_IVORY, PALETTE_COMBO,
    PALETTE_GOLD, PALETTE_LIME, PALETTE_TEAL, RADIUS_CARD_PX, RADIUS_SLOT_PX, TEAL_INK_RGB,
    UiAnchor, add_modal_header_ribbon, apply_button_styles, attach_button_icon,
    make_action_button, make_bold_label, make_box_style, make_focus_style, make_label,
    make_modal_board_style, make_recessed_well_style, rgb, rgba, set_anchored_rect,
    set_control_rect, update_button_icon,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use godot::builtin::{Color, Vector2};
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, Label, Panel, StyleBox, StyleBoxFlat, TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::obj::NewAlloc as _;
use godot::prelude::Gd;
use std::fmt::Write as _;

const CARD_X_PX: f32 = 210.0;
const CARD_Y_PX: f32 = 68.0;
const CARD_W_PX: f32 = 860.0;
const CARD_H_PX: f32 = 584.0;
const PAD_X_PX: f32 = 24.0;
const INNER_W_PX: f32 = CARD_W_PX - PAD_X_PX * 2.0; // 812 px

const HEADER_TITLE_RECT_PX: [f32; 4] = [PAD_X_PX + 32.0, 14.0, 620.0, 48.0];
const HEADER_BACK_RECT_PX: [f32; 4] = [664.0, 14.0, CARD_W_PX - PAD_X_PX, 48.0];
const SUBTITLE_RECT_PX: [f32; 4] = [PAD_X_PX, 62.0, CARD_W_PX - PAD_X_PX, 84.0];

const WELL_RECT_PX: [f32; 4] = [PAD_X_PX, 94.0, CARD_W_PX - PAD_X_PX, 496.0];
const SLOT_X_PX: f32 = PAD_X_PX + 12.0;
const SLOT_Y0_PX: f32 = 108.0;
const SLOT_W_PX: f32 = INNER_W_PX - 24.0; // 788 px
const SLOT_H_PX: f32 = 84.0;
const SLOT_GAP_PX: f32 = 12.0;

// Interior rects of each 788x84 slot card.
const BADGE_RECT_PX: [f32; 4] = [14.0, 14.0, 110.0, 70.0];
const TITLE_LABEL_RECT_PX: [f32; 4] = [126.0, 12.0, 512.0, 38.0];
const META_LABEL_RECT_PX: [f32; 4] = [126.0, 40.0, 512.0, 70.0];
const PRIMARY_BTN_RECT_PX: [f32; 4] = [522.0, 20.0, 666.0, 64.0];
const DELETE_BTN_RECT_PX: [f32; 4] = [676.0, 20.0, 776.0, 64.0];

const TOAST_RECT_PX: [f32; 4] = [PAD_X_PX, 508.0, CARD_W_PX - PAD_X_PX, 542.0];
const LEGEND_RECT_PX: [f32; 4] = [PAD_X_PX, 550.0, CARD_W_PX - PAD_X_PX, 572.0];

#[inline]
const fn slot_card_rect_px(row_idx: usize) -> [f32; 4] {
    let y0 = SLOT_Y0_PX + row_idx as f32 * (SLOT_H_PX + SLOT_GAP_PX);
    [SLOT_X_PX, y0, SLOT_X_PX + SLOT_W_PX, y0 + SLOT_H_PX]
}

/// Internal UI action emitted by [`SaveLoadOverlay`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveLoadAction {
    Back,
    Save(SaveSlotId),
    Load(SaveSlotId),
    Delete(SaveSlotId),
}

struct SlotRowNodes {
    card: Gd<Panel>,
    badge_panel: Gd<Panel>,
    badge_icon: Gd<TextureRect>,
    badge_label: Gd<Label>,
    title_label: Gd<Label>,
    meta_label: Gd<Label>,
    primary_btn: Gd<Button>,
    delete_btn: Gd<Button>,
    prev_primary_pressed: bool,
    prev_delete_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DirtyKey {
    mode: SaveLoadMode,
    focused: usize,
    confirm_overwrite: Option<SaveSlotId>,
    confirm_delete: Option<SaveSlotId>,
    device: InputDeviceKind,
    family: ControllerFamily,
    summary_hash: u64,
    status_dirty: bool,
}

/// Multi-slot Save / Load modal overlay.
pub struct SaveLoadOverlay {
    root: Gd<Control>,
    header_icon: Gd<TextureRect>,
    header_title: Gd<Label>,
    subtitle_label: Gd<Label>,
    back_button: Gd<Button>,
    rows: [SlotRowNodes; SAVE_SLOT_COUNT],
    toast_label: Gd<Label>,
    legend_label: Gd<Label>,
    common: CommonButtonStyles,
    row_normal: Gd<StyleBox>,
    row_focused: Gd<StyleBox>,
    badge_auto: Gd<StyleBoxFlat>,
    badge_manual: Gd<StyleBoxFlat>,
    save_normal: Gd<StyleBox>,
    load_normal: Gd<StyleBox>,
    confirm_normal: Gd<StyleBox>,
    hover_gold: Gd<StyleBox>,
    del_normal: Gd<StyleBox>,
    del_hover: Gd<StyleBox>,
    visible: bool,
    mode: SaveLoadMode,
    focused: usize,
    confirm_overwrite: Option<SaveSlotId>,
    confirm_delete: Option<SaveSlotId>,
    prev_back_pressed: bool,
    status_message: String,
    status_dirty: bool,
    last_dirty: Option<DirtyKey>,
    scratch: String,
}

impl SaveLoadOverlay {
    /// Builds the Save / Load slot picker modal once and attaches it under `layer`.
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let common = CommonButtonStyles::new(2.0);
        let row_normal = make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::RoundedCard, 0.0);
        let row_focused: Gd<StyleBox> =
            make_focus_style(rgb(CARD_INNER_RGB), RADIUS_CARD_PX, 0.0).upcast();
        let badge_auto = make_box_style(
            rgb(GOLD_BG_RGB),
            rgb(GOLD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_SLOT_PX,
            0.0,
        );
        let badge_manual = make_box_style(
            rgb(CARD_WELL_RGB),
            rgb(CARAMEL_BORDER_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_SLOT_PX,
            0.0,
        );
        let save_normal = make_puffy_stylebox(PALETTE_LIME, PuffyShape::SlimPill, 2.0);
        let load_normal = make_puffy_stylebox(PALETTE_TEAL, PuffyShape::SlimPill, 2.0);
        let confirm_normal = make_puffy_stylebox(PALETTE_COMBO, PuffyShape::SlimPill, 2.0);
        let hover_gold = make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, 2.0);
        let del_normal = make_puffy_stylebox(PALETTE_BERRY, PuffyShape::SlimPill, 2.0);
        let del_hover = make_puffy_stylebox(PALETTE_COMBO, PuffyShape::SlimPill, 2.0);

        let mut root = Control::new_alloc();
        root.set_name("SaveLoadRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::STOP);
        root.set_visible(false);

        let mut scrim = ColorRect::new_alloc();
        scrim.set_anchors_preset(LayoutPreset::FULL_RECT);
        scrim.set_color(rgba(MODAL_DIM_RGB, MODAL_DIM_ALPHA));
        scrim.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&scrim);

        let mut card = Panel::new_alloc();
        card.set_name("SaveLoadCard");
        set_anchored_rect(
            &mut card,
            [CARD_X_PX, CARD_Y_PX, CARD_X_PX + CARD_W_PX, CARD_Y_PX + CARD_H_PX],
            UiAnchor::Center,
        );
        card.add_theme_stylebox_override("panel", &make_modal_board_style());

        add_modal_header_ribbon(&mut card, CARD_W_PX, 50.0);

        let header_icon = make_sticker_icon_rect(
            StickerIcon::MenuLoad,
            Vector2::new(PAD_X_PX, 17.0),
            Vector2::new(28.0, 28.0),
        );
        card.add_child(&header_icon);

        let mut header_title = make_bold_label("LOAD GAME", FONT_TITLE_MD_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(&mut header_title, HEADER_TITLE_RECT_PX);
        header_title.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&header_title);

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
        back_button.set_name("SaveLoadBackBtn");
        back_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut back_button, HEADER_BACK_RECT_PX);
        attach_button_icon(&mut back_button, StickerIcon::MenuBackArrow, 18.0, 10.0);
        card.add_child(&back_button);

        let mut subtitle_label = make_label(
            "Select a save slot to continue your island mayhem.",
            FONT_BODY_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut subtitle_label, SUBTITLE_RECT_PX);
        subtitle_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&subtitle_label);

        let mut well = Panel::new_alloc();
        well.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut well, WELL_RECT_PX);
        well.add_theme_stylebox_override("panel", &make_recessed_well_style());
        card.add_child(&well);

        let rows: [SlotRowNodes; SAVE_SLOT_COUNT] = std::array::from_fn(|row_idx| {
            let mut row_card = Panel::new_alloc();
            row_card.set_name(&format!("SaveSlotCard{row_idx}"));
            set_control_rect(&mut row_card, slot_card_rect_px(row_idx));
            row_card.add_theme_stylebox_override("panel", &row_normal);

            let mut badge_panel = Panel::new_alloc();
            badge_panel.set_mouse_filter(MouseFilter::IGNORE);
            set_control_rect(&mut badge_panel, BADGE_RECT_PX);
            badge_panel.add_theme_stylebox_override("panel", &badge_manual);
            let badge_w = BADGE_RECT_PX[2] - BADGE_RECT_PX[0];
            let badge_h = BADGE_RECT_PX[3] - BADGE_RECT_PX[1];
            let badge_icon = make_sticker_icon_rect(
                StickerIcon::MenuSave,
                Vector2::new((badge_w - 24.0) * 0.5, 6.0),
                Vector2::new(24.0, 24.0),
            );
            badge_panel.add_child(&badge_icon);
            let mut badge_label = make_bold_label("SLOT", FONT_CAPTION_PX, rgb(ESPRESSO_INK_RGB));
            set_control_rect(
                &mut badge_label,
                [4.0, 31.0, badge_w - 4.0, badge_h - 4.0],
            );
            badge_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
            badge_label.set_vertical_alignment(VerticalAlignment::CENTER);
            badge_panel.add_child(&badge_label);
            row_card.add_child(&badge_panel);

            let mut title_label =
                make_bold_label("Empty Slot", FONT_EMPHASIS_PX, rgb(ESPRESSO_INK_RGB));
            set_control_rect(&mut title_label, TITLE_LABEL_RECT_PX);
            title_label.set_vertical_alignment(VerticalAlignment::CENTER);
            row_card.add_child(&title_label);

            let mut meta_label = make_label("No data saved yet.", FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
            set_control_rect(&mut meta_label, META_LABEL_RECT_PX);
            meta_label.set_vertical_alignment(VerticalAlignment::CENTER);
            row_card.add_child(&meta_label);

            let mut primary_btn = make_action_button(
                "LOAD",
                FONT_BODY_PX,
                &load_normal,
                &hover_gold,
                &hover_gold,
                &common.action_pressed,
                &common.disabled_btn,
                Color::WHITE,
                true,
            );
            primary_btn.set_name(&format!("SaveSlotPrimaryBtn{row_idx}"));
            primary_btn.set_focus_mode(FocusMode::NONE);
            set_control_rect(&mut primary_btn, PRIMARY_BTN_RECT_PX);
            attach_button_icon(&mut primary_btn, StickerIcon::MenuLoad, 18.0, 8.0);
            row_card.add_child(&primary_btn);

            let mut delete_btn = make_action_button(
                "DEL",
                FONT_BODY_PX,
                &del_normal,
                &del_hover,
                &del_hover,
                &common.close_pressed,
                &common.disabled_btn,
                Color::WHITE,
                true,
            );
            delete_btn.set_name(&format!("SaveSlotDeleteBtn{row_idx}"));
            delete_btn.set_focus_mode(FocusMode::NONE);
            set_control_rect(&mut delete_btn, DELETE_BTN_RECT_PX);
            attach_button_icon(&mut delete_btn, StickerIcon::MenuTrash, 16.0, 6.0);
            row_card.add_child(&delete_btn);

            card.add_child(&row_card);
            SlotRowNodes {
                card: row_card,
                badge_panel,
                badge_icon,
                badge_label,
                title_label,
                meta_label,
                primary_btn,
                delete_btn,
                prev_primary_pressed: false,
                prev_delete_pressed: false,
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
        let mut toast_label = make_label("", FONT_BODY_PX, rgb(TEAL_INK_RGB));
        set_control_rect(
            &mut toast_label,
            [34.0, 0.0, INNER_W_PX - 12.0, toast_h],
        );
        toast_label.set_vertical_alignment(VerticalAlignment::CENTER);
        toast_panel.add_child(&toast_label);
        card.add_child(&toast_panel);

        let mut legend_label = make_label("", FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut legend_label, LEGEND_RECT_PX);
        legend_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        legend_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&legend_label);

        root.add_child(&card);
        layer.add_child(&root);

        Self {
            root,
            header_icon,
            header_title,
            subtitle_label,
            back_button,
            rows,
            toast_label,
            legend_label,
            common,
            row_normal,
            row_focused,
            badge_auto,
            badge_manual,
            save_normal,
            load_normal,
            confirm_normal,
            hover_gold,
            del_normal,
            del_hover,
            visible: false,
            mode: SaveLoadMode::Load,
            focused: 0,
            confirm_overwrite: None,
            confirm_delete: None,
            prev_back_pressed: false,
            status_message: String::new(),
            status_dirty: true,
            last_dirty: None,
            scratch: String::with_capacity(128),
        }
    }

    /// Shows or hides the modal in the requested [`SaveLoadMode`].
    pub fn set_visible(&mut self, visible: bool, mode: SaveLoadMode) {
        if !self.root.is_instance_valid() {
            self.visible = false;
            return;
        }
        self.visible = visible;
        self.mode = mode;
        self.root.set_visible(visible);
        self.confirm_overwrite = None;
        self.confirm_delete = None;
        self.prev_back_pressed = false;
        for row in &mut self.rows {
            row.prev_primary_pressed = false;
            row.prev_delete_pressed = false;
        }
        if visible {
            self.focused = 0;
            self.last_dirty = None;
            self.status_message.clear();
            self.status_message.push_str(match mode {
                SaveLoadMode::Save => {
                    "Choose a manual slot to save (Autosave updates on milestones)."
                }
                SaveLoadMode::Load => "Choose a saved slot to load.",
            });
            self.status_dirty = true;
        }
    }

    /// Sets the bottom status toast message and clears stale inline confirmations.
    pub fn set_status_message(&mut self, msg: &str) {
        self.status_message.clear();
        self.status_message.push_str(msg);
        self.status_dirty = true;
        self.confirm_overwrite = None;
        self.confirm_delete = None;
    }

    /// Handles discrete keyboard/gamepad navigation pulses.
    pub fn handle_nav(
        &mut self,
        nav: &UiNavState,
        summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT],
    ) -> Option<SaveLoadAction> {
        if !self.visible {
            return None;
        }
        if nav.cancel {
            if self.confirm_overwrite.is_some() || self.confirm_delete.is_some() {
                self.confirm_overwrite = None;
                self.confirm_delete = None;
                self.set_status_message("Cancelled.");
                return None;
            }
            return Some(SaveLoadAction::Back);
        }
        let slots: &[SaveSlotId] = match self.mode {
            SaveLoadMode::Save => &SaveSlotId::MANUAL,
            SaveLoadMode::Load => &SaveSlotId::ALL,
        };
        let count = slots.len();
        if nav.move_y != 0 {
            self.focused = step_linear_focus(self.focused, count, nav.move_y);
            self.confirm_overwrite = None;
            self.confirm_delete = None;
        }
        let selected_slot = slots[self.focused.min(count - 1)];
        let summary = &summaries[selected_slot.index()];
        if nav.confirm {
            return self.activate_primary(selected_slot, summary.occupied, summary.corrupt);
        }
        if nav.secondary && summary.occupied {
            return self.activate_delete(selected_slot);
        }
        None
    }

    /// Polls clickable buttons and refreshes slot cards only when dirty.
    pub fn poll_and_refresh(
        &mut self,
        input: &InputManager,
        summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT],
    ) -> Option<SaveLoadAction> {
        if !self.visible || !self.root.is_instance_valid() {
            return None;
        }

        let mut action = None;
        if poll_edge(self.back_button.is_pressed(), &mut self.prev_back_pressed) {
            action = Some(SaveLoadAction::Back);
        } else {
            let slot_list: &[SaveSlotId] = match self.mode {
                SaveLoadMode::Save => &SaveSlotId::MANUAL,
                SaveLoadMode::Load => &SaveSlotId::ALL,
            };
            for (row_idx, &slot) in slot_list.iter().enumerate() {
                let summary = &summaries[slot.index()];
                let primary_hit = poll_edge(
                    self.rows[row_idx].primary_btn.is_pressed(),
                    &mut self.rows[row_idx].prev_primary_pressed,
                );
                let delete_hit = poll_edge(
                    self.rows[row_idx].delete_btn.is_pressed(),
                    &mut self.rows[row_idx].prev_delete_pressed,
                );
                if primary_hit {
                    self.focused = row_idx;
                    action = self.activate_primary(slot, summary.occupied, summary.corrupt);
                    break;
                }
                if delete_hit && summary.occupied {
                    self.focused = row_idx;
                    action = self.activate_delete(slot);
                    break;
                }
            }
        }

        let key = DirtyKey {
            mode: self.mode,
            focused: self.focused,
            confirm_overwrite: self.confirm_overwrite,
            confirm_delete: self.confirm_delete,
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
        action
    }

    fn activate_primary(
        &mut self,
        slot: SaveSlotId,
        occupied: bool,
        corrupt: bool,
    ) -> Option<SaveLoadAction> {
        self.confirm_delete = None;
        match self.mode {
            SaveLoadMode::Save => {
                if occupied && self.confirm_overwrite != Some(slot) {
                    self.confirm_overwrite = Some(slot);
                    self.status_message.clear();
                    let _ = write!(
                        self.status_message,
                        "Overwrite {}? Press SAVE again to confirm.",
                        slot.display_name()
                    );
                    self.status_dirty = true;
                    None
                } else {
                    self.confirm_overwrite = None;
                    Some(SaveLoadAction::Save(slot))
                }
            }
            SaveLoadMode::Load => {
                if corrupt {
                    self.set_status_message("Save file is corrupt — overwrite via Save or Delete.");
                    None
                } else if occupied {
                    Some(SaveLoadAction::Load(slot))
                } else {
                    None
                }
            }
        }
    }

    fn activate_delete(&mut self, slot: SaveSlotId) -> Option<SaveLoadAction> {
        self.confirm_overwrite = None;
        if self.confirm_delete != Some(slot) {
            self.confirm_delete = Some(slot);
            self.status_message.clear();
            let _ = write!(
                self.status_message,
                "Delete {}? Press DEL again to confirm.",
                slot.display_name()
            );
            self.status_dirty = true;
            None
        } else {
            self.confirm_delete = None;
            Some(SaveLoadAction::Delete(slot))
        }
    }

    fn refresh(&mut self, input: &InputManager, summaries: &[SaveSlotSummary; SAVE_SLOT_COUNT]) {
        if let Some(tex) = make_sticker_texture(match self.mode {
            SaveLoadMode::Save => StickerIcon::MenuSave,
            SaveLoadMode::Load => StickerIcon::MenuLoad,
        }) {
            self.header_icon.set_texture(&tex);
        }
        self.header_title.set_text(match self.mode {
            SaveLoadMode::Save => "SAVE GAME",
            SaveLoadMode::Load => "LOAD GAME",
        });
        self.subtitle_label.set_text(match self.mode {
            SaveLoadMode::Save => "Pick a manual save slot (3 slots available). Occupied slots ask before overwriting.",
            SaveLoadMode::Load => "Pick Autosave or a manual save slot to jump right back in.",
        });

        let slots: &[SaveSlotId] = match self.mode {
            SaveLoadMode::Save => &SaveSlotId::MANUAL,
            SaveLoadMode::Load => &SaveSlotId::ALL,
        };

        for row_idx in 0..SAVE_SLOT_COUNT {
            let row = &mut self.rows[row_idx];
            if row_idx >= slots.len() {
                row.card.set_visible(false);
                continue;
            }
            let slot = slots[row_idx];
            let summary = &summaries[slot.index()];
            let is_focused = row_idx == self.focused;
            row.card.set_visible(true);
            row.card.add_theme_stylebox_override(
                "panel",
                if is_focused {
                    &self.row_focused
                } else {
                    &self.row_normal
                },
            );

            row.badge_panel.add_theme_stylebox_override(
                "panel",
                if slot == SaveSlotId::Autosave {
                    &self.badge_auto
                } else {
                    &self.badge_manual
                },
            );
            if let Some(tex) = make_sticker_texture(if slot == SaveSlotId::Autosave {
                StickerIcon::MenuRefresh
            } else {
                StickerIcon::MenuSave
            }) {
                row.badge_icon.set_texture(&tex);
            }
            row.badge_label.set_text(slot.short_badge());
            row.badge_label.add_theme_color_override(
                "font_color",
                if slot == SaveSlotId::Autosave {
                    rgb(GOLD_INK_RGB)
                } else {
                    rgb(ESPRESSO_INK_RGB)
                },
            );

            if summary.corrupt {
                self.scratch.clear();
                let _ = write!(self.scratch, "{} — CORRUPT SAVE", slot.display_name());
                row.title_label.set_text(&self.scratch);
                row.meta_label.set_text(
                    "Unreadable save file on disk — overwrite via Save or press DEL to remove.",
                );
            } else if summary.occupied {
                self.scratch.clear();
                let _ = write!(
                    self.scratch,
                    "{} — {}",
                    slot.display_name(),
                    if summary.is_legacy_story_only {
                        "Story Checkpoint"
                    } else {
                        summary.landmark_name
                    }
                );
                row.title_label.set_text(&self.scratch);

                self.scratch.clear();
                let _ = write!(
                    self.scratch,
                    "{} • {} Chaos • Shinies {}/4 • Trophies {}/30 • ",
                    summary.story_phase_label,
                    summary.chaos_score,
                    summary.shinies_deposited,
                    summary.trophies_found,
                );
                if summary.timestamp.is_empty() {
                    let _ = write!(self.scratch, "{}", format_play_time(summary.play_time_secs));
                } else {
                    let _ = write!(
                        self.scratch,
                        "{} ({})",
                        summary.timestamp,
                        format_play_time(summary.play_time_secs)
                    );
                }
                row.meta_label.set_text(&self.scratch);
            } else {
                self.scratch.clear();
                let _ = write!(self.scratch, "{} — Empty", slot.display_name());
                row.title_label.set_text(&self.scratch);
                row.meta_label
                    .set_text(if self.mode == SaveLoadMode::Save {
                        "Click SAVE to write your current run here."
                    } else {
                        "No saved run in this slot."
                    });
            }

            let is_confirm_overwrite = self.confirm_overwrite == Some(slot);
            let is_confirm_delete = self.confirm_delete == Some(slot);
            match self.mode {
                SaveLoadMode::Save => {
                    row.primary_btn
                        .set_text(if is_confirm_overwrite { "OVERWRITE?" } else { "SAVE" });
                    update_button_icon(&mut row.primary_btn, StickerIcon::MenuSave);
                    apply_slot_action_button_styles(
                        &mut row.primary_btn,
                        true,
                        if is_confirm_overwrite {
                            &self.confirm_normal
                        } else {
                            &self.save_normal
                        },
                        &self.hover_gold,
                        &self.hover_gold,
                        &self.common.action_pressed,
                        &self.common.disabled_btn,
                    );
                }
                SaveLoadMode::Load => {
                    let primary_enabled = summary.occupied && !summary.corrupt;
                    row.primary_btn
                        .set_text(if summary.corrupt { "CORRUPT" } else { "LOAD" });
                    update_button_icon(
                        &mut row.primary_btn,
                        if summary.corrupt {
                            StickerIcon::CancelCross
                        } else {
                            StickerIcon::MenuLoad
                        },
                    );
                    apply_slot_action_button_styles(
                        &mut row.primary_btn,
                        primary_enabled,
                        &self.load_normal,
                        &self.hover_gold,
                        &self.hover_gold,
                        &self.common.action_pressed,
                        &self.common.disabled_btn,
                    );
                }
            }

            row.delete_btn
                .set_text(if is_confirm_delete { "CONFIRM?" } else { "DEL" });
            apply_slot_action_button_styles(
                &mut row.delete_btn,
                summary.occupied,
                if is_confirm_delete {
                    &self.confirm_normal
                } else {
                    &self.del_normal
                },
                &self.del_hover,
                &self.del_hover,
                &self.common.close_pressed,
                &self.common.disabled_btn,
            );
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
        match device {
            InputDeviceKind::Gamepad => {
                let _ = write!(
                    self.scratch,
                    "[D-Pad/Stick] Slot • [{}] Select • [{}] Delete • [{}] Back",
                    fam.ui_confirm_label(),
                    fam.ui_secondary_label(),
                    fam.ui_cancel_label()
                );
            }
            InputDeviceKind::KeyboardMouse => {
                self.scratch
                    .push_str("[↑/↓] Slot • [Enter] Select • [X/Del] Delete • [Esc] Back");
            }
            InputDeviceKind::Touch => {
                self.scratch
                    .push_str("Tap a slot to Save, Load, or Delete • Tap Back to return");
            }
        }
        self.legend_label.set_text(&self.scratch);
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_slot_action_button_styles(
    btn: &mut Gd<Button>,
    enabled: bool,
    normal: &Gd<StyleBox>,
    hover: &Gd<StyleBox>,
    focus: &Gd<StyleBox>,
    pressed: &Gd<StyleBox>,
    disabled: &Gd<StyleBox>,
) {
    btn.set_disabled(!enabled);
    apply_button_styles(
        btn,
        normal,
        hover,
        focus,
        pressed,
        disabled,
        Color::WHITE,
        Color::WHITE,
        enabled,
    );
    if !enabled {
        // Match `activity_journal.rs` Secrets `LOCKED` buttons: muted cocoa ink with no dark outline.
        btn.add_theme_color_override("font_disabled_color", rgb(COCOA_MUTED_RGB));
    }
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
        h ^= s.trophies_found as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
        h ^= u64::from(s.shinies_deposited);
        h = h.wrapping_mul(0x100_0000_01b3);
        for b in s.story_phase_label.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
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
    fn save_load_layout_fits_viewport_with_zero_overlap() {
        assert!(CARD_X_PX >= 0.0 && CARD_X_PX + CARD_W_PX <= BASE_VIEWPORT_W_PX);
        assert!(CARD_Y_PX >= 0.0 && CARD_Y_PX + CARD_H_PX <= BASE_VIEWPORT_H_PX);
        let chrome = [
            ("title", HEADER_TITLE_RECT_PX),
            ("back", HEADER_BACK_RECT_PX),
            ("subtitle", SUBTITLE_RECT_PX),
            ("well", WELL_RECT_PX),
            ("toast", TOAST_RECT_PX),
            ("legend", LEGEND_RECT_PX),
        ];
        for (i, &(na, a)) in chrome.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= CARD_W_PX && a[3] <= CARD_H_PX);
            for &(nb, b) in chrome.iter().skip(i + 1) {
                assert!(!rects_overlap(a, b), "{na} overlaps {nb}: {a:?} vs {b:?}");
            }
        }
        let inner = [
            ("badge", BADGE_RECT_PX),
            ("title", TITLE_LABEL_RECT_PX),
            ("meta", META_LABEL_RECT_PX),
            ("primary", PRIMARY_BTN_RECT_PX),
            ("delete", DELETE_BTN_RECT_PX),
        ];
        for (i, &(na, a)) in inner.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= SLOT_W_PX && a[3] <= SLOT_H_PX);
            for &(nb, b) in inner.iter().skip(i + 1) {
                assert!(!rects_overlap(a, b), "{na} overlaps {nb}: {a:?} vs {b:?}");
            }
        }
        for r in 0..SAVE_SLOT_COUNT {
            let sr = slot_card_rect_px(r);
            assert!(
                sr[0] >= WELL_RECT_PX[0]
                    && sr[1] >= WELL_RECT_PX[1]
                    && sr[2] <= WELL_RECT_PX[2]
                    && sr[3] <= WELL_RECT_PX[3]
            );
        }
    }
}
