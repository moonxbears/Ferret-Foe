//! Pure-Rust mobile touch controls layout, safe-area inset mapping, virtual thumbstick
//! kinematics, multi-touch pointer routing, and ergonomic hit-testing (Godot-free).
//!
//! Designed for Frizzy Foe's `1280×720` (`canvas_items` / `expand`) base viewport while adapting
//! cleanly to 16:10, 19.5:9, 20:9, 21:9, and notched/pill safe-area insets. Zero heap allocations
//! occur during steady-state touch processing, layout recomputation, or frame output polling.

use crate::game::input::GameAction;
use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};

/// Maximum simultaneous multi-touch pointers tracked without heap allocation.
pub const MAX_TOUCH_POINTERS: usize = 10;

/// Outer visual radius of the virtual left thumbstick ring in logical UI pixels.
pub const STICK_BASE_RADIUS_PX: f32 = 76.0;
/// Visual radius of the virtual thumbstick inner vinyl knob in logical UI pixels.
pub const STICK_KNOB_RADIUS_PX: f32 = 34.0;
/// Maximum thumb knob travel distance from the active stick origin in logical UI pixels.
pub const STICK_MAX_TRAVEL_PX: f32 = 64.0;
/// Normalized radial deadzone below which virtual stick movement outputs zero.
pub const STICK_DEADZONE_RATIO: f32 = 0.14;
/// Normalized radial deflection above which outer-ring sprint assist activates.
pub const STICK_SPRINT_ASSIST_RATIO: f32 = 0.90;
/// Maximum press duration (seconds) for a Sprint button tap to toggle sprint lock.
pub const SPRINT_TAP_MAX_SECS: f32 = 0.25;

/// Horizontal split ratio separating the left virtual thumbstick zone from the right look zone.
pub const LEFT_ZONE_SPLIT_RATIO: f32 = 0.44;
/// Extra ergonomic touch-target slop radius/margin around on-screen buttons in logical pixels.
pub const BUTTON_HIT_SLOP_PX: f32 = 6.0;
/// Maximum safe-area inset ratio allowed on any single screen edge (guards malformed OS rects).
pub const MAX_SAFE_INSET_RATIO: f32 = 0.18;
/// Per-event pixel clamp on touch camera drag deltas to prevent touch teleport spikes.
pub const MAX_TOUCH_LOOK_EVENT_DELTA_PX: f32 = 160.0;
/// Base multiplier translating logical touch drag pixels into camera orbit look pixels.
pub const TOUCH_LOOK_SENSITIVITY_SCALE: f32 = 1.35;

/// Visual shape of an on-screen touch button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchButtonShape {
    /// Plump circular vinyl dome (primary thumb cluster & Sprint).
    Circle,
    /// Compact rounded candy pill (utility strip & contextual triggers).
    Pill,
}

/// Visual color theme category for an on-screen touch button (mapped to `PuffyPalette` in `overlay.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchButtonPalette {
    Lime,
    Orange,
    Berry,
    Gold,
    Teal,
    Purple,
    Combo,
    Cream,
}

/// Canonical fixed inventory of on-screen touch buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TouchButtonId {
    Jump = 0,
    Interact = 1,
    Attack = 2,
    Ability = 3,
    Crouch = 4,
    Ragdoll = 5,
    Dook = 6,
    Sprint = 7,
    CycleAbility = 8,
    DetonateSplatiens = 9,
    CancelEvent = 10,
    Pause = 11,
    CameraZoom = 12,
    Respawn = 13,
    Map = 14,
    Wardrobe = 15,
    Journal = 16,
}

impl TouchButtonId {
    /// Total number of fixed on-screen touch button slots.
    pub const COUNT: usize = 17;

    /// Complete ordered list of every on-screen touch button slot.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Jump,
        Self::Interact,
        Self::Attack,
        Self::Ability,
        Self::Crouch,
        Self::Ragdoll,
        Self::Dook,
        Self::Sprint,
        Self::CycleAbility,
        Self::DetonateSplatiens,
        Self::CancelEvent,
        Self::Pause,
        Self::CameraZoom,
        Self::Respawn,
        Self::Map,
        Self::Wardrobe,
        Self::Journal,
    ];

    /// Dense array index (`0..Self::COUNT`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Canonical [`GameAction`] driven by this button.
    #[inline]
    pub const fn action(self) -> GameAction {
        match self {
            Self::Jump => GameAction::Jump,
            Self::Interact => GameAction::Interact,
            Self::Attack => GameAction::Attack,
            Self::Ability => GameAction::WearableAbility,
            Self::Crouch => GameAction::Crouch,
            Self::Ragdoll => GameAction::Ragdoll,
            Self::Dook => GameAction::Dook,
            Self::Sprint => GameAction::Sprint,
            Self::CycleAbility => GameAction::CycleAbility,
            Self::DetonateSplatiens => GameAction::DetonateSplatiens,
            Self::CancelEvent => GameAction::CancelEvent,
            Self::Pause => GameAction::PauseMenu,
            Self::CameraZoom => GameAction::CameraZoomCycle,
            Self::Respawn => GameAction::Respawn,
            Self::Map => GameAction::ToggleMap,
            Self::Wardrobe => GameAction::ToggleWardrobe,
            Self::Journal => GameAction::ToggleJournal,
        }
    }

    /// Finds the touch button slot driving `action`, if one exists.
    pub fn from_action(action: GameAction) -> Option<Self> {
        Self::ALL.into_iter().find(|btn| btn.action() == action)
    }

    /// Short toybox label rendered on the touch control.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Jump => "JUMP",
            Self::Interact => "BITE",
            Self::Attack => "HIT",
            Self::Ability => "POWER",
            Self::Crouch => "SLAM",
            Self::Ragdoll => "FLOP",
            Self::Dook => "DOOK",
            Self::Sprint => "RUN",
            Self::CycleAbility => "NEXT",
            Self::DetonateSplatiens => "BOOM",
            Self::CancelEvent => "CANCEL",
            Self::Pause => "MENU",
            Self::CameraZoom => "CAM",
            Self::Respawn => "RESET",
            Self::Map => "MAP",
            Self::Wardrobe => "STYLE",
            Self::Journal => "LOG",
        }
    }

    /// Visual geometry shape for rendering and hit-testing.
    #[inline]
    pub const fn shape(self) -> TouchButtonShape {
        match self {
            Self::Jump
            | Self::Interact
            | Self::Attack
            | Self::Ability
            | Self::Crouch
            | Self::Ragdoll
            | Self::Dook
            | Self::Sprint => TouchButtonShape::Circle,
            Self::CycleAbility
            | Self::DetonateSplatiens
            | Self::CancelEvent
            | Self::Pause
            | Self::CameraZoom
            | Self::Respawn
            | Self::Map
            | Self::Wardrobe
            | Self::Journal => TouchButtonShape::Pill,
        }
    }

    /// Default resting candy palette for this button.
    #[inline]
    pub const fn palette(self) -> TouchButtonPalette {
        match self {
            Self::Jump => TouchButtonPalette::Lime,
            Self::Interact => TouchButtonPalette::Orange,
            Self::Attack | Self::DetonateSplatiens | Self::CancelEvent => {
                TouchButtonPalette::Berry
            }
            Self::Ability => TouchButtonPalette::Gold,
            Self::Crouch => TouchButtonPalette::Teal,
            Self::Ragdoll => TouchButtonPalette::Purple,
            Self::Dook => TouchButtonPalette::Combo,
            Self::Sprint
            | Self::CycleAbility
            | Self::Pause
            | Self::CameraZoom
            | Self::Respawn
            | Self::Map
            | Self::Wardrobe
            | Self::Journal => TouchButtonPalette::Cream,
        }
    }

    /// True if this button uses crisp white outlined display text rather than espresso ink.
    #[inline]
    pub const fn uses_bright_text(self) -> bool {
        !matches!(self.palette(), TouchButtonPalette::Cream)
    }

    /// Returns whether this button should be visible and tappable under `ctx`.
    #[inline]
    pub const fn is_visible_for_context(self, ctx: TouchControlsContext) -> bool {
        match self {
            Self::CycleAbility => ctx.has_equipped_gear,
            Self::DetonateSplatiens => ctx.can_detonate_splatiens,
            Self::CancelEvent => ctx.event_active,
            _ => true,
        }
    }
}

/// Gameplay context flags controlling conditional touch buttons and overlay suppression.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TouchControlsContext {
    /// True when the ferret has at least one wearable gear piece equipped.
    pub has_equipped_gear: bool,
    /// True when planted Splatien charges or remote detonation are currently available.
    pub can_detonate_splatiens: bool,
    /// True when a timed race or challenge event is currently active.
    pub event_active: bool,
    /// True while the ferret is currently flopping in ragdoll mode.
    pub is_ragdoll: bool,
    /// True when any full-screen or interactive modal menu is open (hides touch overlay).
    pub any_modal_open: bool,
}

/// Safe-area insets in logical UI viewport pixels (`canvas_items` / `expand` space).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SafeAreaInsets {
    pub left_px: f32,
    pub top_px: f32,
    pub right_px: f32,
    pub bottom_px: f32,
}

impl SafeAreaInsets {
    /// Zero insets (standard desktop or unnotched display).
    pub const ZERO: Self = Self {
        left_px: 0.0,
        top_px: 0.0,
        right_px: 0.0,
        bottom_px: 0.0,
    };

    /// Translates `DisplayServer::get_display_safe_area()` (`[x, y, w, h]` in physical pixels)
    /// and window size (`[win_w, win_h]`) into logical viewport safe-area insets.
    ///
    /// Invalid, zero-sized, or headless rects cleanly yield [`SafeAreaInsets::ZERO`].
    pub fn from_display_rects(
        safe_rect_xywh: [f32; 4],
        window_size_px: [f32; 2],
        viewport_size_px: [f32; 2],
    ) -> Self {
        let [sx, sy, sw, sh] = safe_rect_xywh;
        let [win_w, win_h] = window_size_px;
        let [vp_w, vp_h] = viewport_size_px;
        if !sx.is_finite()
            || !sy.is_finite()
            || !sw.is_finite()
            || !sh.is_finite()
            || !win_w.is_finite()
            || !win_h.is_finite()
            || !vp_w.is_finite()
            || !vp_h.is_finite()
            || win_w <= 1.0
            || win_h <= 1.0
            || vp_w <= 1.0
            || vp_h <= 1.0
            || sw <= 1.0
            || sh <= 1.0
        {
            return Self::ZERO;
        }

        let scale_x = vp_w / win_w;
        let scale_y = vp_h / win_h;
        let raw_left = sx.max(0.0) * scale_x;
        let raw_top = sy.max(0.0) * scale_y;
        let raw_right = (win_w - (sx + sw)).max(0.0) * scale_x;
        let raw_bottom = (win_h - (sy + sh)).max(0.0) * scale_y;

        let max_x = vp_w * MAX_SAFE_INSET_RATIO;
        let max_y = vp_h * MAX_SAFE_INSET_RATIO;
        Self {
            left_px: raw_left.clamp(0.0, max_x),
            top_px: raw_top.clamp(0.0, max_y),
            right_px: raw_right.clamp(0.0, max_x),
            bottom_px: raw_bottom.clamp(0.0, max_y),
        }
    }
}

/// Resolved axis-aligned logical pixel rectangle `[x0, y0, x1, y1]`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TouchRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl TouchRect {
    #[inline]
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    #[inline]
    pub const fn from_center_size(cx: f32, cy: f32, w: f32, h: f32) -> Self {
        let hw = w * 0.5;
        let hh = h * 0.5;
        Self {
            x0: cx - hw,
            y0: cy - hh,
            x1: cx + hw,
            y1: cy + hh,
        }
    }

    #[inline]
    pub const fn width(self) -> f32 {
        self.x1 - self.x0
    }

    #[inline]
    pub const fn height(self) -> f32 {
        self.y1 - self.y0
    }

    #[inline]
    pub const fn center(self) -> [f32; 2] {
        [(self.x0 + self.x1) * 0.5, (self.y0 + self.y1) * 0.5]
    }

    #[inline]
    pub const fn as_array(self) -> [f32; 4] {
        [self.x0, self.y0, self.x1, self.y1]
    }

    #[inline]
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }

    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        self.x0 < other.x1 && self.x1 > other.x0 && self.y0 < other.y1 && self.y1 > other.y0
    }
}

/// Resolved geometry for one on-screen touch button in logical viewport coordinates.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TouchButtonLayout {
    pub rect: TouchRect,
    pub shape: Option<TouchButtonShape>,
}

impl TouchButtonLayout {
    #[inline]
    pub const fn circle(cx: f32, cy: f32, diameter_px: f32) -> Self {
        Self {
            rect: TouchRect::from_center_size(cx, cy, diameter_px, diameter_px),
            shape: Some(TouchButtonShape::Circle),
        }
    }

    #[inline]
    pub const fn pill(x0: f32, y0: f32, w: f32, h: f32) -> Self {
        Self {
            rect: TouchRect::new(x0, y0, x0 + w, y0 + h),
            shape: Some(TouchButtonShape::Pill),
        }
    }

    /// Hit-tests `(x, y)` against this button with ergonomic thumb slop.
    #[inline]
    pub fn hit_test(self, x: f32, y: f32, slop_px: f32) -> bool {
        match self.shape.unwrap_or(TouchButtonShape::Pill) {
            TouchButtonShape::Circle => {
                let [cx, cy] = self.rect.center();
                let r = self.rect.width() * 0.5 + slop_px;
                let dx = x - cx;
                let dy = y - cy;
                dx * dx + dy * dy <= r * r
            }
            TouchButtonShape::Pill => {
                x >= self.rect.x0 - slop_px
                    && x <= self.rect.x1 + slop_px
                    && y >= self.rect.y0 - slop_px
                    && y <= self.rect.y1 + slop_px
            }
        }
    }
}

/// Complete resolved layout of all on-screen touch zones and buttons for one viewport + safe area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchControlsLayout {
    pub viewport_w_px: f32,
    pub viewport_h_px: f32,
    pub insets: SafeAreaInsets,
    pub stick_rest_center: [f32; 2],
    pub stick_origin_bounds: TouchRect,
    pub left_stick_zone: TouchRect,
    pub right_look_zone: TouchRect,
    pub buttons: [TouchButtonLayout; TouchButtonId::COUNT],
}

impl TouchControlsLayout {
    /// Computes the responsive, safe-area-aware touch layout for `(viewport_w_px, viewport_h_px)`.
    pub fn compute(viewport_w_px: f32, viewport_h_px: f32, insets: SafeAreaInsets) -> Self {
        let vp_w = if viewport_w_px.is_finite() && viewport_w_px >= 640.0 {
            viewport_w_px
        } else {
            BASE_VIEWPORT_W_PX
        };
        let vp_h = if viewport_h_px.is_finite() && viewport_h_px >= 360.0 {
            viewport_h_px
        } else {
            BASE_VIEWPORT_H_PX
        };

        let left = insets.left_px.max(0.0);
        let top = insets.top_px.max(0.0);
        let right = insets.right_px.max(0.0);
        let bottom = insets.bottom_px.max(0.0);

        let right_anchor = vp_w - right;
        let bottom_anchor = vp_h - bottom;
        let top_y = (12.0 + top).min(vp_h * 0.25);

        // Left virtual thumbstick resting center & floating-origin bounds.
        let stick_cx = left + 144.0;
        let stick_cy = bottom_anchor - 156.0;
        let split_x = (vp_w * LEFT_ZONE_SPLIT_RATIO).max(stick_cx + STICK_BASE_RADIUS_PX + 24.0);
        let left_stick_zone = TouchRect::new(
            left,
            (top + 104.0).min(bottom_anchor - STICK_BASE_RADIUS_PX * 2.0),
            split_x,
            bottom_anchor,
        );
        let pad = STICK_BASE_RADIUS_PX + 10.0;
        let stick_origin_bounds = TouchRect::new(
            (left + pad).min(stick_cx),
            (left_stick_zone.y0 + pad).min(stick_cy),
            (split_x - pad).max(stick_cx),
            (bottom_anchor - pad).max(stick_cy),
        );

        let right_look_zone = TouchRect::new(split_x, top, right_anchor, bottom_anchor);

        // Compact top utility strip placed cleanly between Chaos/Combo (<=260), Event Banner (center ±210), and Minimap (W-204..W-12).
        let center_banner_left = vp_w * 0.5 - 210.0;
        let center_banner_right = vp_w * 0.5 + 210.0;

        let left_strip_total_w = 46.0 + 6.0 + 46.0 + 6.0 + 48.0;
        let left_strip_x0 = (left + 272.0).min((center_banner_left - left_strip_total_w - 6.0).max(left + 12.0));
        let pause_rect = TouchButtonLayout::pill(left_strip_x0, top_y, 46.0, 34.0);
        let cam_rect = TouchButtonLayout::pill(left_strip_x0 + 52.0, top_y, 46.0, 34.0);
        let respawn_rect = TouchButtonLayout::pill(left_strip_x0 + 104.0, top_y, 48.0, 34.0);

        let right_strip_total_w = 62.0 + 6.0 + 66.0 + 6.0 + 62.0;
        let right_strip_x0 = (right_anchor - 418.0)
            .max(center_banner_right + 12.0)
            .min((right_anchor - right_strip_total_w - 12.0).max(center_banner_right + 4.0));
        let map_rect = TouchButtonLayout::pill(right_strip_x0, top_y, 62.0, 34.0);
        let wardrobe_rect = TouchButtonLayout::pill(right_strip_x0 + 68.0, top_y, 66.0, 34.0);
        let journal_rect = TouchButtonLayout::pill(right_strip_x0 + 140.0, top_y, 62.0, 34.0);

        // Contextual Cancel Event pill cleanly below top-right Collectibles row (y1 = 158).
        let cancel_event_rect =
            TouchButtonLayout::pill(right_anchor - 104.0, (170.0 + top).min(vp_h * 0.40), 88.0, 34.0);

        // Left-side Sprint toggle/hold button above-right of virtual thumbstick.
        let sprint_btn = TouchButtonLayout::circle(left + 248.0, bottom_anchor - 236.0, 54.0);

        // Primary ergonomic right-thumb action arc.
        let jump_btn = TouchButtonLayout::circle(right_anchor - 96.0, bottom_anchor - 96.0, 78.0);
        let attack_btn =
            TouchButtonLayout::circle(right_anchor - 188.0, bottom_anchor - 78.0, 64.0);
        let interact_btn =
            TouchButtonLayout::circle(right_anchor - 180.0, bottom_anchor - 166.0, 66.0);
        let ability_btn =
            TouchButtonLayout::circle(right_anchor - 88.0, bottom_anchor - 196.0, 66.0);
        let crouch_btn =
            TouchButtonLayout::circle(right_anchor - 270.0, bottom_anchor - 114.0, 56.0);
        let ragdoll_btn =
            TouchButtonLayout::circle(right_anchor - 258.0, bottom_anchor - 196.0, 56.0);
        let dook_btn =
            TouchButtonLayout::circle(right_anchor - 72.0, bottom_anchor - 280.0, 52.0);

        // Secondary contextual right-side buttons above the main arc.
        let cycle_ability_btn =
            TouchButtonLayout::pill(right_anchor - 192.0, bottom_anchor - 283.0, 72.0, 34.0);
        let detonate_btn =
            TouchButtonLayout::pill(right_anchor - 287.0, bottom_anchor - 284.0, 82.0, 36.0);

        let mut buttons = [TouchButtonLayout::default(); TouchButtonId::COUNT];
        buttons[TouchButtonId::Jump.index()] = jump_btn;
        buttons[TouchButtonId::Interact.index()] = interact_btn;
        buttons[TouchButtonId::Attack.index()] = attack_btn;
        buttons[TouchButtonId::Ability.index()] = ability_btn;
        buttons[TouchButtonId::Crouch.index()] = crouch_btn;
        buttons[TouchButtonId::Ragdoll.index()] = ragdoll_btn;
        buttons[TouchButtonId::Dook.index()] = dook_btn;
        buttons[TouchButtonId::Sprint.index()] = sprint_btn;
        buttons[TouchButtonId::CycleAbility.index()] = cycle_ability_btn;
        buttons[TouchButtonId::DetonateSplatiens.index()] = detonate_btn;
        buttons[TouchButtonId::CancelEvent.index()] = cancel_event_rect;
        buttons[TouchButtonId::Pause.index()] = pause_rect;
        buttons[TouchButtonId::CameraZoom.index()] = cam_rect;
        buttons[TouchButtonId::Respawn.index()] = respawn_rect;
        buttons[TouchButtonId::Map.index()] = map_rect;
        buttons[TouchButtonId::Wardrobe.index()] = wardrobe_rect;
        buttons[TouchButtonId::Journal.index()] = journal_rect;

        Self {
            viewport_w_px: vp_w,
            viewport_h_px: vp_h,
            insets,
            stick_rest_center: [stick_cx, stick_cy],
            stick_origin_bounds,
            left_stick_zone,
            right_look_zone,
            buttons,
        }
    }

    /// Bounding rectangle of the virtual thumbstick outer base ring at its resting anchor.
    #[inline]
    pub const fn stick_rest_rect(&self) -> TouchRect {
        let [cx, cy] = self.stick_rest_center;
        TouchRect::from_center_size(cx, cy, STICK_BASE_RADIUS_PX * 2.0, STICK_BASE_RADIUS_PX * 2.0)
    }

    /// Returns a clean unobstructed point in the right touch-look zone (helpful for tests).
    #[inline]
    pub const fn look_zone_center(&self) -> [f32; 2] {
        [
            self.right_look_zone.x0 + self.right_look_zone.width() * 0.35,
            self.viewport_h_px * 0.42,
        ]
    }

    /// Hit-tests all currently visible buttons and returns the closest hit button, if any.
    pub fn hit_test_button(
        &self,
        x: f32,
        y: f32,
        ctx: TouchControlsContext,
    ) -> Option<TouchButtonId> {
        let mut best: Option<(TouchButtonId, f32)> = None;
        for btn in TouchButtonId::ALL {
            if !btn.is_visible_for_context(ctx) {
                continue;
            }
            let layout = self.buttons[btn.index()];
            if !layout.hit_test(x, y, BUTTON_HIT_SLOP_PX) {
                continue;
            }
            let [cx, cy] = layout.rect.center();
            let dist_sq = (x - cx) * (x - cx) + (y - cy) * (y - cy);
            if best.is_none_or(|(_, best_d)| dist_sq < best_d) {
                best = Some((btn, dist_sq));
            }
        }
        best.map(|(btn, _)| btn)
    }
}

/// Role assigned to an active touch finger index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPointerRole {
    Stick,
    CameraLook,
    Button(TouchButtonId),
}

/// One active touch finger slot in the fixed-size multi-touch table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchPointer {
    pub finger_id: i32,
    pub role: TouchPointerRole,
    pub last_pos: [f32; 2],
}

/// Zero-allocation per-frame touch controls output ready to feed into `InputManager` and camera.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TouchOutputFrame {
    /// Normalized virtual thumbstick horizontal movement (`-1.0..=1.0`, +X = right).
    pub move_x: f32,
    /// Normalized virtual thumbstick vertical movement (`-1.0..=1.0`, -1 = forward/up, +1 = backward/down).
    pub move_z: f32,
    /// Logical touch drag delta accumulated for camera look since the previous frame.
    pub look_delta_px: [f32; 2],
    /// Analog sprint/throttle boost (`0.0..=1.0`).
    pub throttle_boost: f32,
    /// Bitmask of currently held [`GameAction`] indices (includes Sprint when locked or outer-ring assisted).
    pub held_mask: u32,
    /// Bitmask of one-shot action pulses latched since the previous frame (guarantees fast taps never drop).
    pub pulse_mask: u32,
}

impl TouchOutputFrame {
    #[inline]
    pub const fn is_action_active(self, action: GameAction) -> bool {
        let bit = 1u32 << action.index();
        ((self.held_mask | self.pulse_mask) & bit) != 0
    }
}

/// Pure-Rust multi-touch virtual joystick, look drag, and action button state machine.
#[derive(Debug, Clone)]
pub struct TouchControlsState {
    layout: TouchControlsLayout,
    pointers: [Option<TouchPointer>; MAX_TOUCH_POINTERS],
    stick_origin: [f32; 2],
    stick_knob_offset: [f32; 2],
    stick_vec: [f32; 2],
    stick_active: bool,
    stick_sprint_assist: bool,
    button_held: [bool; TouchButtonId::COUNT],
    button_pulse_mask: u32,
    sprint_hold_secs: f32,
    sprint_locked: bool,
    pending_look_delta: [f32; 2],
}

impl TouchControlsState {
    /// Creates a fresh touch state for the given initial layout.
    pub fn new(layout: TouchControlsLayout) -> Self {
        Self {
            stick_origin: layout.stick_rest_center,
            layout,
            pointers: [None; MAX_TOUCH_POINTERS],
            stick_knob_offset: [0.0, 0.0],
            stick_vec: [0.0, 0.0],
            stick_active: false,
            stick_sprint_assist: false,
            button_held: [false; TouchButtonId::COUNT],
            button_pulse_mask: 0,
            sprint_hold_secs: 0.0,
            sprint_locked: false,
            pending_look_delta: [0.0, 0.0],
        }
    }

    #[inline]
    pub const fn layout(&self) -> &TouchControlsLayout {
        &self.layout
    }

    /// Updates layout geometry when viewport size or safe-area insets change.
    pub fn set_layout(&mut self, layout: TouchControlsLayout) {
        self.layout = layout;
        if !self.stick_active {
            self.stick_origin = layout.stick_rest_center;
        } else {
            self.stick_origin = clamp_point_to_rect(self.stick_origin, layout.stick_origin_bounds);
        }
    }

    /// Releases every active finger, zeroes stick/look/button masks, and clears sprint lock.
    ///
    /// Must be called whenever touch controls hide (e.g., Bluetooth controller connects or modal opens)
    /// so zero gameplay inputs can ever stick.
    pub fn reset(&mut self) {
        self.pointers = [None; MAX_TOUCH_POINTERS];
        self.stick_origin = self.layout.stick_rest_center;
        self.stick_knob_offset = [0.0, 0.0];
        self.stick_vec = [0.0, 0.0];
        self.stick_active = false;
        self.stick_sprint_assist = false;
        self.button_held = [false; TouchButtonId::COUNT];
        self.button_pulse_mask = 0;
        self.sprint_hold_secs = 0.0;
        self.sprint_locked = false;
        self.pending_look_delta = [0.0, 0.0];
    }

    /// Advances internal hold timers (Sprint tap-vs-hold detection) and drops contextual buttons
    /// if they become hidden mid-press.
    pub fn step_timers(&mut self, dt_secs: f32, ctx: TouchControlsContext) {
        let dt = if dt_secs.is_finite() {
            dt_secs.max(0.0)
        } else {
            0.0
        };
        if self.button_held[TouchButtonId::Sprint.index()] {
            self.sprint_hold_secs = (self.sprint_hold_secs + dt).min(10.0);
        }

        // Release any finger holding a contextual button that just became invisible.
        let mut released_any = false;
        for slot in &mut self.pointers {
            if let Some(ptr) = *slot
                && let TouchPointerRole::Button(btn) = ptr.role
                && !btn.is_visible_for_context(ctx)
            {
                *slot = None;
                released_any = true;
            }
        }
        if released_any {
            self.recompute_button_held_flags();
        }
    }

    /// Handles a touch-down event at logical viewport coordinates `(x, y)`.
    /// Returns `true` if the gameplay touch controls claimed this pointer.
    pub fn on_touch_press(
        &mut self,
        finger_id: i32,
        x: f32,
        y: f32,
        ctx: TouchControlsContext,
    ) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        // Defensively release any stale slot with the same finger_id (e.g. missed OS lift).
        let _ = self.on_touch_release(finger_id);

        if let Some(btn) = self.layout.hit_test_button(x, y, ctx) {
            if self.insert_pointer(TouchPointer {
                finger_id,
                role: TouchPointerRole::Button(btn),
                last_pos: [x, y],
            }) {
                self.button_held[btn.index()] = true;
                self.button_pulse_mask |= 1u32 << btn.action().index();
                if btn == TouchButtonId::Sprint {
                    self.sprint_hold_secs = 0.0;
                }
                return true;
            }
            return false;
        }

        if self.layout.left_stick_zone.contains(x, y) && !self.has_role(TouchPointerRole::Stick) {
            if self.insert_pointer(TouchPointer {
                finger_id,
                role: TouchPointerRole::Stick,
                last_pos: [x, y],
            }) {
                self.stick_active = true;
                self.stick_origin = clamp_point_to_rect([x, y], self.layout.stick_origin_bounds);
                self.update_stick_from_pos(x, y);
                return true;
            }
            return false;
        }

        if self.layout.right_look_zone.contains(x, y)
            && !self.has_role(TouchPointerRole::CameraLook)
        {
            return self.insert_pointer(TouchPointer {
                finger_id,
                role: TouchPointerRole::CameraLook,
                last_pos: [x, y],
            });
        }

        false
    }

    /// Handles a touch-drag event at logical viewport coordinates `(x, y)` with Godot `relative`.
    /// Returns `true` if `finger_id` is currently owned by the gameplay touch controls.
    pub fn on_touch_drag(
        &mut self,
        finger_id: i32,
        x: f32,
        y: f32,
        relative_x: f32,
        relative_y: f32,
    ) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        let Some(slot_idx) = self.find_pointer_index(finger_id) else {
            return false;
        };
        let Some(mut ptr) = self.pointers[slot_idx] else {
            return false;
        };

        match ptr.role {
            TouchPointerRole::Stick => {
                ptr.last_pos = [x, y];
                self.pointers[slot_idx] = Some(ptr);
                self.update_stick_from_pos(x, y);
            }
            TouchPointerRole::CameraLook => {
                let mut dx = x - ptr.last_pos[0];
                let mut dy = y - ptr.last_pos[1];
                if dx.abs() < 1.0e-4 && dy.abs() < 1.0e-4 && relative_x.is_finite() && relative_y.is_finite() {
                    dx = relative_x;
                    dy = relative_y;
                }
                dx = dx.clamp(-MAX_TOUCH_LOOK_EVENT_DELTA_PX, MAX_TOUCH_LOOK_EVENT_DELTA_PX);
                dy = dy.clamp(-MAX_TOUCH_LOOK_EVENT_DELTA_PX, MAX_TOUCH_LOOK_EVENT_DELTA_PX);
                self.pending_look_delta[0] += dx;
                self.pending_look_delta[1] += dy;
                ptr.last_pos = [x, y];
                self.pointers[slot_idx] = Some(ptr);
            }
            TouchPointerRole::Button(_) => {
                // Button drags stay isolated to the button and never spill into camera look.
                ptr.last_pos = [x, y];
                self.pointers[slot_idx] = Some(ptr);
            }
        }
        true
    }

    /// Handles a touch-up / cancel event for `finger_id`.
    /// Returns `true` if `finger_id` was owned by the gameplay touch controls.
    pub fn on_touch_release(&mut self, finger_id: i32) -> bool {
        let Some(slot_idx) = self.find_pointer_index(finger_id) else {
            return false;
        };
        let Some(ptr) = self.pointers[slot_idx].take() else {
            return false;
        };

        match ptr.role {
            TouchPointerRole::Stick => {
                self.stick_active = false;
                self.stick_origin = self.layout.stick_rest_center;
                self.stick_knob_offset = [0.0, 0.0];
                self.stick_vec = [0.0, 0.0];
                self.stick_sprint_assist = false;
            }
            TouchPointerRole::CameraLook => {}
            TouchPointerRole::Button(btn) => {
                self.recompute_button_held_flags();
                if btn == TouchButtonId::Sprint
                    && !self.button_held[TouchButtonId::Sprint.index()]
                    && self.sprint_hold_secs <= SPRINT_TAP_MAX_SECS
                {
                    self.sprint_locked = !self.sprint_locked;
                }
            }
        }
        true
    }

    /// Drains one-shot pulses and look deltas and returns the current frame's touch output.
    pub fn take_frame_output(&mut self) -> TouchOutputFrame {
        let mut held_mask = 0u32;
        for btn in TouchButtonId::ALL {
            if self.button_held[btn.index()] {
                held_mask |= 1u32 << btn.action().index();
            }
        }
        let sprint_active = self.is_sprint_active();
        if sprint_active {
            held_mask |= 1u32 << GameAction::Sprint.index();
        }
        let pulse_mask = self.button_pulse_mask;
        self.button_pulse_mask = 0;

        let look_delta_px = self.pending_look_delta;
        self.pending_look_delta = [0.0, 0.0];

        TouchOutputFrame {
            move_x: self.stick_vec[0],
            move_z: self.stick_vec[1],
            look_delta_px,
            throttle_boost: if sprint_active { 1.0 } else { 0.0 },
            held_mask,
            pulse_mask,
        }
    }

    /// Returns the number of currently active tracked touch pointers.
    pub fn active_touch_count(&self) -> usize {
        self.pointers.iter().filter(|slot| slot.is_some()).count()
    }

    #[inline]
    pub const fn stick_origin(&self) -> [f32; 2] {
        self.stick_origin
    }

    #[inline]
    pub const fn stick_knob_offset(&self) -> [f32; 2] {
        self.stick_knob_offset
    }

    #[inline]
    pub const fn stick_vec(&self) -> [f32; 2] {
        self.stick_vec
    }

    #[inline]
    pub const fn is_stick_active(&self) -> bool {
        self.stick_active
    }

    #[inline]
    pub const fn is_button_held(&self, btn: TouchButtonId) -> bool {
        self.button_held[btn.index()]
    }

    /// True if Sprint is currently engaged via button hold, tap-toggle lock, or stick outer-ring assist.
    #[inline]
    pub const fn is_sprint_active(&self) -> bool {
        self.button_held[TouchButtonId::Sprint.index()]
            || self.sprint_locked
            || self.stick_sprint_assist
    }

    #[inline]
    pub const fn is_sprint_locked(&self) -> bool {
        self.sprint_locked
    }

    fn update_stick_from_pos(&mut self, x: f32, y: f32) {
        let dx = x - self.stick_origin[0];
        let dy = y - self.stick_origin[1];
        let dist = dx.hypot(dy);
        if dist <= 1.0e-5 {
            self.stick_knob_offset = [0.0, 0.0];
            self.stick_vec = [0.0, 0.0];
            self.stick_sprint_assist = false;
            return;
        }

        let clamped_dist = dist.min(STICK_MAX_TRAVEL_PX);
        let dir_x = dx / dist;
        let dir_y = dy / dist;
        self.stick_knob_offset = [dir_x * clamped_dist, dir_y * clamped_dist];

        let raw_ratio = (clamped_dist / STICK_MAX_TRAVEL_PX).clamp(0.0, 1.0);
        if raw_ratio <= STICK_DEADZONE_RATIO {
            self.stick_vec = [0.0, 0.0];
            self.stick_sprint_assist = false;
            return;
        }

        let rescaled = ((raw_ratio - STICK_DEADZONE_RATIO) / (1.0 - STICK_DEADZONE_RATIO))
            .clamp(0.0, 1.0);
        self.stick_vec = [dir_x * rescaled, dir_y * rescaled];
        self.stick_sprint_assist = raw_ratio >= STICK_SPRINT_ASSIST_RATIO;
    }

    fn insert_pointer(&mut self, pointer: TouchPointer) -> bool {
        for slot in &mut self.pointers {
            if slot.is_none() {
                *slot = Some(pointer);
                return true;
            }
        }
        false
    }

    fn find_pointer_index(&self, finger_id: i32) -> Option<usize> {
        self.pointers
            .iter()
            .position(|slot| slot.is_some_and(|p| p.finger_id == finger_id))
    }

    fn has_role(&self, role: TouchPointerRole) -> bool {
        self.pointers
            .iter()
            .any(|slot| slot.is_some_and(|p| p.role == role))
    }

    fn recompute_button_held_flags(&mut self) {
        self.button_held = [false; TouchButtonId::COUNT];
        for ptr in self.pointers.iter().flatten() {
            if let TouchPointerRole::Button(btn) = ptr.role {
                self.button_held[btn.index()] = true;
            }
        }
    }
}

#[inline]
fn clamp_point_to_rect(pt: [f32; 2], rect: TouchRect) -> [f32; 2] {
    [
        pt[0].clamp(rect.x0, rect.x1),
        pt[1].clamp(rect.y0, rect.y1),
    ]
}

// ---------------------------------------------------------------------------
// Pure-Rust Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::hud::{
        COLLECTIBLES_ROW_RECT_PX, EVENT_BANNER_RECT_PX, MINI_FRAME_RECT_PX, PA_SUBTITLE_RECT_PX,
        PROMPT_PANEL_RECT_PX, SCORE_PANEL_RECT_PX,
    };
    use crate::game::ui_theme::{UiAnchor, resolve_anchored_rect};

    fn rect_from_arr(r: [f32; 4]) -> TouchRect {
        TouchRect::new(r[0], r[1], r[2], r[3])
    }

    #[test]
    fn layout_never_overlaps_hud_or_sibling_buttons_across_mobile_and_tablet_viewports() {
        let cases = [
            (BASE_VIEWPORT_W_PX, BASE_VIEWPORT_H_PX, SafeAreaInsets::ZERO),
            (1600.0, 720.0, SafeAreaInsets::ZERO),
            (
                1560.0,
                720.0,
                SafeAreaInsets {
                    left_px: 48.0,
                    top_px: 0.0,
                    right_px: 48.0,
                    bottom_px: 20.0,
                },
            ),
            (1280.0, 800.0, SafeAreaInsets::ZERO),
        ];

        for (vp_w, vp_h, insets) in cases {
            let layout = TouchControlsLayout::compute(vp_w, vp_h, insets);

            // HUD elements that remain visible while touch controls are active.
            let hud_rects = [
                ("score", rect_from_arr(SCORE_PANEL_RECT_PX)),
                (
                    "event_banner",
                    rect_from_arr(resolve_anchored_rect(
                        EVENT_BANNER_RECT_PX,
                        UiAnchor::TopCenter,
                        vp_w,
                        vp_h,
                    )),
                ),
                (
                    "minimap",
                    rect_from_arr(resolve_anchored_rect(
                        MINI_FRAME_RECT_PX,
                        UiAnchor::TopRight,
                        vp_w,
                        vp_h,
                    )),
                ),
                (
                    "collectibles",
                    rect_from_arr(resolve_anchored_rect(
                        COLLECTIBLES_ROW_RECT_PX,
                        UiAnchor::TopRight,
                        vp_w,
                        vp_h,
                    )),
                ),
                (
                    "pa_subtitle",
                    rect_from_arr(resolve_anchored_rect(
                        PA_SUBTITLE_RECT_PX,
                        UiAnchor::BottomCenter,
                        vp_w,
                        vp_h,
                    )),
                ),
                (
                    "prompt_panel",
                    rect_from_arr(resolve_anchored_rect(
                        PROMPT_PANEL_RECT_PX,
                        UiAnchor::BottomCenter,
                        vp_w,
                        vp_h,
                    )),
                ),
            ];

            // Resting stick must not overlap any persistent HUD rect.
            let stick_rect = layout.stick_rest_rect();
            for (hud_name, hud_rect) in hud_rects {
                assert!(
                    !stick_rect.intersects(hud_rect),
                    "stick {stick_rect:?} overlaps HUD {hud_name} {hud_rect:?} at {vp_w}x{vp_h}"
                );
            }

            // Every touch button must stay within viewport bounds and clear of persistent HUD.
            for btn in TouchButtonId::ALL {
                let r = layout.buttons[btn.index()].rect;
                assert!(
                    r.x0 >= 0.0 && r.y0 >= 0.0 && r.x1 <= vp_w && r.y1 <= vp_h,
                    "button {btn:?} out of bounds {r:?} at {vp_w}x{vp_h}"
                );
                for (hud_name, hud_rect) in hud_rects {
                    assert!(
                        !r.intersects(hud_rect),
                        "button {btn:?} {r:?} overlaps HUD {hud_name} {hud_rect:?} at {vp_w}x{vp_h}"
                    );
                }
            }

            // Pairwise button separation check (no two touch buttons overlap).
            for i in 0..TouchButtonId::COUNT {
                for j in (i + 1)..TouchButtonId::COUNT {
                    let ri = layout.buttons[i].rect;
                    let rj = layout.buttons[j].rect;
                    assert!(
                        !ri.intersects(rj),
                        "buttons {:?} ({ri:?}) and {:?} ({rj:?}) overlap at {vp_w}x{vp_h}",
                        TouchButtonId::ALL[i],
                        TouchButtonId::ALL[j]
                    );
                }
            }
        }
    }

    #[test]
    fn safe_area_insets_scale_proportionally_and_guard_invalid_or_headless_rects() {
        // Headless zero safe area -> ZERO insets.
        assert_eq!(
            SafeAreaInsets::from_display_rects([0.0, 0.0, 0.0, 0.0], [1280.0, 720.0], [1280.0, 720.0]),
            SafeAreaInsets::ZERO
        );
        assert_eq!(
            SafeAreaInsets::from_display_rects([0.0, 0.0, 1280.0, 720.0], [0.0, 0.0], [1280.0, 720.0]),
            SafeAreaInsets::ZERO
        );

        // Landscape notched phone: physical 2532x1170 with 118px left/right & 42px bottom insets,
        // expanded viewport 1558x720.
        let insets = SafeAreaInsets::from_display_rects(
            [118.0, 0.0, 2296.0, 1128.0],
            [2532.0, 1170.0],
            [1558.0, 720.0],
        );
        assert!((insets.left_px - 72.6).abs() < 0.5);
        assert!((insets.right_px - 72.6).abs() < 0.5);
        assert_eq!(insets.top_px, 0.0);
        assert!((insets.bottom_px - 25.8).abs() < 0.5);

        // Verify layout shifts stick right and jump button left by insets.
        let base = TouchControlsLayout::compute(1558.0, 720.0, SafeAreaInsets::ZERO);
        let shifted = TouchControlsLayout::compute(1558.0, 720.0, insets);
        assert!(shifted.stick_rest_center[0] > base.stick_rest_center[0] + 60.0);
        assert!(shifted.stick_rest_center[1] < base.stick_rest_center[1] - 20.0);
        assert!(
            shifted.buttons[TouchButtonId::Jump.index()].rect.center()[0]
                < base.buttons[TouchButtonId::Jump.index()].rect.center()[0] - 60.0
        );
    }

    #[test]
    fn virtual_stick_applies_deadzone_radial_clamp_and_outer_ring_sprint_assist() {
        let layout = TouchControlsLayout::compute(1280.0, 720.0, SafeAreaInsets::ZERO);
        let mut st = TouchControlsState::new(layout);
        let ctx = TouchControlsContext::default();

        let [sx, sy] = layout.stick_rest_center;
        assert!(st.on_touch_press(0, sx, sy, ctx));
        assert!(st.is_stick_active());

        // Inside deadzone -> zero movement, no sprint.
        assert!(st.on_touch_drag(0, sx + 4.0, sy, 4.0, 0.0));
        let out_dead = st.take_frame_output();
        assert_eq!(out_dead.move_x, 0.0);
        assert_eq!(out_dead.move_z, 0.0);
        assert!(!out_dead.is_action_active(GameAction::Sprint));

        // Mid deflection (~50%) -> smooth partial move, no sprint assist.
        assert!(st.on_touch_drag(0, sx + STICK_MAX_TRAVEL_PX * 0.5, sy, 28.0, 0.0));
        let out_mid = st.take_frame_output();
        assert!(out_mid.move_x > 0.35 && out_mid.move_x < 0.55);
        assert!(out_mid.move_z.abs() < 1.0e-4);
        assert!(!out_mid.is_action_active(GameAction::Sprint));

        // Beyond max travel diagonally -> clamped to unit circle + sprint assist engaged!
        assert!(st.on_touch_drag(0, sx + 200.0, sy - 200.0, 150.0, -200.0));
        let out_full = st.take_frame_output();
        let len = out_full.move_x.hypot(out_full.move_z);
        assert!((len - 1.0).abs() < 1.0e-3, "expected unit clamp, got {len}");
        assert!(out_full.move_x > 0.69 && out_full.move_z < -0.69);
        assert!(out_full.is_action_active(GameAction::Sprint));
        assert_eq!(out_full.throttle_boost, 1.0);

        // Release snaps stick back to resting anchor and clears movement & sprint assist.
        assert!(st.on_touch_release(0));
        assert!(!st.is_stick_active());
        assert_eq!(st.stick_origin(), layout.stick_rest_center);
        let out_rel = st.take_frame_output();
        assert_eq!(out_rel.move_x, 0.0);
        assert_eq!(out_rel.move_z, 0.0);
        assert!(!out_rel.is_action_active(GameAction::Sprint));
    }

    #[test]
    fn multitouch_isolates_stick_camera_look_and_buttons_simultaneously() {
        let layout = TouchControlsLayout::compute(1280.0, 720.0, SafeAreaInsets::ZERO);
        let mut st = TouchControlsState::new(layout);
        let ctx = TouchControlsContext::default();

        let [sx, sy] = layout.stick_rest_center;
        let [lx, ly] = layout.look_zone_center();
        let [jx, jy] = layout.buttons[TouchButtonId::Jump.index()].rect.center();

        // Finger 0: virtual stick
        assert!(st.on_touch_press(0, sx, sy, ctx));
        // Finger 1: camera look zone
        assert!(st.on_touch_press(1, lx, ly, ctx));
        // Finger 2: Jump button
        assert!(st.on_touch_press(2, jx, jy, ctx));
        assert_eq!(st.active_touch_count(), 3);

        // Drag stick forward, drag camera look right/up, AND wiggle finger 2 on Jump button.
        assert!(st.on_touch_drag(0, sx, sy - 40.0, 0.0, -40.0));
        assert!(st.on_touch_drag(1, lx + 42.0, ly - 15.0, 42.0, -15.0));
        assert!(st.on_touch_drag(2, jx + 8.0, jy + 6.0, 8.0, 6.0));

        let out = st.take_frame_output();
        assert!(out.move_z < -0.5, "stick should drive forward move_z");
        // Camera look delta MUST come solely from finger 1 (not finger 2's button wiggle!).
        assert_eq!(out.look_delta_px, [42.0, -15.0]);
        assert!(out.is_action_active(GameAction::Jump));

        // Releasing finger 2 releases Jump while stick and camera look stay active.
        assert!(st.on_touch_release(2));
        assert_eq!(st.active_touch_count(), 2);
        let out2 = st.take_frame_output();
        assert!(!out2.is_action_active(GameAction::Jump));
        assert!(out2.move_z < -0.5);
    }

    #[test]
    fn quick_tap_latches_pulse_and_sprint_supports_tap_toggle_and_hold() {
        let layout = TouchControlsLayout::compute(1280.0, 720.0, SafeAreaInsets::ZERO);
        let mut st = TouchControlsState::new(layout);
        let ctx = TouchControlsContext::default();

        // Single-frame press+release on Ragdoll still emits a pulse on next physics poll.
        let [rx, ry] = layout.buttons[TouchButtonId::Ragdoll.index()].rect.center();
        assert!(st.on_touch_press(5, rx, ry, ctx));
        assert!(st.on_touch_release(5));
        let out = st.take_frame_output();
        assert!(out.is_action_active(GameAction::Ragdoll));
        let out_next = st.take_frame_output();
        assert!(!out_next.is_action_active(GameAction::Ragdoll));

        // Quick tap on Sprint toggles sprint lock ON, second quick tap toggles OFF.
        let [px, py] = layout.buttons[TouchButtonId::Sprint.index()].rect.center();
        assert!(st.on_touch_press(6, px, py, ctx));
        st.step_timers(0.08, ctx);
        assert!(st.on_touch_release(6));
        assert!(st.is_sprint_locked());
        assert!(st.take_frame_output().is_action_active(GameAction::Sprint));

        assert!(st.on_touch_press(6, px, py, ctx));
        st.step_timers(0.08, ctx);
        assert!(st.on_touch_release(6));
        assert!(!st.is_sprint_locked());

        // Long hold (> 0.25s) on Sprint acts as hold-to-sprint and turns off on release.
        assert!(st.on_touch_press(6, px, py, ctx));
        st.step_timers(0.40, ctx);
        assert!(st.is_sprint_active());
        assert!(st.on_touch_release(6));
        assert!(!st.is_sprint_locked());
        assert!(!st.is_sprint_active());
    }

    #[test]
    fn contextual_buttons_only_hit_when_visible_and_reset_clears_all_inputs() {
        let layout = TouchControlsLayout::compute(1280.0, 720.0, SafeAreaInsets::ZERO);
        let mut st = TouchControlsState::new(layout);
        let idle_ctx = TouchControlsContext::default();

        let [cx, cy] = layout.buttons[TouchButtonId::CancelEvent.index()].rect.center();
        let [bx, by] = layout.buttons[TouchButtonId::DetonateSplatiens.index()].rect.center();

        // While event_active == false, tapping CancelEvent coordinates falls through to CameraLook.
        assert!(st.on_touch_press(1, cx, cy, idle_ctx));
        assert!(!st.is_button_held(TouchButtonId::CancelEvent));
        assert!(st.on_touch_release(1));

        // When contextual flags are true, both contextual buttons hit cleanly.
        let active_ctx = TouchControlsContext {
            has_equipped_gear: true,
            can_detonate_splatiens: true,
            event_active: true,
            is_ragdoll: false,
            any_modal_open: false,
        };
        assert!(st.on_touch_press(1, cx, cy, active_ctx));
        assert!(st.on_touch_press(2, bx, by, active_ctx));
        assert!(st.is_button_held(TouchButtonId::CancelEvent));
        assert!(st.is_button_held(TouchButtonId::DetonateSplatiens));

        // Also engage stick and sprint lock, then reset (simulating BT connect or modal open).
        let [sx, sy] = layout.stick_rest_center;
        assert!(st.on_touch_press(0, sx, sy, active_ctx));
        assert!(st.on_touch_drag(0, sx + 60.0, sy, 60.0, 0.0));
        st.reset();

        assert_eq!(st.active_touch_count(), 0);
        assert!(!st.is_stick_active());
        assert!(!st.is_sprint_active());
        let out = st.take_frame_output();
        assert_eq!(out.move_x, 0.0);
        assert_eq!(out.move_z, 0.0);
        assert_eq!(out.look_delta_px, [0.0, 0.0]);
        assert_eq!(out.held_mask, 0);
        assert_eq!(out.pulse_mask, 0);
    }

    #[test]
    fn ipad_10th_gen_layout_has_zero_button_overlap_and_valid_zones() {
        // iPad 10th gen (2360x1640 physical) -> 1280x890 logical under canvas_items + expand.
        let vp_w = 1280.0;
        let vp_h = 890.0;
        let insets = SafeAreaInsets {
            left_px: 0.0,
            top_px: 0.0,
            right_px: 0.0,
            bottom_px: 20.0,
        };
        let safe_max_y = vp_h - insets.bottom_px;
        let layout = TouchControlsLayout::compute(vp_w, vp_h, insets);

        // Zones must be non-empty, disjoint, and within safe viewport bounds.
        for (name, zone) in [
            ("left_stick_zone", layout.left_stick_zone),
            ("right_look_zone", layout.right_look_zone),
        ] {
            assert!(
                zone.width() > 0.0 && zone.height() > 0.0,
                "{name} must be non-empty: {zone:?}"
            );
            assert!(
                zone.x0 >= 0.0 && zone.x1 <= vp_w && zone.y0 >= 0.0 && zone.y1 <= safe_max_y,
                "{name} outside safe viewport [0,{vp_w}]x[0,{safe_max_y}]: {zone:?}"
            );
        }
        assert!(
            !layout.left_stick_zone.intersects(layout.right_look_zone),
            "left_stick_zone {:?} overlaps right_look_zone {:?}",
            layout.left_stick_zone,
            layout.right_look_zone
        );

        // Every button must fit inside safe viewport bounds.
        for btn in TouchButtonId::ALL {
            let r = layout.buttons[btn.index()].rect;
            assert!(
                r.x0 >= 0.0 && r.x1 <= vp_w && r.y0 >= 0.0 && r.y1 <= safe_max_y,
                "button {btn:?} out of safe bounds [0,{vp_w}]x[0,{safe_max_y}]: {r:?}"
            );
        }

        // No pair of simultaneously visible buttons may overlap in either default or full context.
        let contexts = [
            TouchControlsContext::default(),
            TouchControlsContext {
                has_equipped_gear: true,
                can_detonate_splatiens: true,
                event_active: true,
                is_ragdoll: false,
                any_modal_open: false,
            },
        ];
        for ctx in contexts {
            for i in 0..TouchButtonId::COUNT {
                let bi = TouchButtonId::ALL[i];
                if !bi.is_visible_for_context(ctx) {
                    continue;
                }
                for j in (i + 1)..TouchButtonId::COUNT {
                    let bj = TouchButtonId::ALL[j];
                    if !bj.is_visible_for_context(ctx) {
                        continue;
                    }
                    let ri = layout.buttons[bi.index()].rect;
                    let rj = layout.buttons[bj.index()].rect;
                    assert!(
                        !ri.intersects(rj),
                        "buttons {bi:?} ({ri:?}) and {bj:?} ({rj:?}) overlap on iPad 10th gen (ctx={ctx:?})"
                    );
                }
            }
        }
    }
}
