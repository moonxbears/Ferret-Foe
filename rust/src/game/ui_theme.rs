//! Canonical tactile candy-coated toy-box UI theme tokens, `PuffyPalette` definitions,
//! rounded `Fredoka` font loaders, typography scale, radii, and Godot `StyleBox` / `Label` /
//! `Button` constructors shared by every Frizzy Foe UI surface (`hud`, `activity_journal`,
//! `wardrobe`, `controls_menu`, `debug::overlay`, and the storybook Master Map atlas).
//!
//! Pure color/geometry/typography constants and helper math are Godot-free and unit-tested under
//! `cargo test`; Godot constructors live cleanly alongside them as thin builders so zero ad-hoc
//! duplicate style helpers exist across UI modules.

use crate::game::ui_art::{
    PuffyPalette, PuffyShape, StickerIcon, make_milky_tray_stylebox, make_puffy_stylebox,
    make_puffy_stylebox_margins, make_sticker_icon_rect, make_sticker_texture,
};
use godot::builtin::{Color, Side, Variant, Vector2};
use godot::classes::canvas_item::ClipChildrenMode;
use godot::classes::control::{FocusMode, MouseFilter};
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{
    Button, ColorRect, Control, Font, Label, Panel, ResourceLoader, ScrollContainer, StyleBox,
    StyleBoxFlat, TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::obj::{Inherits, NewAlloc as _, NewGd as _, Singleton as _};
use godot::prelude::Gd;
use std::cell::RefCell;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Base Viewport & Font Asset Paths
// ---------------------------------------------------------------------------

/// Canonical base viewport width matching `godot/project.godot` (`canvas_items` / `expand`).
pub const BASE_VIEWPORT_W_PX: f32 = 1280.0;
/// Canonical base viewport height matching `godot/project.godot` (`canvas_items` / `expand`).
pub const BASE_VIEWPORT_H_PX: f32 = 720.0;

/// Bundled rounded bold display font for numerals, titles, keycaps, and action labels.
pub const FONT_BOLD_PATH: &str = "res://assets/fonts/Fredoka-Bold.ttf";
/// Bundled rounded semibold font for body text, descriptions, and secondary counters.
pub const FONT_SEMIBOLD_PATH: &str = "res://assets/fonts/Fredoka-SemiBold.ttf";

// ---------------------------------------------------------------------------
// Color Helpers
// ---------------------------------------------------------------------------

/// Converts a `0xRRGGBB` sRGB hex literal into normalized `[r, g, b]` floats (`0.0..=1.0`).
#[inline]
pub const fn rgb_hex(hex: u32) -> [f32; 3] {
    let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
    let b = (hex & 0xFF) as f32 / 255.0;
    [r, g, b]
}

/// Converts normalized `[r, g, b]` floats to an opaque Godot [`Color`].
#[inline]
pub fn rgb(c: [f32; 3]) -> Color {
    Color::from_rgb(c[0], c[1], c[2])
}

/// Converts normalized `[r, g, b]` floats plus alpha `a` to a Godot [`Color`].
#[inline]
pub fn rgba(c: [f32; 3], a: f32) -> Color {
    Color::from_rgba(c[0], c[1], c[2], a)
}

/// Converts normalized `[r, g, b]` floats plus alpha `a` to an RGBA8 byte array (e.g. sparklines).
#[inline]
pub fn rgba8(c: [f32; 3], a: f32) -> [u8; 4] {
    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [to_u8(c[0]), to_u8(c[1]), to_u8(c[2]), to_u8(a)]
}

/// Scales an `[r, g, b]` tint by `factor` (clamped to `0.0..=1.0`).
#[inline]
pub fn tint_rgb(c: [f32; 3], factor: f32) -> [f32; 3] {
    [
        (c[0] * factor).clamp(0.0, 1.0),
        (c[1] * factor).clamp(0.0, 1.0),
        (c[2] * factor).clamp(0.0, 1.0),
    ]
}

/// Computes WCAG relative luminance of an sRGB `[r, g, b]` triplet (`0.0..=1.0`).
#[cfg(test)]
fn relative_luminance(c: [f32; 3]) -> f32 {
    let lin = |ch: f32| {
        if ch <= 0.04045 {
            ch / 12.92
        } else {
            ((ch + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// Computes WCAG contrast ratio between two sRGB `[r, g, b]` colors (`1.0..=21.0`).
#[cfg(test)]
fn contrast_ratio(a: [f32; 3], b: [f32; 3]) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

// ---------------------------------------------------------------------------
// Toy-Box Warm Cream, Milky-White & Espresso Ink Palette
// ---------------------------------------------------------------------------

/// Translucent milky-white container tint (`#FFFDF9`).
pub const MILKY_TRAY_RGB: [f32; 3] = rgb_hex(0xFFFDF9);
/// Bright ivory highlight top stop (`#FFFDF6`).
pub const CREAM_TOP_RGB: [f32; 3] = rgb_hex(0xFFFDF6);
/// Warm cream/ivory primary neutral surface (`#FAF3E3`).
pub const CREAM_BASE_RGB: [f32; 3] = rgb_hex(0xFAF3E3);
/// Soft butter-cream lower gradient stop (`#EFE3C8`).
pub const CREAM_BOT_RGB: [f32; 3] = rgb_hex(0xEFE3C8);
/// Molded caramel-cream bottom lip (`#D1BC97`).
pub const CREAM_LIP_RGB: [f32; 3] = rgb_hex(0xD1BC97);
/// Soft warm modal card surface (`#FFFBF0`).
pub const CARD_SURFACE_RGB: [f32; 3] = rgb_hex(0xFFFBF0);
/// Clean bright inner panel surface (`#FFFFFF`).
pub const CARD_INNER_RGB: [f32; 3] = rgb_hex(0xFFFFFF);
/// Inset well/track surface for progress bars & empty slots (`#EFE6D3`).
pub const CARD_WELL_RGB: [f32; 3] = rgb_hex(0xEFE6D3);
/// Warm caramel rim/border for neutral cards & tracks (`#C9AC82`).
pub const CARAMEL_BORDER_RGB: [f32; 3] = rgb_hex(0xC9AC82);
/// Warm soft drop-shadow brown (`#5C3418`).
pub const WARM_SHADOW_RGB: [f32; 3] = rgb_hex(0x5C3418);
/// Warm dark-amber text outline for bright candy pills (`#6E3E16`).
pub const WARM_OUTLINE_RGB: [f32; 3] = rgb_hex(0x6E3E16);
/// Dark espresso-brown primary ink for cream/ivory surfaces (`#4A2C1A`).
pub const ESPRESSO_INK_RGB: [f32; 3] = rgb_hex(0x4A2C1A);
/// Muted cocoa-brown secondary/caption ink on cream surfaces (`#7A583E`).
pub const COCOA_MUTED_RGB: [f32; 3] = rgb_hex(0x7A583E);
/// Soft daylight sky-slate scrim behind modal overlays (`#20344E`).
pub const MODAL_DIM_RGB: [f32; 3] = rgb_hex(0x20344E);
/// Disabled surface fill (`#EFECE4`).
pub const DISABLED_BG_RGB: [f32; 3] = rgb_hex(0xEFECE4);
/// Disabled muted cocoa text (`#8F8476`).
pub const DISABLED_FG_RGB: [f32; 3] = rgb_hex(0x8F8476);

/// Soft airy scrim alpha behind modals (`[J]`, `[I]`, `[M]`, `[K]`).
pub const MODAL_DIM_ALPHA: f32 = 0.56;
/// Standard milky-white HUD tray opacity (airy translucent glass frame over the 3D world).
pub const HUD_TRAY_ALPHA: f32 = 0.54;
/// Standard modal card opacity.
pub const MODAL_CARD_ALPHA: f32 = 0.98;
/// Standard `F3` frosted cream telemetry panel opacity.
pub const DEBUG_PANEL_ALPHA: f32 = 0.92;
/// Warm-brown drop-shadow alpha under bright candy numerals.
pub const LABEL_SHADOW_ALPHA: f32 = 0.45;

// ---------------------------------------------------------------------------
// Candy-Bright Semantic Accent Tokens
// ---------------------------------------------------------------------------

/// Golden yellow signature accent (`#F7BC28`).
pub const GOLD_RGB: [f32; 3] = rgb_hex(0xF7BC28);
/// Bright lemon-gold highlight (`#FFE866`).
pub const GOLD_BRIGHT_RGB: [f32; 3] = rgb_hex(0xFFE866);
/// Deep honey-amber text/border accent (`#A86206`).
pub const GOLD_INK_RGB: [f32; 3] = rgb_hex(0xA86206);
/// Warm butter-gold card backing (`#FFF3C2`).
pub const GOLD_BG_RGB: [f32; 3] = rgb_hex(0xFFF3C2);

/// Tangerine combo pop (`#FF7F24`).
pub const COMBO_ORANGE_RGB: [f32; 3] = rgb_hex(0xFF7F24);
/// Deep tangerine ink (`#B54206`).
pub const ORANGE_INK_RGB: [f32; 3] = rgb_hex(0xB54206);

/// Bright candy teal accent (`#1AB5BE`).
pub const CYAN_RGB: [f32; 3] = rgb_hex(0x1AB5BE);
/// Deep readable teal ink for cream cards (`#0B6F78`).
pub const TEAL_INK_RGB: [f32; 3] = rgb_hex(0x0B6F78);
/// Soft aqua-cream backing (`#DCF6F7`).
pub const CYAN_BG_RGB: [f32; 3] = rgb_hex(0xDCF6F7);

/// Candy lime-green accent (`#4FC427`).
pub const EMERALD_RGB: [f32; 3] = rgb_hex(0x4FC427);
/// Deep readable leaf-green ink for cream cards (`#23730C`).
pub const LIME_INK_RGB: [f32; 3] = rgb_hex(0x23730C);
/// Soft mint-cream backing for completed/equipped cards (`#E5F8DA`).
pub const EMERALD_BG_RGB: [f32; 3] = rgb_hex(0xE5F8DA);

/// Berry-pink danger/close/attack accent (`#EC427E`).
pub const DANGER_RGB: [f32; 3] = rgb_hex(0xEC427E);
/// Deep readable berry ink for cream cards (`#A8184B`).
pub const BERRY_INK_RGB: [f32; 3] = rgb_hex(0xA8184B);
/// Soft rose-cream backing (`#FCE3EC`).
pub const DANGER_BG_RGB: [f32; 3] = rgb_hex(0xFCE3EC);

/// Saturated red map/minimap player pin (`#F53038`).
pub const PLAYER_PIN_RGB: [f32; 3] = rgb_hex(0xF53038);

/// Warm amber warning accent (`#F59E0B`).
pub const WARN_RGB: [f32; 3] = rgb_hex(0xF59E0B);
/// Deep amber warning ink (`#9E5404`).
pub const WARN_INK_RGB: [f32; 3] = rgb_hex(0x9E5404);
/// Soft warm-amber warning backing (`#FEF0CF`).
pub const WARN_BG_RGB: [f32; 3] = rgb_hex(0xFEF0CF);

/// Soft candy purple for Ragdoll (Q), Gadgets, and Replay (`#9452EA`).
pub const VIOLET_RGB: [f32; 3] = rgb_hex(0x9452EA);
/// Deep readable purple ink for cream cards (`#5923A3`).
pub const PURPLE_INK_RGB: [f32; 3] = rgb_hex(0x5923A3);
/// Soft lavender-cream backing (`#F1E6FF`).
pub const VIOLET_BG_RGB: [f32; 3] = rgb_hex(0xF1E6FF);

/// Bright magenta GPU telemetry accent (`#D6339D`).
pub const GPU_MAGENTA_RGB: [f32; 3] = rgb_hex(0xD6339D);
/// Medal bronze accent (`#C97834`).
pub const MEDAL_BRONZE_RGB: [f32; 3] = rgb_hex(0xC97834);
/// Soft bronze backing (`#FBE8D6`).
pub const MEDAL_BRONZE_BG_RGB: [f32; 3] = rgb_hex(0xFBE8D6);
/// Medal silver accent (`#7F96B0`).
pub const MEDAL_SILVER_RGB: [f32; 3] = rgb_hex(0x7F96B0);
/// Soft silver backing (`#E8EEF5`).
pub const MEDAL_SILVER_BG_RGB: [f32; 3] = rgb_hex(0xE8EEF5);

// ---------------------------------------------------------------------------
// Canonical `PuffyPalette` Presets for 3D Molded Vinyl Surfaces
// ---------------------------------------------------------------------------

pub const PALETTE_GOLD: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFE866),
    mid: rgb_hex(0xF7BC28),
    bot: rgb_hex(0xE09614),
    lip: rgb_hex(0xB86D09),
    rim: rgb_hex(0x8C510B),
};

/// Bright sunny hover variant for active golden tabs and pills.
pub const PALETTE_GOLD_HOVER: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFF28A),
    mid: rgb_hex(0xFFD040),
    bot: rgb_hex(0xEDA41C),
    lip: PALETTE_GOLD.lip,
    rim: PALETTE_GOLD.rim,
};

pub const PALETTE_COMBO: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFB347),
    mid: rgb_hex(0xFF7F24),
    bot: rgb_hex(0xE65812),
    lip: rgb_hex(0xB83B08),
    rim: rgb_hex(0x872C09),
};

pub const PALETTE_LIME: PuffyPalette = PuffyPalette {
    top: rgb_hex(0x84E648),
    mid: rgb_hex(0x4FC427),
    bot: rgb_hex(0x329E15),
    lip: rgb_hex(0x21730B),
    rim: rgb_hex(0x1B570B),
};

pub const PALETTE_TEAL: PuffyPalette = PuffyPalette {
    top: rgb_hex(0x45DCE0),
    mid: rgb_hex(0x1AB5BE),
    bot: rgb_hex(0x0F8C96),
    lip: rgb_hex(0x09656E),
    rim: rgb_hex(0x0B4F57),
};

pub const PALETTE_ORANGE: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFB347),
    mid: rgb_hex(0xF57E20),
    bot: rgb_hex(0xD45A0E),
    lip: rgb_hex(0xA33F06),
    rim: rgb_hex(0x7C3209),
};

pub const PALETTE_BERRY: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFF70A2),
    mid: rgb_hex(0xEC427E),
    bot: rgb_hex(0xC7225D),
    lip: rgb_hex(0x961443),
    rim: rgb_hex(0x731438),
};

pub const PALETTE_PURPLE: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xBE82FF),
    mid: rgb_hex(0x9452EA),
    bot: rgb_hex(0x7030C7),
    lip: rgb_hex(0x501B99),
    rim: rgb_hex(0x3D1775),
};

pub const PALETTE_CREAM: PuffyPalette = PuffyPalette {
    top: CREAM_TOP_RGB,
    mid: CREAM_BASE_RGB,
    bot: rgb_hex(0xECD9B8),
    lip: rgb_hex(0xBD9D6E),
    rim: rgb_hex(0x9C7C50),
};

/// Crisp bright ivory card palette for scrollable rows so they pop cleanly inside warm recessed wells.
pub const PALETTE_CARD_IVORY: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFFFFF),
    mid: rgb_hex(0xFFFDF6),
    bot: rgb_hex(0xF6EFE0),
    lip: rgb_hex(0xDECAA6),
    rim: rgb_hex(0xBFA47A),
};

/// Slightly softer, airier cream frame backing for modal boards so inner cards pop cleanly.
pub const PALETTE_MODAL_BOARD: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFFDF8),
    mid: rgb_hex(0xF8F0DF),
    bot: rgb_hex(0xECE0C7),
    lip: rgb_hex(0xC6AE87),
    rim: rgb_hex(0xAF9268),
};

pub const PALETTE_CREAM_HOVER: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFFFFF),
    mid: rgb_hex(0xFFF8E5),
    bot: rgb_hex(0xF7E8C3),
    lip: rgb_hex(0xD9B675),
    rim: rgb_hex(0xC49849),
};

pub const PALETTE_MINT_CARD: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xF0FDE8),
    mid: rgb_hex(0xE2F9D4),
    bot: rgb_hex(0xCDEFB9),
    lip: rgb_hex(0x8FD468),
    rim: rgb_hex(0x579E32),
};

pub const PALETTE_GOLD_CARD: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFF9D9),
    mid: rgb_hex(0xFFF0B0),
    bot: rgb_hex(0xFDE078),
    lip: rgb_hex(0xE0A622),
    rim: rgb_hex(0xC47C12),
};

/// Gentle sunlit sage-cream backing for equipped Wardrobe loadout slots (harmonizes with HUD gold/cream).
pub const PALETTE_SAGE_SLOT: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xF5FAF0),
    mid: rgb_hex(0xE6F0DA),
    bot: rgb_hex(0xD3E2C1),
    lip: rgb_hex(0x9BB384),
    rim: rgb_hex(0x7C9464),
};

/// Warm butter-ivory card backing for Journal summary cards so they harmonize warmly with rows below.
pub const PALETTE_WARM_CARD: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xFFF8E6),
    mid: rgb_hex(0xF8EBD0),
    bot: rgb_hex(0xEED7AA),
    lip: rgb_hex(0xC4A060),
    rim: rgb_hex(0xA48144),
};

pub const PALETTE_DISABLED: PuffyPalette = PuffyPalette {
    top: rgb_hex(0xEFECE4),
    mid: rgb_hex(0xE3DED3),
    bot: rgb_hex(0xD4CEC1),
    lip: rgb_hex(0xBDB6A7),
    rim: rgb_hex(0x9E9789),
};

// ---------------------------------------------------------------------------
// Storybook Map Palette (Master Map Overlay)
// ---------------------------------------------------------------------------

/// Warm storybook cream card surface (`#FAF3E3`).
pub const ATLAS_PARCHMENT_RGB: [f32; 3] = rgb_hex(0xFAF3E3);
/// Soft cream highlight used in compass rose & scale bar segments (`#FFFDF6`).
pub const ATLAS_CREAM_RGB: [f32; 3] = rgb_hex(0xFFFDF6);
/// Deep espresso ink for map titles, compass points, and legend text (`#4A2C1A`).
pub const ATLAS_INK_RGB: [f32; 3] = ESPRESSO_INK_RGB;
/// Muted cocoa ink for captions and secondary compass points (`#7A583E`).
pub const ATLAS_MUTED_INK_RGB: [f32; 3] = COCOA_MUTED_RGB;
/// Warm caramel-brown border framing the map cards (`#9C7850`).
pub const ATLAS_BORDER_RGB: [f32; 3] = rgb_hex(0x9C7850);
/// Atlas cartography line colors.
pub const ATLAS_HIGHWAY_CASING_RGB: [f32; 3] = rgb_hex(0x6E4221);
pub const ATLAS_HIGHWAY_FILL_RGB: [f32; 3] = rgb_hex(0xED9940);
pub const ATLAS_ROAD_CASING_RGB: [f32; 3] = rgb_hex(0x7D7870);
pub const ATLAS_ROAD_FILL_RGB: [f32; 3] = rgb_hex(0xE3DED4);
pub const ATLAS_RAIL_RGB: [f32; 3] = rgb_hex(0x4A3A3A);
pub const ATLAS_BOUNDARY_RGB: [f32; 3] = rgb_hex(0xA65C3E);
pub const ATLAS_RIVER_BANK_RGB: [f32; 3] = rgb_hex(0x4A809E);
pub const ATLAS_RIVER_FILL_RGB: [f32; 3] = rgb_hex(0x8AC7E6);

// ---------------------------------------------------------------------------
// Typography Scale (pixels at 1280×720 base viewport)
// ---------------------------------------------------------------------------

pub const FONT_TINY_PX: i32 = 8;
pub const FONT_BADGE_PX: i32 = 9;
pub const FONT_CAPTION_PX: i32 = 10;
pub const FONT_SMALL_PX: i32 = 11;
pub const FONT_BODY_PX: i32 = 12;
pub const FONT_SUBHEAD_PX: i32 = 13;
pub const FONT_BUTTON_PX: i32 = 14;
pub const FONT_EMPHASIS_PX: i32 = 15;
pub const FONT_TITLE_SM_PX: i32 = 16;
pub const FONT_TITLE_MD_PX: i32 = 18;
pub const FONT_TITLE_LG_PX: i32 = 20;
pub const FONT_TITLE_XL_PX: i32 = 22;
pub const FONT_COMBO_PX: i32 = 24;
pub const FONT_HERO_PX: i32 = 30;

// ---------------------------------------------------------------------------
// Corner Radii, Border Widths & Shadows
// ---------------------------------------------------------------------------

pub const RADIUS_PIN_PX: i32 = 6;
pub const RADIUS_BADGE_PX: i32 = 8;
pub const RADIUS_SLOT_PX: i32 = 10;
pub const RADIUS_BTN_PX: i32 = 12;
pub const RADIUS_CARD_PX: i32 = 14;
pub const RADIUS_HUD_SM_PX: i32 = 16;
pub const RADIUS_MODAL_PX: i32 = 22;
pub const RADIUS_TOAST_PX: i32 = 24;

pub const BORDER_HAIRLINE_PX: i32 = 1;
pub const BORDER_STANDARD_PX: i32 = 2;
pub const BORDER_FOCUS_PX: i32 = 3;
pub const BORDER_MODAL_PX: i32 = 3;

pub const HUD_PILL_PAD_PX: f32 = 10.0;
pub const DEBUG_PANEL_PAD_PX: f32 = 10.0;
pub const MODAL_SHADOW_SIZE_PX: i32 = 18;
pub const MODAL_SHADOW_OFFSET_Y_PX: f32 = 6.0;
pub const MODAL_SHADOW_ALPHA: f32 = 0.30;

/// Canonical child node name used by [`attach_button_icon`] on `Button` controls.
pub const BUTTON_ICON_NODE_NAME: &str = "AttachedStickerIcon";
/// Default horizontal gap between an attached button icon and its label text.
pub const BUTTON_ICON_GAP_PX: f32 = 6.0;
/// Default horizontal gap between an icon pill's sticker and its label text.
pub const ICON_PILL_GAP_PX: f32 = 6.0;
/// Default horizontal outer padding inside [`make_icon_pill`] and [`make_icon_header_row`].
pub const ICON_PILL_PAD_X_PX: f32 = 8.0;
const BUTTON_ICON_META_KEY: &str = "icon_left_margin_px";
const BUTTON_STYLE_STATES: [&str; 6] = [
    "normal",
    "hover",
    "pressed",
    "focus",
    "disabled",
    "hover_pressed",
];

// ---------------------------------------------------------------------------
// Canonical Font Loaders, Theme Cache & Label Builders
// ---------------------------------------------------------------------------

#[inline]
fn f32_theme_key(v: f32) -> u32 {
    if !v.is_finite() || v == 0.0 {
        0
    } else {
        v.to_bits()
    }
}

#[derive(Default)]
struct UiThemeCache {
    font_bold: Option<Gd<Font>>,
    font_semibold: Option<Gd<Font>>,
    common_button_styles: HashMap<u32, CommonButtonStyles>,
}

impl UiThemeCache {
    fn clear(&mut self) {
        self.font_bold = None;
        self.font_semibold = None;
        self.common_button_styles.clear();
    }
}

thread_local! {
    static UI_THEME_CACHE: RefCell<UiThemeCache> = RefCell::new(UiThemeCache::default());
}

/// Clears all thread-local cached UI fonts and `CommonButtonStyles` bundles.
///
/// Safe to invoke during scene teardown so cached `RefCounted` resources drop cleanly before
/// Godot exits; any live UI `Control` nodes retain their own engine reference counts.
pub fn clear_ui_theme_cache() {
    if UI_THEME_CACHE
        .try_with(|cache| {
            if let Ok(mut guard) = cache.try_borrow_mut() {
                guard.clear();
            }
        })
        .is_err()
    {
        // Thread-local storage is already tearing down at process exit.
    }
}

/// Computes the next vertical scroll offset in pixels for a `ScrollContainer`, guarding against
/// non-finite `scroll_y` values and `i32` addition overflow in debug/dev builds.
#[inline]
pub fn step_scroll_offset_px(
    current_px: i32,
    scroll_y: f32,
    px_per_tick: f32,
    max_scroll_px: Option<f32>,
) -> i32 {
    let base = current_px.max(0);
    if !scroll_y.is_finite() || !px_per_tick.is_finite() || scroll_y.abs() <= 0.01 {
        return base;
    }
    const MAX_SCROLL_INPUT: f32 = 100.0;
    const MAX_DELTA_PX: f32 = 10_000.0;
    let clamped_input = scroll_y.clamp(-MAX_SCROLL_INPUT, MAX_SCROLL_INPUT);
    let delta_px = (clamped_input * px_per_tick)
        .clamp(-MAX_DELTA_PX, MAX_DELTA_PX)
        .round() as i32;
    let raw_next = base.saturating_add(delta_px).max(0);
    if let Some(max_px) = max_scroll_px
        && max_px.is_finite()
    {
        let max_i32 = max_px.clamp(0.0, i32::MAX as f32).round() as i32;
        raw_next.min(max_i32)
    } else {
        raw_next
    }
}

/// Pure-Rust calculation for the left content margin needed so a `Button`'s text never collides
/// with an attached sticker icon (`left_pad_px + icon_px + gap_px`, guarding non-finite/negative values).
#[inline]
pub fn compute_button_icon_margin_px(icon_px: f32, left_pad_px: f32, gap_px: f32) -> f32 {
    let safe = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
    safe(left_pad_px) + safe(icon_px) + safe(gap_px)
}

/// Pure-Rust calculation for a visual meter bar fill width in pixels (`ratio` clamped to `0.0..=1.0`,
/// guarding non-finite or negative inputs).
#[inline]
pub fn compute_value_bar_width_px(track_w_px: f32, ratio: f32) -> f32 {
    if !track_w_px.is_finite() || !ratio.is_finite() {
        return 0.0;
    }
    track_w_px.max(0.0) * ratio.clamp(0.0, 1.0)
}

/// Loads the bundled rounded `Fredoka-Bold.ttf` display font (cached on main thread; `None` on failure).
pub fn load_ui_font_bold() -> Option<Gd<Font>> {
    if let Some(cached) = UI_THEME_CACHE.with(|cache| {
        cache
            .borrow()
            .font_bold
            .as_ref()
            .filter(|f| f.is_instance_valid())
            .cloned()
    }) {
        return Some(cached);
    }
    let loaded = ResourceLoader::singleton()
        .load(FONT_BOLD_PATH)
        .and_then(|r| r.try_cast::<Font>().ok())?;
    UI_THEME_CACHE.with(|cache| {
        cache.borrow_mut().font_bold = Some(loaded.clone());
    });
    Some(loaded)
}

/// Loads the bundled rounded `Fredoka-SemiBold.ttf` UI font (cached on main thread; `None` on failure).
pub fn load_ui_font_semibold() -> Option<Gd<Font>> {
    if let Some(cached) = UI_THEME_CACHE.with(|cache| {
        cache
            .borrow()
            .font_semibold
            .as_ref()
            .filter(|f| f.is_instance_valid())
            .cloned()
    }) {
        return Some(cached);
    }
    let loaded = ResourceLoader::singleton()
        .load(FONT_SEMIBOLD_PATH)
        .and_then(|r| r.try_cast::<Font>().ok())?;
    UI_THEME_CACHE.with(|cache| {
        cache.borrow_mut().font_semibold = Some(loaded.clone());
    });
    Some(loaded)
}

fn apply_font_if_available(l: &mut Gd<Label>, bold: bool) {
    let font = if bold {
        load_ui_font_bold()
    } else {
        load_ui_font_semibold()
    };
    if let Some(f) = font {
        l.add_theme_font_override("font", &f);
    }
}

/// Creates a thick bubbly rounded label for bright candy pills (white text + warm-brown outline & shadow).
pub fn make_bright_label(text: &str, font_size: i32, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_mouse_filter(MouseFilter::IGNORE);
    apply_font_if_available(&mut l, true);
    l.add_theme_font_size_override("font_size", font_size);
    l.add_theme_color_override("font_color", color);
    let outline_sz = if font_size >= 24 {
        4
    } else if font_size >= 16 {
        3
    } else {
        2
    };
    l.add_theme_color_override("font_outline_color", rgb(WARM_OUTLINE_RGB));
    l.add_theme_constant_override("outline_size", outline_sz);
    l.add_theme_color_override("font_shadow_color", rgba(WARM_SHADOW_RGB, LABEL_SHADOW_ALPHA));
    l.add_theme_constant_override("shadow_offset_x", 1);
    l.add_theme_constant_override("shadow_offset_y", 2);
    l
}

/// Creates a clean rounded espresso/cocoa label for warm cream/ivory surfaces (no dark shadow).
pub fn make_cream_label(text: &str, font_size: i32, color: Color, bold: bool) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_mouse_filter(MouseFilter::IGNORE);
    apply_font_if_available(&mut l, bold);
    l.add_theme_font_size_override("font_size", font_size);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_shadow_color", Color::from_rgba(0.0, 0.0, 0.0, 0.0));
    l
}

/// Canonical default UI label (rounded semibold ink on cream/milky surfaces).
#[inline]
pub fn make_label(text: &str, font_size: i32, color: Color) -> Gd<Label> {
    make_cream_label(text, font_size, color, false)
}

/// Canonical bold UI label for headers, keycaps, badges, and counters on cream/ivory surfaces.
#[inline]
pub fn make_bold_label(text: &str, font_size: i32, color: Color) -> Gd<Label> {
    make_cream_label(text, font_size, color, true)
}

/// Creates a storybook map label (warm espresso/cocoa ink, zero drop shadow).
#[inline]
pub fn make_atlas_label(text: &str, font_size: i32, color: Color) -> Gd<Label> {
    make_cream_label(text, font_size, color, true)
}

// ---------------------------------------------------------------------------
// Canonical Godot `StyleBox`, `Panel` & `Button` Constructors
// ---------------------------------------------------------------------------

/// Creates a rounded flat `StyleBoxFlat` with uniform border width, corner radius, and padding.
pub fn make_box_style(
    bg: Color,
    border: Color,
    border_w: i32,
    radius: i32,
    pad: f32,
) -> Gd<StyleBoxFlat> {
    let mut sb = StyleBoxFlat::new_gd();
    sb.set_bg_color(bg);
    sb.set_border_color(border);
    sb.set_border_width_all(border_w);
    sb.set_corner_radius_all(radius);
    sb.set_content_margin_all(pad);
    sb
}

/// Creates a warm sunlit butter-cream header ribbon anchoring full-screen modal title bars.
pub fn make_modal_header_style() -> Gd<StyleBoxFlat> {
    let mut sb = StyleBoxFlat::new_gd();
    sb.set_bg_color(rgb(rgb_hex(0xFFF6DF)));
    sb.set_border_color(rgb(rgb_hex(0xE6D3B0)));
    sb.set_border_width_all(0);
    sb.set_border_width(godot::builtin::Side::BOTTOM, 2);
    sb.set_corner_radius(godot::builtin::Corner::TOP_LEFT, 20);
    sb.set_corner_radius(godot::builtin::Corner::TOP_RIGHT, 20);
    sb.set_corner_radius(godot::builtin::Corner::BOTTOM_LEFT, 0);
    sb.set_corner_radius(godot::builtin::Corner::BOTTOM_RIGHT, 0);
    sb.set_content_margin_all(0.0);
    sb
}

/// Attaches the canonical butter-cream modal header ribbon inside `card` (`4 px` inset from edges).
pub fn add_modal_header_ribbon(card: &mut Gd<Panel>, card_w_px: f32, height_px: f32) {
    let mut ribbon = Panel::new_alloc();
    ribbon.set_mouse_filter(MouseFilter::IGNORE);
    ribbon.set_position(Vector2::new(4.0, 4.0));
    ribbon.set_size(Vector2::new(card_w_px - 8.0, height_px));
    ribbon.add_theme_stylebox_override("panel", &make_modal_header_style());
    card.add_child(&ribbon);
}

/// Creates a rounded flat `StyleBoxFlat` with a soft warm brown drop shadow (Master Map & `F3` cards).
pub fn make_cartouche_style(
    bg: Color,
    border: Color,
    border_w: i32,
    radius: i32,
    shadow_px: i32,
) -> Gd<StyleBoxFlat> {
    let mut sb = make_box_style(bg, border, border_w, radius, 0.0);
    sb.set_shadow_color(rgba(WARM_SHADOW_RGB, 0.24));
    sb.set_shadow_size(shadow_px);
    sb.set_shadow_offset(Vector2::new(0.0, 3.0));
    sb
}

/// Creates a hollow outline `StyleBoxFlat` (`draw_center = false`) for viewport/frame borders.
pub fn make_outline_style(border: Color, border_w: i32, radius: i32) -> Gd<StyleBoxFlat> {
    let mut sb = make_box_style(rgba(CREAM_BASE_RGB, 0.0), border, border_w, radius, 0.0);
    sb.set_draw_center(false);
    sb
}

/// Creates a puffy candy-coated HUD pill `StyleBox`.
#[inline]
pub fn make_hud_pill_style(pal: PuffyPalette, pad: f32) -> Gd<StyleBox> {
    make_puffy_stylebox(pal, PuffyShape::CompactPill, pad)
}

/// Creates a crisp, non-squished mini rounded pill `StyleBox` for compact 18–22 px badges
/// (ability keycaps like `Space`/`C`/`E`/`F`/`Q` and dock number tags `1`–`7`).
pub fn make_mini_badge_style(pal: PuffyPalette) -> Gd<StyleBox> {
    let mut sb = StyleBoxFlat::new_gd();
    sb.set_bg_color(rgb(pal.top));
    sb.set_border_color(Color::from_rgb(
        pal.lip[0] * 0.55 + pal.rim[0] * 0.45,
        pal.lip[1] * 0.55 + pal.rim[1] * 0.45,
        pal.lip[2] * 0.55 + pal.rim[2] * 0.45,
    ));
    sb.set_border_width_all(BORDER_HAIRLINE_PX);
    sb.set_border_width(godot::builtin::Side::BOTTOM, 2);
    sb.set_corner_radius_all(8);
    sb.set_content_margin_all(0.0);
    sb.set_shadow_color(rgba(WARM_SHADOW_RGB, 0.34));
    sb.set_shadow_size(4);
    sb.set_shadow_offset(Vector2::new(0.0, 2.0));
    sb.upcast()
}

/// Creates the canonical milky-white frosted rounded modal board `StyleBox`.
pub fn make_modal_board_style() -> Gd<StyleBox> {
    make_puffy_stylebox(PALETTE_MODAL_BOARD, PuffyShape::ModalBoard, 0.0)
}

/// Creates a centered flat modal card `StyleBoxFlat` with soft warm drop shadow.
pub fn make_modal_card_style(bg: Color, border: Color, radius: i32) -> Gd<StyleBoxFlat> {
    let mut sb = make_box_style(bg, border, BORDER_MODAL_PX, radius, 0.0);
    sb.set_shadow_color(rgba(WARM_SHADOW_RGB, MODAL_SHADOW_ALPHA));
    sb.set_shadow_size(MODAL_SHADOW_SIZE_PX);
    sb.set_shadow_offset(Vector2::new(0.0, MODAL_SHADOW_OFFSET_Y_PX));
    sb
}

/// Creates a bright warm-gold keyboard/gamepad focus ring `StyleBoxFlat`.
pub fn make_focus_style(bg: Color, radius: i32, pad: f32) -> Gd<StyleBoxFlat> {
    let mut sb = make_box_style(bg, rgb(GOLD_RGB), BORDER_FOCUS_PX, radius, pad);
    sb.set_shadow_color(rgba(GOLD_BRIGHT_RGB, 0.58));
    sb.set_shadow_size(8);
    sb
}

/// Creates a hollow glowing gold focus ring (`draw_center = false`) so glossy active tabs,
/// close buttons, and map pins retain their filled candy gradient when focused.
pub fn make_outline_focus_style(border: Color, radius: i32, pad: f32) -> Gd<StyleBoxFlat> {
    let mut sb = make_box_style(rgba(GOLD_BG_RGB, 0.0), border, BORDER_FOCUS_PX, radius, pad);
    sb.set_draw_center(false);
    sb.set_shadow_color(rgba(GOLD_BRIGHT_RGB, 0.62));
    sb.set_shadow_size(8);
    sb
}

/// Creates a puffy disabled button `StyleBox` safe for slim pill buttons.
pub fn make_disabled_style(pad: f32) -> Gd<StyleBox> {
    make_puffy_stylebox(PALETTE_DISABLED, PuffyShape::SlimPill, pad)
}

/// Soft warm recessed inner tray behind scrollable modal grids and binding lists.
pub fn make_recessed_well_style() -> Gd<StyleBoxFlat> {
    make_box_style(
        rgb(rgb_hex(0xF2E8D3)),
        rgb(rgb_hex(0xDFCCA8)),
        BORDER_HAIRLINE_PX,
        RADIUS_CARD_PX,
        0.0,
    )
}

/// Styles a `ScrollContainer`'s vertical scrollbar to match the warm toy-box cream/gold palette.
pub fn style_toybox_scrollbar(scroll: &mut Gd<ScrollContainer>) {
    let Some(mut bar) = scroll.get_v_scroll_bar() else {
        return;
    };
    bar.set_custom_minimum_size(Vector2::new(10.0, 0.0));
    let trough = make_box_style(
        rgb(CARD_WELL_RGB),
        rgb(CARAMEL_BORDER_RGB),
        BORDER_HAIRLINE_PX,
        5,
        2.0,
    );
    let grabber = make_box_style(rgb(CREAM_LIP_RGB), rgb(CREAM_LIP_RGB), 0, 5, 0.0);
    let grabber_hi = make_box_style(rgb(GOLD_RGB), rgb(GOLD_RGB), 0, 5, 0.0);
    let grabber_press = make_box_style(rgb(COMBO_ORANGE_RGB), rgb(COMBO_ORANGE_RGB), 0, 5, 0.0);
    bar.add_theme_stylebox_override("scroll", &trough);
    bar.add_theme_stylebox_override("grabber", &grabber);
    bar.add_theme_stylebox_override("grabber_highlight", &grabber_hi);
    bar.add_theme_stylebox_override("grabber_pressed", &grabber_press);
}

/// Builds a rounded capsule progress bar track (`ClipChildrenMode::AND_DRAW`) with an inner fill rect.
pub fn make_progress_bar(
    pos: Vector2,
    size: Vector2,
    initial_color: Color,
) -> (Gd<Panel>, Gd<ColorRect>) {
    make_value_bar_fill(pos, size, 0.0, initial_color)
}

/// Builds a rounded candy-coated visual meter track (`ClipChildrenMode::AND_DRAW`) with an inner
/// fill rect pre-sized to `ratio` (`0.0..=1.0`) and a subtle top glossy highlight stripe.
pub fn make_value_bar_fill(
    pos: Vector2,
    size: Vector2,
    ratio: f32,
    fill_color: Color,
) -> (Gd<Panel>, Gd<ColorRect>) {
    let safe_w = if size.x.is_finite() {
        size.x.max(0.0)
    } else {
        0.0
    };
    let safe_h = if size.y.is_finite() {
        size.y.max(0.0)
    } else {
        0.0
    };
    let radius = (safe_h * 0.5).round() as i32;
    let mut track = Panel::new_alloc();
    track.set_mouse_filter(MouseFilter::IGNORE);
    track.set_position(pos);
    track.set_size(Vector2::new(safe_w, safe_h));
    track.set_clip_children_mode(ClipChildrenMode::AND_DRAW);
    track.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgb(rgb_hex(0xE3D4B8)),
            rgb(CARAMEL_BORDER_RGB),
            BORDER_HAIRLINE_PX,
            radius,
            0.0,
        ),
    );
    let mut fill = ColorRect::new_alloc();
    fill.set_mouse_filter(MouseFilter::IGNORE);
    fill.set_color(fill_color);
    fill.set_position(Vector2::ZERO);
    fill.set_size(Vector2::new(compute_value_bar_width_px(safe_w, ratio), safe_h));

    // Soft glossy top sheen across the filled segment for a molded candy-meter finish.
    let sheen_h = (safe_h * 0.34).clamp(1.0, 5.0);
    let mut sheen = ColorRect::new_alloc();
    sheen.set_mouse_filter(MouseFilter::IGNORE);
    sheen.set_color(rgba([1.0, 1.0, 1.0], 0.34));
    sheen.set_anchor(Side::LEFT, 0.0);
    sheen.set_anchor(Side::RIGHT, 1.0);
    sheen.set_anchor(Side::TOP, 0.0);
    sheen.set_anchor(Side::BOTTOM, 0.0);
    sheen.set_offset(Side::LEFT, 0.0);
    sheen.set_offset(Side::RIGHT, 0.0);
    sheen.set_offset(Side::TOP, 1.0);
    sheen.set_offset(Side::BOTTOM, 1.0 + sheen_h);
    fill.add_child(&sheen);

    track.add_child(&fill);
    (track, fill)
}

/// Updates an existing visual meter fill rect created by [`make_value_bar_fill`] or
/// [`make_progress_bar`], clamping `ratio` to `0.0..=1.0`.
#[inline]
pub fn set_value_bar_fill(
    fill: &mut Gd<ColorRect>,
    track_w_px: f32,
    ratio: f32,
    fill_color: Color,
) {
    let cur_h = fill.get_size().y;
    fill.set_color(fill_color);
    fill.set_size(Vector2::new(compute_value_bar_width_px(track_w_px, ratio), cur_h));
}

fn ensure_button_left_margin_px(btn: &mut Gd<Button>, min_left_px: f32) {
    for state in BUTTON_STYLE_STATES {
        if !btn.has_theme_stylebox_override(state) {
            continue;
        }
        let Some(sb) = btn.get_theme_stylebox(state) else {
            continue;
        };
        if sb.get_content_margin(Side::LEFT) >= min_left_px {
            continue;
        }
        // Duplicate before mutating so shared cached `StyleBox` instances never drift.
        let mut dup = sb.duplicate_resource();
        dup.set_content_margin(Side::LEFT, min_left_px);
        btn.add_theme_stylebox_override(state, &dup);
    }
}

/// Re-applies the stored left text margin on any `Button` that has an icon attached via
/// [`attach_button_icon`]. Called automatically by [`apply_button_styles`] and [`apply_tab_state`].
pub fn sync_button_icon_margins(btn: &mut Gd<Button>) {
    if !btn.has_meta(BUTTON_ICON_META_KEY) {
        return;
    }
    let meta = btn.get_meta(BUTTON_ICON_META_KEY);
    let Ok(margin_f64) = meta.try_to::<f64>() else {
        return;
    };
    let margin_px = margin_f64 as f32;
    if margin_px.is_finite() && margin_px > 0.0 {
        ensure_button_left_margin_px(btn, margin_px);
    }
}

/// Attaches (or updates in place) a crisp, mouse-ignored, aspect-centered [`StickerIcon`] child
/// inside `btn` while preserving `btn.get_text()` verbatim and preventing text overlap.
///
/// The icon anchors vertically at the button's midpoint so it stays aligned across resizes.
/// Calling this again on the same button reuses the existing child node and swaps its texture,
/// size, and left content margin without duplicating nodes or mutating shared cached `StyleBox`es.
pub fn attach_button_icon(
    btn: &mut Gd<Button>,
    icon: StickerIcon,
    icon_px: f32,
    left_pad_px: f32,
) -> Gd<TextureRect> {
    let safe_icon_px = if icon_px.is_finite() {
        icon_px.max(1.0)
    } else {
        16.0
    };
    let safe_left_px = if left_pad_px.is_finite() {
        left_pad_px.max(0.0)
    } else {
        0.0
    };
    let half = safe_icon_px * 0.5;
    let margin_px = compute_button_icon_margin_px(safe_icon_px, safe_left_px, BUTTON_ICON_GAP_PX);

    let mut rect = if let Some(existing) = btn
        .find_child_ex(BUTTON_ICON_NODE_NAME)
        .recursive(false)
        .owned(false)
        .done()
        .and_then(|n| n.try_cast::<TextureRect>().ok())
    {
        existing
    } else {
        let mut created = TextureRect::new_alloc();
        created.set_name(BUTTON_ICON_NODE_NAME);
        created.set_mouse_filter(MouseFilter::IGNORE);
        created.set_expand_mode(ExpandMode::IGNORE_SIZE);
        created.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
        btn.add_child(&created);
        created
    };

    rect.set_anchor(Side::LEFT, 0.0);
    rect.set_anchor(Side::RIGHT, 0.0);
    rect.set_anchor(Side::TOP, 0.5);
    rect.set_anchor(Side::BOTTOM, 0.5);
    rect.set_offset(Side::LEFT, safe_left_px);
    rect.set_offset(Side::RIGHT, safe_left_px + safe_icon_px);
    rect.set_offset(Side::TOP, -half);
    rect.set_offset(Side::BOTTOM, half);
    if let Some(tex) = make_sticker_texture(icon) {
        rect.set_texture(&tex);
    }

    btn.set_meta(BUTTON_ICON_META_KEY, &Variant::from(margin_px as f64));
    ensure_button_left_margin_px(btn, margin_px);
    rect
}

/// Swaps the [`StickerIcon`] texture on a button that already has an icon attached via
/// [`attach_button_icon`]. Returns `true` if the icon child existed and was updated.
pub fn update_button_icon(btn: &mut Gd<Button>, icon: StickerIcon) -> bool {
    let Some(mut rect) = btn
        .find_child_ex(BUTTON_ICON_NODE_NAME)
        .recursive(false)
        .owned(false)
        .done()
        .and_then(|n| n.try_cast::<TextureRect>().ok())
    else {
        return false;
    };
    if let Some(tex) = make_sticker_texture(icon) {
        rect.set_texture(&tex);
        true
    } else {
        false
    }
}

/// Removes an icon child previously attached via [`attach_button_icon`] and clears its metadata.
pub fn clear_button_icon(btn: &mut Gd<Button>) {
    if let Some(mut existing) = btn
        .find_child_ex(BUTTON_ICON_NODE_NAME)
        .recursive(false)
        .owned(false)
        .done()
    {
        btn.remove_child(&existing);
        existing.queue_free();
    }
    if btn.has_meta(BUTTON_ICON_META_KEY) {
        btn.remove_meta(BUTTON_ICON_META_KEY);
    }
}

/// Builds a puffy candy-coated pill badge displaying a [`StickerIcon`] and optional rounded text.
/// When `text` is empty, the sticker icon centers cleanly inside the pill.
#[allow(clippy::too_many_arguments)]
pub fn make_icon_pill(
    pos: Vector2,
    size: Vector2,
    icon: StickerIcon,
    icon_px: f32,
    text: &str,
    font_size: i32,
    pal: PuffyPalette,
    text_color: Color,
    warm_outline: bool,
) -> Gd<Panel> {
    let shape = if size.y <= 36.0 {
        PuffyShape::SlimPill
    } else {
        PuffyShape::CompactPill
    };
    let mut pill = make_styled_panel(pos, size, &make_puffy_stylebox(pal, shape, 0.0));
    let safe_icon = if icon_px.is_finite() {
        icon_px.max(1.0)
    } else {
        16.0
    };
    let iy = (size.y - safe_icon) * 0.5;
    if text.is_empty() {
        let ix = (size.x - safe_icon) * 0.5;
        let icon_rect = make_sticker_icon_rect(
            icon,
            Vector2::new(ix, iy),
            Vector2::new(safe_icon, safe_icon),
        );
        pill.add_child(&icon_rect);
        return pill;
    }

    let ix = ICON_PILL_PAD_X_PX;
    let icon_rect = make_sticker_icon_rect(
        icon,
        Vector2::new(ix, iy),
        Vector2::new(safe_icon, safe_icon),
    );
    pill.add_child(&icon_rect);

    let lx = ix + safe_icon + ICON_PILL_GAP_PX;
    let lw = (size.x - lx - ICON_PILL_PAD_X_PX).max(1.0);
    let mut label = if warm_outline {
        make_bright_label(text, font_size, text_color)
    } else {
        make_bold_label(text, font_size, text_color)
    };
    label.set_position(Vector2::new(lx, 0.0));
    label.set_size(Vector2::new(lw, size.y));
    label.set_vertical_alignment(VerticalAlignment::CENTER);
    label.set_horizontal_alignment(HorizontalAlignment::LEFT);
    label.set_clip_text(true);
    pill.add_child(&label);
    pill
}

/// Builds a mouse-ignored header row with a crisp [`StickerIcon`] aligned next to a bold rounded title.
pub fn make_icon_header_row(
    pos: Vector2,
    size: Vector2,
    icon: StickerIcon,
    icon_px: f32,
    title: &str,
    font_size: i32,
    color: Color,
) -> Gd<Control> {
    let mut row = Control::new_alloc();
    row.set_mouse_filter(MouseFilter::IGNORE);
    row.set_position(pos);
    row.set_size(size);
    let safe_icon = if icon_px.is_finite() {
        icon_px.max(1.0)
    } else {
        20.0
    };
    let iy = (size.y - safe_icon) * 0.5;
    let icon_rect = make_sticker_icon_rect(
        icon,
        Vector2::new(0.0, iy),
        Vector2::new(safe_icon, safe_icon),
    );
    row.add_child(&icon_rect);

    let lx = safe_icon + ICON_PILL_GAP_PX;
    let lw = (size.x - lx).max(1.0);
    let mut label = make_bold_label(title, font_size, color);
    label.set_position(Vector2::new(lx, 0.0));
    label.set_size(Vector2::new(lw, size.y));
    label.set_vertical_alignment(VerticalAlignment::CENTER);
    label.set_horizontal_alignment(HorizontalAlignment::LEFT);
    label.set_clip_text(true);
    row.add_child(&label);
    row
}

/// Applies canonical active/inactive tab styling and focus behavior shared by all modals.
pub fn apply_tab_state(btn: &mut Gd<Button>, common: &CommonButtonStyles, active: bool) {
    btn.set_focus_mode(FocusMode::NONE);
    let (normal, hover, color) = if active {
        (&common.tab_active, &common.tab_active_hover, rgb(ESPRESSO_INK_RGB))
    } else {
        (&common.tab_inactive, &common.tab_hover, rgb(COCOA_MUTED_RGB))
    };
    btn.add_theme_stylebox_override("normal", normal);
    btn.add_theme_stylebox_override("hover", hover);
    btn.add_theme_color_override("font_color", color);
    btn.add_theme_color_override("font_hover_color", rgb(ESPRESSO_INK_RGB));
    sync_button_icon_margins(btn);
}

/// Creates a translucent milky-white rounded tray container `StyleBox`.
#[inline]
pub fn make_tray_style(radius: u32, fill_alpha: f32) -> Gd<StyleBox> {
    make_milky_tray_stylebox(radius, fill_alpha, 0.0)
}

/// Semantic viewport anchor used to translate `1280×720` layout rects into aspect-adaptive
/// Godot `Control` anchors (`canvas_items` + `expand`) while remaining pixel-identical at `1280×720`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAnchor {
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl UiAnchor {
    /// Returns `(anchor_x, anchor_y)` in `[0.0, 1.0]`.
    #[inline]
    pub const fn factors(self) -> (f32, f32) {
        match self {
            Self::TopLeft => (0.0, 0.0),
            Self::TopCenter => (0.5, 0.0),
            Self::TopRight => (1.0, 0.0),
            Self::CenterLeft => (0.0, 0.5),
            Self::Center => (0.5, 0.5),
            Self::CenterRight => (1.0, 0.5),
            Self::BottomLeft => (0.0, 1.0),
            Self::BottomCenter => (0.5, 1.0),
            Self::BottomRight => (1.0, 1.0),
        }
    }
}

/// Pure-Rust anchor/offset calculation for a `1280×720` base rect `[x0, y0, x1, y1]`.
/// Returns `(anchor_x, anchor_y, [offset_left, offset_top, offset_right, offset_bottom])`.
#[inline]
pub const fn compute_anchored_offsets(rect: [f32; 4], anchor: UiAnchor) -> (f32, f32, [f32; 4]) {
    let (ax, ay) = anchor.factors();
    let ref_x = ax * BASE_VIEWPORT_W_PX;
    let ref_y = ay * BASE_VIEWPORT_H_PX;
    (
        ax,
        ay,
        [
            rect[0] - ref_x,
            rect[1] - ref_y,
            rect[2] - ref_x,
            rect[3] - ref_y,
        ],
    )
}

/// Evaluates the resolved viewport rectangle `[left, top, right, bottom]` of a `1280×720` base
/// rect anchored with `anchor` inside an arbitrary `(viewport_w, viewport_h)` viewport.
#[inline]
pub const fn resolve_anchored_rect(
    rect: [f32; 4],
    anchor: UiAnchor,
    viewport_w: f32,
    viewport_h: f32,
) -> [f32; 4] {
    let (ax, ay, off) = compute_anchored_offsets(rect, anchor);
    [
        ax * viewport_w + off[0],
        ay * viewport_h + off[1],
        ax * viewport_w + off[2],
        ay * viewport_h + off[3],
    ]
}

/// Positions and sizes any Godot `Control` from `[x0, y0, x1, y1]` `1280×720` pixel coordinates
/// using a responsive viewport [`UiAnchor`]. Pixel-identical at `1280×720`, properly anchored on
/// 16:10, 21:9, and other `expand` aspect ratios.
#[inline]
pub fn set_anchored_rect<T: Inherits<Control>>(ctrl: &mut Gd<T>, rect: [f32; 4], anchor: UiAnchor) {
    let (ax, ay, off) = compute_anchored_offsets(rect, anchor);
    let c: &mut Control = ctrl.upcast_mut();
    c.set_anchor(Side::LEFT, ax);
    c.set_anchor(Side::RIGHT, ax);
    c.set_anchor(Side::TOP, ay);
    c.set_anchor(Side::BOTTOM, ay);
    c.set_offset(Side::LEFT, off[0]);
    c.set_offset(Side::TOP, off[1]);
    c.set_offset(Side::RIGHT, off[2]);
    c.set_offset(Side::BOTTOM, off[3]);
}

/// Creates a mouse-ignoring `1280×720` anchor container whose origin shifts cleanly with `anchor`
/// so child clusters keep their exact `1280×720` coordinates while staying anchored on any aspect.
pub fn make_anchor_root(name: &str, anchor: UiAnchor) -> Gd<Control> {
    let mut root = Control::new_alloc();
    root.set_name(name);
    root.set_mouse_filter(MouseFilter::IGNORE);
    set_anchored_rect(
        &mut root,
        [0.0, 0.0, BASE_VIEWPORT_W_PX, BASE_VIEWPORT_H_PX],
        anchor,
    );
    root
}

/// Positions and sizes any Godot `Control` from `[x0, y0, x1, y1]` pixel coordinates.
#[inline]
pub fn set_control_rect<T: Inherits<Control>>(ctrl: &mut Gd<T>, rect: [f32; 4]) {
    let c: &mut Control = ctrl.upcast_mut();
    c.set_position(Vector2::new(rect[0], rect[1]));
    c.set_size(Vector2::new(rect[2] - rect[0], rect[3] - rect[1]));
}

/// Creates a non-interactive rounded `Panel` at `pos`/`size` with a canonical `StyleBoxFlat`.
pub fn make_panel(
    pos: Vector2,
    size: Vector2,
    bg: Color,
    border: Color,
    border_w: i32,
    radius: i32,
    pad: f32,
) -> Gd<Panel> {
    let mut panel = Panel::new_alloc();
    panel.set_position(pos);
    panel.set_size(size);
    panel.set_mouse_filter(MouseFilter::IGNORE);
    panel.add_theme_stylebox_override("panel", &make_box_style(bg, border, border_w, radius, pad));
    panel
}

/// Creates a non-interactive rounded `Panel` styled with any `Gd<StyleBox>`.
pub fn make_styled_panel(pos: Vector2, size: Vector2, style: &Gd<StyleBox>) -> Gd<Panel> {
    let mut panel = Panel::new_alloc();
    panel.set_position(pos);
    panel.set_size(size);
    panel.set_mouse_filter(MouseFilter::IGNORE);
    panel.add_theme_stylebox_override("panel", style);
    panel
}

/// Applies canonical puffy button styles and rounded font to a `Button`.
#[allow(clippy::too_many_arguments)]
pub fn apply_button_styles(
    btn: &mut Gd<Button>,
    normal: &Gd<StyleBox>,
    hover: &Gd<StyleBox>,
    focus: &Gd<StyleBox>,
    pressed: &Gd<StyleBox>,
    disabled: &Gd<StyleBox>,
    text_color: Color,
    hover_color: Color,
    warm_outline: bool,
) {
    if let Some(f) = load_ui_font_bold() {
        btn.add_theme_font_override("font", &f);
    }
    btn.add_theme_color_override("font_color", text_color);
    btn.add_theme_color_override("font_hover_color", hover_color);
    btn.add_theme_color_override("font_focus_color", hover_color);
    btn.add_theme_color_override("font_pressed_color", Color::WHITE);
    btn.add_theme_color_override("font_disabled_color", rgb(DISABLED_FG_RGB));
    if warm_outline {
        btn.add_theme_color_override("font_outline_color", rgb(WARM_OUTLINE_RGB));
        btn.add_theme_constant_override("outline_size", 2);
    } else {
        btn.add_theme_constant_override("outline_size", 0);
    }
    btn.add_theme_stylebox_override("normal", normal);
    btn.add_theme_stylebox_override("hover", hover);
    btn.add_theme_stylebox_override("focus", focus);
    btn.add_theme_stylebox_override("pressed", pressed);
    btn.add_theme_stylebox_override("disabled", disabled);
    sync_button_icon_margins(btn);
}

/// Creates a styled puffy `Button` with full hover, gold focus, pressed, and disabled states.
#[allow(clippy::too_many_arguments)]
pub fn make_action_button(
    text: &str,
    font_size: i32,
    normal: &Gd<StyleBox>,
    hover: &Gd<StyleBox>,
    focus: &Gd<StyleBox>,
    pressed: &Gd<StyleBox>,
    disabled: &Gd<StyleBox>,
    text_color: Color,
    warm_outline: bool,
) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_text(text);
    btn.set_custom_minimum_size(Vector2::new(0.0, 0.0));
    btn.add_theme_font_size_override("font_size", font_size);
    let hover_color = if warm_outline {
        Color::WHITE
    } else {
        rgb(ESPRESSO_INK_RGB)
    };
    apply_button_styles(
        &mut btn,
        normal,
        hover,
        focus,
        pressed,
        disabled,
        text_color,
        hover_color,
        warm_outline,
    );
    btn
}

// ---------------------------------------------------------------------------
// Reusable Candy Button Style Bundles
// ---------------------------------------------------------------------------

/// Pre-built hover/focus/pressed/disabled puffy styleboxes shared by all modal overlays.
#[derive(Clone)]
pub struct CommonButtonStyles {
    pub tab_active: Gd<StyleBox>,
    pub tab_active_hover: Gd<StyleBox>,
    pub tab_inactive: Gd<StyleBox>,
    pub tab_hover: Gd<StyleBox>,
    pub tab_focus: Gd<StyleBox>,
    pub close_normal: Gd<StyleBox>,
    pub close_hover: Gd<StyleBox>,
    pub close_focus: Gd<StyleBox>,
    pub close_pressed: Gd<StyleBox>,
    pub action_pressed: Gd<StyleBox>,
    pub disabled_btn: Gd<StyleBox>,
}

impl CommonButtonStyles {
    fn all_valid(&self) -> bool {
        self.tab_active.is_instance_valid()
            && self.tab_active_hover.is_instance_valid()
            && self.tab_inactive.is_instance_valid()
            && self.tab_hover.is_instance_valid()
            && self.tab_focus.is_instance_valid()
            && self.close_normal.is_instance_valid()
            && self.close_hover.is_instance_valid()
            && self.close_focus.is_instance_valid()
            && self.close_pressed.is_instance_valid()
            && self.action_pressed.is_instance_valid()
            && self.disabled_btn.is_instance_valid()
    }

    /// Builds canonical shared puffy button states with `tab_pad` tailored to the overlay (cached).
    pub fn new(tab_pad: f32) -> Self {
        let safe_pad = if tab_pad.is_finite() { tab_pad } else { 0.0 };
        let key = f32_theme_key(safe_pad);
        if let Some(cached) = UI_THEME_CACHE.with(|cache| {
            cache
                .borrow()
                .common_button_styles
                .get(&key)
                .filter(|styles| styles.all_valid())
                .cloned()
        }) {
            return cached;
        }

        // Hollow gold focus rings preserve the glossy filled gradient of active tabs & close pills.
        let focus_flat: Gd<StyleBox> =
            make_outline_focus_style(rgb(GOLD_BRIGHT_RGB), RADIUS_BTN_PX, safe_pad).upcast();
        let close_focus_flat: Gd<StyleBox> =
            make_outline_focus_style(rgb(GOLD_BRIGHT_RGB), RADIUS_BTN_PX, 2.0).upcast();
        let built = Self {
            tab_active: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, safe_pad),
            tab_active_hover: make_puffy_stylebox(
                PALETTE_GOLD_HOVER,
                PuffyShape::SlimPill,
                safe_pad,
            ),
            tab_inactive: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, safe_pad),
            tab_hover: make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::SlimPill, safe_pad),
            tab_focus: focus_flat,
            close_normal: make_puffy_stylebox(PALETTE_BERRY, PuffyShape::SlimPill, 2.0),
            close_hover: make_puffy_stylebox(
                PuffyPalette {
                    top: rgb_hex(0xFF91B8),
                    mid: rgb_hex(0xF5558D),
                    bot: rgb_hex(0xD62E68),
                    lip: PALETTE_BERRY.lip,
                    rim: PALETTE_BERRY.rim,
                },
                PuffyShape::SlimPill,
                2.0,
            ),
            close_focus: close_focus_flat,
            close_pressed: make_puffy_stylebox_margins(
                PALETTE_COMBO,
                PuffyShape::SlimPill,
                2.0,
                3.5,
                2.0,
                0.5,
            ),
            action_pressed: make_puffy_stylebox_margins(
                PALETTE_GOLD,
                PuffyShape::SlimPill,
                2.0,
                3.5,
                2.0,
                0.5,
            ),
            disabled_btn: make_disabled_style(safe_pad),
        };
        UI_THEME_CACHE.with(|cache| {
            cache
                .borrow_mut()
                .common_button_styles
                .insert(key, built.clone());
        });
        built
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_hex_palette_matches_expected_rgb_bytes() {
        let to_hex = |c: [f32; 3]| {
            let r = (c[0] * 255.0).round() as u32;
            let g = (c[1] * 255.0).round() as u32;
            let b = (c[2] * 255.0).round() as u32;
            (r << 16) | (g << 8) | b
        };
        assert_eq!(to_hex(CREAM_BASE_RGB), 0xFAF3E3);
        assert_eq!(to_hex(ESPRESSO_INK_RGB), 0x4A2C1A);
        assert_eq!(to_hex(GOLD_RGB), 0xF7BC28);
        assert_eq!(to_hex(COMBO_ORANGE_RGB), 0xFF7F24);
    }

    #[test]
    fn espresso_and_candy_inks_meet_wcag_contrast_on_cream() {
        assert!(contrast_ratio(ESPRESSO_INK_RGB, CREAM_BASE_RGB) >= 10.0);
        assert!(contrast_ratio(ESPRESSO_INK_RGB, CARD_INNER_RGB) >= 11.0);
        assert!(contrast_ratio(COCOA_MUTED_RGB, CREAM_BASE_RGB) >= 5.0);
        assert!(contrast_ratio(TEAL_INK_RGB, CARD_SURFACE_RGB) >= 5.0);
        assert!(contrast_ratio(LIME_INK_RGB, CARD_SURFACE_RGB) >= 5.0);
        assert!(contrast_ratio(BERRY_INK_RGB, CARD_SURFACE_RGB) >= 5.5);
        assert!(contrast_ratio(PURPLE_INK_RGB, CARD_SURFACE_RGB) >= 7.0);
        assert!(contrast_ratio(GOLD_INK_RGB, CARD_SURFACE_RGB) >= 4.5);
        assert!(contrast_ratio(ATLAS_INK_RGB, ATLAS_PARCHMENT_RGB) >= 10.0);
        assert!(contrast_ratio(ATLAS_MUTED_INK_RGB, ATLAS_PARCHMENT_RGB) >= 5.0);
    }

    #[test]
    fn typography_radii_and_borders_are_strictly_monotonic() {
        let fonts = [
            FONT_TINY_PX,
            FONT_BADGE_PX,
            FONT_CAPTION_PX,
            FONT_SMALL_PX,
            FONT_BODY_PX,
            FONT_SUBHEAD_PX,
            FONT_BUTTON_PX,
            FONT_EMPHASIS_PX,
            FONT_TITLE_SM_PX,
            FONT_TITLE_MD_PX,
            FONT_TITLE_LG_PX,
            FONT_TITLE_XL_PX,
            FONT_COMBO_PX,
            FONT_HERO_PX,
        ];
        for pair in fonts.windows(2) {
            assert!(pair[0] < pair[1], "font scale must increase strictly: {pair:?}");
        }
        assert!(BORDER_HAIRLINE_PX < BORDER_STANDARD_PX);
        assert!(BORDER_STANDARD_PX < BORDER_FOCUS_PX);
        assert!(RADIUS_PIN_PX < RADIUS_CARD_PX && RADIUS_CARD_PX < RADIUS_MODAL_PX);
    }

    #[test]
    fn step_scroll_offset_guards_nan_inf_and_overflow() {
        assert_eq!(step_scroll_offset_px(100, f32::NAN, 22.0, None), 100);
        assert_eq!(step_scroll_offset_px(100, f32::INFINITY, 22.0, None), 100);
        assert_eq!(
            step_scroll_offset_px(100, f32::NEG_INFINITY, 22.0, None),
            100
        );
        assert_eq!(
            step_scroll_offset_px(i32::MAX, 1.0e12, 22.0, None),
            i32::MAX
        );
        assert_eq!(step_scroll_offset_px(10, -1.0e12, 22.0, None), 0);
        assert_eq!(step_scroll_offset_px(100, 1.0, 22.0, Some(110.0)), 110);
        assert_eq!(step_scroll_offset_px(100, -1.0, 22.0, Some(500.0)), 78);
        assert_eq!(f32_theme_key(0.0), f32_theme_key(-0.0));
        assert_eq!(f32_theme_key(f32::NAN), 0);
        clear_ui_theme_cache();
    }

    #[test]
    fn anchored_rects_are_pixel_identical_at_base_viewport_and_adapt_to_ultrawide_and_tall() {
        let base_rect = [1076.0, 10.0, 1268.0, 128.0];
        for anchor in [
            UiAnchor::TopLeft,
            UiAnchor::TopCenter,
            UiAnchor::TopRight,
            UiAnchor::CenterLeft,
            UiAnchor::Center,
            UiAnchor::CenterRight,
            UiAnchor::BottomLeft,
            UiAnchor::BottomCenter,
            UiAnchor::BottomRight,
        ] {
            let resolved = resolve_anchored_rect(
                base_rect,
                anchor,
                BASE_VIEWPORT_W_PX,
                BASE_VIEWPORT_H_PX,
            );
            assert_eq!(resolved, base_rect, "mismatch at 1280x720 for {anchor:?}");
        }

        // 21:9 ultrawide (1680x720): TopRight hugs right edge with identical 12 px margin.
        let right_21_9 = resolve_anchored_rect(base_rect, UiAnchor::TopRight, 1680.0, 720.0);
        assert_eq!(1680.0 - right_21_9[2], 12.0);
        assert_eq!(right_21_9[2] - right_21_9[0], 192.0);
        assert_eq!(right_21_9[1], 10.0);

        // 16:10 tall (1280x800): Center modal stays centered vertically (+40 px) and horizontally.
        let modal = [300.0, 80.0, 980.0, 640.0];
        let centered = resolve_anchored_rect(modal, UiAnchor::Center, 1680.0, 800.0);
        assert_eq!((centered[0] + centered[2]) * 0.5, 840.0);
        assert_eq!((centered[1] + centered[3]) * 0.5, 400.0);
    }

    #[test]
    fn icon_margin_and_value_bar_math_guard_non_finite_and_bounds() {
        assert_eq!(compute_button_icon_margin_px(20.0, 8.0, 6.0), 34.0);
        assert_eq!(compute_button_icon_margin_px(-5.0, f32::NAN, f32::INFINITY), 0.0);
        assert_eq!(compute_button_icon_margin_px(18.0, -4.0, 6.0), 24.0);

        assert_eq!(compute_value_bar_width_px(160.0, 0.0), 0.0);
        assert_eq!(compute_value_bar_width_px(160.0, 0.5), 80.0);
        assert_eq!(compute_value_bar_width_px(160.0, 1.0), 160.0);
        assert_eq!(compute_value_bar_width_px(160.0, 2.5), 160.0);
        assert_eq!(compute_value_bar_width_px(160.0, -0.5), 0.0);
        assert_eq!(compute_value_bar_width_px(160.0, f32::NAN), 0.0);
        assert_eq!(compute_value_bar_width_px(f32::INFINITY, 0.5), 0.0);
        assert_eq!(compute_value_bar_width_px(-20.0, 0.5), 0.0);
    }
}
