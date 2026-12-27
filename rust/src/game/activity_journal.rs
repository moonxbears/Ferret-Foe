//! `[J]` Activities, Challenges, Races & Secrets Journal overlay (GDExtension bridge).
//!
//! Renders a centered `1120×648` candy-cream rounded journal card inside the `1280×720` base
//! viewport with four clickable tabs (`TASKS`, `CHALLENGES`, `RACES & COLLECTIBLES`, `SECRETS`),
//! scrollable lists for the 24 Mischief Tasks, 14 District Challenges, and 12 Secret Sites/Caves,
//! live progress/medal indicators, and clickable **GO** fast-travel buttons.
//!
//! All Godot UI nodes and `StyleBoxFlat` themes are allocated once in [`ActivityJournal::new`].
//! Steady-state [`ActivityJournal::refresh`] calls are strictly dirty-checked on
//! `(journal_revision, active_event_key, active_tab)` and reuse pre-allocated `String` scratch
//! buffers so closed or unchanged frames perform zero heap allocations and zero Godot calls.

use crate::game::activities::{
    ActivityTracker, CHALLENGE_COUNT, ChallengeGoalKind, GOLDEN_TROPHY_COUNT, MedalTier,
    RACE_COUNT, SECRET_SITE_COUNT, STUNT_RING_COUNT, STUNT_RING_REWARD_POINTS, SecretSiteKind,
    TASK_COUNT, TASK_SPECS, TROPHY_REWARD_POINTS, TaskCategory, TaskMetric, WorldActivitiesLayout,
};
use crate::game::input::{GameAction, InputDeviceKind, InputManager, UiNavState};
use crate::game::ui_art::{
    PuffyShape, StickerIcon, make_puffy_stylebox, make_sticker_icon_rect, make_sticker_texture,
};
use crate::game::ui_theme::{
    BERRY_INK_RGB, BORDER_HAIRLINE_PX, BORDER_STANDARD_PX, CARD_INNER_RGB, CARD_WELL_RGB,
    CARAMEL_BORDER_RGB, COCOA_MUTED_RGB, CommonButtonStyles, CYAN_RGB, DANGER_RGB,
    EMERALD_BG_RGB, EMERALD_RGB, ESPRESSO_INK_RGB, FONT_BODY_PX, FONT_BUTTON_PX, FONT_CAPTION_PX,
    FONT_EMPHASIS_PX, FONT_SMALL_PX, FONT_SUBHEAD_PX, FONT_TITLE_MD_PX, GOLD_BG_RGB, GOLD_INK_RGB,
    GOLD_RGB, LIME_INK_RGB, MEDAL_BRONZE_BG_RGB, MEDAL_BRONZE_RGB, MEDAL_SILVER_BG_RGB,
    MEDAL_SILVER_RGB, MODAL_DIM_ALPHA, MODAL_DIM_RGB, ORANGE_INK_RGB, PALETTE_CARD_IVORY,
    PALETTE_CREAM, PALETTE_DISABLED, PALETTE_GOLD, PALETTE_GOLD_CARD, PALETTE_LIME,
    PALETTE_MINT_CARD, PALETTE_PURPLE, PALETTE_TEAL, PALETTE_WARM_CARD, PURPLE_INK_RGB,
    RADIUS_BADGE_PX, RADIUS_BTN_PX, RADIUS_CARD_PX, TEAL_INK_RGB, UiAnchor, VIOLET_BG_RGB,
    VIOLET_RGB, WARN_INK_RGB, WARN_RGB, add_modal_header_ribbon, apply_tab_state,
    attach_button_icon, make_action_button, make_bold_label, make_box_style, make_disabled_style,
    make_focus_style, make_icon_pill, make_label, make_modal_board_style, make_progress_bar,
    make_recessed_well_style, rgb, rgba, set_anchored_rect, step_scroll_offset_px,
    style_toybox_scrollbar, sync_button_icon_margins, update_button_icon,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use crate::world::map::map_render::atlas_district_color;
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use godot::classes::scroll_container::ScrollMode;
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, Label, Panel, ScrollContainer, StyleBox, StyleBoxFlat,
    TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;
use std::fmt::{Arguments, Write as _};

// Base 1280x720 centered card geometry.
const CARD_X_PX: f32 = 80.0;
const CARD_Y_PX: f32 = 36.0;
const CARD_W_PX: f32 = 1120.0;
const CARD_H_PX: f32 = 648.0;
const PAD_X_PX: f32 = 24.0;
const CONTENT_W_PX: f32 = CARD_W_PX - PAD_X_PX * 2.0; // 1072 px
const CONTENT_Y_PX: f32 = 108.0;
const CONTENT_H_PX: f32 = 496.0;
const CLOSE_BTN_W_PX: f32 = 138.0;
const HEADER_TITLE_RECT_PX: [f32; 4] = [PAD_X_PX + 30.0, 14.0, 480.0, 42.0];
const HEADER_SUMMARY_RECT_PX: [f32; 4] = [
    496.0,
    15.0,
    CARD_W_PX - PAD_X_PX - CLOSE_BTN_W_PX - 14.0,
    41.0,
];
const HEADER_CLOSE_RECT_PX: [f32; 4] = [
    CARD_W_PX - PAD_X_PX - CLOSE_BTN_W_PX,
    13.0,
    CARD_W_PX - PAD_X_PX,
    43.0,
];
const SUMMARY_PILL_GAP_PX: f32 = 6.0;
const SUMMARY_PILL_WIDTHS_PX: [f32; 5] = [78.0, 78.0, 70.0, 78.0, 62.0];
const SUMMARY_PILL_H_PX: f32 = 26.0;
const TAB_ROW_Y_PX: f32 = 56.0;
const TAB_ROW_H_PX: f32 = 34.0;
const DIVIDER_RECT_PX: [f32; 4] = [PAD_X_PX, 98.0, PAD_X_PX + CONTENT_W_PX, 100.0];
const FOOTER_LEFT_RECT_PX: [f32; 4] = [PAD_X_PX, 614.0, 744.0, 634.0];
const FOOTER_RIGHT_RECT_PX: [f32; 4] = [750.0, 614.0, PAD_X_PX + CONTENT_W_PX, 634.0];

// Scrollable 2-column Tasks grid geometry (24 tasks = 12 rows x 2 cols).
// 14 px row gap + 4 px top pad aligns 6 full Tasks (478px) & 5 full Challenges (476px)
// inside the 496 px scroll viewport with zero half-sliced rows at scroll 0.
const SCROLL_INNER_W_PX: f32 = 1046.0;
const SCROLL_PAD_TOP_PX: f32 = 4.0;
const SCROLL_PAD_BOTTOM_PX: f32 = 18.0;
const GRID_GAP_X_PX: f32 = 14.0;
const GRID_GAP_Y_PX: f32 = 14.0;
const GRID_COL_W_PX: f32 = (SCROLL_INNER_W_PX - GRID_GAP_X_PX) * 0.5; // 516 px
const TASK_CARD_H_PX: f32 = 68.0;
const TASK_BAR_MAX_W_PX: f32 = GRID_COL_W_PX - 24.0; // 492 px

// Scrollable 2-column Challenges grid geometry (14 challenges = 7 rows x 2 cols).
const CHALLENGE_CARD_H_PX: f32 = 84.0;

// Scrollable 2-column Secrets grid geometry (12 secrets = 6 rows x 2 cols).
const SECRET_CARD_H_PX: f32 = 104.0;

// Non-scrolling Races & Collectibles tab geometry (fits cleanly inside 1072x496).
const COLLECT_CARD_H_PX: f32 = 84.0;
const COLLECT_GAP_X_PX: f32 = 14.0;
const COLLECT_CARD_W_PX: f32 = (CONTENT_W_PX - COLLECT_GAP_X_PX * 2.0) / 3.0; // 348 px
const COLLECT_BAR_MAX_W_PX: f32 = COLLECT_CARD_W_PX - 24.0;
const RACE_GRID_TOP_Y_PX: f32 = 120.0;
const RACE_GAP_Y_PX: f32 = 10.0;
const RACE_CARD_W_PX: f32 = (CONTENT_W_PX - GRID_GAP_X_PX) * 0.5; // 529 px
const RACE_CARD_H_PX: f32 = 116.0;
const SMOOTH_SCROLL_PX_PER_TICK: f32 = 22.0;

/// User action emitted by [`ActivityJournal::poll_actions`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JournalAction {
    /// Player clicked a **GO** button to fast-travel near a Challenge beacon or Sprint Race start.
    Teleport([f32; 3]),
    /// Player clicked the Close button inside the Journal overlay.
    Close,
}

/// Active tab displayed inside [`ActivityJournal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum JournalTab {
    /// All 24 persistent Island Mischief Tasks.
    Tasks = 0,
    /// All 14 Timed District Challenges with fast-travel.
    Challenges = 1,
    /// All 6 Sprint Checkpoint Races + Trophy & Stunt Ring totals.
    RacesAndCollectibles = 2,
    /// All 12 Hidden Cave Systems & Secret Areas (zero spoilers when locked).
    Secrets = 3,
}

impl JournalTab {
    const ALL: [Self; 4] = [
        Self::Tasks,
        Self::Challenges,
        Self::RacesAndCollectibles,
        Self::Secrets,
    ];

    #[inline]
    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveEventKey {
    None,
    Challenge(usize),
    Race(usize),
}

struct TaskRowNodes {
    card: Gd<Panel>,
    done_icon: Gd<TextureRect>,
    todo_ring: Gd<Panel>,
    title_label: Gd<Label>,
    reward_label: Gd<Label>,
    progress_label: Gd<Label>,
    bar_fill: Gd<ColorRect>,
}

struct ChallengeRowNodes {
    pos: [f32; 3],
    card: Gd<Panel>,
    status_icon: Gd<TextureRect>,
    title_label: Gd<Label>,
    medal_panel: Gd<Panel>,
    medal_icon: Gd<TextureRect>,
    medal_label: Gd<Label>,
    go_button: Gd<Button>,
}

struct RaceRowNodes {
    pos: [f32; 3],
    card: Gd<Panel>,
    status_icon: Gd<TextureRect>,
    title_label: Gd<Label>,
    medal_panel: Gd<Panel>,
    medal_icon: Gd<TextureRect>,
    medal_label: Gd<Label>,
    best_label: Gd<Label>,
    go_button: Gd<Button>,
}

struct SecretRowNodes {
    fast_travel_pos: [f32; 3],
    kind: SecretSiteKind,
    name: &'static str,
    clue: &'static str,
    lore: &'static str,
    relic_name: &'static str,
    card: Gd<Panel>,
    kind_icon: Gd<TextureRect>,
    title_label: Gd<Label>,
    body_label: Gd<Label>,
    relic_panel: Gd<Panel>,
    relic_icon: Gd<TextureRect>,
    relic_label: Gd<Label>,
    go_button: Gd<Button>,
    last_state_key: Option<(bool, bool, bool)>,
    discovered: bool,
}

struct JournalStyles {
    common: CommonButtonStyles,
    row_normal: Gd<StyleBox>,
    row_done: Gd<StyleBox>,
    row_active: Gd<StyleBox>,
    row_focused: Gd<StyleBox>,
    row_focused_done: Gd<StyleBox>,
    row_focused_active: Gd<StyleBox>,
    secret_locked: Gd<StyleBox>,
    secret_locked_focused: Gd<StyleBox>,
    secret_cave: Gd<StyleBox>,
    secret_area: Gd<StyleBox>,
    secret_cave_focused: Gd<StyleBox>,
    secret_area_focused: Gd<StyleBox>,
    secret_go_cave: Gd<StyleBox>,
    secret_go_area: Gd<StyleBox>,
    secret_go_hover: Gd<StyleBox>,
    secret_go_focus: Gd<StyleBox>,
    medal_none: Gd<StyleBoxFlat>,
    medal_bronze: Gd<StyleBoxFlat>,
    medal_silver: Gd<StyleBoxFlat>,
    medal_gold: Gd<StyleBoxFlat>,
    go_disabled: Gd<StyleBox>,
}

/// Interactive Activities, Challenges, Races & Secrets Journal overlay.
pub struct ActivityJournal {
    root: Gd<Control>,
    summary_counter_labels: [Option<Gd<Label>>; 5],
    close_button: Gd<Button>,
    tab_buttons: [Gd<Button>; 4],
    tasks_page: Gd<ScrollContainer>,
    challenges_page: Gd<ScrollContainer>,
    races_page: Gd<Control>,
    secrets_page: Gd<ScrollContainer>,
    section_hint_label: Gd<Label>,
    footer_left_label: Gd<Label>,
    footer_right_label: Gd<Label>,
    task_rows: Vec<TaskRowNodes>,
    challenge_rows: Vec<ChallengeRowNodes>,
    race_rows: Vec<RaceRowNodes>,
    secret_rows: Vec<SecretRowNodes>,
    trophies_value_label: Gd<Label>,
    trophies_bar_fill: Gd<ColorRect>,
    rings_value_label: Gd<Label>,
    rings_bar_fill: Gd<ColorRect>,
    medals_value_label: Gd<Label>,
    medals_bar_fill: Gd<ColorRect>,
    styles: JournalStyles,
    visible: bool,
    active_tab: JournalTab,
    focused_task_idx: usize,
    focused_challenge_idx: usize,
    focused_race_idx: usize,
    focused_secret_idx: usize,
    nav_highlight_active: bool,
    force_dirty: bool,
    last_revision: u64,
    last_active_event: ActiveEventKey,
    last_input_display_rev: Option<u64>,
    last_focus_key: (usize, usize, usize, usize, bool),
    prev_close_pressed: bool,
    prev_tab_pressed: [bool; 4],
    prev_challenge_go_pressed: Vec<bool>,
    prev_race_go_pressed: Vec<bool>,
    prev_secret_go_pressed: Vec<bool>,
    scratch_buf: String,
}

#[inline]
fn write_fmt(buf: &mut String, args: Arguments<'_>) {
    if buf.write_fmt(args).is_err() {
        debug_assert!(false, "formatting into an in-memory String cannot fail");
    }
}

/// Formats a persistent Mischief Task's `progress / target` into `buf` with human-readable units.
///
/// Canonical shared formatter used by both `ActivityJournal` and the compact HUD Goals card.
pub(crate) fn write_task_progress(buf: &mut String, task_id: usize, progress: u32, target: u32) {
    let metric = TASK_SPECS.get(task_id).map(|s| s.metric);
    match metric {
        Some(TaskMetric::PeakComboTenths) => {
            write_fmt(
                buf,
                format_args!(
                    "{}.{}x/{}.{}x",
                    progress / 10,
                    progress % 10,
                    target / 10,
                    target % 10
                ),
            );
        }
        Some(TaskMetric::AirTimeDecisecs) => {
            write_fmt(
                buf,
                format_args!(
                    "{}.{}s/{}.{}s",
                    progress / 10,
                    progress % 10,
                    target / 10,
                    target % 10
                ),
            );
        }
        Some(TaskMetric::VehicleDistanceM) => {
            write_fmt(buf, format_args!("{progress}m/{target}m"));
        }
        _ => {
            write_fmt(buf, format_args!("{progress}/{target}"));
        }
    }
}

/// Formats a Timed District Challenge's `progress / target` into `buf` with clean goal units.
///
/// Canonical shared formatter used by both `ActivityJournal` and `HudController`'s Active Event Banner.
pub(crate) fn write_challenge_progress(
    buf: &mut String,
    goal: ChallengeGoalKind,
    progress: u32,
    target: u32,
) {
    match goal {
        ChallengeGoalKind::AirTimeDecisecs => {
            write_fmt(
                buf,
                format_args!(
                    "{}.{}s / {}.{}s air",
                    progress / 10,
                    progress % 10,
                    target / 10,
                    target % 10
                ),
            );
        }
        ChallengeGoalKind::VehicleDistanceM => {
            write_fmt(buf, format_args!("{progress}m / {target}m"));
        }
        _ => {
            write_fmt(buf, format_args!("{progress} / {target} {}", goal.unit_label()));
        }
    }
}

/// Formats a Timed District Challenge's target objective into `buf` (e.g. `"3.5s air"`, `"8 hits"`).
fn write_challenge_target(buf: &mut String, goal: ChallengeGoalKind, target: u32) {
    match goal {
        ChallengeGoalKind::AirTimeDecisecs => {
            write_fmt(buf, format_args!("{}.{}s air", target / 10, target % 10));
        }
        ChallengeGoalKind::VehicleDistanceM => {
            write_fmt(buf, format_args!("{target}m"));
        }
        _ => {
            write_fmt(buf, format_args!("{target} {}", goal.unit_label()));
        }
    }
}

/// Returns the card rectangle `[x0, y0, x1, y1]` inside the 2-column scrollable grid for `index`.
#[inline]
const fn two_col_card_rect(index: usize, card_h_px: f32) -> [f32; 4] {
    let col = index % 2;
    let row = index / 2;
    let x0 = col as f32 * (GRID_COL_W_PX + GRID_GAP_X_PX);
    let y0 = SCROLL_PAD_TOP_PX + row as f32 * (card_h_px + GRID_GAP_Y_PX);
    [x0, y0, x0 + GRID_COL_W_PX, y0 + card_h_px]
}

/// Computes the next focused card index in a 2-column grid for `(dx, dy)` navigation.
fn step_two_col_grid(current: usize, len: usize, dx: i8, dy: i8) -> usize {
    if len <= 1 {
        return 0;
    }
    let mut idx = current.min(len - 1);
    if dx < 0 {
        idx = (idx + len - 1) % len;
    } else if dx > 0 {
        idx = (idx + 1) % len;
    }
    if dy != 0 {
        let rows = len.div_ceil(2);
        let row = idx / 2;
        let col = idx % 2;
        let next_row = if dy < 0 {
            (row + rows - 1) % rows
        } else {
            (row + 1) % rows
        };
        idx = (next_row * 2 + col).min(len - 1);
    }
    idx
}

/// Returns total pixel height required for `count` items in the 2-column scrollable grid.
#[inline]
const fn two_col_total_height(count: usize, card_h_px: f32) -> f32 {
    let rows = count.div_ceil(2);
    if rows == 0 {
        0.0
    } else {
        SCROLL_PAD_TOP_PX
            + rows as f32 * card_h_px
            + (rows - 1) as f32 * GRID_GAP_Y_PX
            + SCROLL_PAD_BOTTOM_PX
    }
}

/// Returns the collectible stat card rectangle `[x0, y0, x1, y1]` inside the Races & Collectibles page.
#[inline]
const fn collectible_card_rect(col: usize) -> [f32; 4] {
    let x0 = col as f32 * (COLLECT_CARD_W_PX + COLLECT_GAP_X_PX);
    [x0, 0.0, x0 + COLLECT_CARD_W_PX, COLLECT_CARD_H_PX]
}

/// Returns the Sprint Race card rectangle `[x0, y0, x1, y1]` inside the Races & Collectibles page.
#[inline]
const fn race_card_rect(index: usize) -> [f32; 4] {
    let col = index % 2;
    let row = index / 2;
    let x0 = col as f32 * (RACE_CARD_W_PX + GRID_GAP_X_PX);
    let y0 = RACE_GRID_TOP_Y_PX + row as f32 * (RACE_CARD_H_PX + RACE_GAP_Y_PX);
    [x0, y0, x0 + RACE_CARD_W_PX, y0 + RACE_CARD_H_PX]
}

fn category_color(cat: TaskCategory) -> Color {
    match cat {
        TaskCategory::Mayhem => rgb(DANGER_RGB),
        TaskCategory::Acrobatics => rgb(CYAN_RGB),
        TaskCategory::Heist => rgb(GOLD_RGB),
        TaskCategory::Explorer => rgb(EMERALD_RGB),
        TaskCategory::Gadgets => rgb(VIOLET_RGB),
        TaskCategory::Champion => rgb(WARN_RGB),
    }
}

fn category_ink_color(cat: TaskCategory) -> Color {
    match cat {
        TaskCategory::Mayhem => rgb(BERRY_INK_RGB),
        TaskCategory::Acrobatics => rgb(TEAL_INK_RGB),
        TaskCategory::Heist => rgb(GOLD_INK_RGB),
        TaskCategory::Explorer => rgb(LIME_INK_RGB),
        TaskCategory::Gadgets => rgb(PURPLE_INK_RGB),
        TaskCategory::Champion => rgb(ORANGE_INK_RGB),
    }
}

fn task_category_icon(cat: TaskCategory) -> StickerIcon {
    match cat {
        TaskCategory::Mayhem => StickerIcon::LightningBurst,
        TaskCategory::Acrobatics => StickerIcon::StuntRing,
        TaskCategory::Heist => StickerIcon::HoardDen,
        TaskCategory::Explorer => StickerIcon::PawMapPin,
        TaskCategory::Gadgets => StickerIcon::GearSodaJetpack,
        TaskCategory::Champion => StickerIcon::Trophy,
    }
}

fn tab_sticker_icon(tab: JournalTab) -> StickerIcon {
    match tab {
        JournalTab::Tasks => StickerIcon::Checklist,
        JournalTab::Challenges => StickerIcon::Target,
        JournalTab::RacesAndCollectibles => StickerIcon::CheckeredFlag,
        JournalTab::Secrets => StickerIcon::Magnifier,
    }
}

fn medal_sticker_icon(medal: MedalTier) -> (StickerIcon, f32) {
    match medal {
        MedalTier::None => (StickerIcon::MedalEmpty, 0.9),
        MedalTier::Bronze => (StickerIcon::MedalBronze, 1.0),
        MedalTier::Silver => (StickerIcon::MedalSilver, 1.0),
        MedalTier::Gold => (StickerIcon::MedalGold, 1.0),
    }
}

fn medal_display_text(medal: MedalTier) -> &'static str {
    match medal {
        MedalTier::None => "--",
        _ => medal.short_label(),
    }
}

fn set_texture_rect_icon(rect: &mut Gd<TextureRect>, icon: StickerIcon, alpha: f32) {
    if let Some(tex) = make_sticker_texture(icon) {
        rect.set_texture(&tex);
    }
    rect.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, alpha));
}

fn build_district_pin_pill(
    district_label: &str,
    dist_col: Color,
    pos: Vector2,
    width: f32,
) -> Gd<Panel> {
    let mut dist_pill = Panel::new_alloc();
    dist_pill.set_mouse_filter(MouseFilter::IGNORE);
    dist_pill.set_position(pos);
    dist_pill.set_size(Vector2::new(width, 20.0));
    dist_pill.add_theme_stylebox_override(
        "panel",
        &make_box_style(dist_col, rgb(CARAMEL_BORDER_RGB), 1, 8, 0.0),
    );
    let pin = make_sticker_icon_rect(
        StickerIcon::PawMapPin,
        Vector2::new(4.0, 3.0),
        Vector2::new(14.0, 14.0),
    );
    dist_pill.add_child(&pin);
    let mut dist_lbl = make_bold_label(district_label, FONT_CAPTION_PX, rgb(ESPRESSO_INK_RGB));
    dist_lbl.set_position(Vector2::new(20.0, 0.0));
    dist_lbl.set_size(Vector2::new((width - 24.0).max(1.0), 20.0));
    dist_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
    dist_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    dist_lbl.set_clip_text(true);
    dist_pill.add_child(&dist_lbl);
    dist_pill
}

fn build_medal_badge(
    styles: &JournalStyles,
    pos: Vector2,
    size: Vector2,
) -> (Gd<Panel>, Gd<TextureRect>, Gd<Label>) {
    let mut medal_panel = Panel::new_alloc();
    medal_panel.set_mouse_filter(MouseFilter::IGNORE);
    medal_panel.set_position(pos);
    medal_panel.set_size(size);
    medal_panel.add_theme_stylebox_override("panel", &styles.medal_none);
    let icon_sz = (size.y - 6.0).max(12.0);
    let (init_sticker, init_alpha) = medal_sticker_icon(MedalTier::None);
    let mut medal_icon = make_sticker_icon_rect(
        init_sticker,
        Vector2::new(5.0, (size.y - icon_sz) * 0.5),
        Vector2::new(icon_sz, icon_sz),
    );
    medal_icon.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, init_alpha));
    medal_panel.add_child(&medal_icon);
    let mut medal_label = make_bold_label(
        medal_display_text(MedalTier::None),
        FONT_CAPTION_PX,
        medal_text_color(MedalTier::None),
    );
    let lx = 5.0 + icon_sz + 3.0;
    medal_label.set_position(Vector2::new(lx, 0.0));
    medal_label.set_size(Vector2::new((size.x - lx - 4.0).max(1.0), size.y));
    medal_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    medal_label.set_vertical_alignment(VerticalAlignment::CENTER);
    medal_panel.add_child(&medal_label);
    (medal_panel, medal_icon, medal_label)
}

fn update_medal_badge(
    styles: &JournalStyles,
    panel: &mut Gd<Panel>,
    icon: &mut Gd<TextureRect>,
    label: &mut Gd<Label>,
    medal: MedalTier,
) {
    panel.add_theme_stylebox_override("panel", medal_style(styles, medal));
    let (sticker, alpha) = medal_sticker_icon(medal);
    set_texture_rect_icon(icon, sticker, alpha);
    label.set_text(medal_display_text(medal));
    label.add_theme_color_override("font_color", medal_text_color(medal));
}

fn update_event_status_icon(
    status_icon: &mut Gd<TextureRect>,
    title_label: &mut Gd<Label>,
    base_x: f32,
    base_w: f32,
    y: f32,
    h: f32,
    active: bool,
    completed: bool,
) {
    if active {
        set_texture_rect_icon(status_icon, StickerIcon::MenuPlay, 1.0);
        status_icon.set_visible(true);
        title_label.set_position(Vector2::new(base_x + 20.0, y));
        title_label.set_size(Vector2::new((base_w - 20.0).max(1.0), h));
    } else if completed {
        set_texture_rect_icon(status_icon, StickerIcon::CheckBadge, 1.0);
        status_icon.set_visible(true);
        title_label.set_position(Vector2::new(base_x + 20.0, y));
        title_label.set_size(Vector2::new((base_w - 20.0).max(1.0), h));
    } else {
        status_icon.set_visible(false);
        title_label.set_position(Vector2::new(base_x, y));
        title_label.set_size(Vector2::new(base_w, h));
    }
}

fn make_summary_pill(
    parent: &mut Gd<Panel>,
    x: f32,
    y: f32,
    w: f32,
    icon: StickerIcon,
    init_text: &str,
    text_color: Color,
) -> Option<Gd<Label>> {
    let pill = make_icon_pill(
        Vector2::new(x, y),
        Vector2::new(w, SUMMARY_PILL_H_PX),
        icon,
        16.0,
        init_text,
        FONT_SMALL_PX,
        PALETTE_CREAM,
        text_color,
        false,
    );
    let label = pill.get_child(1).and_then(|n| n.try_cast::<Label>().ok());
    parent.add_child(&pill);
    label
}

fn medal_style(styles: &JournalStyles, medal: MedalTier) -> &Gd<StyleBoxFlat> {
    match medal {
        MedalTier::None => &styles.medal_none,
        MedalTier::Bronze => &styles.medal_bronze,
        MedalTier::Silver => &styles.medal_silver,
        MedalTier::Gold => &styles.medal_gold,
    }
}

fn medal_text_color(medal: MedalTier) -> Color {
    match medal {
        MedalTier::None => rgb(COCOA_MUTED_RGB),
        MedalTier::Bronze => rgb(MEDAL_BRONZE_RGB),
        MedalTier::Silver => rgb(MEDAL_SILVER_RGB),
        MedalTier::Gold => rgb(GOLD_INK_RGB),
    }
}

fn make_scroll_page() -> Gd<ScrollContainer> {
    let mut scroll = ScrollContainer::new_alloc();
    scroll.set_position(Vector2::new(PAD_X_PX, CONTENT_Y_PX));
    scroll.set_size(Vector2::new(CONTENT_W_PX, CONTENT_H_PX));
    scroll.set_horizontal_scroll_mode(ScrollMode::DISABLED);
    scroll.set_vertical_scroll_mode(ScrollMode::AUTO);
    scroll.set_follow_focus(true);
    style_toybox_scrollbar(&mut scroll);
    scroll
}

fn build_styles() -> JournalStyles {
    JournalStyles {
        common: CommonButtonStyles::new(4.0),
        row_normal: make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::RoundedCard, 0.0),
        row_done: make_puffy_stylebox(PALETTE_MINT_CARD, PuffyShape::RoundedCard, 0.0),
        row_active: make_puffy_stylebox(PALETTE_GOLD_CARD, PuffyShape::RoundedCard, 0.0),
        row_focused: make_focus_style(rgb(CARD_INNER_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        row_focused_done: make_focus_style(rgb(EMERALD_BG_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        row_focused_active: make_focus_style(rgb(GOLD_BG_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        secret_locked: make_puffy_stylebox(PALETTE_DISABLED, PuffyShape::RoundedCard, 0.0),
        secret_locked_focused: make_focus_style(rgb(CARD_WELL_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        secret_cave: make_box_style(
            rgb(VIOLET_BG_RGB),
            rgb(VIOLET_RGB),
            BORDER_STANDARD_PX,
            RADIUS_CARD_PX,
            0.0,
        )
        .upcast(),
        secret_area: make_box_style(
            rgb(EMERALD_BG_RGB),
            rgb(EMERALD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_CARD_PX,
            0.0,
        )
        .upcast(),
        secret_cave_focused: make_focus_style(rgb(VIOLET_BG_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        secret_area_focused: make_focus_style(rgb(EMERALD_BG_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        secret_go_cave: make_puffy_stylebox(PALETTE_PURPLE, PuffyShape::SlimPill, 2.0),
        secret_go_area: make_puffy_stylebox(PALETTE_LIME, PuffyShape::SlimPill, 2.0),
        secret_go_hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, 2.0),
        secret_go_focus: make_focus_style(rgb(VIOLET_RGB), RADIUS_BTN_PX, 2.0).upcast(),
        medal_none: make_box_style(
            rgb(CARD_WELL_RGB),
            rgb(CARAMEL_BORDER_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
        medal_bronze: make_box_style(
            rgb(MEDAL_BRONZE_BG_RGB),
            rgb(MEDAL_BRONZE_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
        medal_silver: make_box_style(
            rgb(MEDAL_SILVER_BG_RGB),
            rgb(MEDAL_SILVER_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
        medal_gold: make_box_style(
            rgb(GOLD_BG_RGB),
            rgb(GOLD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
        go_disabled: make_disabled_style(2.0),
    }
}

fn build_tasks_page(row_style: &Gd<StyleBox>) -> (Gd<ScrollContainer>, Vec<TaskRowNodes>) {
    let mut scroll = make_scroll_page();
    let mut canvas = Control::new_alloc();
    let total_h = two_col_total_height(TASK_COUNT, TASK_CARD_H_PX);
    canvas.set_custom_minimum_size(Vector2::new(SCROLL_INNER_W_PX, total_h));
    canvas.set_size(Vector2::new(SCROLL_INNER_W_PX, total_h));

    let mut rows = Vec::with_capacity(TASK_COUNT);
    for (idx, spec) in TASK_SPECS.iter().enumerate() {
        let rect = two_col_card_rect(idx, TASK_CARD_H_PX);
        let mut card = Panel::new_alloc();
        card.set_position(Vector2::new(rect[0], rect[1]));
        card.set_size(Vector2::new(rect[2] - rect[0], rect[3] - rect[1]));
        card.add_theme_stylebox_override("panel", row_style);

        let cat_col = category_color(spec.category);
        let cat_ink = category_ink_color(spec.category);
        let mut stripe = Panel::new_alloc();
        stripe.set_mouse_filter(MouseFilter::IGNORE);
        stripe.set_position(Vector2::new(4.0, 10.0));
        stripe.set_size(Vector2::new(4.0, TASK_CARD_H_PX - 20.0));
        stripe.add_theme_stylebox_override("panel", &make_box_style(cat_col, cat_col, 0, 2, 0.0));
        card.add_child(&stripe);

        let mut todo_ring = Panel::new_alloc();
        todo_ring.set_mouse_filter(MouseFilter::IGNORE);
        todo_ring.set_position(Vector2::new(14.0, 10.0));
        todo_ring.set_size(Vector2::new(18.0, 18.0));
        todo_ring.add_theme_stylebox_override(
            "panel",
            &make_box_style(rgb(CARD_WELL_RGB), rgb(CARAMEL_BORDER_RGB), 2, 9, 0.0),
        );
        card.add_child(&todo_ring);

        let mut done_icon = make_sticker_icon_rect(
            StickerIcon::CheckBadge,
            Vector2::new(13.0, 9.0),
            Vector2::new(20.0, 20.0),
        );
        done_icon.set_visible(false);
        card.add_child(&done_icon);

        let mut cat_pill = Panel::new_alloc();
        cat_pill.set_mouse_filter(MouseFilter::IGNORE);
        cat_pill.set_position(Vector2::new(36.0, 9.0));
        cat_pill.set_size(Vector2::new(92.0, 20.0));
        cat_pill.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                Color::from_rgba(
                    cat_col.r * 0.25 + 0.75,
                    cat_col.g * 0.25 + 0.75,
                    cat_col.b * 0.25 + 0.75,
                    0.96,
                ),
                cat_col,
                1,
                8,
                0.0,
            ),
        );
        let cat_icon = make_sticker_icon_rect(
            task_category_icon(spec.category),
            Vector2::new(5.0, 3.0),
            Vector2::new(14.0, 14.0),
        );
        cat_pill.add_child(&cat_icon);
        let mut cat_lbl = make_bold_label(spec.category.short_tag(), FONT_CAPTION_PX, cat_ink);
        cat_lbl.set_position(Vector2::new(24.0, 0.0));
        cat_lbl.set_size(Vector2::new(63.0, 20.0));
        cat_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
        cat_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        cat_lbl.set_clip_text(true);
        cat_pill.add_child(&cat_lbl);
        card.add_child(&cat_pill);

        let mut title_label = make_bold_label(spec.title, FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
        title_label.set_position(Vector2::new(132.0, 8.0));
        title_label.set_size(Vector2::new(260.0, 22.0));
        title_label.set_clip_text(true);
        card.add_child(&title_label);

        let mut reward_buf = String::with_capacity(24);
        write_fmt(&mut reward_buf, format_args!("+{} pts", spec.reward_points));
        let mut reward_label = make_bold_label(&reward_buf, FONT_SMALL_PX, rgb(GOLD_INK_RGB));
        reward_label.set_position(Vector2::new(396.0, 9.0));
        reward_label.set_size(Vector2::new(110.0, 20.0));
        reward_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        card.add_child(&reward_label);

        let mut desc_label = make_label(spec.description, FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
        desc_label.set_position(Vector2::new(14.0, 34.0));
        desc_label.set_size(Vector2::new(370.0, 20.0));
        card.add_child(&desc_label);

        let mut prog_buf = String::with_capacity(24);
        write_task_progress(&mut prog_buf, spec.id, 0, spec.target);
        let mut progress_label = make_bold_label(&prog_buf, FONT_BODY_PX, rgb(TEAL_INK_RGB));
        progress_label.set_position(Vector2::new(388.0, 33.0));
        progress_label.set_size(Vector2::new(118.0, 22.0));
        progress_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        card.add_child(&progress_label);

        let (bar_track, bar_fill) = make_progress_bar(
            Vector2::new(14.0, 56.0),
            Vector2::new(TASK_BAR_MAX_W_PX, 8.0),
            cat_col,
        );
        card.add_child(&bar_track);

        canvas.add_child(&card);
        rows.push(TaskRowNodes {
            card,
            done_icon,
            todo_ring,
            title_label,
            reward_label,
            progress_label,
            bar_fill,
        });
    }

    scroll.add_child(&canvas);
    (scroll, rows)
}

fn build_challenges_page(
    layout: &WorldActivitiesLayout,
    styles: &JournalStyles,
) -> (Gd<ScrollContainer>, Vec<ChallengeRowNodes>) {
    let mut scroll = make_scroll_page();
    scroll.set_visible(false);
    let mut canvas = Control::new_alloc();
    let count = layout.challenges.len().min(CHALLENGE_COUNT);
    let total_h = two_col_total_height(count, CHALLENGE_CARD_H_PX);
    canvas.set_custom_minimum_size(Vector2::new(SCROLL_INNER_W_PX, total_h));
    canvas.set_size(Vector2::new(SCROLL_INNER_W_PX, total_h));

    let go_normal = make_puffy_stylebox(PALETTE_TEAL, PuffyShape::SlimPill, 2.0);
    let go_hover = make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, 2.0);
    let go_focus: Gd<StyleBox> = make_focus_style(rgb(CYAN_RGB), RADIUS_BTN_PX, 2.0).upcast();

    let mut rows = Vec::with_capacity(count);
    let mut meta_buf = String::with_capacity(96);
    for (idx, ch) in layout.challenges.iter().take(CHALLENGE_COUNT).enumerate() {
        let rect = two_col_card_rect(idx, CHALLENGE_CARD_H_PX);
        let mut card = Panel::new_alloc();
        card.set_position(Vector2::new(rect[0], rect[1]));
        card.set_size(Vector2::new(rect[2] - rect[0], rect[3] - rect[1]));
        card.add_theme_stylebox_override("panel", &styles.row_normal);

        let dist_rgb = atlas_district_color(ch.district);
        let dist_col = Color::from_rgb(dist_rgb[0], dist_rgb[1], dist_rgb[2]);
        let mut stripe = Panel::new_alloc();
        stripe.set_mouse_filter(MouseFilter::IGNORE);
        stripe.set_position(Vector2::new(4.0, 10.0));
        stripe.set_size(Vector2::new(4.0, CHALLENGE_CARD_H_PX - 20.0));
        stripe.add_theme_stylebox_override("panel", &make_box_style(dist_col, dist_col, 0, 2, 0.0));
        card.add_child(&stripe);

        let dist_pill = build_district_pin_pill(
            ch.district.short_label(),
            dist_col,
            Vector2::new(10.0, 8.0),
            104.0,
        );
        card.add_child(&dist_pill);

        let mut status_icon = make_sticker_icon_rect(
            StickerIcon::CheckBadge,
            Vector2::new(118.0, 10.0),
            Vector2::new(16.0, 16.0),
        );
        status_icon.set_visible(false);
        card.add_child(&status_icon);

        let mut title_label = make_bold_label(ch.title, FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
        title_label.set_position(Vector2::new(120.0, 7.0));
        title_label.set_size(Vector2::new(218.0, 22.0));
        title_label.set_clip_text(true);
        card.add_child(&title_label);

        let (medal_panel, medal_icon, medal_label) =
            build_medal_badge(styles, Vector2::new(342.0, 7.0), Vector2::new(82.0, 22.0));
        card.add_child(&medal_panel);

        let mut sub_label = make_label(ch.subtitle, FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
        sub_label.set_position(Vector2::new(10.0, 33.0));
        sub_label.set_size(Vector2::new(414.0, 20.0));
        card.add_child(&sub_label);

        meta_buf.clear();
        meta_buf.push_str("Goal: ");
        write_challenge_target(&mut meta_buf, ch.goal, ch.target);
        write_fmt(
            &mut meta_buf,
            format_args!(
                "  •  Limit: {}s  •  Reward: +{} pts",
                ch.duration_secs.round() as u32,
                ch.reward_points
            ),
        );
        let mut meta_label = make_bold_label(&meta_buf, FONT_SMALL_PX, rgb(WARN_INK_RGB));
        meta_label.set_position(Vector2::new(10.0, 56.0));
        meta_label.set_size(Vector2::new(414.0, 20.0));
        card.add_child(&meta_label);

        let mut go_button = make_action_button(
            "GO",
            FONT_BUTTON_PX,
            &go_normal,
            &go_hover,
            &go_focus,
            &styles.common.action_pressed,
            &styles.go_disabled,
            Color::WHITE,
            true,
        );
        go_button.set_position(Vector2::new(432.0, 23.0));
        go_button.set_size(Vector2::new(76.0, 38.0));
        let _ = attach_button_icon(&mut go_button, StickerIcon::CompassGo, 18.0, 8.0);
        card.add_child(&go_button);

        canvas.add_child(&card);
        rows.push(ChallengeRowNodes {
            pos: ch.pos,
            card,
            status_icon,
            title_label,
            medal_panel,
            medal_icon,
            medal_label,
            go_button,
        });
    }

    scroll.add_child(&canvas);
    (scroll, rows)
}

fn build_collectible_stat_card(
    parent: &mut Gd<Control>,
    col: usize,
    heading: &str,
    initial_value: &str,
    caption: &str,
    accent: Color,
    ink_accent: Color,
    sticker: Option<StickerIcon>,
) -> (Gd<Label>, Gd<ColorRect>) {
    let rect = collectible_card_rect(col);
    let w = rect[2] - rect[0];
    let h = rect[3] - rect[1];

    let mut card = Panel::new_alloc();
    card.set_mouse_filter(MouseFilter::IGNORE);
    card.set_position(Vector2::new(rect[0], rect[1]));
    card.set_size(Vector2::new(w, h));
    card.add_theme_stylebox_override(
        "panel",
        &make_puffy_stylebox(PALETTE_WARM_CARD, PuffyShape::RoundedCard, 0.0),
    );

    if let Some(icon) = sticker {
        let ic = make_sticker_icon_rect(
            icon,
            Vector2::new(w - 48.0, 10.0),
            Vector2::new(36.0, 36.0),
        );
        card.add_child(&ic);
    }

    let mut hdr = make_bold_label(heading, FONT_SMALL_PX, ink_accent);
    hdr.set_position(Vector2::new(12.0, 8.0));
    hdr.set_size(Vector2::new(w - 64.0, 18.0));
    card.add_child(&hdr);

    let mut val = make_bold_label(initial_value, FONT_TITLE_MD_PX, rgb(ESPRESSO_INK_RGB));
    val.set_position(Vector2::new(12.0, 26.0));
    val.set_size(Vector2::new(w - 64.0, 26.0));
    card.add_child(&val);

    let (track, fill) = make_progress_bar(
        Vector2::new(12.0, 54.0),
        Vector2::new(COLLECT_BAR_MAX_W_PX, 8.0),
        accent,
    );
    card.add_child(&track);

    let mut cap = make_label(caption, FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
    cap.set_position(Vector2::new(12.0, 64.0));
    cap.set_size(Vector2::new(w - 24.0, 16.0));
    card.add_child(&cap);

    parent.add_child(&card);
    (val, fill)
}

#[allow(clippy::type_complexity)]
fn build_races_page(
    layout: &WorldActivitiesLayout,
    styles: &JournalStyles,
) -> (
    Gd<Control>,
    Gd<Label>,
    Vec<RaceRowNodes>,
    Gd<Label>,
    Gd<ColorRect>,
    Gd<Label>,
    Gd<ColorRect>,
    Gd<Label>,
    Gd<ColorRect>,
) {
    let mut page = Control::new_alloc();
    page.set_position(Vector2::new(PAD_X_PX, CONTENT_Y_PX));
    page.set_size(Vector2::new(CONTENT_W_PX, CONTENT_H_PX));
    page.set_visible(false);

    let trophies_init = format!("0 / {GOLDEN_TROPHY_COUNT} Collected");
    let trophies_caption =
        format!("+{TROPHY_REWARD_POINTS} pts each  •  Hidden across all 7 districts");
    let (trophies_value_label, trophies_bar_fill) = build_collectible_stat_card(
        &mut page,
        0,
        "GOLDEN FERRET TROPHIES",
        &trophies_init,
        &trophies_caption,
        rgb(GOLD_RGB),
        rgb(GOLD_INK_RGB),
        Some(StickerIcon::Trophy),
    );
    let rings_init = format!("0 / {STUNT_RING_COUNT} Cleared");
    let rings_caption =
        format!("+{STUNT_RING_REWARD_POINTS} pts each  •  Launch, jump, or jetpack through");
    let (rings_value_label, rings_bar_fill) = build_collectible_stat_card(
        &mut page,
        1,
        "AERIAL STUNT RINGS",
        &rings_init,
        &rings_caption,
        rgb(CYAN_RGB),
        rgb(TEAL_INK_RGB),
        Some(StickerIcon::StuntRing),
    );
    let total_events = CHALLENGE_COUNT + RACE_COUNT;
    let medals_init = format!("0 Gold  •  0/{total_events} Events");
    let (medals_value_label, medals_bar_fill) = build_collectible_stat_card(
        &mut page,
        2,
        "MEDAL CABINET",
        &medals_init,
        "Finish Challenges & Races fast to earn Gold",
        rgb(EMERALD_RGB),
        rgb(LIME_INK_RGB),
        Some(StickerIcon::MedalGold),
    );

    let races_hdr_text = format!("SPRINT CHECKPOINT RACES ({RACE_COUNT} ROUTES)");
    let mut section_hdr = make_bold_label(&races_hdr_text, FONT_SUBHEAD_PX, rgb(LIME_INK_RGB));
    section_hdr.set_position(Vector2::new(2.0, 94.0));
    section_hdr.set_size(Vector2::new(420.0, 20.0));
    page.add_child(&section_hdr);

    let mut section_hint = make_label(
        "Click GO to fast-travel to a Start Arch, then press [E] to race!",
        FONT_SMALL_PX,
        rgb(COCOA_MUTED_RGB),
    );
    section_hint.set_position(Vector2::new(440.0, 95.0));
    section_hint.set_size(Vector2::new(CONTENT_W_PX - 442.0, 18.0));
    section_hint.set_horizontal_alignment(HorizontalAlignment::RIGHT);
    page.add_child(&section_hint);

    let go_normal = make_puffy_stylebox(PALETTE_LIME, PuffyShape::SlimPill, 2.0);
    let go_hover = make_puffy_stylebox(PALETTE_TEAL, PuffyShape::SlimPill, 2.0);
    let go_focus: Gd<StyleBox> = make_focus_style(rgb(EMERALD_RGB), RADIUS_BTN_PX, 2.0).upcast();

    let mut rows = Vec::with_capacity(RACE_COUNT);
    let mut par_buf = String::with_capacity(96);
    let mut best_buf = String::with_capacity(64);
    for (idx, race) in layout.races.iter().take(RACE_COUNT).enumerate() {
        let rect = race_card_rect(idx);
        let mut card = Panel::new_alloc();
        card.set_position(Vector2::new(rect[0], rect[1]));
        card.set_size(Vector2::new(rect[2] - rect[0], rect[3] - rect[1]));
        card.add_theme_stylebox_override("panel", &styles.row_normal);

        let mut stripe = Panel::new_alloc();
        stripe.set_mouse_filter(MouseFilter::IGNORE);
        stripe.set_position(Vector2::new(4.0, 10.0));
        stripe.set_size(Vector2::new(4.0, RACE_CARD_H_PX - 20.0));
        stripe.add_theme_stylebox_override(
            "panel",
            &make_box_style(rgb(EMERALD_RGB), rgb(EMERALD_RGB), 0, 2, 0.0),
        );
        card.add_child(&stripe);

        let dist_rgb = atlas_district_color(race.district);
        let dist_col = Color::from_rgb(dist_rgb[0], dist_rgb[1], dist_rgb[2]);
        let dist_pill = build_district_pin_pill(
            race.district.short_label(),
            dist_col,
            Vector2::new(10.0, 9.0),
            104.0,
        );
        card.add_child(&dist_pill);

        let mut status_icon = make_sticker_icon_rect(
            StickerIcon::CheckBadge,
            Vector2::new(118.0, 11.0),
            Vector2::new(16.0, 16.0),
        );
        status_icon.set_visible(false);
        card.add_child(&status_icon);

        let mut title_label = make_bold_label(race.title, FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
        title_label.set_position(Vector2::new(120.0, 8.0));
        title_label.set_size(Vector2::new(230.0, 22.0));
        title_label.set_clip_text(true);
        card.add_child(&title_label);

        let (medal_panel, medal_icon, medal_label) =
            build_medal_badge(styles, Vector2::new(355.0, 8.0), Vector2::new(82.0, 22.0));
        card.add_child(&medal_panel);

        let mut route_label = make_label(race.subtitle, FONT_BODY_PX, rgb(COCOA_MUTED_RGB));
        route_label.set_position(Vector2::new(10.0, 36.0));
        route_label.set_size(Vector2::new(428.0, 22.0));
        route_label.set_autowrap_mode(AutowrapMode::OFF);
        card.add_child(&route_label);

        par_buf.clear();
        write_fmt(
            &mut par_buf,
            format_args!(
                "Par: Gold <= {:.0}s  •  Silver <= {:.0}s  •  Limit {:.0}s  ({} gates)",
                race.gold_par_secs,
                race.silver_par_secs,
                race.time_limit_secs,
                race.gates.len()
            ),
        );
        let mut par_label = make_bold_label(&par_buf, FONT_SMALL_PX, rgb(WARN_INK_RGB));
        par_label.set_position(Vector2::new(10.0, 62.0));
        par_label.set_size(Vector2::new(428.0, 20.0));
        card.add_child(&par_label);

        best_buf.clear();
        write_fmt(
            &mut best_buf,
            format_args!("Best: --  •  Reward: +{} pts", race.reward_points),
        );
        let mut best_label = make_bold_label(&best_buf, FONT_BODY_PX, rgb(TEAL_INK_RGB));
        best_label.set_position(Vector2::new(10.0, 86.0));
        best_label.set_size(Vector2::new(428.0, 22.0));
        card.add_child(&best_label);

        let mut go_button = make_action_button(
            "GO",
            FONT_EMPHASIS_PX,
            &go_normal,
            &go_hover,
            &go_focus,
            &styles.common.action_pressed,
            &styles.go_disabled,
            Color::WHITE,
            true,
        );
        go_button.set_position(Vector2::new(444.0, 39.0));
        go_button.set_size(Vector2::new(76.0, 38.0));
        let _ = attach_button_icon(&mut go_button, StickerIcon::CompassGo, 18.0, 8.0);
        card.add_child(&go_button);

        page.add_child(&card);
        rows.push(RaceRowNodes {
            pos: race.start_pos,
            card,
            status_icon,
            title_label,
            medal_panel,
            medal_icon,
            medal_label,
            best_label,
            go_button,
        });
    }

    (
        page,
        section_hint,
        rows,
        trophies_value_label,
        trophies_bar_fill,
        rings_value_label,
        rings_bar_fill,
        medals_value_label,
        medals_bar_fill,
    )
}

fn build_secrets_page(
    layout: &WorldActivitiesLayout,
    styles: &JournalStyles,
) -> (Gd<ScrollContainer>, Vec<SecretRowNodes>) {
    let mut scroll = make_scroll_page();
    scroll.set_visible(false);
    let mut canvas = Control::new_alloc();
    let count = layout.secrets.len().min(SECRET_SITE_COUNT);
    let total_h = two_col_total_height(count, SECRET_CARD_H_PX);
    canvas.set_custom_minimum_size(Vector2::new(SCROLL_INNER_W_PX, total_h));
    canvas.set_size(Vector2::new(SCROLL_INNER_W_PX, total_h));

    let mut rows = Vec::with_capacity(count);
    for (idx, site) in layout.secrets.iter().take(SECRET_SITE_COUNT).enumerate() {
        let rect = two_col_card_rect(idx, SECRET_CARD_H_PX);
        let mut card = Panel::new_alloc();
        card.set_position(Vector2::new(rect[0], rect[1]));
        card.set_size(Vector2::new(rect[2] - rect[0], rect[3] - rect[1]));
        card.add_theme_stylebox_override("panel", &styles.secret_locked);

        let dist_rgb = atlas_district_color(site.district);
        let dist_col = Color::from_rgb(dist_rgb[0], dist_rgb[1], dist_rgb[2]);
        let dist_pill = build_district_pin_pill(
            site.district.short_label(),
            dist_col,
            Vector2::new(10.0, 9.0),
            98.0,
        );
        card.add_child(&dist_pill);

        let mut kind_icon = make_sticker_icon_rect(
            StickerIcon::Magnifier,
            Vector2::new(112.0, 11.0),
            Vector2::new(16.0, 16.0),
        );
        kind_icon.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.72));
        card.add_child(&kind_icon);

        let hidden_title = match site.kind {
            SecretSiteKind::CaveSystem => "??? — Hidden Cave System",
            SecretSiteKind::SecretArea => "??? — Hidden Secret Area",
        };
        let mut title_label =
            make_bold_label(hidden_title, FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
        title_label.set_position(Vector2::new(132.0, 8.0));
        title_label.set_size(Vector2::new(186.0, 22.0));
        title_label.set_clip_text(true);
        card.add_child(&title_label);

        let mut relic_panel = Panel::new_alloc();
        relic_panel.set_mouse_filter(MouseFilter::IGNORE);
        relic_panel.set_position(Vector2::new(322.0, 8.0));
        relic_panel.set_size(Vector2::new(102.0, 22.0));
        relic_panel.add_theme_stylebox_override("panel", &styles.medal_none);
        let mut relic_icon = make_sticker_icon_rect(
            StickerIcon::Magnifier,
            Vector2::new(5.0, 4.0),
            Vector2::new(14.0, 14.0),
        );
        relic_icon.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.7));
        relic_panel.add_child(&relic_icon);
        let mut relic_label = make_bold_label("HIDDEN", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        relic_label.set_position(Vector2::new(22.0, 0.0));
        relic_label.set_size(Vector2::new(76.0, 22.0));
        relic_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        relic_label.set_vertical_alignment(VerticalAlignment::CENTER);
        relic_panel.add_child(&relic_label);
        card.add_child(&relic_panel);

        let mut body_label = make_label(site.clue, FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
        body_label.set_position(Vector2::new(10.0, 35.0));
        body_label.set_size(Vector2::new(410.0, 58.0));
        body_label.set_autowrap_mode(AutowrapMode::WORD_SMART);
        card.add_child(&body_label);

        let mut go_button = make_action_button(
            "LOCKED",
            FONT_CAPTION_PX,
            match site.kind {
                SecretSiteKind::CaveSystem => &styles.secret_go_cave,
                SecretSiteKind::SecretArea => &styles.secret_go_area,
            },
            &styles.secret_go_hover,
            &styles.secret_go_focus,
            &styles.common.action_pressed,
            &styles.go_disabled,
            Color::WHITE,
            true,
        );
        go_button.set_position(Vector2::new(428.0, 34.0));
        go_button.set_size(Vector2::new(82.0, 36.0));
        go_button.add_theme_color_override("font_disabled_color", rgb(COCOA_MUTED_RGB));
        go_button.add_theme_constant_override("outline_size", 0);
        let _ = attach_button_icon(&mut go_button, StickerIcon::LockBadge, 16.0, 7.0);
        go_button.set_disabled(true);
        card.add_child(&go_button);

        canvas.add_child(&card);
        rows.push(SecretRowNodes {
            fast_travel_pos: site.fast_travel_pos,
            kind: site.kind,
            name: site.name,
            clue: site.clue,
            lore: site.lore,
            relic_name: site.relic_name,
            card,
            kind_icon,
            title_label,
            body_label,
            relic_panel,
            relic_icon,
            relic_label,
            go_button,
            last_state_key: None,
            discovered: false,
        });
    }

    scroll.add_child(&canvas);
    (scroll, rows)
}

impl ActivityJournal {
    /// Builds the hidden `[J]` Journal overlay as a child of `layer` (typically `HudController::layer`).
    pub fn new(layer: &mut Gd<CanvasLayer>, layout: &WorldActivitiesLayout) -> Self {
        let styles = build_styles();

        let mut root = Control::new_alloc();
        root.set_name("ActivityJournalOverlay");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_visible(false);

        let mut dim = ColorRect::new_alloc();
        dim.set_color(rgba(MODAL_DIM_RGB, MODAL_DIM_ALPHA));
        dim.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.add_child(&dim);

        let mut card = Panel::new_alloc();
        set_anchored_rect(
            &mut card,
            [CARD_X_PX, CARD_Y_PX, CARD_X_PX + CARD_W_PX, CARD_Y_PX + CARD_H_PX],
            UiAnchor::Center,
        );
        let card_style = make_modal_board_style();
        card.add_theme_stylebox_override("panel", &card_style);

        add_modal_header_ribbon(&mut card, CARD_W_PX, 46.0);

        let title_icon = make_sticker_icon_rect(
            StickerIcon::Checklist,
            Vector2::new(PAD_X_PX, 16.0),
            Vector2::new(24.0, 24.0),
        );
        card.add_child(&title_icon);

        let mut title = make_bold_label(
            "ISLAND ACTIVITIES, CHALLENGES & TASKS",
            FONT_TITLE_MD_PX,
            rgb(ESPRESSO_INK_RGB),
        );
        title.set_position(Vector2::new(HEADER_TITLE_RECT_PX[0], HEADER_TITLE_RECT_PX[1]));
        title.set_size(Vector2::new(
            HEADER_TITLE_RECT_PX[2] - HEADER_TITLE_RECT_PX[0],
            HEADER_TITLE_RECT_PX[3] - HEADER_TITLE_RECT_PX[1],
        ));
        title.set_vertical_alignment(VerticalAlignment::CENTER);
        title.set_clip_text(true);
        card.add_child(&title);

        let summary_total_w = SUMMARY_PILL_WIDTHS_PX.iter().sum::<f32>()
            + SUMMARY_PILL_GAP_PX * (SUMMARY_PILL_WIDTHS_PX.len() as f32 - 1.0);
        let mut pill_x = HEADER_SUMMARY_RECT_PX[2] - summary_total_w;
        let pill_y = HEADER_SUMMARY_RECT_PX[1];
        let summary_defs: [(StickerIcon, String, Color); 5] = [
            (
                StickerIcon::Checklist,
                format!("0/{TASK_COUNT}"),
                rgb(ESPRESSO_INK_RGB),
            ),
            (
                StickerIcon::Target,
                format!("0/{CHALLENGE_COUNT}"),
                rgb(TEAL_INK_RGB),
            ),
            (
                StickerIcon::CheckeredFlag,
                format!("0/{RACE_COUNT}"),
                rgb(LIME_INK_RGB),
            ),
            (
                StickerIcon::Magnifier,
                format!("0/{SECRET_SITE_COUNT}"),
                rgb(PURPLE_INK_RGB),
            ),
            (StickerIcon::MedalGold, String::from("0"), rgb(GOLD_INK_RGB)),
        ];
        let summary_counter_labels: [Option<Gd<Label>>; 5] = std::array::from_fn(|i| {
            let w = SUMMARY_PILL_WIDTHS_PX[i];
            let (icon, ref init_txt, color) = summary_defs[i];
            let lbl = make_summary_pill(&mut card, pill_x, pill_y, w, icon, init_txt, color);
            pill_x += w + SUMMARY_PILL_GAP_PX;
            lbl
        });

        let mut close_button = make_action_button(
            "Close [J / Esc]",
            FONT_SMALL_PX,
            &styles.common.close_normal,
            &styles.common.close_hover,
            &styles.common.close_focus,
            &styles.common.close_pressed,
            &styles.common.disabled_btn,
            Color::WHITE,
            true,
        );
        close_button.set_focus_mode(FocusMode::NONE);
        close_button.set_position(Vector2::new(
            HEADER_CLOSE_RECT_PX[0],
            HEADER_CLOSE_RECT_PX[1],
        ));
        close_button.set_size(Vector2::new(
            HEADER_CLOSE_RECT_PX[2] - HEADER_CLOSE_RECT_PX[0],
            HEADER_CLOSE_RECT_PX[3] - HEADER_CLOSE_RECT_PX[1],
        ));
        let _ = attach_button_icon(&mut close_button, StickerIcon::CancelCross, 16.0, 8.0);
        card.add_child(&close_button);

        // 4 Tab Buttons across the top of the card.
        let tab_gap = 10.0_f32;
        let tab_w = (CONTENT_W_PX - tab_gap * 3.0) / 4.0;
        let tab_titles = [
            format!("TASKS (0/{TASK_COUNT})"),
            format!("CHALLENGES (0/{CHALLENGE_COUNT})"),
            format!("RACES (0/{RACE_COUNT})"),
            format!("SECRETS (0/{SECRET_SITE_COUNT})"),
        ];
        let tab_buttons: [Gd<Button>; 4] = std::array::from_fn(|idx| {
            let tab = JournalTab::ALL[idx];
            let is_first = idx == 0;
            let mut btn = make_action_button(
                &tab_titles[idx],
                FONT_SMALL_PX,
                &styles.common.tab_inactive,
                &styles.common.tab_hover,
                &styles.common.tab_focus,
                &styles.common.tab_active,
                &styles.common.disabled_btn,
                rgb(COCOA_MUTED_RGB),
                false,
            );
            apply_tab_state(&mut btn, &styles.common, is_first);
            let _ = attach_button_icon(&mut btn, tab_sticker_icon(tab), 18.0, 12.0);
            btn.set_position(Vector2::new(
                PAD_X_PX + idx as f32 * (tab_w + tab_gap),
                TAB_ROW_Y_PX,
            ));
            btn.set_size(Vector2::new(tab_w, TAB_ROW_H_PX));
            card.add_child(&btn);
            btn
        });

        let mut divider = ColorRect::new_alloc();
        divider.set_mouse_filter(MouseFilter::IGNORE);
        divider.set_color(rgba(CARAMEL_BORDER_RGB, 0.55));
        divider.set_position(Vector2::new(DIVIDER_RECT_PX[0], DIVIDER_RECT_PX[1]));
        divider.set_size(Vector2::new(
            DIVIDER_RECT_PX[2] - DIVIDER_RECT_PX[0],
            DIVIDER_RECT_PX[3] - DIVIDER_RECT_PX[1],
        ));
        card.add_child(&divider);

        let mut content_well = Panel::new_alloc();
        content_well.set_mouse_filter(MouseFilter::IGNORE);
        content_well.set_position(Vector2::new(PAD_X_PX - 6.0, CONTENT_Y_PX - 4.0));
        content_well.set_size(Vector2::new(CONTENT_W_PX + 12.0, CONTENT_H_PX + 8.0));
        content_well.add_theme_stylebox_override("panel", &make_recessed_well_style());
        card.add_child(&content_well);

        let (tasks_page, task_rows) = build_tasks_page(&styles.row_normal);
        card.add_child(&tasks_page);

        let (challenges_page, challenge_rows) = build_challenges_page(layout, &styles);
        card.add_child(&challenges_page);

        let (
            races_page,
            section_hint_label,
            race_rows,
            trophies_value_label,
            trophies_bar_fill,
            rings_value_label,
            rings_bar_fill,
            medals_value_label,
            medals_bar_fill,
        ) = build_races_page(layout, &styles);
        card.add_child(&races_page);

        let (secrets_page, secret_rows) = build_secrets_page(layout, &styles);
        card.add_child(&secrets_page);

        let mut footer_left_label = make_label(
            "Arrows / Scroll to browse tasks  •  Complete objectives across the island for bonus pts!",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        footer_left_label.set_position(Vector2::new(FOOTER_LEFT_RECT_PX[0], FOOTER_LEFT_RECT_PX[1]));
        footer_left_label.set_size(Vector2::new(
            FOOTER_LEFT_RECT_PX[2] - FOOTER_LEFT_RECT_PX[0],
            FOOTER_LEFT_RECT_PX[3] - FOOTER_LEFT_RECT_PX[1],
        ));
        card.add_child(&footer_left_label);

        let mut footer_right_label = make_bold_label(
            "[J / Esc] Close  •  [X] Cancel Active Event",
            FONT_SMALL_PX,
            rgb(GOLD_INK_RGB),
        );
        footer_right_label.set_position(Vector2::new(FOOTER_RIGHT_RECT_PX[0], FOOTER_RIGHT_RECT_PX[1]));
        footer_right_label.set_size(Vector2::new(
            FOOTER_RIGHT_RECT_PX[2] - FOOTER_RIGHT_RECT_PX[0],
            FOOTER_RIGHT_RECT_PX[3] - FOOTER_RIGHT_RECT_PX[1],
        ));
        footer_right_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        card.add_child(&footer_right_label);

        root.add_child(&card);
        layer.add_child(&root);

        let challenge_go_len = challenge_rows.len();
        let race_go_len = race_rows.len();
        let secret_go_len = secret_rows.len();

        Self {
            root,
            summary_counter_labels,
            close_button,
            tab_buttons,
            tasks_page,
            challenges_page,
            races_page,
            secrets_page,
            section_hint_label,
            footer_left_label,
            footer_right_label,
            task_rows,
            challenge_rows,
            race_rows,
            secret_rows,
            trophies_value_label,
            trophies_bar_fill,
            rings_value_label,
            rings_bar_fill,
            medals_value_label,
            medals_bar_fill,
            styles,
            visible: false,
            active_tab: JournalTab::Tasks,
            focused_task_idx: 0,
            focused_challenge_idx: 0,
            focused_race_idx: 0,
            focused_secret_idx: 0,
            nav_highlight_active: false,
            force_dirty: true,
            last_revision: 0,
            last_active_event: ActiveEventKey::None,
            last_input_display_rev: None,
            last_focus_key: (0, 0, 0, 0, false),
            prev_close_pressed: false,
            prev_tab_pressed: [false; 4],
            prev_challenge_go_pressed: vec![false; challenge_go_len],
            prev_race_go_pressed: vec![false; race_go_len],
            prev_secret_go_pressed: vec![false; secret_go_len],
            scratch_buf: String::with_capacity(160),
        }
    }

    #[inline]
    fn is_valid(&self) -> bool {
        self.root.is_instance_valid()
            && self.close_button.is_instance_valid()
            && self.tasks_page.is_instance_valid()
            && self.challenges_page.is_instance_valid()
            && self.races_page.is_instance_valid()
            && self.secrets_page.is_instance_valid()
    }

    /// Shows or hides the `[J]` Journal overlay.
    pub fn set_visible(&mut self, visible: bool) {
        if !self.is_valid() {
            self.visible = false;
            return;
        }
        self.root.set_visible(visible);
        if self.visible != visible {
            self.visible = visible;
            self.reset_button_edges();
            if visible {
                self.force_dirty = true;
            }
        }
    }

    /// Returns `true` when the Journal overlay is currently visible.
    #[inline]
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Polls tab switches, Close button, and **GO** fast-travel buttons while the Journal is open.
    ///
    /// Tab switches are applied internally; returns [`Some(JournalAction::Teleport(_))`] or
    /// [`Some(JournalAction::Close)`] when the caller (`app.rs`) needs to act.
    pub fn poll_actions(&mut self) -> Option<JournalAction> {
        if !self.is_valid() {
            self.visible = false;
            return None;
        }
        if !self.visible {
            return None;
        }

        let close_down = self.close_button.is_pressed();
        let close_clicked = close_down && !self.prev_close_pressed;
        self.prev_close_pressed = close_down;
        if close_clicked {
            return Some(JournalAction::Close);
        }

        for tab in JournalTab::ALL {
            let idx = tab.index();
            if !self.tab_buttons[idx].is_instance_valid() {
                continue;
            }
            let down = self.tab_buttons[idx].is_pressed();
            let clicked = down && !self.prev_tab_pressed[idx];
            self.prev_tab_pressed[idx] = down;
            if clicked {
                self.select_tab(tab);
            }
        }

        match self.active_tab {
            JournalTab::Challenges => {
                for (idx, row) in self.challenge_rows.iter().enumerate() {
                    if !row.go_button.is_instance_valid() {
                        continue;
                    }
                    let down = row.go_button.is_pressed();
                    let clicked = down && !self.prev_challenge_go_pressed[idx];
                    self.prev_challenge_go_pressed[idx] = down;
                    if clicked {
                        return Some(JournalAction::Teleport(row.pos));
                    }
                }
            }
            JournalTab::RacesAndCollectibles => {
                for (idx, row) in self.race_rows.iter().enumerate() {
                    if !row.go_button.is_instance_valid() {
                        continue;
                    }
                    let down = row.go_button.is_pressed();
                    let clicked = down && !self.prev_race_go_pressed[idx];
                    self.prev_race_go_pressed[idx] = down;
                    if clicked {
                        return Some(JournalAction::Teleport(row.pos));
                    }
                }
            }
            JournalTab::Secrets => {
                for (idx, row) in self.secret_rows.iter().enumerate() {
                    if !row.go_button.is_instance_valid() {
                        continue;
                    }
                    let down = row.go_button.is_pressed();
                    let clicked = down && !self.prev_secret_go_pressed[idx];
                    self.prev_secret_go_pressed[idx] = down;
                    if clicked && row.discovered {
                        return Some(JournalAction::Teleport(row.fast_travel_pos));
                    }
                }
            }
            JournalTab::Tasks => {}
        }

        None
    }

    /// Handles keyboard and gamepad navigation, tab switching, smooth scrolling, fast-travel
    /// confirm, and close/cancel while the Journal overlay is visible.
    pub fn handle_nav(&mut self, nav: &UiNavState) -> Option<JournalAction> {
        if !self.is_valid() {
            self.visible = false;
            return None;
        }
        if !self.visible {
            return None;
        }
        if nav.cancel {
            return Some(JournalAction::Close);
        }

        if nav.tab_prev || nav.tab_next {
            let count = JournalTab::ALL.len();
            let cur = self.active_tab.index();
            let next_idx = if nav.tab_next {
                (cur + 1) % count
            } else {
                (cur + count - 1) % count
            };
            self.nav_highlight_active = true;
            self.select_tab(JournalTab::ALL[next_idx]);
            self.force_dirty = true;
        }

        if nav.scroll_y.is_finite() && nav.scroll_y.abs() > 0.01 {
            match self.active_tab {
                JournalTab::Tasks => {
                    let max_scroll =
                        (two_col_total_height(self.task_rows.len(), TASK_CARD_H_PX) - CONTENT_H_PX)
                            .max(0.0);
                    let next = step_scroll_offset_px(
                        self.tasks_page.get_v_scroll(),
                        nav.scroll_y,
                        SMOOTH_SCROLL_PX_PER_TICK,
                        Some(max_scroll),
                    );
                    self.tasks_page.set_v_scroll(next);
                }
                JournalTab::Challenges => {
                    let max_scroll = (two_col_total_height(
                        self.challenge_rows.len(),
                        CHALLENGE_CARD_H_PX,
                    ) - CONTENT_H_PX)
                        .max(0.0);
                    let next = step_scroll_offset_px(
                        self.challenges_page.get_v_scroll(),
                        nav.scroll_y,
                        SMOOTH_SCROLL_PX_PER_TICK,
                        Some(max_scroll),
                    );
                    self.challenges_page.set_v_scroll(next);
                }
                JournalTab::Secrets => {
                    let max_scroll =
                        (two_col_total_height(self.secret_rows.len(), SECRET_CARD_H_PX)
                            - CONTENT_H_PX)
                            .max(0.0);
                    let next = step_scroll_offset_px(
                        self.secrets_page.get_v_scroll(),
                        nav.scroll_y,
                        SMOOTH_SCROLL_PX_PER_TICK,
                        Some(max_scroll),
                    );
                    self.secrets_page.set_v_scroll(next);
                }
                JournalTab::RacesAndCollectibles => {}
            }
        }

        if nav.move_x != 0 || nav.move_y != 0 {
            self.nav_highlight_active = true;
            match self.active_tab {
                JournalTab::Tasks => {
                    let next = step_two_col_grid(
                        self.focused_task_idx,
                        self.task_rows.len(),
                        nav.move_x,
                        nav.move_y,
                    );
                    self.focused_task_idx = next;
                    scroll_to_two_col_card(&mut self.tasks_page, next, TASK_CARD_H_PX);
                }
                JournalTab::Challenges => {
                    let next = step_two_col_grid(
                        self.focused_challenge_idx,
                        self.challenge_rows.len(),
                        nav.move_x,
                        nav.move_y,
                    );
                    self.focused_challenge_idx = next;
                    scroll_to_two_col_card(&mut self.challenges_page, next, CHALLENGE_CARD_H_PX);
                }
                JournalTab::RacesAndCollectibles => {
                    let next = step_two_col_grid(
                        self.focused_race_idx,
                        self.race_rows.len(),
                        nav.move_x,
                        nav.move_y,
                    );
                    self.focused_race_idx = next;
                }
                JournalTab::Secrets => {
                    let next = step_two_col_grid(
                        self.focused_secret_idx,
                        self.secret_rows.len(),
                        nav.move_x,
                        nav.move_y,
                    );
                    self.focused_secret_idx = next;
                    scroll_to_two_col_card(&mut self.secrets_page, next, SECRET_CARD_H_PX);
                }
            }
            self.force_dirty = true;
        }

        if nav.confirm {
            return match self.active_tab {
                JournalTab::Challenges => self
                    .challenge_rows
                    .get(self.focused_challenge_idx)
                    .map(|row| JournalAction::Teleport(row.pos)),
                JournalTab::RacesAndCollectibles => self
                    .race_rows
                    .get(self.focused_race_idx)
                    .map(|row| JournalAction::Teleport(row.pos)),
                JournalTab::Secrets => self
                    .secret_rows
                    .get(self.focused_secret_idx)
                    .filter(|row| row.discovered)
                    .map(|row| JournalAction::Teleport(row.fast_travel_pos)),
                JournalTab::Tasks => None,
            };
        }

        None
    }

    /// Refreshes Journal text, progress bars, medal badges, and dynamic input hints when visible
    /// and state changed (dirty-checked on revision, active event, focus, and input display rev).
    pub fn refresh(&mut self, tracker: &ActivityTracker, input: &InputManager) {
        if !self.is_valid() {
            self.visible = false;
            return;
        }
        if !self.visible {
            return;
        }

        let revision = tracker.journal_revision();
        let active_event = if let Some(ch) = tracker.active_challenge() {
            ActiveEventKey::Challenge(ch.id)
        } else if let Some(race) = tracker.active_race() {
            ActiveEventKey::Race(race.id)
        } else {
            ActiveEventKey::None
        };
        let input_rev = input.display_revision();
        if input.active_device() == InputDeviceKind::Gamepad {
            self.nav_highlight_active = true;
        }
        let focus_key = (
            self.focused_task_idx,
            self.focused_challenge_idx,
            self.focused_race_idx,
            self.focused_secret_idx,
            self.nav_highlight_active,
        );

        let input_dirty = self.last_input_display_rev != Some(input_rev);
        if !self.force_dirty
            && !input_dirty
            && self.last_revision == revision
            && self.last_active_event == active_event
            && self.last_focus_key == focus_key
        {
            return;
        }
        self.force_dirty = false;
        self.last_revision = revision;
        self.last_active_event = active_event;
        self.last_focus_key = focus_key;
        if input_dirty {
            self.last_input_display_rev = Some(input_rev);
            self.refresh_input_hints(input);
        }

        self.refresh_header_and_tabs(tracker);
        self.refresh_tasks(tracker);
        self.refresh_challenges(tracker);
        self.refresh_races_and_collectibles(tracker);
        self.refresh_secrets(tracker);
    }

    fn refresh_input_hints(&mut self, input: &InputManager) {
        let device = input.active_device();
        let fam = input.resolved_family();

        self.scratch_buf.clear();
        match device {
            InputDeviceKind::Gamepad => {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("Close [{}]", fam.ui_cancel_label()),
                );
            }
            InputDeviceKind::KeyboardMouse => {
                self.scratch_buf.push_str("Close ");
                input.write_badge(GameAction::ToggleJournal, &mut self.scratch_buf);
                self.scratch_buf.push('/');
                input.write_badge(GameAction::PauseBack, &mut self.scratch_buf);
            }
            InputDeviceKind::Touch => {
                self.scratch_buf.push_str("Close");
            }
        }
        self.close_button.set_text(&self.scratch_buf);

        self.scratch_buf.clear();
        match device {
            InputDeviceKind::Gamepad => {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!(
                        "Press [{}] to fast-travel to selected Start Arch, then ",
                        fam.ui_confirm_label()
                    ),
                );
                input.write_badge(GameAction::Interact, &mut self.scratch_buf);
                self.scratch_buf.push_str(" to race!");
            }
            InputDeviceKind::KeyboardMouse => {
                self.scratch_buf
                    .push_str("Click GO or Enter to fast-travel to a Start Arch, then ");
                input.write_badge(GameAction::Interact, &mut self.scratch_buf);
                self.scratch_buf.push_str(" to race!");
            }
            InputDeviceKind::Touch => {
                self.scratch_buf
                    .push_str("Tap GO to fast-travel to a Start Arch, then tap Bite near it to race!");
            }
        }
        self.section_hint_label.set_text(&self.scratch_buf);

        write_footer_left_hint(&mut self.scratch_buf, self.active_tab, input);
        self.footer_left_label.set_text(&self.scratch_buf);

        self.scratch_buf.clear();
        match device {
            InputDeviceKind::Gamepad => {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("[{}] Close", fam.ui_cancel_label()),
                );
                let len_before = self.scratch_buf.len();
                self.scratch_buf.push_str("  •  ");
                let badge_start = self.scratch_buf.len();
                input.write_badge(GameAction::CancelEvent, &mut self.scratch_buf);
                if &self.scratch_buf[badge_start..] == "[Unbound]" {
                    self.scratch_buf.truncate(len_before);
                } else {
                    self.scratch_buf.push_str(" Cancel Active Event");
                }
            }
            InputDeviceKind::KeyboardMouse => {
                input.write_badge(GameAction::ToggleJournal, &mut self.scratch_buf);
                self.scratch_buf.push_str(" / ");
                input.write_badge(GameAction::PauseBack, &mut self.scratch_buf);
                self.scratch_buf.push_str(" Close");
                let len_before = self.scratch_buf.len();
                self.scratch_buf.push_str("  •  ");
                let badge_start = self.scratch_buf.len();
                input.write_badge(GameAction::CancelEvent, &mut self.scratch_buf);
                if &self.scratch_buf[badge_start..] == "[Unbound]" {
                    self.scratch_buf.truncate(len_before);
                } else {
                    self.scratch_buf.push_str(" Cancel Active Event");
                }
            }
            InputDeviceKind::Touch => {
                self.scratch_buf.push_str("Tap Close to return");
            }
        }
        self.footer_right_label.set_text(&self.scratch_buf);
    }

    fn reset_button_edges(&mut self) {
        self.prev_close_pressed = false;
        self.prev_tab_pressed = [false; 4];
        self.prev_challenge_go_pressed.fill(false);
        self.prev_race_go_pressed.fill(false);
        self.prev_secret_go_pressed.fill(false);
    }

    fn select_tab(&mut self, tab: JournalTab) {
        if self.active_tab == tab || !self.is_valid() {
            return;
        }
        self.active_tab = tab;
        self.tasks_page.set_visible(tab == JournalTab::Tasks);
        self.challenges_page
            .set_visible(tab == JournalTab::Challenges);
        self.races_page
            .set_visible(tab == JournalTab::RacesAndCollectibles);
        self.secrets_page.set_visible(tab == JournalTab::Secrets);
        self.prev_challenge_go_pressed.fill(false);
        self.prev_race_go_pressed.fill(false);
        self.prev_secret_go_pressed.fill(false);

        for candidate in JournalTab::ALL {
            let idx = candidate.index();
            apply_tab_state(&mut self.tab_buttons[idx], &self.styles.common, candidate == tab);
        }
        // Re-run footer/device hint formatting on the next refresh tick for the new active tab.
        self.last_input_display_rev = None;
        self.force_dirty = true;
    }

    fn refresh_header_and_tabs(&mut self, tracker: &ActivityTracker) {
        let tasks_done = tracker.tasks_completed_count();
        let challenges_done = tracker.challenges_completed_count();
        let races_done = tracker.races_completed_count();
        let secrets_done = tracker.secrets_discovered_count();
        let gold_medals = tracker.gold_medals_count();

        let counts: [(usize, Option<usize>); 5] = [
            (tasks_done, Some(TASK_COUNT)),
            (challenges_done, Some(CHALLENGE_COUNT)),
            (races_done, Some(RACE_COUNT)),
            (secrets_done, Some(SECRET_SITE_COUNT)),
            (gold_medals, None),
        ];
        for (i, (done, total)) in counts.into_iter().enumerate() {
            if let Some(lbl) = self.summary_counter_labels[i].as_mut()
                && lbl.is_instance_valid()
            {
                self.scratch_buf.clear();
                if let Some(max) = total {
                    write_fmt(&mut self.scratch_buf, format_args!("{done}/{max}"));
                } else {
                    write_fmt(&mut self.scratch_buf, format_args!("{done}"));
                }
                lbl.set_text(&self.scratch_buf);
            }
        }

        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("TASKS ({tasks_done}/{TASK_COUNT})"),
        );
        self.tab_buttons[JournalTab::Tasks.index()].set_text(&self.scratch_buf);

        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("CHALLENGES ({challenges_done}/{CHALLENGE_COUNT})"),
        );
        self.tab_buttons[JournalTab::Challenges.index()].set_text(&self.scratch_buf);

        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("RACES ({races_done}/{RACE_COUNT})"),
        );
        self.tab_buttons[JournalTab::RacesAndCollectibles.index()].set_text(&self.scratch_buf);

        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("SECRETS ({secrets_done}/{SECRET_SITE_COUNT})"),
        );
        self.tab_buttons[JournalTab::Secrets.index()].set_text(&self.scratch_buf);
    }

    fn refresh_tasks(&mut self, tracker: &ActivityTracker) {
        let views = tracker.all_task_views();
        for (idx, row) in self.task_rows.iter_mut().enumerate() {
            let Some(view) = views.get(idx) else {
                continue;
            };
            let focused = self.nav_highlight_active
                && self.active_tab == JournalTab::Tasks
                && idx == self.focused_task_idx;
            let card_style = match (focused, view.completed) {
                (true, true) => &self.styles.row_focused_done,
                (true, false) => &self.styles.row_focused,
                (false, true) => &self.styles.row_done,
                (false, false) => &self.styles.row_normal,
            };
            row.card.add_theme_stylebox_override("panel", card_style);

            row.done_icon.set_visible(view.completed);
            row.todo_ring.set_visible(!view.completed);
            row.title_label.set_text(view.title);
            row.title_label.add_theme_color_override(
                "font_color",
                if view.completed {
                    rgb(LIME_INK_RGB)
                } else {
                    rgb(ESPRESSO_INK_RGB)
                },
            );

            self.scratch_buf.clear();
            if view.completed {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("DONE (+{})", view.reward_points),
                );
                row.reward_label
                    .add_theme_color_override("font_color", rgb(LIME_INK_RGB));
            } else {
                write_fmt(&mut self.scratch_buf, format_args!("+{} pts", view.reward_points));
                row.reward_label
                    .add_theme_color_override("font_color", rgb(GOLD_INK_RGB));
            }
            row.reward_label.set_text(&self.scratch_buf);

            self.scratch_buf.clear();
            write_task_progress(&mut self.scratch_buf, view.id, view.progress, view.target);
            row.progress_label.set_text(&self.scratch_buf);
            row.progress_label.add_theme_color_override(
                "font_color",
                if view.completed {
                    rgb(LIME_INK_RGB)
                } else if view.progress > 0 {
                    rgb(WARN_INK_RGB)
                } else {
                    rgb(TEAL_INK_RGB)
                },
            );

            let ratio = if view.target > 0 {
                (view.progress as f32 / view.target as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            row.bar_fill
                .set_size(Vector2::new(TASK_BAR_MAX_W_PX * ratio, 8.0));
            row.bar_fill.set_color(if view.completed {
                rgb(EMERALD_RGB)
            } else {
                category_color(view.category)
            });
        }
    }

    fn refresh_challenges(&mut self, tracker: &ActivityTracker) {
        for (idx, row) in self.challenge_rows.iter_mut().enumerate() {
            let Some(view) = tracker.challenge_view(idx) else {
                continue;
            };
            let focused = self.nav_highlight_active
                && self.active_tab == JournalTab::Challenges
                && idx == self.focused_challenge_idx;
            let card_style = match (focused, view.active, view.completed) {
                (true, true, _) => &self.styles.row_focused_active,
                (true, false, true) => &self.styles.row_focused_done,
                (true, false, false) => &self.styles.row_focused,
                (false, true, _) => &self.styles.row_active,
                (false, false, true) => &self.styles.row_done,
                (false, false, false) => &self.styles.row_normal,
            };
            row.card.add_theme_stylebox_override("panel", card_style);

            row.title_label.set_text(view.title);
            update_event_status_icon(
                &mut row.status_icon,
                &mut row.title_label,
                120.0,
                218.0,
                7.0,
                22.0,
                view.active,
                view.completed,
            );
            update_medal_badge(
                &self.styles,
                &mut row.medal_panel,
                &mut row.medal_icon,
                &mut row.medal_label,
                view.best_medal,
            );
        }
    }

    fn refresh_races_and_collectibles(&mut self, tracker: &ActivityTracker) {
        let trophies = tracker.trophies_found_count();
        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("{trophies} / {GOLDEN_TROPHY_COUNT} Collected"),
        );
        self.trophies_value_label.set_text(&self.scratch_buf);
        self.trophies_bar_fill.set_size(Vector2::new(
            COLLECT_BAR_MAX_W_PX * (trophies as f32 / GOLDEN_TROPHY_COUNT as f32).clamp(0.0, 1.0),
            8.0,
        ));

        let rings = tracker.rings_cleared_count();
        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("{rings} / {STUNT_RING_COUNT} Cleared"),
        );
        self.rings_value_label.set_text(&self.scratch_buf);
        self.rings_bar_fill.set_size(Vector2::new(
            COLLECT_BAR_MAX_W_PX * (rings as f32 / STUNT_RING_COUNT as f32).clamp(0.0, 1.0),
            8.0,
        ));

        let gold = tracker.gold_medals_count();
        let events_done = tracker.challenges_completed_count() + tracker.races_completed_count();
        let total_events = CHALLENGE_COUNT + RACE_COUNT;
        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("{gold} Gold  •  {events_done}/{total_events} Events"),
        );
        self.medals_value_label.set_text(&self.scratch_buf);
        self.medals_bar_fill.set_size(Vector2::new(
            COLLECT_BAR_MAX_W_PX * (events_done as f32 / total_events as f32).clamp(0.0, 1.0),
            8.0,
        ));

        for (idx, row) in self.race_rows.iter_mut().enumerate() {
            let Some(view) = tracker.race_view(idx) else {
                continue;
            };
            let focused = self.nav_highlight_active
                && self.active_tab == JournalTab::RacesAndCollectibles
                && idx == self.focused_race_idx;
            let card_style = match (focused, view.active, view.completed) {
                (true, true, _) => &self.styles.row_focused_active,
                (true, false, true) => &self.styles.row_focused_done,
                (true, false, false) => &self.styles.row_focused,
                (false, true, _) => &self.styles.row_active,
                (false, false, true) => &self.styles.row_done,
                (false, false, false) => &self.styles.row_normal,
            };
            row.card.add_theme_stylebox_override("panel", card_style);

            row.title_label.set_text(view.title);
            update_event_status_icon(
                &mut row.status_icon,
                &mut row.title_label,
                120.0,
                230.0,
                8.0,
                22.0,
                view.active,
                view.completed,
            );
            update_medal_badge(
                &self.styles,
                &mut row.medal_panel,
                &mut row.medal_icon,
                &mut row.medal_label,
                view.best_medal,
            );

            self.scratch_buf.clear();
            if let Some(best_secs) = view.best_time_secs {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!(
                        "Best: {best_secs:.2}s ({})  •  Reward: +{} pts",
                        view.best_medal.short_label(),
                        view.reward_points
                    ),
                );
            } else {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("Best: --  •  Reward: +{} pts", view.reward_points),
                );
            }
            row.best_label.set_text(&self.scratch_buf);
        }
    }

    fn refresh_secrets(&mut self, tracker: &ActivityTracker) {
        for (idx, row) in self.secret_rows.iter_mut().enumerate() {
            let discovered = tracker.is_secret_discovered(idx);
            let relic_found = tracker.is_secret_relic_found(idx);
            let focused = self.nav_highlight_active
                && self.active_tab == JournalTab::Secrets
                && idx == self.focused_secret_idx;
            let state_key = (discovered, relic_found, focused);
            if row.last_state_key == Some(state_key) {
                continue;
            }
            row.last_state_key = Some(state_key);
            row.discovered = discovered;

            let card_style = match (discovered, row.kind, focused) {
                (false, _, true) => &self.styles.secret_locked_focused,
                (false, _, false) => &self.styles.secret_locked,
                (true, SecretSiteKind::CaveSystem, true) => &self.styles.secret_cave_focused,
                (true, SecretSiteKind::CaveSystem, false) => &self.styles.secret_cave,
                (true, SecretSiteKind::SecretArea, true) => &self.styles.secret_area_focused,
                (true, SecretSiteKind::SecretArea, false) => &self.styles.secret_area,
            };
            row.card.add_theme_stylebox_override("panel", card_style);

            if discovered {
                set_texture_rect_icon(
                    &mut row.kind_icon,
                    match row.kind {
                        SecretSiteKind::CaveSystem => StickerIcon::Sparkle,
                        SecretSiteKind::SecretArea => StickerIcon::CheckBadge,
                    },
                    1.0,
                );
                row.title_label.set_text(row.name);
                row.title_label.add_theme_color_override(
                    "font_color",
                    match row.kind {
                        SecretSiteKind::CaveSystem => rgb(PURPLE_INK_RGB),
                        SecretSiteKind::SecretArea => rgb(LIME_INK_RGB),
                    },
                );

                self.scratch_buf.clear();
                self.scratch_buf.push_str(row.lore);
                self.scratch_buf.push_str(" (Relic: ");
                self.scratch_buf.push_str(row.relic_name);
                self.scratch_buf.push(')');
                row.body_label.set_text(&self.scratch_buf);
                row.body_label
                    .add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));

                if relic_found {
                    row.relic_panel
                        .add_theme_stylebox_override("panel", &self.styles.medal_gold);
                    set_texture_rect_icon(&mut row.relic_icon, StickerIcon::CheckBadge, 1.0);
                    row.relic_label.set_text("RELIC FOUND");
                    row.relic_label
                        .add_theme_color_override("font_color", rgb(GOLD_INK_RGB));
                } else {
                    row.relic_panel
                        .add_theme_stylebox_override("panel", &self.styles.medal_none);
                    set_texture_rect_icon(&mut row.relic_icon, StickerIcon::Magnifier, 0.8);
                    row.relic_label.set_text("RELIC HIDDEN");
                    row.relic_label
                        .add_theme_color_override("font_color", rgb(COCOA_MUTED_RGB));
                }

                row.go_button.set_disabled(false);
                row.go_button.add_theme_constant_override("outline_size", 2);
                row.go_button.set_text("GO");
                update_button_icon(&mut row.go_button, StickerIcon::CompassGo);
                sync_button_icon_margins(&mut row.go_button);
            } else {
                set_texture_rect_icon(&mut row.kind_icon, StickerIcon::Magnifier, 0.72);
                let hidden_title = match row.kind {
                    SecretSiteKind::CaveSystem => "??? — Hidden Cave System",
                    SecretSiteKind::SecretArea => "??? — Hidden Secret Area",
                };
                row.title_label.set_text(hidden_title);
                row.title_label
                    .add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
                row.body_label.set_text(row.clue);
                row.body_label
                    .add_theme_color_override("font_color", rgb(COCOA_MUTED_RGB));
                row.relic_panel
                    .add_theme_stylebox_override("panel", &self.styles.medal_none);
                set_texture_rect_icon(&mut row.relic_icon, StickerIcon::Magnifier, 0.7);
                row.relic_label.set_text("HIDDEN");
                row.relic_label
                    .add_theme_color_override("font_color", rgb(COCOA_MUTED_RGB));
                row.go_button.set_disabled(true);
                row.go_button.add_theme_constant_override("outline_size", 0);
                row.go_button.set_text("LOCKED");
                update_button_icon(&mut row.go_button, StickerIcon::LockBadge);
                sync_button_icon_margins(&mut row.go_button);
            }
        }
    }
}

fn write_footer_left_hint(buf: &mut String, tab: JournalTab, input: &InputManager) {
    let device = input.active_device();
    let fam = input.resolved_family();
    buf.clear();
    match (tab, device) {
        (JournalTab::Tasks, InputDeviceKind::Gamepad) => {
            write_fmt(
                buf,
                format_args!(
                    "[{}/{}] Tabs  •  [D-Pad/Stick] Browse Tasks",
                    fam.ui_tab_prev_label(),
                    fam.ui_tab_next_label()
                ),
            );
        }
        (JournalTab::Tasks, InputDeviceKind::KeyboardMouse) => {
            buf.push_str("Arrows / Scroll to browse tasks  •  Complete objectives across the island for bonus pts!");
        }
        (JournalTab::Tasks, InputDeviceKind::Touch) => {
            buf.push_str("Tap tabs to switch  •  Scroll tasks & complete objectives across the island!");
        }
        (JournalTab::Challenges, InputDeviceKind::Gamepad) => {
            write_fmt(
                buf,
                format_args!(
                    "[{}/{}] Tabs  •  [D-Pad/Stick] Browse  •  [{}] Go to Beacon  •  ",
                    fam.ui_tab_prev_label(),
                    fam.ui_tab_next_label(),
                    fam.ui_confirm_label()
                ),
            );
            input.write_badge(GameAction::Interact, buf);
            buf.push_str(" Start");
        }
        (JournalTab::Challenges, InputDeviceKind::KeyboardMouse) => {
            buf.push_str("Click GO or Arrows + Enter to fast-travel  •  ");
            input.write_badge(GameAction::Interact, buf);
            buf.push_str(" near a beacon to start");
        }
        (JournalTab::Challenges, InputDeviceKind::Touch) => {
            buf.push_str("Tap GO to fast-travel  •  Tap Bite near a beacon to start");
        }
        (JournalTab::RacesAndCollectibles, InputDeviceKind::Gamepad) => {
            write_fmt(
                buf,
                format_args!(
                    "[{}/{}] Tabs  •  [D-Pad/Stick] Browse  •  [{}] Go to Start Arch  •  ",
                    fam.ui_tab_prev_label(),
                    fam.ui_tab_next_label(),
                    fam.ui_confirm_label()
                ),
            );
            input.write_badge(GameAction::Interact, buf);
            buf.push_str(" Race");
        }
        (JournalTab::RacesAndCollectibles, InputDeviceKind::KeyboardMouse) => {
            buf.push_str("Click GO or Arrows + Enter to fast-travel to a Start Arch  •  ");
            input.write_badge(GameAction::Interact, buf);
            buf.push_str(" to race!");
        }
        (JournalTab::RacesAndCollectibles, InputDeviceKind::Touch) => {
            buf.push_str("Tap GO to fast-travel to a Start Arch  •  Tap Bite to race!");
        }
        (JournalTab::Secrets, InputDeviceKind::Gamepad) => {
            write_fmt(
                buf,
                format_args!(
                    "[{}/{}] Tabs  •  [D-Pad/Stick] Browse  •  [{}] Fast-Travel (Discovered)",
                    fam.ui_tab_prev_label(),
                    fam.ui_tab_next_label(),
                    fam.ui_confirm_label()
                ),
            );
        }
        (JournalTab::Secrets, InputDeviceKind::KeyboardMouse) => {
            buf.push_str("Follow clues to discover hidden sites  •  Click GO on discovered sites to fast-travel");
        }
        (JournalTab::Secrets, InputDeviceKind::Touch) => {
            buf.push_str("Follow clues to discover hidden sites  •  Tap GO on discovered sites to fast-travel");
        }
    }
}

fn scroll_to_two_col_card(scroll: &mut Gd<ScrollContainer>, idx: usize, card_h_px: f32) {
    if !scroll.is_instance_valid() {
        return;
    }
    let rect = two_col_card_rect(idx, card_h_px);
    let cur_scroll = scroll.get_v_scroll() as f32;
    if rect[1] < cur_scroll {
        scroll.set_v_scroll((rect[1] - SCROLL_PAD_TOP_PX).max(0.0) as i32);
    } else if rect[3] > cur_scroll + CONTENT_H_PX - SCROLL_PAD_BOTTOM_PX {
        scroll.set_v_scroll((rect[3] - CONTENT_H_PX + SCROLL_PAD_BOTTOM_PX).max(0.0) as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    #[test]
    fn journal_card_fits_base_viewport_cleanly() {
        assert!(CARD_X_PX >= 0.0 && CARD_X_PX + CARD_W_PX <= BASE_VIEWPORT_W_PX);
        assert!(CARD_Y_PX >= 0.0 && CARD_Y_PX + CARD_H_PX <= BASE_VIEWPORT_H_PX);

        let content_rect = [
            PAD_X_PX,
            CONTENT_Y_PX,
            PAD_X_PX + CONTENT_W_PX,
            CONTENT_Y_PX + CONTENT_H_PX,
        ];
        let tab_gap = 10.0_f32;
        let tab_w = (CONTENT_W_PX - tab_gap * 3.0) / 4.0;
        let chrome: [(&str, [f32; 4]); 11] = [
            ("header_title", HEADER_TITLE_RECT_PX),
            ("header_summary", HEADER_SUMMARY_RECT_PX),
            ("header_close", HEADER_CLOSE_RECT_PX),
            (
                "tab_0",
                [PAD_X_PX, TAB_ROW_Y_PX, PAD_X_PX + tab_w, TAB_ROW_Y_PX + TAB_ROW_H_PX],
            ),
            (
                "tab_1",
                [
                    PAD_X_PX + tab_w + tab_gap,
                    TAB_ROW_Y_PX,
                    PAD_X_PX + tab_w * 2.0 + tab_gap,
                    TAB_ROW_Y_PX + TAB_ROW_H_PX,
                ],
            ),
            (
                "tab_2",
                [
                    PAD_X_PX + (tab_w + tab_gap) * 2.0,
                    TAB_ROW_Y_PX,
                    PAD_X_PX + tab_w * 3.0 + tab_gap * 2.0,
                    TAB_ROW_Y_PX + TAB_ROW_H_PX,
                ],
            ),
            (
                "tab_3",
                [
                    PAD_X_PX + (tab_w + tab_gap) * 3.0,
                    TAB_ROW_Y_PX,
                    PAD_X_PX + CONTENT_W_PX,
                    TAB_ROW_Y_PX + TAB_ROW_H_PX,
                ],
            ),
            ("divider", DIVIDER_RECT_PX),
            ("content", content_rect),
            ("footer_left", FOOTER_LEFT_RECT_PX),
            ("footer_right", FOOTER_RIGHT_RECT_PX),
        ];
        assert!(
            HEADER_SUMMARY_RECT_PX[2] - HEADER_SUMMARY_RECT_PX[0]
                >= SUMMARY_PILL_WIDTHS_PX.iter().sum::<f32>()
                    + SUMMARY_PILL_GAP_PX * (SUMMARY_PILL_WIDTHS_PX.len() as f32 - 1.0),
            "summary pills must fit inside HEADER_SUMMARY_RECT_PX without clipping"
        );
        for (i, &(a_name, a)) in chrome.iter().enumerate() {
            assert!(
                a[0] >= 0.0 && a[2] <= CARD_W_PX + 0.01 && a[1] >= 0.0 && a[3] <= CARD_H_PX + 0.01,
                "journal chrome '{a_name}' out of card bounds: {a:?}"
            );
            for &(b_name, b) in chrome.iter().skip(i + 1) {
                assert!(
                    !rects_overlap(a, b),
                    "journal chrome '{a_name}' and '{b_name}' overlap: {a:?} vs {b:?}"
                );
            }
        }
    }

    #[test]
    fn tasks_and_challenges_grids_have_zero_overlap_and_fit_scroll_width() {
        for (count, card_h) in [
            (TASK_COUNT, TASK_CARD_H_PX),
            (CHALLENGE_COUNT, CHALLENGE_CARD_H_PX),
            (SECRET_SITE_COUNT, SECRET_CARD_H_PX),
        ]
        {
            let total_h = two_col_total_height(count, card_h);
            let rects: Vec<[f32; 4]> = (0..count).map(|i| two_col_card_rect(i, card_h)).collect();
            for (i, r) in rects.iter().enumerate() {
                assert!(r[0] >= 0.0 && r[2] <= SCROLL_INNER_W_PX, "card {i} exceeds scroll width");
                assert!(r[1] >= 0.0 && r[3] <= total_h, "card {i} exceeds scroll height");
                for (j, other) in rects.iter().enumerate().skip(i + 1) {
                    assert!(!rects_overlap(*r, *other), "cards {i} and {j} overlap");
                }
            }
        }
    }

    #[test]
    fn races_and_collectibles_page_fits_without_clipping_or_overlap() {
        let mut rects = Vec::with_capacity(3 + RACE_COUNT);
        for col in 0..3 {
            rects.push(collectible_card_rect(col));
        }
        for idx in 0..RACE_COUNT {
            rects.push(race_card_rect(idx));
        }
        for (i, r) in rects.iter().enumerate() {
            assert!(
                r[0] >= 0.0 && r[2] <= CONTENT_W_PX + 0.01 && r[1] >= 0.0 && r[3] <= CONTENT_H_PX,
                "races/collectibles card {i} clipped outside content viewport: {r:?}"
            );
            for (j, other) in rects.iter().enumerate().skip(i + 1) {
                assert!(
                    !rects_overlap(*r, *other),
                    "races/collectibles cards {i} and {j} overlap: {r:?} vs {other:?}"
                );
            }
        }
    }

    #[test]
    fn task_and_challenge_progress_formatters_render_expected_units() {
        let mut buf = String::with_capacity(64);
        write_task_progress(&mut buf, 0, 7, 15);
        assert_eq!(buf, "7/15");

        buf.clear();
        write_task_progress(&mut buf, 2, 25, 40);
        assert_eq!(buf, "2.5x/4.0x");

        buf.clear();
        write_task_progress(&mut buf, 5, 65, 150);
        assert_eq!(buf, "6.5s/15.0s");

        buf.clear();
        write_task_progress(&mut buf, 17, 240, 600);
        assert_eq!(buf, "240m/600m");

        buf.clear();
        write_challenge_progress(&mut buf, ChallengeGoalKind::AirTimeDecisecs, 18, 35);
        assert_eq!(buf, "1.8s / 3.5s air");

        buf.clear();
        write_challenge_progress(&mut buf, ChallengeGoalKind::PropImpacts, 4, 8);
        assert_eq!(buf, "4 / 8 hits");
    }

    #[test]
    fn journal_two_col_grid_navigation_handles_even_odd_and_wrap() {
        // 14-item Challenges grid (7 rows x 2 cols).
        assert_eq!(step_two_col_grid(0, 14, 1, 0), 1);
        assert_eq!(step_two_col_grid(0, 14, -1, 0), 13);
        assert_eq!(step_two_col_grid(0, 14, 0, 1), 2);
        assert_eq!(step_two_col_grid(0, 14, 0, -1), 12);
        assert_eq!(step_two_col_grid(13, 14, 0, 1), 1);

        // Odd item count clamps cleanly when moving onto partial final row.
        assert_eq!(step_two_col_grid(3, 5, 0, 1), 4);
        assert_eq!(step_two_col_grid(4, 5, 0, 1), 0);
        assert_eq!(step_two_col_grid(1, 5, 0, -1), 4);
        assert_eq!(step_two_col_grid(0, 0, 1, 1), 0);
        assert_eq!(step_two_col_grid(0, 1, 1, 1), 0);
    }
}
