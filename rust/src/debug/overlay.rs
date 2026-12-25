//! In-game `F3` telemetry overlay and live `240x68` sparkline dashboard (GDExtension bridge).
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
use godot::builtin::{Color, PackedByteArray, Vector2};
use godot::classes::canvas_item::TextureFilter;
use godot::classes::control::MouseFilter;
use godot::classes::image::Format as ImageFormat;
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::ExpandMode;
use godot::classes::{
    CanvasLayer, Image, ImageTexture, Label, Node, Panel, StyleBoxFlat, TextureRect,
};
use godot::global::godot_error;
use godot::obj::NewAlloc as _;
use godot::obj::NewGd as _;
use godot::prelude::Gd;
use std::fmt::{self, Write as _};

/// High canvas layer so telemetry remains visible above gameplay HUD and master map.
const OVERLAY_LAYER_INDEX: i32 = 50;

/// Pixel width of the live timing sparkline texture.
const SPARKLINE_W_PX: usize = 240;

/// Pixel height of the live timing sparkline texture.
const SPARKLINE_H_PX: usize = 68;

/// Byte length of the RGBA8 sparkline buffer (`240 * 68 * 4`).
const SPARKLINE_RGBA_BYTES: usize = SPARKLINE_W_PX * SPARKLINE_H_PX * 4;

/// Top of the sparkline Y axis in milliseconds (two 60 FPS frames).
const SPARKLINE_MAX_MS: f32 = 33.34;

/// Faint horizontal reference gridline in milliseconds.
const SPARKLINE_MID_HIGH_MS: f32 = 25.0;

/// Interval between overlay text and sparkline refreshes in seconds (`10 Hz`).
const OVERLAY_UPDATE_INTERVAL_SECS: f64 = 0.10;

/// Pre-allocated scratch string capacity for label formatting.
const FMT_BUF_CAPACITY_BYTES: usize = 512;

/// Non-overlapping compact pill rectangle (`1280x720`, docked directly below `goals_panel`).
const COMPACT_POS_X: f32 = 868.0;
const COMPACT_POS_Y: f32 = 286.0;
const COMPACT_W_PX: f32 = 398.0;
const COMPACT_H_PX: f32 = 58.0;

/// Non-overlapping full dashboard left card (below 4-line `feed_label`, above `ctrl_panel`).
const FULL_LEFT_POS_X: f32 = 14.0;
const FULL_LEFT_POS_Y: f32 = 208.0;
const FULL_LEFT_W_PX: f32 = 376.0;
const FULL_LEFT_H_PX: f32 = 446.0;

/// Non-overlapping full dashboard right card (below `goals_panel`, above `gear_panel`).
const FULL_RIGHT_POS_X: f32 = 902.0;
const FULL_RIGHT_POS_Y: f32 = 286.0;
const FULL_RIGHT_W_PX: f32 = 364.0;
const FULL_RIGHT_H_PX: f32 = 374.0;

// Sparkline RGBA8 colors.
const COLOR_BG: [u8; 4] = [10, 16, 26, 232];
const COLOR_BORDER: [u8; 4] = [74, 108, 140, 220];
const COLOR_GRID: [u8; 4] = [34, 48, 66, 200];
const COLOR_LINE_16_MS: [u8; 4] = [228, 64, 64, 210];
const COLOR_LINE_8_MS: [u8; 4] = [66, 210, 118, 200];
const COLOR_TRACE_FRAME: [u8; 4] = [64, 232, 255, 255];
const COLOR_TRACE_PHYSICS: [u8; 4] = [255, 222, 68, 255];
const COLOR_TRACE_GPU: [u8; 4] = [255, 92, 224, 255];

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
        let mut rgba = vec![0u8; SPARKLINE_RGBA_BYTES];
        clear_sparkline_bg(&mut rgba);
        let mut packed = PackedByteArray::new();
        packed.resize(SPARKLINE_RGBA_BYTES);
        packed.as_mut_slice().copy_from_slice(&rgba);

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
            rgba,
            packed,
            scratch: [0.0; TELEMETRY_HISTORY_CAP],
        })
    }

    fn redraw(&mut self, history: &PerfHistory) {
        clear_sparkline_bg(&mut self.rgba);
        plot_history_trace(&mut self.rgba, &mut self.scratch, &history.gpu_ms, COLOR_TRACE_GPU);
        plot_history_trace(
            &mut self.rgba,
            &mut self.scratch,
            &history.physics_ms,
            COLOR_TRACE_PHYSICS,
        );
        plot_history_trace(
            &mut self.rgba,
            &mut self.scratch,
            &history.frame_ms,
            COLOR_TRACE_FRAME,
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
        layer.set_layer(OVERLAY_LAYER_INDEX);
        layer.set_visible(false);
        parent.add_child(&layer);

        // === COMPACT MODE PILL (docked below goals_panel, zero HUD overlap) ===
        let mut compact_panel = make_panel(
            Vector2::new(COMPACT_POS_X, COMPACT_POS_Y),
            Vector2::new(COMPACT_W_PX, COMPACT_H_PX),
            Color::from_rgba(0.05, 0.08, 0.13, 0.86),
            Color::from_rgba(0.42, 0.72, 0.92, 0.85),
            10,
            6.0,
        );
        compact_panel.set_visible(false);

        let mut compact_metrics_label =
            make_label("FPS -- | -- ms | Phys -- | GPU --", 11, Color::from_rgb(0.94, 0.97, 1.0));
        compact_metrics_label.set_position(Vector2::new(10.0, 8.0));
        compact_metrics_label.set_size(Vector2::new(278.0, 42.0));
        compact_panel.add_child(&compact_metrics_label);

        let (compact_status_panel, compact_status_style, compact_status_label) = make_status_pill(
            Vector2::new(292.0, 12.0),
            Vector2::new(96.0, 34.0),
            "BALANCED",
            10,
        );
        compact_panel.add_child(&compact_status_panel);
        layer.add_child(&compact_panel);

        // === FULL DASHBOARD: LEFT CARD (sparkline + CPU subsystems + verdict) ===
        let mut full_left_panel = make_panel(
            Vector2::new(FULL_LEFT_POS_X, FULL_LEFT_POS_Y),
            Vector2::new(FULL_LEFT_W_PX, FULL_LEFT_H_PX),
            Color::from_rgba(0.04, 0.07, 0.12, 0.88),
            Color::from_rgba(0.36, 0.72, 0.94, 0.82),
            12,
            8.0,
        );
        full_left_panel.set_visible(false);

        let mut full_header_label = make_label(
            "PERF TELEMETRY  [F3] FULL  |  [F4] Draw: Disabled",
            11,
            Color::from_rgb(0.56, 0.90, 1.0),
        );
        full_header_label.set_position(Vector2::new(12.0, 6.0));
        full_header_label.set_size(Vector2::new(352.0, 18.0));
        full_left_panel.add_child(&full_header_label);

        let sparkline = SparklineSurface::new();
        if sparkline.is_none() {
            godot_error!("DebugOverlay: failed to allocate 240x68 sparkline ImageTexture");
        }
        if let Some(surface) = &sparkline {
            let mut graph_rect = TextureRect::new_alloc();
            graph_rect.set_texture(&surface.texture);
            graph_rect.set_expand_mode(ExpandMode::IGNORE_SIZE);
            graph_rect.set_texture_filter(TextureFilter::NEAREST);
            graph_rect.set_mouse_filter(MouseFilter::IGNORE);
            graph_rect.set_position(Vector2::new(12.0, 26.0));
            graph_rect.set_size(Vector2::new(SPARKLINE_W_PX as f32, SPARKLINE_H_PX as f32));
            full_left_panel.add_child(&graph_rect);
        }

        let mut legend_label = make_label(
            "FRAME (cyan)\nPHYS  (yel)\nGPU   (mag)\n16.7ms (red)\n8.3ms  (grn)",
            10,
            Color::from_rgb(0.84, 0.90, 0.96),
        );
        legend_label.add_theme_constant_override("line_spacing", 0);
        legend_label.set_position(Vector2::new(260.0, 25.0));
        legend_label.set_size(Vector2::new(106.0, 70.0));
        full_left_panel.add_child(&legend_label);

        let mut cpu_title = make_label(
            "CPU SUBSYSTEM BREAKDOWN (ms)",
            11,
            Color::from_rgb(1.0, 0.86, 0.40),
        );
        cpu_title.set_position(Vector2::new(12.0, 99.0));
        full_left_panel.add_child(&cpu_title);

        let mut full_cpu_label = make_label("", 11, Color::from_rgb(0.92, 0.95, 0.99));
        full_cpu_label.add_theme_constant_override("line_spacing", 0);
        full_cpu_label.set_position(Vector2::new(12.0, 117.0));
        full_cpu_label.set_size(Vector2::new(352.0, 204.0));
        full_left_panel.add_child(&full_cpu_label);

        let (full_verdict_panel, full_verdict_style, full_verdict_label) = make_status_pill(
            Vector2::new(12.0, 330.0),
            Vector2::new(352.0, 104.0),
            "VERDICT: BALANCED",
            11,
        );
        full_left_panel.add_child(&full_verdict_panel);
        layer.add_child(&full_left_panel);

        // === FULL DASHBOARD: RIGHT CARD (GPU + memory + entities + Jolt 3D) ===
        let mut full_right_panel = make_panel(
            Vector2::new(FULL_RIGHT_POS_X, FULL_RIGHT_POS_Y),
            Vector2::new(FULL_RIGHT_W_PX, FULL_RIGHT_H_PX),
            Color::from_rgba(0.04, 0.07, 0.12, 0.88),
            Color::from_rgba(0.36, 0.72, 0.94, 0.82),
            12,
            8.0,
        );
        full_right_panel.set_visible(false);

        let mut gpu_title = make_label("GPU & RENDERING", 11, Color::from_rgb(1.0, 0.62, 0.92));
        gpu_title.set_position(Vector2::new(12.0, 8.0));
        full_right_panel.add_child(&gpu_title);

        let mut full_gpu_label = make_label("", 11, Color::from_rgb(0.92, 0.95, 0.99));
        full_gpu_label.set_position(Vector2::new(12.0, 26.0));
        full_gpu_label.set_size(Vector2::new(340.0, 114.0));
        full_right_panel.add_child(&full_gpu_label);

        let mut mem_title = make_label("MEMORY & ENTITIES", 11, Color::from_rgb(0.46, 0.94, 0.72));
        mem_title.set_position(Vector2::new(12.0, 146.0));
        full_right_panel.add_child(&mem_title);

        let mut full_mem_label = make_label("", 11, Color::from_rgb(0.92, 0.95, 0.99));
        full_mem_label.set_position(Vector2::new(12.0, 164.0));
        full_mem_label.set_size(Vector2::new(340.0, 44.0));
        full_right_panel.add_child(&full_mem_label);

        let mut full_orphan_label = make_label(
            "Orphan Nodes: 0",
            11,
            Color::from_rgb(0.45, 0.95, 0.60),
        );
        full_orphan_label.set_position(Vector2::new(12.0, 210.0));
        full_orphan_label.set_size(Vector2::new(340.0, 18.0));
        full_right_panel.add_child(&full_orphan_label);

        let mut full_world_label = make_label("", 11, Color::from_rgb(0.88, 0.93, 0.98));
        full_world_label.set_position(Vector2::new(12.0, 232.0));
        full_world_label.set_size(Vector2::new(340.0, 56.0));
        full_right_panel.add_child(&full_world_label);

        let mut phys_title = make_label("JOLT PHYSICS 3D", 11, Color::from_rgb(1.0, 0.86, 0.40));
        phys_title.set_position(Vector2::new(12.0, 294.0));
        full_right_panel.add_child(&phys_title);

        let mut full_physics_label = make_label("", 11, Color::from_rgb(0.92, 0.95, 0.99));
        full_physics_label.set_position(Vector2::new(12.0, 312.0));
        full_physics_label.set_size(Vector2::new(340.0, 52.0));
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
        self.layer.set_visible(mode != DebugOverlayMode::Off);
        self.compact_panel.set_visible(mode == DebugOverlayMode::Compact);
        let show_full = mode == DebugOverlayMode::Full;
        self.full_left_panel.set_visible(show_full);
        self.full_right_panel.set_visible(show_full);
        self.update_accum_secs = OVERLAY_UPDATE_INTERVAL_SECS;
    }

    /// Cycles `Off -> Compact -> Full -> Off` and returns the new mode.
    pub fn cycle_mode(&mut self) -> DebugOverlayMode {
        let next = self.mode.next();
        self.set_mode(next);
        next
    }

    /// Updates overlay text and `240x68` sparkline at `10 Hz`. Returns immediately when `Off`.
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
        match self.mode {
            DebugOverlayMode::Off => {}
            DebugOverlayMode::Compact => self.refresh_compact(sample, report),
            DebugOverlayMode::Full => self.refresh_full(sample, history, report, debug_draw_label),
        }
    }

    fn refresh_compact(&mut self, sample: &FrameSample, report: &BottleneckReport) {
        let rss_mib = bytes_to_mib(sample.process_rss_bytes);
        if sample.gpu_available && sample.gpu_ms.is_finite() {
            write_label(
                &mut self.fmt_buf,
                &mut self.compact_metrics_label,
                format_args!(
                    "FPS {:4.0} | {:4.1}ms | P {:4.2} | GPU {:4.1}ms\nDC {:4} | RSS {:4.0}MB | Orph {}",
                    sample.fps,
                    sample.frame_ms,
                    sample.timings.total_physics_ms,
                    sample.gpu_ms,
                    sample.draw_calls_total,
                    rss_mib,
                    sample.orphan_node_count
                ),
            );
        } else {
            write_label(
                &mut self.fmt_buf,
                &mut self.compact_metrics_label,
                format_args!(
                    "FPS {:4.0} | {:4.1}ms | P {:4.2} | GPU N/A\nDC {:4} | RSS {:4.0}MB | Orph {}",
                    sample.fps,
                    sample.frame_ms,
                    sample.timings.total_physics_ms,
                    sample.draw_calls_total,
                    rss_mib,
                    sample.orphan_node_count
                ),
            );
        }

        if self.last_compact_severity != Some(report.severity) {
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
                 ----------------------------------------------\n\
                 Stream   : {:5.2} ms    Ferret  : {:5.2} ms\n\
                 Props    : {:5.2} ms    NPCs    : {:5.2} ms\n\
                 Vehicles : {:5.2} ms    Camera  : {:5.2} ms\n\
                 HUD      : {:5.2} ms    Process : {:5.2} ms\n\
                 ----------------------------------------------\n\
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

        if self.last_full_severity != Some(report.severity) {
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
        if self.last_orphan_alert != Some(orphan_alert) {
            let color = if orphan_alert {
                Color::from_rgb(1.0, 0.28, 0.28)
            } else {
                Color::from_rgb(0.45, 0.95, 0.60)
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
                 Active Ragdolls: {}   Particles: {}",
                w.chunks, w.landmarks, w.props, w.npcs, w.ragdolls, w.particles,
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
}

fn write_label(buf: &mut String, label: &mut Gd<Label>, args: fmt::Arguments<'_>) {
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

fn make_panel(
    pos: Vector2,
    size: Vector2,
    bg: Color,
    border: Color,
    radius: i32,
    margin: f32,
) -> Gd<Panel> {
    let mut panel = Panel::new_alloc();
    panel.set_position(pos);
    panel.set_size(size);
    panel.set_mouse_filter(MouseFilter::IGNORE);
    panel.add_theme_stylebox_override("panel", &make_style(bg, border, 1, radius, margin));
    panel
}

fn make_style(bg: Color, border: Color, border_width: i32, radius: i32, margin: f32) -> Gd<StyleBoxFlat> {
    let mut sb = StyleBoxFlat::new_gd();
    sb.set_bg_color(bg);
    sb.set_border_color(border);
    sb.set_border_width_all(border_width);
    sb.set_corner_radius_all(radius);
    sb.set_content_margin_all(margin);
    sb
}

fn make_label(text: &str, font_size: i32, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_mouse_filter(MouseFilter::IGNORE);
    l.add_theme_font_size_override("font_size", font_size);
    l.add_theme_color_override("font_color", color);
    l.add_theme_color_override("font_shadow_color", Color::from_rgba(0.0, 0.0, 0.0, 0.65));
    l.add_theme_constant_override("shadow_offset_x", 1);
    l.add_theme_constant_override("shadow_offset_y", 1);
    l
}

fn make_status_pill(
    pos: Vector2,
    size: Vector2,
    initial_text: &str,
    font_size: i32,
) -> (Gd<Panel>, Gd<StyleBoxFlat>, Gd<Label>) {
    let style = make_style(
        Color::from_rgba(0.08, 0.24, 0.14, 0.90),
        Color::from_rgba(0.28, 0.88, 0.48, 0.95),
        1,
        8,
        6.0,
    );
    let mut panel = Panel::new_alloc();
    panel.set_position(pos);
    panel.set_size(size);
    panel.set_mouse_filter(MouseFilter::IGNORE);
    panel.add_theme_stylebox_override("panel", &style);

    let mut label = make_label(initial_text, font_size, Color::from_rgb(0.96, 0.99, 0.97));
    label.set_position(Vector2::new(8.0, 6.0));
    label.set_size(Vector2::new((size.x - 16.0).max(16.0), (size.y - 12.0).max(12.0)));
    label.set_autowrap_mode(AutowrapMode::WORD_SMART);
    panel.add_child(&label);
    (panel, style, label)
}

fn apply_severity_style(style: &mut Gd<StyleBoxFlat>, severity: BottleneckSeverity) {
    let (bg, border) = match severity {
        BottleneckSeverity::Ok => (
            Color::from_rgba(0.08, 0.24, 0.14, 0.92),
            Color::from_rgba(0.28, 0.88, 0.48, 0.95),
        ),
        BottleneckSeverity::Warn => (
            Color::from_rgba(0.30, 0.20, 0.04, 0.92),
            Color::from_rgba(0.98, 0.74, 0.18, 0.95),
        ),
        BottleneckSeverity::Critical => (
            Color::from_rgba(0.34, 0.06, 0.08, 0.94),
            Color::from_rgba(1.0, 0.30, 0.30, 0.98),
        ),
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
    for chunk in rgba.chunks_exact_mut(4) {
        chunk.copy_from_slice(&COLOR_BG);
    }

    // Vertical quarter-second guide lines across 120 samples (2 seconds).
    for step in [60usize, 120, 180] {
        for y in 1..(SPARKLINE_H_PX - 1) {
            set_pixel(rgba, step, y, COLOR_GRID);
        }
    }

    draw_hline(rgba, ms_to_y(SPARKLINE_MID_HIGH_MS), COLOR_GRID, true);
    draw_hline(rgba, ms_to_y(FRAME_BUDGET_MS), COLOR_LINE_16_MS, false);
    draw_hline(rgba, ms_to_y(HALF_FRAME_BUDGET_MS), COLOR_LINE_8_MS, true);

    // Outer 1px border.
    for x in 0..SPARKLINE_W_PX {
        set_pixel(rgba, x, 0, COLOR_BORDER);
        set_pixel(rgba, x, SPARKLINE_H_PX - 1, COLOR_BORDER);
    }
    for y in 0..SPARKLINE_H_PX {
        set_pixel(rgba, 0, y, COLOR_BORDER);
        set_pixel(rgba, SPARKLINE_W_PX - 1, y, COLOR_BORDER);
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
