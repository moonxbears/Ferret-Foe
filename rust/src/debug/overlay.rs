//! In-game `F3` telemetry overlay and live `196x54` sparkline dashboard (GDExtension bridge).
//!
//! Renders on a dedicated `CanvasLayer` (`layer = 50`) using `MouseFilter::IGNORE` so gameplay
//! look/click input passes straight through. Layout is sized for the `1280x720` base viewport with
//! zero overlap against `HudController` panels and leaves the center viewport unobstructed.
//! All `10 Hz` text formatting and RGBA sparkline rasterization reuse pre-allocated buffers
//! (zero per-frame heap allocations, panic-free FFI handling).

use crate::debug::metrics::{
    BottleneckKind, BottleneckReport, BottleneckSeverity, FRAME_BUDGET_MS, FrameSample,
    HALF_FRAME_BUDGET_MS, MetricStats, PerfHistory, TELEMETRY_HISTORY_CAP, bytes_to_mib,
};
use crate::game::ui_theme::{
    BORDER_STANDARD_PX, CARD_INNER_RGB, CARD_SURFACE_RGB, CARAMEL_BORDER_RGB, COCOA_MUTED_RGB,
    CYAN_RGB, DANGER_BG_RGB, DANGER_RGB, DEBUG_PANEL_ALPHA, EMERALD_BG_RGB,
    EMERALD_RGB, ESPRESSO_INK_RGB, FONT_BADGE_PX, FONT_CAPTION_PX, GOLD_INK_RGB, GOLD_RGB,
    GPU_MAGENTA_RGB, LIME_INK_RGB, RADIUS_CARD_PX, RADIUS_HUD_SM_PX, RADIUS_MODAL_PX,
    TEAL_INK_RGB, UiAnchor, WARN_BG_RGB, WARN_RGB, make_bold_label, make_box_style,
    make_cartouche_style, make_label, rgb, rgba, rgba8, set_anchored_rect,
};
use godot::builtin::{PackedByteArray, Vector2};
use godot::classes::canvas_item::TextureFilter;
use godot::classes::control::MouseFilter;
use godot::classes::image::Format as ImageFormat;
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::ExpandMode;
use godot::classes::{
    CanvasLayer, Image, ImageTexture, Label, Node, Panel, StyleBoxFlat, TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment, godot_error};
use godot::obj::NewAlloc as _;
use godot::prelude::Gd;
use std::fmt::{self, Write as _};

/// High canvas layer so telemetry remains visible above gameplay HUD and master map.
const OVERLAY_LAYER_INDEX: i32 = 50;

/// Pixel width of the live timing sparkline texture.
const SPARKLINE_W_PX: usize = 196;

/// Pixel height of the live timing sparkline texture.
const SPARKLINE_H_PX: usize = 54;

/// Byte length of the RGBA8 sparkline buffer (`196 * 54 * 4`).
const SPARKLINE_RGBA_BYTES: usize = SPARKLINE_W_PX * SPARKLINE_H_PX * 4;

/// Top of the sparkline Y axis in milliseconds (two 60 FPS frames).
const SPARKLINE_MAX_MS: f32 = 33.34;

/// Faint horizontal reference gridline in milliseconds.
const SPARKLINE_MID_HIGH_MS: f32 = 25.0;

/// Interval between overlay text and sparkline refreshes in seconds (`10 Hz`).
const OVERLAY_UPDATE_INTERVAL_SECS: f64 = 0.10;

/// Pre-allocated scratch string capacity for label formatting.
const FMT_BUF_CAPACITY_BYTES: usize = 512;

/// Non-overlapping compact pill rectangle (`1280x720`, docked below multiplayer badge, above gadget dock).
const COMPACT_POS_X: f32 = 958.0;
const COMPACT_POS_Y: f32 = 196.0;
const COMPACT_W_PX: f32 = 310.0;
const COMPACT_H_PX: f32 = 54.0;

/// Non-overlapping full dashboard left card (below top-left cluster, above bottom-left ability cluster).
const FULL_LEFT_POS_X: f32 = 12.0;
const FULL_LEFT_POS_Y: f32 = 92.0;
const FULL_LEFT_W_PX: f32 = 304.0;
const FULL_LEFT_H_PX: f32 = 342.0;

/// Non-overlapping full dashboard right card (below multiplayer badge, above gadget status pill).
const FULL_RIGHT_POS_X: f32 = 968.0;
const FULL_RIGHT_POS_Y: f32 = 196.0;
const FULL_RIGHT_W_PX: f32 = 300.0;
const FULL_RIGHT_H_PX: f32 = 276.0;

// Internal section geometry for FULL_RIGHT card (verified non-overlapping in unit test).
const RIGHT_GPU_TITLE_Y_PX: f32 = 6.0;
const RIGHT_GPU_LABEL_Y_PX: f32 = 20.0;
const RIGHT_GPU_LABEL_H_PX: f32 = 78.0;
const RIGHT_MEM_TITLE_Y_PX: f32 = 100.0;
const RIGHT_MEM_LABEL_Y_PX: f32 = 114.0;
const RIGHT_MEM_LABEL_H_PX: f32 = 28.0;
const RIGHT_ORPHAN_Y_PX: f32 = 144.0;
const RIGHT_ORPHAN_H_PX: f32 = 14.0;
const RIGHT_WORLD_Y_PX: f32 = 160.0;
const RIGHT_WORLD_H_PX: f32 = 54.0;
const RIGHT_PHYS_TITLE_Y_PX: f32 = 218.0;
const RIGHT_PHYS_LABEL_Y_PX: f32 = 232.0;
const RIGHT_PHYS_LABEL_H_PX: f32 = 38.0;

// Sparkline RGBA8 colors derived from canonical toy-box `ui_theme` tokens.
#[inline]
fn spark_colors() -> SparkColors {
    SparkColors {
        bg: rgba8(CARD_INNER_RGB, 0.96),
        border: rgba8(CARAMEL_BORDER_RGB, 0.95),
        grid: rgba8(CARAMEL_BORDER_RGB, 0.35),
        line_16_ms: rgba8(DANGER_RGB, 0.85),
        line_8_ms: rgba8(EMERALD_RGB, 0.80),
        trace_frame: rgba8(CYAN_RGB, 1.0),
        trace_physics: rgba8(GOLD_RGB, 1.0),
        trace_gpu: rgba8(GPU_MAGENTA_RGB, 1.0),
    }
}

#[derive(Clone, Copy)]
struct SparkColors {
    bg: [u8; 4],
    border: [u8; 4],
    grid: [u8; 4],
    line_16_ms: [u8; 4],
    line_8_ms: [u8; 4],
    trace_frame: [u8; 4],
    trace_physics: [u8; 4],
    trace_gpu: [u8; 4],
}

/// Visibility state cycled by the `F3` hotkey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebugOverlayMode {
    #[default]
    Off,
    Compact,
    Full,
}

impl DebugOverlayMode {
    /// Returns the next overlay mode in the `Off -> Compact -> Full -> Off` cycle.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Compact,
            Self::Compact => Self::Full,
            Self::Full => Self::Off,
        }
    }

    /// Returns a short display label for the current overlay mode.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Compact => "COMPACT",
            Self::Full => "FULL",
        }
    }
}

struct SparklineSurface {
    image: Gd<Image>,
    texture: Gd<ImageTexture>,
    rgba: Vec<u8>,
    packed: PackedByteArray,
    scratch: [f32; TELEMETRY_HISTORY_CAP],
}

impl SparklineSurface {
    fn new() -> Option<Self> {
        let mut rgba_buf = vec![0u8; SPARKLINE_RGBA_BYTES];
        clear_sparkline_bg(&mut rgba_buf);
        let mut packed = PackedByteArray::new();
        packed.resize(SPARKLINE_RGBA_BYTES);
        packed.as_mut_slice().copy_from_slice(&rgba_buf);

        let image = Image::create_from_data(
            SPARKLINE_W_PX as i32,
            SPARKLINE_H_PX as i32,
            false,
            ImageFormat::RGBA8,
            &packed,
        )?;
        let texture = ImageTexture::create_from_image(&image)?;
        Some(Self {
            image,
            texture,
            rgba: rgba_buf,
            packed,
            scratch: [0.0; TELEMETRY_HISTORY_CAP],
        })
    }

    fn redraw(&mut self, history: &PerfHistory) {
        if !self.image.is_instance_valid() || !self.texture.is_instance_valid() {
            return;
        }
        let pal = spark_colors();
        clear_sparkline_bg(&mut self.rgba);
        plot_history_trace(&mut self.rgba, &mut self.scratch, &history.gpu_ms, pal.trace_gpu);
        plot_history_trace(
            &mut self.rgba,
            &mut self.scratch,
            &history.physics_ms,
            pal.trace_physics,
        );
        plot_history_trace(
            &mut self.rgba,
            &mut self.scratch,
            &history.frame_ms,
            pal.trace_frame,
        );

        self.packed.as_mut_slice().copy_from_slice(&self.rgba);
        self.image.set_data(
            SPARKLINE_W_PX as i32,
            SPARKLINE_H_PX as i32,
            false,
            ImageFormat::RGBA8,
            &self.packed,
        );
        self.texture.update(&self.image);
    }
}

/// High-layer `CanvasLayer` controller rendering compact and full live performance telemetry.
pub struct DebugOverlay {
    layer: Gd<CanvasLayer>,
    mode: DebugOverlayMode,
    compact_panel: Gd<Panel>,
    compact_metrics_label: Gd<Label>,
    compact_status_panel: Gd<Panel>,
    compact_status_style: Gd<StyleBoxFlat>,
    compact_status_label: Gd<Label>,
    full_left_panel: Gd<Panel>,
    full_right_panel: Gd<Panel>,
    full_header_label: Gd<Label>,
    full_cpu_label: Gd<Label>,
    full_gpu_label: Gd<Label>,
    full_mem_label: Gd<Label>,
    full_orphan_label: Gd<Label>,
    full_world_label: Gd<Label>,
    full_physics_label: Gd<Label>,
    full_verdict_panel: Gd<Panel>,
    full_verdict_style: Gd<StyleBoxFlat>,
    full_verdict_label: Gd<Label>,
    sparkline: Option<SparklineSurface>,
    update_accum_secs: f64,
    last_compact_severity: Option<BottleneckSeverity>,
    last_full_severity: Option<BottleneckSeverity>,
    last_orphan_alert: Option<bool>,
    fmt_buf: String,
}

impl DebugOverlay {
    /// Builds the `F3` telemetry overlay attached under `parent`, defaulting to [`DebugOverlayMode::Off`].
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("PerfDebugOverlayLayer");
        layer.set_physics_interpolation_mode(godot::classes::node::PhysicsInterpolationMode::OFF);
        layer.set_layer(OVERLAY_LAYER_INDEX);
        layer.set_visible(false);
        parent.add_child(&layer);

        // === COMPACT MODE PILL (docked below collectibles row, zero HUD overlap) ===
        let mut compact_panel = Panel::new_alloc();
        compact_panel.set_mouse_filter(MouseFilter::IGNORE);
        compact_panel.set_position(Vector2::new(COMPACT_POS_X, COMPACT_POS_Y));
        compact_panel.set_size(Vector2::new(COMPACT_W_PX, COMPACT_H_PX));
        compact_panel.add_theme_stylebox_override(
            "panel",
            &make_cartouche_style(
                rgba(CARD_SURFACE_RGB, DEBUG_PANEL_ALPHA),
                rgba(CARAMEL_BORDER_RGB, 0.90),
                BORDER_STANDARD_PX,
                RADIUS_HUD_SM_PX,
                10,
            ),
        );
        compact_panel.set_visible(false);

        let mut compact_metrics_label = make_label(
            "FPS -- | -- ms | Phys -- | GPU --\nDC -- | RSS --MB | Orph 0\nBldgs --/-- | Flr -- | Cache -- | Lgt --",
            FONT_BADGE_PX,
            rgb(ESPRESSO_INK_RGB),
        );
        compact_metrics_label.add_theme_constant_override("line_spacing", 1);
        compact_metrics_label.set_position(Vector2::new(8.0, 4.0));
        compact_metrics_label.set_size(Vector2::new(218.0, 46.0));
        compact_metrics_label.set_vertical_alignment(VerticalAlignment::CENTER);
        compact_panel.add_child(&compact_metrics_label);

        let (compact_status_panel, compact_status_style, mut compact_status_label) = make_status_pill(
            Vector2::new(230.0, 10.0),
            Vector2::new(72.0, 34.0),
            "BALANCED",
            FONT_BADGE_PX,
        );
        compact_status_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        compact_status_label.set_vertical_alignment(VerticalAlignment::CENTER);
        compact_panel.add_child(&compact_status_panel);
        layer.add_child(&compact_panel);

        // === FULL DASHBOARD: LEFT CARD (sparkline + CPU subsystems + verdict) ===
        let mut full_left_panel = Panel::new_alloc();
        full_left_panel.set_mouse_filter(MouseFilter::IGNORE);
        full_left_panel.set_position(Vector2::new(FULL_LEFT_POS_X, FULL_LEFT_POS_Y));
        full_left_panel.set_size(Vector2::new(FULL_LEFT_W_PX, FULL_LEFT_H_PX));
        full_left_panel.add_theme_stylebox_override(
            "panel",
            &make_cartouche_style(
                rgba(CARD_SURFACE_RGB, DEBUG_PANEL_ALPHA),
                rgba(CARAMEL_BORDER_RGB, 0.90),
                BORDER_STANDARD_PX,
                RADIUS_MODAL_PX,
                10,
            ),
        );
        full_left_panel.set_visible(false);

        let mut full_header_label = make_bold_label(
            "PERF TELEMETRY  [F3] FULL  |  [F4] Draw: Disabled",
            FONT_CAPTION_PX,
            rgb(TEAL_INK_RGB),
        );
        full_header_label.set_position(Vector2::new(10.0, 5.0));
        full_header_label.set_size(Vector2::new(284.0, 15.0));
        full_left_panel.add_child(&full_header_label);

        let sparkline = SparklineSurface::new();
        if sparkline.is_none() {
            godot_error!("DebugOverlay: failed to allocate 196x54 sparkline ImageTexture");
        }
        if let Some(surface) = &sparkline {
            let mut graph_rect = TextureRect::new_alloc();
            graph_rect.set_texture(&surface.texture);
            graph_rect.set_expand_mode(ExpandMode::IGNORE_SIZE);
            graph_rect.set_texture_filter(TextureFilter::NEAREST);
            graph_rect.set_mouse_filter(MouseFilter::IGNORE);
            graph_rect.set_position(Vector2::new(10.0, 22.0));
            graph_rect.set_size(Vector2::new(SPARKLINE_W_PX as f32, SPARKLINE_H_PX as f32));
            full_left_panel.add_child(&graph_rect);
        }

        let mut legend_label = make_label(
            "FRAME (teal)\nPHYS  (gold)\nGPU   (pink)\n16.7ms (red)\n8.3ms  (grn)",
            FONT_BADGE_PX,
            rgb(COCOA_MUTED_RGB),
        );
        legend_label.add_theme_constant_override("line_spacing", -1);
        legend_label.set_position(Vector2::new(212.0, 21.0));
        legend_label.set_size(Vector2::new(84.0, 56.0));
        full_left_panel.add_child(&legend_label);

        let mut cpu_title = make_bold_label(
            "CPU SUBSYSTEM BREAKDOWN (ms)",
            FONT_CAPTION_PX,
            rgb(GOLD_INK_RGB),
        );
        cpu_title.set_position(Vector2::new(10.0, 80.0));
        full_left_panel.add_child(&cpu_title);

        let mut full_cpu_label = make_label("", FONT_BADGE_PX, rgb(ESPRESSO_INK_RGB));
        full_cpu_label.add_theme_constant_override("line_spacing", -1);
        full_cpu_label.set_position(Vector2::new(10.0, 95.0));
        full_cpu_label.set_size(Vector2::new(284.0, 165.0));
        full_left_panel.add_child(&full_cpu_label);

        let (full_verdict_panel, full_verdict_style, full_verdict_label) = make_status_pill(
            Vector2::new(10.0, 264.0),
            Vector2::new(284.0, 68.0),
            "VERDICT: BALANCED",
            FONT_CAPTION_PX,
        );
        full_left_panel.add_child(&full_verdict_panel);
        layer.add_child(&full_left_panel);

        // === FULL DASHBOARD: RIGHT CARD (GPU + memory + streaming + Jolt 3D) ===
        let mut full_right_panel = Panel::new_alloc();
        full_right_panel.set_mouse_filter(MouseFilter::IGNORE);
        set_anchored_rect(
            &mut full_right_panel,
            [
                FULL_RIGHT_POS_X,
                FULL_RIGHT_POS_Y,
                FULL_RIGHT_POS_X + FULL_RIGHT_W_PX,
                FULL_RIGHT_POS_Y + FULL_RIGHT_H_PX,
            ],
            UiAnchor::TopRight,
        );
        full_right_panel.add_theme_stylebox_override(
            "panel",
            &make_cartouche_style(
                rgba(CARD_SURFACE_RGB, DEBUG_PANEL_ALPHA),
                rgba(CARAMEL_BORDER_RGB, 0.90),
                BORDER_STANDARD_PX,
                RADIUS_MODAL_PX,
                10,
            ),
        );
        full_right_panel.set_visible(false);

        let add_section_accent = |parent: &mut Gd<Panel>, y: f32, color: [f32; 3]| {
            let mut bar = Panel::new_alloc();
            bar.set_mouse_filter(MouseFilter::IGNORE);
            bar.set_position(Vector2::new(10.0, y + 1.0));
            bar.set_size(Vector2::new(3.0, 12.0));
            bar.add_theme_stylebox_override(
                "panel",
                &make_box_style(rgb(color), rgb(color), 0, 2, 0.0),
            );
            parent.add_child(&bar);
        };

        add_section_accent(&mut full_right_panel, RIGHT_GPU_TITLE_Y_PX, GPU_MAGENTA_RGB);
        let mut gpu_title = make_bold_label("GPU & RENDERING", FONT_CAPTION_PX, rgb(GPU_MAGENTA_RGB));
        gpu_title.set_position(Vector2::new(17.0, RIGHT_GPU_TITLE_Y_PX));
        full_right_panel.add_child(&gpu_title);

        let mut full_gpu_label = make_label("", FONT_BADGE_PX, rgb(ESPRESSO_INK_RGB));
        full_gpu_label.add_theme_constant_override("line_spacing", -1);
        full_gpu_label.set_position(Vector2::new(10.0, RIGHT_GPU_LABEL_Y_PX));
        full_gpu_label.set_size(Vector2::new(280.0, RIGHT_GPU_LABEL_H_PX));
        full_right_panel.add_child(&full_gpu_label);

        add_section_accent(&mut full_right_panel, RIGHT_MEM_TITLE_Y_PX, EMERALD_RGB);
        let mut mem_title = make_bold_label("MEMORY & STREAMING", FONT_CAPTION_PX, rgb(LIME_INK_RGB));
        mem_title.set_position(Vector2::new(17.0, RIGHT_MEM_TITLE_Y_PX));
        full_right_panel.add_child(&mem_title);

        let mut full_mem_label = make_label("", FONT_BADGE_PX, rgb(ESPRESSO_INK_RGB));
        full_mem_label.add_theme_constant_override("line_spacing", -1);
        full_mem_label.set_position(Vector2::new(10.0, RIGHT_MEM_LABEL_Y_PX));
        full_mem_label.set_size(Vector2::new(280.0, RIGHT_MEM_LABEL_H_PX));
        full_right_panel.add_child(&full_mem_label);

        let mut full_orphan_label = make_bold_label("Orphan Nodes: 0", FONT_BADGE_PX, rgb(LIME_INK_RGB));
        full_orphan_label.set_position(Vector2::new(10.0, RIGHT_ORPHAN_Y_PX));
        full_orphan_label.set_size(Vector2::new(280.0, RIGHT_ORPHAN_H_PX));
        full_right_panel.add_child(&full_orphan_label);

        let mut full_world_label = make_label("", FONT_BADGE_PX, rgb(COCOA_MUTED_RGB));
        full_world_label.add_theme_constant_override("line_spacing", -1);
        full_world_label.set_position(Vector2::new(10.0, RIGHT_WORLD_Y_PX));
        full_world_label.set_size(Vector2::new(280.0, RIGHT_WORLD_H_PX));
        full_right_panel.add_child(&full_world_label);

        add_section_accent(&mut full_right_panel, RIGHT_PHYS_TITLE_Y_PX, GOLD_RGB);
        let mut phys_title = make_bold_label("JOLT PHYSICS 3D", FONT_CAPTION_PX, rgb(GOLD_INK_RGB));
        phys_title.set_position(Vector2::new(17.0, RIGHT_PHYS_TITLE_Y_PX));
        full_right_panel.add_child(&phys_title);

        let mut full_physics_label = make_label("", FONT_BADGE_PX, rgb(ESPRESSO_INK_RGB));
        full_physics_label.add_theme_constant_override("line_spacing", -1);
        full_physics_label.set_position(Vector2::new(10.0, RIGHT_PHYS_LABEL_Y_PX));
        full_physics_label.set_size(Vector2::new(280.0, RIGHT_PHYS_LABEL_H_PX));
        full_right_panel.add_child(&full_physics_label);

        layer.add_child(&full_right_panel);

        Self {
            layer,
            mode: DebugOverlayMode::Off,
            compact_panel,
            compact_metrics_label,
            compact_status_panel,
            compact_status_style,
            compact_status_label,
            full_left_panel,
            full_right_panel,
            full_header_label,
            full_cpu_label,
            full_gpu_label,
            full_mem_label,
            full_orphan_label,
            full_world_label,
            full_physics_label,
            full_verdict_panel,
            full_verdict_style,
            full_verdict_label,
            sparkline,
            update_accum_secs: OVERLAY_UPDATE_INTERVAL_SECS,
            last_compact_severity: None,
            last_full_severity: None,
            last_orphan_alert: None,
            fmt_buf: String::with_capacity(FMT_BUF_CAPACITY_BYTES),
        }
    }

    /// Returns the active [`DebugOverlayMode`].
    pub fn mode(&self) -> DebugOverlayMode {
        self.mode
    }

    /// Switches overlay visibility mode and triggers immediate refresh on next update.
    pub fn set_mode(&mut self, mode: DebugOverlayMode) {
        self.mode = mode;
        if !self.layer.is_instance_valid() {
            return;
        }
        self.layer.set_visible(mode != DebugOverlayMode::Off);
        if self.compact_panel.is_instance_valid() {
            self.compact_panel
                .set_visible(mode == DebugOverlayMode::Compact);
        }
        let show_full = mode == DebugOverlayMode::Full;
        if self.full_left_panel.is_instance_valid() {
            self.full_left_panel.set_visible(show_full);
        }
        if self.full_right_panel.is_instance_valid() {
            self.full_right_panel.set_visible(show_full);
        }
        self.update_accum_secs = OVERLAY_UPDATE_INTERVAL_SECS;
    }

    /// Cycles `Off -> Compact -> Full -> Off` and returns the new mode.
    pub fn cycle_mode(&mut self) -> DebugOverlayMode {
        let next = self.mode.next();
        self.set_mode(next);
        next
    }

    /// Updates overlay text and `196x54` sparkline at `10 Hz`. Returns immediately when `Off`.
    pub fn update(
        &mut self,
        sample: &FrameSample,
        history: &PerfHistory,
        report: &BottleneckReport,
        debug_draw_label: &str,
        dt_secs: f64,
    ) {
        if self.mode == DebugOverlayMode::Off {
            return;
        }
        self.update_accum_secs += dt_secs.max(0.0);
        if self.update_accum_secs < OVERLAY_UPDATE_INTERVAL_SECS {
            return;
        }
        self.update_accum_secs = 0.0;
        self.refresh_active_mode(sample, history, report, debug_draw_label);
    }

    /// Immediately redraws active overlay panels and sparkline without waiting for the `10 Hz` timer.
    pub fn force_refresh(
        &mut self,
        sample: &FrameSample,
        history: &PerfHistory,
        report: &BottleneckReport,
        debug_draw_label: &str,
    ) {
        if self.mode == DebugOverlayMode::Off {
            return;
        }
        self.update_accum_secs = 0.0;
        self.refresh_active_mode(sample, history, report, debug_draw_label);
    }

    fn refresh_active_mode(
        &mut self,
        sample: &FrameSample,
        history: &PerfHistory,
        report: &BottleneckReport,
        debug_draw_label: &str,
    ) {
        if !self.layer.is_instance_valid() {
            return;
        }
        match self.mode {
            DebugOverlayMode::Off => {}
            DebugOverlayMode::Compact => self.refresh_compact(sample, report),
            DebugOverlayMode::Full => self.refresh_full(sample, history, report, debug_draw_label),
        }
    }

    fn refresh_compact(&mut self, sample: &FrameSample, report: &BottleneckReport) {
        if !self.compact_panel.is_instance_valid() {
            return;
        }
        let rss_mib = bytes_to_mib(sample.process_rss_bytes);
        let w = &sample.world;
        if sample.gpu_available && sample.gpu_ms.is_finite() {
            write_label(
                &mut self.fmt_buf,
                &mut self.compact_metrics_label,
                format_args!(
                    "FPS {:4.0} | {:4.1}ms | P {:4.2} | GPU {:4.1}ms\nDC {:4} | RSS {:4.0}MB | Orph {}\nBldgs {}/{} | Flr {} | Cache {} | Lgt {}",
                    sample.fps,
                    sample.frame_ms,
                    sample.timings.total_physics_ms,
                    sample.gpu_ms,
                    sample.draw_calls_total,
                    rss_mib,
                    sample.orphan_node_count,
                    w.loaded_buildings,
                    w.registered_buildings,
                    w.loaded_floors,
                    w.cached_floor_scenes,
                    w.active_interior_lights,
                ),
            );
        } else {
            write_label(
                &mut self.fmt_buf,
                &mut self.compact_metrics_label,
                format_args!(
                    "FPS {:4.0} | {:4.1}ms | P {:4.2} | GPU N/A\nDC {:4} | RSS {:4.0}MB | Orph {}\nBldgs {}/{} | Flr {} | Cache {} | Lgt {}",
                    sample.fps,
                    sample.frame_ms,
                    sample.timings.total_physics_ms,
                    sample.draw_calls_total,
                    rss_mib,
                    sample.orphan_node_count,
                    w.loaded_buildings,
                    w.registered_buildings,
                    w.loaded_floors,
                    w.cached_floor_scenes,
                    w.active_interior_lights,
                ),
            );
        }

        if self.last_compact_severity != Some(report.severity)
            && self.compact_status_panel.is_instance_valid()
            && self.compact_status_style.is_instance_valid()
        {
            apply_severity_style(&mut self.compact_status_style, report.severity);
            self.compact_status_panel
                .add_theme_stylebox_override("panel", &self.compact_status_style);
            self.last_compact_severity = Some(report.severity);
        }
        write_label(
            &mut self.fmt_buf,
            &mut self.compact_status_label,
            format_args!("{}\n{}", report.severity.label(), short_kind_label(report.kind)),
        );
    }

    fn refresh_full(
        &mut self,
        sample: &FrameSample,
        history: &PerfHistory,
        report: &BottleneckReport,
        debug_draw_label: &str,
    ) {
        if !self.full_left_panel.is_instance_valid() || !self.full_right_panel.is_instance_valid() {
            return;
        }
        if let Some(surface) = &mut self.sparkline {
            surface.redraw(history);
        }

        write_label(
            &mut self.fmt_buf,
            &mut self.full_header_label,
            format_args!(
                "PERF TELEMETRY [F3] FULL  |  [F4] Draw: {}",
                debug_draw_label
            ),
        );

        let frame_stats: MetricStats = history.frame_ms.stats();
        let phys_stats: MetricStats = history.physics_ms.stats();
        let t = &sample.timings;
        write_label(
            &mut self.fmt_buf,
            &mut self.full_cpu_label,
            format_args!(
                "FPS: {:5.1}   Frame: {:5.2} ms  (Godot: {:5.2} ms)\n\
                 Frame Avg/P95/Max: {:5.2} / {:5.2} / {:5.2} ms\n\
                 --------------------------------------\n\
                 Stream   : {:5.2} ms    Ferret  : {:5.2} ms\n\
                 Props    : {:5.2} ms    NPCs    : {:5.2} ms\n\
                 Vehicles : {:5.2} ms    Camera  : {:5.2} ms\n\
                 HUD      : {:5.2} ms    Process : {:5.2} ms\n\
                 --------------------------------------\n\
                 Total Physics : {:5.2} ms  (Godot: {:5.2} ms)\n\
                 Phys  Avg/P95/Max: {:5.2} / {:5.2} / {:5.2} ms\n\
                 Subsystems Sum: {:5.2} ms",
                sample.fps,
                sample.frame_ms,
                sample.godot_process_ms,
                frame_stats.avg,
                frame_stats.p95,
                frame_stats.max,
                t.stream_ms,
                t.ferret_ms,
                t.props_ms,
                t.npcs_ms,
                t.vehicles_ms,
                t.camera_ms,
                t.hud_ms,
                t.process_ms,
                t.total_physics_ms,
                sample.godot_physics_ms,
                phys_stats.avg,
                phys_stats.p95,
                phys_stats.max,
                t.sum_subsystems_ms(),
            ),
        );

        if self.last_full_severity != Some(report.severity)
            && self.full_verdict_panel.is_instance_valid()
            && self.full_verdict_style.is_instance_valid()
        {
            apply_severity_style(&mut self.full_verdict_style, report.severity);
            self.full_verdict_panel
                .add_theme_stylebox_override("panel", &self.full_verdict_style);
            self.last_full_severity = Some(report.severity);
        }
        write_verdict_label(&mut self.fmt_buf, &mut self.full_verdict_label, sample, report);

        let vram_mib = bytes_to_mib(sample.vram_bytes);
        let tex_mib = bytes_to_mib(sample.texture_mem_bytes);
        let buf_mib = bytes_to_mib(sample.buffer_mem_bytes);
        let shadow_pct = if sample.draw_calls_total > 0 {
            (sample.draw_calls_shadow as f32 / sample.draw_calls_total as f32) * 100.0
        } else {
            0.0
        };
        if sample.gpu_available && sample.gpu_ms.is_finite() {
            write_label(
                &mut self.fmt_buf,
                &mut self.full_gpu_label,
                format_args!(
                    "GPU: {:5.2} ms  Render CPU: {:5.2} ms  Setup: {:4.2} ms\n\
                     Draw Calls: {} total ({} vis / {} shd, {:4.1}%)\n\
                     Tris: {} tot  |  Objs: {}\n\
                     VRAM: {:5.1} MB (Tex {:5.1} / Buf {:5.1} MB)\n\
                     Pipeline Compiles: +{} frame / {} total\n\
                     Debug Draw [F4]: {}",
                    sample.gpu_ms,
                    sample.render_cpu_ms,
                    sample.render_setup_cpu_ms,
                    sample.draw_calls_total,
                    sample.draw_calls_visible,
                    sample.draw_calls_shadow,
                    shadow_pct,
                    sample.primitives_total,
                    sample.objects_in_frame,
                    vram_mib,
                    tex_mib,
                    buf_mib,
                    sample.pipeline_compile_delta,
                    sample.pipeline_compiles.total(),
                    debug_draw_label,
                ),
            );
        } else {
            write_label(
                &mut self.fmt_buf,
                &mut self.full_gpu_label,
                format_args!(
                    "GPU: N/A (headless)  Setup: {:4.2} ms\n\
                     Draw Calls: {} total ({} vis / {} shd)\n\
                     Tris: {} tot  |  Objs: {}\n\
                     VRAM: {:5.1} MB (Tex {:5.1} / Buf {:5.1} MB)\n\
                     Pipeline Compiles: +{} frame / {} total\n\
                     Debug Draw [F4]: {}",
                    sample.render_setup_cpu_ms,
                    sample.draw_calls_total,
                    sample.draw_calls_visible,
                    sample.draw_calls_shadow,
                    sample.primitives_total,
                    sample.objects_in_frame,
                    vram_mib,
                    tex_mib,
                    buf_mib,
                    sample.pipeline_compile_delta,
                    sample.pipeline_compiles.total(),
                    debug_draw_label,
                ),
            );
        }

        write_label(
            &mut self.fmt_buf,
            &mut self.full_mem_label,
            format_args!(
                "Static: {:5.1} MB (peak {:5.1} MB) | RSS: {:5.1} MB\n\
                 Objects: {}  Nodes: {}  Resources: {}",
                bytes_to_mib(sample.static_mem_bytes),
                bytes_to_mib(sample.static_mem_max_bytes),
                bytes_to_mib(sample.process_rss_bytes),
                sample.object_count,
                sample.node_count,
                sample.resource_count,
            ),
        );

        let orphan_alert = sample.orphan_node_count > 0;
        if self.last_orphan_alert != Some(orphan_alert) && self.full_orphan_label.is_instance_valid()
        {
            let color = if orphan_alert {
                rgb(DANGER_RGB)
            } else {
                rgb(EMERALD_RGB)
            };
            self.full_orphan_label
                .add_theme_color_override("font_color", color);
            self.last_orphan_alert = Some(orphan_alert);
        }
        if orphan_alert {
            write_label(
                &mut self.fmt_buf,
                &mut self.full_orphan_label,
                format_args!("ORPHAN NODES: {}  [LEAK WARNING]", sample.orphan_node_count),
            );
        } else {
            write_label(
                &mut self.fmt_buf,
                &mut self.full_orphan_label,
                format_args!("Orphan Nodes: 0  (clean)"),
            );
        }

        let w = &sample.world;
        write_label(
            &mut self.fmt_buf,
            &mut self.full_world_label,
            format_args!(
                "Chunks: {}   Landmarks: {}\n\
                 Props: {}    NPCs: {}\n\
                 Active Ragdolls: {}   Particles: {}\n\
                 Bldgs {}/{} | Flr {}/{} | Cache {} | Lgt {}",
                w.chunks,
                w.landmarks,
                w.props,
                w.npcs,
                w.ragdolls,
                w.particles,
                w.loaded_buildings,
                w.registered_buildings,
                w.loaded_floors,
                w.total_realized_floors,
                w.cached_floor_scenes,
                w.active_interior_lights,
            ),
        );

        write_label(
            &mut self.fmt_buf,
            &mut self.full_physics_label,
            format_args!(
                "Active Bodies: {}   Collision Pairs: {}\n\
                 Islands: {}   Audio Latency: {:5.1} ms",
                sample.physics_active_objects,
                sample.physics_collision_pairs,
                sample.physics_island_count,
                sample.audio_latency_ms,
            ),
        );
    }

    /// Explicitly frees `DebugOverlayLayer` cleanly on teardown (`0` orphans).
    pub fn shutdown(&mut self) {
        self.mode = DebugOverlayMode::Off;
        if self.layer.is_instance_valid() {
            if let Some(mut parent) = self.layer.get_parent() {
                parent.remove_child(&self.layer);
            }
            self.layer.queue_free();
        }
    }
}

fn write_label(buf: &mut String, label: &mut Gd<Label>, args: fmt::Arguments<'_>) {
    if !label.is_instance_valid() {
        return;
    }
    buf.clear();
    if buf.write_fmt(args).is_ok() {
        label.set_text(buf.as_str());
    }
}

fn write_verdict_label(
    buf: &mut String,
    label: &mut Gd<Label>,
    sample: &FrameSample,
    report: &BottleneckReport,
) {
    if !label.is_instance_valid() {
        return;
    }
    buf.clear();
    let res = match report.kind {
        BottleneckKind::Balanced => write!(
            buf,
            "BOTTLENECK: {} [{}] (frame {:.2} ms)\n{}",
            report.kind.label(),
            report.severity.label(),
            sample.frame_ms,
            report.hint,
        ),
        BottleneckKind::ShaderCompileStutter => write!(
            buf,
            "BOTTLENECK: {} [{}] (+{:.0} pipelines)\n{}",
            report.kind.label(),
            report.severity.label(),
            report.primary_value,
            report.hint,
        ),
        BottleneckKind::StreamingSpike | BottleneckKind::CpuPhysicsBound => write!(
            buf,
            "BOTTLENECK: {} [{}] ({:.2} ms)\n{}",
            report.kind.label(),
            report.severity.label(),
            report.primary_value,
            report.hint,
        ),
        BottleneckKind::GpuRenderBound => {
            let is_draw_calls = report.primary_value >= 100.0
                && (report.primary_value - sample.draw_calls_total as f32).abs() < 0.5;
            if is_draw_calls {
                write!(
                    buf,
                    "BOTTLENECK: {} [{}] ({:.0} draws)\n{}",
                    report.kind.label(),
                    report.severity.label(),
                    report.primary_value,
                    report.hint,
                )
            } else {
                write!(
                    buf,
                    "BOTTLENECK: {} [{}] ({:.2} ms)\n{}",
                    report.kind.label(),
                    report.severity.label(),
                    report.primary_value,
                    report.hint,
                )
            }
        }
        BottleneckKind::ShadowPassHeavy => write!(
            buf,
            "BOTTLENECK: {} [{}] ({:.0}% shadow)\n{}",
            report.kind.label(),
            report.severity.label(),
            report.primary_value * 100.0,
            report.hint,
        ),
        BottleneckKind::PhysicsPairsSpike => write!(
            buf,
            "BOTTLENECK: {} [{}] ({:.0} pairs)\n{}",
            report.kind.label(),
            report.severity.label(),
            report.primary_value,
            report.hint,
        ),
        BottleneckKind::MemoryOrLeakWarning => {
            if sample.orphan_node_count > 0 {
                write!(
                    buf,
                    "BOTTLENECK: {} [{}] ({} orphans)\n{}",
                    report.kind.label(),
                    report.severity.label(),
                    sample.orphan_node_count,
                    report.hint,
                )
            } else {
                write!(
                    buf,
                    "BOTTLENECK: {} [{}] ({:.0} MiB)\n{}",
                    report.kind.label(),
                    report.severity.label(),
                    report.primary_value,
                    report.hint,
                )
            }
        }
    };
    if res.is_ok() {
        label.set_text(buf.as_str());
    }
}

fn short_kind_label(kind: BottleneckKind) -> &'static str {
    match kind {
        BottleneckKind::Balanced => "BALANCED",
        BottleneckKind::CpuPhysicsBound => "CPU PHYS",
        BottleneckKind::StreamingSpike => "STREAM",
        BottleneckKind::GpuRenderBound => "GPU BOUND",
        BottleneckKind::ShadowPassHeavy => "SHADOWS",
        BottleneckKind::ShaderCompileStutter => "SHADERS",
        BottleneckKind::PhysicsPairsSpike => "JOLT PAIRS",
        BottleneckKind::MemoryOrLeakWarning => "MEM/LEAK",
    }
}

fn make_status_pill(
    pos: Vector2,
    size: Vector2,
    initial_text: &str,
    font_size: i32,
) -> (Gd<Panel>, Gd<StyleBoxFlat>, Gd<Label>) {
    let style = make_box_style(
        rgba(EMERALD_BG_RGB, 0.94),
        rgba(EMERALD_RGB, 0.95),
        BORDER_STANDARD_PX,
        RADIUS_CARD_PX,
        6.0,
    );
    let mut panel = Panel::new_alloc();
    panel.set_position(pos);
    panel.set_size(size);
    panel.set_mouse_filter(MouseFilter::IGNORE);
    panel.add_theme_stylebox_override("panel", &style);

    let (inset_x, inset_y) = if size.y <= 40.0 {
        (4.0, 4.0)
    } else {
        (8.0, 6.0)
    };
    let mut label = make_bold_label(initial_text, font_size, rgb(ESPRESSO_INK_RGB));
    label.set_position(Vector2::new(inset_x, inset_y));
    label.set_size(Vector2::new(
        (size.x - inset_x * 2.0).max(16.0),
        (size.y - inset_y * 2.0).max(12.0),
    ));
    label.set_autowrap_mode(AutowrapMode::WORD_SMART);
    panel.add_child(&label);
    (panel, style, label)
}

fn apply_severity_style(style: &mut Gd<StyleBoxFlat>, severity: BottleneckSeverity) {
    let (bg, border) = match severity {
        BottleneckSeverity::Ok => (rgba(EMERALD_BG_RGB, 0.92), rgba(EMERALD_RGB, 0.95)),
        BottleneckSeverity::Warn => (rgba(WARN_BG_RGB, 0.92), rgba(WARN_RGB, 0.95)),
        BottleneckSeverity::Critical => (rgba(DANGER_BG_RGB, 0.94), rgba(DANGER_RGB, 0.98)),
    };
    style.set_bg_color(bg);
    style.set_border_color(border);
}

fn ms_to_y(ms: f32) -> usize {
    let clamped = ms.clamp(0.0, SPARKLINE_MAX_MS);
    let norm = clamped / SPARKLINE_MAX_MS;
    let max_y = SPARKLINE_H_PX - 1;
    let inv = (1.0 - norm) * max_y as f32;
    (inv.round() as usize).min(max_y)
}

#[inline]
fn set_pixel(rgba: &mut [u8], x: usize, y: usize, color: [u8; 4]) {
    if x >= SPARKLINE_W_PX || y >= SPARKLINE_H_PX {
        return;
    }
    let idx = (y * SPARKLINE_W_PX + x) * 4;
    rgba[idx] = color[0];
    rgba[idx + 1] = color[1];
    rgba[idx + 2] = color[2];
    rgba[idx + 3] = color[3];
}

fn draw_hline(rgba: &mut [u8], y: usize, color: [u8; 4], dashed: bool) {
    for x in 0..SPARKLINE_W_PX {
        if dashed && (x % 6 >= 4) {
            continue;
        }
        set_pixel(rgba, x, y, color);
    }
}

fn clear_sparkline_bg(rgba: &mut [u8]) {
    let pal = spark_colors();
    for chunk in rgba.chunks_exact_mut(4) {
        chunk.copy_from_slice(&pal.bg);
    }

    // Vertical quarter-second guide lines across 120 samples (2 seconds).
    for step in [49usize, 98, 147] {
        for y in 1..(SPARKLINE_H_PX - 1) {
            set_pixel(rgba, step, y, pal.grid);
        }
    }

    draw_hline(rgba, ms_to_y(SPARKLINE_MID_HIGH_MS), pal.grid, true);
    draw_hline(rgba, ms_to_y(FRAME_BUDGET_MS), pal.line_16_ms, false);
    draw_hline(rgba, ms_to_y(HALF_FRAME_BUDGET_MS), pal.line_8_ms, true);

    // Outer 1px border.
    for x in 0..SPARKLINE_W_PX {
        set_pixel(rgba, x, 0, pal.border);
        set_pixel(rgba, x, SPARKLINE_H_PX - 1, pal.border);
    }
    for y in 0..SPARKLINE_H_PX {
        set_pixel(rgba, 0, y, pal.border);
        set_pixel(rgba, SPARKLINE_W_PX - 1, y, pal.border);
    }
}

fn draw_vline_segment(rgba: &mut [u8], x: usize, y0: usize, y1: usize, color: [u8; 4]) {
    let lo = y0.min(y1);
    let hi = y0.max(y1);
    for y in lo..=hi {
        set_pixel(rgba, x, y, color);
    }
}

fn plot_history_trace(
    rgba: &mut [u8],
    scratch: &mut [f32; TELEMETRY_HISTORY_CAP],
    ring: &crate::debug::metrics::RingHistory<TELEMETRY_HISTORY_CAP>,
    color: [u8; 4],
) {
    let count = ring.copy_chronological(scratch);
    if count == 0 {
        return;
    }

    let right_x = SPARKLINE_W_PX - 2;
    let usable_w = SPARKLINE_W_PX - 3;
    let cap_denom = (TELEMETRY_HISTORY_CAP.saturating_sub(1)).max(1);
    let mut prev: Option<(usize, usize)> = None;

    for (i, &val) in scratch.iter().take(count).enumerate() {
        if !val.is_finite() {
            prev = None;
            continue;
        }
        let sample_slot = TELEMETRY_HISTORY_CAP - count + i;
        let x = 1 + (sample_slot * usable_w) / cap_denom;
        let x = x.min(right_x);
        let y = ms_to_y(val).clamp(1, SPARKLINE_H_PX - 2);

        if let Some((px, py)) = prev {
            if px == x {
                draw_vline_segment(rgba, x, py, y, color);
            } else {
                let mid = (px + x) / 2;
                draw_vline_segment(rgba, px, py, py, color);
                for sx in px..mid {
                    set_pixel(rgba, sx, py, color);
                }
                draw_vline_segment(rgba, mid, py, y, color);
                for sx in mid..=x {
                    set_pixel(rgba, sx, y, color);
                }
            }
        } else {
            set_pixel(rgba, x, y, color);
        }
        prev = Some((x, y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::hud::{
        ABILITY_CLUSTER_RECT_PX, COLLECTIBLES_ROW_RECT_PX, EVENT_BANNER_RECT_PX,
        GEAR_DOCK_RECT_PX, GEAR_STATUS_RECT_PX, MINI_FRAME_RECT_PX, MP_BADGE_RECT_PX,
        PROMPT_PANEL_RECT_PX, SCORE_PANEL_RECT_PX,
    };
    use crate::game::ui_theme::{BASE_VIEWPORT_H_PX, BASE_VIEWPORT_W_PX};

    fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    #[test]
    fn overlay_panels_fit_viewport_and_do_not_overlap_hud() {
        let hud_rects = [
            ("SCORE", SCORE_PANEL_RECT_PX),
            ("EVENT", EVENT_BANNER_RECT_PX),
            ("MINI", MINI_FRAME_RECT_PX),
            ("COLLECTIBLES", COLLECTIBLES_ROW_RECT_PX),
            ("MP_BADGE", MP_BADGE_RECT_PX),
            ("PROMPT", PROMPT_PANEL_RECT_PX),
            ("ABILITY", ABILITY_CLUSTER_RECT_PX),
            ("GEAR_DOCK", GEAR_DOCK_RECT_PX),
            ("GEAR_STATUS", GEAR_STATUS_RECT_PX),
        ];
        let compact = [
            COMPACT_POS_X,
            COMPACT_POS_Y,
            COMPACT_POS_X + COMPACT_W_PX,
            COMPACT_POS_Y + COMPACT_H_PX,
        ];
        let full_left = [
            FULL_LEFT_POS_X,
            FULL_LEFT_POS_Y,
            FULL_LEFT_POS_X + FULL_LEFT_W_PX,
            FULL_LEFT_POS_Y + FULL_LEFT_H_PX,
        ];
        let full_right = [
            FULL_RIGHT_POS_X,
            FULL_RIGHT_POS_Y,
            FULL_RIGHT_POS_X + FULL_RIGHT_W_PX,
            FULL_RIGHT_POS_Y + FULL_RIGHT_H_PX,
        ];

        for (name, r) in [
            ("COMPACT", compact),
            ("FULL_LEFT", full_left),
            ("FULL_RIGHT", full_right),
        ] {
            assert!(
                r[0] >= 0.0 && r[2] <= BASE_VIEWPORT_W_PX && r[1] >= 0.0 && r[3] <= BASE_VIEWPORT_H_PX,
                "debug panel {name} out of 1280x720 bounds: {r:?}"
            );
            for (hud_name, hr) in hud_rects {
                assert!(
                    !rects_overlap(r, hr),
                    "debug panel {name} {r:?} overlaps HUD {hud_name} {hr:?}"
                );
            }
        }
        assert!(!rects_overlap(full_left, full_right));
    }

    #[test]
    fn full_right_card_sections_fit_and_stay_disjoint() {
        let sections = [
            ("gpu_title", RIGHT_GPU_TITLE_Y_PX, RIGHT_GPU_TITLE_Y_PX + 14.0),
            ("gpu_label", RIGHT_GPU_LABEL_Y_PX, RIGHT_GPU_LABEL_Y_PX + RIGHT_GPU_LABEL_H_PX),
            ("mem_title", RIGHT_MEM_TITLE_Y_PX, RIGHT_MEM_TITLE_Y_PX + 14.0),
            ("mem_label", RIGHT_MEM_LABEL_Y_PX, RIGHT_MEM_LABEL_Y_PX + RIGHT_MEM_LABEL_H_PX),
            ("orphan_label", RIGHT_ORPHAN_Y_PX, RIGHT_ORPHAN_Y_PX + RIGHT_ORPHAN_H_PX),
            ("world_label", RIGHT_WORLD_Y_PX, RIGHT_WORLD_Y_PX + RIGHT_WORLD_H_PX),
            ("phys_title", RIGHT_PHYS_TITLE_Y_PX, RIGHT_PHYS_TITLE_Y_PX + 14.0),
            ("phys_label", RIGHT_PHYS_LABEL_Y_PX, RIGHT_PHYS_LABEL_Y_PX + RIGHT_PHYS_LABEL_H_PX),
        ];
        for pair in sections.windows(2) {
            assert!(
                pair[0].2 <= pair[1].1,
                "FULL_RIGHT section '{}' ends at {} past '{}' start at {}",
                pair[0].0,
                pair[0].2,
                pair[1].0,
                pair[1].1
            );
        }
        assert!(
            sections[sections.len() - 1].2 <= FULL_RIGHT_H_PX,
            "FULL_RIGHT last section overflows card height {FULL_RIGHT_H_PX}"
        );
    }
}
