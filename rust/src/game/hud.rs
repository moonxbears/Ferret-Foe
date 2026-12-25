//! Gameplay HUD, live radar minimap, and clickable 27-landmark Master Map overlay (GDExtension bridge).
//!
//! Throttles UI updates to 12 Hz (`HUD_UPDATE_INTERVAL_SECS`), dirty-checks every label/pin state,
//! and reuses scratch `String` buffers so steady-state updates perform zero heap allocations.

use crate::game::manager::ChaosManager;
use crate::player::gear::{GearKind, GearLoadout};
use crate::world::island_map::{District, IslandMap, WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use godot::builtin::PackedByteArray;
use godot::classes::control::LayoutPreset;
use godot::classes::image::Format as ImageFormat;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, Image, ImageTexture, Label, Node, Panel,
    StyleBoxFlat, TextureRect,
};
use godot::prelude::*;
use std::fmt::{Arguments, Write as _};

pub const MAP_IMG_W: u32 = 800;
pub const MAP_IMG_H: u32 = 440;

/// Minimum seconds between throttled HUD refreshes (`12 Hz`, inside `10-15 Hz` target).
pub const HUD_UPDATE_INTERVAL_SECS: f32 = 1.0 / 12.0;

const MINI_MAP_W_PX: f32 = 212.0;
const MINI_MAP_H_PX: f32 = 122.0;
const MINI_PIN_OFFSET_X_PX: f32 = 6.0 - 4.0;
const MINI_PIN_OFFSET_Y_PX: f32 = 6.0 - 4.0;
const MAP_ORIGIN_X_PX: f32 = 50.0;
const MAP_ORIGIN_Y_PX: f32 = 48.0;
const MAP_PIN_HALF_PX: f32 = 6.0;
const PIN_QUANT_SCALE: f32 = 4.0;
const PIN_STATE_UNSET: u8 = u8::MAX;
const PIN_STATE_UNDISCOVERED: u8 = 0;
const PIN_STATE_DISCOVERED: u8 = 1;
const PIN_STATE_HOARDED: u8 = 2;

pub struct HudController {
    pub layer: Gd<CanvasLayer>,
    score_label: Gd<Label>,
    combo_label: Gd<Label>,
    feed_label: Gd<Label>,
    district_label: Gd<Label>,
    landmark_label: Gd<Label>,
    toast_panel: Gd<Panel>,
    toast_title: Gd<Label>,
    toast_sub: Gd<Label>,
    goals_label: Gd<Label>,
    gear_label: Gd<Label>,
    prompt_panel: Gd<Panel>,
    prompt_label: Gd<Label>,
    pub map_overlay: Gd<Control>,
    map_player_pin: Gd<ColorRect>,
    map_buttons: Vec<(LandmarkId, Gd<Button>)>,
    pub map_visible: bool,
    pub mini_player_pin: Gd<ColorRect>,
    hud_accum_secs: f32,
    force_dirty: bool,
    last_score: Option<u64>,
    last_combo: Option<(u64, i32)>,
    last_district: Option<District>,
    last_landmark: Option<LandmarkId>,
    last_toast_visible: bool,
    last_goals_key: Option<(LandmarkId, u32, usize, u32, usize, u32)>,
    last_gear_mask: Option<u32>,
    last_prompt_visible: bool,
    last_pin_uv_q: Option<(i32, i32)>,
    last_map_pin_states: [u8; LandmarkId::COUNT],
    score_buf: String,
    combo_buf: String,
    feed_buf: String,
    last_feed_buf: String,
    toast_title_buf: String,
    toast_sub_buf: String,
    goals_buf: String,
    gear_buf: String,
    prompt_buf: String,
    pin_buf: String,
}

fn write_fmt(buf: &mut String, args: Arguments<'_>) {
    if buf.write_fmt(args).is_err() {
        debug_assert!(false, "formatting into an in-memory String cannot fail");
    }
}

fn make_pill_style(bg: Color, border: Color, radius: i32) -> Gd<StyleBoxFlat> {
    let mut sb = StyleBoxFlat::new_gd();
    sb.set_bg_color(bg);
    sb.set_border_color(border);
    sb.set_border_width_all(2);
    sb.set_corner_radius_all(radius);
    sb.set_content_margin_all(10.0);
    sb
}

fn make_label(text: &str, font_size: i32, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", font_size);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_shadow_color", Color::from_rgba(0.0, 0.0, 0.0, 0.55));
    l.add_theme_constant_override("shadow_offset_x", 1);
    l.add_theme_constant_override("shadow_offset_y", 2);
    l
}

impl HudController {
    pub fn new(parent: &mut Gd<Node>, map: &IslandMap) -> Result<Self, String> {
        // Pre-render high-clarity 800x440 Master Island Map texture directly from IslandMap.
        let rgba = map.render_master_map_rgba(MAP_IMG_W, MAP_IMG_H);
        let img = Image::create_from_data(
            MAP_IMG_W as i32,
            MAP_IMG_H as i32,
            false,
            ImageFormat::RGBA8,
            &PackedByteArray::from(rgba.as_slice()),
        )
        .ok_or_else(|| "Failed to create master map Image from RGBA bytes".to_string())?;
        let map_tex = ImageTexture::create_from_image(&img)
            .ok_or_else(|| "Failed to create master map ImageTexture".to_string())?;

        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("HudLayer");
        parent.add_child(&layer);

        // === TOP-LEFT: Chaos Score, Combo & Stunt Feed ===
        let mut score_panel = Panel::new_alloc();
        score_panel.set_position(Vector2::new(16.0, 14.0));
        score_panel.set_size(Vector2::new(270.0, 86.0));
        score_panel.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgba(0.08, 0.14, 0.22, 0.78),
                Color::from_rgba(0.98, 0.78, 0.24, 0.92),
                12,
            ),
        );
        let score_label = make_label("CHAOS: 0", 26, Color::from_rgb(1.0, 0.90, 0.36));
        let mut sl = score_label.clone();
        sl.set_position(Vector2::new(14.0, 8.0));
        score_panel.add_child(&sl);

        let combo_label = make_label("COMBO x1.0", 16, Color::from_rgb(0.98, 0.56, 0.24));
        let mut cl = combo_label.clone();
        cl.set_position(Vector2::new(14.0, 44.0));
        score_panel.add_child(&cl);
        layer.add_child(&score_panel);

        let feed_label = make_label("", 15, Color::from_rgb(1.0, 0.96, 0.80));
        let mut fl = feed_label.clone();
        fl.set_position(Vector2::new(20.0, 108.0));
        layer.add_child(&fl);

        // === TOP-CENTER: District & Landmark Banner ===
        let mut loc_panel = Panel::new_alloc();
        loc_panel.set_position(Vector2::new(430.0, 14.0));
        loc_panel.set_size(Vector2::new(420.0, 62.0));
        loc_panel.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgba(0.08, 0.14, 0.22, 0.76),
                Color::from_rgba(0.45, 0.82, 0.96, 0.88),
                12,
            ),
        );
        let district_label = make_label("RURAL (T2)", 14, Color::from_rgb(0.56, 0.90, 1.0));
        let mut dl = district_label.clone();
        dl.set_position(Vector2::new(14.0, 6.0));
        loc_panel.add_child(&dl);

        let landmark_label = make_label("Apple Orchard & Farm Market", 19, Color::WHITE);
        let mut ll = landmark_label.clone();
        ll.set_position(Vector2::new(14.0, 26.0));
        loc_panel.add_child(&ll);
        layer.add_child(&loc_panel);

        // === Celebration Toast ===
        let mut toast_panel = Panel::new_alloc();
        toast_panel.set_position(Vector2::new(390.0, 88.0));
        toast_panel.set_size(Vector2::new(500.0, 68.0));
        toast_panel.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgba(0.18, 0.10, 0.04, 0.88),
                Color::from_rgb(1.0, 0.80, 0.22),
                14,
            ),
        );
        toast_panel.set_visible(false);
        let toast_title = make_label("", 18, Color::from_rgb(1.0, 0.88, 0.28));
        let mut tt = toast_title.clone();
        tt.set_position(Vector2::new(14.0, 8.0));
        toast_panel.add_child(&tt);
        let toast_sub = make_label("", 14, Color::from_rgb(0.96, 0.95, 0.90));
        let mut ts = toast_sub.clone();
        ts.set_position(Vector2::new(14.0, 34.0));
        toast_panel.add_child(&ts);
        layer.add_child(&toast_panel);

        // === TOP-RIGHT: Live Radar Minimap + Mischief Goals ===
        let mut mini_frame = Panel::new_alloc();
        mini_frame.set_position(Vector2::new(1038.0, 14.0));
        mini_frame.set_size(Vector2::new(224.0, 134.0));
        mini_frame.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgba(0.08, 0.14, 0.22, 0.82),
                Color::from_rgba(0.98, 0.84, 0.36, 0.90),
                10,
            ),
        );
        let mut mini_tex = TextureRect::new_alloc();
        mini_tex.set_texture(&map_tex);
        mini_tex.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
        mini_tex.set_position(Vector2::new(6.0, 6.0));
        mini_tex.set_size(Vector2::new(212.0, 122.0));
        mini_frame.add_child(&mini_tex);

        let mut mini_player_pin = ColorRect::new_alloc();
        mini_player_pin.set_color(Color::from_rgb(1.0, 0.18, 0.16));
        mini_player_pin.set_size(Vector2::new(8.0, 8.0));
        mini_frame.add_child(&mini_player_pin);
        layer.add_child(&mini_frame);

        let mut goals_panel = Panel::new_alloc();
        goals_panel.set_position(Vector2::new(956.0, 156.0));
        goals_panel.set_size(Vector2::new(306.0, 122.0));
        goals_panel.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgba(0.08, 0.14, 0.22, 0.80),
                Color::from_rgba(0.56, 0.82, 0.94, 0.75),
                10,
            ),
        );
        let goals_label = make_label("GOALS...", 12, Color::from_rgb(0.96, 0.96, 0.92));
        let mut gl = goals_label.clone();
        gl.set_position(Vector2::new(10.0, 8.0));
        gl.set_size(Vector2::new(286.0, 106.0));
        gl.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        goals_panel.add_child(&gl);
        layer.add_child(&goals_panel);

        // === BOTTOM-CENTER: Prompt Pill & Gear Bar ===
        let mut prompt_panel = Panel::new_alloc();
        prompt_panel.set_position(Vector2::new(470.0, 616.0));
        prompt_panel.set_size(Vector2::new(340.0, 40.0));
        prompt_panel.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgba(0.14, 0.08, 0.02, 0.88),
                Color::from_rgb(1.0, 0.78, 0.24),
                12,
            ),
        );
        prompt_panel.set_visible(false);
        let prompt_label = make_label("[E] Interact", 15, Color::from_rgb(1.0, 0.92, 0.45));
        let mut pl = prompt_label.clone();
        pl.set_position(Vector2::new(16.0, 8.0));
        prompt_panel.add_child(&pl);
        layer.add_child(&prompt_panel);

        let mut gear_panel = Panel::new_alloc();
        gear_panel.set_position(Vector2::new(560.0, 668.0));
        gear_panel.set_size(Vector2::new(704.0, 38.0));
        gear_panel.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgba(0.08, 0.14, 0.22, 0.84),
                Color::from_rgba(0.75, 0.85, 0.95, 0.65),
                10,
            ),
        );
        let gear_label = make_label("", 12, Color::WHITE);
        let mut grl = gear_label.clone();
        grl.set_position(Vector2::new(14.0, 10.0));
        gear_panel.add_child(&grl);
        layer.add_child(&gear_panel);

        // === BOTTOM-LEFT: Controls Keybind Hint ===
        let mut ctrl_panel = Panel::new_alloc();
        ctrl_panel.set_position(Vector2::new(14.0, 660.0));
        ctrl_panel.set_size(Vector2::new(530.0, 46.0));
        ctrl_panel.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgba(0.08, 0.14, 0.22, 0.78),
                Color::from_rgba(0.65, 0.78, 0.90, 0.55),
                10,
            ),
        );
        let controls_label = make_label(
            "WASD Move | Space Jump/Jetpack | C Vent Crouch\nE Bite/Ride/Use | F Ladle Smack | G Dook! | Q Ragdoll | M Map",
            12,
            Color::from_rgba(1.0, 1.0, 1.0, 0.95),
        );
        let mut ctrl = controls_label.clone();
        ctrl.set_position(Vector2::new(12.0, 6.0));
        ctrl_panel.add_child(&ctrl);
        layer.add_child(&ctrl_panel);

        // === FULLSCREEN INTERACTIVE MASTER MAP OVERLAY ([M]) ===
        let mut map_overlay = Control::new_alloc();
        map_overlay.set_name("MasterMapOverlay");
        map_overlay.set_anchors_preset(LayoutPreset::FULL_RECT);
        map_overlay.set_visible(false);

        let mut dim = ColorRect::new_alloc();
        dim.set_color(Color::from_rgba(0.04, 0.08, 0.14, 0.92));
        dim.set_anchors_preset(LayoutPreset::FULL_RECT);
        map_overlay.add_child(&dim);

        let mut map_card = Panel::new_alloc();
        map_card.set_position(Vector2::new(190.0, 74.0));
        map_card.set_size(Vector2::new(900.0, 570.0));
        map_card.add_theme_stylebox_override(
            "panel",
            &make_pill_style(
                Color::from_rgb(0.95, 0.92, 0.84),
                Color::from_rgb(0.32, 0.24, 0.16),
                16,
            ),
        );

        let mut title = make_label(
            "FRIZZY FOE  •  4.0 × 2.2 km MASTER ISLAND MAP  (Click any Landmark to Fast-Travel!)",
            17,
            Color::from_rgb(0.18, 0.14, 0.10),
        );
        title.set_position(Vector2::new(24.0, 14.0));
        map_card.add_child(&title);

        let mut tex_rect = TextureRect::new_alloc();
        tex_rect.set_texture(&map_tex);
        tex_rect.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
        let map_origin = Vector2::new(50.0, 48.0);
        tex_rect.set_position(map_origin);
        tex_rect.set_size(Vector2::new(MAP_IMG_W as f32, MAP_IMG_H as f32));
        map_card.add_child(&tex_rect);

        // 27 Compact Non-Overlapping Clickable Landmark Pins!
        let mut pin_style = make_pill_style(
            Color::from_rgba(0.10, 0.16, 0.26, 0.92),
            Color::from_rgb(1.0, 0.84, 0.28),
            5,
        );
        pin_style.set_content_margin_all(2.0);
        pin_style.set_border_width_all(1);

        let mut map_buttons = Vec::with_capacity(LANDMARKS.len());
        for spec in LANDMARKS.iter() {
            let u = (spec.x + WORLD_HALF_W) / WORLD_W;
            let v = (spec.z + WORLD_HALF_D) / WORLD_D;
            let mut bx = map_origin.x + u * MAP_IMG_W as f32;
            let mut by = map_origin.y + v * MAP_IMG_H as f32;
            // Fine visual offsets so tightly clustered urban/suburban pins stay 100% readable!
            let (ox, oy) = match spec.id {
                LandmarkId::WaterTower => (0.0, -18.0),
                LandmarkId::CulDeSacsPools => (22.0, 8.0),
                LandmarkId::HeritageAmphitheater => (-24.0, 6.0),
                LandmarkId::AppleOrchardMarket => (-12.0, -10.0),
                LandmarkId::CityArtMuseum => (-50.0, 12.0),
                LandmarkId::FountainSquare => (10.0, -16.0),
                LandmarkId::Aquarium => (6.0, 6.0),
                LandmarkId::CarnivalPier => (22.0, 14.0),
                LandmarkId::ClockTowerPlaza => (-28.0, 8.0),
                LandmarkId::BoardwalkMarina => (42.0, 12.0),
                LandmarkId::SeafoodMarket => (-14.0, 18.0),
                LandmarkId::CoveredBridge => (16.0, -12.0),
                LandmarkId::RiverKayakPicnic => (-22.0, 16.0),
                _ => (0.0, 0.0),
            };
            bx += ox;
            by += oy;

            let mut btn = Button::new_alloc();
            btn.set_text(spec.short_name);
            btn.set_position(Vector2::new(bx - 30.0, by - 9.0));
            btn.set_size(Vector2::new(60.0, 18.0));
            btn.set_custom_minimum_size(Vector2::new(0.0, 0.0));
            btn.add_theme_font_size_override("font_size", 8);
            btn.add_theme_stylebox_override("normal", &pin_style);
            map_card.add_child(&btn);
            map_buttons.push((spec.id, btn));
        }

        // Player live pin on Master Map
        let mut map_player_pin = ColorRect::new_alloc();
        map_player_pin.set_color(Color::from_rgb(1.0, 0.14, 0.14));
        map_player_pin.set_size(Vector2::new(12.0, 12.0));
        map_card.add_child(&map_player_pin);

        // Color-coded district legend footer
        let mut lx = 50.0_f32;
        for d in [
            District::Frontier,
            District::Rural,
            District::Rurban,
            District::Suburban,
            District::PeriUrban,
            District::Urban,
            District::Megalopolis,
        ] {
            let c = d.map_color();
            let mut sw = ColorRect::new_alloc();
            sw.set_color(Color::from_rgb(c[0], c[1], c[2]));
            sw.set_position(Vector2::new(lx, 502.0));
            sw.set_size(Vector2::new(14.0, 14.0));
            map_card.add_child(&sw);

            let mut lbl = make_label(d.short_label(), 12, Color::from_rgb(0.18, 0.14, 0.10));
            lbl.set_position(Vector2::new(lx + 18.0, 499.0));
            map_card.add_child(&lbl);
            lx += 116.0;
        }

        let mut close_hint = make_label("Press [M] or [Esc] to return to chaos!", 13, Color::from_rgb(0.32, 0.22, 0.16));
        close_hint.set_position(Vector2::new(320.0, 532.0));
        map_card.add_child(&close_hint);

        map_overlay.add_child(&map_card);
        layer.add_child(&map_overlay);

        Ok(Self {
            layer,
            score_label,
            combo_label,
            feed_label,
            district_label,
            landmark_label,
            toast_panel,
            toast_title,
            toast_sub,
            goals_label,
            gear_label,
            prompt_panel,
            prompt_label,
            map_overlay,
            map_player_pin,
            map_buttons,
            map_visible: false,
            mini_player_pin,
            hud_accum_secs: 0.0,
            force_dirty: true,
            last_score: None,
            last_combo: None,
            last_district: None,
            last_landmark: None,
            last_toast_visible: false,
            last_goals_key: None,
            last_gear_mask: None,
            last_prompt_visible: false,
            last_pin_uv_q: None,
            last_map_pin_states: [PIN_STATE_UNSET; LandmarkId::COUNT],
            score_buf: String::with_capacity(32),
            combo_buf: String::with_capacity(48),
            feed_buf: String::with_capacity(256),
            last_feed_buf: String::with_capacity(256),
            toast_title_buf: String::with_capacity(96),
            toast_sub_buf: String::with_capacity(160),
            goals_buf: String::with_capacity(256),
            gear_buf: String::with_capacity(128),
            prompt_buf: String::with_capacity(96),
            pin_buf: String::with_capacity(48),
        })
    }

    pub fn set_map_visible(&mut self, visible: bool) {
        if self.map_visible != visible {
            self.map_visible = visible;
            self.map_overlay.set_visible(visible);
            if visible {
                self.force_dirty = true;
            }
        }
    }

    /// Marks HUD state dirty so the next `update()` refreshes immediately without waiting for the 12 Hz tick.
    pub fn mark_dirty(&mut self) {
        self.force_dirty = true;
    }

    /// Poll if any landmark pin button on the interactive master map was clicked.
    pub fn poll_map_click(&self) -> Option<LandmarkId> {
        if !self.map_visible {
            return None;
        }
        for &(id, ref btn) in &self.map_buttons {
            if btn.is_pressed() {
                return Some(id);
            }
        }
        None
    }

    /// Refreshes HUD widgets at `12 Hz` (`HUD_UPDATE_INTERVAL_SECS`), or immediately if marked dirty.
    pub fn update(
        &mut self,
        chaos: &ChaosManager,
        gear: &GearLoadout,
        district: District,
        nearest_lm: LandmarkId,
        player_pos: Vector3,
        prompt: Option<&str>,
        dt_secs: f32,
    ) {
        self.hud_accum_secs += dt_secs.max(0.0);
        if !self.force_dirty && self.hud_accum_secs < HUD_UPDATE_INTERVAL_SECS {
            return;
        }
        self.refresh_dirty(chaos, gear, district, nearest_lm, player_pos, prompt);
    }

    /// Immediately runs a dirty-checked HUD refresh and resets the throttle accumulator.
    pub fn force_refresh(
        &mut self,
        chaos: &ChaosManager,
        gear: &GearLoadout,
        district: District,
        nearest_lm: LandmarkId,
        player_pos: Vector3,
        prompt: Option<&str>,
    ) {
        self.refresh_dirty(chaos, gear, district, nearest_lm, player_pos, prompt);
    }

    fn refresh_dirty(
        &mut self,
        chaos: &ChaosManager,
        gear: &GearLoadout,
        district: District,
        nearest_lm: LandmarkId,
        player_pos: Vector3,
        prompt: Option<&str>,
    ) {
        self.hud_accum_secs = 0.0;
        self.force_dirty = false;

        if self.last_score != Some(chaos.total_score) {
            self.last_score = Some(chaos.total_score);
            self.score_buf.clear();
            write_fmt(&mut self.score_buf, format_args!("CHAOS: {}", chaos.total_score));
            self.score_label.set_text(&self.score_buf);
        }

        let combo_key = if chaos.combo_points > 0 {
            (chaos.combo_points, (chaos.combo_mult * 10.0).round() as i32)
        } else {
            (0, 0)
        };
        if self.last_combo != Some(combo_key) {
            self.last_combo = Some(combo_key);
            if chaos.combo_points > 0 {
                self.combo_buf.clear();
                write_fmt(
                    &mut self.combo_buf,
                    format_args!("COMBO x{:.1}  (+{})", chaos.combo_mult, chaos.combo_points),
                );
                self.combo_label.set_text(&self.combo_buf);
            } else {
                self.combo_label.set_text("COMBO READY");
            }
        }

        self.feed_buf.clear();
        for (idx, entry) in chaos.stunt_feed.iter().rev().enumerate() {
            if idx > 0 {
                self.feed_buf.push('\n');
            }
            write_fmt(
                &mut self.feed_buf,
                format_args!("+{}  {}", entry.points, entry.label),
            );
        }
        if self.feed_buf != self.last_feed_buf {
            self.feed_label.set_text(&self.feed_buf);
            self.last_feed_buf.clear();
            self.last_feed_buf.push_str(&self.feed_buf);
        }

        let spec = nearest_lm.spec();
        if self.last_district != Some(district) {
            self.last_district = Some(district);
            self.district_label.set_text(district.name());
        }
        if self.last_landmark != Some(nearest_lm) {
            self.last_landmark = Some(nearest_lm);
            self.landmark_label.set_text(spec.name);
        }

        if let Some(t) = &chaos.toast {
            if !self.last_toast_visible {
                self.last_toast_visible = true;
                self.toast_panel.set_visible(true);
            }
            if self.toast_title_buf != t.title {
                self.toast_title_buf.clear();
                self.toast_title_buf.push_str(&t.title);
                self.toast_title.set_text(&self.toast_title_buf);
            }
            if self.toast_sub_buf != t.subtitle {
                self.toast_sub_buf.clear();
                self.toast_sub_buf.push_str(&t.subtitle);
                self.toast_sub.set_text(&self.toast_sub_buf);
            }
        } else if self.last_toast_visible {
            self.last_toast_visible = false;
            self.toast_panel.set_visible(false);
        }

        let q_prog = chaos.quest_progress[nearest_lm as usize];
        let dens_filled = chaos.dens_filled_count();
        let discovered = chaos.discovered_count();
        let goals_key = (
            nearest_lm,
            q_prog,
            dens_filled,
            chaos.total_hoarded,
            discovered,
            chaos.total_ragdolls,
        );
        if self.last_goals_key != Some(goals_key) {
            self.last_goals_key = Some(goals_key);
            self.goals_buf.clear();
            write_fmt(
                &mut self.goals_buf,
                format_args!(
                    "ZONE: {} ({}/{})\nHOARD DENS: {}/27  (Total: {})\nDISCOVERED: {}/27  |  RAGDOLLS: {}\nTIP: {}",
                    spec.quest_title,
                    q_prog,
                    spec.quest_target,
                    dens_filled,
                    chaos.total_hoarded,
                    discovered,
                    chaos.total_ragdolls,
                    spec.gag_label,
                ),
            );
            self.goals_label.set_text(&self.goals_buf);
        }

        let mut gear_mask = 0u32;
        for (idx, &k) in GearKind::ALL.iter().enumerate() {
            if gear.is_equipped(k) {
                gear_mask |= 1u32 << idx;
            }
        }
        if self.last_gear_mask != Some(gear_mask) {
            self.last_gear_mask = Some(gear_mask);
            self.gear_buf.clear();
            for (idx, &k) in GearKind::ALL.iter().enumerate() {
                if idx > 0 {
                    self.gear_buf.push(' ');
                }
                if (gear_mask & (1u32 << idx)) != 0 {
                    write_fmt(&mut self.gear_buf, format_args!("[{}*]", k.short_key_label()));
                } else {
                    write_fmt(&mut self.gear_buf, format_args!(" {} ", k.short_key_label()));
                }
            }
            self.gear_label.set_text(&self.gear_buf);
        }

        if let Some(p) = prompt {
            if !self.last_prompt_visible {
                self.last_prompt_visible = true;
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

        // Update live minimap & master map player pin only when moved past 0.25 px on the big map.
        let u = ((player_pos.x + WORLD_HALF_W) / WORLD_W).clamp(0.0, 1.0);
        let v = ((player_pos.z + WORLD_HALF_D) / WORLD_D).clamp(0.0, 1.0);
        let uv_q = (
            (u * MAP_IMG_W as f32 * PIN_QUANT_SCALE).round() as i32,
            (v * MAP_IMG_H as f32 * PIN_QUANT_SCALE).round() as i32,
        );
        if self.last_pin_uv_q != Some(uv_q) {
            self.last_pin_uv_q = Some(uv_q);
            self.mini_player_pin.set_position(Vector2::new(
                MINI_PIN_OFFSET_X_PX + u * MINI_MAP_W_PX,
                MINI_PIN_OFFSET_Y_PX + v * MINI_MAP_H_PX,
            ));
            self.map_player_pin.set_position(Vector2::new(
                MAP_ORIGIN_X_PX + u * MAP_IMG_W as f32 - MAP_PIN_HALF_PX,
                MAP_ORIGIN_Y_PX + v * MAP_IMG_H as f32 - MAP_PIN_HALF_PX,
            ));
        }

        // Update checkmark badges on discovered/hoarded pins while map is open.
        if self.map_visible {
            for (id, btn) in &mut self.map_buttons {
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
                    let prefix = match state {
                        PIN_STATE_HOARDED => "★ ",
                        PIN_STATE_DISCOVERED => "✓ ",
                        _ => "",
                    };
                    self.pin_buf.push_str(prefix);
                    self.pin_buf.push_str(s.short_name);
                    btn.set_text(&self.pin_buf);
                }
            }
        }
    }
}
