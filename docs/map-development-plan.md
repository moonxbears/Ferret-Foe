# Frizzy Foe — Master Island Map Development Plan

Actionable, phased roadmap transforming **Frizzy Foe**'s `4.0 × 2.2 km` master island (Godot `4.8` Forward+ Vulkan, Jolt Physics `60 Hz`, Rust `edition = "2024"` GDExtension) from procedural blockout geometry into the stylized Pixar-grade target quality shown in Reference Images #1–#4 — while cutting draw calls, shadow overhead, streaming spikes, and shader compile stutter to pass every budget in [performance-monitoring.md](./performance-monitoring.md).

> **Source analyses & baseline:** Synthesized from swarm audits `#12` (verified RTX 5070 Laptop GPU Vulkan `1.4.357` baseline), `#20` (West-Half / Frontier–Rural–Rurban), `#21` (Macro-Cartography), `#22` (East-Half / Suburban–Urban–Megalopolis), and `#23` (Rendering, Shaders, Batching & Streaming). Live config and source files remain the source of truth wherever prose drifts.

---

## 1. Executive Visual Gap Summary

Comparison of **Reference Images #1–#4** against current renders (`01_rural_orchard_bridge.png` – `05_master_map_overlay.png`) and the **RTX 5070 Laptop GPU baseline** (`600` frames, `1280×720`, `MSAA 4x`, `4-split` shadows, `--audio-driver Dummy`). Note: Reference Images #2 and #3 share the same City Art Museum interior → bayfront vista composition.

| View | Reference Target | Current Render (`01`–`05`) | Primary Root Causes (Verified) |
| --- | --- | --- | --- |
| **Master Map & Bay (`05`, `03`)** | **Image #1:** Organic scalloped coves, jagged western cliffs, curving North Bay, indented Urban marina harbor, 5-point Star Fort headland, sweeping curved highway & cul-de-sac loops, flowing rivers, continuous dual-rail loop + north cross-bay rail bridge, angled waterfront street grids, 10 rail stations. | Smooth peanut oval + symmetric pill peninsula (`05`); jagged stair-stepped white shore & blurry smears (`03`); disconnected `14.6 m`-spaced rail slabs; floating/unjoined bay bridges; plaid diamond Suburban lattice; `RiverKayakPicnic` stranded `125.2 m` inland. | Single-ellipse `main_land` & pill `mega` SDFs (`island_map.rs:395-460`); `8 m` chunk grid & `40 m` `DistantIslandBase` (`terrain_chunk.rs:14-15`, `streamer.rs:127-137`); `1024×563` baked ground albedo = **`3.91 m/px`** (`materials.rs:202-218`); unused `mats.water_river` (`materials.rs:230-238`); unused `RailStation` table (`island_map.rs:334-372`). |
| **Rural Valley (`01`)** | **Image #4:** Curving paved road with yellow dashes & white edge lines → split-rail fences & spilled apple baskets → timber Covered Bridge over boulder-lined rippling river → apple orchard & gambrel Red Barn (cupola, X-doors) + lattice Windmill → steep stratified cliffs, dense tiered pine ridges, foaming waterfall & Fire Lookout silhouette. | Pale bleached flat ground, single-sphere apple trees, flat-roof box market, box-post fences; **no** river, barn, bridge, cliffs, waterfall, or lookout visible in frame. | Wheat albedo `[0.86, 0.78, 0.39]` (`island_map.rs:707`) clipped pale by `ACES` + sky ambient; `AppleOrchardMarket` ↔ `CoveredBridge` = `744.3 m` (culled beyond `active_r = 480/540 m`, `streamer.rs:502`), ↔ `FireLookout` = `1,101.6 m`; `mats.water_river` never rendered; `water.gdshader:42-43` scrolls only `world_pos.xz` (breaks vertical waterfalls); `FireLookout`/`RedBarn` distant silhouettes are bare boxes (`streamer.rs:420-425`). |
| **Museum → Bay Vista (`02`)** | **Images #2/#3:** Semicircular vaulted arched window with slender muntins, warm polished veined marble floor, sunlit raking shafts, fluted classical columns + balustrade galleries, sculpted Roman bust on molded plinth, sagging crimson velvet ropes, hollow glass vitrines, benches, framed paintings → **Fountain Square**, coastal trees, bay boats, **Central Suspension Bridge**, prominent geodesic **Observation Dome**, varied Art Deco/tapered **Megalopolis** skyscrapers. | Flat rectangular lintel window, icy blue-white interior washout, smooth cylinders + single slab balcony, box+sphere bust, rigid sticking-out rope bars, solid cyan vitrine blocks, raw brick cubes outside, `ObservationDome` completely missing. | `AmbientSource::SKY` (`energy=0.32`) floods rooms with cyan sky (`streamer.rs:73-87`), no `ReflectionProbe`/SSAO; `LeftWall` vent comment unimplemented & `Canvas` offset on wrong axis (`urban.rs:96-139`); `FountainSquare` `-12.6°` off-axis (`140.4 m`), `ObservationDome` **`+29.0°` off-axis (`1,148 m`)** & occluded by `SkylineSpire0/2/8` (`streamer.rs:349-371, 388-397`). |
| **Suburban Cul-de-Sacs (`04`)** | Sinuous curved streets & curb-rimmed round bulbs with tree planters, gabled pastel houses with garages/porches/fences/driveways, recessed backyard pools with coping & patio loungers, streetlights. | Flat dark-grey circle disc with no stem road, 3 flat-roof cubes with no windows/doors/yards, flush glowing pool rectangle, legless trampoline disc, raw blue cone BBQ blast. | Fake sine/cosine plaid lattice (`island_map.rs:733-743`); random `24 m` jitter grid houses (`terrain_chunk.rs:268-288`); `culdesac` built as standalone `CylinderMesh` (`suburban.rs:78-86`); generic `build_geyser_pad` cone (`builders/mod.rs:562-572`). |

### RTX 5070 Vulkan Baseline vs. Target Budgets (`#12`, [performance-monitoring.md](./performance-monitoring.md))

| Metric | Baseline (Measured) | Target / Hard Gate | Status & Key Finding |
| --- | --- | --- | --- |
| `frame_ms` (`p50 / p95 / max`) | `6.06 / 6.67 / 150.00 ms` | `p95 ≤ 16.67 ms` (60 FPS) | **Pass steady-state / Fail startup** (`150 ms` = `+19` shader compiles in `rural_orchard`). |
| `gpu_ms` (`p50 / p95 / max`) | `0.63 / 1.36 / 4.84 ms` | `< 12.0 ms` (Phase 0 aim `< 4.0 ms`) | **Huge headroom** (`> 11 ms` free for world-space shaders, SSAO, sky clouds, reflection probes). |
| `physics_ms` (`p50 / p95 / max`) | `0.07 / 1.21 / 46.39 ms` | `p95 < 4.0 ms` | Spikes driven strictly by sync streaming inside `physics_process` (`streaming_sprint p95=6.17 ms`). |
| `stream_ms` (`p95 / max`) | `1.13 / 46.25 ms` | **`< 8.0 ms`** (sprint aim `< 2.5 ms`) | **FAIL** — teleports `27–46 ms`; mid-sprint `9.7–11.5 ms` (`f=485, 558`). |
| `draw_calls_total` (`p50 / p95 / max`) | `445 / 888 / 893` | **`< 400`** (aim `< 300`) | **FAIL** — `rural_orchard` hits `893`; unbatched `add_static_box` + default high-poly meshes. |
| Shadow pass ratio (worst) | **`67.2%`** (`264` CRIT frames) | **`< 40%`** | **FAIL** — `PARALLEL_4_SPLITS` @ `240 m` + shadows enabled on every small prop/rail/particle. |
| `primitives_max` | `4,205,012` | `< 600k` (warn `> 1.0M`) | Default `SphereMesh` (`4,096` tris) & `CylinderMesh` (`64` seg) per tree/prop/particle. |
| `pipeline_compile_delta` | `26` total (`+19/+5/+2`) | **`0` post-boot** (warn `≥ 3`) | Per-burst/per-NPC/per-trampoline `StandardMaterial3D::new_gd()` + no prewarm. |
| `orphan_node_count` | `0` | **`== 0`** | **PASS** — must stay `0` across worker teardown & pooled objects. |
| VRAM / Process RSS (peak) | `258.95 / 901.45 MiB` | `< 2,048 MiB` RSS | **PASS** — note headless RSS is `~195 MiB`. |

---

## 2. Guiding Architecture & Performance Guardrails

All map-development work must satisfy `AGENTS.md` and keep `docs/performance-monitoring.md` budgets green after **every** phase:

1. **Canonical modular layout & thin wrappers:**
   - Keep `rust/src/lib.rs` strictly `#[gdextension]` + `pub mod` declarations; keep `rust/src/game/app.rs` a thin orchestrator.
   - Promote the `1,131`-line `rust/src/world/island_map.rs` into pure-Rust, Godot-free modules under `rust/src/world/map/` (`mod.rs`, `coastline.rs`, `networks.rs`, `heightfield.rs`, `map_render.rs`) and replace superseded code in place (zero parallel `*_v2` files or dead shims).
   - Separate pure geometry generation (`road_mesh.rs`, `river_mesh.rs`, `rail_mesh.rs`, `mesh_batch.rs`, `island_map`/`map/`) from thin `GodotClass` bridge code so `cargo test` verifies terrain, spline, sightline, and landmark invariants directly without Godot.
   - Enforce single canonical builders in `rust/src/world/builders/mod.rs` (shared roofs, trusses, arched windows, multi-room partitions, ribbed vent tunnels, interior lighting, waterfall/geyser VFX) reused across the master island and any physics gyms.
2. **Material, shader & draw-call discipline:**
   - **Zero `StandardMaterial3D::new_gd()` outside `rust/src/world/materials.rs`.** Share all surfaces via `MaterialPalette`.
   - Drive global shader uniforms (`g_time_of_day`, `g_wind_strength`, `g_wind_dir`, `g_cloud_speed`) registered in `godot/project.godot` via `RenderingServer.global_shader_parameter_set(...)`.
   - Guard all `RenderingDevice`/GPU-only logic (shader prewarm, compute, render queries) behind `RenderingServer.get_rendering_device() != null` so `--headless` stays clean.
   - Collapse repeated landmark/bridge submeshes through `StaticMeshBatcher` (`1` indexed `ArrayMesh` per material per landmark/bridge) and shared `MeshCache` low-poly primitives + `MultiMeshInstance3D` scatter.
3. **Hard numerical budgets & invariants:**
   - `draw_calls_total p95 < 400` (target `< 300`), `shadow_ratio < 40%`, `primitives_max < 600k` (warn `> 1.0M`), `gpu_ms p95 < 12.0 ms`, `frame_ms p95 ≤ 16.67 ms`, `physics_ms p95 < 4.0 ms`, `stream_ms max < 8.0 ms` (target `< 2.5 ms` non-teleport), `pipeline_compile_delta == 0` post-boot, `orphan_node_count == 0`.
   - Tiered shadows: switch `PARALLEL_4_SPLITS` @ `240 m` → `PARALLEL_2_SPLITS` @ `140–160 m` (retaining `msaa_3d=2` and `soft_shadow_filter_quality=3` in `godot/project.godot`). Disable `cast_shadow` on water/waterfalls/pools, ALL particles, rail ties/beds, thin mullions/railings/cables/frames/stanchion ropes/glow beacons, small props (apples, cups, balls, wildflowers, grass), and distant silhouettes/spires.
   - Fixed `60 Hz` Jolt physics truth, reproducible explicit RNG seeds, zero unnecessary per-frame heap allocations, zero synchronous GPU readbacks, zero GDExtension FFI panics.
4. **Measurement caveats to keep reporting (`#12`):**
   - Godot `4.8` + Jolt currently returns `0` for `PHYSICS_3D_ACTIVE_OBJECTS`, `PHYSICS_3D_COLLISION_PAIRS`, and `PHYSICS_3D_ISLAND_COUNT` — track Rust `WorldCounts` + `props_ms`/`npcs_ms` instead.
   - `Monitor::TIME_FPS` updates at `~1 Hz` — evaluate transient changes via `frame_ms` (`p50`/`p95`).
   - `step_perf_bench` records `last_render_delta_secs` from the prior rendered frame (teleport hitches show in `frame_ms` on the next frame).
   - `bench.rs::compute_vec_stats` uses nearest-rank percentiles vs. linear interpolation in `metrics.rs::percentile_sorted`.

### Phase Dependency Flow

```mermaid
flowchart LR
    P0["Phase 0: Shaders, Batching & Streaming Foundation"] --> P1["Phase 1: Macro Sculpting, 3D Roads/Rivers/Rail & Bug Fixes"]
    P1 --> P2["Phase 2: Hero Showcase (Image #4 & Images #2/#3)"]
    P2 --> P3["Phase 3: West-Half Landmarks (13 Total)"]
    P2 --> P4["Phase 4: East-Half Landmarks (14 Total)"]
    P3 --> P5["Phase 5: Living World Polish & Regression Gate"]
    P4 --> P5
```

---

## 3. Sequenced Implementation Phases

### Standard Verification Command Block

Run after every phase (always quote `"$ROOT_DIR"` due to the space in `frizzy foe`; `--headless` skips Forward+ GPU/compute):

```bash
ROOT_DIR="/home/moony/Documents/dev/projects/frizzy foe"
GODOT_BIN="${GODOT_BIN:-/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64}"
cargo test && cargo build
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" --quit-after 420 -- --smoke-test
"$GODOT_BIN" --headless --path "$ROOT_DIR/godot" -- --perf-bench /tmp/frizzy_bench_headless
DISPLAY=:0 "$GODOT_BIN" --path "$ROOT_DIR/godot" --windowed --resolution 1280x720 \
  --audio-driver Dummy -- --perf-bench /tmp/frizzy_bench_gpu
DISPLAY=:0 "$GODOT_BIN" --path "$ROOT_DIR/godot" --windowed --resolution 1280x720 \
  --audio-driver Dummy -- --capture-shots /tmp/frizzy_shots
```

---

### Phase 0: Rendering, Terrain Shader, Asset-Kit & Performance Foundation

**Dependencies / Scope:** None (runs first; unlocks every visual phase while immediately fixing all baseline budget failures). Zero gameplay/coordinate rewrites yet.

**Files to Create / Edit / Delete:**
- `[NEW]` `godot/shaders/terrain.gdshader` — world-space splat/SDF shader (`fwidth()` anti-aliased) replacing baked `3.91 m/px` ground albedo.
- `[NEW]` `godot/shaders/sky.gdshader` — `shader_type sky` azure zenith, warm horizon haze, solar disc/halo, 2-layer drifting FBM cumulus clouds lit by `LIGHT0_DIRECTION`.
- `[NEW]` `godot/shaders/foliage.gdshader` — vertex wind sway (`g_wind_strength`/`g_wind_dir` × `COLOR.a` height mask, `MODEL_MATRIX[3].xz` phase), backlit subsurface translucency, vertical crown AO, `INSTANCE_CUSTOM` tint.
- `[NEW]` `godot/shaders/waterfall.gdshader` — dual downward-scrolling foam streaks, Fresnel edge froth, bottom billow vertex wobble, crest curl fade.
- `[NEW]` `rust/src/world/mesh_cache.rs` — low-poly unit primitives (`box`, `cyl_8/12`, `cone_10`, `sphere_12x6/16x8`, `particle_8x4`), multi-tier vertex-colored tree `ArrayMesh`es (3-tier pine ~120 tris, multi-lobe oak/apple ~140 tris, rocks ~60 tris, wildflower cross-quads ~8 tris), cached `(Mesh, Shape3D)` templates by `PropKind` and `NpcRole`.
- `[NEW]` `rust/src/world/mesh_batch.rs` — pure-Rust `StaticMeshBatcher` emitting `1` indexed `ArrayMesh` per material per landmark/bridge + consolidated child colliders under one `StaticBody3D`.
- `[EDIT]` `godot/project.godot` — register `[shader_globals]` before `RenderingServer.global_shader_parameter_set(...)` runs: `g_time_of_day` (`float`), `g_wind_strength` (`float`), `g_cloud_speed` (`float`), `g_wind_dir` (`vec2`).
- `[EDIT]` `godot/shaders/water.gdshader` — add `hint_depth_texture` shoreline foam/depth absorption, dual animated normals, sun-direction specular glints, and `flow_dir` UV scrolling for river ribbons.
- `[EDIT]` `rust/src/world/mod.rs` — declare `pub mod mesh_cache; pub mod mesh_batch;`.
- `[EDIT]` `rust/src/world/materials.rs` — replace `render_terrain_albedo_rgba(1024, 563)` baked color (`:202-218`) with compact terrain SDF control map using continuous masks in a `filter_linear` texture (`R`=rock/biome blend, `G`=road/highway/rail SDF, `B`=river/beach SDF, `A`=pave/urban mask — never store discrete district IDs in a `filter_linear` channel; use a separate `filter_nearest` channel if discrete IDs are ever sampled); replace `mats.water_waterfall` (`:239-247`) in place with `waterfall.gdshader` (zero dual shaders); add `trampoline_blue`, NPC/chicken/hat, vertex-colored unshaded particle, cliff/bark/cobble/sidewalk/paint/shingle materials; delete dead `_check_mesh_imports` (`:374-383`).
- `[EDIT]` `rust/src/world/island_map.rs` — cache `landmark_pad_heights: [f32; 27]` in `::new()`, use `dist_sq` before `sqrt()` (`:587-591`), pass `mask` into `raw_height_with_mask` (`:600,:617`), return `(rd, rw, is_main)` from `river_dist` (`:606`), pre-bucket rail tie transforms by `(cx, cz)`.
- `[EDIT]` `rust/src/world/terrain_chunk.rs` — sample `(CHUNK_RES+3)²` padded grid for neighbor normals (`-76%` `height()` calls), emit indexed `ArrayMesh` (`5.4×` fewer verts), swap `ConcavePolygonShape3D` (`:198-199`) → `HeightMapShape3D` (keep concave only for cave mouths/bridges), consume `MeshCache` single-surface vertex-colored trees/houses, remove full-island `370`-sample rail scan (`:374-403`).
- `[EDIT]` `rust/src/world/streamer.rs` — swap `ProceduralSkyMaterial` → `sky.gdshader`, tune warm ambient (`#F2E0BD`, `energy=0.28`, sky mix `0.35`), subtle `SSAO` (`half_size`), light `GLOW`, warm horizon fog, golden raking `SunLight` (`(1.0, 0.93, 0.80)`, `energy=1.35`, `~-0.52 rad` pitch aimed into Museum `+Z` arch); A/B test `AGX` vs `ACES`; switch `PARALLEL_4_SPLITS @ 240 m` → `PARALLEL_2_SPLITS @ 140–160 m`; ocean inner/outer clipmap (`1,200 m` dense + `6,200×4,400 m` outer skirt); share `terrain.gdshader` across `TerrainChunks` and `DistantIslandBase`; add `Arc<IslandMap>` + `std::thread` + `mpsc` off-thread chunk worker (max `1` chunk commit/frame in play, `1×1` sync landing chunk on teleport, clean join on `exit_tree`); reuse scratch `Vec`s (`:467-472`); apply `StaticMeshBatcher` to `BayBridges` (`~80→4–5` draws each).
- `[EDIT]` `rust/src/world/builders/mod.rs` — route `add_static_box`/`add_visual_box` through `StaticMeshBatcher` & `MaterialPalette`; add reusable `add_interior_lighting(...)` (`ReflectionProbe` `UPDATE_ONCE` + warm shadowless `OmniLight3D` fill).
- `[EDIT]` `rust/src/player/ferret.rs` — replace per-burst `StandardMaterial3D` + `MeshInstance3D` churn (`:402-432`) with single pooled `128`-cap `MultiMeshInstance3D` (`cast_shadow=OFF`); cache `Gd<CapsuleShape3D>` (`:587`); delete dead line (`:488`).
- `[EDIT]` `rust/src/physics/props.rs` — consume `MeshCache` `(Mesh, Shape3D)` by `PropKind`; skip `body.is_sleeping()` in `update` (`:298-317`); reuse scratch `Vec<ImpactEvent>`.
- `[EDIT]` `rust/src/physics/ragdoll_npc.rs` — remove per-NPC/ragdoll `mat_c` (`:38-43`), consume `MaterialPalette` + `MeshCache` by `NpcRole`, pool reusable 5-body ragdoll rigs (`:291-347`).
- `[EDIT]` `rust/src/player/camera.rs` — cache `PhysicsRayQueryParameters3D` (`:87-88`).
- `[EDIT]` `rust/src/game/hud.rs` — move HUD refresh to `process()` throttled to `10–15 Hz` with dirty-checking and reused scratch `String`s (`:419-516`).
- `[EDIT]` `rust/src/game/app.rs` — `dist_sq` landmark scan (`:581`), dirty-check `[E]` prompt, update `g_*` shader globals via `RenderingServer.global_shader_parameter_set(...)`, add `get_rendering_device()`-guarded startup shader pre-warmer (`scale=0.001` visible cluster exercising every canonical material/shader/`MultiMesh` variant for `2` frames, then `queue_free()`), and gate `bench.rs` recording behind `prewarm_done` so the 2-frame prewarm does not pollute `rural_orchard` compile counts.
- `[NEW]` `godot/scripts/test_terrain_heightmap.gd` — headless `SceneTree` check verifying `HeightMapShape3D` chunk-center offset, `(step_x, 1.0, step_z)` scale, and axis orientation against `IslandMap::height`.

**Concrete Deliverables:**
- Infinite-crispness world-space grass, Rural crop parcel furrows (`110×95 m` rotated hash), subtle PLSS `200 m` grid (`~0.22` opacity), Urban/Mega street/sidewalk/cobble grids, asphalt micro-aggregate, wet sand darkening below `y < 0.8 m`, and **triplanar sedimentary cliff strata** (`world_normal.y < 0.78`).
- Warm sunlit atmosphere (eliminating cream grass clip & cool-blue room washout), drifting volumetric-look cumulus sky, shoreline foam/glint ocean clipmap, and off-thread chunk streaming.
- Startup shader prewarm eliminates `+19/+5/+2` spikes; `StaticMeshBatcher` + `MeshCache` + `PARALLEL_2_SPLITS` collapse draw calls, prims, and shadow ratio.

**Verification Criteria:**
- `cargo test && cargo build`: `0` warnings; add pure-Rust unit test verifying `StaticMeshBatcher` indexing and `IslandMap` precompute cache parity.
- Headless `godot/scripts/test_terrain_heightmap.gd`: exit `0`, confirming `HeightMapShape3D` raycasts match `IslandMap::height` (since `cargo test` is Godot-free and cannot execute Jolt raycasts).
- Headless `--smoke-test`: exit `0`, `0` errors/warnings, `orphans == 0`, `gpu_avail=false`.
- Live GPU `--perf-bench`: **`stream_ms max < 8.0 ms`** (non-teleport `< 2.5 ms`), **`draw_calls_total p95 < 400`** (aim `< 300`), **`shadow_ratio < 40%`**, **`primitives_max < 600k`**, **`gpu_ms p95 < 4.0 ms`**, **post-boot `pipeline_compile_delta == 0`**, **`orphans == 0`**. *(Note: confirm `bench.rs` reports boot vs steady-state compile deltas cleanly.)*
- Live GPU `--capture-shots`: `01` crisp furrows/rock strata/warm sun (no cream washout); `02` warmer lighting; `03` shoreline foam & crisp terrain; `04` sharp ground/shadows; `06` green budgets on `F3` dashboard.

---

### Phase 1: Macro Island Sculpting, 3D Roads, Rivers, Rail, Cul-de-Sacs & Bug Fixes

**Dependencies / Scope:** Requires Phase 0 (`terrain.gdshader`, `water.gdshader`, `waterfall.gdshader`, `StaticMeshBatcher`, off-thread chunk worker). Structural refactor of `island_map.rs` + macro geography + all 3D transport/water ribbon networks + critical coordinate/span bugs.

**Files to Create / Edit / Delete:**
- `[DELETE/SPLIT]` `rust/src/world/island_map.rs` → replace cleanly with pure-Rust directory module `rust/src/world/map/`:
  - `[NEW]` `rust/src/world/map/mod.rs` — `IslandMap` facade, public re-exports (`District`, `district_at`, `BridgeSpec`, `RailStation`, or sibling `districts.rs`), carried-over Phase 0 precompute caches (`landmark_pad_heights`, `dist_sq`, rail buckets), and existing invariants (`island_map.rs:1041, 1084, 1115`, updating `district_proportions_match_master_map_spirit` only if district areas shift intentionally).
  - `[NEW]` `rust/src/world/map/coastline.rs` — domain-warped organic coves, jagged western Frontier cliffs & NW promontory, deep SW waterfall amphitheater cove reaching ocean, curved sweeping **North Bay**, river-mouth sandbar baylet, indented Urban harbor/marina basin, sharp **Lighthouse cape**, rounded **Observation Dome headland**, crisp **5-bastion Star Fort headland**, indented **Carnival Pier** footprint, wider asymmetric north/south bay channel, offshore sea stacks/breakwaters/islets; slope+district+wave-gated cliff vs. basalt vs. granite seawall vs. sandy beach classification.
  - `[NEW]` `rust/src/world/map/heightfield.rs` — carried-over `raw_height_with_mask` & `river_dist` optimizations, contour **strata terracing** on Frontier (`h > 14 m`), sharp coastal cliff step functions (`smoothstep` width `0.02–0.04`), dramatic **`35–55 m` east-facing Rural valley bluff ridge** behind `RedBarnWindmill`/`AppleOrchardMarket` (Image #4 backdrop), **SW twin waterfall cliff drop (`32 m → 14 m → 0 m`)** (`island_map.rs:640`), directional cliff-edge landmark pads, monotonic downhill `river_water_y(s)` profiles carved below water surface.
  - `[NEW]` `rust/src/world/map/networks.rs` — Catmull-Rom resampled `highway` (including NW Rural coastal exit) & `secondary_roads`; **true sinuous Suburban cul-de-sac spline graph** (`3–4` looped collectors + `8–12` cul-de-sac stems ending in `14–18 m` asphalt bulbs + driveway lot descriptors); **angled Urban (`~40°` NE-SW bayfront-parallel) & Megalopolis peninsula street grids**; extended `waterfall_west`/`waterfall_east` streams reaching SW cove (`z≈880–920`); cross-bay **north rail bridge link** (and optional south crossing) joining `rail_main` and `rail_mega`.
  - `[NEW]` `rust/src/world/map/map_render.rs` — `render_master_map_rgba` (strictly for `[M]` map & minimap) + SDF control texture generator feeding `terrain.gdshader`.
- `[NEW]` `rust/src/world/road_mesh.rs` — terrain-conforming **3D road/highway/trail ribbon meshes** (asphalt, dashed yellow centerlines, solid white edges, orange arterial shoulders + highway guardrails, gravel Frontier trails, Urban/Mega curbs & sidewalks, crosswalks, T/4-way intersection aprons) + flush bridge approach junctions + Urban bayfront boardwalk/seawall ribbon.
- `[NEW]` `rust/src/world/river_mesh.rs` — continuous spline-extruded **3D flowing river water ribbons** (finally consuming `mats.water_river`!) + monotonic waterfall plunge sheets & plunge pools (permanent world geometry, NOT hidden behind `480 m` landmark culling).
- `[NEW]` `rust/src/world/rail_mesh.rs` — continuous spline-swept **dual-rail geometry** (raised gravel ballast strip, chunk-bucketed wooden sleepers, twin steel I-rails, road grade-crossing planks, ravine trestle piers, cross-bay rail bridge link).
- `[EDIT]` `rust/src/world/mod.rs` — switch `pub mod island_map;` → `pub mod map;` (re-export `BridgeSpec`, `District`, `IslandMap`, `RailLoopId`, `WaterBodyKind`) and declare `road_mesh`, `river_mesh`, `rail_mesh`.
- `[EDIT]` `rust/src/world/landmarks.rs` — **canonical coordinate fixes** (re-verifying `landmarks.rs:534`!):
  - **`RiverKayakPicnic`**: move `(-420, 690)` → `(-318, 690)` on west bank of `river_main` (fixes `125.2 m` dry-land bug).
  - **Coastal bayfront pull**: align `SeafoodMarket`, `BoardwalkMarina`, `Aquarium`, and `CarnivalPier` onto the reshaped harbor shoreline/piers (currently `504 / 232 / 91.7 / 162.8 m` inland from the *main bay channel edge*, `channel_center_x ± channel_half_width`, not the outer south/east ocean coast).
  - **Image #4 Rural valley sightline (canonical decision)**: bring `AppleOrchardMarket`, `RedBarnWindmill`, and `CoveredBridge` (moving `CoveredBridge`'s `river_main` + `highway` vertex *together* with the landmark, keeping `RiverKayakPicnic` downstream south and all 3 inside `District::Rural`) into a cohesive **`300–450 m` valley pocket** aligned along a curving lane opening toward the `35–55 m` east-facing bluff ridge + cliffside ridge cascade waterfall below `FireLookout` (ensure `FireLookout` + waterfall sit *on/above* the bluff crest for clear LOS, tying the waterfall foot into `river_branch_n` — currently starting `230 m` south at `(-1450, -290)`, `island_map.rs:124` — or a dedicated `river_mesh.rs` plunge stream; keep `ScenicFallsViewpoint` as the SW coastal twin falls).
  - **Images #2/#3 Bay Vista sightline (canonical decision — explicit azimuth)**: in `CityArtMuseum (820, 180)` local view (`yaw=1.72`, facing East, North/`-Z` = screen-LEFT), Images #2/#3 place **Central Suspension Bridge on screen-LEFT, Fountain Square in CENTER, and Observation Dome + tall spires on screen-RIGHT** (currently inverted: Dome `-520` is screen-LEFT, Bridge south tower `+150` is screen-RIGHT!). Re-aim/position the Museum axis & bayfront targets so **`FountainSquare`** sits centered `~45–65 m` outside the arched window (sharing one unified terrace pad height or stepped portico transition across the overlapping `38 m + 32 m = 70 m` flatten pads, plus `+28 m` blend!), **`Central Suspension Bridge`** spans left-of-center, and **`ObservationDome`** (kept inside `District::Megalopolis`, `x > channel_center_x`, re-sampling `rail_mega` / `Observation Dome Stop`) stands prominent right-of-center clear of `SkylineSpire*` occlusion.
- `[EDIT]` `rust/src/debug/bench.rs` — verify/adjust `BENCH_STREAMING_SPRINT_Z` path and comments if moving `river_main` / `CoveredBridge` north into the valley pocket affects the sprint route.
- `[EDIT]` `rust/src/physics/vehicles.rs` — snap `RiverKayak` spawn into `river_main` centerline (`~(-292, 690)`, fixing buried spawn `:98`); ensure train splines follow the updated rail geometry.
- `[EDIT]` `rust/src/world/terrain_chunk.rs` — upgrade active **inner `3×3` chunks** to **`4.0 m` spacing** (`CHUNK_RES=40`: `1,849` padded samples / `1,681` `HeightMapShape3D` floats) paired with an `8.0 m` outer collar with edge skirts to prevent cracks (only switch to uniform `4 m` if off-thread worker build stays `< 3 ms`); replace disconnected `14.6 m`-spaced `RailTrackBed` boxes (`:373-408`) with `rail_mesh.rs`; replace random Suburban jitter lots with `networks.rs` cul-de-sac bulb lot descriptors; rotate Urban/Megalopolis block placement to match angled street grids; expand Museum/bay vista exclusion wedge (`:244`).
- `[EDIT]` `rust/src/world/streamer.rs` — match `DistantIslandBase` (`20 m` skirted shore-matched mesh, eliminating triangular seams in `03`); fix `Northern Highway Bridge` east abutment (`239.2 m` inland → `35–45 m` shoreline tie-in), connect `Central Suspension Bridge` & `Southern Coastal Crossing` flush into avenues; cap/move `SkylineSpire0/2/8` out of the Museum → Dome sightline cone; wire permanent `river_mesh.rs`, `road_mesh.rs`, `rail_mesh.rs` ribbons & **all `10` `RailStation` platforms** (initial platform blockout, detailed in Phase 5).
- `[EDIT]` `rust/src/game/hud.rs` — update `[M]` map pin offsets/widths (`:311-326`) with subtle leader ticks to eliminate clustered overlaps (`Ranch/Bridge/Golf Club/Kayak Site`, `Art Museum/Fountain/Aquarium/Clock Tower/Marina`).
- `[EDIT]` `rust/src/game/app.rs` — extend `--capture-shots` with `07_scenic_falls.png` and `08_river_covered_bridge.png` (bumping the screenshot completion log at `app.rs:1183` from `6` to `8`) so every phase visually tracks water, cliffs, and bridges.

**Concrete Deliverables:**
- Organic coastline matching Image #1; crisp `4 m` cliffs, mountain contour terracing, SW twin waterfall canyon, and Rural bluff ridge backdrop.
- Continuous 3D paved roads/highways/trails with markings, sinuous cul-de-sac street bulbs, flowing 3D rivers & permanent SW waterfalls, gapless dual-rail loops + cross-bay bridge + 10 station locations, and flush bay bridge junctions.
- All coordinate/sightline bugs eliminated (`RiverKayakPicnic`, `CoveredBridge` bank fit, coastal harbor alignment, Rural valley framing, Museum → Fountain → Bridge → Dome sightline).

**Verification Criteria:**
- `cargo test && cargo build`: `0` warnings; add pure-Rust assertions verifying `RiverKayakPicnic` within `30 m` of `river_main`, kayak spawn submerged in water channel, bridge abutments flush within `50 m` of shore, SW waterfall streams terminating at cove sea level, Rural valley **LOS to `FireLookout` + ridge waterfall crest**, Museum → Fountain (center) / Bridge (left) / Dome (right, inside `District::Megalopolis`) azimuth clear of `SkylineSpire*`, zero gaps along `rail_main`/`rail_mega`.
- Live GPU `--perf-bench`: all Phase 0 gates remain green (`stream_ms max < 8.0 ms`, `draw_calls p95 < 400`, `shadow_ratio < 40%`, `primitives_max < 600k`, `orphans == 0`, `pipeline_compile_delta == 0`).
- Live GPU `--capture-shots`: `03` shows flush bridge approaches, smooth organic shoreline & angled city grids; `05` matches Image #1 silhouette, coves, cul-de-sacs, cross-bay rail & un-overlapped pins; `07_scenic_falls.png` shows scrolling vertical twin falls into cove pool; `08_river_covered_bridge.png` shows flowing river beneath bridge.

---

### Phase 2: Hero Showcase Pass — Rural Valley [Image #4] & City Art Museum / Fountain / Bay Vista [Images #2/#3]

**Dependencies / Scope:** Requires Phases 0 and 1. Replaces core shared builders and builds the two flagship screenshot compositions to full Pixar-stylized fidelity — every subsequent landmark inherits these canonical kits.

**Files to Create / Edit:**
- `[EDIT]` `rust/src/world/builders/mod.rs` — upgrade canonical shared kits in place:
  - `build_enterable_room` (`:237-365`): window cutouts, interior room partitions/mezzanines, pitched roofs, ribbed metal ferret vent tunnels linking exterior↔interior.
  - `build_tree_node` (`:432-492`): 3–4 tiered irregular pine cones + multi-lobe branching deciduous canopies with tucked fruit clusters (consuming `MeshCache` + `foliage.gdshader`).
  - `build_fence_line` (`:494-532`): terrain-conforming chamfered split-rail fence runs batched per material.
  - Add shared kit helpers: gambrel/gable roof + cupola, arched window/door frame + muntins, open steel/timber lattice truss, curved bandshell/terrace arc, stone masonry abutment, molded plinth/balustrade, catenary rope connector.
  - Replace raw `build_geyser_pad` cone (`:562-572`) globally with animated foam/spray column + mist ring VFX.
- `[EDIT]` `rust/src/world/streamer.rs` — upgrade always-visible distant silhouettes (`:374-444`): `FireLookout` (open X-braced timber legs + hipped cab), `RedBarnWindmill` (gambrel roof + cupola + windmill vanes), `CoveredBridge` (shingled gable truss — previously omitted!), and monumental **geodesic `ObservationDome` lattice** (`:388-397`). Note: `active_r=480/540 m` (`streamer.rs:502`) keeps all three `300–450 m` Rural valley landmarks active together while `FireLookout` renders via its upgraded distant silhouette.
- `[EDIT]` `rust/src/world/builders/rural.rs` — hero upgrades for **`AppleOrchardMarket`**, **`RedBarnWindmill`**, and **`CoveredBridge`** (gambrel barn, cupola/weathervane, double X-brace doors, loft pulley, concrete/tin silo, 4-leg X-braced spinning lattice windmill, gabled market w/ walk-in hollow `CiderVat` vent tunnel, tiered apple trees w/ clustered fruit, spilled woven baskets along curved lane, Howe/Town diagonal-truss covered bridge w/ extended stone masonry abutments clearing `72 m` channel, arched portals, lanterns, widened rafter crawlway). **Add missing `GagTrigger`s** on all three (all currently emit `0` in `rural.rs`!): loft hay-drop/vane launch, cider-vat foam burst, and rafter barrel drop.
- `[EDIT]` `rust/src/world/builders/frontier.rs` — hero upgrades for **`FireLookout`** (tapered 4-leg X-braced tower, zig-zag stairs, wraparound railed catwalk, 360° glass cab, hipped red roof + antenna, interior alidade/bunk/floor-hatch vent linked to catapult ramp) + cliffside ridge cascade waterfall & mist plume below lookout rim.
- `[EDIT]` `rust/src/world/builders/urban.rs` — hero upgrades for **`CityArtMuseum`** & **`FountainSquare`**:
  - Museum: true semicircular arched panoramic `+Z` window w/ keystone & slender cream muntins, low walk-through lip, warm veined cream-beige marble floor + `add_interior_lighting` `ReflectionProbe` + track spotlights, fluted classical columns + Attic plinths + torus/abacus capitals, symmetrical L/R (or U-wrap) balustrade galleries w/ turned balusters, keeping `GalleryRamp` (`:126`) connected to `hoard_offset` (`landmarks.rs:374`), molded side archway; **fix `LeftWall` vent cutout (`:96-97`) and `Canvas` X-axis offset (`:138`)**; exterior monumental front portico/steps; framed procedural oil-painting canvases (landscape/portrait/harbor motifs); burgundy wood benches.
  - Fountain Square: 3-tier scalloped marble fountain w/ arcing animated water jets, radial cobblestone plaza, cafe tables/umbrellas, wrought-iron lamps, flanking promenade trees.
- `[EDIT]` `rust/src/physics/props.rs` — hero Museum props: sculpted multi-part `MarbleBust` (toga folds, collar, curled hair, brow/nose/mustache on stepped molded plinth + brass plaque), `VelvetStanchion` brass domed bases + finials + **dynamic/detachable catenary sagging crimson velvet ropes** connecting adjacent `RigidBody3D` posts (not rigidly parented bars; fixes pedestal clipping), hollow 4-pane glass `GlassCase` vitrines w/ brass mullions & sculpted relics inside, leafy ceramic-potted ficus/palms (`:262-265`).
- `[EDIT]` `rust/src/world/streamer.rs` — hero **`Central Suspension Bridge`** (`:256-334`): tapered Art Deco portals, X-bracing, **vertical suspender cables**, shore anchorages/abutments, lane stripes & lamps.
- `[EDIT]` `rust/src/world/builders/megalopolis.rs` — early hero silhouette pass for **`ObservationDome`** geodesic steel truss lattice + ring beams over tinted glass on classical columned podium drum (so shot `02` & `03` immediately hit Images #2/#3!).
- `[EDIT]` `rust/src/game/app.rs` — tune Showcase Camera poses for `01_rural_orchard_bridge.png` (matching Image #4 framing), `02_city_art_museum.png` (matching Image #2/#3 framing), and `03_megalopolis_bay_vista.png`.

**Concrete Deliverables:**
- `01_rural_orchard_bridge.png` faithfully composes curving marked road → split-rail fences + spilled apple baskets → Covered Bridge over rippling boulder river → Apple Orchard & gambrel Red Barn + lattice Windmill → steep stratified cliffs, tiered pine ridges, foaming cascade waterfall & Fire Lookout.
- `02_city_art_museum.png` faithfully composes arched sunlit gallery window, warm cream marble reflections, fluted columns/balustrades, sculpted busts, sagging velvet ropes, hollow vitrines → 3-tier Fountain Square → Central Suspension Bridge → geodesic Observation Dome & clean bay skyline (zero brick-cube intrusions).

**Verification Criteria:**
- `cargo test && cargo build`: `0` warnings.
- Live GPU `--perf-bench`: `draw_calls p95 < 400`, `shadow_ratio < 40%`, `primitives_max < 600k`, `stream_ms max < 8.0 ms`, `gpu_ms p95 < 6.0 ms`, `pipeline_compile_delta == 0`, `orphans == 0`.
- Live GPU `--capture-shots`: side-by-side visual sign-off of `01` vs Image #4, `02` vs Images #2/#3, `03` Suspension Bridge + Dome, `06` `F3` budgets, `08` Covered Bridge river crossing.

---

### Phase 3: West-Half Landmarks (Frontier, Rural & Rurban)

**Dependencies / Scope:** Requires Phase 2 canonical kits. Completes the remaining `9` West-Half landmarks (plus Rurban transition dressing), bringing all **13 West-Half landmarks** to full architectural, interior, vent-tunnel, hoard-den, and chaos-gag quality.

**Files to Create / Edit:**
- `[EDIT]` `rust/src/world/builders/frontier.rs` — upgrade `PineRidgeCampground`, `WildernessLodge` (add missing trophy antler + log-pile avalanche `GagTrigger`!), `HistoricCaveMine` (rock cavern mouth, trestle launch, `MultiMesh` crystal geodes), `ScenicFallsViewpoint` (sculpted canyon cliffs, real missing-rail launch gap, brass coin-op viewers, barrel chute).
- `[EDIT]` `rust/src/world/builders/rural.rs` — upgrade `EquestrianRanch` (add missing breakable hurdle chain-combo `GagTrigger`!) and `RiverKayakPicnic` (gabled boathouse on relocated river bank, piling launch ramp, legged picnic tables, rapids slalom buoy gates, dock springboard).
- `[EDIT]` `rust/src/world/builders/rurban.rs` — upgrade `BotanicalGarden` (octagonal Victorian iron-and-glass conservatory, koi pond bridge, potting-shed vent, hedge maze, mega-sprinkler gag), `HeritageAmphitheater` (true curved parabolic wooden-slat bandshell, concentric stone/grass terraces, radial stairs, backstage trapdoor vent, mega-amp blast), `GolfCourseClubhouse` (Colonial/Tudor veranda clubhouse, depressed sand bunkers, water-hazard pond + arched wooden footbridge, golf-ball pyramids).
- `[EDIT]` `rust/src/physics/vehicles.rs` — upgrade `MineCart` from straight clamped lerp (`:209-219`) to continuous curved/sloped spline + trestle ramp jump; extend `RiverKayak` (`:235-250`) with downstream river current drift, bobbing/banking, and splash bursts.
- `[EDIT]` `rust/src/world/terrain_chunk.rs` — Rurban ranchette/fence lots, nursery sheds, gravel driveways, and transition fairways linking `BotanicalGarden` → `HeritageAmphitheater` → `GolfCourseClubhouse`.

**Concrete Deliverables:**
- All 13 West-Half landmarks upgraded (see Section 4 matrix); every `landmarks.rs` gag promise fulfilled (including previously missing `WildernessLodge` and `EquestrianRanch` `GagTrigger`s).
- Navigable multi-room interiors and ribbed ferret vent shortcuts across cabins, lodge, mine shaft, boathouse, conservatory, amphitheater backstage, and golf clubhouse.

**Verification Criteria:**
- `cargo test && cargo build`: `0` warnings; verify `MineCart` spline stays bounded & `RiverKayak` sits in water.
- Headless `--smoke-test`: `0` errors/warnings, `orphans == 0`.
- Live GPU `--perf-bench`: verify `frontier_mountains`, `rural_orchard`, and `streaming_sprint` stay `< 400` draw calls, `< 40%` shadow ratio, `< 8.0 ms` stream spikes, `0` mid-play shader compiles.
- Live GPU `--capture-shots`: verify `01`, `07_scenic_falls.png`, `08_river_covered_bridge.png`, `06`.

---

### Phase 4: East-Half Landmarks (Suburban, Peri-Urban, Urban & Megalopolis)

**Dependencies / Scope:** Requires Phase 2 canonical kits (runs independently/parallelizable with Phase 3 on separate files once Phase 2 lands!). Completes the remaining `12` East-Half landmarks, multi-archetype skyscraper skyline, district scatter, and bay bridge piers — bringing all **14 East-Half landmarks** to full fidelity.

**Files to Create / Edit:**
- `[EDIT]` `rust/src/world/builders/suburban.rs` — upgrade `WaterTower` (X-braced tapered legs, caged spiral ladder, catwalk ring, town-painted tank, gabled pump shack, spray-jet geyser), `CulDeSacsPools` (curbed cul-de-sac + stem road + central tree planter, gabled houses w/ garages/porches/windows/mailboxes, fenced yards, recessed coping pool + diving board + loungers/umbrellas, netted trampoline, wheeled BBQ + propane gag), `StripMall` (striped awnings, lit signs, glass storefronts, parapet HVAC, painted parking stalls, cart corrals, bollards, interior shelving/checkout belts).
- `[EDIT]` `rust/src/world/builders/urban.rs` — upgrade `Planetarium` (columned portico, ribbed dome w/ shutter slit, sundial plaza, star projector + brass orrery), `ClockTowerPlaza` (quoined corners, arched belfry, Roman-numeral gilded dials & hands, hanging brass bell + spoked gears), `SeafoodMarket` (timber pilings, striped dockside stalls, ice troughs, hanging buoys, trawler moorings), `BoardwalkMarina` (pilings, cleats, life rings, cable rails, gangways, gabled harbor office, moored boats), `Aquarium` (wave-curved glass atrium, portholes, hollow steel-framed tank w/ kelp/coral/caustics/swimming fish, acrylic arch, flanged red burst valve).
- `[EDIT]` `rust/src/world/builders/megalopolis.rs` — upgrade `CoastalLighthouse` (rocky headland base, Fresnel lantern cage + red cupola, **translucent volumetric light-cone shader** replacing opaque spinning yellow `BoxMesh` `:46`, wrapped spiral stair, gabled maritime museum + `ModelShip` cases), finalize `ObservationDome` (railed skywalk, binoculars, refractor telescope, interior `ReflectionProbe`), rebuild **`HistoricFort`** as a **true 5-point star bastion polygon** (fixes missing `-X` wall & 3-box blockout `:136-175` — glacis ramparts, merlons, embrasures, sentry turrets, brick casemates, dry moat, spoked wheeled cannons), upgrade **`CarnivalPier`** (twin-rim cross-braced Ferris wheel w/ marquee bulbs & **counter-rotating upright hinged gondolas**, braced A-frame towers, neon entrance arch, festoon lights, stalls, carousel canopy, **missing Dunk Tank gag** from `landmarks.rs:511`).
- `[EDIT]` `rust/src/world/terrain_chunk.rs` — upgrade district `MultiMeshInstance3D` kits:
  - **Suburban:** `3–4` pitched/gabled roof pastel house variants snapped to cul-de-sac bulbs w/ driveways, fences, hedges, streetlights.
  - **Peri-Urban:** low-rise commercial strips, corner diners, canopies, parking pads, bollards, billboards, logistics yards, mid-rise transition apartments.
  - **Urban:** stepped brick/limestone/terracotta mid-rises w/ cornices, ground awnings, rooftop HVAC/water tanks, crosswalks, pocket trees, benches.
  - **Megalopolis:** `4–5` distinct skyscraper silhouettes (Art Deco setback + spire, tapered glass One-WTC style, chamfered modern twin tower, limestone mid-rise, antenna/helipad roofs) synced with `streamer.rs:349-371` distant skyline.
- `[EDIT]` `rust/src/world/streamer.rs` — upgrade `Northern Highway Bridge` & `Southern Coastal Crossing` (`:160-254`) with arched concrete piers, railings, lamps & flush shore tie-ins; replace `SkylineSpire*` uniform boxes with multi-archetype tower silhouettes respecting Museum → Dome cone.
- `[EDIT]` `rust/src/world/builders/mod.rs` — upgrade `build_cannon` (`:574-602`) with spoked wheels, trunnions, cannonball pyramids.
- `[EDIT]` `rust/src/physics/props.rs` — refine `FloppyFish` (`:224-227`), `ModelShip` (`:252-255`), and museum/maritime decorative prop meshes.
- `[NEW]` `godot/shaders/light_cone.gdshader` — additive soft-edge volumetric Fresnel light cone for `CoastalLighthouse` (zero shadow casting).
- `[EDIT]` `rust/src/game/app.rs` — register `light_cone.gdshader` in the startup shader pre-warmer so `CoastalLighthouse` triggers zero mid-play PSO compiles.

**Concrete Deliverables:**
- All 14 East-Half landmarks upgraded (see Section 4 matrix); every `landmarks.rs` bug fixed (`HistoricFort` 5-point star bastion, `CarnivalPier` upright gondolas + Dunk Tank, `CoastalLighthouse` volumetric beam).
- Distinct architectural progression across Suburban → Peri-Urban → Urban → Megalopolis districts with zero identical box-towers.

**Verification Criteria:**
- `cargo test && cargo build`: `0` warnings.
- Headless `--smoke-test`: `0` errors/warnings, `orphans == 0`.
- Live GPU `--perf-bench`: verify `city_art_museum`, `megalopolis_skyline`, `suburban_ragdoll`, and `streaming_sprint` stay `< 400` draw calls, `< 40%` shadow ratio, `< 8.0 ms` stream spikes, `gpu_ms p95 < 12.0 ms`, `0` mid-play shader compiles.
- Live GPU `--capture-shots`: `02` (clean varied skyline & Dome), `03` (articulated piers & towers), `04` (curbed cul-de-sac, gabled houses, coping pool, ragdoll), `06` green `F3` dashboard.

---

### Phase 5: Living World Polish — Boats, Traffic/Trains, Wildflowers, Foliage, Weather/Clouds & Full Regression Gate

**Dependencies / Scope:** Requires Phases 3 and 4. Adds ambient life, dense batched natural dressing, animated character polish, weather/cloud mood, and runs the final full-island regression gate.

**Files to Create / Edit:**
- `[NEW]` `rust/src/world/dressing.rs` — chunk-scoped, `shadow_casting = OFF`, `visibility_range_end = 60–110 m` `MultiMeshInstance3D` generators (inner `3×3` chunks only): **3D wheat tufts & row-crop mounds**, stone hedgerows, wind-swaying grass cards, **daisy/lupine wildflowers** hugging split-rail fences & orchard verges, **riverside mossy boulders, pebbles & cattail reeds** (`river_dist` band `rw-3..rw+8`), rolled/stacked haystacks, scarecrows, carts, trailhead/PLSS directional signposts & district gateway arches, streetlamps, benches, festoon string lights.
- `[NEW]` `rust/src/world/ambient_fleet.rs` — pooled **moored & cruising bay boats** (ferries, sailboats, tugboats, trawlers with gentle wave bobbing & wakes — visible from Museum arch, Marina, Seafood Market, Bay Vista), ambient **non-blocking road vehicles** following highway/arterial splines (low-cost kinematic interpolation with headlight/taillight emissives, pooled draw calls), and animated swimming fish inside `Aquarium` showcase tank.
- `[EDIT]` `rust/src/world/streamer.rs` — finish all **10 `RailStation` platforms** (`island_map.rs:334-372`) with canopies, yellow safety strips, benches, signage, lamps & pedestrian ramps; drive subtle **weather/cloud cycle** (sun angle, cloud coverage/speed, horizon mist tint via `g_*` shader globals — keeping sunny golden Showcase preset default for `--capture-shots`).
- `[EDIT]` `rust/src/physics/vehicles.rs` — polish `rail_main` + `rail_mega` trains (station dwell pauses, bell/horn cue, headlamp cone, smooth crossing over north bay rail bridge).
- `[EDIT]` `rust/src/physics/ragdoll_npc.rs` — upgrade peg-people NPCs (`:128-221`) with arms, shoes, collars/belts/badges, brows/mouths, and panic poses using shared `MeshCache` + `MaterialPalette` (zero extra draw-call explosion or per-NPC materials).
- `[EDIT]` `rust/src/world/builders/frontier.rs` & `rural.rs` — animated flame/smoke/ember particles at campground campfires, waterfall plunge mist plumes, cider/geyser splash bursts via pooled `GPUParticles3D` / `MultiMesh` emitters (`cast_shadow=OFF`).
- `[EDIT]` `rust/src/world/terrain_chunk.rs` — attach `dressing.rs` batches inside chunk lifecycle (guaranteeing clean despawn with `0` orphan nodes).
- `[EDIT]` `docs/performance-monitoring.md` — record final post-Phase-5 RTX 5070 Vulkan benchmark numbers side-by-side against the `#12` baseline.

**Concrete Deliverables:**
- Living bay boats, cruising road traffic, full dual-rail train service calling at 10 detailed stations, swaying crops/grass/wildflowers, boulder-rimmed rivers, expressive cartoon NPCs, animated fire/mist/splash VFX, and drifting cloud/time-of-day mood controls.
- Full 27-landmark tour regression pass + updated baseline docs.

**Verification Criteria:**
- `cargo test && cargo build`: `0` warnings; all island/landmark/network/batcher/metric tests pass.
- Headless `--smoke-test` (`--quit-after 420`): exit `0`, `0` errors/warnings, `orphans == 0`.
- Headless `--perf-bench`: exit `0`, `stream_ms max < 8.0 ms`, `orphans == 0`.
- Live GPU `--perf-bench`: **ALL budgets PASS** (`budget_failures: []`): `frame_ms p95 ≤ 16.67 ms`, `physics_ms p95 < 4.0 ms`, `gpu_ms p95 < 12.0 ms`, `stream_ms max < 8.0 ms` (sprint `< 2.5 ms`), `draw_calls_total p95 < 400` (aim `< 300`), `shadow_ratio < 40%`, `primitives_max < 600k`, post-boot `pipeline_compile_delta == 0`, `orphans == 0`.
- Live GPU `--capture-shots` (all `8` shots `01`–`08`): visual review confirming zero floating props, zero terrain seams, zero washed-out interiors, living boats/wildflowers/foliage, and green `F3` dashboard; plus manual spot-checks of `HistoricFort`, `CarnivalPier`, `ScenicFallsViewpoint`, `BotanicalGarden`, `GolfCourseClubhouse`, and `CoastalLighthouse`.

---

## 4. Complete 27-Landmark Upgrade Matrix

Canonical roster from [landmarks.rs](../rust/src/world/landmarks.rs) (`5` Frontier + `5` Rural + `3` Rurban + `3` Suburban + `7` Urban + `4` Megalopolis = **`27` landmarks**).

| # | Landmark (`LandmarkId`) | District | Phase | Current State (Verified) | Target Upgrade | Signature Gag / Interior / Hoard |
| ---: | --- | --- | :---: | --- | --- | --- |
| 1 | **Fire Lookout** (`FireLookout`) | Frontier | P2 | Solid box stilts, flat cab, no cross-bracing or balcony rail (`frontier.rs:32-88`); detached catapult ramp; `7×26×7` box silhouette. | Tapered 4-leg X-braced timber tower, zig-zag stairs, wraparound railed catwalk, 360° framed cab, hipped red roof + antenna, cliffside ridge cascade waterfall & matching distant silhouette. | Flare alarm fireworks + ragdoll blast; alidade/bunk interior → floor-hatch vent shortcut onto connected catapult ramp; **Hoard** inside upper lookout deck. |
| 2 | **Pine Ridge Campground & Cabins** (`PineRidgeCampground`) | Frontier | P3 | 3 flat cabin boxes, red sphere campfire (`frontier.rs:122-129`), bare cone trees. | Gabled A-frame log cabins w/ porches & stacked-log corners, stone-ring campfire w/ crossed logs/kettle/animated flames, fabric A-frame tents w/ guy-lines, picnic benches, lanterns, trailhead board, stacked firewood. | Pressurized camp stove blasts lids/barrels/marshmallows; 2-room cabin bunk/table interiors linked via exterior culvert vent; **Hoard** behind rear cabin. |
| 3 | **Wilderness Lodge & Trailhead** (`WildernessLodge`) | Frontier | P3 | Hollow-gable box + plain stone fireplace (`frontier.rs:163-197`); **missing `GagTrigger` & antlers/logs**. | Timber-frame A-frame lodge, closed glazed gable facade, exposed truss rafters, stone chimney & glowing hearth, wrap porch w/ rockers, wooden trailhead arch signpost & stone steps. | Destructible wall-mounted trophy antlers + log-pile avalanche trigger (restores `landmarks.rs:146`); great hall + loft + kitchen/vent loop; **Hoard** in rear alcove. |
| 4 | **Historic Cave & Mine Tour** (`HistoricCaveMine`) | Frontier | P3 | Rectangular stone box + floating straight rails (`frontier.rs:198-246`). | Sculpted layered rock cavern mouth w/ timber headframe/portal arch, ore-hopper chute, string lanterns, faceted `MultiMesh` crystal geodes, continuous curved/sloped mine-track spline + wooden trestle launch ramp. | Drivable sloped Mine Cart riding curved spline into hay/barrel jump (`vehicles.rs:209-219`); side air-shaft vent room; **Hoard** inside side cavern shaft. |
| 5 | **Scenic Falls Viewpoint** (`ScenicFallsViewpoint`) | Frontier | P3 | Flat backing boxes, horizontal-UV waterfall, dry cylinder pool (`frontier.rs:247-286`); missing promised rail gap. | Multi-tier SW rocky canyon cliff (`32→14→0 m`), downward-scrolling foamy twin waterfalls (`waterfall.gdshader`), mist plume & deepened plunge basin, cantilevered curved timber overlook w/ missing-rail gap, brass coin-op viewers, barrel chute. | Barrel-plunge launcher + updraft mist geyser off twin falls; interpretive trail map deck; **Hoard** in cliffside lower alcove. |
| 6 | **Red Barn & Windmill** (`RedBarnWindmill`) | Rural | P2 | Box + flat slab + 3 trim bars (no X-door diagonals), cone windmill (`rural.rs:31-101`); red box distant silhouette; **0 `GagTrigger`s**. | Authentic **gambrel-roof** red barn, white fascia, cupola + rooster weathervane, sliding double X-brace doors, loft door + pulley, concrete/tin silo w/ dome cap, **4-leg X-braced open steel Windmill** w/ 12-vane spinning wheel & tail vane; upgraded distant silhouette. | Loft hay-drop + spinning-vane breeze launch + chicken flock scatter (new `GagTrigger`); multi-stall ground floor + hayloft mezzanine + silo chute vent; **Hoard** in upper hayloft. |
| 7 | **Apple Orchard & Farm Market** (`AppleOrchardMarket`) | Rural | P2 | Flat box + tilted stripe slab, solid `CiderVat` (`rural.rs:141-142`), single-sphere trees (`01`); **0 `GagTrigger`s**. | Gabled timber Farm Market, open-beam produce awning, hand-painted chalkboard/apple sign, curving marked lane framed by split-rail fences, overflowing woven baskets, spilled apples & tiered-branch apple trees w/ clustered fruit. | Bowling spilled-apple carts + destructible cider vat foam burst (new `GagTrigger`); checkout/pie-shelf interior + hollow walk-in `CiderVat` vent tunnel; **Hoard** behind back crate room. |
| 8 | **Equestrian Center & Ranch** (`EquestrianRanch`) | Rural | P3 | Flat box stable + empty fenced square (`rural.rs:163-193`); **missing `GagTrigger` & hurdles**. | Gabled horse barn w/ dutch doors, entry timber ranch arch signpost, sand-surfaced jump arena populated w/ breakable striped wooden hurdle rails, stacked hay-bale pyramids, troughs, hitching posts, spectator bleacher. | Smashable hurdle chain-combo `GagTrigger` + hay pyramid dust burst (restores `landmarks.rs:222`); tack room + stalls + hay corridor vent; **Hoard** in rear stall. |
| 9 | **River Kayak & Picnic Site** (`RiverKayakPicnic`) | Rural | P1/P3 | **`125.2 m` stranded on dry land** (`landmarks.rs:231-232`), buried kayak (`vehicles.rs:98`), floating planks (`rural.rs:194-232`). | Relocated onto `river_main` west bank (`≈ -318, 690`) beside live flowing river ribbon; gabled pastel boathouse, piling launch pier into water, legged picnic tables w/ checkered cloths, charcoal grills, life-ring posts, boulder-strewn rapids slalom buoy gates. | Buoyant river kayak w/ downstream current drift, bobbing & splash VFX + dock springboard launch over buoy gates; gear room + kayak rack vent; **Hoard** beside boathouse cove. |
| 10 | **Covered Bridge** (`CoveredBridge`) | Rural | P1/P2 | Short `56 m` slab deck vs `72 m` channel, bare posts, no truss/water (`rural.rs:233-257`); omitted from distant silhouettes; **0 `GagTrigger`s**. | Extended span w/ stone masonry abutments seated in both banks over flowing rocky river, **Howe/Town diagonal timber lattice trusses**, arched gable portals w/ signs & warm lanterns, wood-shingled pitched roof, split-rail tie-ins; upgraded distant silhouette. | Ambush barrel/hay drop from rafters onto travelers/chickens (new `GagTrigger`); widened upper rafter crawlway + beam-walk; **Hoard** tucked in upper rafters. |
| 11 | **Botanical Garden & Conservatory** (`BotanicalGarden`) | Rurban | P3 | Box under clipping sphere (`rurban.rs:30-72`). | Octagonal **Victorian iron-and-glass conservatory** (stone knee wall, ribbed steel dome mullions, lantern cupola, vaulted vestibule), outdoor clipped hedge maze, rose trellises, stone benches & sundial plaza; `ReflectionProbe` interior. | Shatterable terracotta pots + rotating mega-sprinkler geyser chain; multi-zone interior (brick paths, koi pond bridge, raised planters, palms, potting-shed vent); **Hoard** in corner potting nook. |
| 12 | **Heritage Park & Amphitheater** (`HeritageAmphitheater`) | Rurban | P3 | Flat backstage box + slab tiers (`rurban.rs:73-124`), no curved bandshell. | **True curved parabolic bandshell** w/ warm wood inner acoustic slats, rigging truss + stage lights/bunting, **curved concentric stone/grass terraces** w/ radial aisle stairs, ticket booth. | Sonic mega-amp shockwave blasts instruments + tourists across the bowl; backstage dressing room + trapdoor vent to stage front; **Hoard** beneath backstage shell. |
| 13 | **Community Golf Course & Clubhouse** (`GolfCourseClubhouse`) | Rurban | P3 | Flat box + `14 m` green cylinder (`rurban.rs:125-173`). | Colonial/Tudor Clubhouse w/ wraparound veranda porch, striped awnings, dormer gable roof, brick cart patio; sculpted multi-hole mini-fairway loop w/ depressed **sand bunkers**, water-hazard pond + **arched wooden footbridge**, tee markers, waving pennant cup, ball-washers, giant ball pyramids. | Drivable Golf Cart bowling through giant ball pyramids + bunker splash + footbridge jump; pro-shop + locker vent room; **Hoard** behind pro-shop locker. |
| 14 | **Water Tower** (`WaterTower`) | Suburban | P4 | 4 plain vertical box legs, bare cylinder tank, flat pump shack, raw cone geyser (`suburban.rs:30-75`). | X-braced tapered steel legs, spiral caged ladder, catwalk ring + handrail, town-painted tank band, gabled pump shack w/ gauges/valves, animated spray-jet geyser column & mist ring. | Roof-high pressure geyser launch rider; enterable valve shack w/ pipe vent; **Hoard** beside pump shack. |
| 15 | **Cul-de-Sacs & Pools** (`CulDeSacsPools`) | Suburban | P4 | Flat dark-grey disc w/ no stem road/curb (`04`), 3 flat-roof boxes, flush glowing pool, legless trampoline, cone BBQ (`suburban.rs:76-168`). | Connected curbed cul-de-sac + stem road + central tree planter, gabled/pitched-roof houses w/ garages/porches/windows/mailboxes, fenced backyards, stone patios, recessed coping pool w/ ladder/diving board/loungers/umbrellas, netted trampoline, wheeled BBQ. | Crash backyard BBQ propane gag, trampoline bounces & pool splashes; enterable backyard houses + garage vent tunnels; **Hoard** in corner yard cabana. |
| 16 | **Strip Mall** (`StripMall`) | Suburban | P4 | 3 plain storefront boxes, blank parking slab (`suburban.rs:169-213`). | Striped awnings, illuminated shop signs, glass display windows, parapet roofs w/ HVAC units, painted parking stalls, cart corrals, bollards, lampposts, interior shelves/counters/checkout belts behind `CanStack` pyramids. | Shopping-cart bowling through soda/cake pyramids & glass displays; connected back-stock corridor vent; **Hoard** in bakery stockroom. |
| 17 | **Planetarium & Science Center** (`Planetarium`) | Urban | P4 | Plain box + opaque dark sphere (`urban.rs:30-70`). | Classical columned entry portico, ribbed copper/white observatory dome w/ shutter slit, exterior sundial plaza, interior star-projector centerpiece + overhead brass orrery rings around interactive `PlanetOrb`s. | Bowl swinging planets & swipe Space Helmet gear; dome gallery + projector booth vent; **Hoard** beside control console. |
| 18 | **City Art Museum** (`CityArtMuseum`) | Urban | P2 | Flat lintel window, icy blue washout, plain cylinders, **unimplemented `LeftWall` vent + wrong-axis `Canvas` offset** (`urban.rs:71-180`), box busts, clipping rope bars, solid cyan vitrines (`02`). | Semicircular vaulted arch window w/ keystone & muntins, warm cream veined marble floor + `ReflectionProbe` + track spotlights, fluted classical columns, symmetrical L/R balustrade galleries, exterior portico, sculpted `MarbleBust`s, sagging catenary `VelvetStanchion` ropes, hollow 4-pane `GlassCase` vitrines, framed illustrated oil paintings, benches, potted ficus. | Golden Ladle topple of sculpted marble busts facing Fountain → Bridge → Dome vista; **fixed** `LeftWall` ferret vent + upper balustrade mezzanine; **Hoard** on second-floor gallery. |
| 19 | **Fountain Square** (`FountainSquare`) | Urban | P2 | Bare flat marble slab + single cylinder rim + cone geyser (`urban.rs:181-212`); `-12.6°` off Museum arch axis. | Centered in Museum arch vista; 3-tier scalloped marble fountain w/ arcing animated water jets, radial cobblestone paving, benches, cafe tables/umbrellas, wrought-iron lamps, flanking promenade trees. | Ride the plaza fountain geyser launch above tourists; under-plaza utility curb drain; **Hoard** behind north colonnade planter. |
| 20 | **Historic Clock Tower Plaza** (`ClockTowerPlaza`) | Urban | P4 | Brick box + cone spire, 4 blank cream squares, spinning bar (`urban.rs:213-274`). | Quoined stone corners, arched belfry openings, **circular gilded clock faces w/ Roman numerals & hands**, visible hanging brass bell + spoked gears, pitched dormer cap, plaza benches/lamps. | Ring the giant belfry bell shockwave scattering plaza NPCs; interior stair/rope climb + vent; **Hoard** inside belfry gallery. |
| 21 | **Waterfront Promenade & Seafood Market** (`SeafoodMarket`) | Urban | P1/P4 | **`504 m` inland from main bay channel edge**; flat pier, plain box hall, oval `FloppyFish` (`urban.rs:275-299`, `props.rs:224-227`). | Relocated onto reshaped harbor basin; timber pilings, rope bollards, colorful striped dockside stalls w/ chalkboards & ice troughs, hanging buoys/string lights, crane arm, moored trawler boats, sculpted `FloppyFish` meshes. | Tip stacked seafood crates for a fish avalanche down the promenade; pier cold-storage room + floor vent; **Hoard** beside fish hall crates. |
| 22 | **Boardwalk Marina** (`BoardwalkMarina`) | Urban | P1/P4 | **`232 m` inland from main bay channel edge**; bare deck + 3 empty finger slips (`urban.rs:300-335`). | Relocated onto reshaped harbor boardwalk; pilings, cleats, life rings, cable rails, lantern posts, nautical pennants, ramp gangways, gabled harbor office + deck, **moored bobbing sailboats/yachts/rowboats**. | Raid harbor office & springboard launch over moored yachts; harbor office + dockside culvert vent; **Hoard** behind harbor office deck. |
| 23 | **Aquarium & Marine Center** (`Aquarium`) | Urban | P1/P4 | **`91.7 m` inland from main bay channel edge**; plain pastel box + solid cyan block (`urban.rs:336-378`). | Relocated onto bayfront promontory; wave-curved glass atrium roof, porthole facades, coral signage, hollow steel-framed showcase tank w/ kelp/coral/rocks/caustics/animated swimming fish, walk-through acrylic arch, flanged red burst valve & pipes, `ReflectionProbe`. | Burst showcase tank valve for indoor flood/fish splash chaos; filter pump room vent loop; **Hoard** behind filter gallery. |
| 24 | **Coastal Lighthouse & Maritime Museum** (`CoastalLighthouse`) | Megalopolis | P4 | Striped cylinder + **opaque yellow spinning `BoxMesh` beam (`:46`)**, awkward external ramps, plain museum (`megalopolis.rs:30-77`). | Tapered rocky cape base, glass Fresnel lantern cage + red cupola/finial + railed gallery, **translucent volumetric `light_cone.gdshader`**, neat wrapped/spiral stair, gabled maritime museum w/ ship-in-case displays & detailed `ModelShip` (`props.rs:252-255`). | Lantern vent shortcut to trigger foghorn/beacon blast sinking model/bay ships; lighthouse interior + museum gallery; **Hoard** inside lantern deck. |
| 25 | **Observation Dome** (`ObservationDome`) | Megalopolis | P2/P4 | Smooth `alpha=0.44` sphere occluded by `SkylineSpire*` (`+29°` off Museum axis), rail-less skywalk, box telescope (`megalopolis.rs:78-135`). | Prominent **geodesic steel truss lattice + ring beams** over tinted glass (active & `streamer.rs` distant silhouette!), classical columned podium drum, railed skywalk w/ binoculars/benches, detailed refractor telescope tube/mount, `ReflectionProbe`. | Zip through dome vents & spin the giant refractor telescope; under-podium mechanical ring + skywalk; **Hoard** on telescope gantry. |
| 26 | **Historic Fort & Coastal Overlook** (`HistoricFort`) | Megalopolis | P4 | **Only 3 orthogonal walls (missing `-X` wall & not star-shaped!)** (`megalopolis.rs:136-175`); simple box cannons. | True **5-point star bastion polygon** on eastern headland, sloped glacis ramparts, crenellations/merlons, cannon embrasures, corner sentry turrets, arched brick casemates, flagpoles, dry moat rim; spoked wheeled `build_cannon` w/ trunnions & cannonball pyramids. | Fire coastal cannons across the bay toward boats & skyline; arched casemate tunnels + magazine vent; **Hoard** inside bastion powder room. |
| 27 | **Carnival Pier** (`CarnivalPier`) | Megalopolis | P1/P4 | **`162.8 m` inland from main bay channel edge**; single-rim Ferris wheel (**gondolas flip upside-down!**), plain deck, **missing Dunk Tank** (`megalopolis.rs:176-249`, `landmarks.rs:511`). | Relocated onto projecting harbor pier w/ pilings; **twin-rim cross-braced Ferris wheel** w/ warm marquee bulbs & **counter-rotating upright hinged gondolas**, braced A-frame towers, boarding deck, neon entrance arch, overhead festoon lights, midway stalls, carousel canopy, **interactive Dunk Tank gag**. | Bounce near Ferris Wheel & trigger Dunk Tank splash gag launching carnival NPCs; ticket booth + under-pier service vent; **Hoard** behind prize booth. |
