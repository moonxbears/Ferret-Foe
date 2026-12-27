//! Pure Rust telemetry types, zero-allocation rolling statistics, budget classification,
//! Linux RSS parsing, and CSV/JSON serializers for Frizzy Foe.
//!
//! Godot-free so all math, statistics, and formatting logic tests directly under `cargo test`.
//! Units are explicit across fields and constants (`_ms`, `_bytes`, `_secs`, `_mib`).

use std::fmt::{self, Write as _};
use std::fs::File;
use std::io::Read as _;

/// Default number of frames retained in rolling telemetry histories (2 seconds at 60 Hz).
pub const TELEMETRY_HISTORY_CAP: usize = 120;

/// Interval between `/proc/self/status` `VmRSS:` reads (~4 Hz).
pub const RSS_SAMPLE_INTERVAL_SECS: f64 = 0.25;

/// Target frame rate for the 60 Hz island simulation and presentation budget.
pub const TARGET_FPS: f32 = 60.0;

/// Target frame duration at 60 FPS (`16.67 ms`).
pub const FRAME_BUDGET_MS: f32 = 1000.0 / TARGET_FPS;

/// Half-frame reference duration at 120 FPS (`8.33 ms`).
pub const HALF_FRAME_BUDGET_MS: f32 = 1000.0 / 120.0;

/// Warning threshold for total fixed-tick physics duration (`4.0 ms`).
pub const PHYSICS_WARN_MS: f32 = 4.0;

/// Critical threshold for total fixed-tick physics duration (`8.0 ms`).
pub const PHYSICS_CRIT_MS: f32 = 8.0;

/// Target GPU frame render budget (`12.0 ms`).
pub const GPU_BUDGET_MS: f32 = 12.0;

/// Warning threshold for a single-frame chunk/landmark streaming spike (`8.0 ms`).
pub const STREAM_SPIKE_WARN_MS: f32 = 8.0;

/// Total draw-call budget per frame.
pub const DRAW_CALL_BUDGET: u32 = 400;

/// Shadow-to-total draw-call ratio warning threshold (`50%`).
pub const SHADOW_DRAW_CALL_RATIO_WARN: f32 = 0.50;

/// Warning threshold for Jolt 3D active collision pairs.
pub const COLLISION_PAIRS_WARN: u32 = 1500;

/// New shader pipeline compilations in one frame considered a hitch spike.
pub const SHADER_COMPILE_SPIKE_COUNT: u32 = 3;

/// Warning threshold for Godot static heap memory (`512 MiB`).
pub const STATIC_MEM_WARN_BYTES: u64 = 512 * 1024 * 1024;

/// Warning threshold for Linux native process resident memory (`2 GiB`).
pub const PROCESS_RSS_WARN_BYTES: u64 = 2048 * 1024 * 1024;

/// Maximum permitted orphan nodes in ObjectDB (`0`).
pub const MAX_ORPHAN_NODES: u32 = 0;

/// Bytes per binary mebibyte (`1 MiB`).
const BYTES_PER_MIB: f64 = 1024.0 * 1024.0;

/// Bytes per binary kibibyte (`1 KiB`, unit used by Linux `/proc/self/status`).
const BYTES_PER_KIB: u64 = 1024;

/// Stack buffer size for reading `/proc/self/status` without heap allocation.
const PROC_STATUS_BUF_BYTES: usize = 4096;

/// CSV header row matching [`write_frame_csv_row`] column order exactly.
pub const FRAME_CSV_HEADER: &str = "frame_index,time_secs,phase,fps,frame_ms,godot_process_ms,godot_physics_ms,stream_ms,ferret_ms,props_ms,npcs_ms,vehicles_ms,camera_ms,hud_ms,total_physics_ms,process_ms,gpu_available,gpu_ms,render_cpu_ms,render_setup_cpu_ms,draw_calls_total,draw_calls_visible,draw_calls_shadow,primitives_total,primitives_visible,primitives_shadow,objects_in_frame,vram_bytes,texture_mem_bytes,buffer_mem_bytes,static_mem_bytes,static_mem_max_bytes,process_rss_bytes,object_count,resource_count,node_count,orphan_node_count,pipeline_canvas,pipeline_mesh,pipeline_surface,pipeline_draw,pipeline_specialization,pipeline_compile_delta,physics_active_objects,physics_collision_pairs,physics_island_count,audio_latency_ms,chunks,landmarks,props,npcs,ragdolls,particles,registered_buildings,loaded_buildings,loaded_floors,cached_floor_scenes,total_realized_floors,active_interior_lights,bottleneck";

/// Per-subsystem CPU timings measured on the Rust side in milliseconds (`ms`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SubsystemTimings {
    pub stream_ms: f32,
    pub ferret_ms: f32,
    pub props_ms: f32,
    pub npcs_ms: f32,
    pub vehicles_ms: f32,
    pub camera_ms: f32,
    pub hud_ms: f32,
    pub total_physics_ms: f32,
    pub process_ms: f32,
}

impl SubsystemTimings {
    /// Returns the sum of individual fixed-tick subsystem durations in milliseconds.
    pub fn sum_subsystems_ms(&self) -> f32 {
        self.stream_ms
            + self.ferret_ms
            + self.props_ms
            + self.npcs_ms
            + self.vehicles_ms
            + self.camera_ms
            + self.hud_ms
    }
}

/// Rust-side live world entity counts for the streamed island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldCounts {
    pub chunks: u32,
    pub landmarks: u32,
    pub props: u32,
    pub npcs: u32,
    pub ragdolls: u32,
    pub particles: u32,
    pub registered_buildings: u32,
    pub loaded_buildings: u32,
    pub loaded_floors: u32,
    pub cached_floor_scenes: u32,
    pub total_realized_floors: u32,
    pub active_interior_lights: u32,
}

/// Cumulative Godot shader pipeline compilation counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PipelineCompiles {
    pub canvas: u32,
    pub mesh: u32,
    pub surface: u32,
    pub draw: u32,
    pub specialization: u32,
}

impl PipelineCompiles {
    /// Returns the sum across all five Godot pipeline compilation categories.
    pub fn total(&self) -> u32 {
        self.canvas
            .saturating_add(self.mesh)
            .saturating_add(self.surface)
            .saturating_add(self.draw)
            .saturating_add(self.specialization)
    }

    /// Returns the saturating number of newly compiled pipelines since `previous`.
    pub fn delta_since(&self, previous: Self) -> u32 {
        self.canvas
            .saturating_sub(previous.canvas)
            .saturating_add(self.mesh.saturating_sub(previous.mesh))
            .saturating_add(self.surface.saturating_sub(previous.surface))
            .saturating_add(self.draw.saturating_sub(previous.draw))
            .saturating_add(self.specialization.saturating_sub(previous.specialization))
    }
}

/// Complete single-frame telemetry snapshot.
///
/// GPU timing fields (`gpu_ms`, `render_cpu_ms`, `render_setup_cpu_ms`) are `f32::NAN` when
/// running headless (`gpu_available == false`) so statistics and serializers ignore missing data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSample {
    pub frame_index: u64,
    pub time_secs: f64,
    pub fps: f32,
    pub frame_ms: f32,
    pub godot_process_ms: f32,
    pub godot_physics_ms: f32,
    pub timings: SubsystemTimings,
    pub gpu_available: bool,
    pub gpu_ms: f32,
    pub render_cpu_ms: f32,
    pub render_setup_cpu_ms: f32,
    pub draw_calls_total: u32,
    pub draw_calls_visible: u32,
    pub draw_calls_shadow: u32,
    pub primitives_total: u64,
    pub primitives_visible: u64,
    pub primitives_shadow: u64,
    pub objects_in_frame: u32,
    pub vram_bytes: u64,
    pub texture_mem_bytes: u64,
    pub buffer_mem_bytes: u64,
    pub static_mem_bytes: u64,
    pub static_mem_max_bytes: u64,
    pub process_rss_bytes: u64,
    pub object_count: u32,
    pub resource_count: u32,
    pub node_count: u32,
    pub orphan_node_count: u32,
    pub pipeline_compiles: PipelineCompiles,
    pub pipeline_compile_delta: u32,
    pub physics_active_objects: u32,
    pub physics_collision_pairs: u32,
    pub physics_island_count: u32,
    pub audio_latency_ms: f32,
    pub world: WorldCounts,
}

impl Default for FrameSample {
    fn default() -> Self {
        Self {
            frame_index: 0,
            time_secs: 0.0,
            fps: 0.0,
            frame_ms: 0.0,
            godot_process_ms: 0.0,
            godot_physics_ms: 0.0,
            timings: SubsystemTimings::default(),
            gpu_available: false,
            gpu_ms: f32::NAN,
            render_cpu_ms: f32::NAN,
            render_setup_cpu_ms: f32::NAN,
            draw_calls_total: 0,
            draw_calls_visible: 0,
            draw_calls_shadow: 0,
            primitives_total: 0,
            primitives_visible: 0,
            primitives_shadow: 0,
            objects_in_frame: 0,
            vram_bytes: 0,
            texture_mem_bytes: 0,
            buffer_mem_bytes: 0,
            static_mem_bytes: 0,
            static_mem_max_bytes: 0,
            process_rss_bytes: 0,
            object_count: 0,
            resource_count: 0,
            node_count: 0,
            orphan_node_count: 0,
            pipeline_compiles: PipelineCompiles::default(),
            pipeline_compile_delta: 0,
            physics_active_objects: 0,
            physics_collision_pairs: 0,
            physics_island_count: 0,
            audio_latency_ms: 0.0,
            world: WorldCounts::default(),
        }
    }
}

/// Summary statistics computed over finite samples in a [`RingHistory`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricStats {
    pub count: usize,
    pub last: f32,
    pub min: f32,
    pub avg: f32,
    pub p50: f32,
    pub p95: f32,
    pub p99: f32,
    pub max: f32,
}

impl MetricStats {
    /// Empty statistics sentinel used when no finite samples exist.
    pub const EMPTY: Self = Self {
        count: 0,
        last: f32::NAN,
        min: f32::NAN,
        avg: f32::NAN,
        p50: f32::NAN,
        p95: f32::NAN,
        p99: f32::NAN,
        max: f32::NAN,
    };

    /// Returns `true` when at least one finite sample contributed to these statistics.
    pub fn has_samples(&self) -> bool {
        self.count > 0
    }
}

/// Fixed-capacity, zero-allocation rolling sample history.
#[derive(Clone, Copy, Debug)]
pub struct RingHistory<const N: usize> {
    values: [f32; N],
    head: usize,
    len: usize,
}

impl<const N: usize> Default for RingHistory<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> RingHistory<N> {
    /// Creates an empty ring buffer initialized to `f32::NAN`.
    pub const fn new() -> Self {
        Self {
            values: [f32::NAN; N],
            head: 0,
            len: 0,
        }
    }

    /// Appends a sample, overwriting the oldest entry when full.
    pub fn push(&mut self, value: f32) {
        if N == 0 {
            return;
        }
        self.values[self.head] = value;
        self.head = (self.head + 1) % N;
        if self.len < N {
            self.len += 1;
        }
    }

    /// Returns the number of stored entries (`0..=N`).
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` when no samples have been pushed.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Resets the ring buffer without allocating.
    pub fn clear(&mut self) {
        self.values = [f32::NAN; N];
        self.head = 0;
        self.len = 0;
    }

    /// Returns the most recently pushed value, if any.
    pub fn latest(&self) -> Option<f32> {
        if self.len == 0 || N == 0 {
            return None;
        }
        let idx = (self.head + N - 1) % N;
        Some(self.values[idx])
    }

    /// Returns the sample at `index` ordered oldest (`0`) to newest (`len - 1`).
    pub fn get_chronological(&self, index: usize) -> Option<f32> {
        if index >= self.len || N == 0 {
            return None;
        }
        let start = (self.head + N - self.len) % N;
        Some(self.values[(start + index) % N])
    }

    /// Copies the newest `out.len().min(self.len)` samples oldest-to-newest into `out`.
    pub fn copy_chronological(&self, out: &mut [f32]) -> usize {
        let count = self.len.min(out.len());
        let skip = self.len.saturating_sub(count);
        for (i, dst) in out.iter_mut().take(count).enumerate() {
            *dst = self.get_chronological(skip + i).unwrap_or(f32::NAN);
        }
        count
    }

    /// Computes summary statistics using a stack scratch array `[f32; N]` (zero heap alloc).
    ///
    /// Non-finite entries (`NaN`, `inf`) are excluded from min/avg/percentiles/max.
    pub fn stats(&self) -> MetricStats {
        if self.len == 0 || N == 0 {
            return MetricStats::EMPTY;
        }

        let mut scratch = [0.0_f32; N];
        let mut finite_len = 0_usize;
        let mut sum = 0.0_f64;

        for i in 0..self.len {
            let Some(v) = self.get_chronological(i) else {
                continue;
            };
            if !v.is_finite() {
                continue;
            }
            scratch[finite_len] = v;
            finite_len += 1;
            sum += f64::from(v);
        }

        if finite_len == 0 {
            return MetricStats::EMPTY;
        }

        let sorted = &mut scratch[..finite_len];
        sorted.sort_unstable_by(f32::total_cmp);

        let last = match self.latest() {
            Some(v) if v.is_finite() => v,
            _ => f32::NAN,
        };

        MetricStats {
            count: finite_len,
            last,
            min: sorted[0],
            avg: (sum / finite_len as f64) as f32,
            p50: percentile_sorted(sorted, 0.50),
            p95: percentile_sorted(sorted, 0.95),
            p99: percentile_sorted(sorted, 0.99),
            max: sorted[finite_len - 1],
        }
    }
}

/// Bundled zero-allocation rolling histories consumed by the HUD overlay and summary reports.
#[derive(Clone, Copy, Debug, Default)]
pub struct PerfHistory {
    pub frame_ms: RingHistory<TELEMETRY_HISTORY_CAP>,
    pub physics_ms: RingHistory<TELEMETRY_HISTORY_CAP>,
    pub gpu_ms: RingHistory<TELEMETRY_HISTORY_CAP>,
    pub stream_ms: RingHistory<TELEMETRY_HISTORY_CAP>,
    pub draw_calls: RingHistory<TELEMETRY_HISTORY_CAP>,
    pub rss_mib: RingHistory<TELEMETRY_HISTORY_CAP>,
}

impl PerfHistory {
    /// Creates empty rolling histories.
    pub const fn new() -> Self {
        Self {
            frame_ms: RingHistory::new(),
            physics_ms: RingHistory::new(),
            gpu_ms: RingHistory::new(),
            stream_ms: RingHistory::new(),
            draw_calls: RingHistory::new(),
            rss_mib: RingHistory::new(),
        }
    }

    /// Pushes all tracked channels from a single [`FrameSample`].
    pub fn push_sample(&mut self, sample: &FrameSample) {
        self.frame_ms.push(sample.frame_ms);
        self.physics_ms.push(sample.timings.total_physics_ms);
        self.gpu_ms.push(if sample.gpu_available {
            sample.gpu_ms
        } else {
            f32::NAN
        });
        self.stream_ms.push(sample.timings.stream_ms);
        self.draw_calls.push(sample.draw_calls_total as f32);
        self.rss_mib.push(bytes_to_mib(sample.process_rss_bytes) as f32);
    }

    /// Clears all rolling histories without allocating.
    pub fn clear(&mut self) {
        self.frame_ms.clear();
        self.physics_ms.clear();
        self.gpu_ms.clear();
        self.stream_ms.clear();
        self.draw_calls.clear();
        self.rss_mib.clear();
    }
}

/// Performance budgets used to grade frames and classify bottlenecks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerfBudgets {
    pub target_fps: f32,
    pub frame_budget_ms: f32,
    pub physics_warn_ms: f32,
    pub physics_crit_ms: f32,
    pub gpu_budget_ms: f32,
    pub stream_spike_warn_ms: f32,
    pub draw_call_budget: u32,
    pub shadow_draw_call_ratio_warn: f32,
    pub collision_pairs_warn: u32,
    pub shader_compile_spike_count: u32,
    pub static_mem_warn_bytes: u64,
    pub process_rss_warn_bytes: u64,
    pub max_orphan_nodes: u32,
}

impl Default for PerfBudgets {
    fn default() -> Self {
        Self {
            target_fps: TARGET_FPS,
            frame_budget_ms: FRAME_BUDGET_MS,
            physics_warn_ms: PHYSICS_WARN_MS,
            physics_crit_ms: PHYSICS_CRIT_MS,
            gpu_budget_ms: GPU_BUDGET_MS,
            stream_spike_warn_ms: STREAM_SPIKE_WARN_MS,
            draw_call_budget: DRAW_CALL_BUDGET,
            shadow_draw_call_ratio_warn: SHADOW_DRAW_CALL_RATIO_WARN,
            collision_pairs_warn: COLLISION_PAIRS_WARN,
            shader_compile_spike_count: SHADER_COMPILE_SPIKE_COUNT,
            static_mem_warn_bytes: STATIC_MEM_WARN_BYTES,
            process_rss_warn_bytes: PROCESS_RSS_WARN_BYTES,
            max_orphan_nodes: MAX_ORPHAN_NODES,
        }
    }
}

/// Primary bottleneck classification for a frame or benchmark summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BottleneckKind {
    Balanced,
    CpuPhysicsBound,
    StreamingSpike,
    GpuRenderBound,
    ShadowPassHeavy,
    ShaderCompileStutter,
    PhysicsPairsSpike,
    MemoryOrLeakWarning,
}

impl BottleneckKind {
    /// Returns a concise display label suitable for HUD badges, CSV, and JSON.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::CpuPhysicsBound => "CpuPhysicsBound",
            Self::StreamingSpike => "StreamingSpike",
            Self::GpuRenderBound => "GpuRenderBound",
            Self::ShadowPassHeavy => "ShadowPassHeavy",
            Self::ShaderCompileStutter => "ShaderCompileStutter",
            Self::PhysicsPairsSpike => "PhysicsPairsSpike",
            Self::MemoryOrLeakWarning => "MemoryOrLeakWarning",
        }
    }
}

/// Traffic-light severity level for a [`BottleneckReport`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BottleneckSeverity {
    Ok,
    Warn,
    Critical,
}

impl BottleneckSeverity {
    /// Returns a short uppercase status string.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warn => "WARN",
            Self::Critical => "CRIT",
        }
    }
}

/// Result of grading a [`FrameSample`] against [`PerfBudgets`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BottleneckReport {
    pub kind: BottleneckKind,
    pub severity: BottleneckSeverity,
    pub primary_value: f32,
    pub hint: &'static str,
}

impl BottleneckReport {
    /// Nominal healthy report returned when no budget is exceeded.
    pub const BALANCED: Self = Self {
        kind: BottleneckKind::Balanced,
        severity: BottleneckSeverity::Ok,
        primary_value: 0.0,
        hint: "Within 60 FPS frame, physics, streaming, render, and memory budgets.",
    };
}

/// Classifies the highest-severity, highest-priority live bottleneck with zero allocations.
pub fn classify_bottleneck(sample: &FrameSample, budgets: &PerfBudgets) -> BottleneckReport {
    let mut best: Option<(BottleneckSeverity, u8, BottleneckReport)> = None;

    // Priority ranks: higher value wins ties of equal severity.
    if sample.pipeline_compile_delta >= budgets.shader_compile_spike_count {
        let sev = if sample.frame_ms > budgets.frame_budget_ms
            || sample.pipeline_compile_delta >= budgets.shader_compile_spike_count.saturating_mul(2)
        {
            BottleneckSeverity::Critical
        } else {
            BottleneckSeverity::Warn
        };
        consider_candidate(
            &mut best,
            sev,
            80,
            BottleneckKind::ShaderCompileStutter,
            sample.pipeline_compile_delta as f32,
            "Pre-warm shared materials/shaders at boot or avoid per-event material creation.",
        );
    }

    if sample.timings.stream_ms >= budgets.stream_spike_warn_ms {
        let sev = if sample.timings.stream_ms >= budgets.stream_spike_warn_ms * 2.0
            || sample.frame_ms > budgets.frame_budget_ms
        {
            BottleneckSeverity::Critical
        } else {
            BottleneckSeverity::Warn
        };
        consider_candidate(
            &mut best,
            sev,
            70,
            BottleneckKind::StreamingSpike,
            sample.timings.stream_ms,
            "Amortize chunk/landmark builds across ticks or move mesh generation off-thread.",
        );
    }

    if sample.timings.total_physics_ms >= budgets.physics_warn_ms {
        let sev = if sample.timings.total_physics_ms >= budgets.physics_crit_ms {
            BottleneckSeverity::Critical
        } else {
            BottleneckSeverity::Warn
        };
        consider_candidate(
            &mut best,
            sev,
            60,
            BottleneckKind::CpuPhysicsBound,
            sample.timings.total_physics_ms,
            "Inspect subsystem timings; tighten sleeping radii, pooling, or spatial queries.",
        );
    }

    if sample.gpu_available && sample.gpu_ms.is_finite() && sample.gpu_ms >= budgets.gpu_budget_ms {
        let sev = if sample.gpu_ms >= budgets.frame_budget_ms {
            BottleneckSeverity::Critical
        } else {
            BottleneckSeverity::Warn
        };
        consider_candidate(
            &mut best,
            sev,
            50,
            BottleneckKind::GpuRenderBound,
            sample.gpu_ms,
            "Profile GPU overdraw/lighting with F4; cut shadow cost, fillrate, or fragment shader work.",
        );
    }

    if sample.physics_collision_pairs >= budgets.collision_pairs_warn {
        let sev = if sample.physics_collision_pairs >= budgets.collision_pairs_warn.saturating_mul(2) {
            BottleneckSeverity::Critical
        } else {
            BottleneckSeverity::Warn
        };
        consider_candidate(
            &mut best,
            sev,
            40,
            BottleneckKind::PhysicsPairsSpike,
            sample.physics_collision_pairs as f32,
            "Simplify collision shapes, review layer masks, and sleep distant props/ragdolls.",
        );
    }

    if sample.draw_calls_total >= budgets.draw_call_budget / 2 && sample.draw_calls_shadow > 0 {
        let shadow_ratio = sample.draw_calls_shadow as f32 / sample.draw_calls_total.max(1) as f32;
        if shadow_ratio >= budgets.shadow_draw_call_ratio_warn {
            let sev = if sample.draw_calls_total > budgets.draw_call_budget {
                BottleneckSeverity::Critical
            } else {
                BottleneckSeverity::Warn
            };
            consider_candidate(
                &mut best,
                sev,
                30,
                BottleneckKind::ShadowPassHeavy,
                shadow_ratio,
                "Disable shadows on small props/foliage, tighten shadow distance, or lower cascade count.",
            );
        }
    }

    if sample.draw_calls_total > budgets.draw_call_budget {
        consider_candidate(
            &mut best,
            BottleneckSeverity::Warn,
            25,
            BottleneckKind::GpuRenderBound,
            sample.draw_calls_total as f32,
            "Batch repeated geometry with MultiMeshInstance3D and share materials across props.",
        );
    }

    if sample.orphan_node_count > budgets.max_orphan_nodes {
        consider_candidate(
            &mut best,
            BottleneckSeverity::Critical,
            20,
            BottleneckKind::MemoryOrLeakWarning,
            sample.orphan_node_count as f32,
            "Queue-free detached nodes on despawn/exit_tree; check ObjectDB for leaked instances.",
        );
    } else if sample.static_mem_bytes > budgets.static_mem_warn_bytes
        || sample.process_rss_bytes > budgets.process_rss_warn_bytes
    {
        let mem_mib = bytes_to_mib(sample.process_rss_bytes.max(sample.static_mem_bytes)) as f32;
        consider_candidate(
            &mut best,
            BottleneckSeverity::Warn,
            15,
            BottleneckKind::MemoryOrLeakWarning,
            mem_mib,
            "Audit cached meshes, textures, particle pools, and unloaded chunk teardown.",
        );
    }

    match best {
        Some((_, _, report)) => report,
        None => BottleneckReport::BALANCED,
    }
}

/// Converts a byte count to binary mebibytes (`MiB`).
pub fn bytes_to_mib(bytes: u64) -> f64 {
    bytes as f64 / BYTES_PER_MIB
}

/// Parses `VmRSS:` (in KiB) from Linux `/proc/self/status` text into bytes.
pub fn parse_proc_status_vm_rss_bytes(status: &str) -> Option<u64> {
    for line in status.lines() {
        let Some(rest) = line.strip_prefix("VmRSS:") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let value_kib = parts.next()?.parse::<u64>().ok()?;
        let unit = parts.next()?;
        if !unit.eq_ignore_ascii_case("kB") {
            return None;
        }
        return value_kib.checked_mul(BYTES_PER_KIB);
    }
    None
}

/// Reads Linux native process resident memory (`VmRSS:`) in bytes without heap allocations.
///
/// Returns `0` if `/proc/self/status` is unavailable or malformed (e.g. non-Linux platforms).
pub fn read_process_rss_bytes() -> u64 {
    let Ok(mut file) = File::open("/proc/self/status") else {
        return 0;
    };
    let mut buf = [0_u8; PROC_STATUS_BUF_BYTES];
    let mut filled = 0_usize;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => return 0,
        }
    }
    let Ok(text) = std::str::from_utf8(&buf[..filled]) else {
        return 0;
    };
    parse_proc_status_vm_rss_bytes(text).unwrap_or(0)
}

/// Appends one CSV row for `sample` directly into `out` (reusable buffer, zero extra alloc).
///
/// Non-finite GPU floats are emitted as empty fields so headless CSV files stay clean.
pub fn write_frame_csv_row(
    out: &mut String,
    sample: &FrameSample,
    phase: &str,
    bottleneck: BottleneckKind,
) {
    push_fmt(
        out,
        format_args!("{},{:.4},", sample.frame_index, sample.time_secs),
    );
    write_csv_field(out, phase);
    push_fmt(
        out,
        format_args!(
            ",{:.2},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},",
            sample.fps,
            sample.frame_ms,
            sample.godot_process_ms,
            sample.godot_physics_ms,
            sample.timings.stream_ms,
            sample.timings.ferret_ms,
            sample.timings.props_ms,
            sample.timings.npcs_ms,
            sample.timings.vehicles_ms,
            sample.timings.camera_ms,
            sample.timings.hud_ms,
            sample.timings.total_physics_ms,
            sample.timings.process_ms,
            u8::from(sample.gpu_available),
        ),
    );
    write_csv_opt_f32(out, sample.gpu_ms);
    out.push(',');
    write_csv_opt_f32(out, sample.render_cpu_ms);
    out.push(',');
    write_csv_opt_f32(out, sample.render_setup_cpu_ms);
    push_fmt(
        out,
        format_args!(
            ",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            sample.draw_calls_total,
            sample.draw_calls_visible,
            sample.draw_calls_shadow,
            sample.primitives_total,
            sample.primitives_visible,
            sample.primitives_shadow,
            sample.objects_in_frame,
            sample.vram_bytes,
            sample.texture_mem_bytes,
            sample.buffer_mem_bytes,
            sample.static_mem_bytes,
            sample.static_mem_max_bytes,
            sample.process_rss_bytes,
            sample.object_count,
            sample.resource_count,
            sample.node_count,
            sample.orphan_node_count,
            sample.pipeline_compiles.canvas,
            sample.pipeline_compiles.mesh,
            sample.pipeline_compiles.surface,
            sample.pipeline_compiles.draw,
            sample.pipeline_compiles.specialization,
            sample.pipeline_compile_delta,
            sample.physics_active_objects,
            sample.physics_collision_pairs,
            sample.physics_island_count,
            sample.audio_latency_ms,
            sample.world.chunks,
            sample.world.landmarks,
            sample.world.props,
            sample.world.npcs,
            sample.world.ragdolls,
            sample.world.particles,
            sample.world.registered_buildings,
            sample.world.loaded_buildings,
            sample.world.loaded_floors,
            sample.world.cached_floor_scenes,
            sample.world.total_realized_floors,
            sample.world.active_interior_lights,
            bottleneck.label(),
        ),
    );
}

/// Formats one CSV row into a newly allocated `String`.
pub fn format_frame_csv_row(
    sample: &FrameSample,
    phase: &str,
    bottleneck: BottleneckKind,
) -> String {
    let mut row = String::with_capacity(320);
    write_frame_csv_row(&mut row, sample, phase, bottleneck);
    row
}

/// Writes a JSON-escaped string (with surrounding double quotes) into `out`.
pub fn write_json_escaped(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => push_fmt(out, format_args!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Writes a finite `f32` rounded to 3 decimals, or `null` if `NaN`/`inf`.
pub fn write_json_f32(out: &mut String, value: f32) {
    if value.is_finite() {
        push_fmt(out, format_args!("{value:.3}"));
    } else {
        out.push_str("null");
    }
}

/// Writes a [`MetricStats`] object as valid JSON (`null` for unavailable floats).
pub fn write_metric_stats_json(out: &mut String, stats: &MetricStats) {
    push_fmt(out, format_args!("{{\"count\":{},\"last\":", stats.count));
    write_json_f32(out, stats.last);
    out.push_str(",\"min\":");
    write_json_f32(out, stats.min);
    out.push_str(",\"avg\":");
    write_json_f32(out, stats.avg);
    out.push_str(",\"p50\":");
    write_json_f32(out, stats.p50);
    out.push_str(",\"p95\":");
    write_json_f32(out, stats.p95);
    out.push_str(",\"p99\":");
    write_json_f32(out, stats.p99);
    out.push_str(",\"max\":");
    write_json_f32(out, stats.max);
    out.push('}');
}

/// Formats a single-frame telemetry snapshot, budgets, and bottleneck verdict as JSON.
pub fn format_frame_summary_json(
    sample: &FrameSample,
    budgets: &PerfBudgets,
    report: &BottleneckReport,
) -> String {
    let mut out = String::with_capacity(768);
    push_fmt(
        &mut out,
        format_args!(
            "{{\"frame_index\":{},\"time_secs\":{:.4},\"fps\":",
            sample.frame_index, sample.time_secs
        ),
    );
    write_json_f32(&mut out, sample.fps);
    out.push_str(",\"frame_ms\":");
    write_json_f32(&mut out, sample.frame_ms);
    out.push_str(",\"total_physics_ms\":");
    write_json_f32(&mut out, sample.timings.total_physics_ms);
    out.push_str(",\"stream_ms\":");
    write_json_f32(&mut out, sample.timings.stream_ms);
    push_fmt(
        &mut out,
        format_args!(",\"gpu_available\":{},\"gpu_ms\":", sample.gpu_available),
    );
    write_json_f32(&mut out, sample.gpu_ms);
    out.push_str(",\"render_cpu_ms\":");
    write_json_f32(&mut out, sample.render_cpu_ms);
    push_fmt(
        &mut out,
        format_args!(
            ",\"draw_calls_total\":{},\"draw_calls_visible\":{},\"draw_calls_shadow\":{},\"primitives_total\":{},\"vram_mib\":{:.2},\"static_mem_mib\":{:.2},\"process_rss_mib\":{:.2},\"orphan_node_count\":{},\"pipeline_compile_delta\":{},\"physics_active_objects\":{},\"physics_collision_pairs\":{},\"physics_island_count\":{},\"world\":{{\"chunks\":{},\"landmarks\":{},\"props\":{},\"npcs\":{},\"ragdolls\":{},\"particles\":{},\"registered_buildings\":{},\"loaded_buildings\":{},\"loaded_floors\":{},\"cached_floor_scenes\":{},\"total_realized_floors\":{},\"active_interior_lights\":{}}},\"budgets\":{{\"frame_budget_ms\":{:.3},\"physics_warn_ms\":{:.3},\"physics_crit_ms\":{:.3},\"gpu_budget_ms\":{:.3},\"stream_spike_warn_ms\":{:.3},\"draw_call_budget\":{},\"max_orphan_nodes\":{}}},\"bottleneck\":{{\"kind\":",
            sample.draw_calls_total,
            sample.draw_calls_visible,
            sample.draw_calls_shadow,
            sample.primitives_total,
            bytes_to_mib(sample.vram_bytes),
            bytes_to_mib(sample.static_mem_bytes),
            bytes_to_mib(sample.process_rss_bytes),
            sample.orphan_node_count,
            sample.pipeline_compile_delta,
            sample.physics_active_objects,
            sample.physics_collision_pairs,
            sample.physics_island_count,
            sample.world.chunks,
            sample.world.landmarks,
            sample.world.props,
            sample.world.npcs,
            sample.world.ragdolls,
            sample.world.particles,
            sample.world.registered_buildings,
            sample.world.loaded_buildings,
            sample.world.loaded_floors,
            sample.world.cached_floor_scenes,
            sample.world.total_realized_floors,
            sample.world.active_interior_lights,
            budgets.frame_budget_ms,
            budgets.physics_warn_ms,
            budgets.physics_crit_ms,
            budgets.gpu_budget_ms,
            budgets.stream_spike_warn_ms,
            budgets.draw_call_budget,
            budgets.max_orphan_nodes,
        ),
    );
    write_json_escaped(&mut out, report.kind.label());
    out.push_str(",\"severity\":");
    write_json_escaped(&mut out, report.severity.label());
    out.push_str(",\"primary_value\":");
    write_json_f32(&mut out, report.primary_value);
    out.push_str(",\"hint\":");
    write_json_escaped(&mut out, report.hint);
    out.push_str("}}");
    out
}

fn consider_candidate(
    best: &mut Option<(BottleneckSeverity, u8, BottleneckReport)>,
    severity: BottleneckSeverity,
    priority: u8,
    kind: BottleneckKind,
    primary_value: f32,
    hint: &'static str,
) {
    let replace = match best {
        None => true,
        Some((best_sev, best_prio, _)) => (severity, priority) > (*best_sev, *best_prio),
    };
    if replace {
        *best = Some((
            severity,
            priority,
            BottleneckReport {
                kind,
                severity,
                primary_value,
                hint,
            },
        ));
    }
}

fn percentile_sorted(sorted: &[f32], q: f64) -> f32 {
    if sorted.is_empty() {
        return f32::NAN;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = (pos - lo as f64) as f32;
    sorted[lo] + (sorted[hi] - sorted[lo]) * frac
}

fn write_csv_opt_f32(out: &mut String, value: f32) {
    if value.is_finite() {
        push_fmt(out, format_args!("{value:.3}"));
    }
}

fn write_csv_field(out: &mut String, value: &str) {
    let needs_quote = value.bytes().any(|b| matches!(b, b',' | b'"' | b'\n' | b'\r'));
    if !needs_quote {
        out.push_str(value);
        return;
    }
    out.push('"');
    for ch in value.chars() {
        if ch == '"' {
            out.push('"');
        }
        out.push(ch);
    }
    out.push('"');
}

fn push_fmt(out: &mut String, args: fmt::Arguments<'_>) {
    if out.write_fmt(args).is_err() {
        debug_assert!(false, "writing formatted telemetry into String cannot fail");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn ring_history_wrap_around_and_chronological_copy() {
        let mut ring = RingHistory::<4>::new();
        assert!(ring.is_empty());
        assert_eq!(ring.latest(), None);

        for v in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0] {
            ring.push(v);
        }

        assert_eq!(ring.len(), 4);
        assert_eq!(ring.latest(), Some(6.0));
        assert_eq!(ring.get_chronological(0), Some(3.0));
        assert_eq!(ring.get_chronological(3), Some(6.0));
        assert_eq!(ring.get_chronological(4), None);

        let mut slice = [0.0_f32; 3];
        assert_eq!(ring.copy_chronological(&mut slice), 3);
        assert_eq!(slice, [4.0, 5.0, 6.0]);

        ring.clear();
        assert!(ring.is_empty());
        assert!(!ring.stats().has_samples());
    }

    #[test]
    fn ring_history_percentiles_and_non_finite_filtering() {
        let mut ring = RingHistory::<101>::new();
        for i in 0..=100 {
            ring.push(i as f32);
        }
        let s = ring.stats();
        assert_eq!(s.count, 101);
        assert!(approx(s.min, 0.0, 1e-4));
        assert!(approx(s.max, 100.0, 1e-4));
        assert!(approx(s.avg, 50.0, 1e-4));
        assert!(approx(s.p50, 50.0, 1e-4));
        assert!(approx(s.p95, 95.0, 1e-4));
        assert!(approx(s.p99, 99.0, 1e-4));
        assert!(approx(s.last, 100.0, 1e-4));

        // Verify NaN/inf entries are ignored for summary stats while preserving latest NaN.
        let mut gpu = RingHistory::<4>::new();
        gpu.push(4.0);
        gpu.push(f32::NAN);
        gpu.push(8.0);
        gpu.push(f32::INFINITY);
        let gs = gpu.stats();
        assert_eq!(gs.count, 2);
        assert!(gs.last.is_nan());
        assert!(approx(gs.min, 4.0, 1e-4));
        assert!(approx(gs.avg, 6.0, 1e-4));
        assert!(approx(gs.p50, 6.0, 1e-4));
        assert!(approx(gs.max, 8.0, 1e-4));

        // All NaN behaves as empty stats.
        let mut headless = RingHistory::<4>::new();
        headless.push(f32::NAN);
        headless.push(f32::NAN);
        assert!(!headless.stats().has_samples());
    }

    #[test]
    fn bottleneck_classification_covers_every_variant() {
        let budgets = PerfBudgets::default();

        // Balanced
        let base = FrameSample {
            frame_ms: 10.0,
            gpu_available: true,
            gpu_ms: 6.0,
            timings: SubsystemTimings {
                total_physics_ms: 1.5,
                stream_ms: 0.5,
                ..SubsystemTimings::default()
            },
            draw_calls_total: 180,
            draw_calls_shadow: 40,
            process_rss_bytes: 256 * 1024 * 1024,
            ..FrameSample::default()
        };
        assert_eq!(classify_bottleneck(&base, &budgets).kind, BottleneckKind::Balanced);
        assert_eq!(classify_bottleneck(&base, &budgets).severity, BottleneckSeverity::Ok);

        // CpuPhysicsBound (Warn & Critical)
        let mut phys = base;
        phys.timings.total_physics_ms = 5.0;
        let r = classify_bottleneck(&phys, &budgets);
        assert_eq!(r.kind, BottleneckKind::CpuPhysicsBound);
        assert_eq!(r.severity, BottleneckSeverity::Warn);
        phys.timings.total_physics_ms = 9.2;
        assert_eq!(classify_bottleneck(&phys, &budgets).severity, BottleneckSeverity::Critical);

        // StreamingSpike
        let mut stream = base;
        stream.timings.stream_ms = 11.0;
        assert_eq!(classify_bottleneck(&stream, &budgets).kind, BottleneckKind::StreamingSpike);

        // GpuRenderBound (GPU ms and draw-call budget)
        let mut gpu = base;
        gpu.gpu_ms = 14.0;
        assert_eq!(classify_bottleneck(&gpu, &budgets).kind, BottleneckKind::GpuRenderBound);
        assert_eq!(classify_bottleneck(&gpu, &budgets).severity, BottleneckSeverity::Warn);
        gpu.gpu_ms = 18.0;
        assert_eq!(classify_bottleneck(&gpu, &budgets).severity, BottleneckSeverity::Critical);

        let mut draws = base;
        draws.draw_calls_total = 450;
        draws.draw_calls_shadow = 50;
        assert_eq!(classify_bottleneck(&draws, &budgets).kind, BottleneckKind::GpuRenderBound);

        // ShadowPassHeavy
        let mut shadow = base;
        shadow.draw_calls_total = 260;
        shadow.draw_calls_shadow = 150;
        assert_eq!(classify_bottleneck(&shadow, &budgets).kind, BottleneckKind::ShadowPassHeavy);

        // ShaderCompileStutter
        let mut shader = base;
        shader.pipeline_compile_delta = 4;
        assert_eq!(classify_bottleneck(&shader, &budgets).kind, BottleneckKind::ShaderCompileStutter);

        // PhysicsPairsSpike
        let mut pairs = base;
        pairs.physics_collision_pairs = 1800;
        assert_eq!(classify_bottleneck(&pairs, &budgets).kind, BottleneckKind::PhysicsPairsSpike);

        // MemoryOrLeakWarning (orphan critical, RSS warn)
        let mut orphan = base;
        orphan.orphan_node_count = 3;
        let or = classify_bottleneck(&orphan, &budgets);
        assert_eq!(or.kind, BottleneckKind::MemoryOrLeakWarning);
        assert_eq!(or.severity, BottleneckSeverity::Critical);

        let mut rss = base;
        rss.process_rss_bytes = PROCESS_RSS_WARN_BYTES + 1024;
        let rr = classify_bottleneck(&rss, &budgets);
        assert_eq!(rr.kind, BottleneckKind::MemoryOrLeakWarning);
        assert_eq!(rr.severity, BottleneckSeverity::Warn);
    }

    #[test]
    fn proc_status_vm_rss_parsing() {
        let sample = "Name:\tGodot\nVmSize:\t  4123456 kB\nVmRSS:\t   524288 kB\nThreads:\t12\n";
        assert_eq!(parse_proc_status_vm_rss_bytes(sample), Some(524_288 * 1024));
        assert_eq!(parse_proc_status_vm_rss_bytes("Name:\tGodot\n"), None);
        assert_eq!(parse_proc_status_vm_rss_bytes("VmRSS:\tabc kB\n"), None);
        assert_eq!(parse_proc_status_vm_rss_bytes("VmRSS:\t100 MB\n"), None);

        #[cfg(target_os = "linux")]
        assert!(read_process_rss_bytes() > 0);
    }

    #[test]
    fn csv_and_json_formatting_match_schema_and_handle_headless_nan() {
        let sample = FrameSample {
            frame_index: 42,
            time_secs: 1.25,
            fps: 60.0,
            frame_ms: 16.5,
            timings: SubsystemTimings {
                stream_ms: 0.4,
                total_physics_ms: 2.1,
                ..SubsystemTimings::default()
            },
            gpu_available: false,
            gpu_ms: f32::NAN,
            render_cpu_ms: f32::NAN,
            render_setup_cpu_ms: f32::NAN,
            pipeline_compiles: PipelineCompiles {
                canvas: 1,
                mesh: 2,
                surface: 3,
                draw: 4,
                specialization: 5,
            },
            pipeline_compile_delta: 2,
            world: WorldCounts {
                chunks: 25,
                landmarks: 3,
                props: 120,
                npcs: 18,
                ragdolls: 2,
                particles: 40,
                registered_buildings: 60,
                loaded_buildings: 4,
                loaded_floors: 12,
                cached_floor_scenes: 8,
                total_realized_floors: 210,
                active_interior_lights: 5,
            },
            ..FrameSample::default()
        };

        let row = format_frame_csv_row(&sample, "rural_orchard", BottleneckKind::Balanced);
        assert_eq!(
            FRAME_CSV_HEADER.split(',').count(),
            row.split(',').count(),
            "CSV header and row column counts must match"
        );
        assert!(row.ends_with(",Balanced"));
        assert!(row.contains(",0,,,,"));

        // Ensure commas/quotes inside phase strings are escaped safely.
        let mut escaped_row = String::new();
        write_frame_csv_row(&mut escaped_row, &sample, "a,\"b\"", BottleneckKind::Balanced);
        assert!(escaped_row.contains("\"a,\"\"b\"\"\""));

        let budgets = PerfBudgets::default();
        let report = classify_bottleneck(&sample, &budgets);
        let json = format_frame_summary_json(&sample, &budgets, &report);
        assert!(json.contains("\"frame_index\":42"));
        assert!(json.contains("\"gpu_available\":false"));
        assert!(json.contains("\"gpu_ms\":null"));
        assert!(json.contains("\"kind\":\"Balanced\""));
        assert!(json.contains("\"chunks\":25"));
        assert!(json.contains("\"registered_buildings\":60"));
        assert!(json.contains("\"active_interior_lights\":5"));

        let mut stats_json = String::new();
        write_metric_stats_json(&mut stats_json, &MetricStats::EMPTY);
        assert_eq!(
            stats_json,
            "{\"count\":0,\"last\":null,\"min\":null,\"avg\":null,\"p50\":null,\"p95\":null,\"p99\":null,\"max\":null}"
        );
    }
}
