//! Runtime performance telemetry, bottleneck classification, `F3` overlay, and `--perf-bench` harness.
//!
//! Pure Rust math, rolling stats, budgets, serializers, and benchmark scheduling live in `metrics`
//! and `bench`; thin GDExtension wrappers live in `collector` and `overlay`.

pub mod bench;
pub mod collector;
pub mod metrics;
pub mod overlay;

pub use bench::{
    BENCH_PHASE_COUNT, BENCH_SCHEMA_VERSION, BENCH_TOTAL_FRAMES, BenchCameraPose, BenchCommand,
    PerfBenchRunner,
};
pub use collector::PerfCollector;
pub use metrics::{
    BottleneckKind, BottleneckReport, BottleneckSeverity, COLLISION_PAIRS_WARN, DRAW_CALL_BUDGET,
    FRAME_BUDGET_MS, FRAME_CSV_HEADER, FrameSample, GPU_BUDGET_MS, HALF_FRAME_BUDGET_MS,
    MAX_ORPHAN_NODES, MetricStats, PHYSICS_CRIT_MS, PHYSICS_WARN_MS, PROCESS_RSS_WARN_BYTES,
    PerfBudgets, PerfHistory, PipelineCompiles, RSS_SAMPLE_INTERVAL_SECS, RingHistory,
    SHADER_COMPILE_SPIKE_COUNT, SHADOW_DRAW_CALL_RATIO_WARN, STATIC_MEM_WARN_BYTES,
    STREAM_SPIKE_WARN_MS, SubsystemTimings, TARGET_FPS, TELEMETRY_HISTORY_CAP, WorldCounts,
    bytes_to_mib, classify_bottleneck, format_frame_csv_row, format_frame_summary_json,
    parse_proc_status_vm_rss_bytes, read_process_rss_bytes, write_frame_csv_row,
    write_json_escaped, write_json_f32, write_metric_stats_json,
};
pub use overlay::{DebugOverlay, DebugOverlayMode};
