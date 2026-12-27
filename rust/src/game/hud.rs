//! Gameplay HUD, storybook island minimap, 4-corner toy-box clusters, and Master Map overlay
//! (GDExtension bridge).
//!
//! Throttles UI updates to 12 Hz (`HUD_UPDATE_INTERVAL_SECS`), dirty-checks every label/pin/slot
//! state, and reuses scratch `String` buffers so steady-state updates perform zero heap allocations.
//! Uses only standard `Control` / `TextureRect` / `Polygon2D` / `Line2D` drawing so `--headless`
//! verification runs cleanly.

use crate::game::activities::{
    ActivityTracker, CHALLENGE_COUNT, GOLDEN_TROPHY_COUNT, RACE_COUNT, SECRET_SITE_COUNT,
    STUNT_RING_COUNT, SecretSiteKind,
};
use crate::game::activity_journal::write_challenge_progress;
use crate::game::input::{
    ControllerFamily, GameAction, InputDeviceKind, InputManager, InputProfile, UiNavState,
};
use crate::game::manager::ChaosManager;
use crate::game::story::PaToneProfile;
use crate::game::ui_art::{
    PuffyShape, StickerIcon, classify_stunt_popup_icon, clear_ui_art_cache,
    make_active_gold_slot_stylebox, make_minimap_sheen_texture, make_puffy_circle_texture,
    make_puffy_stylebox, make_sticker_icon_rect, make_sticker_texture,
};
use crate::game::ui_theme::{
    ATLAS_BORDER_RGB, ATLAS_BOUNDARY_RGB, ATLAS_CREAM_RGB, ATLAS_HIGHWAY_CASING_RGB,
    ATLAS_HIGHWAY_FILL_RGB, ATLAS_INK_RGB, ATLAS_MUTED_INK_RGB, ATLAS_PARCHMENT_RGB,
    ATLAS_RAIL_RGB, ATLAS_RIVER_BANK_RGB, ATLAS_RIVER_FILL_RGB, ATLAS_ROAD_CASING_RGB,
    ATLAS_ROAD_FILL_RGB, BORDER_HAIRLINE_PX, BORDER_STANDARD_PX, CARAMEL_BORDER_RGB,
    CARD_INNER_RGB, COCOA_MUTED_RGB, CREAM_BASE_RGB, CYAN_RGB, CommonButtonStyles, DANGER_RGB,
    EMERALD_BG_RGB, EMERALD_RGB, ESPRESSO_INK_RGB, FONT_BADGE_PX, FONT_BODY_PX, FONT_CAPTION_PX,
    FONT_COMBO_PX, FONT_SMALL_PX, FONT_SUBHEAD_PX, FONT_TINY_PX, FONT_TITLE_LG_PX,
    FONT_TITLE_MD_PX, FONT_TITLE_SM_PX, GOLD_BG_RGB, GOLD_BRIGHT_RGB, GOLD_RGB, HUD_TRAY_ALPHA,
    LIME_INK_RGB, MODAL_DIM_ALPHA, MODAL_DIM_RGB, PALETTE_BERRY, PALETTE_COMBO, PALETTE_CREAM,
    PALETTE_CREAM_HOVER, PALETTE_GOLD, PALETTE_GOLD_CARD, PALETTE_LIME, PALETTE_ORANGE,
    PALETTE_PURPLE, PALETTE_TEAL, PURPLE_INK_RGB, RADIUS_BADGE_PX, UiAnchor, VIOLET_RGB,
    WARM_OUTLINE_RGB, WARM_SHADOW_RGB, add_modal_header_ribbon, apply_button_styles,
    attach_button_icon, clear_button_icon, clear_ui_theme_cache, make_anchor_root,
    make_atlas_label, make_bold_label, make_box_style, make_bright_label, make_cartouche_style,
    make_cream_label, make_disabled_style, make_focus_style, make_mini_badge_style,
    make_modal_board_style, make_outline_focus_style, make_outline_style, make_styled_panel,
    make_tray_style, make_value_bar_fill, rgb, rgb_hex, rgba, set_anchored_rect,
    set_value_bar_fill, sync_button_icon_margins,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use crate::game::vfx_shaders::VfxShaderPalette;
use crate::player::gear::{GearKind, GearLoadout, GearMask};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::map_render::atlas_district_color;
use crate::world::map::{District, WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W};
use crate::world::materials::MASTER_MAP_TEX_PATH;
use godot::builtin::PackedVector2Array;
use godot::classes::canvas_item::ClipChildrenMode;
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use godot::classes::line_2d::LineJointMode;
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, ImageTexture, Label, Line2D, Material, Node, Panel,
    Polygon2D, RenderingServer, ResourceLoader, Shader, ShaderMaterial, StyleBox, StyleBoxFlat,
    Texture2D, TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;
use std::fmt::{Arguments, Write as _};

/// Baked master map texture width in pixels (canonical match to `materials.rs`).
pub const MAP_IMG_W: u32 = 1024;
/// Baked master map texture height in pixels (canonical match to `materials.rs`).
pub const MAP_IMG_H: u32 = 563;
/// Storybook color-grading shader applied to the top-right HUD minimap when a GPU is available.
const MINIMAP_STORYBOOK_SHADER_PATH: &str = "res://shaders/ui_minimap_storybook.gdshader";

/// Minimum seconds between throttled HUD refreshes (`12 Hz`, inside `10-15 Hz` target).
pub const HUD_UPDATE_INTERVAL_SECS: f32 = 1.0 / 12.0;

// ---------------------------------------------------------------------------
// Canonical 1280×720 4-Corner HUD Rects (shared with `debug::overlay` tests)
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(crate) const SCORE_PANEL_RECT_PX: [f32; 4] = [12.0, 10.0, 260.0, 84.0];
const CHAOS_PILL_RECT_PX: [f32; 4] = [12.0, 10.0, 180.0, 52.0];
const COMBO_PILL_RECT_PX: [f32; 4] = [162.0, 14.0, 256.0, 48.0];
const POPUP_ROW_X_PX: f32 = 14.0;
const POPUP_ROW_Y_PX: f32 = 58.0;
const POPUP_PILL_W_PX: f32 = 68.0;
const POPUP_PILL_H_PX: f32 = 24.0;
const POPUP_PILL_GAP_PX: f32 = 5.0;
const POPUP_SLOT_COUNT: usize = 3;

pub(crate) const MINI_FRAME_RECT_PX: [f32; 4] = [1076.0, 10.0, 1268.0, 128.0];
const MINI_MAP_INSET_PX: f32 = 6.0;
const MINI_MAP_W_PX: f32 = 180.0;
const MINI_MAP_H_PX: f32 = 106.0;
const MINI_MAP_RADIUS_PX: i32 = 13;
const MINI_PIN_W_PX: f32 = 22.0;
const MINI_PIN_H_PX: f32 = 27.0;

pub(crate) const COLLECTIBLES_ROW_RECT_PX: [f32; 4] = [1076.0, 134.0, 1268.0, 158.0];
const COLLECT_PILL_W_PX: f32 = 60.0;
const COLLECT_PILL_H_PX: f32 = 24.0;
const COLLECT_PILL_GAP_PX: f32 = 6.0;

pub(crate) const MP_BADGE_RECT_PX: [f32; 4] = [1076.0, 164.0, 1268.0, 190.0];
/// Maximum number of remote friends pinned simultaneously on minimap & Master Map.
pub const HUD_MAX_REMOTE_FRIENDS: usize = 7;
const MINI_FRIEND_PIN_PX: f32 = 9.0;
const MAP_FRIEND_PIN_PX: f32 = 16.0;

#[cfg(test)]
pub(crate) const ABILITY_CLUSTER_RECT_PX: [f32; 4] = [12.0, 594.0, 184.0, 708.0];
const ABILITY_BTN_DIAM_PX: f32 = 46.0;
const ABILITY_BTN_PAD_PX: u32 = 6;
const ABILITY_ICON_PX: f32 = 28.0;
const ABILITY_BTN_COORDS_PX: [(f32, f32); 5] = [
    (16.0, 598.0),
    (72.0, 598.0),
    (16.0, 654.0),
    (72.0, 654.0),
    (128.0, 654.0),
];

pub(crate) const GEAR_DOCK_RECT_PX: [f32; 4] = [936.0, 642.0, 1268.0, 708.0];
const GEAR_TRAY_H_PX: f32 = 52.0;
const GEAR_SLOT_COUNT: usize = 7;
const GEAR_SLOT_SIZE_PX: f32 = 38.0;
const GEAR_SLOT_GAP_PX: f32 = 7.0;
const GEAR_SLOT_X0_PX: f32 = 948.0;
const GEAR_SLOT_Y_PX: f32 = 649.0;
const GEAR_ICON_PX: f32 = 30.0;
const GEAR_BADGE_W_PX: f32 = 20.0;
const GEAR_BADGE_H_PX: f32 = 17.0;
const GEAR_BADGE_Y_PX: f32 = 689.0;
pub(crate) const GEAR_STATUS_RECT_PX: [f32; 4] = [972.0, 612.0, 1268.0, 636.0];

// Conditional floating top-center / lower-center banners (hidden when idle).
pub(crate) const EVENT_BANNER_RECT_PX: [f32; 4] = [430.0, 10.0, 850.0, 56.0];
const EVENT_BAR_TRACK_W_PX: f32 = 364.0;
const EVENT_BAR_H_PX: f32 = 6.0;
const TOAST_X_PX: f32 = 430.0;
const TOAST_W_PX: f32 = 420.0;
const TOAST_H_PX: f32 = 46.0;
const TOAST_ICON_PX: f32 = 28.0;
const TOAST_ICON_GAP_PX: f32 = 10.0;
const TOAST_SIDE_PAD_PX: f32 = 14.0;
const TOAST_MAX_TEXT_W_PX: f32 =
    TOAST_W_PX - 2.0 * TOAST_SIDE_PAD_PX - TOAST_ICON_PX - TOAST_ICON_GAP_PX;
const TOAST_IDLE_Y_PX: f32 = 10.0;
const TOAST_BELOW_EVENT_Y_PX: f32 = 62.0;
pub(crate) const PROMPT_PANEL_RECT_PX: [f32; 4] = [516.0, 666.0, 764.0, 696.0];
pub(crate) const PA_SUBTITLE_RECT_PX: [f32; 4] = [290.0, 604.0, 920.0, 658.0];
pub(crate) const CONTROLS_HINT_RECT_PX: [f32; 4] = [198.0, 697.0, 922.0, 717.0];
const CONTROLS_HINT_CENTER_X_PX: f32 = (CONTROLS_HINT_RECT_PX[0] + CONTROLS_HINT_RECT_PX[2]) * 0.5;
const CONTROLS_HINT_MAX_W_PX: f32 = CONTROLS_HINT_RECT_PX[2] - CONTROLS_HINT_RECT_PX[0];
const CONTROLS_HINT_MIN_W_PX: f32 = 180.0;
const CONTROLS_HINT_PAD_LEFT_PX: f32 = 10.0;
const CONTROLS_HINT_PAD_RIGHT_PX: f32 = 12.0;
const CONTROLS_HINT_ICON_PX: f32 = 14.0;
const CONTROLS_HINT_ICON_GAP_PX: f32 = 6.0;
const CONTROLS_HINT_TEXT_CUSHION_PX: f32 = 6.0;
const CONTROLS_HINT_DEFAULT_TEXT: &str =
    "WASD Move | [Space] Jump | [E] Bite | [F] Attack | [V] Ability | [K] Controls";

const EVENT_URGENT_THRESHOLD_SECS: f32 = 10.0;
const EVENT_MODE_HIDDEN: u8 = 0;
const EVENT_MODE_CHALLENGE: u8 = 1;
const EVENT_MODE_RACE: u8 = 2;
const TIME_TINT_NONE: u8 = 0;
const TIME_TINT_SLOW: u8 = 1;
const TIME_TINT_FROZEN: u8 = 2;
const SCREEN_FX_ACTIVE_EPSILON: f32 = 0.001;
const SCREEN_FX_DIRTY_EPSILON: f32 = 0.0005;
const SCREEN_FX_DEFAULT_FLASH_RGB: [f32; 3] = [1.0, 0.88, 0.35];

#[inline]
const fn time_tint_mode_to_shader_mode(time_tint_mode: u8) -> i32 {
    match time_tint_mode {
        TIME_TINT_SLOW => 1,
        TIME_TINT_FROZEN => 2,
        _ => 0,
    }
}

#[inline]
fn clamp_screen_fx_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[inline]
fn clamp_screen_fx_rgb(color: [f32; 3]) -> [f32; 3] {
    [
        clamp_screen_fx_unit(color[0]),
        clamp_screen_fx_unit(color[1]),
        clamp_screen_fx_unit(color[2]),
    ]
}

#[inline]
fn is_screen_fx_active(
    time_mode: i32,
    speed_lines: f32,
    flash_strength: f32,
    ripple_progress: f32,
    story_celebration: bool,
) -> bool {
    time_mode != 0
        || speed_lines > SCREEN_FX_ACTIVE_EPSILON
        || flash_strength > SCREEN_FX_ACTIVE_EPSILON
        || ripple_progress > SCREEN_FX_ACTIVE_EPSILON
        || story_celebration
}
const MAP_CHALLENGE_MARKER_PX: f32 = 8.0;
const MAP_RACE_MARKER_PX: f32 = 9.0;
const MAP_SECRET_MARKER_PX: f32 = 12.0;

// Base 1280×720 storybook Master Map card & viewport (`1076 / 592 = 1.8176`, matching `4.0 / 2.2`).
const MAP_CARD_X_PX: f32 = 70.0;
const MAP_CARD_Y_PX: f32 = 32.0;
const MAP_CARD_W_PX: f32 = 1140.0;
const MAP_CARD_H_PX: f32 = 656.0;
const MAP_ORIGIN_X_PX: f32 = 32.0;
const MAP_ORIGIN_Y_PX: f32 = 44.0;
const MAP_VIEW_W_PX: f32 = 1076.0;
const MAP_VIEW_H_PX: f32 = 592.0;

const MAP_PIN_W_PX: f32 = 22.0;
const MAP_PIN_H_PX: f32 = 18.0;
const MAP_PIN_MARKER_H_PX: f32 = 26.0;
const MAP_PIN_CHECK_ICON_PX: f32 = 11.0;
const MAP_PIN_CHECK_LEFT_PAD_PX: f32 = 2.5;
const MAP_HINT_BAND_LEFT_PX: f32 = 420.0;
const MAP_HINT_BAND_RIGHT_PX: f32 = 956.0;
const MAP_HINT_ICON_PX: f32 = 18.0;
const MAP_HINT_ICON_GAP_PX: f32 = 6.0;
const MAP_HINT_MAX_TEXT_W_PX: f32 =
    MAP_HINT_BAND_RIGHT_PX - MAP_HINT_BAND_LEFT_PX - MAP_HINT_ICON_PX - MAP_HINT_ICON_GAP_PX;
const MAP_HINT_DEFAULT_TEXT: &str = "Click pin / Arrows + Enter to Fast-Travel  •  M / Esc Close";
const MAP_ANCHOR_DOT_PX: f32 = 4.5;
const MAP_LEADER_THICK_PX: f32 = 1.4;
const MAP_LEADER_MIN_LEN_PX: f32 = 4.0;
const PIN_QUANT_SCALE: f32 = 4.0;
const PIN_STATE_UNSET: u8 = u8::MAX;
const PIN_STATE_UNDISCOVERED: u8 = 0;
const PIN_STATE_DISCOVERED: u8 = 1;
const PIN_STATE_HOARDED: u8 = 2;

const COMPASS_CENTER_X_PX: f32 = 87.0;
const COMPASS_CENTER_Y_PX: f32 = 102.0;
const COMPASS_OUTER_R_PX: f32 = 30.0;
const COMPASS_INNER_R_PX: f32 = 22.0;
#[cfg(test)]
const COMPASS_BOUNDS_PX: [f32; 4] = [46.0, 52.0, 128.0, 144.0];

const SCALE_BAR_RECT_PX: [f32; 4] = [42.0, 574.0, 294.0, 626.0];
const SCALE_BAR_INNER_W_PX: f32 = 224.0;
const LEGEND_RECT_PX: [f32; 4] = [860.0, 470.0, 1100.0, 630.0];
const LEGEND_DIV_X_PX: f32 = 134.0;
const LEGEND_LEFT_TEXT_X_PX: f32 = 30.0;
const LEGEND_LEFT_DIV_GAP_PX: f32 = 7.0;

const GEAR_DOCK_ICONS: [StickerIcon; GEAR_SLOT_COUNT] = [
    StickerIcon::GearRedSoloCup,
    StickerIcon::GearRollerSkates,
    StickerIcon::GearGoldenLadle,
    StickerIcon::GearHardHat,
    StickerIcon::GearSpaceHelmet,
    StickerIcon::GearSodaJetpack,
    StickerIcon::GearCaptainHat,
];

struct DistrictBadgeSpec {
    district: District,
    label: &'static str,
    rect: [f32; 4],
}

const DISTRICT_BADGES: [DistrictBadgeSpec; 7] = [
    DistrictBadgeSpec {
        district: District::Frontier,
        label: "FRONTIER (PLSS)",
        rect: [176.0, 344.0, 286.0, 366.0],
    },
    DistrictBadgeSpec {
        district: District::Rural,
        label: "RURAL (T2)",
        rect: [368.0, 224.0, 444.0, 246.0],
    },
    DistrictBadgeSpec {
        district: District::Rurban,
        label: "RURBAN",
        rect: [492.0, 228.0, 558.0, 250.0],
    },
    DistrictBadgeSpec {
        district: District::Suburban,
        label: "SUBURBAN (T3)",
        rect: [594.0, 392.0, 692.0, 414.0],
    },
    DistrictBadgeSpec {
        district: District::PeriUrban,
        label: "PERI-URBAN",
        rect: [696.0, 344.0, 776.0, 366.0],
    },
    DistrictBadgeSpec {
        district: District::Urban,
        label: "URBAN (T4)",
        rect: [808.0, 304.0, 884.0, 326.0],
    },
    DistrictBadgeSpec {
        district: District::Megalopolis,
        label: "MEGALOPOLIS (T5/T6)",
        rect: [922.0, 208.0, 1054.0, 230.0],
    },
];

fn map_pin_layout(id: LandmarkId) -> (f32, f32, f32) {
    match id {
        LandmarkId::FireLookout => (0.0, 0.0, 58.0),
        LandmarkId::PineRidgeCampground => (0.0, -10.0, 76.0),
        LandmarkId::WildernessLodge => (0.0, 0.0, 54.0),
        LandmarkId::HistoricCaveMine => (-22.0, -24.0, 66.0),
        LandmarkId::ScenicFallsViewpoint => (0.0, -8.0, 76.0),
        LandmarkId::TimberMill => (0.0, 0.0, 72.0),
        LandmarkId::RedBarnWindmill => (-14.0, -4.0, 60.0),
        LandmarkId::AppleOrchardMarket => (-10.0, 14.0, 58.0),
        LandmarkId::EquestrianRanch => (-8.0, 0.0, 52.0),
        LandmarkId::RiverKayakPicnic => (0.0, 6.0, 68.0),
        LandmarkId::CoveredBridge => (-6.0, 0.0, 52.0),
        LandmarkId::CountryFairground => (0.0, -16.0, 68.0),
        LandmarkId::BotanicalGarden => (0.0, 0.0, 82.0),
        LandmarkId::HeritageAmphitheater => (18.0, 12.0, 82.0),
        LandmarkId::GolfCourseClubhouse => (16.0, 0.0, 66.0),
        LandmarkId::WaterTower => (4.0, -8.0, 76.0),
        LandmarkId::CulDeSacsPools => (20.0, 4.0, 74.0),
        LandmarkId::StripMall => (0.0, 4.0, 66.0),
        LandmarkId::SuburbanSkatePark => (0.0, 26.0, 70.0),
        LandmarkId::FoodTruckPlaza => (-14.0, -18.0, 74.0),
        LandmarkId::Planetarium => (-12.0, 0.0, 76.0),
        LandmarkId::CityArtMuseum => (-50.0, -14.0, 72.0),
        LandmarkId::FountainSquare => (20.0, -14.0, 62.0),
        LandmarkId::ClockTowerPlaza => (-16.0, 14.0, 74.0),
        LandmarkId::SeafoodMarket => (-14.0, 20.0, 74.0),
        LandmarkId::BoardwalkMarina => (16.0, -12.0, 56.0),
        LandmarkId::Aquarium => (8.0, -10.0, 64.0),
        LandmarkId::ArcadeBazaar => (-44.0, 14.0, 78.0),
        LandmarkId::CoastalLighthouse => (0.0, -6.0, 72.0),
        LandmarkId::ObservationDome => (-4.0, 2.0, 68.0),
        LandmarkId::HistoricFort => (-42.0, 0.0, 64.0),
        LandmarkId::CarnivalPier => (0.0, -16.0, 62.0),
        LandmarkId::MetroSkybridgePlaza => (-22.0, 6.0, 74.0),
    }
}

/// Navigation action emitted by [`HudController::handle_map_nav`] or [`HudController::poll_map_click`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MapNavAction {
    /// Player confirmed fast-travel to the selected landmark pin.
    Teleport(LandmarkId),
    /// Player confirmed fast-travel to an explicit world coordinate (e.g., discovered secret site).
    TeleportPos([f32; 3]),
    /// Player pressed Back/Cancel to close the Master Map overlay.
    Close,
}

/// Remote multiplayer friend marker displayed in the top-right HUD minimap and `[M]` Master Map.
#[derive(Debug, Clone, PartialEq)]
pub struct HudRemoteFriend {
    pub id: u16,
    pub pos: Vector3,
    pub color_rgb: [f32; 3],
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MpBadgeDirtyKey {
    active: bool,
    is_host: bool,
    player_count: usize,
    max_players: usize,
    ping_ms: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MpFriendPinState {
    visible: bool,
    uv_q: (i32, i32),
    color_q: (u8, u8, u8),
}

impl Default for MpFriendPinState {
    fn default() -> Self {
        Self {
            visible: false,
            uv_q: (i32::MIN, i32::MIN),
            color_q: (0, 0, 0),
        }
    }
}

/// Contextual Pack 2 / Pack 3 active wearable gizmo badge shown in the compact HUD status pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pack2HudHint {
    /// No special active gizmo state.
    #[default]
    None,
    /// Psi-Crane is holding props/NPCs — second `[V]` press slams them forward.
    PsiCraneReady,
    /// Mjolnir Plush-Hammer is pinned in the world — second `[V]` press recalls with thunder.
    MjolnirPinned,
    /// Both Orange and Teal wormhole portals are placed and linked.
    PortalsLinked,
    /// Ferretzilla Kaiju mode is active at `scale_tenths / 10.0` scale (e.g., `25` = `2.5x`).
    Ferretzilla { scale_tenths: u8 },
    /// Cotton-Candy Katamari is rolling and sticking objects.
    KatamariRolling,
    /// Nano-Noodle Shrink Helmet is active at `scale_pct / 100.0` scale (e.g., `35` = `0.35x`).
    NanoNoodle { scale_pct: u8 },
    /// Phase-Shift Cyber-Visor intangible ghost-walk is active.
    PhaseShift,
    /// Elastic-Noodle Harness is anchored — second `[V]` press snaps forward.
    ElasticAnchored,
    /// Pocket-Void Backpack is inhaling clutter — second `[V]` press supernova-belches it.
    PocketVoid,
    /// Espresso IV Pack overcaffeinated `1.9x` rush is active.
    EspressoHyper,
    /// Hard-Light Paws Tron ribbon wall emission is active.
    LightCycle,
}

/// No active Pack 4 contextual gizmo HUD hint.
pub const PACK4_HINT_NONE: u8 = 0;
/// `JugglerJesterCap` is juggling targets overhead — second `[V]` press spikes top target.
pub const PACK4_HINT_JUGGLER_SPIKE: u8 = 1;
/// `ZiplineSpoolPack` Post A is anchored — second `[V]` press places Post B and spans cable.
pub const PACK4_HINT_ZIPLINE_POST_B: u8 = 2;
/// `VelcroStackSocks` tower is stacked — second `[V]` press kicks the tower forward.
pub const PACK4_HINT_VELCRO_KICK: u8 = 3;
/// `AnglerFishingRod` bobber has hooked a target — second `[V]` press reels them in.
pub const PACK4_HINT_FISHING_REEL: u8 = 4;
/// `MoleMinerHelmet` subterranean burrow is active — steer the dirt mound before eruption.
pub const PACK4_HINT_MOLE_BURROW: u8 = 5;
/// `ChopperBeanie` VTOL helicopter hover-flight is active.
pub const PACK4_HINT_CHOPPER_HOVER: u8 = 6;
/// `CircusStiltPaws` telescoping circus stilts mode is active.
pub const PACK4_HINT_CIRCUS_STILTS: u8 = 7;
/// `MeteorCraterBoots` comet targeting hover is active — steer impact point.
pub const PACK4_HINT_METEOR_HOVER: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GearDockDirtyKey {
    equipped_mask: GearMask,
    active_idx: u8,
    cooldown_tenths: u32,
    time_tint_mode: u8,
    world_time_scale_pct: u16,
    time_queued_hits: u32,
    active_splatien_count: u8,
    pack2_gizmo_hint: Pack2HudHint,
    pack4_gizmo_hint: u8,
    input_rev: u64,
    in_water: bool,
    is_underwater: bool,
    water_depth_tenths: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveEventBannerKey {
    Hidden,
    Challenge {
        id: usize,
        progress: u32,
        target: u32,
        remaining_tenths: u32,
    },
    Race {
        id: usize,
        next_gate_index: usize,
        total_gates: usize,
        remaining_tenths: u32,
        elapsed_tenths: u32,
    },
}

struct PopupPillNodes {
    panel: Gd<Panel>,
    icon: Gd<TextureRect>,
    label: Gd<Label>,
    last_seq: Option<u64>,
    last_points: Option<u32>,
    last_icon: Option<StickerIcon>,
    pop_in_secs: f32,
}

struct AbilityButtonNodes {
    action: GameAction,
    dome: Gd<TextureRect>,
    icon_rect: Gd<TextureRect>,
    keycap_panel: Gd<Panel>,
    keycap_label: Gd<Label>,
    press_t: f32,
}

struct GearDockSlotNodes {
    frame: Gd<Panel>,
    cooldown_overlay: Gd<ColorRect>,
    equipped_pip: Gd<Panel>,
    badge_panel: Gd<Panel>,
    badge_label: Gd<Label>,
    last_state: u8, // 0=idle, 1=equipped, 2=active
}

struct MasterMapWidgets {
    overlay: Gd<Control>,
    close_button: Gd<Button>,
    player_pin: Gd<TextureRect>,
    hint_label: Gd<Label>,
    hint_icon: Gd<TextureRect>,
    buttons: Vec<(LandmarkId, Gd<Button>)>,
    pin_normal_style: Gd<StyleBox>,
    pin_discovered_style: Gd<StyleBox>,
    pin_hoarded_style: Gd<StyleBox>,
    pin_selected_style: Gd<StyleBox>,
    pin_hover_style: Gd<StyleBox>,
    pin_focus_style: Gd<StyleBox>,
    pin_pressed_style: Gd<StyleBox>,
    challenge_markers: Vec<Gd<Panel>>,
    race_markers: Vec<Gd<Panel>>,
    challenge_open_style: Gd<StyleBox>,
    challenge_done_style: Gd<StyleBox>,
    race_open_style: Gd<StyleBox>,
    race_done_style: Gd<StyleBox>,
    secret_buttons: Vec<Gd<Button>>,
    secret_cave_style: Gd<StyleBox>,
    secret_area_style: Gd<StyleBox>,
    secrets_legend_label: Gd<Label>,
    friend_buttons: [Gd<Button>; HUD_MAX_REMOTE_FRIENDS],
    friend_styles: [Gd<StyleBoxFlat>; HUD_MAX_REMOTE_FRIENDS],
}

pub struct HudController {
    pub layer: Gd<CanvasLayer>,
    screen_fx_root: Gd<Control>,
    hud_chrome_root: Gd<Control>,
    bottom_left_root: Gd<Control>,
    bottom_right_root: Gd<Control>,
    gameplay_hud_visible: bool,
    touch_controls_visible: bool,
    prewarm_active: bool,
    prewarm_map_rect: Option<Gd<TextureRect>>,
    time_tint_rect: Gd<ColorRect>,
    screen_fx_mat: Gd<ShaderMaterial>,
    last_screen_fx_visible: bool,
    last_fx_time_mode: i32,
    last_fx_speed_lines: f32,
    last_fx_flash: f32,
    last_fx_flash_rgb: [f32; 3],
    last_fx_ripple: f32,
    story_celebration_active: bool,
    time_border_panel: Gd<Panel>,
    time_slow_border_style: Gd<StyleBox>,
    time_frozen_border_style: Gd<StyleBox>,
    // Top-left cluster
    chaos_pill: Gd<Panel>,
    combo_pill: Gd<Panel>,
    combo_flame_icon: Gd<TextureRect>,
    score_label: Gd<Label>,
    combo_label: Gd<Label>,
    displayed_score: u64,
    target_score: u64,
    chaos_pop_secs: f32,
    combo_pop_secs: f32,
    combo_flame_hot: bool,
    popup_pills: [PopupPillNodes; POPUP_SLOT_COUNT],
    popup_textures: [Option<Gd<ImageTexture>>; 6],
    // Top-right cluster
    mini_player_pin: Gd<TextureRect>,
    mini_pin_base_pos: Vector2,
    map_pin_base_pos: Vector2,
    trophies_label: Gd<Label>,
    rings_label: Gd<Label>,
    dens_label: Gd<Label>,
    // Multiplayer badge & friend pin pools (minimap + Master Map)
    mp_badge_panel: Gd<Panel>,
    mp_badge_icon: Gd<TextureRect>,
    mp_badge_label: Gd<Label>,
    mp_host_tex: Option<Gd<ImageTexture>>,
    mp_client_tex: Option<Gd<ImageTexture>>,
    last_mp_badge_key: MpBadgeDirtyKey,
    mini_friend_pins: [Gd<Panel>; HUD_MAX_REMOTE_FRIENDS],
    mini_friend_styles: [Gd<StyleBoxFlat>; HUD_MAX_REMOTE_FRIENDS],
    map_friend_buttons: [Gd<Button>; HUD_MAX_REMOTE_FRIENDS],
    map_friend_styles: [Gd<StyleBoxFlat>; HUD_MAX_REMOTE_FRIENDS],
    map_friend_ids: [u16; HUD_MAX_REMOTE_FRIENDS],
    map_friend_names: [String; HUD_MAX_REMOTE_FRIENDS],
    last_mp_friend_states: [MpFriendPinState; HUD_MAX_REMOTE_FRIENDS],
    mp_badge_buf: String,
    // Bottom-left staggered ability cluster
    ability_buttons: [AbilityButtonNodes; 5],
    // Bottom-right 7-slot gadget dock + floating sparkles + conditional status pill
    gear_slots: [GearDockSlotNodes; GEAR_SLOT_COUNT],
    gear_slot_idle_style: Gd<StyleBox>,
    gear_slot_equipped_style: Gd<StyleBox>,
    gear_slot_active_style: Gd<StyleBox>,
    gear_badge_idle_style: Gd<StyleBox>,
    gear_badge_active_style: Gd<StyleBox>,
    gear_sparkles: [Gd<TextureRect>; 4],
    gear_sparkle_active_slot: Option<usize>,
    active_slot_pop_secs: f32,
    active_ability_max_cooldown_secs: f32,
    sparkle_phase_secs: f32,
    gear_status_panel: Gd<Panel>,
    gear_status_icon: Gd<TextureRect>,
    gear_status_label: Gd<Label>,
    gear_status_textures: [Option<Gd<ImageTexture>>; 3],
    last_gear_status_icon_kind: u8,
    gear_status_cream_style: Gd<StyleBox>,
    gear_status_slow_style: Gd<StyleBox>,
    gear_status_frozen_style: Gd<StyleBox>,
    last_gear_status_mode: u8,
    // Conditional banners / toast / prompt
    event_panel: Gd<Panel>,
    event_icon: Gd<TextureRect>,
    event_challenge_tex: Option<Gd<ImageTexture>>,
    event_race_tex: Option<Gd<ImageTexture>>,
    event_bar_fill: Gd<ColorRect>,
    event_title: Gd<Label>,
    event_timer: Gd<Label>,
    event_sub: Gd<Label>,
    cancel_hint_icon: Gd<TextureRect>,
    cancel_hint_label: Gd<Label>,
    last_cancel_hint_visible: bool,
    event_challenge_style: Gd<StyleBox>,
    event_race_style: Gd<StyleBox>,
    toast_panel: Gd<Panel>,
    toast_icon: Gd<TextureRect>,
    toast_textures: [Option<Gd<ImageTexture>>; 8],
    last_toast_icon: Option<StickerIcon>,
    toast_title: Gd<Label>,
    toast_sub: Gd<Label>,
    prompt_panel: Gd<Panel>,
    prompt_label: Gd<Label>,
    controls_hint_panel: Gd<Panel>,
    controls_hint_icon: Gd<TextureRect>,
    controls_hint_label: Gd<Label>,
    device_icons: [Option<Gd<ImageTexture>>; 3],
    last_controls_device: Option<InputDeviceKind>,
    pa_subtitle_panel: Gd<Panel>,
    pa_subtitle_label: Gd<Label>,
    pa_style_polite: Gd<StyleBox>,
    pa_style_cracked: Gd<StyleBox>,
    pa_style_whispering: Gd<StyleBox>,
    pa_style_celebratory: Gd<StyleBox>,
    // Storybook Master Map overlay
    pub map_overlay: Gd<Control>,
    map_close_button: Gd<Button>,
    map_player_pin: Gd<TextureRect>,
    map_hint_label: Gd<Label>,
    map_hint_icon: Gd<TextureRect>,
    map_buttons: Vec<(LandmarkId, Gd<Button>)>,
    map_pin_normal_style: Gd<StyleBox>,
    map_pin_discovered_style: Gd<StyleBox>,
    map_pin_hoarded_style: Gd<StyleBox>,
    map_pin_selected_style: Gd<StyleBox>,
    map_pin_hover_style: Gd<StyleBox>,
    map_pin_focus_style: Gd<StyleBox>,
    map_pin_pressed_style: Gd<StyleBox>,
    selected_landmark: LandmarkId,
    last_styled_selected_landmark: Option<LandmarkId>,
    last_nearest_landmark: LandmarkId,
    map_challenge_markers: Vec<Gd<Panel>>,
    map_race_markers: Vec<Gd<Panel>>,
    map_challenge_open_style: Gd<StyleBox>,
    map_challenge_done_style: Gd<StyleBox>,
    map_race_open_style: Gd<StyleBox>,
    map_race_done_style: Gd<StyleBox>,
    map_activity_markers_positioned: bool,
    last_map_challenge_done: [bool; CHALLENGE_COUNT],
    last_map_race_done: [bool; RACE_COUNT],
    map_secret_buttons: Vec<Gd<Button>>,
    map_secret_positions: [[f32; 3]; SECRET_SITE_COUNT],
    map_secret_cave_style: Gd<StyleBox>,
    map_secret_area_style: Gd<StyleBox>,
    map_secrets_legend_label: Gd<Label>,
    last_map_secret_visible: [bool; SECRET_SITE_COUNT],
    last_map_secrets_count: Option<usize>,
    pub map_visible: bool,
    // Dirty-checking state
    hud_accum_secs: f32,
    force_dirty: bool,
    last_input_display_rev: Option<u64>,
    last_score: Option<u64>,
    last_combo_mult: Option<u32>,
    last_collectibles: Option<(usize, usize, usize)>,
    last_event_key: ActiveEventBannerKey,
    last_event_mode: u8,
    last_event_urgent: bool,
    last_toast_visible: bool,
    toast_pop_secs: f32,
    last_gear_key: Option<GearDockDirtyKey>,
    active_ability_cooldown_tenths: u32,
    world_time_scale_pct: u16,
    time_tint_mode: u8,
    last_applied_time_tint_mode: u8,
    time_queued_hits: u32,
    active_splatien_count: u8,
    pack2_gizmo_hint: Pack2HudHint,
    pack4_gizmo_hint: u8,
    in_water: bool,
    is_underwater: bool,
    water_depth_tenths: u16,
    last_prompt_visible: bool,
    prompt_pop_secs: f32,
    last_pa_subtitle_visible: bool,
    last_pa_tone: Option<PaToneProfile>,
    cinematic_hud_suppressed: bool,
    last_pin_uv_q: Option<(i32, i32)>,
    last_map_pin_states: [u8; LandmarkId::COUNT],
    // Reusable scratch strings (zero steady-state allocs)
    score_buf: String,
    combo_buf: String,
    popup_buf: String,
    collect_buf: String,
    event_title_buf: String,
    event_sub_buf: String,
    event_timer_buf: String,
    cancel_hint_buf: String,
    toast_title_buf: String,
    toast_sub_buf: String,
    gear_status_buf: String,
    keycap_buf: String,
    map_hint_buf: String,
    controls_hint_buf: String,
    prompt_buf: String,
    pa_subtitle_buf: String,
    pin_buf: String,
}

struct PaToneColors {
    bg_rgb: [f32; 3],
    bg_alpha: f32,
    border_rgb: [f32; 3],
    text_rgb: [f32; 3],
}

const fn pa_tone_colors(tone: PaToneProfile) -> PaToneColors {
    match tone {
        PaToneProfile::Polite => PaToneColors {
            bg_rgb: rgb_hex(0x1E2832),
            bg_alpha: 0.90,
            border_rgb: rgb_hex(0x8DE0C8),
            text_rgb: rgb_hex(0xF7FAF9),
        },
        PaToneProfile::Cracked => PaToneColors {
            bg_rgb: rgb_hex(0x28221D),
            bg_alpha: 0.92,
            border_rgb: rgb_hex(0xF2B857),
            text_rgb: rgb_hex(0xFFF0D4),
        },
        PaToneProfile::Whispering => PaToneColors {
            bg_rgb: rgb_hex(0x232E3B),
            bg_alpha: 0.78,
            border_rgb: rgb_hex(0x8BA7C4),
            text_rgb: rgb_hex(0xDCE6F2),
        },
        PaToneProfile::Celebratory => PaToneColors {
            bg_rgb: rgb_hex(0x2E2414),
            bg_alpha: 0.92,
            border_rgb: rgb_hex(0xFFD44D),
            text_rgb: rgb_hex(0xFFF7CC),
        },
    }
}

fn make_pa_subtitle_style(tone: PaToneProfile) -> Gd<StyleBox> {
    let c = pa_tone_colors(tone);
    let mut sb = make_box_style(
        rgba(c.bg_rgb, c.bg_alpha),
        rgb(c.border_rgb),
        BORDER_STANDARD_PX,
        16,
        0.0,
    );
    sb.set_shadow_color(rgba(rgb_hex(0x0D131A), 0.40));
    sb.set_shadow_size(4);
    sb.set_shadow_offset(Vector2::new(0.0, 2.0));
    sb.upcast::<StyleBox>()
}

fn write_fmt(buf: &mut String, args: Arguments<'_>) {
    if buf.write_fmt(args).is_err() {
        debug_assert!(false, "formatting into an in-memory String cannot fail");
    }
}

fn popup_icon_slot(icon: StickerIcon) -> usize {
    match icon {
        StickerIcon::PopupSodaCup => 0,
        StickerIcon::PopupBurger => 1,
        StickerIcon::PopupPaw => 2,
        StickerIcon::PopupWheel => 3,
        StickerIcon::Trophy => 4,
        _ => 5,
    }
}

/// ASCII case-insensitive substring check with zero heap allocations.
fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() {
        return true;
    }
    if nb.len() > hb.len() {
        return false;
    }
    hb.windows(nb.len())
        .any(|w| w.eq_ignore_ascii_case(nb))
}

/// Selects a contextual sticker icon for a zone banner or achievement/discovery toast title.
fn classify_toast_icon(title: &str) -> StickerIcon {
    if contains_ascii_ci(title, "HOARD")
        || contains_ascii_ci(title, "STASHED")
        || contains_ascii_ci(title, " DEN")
    {
        StickerIcon::HoardDen
    } else if contains_ascii_ci(title, "HERO CHAOS ZONE")
        || contains_ascii_ci(title, "ZONE:")
        || contains_ascii_ci(title, "DISTRICT")
    {
        StickerIcon::PawMapPin
    } else if contains_ascii_ci(title, "SECRET")
        || contains_ascii_ci(title, "CAVE")
        || contains_ascii_ci(title, "HIDDEN")
    {
        StickerIcon::Magnifier
    } else if contains_ascii_ci(title, "RACE") || contains_ascii_ci(title, "GRAND PRIX") {
        StickerIcon::CheckeredFlag
    } else if contains_ascii_ci(title, "CHALLENGE") {
        StickerIcon::Target
    } else if contains_ascii_ci(title, "TROPHY")
        || contains_ascii_ci(title, "MEDAL")
        || contains_ascii_ci(title, "QUEST COMPLETE")
        || contains_ascii_ci(title, "GOLD")
    {
        StickerIcon::Trophy
    } else if contains_ascii_ci(title, "RING") || contains_ascii_ci(title, "STUNT") {
        StickerIcon::StuntRing
    } else {
        StickerIcon::PopupStar
    }
}

fn toast_icon_slot(icon: StickerIcon) -> usize {
    match icon {
        StickerIcon::PawMapPin => 0,
        StickerIcon::HoardDen => 1,
        StickerIcon::Magnifier => 2,
        StickerIcon::CheckeredFlag => 3,
        StickerIcon::Target => 4,
        StickerIcon::Trophy => 5,
        StickerIcon::StuntRing => 6,
        _ => 7,
    }
}

#[inline]
const fn gear_status_icon_kind(time_tint_mode: u8, active_splatiens: u8, has_cooldown: bool) -> u8 {
    if time_tint_mode == TIME_TINT_FROZEN || time_tint_mode == TIME_TINT_SLOW {
        1 // Stopwatch
    } else if active_splatiens > 0 {
        2 // BombDetonate
    } else if has_cooldown {
        1 // Stopwatch
    } else {
        0 // Sparkle
    }
}

#[inline]
const fn device_icon_slot(device: InputDeviceKind) -> usize {
    match device {
        InputDeviceKind::KeyboardMouse => 0,
        InputDeviceKind::Gamepad => 1,
        InputDeviceKind::Touch => 2,
    }
}

#[inline]
fn compute_event_remaining_ratio(remaining_secs: f32, total_secs: f32) -> f32 {
    if !remaining_secs.is_finite() || !total_secs.is_finite() || total_secs <= 0.0 {
        return 0.0;
    }
    (remaining_secs / total_secs).clamp(0.0, 1.0)
}

fn add_circle_outline(
    parent: &mut Gd<Panel>,
    cx: f32,
    cy: f32,
    radius: f32,
    width: f32,
    color: Color,
) {
    let steps = 36_usize;
    let mut pts = PackedVector2Array::new();
    for i in 0..steps {
        let ang = (i as f32 / steps as f32) * std::f32::consts::TAU;
        pts.push(Vector2::new(
            cx + ang.cos() * radius,
            cy + ang.sin() * radius,
        ));
    }
    let mut ring = Line2D::new_alloc();
    ring.set_points(&pts);
    ring.set_closed(true);
    ring.set_width(width);
    ring.set_default_color(color);
    ring.set_antialiased(true);
    ring.set_joint_mode(LineJointMode::ROUND);
    parent.add_child(&ring);
}

fn add_triangle_poly(parent: &mut Gd<Panel>, p0: Vector2, p1: Vector2, p2: Vector2, color: Color) {
    let mut arr = PackedVector2Array::new();
    arr.push(p0);
    arr.push(p1);
    arr.push(p2);
    let mut poly = Polygon2D::new_alloc();
    poly.set_polygon(&arr);
    poly.set_color(color);
    poly.set_antialiased(true);
    parent.add_child(&poly);
}

fn build_compass_rose(map_card: &mut Gd<Panel>) {
    let center = Vector2::new(COMPASS_CENTER_X_PX, COMPASS_CENTER_Y_PX);
    let ink = rgb(ATLAS_INK_RGB);
    let muted = rgb(ATLAS_MUTED_INK_RGB);
    let cream = rgb(ATLAS_CREAM_RGB);

    let mut backing = Panel::new_alloc();
    backing.set_mouse_filter(MouseFilter::IGNORE);
    backing.set_position(Vector2::new(
        COMPASS_CENTER_X_PX - COMPASS_OUTER_R_PX - 3.0,
        COMPASS_CENTER_Y_PX - COMPASS_OUTER_R_PX - 3.0,
    ));
    backing.set_size(Vector2::new(
        (COMPASS_OUTER_R_PX + 3.0) * 2.0,
        (COMPASS_OUTER_R_PX + 3.0) * 2.0,
    ));
    backing.add_theme_stylebox_override(
        "panel",
        &make_cartouche_style(
            rgba(ATLAS_PARCHMENT_RGB, 0.86),
            rgba(ATLAS_BORDER_RGB, 0.65),
            BORDER_STANDARD_PX,
            34,
            6,
        ),
    );
    map_card.add_child(&backing);

    add_circle_outline(map_card, center.x, center.y, COMPASS_OUTER_R_PX, 1.4, muted);
    add_circle_outline(map_card, center.x, center.y, COMPASS_INNER_R_PX, 1.0, muted);

    let diag_len = COMPASS_INNER_R_PX * 0.96;
    let diag_mid = 4.6_f32;
    for i in 0..4 {
        let ang = (i as f32 * 0.5 + 0.25) * std::f32::consts::PI;
        let tip = center + Vector2::new(ang.cos() * diag_len, ang.sin() * diag_len);
        let left =
            center + Vector2::new((ang - 1.57).cos() * diag_mid, (ang - 1.57).sin() * diag_mid);
        let right =
            center + Vector2::new((ang + 1.57).cos() * diag_mid, (ang + 1.57).sin() * diag_mid);
        add_triangle_poly(map_card, center, tip, left, muted);
        add_triangle_poly(map_card, center, tip, right, cream);
    }

    let card_len = COMPASS_OUTER_R_PX * 0.98;
    let card_mid = 6.2_f32;
    for i in 0..4 {
        let ang = i as f32 * std::f32::consts::FRAC_PI_2 - std::f32::consts::FRAC_PI_2;
        let tip = center + Vector2::new(ang.cos() * card_len, ang.sin() * card_len);
        let left =
            center + Vector2::new((ang - 1.57).cos() * card_mid, (ang - 1.57).sin() * card_mid);
        let right =
            center + Vector2::new((ang + 1.57).cos() * card_mid, (ang + 1.57).sin() * card_mid);
        add_triangle_poly(map_card, center, tip, right, ink);
        add_triangle_poly(map_card, center, tip, left, cream);
    }

    let mut north = make_atlas_label("N", FONT_SUBHEAD_PX, ink);
    north.set_position(Vector2::new(COMPASS_CENTER_X_PX - 12.0, 52.0));
    north.set_size(Vector2::new(24.0, 18.0));
    north.set_horizontal_alignment(HorizontalAlignment::CENTER);
    north.set_vertical_alignment(VerticalAlignment::CENTER);
    map_card.add_child(&north);
}

fn build_scale_bar(map_card: &mut Gd<Panel>) {
    let x0 = SCALE_BAR_RECT_PX[0];
    let y0 = SCALE_BAR_RECT_PX[1];
    let w = SCALE_BAR_RECT_PX[2] - x0;
    let h = SCALE_BAR_RECT_PX[3] - y0;

    let mut plate = Panel::new_alloc();
    plate.set_mouse_filter(MouseFilter::IGNORE);
    plate.set_position(Vector2::new(x0, y0));
    plate.set_size(Vector2::new(w, h));
    plate.add_theme_stylebox_override(
        "panel",
        &make_cartouche_style(
            rgba(ATLAS_PARCHMENT_RGB, 0.92),
            rgba(ATLAS_BORDER_RGB, 0.80),
            BORDER_STANDARD_PX,
            RADIUS_BADGE_PX,
            6,
        ),
    );

    let bar_x = 14.0_f32;
    let bar_y = 20.0_f32;
    let bar_h = 7.0_f32;
    let q = SCALE_BAR_INNER_W_PX * 0.25;
    let ink = rgb(ATLAS_INK_RGB);
    let cream = rgb(ATLAS_CREAM_RGB);

    let mut frame = ColorRect::new_alloc();
    frame.set_mouse_filter(MouseFilter::IGNORE);
    frame.set_color(ink);
    frame.set_position(Vector2::new(bar_x - 1.0, bar_y - 1.0));
    frame.set_size(Vector2::new(SCALE_BAR_INNER_W_PX + 2.0, bar_h + 2.0));
    plate.add_child(&frame);

    for (seg_x, seg_w, is_dark) in [(0.0, q, true), (q, q, false), (q * 2.0, q * 2.0, true)] {
        let mut bar = ColorRect::new_alloc();
        bar.set_mouse_filter(MouseFilter::IGNORE);
        bar.set_color(if is_dark { ink } else { cream });
        bar.set_position(Vector2::new(bar_x + seg_x, bar_y));
        bar.set_size(Vector2::new(seg_w, bar_h));
        plate.add_child(&bar);
    }

    for (lbl_txt, tx, tw, align) in [
        ("0", bar_x - 4.0, 20.0, HorizontalAlignment::LEFT),
        (
            "0.5 km",
            bar_x + q - 20.0,
            42.0,
            HorizontalAlignment::CENTER,
        ),
        (
            "1.0 km",
            bar_x + q * 2.0 - 20.0,
            42.0,
            HorizontalAlignment::CENTER,
        ),
        (
            "2.0 km",
            bar_x + SCALE_BAR_INNER_W_PX - 38.0,
            44.0,
            HorizontalAlignment::RIGHT,
        ),
    ] {
        let mut lbl = make_atlas_label(lbl_txt, 9, ink);
        lbl.set_position(Vector2::new(tx, 4.0));
        lbl.set_size(Vector2::new(tw, 14.0));
        lbl.set_horizontal_alignment(align);
        plate.add_child(&lbl);
    }

    let mut caption = make_cream_label(
        "Total Map: ~4.0 × 2.2 km (~8.8 sq km)",
        9,
        rgb(ATLAS_MUTED_INK_RGB),
        false,
    );
    caption.set_position(Vector2::new(bar_x, 31.0));
    caption.set_size(Vector2::new(w - 20.0, 16.0));
    plate.add_child(&caption);

    map_card.add_child(&plate);
}

fn add_legend_line_glyph(parent: &mut Gd<Panel>, x: f32, y: f32, kind: u8) {
    let gw = 22.0_f32;
    let add_rect = |p: &mut Gd<Panel>, rx: f32, ry: f32, rw: f32, rh: f32, col: Color| {
        let mut r = ColorRect::new_alloc();
        r.set_mouse_filter(MouseFilter::IGNORE);
        r.set_color(col);
        r.set_position(Vector2::new(rx, ry));
        r.set_size(Vector2::new(rw, rh));
        p.add_child(&r);
    };
    match kind {
        0 => {
            add_rect(parent, x, y + 2.0, gw, 5.0, rgb(ATLAS_HIGHWAY_CASING_RGB));
            add_rect(parent, x, y + 3.0, gw, 3.0, rgb(ATLAS_HIGHWAY_FILL_RGB));
        }
        1 => {
            add_rect(parent, x, y + 2.5, gw, 4.0, rgb(ATLAS_ROAD_CASING_RGB));
            add_rect(parent, x, y + 3.5, gw, 2.0, rgb(ATLAS_ROAD_FILL_RGB));
        }
        2 => {
            add_rect(parent, x, y + 4.0, gw, 1.5, rgb(ATLAS_RAIL_RGB));
            for i in 0..4 {
                add_rect(
                    parent,
                    x + 2.0 + i as f32 * 5.6,
                    y + 2.0,
                    1.4,
                    5.5,
                    rgb(ATLAS_RAIL_RGB),
                );
            }
        }
        3 => {
            for i in 0..3 {
                add_rect(
                    parent,
                    x + i as f32 * 8.0,
                    y + 3.7,
                    5.0,
                    2.0,
                    rgb(ATLAS_BOUNDARY_RGB),
                );
            }
        }
        _ => {
            add_rect(parent, x, y + 2.5, gw, 4.2, rgb(ATLAS_RIVER_BANK_RGB));
            add_rect(parent, x, y + 3.5, gw, 2.2, rgb(ATLAS_RIVER_FILL_RGB));
        }
    }
}

fn build_legend_card(map_card: &mut Gd<Panel>) -> Gd<Label> {
    let x0 = LEGEND_RECT_PX[0];
    let y0 = LEGEND_RECT_PX[1];
    let w = LEGEND_RECT_PX[2] - x0;
    let h = LEGEND_RECT_PX[3] - y0;
    let ink = rgb(ATLAS_INK_RGB);
    let border = rgb(ATLAS_BORDER_RGB);

    let mut card = Panel::new_alloc();
    card.set_mouse_filter(MouseFilter::IGNORE);
    card.set_position(Vector2::new(x0, y0));
    card.set_size(Vector2::new(w, h));
    card.add_theme_stylebox_override(
        "panel",
        &make_cartouche_style(
            rgba(ATLAS_PARCHMENT_RGB, 0.94),
            rgba(ATLAS_BORDER_RGB, 0.85),
            BORDER_STANDARD_PX,
            RADIUS_BADGE_PX,
            8,
        ),
    );

    let div_x = LEGEND_DIV_X_PX;
    let left_lbl_w = div_x - LEGEND_LEFT_TEXT_X_PX - LEGEND_LEFT_DIV_GAP_PX;
    let right_x = div_x + 7.0;
    let right_w = w - right_x - 6.0;

    let hdr_pin = make_sticker_icon_rect(
        StickerIcon::PawMapPin,
        Vector2::new(14.0, 2.5),
        Vector2::new(13.0, 14.0),
    );
    card.add_child(&hdr_pin);

    let mut hdr = make_atlas_label("ISLAND ZONES", FONT_BADGE_PX, ink);
    hdr.set_position(Vector2::new(LEGEND_LEFT_TEXT_X_PX, 3.0));
    hdr.set_size(Vector2::new(left_lbl_w, 14.0));
    hdr.set_horizontal_alignment(HorizontalAlignment::LEFT);
    card.add_child(&hdr);

    let sym_icon = make_sticker_icon_rect(
        StickerIcon::CompassGo,
        Vector2::new(right_x, 3.0),
        Vector2::new(13.0, 13.0),
    );
    card.add_child(&sym_icon);

    let mut sym_hdr = make_atlas_label("SYMBOLS", FONT_BADGE_PX, ink);
    sym_hdr.set_position(Vector2::new(right_x + 16.0, 3.0));
    sym_hdr.set_size(Vector2::new(right_w - 16.0, 14.0));
    sym_hdr.set_horizontal_alignment(HorizontalAlignment::LEFT);
    card.add_child(&sym_hdr);

    let mut rule = ColorRect::new_alloc();
    rule.set_mouse_filter(MouseFilter::IGNORE);
    rule.set_color(rgba(ATLAS_BORDER_RGB, 0.55));
    rule.set_position(Vector2::new(8.0, 19.0));
    rule.set_size(Vector2::new(w - 16.0, 1.5));
    card.add_child(&rule);

    let mut vdiv = ColorRect::new_alloc();
    vdiv.set_mouse_filter(MouseFilter::IGNORE);
    vdiv.set_color(rgba(ATLAS_BORDER_RGB, 0.40));
    vdiv.set_position(Vector2::new(div_x, 23.0));
    vdiv.set_size(Vector2::new(1.0, h - 31.0));
    card.add_child(&vdiv);

    let mut ry = 23.0_f32;
    for (district, label) in [
        (District::Frontier, "Frontier (PLSS)"),
        (District::Rural, "Rural (T2)"),
        (District::Rurban, "Rurban"),
        (District::Suburban, "Suburban (T3)"),
        (District::PeriUrban, "Peri-Urban"),
        (District::Urban, "Urban (T4)"),
        (District::Megalopolis, "Megalopolis (T5/T6)"),
    ] {
        let mut sw = ColorRect::new_alloc();
        sw.set_mouse_filter(MouseFilter::IGNORE);
        sw.set_color(border);
        sw.set_position(Vector2::new(8.0, ry + 1.0));
        sw.set_size(Vector2::new(18.0, 8.0));
        card.add_child(&sw);

        let mut fill = ColorRect::new_alloc();
        fill.set_mouse_filter(MouseFilter::IGNORE);
        fill.set_color(rgb(atlas_district_color(district)));
        fill.set_position(Vector2::new(9.0, ry + 2.0));
        fill.set_size(Vector2::new(16.0, 6.0));
        card.add_child(&fill);

        let mut lbl = make_cream_label(label, 9, ink, false);
        lbl.set_position(Vector2::new(LEGEND_LEFT_TEXT_X_PX, ry - 1.5));
        lbl.set_size(Vector2::new(left_lbl_w, 12.0));
        card.add_child(&lbl);
        ry += 10.7;
    }

    for (glyph_kind, label) in [
        (0_u8, "Highway / Arterial"),
        (1_u8, "Secondary Road"),
        (2_u8, "Rail Loop"),
        (3_u8, "District Boundary"),
        (4_u8, "River"),
    ] {
        add_legend_line_glyph(&mut card, 6.0, ry + 0.5, glyph_kind);
        let mut lbl = make_cream_label(label, 9, ink, false);
        lbl.set_position(Vector2::new(LEGEND_LEFT_TEXT_X_PX, ry - 1.5));
        lbl.set_size(Vector2::new(left_lbl_w, 12.0));
        card.add_child(&lbl);
        ry += 10.7;
    }

    // Right column: spacious single-column sticker icon key covering all map & collectible symbols.
    let symbols: [(StickerIcon, &str); 6] = [
        (StickerIcon::Trophy, "Trophy"),
        (StickerIcon::StuntRing, "Stunt Ring"),
        (StickerIcon::HoardDen, "Hoard Den"),
        (StickerIcon::Target, "Challenge"),
        (StickerIcon::CheckeredFlag, "Race"),
        (StickerIcon::PawMapPin, "Player Pin"),
    ];
    let mut sy = 24.5_f32;
    for (icon, label) in symbols {
        let ic = make_sticker_icon_rect(icon, Vector2::new(right_x, sy), Vector2::new(14.0, 14.0));
        card.add_child(&ic);
        let mut lbl = make_cream_label(label, 9, ink, false);
        lbl.set_position(Vector2::new(right_x + 18.0, sy + 0.5));
        lbl.set_size(Vector2::new(right_w - 18.0, 13.0));
        lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        card.add_child(&lbl);
        sy += 17.0;
    }

    let mut rule3 = ColorRect::new_alloc();
    rule3.set_mouse_filter(MouseFilter::IGNORE);
    rule3.set_color(rgba(ATLAS_BORDER_RGB, 0.45));
    rule3.set_position(Vector2::new(right_x, sy + 2.5));
    rule3.set_size(Vector2::new(right_w, 1.0));
    card.add_child(&rule3);

    let secrets_icon = make_sticker_icon_rect(
        StickerIcon::Magnifier,
        Vector2::new(right_x, sy + 7.5),
        Vector2::new(14.0, 14.0),
    );
    card.add_child(&secrets_icon);

    let mut secrets_legend_label =
        make_atlas_label("Secrets: 0/12", FONT_BADGE_PX, rgb(PURPLE_INK_RGB));
    secrets_legend_label.set_position(Vector2::new(right_x + 17.0, sy + 7.5));
    secrets_legend_label.set_size(Vector2::new(right_w - 17.0, 14.0));
    secrets_legend_label.set_horizontal_alignment(HorizontalAlignment::LEFT);
    secrets_legend_label.set_vertical_alignment(VerticalAlignment::CENTER);
    card.add_child(&secrets_legend_label);

    map_card.add_child(&card);
    secrets_legend_label
}

fn build_district_badges(map_card: &mut Gd<Panel>) {
    let ink = rgb(ATLAS_INK_RGB);
    let border = rgb(ATLAS_BORDER_RGB);
    for spec in DISTRICT_BADGES {
        let x0 = spec.rect[0];
        let y0 = spec.rect[1];
        let w = spec.rect[2] - x0;
        let h = spec.rect[3] - y0;
        let base = atlas_district_color(spec.district);

        let mut badge = Panel::new_alloc();
        badge.set_mouse_filter(MouseFilter::IGNORE);
        badge.set_position(Vector2::new(x0, y0));
        badge.set_size(Vector2::new(w, h));
        badge.add_theme_stylebox_override(
            "panel",
            &make_box_style(
                rgba(base, 0.94),
                rgba(ATLAS_BORDER_RGB, 0.85),
                BORDER_HAIRLINE_PX,
                RADIUS_BADGE_PX,
                0.0,
            ),
        );
        let _ = border;

        let mut lbl = make_atlas_label(spec.label, FONT_BADGE_PX, ink);
        lbl.set_position(Vector2::new(0.0, 0.0));
        lbl.set_size(Vector2::new(w, h));
        lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
        lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        badge.add_child(&lbl);

        map_card.add_child(&badge);
    }
}

/// Sanitizes HUD animation delta time, mapping non-finite inputs to `0.0` and clamping to `[0.0, 0.25]`.
#[inline]
fn sanitize_hud_dt(dt_secs: f32) -> f32 {
    if dt_secs.is_finite() {
        dt_secs.clamp(0.0, 0.25)
    } else {
        0.0
    }
}

/// Converts world `(x, z)` coordinates to clamped `[0.0, 1.0]` map UVs, returning `None` if non-finite.
#[inline]
fn finite_world_xz_to_uv(x_m: f32, z_m: f32) -> Option<(f32, f32)> {
    if !x_m.is_finite() || !z_m.is_finite() {
        return None;
    }
    Some((
        ((x_m + WORLD_HALF_W) / WORLD_W).clamp(0.0, 1.0),
        ((z_m + WORLD_HALF_D) / WORLD_D).clamp(0.0, 1.0),
    ))
}

fn world_xz_to_map_px(x_m: f32, z_m: f32) -> (f32, f32) {
    let (u, v) = finite_world_xz_to_uv(x_m, z_m).unwrap_or((0.5, 0.5));
    (
        MAP_ORIGIN_X_PX + u * MAP_VIEW_W_PX,
        MAP_ORIGIN_Y_PX + v * MAP_VIEW_H_PX,
    )
}

#[inline]
fn landmark_map_uv(id: LandmarkId) -> (f32, f32) {
    let spec = id.spec();
    (
        ((spec.x + WORLD_HALF_W) / WORLD_W).clamp(0.0, 1.0),
        ((spec.z + WORLD_HALF_D) / WORLD_D).clamp(0.0, 1.0),
    )
}

/// Selects the closest landmark to `current` inside the requested directional half-plane/cone.
pub fn find_next_map_landmark(current: LandmarkId, dx: i8, dy: i8) -> LandmarkId {
    if dx == 0 && dy == 0 {
        return current;
    }
    const PERP_PENALTY: f32 = 2.2;
    const MIN_FORWARD_UV: f32 = 1.0e-4;
    const ASPECT_X: f32 = MAP_VIEW_W_PX / MAP_VIEW_H_PX;

    let dir_x = dx as f32;
    let dir_y = dy as f32;
    let inv_len = dir_x.hypot(dir_y).recip();
    let nx = dir_x * inv_len;
    let ny = dir_y * inv_len;
    let (cx, cy) = landmark_map_uv(current);

    let mut best_id = current;
    let mut best_score = f32::INFINITY;
    for spec in LANDMARKS.iter() {
        if spec.id == current {
            continue;
        }
        let (u, v) = landmark_map_uv(spec.id);
        let vx = (u - cx) * ASPECT_X;
        let vy = v - cy;
        let forward = vx * nx + vy * ny;
        if forward <= MIN_FORWARD_UV {
            continue;
        }
        let perp = (vx * ny - vy * nx).abs();
        let score = forward + perp * PERP_PENALTY;
        if score < best_score {
            best_score = score;
            best_id = spec.id;
        }
    }
    best_id
}

fn create_storybook_map_material(loader: &mut ResourceLoader) -> Option<Gd<ShaderMaterial>> {
    if RenderingServer::singleton()
        .get_rendering_device()
        .is_some()
        && let Some(shader) = loader
            .load(MINIMAP_STORYBOOK_SHADER_PATH)
            .and_then(|r| r.try_cast::<Shader>().ok())
    {
        let mut mat = ShaderMaterial::new_gd();
        mat.set_shader(&shader);
        return Some(mat);
    }
    None
}

fn build_master_map_overlay(
    map_tex: &Gd<Texture2D>,
    storybook_mat: Option<&Gd<ShaderMaterial>>,
) -> MasterMapWidgets {
    let mut map_overlay = Control::new_alloc();
    map_overlay.set_name("MasterMapOverlay");
    map_overlay.set_anchors_preset(LayoutPreset::FULL_RECT);
    map_overlay.set_visible(false);

    let mut dim = ColorRect::new_alloc();
    dim.set_color(rgba(MODAL_DIM_RGB, MODAL_DIM_ALPHA));
    dim.set_anchors_preset(LayoutPreset::FULL_RECT);
    map_overlay.add_child(&dim);

    let mut map_card = Panel::new_alloc();
    set_anchored_rect(
        &mut map_card,
        [
            MAP_CARD_X_PX,
            MAP_CARD_Y_PX,
            MAP_CARD_X_PX + MAP_CARD_W_PX,
            MAP_CARD_Y_PX + MAP_CARD_H_PX,
        ],
        UiAnchor::Center,
    );
    let card_style = make_modal_board_style();
    map_card.add_theme_stylebox_override("panel", &card_style);

    add_modal_header_ribbon(&mut map_card, MAP_CARD_W_PX, 36.0);

    let title_pin = make_sticker_icon_rect(
        StickerIcon::PawMapPin,
        Vector2::new(MAP_ORIGIN_X_PX, 9.0),
        Vector2::new(22.0, 26.0),
    );
    map_card.add_child(&title_pin);

    let mut title = make_bold_label(
        "ISLAND MAP  •  4.0 × 2.2 km",
        FONT_TITLE_LG_PX,
        rgb(ESPRESSO_INK_RGB),
    );
    title.set_position(Vector2::new(MAP_ORIGIN_X_PX + 28.0, 10.0));
    title.set_size(Vector2::new(352.0, 28.0));
    map_card.add_child(&title);

    let mut hint = make_cream_label(
        MAP_HINT_DEFAULT_TEXT,
        FONT_SMALL_PX,
        rgb(COCOA_MUTED_RGB),
        false,
    );
    let init_hint_text_w = measure_label_text_width_px(&hint, MAP_HINT_DEFAULT_TEXT, FONT_SMALL_PX);
    let (hint_icon_x, hint_lbl_x, hint_lbl_w) = compute_map_hint_layout(init_hint_text_w);
    let hint_icon = make_sticker_icon_rect(
        StickerIcon::CompassGo,
        Vector2::new(hint_icon_x, 14.0),
        Vector2::new(MAP_HINT_ICON_PX, MAP_HINT_ICON_PX),
    );
    map_card.add_child(&hint_icon);

    hint.set_position(Vector2::new(hint_lbl_x, 13.0));
    hint.set_size(Vector2::new(hint_lbl_w, 20.0));
    hint.set_horizontal_alignment(HorizontalAlignment::LEFT);
    hint.set_vertical_alignment(VerticalAlignment::CENTER);
    map_card.add_child(&hint);

    let close_styles = CommonButtonStyles::new(2.0);
    let mut close_button = Button::new_alloc();
    close_button.set_text("Close [M]/[Esc]");
    close_button.set_focus_mode(FocusMode::NONE);
    close_button.add_theme_font_size_override("font_size", FONT_SMALL_PX);
    apply_button_styles(
        &mut close_button,
        &close_styles.close_normal,
        &close_styles.close_hover,
        &close_styles.close_focus,
        &close_styles.close_pressed,
        &close_styles.disabled_btn,
        Color::WHITE,
        Color::WHITE,
        true,
    );
    attach_button_icon(&mut close_button, StickerIcon::CancelCross, 15.0, 8.0);
    close_button.set_position(Vector2::new(MAP_CARD_W_PX - 172.0, 9.0));
    close_button.set_size(Vector2::new(140.0, 27.0));
    map_card.add_child(&close_button);

    // Translucent milky-white frame with crisp edge around the 1076×592 storybook map viewport.
    let mut map_border = Panel::new_alloc();
    map_border.set_mouse_filter(MouseFilter::IGNORE);
    map_border.set_position(Vector2::new(MAP_ORIGIN_X_PX - 4.0, MAP_ORIGIN_Y_PX - 4.0));
    map_border.set_size(Vector2::new(MAP_VIEW_W_PX + 8.0, MAP_VIEW_H_PX + 8.0));
    map_border.add_theme_stylebox_override("panel", &make_tray_style(16, 0.88));
    map_card.add_child(&map_border);

    let mut map_clip = Panel::new_alloc();
    map_clip.set_mouse_filter(MouseFilter::IGNORE);
    map_clip.set_position(Vector2::new(MAP_ORIGIN_X_PX, MAP_ORIGIN_Y_PX));
    map_clip.set_size(Vector2::new(MAP_VIEW_W_PX, MAP_VIEW_H_PX));
    map_clip.set_clip_children_mode(ClipChildrenMode::ONLY);
    map_clip.add_theme_stylebox_override(
        "panel",
        &make_box_style(Color::WHITE, Color::WHITE, 0, 12, 0.0),
    );

    let mut tex_rect = TextureRect::new_alloc();
    tex_rect.set_texture(map_tex);
    tex_rect.set_expand_mode(ExpandMode::IGNORE_SIZE);
    tex_rect.set_position(Vector2::ZERO);
    tex_rect.set_size(Vector2::new(MAP_VIEW_W_PX, MAP_VIEW_H_PX));
    if let Some(mat) = storybook_mat {
        tex_rect.set_material(mat);
    }
    map_clip.add_child(&tex_rect);
    map_card.add_child(&map_clip);

    build_compass_rose(&mut map_card);
    build_scale_bar(&mut map_card);
    let secrets_legend_label = build_legend_card(&mut map_card);

    let leader_color = rgba(ESPRESSO_INK_RGB, 0.65);
    let anchor_color = rgb(GOLD_RGB);
    for spec in LANDMARKS.iter() {
        let u = (spec.x + WORLD_HALF_W) / WORLD_W;
        let v = (spec.z + WORLD_HALF_D) / WORLD_D;
        let ax = MAP_ORIGIN_X_PX + u * MAP_VIEW_W_PX;
        let ay = MAP_ORIGIN_Y_PX + v * MAP_VIEW_H_PX;
        let (ox, oy, _) = map_pin_layout(spec.id);
        let len = ox.hypot(oy);
        if len >= MAP_LEADER_MIN_LEN_PX {
            let mut tick = ColorRect::new_alloc();
            tick.set_color(leader_color);
            tick.set_mouse_filter(MouseFilter::IGNORE);
            tick.set_position(Vector2::new(ax, ay - MAP_LEADER_THICK_PX * 0.5));
            tick.set_pivot_offset(Vector2::new(0.0, MAP_LEADER_THICK_PX * 0.5));
            tick.set_size(Vector2::new(len, MAP_LEADER_THICK_PX));
            tick.set_rotation(oy.atan2(ox));
            map_card.add_child(&tick);

            let mut dot = ColorRect::new_alloc();
            dot.set_color(anchor_color);
            dot.set_mouse_filter(MouseFilter::IGNORE);
            dot.set_position(Vector2::new(
                ax - MAP_ANCHOR_DOT_PX * 0.5,
                ay - MAP_ANCHOR_DOT_PX * 0.5,
            ));
            dot.set_size(Vector2::new(MAP_ANCHOR_DOT_PX, MAP_ANCHOR_DOT_PX));
            map_card.add_child(&dot);
        }
    }

    let challenge_open_style: Gd<StyleBox> = make_box_style(
        rgb(CYAN_RGB),
        rgb(ESPRESSO_INK_RGB),
        BORDER_HAIRLINE_PX,
        2,
        0.0,
    )
    .upcast();
    let challenge_done_style: Gd<StyleBox> = make_box_style(
        rgb(GOLD_RGB),
        rgb(ESPRESSO_INK_RGB),
        BORDER_HAIRLINE_PX,
        2,
        0.0,
    )
    .upcast();
    let race_open_style: Gd<StyleBox> = make_box_style(
        rgb(EMERALD_RGB),
        rgb(ESPRESSO_INK_RGB),
        BORDER_HAIRLINE_PX,
        RADIUS_BADGE_PX,
        0.0,
    )
    .upcast();
    let race_done_style: Gd<StyleBox> = make_box_style(
        rgb(GOLD_RGB),
        rgb(ESPRESSO_INK_RGB),
        BORDER_HAIRLINE_PX,
        RADIUS_BADGE_PX,
        0.0,
    )
    .upcast();

    let mut challenge_markers = Vec::with_capacity(CHALLENGE_COUNT);
    for _ in 0..CHALLENGE_COUNT {
        let mut marker = Panel::new_alloc();
        marker.set_mouse_filter(MouseFilter::IGNORE);
        marker.set_size(Vector2::new(
            MAP_CHALLENGE_MARKER_PX,
            MAP_CHALLENGE_MARKER_PX,
        ));
        marker.set_pivot_offset(Vector2::new(
            MAP_CHALLENGE_MARKER_PX * 0.5,
            MAP_CHALLENGE_MARKER_PX * 0.5,
        ));
        marker.set_rotation(std::f32::consts::FRAC_PI_4);
        marker.set_visible(false);
        marker.add_theme_stylebox_override("panel", &challenge_open_style);
        map_card.add_child(&marker);
        challenge_markers.push(marker);
    }

    let mut race_markers = Vec::with_capacity(RACE_COUNT);
    for _ in 0..RACE_COUNT {
        let mut marker = Panel::new_alloc();
        marker.set_mouse_filter(MouseFilter::IGNORE);
        marker.set_size(Vector2::new(MAP_RACE_MARKER_PX, MAP_RACE_MARKER_PX));
        marker.set_visible(false);
        marker.add_theme_stylebox_override("panel", &race_open_style);
        map_card.add_child(&marker);
        race_markers.push(marker);
    }

    build_district_badges(&mut map_card);

    let mut pin_normal_flat = make_box_style(
        rgba(CREAM_BASE_RGB, 0.96),
        rgb(ATLAS_BORDER_RGB),
        BORDER_HAIRLINE_PX,
        RADIUS_BADGE_PX,
        1.0,
    );
    pin_normal_flat.set_shadow_color(rgba(WARM_SHADOW_RGB, 0.24));
    pin_normal_flat.set_shadow_size(3);
    pin_normal_flat.set_shadow_offset(Vector2::new(0.0, 1.5));
    let pin_normal: Gd<StyleBox> = pin_normal_flat.upcast();

    let mut pin_discovered_flat = make_box_style(
        rgba(EMERALD_BG_RGB, 0.97),
        rgb(LIME_INK_RGB),
        BORDER_HAIRLINE_PX,
        RADIUS_BADGE_PX,
        1.0,
    );
    pin_discovered_flat.set_shadow_color(rgba(WARM_SHADOW_RGB, 0.24));
    pin_discovered_flat.set_shadow_size(3);
    pin_discovered_flat.set_shadow_offset(Vector2::new(0.0, 1.5));
    let pin_discovered: Gd<StyleBox> = pin_discovered_flat.upcast();

    let mut pin_hoarded_flat = make_box_style(
        rgba(GOLD_BG_RGB, 0.98),
        rgb(GOLD_RGB),
        BORDER_HAIRLINE_PX,
        RADIUS_BADGE_PX,
        1.0,
    );
    pin_hoarded_flat.set_shadow_color(rgba(WARM_SHADOW_RGB, 0.26));
    pin_hoarded_flat.set_shadow_size(3);
    pin_hoarded_flat.set_shadow_offset(Vector2::new(0.0, 1.5));
    let pin_hoarded: Gd<StyleBox> = pin_hoarded_flat.upcast();

    let pin_selected: Gd<StyleBox> = make_box_style(
        rgb(GOLD_RGB),
        rgb(WARM_OUTLINE_RGB),
        BORDER_STANDARD_PX,
        RADIUS_BADGE_PX,
        1.0,
    )
    .upcast();
    let pin_hover: Gd<StyleBox> = make_box_style(
        rgb(GOLD_BRIGHT_RGB),
        rgb(WARM_OUTLINE_RGB),
        BORDER_STANDARD_PX,
        RADIUS_BADGE_PX,
        1.0,
    )
    .upcast();
    let pin_focus: Gd<StyleBox> =
        make_outline_focus_style(rgb(GOLD_BRIGHT_RGB), RADIUS_BADGE_PX, 1.0).upcast();
    let pin_pressed: Gd<StyleBox> = make_box_style(
        rgb(PALETTE_COMBO.mid),
        rgb(WARM_OUTLINE_RGB),
        BORDER_STANDARD_PX,
        RADIUS_BADGE_PX,
        1.0,
    )
    .upcast();
    let pin_disabled: Gd<StyleBox> = make_disabled_style(1.0);

    let mut map_buttons = Vec::with_capacity(LANDMARKS.len());
    for spec in LANDMARKS.iter() {
        let u = (spec.x + WORLD_HALF_W) / WORLD_W;
        let v = (spec.z + WORLD_HALF_D) / WORLD_D;
        let ax = MAP_ORIGIN_X_PX + u * MAP_VIEW_W_PX;
        let ay = MAP_ORIGIN_Y_PX + v * MAP_VIEW_H_PX;
        let (ox, oy, w) = map_pin_layout(spec.id);
        let bx = ax + ox;
        let by = ay + oy;

        let mut btn = Button::new_alloc();
        btn.set_text(spec.short_name);
        btn.add_theme_font_size_override("font_size", FONT_TINY_PX);
        apply_button_styles(
            &mut btn,
            &pin_normal,
            &pin_hover,
            &pin_focus,
            &pin_pressed,
            &pin_disabled,
            rgb(ESPRESSO_INK_RGB),
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        btn.set_custom_minimum_size(Vector2::new(0.0, 0.0));
        btn.set_position(Vector2::new(bx - w * 0.5, by - MAP_PIN_H_PX * 0.5));
        btn.set_size(Vector2::new(w, MAP_PIN_H_PX));
        map_card.add_child(&btn);
        map_buttons.push((spec.id, btn));
    }

    // Pre-allocate 12 hidden diamond map pins for secret Cave Systems (amethyst) & Secret Areas (emerald).
    let secret_cave_style: Gd<StyleBox> =
        make_box_style(rgb(VIOLET_RGB), Color::WHITE, BORDER_HAIRLINE_PX, 2, 0.0).upcast();
    let secret_area_style: Gd<StyleBox> =
        make_box_style(rgb(EMERALD_RGB), Color::WHITE, BORDER_HAIRLINE_PX, 2, 0.0).upcast();
    let secret_hover_style: Gd<StyleBox> = make_box_style(
        rgb(GOLD_BRIGHT_RGB),
        rgb(WARM_OUTLINE_RGB),
        BORDER_STANDARD_PX,
        2,
        0.0,
    )
    .upcast();
    let secret_focus_style: Gd<StyleBox> = make_focus_style(rgb(GOLD_BG_RGB), 2, 0.0).upcast();
    let secret_pressed_style: Gd<StyleBox> = make_box_style(
        rgb(PALETTE_COMBO.mid),
        rgb(WARM_OUTLINE_RGB),
        BORDER_STANDARD_PX,
        2,
        0.0,
    )
    .upcast();
    let mut secret_buttons = Vec::with_capacity(SECRET_SITE_COUNT);
    for _ in 0..SECRET_SITE_COUNT {
        let mut btn = Button::new_alloc();
        btn.set_text("");
        btn.set_custom_minimum_size(Vector2::ZERO);
        btn.set_size(Vector2::new(MAP_SECRET_MARKER_PX, MAP_SECRET_MARKER_PX));
        btn.set_pivot_offset(Vector2::new(
            MAP_SECRET_MARKER_PX * 0.5,
            MAP_SECRET_MARKER_PX * 0.5,
        ));
        btn.set_rotation(std::f32::consts::FRAC_PI_4);
        btn.set_visible(false);
        apply_button_styles(
            &mut btn,
            &secret_cave_style,
            &secret_hover_style,
            &secret_focus_style,
            &secret_pressed_style,
            &pin_disabled,
            Color::WHITE,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        map_card.add_child(&btn);
        secret_buttons.push(btn);
    }

    let map_player_pin = make_sticker_icon_rect(
        StickerIcon::PawMapPin,
        Vector2::ZERO,
        Vector2::new(MAP_PIN_W_PX, MAP_PIN_MARKER_H_PX),
    );
    map_card.add_child(&map_player_pin);

    let friend_styles: [Gd<StyleBoxFlat>; HUD_MAX_REMOTE_FRIENDS] = std::array::from_fn(|_| {
        make_box_style(
            rgb(CYAN_RGB),
            Color::WHITE,
            BORDER_STANDARD_PX,
            (MAP_FRIEND_PIN_PX * 0.5) as i32,
            0.0,
        )
    });
    let friend_hover_style: Gd<StyleBox> = make_box_style(
        rgb(GOLD_BRIGHT_RGB),
        rgb(WARM_OUTLINE_RGB),
        BORDER_STANDARD_PX,
        (MAP_FRIEND_PIN_PX * 0.5) as i32,
        0.0,
    )
    .upcast();
    let friend_focus_style: Gd<StyleBox> =
        make_outline_focus_style(rgb(GOLD_BRIGHT_RGB), (MAP_FRIEND_PIN_PX * 0.5) as i32, 0.0)
            .upcast();
    let friend_buttons: [Gd<Button>; HUD_MAX_REMOTE_FRIENDS] = std::array::from_fn(|i| {
        let mut btn = Button::new_alloc();
        btn.set_name(&format!("MapFriendPin{i}"));
        btn.set_text("");
        btn.set_focus_mode(FocusMode::NONE);
        btn.set_custom_minimum_size(Vector2::ZERO);
        btn.set_size(Vector2::new(MAP_FRIEND_PIN_PX, MAP_FRIEND_PIN_PX));
        btn.set_visible(false);
        let normal_sb: Gd<StyleBox> = friend_styles[i].clone().upcast();
        apply_button_styles(
            &mut btn,
            &normal_sb,
            &friend_hover_style,
            &friend_focus_style,
            &secret_pressed_style,
            &pin_disabled,
            Color::WHITE,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        map_card.add_child(&btn);
        btn
    });

    map_overlay.add_child(&map_card);
    MasterMapWidgets {
        overlay: map_overlay,
        close_button,
        player_pin: map_player_pin,
        hint_label: hint,
        hint_icon,
        buttons: map_buttons,
        pin_normal_style: pin_normal,
        pin_discovered_style: pin_discovered,
        pin_hoarded_style: pin_hoarded,
        pin_selected_style: pin_selected,
        pin_hover_style: pin_hover,
        pin_focus_style: pin_focus,
        pin_pressed_style: pin_pressed,
        challenge_markers,
        race_markers,
        challenge_open_style,
        challenge_done_style,
        race_open_style,
        race_done_style,
        secret_buttons,
        secret_cave_style,
        secret_area_style,
        secrets_legend_label,
        friend_buttons,
        friend_styles,
    }
}

#[inline]
fn keycap_x_px(btn_x: f32, cap_w: f32) -> f32 {
    if cap_w > 26.0 {
        btn_x + (ABILITY_BTN_DIAM_PX - cap_w) * 0.5 + 3.0
    } else {
        btn_x + ABILITY_BTN_DIAM_PX - cap_w + 6.0
    }
}

fn build_ability_button(
    parent: &mut Gd<Control>,
    x: f32,
    y: f32,
    pal: crate::game::ui_art::PuffyPalette,
    icon: StickerIcon,
    action: GameAction,
    initial_key: &str,
    keycap_style: &Gd<StyleBox>,
) -> AbilityButtonNodes {
    let pad = ABILITY_BTN_PAD_PX as f32;
    let mut dome = TextureRect::new_alloc();
    dome.set_mouse_filter(MouseFilter::IGNORE);
    dome.set_expand_mode(ExpandMode::IGNORE_SIZE);
    dome.set_position(Vector2::new(x - pad, y - pad));
    let dome_sz = ABILITY_BTN_DIAM_PX + pad * 2.0;
    dome.set_size(Vector2::new(dome_sz, dome_sz));
    dome.set_pivot_offset(Vector2::new(dome_sz * 0.5, dome_sz * 0.5));
    if let Some(tex) =
        make_puffy_circle_texture(ABILITY_BTN_DIAM_PX as u32, ABILITY_BTN_PAD_PX, pal)
    {
        dome.set_texture(&tex);
    }
    parent.add_child(&dome);

    let icon_off = (ABILITY_BTN_DIAM_PX - ABILITY_ICON_PX) * 0.5;
    let mut icon_rect = make_sticker_icon_rect(
        icon,
        Vector2::new(x + icon_off, y + icon_off - 2.0),
        Vector2::new(ABILITY_ICON_PX, ABILITY_ICON_PX),
    );
    icon_rect.set_pivot_offset(Vector2::new(ABILITY_ICON_PX * 0.5, ABILITY_ICON_PX * 0.5));
    parent.add_child(&icon_rect);

    let cap_w = keycap_width_px(initial_key);
    let mut keycap_panel = make_styled_panel(
        Vector2::new(keycap_x_px(x, cap_w), y + ABILITY_BTN_DIAM_PX - 13.0),
        Vector2::new(cap_w, 17.0),
        keycap_style,
    );
    let mut keycap_label = make_bold_label(initial_key, FONT_BADGE_PX, rgb(ESPRESSO_INK_RGB));
    keycap_label.set_position(Vector2::new(0.0, -1.0));
    keycap_label.set_size(Vector2::new(cap_w, 16.0));
    keycap_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    keycap_label.set_vertical_alignment(VerticalAlignment::CENTER);
    keycap_panel.add_child(&keycap_label);
    parent.add_child(&keycap_panel);

    AbilityButtonNodes {
        action,
        dome,
        icon_rect,
        keycap_panel,
        keycap_label,
        press_t: 0.0,
    }
}

const CHAOS_POP_DURATION_SECS: f32 = 0.30;
const COMBO_POP_DURATION_SECS: f32 = 0.34;
const POPUP_POP_DURATION_SECS: f32 = 0.24;
const SLOT_POP_DURATION_SECS: f32 = 0.26;
const TOAST_POP_DURATION_SECS: f32 = 0.24;
const PROMPT_POP_DURATION_SECS: f32 = 0.22;
const ABILITY_PRESS_LERP_RATE: f32 = 18.0;
const ABILITY_PRESS_SQUISH: f32 = 0.11;
const ABILITY_PRESS_BRIGHTEN: f32 = 0.08;
const PIN_BOB_AMPLITUDE_PX: f32 = 1.6;
const PIN_BOB_SPEED_RAD_PER_SEC: f32 = 3.4;

/// Damped elastic bounce scale curve starting at `1.0 + peak_boost` and settling cleanly to `1.0`.
#[inline]
fn elastic_pop_scale(elapsed_secs: f32, duration_secs: f32, peak_boost: f32) -> f32 {
    if duration_secs <= 0.0 || elapsed_secs >= duration_secs {
        return 1.0;
    }
    let t = (elapsed_secs / duration_secs).clamp(0.0, 1.0);
    let decay = (1.0 - t) * (1.0 - t);
    1.0 + peak_boost * decay * (t * std::f32::consts::PI * 1.5).cos()
}

/// Snappy pop-in scale curve rising from `0.78` past `1.06` and settling to `1.0`.
#[inline]
fn pop_in_scale(elapsed_secs: f32, duration_secs: f32) -> f32 {
    if duration_secs <= 0.0 || elapsed_secs >= duration_secs {
        return 1.0;
    }
    let t = (elapsed_secs / duration_secs).clamp(0.0, 1.0);
    if t < 0.55 {
        let u = t / 0.55;
        let ease_out = 1.0 - (1.0 - u) * (1.0 - u);
        0.78 + (1.08 - 0.78) * ease_out
    } else {
        let u = (t - 0.55) / 0.45;
        1.08 + (1.0 - 1.08) * u
    }
}

/// Exponentially rolls the displayed chaos score toward `target` (snaps down on reset or within 1).
#[inline]
fn step_rolling_score(displayed: u64, target: u64, dt_secs: f32) -> u64 {
    if displayed >= target || dt_secs <= 0.0 {
        return target;
    }
    let diff = target - displayed;
    if diff <= 1 {
        return target;
    }
    let frac = (1.0 - (-12.0 * dt_secs).exp()).clamp(0.0, 1.0);
    let step = ((diff as f32) * frac).ceil().max(1.0) as u64;
    displayed.saturating_add(step).min(target)
}

#[inline]
fn keycap_width_px(label: &str) -> f32 {
    (label.len() as f32 * 6.0 + 10.0).clamp(18.0, 46.0)
}

impl HudController {
    pub fn new(parent: &mut Gd<Node>, vfx_shaders: &VfxShaderPalette) -> Result<Self, String> {
        let mut loader = ResourceLoader::singleton();
        let map_res = loader.load(MASTER_MAP_TEX_PATH).ok_or_else(|| {
            format!("Failed to load master map texture at '{MASTER_MAP_TEX_PATH}'")
        })?;
        let map_tex = map_res.try_cast::<Texture2D>().map_err(|_| {
            format!("Master map resource at '{MASTER_MAP_TEX_PATH}' is not a Texture2D")
        })?;

        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("HudLayer");
        layer.set_physics_interpolation_mode(godot::classes::node::PhysicsInterpolationMode::OFF);
        parent.add_child(&layer);

        // === Fullscreen shader-driven screen FX overlay (`screen_fx.gdshader`) & temporal border ===
        // Parented to `screen_fx_root` so menus hide screen FX cleanly while startup prewarm can
        // still compile `screen_fx.gdshader` even when booting straight to the Main Menu.
        let mut screen_fx_root = Control::new_alloc();
        screen_fx_root.set_name("HudScreenFxRoot");
        screen_fx_root.set_anchors_preset(LayoutPreset::FULL_RECT);
        screen_fx_root.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&screen_fx_root);

        let screen_fx_mat = vfx_shaders.screen_fx.clone();
        let mut time_tint_rect = ColorRect::new_alloc();
        time_tint_rect.set_name("TimeDilationTint");
        time_tint_rect.set_anchors_preset(LayoutPreset::FULL_RECT);
        time_tint_rect.set_mouse_filter(MouseFilter::IGNORE);
        time_tint_rect.set_color(Color::WHITE);
        time_tint_rect.set_material(&screen_fx_mat.clone().upcast::<Material>());
        time_tint_rect.set_visible(false);
        screen_fx_root.add_child(&time_tint_rect);

        let time_slow_border_style: Gd<StyleBox> =
            make_outline_style(rgba(CYAN_RGB, 0.44), 4, 0).upcast();
        let time_frozen_border_style: Gd<StyleBox> =
            make_outline_style(rgba(GOLD_RGB, 0.54), 4, 0).upcast();
        let mut time_border_panel = Panel::new_alloc();
        time_border_panel.set_name("TimeDilationBorder");
        time_border_panel.set_anchors_preset(LayoutPreset::FULL_RECT);
        time_border_panel.set_mouse_filter(MouseFilter::IGNORE);
        time_border_panel.add_theme_stylebox_override("panel", &time_slow_border_style);
        time_border_panel.set_visible(false);
        screen_fx_root.add_child(&time_border_panel);

        // Container for all 4-corner gameplay HUD widgets & banners so modals hide them cleanly.
        let mut hud_chrome_root = Control::new_alloc();
        hud_chrome_root.set_name("HudChromeRoot");
        hud_chrome_root.set_anchors_preset(LayoutPreset::FULL_RECT);
        hud_chrome_root.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&hud_chrome_root);

        let mut top_right_root = make_anchor_root("HudTopRight", UiAnchor::TopRight);
        hud_chrome_root.add_child(&top_right_root);
        let mut bottom_left_root = make_anchor_root("HudBottomLeft", UiAnchor::BottomLeft);
        hud_chrome_root.add_child(&bottom_left_root);
        let mut bottom_right_root = make_anchor_root("HudBottomRight", UiAnchor::BottomRight);
        hud_chrome_root.add_child(&bottom_right_root);
        let mut top_center_root = make_anchor_root("HudTopCenter", UiAnchor::TopCenter);
        hud_chrome_root.add_child(&top_center_root);
        let mut bottom_center_root = make_anchor_root("HudBottomCenter", UiAnchor::BottomCenter);
        hud_chrome_root.add_child(&bottom_center_root);

        let storybook_map_mat = create_storybook_map_material(&mut loader);
        let prewarm_map_rect = storybook_map_mat.as_ref().map(|mat| {
            let mut r = TextureRect::new_alloc();
            r.set_name("HudMinimapShaderPrewarm");
            r.set_mouse_filter(MouseFilter::IGNORE);
            r.set_texture(&map_tex);
            r.set_expand_mode(ExpandMode::IGNORE_SIZE);
            r.set_position(Vector2::ZERO);
            r.set_size(Vector2::new(2.0, 2.0));
            r.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.01));
            r.set_material(mat);
            r.set_visible(false);
            layer.add_child(&r);
            r
        });

        // === TOP-LEFT: Golden Chaos Pill overlapping Tangerine Flame Combo Pill + Cream Popups ===
        // Add `combo_pill` before `chaos_pill` so the golden pill overlaps the left edge of the tangerine pill.
        let combo_w = COMBO_PILL_RECT_PX[2] - COMBO_PILL_RECT_PX[0];
        let combo_h = COMBO_PILL_RECT_PX[3] - COMBO_PILL_RECT_PX[1];
        let combo_style = make_puffy_stylebox(
            PALETTE_COMBO,
            PuffyShape::ExactBox {
                w: combo_w as u32,
                h: combo_h as u32,
                pad: 6,
                radius: (combo_h * 0.5) as u32,
            },
            0.0,
        );
        let mut combo_pill = make_styled_panel(
            Vector2::new(COMBO_PILL_RECT_PX[0], COMBO_PILL_RECT_PX[1]),
            Vector2::new(combo_w, combo_h),
            &combo_style,
        );
        combo_pill.set_pivot_offset(Vector2::new(combo_w * 0.5, combo_h * 0.5));
        let mut combo_flame_icon = make_sticker_icon_rect(
            StickerIcon::ComboFlame,
            Vector2::new(13.0, -6.0),
            Vector2::new(36.0, 36.0),
        );
        combo_flame_icon.set_pivot_offset(Vector2::new(18.0, 18.0));
        combo_pill.add_child(&combo_flame_icon);

        let mut combo_label = make_bright_label("x1", FONT_TITLE_MD_PX, Color::WHITE);
        combo_label.set_position(Vector2::new(41.0, 2.0));
        combo_label.set_size(Vector2::new(46.0, 28.0));
        combo_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        combo_label.set_vertical_alignment(VerticalAlignment::CENTER);
        combo_pill.add_child(&combo_label);
        hud_chrome_root.add_child(&combo_pill);

        let chaos_w = CHAOS_PILL_RECT_PX[2] - CHAOS_PILL_RECT_PX[0];
        let chaos_h = CHAOS_PILL_RECT_PX[3] - CHAOS_PILL_RECT_PX[1];
        let chaos_style = make_puffy_stylebox(
            PALETTE_GOLD,
            PuffyShape::ExactBox {
                w: chaos_w as u32,
                h: chaos_h as u32,
                pad: 6,
                radius: (chaos_h * 0.5) as u32,
            },
            0.0,
        );
        let mut chaos_pill = make_styled_panel(
            Vector2::new(CHAOS_PILL_RECT_PX[0], CHAOS_PILL_RECT_PX[1]),
            Vector2::new(chaos_w, chaos_h),
            &chaos_style,
        );
        chaos_pill.set_pivot_offset(Vector2::new(chaos_w * 0.5, chaos_h * 0.5));
        let bolt_icon = make_sticker_icon_rect(
            StickerIcon::LightningBurst,
            Vector2::new(3.0, 1.0),
            Vector2::new(38.0, 38.0),
        );
        chaos_pill.add_child(&bolt_icon);

        let mut score_label = make_bright_label("0", FONT_COMBO_PX, Color::WHITE);
        score_label.set_position(Vector2::new(42.0, 4.0));
        score_label.set_size(Vector2::new(116.0, 32.0));
        score_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        score_label.set_vertical_alignment(VerticalAlignment::CENTER);
        chaos_pill.add_child(&score_label);
        hud_chrome_root.add_child(&chaos_pill);

        let popup_pill_style = make_puffy_stylebox(
            PALETTE_CREAM,
            PuffyShape::ExactBox {
                w: POPUP_PILL_W_PX as u32,
                h: POPUP_PILL_H_PX as u32,
                pad: 6,
                radius: 12,
            },
            0.0,
        );
        let popup_textures = [
            make_sticker_texture(StickerIcon::PopupSodaCup),
            make_sticker_texture(StickerIcon::PopupBurger),
            make_sticker_texture(StickerIcon::PopupPaw),
            make_sticker_texture(StickerIcon::PopupWheel),
            make_sticker_texture(StickerIcon::Trophy),
            make_sticker_texture(StickerIcon::PopupStar),
        ];
        let popup_pills: [PopupPillNodes; POPUP_SLOT_COUNT] = std::array::from_fn(|i| {
            let px = POPUP_ROW_X_PX + i as f32 * (POPUP_PILL_W_PX + POPUP_PILL_GAP_PX);
            let mut panel = make_styled_panel(
                Vector2::new(px, POPUP_ROW_Y_PX),
                Vector2::new(POPUP_PILL_W_PX, POPUP_PILL_H_PX),
                &popup_pill_style,
            );
            panel.set_pivot_offset(Vector2::new(POPUP_PILL_W_PX * 0.5, POPUP_PILL_H_PX * 0.5));
            panel.set_visible(false);
            let mut icon = TextureRect::new_alloc();
            icon.set_mouse_filter(MouseFilter::IGNORE);
            icon.set_expand_mode(ExpandMode::IGNORE_SIZE);
            icon.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
            icon.set_position(Vector2::new(6.0, 4.0));
            icon.set_size(Vector2::new(16.0, 16.0));
            panel.add_child(&icon);

            let mut label = make_bold_label("+0", FONT_SMALL_PX, rgb(ESPRESSO_INK_RGB));
            label.set_position(Vector2::new(23.0, 1.0));
            label.set_size(Vector2::new(40.0, 21.0));
            label.set_horizontal_alignment(HorizontalAlignment::CENTER);
            label.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&label);
            hud_chrome_root.add_child(&panel);
            PopupPillNodes {
                panel,
                icon,
                label,
                last_seq: None,
                last_points: None,
                last_icon: None,
                pop_in_secs: POPUP_POP_DURATION_SECS,
            }
        });

        // === TOP-RIGHT: Rounded Milky-White Minimap + Paw Pin + 3 Collectible Pills ===
        let mini_w = MINI_FRAME_RECT_PX[2] - MINI_FRAME_RECT_PX[0];
        let mini_h = MINI_FRAME_RECT_PX[3] - MINI_FRAME_RECT_PX[1];
        let mut mini_frame = make_styled_panel(
            Vector2::new(MINI_FRAME_RECT_PX[0], MINI_FRAME_RECT_PX[1]),
            Vector2::new(mini_w, mini_h),
            &make_tray_style(17, 0.58),
        );

        let mut mini_clip = Panel::new_alloc();
        mini_clip.set_mouse_filter(MouseFilter::IGNORE);
        mini_clip.set_position(Vector2::new(MINI_MAP_INSET_PX, MINI_MAP_INSET_PX));
        mini_clip.set_size(Vector2::new(MINI_MAP_W_PX, MINI_MAP_H_PX));
        mini_clip.set_clip_children_mode(ClipChildrenMode::ONLY);
        mini_clip.add_theme_stylebox_override(
            "panel",
            &make_box_style(Color::WHITE, Color::WHITE, 0, MINI_MAP_RADIUS_PX, 0.0),
        );

        let mut mini_tex = TextureRect::new_alloc();
        mini_tex.set_mouse_filter(MouseFilter::IGNORE);
        mini_tex.set_texture(&map_tex);
        mini_tex.set_expand_mode(ExpandMode::IGNORE_SIZE);
        mini_tex.set_position(Vector2::ZERO);
        mini_tex.set_size(Vector2::new(MINI_MAP_W_PX, MINI_MAP_H_PX));
        if let Some(mat) = storybook_map_mat.as_ref() {
            mini_tex.set_material(mat);
        }
        mini_clip.add_child(&mini_tex);

        let mut sheen = TextureRect::new_alloc();
        sheen.set_mouse_filter(MouseFilter::IGNORE);
        sheen.set_expand_mode(ExpandMode::IGNORE_SIZE);
        sheen.set_position(Vector2::ZERO);
        sheen.set_size(Vector2::new(MINI_MAP_W_PX, MINI_MAP_H_PX));
        if let Some(tex) = make_minimap_sheen_texture(
            MINI_MAP_W_PX as u32,
            MINI_MAP_H_PX as u32,
            MINI_MAP_RADIUS_PX as u32,
        ) {
            sheen.set_texture(&tex);
        }
        mini_clip.add_child(&sheen);
        mini_frame.add_child(&mini_clip);

        let mini_pin_base_pos = Vector2::new(MINI_MAP_INSET_PX, MINI_MAP_INSET_PX);
        let mini_friend_styles: [Gd<StyleBoxFlat>; HUD_MAX_REMOTE_FRIENDS] =
            std::array::from_fn(|_| {
                make_box_style(
                    rgb(CYAN_RGB),
                    Color::WHITE,
                    BORDER_HAIRLINE_PX,
                    (MINI_FRIEND_PIN_PX * 0.5).ceil() as i32,
                    0.0,
                )
            });
        let mini_friend_pins: [Gd<Panel>; HUD_MAX_REMOTE_FRIENDS] = std::array::from_fn(|i| {
            let mut pin = Panel::new_alloc();
            pin.set_name(&format!("MiniFriendPin{i}"));
            pin.set_mouse_filter(MouseFilter::IGNORE);
            pin.set_size(Vector2::new(MINI_FRIEND_PIN_PX, MINI_FRIEND_PIN_PX));
            pin.set_visible(false);
            pin.add_theme_stylebox_override("panel", &mini_friend_styles[i]);
            mini_frame.add_child(&pin);
            pin
        });
        let mini_player_pin = make_sticker_icon_rect(
            StickerIcon::PawMapPin,
            mini_pin_base_pos,
            Vector2::new(MINI_PIN_W_PX, MINI_PIN_H_PX),
        );
        mini_frame.add_child(&mini_player_pin);
        top_right_root.add_child(&mini_frame);

        let collect_pill_style = make_puffy_stylebox(
            PALETTE_CREAM,
            PuffyShape::ExactBox {
                w: COLLECT_PILL_W_PX as u32,
                h: COLLECT_PILL_H_PX as u32,
                pad: 6,
                radius: 12,
            },
            0.0,
        );
        let make_collect_pill =
            |parent: &mut Gd<Control>, idx: usize, icon: StickerIcon, text: &str| -> Gd<Label> {
                let px = COLLECTIBLES_ROW_RECT_PX[0]
                    + idx as f32 * (COLLECT_PILL_W_PX + COLLECT_PILL_GAP_PX);
                let mut pill = make_styled_panel(
                    Vector2::new(px, COLLECTIBLES_ROW_RECT_PX[1]),
                    Vector2::new(COLLECT_PILL_W_PX, COLLECT_PILL_H_PX),
                    &collect_pill_style,
                );
                let ic = make_sticker_icon_rect(icon, Vector2::new(5.0, 4.5), Vector2::new(15.0, 15.0));
                pill.add_child(&ic);
                let mut lbl = make_bold_label(text, FONT_CAPTION_PX, rgb(ESPRESSO_INK_RGB));
                lbl.set_position(Vector2::new(20.0, 1.0));
                lbl.set_size(Vector2::new(36.0, 21.0));
                lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
                lbl.set_vertical_alignment(VerticalAlignment::CENTER);
                pill.add_child(&lbl);
                parent.add_child(&pill);
                lbl
            };
        let trophies_label =
            make_collect_pill(&mut top_right_root, 0, StickerIcon::Trophy, "0/30");
        let rings_label =
            make_collect_pill(&mut top_right_root, 1, StickerIcon::StuntRing, "0/24");
        let dens_label = make_collect_pill(&mut top_right_root, 2, StickerIcon::HoardDen, "0/33");

        let mp_w = MP_BADGE_RECT_PX[2] - MP_BADGE_RECT_PX[0];
        let mp_h = MP_BADGE_RECT_PX[3] - MP_BADGE_RECT_PX[1];
        let mp_badge_style = make_puffy_stylebox(
            PALETTE_PURPLE,
            PuffyShape::ExactBox {
                w: mp_w as u32,
                h: mp_h as u32,
                pad: 6,
                radius: 13,
            },
            0.0,
        );
        let mp_host_tex = make_sticker_texture(StickerIcon::MenuMultiplayer);
        let mp_client_tex = make_sticker_texture(StickerIcon::MenuSignal);
        let mut mp_badge_panel = make_styled_panel(
            Vector2::new(MP_BADGE_RECT_PX[0], MP_BADGE_RECT_PX[1]),
            Vector2::new(mp_w, mp_h),
            &mp_badge_style,
        );
        mp_badge_panel.set_name("HudMultiplayerBadge");
        mp_badge_panel.set_visible(false);
        let mut mp_badge_icon = make_sticker_icon_rect(
            StickerIcon::MenuMultiplayer,
            Vector2::new(8.0, (mp_h - 16.0) * 0.5),
            Vector2::new(16.0, 16.0),
        );
        if let Some(tex) = &mp_host_tex {
            mp_badge_icon.set_texture(tex);
        }
        mp_badge_panel.add_child(&mp_badge_icon);
        let mut mp_badge_label = make_bright_label("", FONT_CAPTION_PX, Color::WHITE);
        mp_badge_label.set_position(Vector2::new(26.0, 0.0));
        mp_badge_label.set_size(Vector2::new(mp_w - 34.0, mp_h));
        mp_badge_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        mp_badge_label.set_vertical_alignment(VerticalAlignment::CENTER);
        mp_badge_panel.add_child(&mp_badge_label);
        top_right_root.add_child(&mp_badge_panel);

        // === BOTTOM-LEFT: Staggered 2-over-3 Glossy Circular Ability Buttons ===
        let keycap_style = make_mini_badge_style(PALETTE_CREAM);
        let ability_buttons = [
            build_ability_button(
                &mut bottom_left_root,
                ABILITY_BTN_COORDS_PX[0].0,
                ABILITY_BTN_COORDS_PX[0].1,
                PALETTE_LIME,
                StickerIcon::AbilityJump,
                GameAction::Jump,
                "Space",
                &keycap_style,
            ),
            build_ability_button(
                &mut bottom_left_root,
                ABILITY_BTN_COORDS_PX[1].0,
                ABILITY_BTN_COORDS_PX[1].1,
                PALETTE_TEAL,
                StickerIcon::AbilityCrouch,
                GameAction::Crouch,
                "C",
                &keycap_style,
            ),
            build_ability_button(
                &mut bottom_left_root,
                ABILITY_BTN_COORDS_PX[2].0,
                ABILITY_BTN_COORDS_PX[2].1,
                PALETTE_ORANGE,
                StickerIcon::AbilityBite,
                GameAction::Interact,
                "E",
                &keycap_style,
            ),
            build_ability_button(
                &mut bottom_left_root,
                ABILITY_BTN_COORDS_PX[3].0,
                ABILITY_BTN_COORDS_PX[3].1,
                PALETTE_BERRY,
                StickerIcon::AbilityAttack,
                GameAction::Attack,
                "F",
                &keycap_style,
            ),
            build_ability_button(
                &mut bottom_left_root,
                ABILITY_BTN_COORDS_PX[4].0,
                ABILITY_BTN_COORDS_PX[4].1,
                PALETTE_PURPLE,
                StickerIcon::AbilityRagdoll,
                GameAction::Ragdoll,
                "Q",
                &keycap_style,
            ),
        ];

        // === BOTTOM-RIGHT: Milky-White 7-Slot Gadget Dock with Golden Active Frame & Sparkles ===
        let tray_w = GEAR_DOCK_RECT_PX[2] - GEAR_DOCK_RECT_PX[0];
        let dock_tray = make_styled_panel(
            Vector2::new(GEAR_DOCK_RECT_PX[0], GEAR_DOCK_RECT_PX[1]),
            Vector2::new(tray_w, GEAR_TRAY_H_PX),
            &make_tray_style(14, HUD_TRAY_ALPHA),
        );
        bottom_right_root.add_child(&dock_tray);

        let gear_slot_idle_style: Gd<StyleBox> = make_box_style(
            rgba([0.96, 0.95, 0.93], 0.56),
            rgba(CARD_INNER_RGB, 0.92),
            BORDER_HAIRLINE_PX,
            9,
            0.0,
        )
        .upcast();
        let gear_slot_equipped_style: Gd<StyleBox> = make_box_style(
            rgba([1.0, 0.99, 0.95], 0.86),
            rgba(GOLD_RGB, 0.72),
            BORDER_HAIRLINE_PX,
            9,
            0.0,
        )
        .upcast();
        let gear_equipped_pip_style: Gd<StyleBox> =
            make_box_style(rgb(EMERALD_RGB), Color::WHITE, BORDER_HAIRLINE_PX, 3, 0.0).upcast();
        let gear_slot_active_style = make_active_gold_slot_stylebox(GEAR_SLOT_SIZE_PX as u32, 6);
        let gear_badge_idle_style = make_mini_badge_style(PALETTE_CREAM);
        let gear_badge_active_style = make_mini_badge_style(PALETTE_GOLD);

        let gear_slots: [GearDockSlotNodes; GEAR_SLOT_COUNT] = std::array::from_fn(|i| {
            let sx = GEAR_SLOT_X0_PX + i as f32 * (GEAR_SLOT_SIZE_PX + GEAR_SLOT_GAP_PX);
            let mut frame = make_styled_panel(
                Vector2::new(sx, GEAR_SLOT_Y_PX),
                Vector2::new(GEAR_SLOT_SIZE_PX, GEAR_SLOT_SIZE_PX),
                &gear_slot_idle_style,
            );
            frame.set_pivot_offset(Vector2::new(GEAR_SLOT_SIZE_PX * 0.5, GEAR_SLOT_SIZE_PX * 0.5));
            let icon_off = (GEAR_SLOT_SIZE_PX - GEAR_ICON_PX) * 0.5;
            let icon_rect = make_sticker_icon_rect(
                GEAR_DOCK_ICONS[i],
                Vector2::new(icon_off, icon_off),
                Vector2::new(GEAR_ICON_PX, GEAR_ICON_PX),
            );
            frame.add_child(&icon_rect);
            let mut cooldown_overlay = ColorRect::new_alloc();
            cooldown_overlay.set_mouse_filter(MouseFilter::IGNORE);
            cooldown_overlay.set_color(rgba(WARM_SHADOW_RGB, 0.28));
            cooldown_overlay.set_position(Vector2::new(3.0, GEAR_SLOT_SIZE_PX - 3.0));
            cooldown_overlay.set_size(Vector2::new(GEAR_SLOT_SIZE_PX - 6.0, 0.0));
            cooldown_overlay.set_visible(false);
            frame.add_child(&cooldown_overlay);
            let mut equipped_pip = make_styled_panel(
                Vector2::new(GEAR_SLOT_SIZE_PX - 8.0, 2.0),
                Vector2::new(6.0, 6.0),
                &gear_equipped_pip_style,
            );
            equipped_pip.set_visible(false);
            frame.add_child(&equipped_pip);
            bottom_right_root.add_child(&frame);

            let bx = sx + (GEAR_SLOT_SIZE_PX - GEAR_BADGE_W_PX) * 0.5;
            let mut badge_panel = make_styled_panel(
                Vector2::new(bx, GEAR_BADGE_Y_PX),
                Vector2::new(GEAR_BADGE_W_PX, GEAR_BADGE_H_PX),
                &gear_badge_idle_style,
            );
            let num_text = (i + 1).to_string();
            let mut badge_label = make_bold_label(&num_text, FONT_BADGE_PX, rgb(ESPRESSO_INK_RGB));
            badge_label.set_position(Vector2::new(0.0, -1.0));
            badge_label.set_size(Vector2::new(GEAR_BADGE_W_PX, GEAR_BADGE_H_PX - 1.0));
            badge_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
            badge_label.set_vertical_alignment(VerticalAlignment::CENTER);
            badge_panel.add_child(&badge_label);
            bottom_right_root.add_child(&badge_panel);

            GearDockSlotNodes {
                frame,
                cooldown_overlay,
                equipped_pip,
                badge_panel,
                badge_label,
                last_state: 0,
            }
        });

        let sparkle_tex = make_sticker_texture(StickerIcon::Sparkle);
        let gear_sparkles: [Gd<TextureRect>; 4] = std::array::from_fn(|i| {
            let sz = if i % 2 == 0 { 18.0 } else { 13.0 };
            let mut sp = TextureRect::new_alloc();
            sp.set_mouse_filter(MouseFilter::IGNORE);
            sp.set_expand_mode(ExpandMode::IGNORE_SIZE);
            sp.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
            sp.set_size(Vector2::new(sz, sz));
            sp.set_visible(false);
            if let Some(tex) = &sparkle_tex {
                sp.set_texture(tex);
            }
            bottom_right_root.add_child(&sp);
            sp
        });

        // Conditional compact gear status pill (hidden unless Bullet Time / Time Frozen / Splatiens / cooldown).
        let gs_w = GEAR_STATUS_RECT_PX[2] - GEAR_STATUS_RECT_PX[0];
        let gs_h = GEAR_STATUS_RECT_PX[3] - GEAR_STATUS_RECT_PX[1];
        let gs_shape = PuffyShape::ExactBox {
            w: gs_w as u32,
            h: gs_h as u32,
            pad: 6,
            radius: 12,
        };
        let gear_status_cream_style = make_puffy_stylebox(PALETTE_CREAM_HOVER, gs_shape, 0.0);
        let gear_status_slow_style = make_puffy_stylebox(PALETTE_TEAL, gs_shape, 0.0);
        let gear_status_frozen_style = make_puffy_stylebox(PALETTE_PURPLE, gs_shape, 0.0);
        let gear_status_textures = [
            make_sticker_texture(StickerIcon::Sparkle),
            make_sticker_texture(StickerIcon::Stopwatch),
            make_sticker_texture(StickerIcon::BombDetonate),
        ];
        let mut gear_status_panel = make_styled_panel(
            Vector2::new(GEAR_STATUS_RECT_PX[0], GEAR_STATUS_RECT_PX[1]),
            Vector2::new(gs_w, gs_h),
            &gear_status_cream_style,
        );
        gear_status_panel.set_visible(false);
        let gear_status_icon = make_sticker_icon_rect(
            StickerIcon::Sparkle,
            Vector2::new(9.0, (gs_h - 15.0) * 0.5),
            Vector2::new(15.0, 15.0),
        );
        gear_status_panel.add_child(&gear_status_icon);
        let mut gear_status_label = make_bold_label("", FONT_CAPTION_PX, rgb(ESPRESSO_INK_RGB));
        gear_status_label.set_position(Vector2::new(28.0, 0.0));
        gear_status_label.set_size(Vector2::new(gs_w - 36.0, gs_h));
        gear_status_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        gear_status_label.set_vertical_alignment(VerticalAlignment::CENTER);
        gear_status_label.set_clip_text(true);
        gear_status_panel.add_child(&gear_status_label);
        bottom_right_root.add_child(&gear_status_panel);

        // === Conditional Top-Center Active Event Banner (hidden when idle) ===
        let event_w = EVENT_BANNER_RECT_PX[2] - EVENT_BANNER_RECT_PX[0];
        let event_h = EVENT_BANNER_RECT_PX[3] - EVENT_BANNER_RECT_PX[1];
        let event_shape = PuffyShape::ExactBox {
            w: event_w as u32,
            h: event_h as u32,
            pad: 6,
            radius: 18,
        };
        let event_challenge_style = make_puffy_stylebox(PALETTE_GOLD, event_shape, 0.0);
        let event_race_style = make_puffy_stylebox(PALETTE_LIME, event_shape, 0.0);
        let event_challenge_tex = make_sticker_texture(StickerIcon::Target);
        let event_race_tex = make_sticker_texture(StickerIcon::CheckeredFlag);
        let mut event_panel = make_styled_panel(
            Vector2::new(EVENT_BANNER_RECT_PX[0], EVENT_BANNER_RECT_PX[1]),
            Vector2::new(event_w, event_h),
            &event_challenge_style,
        );
        event_panel.set_visible(false);

        let mut event_icon = make_sticker_icon_rect(
            StickerIcon::Target,
            Vector2::new(12.0, 8.0),
            Vector2::new(28.0, 28.0),
        );
        if let Some(tex) = &event_challenge_tex {
            event_icon.set_texture(tex);
        }
        event_panel.add_child(&event_icon);

        let mut event_title = make_bright_label("", FONT_SUBHEAD_PX, Color::WHITE);
        event_title.set_position(Vector2::new(44.0, 3.0));
        event_title.set_size(Vector2::new(event_w - 150.0, 18.0));
        event_title.set_clip_text(true);
        event_panel.add_child(&event_title);

        let stopwatch_icon = make_sticker_icon_rect(
            StickerIcon::Stopwatch,
            Vector2::new(event_w - 104.0, 4.0),
            Vector2::new(16.0, 16.0),
        );
        event_panel.add_child(&stopwatch_icon);

        let mut event_timer = make_bright_label("0.0s", FONT_TITLE_SM_PX, Color::WHITE);
        event_timer.set_position(Vector2::new(event_w - 86.0, 2.0));
        event_timer.set_size(Vector2::new(74.0, 18.0));
        event_timer.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        event_panel.add_child(&event_timer);

        let mut event_sub = make_bright_label("", FONT_CAPTION_PX, Color::WHITE);
        event_sub.set_position(Vector2::new(44.0, 20.0));
        event_sub.set_size(Vector2::new(event_w - 142.0, 15.0));
        event_sub.set_clip_text(true);
        event_panel.add_child(&event_sub);

        let cancel_hint_icon = make_sticker_icon_rect(
            StickerIcon::CancelCross,
            Vector2::new(event_w - 94.0, 21.0),
            Vector2::new(13.0, 13.0),
        );
        event_panel.add_child(&cancel_hint_icon);

        let mut cancel_hint_label = make_bright_label("X Cancel", FONT_BADGE_PX, Color::WHITE);
        cancel_hint_label.set_position(Vector2::new(event_w - 79.0, 20.0));
        cancel_hint_label.set_size(Vector2::new(67.0, 15.0));
        cancel_hint_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        event_panel.add_child(&cancel_hint_label);

        let (event_bar_track, event_bar_fill) = make_value_bar_fill(
            Vector2::new(44.0, 36.5),
            Vector2::new(EVENT_BAR_TRACK_W_PX, EVENT_BAR_H_PX),
            1.0,
            rgb(GOLD_BRIGHT_RGB),
        );
        event_panel.add_child(&event_bar_track);
        top_center_root.add_child(&event_panel);

        // === Conditional Celebration / Zone Discovery Toast (hidden when idle) ===
        let toast_textures = [
            make_sticker_texture(StickerIcon::PawMapPin),
            make_sticker_texture(StickerIcon::HoardDen),
            make_sticker_texture(StickerIcon::Magnifier),
            make_sticker_texture(StickerIcon::CheckeredFlag),
            make_sticker_texture(StickerIcon::Target),
            make_sticker_texture(StickerIcon::Trophy),
            make_sticker_texture(StickerIcon::StuntRing),
            make_sticker_texture(StickerIcon::PopupStar),
        ];
        let toast_style = make_puffy_stylebox(
            PALETTE_GOLD_CARD,
            PuffyShape::ExactBox {
                w: TOAST_W_PX as u32,
                h: TOAST_H_PX as u32,
                pad: 6,
                radius: 18,
            },
            0.0,
        );
        let mut toast_panel = make_styled_panel(
            Vector2::new(TOAST_X_PX, TOAST_IDLE_Y_PX),
            Vector2::new(TOAST_W_PX, TOAST_H_PX),
            &toast_style,
        );
        toast_panel.set_pivot_offset(Vector2::new(TOAST_W_PX * 0.5, TOAST_H_PX * 0.5));
        toast_panel.set_visible(false);
        let (init_toast_icon_x, init_toast_lbl_x, init_toast_lbl_w) =
            compute_toast_content_layout(0.0, 0.0);
        let mut toast_icon = make_sticker_icon_rect(
            StickerIcon::PopupStar,
            Vector2::new(init_toast_icon_x, (TOAST_H_PX - TOAST_ICON_PX) * 0.5),
            Vector2::new(TOAST_ICON_PX, TOAST_ICON_PX),
        );
        if let Some(tex) = &toast_textures[toast_icon_slot(StickerIcon::PopupStar)] {
            toast_icon.set_texture(tex);
        }
        toast_panel.add_child(&toast_icon);
        let mut toast_title = make_bold_label("", FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
        toast_title.set_position(Vector2::new(init_toast_lbl_x, 4.0));
        toast_title.set_size(Vector2::new(init_toast_lbl_w, 20.0));
        toast_title.set_horizontal_alignment(HorizontalAlignment::CENTER);
        toast_title.set_clip_text(true);
        toast_panel.add_child(&toast_title);
        let mut toast_sub = make_cream_label("", FONT_SMALL_PX, rgb(COCOA_MUTED_RGB), false);
        toast_sub.set_position(Vector2::new(init_toast_lbl_x, 23.0));
        toast_sub.set_size(Vector2::new(init_toast_lbl_w, 18.0));
        toast_sub.set_horizontal_alignment(HorizontalAlignment::CENTER);
        toast_sub.set_clip_text(true);
        toast_panel.add_child(&toast_sub);
        top_center_root.add_child(&toast_panel);

        // === Conditional Interact Prompt Pill (hidden when idle) ===
        let prompt_w = PROMPT_PANEL_RECT_PX[2] - PROMPT_PANEL_RECT_PX[0];
        let prompt_h = PROMPT_PANEL_RECT_PX[3] - PROMPT_PANEL_RECT_PX[1];
        let prompt_style = make_puffy_stylebox(
            PALETTE_CREAM_HOVER,
            PuffyShape::ExactBox {
                w: prompt_w as u32,
                h: prompt_h as u32,
                pad: 6,
                radius: 15,
            },
            0.0,
        );
        let mut prompt_panel = make_styled_panel(
            Vector2::new(PROMPT_PANEL_RECT_PX[0], PROMPT_PANEL_RECT_PX[1]),
            Vector2::new(prompt_w, prompt_h),
            &prompt_style,
        );
        prompt_panel.set_pivot_offset(Vector2::new(prompt_w * 0.5, prompt_h * 0.5));
        prompt_panel.set_visible(false);
        let prompt_icon = make_sticker_icon_rect(
            StickerIcon::KeycapPrompt,
            Vector2::new(10.0, (prompt_h - 20.0) * 0.5),
            Vector2::new(20.0, 20.0),
        );
        prompt_panel.add_child(&prompt_icon);
        let mut prompt_label = make_bold_label("[E] Interact", FONT_BODY_PX, rgb(ESPRESSO_INK_RGB));
        prompt_label.set_position(Vector2::new(34.0, 0.0));
        prompt_label.set_size(Vector2::new(prompt_w - 44.0, prompt_h));
        prompt_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        prompt_label.set_vertical_alignment(VerticalAlignment::CENTER);
        prompt_label.set_clip_text(true);
        prompt_panel.add_child(&prompt_label);
        bottom_center_root.add_child(&prompt_panel);

        // === Sleek Bottom-Center Dynamic Controls Hint Strip (KBM / Gamepad live badges) ===
        let hint_h = CONTROLS_HINT_RECT_PX[3] - CONTROLS_HINT_RECT_PX[1];
        let mut controls_hint_label = make_bold_label(
            CONTROLS_HINT_DEFAULT_TEXT,
            FONT_TINY_PX,
            rgb(ESPRESSO_INK_RGB),
        );
        controls_hint_label.set_name("ControlsHintLabel");
        let init_controls_text_w = measure_label_text_width_px(
            &controls_hint_label,
            CONTROLS_HINT_DEFAULT_TEXT,
            FONT_TINY_PX,
        );
        let (init_hint_x, init_hint_w, init_hint_lbl_x, init_hint_lbl_w) =
            compute_controls_hint_layout(init_controls_text_w);
        let mut hint_pill_style = make_box_style(
            rgba(CREAM_BASE_RGB, 0.90),
            rgba(CARAMEL_BORDER_RGB, 0.85),
            BORDER_HAIRLINE_PX,
            10,
            0.0,
        );
        hint_pill_style.set_shadow_color(rgba(WARM_SHADOW_RGB, 0.20));
        hint_pill_style.set_shadow_size(3);
        hint_pill_style.set_shadow_offset(Vector2::new(0.0, 1.0));
        let mut controls_hint_panel = make_styled_panel(
            Vector2::new(init_hint_x, CONTROLS_HINT_RECT_PX[1]),
            Vector2::new(init_hint_w, hint_h),
            &hint_pill_style.upcast(),
        );
        controls_hint_panel.set_name("ControlsHintStrip");
        let device_icons = [
            make_sticker_texture(StickerIcon::KeyboardMouse),
            make_sticker_texture(StickerIcon::Gamepad),
            make_sticker_texture(StickerIcon::KeycapPrompt),
        ];
        let mut controls_hint_icon = make_sticker_icon_rect(
            StickerIcon::KeyboardMouse,
            Vector2::new(
                CONTROLS_HINT_PAD_LEFT_PX,
                (hint_h - CONTROLS_HINT_ICON_PX) * 0.5,
            ),
            Vector2::new(CONTROLS_HINT_ICON_PX, CONTROLS_HINT_ICON_PX),
        );
        if let Some(tex) = &device_icons[device_icon_slot(InputDeviceKind::KeyboardMouse)] {
            controls_hint_icon.set_texture(tex);
        }
        controls_hint_panel.add_child(&controls_hint_icon);
        controls_hint_label.set_position(Vector2::new(init_hint_lbl_x, 0.0));
        controls_hint_label.set_size(Vector2::new(init_hint_lbl_w, hint_h));
        controls_hint_label.set_horizontal_alignment(HorizontalAlignment::LEFT);
        controls_hint_label.set_vertical_alignment(VerticalAlignment::CENTER);
        controls_hint_label.set_clip_text(true);
        controls_hint_panel.add_child(&controls_hint_label);
        bottom_center_root.add_child(&controls_hint_panel);

        // === Conditional PA Loudspeaker Subtitle Pill (hidden when empty or suppressed) ===
        let pa_w = PA_SUBTITLE_RECT_PX[2] - PA_SUBTITLE_RECT_PX[0];
        let pa_h = PA_SUBTITLE_RECT_PX[3] - PA_SUBTITLE_RECT_PX[1];
        let pa_style_polite = make_pa_subtitle_style(PaToneProfile::Polite);
        let pa_style_cracked = make_pa_subtitle_style(PaToneProfile::Cracked);
        let pa_style_whispering = make_pa_subtitle_style(PaToneProfile::Whispering);
        let pa_style_celebratory = make_pa_subtitle_style(PaToneProfile::Celebratory);
        let mut pa_subtitle_panel = make_styled_panel(
            Vector2::new(PA_SUBTITLE_RECT_PX[0], PA_SUBTITLE_RECT_PX[1]),
            Vector2::new(pa_w, pa_h),
            &pa_style_polite,
        );
        pa_subtitle_panel.set_name("PaSubtitlePill");
        pa_subtitle_panel.set_visible(false);
        let pa_icon = make_sticker_icon_rect(
            StickerIcon::Megaphone,
            Vector2::new(14.0, (pa_h - 30.0) * 0.5),
            Vector2::new(30.0, 30.0),
        );
        pa_subtitle_panel.add_child(&pa_icon);
        let mut pa_subtitle_label =
            make_bold_label("", FONT_SMALL_PX, Color::from_rgba(1.0, 1.0, 1.0, 1.0));
        pa_subtitle_label.set_modulate(rgb(pa_tone_colors(PaToneProfile::Polite).text_rgb));
        pa_subtitle_label.set_position(Vector2::new(50.0, 4.0));
        pa_subtitle_label.set_size(Vector2::new(pa_w - 64.0, pa_h - 8.0));
        pa_subtitle_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        pa_subtitle_label.set_vertical_alignment(VerticalAlignment::CENTER);
        pa_subtitle_label.set_autowrap_mode(AutowrapMode::WORD_SMART);
        pa_subtitle_panel.add_child(&pa_subtitle_label);
        bottom_center_root.add_child(&pa_subtitle_panel);

        // === Fullscreen Storybook Master Map Overlay ([M]) ===
        let map_widgets = build_master_map_overlay(&map_tex, storybook_map_mat.as_ref());
        layer.add_child(&map_widgets.overlay);

        let initial_landmark = LANDMARKS[0].id;
        Ok(Self {
            layer,
            screen_fx_root,
            hud_chrome_root,
            bottom_left_root,
            bottom_right_root,
            gameplay_hud_visible: true,
            touch_controls_visible: false,
            prewarm_active: false,
            prewarm_map_rect,
            time_tint_rect,
            screen_fx_mat,
            last_screen_fx_visible: false,
            last_fx_time_mode: 0,
            last_fx_speed_lines: 0.0,
            last_fx_flash: 0.0,
            last_fx_flash_rgb: SCREEN_FX_DEFAULT_FLASH_RGB,
            last_fx_ripple: 0.0,
            story_celebration_active: false,
            time_border_panel,
            time_slow_border_style,
            time_frozen_border_style,
            chaos_pill,
            combo_pill,
            combo_flame_icon,
            score_label,
            combo_label,
            displayed_score: 0,
            target_score: 0,
            chaos_pop_secs: CHAOS_POP_DURATION_SECS,
            combo_pop_secs: COMBO_POP_DURATION_SECS,
            combo_flame_hot: false,
            popup_pills,
            popup_textures,
            mini_player_pin,
            mini_pin_base_pos,
            map_pin_base_pos: Vector2::new(MAP_ORIGIN_X_PX, MAP_ORIGIN_Y_PX),
            trophies_label,
            rings_label,
            dens_label,
            mp_badge_panel,
            mp_badge_icon,
            mp_badge_label,
            mp_host_tex,
            mp_client_tex,
            last_mp_badge_key: MpBadgeDirtyKey {
                active: false,
                is_host: false,
                player_count: 0,
                max_players: 0,
                ping_ms: 0,
            },
            mini_friend_pins,
            mini_friend_styles,
            map_friend_buttons: map_widgets.friend_buttons,
            map_friend_styles: map_widgets.friend_styles,
            map_friend_ids: [0; HUD_MAX_REMOTE_FRIENDS],
            map_friend_names: std::array::from_fn(|_| String::new()),
            last_mp_friend_states: [MpFriendPinState::default(); HUD_MAX_REMOTE_FRIENDS],
            mp_badge_buf: String::with_capacity(48),
            ability_buttons,
            gear_slots,
            gear_slot_idle_style,
            gear_slot_equipped_style,
            gear_slot_active_style,
            gear_badge_idle_style,
            gear_badge_active_style,
            gear_sparkles,
            gear_sparkle_active_slot: None,
            active_slot_pop_secs: SLOT_POP_DURATION_SECS,
            active_ability_max_cooldown_secs: 0.0,
            sparkle_phase_secs: 0.0,
            gear_status_panel,
            gear_status_icon,
            gear_status_label,
            gear_status_textures,
            last_gear_status_icon_kind: 0,
            gear_status_cream_style,
            gear_status_slow_style,
            gear_status_frozen_style,
            last_gear_status_mode: 0,
            event_panel,
            event_icon,
            event_challenge_tex,
            event_race_tex,
            event_bar_fill,
            event_title,
            event_timer,
            event_sub,
            cancel_hint_icon,
            cancel_hint_label,
            last_cancel_hint_visible: true,
            event_challenge_style,
            event_race_style,
            toast_panel,
            toast_icon,
            toast_textures,
            last_toast_icon: Some(StickerIcon::PopupStar),
            toast_title,
            toast_sub,
            prompt_panel,
            prompt_label,
            controls_hint_panel,
            controls_hint_icon,
            controls_hint_label,
            device_icons,
            last_controls_device: Some(InputDeviceKind::KeyboardMouse),
            pa_subtitle_panel,
            pa_subtitle_label,
            pa_style_polite,
            pa_style_cracked,
            pa_style_whispering,
            pa_style_celebratory,
            map_overlay: map_widgets.overlay,
            map_close_button: map_widgets.close_button,
            map_player_pin: map_widgets.player_pin,
            map_hint_label: map_widgets.hint_label,
            map_hint_icon: map_widgets.hint_icon,
            map_buttons: map_widgets.buttons,
            map_pin_normal_style: map_widgets.pin_normal_style,
            map_pin_discovered_style: map_widgets.pin_discovered_style,
            map_pin_hoarded_style: map_widgets.pin_hoarded_style,
            map_pin_selected_style: map_widgets.pin_selected_style,
            map_pin_hover_style: map_widgets.pin_hover_style,
            map_pin_focus_style: map_widgets.pin_focus_style,
            map_pin_pressed_style: map_widgets.pin_pressed_style,
            selected_landmark: initial_landmark,
            last_styled_selected_landmark: None,
            last_nearest_landmark: initial_landmark,
            map_challenge_markers: map_widgets.challenge_markers,
            map_race_markers: map_widgets.race_markers,
            map_challenge_open_style: map_widgets.challenge_open_style,
            map_challenge_done_style: map_widgets.challenge_done_style,
            map_race_open_style: map_widgets.race_open_style,
            map_race_done_style: map_widgets.race_done_style,
            map_activity_markers_positioned: false,
            last_map_challenge_done: [false; CHALLENGE_COUNT],
            last_map_race_done: [false; RACE_COUNT],
            map_secret_buttons: map_widgets.secret_buttons,
            map_secret_positions: [[0.0; 3]; SECRET_SITE_COUNT],
            map_secret_cave_style: map_widgets.secret_cave_style,
            map_secret_area_style: map_widgets.secret_area_style,
            map_secrets_legend_label: map_widgets.secrets_legend_label,
            last_map_secret_visible: [false; SECRET_SITE_COUNT],
            last_map_secrets_count: None,
            map_visible: false,
            hud_accum_secs: 0.0,
            force_dirty: true,
            last_input_display_rev: None,
            last_score: None,
            last_combo_mult: None,
            last_collectibles: None,
            last_event_key: ActiveEventBannerKey::Hidden,
            last_event_mode: EVENT_MODE_HIDDEN,
            last_event_urgent: false,
            last_toast_visible: false,
            toast_pop_secs: TOAST_POP_DURATION_SECS,
            last_gear_key: None,
            active_ability_cooldown_tenths: 0,
            world_time_scale_pct: 100,
            time_tint_mode: TIME_TINT_NONE,
            last_applied_time_tint_mode: TIME_TINT_NONE,
            time_queued_hits: 0,
            active_splatien_count: 0,
            pack2_gizmo_hint: Pack2HudHint::None,
            pack4_gizmo_hint: PACK4_HINT_NONE,
            in_water: false,
            is_underwater: false,
            water_depth_tenths: 0,
            last_prompt_visible: false,
            prompt_pop_secs: PROMPT_POP_DURATION_SECS,
            last_pa_subtitle_visible: false,
            last_pa_tone: Some(PaToneProfile::Polite),
            cinematic_hud_suppressed: false,
            last_pin_uv_q: None,
            last_map_pin_states: [PIN_STATE_UNSET; LandmarkId::COUNT],
            score_buf: String::with_capacity(24),
            combo_buf: String::with_capacity(16),
            popup_buf: String::with_capacity(24),
            collect_buf: String::with_capacity(16),
            event_title_buf: String::with_capacity(96),
            event_sub_buf: String::with_capacity(160),
            event_timer_buf: String::with_capacity(24),
            cancel_hint_buf: String::with_capacity(24),
            toast_title_buf: String::with_capacity(96),
            toast_sub_buf: String::with_capacity(160),
            gear_status_buf: String::with_capacity(128),
            keycap_buf: String::with_capacity(24),
            map_hint_buf: String::with_capacity(128),
            controls_hint_buf: String::with_capacity(128),
            prompt_buf: String::with_capacity(96),
            pa_subtitle_buf: String::with_capacity(256),
            pin_buf: String::with_capacity(48),
        })
    }

    #[inline]
    fn is_chrome_valid(&self) -> bool {
        self.layer.is_instance_valid()
            && self.hud_chrome_root.is_instance_valid()
            && self.score_label.is_instance_valid()
            && self.combo_label.is_instance_valid()
            && self.mini_player_pin.is_instance_valid()
    }

    #[inline]
    fn is_map_valid(&self) -> bool {
        self.layer.is_instance_valid()
            && self.map_overlay.is_instance_valid()
            && self.map_player_pin.is_instance_valid()
            && self.map_close_button.is_instance_valid()
            && self.map_hint_label.is_instance_valid()
            && self.map_hint_icon.is_instance_valid()
    }

    /// Returns whether the 4-corner gameplay HUD chrome is currently visible.
    #[inline]
    pub const fn is_gameplay_hud_visible(&self) -> bool {
        self.gameplay_hud_visible
    }

    /// Returns whether desktop bottom HUD chrome (ability domes, gear dock, hint bar) is shown.
    #[inline]
    pub const fn is_desktop_bottom_hud_visible(&self) -> bool {
        self.gameplay_hud_visible && !self.touch_controls_visible
    }

    /// Current bottom-center controls hint text (for debug / headless inspection).
    #[inline]
    pub fn controls_hint_text(&self) -> &str {
        &self.controls_hint_buf
    }

    /// Current Master Map header hint text (for debug / headless inspection).
    #[inline]
    pub fn map_hint_text(&self) -> &str {
        &self.map_hint_buf
    }

    /// Current contextual interaction prompt text, or `""` when hidden.
    #[inline]
    pub fn prompt_text(&self) -> &str {
        if self.last_prompt_visible {
            &self.prompt_buf
        } else {
            ""
        }
    }

    /// Hides the desktop bottom-left ability keycap cluster, bottom-right 7-slot gear dock,
    /// and bottom-center controls hint strip while mobile on-screen touch controls are visible
    /// so they never sit behind the virtual thumbstick or right-thumb action arc.
    pub fn set_touch_controls_visible(&mut self, visible: bool) {
        if self.touch_controls_visible == visible {
            return;
        }
        self.touch_controls_visible = visible;
        let show_desktop_bottom = !visible;
        if self.bottom_left_root.is_instance_valid() {
            self.bottom_left_root.set_visible(show_desktop_bottom);
        }
        if self.bottom_right_root.is_instance_valid() {
            self.bottom_right_root.set_visible(show_desktop_bottom);
        }
        if self.controls_hint_panel.is_instance_valid() {
            self.controls_hint_panel.set_visible(show_desktop_bottom);
        }
    }

    pub fn set_gameplay_hud_visible(&mut self, visible: bool) {
        if !self.hud_chrome_root.is_instance_valid() {
            self.gameplay_hud_visible = false;
            return;
        }
        if self.gameplay_hud_visible != visible {
            self.gameplay_hud_visible = visible;
            self.hud_chrome_root.set_visible(visible);
        }
        if self.screen_fx_root.is_instance_valid() {
            self.screen_fx_root
                .set_visible(self.gameplay_hud_visible || self.prewarm_active);
        }
    }

    /// Enables or disables startup shader prewarming for `screen_fx.gdshader` and
    /// `ui_minimap_storybook.gdshader` (including when booting straight into Main Menu).
    pub fn set_prewarm_active(&mut self, active: bool) {
        if self.prewarm_active == active {
            return;
        }
        self.prewarm_active = active;
        if self.screen_fx_root.is_instance_valid() {
            self.screen_fx_root
                .set_visible(self.gameplay_hud_visible || active);
        }
        if active {
            if self.screen_fx_mat.is_instance_valid() && self.time_tint_rect.is_instance_valid() {
                self.screen_fx_mat
                    .set_shader_parameter("time_mode", &0_i32.to_variant());
                self.screen_fx_mat
                    .set_shader_parameter("speed_lines", &0.0_f32.to_variant());
                self.screen_fx_mat
                    .set_shader_parameter("flash_strength", &0.0_f32.to_variant());
                self.screen_fx_mat
                    .set_shader_parameter("ripple_progress", &0.0_f32.to_variant());
                self.time_tint_rect.set_visible(true);
            }
            if let Some(rect) = self.prewarm_map_rect.as_mut()
                && rect.is_instance_valid()
            {
                rect.set_visible(true);
            }
        } else {
            if self.time_tint_rect.is_instance_valid() && !self.last_screen_fx_visible {
                self.time_tint_rect.set_visible(false);
            }
            if let Some(mut rect) = self.prewarm_map_rect.take()
                && rect.is_instance_valid()
            {
                rect.set_visible(false);
                if let Some(mut parent) = rect.get_parent() {
                    parent.remove_child(&rect);
                }
                rect.queue_free();
            }
        }
    }

    /// Immediately clears transient banners, PA subtitles, popup pills, and screen FX on Load/New Game.
    pub fn reset_transient_fx(&mut self) {
        self.set_pa_subtitle_with_tone("", None);
        self.time_tint_mode = TIME_TINT_NONE;
        self.last_applied_time_tint_mode = TIME_TINT_NONE;
        self.world_time_scale_pct = 100;
        self.time_queued_hits = 0;
        self.active_splatien_count = 0;
        self.active_ability_cooldown_tenths = 0;
        self.pack2_gizmo_hint = Pack2HudHint::None;
        self.pack4_gizmo_hint = PACK4_HINT_NONE;
        if self.time_border_panel.is_instance_valid() {
            self.time_border_panel.set_visible(false);
        }
        self.set_screen_fx(0.0, 0.0, SCREEN_FX_DEFAULT_FLASH_RGB, 0.0, 0.0);
        if self.toast_panel.is_instance_valid() {
            self.toast_panel.set_visible(false);
        }
        self.last_toast_visible = false;
        self.toast_pop_secs = TOAST_POP_DURATION_SECS;
        if self.prompt_panel.is_instance_valid() {
            self.prompt_panel.set_visible(false);
        }
        self.last_prompt_visible = false;
        self.prompt_pop_secs = PROMPT_POP_DURATION_SECS;
        for node in &mut self.popup_pills {
            if node.panel.is_instance_valid() {
                node.panel.set_visible(false);
                node.panel.set_scale(Vector2::ONE);
            }
            node.last_seq = None;
            node.last_points = None;
            node.last_icon = None;
            node.pop_in_secs = POPUP_POP_DURATION_SECS;
        }
        self.last_score = None;
        self.last_combo_mult = None;
        self.last_collectibles = None;
        self.last_gear_key = None;
        self.force_dirty = true;
    }

    /// Explicitly frees `HudLayer` and clears shared UI art/theme caches on teardown (`0` orphans).
    pub fn shutdown(&mut self) {
        self.set_prewarm_active(false);
        self.gameplay_hud_visible = false;
        self.map_visible = false;
        if self.layer.is_instance_valid() {
            if let Some(mut parent) = self.layer.get_parent() {
                parent.remove_child(&self.layer);
            }
            self.layer.queue_free();
        }
        clear_ui_art_cache();
        clear_ui_theme_cache();
    }

    /// Updates the PA loudspeaker subtitle pill with the default [`PaToneProfile::Polite`] style.
    /// Automatically stays hidden when `text` is blank or `cinematic_hud_suppressed` is `true`.
    pub fn set_pa_subtitle(&mut self, text: &str) {
        self.set_pa_subtitle_with_tone(text, Some(PaToneProfile::Polite));
    }

    /// Updates the PA loudspeaker subtitle pill text and tone-matched styling with dirty-checking
    /// and zero steady-state allocations. Stays hidden when `text` is blank or
    /// `cinematic_hud_suppressed` is `true`.
    pub fn set_pa_subtitle_with_tone(&mut self, text: &str, tone: Option<PaToneProfile>) {
        if !self.pa_subtitle_label.is_instance_valid()
            || !self.pa_subtitle_panel.is_instance_valid()
        {
            self.last_pa_subtitle_visible = false;
            return;
        }
        let trimmed = text.trim();
        if self.pa_subtitle_buf != trimmed {
            self.pa_subtitle_buf.clear();
            self.pa_subtitle_buf.push_str(trimmed);
            self.pa_subtitle_label.set_text(&self.pa_subtitle_buf);
        }
        let effective_tone = if trimmed.is_empty() {
            tone
        } else {
            Some(tone.unwrap_or(PaToneProfile::Polite))
        };
        if self.last_pa_tone != effective_tone {
            self.last_pa_tone = effective_tone;
            if let Some(active_tone) = effective_tone {
                let (style, text_col) = self.pa_tone_visuals(active_tone);
                self.pa_subtitle_panel
                    .add_theme_stylebox_override("panel", &style);
                self.pa_subtitle_label.set_modulate(text_col);
            }
        }
        self.sync_pa_subtitle_visibility();
    }

    fn pa_tone_visuals(&self, tone: PaToneProfile) -> (Gd<StyleBox>, Color) {
        let style = match tone {
            PaToneProfile::Polite => self.pa_style_polite.clone(),
            PaToneProfile::Cracked => self.pa_style_cracked.clone(),
            PaToneProfile::Whispering => self.pa_style_whispering.clone(),
            PaToneProfile::Celebratory => self.pa_style_celebratory.clone(),
        };
        let text_col = rgb(pa_tone_colors(tone).text_rgb);
        (style, text_col)
    }

    /// Suppresses or re-enables cinematic-gated HUD elements (such as the PA subtitle pill).
    pub fn set_cinematic_hud_suppressed(&mut self, suppressed: bool) {
        if self.cinematic_hud_suppressed != suppressed {
            self.cinematic_hud_suppressed = suppressed;
            self.sync_pa_subtitle_visibility();
        }
    }

    fn sync_pa_subtitle_visibility(&mut self) {
        if !self.pa_subtitle_panel.is_instance_valid() {
            self.last_pa_subtitle_visible = false;
            return;
        }
        let show = !self.pa_subtitle_buf.is_empty() && !self.cinematic_hud_suppressed;
        if self.last_pa_subtitle_visible != show {
            self.last_pa_subtitle_visible = show;
            self.pa_subtitle_panel.set_visible(show);
        }
    }

    pub fn set_map_visible(&mut self, visible: bool) {
        if !self.is_map_valid() {
            self.map_visible = false;
            return;
        }
        self.map_overlay.set_visible(visible);
        if self.map_visible != visible {
            self.map_visible = visible;
            if visible {
                self.selected_landmark = self.last_nearest_landmark;
                self.apply_map_pin_selection_style();
                self.force_dirty = true;
            }
        }
    }

    #[inline]
    pub fn selected_landmark(&self) -> LandmarkId {
        self.selected_landmark
    }

    pub fn handle_map_nav(&mut self, nav: &UiNavState) -> Option<MapNavAction> {
        if !self.is_map_valid() {
            self.map_visible = false;
            return None;
        }
        if !self.map_visible {
            return None;
        }
        if nav.cancel {
            return Some(MapNavAction::Close);
        }
        if nav.move_x != 0 || nav.move_y != 0 {
            let next = find_next_map_landmark(self.selected_landmark, nav.move_x, nav.move_y);
            if next != self.selected_landmark {
                self.selected_landmark = next;
                self.apply_map_pin_selection_style();
            }
        }
        if nav.confirm {
            return Some(MapNavAction::Teleport(self.selected_landmark));
        }
        None
    }

    fn map_pin_style_for_state(&self, state: u8) -> &Gd<StyleBox> {
        match state {
            PIN_STATE_HOARDED => &self.map_pin_hoarded_style,
            PIN_STATE_DISCOVERED => &self.map_pin_discovered_style,
            _ => &self.map_pin_normal_style,
        }
    }

    fn apply_map_pin_selection_style(&mut self) {
        if !self.is_map_valid() {
            return;
        }
        if self.last_styled_selected_landmark == Some(self.selected_landmark) {
            return;
        }
        let prev = self.last_styled_selected_landmark;
        self.last_styled_selected_landmark = Some(self.selected_landmark);
        let prev_state = prev.map_or(PIN_STATE_UNDISCOVERED, |id| {
            self.last_map_pin_states[id as usize]
        });
        let prev_style = self.map_pin_style_for_state(prev_state).clone();
        for (id, btn) in &mut self.map_buttons {
            if !btn.is_instance_valid() {
                continue;
            }
            if Some(*id) == prev {
                btn.add_theme_stylebox_override("normal", &prev_style);
                sync_button_icon_margins(btn);
                btn.add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
                btn.add_theme_constant_override("outline_size", 0);
            } else if *id == self.selected_landmark {
                btn.add_theme_stylebox_override("normal", &self.map_pin_selected_style);
                sync_button_icon_margins(btn);
                btn.add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
                btn.add_theme_constant_override("outline_size", 0);
                if btn.is_inside_tree()
                    && btn.is_visible_in_tree()
                    && btn.get_focus_mode() != FocusMode::NONE
                {
                    btn.grab_focus();
                }
            }
        }
    }

    /// Updates the top-right multiplayer badge and minimap / Master Map friend pins (dirty-checked).
    pub fn set_multiplayer_status(
        &mut self,
        active: bool,
        is_host: bool,
        player_count: usize,
        max_players: usize,
        ping_ms: u16,
        friends: &[HudRemoteFriend],
    ) {
        let badge_key = MpBadgeDirtyKey {
            active,
            is_host,
            player_count,
            max_players,
            ping_ms,
        };
        if self.last_mp_badge_key != badge_key
            && self.mp_badge_panel.is_instance_valid()
            && self.mp_badge_label.is_instance_valid()
        {
            let icon_needs_update =
                !self.last_mp_badge_key.active || self.last_mp_badge_key.is_host != is_host;
            self.last_mp_badge_key = badge_key;
            self.mp_badge_panel.set_visible(active);
            if active {
                if icon_needs_update && self.mp_badge_icon.is_instance_valid() {
                    let tex_opt = if is_host {
                        &self.mp_host_tex
                    } else {
                        &self.mp_client_tex
                    };
                    if let Some(tex) = tex_opt {
                        self.mp_badge_icon.set_texture(tex);
                    }
                }
                format_mp_badge_text(
                    &mut self.mp_badge_buf,
                    is_host,
                    player_count,
                    max_players,
                    ping_ms,
                );
                self.mp_badge_label.set_text(&self.mp_badge_buf);
            }
        }

        let visible_count = if active {
            friends.len().min(HUD_MAX_REMOTE_FRIENDS)
        } else {
            0
        };
        for i in 0..HUD_MAX_REMOTE_FRIENDS {
            if i >= visible_count {
                self.map_friend_ids[i] = 0;
                if self.last_mp_friend_states[i].visible {
                    self.last_mp_friend_states[i].visible = false;
                    if self.mini_friend_pins[i].is_instance_valid() {
                        self.mini_friend_pins[i].set_visible(false);
                    }
                    if self.map_friend_buttons[i].is_instance_valid() {
                        self.map_friend_buttons[i].set_visible(false);
                    }
                }
                continue;
            }
            let friend = &friends[i];
            let Some((u, v)) = finite_world_xz_to_uv(friend.pos.x, friend.pos.z) else {
                self.map_friend_ids[i] = 0;
                if self.last_mp_friend_states[i].visible {
                    self.last_mp_friend_states[i].visible = false;
                    if self.mini_friend_pins[i].is_instance_valid() {
                        self.mini_friend_pins[i].set_visible(false);
                    }
                    if self.map_friend_buttons[i].is_instance_valid() {
                        self.map_friend_buttons[i].set_visible(false);
                    }
                }
                continue;
            };
            self.map_friend_ids[i] = friend.id;
            let uv_q = (
                (u * MAP_VIEW_W_PX * PIN_QUANT_SCALE).round() as i32,
                (v * MAP_VIEW_H_PX * PIN_QUANT_SCALE).round() as i32,
            );
            let to_u8 = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
            let color_q = (
                to_u8(friend.color_rgb[0]),
                to_u8(friend.color_rgb[1]),
                to_u8(friend.color_rgb[2]),
            );
            let prev = self.last_mp_friend_states[i];
            if !prev.visible || prev.color_q != color_q {
                let col = Color::from_rgb(
                    friend.color_rgb[0].clamp(0.0, 1.0),
                    friend.color_rgb[1].clamp(0.0, 1.0),
                    friend.color_rgb[2].clamp(0.0, 1.0),
                );
                self.mini_friend_styles[i].set_bg_color(col);
                self.map_friend_styles[i].set_bg_color(col);
            }
            if !prev.visible || prev.uv_q != uv_q {
                if self.mini_friend_pins[i].is_instance_valid() {
                    self.mini_friend_pins[i].set_position(Vector2::new(
                        MINI_MAP_INSET_PX + u * MINI_MAP_W_PX - MINI_FRIEND_PIN_PX * 0.5,
                        MINI_MAP_INSET_PX + v * MINI_MAP_H_PX - MINI_FRIEND_PIN_PX * 0.5,
                    ));
                }
                if self.map_friend_buttons[i].is_instance_valid() {
                    let (mx, my) = world_xz_to_map_px(friend.pos.x, friend.pos.z);
                    self.map_friend_buttons[i].set_position(Vector2::new(
                        mx - MAP_FRIEND_PIN_PX * 0.5,
                        my - MAP_FRIEND_PIN_PX * 0.5,
                    ));
                }
            }
            if self.map_friend_names[i] != friend.name {
                self.map_friend_names[i].clear();
                self.map_friend_names[i].push_str(&friend.name);
                if self.map_friend_buttons[i].is_instance_valid() {
                    self.map_friend_buttons[i].set_tooltip_text(&self.map_friend_names[i]);
                }
            }
            if !prev.visible {
                if self.mini_friend_pins[i].is_instance_valid() {
                    self.mini_friend_pins[i].set_visible(true);
                }
                if self.map_friend_buttons[i].is_instance_valid() {
                    self.map_friend_buttons[i].set_visible(true);
                }
            }
            self.last_mp_friend_states[i] = MpFriendPinState {
                visible: true,
                uv_q,
                color_q,
            };
        }
    }

    pub fn mark_dirty(&mut self) {
        self.force_dirty = true;
    }

    pub fn set_active_ability_cooldown(&mut self, remaining_secs: f32) {
        let tenths = if remaining_secs.is_finite() && remaining_secs > 0.0 {
            (remaining_secs * 10.0).ceil() as u32
        } else {
            0
        };
        self.active_ability_cooldown_tenths = tenths;
    }

    pub fn set_ability_status(
        &mut self,
        remaining_cooldown_secs: f32,
        world_time_scale: f32,
        is_time_frozen: bool,
        queued_hits: u32,
        active_splatiens: usize,
    ) {
        self.set_active_ability_cooldown(remaining_cooldown_secs);
        let safe_scale = if world_time_scale.is_finite() {
            world_time_scale.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.world_time_scale_pct = (safe_scale * 100.0).round() as u16;
        self.time_tint_mode = if is_time_frozen {
            TIME_TINT_FROZEN
        } else if safe_scale < 0.95 {
            TIME_TINT_SLOW
        } else {
            TIME_TINT_NONE
        };
        self.time_queued_hits = queued_hits;
        self.active_splatien_count = active_splatiens.min(u8::MAX as usize) as u8;
        if self.time_tint_mode != self.last_applied_time_tint_mode {
            self.force_dirty = true;
        }
    }

    /// Keeps `screen_fx.gdshader` visible and advancing `fx_time` during celebratory post-game
    /// sparkles even when no transient speed/flash/time effect is active.
    pub fn set_story_celebration_active(&mut self, active: bool) {
        self.story_celebration_active = active;
    }

    /// Drives the full-screen `screen_fx.gdshader` HUD overlay (Bullet Time / Time Freeze
    /// vignettes, radial anime speed lines, impact edge flashes, and temporal shockwave ripples).
    ///
    /// Performs zero heap allocations and zero Godot shader parameter writes when idle.
    pub fn set_screen_fx(
        &mut self,
        speed_lines: f32,
        flash_strength: f32,
        flash_color: [f32; 3],
        ripple_progress: f32,
        elapsed_secs: f32,
    ) {
        if !self.time_tint_rect.is_instance_valid() || !self.screen_fx_mat.is_instance_valid() {
            self.last_screen_fx_visible = false;
            return;
        }
        let time_mode_i32 = time_tint_mode_to_shader_mode(self.time_tint_mode);
        let safe_speed = clamp_screen_fx_unit(speed_lines);
        let safe_flash = clamp_screen_fx_unit(flash_strength);
        let safe_ripple = clamp_screen_fx_unit(ripple_progress);
        let safe_rgb = clamp_screen_fx_rgb(flash_color);
        let safe_time = if elapsed_secs.is_finite() {
            elapsed_secs.max(0.0)
        } else {
            0.0
        };

        let any_active = is_screen_fx_active(
            time_mode_i32,
            safe_speed,
            safe_flash,
            safe_ripple,
            self.story_celebration_active,
        );
        if !any_active {
            if self.last_screen_fx_visible || (!self.prewarm_active && self.time_tint_rect.is_visible()) {
                self.screen_fx_mat
                    .set_shader_parameter("time_mode", &0_i32.to_variant());
                self.screen_fx_mat
                    .set_shader_parameter("speed_lines", &0.0_f32.to_variant());
                self.screen_fx_mat
                    .set_shader_parameter("flash_strength", &0.0_f32.to_variant());
                self.screen_fx_mat
                    .set_shader_parameter("ripple_progress", &0.0_f32.to_variant());
                if !self.prewarm_active {
                    self.time_tint_rect.set_visible(false);
                }
                self.last_screen_fx_visible = false;
                self.last_fx_time_mode = 0;
                self.last_fx_speed_lines = 0.0;
                self.last_fx_flash = 0.0;
                self.last_fx_ripple = 0.0;
            }
            return;
        }

        if !self.last_screen_fx_visible {
            self.time_tint_rect.set_visible(true);
            self.last_screen_fx_visible = true;
        }
        if self.last_fx_time_mode != time_mode_i32 {
            self.last_fx_time_mode = time_mode_i32;
            self.screen_fx_mat
                .set_shader_parameter("time_mode", &time_mode_i32.to_variant());
        }
        if (self.last_fx_speed_lines - safe_speed).abs() > SCREEN_FX_DIRTY_EPSILON
            || (safe_speed == 0.0 && self.last_fx_speed_lines != 0.0)
        {
            self.last_fx_speed_lines = safe_speed;
            self.screen_fx_mat
                .set_shader_parameter("speed_lines", &safe_speed.to_variant());
        }
        if (self.last_fx_flash - safe_flash).abs() > SCREEN_FX_DIRTY_EPSILON
            || (safe_flash == 0.0 && self.last_fx_flash != 0.0)
        {
            self.last_fx_flash = safe_flash;
            self.screen_fx_mat
                .set_shader_parameter("flash_strength", &safe_flash.to_variant());
        }
        if safe_flash > SCREEN_FX_ACTIVE_EPSILON
            && ((self.last_fx_flash_rgb[0] - safe_rgb[0]).abs() > SCREEN_FX_DIRTY_EPSILON
                || (self.last_fx_flash_rgb[1] - safe_rgb[1]).abs() > SCREEN_FX_DIRTY_EPSILON
                || (self.last_fx_flash_rgb[2] - safe_rgb[2]).abs() > SCREEN_FX_DIRTY_EPSILON)
        {
            self.last_fx_flash_rgb = safe_rgb;
            self.screen_fx_mat.set_shader_parameter(
                "flash_color",
                &Color::from_rgb(safe_rgb[0], safe_rgb[1], safe_rgb[2]).to_variant(),
            );
        }
        if (self.last_fx_ripple - safe_ripple).abs() > SCREEN_FX_DIRTY_EPSILON
            || (safe_ripple == 0.0 && self.last_fx_ripple != 0.0)
        {
            self.last_fx_ripple = safe_ripple;
            self.screen_fx_mat
                .set_shader_parameter("ripple_progress", &safe_ripple.to_variant());
        }
        self.screen_fx_mat
            .set_shader_parameter("fx_time", &safe_time.to_variant());
    }

    /// Updates the contextual Pack 2 gizmo hint displayed in the compact gear status pill.
    pub fn set_pack2_gizmo_hint(&mut self, hint: Pack2HudHint) {
        if self.pack2_gizmo_hint != hint {
            self.pack2_gizmo_hint = hint;
            self.force_dirty = true;
        }
    }

    /// Updates the contextual Pack 4 gizmo hint (`PACK4_HINT_*`) displayed in the compact gear
    /// status pill for interactive two-phase and sustained Pack 4 wearables.
    pub fn set_pack4_gizmo_hint(&mut self, hint: u8) {
        if self.pack4_gizmo_hint != hint {
            self.pack4_gizmo_hint = hint;
            self.force_dirty = true;
        }
    }

    /// Updates live swimming/diving state and submersion depth for the compact status pill.
    pub fn set_water_state(&mut self, in_water: bool, is_underwater: bool, water_depth_m: f32) {
        let safe_depth = if water_depth_m.is_finite() {
            water_depth_m.max(0.0)
        } else {
            0.0
        };
        let depth_tenths = if is_underwater {
            (safe_depth * 10.0).round().clamp(0.0, u16::MAX as f32) as u16
        } else {
            0
        };
        if self.in_water != in_water
            || self.is_underwater != is_underwater
            || self.water_depth_tenths != depth_tenths
        {
            self.in_water = in_water;
            self.is_underwater = is_underwater;
            self.water_depth_tenths = depth_tenths;
            self.force_dirty = true;
        }
    }

    /// Returns the `PlayerId` of a clicked friend pin on the Master Map so callers can route
    /// warping through the canonical `mp_warp_to_peer` path.
    pub fn poll_map_friend_click(&self) -> Option<u16> {
        if !self.map_visible || !self.is_map_valid() {
            return None;
        }
        for (idx, btn) in self.map_friend_buttons.iter().enumerate() {
            if btn.is_instance_valid()
                && self
                    .last_mp_friend_states
                    .get(idx)
                    .is_some_and(|st| st.visible)
                && btn.is_pressed()
                && self.map_friend_ids[idx] != 0
            {
                return Some(self.map_friend_ids[idx]);
            }
        }
        None
    }

    pub fn poll_map_click(&self) -> Option<MapNavAction> {
        if !self.map_visible || !self.is_map_valid() {
            return None;
        }
        if self.map_close_button.is_pressed() {
            return Some(MapNavAction::Close);
        }
        for (idx, btn) in self.map_secret_buttons.iter().enumerate() {
            if btn.is_instance_valid()
                && self
                    .last_map_secret_visible
                    .get(idx)
                    .copied()
                    .unwrap_or(false)
                && btn.is_pressed()
            {
                return Some(MapNavAction::TeleportPos(self.map_secret_positions[idx]));
            }
        }
        for &(id, ref btn) in &self.map_buttons {
            if btn.is_instance_valid() && btn.is_pressed() {
                return Some(MapNavAction::Teleport(id));
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        chaos: &ChaosManager,
        activities: &ActivityTracker,
        gear: &GearLoadout,
        district: District,
        active_landmark: Option<LandmarkId>,
        nearest_landmark: LandmarkId,
        nearest_dist_m: f32,
        player_pos: Vector3,
        prompt: Option<&str>,
        input: &InputManager,
        dt_secs: f32,
    ) {
        if !self.is_chrome_valid() {
            self.gameplay_hud_visible = false;
            self.map_visible = false;
            return;
        }
        let safe_dt = sanitize_hud_dt(dt_secs);
        self.sparkle_phase_secs += safe_dt;
        if self.gameplay_hud_visible {
            self.animate_active_sparkles();
            self.animate_micro_juice(input, safe_dt);
        }
        if self.map_visible && self.map_player_pin.is_instance_valid() {
            let bob_y =
                PIN_BOB_AMPLITUDE_PX * (self.sparkle_phase_secs * PIN_BOB_SPEED_RAD_PER_SEC).sin();
            self.map_player_pin.set_position(Vector2::new(
                self.map_pin_base_pos.x,
                self.map_pin_base_pos.y + bob_y,
            ));
        }

        self.hud_accum_secs += safe_dt;
        let input_rev_changed = self.last_input_display_rev != Some(input.display_revision());
        if !self.force_dirty && !input_rev_changed && self.hud_accum_secs < HUD_UPDATE_INTERVAL_SECS
        {
            return;
        }
        self.refresh_dirty(
            chaos,
            activities,
            gear,
            district,
            active_landmark,
            nearest_landmark,
            nearest_dist_m,
            player_pos,
            prompt,
            input,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn force_refresh(
        &mut self,
        chaos: &ChaosManager,
        activities: &ActivityTracker,
        gear: &GearLoadout,
        district: District,
        active_landmark: Option<LandmarkId>,
        nearest_landmark: LandmarkId,
        nearest_dist_m: f32,
        player_pos: Vector3,
        prompt: Option<&str>,
        input: &InputManager,
    ) {
        self.refresh_dirty(
            chaos,
            activities,
            gear,
            district,
            active_landmark,
            nearest_landmark,
            nearest_dist_m,
            player_pos,
            prompt,
            input,
        );
    }

    fn animate_active_sparkles(&mut self) {
        let Some(slot_idx) = self.gear_sparkle_active_slot else {
            return;
        };
        let sx = GEAR_SLOT_X0_PX + slot_idx as f32 * (GEAR_SLOT_SIZE_PX + GEAR_SLOT_GAP_PX);
        let sy = GEAR_SLOT_Y_PX;
        let offsets = [
            (-9.0_f32, -9.0_f32),
            (GEAR_SLOT_SIZE_PX - 4.0, -8.0),
            (GEAR_SLOT_SIZE_PX - 5.0, GEAR_SLOT_SIZE_PX - 9.0),
            (GEAR_SLOT_SIZE_PX - 12.0, -12.0),
        ];
        for (i, sp) in self.gear_sparkles.iter_mut().enumerate() {
            if !sp.is_instance_valid() {
                continue;
            }
            let phase = self.sparkle_phase_secs * 3.1 + i as f32 * 1.57;
            let twinkle = 0.72 + 0.28 * (0.5 + 0.5 * phase.sin());
            let bob = phase.cos() * 2.0;
            sp.set_position(Vector2::new(sx + offsets[i].0, sy + offsets[i].1 + bob));
            sp.set_modulate(Color::from_rgba(1.0, 0.99, 0.90, twinkle));
        }
    }

    fn animate_micro_juice(&mut self, input: &InputManager, dt_secs: f32) {
        if self.displayed_score != self.target_score {
            let next_score = step_rolling_score(self.displayed_score, self.target_score, dt_secs);
            if next_score != self.displayed_score {
                self.displayed_score = next_score;
                self.score_buf.clear();
                write_fmt(&mut self.score_buf, format_args!("{next_score}"));
                self.score_label.set_text(&self.score_buf);
            }
        }

        if self.chaos_pop_secs < CHAOS_POP_DURATION_SECS {
            self.chaos_pop_secs = (self.chaos_pop_secs + dt_secs).min(CHAOS_POP_DURATION_SECS);
            let s = elastic_pop_scale(self.chaos_pop_secs, CHAOS_POP_DURATION_SECS, 0.22);
            self.chaos_pill.set_scale(Vector2::splat(s));
        }

        if self.combo_pop_secs < COMBO_POP_DURATION_SECS {
            self.combo_pop_secs = (self.combo_pop_secs + dt_secs).min(COMBO_POP_DURATION_SECS);
            let s = elastic_pop_scale(self.combo_pop_secs, COMBO_POP_DURATION_SECS, 0.28);
            self.combo_pill.set_scale(Vector2::splat(s));
        }

        let combo_hot = self.last_combo_mult.unwrap_or(1) >= 2;
        if combo_hot {
            self.combo_flame_hot = true;
            let p = self.sparkle_phase_secs;
            self.combo_flame_icon.set_rotation(0.08 * (p * 6.5).sin());
            self.combo_flame_icon
                .set_scale(Vector2::splat(1.0 + 0.07 * (p * 5.2).sin()));
        } else if self.combo_flame_hot {
            self.combo_flame_hot = false;
            self.combo_flame_icon.set_rotation(0.0);
            self.combo_flame_icon.set_scale(Vector2::ONE);
        }

        for node in &mut self.popup_pills {
            if node.pop_in_secs < POPUP_POP_DURATION_SECS {
                node.pop_in_secs = (node.pop_in_secs + dt_secs).min(POPUP_POP_DURATION_SECS);
                let s = pop_in_scale(node.pop_in_secs, POPUP_POP_DURATION_SECS);
                node.panel.set_scale(Vector2::splat(s));
            }
        }

        let press_step = (dt_secs * ABILITY_PRESS_LERP_RATE).clamp(0.0, 1.0);
        for btn in &mut self.ability_buttons {
            let target = if input.is_action_held(btn.action) {
                1.0
            } else {
                0.0
            };
            let mut next_t = btn.press_t + (target - btn.press_t) * press_step;
            if (next_t - target).abs() < 0.005 {
                next_t = target;
            }
            if next_t != btn.press_t {
                btn.press_t = next_t;
                let s = 1.0 - ABILITY_PRESS_SQUISH * next_t;
                let bright = 1.0 + ABILITY_PRESS_BRIGHTEN * next_t;
                btn.dome.set_scale(Vector2::splat(s));
                btn.icon_rect.set_scale(Vector2::splat(s));
                btn.dome
                    .set_modulate(Color::from_rgb(bright, bright, bright));
            }
        }

        if self.active_slot_pop_secs < SLOT_POP_DURATION_SECS {
            self.active_slot_pop_secs =
                (self.active_slot_pop_secs + dt_secs).min(SLOT_POP_DURATION_SECS);
            if let Some(slot_idx) = self.gear_sparkle_active_slot {
                let s = elastic_pop_scale(self.active_slot_pop_secs, SLOT_POP_DURATION_SECS, 0.16);
                self.gear_slots[slot_idx].frame.set_scale(Vector2::splat(s));
            }
        }

        if self.toast_pop_secs < TOAST_POP_DURATION_SECS {
            self.toast_pop_secs = (self.toast_pop_secs + dt_secs).min(TOAST_POP_DURATION_SECS);
            let s = pop_in_scale(self.toast_pop_secs, TOAST_POP_DURATION_SECS);
            self.toast_panel.set_scale(Vector2::splat(s));
        }

        if self.prompt_pop_secs < PROMPT_POP_DURATION_SECS {
            self.prompt_pop_secs = (self.prompt_pop_secs + dt_secs).min(PROMPT_POP_DURATION_SECS);
            let s = pop_in_scale(self.prompt_pop_secs, PROMPT_POP_DURATION_SECS);
            self.prompt_panel.set_scale(Vector2::splat(s));
        }

        if self.mini_player_pin.is_instance_valid() {
            let bob_y =
                PIN_BOB_AMPLITUDE_PX * (self.sparkle_phase_secs * PIN_BOB_SPEED_RAD_PER_SEC).sin();
            self.mini_player_pin.set_position(Vector2::new(
                self.mini_pin_base_pos.x,
                self.mini_pin_base_pos.y + bob_y,
            ));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn refresh_dirty(
        &mut self,
        chaos: &ChaosManager,
        activities: &ActivityTracker,
        gear: &GearLoadout,
        _district: District,
        _active_landmark: Option<LandmarkId>,
        nearest_landmark: LandmarkId,
        _nearest_dist_m: f32,
        player_pos: Vector3,
        prompt: Option<&str>,
        input: &InputManager,
    ) {
        if !self.is_chrome_valid() {
            self.gameplay_hud_visible = false;
            self.map_visible = false;
            return;
        }
        self.hud_accum_secs = 0.0;
        self.force_dirty = false;
        self.last_nearest_landmark = nearest_landmark;

        let input_rev = input.display_revision();
        let active_device = input.active_device();
        let controller_family = input.resolved_family();
        let input_profile = &input.profile;

        if self.last_input_display_rev != Some(input_rev) {
            self.last_input_display_rev = Some(input_rev);
            self.refresh_ability_keycaps(input_profile, active_device, controller_family);

            format_controls_hint_strip(
                &mut self.controls_hint_buf,
                input_profile,
                active_device,
                controller_family,
            );
            if self.controls_hint_label.is_instance_valid() {
                self.controls_hint_label.set_text(&self.controls_hint_buf);
                self.relayout_controls_hint();
            }
            if self.last_controls_device != Some(active_device)
                && self.controls_hint_icon.is_instance_valid()
            {
                self.last_controls_device = Some(active_device);
                if let Some(tex) = &self.device_icons[device_icon_slot(active_device)] {
                    self.controls_hint_icon.set_texture(tex);
                }
            }

            format_cancel_hint(
                &mut self.cancel_hint_buf,
                input_profile,
                active_device,
                controller_family,
            );
            self.cancel_hint_label.set_text(&self.cancel_hint_buf);
            let show_cancel_icon = !self.cancel_hint_buf.is_empty();
            if self.last_cancel_hint_visible != show_cancel_icon
                && self.cancel_hint_icon.is_instance_valid()
            {
                self.last_cancel_hint_visible = show_cancel_icon;
                self.cancel_hint_icon.set_visible(show_cancel_icon);
            }

            if self.is_map_valid() {
                format_map_hint(
                    &mut self.map_hint_buf,
                    input_profile,
                    active_device,
                    controller_family,
                );
                self.map_hint_label.set_text(&self.map_hint_buf);
                self.relayout_map_hint();
                self.keycap_buf.clear();
                match active_device {
                    InputDeviceKind::Gamepad => {
                        write_fmt(
                            &mut self.keycap_buf,
                            format_args!("Close [{}]", controller_family.ui_cancel_label()),
                        );
                    }
                    InputDeviceKind::KeyboardMouse => {
                        self.keycap_buf.push_str("Close ");
                        input_profile.write_action_badge(
                            GameAction::ToggleMap,
                            active_device,
                            controller_family,
                            &mut self.keycap_buf,
                        );
                        self.keycap_buf.push('/');
                        input_profile.write_action_badge(
                            GameAction::PauseBack,
                            active_device,
                            controller_family,
                            &mut self.keycap_buf,
                        );
                    }
                    InputDeviceKind::Touch => {
                        self.keycap_buf.push_str("Close");
                    }
                }
                self.map_close_button.set_text(&self.keycap_buf);
            }
        }

        // Top-left golden chaos score numeral (rolls smoothly at 60 Hz in `animate_micro_juice`)
        if self.last_score != Some(chaos.total_score) {
            let is_initial = self.last_score.is_none();
            let increased = chaos.total_score > self.target_score;
            self.last_score = Some(chaos.total_score);
            self.target_score = chaos.total_score;
            if is_initial || chaos.total_score < self.displayed_score {
                self.displayed_score = chaos.total_score;
                self.score_buf.clear();
                write_fmt(&mut self.score_buf, format_args!("{}", chaos.total_score));
                self.score_label.set_text(&self.score_buf);
            } else if increased {
                self.chaos_pop_secs = 0.0;
            }
        }

        // Top-left tangerine combo multiplier
        let mult_int = if chaos.combo_points > 0 && chaos.combo_mult.is_finite() {
            chaos.combo_mult.round().clamp(1.0, 99.0) as u32
        } else {
            1
        };
        if self.last_combo_mult != Some(mult_int) {
            let trigger_pop = self.last_combo_mult.is_some() && mult_int >= 2;
            self.last_combo_mult = Some(mult_int);
            self.combo_buf.clear();
            write_fmt(&mut self.combo_buf, format_args!("x{mult_int}"));
            self.combo_label.set_text(&self.combo_buf);
            if trigger_pop {
                self.combo_pop_secs = 0.0;
            }
        }

        // Top-left compact cream popup pills (icon + "+pts")
        let feed_len = chaos.stunt_feed.len();
        for (slot_idx, node) in self.popup_pills.iter_mut().enumerate() {
            if slot_idx < feed_len {
                let entry = &chaos.stunt_feed[feed_len - 1 - slot_idx];
                let icon = classify_stunt_popup_icon(&entry.label);
                let mut changed = node.last_seq != Some(entry.seq);
                node.last_seq = Some(entry.seq);
                if node.last_icon != Some(icon) {
                    node.last_icon = Some(icon);
                    changed = true;
                    if let Some(tex) = &self.popup_textures[popup_icon_slot(icon)] {
                        node.icon.set_texture(tex);
                    }
                }
                if node.last_points != Some(entry.points) {
                    node.last_points = Some(entry.points);
                    changed = true;
                    self.popup_buf.clear();
                    write_fmt(&mut self.popup_buf, format_args!("+{}", entry.points));
                    node.label.set_text(&self.popup_buf);
                }
                if !node.panel.is_visible() {
                    node.panel.set_visible(true);
                    changed = true;
                }
                if changed {
                    node.pop_in_secs = 0.0;
                    node.panel.set_scale(Vector2::splat(pop_in_scale(0.0, POPUP_POP_DURATION_SECS)));
                }
            } else if node.panel.is_visible() {
                node.panel.set_visible(false);
                node.last_seq = None;
                node.last_points = None;
                node.last_icon = None;
                node.pop_in_secs = POPUP_POP_DURATION_SECS;
                node.panel.set_scale(Vector2::ONE);
            }
        }

        // Top-right 3 tight collectible counters: trophies, rings, dens
        let trophies_found = activities.trophies_found_count();
        let rings_cleared = activities.rings_cleared_count();
        let dens_filled = chaos.dens_filled_count();
        let col_key = (trophies_found, rings_cleared, dens_filled);
        if self.last_collectibles != Some(col_key) {
            self.last_collectibles = Some(col_key);
            self.collect_buf.clear();
            write_fmt(
                &mut self.collect_buf,
                format_args!("{trophies_found}/{GOLDEN_TROPHY_COUNT}"),
            );
            self.trophies_label.set_text(&self.collect_buf);

            self.collect_buf.clear();
            write_fmt(
                &mut self.collect_buf,
                format_args!("{rings_cleared}/{STUNT_RING_COUNT}"),
            );
            self.rings_label.set_text(&self.collect_buf);

            self.collect_buf.clear();
            write_fmt(
                &mut self.collect_buf,
                format_args!("{dens_filled}/{}", LandmarkId::COUNT),
            );
            self.dens_label.set_text(&self.collect_buf);
        }

        self.refresh_active_event_banner(activities);

        if let Some(t) = &chaos.toast {
            if !self.last_toast_visible {
                self.last_toast_visible = true;
                self.toast_pop_secs = 0.0;
                self.toast_panel
                    .set_scale(Vector2::splat(pop_in_scale(0.0, TOAST_POP_DURATION_SECS)));
                self.toast_panel.set_visible(true);
            }
            let mut toast_text_changed = false;
            if self.toast_title_buf != t.title {
                self.toast_title_buf.clear();
                self.toast_title_buf.push_str(&t.title);
                self.toast_title.set_text(&self.toast_title_buf);
                toast_text_changed = true;
                let icon = classify_toast_icon(&self.toast_title_buf);
                if self.last_toast_icon != Some(icon) && self.toast_icon.is_instance_valid() {
                    self.last_toast_icon = Some(icon);
                    if let Some(tex) = &self.toast_textures[toast_icon_slot(icon)] {
                        self.toast_icon.set_texture(tex);
                    }
                }
            }
            if self.toast_sub_buf != t.subtitle {
                self.toast_sub_buf.clear();
                self.toast_sub_buf.push_str(&t.subtitle);
                self.toast_sub.set_text(&self.toast_sub_buf);
                toast_text_changed = true;
            }
            if toast_text_changed {
                self.relayout_toast_content();
            }
        } else if self.last_toast_visible {
            self.last_toast_visible = false;
            self.toast_panel.set_visible(false);
        }

        // Fullscreen time-dilation border + immediate shader `time_mode` sync (never fights `set_screen_fx`).
        if self.last_applied_time_tint_mode != self.time_tint_mode
            && self.time_tint_rect.is_instance_valid()
            && self.screen_fx_mat.is_instance_valid()
            && self.time_border_panel.is_instance_valid()
        {
            self.last_applied_time_tint_mode = self.time_tint_mode;
            let time_mode_i32 = time_tint_mode_to_shader_mode(self.time_tint_mode);
            if self.last_fx_time_mode != time_mode_i32 {
                self.last_fx_time_mode = time_mode_i32;
                self.screen_fx_mat
                    .set_shader_parameter("time_mode", &time_mode_i32.to_variant());
            }
            match self.time_tint_mode {
                TIME_TINT_SLOW => {
                    if !self.last_screen_fx_visible {
                        self.time_tint_rect.set_visible(true);
                        self.last_screen_fx_visible = true;
                    }
                    self.time_border_panel
                        .add_theme_stylebox_override("panel", &self.time_slow_border_style);
                    self.time_border_panel.set_visible(true);
                }
                TIME_TINT_FROZEN => {
                    if !self.last_screen_fx_visible {
                        self.time_tint_rect.set_visible(true);
                        self.last_screen_fx_visible = true;
                    }
                    self.time_border_panel
                        .add_theme_stylebox_override("panel", &self.time_frozen_border_style);
                    self.time_border_panel.set_visible(true);
                }
                _ => {
                    self.time_border_panel.set_visible(false);
                    let still_active = is_screen_fx_active(
                        0,
                        self.last_fx_speed_lines,
                        self.last_fx_flash,
                        self.last_fx_ripple,
                        self.story_celebration_active,
                    );
                    if !still_active && self.last_screen_fx_visible {
                        self.time_tint_rect.set_visible(false);
                        self.last_screen_fx_visible = false;
                    }
                }
            }
        }

        // Bottom-right 7-slot gadget dock + glowing active slot + sparkles + conditional status pill
        let gear_mask = gear.equipped_mask();
        let active_idx = gear.active_ability_gear().map_or(u8::MAX, |k| k as u8);
        let cd_tenths = self.active_ability_cooldown_tenths;
        let gear_key = GearDockDirtyKey {
            equipped_mask: gear_mask,
            active_idx,
            cooldown_tenths: cd_tenths,
            time_tint_mode: self.time_tint_mode,
            world_time_scale_pct: self.world_time_scale_pct,
            time_queued_hits: self.time_queued_hits,
            active_splatien_count: self.active_splatien_count,
            pack2_gizmo_hint: self.pack2_gizmo_hint,
            pack4_gizmo_hint: self.pack4_gizmo_hint,
            input_rev,
            in_water: self.in_water,
            is_underwater: self.is_underwater,
            water_depth_tenths: self.water_depth_tenths,
        };
        if self.last_gear_key != Some(gear_key) {
            self.last_gear_key = Some(gear_key);
            self.refresh_gear_dock(gear, input_profile, active_device, controller_family);
        }

        if let Some(p) = prompt {
            if !self.last_prompt_visible {
                self.last_prompt_visible = true;
                self.prompt_pop_secs = 0.0;
                self.prompt_panel
                    .set_scale(Vector2::splat(pop_in_scale(0.0, PROMPT_POP_DURATION_SECS)));
                self.prompt_panel.set_visible(true);
            }
            if self.prompt_buf != p {
                self.prompt_buf.clear();
                self.prompt_buf.push_str(p);
                self.prompt_label.set_text(&self.prompt_buf);
            }
        } else if self.last_prompt_visible {
            self.last_prompt_visible = false;
            self.prompt_panel.set_visible(false);
        }

        // Update red paw-print minimap & master map player marker when moved past 0.25 px
        if let Some((u, v)) = finite_world_xz_to_uv(player_pos.x, player_pos.z) {
            let uv_q = (
                (u * MAP_VIEW_W_PX * PIN_QUANT_SCALE).round() as i32,
                (v * MAP_VIEW_H_PX * PIN_QUANT_SCALE).round() as i32,
            );
            if self.last_pin_uv_q != Some(uv_q) {
                self.last_pin_uv_q = Some(uv_q);
                let bob_y = PIN_BOB_AMPLITUDE_PX
                    * (self.sparkle_phase_secs * PIN_BOB_SPEED_RAD_PER_SEC).sin();
                self.mini_pin_base_pos = Vector2::new(
                    MINI_MAP_INSET_PX + u * MINI_MAP_W_PX - MINI_PIN_W_PX * 0.5,
                    MINI_MAP_INSET_PX + v * MINI_MAP_H_PX - MINI_PIN_H_PX * 0.88,
                );
                self.map_pin_base_pos = Vector2::new(
                    MAP_ORIGIN_X_PX + u * MAP_VIEW_W_PX - MAP_PIN_W_PX * 0.5,
                    MAP_ORIGIN_Y_PX + v * MAP_VIEW_H_PX - MAP_PIN_MARKER_H_PX * 0.88,
                );
                if self.mini_player_pin.is_instance_valid() {
                    self.mini_player_pin.set_position(Vector2::new(
                        self.mini_pin_base_pos.x,
                        self.mini_pin_base_pos.y + bob_y,
                    ));
                }
                if self.map_player_pin.is_instance_valid() {
                    self.map_player_pin.set_position(Vector2::new(
                        self.map_pin_base_pos.x,
                        self.map_pin_base_pos.y + bob_y,
                    ));
                }
            }
        }

        if self.map_visible && self.is_map_valid() {
            self.apply_map_pin_selection_style();
            self.refresh_map_activity_markers(activities);
            for (id, btn) in &mut self.map_buttons {
                if !btn.is_instance_valid() {
                    continue;
                }
                let idx = *id as usize;
                let state = if chaos.hoard_counts[idx] > 0 {
                    PIN_STATE_HOARDED
                } else if chaos.discovered[idx] {
                    PIN_STATE_DISCOVERED
                } else {
                    PIN_STATE_UNDISCOVERED
                };
                if self.last_map_pin_states[idx] != state {
                    self.last_map_pin_states[idx] = state;
                    let s = id.spec();
                    self.pin_buf.clear();
                    if state == PIN_STATE_HOARDED {
                        self.pin_buf.push_str("★ ");
                    }
                    self.pin_buf.push_str(s.short_name);
                    btn.set_text(&self.pin_buf);
                    if *id != self.selected_landmark {
                        let style = match state {
                            PIN_STATE_HOARDED => &self.map_pin_hoarded_style,
                            PIN_STATE_DISCOVERED => &self.map_pin_discovered_style,
                            _ => &self.map_pin_normal_style,
                        };
                        btn.add_theme_stylebox_override("normal", style);
                    }
                    if state == PIN_STATE_DISCOVERED {
                        attach_button_icon(
                            btn,
                            StickerIcon::CheckBadge,
                            MAP_PIN_CHECK_ICON_PX,
                            MAP_PIN_CHECK_LEFT_PAD_PX,
                        );
                    } else {
                        clear_button_icon(btn);
                        btn.add_theme_stylebox_override("hover", &self.map_pin_hover_style);
                        btn.add_theme_stylebox_override("focus", &self.map_pin_focus_style);
                        btn.add_theme_stylebox_override("pressed", &self.map_pin_pressed_style);
                    }
                }
            }
        }
    }

    fn relayout_controls_hint(&mut self) {
        if !self.controls_hint_panel.is_instance_valid()
            || !self.controls_hint_label.is_instance_valid()
        {
            return;
        }
        let text_w = measure_label_text_width_px(
            &self.controls_hint_label,
            &self.controls_hint_buf,
            FONT_TINY_PX,
        );
        let (panel_x, panel_w, label_x, label_w) = compute_controls_hint_layout(text_w);
        let hint_h = CONTROLS_HINT_RECT_PX[3] - CONTROLS_HINT_RECT_PX[1];
        self.controls_hint_panel
            .set_position(Vector2::new(panel_x, CONTROLS_HINT_RECT_PX[1]));
        self.controls_hint_panel
            .set_size(Vector2::new(panel_w, hint_h));
        self.controls_hint_label
            .set_position(Vector2::new(label_x, 0.0));
        self.controls_hint_label
            .set_size(Vector2::new(label_w, hint_h));
    }

    fn relayout_toast_content(&mut self) {
        if !self.toast_icon.is_instance_valid()
            || !self.toast_title.is_instance_valid()
            || !self.toast_sub.is_instance_valid()
        {
            return;
        }
        let title_w = measure_label_text_width_px(
            &self.toast_title,
            &self.toast_title_buf,
            FONT_SUBHEAD_PX,
        );
        let sub_w =
            measure_label_text_width_px(&self.toast_sub, &self.toast_sub_buf, FONT_SMALL_PX);
        let (icon_x, label_x, label_w) = compute_toast_content_layout(title_w, sub_w);
        self.toast_icon
            .set_position(Vector2::new(icon_x, (TOAST_H_PX - TOAST_ICON_PX) * 0.5));
        self.toast_title.set_position(Vector2::new(label_x, 4.0));
        self.toast_title.set_size(Vector2::new(label_w, 20.0));
        self.toast_sub.set_position(Vector2::new(label_x, 23.0));
        self.toast_sub.set_size(Vector2::new(label_w, 18.0));
    }

    fn relayout_map_hint(&mut self) {
        if !self.map_hint_label.is_instance_valid() || !self.map_hint_icon.is_instance_valid() {
            return;
        }
        let text_w = measure_label_text_width_px(
            &self.map_hint_label,
            &self.map_hint_buf,
            FONT_SMALL_PX,
        );
        let (icon_x, label_x, label_w) = compute_map_hint_layout(text_w);
        self.map_hint_icon
            .set_position(Vector2::new(icon_x, 14.0));
        self.map_hint_label
            .set_position(Vector2::new(label_x, 13.0));
        self.map_hint_label.set_size(Vector2::new(label_w, 20.0));
    }

    fn refresh_ability_keycaps(
        &mut self,
        profile: &InputProfile,
        device: InputDeviceKind,
        family: ControllerFamily,
    ) {
        for (i, btn) in self.ability_buttons.iter_mut().enumerate() {
            format_keycap_badge(&mut self.keycap_buf, profile, btn.action, device, family);
            let w = keycap_width_px(&self.keycap_buf);
            btn.keycap_label.set_text(&self.keycap_buf);
            btn.keycap_label.set_size(Vector2::new(w, 16.0));
            btn.keycap_panel.set_size(Vector2::new(w, 17.0));
            btn.keycap_panel.set_position(Vector2::new(
                keycap_x_px(ABILITY_BTN_COORDS_PX[i].0, w),
                ABILITY_BTN_COORDS_PX[i].1 + ABILITY_BTN_DIAM_PX - 13.0,
            ));
        }
    }

    fn refresh_gear_dock(
        &mut self,
        gear: &GearLoadout,
        profile: &InputProfile,
        device: InputDeviceKind,
        family: ControllerFamily,
    ) {
        // Highlight the active ability slot (or Roller Skates if starter kit is equipped & no active slot in 0..7).
        let active_dock_idx = gear
            .active_ability_gear()
            .and_then(|k| {
                if (k as usize) < GEAR_SLOT_COUNT {
                    Some(k as usize)
                } else {
                    None
                }
            })
            .or_else(|| {
                if gear.is_equipped(GearKind::YellowRollerSkates) {
                    Some(GearKind::YellowRollerSkates as usize)
                } else {
                    None
                }
            });

        let active_gear = gear.active_ability_gear();
        self.active_ability_max_cooldown_secs =
            active_gear.map_or(0.0, |k| k.spec().cooldown_secs);
        let active_cd_dock_idx = active_gear.and_then(|k| {
            let idx = k as usize;
            (idx < GEAR_SLOT_COUNT).then_some(idx)
        });
        let cd_inner_h = GEAR_SLOT_SIZE_PX - 6.0;
        let cd_ratio = if self.active_ability_max_cooldown_secs > 0.0
            && self.active_ability_cooldown_tenths > 0
        {
            ((self.active_ability_cooldown_tenths as f32 * 0.1)
                / self.active_ability_max_cooldown_secs)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };

        for (i, slot) in self.gear_slots.iter_mut().enumerate() {
            let show_cd = active_cd_dock_idx == Some(i) && cd_ratio > 0.0;
            if show_cd {
                let h = cd_inner_h * cd_ratio;
                slot.cooldown_overlay
                    .set_position(Vector2::new(3.0, GEAR_SLOT_SIZE_PX - 3.0 - h));
                slot.cooldown_overlay
                    .set_size(Vector2::new(GEAR_SLOT_SIZE_PX - 6.0, h));
                slot.cooldown_overlay.set_visible(true);
            } else if slot.cooldown_overlay.is_visible() {
                slot.cooldown_overlay.set_visible(false);
            }

            let kind = GearKind::ALL[i];
            let new_state = if active_dock_idx == Some(i) {
                2
            } else if gear.is_equipped(kind) {
                1
            } else {
                0
            };
            if slot.last_state != new_state {
                slot.last_state = new_state;
                match new_state {
                    2 => {
                        slot.frame
                            .add_theme_stylebox_override("panel", &self.gear_slot_active_style);
                        slot.equipped_pip.set_visible(false);
                        slot.badge_panel
                            .add_theme_stylebox_override("panel", &self.gear_badge_active_style);
                        slot.badge_label
                            .add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
                        slot.badge_label
                            .add_theme_constant_override("outline_size", 0);
                    }
                    1 => {
                        slot.frame
                            .add_theme_stylebox_override("panel", &self.gear_slot_equipped_style);
                        slot.equipped_pip.set_visible(true);
                        slot.badge_panel
                            .add_theme_stylebox_override("panel", &self.gear_badge_idle_style);
                        slot.badge_label
                            .add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
                        slot.badge_label
                            .add_theme_constant_override("outline_size", 0);
                    }
                    _ => {
                        slot.frame
                            .add_theme_stylebox_override("panel", &self.gear_slot_idle_style);
                        slot.equipped_pip.set_visible(false);
                        slot.badge_panel
                            .add_theme_stylebox_override("panel", &self.gear_badge_idle_style);
                        slot.badge_label
                            .add_theme_color_override("font_color", rgb(ESPRESSO_INK_RGB));
                        slot.badge_label
                            .add_theme_constant_override("outline_size", 0);
                    }
                }
            }
        }

        if self.gear_sparkle_active_slot != active_dock_idx {
            if let Some(prev_idx) = self.gear_sparkle_active_slot {
                self.gear_slots[prev_idx].frame.set_scale(Vector2::ONE);
            }
            let switched = self.gear_sparkle_active_slot.is_some() && active_dock_idx.is_some();
            self.gear_sparkle_active_slot = active_dock_idx;
            if switched {
                self.active_slot_pop_secs = 0.0;
            }
            let show = active_dock_idx.is_some();
            for sp in &mut self.gear_sparkles {
                sp.set_visible(show);
            }
            if show {
                self.animate_active_sparkles();
            }
        }

        // Conditional compact gear status pill
        let show_status = format_gear_status_pill(
            &mut self.gear_status_buf,
            gear,
            self.active_ability_cooldown_tenths,
            self.time_tint_mode,
            self.world_time_scale_pct,
            self.time_queued_hits,
            self.active_splatien_count,
            self.pack2_gizmo_hint,
            self.pack4_gizmo_hint,
            self.in_water,
            self.is_underwater,
            self.water_depth_tenths,
            profile,
            device,
            family,
        );
        if show_status {
            let mode = self.time_tint_mode;
            if self.last_gear_status_mode != mode {
                self.last_gear_status_mode = mode;
                let (style, text_col) = match mode {
                    TIME_TINT_FROZEN => (&self.gear_status_frozen_style, Color::WHITE),
                    TIME_TINT_SLOW => (&self.gear_status_slow_style, Color::WHITE),
                    _ => (&self.gear_status_cream_style, rgb(ESPRESSO_INK_RGB)),
                };
                self.gear_status_panel
                    .add_theme_stylebox_override("panel", style);
                self.gear_status_label
                    .add_theme_color_override("font_color", text_col);
            }
            let icon_kind = gear_status_icon_kind(
                self.time_tint_mode,
                self.active_splatien_count,
                self.active_ability_cooldown_tenths > 0,
            );
            if self.last_gear_status_icon_kind != icon_kind
                && self.gear_status_icon.is_instance_valid()
            {
                self.last_gear_status_icon_kind = icon_kind;
                if let Some(tex) = &self.gear_status_textures[icon_kind as usize] {
                    self.gear_status_icon.set_texture(tex);
                }
            }
            self.gear_status_label.set_text(&self.gear_status_buf);
            self.gear_status_panel.set_visible(true);
        } else if self.gear_status_panel.is_visible() {
            self.gear_status_panel.set_visible(false);
        }
    }

    fn refresh_active_event_banner(&mut self, activities: &ActivityTracker) {
        if let Some(ch) = activities.active_challenge() {
            let safe_rem = if ch.remaining_secs.is_finite() {
                ch.remaining_secs.max(0.0)
            } else {
                0.0
            };
            let remaining_tenths = (safe_rem * 10.0).ceil() as u32;
            let key = ActiveEventBannerKey::Challenge {
                id: ch.id,
                progress: ch.progress,
                target: ch.target,
                remaining_tenths,
            };
            if self.last_event_mode != EVENT_MODE_CHALLENGE {
                self.last_event_mode = EVENT_MODE_CHALLENGE;
                self.event_panel
                    .add_theme_stylebox_override("panel", &self.event_challenge_style);
                if self.event_icon.is_instance_valid()
                    && let Some(tex) = &self.event_challenge_tex
                {
                    self.event_icon.set_texture(tex);
                }
                self.event_panel.set_visible(true);
                self.toast_panel
                    .set_position(Vector2::new(TOAST_X_PX, TOAST_BELOW_EVENT_Y_PX));
            }
            let urgent = ch.remaining_secs < EVENT_URGENT_THRESHOLD_SECS;
            if self.last_event_urgent != urgent {
                self.last_event_urgent = urgent;
                self.event_timer.add_theme_color_override(
                    "font_color",
                    if urgent {
                        rgb(DANGER_RGB)
                    } else {
                        Color::WHITE
                    },
                );
            }
            if self.last_event_key != key {
                self.last_event_key = key;
                self.event_title_buf.clear();
                write_fmt(&mut self.event_title_buf, format_args!("{}", ch.title));
                self.event_title.set_text(&self.event_title_buf);

                self.event_timer_buf.clear();
                write_fmt(
                    &mut self.event_timer_buf,
                    format_args!("{}.{}s", remaining_tenths / 10, remaining_tenths % 10),
                );
                self.event_timer.set_text(&self.event_timer_buf);

                if self.event_bar_fill.is_instance_valid() {
                    let ratio = compute_event_remaining_ratio(safe_rem, ch.duration_secs);
                    let bar_col = if urgent {
                        rgb(DANGER_RGB)
                    } else {
                        rgb(EMERALD_RGB)
                    };
                    set_value_bar_fill(
                        &mut self.event_bar_fill,
                        EVENT_BAR_TRACK_W_PX,
                        ratio,
                        bar_col,
                    );
                }

                self.event_sub_buf.clear();
                write_challenge_progress(&mut self.event_sub_buf, ch.goal, ch.progress, ch.target);
                write_fmt(
                    &mut self.event_sub_buf,
                    format_args!("  •  {}", ch.subtitle),
                );
                self.event_sub.set_text(&self.event_sub_buf);
            }
        } else if let Some(race) = activities.active_race() {
            let safe_rem = if race.remaining_secs.is_finite() {
                race.remaining_secs.max(0.0)
            } else {
                0.0
            };
            let safe_elapsed = if race.elapsed_secs.is_finite() {
                race.elapsed_secs.max(0.0)
            } else {
                0.0
            };
            let remaining_tenths = (safe_rem * 10.0).ceil() as u32;
            let elapsed_tenths = (safe_elapsed * 10.0).floor() as u32;
            let key = ActiveEventBannerKey::Race {
                id: race.id,
                next_gate_index: race.next_gate_index,
                total_gates: race.total_gates,
                remaining_tenths,
                elapsed_tenths,
            };
            if self.last_event_mode != EVENT_MODE_RACE {
                self.last_event_mode = EVENT_MODE_RACE;
                self.event_panel
                    .add_theme_stylebox_override("panel", &self.event_race_style);
                if self.event_icon.is_instance_valid()
                    && let Some(tex) = &self.event_race_tex
                {
                    self.event_icon.set_texture(tex);
                }
                self.event_panel.set_visible(true);
                self.toast_panel
                    .set_position(Vector2::new(TOAST_X_PX, TOAST_BELOW_EVENT_Y_PX));
            }
            let urgent = race.remaining_secs < EVENT_URGENT_THRESHOLD_SECS;
            if self.last_event_urgent != urgent {
                self.last_event_urgent = urgent;
                self.event_timer.add_theme_color_override(
                    "font_color",
                    if urgent {
                        rgb(DANGER_RGB)
                    } else {
                        Color::WHITE
                    },
                );
            }
            if self.last_event_key != key {
                self.last_event_key = key;
                self.event_title_buf.clear();
                write_fmt(&mut self.event_title_buf, format_args!("{}", race.title));
                self.event_title.set_text(&self.event_title_buf);

                self.event_timer_buf.clear();
                write_fmt(
                    &mut self.event_timer_buf,
                    format_args!("{}.{}s", remaining_tenths / 10, remaining_tenths % 10),
                );
                self.event_timer.set_text(&self.event_timer_buf);

                if self.event_bar_fill.is_instance_valid() {
                    let ratio = compute_event_remaining_ratio(safe_rem, race.time_limit_secs);
                    let bar_col = if urgent {
                        rgb(DANGER_RGB)
                    } else {
                        rgb(GOLD_BRIGHT_RGB)
                    };
                    set_value_bar_fill(
                        &mut self.event_bar_fill,
                        EVENT_BAR_TRACK_W_PX,
                        ratio,
                        bar_col,
                    );
                }

                self.event_sub_buf.clear();
                write_fmt(
                    &mut self.event_sub_buf,
                    format_args!(
                        "Gate {}/{}  •  {}.{}s  (Gold <= {:.0}s)",
                        race.next_gate_index + 1,
                        race.total_gates,
                        elapsed_tenths / 10,
                        elapsed_tenths % 10,
                        race.gold_par_secs,
                    ),
                );
                self.event_sub.set_text(&self.event_sub_buf);
            }
        } else if self.last_event_mode != EVENT_MODE_HIDDEN {
            self.last_event_mode = EVENT_MODE_HIDDEN;
            self.last_event_key = ActiveEventBannerKey::Hidden;
            self.last_event_urgent = false;
            self.event_panel.set_visible(false);
            self.toast_panel
                .set_position(Vector2::new(TOAST_X_PX, TOAST_IDLE_Y_PX));
        }
    }

    fn refresh_map_activity_markers(&mut self, activities: &ActivityTracker) {
        if !self.map_activity_markers_positioned {
            let layout = activities.layout();
            for (idx, marker) in self.map_challenge_markers.iter_mut().enumerate() {
                if let Some(ch) = layout.challenges.get(idx) {
                    let (mx, my) = world_xz_to_map_px(ch.pos[0], ch.pos[2]);
                    marker.set_position(Vector2::new(
                        mx - MAP_CHALLENGE_MARKER_PX * 0.5,
                        my - MAP_CHALLENGE_MARKER_PX * 0.5,
                    ));
                    marker.set_visible(true);
                }
            }
            for (idx, marker) in self.map_race_markers.iter_mut().enumerate() {
                if let Some(race) = layout.races.get(idx) {
                    let (mx, my) = world_xz_to_map_px(race.start_pos[0], race.start_pos[2]);
                    marker.set_position(Vector2::new(
                        mx - MAP_RACE_MARKER_PX * 0.5,
                        my - MAP_RACE_MARKER_PX * 0.5,
                    ));
                    marker.set_visible(true);
                }
            }
            for (idx, btn) in self.map_secret_buttons.iter_mut().enumerate() {
                if let Some(site) = layout.secrets.get(idx) {
                    let (mx, my) = world_xz_to_map_px(site.entrance_pos[0], site.entrance_pos[2]);
                    btn.set_position(Vector2::new(
                        mx - MAP_SECRET_MARKER_PX * 0.5,
                        my - MAP_SECRET_MARKER_PX * 0.5,
                    ));
                    btn.set_tooltip_text(site.name);
                    let style = match site.kind {
                        SecretSiteKind::CaveSystem => &self.map_secret_cave_style,
                        SecretSiteKind::SecretArea => &self.map_secret_area_style,
                    };
                    btn.add_theme_stylebox_override("normal", style);
                    self.map_secret_positions[idx] = site.fast_travel_pos;
                }
            }
            self.map_activity_markers_positioned = true;
        }

        for (idx, btn) in self.map_secret_buttons.iter_mut().enumerate() {
            let discovered = activities.is_secret_discovered(idx);
            if self.last_map_secret_visible[idx] != discovered {
                self.last_map_secret_visible[idx] = discovered;
                btn.set_visible(discovered);
            }
        }

        let secrets_count = activities.secrets_discovered_count();
        if self.last_map_secrets_count != Some(secrets_count) {
            self.last_map_secrets_count = Some(secrets_count);
            self.pin_buf.clear();
            write_fmt(
                &mut self.pin_buf,
                format_args!("Secrets: {secrets_count}/{SECRET_SITE_COUNT}"),
            );
            self.map_secrets_legend_label.set_text(&self.pin_buf);
        }

        for (idx, marker) in self.map_challenge_markers.iter_mut().enumerate() {
            let done = activities.is_challenge_completed(idx);
            if self.last_map_challenge_done[idx] != done {
                self.last_map_challenge_done[idx] = done;
                let style = if done {
                    &self.map_challenge_done_style
                } else {
                    &self.map_challenge_open_style
                };
                marker.add_theme_stylebox_override("panel", style);
            }
        }

        for (idx, marker) in self.map_race_markers.iter_mut().enumerate() {
            let done = activities.is_race_completed(idx);
            if self.last_map_race_done[idx] != done {
                self.last_map_race_done[idx] = done;
                let style = if done {
                    &self.map_race_done_style
                } else {
                    &self.map_race_open_style
                };
                marker.add_theme_stylebox_override("panel", style);
            }
        }
    }
}

impl Drop for HudController {
    fn drop(&mut self) {
        clear_ui_art_cache();
        clear_ui_theme_cache();
    }
}

/// Formats the top-right multiplayer badge pill into `buf` without heap allocations.
fn format_mp_badge_text(
    buf: &mut String,
    is_host: bool,
    player_count: usize,
    max_players: usize,
    ping_ms: u16,
) {
    buf.clear();
    if is_host {
        write_fmt(buf, format_args!("HOST • {player_count}/{max_players}"));
    } else {
        write_fmt(
            buf,
            format_args!("CO-OP • {player_count}/{max_players} • {ping_ms}ms"),
        );
    }
}

/// Formats a compact bare keycap label (strips surrounding `[` and `]`) for ability badge pills.
fn format_keycap_badge(
    buf: &mut String,
    profile: &InputProfile,
    action: GameAction,
    device: InputDeviceKind,
    family: ControllerFamily,
) {
    buf.clear();
    profile.write_action_badge(action, device, family, buf);
    if buf.starts_with('[') && buf.ends_with(']') && buf.len() >= 2 {
        buf.pop();
        buf.remove(0);
    }
}

/// Measures rendered single-line text width via the label's active theme font, falling back to a
/// conservative character-width estimate when no font is available (e.g., pre-tree construction).
fn measure_label_text_width_px(label: &Gd<Label>, text: &str, font_size: i32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    if label.is_instance_valid()
        && let Some(font) = label.get_theme_font("font")
    {
        let w = font
            .get_string_size_ex(text)
            .font_size(font_size)
            .done()
            .x;
        if w.is_finite() && w > 0.0 {
            return w;
        }
    }
    text.chars().count() as f32 * (font_size as f32 * 0.58)
}

/// Computes `(panel_x, panel_w, label_x, label_w)` so the bottom-center controls hint pill hugs
/// its icon and text snugly while staying centered on `CONTROLS_HINT_CENTER_X_PX` and clamped
/// within `CONTROLS_HINT_RECT_PX`.
fn compute_controls_hint_layout(text_w_px: f32) -> (f32, f32, f32, f32) {
    let chrome_w = CONTROLS_HINT_PAD_LEFT_PX
        + CONTROLS_HINT_ICON_PX
        + CONTROLS_HINT_ICON_GAP_PX
        + CONTROLS_HINT_PAD_RIGHT_PX;
    let safe_text_w = if text_w_px.is_finite() {
        text_w_px.max(0.0)
    } else {
        0.0
    };
    let panel_w = (chrome_w + safe_text_w + CONTROLS_HINT_TEXT_CUSHION_PX)
        .clamp(CONTROLS_HINT_MIN_W_PX, CONTROLS_HINT_MAX_W_PX);
    let panel_x = (CONTROLS_HINT_CENTER_X_PX - panel_w * 0.5)
        .clamp(CONTROLS_HINT_RECT_PX[0], CONTROLS_HINT_RECT_PX[2] - panel_w);
    let label_x = CONTROLS_HINT_PAD_LEFT_PX + CONTROLS_HINT_ICON_PX + CONTROLS_HINT_ICON_GAP_PX;
    let label_w = (panel_w - label_x - CONTROLS_HINT_PAD_RIGHT_PX).max(0.0);
    (panel_x, panel_w, label_x, label_w)
}

/// Computes `(icon_x, label_x, label_w)` so the toast sticker icon sits snugly left of the
/// centered title/subtitle text block inside `TOAST_W_PX`.
fn compute_toast_content_layout(title_w_px: f32, sub_w_px: f32) -> (f32, f32, f32) {
    let safe_title_w = if title_w_px.is_finite() {
        title_w_px.max(0.0)
    } else {
        0.0
    };
    let safe_sub_w = if sub_w_px.is_finite() {
        sub_w_px.max(0.0)
    } else {
        0.0
    };
    let text_w = safe_title_w.max(safe_sub_w).min(TOAST_MAX_TEXT_W_PX);
    let group_w = TOAST_ICON_PX + TOAST_ICON_GAP_PX + text_w;
    let icon_x = ((TOAST_W_PX - group_w) * 0.5).max(TOAST_SIDE_PAD_PX);
    let label_x = icon_x + TOAST_ICON_PX + TOAST_ICON_GAP_PX;
    (icon_x, label_x, text_w)
}

/// Computes `(icon_x, label_x, label_w)` placing `CompassGo` snugly to the left of the Master Map
/// header hint text, centered inside `[MAP_HINT_BAND_LEFT_PX, MAP_HINT_BAND_RIGHT_PX]`.
fn compute_map_hint_layout(text_w_px: f32) -> (f32, f32, f32) {
    let safe_text_w = if text_w_px.is_finite() {
        text_w_px.max(0.0)
    } else {
        0.0
    };
    let label_w = safe_text_w.min(MAP_HINT_MAX_TEXT_W_PX);
    let group_w = MAP_HINT_ICON_PX + MAP_HINT_ICON_GAP_PX + label_w;
    let band_w = MAP_HINT_BAND_RIGHT_PX - MAP_HINT_BAND_LEFT_PX;
    let icon_x = MAP_HINT_BAND_LEFT_PX + ((band_w - group_w) * 0.5).max(0.0);
    let label_x = icon_x + MAP_HINT_ICON_PX + MAP_HINT_ICON_GAP_PX;
    (icon_x, label_x, label_w)
}

/// Formats the compact bottom-center controls hint strip dynamically for KBM, Gamepad, or Touch.
fn format_controls_hint_strip(
    buf: &mut String,
    profile: &InputProfile,
    device: InputDeviceKind,
    family: ControllerFamily,
) {
    buf.clear();
    match device {
        InputDeviceKind::Touch => {
            buf.push_str("Touch Stick Move | Drag Right Look | Tap Actions");
            return;
        }
        InputDeviceKind::KeyboardMouse => buf.push_str("WASD Move | "),
        InputDeviceKind::Gamepad => {
            buf.push_str(profile.move_stick_label());
            buf.push_str(" | ");
        }
    }
    profile.write_action_badge(GameAction::Jump, device, family, buf);
    buf.push_str(" Jump | ");
    profile.write_action_badge(GameAction::Interact, device, family, buf);
    buf.push_str(" Bite | ");
    profile.write_action_badge(GameAction::Attack, device, family, buf);
    buf.push_str(" Attack | ");
    profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
    buf.push_str(" Ability | ");
    match device {
        InputDeviceKind::Gamepad => {
            profile.write_action_badge(GameAction::PauseMenu, device, family, buf);
            buf.push_str(" Pause");
        }
        InputDeviceKind::KeyboardMouse | InputDeviceKind::Touch => {
            profile.write_action_badge(GameAction::ToggleControls, device, family, buf);
            buf.push_str(" Controls");
        }
    }
}

/// Formats the active event banner's cancel hint using the active input device's binding.
fn format_cancel_hint(
    buf: &mut String,
    profile: &InputProfile,
    device: InputDeviceKind,
    family: ControllerFamily,
) {
    buf.clear();
    profile.write_action_badge(GameAction::CancelEvent, device, family, buf);
    if buf == "[Unbound]" {
        buf.clear();
        return;
    }
    buf.push_str(" Cancel");
}

/// Formats the Master Map header hint dynamically for Gamepad vs Keyboard & Mouse.
fn format_map_hint(
    buf: &mut String,
    profile: &InputProfile,
    device: InputDeviceKind,
    family: ControllerFamily,
) {
    buf.clear();
    match device {
        InputDeviceKind::Gamepad => {
            write_fmt(
                buf,
                format_args!(
                    "[D-Pad/Stick] Select  •  [{}] Fast-Travel  •  [{}] Close",
                    family.ui_confirm_label(),
                    family.ui_cancel_label()
                ),
            );
        }
        InputDeviceKind::KeyboardMouse => {
            buf.push_str("Click pin / Arrows + Enter to Fast-Travel  •  ");
            profile.write_action_badge(GameAction::ToggleMap, device, family, buf);
            buf.push('/');
            profile.write_action_badge(GameAction::PauseBack, device, family, buf);
            buf.push_str(" Close");
        }
        InputDeviceKind::Touch => {
            buf.push_str("Tap any pin to Fast-Travel  •  Tap Close to return");
        }
    }
}

/// Formats the conditional compact status pill above the 7-slot gadget dock.
/// Returns `true` when the pill should be visible (time dilation, Splatiens, Pack 2/3/4 gizmo
/// state, water state, or active cooldown).
#[allow(clippy::too_many_arguments)]
fn format_gear_status_pill(
    buf: &mut String,
    gear: &GearLoadout,
    cooldown_tenths: u32,
    time_tint_mode: u8,
    world_time_scale_pct: u16,
    queued_hits: u32,
    active_splatiens: u8,
    pack2_hint: Pack2HudHint,
    pack4_hint: u8,
    in_water: bool,
    is_underwater: bool,
    water_depth_tenths: u16,
    profile: &InputProfile,
    device: InputDeviceKind,
    family: ControllerFamily,
) -> bool {
    buf.clear();
    if time_tint_mode == TIME_TINT_FROZEN {
        write_fmt(buf, format_args!("TIME FROZEN • {queued_hits} QUEUED ("));
        profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
        buf.push(')');
        return true;
    }
    if time_tint_mode == TIME_TINT_SLOW {
        write_fmt(
            buf,
            format_args!(
                "BULLET TIME {}.{:02}x (",
                world_time_scale_pct / 100,
                world_time_scale_pct % 100,
            ),
        );
        profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
        buf.push(')');
        return true;
    }
    if active_splatiens > 0 {
        write_fmt(buf, format_args!("Splatiens {active_splatiens}/12 • "));
        profile.write_action_badge(GameAction::DetonateSplatiens, device, family, buf);
        buf.push_str(" Detonate");
        return true;
    }
    match pack2_hint {
        Pack2HudHint::PsiCraneReady => {
            buf.push_str("PSI HELD • ");
            profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
            buf.push_str(" SLAM");
            return true;
        }
        Pack2HudHint::MjolnirPinned => {
            buf.push_str("MJOLNIR PINNED • ");
            profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
            buf.push_str(" RECALL");
            return true;
        }
        Pack2HudHint::Ferretzilla { scale_tenths } => {
            write_fmt(
                buf,
                format_args!("KAIJU {}.{}x", scale_tenths / 10, scale_tenths % 10),
            );
            return true;
        }
        Pack2HudHint::KatamariRolling => {
            buf.push_str("KATAMARI ROLLING!");
            return true;
        }
        Pack2HudHint::PortalsLinked => {
            buf.push_str("PORTALS LINKED");
            return true;
        }
        Pack2HudHint::NanoNoodle { scale_pct } => {
            write_fmt(
                buf,
                format_args!("Nano-Noodle {}.{:02}x", scale_pct / 100, scale_pct % 100),
            );
            return true;
        }
        Pack2HudHint::PhaseShift => {
            buf.push_str("Phase-Walk");
            return true;
        }
        Pack2HudHint::ElasticAnchored => {
            buf.push_str("Elastic: ");
            profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
            buf.push_str(" Snap");
            return true;
        }
        Pack2HudHint::PocketVoid => {
            buf.push_str("Pocket-Void: ");
            profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
            buf.push_str(" Belch");
            return true;
        }
        Pack2HudHint::EspressoHyper => {
            buf.push_str("Espresso 1.9x");
            return true;
        }
        Pack2HudHint::LightCycle => {
            buf.push_str("Light-Cycle");
            return true;
        }
        Pack2HudHint::None => {}
    }
    if format_pack4_gizmo_hint(buf, pack4_hint, profile, device, family) {
        return true;
    }
    if in_water {
        if is_underwater {
            write_fmt(
                buf,
                format_args!(
                    "DEPTH {}.{}m • ",
                    water_depth_tenths / 10,
                    water_depth_tenths % 10,
                ),
            );
            profile.write_action_badge(GameAction::Jump, device, family, buf);
            buf.push_str(" Rise • ");
        } else {
            buf.push_str("SWIM • ");
            profile.write_action_badge(GameAction::Jump, device, family, buf);
            buf.push_str(" Breach • ");
        }
        profile.write_action_badge(GameAction::Crouch, device, family, buf);
        buf.push_str(" Dive • ");
        profile.write_action_badge(GameAction::Sprint, device, family, buf);
        buf.push_str(" Boost");
        return true;
    }
    if cooldown_tenths > 0
        && let Some(active) = gear.active_ability_gear()
    {
        write_fmt(
            buf,
            format_args!(
                "{} {}.{}s",
                active.spec().ability_name,
                cooldown_tenths / 10,
                cooldown_tenths % 10,
            ),
        );
        return true;
    }
    false
}

/// Formats an active Pack 4 interactive/sustained gizmo hint (`PACK4_HINT_*`) into `buf` without
/// allocating. Returns `true` when `pack4_hint` maps to a visible prompt.
fn format_pack4_gizmo_hint(
    buf: &mut String,
    pack4_hint: u8,
    profile: &InputProfile,
    device: InputDeviceKind,
    family: ControllerFamily,
) -> bool {
    match pack4_hint {
        PACK4_HINT_JUGGLER_SPIKE => {
            profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
            buf.push_str(" SPIKE JUGGLED TARGET!");
            true
        }
        PACK4_HINT_ZIPLINE_POST_B => {
            profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
            buf.push_str(" PLACE ZIPLINE POST B");
            true
        }
        PACK4_HINT_VELCRO_KICK => {
            profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
            buf.push_str(" KICK VELCRO TOWER!");
            true
        }
        PACK4_HINT_FISHING_REEL => {
            profile.write_action_badge(GameAction::WearableAbility, device, family, buf);
            buf.push_str(" REEL IN CATCH!");
            true
        }
        PACK4_HINT_MOLE_BURROW => {
            buf.push_str("MOLE BURROWING — STEER & ERUPT!");
            true
        }
        PACK4_HINT_CHOPPER_HOVER => {
            buf.push_str("CHOPPER HOVER ACTIVE");
            true
        }
        PACK4_HINT_CIRCUS_STILTS => {
            buf.push_str("CIRCUS STILTS ACTIVE");
            true
        }
        PACK4_HINT_METEOR_HOVER => {
            buf.push_str("AIM METEOR IMPACT!");
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_map_pins_badges_and_chrome_stay_in_bounds_and_non_overlapping() {
        let margin_px = 2.0_f32;
        let mut boxes: Vec<(String, [f32; 4])> = Vec::with_capacity(LANDMARKS.len() + 10);

        for spec in LANDMARKS.iter() {
            let u = (spec.x + WORLD_HALF_W) / WORLD_W;
            let v = (spec.z + WORLD_HALF_D) / WORLD_D;
            let (ox, oy, w) = map_pin_layout(spec.id);
            let cx = MAP_ORIGIN_X_PX + u * MAP_VIEW_W_PX + ox;
            let cy = MAP_ORIGIN_Y_PX + v * MAP_VIEW_H_PX + oy;
            boxes.push((
                format!("PIN:{:?}", spec.id),
                [
                    cx - w * 0.5,
                    cy - MAP_PIN_H_PX * 0.5,
                    cx + w * 0.5,
                    cy + MAP_PIN_H_PX * 0.5,
                ],
            ));
        }

        for badge in DISTRICT_BADGES {
            boxes.push((format!("BADGE:{:?}", badge.district), badge.rect));
        }
        boxes.push(("CHROME:COMPASS".to_owned(), COMPASS_BOUNDS_PX));
        boxes.push(("CHROME:SCALE".to_owned(), SCALE_BAR_RECT_PX));
        boxes.push(("CHROME:LEGEND".to_owned(), LEGEND_RECT_PX));
        assert_eq!(boxes.len(), LandmarkId::COUNT + DISTRICT_BADGES.len() + 3);

        let x_min = MAP_ORIGIN_X_PX;
        let x_max = MAP_ORIGIN_X_PX + MAP_VIEW_W_PX;
        let y_min = MAP_ORIGIN_Y_PX;
        let y_max = MAP_ORIGIN_Y_PX + MAP_VIEW_H_PX;
        for (name, r) in &boxes {
            assert!(
                r[0] >= x_min && r[2] <= x_max && r[1] >= y_min && r[3] <= y_max,
                "{name} out of atlas viewport bounds: {r:?}"
            );
        }

        for i in 0..boxes.len() {
            for j in (i + 1)..boxes.len() {
                let (ref a_name, a) = boxes[i];
                let (ref b_name, b) = boxes[j];
                let overlaps = a[0] < b[2] + margin_px
                    && a[2] + margin_px > b[0]
                    && a[1] < b[3] + margin_px
                    && a[3] + margin_px > b[1];
                assert!(
                    !overlaps,
                    "Master map elements {a_name} and {b_name} overlap: {a:?} vs {b:?}"
                );
            }
        }
    }

    #[test]
    fn master_map_card_fits_base_viewport() {
        assert!(MAP_CARD_X_PX >= 0.0 && MAP_CARD_X_PX + MAP_CARD_W_PX <= BASE_VIEWPORT_W_PX);
        assert!(MAP_CARD_Y_PX >= 0.0 && MAP_CARD_Y_PX + MAP_CARD_H_PX <= BASE_VIEWPORT_H_PX);
    }

    #[test]
    fn hud_four_corner_clusters_and_banners_stay_in_bounds_and_disjoint() {
        let toast_idle = [
            TOAST_X_PX,
            TOAST_IDLE_Y_PX,
            TOAST_X_PX + TOAST_W_PX,
            TOAST_IDLE_Y_PX + TOAST_H_PX,
        ];
        let toast_below_event = [
            TOAST_X_PX,
            TOAST_BELOW_EVENT_Y_PX,
            TOAST_X_PX + TOAST_W_PX,
            TOAST_BELOW_EVENT_Y_PX + TOAST_H_PX,
        ];
        let shared = [
            ("SCORE", SCORE_PANEL_RECT_PX),
            ("MINI", MINI_FRAME_RECT_PX),
            ("COLLECTIBLES", COLLECTIBLES_ROW_RECT_PX),
            ("MP_BADGE", MP_BADGE_RECT_PX),
            ("ABILITY", ABILITY_CLUSTER_RECT_PX),
            ("GEAR_DOCK", GEAR_DOCK_RECT_PX),
            ("GEAR_STATUS", GEAR_STATUS_RECT_PX),
            ("PROMPT", PROMPT_PANEL_RECT_PX),
            ("CONTROLS_HINT", CONTROLS_HINT_RECT_PX),
        ];

        let mut idle_boxes = Vec::from(shared);
        idle_boxes.push(("TOAST_IDLE", toast_idle));

        let mut active_boxes = Vec::from(shared);
        active_boxes.push(("EVENT_BANNER", EVENT_BANNER_RECT_PX));
        active_boxes.push(("TOAST_ACTIVE", toast_below_event));

        for (mode, boxes) in [("idle", &idle_boxes), ("active_event", &active_boxes)] {
            for &(name, r) in boxes {
                assert!(
                    r[0] >= 0.0
                        && r[2] <= BASE_VIEWPORT_W_PX
                        && r[1] >= 0.0
                        && r[3] <= BASE_VIEWPORT_H_PX,
                    "[{mode}] HUD panel {name} out of 1280x720 viewport: {r:?}"
                );
            }
            for i in 0..boxes.len() {
                for j in (i + 1)..boxes.len() {
                    let (a_name, a) = boxes[i];
                    let (b_name, b) = boxes[j];
                    let overlaps = a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1];
                    assert!(
                        !overlaps,
                        "[{mode}] HUD panels {a_name} and {b_name} overlap: {a:?} vs {b:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn keycap_and_gear_status_formatters_adapt_to_state_and_device() {
        let mut buf = String::with_capacity(128);
        let gear = GearLoadout::new();
        let profile = InputProfile::default_profile();

        format_keycap_badge(
            &mut buf,
            &profile,
            GameAction::Jump,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        );
        assert_eq!(buf, "Space");

        format_keycap_badge(
            &mut buf,
            &profile,
            GameAction::Interact,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        );
        assert_eq!(buf, "E");

        // Dynamic controls hint strip updates cleanly for KBM, default Gamepad, and swapped binds.
        format_controls_hint_strip(
            &mut buf,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        );
        assert!(buf.contains("WASD Move |") && buf.contains("[E] Bite") && buf.contains("Controls"));

        format_controls_hint_strip(
            &mut buf,
            &profile,
            InputDeviceKind::Gamepad,
            ControllerFamily::Xbox,
        );
        for token in ["LS Move |", "[A] Jump", "[X] Bite", "[RB]", "[LT]", "[Menu] Pause"] {
            assert!(buf.contains(token), "missing '{token}' in '{buf}'");
        }

        // Southpaw swaps movement stick badge to "RS Move", PlayStation/Nintendo glyphs resolve cleanly.
        let mut southpaw = profile.clone();
        southpaw.set_southpaw_sticks(true);
        format_controls_hint_strip(
            &mut buf,
            &southpaw,
            InputDeviceKind::Gamepad,
            ControllerFamily::PlayStation,
        );
        for token in ["RS Move |", "[✕] Jump", "[□] Bite", "[R1]", "[Options] Pause"] {
            assert!(buf.contains(token), "missing '{token}' in '{buf}'");
        }

        format_controls_hint_strip(
            &mut buf,
            &profile,
            InputDeviceKind::Gamepad,
            ControllerFamily::Nintendo,
        );
        for token in ["LS Move |", "[B] Jump", "[Y] Bite", "[R]", "[+] Pause"] {
            assert!(buf.contains(token), "missing '{token}' in '{buf}'");
        }

        format_controls_hint_strip(
            &mut buf,
            &profile,
            InputDeviceKind::Touch,
            ControllerFamily::Xbox,
        );
        assert!(
            buf.contains("Touch Stick") && !buf.contains("WASD") && !buf.contains("LS Move"),
            "unexpected touch hint strip: '{buf}'"
        );

        format_map_hint(
            &mut buf,
            &profile,
            InputDeviceKind::Gamepad,
            ControllerFamily::PlayStation,
        );
        assert!(
            buf.contains("[✕] Fast-Travel") && buf.contains("[○] Close"),
            "unexpected PS map hint: '{buf}'"
        );
        format_map_hint(
            &mut buf,
            &profile,
            InputDeviceKind::Gamepad,
            ControllerFamily::Nintendo,
        );
        assert!(
            buf.contains("[A] Fast-Travel") && buf.contains("[B] Close"),
            "unexpected Nintendo map hint: '{buf}'"
        );

        let mut swapped = profile.clone();
        swapped.rebind_gamepad(
            GameAction::Interact,
            crate::game::input::GamepadBinding::Button(crate::game::input::PadButton::South),
        );
        format_controls_hint_strip(
            &mut buf,
            &swapped,
            InputDeviceKind::Gamepad,
            ControllerFamily::Xbox,
        );
        assert!(
            buf.contains("[A] Bite") && buf.contains("[X] Jump"),
            "expected swapped gamepad badges, got '{buf}'"
        );

        // Idle state hides compact status pill.
        assert!(!format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::None,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));

        // Cooldown shows compact pill.
        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            21,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::None,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert!(buf.contains("Party Popper 2.1s"), "got: {buf}");

        // Bullet time & time frozen & Splatiens show compact pills.
        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_SLOW,
            22,
            0,
            0,
            Pack2HudHint::None,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert!(buf.contains("BULLET TIME 0.22x"), "got: {buf}");

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_FROZEN,
            0,
            7,
            0,
            Pack2HudHint::None,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert!(buf.contains("TIME FROZEN • 7 QUEUED"), "got: {buf}");

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            4,
            Pack2HudHint::None,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::Gamepad,
            ControllerFamily::Xbox,
        ));
        assert!(buf.contains("Splatiens 4/12"), "got: {buf}");

        // Pack 2 contextual gizmo hints render cleanly for both KBM and Gamepad.
        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::PsiCraneReady,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert!(
            buf.contains("PSI HELD") && buf.contains("SLAM"),
            "got: {buf}"
        );

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::MjolnirPinned,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::Gamepad,
            ControllerFamily::Xbox,
        ));
        assert!(
            buf.contains("MJOLNIR PINNED") && buf.contains("RECALL"),
            "got: {buf}"
        );

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::Ferretzilla { scale_tenths: 25 },
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert_eq!(buf, "KAIJU 2.5x");

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::PortalsLinked,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert_eq!(buf, "PORTALS LINKED");

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::KatamariRolling,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert_eq!(buf, "KATAMARI ROLLING!");

        // Pack 3 contextual interactive status pills (KBM + Gamepad)
        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::NanoNoodle { scale_pct: 35 },
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert_eq!(buf, "Nano-Noodle 0.35x");

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::PhaseShift,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert_eq!(buf, "Phase-Walk");

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::ElasticAnchored,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert!(
            buf.contains("Elastic:") && buf.contains("Snap"),
            "got: {buf}"
        );

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::PocketVoid,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::Gamepad,
            ControllerFamily::Xbox,
        ));
        assert!(
            buf.contains("Pocket-Void:") && buf.contains("Belch"),
            "got: {buf}"
        );

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::EspressoHyper,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert_eq!(buf, "Espresso 1.9x");

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::LightCycle,
            PACK4_HINT_NONE,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert_eq!(buf, "Light-Cycle");

        // Water surface swim & underwater dive pills (KBM + Gamepad)
        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::None,
            PACK4_HINT_NONE,
            true,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert!(
            buf.contains("SWIM")
                && buf.contains("Breach")
                && buf.contains("Dive")
                && buf.contains("Boost"),
            "unexpected surface swim pill: {buf}"
        );

        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_NONE,
            100,
            0,
            0,
            Pack2HudHint::None,
            PACK4_HINT_NONE,
            true,
            true,
            34,
            &profile,
            InputDeviceKind::Gamepad,
            ControllerFamily::Xbox,
        ));
        assert!(
            buf.contains("DEPTH 3.4m")
                && buf.contains("Rise")
                && buf.contains("Dive")
                && buf.contains("Boost"),
            "unexpected underwater dive pill: {buf}"
        );

        // Time freeze still takes precedence over water status pill.
        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_FROZEN,
            0,
            3,
            0,
            Pack2HudHint::None,
            PACK4_HINT_NONE,
            true,
            true,
            50,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert!(
            buf.contains("TIME FROZEN"),
            "expected time freeze precedence: {buf}"
        );

        format_cancel_hint(
            &mut buf,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        );
        assert_eq!(buf, "[X] Cancel");

        format_map_hint(
            &mut buf,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        );
        assert!(buf.contains("Click pin / Arrows + Enter to Fast-Travel"));
    }

    #[test]
    fn find_next_map_landmark_moves_in_requested_direction() {
        let start = LandmarkId::RedBarnWindmill;
        assert_eq!(find_next_map_landmark(start, 0, 0), start);
        let east = find_next_map_landmark(start, 1, 0);
        assert!(landmark_map_uv(east).0 > landmark_map_uv(start).0);
        let west = find_next_map_landmark(start, -1, 0);
        assert!(landmark_map_uv(west).0 < landmark_map_uv(start).0);
        let south = find_next_map_landmark(start, 0, 1);
        assert!(landmark_map_uv(south).1 > landmark_map_uv(start).1);
    }

    #[test]
    fn screen_fx_active_and_clamping_helpers_handle_idle_active_and_non_finite() {
        assert_eq!(time_tint_mode_to_shader_mode(TIME_TINT_NONE), 0);
        assert_eq!(time_tint_mode_to_shader_mode(TIME_TINT_SLOW), 1);
        assert_eq!(time_tint_mode_to_shader_mode(TIME_TINT_FROZEN), 2);
        assert_eq!(time_tint_mode_to_shader_mode(99), 0);

        assert!(!is_screen_fx_active(0, 0.0, 0.0, 0.0, false));
        assert!(!is_screen_fx_active(0, 0.0008, 0.0005, 0.001, false));
        assert!(is_screen_fx_active(1, 0.0, 0.0, 0.0, false));
        assert!(is_screen_fx_active(2, 0.0, 0.0, 0.0, false));
        assert!(is_screen_fx_active(0, 0.25, 0.0, 0.0, false));
        assert!(is_screen_fx_active(0, 0.0, 0.15, 0.0, false));
        assert!(is_screen_fx_active(0, 0.0, 0.0, 0.35, false));
        assert!(is_screen_fx_active(0, 0.0, 0.0, 0.0, true));

        assert_eq!(clamp_screen_fx_unit(f32::NAN), 0.0);
        assert_eq!(clamp_screen_fx_unit(f32::INFINITY), 0.0);
        assert_eq!(clamp_screen_fx_unit(-0.4), 0.0);
        assert_eq!(clamp_screen_fx_unit(1.8), 1.0);
        assert_eq!(clamp_screen_fx_unit(0.65), 0.65);

        assert_eq!(clamp_screen_fx_rgb([-0.2, 0.5, 2.0]), [0.0, 0.5, 1.0]);
        assert_eq!(
            clamp_screen_fx_rgb([f32::NAN, f32::NEG_INFINITY, 0.75]),
            [0.0, 0.0, 0.75]
        );
    }

    #[test]
    fn pa_tone_palette_matches_distinct_canonical_accents() {
        let polite = pa_tone_colors(PaToneProfile::Polite);
        let cracked = pa_tone_colors(PaToneProfile::Cracked);
        let whispering = pa_tone_colors(PaToneProfile::Whispering);
        let celebratory = pa_tone_colors(PaToneProfile::Celebratory);

        assert_eq!(polite.border_rgb, rgb_hex(0x8DE0C8));
        assert_eq!(cracked.border_rgb, rgb_hex(0xF2B857));
        assert_eq!(whispering.border_rgb, rgb_hex(0x8BA7C4));
        assert_eq!(whispering.text_rgb, rgb_hex(0xDCE6F2));
        assert_eq!(celebratory.border_rgb, rgb_hex(0xFFD44D));

        assert!(whispering.bg_alpha < polite.bg_alpha);
        assert_ne!(polite.border_rgb, cracked.border_rgb);
        assert_ne!(cracked.border_rgb, whispering.border_rgb);
        assert_ne!(whispering.border_rgb, celebratory.border_rgb);
    }

    #[test]
    fn pa_subtitle_rect_fits_viewport_and_does_not_overlap_hud() {
        let r = PA_SUBTITLE_RECT_PX;
        assert!(
            r[0] >= 0.0 && r[2] <= BASE_VIEWPORT_W_PX && r[1] >= 0.0 && r[3] <= BASE_VIEWPORT_H_PX,
            "PA_SUBTITLE_RECT_PX out of 1280x720 bounds: {r:?}"
        );
        assert!(r[2] > r[0] && r[3] > r[1]);

        let hud_rects = [
            ("SCORE", SCORE_PANEL_RECT_PX),
            ("MINI", MINI_FRAME_RECT_PX),
            ("COLLECTIBLES", COLLECTIBLES_ROW_RECT_PX),
            ("MP_BADGE", MP_BADGE_RECT_PX),
            ("ABILITY", ABILITY_CLUSTER_RECT_PX),
            ("GEAR_DOCK", GEAR_DOCK_RECT_PX),
            ("GEAR_STATUS", GEAR_STATUS_RECT_PX),
            ("PROMPT", PROMPT_PANEL_RECT_PX),
            ("EVENT_BANNER", EVENT_BANNER_RECT_PX),
            (
                "TOAST_IDLE",
                [
                    TOAST_X_PX,
                    TOAST_IDLE_Y_PX,
                    TOAST_X_PX + TOAST_W_PX,
                    TOAST_IDLE_Y_PX + TOAST_H_PX,
                ],
            ),
            (
                "TOAST_ACTIVE",
                [
                    TOAST_X_PX,
                    TOAST_BELOW_EVENT_Y_PX,
                    TOAST_X_PX + TOAST_W_PX,
                    TOAST_BELOW_EVENT_Y_PX + TOAST_H_PX,
                ],
            ),
        ];
        for (name, other) in hud_rects {
            let overlaps = r[0] < other[2] && r[2] > other[0] && r[1] < other[3] && r[3] > other[1];
            assert!(
                !overlaps,
                "PA_SUBTITLE_RECT_PX ({r:?}) overlaps {name} ({other:?})"
            );
        }
    }

    #[test]
    fn pack4_gizmo_hints_format_for_kbm_and_gamepad_and_gear_mask_tracks_high_bits() {
        let mut buf = String::with_capacity(128);
        let mut gear = GearLoadout::new();
        let profile = InputProfile::default_profile();

        let expected_kbm: [(u8, &str); 8] = [
            (PACK4_HINT_JUGGLER_SPIKE, "[V] SPIKE JUGGLED TARGET!"),
            (PACK4_HINT_ZIPLINE_POST_B, "[V] PLACE ZIPLINE POST B"),
            (PACK4_HINT_VELCRO_KICK, "[V] KICK VELCRO TOWER!"),
            (PACK4_HINT_FISHING_REEL, "[V] REEL IN CATCH!"),
            (PACK4_HINT_MOLE_BURROW, "MOLE BURROWING — STEER & ERUPT!"),
            (PACK4_HINT_CHOPPER_HOVER, "CHOPPER HOVER ACTIVE"),
            (PACK4_HINT_CIRCUS_STILTS, "CIRCUS STILTS ACTIVE"),
            (PACK4_HINT_METEOR_HOVER, "AIM METEOR IMPACT!"),
        ];
        for (hint, expected_text) in expected_kbm {
            assert!(
                format_gear_status_pill(
                    &mut buf,
                    &gear,
                    15,
                    TIME_TINT_NONE,
                    100,
                    0,
                    0,
                    Pack2HudHint::None,
                    hint,
                    false,
                    false,
                    0,
                    &profile,
                    InputDeviceKind::KeyboardMouse,
                    ControllerFamily::Xbox,
                ),
                "Pack 4 hint {hint} must display status pill"
            );
            assert_eq!(buf, expected_text, "unexpected KBM text for hint {hint}");
        }

        // Two-phase prompts adapt to Gamepad badges cleanly.
        for (hint, suffix) in [
            (PACK4_HINT_JUGGLER_SPIKE, " SPIKE JUGGLED TARGET!"),
            (PACK4_HINT_ZIPLINE_POST_B, " PLACE ZIPLINE POST B"),
            (PACK4_HINT_VELCRO_KICK, " KICK VELCRO TOWER!"),
            (PACK4_HINT_FISHING_REEL, " REEL IN CATCH!"),
        ] {
            assert!(format_gear_status_pill(
                &mut buf,
                &gear,
                0,
                TIME_TINT_NONE,
                100,
                0,
                0,
                Pack2HudHint::None,
                hint,
                false,
                false,
                0,
                &profile,
                InputDeviceKind::Gamepad,
                ControllerFamily::PlayStation,
            ));
            assert!(buf.ends_with(suffix), "unexpected gamepad pill: {buf}");
            assert!(!buf.contains("[V]"), "gamepad pill leaked KBM badge: {buf}");
        }

        // Unknown / none Pack 4 hints stay hidden when idle.
        for hint in [PACK4_HINT_NONE, u8::MAX] {
            assert!(!format_gear_status_pill(
                &mut buf,
                &gear,
                0,
                TIME_TINT_NONE,
                100,
                0,
                0,
                Pack2HudHint::None,
                hint,
                false,
                false,
                0,
                &profile,
                InputDeviceKind::KeyboardMouse,
                ControllerFamily::Xbox,
            ));
        }

        // Time freeze takes precedence over Pack 4 hints.
        assert!(format_gear_status_pill(
            &mut buf,
            &gear,
            0,
            TIME_TINT_FROZEN,
            0,
            5,
            0,
            Pack2HudHint::None,
            PACK4_HINT_CHOPPER_HOVER,
            false,
            false,
            0,
            &profile,
            InputDeviceKind::KeyboardMouse,
            ControllerFamily::Xbox,
        ));
        assert!(buf.contains("TIME FROZEN"), "got: {buf}");

        // GearMask dirty key distinguishes Pack 4 high bits across all 3 words.
        gear.unequip_all();
        assert_eq!(gear.equipped_mask(), GearMask::EMPTY);
        gear.equip(GearKind::PinballBumperCrown); // bit 100 (word 1)
        gear.equip(GearKind::ChaosSnowglobe); // bit 149 (word 2)
        let mask_a = gear.equipped_mask();
        assert!(mask_a.has_bit(100) && mask_a.has_bit(149));
        gear.equip(GearKind::TitanSlingshot); // bit 148 (word 2)
        let mask_b = gear.equipped_mask();
        assert_ne!(mask_a, mask_b);
        assert!(mask_b.has_bit(148) && !mask_b.has_bit(149));
    }

    #[test]
    fn hud_micro_animation_curves_stay_bounded_and_converge() {
        let peak = elastic_pop_scale(0.0, 0.30, 0.22);
        assert!((peak - 1.22).abs() < 1e-4, "expected peak 1.22, got {peak}");
        assert!((elastic_pop_scale(0.30, 0.30, 0.22) - 1.0).abs() < 1e-4);
        assert!((elastic_pop_scale(1.0, 0.30, 0.22) - 1.0).abs() < 1e-4);

        let start = pop_in_scale(0.0, 0.24);
        let mid = pop_in_scale(0.24 * 0.55, 0.24);
        let end = pop_in_scale(0.24, 0.24);
        assert!((start - 0.78).abs() < 1e-4, "expected start 0.78, got {start}");
        assert!(mid > 1.05 && mid < 1.10, "expected overshoot near 1.08, got {mid}");
        assert!((end - 1.0).abs() < 1e-4, "expected settled 1.0, got {end}");

        let mut score = 0_u64;
        let stepped = step_rolling_score(score, 1000, 1.0 / 60.0);
        assert!(stepped > 0 && stepped < 1000, "expected partial roll, got {stepped}");
        for _ in 0..120 {
            score = step_rolling_score(score, 1000, 1.0 / 60.0);
        }
        assert_eq!(score, 1000);
        assert_eq!(step_rolling_score(1000, 0, 1.0 / 60.0), 0);
    }

    #[test]
    fn hud_dt_and_map_uv_guards_reject_non_finite_values() {
        assert_eq!(sanitize_hud_dt(f32::NAN), 0.0);
        assert_eq!(sanitize_hud_dt(f32::INFINITY), 0.0);
        assert_eq!(sanitize_hud_dt(f32::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_hud_dt(-1.0), 0.0);
        assert_eq!(sanitize_hud_dt(0.016), 0.016);
        assert_eq!(sanitize_hud_dt(5.0), 0.25);

        assert_eq!(finite_world_xz_to_uv(f32::NAN, 0.0), None);
        assert_eq!(finite_world_xz_to_uv(0.0, f32::NAN), None);
        assert_eq!(finite_world_xz_to_uv(f32::INFINITY, 0.0), None);
        assert_eq!(finite_world_xz_to_uv(0.0, f32::NEG_INFINITY), None);
        let (u, v) = finite_world_xz_to_uv(0.0, 0.0).expect("origin must be valid");
        assert!((u - 0.5).abs() < 1e-4 && (v - 0.5).abs() < 1e-4);
    }

    #[test]
    fn mp_badge_rect_fits_viewport_and_does_not_overlap_top_right_hud() {
        let r = MP_BADGE_RECT_PX;
        assert!(
            r[0] >= 0.0 && r[2] <= BASE_VIEWPORT_W_PX && r[1] >= 0.0 && r[3] <= BASE_VIEWPORT_H_PX
        );
        assert!(r[2] > r[0] && r[3] > r[1]);
        for (name, other) in [
            ("MINI", MINI_FRAME_RECT_PX),
            ("COLLECTIBLES", COLLECTIBLES_ROW_RECT_PX),
            ("GEAR_DOCK", GEAR_DOCK_RECT_PX),
            ("GEAR_STATUS", GEAR_STATUS_RECT_PX),
            ("EVENT_BANNER", EVENT_BANNER_RECT_PX),
            ("SCORE", SCORE_PANEL_RECT_PX),
        ] {
            let overlaps = r[0] < other[2] && r[2] > other[0] && r[1] < other[3] && r[3] > other[1];
            assert!(!overlaps, "MP_BADGE_RECT_PX ({r:?}) overlaps {name} ({other:?})");
        }

        let mut buf = String::with_capacity(48);
        format_mp_badge_text(&mut buf, true, 3, 8, 0);
        assert_eq!(buf, "HOST • 3/8");
        format_mp_badge_text(&mut buf, false, 4, 8, 27);
        assert_eq!(buf, "CO-OP • 4/8 • 27ms");
    }

    #[test]
    fn hud_icon_classifiers_and_event_ratio_match_expected_states() {
        assert_eq!(
            classify_toast_icon("HERO CHAOS ZONE: Apple Orchard"),
            StickerIcon::PawMapPin
        );
        assert_eq!(
            classify_toast_icon("SECRET HOARD DEN UNLOCKED!"),
            StickerIcon::HoardDen
        );
        assert_eq!(
            classify_toast_icon("STASHED IN ORCHARD DEN!"),
            StickerIcon::HoardDen
        );
        assert_eq!(
            classify_toast_icon("HIDDEN CAVE DISCOVERED"),
            StickerIcon::Magnifier
        );
        assert_eq!(
            classify_toast_icon("QUEST COMPLETE: Pie Heist!"),
            StickerIcon::Trophy
        );
        assert_eq!(
            classify_toast_icon("RACE COMPLETE!"),
            StickerIcon::CheckeredFlag
        );
        assert_eq!(
            classify_toast_icon("CHALLENGE CLEARED"),
            StickerIcon::Target
        );
        assert_eq!(
            classify_toast_icon("STUNT RING CLEARED"),
            StickerIcon::StuntRing
        );
        assert_eq!(
            classify_toast_icon("FERRET MAYHEM BONUS"),
            StickerIcon::PopupStar
        );

        assert_eq!(gear_status_icon_kind(TIME_TINT_NONE, 0, false), 0);
        assert_eq!(gear_status_icon_kind(TIME_TINT_SLOW, 0, false), 1);
        assert_eq!(gear_status_icon_kind(TIME_TINT_FROZEN, 0, false), 1);
        assert_eq!(gear_status_icon_kind(TIME_TINT_NONE, 0, true), 1);
        assert_eq!(gear_status_icon_kind(TIME_TINT_NONE, 3, false), 2);

        assert_eq!(compute_event_remaining_ratio(15.0, 30.0), 0.5);
        assert_eq!(compute_event_remaining_ratio(45.0, 30.0), 1.0);
        assert_eq!(compute_event_remaining_ratio(-2.0, 30.0), 0.0);
        assert_eq!(compute_event_remaining_ratio(5.0, 0.0), 0.0);
        assert_eq!(compute_event_remaining_ratio(f32::NAN, 30.0), 0.0);
    }

    #[test]
    fn polish_layout_helpers_keep_icons_snug_and_legend_breathing_room() {
        // Controls hint pill hugs short & typical hints snugly and expands up to max rect budget.
        let (px, pw, lx, lw) = compute_controls_hint_layout(350.0);
        assert!(pw < 420.0, "expected snug controls hint pill, got {pw}");
        assert!(px >= CONTROLS_HINT_RECT_PX[0] && px + pw <= CONTROLS_HINT_RECT_PX[2]);
        assert!(((px + pw * 0.5) - CONTROLS_HINT_CENTER_X_PX).abs() < 0.5);
        assert_eq!(
            lx,
            CONTROLS_HINT_PAD_LEFT_PX + CONTROLS_HINT_ICON_PX + CONTROLS_HINT_ICON_GAP_PX
        );
        assert!(lw >= 350.0);

        let (wide_x, wide_w, _, wide_lw) = compute_controls_hint_layout(900.0);
        assert_eq!(wide_w, CONTROLS_HINT_MAX_W_PX);
        assert_eq!(wide_x, CONTROLS_HINT_RECT_PX[0]);
        assert_eq!(wide_lw, CONTROLS_HINT_MAX_W_PX - lx - CONTROLS_HINT_PAD_RIGHT_PX);

        // Toast icon sits snugly left of centered title/subtitle (never stranded at x = 12).
        let (t_ix, t_lx, t_lw) = compute_toast_content_layout(140.0, 180.0);
        assert_eq!(t_lw, 180.0);
        assert_eq!(t_lx - (t_ix + TOAST_ICON_PX), TOAST_ICON_GAP_PX);
        assert!(t_ix > 90.0, "short toast icon should move inward, got {t_ix}");
        assert!(((t_ix + t_lx + t_lw) * 0.5 - TOAST_W_PX * 0.5).abs() < 0.5);

        let (t_long_ix, _, t_long_lw) = compute_toast_content_layout(600.0, 200.0);
        assert_eq!(t_long_ix, TOAST_SIDE_PAD_PX);
        assert_eq!(t_long_lw, TOAST_MAX_TEXT_W_PX);

        // Master Map hint places CompassGo immediately to the LEFT of the hint text.
        let (m_ix, m_lx, m_lw) = compute_map_hint_layout(340.0);
        assert!(m_ix < m_lx);
        assert_eq!(m_lx - (m_ix + MAP_HINT_ICON_PX), MAP_HINT_ICON_GAP_PX);
        assert!(m_ix >= MAP_HINT_BAND_LEFT_PX && m_lx + m_lw <= MAP_HINT_BAND_RIGHT_PX);

        // Legend left column leaves 7 px breathing room before div_x (+4 px over prior 3 px)
        // while keeping right column roomy and outer card clear of Clock Tower and Marina.
        let left_lbl_end = LEGEND_DIV_X_PX - LEGEND_LEFT_DIV_GAP_PX;
        assert!(LEGEND_DIV_X_PX - left_lbl_end >= 7.0);
        assert!(left_lbl_end - LEGEND_LEFT_TEXT_X_PX >= 95.0);
        let legend_w = LEGEND_RECT_PX[2] - LEGEND_RECT_PX[0];
        let right_w = legend_w - (LEGEND_DIV_X_PX + 7.0) - 6.0;
        assert!(right_w >= 92.0, "expected roomy legend right column, got {right_w}");
    }
}
