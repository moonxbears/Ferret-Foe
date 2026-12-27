# Performance Monitoring & Debugging Guide

Operational guide for profiling, monitoring, benchmarking, and optimizing **Frizzy Foe** (Godot 4.8 Forward+ Vulkan, Jolt Physics `60 Hz`, Rust `edition = "2024"` GDExtension via `godot 0.5.6` `api-4-7`).

All Rust build artifacts are written to `godot/.cargo-target/` (per `.cargo/config.toml`), not `target/`. Note that the workspace directory contains a space (`frizzy foe`), so always quote paths in shell commands.

---

## 1. Live In-Game Telemetry & Debug Overlays

| Control / Flag | Action | Notes |
| --- | --- | --- |
| **`F3`** | Cycles `DebugOverlayMode`: `Off` → `Compact` → `Full` → `Off` | Renders on `CanvasLayer` layer `50` above gameplay HUD without obstructing the center viewport. |
| **`F4`** | Cycles Godot `Viewport::DebugDraw`: `DISABLED` → `WIREFRAME` → `OVERDRAW` → `LIGHTING` → `DISABLED` | Inspects mesh density, transparency/overdraw heat, and light contribution live in Forward+. |
| **`--smoke-test`** | Runs scripted multi-zone tour and prints a concise telemetry summary line at completion | Reports avg/p95 physics ms, worst chunk streaming spike, static memory, RSS, and orphan node count (headless-safe). |
| **`--perf-bench <output_dir>`** | Runs the deterministic 6-phase island benchmark tour | Writes `<output_dir>/frames.csv`, `<output_dir>/summary.json`, and prints a pass/fail summary before quitting. |
| **`--capture-shots <dir>`** | Captures showcase screenshots including `06_debug_perf_overlay.png` | Shot 6 shows the live `F3` `Full` telemetry dashboard over the City Art Museum showcase angle. |

### `F3` Overlay Modes

- **Compact**: Single status pill displaying FPS, frame ms, physics ms, GPU ms (`N/A` in headless mode), draw calls, process RSS MB, orphan node count, and the live bottleneck badge (Green / Amber / Red).
- **Full**: Dashboard panel containing:
  1. Live `240×68` `ImageTexture` sparkline (updated at `10 Hz` using a reused RGBA byte buffer — zero per-frame allocations) plotting frame ms (cyan), physics ms (yellow), GPU ms (magenta), plus `16.67 ms` (red) and `8.33 ms` (green) target lines.
  2. CPU subsystem breakdown (`stream`, `ferret`, `props`, `npcs`, `vehicles`, `camera`, `hud`, total physics, `process`, and avg/p95/max ms).
  3. GPU & rendering metrics (GPU ms, render CPU ms, frame setup ms, total/visible/shadow draw calls, primitives/triangles, VRAM/texture/buffer MB, shader pipeline compilations, and current `F4` debug draw mode).
  4. Memory & entity counts (Godot static/max static MB, Linux `/proc/self/status` `VmRSS` MB sampled at `~4 Hz`, objects/nodes/resources, orphan nodes highlighted red when `> 0`, loaded chunks, landmarks, props, NPCs, active ragdolls, and particles).
  5. Jolt 3D physics (`active_objects`, `collision_pairs`, `island_count`), audio output latency, and live bottleneck classification with an actionable hint.

### Headless Guard

All `RenderingServer` GPU timing and render-info queries are guarded behind `RenderingServer::singleton().get_rendering_device().is_some()`. Under `--headless`, GPU/render metrics safely report unavailable (`NaN` / `N/A`) rather than failing or panicking.

---

## 2. Automated Benchmarking (`--perf-bench`)

The deterministic 6-phase benchmark covers static hero zones, physics chaos, mountain views, and high-speed cross-biome streaming across the `4.0 × 2.2 km` island:

1. `rural_orchard` — Apple Orchard & Farm Market (`90` frames)
2. `city_art_museum` — City Art Museum with chaos attack impulse (`90` frames)
3. `megalopolis_skyline` — Observation Dome / Bay Vista (`90` frames)
4. `suburban_ragdoll` — Cul-de-Sacs & Pools with active ferret ragdoll flop (`90` frames)
5. `frontier_mountains` — Fire Lookout terrain & vista (`90` frames)
6. `streaming_sprint` — High-speed roller-skate sprint east across Rural → Rurban → Suburban → Urban boundaries (`150` frames)

### Running Benchmarks

```bash
ROOT_DIR="/home/moony/Documents/dev/projects/frizzy foe"
GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"

# Build GDExtension
cargo build

# Headless smoke test (includes telemetry summary)
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --quit-after 420 -- --smoke-test

# Headless benchmark verification
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" -- --perf-bench /tmp/frizzy_bench_headless

# Live GPU Forward+ Vulkan benchmark (1280×720 windowed)
DISPLAY=:0 "$GODOT_BIN" --path "$ROOT_DIR/godot" --windowed --resolution 1280x720 \
  --audio-driver Dummy -- --perf-bench /tmp/frizzy_bench_gpu
```

### Output Artifacts

- `frames.csv` — Per-frame raw `FrameSample` telemetry rows for spreadsheet, Python, or diffing across commits.
- `summary.json` — Per-phase `p50` / `p95` / `p99` / `max` CPU, physics, GPU, draw calls, VRAM, RSS, orphans, worst streaming spikes, budget pass/fail, and ranked bottleneck findings.

---

## 3. Target Performance Budgets

Target baseline is **60 FPS** (`16.67 ms` frame budget) at `1280×720` Forward+ Vulkan with `MSAA 4x` (`msaa_3d=2`) and `4-split` directional shadows (`soft_shadow_filter_quality=3`):

| Metric | Target / Pass | Warning | Critical |
| --- | --- | --- | --- |
| Frame time (`p95`) | `≤ 16.67 ms` (60 FPS) | `> 16.67 ms` | `> 25.0 ms` |
| Physics tick (`60 Hz`) | `< 4.0 ms` | `4.0 – 8.0 ms` | `≥ 8.0 ms` |
| GPU render time | `< 12.0 ms` | `≥ 12.0 ms` | `≥ 16.0 ms` |
| Chunk streaming spike | `< 8.0 ms` | `≥ 8.0 ms` | `≥ 16.0 ms` |
| Total draw calls | `< 400` | `≥ 400` | `≥ 700` |
| Orphan nodes | `== 0` | `> 0` (leak!) | `> 0` |
| Shader pipeline compilations | `0` steady-state | spike during play | repeated hitching |

### Bottleneck Classifications

| Classification | Primary Signal | First Check |
| --- | --- | --- |
| `Balanced` | All metrics within budget | Maintain budget on future content additions |
| `CpuPhysicsBound` | High physics tick ms (`ferret`, `props`, `npcs`, Jolt) | Check Rust subsystem breakdown & sleeping bodies |
| `StreamingSpike` | High `stream_ms` during chunk/landmark transitions | Throttle chunk budget, cache terrain/rail lookups, pool meshes |
| `GpuRenderBound` | High GPU measured render ms | Inspect `F4` Overdraw / Wireframe and RenderDoc |
| `ShadowPassHeavy` | Shadow draw calls dominating total draw calls | Review `SHADOW_MAX_DISTANCE`, `PARALLEL_4_SPLITS`, casters |
| `ShaderCompileStutter` | Pipeline compilation spikes mid-frame | Share materials via `MaterialPalette`, prewarm shaders |
| `PhysicsPairsSpike` | Spiking Jolt `collision_pairs` / `active_objects` | Check prop piles, ragdoll spawn bursts, broadphase layers |
| `MemoryOrLeakWarning` | Orphan nodes `> 0` or climbing static/RSS memory | Audit `queue_free()` on despawn and cached node ownership |

---

## 4. Baseline Measurements (Measured)

Measured on **NVIDIA RTX 5070 Laptop GPU** (Vulkan `1.4.357` Forward+, `1280×720` windowed, `--audio-driver Dummy`, `600` frames via `--perf-bench`), with headless checks run on Godot `4.8-stable`:

- **Overall (Live GPU):** `frame_ms` `avg=7.55 / p50=6.06 / p95=6.67 / p99=53.35 / max=150.00 ms` · `physics_ms` `p50=0.07 / p95=1.21 / p99=9.83 / max=46.39 ms` · `stream_ms` `p95=1.13 / max=46.25 ms` · `gpu_ms` `avg=0.75 / p50=0.63 / p95=1.36 / p99=2.40 / max=4.84 ms` · `draw_calls_total` `avg=516.7 / p50=445 / p95=888 / max=893` · `draw_calls_shadow` `p50=231 / p95=596 / max=600` · `vram_peak=258.95 MiB` · `rss_peak=901.45 MiB` · `orphans=0` · `shader_compiles=26`
- **Overall Budget Failures:** `worst stream_ms 46.25 ms > 8.00 ms`; `draw_calls p95 888 > 400`
- **Headless `--smoke-test` (`--quit-after 420`):** `phys_avg=1.82ms`, `phys_p95=16.92ms`, `worst_stream=46.39ms`, `static_mem=117.4MiB`, `rss=189.1MiB`, `orphans=0`, `gpu_avail=false` (`Discovered=12/27 Score=3120 Ragdolls=0`, zero leaks/warnings)
- **Headless `--perf-bench`:** `600` frames, `gpu_available: false`, `gpu_ms: null`, `vram_peak_mib: 0.00`, `rss_peak_mib: 195.27`, `max_orphans: 0`, `worst_stream_spike_ms: 44.83`, `budget_failures: ["worst stream_ms 44.83 ms > 8.00 ms"]`

### Per-Phase Live GPU Breakdown

| Phase (n) | FPS avg | Frame p50 / p95 / max (ms) | Physics p95 / max (ms) | Stream max (ms) | GPU p50 / p95 / max (ms) | Draw Calls p95 (last vis / shd) | Prims max | VRAM peak (MiB) | RSS peak (MiB) | Shaders | Orphans | Top Bottleneck |
| --- | ---: | --- | --- | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| `rural_orchard` (90) | 49.6 | `6.06 / 53.35 / 150.00` | `0.13 / 0.17` | 0.01 | `1.26 / 2.39 / 4.84` | `890` (`252 / 593`) | 4,205,012 | 247.76 | 887.36 | 19 | 0 | `ShaderCompileStutter` |
| `city_art_museum` (90) | 162.7 | `6.06 / 6.25 / 65.34` | `0.14 / 46.39` | 46.25 | `0.73 / 1.30 / 3.04` | `659` (`338 / 243`) | 4,187,312 | 258.95 | 900.50 | 5 | 0 | `StreamingSpike` |
| `megalopolis_skyline` (90) | 160.7 | `6.06 / 6.06 / 44.16` | `0.09 / 35.84` | 35.74 | `0.44 / 0.54 / 0.72` | `447` (`384 / 18`) | 772,282 | 244.93 | 901.37 | 2 | 0 | `StreamingSpike` |
| `suburban_ragdoll` (90) | 163.1 | `6.06 / 6.06 / 6.74` | `0.06 / 45.68` | 45.59 | `0.62 / 0.65 / 0.67` | `546` (`165 / 231`) | 728,228 | 240.40 | 901.45 | 0 | 0 | `StreamingSpike` |
| `frontier_mountains` (90) | 161.4 | `6.06 / 6.67 / 7.07` | `0.10 / 35.17` | 35.09 | `0.62 / 0.67 / 0.72` | `449` (`121 / 280`) | 1,611,472 | 240.67 | 901.45 | 0 | 0 | `StreamingSpike` |
| `streaming_sprint` (150) | 163.5 | `6.06 / 6.06 / 8.33` | `6.17 / 27.37` | 27.26 | `0.71 / 0.95 / 1.05` | `740` (`144 / 178`) | 3,347,656 | 248.09 | 901.45 | 0 | 0 | `StreamingSpike` |

### Worst Streaming Spikes & Ranked Bottlenecks

- **Worst Streaming Spikes:**
  - `f=91` `city_art_museum`: `46.25 ms` (teleport sync build)
  - `f=271` `suburban_ragdoll`: `45.59 ms` (teleport sync build)
  - `f=181` `megalopolis_skyline`: `35.74 ms` (teleport sync build)
  - `f=361` `frontier_mountains`: `35.09 ms` (teleport sync build)
  - `f=451` `streaming_sprint`: `27.26 ms` (next non-teleport sprint spikes: `f=558` `11.53 ms`, `f=485` `9.72 ms`)
- **Ranked Bottlenecks:**
  1. `ShadowPassHeavy` (`264` frames, `CRITICAL`, worst `67.2%` shadow ratio)
  2. `GpuRenderBound` (`233` frames, `WARN`, worst `782` draws; `rural_orchard` reached `893` total)
  3. `CpuPhysicsBound` (`14` frames, `CRITICAL`, worst `11.62 ms`)
  4. `StreamingSpike` (`5` frames, `CRITICAL`, worst `46.25 ms`)
  5. `ShaderCompileStutter` (`2` frames, `CRITICAL`, worst `+19` pipelines at `f=9`)

### Measurement Caveats

1. **Jolt Physics 3D Monitors Report `0`:** Godot 4.8 + Jolt Physics currently returns `0` for `PHYSICS_3D_ACTIVE_OBJECTS`, `PHYSICS_3D_COLLISION_PAIRS`, and `PHYSICS_3D_ISLAND_COUNT` across all 600 benchmark frames. Use Rust `WorldCounts` (`props`, `npcs`, `ragdolls`) and `props_ms`/`npcs_ms` timings as the primary physics-load indicator until upstream Jolt monitor reporting lands.
2. **`Monitor::TIME_FPS` Updates at ~1 Hz:** Godot's rolling FPS monitor lags sudden frame-time transitions (such as startup shader compilation in `rural_orchard` or fresh screenshots); prefer `frame_ms` / `p50` / `p95` for transient comparisons.
3. **One-Frame Lag on Teleport `frame_ms`:** `step_perf_bench` records `last_render_delta_secs` from the previous rendered frame, so a synchronous teleport hitch manifests in `frame_ms` on the frame immediately following the teleport.
4. **Percentile Method Difference:** `bench.rs::compute_vec_stats` uses nearest-rank percentiles whereas `metrics.rs::percentile_sorted` uses linear interpolation; expect small rounding differences on tiny sample sets.

### Key Baseline Takeaways

- **Steady-state GPU & CPU headroom are strong** (`~0.6–0.7 ms` GPU p50, `~0.06–0.14 ms` physics p95 at static landmarks, `~161–164` FPS avg after startup compiles, `0` orphans).
- **The three actionable baseline bottlenecks** directly confirm the hot-path audit:
  1. **Shadow & draw-call overhead** (`p95 = 888` draw calls, up to `67.2%` shadow pass, `~4.2M` primitives in `rural_orchard` / `city_art_museum`) — shadow-caster tuning and shared `MultiMesh` / prop batching offer the largest steady-state win.
  2. **Synchronous chunk/landmark streaming spikes** (`27–46 ms` on teleports and `9.7–11.5 ms` mid-sprint) — computing terrain normals from sampled grids, bucketing rail ties by chunk, caching meshes/materials, and lowering `max_per_frame` will eliminate `> 8 ms` streaming hitches.
  3. **Startup shader compilations** (`+19` pipelines in `rural_orchard` causing the `150 ms` frame max) — sharing materials via `MaterialPalette` and removing per-NPC/per-burst `StandardMaterial3D` allocations will cut compile stutter.

---

## 5. External Profiling & Graphics Debugging Workflows

### Godot Editor Profiler & Monitors

1. Open `godot/project.godot` in Godot 4.8.
2. Run the project (`F5`) and switch to **Debugger → Profiler** (for frame/physics breakdown across engine phases) and **Debugger → Monitors** (time-series plots of FPS, memory, draw calls, Jolt active objects/pairs, pipeline compilations).
3. Use **Debugger → Video RAM** to inspect VRAM allocations per texture, mesh, and render target.
4. Use **Debugger → Misc → Orphans** to list exact leaked `Node` names if the `F3` overlay highlights orphans in red.

### CPU Flamegraphs (`--profile profiling` + Linux `perf`)

`Cargo.toml` defines `[profile.profiling]` inheriting `release` (`opt-level = 3`, `lto = "thin"`) with `debug = true` and `strip = false` so Rust symbols resolve cleanly in flamegraphs and profilers:

```bash
ROOT_DIR="/home/moony/Documents/dev/projects/frizzy foe"
GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"

# Build profiling-enabled Rust library (note: update .gdextension temporarily or copy to debug/ if testing without release path)
cargo build --profile profiling

# Copy profiling .so into godot/.cargo-target/debug/ ONLY for a temporary capture, or point gdextension to profiling/
# Record 15s of live gameplay at 999 Hz with DWARF call graphs
perf record -F 999 --call-graph dwarf -g -- \
  "$GODOT_BIN" --path "$ROOT_DIR/godot" -- --perf-bench /tmp/frizzy_perf_profile

# Inspect interactively or render a flamegraph (requires cargo-flamegraph / inferno)
perf report
# Or: perf script | inferno-collapse-perf | inferno-flamegraph > /tmp/frizzy_flamegraph.svg
```

> **Tip:** To avoid manually copying `libfrizzy_foe.so`, inspect `godot/frizzy_foe.gdextension` (`[libraries]`) — remember to restore the normal dev/release mapping before committing.

### Vulkan GPU Capture (RenderDoc)

1. Install RenderDoc (`renderdoc`) and launch `qrenderdoc`.
2. Set **Executable Path** to `/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64`.
3. Set **Working Directory** to `/home/moony/Documents/dev/projects/frizzy foe/godot` and **Command-line Arguments** to `--path "/home/moony/Documents/dev/projects/frizzy foe/godot"`.
4. Launch via RenderDoc, navigate to the heavy view (e.g., `CityArtMuseum` or `ObservationDome`), and press `F12` / `PrtSc` to capture a Vulkan frame.
5. Inspect the **Event Browser** for shadow pass vs main opaque pass vs transparent water cost, **Texture Viewer** for MSAA/shadow-atlas usage, and **Pipeline State** for redundant shader/material binds.

### Frame Timelines (Tracy / Puffin Integration Path)

When millisecond-level `Instant` phase timings aren't fine-grained enough (e.g., tracking individual landmark builder or Jolt callback spikes):

- **Tracy (`tracing-tracy` / `tracy-client`)**: Gate behind an optional Cargo feature (`profiling-tracy`) so production builds pay zero cost. Emit `frame_mark()` once at the end of `process()` and `span!("stream_chunks")` / `span!("build_terrain_chunk")` around hot functions. Connect Tracy Profiler GUI over localhost for nanosecond lock-free timelines.
- **Puffin (`puffin` + `puffin_http`)**: Similarly gate behind an optional Cargo feature (`profiling-puffin`) if you prefer a pure-Rust timeline viewer with minimal native C++ build dependencies. Call `puffin::GlobalProfiler::lock().new_frame()` once per frame and `puffin::profile_scope!(...)` around subsystems.

*(Neither dependency is enabled yet — keep `rust/Cargo.toml` lean until frame-level instrumentation points to a bottleneck requiring sub-microsecond timeline captures.)*

---

## 6. Hot-Path Code Audit Findings

Prioritized findings from auditing the current simulation, streaming, and rendering paths (no gameplay behavior was altered during instrumentation):

### High Impact

1. **Per-burst `StandardMaterial3D` & `MeshInstance3D` churn in `rust/src/player/ferret.rs`**
   - `spawn_burst` (L397–427) allocates a brand-new `StandardMaterial3D`, `N` `SphereMesh`es, and `N` `MeshInstance3D` nodes for every burst (including jetpack puffs every 3rd tick and roller-skate dust puffs), then `queue_free()`s them after `0.55 s`.
   - **Recommendation:** Replace with a pooled `MultiMeshInstance3D` or `GPUParticles3D` emitter using a single shared material to remove node churn, per-burst shader pipeline setup, and `update_particles` per-node FFI calls.

2. **Unique per-NPC & per-ragdoll `StandardMaterial3D` and mesh allocations in `rust/src/physics/ragdoll_npc.rs`**
   - `mat_c` (L38–43) creates fresh `StandardMaterial3D` objects inside `spawn_npc` (L86–195) and `ragdoll_npc` (L286–291) for every individual NPC and ragdoll (5–7 materials and 7–9 meshes per human NPC).
   - `ragdoll_npc` (L293–347) constructs 5 `RigidBody3D`, 5 `SphereMesh`, 5 `SphereShape3D`, and 4 `Generic6DofJoint3D` nodes on every combat hit and frees them after `4.2 s`.
   - **Recommendation:** Share materials via `MaterialPalette`, cache meshes by `NpcRole`, and pool reusable 5-body ragdoll rigs.

3. **Terrain height/normal redundant evaluations in `rust/src/world/island_map.rs` & `rust/src/world/terrain_chunk.rs`**
   - `IslandMap::height` (L582–614) scans all 27 `LANDMARKS` with `sqrt()`, re-evaluates `raw_height(spec.x, spec.z)` for points inside pads, calls `land_mask` twice, and re-runs `polyline_dist` for `river_main` when carving riverbeds.
   - `build_terrain_mesh` (L63–75) calls both `map.height` and `map.normal` (which evaluates `map.height` 4 more times via central differences) on all `21×21 = 441` chunk vertices — `2,205` `height()` calls per chunk — and builds unindexed triangles (`2,400` vertices vs `441` indexed).
   - **Recommendation:** Precompute landmark pad heights once in `IslandMap::new()`, compute chunk normals directly from the sampled `heights` grid (80% fewer height calls), use indexed `ArrayMesh` buffers, and consider `HeightMapShape3D` or background-threaded mesh construction.

4. **Full-island rail scan per chunk & up to 4 chunks/frame in `rust/src/world/terrain_chunk.rs` & `rust/src/world/streamer.rs`**
   - `build_terrain_chunk` (L374–403) walks all `220 + 150 = 370` spline samples across the entire `4.0 × 2.2 km` island for every single loaded chunk, and recreates primitive `CylinderMesh`/`SphereMesh`/`BoxMesh` resources per chunk.
   - `WorldStreamer::update` (L481) allows `max_per_frame = 4` chunk builds on a single `60 Hz` tick.
   - **Recommendation:** Pre-bucket rail tie transforms by `(cx, cz)` at startup, cache shared scatter meshes, lower streaming budget to `1` chunk/frame during normal movement (or build off-thread), and merge nearby biome `MultiMeshInstance3D` groups if draw calls climb.

### Medium Impact

5. **Per-tick string allocations & Godot label shaping in `rust/src/game/hud.rs`**
   - `HudController::update` (L419–516) executes every `60 Hz` physics tick, allocating ~10–15 `String`/`Vec` temporaries (`format!`, `collect`, `join`, plus 27 pin labels when the map is open) and calling `Label::set_text` even when values have not changed.
   - **Recommendation:** Dirty-check displayed values, reuse scratch `String` buffers, and move HUD refresh to `process()` (or throttle to `10–15 Hz`).

6. **Per-tick sleeping-prop queries & unshared prop resources in `rust/src/physics/props.rs`**
   - `PropWorld::spawn_prop` (L124–178) creates fresh meshes and collision shapes for every prop instance instead of sharing by `PropKind`.
   - `PropWorld::update` (L298–317) queries `is_instance_valid`, `is_inside_tree`, and `get_linear_velocity` on every loaded `RigidBody3D` every tick, including sleeping props.
   - **Recommendation:** Cache `(Mesh, Shape3D)` templates per `PropKind`, skip `body.is_sleeping()` bodies in `update`, and reuse a scratch `Vec<ImpactEvent>`.

7. **Unnecessary per-tick FFI & capsule mutation in `rust/src/player/ferret.rs`**
   - `physics_step` (L582–586) calls `col_shape.get_shape()`, `try_cast::<CapsuleShape3D>()`, `set_height`, and `set_position` on **every** tick even when crouch state is unchanged.
   - **Recommendation:** Cache the `Gd<CapsuleShape3D>` handle and only mutate height/position on crouch-state transitions.

8. **Per-tick allocations & `sqrt()` scans in `rust/src/world/streamer.rs` & `rust/src/game/app.rs`**
   - `WorldStreamer::update` (L467–472) allocates `drop_keys`, `activated`, and `deactivated` vectors every tick even when `center_c == self.last_center_chunk`; landmark distance checks in both `streamer.rs` (L506) and `app.rs` (L413) use `sqrt()` across all 27 landmarks.
   - `app.rs` (L427–445) rebuilds the `[E]` prompt string every tick.
   - **Recommendation:** Use squared distances (`dist_sq`), reuse scratch buffers in `streamer.rs`, and dirty-check the prompt string.

### Low Impact / Polish

9. **Per-tick raycast query object in `rust/src/player/camera.rs`**
   - `OrbitCamera::update` (L87–88) calls `PhysicsRayQueryParameters3D::create(...)` every tick; reusing a single cached query object removes per-tick Godot allocations.
10. **Shadow & MSAA cost watch (`godot/project.godot` & `rust/src/world/streamer.rs`)**
    - `msaa_3d=2` (4× MSAA), `soft_shadow_filter_quality=3`, and `PARALLEL_4_SPLITS` with `SHADOW_MAX_DISTANCE = 240.0` give high visual quality; use the `F3` overlay's `Shadow Pass Draw Calls` and `GPU ms` numbers to decide if `SHADOW_MAX_DISTANCE` or shadow-caster flags on distant chunks need tuning.
11. **Dead suppression line in `rust/src/player/ferret.rs`**
    - L483 (`let _ = (&self.pink_mat, &BoxMesh::new_gd, &BoxShape3D::new_gd);`) can be deleted during the next cleanup pass.
12. **Vehicle rail height lookups in `rust/src/physics/vehicles.rs`**
    - Two trains call `map.height()` per tick (negligible at `N = 2`; cache rail samples if fleet size expands).

---

## 7. Post-M7 Headless Verification Snapshot & Pending Live GPU Sign-Off

Measured after Milestone M7 (`ObservationDome` climax heist Beats `1–8`, `ClimaxDomeController` 24-slot shard pool, 3 playable vents, `CleaningBotPool` Dome/Museum sharing, `apply_postgame_celebration_unlock`, and fresh `--bake-world`) on Godot `4.8-stable` (`--headless`, `gpu_avail=false`, `RenderingDevice` unavailable):

### Measured Headless Results

- **Rust Unit Tests & Build:**
  - `climax_dome`: `6 passed; 0 failed`
  - `rail_schedule`: `4 passed; 0 failed`
  - `vents`: `8 passed; 0 failed`
  - `story`: `45 passed; 0 failed` (includes `climax_beats_1_through_8_and_2_4s_unlock_wave` and `climax_b8_blocked_before_shatter_and_before_wave_complete`)
  - `story_overlay`: `7 passed; 0 failed` (includes `celebration_mood_switches_all_33_landmarks_to_madness_active`)
  - `world::builders::tests`: `2 passed; 0 failed`
  - `world::builders::megalopolis::tests`: `4 passed; 0 failed`
  - `time_freeze`: `6 passed; 0 failed`
  - `cleaning_bot`: `2 passed; 0 failed`
  - `camera_director`: `7 passed; 0 failed`
  - `cargo build`: succeeded cleanly (dev profile)
- **Headless `--bake-world`:** exit `0` (`terrain_tiles=59 roads=101 rivers=9 rails=2 bridges=7 stations=10 skyline_towers=9 districts=7 district_items=3262 dressing_instances=58227 grass_bake_ms=858 landmarks=33 caves=12 activities=30t/24r/14c`)
- **Headless Story Verification:**
  - `test_story_climax_dome.gd`: `7/7 passed`, `0` orphan nodes
  - `test_story_cinematography_and_anims.gd`: `4/4 passed`, `0` orphan nodes (default `Onboarding` startup keeps `cleaning_bot_active == 0`)
- **Headless `--smoke-test`:**
  - `SMOKE TEST PASSED! Discovered=14/33 Trophies=2/30 Rings=0/24 Trials=0/14 Races=0/6 Tasks=1/24 Score=4864 Ragdolls=0`
  - `SMOKE TRAVERSAL: traffic_total=112 traffic_vis=13 traffic_dist=4003.0m world_peds=260 active_path_peds=5 active_building_roam=4 ped_dist=1172.8m`
  - `SMOKE PERF: phys_avg=0.61ms phys_p95=1.62ms worst_stream=3.41ms static_mem=803.8MiB rss=925.2MiB orphans=0 gpu_avail=false`

> **Note on Headless Coverage:** Running with `--headless` disables Forward+ Vulkan rendering, compute, GPU timestamps, VRAM counters, shader pipeline compilation counts, and visual output (`gpu_avail=false`). No GPU frame times, draw calls, or visual results from post-M7 are claimed below.

### Pending Live RTX 5070 Vulkan GPU Sign-Off

The following live GPU checks have **not** been executed in this headless pass and remain pending on the target **NVIDIA RTX 5070 Laptop GPU** (`1280×720` Forward+ Vulkan windowed):

1. **Live GPU Benchmark (`--perf-bench`):**
   ```bash
   ROOT_DIR="/home/moony/Documents/dev/projects/frizzy foe"
   GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"
   DISPLAY=:0 "$GODOT_BIN" --path "$ROOT_DIR/godot" --windowed --resolution 1280x720 \
     --audio-driver Dummy -- --perf-bench /tmp/frizzy_bench_post_m7
   ```
   Verify `frame_ms` p95 `<= 16.67 ms`, `gpu_ms` `< 12.0 ms`, `worst stream_ms` `< 8.0 ms`, `draw_calls` `< 400`, steady-state shader compiles `0`, and `orphans == 0` against Section 4 baseline.
2. **Visual & Shader Capture (`--capture-shots`):**
   ```bash
   ROOT_DIR="/home/moony/Documents/dev/projects/frizzy foe"
   GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"
   DISPLAY=:0 "$GODOT_BIN" --path "$ROOT_DIR/godot" --windowed --resolution 1280x720 \
     --audio-driver Dummy -- --capture-shots /tmp/frizzy_shots_post_m7
   ```
   Inspect `ObservationDome` frosted shutters (`g_dome_frost`), SW intake vent + overhead dump chute collar, Beat 4 desk treehouse sketch texture & nose sticker flutter, Beat 6 dolly-zoom FOV & bullet-time screen FX, Beat 7 24-shard glass shatter, Beat 8 celebration lighting/balloons/confetti (`g_story_celebration`), and `06_debug_perf_overlay.png` live `F3` telemetry.
3. **Interactive Audio Sign-Off:** Verify real audio playback (non-Dummy driver) for PA lines `#17–#20`, `GlassShatter`, `LandmarkFanfare`, and post-game celebration music stems.
