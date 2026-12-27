//! Deterministic 6-phase `--perf-bench <output_dir>` tour and CSV/JSON report writer.
//!
//! Pure Rust state machine (zero Godot node ownership) so benchmark scheduling, streaming-spike
//! ranking, and report serialization remain decoupled from `FrizzyFoeGame`. Coordinates match the
//! `4.0 x 2.2 km` master island layout and stress Rural -> Rurban -> Suburban -> Urban streaming.

use crate::debug::metrics::{
    BottleneckKind, BottleneckSeverity, FRAME_CSV_HEADER, FrameSample, MetricStats, PerfBudgets,
    RingHistory, bytes_to_mib, classify_bottleneck, write_frame_csv_row, write_json_escaped,
    write_json_f32, write_metric_stats_json,
};
use crate::world::landmarks::LandmarkId;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// Version tag emitted in `summary.json`.
pub const BENCH_SCHEMA_VERSION: u32 = 1;

/// Number of deterministic benchmark phases.
pub const BENCH_PHASE_COUNT: usize = 6;

/// Frames captured per static landmark phase (`90` frames = `1.5 s` at `60 Hz`).
const STATIC_PHASE_FRAMES: u32 = 90;

/// Frames captured during the high-speed eastbound biome streaming sprint (`2.5 s` at `60 Hz`).
const SPRINT_PHASE_FRAMES: u32 = 150;

/// Total recorded frames across all 6 phases (`5 * 90 + 150 = 600`).
pub const BENCH_TOTAL_FRAMES: usize = (STATIC_PHASE_FRAMES as usize) * 5 + (SPRINT_PHASE_FRAMES as usize);

/// Start X coordinate for the eastbound sprint (Rural dry land west of Rurban belt).
const SPRINT_START_X_M: f32 = -460.0;

/// End X coordinate for the eastbound sprint (Urban district, `1320 m` / `8.25` chunks traversed).
const SPRINT_END_X_M: f32 = 860.0;

/// Constant Z coordinate keeping the streaming sprint safely on dry land north of `river_main` (`z >= 120 m`) and `CoveredBridge` (`z = 225 m`).
const SPRINT_Z_M: f32 = -160.0;

/// Facing yaw in radians for `+X` eastbound motion (`forward = (sin(yaw), 0, cos(yaw))`).
const SPRINT_EAST_YAW_RAD: f32 = std::f32::consts::FRAC_PI_2;

/// Number of worst single-frame streaming spikes included in `summary.json`.
const MAX_STREAMING_SPIKES: usize = 5;

/// Capacity of per-phase rolling stats window (fits the longest phase without truncation).
const PHASE_STATS_CAP: usize = 160;

#[derive(Clone, Copy)]
struct PhaseSpec {
    name: &'static str,
    frames: u32,
}

const BENCH_PHASES: [PhaseSpec; BENCH_PHASE_COUNT] = [
    PhaseSpec {
        name: "rural_orchard",
        frames: STATIC_PHASE_FRAMES,
    },
    PhaseSpec {
        name: "city_art_museum",
        frames: STATIC_PHASE_FRAMES,
    },
    PhaseSpec {
        name: "megalopolis_skyline",
        frames: STATIC_PHASE_FRAMES,
    },
    PhaseSpec {
        name: "suburban_ragdoll",
        frames: STATIC_PHASE_FRAMES,
    },
    PhaseSpec {
        name: "frontier_mountains",
        frames: STATIC_PHASE_FRAMES,
    },
    PhaseSpec {
        name: "streaming_sprint",
        frames: SPRINT_PHASE_FRAMES,
    },
];

/// Camera pose requested by a benchmark frame.
#[derive(Debug, Clone, Copy)]
pub enum BenchCameraPose {
    /// Release camera override so the orbit camera follows the ferret normally.
    FollowPlayer,
    /// Fixed camera relative to a landmark origin `(local_pos, local_look_at)`.
    LandmarkLocal {
        landmark: LandmarkId,
        pos: [f32; 3],
        look_at: [f32; 3],
    },
    /// Fixed world-space camera `(world_pos, world_look_at)`.
    World {
        pos: [f32; 3],
        look_at: [f32; 3],
    },
}

/// Declarative per-frame instruction emitted by [`PerfBenchRunner::next_command`].
#[derive(Debug, Clone, Copy)]
pub struct BenchCommand {
    pub phase_name: &'static str,
    pub phase_index: usize,
    pub phase_frame: u32,
    pub teleport_landmark: Option<LandmarkId>,
    pub ferret_local_pose: Option<(LandmarkId, [f32; 3], f32)>,
    pub camera_pose: Option<BenchCameraPose>,
    pub trigger_attack: bool,
    pub enter_ragdoll_impulse: Option<[f32; 3]>,
    pub recover_ragdoll: bool,
    pub equip_roller_skates: bool,
    /// Optional `(x_m, z_m, yaw_rad)` ground-hugging sprint target used during `streaming_sprint`.
    pub sprint_target_xz: Option<(f32, f32, f32)>,
    pub move_input_world: [f32; 3],
}

#[derive(Clone, Copy)]
struct BenchRecord {
    phase_index: usize,
    phase_name: &'static str,
    sample: FrameSample,
    kind: BottleneckKind,
    severity: BottleneckSeverity,
    primary_value: f32,
}

struct PhaseSummary {
    name: &'static str,
    frame_count: usize,
    frame_ms: MetricStats,
    physics_ms: MetricStats,
    stream_ms: MetricStats,
    gpu_ms: MetricStats,
    render_cpu_ms: MetricStats,
    draw_calls_total: MetricStats,
    draw_calls_visible: MetricStats,
    draw_calls_shadow: MetricStats,
    primitives_max: u64,
    vram_peak_mib: f64,
    rss_peak_mib: f64,
    max_orphans: u32,
    shader_compiles: u32,
    physics_pairs_max: u32,
    worst_stream_spike_ms: f32,
    worst_frame_ms: f32,
    worst_bottleneck: BottleneckKind,
}

struct BottleneckTally {
    kind: BottleneckKind,
    count: usize,
    worst_severity: BottleneckSeverity,
    worst_value: f32,
    hint: &'static str,
}

struct OverallAggregate {
    total_frames: usize,
    gpu_available: bool,
    frame_ms: MetricStats,
    physics_ms: MetricStats,
    stream_ms: MetricStats,
    gpu_ms: MetricStats,
    draw_calls_total: MetricStats,
    draw_calls_shadow: MetricStats,
    vram_peak_mib: f64,
    rss_peak_mib: f64,
    max_orphans: u32,
    boot_shader_compiles: u32,
    total_shader_compiles: u32,
    worst_stream_spike_ms: f32,
    budget_failures: Vec<String>,
}

/// Drives the deterministic 6-phase `--perf-bench` run and writes `frames.csv` + `summary.json`.
pub struct PerfBenchRunner {
    output_dir: String,
    budgets: PerfBudgets,
    phase_index: usize,
    phase_frame: u32,
    records: Vec<BenchRecord>,
    pending_phase_index: usize,
    pending_phase_name: &'static str,
    boot_shader_compiles: u32,
    finished: bool,
}

impl PerfBenchRunner {
    /// Creates a new benchmark runner writing reports to `output_dir`.
    pub fn new(output_dir: String, budgets: PerfBudgets) -> Self {
        Self {
            output_dir,
            budgets,
            phase_index: 0,
            phase_frame: 0,
            records: Vec::with_capacity(BENCH_TOTAL_FRAMES),
            pending_phase_index: 0,
            pending_phase_name: BENCH_PHASES[0].name,
            boot_shader_compiles: 0,
            finished: false,
        }
    }

    /// Records shader pipeline compilations observed during startup prewarm before phase 0 begins.
    pub fn set_boot_shader_compiles(&mut self, count: u32) {
        self.boot_shader_compiles = count;
    }

    /// Returns the configured report output directory.
    pub fn output_dir(&self) -> &str {
        &self.output_dir
    }

    /// Returns `true` once all 6 phases have completed.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Returns the name of the active (or final completed) phase.
    pub fn current_phase_name(&self) -> &'static str {
        if self.phase_index < BENCH_PHASE_COUNT {
            BENCH_PHASES[self.phase_index].name
        } else {
            BENCH_PHASES[BENCH_PHASE_COUNT - 1].name
        }
    }

    /// Returns the number of frame samples recorded so far.
    pub fn recorded_frames(&self) -> usize {
        self.records.len()
    }

    /// Advances the benchmark schedule and returns the next frame command, or `None` when finished.
    pub fn next_command(&mut self) -> Option<BenchCommand> {
        if self.finished {
            return None;
        }
        let spec = BENCH_PHASES[self.phase_index];
        let cmd = build_phase_command(self.phase_index, self.phase_frame, spec.name, spec.frames);
        self.pending_phase_index = self.phase_index;
        self.pending_phase_name = spec.name;

        self.phase_frame += 1;
        if self.phase_frame >= spec.frames {
            self.phase_frame = 0;
            self.phase_index += 1;
            if self.phase_index >= BENCH_PHASE_COUNT {
                self.finished = true;
            }
        }
        Some(cmd)
    }

    /// Records the measured [`FrameSample`] produced for the most recently issued command.
    pub fn record_sample(&mut self, sample: FrameSample) {
        let report = classify_bottleneck(&sample, &self.budgets);
        self.records.push(BenchRecord {
            phase_index: self.pending_phase_index,
            phase_name: self.pending_phase_name,
            sample,
            kind: report.kind,
            severity: report.severity,
            primary_value: report.primary_value,
        });
    }

    /// Writes `<output_dir>/frames.csv` and `<output_dir>/summary.json` and returns a concise stdout summary.
    pub fn finish_and_write(&self) -> Result<String, String> {
        let out_dir = Path::new(&self.output_dir);
        fs::create_dir_all(out_dir)
            .map_err(|e| format!("failed to create perf bench output dir '{}': {e}", self.output_dir))?;

        let csv = self.format_csv();
        let csv_path = out_dir.join("frames.csv");
        fs::write(&csv_path, &csv)
            .map_err(|e| format!("failed to write '{}': {e}", csv_path.display()))?;

        let phases = self.summarize_phases();
        let overall = self.summarize_overall();
        let spikes = self.rank_streaming_spikes();
        let bottlenecks = self.rank_bottlenecks();
        let json = build_summary_json(&self.budgets, &overall, &phases, &spikes, &bottlenecks);
        let json_path = out_dir.join("summary.json");
        fs::write(&json_path, &json)
            .map_err(|e| format!("failed to write '{}': {e}", json_path.display()))?;

        Ok(format_stdout_summary(
            &self.output_dir,
            &overall,
            &phases,
            &bottlenecks,
        ))
    }

    /// Formats all recorded samples as CSV matching [`FRAME_CSV_HEADER`].
    pub fn format_csv(&self) -> String {
        let mut out = String::with_capacity(self.records.len() * 256 + FRAME_CSV_HEADER.len() + 4);
        out.push_str(FRAME_CSV_HEADER);
        out.push('\n');
        for rec in &self.records {
            write_frame_csv_row(&mut out, &rec.sample, rec.phase_name, rec.kind);
            out.push('\n');
        }
        out
    }

    /// Formats the complete benchmark summary document as JSON.
    pub fn format_summary_json(&self) -> String {
        let phases = self.summarize_phases();
        let overall = self.summarize_overall();
        let spikes = self.rank_streaming_spikes();
        let bottlenecks = self.rank_bottlenecks();
        build_summary_json(&self.budgets, &overall, &phases, &spikes, &bottlenecks)
    }

    fn summarize_phases(&self) -> Vec<PhaseSummary> {
        let mut summaries = Vec::with_capacity(BENCH_PHASE_COUNT);
        for (pidx, spec) in BENCH_PHASES.iter().enumerate() {
            let mut frame_ring = RingHistory::<PHASE_STATS_CAP>::new();
            let mut phys_ring = RingHistory::<PHASE_STATS_CAP>::new();
            let mut stream_ring = RingHistory::<PHASE_STATS_CAP>::new();
            let mut gpu_ring = RingHistory::<PHASE_STATS_CAP>::new();
            let mut render_cpu_ring = RingHistory::<PHASE_STATS_CAP>::new();
            let mut dc_total_ring = RingHistory::<PHASE_STATS_CAP>::new();
            let mut dc_vis_ring = RingHistory::<PHASE_STATS_CAP>::new();
            let mut dc_shd_ring = RingHistory::<PHASE_STATS_CAP>::new();

            let mut frame_count = 0usize;
            let mut primitives_max = 0u64;
            let mut vram_peak_bytes = 0u64;
            let mut rss_peak_bytes = 0u64;
            let mut max_orphans = 0u32;
            let mut shader_compiles = 0u32;
            let mut physics_pairs_max = 0u32;
            let mut worst_stream_spike_ms = 0.0f32;
            let mut worst_frame_ms = 0.0f32;
            let mut worst_severity = BottleneckSeverity::Ok;
            let mut worst_bottleneck = BottleneckKind::Balanced;

            for rec in self.records.iter().filter(|r| r.phase_index == pidx) {
                let s = &rec.sample;
                frame_count += 1;
                frame_ring.push(s.frame_ms);
                phys_ring.push(s.timings.total_physics_ms);
                stream_ring.push(s.timings.stream_ms);
                if s.gpu_available {
                    gpu_ring.push(s.gpu_ms);
                    render_cpu_ring.push(s.render_cpu_ms);
                }
                dc_total_ring.push(s.draw_calls_total as f32);
                dc_vis_ring.push(s.draw_calls_visible as f32);
                dc_shd_ring.push(s.draw_calls_shadow as f32);

                primitives_max = primitives_max.max(s.primitives_total);
                vram_peak_bytes = vram_peak_bytes.max(s.vram_bytes);
                rss_peak_bytes = rss_peak_bytes.max(s.process_rss_bytes);
                max_orphans = max_orphans.max(s.orphan_node_count);
                shader_compiles = shader_compiles.saturating_add(s.pipeline_compile_delta);
                physics_pairs_max = physics_pairs_max.max(s.physics_collision_pairs);
                if s.timings.stream_ms > worst_stream_spike_ms {
                    worst_stream_spike_ms = s.timings.stream_ms;
                }
                if s.frame_ms > worst_frame_ms {
                    worst_frame_ms = s.frame_ms;
                }
                if severity_rank(rec.severity) > severity_rank(worst_severity)
                    || (rec.severity == worst_severity && rec.kind != BottleneckKind::Balanced && worst_bottleneck == BottleneckKind::Balanced)
                {
                    worst_severity = rec.severity;
                    worst_bottleneck = rec.kind;
                }
            }

            summaries.push(PhaseSummary {
                name: spec.name,
                frame_count,
                frame_ms: frame_ring.stats(),
                physics_ms: phys_ring.stats(),
                stream_ms: stream_ring.stats(),
                gpu_ms: gpu_ring.stats(),
                render_cpu_ms: render_cpu_ring.stats(),
                draw_calls_total: dc_total_ring.stats(),
                draw_calls_visible: dc_vis_ring.stats(),
                draw_calls_shadow: dc_shd_ring.stats(),
                primitives_max,
                vram_peak_mib: bytes_to_mib(vram_peak_bytes),
                rss_peak_mib: bytes_to_mib(rss_peak_bytes),
                max_orphans,
                shader_compiles,
                physics_pairs_max,
                worst_stream_spike_ms,
                worst_frame_ms,
                worst_bottleneck,
            });
        }
        summaries
    }

    fn summarize_overall(&self) -> OverallAggregate {
        let mut frame_vals = Vec::with_capacity(self.records.len());
        let mut phys_vals = Vec::with_capacity(self.records.len());
        let mut stream_vals = Vec::with_capacity(self.records.len());
        let mut gpu_vals = Vec::with_capacity(self.records.len());
        let mut dc_total_vals = Vec::with_capacity(self.records.len());
        let mut dc_shadow_vals = Vec::with_capacity(self.records.len());

        let mut gpu_available = false;
        let mut vram_peak_bytes = 0u64;
        let mut rss_peak_bytes = 0u64;
        let mut max_orphans = 0u32;
        let mut total_shader_compiles = 0u32;
        let mut worst_stream_spike_ms = 0.0f32;

        for rec in &self.records {
            let s = &rec.sample;
            frame_vals.push(s.frame_ms);
            phys_vals.push(s.timings.total_physics_ms);
            stream_vals.push(s.timings.stream_ms);
            if s.gpu_available {
                gpu_available = true;
                gpu_vals.push(s.gpu_ms);
            }
            dc_total_vals.push(s.draw_calls_total as f32);
            dc_shadow_vals.push(s.draw_calls_shadow as f32);
            vram_peak_bytes = vram_peak_bytes.max(s.vram_bytes);
            rss_peak_bytes = rss_peak_bytes.max(s.process_rss_bytes);
            max_orphans = max_orphans.max(s.orphan_node_count);
            total_shader_compiles = total_shader_compiles.saturating_add(s.pipeline_compile_delta);
            if s.timings.stream_ms > worst_stream_spike_ms {
                worst_stream_spike_ms = s.timings.stream_ms;
            }
        }

        let frame_ms = compute_vec_stats(&mut frame_vals);
        let physics_ms = compute_vec_stats(&mut phys_vals);
        let stream_ms = compute_vec_stats(&mut stream_vals);
        let gpu_ms = compute_vec_stats(&mut gpu_vals);
        let draw_calls_total = compute_vec_stats(&mut dc_total_vals);
        let draw_calls_shadow = compute_vec_stats(&mut dc_shadow_vals);

        let mut budget_failures = Vec::new();
        if frame_ms.has_samples() && frame_ms.p95 > self.budgets.frame_budget_ms {
            budget_failures.push(format!(
                "frame_ms p95 {:.2} ms > {:.2} ms",
                frame_ms.p95, self.budgets.frame_budget_ms
            ));
        }
        if physics_ms.has_samples() && physics_ms.p95 > self.budgets.physics_warn_ms {
            budget_failures.push(format!(
                "physics_ms p95 {:.2} ms > {:.2} ms",
                physics_ms.p95, self.budgets.physics_warn_ms
            ));
        }
        if gpu_available && gpu_ms.has_samples() && gpu_ms.p95 > self.budgets.gpu_budget_ms {
            budget_failures.push(format!(
                "gpu_ms p95 {:.2} ms > {:.2} ms",
                gpu_ms.p95, self.budgets.gpu_budget_ms
            ));
        }
        if worst_stream_spike_ms > self.budgets.stream_spike_warn_ms {
            budget_failures.push(format!(
                "worst stream_ms {:.2} ms > {:.2} ms",
                worst_stream_spike_ms, self.budgets.stream_spike_warn_ms
            ));
        }
        if draw_calls_total.has_samples() && draw_calls_total.p95 > self.budgets.draw_call_budget as f32 {
            budget_failures.push(format!(
                "draw_calls p95 {:.0} > {}",
                draw_calls_total.p95, self.budgets.draw_call_budget
            ));
        }
        if max_orphans > self.budgets.max_orphan_nodes {
            budget_failures.push(format!(
                "orphan_nodes max {} > {}",
                max_orphans, self.budgets.max_orphan_nodes
            ));
        }
        if rss_peak_bytes > self.budgets.process_rss_warn_bytes {
            budget_failures.push(format!(
                "process_rss peak {:.1} MiB > {:.1} MiB",
                bytes_to_mib(rss_peak_bytes),
                bytes_to_mib(self.budgets.process_rss_warn_bytes)
            ));
        }

        OverallAggregate {
            total_frames: self.records.len(),
            gpu_available,
            frame_ms,
            physics_ms,
            stream_ms,
            gpu_ms,
            draw_calls_total,
            draw_calls_shadow,
            vram_peak_mib: bytes_to_mib(vram_peak_bytes),
            rss_peak_mib: bytes_to_mib(rss_peak_bytes),
            max_orphans,
            boot_shader_compiles: self.boot_shader_compiles,
            total_shader_compiles,
            worst_stream_spike_ms,
            budget_failures,
        }
    }

    fn rank_streaming_spikes(&self) -> Vec<&BenchRecord> {
        let mut sorted: Vec<&BenchRecord> = self
            .records
            .iter()
            .filter(|r| r.sample.timings.stream_ms > 0.0)
            .collect();
        sorted.sort_by(|a, b| {
            b.sample
                .timings
                .stream_ms
                .total_cmp(&a.sample.timings.stream_ms)
        });
        sorted.truncate(MAX_STREAMING_SPIKES);
        sorted
    }

    fn rank_bottlenecks(&self) -> Vec<BottleneckTally> {
        let mut tallies: Vec<BottleneckTally> = Vec::new();
        for rec in &self.records {
            if rec.kind == BottleneckKind::Balanced {
                continue;
            }
            let report = classify_bottleneck(&rec.sample, &self.budgets);
            if let Some(existing) = tallies.iter_mut().find(|t| t.kind == rec.kind) {
                existing.count += 1;
                if severity_rank(rec.severity) > severity_rank(existing.worst_severity) {
                    existing.worst_severity = rec.severity;
                }
                if rec.primary_value > existing.worst_value {
                    existing.worst_value = rec.primary_value;
                }
            } else {
                tallies.push(BottleneckTally {
                    kind: rec.kind,
                    count: 1,
                    worst_severity: rec.severity,
                    worst_value: rec.primary_value,
                    hint: report.hint,
                });
            }
        }
        tallies.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| severity_rank(b.worst_severity).cmp(&severity_rank(a.worst_severity)))
        });
        tallies
    }
}

fn build_phase_command(
    phase_index: usize,
    phase_frame: u32,
    phase_name: &'static str,
    phase_len: u32,
) -> BenchCommand {
    let mut cmd = BenchCommand {
        phase_name,
        phase_index,
        phase_frame,
        teleport_landmark: None,
        ferret_local_pose: None,
        camera_pose: None,
        trigger_attack: false,
        enter_ragdoll_impulse: None,
        recover_ragdoll: false,
        equip_roller_skates: false,
        sprint_target_xz: None,
        move_input_world: [0.0, 0.0, 0.0],
    };

    match phase_index {
        // 1. Apple Orchard & Farm Market
        0 => {
            if phase_frame == 0 {
                let lm = LandmarkId::AppleOrchardMarket;
                cmd.teleport_landmark = Some(lm);
                cmd.recover_ragdoll = true;
                cmd.ferret_local_pose = Some((lm, [1.5, 0.4, 14.5], 1.1));
                cmd.camera_pose = Some(BenchCameraPose::LandmarkLocal {
                    landmark: lm,
                    pos: [12.0, 5.5, 24.0],
                    look_at: [-6.0, 3.5, 2.0],
                });
            }
        }
        // 2. City Art Museum + chaos attack impulse
        1 => {
            if phase_frame == 0 {
                let lm = LandmarkId::CityArtMuseum;
                cmd.teleport_landmark = Some(lm);
                cmd.recover_ragdoll = true;
                cmd.ferret_local_pose = Some((lm, [-1.8, 0.5, 0.2], 0.65));
                cmd.camera_pose = Some(BenchCameraPose::LandmarkLocal {
                    landmark: lm,
                    pos: [-0.4, 2.4, -5.8],
                    look_at: [0.0, 2.1, 6.0],
                });
            } else if phase_frame == 12 {
                cmd.trigger_attack = true;
            }
        }
        // 3. Megalopolis Skyline / Bay Vista
        2 => {
            if phase_frame == 0 {
                cmd.teleport_landmark = Some(LandmarkId::ObservationDome);
                cmd.recover_ragdoll = true;
                cmd.camera_pose = Some(BenchCameraPose::World {
                    pos: [920.0, 145.0, 360.0],
                    look_at: [1520.0, 24.0, -180.0],
                });
            }
        }
        // 4. Suburban Cul-de-Sacs & Pools + ferret ragdoll flop
        3 => {
            if phase_frame == 0 {
                let lm = LandmarkId::CulDeSacsPools;
                cmd.teleport_landmark = Some(lm);
                cmd.recover_ragdoll = true;
                cmd.ferret_local_pose = Some((lm, [0.0, 1.2, 10.0], 0.3));
                cmd.camera_pose = Some(BenchCameraPose::LandmarkLocal {
                    landmark: lm,
                    pos: [-16.0, 11.0, 32.0],
                    look_at: [0.0, 2.0, -2.0],
                });
            } else if phase_frame == 10 {
                cmd.enter_ragdoll_impulse = Some([2.5, 5.5, 3.0]);
            }
        }
        // 5. Frontier Mountains (Fire Lookout terrain & panoramic vista)
        4 => {
            if phase_frame == 0 {
                let lm = LandmarkId::FireLookout;
                cmd.teleport_landmark = Some(lm);
                cmd.recover_ragdoll = true;
                cmd.ferret_local_pose = Some((lm, [0.0, 0.5, 14.0], 0.4));
                cmd.camera_pose = Some(BenchCameraPose::LandmarkLocal {
                    landmark: lm,
                    pos: [-18.0, 14.0, 34.0],
                    look_at: [4.0, 4.0, -2.0],
                });
            }
        }
        // 6. High-speed eastbound roller-skate streaming sprint (Rural -> Rurban -> Suburban -> Urban)
        _ => {
            let denom = (phase_len.saturating_sub(1)).max(1) as f32;
            let t = (phase_frame as f32 / denom).clamp(0.0, 1.0);
            let x = SPRINT_START_X_M + (SPRINT_END_X_M - SPRINT_START_X_M) * t;
            if phase_frame == 0 {
                cmd.recover_ragdoll = true;
                cmd.equip_roller_skates = true;
                cmd.camera_pose = Some(BenchCameraPose::FollowPlayer);
            }
            cmd.sprint_target_xz = Some((x, SPRINT_Z_M, SPRINT_EAST_YAW_RAD));
            cmd.move_input_world = [1.0, 0.0, 0.0];
        }
    }
    cmd
}

fn severity_rank(severity: BottleneckSeverity) -> u8 {
    match severity {
        BottleneckSeverity::Ok => 0,
        BottleneckSeverity::Warn => 1,
        BottleneckSeverity::Critical => 2,
    }
}

fn compute_vec_stats(values: &mut Vec<f32>) -> MetricStats {
    values.retain(|v| v.is_finite());
    if values.is_empty() {
        return MetricStats::EMPTY;
    }
    let last = values[values.len() - 1];
    let mut sum = 0.0f64;
    for &v in values.iter() {
        sum += v as f64;
    }
    let avg = (sum / values.len() as f64) as f32;
    values.sort_by(|a, b| a.total_cmp(b));
    let n = values.len();
    let max_idx = n - 1;
    let pick = |pct: f32| -> f32 {
        let idx = ((max_idx as f32) * pct).round() as usize;
        values[idx.min(max_idx)]
    };
    MetricStats {
        count: n,
        last,
        min: values[0],
        avg,
        p50: pick(0.50),
        p95: pick(0.95),
        p99: pick(0.99),
        max: values[max_idx],
    }
}

fn build_summary_json(
    budgets: &PerfBudgets,
    overall: &OverallAggregate,
    phases: &[PhaseSummary],
    spikes: &[&BenchRecord],
    bottlenecks: &[BottleneckTally],
) -> String {
    let mut out = String::with_capacity(8192);
    out.push_str("{\n");
    write_fmt(
        &mut out,
        format_args!("  \"schema_version\": {BENCH_SCHEMA_VERSION},\n"),
    );
    write_fmt(
        &mut out,
        format_args!("  \"total_frames\": {},\n", overall.total_frames),
    );
    write_fmt(
        &mut out,
        format_args!("  \"gpu_available\": {},\n", overall.gpu_available),
    );

    // Budgets
    out.push_str("  \"budgets\": {\n");
    out.push_str("    \"frame_budget_ms\": ");
    write_json_f32(&mut out, budgets.frame_budget_ms);
    out.push_str(",\n    \"physics_warn_ms\": ");
    write_json_f32(&mut out, budgets.physics_warn_ms);
    out.push_str(",\n    \"physics_crit_ms\": ");
    write_json_f32(&mut out, budgets.physics_crit_ms);
    out.push_str(",\n    \"gpu_budget_ms\": ");
    write_json_f32(&mut out, budgets.gpu_budget_ms);
    out.push_str(",\n    \"stream_spike_warn_ms\": ");
    write_json_f32(&mut out, budgets.stream_spike_warn_ms);
    write_fmt(
        &mut out,
        format_args!(
            ",\n    \"draw_call_budget\": {},\n    \"max_orphan_nodes\": {},\n    \"process_rss_warn_mib\": {:.2}\n  }},\n",
            budgets.draw_call_budget,
            budgets.max_orphan_nodes,
            bytes_to_mib(budgets.process_rss_warn_bytes),
        ),
    );

    // Overall summary
    out.push_str("  \"overall\": {\n");
    write_fmt(
        &mut out,
        format_args!("    \"passed\": {},\n", overall.budget_failures.is_empty()),
    );
    out.push_str("    \"frame_ms\": ");
    write_metric_stats_json(&mut out, &overall.frame_ms);
    out.push_str(",\n    \"physics_ms\": ");
    write_metric_stats_json(&mut out, &overall.physics_ms);
    out.push_str(",\n    \"stream_ms\": ");
    write_metric_stats_json(&mut out, &overall.stream_ms);
    out.push_str(",\n    \"gpu_ms\": ");
    write_metric_stats_json(&mut out, &overall.gpu_ms);
    out.push_str(",\n    \"draw_calls_total\": ");
    write_metric_stats_json(&mut out, &overall.draw_calls_total);
    out.push_str(",\n    \"draw_calls_shadow\": ");
    write_metric_stats_json(&mut out, &overall.draw_calls_shadow);
    write_fmt(
        &mut out,
        format_args!(
            ",\n    \"vram_peak_mib\": {:.2},\n    \"rss_peak_mib\": {:.2},\n    \"max_orphans\": {},\n    \"boot_shader_compiles\": {},\n    \"total_shader_compiles\": {},\n    \"worst_stream_spike_ms\": ",
            overall.vram_peak_mib,
            overall.rss_peak_mib,
            overall.max_orphans,
            overall.boot_shader_compiles,
            overall.total_shader_compiles,
        ),
    );
    write_json_f32(&mut out, overall.worst_stream_spike_ms);
    out.push_str(",\n    \"budget_failures\": [");
    for (i, failure) in overall.budget_failures.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_json_escaped(&mut out, failure);
    }
    out.push_str("]\n  },\n");

    // Phases
    out.push_str("  \"phases\": [\n");
    for (i, p) in phases.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push_str("    {\n      \"name\": ");
        write_json_escaped(&mut out, p.name);
        write_fmt(&mut out, format_args!(",\n      \"frames\": {},\n", p.frame_count));
        out.push_str("      \"frame_ms\": ");
        write_metric_stats_json(&mut out, &p.frame_ms);
        out.push_str(",\n      \"physics_ms\": ");
        write_metric_stats_json(&mut out, &p.physics_ms);
        out.push_str(",\n      \"stream_ms\": ");
        write_metric_stats_json(&mut out, &p.stream_ms);
        out.push_str(",\n      \"gpu_ms\": ");
        write_metric_stats_json(&mut out, &p.gpu_ms);
        out.push_str(",\n      \"render_cpu_ms\": ");
        write_metric_stats_json(&mut out, &p.render_cpu_ms);
        out.push_str(",\n      \"draw_calls_total\": ");
        write_metric_stats_json(&mut out, &p.draw_calls_total);
        out.push_str(",\n      \"draw_calls_visible\": ");
        write_metric_stats_json(&mut out, &p.draw_calls_visible);
        out.push_str(",\n      \"draw_calls_shadow\": ");
        write_metric_stats_json(&mut out, &p.draw_calls_shadow);
        write_fmt(
            &mut out,
            format_args!(
                ",\n      \"primitives_max\": {},\n      \"vram_peak_mib\": {:.2},\n      \"rss_peak_mib\": {:.2},\n      \"max_orphans\": {},\n      \"shader_compiles\": {},\n      \"physics_pairs_max\": {},\n      \"worst_stream_spike_ms\": ",
                p.primitives_max,
                p.vram_peak_mib,
                p.rss_peak_mib,
                p.max_orphans,
                p.shader_compiles,
                p.physics_pairs_max,
            ),
        );
        write_json_f32(&mut out, p.worst_stream_spike_ms);
        out.push_str(",\n      \"worst_frame_ms\": ");
        write_json_f32(&mut out, p.worst_frame_ms);
        out.push_str(",\n      \"worst_bottleneck\": ");
        write_json_escaped(&mut out, p.worst_bottleneck.label());
        out.push_str("\n    }");
    }
    out.push_str("\n  ],\n");

    // Worst streaming spikes
    out.push_str("  \"worst_streaming_spikes\": [\n");
    for (i, rec) in spikes.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push_str("    { \"frame_index\": ");
        write_fmt(&mut out, format_args!("{}, \"phase\": ", rec.sample.frame_index));
        write_json_escaped(&mut out, rec.phase_name);
        out.push_str(", \"stream_ms\": ");
        write_json_f32(&mut out, rec.sample.timings.stream_ms);
        out.push_str(", \"frame_ms\": ");
        write_json_f32(&mut out, rec.sample.frame_ms);
        write_fmt(
            &mut out,
            format_args!(
                ", \"chunks\": {}, \"landmarks\": {} }}",
                rec.sample.world.chunks, rec.sample.world.landmarks
            ),
        );
    }
    out.push_str("\n  ],\n");

    // Ranked bottlenecks
    out.push_str("  \"ranked_bottlenecks\": [\n");
    for (i, b) in bottlenecks.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push_str("    { \"kind\": ");
        write_json_escaped(&mut out, b.kind.label());
        write_fmt(&mut out, format_args!(", \"count\": {}, \"worst_severity\": ", b.count));
        write_json_escaped(&mut out, b.worst_severity.label());
        out.push_str(", \"worst_value\": ");
        write_json_f32(&mut out, b.worst_value);
        out.push_str(", \"hint\": ");
        write_json_escaped(&mut out, b.hint);
        out.push_str(" }");
    }
    out.push_str("\n  ]\n}\n");
    out
}

fn format_stdout_summary(
    output_dir: &str,
    overall: &OverallAggregate,
    phases: &[PhaseSummary],
    bottlenecks: &[BottleneckTally],
) -> String {
    let status = if overall.budget_failures.is_empty() {
        "PASS"
    } else {
        "FAIL"
    };
    let mut out = String::with_capacity(1024);
    write_fmt(
        &mut out,
        format_args!(
            "PERF BENCH {status} | frames={} gpu={} | frame p50={:.2} p95={:.2} max={:.2} ms | phys p95={:.2} max={:.2} ms | worst_stream={:.2} ms | dc p95={:.0} | vram_peak={:.1} MiB | rss_peak={:.1} MiB | orphans={} | boot_compiles={} post_boot_compiles={}",
            overall.total_frames,
            overall.gpu_available,
            overall.frame_ms.p50,
            overall.frame_ms.p95,
            overall.frame_ms.max,
            overall.physics_ms.p95,
            overall.physics_ms.max,
            overall.worst_stream_spike_ms,
            overall.draw_calls_total.p95,
            overall.vram_peak_mib,
            overall.rss_peak_mib,
            overall.max_orphans,
            overall.boot_shader_compiles,
            overall.total_shader_compiles,
        ),
    );
    if overall.gpu_available && overall.gpu_ms.has_samples() {
        write_fmt(
            &mut out,
            format_args!(
                " | gpu p50={:.2} p95={:.2} max={:.2} ms",
                overall.gpu_ms.p50, overall.gpu_ms.p95, overall.gpu_ms.max
            ),
        );
    }
    write_fmt(&mut out, format_args!("\n  reports: {output_dir}/frames.csv, {output_dir}/summary.json"));
    for p in phases {
        write_fmt(
            &mut out,
            format_args!(
                "\n  phase {:20} n={:3} frame p50/p95/max={:5.2}/{:5.2}/{:5.2}ms phys p95={:4.2}ms stream_max={:5.2}ms dc_p95={:4.0} orph={} top={}",
                p.name,
                p.frame_count,
                p.frame_ms.p50,
                p.frame_ms.p95,
                p.frame_ms.max,
                p.physics_ms.p95,
                p.worst_stream_spike_ms,
                p.draw_calls_total.p95,
                p.max_orphans,
                p.worst_bottleneck.label(),
            ),
        );
    }
    if !overall.budget_failures.is_empty() {
        write_fmt(
            &mut out,
            format_args!("\n  budget_failures: {}", overall.budget_failures.join("; ")),
        );
    }
    if let Some(top) = bottlenecks.first() {
        write_fmt(
            &mut out,
            format_args!(
                "\n  top_bottleneck: {} ({} frames, {:?}) - {}",
                top.kind.label(),
                top.count,
                top.worst_severity,
                top.hint
            ),
        );
    }
    out
}

fn write_fmt(out: &mut String, args: std::fmt::Arguments<'_>) {
    if out.write_fmt(args).is_err() {
        debug_assert!(false, "writing into an in-memory String cannot fail");
    }
}
