//! Diegetic brass-and-cream Elevator Floor Picker HUD overlay (GDExtension bridge).
//!
//! Renders a compact right-docked `376×500` control panel (`x = 870..1246`, `y = 110..610`) inside
//! the `1280×720` base viewport on a dedicated `CanvasLayer` (`layer = 35`) so the elevator cab and
//! doors remain clearly visible on the left and center. All UI nodes (`MAX_ELEVATOR_UI_BUTTONS = 44`
//! pooled floor buttons, quick `G Lobby` / `Top` buttons, digital readout bezel, subtitle strip,
//! and footer badges), `StyleBox` themes, and scratch `String` buffers are allocated once in
//! [`ElevatorFloorPicker::new`]. Steady-state calls are dirty-checked so closed or unchanged frames
//! perform zero heap allocations and zero redundant Godot style updates.
//!
//! Pure-Rust grid layout, paging, directional repeat cooldown, label formatting, and shortcut logic
//! live in [`ElevatorPickerNavState`] and sibling helpers so every navigation invariant tests
//! directly under `cargo test` without Godot.

use crate::game::input::{
    ControllerFamily, FrameInputSnapshot, GameAction, InputDeviceKind, InputManager, UiNavState,
};
use crate::game::ui_art::{
    PuffyShape, StickerIcon, make_puffy_stylebox, make_sticker_icon_rect, make_sticker_texture,
};
use crate::game::ui_theme::{
    BORDER_FOCUS_PX, BORDER_HAIRLINE_PX, BORDER_STANDARD_PX, CARAMEL_BORDER_RGB, CARD_INNER_RGB,
    CARD_WELL_RGB, COCOA_MUTED_RGB, EMERALD_BG_RGB, EMERALD_RGB, ESPRESSO_INK_RGB, FONT_BADGE_PX,
    FONT_BODY_PX, FONT_BUTTON_PX, FONT_CAPTION_PX, FONT_COMBO_PX, FONT_SMALL_PX,
    FONT_SUBHEAD_PX, GOLD_BG_RGB, GOLD_BRIGHT_RGB, GOLD_INK_RGB, GOLD_RGB, LIME_INK_RGB,
    PALETTE_BERRY, PALETTE_COMBO, PALETTE_CREAM, PALETTE_CREAM_HOVER, PALETTE_GOLD,
    PALETTE_GOLD_CARD, PALETTE_LIME, PALETTE_MODAL_BOARD, PALETTE_WARM_CARD,
    RADIUS_BADGE_PX, RADIUS_BTN_PX, RADIUS_SLOT_PX, UiAnchor, WARM_SHADOW_RGB,
    apply_button_styles, attach_button_icon, load_ui_font_bold, make_action_button,
    make_bold_label, make_box_style, make_focus_style, make_label, make_modal_card_style,
    make_recessed_well_style, rgb, rgb_hex, rgba, set_anchored_rect, set_control_rect,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use godot::builtin::{Color, Side, Vector2};
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, CanvasLayer, Control, Input, Label, Node, Panel, StyleBox, TextureRect,
};
use godot::global::{HorizontalAlignment, Key, VerticalAlignment};
use godot::obj::{NewAlloc as _, Singleton as _};
use godot::prelude::Gd;
use std::fmt::{Arguments, Write as _};

// ---------------------------------------------------------------------------
// Public Constants & Layout Geometry (1280×720 base viewport)
// ---------------------------------------------------------------------------

/// Dedicated `CanvasLayer` depth: above gameplay HUD (`1`), below `F3` telemetry (`50`).
pub const ELEVATOR_PICKER_LAYER_INDEX: i32 = 35;

/// Pre-allocated pool size of floor selector `Button` nodes created once in `new()`.
pub const MAX_ELEVATOR_UI_BUTTONS: usize = 44;

/// Maximum floor count supported by the pure-Rust navigation model (`45..=48` auto-page cleanly).
pub const MAX_ELEVATOR_NAV_FLOORS: usize = 48;

/// Directional navigation repeat cooldown in seconds (both initial hold and subsequent steps).
pub const ELEVATOR_NAV_REPEAT_COOLDOWN_SECS: f32 = 0.18;

/// Brief guard window after opening so a bouncing/held interact key cannot instantly confirm.
const ELEVATOR_OPEN_GUARD_SECS: f32 = 0.12;

/// Buildings at or above this floor count show quick `G Lobby` and `PH Top` jump buttons.
const TALL_BUILDING_QUICK_BTNS_THRESHOLD: usize = 10;

/// Grid columns for compact mid-rises / high-rises (`<= 12` floors).
const GRID_COLUMNS_COMPACT: usize = 4;

/// Grid columns for tall skyline towers (`> 12` floors).
const GRID_COLUMNS_TALL: usize = 5;

/// Rectangular page capacity used only when `floor_count > MAX_ELEVATOR_UI_BUTTONS`.
const PAGED_ROWS_PER_PAGE: usize = 8;

/// Angular speed of the emerald destination beacon pulse in radians per second.
const TARGET_PULSE_SPEED_RAD_PER_SEC: f32 = 5.2;

// Panel frame anchored on the right edge so the elevator cab stays visible on the left/center.
const CARD_X0_PX: f32 = 870.0;
const CARD_Y0_PX: f32 = 110.0;
const CARD_X1_PX: f32 = 1246.0;
const CARD_Y1_PX: f32 = 610.0;
const CARD_W_PX: f32 = CARD_X1_PX - CARD_X0_PX; // 376 px

const CARD_PAD_X_PX: f32 = 16.0;
const INNER_X0_PX: f32 = CARD_PAD_X_PX; // 16 px
const INNER_X1_PX: f32 = CARD_W_PX - CARD_PAD_X_PX; // 360 px
const INNER_W_PX: f32 = INNER_X1_PX - INNER_X0_PX; // 344 px

// Diegetic brass accents (derived in-module from warm brass/gold hues alongside ui_theme tokens).
const BRASS_BORDER_RGB: [f32; 3] = rgb_hex(0xB8872B);
const BRASS_TRIM_RGB: [f32; 3] = rgb_hex(0xDFB85A);
const READOUT_BG_RGB: [f32; 3] = rgb_hex(0x2F1B10);

// Header rects (inside 376×500 card).
const HEADER_RIBBON_RECT_PX: [f32; 4] = [4.0, 4.0, CARD_W_PX - 4.0, 42.0];
const HEADER_ICON_POS_PX: [f32; 2] = [INNER_X0_PX, 11.0];
const HEADER_ICON_SIZE_PX: f32 = 24.0;
const TITLE_LABEL_RECT_PX: [f32; 4] = [INNER_X0_PX + 30.0, 10.0, INNER_X1_PX - 46.0, 36.0];
const CLOSE_BTN_RECT_PX: [f32; 4] = [INNER_X1_PX - 38.0, 9.0, INNER_X1_PX, 37.0];
const READOUT_PANEL_RECT_PX: [f32; 4] = [INNER_X0_PX, 46.0, INNER_X1_PX, 90.0];
const READOUT_DIR_ICON_SIZE_PX: f32 = 24.0;
const SUBTITLE_PANEL_RECT_PX: [f32; 4] = [INNER_X0_PX, 95.0, INNER_X1_PX, 121.0];
const FLOOR_BADGE_ICON_SIZE_PX: f32 = 12.0;

// Optional quick-jump row (tall buildings >= 10 floors).
const QUICK_ROW_Y0_PX: f32 = 126.0;
const QUICK_ROW_Y1_PX: f32 = 158.0;
const QUICK_GAP_X_PX: f32 = 10.0;
const QUICK_BTN_W_PX: f32 = (INNER_W_PX - QUICK_GAP_X_PX) * 0.5;
const QUICK_LOBBY_RECT_PX: [f32; 4] = [
    INNER_X0_PX,
    QUICK_ROW_Y0_PX,
    INNER_X0_PX + QUICK_BTN_W_PX,
    QUICK_ROW_Y1_PX,
];
const QUICK_TOP_RECT_PX: [f32; 4] = [
    INNER_X0_PX + QUICK_BTN_W_PX + QUICK_GAP_X_PX,
    QUICK_ROW_Y0_PX,
    INNER_X1_PX,
    QUICK_ROW_Y1_PX,
];

// Floor button grid well rects (compact expands up when quick row is hidden).
const GRID_WELL_COMPACT_RECT_PX: [f32; 4] = [INNER_X0_PX, 128.0, INNER_X1_PX, 428.0];
const GRID_WELL_TALL_RECT_PX: [f32; 4] = [INNER_X0_PX, 164.0, INNER_X1_PX, 428.0];
const GRID_WELL_PAD_X_PX: f32 = 8.0;
const GRID_WELL_PAD_Y_PX: f32 = 8.0;
const GRID_GAP_X_PX: f32 = 5.0;
const GRID_GAP_Y_PX: f32 = 4.0;

// Optional page strip (only visible when floor_count > MAX_ELEVATOR_UI_BUTTONS).
const PAGE_PREV_RECT_PX: [f32; 4] = [INNER_X0_PX + 8.0, 404.0, INNER_X0_PX + 82.0, 424.0];
const PAGE_LABEL_RECT_PX: [f32; 4] = [INNER_X0_PX + 88.0, 404.0, INNER_X1_PX - 88.0, 424.0];
const PAGE_NEXT_RECT_PX: [f32; 4] = [INNER_X1_PX - 82.0, 404.0, INNER_X1_PX - 8.0, 424.0];
const PAGE_STRIP_RESERVE_H_PX: f32 = 24.0;

// Legend strip & footer control hint bar.
const LEGEND_ROW_Y0_PX: f32 = 434.0;
const LEGEND_ROW_H_PX: f32 = 20.0;
const FOOTER_PANEL_RECT_PX: [f32; 4] = [INNER_X0_PX, 458.0, INNER_X1_PX, 488.0];

// Direct digit hotkeys (`1`..`9` -> Floor 0..8).
const DIGIT_KEY_COUNT: usize = 9;
const DIGIT_TOP_KEYS: [Key; DIGIT_KEY_COUNT] = [
    Key::KEY_1,
    Key::KEY_2,
    Key::KEY_3,
    Key::KEY_4,
    Key::KEY_5,
    Key::KEY_6,
    Key::KEY_7,
    Key::KEY_8,
    Key::KEY_9,
];
const DIGIT_NUMPAD_KEYS: [Key; DIGIT_KEY_COUNT] = [
    Key::KP_1,
    Key::KP_2,
    Key::KP_3,
    Key::KP_4,
    Key::KP_5,
    Key::KP_6,
    Key::KP_7,
    Key::KP_8,
    Key::KP_9,
];

// ---------------------------------------------------------------------------
// Public Action Enum & Pure-Rust Navigation Model (Godot-free)
// ---------------------------------------------------------------------------

/// User action emitted by [`ElevatorFloorPicker::poll`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatorPickerAction {
    /// Request the elevator cab to travel to (or open at) zero-based floor index.
    SelectFloor(usize),
    /// Close the floor picker overlay without issuing a floor command.
    Close,
}

/// Pure-Rust floor-grid navigation, paging, and shortcut model (unit-tested without Godot).
///
/// Floors are ordered bottom-to-top inside the visible grid so pressing Up (`dy < 0`) moves to a
/// higher floor index, Down (`dy > 0`) moves to a lower floor index, Right (`dx > 0`) moves to
/// `floor + 1` within the same row, and Left (`dx < 0`) moves to `floor - 1` within the same row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElevatorPickerNavState {
    pub floor_count: usize,
    pub current_floor: usize,
    pub target_floor: Option<usize>,
    pub selected_floor: usize,
    pub columns: usize,
    pub visible_page: usize,
}

impl ElevatorPickerNavState {
    /// Creates navigation state clamped to `[0, MAX_ELEVATOR_NAV_FLOORS]`.
    pub fn new(floor_count: usize, current_floor: usize, target_floor: Option<usize>) -> Self {
        let clamped_count = floor_count.min(MAX_ELEVATOR_NAV_FLOORS);
        let max_idx = clamped_count.saturating_sub(1);
        let safe_cur = if clamped_count == 0 {
            0
        } else {
            current_floor.min(max_idx)
        };
        let safe_target = target_floor.filter(|&f| f < clamped_count);
        let columns = Self::columns_for_floor_count(clamped_count);
        let mut state = Self {
            floor_count: clamped_count,
            current_floor: safe_cur,
            target_floor: safe_target,
            selected_floor: safe_cur,
            columns,
            visible_page: 0,
        };
        state.sync_page();
        state
    }

    /// Returns the grid column count for a building of `floor_count` floors.
    #[inline]
    pub const fn columns_for_floor_count(floor_count: usize) -> usize {
        if floor_count <= 12 {
            GRID_COLUMNS_COMPACT
        } else {
            GRID_COLUMNS_TALL
        }
    }

    /// Returns whether quick `G Lobby` and `PH Top` buttons should be shown.
    #[inline]
    pub const fn show_quick_buttons(&self) -> bool {
        self.floor_count >= TALL_BUILDING_QUICK_BTNS_THRESHOLD
    }

    /// Maximum floors shown on one page (`44` fits every building up to 44 floors on one screen).
    #[inline]
    pub const fn floors_per_page(&self) -> usize {
        if self.floor_count <= MAX_ELEVATOR_UI_BUTTONS {
            MAX_ELEVATOR_UI_BUTTONS
        } else {
            GRID_COLUMNS_TALL * PAGED_ROWS_PER_PAGE
        }
    }

    /// Total page count for this building (`1` for all buildings up to 44 floors).
    #[inline]
    pub const fn page_count(&self) -> usize {
        if self.floor_count == 0 {
            1
        } else {
            self.floor_count.div_ceil(self.floors_per_page())
        }
    }

    /// Exclusive floor-index range `[start, end)` visible on the current page.
    #[inline]
    pub fn page_range(&self) -> (usize, usize) {
        if self.floor_count == 0 {
            return (0, 0);
        }
        let per_page = self.floors_per_page();
        let page = self.visible_page.min(self.page_count().saturating_sub(1));
        let start = page * per_page;
        let end = (start + per_page).min(self.floor_count);
        (start, end)
    }

    /// Number of grid rows on the currently visible page.
    #[inline]
    pub fn visible_row_count(&self) -> usize {
        let (start, end) = self.page_range();
        let vis_count = end.saturating_sub(start);
        if vis_count == 0 {
            0
        } else {
            vis_count.div_ceil(self.columns.max(1))
        }
    }

    /// Ensures `visible_page` contains `selected_floor`.
    pub fn sync_page(&mut self) {
        if self.floor_count == 0 {
            self.visible_page = 0;
            return;
        }
        let per_page = self.floors_per_page();
        self.visible_page = (self.selected_floor / per_page).min(self.page_count() - 1);
    }

    /// Steps the visible page by `delta` (`-1` / `+1`) clamped to `[0, page_count - 1]`.
    pub fn step_page(&mut self, delta: i32) -> bool {
        let pages = self.page_count();
        if pages <= 1 || delta == 0 {
            return false;
        }
        let next = (self.visible_page as isize + delta.signum() as isize)
            .clamp(0, (pages - 1) as isize) as usize;
        if next == self.visible_page {
            return false;
        }
        self.visible_page = next;
        let (start, end) = self.page_range();
        if end > start && (self.selected_floor < start || self.selected_floor >= end) {
            self.selected_floor = self.selected_floor.clamp(start, end - 1);
        }
        true
    }

    /// Updates live cab and destination indices without disturbing the user's cursor.
    pub fn set_live_state(&mut self, current_floor: usize, target_floor: Option<usize>) {
        if self.floor_count == 0 {
            self.current_floor = 0;
            self.target_floor = None;
            return;
        }
        let max_idx = self.floor_count - 1;
        self.current_floor = current_floor.min(max_idx);
        self.target_floor = target_floor.filter(|&f| f < self.floor_count);
    }

    /// Moves keyboard/gamepad selection within the bottom-to-top floor grid (clamped cleanly).
    ///
    /// - `dx < 0`: left (`-1` within current row)
    /// - `dx > 0`: right (`+1` within current row)
    /// - `dy < 0`: visually up (`+columns` to higher floor row; partial top row clamps to top floor)
    /// - `dy > 0`: visually down (`-columns` to lower floor row)
    pub fn move_dir(&mut self, dx: i32, dy: i32) -> bool {
        if self.floor_count == 0 || (dx == 0 && dy == 0) {
            return false;
        }
        let cols = self.columns.max(1);
        let max_idx = self.floor_count - 1;
        let mut idx = self.selected_floor.min(max_idx);

        if dx != 0 {
            let row = idx / cols;
            let row_start = row * cols;
            let row_end = (row_start + cols - 1).min(max_idx);
            let next_col = (idx as isize + dx.signum() as isize)
                .clamp(row_start as isize, row_end as isize) as usize;
            idx = next_col;
        }

        if dy != 0 {
            let row = idx / cols;
            let col = idx % cols;
            let total_rows = self.floor_count.div_ceil(cols);
            if dy < 0 {
                if row + 1 < total_rows {
                    let target = (row + 1) * cols + col;
                    idx = target.min(max_idx);
                }
            } else if row > 0 {
                idx = (row - 1) * cols + col;
            }
        }

        self.set_selected(idx)
    }

    /// Sets cursor focus directly to `floor_idx` (clamped inside `0..floor_count`).
    pub fn set_selected(&mut self, floor_idx: usize) -> bool {
        if self.floor_count == 0 {
            return false;
        }
        let clamped = floor_idx.min(self.floor_count - 1);
        let changed = clamped != self.selected_floor;
        self.selected_floor = clamped;
        self.sync_page();
        changed
    }

    /// Maps number keys `1..=9` to zero-based floor indices `0..=8` when in range.
    pub fn select_digit(&mut self, digit_1_to_9: usize) -> Option<usize> {
        if !(1..=DIGIT_KEY_COUNT).contains(&digit_1_to_9) {
            return None;
        }
        let idx = digit_1_to_9 - 1;
        if idx >= self.floor_count {
            return None;
        }
        self.selected_floor = idx;
        self.sync_page();
        Some(idx)
    }

    /// Jumps selection to Ground Lobby (`floor_idx = 0`) if present.
    pub fn select_lobby(&mut self) -> Option<usize> {
        if self.floor_count == 0 {
            return None;
        }
        self.selected_floor = 0;
        self.sync_page();
        Some(0)
    }

    /// Jumps selection to Top / Penthouse (`floor_idx = floor_count - 1`) if present.
    pub fn select_top(&mut self) -> Option<usize> {
        if self.floor_count == 0 {
            return None;
        }
        let top = self.floor_count - 1;
        self.selected_floor = top;
        self.sync_page();
        Some(top)
    }
}

/// Appends the short button/readout floor label (`"G"`, `"2"`, ..., `"PH"`) into `out`.
pub fn write_floor_short_label(floor_idx: usize, total_floors: usize, out: &mut String) {
    if floor_idx == 0 {
        out.push('G');
    } else if total_floors >= 4 && floor_idx + 1 == total_floors {
        out.push_str("PH");
    } else {
        write_fmt(out, format_args!("{}", floor_idx + 1));
    }
}

/// Returns the short display label for a floor (`0 -> "G"`, top on 4+ floors -> `"PH"`, else `"2"`..).
pub fn floor_short_label(floor_idx: usize, total_floors: usize) -> String {
    let mut s = String::with_capacity(4);
    write_floor_short_label(floor_idx, total_floors, &mut s);
    s
}

/// Computes the pixel rect `[x0, y0, x1, y1]` inside the grid well for button slot `slot_idx`.
///
/// Row `0` sits at the bottom of the well and ascending rows climb upward like a physical
/// elevator panel.
fn floor_button_rect_px(
    well_rect: [f32; 4],
    slot_idx: usize,
    visible_count: usize,
    columns: usize,
    reserve_bottom_px: f32,
) -> [f32; 4] {
    let cols = columns.max(1);
    let rows = visible_count.max(1).div_ceil(cols);
    let row = slot_idx / cols;
    let col = slot_idx % cols;

    let well_w = well_rect[2] - well_rect[0];
    let well_h = (well_rect[3] - well_rect[1] - reserve_bottom_px).max(0.0);
    let usable_w = (well_w - GRID_WELL_PAD_X_PX * 2.0).max(1.0);
    let usable_h = (well_h - GRID_WELL_PAD_Y_PX * 2.0).max(1.0);

    let btn_w = (usable_w - GRID_GAP_X_PX * (cols.saturating_sub(1) as f32)) / cols as f32;
    let raw_btn_h = (usable_h - GRID_GAP_Y_PX * (rows.saturating_sub(1) as f32)) / rows as f32;
    let max_btn_h = if rows <= 1 {
        60.0
    } else if rows <= 3 {
        54.0
    } else if rows <= 5 {
        44.0
    } else {
        raw_btn_h
    };
    let btn_h = raw_btn_h.min(max_btn_h).max(20.0);

    let total_grid_h = rows as f32 * btn_h + rows.saturating_sub(1) as f32 * GRID_GAP_Y_PX;
    let grid_y0 = GRID_WELL_PAD_Y_PX + ((usable_h - total_grid_h) * 0.5).max(0.0);
    let visual_row = rows.saturating_sub(1).saturating_sub(row);

    let x0 = GRID_WELL_PAD_X_PX + col as f32 * (btn_w + GRID_GAP_X_PX);
    let y0 = grid_y0 + visual_row as f32 * (btn_h + GRID_GAP_Y_PX);
    [x0, y0, x0 + btn_w, y0 + btn_h]
}

/// Returns a font size that keeps short labels crisp inside compact tall-tower buttons.
#[inline]
const fn floor_button_font_size(button_h_px: f32) -> i32 {
    if button_h_px >= 44.0 {
        FONT_BUTTON_PX
    } else if button_h_px >= 32.0 {
        FONT_SUBHEAD_PX
    } else {
        FONT_SMALL_PX
    }
}

#[inline]
fn write_fmt(buf: &mut String, args: Arguments<'_>) {
    if buf.write_fmt(args).is_err() {
        debug_assert!(false, "formatting into an in-memory String cannot fail");
    }
}

#[inline]
fn poll_edge(is_down: bool, prev_down: &mut bool) -> bool {
    let fired = is_down && !*prev_down;
    *prev_down = is_down;
    fired
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DirtyKey {
    current_floor: usize,
    target_floor: Option<usize>,
    move_dir: i8,
    selected_floor: usize,
    visible_page: usize,
    floor_count: usize,
    active_device: InputDeviceKind,
    family: ControllerFamily,
    display_rev: u64,
}

// ---------------------------------------------------------------------------
// Pre-Built Brass & Cream Style Bundle
// ---------------------------------------------------------------------------

struct ElevatorStyles {
    floor_normal: Gd<StyleBox>,
    floor_landmark: Gd<StyleBox>,
    floor_hover: Gd<StyleBox>,
    floor_pressed: Gd<StyleBox>,
    floor_disabled: Gd<StyleBox>,
    floor_current: Gd<StyleBox>,
    floor_target: Gd<StyleBox>,
    floor_focus: Gd<StyleBox>,
    floor_current_focus: Gd<StyleBox>,
    floor_target_focus: Gd<StyleBox>,
    quick_normal: Gd<StyleBox>,
    quick_hover: Gd<StyleBox>,
    quick_focus: Gd<StyleBox>,
    quick_pressed: Gd<StyleBox>,
    close_normal: Gd<StyleBox>,
    close_hover: Gd<StyleBox>,
    close_focus: Gd<StyleBox>,
    close_pressed: Gd<StyleBox>,
}

fn build_styles() -> ElevatorStyles {
    let floor_focus_flat = make_focus_style(rgb(CARD_INNER_RGB), RADIUS_SLOT_PX, 1.0);
    let mut floor_current_flat = make_box_style(
        rgb(GOLD_BG_RGB),
        rgb(GOLD_RGB),
        BORDER_STANDARD_PX,
        RADIUS_SLOT_PX,
        1.0,
    );
    floor_current_flat.set_shadow_color(rgba(GOLD_RGB, 0.28));
    floor_current_flat.set_shadow_size(4);

    let mut floor_current_focus_flat = make_box_style(
        rgb(GOLD_BG_RGB),
        rgb(GOLD_BRIGHT_RGB),
        BORDER_FOCUS_PX,
        RADIUS_SLOT_PX,
        1.0,
    );
    floor_current_focus_flat.set_shadow_color(rgba(GOLD_BRIGHT_RGB, 0.65));
    floor_current_focus_flat.set_shadow_size(8);

    let mut floor_target_flat = make_box_style(
        rgb(EMERALD_BG_RGB),
        rgb(EMERALD_RGB),
        BORDER_STANDARD_PX,
        RADIUS_SLOT_PX,
        1.0,
    );
    floor_target_flat.set_shadow_color(rgba(EMERALD_RGB, 0.40));
    floor_target_flat.set_shadow_size(5);

    let mut floor_target_focus_flat = make_box_style(
        rgb(EMERALD_BG_RGB),
        rgb(GOLD_BRIGHT_RGB),
        BORDER_FOCUS_PX,
        RADIUS_SLOT_PX,
        1.0,
    );
    floor_target_focus_flat.set_shadow_color(rgba(GOLD_BRIGHT_RGB, 0.62));
    floor_target_focus_flat.set_shadow_size(8);

    ElevatorStyles {
        floor_normal: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, 1.0),
        floor_landmark: make_puffy_stylebox(PALETTE_WARM_CARD, PuffyShape::SlimPill, 1.0),
        floor_hover: make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::SlimPill, 1.0),
        floor_pressed: make_puffy_stylebox(PALETTE_GOLD_CARD, PuffyShape::SlimPill, 1.0),
        floor_disabled: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, 1.0),
        floor_current: floor_current_flat.upcast(),
        floor_target: floor_target_flat.upcast(),
        floor_focus: floor_focus_flat.upcast(),
        floor_current_focus: floor_current_focus_flat.upcast(),
        floor_target_focus: floor_target_focus_flat.upcast(),
        quick_normal: make_puffy_stylebox(PALETTE_GOLD_CARD, PuffyShape::SlimPill, 1.0),
        quick_hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, 1.0),
        quick_focus: make_focus_style(rgb(GOLD_BG_RGB), RADIUS_BTN_PX, 1.0).upcast(),
        quick_pressed: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::SlimPill, 1.0),
        close_normal: make_puffy_stylebox(PALETTE_BERRY, PuffyShape::SlimPill, 1.0),
        close_hover: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::SlimPill, 1.0),
        close_focus: make_focus_style(rgb(PALETTE_BERRY.top), RADIUS_BTN_PX, 1.0).upcast(),
        close_pressed: make_puffy_stylebox(PALETTE_LIME, PuffyShape::SlimPill, 1.0),
    }
}

// ---------------------------------------------------------------------------
// Public GDExtension Elevator Floor Picker Controller
// ---------------------------------------------------------------------------

/// Diegetic brass-and-cream Elevator Floor Picker overlay with full Keyboard + Mouse + Gamepad support.
pub struct ElevatorFloorPicker {
    layer: Gd<CanvasLayer>,
    root: Gd<Control>,
    card: Gd<Panel>,
    title_label: Gd<Label>,
    readout_dir_icon: Gd<TextureRect>,
    readout_label: Gd<Label>,
    subtitle_label: Gd<Label>,
    close_button: Gd<Button>,
    quick_lobby_button: Gd<Button>,
    quick_top_button: Gd<Button>,
    grid_well: Gd<Panel>,
    floor_buttons: Vec<Gd<Button>>,
    floor_badge_icons: Vec<Gd<TextureRect>>,
    page_prev_button: Gd<Button>,
    page_label: Gd<Label>,
    page_next_button: Gd<Button>,
    hint_label: Gd<Label>,
    styles: ElevatorStyles,
    nav: ElevatorPickerNavState,
    open: bool,
    move_dir: i8,
    building_title: String,
    floor_labels: Vec<String>,
    open_guard_secs: f32,
    latch_inputs_on_first_poll: bool,
    pulse_phase_secs: f32,
    last_pulsed_slot: Option<usize>,
    last_dirty: Option<DirtyKey>,
    last_live_key: Option<(usize, Option<usize>, i8)>,
    last_layout_key: Option<(usize, usize)>,
    prev_floor_pressed: [bool; MAX_ELEVATOR_UI_BUTTONS],
    prev_close_pressed: bool,
    prev_quick_lobby_pressed: bool,
    prev_quick_top_pressed: bool,
    prev_page_prev_pressed: bool,
    prev_page_next_pressed: bool,
    prev_digit_down: [bool; DIGIT_KEY_COUNT],
    scratch_buf: String,
    hint_buf: String,
}

impl ElevatorFloorPicker {
    /// Builds the entire floor picker UI tree once (including pooled floor buttons) under `parent`.
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let styles = build_styles();

        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("ElevatorPickerLayer");
        layer.set_layer(ELEVATOR_PICKER_LAYER_INDEX);
        layer.set_visible(false);

        let mut root = Control::new_alloc();
        root.set_name("ElevatorPickerRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);

        // Outer brass-rimmed warm cream panel.
        let mut card = Panel::new_alloc();
        card.set_name("ElevatorPickerCard");
        card.set_mouse_filter(MouseFilter::STOP);
        set_anchored_rect(
            &mut card,
            [CARD_X0_PX, CARD_Y0_PX, CARD_X1_PX, CARD_Y1_PX],
            UiAnchor::CenterRight,
        );
        let mut card_style = make_modal_card_style(
            rgb(PALETTE_MODAL_BOARD.mid),
            rgb(BRASS_BORDER_RGB),
            RADIUS_BTN_PX + 6,
        );
        card_style.set_border_width_all(3);
        card_style.set_shadow_color(rgba(WARM_SHADOW_RGB, 0.36));
        card.add_theme_stylebox_override("panel", &card_style);

        // Subtle brass top ribbon echoing Art-Deco elevator call plates.
        let mut ribbon = Panel::new_alloc();
        ribbon.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut ribbon, HEADER_RIBBON_RECT_PX);
        let mut ribbon_style = make_box_style(
            rgb(PALETTE_WARM_CARD.mid),
            rgb(BRASS_TRIM_RGB),
            0,
            RADIUS_BTN_PX + 2,
            0.0,
        );
        ribbon_style.set_border_width(godot::builtin::Side::BOTTOM, 2);
        ribbon_style.set_corner_radius(godot::builtin::Corner::BOTTOM_LEFT, 0);
        ribbon_style.set_corner_radius(godot::builtin::Corner::BOTTOM_RIGHT, 0);
        ribbon.add_theme_stylebox_override("panel", &ribbon_style);
        card.add_child(&ribbon);

        let header_icon = make_sticker_icon_rect(
            StickerIcon::ElevatorDoors,
            Vector2::new(HEADER_ICON_POS_PX[0], HEADER_ICON_POS_PX[1]),
            Vector2::new(HEADER_ICON_SIZE_PX, HEADER_ICON_SIZE_PX),
        );
        card.add_child(&header_icon);

        let mut title_label = make_bold_label("ELEVATOR", FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
        set_control_rect(&mut title_label, TITLE_LABEL_RECT_PX);
        title_label.set_vertical_alignment(VerticalAlignment::CENTER);
        title_label.set_clip_text(true);
        card.add_child(&title_label);

        let mut close_button = make_action_button(
            "",
            FONT_SUBHEAD_PX + 3,
            &styles.close_normal,
            &styles.close_hover,
            &styles.close_focus,
            &styles.close_pressed,
            &styles.floor_disabled,
            Color::WHITE,
            true,
        );
        close_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut close_button, CLOSE_BTN_RECT_PX);
        let close_w = CLOSE_BTN_RECT_PX[2] - CLOSE_BTN_RECT_PX[0];
        let close_h = CLOSE_BTN_RECT_PX[3] - CLOSE_BTN_RECT_PX[1];
        let close_icon_sz = 18.0;
        let close_icon = make_sticker_icon_rect(
            StickerIcon::CancelCross,
            Vector2::new((close_w - close_icon_sz) * 0.5, (close_h - close_icon_sz) * 0.5),
            Vector2::new(close_icon_sz, close_icon_sz),
        );
        close_button.add_child(&close_icon);
        card.add_child(&close_button);

        // Digital LED-style brass readout bezel with live direction arrow sticker.
        let mut readout_panel = Panel::new_alloc();
        readout_panel.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut readout_panel, READOUT_PANEL_RECT_PX);
        readout_panel.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                rgb(READOUT_BG_RGB),
                rgb(BRASS_TRIM_RGB),
                BORDER_STANDARD_PX,
                RADIUS_SLOT_PX,
                0.0,
            ),
        );
        let readout_h = READOUT_PANEL_RECT_PX[3] - READOUT_PANEL_RECT_PX[1];
        let readout_w = READOUT_PANEL_RECT_PX[2] - READOUT_PANEL_RECT_PX[0];
        let mut readout_dir_icon = make_sticker_icon_rect(
            StickerIcon::ArrowUp,
            Vector2::new(16.0, (readout_h - READOUT_DIR_ICON_SIZE_PX) * 0.5),
            Vector2::new(READOUT_DIR_ICON_SIZE_PX, READOUT_DIR_ICON_SIZE_PX),
        );
        readout_dir_icon.set_visible(false);
        readout_panel.add_child(&readout_dir_icon);

        let mut readout_label = make_bold_label("FLOOR G", FONT_COMBO_PX, rgb(GOLD_BRIGHT_RGB));
        set_control_rect(&mut readout_label, [42.0, 0.0, readout_w - 42.0, readout_h]);
        readout_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        readout_label.set_vertical_alignment(VerticalAlignment::CENTER);
        readout_panel.add_child(&readout_label);
        card.add_child(&readout_panel);

        // Highlighted floor role subtitle strip.
        let mut subtitle_panel = Panel::new_alloc();
        subtitle_panel.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut subtitle_panel, SUBTITLE_PANEL_RECT_PX);
        subtitle_panel.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                rgb(CARD_WELL_RGB),
                rgb(CARAMEL_BORDER_RGB),
                BORDER_HAIRLINE_PX,
                RADIUS_BADGE_PX,
                0.0,
            ),
        );
        let mut subtitle_label =
            make_bold_label("G  •  Ground Lobby", FONT_BODY_PX, rgb(GOLD_INK_RGB));
        set_control_rect(
            &mut subtitle_label,
            [
                8.0,
                0.0,
                SUBTITLE_PANEL_RECT_PX[2] - SUBTITLE_PANEL_RECT_PX[0] - 8.0,
                SUBTITLE_PANEL_RECT_PX[3] - SUBTITLE_PANEL_RECT_PX[1],
            ],
        );
        subtitle_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        subtitle_label.set_vertical_alignment(VerticalAlignment::CENTER);
        subtitle_label.set_clip_text(true);
        subtitle_panel.add_child(&subtitle_label);
        card.add_child(&subtitle_panel);

        // Quick jump buttons (shown only on tall buildings >= 10 floors).
        let mut quick_lobby_button = make_action_button(
            "G  Lobby",
            FONT_SMALL_PX,
            &styles.quick_normal,
            &styles.quick_hover,
            &styles.quick_focus,
            &styles.quick_pressed,
            &styles.floor_disabled,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        quick_lobby_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut quick_lobby_button, QUICK_LOBBY_RECT_PX);
        attach_button_icon(&mut quick_lobby_button, StickerIcon::LobbyDoor, 18.0, 14.0);
        quick_lobby_button.set_visible(false);
        card.add_child(&quick_lobby_button);

        let mut quick_top_button = make_action_button(
            "PH  Top",
            FONT_SMALL_PX,
            &styles.quick_normal,
            &styles.quick_hover,
            &styles.quick_focus,
            &styles.quick_pressed,
            &styles.floor_disabled,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        quick_top_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut quick_top_button, QUICK_TOP_RECT_PX);
        attach_button_icon(&mut quick_top_button, StickerIcon::CrownTop, 18.0, 14.0);
        quick_top_button.set_visible(false);
        card.add_child(&quick_top_button);

        // Recessed cream tray holding the pooled floor button grid.
        let mut grid_well = Panel::new_alloc();
        grid_well.set_name("ElevatorGridWell");
        grid_well.set_mouse_filter(MouseFilter::PASS);
        set_control_rect(&mut grid_well, GRID_WELL_COMPACT_RECT_PX);
        grid_well.add_theme_stylebox_override("panel", &make_recessed_well_style());

        let mut floor_buttons = Vec::with_capacity(MAX_ELEVATOR_UI_BUTTONS);
        let mut floor_badge_icons = Vec::with_capacity(MAX_ELEVATOR_UI_BUTTONS);
        for slot in 0..MAX_ELEVATOR_UI_BUTTONS {
            let mut btn = Button::new_alloc();
            btn.set_name(&format!("FloorBtn_{slot:02}"));
            btn.set_focus_mode(FocusMode::NONE);
            btn.set_visible(false);
            btn.set_custom_minimum_size(Vector2::ZERO);
            btn.add_theme_font_size_override("font_size", FONT_BUTTON_PX);
            apply_button_styles(
                &mut btn,
                &styles.floor_normal,
                &styles.floor_hover,
                &styles.floor_focus,
                &styles.floor_pressed,
                &styles.floor_disabled,
                rgb(ESPRESSO_INK_RGB),
                rgb(ESPRESSO_INK_RGB),
                false,
            );
            let mut badge_icon = make_sticker_icon_rect(
                StickerIcon::CheckBadge,
                Vector2::ZERO,
                Vector2::new(FLOOR_BADGE_ICON_SIZE_PX, FLOOR_BADGE_ICON_SIZE_PX),
            );
            badge_icon.set_anchor(Side::LEFT, 1.0);
            badge_icon.set_anchor(Side::RIGHT, 1.0);
            badge_icon.set_anchor(Side::TOP, 0.0);
            badge_icon.set_anchor(Side::BOTTOM, 0.0);
            badge_icon.set_offset(Side::LEFT, -(FLOOR_BADGE_ICON_SIZE_PX + 3.0));
            badge_icon.set_offset(Side::RIGHT, -3.0);
            badge_icon.set_offset(Side::TOP, 3.0);
            badge_icon.set_offset(Side::BOTTOM, 3.0 + FLOOR_BADGE_ICON_SIZE_PX);
            badge_icon.set_visible(false);
            btn.add_child(&badge_icon);
            floor_badge_icons.push(badge_icon);

            grid_well.add_child(&btn);
            floor_buttons.push(btn);
        }
        card.add_child(&grid_well);

        // Optional pagination controls (only displayed for > 44 floors).
        let mut page_prev_button = make_action_button(
            "Prev",
            FONT_CAPTION_PX,
            &styles.floor_normal,
            &styles.floor_hover,
            &styles.floor_focus,
            &styles.floor_pressed,
            &styles.floor_disabled,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        page_prev_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut page_prev_button, PAGE_PREV_RECT_PX);
        attach_button_icon(&mut page_prev_button, StickerIcon::MenuBackArrow, 12.0, 6.0);
        page_prev_button.set_visible(false);
        card.add_child(&page_prev_button);

        let mut page_label = make_bold_label("Page 1/1", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        set_control_rect(&mut page_label, PAGE_LABEL_RECT_PX);
        page_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        page_label.set_vertical_alignment(VerticalAlignment::CENTER);
        page_label.set_visible(false);
        card.add_child(&page_label);

        let mut page_next_button = make_action_button(
            "Next",
            FONT_CAPTION_PX,
            &styles.floor_normal,
            &styles.floor_hover,
            &styles.floor_focus,
            &styles.floor_pressed,
            &styles.floor_disabled,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        page_next_button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut page_next_button, PAGE_NEXT_RECT_PX);
        attach_button_icon(&mut page_next_button, StickerIcon::CompassGo, 12.0, 6.0);
        page_next_button.set_visible(false);
        card.add_child(&page_next_button);

        // Compact legend explaining Current (gold + check), Destination (emerald + beacon), and Focus.
        add_legend_chip(
            &mut card,
            INNER_X0_PX + 10.0,
            StickerIcon::CheckBadge,
            "Current",
        );
        add_legend_chip(
            &mut card,
            INNER_X0_PX + 120.0,
            StickerIcon::CompassGo,
            "Destination",
        );
        add_legend_chip(
            &mut card,
            INNER_X0_PX + 248.0,
            StickerIcon::Target,
            "Focus",
        );

        // Footer control hint strip with dynamic device badges.
        let mut footer_panel = Panel::new_alloc();
        footer_panel.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut footer_panel, FOOTER_PANEL_RECT_PX);
        footer_panel.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                rgb(CARD_WELL_RGB),
                rgb(CARAMEL_BORDER_RGB),
                BORDER_HAIRLINE_PX,
                RADIUS_BADGE_PX,
                0.0,
            ),
        );
        let mut hint_label = make_label(
            "[WASD/↑↓←→] Pick • [E/Enter] Go • [Esc] Close",
            FONT_CAPTION_PX,
            rgb(COCOA_MUTED_RGB),
        );
        if let Some(f) = load_ui_font_bold() {
            hint_label.add_theme_font_override("font", &f);
        }
        set_control_rect(
            &mut hint_label,
            [
                6.0,
                0.0,
                FOOTER_PANEL_RECT_PX[2] - FOOTER_PANEL_RECT_PX[0] - 6.0,
                FOOTER_PANEL_RECT_PX[3] - FOOTER_PANEL_RECT_PX[1],
            ],
        );
        hint_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        hint_label.set_vertical_alignment(VerticalAlignment::CENTER);
        hint_label.set_autowrap_mode(AutowrapMode::OFF);
        hint_label.set_clip_text(true);
        footer_panel.add_child(&hint_label);
        card.add_child(&footer_panel);

        root.add_child(&card);
        layer.add_child(&root);
        parent.add_child(&layer);

        Self {
            layer,
            root,
            card,
            title_label,
            readout_dir_icon,
            readout_label,
            subtitle_label,
            close_button,
            quick_lobby_button,
            quick_top_button,
            grid_well,
            floor_buttons,
            floor_badge_icons,
            page_prev_button,
            page_label,
            page_next_button,
            hint_label,
            styles,
            nav: ElevatorPickerNavState::new(0, 0, None),
            open: false,
            move_dir: 0,
            building_title: String::with_capacity(64),
            floor_labels: Vec::with_capacity(MAX_ELEVATOR_NAV_FLOORS),
            open_guard_secs: 0.0,
            latch_inputs_on_first_poll: false,
            pulse_phase_secs: 0.0,
            last_pulsed_slot: None,
            last_dirty: None,
            last_live_key: None,
            last_layout_key: None,
            prev_floor_pressed: [false; MAX_ELEVATOR_UI_BUTTONS],
            prev_close_pressed: false,
            prev_quick_lobby_pressed: false,
            prev_quick_top_pressed: false,
            prev_page_prev_pressed: false,
            prev_page_next_pressed: false,
            prev_digit_down: [false; DIGIT_KEY_COUNT],
            scratch_buf: String::with_capacity(96),
            hint_buf: String::with_capacity(96),
        }
    }

    #[inline]
    fn is_valid(&self) -> bool {
        self.layer.is_instance_valid()
            && self.root.is_instance_valid()
            && self.card.is_instance_valid()
            && self.grid_well.is_instance_valid()
            && self.title_label.is_instance_valid()
            && self.readout_dir_icon.is_instance_valid()
            && self.readout_label.is_instance_valid()
            && self.subtitle_label.is_instance_valid()
            && self.close_button.is_instance_valid()
            && self.quick_lobby_button.is_instance_valid()
            && self.quick_top_button.is_instance_valid()
            && self.page_prev_button.is_instance_valid()
            && self.page_label.is_instance_valid()
            && self.page_next_button.is_instance_valid()
            && self.hint_label.is_instance_valid()
            && self.floor_buttons.iter().all(|b| b.is_instance_valid())
            && self.floor_badge_icons.iter().all(|i| i.is_instance_valid())
    }

    /// Returns whether the elevator floor picker is currently open.
    #[inline]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the picker for a building, reusing pre-allocated nodes and string buffers.
    pub fn open(
        &mut self,
        building_title: &str,
        floor_labels: &[&str],
        current_floor: usize,
        target_floor: Option<usize>,
    ) {
        if !self.is_valid() {
            self.open = false;
            return;
        }
        let count = floor_labels.len().min(MAX_ELEVATOR_NAV_FLOORS);
        self.floor_labels.resize_with(count, String::new);
        for (dst, &src) in self.floor_labels.iter_mut().zip(floor_labels.iter().take(count)) {
            dst.clear();
            dst.push_str(src);
        }
        self.building_title.clear();
        if building_title.trim().is_empty() {
            self.building_title.push_str("ELEVATOR");
        } else {
            self.building_title.push_str(building_title);
        }
        self.title_label.set_text(&self.building_title);

        self.nav = ElevatorPickerNavState::new(count, current_floor, target_floor);
        self.move_dir = 0;
        self.open = true;
        self.open_guard_secs = ELEVATOR_OPEN_GUARD_SECS;
        self.latch_inputs_on_first_poll = true;
        self.pulse_phase_secs = 0.0;
        self.reset_pulse();
        self.reset_button_edges();
        self.last_dirty = None;
        self.last_live_key = Some((
            self.nav.current_floor,
            self.nav.target_floor,
            self.move_dir,
        ));
        self.last_layout_key = None;

        self.layer.set_visible(true);
        self.apply_layout_if_needed();
        self.refresh_text_and_buttons(None);
    }

    /// Closes the picker and clears transient edge/pulse state.
    pub fn close(&mut self) {
        if !self.open && !self.is_valid() {
            return;
        }
        self.open = false;
        self.open_guard_secs = 0.0;
        self.latch_inputs_on_first_poll = false;
        self.reset_pulse();
        self.reset_button_edges();
        if self.layer.is_instance_valid() {
            self.layer.set_visible(false);
        }
    }

    /// Explicitly frees `ElevatorPickerLayer` cleanly on teardown (`0` orphans).
    pub fn shutdown(&mut self) {
        self.close();
        if self.layer.is_instance_valid() {
            if let Some(mut parent) = self.layer.get_parent() {
                parent.remove_child(&self.layer);
            }
            self.layer.queue_free();
        }
    }

    /// Updates live cab floor, active destination, and motion arrow (`-1`, `0`, `+1`).
    ///
    /// Dirty-checked: performs zero Godot updates and zero heap allocations when unchanged.
    pub fn sync_live_floor(
        &mut self,
        current_floor: usize,
        target_floor: Option<usize>,
        move_dir: i8,
    ) {
        if !self.open || !self.is_valid() {
            return;
        }
        let dir = move_dir.signum();
        self.nav.set_live_state(current_floor, target_floor);
        self.move_dir = dir;

        let live_key = (self.nav.current_floor, self.nav.target_floor, self.move_dir);
        if self.last_live_key == Some(live_key) {
            return;
        }
        self.last_live_key = Some(live_key);
        self.last_dirty = None;
        self.refresh_text_and_buttons(None);
    }

    /// Polls mouse clicks, canonical `UiNavState` navigation, confirm/cancel, and `1..=9` floor shortcuts.
    pub fn poll(
        &mut self,
        dt_secs: f32,
        input: &InputManager,
        snap: &FrameInputSnapshot,
        ui_nav: &UiNavState,
    ) -> Option<ElevatorPickerAction> {
        if !self.open {
            return None;
        }
        if !self.is_valid() {
            self.open = false;
            return None;
        }

        let dt = if dt_secs.is_finite() {
            dt_secs.max(0.0)
        } else {
            0.0
        };
        if self.open_guard_secs > 0.0 {
            self.open_guard_secs = (self.open_guard_secs - dt).max(0.0);
        }

        // 1. Mouse / touch clicks on panel buttons (always responsive).
        if let Some(action) = self.poll_mouse_buttons() {
            self.refresh_if_dirty(input);
            return Some(action);
        }

        // 2. KBM direct digit shortcuts (`1..=9`) & Home/End lobby/top shortcuts.
        let godot_input = Input::singleton();
        let digit_down: [bool; DIGIT_KEY_COUNT] = std::array::from_fn(|i| {
            godot_input.is_key_pressed(DIGIT_TOP_KEYS[i])
                || godot_input.is_key_pressed(DIGIT_NUMPAD_KEYS[i])
        });
        let home_down = godot_input.is_key_pressed(Key::HOME);
        let end_down = godot_input.is_key_pressed(Key::END);

        if self.latch_inputs_on_first_poll {
            self.latch_inputs_on_first_poll = false;
            self.prev_digit_down = digit_down;
            self.refresh_if_dirty(input);
            return None;
        }

        // Digit shortcuts (1..=9 -> Floor 0..=8) trigger immediately on rising edge.
        for (i, &down) in digit_down.iter().enumerate() {
            if poll_edge(down, &mut self.prev_digit_down[i])
                && let Some(floor_idx) = self.nav.select_digit(i + 1)
            {
                self.refresh_if_dirty(input);
                return Some(ElevatorPickerAction::SelectFloor(floor_idx));
            }
        }

        if self.open_guard_secs <= 0.0
            && (ui_nav.cancel || snap.just_pressed(GameAction::PauseBack))
        {
            self.refresh_if_dirty(input);
            return Some(ElevatorPickerAction::Close);
        }

        if home_down || ui_nav.tab_prev {
            self.nav.select_lobby();
        } else if end_down || ui_nav.tab_next {
            self.nav.select_top();
        }

        if ui_nav.move_x != 0 || ui_nav.move_y != 0 {
            self.nav.move_dir(ui_nav.move_x as i32, ui_nav.move_y as i32);
        }

        if self.open_guard_secs <= 0.0
            && (ui_nav.confirm || snap.just_pressed(GameAction::Interact))
            && self.nav.floor_count > 0
        {
            let chosen = self.nav.selected_floor;
            self.refresh_if_dirty(input);
            return Some(ElevatorPickerAction::SelectFloor(chosen));
        }

        self.refresh_if_dirty(input);
        self.update_target_pulse(dt);
        None
    }

    // -----------------------------------------------------------------------
    // Internal Polling & Dirty-Checked UI Updates
    // -----------------------------------------------------------------------

    fn reset_button_edges(&mut self) {
        self.prev_floor_pressed.fill(false);
        self.prev_close_pressed = false;
        self.prev_quick_lobby_pressed = false;
        self.prev_quick_top_pressed = false;
        self.prev_page_prev_pressed = false;
        self.prev_page_next_pressed = false;
        self.prev_digit_down.fill(false);
    }

    fn reset_pulse(&mut self) {
        if let Some(prev_slot) = self.last_pulsed_slot.take()
            && let Some(btn) = self.floor_buttons.get_mut(prev_slot)
            && btn.is_instance_valid()
        {
            btn.set_self_modulate(Color::WHITE);
        }
    }

    fn poll_mouse_buttons(&mut self) -> Option<ElevatorPickerAction> {
        if poll_edge(self.close_button.is_pressed(), &mut self.prev_close_pressed) {
            return Some(ElevatorPickerAction::Close);
        }
        if self.nav.show_quick_buttons() {
            if poll_edge(
                self.quick_lobby_button.is_pressed(),
                &mut self.prev_quick_lobby_pressed,
            ) && let Some(idx) = self.nav.select_lobby()
            {
                return Some(ElevatorPickerAction::SelectFloor(idx));
            }
            if poll_edge(
                self.quick_top_button.is_pressed(),
                &mut self.prev_quick_top_pressed,
            ) && let Some(idx) = self.nav.select_top()
            {
                return Some(ElevatorPickerAction::SelectFloor(idx));
            }
        }
        if self.nav.page_count() > 1 {
            if poll_edge(
                self.page_prev_button.is_pressed(),
                &mut self.prev_page_prev_pressed,
            ) && self.nav.step_page(-1)
            {
                self.last_layout_key = None;
                self.last_dirty = None;
            }
            if poll_edge(
                self.page_next_button.is_pressed(),
                &mut self.prev_page_next_pressed,
            ) && self.nav.step_page(1)
            {
                self.last_layout_key = None;
                self.last_dirty = None;
            }
        }

        let (start, end) = self.nav.page_range();
        let vis_count = end.saturating_sub(start).min(MAX_ELEVATOR_UI_BUTTONS);
        for slot in 0..vis_count {
            if poll_edge(
                self.floor_buttons[slot].is_pressed(),
                &mut self.prev_floor_pressed[slot],
            ) {
                let floor_idx = start + slot;
                self.nav.set_selected(floor_idx);
                return Some(ElevatorPickerAction::SelectFloor(floor_idx));
            }
        }
        None
    }

    fn apply_layout_if_needed(&mut self) {
        let key = (self.nav.floor_count, self.nav.visible_page);
        if self.last_layout_key == Some(key) {
            return;
        }
        self.last_layout_key = Some(key);

        let show_quick = self.nav.show_quick_buttons();
        self.quick_lobby_button.set_visible(show_quick);
        self.quick_top_button.set_visible(show_quick);

        let well_rect = if show_quick {
            GRID_WELL_TALL_RECT_PX
        } else {
            GRID_WELL_COMPACT_RECT_PX
        };
        set_control_rect(&mut self.grid_well, well_rect);

        let show_pages = self.nav.page_count() > 1;
        self.page_prev_button.set_visible(show_pages);
        self.page_label.set_visible(show_pages);
        self.page_next_button.set_visible(show_pages);
        if show_pages {
            self.scratch_buf.clear();
            write_fmt(
                &mut self.scratch_buf,
                format_args!("Page {}/{}", self.nav.visible_page + 1, self.nav.page_count()),
            );
            self.page_label.set_text(&self.scratch_buf);
        }

        let reserve_bottom = if show_pages {
            PAGE_STRIP_RESERVE_H_PX
        } else {
            0.0
        };
        let (start, end) = self.nav.page_range();
        let vis_count = end.saturating_sub(start).min(MAX_ELEVATOR_UI_BUTTONS);

        for slot in 0..MAX_ELEVATOR_UI_BUTTONS {
            let btn = &mut self.floor_buttons[slot];
            if slot < vis_count {
                let floor_idx = start + slot;
                let rect = floor_button_rect_px(
                    well_rect,
                    slot,
                    vis_count,
                    self.nav.columns,
                    reserve_bottom,
                );
                let btn_h = rect[3] - rect[1];
                set_control_rect(btn, rect);
                btn.add_theme_font_size_override("font_size", floor_button_font_size(btn_h));
                self.scratch_buf.clear();
                write_floor_short_label(floor_idx, self.nav.floor_count, &mut self.scratch_buf);
                btn.set_text(&self.scratch_buf);
                btn.set_visible(true);
            } else {
                btn.set_visible(false);
            }
        }
    }

    fn refresh_if_dirty(&mut self, input: &InputManager) {
        let key = DirtyKey {
            current_floor: self.nav.current_floor,
            target_floor: self.nav.target_floor,
            move_dir: self.move_dir,
            selected_floor: self.nav.selected_floor,
            visible_page: self.nav.visible_page,
            floor_count: self.nav.floor_count,
            active_device: input.active_device(),
            family: input.resolved_family(),
            display_rev: input.display_revision(),
        };
        if self.last_dirty == Some(key) {
            return;
        }
        self.apply_layout_if_needed();
        self.refresh_text_and_buttons(Some(input));
        self.last_live_key = Some((
            self.nav.current_floor,
            self.nav.target_floor,
            self.move_dir,
        ));
        self.last_dirty = Some(key);
    }

    fn refresh_text_and_buttons(&mut self, input: Option<&InputManager>) {
        // Digital readout bezel: live ArrowUp/ArrowDown sticker + "FLOOR G".
        if self.move_dir > 0 {
            if let Some(tex) = make_sticker_texture(StickerIcon::ArrowUp) {
                self.readout_dir_icon.set_texture(&tex);
            }
            self.readout_dir_icon.set_visible(true);
        } else if self.move_dir < 0 {
            if let Some(tex) = make_sticker_texture(StickerIcon::ArrowDown) {
                self.readout_dir_icon.set_texture(&tex);
            }
            self.readout_dir_icon.set_visible(true);
        } else {
            self.readout_dir_icon.set_visible(false);
        }
        self.scratch_buf.clear();
        self.scratch_buf.push_str("FLOOR ");
        write_floor_short_label(
            self.nav.current_floor,
            self.nav.floor_count,
            &mut self.scratch_buf,
        );
        self.readout_label.set_text(&self.scratch_buf);

        // Floor role subtitle for the currently highlighted cursor button.
        self.scratch_buf.clear();
        if self.nav.floor_count == 0 {
            self.scratch_buf.push_str("No floors available");
        } else {
            let sel = self.nav.selected_floor;
            write_floor_short_label(sel, self.nav.floor_count, &mut self.scratch_buf);
            let role = self
                .floor_labels
                .get(sel)
                .map(String::as_str)
                .unwrap_or("");
            if !role.is_empty() {
                self.scratch_buf.push_str("  •  ");
                self.scratch_buf.push_str(role);
            } else {
                self.scratch_buf.clear();
                write_fmt(&mut self.scratch_buf, format_args!("Floor {}", sel + 1));
            }
        }
        self.subtitle_label.set_text(&self.scratch_buf);

        // Button state visuals (current brass/gold, target mint/emerald, focused gold ring).
        let (start, end) = self.nav.page_range();
        let vis_count = end.saturating_sub(start).min(MAX_ELEVATOR_UI_BUTTONS);
        let cur = self.nav.current_floor;
        let tgt = self.nav.target_floor.filter(|&t| t != cur);
        let sel = self.nav.selected_floor;

        for slot in 0..vis_count {
            let floor_idx = start + slot;
            let is_current = floor_idx == cur;
            let is_target = tgt == Some(floor_idx);
            let is_focused = floor_idx == sel;
            let is_landmark = floor_idx == 0 || floor_idx + 1 == self.nav.floor_count;

            let (style, color) = match (is_focused, is_current, is_target) {
                (true, _, true) => (&self.styles.floor_target_focus, rgb(LIME_INK_RGB)),
                (true, true, false) => (&self.styles.floor_current_focus, rgb(GOLD_INK_RGB)),
                (true, false, false) => (&self.styles.floor_focus, rgb(ESPRESSO_INK_RGB)),
                (false, _, true) => (&self.styles.floor_target, rgb(LIME_INK_RGB)),
                (false, true, false) => (&self.styles.floor_current, rgb(GOLD_INK_RGB)),
                (false, false, false) => (
                    if is_landmark {
                        &self.styles.floor_landmark
                    } else {
                        &self.styles.floor_normal
                    },
                    rgb(ESPRESSO_INK_RGB),
                ),
            };
            let btn = &mut self.floor_buttons[slot];
            btn.add_theme_stylebox_override("normal", style);
            btn.add_theme_color_override("font_color", color);

            let badge = &mut self.floor_badge_icons[slot];
            if is_target {
                let target_icon = if floor_idx > cur {
                    StickerIcon::ArrowUp
                } else {
                    StickerIcon::ArrowDown
                };
                if let Some(tex) = make_sticker_texture(target_icon) {
                    badge.set_texture(&tex);
                }
                badge.set_visible(true);
            } else if is_current {
                if let Some(tex) = make_sticker_texture(StickerIcon::CheckBadge) {
                    badge.set_texture(&tex);
                }
                badge.set_visible(true);
            } else {
                badge.set_visible(false);
            }
        }

        // Dynamic footer hint badges.
        if let Some(input_mgr) = input {
            self.write_footer_hint(input_mgr);
            self.hint_label.set_text(&self.hint_buf);
        }
    }

    fn write_footer_hint(&mut self, input: &InputManager) {
        self.scratch_buf.clear();
        let device = input.active_device();
        let fam = input.resolved_family();
        match device {
            InputDeviceKind::Gamepad => {
                write_fmt(&mut self.scratch_buf, format_args!("[{}]", fam.ui_confirm_label()));
                let confirm_end = self.scratch_buf.len();
                write_fmt(&mut self.scratch_buf, format_args!("[{}]", fam.ui_cancel_label()));
                let confirm_badge = &self.scratch_buf[..confirm_end];
                let cancel_badge = &self.scratch_buf[confirm_end..];
                write_footer_hint_text(device, confirm_badge, cancel_badge, &mut self.hint_buf);
            }
            InputDeviceKind::KeyboardMouse => {
                input.write_badge(GameAction::Interact, &mut self.scratch_buf);
                let confirm_end = self.scratch_buf.len();
                input.write_badge(GameAction::PauseBack, &mut self.scratch_buf);
                let confirm_badge = &self.scratch_buf[..confirm_end];
                let cancel_badge = &self.scratch_buf[confirm_end..];
                write_footer_hint_text(device, confirm_badge, cancel_badge, &mut self.hint_buf);
            }
            InputDeviceKind::Touch => {
                write_footer_hint_text(device, "", "", &mut self.hint_buf);
            }
        }
    }

    fn update_target_pulse(&mut self, dt_secs: f32) {
        let cur = self.nav.current_floor;
        let active_target = self.nav.target_floor.filter(|&t| t != cur);
        let (start, end) = self.nav.page_range();
        let target_slot = active_target.and_then(|t| {
            if t >= start && t < end {
                Some(t - start)
            } else {
                None
            }
        });

        let Some(slot) = target_slot.filter(|&s| s < MAX_ELEVATOR_UI_BUTTONS) else {
            self.pulse_phase_secs = 0.0;
            self.reset_pulse();
            return;
        };

        if self.last_pulsed_slot != Some(slot) {
            self.reset_pulse();
            self.last_pulsed_slot = Some(slot);
        }
        self.pulse_phase_secs = (self.pulse_phase_secs + dt_secs * TARGET_PULSE_SPEED_RAD_PER_SEC)
            .rem_euclid(std::f32::consts::TAU);
        let pulse = 0.5 + 0.5 * self.pulse_phase_secs.sin();
        let tint = Color::from_rgb(0.84 + 0.16 * pulse, 1.0, 0.86 + 0.14 * pulse);
        self.floor_buttons[slot].set_self_modulate(tint);
    }
}

// ---------------------------------------------------------------------------
// Small Internal Node & Input Polling Helpers
// ---------------------------------------------------------------------------

#[inline]
fn write_footer_hint_text(
    device: InputDeviceKind,
    confirm_badge: &str,
    cancel_badge: &str,
    out: &mut String,
) {
    out.clear();
    match device {
        InputDeviceKind::Gamepad => {
            out.push_str("[Stick/D-Pad] Pick  •  ");
            out.push_str(confirm_badge);
            out.push_str(" Go  •  ");
            out.push_str(cancel_badge);
            out.push_str(" Close");
        }
        InputDeviceKind::KeyboardMouse => {
            out.push_str("[WASD/↑↓←→] Pick  •  ");
            out.push_str(confirm_badge);
            out.push_str("/[Enter] Go  •  ");
            out.push_str(cancel_badge);
            out.push_str(" Close");
        }
        InputDeviceKind::Touch => {
            out.push_str("Tap a floor to ride  •  Tap × to close");
        }
    }
}

fn add_legend_chip(card: &mut Gd<Panel>, x_px: f32, icon: StickerIcon, text: &str) {
    let icon_rect = make_sticker_icon_rect(
        icon,
        Vector2::new(x_px, LEGEND_ROW_Y0_PX + 2.0),
        Vector2::new(15.0, 15.0),
    );
    card.add_child(&icon_rect);

    let mut label = make_bold_label(text, FONT_BADGE_PX, rgb(COCOA_MUTED_RGB));
    set_control_rect(
        &mut label,
        [
            x_px + 19.0,
            LEGEND_ROW_Y0_PX,
            x_px + 108.0,
            LEGEND_ROW_Y0_PX + LEGEND_ROW_H_PX,
        ],
    );
    label.set_vertical_alignment(VerticalAlignment::CENTER);
    card.add_child(&label);
}

// ---------------------------------------------------------------------------
// Pure-Rust Unit Tests (run via `cargo test`, zero Godot runtime needed)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_short_label_formats_lobby_middle_and_penthouse() {
        assert_eq!(floor_short_label(0, 1), "G");
        assert_eq!(floor_short_label(0, 3), "G");
        assert_eq!(floor_short_label(1, 3), "2");
        assert_eq!(floor_short_label(2, 3), "3");

        assert_eq!(floor_short_label(0, 4), "G");
        assert_eq!(floor_short_label(1, 4), "2");
        assert_eq!(floor_short_label(2, 4), "3");
        assert_eq!(floor_short_label(3, 4), "PH");

        assert_eq!(floor_short_label(0, 38), "G");
        assert_eq!(floor_short_label(36, 38), "37");
        assert_eq!(floor_short_label(37, 38), "PH");
    }

    #[test]
    fn layout_4_floor_midrise_navigation_clamps_cleanly() {
        let mut nav = ElevatorPickerNavState::new(4, 0, None);
        assert_eq!(nav.columns, 4);
        assert_eq!(nav.page_count(), 1);
        assert!(!nav.show_quick_buttons());
        assert_eq!(nav.visible_row_count(), 1);
        assert_eq!(nav.selected_floor, 0);

        assert!(!nav.move_dir(-1, 0));
        assert_eq!(nav.selected_floor, 0);
        assert!(!nav.move_dir(0, -1));
        assert!(!nav.move_dir(0, 1));

        assert!(nav.move_dir(1, 0));
        assert_eq!(nav.selected_floor, 1);
        assert!(nav.move_dir(1, 0));
        assert!(nav.move_dir(1, 0));
        assert_eq!(nav.selected_floor, 3);
        assert!(!nav.move_dir(1, 0));
        assert_eq!(nav.selected_floor, 3);
    }

    #[test]
    fn layout_9_floor_highrise_partial_top_row_navigation() {
        let mut nav = ElevatorPickerNavState::new(9, 1, Some(8));
        assert_eq!(nav.columns, 4);
        assert_eq!(nav.page_count(), 1);
        assert!(!nav.show_quick_buttons());
        assert_eq!(nav.visible_row_count(), 3);

        // Moving up from col 1, row 0 (floor 1) -> col 1, row 1 (floor 5).
        assert!(nav.move_dir(0, -1));
        assert_eq!(nav.selected_floor, 5);
        // Moving up from floor 5 onto partial top row [8] clamps cleanly to floor 8.
        assert!(nav.move_dir(0, -1));
        assert_eq!(nav.selected_floor, 8);
        // Single-item top row clamps horizontally and upward.
        assert!(!nav.move_dir(1, 0));
        assert!(!nav.move_dir(-1, 0));
        assert!(!nav.move_dir(0, -1));
        // Down returns to col 0 of middle row (floor 4).
        assert!(nav.move_dir(0, 1));
        assert_eq!(nav.selected_floor, 4);
        // Right across middle row clamps at col 3 (floor 7).
        for _ in 0..5 {
            nav.move_dir(1, 0);
        }
        assert_eq!(nav.selected_floor, 7);
    }

    #[test]
    fn layout_38_floor_skyline_tower_fits_single_page_5_cols() {
        let mut nav = ElevatorPickerNavState::new(38, 0, Some(24));
        assert_eq!(nav.columns, 5);
        assert_eq!(nav.page_count(), 1);
        assert!(nav.show_quick_buttons());
        assert_eq!(nav.visible_row_count(), 8);
        assert_eq!(nav.page_range(), (0, 38));

        // Climb 7 rows up from col 0 (0 -> 5 -> ... -> 35).
        for expected_row in 1..=7 {
            assert!(nav.move_dir(0, -1));
            assert_eq!(nav.selected_floor, expected_row * 5);
        }
        assert_eq!(nav.selected_floor, 35);
        assert!(!nav.move_dir(0, -1));

        // Top partial row [35, 36, 37] clamps right at 37.
        assert!(nav.move_dir(1, 0));
        assert!(nav.move_dir(1, 0));
        assert!(!nav.move_dir(1, 0));
        assert_eq!(nav.selected_floor, 37);

        // Quick jumps.
        assert_eq!(nav.select_lobby(), Some(0));
        assert_eq!(nav.selected_floor, 0);
        assert_eq!(nav.select_top(), Some(37));
        assert_eq!(nav.selected_floor, 37);

        // Verify all 38 button rects fit strictly inside the tall grid well without overlap.
        let rects: Vec<[f32; 4]> = (0..38)
            .map(|slot| floor_button_rect_px(GRID_WELL_TALL_RECT_PX, slot, 38, 5, 0.0))
            .collect();
        let well_w = GRID_WELL_TALL_RECT_PX[2] - GRID_WELL_TALL_RECT_PX[0];
        let well_h = GRID_WELL_TALL_RECT_PX[3] - GRID_WELL_TALL_RECT_PX[1];
        for (i, r) in rects.iter().enumerate() {
            assert!(r[0] >= 0.0 && r[2] <= well_w + 0.01, "btn {i} X out of bounds: {r:?}");
            assert!(r[1] >= 0.0 && r[3] <= well_h + 0.01, "btn {i} Y out of bounds: {r:?}");
            assert!(r[3] - r[1] >= 20.0, "btn {i} too short: {r:?}");
            for (j, o) in rects.iter().enumerate().skip(i + 1) {
                let overlap = r[0] < o[2] && r[2] > o[0] && r[1] < o[3] && r[3] > o[1];
                assert!(!overlap, "buttons {i} and {j} overlap: {r:?} vs {o:?}");
            }
        }
    }

    #[test]
    fn paging_supports_48_floors_and_card_fits_viewport() {
        let mut nav = ElevatorPickerNavState::new(48, 0, None);
        assert_eq!(nav.page_count(), 2);
        assert_eq!(nav.page_range(), (0, 40));

        assert_eq!(nav.select_top(), Some(47));
        assert_eq!(nav.visible_page, 1);
        assert_eq!(nav.page_range(), (40, 48));

        assert!(nav.step_page(-1));
        assert_eq!(nav.visible_page, 0);
        assert!(nav.selected_floor < 40);

        assert!(CARD_X0_PX >= 0.0 && CARD_X1_PX <= BASE_VIEWPORT_W_PX);
        assert!(CARD_Y0_PX >= 0.0 && CARD_Y1_PX <= BASE_VIEWPORT_H_PX);
        // Leaves majority of the left/center viewport unobstructed for the cab.
        assert!(CARD_X0_PX > BASE_VIEWPORT_W_PX * 0.65);

        // Verify max single-page (44 buttons) and paged (40 buttons + page strip) fit cleanly.
        let well_w = GRID_WELL_TALL_RECT_PX[2] - GRID_WELL_TALL_RECT_PX[0];
        let well_h = GRID_WELL_TALL_RECT_PX[3] - GRID_WELL_TALL_RECT_PX[1];
        for (vis_count, reserve_h) in [(44usize, 0.0f32), (40usize, PAGE_STRIP_RESERVE_H_PX)] {
            let rects: Vec<[f32; 4]> = (0..vis_count)
                .map(|s| floor_button_rect_px(GRID_WELL_TALL_RECT_PX, s, vis_count, 5, reserve_h))
                .collect();
            for (i, r) in rects.iter().enumerate() {
                assert!(r[0] >= 0.0 && r[2] <= well_w + 0.01, "vis={vis_count} btn {i} X: {r:?}");
                assert!(
                    r[1] >= 0.0 && r[3] <= well_h - reserve_h + 0.01,
                    "vis={vis_count} btn {i} Y: {r:?}"
                );
                assert!(r[3] - r[1] >= 20.0, "vis={vis_count} btn {i} h: {r:?}");
                for (j, o) in rects.iter().enumerate().skip(i + 1) {
                    let overlap = r[0] < o[2] && r[2] > o[0] && r[1] < o[3] && r[3] > o[1];
                    assert!(!overlap, "vis={vis_count} overlap {i}/{j}: {r:?} vs {o:?}");
                }
            }
        }
    }

    #[test]
    fn digit_shortcuts_map_1_to_9_with_bounds_checks() {
        let mut small = ElevatorPickerNavState::new(4, 2, None);
        assert_eq!(small.select_digit(0), None);
        assert_eq!(small.select_digit(1), Some(0));
        assert_eq!(small.selected_floor, 0);
        assert_eq!(small.select_digit(4), Some(3));
        assert_eq!(small.select_digit(5), None);
        assert_eq!(small.select_digit(10), None);

        let mut tall = ElevatorPickerNavState::new(38, 20, None);
        assert_eq!(tall.select_digit(9), Some(8));
        assert_eq!(tall.selected_floor, 8);
    }

    #[test]
    fn empty_floor_state_is_safe() {
        let mut nav = ElevatorPickerNavState::new(0, 5, Some(2));
        assert_eq!(nav.floor_count, 0);
        assert_eq!(nav.target_floor, None);
        assert!(!nav.move_dir(1, -1));
        assert_eq!(nav.select_digit(1), None);
        assert_eq!(nav.select_lobby(), None);
        assert_eq!(nav.select_top(), None);
        assert_eq!(nav.page_range(), (0, 0));
    }

    #[test]
    fn footer_hint_formats_badges_without_double_brackets() {
        let mut buf = String::new();
        write_footer_hint_text(InputDeviceKind::KeyboardMouse, "[E]", "[Esc]", &mut buf);
        assert_eq!(buf, "[WASD/↑↓←→] Pick  •  [E]/[Enter] Go  •  [Esc] Close");
        assert!(!buf.contains("[[") && !buf.contains("]]"));

        write_footer_hint_text(InputDeviceKind::Gamepad, "[A]", "[B]", &mut buf);
        assert_eq!(buf, "[Stick/D-Pad] Pick  •  [A] Go  •  [B] Close");
        assert!(!buf.contains("[[") && !buf.contains("]]"));

        write_footer_hint_text(InputDeviceKind::Touch, "", "", &mut buf);
        assert!(buf.contains("Tap"));
    }
}
