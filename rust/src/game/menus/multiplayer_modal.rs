//! Centered toy-box Multiplayer Lobby modal overlay supporting Hosting, Join-by-Code/IP,
//! Nearby LAN Discovery, profile name/color customization, live 8-player roster with Warp/Kick,
//! and LineEdit focus-safe keyboard/gamepad navigation.

use crate::game::input::{ControllerFamily, InputDeviceKind, InputManager, UiNavState};
use crate::game::menus::state::{
    MultiplayerMenuSnapshot, MultiplayerSessionStatus, poll_edge,
};
use crate::game::ui_art::{
    PuffyShape, StickerIcon, make_puffy_stylebox, make_sticker_icon_rect, make_sticker_texture,
};
use crate::game::ui_theme::{
    BORDER_FOCUS_PX, BORDER_HAIRLINE_PX, BORDER_STANDARD_PX, CARD_INNER_RGB, CARD_WELL_RGB,
    CARAMEL_BORDER_RGB, COCOA_MUTED_RGB, CommonButtonStyles, ESPRESSO_INK_RGB, FONT_BODY_PX,
    FONT_CAPTION_PX, FONT_EMPHASIS_PX, FONT_SMALL_PX, FONT_SUBHEAD_PX, FONT_TITLE_MD_PX,
    GOLD_BRIGHT_RGB, GOLD_INK_RGB, GOLD_RGB, MODAL_DIM_ALPHA, MODAL_DIM_RGB, PALETTE_BERRY,
    PALETTE_CARD_IVORY, PALETTE_COMBO, PALETTE_CREAM, PALETTE_CREAM_HOVER, PALETTE_GOLD,
    PALETTE_LIME, PALETTE_PURPLE, PALETTE_TEAL, RADIUS_SLOT_PX, TEAL_INK_RGB, UiAnchor,
    add_modal_header_ribbon, attach_button_icon, load_ui_font_bold, load_ui_font_semibold,
    make_action_button, make_bold_label, make_box_style, make_label, make_modal_board_style,
    make_recessed_well_style, rgb, rgba, set_anchored_rect, set_control_rect, update_button_icon,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use godot::builtin::{Color, Vector2};
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, DisplayServer, Label, LineEdit, Panel, StyleBox,
    TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::obj::{NewAlloc as _, Singleton as _};
use godot::prelude::Gd;
use std::cell::Cell;
use std::fmt::Write as _;
use std::rc::Rc;

/// Default UDP port pre-filled in the Host port box.
const DEFAULT_PORT_STR: &str = "7777";
/// Maximum number of players supported per lobby.
const MIN_MAX_PLAYERS: u8 = 2;
const MAX_MAX_PLAYERS: u8 = 8;
/// Maximum pre-allocated LAN lobby rows.
pub const LAN_ROW_COUNT: usize = 3;
/// Maximum pre-allocated roster rows (local + up to 7 remote peers).
pub const ROSTER_ROW_COUNT: usize = 8;
/// Maximum player name length accepted in the profile `LineEdit`.
const MAX_NAME_LEN: i32 = 24;

/// Canonical 8 toy-box player accent colors sourced directly from [`crate::net::PLAYER_COLOR_RGB`].
pub use crate::net::PLAYER_COLOR_RGB as MP_ACCENT_RGB;

// Card & chrome rects (1280×720 base viewport).
const CARD_X_PX: f32 = 170.0;
const CARD_Y_PX: f32 = 50.0;
const CARD_W_PX: f32 = 940.0;
const CARD_H_PX: f32 = 620.0;
const PAD_X_PX: f32 = 24.0;
const INNER_W_PX: f32 = CARD_W_PX - PAD_X_PX * 2.0; // 892 px
/// Vertical clearance kept between a focused text input bottom and the soft keyboard top.
const KEYBOARD_INPUT_MARGIN_PX: f32 = 16.0;
/// Minimum bottom Y kept inside the viewport so a focused LineEdit stays readable.
const KEYBOARD_MIN_INPUT_BOTTOM_PX: f32 = 48.0;

const HEADER_TITLE_RECT_PX: [f32; 4] = [PAD_X_PX + 32.0, 14.0, 448.0, 48.0];
const HEADER_VERSION_RECT_PX: [f32; 4] = [460.0, 14.0, 744.0, 48.0];
const HEADER_BACK_RECT_PX: [f32; 4] = [756.0, 14.0, CARD_W_PX - PAD_X_PX, 48.0];
const TOAST_RECT_PX: [f32; 4] = [PAD_X_PX, 540.0, CARD_W_PX - PAD_X_PX, 574.0];
const LEGEND_RECT_PX: [f32; 4] = [PAD_X_PX, 582.0, CARD_W_PX - PAD_X_PX, 606.0];

// Disconnected view rects (inside card).
const PROFILE_BAR_RECT_PX: [f32; 4] = [PAD_X_PX, 62.0, CARD_W_PX - PAD_X_PX, 118.0];
const PROFILE_LABEL_RECT_PX: [f32; 4] = [40.0, 10.0, 150.0, 46.0];
const PROFILE_NAME_RECT_PX: [f32; 4] = [154.0, 10.0, 626.0, 46.0];
const PROFILE_SWATCH_RECT_PX: [f32; 4] = [640.0, 14.0, 668.0, 42.0];
const PROFILE_COLOR_BTN_RECT_PX: [f32; 4] = [676.0, 10.0, 876.0, 46.0];

const HOST_CARD_RECT_PX: [f32; 4] = [PAD_X_PX, 130.0, 460.0, 336.0];
const JOIN_CARD_RECT_PX: [f32; 4] = [480.0, 130.0, CARD_W_PX - PAD_X_PX, 336.0];
const SUBCARD_W_PX: f32 = 436.0;
const SUBCARD_TITLE_RECT_PX: [f32; 4] = [44.0, 12.0, SUBCARD_W_PX - 18.0, 38.0];
const HOST_PORT_LBL_RECT_PX: [f32; 4] = [18.0, 48.0, 74.0, 84.0];
const HOST_PORT_INPUT_RECT_PX: [f32; 4] = [80.0, 48.0, 214.0, 84.0];
const HOST_MAX_LBL_RECT_PX: [f32; 4] = [226.0, 48.0, 272.0, 84.0];
const HOST_DEC_RECT_PX: [f32; 4] = [278.0, 48.0, 320.0, 84.0];
const HOST_COUNT_RECT_PX: [f32; 4] = [326.0, 48.0, 370.0, 84.0];
const HOST_INC_RECT_PX: [f32; 4] = [376.0, 48.0, 418.0, 84.0];
const SUBCARD_HINT_RECT_PX: [f32; 4] = [18.0, 94.0, SUBCARD_W_PX - 18.0, 122.0];
const SUBCARD_CTA_RECT_PX: [f32; 4] = [18.0, 134.0, SUBCARD_W_PX - 18.0, 186.0];

const JOIN_INPUT_RECT_PX: [f32; 4] = [18.0, 48.0, 322.0, 84.0];
const JOIN_PASTE_RECT_PX: [f32; 4] = [330.0, 48.0, 418.0, 84.0];

const LAN_WELL_RECT_PX: [f32; 4] = [PAD_X_PX, 348.0, CARD_W_PX - PAD_X_PX, 528.0];
const LAN_TITLE_RECT_PX: [f32; 4] = [38.0, 10.0, 720.0, 38.0];
const LAN_REFRESH_RECT_PX: [f32; 4] = [748.0, 8.0, INNER_W_PX - 16.0, 38.0];
const LAN_EMPTY_RECT_PX: [f32; 4] = [16.0, 62.0, INNER_W_PX - 16.0, 146.0];
const LAN_ROW_Y0_PX: f32 = 46.0;
const LAN_ROW_H_PX: f32 = 38.0;
const LAN_ROW_GAP_PX: f32 = 6.0;
const LAN_ROW_TEXT_RECT_PX: [f32; 4] = [38.0, 2.0, 730.0, 36.0];
const LAN_ROW_JOIN_RECT_PX: [f32; 4] = [742.0, 4.0, 850.0, 34.0];

// Connected / Hosting view rects (inside card).
const CONN_HDR_RECT_PX: [f32; 4] = [PAD_X_PX, 62.0, CARD_W_PX - PAD_X_PX, 144.0];
const CONN_STATUS_RECT_PX: [f32; 4] = [44.0, 8.0, 520.0, 32.0];
const CONN_LAN_RECT_PX: [f32; 4] = [530.0, 8.0, INNER_W_PX - 18.0, 32.0];
const CONN_CODE_BOX_RECT_PX: [f32; 4] = [18.0, 38.0, 704.0, 74.0];
const CONN_COPY_BTN_RECT_PX: [f32; 4] = [716.0, 38.0, INNER_W_PX - 18.0, 74.0];

const ROSTER_WELL_RECT_PX: [f32; 4] = [PAD_X_PX, 156.0, CARD_W_PX - PAD_X_PX, 464.0];
const ROSTER_TITLE_RECT_PX: [f32; 4] = [38.0, 6.0, INNER_W_PX - 16.0, 26.0];
const ROSTER_ROW_Y0_PX: f32 = 30.0;
const ROSTER_ROW_H_PX: f32 = 30.0;
const ROSTER_ROW_GAP_PX: f32 = 4.0;
const ROSTER_SWATCH_RECT_PX: [f32; 4] = [12.0, 6.0, 30.0, 24.0];
const ROSTER_STATUS_ICON_RECT_PX: [f32; 4] = [34.0, 7.0, 50.0, 23.0];
const ROSTER_NAME_RECT_PX: [f32; 4] = [56.0, 2.0, 370.0, 28.0];
const ROSTER_LANDMARK_RECT_PX: [f32; 4] = [378.0, 2.0, 580.0, 28.0];
const ROSTER_PING_RECT_PX: [f32; 4] = [588.0, 2.0, 672.0, 28.0];
const ROSTER_WARP_RECT_PX: [f32; 4] = [680.0, 3.0, 768.0, 27.0];
const ROSTER_KICK_RECT_PX: [f32; 4] = [776.0, 3.0, 856.0, 27.0];

const CONN_RESUME_RECT_PX: [f32; 4] = [PAD_X_PX, 476.0, 460.0, 528.0];
const CONN_DISCONNECT_RECT_PX: [f32; 4] = [480.0, 476.0, CARD_W_PX - PAD_X_PX, 528.0];

#[inline]
const fn lan_row_rect_px(idx: usize) -> [f32; 4] {
    let y0 = LAN_ROW_Y0_PX + idx as f32 * (LAN_ROW_H_PX + LAN_ROW_GAP_PX);
    [16.0, y0, INNER_W_PX - 16.0, y0 + LAN_ROW_H_PX]
}

#[inline]
const fn roster_row_rect_px(idx: usize) -> [f32; 4] {
    let y0 = ROSTER_ROW_Y0_PX + idx as f32 * (ROSTER_ROW_H_PX + ROSTER_ROW_GAP_PX);
    [16.0, y0, INNER_W_PX - 16.0, y0 + ROSTER_ROW_H_PX]
}

/// Internal UI action emitted by [`MultiplayerOverlay`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiplayerAction {
    Back,
    Resume,
    Host {
        port: u16,
        max_players: u8,
        player_name: String,
        color_idx: u8,
    },
    Join {
        target: String,
        player_name: String,
        color_idx: u8,
    },
    Disconnect,
    TeleportToPeer(u16),
    KickPeer(u16),
    CopyJoinCode(String),
    RefreshLanDiscovery,
    UpdatePlayerProfile {
        name: String,
        color_idx: u8,
    },
}

struct LanRowNodes {
    panel: Gd<Panel>,
    status_icon: Gd<TextureRect>,
    label: Gd<Label>,
    join_btn: Gd<Button>,
    target: String,
    compatible: bool,
    prev_join: bool,
}

struct RosterRowNodes {
    panel: Gd<Panel>,
    swatch: Gd<ColorRect>,
    status_icon: Gd<TextureRect>,
    name_label: Gd<Label>,
    landmark_label: Gd<Label>,
    ping_label: Gd<Label>,
    warp_btn: Gd<Button>,
    kick_btn: Gd<Button>,
    peer_id: u16,
    prev_warp: bool,
    prev_kick: bool,
}

/// Multiplayer Lobby modal overlay mounted on `GameMenuLayer`.
pub struct MultiplayerOverlay {
    root: Gd<Control>,
    card: Gd<Panel>,
    version_label: Gd<Label>,
    back_btn: Gd<Button>,
    disconnected_root: Gd<Control>,
    connected_root: Gd<Control>,
    // Profile bar
    name_input: Gd<LineEdit>,
    profile_swatch: Gd<ColorRect>,
    color_cycle_btn: Gd<Button>,
    // Host card
    port_input: Gd<LineEdit>,
    max_dec_btn: Gd<Button>,
    max_count_label: Gd<Label>,
    max_inc_btn: Gd<Button>,
    host_start_btn: Gd<Button>,
    // Join card
    join_input: Gd<LineEdit>,
    paste_btn: Gd<Button>,
    join_start_btn: Gd<Button>,
    join_submitted: Rc<Cell<bool>>,
    // LAN discovery list
    lan_title_label: Gd<Label>,
    lan_refresh_btn: Gd<Button>,
    lan_empty_label: Gd<Label>,
    lan_rows: [LanRowNodes; LAN_ROW_COUNT],
    // Connected header & footer
    conn_status_icon: Gd<TextureRect>,
    conn_status_label: Gd<Label>,
    conn_lan_label: Gd<Label>,
    conn_code_label: Gd<Label>,
    copy_code_btn: Gd<Button>,
    resume_btn: Gd<Button>,
    disconnect_btn: Gd<Button>,
    // Live roster
    roster_rows: [RosterRowNodes; ROSTER_ROW_COUNT],
    // Footer toast / legend
    toast_label: Gd<Label>,
    legend_label: Gd<Label>,
    // State
    visible: bool,
    local_name: String,
    local_color_idx: u8,
    max_players: u8,
    last_name_focused: bool,
    snapshot: MultiplayerMenuSnapshot,
    snapshot_dirty: bool,
    profile_dirty: bool,
    status_message: String,
    status_dirty: bool,
    last_seen_error: String,
    last_device: Option<InputDeviceKind>,
    last_family: Option<ControllerFamily>,
    last_kbd_y_offset_px: f32,
    // Button edge states
    prev_back: bool,
    prev_color: bool,
    prev_dec: bool,
    prev_inc: bool,
    prev_host: bool,
    prev_paste: bool,
    prev_join: bool,
    prev_lan_refresh: bool,
    prev_copy: bool,
    prev_resume: bool,
    prev_disconnect: bool,
    scratch: String,
}

fn style_line_edit(edit: &mut Gd<LineEdit>) {
    edit.set_focus_mode(FocusMode::ALL);
    if let Some(font) = load_ui_font_semibold() {
        edit.add_theme_font_override("font", &font);
    }
    edit.add_theme_font_size_override("font_size", FONT_BODY_PX);
    edit.add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
    edit.add_theme_color_override("font_placeholder_color", rgb(COCOA_MUTED_RGB));
    edit.add_theme_color_override("caret_color", rgb(ESPRESSO_INK_RGB));
    edit.add_theme_stylebox_override(
        "normal",
        &make_box_style(
            rgb(CARD_INNER_RGB),
            rgb(CARAMEL_BORDER_RGB),
            BORDER_STANDARD_PX,
            RADIUS_SLOT_PX,
            8.0,
        ),
    );
    edit.add_theme_stylebox_override(
        "focus",
        &make_box_style(
            rgb(CARD_INNER_RGB),
            rgb(GOLD_RGB),
            BORDER_FOCUS_PX,
            RADIUS_SLOT_PX,
            8.0,
        ),
    );
}

fn make_pill_button(
    name: &str,
    text: &str,
    font_size: i32,
    normal: &Gd<StyleBox>,
    hover: &Gd<StyleBox>,
    common: &CommonButtonStyles,
    text_color: Color,
    warm_outline: bool,
) -> Gd<Button> {
    let mut btn = make_action_button(
        text,
        font_size,
        normal,
        hover,
        &common.tab_focus,
        &common.action_pressed,
        &common.disabled_btn,
        text_color,
        warm_outline,
    );
    btn.set_name(name);
    btn.set_focus_mode(FocusMode::NONE);
    btn
}

fn build_subcard(
    rect: [f32; 4],
    title_text: &str,
    title_color: Color,
    icon: StickerIcon,
) -> Gd<Panel> {
    let mut card = Panel::new_alloc();
    set_control_rect(&mut card, rect);
    card.add_theme_stylebox_override(
        "panel",
        &make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::RoundedCard, 0.0),
    );
    let icon_rect = make_sticker_icon_rect(
        icon,
        Vector2::new(16.0, 14.0),
        Vector2::new(22.0, 22.0),
    );
    card.add_child(&icon_rect);
    let mut title = make_bold_label(title_text, FONT_EMPHASIS_PX, title_color);
    set_control_rect(&mut title, SUBCARD_TITLE_RECT_PX);
    title.set_vertical_alignment(VerticalAlignment::CENTER);
    card.add_child(&title);
    card
}

impl MultiplayerOverlay {
    /// Builds the Multiplayer Lobby modal once and mounts it under `layer`.
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let common = CommonButtonStyles::new(2.0);
        let lime_sb = make_puffy_stylebox(PALETTE_LIME, PuffyShape::CompactPill, 2.0);
        let teal_sb = make_puffy_stylebox(PALETTE_TEAL, PuffyShape::CompactPill, 2.0);
        let purple_sb = make_puffy_stylebox(PALETTE_PURPLE, PuffyShape::CompactPill, 2.0);
        let gold_sb = make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 2.0);
        let berry_sb = make_puffy_stylebox(PALETTE_BERRY, PuffyShape::CompactPill, 2.0);
        let combo_sb = make_puffy_stylebox(PALETTE_COMBO, PuffyShape::CompactPill, 2.0);
        let cream_sb = make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, 2.0);
        let cream_hi_sb = make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::SlimPill, 2.0);
        let row_sb = make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::SlimPill, 0.0);

        let mut root = Control::new_alloc();
        root.set_name("MultiplayerRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::STOP);
        root.set_visible(false);

        let mut scrim = ColorRect::new_alloc();
        scrim.set_anchors_preset(LayoutPreset::FULL_RECT);
        scrim.set_color(rgba(MODAL_DIM_RGB, MODAL_DIM_ALPHA));
        scrim.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&scrim);

        let mut card = Panel::new_alloc();
        card.set_name("MultiplayerCard");
        set_anchored_rect(
            &mut card,
            [CARD_X_PX, CARD_Y_PX, CARD_X_PX + CARD_W_PX, CARD_Y_PX + CARD_H_PX],
            UiAnchor::Center,
        );
        card.add_theme_stylebox_override("panel", &make_modal_board_style());

        add_modal_header_ribbon(&mut card, CARD_W_PX, 50.0);
        let icon = make_sticker_icon_rect(
            StickerIcon::MenuMultiplayer,
            Vector2::new(PAD_X_PX, 17.0),
            Vector2::new(28.0, 28.0),
        );
        card.add_child(&icon);

        let mut title = make_bold_label("MULTIPLAYER", FONT_TITLE_MD_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(&mut title, HEADER_TITLE_RECT_PX);
        title.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&title);

        let mut version_label = make_bold_label("", FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
        version_label.set_name("MpVersionLabel");
        set_control_rect(&mut version_label, HEADER_VERSION_RECT_PX);
        version_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        version_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&version_label);

        let mut back_btn = make_action_button(
            "BACK",
            FONT_BODY_PX,
            &common.close_normal,
            &common.close_hover,
            &common.close_focus,
            &common.close_pressed,
            &common.disabled_btn,
            Color::WHITE,
            true,
        );
        back_btn.set_name("MpBackBtn");
        back_btn.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut back_btn, HEADER_BACK_RECT_PX);
        attach_button_icon(&mut back_btn, StickerIcon::MenuBackArrow, 18.0, 10.0);
        card.add_child(&back_btn);

        // --- Disconnected View ---
        let mut disconnected_root = Control::new_alloc();
        disconnected_root.set_name("MpDisconnectedView");
        disconnected_root.set_anchors_preset(LayoutPreset::FULL_RECT);
        disconnected_root.set_mouse_filter(MouseFilter::IGNORE);

        let mut profile_bar = Panel::new_alloc();
        set_control_rect(&mut profile_bar, PROFILE_BAR_RECT_PX);
        profile_bar.add_theme_stylebox_override(
            "panel",
            &make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::RoundedCard, 0.0),
        );
        let prof_icon = make_sticker_icon_rect(
            StickerIcon::MenuMultiplayer,
            Vector2::new(14.0, 18.0),
            Vector2::new(20.0, 20.0),
        );
        profile_bar.add_child(&prof_icon);
        let mut prof_lbl = make_bold_label("FERRET PROFILE", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut prof_lbl, PROFILE_LABEL_RECT_PX);
        prof_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        profile_bar.add_child(&prof_lbl);

        let mut name_input = LineEdit::new_alloc();
        name_input.set_name("MpPlayerNameInput");
        name_input.set_placeholder("Your ferret name");
        name_input.set_max_length(MAX_NAME_LEN);
        name_input.set_text("Ferret");
        style_line_edit(&mut name_input);
        set_control_rect(&mut name_input, PROFILE_NAME_RECT_PX);
        profile_bar.add_child(&name_input);

        let mut profile_swatch = ColorRect::new_alloc();
        profile_swatch.set_mouse_filter(MouseFilter::IGNORE);
        profile_swatch.set_color(rgb(MP_ACCENT_RGB[0]));
        set_control_rect(&mut profile_swatch, PROFILE_SWATCH_RECT_PX);
        profile_bar.add_child(&profile_swatch);

        let mut color_cycle_btn = make_pill_button(
            "MpColorCycleBtn",
            "COLOR 1/8",
            FONT_SMALL_PX,
            &cream_sb,
            &cream_hi_sb,
            &common,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        set_control_rect(&mut color_cycle_btn, PROFILE_COLOR_BTN_RECT_PX);
        attach_button_icon(&mut color_cycle_btn, StickerIcon::SlotFur, 18.0, 10.0);
        profile_bar.add_child(&color_cycle_btn);
        disconnected_root.add_child(&profile_bar);

        // HOST A GAME card
        let mut host_card = build_subcard(
            HOST_CARD_RECT_PX,
            "HOST A GAME",
            rgb(TEAL_INK_RGB),
            StickerIcon::MenuSignal,
        );
        let mut port_lbl = make_bold_label("PORT", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut port_lbl, HOST_PORT_LBL_RECT_PX);
        port_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        host_card.add_child(&port_lbl);

        let mut port_input = LineEdit::new_alloc();
        port_input.set_name("MpHostPortInput");
        port_input.set_text(DEFAULT_PORT_STR);
        port_input.set_max_length(5);
        style_line_edit(&mut port_input);
        set_control_rect(&mut port_input, HOST_PORT_INPUT_RECT_PX);
        host_card.add_child(&port_input);

        let mut max_lbl = make_bold_label("MAX", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut max_lbl, HOST_MAX_LBL_RECT_PX);
        max_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        max_lbl.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        host_card.add_child(&max_lbl);

        let mut max_dec_btn = make_pill_button(
            "MpMaxPlayersDecBtn",
            "-",
            FONT_EMPHASIS_PX,
            &cream_sb,
            &cream_hi_sb,
            &common,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        set_control_rect(&mut max_dec_btn, HOST_DEC_RECT_PX);
        host_card.add_child(&max_dec_btn);

        let mut max_count_label = make_bold_label("8", FONT_EMPHASIS_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(&mut max_count_label, HOST_COUNT_RECT_PX);
        max_count_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        max_count_label.set_vertical_alignment(VerticalAlignment::CENTER);
        host_card.add_child(&max_count_label);

        let mut max_inc_btn = make_pill_button(
            "MpMaxPlayersIncBtn",
            "+",
            FONT_EMPHASIS_PX,
            &cream_sb,
            &cream_hi_sb,
            &common,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        set_control_rect(&mut max_inc_btn, HOST_INC_RECT_PX);
        host_card.add_child(&max_inc_btn);

        let mut host_hint = make_label(
            "Shares a join code & LAN beacon for friends.",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut host_hint, SUBCARD_HINT_RECT_PX);
        host_hint.set_vertical_alignment(VerticalAlignment::CENTER);
        host_card.add_child(&host_hint);

        let mut host_start_btn = make_pill_button(
            "MpHostStartBtn",
            "START HOSTING",
            FONT_SUBHEAD_PX,
            &lime_sb,
            &gold_sb,
            &common,
            Color::WHITE,
            true,
        );
        set_control_rect(&mut host_start_btn, SUBCARD_CTA_RECT_PX);
        attach_button_icon(&mut host_start_btn, StickerIcon::MenuSignal, 24.0, 18.0);
        host_card.add_child(&host_start_btn);
        disconnected_root.add_child(&host_card);

        // JOIN A FRIEND card
        let mut join_card = build_subcard(
            JOIN_CARD_RECT_PX,
            "JOIN A FRIEND",
            rgb(GOLD_INK_RGB),
            StickerIcon::MenuPlay,
        );
        let mut join_input = LineEdit::new_alloc();
        join_input.set_name("MpJoinTargetInput");
        join_input.set_placeholder("FRIZ-XXXX-XXXX-XXXX or IP:Port");
        join_input.set_max_length(64);
        style_line_edit(&mut join_input);
        set_control_rect(&mut join_input, JOIN_INPUT_RECT_PX);
        join_card.add_child(&join_input);

        let join_submitted = Rc::new(Cell::new(false));
        let submitted_flag = Rc::clone(&join_submitted);
        join_input
            .signals()
            .text_submitted()
            .connect(move |_| submitted_flag.set(true));

        let mut paste_btn = make_pill_button(
            "MpPasteBtn",
            "PASTE",
            FONT_SMALL_PX,
            &cream_sb,
            &cream_hi_sb,
            &common,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        set_control_rect(&mut paste_btn, JOIN_PASTE_RECT_PX);
        attach_button_icon(&mut paste_btn, StickerIcon::MenuCopy, 16.0, 6.0);
        join_card.add_child(&paste_btn);

        let mut join_hint = make_label(
            "Paste a friend's join code or press Enter to connect.",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut join_hint, SUBCARD_HINT_RECT_PX);
        join_hint.set_vertical_alignment(VerticalAlignment::CENTER);
        join_card.add_child(&join_hint);

        let mut join_start_btn = make_pill_button(
            "MpJoinStartBtn",
            "JOIN",
            FONT_SUBHEAD_PX,
            &teal_sb,
            &gold_sb,
            &common,
            Color::WHITE,
            true,
        );
        set_control_rect(&mut join_start_btn, SUBCARD_CTA_RECT_PX);
        attach_button_icon(&mut join_start_btn, StickerIcon::MenuPlay, 24.0, 18.0);
        join_card.add_child(&join_start_btn);
        disconnected_root.add_child(&join_card);

        // NEARBY LAN GAMES list
        let mut lan_well = Panel::new_alloc();
        set_control_rect(&mut lan_well, LAN_WELL_RECT_PX);
        lan_well.add_theme_stylebox_override("panel", &make_recessed_well_style());
        let lan_icon = make_sticker_icon_rect(
            StickerIcon::MenuSignal,
            Vector2::new(14.0, 15.0),
            Vector2::new(18.0, 18.0),
        );
        lan_well.add_child(&lan_icon);
        let mut lan_title_label =
            make_bold_label("NEARBY LAN GAMES", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut lan_title_label, LAN_TITLE_RECT_PX);
        lan_title_label.set_vertical_alignment(VerticalAlignment::CENTER);
        lan_well.add_child(&lan_title_label);

        let mut lan_refresh_btn = make_pill_button(
            "MpLanRefreshBtn",
            "REFRESH",
            FONT_SMALL_PX,
            &cream_sb,
            &cream_hi_sb,
            &common,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        set_control_rect(&mut lan_refresh_btn, LAN_REFRESH_RECT_PX);
        attach_button_icon(&mut lan_refresh_btn, StickerIcon::MenuRefresh, 16.0, 8.0);
        lan_well.add_child(&lan_refresh_btn);

        let mut lan_empty_label = make_label(
            "No LAN games detected yet. Click Refresh or paste a join code above.",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut lan_empty_label, LAN_EMPTY_RECT_PX);
        lan_empty_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        lan_empty_label.set_vertical_alignment(VerticalAlignment::CENTER);
        lan_well.add_child(&lan_empty_label);

        let lan_rows: [LanRowNodes; LAN_ROW_COUNT] = std::array::from_fn(|i| {
            let mut panel = Panel::new_alloc();
            panel.set_visible(false);
            set_control_rect(&mut panel, lan_row_rect_px(i));
            panel.add_theme_stylebox_override("panel", &row_sb);

            let status_icon = make_sticker_icon_rect(
                StickerIcon::MenuSignal,
                Vector2::new(14.0, (LAN_ROW_H_PX - 18.0) * 0.5),
                Vector2::new(18.0, 18.0),
            );
            panel.add_child(&status_icon);

            let mut label = make_bold_label("", FONT_SMALL_PX, rgb(ESPRESSO_INK_RGB));
            set_control_rect(&mut label, LAN_ROW_TEXT_RECT_PX);
            label.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&label);

            let mut join_btn = make_pill_button(
                &format!("MpLanJoinBtn{i}"),
                "JOIN",
                FONT_SMALL_PX,
                &teal_sb,
                &gold_sb,
                &common,
                Color::WHITE,
                true,
            );
            set_control_rect(&mut join_btn, LAN_ROW_JOIN_RECT_PX);
            attach_button_icon(&mut join_btn, StickerIcon::MenuPlay, 16.0, 6.0);
            panel.add_child(&join_btn);
            lan_well.add_child(&panel);

            LanRowNodes {
                panel,
                status_icon,
                label,
                join_btn,
                target: String::new(),
                compatible: true,
                prev_join: false,
            }
        });
        disconnected_root.add_child(&lan_well);
        card.add_child(&disconnected_root);

        // --- Connected / Hosting View ---
        let mut connected_root = Control::new_alloc();
        connected_root.set_name("MpConnectedView");
        connected_root.set_anchors_preset(LayoutPreset::FULL_RECT);
        connected_root.set_mouse_filter(MouseFilter::IGNORE);
        connected_root.set_visible(false);

        let mut hdr_card = Panel::new_alloc();
        set_control_rect(&mut hdr_card, CONN_HDR_RECT_PX);
        hdr_card.add_theme_stylebox_override(
            "panel",
            &make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::RoundedCard, 0.0),
        );
        let conn_status_icon = make_sticker_icon_rect(
            StickerIcon::MenuSignal,
            Vector2::new(18.0, 10.0),
            Vector2::new(20.0, 20.0),
        );
        hdr_card.add_child(&conn_status_icon);
        let mut conn_status_label =
            make_bold_label("HOSTING", FONT_SUBHEAD_PX, rgb(TEAL_INK_RGB));
        set_control_rect(&mut conn_status_label, CONN_STATUS_RECT_PX);
        conn_status_label.set_vertical_alignment(VerticalAlignment::CENTER);
        hdr_card.add_child(&conn_status_label);

        let mut conn_lan_label = make_label("", FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut conn_lan_label, CONN_LAN_RECT_PX);
        conn_lan_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        conn_lan_label.set_vertical_alignment(VerticalAlignment::CENTER);
        hdr_card.add_child(&conn_lan_label);

        let mut code_box = Panel::new_alloc();
        code_box.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut code_box, CONN_CODE_BOX_RECT_PX);
        code_box.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                rgb(CARD_WELL_RGB),
                rgb(CARAMEL_BORDER_RGB),
                BORDER_HAIRLINE_PX,
                RADIUS_SLOT_PX,
                0.0,
            ),
        );
        let mut conn_code_label =
            make_bold_label("—", FONT_EMPHASIS_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(
            &mut conn_code_label,
            [
                12.0,
                0.0,
                CONN_CODE_BOX_RECT_PX[2] - CONN_CODE_BOX_RECT_PX[0] - 12.0,
                CONN_CODE_BOX_RECT_PX[3] - CONN_CODE_BOX_RECT_PX[1],
            ],
        );
        conn_code_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        conn_code_label.set_vertical_alignment(VerticalAlignment::CENTER);
        if let Some(font) = load_ui_font_bold() {
            conn_code_label.add_theme_font_override("font", &font);
        }
        code_box.add_child(&conn_code_label);
        hdr_card.add_child(&code_box);

        let mut copy_code_btn = make_pill_button(
            "MpCopyCodeBtn",
            "COPY CODE",
            FONT_SMALL_PX,
            &purple_sb,
            &gold_sb,
            &common,
            Color::WHITE,
            true,
        );
        set_control_rect(&mut copy_code_btn, CONN_COPY_BTN_RECT_PX);
        attach_button_icon(&mut copy_code_btn, StickerIcon::MenuCopy, 18.0, 10.0);
        hdr_card.add_child(&copy_code_btn);
        connected_root.add_child(&hdr_card);

        let mut roster_well = Panel::new_alloc();
        set_control_rect(&mut roster_well, ROSTER_WELL_RECT_PX);
        roster_well.add_theme_stylebox_override("panel", &make_recessed_well_style());
        let roster_icon = make_sticker_icon_rect(
            StickerIcon::MenuMultiplayer,
            Vector2::new(16.0, 8.0),
            Vector2::new(16.0, 16.0),
        );
        roster_well.add_child(&roster_icon);
        let mut roster_title = make_bold_label("ROSTER", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut roster_title, ROSTER_TITLE_RECT_PX);
        roster_title.set_vertical_alignment(VerticalAlignment::CENTER);
        roster_well.add_child(&roster_title);

        let roster_rows: [RosterRowNodes; ROSTER_ROW_COUNT] = std::array::from_fn(|i| {
            let mut panel = Panel::new_alloc();
            panel.set_visible(false);
            set_control_rect(&mut panel, roster_row_rect_px(i));
            panel.add_theme_stylebox_override("panel", &row_sb);

            let mut swatch = ColorRect::new_alloc();
            swatch.set_mouse_filter(MouseFilter::IGNORE);
            set_control_rect(&mut swatch, ROSTER_SWATCH_RECT_PX);
            panel.add_child(&swatch);

            let status_icon = make_sticker_icon_rect(
                StickerIcon::MenuSignal,
                Vector2::new(ROSTER_STATUS_ICON_RECT_PX[0], ROSTER_STATUS_ICON_RECT_PX[1]),
                Vector2::new(
                    ROSTER_STATUS_ICON_RECT_PX[2] - ROSTER_STATUS_ICON_RECT_PX[0],
                    ROSTER_STATUS_ICON_RECT_PX[3] - ROSTER_STATUS_ICON_RECT_PX[1],
                ),
            );
            panel.add_child(&status_icon);

            let mut name_label = make_bold_label("", FONT_SMALL_PX, rgb(ESPRESSO_INK_RGB));
            set_control_rect(&mut name_label, ROSTER_NAME_RECT_PX);
            name_label.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&name_label);

            let mut landmark_label = make_label("", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
            set_control_rect(&mut landmark_label, ROSTER_LANDMARK_RECT_PX);
            landmark_label.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&landmark_label);

            let mut ping_label = make_bold_label("", FONT_CAPTION_PX, rgb(TEAL_INK_RGB));
            set_control_rect(&mut ping_label, ROSTER_PING_RECT_PX);
            ping_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
            ping_label.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&ping_label);

            let mut warp_btn = make_pill_button(
                &format!("MpWarpBtn{i}"),
                "WARP",
                FONT_CAPTION_PX,
                &teal_sb,
                &gold_sb,
                &common,
                Color::WHITE,
                true,
            );
            set_control_rect(&mut warp_btn, ROSTER_WARP_RECT_PX);
            attach_button_icon(&mut warp_btn, StickerIcon::CompassGo, 14.0, 6.0);
            warp_btn.set_visible(false);
            panel.add_child(&warp_btn);

            let mut kick_btn = make_pill_button(
                &format!("MpKickBtn{i}"),
                "KICK",
                FONT_CAPTION_PX,
                &berry_sb,
                &combo_sb,
                &common,
                Color::WHITE,
                true,
            );
            set_control_rect(&mut kick_btn, ROSTER_KICK_RECT_PX);
            attach_button_icon(&mut kick_btn, StickerIcon::CancelCross, 14.0, 6.0);
            kick_btn.set_visible(false);
            panel.add_child(&kick_btn);

            roster_well.add_child(&panel);
            RosterRowNodes {
                panel,
                swatch,
                status_icon,
                name_label,
                landmark_label,
                ping_label,
                warp_btn,
                kick_btn,
                peer_id: 0,
                prev_warp: false,
                prev_kick: false,
            }
        });
        connected_root.add_child(&roster_well);

        let mut resume_btn = make_pill_button(
            "MpResumeBtn",
            "PLAY",
            FONT_SUBHEAD_PX,
            &lime_sb,
            &gold_sb,
            &common,
            Color::WHITE,
            true,
        );
        set_control_rect(&mut resume_btn, CONN_RESUME_RECT_PX);
        attach_button_icon(&mut resume_btn, StickerIcon::MenuPlay, 24.0, 18.0);
        connected_root.add_child(&resume_btn);

        let mut disconnect_btn = make_pill_button(
            "MpDisconnectBtn",
            "DISCONNECT",
            FONT_SUBHEAD_PX,
            &berry_sb,
            &combo_sb,
            &common,
            Color::WHITE,
            true,
        );
        set_control_rect(&mut disconnect_btn, CONN_DISCONNECT_RECT_PX);
        attach_button_icon(&mut disconnect_btn, StickerIcon::CancelCross, 24.0, 18.0);
        connected_root.add_child(&disconnect_btn);

        card.add_child(&connected_root);

        // --- Always-visible Toast & Legend ---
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
            "Host a session or join a friend with a code.",
            FONT_BODY_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(
            &mut toast_label,
            [34.0, 0.0, INNER_W_PX - 12.0, toast_h],
        );
        toast_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        toast_label.set_vertical_alignment(VerticalAlignment::CENTER);
        toast_panel.add_child(&toast_label);
        card.add_child(&toast_panel);

        let mut legend_label = make_label(
            "Click any field to type • [Esc] Release Focus / Back",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut legend_label, LEGEND_RECT_PX);
        legend_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        legend_label.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&legend_label);

        root.add_child(&card);
        layer.add_child(&root);

        let _ = GOLD_BRIGHT_RGB;
        Self {
            root,
            card,
            version_label,
            back_btn,
            disconnected_root,
            connected_root,
            name_input,
            profile_swatch,
            color_cycle_btn,
            port_input,
            max_dec_btn,
            max_count_label,
            max_inc_btn,
            host_start_btn,
            join_input,
            paste_btn,
            join_start_btn,
            join_submitted,
            lan_title_label,
            lan_refresh_btn,
            lan_empty_label,
            lan_rows,
            conn_status_icon,
            conn_status_label,
            conn_lan_label,
            conn_code_label,
            copy_code_btn,
            resume_btn,
            disconnect_btn,
            roster_rows,
            toast_label,
            legend_label,
            visible: false,
            local_name: String::from("Ferret"),
            local_color_idx: 0,
            max_players: MAX_MAX_PLAYERS,
            last_name_focused: false,
            snapshot: MultiplayerMenuSnapshot::default(),
            snapshot_dirty: true,
            profile_dirty: true,
            status_message: String::from("Host a session or join a friend with a code."),
            status_dirty: true,
            last_seen_error: String::new(),
            last_device: None,
            last_family: None,
            last_kbd_y_offset_px: 0.0,
            prev_back: false,
            prev_color: false,
            prev_dec: false,
            prev_inc: false,
            prev_host: false,
            prev_paste: false,
            prev_join: false,
            prev_lan_refresh: false,
            prev_copy: false,
            prev_resume: false,
            prev_disconnect: false,
            scratch: String::with_capacity(128),
        }
    }

    /// Shows or hides the Multiplayer Lobby overlay and resets edge-poll states cleanly.
    pub fn set_visible(&mut self, visible: bool) {
        if !self.root.is_instance_valid() {
            self.visible = false;
            return;
        }
        self.visible = visible;
        self.root.set_visible(visible);
        self.reset_button_edges();
        self.join_submitted.set(false);
        self.last_name_focused = false;
        if visible {
            self.snapshot_dirty = true;
            self.profile_dirty = true;
            self.status_dirty = true;
            self.last_device = None;
        } else {
            self.release_any_text_focus();
            self.apply_card_y_offset(0.0);
        }
    }

    /// Updates the local profile name and swatch color shown in the lobby profile bar.
    pub fn set_profile(&mut self, name: &str, color_idx: u8) {
        let clamped_idx = color_idx % MP_ACCENT_RGB.len() as u8;
        if self.local_name != name {
            self.local_name.clear();
            self.local_name.push_str(name);
            if self.name_input.is_instance_valid() && !self.name_input.has_focus() {
                self.name_input.set_text(name);
            }
        }
        if self.local_color_idx != clamped_idx {
            self.local_color_idx = clamped_idx;
            self.profile_dirty = true;
        }
    }

    /// Pushes a fresh pure-Rust lobby/session snapshot into the overlay (dirty-checked).
    pub fn set_snapshot(&mut self, snap: &MultiplayerMenuSnapshot) {
        if &self.snapshot != snap {
            self.snapshot = snap.clone();
            if snap.max_players >= MIN_MAX_PLAYERS && snap.max_players <= MAX_MAX_PLAYERS {
                self.max_players = snap.max_players;
            }
            if !snap.local_name.is_empty() && !self.name_input.has_focus() {
                self.local_name.clear();
                self.local_name.push_str(&snap.local_name);
                if self.name_input.is_instance_valid() {
                    self.name_input.set_text(&snap.local_name);
                }
            }
            self.local_color_idx = snap.local_color_idx % MP_ACCENT_RGB.len() as u8;
            self.snapshot_dirty = true;
            self.profile_dirty = true;
        }
    }

    /// Updates the status toast shown along the bottom of the Multiplayer card.
    pub fn set_status_message(&mut self, msg: &str) {
        self.status_message.clear();
        self.status_message.push_str(msg);
        self.status_dirty = true;
    }

    /// Returns `true` when any `LineEdit` inside the modal currently holds keyboard focus.
    pub fn is_text_input_focused(&self) -> bool {
        if !self.visible {
            return false;
        }
        (self.name_input.is_instance_valid() && self.name_input.has_focus())
            || (self.port_input.is_instance_valid() && self.port_input.has_focus())
            || (self.join_input.is_instance_valid() && self.join_input.has_focus())
    }

    /// Handles discrete keyboard/gamepad navigation pulses while protecting active `LineEdit` focus.
    pub fn handle_nav(&mut self, nav: &UiNavState) -> Option<MultiplayerAction> {
        if !self.visible {
            return None;
        }
        if self.is_text_input_focused() {
            if nav.cancel {
                self.release_any_text_focus();
            }
            return None;
        }
        if nav.cancel {
            return Some(MultiplayerAction::Back);
        }
        None
    }

    /// Polls buttons, `LineEdit` submit signals, and refreshes dirty UI labels/rows.
    pub fn poll_and_refresh(
        &mut self,
        input: &InputManager,
        from_main_menu: bool,
    ) -> Option<MultiplayerAction> {
        if !self.visible || !self.root.is_instance_valid() {
            return None;
        }

        let action = self.poll_actions();
        self.update_keyboard_offset();

        let device = input.active_device();
        let fam = input.resolved_family();
        if self.last_device != Some(device) || self.last_family != Some(fam) {
            self.last_device = Some(device);
            self.last_family = Some(fam);
            self.scratch.clear();
            match device {
                InputDeviceKind::Gamepad => {
                    let _ = write!(self.scratch, "[{}] Back", fam.ui_cancel_label());
                }
                InputDeviceKind::KeyboardMouse => self.scratch.push_str("[Esc] Back"),
                InputDeviceKind::Touch => self.scratch.push_str("Back"),
            }
            self.back_btn.set_text(&self.scratch);

            self.scratch.clear();
            match device {
                InputDeviceKind::Gamepad => {
                    let _ = write!(
                        self.scratch,
                        "[{}] Back • Mouse/Keyboard for text entry",
                        fam.ui_cancel_label()
                    );
                }
                InputDeviceKind::KeyboardMouse => {
                    self.scratch.push_str(
                        "Click any field to type • [Enter] Submit • [Esc] Release Focus / Back",
                    );
                }
                InputDeviceKind::Touch => {
                    self.scratch
                        .push_str("Tap any field to type • Tap Back to return");
                }
            }
            self.legend_label.set_text(&self.scratch);
        }
        if self.profile_dirty {
            self.refresh_profile();
        }
        if self.snapshot_dirty {
            self.refresh_snapshot(from_main_menu);
        }
        if self.status_dirty {
            self.toast_label.set_text(&self.status_message);
            self.status_dirty = false;
        }
        action
    }

    fn poll_actions(&mut self) -> Option<MultiplayerAction> {
        if poll_edge(self.back_btn.is_pressed(), &mut self.prev_back) {
            self.release_any_text_focus();
            return Some(MultiplayerAction::Back);
        }

        let connected = matches!(
            self.snapshot.status,
            MultiplayerSessionStatus::Host | MultiplayerSessionStatus::Client
        );
        if connected {
            self.poll_connected_actions()
        } else {
            self.poll_disconnected_actions()
        }
    }

    fn poll_disconnected_actions(&mut self) -> Option<MultiplayerAction> {
        let name_focused = self.name_input.is_instance_valid() && self.name_input.has_focus();
        if self.last_name_focused && !name_focused {
            let edited = self.current_name_text();
            if edited != self.local_name {
                self.local_name = edited.clone();
                self.last_name_focused = name_focused;
                return Some(MultiplayerAction::UpdatePlayerProfile {
                    name: edited,
                    color_idx: self.local_color_idx,
                });
            }
        }
        self.last_name_focused = name_focused;

        if poll_edge(self.color_cycle_btn.is_pressed(), &mut self.prev_color) {
            self.local_color_idx = (self.local_color_idx + 1) % MP_ACCENT_RGB.len() as u8;
            self.local_name = self.current_name_text();
            self.profile_dirty = true;
            return Some(MultiplayerAction::UpdatePlayerProfile {
                name: self.local_name.clone(),
                color_idx: self.local_color_idx,
            });
        }
        if poll_edge(self.max_dec_btn.is_pressed(), &mut self.prev_dec) {
            self.max_players = self.max_players.saturating_sub(1).max(MIN_MAX_PLAYERS);
            self.profile_dirty = true;
        }
        if poll_edge(self.max_inc_btn.is_pressed(), &mut self.prev_inc) {
            self.max_players = self.max_players.saturating_add(1).min(MAX_MAX_PLAYERS);
            self.profile_dirty = true;
        }
        let connecting = self.snapshot.status == MultiplayerSessionStatus::Connecting;
        if connecting {
            self.prev_host = false;
            self.prev_join = false;
            self.prev_paste = false;
            self.join_submitted.set(false);
            for row in &mut self.lan_rows {
                row.prev_join = false;
            }
        }
        if poll_edge(self.paste_btn.is_pressed(), &mut self.prev_paste) && !connecting {
            let clip = DisplayServer::singleton().clipboard_get().to_string();
            let trimmed = clip.trim();
            if !trimmed.is_empty() {
                self.join_input.set_text(trimmed);
                self.set_status_message("Pasted join target from clipboard.");
            } else {
                self.set_status_message("Clipboard is empty.");
            }
        }
        if poll_edge(
            self.lan_refresh_btn.is_pressed(),
            &mut self.prev_lan_refresh,
        ) {
            return Some(MultiplayerAction::RefreshLanDiscovery);
        }
        if !connecting && poll_edge(self.host_start_btn.is_pressed(), &mut self.prev_host) {
            let port_raw = self.port_input.get_text().to_string();
            let port = match parse_port_strict(&port_raw) {
                Ok(p) => p,
                Err(msg) => {
                    self.set_status_message(&msg);
                    return None;
                }
            };
            let player_name = self.current_name_text();
            self.local_name = player_name.clone();
            self.release_any_text_focus();
            return Some(MultiplayerAction::Host {
                port,
                max_players: self.max_players,
                player_name,
                color_idx: self.local_color_idx,
            });
        }
        let join_clicked = !connecting && poll_edge(self.join_start_btn.is_pressed(), &mut self.prev_join);
        let join_enter = !connecting && self.join_submitted.replace(false);
        if join_clicked || join_enter {
            let target = self.join_input.get_text().to_string().trim().to_string();
            let player_name = self.current_name_text();
            self.local_name = player_name.clone();
            if target.is_empty() {
                self.set_status_message("Enter a join code or host IP:Port first.");
                return None;
            }
            self.release_any_text_focus();
            return Some(MultiplayerAction::Join {
                target,
                player_name,
                color_idx: self.local_color_idx,
            });
        }
        for row in &mut self.lan_rows {
            if connecting || !row.panel.is_visible() || !row.compatible {
                row.prev_join = false;
                continue;
            }
            if poll_edge(row.join_btn.is_pressed(), &mut row.prev_join) && !row.target.is_empty() {
                let target = row.target.clone();
                let player_name = self.current_name_text();
                self.local_name = player_name.clone();
                self.release_any_text_focus();
                return Some(MultiplayerAction::Join {
                    target,
                    player_name,
                    color_idx: self.local_color_idx,
                });
            }
        }
        None
    }

    fn poll_connected_actions(&mut self) -> Option<MultiplayerAction> {
        if poll_edge(self.copy_code_btn.is_pressed(), &mut self.prev_copy) {
            return Some(MultiplayerAction::CopyJoinCode(
                self.snapshot.join_code.clone(),
            ));
        }
        if poll_edge(self.resume_btn.is_pressed(), &mut self.prev_resume) {
            return Some(MultiplayerAction::Resume);
        }
        if poll_edge(self.disconnect_btn.is_pressed(), &mut self.prev_disconnect) {
            return Some(MultiplayerAction::Disconnect);
        }
        for row in &mut self.roster_rows {
            if !row.panel.is_visible() {
                row.prev_warp = false;
                row.prev_kick = false;
                continue;
            }
            if row.warp_btn.is_visible()
                && poll_edge(row.warp_btn.is_pressed(), &mut row.prev_warp)
            {
                return Some(MultiplayerAction::TeleportToPeer(row.peer_id));
            }
            if row.kick_btn.is_visible()
                && poll_edge(row.kick_btn.is_pressed(), &mut row.prev_kick)
            {
                return Some(MultiplayerAction::KickPeer(row.peer_id));
            }
        }
        None
    }

    fn refresh_profile(&mut self) {
        self.profile_dirty = false;
        let idx = (self.local_color_idx as usize) % MP_ACCENT_RGB.len();
        self.profile_swatch.set_color(rgb(MP_ACCENT_RGB[idx]));
        self.scratch.clear();
        let _ = write!(self.scratch, "COLOR {}/{}", idx + 1, MP_ACCENT_RGB.len());
        self.color_cycle_btn.set_text(&self.scratch);
        self.scratch.clear();
        let _ = write!(self.scratch, "{}", self.max_players);
        self.max_count_label.set_text(&self.scratch);
    }

    fn refresh_snapshot(&mut self, from_main_menu: bool) {
        self.snapshot_dirty = false;
        format_version_badge(
            &mut self.scratch,
            &self.snapshot.game_version,
            &self.snapshot.local_platform,
        );
        self.version_label.set_text(&self.scratch);

        let connected = matches!(
            self.snapshot.status,
            MultiplayerSessionStatus::Host | MultiplayerSessionStatus::Client
        );
        self.disconnected_root.set_visible(!connected);
        self.connected_root.set_visible(connected);

        if connected {
            let is_host = self.snapshot.status == MultiplayerSessionStatus::Host;
            if let Some(tex) = make_sticker_texture(if is_host {
                StickerIcon::CrownTop
            } else {
                StickerIcon::MenuSignal
            }) {
                self.conn_status_icon.set_texture(&tex);
            }
            self.scratch.clear();
            if is_host {
                let port = self.snapshot.bound_port.unwrap_or(7777);
                let _ = write!(
                    self.scratch,
                    "HOSTING ON PORT {port} • {}/{}",
                    self.snapshot.roster.len().max(1),
                    self.snapshot.max_players.max(MIN_MAX_PLAYERS)
                );
            } else {
                let _ = write!(
                    self.scratch,
                    "CONNECTED TO {} • {}ms",
                    self.snapshot.host_name, self.snapshot.ping_ms
                );
            }
            self.conn_status_label.set_text(&self.scratch);

            self.scratch.clear();
            if !self.snapshot.lan_addr_str.is_empty() {
                let _ = write!(self.scratch, "LAN: {}", self.snapshot.lan_addr_str);
            }
            self.conn_lan_label.set_text(&self.scratch);

            if self.snapshot.join_code.is_empty() {
                self.conn_code_label.set_text("—");
            } else {
                self.conn_code_label.set_text(&self.snapshot.join_code);
            }

            self.resume_btn
                .set_text(if from_main_menu { "PLAY" } else { "RESUME" });
            self.disconnect_btn
                .set_text(if is_host { "STOP HOST" } else { "DISCONNECT" });

            for (i, row) in self.roster_rows.iter_mut().enumerate() {
                let Some(entry) = self.snapshot.roster.get(i) else {
                    row.panel.set_visible(false);
                    row.peer_id = 0;
                    continue;
                };
                row.panel.set_visible(true);
                row.peer_id = entry.id;
                let c_idx = (entry.color_idx as usize) % MP_ACCENT_RGB.len();
                row.swatch.set_color(rgb(MP_ACCENT_RGB[c_idx]));
                let peer_icon = if entry.is_host {
                    StickerIcon::CrownTop
                } else if entry.is_local {
                    StickerIcon::CheckBadge
                } else {
                    StickerIcon::MenuSignal
                };
                if let Some(tex) = make_sticker_texture(peer_icon) {
                    row.status_icon.set_texture(&tex);
                }

                format_roster_name_text(
                    &mut self.scratch,
                    &entry.name,
                    &entry.platform_tag,
                    entry.is_host,
                    entry.is_local,
                );
                row.name_label.set_text(&self.scratch);
                row.landmark_label.set_text(entry.landmark_name);

                self.scratch.clear();
                if entry.is_local {
                    self.scratch.push_str("LOCAL");
                } else {
                    let _ = write!(self.scratch, "{}ms", entry.ping_ms);
                }
                row.ping_label.set_text(&self.scratch);
                row.warp_btn.set_visible(!entry.is_local);
                row.kick_btn.set_visible(is_host && !entry.is_local);
            }
        } else {
            let connecting = self.snapshot.status == MultiplayerSessionStatus::Connecting;
            self.host_start_btn.set_disabled(connecting);
            self.join_start_btn.set_disabled(connecting);
            self.paste_btn.set_disabled(connecting);
            self.join_start_btn
                .set_text(if connecting { "CONNECTING..." } else { "JOIN" });
            update_button_icon(
                &mut self.join_start_btn,
                if connecting {
                    StickerIcon::MenuRefresh
                } else {
                    StickerIcon::MenuPlay
                },
            );

            let total_lan = self.snapshot.lan_sessions.len();
            let count = total_lan.min(LAN_ROW_COUNT);
            self.scratch.clear();
            if total_lan > LAN_ROW_COUNT {
                let _ = write!(
                    self.scratch,
                    "NEARBY LAN GAMES ({count} OF {total_lan} SHOWN)"
                );
            } else {
                self.scratch.push_str("NEARBY LAN GAMES");
            }
            self.lan_title_label.set_text(&self.scratch);
            self.lan_empty_label.set_visible(count == 0);
            for (i, row) in self.lan_rows.iter_mut().enumerate() {
                let Some(entry) = self.snapshot.lan_sessions.get(i) else {
                    row.panel.set_visible(false);
                    row.target.clear();
                    row.compatible = false;
                    continue;
                };
                row.panel.set_visible(true);
                row.compatible = entry.is_compatible;
                row.target.clear();
                row.target.push_str(if !entry.join_code.is_empty() {
                    &entry.join_code
                } else {
                    &entry.addr_str
                });
                format_lan_row_text(
                    &mut self.scratch,
                    &entry.host_name,
                    &entry.host_platform,
                    &entry.host_game_version,
                    entry.player_count,
                    entry.max_players,
                );
                row.label.set_text(&self.scratch);
                if let Some(tex) = make_sticker_texture(if entry.is_compatible {
                    StickerIcon::MenuSignal
                } else {
                    StickerIcon::CancelCross
                }) {
                    row.status_icon.set_texture(&tex);
                }
                row.join_btn.set_disabled(!entry.is_compatible || connecting);
                row.join_btn
                    .set_text(if entry.is_compatible { "JOIN" } else { "MISMATCH" });
                update_button_icon(
                    &mut row.join_btn,
                    if entry.is_compatible {
                        StickerIcon::MenuPlay
                    } else {
                        StickerIcon::CancelCross
                    },
                );
            }
        }

        // Only surface `last_error` when it newly appears/changes so transient action toasts
        // (e.g. "Join code copied!" or "Pasted join target") are never clobbered on refresh.
        if self.snapshot.last_error != self.last_seen_error {
            self.last_seen_error.clear();
            self.last_seen_error.push_str(&self.snapshot.last_error);
            if !self.snapshot.last_error.is_empty() {
                self.status_message.clear();
                self.status_message.push_str(&self.snapshot.last_error);
                self.status_dirty = true;
            }
        } else if self.snapshot.last_error.is_empty()
            && !self.status_dirty
            && self.status_message.is_empty()
            && !self.snapshot.status_text.is_empty()
        {
            self.status_message.clear();
            self.status_message.push_str(&self.snapshot.status_text);
            self.status_dirty = true;
        }
    }

    fn current_name_text(&self) -> String {
        let raw = self.name_input.get_text().to_string();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            String::from("Ferret")
        } else {
            trimmed.chars().take(MAX_NAME_LEN as usize).collect()
        }
    }

    fn focused_input_bottom_in_card(&self) -> Option<f32> {
        if self.name_input.is_instance_valid() && self.name_input.has_focus() {
            Some(PROFILE_BAR_RECT_PX[1] + PROFILE_NAME_RECT_PX[3])
        } else if self.port_input.is_instance_valid() && self.port_input.has_focus() {
            Some(HOST_CARD_RECT_PX[1] + HOST_PORT_INPUT_RECT_PX[3])
        } else if self.join_input.is_instance_valid() && self.join_input.has_focus() {
            Some(JOIN_CARD_RECT_PX[1] + JOIN_INPUT_RECT_PX[3])
        } else {
            None
        }
    }

    fn update_keyboard_offset(&mut self) {
        let Some(input_bottom_in_card) = self.focused_input_bottom_in_card() else {
            self.apply_card_y_offset(0.0);
            return;
        };
        let display = DisplayServer::singleton();
        let kbd_phys_h = display.virtual_keyboard_get_height() as f32;
        if kbd_phys_h <= 0.0 {
            self.apply_card_y_offset(0.0);
            return;
        }
        let vp_h = self.root.get_viewport_rect().size.y;
        let win_h = display.window_get_size().y as f32;
        if !vp_h.is_finite() || !win_h.is_finite() || vp_h <= 1.0 || win_h <= 1.0 {
            self.apply_card_y_offset(0.0);
            return;
        }
        let kbd_h = kbd_phys_h * (vp_h / win_h);
        let resting_card_y = (vp_h - CARD_H_PX) * 0.5;
        let offset = compute_keyboard_y_offset_px(
            resting_card_y,
            CARD_H_PX,
            vp_h,
            kbd_h,
            input_bottom_in_card,
        );
        self.apply_card_y_offset(offset);
    }

    fn apply_card_y_offset(&mut self, offset_y_px: f32) {
        let needs_update = if offset_y_px == 0.0 {
            self.last_kbd_y_offset_px != 0.0
        } else {
            (offset_y_px - self.last_kbd_y_offset_px).abs() > 0.5
        };
        if !needs_update {
            return;
        }
        self.last_kbd_y_offset_px = offset_y_px;
        if self.card.is_instance_valid() {
            set_anchored_rect(
                &mut self.card,
                [
                    CARD_X_PX,
                    CARD_Y_PX + offset_y_px,
                    CARD_X_PX + CARD_W_PX,
                    CARD_Y_PX + CARD_H_PX + offset_y_px,
                ],
                UiAnchor::Center,
            );
        }
    }

    fn release_any_text_focus(&mut self) {
        if self.name_input.is_instance_valid() && self.name_input.has_focus() {
            self.name_input.release_focus();
        }
        if self.port_input.is_instance_valid() && self.port_input.has_focus() {
            self.port_input.release_focus();
        }
        if self.join_input.is_instance_valid() && self.join_input.has_focus() {
            self.join_input.release_focus();
        }
    }

    fn reset_button_edges(&mut self) {
        self.prev_back = false;
        self.prev_color = false;
        self.prev_dec = false;
        self.prev_inc = false;
        self.prev_host = false;
        self.prev_paste = false;
        self.prev_join = false;
        self.prev_lan_refresh = false;
        self.prev_copy = false;
        self.prev_resume = false;
        self.prev_disconnect = false;
        for row in &mut self.lan_rows {
            row.prev_join = false;
        }
        for row in &mut self.roster_rows {
            row.prev_warp = false;
            row.prev_kick = false;
        }
    }
}

/// Computes the vertical Y offset (`<= 0.0`) to shift a modal card upward so the focused
/// text input clears an on-screen virtual keyboard with [`KEYBOARD_INPUT_MARGIN_PX`].
///
/// Returns `0.0` when `kbd_h <= 0.0`, inputs are non-finite, or the input already clears the
/// keyboard top with margin. Clamps upward shift so the focused input bottom stays at or below
/// [`KEYBOARD_MIN_INPUT_BOTTOM_PX`] inside the viewport for readability.
pub fn compute_keyboard_y_offset_px(
    card_y: f32,
    card_h: f32,
    viewport_h: f32,
    kbd_h: f32,
    focused_input_bottom_in_card: f32,
) -> f32 {
    if !card_y.is_finite()
        || !card_h.is_finite()
        || !viewport_h.is_finite()
        || !kbd_h.is_finite()
        || !focused_input_bottom_in_card.is_finite()
        || kbd_h <= 0.0
        || viewport_h <= 0.0
    {
        return 0.0;
    }

    let kbd_top = (viewport_h - kbd_h).max(0.0);
    let target_input_bottom =
        (kbd_top - KEYBOARD_INPUT_MARGIN_PX).max(KEYBOARD_MIN_INPUT_BOTTOM_PX);
    let clamped_input_bottom = focused_input_bottom_in_card.clamp(0.0, card_h.max(0.0));
    let current_input_bottom = card_y + clamped_input_bottom;
    let needed_shift = target_input_bottom - current_input_bottom;
    if needed_shift >= 0.0 {
        return 0.0;
    }
    needed_shift
}

/// Validates a user-entered UDP port string, rejecting blank, zero, or out-of-range ports explicitly.
#[inline]
pub fn parse_port_strict(raw: &str) -> Result<u16, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter a UDP port between 1 and 65535.".to_string());
    }
    let port = trimmed
        .parse::<u16>()
        .map_err(|_| format!("Invalid port '{trimmed}'. Enter a number from 1 to 65535."))?;
    if port == 0 {
        return Err("Port 0 is not allowed here. Enter a port from 1 to 65535.".to_string());
    }
    Ok(port)
}

/// Formats the header version/platform readout (e.g., `v0.1.0 • Linux`).
pub fn format_version_badge(buf: &mut String, game_version: &str, local_platform: &str) {
    buf.clear();
    let v = game_version.trim();
    let p = local_platform.trim();
    match (!v.is_empty(), !p.is_empty()) {
        (true, true) => {
            let _ = write!(buf, "v{v} • {p}");
        }
        (true, false) => {
            let _ = write!(buf, "v{v}");
        }
        (false, true) => buf.push_str(p),
        (false, false) => {}
    }
}

/// Formats a roster row player label with optional platform, host, and local badges.
pub fn format_roster_name_text(
    buf: &mut String,
    name: &str,
    platform_tag: &str,
    is_host: bool,
    is_local: bool,
) {
    buf.clear();
    buf.push_str(name);
    let p = platform_tag.trim();
    if !p.is_empty() {
        let _ = write!(buf, " [{p}]");
    }
    if is_host {
        buf.push_str(" [HOST]");
    }
    if is_local {
        buf.push_str(" (YOU)");
    }
}

/// Formats a Nearby LAN Games row label showing host, platform, game version, and player count.
pub fn format_lan_row_text(
    buf: &mut String,
    host_name: &str,
    host_platform: &str,
    host_game_version: &str,
    player_count: u8,
    max_players: u8,
) {
    buf.clear();
    let p = host_platform.trim();
    let v = host_game_version.trim();
    buf.push_str(host_name);
    if !p.is_empty() {
        let _ = write!(buf, " [{p}]");
    }
    if !v.is_empty() {
        let _ = write!(buf, " • v{v}");
    }
    let _ = write!(buf, " • {player_count}/{max_players}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    fn assert_non_overlapping(bounds: [f32; 2], items: &[(&str, [f32; 4])]) {
        for (i, &(na, a)) in items.iter().enumerate() {
            assert!(
                a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= bounds[0] && a[3] <= bounds[1],
                "{na} out of bounds {bounds:?}: {a:?}"
            );
            assert!(a[2] > a[0] && a[3] > a[1], "{na} degenerate: {a:?}");
            for &(nb, b) in items.iter().skip(i + 1) {
                assert!(!rects_overlap(a, b), "{na} overlaps {nb}: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn multiplayer_modal_fits_viewport_and_disconnected_layout_has_zero_overlap() {
        assert!(CARD_X_PX >= 0.0 && CARD_X_PX + CARD_W_PX <= BASE_VIEWPORT_W_PX);
        assert!(CARD_Y_PX >= 0.0 && CARD_Y_PX + CARD_H_PX <= BASE_VIEWPORT_H_PX);
        assert_non_overlapping(
            [CARD_W_PX, CARD_H_PX],
            &[
                ("title", HEADER_TITLE_RECT_PX),
                ("version", HEADER_VERSION_RECT_PX),
                ("back", HEADER_BACK_RECT_PX),
                ("profile_bar", PROFILE_BAR_RECT_PX),
                ("host_card", HOST_CARD_RECT_PX),
                ("join_card", JOIN_CARD_RECT_PX),
                ("lan_well", LAN_WELL_RECT_PX),
                ("toast", TOAST_RECT_PX),
                ("legend", LEGEND_RECT_PX),
            ],
        );
        assert_non_overlapping(
            [INNER_W_PX, PROFILE_BAR_RECT_PX[3] - PROFILE_BAR_RECT_PX[1]],
            &[
                ("prof_lbl", PROFILE_LABEL_RECT_PX),
                ("prof_name", PROFILE_NAME_RECT_PX),
                ("prof_swatch", PROFILE_SWATCH_RECT_PX),
                ("prof_color", PROFILE_COLOR_BTN_RECT_PX),
            ],
        );
        let sub_h = HOST_CARD_RECT_PX[3] - HOST_CARD_RECT_PX[1];
        assert_non_overlapping(
            [SUBCARD_W_PX, sub_h],
            &[
                ("title", SUBCARD_TITLE_RECT_PX),
                ("port_lbl", HOST_PORT_LBL_RECT_PX),
                ("port_in", HOST_PORT_INPUT_RECT_PX),
                ("max_lbl", HOST_MAX_LBL_RECT_PX),
                ("dec", HOST_DEC_RECT_PX),
                ("count", HOST_COUNT_RECT_PX),
                ("inc", HOST_INC_RECT_PX),
                ("hint", SUBCARD_HINT_RECT_PX),
                ("cta", SUBCARD_CTA_RECT_PX),
            ],
        );
        assert_non_overlapping(
            [SUBCARD_W_PX, sub_h],
            &[
                ("title", SUBCARD_TITLE_RECT_PX),
                ("join_in", JOIN_INPUT_RECT_PX),
                ("paste", JOIN_PASTE_RECT_PX),
                ("hint", SUBCARD_HINT_RECT_PX),
                ("cta", SUBCARD_CTA_RECT_PX),
            ],
        );
        let lan_h = LAN_WELL_RECT_PX[3] - LAN_WELL_RECT_PX[1];
        assert_non_overlapping(
            [INNER_W_PX, lan_h],
            &[
                ("title", LAN_TITLE_RECT_PX),
                ("refresh", LAN_REFRESH_RECT_PX),
                ("row_0", lan_row_rect_px(0)),
                ("row_1", lan_row_rect_px(1)),
                ("row_2", lan_row_rect_px(2)),
            ],
        );
    }

    #[test]
    fn multiplayer_connected_layout_has_zero_overlap() {
        assert_non_overlapping(
            [CARD_W_PX, CARD_H_PX],
            &[
                ("title", HEADER_TITLE_RECT_PX),
                ("version", HEADER_VERSION_RECT_PX),
                ("back", HEADER_BACK_RECT_PX),
                ("conn_hdr", CONN_HDR_RECT_PX),
                ("roster_well", ROSTER_WELL_RECT_PX),
                ("resume", CONN_RESUME_RECT_PX),
                ("disconnect", CONN_DISCONNECT_RECT_PX),
                ("toast", TOAST_RECT_PX),
                ("legend", LEGEND_RECT_PX),
            ],
        );
        assert_non_overlapping(
            [INNER_W_PX, CONN_HDR_RECT_PX[3] - CONN_HDR_RECT_PX[1]],
            &[
                ("status", CONN_STATUS_RECT_PX),
                ("lan", CONN_LAN_RECT_PX),
                ("code", CONN_CODE_BOX_RECT_PX),
                ("copy", CONN_COPY_BTN_RECT_PX),
            ],
        );
        let well_h = ROSTER_WELL_RECT_PX[3] - ROSTER_WELL_RECT_PX[1];
        let mut roster_items = vec![("title", ROSTER_TITLE_RECT_PX)];
        let row_rects: [[f32; 4]; ROSTER_ROW_COUNT] = std::array::from_fn(roster_row_rect_px);
        let names = ["r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7"];
        for i in 0..ROSTER_ROW_COUNT {
            roster_items.push((names[i], row_rects[i]));
        }
        assert_non_overlapping([INNER_W_PX, well_h], &roster_items);
        let row_w = row_rects[0][2] - row_rects[0][0];
        assert_non_overlapping(
            [row_w, ROSTER_ROW_H_PX],
            &[
                ("swatch", ROSTER_SWATCH_RECT_PX),
                ("status_icon", ROSTER_STATUS_ICON_RECT_PX),
                ("name", ROSTER_NAME_RECT_PX),
                ("landmark", ROSTER_LANDMARK_RECT_PX),
                ("ping", ROSTER_PING_RECT_PX),
                ("warp", ROSTER_WARP_RECT_PX),
                ("kick", ROSTER_KICK_RECT_PX),
            ],
        );
    }

    #[test]
    fn parse_port_strict_validates_zero_blank_and_invalid() {
        assert_eq!(parse_port_strict("7777"), Ok(7777));
        assert_eq!(parse_port_strict(" 9001 "), Ok(9001));
        assert!(parse_port_strict("0").is_err());
        assert!(parse_port_strict("").is_err());
        assert!(parse_port_strict("abc").is_err());
        assert!(parse_port_strict("99999").is_err());
    }

    #[test]
    fn mp_accent_rgb_is_canonical_player_color_rgb() {
        assert_eq!(MP_ACCENT_RGB, crate::net::PLAYER_COLOR_RGB);
    }

    #[test]
    fn version_platform_and_lan_formatting_helpers_match_spec() {
        let mut buf = String::new();
        format_version_badge(&mut buf, "0.1.0", "Linux");
        assert_eq!(buf, "v0.1.0 • Linux");
        format_version_badge(&mut buf, "0.1.0", "");
        assert_eq!(buf, "v0.1.0");
        format_version_badge(&mut buf, "", "macOS");
        assert_eq!(buf, "macOS");

        format_roster_name_text(&mut buf, "Alex", "Windows", true, false);
        assert_eq!(buf, "Alex [Windows] [HOST]");
        format_roster_name_text(&mut buf, "Moony", "Linux", false, true);
        assert_eq!(buf, "Moony [Linux] (YOU)");

        format_lan_row_text(&mut buf, "Alex", "Windows", "0.1.0", 3, 8);
        assert_eq!(buf, "Alex [Windows] • v0.1.0 • 3/8");
    }

    #[test]
    fn compute_keyboard_y_offset_clears_soft_keyboard_and_keeps_input_readable() {
        // Hidden or invalid keyboard heights never shift the card.
        assert_eq!(
            compute_keyboard_y_offset_px(CARD_Y_PX, CARD_H_PX, BASE_VIEWPORT_H_PX, 0.0, 214.0),
            0.0
        );
        assert_eq!(
            compute_keyboard_y_offset_px(CARD_Y_PX, CARD_H_PX, BASE_VIEWPORT_H_PX, -24.0, 214.0),
            0.0
        );
        assert_eq!(
            compute_keyboard_y_offset_px(
                CARD_Y_PX,
                CARD_H_PX,
                BASE_VIEWPORT_H_PX,
                f32::NAN,
                214.0
            ),
            0.0
        );

        // Input already above keyboard top + 16px margin stays put.
        assert_eq!(
            compute_keyboard_y_offset_px(CARD_Y_PX, CARD_H_PX, BASE_VIEWPORT_H_PX, 300.0, 214.0),
            0.0
        );
        // Exact clearance margin (kbd_top=280, target=264, input bottom=50+214=264).
        assert_eq!(
            compute_keyboard_y_offset_px(CARD_Y_PX, CARD_H_PX, BASE_VIEWPORT_H_PX, 440.0, 214.0),
            0.0
        );

        // Tall phone keyboard shifts just enough to clear focused input by 16px.
        let shift_480 =
            compute_keyboard_y_offset_px(CARD_Y_PX, CARD_H_PX, BASE_VIEWPORT_H_PX, 480.0, 214.0);
        assert!((shift_480 - (-40.0)).abs() < 1.0e-4);
        assert!((CARD_Y_PX + shift_480 + 214.0 - (720.0 - 480.0 - 16.0)).abs() < 1.0e-4);

        // iPad 10th gen centered card (1280x890 -> resting card_y = 135).
        let ipad_card_y = (890.0 - CARD_H_PX) * 0.5;
        assert_eq!(
            compute_keyboard_y_offset_px(ipad_card_y, CARD_H_PX, 890.0, 500.0, 214.0),
            0.0
        );
        let ipad_shift =
            compute_keyboard_y_offset_px(ipad_card_y, CARD_H_PX, 890.0, 560.0, 214.0);
        assert!((ipad_shift - (-35.0)).abs() < 1.0e-4);

        // Extreme keyboard clamps so focused input bottom never scrolls above readable floor (48px).
        let extreme_shift =
            compute_keyboard_y_offset_px(CARD_Y_PX, CARD_H_PX, BASE_VIEWPORT_H_PX, 700.0, 214.0);
        assert!((CARD_Y_PX + extreme_shift + 214.0 - KEYBOARD_MIN_INPUT_BOTTOM_PX).abs() < 1.0e-4);
    }
}
