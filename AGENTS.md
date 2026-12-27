# Project Rules

Always-loaded operating contract for **Frizzy Foe** (Godot 4.8 Forward+ + Jolt Physics + Rust `gdext` 3D ferret ragdoll mayhem sandbox across a 4.0 × 2.2 km master island). Keep every change *modular*, *canonical*, *data-driven*, and *tight*.

Live config (`Cargo.toml`, `rust/Cargo.toml`, `.cargo/config.toml`, `godot/project.godot`, `godot/frizzy_foe.gdextension`) and source files are the source of truth wherever prose docs drift.

## Cross-Game Consistency & Canonical Implementations

Apply every change **across the board** — main island, physics test gyms, sandboxes, minigames, UI overlays, and shared Rust/Godot systems — and route similar behaviors through a single **canonical** implementation. Isolate a change or method only when the user explicitly requests isolation.

- **Consolidate similar methods**: Route shared or similar behavior through the same canonical method or a direct extension of it (via parameters, config, or extending the canonical owner), rather than adding a parallel class or duplicate method.
- **Replace in place**: When a better implementation supersedes an existing method, replace the canonical method directly so every consumer receives the upgrade instead of keeping both old and new versions.
- **Unify gyms and main island**: When a physics gym, sandbox scene, or new toy/ability adds or improves behavior for an existing system (e.g., ragdoll impulses, bite/grab joints, NPC panic, destructible props, vehicles, buoyancy), implement or extend it on the canonical owner and consume it from every affected scene.

### Example

```text
// A = ragdoll impulse handler in main island (canonical)
// B = ragdoll impulse handler in physics gym #
// C = improved ragdoll impulse extending main island behavior

// Wrong
class A -> do Task1
class B -> do Task2
class C -> do Task3
class C -> do better method than Task1

// Right
class A -> do better method than Task1 (replaces Task1)
class A -> do Task2 (same method or extension of it on A)
class A -> do Task3 (same method or extension of it on A)
// Main island and physics gym # both use A.
```

## Architecture & File Organization

Keep every piece of code **logically organized and separated into files according to its purpose**.

- **One purpose per file**: Every `.rs`, `.gd`, `.tscn`, and `.gdshader` file owns a single cohesive responsibility declared in its top doc comment (`//!` or `##`). Name files after their domain purpose rather than catch-all buckets (`utils.rs`, `helpers.gd`, `misc.rs`).
- **Thin entry points & orchestrators**: Keep `rust/src/lib.rs` strictly as the GDExtension entry point (`#[gdextension]`) and top-level module registry, and keep top-level scene/game orchestrators (such as `godot/scenes/main.tscn` and the root `FrizzyFoeGame` node) thin wrappers that compose domain subsystems rather than holding subsystem logic.
- **Split early before monoliths form**: As soon as a file owns multiple separable concerns (for example, input + locomotion + ragdoll + camera, or chunk streaming + landmark placement + interior generation), promote it into a directory module (`<domain>/mod.rs` with focused sibling files) or split child scenes/scripts in Godot.
- **Separate pure Rust logic from the Godot bridge**: Place Godot-independent logic (math, spatial indexing, interior generation, scoring/combo rules, AI state machines, config parsing/validation) in pure Rust modules — or pure workspace crates under `crates/` as the codebase grows — so core logic tests directly under `cargo test`. Keep `#[derive(GodotClass)]` files thin wrappers that marshal Godot nodes, signals, and Jolt physics to and from pure logic.
- **One home per domain**: Respect clear directory boundaries (`godot/` is Godot's `res://` root; Cargo lives at the repository root):
  - `rust/src/` — thin `lib.rs` entry/registry plus domain directories organized by purpose (e.g., `game/`, `player/`, `world/` with `world/builders/`, and additional domain folders like `npc/`, `props/`, `physics/`, `ui/`, `config/` as needed).
  - `godot/scenes/` — `main.tscn` plus reusable scenes grouped by domain (`scenes/ferret/`, `scenes/world/`, `scenes/props/`, `scenes/npcs/`, `scenes/gyms/` for isolated physics test gyms).
  - `godot/scripts/` — GDScript organized by domain purpose, plus headless verification scripts (`scripts/tests/` or `scripts/test_*.gd`).
  - `godot/shaders/` — visual and compute shaders (`water.gdshader`, terrain, foliage, VFX).
  - `godot/ui/` — HUD, menus, overlays, and centralized theme/style tokens.
  - `godot/data/` & `godot/resources/` — tunable data tables and `.tres` resources loaded via `res://`.
  - `godot/assets/` — meshes, textures, audio, and fonts separated by asset type.
- **Short functions, flat control flow**: Keep functions focused and short. Flatten control flow with guard clauses, early returns, pattern matching or dispatch tables, and extracted helpers.

## Physics, World & Gameplay Invariants

- **Fixed-tick Jolt physics truth**: Execute all forces, impulses, joints, ragdoll transitions, and collision responses on Godot's fixed `60 Hz` Jolt Physics step (`physics_process`), keeping visual smoothing, camera interpolation, and VFX decoupled in `process`.
- **Authored outdoor map (procedural interiors only)**: Build and maintain the outdoor `4.0 × 2.2 km` island map (terrain, biomes, roads, landmarks, and exterior placement) as an authored, scene/data-driven world — do not procedurally generate the exterior map. Procedural generation is only permitted for building interiors; seed any interior generator (and other randomized systems) with explicit `rand` seeds so layouts and tests remain reproducible.
- **4.0 × 2.2 km island scale & streaming**: Design terrain, foliage, props, NPCs, water, and physics bodies for full-island scale using chunked streaming, LODs, physics activation/sleeping radii, and bounded object pools/caches.
- **Canonical physics & gameplay tuning**: Centralize collision layer/mask definitions, impulse/velocity clamps, ragdoll joint limits, and mayhem/scoring parameters in dedicated config files or canonical registry modules rather than scattering magic literals or raw bitmasks.

## Performance, Complexity & Algorithms

- **Hot-path discipline**: In `physics_process`, `process`, chunk streaming, crowd/NPC updates, physics queries, and rendering paths, keep zero unnecessary per-frame heap allocations, zero synchronous GPU readbacks, and zero full-island rebuilds. Reuse scratch buffers, batch/instance repeated geometry (`MultiMeshInstance3D`), and update global visual state via `RenderingServer.global_shader_parameter_set(...)` rather than per-material loops.
- **Prefer O(1) and low complexity**: Use spatial partitioning (chunk grids, spatial hashes, or Jolt's native physics space queries), flat/SoA data layouts, pool/generation indices, and incremental dirty-chunk updates.
- **Eliminate exponential & brute-force scaling**: Replace exponential, combinatorial, or O(N²) scans (such as all-pairs prop/NPC/ragdoll proximity checks or full-island terrain/prop rebuilds) with spatially indexed, incremental, memoized/DP, or explicitly bounded alternatives.
- **Look up established algorithms first**: Before inventing an ad-hoc algorithmic replacement (e.g., CDLOD terrain, active-ragdoll PD controllers, buoyancy, spatial hashing, crowd steering), search for established, literature-proven algorithms for that problem class (exact algorithm, complexity bounds, and edge cases).

## Clean Code, Zero Legacy & Data Integrity

- **Zero legacy shims or dual paths**: Delete superseded code cleanly when replacing in place. Keep no dead shims, parallel `*_v2` classes, commented-out code, or stale fallback branches.
- **No hardcoding or shortcuts**: Source shared constants from data files or canonical owner modules rather than magic numbers or duplicated literals. Fix root causes instead of adding special-case bypasses.
- **Fail loudly & keep FFI panic-free**: Validate boundaries, node/resource lookups, and config data; return typed `Result` errors in pure Rust and report Godot-side failures with `push_error`/`godot_error!`. Avoid masking corrupt or missing state with silent fallbacks, `let _ =`, or `unwrap_or_default()`, and never panic across the GDExtension FFI boundary (`unwrap()`/`expect()` on fallible runtime state inside `#[godot_api]` methods).

## Rendering, Shaders & UI

- **Headless / RenderingDevice guard**: Guard any `RenderingDevice` compute or GPU-only initialization behind `RenderingServer.get_rendering_device() != null` so `--headless` verification runs cleanly.
- **Shaders & globals**: Place shaders under `godot/shaders/` with explicit `render_mode` declarations and documented uniforms; drive world-wide visual parameters (wind, time-of-day, water state) through shared shader globals.
- **UI scaling & controls**: Build HUD and menus for clean `canvas_items` / `expand` scaling from the `1280×720` base viewport (`godot/project.godot`), centralize theme tokens in `godot/ui/`, and support keyboard and gamepad navigation alongside mouse input.

## Code Style

- **Rust (`edition = "2024"`)**: Start every module with `//!` stating its single purpose and invariants (units, Godot-free vs GDExtension bridge), and document public items with `///`. Use `snake_case` functions/variables, `CamelCase` types, unit-suffixed `SCREAMING_SNAKE_CASE` constants (`_M`, `_MPS`, `_N`, `_KG`, `_SECS`, `_MS`, `_DEG`, `_RAD`, `_HZ`), and explicit named imports (scope `godot::prelude::*` only to GDExtension bridge modules when engine extension traits are needed).
- **GDScript**: Use tab indentation, top `##` contract comments stating file purpose, `class_name` for reusable scripts, `const ... := preload("res://...")` for static scene/script loads, static typing on vars/params/returns/arrays, leading `_` for private members, unit-suffixed `SCREAMING_SNAKE_CASE` constants, and `push_error`/`push_warning` for diagnostics.

## Testing & Build Gotchas

- **Real tests only**: Test real behavior and invariants (pure Rust unit/integration tests via `cargo test`, plus headless Godot scene/physics checks). Never write tautological tests, weaken assertions, or ignore/skip tests to turn a run green.
- **Headless Godot test convention**: Collect assertion failures in headless `SceneTree` check scripts (`godot/scripts/test_*.gd`) and exit `0` only when zero failures occur (otherwise `1`).
- **Non-obvious build & runtime gotchas**:
  - **Cargo target directory**: `.cargo/config.toml` outputs to `godot/.cargo-target/` (not `target/`), matching `res://.cargo-target/<profile>/libfrizzy_foe.so` in `godot/frizzy_foe.gdextension`.
  - **Godot project root**: `project.godot` lives in `godot/`, not the repo root. Run Godot with `--path "$ROOT_DIR/godot"` or launch via `./run_game.sh` (binary defaults to `/home/moony/Downloads/Godot_v4.8-stable_linux.x86_64`, overridable via `GODOT_BIN`).
  - **Space in directory path**: The workspace folder (`frizzy foe`) contains a space; always quote shell path variables (`"$ROOT_DIR"`, `"godot/..."`).
  - **Godot / gdext API split**: `godot/project.godot` targets `4.8` / `Forward Plus` with `Jolt Physics`, while `rust/Cargo.toml` pins `godot` `0.5.6` with `api-4-7` (`godot/frizzy_foe.gdextension` `compatibility_minimum = 4.7`).
  - **Dev profile & crate types**: Workspace `Cargo.toml` compiles dev builds with `opt-level = 1` (`2` for deps), and `rust/Cargo.toml` uses `crate-type = ["cdylib", "rlib"]` so `cargo test` links Rust tests while Godot loads the `cdylib`.
  - **Headless Forward+ caveat**: Running Godot with `--headless` skips Forward+ GPU rendering and compute (`RenderingServer.get_rendering_device()` is `null`). Inspect stdout and report any skipped GPU/visual coverage instead of claiming full visual verification.

## Before Finishing

Verify every item that applies (unless the user explicitly requested isolation):

- [ ] Every affected scene, physics gym, and system uses the updated canonical implementation; no duplicate, superseded, parallel `*_v2`, dead-shim, or fallback path remains.
- [ ] All code is cleanly separated into single-purpose files in the right layer (`rust/src/lib.rs` remains a thin entry/registry; pure logic is separated from thin `GodotClass` bridge wrappers; Godot scenes, scripts, shaders, UI, data, and assets sit in their canonical directories).
- [ ] Functions are short and flat, with no magic numbers, hardcoded collision bitmasks, GDExtension FFI panics, or silent error swallowing.
- [ ] Hot paths keep low complexity (O(1)/spatial indexing/incremental updates), zero unnecessary per-frame allocs, zero sync GPU readbacks, and zero full-island rebuilds; any replacement for super-linear growth was verified against established algorithms.
- [ ] Fixed `60 Hz` Jolt physics discipline, authored outdoor map invariant (procedural generation confined to building interiors with explicit RNG seeds), and `4.0 × 2.2 km` island streaming/LOD/pooling constraints hold.
- [ ] Rust (`edition = "2024"`) and GDScript style conventions (doc comments, unit-suffixed constants, static typing, explicit imports) and rendering/UI guards hold across touched files.
- [ ] Relevant verification ran and passed (`cargo test`, `cargo build`, and headless Godot checks when scenes, scripts, shaders, or GDExtension bindings changed), with stdout inspected for errors, warnings, or skipped headless GPU paths.
