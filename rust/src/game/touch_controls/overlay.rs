//! Thin Godot `CanvasLayer` / `Control` bridge for Frizzy Foe's mobile on-screen touch controls.
//!
//! Pre-builds all puffy candy-coated vinyl domes, milky frosted joystick ring, and compact top
//! utility pills once at startup so steady-state touch handling and visual sync perform zero heap
//! allocations. All geometry, hit-testing, safe-area inset conversion, and multi-touch routing live
//! in pure-Rust [`crate::game::touch_controls::layout`].

use crate::game::input::{GameAction, InputManager, TouchFrameInput};
use crate::game::touch_controls::layout::{
    STICK_BASE_RADIUS_PX, STICK_KNOB_RADIUS_PX, SafeAreaInsets, TOUCH_LOOK_SENSITIVITY_SCALE,
    TouchButtonId, TouchButtonPalette, TouchButtonShape, TouchControlsContext, TouchControlsLayout,
    TouchControlsState,
};
use crate::game::ui_art::{
    PuffyPalette, PuffyShape, StickerIcon, make_puffy_circle_texture, make_puffy_stylebox,
    make_sticker_icon_rect,
};
use crate::game::ui_theme::{
    BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX, BORDER_FOCUS_PX, BORDER_STANDARD_PX, ESPRESSO_INK_RGB,
    FONT_BADGE_PX, FONT_TINY_PX, GOLD_BRIGHT_RGB, MILKY_TRAY_RGB, PALETTE_BERRY, PALETTE_COMBO,
    PALETTE_CREAM, PALETTE_GOLD, PALETTE_LIME, PALETTE_ORANGE, PALETTE_PURPLE, PALETTE_TEAL,
    WARM_SHADOW_RGB, make_bold_label, make_box_style, make_bright_label, make_outline_style,
    make_styled_panel, rgb, rgba,
};
use godot::builtin::{Color, Vector2};
use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::node::PhysicsInterpolationMode;
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{
    CanvasLayer, Control, DisplayServer, ImageTexture, InputEvent, InputEventScreenDrag,
    InputEventScreenTouch, Label, Node, Panel, StyleBox, TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::obj::{NewAlloc as _, Singleton as _};
use godot::prelude::Gd;

/// CanvasLayer index placing touch controls above gameplay HUD (`1`) and below full-screen modals (`35`/`40`).
pub const TOUCH_CONTROLS_LAYER_INDEX: i32 = 15;

const DOME_PAD_PX: u32 = 6;
const STICK_KNOB_PAD_PX: u32 = 6;
const PRESSED_SCALE: f32 = 0.90;
const IDLE_ALPHA: f32 = 0.90;
const PRESSED_ALPHA: f32 = 1.0;
const STICK_IDLE_ALPHA: f32 = 0.78;
const STICK_ACTIVE_ALPHA: f32 = 0.98;
const POS_EPSILON_PX: f32 = 0.1;

/// Read-only inspection snapshot for headless verification and telemetry.
#[derive(Debug, Clone, Copy, Default)]
pub struct TouchControlsDebugSnapshot {
    pub visible: bool,
    pub active_touch_count: usize,
    pub stick_active: bool,
    pub stick_x: f32,
    pub stick_z: f32,
    pub sprint_active: bool,
    pub sprint_locked: bool,
    pub held_buttons_mask: u32,
    pub visible_buttons_mask: u32,
    pub safe_insets: SafeAreaInsets,
    pub viewport_size: [f32; 2],
}

const PILL_STACKED_MAX_W_PX: f32 = 54.0;

enum ButtonVisualKind {
    Circle {
        root: Gd<Control>,
        dome: Gd<TextureRect>,
        icon: Gd<TextureRect>,
        label: Gd<Label>,
    },
    Pill {
        panel: Gd<Panel>,
        icon: Gd<TextureRect>,
        label: Gd<Label>,
        normal_style: Gd<StyleBox>,
        pressed_style: Gd<StyleBox>,
    },
}

struct TouchButtonNodes {
    visual: ButtonVisualKind,
    last_visible: bool,
    last_pressed: bool,
}

impl TouchButtonNodes {
    fn set_visible(&mut self, visible: bool) {
        if self.last_visible == visible {
            return;
        }
        self.last_visible = visible;
        match &mut self.visual {
            ButtonVisualKind::Circle { root, .. } => root.set_visible(visible),
            ButtonVisualKind::Pill { panel, .. } => panel.set_visible(visible),
        }
    }

    fn apply_rect(&mut self, rect: [f32; 4]) {
        let w = (rect[2] - rect[0]).max(1.0);
        let h = (rect[3] - rect[1]).max(1.0);
        let pos = Vector2::new(rect[0], rect[1]);
        let size = Vector2::new(w, h);
        let pivot = Vector2::new(w * 0.5, h * 0.5);
        match &mut self.visual {
            ButtonVisualKind::Circle {
                root,
                dome,
                icon,
                label,
            } => {
                root.set_position(pos);
                root.set_size(size);
                root.set_pivot_offset(pivot);
                let pad = DOME_PAD_PX as f32;
                dome.set_position(Vector2::new(-pad, -pad));
                dome.set_size(Vector2::new(w + pad * 2.0, h + pad * 2.0));
                let ic_sz = (w * 0.46).clamp(20.0, 34.0);
                icon.set_position(Vector2::new((w - ic_sz) * 0.5, h * 0.14));
                icon.set_size(Vector2::new(ic_sz, ic_sz));
                label.set_position(Vector2::new(2.0, h * 0.62));
                label.set_size(Vector2::new(w - 4.0, h * 0.30));
            }
            ButtonVisualKind::Pill {
                panel,
                icon,
                label,
                ..
            } => {
                panel.set_position(pos);
                panel.set_size(size);
                panel.set_pivot_offset(pivot);
                if w < PILL_STACKED_MAX_W_PX {
                    let ic_sz = (h * 0.50).clamp(15.0, 18.0);
                    icon.set_position(Vector2::new((w - ic_sz) * 0.5, 2.0));
                    icon.set_size(Vector2::new(ic_sz, ic_sz));
                    label.set_position(Vector2::new(1.0, ic_sz + 1.5));
                    label.set_size(Vector2::new(w - 2.0, (h - ic_sz - 2.5).max(10.0)));
                    label.set_horizontal_alignment(HorizontalAlignment::CENTER);
                    label.add_theme_font_size_override("font_size", FONT_TINY_PX);
                } else {
                    let ic_sz = (h * 0.52).clamp(16.0, 20.0);
                    let ic_x = 5.0;
                    icon.set_position(Vector2::new(ic_x, (h - ic_sz) * 0.5));
                    icon.set_size(Vector2::new(ic_sz, ic_sz));
                    let lbl_x = ic_x + ic_sz + 2.0;
                    label.set_position(Vector2::new(lbl_x, 1.0));
                    label.set_size(Vector2::new((w - lbl_x - 3.0).max(10.0), h - 2.0));
                    label.set_horizontal_alignment(HorizontalAlignment::CENTER);
                    label.add_theme_font_size_override("font_size", FONT_BADGE_PX);
                }
            }
        }
    }

    fn set_pressed(&mut self, pressed: bool) {
        if self.last_pressed == pressed {
            return;
        }
        self.last_pressed = pressed;
        let scale = if pressed {
            Vector2::new(PRESSED_SCALE, PRESSED_SCALE)
        } else {
            Vector2::ONE
        };
        let modulate = Color::from_rgba(
            1.0,
            1.0,
            1.0,
            if pressed { PRESSED_ALPHA } else { IDLE_ALPHA },
        );
        match &mut self.visual {
            ButtonVisualKind::Circle { root, .. } => {
                root.set_scale(scale);
                root.set_modulate(modulate);
            }
            ButtonVisualKind::Pill {
                panel,
                normal_style,
                pressed_style,
                ..
            } => {
                panel.set_scale(scale);
                panel.set_modulate(modulate);
                let style: &Gd<StyleBox> = if pressed { pressed_style } else { normal_style };
                panel.add_theme_stylebox_override("panel", style);
            }
        }
    }

    fn set_label_text(&mut self, text: &str) {
        match &mut self.visual {
            ButtonVisualKind::Circle { label, .. } | ButtonVisualKind::Pill { label, .. } => {
                label.set_text(text);
            }
        }
    }
}

/// Godot UI overlay owning mobile multi-touch virtual joystick, right-side look zone,
/// ergonomic right thumb cluster, contextual buttons, and top utility strip.
pub struct TouchControlsOverlay {
    layer: Gd<CanvasLayer>,
    stick_base: Gd<Panel>,
    stick_sprint_ring: Gd<Panel>,
    stick_knob: Gd<TextureRect>,
    stick_knob_idle_tex: Option<Gd<ImageTexture>>,
    stick_knob_sprint_tex: Option<Gd<ImageTexture>>,
    sprint_dome_idle_tex: Option<Gd<ImageTexture>>,
    sprint_dome_active_tex: Option<Gd<ImageTexture>>,
    buttons: [TouchButtonNodes; TouchButtonId::COUNT],
    state: TouchControlsState,
    ctx: TouchControlsContext,
    visible: bool,
    had_active_touch_output: bool,
    last_stick_origin: [f32; 2],
    last_stick_knob: [f32; 2],
    last_stick_active: bool,
    last_stick_sprint_visual: bool,
    last_sprint_btn_active: bool,
    last_ragdoll_label_active: bool,
    last_viewport_size: [f32; 2],
    last_safe_insets: SafeAreaInsets,
}

impl TouchControlsOverlay {
    /// Builds all toybox touch controls once and attaches `TouchControlsLayer` (initially hidden)
    /// as a child of `parent`.
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("TouchControlsLayer");
        layer.set_layer(TOUCH_CONTROLS_LAYER_INDEX);
        layer.set_physics_interpolation_mode(PhysicsInterpolationMode::OFF);
        layer.set_visible(false);
        parent.add_child(&layer);

        let mut root = Control::new_alloc();
        root.set_name("TouchControlsRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&root);

        let initial_layout = TouchControlsLayout::compute(
            BASE_VIEWPORT_W_PX,
            BASE_VIEWPORT_H_PX,
            SafeAreaInsets::ZERO,
        );

        // === Left Virtual Thumbstick (milky frosted ring + golden sprint halo + puffy vinyl knob) ===
        let ring_diam = STICK_BASE_RADIUS_PX * 2.0;
        let mut base_style = make_box_style(
            rgba(MILKY_TRAY_RGB, 0.34),
            Color::from_rgba(1.0, 1.0, 1.0, 0.88),
            BORDER_FOCUS_PX,
            STICK_BASE_RADIUS_PX.round() as i32,
            0.0,
        );
        base_style.set_shadow_color(rgba(WARM_SHADOW_RGB, 0.24));
        base_style.set_shadow_size(10);
        base_style.set_shadow_offset(Vector2::new(0.0, 3.0));
        let base_sb: Gd<StyleBox> = base_style.upcast();

        let mut stick_base = make_styled_panel(
            Vector2::new(
                initial_layout.stick_rest_center[0] - STICK_BASE_RADIUS_PX,
                initial_layout.stick_rest_center[1] - STICK_BASE_RADIUS_PX,
            ),
            Vector2::new(ring_diam, ring_diam),
            &base_sb,
        );
        stick_base.set_name("VirtualStickBase");
        stick_base.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, STICK_IDLE_ALPHA));
        add_stick_directional_pips(&mut stick_base, STICK_BASE_RADIUS_PX);
        root.add_child(&stick_base);

        let halo_r = STICK_BASE_RADIUS_PX + 4.0;
        let halo_style: Gd<StyleBox> =
            make_outline_style(rgba(GOLD_BRIGHT_RGB, 0.90), BORDER_FOCUS_PX, halo_r.round() as i32)
                .upcast();
        let mut stick_sprint_ring = make_styled_panel(
            Vector2::new(-4.0, -4.0),
            Vector2::new(halo_r * 2.0, halo_r * 2.0),
            &halo_style,
        );
        stick_sprint_ring.set_name("VirtualStickSprintRing");
        stick_sprint_ring.set_visible(false);
        stick_base.add_child(&stick_sprint_ring);

        let knob_diam = (STICK_KNOB_RADIUS_PX * 2.0).round() as u32;
        let stick_knob_idle_tex =
            make_puffy_circle_texture(knob_diam, STICK_KNOB_PAD_PX, PALETTE_CREAM);
        let stick_knob_sprint_tex =
            make_puffy_circle_texture(knob_diam, STICK_KNOB_PAD_PX, PALETTE_GOLD);

        let mut stick_knob = TextureRect::new_alloc();
        stick_knob.set_name("VirtualStickKnob");
        stick_knob.set_mouse_filter(MouseFilter::IGNORE);
        stick_knob.set_expand_mode(ExpandMode::IGNORE_SIZE);
        stick_knob.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
        let knob_total = (knob_diam + STICK_KNOB_PAD_PX * 2) as f32;
        stick_knob.set_size(Vector2::new(knob_total, knob_total));
        stick_knob.set_position(Vector2::new(
            STICK_BASE_RADIUS_PX - knob_total * 0.5,
            STICK_BASE_RADIUS_PX - knob_total * 0.5,
        ));
        if let Some(tex) = stick_knob_idle_tex.as_ref() {
            stick_knob.set_texture(tex);
        }
        stick_base.add_child(&stick_knob);

        let sprint_diam = initial_layout.buttons[TouchButtonId::Sprint.index()]
            .rect
            .width()
            .round() as u32;
        let sprint_dome_idle_tex =
            make_puffy_circle_texture(sprint_diam, DOME_PAD_PX, PALETTE_CREAM);
        let sprint_dome_active_tex =
            make_puffy_circle_texture(sprint_diam, DOME_PAD_PX, PALETTE_GOLD);

        // === Pre-build all 17 action, contextual, and utility touch buttons ===
        let initial_ctx = TouchControlsContext::default();
        let mut buttons: [TouchButtonNodes; TouchButtonId::COUNT] = std::array::from_fn(|i| {
            let btn = TouchButtonId::ALL[i];
            let btn_layout = initial_layout.buttons[i];
            let mut node = build_touch_button(&mut root, btn, btn_layout.rect.as_array());
            node.apply_rect(btn_layout.rect.as_array());
            let start_vis = btn.is_visible_for_context(initial_ctx);
            node.last_visible = !start_vis;
            node.set_visible(start_vis);
            node
        });
        // Ensure initial alpha matches idle resting state.
        for b in &mut buttons {
            b.last_pressed = true;
            b.set_pressed(false);
        }

        Self {
            layer,
            stick_base,
            stick_sprint_ring,
            stick_knob,
            stick_knob_idle_tex,
            stick_knob_sprint_tex,
            sprint_dome_idle_tex,
            sprint_dome_active_tex,
            buttons,
            state: TouchControlsState::new(initial_layout),
            ctx: initial_ctx,
            visible: false,
            had_active_touch_output: false,
            last_stick_origin: initial_layout.stick_rest_center,
            last_stick_knob: [0.0, 0.0],
            last_stick_active: false,
            last_stick_sprint_visual: false,
            last_sprint_btn_active: false,
            last_ragdoll_label_active: false,
            last_viewport_size: [BASE_VIEWPORT_W_PX, BASE_VIEWPORT_H_PX],
            last_safe_insets: SafeAreaInsets::ZERO,
        }
    }

    /// Returns `true` when the mobile touch overlay is currently visible and accepting gameplay touches.
    #[inline]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Processes `InputEventScreenTouch` and `InputEventScreenDrag` when visible.
    ///
    /// Returns `true` when the event was consumed by the gameplay touch controls (and should not
    /// trigger mouse/UI fallthrough), or `false` when hidden or outside active gameplay controls.
    pub fn handle_input_event(&mut self, event: &Gd<InputEvent>, viewport_size: Vector2) -> bool {
        if !self.visible {
            return false;
        }
        self.refresh_layout_if_needed(viewport_size);

        if let Ok(touch) = event.clone().try_cast::<InputEventScreenTouch>() {
            let pos = touch.get_position();
            let finger_id = touch.get_index();
            if touch.is_pressed() {
                return self.state.on_touch_press(finger_id, pos.x, pos.y, self.ctx);
            }
            return self.state.on_touch_release(finger_id);
        }

        if let Ok(drag) = event.clone().try_cast::<InputEventScreenDrag>() {
            let pos = drag.get_position();
            let rel = drag.get_relative();
            return self
                .state
                .on_touch_drag(drag.get_index(), pos.x, pos.y, rel.x, rel.y);
        }

        false
    }

    /// Immediately synchronizes visibility (e.g. on Bluetooth connect/disconnect or modal open)
    /// and clears all active touches & fed input state whenever hiding.
    pub fn sync_visibility(
        &mut self,
        should_show_base: bool,
        any_modal_open: bool,
        input: &mut InputManager,
    ) {
        self.ctx.any_modal_open = any_modal_open;
        let next_visible = should_show_base && !any_modal_open;
        if !next_visible {
            if self.visible || self.state.active_touch_count() > 0 || self.had_active_touch_output {
                self.reset_touches();
                input.clear_touch_input();
                self.had_active_touch_output = false;
            }
            if self.visible {
                self.visible = false;
                if self.layer.is_instance_valid() {
                    self.layer.set_visible(false);
                }
            }
            return;
        }

        if !self.visible {
            self.visible = true;
            if self.layer.is_instance_valid() {
                self.layer.set_visible(true);
            }
            self.sync_visuals();
        }
    }

    /// Synchronizes visibility, responsive safe-area layout, contextual buttons, pressed visuals,
    /// and feeds this physics tick's [`TouchFrameInput`] into `input`.
    ///
    /// Call once per `60 Hz` physics step right before `input.step_physics(dt)`.
    pub fn sync_and_feed(
        &mut self,
        dt_secs: f32,
        viewport_size: Vector2,
        should_show_base: bool,
        ctx: TouchControlsContext,
        input: &mut InputManager,
    ) {
        self.ctx = ctx;
        self.sync_visibility(should_show_base, ctx.any_modal_open, input);
        if !self.visible {
            return;
        }

        self.refresh_layout_if_needed(viewport_size);
        self.state.step_timers(dt_secs, ctx);
        let out = self.state.take_frame_output();

        let look_dx = out.look_delta_px[0] * TOUCH_LOOK_SENSITIVITY_SCALE;
        let look_dy = out.look_delta_px[1] * TOUCH_LOOK_SENSITIVITY_SCALE;
        let any_active = self.state.active_touch_count() > 0
            || out.move_x.abs() > 0.0
            || out.move_z.abs() > 0.0
            || look_dx.abs() > 0.0
            || look_dy.abs() > 0.0
            || out.held_mask != 0
            || out.pulse_mask != 0;

        if any_active || self.had_active_touch_output {
            input.set_touch_input(TouchFrameInput {
                move_x: out.move_x,
                move_z: out.move_z,
                look_delta_x_px: look_dx,
                look_delta_y_px: look_dy,
                throttle_boost: out.throttle_boost,
                held_mask: out.held_mask,
                pulse_mask: out.pulse_mask,
                active: any_active,
            });
            self.had_active_touch_output = any_active;
        }

        self.sync_visuals();
    }

    /// Releases every active finger, resets stick and sprint lock, and restores idle visuals.
    pub fn reset_touches(&mut self) {
        self.state.reset();
        self.sync_visuals();
    }

    /// Returns a read-only debug inspection snapshot for headless tests and telemetry.
    pub fn debug_snapshot(&self) -> TouchControlsDebugSnapshot {
        let mut held_buttons_mask = 0u32;
        let mut visible_buttons_mask = 0u32;
        for btn in TouchButtonId::ALL {
            let bit = 1u32 << btn.index();
            if self.state.is_button_held(btn) {
                held_buttons_mask |= bit;
            }
            if self.visible && btn.is_visible_for_context(self.ctx) {
                visible_buttons_mask |= bit;
            }
        }
        let sv = self.state.stick_vec();
        TouchControlsDebugSnapshot {
            visible: self.visible,
            active_touch_count: self.state.active_touch_count(),
            stick_active: self.state.is_stick_active(),
            stick_x: sv[0],
            stick_z: sv[1],
            sprint_active: self.state.is_sprint_active(),
            sprint_locked: self.state.is_sprint_locked(),
            held_buttons_mask,
            visible_buttons_mask,
            safe_insets: self.last_safe_insets,
            viewport_size: self.last_viewport_size,
        }
    }

    /// Returns the logical viewport center of the on-screen button bound to `action`, if visible.
    pub fn button_center(&self, action: GameAction) -> Option<Vector2> {
        let btn = TouchButtonId::from_action(action)?;
        if !btn.is_visible_for_context(self.ctx) {
            return None;
        }
        let [cx, cy] = self.state.layout().buttons[btn.index()].rect.center();
        Some(Vector2::new(cx, cy))
    }

    /// Returns the logical viewport rectangle `[x0, y0, x1, y1]` of the button bound to `action`.
    pub fn button_rect(&self, action: GameAction) -> Option<[f32; 4]> {
        let btn = TouchButtonId::from_action(action)?;
        Some(self.state.layout().buttons[btn.index()].rect.as_array())
    }

    /// Returns the resting logical center of the left virtual thumbstick.
    #[inline]
    pub fn stick_rest_center(&self) -> Vector2 {
        let [cx, cy] = self.state.layout().stick_rest_center;
        Vector2::new(cx, cy)
    }

    /// Returns an unobstructed logical coordinate inside the right-side touch-look zone.
    #[inline]
    pub fn look_zone_center(&self) -> Vector2 {
        let [cx, cy] = self.state.layout().look_zone_center();
        Vector2::new(cx, cy)
    }

    /// Cleanly detaches and frees `TouchControlsLayer` and all child nodes (`0` orphans).
    pub fn shutdown(&mut self) {
        self.state.reset();
        self.visible = false;
        self.had_active_touch_output = false;
        if self.layer.is_instance_valid() {
            if let Some(mut parent) = self.layer.get_parent() {
                parent.remove_child(&self.layer);
            }
            self.layer.queue_free();
        }
    }

    fn refresh_layout_if_needed(&mut self, viewport_size: Vector2) {
        let vp_w = if viewport_size.x.is_finite() && viewport_size.x >= 640.0 {
            viewport_size.x
        } else {
            BASE_VIEWPORT_W_PX
        };
        let vp_h = if viewport_size.y.is_finite() && viewport_size.y >= 360.0 {
            viewport_size.y
        } else {
            BASE_VIEWPORT_H_PX
        };
        let insets = read_safe_area_insets(vp_w, vp_h);

        let vp_changed = (vp_w - self.last_viewport_size[0]).abs() > POS_EPSILON_PX
            || (vp_h - self.last_viewport_size[1]).abs() > POS_EPSILON_PX;
        let insets_changed = (insets.left_px - self.last_safe_insets.left_px).abs() > POS_EPSILON_PX
            || (insets.top_px - self.last_safe_insets.top_px).abs() > POS_EPSILON_PX
            || (insets.right_px - self.last_safe_insets.right_px).abs() > POS_EPSILON_PX
            || (insets.bottom_px - self.last_safe_insets.bottom_px).abs() > POS_EPSILON_PX;
        if !vp_changed && !insets_changed {
            return;
        }

        self.last_viewport_size = [vp_w, vp_h];
        self.last_safe_insets = insets;
        let next_layout = TouchControlsLayout::compute(vp_w, vp_h, insets);
        self.state.set_layout(next_layout);
        for btn in TouchButtonId::ALL {
            self.buttons[btn.index()].apply_rect(next_layout.buttons[btn.index()].rect.as_array());
        }
        // Force stick base reposition on next visual sync.
        self.last_stick_origin = [-1.0, -1.0];
    }

    fn sync_visuals(&mut self) {
        if !self.layer.is_instance_valid() {
            return;
        }

        // 1. Update virtual thumbstick origin, knob deflection, and sprint halo (dirty-checked).
        let origin = self.state.stick_origin();
        if (origin[0] - self.last_stick_origin[0]).abs() > POS_EPSILON_PX
            || (origin[1] - self.last_stick_origin[1]).abs() > POS_EPSILON_PX
        {
            self.last_stick_origin = origin;
            self.stick_base.set_position(Vector2::new(
                origin[0] - STICK_BASE_RADIUS_PX,
                origin[1] - STICK_BASE_RADIUS_PX,
            ));
        }

        let stick_active = self.state.is_stick_active();
        if stick_active != self.last_stick_active {
            self.last_stick_active = stick_active;
            self.stick_base.set_modulate(Color::from_rgba(
                1.0,
                1.0,
                1.0,
                if stick_active {
                    STICK_ACTIVE_ALPHA
                } else {
                    STICK_IDLE_ALPHA
                },
            ));
        }

        let knob_off = self.state.stick_knob_offset();
        if (knob_off[0] - self.last_stick_knob[0]).abs() > POS_EPSILON_PX
            || (knob_off[1] - self.last_stick_knob[1]).abs() > POS_EPSILON_PX
        {
            self.last_stick_knob = knob_off;
            let knob_half = STICK_KNOB_RADIUS_PX + STICK_KNOB_PAD_PX as f32;
            self.stick_knob.set_position(Vector2::new(
                STICK_BASE_RADIUS_PX + knob_off[0] - knob_half,
                STICK_BASE_RADIUS_PX + knob_off[1] - knob_half,
            ));
        }

        let sprint_active = self.state.is_sprint_active();
        let stick_sprint_vis = stick_active && sprint_active;
        if stick_sprint_vis != self.last_stick_sprint_visual {
            self.last_stick_sprint_visual = stick_sprint_vis;
            self.stick_sprint_ring.set_visible(stick_sprint_vis);
            let tex = if stick_sprint_vis {
                self.stick_knob_sprint_tex.as_ref()
            } else {
                self.stick_knob_idle_tex.as_ref()
            };
            if let Some(t) = tex {
                self.stick_knob.set_texture(t);
            }
        }

        // 2. Update Sprint button active/locked golden tint & label.
        if sprint_active != self.last_sprint_btn_active {
            self.last_sprint_btn_active = sprint_active;
            let tex = if sprint_active {
                self.sprint_dome_active_tex.as_ref()
            } else {
                self.sprint_dome_idle_tex.as_ref()
            };
            if let ButtonVisualKind::Circle { dome, .. } =
                &mut self.buttons[TouchButtonId::Sprint.index()].visual
                && let Some(t) = tex
            {
                dome.set_texture(t);
            }
        }

        // 3. Update Ragdoll contextual label ("GET UP" while flopping, "FLOP" while upright).
        if self.ctx.is_ragdoll != self.last_ragdoll_label_active {
            self.last_ragdoll_label_active = self.ctx.is_ragdoll;
            let ragdoll_text = if self.ctx.is_ragdoll { "UP" } else { "FLOP" };
            self.buttons[TouchButtonId::Ragdoll.index()].set_label_text(ragdoll_text);
        }

        // 4. Update visibility and pressed tactile bounce for all 17 buttons (dirty-checked).
        for btn in TouchButtonId::ALL {
            let slot = &mut self.buttons[btn.index()];
            let btn_visible = btn.is_visible_for_context(self.ctx);
            slot.set_visible(btn_visible);
            let pressed = self.state.is_button_held(btn)
                || (btn == TouchButtonId::Sprint && self.state.is_sprint_locked());
            slot.set_pressed(pressed);
        }
    }
}

impl Drop for TouchControlsOverlay {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn read_safe_area_insets(viewport_w_px: f32, viewport_h_px: f32) -> SafeAreaInsets {
    let display = DisplayServer::singleton();
    let safe = display.get_display_safe_area();
    let win = display.window_get_size();
    SafeAreaInsets::from_display_rects(
        [
            safe.position.x as f32,
            safe.position.y as f32,
            safe.size.x as f32,
            safe.size.y as f32,
        ],
        [win.x as f32, win.y as f32],
        [viewport_w_px, viewport_h_px],
    )
}

fn palette_to_puffy(palette: TouchButtonPalette) -> PuffyPalette {
    match palette {
        TouchButtonPalette::Lime => PALETTE_LIME,
        TouchButtonPalette::Orange => PALETTE_ORANGE,
        TouchButtonPalette::Berry => PALETTE_BERRY,
        TouchButtonPalette::Gold => PALETTE_GOLD,
        TouchButtonPalette::Teal => PALETTE_TEAL,
        TouchButtonPalette::Purple => PALETTE_PURPLE,
        TouchButtonPalette::Combo => PALETTE_COMBO,
        TouchButtonPalette::Cream => PALETTE_CREAM,
    }
}

fn button_sticker_icon(btn: TouchButtonId) -> StickerIcon {
    match btn {
        TouchButtonId::Jump => StickerIcon::AbilityJump,
        TouchButtonId::Interact => StickerIcon::AbilityBite,
        TouchButtonId::Attack => StickerIcon::AbilityAttack,
        TouchButtonId::Ability => StickerIcon::Sparkle,
        TouchButtonId::Crouch => StickerIcon::AbilityCrouch,
        TouchButtonId::Ragdoll => StickerIcon::AbilityRagdoll,
        TouchButtonId::Dook => StickerIcon::DookNote,
        TouchButtonId::Sprint => StickerIcon::SprintBolt,
        TouchButtonId::CycleAbility => StickerIcon::CycleArrows,
        TouchButtonId::DetonateSplatiens => StickerIcon::BombDetonate,
        TouchButtonId::CancelEvent => StickerIcon::CancelCross,
        TouchButtonId::Pause => StickerIcon::MenuPause,
        TouchButtonId::CameraZoom => StickerIcon::CameraLens,
        TouchButtonId::Respawn => StickerIcon::MenuRefresh,
        TouchButtonId::Map => StickerIcon::PawMapPin,
        TouchButtonId::Wardrobe => StickerIcon::SlotHead,
        TouchButtonId::Journal => StickerIcon::Checklist,
    }
}

fn add_stick_directional_pips(base: &mut Gd<Panel>, radius_px: f32) {
    let pip_style: Gd<StyleBox> = make_box_style(
        rgba(MILKY_TRAY_RGB, 0.72),
        rgba(WARM_SHADOW_RGB, 0.25),
        BORDER_STANDARD_PX / 2,
        4,
        0.0,
    )
    .upcast();
    let offset = radius_px - 16.0;
    let dirs = [
        (0.0, -offset),
        (0.0, offset),
        (-offset, 0.0),
        (offset, 0.0),
    ];
    for (dx, dy) in dirs {
        let pip = make_styled_panel(
            Vector2::new(radius_px + dx - 4.0, radius_px + dy - 4.0),
            Vector2::new(8.0, 8.0),
            &pip_style,
        );
        base.add_child(&pip);
    }
}

fn build_touch_button(
    parent: &mut Gd<Control>,
    btn: TouchButtonId,
    rect: [f32; 4],
) -> TouchButtonNodes {
    let w = (rect[2] - rect[0]).max(1.0);
    let pal = palette_to_puffy(btn.palette());

    let visual = match btn.shape() {
        TouchButtonShape::Circle => {
            let mut root = Control::new_alloc();
            root.set_mouse_filter(MouseFilter::IGNORE);
            root.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, IDLE_ALPHA));

            let mut dome = TextureRect::new_alloc();
            dome.set_mouse_filter(MouseFilter::IGNORE);
            dome.set_expand_mode(ExpandMode::IGNORE_SIZE);
            dome.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
            if let Some(tex) = make_puffy_circle_texture(w.round() as u32, DOME_PAD_PX, pal) {
                dome.set_texture(&tex);
            }
            root.add_child(&dome);

            let icon = make_sticker_icon_rect(
                button_sticker_icon(btn),
                Vector2::ZERO,
                Vector2::new(28.0, 28.0),
            );
            root.add_child(&icon);

            let mut label = if btn.uses_bright_text() {
                make_bright_label(btn.label(), FONT_BADGE_PX, Color::WHITE)
            } else {
                make_bold_label(btn.label(), FONT_BADGE_PX, rgb(ESPRESSO_INK_RGB))
            };
            label.set_horizontal_alignment(HorizontalAlignment::CENTER);
            label.set_vertical_alignment(VerticalAlignment::CENTER);
            root.add_child(&label);
            parent.add_child(&root);

            ButtonVisualKind::Circle {
                root,
                dome,
                icon,
                label,
            }
        }
        TouchButtonShape::Pill => {
            let normal_style = make_puffy_stylebox(pal, PuffyShape::SlimPill, 0.0);
            let pressed_pal = if matches!(btn.palette(), TouchButtonPalette::Berry) {
                PALETTE_COMBO
            } else {
                PALETTE_GOLD
            };
            let pressed_style = make_puffy_stylebox(pressed_pal, PuffyShape::SlimPill, 0.0);

            let mut panel = make_styled_panel(
                Vector2::new(rect[0], rect[1]),
                Vector2::new(w, (rect[3] - rect[1]).max(1.0)),
                &normal_style,
            );
            panel.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, IDLE_ALPHA));

            let icon = make_sticker_icon_rect(
                button_sticker_icon(btn),
                Vector2::ZERO,
                Vector2::new(18.0, 18.0),
            );
            panel.add_child(&icon);

            let font_sz = if w < PILL_STACKED_MAX_W_PX {
                FONT_TINY_PX
            } else {
                FONT_BADGE_PX
            };
            let mut label = if btn.uses_bright_text() {
                make_bright_label(btn.label(), font_sz, Color::WHITE)
            } else {
                make_bold_label(btn.label(), font_sz, rgb(ESPRESSO_INK_RGB))
            };
            label.set_horizontal_alignment(HorizontalAlignment::CENTER);
            label.set_vertical_alignment(VerticalAlignment::CENTER);
            panel.add_child(&label);
            parent.add_child(&panel);

            ButtonVisualKind::Pill {
                panel,
                icon,
                label,
                normal_style,
                pressed_style,
            }
        }
    };

    TouchButtonNodes {
        visual,
        last_visible: true,
        last_pressed: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_17_touch_buttons_map_to_distinct_sticker_icons() {
        let mut seen = HashSet::with_capacity(TouchButtonId::COUNT);
        for btn in TouchButtonId::ALL {
            let icon = button_sticker_icon(btn);
            assert!(
                seen.insert(icon),
                "duplicate StickerIcon {icon:?} mapped for {btn:?}"
            );
        }
        assert_eq!(seen.len(), TouchButtonId::COUNT);
    }
}
