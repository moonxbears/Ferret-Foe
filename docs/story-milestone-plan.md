# Frizzy Foe — Story Implementation Milestone Plan

Actionable, sequenced implementation roadmap turning **Frizzy Foe**'s `4.0 × 2.2 km` master island (Godot `4.8` Forward+ Vulkan, Jolt Physics `60 Hz`, Rust `edition = "2024"` GDExtension via `godot 0.5.6` `api-4-7`) into the playable arc specified in [story.md](./story.md) — **The Great Un-Sorting**: four Saturday-morning slapstick episodes, the `0/4 → 4/4` Main Hoard Den treehouse reveal, the playable Observation Dome climax heist, and the joyful post-game sandbox.

> **Source grounding & scope:** Synthesized from three read-only live-codebase audits (`#18` cinematography/animation/VFX, `#19` systems/triggers/audio/biome-state, `#20` world-building/props/set-pieces), [story.md](./story.md), [map-development-plan.md](./map-development-plan.md), [performance-monitoring.md](./performance-monitoring.md), and [AGENTS.md](../AGENTS.md). Live code and config remain the source of truth wherever prose drifts. All proposed new files, structs, enums, shaders, scripts, and CLI flags are explicitly tagged `[NEW]`; relative links point exclusively to verified live repository files.

---

## 1. Executive Summary & Architectural Guardrails

The story ships across **eight sequenced milestones (`M0`–`M7`)** designed so **zero baked scenes break**, **zero parallel `*_v2` systems appear**, **all `docs/story.md` §7 creative choices stay data-driven**, and **every milestone preserves fixed `60 Hz` Jolt physics, headless `--smoke-test` compatibility, and RTX 5070 Vulkan performance budgets**.

### Non-Negotiable `AGENTS.md` & Engine Invariants

1. **Canonical ownership & in-place extension:**
   - Extend [camera.rs](../rust/src/player/camera.rs) (`OrbitCamera`) in place — zero parallel camera class.
   - Route all hoard deliveries through the single existing radius check (`HOARD_DELIVER_RADIUS_SQ_M = 2.2 * 2.2`) returning `PropTetherResult::Hoarded` in [props.rs](../rust/src/physics/props.rs).
   - Route all gag completions through existing `GagKind` / `GagTrigger` sites in [app.rs](../rust/src/game/app.rs) (passive `Trampoline` / `Geyser` / `PinballBumper` + `[E]` `Cannon` / `SonicAmp` / `FireAlarm` / `AquariumValve` / `BellShockwave`).
   - Consume the same `StoryRuntime` / `StoryTriggerEvaluator` from both the main island and any future `godot/scenes/gyms/*` scenes (no `godot/scenes/gyms/` directory exists today).
   - Replace superseded code in place — zero legacy shims, zero `*_v2` files, zero commented-out fallbacks.
2. **Pure-Rust core vs. thin GDExtension bridge:**
   - Keep [lib.rs](../rust/src/lib.rs) strictly as entry point + module registry and [app.rs](../rust/src/game/app.rs) as a thin orchestrator.
   - House pure-Rust, Godot-free story logic (`config`, `state`, `events`, `triggers`, `pa_script`, INI `persistence`, `camera_director` blend math, music crossfade weights, `MainHoardDen` dry-land/LOS geometry checks, cleaning-bot/dog state machines) so `cargo test` verifies core invariants without Godot.
   - Keep `#[derive(GodotClass)]` / bridge files thin wrappers with **zero FFI panics** (`unwrap()`/`expect()` banned on fallible runtime state inside `#[godot_api]`) and **zero silent error swallowing** (return `Result<T, String>` in pure Rust; log `push_error` / `godot_error!` on Godot boundaries).
3. **Fixed `60 Hz` Jolt truth & decoupled visual interpolation:**
   - Run all forces, impulses, vent fan nudges, cleaning-bot re-centering impulses, dog reunion tackles, hoard delivery checks, trigger evaluations, and `time_freeze.rs` time-dilation physics inside `physics_process` (`60 Hz`).
   - Move `OrbitCamera` visual pose blending and `set_global_position` / `look_at_from_position` / `set_fov` writes into `process(dt)` while keeping `PhysicsRayQueryParameters3D` spring-arm collision queries (`CAMERA_COLLISION_MASK = COLLISION_LAYER_WORLD`) on the `60 Hz` tick.
   - Route Beat 6 bullet-time through [time_freeze.rs](../rust/src/physics/time_freeze.rs) (`scale_velocity_for_time_dilation`, `gravity_scale_for_time_dilation`) using a combined `ability_scale.min(story_scale)` slot so `#22 Chrono Stopwatch` and the climax reveal never fight over time scale.
4. **Authored outdoor map & deterministic RNG:**
   - All story exterior placements (`MainHoardDen`, PA loudspeakers, vent risers, Order/Madness overlays) are authored coordinates validated against `IslandMap`. Use explicit `rand` seeds for any procedural vent-dump scrap scatter or confetti burst directions.
5. **Baker / `StoryWorldOverlay` separation (critical architectural decision):**
   - `baker.rs::bake_landmark_scenes` ([baker.rs](../rust/src/world/baker.rs)) and `builders::build_landmark_static_scene` ([builders/mod.rs](../rust/src/world/builders/mod.rs)) bake static architecture, merged `attach_landmark_interior` meshes, and `LM_*/ChaosProps` into `godot/scenes/world/landmarks/<slug>.tscn`. [streamer.rs](../rust/src/world/streamer.rs) (`collect_scene_props`) freezes/hides `LM_*/ChaosProps` outside `300/380 m`, **resets every non-`hoarded` prop to `initial_transform` on re-entry**, and errors on any `ChaosProps` child missing `metadata/prop_kind`.
   - **Canonical solution:** Never merge Order/Madness swap props, frosted dome shutters, or shatterable targets into static baked interior batches or `ChaosProps`. Re-bake **only** structural openings/mounts (Museum vault recess, Lighthouse exterior vent riser mount, Dome intake ring & ceiling drop-chute mount, `ObservatoryCore` atrium door frame). Mount all dynamic Order/Madness props, frosted shutters, and shatterable console targets under a sibling node `IslandWorld/StoryWorldOverlay/LM_<Id>/{OrderGroup, MadnessGroup}` managed by `[NEW] rust/src/world/story_overlay.rs` and orchestrated by `[NEW] rust/src/game/story/bridge.rs` (mirroring how `app.rs` hides baked `IslandWorld/Activities` and mounts `ActivityWorld`). Persist the 4 Shinies via `user://story_save.cfg`, never `body.has_meta("hoarded")`.
6. **`MaterialPalette` / `MeshCache` discipline & shader prewarm:**
   - **Zero new `StandardMaterial3D::new_gd()` calls outside [materials.rs](../rust/src/world/materials.rs).** *(Existing debt outside `materials.rs`: `activity_nodes.rs` (4), `player/ferret/{rig,studio}.rs` (8), `physics/people/{materials,studio}.rs` (7), `physics/vehicles/{materials,studio}.rs` (7) — do not expand this debt.)*
   - Export new story `.res` materials via `--bake-world`, reuse `MeshCache` low-poly primitives (`box_unit`, `cyl_8`, `cyl_12`, `cone_10`, `sphere_12x6`, `torus_12x6`, `particle_8x4`), and register all new story materials, `MultiMesh` templates, Stray Dog, Cleaning Bot, and glass-shard meshes in `spawn_shader_prewarm_cluster` ([app.rs](../rust/src/game/app.rs)) behind `RenderingServer.get_rendering_device() != null` and `prewarm_done`.
7. **Headless & dummy-audio guards:**
   - Guard all GPU/compute/`RenderingDevice`/prewarm queries behind `RenderingServer.get_rendering_device() != null`.
   - Guard all audio bus/emitter calls behind `AudioServer::singleton().get_bus_count() > 0` and `get_bus_index(...) >= 0` (matching [underwater.rs](../rust/src/world/underwater.rs)), while keeping logical PA queue timers and subtitle progression active under `--headless --audio-driver Dummy`.

### Canonical Shader Globals (`godot/project.godot`)

Live [project.godot](../godot/project.godot) registers **6** globals (`g_time_of_day`, `g_wind_strength`, `g_cloud_speed`, `g_wind_dir`, `g_ferret_pos`, `g_underwater_factor`), currently consumed by **5** shaders (`foliage.gdshader`, `grass.gdshader`, `terrain.gdshader`, `sky.gdshader`, `water.gdshader`). Story adds **3** dirty-checked globals (never repurpose `g_time_of_day` per biome):

| Global Uniform (`[shader_globals]`) | Type / Default | Canonical Meaning | Consumers |
| :--- | :--- | :--- | :--- |
| `g_biome_madness` `[NEW]` | `vec4(0, 0, 0, 0)` | `x = Ep1` (incl. pine lean/crook), `y = Ep2`, `z = Ep3`, `w = Ep4` in `0.0..1.0` | `terrain.gdshader`, `foliage.gdshader`, `grass.gdshader` |
| `g_dome_frost` `[NEW]` | `float = 0.0` | Observation Dome frosted shutters (`0.0` clear → `1.0` locked at 4/4 PA #15 → `0.0` shattered in Beat 7) | Frosted-shutter shader / `[NEW] story_decal.gdshader` / Dome overlay |
| `g_story_celebration` `[NEW]` | `float = 0.0` | Post-climax radial unlock wavefront (`~1400 m/s`, `2.4 s`) & joy lift (`0.0 → 1.0`) | `sky.gdshader`, `terrain.gdshader`, `grass.gdshader`, `screen_fx.gdshader` |

*(Unifies prior audit aliases: `frontier_madness` → `g_biome_madness.x`, `frosted_dome_amount` → `g_dome_frost`, `story_dome_unlock_t` → `g_story_celebration`.)*

### Data-Driven Config Gates for `story.md` §7 Open Creative Decisions

`[NEW] godot/data/story_config.cfg` (note: `godot/data/` does not exist yet and is created in `M0`) is parsed strictly via pure-Rust `[NEW] rust/src/game/story/config.rs` (no `serde` in `rust/Cargo.toml`, which pins only `godot = "0.5.6"` + `rand = "0.8"` — matching the deterministic INI pattern of [persistence.rs](../rust/src/game/input/persistence.rs)). Flipping any key requires **zero code rewrites and zero Rust recompile**:

| Config Key (`godot/data/story_config.cfg`) | Canonical Default | Allowed Alternates | Runtime Effect (Zero Recompile) |
| :--- | :--- | :--- | :--- |
| `relationship` | `OptionB` *(Childhood Kid Friend)* | `OptionA` *(Complete Stranger)* | Selects PA line variants (`#16–#18`), Beat 6 emotional framing flag, and post-game sticker nuance. |
| `faction` | `TidyCorp` *(The Tidy Corporation)* | `MinistryOfStillness` *(Ministry of Stillness)* | Swaps faction label across PA lines `#1–#20` and `StoryPrintAtlas` signage copy variant. |
| `clue_mark` | `ChippedGoldStar` *(peeling corner)* | `CrayonInitial` / `TinyRedRibbon` | Sets `uniform int mark_variant` on `[NEW] godot/shaders/story_sticker.gdshader` across all 4 Shinies, Beat 4 desk roll, and Beat 8 Founder forehead sticker. |

### RTX 5070 Vulkan Performance Budgets ([performance-monitoring.md](./performance-monitoring.md))

| Metric | Live Baseline (`#12`) | Hard Gate (Every Milestone) | Story Incremental Cap |
| :--- | :--- | :--- | :--- |
| `frame_ms` (`p95`) | `6.67 ms` (`max 150 ms` startup) | `≤ 16.67 ms` (60 FPS) | No new startup hitch post-prewarm |
| `physics_ms` (`p95`) | `1.21 ms` (`max 46.39 ms`) | `< 4.0 ms` | Story tick + triggers + bots `< 0.15 ms` |
| `gpu_ms` (`p95`) | `1.36 ms` (`max 4.84 ms`) | `< 12.0 ms` | Huge headroom (`> 10 ms` free) |
| `stream_ms` (`max`) | **`46.25 ms` (FAIL baseline)** | `< 8.0 ms` (no story regression) | `0` runtime scene rebuilds on biome swap (`< 0.1 ms` visibility toggle) |
| `draw_calls_total` (`p95`) | **`888` (FAIL baseline)** | `< 400` (no story regression) | `0` draws on hidden `OrderGroup`/`MadnessGroup`; `MultiMesh` + `cast_shadow = OFF` on decals/confetti/PA markers |
| `shadow_ratio` | **`67.2%` (FAIL baseline)** | `< 40%` (no story regression) | `cast_shadow = OFF` on stickers, chalk decals, balloons, confetti, PA props, vent lint |
| `primitives_max` | `4,205,012` | `< 600k` | All new story props built from low-poly `MeshCache` primitives |
| `pipeline_compile_delta` | `26` startup (`0` steady) | `0` post-boot | Register all story materials/meshes in `spawn_shader_prewarm_cluster` |
| `orphan_node_count` | `0` | `== 0` | Clean teardown of `StoryWorldOverlay`, PA players, dog, bots, shard pool on `exit_tree` |

> **Measurement caveats to keep reporting:** Godot `4.8` + Jolt currently returns `0` for `PHYSICS_3D_ACTIVE_OBJECTS` / `COLLISION_PAIRS` / `ISLAND_COUNT` (track Rust `WorldCounts` + subsystem timings instead); `Monitor::TIME_FPS` updates at `~1 Hz` (use `frame_ms p50/p95`); teleport hitches show one frame later in `step_perf_bench`; `bench.rs::compute_vec_stats` uses nearest-rank vs. linear interpolation in `metrics.rs::percentile_sorted`.

---

## 2. Milestone Dependency Flow & Overview

```mermaid
flowchart LR
    M0["M0: Story Core, Triggers and Debug Harness"] --> M1["M1: Items, Sticker Clue, Biome Pipeline and Audio/PA"]
    M1 --> M2["M2: Camera Director, Animations and Cleaning Bots"]
    M1 --> M3["M3: Ep 1 Vertical Slice (Frontier and Rural)"]
    M2 --> M3
    M3 --> M4["M4: Ep 2 (Suburban and Rurban)"]
    M3 --> M5["M5: Ep 3 (Urban, Peri-Urban and Vents)"]
    M4 --> M6["M6: Ep 4 and 4/4 Hoard Den Twist (Megalopolis)"]
    M5 --> M6
    M6 --> M7["M7: Dome Climax Heist, Post-Game and Regression Gate"]
```

| Milestone | Title | Depends On | Landmarks / Scope | Primary New Tests & Gates |
| :---: | :--- | :---: | :--- | :--- |
| **M0** | Story Core, Trigger Framework & Debug Harness | None | Pure-Rust `story/` core, `story_config.cfg` §7 gates, `user://story_save.cfg`, canonical triggers, CLI + GDExtension debug hooks | `cargo test` (`story::tests`), `test_story_state_and_save.gd` |
| **M1** | Story Items, Shared Sticker Clue, Biome Order→Madness Pipeline & Audio/PA | M0 | 4 Shinies + sticker shader + `story_meshes.rs`, `StoryWorldOverlay`, 3 `g_*` shader globals, `default_bus_layout.tres`, music stems, 20-line PA queue + HUD subtitles | `cargo test` (PA/music/config), `test_story_triggers_and_biomes.gd`, `test_story_pa_and_audio.gd` |
| **M2** | Cinematography Director, Character Animations & Polite Cleaning Bots | M1 | In-place `OrbitCamera` Modes `0–5` (decoupled `process`), Ferret 6 story clips + `nose_socket`, Order/Madness NPC animations + 5 story locals, Stray Dog rig, Polite Cleaning Bot rig/physics, pooled prop/climax VFX helpers | `cargo test` (camera director, ferret/people anim, dog/bot FSM), `--smoke-test` |
| **M3** | Episode 1 Vertical Slice — *Foghorn Follies* | M1, M2 | `12` landmarks (`FireLookout` anchor + Rural tie-ins), `5` secret relic nods, `MainHoardDen` (`0/4 → 1/4`), Stray Dog + Ranger reunion, *Rusty Soup Ladle*, PA `#1–#5` | Full Ep 1 playthrough via `--story-stage ep1` + perf check |
| **M4** | Episode 2 — *Operation Crooked Flamingo* | M3 | `7` landmarks (`CulDeSacsPools` + `SuburbanSkatePark` + `HeritageAmphitheater`), `2` secret relic nods, `MainHoardDen` (`2/4`), velvet cloche + decibel meter + flamingos, *Cracked Teacup*, PA `#6–#8` | Full Ep 2 playthrough via `--story-stage ep2` + perf check |
| **M5** | Episode 3 — *The Blank-Cube Capers* | M3 *(parallel w/ M4)* | `9` landmarks (`CityArtMuseum` anchor + `SeafoodMarket` decoys), `2` secret relic nods, canonical `builders/vents.rs`, `MainHoardDen` (`3/4`), blank cubes + vault, *Old Photo*, PA `#9–#11` | Full Ep 3 playthrough + museum vent traversal + perf check |
| **M6** | Episode 4 & Hoard Den Twist — *Schedule Off the Rails* | M4, M5 | `5` landmarks (`MegalopolisLoop` derail API, `MetroSkybridgePlaza`, `CoastalLighthouse` vent riser, `ObservationDome` lower atrium), `3` secret relic nods, *Glowing Kid's Trophy*, `MainHoardDen` (`4/4`) treehouse pull-back, PA `#12–#16` | 4/4 reveal LOS/timing + derail test + perf check |
| **M7** | Observation Dome Climax Heist, Joyful Post-Game Sandbox & Regression Gate | M6 | `climax_dome.rs` (vent-dump grate, Founder desk drawer + sticker roll, skate ramp, shatterable Console, shutters), Beats `1–8`, PA `#17–#20`, post-game cheering sandbox, full `33`-landmark + RTX 5070 Vulkan regression | `test_story_climax_dome.gd`, full `--perf-bench` + `--capture-shots`, update `performance-monitoring.md` |

> **Landmark & secret coverage check:** `M3 (12 + 5)` + `M4 (7 + 2)` + `M5 (9 + 2)` + `M6 (5 + 3)` = **`33` authored landmarks** (`6 Frontier + 6 Rural + 3 Rurban + 4 Suburban + 1 PeriUrban + 8 Urban + 5 Megalopolis`) and **`12` secret sites** (`6 CaveSystem + 6 SecretArea`).

---

## 3. Standard Verification & Debug Command Block

Run after every milestone (always quote `"$ROOT_DIR"` because `frizzy foe` contains a space; `--headless` skips Forward+ GPU/compute and uses dummy audio):

```bash
ROOT_DIR="/home/moony/Documents/dev/projects/frizzy foe"
GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"

# 1. Pure-Rust unit/integration tests & GDExtension build (outputs to godot/.cargo-target/)
cargo test && cargo build

# 2. Re-bake world scenes/materials when materials.rs, prefabs.rs, or structural builders/*.rs change
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" -- --bake-world

# 3. Headless story verification suites (added progressively in M0, M1, M7; exit 0 iff 0 failures)
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --script res://scripts/test_story_state_and_save.gd
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --script res://scripts/test_story_triggers_and_biomes.gd
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --script res://scripts/test_story_pa_and_audio.gd
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --script res://scripts/test_story_climax_dome.gd

# 4. Standard smoke test & headless perf bench
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --quit-after 420 -- --smoke-test
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" -- --perf-bench /tmp/frizzy_bench_headless

# 5. Live Forward+ Vulkan GPU perf bench & showcase captures (RTX 5070)
DISPLAY=:0 "$GODOT_BIN" --path "$ROOT_DIR/godot" --windowed --resolution 1280x720 \
  --audio-driver Dummy -- --perf-bench /tmp/frizzy_bench_gpu
DISPLAY=:0 "$GODOT_BIN" --path "$ROOT_DIR/godot" --windowed --resolution 1280x720 \
  --audio-driver Dummy -- --capture-shots /tmp/frizzy_shots

# 6. Story CLI debug jump / reset / §7 config override flags (added in M0)
"$GODOT_BIN" --path "$ROOT_DIR/godot" -- --story-reset --story-stage ep1
"$GODOT_BIN" --path "$ROOT_DIR/godot" -- --story-stage climax6 --story-config res://data/story_config.cfg
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" -- --story-stage preclimax --skip-cinematics --smoke-test
```

**CLI & GDExtension Debug Surface (added in `M0`, matching `get_secret_discovery_stats` style in [app.rs](../rust/src/game/app.rs)):**
- CLI flags: `--story-stage <onboarding|ep1|ep2|ep3|ep4|preclimax|climax1..climax8|postgame>`, `--story-reset`, `--story-config <res_or_abs_path>`, `--skip-cinematics`.
- `#[func]` debug hooks on `FrizzyFoeGame`: `debug_story_state()`, `debug_set_story_stage(stage)`, `debug_emit_story_trigger(id)`, `debug_reload_story_save()`, `debug_reset_story_save()`, `debug_pa_queue_state()`.

---

## 4. Sequenced Milestones (`M0`–`M7`)

### M0: Story Core, Trigger Framework & Debug Harness

**Dependencies / Scope:** None (runs first; unlocks every subsequent milestone with zero visual/scene edits yet). Establishes pure-Rust story runtime, §7 data-driven creative config gates, INI save persistence, canonical `StoryTrigger` / `StoryEvent` bus, and CLI/GDExtension debug jump harness.

**Files (`[NEW]` / `[EDIT]`):**
- `[NEW]` `godot/data/story_config.cfg` — canonical §7 defaults (`relationship = OptionB`, `faction = TidyCorp`, `clue_mark = ChippedGoldStar`) plus documented alternate values.
- `[NEW]` `rust/src/game/story/mod.rs` — module facade & re-exports.
- `[NEW]` `rust/src/game/story/config.rs` — pure-Rust strict INI parser/validator (`Result<StoryConfig, String>`, zero silent fallbacks) for `relationship`, `faction`, `clue_mark`.
- `[NEW]` `rust/src/game/story/state.rs` — pure-Rust `StoryState`, `StoryPhase` (`Onboarding`, `EpisodePlay`, `PreClimaxReveal`, `Climax(Beat1..Beat8)`, `PostGameSandbox`), `BiomeMood` (`Order`, `Madness`, `Celebration`), `ShinyKind` (`RustySoupLadle`, `CrackedTeacup`, `OldPhoto`, `GlowingKidsTrophy`), `EpisodeId`, `shinies_collected: [bool; 4]`, `shinies_deposited: [bool; 4]`, `hoard_den_stage: u8` (`0..=4`), `fired_triggers: u128`, `derailed_loops: u8`.
- `[NEW]` `rust/src/game/story/events.rs` — bounded zero-alloc `Vec<StoryEvent>` queue with `drain_events()` (mirrors `ActivityTracker::drain_notifications()` in [tracker.rs](../rust/src/game/activities/tracker.rs)): `EpisodeCompleted`, `ShinyCollected`, `HoardDenStageAdvanced`, `BiomeShifted`, `PaLineQueued`, `CameraBeatRequested`, `ClimaxBeatEntered`, `DomeConsoleShattered`, `PostGameStarted`.
- `[NEW]` `rust/src/game/story/triggers.rs` — pure-Rust `StoryTriggerSpec`, `StoryTriggerKind` (`SpatialVolume`, `PhysicsImpulse`, `ItemGrabbed`, `HoardDeposit`, `GagCompleted`, `RailDerail`, `TimerElapsed`, `StateGate`), `StoryPredicate`, and zero-alloc `StoryTriggerEvaluator` (squared-distance / scalar math only).
- `[NEW]` `rust/src/game/story/pa_script.rs` — pure-Rust 20-line PA table keyed by `(PaLineId, FactionVariant, RelationshipVariant)` preserving exact line #2 (`"Puddle splashing is paused until further notice."`), priority, cooldown, optional `vo_res_path`, and Ep 4 prosody (`pause_at_ms`, `fade_tail_db`, `tone_profile: Polite | Cracked | Whispering | Celebratory`).
- `[NEW]` `rust/src/game/story/persistence.rs` — pure-Rust INI serializer/deserializer (`[meta] version = 1`) + thin Godot `FileAccess` helpers for `user://story_save.cfg`, mirroring [persistence.rs](../rust/src/game/input/persistence.rs).
- `[NEW]` `rust/src/game/story/bridge.rs` — thin Godot facade owning `StoryRuntime`, CLI flag parsing/stage jumping, and event dispatch stubs for `M1`/`M2` consumers.
- `[NEW]` `rust/src/game/story/tests.rs` — pure-Rust `cargo test` unit/integration tests.
- `[EDIT]` [game/mod.rs](../rust/src/game/mod.rs) — declare `pub mod story;`.
- `[EDIT]` [app.rs](../rust/src/game/app.rs) — attach `story: StoryRuntime` to `GameState`, tick inside `step_simulation` (`60 Hz`), parse `--story-stage` / `--story-reset` / `--story-config` / `--skip-cinematics`, extend `automated_run` check to suppress auto-PA in smoke/bench/capture runs, hook `PropTetherResult::Hoarded` and both `GagKind` completion sites (passive & `[E]`), expose 6 `debug_*` `#[func]` methods, clean up in `exit_tree`.
- `[NEW]` `godot/scripts/test_story_state_and_save.gd` — headless `SceneTree` verification script (restore/clean `user://story_save.cfg` on exit, matching [test_controller_input.gd](../godot/scripts/test_controller_input.gd)).

**Concrete Deliverables:**
- Deterministic pure-Rust `StoryState` supporting free-order `Ep 1–3`, `Ep 4` unlock or direct jump, `4/4 → PreClimaxReveal → Climax(Beat1..Beat8) → PostGameSandbox`.
- Strict config-gate loader allowing any §7 creative choice toggle without recompiling.
- `user://story_save.cfg` persistence *(note: `ChaosManager` and `ActivityTracker` currently have zero disk persistence; `story_save.cfg` establishes the pattern first so activities can adopt it later)*.
- Canonical `StoryTrigger` / `StoryEvent` hooks ready for both the master island and future `godot/scenes/gyms/*` scenes.
- All 20 PA line variants registered and validated in `pa_script.rs` (playback wired in `M1`).

**Verification Criteria:**
- `cargo test`: passes `StoryPhase` transitions (`Ep 1–3` free order, `4/4 → PreClimaxReveal → Climax(1..8) → PostGameSandbox`), trigger dedup bitmask & predicates, every §7 `story_config.cfg` permutation + invalid-key error rejection, `story_save.cfg` round-trip & corrupt-line resilience, all 20 PA lines including verbatim `#2` and Ep 4 trailing-off prosody flags.
- `cargo build`: `0` errors, `0` warnings.
- Headless `test_story_state_and_save.gd`: exit `0`, `0` failures, `user://story_save.cfg` cleanly restored/removed.
- Headless `--smoke-test` (`--quit-after 420`) with and without `--story-stage postgame --skip-cinematics`: exit `0`, `orphan_node_count == 0`, story CPU tick `< 0.05 ms`.

---

### M1: Story Items, Shared Sticker Clue, Biome Order→Madness Pipeline & Audio/PA

**Dependencies / Scope:** Requires **M0**. Builds all reusable story assets (4 Shinies, shared sticker decal shader with §7 alternates, Order/Madness props, hoard-scrap mesh builders), the `IslandWorld/StoryWorldOverlay` zero-rebuild swap pipeline, the 3 `g_*` shader globals, Godot audio bus topology, dynamic music stem mixer, and 20-line 3D PA loudspeaker + HUD subtitle queue.

**Files (`[NEW]` / `[EDIT]`):**
- `[NEW]` `rust/src/world/story_meshes.rs` — builders for the 4 Shinies (`StoryRustyLadle`, `StoryCrackedTeacup`, `StoryOldPhoto`, `StoryGlowingTrophy`), `StoryStickerRoll` + `TreehouseSketch`, `0/4` burrow baseline (`red blanket`, `bent twig`, `soda cap`, `loose pine needles`) + `1/4 → 4/4` treehouse scrap clusters & vent-dump burst subset, Order/Madness props (`PuddleCone`, `PinkFlamingo`, `BlankWhiteCube`, `ChecklistBoard`, `LawnChair`, `PaperAirplane`, velvet cloche, decibel meter, `FrostedShutters`, `ControlConsole`), and `PaLoudspeaker` horn marker. Keeps [mesh_cache.rs](../rust/src/world/mesh_cache.rs) focused.
- `[NEW]` `rust/src/world/story_decals.rs` — shared sticker/decal attachment helpers supporting `mark_variant` (`0=GoldStar, 1=CrayonInitial, 2=RedRibbon`) and chalk-art / kid-drawing / puddle decals (`cast_shadow = OFF`).
- `[NEW]` `rust/src/world/story_overlay.rs` — canonical owner of `IslandWorld/StoryWorldOverlay/LM_<Id>/{OrderGroup, MadnessGroup}` mounting, zero-rebuild visibility + physics toggle (mirroring `WorldStreamer::set_scene_prop_inactive` in [streamer.rs](../rust/src/world/streamer.rs)), and applying saved `BiomeMood` on `LandmarkActivation` for unloaded landmarks (`> 300 m`).
- `[NEW]` `godot/shaders/story_sticker.gdshader` — `uniform int mark_variant`, `peel_amount`, `tint`; explicit `render_mode`.
- `[NEW]` `godot/shaders/story_decal.gdshader` — `StoryPrintAtlas` shader for checklists, *"PAUSED"*, *"Specimen #0"*, *"LATE? / FUN? / WOBBLE!"*, kid drawings/macaroni glitter, and chalk-art murals.
- `[NEW]` `godot/assets/world/textures/old_photo_albedo.png`, `mark_gold_star.png`, `treehouse_sketch_albedo.png` (plus optional §7 alternate atlas layers and `story_print_atlas.png`).
- `[NEW]` `godot/default_bus_layout.tres` — buses `Master` (bus `0`, preserves `UnderwaterController` runtime LPF `eff_idx`), `SFX → Master`, `Music → Master` (gentle PA ducking), `PA → Master` (bandpass megaphone EQ + light outdoor slapback).
- `[NEW]` `rust/src/game/music.rs` — dynamic phase-locked music stem mixer (`elevator_base`, `guitar_bounce`, `bass_claps`, `tuba_groove`, `kazoo_lead`, `crowd_cheer`) using pure-Rust crossfade weight math + `AudioStreamWav` (`LOOP_FORWARD`) / `AudioStreamSynchronized` playback guarded by `AudioServer::get_bus_count()`.
- `[NEW]` `rust/src/game/pa_system.rs` — world loudspeaker registry, pooled `3` `AudioStreamPlayer3D` emitters dynamically bound to nearest speakers (`< 90 m`, bus `"PA"`, `max_distance = 110.0`) + `2D` `PA`-bus global fallback (`#15`, `#16`, `#19`, `#20`), priority queue (`Climax > PreClimax/PostGame > ResolutionCrack > Ambient`), Ep 4 trailing-off timing/pitch/fade envelope, procedural radio-blip default + optional `res://assets/audio/pa/` `.ogg` override slot.
- `[EDIT]` [materials.rs](../rust/src/world/materials.rs) — add `MaterialKey` slots: `RustIron`, `CrackedPorcelain`, `FrostedGlass`, `FlamingoPink`, `StoryPrintAtlas`, plus `StoryConfig` sticker/ribbon reuse (`VelvetRed`, `Gold`, `HoardGlow`, `AncientRelicGold`, `VentMetal`, `WoodPlank`, `WoodDark`, `CardboardBox`, `HayGold`, `GlassCyan`, `WarmLampGlow`, `DrywallWhite`, `HighwayOrange`, `ChalkboardSlate`).
- `[EDIT]` [builders/mod.rs](../rust/src/world/builders/mod.rs) (`enum PropKind`), [props.rs](../rust/src/physics/props.rs) (`ALL_PROP_KINDS`, slug/meta/collider/gravity/hit-radius maps + `StoryShinyId` persistence hook in `PropTetherResult::Hoarded`), [tuning.rs](../rust/src/physics/tuning.rs) (`prop_physics_profile`), [mesh_cache.rs](../rust/src/world/mesh_cache.rs), [prefabs.rs](../rust/src/world/prefabs.rs) (auto-bakes via `bake_prop_prefab`), [world/mod.rs](../rust/src/world/mod.rs) (declare new modules).
- `[EDIT]` [streamer.rs](../rust/src/world/streamer.rs) — ignore `StoryState` / `StoryWorldOverlay` in `collect_scene_props`, notify `story_overlay.rs` on `LandmarkActivation`.
- `[EDIT]` [project.godot](../godot/project.godot) — add `g_biome_madness`, `g_dome_frost`, `g_story_celebration` under `[shader_globals]`, and set `[audio] buses/default_bus_layout = "res://default_bus_layout.tres"`.
- `[EDIT]` [terrain.gdshader](../godot/shaders/terrain.gdshader), [foliage.gdshader](../godot/shaders/foliage.gdshader) (add pine lean/crook vertex offset driven by `g_biome_madness.x`), [grass.gdshader](../godot/shaders/grass.gdshader), [sky.gdshader](../godot/shaders/sky.gdshader), [screen_fx.gdshader](../godot/shaders/screen_fx.gdshader).
- `[EDIT]` [audio.rs](../rust/src/game/audio.rs) — route `SfxPlayer0..7` onto `SFX` bus; add `2–4` dedicated chime/story voices so PA/stings never starve SFX.
- `[EDIT]` [hud.rs](../rust/src/game/hud.rs) — add dirty-checked, buffer-reused PA subtitle pill at lower-center `x = 290..920, y = 604..658` (`1280×720` base, clearing `ABILITY_CLUSTER x <= 184`, `GEAR_DOCK x >= 936`, `GEAR_STATUS x >= 972 / y >= 612`, `PROMPT_PANEL y = 666..696`), auto-hidden when `set_cinematic_hud_suppressed(true)`.
- `[EDIT]` [app.rs](../rust/src/game/app.rs) & `rust/src/game/story/bridge.rs` — push dirty-checked `g_*` shader globals via `RenderingServer.global_shader_parameter_set(...)`, wire `pa_system` + `music` + `story_overlay`, register all story materials and `MultiMesh` templates in `spawn_shader_prewarm_cluster`.
- `[NEW]` `godot/scripts/test_story_triggers_and_biomes.gd` — headless verification of `StoryWorldOverlay` zero-rebuild toggling, `ChaosProps` exclusion, `g_*` shader globals, and `Order → Madness` collision disablement.
- `[NEW]` `godot/scripts/test_story_pa_and_audio.gd` — headless verification of `Master`/`SFX`/`Music`/`PA` bus layout, `UnderwaterController` LPF compatibility, PA priority queue, subtitle bounds, and deterministic playback of all 20 lines under dummy audio.

**Concrete Deliverables:**
- Complete asset pipeline for the 4 Locked Shinies (with `StoryShinyId` metadata), configurable chipped gold star sticker clue (+ §7 alternates), desk sticker roll, treehouse sketch, hoard scraps, and Order/Madness props (reusing existing `PropKind::Balloon`).
- Zero-rebuild `OrderGroup` / `MadnessGroup` visibility + physics-sleep swapping (`< 0.1 ms`), plus `g_biome_madness` pine-lean & warmth shading.
- Dynamic 6-stem music mixer + pooled 3D PA loudspeaker queue + non-overlapping HUD subtitle pill.

**Verification Criteria:**
- Run `--bake-world` after `materials.rs` / `prefabs.rs` edits; exit `0`, zero missing `.res` references.
- `cargo test && cargo build`: passes pure-Rust music stem weights (`[0.0, 1.0]`), `PropKind` round-trip slugs, decal config variants, and overlay state mapping.
- Headless `test_story_triggers_and_biomes.gd` & `test_story_pa_and_audio.gd`: exit `0`, `0` failures, `orphan_node_count == 0`.
- Live GPU `--perf-bench`: `pipeline_compile_delta == 0` post-boot, `stream_ms` and `draw_calls_total` show no regression vs. baseline, `0` draws contributed by hidden `OrderGroup`/`MadnessGroup`.

---

### M2: Cinematography Director, Character Animations & Polite Cleaning Bots

**Dependencies / Scope:** Requires **M0** and **M1** (uses `StoryEvent::CameraBeatRequested`, `MaterialPalette`/`MeshCache` slots, `g_dome_frost`/`g_story_celebration` hooks, and audio buses). Upgrades `OrbitCamera` in place, adds Ferret expressive story clips + `nose_socket`, expands `people/` animation into Order vs. Madness + 5 named story locals, builds the new Stray Dog quadruped and Polite Cleaning Bot rigs, and adds pooled prop/climax VFX helpers.

**Files (`[NEW]` / `[EDIT]`):**
- `[NEW]` `rust/src/player/camera_director.rs` — pure-Rust priority blend stack (`Modes 0–5`), cubic/smoothstep easing, skip rules, and zero-UI-text flag (re-exported via [player/mod.rs](../rust/src/player/mod.rs), tested under `cargo test`).
- `[EDIT]` [camera.rs](../rust/src/player/camera.rs) — extend `OrbitCamera` in place with `CameraDirector`, split `update_collision_ray(...)` (`60 Hz` tick) from visual `step_visual_pose(dt)` (`process`), and lower `FOV_TOTAL_MIN_DEG` from `52.0` to `50.0` (updating unit tests) so Beat 6's `FOV 66°→50°` dolly-zoom does not silently clamp.
- `[EDIT]` [ferret/animation.rs](../rust/src/player/ferret/animation.rs) — pure-Rust `FerretStoryAnim` enum (`SniffSneeze`, `ProudButtBopDook`, `VentCrawlWiggle`, `SootShake`, `TrophyPunt`, `NoseStickerFlap`).
- `[EDIT]` [ferret/rig.rs](../rust/src/player/ferret/rig.rs) & [ferret/mod.rs](../rust/src/player/ferret/mod.rs) — add `nose_socket: Gd<Node3D>` on `HeadAttach` (near `WHISKER_ANCHOR_Z_M = 0.172` in `rig.rs`); add velocity-driven `EarL`/`EarR` flap + Beat 6 wide-eyed determination override inside `apply_ragdoll_transforms`; pass `story_anim` & `in_vent` from `FerretAgent`.
- `[EDIT]` [people/animation.rs](../rust/src/physics/people/animation.rs) — add `biome_mood: BiomeMood` and `AnimLocomotionState` variants (`OrderMarch`, `OrderIdle`, `CheerWave`, `Clap`, `Dance`, `Lounge`, `PaperPlaneToss`, `StoryAct(StoryActKind)`); suppress `seed_phase_rad` desync in Megalopolis `OrderMarch`. Keep zero heap allocs & knee non-hyperextension invariant across `PERSON_BONE_COUNT = 13`.
- `[EDIT]` [pedestrian_paths.rs](../rust/src/world/pedestrian_paths.rs) & [ambient_crowds.rs](../rust/src/world/ambient_crowds.rs) — add per-district `order_mode: bool` multiplier (line strictness, `CORNER_PAUSE`, dodge wobble, unison phase lock).
- `[EDIT]` [ragdoll_npc.rs](../rust/src/physics/ragdoll_npc.rs) — wire `biome_mood` honoring `ANIM_LOD_FULL_DIST_M` / `ANIM_LOD_HALF_DIST_M`; add `StoryLocalId` hooks for Lookout Ranger (`ParkRanger`), HOA President (`OfficeCommuter`), Skate-Park Kid (`SkaterBoy`), Museum Curator (`BeretArtist`), and The Founder (`VestGrandpa`).
- `[NEW]` `rust/src/physics/dog.rs` — pure-Rust quadruped animation & reunion state machine + thin Godot bridge (**Stray Dog**, ~9-bone/capsule rig: `TreelineLurk`, `EchoChase`, `SlobberyTackle`, `HappyTailWag`). Keeps `physics/people/` strictly humanoid.
- `[NEW]` `rust/src/physics/cleaning_bot.rs` — pure-Rust AI/bumper FSM + thin Godot bridge (**Polite Cleaning Bot**, `<= 8` pooled in Dome + optional `2` in Museum lobby): `sphere_12x6` dome + `torus_12x6` foam bumper + `cyl_8` mop arms + chime beacon (`vehicle_emissive.gdshader`); non-lethal `<= 6.5 m/s` horizontal + `2.2 m/s` pop re-centering impulse on `COLLISION_LAYER_VEHICLES`; clips `PatrolHover`, `RecenterNudge`, `BonkWobble`, `VentDumpPanicSpin`, `PostGameParty`.
- `[EDIT]` [physics/mod.rs](../rust/src/physics/mod.rs) — declare `pub mod dog; pub mod cleaning_bot;`.
- `[EDIT]` [vfx_particles.rs](../rust/src/game/vfx_particles.rs) — add `emit_feather_burst` (recolored `Confetti`) and `emit_story_shatter_finale(...)` composing existing `WORLD_PARTICLE_POOL_CAP = 512`, `DYNAMIC_LIGHT_POOL_CAP = 4`, `SHOCKWAVE_POOL_CAP = 3`, `screen_fx.gdshader`, and `ability_vfx.gdshader` Modes `1` (`dome_soap_iridescent`) & `4` (`ring_disco_rainbow`). Zero new `.gdshader` files or pool allocations.
- `[EDIT]` [hud.rs](../rust/src/game/hud.rs) — add `set_cinematic_hud_suppressed(bool)` (keeps `screen_fx.gdshader` active for Beat 6).
- `[EDIT]` [app.rs](../rust/src/game/app.rs) — move visual camera updates into `process(dt)`, wire combined `ability_scale.min(story_scale)` into [time_freeze.rs](../rust/src/physics/time_freeze.rs), add automated/headless bypass (`smoke_mode`, `bench_runner`, `capture_*_dir`, `--skip-cinematics`, `get_rendering_device() == null`), and prewarm Stray Dog, Cleaning Bot, and glass-shard materials in `spawn_shader_prewarm_cluster`.

**Concrete Deliverables:**
- Complete canonical `OrbitCamera` + `CameraDirector` blend stack (Modes `0–5`, zero snap-cuts, full automated/headless bypass).
- Expressive ferret story acting + `nose_socket` sticker target + velocity ear-flap ragdoll dive.
- Full Order→Madness crowd shift + 5 named story locals + Stray Dog quadruped + non-lethal bumper-car Polite Cleaning Bots.
- Prewarmed, `cast_shadow = OFF` pooled VFX choreography ready for Ep 1–4 and Beat 7.

**Verification Criteria:**
- `cargo test && cargo build`: passes `CameraDirector` priority/override/skip/bypass tests, `FerretStoryAnim` timer & bone-bound invariants, `people/animation.rs` knee/zero-alloc invariants, `dog.rs` & `cleaning_bot.rs` FSM transitions (impulse clamps `<= 6.5 m/s`).
- Headless `--smoke-test` (`--quit-after 420`): exit `0`, camera bypass completes Modes `2–5` in `0` frames, `story_time_scale` resets to `1.0`, `orphan_node_count == 0`.
- Live GPU `--perf-bench`: `pipeline_compile_delta == 0` post-boot, `physics_ms p95 < 4.0 ms`, dog + 8 bots combined CPU `< 0.10 ms`.

---

### M3: Episode 1 Vertical Slice — Frontier & Rural (*Foghorn Follies*)

**Dependencies / Scope:** Requires **M1** and **M2**. Ships the complete playable vertical slice proving every story pillar end-to-end: onboarding PA `#1–#2`, Frontier/Rural Order→Madness shift across **12 landmarks + 5 secret sites**, `MainHoardDen` (`0/4 → 1/4`), *The Rusty Soup Ladle*, Stray Dog + Lookout Ranger reunion, biome bloom postcard pan, and `guitar_bounce` + `kazoo_lead` music stem bloom.

**Files (`[NEW]` / `[EDIT]`):**
- `[NEW]` `rust/src/world/main_hoard_den.rs` & `[NEW]` `godot/scenes/world/main_hoard_den.tscn` — canonical `MainHoardDen` host extending `build_hoard_den_node` ([builders/mod.rs](../rust/src/world/builders/mod.rs)) at candidate clear patch **`(-760.0, y, -585.0)`** on the north Frontier–Rural seam (`FRONTIER_RURAL_SEAM_ZX` in [map/mod.rs](../rust/src/world/map/mod.rs)), with pure-Rust `IslandMap` unit test proving `is_land`, `height > 20 m`, `District::Frontier`, road/landmark/secret clearance, and unobstructed terrain LOS to `ObservationDome (1550.0, -675.0)` (`~2.2°` N of due east, clearing all 9 `SKYLINE_SPIRES`!). Houses baked `0/4` burrow (`red blanket`, `bent twig`, `soda cap`, `loose pine needles`) + dynamic `Stage_1..Stage_4` children (all 4 stages authored cleanly so `M4–M6` simply activate them).
- `[EDIT]` [districts.rs](../rust/src/world/districts.rs) & [dressing/spatial.rs](../rust/src/world/dressing/spatial.rs) — add narrow `28 m` clearing + east sightline wedge (matching `LOOKOUT_LOS_CORRIDOR_M`) and `-15..+8 m` SW/W camera pull-back clearing around `MainHoardDen`.
- `[EDIT]` [frontier.rs](../rust/src/world/builders/frontier.rs) — `FireLookout` structural mounts for brass **foghorn + jam socket** (pine cone / rubber boot input flipping horn to goose honk), **Tidy checklist stash box** (*Rusty Soup Ladle*), and **treeline stray-dog gate** (`StaticBody3D` latch).
- `[EDIT]` [rural.rs](../rust/src/world/builders/rural.rs) — tie-in sockets for `RedBarnWindmill`, `AppleOrchardMarket`, and `CountryFairground` (reuse existing `HighStrikerBell` `GagKind::BellShockwave` & `HayBouncer`).
- `[EDIT]` `rust/src/world/story_overlay.rs` — populate Ep 1 `OrderGroup` (orange *"PAUSED"* puddle cones, checklist boards, neat firewood cubes, ranger clipboard) and `MadnessGroup` (open mud puddles, crooked pine **rope swings**, dog toys, balloons, crooked camp chairs) across the 12 Ep 1 landmarks + `MainHoardDen` `Stage_1` (stilts, knotted rope ladder, funnel, *Rusty Soup Ladle*).
- `[EDIT]` `rust/src/game/story/triggers.rs` & `rust/src/game/story/pa_script.rs` — register Ep 1 trigger set (`T_ONB_*`, `T_EP1_*`, see §7) and optional relic nod triggers for the 5 Ep 1 secrets (`Whispering Crystal Caverns`, `Twin Falls Grotto`, `Alpine Tarn Shrine`, `Bluff Hollow Smuggler Den`, `Orchard Root Cellar`).

**Concrete Deliverables:**
- **Items & Wearables:** *The Rusty Soup Ladle* (chipped gold star sticker near rim, `SniffSneeze` peanut-butter hook), foghorn jam boot/pine cone, lanyard key, `Stage_1` scraps, puddle cones, balloons (`PropKind::Balloon`). Pairs naturally with `#3 Golden Ladle`, `#2 Roller Skates`, `#6 Soda Jetpack`, `#15 Glider Wings`, `#64 Party-Blower Kazoo Mask`.
- **Locations (12 landmarks + 5 secrets):** `FireLookout` *(anchor)*, `PineRidgeCampground`, `WildernessLodge`, `HistoricCaveMine`, `ScenicFallsViewpoint`, `TimberMill`, `RedBarnWindmill`, `AppleOrchardMarket`, `EquestrianRanch`, `RiverKayakPicnic`, `CoveredBridge`, `CountryFairground`, plus `MainHoardDen` (`0/4 → 1/4`).
- **Cinematography / Audio / Anim / VFX:** PA lines `#1–#5` (line `#5` Ranger crack), foghorn goose-honk puff (`18` smoke puffs + `7.0 m` gold shockwave + `shake 0.18`), Ranger `FoghornPull`/`ClipboardDrop`/`FetchToss` + Stray Dog `TreelineLurk`/`EchoChase`/`SlobberyTackle`/`HappyTailWag`, `g_biome_madness.x` `0 → 1` (crooked pines + golden amber lift), `BiomeBloomPostcard` pan (`2.8 s`), `DenDepositFraming` (`1.8 s`), `guitar_bounce` + `kazoo_lead` stems.

**Verification Criteria:**
- `cargo test`: **`MainHoardDen` coordinate/height/district/road/LOS test MUST pass before running `--bake-world`.** Also passes Ep 1 trigger chain tests (`T_EP1_FOGHORN_JAM → T_EP1_DOG_REUNION → T_EP1_LADLE_PICKUP → T_EP1_DEN_1_4`).
- `--bake-world` succeeds (`0` errors); headless `--smoke-test` + `test_story_triggers_and_biomes.gd` exit `0`, `orphans == 0`.
- Playable vertical slice check via `--story-stage ep1`: complete Ep 1 loop start-to-finish, verify *Rusty Soup Ladle* persists across save/reload (`user://story_save.cfg`), `g_biome_madness.x == 1.0`, `MainHoardDen` shows `1/4` stilts/ladder, live GPU `--perf-bench` shows `pipeline_compile_delta == 0` post-boot and zero `stream_ms` / `draw_calls_total` regression.

---

### M4: Episode 2 — Suburban & Rurban (*Operation Crooked Flamingo*)

**Dependencies / Scope:** Requires **M3** *(proven vertical-slice recipe; parallelizable with `M5`)*. Delivers **7 landmarks + 2 secret sites**, Perfection Contest stage, velvet cloche (*"Specimen #0: Unacceptable Imperfection"*), flamingo conga line, popping decibel meter, skate-park barricade removal, *The Cracked Teacup*, `MainHoardDen` `2/4`, PA `#6–#8`, and `bass_claps` stem.

**Files (`[NEW]` / `[EDIT]`):**
- `[EDIT]` [suburban.rs](../rust/src/world/builders/suburban.rs) — `CulDeSacsPools` (`225, 20`) mounts for Perfection Contest stage, judge's scorecard table, velvet cloche socket, mirrored flamingo row, and decibel meter; `SuburbanSkatePark` (`240, 270`) halfpipe barricade mount (reuses existing `TrickScooter` / `BmxBike` spawns).
- `[EDIT]` [rurban.rs](../rust/src/world/builders/rurban.rs) — wire `HeritageAmphitheater` (`-185, -145`) existing `GagKind::SonicAmp` into decibel meter pop; tie-in sockets at `BotanicalGarden` and `GolfCourseClubhouse`.
- `[EDIT]` `rust/src/world/story_overlay.rs` — populate Ep 2 `OrderGroup` (synced sprinklers, velvet cloche, mirrored flamingos, *"SILENCE"* signs, skate-park symmetry barricade) and `MadnessGroup` (rainbow sprinkler geysers, wobbly `PinkFlamingo` conga physics bodies, crooked `LawnChair`s, rainbow chalk-art murals, mailbox balloons, *"999% WOBBLY"* scorecard flip, roaring skate park) across the 7 Ep 2 landmarks; enable `MainHoardDen` `Stage_2` (porch deck, fence-slat railing, chalk flag, ribbon, teacup chimney).
- `[EDIT]` `rust/src/game/story/triggers.rs` & `rust/src/game/story/pa_script.rs` — register `T_EP2_*` triggers and optional relic nod hooks (`Glowshroom Warren`, `Cul-de-Sac Bunker Hideout`).

**Concrete Deliverables:**
- **Items & Wearables:** *The Cracked Teacup* (chipped gold star beside glued crack), velvet cloche, `PinkFlamingo`, crooked `LawnChair`, `ChecklistBoard`, rainbow chalk decals, balloons. Pairs naturally with `#1 Red Solo Cup`, `#13 Rubber Duck Floatie`, `#93 Helium Balloon Bunch`, `#59 Tinfoil Conspiracy Hat`, `#70 HOA Reading Glasses`, `#50 Self-Checkout Scanner`.
- **Locations (7 landmarks + 2 secrets):** `CulDeSacsPools` *(anchor)*, `SuburbanSkatePark`, `WaterTower`, `StripMall`, `BotanicalGarden`, `HeritageAmphitheater`, `GolfCourseClubhouse`, plus `MainHoardDen` (`2/4`).
- **Cinematography / Audio / Anim / VFX:** PA lines `#6–#8` (Curb C chalk dragon crack), cloche champagne-cork pop (`14` smoke + `28` confetti + gold light + `fov_punch +3.5°` + `PlungerPop`/`BubblePop`), decibel needle spring-off (`22` sparks + `9.5 m` cyan shockwave + `shake 0.30` + detached needle spin), HOA President `ProtractorSweat`/`SheepishGrin` + Skate-Park Kid `SkateOllieWhoop`/`CheerWave`, `g_biome_madness.y` `0 → 1`, `BiomeBloomPostcard`, `DenDepositFraming`, `bass_claps` stem.

**Verification Criteria:**
- `cargo test && cargo build`: passes Ep 2 trigger progression, decibel threshold logic, and `2/4` free-order den stage increment (works whether done before or after Ep 1/Ep 3!).
- `--bake-world` (if structural mounts changed) + headless `--smoke-test` + `test_story_triggers_and_biomes.gd`: exit `0`, `orphans == 0`.
- Playable check via `--story-stage ep2`: removing symmetry barricade clears `StaticBody3D` collision cleanly so scooters/BMX ride halfpipe; live GPU `--perf-bench` keeps `pipeline_compile_delta == 0` post-boot and zero draw-call spike.

---

### M5: Episode 3 — Urban & Peri-Urban (*The Blank-Cube Capers*)

**Dependencies / Scope:** Requires **M3** *(parallelizable with `M4`)*. Introduces the canonical playable air-vent builder (`builders/vents.rs`), upgrades `CityArtMuseum`'s raw `EastVentLintel` gap into a crawlable vent tube, delivers **9 landmarks + 2 secret sites**, blank minimalist cube swaps, museum vault recess, *The Old Photo*, `MainHoardDen` `3/4`, PA `#9–#11`, and `tuba_groove` stem.

**Files (`[NEW]` / `[EDIT]`):**
- `[NEW]` `rust/src/world/builders/vents.rs` — canonical pure-Rust descriptors (`VentSegmentSpec`, `VentFanSpec`, `VentGrateSpec`) + thin Godot helper `add_air_vent_duct(...)`: hollow 4-wall `StaticBody3D` tubes (`>= 1.6 × 1.6 m` inner clearance, `0.18 m` wall thickness), `VentMetal` material, `PastelMint` spinning fans wired into `SpinnerSpec` with soft radial bounce `Area3D`, and breakaway/hinged grates. Reused by `M6` (`CoastalLighthouse`) and `M7` (`ObservationDome`).
- `[EDIT]` [builders/mod.rs](../rust/src/world/builders/mod.rs) — declare `pub mod vents;`.
- `[EDIT]` [urban.rs](../rust/src/world/builders/urban.rs) — upgrade `CityArtMuseum` (`808, 332`): replace raw gap beneath `EastVentLintel` (`x = +14.0, y = 0..5.2, z = -3..+3`) with framed `VentMetal` intake mouth (`y = 0.5..2.5` + jetpack ramp lip), interior L-tube toward `MezzanineDeck` (`y = 4.5`), fan, and breakaway grate dropping into recessed **vault alcove** behind `BackWall` (`z = -11.0`). Add pedestal/decoy swap sockets (`Pedestal_01..03`, `GlassCase_08..09`, `VelvetStanchion_04..07`).
- `[EDIT]` `rust/src/world/story_overlay.rs` — populate Ep 3 `OrderGroup` (`BlankWhiteCube` covers, velvet ropes via `VelvetStanchion`, *"NO SMUDGES"* plaques, lobby stanchion sensors + optional `2` Polite Cleaning Bots) and `MadnessGroup` (taped kid drawings, macaroni-glitter banners, chalk murals, tipped traffic-cone sculptures, outdoor string lights, confetti, balloons) across the 9 Ep 3 landmarks; enable `MainHoardDen` `Stage_3` (cardboard-shingle wall, crayon-glass shard, folded kid drawings, framed *Old Photo* window).
- `[EDIT]` `rust/src/game/story/triggers.rs` & `rust/src/game/story/pa_script.rs` — register `T_EP3_*` triggers (incl. `SeafoodMarket` `FloppyFish`/`CoffeeCup`/`TrafficCone` decoy swaps) and optional relic nod hooks (`Freight Yard Hidden Vault`, `Seawall Smuggler Arch`).

**Concrete Deliverables:**
- **Items & Wearables:** *The Old Photo* (creased snapshot, face slightly obscured on first grab, chipped gold star bottom-right, `SniffSneeze` peanut-butter-and-rain hook), `BlankWhiteCube`, kid drawings/macaroni decals, decoy swaps (`CoffeeCup`, `TrafficCone`, `FloppyFish` from `SeafoodMarket`). Pairs naturally with `#5 Space Helmet` (`Planetarium`), `#19 Tuba Horn`, `#20 Grapple Plunger`, `#25 Disco Afro`, `#32 Mime Beret`, `#79 Ferret Sock-Thief Cape`.
- **Locations (9 landmarks + 2 secrets):** `CityArtMuseum` *(anchor)*, `FoodTruckPlaza`, `Planetarium`, `FountainSquare`, `ClockTowerPlaza`, `SeafoodMarket`, `BoardwalkMarina`, `Aquarium`, `ArcadeBazaar`, plus `MainHoardDen` (`3/4`).
- **Cinematography / Audio / Anim / VFX:** PA lines `#9–#11` (macaroni glitter crack), Ferret `VentCrawlWiggle` + `SootShake` + continuous vent lint/confetti exhaust (`FerretAgent` `256`-cap pool), Museum Curator `WhiteGlovePose` + `CrayonSlipAndLaugh`, `g_biome_madness.z` `0 → 1`, `BiomeBloomPostcard`, `DenDepositFraming`, `tuba_groove` stem.

**Verification Criteria:**
- `cargo test && cargo build`: passes `vents.rs` inner-clearance (`>= 1.6 m`) invariant tests and Ep 3 decoy/vault trigger tests.
- `--bake-world` succeeds cleanly; headless `--smoke-test` + `test_story_triggers_and_biomes.gd`: exit `0`, `orphans == 0`.
- Playable check via `--story-stage ep3`: ferret jetpacks cleanly through Museum east vent with zero camera spring-arm clipping, swaps cube decoys, grabs *Old Photo*, delivers to den (`3/4` house silhouette legible!), live GPU `--perf-bench` passes `pipeline_compile_delta == 0`.

---

### M6: Episode 4 & Hoard Den Twist — Megalopolis (*Schedule Off the Rails*)

**Dependencies / Scope:** Requires **M4** and **M5** *(all 3 prior episodes must exist so `0/4 → 4/4` Main Hoard Den treehouse pull-back triggers organically)*. Adds canonical `RailScheduleState` derail API to `VehicleWorld`, `CoastalLighthouse` exterior vent riser (reusing `vents.rs`), `MegalopolisLoop` switch levers + departure boards, `MetroSkybridgePlaza` turnstiles, `ObservationDome` lower atrium Trophy lock, `MainHoardDen` `4/4` **3.5 s pull-back reveal**, frosted Dome shutters rising (`g_dome_frost 0 → 1`), and PA `#12–#16`.

**Files (`[NEW]` / `[EDIT]`):**
- `[EDIT]` [vehicles/mod.rs](../rust/src/physics/vehicles/mod.rs) — add canonical `RailScheduleState` (`OnTime` / `DerailedFestive`, variable speed, slight comedic car sway, confetti flags) on `VehicleKind::RailTrain(loop_id)` (`TRAIN_CAR_COUNT = 2`), replacing fixed `speed: 22.0` closed-loop constraint cleanly with zero duplicate train controller.
- `[EDIT]` [megalopolis.rs](../rust/src/world/builders/megalopolis.rs) —
  - `CoastalLighthouse`: attach exterior wrap-in `VentMetal` riser chute (`vents.rs`) from `MaritimeMuseum` roof / `Landing1` (`y = 7.45`) up to a collared cutout on `LanternBalcony` (`y = 22.0`) with updraft fan blades (solves solid `LighthouseTower` cylinder).
  - `MetroSkybridgePlaza` (`1384.835, -244.710`): physics-jam **turnstiles** + departure board mount + updraft aim guide from `HelipadUpdraft` (`y = 5.72`) toward `ObservationDome` intake.
  - `ObservationDome` lower atrium (`ObservatoryCore`, `14 × 14 m`): sealed display lock casing mount for *The Glowing Kid's Trophy* (structural doorway/frame mount only — no frosted glass baked into `glass_dome.res`!).
- `[EDIT]` `rust/src/world/story_overlay.rs` — mount `MegalopolisLoop` station switch levers & flip departure boards (*"LATE? / FUN? / WOBBLE!"*) across all 4 stations (*Lighthouse Terminal*, *Observation Dome Stop*, *Star Fort Overlook*, *Carnival Pier Express* from [networks.rs](../rust/src/world/map/networks.rs)); Ep 4 `OrderGroup` (lane arrows, sealed atrium lock, suitcase stacks) & `MadnessGroup` (festive tram floats, rooftop crooked lawn chairs, chalk art, balloons); enable `MainHoardDen` `Stage_4` (crooked spire, rail spike, bulb wire, tin-foil star banner, Trophy lantern slot) and `ObservationDome` sibling **`FrostedShutters`** overlay driven by `g_dome_frost`.
- `[EDIT]` `rust/src/game/story/triggers.rs` & `rust/src/game/story/pa_script.rs` — register `T_EP4_*` triggers, optional relic nod hooks (`Basalt Tide Vault`, `Star Fort Catacombs`, `Stargazer Sub-Vault`), and `T_PRECLIMAX_DEN_4_4` → PA `#15` → `T_PRECLIMAX_DOME_LOCK` → PA `#16`.

**Concrete Deliverables:**
- **Items & Wearables:** *The Glowing Kid's Trophy* (tin-foil cup, crooked clay base, warm glow, chipped gold star on base), `Stage_4` scraps, station switch levers, departure boards, jam turnstiles. Pairs naturally with `#9 Crown of Chaos`, `#22 Chrono Stopwatch`, `#24 Fireworks Pack`, `#56 Toy Train Conductor Cap`, `#45 Dual Roomba Paws`, `#99 Tax-Audit Briefcase`.
- **Locations (5 landmarks + 3 secrets):** `ObservationDome` *(lower atrium)*, `CoastalLighthouse`, `HistoricFort`, `CarnivalPier`, `MetroSkybridgePlaza`, plus 4 `MegalopolisLoop` stations & `MainHoardDen` (`4/4`).
- **Cinematography / Audio / Anim / VFX:** PA `#12–#14` (Ep 4 trailing-off / pier memory slip) + `#15–#16` (`4/4` alert & Dome lockdown); Ferret `ProudButtBopDook`; **`DenTreehouseReveal` (Mode 4, `3.5 s`, zero UI text, `FOV 66°→54°`, `arm 4.2→11.8 m`)** framing glowing Trophy treehouse shadow beside Old Photo + distant frosted `ObservationDome` rising (`g_dome_frost: 0 → 1`) + music-box echo of Frontier kazoo melody; `g_biome_madness.w` `0 → 1` (`Megalopolis` commuters unlock from unison `OrderMarch`).

**Verification Criteria:**
- `cargo test && cargo build`: passes `RailScheduleState` derail state transitions, `4/4 → PreClimaxReveal` transition gate, and Ep 4 PA trailing-off metadata checks.
- `--bake-world` succeeds cleanly; headless `--smoke-test` + `test_story_triggers_and_biomes.gd`: exit `0`, `orphans == 0`.
- Playable check via `--story-stage preclimax` (and full `ep4`): verify `MainHoardDen` `4/4` camera pull-back displays **zero HUD text**, frames unobstructed east sightline to frosted `ObservationDome`, and hands control straight back with the bundled hoard ready; live GPU `--perf-bench` passes `pipeline_compile_delta == 0`.

---

### M7: Observation Dome Climax Heist, Joyful Post-Game Sandbox & Regression Gate

**Dependencies / Scope:** Requires **M6**. Retrofits `ObservationDome` upper ring (`UpperGallery` `r = 15.5, y = 8.8`, `TelescopeHub` `y = 13.0`), implements **Climax Beats `1–8`**, PA `#17–#20`, persistent **Joyful Post-Game Sandbox**, full `33`-landmark + `12`-secret regression audit, and live RTX 5070 Vulkan benchmark sign-off.

**Files (`[NEW]` / `[EDIT]`):**
- `[NEW]` `rust/src/world/climax_dome.rs` — canonical owner of `ObservationDome` climax set-pieces: giant SW intake vent bellmouth + curved `VentMetal` duct tube with `2–3` spinning `PastelMint` fans (`vents.rs`), overhead **vent-dump ceiling drop chute & whackable grate** (Beat 3), **Founder's glass desk** with bump-open sliding **top drawer** revealing **half-used gold star sticker roll (`StoryStickerRoll`) + crumpled treehouse sketch** (Beat 4), **makeshift skate ramp** (blank cubes + tipped supply cart / skate-park panel) aimed along clear `UpperGallery` chord at center (Beat 5), **shatterable glass Control Console** (`StaticBody3D` swapped on high-speed Trophy/ferret impact into pre-allocated pool of `24` low-poly glass shards / `12` hero physics shards — zero runtime allocations), and post-game confetti/paper-hat dressing.
- `[EDIT]` [megalopolis.rs](../rust/src/world/builders/megalopolis.rs) — structural mounts for Dome intake bellmouth & ceiling drop-chute rim (leaving base `ObservationDomeGlass` un-collided so camera/sky vistas stay clear).
- `[EDIT]` `rust/src/world/story_overlay.rs` — wire Beat 7→8 island-wide **frosted-shutter open cascade** (`g_dome_frost: 1 → 0`, `g_story_celebration: 0 → 1`, `~1400 m/s` radial wave over `2.4 s`), flipping barriers down, puddles unpaused, and switching all 4 district `BiomeMood`s to `Celebration` (`crowd_cheer` + full `tuba_groove` + `kazoo_lead` jam).
- `[EDIT]` `rust/src/game/story/triggers.rs` & `rust/src/game/story/pa_script.rs` — register `T_CLIMAX_B1_*` through `T_CLIMAX_B8_POSTGAME` and PA `#17–#20`.
- `[NEW]` `godot/scripts/test_story_climax_dome.gd` — headless `SceneTree` verification of Beats `1–8` progression, Beat 3 vent-dump grate trigger, Beat 4 desk drawer + sticker roll reveal, Beat 6 `time_freeze.rs` scale clamp & guaranteed reset to `1.0`, Beat 7 Console shatter + `g_dome_frost == 0.0` + `g_story_celebration == 1.0`, Beat 8 persistence in `user://story_save.cfg`, and `0` orphan nodes.
- `[EDIT]` [performance-monitoring.md](./performance-monitoring.md) — record final post-`M7` RTX 5070 Vulkan benchmark results side-by-side against the `#12` baseline.

**Concrete Deliverables:**
- **Beat 1 (Vent Jetpack Infiltration):** Launch from `MetroSkybridgePlaza` into Dome intake vent dragging bundled hoard; `#6 Soda Jetpack` sputters lint, soot, **crayon shavings**, and confetti exhaust alongside `VentCrawlWiggle`, spinning pastel fans, and PA `#17`.
- **Beat 2 (Polite Cleaning Bot Gauntlet):** `<= 8` bumper-car foam bots gently re-centering ferret toward Zone Center; Founder `CardiganBackStep`.
- **Beat 3 (The Great Vent Dump):** Whack ceiling grate → physics hoard avalanche (scraps, drawings, flamingo feathers, all 4 Shinies) + `96` confetti / `48` chalk dust plume + bot `VentDumpPanicSpin`.
- **Beat 4 (Desk-Drawer Gold Star Match):** Bump drawer open → matching half-used sticker roll (`clue_mark` variant!) + crumpled treehouse sketch; single loose sticker flutters (`0.85 s` Bezier sine flutter) onto `FerretRig.nose_socket` (`NoseStickerFlap`).
- **Beat 5 (Skate-Ramp Trophy Launch):** Line up Trophy on makeshift ramp, `TrophyPunt` + jetpack dive toward glass Control Console; PA `#18`.
- **Beat 6 (Mid-Stunt Two-Part Reveal):** **`ClimaxBulletTimeOrbit` (Mode 5, `~3.0 s` real-time, `time_scale = 0.18` via `time_freeze.rs`, `~65°` arc, `FOV 66°→50°`, `screen_fx time_mode = 1`)** aligning all 4 Shinies + matching clue marks + ear-flapping ferret + Founder `ClipboardDropReveal` (half-laugh / half-sob). Zero hard cut.
- **Beat 7 (Shatter & Release):** *SMASH!* `SfxKind::GlassShatter` + `hitstop 0.055 s` + `time_ripple` + `screen_flash(0.75)` + `shake(0.65)` + `24.0 m` disco shockwave + `24` pooled shards + `120` confetti + radial shutter-open cascade (`2.4 s`).
- **Beat 8 (Joyful Cheering Sandbox):** Instant hand-back; Founder sits on crooked trophy base with crooked forehead sticker tossing puddle ball; cleaning bots wear crooked paper hats + tethered balloons; PA `#19–#20`; full open island cheers ragdoll chaos forever (`user://story_save.cfg` persists `PostGameSandbox`).

**Verification Criteria:**
- `cargo test && cargo build`: `0` errors, `0` warnings; all story, trigger, config, persistence, camera, anim, dog, bot, vent, and rail tests pass.
- All 4 headless suites (`test_story_state_and_save.gd`, `test_story_triggers_and_biomes.gd`, `test_story_pa_and_audio.gd`, `test_story_climax_dome.gd`) + `--smoke-test` (`--quit-after 420`): exit `0`, `0` failures, `orphan_node_count == 0`.
- Headless `--perf-bench`: exit `0`, `orphans == 0`, story tick `< 0.15 ms`, no `stream_ms` regression.
- Live GPU `--perf-bench` (RTX 5070 Vulkan, `1280×720`): `frame_ms p95 ≤ 16.67 ms`, `physics_ms p95 < 4.0 ms`, `gpu_ms p95 < 12.0 ms`, `pipeline_compile_delta == 0` post-boot, `orphan_node_count == 0`, and zero regressions on `draw_calls_total`, `shadow_ratio`, `primitives_max`, or `stream_ms` *(baseline debt tracked in §10 — aim for full green `budget_failures: []` alongside [map-development-plan.md](./map-development-plan.md) Phases 0–5)*.
- Live GPU `--capture-shots` + visual playthrough of `MainHoardDen` `0/4 → 4/4`, `CityArtMuseum` vent, `MegalopolisLoop` derail, and `ObservationDome` Beats `1–8` (confirming `§7` alternate config smoke test with `--story-config`!).

---

## 5. Master Story Items & Props Asset Matrix

| Item / Prop Group | Category | Implementation (`PropKind` / Mesh / Shader) | Key Material / Texture | Persistent Owner | Milestone |
| :--- | :--- | :--- | :--- | :--- | :---: |
| **The Rusty Soup Ladle** | Shiny #1 (Ep 1) | `PropKind::StoryRustyLadle` `[NEW]` (`story_meshes.rs`) | `RustIron` `[NEW]` + `story_sticker.gdshader` near rim | `user://story_save.cfg` (`StoryShinyId`) | M1 / M3 |
| **The Cracked Teacup** | Shiny #2 (Ep 2) | `PropKind::StoryCrackedTeacup` `[NEW]` (`story_meshes.rs`) | `CrackedPorcelain` `[NEW]` + sticker beside crack | `user://story_save.cfg` (`StoryShinyId`) | M1 / M4 |
| **The Old Photo** | Shiny #3 (Ep 3) | `PropKind::StoryOldPhoto` `[NEW]` (`story_meshes.rs`) | `old_photo_albedo.png` `[NEW]` + sticker bottom-right | `user://story_save.cfg` (`StoryShinyId`) | M1 / M5 |
| **The Glowing Kid's Trophy** | Shiny #4 (Ep 4) | `PropKind::StoryGlowingTrophy` `[NEW]` (`story_meshes.rs`) | `Gold` / `HoardGlow` / `AncientRelicGold` + sticker on base | `user://story_save.cfg` (`StoryShinyId`) | M1 / M6 |
| **Chipped Gold Star Sticker** *(+ §7 alts)* | Recurring Clue | `story_decals.rs` `[NEW]` + `story_sticker.gdshader` `[NEW]` | `mark_gold_star.png` `[NEW]` (+ Crayon / `VelvetRed` Ribbon) | `story_config.cfg` (`clue_mark`) | M1 |
| **Half-Used Sticker Roll & Treehouse Sketch** | Beat 4 Desk Reveal | `StoryStickerRoll` + sketch quad (`story_meshes.rs`) | `mark_gold_star.png` + `treehouse_sketch_albedo.png` `[NEW]` | `climax_dome.rs` drawer state | M1 / M7 |
| **0/4 Burrow Baseline** *(red blanket, bent twig, soda cap, loose pine needles)* | Hoard Scrap Set 0 | Baked base cluster (`story_meshes.rs` / `main_hoard_den.tscn`) | `VelvetRed`, `WoodDark`, `VentMetal`, `HayGold` | `MainHoardDen` baked base | M1 / M3 |
| **1/4 Scraps** *(plank stilts, rope ladder, funnel)* | Hoard Scrap Set 1 | Stage-owned static cluster (`story_meshes.rs`, not 3 separate `PropKind`s) | `WoodPlank`, `HayGold`, `VentMetal` | `MainHoardDen/Stage_1` | M1 / M3 |
| **2/4 Scraps** *(fence slats, chalk flag, chair ribbon)* | Hoard Scrap Set 2 | Stage-owned static cluster (`story_meshes.rs`) | `WoodPlank`, `VelvetRed`, `StoryPrintAtlas` | `MainHoardDen/Stage_2` | M1 / M4 |
| **3/4 Scraps** *(folded drawings, shingles, tinted glass)* | Hoard Scrap Set 3 | Stage-owned static cluster (`story_meshes.rs`) | `CardboardBox`, `GlassCyan`, `StoryPrintAtlas` | `MainHoardDen/Stage_3` | M1 / M5 |
| **4/4 Scraps** *(rail spike, bulb wire, star banner)* | Hoard Scrap Set 4 | Stage-owned static cluster (`story_meshes.rs`) | `RustIron`, `WarmLampGlow`, `VentMetal` | `MainHoardDen/Stage_4` | M1 / M6 |
| **Puddle *"PAUSED"* Cones** | Order Prop (Ep 1) | `PropKind::PuddleCone` `[NEW]` *(or `TrafficCone` sign ext.)* | `HighwayOrange`, `StoryPrintAtlas` | `StoryWorldOverlay` `OrderGroup` | M1 / M3 |
| **Checklist Boards & *"SILENCE"* Signs** | Order Prop (Ep 1–2) | `PropKind::ChecklistBoard` `[NEW]` + static sign plaques | `ChalkboardSlate`, `StoryPrintAtlas` | `StoryWorldOverlay` `OrderGroup` | M1 / M3–M4 |
| **Velvet Cloche (*"Specimen #0"*), Decibel Meter** | Order Props (Ep 2) | Static/anim dome (`GlassDome` + `VelvetRed`) + spinner needle | `GlassDome`, `VelvetRed`, `StoryPrintAtlas` | `StoryWorldOverlay` `LM_CulDeSacsPools` | M1 / M4 |
| **Pink Flamingos** | Order → Madness (Ep 2) | `PropKind::PinkFlamingo` `[NEW]` (mirrored row → wobbly physics) | `FlamingoPink` `[NEW]` | `StoryWorldOverlay` `Order`/`Madness` | M1 / M4 |
| **Blank Minimalist White Cubes** | Order Prop (Ep 3) | `PropKind::BlankWhiteCube` `[NEW]` | `DrywallWhite` | `StoryWorldOverlay` `LM_CityArtMuseum` | M1 / M5 |
| **Crooked Lawn Chairs & Paper Airplanes** | Madness / Post-Game | `PropKind::LawnChair` `[NEW]`, `PropKind::PaperAirplane` `[NEW]` | `WoodPlank`, `CardboardBox`, `FlamingoPink` | `StoryWorldOverlay` `MadnessGroup` | M1 / M3–M7 |
| **Balloons & Decoy Props** *(reuse!)* | Madness / Ep 3 Swaps | Existing `PropKind::Balloon`, `CoffeeCup`, `TrafficCone`, `FloppyFish` | Existing `MaterialPalette` slots | Reused canonical `PropKind`s | M1 / M3–M7 |
| **Kid Drawings, Macaroni Glitter & Chalk Murals** | Madness Decals | `story_decals.rs` + `story_decal.gdshader` (`cast_shadow = OFF`) | `StoryPrintAtlas` `[NEW]` | `StoryWorldOverlay` `MadnessGroup` | M1 / M4–M6 |
| **Frosted Dome Shutters & Glass Control Console** | Climax Set-Pieces | `FrostedShutters` overlay shell + `ControlConsole` + `24`-shard pool | `FrostedGlass` `[NEW]`, `GlassDome`, `GlassCyan` | `climax_dome.rs` / `StoryWorldOverlay` | M1 / M6–M7 |
| **PA Loudspeaker Horn Markers** | Audio Anchor | Static `MeshCache` horn (`cast_shadow = OFF`) | `VentMetal`, `PastelMint` | `pa_system.rs` speaker registry | M1 |

> **Canonical Vehicles & Wearables Tie-Ins (existing — zero new code required):**
> - Ep 1: `MineCart`, `RiverKayak`, `Tractor`, `RedVintagePickup`, `CamperVan`, `TrickScooter`, `BmxBike`; `#3 Golden Ladle`, `#2 Roller Skates`, `#6 Soda Jetpack`, `#15 Glider Wings`, `#64 Party-Blower Kazoo Mask`.
> - Ep 2: `GolfCart`, `MintConvertible`, `CompactBlueSedan`, `IceCreamTruck`, `TrickScooter`, `BmxBike`; `#1 Red Solo Cup`, `#13 Rubber Duck Floatie`, `#93 Helium Balloon Bunch`, `#59 Tinfoil Conspiracy Hat`, `#70 HOA Reading Glasses`, `#50 Self-Checkout Scanner`.
> - Ep 3: `YellowRetroTaxi`, `YellowDeliveryVan`, `PoliceSuv`, `Speedboat`; `#5 Space Helmet`, `#19 Tuba Horn`, `#20 Grapple Plunger`, `#25 Disco Afro`, `#32 Mime Beret`, `#79 Ferret Sock-Thief Cape`.
> - Ep 4: `RailTrain` (`TRAIN_CAR_COUNT = 2`), `FireTruck`, `GarbageTruck`, `DumpTruck`, `Speedboat`; `#9 Crown of Chaos`, `#22 Chrono Stopwatch`, `#24 Fireworks Pack`, `#56 Toy Train Conductor Cap`, `#45 Dual Roomba Paws`, `#99 Tax-Audit Briefcase`.

---

## 6. Master Story Locations & Geometry Matrix

| Location / Space | Coordinates / Key Parts | Structural / Geometry Change | Dynamic `StoryWorldOverlay` Content | Milestone |
| :--- | :--- | :--- | :--- | :---: |
| **`MainHoardDen`** `[NEW]` | Candidate `(-760.0, y, -585.0)` *(Frontier–Rural seam; verified by `IslandMap` unit test pre-bake)* | Dedicated clearing (`28 m` r) + east sightline wedge toward `ObservationDome (1550, -675)` (`~2.2°` N of E, clears all 9 `SKYLINE_SPIRES`) + SW/W pull-back pad | Baked `0/4` burrow (`red blanket`, `bent twig`, `soda cap`, `loose pine needles`) + dynamic `Stage_1` (stilts/ladder), `Stage_2` (porch/railing/teacup), `Stage_3` (window/shingles/photo), `Stage_4` (spire/trophy lantern) | M3 (`0→1/4`), M4 (`2/4`), M5 (`3/4`), M6 (`4/4`) |
| **`FireLookout`** *(Ep 1 Anchor)* + 11 Ep 1 Landmarks | `(-1290, -560)`, `LookoutCab y=11.0`, `FireAlarm`, `LaunchTrampoline` | Foghorn + jam socket, checklist stash box, treeline stray-dog gate; tie-in sockets at `RedBarnWindmill`, `AppleOrchardMarket`, `CountryFairground` | Puddle cones, checklist boards, Stray Dog + Ranger staging; Madness mud puddles, crooked pine **rope swings**, balloons, dog toys *(covers all 12 Ep 1 landmarks: `FireLookout`, `PineRidgeCampground`, `WildernessLodge`, `HistoricCaveMine`, `ScenicFallsViewpoint`, `TimberMill`, `RedBarnWindmill`, `AppleOrchardMarket`, `EquestrianRanch`, `RiverKayakPicnic`, `CoveredBridge`, `CountryFairground`)* | M3 |
| **5 Ep 1 Secret Sites** | `Whispering Crystal Caverns`, `Twin Falls Grotto`, `Alpine Tarn Shrine`, `Bluff Hollow Smuggler Den`, `Orchard Root Cellar` | None (reuse live [caves/registry.rs](../rust/src/world/caves/registry.rs)) | Optional lore-free keepsake nods on discovery | M3 |
| **`CulDeSacsPools` & `SuburbanSkatePark`** *(Ep 2)* + 5 Ep 2 Landmarks | `(225, 20)` `TurnaroundApron r=13.5`; `(240, 270)` `SkateDeck y=0.24`; `HeritageAmphitheater (-185, -145)` | Perfection Contest stage, cloche socket, decibel meter mount, halfpipe barricade mount | Mirrored vs. conga flamingos, velvet cloche (*Cracked Teacup*), *"SILENCE"* signs, crooked chairs, chalk art, balloons *(covers all 7 Ep 2 landmarks: `CulDeSacsPools`, `SuburbanSkatePark`, `WaterTower`, `StripMall`, `BotanicalGarden`, `HeritageAmphitheater`, `GolfCourseClubhouse`)* | M4 |
| **2 Ep 2 Secret Sites** | `Glowshroom Warren`, `Cul-de-Sac Bunker Hideout` | None (reuse live registry) | Optional lore-free keepsake nods | M4 |
| **`CityArtMuseum`** *(Ep 3 Anchor)* + 8 Ep 3 Landmarks | `(808, 332)`, `EastVentLintel x=+14.0`, `BackWall z=-11.0`, `MezzanineDeck y=4.5`; `SeafoodMarket (795, 615)` | **`builders/vents.rs` hollow L-tube** (`>= 1.6 × 1.6 m`) replacing raw `EastVentLintel` gap + spinning fan + breakaway vault grate + recessed vault alcove | `BlankWhiteCube` covers, decoy swap sockets, stanchion sensors, optional `2` cleaning bots; Madness kid drawings/macaroni *(covers all 9 Ep 3 landmarks: `CityArtMuseum`, `FoodTruckPlaza`, `Planetarium`, `FountainSquare`, `ClockTowerPlaza`, `SeafoodMarket`, `BoardwalkMarina`, `Aquarium`, `ArcadeBazaar`)* | M5 |
| **2 Ep 3 Secret Sites** | `Freight Yard Hidden Vault`, `Seawall Smuggler Arch` | None (reuse live registry) | Optional lore-free keepsake nods | M5 |
| **`CoastalLighthouse` Vent Riser** | `MaritimeMuseum` roof / `Landing1 y=7.45 → LanternBalcony y=22.0` | Exterior wrap-in `VentMetal` riser chute (`vents.rs`) + updraft fan (avoids solid `LighthouseTower` cylinder) | Ep 4 stealth route + beacon gag | M6 |
| **`MegalopolisLoop`, `MetroSkybridgePlaza` & Lower Dome** | `4` stations; `(1384.835, -244.710)` `HelipadUpdraft y=5.72`; `ObservatoryCore 14×14 m` | `RailScheduleState` derail API, physics-jam turnstiles, lower atrium Trophy lock frame *(covers all 5 Ep 4 landmarks: `CoastalLighthouse`, `ObservationDome`, `HistoricFort`, `CarnivalPier`, `MetroSkybridgePlaza`)* | Switch levers, flip departure boards (*"LATE?/FUN?/WOBBLE!"*), festive tram floats, rooftop chairs, balloons, `FrostedShutters` | M6 |
| **3 Ep 4 Secret Sites** | `Basalt Tide Vault`, `Star Fort Catacombs`, `Stargazer Sub-Vault` | None (reuse live registry) | Optional lore-free keepsake nods | M6 |
| **`ObservationDome` Upper Ring** *(Climax)* | `UpperGallery r=15.5, y=8.8`, `TelescopeHub y=13.0`, `ObservationDomeGlass` | SW intake vent bellmouth + curved duct (`2–3` fans), ceiling vent-dump drop chute + grate, structural rim mounts only | Founder glass desk + bump-open top drawer + sticker roll, makeshift skate ramp, shatterable glass Control Console + `24` shards, `<= 8` cleaning bots, post-game party hats/confetti | M7 |

---

## 7. Master Trigger Registry Matrix

| Trigger ID | Kind (`StoryTriggerKind`) | Condition / Source | Emitted Event(s) | Camera / Anim / Audio Response | Milestone |
| :--- | :--- | :--- | :--- | :--- | :---: |
| `T_ONB_ENTER` | `TimerElapsed` | First active play tick (`!automated_run`) | `PaLineQueued(#1)`, `PaLineQueued(#2)` | PA `#1` + exact `#2` (*"Puddle splashing is paused..."*); `elevator_base` music stem | M0 / M3 |
| `T_EP1_CLIPBOARD` | `PhysicsImpulse` | Grab/steal Ranger clipboard at `FireLookout` | `PaLineQueued(#3)` | Ranger `ClipboardDrop`; PA `#3` | M3 |
| `T_EP1_FOGHORN_JAM` | `GagCompleted` / `PhysicsImpulse` | Boot/pine cone hits foghorn jam socket | `PaLineQueued(#4)` | Goose-honk puff VFX + horn SFX; dog gate unlatches | M3 |
| `T_EP1_RURAL_TIEIN` | `GagCompleted` | `HighStrikerBell` (`CountryFairground`) or `RedBarnWindmill`/`AppleOrchardMarket` gags | *(Escalates Ranger distraction)* | `SfxKind::TubaHonk` / bell shockwave | M3 |
| `T_EP1_DOG_REUNION` | `SpatialVolume` | Stray Dog reaches Ranger (`radius 4.0 m`) post-gate | `EpisodeCompleted(Ep1)`, `BiomeShifted(Ep1, Madness)`, `PaLineQueued(#5)` | Dog `SlobberyTackle` → `HappyTailWag`; Ranger `FetchToss`; `g_biome_madness.x 0→1`; `BiomeBloomPostcard`; `guitar_bounce` + `kazoo_lead` | M3 |
| `T_EP1_LADLE_GRAB` | `ItemGrabbed` | Ferret grabs *Rusty Soup Ladle* from stash | `ShinyCollected(RustySoupLadle)` | Ferret `SniffSneeze` (peanut butter) + `SfxKind::HoardChime` | M3 |
| `T_EP1_DEN_1_4` | `HoardDeposit` | `PropTetherResult::Hoarded(_, RustySoupLadle)` | `HoardDenStageAdvanced(1)` | `MainHoardDen/Stage_1` visible; `DenDepositFraming` (`1.8 s`) | M3 |
| `T_EP2_CLOCHE_POP` | `PhysicsImpulse` | High impulse / ladle bonk on velvet cloche (`CulDeSacsPools`) | `ShinyCollected(CrackedTeacup)` | Champagne-cork pop VFX + `PlungerPop`/`BubblePop` + `fov_punch +3.5°` | M4 |
| `T_EP2_DECIBEL_POP` | `GagCompleted` | `SonicAmp` (`HeritageAmphitheater`) or scorecard crash hits redline | `EpisodeCompleted(Ep2)`, `BiomeShifted(Ep2, Madness)`, `PaLineQueued(#6–#8)` | Decibel needle spring-off VFX; barricade drops; HOA `SheepishGrin`; Kid `SkateOllieWhoop`; `g_biome_madness.y 0→1`; `BiomeBloomPostcard`; `bass_claps` | M4 |
| `T_EP2_DEN_2_4` | `HoardDeposit` | `PropTetherResult::Hoarded(_, CrackedTeacup)` | `HoardDenStageAdvanced(2)` | `MainHoardDen/Stage_2` visible; `DenDepositFraming` (`1.8 s`) | M4 |
| `T_EP3_VENT_ENTER` | `SpatialVolume` | Ferret enters `CityArtMuseum` east vent (`x=+14.0`) | `PaLineQueued(#9)` | Ferret `VentCrawlWiggle` + lint/confetti exhaust; PA `#9` | M5 |
| `T_EP3_CUBE_SWAP` | `PhysicsImpulse` | Decoy (`CoffeeCup`/`TrafficCone`/`FloppyFish`) placed on pedestal or `BlankWhiteCube` knocked | `PaLineQueued(#10)` | Vault unlocked; PA `#10`; Curator slip cue | M5 |
| `T_EP3_PHOTO_GRAB` | `ItemGrabbed` | Ferret grabs *Old Photo* inside vault | `ShinyCollected(OldPhoto)` | Ferret `SniffSneeze` (rain/peanut butter) + `SfxKind::HoardChime` | M5 |
| `T_EP3_CURATOR_LAUGH` | `PhysicsImpulse` / `StateGate` | Curator slips on crayon / photo claimed | `EpisodeCompleted(Ep3)`, `BiomeShifted(Ep3, Madness)`, `PaLineQueued(#11)` | Curator `CrayonSlipAndLaugh`; `g_biome_madness.z 0→1`; `BiomeBloomPostcard`; `tuba_groove` | M5 |
| `T_EP3_DEN_3_4` | `HoardDeposit` | `PropTetherResult::Hoarded(_, OldPhoto)` | `HoardDenStageAdvanced(3)` | `MainHoardDen/Stage_3` visible; `DenDepositFraming` (`1.8 s`) | M5 |
| `T_EP4_TURNSTILE_JAM` | `PhysicsImpulse` | Balloon/ladle bonk jams `MetroSkybridgePlaza` turnstiles | `PaLineQueued(#12)` | PA `#12`; departure board flickers | M6 |
| `T_EP4_RAIL_DERAIL` | `RailDerail` | Switch levers flipped on `MegalopolisLoop` | `BiomeShifted(Ep4, Madness)`, `PaLineQueued(#13–#14)` | `RailScheduleState::DerailedFestive`; boards show *"LATE?/FUN?/WOBBLE!"*; `g_biome_madness.w 0→1`; PA `#13–#14` trailing-off | M6 |
| `T_EP4_TROPHY_GRAB` | `ItemGrabbed` | Lower atrium lock broken & *Glowing Kid's Trophy* grabbed | `ShinyCollected(GlowingKidsTrophy)`, `EpisodeCompleted(Ep4)` | Quiet pause before frantic polite alarm; return-to-den soft cue | M6 |
| `T_PRECLIMAX_DEN_4_4` | `HoardDeposit` | `PropTetherResult::Hoarded(_, GlowingKidsTrophy)` (`4/4`) | `HoardDenStageAdvanced(4)`, `CameraBeatRequested(DenTreehouseReveal)` | `Stage_4` visible; Ferret `ProudButtBopDook`; music-box kazoo echo; **3.5 s zero-UI pull-back** | M6 |
| `T_PRECLIMAX_DOME_LOCK` | `TimerElapsed` / `StateGate` | `DenTreehouseReveal` finishes | `PaLineQueued(#15)`, `PaLineQueued(#16)` | `g_dome_frost 0→1` (shutters rise); control returns w/ bundled hoard | M6 |
| `T_CLIMAX_B1_VENT` | `SpatialVolume` | Ferret launches into `ObservationDome` SW intake vent | `ClimaxBeatEntered(Beat1)`, `PaLineQueued(#17)` | `VentCrawlWiggle`, lint/confetti exhaust, muffled PA `#17` | M7 |
| `T_CLIMAX_B2_RING` | `SpatialVolume` | Ferret exits duct into `UpperGallery` | `ClimaxBeatEntered(Beat2)` | Cleaning bots patrol/nudge (`<= 6.5 m/s`); Founder `CardiganBackStep` | M7 |
| `T_CLIMAX_B3_VENT_DUMP` | `PhysicsImpulse` | Ladle whack / headbutt hits ceiling grate | `ClimaxBeatEntered(Beat3)` | Hoard physics avalanche + `96` confetti/`48` dust + bot `VentDumpPanicSpin` | M7 |
| `T_CLIMAX_B4_DRAWER` | `PhysicsImpulse` | Slide/impact bumps Founder desk top drawer | `ClimaxBeatEntered(Beat4)` | Drawer opens (sticker roll + sketch); loose sticker flutters onto `nose_socket` (`0.85 s`) | M7 |
| `T_CLIMAX_B5_LAUNCH` | `SpatialVolume` + Velocity | Trophy enters makeshift ramp chord with jetpack thrust | `ClimaxBeatEntered(Beat5)`, `PaLineQueued(#18)` | Ferret `TrophyPunt` + ear-flap ragdoll dive; trembling PA `#18` | M7 |
| `T_CLIMAX_B6_HANG` | `SpatialVolume` | Trophy within pre-impact hang sphere of Console | `ClimaxBeatEntered(Beat6)`, `CameraBeatRequested(ClimaxBulletTimeOrbit)` | `time_scale = 0.18` (`~3.0 s` real-time); `screen_fx time_mode = 1`; Founder `ClipboardDropReveal` | M7 |
| `T_CLIMAX_B7_SHATTER` | `PhysicsImpulse` / `TimerElapsed` | Trophy→Console impact or Beat 6 timer expiry | `ClimaxBeatEntered(Beat7)`, `DomeConsoleShattered` | `GlassShatter` + `hitstop 0.055 s` + `24`-shard burst + `g_dome_frost 1→0` + `g_story_celebration 0→1` (`2.4 s` wave) | M7 |
| `T_CLIMAX_B8_POSTGAME` | `TimerElapsed` | `2.4 s` unlock wave finishes | `ClimaxBeatEntered(Beat8)`, `PostGameStarted`, `PaLineQueued(#19–#20)` | Instant control; Founder `PostGameTrophySit`; bots `PostGameParty`; full `crowd_cheer` + jam | M7 |

---

## 8. Master Cinematography & Camera Beats Matrix

All modes run inside canonical `OrbitCamera` ([camera.rs](../rust/src/player/camera.rs)) + pure-Rust `[NEW] rust/src/player/camera_director.rs` (visual pose writes decoupled in `process(dt)`; spring-arm raycasts in `60 Hz` `physics_process`; exponential smooth cross-fades — never snap-cut).

| Priority | Beat / Mode ID | Trigger | Rig / Motion / Framing / FOV | Duration / Hold | Control / Skip Rules | Automated & Headless Behavior |
| :---: | :--- | :--- | :--- | :--- | :--- | :--- |
| **0** | `GameplayFollow` | Default active | Existing `66..74°` dry (`63..70°` underwater), `4.2 / 6.2 / 10.5 m` arm, `TARGET_FOLLOW_RATE = 12/s`, pull-in `22/s` / spring-back `6.5/s` | Continuous | Full player orbit + zoom | Normal bench/capture follow (unless `override_pose` set) |
| **1** | `SoftLookAtBias` | Near PA speaker / landmark / Shiny | Blends yaw/pitch up to `22%` toward POI (`>= 78%` player control retained), `fov_punch 0..+2°`, damp `5.0/s` | While in POI cone | Cancelled immediately by mouse/stick flick (`> 0.35` norm) | Disabled when `is_automated_run()` |
| **2** | `BiomeBloomPostcard` | `BiomeShifted(Ep1..Ep4, Madness)` | Spline pan over newly unlocked biome props (crooked chairs / chalk / balloons), `FOV 58°`, `1.2×` wide offset, cubic ease (`0.55 s` out / `0.65 s` back) | `2.6–3.4 s` | Skippable (`Space`/`Esc`/`E`/face button); auto-releases on player hit | Completes callback in `0` frames |
| **3** | `DenDepositFraming` | `HoardDenStageAdvanced(1..3)` | Over-the-shoulder low `3/4` framing (`arm 4.8 m`, pitch `+0.18 rad`, `FOV 60°`) showcasing newly snapped scrap + clue mark | `1.8 s` | Skippable; player can still wiggle/`Dook` | Completes callback in `0` frames |
| **4** | `DenTreehouseReveal` | `HoardDenStageAdvanced(4)` (`4/4`) | Pull-back (`arm 4.2→11.8 m`) + tilt (`+0.12 rad` pitch, `-0.35 rad` yaw) framing glowing Trophy treehouse shadow beside Old Photo + distant frosted `ObservationDome` in upper-third; `FOV 66°→54°` smoothstep | **`3.5 s`** (`0.9 s` pull + `2.6 s` hold + `0.7 s` return) | **Zero UI text** (`set_cinematic_hud_suppressed(true)`); non-blocking skip allowed after `1.5 s`, hands straight to PA `#15` | Completes callback in `0` frames; skips HUD toggle wait |
| **5** | `ClimaxBulletTimeOrbit` | `ClimaxBeatEntered(Beat6)` | Slow `~65°` arc orbit (`arm 4.4→3.6 m`, `FOV 66°→50°` dolly-zoom feel) aligning all 4 Shinies + clue marks + Founder dropping clipboard; `screen_fx time_mode = 1` | **`~3.0 s`** real-time (`time_scale = 0.18`) | Player retains micro-lean/ragdoll steering; zero hard cut; exits on Console contact or timer into Beat 7 shatter | Completes in `0` frames; forces `story_time_scale = 1.0` |

---

## 9. Master Animation & VFX Matrix

### Character, Creature & Bot Animations

| Entity / Rig | Order / Default Clips | Madness / Post-Game / Story Clips | Owner Module | Milestone |
| :--- | :--- | :--- | :--- | :---: |
| **The Ferret** *(Player Rig + `nose_socket`)* | Existing idle/run/skate/jetpack/ragdoll | `SniffSneeze`, `ProudButtBopDook`, `VentCrawlWiggle`, `SootShake`, `TrophyPunt`, `NoseStickerFlap`, velocity ear-flap + determined Beat 6 ragdoll dive | [ferret/animation.rs](../rust/src/player/ferret/animation.rs), [ferret/rig.rs](../rust/src/player/ferret/rig.rs) | M2 *(wired M3–M7)* |
| **Ambient Crowds** (`235..285` peds, `13`-bone) | `OrderMarch` (unison lockstep, `0.02 rad` lean, zero hip sway, suppressed `seed_phase_rad`), `OrderIdle` (watch-check, clipboard tick, protractor pace, hushed museum shuffle) | `Lounge`, `CheerWave`, `Clap` (`3.4 Hz`), `Dance` (hip-sway groove), `PaperPlaneToss`, skate-park cheer *(respects `ANIM_LOD_FULL/HALF_DIST_M`)* | [people/animation.rs](../rust/src/physics/people/animation.rs), [pedestrian_paths.rs](../rust/src/world/pedestrian_paths.rs), [ambient_crowds.rs](../rust/src/world/ambient_crowds.rs) | M2 *(shifted M3–M7)* |
| **Lookout Ranger** (`PersonKind::ParkRanger`) | Rigid patrol / `FoghornPull` | `ClipboardDrop`, `FetchToss` (stick throw toward Stray Dog) | [ragdoll_npc.rs](../rust/src/physics/ragdoll_npc.rs) (`StoryLocalId`) | M2 / M3 |
| **Stray Dog** *(~9-bone/capsule quadruped)* | `TreelineLurk` (crouched peek, ear perk) | `EchoChase`, `SlobberyTackle` (gentle Ranger ragdoll + lick shake), `HappyTailWag` | `rust/src/physics/dog.rs` `[NEW]` | M2 / M3 |
| **HOA President** (`OfficeCommuter`) | `ProtractorSweat` (wiping brow, stiff pace) | `SheepishGrin` (shoulder drop, relaxed nod) | [ragdoll_npc.rs](../rust/src/physics/ragdoll_npc.rs) (`StoryLocalId`) | M2 / M4 |
| **Skate-Park Kid** (`SkaterBoy`) | Blocked waiting at barricade | `SkateOllieWhoop`, `CheerWave`, `Clap` | [ragdoll_npc.rs](../rust/src/physics/ragdoll_npc.rs) (`StoryLocalId`) | M2 / M4 |
| **Museum Curator** (`BeretArtist`) | `WhiteGlovePose` (delicate wrists, hushed tilt) | `CrayonSlipAndLaugh` (leg kick → brief ragdoll → belly laugh) | [ragdoll_npc.rs](../rust/src/physics/ragdoll_npc.rs) (`StoryLocalId`) | M2 / M5 |
| **The Founder** (`VestGrandpa`) | `CardiganBackStep` (Beat 2 nervous retreat) | `ClipboardDropReveal` (Beat 6 half-laugh/half-sob), `PostGameTrophySit` (seated on trophy base, crooked forehead sticker, puddle-ball toss) | [ragdoll_npc.rs](../rust/src/physics/ragdoll_npc.rs) (`StoryLocalId`) | M2 / M7 |
| **Polite Cleaning Bots** (`<= 8` Dome, opt. `2` Museum) | `PatrolHover` (`0.06 m` sine), `RecenterNudge` (`<= 6.5 m/s` + `2.2 m/s` pop), `BonkWobble` | `VentDumpPanicSpin` (`7.5 rad/s` yaw flail, Beat 3), `PostGameParty` (crooked paper hat + tethered balloon bob) | `rust/src/physics/cleaning_bot.rs` `[NEW]` | M2 / M5 / M7 |

### Prop & Climax VFX Choreography (`cast_shadow = OFF`, Prewarmed Pools)

| Event / Set-Piece | Pool / Shader Reuse | Key Parameters | Milestone |
| :--- | :--- | :--- | :---: |
| **Vent lint, soot & confetti exhaust** | `FerretAgent` `256`-cap + `WorldVfxJuice` `Smoke` / `Confetti` | Continuous `emit_directional` during `jetpack_active && in_vent`: grey lint (`0.18 m`, `glow 0.9`) + `2–3` crayon confetti/tick | M2 / M5 / M7 |
| **Foghorn goose-honk puff** | `WorldVfxJuice` `Smoke` + `spawn_impact_shockwave` (`VFX_COLOR_SLOT_GOLD`) | `18` comic white puffs + `7.0 m` shockwave (`0.45 s`) + `shake(0.18)` | M3 |
| **Cloche champagne-cork pop** | `WorldVfxJuice` `Smoke` / `Confetti` / `FloatingGlow` + `DYNAMIC_LIGHT` | `14` puffs + `28` confetti + gold light (`energy 4.5, 0.25 s`) + `fov_punch(+3.5°)` + `PlungerPop`/`BubblePop` | M4 |
| **Decibel needle spring-off** | `WorldVfxJuice` `Spark` + `spawn_impact_shockwave` (`VFX_COLOR_SLOT_CYAN`) | `22` sparks + double-ring pulse (`9.5 m, 0.50 s`) + `shake(0.30)` + detached needle spin | M4 |
| **Great Vent Dump cloud** | `WorldVfxJuice` `emit_confetti(96)` + `Smoke(48)` + `DYNAMIC_LIGHT` | `0.9 s` downward plume incl. `emit_feather_burst` (pink flamingo feathers) inside `512`-cap pool | M2 / M7 |
| **Desk-drawer pop + nose sticker flutter** | `WorldVfxJuice` `FloatingGlow` + `FerretRig.nose_socket` | `12` dust motes + `8` gold glints; damped Bezier flutter (`0.85 s`, `CONFETTI_FLUTTER_FREQ_RAD_S = 9.2`) onto nose | M7 |
| **Shatterable glass Control Console** | `24` pooled shards (`12` hero physics) + `ability_vfx.gdshader` Modes `1` & `4` + `WorldVfxJuice` + `screen_fx` | `hitstop 0.055 s`, `time_ripple`, `screen_flash(0.75)`, `shake(0.65)`, `24.0 m` disco shockwave (`0.9 s`), light flash (`energy 12.0, 32 m`), `120` confetti, `40` `FloatingGlow`, `SfxKind::GlassShatter` | M2 / M7 |
| **Island-wide frosted-shutter open cascade** | `g_dome_frost` (`1→0`) + `g_story_celebration` (`0→1`) + distant `FloatingGlow` pops | Radial wave from `ObservationDome` (`~1400 m/s` over `2.4 s`), zero per-material loops, zero GPU readbacks | M6 / M7 |

---

## 10. Risk Register & Sequencing Notes

| Risk / Debt Item | Severity | Root Cause (Verified) | Concrete Mitigation |
| :--- | :---: | :--- | :--- |
| **Baseline draw-call & streaming debt** | **HIGH** | `#12` RTX 5070 baseline already exceeds budget on `draw_calls_total p95 = 888 > 400` (`ShadowPassHeavy 67.2%`) and `stream_ms max = 46.25 > 8.0 ms`. | Story adds `0` hidden-group draws, `MultiMesh` batching, `cast_shadow = OFF` on decals/confetti/PA/balloons, and `0` runtime rebuilds; coordinate full green `budget_failures: []` with [map-development-plan.md](./map-development-plan.md) Phases 0–5. |
| **Baked `LM_*` scenes & `ChaosProps` resets** | **HIGH** | [streamer.rs](../rust/src/world/streamer.rs) resets non-`hoarded` `ChaosProps` on re-entry and hides meshes without disabling static colliders. | Route all swappable Order/Madness props, shutters, and console targets through sibling `IslandWorld/StoryWorldOverlay` (`story_overlay.rs`); persist Shinies in `user://story_save.cfg`. |
| **Static closed hero shells** | **HIGH** | `ObservationDomeGlass` is un-collided `sphere_16x8`; `LighthouseTower` is a solid `CylinderShape3D`; `EastVentLintel` is an un-tubed opening; `TreePineForest` is baked static. | Structural-only re-bakes for openings/mounts (`vents.rs` exterior riser for Lighthouse, L-tube for Museum, intake+chute for Dome); keep `FrostedShutters` sibling overlay; lean pines via `g_biome_madness.x` in `foliage.gdshader`. |
| **`StandardMaterial3D` ignores shader globals** | **MED** | Only 5 `.gdshader` files (`terrain`, `foliage`, `grass`, `sky`, `water`) read `global uniform`s; PBR buildings/props ignore them. | Pair `g_*` globals (terrain/foliage/grass/sky) with `StoryWorldOverlay` visibility swaps and subtle `Environment` / `screen_fx.gdshader` accents — zero per-material loops. |
| **Existing `StandardMaterial3D::new_gd()` debt** | **MED** | `26` existing allocations sit outside [materials.rs](../rust/src/world/materials.rs) (`activity_nodes.rs`, `ferret/`, `people/`, `vehicles/`). | Hard rule in `M1–M7`: add **zero** new `StandardMaterial3D::new_gd()` outside `materials.rs`, and prewarm every new material to hold `pipeline_compile_delta == 0`. |
| **`AudioServer` bus topology & `UnderwaterController` LPF** | **MED** | No `godot/default_bus_layout.tres` exists; [underwater.rs](../rust/src/world/underwater.rs) attaches its LPF directly onto bus `0` (`Master`) by runtime `eff_idx`. | Keep `Master` as bus `0`, route `SFX`/`Music`/`PA` into `Master`, verify LPF `eff_idx` in `test_story_pa_and_audio.gd`, and guard dummy-audio headless runs. |
| **Fixed-speed `RailTrain` spline loop** | **MED** | [vehicles/mod.rs](../rust/src/physics/vehicles/mod.rs) runs `RailTrain` at fixed `speed: 22.0` with no derail/slowdown API. | Add canonical `RailScheduleState` directly on `VehicleWorld` in `M6` (no parallel train controller). |
| **`MainHoardDen` coordinate & sightline risk** | **MED** | Existing landmark hoard dens (`FireLookout`, `PineRidgeCampground`, `WildernessLodge`) fail LOS/pull-back checks; `(-760, y, -585)` must verify clear terrain & roads. | Gate `M3`'s `--bake-world` on a passing pure-Rust `IslandMap` unit test verifying `is_land`, `height > 20 m`, `District::Frontier`, road/landmark/secret clearance, and Dome LOS. |
| **PA Line `#15` copy drift** | **LOW** | [story.md](./story.md) §5.3 line `#15` says *"on residential soil"*, whereas canonical `MainHoardDen` sits on the Frontier–Rural edge. | Update line `#15` in `pa_script.rs` to *"on Frontier-edge soil"* (or frame as a corporate zoning joke) and keep `story.md` in sync during `M3`/`M6`. |
| **Wearables catalog doc drift** | **LOW** | [wearables-100-catalog.md](./wearables-100-catalog.md) lags live Rust (`GearKind::COUNT == 100`, Pack 2/3 numbering & 2 ability names). | Always cite live [catalog.rs](../rust/src/player/gear/catalog.rs) and [catalog_pack3.rs](../rust/src/player/gear/catalog_pack3.rs) when hooking wearable tie-ins. |
| **Time-dilation conflict (Beat 6 vs. `#22 Chrono Stopwatch`)** | **LOW** | [app.rs](../rust/src/game/app.rs) currently drives `world_scale` solely from `ability_state.world_time_scale()`. | Combine as `ability_scale.min(story_scale)` through [time_freeze.rs](../rust/src/physics/time_freeze.rs) and unconditionally reset `story_scale = 1.0` on Beat 6 exit, skip, or automated bypass. |

### Sequencing Notes
- **Vertical slice first (`M0 → M1 → M2 → M3`):** Do not start `M4`/`M5` landmark dressing until `M3` proves the full Episode 1 loop (`StoryWorldOverlay` toggle + `MainHoardDen` LOS + `CameraDirector` + audio stems + PA queue + save/reload) at green `pipeline_compile_delta == 0`.
- **Safe parallelism:** Once `M3` passes, `M4` (Suburban/Rurban) and `M5` (Urban/Peri-Urban + `builders/vents.rs`) touch disjoint builder/overlay files and can execute in parallel before converging on `M6`.
- **Deferred optional polish:** Recorded voiceover `.ogg` files under `res://assets/audio/pa/`, custom non-procedural music stems, and a dedicated physics test gym scene under `godot/scenes/gyms/` can slot cleanly into existing `pa_system.rs`, `music.rs`, and canonical `StoryRuntime`/`OrbitCamera` APIs without changing milestone contracts.
