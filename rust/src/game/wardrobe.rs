//! Goat Simulator 3-style `[I]` Wearables Library & Live Ability Studio overlay (GDExtension bridge).
//!
//! Renders a centered `1180×652` dark-navy & gold-accented wardrobe card inside the `1280×720`
//! base viewport featuring:
//! - 6 clickable slot filter tabs (`ALL (150)`, `HEAD (30)`, `FACE (30)`, `BACK (30)`, `PAWS (30)`, `HAND (30)`)
//! - Scrollable 2-column grid of all 150 wearables (75 rows) with accent swatches, slot pills,
//!   `[EQUIPPED]` and `[★ ACTIVE V]` badges, and crisp gold selection borders
//! - Bottom-left 5-slot Equipped Loadout Bar with `Starter Kit` and `Unequip All` buttons
//! - Right-pane **Live 3D Ability Preview Studio (`496×268`)** running a real `FerretRig` with
//!   `GearVisualSet`, dynamic `ferret_scale` (`FerretzillaHood` & `NanoNoodleHelmet`), 4 preview
//!   props, 1 scalable target dummy, 3 pooled sticky/marker nodes (canonical Splatien alien
//!   octopuses, Time-Freeze impact-charge orbs, banana peels, rockets, mime walls, cryo ice cubes,
//!   soap bubbles, ruby laser dot, vending machines, tectonic pillars, snap bricks, wormhole
//!   portal hoops, Mjolnir, plus Pack 3 UFO saucers, jump pads, helium balloons, meatballs,
//!   boomerang discs, tube-men, velvet stanchion posts, custard pies, cement puddles, hard-light
//!   walls, charging chickens, rainbow candies, popcorn bursts, dirt clods, and haunted ghost
//!   props), temporal Bullet-Time / Time-Freeze viewport tint & badge, 3D VFX primitives, and
//!   pooled `MultiMeshInstance3D` bursts inside an isolated `SubViewport` (`own_world_3d = true`),
//!   guarded cleanly behind `RenderingServer::get_rendering_device().is_some()` for `--headless`
//!   builds and switched to `UpdateMode::DISABLED` whenever hidden for zero gameplay overhead.
//!
//! All 2D Godot UI nodes and `StyleBox` themes are allocated once in [`WardrobeOverlay::new`],
//! while the heavy isolated 3D [`PreviewStage3D`] (`SubViewport`, `WorldEnvironment`, lights,
//! second `FerretRig`, wearable rig, and sticky preview slots) is constructed lazily on first
//! open when a GPU `RenderingDevice` is available so boot incurs zero 3D studio overhead.
//! Steady-state updates are dirty-checked per card and reuse pre-allocated scratch `String`
//! buffers so closed or unchanged frames perform zero heap allocations.

use crate::game::input::{GameAction, InputDeviceKind, InputManager, UiNavState};
use crate::game::ui_art::{
    PuffyShape, StickerIcon, clear_ui_art_cache, make_minimap_sheen_texture, make_puffy_stylebox,
    make_sticker_icon_rect, make_sticker_texture,
};
#[cfg(test)]
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};
use crate::game::ui_theme::{
    BERRY_INK_RGB, BORDER_FOCUS_PX, BORDER_HAIRLINE_PX, BORDER_STANDARD_PX, CARAMEL_BORDER_RGB,
    CARD_INNER_RGB, CARD_SURFACE_RGB, COCOA_MUTED_RGB, CYAN_BG_RGB, CYAN_RGB, CommonButtonStyles,
    DANGER_BG_RGB, DANGER_RGB, EMERALD_BG_RGB, EMERALD_RGB, ESPRESSO_INK_RGB, FONT_BADGE_PX,
    FONT_BODY_PX, FONT_CAPTION_PX, FONT_EMPHASIS_PX, FONT_SMALL_PX, FONT_SUBHEAD_PX,
    FONT_TITLE_LG_PX, FONT_TITLE_XL_PX, GOLD_BG_RGB, GOLD_INK_RGB, GOLD_RGB, LIME_INK_RGB,
    MODAL_DIM_ALPHA, MODAL_DIM_RGB, PALETTE_BERRY, PALETTE_CARD_IVORY, PALETTE_COMBO,
    PALETTE_CREAM, PALETTE_CREAM_HOVER, PALETTE_GOLD, PALETTE_GOLD_CARD, PALETTE_LIME,
    PALETTE_MINT_CARD, PALETTE_PURPLE, PALETTE_SAGE_SLOT, PALETTE_TEAL, PURPLE_INK_RGB,
    RADIUS_BADGE_PX, RADIUS_CARD_PX, RADIUS_HUD_SM_PX, RADIUS_PIN_PX, RADIUS_SLOT_PX, TEAL_INK_RGB,
    VIOLET_BG_RGB, VIOLET_RGB, WARN_BG_RGB, UiAnchor, add_modal_header_ribbon, apply_tab_state,
    attach_button_icon, clear_ui_theme_cache, make_action_button, make_bold_label, make_box_style,
    make_focus_style, make_label, make_modal_board_style, make_progress_bar,
    make_recessed_well_style, make_tray_style, rgb, rgba, set_anchored_rect, set_control_rect,
    step_scroll_offset_px, style_toybox_scrollbar, sync_button_icon_margins, update_button_icon,
};
use crate::game::vfx_shaders::{VfxShaderPalette, apply_material_recursive};
use crate::player::ferret::animation::FerretAnimator;
use crate::player::ferret::rig::{FerretRig, FerretSharedAssets};
use crate::player::gear::{
    AbilityPreviewSim, GEAR_CATALOG, GearKind, GearLoadout, GearMask, GearSlot, GearVisualSet,
    PREVIEW_CAM_LOOK_AT_M, PREVIEW_CAM_POS_M, PREVIEW_PROP_COUNT, PREVIEW_STICKY_COUNT,
    PreviewBurst, PreviewFrame, PreviewStickyPose, PreviewTimeTint, build_boomerang_disc_node,
    build_cement_puddle_node, build_custard_pie_node, build_helium_balloon_node,
    build_jump_pad_node, build_light_wall_segment_node, build_meatball_node,
    build_mime_wall_frame_node, build_mjolnir_world_node, build_portal_hoop_node,
    build_snap_brick_node, build_soap_bubble_node, build_splatien_octopus_node,
    build_stanchion_post_node, build_tectonic_pillar_node, build_tube_man_node,
    build_ufo_saucer_node, build_vending_machine_node,
};
use crate::world::builders::NpcRole;
use crate::world::materials::{MaterialPalette, SKY_MAT_PATH};
use crate::world::mesh_cache::MeshCache;
use godot::builtin::EulerOrder;
use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use godot::classes::environment::{AmbientSource, BgMode, GlowBlendMode, ToneMapper};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::scroll_container::ScrollMode;
use godot::classes::sub_viewport::UpdateMode as SubViewportUpdateMode;
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::viewport::Msaa;
use godot::classes::{
    ArrayMesh, Button, Camera3D, CanvasLayer, ColorRect, Control, DirectionalLight3D, Environment,
    Label, Material, MeshInstance3D, MultiMesh, MultiMeshInstance3D, Node3D, OmniLight3D, Panel,
    RenderingServer, ResourceLoader, ScrollContainer, ShaderMaterial, Sky, StandardMaterial3D,
    StyleBox, StyleBoxFlat, SubViewport, SubViewportContainer, TextureRect, WorldEnvironment,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;
use std::fmt::{Arguments, Write as _};

// ---------------------------------------------------------------------------
// Base 1280x720 Centered Card & Non-Overlapping Layout Geometry Constants
// ---------------------------------------------------------------------------

const CARD_X_PX: f32 = 50.0;
const CARD_Y_PX: f32 = 34.0;
const CARD_W_PX: f32 = 1180.0;
const CARD_H_PX: f32 = 652.0;

const HEADER_TITLE_RECT_PX: [f32; 4] = [52.0, 14.0, 560.0, 42.0];
const HEADER_SUMMARY_RECT_PX: [f32; 4] = [566.0, 18.0, 1024.0, 40.0];
const HEADER_CLOSE_RECT_PX: [f32; 4] = [1032.0, 14.0, 1160.0, 42.0];

// Left pane (x = 20..620, w = 600 px; y = 58..618, h = 560 px).
const LEFT_PANE_X_PX: f32 = 20.0;
#[cfg(test)]
const LEFT_PANE_W_PX: f32 = 600.0;
const TAB_COUNT: usize = 6;
const TAB_Y_PX: f32 = 58.0;
const TAB_H_PX: f32 = 32.0;
const TAB_GAP_X_PX: f32 = 6.0;
const TAB_W_PX: f32 = 95.0; // 6 * 95 + 5 * 6 = 600 px

const GRID_SCROLL_RECT_PX: [f32; 4] = [20.0, 98.0, 620.0, 518.0];
const GRID_INNER_W_PX: f32 = 582.0;
const GRID_GAP_X_PX: f32 = 10.0;
const GRID_GAP_Y_PX: f32 = 8.0;
const GRID_CARD_W_PX: f32 = (GRID_INNER_W_PX - GRID_GAP_X_PX) * 0.5; // 286 px
const GRID_CARD_H_PX: f32 = 76.0;

// Interior rects of each 286x76 wearable card.
const ITEM_SWATCH_RECT_PX: [f32; 4] = [4.0, 6.0, 10.0, 70.0];
const ITEM_NAME_RECT_PX: [f32; 4] = [18.0, 7.0, 206.0, 27.0];
const ITEM_SLOT_PILL_RECT_PX: [f32; 4] = [212.0, 8.0, 276.0, 26.0];
const ITEM_ABILITY_RECT_PX: [f32; 4] = [18.0, 30.0, 276.0, 48.0];
const ITEM_EQUIPPED_BADGE_RECT_PX: [f32; 4] = [18.0, 51.0, 108.0, 69.0];
const ITEM_ACTIVE_BADGE_RECT_PX: [f32; 4] = [114.0, 51.0, 214.0, 69.0];
const ITEM_CD_RECT_PX: [f32; 4] = [218.0, 51.0, 276.0, 69.0];

// Bottom-left Equipped Slots Bar (600x92 px).
const SLOTS_BAR_RECT_PX: [f32; 4] = [20.0, 526.0, 620.0, 618.0];
const SLOTS_HDR_RECT_PX: [f32; 4] = [28.0, 5.0, 344.0, 25.0];
const STARTER_BTN_RECT_PX: [f32; 4] = [352.0, 4.0, 466.0, 26.0];
const UNEQUIP_ALL_BTN_RECT_PX: [f32; 4] = [474.0, 4.0, 590.0, 26.0];
const SLOT_MINI_X0_PX: f32 = 10.0;
const SLOT_MINI_Y0_PX: f32 = 32.0;
const SLOT_MINI_W_PX: f32 = 110.0;
const SLOT_MINI_H_PX: f32 = 52.0;
const SLOT_MINI_GAP_X_PX: f32 = 7.5; // 5 * 110 + 4 * 7.5 = 580 px

// Right pane Inspector & Live Ability Preview Studio (x = 636..1160, w = 524 px; y = 58..618, h = 560 px).
const RIGHT_PANE_RECT_PX: [f32; 4] = [636.0, 58.0, 1160.0, 618.0];
const PREVIEW_STAGE_RECT_PX: [f32; 4] = [14.0, 12.0, 510.0, 280.0]; // 496x268 px
const PREVIEW_VP_W_PX: i32 = 492;
const PREVIEW_VP_H_PX: i32 = 264;
const PREVIEW_TIME_OVERLAY_RECT_PX: [f32; 4] = [2.0, 2.0, 494.0, 266.0];
const PREVIEW_LIVE_BADGE_RECT_PX: [f32; 4] = [8.0, 8.0, 160.0, 28.0];
const PREVIEW_TIME_BADGE_RECT_PX: [f32; 4] = [188.0, 8.0, 404.0, 28.0];
const PREVIEW_REPLAY_MINI_RECT_PX: [f32; 4] = [408.0, 8.0, 488.0, 30.0];
const PREVIEW_PHASE_STRIP_RECT_PX: [f32; 4] = [2.0, 226.0, 494.0, 266.0];
const PREVIEW_PHASE_LABEL_RECT_PX: [f32; 4] = [10.0, 4.0, 482.0, 24.0];
const PREVIEW_BAR_TRACK_RECT_PX: [f32; 4] = [10.0, 28.0, 482.0, 34.0];
const PREVIEW_BAR_MAX_W_PX: f32 = PREVIEW_BAR_TRACK_RECT_PX[2] - PREVIEW_BAR_TRACK_RECT_PX[0];

const DETAIL_TITLE_RECT_PX: [f32; 4] = [14.0, 285.0, 396.0, 310.0];
const DETAIL_SLOT_PILL_RECT_PX: [f32; 4] = [404.0, 287.0, 510.0, 309.0];
const DETAIL_TAGLINE_RECT_PX: [f32; 4] = [14.0, 311.0, 510.0, 329.0];
const ABILITY_BOX_RECT_PX: [f32; 4] = [14.0, 333.0, 510.0, 437.0];
const ABILITY_TITLE_RECT_PX: [f32; 4] = [29.0, 5.0, 396.0, 24.0];
const ABILITY_CD_PILL_RECT_PX: [f32; 4] = [402.0, 5.0, 486.0, 24.0];
const ABILITY_DESC_RECT_PX: [f32; 4] = [10.0, 27.0, 486.0, 76.0];
const ABILITY_CTRL_HINT_RECT_PX: [f32; 4] = [10.0, 79.0, 486.0, 99.0];
const PASSIVE_BOX_RECT_PX: [f32; 4] = [14.0, 443.0, 510.0, 493.0];
const PASSIVE_HDR_RECT_PX: [f32; 4] = [27.0, 4.0, 240.0, 19.0];
const PASSIVE_DESC_RECT_PX: [f32; 4] = [10.0, 21.0, 486.0, 46.0];
const BTN_EQUIP_RECT_PX: [f32; 4] = [14.0, 500.0, 214.0, 548.0];
const BTN_BIND_V_RECT_PX: [f32; 4] = [224.0, 500.0, 374.0, 548.0];
const BTN_REPLAY_RECT_PX: [f32; 4] = [384.0, 500.0, 510.0, 548.0];

// Card footer (y = 624..644).
const FOOTER_LEFT_RECT_PX: [f32; 4] = [20.0, 624.0, 930.0, 644.0];
const FOOTER_RIGHT_RECT_PX: [f32; 4] = [940.0, 624.0, 1160.0, 644.0];

// Live 3D studio stage tuning constants.
const PREVIEW_CAM_FOV_DEG: f32 = 36.0;
const PREVIEW_CAM_SCALE_PULL_Y_M: f32 = 0.65;
const PREVIEW_CAM_SCALE_PULL_Z_M: f32 = 1.85;
const PREVIEW_CAM_SCALE_LOOK_Y_M: f32 = 0.48;
const PREVIEW_FERRET_SCALE_MIN: f32 = 0.30;
const PREVIEW_FERRET_SCALE_MAX: f32 = 2.3;
const PREVIEW_PROP_BASE_SCALE: f32 = 0.72;
const PREVIEW_DUMMY_BASE_SCALE: f32 = 0.62;
const PREVIEW_SPLATIEN_BASE_SCALE: f32 = 1.25;
const PREVIEW_BANANA_BASE_SCALE: f32 = 1.15;
const PREVIEW_ROCKET_BASE_SCALE: f32 = 1.15;
const PREVIEW_MIME_WALL_BASE_SCALE: f32 = 0.38;
const PREVIEW_CRYO_CUBE_BASE_SCALE: [f32; 3] = [0.62, 0.78, 0.62];
const PREVIEW_BUBBLE_BASE_SCALE: f32 = 0.86;
const PREVIEW_RED_DOT_BASE_SCALE: f32 = 1.00;
const PREVIEW_VENDING_BASE_SCALE: f32 = 0.54;
const PREVIEW_TECTONIC_BASE_SCALE: f32 = 0.30;
const PREVIEW_SNAP_BRICK_BASE_SCALE: f32 = 0.92;
const PREVIEW_PORTAL_HOOP_BASE_SCALE: f32 = 0.30;
const PREVIEW_MJOLNIR_BASE_SCALE: f32 = 0.72;
const PREVIEW_UFO_SAUCER_BASE_SCALE: f32 = 0.50;
const PREVIEW_JUMP_PAD_BASE_SCALE: f32 = 0.44;
const PREVIEW_HELIUM_BALLOON_BASE_SCALE: f32 = 0.46;
const PREVIEW_MEATBALL_BASE_SCALE: f32 = 1.00;
const PREVIEW_BOOMERANG_DISC_BASE_SCALE: f32 = 0.52;
const PREVIEW_TUBE_MAN_BASE_SCALE: f32 = 0.52;
const PREVIEW_STANCHION_BASE_SCALE: f32 = 0.62;
const PREVIEW_CUSTARD_PIE_BASE_SCALE: f32 = 0.72;
const PREVIEW_CEMENT_PUDDLE_BASE_SCALE: f32 = 0.34;
const PREVIEW_LIGHT_WALL_BASE_SCALE: [f32; 3] = [0.23, 0.48, 0.48];
const PREVIEW_LIGHT_WALL_YAW_RAD: f32 = 0.85;
const PREVIEW_CHICKEN_BASE_SCALE: f32 = 0.76;
const PREVIEW_RAINBOW_CANDY_BASE_SCALE: f32 = 1.05;
const PREVIEW_POPCORN_BASE_SCALE: f32 = 1.00;
const PREVIEW_DIRT_CLOD_BASE_SCALE: f32 = 1.00;
const PREVIEW_GHOST_PROP_BASE_SCALE: f32 = 0.92;
const PREVIEW_TETHER_RADIUS_M: f32 = 0.032;
const PREVIEW_PARTICLE_CAP: usize = 64;
const PREVIEW_PARTICLE_GRAVITY_MPS2: f32 = 9.5;
const PREVIEW_PARTICLE_LIFETIME_SECS: f32 = 0.58;
const PREVIEW_PARTICLE_MIN_GLOW: f32 = 1.5;
const PREVIEW_PARTICLE_MAX_GLOW: f32 = 2.4;
const PREVIEW_PARTICLE_STREAK_MIN_SPEED_MPS: f32 = 1.4;
const PREVIEW_PARTICLE_STREAK_MAX_RATIO: f32 = 3.2;
const PREVIEW_ACCENT_LIGHT_RANGE_M: f32 = 5.5;
const PREVIEW_ACCENT_BURST_ENERGY: f32 = 1.05;
const PREVIEW_ACCENT_BURST_DECAY_PER_S: f32 = 5.8;
const PREVIEW_ACCENT_SUSTAINED_BEAM_ENERGY: f32 = 0.56;
const PREVIEW_ACCENT_SUSTAINED_DOME_ENERGY: f32 = 0.48;
const PREVIEW_ACCENT_SUSTAINED_CONE_ENERGY: f32 = 0.44;
const PREVIEW_ACCENT_SUSTAINED_PORTAL_ENERGY: f32 = 0.52;
const PREVIEW_ENV_TONEMAP_EXPOSURE: f32 = 0.98;
const PREVIEW_ENV_AGX_WHITE: f32 = 14.0;
const PREVIEW_ENV_AGX_CONTRAST: f32 = 1.24;
const PREVIEW_ENV_GLOW_INTENSITY: f32 = 0.16;
const PREVIEW_ENV_GLOW_BLOOM: f32 = 0.015;
const PREVIEW_ENV_GLOW_HDR_THRESHOLD: f32 = 1.65;
const PREVIEW_MIN_SEGMENT_LEN_M: f32 = 0.01;
const SMOOTH_SCROLL_PX_PER_TICK: f32 = 22.0;

// ---------------------------------------------------------------------------
// Public Action Enum & Tab Filter Model
// ---------------------------------------------------------------------------

/// User action emitted by [`WardrobeOverlay::step_and_poll`] or [`WardrobeOverlay::handle_nav`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WardrobeAction {
    /// Equip or unequip `kind` in its slot.
    ToggleEquip(GearKind),
    /// Bind an equipped wearable as the active ability.
    SetActiveAbility(GearKind),
    /// Restore the 3-piece starter kit (`RedSoloCup`, `YellowRollerSkates`, `GoldenLadle`).
    EquipStarterKit,
    /// Unequip all wearables across all 5 slots.
    UnequipAll,
    /// Close the Wardrobe overlay.
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WardrobeTab {
    All,
    Slot(GearSlot),
}

impl WardrobeTab {
    const ALL: [Self; TAB_COUNT] = [
        Self::All,
        Self::Slot(GearSlot::Head),
        Self::Slot(GearSlot::Face),
        Self::Slot(GearSlot::Back),
        Self::Slot(GearSlot::Paws),
        Self::Slot(GearSlot::Hand),
    ];

    #[inline]
    const fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Slot(slot) => slot.index() + 1,
        }
    }

    #[cfg(test)]
    #[inline]
    const fn label(self) -> &'static str {
        match self {
            Self::All => "ALL (150)",
            Self::Slot(GearSlot::Head) => "HEAD (30)",
            Self::Slot(GearSlot::Face) => "FACE (30)",
            Self::Slot(GearSlot::Back) => "BACK (30)",
            Self::Slot(GearSlot::Paws) => "PAWS (30)",
            Self::Slot(GearSlot::Hand) => "HAND (30)",
        }
    }
}

/// Canonical sticker icon for a wearable slot category.
#[inline]
const fn slot_sticker_icon(slot: GearSlot) -> StickerIcon {
    match slot {
        GearSlot::Head => StickerIcon::SlotHead,
        GearSlot::Face => StickerIcon::SlotFace,
        GearSlot::Back => StickerIcon::SlotBack,
        GearSlot::Paws => StickerIcon::SlotFeet,
        GearSlot::Hand => StickerIcon::SlotHand,
    }
}

/// Canonical sticker icon for a Wardrobe slot filter tab.
#[inline]
const fn tab_sticker_icon(tab: WardrobeTab) -> StickerIcon {
    match tab {
        WardrobeTab::All => StickerIcon::Sparkle,
        WardrobeTab::Slot(slot) => slot_sticker_icon(slot),
    }
}

/// Formats a filter tab label dynamically from [`GearKind::COUNT`] and [`GearKind::all_in_slot`]
/// into `buf` without allocating.
fn write_tab_label(tab: WardrobeTab, buf: &mut String) {
    buf.clear();
    match tab {
        WardrobeTab::All => write_fmt(buf, format_args!("ALL ({})", GearKind::COUNT)),
        WardrobeTab::Slot(slot) => write_fmt(
            buf,
            format_args!(
                "{} ({})",
                slot.short_label(),
                GearKind::all_in_slot(slot).len()
            ),
        ),
    }
}

/// Visual archetype driven by [`PreviewFrame::vfx.sticky_nodes`] inside `PreviewStage3D`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StickyVisualMode {
    Splatien,
    ChargeOrb,
    BananaPeel,
    FireworkRocket,
    MimeWall,
    CryoIceCube,
    SoapBubble,
    RedLaserDot,
    VendingMachine,
    TectonicPillar,
    SnapBrick,
    PortalHoop,
    MjolnirHammer,
    UfoSaucer,
    JumpPad,
    HeliumBalloon,
    Meatball,
    BoomerangDisc,
    TubeMan,
    StanchionPost,
    CustardPie,
    CementPuddle,
    LightWall,
    Chicken,
    RainbowCandy,
    PopcornBurst,
    DirtClod,
    HauntedGhostProp,
}

impl StickyVisualMode {
    #[inline]
    const fn for_wearable(kind: GearKind) -> Self {
        match kind {
            GearKind::SplatienBlaster => Self::Splatien,
            GearKind::BananaPeelBelt => Self::BananaPeel,
            GearKind::FireworksPack => Self::FireworkRocket,
            GearKind::MimeBeret => Self::MimeWall,
            GearKind::CryoBreathMask => Self::CryoIceCube,
            GearKind::BubbleWandRing => Self::SoapBubble,
            GearKind::RedDotSpecs => Self::RedLaserDot,
            GearKind::VendingMachinePack => Self::VendingMachine,
            GearKind::TectonicGreaves => Self::TectonicPillar,
            GearKind::SnapBrickSlippers => Self::SnapBrick,
            GearKind::WormholeWand => Self::PortalHoop,
            GearKind::MjolnirHammer => Self::MjolnirHammer,
            GearKind::TinfoilHat => Self::UfoSaucer,
            GearKind::JumpPadDispenser => Self::JumpPad,
            GearKind::HeliumBalloonBunch => Self::HeliumBalloon,
            GearKind::SpaghettiMustache => Self::Meatball,
            GearKind::BoomerangDisc => Self::BoomerangDisc,
            GearKind::TubeManPack => Self::TubeMan,
            GearKind::VelvetRopeBelt => Self::StanchionPost,
            GearKind::CustardPiePlatter => Self::CustardPie,
            GearKind::WetCementBoots => Self::CementPuddle,
            GearKind::HardLightPaws => Self::LightWall,
            GearKind::RoosterCrown => Self::Chicken,
            GearKind::PinataSombrero => Self::RainbowCandy,
            GearKind::PopcornKettlePack => Self::PopcornBurst,
            GearKind::DiggingPaws => Self::DirtClod,
            GearKind::BedsheetGhostMask => Self::HauntedGhostProp,
            // Pack 4 (`100..150`) reusable preview sticky visual archetypes
            GearKind::PinballBumperCrown
            | GearKind::ConveyorBeltPack
            | GearKind::BouncyCastlePack
            | GearKind::PinballFlipperShoes
            | GearKind::BoxingGloveTrap
            | GearKind::CartoonPaintRoller => Self::JumpPad,
            GearKind::StormcloudBeanie
            | GearKind::ChopperBeanie
            | GearKind::StuntKitePack
            | GearKind::PartyDroneRemote => Self::UfoSaucer,
            GearKind::SeesawPlankPack => Self::LightWall,
            GearKind::JugglerJesterCap
            | GearKind::XRayBlueprintSpecs
            | GearKind::PaintballSentryPack
            | GearKind::HotPotatoBombPack
            | GearKind::TapDanceOxfords
            | GearKind::MaestroBaton => Self::RainbowCandy,
            GearKind::CuckooClockHelm | GearKind::StuntRampPack => Self::TectonicPillar,
            GearKind::MoleMinerHelmet
            | GearKind::QuicksandSandals
            | GearKind::MeteorCraterBoots => Self::DirtClod,
            GearKind::OrbitalDishBeanie
            | GearKind::KaleidoscopeGoggles
            | GearKind::HypnoParadeSpecs
            | GearKind::CoasterLoopSkates => Self::PortalHoop,
            GearKind::PuppeteerBeret
            | GearKind::ZiplineSpoolPack
            | GearKind::CircusStiltPaws
            | GearKind::WreckingBallCrane
            | GearKind::TitanSlingshot => Self::StanchionPost,
            GearKind::PeriscopeVisor | GearKind::ThermalLockNvgs | GearKind::RailCannonPack => {
                Self::FireworkRocket
            }
            GearKind::VolcanoTikiCrown
            | GearKind::ArcWelderMask
            | GearKind::SuctionOctoPaws
            | GearKind::AnglerFishingRod => Self::RedLaserDot,
            GearKind::Cinema3DGlasses => Self::HauntedGhostProp,
            GearKind::AuctioneerMonocle | GearKind::OperaSniperGlasses => Self::MjolnirHammer,
            GearKind::SudsFoamBeard | GearKind::BubbleElevatorBoots | GearKind::ChaosSnowglobe => {
                Self::SoapBubble
            }
            GearKind::IceRinkBlades => Self::CryoIceCube,
            GearKind::DominoTopHat | GearKind::VelcroStackSocks => Self::SnapBrick,
            GearKind::ChromeToasterPack | GearKind::CometYoYo | GearKind::AlpineCheeseWheel => {
                Self::BoomerangDisc
            }
            _ => Self::ChargeOrb,
        }
    }
}

/// Shared-palette visual treatment for `PreviewStage3D`'s reusable `dome_mesh` sphere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DomeVisualMode {
    DefaultVfx,
    HamsterBall,
    Katamari,
}

impl DomeVisualMode {
    #[inline]
    const fn for_wearable(kind: GearKind) -> Self {
        match kind {
            GearKind::HoloHamsterPack => Self::HamsterBall,
            GearKind::KatamariCone => Self::Katamari,
            _ => Self::DefaultVfx,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewDomePreset {
    ZeroGCyan,
    TimeFreezeViolet,
    HamsterEnergy,
    KatamariPink,
    VoidDark,
    SoapIridescent,
    StinkLime,
    HorizonViolet,
    BubbleWrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewBeamPreset {
    LaserRuby,
    ShrinkEmerald,
    PsiMagenta,
    ScannerCrimson,
    LightningCyan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewConePreset {
    WindWhite,
    CryoFrost,
    UfoGreen,
    TornadoSwirl,
    TubaGold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewRingPreset {
    Gold,
    Cyan,
    Red,
    Purple,
    Lime,
    DiscoRainbow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewSolidAccentSlot {
    DarkSteel,
    GoldGlow,
    CyanGlow,
    RedHot,
    PurpleGlow,
    WarmCream,
    PlasmaCyan,
}

fn select_dome_preset(kind: GearKind, rgb_c: [f32; 3]) -> PreviewDomePreset {
    match kind {
        GearKind::SpaceHelmet
        | GearKind::StormcloudBeanie
        | GearKind::PeriscopeVisor
        | GearKind::IceRinkBlades => return PreviewDomePreset::ZeroGCyan,
        GearKind::ChronoStopwatch | GearKind::ChronoGoggles => {
            return PreviewDomePreset::TimeFreezeViolet;
        }
        GearKind::HoloHamsterPack => return PreviewDomePreset::HamsterEnergy,
        GearKind::KatamariCone | GearKind::BouncyCastlePack | GearKind::CartoonPaintRoller => {
            return PreviewDomePreset::KatamariPink;
        }
        GearKind::PocketVoidPack | GearKind::RailCannonPack => return PreviewDomePreset::VoidDark,
        GearKind::BubbleWandRing
        | GearKind::SudsFoamBeard
        | GearKind::BubbleElevatorBoots
        | GearKind::ChaosSnowglobe => return PreviewDomePreset::SoapIridescent,
        GearKind::WhoopeeCushionPack | GearKind::XRayBlueprintSpecs | GearKind::ThermalLockNvgs => {
            return PreviewDomePreset::StinkLime;
        }
        GearKind::HorizonFlipperPaws
        | GearKind::KaleidoscopeGoggles
        | GearKind::Cinema3DGlasses
        | GearKind::HypnoParadeSpecs => return PreviewDomePreset::HorizonViolet,
        GearKind::BubbleWrapCape => return PreviewDomePreset::BubbleWrap,
        _ => {}
    }
    let [r, g, b] = rgb_c;
    if r.max(g).max(b) < 0.28 {
        PreviewDomePreset::VoidDark
    } else if g > r * 1.15 && g > b * 1.15 {
        PreviewDomePreset::StinkLime
    } else if r > 0.65 && b > 0.35 && g < 0.58 {
        PreviewDomePreset::KatamariPink
    } else if b > 0.55 && r > 0.35 && g < 0.48 {
        PreviewDomePreset::HorizonViolet
    } else if r > 0.55 && g > 0.78 && b > 0.85 {
        PreviewDomePreset::BubbleWrap
    } else {
        PreviewDomePreset::ZeroGCyan
    }
}

fn select_beam_preset(kind: GearKind, rgb_c: [f32; 3]) -> PreviewBeamPreset {
    match kind {
        GearKind::LaserVisor
        | GearKind::OperaSniperGlasses
        | GearKind::AnglerFishingRod
        | GearKind::BoxingGloveTrap
        | GearKind::HotPotatoBombPack
        | GearKind::VolcanoTikiCrown => return PreviewBeamPreset::LaserRuby,
        GearKind::ShrinkRayGoggles | GearKind::XRayBlueprintSpecs | GearKind::ThermalLockNvgs => {
            return PreviewBeamPreset::ShrinkEmerald;
        }
        GearKind::PsiCraneVisor
        | GearKind::PuppeteerBeret
        | GearKind::KaleidoscopeGoggles
        | GearKind::HypnoParadeSpecs
        | GearKind::CometYoYo
        | GearKind::MaestroBaton => return PreviewBeamPreset::PsiMagenta,
        GearKind::CheckoutScanner
        | GearKind::RedDotSpecs
        | GearKind::Cinema3DGlasses
        | GearKind::AuctioneerMonocle => {
            return PreviewBeamPreset::ScannerCrimson;
        }
        GearKind::TeslaStaticHelmet
        | GearKind::MjolnirHammer
        | GearKind::WifiRouterCrown
        | GearKind::MagClingWalkers
        | GearKind::ZeroFrictionBooties
        | GearKind::HyperWinchCoupler
        | GearKind::OrbitalDishBeanie
        | GearKind::StormcloudBeanie
        | GearKind::ArcWelderMask
        | GearKind::ZiplineSpoolPack
        | GearKind::RailCannonPack
        | GearKind::BubbleElevatorBoots => return PreviewBeamPreset::LightningCyan,
        _ => {}
    }
    let [r, g, b] = rgb_c;
    if g > r * 1.15 && g > b * 1.15 {
        PreviewBeamPreset::ShrinkEmerald
    } else if r > 0.55 && b > 0.55 && g < 0.55 {
        PreviewBeamPreset::PsiMagenta
    } else if b >= r && g >= r * 0.80 {
        PreviewBeamPreset::LightningCyan
    } else {
        PreviewBeamPreset::LaserRuby
    }
}

fn select_cone_preset(kind: GearKind, rgb_c: [f32; 3]) -> PreviewConePreset {
    match kind {
        GearKind::LeafBlower
        | GearKind::EspressoIvPack
        | GearKind::ChopperBeanie
        | GearKind::StuntKitePack
        | GearKind::ChaosSnowglobe => return PreviewConePreset::WindWhite,
        GearKind::CryoBreathMask
        | GearKind::SnorkelMask
        | GearKind::SharkChompSlippers
        | GearKind::PeriscopeVisor
        | GearKind::SudsFoamBeard
        | GearKind::IceRinkBlades
        | GearKind::BubbleElevatorBoots => {
            return PreviewConePreset::CryoFrost;
        }
        GearKind::TinfoilHat
        | GearKind::DadSocksSandals
        | GearKind::XRayBlueprintSpecs
        | GearKind::ThermalLockNvgs => return PreviewConePreset::UfoGreen,
        GearKind::TornadoTail | GearKind::MoleMinerHelmet | GearKind::RailCannonPack => {
            return PreviewConePreset::TornadoSwirl;
        }
        GearKind::TubaHorn
        | GearKind::GiantFoamFinger
        | GearKind::PartyKazooMask
        | GearKind::KaraokeMic
        | GearKind::CuckooClockHelm
        | GearKind::AuctioneerMonocle
        | GearKind::QuicksandSandals
        | GearKind::TapDanceOxfords
        | GearKind::AlpineCheeseWheel
        | GearKind::MaestroBaton => return PreviewConePreset::TubaGold,
        _ => {}
    }
    let [r, g, b] = rgb_c;
    if g > r * 1.15 && g > b * 1.15 {
        PreviewConePreset::UfoGreen
    } else if r > 0.70 && b < 0.55 {
        PreviewConePreset::TubaGold
    } else if r > 0.78 && g > 0.80 && b > 0.78 {
        PreviewConePreset::WindWhite
    } else if b > r * 1.10 {
        PreviewConePreset::CryoFrost
    } else {
        PreviewConePreset::TornadoSwirl
    }
}

fn select_ring_preset(kind: GearKind, rgb_c: [f32; 3]) -> PreviewRingPreset {
    match kind {
        GearKind::DiscoAfro
        | GearKind::PinataSombrero
        | GearKind::PartyKazooMask
        | GearKind::KaraokeMic
        | GearKind::PinballBumperCrown
        | GearKind::JugglerJesterCap
        | GearKind::PaintballSentryPack
        | GearKind::BouncyCastlePack
        | GearKind::PartyDroneRemote
        | GearKind::CartoonPaintRoller => return PreviewRingPreset::DiscoRainbow,
        GearKind::KaleidoscopeGoggles
        | GearKind::HypnoParadeSpecs
        | GearKind::PuppeteerBeret
        | GearKind::VelcroStackSocks
        | GearKind::CoasterLoopSkates => return PreviewRingPreset::Purple,
        GearKind::OrbitalDishBeanie
        | GearKind::StormcloudBeanie
        | GearKind::ChopperBeanie
        | GearKind::PeriscopeVisor
        | GearKind::ArcWelderMask
        | GearKind::SudsFoamBeard
        | GearKind::ConveyorBeltPack
        | GearKind::ZiplineSpoolPack
        | GearKind::RailCannonPack
        | GearKind::IceRinkBlades
        | GearKind::PinballFlipperShoes
        | GearKind::BubbleElevatorBoots
        | GearKind::CometYoYo
        | GearKind::ChaosSnowglobe => return PreviewRingPreset::Cyan,
        GearKind::VolcanoTikiCrown
        | GearKind::Cinema3DGlasses
        | GearKind::StuntKitePack
        | GearKind::StuntRampPack
        | GearKind::HotPotatoBombPack
        | GearKind::SuctionOctoPaws
        | GearKind::MeteorCraterBoots
        | GearKind::CircusStiltPaws
        | GearKind::AnglerFishingRod
        | GearKind::BoxingGloveTrap => return PreviewRingPreset::Red,
        GearKind::XRayBlueprintSpecs | GearKind::ThermalLockNvgs => {
            return PreviewRingPreset::Lime;
        }
        GearKind::DominoTopHat
        | GearKind::CuckooClockHelm
        | GearKind::MoleMinerHelmet
        | GearKind::AuctioneerMonocle
        | GearKind::OperaSniperGlasses
        | GearKind::SeesawPlankPack
        | GearKind::ChromeToasterPack
        | GearKind::QuicksandSandals
        | GearKind::TapDanceOxfords
        | GearKind::WreckingBallCrane
        | GearKind::AlpineCheeseWheel
        | GearKind::MaestroBaton
        | GearKind::TitanSlingshot => return PreviewRingPreset::Gold,
        _ => {}
    }
    let [r, g, b] = rgb_c;
    if g > r * 1.15 && g > b * 1.15 {
        PreviewRingPreset::Lime
    } else if b > 0.55 && r > 0.35 && g < 0.55 {
        PreviewRingPreset::Purple
    } else if r > 0.72 && g < 0.48 && b < 0.45 {
        PreviewRingPreset::Red
    } else if b > r * 1.10 && g > r * 0.85 {
        PreviewRingPreset::Cyan
    } else {
        PreviewRingPreset::Gold
    }
}

fn select_solid_accent_slot(rgb_c: [f32; 3], prefer_plasma: bool) -> PreviewSolidAccentSlot {
    let [r, g, b] = rgb_c;
    let peak = r.max(g).max(b);
    if peak < 0.36 {
        PreviewSolidAccentSlot::DarkSteel
    } else if b > r * 1.12 && g > r * 0.82 {
        if prefer_plasma {
            PreviewSolidAccentSlot::PlasmaCyan
        } else {
            PreviewSolidAccentSlot::CyanGlow
        }
    } else if r > 0.72 && g < 0.45 && b < 0.45 {
        PreviewSolidAccentSlot::RedHot
    } else if b > 0.55 && r > 0.40 && g < 0.55 {
        PreviewSolidAccentSlot::PurpleGlow
    } else if r > 0.80 && g > 0.78 && b > 0.65 {
        PreviewSolidAccentSlot::WarmCream
    } else {
        PreviewSolidAccentSlot::GoldGlow
    }
}

#[inline]
fn compute_preview_particle_glow(color_rgb: [f32; 3]) -> f32 {
    let max_c = color_rgb[0]
        .max(color_rgb[1])
        .max(color_rgb[2])
        .clamp(0.0, 1.0);
    let min_c = color_rgb[0]
        .min(color_rgb[1])
        .min(color_rgb[2])
        .clamp(0.0, 1.0);
    let sat = if max_c > 1e-4 {
        (max_c - min_c) / max_c
    } else {
        0.0
    };
    let vivid = (sat * 0.65 + max_c * 0.35).clamp(0.0, 1.0);
    PREVIEW_PARTICLE_MIN_GLOW + vivid * (PREVIEW_PARTICLE_MAX_GLOW - PREVIEW_PARTICLE_MIN_GLOW)
}

fn compute_preview_particle_basis(vel: Vector3, diameter: f32) -> Basis {
    let spd = vel.length();
    if spd <= PREVIEW_PARTICLE_STREAK_MIN_SPEED_MPS || !spd.is_finite() {
        return Basis::from_scale(Vector3::splat(diameter));
    }
    let stretch = (1.0 + (spd - PREVIEW_PARTICLE_STREAK_MIN_SPEED_MPS) * 0.38)
        .clamp(1.0, PREVIEW_PARTICLE_STREAK_MAX_RATIO);
    let transverse = diameter * (1.0 / stretch.sqrt()).clamp(0.68, 1.0);
    let [x, y, z] = orthonormal_basis_from_y([vel.x, vel.y, vel.z]);
    Basis::from_cols(
        to_vec3(x) * transverse,
        to_vec3(y) * (diameter * stretch),
        to_vec3(z) * transverse,
    )
}

/// Sanitizes preview frame delta time, mapping non-finite inputs to `0.0` and clamping to `[0.0, 0.05]`.
#[inline]
fn sanitize_preview_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0.0, 0.05)
    } else {
        0.0
    }
}

#[inline]
fn clamp_preview_ferret_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(PREVIEW_FERRET_SCALE_MIN, PREVIEW_FERRET_SCALE_MAX)
    } else {
        1.0
    }
}

/// Computes `(cam_pos_m, look_at_m)` for the 3D preview studio, smoothly pulling back and lifting
/// focus whenever `ferret_scale > 1.0` (e.g. `2.15x` `FerretzillaHood`) so giant wearables keep
/// generous headroom inside the viewport while normal and tiny scales (`<= 1.0`, including
/// `0.35x` `NanoNoodleHelmet`) preserve exact baseline framing for unmistakable scale contrast.
fn preview_camera_framing(ferret_scale: f32, camera_shake_m: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let extra = (clamp_preview_ferret_scale(ferret_scale) - 1.0).max(0.0);
    let cam_pos = [
        PREVIEW_CAM_POS_M[0] + camera_shake_m[0],
        PREVIEW_CAM_POS_M[1] + extra * PREVIEW_CAM_SCALE_PULL_Y_M + camera_shake_m[1],
        PREVIEW_CAM_POS_M[2] + extra * PREVIEW_CAM_SCALE_PULL_Z_M + camera_shake_m[2],
    ];
    let look_at = [
        PREVIEW_CAM_LOOK_AT_M[0],
        PREVIEW_CAM_LOOK_AT_M[1] + extra * PREVIEW_CAM_SCALE_LOOK_Y_M,
        PREVIEW_CAM_LOOK_AT_M[2],
    ];
    (cam_pos, look_at)
}

#[inline]
const fn time_tint_badge_text(mode: PreviewTimeTint) -> Option<&'static str> {
    match mode {
        PreviewTimeTint::None => None,
        PreviewTimeTint::SlowMo => Some("0.22× BULLET TIME"),
        PreviewTimeTint::Frozen => Some("TIME FROZEN • IMPACTS QUEUED"),
    }
}

fn write_cooldown_secs(buf: &mut String, cd_secs: f32) {
    let tenths = cd_secs * 10.0;
    if cd_secs < 1.0 && (tenths - tenths.round()).abs() > 0.05 {
        write_fmt(buf, format_args!("{cd_secs:.2}s"));
    } else {
        write_fmt(buf, format_args!("{cd_secs:.1}s"));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LoadoutDirtyKey {
    equipped_mask: GearMask,
    active_ability: Option<GearKind>,
    selected_kind: GearKind,
    active_tab: WardrobeTab,
    input_display_rev: u64,
}

// ---------------------------------------------------------------------------
// Pure-Rust Layout, Navigation & Vector Math Helpers
// ---------------------------------------------------------------------------

#[inline]
const fn tab_rect_px(idx: usize) -> [f32; 4] {
    let x0 = LEFT_PANE_X_PX + idx as f32 * (TAB_W_PX + TAB_GAP_X_PX);
    [x0, TAB_Y_PX, x0 + TAB_W_PX, TAB_Y_PX + TAB_H_PX]
}

#[inline]
const fn two_col_card_rect_px(index: usize) -> [f32; 4] {
    let col = index % 2;
    let row = index / 2;
    let x0 = col as f32 * (GRID_CARD_W_PX + GRID_GAP_X_PX);
    let y0 = row as f32 * (GRID_CARD_H_PX + GRID_GAP_Y_PX);
    [x0, y0, x0 + GRID_CARD_W_PX, y0 + GRID_CARD_H_PX]
}

#[inline]
const fn two_col_total_height_px(count: usize) -> f32 {
    let rows = count.div_ceil(2);
    if rows == 0 {
        0.0
    } else {
        rows as f32 * GRID_CARD_H_PX + (rows - 1) as f32 * GRID_GAP_Y_PX + 8.0
    }
}

#[inline]
const fn slot_mini_card_rect_px(slot_idx: usize) -> [f32; 4] {
    let x0 = SLOT_MINI_X0_PX + slot_idx as f32 * (SLOT_MINI_W_PX + SLOT_MINI_GAP_X_PX);
    [
        x0,
        SLOT_MINI_Y0_PX,
        x0 + SLOT_MINI_W_PX,
        SLOT_MINI_Y0_PX + SLOT_MINI_H_PX,
    ]
}

#[inline]
fn visible_items_for_tab(tab: WardrobeTab) -> &'static [GearKind] {
    match tab {
        WardrobeTab::All => &GearKind::ALL,
        WardrobeTab::Slot(slot) => GearKind::all_in_slot(slot),
    }
}

/// Computes the next selected index inside a 2-column grid for `(dx, dy)` arrow navigation.
fn step_grid_navigation(current: usize, len: usize, dx: i32, dy: i32) -> usize {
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

#[inline]
fn slot_accent_rgb(slot: GearSlot) -> [f32; 3] {
    match slot {
        GearSlot::Head => GOLD_RGB,
        GearSlot::Face => CYAN_RGB,
        GearSlot::Back => DANGER_RGB,
        GearSlot::Paws => EMERALD_RGB,
        GearSlot::Hand => VIOLET_RGB,
    }
}

#[inline]
fn normalize3_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if !len_sq.is_finite() || len_sq <= 1.0e-8 {
        return fallback;
    }
    let inv = len_sq.sqrt().recip();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Builds a right-handed orthonormal basis `[col_x, col_y, col_z]` whose `+Y` axis aligns with `dir`.
fn orthonormal_basis_from_y(dir: [f32; 3]) -> [[f32; 3]; 3] {
    let y = normalize3_or(dir, [0.0, 1.0, 0.0]);
    let ref_v = if y[1].abs() < 0.95 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let x = normalize3_or(cross3(ref_v, y), [1.0, 0.0, 0.0]);
    let z = normalize3_or(cross3(x, y), [0.0, 0.0, 1.0]);
    [x, y, z]
}

/// Builds a right-handed orthonormal camera basis `[col_x, col_y, col_z]` looking from `pos`
/// toward `target` down local `-Z` (matching Godot's `Camera3D` convention, safe before entering tree).
fn camera_look_axes(pos: [f32; 3], target: [f32; 3]) -> [[f32; 3]; 3] {
    let z = normalize3_or(
        [pos[0] - target[0], pos[1] - target[1], pos[2] - target[2]],
        [0.0, 0.0, 1.0],
    );
    let ref_up = if z[1].abs() < 0.95 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, -1.0]
    };
    let x = normalize3_or(cross3(ref_up, z), [1.0, 0.0, 0.0]);
    let y = normalize3_or(cross3(z, x), [0.0, 1.0, 0.0]);
    [x, y, z]
}

fn camera_look_transform(pos: [f32; 3], target: [f32; 3]) -> Transform3D {
    let [x, y, z] = camera_look_axes(pos, target);
    Transform3D::new(
        Basis::from_cols(to_vec3(x), to_vec3(y), to_vec3(z)),
        to_vec3(pos),
    )
}

#[inline]
fn write_fmt(buf: &mut String, args: Arguments<'_>) {
    if buf.write_fmt(args).is_err() {
        debug_assert!(false, "formatting into an in-memory String cannot fail");
    }
}

// ---------------------------------------------------------------------------
// Godot UI Styling & Node Structs
// ---------------------------------------------------------------------------

#[inline]
fn to_vec3(v: [f32; 3]) -> Vector3 {
    Vector3::new(v[0], v[1], v[2])
}

fn override_first_mesh_child(root: &mut Gd<Node3D>, mat: &Gd<Material>) {
    if let Some(child) = root.get_child(0)
        && let Ok(mut mi) = child.try_cast::<MeshInstance3D>()
    {
        mi.set_material_override(mat);
    }
}

#[inline]
fn slot_ink_rgb(slot: GearSlot) -> [f32; 3] {
    match slot {
        GearSlot::Head => GOLD_INK_RGB,
        GearSlot::Face => TEAL_INK_RGB,
        GearSlot::Back => BERRY_INK_RGB,
        GearSlot::Paws => LIME_INK_RGB,
        GearSlot::Hand => PURPLE_INK_RGB,
    }
}

#[inline]
fn slot_soft_bg_rgb(slot: GearSlot) -> [f32; 3] {
    match slot {
        GearSlot::Head => GOLD_BG_RGB,
        GearSlot::Face => CYAN_BG_RGB,
        GearSlot::Back => DANGER_BG_RGB,
        GearSlot::Paws => EMERALD_BG_RGB,
        GearSlot::Hand => VIOLET_BG_RGB,
    }
}

struct WardrobeStyles {
    common: CommonButtonStyles,
    card_normal: Gd<StyleBox>,
    card_equipped: Gd<StyleBox>,
    card_selected: Gd<StyleBox>,
    card_selected_equipped: Gd<StyleBox>,
    slot_empty: Gd<StyleBox>,
    slot_filled: Gd<StyleBox>,
    slot_active_v: Gd<StyleBox>,
    equip_btn_normal: Gd<StyleBox>,
    equip_btn_hover: Gd<StyleBox>,
    equip_btn_focus: Gd<StyleBox>,
    unequip_btn_normal: Gd<StyleBox>,
    unequip_btn_hover: Gd<StyleBox>,
    unequip_btn_focus: Gd<StyleBox>,
    bind_idle_normal: Gd<StyleBox>,
    bind_idle_hover: Gd<StyleBox>,
    bind_idle_focus: Gd<StyleBox>,
    bind_active_normal: Gd<StyleBox>,
    bind_active_hover: Gd<StyleBox>,
    bind_active_focus: Gd<StyleBox>,
    time_tint_slow_overlay: Gd<StyleBoxFlat>,
    time_tint_frozen_overlay: Gd<StyleBoxFlat>,
    time_badge_slow: Gd<StyleBoxFlat>,
    time_badge_frozen: Gd<StyleBoxFlat>,
    slot_pills: [Gd<StyleBoxFlat>; GearSlot::COUNT],
}

fn build_wardrobe_styles() -> WardrobeStyles {
    let slot_pills = std::array::from_fn(|idx| {
        let slot = GearSlot::ALL[idx];
        let col = slot_accent_rgb(slot);
        let bg = slot_soft_bg_rgb(slot);
        make_box_style(rgb(bg), rgb(col), BORDER_HAIRLINE_PX, RADIUS_PIN_PX, 0.0)
    });

    WardrobeStyles {
        common: CommonButtonStyles::new(2.0),
        card_normal: make_puffy_stylebox(PALETTE_CARD_IVORY, PuffyShape::RoundedCard, 0.0),
        card_equipped: make_puffy_stylebox(PALETTE_MINT_CARD, PuffyShape::RoundedCard, 0.0),
        card_selected: make_focus_style(rgb(GOLD_BG_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        card_selected_equipped: make_focus_style(rgb(EMERALD_BG_RGB), RADIUS_CARD_PX, 0.0).upcast(),
        slot_empty: make_puffy_stylebox(PALETTE_CREAM, PuffyShape::SlimPill, 0.0),
        slot_filled: make_puffy_stylebox(PALETTE_SAGE_SLOT, PuffyShape::SlimPill, 0.0),
        slot_active_v: make_puffy_stylebox(PALETTE_GOLD_CARD, PuffyShape::SlimPill, 0.0),
        equip_btn_normal: make_puffy_stylebox(PALETTE_LIME, PuffyShape::CompactPill, 4.0),
        equip_btn_hover: make_puffy_stylebox(PALETTE_TEAL, PuffyShape::CompactPill, 4.0),
        equip_btn_focus: make_focus_style(rgb(EMERALD_RGB), RADIUS_CARD_PX, 4.0).upcast(),
        unequip_btn_normal: make_puffy_stylebox(PALETTE_BERRY, PuffyShape::CompactPill, 4.0),
        unequip_btn_hover: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::CompactPill, 4.0),
        unequip_btn_focus: make_focus_style(rgb(DANGER_RGB), RADIUS_CARD_PX, 4.0).upcast(),
        bind_idle_normal: make_puffy_stylebox(PALETTE_TEAL, PuffyShape::CompactPill, 4.0),
        bind_idle_hover: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
        bind_idle_focus: make_focus_style(rgb(CYAN_RGB), RADIUS_CARD_PX, 4.0).upcast(),
        bind_active_normal: make_puffy_stylebox(PALETTE_GOLD, PuffyShape::CompactPill, 4.0),
        bind_active_hover: make_puffy_stylebox(PALETTE_COMBO, PuffyShape::CompactPill, 4.0),
        bind_active_focus: make_focus_style(rgb(GOLD_RGB), RADIUS_CARD_PX, 4.0).upcast(),
        time_tint_slow_overlay: make_box_style(
            rgba(CYAN_RGB, 0.14),
            rgba(CYAN_RGB, 0.96),
            BORDER_FOCUS_PX,
            RADIUS_SLOT_PX,
            0.0,
        ),
        time_tint_frozen_overlay: make_box_style(
            rgba(VIOLET_BG_RGB, 0.22),
            rgba(GOLD_RGB, 0.98),
            BORDER_FOCUS_PX,
            RADIUS_SLOT_PX,
            0.0,
        ),
        time_badge_slow: make_box_style(
            rgb(CYAN_BG_RGB),
            rgb(CYAN_RGB),
            BORDER_STANDARD_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
        time_badge_frozen: make_box_style(
            rgb(VIOLET_BG_RGB),
            rgb(GOLD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
        slot_pills,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ItemCardVisualState {
    selected: bool,
    equipped: bool,
    is_active_v: bool,
}

struct ItemCardNodes {
    button: Gd<Button>,
    name_label: Gd<Label>,
    equipped_badge: Gd<Panel>,
    active_badge: Gd<Panel>,
    active_badge_label: Gd<Label>,
    last_visual_state: ItemCardVisualState,
    last_badge_input_rev: Option<u64>,
}

struct SlotMiniCardNodes {
    button: Gd<Button>,
    header_label: Gd<Label>,
    active_star_icon: Gd<TextureRect>,
    item_label: Gd<Label>,
}

struct PreviewParticle {
    pos: Vector3,
    vel: Vector3,
    color: Color,
    glow: f32,
    diameter: f32,
    life: f32,
    max_life: f32,
}

struct PreviewStickySlot {
    splatien: Gd<Node3D>,
    charge_orb: Gd<Node3D>,
    banana_peel: Gd<Node3D>,
    rocket: Gd<Node3D>,
    mime_wall: Gd<Node3D>,
    cryo_cube: Gd<Node3D>,
    soap_bubble: Gd<Node3D>,
    red_laser_dot: Gd<Node3D>,
    vending_machine: Gd<Node3D>,
    tectonic_pillar: Gd<Node3D>,
    snap_brick: Gd<Node3D>,
    portal_hoop: Gd<Node3D>,
    mjolnir: Gd<Node3D>,
    ufo_saucer: Gd<Node3D>,
    jump_pad: Gd<Node3D>,
    helium_balloon: Gd<Node3D>,
    meatball: Gd<Node3D>,
    boomerang_disc: Gd<Node3D>,
    tube_man: Gd<Node3D>,
    stanchion_post: Gd<Node3D>,
    custard_pie: Gd<Node3D>,
    cement_puddle: Gd<Node3D>,
    light_wall: Gd<Node3D>,
    chicken: Gd<Node3D>,
    rainbow_candy: Gd<Node3D>,
    popcorn_burst: Gd<Node3D>,
    dirt_clod: Gd<Node3D>,
    haunted_ghost_prop: Gd<Node3D>,
    active_mode: Option<StickyVisualMode>,
}

impl PreviewStickySlot {
    fn attach_hidden(stage_root: &mut Gd<Node3D>, mut node: Gd<Node3D>, name: &str) -> Gd<Node3D> {
        node.set_name(name);
        node.set_visible(false);
        stage_root.add_child(&node);
        node
    }

    fn new(
        stage_root: &mut Gd<Node3D>,
        idx: usize,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let splatien = Self::attach_hidden(
            stage_root,
            build_splatien_octopus_node(mats, mesh_cache),
            &format!("PreviewStickySplatien{idx}"),
        );
        let charge_orb = Self::attach_hidden(
            stage_root,
            build_preview_charge_orb(idx, mats, mesh_cache),
            &format!("PreviewStickyChargeOrb{idx}"),
        );
        let banana_peel = Self::attach_hidden(
            stage_root,
            build_preview_banana_peel(mats, mesh_cache),
            &format!("PreviewStickyBananaPeel{idx}"),
        );
        let rocket = Self::attach_hidden(
            stage_root,
            build_preview_rocket(idx, mats, mesh_cache),
            &format!("PreviewStickyRocket{idx}"),
        );
        let mut mime_wall = Self::attach_hidden(
            stage_root,
            build_mime_wall_frame_node(mats, mesh_cache),
            &format!("PreviewStickyMimeWall{idx}"),
        );
        override_first_mesh_child(
            &mut mime_wall,
            &vfx_shaders.wall_mime_shimmer.clone().upcast::<Material>(),
        );
        let cryo_cube = Self::attach_hidden(
            stage_root,
            build_preview_cryo_cube(mats, mesh_cache),
            &format!("PreviewStickyCryoCube{idx}"),
        );
        let mut soap_bubble = Self::attach_hidden(
            stage_root,
            build_soap_bubble_node(mats, mesh_cache),
            &format!("PreviewStickySoapBubble{idx}"),
        );
        apply_material_recursive(
            &mut soap_bubble,
            &vfx_shaders
                .dome_soap_iridescent
                .clone()
                .upcast::<Material>(),
        );
        let red_laser_dot = Self::attach_hidden(
            stage_root,
            build_preview_red_laser_dot(mats, mesh_cache),
            &format!("PreviewStickyRedLaserDot{idx}"),
        );
        let vending_machine = Self::attach_hidden(
            stage_root,
            build_vending_machine_node(mats, mesh_cache),
            &format!("PreviewStickyVendingMachine{idx}"),
        );
        let tectonic_pillar = Self::attach_hidden(
            stage_root,
            build_tectonic_pillar_node(mats, mesh_cache),
            &format!("PreviewStickyTectonicPillar{idx}"),
        );
        let snap_brick = Self::attach_hidden(
            stage_root,
            build_snap_brick_node(idx, mats, mesh_cache),
            &format!("PreviewStickySnapBrick{idx}"),
        );
        let mut portal_hoop = Self::attach_hidden(
            stage_root,
            build_portal_hoop_node(idx != 0, mats, mesh_cache),
            &format!("PreviewStickyPortalHoop{idx}"),
        );
        let portal_mat: Gd<Material> = if idx == 0 {
            vfx_shaders.portal_orange.clone().upcast()
        } else {
            vfx_shaders.portal_teal.clone().upcast()
        };
        apply_material_recursive(&mut portal_hoop, &portal_mat);
        let mjolnir = Self::attach_hidden(
            stage_root,
            build_mjolnir_world_node(mats, mesh_cache),
            &format!("PreviewStickyMjolnir{idx}"),
        );
        let ufo_saucer = Self::attach_hidden(
            stage_root,
            build_ufo_saucer_node(mats, mesh_cache),
            &format!("PreviewStickyUfoSaucer{idx}"),
        );
        let jump_pad = Self::attach_hidden(
            stage_root,
            build_jump_pad_node(mats, mesh_cache),
            &format!("PreviewStickyJumpPad{idx}"),
        );
        let helium_balloon = Self::attach_hidden(
            stage_root,
            build_helium_balloon_node(idx, mats, mesh_cache),
            &format!("PreviewStickyHeliumBalloon{idx}"),
        );
        let meatball = Self::attach_hidden(
            stage_root,
            build_meatball_node(mats, mesh_cache),
            &format!("PreviewStickyMeatball{idx}"),
        );
        let boomerang_disc = Self::attach_hidden(
            stage_root,
            build_boomerang_disc_node(mats, mesh_cache),
            &format!("PreviewStickyBoomerangDisc{idx}"),
        );
        let tube_man = Self::attach_hidden(
            stage_root,
            build_tube_man_node(mats, mesh_cache),
            &format!("PreviewStickyTubeMan{idx}"),
        );
        let stanchion_post = Self::attach_hidden(
            stage_root,
            build_stanchion_post_node(mats, mesh_cache),
            &format!("PreviewStickyStanchionPost{idx}"),
        );
        let custard_pie = Self::attach_hidden(
            stage_root,
            build_custard_pie_node(mats, mesh_cache),
            &format!("PreviewStickyCustardPie{idx}"),
        );
        let cement_puddle = Self::attach_hidden(
            stage_root,
            build_cement_puddle_node(mats, mesh_cache),
            &format!("PreviewStickyCementPuddle{idx}"),
        );
        let mut light_wall = Self::attach_hidden(
            stage_root,
            build_light_wall_segment_node(mats, mesh_cache),
            &format!("PreviewStickyLightWall{idx}"),
        );
        override_first_mesh_child(
            &mut light_wall,
            &vfx_shaders
                .wall_hard_light_cyan
                .clone()
                .upcast::<Material>(),
        );
        let chicken = Self::attach_hidden(
            stage_root,
            build_preview_chicken(mats, mesh_cache),
            &format!("PreviewStickyChicken{idx}"),
        );
        let rainbow_candy = Self::attach_hidden(
            stage_root,
            build_preview_rainbow_candy(idx, mats, mesh_cache),
            &format!("PreviewStickyRainbowCandy{idx}"),
        );
        let popcorn_burst = Self::attach_hidden(
            stage_root,
            build_preview_popcorn_burst(idx, mats, mesh_cache),
            &format!("PreviewStickyPopcornBurst{idx}"),
        );
        let dirt_clod = Self::attach_hidden(
            stage_root,
            build_preview_dirt_clod(idx, mats, mesh_cache),
            &format!("PreviewStickyDirtClod{idx}"),
        );
        let haunted_ghost_prop = Self::attach_hidden(
            stage_root,
            build_preview_haunted_ghost_prop(idx, mats, mesh_cache),
            &format!("PreviewStickyHauntedGhostProp{idx}"),
        );

        Self {
            splatien,
            charge_orb,
            banana_peel,
            rocket,
            mime_wall,
            cryo_cube,
            soap_bubble,
            red_laser_dot,
            vending_machine,
            tectonic_pillar,
            snap_brick,
            portal_hoop,
            mjolnir,
            ufo_saucer,
            jump_pad,
            helium_balloon,
            meatball,
            boomerang_disc,
            tube_man,
            stanchion_post,
            custard_pie,
            cement_puddle,
            light_wall,
            chicken,
            rainbow_candy,
            popcorn_burst,
            dirt_clod,
            haunted_ghost_prop,
            active_mode: None,
        }
    }

    fn node_for_mode_mut(&mut self, mode: StickyVisualMode) -> &mut Gd<Node3D> {
        match mode {
            StickyVisualMode::Splatien => &mut self.splatien,
            StickyVisualMode::ChargeOrb => &mut self.charge_orb,
            StickyVisualMode::BananaPeel => &mut self.banana_peel,
            StickyVisualMode::FireworkRocket => &mut self.rocket,
            StickyVisualMode::MimeWall => &mut self.mime_wall,
            StickyVisualMode::CryoIceCube => &mut self.cryo_cube,
            StickyVisualMode::SoapBubble => &mut self.soap_bubble,
            StickyVisualMode::RedLaserDot => &mut self.red_laser_dot,
            StickyVisualMode::VendingMachine => &mut self.vending_machine,
            StickyVisualMode::TectonicPillar => &mut self.tectonic_pillar,
            StickyVisualMode::SnapBrick => &mut self.snap_brick,
            StickyVisualMode::PortalHoop => &mut self.portal_hoop,
            StickyVisualMode::MjolnirHammer => &mut self.mjolnir,
            StickyVisualMode::UfoSaucer => &mut self.ufo_saucer,
            StickyVisualMode::JumpPad => &mut self.jump_pad,
            StickyVisualMode::HeliumBalloon => &mut self.helium_balloon,
            StickyVisualMode::Meatball => &mut self.meatball,
            StickyVisualMode::BoomerangDisc => &mut self.boomerang_disc,
            StickyVisualMode::TubeMan => &mut self.tube_man,
            StickyVisualMode::StanchionPost => &mut self.stanchion_post,
            StickyVisualMode::CustardPie => &mut self.custard_pie,
            StickyVisualMode::CementPuddle => &mut self.cement_puddle,
            StickyVisualMode::LightWall => &mut self.light_wall,
            StickyVisualMode::Chicken => &mut self.chicken,
            StickyVisualMode::RainbowCandy => &mut self.rainbow_candy,
            StickyVisualMode::PopcornBurst => &mut self.popcorn_burst,
            StickyVisualMode::DirtClod => &mut self.dirt_clod,
            StickyVisualMode::HauntedGhostProp => &mut self.haunted_ghost_prop,
        }
    }

    fn hide_active(&mut self) {
        if let Some(prev_mode) = self.active_mode.take() {
            let prev_node = self.node_for_mode_mut(prev_mode);
            if prev_node.is_instance_valid() {
                prev_node.set_visible(false);
            }
        }
    }

    fn set_active_mode(&mut self, mode: StickyVisualMode) -> bool {
        if self.active_mode != Some(mode) {
            if let Some(prev_mode) = self.active_mode.replace(mode) {
                let prev_node = self.node_for_mode_mut(prev_mode);
                if prev_node.is_instance_valid() {
                    prev_node.set_visible(false);
                }
            }
            let next_node = self.node_for_mode_mut(mode);
            if !next_node.is_instance_valid() {
                self.active_mode = None;
                return false;
            }
            next_node.set_visible(true);
            return true;
        }
        if !self.node_for_mode_mut(mode).is_instance_valid() {
            self.active_mode = None;
            return false;
        }
        true
    }

    fn apply_pose(
        &mut self,
        idx: usize,
        mode: StickyVisualMode,
        st: PreviewStickyPose,
        frame: &PreviewFrame,
    ) {
        if !self.set_active_mode(mode) {
            return;
        }
        let pos = to_vec3(st.pos_m);
        let wiggle = st.pulse_t - 0.5;
        let sign = if idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        let t = frame.cycle_time_secs;

        match mode {
            StickyVisualMode::Splatien => {
                let s = (PREVIEW_SPLATIEN_BASE_SCALE * st.scale).clamp(0.10, 3.0);
                self.splatien.set_position(pos);
                self.splatien.set_rotation(Vector3::new(
                    wiggle * 0.24,
                    wiggle * 0.36 * sign,
                    wiggle * 0.42 * sign,
                ));
                self.splatien.set_scale(Vector3::new(
                    s * (1.0 + wiggle * 0.14),
                    s * (1.0 - wiggle * 0.12),
                    s * (1.0 + wiggle * 0.14),
                ));
            }
            StickyVisualMode::ChargeOrb => {
                let pulse = 1.0 + st.pulse_t * 0.26;
                let s = (st.scale * pulse).clamp(0.10, 3.0);
                self.charge_orb.set_position(pos);
                self.charge_orb.set_rotation(Vector3::new(
                    t * 3.8 + idx as f32,
                    t * 5.2 + idx as f32 * 1.3,
                    0.0,
                ));
                self.charge_orb.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::BananaPeel => {
                let s = (PREVIEW_BANANA_BASE_SCALE * st.scale).clamp(0.10, 3.0);
                self.banana_peel.set_position(pos);
                self.banana_peel.set_rotation(Vector3::new(
                    0.0,
                    idx as f32 * 1.15 + wiggle * 0.16,
                    0.0,
                ));
                self.banana_peel.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::FireworkRocket => {
                let s = (PREVIEW_ROCKET_BASE_SCALE * st.scale).clamp(0.10, 3.0);
                self.rocket.set_position(pos);
                self.rocket.set_rotation(Vector3::new(
                    t * 9.0 + idx as f32 * 2.0,
                    wiggle * 0.32,
                    wiggle * 0.44,
                ));
                self.rocket.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::MimeWall => {
                // Canonical wall faces +Z; rotate Y=PI/2 so it blocks the X path between ferret & dummy.
                let s = (PREVIEW_MIME_WALL_BASE_SCALE * st.scale).clamp(0.08, 2.0);
                let shimmer = (t * 8.0).sin() * 0.015 * st.pulse_t;
                self.mime_wall.set_position(pos);
                self.mime_wall.set_rotation(Vector3::new(
                    0.0,
                    std::f32::consts::FRAC_PI_2 - 0.12,
                    shimmer,
                ));
                self.mime_wall.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::CryoIceCube => {
                let s = st.scale.clamp(0.10, 3.0);
                self.cryo_cube.set_position(pos);
                self.cryo_cube
                    .set_rotation(Vector3::new(0.0, t * 1.2 + idx as f32 * 0.65, 0.0));
                self.cryo_cube.set_scale(Vector3::new(
                    PREVIEW_CRYO_CUBE_BASE_SCALE[0] * s,
                    PREVIEW_CRYO_CUBE_BASE_SCALE[1] * s,
                    PREVIEW_CRYO_CUBE_BASE_SCALE[2] * s,
                ));
            }
            StickyVisualMode::SoapBubble => {
                let s = (PREVIEW_BUBBLE_BASE_SCALE * st.scale).clamp(0.10, 3.0);
                let wob = (t * 6.5 + idx as f32 * 1.9).sin() * 0.065;
                self.soap_bubble.set_position(pos);
                self.soap_bubble
                    .set_rotation(Vector3::new(t * 0.8 + idx as f32, t * 1.1, 0.0));
                self.soap_bubble.set_scale(Vector3::new(
                    s * (1.0 + wob),
                    s * (1.0 - wob),
                    s * (1.0 + wob * 0.6),
                ));
            }
            StickyVisualMode::RedLaserDot => {
                let pulse = 1.0 + (t * 18.0).sin() * 0.16;
                let s = (PREVIEW_RED_DOT_BASE_SCALE * st.scale * pulse).clamp(0.10, 2.5);
                self.red_laser_dot.set_position(pos);
                self.red_laser_dot
                    .set_rotation(Vector3::new(0.0, t * 5.5, 0.0));
                self.red_laser_dot.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::VendingMachine => {
                // Canonical vending machine front faces +Z (toward studio camera) grounded at y = 0.
                let s = (PREVIEW_VENDING_BASE_SCALE * st.scale).clamp(0.10, 2.0);
                let squash = (st.pulse_t * 0.15).clamp(0.0, 0.16);
                self.vending_machine.set_position(pos);
                self.vending_machine
                    .set_rotation(Vector3::new(0.0, -0.22, 0.0));
                self.vending_machine.set_scale(Vector3::new(
                    s * (1.0 + squash),
                    s * (1.0 - squash),
                    s * (1.0 + squash),
                ));
            }
            StickyVisualMode::TectonicPillar => {
                // Canonical ramp ascends along local +Z; rotate Y=PI/2 to ascend left-to-right (+X).
                let s = (PREVIEW_TECTONIC_BASE_SCALE * st.scale).clamp(0.08, 2.0);
                self.tectonic_pillar.set_position(pos);
                self.tectonic_pillar.set_rotation(Vector3::new(
                    0.0,
                    std::f32::consts::FRAC_PI_2,
                    0.0,
                ));
                self.tectonic_pillar.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::SnapBrick => {
                const BRICK_YAWS_RAD: [f32; PREVIEW_STICKY_COUNT] = [0.38, -0.52, 0.94];
                let s = (PREVIEW_SNAP_BRICK_BASE_SCALE * st.scale).clamp(0.10, 2.5);
                let rattle = if st.pulse_t > 0.0 {
                    (t * 28.0).sin() * 0.14
                } else {
                    0.0
                };
                self.snap_brick.set_position(pos);
                self.snap_brick.set_rotation(Vector3::new(
                    rattle,
                    BRICK_YAWS_RAD[idx % PREVIEW_STICKY_COUNT],
                    -rattle,
                ));
                self.snap_brick.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::PortalHoop => {
                // Orange (slot 0) catches falling targets from above; Teal (slot 1) shoots them +X.
                let s = (PREVIEW_PORTAL_HOOP_BASE_SCALE * st.scale).clamp(0.06, 1.5);
                self.portal_hoop.set_position(pos);
                if idx == 0 {
                    self.portal_hoop
                        .set_rotation(Vector3::new(-1.02, 0.16, t * 2.0));
                } else {
                    self.portal_hoop.set_rotation(Vector3::new(
                        0.0,
                        std::f32::consts::FRAC_PI_2 - 0.34,
                        -t * 2.0,
                    ));
                }
                self.portal_hoop.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::MjolnirHammer => {
                let s = (PREVIEW_MJOLNIR_BASE_SCALE * st.scale).clamp(0.10, 2.5);
                self.mjolnir.set_position(pos);
                // Phase 1 plants Mjolnir upright pinning the dummy; phases 0 & 2 spin in flight.
                if frame.phase_idx == 1 {
                    let jitter = (t * 20.0).sin() * 0.03;
                    self.mjolnir.set_rotation(Vector3::new(jitter, 0.28, 0.0));
                } else {
                    self.mjolnir
                        .set_rotation(Vector3::new(0.0, 0.22, -t * 11.0));
                }
                self.mjolnir.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::UfoSaucer => {
                let s = (PREVIEW_UFO_SAUCER_BASE_SCALE * st.scale).clamp(0.10, 2.0);
                self.ufo_saucer.set_position(pos);
                self.ufo_saucer.set_rotation(Vector3::new(
                    (t * 3.5).sin() * 0.08,
                    t * 2.8,
                    (t * 2.7).cos() * 0.06,
                ));
                self.ufo_saucer.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::JumpPad => {
                // Canonical jump pad angles forward along +Z; rotate Y=PI/2 to launch toward +X.
                let s = (PREVIEW_JUMP_PAD_BASE_SCALE * st.scale).clamp(0.08, 2.0);
                let recoil = (st.pulse_t * std::f32::consts::PI).sin() * 0.14;
                self.jump_pad.set_position(pos);
                self.jump_pad
                    .set_rotation(Vector3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0));
                self.jump_pad.set_scale(Vector3::new(
                    s * (1.0 - recoil * 0.35),
                    s * (1.0 + recoil),
                    s * (1.0 - recoil * 0.35),
                ));
            }
            StickyVisualMode::HeliumBalloon => {
                let s = (PREVIEW_HELIUM_BALLOON_BASE_SCALE * st.scale).clamp(0.08, 2.0);
                let phase = idx as f32 * 1.45;
                self.helium_balloon.set_position(pos);
                self.helium_balloon.set_rotation(Vector3::new(
                    (t * 2.6 + phase).sin() * 0.12,
                    t * 0.65 + phase,
                    (t * 3.1 + phase).cos() * 0.10,
                ));
                self.helium_balloon.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::Meatball => {
                // Diameter 1.10 m * scale 0.62 -> radius 0.341 m matching floor-rolling pos_m.y.
                let s = (PREVIEW_MEATBALL_BASE_SCALE * st.scale).clamp(0.10, 2.5);
                self.meatball.set_position(pos);
                self.meatball.set_rotation(Vector3::new(
                    (t * 3.0 + idx as f32).sin() * 0.25,
                    idx as f32 * 0.9,
                    -t * 9.5 - idx as f32 * 1.1,
                ));
                self.meatball.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::BoomerangDisc => {
                let s = (PREVIEW_BOOMERANG_DISC_BASE_SCALE * st.scale).clamp(0.10, 2.0);
                self.boomerang_disc.set_position(pos);
                self.boomerang_disc.set_rotation(Vector3::new(
                    0.24 + (t * 6.0).sin() * 0.08,
                    t * 16.0,
                    (t * 5.0).cos() * 0.10,
                ));
                self.boomerang_disc.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::TubeMan => {
                // Grounded at y = 0, facing +Z toward studio camera with lively car-lot flail.
                let s = (PREVIEW_TUBE_MAN_BASE_SCALE * st.scale).clamp(0.08, 1.5);
                let flail = 0.25 + st.pulse_t.clamp(0.0, 1.0) * 0.85;
                self.tube_man.set_position(pos);
                self.tube_man.set_rotation(Vector3::new(
                    (t * 9.0).sin() * 0.14 * flail,
                    (t * 4.5).sin() * 0.32 * flail,
                    (t * 11.5).cos() * 0.24 * flail,
                ));
                self.tube_man.set_scale(Vector3::new(
                    s * (1.0 + (t * 14.0).sin() * 0.06 * flail),
                    s,
                    s * (1.0 - (t * 14.0).sin() * 0.06 * flail),
                ));
            }
            StickyVisualMode::StanchionPost => {
                // Canonical post rope extends +X; flip slot 1 by PI so both ropes bridge inward.
                let s = (PREVIEW_STANCHION_BASE_SCALE * st.scale).clamp(0.10, 2.0);
                let yaw = if idx == 0 { 0.0 } else { std::f32::consts::PI };
                let sway = (t * 10.0 + idx as f32).sin() * 0.06 * st.pulse_t;
                self.stanchion_post.set_position(pos);
                self.stanchion_post
                    .set_rotation(Vector3::new(sway, yaw, 0.0));
                self.stanchion_post.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::CustardPie => {
                let s = (PREVIEW_CUSTARD_PIE_BASE_SCALE * st.scale).clamp(0.10, 2.5);
                self.custard_pie.set_position(pos);
                if st.pulse_t >= 0.99 {
                    // Cream-splat squash flat against the target dummy's face.
                    self.custard_pie.set_rotation(Vector3::new(
                        0.0,
                        0.0,
                        std::f32::consts::FRAC_PI_2,
                    ));
                    self.custard_pie
                        .set_scale(Vector3::new(s * 1.15, s * 0.42, s * 1.15));
                } else {
                    self.custard_pie.set_rotation(Vector3::new(
                        0.12,
                        t * 4.5,
                        -0.22 - st.pulse_t * 0.45,
                    ));
                    self.custard_pie.set_scale(Vector3::splat(s));
                }
            }
            StickyVisualMode::CementPuddle => {
                let s = (PREVIEW_CEMENT_PUDDLE_BASE_SCALE * st.scale).clamp(0.08, 1.5);
                let ripple = 1.0 + (t * 8.0 + idx as f32).sin() * 0.03 * st.pulse_t.clamp(0.0, 1.0);
                self.cement_puddle.set_position(pos);
                self.cement_puddle
                    .set_rotation(Vector3::new(0.0, idx as f32 * 1.45, 0.0));
                self.cement_puddle
                    .set_scale(Vector3::new(s * ripple, s, s * ripple));
            }
            StickyVisualMode::LightWall => {
                // Canonical 2.20 m ribbon spans local X; yaw 0.85 rad (~49°, matching atan2(0.34, 0.30))
                // joins the 3 diagonal segments into a broadside glowing cyan Tron wall facing the camera.
                let s = st.scale.clamp(0.10, 2.0);
                let shimmer = 1.0 + (st.pulse_t - 0.5) * 0.08;
                self.light_wall.set_position(pos);
                self.light_wall
                    .set_rotation(Vector3::new(0.0, PREVIEW_LIGHT_WALL_YAW_RAD, 0.0));
                self.light_wall.set_scale(Vector3::new(
                    PREVIEW_LIGHT_WALL_BASE_SCALE[0] * s,
                    PREVIEW_LIGHT_WALL_BASE_SCALE[1] * s * shimmer,
                    PREVIEW_LIGHT_WALL_BASE_SCALE[2] * s,
                ));
            }
            StickyVisualMode::Chicken => {
                // Canonical `NpcRole::Chicken` faces +Z; rotate Y=PI/2 to charge left-to-right (+X).
                let s = (PREVIEW_CHICKEN_BASE_SCALE * st.scale).clamp(0.10, 2.5);
                let stride = (t * 16.0 + idx as f32 * 1.7).sin();
                self.chicken.set_position(pos);
                self.chicken.set_rotation(Vector3::new(
                    0.12 + stride * 0.14,
                    std::f32::consts::FRAC_PI_2 + stride * 0.12,
                    stride * 0.16 * sign,
                ));
                self.chicken.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::RainbowCandy => {
                let s = (PREVIEW_RAINBOW_CANDY_BASE_SCALE * st.scale).clamp(0.10, 2.5);
                let spin = t * 6.0 + idx as f32 * 1.9;
                self.rainbow_candy.set_position(pos);
                self.rainbow_candy
                    .set_rotation(Vector3::new(spin * 0.7, spin, spin * 0.5 * sign));
                self.rainbow_candy.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::PopcornBurst => {
                let pop = 1.0 + st.pulse_t * 0.22;
                let s = (PREVIEW_POPCORN_BASE_SCALE * st.scale * pop).clamp(0.10, 2.5);
                self.popcorn_burst.set_position(pos);
                self.popcorn_burst.set_rotation(Vector3::new(
                    t * 4.5 + idx as f32,
                    t * 6.2 + idx as f32 * 1.4,
                    wiggle * 0.5,
                ));
                self.popcorn_burst.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::DirtClod => {
                let s = (PREVIEW_DIRT_CLOD_BASE_SCALE * st.scale).clamp(0.10, 2.5);
                self.dirt_clod.set_position(pos);
                self.dirt_clod.set_rotation(Vector3::new(
                    t * 8.5 + idx as f32 * 1.3,
                    t * 5.2,
                    -t * 7.0 * sign,
                ));
                self.dirt_clod.set_scale(Vector3::splat(s));
            }
            StickyVisualMode::HauntedGhostProp => {
                let s = (PREVIEW_GHOST_PROP_BASE_SCALE * st.scale).clamp(0.10, 2.5);
                let sway = (t * 8.5 + idx as f32 * 2.1).sin();
                self.haunted_ghost_prop.set_position(pos);
                self.haunted_ghost_prop.set_rotation(Vector3::new(
                    sway * 0.14,
                    0.28 * sign + sway * 0.22,
                    -sway * 0.18,
                ));
                self.haunted_ghost_prop.set_scale(Vector3::new(
                    s * (1.0 + sway * 0.06),
                    s * (1.0 - sway * 0.05),
                    s * (1.0 + sway * 0.06),
                ));
            }
        }
    }
}

struct PreviewSolidMaterials {
    dark_steel: Gd<Material>,
    gold_glow: Gd<Material>,
    cyan_glow: Gd<Material>,
    red_hot: Gd<Material>,
    purple_glow: Gd<Material>,
    warm_cream: Gd<Material>,
    plasma_cyan: Gd<Material>,
}

impl PreviewSolidMaterials {
    fn from_palettes(mats: &MaterialPalette, vfx_shaders: &VfxShaderPalette) -> Self {
        Self {
            dark_steel: mats.steel_dark.clone().upcast(),
            gold_glow: mats.hoard_glow.clone().upcast(),
            cyan_glow: mats.crystal_cyan.clone().upcast(),
            red_hot: mats.cup_red.clone().upcast(),
            purple_glow: mats.musician_purple.clone().upcast(),
            warm_cream: mats.cup_white.clone().upcast(),
            plasma_cyan: vfx_shaders.beam_lightning_cyan.clone().upcast(),
        }
    }

    fn get(&self, slot: PreviewSolidAccentSlot) -> &Gd<Material> {
        match slot {
            PreviewSolidAccentSlot::DarkSteel => &self.dark_steel,
            PreviewSolidAccentSlot::GoldGlow => &self.gold_glow,
            PreviewSolidAccentSlot::CyanGlow => &self.cyan_glow,
            PreviewSolidAccentSlot::RedHot => &self.red_hot,
            PreviewSolidAccentSlot::PurpleGlow => &self.purple_glow,
            PreviewSolidAccentSlot::WarmCream => &self.warm_cream,
            PreviewSolidAccentSlot::PlasmaCyan => &self.plasma_cyan,
        }
    }
}

/// Isolated GPU `SubViewport` stage rendering the live ferret rig, wearable, props, dummy & VFX.
struct PreviewStage3D {
    container: Gd<SubViewportContainer>,
    viewport: Gd<SubViewport>,
    world_env: Option<Gd<WorldEnvironment>>,
    stage_root: Gd<Node3D>,
    camera: Gd<Camera3D>,
    accent_light: Gd<OmniLight3D>,
    accent_burst_energy: f32,
    accent_burst_pos: Vector3,
    accent_burst_color: Color,
    vfx_shaders: VfxShaderPalette,
    solid_mats: PreviewSolidMaterials,
    ferret_rig: FerretRig,
    gear_visuals: GearVisualSet,
    animator: FerretAnimator,
    props: [Gd<MeshInstance3D>; PREVIEW_PROP_COUNT],
    dummy: Gd<MeshInstance3D>,
    sticky_slots: [PreviewStickySlot; PREVIEW_STICKY_COUNT],
    beam_mesh: Gd<MeshInstance3D>,
    last_beam_preset: PreviewBeamPreset,
    ring_mesh: Gd<MeshInstance3D>,
    last_ring_preset: PreviewRingPreset,
    dome_mesh: Gd<MeshInstance3D>,
    last_dome_preset: PreviewDomePreset,
    hamster_dome_accent: Gd<Node3D>,
    katamari_dome_accent: Gd<Node3D>,
    active_dome_mode: DomeVisualMode,
    projectile_mesh: Gd<MeshInstance3D>,
    last_proj_slot: PreviewSolidAccentSlot,
    tether_mesh: Gd<MeshInstance3D>,
    last_tether_slot: PreviewSolidAccentSlot,
    cone_mesh: Gd<MeshInstance3D>,
    last_cone_preset: PreviewConePreset,
    _particle_mm_node: Gd<MultiMeshInstance3D>,
    particle_mm: Gd<MultiMesh>,
    particles: Vec<PreviewParticle>,
    rng_state: u32,
}

impl PreviewStage3D {
    fn new(
        parent: &mut Gd<Control>,
        initial_kind: GearKind,
        ferret_assets: &FerretSharedAssets,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let mut container = SubViewportContainer::new_alloc();
        container.set_name("WardrobePreviewViewportContainer");
        container.set_position(Vector2::new(2.0, 2.0));
        container.set_size(Vector2::new(PREVIEW_VP_W_PX as f32, PREVIEW_VP_H_PX as f32));
        container.set_stretch(true);
        container.set_mouse_filter(MouseFilter::IGNORE);

        let mut viewport = SubViewport::new_alloc();
        viewport.set_name("WardrobePreviewViewport");
        viewport.set_size(Vector2i::new(PREVIEW_VP_W_PX, PREVIEW_VP_H_PX));
        viewport.set_use_own_world_3d(true);
        viewport.set_handle_input_locally(false);
        viewport.set_msaa_3d(if crate::game::settings::is_mobile_platform_os() {
            Msaa::DISABLED
        } else {
            Msaa::MSAA_2X
        });
        viewport.set_update_mode(SubViewportUpdateMode::DISABLED);

        // Sunny storybook island sky & AGX tonemap matching `Environment_island` and `sky.res`.
        let world_env = if RenderingServer::singleton()
            .get_rendering_device()
            .is_some()
        {
            let mut env = Environment::new_gd();
            if let Some(sky_mat) = ResourceLoader::singleton()
                .load(SKY_MAT_PATH)
                .and_then(|r| r.try_cast::<ShaderMaterial>().ok())
            {
                let mut sky = Sky::new_gd();
                sky.set_material(&sky_mat);
                env.set_background(BgMode::SKY);
                env.set_sky(&sky);
                env.set_ambient_source(AmbientSource::SKY);
                env.set_ambient_light_sky_contribution(0.72);
                env.set_ambient_light_color(Color::from_rgb(0.60, 0.78, 0.96));
                env.set_ambient_light_energy(0.42);
            } else {
                env.set_background(BgMode::COLOR);
                env.set_bg_color(Color::from_rgb(0.18, 0.58, 0.94));
                env.set_ambient_source(AmbientSource::COLOR);
                env.set_ambient_light_color(Color::from_rgb(0.96, 0.94, 0.90));
                env.set_ambient_light_energy(0.62);
            }
            env.set_tonemapper(ToneMapper::AGX);
            env.set_tonemap_exposure(PREVIEW_ENV_TONEMAP_EXPOSURE);
            env.set_tonemap_agx_white(PREVIEW_ENV_AGX_WHITE);
            env.set_tonemap_agx_contrast(PREVIEW_ENV_AGX_CONTRAST);
            env.set_glow_enabled(true);
            env.set_glow_normalized(true);
            env.set_glow_intensity(PREVIEW_ENV_GLOW_INTENSITY);
            env.set_glow_bloom(PREVIEW_ENV_GLOW_BLOOM);
            env.set_glow_hdr_bleed_threshold(PREVIEW_ENV_GLOW_HDR_THRESHOLD);
            env.set_glow_blend_mode(GlowBlendMode::SCREEN);

            let mut we = WorldEnvironment::new_alloc();
            we.set_name("WardrobePreviewEnv");
            we.set_environment(&env);
            viewport.add_child(&we);
            Some(we)
        } else {
            None
        };

        let mut stage_root = Node3D::new_alloc();
        stage_root.set_name("WardrobePreviewStage");
        stage_root
            .set_physics_interpolation_mode(godot::classes::node::PhysicsInterpolationMode::OFF);

        // Studio camera framing the entire action arena.
        let mut camera = Camera3D::new_alloc();
        camera.set_name("WardrobePreviewCamera");
        camera.set_fov(PREVIEW_CAM_FOV_DEG);
        camera.set_current(true);
        stage_root.add_child(&camera);

        // Warm island sun matching `SunLight` plus soft sky fill & warm golden rim bounce.
        let mut sun = DirectionalLight3D::new_alloc();
        sun.set_name("StudioSun");
        sun.set_rotation_degrees(Vector3::new(-34.0, 28.0, 0.0));
        sun.set_color(Color::from_rgb(1.0, 0.935, 0.79));
        sun.set_param(LightParam::ENERGY, 1.55);
        sun.set_shadow(true);
        stage_root.add_child(&sun);

        let lights: [(&str, Vector3, Color, f32, f32); 2] = [
            (
                "StudioFill",
                Vector3::new(-3.8, 2.8, 4.0),
                Color::from_rgb(0.84, 0.92, 1.0),
                0.72,
                22.0,
            ),
            (
                "StudioRim",
                Vector3::new(0.0, 3.0, -3.6),
                Color::from_rgb(1.0, 0.90, 0.72),
                0.95,
                20.0,
            ),
        ];
        for (name, pos, color, energy, range) in lights {
            let mut light = OmniLight3D::new_alloc();
            light.set_name(name);
            light.set_position(pos);
            light.set_color(color);
            light.set_param(LightParam::ENERGY, energy);
            light.set_param(LightParam::RANGE, range);
            light.set_shadow(false);
            stage_root.add_child(&light);
        }

        // Pooled dynamic VFX accent OmniLight3D (burst flash + sustained colored bounce light).
        let mut accent_light = OmniLight3D::new_alloc();
        accent_light.set_name("StudioVfxAccentLight");
        accent_light.set_color(Color::WHITE);
        accent_light.set_param(LightParam::ENERGY, 0.0);
        accent_light.set_param(LightParam::RANGE, PREVIEW_ACCENT_LIGHT_RANGE_M);
        accent_light.set_shadow(false);
        accent_light.set_visible(false);
        stage_root.add_child(&accent_light);

        // Cheerful sunlit meadow diorama plinth framed by warm stone/gold ring over the island sky.
        // Reuses canonical `MaterialPalette.foliage_meadow` to avoid a first-open pipeline compile.
        add_static_stage_mesh(
            &mut stage_root,
            "StudioPedestal",
            &mesh_cache.cyl_12,
            &mats.foliage_meadow,
            Vector3::new(0.0, -0.07, 0.0),
            Vector3::new(6.2, 0.14, 6.2),
            false,
        );
        add_static_stage_mesh(
            &mut stage_root,
            "StudioPedestalStone",
            &mesh_cache.cyl_12,
            &mats.cobble,
            Vector3::new(0.0, -0.10, 0.0),
            Vector3::new(6.55, 0.16, 6.55),
            false,
        );
        add_static_stage_mesh(
            &mut stage_root,
            "StudioPedestalTrim",
            &mesh_cache.torus_12x6,
            &mats.gold,
            Vector3::new(0.0, -0.02, 0.0),
            Vector3::new(6.25, 0.16, 6.25),
            false,
        );

        // Real skinned FerretRig with all 150 wearable attachments pre-mounted.
        let mut ferret_rig = FerretRig::new(&mut stage_root, "PreviewFerretRig", ferret_assets);
        let mut gear_visuals = GearVisualSet::attach_to_rig(&mut ferret_rig, mats, mesh_cache);
        gear_visuals.show_only(initial_kind);

        // 4 iconic chaos props driven by `AbilityPreviewSim`.
        let prop_meshes: [&Gd<ArrayMesh>; PREVIEW_PROP_COUNT] = [
            &mesh_cache.prop_traffic_cone,
            &mesh_cache.prop_pumpkin,
            &mesh_cache.prop_soccer_ball,
            &mesh_cache.prop_trash_can,
        ];
        let props: [Gd<MeshInstance3D>; PREVIEW_PROP_COUNT] = std::array::from_fn(|i| {
            let mut mi = MeshInstance3D::new_alloc();
            mi.set_name(&format!("PreviewProp{i}"));
            mi.set_mesh(prop_meshes[i]);
            mi.set_material_override(&mats.vertex_color_lit);
            mi.set_scale(Vector3::splat(PREVIEW_PROP_BASE_SCALE));
            stage_root.add_child(&mi);
            mi
        });

        // 1 preview target dummy (Tourist NPC mesh).
        let mut dummy = MeshInstance3D::new_alloc();
        dummy.set_name("PreviewDummy");
        dummy.set_mesh(mesh_cache.npc_mesh(NpcRole::Tourist));
        dummy.set_material_override(&mats.vertex_color_lit);
        dummy.set_scale(Vector3::splat(PREVIEW_DUMMY_BASE_SCALE));
        stage_root.add_child(&dummy);

        // 3 pooled sticky/prop preview slots (Splatiens, charge orbs, peels, rockets, Pack 2 & Pack 3 gizmos).
        let sticky_slots: [PreviewStickySlot; PREVIEW_STICKY_COUNT] = std::array::from_fn(|i| {
            PreviewStickySlot::new(&mut stage_root, i, mats, mesh_cache, vfx_shaders)
        });

        let solid_mats = PreviewSolidMaterials::from_palettes(mats, vfx_shaders);

        // 6 reusable 3D VFX meshes driven strictly by canonical `VfxShaderPalette` & `MaterialPalette`.
        let beam_mesh = add_vfx_shader_mesh(
            &mut stage_root,
            "VfxBeam",
            &mesh_cache.cyl_12,
            &vfx_shaders.beam_laser_ruby.clone().upcast(),
        );
        let ring_mesh = add_vfx_shader_mesh(
            &mut stage_root,
            "VfxRing",
            &mesh_cache.torus_12x6,
            &vfx_shaders.ring_gold.clone().upcast(),
        );
        let mut dome_mesh = add_vfx_shader_mesh(
            &mut stage_root,
            "VfxDome",
            &mesh_cache.sphere_16x8,
            &vfx_shaders.dome_zero_g_cyan.clone().upcast(),
        );
        let hamster_dome_accent = build_hamster_dome_accent(mats, mesh_cache);
        dome_mesh.add_child(&hamster_dome_accent);
        let katamari_dome_accent = build_katamari_dome_accent(mats, mesh_cache);
        dome_mesh.add_child(&katamari_dome_accent);
        let projectile_mesh = add_vfx_shader_mesh(
            &mut stage_root,
            "VfxProjectile",
            &mesh_cache.sphere_12x6,
            solid_mats.get(PreviewSolidAccentSlot::DarkSteel),
        );
        let tether_mesh = add_vfx_shader_mesh(
            &mut stage_root,
            "VfxTether",
            &mesh_cache.cyl_8,
            solid_mats.get(PreviewSolidAccentSlot::WarmCream),
        );
        let cone_mesh = add_vfx_shader_mesh(
            &mut stage_root,
            "VfxCone",
            &mesh_cache.cone_10,
            &vfx_shaders.cone_wind_white.clone().upcast(),
        );

        // Pooled MultiMeshInstance3D luminous particle bursts (zero alloc/free churn).
        let mut particle_mm = MultiMesh::new_gd();
        particle_mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        particle_mm.set_use_colors(true);
        particle_mm.set_use_custom_data(true);
        particle_mm.set_mesh(&mesh_cache.particle_8x4);
        particle_mm.set_instance_count(PREVIEW_PARTICLE_CAP as i32);
        particle_mm.set_visible_instance_count(0);

        let mut particle_mm_node = MultiMeshInstance3D::new_alloc();
        particle_mm_node.set_name("PreviewParticles");
        particle_mm_node.set_multimesh(&particle_mm);
        particle_mm_node.set_material_override(&vfx_shaders.particle_glow);
        particle_mm_node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        particle_mm_node.set_custom_aabb(Aabb::new(
            Vector3::new(-4.0, -1.0, -4.0),
            Vector3::new(8.0, 6.0, 8.0),
        ));
        stage_root.add_child(&particle_mm_node);

        viewport.add_child(&stage_root);
        container.add_child(&viewport);
        parent.add_child(&container);

        let mut stage = Self {
            container,
            viewport,
            world_env,
            stage_root,
            camera,
            accent_light,
            accent_burst_energy: 0.0,
            accent_burst_pos: Vector3::ZERO,
            accent_burst_color: Color::WHITE,
            vfx_shaders: vfx_shaders.clone(),
            solid_mats,
            ferret_rig,
            gear_visuals,
            animator: FerretAnimator::new(),
            props,
            dummy,
            sticky_slots,
            beam_mesh,
            last_beam_preset: PreviewBeamPreset::LaserRuby,
            ring_mesh,
            last_ring_preset: PreviewRingPreset::Gold,
            dome_mesh,
            last_dome_preset: PreviewDomePreset::ZeroGCyan,
            hamster_dome_accent,
            katamari_dome_accent,
            active_dome_mode: DomeVisualMode::DefaultVfx,
            projectile_mesh,
            last_proj_slot: PreviewSolidAccentSlot::DarkSteel,
            tether_mesh,
            last_tether_slot: PreviewSolidAccentSlot::WarmCream,
            cone_mesh,
            last_cone_preset: PreviewConePreset::WindWhite,
            _particle_mm_node: particle_mm_node,
            particle_mm,
            particles: Vec::with_capacity(PREVIEW_PARTICLE_CAP),
            rng_state: 0x57A6_E011,
        };
        stage.apply_camera(PREVIEW_CAM_POS_M, PREVIEW_CAM_LOOK_AT_M);
        stage.apply_dome_mode(DomeVisualMode::for_wearable(initial_kind));
        stage
    }

    #[inline]
    fn is_valid(&self) -> bool {
        self.stage_root.is_instance_valid()
            && self.viewport.is_instance_valid()
            && self.camera.is_instance_valid()
            && self.ferret_rig.root.is_instance_valid()
            && self.dummy.is_instance_valid()
            && self.accent_light.is_instance_valid()
            && self.beam_mesh.is_instance_valid()
            && self.ring_mesh.is_instance_valid()
            && self.dome_mesh.is_instance_valid()
            && self.hamster_dome_accent.is_instance_valid()
            && self.katamari_dome_accent.is_instance_valid()
            && self.projectile_mesh.is_instance_valid()
            && self.tether_mesh.is_instance_valid()
            && self.cone_mesh.is_instance_valid()
            && self.particle_mm.is_instance_valid()
            && self.props.iter().all(|p| p.is_instance_valid())
    }

    fn set_active(&mut self, active: bool) {
        if self.viewport.is_instance_valid() {
            self.viewport.set_update_mode(if active {
                SubViewportUpdateMode::ALWAYS
            } else {
                SubViewportUpdateMode::DISABLED
            });
        }
    }

    fn apply_dome_mode(&mut self, mode: DomeVisualMode) {
        if self.active_dome_mode == mode
            || !self.hamster_dome_accent.is_instance_valid()
            || !self.katamari_dome_accent.is_instance_valid()
        {
            return;
        }
        self.active_dome_mode = mode;
        match mode {
            DomeVisualMode::HamsterBall => {
                self.hamster_dome_accent.set_visible(true);
                self.katamari_dome_accent.set_visible(false);
            }
            DomeVisualMode::Katamari => {
                self.hamster_dome_accent.set_visible(false);
                self.katamari_dome_accent.set_visible(true);
            }
            DomeVisualMode::DefaultVfx => {
                self.hamster_dome_accent.set_visible(false);
                self.katamari_dome_accent.set_visible(false);
            }
        }
    }

    fn apply_dome_preset(&mut self, preset: PreviewDomePreset) {
        if self.last_dome_preset == preset || !self.dome_mesh.is_instance_valid() {
            return;
        }
        self.last_dome_preset = preset;
        let mat = match preset {
            PreviewDomePreset::ZeroGCyan => &self.vfx_shaders.dome_zero_g_cyan,
            PreviewDomePreset::TimeFreezeViolet => &self.vfx_shaders.dome_time_freeze_violet,
            PreviewDomePreset::HamsterEnergy => &self.vfx_shaders.dome_hamster_energy,
            PreviewDomePreset::KatamariPink => &self.vfx_shaders.dome_katamari_pink,
            PreviewDomePreset::VoidDark => &self.vfx_shaders.dome_void_dark,
            PreviewDomePreset::SoapIridescent => &self.vfx_shaders.dome_soap_iridescent,
            PreviewDomePreset::StinkLime => &self.vfx_shaders.dome_stink_lime,
            PreviewDomePreset::HorizonViolet => &self.vfx_shaders.dome_horizon_violet,
            PreviewDomePreset::BubbleWrap => &self.vfx_shaders.dome_bubble_wrap,
        };
        self.dome_mesh.set_material_override(mat);
    }

    fn apply_beam_preset(&mut self, preset: PreviewBeamPreset) {
        if self.last_beam_preset == preset || !self.beam_mesh.is_instance_valid() {
            return;
        }
        self.last_beam_preset = preset;
        let mat = match preset {
            PreviewBeamPreset::LaserRuby => &self.vfx_shaders.beam_laser_ruby,
            PreviewBeamPreset::ShrinkEmerald => &self.vfx_shaders.beam_shrink_emerald,
            PreviewBeamPreset::PsiMagenta => &self.vfx_shaders.beam_psi_magenta,
            PreviewBeamPreset::ScannerCrimson => &self.vfx_shaders.beam_scanner_crimson,
            PreviewBeamPreset::LightningCyan => &self.vfx_shaders.beam_lightning_cyan,
        };
        self.beam_mesh.set_material_override(mat);
    }

    fn apply_cone_preset(&mut self, preset: PreviewConePreset) {
        if self.last_cone_preset == preset || !self.cone_mesh.is_instance_valid() {
            return;
        }
        self.last_cone_preset = preset;
        let mat = match preset {
            PreviewConePreset::WindWhite => &self.vfx_shaders.cone_wind_white,
            PreviewConePreset::CryoFrost => &self.vfx_shaders.cone_cryo_frost,
            PreviewConePreset::UfoGreen => &self.vfx_shaders.cone_ufo_green,
            PreviewConePreset::TornadoSwirl => &self.vfx_shaders.cone_tornado_swirl,
            PreviewConePreset::TubaGold => &self.vfx_shaders.cone_tuba_gold,
        };
        self.cone_mesh.set_material_override(mat);
    }

    fn apply_ring_preset(&mut self, preset: PreviewRingPreset) {
        if self.last_ring_preset == preset || !self.ring_mesh.is_instance_valid() {
            return;
        }
        self.last_ring_preset = preset;
        let mat = match preset {
            PreviewRingPreset::Gold => &self.vfx_shaders.ring_gold,
            PreviewRingPreset::Cyan => &self.vfx_shaders.ring_cyan,
            PreviewRingPreset::Red => &self.vfx_shaders.ring_red,
            PreviewRingPreset::Purple => &self.vfx_shaders.ring_purple,
            PreviewRingPreset::Lime => &self.vfx_shaders.ring_lime,
            PreviewRingPreset::DiscoRainbow => &self.vfx_shaders.ring_disco_rainbow,
        };
        self.ring_mesh.set_material_override(mat);
    }

    fn select_wearable(&mut self, kind: GearKind) {
        if !self.is_valid() {
            return;
        }
        self.gear_visuals.show_only(kind);
        self.ferret_rig.root.set_scale(Vector3::ONE);
        self.apply_dome_mode(DomeVisualMode::for_wearable(kind));
        for slot in &mut self.sticky_slots {
            slot.hide_active();
        }
        self.accent_burst_energy = 0.0;
        self.accent_light.set_visible(false);
        self.clear_particles();
    }

    fn clear_particles(&mut self) {
        self.particles.clear();
        if self.particle_mm.is_instance_valid() {
            self.particle_mm.set_visible_instance_count(0);
        }
    }

    fn apply_camera(&mut self, pos: [f32; 3], target: [f32; 3]) {
        if self.camera.is_instance_valid() {
            self.camera
                .set_transform(camera_look_transform(pos, target));
        }
    }

    fn apply_frame(&mut self, dt: f32, frame: &PreviewFrame) {
        if !self.is_valid() {
            return;
        }
        let safe_dt = sanitize_preview_dt(dt);

        // Camera with subtle impact shake and smooth scale-aware pullback for giant wearables.
        let clamped_scale = clamp_preview_ferret_scale(frame.ferret_scale);
        let (cam_pos, cam_target) = preview_camera_framing(clamped_scale, frame.camera_shake_m);
        self.apply_camera(cam_pos, cam_target);

        // Ferret transform, dynamic scale (`FerretzillaHood` / `NanoNoodleHelmet`), pose & wearable anim.
        self.ferret_rig
            .root
            .set_position(to_vec3(frame.ferret_pos_m));
        self.ferret_rig.root.set_rotation(Vector3::new(
            frame.ferret_pitch_rad,
            frame.ferret_yaw_rad,
            frame.ferret_roll_rad,
        ));
        self.ferret_rig
            .root
            .set_scale(Vector3::splat(clamped_scale));
        let anim_dt = safe_dt.max(1.0 / 60.0);
        let pose = self.animator.step(anim_dt, frame.ferret_anim_input);
        self.ferret_rig.apply_pose(&pose);
        self.gear_visuals.animate_active(
            anim_dt,
            frame.cycle_time_secs,
            frame.gear_attack_timer_secs,
            frame.gear_anim_active.then_some(frame.kind),
        );

        // 4 stage props.
        for (i, prop_node) in self.props.iter_mut().enumerate() {
            let p = frame.props[i];
            prop_node.set_visible(p.visible);
            if p.visible {
                prop_node.set_position(to_vec3(p.pos_m));
                prop_node.set_rotation(to_vec3(p.rot_euler_rad));
                prop_node.set_scale(Vector3::splat(
                    (PREVIEW_PROP_BASE_SCALE * p.scale).clamp(0.05, 3.0),
                ));
            }
        }

        // Target dummy (world-Z lean applied on top of facing rotation, scaled by `dummy.scale`).
        self.dummy.set_visible(frame.dummy.visible);
        if frame.dummy.visible {
            let base_rot = Basis::from_euler(EulerOrder::YXZ, to_vec3(frame.dummy.rot_euler_rad));
            let lean_rot = Basis::from_euler(
                EulerOrder::YXZ,
                Vector3::new(0.0, 0.0, frame.dummy.lean_rad),
            );
            let dummy_scale = (PREVIEW_DUMMY_BASE_SCALE * frame.dummy.scale).clamp(0.05, 3.0);
            let combined = (lean_rot * base_rot).scaled(Vector3::splat(dummy_scale));
            self.dummy
                .set_transform(Transform3D::new(combined, to_vec3(frame.dummy.pos_m)));
        }

        // 3D VFX primitives & 3 pooled sticky/marker slots.
        let vfx = &frame.vfx;
        let sticky_mode = StickyVisualMode::for_wearable(frame.kind);
        for (i, slot) in self.sticky_slots.iter_mut().enumerate() {
            let st = vfx.sticky_nodes[i];
            if st.visible {
                slot.apply_pose(i, sticky_mode, st, frame);
            } else {
                slot.hide_active();
            }
        }
        self.beam_mesh.set_visible(vfx.beam_visible);
        if vfx.beam_visible {
            let xf = segment_cylinder_transform(
                vfx.beam_start_m,
                vfx.beam_end_m,
                vfx.beam_radius_m.max(0.015),
            );
            self.beam_mesh.set_transform(xf);
            self.apply_beam_preset(select_beam_preset(frame.kind, vfx.beam_color_rgb));
        }

        self.ring_mesh.set_visible(vfx.ring_visible);
        if vfx.ring_visible {
            let r = vfx.ring_radius_m.max(0.05);
            self.ring_mesh.set_position(to_vec3(vfx.ring_center_m));
            self.ring_mesh
                .set_scale(Vector3::new(r * 2.0, (r * 0.42).clamp(0.16, 0.65), r * 2.0));
            self.apply_ring_preset(select_ring_preset(frame.kind, vfx.ring_color_rgb));
        }

        self.dome_mesh.set_visible(vfx.dome_visible);
        if vfx.dome_visible {
            let dome_mode = DomeVisualMode::for_wearable(frame.kind);
            self.apply_dome_mode(dome_mode);
            self.apply_dome_preset(select_dome_preset(frame.kind, vfx.dome_color_rgb));
            let d = (vfx.dome_radius_m * 2.0).max(0.10);
            self.dome_mesh.set_position(to_vec3(vfx.dome_center_m));
            self.dome_mesh.set_scale(Vector3::splat(d));
            match dome_mode {
                DomeVisualMode::HamsterBall => {
                    self.hamster_dome_accent.set_rotation(Vector3::new(
                        frame.cycle_time_secs * 3.2,
                        frame.cycle_time_secs * 4.4,
                        0.0,
                    ));
                }
                DomeVisualMode::Katamari => {
                    self.katamari_dome_accent.set_rotation(Vector3::new(
                        frame.cycle_time_secs * 2.4,
                        frame.cycle_time_secs * 3.6,
                        -frame.cycle_time_secs * 4.8,
                    ));
                }
                DomeVisualMode::DefaultVfx => {}
            }
        }

        self.projectile_mesh.set_visible(vfx.projectile_visible);
        if vfx.projectile_visible {
            let d = (vfx.projectile_radius_m * 2.0).max(0.06);
            self.projectile_mesh
                .set_position(to_vec3(vfx.projectile_pos_m));
            self.projectile_mesh.set_scale(Vector3::splat(d));
            let slot = select_solid_accent_slot(vfx.projectile_color_rgb, false);
            if self.last_proj_slot != slot {
                self.last_proj_slot = slot;
                self.projectile_mesh
                    .set_material_override(self.solid_mats.get(slot));
            }
        }

        self.tether_mesh.set_visible(vfx.tether_visible);
        if vfx.tether_visible {
            let xf = segment_cylinder_transform(
                vfx.tether_start_m,
                vfx.tether_end_m,
                PREVIEW_TETHER_RADIUS_M,
            );
            self.tether_mesh.set_transform(xf);
            let slot = select_solid_accent_slot(vfx.tether_color_rgb, true);
            if self.last_tether_slot != slot {
                self.last_tether_slot = slot;
                self.tether_mesh
                    .set_material_override(self.solid_mats.get(slot));
            }
        }

        self.cone_mesh.set_visible(vfx.cone_visible);
        if vfx.cone_visible {
            let xf = cone_vfx_transform(
                vfx.cone_origin_m,
                vfx.cone_dir,
                vfx.cone_length_m.max(0.15),
                vfx.cone_radius_m.max(0.08),
            );
            self.cone_mesh.set_transform(xf);
            self.apply_cone_preset(select_cone_preset(frame.kind, vfx.cone_color_rgb));
        }

        if let Some(burst) = vfx.burst_trigger {
            self.spawn_burst(burst);
            self.accent_burst_pos = to_vec3(burst.pos_m) + Vector3::new(0.0, 0.35, 0.0);
            self.accent_burst_color = rgb(burst.color_rgb);
            self.accent_burst_energy = PREVIEW_ACCENT_BURST_ENERGY;
        }
        self.update_accent_light(safe_dt, frame, sticky_mode);
        self.step_particles(safe_dt);
    }

    fn update_accent_light(
        &mut self,
        dt: f32,
        frame: &PreviewFrame,
        sticky_mode: StickyVisualMode,
    ) {
        if !self.accent_light.is_instance_valid() {
            return;
        }
        let safe_dt = sanitize_preview_dt(dt);
        if self.accent_burst_energy > 0.0 {
            self.accent_burst_energy *= (-PREVIEW_ACCENT_BURST_DECAY_PER_S * safe_dt).exp();
            if self.accent_burst_energy < 0.04 {
                self.accent_burst_energy = 0.0;
            }
        }

        let vfx = &frame.vfx;
        let sustained = if vfx.beam_visible {
            let mid = Vector3::new(
                (vfx.beam_start_m[0] + vfx.beam_end_m[0]) * 0.5,
                (vfx.beam_start_m[1] + vfx.beam_end_m[1]) * 0.5 + 0.2,
                (vfx.beam_start_m[2] + vfx.beam_end_m[2]) * 0.5,
            );
            Some((
                mid,
                rgb(vfx.beam_color_rgb),
                PREVIEW_ACCENT_SUSTAINED_BEAM_ENERGY,
            ))
        } else if vfx.dome_visible {
            Some((
                to_vec3(vfx.dome_center_m) + Vector3::new(0.0, 0.25, 0.0),
                rgb(vfx.dome_color_rgb),
                PREVIEW_ACCENT_SUSTAINED_DOME_ENERGY,
            ))
        } else if vfx.cone_visible {
            let dir = to_vec3(vfx.cone_dir).normalized_or_zero();
            let pos = to_vec3(vfx.cone_origin_m) + dir * (vfx.cone_length_m * 0.45);
            Some((
                pos,
                rgb(vfx.cone_color_rgb),
                PREVIEW_ACCENT_SUSTAINED_CONE_ENERGY,
            ))
        } else if sticky_mode == StickyVisualMode::PortalHoop {
            vfx.sticky_nodes
                .iter()
                .enumerate()
                .find(|(_, st)| st.visible)
                .map(|(idx, st)| {
                    let col = if idx == 0 {
                        Color::from_rgb(1.0, 0.52, 0.14)
                    } else {
                        Color::from_rgb(0.12, 0.88, 1.0)
                    };
                    (
                        to_vec3(st.pos_m) + Vector3::new(0.0, 0.35, 0.0),
                        col,
                        PREVIEW_ACCENT_SUSTAINED_PORTAL_ENERGY,
                    )
                })
        } else {
            None
        };

        let chosen = match sustained {
            Some((s_pos, s_col, s_energy)) if s_energy > self.accent_burst_energy => {
                Some((s_pos, s_col, s_energy))
            }
            _ if self.accent_burst_energy > 0.04 => Some((
                self.accent_burst_pos,
                self.accent_burst_color,
                self.accent_burst_energy,
            )),
            _ => None,
        };

        if let Some((pos, col, energy)) = chosen {
            self.accent_light.set_position(pos);
            self.accent_light.set_color(col);
            self.accent_light.set_param(LightParam::ENERGY, energy);
            self.accent_light.set_visible(true);
        } else {
            self.accent_light.set_visible(false);
        }
    }

    fn next_rand01(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        ((self.rng_state >> 8) as f32) / ((1_u32 << 24) as f32)
    }

    fn spawn_burst(&mut self, burst: PreviewBurst) {
        if !self.particle_mm.is_instance_valid() {
            return;
        }
        let count = burst.count.min(PREVIEW_PARTICLE_CAP);
        let diameter = (burst.size_m * 2.0).max(0.04);
        let base_col = rgb(burst.color_rgb);
        let glow = compute_preview_particle_glow(burst.color_rgb);
        let origin = to_vec3(burst.pos_m);
        let denom = count.max(1) as f32;

        for i in 0..count {
            if self.particles.len() >= PREVIEW_PARTICLE_CAP {
                break;
            }
            let r1 = self.next_rand01();
            let r2 = self.next_rand01();
            let ang = (i as f32 / denom) * std::f32::consts::TAU + r1 * 0.6;
            let spd = burst.speed_mps * (0.65 + r2 * 0.65);
            let vel = Vector3::new(ang.cos() * spd, spd * (0.55 + r1 * 0.55), ang.sin() * spd);
            let idx = self.particles.len() as i32;
            self.particles.push(PreviewParticle {
                pos: origin,
                vel,
                color: base_col,
                glow,
                diameter,
                life: PREVIEW_PARTICLE_LIFETIME_SECS,
                max_life: PREVIEW_PARTICLE_LIFETIME_SECS,
            });
            let basis = compute_preview_particle_basis(vel, diameter);
            let xf = Transform3D::new(basis, origin);
            self.particle_mm.set_instance_transform(idx, xf);
            self.particle_mm.set_instance_color(idx, base_col);
            self.particle_mm
                .set_instance_custom_data(idx, Color::from_rgba(glow, 0.0, 0.0, 0.0));
        }
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    fn step_particles(&mut self, dt: f32) {
        let safe_dt = sanitize_preview_dt(dt);
        if self.particles.is_empty() || safe_dt <= 0.0 || !self.particle_mm.is_instance_valid() {
            return;
        }
        let mut i = 0;
        while i < self.particles.len() {
            self.particles[i].life -= safe_dt;
            if self.particles[i].life <= 0.0 {
                self.particles.swap_remove(i);
            } else {
                let p = &mut self.particles[i];
                p.vel.y -= PREVIEW_PARTICLE_GRAVITY_MPS2 * safe_dt;
                p.pos += p.vel * safe_dt;
                if p.pos.y < 0.04 {
                    p.pos.y = 0.04;
                    p.vel.y = p.vel.y.abs() * 0.35;
                }
                let frac = (p.life / p.max_life).clamp(0.05, 1.0);
                let s = p.diameter * frac;
                let basis = compute_preview_particle_basis(p.vel, s);
                let xf = Transform3D::new(basis, p.pos);
                let col = Color::from_rgba(p.color.r, p.color.g, p.color.b, frac);
                let live_glow = p.glow * (0.55 + 0.45 * frac);
                let slot = i as i32;
                self.particle_mm.set_instance_transform(slot, xf);
                self.particle_mm.set_instance_color(slot, col);
                self.particle_mm
                    .set_instance_custom_data(slot, Color::from_rgba(live_glow, 0.0, 0.0, 0.0));
                i += 1;
            }
        }
        self.particle_mm
            .set_visible_instance_count(self.particles.len() as i32);
    }

    fn shutdown(&mut self) {
        self.set_active(false);
        self.clear_particles();
        if let Some(mut we) = self.world_env.take()
            && we.is_instance_valid()
        {
            if let Some(mut parent) = we.get_parent() {
                parent.remove_child(&we);
            }
            we.queue_free();
        }
        if self.stage_root.is_instance_valid() {
            if let Some(mut parent) = self.stage_root.get_parent() {
                parent.remove_child(&self.stage_root);
            }
            self.stage_root.queue_free();
        }
        if self.viewport.is_instance_valid() {
            if let Some(mut parent) = self.viewport.get_parent() {
                parent.remove_child(&self.viewport);
            }
            self.viewport.queue_free();
        }
        if self.container.is_instance_valid() {
            if let Some(mut parent) = self.container.get_parent() {
                parent.remove_child(&self.container);
            }
            self.container.queue_free();
        }
    }
}

fn add_static_stage_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    scale: Vector3,
    cast_shadow: bool,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    parent.add_child(&mi);
}

fn add_stage_part(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    parent.add_child(&mi);
}

fn build_preview_charge_orb(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    let core_mat = if idx == 2 {
        &mats.hoard_glow
    } else {
        &mats.lamp_glow
    };
    let ring_mat = if idx == 2 {
        &mats.gold
    } else {
        &mats.musician_purple
    };
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        core_mat,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.20),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.torus_12x6,
        ring_mat,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.32, 0.14, 0.32),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.45),
        Vector3::new(0.28, 0.12, 0.28),
    );
    root
}

fn build_preview_banana_peel(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    // Yellow peel crown and dark stem nub.
    add_stage_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.03, 0.0),
        Vector3::ZERO,
        Vector3::new(0.13, 0.12, 0.13),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.wood_dark,
        Vector3::new(0.0, 0.10, 0.0),
        Vector3::ZERO,
        Vector3::new(0.036, 0.055, 0.036),
    );
    // Four splayed bright yellow banana petals.
    for i in 0..4 {
        let ang = i as f32 * std::f32::consts::FRAC_PI_2 + 0.35;
        let sx = ang.sin();
        let cz = ang.cos();
        add_stage_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.skate_yellow,
            Vector3::new(sx * 0.11, -0.01, cz * 0.11),
            Vector3::new(cz * 1.12, 0.0, -sx * 1.12),
            Vector3::new(0.075, 0.22, 0.028),
        );
        add_stage_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.skate_yellow,
            Vector3::new(sx * 0.20, -0.045, cz * 0.20),
            Vector3::new(cz * 1.38, 0.0, -sx * 1.38),
            Vector3::new(0.072, 0.09, 0.028),
        );
    }
    root
}

fn build_preview_rocket(idx: usize, mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    let body_mat = match idx {
        0 => &mats.jetpack_red,
        1 => &mats.skate_yellow,
        _ => &mats.crystal_cyan,
    };
    let align_x = Vector3::new(0.0, 0.0, -std::f32::consts::FRAC_PI_2);
    add_stage_part(
        &mut root,
        &mesh_cache.cyl_8,
        body_mat,
        Vector3::ZERO,
        align_x,
        Vector3::new(0.09, 0.34, 0.09),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.cup_white,
        Vector3::new(0.23, 0.0, 0.0),
        align_x,
        Vector3::new(0.11, 0.15, 0.11),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.wood_plank,
        Vector3::new(-0.22, -0.04, 0.0),
        align_x,
        Vector3::new(0.022, 0.36, 0.022),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(-0.20, 0.0, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.11),
    );
    root
}

fn build_preview_cryo_cube(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    add_stage_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.space_glass,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::ONE,
    );
    root
}

fn build_preview_red_laser_dot(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.jetpack_red,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.20),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.04, 0.06),
        Vector3::ZERO,
        Vector3::splat(0.085),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_red,
        Vector3::new(0.0, -0.02, 0.0),
        Vector3::ZERO,
        Vector3::new(0.32, 0.06, 0.32),
    );
    root
}

fn build_preview_chicken(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    add_stage_part(
        &mut root,
        mesh_cache.npc_mesh(NpcRole::Chicken),
        &mats.vertex_color_lit,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::ONE,
    );
    root
}

fn build_preview_rainbow_candy(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    let (body_mat, twist_mat) = match idx % 3 {
        0 => (&mats.shopper_pink, &mats.gold),
        1 => (&mats.crystal_cyan, &mats.shopper_pink),
        _ => (&mats.skate_yellow, &mats.trampoline_blue),
    };
    let align_pos_x = Vector3::new(0.0, 0.0, -std::f32::consts::FRAC_PI_2);
    let align_neg_x = Vector3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2);
    // Plump glossy candy body with bright white wrapper stripe.
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        body_mat,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.24, 0.16, 0.16),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_white,
        Vector3::ZERO,
        align_pos_x,
        Vector3::new(0.17, 0.08, 0.17),
    );
    // Crimped twisted wrapper ends on left and right sides.
    add_stage_part(
        &mut root,
        &mesh_cache.cone_10,
        twist_mat,
        Vector3::new(-0.16, 0.0, 0.0),
        align_pos_x,
        Vector3::new(0.12, 0.13, 0.12),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.cone_10,
        twist_mat,
        Vector3::new(0.16, 0.0, 0.0),
        align_neg_x,
        Vector3::new(0.12, 0.13, 0.12),
    );
    root
}

fn build_preview_popcorn_burst(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    let puff_mat = if idx % 2 == 0 {
        &mats.fur_cream
    } else {
        &mats.pastel_yellow
    };
    // Warm golden buttered center surrounded by four fluffy popped kernel lobes.
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.skate_yellow,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.15),
    );
    let lobes: [(Vector3, f32); 4] = [
        (Vector3::new(0.08, 0.07, 0.03), 0.14),
        (Vector3::new(-0.09, 0.05, 0.04), 0.13),
        (Vector3::new(0.01, -0.06, 0.08), 0.13),
        (Vector3::new(0.02, 0.04, -0.08), 0.12),
    ];
    for (offset, radius) in lobes {
        add_stage_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            puff_mat,
            offset,
            Vector3::ZERO,
            Vector3::splat(radius),
        );
    }
    add_stage_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::new(0.0, -0.08, -0.02),
        Vector3::new(0.3, 0.5, 0.2),
        Vector3::new(0.06, 0.04, 0.06),
    );
    root
}

fn build_preview_dirt_clod(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    // Chunky brown earth clod with dark rock facet and bright meadow turf sprig.
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.trunk_brown,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.24, 0.18, 0.22),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_dark,
        Vector3::new(0.07, -0.03, 0.05),
        Vector3::new(0.45, 0.60, 0.30),
        Vector3::new(0.13, 0.11, 0.12),
    );
    let turf_tilt = if idx % 2 == 0 { 0.26 } else { -0.24 };
    add_stage_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.foliage_meadow,
        Vector3::new(-0.02, 0.11, 0.0),
        Vector3::new(0.0, 0.0, turf_tilt),
        Vector3::new(0.10, 0.11, 0.10),
    );
    root
}

fn build_preview_haunted_ghost_prop(
    idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    let peek_mat = match idx % 3 {
        0 => &mats.highway_orange,
        1 => &mats.gold,
        _ => &mats.brick,
    };
    // Subtle prop base peeking out under the floating bedsheet ghost drape.
    add_stage_part(
        &mut root,
        &mesh_cache.cyl_8,
        peek_mat,
        Vector3::new(0.0, 0.06, 0.0),
        Vector3::ZERO,
        Vector3::new(0.22, 0.12, 0.22),
    );
    // Flowing white bedsheet skirt and rounded ghostly crown.
    add_stage_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.25, 0.0),
        Vector3::ZERO,
        Vector3::new(0.38, 0.42, 0.38),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.41, 0.0),
        Vector3::ZERO,
        Vector3::new(0.28, 0.25, 0.28),
    );
    // Spooky cut-out eye holes with eerie cyan spectral glints facing +Z.
    for x_sign in [-1.0_f32, 1.0_f32] {
        add_stage_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(x_sign * 0.062, 0.41, 0.125),
            Vector3::ZERO,
            Vector3::new(0.055, 0.072, 0.032),
        );
        add_stage_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.glow_mushroom_cyan,
            Vector3::new(x_sign * 0.062, 0.415, 0.142),
            Vector3::ZERO,
            Vector3::splat(0.024),
        );
    }
    root
}

fn build_hamster_dome_accent(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("VfxDomeHamsterAccent");
    add_stage_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(1.01, 0.055, 1.01),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.45),
        Vector3::new(1.01, 0.055, 1.01),
    );
    root.set_visible(false);
    root
}

fn build_katamari_dome_accent(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("VfxDomeKatamariAccent");
    // Compact pink spun-sugar core inside the translucent pink outer puff so orbiting props stay readable.
    add_stage_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.shopper_pink,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.46),
    );
    add_stage_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.hoard_glow,
        Vector3::ZERO,
        Vector3::new(0.42, 0.0, 0.32),
        Vector3::new(0.56, 0.09, 0.56),
    );
    root.set_visible(false);
    root
}

fn add_vfx_shader_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visible(false);
    parent.add_child(&mi);
    mi
}

fn segment_cylinder_transform(start: [f32; 3], end: [f32; 3], radius_m: f32) -> Transform3D {
    let delta = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2])
        .sqrt()
        .max(PREVIEW_MIN_SEGMENT_LEN_M);
    let [x, y, z] = orthonormal_basis_from_y(delta);
    let diam = (radius_m * 2.0).max(0.02);
    let basis = Basis::from_cols(to_vec3(x) * diam, to_vec3(y) * len, to_vec3(z) * diam);
    let mid = Vector3::new(
        (start[0] + end[0]) * 0.5,
        (start[1] + end[1]) * 0.5,
        (start[2] + end[2]) * 0.5,
    );
    Transform3D::new(basis, mid)
}

fn cone_vfx_transform(
    origin: [f32; 3],
    dir: [f32; 3],
    length_m: f32,
    radius_m: f32,
) -> Transform3D {
    // `MeshCache::cone_10` has its apex at local `+Y = +0.5` and open base at `Y = -0.5`.
    // Aligning local `+Y` with `-dir` places the apex at `origin` and opens the cone along `+dir`.
    let safe_dir = normalize3_or(dir, [1.0, 0.0, 0.0]);
    let [x, y, z] = orthonormal_basis_from_y([-safe_dir[0], -safe_dir[1], -safe_dir[2]]);
    let diam = (radius_m * 2.0).max(0.08);
    let basis = Basis::from_cols(to_vec3(x) * diam, to_vec3(y) * length_m, to_vec3(z) * diam);
    let center = Vector3::new(
        origin[0] + safe_dir[0] * (length_m * 0.5),
        origin[1] + safe_dir[1] * (length_m * 0.5),
        origin[2] + safe_dir[2] * (length_m * 0.5),
    );
    Transform3D::new(basis, center)
}

// ---------------------------------------------------------------------------
// Main `WardrobeOverlay` Struct & Builder Helpers
// ---------------------------------------------------------------------------

/// Shared GPU resources retained until [`PreviewStage3D`] is lazily instantiated on first open.
struct PreviewStageAssets {
    ferret_assets: FerretSharedAssets,
    mats: MaterialPalette,
    mesh_cache: MeshCache,
    vfx_shaders: VfxShaderPalette,
}

/// Interactive `[I]` Wearables Library & Live Ability Studio overlay.
pub struct WardrobeOverlay {
    root: Gd<Control>,
    summary_label: Gd<Label>,
    close_button: Gd<Button>,
    tab_buttons: [Gd<Button>; TAB_COUNT],
    grid_scroll: Gd<ScrollContainer>,
    grid_canvas: Gd<Control>,
    item_cards: Vec<ItemCardNodes>,
    slot_cards: [SlotMiniCardNodes; GearSlot::COUNT],
    starter_kit_button: Gd<Button>,
    unequip_all_button: Gd<Button>,
    preview_stage_host: Gd<Control>,
    stage_3d: Option<Box<PreviewStage3D>>,
    pending_stage_assets: Option<PreviewStageAssets>,
    time_tint_overlay: Gd<Panel>,
    time_tint_badge: Gd<Panel>,
    time_tint_badge_label: Gd<Label>,
    preview_replay_mini_button: Gd<Button>,
    headless_title_label: Gd<Label>,
    headless_detail_label: Gd<Label>,
    phase_caption_label: Gd<Label>,
    phase_bar_fill: Gd<ColorRect>,
    detail_title_label: Gd<Label>,
    detail_slot_pill: Gd<Panel>,
    detail_slot_icon: Gd<TextureRect>,
    detail_slot_label: Gd<Label>,
    detail_tagline_label: Gd<Label>,
    ability_title_label: Gd<Label>,
    ability_cd_label: Gd<Label>,
    ability_desc_label: Gd<Label>,
    ability_ctrl_hint_label: Gd<Label>,
    passive_desc_label: Gd<Label>,
    equip_button: Gd<Button>,
    bind_v_button: Gd<Button>,
    replay_button: Gd<Button>,
    footer_left_label: Gd<Label>,
    footer_right_label: Gd<Label>,
    styles: WardrobeStyles,
    visible: bool,
    active_tab: WardrobeTab,
    selected_kind: GearKind,
    preview_sim: AbilityPreviewSim,
    last_phase_idx: Option<usize>,
    last_phase_kind: Option<GearKind>,
    last_phase_label: &'static str,
    last_time_tint_mode: PreviewTimeTint,
    last_dirty_key: Option<LoadoutDirtyKey>,
    force_dirty: bool,
    prev_close_pressed: bool,
    prev_tab_pressed: [bool; TAB_COUNT],
    prev_item_pressed: [bool; GearKind::COUNT],
    prev_slot_pressed: [bool; GearSlot::COUNT],
    prev_starter_pressed: bool,
    prev_unequip_all_pressed: bool,
    prev_equip_pressed: bool,
    prev_bind_v_pressed: bool,
    prev_replay_pressed: bool,
    prev_replay_mini_pressed: bool,
    scratch_buf: String,
    ability_badge_buf: String,
    detonate_badge_buf: String,
}

fn build_item_cards(
    grid_canvas: &mut Gd<Control>,
    styles: &WardrobeStyles,
) -> Vec<ItemCardNodes> {
    let card_hover = make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::RoundedCard, 0.0);
    let card_focus: Gd<StyleBox> =
        make_focus_style(rgb(CARD_INNER_RGB), RADIUS_CARD_PX, 0.0).upcast();
    let card_pressed = make_puffy_stylebox(PALETTE_GOLD_CARD, PuffyShape::RoundedCard, 0.0);
    let equipped_pill_style = make_box_style(
        rgb(EMERALD_BG_RGB),
        rgb(EMERALD_RGB),
        BORDER_HAIRLINE_PX,
        RADIUS_PIN_PX,
        0.0,
    );
    let active_pill_style = make_box_style(
        rgb(GOLD_BG_RGB),
        rgb(GOLD_RGB),
        BORDER_HAIRLINE_PX,
        RADIUS_PIN_PX,
        0.0,
    );

    let mut cd_buf = String::with_capacity(24);
    let mut ability_buf = String::with_capacity(48);

    let mut cards = Vec::with_capacity(GearKind::COUNT);
    for idx in 0..GearKind::COUNT {
        let spec = &GEAR_CATALOG[idx];
        let slot_ink = rgb(slot_ink_rgb(spec.slot));
        let accent_col = rgb(spec.accent_rgb);

        let mut button = make_action_button(
            "",
            FONT_BODY_PX,
            &styles.card_normal,
            &card_hover,
            &card_focus,
            &card_pressed,
            &styles.common.disabled_btn,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut button, two_col_card_rect_px(idx));

        let mut swatch = ColorRect::new_alloc();
        swatch.set_mouse_filter(MouseFilter::IGNORE);
        swatch.set_color(accent_col);
        set_control_rect(&mut swatch, ITEM_SWATCH_RECT_PX);
        button.add_child(&swatch);

        let mut name_label = make_bold_label(spec.name, FONT_SUBHEAD_PX, rgb(ESPRESSO_INK_RGB));
        name_label.set_clip_text(true);
        set_control_rect(&mut name_label, ITEM_NAME_RECT_PX);
        button.add_child(&name_label);

        let mut slot_pill = Panel::new_alloc();
        slot_pill.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut slot_pill, ITEM_SLOT_PILL_RECT_PX);
        slot_pill.add_theme_stylebox_override("panel", &styles.slot_pills[spec.slot.index()]);
        let pill_w = ITEM_SLOT_PILL_RECT_PX[2] - ITEM_SLOT_PILL_RECT_PX[0];
        let pill_h = ITEM_SLOT_PILL_RECT_PX[3] - ITEM_SLOT_PILL_RECT_PX[1];
        let slot_icon = make_sticker_icon_rect(
            slot_sticker_icon(spec.slot),
            Vector2::new(4.0, (pill_h - 13.0) * 0.5),
            Vector2::new(13.0, 13.0),
        );
        slot_pill.add_child(&slot_icon);
        let mut slot_lbl = make_bold_label(spec.slot.short_label(), FONT_BADGE_PX, slot_ink);
        slot_lbl.set_position(Vector2::new(18.0, 0.0));
        slot_lbl.set_size(Vector2::new(pill_w - 20.0, pill_h));
        slot_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
        slot_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        slot_pill.add_child(&slot_lbl);
        button.add_child(&slot_pill);

        let ability_icon = make_sticker_icon_rect(
            StickerIcon::Sparkle,
            Vector2::new(ITEM_ABILITY_RECT_PX[0], ITEM_ABILITY_RECT_PX[1] + 2.5),
            Vector2::new(13.0, 13.0),
        );
        button.add_child(&ability_icon);
        ability_buf.clear();
        ability_buf.push_str(spec.ability_name);
        let mut ability_lbl = make_bold_label(&ability_buf, FONT_SMALL_PX, rgb(TEAL_INK_RGB));
        ability_lbl.set_clip_text(true);
        set_control_rect(
            &mut ability_lbl,
            [
                ITEM_ABILITY_RECT_PX[0] + 16.0,
                ITEM_ABILITY_RECT_PX[1],
                ITEM_ABILITY_RECT_PX[2],
                ITEM_ABILITY_RECT_PX[3],
            ],
        );
        button.add_child(&ability_lbl);

        let mut equipped_badge = Panel::new_alloc();
        equipped_badge.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut equipped_badge, ITEM_EQUIPPED_BADGE_RECT_PX);
        equipped_badge.add_theme_stylebox_override("panel", &equipped_pill_style);
        let eq_w = ITEM_EQUIPPED_BADGE_RECT_PX[2] - ITEM_EQUIPPED_BADGE_RECT_PX[0];
        let eq_h = ITEM_EQUIPPED_BADGE_RECT_PX[3] - ITEM_EQUIPPED_BADGE_RECT_PX[1];
        let eq_icon = make_sticker_icon_rect(
            StickerIcon::CheckBadge,
            Vector2::new(4.0, (eq_h - 13.0) * 0.5),
            Vector2::new(13.0, 13.0),
        );
        equipped_badge.add_child(&eq_icon);
        let mut eq_lbl = make_bold_label("EQUIPPED", FONT_BADGE_PX, rgb(LIME_INK_RGB));
        eq_lbl.set_position(Vector2::new(18.0, 0.0));
        eq_lbl.set_size(Vector2::new(eq_w - 20.0, eq_h));
        eq_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
        eq_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        equipped_badge.add_child(&eq_lbl);
        equipped_badge.set_visible(false);
        button.add_child(&equipped_badge);

        let mut active_badge = Panel::new_alloc();
        active_badge.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut active_badge, ITEM_ACTIVE_BADGE_RECT_PX);
        active_badge.add_theme_stylebox_override("panel", &active_pill_style);
        let act_w = ITEM_ACTIVE_BADGE_RECT_PX[2] - ITEM_ACTIVE_BADGE_RECT_PX[0];
        let act_h = ITEM_ACTIVE_BADGE_RECT_PX[3] - ITEM_ACTIVE_BADGE_RECT_PX[1];
        let act_icon = make_sticker_icon_rect(
            StickerIcon::PopupStar,
            Vector2::new(4.0, (act_h - 13.0) * 0.5),
            Vector2::new(13.0, 13.0),
        );
        active_badge.add_child(&act_icon);
        let active_badge_label = make_bold_label("ACTIVE [V]", FONT_BADGE_PX, rgb(GOLD_INK_RGB));
        let mut act_lbl = active_badge_label.clone();
        act_lbl.set_position(Vector2::new(18.0, 0.0));
        act_lbl.set_size(Vector2::new(act_w - 20.0, act_h));
        act_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
        act_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        active_badge.add_child(&act_lbl);
        active_badge.set_visible(false);
        button.add_child(&active_badge);

        cd_buf.clear();
        write_cooldown_secs(&mut cd_buf, spec.cooldown_secs);
        cd_buf.push_str(" CD");
        let mut cd_lbl = make_label(&cd_buf, FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        cd_lbl.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        cd_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
        set_control_rect(&mut cd_lbl, ITEM_CD_RECT_PX);
        button.add_child(&cd_lbl);

        grid_canvas.add_child(&button);
        cards.push(ItemCardNodes {
            button,
            name_label,
            equipped_badge,
            active_badge,
            active_badge_label,
            last_visual_state: ItemCardVisualState {
                selected: false,
                equipped: false,
                is_active_v: false,
            },
            last_badge_input_rev: None,
        });
    }
    cards
}

fn build_slots_bar(
    card: &mut Gd<Panel>,
    styles: &WardrobeStyles,
) -> ([SlotMiniCardNodes; GearSlot::COUNT], Gd<Button>, Gd<Button>) {
    let mut bar = Panel::new_alloc();
    set_control_rect(&mut bar, SLOTS_BAR_RECT_PX);
    bar.add_theme_stylebox_override("panel", &make_tray_style(14, 0.78));

    let hdr_icon = make_sticker_icon_rect(
        StickerIcon::GearRollerSkates,
        Vector2::new(10.0, 8.0),
        Vector2::new(14.0, 14.0),
    );
    bar.add_child(&hdr_icon);

    let mut hdr = make_bold_label(
        "EQUIPPED LOADOUT  •  CLICK A SLOT TO INSPECT",
        FONT_CAPTION_PX,
        rgb(GOLD_INK_RGB),
    );
    hdr.set_vertical_alignment(VerticalAlignment::CENTER);
    hdr.set_clip_text(true);
    set_control_rect(&mut hdr, SLOTS_HDR_RECT_PX);
    bar.add_child(&hdr);

    let starter_normal = make_puffy_stylebox(PALETTE_TEAL, PuffyShape::SlimPill, 0.0);
    let starter_hover = make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, 0.0);
    let starter_focus: Gd<StyleBox> =
        make_focus_style(rgb(CYAN_RGB), RADIUS_BADGE_PX, 0.0).upcast();
    let mut starter_kit_button = make_action_button(
        "Starter Kit",
        FONT_CAPTION_PX,
        &starter_normal,
        &starter_hover,
        &starter_focus,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        Color::WHITE,
        true,
    );
    starter_kit_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut starter_kit_button, STARTER_BTN_RECT_PX);
    attach_button_icon(&mut starter_kit_button, StickerIcon::Sparkle, 14.0, 7.0);
    bar.add_child(&starter_kit_button);

    let mut unequip_all_button = make_action_button(
        "Unequip All",
        FONT_CAPTION_PX,
        &styles.common.close_normal,
        &styles.common.close_hover,
        &styles.common.close_focus,
        &styles.common.close_pressed,
        &styles.common.disabled_btn,
        Color::WHITE,
        true,
    );
    unequip_all_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut unequip_all_button, UNEQUIP_ALL_BTN_RECT_PX);
    attach_button_icon(&mut unequip_all_button, StickerIcon::MenuTrash, 14.0, 7.0);
    bar.add_child(&unequip_all_button);

    let slot_hover = make_puffy_stylebox(PALETTE_CREAM_HOVER, PuffyShape::SlimPill, 0.0);
    let slot_focus: Gd<StyleBox> = make_focus_style(rgb(GOLD_BG_RGB), RADIUS_SLOT_PX, 0.0).upcast();
    let slot_cards: [SlotMiniCardNodes; GearSlot::COUNT] = std::array::from_fn(|idx| {
        let slot = GearSlot::ALL[idx];
        let slot_ink = rgb(slot_ink_rgb(slot));

        let mut button = make_action_button(
            "",
            FONT_CAPTION_PX,
            &styles.slot_empty,
            &slot_hover,
            &slot_focus,
            &styles.common.action_pressed,
            &styles.common.disabled_btn,
            rgb(ESPRESSO_INK_RGB),
            false,
        );
        button.set_focus_mode(FocusMode::NONE);
        set_control_rect(&mut button, slot_mini_card_rect_px(idx));

        let slot_icon = make_sticker_icon_rect(
            slot_sticker_icon(slot),
            Vector2::new(7.0, 5.5),
            Vector2::new(15.0, 15.0),
        );
        button.add_child(&slot_icon);

        let mut header_label = make_bold_label(slot.short_label(), FONT_BADGE_PX, slot_ink);
        header_label.set_position(Vector2::new(25.0, 6.0));
        header_label.set_size(Vector2::new(SLOT_MINI_W_PX - 49.0, 14.0));
        header_label.set_vertical_alignment(VerticalAlignment::CENTER);
        header_label.set_clip_text(true);
        button.add_child(&header_label);

        let mut active_star_icon = make_sticker_icon_rect(
            StickerIcon::PopupStar,
            Vector2::new(SLOT_MINI_W_PX - 22.0, 7.5),
            Vector2::new(14.0, 14.0),
        );
        active_star_icon.set_visible(false);
        button.add_child(&active_star_icon);

        let mut item_label = make_label("Empty", FONT_CAPTION_PX, rgb(COCOA_MUTED_RGB));
        item_label.set_position(Vector2::new(8.0, 22.0));
        item_label.set_size(Vector2::new(SLOT_MINI_W_PX - 16.0, 26.0));
        item_label.set_autowrap_mode(AutowrapMode::WORD_SMART);
        item_label.set_clip_text(true);
        button.add_child(&item_label);

        bar.add_child(&button);
        SlotMiniCardNodes {
            button,
            header_label,
            active_star_icon,
            item_label,
        }
    });

    card.add_child(&bar);
    (slot_cards, starter_kit_button, unequip_all_button)
}

struct RightPaneWidgets {
    preview_stage_host: Gd<Control>,
    time_tint_overlay: Gd<Panel>,
    time_tint_badge: Gd<Panel>,
    time_tint_badge_label: Gd<Label>,
    preview_replay_mini_button: Gd<Button>,
    headless_title_label: Gd<Label>,
    headless_detail_label: Gd<Label>,
    phase_caption_label: Gd<Label>,
    phase_bar_fill: Gd<ColorRect>,
    detail_title_label: Gd<Label>,
    detail_slot_pill: Gd<Panel>,
    detail_slot_icon: Gd<TextureRect>,
    detail_slot_label: Gd<Label>,
    detail_tagline_label: Gd<Label>,
    ability_title_label: Gd<Label>,
    ability_cd_label: Gd<Label>,
    ability_desc_label: Gd<Label>,
    ability_ctrl_hint_label: Gd<Label>,
    passive_desc_label: Gd<Label>,
    equip_button: Gd<Button>,
    bind_v_button: Gd<Button>,
    replay_button: Gd<Button>,
}

fn build_right_pane(
    card: &mut Gd<Panel>,
    initial_kind: GearKind,
    init_phase_label: &'static str,
    styles: &WardrobeStyles,
    has_gpu: bool,
) -> RightPaneWidgets {
    let mut right_pane = Panel::new_alloc();
    set_control_rect(&mut right_pane, RIGHT_PANE_RECT_PX);
    right_pane.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgb(CARD_SURFACE_RGB),
            rgb(CARAMEL_BORDER_RGB),
            BORDER_STANDARD_PX,
            RADIUS_HUD_SM_PX,
            0.0,
        ),
    );

    let mut preview_frame = Panel::new_alloc();
    set_control_rect(&mut preview_frame, PREVIEW_STAGE_RECT_PX);
    preview_frame.add_theme_stylebox_override("panel", &make_tray_style(14, 0.85));

    // Headless-safe 2D schematic backing (visible when GPU RenderingDevice is absent).
    let mut headless_title_label = make_bold_label("RED SOLO CUP", 22, rgb(ESPRESSO_INK_RGB));
    headless_title_label.set_position(Vector2::new(20.0, 82.0));
    headless_title_label.set_size(Vector2::new(456.0, 32.0));
    headless_title_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    headless_title_label.set_visible(!has_gpu);
    preview_frame.add_child(&headless_title_label);

    let mut headless_detail_label = make_label(
        "Headless Ability Preview Simulation Active",
        FONT_BODY_PX,
        rgb(TEAL_INK_RGB),
    );
    headless_detail_label.set_position(Vector2::new(20.0, 120.0));
    headless_detail_label.set_size(Vector2::new(456.0, 44.0));
    headless_detail_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    headless_detail_label.set_autowrap_mode(AutowrapMode::WORD_SMART);
    headless_detail_label.set_visible(!has_gpu);
    preview_frame.add_child(&headless_detail_label);

    // Z-ordered host sitting behind glass sheen, temporal overlay, badges, and phase strip
    // so lazy `PreviewStage3D` mounts at the exact intended depth on first Wardrobe open.
    let mut preview_stage_host = Control::new_alloc();
    preview_stage_host.set_name("WardrobePreviewStageHost");
    preview_stage_host.set_mouse_filter(MouseFilter::IGNORE);
    preview_stage_host.set_position(Vector2::ZERO);
    preview_stage_host.set_size(Vector2::new(
        PREVIEW_STAGE_RECT_PX[2] - PREVIEW_STAGE_RECT_PX[0],
        PREVIEW_STAGE_RECT_PX[3] - PREVIEW_STAGE_RECT_PX[1],
    ));
    preview_frame.add_child(&preview_stage_host);

    let mut preview_sheen = TextureRect::new_alloc();
    preview_sheen.set_mouse_filter(MouseFilter::IGNORE);
    preview_sheen.set_expand_mode(ExpandMode::IGNORE_SIZE);
    preview_sheen.set_stretch_mode(StretchMode::SCALE);
    preview_sheen.set_position(Vector2::new(2.0, 2.0));
    preview_sheen.set_size(Vector2::new(PREVIEW_VP_W_PX as f32, PREVIEW_VP_H_PX as f32));
    preview_sheen.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.55));
    if let Some(tex) =
        make_minimap_sheen_texture(PREVIEW_VP_W_PX as u32, PREVIEW_VP_H_PX as u32, 12)
    {
        preview_sheen.set_texture(&tex);
    }
    preview_frame.add_child(&preview_sheen);

    // Translucent cyan (SlowMo) / violet-gold (Frozen) temporal viewport overlay & top badge.
    let mut time_tint_overlay = Panel::new_alloc();
    time_tint_overlay.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut time_tint_overlay, PREVIEW_TIME_OVERLAY_RECT_PX);
    time_tint_overlay.add_theme_stylebox_override("panel", &styles.time_tint_slow_overlay);
    time_tint_overlay.set_visible(false);
    preview_frame.add_child(&time_tint_overlay);

    // Top-left floating studio badge.
    let mut live_badge = Panel::new_alloc();
    live_badge.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut live_badge, PREVIEW_LIVE_BADGE_RECT_PX);
    live_badge.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgba(CARD_INNER_RGB, 0.92),
            rgb(GOLD_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
    );
    let live_w = PREVIEW_LIVE_BADGE_RECT_PX[2] - PREVIEW_LIVE_BADGE_RECT_PX[0];
    let live_h = PREVIEW_LIVE_BADGE_RECT_PX[3] - PREVIEW_LIVE_BADGE_RECT_PX[1];
    let live_icon = make_sticker_icon_rect(
        StickerIcon::CameraLens,
        Vector2::new(6.0, (live_h - 13.0) * 0.5),
        Vector2::new(13.0, 13.0),
    );
    live_badge.add_child(&live_icon);
    let mut live_lbl = make_bold_label(
        if has_gpu {
            "LIVE 3D ABILITY PREVIEW"
        } else {
            "ABILITY SIM PREVIEW"
        },
        FONT_CAPTION_PX,
        rgb(GOLD_INK_RGB),
    );
    live_lbl.set_position(Vector2::new(23.0, 0.0));
    live_lbl.set_size(Vector2::new(live_w - 29.0, live_h));
    live_lbl.set_horizontal_alignment(HorizontalAlignment::LEFT);
    live_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    live_badge.add_child(&live_lbl);
    preview_frame.add_child(&live_badge);

    // Top-center temporal mode badge (shown during Bullet Time / Time Freeze previews).
    let mut time_tint_badge = Panel::new_alloc();
    time_tint_badge.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut time_tint_badge, PREVIEW_TIME_BADGE_RECT_PX);
    time_tint_badge.add_theme_stylebox_override("panel", &styles.time_badge_slow);
    let mut time_tint_badge_label = make_bold_label("", FONT_BADGE_PX, rgb(TEAL_INK_RGB));
    time_tint_badge_label.set_position(Vector2::ZERO);
    time_tint_badge_label.set_size(Vector2::new(
        PREVIEW_TIME_BADGE_RECT_PX[2] - PREVIEW_TIME_BADGE_RECT_PX[0],
        PREVIEW_TIME_BADGE_RECT_PX[3] - PREVIEW_TIME_BADGE_RECT_PX[1],
    ));
    time_tint_badge_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    time_tint_badge_label.set_vertical_alignment(VerticalAlignment::CENTER);
    time_tint_badge_label.set_clip_text(true);
    time_tint_badge.add_child(&time_tint_badge_label);
    time_tint_badge.set_visible(false);
    preview_frame.add_child(&time_tint_badge);

    // Top-right mini Replay button inside preview frame.
    let replay_normal = make_puffy_stylebox(PALETTE_TEAL, PuffyShape::SlimPill, 0.0);
    let replay_hover = make_puffy_stylebox(PALETTE_GOLD, PuffyShape::SlimPill, 0.0);
    let replay_focus: Gd<StyleBox> = make_focus_style(rgb(CYAN_RGB), RADIUS_BADGE_PX, 0.0).upcast();
    let mut preview_replay_mini_button = make_action_button(
        "Replay",
        FONT_CAPTION_PX,
        &replay_normal,
        &replay_hover,
        &replay_focus,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        Color::WHITE,
        true,
    );
    preview_replay_mini_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut preview_replay_mini_button, PREVIEW_REPLAY_MINI_RECT_PX);
    attach_button_icon(&mut preview_replay_mini_button, StickerIcon::MenuRefresh, 14.0, 6.0);
    preview_frame.add_child(&preview_replay_mini_button);

    // Bottom phase caption & animated progress bar inside preview frame.
    let mut phase_strip = Panel::new_alloc();
    phase_strip.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut phase_strip, PREVIEW_PHASE_STRIP_RECT_PX);
    phase_strip.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgba(CARD_INNER_RGB, 0.90),
            rgba(CARAMEL_BORDER_RGB, 0.70),
            BORDER_HAIRLINE_PX,
            RADIUS_PIN_PX,
            0.0,
        ),
    );

    let mut phase_caption_label =
        make_bold_label(init_phase_label, FONT_SMALL_PX, rgb(ESPRESSO_INK_RGB));
    phase_caption_label.set_clip_text(true);
    set_control_rect(&mut phase_caption_label, PREVIEW_PHASE_LABEL_RECT_PX);
    phase_strip.add_child(&phase_caption_label);

    let bar_h = PREVIEW_BAR_TRACK_RECT_PX[3] - PREVIEW_BAR_TRACK_RECT_PX[1];
    let (mut phase_bar_track, phase_bar_fill) = make_progress_bar(
        Vector2::new(PREVIEW_BAR_TRACK_RECT_PX[0], PREVIEW_BAR_TRACK_RECT_PX[1]),
        Vector2::new(PREVIEW_BAR_MAX_W_PX, bar_h),
        rgb(initial_kind.accent_rgb()),
    );
    // Subtle phase boundary ticks at 28% and 68% clipped inside the rounded track.
    for frac in [0.28_f32, 0.68_f32] {
        let mut tick = ColorRect::new_alloc();
        tick.set_mouse_filter(MouseFilter::IGNORE);
        tick.set_color(rgba(CARAMEL_BORDER_RGB, 0.90));
        tick.set_position(Vector2::new(PREVIEW_BAR_MAX_W_PX * frac, 0.0));
        tick.set_size(Vector2::new(2.0, bar_h));
        phase_bar_track.add_child(&tick);
    }
    phase_strip.add_child(&phase_bar_track);

    preview_frame.add_child(&phase_strip);
    right_pane.add_child(&preview_frame);

    // Inspector item details below preview stage.
    let init_spec = initial_kind.spec();
    let mut detail_title_label =
        make_bold_label(init_spec.name, FONT_TITLE_LG_PX, rgb(ESPRESSO_INK_RGB));
    detail_title_label.set_clip_text(true);
    set_control_rect(&mut detail_title_label, DETAIL_TITLE_RECT_PX);
    right_pane.add_child(&detail_title_label);

    let mut detail_slot_pill = Panel::new_alloc();
    detail_slot_pill.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut detail_slot_pill, DETAIL_SLOT_PILL_RECT_PX);
    detail_slot_pill
        .add_theme_stylebox_override("panel", &styles.slot_pills[init_spec.slot.index()]);
    let d_pill_w = DETAIL_SLOT_PILL_RECT_PX[2] - DETAIL_SLOT_PILL_RECT_PX[0];
    let d_pill_h = DETAIL_SLOT_PILL_RECT_PX[3] - DETAIL_SLOT_PILL_RECT_PX[1];
    let detail_slot_icon = make_sticker_icon_rect(
        slot_sticker_icon(init_spec.slot),
        Vector2::new(6.0, (d_pill_h - 14.0) * 0.5),
        Vector2::new(14.0, 14.0),
    );
    detail_slot_pill.add_child(&detail_slot_icon);
    let mut detail_slot_label = make_bold_label(
        "HEAD SLOT",
        FONT_CAPTION_PX,
        rgb(slot_ink_rgb(init_spec.slot)),
    );
    detail_slot_label.set_position(Vector2::new(22.0, 0.0));
    detail_slot_label.set_size(Vector2::new(d_pill_w - 26.0, d_pill_h));
    detail_slot_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    detail_slot_label.set_vertical_alignment(VerticalAlignment::CENTER);
    detail_slot_pill.add_child(&detail_slot_label);
    right_pane.add_child(&detail_slot_pill);

    let mut detail_tagline_label =
        make_label(init_spec.tagline, FONT_SMALL_PX, rgb(COCOA_MUTED_RGB));
    detail_tagline_label.set_clip_text(true);
    set_control_rect(&mut detail_tagline_label, DETAIL_TAGLINE_RECT_PX);
    right_pane.add_child(&detail_tagline_label);

    // Active Ability ([V]) box.
    let mut ability_box = Panel::new_alloc();
    ability_box.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut ability_box, ABILITY_BOX_RECT_PX);
    ability_box.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgb(WARN_BG_RGB),
            rgb(GOLD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_CARD_PX,
            0.0,
        ),
    );

    let ability_hdr_icon = make_sticker_icon_rect(
        StickerIcon::LightningBurst,
        Vector2::new(10.0, 7.0),
        Vector2::new(15.0, 15.0),
    );
    ability_box.add_child(&ability_hdr_icon);

    let mut ability_title_label = make_bold_label(
        "ACTIVE [V]  •  Party Popper",
        FONT_SUBHEAD_PX,
        rgb(GOLD_INK_RGB),
    );
    ability_title_label.set_clip_text(true);
    set_control_rect(&mut ability_title_label, ABILITY_TITLE_RECT_PX);
    ability_box.add_child(&ability_title_label);

    let mut cd_pill = Panel::new_alloc();
    cd_pill.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut cd_pill, ABILITY_CD_PILL_RECT_PX);
    cd_pill.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgb(CYAN_BG_RGB),
            rgb(CYAN_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_PIN_PX,
            0.0,
        ),
    );
    let mut ability_cd_label = make_bold_label("CD: 2.5s", FONT_CAPTION_PX, rgb(TEAL_INK_RGB));
    ability_cd_label.set_position(Vector2::ZERO);
    ability_cd_label.set_size(Vector2::new(
        ABILITY_CD_PILL_RECT_PX[2] - ABILITY_CD_PILL_RECT_PX[0],
        ABILITY_CD_PILL_RECT_PX[3] - ABILITY_CD_PILL_RECT_PX[1],
    ));
    ability_cd_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    ability_cd_label.set_vertical_alignment(VerticalAlignment::CENTER);
    cd_pill.add_child(&ability_cd_label);
    ability_box.add_child(&cd_pill);

    let mut ability_desc_label =
        make_label(init_spec.ability_desc, FONT_SMALL_PX, rgb(ESPRESSO_INK_RGB));
    ability_desc_label.set_autowrap_mode(AutowrapMode::WORD_SMART);
    set_control_rect(&mut ability_desc_label, ABILITY_DESC_RECT_PX);
    ability_box.add_child(&ability_desc_label);

    let mut ctrl_hint_pill = Panel::new_alloc();
    ctrl_hint_pill.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut ctrl_hint_pill, ABILITY_CTRL_HINT_RECT_PX);
    ctrl_hint_pill.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgb(CYAN_BG_RGB),
            rgb(CYAN_RGB),
            BORDER_HAIRLINE_PX,
            RADIUS_BADGE_PX,
            0.0,
        ),
    );
    let mut ability_ctrl_hint_label =
        make_bold_label(init_spec.control_hint, FONT_CAPTION_PX, rgb(TEAL_INK_RGB));
    ability_ctrl_hint_label.set_position(Vector2::new(8.0, 0.0));
    ability_ctrl_hint_label.set_size(Vector2::new(
        ABILITY_CTRL_HINT_RECT_PX[2] - ABILITY_CTRL_HINT_RECT_PX[0] - 16.0,
        ABILITY_CTRL_HINT_RECT_PX[3] - ABILITY_CTRL_HINT_RECT_PX[1],
    ));
    ability_ctrl_hint_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    ability_ctrl_hint_label.set_vertical_alignment(VerticalAlignment::CENTER);
    ability_ctrl_hint_label.set_clip_text(true);
    ctrl_hint_pill.add_child(&ability_ctrl_hint_label);
    ability_box.add_child(&ctrl_hint_pill);
    right_pane.add_child(&ability_box);

    // Passive Perk box.
    let mut passive_box = Panel::new_alloc();
    passive_box.set_mouse_filter(MouseFilter::IGNORE);
    set_control_rect(&mut passive_box, PASSIVE_BOX_RECT_PX);
    passive_box.add_theme_stylebox_override(
        "panel",
        &make_box_style(
            rgb(EMERALD_BG_RGB),
            rgb(EMERALD_RGB),
            BORDER_STANDARD_PX,
            RADIUS_CARD_PX,
            0.0,
        ),
    );

    let passive_hdr_icon = make_sticker_icon_rect(
        StickerIcon::Sparkle,
        Vector2::new(10.0, 5.0),
        Vector2::new(13.0, 13.0),
    );
    passive_box.add_child(&passive_hdr_icon);

    let mut passive_hdr = make_bold_label("PASSIVE PERK", FONT_CAPTION_PX, rgb(LIME_INK_RGB));
    set_control_rect(&mut passive_hdr, PASSIVE_HDR_RECT_PX);
    passive_box.add_child(&passive_hdr);

    let mut passive_desc_label = make_label(
        init_spec.passive_summary,
        FONT_SMALL_PX,
        rgb(ESPRESSO_INK_RGB),
    );
    passive_desc_label.set_autowrap_mode(AutowrapMode::WORD_SMART);
    set_control_rect(&mut passive_desc_label, PASSIVE_DESC_RECT_PX);
    passive_box.add_child(&passive_desc_label);
    right_pane.add_child(&passive_box);

    // Action buttons row: EQUIP/UNEQUIP + BIND TO [V] + REPLAY PREVIEW.
    let mut equip_button = make_action_button(
        "EQUIP",
        FONT_EMPHASIS_PX,
        &styles.equip_btn_normal,
        &styles.equip_btn_hover,
        &styles.equip_btn_focus,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        Color::WHITE,
        true,
    );
    equip_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut equip_button, BTN_EQUIP_RECT_PX);
    attach_button_icon(&mut equip_button, StickerIcon::CheckBadge, 18.0, 12.0);
    right_pane.add_child(&equip_button);

    let mut bind_v_button = make_action_button(
        "BIND TO [V]",
        FONT_BODY_PX,
        &styles.bind_idle_normal,
        &styles.bind_idle_hover,
        &styles.bind_idle_focus,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        Color::WHITE,
        true,
    );
    bind_v_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut bind_v_button, BTN_BIND_V_RECT_PX);
    attach_button_icon(&mut bind_v_button, StickerIcon::Sparkle, 16.0, 8.0);
    right_pane.add_child(&bind_v_button);

    let replay_big_normal = make_puffy_stylebox(PALETTE_PURPLE, PuffyShape::CompactPill, 4.0);
    let replay_big_hover = make_puffy_stylebox(PALETTE_BERRY, PuffyShape::CompactPill, 4.0);
    let replay_big_focus: Gd<StyleBox> =
        make_focus_style(rgb(VIOLET_RGB), RADIUS_CARD_PX, 4.0).upcast();
    let mut replay_button = make_action_button(
        "REPLAY\nPREVIEW",
        FONT_SMALL_PX,
        &replay_big_normal,
        &replay_big_hover,
        &replay_big_focus,
        &styles.common.action_pressed,
        &styles.common.disabled_btn,
        Color::WHITE,
        true,
    );
    replay_button.set_focus_mode(FocusMode::NONE);
    set_control_rect(&mut replay_button, BTN_REPLAY_RECT_PX);
    attach_button_icon(&mut replay_button, StickerIcon::MenuRefresh, 18.0, 9.0);
    right_pane.add_child(&replay_button);

    card.add_child(&right_pane);
    RightPaneWidgets {
        preview_stage_host,
        time_tint_overlay,
        time_tint_badge,
        time_tint_badge_label,
        preview_replay_mini_button,
        headless_title_label,
        headless_detail_label,
        phase_caption_label,
        phase_bar_fill,
        detail_title_label,
        detail_slot_pill,
        detail_slot_icon,
        detail_slot_label,
        detail_tagline_label,
        ability_title_label,
        ability_cd_label,
        ability_desc_label,
        ability_ctrl_hint_label,
        passive_desc_label,
        equip_button,
        bind_v_button,
        replay_button,
    }
}

impl WardrobeOverlay {
    /// Builds the hidden `[I]` Wearables Library & Live Ability Studio overlay directly on the heap
    /// (preventing a large stack frame on mobile render threads).
    #[inline(never)]
    pub fn new_boxed(
        hud_layer: &mut Gd<CanvasLayer>,
        ferret_assets: &FerretSharedAssets,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Box<Self> {
        Box::new(Self::new(hud_layer, ferret_assets, mats, mesh_cache, vfx_shaders))
    }

    /// Builds the hidden `[I]` Wearables Library & Live Ability Studio overlay under `hud_layer`.
    #[inline(never)]
    pub fn new(
        hud_layer: &mut Gd<CanvasLayer>,
        ferret_assets: &FerretSharedAssets,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let styles = build_wardrobe_styles();
        let initial_kind = GearKind::RedSoloCup;

        let mut root = Control::new_alloc();
        root.set_name("WardrobeOverlay");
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
            StickerIcon::GearRollerSkates,
            Vector2::new(20.0, 13.0),
            Vector2::new(26.0, 26.0),
        );
        card.add_child(&title_icon);

        // Header bar.
        let mut title = make_bold_label(
            "WEARABLES LIBRARY & ABILITY STUDIO",
            FONT_TITLE_XL_PX - 1,
            rgb(ESPRESSO_INK_RGB),
        );
        title.set_vertical_alignment(VerticalAlignment::CENTER);
        set_control_rect(&mut title, HEADER_TITLE_RECT_PX);
        card.add_child(&title);

        let mut summary_label = make_bold_label(
            "3 / 5 Slots Equipped  •  Active [V]: Red Solo Cup",
            FONT_BODY_PX,
            rgb(TEAL_INK_RGB),
        );
        summary_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        summary_label.set_vertical_alignment(VerticalAlignment::CENTER);
        set_control_rect(&mut summary_label, HEADER_SUMMARY_RECT_PX);
        card.add_child(&summary_label);

        let mut close_button = make_action_button(
            "Close [I / Esc]",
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
        set_control_rect(&mut close_button, HEADER_CLOSE_RECT_PX);
        attach_button_icon(&mut close_button, StickerIcon::CancelCross, 15.0, 8.0);
        card.add_child(&close_button);

        // Left pane: 6 clickable slot filter tabs dynamically labeled from `GearKind::COUNT`.
        let mut tab_label_buf = String::with_capacity(16);
        let tab_buttons: [Gd<Button>; TAB_COUNT] = std::array::from_fn(|idx| {
            let tab = WardrobeTab::ALL[idx];
            let is_first = idx == 0;
            write_tab_label(tab, &mut tab_label_buf);
            let mut btn = make_action_button(
                &tab_label_buf,
                FONT_CAPTION_PX,
                &styles.common.tab_inactive,
                &styles.common.tab_hover,
                &styles.common.tab_focus,
                &styles.common.tab_active,
                &styles.common.disabled_btn,
                rgb(COCOA_MUTED_RGB),
                false,
            );
            attach_button_icon(&mut btn, tab_sticker_icon(tab), 15.0, 5.0);
            apply_tab_state(&mut btn, &styles.common, is_first);
            set_control_rect(&mut btn, tab_rect_px(idx));
            card.add_child(&btn);
            btn
        });

        // Warm recessed inner well framing the scrollable wearable grid.
        let mut grid_well = Panel::new_alloc();
        grid_well.set_mouse_filter(MouseFilter::IGNORE);
        set_control_rect(&mut grid_well, GRID_SCROLL_RECT_PX);
        grid_well.add_theme_stylebox_override("panel", &make_recessed_well_style());
        card.add_child(&grid_well);

        // Left pane: Scrollable 2-column grid of all 150 wearables (75 rows).
        let mut grid_scroll = ScrollContainer::new_alloc();
        set_control_rect(&mut grid_scroll, GRID_SCROLL_RECT_PX);
        grid_scroll.set_horizontal_scroll_mode(ScrollMode::DISABLED);
        grid_scroll.set_vertical_scroll_mode(ScrollMode::AUTO);
        style_toybox_scrollbar(&mut grid_scroll);

        let mut grid_canvas = Control::new_alloc();
        let initial_h = two_col_total_height_px(GearKind::COUNT);
        grid_canvas.set_custom_minimum_size(Vector2::new(GRID_INNER_W_PX, initial_h));
        grid_canvas.set_size(Vector2::new(GRID_INNER_W_PX, initial_h));
        let item_cards = build_item_cards(&mut grid_canvas, &styles);
        grid_scroll.add_child(&grid_canvas);
        card.add_child(&grid_scroll);

        // Left pane: Bottom-left Equipped Slots Bar.
        let (slot_cards, starter_kit_button, unequip_all_button) =
            build_slots_bar(&mut card, &styles);

        // Right pane: Live Ability Preview Studio & Inspector (3D stage built lazily on first open).
        let has_gpu = RenderingServer::singleton()
            .get_rendering_device()
            .is_some();
        let init_frame = AbilityPreviewSim::sample_at(initial_kind, 0.0, false);
        let right = build_right_pane(
            &mut card,
            initial_kind,
            init_frame.phase_label,
            &styles,
            has_gpu,
        );
        let pending_stage_assets = has_gpu.then(|| PreviewStageAssets {
            ferret_assets: ferret_assets.clone(),
            mats: mats.clone(),
            mesh_cache: mesh_cache.clone(),
            vfx_shaders: vfx_shaders.clone(),
        });

        // Footer bar.
        let mut footer_left_label = make_label(
            "Click any wearable to live-preview its ability  •  Arrows + Enter to browse/equip  •  Press [V] in world to trigger active ability",
            FONT_SMALL_PX,
            rgb(COCOA_MUTED_RGB),
        );
        set_control_rect(&mut footer_left_label, FOOTER_LEFT_RECT_PX);
        card.add_child(&footer_left_label);

        let mut footer_right_label = make_bold_label(
            "[I / Esc] Close  •  [B] Cycle [V]",
            FONT_SMALL_PX,
            rgb(GOLD_INK_RGB),
        );
        footer_right_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        set_control_rect(&mut footer_right_label, FOOTER_RIGHT_RECT_PX);
        card.add_child(&footer_right_label);

        root.add_child(&card);
        hud_layer.add_child(&root);

        Self {
            root,
            summary_label,
            close_button,
            tab_buttons,
            grid_scroll,
            grid_canvas,
            item_cards,
            slot_cards,
            starter_kit_button,
            unequip_all_button,
            preview_stage_host: right.preview_stage_host,
            stage_3d: None,
            pending_stage_assets,
            time_tint_overlay: right.time_tint_overlay,
            time_tint_badge: right.time_tint_badge,
            time_tint_badge_label: right.time_tint_badge_label,
            preview_replay_mini_button: right.preview_replay_mini_button,
            headless_title_label: right.headless_title_label,
            headless_detail_label: right.headless_detail_label,
            phase_caption_label: right.phase_caption_label,
            phase_bar_fill: right.phase_bar_fill,
            detail_title_label: right.detail_title_label,
            detail_slot_pill: right.detail_slot_pill,
            detail_slot_icon: right.detail_slot_icon,
            detail_slot_label: right.detail_slot_label,
            detail_tagline_label: right.detail_tagline_label,
            ability_title_label: right.ability_title_label,
            ability_cd_label: right.ability_cd_label,
            ability_desc_label: right.ability_desc_label,
            ability_ctrl_hint_label: right.ability_ctrl_hint_label,
            passive_desc_label: right.passive_desc_label,
            equip_button: right.equip_button,
            bind_v_button: right.bind_v_button,
            replay_button: right.replay_button,
            footer_left_label,
            footer_right_label,
            styles,
            visible: false,
            active_tab: WardrobeTab::All,
            selected_kind: initial_kind,
            preview_sim: AbilityPreviewSim::new(initial_kind),
            last_phase_idx: None,
            last_phase_kind: None,
            last_phase_label: init_frame.phase_label,
            last_time_tint_mode: PreviewTimeTint::None,
            last_dirty_key: None,
            force_dirty: true,
            prev_close_pressed: false,
            prev_tab_pressed: [false; TAB_COUNT],
            prev_item_pressed: [false; GearKind::COUNT],
            prev_slot_pressed: [false; GearSlot::COUNT],
            prev_starter_pressed: false,
            prev_unequip_all_pressed: false,
            prev_equip_pressed: false,
            prev_bind_v_pressed: false,
            prev_replay_pressed: false,
            prev_replay_mini_pressed: false,
            scratch_buf: String::with_capacity(192),
            ability_badge_buf: String::with_capacity(16),
            detonate_badge_buf: String::with_capacity(16),
        }
    }

    #[inline]
    fn is_ui_valid(&self) -> bool {
        self.root.is_instance_valid()
            && self.close_button.is_instance_valid()
            && self.grid_scroll.is_instance_valid()
            && self.grid_canvas.is_instance_valid()
    }

    fn ensure_stage_3d(&mut self) {
        if self.stage_3d.is_some() || !self.preview_stage_host.is_instance_valid() {
            return;
        }
        let Some(assets) = self.pending_stage_assets.take() else {
            return;
        };
        if RenderingServer::singleton()
            .get_rendering_device()
            .is_none()
        {
            return;
        }
        self.stage_3d = Some(Box::new(PreviewStage3D::new(
            &mut self.preview_stage_host,
            self.selected_kind,
            &assets.ferret_assets,
            &assets.mats,
            &assets.mesh_cache,
            &assets.vfx_shaders,
        )));
    }

    /// Returns `true` while the Wardrobe overlay is open.
    #[inline]
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Shows or hides the Wardrobe overlay, lazily constructing `PreviewStage3D` on first open
    /// and toggling its `SubViewport` update mode so it costs zero GPU/CPU time while hidden.
    pub fn set_visible(&mut self, visible: bool, loadout: &GearLoadout, input: &InputManager) {
        if !self.is_ui_valid() {
            self.visible = false;
            return;
        }
        if visible {
            self.ensure_stage_3d();
        }
        self.root.set_visible(visible);
        if let Some(stage) = &mut self.stage_3d {
            stage.set_active(visible);
        }
        if self.visible != visible {
            self.visible = visible;
            self.reset_button_edges();
            if visible {
                self.force_dirty = true;
                self.refresh_loadout_ui(loadout, input);
                let frame = self.preview_sim.step(0.0);
                self.apply_preview_frame(0.0, &frame);
            }
        } else if visible {
            self.refresh_loadout_ui(loadout, input);
        }
    }

    /// Currently selected wearable shown in the inspector & live ability preview.
    #[inline]
    pub fn selected_kind(&self) -> GearKind {
        self.selected_kind
    }

    /// Selects `kind`, ensures it is visible in the grid, restarts its live ability preview,
    /// and marks the inspector dirty so the next `step_and_poll`/`set_visible` refreshes labels.
    pub fn select_kind(&mut self, kind: GearKind, loadout: &GearLoadout) {
        if !self.is_ui_valid() {
            self.visible = false;
            return;
        }
        if let WardrobeTab::Slot(slot) = self.active_tab
            && slot != kind.slot()
        {
            self.set_active_tab(WardrobeTab::All);
        }
        self.select_kind_in_current_tab(kind, loadout, None);
    }

    /// Handles keyboard and gamepad navigation across the 2-column grid, 6 slot filter tabs,
    /// quick equip (`confirm`), bind active ability (`secondary`), replay preview (`tertiary`),
    /// smooth vertical scrolling (`scroll_y`), and close (`cancel`).
    pub fn handle_nav(
        &mut self,
        nav: &UiNavState,
        loadout: &GearLoadout,
    ) -> Option<WardrobeAction> {
        if !self.is_ui_valid() {
            self.visible = false;
            return None;
        }
        if !self.visible {
            return None;
        }
        if nav.cancel {
            return Some(WardrobeAction::Close);
        }

        if nav.tab_prev || nav.tab_next {
            let cur = self.active_tab.index();
            let next_idx = if nav.tab_next {
                (cur + 1) % TAB_COUNT
            } else {
                (cur + TAB_COUNT - 1) % TAB_COUNT
            };
            let next_tab = WardrobeTab::ALL[next_idx];
            self.set_active_tab(next_tab);
            let visible = visible_items_for_tab(next_tab);
            if !visible.contains(&self.selected_kind)
                && let Some(&first) = visible.first()
            {
                self.select_kind_in_current_tab(first, loadout, None);
            } else {
                self.force_dirty = true;
            }
        }

        if nav.scroll_y.is_finite() && nav.scroll_y.abs() > 0.01 {
            let visible_count = visible_items_for_tab(self.active_tab).len();
            let view_h = GRID_SCROLL_RECT_PX[3] - GRID_SCROLL_RECT_PX[1];
            let max_scroll = (two_col_total_height_px(visible_count) - view_h).max(0.0);
            let next = step_scroll_offset_px(
                self.grid_scroll.get_v_scroll(),
                nav.scroll_y,
                SMOOTH_SCROLL_PX_PER_TICK,
                Some(max_scroll),
            );
            self.grid_scroll.set_v_scroll(next);
        }

        if nav.move_x != 0 || nav.move_y != 0 {
            let visible = visible_items_for_tab(self.active_tab);
            let cur_idx = visible
                .iter()
                .position(|&k| k == self.selected_kind)
                .unwrap_or(0);
            let next_idx =
                step_grid_navigation(cur_idx, visible.len(), nav.move_x as i32, nav.move_y as i32);
            if let Some(&next_kind) = visible.get(next_idx)
                && next_kind != self.selected_kind
            {
                self.select_kind_in_current_tab(next_kind, loadout, None);
            }
        }

        if nav.tertiary {
            self.restart_preview();
        }
        if nav.confirm {
            return Some(WardrobeAction::ToggleEquip(self.selected_kind));
        }
        if nav.secondary {
            return Some(bind_action_for(self.selected_kind, loadout));
        }
        None
    }

    /// Steps the live ability preview simulation (when visible), refreshes dirty UI state,
    /// and polls all Wardrobe buttons for user actions.
    pub fn step_and_poll(
        &mut self,
        dt: f32,
        loadout: &GearLoadout,
        input: &InputManager,
    ) -> Option<WardrobeAction> {
        if !self.is_ui_valid() {
            self.visible = false;
            return None;
        }
        if !self.visible {
            return None;
        }

        self.refresh_loadout_ui(loadout, input);

        let sim_dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let frame = self.preview_sim.step(sim_dt);
        self.apply_preview_frame(sim_dt, &frame);

        if poll_edge(self.close_button.is_pressed(), &mut self.prev_close_pressed) {
            return Some(WardrobeAction::Close);
        }

        if poll_edge(
            self.starter_kit_button.is_pressed(),
            &mut self.prev_starter_pressed,
        ) {
            return Some(WardrobeAction::EquipStarterKit);
        }

        if poll_edge(
            self.unequip_all_button.is_pressed(),
            &mut self.prev_unequip_all_pressed,
        ) {
            return Some(WardrobeAction::UnequipAll);
        }

        if poll_edge(self.equip_button.is_pressed(), &mut self.prev_equip_pressed) {
            return Some(WardrobeAction::ToggleEquip(self.selected_kind));
        }

        if poll_edge(
            self.bind_v_button.is_pressed(),
            &mut self.prev_bind_v_pressed,
        ) {
            return Some(bind_action_for(self.selected_kind, loadout));
        }

        let replay_clicked = poll_edge(
            self.replay_button.is_pressed(),
            &mut self.prev_replay_pressed,
        ) | poll_edge(
            self.preview_replay_mini_button.is_pressed(),
            &mut self.prev_replay_mini_pressed,
        );
        if replay_clicked {
            self.restart_preview();
        }

        // Poll the 6 slot filter tabs.
        for tab in WardrobeTab::ALL {
            let idx = tab.index();
            if poll_edge(
                self.tab_buttons[idx].is_pressed(),
                &mut self.prev_tab_pressed[idx],
            ) {
                self.set_active_tab(tab);
                let visible = visible_items_for_tab(tab);
                if !visible.contains(&self.selected_kind)
                    && let Some(&first) = visible.first()
                {
                    self.select_kind_in_current_tab(first, loadout, Some(input));
                } else {
                    self.force_dirty = true;
                    self.refresh_loadout_ui(loadout, input);
                }
            }
        }

        // Poll visible wearable grid cards (clicking selects & restarts live preview immediately).
        let visible_items = visible_items_for_tab(self.active_tab);
        for &kind in visible_items {
            let idx = kind as usize;
            if poll_edge(
                self.item_cards[idx].button.is_pressed(),
                &mut self.prev_item_pressed[idx],
            ) {
                self.select_kind_in_current_tab(kind, loadout, Some(input));
            }
        }

        // Poll bottom-left Equipped Slot mini-cards.
        for slot in GearSlot::ALL {
            let idx = slot.index();
            if poll_edge(
                self.slot_cards[idx].button.is_pressed(),
                &mut self.prev_slot_pressed[idx],
            ) {
                if let Some(equipped_kind) = loadout.equipped_in_slot(slot) {
                    self.select_kind(equipped_kind, loadout);
                    self.refresh_loadout_ui(loadout, input);
                } else {
                    self.set_active_tab(WardrobeTab::Slot(slot));
                    if let Some(&first) = GearKind::all_in_slot(slot).first() {
                        self.select_kind_in_current_tab(first, loadout, Some(input));
                    }
                }
            }
        }

        None
    }

    /// Current live preview phase caption string (used by HUD & headless verification tests).
    #[inline]
    pub fn preview_phase_label(&self) -> &'static str {
        self.last_phase_label
    }

    /// Current elapsed seconds within the looping preview choreography (`0.0..cycle_duration_secs`).
    #[inline]
    pub fn preview_time_secs(&self) -> f32 {
        self.preview_sim.elapsed_secs()
    }

    /// Cleanly disables and frees the isolated `SubViewport` world and UI overlay nodes on exit.
    pub fn shutdown(&mut self) {
        self.visible = false;
        self.pending_stage_assets = None;
        if let Some(mut stage) = self.stage_3d.take() {
            stage.shutdown();
        }
        if self.root.is_instance_valid() {
            if let Some(mut parent) = self.root.get_parent() {
                parent.remove_child(&self.root);
            }
            self.root.queue_free();
        }
        clear_ui_art_cache();
        clear_ui_theme_cache();
    }

    fn select_kind_in_current_tab(
        &mut self,
        kind: GearKind,
        loadout: &GearLoadout,
        input: Option<&InputManager>,
    ) {
        if !self.is_ui_valid() {
            self.visible = false;
            return;
        }
        self.selected_kind = kind;
        self.preview_sim.set_kind(kind);
        self.last_phase_idx = None;
        self.last_phase_kind = None;
        if let Some(stage) = &mut self.stage_3d {
            stage.select_wearable(kind);
        }
        self.force_dirty = true;
        if let Some(input_mgr) = input {
            self.refresh_loadout_ui(loadout, input_mgr);
        }
        let frame = self.preview_sim.step(0.0);
        self.apply_preview_frame(0.0, &frame);
        self.scroll_to_selected_card();
    }

    fn restart_preview(&mut self) {
        if !self.is_ui_valid() {
            self.visible = false;
            return;
        }
        self.preview_sim.replay();
        self.last_phase_idx = None;
        if let Some(stage) = &mut self.stage_3d {
            stage.clear_particles();
        }
        let frame = self.preview_sim.step(0.0);
        self.apply_preview_frame(0.0, &frame);
    }

    fn set_active_tab(&mut self, tab: WardrobeTab) {
        if self.active_tab == tab || !self.is_ui_valid() {
            return;
        }
        self.active_tab = tab;
        self.prev_item_pressed = [false; GearKind::COUNT];

        for candidate in WardrobeTab::ALL {
            let idx = candidate.index();
            apply_tab_state(
                &mut self.tab_buttons[idx],
                &self.styles.common,
                candidate == tab,
            );
        }

        // Hide all cards, then pack only the active filter's cards into the 2-column grid (zero alloc).
        for card in &mut self.item_cards {
            card.button.set_visible(false);
        }
        let visible = visible_items_for_tab(tab);
        for (vis_idx, &kind) in visible.iter().enumerate() {
            let card = &mut self.item_cards[kind as usize];
            set_control_rect(&mut card.button, two_col_card_rect_px(vis_idx));
            card.button.set_visible(true);
        }
        let total_h = two_col_total_height_px(visible.len());
        self.grid_canvas
            .set_custom_minimum_size(Vector2::new(GRID_INNER_W_PX, total_h));
        self.grid_canvas
            .set_size(Vector2::new(GRID_INNER_W_PX, total_h));
        self.grid_scroll.set_v_scroll(0);
        self.force_dirty = true;
    }

    fn scroll_to_selected_card(&mut self) {
        if !self.grid_scroll.is_instance_valid() {
            return;
        }
        let visible = visible_items_for_tab(self.active_tab);
        let Some(vis_idx) = visible.iter().position(|&k| k == self.selected_kind) else {
            return;
        };
        let rect = two_col_card_rect_px(vis_idx);
        let view_h = GRID_SCROLL_RECT_PX[3] - GRID_SCROLL_RECT_PX[1];
        let cur_scroll = self.grid_scroll.get_v_scroll() as f32;
        if rect[1] < cur_scroll {
            self.grid_scroll.set_v_scroll(rect[1].max(0.0) as i32);
        } else if rect[3] > cur_scroll + view_h {
            self.grid_scroll
                .set_v_scroll((rect[3] - view_h + 4.0).max(0.0) as i32);
        }
    }

    fn reset_button_edges(&mut self) {
        self.prev_close_pressed = false;
        self.prev_tab_pressed = [false; TAB_COUNT];
        self.prev_item_pressed = [false; GearKind::COUNT];
        self.prev_slot_pressed = [false; GearSlot::COUNT];
        self.prev_starter_pressed = false;
        self.prev_unequip_all_pressed = false;
        self.prev_equip_pressed = false;
        self.prev_bind_v_pressed = false;
        self.prev_replay_pressed = false;
        self.prev_replay_mini_pressed = false;
    }

    fn apply_preview_frame(&mut self, dt: f32, frame: &PreviewFrame) {
        if !self.is_ui_valid() {
            self.visible = false;
            return;
        }
        self.last_phase_label = frame.phase_label;

        if self.last_phase_idx != Some(frame.phase_idx) || self.last_phase_kind != Some(frame.kind)
        {
            self.last_phase_idx = Some(frame.phase_idx);
            self.last_phase_kind = Some(frame.kind);

            self.scratch_buf.clear();
            write_fmt(
                &mut self.scratch_buf,
                format_args!("LIVE PREVIEW  •  {}", frame.phase_label),
            );
            self.phase_caption_label.set_text(&self.scratch_buf);
            self.phase_bar_fill.set_color(rgb(frame.kind.accent_rgb()));

            if self.stage_3d.is_none() {
                let spec = frame.kind.spec();
                self.headless_title_label.set_text(spec.name);
                self.scratch_buf.clear();
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("{}  •  {}", spec.ability_name, frame.phase_label),
                );
                self.headless_detail_label.set_text(&self.scratch_buf);
            }
        }

        let safe_progress = if frame.cycle_progress.is_finite() {
            frame.cycle_progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fill_w = PREVIEW_BAR_MAX_W_PX * safe_progress;
        let fill_h = PREVIEW_BAR_TRACK_RECT_PX[3] - PREVIEW_BAR_TRACK_RECT_PX[1];
        self.phase_bar_fill.set_size(Vector2::new(fill_w, fill_h));

        let tint_mode = frame.vfx.time_tint_mode;
        if self.last_time_tint_mode != tint_mode {
            self.last_time_tint_mode = tint_mode;
            match tint_mode {
                PreviewTimeTint::None => {
                    self.time_tint_overlay.set_visible(false);
                    self.time_tint_badge.set_visible(false);
                }
                PreviewTimeTint::SlowMo => {
                    self.time_tint_overlay
                        .add_theme_stylebox_override("panel", &self.styles.time_tint_slow_overlay);
                    self.time_tint_overlay.set_visible(true);
                    self.time_tint_badge
                        .add_theme_stylebox_override("panel", &self.styles.time_badge_slow);
                    self.time_tint_badge_label
                        .add_theme_color_override("font_color", rgb(TEAL_INK_RGB));
                    if let Some(badge) = time_tint_badge_text(tint_mode) {
                        self.time_tint_badge_label.set_text(badge);
                    }
                    self.time_tint_badge.set_visible(true);
                }
                PreviewTimeTint::Frozen => {
                    self.time_tint_overlay.add_theme_stylebox_override(
                        "panel",
                        &self.styles.time_tint_frozen_overlay,
                    );
                    self.time_tint_overlay.set_visible(true);
                    self.time_tint_badge
                        .add_theme_stylebox_override("panel", &self.styles.time_badge_frozen);
                    self.time_tint_badge_label
                        .add_theme_color_override("font_color", rgb(PURPLE_INK_RGB));
                    if let Some(badge) = time_tint_badge_text(tint_mode) {
                        self.time_tint_badge_label.set_text(badge);
                    }
                    self.time_tint_badge.set_visible(true);
                }
            }
        }

        if let Some(stage) = &mut self.stage_3d {
            stage.apply_frame(dt, frame);
        }
    }

    fn refresh_loadout_ui(&mut self, loadout: &GearLoadout, input: &InputManager) {
        if !self.is_ui_valid() {
            self.visible = false;
            return;
        }
        let input_rev = input.display_revision();
        let key = LoadoutDirtyKey {
            equipped_mask: loadout.equipped_mask(),
            active_ability: loadout.active_ability_gear(),
            selected_kind: self.selected_kind,
            active_tab: self.active_tab,
            input_display_rev: input_rev,
        };
        if !self.force_dirty && self.last_dirty_key == Some(key) {
            return;
        }
        self.force_dirty = false;
        self.last_dirty_key = Some(key);

        let device = input.active_device();
        let fam = input.resolved_family();
        self.ability_badge_buf.clear();
        input.write_badge(GameAction::WearableAbility, &mut self.ability_badge_buf);
        self.detonate_badge_buf.clear();
        input.write_badge(GameAction::DetonateSplatiens, &mut self.detonate_badge_buf);

        // Header close button & footer legends.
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
                input.write_badge(GameAction::ToggleWardrobe, &mut self.scratch_buf);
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
                        "[{}/{}] Tabs  •  [D-Pad/Stick] Browse  •  [{}] Equip  •  [{}] Bind {}  •  [{}] Replay",
                        fam.ui_tab_prev_label(),
                        fam.ui_tab_next_label(),
                        fam.ui_confirm_label(),
                        fam.ui_secondary_label(),
                        self.ability_badge_buf,
                        fam.ui_tertiary_label()
                    ),
                );
            }
            InputDeviceKind::KeyboardMouse => {
                self.scratch_buf
                    .push_str("Click or Arrows + Enter to browse/equip  •  Press ");
                self.scratch_buf.push_str(&self.ability_badge_buf);
                self.scratch_buf
                    .push_str(" in world to trigger active ability");
            }
            InputDeviceKind::Touch => {
                self.scratch_buf
                    .push_str("Tap wearables to preview & equip  •  Tap Ability in world to trigger");
            }
        }
        self.footer_left_label.set_text(&self.scratch_buf);

        self.scratch_buf.clear();
        match device {
            InputDeviceKind::Gamepad => {
                write_fmt(
                    &mut self.scratch_buf,
                    format_args!("[{}] Close  •  ", fam.ui_cancel_label()),
                );
                input.write_badge(GameAction::CycleAbility, &mut self.scratch_buf);
                self.scratch_buf.push_str(" Cycle ");
                self.scratch_buf.push_str(&self.ability_badge_buf);
            }
            InputDeviceKind::KeyboardMouse => {
                input.write_badge(GameAction::ToggleWardrobe, &mut self.scratch_buf);
                self.scratch_buf.push_str(" / ");
                input.write_badge(GameAction::PauseBack, &mut self.scratch_buf);
                self.scratch_buf.push_str(" Close  •  ");
                input.write_badge(GameAction::CycleAbility, &mut self.scratch_buf);
                self.scratch_buf.push_str(" Cycle ");
                self.scratch_buf.push_str(&self.ability_badge_buf);
            }
            InputDeviceKind::Touch => {
                self.scratch_buf
                    .push_str("Tap tabs to filter slots  •  Tap Close to return");
            }
        }
        self.footer_right_label.set_text(&self.scratch_buf);

        // Header summary counter.
        let equipped_count = loadout.equipped_count();
        self.scratch_buf.clear();
        if let Some(active_kind) = key.active_ability {
            write_fmt(
                &mut self.scratch_buf,
                format_args!(
                    "{equipped_count} / {} Slots Equipped  •  Active {}: {}",
                    GearSlot::COUNT,
                    self.ability_badge_buf,
                    active_kind.name()
                ),
            );
        } else {
            write_fmt(
                &mut self.scratch_buf,
                format_args!(
                    "{equipped_count} / {} Slots Equipped  •  Active {}: None",
                    GearSlot::COUNT,
                    self.ability_badge_buf,
                ),
            );
        }
        self.summary_label.set_text(&self.scratch_buf);

        // Wearable cards state (per-card dirty-checked selection border, equipped & active badges).
        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("ACTIVE {}", self.ability_badge_buf),
        );
        for kind in GearKind::ALL {
            let idx = kind as usize;
            let equipped = loadout.is_equipped(kind);
            let is_active_v = key.active_ability == Some(kind);
            let selected = kind == self.selected_kind;
            let next_state = ItemCardVisualState {
                selected,
                equipped,
                is_active_v,
            };

            let card = &mut self.item_cards[idx];
            let prev_state = card.last_visual_state;
            if prev_state != next_state {
                card.last_visual_state = next_state;
                if prev_state.selected != selected || prev_state.equipped != equipped {
                    let card_style = match (selected, equipped) {
                        (true, true) => &self.styles.card_selected_equipped,
                        (true, false) => &self.styles.card_selected,
                        (false, true) => &self.styles.card_equipped,
                        (false, false) => &self.styles.card_normal,
                    };
                    let title_col = if selected {
                        rgb(GOLD_INK_RGB)
                    } else if equipped {
                        rgb(LIME_INK_RGB)
                    } else {
                        rgb(ESPRESSO_INK_RGB)
                    };
                    card.button
                        .add_theme_stylebox_override("normal", card_style);
                    card.name_label
                        .add_theme_color_override("font_color", title_col);
                }
                if prev_state.equipped != equipped {
                    card.equipped_badge.set_visible(equipped);
                }
                if prev_state.is_active_v != is_active_v {
                    card.active_badge.set_visible(is_active_v);
                }
            }
            if is_active_v && card.last_badge_input_rev != Some(input_rev) {
                card.last_badge_input_rev = Some(input_rev);
                card.active_badge_label.set_text(&self.scratch_buf);
            }
        }

        // Bottom-left 5-slot Equipped Loadout Bar.
        for slot in GearSlot::ALL {
            let idx = slot.index();
            let equipped = loadout.equipped_in_slot(slot);
            let is_active_slot = equipped.is_some() && equipped == key.active_ability;

            let slot_style = if is_active_slot {
                &self.styles.slot_active_v
            } else if equipped.is_some() {
                &self.styles.slot_filled
            } else {
                &self.styles.slot_empty
            };
            let card = &mut self.slot_cards[idx];
            card.button
                .add_theme_stylebox_override("normal", slot_style);

            self.scratch_buf.clear();
            self.scratch_buf.push_str(slot.short_label());
            if is_active_slot {
                self.scratch_buf.push(' ');
                self.scratch_buf.push_str(&self.ability_badge_buf);
            }
            card.header_label.set_text(&self.scratch_buf);
            card.active_star_icon.set_visible(is_active_slot);

            if let Some(kind) = equipped {
                card.item_label.set_text(kind.name());
                card.item_label.add_theme_color_override(
                    "font_color",
                    if is_active_slot {
                        rgb(GOLD_INK_RGB)
                    } else {
                        rgb(ESPRESSO_INK_RGB)
                    },
                );
            } else {
                card.item_label.set_text("Empty");
                card.item_label
                    .add_theme_color_override("font_color", rgb(COCOA_MUTED_RGB));
            }
        }

        // Right-pane Inspector details for `self.selected_kind`.
        let spec = self.selected_kind.spec();
        let selected_equipped = loadout.is_equipped(self.selected_kind);
        let selected_is_active_v = key.active_ability == Some(self.selected_kind);

        self.detail_title_label.set_text(spec.name);
        self.detail_slot_pill
            .add_theme_stylebox_override("panel", &self.styles.slot_pills[spec.slot.index()]);
        if let Some(tex) = make_sticker_texture(slot_sticker_icon(spec.slot)) {
            self.detail_slot_icon.set_texture(&tex);
        }
        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!("{} SLOT", spec.slot.short_label()),
        );
        self.detail_slot_label.set_text(&self.scratch_buf);
        self.detail_slot_label
            .add_theme_color_override("font_color", rgb(slot_ink_rgb(spec.slot)));
        self.detail_tagline_label.set_text(spec.tagline);

        self.scratch_buf.clear();
        write_fmt(
            &mut self.scratch_buf,
            format_args!(
                "ACTIVE {}  •  {}",
                self.ability_badge_buf, spec.ability_name
            ),
        );
        self.ability_title_label.set_text(&self.scratch_buf);

        self.scratch_buf.clear();
        self.scratch_buf.push_str("CD: ");
        write_cooldown_secs(&mut self.scratch_buf, spec.cooldown_secs);
        self.ability_cd_label.set_text(&self.scratch_buf);
        self.ability_desc_label.set_text(spec.ability_desc);
        write_remapped_hint(
            &mut self.scratch_buf,
            spec.control_hint,
            &self.ability_badge_buf,
            &self.detonate_badge_buf,
        );
        self.ability_ctrl_hint_label.set_text(&self.scratch_buf);
        self.passive_desc_label.set_text(spec.passive_summary);

        // EQUIP / UNEQUIP button styling.
        if selected_equipped {
            self.equip_button.set_text("UNEQUIP");
            update_button_icon(&mut self.equip_button, StickerIcon::CancelCross);
            self.equip_button
                .add_theme_stylebox_override("normal", &self.styles.unequip_btn_normal);
            self.equip_button
                .add_theme_stylebox_override("hover", &self.styles.unequip_btn_hover);
            self.equip_button
                .add_theme_stylebox_override("focus", &self.styles.unequip_btn_focus);
            self.equip_button
                .add_theme_color_override("font_color", Color::WHITE);
        } else {
            self.equip_button.set_text("EQUIP");
            update_button_icon(&mut self.equip_button, StickerIcon::CheckBadge);
            self.equip_button
                .add_theme_stylebox_override("normal", &self.styles.equip_btn_normal);
            self.equip_button
                .add_theme_stylebox_override("hover", &self.styles.equip_btn_hover);
            self.equip_button
                .add_theme_stylebox_override("focus", &self.styles.equip_btn_focus);
            self.equip_button
                .add_theme_color_override("font_color", Color::WHITE);
        }
        sync_button_icon_margins(&mut self.equip_button);

        // BIND TO active-ability button state.
        self.scratch_buf.clear();
        if selected_is_active_v {
            write_fmt(
                &mut self.scratch_buf,
                format_args!("ACTIVE ON {}", self.ability_badge_buf),
            );
            self.bind_v_button.set_text(&self.scratch_buf);
            update_button_icon(&mut self.bind_v_button, StickerIcon::PopupStar);
            self.bind_v_button
                .add_theme_stylebox_override("normal", &self.styles.bind_active_normal);
            self.bind_v_button
                .add_theme_stylebox_override("hover", &self.styles.bind_active_hover);
            self.bind_v_button
                .add_theme_stylebox_override("focus", &self.styles.bind_active_focus);
            self.bind_v_button
                .add_theme_color_override("font_color", Color::WHITE);
        } else if selected_equipped {
            write_fmt(
                &mut self.scratch_buf,
                format_args!("BIND TO {}", self.ability_badge_buf),
            );
            self.bind_v_button.set_text(&self.scratch_buf);
            update_button_icon(&mut self.bind_v_button, StickerIcon::Sparkle);
            self.bind_v_button
                .add_theme_stylebox_override("normal", &self.styles.bind_idle_normal);
            self.bind_v_button
                .add_theme_stylebox_override("hover", &self.styles.bind_idle_hover);
            self.bind_v_button
                .add_theme_stylebox_override("focus", &self.styles.bind_idle_focus);
            self.bind_v_button
                .add_theme_color_override("font_color", Color::WHITE);
        } else {
            write_fmt(
                &mut self.scratch_buf,
                format_args!("EQUIP & BIND {}", self.ability_badge_buf),
            );
            self.bind_v_button.set_text(&self.scratch_buf);
            update_button_icon(&mut self.bind_v_button, StickerIcon::Sparkle);
            self.bind_v_button
                .add_theme_stylebox_override("normal", &self.styles.bind_idle_normal);
            self.bind_v_button
                .add_theme_stylebox_override("hover", &self.styles.bind_idle_hover);
            self.bind_v_button
                .add_theme_stylebox_override("focus", &self.styles.bind_idle_focus);
            self.bind_v_button
                .add_theme_color_override("font_color", Color::WHITE);
        }
        sync_button_icon_margins(&mut self.bind_v_button);
    }
}

/// Canonical bind action for both the Bind button and gamepad `secondary` button.
#[inline]
fn bind_action_for(kind: GearKind, loadout: &GearLoadout) -> WardrobeAction {
    if loadout.is_equipped(kind) {
        WardrobeAction::SetActiveAbility(kind)
    } else {
        WardrobeAction::ToggleEquip(kind)
    }
}

/// Copies `template` into `buf`, substituting `[V]` and `[H]` tokens with live input badges
/// without allocating.
fn write_remapped_hint(
    buf: &mut String,
    template: &str,
    ability_badge: &str,
    detonate_badge: &str,
) {
    buf.clear();
    let mut rest = template;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("[V]") {
            buf.push_str(ability_badge);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("[H]") {
            buf.push_str(detonate_badge);
            rest = after;
        } else if let Some(ch) = rest.chars().next() {
            buf.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }
}

#[inline]
fn poll_edge(down: bool, prev: &mut bool) -> bool {
    let clicked = down && !*prev;
    *prev = down;
    clicked
}

// ---------------------------------------------------------------------------
// Pure-Rust Layout Non-Overlap, Navigation & Math Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    fn rect_inside_bounds(r: [f32; 4], w: f32, h: f32) -> bool {
        r[0] >= 0.0
            && r[1] >= 0.0
            && r[2] <= w + 0.01
            && r[3] <= h + 0.01
            && r[2] > r[0]
            && r[3] > r[1]
    }

    fn assert_pairwise_disjoint(rects: &[(&str, [f32; 4])], bounds: (f32, f32)) {
        for (i, &(name_a, a)) in rects.iter().enumerate() {
            assert!(
                rect_inside_bounds(a, bounds.0, bounds.1),
                "rect '{name_a}' {a:?} escapes bounds {bounds:?}"
            );
            for &(name_b, b) in rects.iter().skip(i + 1) {
                assert!(
                    !rects_overlap(a, b),
                    "rects '{name_a}' {a:?} and '{name_b}' {b:?} overlap"
                );
            }
        }
    }

    #[test]
    fn wardrobe_card_and_top_level_regions_do_not_overlap() {
        assert!(CARD_X_PX >= 0.0 && CARD_X_PX + CARD_W_PX <= BASE_VIEWPORT_W_PX);
        assert!(CARD_Y_PX >= 0.0 && CARD_Y_PX + CARD_H_PX <= BASE_VIEWPORT_H_PX);

        let mut regions: Vec<(&str, [f32; 4])> = vec![
            ("header_title", HEADER_TITLE_RECT_PX),
            ("header_summary", HEADER_SUMMARY_RECT_PX),
            ("header_close", HEADER_CLOSE_RECT_PX),
            ("grid_scroll", GRID_SCROLL_RECT_PX),
            ("slots_bar", SLOTS_BAR_RECT_PX),
            ("right_pane", RIGHT_PANE_RECT_PX),
            ("footer_left", FOOTER_LEFT_RECT_PX),
            ("footer_right", FOOTER_RIGHT_RECT_PX),
        ];
        for tab in WardrobeTab::ALL {
            regions.push((tab.label(), tab_rect_px(tab.index())));
        }
        assert_pairwise_disjoint(&regions, (CARD_W_PX, CARD_H_PX));
    }

    #[test]
    fn filter_tabs_span_exact_left_pane_width() {
        let first = tab_rect_px(0);
        let last = tab_rect_px(TAB_COUNT - 1);
        assert!((first[0] - LEFT_PANE_X_PX).abs() < 0.01);
        assert!((last[2] - (LEFT_PANE_X_PX + LEFT_PANE_W_PX)).abs() < 0.01);
    }

    #[test]
    fn filter_tab_labels_and_counts_match_150_item_catalog() {
        assert_eq!(GearKind::COUNT, 150);
        let expected: [(WardrobeTab, &str, usize); TAB_COUNT] = [
            (WardrobeTab::All, "ALL (150)", 150),
            (WardrobeTab::Slot(GearSlot::Head), "HEAD (30)", 30),
            (WardrobeTab::Slot(GearSlot::Face), "FACE (30)", 30),
            (WardrobeTab::Slot(GearSlot::Back), "BACK (30)", 30),
            (WardrobeTab::Slot(GearSlot::Paws), "PAWS (30)", 30),
            (WardrobeTab::Slot(GearSlot::Hand), "HAND (30)", 30),
        ];
        let mut slot_sum = 0_usize;
        let mut dynamic_label = String::with_capacity(16);
        for (tab, expected_label, expected_count) in expected {
            assert_eq!(tab.label(), expected_label);
            write_tab_label(tab, &mut dynamic_label);
            assert_eq!(dynamic_label, expected_label);
            let items = visible_items_for_tab(tab);
            assert_eq!(items.len(), expected_count, "tab {:?} count mismatch", tab);
            if matches!(tab, WardrobeTab::Slot(_)) {
                slot_sum += items.len();
            }
        }
        assert_eq!(slot_sum, GearKind::COUNT);

        for kind in GearKind::ALL {
            let spec = kind.spec();
            assert!(
                !spec.name.is_empty() && !spec.ability_name.is_empty(),
                "{kind:?} must provide non-empty name and ability_name"
            );
            assert!(
                !spec.control_hint.is_empty(),
                "{kind:?} must provide a non-empty control_hint for the inspector"
            );
            assert!(
                spec.cooldown_secs.is_finite() && spec.cooldown_secs > 0.0,
                "{kind:?} must provide a finite positive cooldown"
            );
        }
        assert_eq!(
            GearKind::SplatienBlaster.spec().control_hint,
            "[V] Shoot Sticky Splatien  •  [H] Detonate All"
        );
        assert_eq!(
            GearKind::ChronoStopwatch.spec().control_hint,
            "[V] Freeze Time  •  Press [V] Again to Release"
        );
        assert_eq!(
            GearKind::ChronoGoggles.spec().control_hint,
            "[V] Toggle Bullet Time (0.22x World)"
        );
        assert_eq!(
            GearKind::NanoNoodleHelmet.spec().control_hint,
            "[V] Shrink 0.35x Tiny w/ Full Punch"
        );
        assert_eq!(
            GearKind::ElasticNoodleRig.spec().control_hint,
            "[V] Anchor & Stretch • [V] Snap Launch"
        );
        assert_eq!(
            GearKind::PocketVoidPack.spec().control_hint,
            "[V] Inhale Clutter • [V] Supernova Belch"
        );
        assert_eq!(
            GearKind::EndlessReceipt.spec().control_hint,
            "[V] Crack 10m Sweeping Coupon Whip"
        );
        assert_eq!(
            GearKind::PinballBumperCrown.spec().control_hint,
            "[V] Drop 3 Hyper-Ricochet Bumpers"
        );
        assert_eq!(
            GearKind::ZiplineSpoolPack.spec().control_hint,
            "[V] Anchor Post A • [V] Span Post B (35m)"
        );
        assert_eq!(
            GearKind::ChaosSnowglobe.spec().control_hint,
            "[V] 13m Snowglobe Blizzard + Chime Pop"
        );
    }

    #[test]
    fn loadout_dirty_key_tracks_gear_mask_across_all_150_items() {
        let mut loadout = GearLoadout::new();
        loadout.unequip_all();
        assert_eq!(loadout.equipped_mask(), GearMask::EMPTY);
        assert!(loadout.equipped_mask().is_empty());

        // Word-0 / Word-1 / Word-2 boundary bits: 0, 63, 64, 99, 100, 127, 128, 149.
        loadout.equip(GearKind::RedSoloCup); // bit 0 (Head, word 0)
        loadout.equip(GearKind::PartyKazooMask); // bit 63 (Face, word 0 high bit)
        loadout.equip(GearKind::BouncyCastlePack); // bit 127 (Back, word 1 high bit)
        loadout.equip(GearKind::VelcroStackSocks); // bit 133 (Paws, word 2)
        loadout.equip(GearKind::ChaosSnowglobe); // bit 149 (Hand, highest catalog bit, word 2)
        let mask_a = loadout.equipped_mask();
        assert_eq!(mask_a.count_ones(), 5);
        assert!(mask_a.has_bit(0) && mask_a.contains(GearKind::RedSoloCup));
        assert!(mask_a.has_bit(63) && mask_a.contains(GearKind::PartyKazooMask));
        assert!(mask_a.has_bit(127) && mask_a.contains(GearKind::BouncyCastlePack));
        assert!(mask_a.has_bit(149) && mask_a.contains(GearKind::ChaosSnowglobe));
        assert_ne!(mask_a.lo(), 0);
        assert_ne!(mask_a.mid(), 0);
        assert_ne!(mask_a.hi(), 0);
        assert_eq!(mask_a.hi() >> (GearKind::COUNT - 128), 0);

        let key_a = LoadoutDirtyKey {
            equipped_mask: mask_a,
            active_ability: loadout.active_ability_gear(),
            selected_kind: GearKind::ChaosSnowglobe,
            active_tab: WardrobeTab::All,
            input_display_rev: 0,
        };

        // Swap across word-1/word-2 boundary: bit 127 (BouncyCastlePack) -> bit 128 (HotPotatoBombPack).
        loadout.equip(GearKind::HotPotatoBombPack); // bit 128 (Back, word 2 bit 0)
        let key_b = LoadoutDirtyKey {
            equipped_mask: loadout.equipped_mask(),
            active_ability: loadout.active_ability_gear(),
            selected_kind: GearKind::ChaosSnowglobe,
            active_tab: WardrobeTab::All,
            input_display_rev: 0,
        };
        assert_ne!(key_a, key_b);
        assert!(!key_b.equipped_mask.has_bit(127));
        assert!(key_b.equipped_mask.has_bit(128));

        // Swap across word-0/word-1 boundary: bit 63 (PartyKazooMask) -> bit 64 (FrogTongueSnout).
        loadout.equip(GearKind::FrogTongueSnout); // bit 64 (Face, word 1 bit 0)
        let mask_bit64 = loadout.equipped_mask();
        assert!(!mask_bit64.has_bit(63));
        assert!(mask_bit64.has_bit(64));

        // Swap across Pack 3 / Pack 4 boundary: bit 99 (EndlessReceipt) -> bit 100 (PinballBumperCrown).
        loadout.equip(GearKind::EndlessReceipt); // bit 99 (Hand, word 1)
        let mask_99 = loadout.equipped_mask();
        assert!(mask_99.has_bit(99));
        assert!(!mask_99.has_bit(149));
        loadout.equip(GearKind::PinballBumperCrown); // bit 100 (Head, word 1)
        let mask_100 = loadout.equipped_mask();
        assert!(!mask_100.has_bit(0));
        assert!(mask_100.has_bit(100));
        assert!(mask_100.has_bit(99));
        assert_ne!(mask_99, mask_100);
    }

    #[test]
    fn item_grid_and_card_interiors_have_zero_overlap_for_every_tab() {
        let scroll_view_h = GRID_SCROLL_RECT_PX[3] - GRID_SCROLL_RECT_PX[1];
        assert!(
            two_col_total_height_px(GearKind::COUNT) > scroll_view_h,
            "150-item ALL grid must exceed scroll viewport so all 75 rows scroll cleanly"
        );
        assert_eq!(GearKind::COUNT.div_ceil(2), 75);
        for tab in WardrobeTab::ALL {
            let items = visible_items_for_tab(tab);
            assert!(!items.is_empty(), "tab {:?} must not be empty", tab);
            let expected_rows = if matches!(tab, WardrobeTab::All) {
                75
            } else {
                15
            };
            assert_eq!(items.len().div_ceil(2), expected_rows);
            let total_h = two_col_total_height_px(items.len());
            assert!(
                total_h > scroll_view_h,
                "tab {:?} ({expected_rows} rows) must scroll cleanly inside viewport",
                tab
            );
            let rects: Vec<[f32; 4]> = (0..items.len()).map(two_col_card_rect_px).collect();
            for (i, r) in rects.iter().enumerate() {
                assert!(
                    rect_inside_bounds(*r, GRID_INNER_W_PX, total_h),
                    "tab {:?} card {i} {r:?} exceeds grid ({GRID_INNER_W_PX}, {total_h})",
                    tab
                );
                for (j, other) in rects.iter().enumerate().skip(i + 1) {
                    assert!(
                        !rects_overlap(*r, *other),
                        "tab {:?} cards {i} and {j} overlap",
                        tab
                    );
                }
            }
        }

        let card_interior = [
            ("swatch", ITEM_SWATCH_RECT_PX),
            ("name", ITEM_NAME_RECT_PX),
            ("slot_pill", ITEM_SLOT_PILL_RECT_PX),
            ("ability", ITEM_ABILITY_RECT_PX),
            ("equipped_badge", ITEM_EQUIPPED_BADGE_RECT_PX),
            ("active_badge", ITEM_ACTIVE_BADGE_RECT_PX),
            ("cooldown", ITEM_CD_RECT_PX),
        ];
        assert_pairwise_disjoint(&card_interior, (GRID_CARD_W_PX, GRID_CARD_H_PX));
    }

    #[test]
    fn slots_bar_and_right_pane_inspector_have_zero_overlap() {
        let slots_w = SLOTS_BAR_RECT_PX[2] - SLOTS_BAR_RECT_PX[0];
        let slots_h = SLOTS_BAR_RECT_PX[3] - SLOTS_BAR_RECT_PX[1];
        let mut slot_rects: Vec<(&str, [f32; 4])> = vec![
            ("slots_hdr", SLOTS_HDR_RECT_PX),
            ("starter_btn", STARTER_BTN_RECT_PX),
            ("unequip_all_btn", UNEQUIP_ALL_BTN_RECT_PX),
        ];
        for slot in GearSlot::ALL {
            slot_rects.push((slot.short_label(), slot_mini_card_rect_px(slot.index())));
        }
        assert_pairwise_disjoint(&slot_rects, (slots_w, slots_h));

        let right_w = RIGHT_PANE_RECT_PX[2] - RIGHT_PANE_RECT_PX[0];
        let right_h = RIGHT_PANE_RECT_PX[3] - RIGHT_PANE_RECT_PX[1];
        let right_rects = [
            ("preview_stage", PREVIEW_STAGE_RECT_PX),
            ("detail_title", DETAIL_TITLE_RECT_PX),
            ("detail_slot_pill", DETAIL_SLOT_PILL_RECT_PX),
            ("detail_tagline", DETAIL_TAGLINE_RECT_PX),
            ("ability_box", ABILITY_BOX_RECT_PX),
            ("passive_box", PASSIVE_BOX_RECT_PX),
            ("btn_equip", BTN_EQUIP_RECT_PX),
            ("btn_bind_v", BTN_BIND_V_RECT_PX),
            ("btn_replay", BTN_REPLAY_RECT_PX),
        ];
        assert_pairwise_disjoint(&right_rects, (right_w, right_h));

        // Preview stage chrome non-overlap inside 496x268.
        let stage_w = PREVIEW_STAGE_RECT_PX[2] - PREVIEW_STAGE_RECT_PX[0];
        let stage_h = PREVIEW_STAGE_RECT_PX[3] - PREVIEW_STAGE_RECT_PX[1];
        assert!((stage_w - 496.0).abs() < 0.01 && (stage_h - 268.0).abs() < 0.01);
        assert!(rect_inside_bounds(
            PREVIEW_TIME_OVERLAY_RECT_PX,
            stage_w,
            stage_h
        ));
        let stage_chrome = [
            ("live_badge", PREVIEW_LIVE_BADGE_RECT_PX),
            ("time_badge", PREVIEW_TIME_BADGE_RECT_PX),
            ("replay_mini", PREVIEW_REPLAY_MINI_RECT_PX),
            ("phase_strip", PREVIEW_PHASE_STRIP_RECT_PX),
        ];
        assert_pairwise_disjoint(&stage_chrome, (stage_w, stage_h));

        let strip_w = PREVIEW_PHASE_STRIP_RECT_PX[2] - PREVIEW_PHASE_STRIP_RECT_PX[0];
        let strip_h = PREVIEW_PHASE_STRIP_RECT_PX[3] - PREVIEW_PHASE_STRIP_RECT_PX[1];
        assert_pairwise_disjoint(
            &[
                ("phase_label", PREVIEW_PHASE_LABEL_RECT_PX),
                ("phase_bar", PREVIEW_BAR_TRACK_RECT_PX),
            ],
            (strip_w, strip_h),
        );

        let ab_w = ABILITY_BOX_RECT_PX[2] - ABILITY_BOX_RECT_PX[0];
        let ab_h = ABILITY_BOX_RECT_PX[3] - ABILITY_BOX_RECT_PX[1];
        assert_pairwise_disjoint(
            &[
                ("ability_title", ABILITY_TITLE_RECT_PX),
                ("ability_cd", ABILITY_CD_PILL_RECT_PX),
                ("ability_desc", ABILITY_DESC_RECT_PX),
                ("ability_ctrl_hint", ABILITY_CTRL_HINT_RECT_PX),
            ],
            (ab_w, ab_h),
        );

        let pas_w = PASSIVE_BOX_RECT_PX[2] - PASSIVE_BOX_RECT_PX[0];
        let pas_h = PASSIVE_BOX_RECT_PX[3] - PASSIVE_BOX_RECT_PX[1];
        assert_pairwise_disjoint(
            &[
                ("passive_hdr", PASSIVE_HDR_RECT_PX),
                ("passive_desc", PASSIVE_DESC_RECT_PX),
            ],
            (pas_w, pas_h),
        );
    }

    #[test]
    fn keyboard_grid_navigation_handles_even_and_odd_counts() {
        // 150-item ALL grid (75 rows x 2 cols).
        assert_eq!(step_grid_navigation(0, 150, 1, 0), 1);
        assert_eq!(step_grid_navigation(0, 150, -1, 0), 149);
        assert_eq!(step_grid_navigation(0, 150, 0, 1), 2);
        assert_eq!(step_grid_navigation(0, 150, 0, -1), 148);
        assert_eq!(step_grid_navigation(1, 150, 0, -1), 149);
        assert_eq!(step_grid_navigation(149, 150, 0, 1), 1);
        assert_eq!(step_grid_navigation(148, 150, 0, 1), 0);
        assert_eq!(step_grid_navigation(149, 150, 1, 0), 0);
        assert_eq!(step_grid_navigation(99, 150, 0, 1), 101);
        assert_eq!(step_grid_navigation(100, 150, 0, -1), 98);

        // 30-item slot grids (15 rows x 2 cols).
        assert_eq!(step_grid_navigation(0, 30, -1, 0), 29);
        assert_eq!(step_grid_navigation(0, 30, 0, -1), 28);
        assert_eq!(step_grid_navigation(1, 30, 0, -1), 29);
        assert_eq!(step_grid_navigation(28, 30, 0, 1), 0);
        assert_eq!(step_grid_navigation(29, 30, 0, 1), 1);
        assert_eq!(step_grid_navigation(29, 30, 1, 0), 0);

        // 5-item odd grid (row 0: [0, 1], row 1: [2, 3], row 2: [4]).
        assert_eq!(step_grid_navigation(3, 5, 0, 1), 4);
        assert_eq!(step_grid_navigation(4, 5, 0, 1), 0);
        assert_eq!(step_grid_navigation(0, 5, 0, -1), 4);
        assert_eq!(step_grid_navigation(4, 5, 1, 0), 0);

        // 7-item odd grid (row 0..3; last row has index 6 alone).
        assert_eq!(step_grid_navigation(5, 7, 0, 1), 6);
        assert_eq!(step_grid_navigation(6, 7, 0, 1), 0);
        assert_eq!(step_grid_navigation(1, 7, 0, -1), 6);
    }

    #[test]
    fn sticky_visual_modes_dome_modes_time_badges_and_cooldown_formatting_work() {
        use crate::player::gear::{ABILITY_NANO_NOODLE_MIN_SCALE, PREVIEW_FERRETZILLA_PEAK_SCALE};

        let expected_sticky: [(GearKind, StickyVisualMode); 28] = [
            (GearKind::SplatienBlaster, StickyVisualMode::Splatien),
            (GearKind::ChronoStopwatch, StickyVisualMode::ChargeOrb),
            (GearKind::BananaPeelBelt, StickyVisualMode::BananaPeel),
            (GearKind::FireworksPack, StickyVisualMode::FireworkRocket),
            (GearKind::MimeBeret, StickyVisualMode::MimeWall),
            (GearKind::CryoBreathMask, StickyVisualMode::CryoIceCube),
            (GearKind::BubbleWandRing, StickyVisualMode::SoapBubble),
            (GearKind::RedDotSpecs, StickyVisualMode::RedLaserDot),
            (
                GearKind::VendingMachinePack,
                StickyVisualMode::VendingMachine,
            ),
            (GearKind::TectonicGreaves, StickyVisualMode::TectonicPillar),
            (GearKind::SnapBrickSlippers, StickyVisualMode::SnapBrick),
            (GearKind::WormholeWand, StickyVisualMode::PortalHoop),
            (GearKind::MjolnirHammer, StickyVisualMode::MjolnirHammer),
            (GearKind::TinfoilHat, StickyVisualMode::UfoSaucer),
            (GearKind::JumpPadDispenser, StickyVisualMode::JumpPad),
            (
                GearKind::HeliumBalloonBunch,
                StickyVisualMode::HeliumBalloon,
            ),
            (GearKind::SpaghettiMustache, StickyVisualMode::Meatball),
            (GearKind::BoomerangDisc, StickyVisualMode::BoomerangDisc),
            (GearKind::TubeManPack, StickyVisualMode::TubeMan),
            (GearKind::VelvetRopeBelt, StickyVisualMode::StanchionPost),
            (GearKind::CustardPiePlatter, StickyVisualMode::CustardPie),
            (GearKind::WetCementBoots, StickyVisualMode::CementPuddle),
            (GearKind::HardLightPaws, StickyVisualMode::LightWall),
            (GearKind::RoosterCrown, StickyVisualMode::Chicken),
            (GearKind::PinataSombrero, StickyVisualMode::RainbowCandy),
            (GearKind::PopcornKettlePack, StickyVisualMode::PopcornBurst),
            (GearKind::DiggingPaws, StickyVisualMode::DirtClod),
            (
                GearKind::BedsheetGhostMask,
                StickyVisualMode::HauntedGhostProp,
            ),
        ];
        for (kind, expected) in expected_sticky {
            assert_eq!(
                StickyVisualMode::for_wearable(kind),
                expected,
                "unexpected StickyVisualMode for {kind:?}"
            );
        }

        assert_eq!(
            DomeVisualMode::for_wearable(GearKind::HoloHamsterPack),
            DomeVisualMode::HamsterBall
        );
        assert_eq!(
            DomeVisualMode::for_wearable(GearKind::KatamariCone),
            DomeVisualMode::Katamari
        );
        assert_eq!(
            DomeVisualMode::for_wearable(GearKind::SpaceHelmet),
            DomeVisualMode::DefaultVfx
        );

        assert!((clamp_preview_ferret_scale(1.0) - 1.0).abs() < 1e-6);
        assert!(
            (clamp_preview_ferret_scale(ABILITY_NANO_NOODLE_MIN_SCALE)
                - ABILITY_NANO_NOODLE_MIN_SCALE)
                .abs()
                < 1e-6,
            "NanoNoodleHelmet 0.35x scale must pass through unclamped"
        );
        assert!(
            (clamp_preview_ferret_scale(PREVIEW_FERRETZILLA_PEAK_SCALE)
                - PREVIEW_FERRETZILLA_PEAK_SCALE)
                .abs()
                < 1e-6
        );
        assert!((clamp_preview_ferret_scale(0.1) - PREVIEW_FERRET_SCALE_MIN).abs() < 1e-6);
        assert!((clamp_preview_ferret_scale(9.0) - PREVIEW_FERRET_SCALE_MAX).abs() < 1e-6);
        assert!((clamp_preview_ferret_scale(f32::NAN) - 1.0).abs() < 1e-6);

        assert_eq!(time_tint_badge_text(PreviewTimeTint::None), None);
        assert_eq!(
            time_tint_badge_text(PreviewTimeTint::SlowMo),
            Some("0.22× BULLET TIME")
        );
        assert_eq!(
            time_tint_badge_text(PreviewTimeTint::Frozen),
            Some("TIME FROZEN • IMPACTS QUEUED")
        );

        let mut buf = String::new();
        write_cooldown_secs(&mut buf, 0.35);
        assert_eq!(buf, "0.35s");
        buf.clear();
        write_cooldown_secs(&mut buf, 6.5);
        assert_eq!(buf, "6.5s");
    }

    #[test]
    fn orthonormal_basis_from_y_is_unit_and_right_handed() {
        for dir in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.4, 0.7, -0.5],
            [-2.5, 0.1, 1.2],
        ] {
            let [x, y, z] = orthonormal_basis_from_y(dir);
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            assert!((dot(x, x) - 1.0).abs() < 1.0e-5);
            assert!((dot(y, y) - 1.0).abs() < 1.0e-5);
            assert!((dot(z, z) - 1.0).abs() < 1.0e-5);
            assert!(dot(x, y).abs() < 1.0e-5);
            assert!(dot(y, z).abs() < 1.0e-5);
            assert!(dot(x, z).abs() < 1.0e-5);
            // Right-handed check: (x × y) · z ≈ +1.
            let det = dot(cross3(x, y), z);
            assert!((det - 1.0).abs() < 1.0e-4, "expected det=+1, got {det}");
        }
    }

    #[test]
    fn camera_look_axes_points_negative_z_at_target_and_is_right_handed() {
        let pos = PREVIEW_CAM_POS_M;
        let target = PREVIEW_CAM_LOOK_AT_M;
        let [x, y, z] = camera_look_axes(pos, target);
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        assert!((dot(x, x) - 1.0).abs() < 1.0e-5);
        assert!((dot(y, y) - 1.0).abs() < 1.0e-5);
        assert!((dot(z, z) - 1.0).abs() < 1.0e-5);
        assert!(dot(x, y).abs() < 1.0e-5);
        assert!(dot(y, z).abs() < 1.0e-5);
        assert!(dot(x, z).abs() < 1.0e-5);
        assert!((dot(cross3(x, y), z) - 1.0).abs() < 1.0e-4);

        let to_target = normalize3_or(
            [target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]],
            [0.0, 0.0, -1.0],
        );
        let forward = [-z[0], -z[1], -z[2]];
        assert!(dot(forward, to_target) > 0.9999);
        assert!(y[1] > 0.0, "camera up vector must remain upright");
    }

    #[test]
    fn preview_camera_framing_preserves_baseline_and_gives_ferretzilla_headroom() {
        use crate::player::gear::{ABILITY_NANO_NOODLE_MIN_SCALE, PREVIEW_FERRETZILLA_PEAK_SCALE};

        // Baseline (scale <= 1.0, including tiny 0.35x NanoNoodleHelmet) leaves camera pos & look-at untouched.
        for s in [ABILITY_NANO_NOODLE_MIN_SCALE, 0.5_f32, 1.0_f32] {
            let (pos, target) = preview_camera_framing(s, [0.0; 3]);
            assert_eq!(pos, PREVIEW_CAM_POS_M);
            assert_eq!(target, PREVIEW_CAM_LOOK_AT_M);
        }

        // Giant 2.15x Ferretzilla pulls camera back/up so top frustum ray at z = 0 clears >= 2.95 m
        // (generous headroom above ~2.35 m hood & tail tip, even below top floating badge).
        let (pos, target) = preview_camera_framing(PREVIEW_FERRETZILLA_PEAK_SCALE, [0.0; 3]);
        assert!(pos[1] > PREVIEW_CAM_POS_M[1] && pos[2] > PREVIEW_CAM_POS_M[2]);
        assert!(target[1] > PREVIEW_CAM_LOOK_AT_M[1]);

        let dz = pos[2] - target[2];
        let pitch_down_rad = (pos[1] - target[1]).atan2(dz);
        let half_vfov_rad = (PREVIEW_CAM_FOV_DEG * 0.5).to_radians();
        let top_ray_rad = half_vfov_rad - pitch_down_rad;
        let frustum_top_y_at_origin = pos[1] + dz * top_ray_rad.tan();
        assert!(
            frustum_top_y_at_origin >= 2.95,
            "2.15x Ferretzilla frustum top {frustum_top_y_at_origin:.2} m must clear >= 2.95 m"
        );
        // Backdrop at z = -3.8 spans x in [-7, 7], y in [-0.6, 7.4]; pulled-back frustum stays inside.
        let dz_backdrop = pos[2] + 3.8;
        let aspect = PREVIEW_VP_W_PX as f32 / PREVIEW_VP_H_PX as f32;
        let backdrop_half_w = dz_backdrop * half_vfov_rad.tan() * aspect;
        let backdrop_top_y = pos[1] + dz_backdrop * top_ray_rad.tan();
        assert!(
            backdrop_half_w < 7.0,
            "backdrop half-width {backdrop_half_w:.2} m exceeds 7.0 m"
        );
        assert!(
            backdrop_top_y < 7.4,
            "backdrop top {backdrop_top_y:.2} m exceeds 7.4 m"
        );
    }

    #[test]
    fn write_remapped_hint_replaces_ability_and_detonate_tokens() {
        let mut buf = String::with_capacity(96);
        write_remapped_hint(
            &mut buf,
            "[V] Shoot Sticky Splatien  •  [H] Detonate All",
            "[LT]",
            "[D-Left]",
        );
        assert_eq!(buf, "[LT] Shoot Sticky Splatien  •  [D-Left] Detonate All");

        write_remapped_hint(
            &mut buf,
            "[V] Freeze Time  •  Press [V] Again to Release",
            "[L2]",
            "[D-Left]",
        );
        assert_eq!(buf, "[L2] Freeze Time  •  Press [L2] Again to Release");
    }

    #[test]
    fn all_150_preview_wearables_map_sticky_modes_scales_and_camera_framing_cleanly() {
        use crate::player::gear::{ABILITY_NANO_NOODLE_MIN_SCALE, PREVIEW_CYCLE_DURATION_SECS};

        let mut saw_nano_shrink = false;
        for kind in GearKind::ALL {
            let mode = StickyVisualMode::for_wearable(kind);
            let mut saw_sticky = false;
            for step in 0..=18 {
                let t = (step as f32 / 18.0) * (PREVIEW_CYCLE_DURATION_SECS - 0.01);
                let frame = AbilityPreviewSim::sample_at(kind, t, step == 0);
                assert_eq!(frame.kind, kind);
                let clamped = clamp_preview_ferret_scale(frame.ferret_scale);
                assert!(
                    (clamped - frame.ferret_scale).abs() < 1e-4,
                    "{kind:?} ferret_scale {} clipped outside [{PREVIEW_FERRET_SCALE_MIN}, {PREVIEW_FERRET_SCALE_MAX}]",
                    frame.ferret_scale
                );
                if kind == GearKind::NanoNoodleHelmet
                    && (frame.ferret_scale - ABILITY_NANO_NOODLE_MIN_SCALE).abs() < 0.03
                {
                    saw_nano_shrink = true;
                }
                let (cam_pos, look_at) = preview_camera_framing(clamped, frame.camera_shake_m);
                assert!(cam_pos.iter().all(|v| v.is_finite()));
                assert!(look_at.iter().all(|v| v.is_finite()));
                if frame.vfx.sticky_nodes.iter().any(|s| s.visible) {
                    saw_sticky = true;
                }
            }
            if saw_sticky && kind != GearKind::ChronoStopwatch {
                assert_ne!(
                    mode,
                    StickyVisualMode::ChargeOrb,
                    "{kind:?} displays sticky_nodes in preview but fell back to ChargeOrb"
                );
            }
        }
        assert!(
            saw_nano_shrink,
            "NanoNoodleHelmet preview must reach 0.35x tiny scale inside PreviewStage3D bounds"
        );
    }

    #[test]
    fn preview_vfx_shader_presets_and_particle_streaks_cover_key_wearables() {
        assert_eq!(
            select_dome_preset(GearKind::SpaceHelmet, [0.2, 0.85, 1.0]),
            PreviewDomePreset::ZeroGCyan
        );
        assert_eq!(
            select_dome_preset(GearKind::ChronoStopwatch, [0.5, 0.2, 0.9]),
            PreviewDomePreset::TimeFreezeViolet
        );
        assert_eq!(
            select_dome_preset(GearKind::HoloHamsterPack, [0.3, 0.9, 1.0]),
            PreviewDomePreset::HamsterEnergy
        );
        assert_eq!(
            select_dome_preset(GearKind::KatamariCone, [1.0, 0.3, 0.7]),
            PreviewDomePreset::KatamariPink
        );
        assert_eq!(
            select_dome_preset(GearKind::PocketVoidPack, [0.1, 0.05, 0.2]),
            PreviewDomePreset::VoidDark
        );
        assert_eq!(
            select_dome_preset(GearKind::BubbleWandRing, [0.7, 0.9, 1.0]),
            PreviewDomePreset::SoapIridescent
        );
        assert_eq!(
            select_dome_preset(GearKind::WhoopeeCushionPack, [0.5, 0.9, 0.2]),
            PreviewDomePreset::StinkLime
        );
        assert_eq!(
            select_dome_preset(GearKind::HorizonFlipperPaws, [0.6, 0.2, 0.9]),
            PreviewDomePreset::HorizonViolet
        );
        assert_eq!(
            select_dome_preset(GearKind::BubbleWrapCape, [0.6, 0.9, 1.0]),
            PreviewDomePreset::BubbleWrap
        );

        assert_eq!(
            select_beam_preset(GearKind::LaserVisor, [1.0, 0.1, 0.2]),
            PreviewBeamPreset::LaserRuby
        );
        assert_eq!(
            select_beam_preset(GearKind::ShrinkRayGoggles, [0.1, 0.95, 0.4]),
            PreviewBeamPreset::ShrinkEmerald
        );
        assert_eq!(
            select_beam_preset(GearKind::PsiCraneVisor, [0.9, 0.2, 0.9]),
            PreviewBeamPreset::PsiMagenta
        );
        assert_eq!(
            select_beam_preset(GearKind::CheckoutScanner, [1.0, 0.1, 0.1]),
            PreviewBeamPreset::ScannerCrimson
        );
        assert_eq!(
            select_beam_preset(GearKind::TeslaStaticHelmet, [0.2, 0.85, 1.0]),
            PreviewBeamPreset::LightningCyan
        );

        assert_eq!(
            select_cone_preset(GearKind::LeafBlower, [0.85, 0.95, 1.0]),
            PreviewConePreset::WindWhite
        );
        assert_eq!(
            select_cone_preset(GearKind::CryoBreathMask, [0.4, 0.85, 1.0]),
            PreviewConePreset::CryoFrost
        );
        assert_eq!(
            select_cone_preset(GearKind::TinfoilHat, [0.2, 1.0, 0.35]),
            PreviewConePreset::UfoGreen
        );
        assert_eq!(
            select_cone_preset(GearKind::TornadoTail, [0.6, 0.85, 0.95]),
            PreviewConePreset::TornadoSwirl
        );
        assert_eq!(
            select_cone_preset(GearKind::TubaHorn, [1.0, 0.75, 0.2]),
            PreviewConePreset::TubaGold
        );

        assert_eq!(
            select_ring_preset(GearKind::DiscoAfro, [1.0, 0.2, 0.8]),
            PreviewRingPreset::DiscoRainbow
        );
        assert_eq!(
            select_ring_preset(GearKind::SpringBoots, [1.0, 0.8, 0.2]),
            PreviewRingPreset::Gold
        );

        // Pack 4 (`100..150`) explicit shader preset coverage.
        assert_eq!(
            select_dome_preset(GearKind::ChaosSnowglobe, [0.72, 0.94, 1.0]),
            PreviewDomePreset::SoapIridescent
        );
        assert_eq!(
            select_dome_preset(GearKind::SudsFoamBeard, [0.86, 0.96, 1.0]),
            PreviewDomePreset::SoapIridescent
        );
        assert_eq!(
            select_dome_preset(GearKind::BubbleElevatorBoots, [0.24, 0.92, 0.96]),
            PreviewDomePreset::SoapIridescent
        );
        assert_eq!(
            select_beam_preset(GearKind::OrbitalDishBeanie, [0.18, 0.88, 1.0]),
            PreviewBeamPreset::LightningCyan
        );
        assert_eq!(
            select_beam_preset(GearKind::RailCannonPack, [0.22, 0.92, 1.0]),
            PreviewBeamPreset::LightningCyan
        );
        assert_eq!(
            select_beam_preset(GearKind::ArcWelderMask, [0.32, 0.84, 1.0]),
            PreviewBeamPreset::LightningCyan
        );
        assert_eq!(
            select_cone_preset(GearKind::XRayBlueprintSpecs, [0.14, 0.96, 0.72]),
            PreviewConePreset::UfoGreen
        );
        assert_eq!(
            select_ring_preset(GearKind::PinballBumperCrown, [0.98, 0.24, 0.62]),
            PreviewRingPreset::DiscoRainbow
        );
        assert_eq!(
            select_ring_preset(GearKind::CoasterLoopSkates, [0.98, 0.18, 0.72]),
            PreviewRingPreset::Purple
        );
        assert_eq!(
            select_ring_preset(GearKind::BouncyCastlePack, [0.24, 0.62, 0.98]),
            PreviewRingPreset::DiscoRainbow
        );
        assert_eq!(
            select_ring_preset(GearKind::QuicksandSandals, [0.92, 0.74, 0.34]),
            PreviewRingPreset::Gold
        );
        assert_eq!(
            select_ring_preset(GearKind::VolcanoTikiCrown, [1.0, 0.34, 0.08]),
            PreviewRingPreset::Red
        );
        for &kind in &GearKind::ALL[100..] {
            assert_ne!(
                StickyVisualMode::for_wearable(kind),
                StickyVisualMode::ChargeOrb,
                "Pack 4 wearable {kind:?} must map to a dedicated StickyVisualMode"
            );
        }

        let low_glow = compute_preview_particle_glow([0.4, 0.4, 0.4]);
        let high_glow = compute_preview_particle_glow([1.0, 0.1, 0.2]);
        assert!((PREVIEW_PARTICLE_MIN_GLOW..=PREVIEW_PARTICLE_MAX_GLOW).contains(&low_glow));
        assert!((PREVIEW_PARTICLE_MIN_GLOW..=PREVIEW_PARTICLE_MAX_GLOW).contains(&high_glow));
        assert!(high_glow > low_glow);

        let slow_basis = compute_preview_particle_basis(Vector3::new(0.2, 0.1, 0.0), 0.2);
        let fast_basis = compute_preview_particle_basis(Vector3::new(6.0, 2.0, 0.0), 0.2);
        assert!((slow_basis.col_b().length() - 0.2).abs() < 1e-4);
        assert!(
            fast_basis.col_b().length() > slow_basis.col_b().length() * 1.8,
            "fast preview particles must stretch along velocity"
        );
        assert!(
            fast_basis.determinant() > 0.0,
            "velocity-stretched particle basis must remain right-handed"
        );
    }

    #[test]
    fn sanitize_preview_dt_guards_nan_inf_and_bounds() {
        assert_eq!(sanitize_preview_dt(f32::NAN), 0.0);
        assert_eq!(sanitize_preview_dt(f32::INFINITY), 0.0);
        assert_eq!(sanitize_preview_dt(f32::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_preview_dt(-0.5), 0.0);
        assert_eq!(sanitize_preview_dt(0.016), 0.016);
        assert_eq!(sanitize_preview_dt(1.0), 0.05);
    }
}
