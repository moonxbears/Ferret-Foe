//! Thin read-only Godot telemetry collector bridging `Performance`, `RenderingServer`,
//! and Linux process RSS into pure [`FrameSample`] snapshots.
//!
//! Guards all GPU queries behind `RenderingServer::get_rendering_device().is_some()` so
//! `--headless` verification runs cleanly with `f32::NAN` GPU timings and zero panics.

use crate::debug::metrics::{
    FrameSample, PipelineCompiles, RSS_SAMPLE_INTERVAL_SECS, SubsystemTimings, WorldCounts,
    read_process_rss_bytes,
};
use godot::classes::performance::Monitor;
use godot::classes::rendering_server::{ViewportRenderInfo, ViewportRenderInfoType};
use godot::classes::{Performance, RenderingServer};
use godot::prelude::*;

/// Milliseconds per second conversion factor.
const MS_PER_SEC: f64 = 1000.0;

/// Stateful, read-only sampler collecting Godot engine and GPU telemetry once per frame.
pub struct PerfCollector {
    has_rendering_device: bool,
    measured_viewport_rid: Option<Rid>,
    last_rss_bytes: u64,
    last_rss_sample_secs: f64,
    prev_pipeline_compiles: Option<PipelineCompiles>,
}

impl Default for PerfCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl PerfCollector {
    /// Creates a new collector and probes whether a live `RenderingDevice` is active.
    pub fn new() -> Self {
        let has_rendering_device = RenderingServer::singleton().get_rendering_device().is_some();
        Self {
            has_rendering_device,
            measured_viewport_rid: None,
            last_rss_bytes: 0,
            last_rss_sample_secs: -1.0,
            prev_pipeline_compiles: None,
        }
    }

    /// Returns `true` when GPU timing and Forward+ render-info queries are available.
    pub fn has_rendering_device(&self) -> bool {
        self.has_rendering_device
    }

    /// Clears pipeline compile delta tracking (e.g. when starting a fresh benchmark phase).
    pub fn reset_deltas(&mut self) {
        self.prev_pipeline_compiles = None;
    }

    /// Reads only the 5 pipeline-compilation monitors to establish the post-prewarm baseline
    /// without enabling Vulkan render-time measurement or reading `/proc/self/status`.
    pub fn sample_boot_pipeline_compiles(&mut self) -> u32 {
        let perf = Performance::singleton();
        let compiles = PipelineCompiles {
            canvas: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_CANVAS),
            mesh: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_MESH),
            surface: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_SURFACE),
            draw: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_DRAW),
            specialization: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_SPECIALIZATION),
        };
        self.prev_pipeline_compiles = Some(compiles);
        compiles.total()
    }

    /// Enables or disables Vulkan GPU render-time measurement on `viewport_rid`.
    ///
    /// Tracks active state so steady-state disabled gameplay performs zero `RenderingServer`
    /// FFI calls and Vulkan stops issuing per-pass GPU timestamp queries every frame.
    pub fn set_measure_render_time(&mut self, viewport_rid: Option<Rid>, enabled: bool) {
        if !self.has_rendering_device {
            return;
        }
        if enabled {
            let Some(vp_rid) = viewport_rid.filter(|rid| rid.is_valid()) else {
                return;
            };
            if self.measured_viewport_rid != Some(vp_rid) {
                let mut rs = RenderingServer::singleton();
                if let Some(prev_rid) = self.measured_viewport_rid.take()
                    && prev_rid.is_valid()
                {
                    rs.viewport_set_measure_render_time(prev_rid, false);
                }
                rs.viewport_set_measure_render_time(vp_rid, true);
                self.measured_viewport_rid = Some(vp_rid);
            }
        } else if let Some(prev_rid) = self.measured_viewport_rid.take()
            && prev_rid.is_valid()
        {
            RenderingServer::singleton().viewport_set_measure_render_time(prev_rid, false);
        }
    }

    /// Collects one [`FrameSample`] without mutating scene nodes or allocating on the heap.
    ///
    /// Pass `viewport_rid` from `self.base().get_viewport().map(|vp| vp.get_viewport_rid())`.
    /// Passing `None` (or an invalid RID) skips viewport-specific GPU/pass queries safely.
    pub fn sample(
        &mut self,
        viewport_rid: Option<Rid>,
        frame_index: u64,
        time_secs: f64,
        frame_delta_secs: f32,
        timings: SubsystemTimings,
        world: WorldCounts,
    ) -> FrameSample {
        let perf = Performance::singleton();

        let fps = monitor_f32(&perf, Monitor::TIME_FPS);
        let godot_process_ms = monitor_ms(&perf, Monitor::TIME_PROCESS);
        let godot_physics_ms = monitor_ms(&perf, Monitor::TIME_PHYSICS_PROCESS);

        let frame_ms = if frame_delta_secs.is_finite() && frame_delta_secs > 0.0 {
            frame_delta_secs * MS_PER_SEC as f32
        } else if fps.is_finite() && fps > 0.0 {
            MS_PER_SEC as f32 / fps
        } else {
            godot_process_ms
        };

        let pipeline_compiles = PipelineCompiles {
            canvas: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_CANVAS),
            mesh: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_MESH),
            surface: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_SURFACE),
            draw: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_DRAW),
            specialization: monitor_u32(&perf, Monitor::PIPELINE_COMPILATIONS_SPECIALIZATION),
        };
        let pipeline_compile_delta = self
            .prev_pipeline_compiles
            .map_or(0, |prev| pipeline_compiles.delta_since(prev));
        self.prev_pipeline_compiles = Some(pipeline_compiles);

        if self.last_rss_sample_secs < 0.0
            || time_secs < self.last_rss_sample_secs
            || time_secs - self.last_rss_sample_secs >= RSS_SAMPLE_INTERVAL_SECS
        {
            self.last_rss_bytes = read_process_rss_bytes();
            self.last_rss_sample_secs = time_secs;
        }

        let gpu = self.sample_gpu_and_passes(viewport_rid);

        FrameSample {
            frame_index,
            time_secs,
            fps,
            frame_ms,
            godot_process_ms,
            godot_physics_ms,
            timings,
            gpu_available: gpu.available,
            gpu_ms: gpu.gpu_ms,
            render_cpu_ms: gpu.render_cpu_ms,
            render_setup_cpu_ms: gpu.render_setup_cpu_ms,
            draw_calls_total: monitor_u32(&perf, Monitor::RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
            draw_calls_visible: gpu.draw_calls_visible,
            draw_calls_shadow: gpu.draw_calls_shadow,
            primitives_total: monitor_u64(&perf, Monitor::RENDER_TOTAL_PRIMITIVES_IN_FRAME),
            primitives_visible: gpu.primitives_visible,
            primitives_shadow: gpu.primitives_shadow,
            objects_in_frame: monitor_u32(&perf, Monitor::RENDER_TOTAL_OBJECTS_IN_FRAME),
            vram_bytes: monitor_u64(&perf, Monitor::RENDER_VIDEO_MEM_USED),
            texture_mem_bytes: monitor_u64(&perf, Monitor::RENDER_TEXTURE_MEM_USED),
            buffer_mem_bytes: monitor_u64(&perf, Monitor::RENDER_BUFFER_MEM_USED),
            static_mem_bytes: monitor_u64(&perf, Monitor::MEMORY_STATIC),
            static_mem_max_bytes: monitor_u64(&perf, Monitor::MEMORY_STATIC_MAX),
            process_rss_bytes: self.last_rss_bytes,
            object_count: monitor_u32(&perf, Monitor::OBJECT_COUNT),
            resource_count: monitor_u32(&perf, Monitor::OBJECT_RESOURCE_COUNT),
            node_count: monitor_u32(&perf, Monitor::OBJECT_NODE_COUNT),
            orphan_node_count: monitor_u32(&perf, Monitor::OBJECT_ORPHAN_NODE_COUNT),
            pipeline_compiles,
            pipeline_compile_delta,
            physics_active_objects: monitor_u32(&perf, Monitor::PHYSICS_3D_ACTIVE_OBJECTS),
            physics_collision_pairs: monitor_u32(&perf, Monitor::PHYSICS_3D_COLLISION_PAIRS),
            physics_island_count: monitor_u32(&perf, Monitor::PHYSICS_3D_ISLAND_COUNT),
            audio_latency_ms: monitor_ms(&perf, Monitor::AUDIO_OUTPUT_LATENCY),
            world,
        }
    }

    fn sample_gpu_and_passes(&mut self, viewport_rid: Option<Rid>) -> GpuPassSample {
        if !self.has_rendering_device {
            return GpuPassSample::UNAVAILABLE;
        }
        let Some(vp_rid) = viewport_rid else {
            return GpuPassSample::UNAVAILABLE;
        };
        if !vp_rid.is_valid() {
            return GpuPassSample::UNAVAILABLE;
        }

        self.set_measure_render_time(Some(vp_rid), true);
        let mut rs = RenderingServer::singleton();

        let gpu_ms = non_neg_f32(rs.viewport_get_measured_render_time_gpu(vp_rid));
        let render_cpu_ms = non_neg_f32(rs.viewport_get_measured_render_time_cpu(vp_rid));
        let render_setup_cpu_ms = non_neg_f32(rs.get_frame_setup_time_cpu());

        let draw_calls_visible = rs
            .viewport_get_render_info(
                vp_rid,
                ViewportRenderInfoType::VISIBLE,
                ViewportRenderInfo::DRAW_CALLS_IN_FRAME,
            )
            .max(0) as u32;
        let draw_calls_shadow = rs
            .viewport_get_render_info(
                vp_rid,
                ViewportRenderInfoType::SHADOW,
                ViewportRenderInfo::DRAW_CALLS_IN_FRAME,
            )
            .max(0) as u32;
        let primitives_visible = rs
            .viewport_get_render_info(
                vp_rid,
                ViewportRenderInfoType::VISIBLE,
                ViewportRenderInfo::PRIMITIVES_IN_FRAME,
            )
            .max(0) as u64;
        let primitives_shadow = rs
            .viewport_get_render_info(
                vp_rid,
                ViewportRenderInfoType::SHADOW,
                ViewportRenderInfo::PRIMITIVES_IN_FRAME,
            )
            .max(0) as u64;

        GpuPassSample {
            available: true,
            gpu_ms,
            render_cpu_ms,
            render_setup_cpu_ms,
            draw_calls_visible,
            draw_calls_shadow,
            primitives_visible,
            primitives_shadow,
        }
    }
}

struct GpuPassSample {
    available: bool,
    gpu_ms: f32,
    render_cpu_ms: f32,
    render_setup_cpu_ms: f32,
    draw_calls_visible: u32,
    draw_calls_shadow: u32,
    primitives_visible: u64,
    primitives_shadow: u64,
}

impl GpuPassSample {
    const UNAVAILABLE: Self = Self {
        available: false,
        gpu_ms: f32::NAN,
        render_cpu_ms: f32::NAN,
        render_setup_cpu_ms: f32::NAN,
        draw_calls_visible: 0,
        draw_calls_shadow: 0,
        primitives_visible: 0,
        primitives_shadow: 0,
    };
}

fn non_neg_f32(value: f64) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value as f32
    } else {
        f32::NAN
    }
}

fn monitor_f32(perf: &Gd<Performance>, monitor: Monitor) -> f32 {
    let v = perf.get_monitor(monitor);
    if v.is_finite() && v >= 0.0 {
        v as f32
    } else {
        0.0
    }
}

fn monitor_ms(perf: &Gd<Performance>, monitor: Monitor) -> f32 {
    let v = perf.get_monitor(monitor) * MS_PER_SEC;
    if v.is_finite() && v >= 0.0 {
        v as f32
    } else {
        0.0
    }
}

fn monitor_u64(perf: &Gd<Performance>, monitor: Monitor) -> u64 {
    let v = perf.get_monitor(monitor);
    if v.is_finite() && v > 0.0 {
        v.min(u64::MAX as f64) as u64
    } else {
        0
    }
}

fn monitor_u32(perf: &Gd<Performance>, monitor: Monitor) -> u32 {
    monitor_u64(perf, monitor).min(u32::MAX as u64) as u32
}
