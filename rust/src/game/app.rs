//! Root `FrizzyFoeGame` GDExtension node orchestrating world streaming, ferret physics, props, NPCs, vehicles, audio, and HUD.

use crate::debug::{
    BenchCameraPose, BottleneckReport, DebugOverlay, DebugOverlayMode, FrameSample,
    PerfBenchRunner, PerfBudgets, PerfCollector, PerfHistory, RingHistory, SubsystemTimings,
    WorldCounts, bytes_to_mib, classify_bottleneck,
};
use crate::game::{AudioBank, ChaosManager, HudController, SfxKind};
use crate::physics::{NpcWorld, PropWorld, VehicleWorld};
use crate::player::gear::GearKind;
use crate::player::{FerretAgent, OrbitCamera};
use crate::world::builders::GagKind;
use crate::world::materials::MaterialKey;
use crate::world::{self, IslandMap, LANDMARKS, LandmarkId, MaterialPalette, MeshCache, WorldStreamer};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::input::MouseMode;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::reflection_probe::{AmbientMode, UpdateMode as ProbeUpdateMode};
use godot::classes::viewport::DebugDraw;
use godot::classes::{
    ArrayMesh, Camera3D, Input, InputEvent, InputEventKey, InputEventMouseButton,
    InputEventMouseMotion, Material, Mesh, MeshInstance3D, MultiMesh, MultiMeshInstance3D, Node,
    Node3D, OmniLight3D, Os, ReflectionProbe, RenderingServer,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;
use std::fmt::{Arguments, Write as _};
use std::sync::Arc;
use std::time::Instant;

const MS_PER_SEC_F32: f32 = 1000.0;
const SMOKE_HISTORY_CAP: usize = 256;
const LANDMARK_DISCOVER_RADIUS_M: f32 = 58.0;
const LANDMARK_DISCOVER_RADIUS_SQ_M: f32 = LANDMARK_DISCOVER_RADIUS_M * LANDMARK_DISCOVER_RADIUS_M;
/// Number of `process()` ticks to keep the startup shader prewarm cluster alive (`>= 5` rendered frames)
/// so the real landing scene's directional shadow pass and interior probe/light settle before recording.
const PREWARM_PROCESS_TICKS: u32 = 6;
const PREWARM_CLUSTER_SCALE: f32 = 0.004;
const PREWARM_FORWARD_DIST_M: f32 = 1.2;
const PREWARM_GRID_COLS: usize = 10;
const PREWARM_GRID_STEP_LOCAL: f32 = 1.2;
const PREWARM_PROBE_WORLD_SIZE_M: f32 = 4.0;
const PREWARM_OMNI_RANGE_M: f32 = 5.0;
const PREWARM_OMNI_ENERGY: f32 = 0.01;
const PREWARM_CAM_OFFSET: [f32; 3] = [-4.5, 3.6, 23.0];
const INITIAL_TIME_OF_DAY: f32 = 0.35;
const INITIAL_WIND_STRENGTH: f32 = 0.55;
const WIND_STRENGTH_SWAY_AMP: f32 = 0.14;
const WIND_STRENGTH_SWAY_FREQ: f64 = 0.37;
const WIND_DIR_DRIFT_FREQ: f64 = 0.05;
const INITIAL_CLOUD_SPEED: f32 = 1.0;
const INITIAL_WIND_DIR_X: f32 = 0.85;
const INITIAL_WIND_DIR_Y: f32 = 0.52;
const DEBUG_DRAW_CYCLE: [(DebugDraw, &str); 4] = [
    (DebugDraw::DISABLED, "Disabled"),
    (DebugDraw::WIREFRAME, "Wireframe"),
    (DebugDraw::OVERDRAW, "Overdraw"),
    (DebugDraw::LIGHTING, "Lighting"),
];

struct ShaderGlobalNames {
    time_of_day: StringName,
    wind_strength: StringName,
    cloud_speed: StringName,
    wind_dir: StringName,
}

impl ShaderGlobalNames {
    fn new() -> Self {
        Self {
            time_of_day: StringName::from("g_time_of_day"),
            wind_strength: StringName::from("g_wind_strength"),
            cloud_speed: StringName::from("g_cloud_speed"),
            wind_dir: StringName::from("g_wind_dir"),
        }
    }
}

struct GameState {
    map: Arc<IslandMap>,
    mats: MaterialPalette,
    mesh_cache: MeshCache,
    shader_globals: ShaderGlobalNames,
    audio: AudioBank,
    chaos: ChaosManager,
    streamer: WorldStreamer,
    ferret: FerretAgent,
    camera: OrbitCamera,
    props: PropWorld,
    npcs: NpcWorld,
    vehicles: VehicleWorld,
    hud: HudController,
    debug_overlay: DebugOverlay,
    perf_collector: PerfCollector,
    perf_budgets: PerfBudgets,
    perf_history: PerfHistory,
    last_timings: SubsystemTimings,
    last_hud_render_ms: f32,
    last_sample: Option<FrameSample>,
    last_report: BottleneckReport,
    last_render_delta_secs: f32,
    frame_index: u64,
    elapsed_secs: f64,
    world_secs: f64,
    debug_draw_idx: usize,
    prev_keys: [bool; 16],
    nearest_landmark: LandmarkId,
    prompt_buf: String,
    has_prompt: bool,
    prewarm_node: Option<Gd<Node3D>>,
    prewarm_frames: u32,
    prewarm_done: bool,
    smoke_mode: bool,
    smoke_frame: u32,
    smoke_physics_history: RingHistory<SMOKE_HISTORY_CAP>,
    smoke_worst_stream_ms: f32,
    bench_runner: Option<PerfBenchRunner>,
    bench_finished: bool,
    capture_dir: Option<String>,
    capture_frame: u32,
    capture_shot: usize,
    pending_teleport: Option<LandmarkId>,
}

fn write_fmt(buf: &mut String, args: Arguments<'_>) {
    if buf.write_fmt(args).is_err() {
        debug_assert!(false, "formatting into an in-memory String cannot fail");
    }
}

const TRACKED_KEYS: [Key; 16] = [
    Key::SPACE,      // 0
    Key::E,          // 1
    Key::F,          // 2
    Key::G,          // 3
    Key::Q,          // 4
    Key::R,          // 5
    Key::M,          // 6
    Key::ESCAPE,     // 7
    Key::KEY_1,      // 8
    Key::KEY_2,      // 9
    Key::KEY_3,      // 10
    Key::KEY_4,      // 11
    Key::KEY_5,      // 12
    Key::KEY_6,      // 13
    Key::KEY_7,      // 14
    Key::TAB,        // 15
];

#[derive(GodotClass)]
#[class(base = Node3D)]
pub struct FrizzyFoeGame {
    base: Base<Node3D>,
    state: Option<GameState>,
}

#[godot_api]
impl INode3D for FrizzyFoeGame {
    fn init(base: Base<Node3D>) -> Self {
        Self { base, state: None }
    }

    fn ready(&mut self) {
        let args = Os::singleton().get_cmdline_user_args();
        let mut smoke_mode = false;
        let mut capture_dir: Option<String> = None;
        let mut bench_dir: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            let a = args.get(i).map(|s| s.to_string()).unwrap_or_default();
            if a == "--smoke-test" {
                smoke_mode = true;
            } else if a == "--capture-shots" {
                if let Some(d) = args.get(i + 1) {
                    capture_dir = Some(d.to_string());
                    i += 1;
                }
            } else if a == "--perf-bench" {
                if let Some(d) = args.get(i + 1) {
                    bench_dir = Some(d.to_string());
                    i += 1;
                }
            }
            i += 1;
        }

        let map = Arc::new(IslandMap::new());
        let mats = MaterialPalette::new(&map);
        let mesh_cache = MeshCache::new();
        let shader_globals = ShaderGlobalNames::new();
        Self::apply_initial_shader_globals(&shader_globals);

        let mut root_n3d = self.to_gd().upcast::<Node3D>();
        let mut root_node = self.to_gd().upcast::<Node>();

        let mut audio = AudioBank::new(&mut root_node);
        let mut chaos = ChaosManager::new();
        let mut streamer = WorldStreamer::new(&mut root_n3d, Arc::clone(&map), &mats, &mesh_cache);
        let mut props = PropWorld::new(&mut root_n3d);
        let mut npcs = NpcWorld::new(&mut root_n3d, &mats, &mesh_cache);
        let vehicles = VehicleWorld::new(&mut root_n3d, &map, &mats);

        // Start right at the joyful Apple Orchard & Farm Market (Concept Art #4!)
        let start_lm = LandmarkId::AppleOrchardMarket;
        let start_spec = start_lm.spec();
        let start_ground = map.height(start_spec.x, start_spec.z);
        let start_pos = Vector3::new(
            start_spec.x + start_spec.spawn_offset[0],
            start_ground + 0.85,
            start_spec.z + start_spec.spawn_offset[2],
        );

        let ferret = FerretAgent::new(
            &mut root_n3d,
            start_pos,
            start_spec.yaw + std::f32::consts::PI,
            &mats,
            &mesh_cache,
        );
        let camera = OrbitCamera::new(&mut root_n3d, start_pos, start_spec.yaw + 0.35);
        let hud = match HudController::new(&mut root_node, &map) {
            Ok(h) => h,
            Err(err) => {
                godot_error!("Frizzy Foe failed to initialize HUD: {err}");
                streamer.shutdown();
                npcs.shutdown();
                return;
            }
        };
        let debug_overlay = DebugOverlay::new(&mut root_node);
        let perf_collector = PerfCollector::new();
        let perf_budgets = PerfBudgets::default();
        let perf_history = PerfHistory::new();
        let bench_runner = bench_dir.map(|dir| PerfBenchRunner::new(dir, perf_budgets));

        // Synchronously build the landing chunk + nearby hero landmarks; queue surrounding ring async.
        let ev = streamer.update(&mats, &mesh_cache, start_pos, true, |id, origin| {
            world::builders::build_landmark(id, origin, &mats, &mesh_cache)
        });
        for out in ev.activated {
            props.spawn_batch(&out.props, out.gags, out.hoard_den, out.spinners, &mats, &mesh_cache);
            npcs.spawn_batch(&out.npcs);
        }
        chaos.visit_landmark(start_lm);
        if !smoke_mode && capture_dir.is_none() && bench_runner.is_none() {
            audio.play(SfxKind::LandmarkFanfare, 0.0, -6.0);
        }

        // Guard startup shader pre-warmer behind live RenderingDevice so --headless stays clean.
        let mut camera = camera;
        let (prewarm_node, prewarm_done) = if perf_collector.has_rendering_device() {
            // Aim camera at the landing orchard right away so real terrain/shadow passes warm during prewarm.
            camera.camera.set_global_position(
                start_pos + Vector3::new(PREWARM_CAM_OFFSET[0], PREWARM_CAM_OFFSET[1], PREWARM_CAM_OFFSET[2]),
            );
            camera.camera.look_at(start_pos + Vector3::new(0.0, 1.5, 0.0));
            let mut node = Self::spawn_shader_prewarm_cluster(&mut root_n3d, &mats, &mesh_cache);
            Self::position_prewarm_in_front_of_camera(&mut node, &camera.camera);
            (Some(node), false)
        } else {
            (None, true)
        };

        godot_print!(
            "Frizzy Foe ready! Chunks={} Landmarks={} Props={} Npcs={} GpuTelemetry={} PrewarmActive={}",
            streamer.loaded_chunk_count(),
            streamer.loaded_landmark_count(),
            props.props.len(),
            npcs.npcs.len(),
            perf_collector.has_rendering_device(),
            !prewarm_done
        );

        self.state = Some(GameState {
            map,
            mats,
            mesh_cache,
            shader_globals,
            audio,
            chaos,
            streamer,
            ferret,
            camera,
            props,
            npcs,
            vehicles,
            hud,
            debug_overlay,
            perf_collector,
            perf_budgets,
            perf_history,
            last_timings: SubsystemTimings::default(),
            last_hud_render_ms: 0.0,
            last_sample: None,
            last_report: BottleneckReport::BALANCED,
            last_render_delta_secs: 0.0,
            frame_index: 0,
            elapsed_secs: 0.0,
            world_secs: 0.0,
            debug_draw_idx: 0,
            prev_keys: [false; 16],
            nearest_landmark: start_lm,
            prompt_buf: String::with_capacity(96),
            has_prompt: false,
            prewarm_node,
            prewarm_frames: 0,
            prewarm_done,
            smoke_mode,
            smoke_frame: 0,
            smoke_physics_history: RingHistory::new(),
            smoke_worst_stream_ms: 0.0,
            bench_runner,
            bench_finished: false,
            capture_dir,
            capture_frame: 0,
            capture_shot: 0,
            pending_teleport: None,
        });
    }

    fn exit_tree(&mut self) {
        if let Some(st) = &mut self.state {
            if let Some(mut node) = st.prewarm_node.take() {
                node.queue_free();
            }
            st.streamer.shutdown();
            st.npcs.shutdown();
        }
        self.state = None;
    }

    fn input(&mut self, event: Gd<InputEvent>) {
        let mut viewport = self.to_gd().get_viewport();
        let Some(st) = &mut self.state else { return };
        if st.smoke_mode || st.capture_dir.is_some() || st.bench_runner.is_some() {
            return;
        }

        if let Ok(mm) = event.clone().try_cast::<InputEventMouseMotion>() {
            if !st.hud.map_visible && Input::singleton().get_mouse_mode() == MouseMode::CAPTURED {
                st.camera.add_mouse_look(mm.get_relative());
            }
        } else if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
            if mb.is_pressed() {
                match mb.get_button_index() {
                    MouseButton::WHEEL_UP => st.camera.add_zoom(-0.8),
                    MouseButton::WHEEL_DOWN => st.camera.add_zoom(0.8),
                    MouseButton::RIGHT => {
                        Self::trigger_attack(st);
                    }
                    MouseButton::LEFT => {
                        if !st.hud.map_visible {
                            Input::singleton().set_mouse_mode(MouseMode::CAPTURED);
                            Self::trigger_interact(st);
                        }
                    }
                    _ => {}
                }
            }
        } else if let Ok(ke) = event.try_cast::<InputEventKey>() {
            if ke.is_pressed() && !ke.is_echo() {
                match ke.get_keycode() {
                    Key::F3 => {
                        let mode = st.debug_overlay.cycle_mode();
                        if mode != DebugOverlayMode::Off {
                            if let Some(sample) = &st.last_sample {
                                let (_, draw_label) = DEBUG_DRAW_CYCLE[st.debug_draw_idx];
                                st.debug_overlay.force_refresh(
                                    sample,
                                    &st.perf_history,
                                    &st.last_report,
                                    draw_label,
                                );
                            }
                        }
                    }
                    Key::F4 => {
                        st.debug_draw_idx = (st.debug_draw_idx + 1) % DEBUG_DRAW_CYCLE.len();
                        let (draw_mode, draw_label) = DEBUG_DRAW_CYCLE[st.debug_draw_idx];
                        if let Some(vp) = &mut viewport {
                            vp.set_debug_draw(draw_mode);
                        }
                        if st.debug_overlay.mode() != DebugOverlayMode::Off {
                            if let Some(sample) = &st.last_sample {
                                st.debug_overlay.force_refresh(
                                    sample,
                                    &st.perf_history,
                                    &st.last_report,
                                    draw_label,
                                );
                            }
                        }
                    }
                    Key::ESCAPE => {
                        if st.hud.map_visible {
                            st.hud.set_map_visible(false);
                        } else {
                            let cur = Input::singleton().get_mouse_mode();
                            Input::singleton().set_mouse_mode(if cur == MouseMode::CAPTURED {
                                MouseMode::VISIBLE
                            } else {
                                MouseMode::CAPTURED
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn process(&mut self, delta: f64) {
        let proc_start = Instant::now();
        let viewport_rid = self.to_gd().get_viewport().map(|vp| vp.get_viewport_rid());
        let Some(st) = &mut self.state else { return };
        let dt_secs = delta.clamp(0.0001, 0.25);
        st.last_render_delta_secs = dt_secs as f32;
        st.world_secs += dt_secs;

        Self::update_dynamic_shader_globals(&st.shader_globals, st.world_secs);

        if !st.prewarm_done {
            Self::step_shader_prewarm(st, viewport_rid, dt_secs as f32);
            st.last_timings.process_ms = proc_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
            return;
        }

        // Throttled 12 Hz dirty-checked HUD refresh decoupled from 60 Hz physics.
        let hud_t0 = Instant::now();
        let fpos = st.ferret.pos();
        let district = st.map.district_at(fpos.x, fpos.z);
        let prompt = if st.has_prompt {
            Some(st.prompt_buf.as_str())
        } else {
            None
        };
        st.hud.update(
            &st.chaos,
            &st.ferret.gear,
            district,
            st.nearest_landmark,
            fpos,
            prompt,
            dt_secs as f32,
        );
        st.last_hud_render_ms = hud_t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        if !st.smoke_mode && st.bench_runner.is_none() {
            let sample = Self::collect_telemetry(st, viewport_rid, dt_secs as f32, dt_secs);
            let (_, draw_label) = DEBUG_DRAW_CYCLE[st.debug_draw_idx];
            st.debug_overlay
                .update(&sample, &st.perf_history, &st.last_report, draw_label, dt_secs);
            st.last_sample = Some(sample);
        }

        st.last_timings.process_ms = proc_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
    }

    fn physics_process(&mut self, delta: f64) {
        let dt = delta.clamp(0.001, 0.05) as f32;
        let host = self.to_gd().upcast::<Node3D>();
        let viewport_rid = host.get_viewport().map(|vp| vp.get_viewport_rid());
        let Some(st) = &mut self.state else { return };

        if st.smoke_mode {
            Self::step_smoke_test(st, dt, &host, viewport_rid);
            return;
        }
        if st.bench_runner.is_some() {
            Self::step_perf_bench(st, dt, &host, viewport_rid);
            return;
        }
        if st.capture_dir.is_some() {
            Self::step_capture_shots(st, dt, &host);
            return;
        }

        // Edge-triggered key polling
        let inp = Input::singleton();
        let mut cur_keys = [false; 16];
        let mut just_pressed = [false; 16];
        for (i, &k) in TRACKED_KEYS.iter().enumerate() {
            cur_keys[i] = inp.is_key_pressed(k);
            just_pressed[i] = cur_keys[i] && !st.prev_keys[i];
        }
        st.prev_keys = cur_keys;

        // Toggle Master Map ([M]) or click a landmark button
        if just_pressed[6] {
            let show = !st.hud.map_visible;
            st.hud.set_map_visible(show);
            Input::singleton().set_mouse_mode(if show {
                MouseMode::VISIBLE
            } else {
                MouseMode::CAPTURED
            });
        }
        if let Some(clicked_lm) = st.hud.poll_map_click() {
            st.pending_teleport = Some(clicked_lm);
            st.hud.set_map_visible(false);
            Input::singleton().set_mouse_mode(MouseMode::CAPTURED);
        }
        if let Some(lm) = st.pending_teleport.take() {
            Self::teleport_to_landmark(st, lm);
        }

        // Gear hotkeys [1]-[7]
        for gi in 0..7 {
            if just_pressed[8 + gi] {
                if let Some(&gk) = GearKind::ALL.get(gi) {
                    st.ferret.gear.toggle(gk);
                    st.ferret.refresh_gear_visuals();
                    st.audio.play(SfxKind::Dook, 0.25, -8.0);
                }
            }
        }

        // Reset upright / respawn at current landmark ([R])
        if just_pressed[5] {
            Self::teleport_to_landmark(st, st.nearest_landmark);
        }

        // Ragdoll toggle ([Q])
        if just_pressed[4] {
            if st.ferret.is_ragdolled() {
                st.ferret.recover_from_ragdoll();
            } else {
                let fwd = st.ferret.forward();
                st.ferret.enter_ragdoll(fwd * 8.0 + Vector3::new(0.0, 5.5, 0.0));
                st.audio.play(SfxKind::NpcYelp, 0.35, -7.0);
                st.chaos.award_stunt("FLOP MODE!", 35, Some(st.nearest_landmark));
            }
        }

        // Interact / Bite / Ride / Trigger gag ([E])
        if just_pressed[1] {
            Self::trigger_interact(st);
        }
        // Ladle Smack / Headbutt / Throw ([F])
        if just_pressed[2] {
            Self::trigger_attack(st);
        }
        // Dook! War Dance ([G])
        if just_pressed[3] {
            Self::trigger_dook(st);
        }
        // Fast-travel to next landmark with [Tab] for quick exploration!
        if just_pressed[15] {
            let next_idx = (st.nearest_landmark as usize + 1) % LandmarkId::COUNT;
            if let Some(next_lm) = LandmarkId::from_index(next_idx) {
                Self::teleport_to_landmark(st, next_lm);
            }
        }

        // Gather movement input relative to camera
        let mut mx = 0.0_f32;
        let mut mz = 0.0_f32;
        if !st.hud.map_visible {
            if inp.is_key_pressed(Key::W) || inp.is_key_pressed(Key::UP) { mz += 1.0; }
            if inp.is_key_pressed(Key::S) || inp.is_key_pressed(Key::DOWN) { mz -= 1.0; }
            if inp.is_key_pressed(Key::D) || inp.is_key_pressed(Key::RIGHT) { mx += 1.0; }
            if inp.is_key_pressed(Key::A) || inp.is_key_pressed(Key::LEFT) { mx -= 1.0; }
        }
        let cam_fwd = st.camera.basis_forward_flat();
        let cam_right = st.camera.basis_right_flat();
        let mut move_world = cam_fwd * mz + cam_right * mx;
        if move_world.length_squared() > 1.0 {
            move_world = move_world.normalized();
        }
        let sprint = inp.is_key_pressed(Key::SHIFT);
        let crouch = inp.is_key_pressed(Key::C) || inp.is_key_pressed(Key::CTRL);
        let jump_just = just_pressed[0];
        let jump_held = cur_keys[0];

        if jump_just && st.ferret.is_ragdolled() {
            st.ferret.recover_from_ragdoll();
        } else if jump_just && st.ferret.mounted_vehicle_idx.is_none() {
            st.audio.play(SfxKind::Jump, 0.05, -8.0);
        }

        Self::step_simulation(st, dt, move_world, sprint, jump_just, jump_held, crouch, mz, mx, &host);
    }
}

impl FrizzyFoeGame {
    fn apply_initial_shader_globals(names: &ShaderGlobalNames) {
        let mut rs = RenderingServer::singleton();
        rs.global_shader_parameter_set(&names.time_of_day, &INITIAL_TIME_OF_DAY.to_variant());
        rs.global_shader_parameter_set(&names.wind_strength, &INITIAL_WIND_STRENGTH.to_variant());
        rs.global_shader_parameter_set(&names.cloud_speed, &INITIAL_CLOUD_SPEED.to_variant());
        rs.global_shader_parameter_set(
            &names.wind_dir,
            &Vector2::new(INITIAL_WIND_DIR_X, INITIAL_WIND_DIR_Y).to_variant(),
        );
    }

    fn update_dynamic_shader_globals(names: &ShaderGlobalNames, world_secs: f64) {
        let wind_strength =
            INITIAL_WIND_STRENGTH + WIND_STRENGTH_SWAY_AMP * (world_secs * WIND_STRENGTH_SWAY_FREQ).sin() as f32;
        let angle = (world_secs * WIND_DIR_DRIFT_FREQ) as f32;
        let (sa, ca) = angle.sin_cos();
        let wind_dir = Vector2::new(
            INITIAL_WIND_DIR_X * ca - INITIAL_WIND_DIR_Y * sa,
            INITIAL_WIND_DIR_X * sa + INITIAL_WIND_DIR_Y * ca,
        );
        let mut rs = RenderingServer::singleton();
        rs.global_shader_parameter_set(&names.wind_strength, &wind_strength.to_variant());
        rs.global_shader_parameter_set(&names.wind_dir, &wind_dir.to_variant());
    }

    fn prewarm_grid_pos(idx: usize) -> Vector3 {
        let col = (idx % PREWARM_GRID_COLS) as f32 - (PREWARM_GRID_COLS as f32 - 1.0) * 0.5;
        let row = (idx / PREWARM_GRID_COLS) as f32 - 4.5;
        Vector3::new(col * PREWARM_GRID_STEP_LOCAL, row * PREWARM_GRID_STEP_LOCAL, 0.0)
    }

    fn add_prewarm_mesh(
        parent: &mut Gd<Node3D>,
        mesh: &Gd<ArrayMesh>,
        mat: Gd<Material>,
        cast_shadow: bool,
        slot_idx: &mut usize,
    ) {
        let mut mi = MeshInstance3D::new_alloc();
        mi.set_mesh(&mesh.clone().upcast::<Mesh>());
        mi.set_material_override(&mat);
        mi.set_position(Self::prewarm_grid_pos(*slot_idx));
        *slot_idx += 1;
        if !cast_shadow {
            mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        }
        parent.add_child(&mi);
    }

    fn add_prewarm_multimesh(
        parent: &mut Gd<Node3D>,
        mesh: &Gd<ArrayMesh>,
        mat: Gd<Material>,
        cast_shadow: bool,
        use_colors: bool,
        use_custom_data: bool,
        slot_idx: &mut usize,
    ) {
        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        if use_colors {
            mm.set_use_colors(true);
        }
        if use_custom_data {
            mm.set_use_custom_data(true);
        }
        mm.set_mesh(&mesh.clone().upcast::<Mesh>());
        mm.set_instance_count(1);
        mm.set_instance_transform(0, Transform3D::IDENTITY);
        if use_colors {
            mm.set_instance_color(0, Color::WHITE);
        }
        if use_custom_data {
            mm.set_instance_custom_data(0, Color::from_rgba(1.0, 1.0, 1.0, 0.0));
        }

        let mut mmi = MultiMeshInstance3D::new_alloc();
        mmi.set_multimesh(&mm);
        mmi.set_material_override(&mat);
        mmi.set_position(Self::prewarm_grid_pos(*slot_idx));
        *slot_idx += 1;
        if !cast_shadow {
            mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        }
        parent.add_child(&mmi);
    }

    fn spawn_shader_prewarm_cluster(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> Gd<Node3D> {
        let mut cluster = Node3D::new_alloc();
        cluster.set_name("ShaderPrewarmCluster");
        cluster.set_scale(Vector3::splat(PREWARM_CLUSTER_SCALE));
        let mut slot_idx = 0usize;

        // Canonical ShaderMaterials (terrain covers both chunk shadow=ON and DistantIslandBase shadow=OFF).
        Self::add_prewarm_mesh(&mut cluster, &mesh_cache.box_unit, mats.terrain.clone().upcast(), true, &mut slot_idx);
        Self::add_prewarm_mesh(&mut cluster, &mesh_cache.box_unit, mats.terrain.clone().upcast(), false, &mut slot_idx);
        Self::add_prewarm_mesh(&mut cluster, &mesh_cache.box_unit, mats.water_ocean.clone().upcast(), false, &mut slot_idx);
        Self::add_prewarm_mesh(&mut cluster, &mesh_cache.box_unit, mats.water_river.clone().upcast(), false, &mut slot_idx);
        Self::add_prewarm_mesh(&mut cluster, &mesh_cache.box_unit, mats.water_waterfall.clone().upcast(), false, &mut slot_idx);
        Self::add_prewarm_mesh(&mut cluster, &mesh_cache.box_unit, mats.water_pool.clone().upcast(), false, &mut slot_idx);
        Self::add_prewarm_mesh(&mut cluster, &mesh_cache.tree_pine, mats.foliage_shader_mat.clone().upcast(), false, &mut slot_idx);

        // MultiMesh specializations matching terrain_chunk, rural orchard apples, and ferret particles.
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.tree_pine,
            mats.foliage_shader_mat.clone().upcast(),
            false,
            false,
            true,
            &mut slot_idx,
        );
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.particle_8x4,
            mats.particle_unshaded.clone().upcast(),
            false,
            true,
            false,
            &mut slot_idx,
        );
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.sub_house,
            mats.vertex_color_lit.clone().upcast(),
            true,
            false,
            false,
            &mut slot_idx,
        );
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.box_unit,
            mats.brick.clone().upcast(),
            true,
            false,
            false,
            &mut slot_idx,
        );
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.box_unit,
            mats.skyscraper_glass.clone().upcast(),
            true,
            false,
            false,
            &mut slot_idx,
        );
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.box_unit,
            mats.steel_dark.clone().upcast(),
            false,
            false,
            false,
            &mut slot_idx,
        );
        Self::add_prewarm_multimesh(
            &mut cluster,
            &mesh_cache.sphere_12x6,
            mats.apple_red.clone().upcast(),
            false,
            false,
            false,
            &mut slot_idx,
        );

        // Warm clustered Forward+ OmniLight3D + ReflectionProbe specializations (mirrors add_interior_lighting).
        let warm = Color::from_rgb(1.0, 0.92, 0.78);
        let mut probe = ReflectionProbe::new_alloc();
        probe.set_size(Vector3::splat(PREWARM_PROBE_WORLD_SIZE_M / PREWARM_CLUSTER_SCALE));
        probe.set_update_mode(ProbeUpdateMode::ONCE);
        probe.set_as_interior(true);
        probe.set_enable_box_projection(true);
        probe.set_ambient_mode(AmbientMode::COLOR);
        probe.set_ambient_color(warm);
        probe.set_ambient_color_energy(0.35);
        probe.set_intensity(0.85);
        probe.set_enable_shadows(false);
        cluster.add_child(&probe);

        let mut fill = OmniLight3D::new_alloc();
        fill.set_color(warm);
        fill.set_param(LightParam::ENERGY, PREWARM_OMNI_ENERGY);
        fill.set_param(LightParam::RANGE, PREWARM_OMNI_RANGE_M);
        fill.set_shadow(false);
        cluster.add_child(&fill);

        // Every canonical StandardMaterial3D in MaterialPalette (mirrors shadow flags used at runtime).
        for slot in 0..MaterialKey::COUNT {
            let Some(key) = MaterialKey::from_slot(slot) else {
                continue;
            };
            let cast_shadow = !matches!(
                key,
                MaterialKey::ParticleUnshaded
                    | MaterialKey::GlassCyan
                    | MaterialKey::GlassDome
                    | MaterialKey::SpaceGlass
                    | MaterialKey::SkyscraperGlass
                    | MaterialKey::HoardGlow
                    | MaterialKey::CrystalCyan
                    | MaterialKey::LampGlow
            );
            Self::add_prewarm_mesh(
                &mut cluster,
                &mesh_cache.box_unit,
                mats.material(key).clone().upcast(),
                cast_shadow,
                &mut slot_idx,
            );
        }

        parent.add_child(&cluster);
        cluster
    }

    fn position_prewarm_in_front_of_camera(node: &mut Gd<Node3D>, cam: &Gd<Camera3D>) {
        let tf = cam.get_global_transform();
        let fwd = -tf.basis.col_c();
        node.set_global_position(tf.origin + fwd * PREWARM_FORWARD_DIST_M);
    }

    fn step_shader_prewarm(st: &mut GameState, viewport_rid: Option<Rid>, dt_secs: f32) {
        if let Some(node) = &mut st.prewarm_node {
            Self::position_prewarm_in_front_of_camera(node, &st.camera.camera);
        }
        st.prewarm_frames = st.prewarm_frames.saturating_add(1);
        if st.prewarm_frames < PREWARM_PROCESS_TICKS {
            return;
        }
        if let Some(mut node) = st.prewarm_node.take() {
            node.queue_free();
        }
        st.prewarm_done = true;

        // Baseline compile counters AFTER prewarm so post-boot delta tracking measures 0 on steady state.
        st.perf_collector.reset_deltas();
        let world = Self::world_counts(st);
        let baseline = st.perf_collector.sample(
            viewport_rid,
            0,
            st.elapsed_secs,
            dt_secs,
            st.last_timings,
            world,
        );
        let boot_compiles = baseline.pipeline_compiles.total();
        if let Some(runner) = &mut st.bench_runner {
            runner.set_boot_shader_compiles(boot_compiles);
        }
        godot_print!(
            "Shader prewarm complete: ticks={} boot_compiles={}",
            st.prewarm_frames,
            boot_compiles
        );
    }

    fn world_counts(st: &GameState) -> WorldCounts {
        WorldCounts {
            chunks: st.streamer.loaded_chunk_count() as u32,
            landmarks: st.streamer.loaded_landmark_count() as u32,
            props: st.props.props.len() as u32,
            npcs: st.npcs.npcs.len() as u32,
            ragdolls: st.npcs.active_ragdoll_count() as u32 + u32::from(st.ferret.is_ragdolled()),
            particles: st.ferret.particle_count() as u32,
        }
    }

    fn collect_telemetry(
        st: &mut GameState,
        viewport_rid: Option<Rid>,
        frame_delta_secs: f32,
        dt_secs: f64,
    ) -> FrameSample {
        st.frame_index += 1;
        st.elapsed_secs += dt_secs;
        let world = Self::world_counts(st);
        let sample = st.perf_collector.sample(
            viewport_rid,
            st.frame_index,
            st.elapsed_secs,
            frame_delta_secs,
            st.last_timings,
            world,
        );
        st.perf_history.push_sample(&sample);
        st.last_report = classify_bottleneck(&sample, &st.perf_budgets);
        sample
    }

    fn step_simulation(
        st: &mut GameState,
        dt: f32,
        move_world: Vector3,
        sprint: bool,
        jump_just: bool,
        jump_held: bool,
        crouch: bool,
        throttle: f32,
        steer: f32,
        host: &Gd<Node3D>,
    ) {
        let total_start = Instant::now();
        let mut timings = SubsystemTimings {
            process_ms: st.last_timings.process_ms,
            ..SubsystemTimings::default()
        };

        // Step ferret movement / ragdoll
        let t0 = Instant::now();
        st.ferret.physics_step(dt, move_world, sprint, jump_just, jump_held, crouch);
        timings.ferret_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        // Step vehicles & seat rider if mounted
        let t0 = Instant::now();
        if let Some((rider_pos, rider_yaw)) = st.vehicles.update(dt, &st.map, st.ferret.mounted_vehicle_idx, throttle, steer) {
            st.ferret.body.set_global_position(rider_pos);
            st.ferret.yaw = rider_yaw;
        }
        timings.vehicles_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        let fpos = st.ferret.pos();

        // Keep grabbed prop tethered, check passive gags, and step physics props
        let t0 = Instant::now();
        if let Some(pidx) = st.ferret.grabbed_prop_idx {
            let anchor = fpos + st.ferret.forward() * 1.1 + Vector3::new(0.0, 0.55, 0.0);
            if let Some((lm, item_label)) = st.props.pull_grabbed_prop(pidx, anchor) {
                st.ferret.grabbed_prop_idx = None;
                st.chaos.record_hoard(lm, item_label);
                st.audio.play(SfxKind::HoardChime, 0.0, -3.0);
                st.ferret.spawn_burst(fpos + Vector3::new(0.0, 0.8, 0.0), 12, Color::from_rgb(1.0, 0.86, 0.22), 5.0, 0.14);
            }
        }

        // Check passive bounce/geyser triggers under the ferret!
        if !st.ferret.is_ragdolled() && st.ferret.mounted_vehicle_idx.is_none() {
            for g in &st.props.gags {
                if (fpos - g.pos).length_squared() <= g.radius * g.radius {
                    if matches!(g.kind, GagKind::Trampoline | GagKind::Geyser) && st.ferret.velocity.y < 10.0 {
                        st.ferret.velocity = g.dir * g.power + Vector3::new(0.0, g.power * 0.45, 0.0);
                        st.audio.play(
                            if g.kind == GagKind::Geyser { SfxKind::Splash } else { SfxKind::Jump },
                            0.12,
                            -4.0,
                        );
                        st.camera.add_shake(0.35);
                        st.chaos.award_stunt(g.label, 120, Some(g.landmark));
                        st.ferret.spawn_burst(fpos, 8, Color::from_rgb(0.68, 0.94, 1.0), 5.5, 0.16);
                        break;
                    }
                }
            }
        }

        // Step physics props & score impacts
        let impacts = st.props.update(dt);
        for ev in impacts {
            st.chaos.award_stunt(ev.stunt, ev.points, Some(ev.landmark));
            st.audio.play(
                if ev.is_glass { SfxKind::GlassShatter } else { SfxKind::WoodCrash },
                0.08,
                -7.0,
            );
            st.camera.add_shake(0.18);
        }
        timings.props_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        // Step NPCs
        let t0 = Instant::now();
        st.npcs.update(dt, fpos);
        timings.npcs_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        // Stream chunks & Hero Chaos Zones dynamically!
        let t0 = Instant::now();
        let sev = st.streamer.update(&st.mats, &st.mesh_cache, fpos, false, |id, origin| {
            world::builders::build_landmark(id, origin, &st.mats, &st.mesh_cache)
        });
        for dead in sev.deactivated {
            st.ferret.grabbed_prop_idx = None;
            st.props.despawn_landmark(dead);
            st.npcs.despawn_landmark(dead);
        }
        for out in sev.activated {
            st.props.spawn_batch(&out.props, out.gags, out.hoard_den, out.spinners, &st.mats, &st.mesh_cache);
            st.npcs.spawn_batch(&out.npcs);
        }
        timings.stream_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        // Update nearest landmark discovery & context prompt (squared distance, zero heap allocs).
        let hud_t0 = Instant::now();
        let mut best_lm = st.nearest_landmark;
        let mut best_d_sq = f32::MAX;
        for spec in LANDMARKS.iter() {
            let dx = fpos.x - spec.x;
            let dz = fpos.z - spec.z;
            let d_sq = dx * dx + dz * dz;
            if d_sq < best_d_sq {
                best_d_sq = d_sq;
                best_lm = spec.id;
            }
        }
        if best_d_sq < LANDMARK_DISCOVER_RADIUS_SQ_M {
            if st.chaos.visit_landmark(best_lm)
                && !st.smoke_mode
                && st.capture_dir.is_none()
                && st.bench_runner.is_none()
            {
                st.audio.play(SfxKind::LandmarkFanfare, 0.0, -5.0);
            }
        }
        st.nearest_landmark = best_lm;

        // Build contextual [E] prompt into reused scratch buffer (dirty-checked in HudController).
        st.prompt_buf.clear();
        if st.ferret.mounted_vehicle_idx.is_some() {
            st.prompt_buf.push_str("[E] Hop Off Vehicle");
            st.has_prompt = true;
        } else if st.ferret.grabbed_prop_idx.is_some() {
            st.prompt_buf
                .push_str("[E] Drop  |  [F] Yeet!  (Bring to Golden Hoard Den!)");
            st.has_prompt = true;
        } else if let Some((_, vlabel, _)) = st.vehicles.find_nearest(fpos, 5.2) {
            write_fmt(&mut st.prompt_buf, format_args!("[E] Ride {vlabel}"));
            st.has_prompt = true;
        } else if let Some(g) = st.props.gags.iter().find(|g| {
            let r = g.radius + 1.5;
            (fpos - g.pos).length_squared() <= r * r
                && matches!(
                    g.kind,
                    GagKind::Cannon
                        | GagKind::SonicAmp
                        | GagKind::FireAlarm
                        | GagKind::AquariumValve
                        | GagKind::BellShockwave
                )
        }) {
            write_fmt(&mut st.prompt_buf, format_args!("[E] Trigger: {}", g.label));
            st.has_prompt = true;
        } else if let Some((_, plabel, _)) = st.props.find_nearest_prop(fpos, 3.2) {
            write_fmt(&mut st.prompt_buf, format_args!("[E] Bite {plabel}"));
            st.has_prompt = true;
        } else {
            st.has_prompt = false;
        }

        st.chaos.update(dt);
        let hud_pre_camera_ms = hud_t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        let cam_t0 = Instant::now();
        st.camera.update(dt, fpos, host);
        timings.camera_ms = cam_t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;

        timings.hud_ms = hud_pre_camera_ms + st.last_hud_render_ms;
        timings.total_physics_ms = total_start.elapsed().as_secs_f32() * MS_PER_SEC_F32;
        st.last_timings = timings;
    }

    fn teleport_to_landmark(st: &mut GameState, lm: LandmarkId) {
        let spec = lm.spec();
        let gy = st.map.height(spec.x, spec.z);
        let pos = Vector3::new(
            spec.x + spec.spawn_offset[0],
            gy + spec.spawn_offset[1] + 0.6,
            spec.z + spec.spawn_offset[2],
        );
        st.ferret.teleport(pos, spec.yaw + std::f32::consts::PI);
        st.camera.override_pose = None;
        st.camera.yaw = spec.yaw + 0.25;
        st.camera.smooth_target = pos + Vector3::new(0.0, 1.1, 0.0);

        let sev = st.streamer.update(&st.mats, &st.mesh_cache, pos, true, |id, origin| {
            world::builders::build_landmark(id, origin, &st.mats, &st.mesh_cache)
        });
        for dead in sev.deactivated {
            st.props.despawn_landmark(dead);
            st.npcs.despawn_landmark(dead);
        }
        for out in sev.activated {
            st.props.spawn_batch(&out.props, out.gags, out.hoard_den, out.spinners, &st.mats, &st.mesh_cache);
            st.npcs.spawn_batch(&out.npcs);
        }
        st.nearest_landmark = lm;
        st.hud.mark_dirty();
        if st.chaos.visit_landmark(lm)
            && !st.smoke_mode
            && st.capture_dir.is_none()
            && st.bench_runner.is_none()
        {
            st.audio.play(SfxKind::LandmarkFanfare, 0.0, -5.0);
        }
    }

    fn trigger_attack(st: &mut GameState) {
        let fpos = st.ferret.pos();
        let fwd = st.ferret.forward();
        st.ferret.attack_timer = 0.34;
        let has_ladle = st.ferret.gear.is_equipped(GearKind::GoldenLadle);
        let power = 16.0 * st.ferret.gear.attack_impulse_mult();

        // Throw held prop cleanly!
        if let Some(pidx) = st.ferret.grabbed_prop_idx.take() {
            if let Some(p) = st.props.props.get_mut(pidx) {
                p.body.set_linear_velocity((fwd + Vector3::new(0.0, 0.35, 0.0)).normalized() * (18.0 + power * 0.4));
                st.audio.play(SfxKind::LadleClang, 0.15, -5.0);
                return;
            }
        }

        // Lunge & radial smash!
        if !st.ferret.is_ragdolled() {
            st.ferret.velocity += fwd * 9.5;
        }
        let hit_center = fpos + fwd * 1.4 + Vector3::new(0.0, 0.6, 0.0);
        let p_hits = st.props.apply_radial_impulse(hit_center, 4.6, power);
        let n_hits = st.npcs.trigger_ragdoll_in_radius(hit_center, 4.8, 16.0 * st.ferret.gear.attack_impulse_mult().min(2.2));
        for (lm, is_chicken) in &n_hits {
            st.chaos.award_ragdoll(
                if *is_chicken { "POULTRY PUNT!" } else { "RAGDOLL STRIKE!" },
                if *is_chicken { 140 } else { 200 },
                Some(*lm),
            );
            st.audio.play(
                if *is_chicken { SfxKind::ChickenCluck } else { SfxKind::NpcYelp },
                0.08,
                -4.0,
            );
        }
        if p_hits > 0 || !n_hits.is_empty() || has_ladle {
            st.audio.play(
                if has_ladle { SfxKind::LadleClang } else { SfxKind::WoodCrash },
                0.05,
                -4.0,
            );
            st.camera.add_shake(0.28);
            st.ferret.spawn_burst(hit_center, 8, Color::from_rgb(1.0, 0.88, 0.25), 5.5, 0.10);
        }
    }

    fn trigger_dook(st: &mut GameState) {
        st.ferret.dook_timer = 0.55;
        st.audio.play(SfxKind::Dook, 0.0, -3.0);
        let fpos = st.ferret.pos();
        let scared = st.npcs.startle_in_radius(fpos, 14.0);
        if scared > 0 {
            st.chaos.award_stunt("DOOK PANIC!", 60 * scared as u32, Some(st.nearest_landmark));
        }
        st.ferret.spawn_burst(fpos + Vector3::new(0.0, 0.9, 0.0), 6, Color::from_rgb(1.0, 0.72, 0.92), 3.8, 0.10);
    }

    fn trigger_interact(st: &mut GameState) {
        // Unmount vehicle if already riding
        if st.ferret.mounted_vehicle_idx.take().is_some() {
            return;
        }
        // Release held prop
        if st.ferret.grabbed_prop_idx.take().is_some() {
            return;
        }
        let fpos = st.ferret.pos();

        // Interactive landmark gag triggers (Cannons, Sonic Amp, Fire Alarm, Aquarium Valve, Bell!)
        let gag_hit = st.props.gags.iter().find(|g| {
            (fpos - g.pos).length() <= g.radius + 1.8
                && matches!(
                    g.kind,
                    GagKind::Cannon | GagKind::SonicAmp | GagKind::FireAlarm | GagKind::AquariumValve | GagKind::BellShockwave
                )
        }).cloned();
        if let Some(g) = gag_hit {
            st.chaos.award_stunt(g.label, 300, Some(g.landmark));
            st.props.apply_radial_impulse(g.pos, g.radius.max(8.0), g.power);
            let n_hits = st.npcs.trigger_ragdoll_in_radius(g.pos, g.radius.max(10.0), 22.0);
            for (lm, is_c) in n_hits {
                st.chaos.award_ragdoll(if is_c { "CHICKEN LAUNCH!" } else { "SHOCKWAVE!" }, 160, Some(lm));
            }
            if g.kind == GagKind::Cannon {
                st.ferret.enter_ragdoll(g.dir * g.power);
                st.audio.play(SfxKind::CannonBoom, 0.0, -1.0);
                st.ferret.spawn_burst(g.pos, 16, Color::from_rgb(0.95, 0.85, 0.72), 9.0, 0.25);
            } else if g.kind == GagKind::AquariumValve {
                st.audio.play(SfxKind::Splash, 0.0, -2.0);
            } else {
                st.audio.play(SfxKind::CannonBoom, 0.25, -4.0);
            }
            st.camera.add_shake(0.65);
            return;
        }

        // Mount nearby rideable vehicle!
        if let Some((vidx, vlabel, _)) = st.vehicles.find_nearest(fpos, 5.5) {
            st.ferret.recover_from_ragdoll();
            st.ferret.mounted_vehicle_idx = Some(vidx);
            st.chaos.award_stunt(&format!("HIJACKED {vlabel}!"), 150, Some(st.nearest_landmark));
            st.audio.play(SfxKind::TrainHorn, 0.05, -5.0);
            return;
        }

        // Bite / grab nearest chaos prop!
        if let Some((pidx, plabel, _)) = st.props.find_nearest_prop(fpos, 3.6) {
            st.ferret.grabbed_prop_idx = Some(pidx);
            st.chaos.award_stunt(&format!("YOINKED {plabel}!"), 35, None);
            st.audio.play(SfxKind::Dook, 0.35, -8.0);
        }
    }

    fn step_perf_bench(
        st: &mut GameState,
        dt: f32,
        host: &Gd<Node3D>,
        viewport_rid: Option<Rid>,
    ) {
        if st.bench_finished || !st.prewarm_done {
            return;
        }
        let Some(cmd) = st.bench_runner.as_mut().and_then(PerfBenchRunner::next_command) else {
            st.bench_finished = true;
            if let Some(runner) = &st.bench_runner {
                match runner.finish_and_write() {
                    Ok(summary) => godot_print!("{summary}"),
                    Err(err) => godot_error!("PERF BENCH FAILED: {err}"),
                }
            }
            let mut tree = host.get_tree();
            tree.quit();
            return;
        };

        let mut teleport_stream_ms = 0.0_f32;
        if let Some(lm) = cmd.teleport_landmark {
            let t0 = Instant::now();
            Self::teleport_to_landmark(st, lm);
            teleport_stream_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;
        }
        if cmd.recover_ragdoll {
            st.ferret.recover_from_ragdoll();
        }
        if cmd.equip_roller_skates && !st.ferret.gear.is_equipped(GearKind::YellowRollerSkates) {
            st.ferret.gear.toggle(GearKind::YellowRollerSkates);
            st.ferret.refresh_gear_visuals();
        }
        if let Some((lm, local_pos, yaw_off)) = cmd.ferret_local_pose {
            let sp = lm.spec();
            let origin = Vector3::new(sp.x, st.map.height(sp.x, sp.z), sp.z);
            let fpos = world::builders::local_to_world(
                origin,
                sp.yaw,
                Vector3::new(local_pos[0], local_pos[1], local_pos[2]),
            );
            st.ferret.teleport(fpos, sp.yaw + yaw_off);
        }
        if let Some((x, z, yaw)) = cmd.sprint_target_xz {
            let pos = Vector3::new(x, st.map.height(x, z) + 0.85, z);
            st.ferret.teleport(pos, yaw);
        }
        if let Some(cam_pose) = cmd.camera_pose {
            st.camera.override_pose = match cam_pose {
                BenchCameraPose::FollowPlayer => None,
                BenchCameraPose::LandmarkLocal {
                    landmark,
                    pos,
                    look_at,
                } => {
                    let sp = landmark.spec();
                    let origin = Vector3::new(sp.x, st.map.height(sp.x, sp.z), sp.z);
                    Some((
                        world::builders::local_to_world(
                            origin,
                            sp.yaw,
                            Vector3::new(pos[0], pos[1], pos[2]),
                        ),
                        world::builders::local_to_world(
                            origin,
                            sp.yaw,
                            Vector3::new(look_at[0], look_at[1], look_at[2]),
                        ),
                    ))
                }
                BenchCameraPose::World { pos, look_at } => Some((
                    Vector3::new(pos[0], pos[1], pos[2]),
                    Vector3::new(look_at[0], look_at[1], look_at[2]),
                )),
            };
        }
        if cmd.trigger_attack {
            Self::trigger_attack(st);
        }
        if let Some(imp) = cmd.enter_ragdoll_impulse {
            st.ferret.enter_ragdoll(Vector3::new(imp[0], imp[1], imp[2]));
        }

        let move_world = Vector3::new(
            cmd.move_input_world[0],
            cmd.move_input_world[1],
            cmd.move_input_world[2],
        );
        let sprint = cmd.sprint_target_xz.is_some();
        Self::step_simulation(st, dt, move_world, sprint, false, false, false, 0.0, 0.0, host);
        if teleport_stream_ms > 0.0 {
            st.last_timings.stream_ms += teleport_stream_ms;
            st.last_timings.total_physics_ms += teleport_stream_ms;
        }

        let frame_delta = if st.last_render_delta_secs > 0.0 {
            st.last_render_delta_secs
        } else {
            dt
        };
        let sample = Self::collect_telemetry(st, viewport_rid, frame_delta, frame_delta as f64);
        st.last_sample = Some(sample);
        if let Some(runner) = &mut st.bench_runner {
            runner.record_sample(sample);
        }
    }

    fn step_smoke_test(
        st: &mut GameState,
        dt: f32,
        host: &Gd<Node3D>,
        viewport_rid: Option<Rid>,
    ) {
        if !st.prewarm_done {
            return;
        }
        st.smoke_frame += 1;
        let f = st.smoke_frame;
        let move_w = if f < 20 { Vector3::new(0.0, 0.0, 1.0) } else { Vector3::ZERO };
        let crouch = f >= 12 && f < 18;
        let jump_just = f == 22;

        if f == 25 { Self::trigger_dook(st); }
        if f == 28 { Self::trigger_attack(st); }
        if f == 32 {
            let fwd = st.ferret.forward();
            st.ferret.enter_ragdoll(fwd * 6.0 + Vector3::new(0.0, 5.0, 0.0));
        }
        if f == 44 {
            st.ferret.recover_from_ragdoll();
        }
        // Visit sample landmarks across ALL 7 zones!
        let tour: &[(u32, LandmarkId)] = &[
            (50, LandmarkId::FireLookout),
            (62, LandmarkId::HistoricCaveMine),
            (74, LandmarkId::RedBarnWindmill),
            (86, LandmarkId::BotanicalGarden),
            (98, LandmarkId::CulDeSacsPools),
            (110, LandmarkId::CityArtMuseum),
            (122, LandmarkId::Aquarium),
            (134, LandmarkId::CoastalLighthouse),
            (142, LandmarkId::ObservationDome),
            (148, LandmarkId::HistoricFort),
            (154, LandmarkId::CarnivalPier),
        ];
        let mut teleport_stream_ms = 0.0_f32;
        for &(tf, lm) in tour {
            if f == tf {
                let t0 = Instant::now();
                Self::teleport_to_landmark(st, lm);
                teleport_stream_ms = t0.elapsed().as_secs_f32() * MS_PER_SEC_F32;
                Self::trigger_attack(st);
                godot_print!(
                    "SMOKE frame={f} teleport={:?} chunks={} landmarks={} props={} npcs={} score={}",
                    lm,
                    st.streamer.loaded_chunk_count(),
                    st.streamer.loaded_landmark_count(),
                    st.props.props.len(),
                    st.npcs.npcs.len(),
                    st.chaos.total_score
                );
            }
        }

        Self::step_simulation(st, dt, move_w, false, jump_just, false, crouch, 0.0, 0.0, host);
        if teleport_stream_ms > 0.0 {
            st.last_timings.stream_ms += teleport_stream_ms;
            st.last_timings.total_physics_ms += teleport_stream_ms;
        }
        let frame_delta = if st.last_render_delta_secs > 0.0 {
            st.last_render_delta_secs
        } else {
            dt
        };
        let sample = Self::collect_telemetry(st, viewport_rid, frame_delta, frame_delta as f64);
        st.smoke_physics_history.push(sample.timings.total_physics_ms);
        st.smoke_worst_stream_ms = st.smoke_worst_stream_ms.max(sample.timings.stream_ms);
        st.last_sample = Some(sample);

        if f == 158 {
            let phys_stats = st.smoke_physics_history.stats();
            godot_print!(
                "SMOKE TEST PASSED! Discovered={}/27 Score={} Ragdolls={}",
                st.chaos.discovered_count(),
                st.chaos.total_score,
                st.chaos.total_ragdolls
            );
            godot_print!(
                "SMOKE PERF: phys_avg={:.2}ms phys_p95={:.2}ms worst_stream={:.2}ms static_mem={:.1}MiB rss={:.1}MiB orphans={} gpu_avail={}",
                phys_stats.avg,
                phys_stats.p95,
                st.smoke_worst_stream_ms,
                bytes_to_mib(sample.static_mem_bytes),
                bytes_to_mib(sample.process_rss_bytes),
                sample.orphan_node_count,
                sample.gpu_available
            );
        }
    }

    fn save_viewport_png(dir: &str, name: &str, host: &Gd<Node3D>) {
        if let Some(vp) = host.get_viewport() {
            if let Some(tex) = vp.get_texture() {
                if let Some(img) = tex.get_image() {
                    let path = format!("{dir}/{name}");
                    let _ = std::fs::create_dir_all(dir);
                    img.save_png(&path);
                    godot_print!("CAPTURED SCREENSHOT: {path}");
                }
            }
        }
    }

    fn step_capture_shots(st: &mut GameState, dt: f32, host: &Gd<Node3D>) {
        if !st.prewarm_done {
            return;
        }
        let dir = match st.capture_dir.clone() {
            Some(d) => d,
            None => return,
        };
        st.capture_frame += 1;

        match st.capture_shot {
            0 => {
                // Shot 1: Apple Orchard & Farm Market (Concept Art #4 vibe!)
                if st.capture_frame == 1 {
                    st.hud.set_map_visible(false);
                    let lm = LandmarkId::AppleOrchardMarket;
                    Self::teleport_to_landmark(st, lm);
                    let sp = lm.spec();
                    let gy = st.map.height(sp.x, sp.z);
                    let fpos = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(1.5, 0.4, 14.5),
                    );
                    st.ferret.teleport(fpos, sp.yaw + 1.1);
                    let cam_pos = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(-4.5, 3.6, 23.0),
                    );
                    let look_at = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(4.0, 2.2, 6.0),
                    );
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 10 {
                    Self::save_viewport_png(&dir, "01_rural_orchard_bridge.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            1 => {
                // Shot 2: City Art Museum HERO Showcase (Concept Art #2/#3!)
                if st.capture_frame == 1 {
                    st.hud.set_map_visible(false);
                    let lm = LandmarkId::CityArtMuseum;
                    Self::teleport_to_landmark(st, lm);
                    let sp = lm.spec();
                    let gy = st.map.height(sp.x, sp.z);
                    let fpos = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(-1.8, 0.5, 0.2),
                    );
                    st.ferret.teleport(fpos, sp.yaw + 0.65);
                    st.ferret.attack_timer = 0.25;
                    let cam_pos = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(-3.8, 2.3, -4.6),
                    );
                    let look_at = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(1.2, 2.1, 6.0),
                    );
                    st.camera.override_pose = Some((cam_pos, look_at));
                    // Knock the hero bust slightly & startle patrons for dynamic chaos frame!
                    let bust_c = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(0.0, 2.0, 0.0),
                    );
                    st.props.apply_radial_impulse(bust_c, 2.5, 4.0);
                }
                if st.capture_frame >= 10 {
                    Self::save_viewport_png(&dir, "02_city_art_museum.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            2 => {
                // Shot 3: Megalopolis Bay Vista (Skyline, Suspension Bridge, Dome, Lighthouse, Carnival!)
                if st.capture_frame == 1 {
                    st.hud.set_map_visible(false);
                    Self::teleport_to_landmark(st, LandmarkId::ObservationDome);
                    let cam_pos = Vector3::new(980.0, 130.0, 340.0);
                    let look_at = Vector3::new(1580.0, 26.0, -140.0);
                    st.camera.override_pose = Some((cam_pos, look_at));
                }
                if st.capture_frame >= 12 {
                    Self::save_viewport_png(&dir, "03_megalopolis_bay_vista.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            3 => {
                // Shot 4: Suburban Cul-de-Sacs & Pools + Ferret Ragdoll!
                if st.capture_frame == 1 {
                    st.hud.set_map_visible(false);
                    let lm = LandmarkId::CulDeSacsPools;
                    Self::teleport_to_landmark(st, lm);
                    let sp = lm.spec();
                    let gy = st.map.height(sp.x, sp.z);
                    st.ferret.teleport(Vector3::new(sp.x, gy + 1.2, sp.z + 10.0), 0.3);
                    st.ferret.enter_ragdoll(Vector3::new(2.0, 5.5, 3.0));
                    st.camera.override_pose = Some((
                        Vector3::new(sp.x - 16.0, gy + 11.0, sp.z + 32.0),
                        Vector3::new(sp.x, gy + 2.0, sp.z - 2.0),
                    ));
                }
                if st.capture_frame >= 10 {
                    Self::save_viewport_png(&dir, "04_suburban_culdesac_ragdoll.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            4 => {
                // Shot 5: Interactive 4.0 x 2.2 km Master Island Map Overlay!
                if st.capture_frame == 1 {
                    st.ferret.recover_from_ragdoll();
                    st.hud.set_map_visible(true);
                }
                if st.capture_frame >= 8 {
                    Self::save_viewport_png(&dir, "05_master_map_overlay.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            5 => {
                // Shot 6: Live F3 Full Telemetry Dashboard over City Art Museum!
                if st.capture_frame == 1 {
                    st.hud.set_map_visible(false);
                    st.chaos.toast = None;
                    st.hud.mark_dirty();
                    let lm = LandmarkId::CityArtMuseum;
                    Self::teleport_to_landmark(st, lm);
                    let sp = lm.spec();
                    let gy = st.map.height(sp.x, sp.z);
                    let fpos = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(-1.8, 0.5, 0.2),
                    );
                    st.ferret.teleport(fpos, sp.yaw + 0.65);
                    st.ferret.attack_timer = 0.25;
                    let cam_pos = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(-3.8, 2.3, -4.6),
                    );
                    let look_at = world::builders::local_to_world(
                        Vector3::new(sp.x, gy, sp.z),
                        sp.yaw,
                        Vector3::new(1.2, 2.1, 6.0),
                    );
                    st.camera.override_pose = Some((cam_pos, look_at));
                    st.debug_overlay.set_mode(DebugOverlayMode::Full);
                    if let Some(sample) = &st.last_sample {
                        let (_, draw_label) = DEBUG_DRAW_CYCLE[st.debug_draw_idx];
                        st.debug_overlay.force_refresh(
                            sample,
                            &st.perf_history,
                            &st.last_report,
                            draw_label,
                        );
                    }
                }
                if st.capture_frame == 13 {
                    if let Some(sample) = &st.last_sample {
                        let (_, draw_label) = DEBUG_DRAW_CYCLE[st.debug_draw_idx];
                        st.debug_overlay.force_refresh(
                            sample,
                            &st.perf_history,
                            &st.last_report,
                            draw_label,
                        );
                    }
                }
                if st.capture_frame >= 14 {
                    Self::save_viewport_png(&dir, "06_debug_perf_overlay.png", host);
                    st.capture_shot += 1;
                    st.capture_frame = 0;
                }
            }
            _ => {
                godot_print!("ALL 6 SHOWCASE SCREENSHOTS CAPTURED!");
                let mut tree = host.get_tree();
                tree.quit();
            }
        }

        Self::step_simulation(st, dt, Vector3::ZERO, false, false, false, false, 0.0, 0.0, host);
    }
}
